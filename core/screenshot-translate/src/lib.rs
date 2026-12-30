//! Translating with models: what is sent to them, and what of their answers can be trusted.
//!
//! Nothing here opens a connection, reads a file or sees a key. The platform sends the bytes of a request, and brings
//! back those of the answer.

mod answer;
mod chinese;
mod endpoint;
mod failure;
mod job;
mod languages;
mod letters;
mod markers;
mod models;
mod numbers;
mod protect;
mod provider;
mod request;

pub use answer::{Answer, Item};
pub use chinese::{to_simplified, to_traditional};
pub use endpoint::EndpointError;
pub use failure::Failure;
pub use job::{Block, Image, Job, Kind, Term};
pub use languages::{Language, is_same, languages, main_language};
pub use markers::restore;
pub use models::{Model, models};
pub use protect::{Prepared, prepare};
pub use provider::Provider;
pub use request::{INSTRUCTIONS, Request, models_request, plain_request, question, request, schema};
