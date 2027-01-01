//! Puts on the disk what those who make it have no time to wait for.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use crate::failure::{At, Failure, Outcome};
use crate::film::Piece;

/// So many pieces may wait. They only pile up when the disk is slower than the movie. Then whoever makes them has to
/// wait, and pictures go missing, which is better than memory without end.
const MOST_WAITING: usize = 6;

/// What becomes of the pieces. All of it happens on the thread that waits for the disk.
pub trait Shelf: Send + 'static {
    fn put(&mut self, piece: Piece) -> io::Result<()>;
    /// What there is by now, in bytes.
    fn bytes(&self) -> u64;
}

type Wish<S> = Box<dyn FnOnce(&mut S) + Send>;

enum Order<S> {
    Put(Piece),
    Do(Wish<S>),
}

#[derive(Debug, Default)]
struct State {
    bytes: AtomicU64,
    /// Nothing is put away any more after the first thing that went wrong.
    failure: Mutex<Option<Failure>>,
}

impl State {
    fn failure(&self) -> Option<Failure> {
        self.failure.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Where pieces go in. There can be several.
#[derive(Debug)]
pub struct Entrance<S> {
    orders: SyncSender<Order<S>>,
    state: Arc<State>,
}

impl<S> Clone for Entrance<S> {
    fn clone(&self) -> Self {
        Self { orders: self.orders.clone(), state: self.state.clone() }
    }
}

impl<S> Entrance<S> {
    /// Waits only if the disk is far behind.
    pub fn put(&self, piece: Piece) -> Outcome<()> {
        self.give(Order::Put(piece))
    }

    /// Something else to do there, behind all pieces that are on their way.
    pub fn ask(&self, wish: impl FnOnce(&mut S) + Send + 'static) -> Outcome<()> {
        self.give(Order::Do(Box::new(wish)))
    }

    fn give(&self, order: Order<S>) -> Outcome<()> {
        match self.state.failure() {
            Some(failure) => Err(failure),
            None => self.orders.send(order).map_err(|_| gone()),
        }
    }

    pub fn bytes(&self) -> u64 {
        self.state.bytes.load(Ordering::Relaxed)
    }
}

/// A thread that waits for the disk. When this goes, it waits until everything is where it belongs, so nobody else may
/// have an entrance any more by then.
#[derive(Debug)]
pub struct Disk<S> {
    entrance: Option<Entrance<S>>,
    thread: Option<JoinHandle<S>>,
}

impl<S: Shelf> Disk<S> {
    pub fn start(shelf: S) -> Outcome<Self> {
        let (orders, inbox) = mpsc::sync_channel(MOST_WAITING);
        let state = Arc::new(State::default());
        let entrance = Entrance { orders, state: state.clone() };
        let work = move || work(shelf, &inbox, &state);
        let thread = thread::Builder::new().name("disk".into()).spawn(work).at("start a thread")?;
        Ok(Self { entrance: Some(entrance), thread: Some(thread) })
    }

    pub fn entrance(&self) -> &Entrance<S> {
        self.entrance.as_ref().expect("it is there until the end")
    }

    /// Waits for the rest. Also returns what went wrong, if anything did.
    pub fn close(mut self) -> Outcome<(S, Option<Failure>)> {
        let state = self.entrance().state.clone();
        let shelf = self.join().ok_or_else(gone)?;
        Ok((shelf, state.failure()))
    }
}

impl<S> Disk<S> {
    fn join(&mut self) -> Option<S> {
        // The thread ends when nobody can give it anything any more.
        drop(self.entrance.take());
        self.thread.take()?.join().ok()
    }
}

impl<S> Drop for Disk<S> {
    fn drop(&mut self) {
        drop(self.join());
    }
}

fn gone() -> Failure {
    Failure::new("write the movie", "the thread has come to a sudden end")
}

fn work<S: Shelf>(mut shelf: S, inbox: &Receiver<Order<S>>, state: &State) -> S {
    for order in inbox {
        match order {
            Order::Put(piece) if state.failure().is_none() => {
                if let Err(failure) = shelf.put(piece).at("write the movie") {
                    *state.failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(failure);
                }
                state.bytes.store(shelf.bytes(), Ordering::Relaxed);
            }
            Order::Put(_) => {}
            Order::Do(wish) => wish(&mut shelf),
        }
    }
    shelf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::{Blocks, Part};

    /// Takes only so many pieces.
    #[derive(Debug)]
    struct Small(Vec<u64>, usize);

    impl Shelf for Small {
        fn put(&mut self, piece: Piece) -> io::Result<()> {
            if self.0.len() == self.1 {
                return Err(io::ErrorKind::StorageFull.into());
            }
            self.0.push(piece.size());
            Ok(())
        }

        fn bytes(&self) -> u64 {
            self.0.iter().sum()
        }
    }

    fn piece(size: usize) -> Piece {
        let mut data = Blocks::default();
        data.add(&vec![0; size]);
        Piece { entry: None, parts: vec![Part { data, ..Part::default() }] }
    }

    #[test]
    fn everything_arrives_in_its_order() {
        let disk = Disk::start(Small(Vec::new(), 100)).unwrap();
        let entrance = disk.entrance().clone();
        (0..20).for_each(|size| entrance.put(piece(size)).unwrap());
        let (sender, answer) = mpsc::channel();
        entrance.ask(move |shelf| sender.send(shelf.0.len()).unwrap()).unwrap();
        assert_eq!((answer.recv().unwrap(), entrance.bytes()), (20, 190));
        drop(entrance);
        let (shelf, failure) = disk.close().unwrap();
        assert!(shelf.0.into_iter().eq(0..20) && failure.is_none());
    }

    #[test]
    fn nothing_follows_what_went_wrong() {
        let disk = Disk::start(Small(Vec::new(), 2)).unwrap();
        // Those that come afterwards may still have been on their way.
        let results: Vec<bool> = (1..30).map(|size| disk.entrance().put(piece(size)).is_ok()).collect();
        assert!(results[..2].iter().all(|is_fine| *is_fine) && !results[28]);
        let (shelf, failure) = disk.close().unwrap();
        assert_eq!(shelf.0, [1, 2]);
        assert!(failure.is_some());
    }
}
