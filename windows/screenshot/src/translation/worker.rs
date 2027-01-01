//! The program that translates, for a single picture, and the assistant that it asks if there is one. Both are started as
//! soon as they are needed, and end with this.

use std::fmt;
use std::sync::Arc;

use screenshot_reading::Picture;
use screenshot_settings::wipe;
use screenshot_translation::{Answer, AssistantChoice, LetterJob, Said, TranslateJob, Translator};

use super::assistant::{Conversation, Room};
use super::work::Worker;

/// Gets everything that the program says, on another thread, with the number of its run.
pub type Tell = Arc<dyn Fn(u32, Said) + Send + Sync>;

pub struct Workbench {
    picture: Arc<Picture>,
    tell: Tell,
    room: Room,
    /// The assistant that is asked, and for which job. Goes before the program that it talks to.
    conversation: Option<(u32, Conversation)>,
    translator: Option<Arc<Translator>>,
    /// How often the program was started. What an earlier one has said does not count any more.
    run: u32,
}

impl fmt::Debug for Workbench {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Workbench").field("run", &self.run).finish_non_exhaustive()
    }
}

impl Workbench {
    pub fn new(picture: Arc<Picture>, room: Room, tell: Tell) -> Self {
        Self { picture, tell, room, conversation: None, translator: None, run: 0 }
    }

    /// None when it does not start, which is told like an end.
    fn translator(&mut self) -> Option<Arc<Translator>> {
        if self.translator.is_none() {
            self.run = self.run.wrapping_add(1);
            let (tell, run) = (self.tell.clone(), self.run);
            self.translator = Translator::start(move |said| tell(run, said)).ok().map(Arc::new);
        }
        if self.translator.is_none() {
            (self.tell)(self.run, None);
        }
        self.translator.clone()
    }

    /// Takes note of what the program has said. Returns whether that still counts.
    pub fn hear(&mut self, run: u32, said: &Said) -> bool {
        if run != self.run {
            return false;
        }
        match said {
            Some((Answer::Tell { id, line }, _)) => {
                if let Some((_, conversation)) = self.conversation.as_ref().filter(|(job, _)| job == id) {
                    conversation.say(line.clone());
                }
            }
            // Nobody asks the assistant anything more.
            Some((Answer::Done { id, .. } | Answer::Failed { id, .. }, _)) => self.dismiss(*id),
            Some(_) => {}
            None => self.end(),
        }
        true
    }

    /// Everything stops at once, whatever it is doing. The next job begins with a new program.
    pub fn end(&mut self) {
        self.conversation = None;
        self.translator = None;
    }

    fn dismiss(&mut self, id: u32) {
        self.conversation.take_if(|(job, _)| *job == id);
    }

    fn converse(&mut self, translator: &Arc<Translator>, id: u32, choice: &AssistantChoice) {
        let Ok(conversation) = self.room.take(choice) else { return translator.pass_on(id, None) };
        // It may say something long after nobody listens any more.
        let translator = Arc::downgrade(translator);
        conversation.listen(move |line| {
            if let Some(translator) = translator.upgrade() {
                translator.pass_on(id, line);
            }
        });
        self.conversation = Some((id, conversation));
    }
}

impl Worker for Workbench {
    fn translate(&mut self, job: TranslateJob) -> u32 {
        let Some(translator) = self.translator() else {
            job.model.into_iter().for_each(|access| wipe(access.key));
            return 0;
        };
        let choice = job.assistant.clone();
        let id = translator.translate(self.picture.clone(), job);
        if let Some(choice) = choice {
            self.converse(&translator, id, &choice);
        }
        id
    }

    fn letter(&mut self, job: LetterJob) -> u32 {
        self.translator().map_or(0, |translator| translator.letter(self.picture.clone(), job))
    }

    fn stop(&mut self, number: u32) {
        self.dismiss(number);
        if let Some(translator) = &self.translator {
            translator.stop(number);
        }
    }
}
