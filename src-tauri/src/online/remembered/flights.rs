// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! One request of a kind at a time: who asks for what is being asked for already waits for that
//! answer and gets it too (the window and the overlay, or a page that asks twice).

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// A request on its way.
struct Flight<Answer> {
    /// What had been changed when it left ([`Flights::ask`]).
    turn: u64,
    answer: Mutex<Option<Option<Answer>>>,
    landed: Condvar,
}

/// The requests on their way, by what they ask for.
pub(crate) struct Flights<Answer>(Mutex<Option<HashMap<String, Arc<Flight<Answer>>>>>);

/// Ends a flight whatever becomes of its work, so nobody waits for one that panicked.
struct Landing<'a, Answer> {
    flights: &'a Flights<Answer>,
    flight: Arc<Flight<Answer>>,
    key: &'a str,
}

impl<Answer> Drop for Landing<'_, Answer> {
    fn drop(&mut self) {
        if let Some(flying) = lock(&self.flights.0).as_mut() {
            flying.remove(self.key);
        }
        lock(&self.flight.answer).get_or_insert(None);
        self.flight.landed.notify_all();
    }
}

fn lock<Held>(held: &Mutex<Held>) -> MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl<Answer: Clone> Flights<Answer> {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// The answer of `work`, or of the same `key`'s work that is on its way. `turn` counts what the
    /// player changed: an answer from before a change is not the one after it, so that one is
    /// waited for and `work` is done then.
    pub(crate) fn ask(
        &self,
        key: &str,
        turn: impl Fn() -> u64,
        work: impl FnOnce() -> Answer,
    ) -> Answer {
        let mine = loop {
            let now = turn();
            let mut held = lock(&self.0);
            let flying = held.get_or_insert_with(HashMap::new);
            let Some(theirs) = flying.get(key).cloned() else {
                let mine = Arc::new(Flight {
                    turn: now,
                    answer: Mutex::new(None),
                    landed: Condvar::new(),
                });
                flying.insert(key.to_owned(), mine.clone());
                break mine;
            };
            drop(held);
            let mut answer = lock(&theirs.answer);
            while answer.is_none() {
                answer = theirs
                    .landed
                    .wait(answer)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            if let Some(Some(answer)) = answer.as_ref().filter(|_| theirs.turn == now) {
                return answer.clone();
            }
        };
        let landing = Landing {
            flights: self,
            flight: mine,
            key,
        };
        let answer = work();
        *lock(&landing.flight.answer) = Some(Some(answer.clone()));
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::channel;

    /// Asks for "friends" on a thread of its own; its work waits for a word and counts itself.
    fn asks(
        flights: &Arc<Flights<u64>>,
        turn: &Arc<AtomicU64>,
        done: &Arc<AtomicU64>,
    ) -> (
        std::thread::JoinHandle<u64>,
        std::sync::mpsc::Receiver<()>,
        std::sync::mpsc::Sender<()>,
    ) {
        let (left, has_left) = channel();
        let (land, may_land) = channel();
        let (flights, turn, done) = (flights.clone(), turn.clone(), done.clone());
        let thread = std::thread::spawn(move || {
            flights.ask(
                "friends",
                || turn.load(Ordering::SeqCst),
                || {
                    left.send(()).unwrap();
                    may_land.recv().unwrap();
                    done.fetch_add(1, Ordering::SeqCst) + 1
                },
            )
        });
        (thread, has_left, land)
    }

    #[test]
    fn two_who_ask_for_the_same_share_one_request() {
        let flights = Arc::new(Flights::new());
        let (turn, done) = (Arc::default(), Arc::default());
        let (first, left, land) = asks(&flights, &turn, &done);
        left.recv().unwrap();
        // Another kind does not wait for it.
        assert_eq!(flights.ask("servers", || 0, || 7), 7);
        let (second, second_left, second_land) = asks(&flights, &turn, &done);
        // Whether the second found the first on its way or came after it, each is answered once.
        second_land.send(()).unwrap();
        land.send(()).unwrap();
        assert_eq!(first.join().unwrap(), 1);
        let asked_itself = second_left.recv().is_ok();
        assert_eq!(second.join().unwrap(), 1 + u64::from(asked_itself));
        assert!(lock(&flights.0).as_ref().unwrap().is_empty());
    }

    #[test]
    fn an_answer_from_before_a_change_is_not_shared() {
        let flights = Arc::new(Flights::new());
        let (turn, done) = (Arc::new(AtomicU64::new(0)), Arc::default());
        let (first, left, land) = asks(&flights, &turn, &done);
        left.recv().unwrap();
        turn.store(1, Ordering::SeqCst);
        let (second, second_left, second_land) = asks(&flights, &turn, &done);
        // One at a time: the second leaves once the first is there.
        assert!(second_left.try_recv().is_err());
        land.send(()).unwrap();
        second_left.recv().unwrap();
        second_land.send(()).unwrap();
        assert_eq!((first.join().unwrap(), second.join().unwrap()), (1, 2));
    }

    #[test]
    fn one_that_panics_holds_nobody_up() {
        let flights = Arc::new(Flights::<u64>::new());
        let broken = flights.clone();
        let panicked = std::thread::spawn(move || broken.ask("x", || 0, || panic!("in a test")));
        assert!(panicked.join().is_err());
        assert_eq!(flights.ask("x", || 0, || 3), 3);
    }
}
