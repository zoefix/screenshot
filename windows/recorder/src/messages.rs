//! Talks with the program that stays open, over the standard input and output.

use std::io::{self, BufRead, Write};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::{self, JoinHandle};

use screenshot_recording::{FromRecorder, ToRecorder};
use screenshot_settings::{read_message, write_message};

/// So many messages may wait for somebody to read them.
const MOST_WAITING: usize = 64;

/// Hands on every message that comes in. Returns when there will be no more.
pub fn listen(input: &mut impl BufRead, mut hand_on: impl FnMut(ToRecorder)) {
    loop {
        match read_message(input) {
            Ok(Some(message)) => hand_on(message),
            Ok(None) => return,
            // The next line may be all right again.
            Err(error) if matches!(error.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) => {}
            Err(_) => return,
        }
    }
}

/// A message, and the bytes that come behind it.
type Letter = (FromRecorder, Vec<u8>);

/// Says something without waiting until somebody reads it.
#[derive(Debug)]
pub struct Teller {
    letters: SyncSender<Letter>,
    thread: JoinHandle<()>,
}

impl Teller {
    pub fn start(output: impl Write + Send + 'static) -> Self {
        let (letters, inbox) = mpsc::sync_channel(MOST_WAITING);
        let thread = thread::spawn(move || deliver(output, &inbox));
        Self { letters, thread }
    }

    pub fn tell(&self, message: FromRecorder) {
        self.tell_with(message, Vec::new());
    }

    pub fn tell_with(&self, message: FromRecorder, bytes: Vec<u8>) {
        // Nobody reads it any more if this fails, and then the input ends as well.
        let _ = self.letters.send((message, bytes));
    }

    /// Something that comes again and again, and may get lost.
    pub fn mention(&self, message: FromRecorder) {
        let _ = self.letters.try_send((message, Vec::new()));
    }

    /// Waits until everything was said.
    pub fn finish(self) {
        drop(self.letters);
        let _ = self.thread.join();
    }
}

fn deliver(mut output: impl Write, inbox: &Receiver<Letter>) {
    for (message, bytes) in inbox {
        let result = write_message(&mut output, &message).and_then(|()| output.write_all(&bytes));
        if result.and_then(|()| output.flush()).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct Paper(Arc<Mutex<Vec<u8>>>);

    impl Write for Paper {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn nonsense_does_not_stop_the_next_message() {
        let mut lines: &[u8] =
            b"{\"type\":\"start\"}\nhello\n{\"type\":\"unheard-of\"}\n{\"type\":\n{\"type\":\"stop\"}\n";
        let mut heard = Vec::new();
        listen(&mut lines, |message| heard.push(message));
        assert_eq!(heard, [ToRecorder::Start, ToRecorder::Stop]);
    }

    #[test]
    fn bytes_follow_their_message() {
        let paper = Paper::default();
        let teller = Teller::start(paper.clone());
        teller.tell(FromRecorder::Started);
        teller.tell_with(FromRecorder::Discarded, vec![1, 2, 3]);
        teller.mention(FromRecorder::Started);
        teller.finish();
        let expected = b"{\"type\":\"started\"}\n{\"type\":\"discarded\"}\n\x01\x02\x03{\"type\":\"started\"}\n";
        assert_eq!(*paper.0.lock().unwrap(), expected);
    }
}
