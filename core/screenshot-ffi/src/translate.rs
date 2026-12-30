//! Translating with models, exported through UniFFI.
//!
//! The types belong to `screenshot-translate`. Their declarations are repeated here only to describe them to UniFFI,
//! under longer names, because in Swift everything in the core lives side by side.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use screenshot_translate::{
    Answer, Block as TranslationBlock, EndpointError as TranslationEndpointError, Failure as TranslationFailure,
    Image as TranslationImage, Item as TranslationItem, Job as TranslationJob, Kind as TranslationKind,
    Language as TranslationLanguage, Model as TranslationModel, Prepared as PreparedTranslation,
    Provider as TranslationProvider, Request as TranslationRequest, Term as TranslationTerm,
};

/// The format in which a service is spoken to.
#[uniffi::remote(Enum)]
pub enum TranslationProvider {
    /// OpenAI, and every service that is compatible with it: Gemini, Qwen, DeepSeek, Ollama, LM Studio and others.
    OpenAi,
    Anthropic,
    Gemini,
}

/// What a text is on the screen.
#[uniffi::remote(Enum)]
pub enum TranslationKind {
    Paragraph,
    Heading,
    ListItem,
    TableCell,
    Button,
    MenuItem,
}

/// A text on the screen.
#[uniffi::remote(Record)]
pub struct TranslationBlock {
    /// Different for every block of a job.
    pub id: u32,
    pub kind: TranslationKind,
    pub text: String,
    /// How many characters fit in its place. 0 if that does not matter.
    pub max_chars: u32,
}

/// An entry of the user's glossary.
#[uniffi::remote(Record)]
pub struct TranslationTerm {
    pub word: String,
    /// Without one the word stays as it is.
    pub translation: Option<String>,
}

/// A text that is ready to be translated.
#[uniffi::remote(Enum)]
pub enum PreparedTranslation {
    /// `kept` is what the markers ⟦1⟧, ⟦2⟧ and so on stand for, in this order.
    Text { text: String, kept: Vec<String> },
    /// There is nothing to translate, only numbers, symbols, addresses, code or fixed words.
    Nothing,
}

/// Replaces everything that has to stay as it is with markers, block by block. This is the same for every engine.
#[uniffi::export]
pub fn prepare_translation(blocks: Vec<TranslationBlock>, glossary: Vec<TranslationTerm>) -> Vec<PreparedTranslation> {
    screenshot_translate::prepare(&blocks, &glossary)
}

/// Puts what was kept back into a translation. There is none if a marker is missing, doubled or new.
#[uniffi::export]
pub fn restore_translation(text: &str, kept: Vec<String>) -> Option<String> {
    screenshot_translate::restore(text, &kept)
}

/// The part of the screen that the texts come from.
#[uniffi::remote(Record)]
pub struct TranslationImage {
    pub base64: String,
    /// `image/png`, `image/jpeg` or `image/webp`.
    pub media_type: String,
}

/// Texts to translate, all at once, so that a model knows what they are about.
#[uniffi::remote(Record)]
pub struct TranslationJob {
    /// BCP 47, such as `zh-Hant`.
    pub target: String,
    /// With their texts as `prepare_translation` returns them.
    pub blocks: Vec<TranslationBlock>,
    pub glossary: Vec<TranslationTerm>,
    pub image: Option<TranslationImage>,
}

/// A request that is complete except for the key.
#[uniffi::remote(Record)]
pub struct TranslationRequest {
    pub url: String,
    pub headers: HashMap<String, String>,
    /// The header that the key belongs into, behind `key_prefix`.
    pub key_header: String,
    pub key_prefix: String,
    /// A request without a body is a GET, any other one a POST.
    pub body: Vec<u8>,
}

/// Why nothing can be sent to an address.
#[uniffi::remote(Error)]
pub enum TranslationEndpointError {
    /// This is no address, or an unusual one that programs could understand in different ways.
    Malformed,
    /// Everybody on the way could read along. Only this very computer may be reached without encryption.
    NotEncrypted,
    /// There is a user name or a password in it.
    HasCredentials,
}

/// The address of the company that a format comes from.
#[uniffi::export]
pub fn default_translation_endpoint(provider: TranslationProvider) -> String {
    provider.default_endpoint().to_owned()
}

/// Asks for the translation of a job, as a stream. `TranslationAnswer` reads what comes back.
#[uniffi::export]
pub fn translation_request(
    provider: TranslationProvider,
    endpoint: &str,
    model: &str,
    job: &TranslationJob,
) -> Result<TranslationRequest, TranslationEndpointError> {
    screenshot_translate::request(provider, endpoint, model, job)
}

/// Asks for the same without the image and without anything else that not every model or every account may use. This is
/// for the second attempt after a service has called the first request wrong, with status 400 or 422.
#[uniffi::export]
pub fn plain_translation_request(
    provider: TranslationProvider,
    endpoint: &str,
    model: &str,
    job: &TranslationJob,
) -> Result<TranslationRequest, TranslationEndpointError> {
    screenshot_translate::plain_request(provider, endpoint, model, job)
}

/// The question for an assistant on this computer: a line for the program `screenshot-assistants`. The parts of its
/// answer go to `TranslationAnswer.hear`.
#[uniffi::export]
pub fn translation_question(job: &TranslationJob) -> Vec<u8> {
    screenshot_translate::question(job)
}

/// Asks for the models to choose from. `translation_models` reads the answer.
#[uniffi::export]
pub fn translation_models_request(
    provider: TranslationProvider,
    endpoint: &str,
) -> Result<TranslationRequest, TranslationEndpointError> {
    screenshot_translate::models_request(provider, endpoint)
}

/// A model to choose.
#[uniffi::remote(Record)]
pub struct TranslationModel {
    /// What a request needs.
    pub id: String,
    /// What people read.
    pub name: String,
}

/// Reads the list of models, without those that cannot translate. Empty if there is no list in the answer.
#[uniffi::export]
pub fn translation_models(provider: TranslationProvider, body: &[u8]) -> Vec<TranslationModel> {
    screenshot_translate::models(provider, body)
}

/// Why a service has not translated anything, or has stopped in the middle. Never contains any text of the answer.
#[uniffi::remote(Enum)]
pub enum TranslationFailure {
    /// The service does not accept the key, or not for this.
    BadKey,
    /// The account is out of money, or has reached the limit that its owner has set.
    NoCredit,
    /// Too many requests or too much text in a short time. The seconds are how long to wait, if the service says so.
    TooManyRequests {
        seconds: Option<u32>,
    },
    UnknownModel,
    /// The service has too much to do, or a problem of its own.
    Overloaded,
    /// The image and the texts are more than the model takes.
    TooLarge,
    /// The service does not want to translate this.
    Refused,
    /// There was an answer, but no translation in it.
    NoAnswer,
    /// Anything else, with the status of HTTP. It is 0 if the error came later, in the middle of the stream.
    Other {
        status: u16,
    },
}

/// Reads an answer whose status is not 200. `retry_after` is the header of that name.
#[uniffi::export]
pub fn translation_failure(status: u16, body: &[u8], retry_after: Option<String>) -> TranslationFailure {
    TranslationFailure::new(status, body, retry_after.as_deref())
}

/// A translation that has passed all checks. Its markers are still there, so `restore_translation` comes next.
#[uniffi::remote(Record)]
pub struct TranslationItem {
    pub id: u32,
    pub text: String,
}

/// The answer to a request while it arrives. It hands out every translation as soon as it is complete. Everything that
/// does not match its source is left out, and stays among the missing ones.
#[derive(Debug, uniffi::Object)]
pub struct TranslationAnswer {
    answer: Mutex<Answer>,
}

impl TranslationAnswer {
    fn answer(&self) -> MutexGuard<'_, Answer> {
        self.answer.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[uniffi::export]
impl TranslationAnswer {
    /// The blocks are those of the request.
    #[uniffi::constructor]
    pub fn new(provider: TranslationProvider, blocks: Vec<TranslationBlock>) -> Self {
        Self { answer: Mutex::new(Answer::new(provider, &blocks)) }
    }

    /// Takes the next bytes, which may end anywhere, and returns the translations that are complete now.
    pub fn push(&self, bytes: &[u8]) -> Vec<TranslationItem> {
        self.answer().push(bytes)
    }

    /// Takes the next part of what an assistant says, and returns the translations that are complete now.
    pub fn hear(&self, text: &str) -> Vec<TranslationItem> {
        self.answer().hear(text)
    }

    /// The connection has ended. Returns the translations that were waiting for that, such as all of an answer that was
    /// no stream.
    pub fn finish(&self) -> Vec<TranslationItem> {
        self.answer().finish()
    }

    /// The blocks without a translation so far, for the one repetition.
    pub fn missing(&self) -> Vec<u32> {
        self.answer().missing()
    }

    /// Why there is less than there should be. This may be so although there are some translations.
    pub fn failure(&self) -> Option<TranslationFailure> {
        self.answer().failure()
    }

    /// Whether nothing more is going to come, so that the connection can be closed.
    pub fn is_over(&self) -> bool {
        self.answer().is_over()
    }
}

/// Turns simplified Chinese into the characters and words that are used in Taiwan. Everything else stays as it is.
#[uniffi::export]
pub fn to_traditional(text: &str) -> String {
    screenshot_translate::to_traditional(text)
}

/// Turns Chinese as it is written in Taiwan into the characters and words of mainland China. Everything else stays as
/// it is.
#[uniffi::export]
pub fn to_simplified(text: &str) -> String {
    screenshot_translate::to_simplified(text)
}

/// A language to translate into.
#[uniffi::remote(Record)]
pub struct TranslationLanguage {
    /// BCP 47.
    pub tag: String,
    /// In the language itself.
    pub name: String,
}

/// The languages to choose from.
#[uniffi::export]
pub fn translation_languages() -> Vec<TranslationLanguage> {
    screenshot_translate::languages()
}

/// Whether two tags mean the same for a translation: `zh-TW` and `zh-Hant` do, and so do `en-US` and `en-GB`. `zh` on
/// its own is either way of writing Chinese.
#[uniffi::export]
pub fn is_same_language(one: &str, other: &str) -> bool {
    screenshot_translate::is_same(one, other)
}

/// The language that a text is written in, as far as its letters and its most common words tell. For Chinese this is
/// `zh-Hant` or `zh-Hans`, or `zh` if every character is the same in both.
#[uniffi::export]
pub fn main_language(text: &str) -> Option<String> {
    screenshot_translate::main_language(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_goes_out_and_comes_back() {
        let source =
            TranslationBlock { id: 1, kind: TranslationKind::Button, text: "Save as a.pdf".into(), max_chars: 0 };
        let prepared = prepare_translation(vec![source.clone()], Vec::new());
        let [PreparedTranslation::Text { text, kept }] = &prepared[..] else { panic!("{prepared:?}") };
        let blocks = vec![TranslationBlock { text: text.clone(), ..source }];
        let job =
            TranslationJob { target: "zh-Hant".into(), blocks: blocks.clone(), glossary: Vec::new(), image: None };
        let endpoint = default_translation_endpoint(TranslationProvider::OpenAi);
        let request = translation_request(TranslationProvider::OpenAi, &endpoint, "model", &job).unwrap();
        assert!(!request.body.is_empty());

        let answer = TranslationAnswer::new(TranslationProvider::OpenAi, blocks);
        assert_eq!(answer.missing(), [1]);
        assert!(answer.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"items\\\":[\"}}]}\n\n").is_empty());
        let item = r#"data: {"choices":[{"delta":{"content":"{\"id\":1,\"text\":\"另存為 ⟦1⟧\"}]}"}}]}"#;
        let items = answer.push(format!("{item}\n\n").as_bytes());
        assert_eq!(restore_translation(&items[0].text, kept.clone()).as_deref(), Some("另存為 a.pdf"));
        assert!(answer.is_over() && answer.finish().is_empty() && answer.failure().is_none());
    }

    #[test]
    fn an_unsafe_address_gets_nothing() {
        let error = translation_models_request(TranslationProvider::Gemini, "http://example.com").unwrap_err();
        assert_eq!(error, TranslationEndpointError::NotEncrypted);
    }
}
