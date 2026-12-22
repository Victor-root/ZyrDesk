//! Keeping a helper running in the session that owns the screen, for as
//! long as somebody is asking.
//!
//! Some of what the far computer asks can only be read from the session
//! on screen: the shape of the pointer, the clipboard. So a helper is
//! started there, once, and held: letting go of it ends it, and so does
//! the service falling over, so that a computer nobody is watching reads
//! nothing at all.
//!
//! One helper for a whole session, and not a new one every few seconds:
//! starting a program costs the computer being watched far more than what
//! it is started to read, an antivirus looking at each one included, and
//! it cost it in the middle of somebody's game.
//!
//! That keeping is the same for every helper, and it is written once,
//! here. What each one reads, what it is kept for beyond the questions
//! and what is tidied away after it are its own.

use std::io;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use zyr_proto::log::{Log, Seldom};
use zyr_system::SessionProcess;

/// How a helper is kept.
pub struct Timing {
    /// How often the keeper looks at whether one is still wanted, and
    /// still there.
    pub look_every: Duration,
    /// How long after one was started another may be, when it was refused
    /// or has gone.
    pub try_again_after: Duration,
    /// How long one is kept before another takes its place.
    ///
    /// What it reads belongs to other programs, and one of them can hold
    /// it for ever by not answering. Nothing here can tell that from a
    /// quiet desk, so no helper is trusted for a whole evening.
    pub renew_after: Duration,
    /// How long one goes on being kept after the last question.
    pub after_the_last_question: Duration,
}

/// A helper, as its keeper holds it: letting go of it ends it.
pub trait Helper {
    /// Whether it still reads the desk somebody is looking at.
    fn is_there(&self) -> bool;
}

impl Helper for SessionProcess {
    fn is_there(&self) -> bool {
        self.is_where_the_screen_is()
    }
}

/// The keeping of one kind of helper.
///
/// One for the whole service and one per kind, since there is one pointer
/// and one clipboard on this computer however many sessions ask about
/// them.
pub struct Keeper {
    /// Whether the thread that keeps a helper alive is running.
    keeping: AtomicBool,
    /// When the last question came, so the keeper knows when to stop.
    asked: Mutex<Option<Instant>>,
    timing: Timing,
}

impl Keeper {
    pub const fn new(timing: Timing) -> Self {
        Self {
            keeping: AtomicBool::new(false),
            asked: Mutex::new(None),
            timing,
        }
    }

    /// Notes a question, and says whether nobody is keeping a helper yet,
    /// in which case the one asking is the one to start keeping one.
    pub fn asked(&self) -> bool {
        *self.asked.lock().expect("last question") = Some(Instant::now());
        !self.keeping.swap(true, Ordering::SeqCst)
    }

    /// Whether the last question is far enough behind to stop.
    pub fn nobody_is_asking(&self) -> bool {
        self.asked
            .lock()
            .expect("last question")
            .is_none_or(|asked| asked.elapsed() > self.timing.after_the_last_question)
    }

    /// Keeps a helper started by `start` for as long as somebody asks or
    /// `holds_on` says so, and hands back the one still there at the end,
    /// for whoever has something to tidy away before it goes. None is
    /// started while `may_start` says not, told whether it would take the
    /// place of one still there, which is then left alone. Blocks the calling thread, which is one of its own: starting
    /// a program in another session takes milliseconds, and the threads
    /// that answer the far computer are shared with everything else the
    /// service does.
    ///
    /// What a helper is for is `what`, as in « nothing can `what` here »,
    /// which is said once and not at every look: a machine at its sign-in
    /// screen has no session to read from, and that is a state it can sit
    /// in for hours.
    pub fn keep<H: Helper>(
        &self,
        start: impl Fn() -> io::Result<H>,
        may_start: impl Fn(bool) -> bool,
        holds_on: impl Fn() -> bool,
        what: &str,
        log: &Log,
    ) -> Option<H> {
        let mut held: Option<H> = None;
        let mut tried: Option<Instant> = None;
        let mut read_once = false;
        let mut refused = false;
        let mut gone = Seldom::default();
        while !self.nobody_is_asking() || holds_on() {
            let now = Instant::now();
            if held.as_ref().is_some_and(|helper| !helper.is_there()) {
                held = None;
                gone.note(log, now, |times| {
                    format!(
                        "what reads it has gone, or the screen moved to another session: another \
                         is started ({times} since last said)"
                    )
                });
            }
            let every = if held.is_some() {
                self.timing.renew_after
            } else {
                self.timing.try_again_after
            };
            if tried.is_none_or(|at| now >= at + every) && may_start(held.is_some()) {
                tried = Some(now);
                // The old one first: two of them would read the same
                // thing side by side.
                drop(held.take());
                match start() {
                    Ok(helper) => {
                        if !read_once {
                            log.write("reading it from the session that owns the screen");
                        }
                        read_once = true;
                        refused = false;
                        held = Some(helper);
                    }
                    Err(e) => {
                        if !refused {
                            refused = true;
                            log.write(&format!("nothing can {what} here: {e}"));
                        }
                    }
                }
            }
            std::thread::sleep(self.timing.look_every);
        }
        held
    }

    /// Says the keeping is over, so that the next question starts it
    /// again.
    pub fn over(&self) {
        self.keeping.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    fn keeper(renew_after: Duration) -> Keeper {
        Keeper::new(Timing {
            look_every: Duration::from_millis(1),
            try_again_after: Duration::from_millis(5),
            renew_after,
            after_the_last_question: Duration::from_millis(60),
        })
    }

    const NEVER: Duration = Duration::from_secs(3600);

    /// How many helpers were started, and how many are held at once.
    #[derive(Default)]
    struct Desk {
        started: Cell<u32>,
        running: Cell<u32>,
        /// Whether whatever runs there has just been taken away.
        fallen: Cell<bool>,
    }

    struct Reading(Rc<Desk>);

    impl Reading {
        fn start(desk: &Rc<Desk>) -> io::Result<Self> {
            desk.started.set(desk.started.get() + 1);
            desk.running.set(desk.running.get() + 1);
            assert_eq!(desk.running.get(), 1, "two helpers side by side");
            Ok(Self(desk.clone()))
        }
    }

    impl Helper for Reading {
        fn is_there(&self) -> bool {
            !self.0.fallen.replace(false)
        }
    }

    impl Drop for Reading {
        fn drop(&mut self) {
            self.0.running.set(self.0.running.get() - 1);
        }
    }

    fn journal() -> (std::path::PathBuf, Log) {
        let folder = std::env::temp_dir().join(format!(
            "zyrdeskd-keeper-{}",
            zyr_proto::random::alphanumeric_string(8)
        ));
        let log = Log::open(&folder.join("service.log")).unwrap();
        (folder, log)
    }

    #[test]
    fn nobody_asks_as_long_as_nobody_has_asked() {
        // That is what decides that a computer nobody is watching reads
        // nothing at all: with no question, no helper is started again
        // and the last one is let go of.
        let keeper = keeper(NEVER);
        assert!(keeper.nobody_is_asking());
        assert!(keeper.asked(), "the first question starts the keeping");
        assert!(!keeper.nobody_is_asking());
        assert!(!keeper.asked(), "a second one finds it started");
        std::thread::sleep(Duration::from_millis(100));
        assert!(keeper.nobody_is_asking());
        keeper.over();
        assert!(keeper.asked(), "over, the next question starts it again");
    }

    #[test]
    fn one_helper_is_kept_for_as_long_as_somebody_asks() {
        let (folder, log) = journal();
        let desk = Rc::new(Desk::default());
        let keeper = keeper(NEVER);
        keeper.asked();
        let held = keeper.keep(
            || Reading::start(&desk),
            |_| true,
            || false,
            "read anything",
            &log,
        );
        assert_eq!(desk.started.get(), 1);
        assert!(held.is_some(), "handed back, for what is left to tidy");
        drop(held);
        assert_eq!(desk.running.get(), 0);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_helper_that_has_gone_or_has_read_for_too_long_is_replaced() {
        let (folder, log) = journal();
        let desk = Rc::new(Desk::default());
        let gone = keeper(NEVER);
        gone.asked();
        desk.fallen.set(true);
        gone.keep(
            || Reading::start(&desk),
            |_| true,
            || false,
            "read anything",
            &log,
        );
        assert_eq!(desk.started.get(), 2);

        desk.started.set(0);
        let renewed = keeper(Duration::from_millis(15));
        renewed.asked();
        renewed.keep(
            || Reading::start(&desk),
            |_| true,
            || false,
            "read anything",
            &log,
        );
        assert!(desk.started.get() >= 2, "{}", desk.started.get());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_helper_refused_is_tried_again_without_hurry_and_never_when_none_may_be() {
        let (folder, log) = journal();
        let keeper = keeper(NEVER);
        keeper.asked();
        let tried = Cell::new(0);
        let held = keeper.keep(
            || {
                tried.set(tried.get() + 1);
                Err::<Reading, _>(io::Error::other("no session owns the screen"))
            },
            |_| true,
            || false,
            "read anything",
            &log,
        );
        assert!(held.is_none());
        assert!((2..=14).contains(&tried.get()), "{}", tried.get());

        keeper.asked();
        keeper.keep(
            || -> io::Result<Reading> { panic!("a helper was started where none may be") },
            |_| false,
            || false,
            "read anything",
            &log,
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}
