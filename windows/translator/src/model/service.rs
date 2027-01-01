//! A service, in the format that it understands.

use screenshot_translate::{Answer as Reply, Block, Job, Wishes, request};
use screenshot_translation::{ModelAccess, ModelProblem, ModelWish};

use super::connection::Connection;
use super::partner::{Partner, Refusal, Take};
use crate::stop::Stop;
use crate::web::Web;

pub struct Service<'a> {
    web: &'a dyn Web,
    access: &'a ModelAccess,
}

impl<'a> Service<'a> {
    pub fn new(web: &'a dyn Web, access: &'a ModelAccess) -> Self {
        Self { web, access }
    }
}

impl Partner for Service<'_> {
    /// A model on this computer answers one after the other, and those that wait for their turn would give up.
    fn most_requests(&self) -> usize {
        if self.access.is_on_this_computer() { 1 } else { 3 }
    }

    fn reply(&self, blocks: &[Block]) -> Reply {
        Reply::new(self.access.protocol.core(), blocks)
    }

    fn ask(
        &self,
        job: &Job,
        without: &[ModelWish],
        reply: &mut Reply,
        stop: &Stop,
        take: Take<'_>,
    ) -> Result<(), Refusal> {
        let without = without.iter().map(|wish| wish.core()).collect();
        let wishes = Wishes { without, ..self.access.wishes() };
        let request = request(&self.access.way(), job, &wishes).map_err(|_| ModelProblem::BadAddress)?;
        Connection { web: self.web, access: self.access }.send(&request, stop, &mut |piece| {
            let items = reply.push(piece);
            if !items.is_empty() {
                take(items);
            }
            !reply.is_over()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeService, Reply as Answer, access};

    #[test]
    fn a_model_on_this_computer_answers_one_after_the_other() {
        let web = FakeService::new(|_, _| Answer::default());
        let most = |endpoint: &str| Service::new(&web, &access(endpoint)).most_requests();
        assert_eq!((most("http://localhost:11434/v1"), most("https://ollama.example/v1")), (1, 3));
    }
}
