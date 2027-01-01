//! From a picture to its translation: reads the texts, has them translated, takes the originals off and writes the
//! translations in their place.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use screenshot_reading::{Picture, Problem};
use screenshot_translate::{Block, Image, Item};
use screenshot_translation::{
    Answer, GoOn, Layout, LetterJob, ModelAccess, ModelProblem, Origin, Outcome, PageBlock, TranslateJob,
    TranslationPage, TranslationProblem,
};

use crate::checked;
use crate::errand::Errand;
use crate::model::{Asker, Helper, Material, Partner, Service, Told, Verdict, copy};
use crate::page::PageMaker;
use crate::stop::{Ending, Stop};
use crate::tools::Tools;
use crate::wording::{GlossaryWords, Passage, Wording, here, terms};
use crate::writer::{PageWriter, messages};

/// What comes within this time is written together.
const PATIENCE: Duration = Duration::from_millis(100);
/// Of what fits, for the second attempt with a translation that was too long.
const SHORTER: f64 = 0.7;

/// Who is asked.
enum Source<'a> {
    Model(&'a ModelAccess),
    Assistant(&'a Helper<'a>),
}

impl Source<'_> {
    /// Nothing leaves this computer. An assistant only runs on it, and thinks somewhere else.
    fn is_on_this_computer(&self) -> bool {
        matches!(self, Self::Model(access) if access.is_on_this_computer())
    }

    /// An assistant says for itself whether it does.
    fn takes_picture(&self) -> bool {
        match self {
            Self::Model(access) => access.options.sends_picture && access.model.traits.may_see(),
            Self::Assistant(_) => true,
        }
    }
}

/// What the one who writes gets from those who ask.
enum News {
    Words(Vec<Wording>),
    /// Nothing more comes of this round of questions.
    Asked(Verdict),
    /// Nobody waits any more.
    Stopped,
}

/// Everything about a translation that does not change any more once the page is known.
struct Work<'a> {
    picture: &'a Picture,
    job: &'a TranslateJob,
    page: &'a TranslationPage,
    source: Option<Source<'a>>,
    tools: &'a Tools<'a>,
    errand: &'a Errand<'a>,
}

/// `assistant` leads to that of the job.
pub fn translate(
    picture: &Picture,
    job: &TranslateJob,
    assistant: Option<&Helper<'_>>,
    tools: &Tools<'_>,
    errand: &Errand<'_>,
) -> Result<Outcome, Problem> {
    checked::translation(job, picture)?;
    let glossary = &job.glossary;
    let maker = PageMaker { target: &job.target, second: &job.second, source: job.source.as_deref(), glossary };
    let page = match &job.page {
        Some(page) => maker.again(page),
        None => maker.page(&(tools.read)(picture, &|| errand.go_on())?),
    };
    errand.go_on()?;
    errand.say(&Answer::Page { id: errand.id(), page: Box::new(page.clone()) });
    let source = assistant.map(Source::Assistant).or(job.model.as_ref().map(Source::Model));
    Work { picture, job, page: &page, source, tools, errand }.done()
}

impl Work<'_> {
    fn done(&self) -> Result<Outcome, Problem> {
        let (job, page) = (self.job, self.page);
        let open: Vec<&PageBlock> = page.blocks.iter().filter(|block| !block.is_kept).collect();
        if open.is_empty() {
            let is_empty = page.blocks.is_empty();
            let problem = if is_empty { TranslationProblem::NoText } else { TranslationProblem::NothingToDo };
            return Ok(Outcome { problem: Some(problem), ..Outcome::default() });
        }

        let mut words = here::translations(&open, &page.target, &GlossaryWords::new(&job.glossary));
        let is_known =
            |block: &&PageBlock| job.finished.contains(&block.id) || words.iter().any(|wording| wording.id == block.id);
        let others: Vec<&PageBlock> = open.into_iter().filter(|block| !is_known(block)).collect();
        // What is in the picture already does not have to be written again.
        words.retain(|wording| job.lettered.as_ref().is_none_or(|lettered| !lettered.contains(&wording.id)));

        let mut outcome = Outcome::default();
        let Some(source) = &self.source else {
            outcome.problem = (!others.is_empty()).then_some(TranslationProblem::NobodyToAsk);
            self.write(words, None)?;
            return Ok(outcome);
        };
        let material = Material::new(page, &others, job.secrets, source.is_on_this_computer());
        if material.is_none() {
            outcome.secrets = page.secrets.len() as u32;
        }
        let verdict = self.write(words, material.filter(|material| !material.blocks.is_empty()).as_ref())?;
        if let Some(Verdict { problem, refused, .. }) = verdict {
            (outcome.is_refined, outcome.model_problem, outcome.refused) = (problem.is_none(), problem, refused);
        }
        Ok(outcome)
    }

    /// Has the rest translated, and writes everything. Returns what has come of the questions, if there were any.
    fn write(&self, words: Vec<Wording>, material: Option<&Material<'_>>) -> Result<Option<Verdict>, Problem> {
        if words.is_empty() && material.is_none() {
            return Ok(None);
        }
        let (picture, page, errand) = (self.picture, self.page, self.errand);
        let go_on: GoOn<'_> = &|| errand.go_on();
        let (sender, news) = mpsc::channel();
        let bell = sender.clone();
        let _bell = errand.stop().at_the_end(move || {
            let _ = bell.send(News::Stopped);
        });
        let (asking, _part) = errand.stop().part();
        let asking = &asking;
        let image = OnceLock::new();
        let image = || image.get_or_init(|| material.and_then(|material| self.image(material))).as_ref();
        thread::scope(|scope| {
            // Nobody has to be asked any more once nothing can be written.
            let _ending = Ending(asking);
            if material.is_some() {
                // It takes a while, and so does measuring.
                scope.spawn(|| image().is_some());
            }
            let layout = self.tools.letterer.measure(picture, page, None, go_on)?;
            let mut questions = material.map_or_else(Vec::new, |material| self.questions(material, layout.as_ref()));
            let ask = |questions: Vec<Block>| {
                let sender = sender.clone();
                scope.spawn(move || {
                    let ask = || self.ask(&questions, image(), asking, &sender);
                    // Whoever waits for this has to hear of it, whatever happens.
                    let verdict = catch_unwind(AssertUnwindSafe(ask)).unwrap_or_else(|_| given_up());
                    let _ = sender.send(News::Asked(verdict));
                });
            };
            if material.is_some() {
                errand.say(&Answer::Refining { id: errand.id() });
                ask(questions.clone());
            }

            let scribe = layout.erase(picture, go_on)?;
            let mut writer = PageWriter::new(page, self.job.lettered.as_deref(), scribe, errand);
            writer.write(words);
            writer.flush(false)?;
            if material.is_none() {
                return Ok(None);
            }
            let verdict = listen(&news, &mut writer)?;
            let long = writer.blocks_to_shorten();
            if !long.is_empty() {
                questions.retain(|question| long.contains(&question.id));
                for question in &mut questions {
                    question.max_chars = ((f64::from(question.max_chars) * SHORTER) as u32).max(1);
                }
                ask(questions);
                listen(&news, &mut writer)?;
            }
            writer.flush(true)?;
            errand.go_on()?;
            Ok(Some(verdict))
        })
    }

    /// The texts the way a model gets them, each with the room that it has.
    fn questions(&self, material: &Material<'_>, layout: &dyn Layout) -> Vec<Block> {
        let passages = self.passages(material.blocks.iter().copied());
        let question = |passage: Passage| {
            let max_chars = layout.capacity(passage.id);
            Block { id: passage.id, kind: passage.kind, text: passage.marked, max_chars }
        };
        passages.into_iter().map(question).collect()
    }

    /// Words without a translation stay as they are. The model is told about all others.
    fn passages<'b>(&self, blocks: impl IntoIterator<Item = &'b PageBlock>) -> Vec<Passage> {
        Passage::all(blocks, &terms(&self.job.glossary)).into_iter().flatten().collect()
    }

    fn image(&self, material: &Material<'_>) -> Option<Image> {
        let is_wanted = self.source.as_ref().is_some_and(Source::takes_picture);
        is_wanted.then(|| copy(self.picture, &material.covered, self.tools.jpeg)).flatten()
    }

    /// Hands every translation to the one who writes as soon as it is there.
    fn ask(&self, questions: &[Block], image: Option<&Image>, stop: &Stop, sender: &Sender<News>) -> Verdict {
        let (page, errand) = (self.page, self.errand);
        let asked = page.blocks.iter().filter(|block| questions.iter().any(|question| question.id == block.id));
        let passages = self.passages(asked);
        let take = |items: Vec<Item>| {
            let wording = |item: Item| {
                let passage = passages.iter().find(|passage| passage.id == item.id)?;
                let text = passage.restored(&item.text, &page.target)?;
                Some(Wording { id: item.id, text, origin: Origin::Model })
            };
            let _ = sender.send(News::Words(items.into_iter().filter_map(wording).collect()));
        };
        let tell = |told: Told| {
            errand.say(&match told {
                Told::Waiting(seconds) => Answer::Waiting { id: errand.id(), seconds: seconds.into() },
                Told::GoingOn => Answer::Refining { id: errand.id() },
            });
        };
        let glossary = terms(&self.job.glossary);
        let ask = |partner: &dyn Partner, without: &[_]| {
            let (target, glossary) = (page.target.as_str(), glossary.as_slice());
            let asker = Asker { partner, target, glossary, without, stop, tell: &tell };
            asker.translate(questions, image, &take)
        };
        match self.source {
            Some(Source::Model(access)) => ask(&Service::new(self.tools.web, access), &access.model.traits.without),
            Some(Source::Assistant(helper)) => ask(helper, &[]),
            None => Verdict::default(),
        }
    }
}

fn given_up() -> Verdict {
    Verdict { problem: Some(ModelProblem::Other { status: 0 }), ..Verdict::default() }
}

/// Writes what arrives, a moment later, until nothing more comes of a round of questions.
fn listen(news: &Receiver<News>, writer: &mut PageWriter<'_>) -> Result<Verdict, Problem> {
    let mut until: Option<Instant> = None;
    loop {
        let next = match until {
            None => news.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(until) => news.recv_timeout(until.saturating_duration_since(Instant::now())),
        };
        match next {
            Ok(News::Words(words)) => {
                writer.write(words);
                until = until.or(Some(Instant::now() + PATIENCE));
            }
            Ok(News::Asked(verdict)) => {
                writer.flush(false)?;
                return Ok(verdict);
            }
            Ok(News::Stopped) => return Err(Problem::Stopped),
            Err(RecvTimeoutError::Timeout) => {
                writer.flush(false)?;
                until = None;
            }
            Err(RecvTimeoutError::Disconnected) => return Err(Problem::Failed),
        }
    }
}

/// Writes texts of the user in place of the original.
pub fn letter(picture: &Picture, job: &LetterJob, tools: &Tools<'_>, errand: &Errand<'_>) -> Result<Outcome, Problem> {
    checked::letters(job, picture)?;
    let go_on: GoOn<'_> = &|| errand.go_on();
    let chosen = job.page.blocks.iter().filter_map(|block| {
        let text = job.texts.get(&block.id)?.clone();
        Some(Wording { id: block.id, text, origin: Origin::User })
    });
    let chosen: Vec<Wording> = chosen.collect();
    let (mut answers, id) = (Vec::new(), errand.id());
    if !chosen.is_empty() {
        let ids: Vec<u32> = chosen.iter().map(|wording| wording.id).collect();
        let layout = tools.letterer.measure(picture, &job.page, Some(&ids), go_on)?;
        let mut scribe = layout.erase(picture, go_on)?;
        let texts: Vec<(u32, &str)> = chosen.iter().map(|wording| (wording.id, wording.text.as_str())).collect();
        let drafts = scribe.set(&texts);
        errand.go_on()?;
        let has_place = |id: &u32| drafts.iter().any(|draft| draft.id == *id && draft.has_place);
        let atlases = scribe.draw(&ids.into_iter().filter(has_place).collect::<Vec<_>>());
        let is_cut = |id: u32| drafts.iter().any(|draft| draft.id == id && draft.is_truncated);
        // More than one would mean that a few words are larger than any screen.
        let first = atlases.into_iter().take(1).collect();
        answers = messages(id, chosen.iter().map(|wording| (wording, is_cut(wording.id))).collect(), first);
    }
    let nothing = || (Answer::Lettered { id, width: 0, height: 0, blocks: Vec::new() }, Vec::new());
    let (answer, pixels) = answers.into_iter().next().unwrap_or_else(nothing);
    errand.go_on()?;
    errand.show(&answer, &pixels);
    Ok(Outcome::default())
}

#[cfg(test)]
mod tests;
