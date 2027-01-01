//! The same cases as `PictureTranslationTests.swift`, as far as this computer has the same to do.

use screenshot_reading::{Area, BlockKind, Problem};
use screenshot_translation::{
    Glossary, ModelChoice, ModelOptions, ModelProblem, ModelProtocol, ModelService, SecretPolicy,
};

use super::*;
use crate::translation::plan::Plan;

/// Writes down what it is asked for.
#[derive(Default)]
struct Bench {
    jobs: Vec<TranslateJob>,
    letters: Vec<LetterJob>,
    stopped: Vec<u32>,
    count: u32,
}

impl Worker for Bench {
    fn translate(&mut self, job: TranslateJob) -> u32 {
        self.jobs.push(job);
        self.count += 1;
        self.count
    }

    fn letter(&mut self, job: LetterJob) -> u32 {
        self.letters.push(job);
        self.count += 1;
        self.count
    }

    fn stop(&mut self, number: u32) {
        self.stopped.push(number);
    }
}

fn helper() -> Helper {
    Helper::Service(ModelService::named("openai").unwrap())
}

fn plan_for(role: Role, target: &str) -> Plan {
    let access = ModelAccess {
        service: "openai".into(),
        protocol: ModelProtocol::Chat,
        endpoint: "https://api.example.com/v1".into(),
        model: ModelChoice { id: "m".into(), ..ModelChoice::default() },
        options: ModelOptions::default(),
        key: "k".into(),
    };
    let job = TranslateJob {
        scale: 2.0,
        target: target.into(),
        second: "en".into(),
        source: None,
        model: matches!(role, Role::Used(_)).then_some(access),
        assistant: None,
        secrets: SecretPolicy::Ask,
        lettered: None,
        finished: Vec::new(),
        glossary: Glossary::default(),
        page: None,
    };
    Plan { job, role }
}

fn plan() -> Plan {
    plan_for(Role::Used(helper()), "zh-Hant")
}

/// A heading, a paragraph and a number in a picture of 200 by 100 pixels.
fn page(target: &str) -> TranslationPage {
    let block = |id: u32, kind: BlockKind, text: &str, width: f32, is_kept: bool| {
        let area = Area { x: 10.0, y: 10.0 + 30.0 * id as f32, width, height: 20.0 };
        let (text, language) = (text.to_owned(), Some("en".to_owned()));
        PageBlock { id, kind, text, area, lines: vec![area], language, is_kept, mark: None }
    };
    TranslationPage {
        blocks: vec![
            block(0, BlockKind::Heading, "Hello", 60.0, false),
            block(1, BlockKind::Paragraph, "The world", 100.0, false),
            block(2, BlockKind::Paragraph, "42", 30.0, true),
        ],
        source: Some("en".into()),
        target: target.into(),
        ..TranslationPage::default()
    }
}

fn lettered(id: u32, text: &str, origin: Origin) -> LetteredBlock {
    let area = Area { x: 10.0, y: 10.0 + 30.0 * id as f32, width: 60.0, height: 18.0 };
    let place = Area { x: 0.0, y: 20.0 * id as f32, ..area };
    LetteredBlock { id, text: text.into(), area, place, is_truncated: false, origin }
}

/// A translation, and somebody who does for it what the test wants.
struct Case {
    translation: Translation,
    bench: Bench,
}

impl Case {
    fn new() -> Self {
        Self { translation: Translation::new((200, 100)), bench: Bench::default() }
    }

    /// One that has got its page already.
    fn begun(plan: Plan) -> Self {
        let mut case = Self::new();
        case.translation.start(&mut case.bench, plan);
        case.page("zh-Hant");
        case
    }

    /// The number of the last request.
    fn last(&self) -> u32 {
        self.bench.count
    }

    /// Whether words of the user are on their way into this block.
    fn is_writing(&self, id: u32) -> bool {
        self.translation.writing.values().any(|block| *block == id)
    }

    fn page(&mut self, target: &str) {
        let (id, page) = (self.last(), Box::new(page(target)));
        self.translation.hear(Answer::Page { id, page }, Vec::new());
    }

    fn letters(&mut self, blocks: Vec<LetteredBlock>) {
        self.letters_for(self.last(), blocks);
    }

    fn letters_for(&mut self, id: u32, blocks: Vec<LetteredBlock>) {
        self.translation.hear(Answer::Lettered { id, width: 100, height: 60, blocks }, vec![0; 100 * 60 * 4]);
    }

    fn words(&mut self, hello: &str, world: &str, origin: Origin) {
        self.letters(vec![lettered(0, hello, origin), lettered(1, world, origin)]);
    }

    fn done(&mut self, outcome: Outcome) {
        self.translation.hear(Answer::Done { id: self.last(), outcome }, Vec::new());
    }

    fn refined(&mut self) {
        self.done(Outcome { is_refined: true, ..Outcome::default() });
    }

    fn fail(&mut self, problem: ModelProblem) {
        self.done(Outcome { model_problem: Some(problem), ..Outcome::default() });
    }

    fn texts(&self) -> Vec<(u32, &str)> {
        self.translation.words.iter().map(|(id, words)| (*id, words.block.text.as_str())).collect()
    }

    /// Everything that was told since the last time, with the status as it is now.
    fn news(&mut self) -> Vec<News> {
        self.translation.take_news()
    }

    fn write(&mut self, text: &str, id: u32) {
        self.translation.write(&mut self.bench, text, id, 2.0);
    }
}

// MARK: From the page to the words

#[test]
fn the_words_come_after_their_places() {
    let mut case = Case::new();
    case.translation.start(&mut case.bench, plan());
    assert_eq!((case.translation.status(), case.news()), (Status::Reading, Vec::new()));
    case.page("zh-Hant");
    assert_eq!((case.translation.status(), case.news()), (Status::Translating, vec![News::Status, News::Page]));
    case.translation.hear(Answer::Refining { id: 1 }, Vec::new());
    assert_eq!((case.translation.status(), case.news()), (Status::Refining(helper()), vec![News::Status]));
    case.letters(vec![lettered(1, "世界", Origin::Model), lettered(0, "你好", Origin::Model)]);
    assert_eq!(case.news(), [News::Words(vec![0, 1])]);
    case.refined();
    assert_eq!((case.translation.status(), case.news()), (Status::Done(Some(helper())), vec![News::Status]));
    assert_eq!(case.texts(), [(0, "你好"), (1, "世界")]);
    assert_eq!((case.translation.text().as_str(), case.translation.edition()), ("你好\n世界\n42", 1));
    assert_eq!(case.translation.idle_helper(), None);
    assert_eq!((case.translation.source(), case.translation.target()), (Some("en"), Some("zh-Hant")));
}

#[test]
fn whoever_is_gone_is_no_answer() {
    let mut case = Case::new();
    case.translation.start(&mut case.bench, plan());
    case.translation.lose();
    assert_eq!(case.translation.status(), Status::Notice(Notice::Failed));
    assert!(!case.translation.has_words() && case.translation.text().is_empty());
    // Nothing was under way any more.
    case.news();
    case.translation.lose();
    assert!(case.news().is_empty());
}

#[test]
fn rubbish_does_no_harm() {
    let mut case = Case::begun(plan());
    let good = lettered(0, "a", Origin::Model);
    let outside = LetteredBlock { place: Area { x: 90.0, ..good.place }, ..good.clone() };
    let stretched = LetteredBlock { area: Area { width: 20.0, ..good.area }, ..good.clone() };
    let foreign = LetteredBlock { id: 99, ..good.clone() };
    case.letters(vec![outside, stretched, foreign]);
    assert!(!case.translation.has_words());
    // The pixels do not fit the size.
    let answer = Answer::Lettered { id: 1, width: 100, height: 60, blocks: vec![good.clone()] };
    case.translation.hear(answer, vec![0; 99]);
    // Nobody has asked for this one.
    case.letters_for(77, vec![good]);
    assert!(!case.translation.has_words());
}

#[test]
fn what_stays_as_it_is_loses_its_translation() {
    let mut case = Case::begun(plan());
    case.words("你好", "世界", Origin::Model);
    let mut other = page("zh-Hant");
    other.blocks[0].is_kept = true;
    case.translation.hear(Answer::Page { id: 1, page: other.into() }, Vec::new());
    assert_eq!(case.texts(), [(1, "世界")]);
}

// MARK: Asking once more

/// Asked for everything once more, this computer must not take the place of a better translation until the model has
/// answered.
#[test]
fn better_words_stay_until_there_are_others() {
    let mut case = Case::begun(plan());
    case.words("您好", "全世界", Origin::Model);
    case.refined();
    case.translation.start(&mut case.bench, plan());
    case.page("zh-Hant");
    case.news();
    case.words("哈囉", "世界", Origin::Dictionary);
    assert!(case.news().is_empty() && case.texts() == [(0, "您好"), (1, "全世界")]);
    case.fail(ModelProblem::Unreachable);
    assert_eq!(case.texts(), [(0, "哈囉"), (1, "世界")]);
    assert_eq!(case.translation.status(), Status::Notice(Notice::Model(ModelProblem::Unreachable, helper())));
    assert_eq!(case.translation.idle_helper(), Some(helper()));
}

#[test]
fn card_numbers_wait_for_the_user() {
    let secrets = || Outcome { secrets: 2, ..Outcome::default() };
    let mut covered = Case::begun(plan());
    covered.done(secrets());
    assert_eq!(covered.translation.status(), Status::Notice(Notice::Secrets(2)));
    covered.translation.cover(&mut covered.bench, plan());
    assert_eq!(covered.translation.status(), Status::Refining(helper()));
    let job = covered.bench.jobs.last().unwrap();
    assert_eq!((job.secrets, job.page.as_ref()), (SecretPolicy::Cover, Some(&page("zh-Hant"))));

    let mut kept = Case::begun(plan());
    kept.done(secrets());
    kept.translation.stay();
    assert_eq!((kept.translation.status(), kept.translation.idle_helper()), (Status::Done(None), Some(helper())));
    // This also counts for everything else that happens to the picture.
    kept.translation.start(&mut kept.bench, plan());
    assert!(!kept.bench.jobs.last().unwrap().is_refined());
    kept.done(Outcome { problem: Some(TranslationProblem::NobodyToAsk), ..Outcome::default() });
    assert_eq!(kept.translation.status(), Status::Done(None));
    kept.translation.refine(&mut kept.bench, plan());
    assert!(kept.bench.jobs.last().unwrap().is_refined());
    assert_eq!(kept.bench.jobs.last().unwrap().secrets, SecretPolicy::Ask);
}

#[test]
fn a_service_that_is_tired_goes_on_by_itself() {
    let mut case = Case::begun(plan());
    case.translation.hear(Answer::Waiting { id: 1, seconds: 2.4 }, Vec::new());
    assert_eq!(case.translation.status(), Status::Waiting(helper(), 3));
    (0..5).for_each(|_| case.translation.tick());
    assert_eq!(case.translation.status(), Status::Waiting(helper(), 1));
    case.translation.hear(Answer::Refining { id: 1 }, Vec::new());
    assert_eq!((case.translation.status(), case.bench.jobs.len()), (Status::Refining(helper()), 1));
    for strange in [f64::NAN, f64::INFINITY, -3.0] {
        case.translation.hear(Answer::Waiting { id: 1, seconds: strange }, Vec::new());
        assert!(matches!(case.translation.status(), Status::Waiting(_, 0..=3600)), "{strange}");
    }
}

/// The first part has been paid for already.
#[test]
fn what_is_there_is_not_asked_for_again() {
    let mut case = Case::begun(plan());
    case.letters(vec![lettered(0, "您好", Origin::Model), lettered(1, "世界", Origin::Dictionary)]);
    case.fail(ModelProblem::TooManyRequests { seconds: Some(900) });
    case.translation.retry(&mut case.bench, plan());
    let job = case.bench.jobs.last().unwrap();
    assert_eq!((&job.finished[..], job.lettered.as_deref()), (&[0][..], Some(&[0, 1][..])));
    assert!(job.page.is_some());
    case.refined();
    // Whoever asks for it gets everything once more, but for what they have written themselves.
    case.write("世界！", 1);
    case.letters(vec![lettered(1, "世界！", Origin::Dictionary)]);
    case.translation.refine(&mut case.bench, plan());
    assert_eq!(case.bench.jobs.last().unwrap().finished, [1]);
}

/// Words that are cut off are not in the picture, and neither are those that the user does not want to see.
#[test]
fn the_model_is_told_what_is_complete_already() {
    let mut case = Case::begun(plan());
    let cut_off = LetteredBlock { is_truncated: true, ..lettered(1, "世界", Origin::Model) };
    case.letters(vec![lettered(0, "你好", Origin::Model), cut_off]);
    case.fail(ModelProblem::Unreachable);
    case.translation.refine(&mut case.bench, plan());
    case.fail(ModelProblem::Unreachable);
    case.translation.restore(0, true);
    case.translation.refine(&mut case.bench, plan());
    let lettered: Vec<Option<Vec<u32>>> = case.bench.jobs.iter().map(|job| job.lettered.clone()).collect();
    assert_eq!(lettered, [None, Some(vec![0]), Some(Vec::new())]);
}

#[test]
fn what_a_model_refuses_is_told_once() {
    let refused = || Outcome { is_refined: true, refused: vec![ModelWish::Temperature], ..Outcome::default() };
    let mut case = Case::begun(plan());
    case.done(refused());
    let (asked, wishes) = case.translation.take_refused().unwrap();
    assert_eq!((asked.model.id.as_str(), asked.key.as_str(), &wishes[..]), ("m", "", &[ModelWish::Temperature][..]));
    assert!(case.translation.take_refused().is_none());
    // When it has not helped to leave it out, it may have been something else.
    let mut other = Case::begun(plan());
    other.done(Outcome { model_problem: Some(ModelProblem::Other { status: 400 }), is_refined: false, ..refused() });
    assert!(other.translation.take_refused().is_none());
}

// MARK: Changes of the user

#[test]
fn what_the_user_writes_stays() {
    let mut case = Case::begun(plan());
    case.words("zh 1", "zh 2", Origin::Model);
    case.refined();
    case.write("  哈囉  ", 0);
    assert!(case.is_writing(0));
    assert_eq!(case.bench.letters[0].texts, BTreeMap::from([(0, "哈囉".to_owned())]));
    case.letters(vec![lettered(0, "哈囉", Origin::Dictionary)]);
    assert!(!case.is_writing(0));
    case.done(Outcome::default());
    assert_eq!(case.translation.status(), Status::Done(Some(helper())), "the end of that is no end of the other");
    assert_eq!((case.translation.translated(0).unwrap().origin, case.translation.edition()), (Origin::User, 2));
    case.translation.start(&mut case.bench, plan());
    case.page("zh-Hant");
    case.words("zh 1", "zh 3", Origin::Model);
    case.refined();
    assert_eq!(case.texts(), [(0, "哈囉"), (1, "zh 3")]);
    // In another language it means nothing any more.
    case.translation.translate_into(&mut case.bench, "ja", plan());
    assert_eq!((case.translation.target(), case.texts()[0]), (Some("ja"), (0, "哈囉")));
    let job = case.bench.jobs.last().unwrap();
    assert_eq!((job.target.as_str(), job.second.as_str(), &job.finished[..]), ("ja", "ja", &[][..]));
    assert_eq!(job.page.as_ref().unwrap().target, "ja");
    case.page("ja");
    case.words("ja 1", "ja 2", Origin::Model);
    case.refined();
    assert_eq!(case.texts(), [(0, "ja 1"), (1, "ja 2")]);
}

#[test]
fn words_in_the_old_language_do_not_stay() {
    let mut case = Case::begun(plan());
    case.words("你好", "世界", Origin::Model);
    case.refined();
    case.translation.translate_into(&mut case.bench, "ja", plan());
    assert_eq!(case.texts().len(), 2);
    case.fail(ModelProblem::Unreachable);
    assert!(!case.translation.has_words());
}

/// The words are still on their way into the picture when the user chooses another language.
#[test]
fn what_comes_too_late_for_its_language_is_left_out() {
    let mut case = Case::begun(plan());
    case.words("zh 1", "zh 2", Origin::Model);
    case.refined();
    case.write("哈囉", 0);
    let late = case.last();
    case.news();
    case.translation.translate_into(&mut case.bench, "ja", plan());
    assert_eq!(case.bench.stopped, [late]);
    assert_eq!(case.news()[0], News::Words(vec![0]), "whoever waits for the words learns that there are none");
    case.letters_for(late, vec![lettered(0, "哈囉", Origin::Dictionary)]);
    case.page("ja");
    case.words("ja 1", "ja 2", Origin::Model);
    case.refined();
    assert_eq!(case.texts(), [(0, "ja 1"), (1, "ja 2")]);
}

/// Nobody tells when the user chooses another language in the settings. The next job finds out.
#[test]
fn the_language_of_the_settings_counts_as_well() {
    let mut case = Case::begun(plan());
    case.words("你好", "世界", Origin::Model);
    case.refined();
    case.write("哈囉", 0);
    case.letters(vec![lettered(0, "哈囉", Origin::Dictionary)]);
    // In the same one, the words of the user stay.
    case.translation.start(&mut case.bench, plan_for(Role::Used(helper()), "zh-TW"));
    case.refined();
    case.translation.start(&mut case.bench, plan_for(Role::Used(helper()), "ja"));
    let finished: Vec<&[u32]> = case.bench.jobs.iter().map(|job| &job.finished[..]).collect();
    assert_eq!(finished, [&[][..], &[0], &[]]);
    case.fail(ModelProblem::Unreachable);
    assert!(!case.translation.has_words());
}

#[test]
fn a_block_goes_back_to_its_original() {
    let mut case = Case::begun(plan());
    case.words("你好", "世界", Origin::Model);
    case.refined();
    case.news();
    case.translation.restore(1, true);
    case.translation.restore(1, true);
    assert_eq!((case.news(), case.translation.text().as_str()), (vec![News::Words(vec![1])], "你好\nThe world\n42"));
    assert_eq!(case.translation.all_shown().iter().map(|words| words.block.id).collect::<Vec<_>>(), [0]);
    case.translation.restore(1, false);
    assert_eq!(case.translation.text(), "你好\n世界\n42");
    // Without any words, the original is what is left.
    case.write(" \n ", 0);
    assert!(case.translation.is_restored(0) && case.bench.letters.is_empty());
    assert_eq!(case.translation.text(), "Hello\n世界\n42");
}

#[test]
fn words_that_cannot_be_written_are_reported() {
    let mut case = Case::begun(plan());
    case.words("你好", "世界", Origin::Model);
    case.refined();
    case.write("哈囉", 0);
    case.translation.hear(Answer::Failed { id: case.last(), problem: Problem::Failed }, Vec::new());
    assert_eq!(case.translation.status(), Status::Notice(Notice::Unwritten));
    assert_eq!(case.texts()[0], (0, "你好"));
    case.write("", 0);
    assert_eq!(case.translation.status(), Status::Done(Some(helper())));
    // Another text for the same block takes the place of the one before.
    case.write("一", 1);
    let first = case.last();
    case.write("二", 1);
    assert_eq!(case.bench.stopped, [first]);
}

// MARK: Ending

#[test]
fn closing_stops_the_work() {
    let mut case = Case::begun(plan());
    case.words("你好", "世界", Origin::Model);
    case.write("哈囉", 0);
    case.translation.close(&mut case.bench);
    assert_eq!(case.bench.stopped, [1, 2]);
    case.letters_for(2, vec![lettered(0, "哈囉", Origin::Dictionary)]);
    case.letters_for(1, vec![lettered(1, "全世界", Origin::Model)]);
    assert!(case.news().is_empty() && case.texts() == [(0, "你好"), (1, "世界")]);
}
