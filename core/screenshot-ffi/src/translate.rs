//! Translating with models, exported through UniFFI.
//!
//! The types belong to `screenshot-translate`. Their declarations are repeated here only to describe them to UniFFI,
//! under longer names, because in Swift everything in the core lives side by side.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use screenshot_translate::{
    Answer, Block as TranslationBlock, Effort as TranslationEffort, EndpointError as TranslationEndpointError,
    ExtrasError as TranslationExtrasError, Failure as TranslationFailure, Image as TranslationImage,
    Inquiry as TranslationInquiry, Item as TranslationItem, Job as TranslationJob, KeyPlace as TranslationKeyPlace,
    Kind as TranslationKind, Language as TranslationLanguage, Model as TranslationModel, Page as TranslationModelPage,
    Prepared as PreparedTranslation, Protocol as TranslationProtocol, Region as TranslationRegion,
    Request as TranslationRequest, Term as TranslationTerm, Traits as TranslationTraits, Way as TranslationWay,
    Wish as TranslationWish, Wishes as TranslationWishes,
};

/// The language in which a service is spoken to.
#[uniffi::remote(Enum)]
pub enum TranslationProtocol {
    /// Chat Completions of OpenAI, which nearly every service understands.
    Chat,
    /// Responses, the newer one of OpenAI. Some of its models speak nothing else.
    Responses,
    /// Messages of Anthropic, which many other services understand as well.
    Messages,
    /// Interactions of Google.
    Interactions,
}

/// Where a service is run. Keys of one place do not work in another.
#[uniffi::remote(Enum)]
pub enum TranslationRegion {
    World,
    China,
    UnitedStates,
}

/// A way to talk to a service.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TranslationLine {
    pub protocol: TranslationProtocol,
    /// Empty if it comes from the user.
    pub endpoint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TranslationSite {
    pub region: TranslationRegion,
    /// The usual one comes first.
    pub lines: Vec<TranslationLine>,
    /// Where people get a key. Empty if nobody needs one.
    pub key_page: String,
}

/// A service that the user can choose.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TranslationService {
    /// What the preferences call it.
    pub id: String,
    /// The same in every language. Empty for the one whose address comes from the user.
    pub name: String,
    pub sites: Vec<TranslationSite>,
    /// A program on this computer.
    pub is_local: bool,
    /// Whether nobody gets an answer without a key.
    pub needs_key: bool,
}

/// All services, in the order to offer them.
#[uniffi::export]
pub fn translation_services() -> Vec<TranslationService> {
    let line = |line: &screenshot_translate::Line| TranslationLine {
        protocol: line.protocol,
        endpoint: line.endpoint.to_owned(),
    };
    let site = |site: &screenshot_translate::Site| TranslationSite {
        region: site.region,
        lines: site.lines.iter().map(line).collect(),
        key_page: site.key_page.to_owned(),
    };
    let service = |service: &screenshot_translate::Service| TranslationService {
        id: service.id.to_owned(),
        name: service.name.to_owned(),
        sites: service.sites.iter().map(site).collect(),
        is_local: service.is_local,
        needs_key: service.needs_key,
    };
    screenshot_translate::SERVICES.iter().map(service).collect()
}

/// The protocol that an address is meant for, when somebody has copied it from somewhere.
#[uniffi::export]
pub fn translation_protocol(address: &str) -> TranslationProtocol {
    screenshot_translate::protocol_of(address)
}

/// How long a model thinks, from the quickest to the most thorough one. No model knows all of them.
#[uniffi::remote(Enum)]
pub enum TranslationEffort {
    Off,
    /// For models that can only be told whether to think.
    On,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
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

/// How much of the beginning of each line is code, in UTF-16 units. The lines are near each other, and tell it together.
#[uniffi::export]
pub fn code_lengths(lines: Vec<String>) -> Vec<u32> {
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let lengths = screenshot_translate::code_lengths(&lines);
    std::iter::zip(lines, lengths).map(|(line, end)| line[..end].encode_utf16().count() as u32).collect()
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

/// Where a model is, and how to talk to it.
#[uniffi::remote(Record)]
pub struct TranslationWay {
    /// What the list of services calls it. Its habits are looked up by the address if it is none of those.
    pub service: String,
    pub protocol: TranslationProtocol,
    /// The version and what comes behind it may be missing.
    pub endpoint: String,
    pub model: String,
}

/// How the user wants it. Whatever is not set is up to the app.
#[uniffi::remote(Record)]
pub struct TranslationWishes {
    pub effort: Option<TranslationEffort>,
    /// What the service has said about this model.
    pub efforts: Option<Vec<TranslationEffort>>,
    pub temperature: Option<f64>,
    /// The longest answer in tokens, thoughts included.
    pub limit: Option<u32>,
    /// More fields for the body, as a JSON object.
    pub extras: String,
    /// What has turned out not to work with this model.
    pub without: Vec<TranslationWish>,
}

/// A part of a request that not every model, service or account accepts.
#[uniffi::remote(Enum)]
pub enum TranslationWish {
    Image,
    /// That the answer has a certain form.
    Form,
    Effort,
    Temperature,
    Limit,
    Extras,
    /// That the answer comes bit by bit.
    Stream,
}

/// A header with the key behind a prefix.
#[uniffi::remote(Record)]
pub struct TranslationKeyPlace {
    pub header: String,
    pub prefix: String,
}

/// A request that is complete except for the key.
#[uniffi::remote(Record)]
pub struct TranslationRequest {
    pub url: String,
    pub headers: HashMap<String, String>,
    /// Everywhere that the key belongs.
    pub keys: Vec<TranslationKeyPlace>,
    /// A request without a body is a GET, any other one a POST.
    pub body: Vec<u8>,
    /// What there is in it that the service may not accept.
    pub wishes: Vec<TranslationWish>,
    /// How long the model is to think. Nothing if that is up to the model.
    pub effort: Option<TranslationEffort>,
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

/// Asks for the translation of a job. `TranslationAnswer` reads what comes back.
///
/// If the service calls the request wrong, with status 400 or 422, ask again without one of its `wishes`:
/// `translation_complaint` may tell which.
#[uniffi::export]
pub fn translation_request(
    way: &TranslationWay,
    job: &TranslationJob,
    wishes: &TranslationWishes,
) -> Result<TranslationRequest, TranslationEndpointError> {
    screenshot_translate::request(way, job, wishes)
}

/// The part of a request that a service has refused, if it says so. This is a guess, and only good for deciding what to
/// leave out first.
#[uniffi::export]
pub fn translation_complaint(body: &[u8]) -> Option<TranslationWish> {
    screenshot_translate::complaint(body)
}

/// Why nothing can be added to a request.
#[uniffi::remote(Error)]
pub enum TranslationExtrasError {
    /// This is no object in JSON.
    Malformed,
    /// The app needs this field for itself.
    Reserved { name: String },
}

/// Whether a text can be added to a request. An empty one adds nothing.
#[uniffi::export]
pub fn check_translation_extras(text: &str) -> Result<(), TranslationExtrasError> {
    screenshot_translate::check_extras(text)
}

/// The question for an assistant on this computer: a line for the program `screenshot-assistants`. The parts of its
/// answer go to `TranslationAnswer.hear`.
#[uniffi::export]
pub fn translation_question(job: &TranslationJob) -> Vec<u8> {
    screenshot_translate::question(job)
}

/// What can be asked about a service before it translates.
#[uniffi::remote(Record)]
pub struct TranslationInquiry {
    /// For a service that shows its list to everybody: the answer tells whether the key is right.
    pub key: Option<TranslationRequest>,
    /// For the models to choose from, in the order to try. `translation_models` reads the answers.
    pub lists: Vec<TranslationRequest>,
    /// For what the model of the way can do, if the list does not say it. `translation_traits` reads the answer.
    pub model: Option<TranslationRequest>,
}

#[uniffi::export]
pub fn translation_inquiry(way: &TranslationWay) -> Result<TranslationInquiry, TranslationEndpointError> {
    screenshot_translate::inquiry(way)
}

/// What a model can do. Nothing for what nobody has said.
#[uniffi::remote(Record)]
pub struct TranslationTraits {
    /// It understands images.
    pub sees: Option<bool>,
    /// How long it can be asked to think. Empty if there is no choice.
    pub efforts: Option<Vec<TranslationEffort>>,
}

/// A model to choose.
#[uniffi::remote(Record)]
pub struct TranslationModel {
    /// What a request needs.
    pub id: String,
    /// What people read.
    pub name: String,
    pub traits: TranslationTraits,
}

/// A part of a list of models.
#[uniffi::remote(Record)]
pub struct TranslationModelPage {
    /// The youngest ones first, as far as the service says how old they are.
    pub models: Vec<TranslationModel>,
    /// Asks for the next part.
    pub next: Option<TranslationRequest>,
    /// The answer was no list, but an error in spite of its status.
    pub failure: Option<TranslationFailure>,
}

/// Reads the answer to one of the lists, without the models that cannot translate. `asked` is its address.
#[uniffi::export]
pub fn translation_models(way: &TranslationWay, asked: &str, body: &[u8]) -> TranslationModelPage {
    screenshot_translate::models(way, asked, body)
}

/// Reads the answer about a single model.
#[uniffi::export]
pub fn translation_traits(way: &TranslationWay, body: &[u8]) -> TranslationTraits {
    screenshot_translate::traits(way, body)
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
pub fn translation_failure(
    way: TranslationWay,
    status: u16,
    body: &[u8],
    retry_after: Option<String>,
) -> TranslationFailure {
    TranslationFailure::new(&way, status, body, retry_after.as_deref())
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
    pub fn new(protocol: TranslationProtocol, blocks: Vec<TranslationBlock>) -> Self {
        Self { answer: Mutex::new(Answer::new(protocol, &blocks)) }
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

/// Puts the right characters in the place of those that a model has written the way of the other side of the strait.
#[uniffi::export]
pub fn unmixed_chinese(text: &str, is_traditional: bool) -> String {
    screenshot_translate::unmixed(text, is_traditional)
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

    fn way(service: &str, endpoint: &str) -> TranslationWay {
        let protocol = TranslationProtocol::Chat;
        TranslationWay { service: service.into(), protocol, endpoint: endpoint.into(), model: "model".into() }
    }

    #[test]
    fn a_text_goes_out_and_comes_back() {
        let source =
            TranslationBlock { id: 1, kind: TranslationKind::Button, text: "Save as a.pdf".into(), max_chars: 0 };
        let prepared = prepare_translation(vec![source.clone()], Vec::new());
        let [PreparedTranslation::Text { text, kept }] = &prepared[..] else { panic!("{prepared:?}") };
        let blocks = vec![TranslationBlock { text: text.clone(), ..source }];
        let job =
            TranslationJob { target: "zh-Hant".into(), blocks: blocks.clone(), glossary: Vec::new(), image: None };
        let service = translation_services().remove(3);
        let way = way(&service.id, &service.sites[0].lines[0].endpoint);
        let request = translation_request(&way, &job, &TranslationWishes::default()).unwrap();
        assert!(!request.body.is_empty() && request.keys[0].prefix == "Bearer ");
        assert_eq!(translation_complaint(b"{\"error\":{\"param\":\"stream\"}}"), Some(TranslationWish::Stream));

        let answer = TranslationAnswer::new(way.protocol, blocks);
        assert_eq!(answer.missing(), [1]);
        assert!(answer.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"items\\\":[\"}}]}\n\n").is_empty());
        let item = r#"data: {"choices":[{"delta":{"content":"{\"id\":1,\"text\":\"另存為 ⟦1⟧\"}]}"}}]}"#;
        let items = answer.push(format!("{item}\n\n").as_bytes());
        assert_eq!(restore_translation(&items[0].text, kept.clone()).as_deref(), Some("另存為 a.pdf"));
        assert!(answer.is_over() && answer.finish().is_empty() && answer.failure().is_none());
    }

    #[test]
    fn a_service_is_asked_for_its_models() {
        let way = way("deepseek", "https://api.deepseek.com/v1");
        let inquiry = translation_inquiry(&way).unwrap();
        let page = translation_models(&way, &inquiry.lists[0].url, br#"{"data":[{"id":"deepseek-flash"}]}"#);
        assert_eq!((page.models[0].id.as_str(), &page.next, page.failure), ("deepseek-flash", &None, None));
        assert_eq!(translation_traits(&way, b"{\"supports_image_in\":true}").sees, Some(true));
        assert_eq!(translation_protocol("https://api.deepseek.com/anthropic"), TranslationProtocol::Messages);
        assert_eq!(check_translation_extras("["), Err(TranslationExtrasError::Malformed));
    }

    #[test]
    fn an_unsafe_address_gets_nothing() {
        let error = translation_inquiry(&way("custom", "http://example.com")).unwrap_err();
        assert_eq!(error, TranslationEndpointError::NotEncrypted);
    }
}
