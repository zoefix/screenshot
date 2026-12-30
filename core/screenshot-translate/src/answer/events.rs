use std::mem;

/// Longer than any event. The rest of such a one is left out, so nobody can read it as JSON.
const MAX_EVENT: usize = 4 * 1024 * 1024;

/// Cuts a stream of server-sent events into the data of the single events.
#[derive(Debug, Default)]
pub(super) struct Events {
    line: Vec<u8>,
    data: Vec<u8>,
    is_after_return: bool,
}

impl Events {
    /// Takes the next bytes, which may end anywhere, and returns the data of every event that is complete now.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut events = Vec::new();
        for &byte in bytes {
            // A line ends with \n, \r or \r\n.
            let is_second_half = byte == b'\n' && self.is_after_return;
            self.is_after_return = byte == b'\r';
            match byte {
                _ if is_second_half => {}
                b'\n' | b'\r' => events.extend(self.end_line()),
                _ if self.line.len() + self.data.len() < MAX_EVENT => self.line.push(byte),
                _ => {}
            }
        }
        events
    }

    /// Returns the last event if the stream has ended right behind it, without the empty line that belongs there.
    pub fn finish(&mut self) -> Option<Vec<u8>> {
        self.end_line().or_else(|| self.end_line())
    }

    fn end_line(&mut self) -> Option<Vec<u8>> {
        let line = mem::take(&mut self.line);
        if line.is_empty() {
            let data = mem::take(&mut self.data);
            return (!data.is_empty()).then_some(data);
        }
        // The other lines are comments, or say what is in the data as well.
        if let Some(data) = line.strip_prefix(b"data:") {
            if !self.data.is_empty() {
                self.data.push(b'\n');
            }
            self.data.extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(stream: &str) -> Vec<String> {
        let mut events = Events::default();
        let mut data = events.push(stream.as_bytes());
        data.extend(events.finish());
        data.into_iter().map(|data| String::from_utf8(data).unwrap()).collect()
    }

    #[test]
    fn an_empty_line_ends_an_event() {
        assert_eq!(events("data: a\n\ndata: b\n\n"), ["a", "b"]);
        assert_eq!(events("event: ping\ndata: {}\nid: 7\n\n: comment\n\ndata:b\n\n"), ["{}", "b"]);
        assert_eq!(events("data: a\ndata:  b\n\n"), ["a\n b"]);
        assert!(events("\n\n\nevent: ping\n\nretry: 5\n\n").is_empty());
    }

    #[test]
    fn lines_may_end_in_three_ways() {
        for end in ["\n", "\r", "\r\n"] {
            assert_eq!(events(&format!("data: a{end}{end}data: b{end}data: c{end}{end}")), ["a", "b\nc"], "{end:?}");
        }
    }

    #[test]
    fn the_last_event_needs_no_end() {
        assert_eq!(events("data: a\n\ndata: b\n"), ["a", "b"]);
        assert_eq!(events("data: a\n\ndata: b"), ["a", "b"]);
    }

    #[test]
    fn a_return_may_be_cut_off_from_its_line_feed() {
        let mut events = Events::default();
        assert_eq!(events.push(b"data: a\r"), Vec::<Vec<u8>>::new());
        assert_eq!(events.push(b"\n\r"), [b"a"]);
        assert_eq!(events.push(b"\ndata: b\r\n\r\n"), [b"b"]);
    }
}
