use serde::Deserialize;

/// Longer than any item that passes the checks, even if every character is written as `\u0000`.
const MAX_LENGTH: usize = 64 * 1024;
const MAX_ITEMS: usize = 5_000;

/// Finds the items in the text of a model while it is still writing. Everything around them does not matter, such as
/// the list that they are in, a code fence, or what the model says in front of it.
#[derive(Debug, Default)]
pub(super) struct Items {
    /// The innermost object that is open.
    object: Option<String>,
    is_quoted: bool,
    is_escaped: bool,
    /// Whether a part of the object is missing.
    is_broken: bool,
    is_thinking: bool,
    /// How much of `<think>` or `</think>` has been there so far.
    matched: usize,
    count: usize,
}

#[derive(Deserialize)]
struct Item {
    id: Id,
    text: String,
}

/// Models that are not bound to a form write numbers as texts now and then.
#[derive(Deserialize)]
#[serde(untagged)]
enum Id {
    Number(u32),
    Text(String),
}

impl Items {
    /// Takes the next part of the text, and returns every item that is complete now.
    pub fn push(&mut self, text: &str) -> Vec<(u32, String)> {
        text.chars().filter_map(|letter| self.add(letter)).collect()
    }

    /// Something has got lost, so what is open now cannot be trusted.
    pub fn skip(&mut self) {
        self.is_broken = true;
    }

    fn add(&mut self, letter: char) -> Option<(u32, String)> {
        let Some(object) = &mut self.object else {
            if !self.think(letter) && letter == '{' && self.count < MAX_ITEMS {
                self.open();
            }
            return None;
        };
        if object.len() < MAX_LENGTH {
            object.push(letter);
        } else {
            self.is_broken = true;
        }
        match letter {
            _ if self.is_escaped => self.is_escaped = false,
            '\\' if self.is_quoted => self.is_escaped = true,
            '"' => self.is_quoted = !self.is_quoted,
            _ if self.is_quoted => {}
            '{' => self.open(),
            '}' => return self.close(),
            _ => {}
        }
        None
    }

    fn open(&mut self) {
        self.object = Some("{".to_owned());
        self.is_broken = false;
    }

    fn close(&mut self) -> Option<(u32, String)> {
        let object = self.object.take().filter(|_| !self.is_broken)?;
        self.count += 1;
        let Item { id, text } = serde_json::from_str(&object).ok()?;
        let id = match id {
            Id::Number(id) => id,
            Id::Text(id) => id.trim().parse().ok()?,
        };
        Some((id, text))
    }

    /// Follows `<think>…</think>`, where some models write about the answer first. Returns whether that is going on.
    fn think(&mut self, letter: char) -> bool {
        let mark = if self.is_thinking { "</think>" } else { "<think>" };
        self.matched =
            if mark[self.matched..].starts_with(letter) { self.matched + 1 } else { usize::from(letter == '<') };
        if self.matched == mark.len() {
            self.is_thinking = !self.is_thinking;
            self.matched = 0;
        }
        self.is_thinking
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(text: &str) -> Vec<(u32, String)> {
        Items::default().push(text)
    }

    fn item(id: u32, text: &str) -> (u32, String) {
        (id, text.to_owned())
    }

    #[test]
    fn an_item_is_there_as_soon_as_it_ends() {
        let mut items = Items::default();
        assert!(items.push("{\"items\":[{\"id\":1,\"te").is_empty());
        assert!(items.push("xt\":\"開始\"").is_empty());
        assert_eq!(items.push("}"), [item(1, "開始")]);
        assert_eq!(items.push(",{\"id\":2,\"text\":\"a\"},{\"id\":3,\"text\":\"b\"},{"), [item(2, "a"), item(3, "b")]);
        assert!(items.push("\"id\":4}]}").is_empty());
    }

    #[test]
    fn braces_and_quotes_in_a_text_do_no_harm() {
        let text = "a \\\"}{\\\\ \\u007B \\\\\\\"";
        assert_eq!(items(&format!("{{\"id\":1,\"text\":\"{text}\"}}")), [item(1, "a \"}{\\ { \\\"")]);
        let nested = "{\"id\":2,\"text\":\"{\\\"id\\\":3,\\\"text\\\":\\\"x\\\"}\"}";
        assert_eq!(items(nested), [item(2, "{\"id\":3,\"text\":\"x\"}")]);
    }

    #[test]
    fn what_stands_around_the_items_does_not_matter() {
        let list = "{\"items\":[{\"id\":1,\"text\":\"a\"}]}";
        for text in [
            format!("Here is \"the\" JSON:\n```json\n{list}\n```\nDone."),
            format!("<think>Something like {{\"id\":1,\"text\":\"x\"}} or \"{{</think>\n{list}"),
            format!("<<think>{{</thin></think>{list}"),
            format!("Use {{braces}} and {{\"id\":1}}: {list}"),
            "[{\"id\":1,\"text\":\"a\"}]".to_owned(),
            "{ \"text\" : \"a\" , \"note\" : [1, null] , \"id\" : \"1\" }".to_owned(),
        ] {
            assert_eq!(items(&text), [item(1, "a")], "{text}");
        }
    }

    #[test]
    fn anything_else_is_no_item() {
        for text in [
            "",
            "{}",
            "{\"id\":1}",
            "{\"text\":\"a\"}",
            "{\"id\":1,\"text\":null}",
            "{\"id\":-1,\"text\":\"a\"}",
            "{\"id\":1.5,\"text\":\"a\"}",
            "{\"id\":4294967296,\"text\":\"a\"}",
            "{\"id\":\"one\",\"text\":\"a\"}",
            "{\"id\":1,\"id\":2,\"text\":\"a\"}",
            "{\"id\":1,\"text\":\"\\ud800\"}",
            "{\"id\":1,\"text\":\"a\n\"}",
            "{\"id\":1,\"text\":\"a\"",
            "{\"id\":1,\"text\":\"a}",
            "{'id':1,'text':'a'}",
            "<think>{\"id\":1,\"text\":\"a\"}",
        ] {
            assert!(items(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn only_the_broken_item_is_lost() {
        let mut items = Items::default();
        items.push("[{\"id\":1,\"text\":\"a");
        items.skip();
        assert!(items.push("b\"}").is_empty());
        assert_eq!(items.push(",{\"id\":2,\"text\":\"c\"}"), [item(2, "c")]);
    }

    #[test]
    fn hostile_texts_need_little_memory() {
        let mut items = Items::default();
        items.push("{\"id\":1,\"text\":\"");
        for _ in 0..100 {
            items.push(&"x".repeat(MAX_LENGTH / 10));
        }
        assert!(items.object.as_ref().is_some_and(|object| object.capacity() <= 4 * MAX_LENGTH));
        assert_eq!(items.push("\"} {\"id\":2,\"text\":\"a\"}"), [item(2, "a")]);

        let mut items = Items::default();
        assert!(items.push(&"{".repeat(100_000)).is_empty());
        assert!(items.push(&"{\"id\":[".repeat(1_000)).is_empty());
        assert!(items.push(&format!("{}1{}}}", "[".repeat(10_000), "]".repeat(10_000))).is_empty());
        assert_eq!(items.push("{\"id\":3,\"text\":\"b\"}"), [item(3, "b")]);

        let many = "{\"id\":1,\"text\":\"a\"}".repeat(MAX_ITEMS + 10);
        assert_eq!(Items::default().push(&many).len(), MAX_ITEMS);
    }
}
