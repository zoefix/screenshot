//! What comes back from a service.

mod check;
mod events;
mod formats;
mod items;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::mem;

use serde_json::Value;

use crate::{Block, Failure, Protocol};
use check::checked;
use events::Events;
use items::Items;

/// The most that is read of an answer, in bytes. What a model thinks comes along with it, a few letters at a time and with
/// hundreds of bytes around them, and some do so for minutes.
const MAX_SIZE: usize = 64 * 1024 * 1024;
/// The most that is kept of it: the text that it has written, or an answer that is no stream.
const MAX_TEXT: usize = 4 * 1024 * 1024;
const MAX_WHOLE: usize = 16 * 1024 * 1024;

/// A translation that has passed all checks. Its markers are still there, so `restore` comes next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: u32,
    pub text: String,
}

/// The answer to a request while it arrives. It hands out every translation as soon as it is complete. Everything that
/// does not match its source is left out, and stays among the missing ones.
#[derive(Debug)]
pub struct Answer {
    protocol: Protocol,
    /// The texts without a translation so far.
    open: BTreeMap<u32, String>,
    form: Form,
    items: Items,
    size: usize,
    /// How much text of the model has been there so far.
    length: usize,
    has_items: bool,
    failure: Option<Failure>,
    is_over: bool,
}

/// Some compatible services ignore the wish for a stream.
#[derive(Debug)]
enum Form {
    Unknown,
    Stream(Events),
    Plain(Vec<u8>),
}

impl Answer {
    /// The blocks are those of the request.
    pub fn new(protocol: Protocol, blocks: &[Block]) -> Self {
        Self {
            protocol,
            open: blocks.iter().map(|block| (block.id, block.text.clone())).collect(),
            form: Form::Unknown,
            items: Items::default(),
            size: 0,
            length: 0,
            has_items: false,
            failure: None,
            is_over: false,
        }
    }

    /// Takes the next bytes, which may end anywhere, and returns the translations that are complete now.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Item> {
        if self.is_over() {
            return Vec::new();
        }
        let bytes = &bytes[..bytes.len().min(MAX_SIZE - self.size)];
        self.size += bytes.len();
        let mut found = Vec::new();
        for event in self.events(bytes) {
            found.extend(self.read(&event));
        }
        let is_whole = matches!(&self.form, Form::Plain(answer) if answer.len() > MAX_WHOLE);
        if self.size == MAX_SIZE || is_whole {
            self.end_too_long();
        }
        found
    }

    /// Takes the next part of what a model says when there is nothing around it, as with the assistants on this computer.
    pub fn hear(&mut self, text: &str) -> Vec<Item> {
        if self.is_over() {
            return Vec::new();
        }
        self.found(text)
    }

    /// The connection has ended. Returns the translations that were waiting for that, such as all of an answer that was
    /// no stream.
    pub fn finish(&mut self) -> Vec<Item> {
        let rest = match mem::replace(&mut self.form, Form::Unknown) {
            Form::Unknown => None,
            Form::Stream(mut events) => events.finish(),
            Form::Plain(answer) => Some(answer),
        };
        let found = rest.map(|rest| self.read(&rest)).unwrap_or_default();
        self.is_over = true;
        if !self.has_items && !self.open.is_empty() {
            self.failure = self.failure.or(Some(Failure::NoAnswer));
        }
        found
    }

    /// The blocks without a translation so far, for the one repetition.
    pub fn missing(&self) -> Vec<u32> {
        self.open.keys().copied().collect()
    }

    /// Why there is less than there should be. This may be so although there are some translations.
    pub fn failure(&self) -> Option<Failure> {
        self.failure
    }

    /// Whether nothing more is going to come, so that the connection can be closed.
    pub fn is_over(&self) -> bool {
        self.is_over || self.open.is_empty()
    }

    /// Finds out in which form the answer comes, and cuts it into events.
    fn events(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut bytes = bytes;
        if let Form::Unknown = self.form {
            // There may be spaces or a byte order mark in front.
            let is_nothing = |byte: &u8| byte.is_ascii_whitespace() || b"\xEF\xBB\xBF".contains(byte);
            let Some(start) = bytes.iter().position(|byte| !is_nothing(byte)) else { return Vec::new() };
            bytes = &bytes[start..];
            self.form = match bytes[0] {
                b'{' | b'[' => Form::Plain(Vec::new()),
                _ => Form::Stream(Events::default()),
            };
        }
        match &mut self.form {
            Form::Unknown => Vec::new(),
            Form::Stream(events) => events.push(bytes),
            Form::Plain(answer) => {
                answer.extend_from_slice(bytes);
                Vec::new()
            }
        }
    }

    /// Reads the data of an event, or an answer that is no stream.
    fn read(&mut self, data: &[u8]) -> Vec<Item> {
        if data == b"[DONE]" {
            self.is_over = true;
            return Vec::new();
        }
        let Ok(event) = serde_json::from_slice::<Value>(data) else {
            self.items.skip();
            return Vec::new();
        };
        let message = formats::read(self.protocol, &event);
        self.is_over |= message.is_last || message.failure.is_some();
        self.failure = self.failure.or(message.failure);
        self.found(&message.text)
    }

    /// Nobody writes as much as this. Asking again would only lead here once more.
    fn end_too_long(&mut self) {
        self.failure = self.failure.or(Some(Failure::TooLarge));
        self.is_over = true;
    }

    fn found(&mut self, text: &str) -> Vec<Item> {
        self.length += text.len();
        if self.length > MAX_TEXT {
            self.end_too_long();
            return Vec::new();
        }
        let items = self.items.push(text);
        let found: Vec<Item> = items.into_iter().filter_map(|(id, text)| self.accept(id, &text)).collect();
        self.has_items |= !found.is_empty();
        found
    }

    /// Only a block that is still open can get a translation, so neither unknown nor doubled ids come through.
    fn accept(&mut self, id: u32, text: &str) -> Option<Item> {
        let text = checked(self.open.get(&id)?, text)?;
        self.open.remove(&id);
        Some(Item { id, text })
    }
}
