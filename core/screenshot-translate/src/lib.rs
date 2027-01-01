//! Translating with models: what is sent to them, and what of their answers can be trusted.
//!
//! Nothing here opens a connection, reads a file or sees a key. The platform sends the bytes of a request, and brings
//! back those of the answer.

mod answer;
mod chinese;
mod complaint;
mod effort;
mod endpoint;
mod failure;
mod house;
mod job;
mod languages;
mod letters;
mod markers;
mod models;
mod numbers;
mod protect;
mod protocol;
mod request;
mod services;

pub use answer::{Answer, Item};
pub use chinese::{to_simplified, to_traditional, unmixed};
pub use complaint::complaint;
pub use effort::Effort;
pub use endpoint::{EndpointError, Place, place_of};
pub use failure::Failure;
pub use job::{Block, Image, Job, Kind, Term};
pub use languages::{Language, is_same, languages, main_language};
pub use markers::restore;
pub use models::{Inquiry, Model, Page, Traits, inquiry, models, traits};
pub use protect::{Prepared, code_lengths, prepare};
pub use protocol::Protocol;
pub use request::{
    ExtrasError, INSTRUCTIONS, KeyPlace, Request, Way, Wish, Wishes, check_extras, question, request, schema,
};
pub use services::{Line, Region, SERVICES, Service, Site, protocol_of};
