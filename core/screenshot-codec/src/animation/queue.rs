//! Frames on their way into a file. Several are compressed at the same time, and each is written as soon as it is known
//! how long it is to be seen.

use std::mem;

use screenshot_image::parallel;

use crate::EncodeError;

/// More frames never wait, however small they are.
const MOST: usize = 64;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 14;

/// A frame before it is compressed.
pub(super) trait Raw: Send {
    /// Pixels it has.
    fn size(&self) -> usize;

    /// The frame as it is in the file, except for its time.
    fn compress(self) -> Result<Vec<u8>, EncodeError>;
}

pub(super) struct Queue<R> {
    frames: Vec<Frame<R>>,
    /// Pixels that wait to be compressed, and how many may wait.
    size: usize,
    limit: usize,
}

struct Frame<R> {
    content: Content<R>,
    /// The last frame has none yet.
    duration: Option<u64>,
}

enum Content<R> {
    Raw(R),
    Compressed(Vec<u8>),
    Lost,
}

impl<R: Raw> Queue<R> {
    pub(super) fn new(limit: usize) -> Self {
        Self { frames: Vec::new(), size: 0, limit }
    }

    /// Says how long the last frame is to be seen.
    pub(super) fn set_duration(&mut self, duration: u64) {
        if let Some(frame) = self.frames.last_mut() {
            frame.duration = Some(duration);
        }
    }

    /// Returns whether it is time to flush.
    #[must_use]
    pub(super) fn push(&mut self, frame: R) -> bool {
        self.size += frame.size();
        self.frames.push(Frame { content: Content::Raw(frame), duration: None });
        self.size >= self.limit || self.frames.len() >= MOST
    }

    /// Compresses all frames, and writes those that have their duration.
    pub(super) fn flush(
        &mut self,
        mut write: impl FnMut(Vec<u8>, u64) -> Result<(), EncodeError>,
    ) -> Result<(), EncodeError> {
        let workers = parallel::workers(self.size, SHARE).min(self.frames.len());
        parallel::for_each(workers, self.frames.iter_mut(), || |frame: &mut Frame<R>| frame.compress());
        self.size = 0;
        for frame in mem::take(&mut self.frames) {
            match (frame.content, frame.duration) {
                (Content::Compressed(bytes), Some(duration)) => write(bytes, duration)?,
                (content @ Content::Compressed(_), None) => self.frames.push(Frame { content, duration: None }),
                _ => return Err(EncodeError::Failed),
            }
        }
        Ok(())
    }
}

impl<R: Raw> Frame<R> {
    fn compress(&mut self) {
        self.content = match mem::replace(&mut self.content, Content::Lost) {
            Content::Raw(raw) => raw.compress().map_or(Content::Lost, Content::Compressed),
            content => content,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Becomes as many bytes as it says, unless there are too many.
    impl Raw for usize {
        fn size(&self) -> usize {
            *self
        }

        fn compress(self) -> Result<Vec<u8>, EncodeError> {
            if self < 9000 { Ok(vec![self as u8; self]) } else { Err(EncodeError::Failed) }
        }
    }

    fn flushed(queue: &mut Queue<usize>) -> Result<Vec<(usize, u64)>, EncodeError> {
        let mut written = Vec::new();
        queue.flush(|bytes, duration| {
            written.push((bytes.len(), duration));
            Ok(())
        })?;
        Ok(written)
    }

    #[test]
    fn keeps_the_order_and_waits_for_the_last_duration() {
        let mut queue = Queue::new(4000);
        assert!(!queue.push(3));
        queue.set_duration(30);
        assert!(!queue.push(2000));
        queue.set_duration(20);
        assert!(queue.push(1997), "that is as much as may wait");
        assert_eq!(flushed(&mut queue).unwrap(), [(3, 30), (2000, 20)]);
        assert!(flushed(&mut queue).unwrap().is_empty(), "the last one still waits");

        queue.set_duration(10);
        assert!(!queue.push(5));
        queue.set_duration(1);
        assert_eq!(flushed(&mut queue).unwrap(), [(1997, 10), (5, 1)]);
        assert!(flushed(&mut queue).unwrap().is_empty());
    }

    #[test]
    fn small_frames_do_not_wait_forever() {
        let mut queue = Queue::<usize>::new(1 << 30);
        assert_eq!((1..).find(|_| queue.push(1)), Some(MOST));
    }

    #[test]
    fn a_frame_that_cannot_be_compressed_is_an_error() {
        let mut queue = Queue::new(1);
        assert!(queue.push(9000));
        queue.set_duration(5);
        assert_eq!(flushed(&mut queue), Err(EncodeError::Failed));

        assert!(queue.push(5));
        queue.set_duration(5);
        assert_eq!(queue.flush(|_, _| Err(EncodeError::Failed)), Err(EncodeError::Failed));
    }
}
