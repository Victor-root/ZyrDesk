//! Keeping this computer's ZyrDesk up to date.
//!
//! The service looks for a newer version by itself, a few times a day, and
//! says so to whoever asks. It installs nothing on its own: somebody
//! clicks, and it brings the version down and runs its installer, which is
//! allowed to it without a prompt, being the system's account. Never while
//! a session is open, in either direction: it waits for the last to end.
//!
//! The installer stops this very service, and the window with it, puts the
//! new files in place and starts them again. What this service leaves
//! itself on the way out is a note naming the version it was going to:
//! read by the one that starts next, it says whether it is that one, and
//! has the window opened again on the screen of whoever clicked.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc;
use zyr_control::{Stage, Updating};
use zyr_proto::fact::Fact;
use zyr_proto::log::Log;
use zyr_proto::{files, paths};
use zyr_update::{Newer, Version};

/// What this module's lines are filed under.
const TAG: &str = "update";

/// When the first look is, at the soonest: once the computer has had time to join its
/// network, and before anybody has had time to wonder.
const FIRST_LOOK: Duration = Duration::from_secs(20);

/// How often after that, and how soon after a look that failed.
const LOOK_EVERY: Duration = Duration::from_secs(4 * 60 * 60);
const LOOK_AGAIN: Duration = Duration::from_secs(20 * 60);

/// How often the end of a session is looked for by an update that waits.
const SESSION_WATCH: Duration = Duration::from_secs(1);

/// How long the window is left to say what is about to happen before it
/// happens.
const SAID_BEFORE: Duration = Duration::from_secs(2);

/// How long the installer is given to have stopped this service: still
/// here past it, it did not go through.
const STOPPED_WITHIN: Duration = Duration::from_secs(180);

/// The note left for the service that starts next.
const NOTE: &str = "going-to.conf";

/// What can be asked of it.
enum Asked {
    Look,
    Install,
}

/// This computer's version, and the way to the next.
#[derive(Clone)]
pub struct Updates(Arc<Inner>);

struct Inner {
    standing: Mutex<Updating>,
    ask: mpsc::UnboundedSender<Asked>,
    /// Taken by the task that answers, once.
    asked: Mutex<Option<mpsc::UnboundedReceiver<Asked>>>,
}

impl Updates {
    pub fn new() -> Self {
        let (ask, asked) = mpsc::unbounded_channel();
        Self(Arc::new(Inner {
            standing: Mutex::new(Updating {
                // A build made by hand has no place among the published
                // ones, and is not on a computer to be replaced by them.
                stage: if zyr_proto::PUBLISHED {
                    Stage::Looking
                } else {
                    Stage::ByHand
                },
                ours: zyr_proto::PRODUCT_VERSION.to_string(),
                ..Updating::default()
            }),
            ask,
            asked: Mutex::new(Some(asked)),
        }))
    }

    /// Where it stands, for whoever shows it.
    pub fn standing(&self) -> Updating {
        self.0.standing.lock().expect("the update").clone()
    }

    /// Looks for a newer version now.
    pub fn look(&self) {
        let _ = self.0.ask.send(Asked::Look);
    }

    /// Installs the version found, when there is one.
    pub fn install(&self) {
        let _ = self.0.ask.send(Asked::Install);
    }

    fn change(&self, change: impl FnOnce(&mut Updating)) {
        change(&mut self.0.standing.lock().expect("the update"));
    }

    fn failed(&self, why: Fact, log: &Log) {
        log.write(&format!("{why}"));
        self.change(|standing| {
            standing.stage = Stage::Failed;
            standing.trouble = Some(why);
        });
    }

    /// Reads the note the service before this one left, if it was on its
    /// way to another version.
    pub fn pick_up_after_the_last(&self, log: &Log) {
        let log = log.about(TAG);
        let Some(going_to) = take_note(&paths::updates_dir()) else {
            return;
        };
        if going_to == zyr_proto::PRODUCT_VERSION {
            log.write(&format!("updated: this is now ZyrDesk {going_to}"));
            self.change(|standing| standing.just_done = true);
        } else {
            self.failed(
                Fact::new("update.not_installed").with("version", &going_to),
                &log,
            );
        }
        // The window was closed by the installer, and whoever clicked is
        // waiting for it.
        let window = paths::window_program();
        match zyr_system::open_for_the_person(&window) {
            Ok(()) => log.write("the window is opened again"),
            Err(e) => log.write(&format!("the window was not opened again: {e}")),
        }
    }

    /// Looks for newer versions and does what is asked, for as long as the
    /// service runs.
    pub async fn keep_up(self, log: Log) {
        let log = log.about(TAG);
        let Some(mut asked) = self.0.asked.lock().expect("the update").take() else {
            return;
        };
        if !zyr_proto::PUBLISHED {
            return;
        }
        tokio::time::sleep(FIRST_LOOK).await;
        // Not sooner: the installer that started this service is one of
        // the files there, and was still running.
        empty(&paths::updates_dir(), &log);
        let mut found = None;
        let mut next = tokio::time::Instant::now();
        // An update that did not go through is left on screen for a while.
        if self.standing().stage == Stage::Failed {
            next += LOOK_AGAIN;
        }
        loop {
            let asked = tokio::select! {
                () = tokio::time::sleep_until(next) => Asked::Look,
                asked = asked.recv() => match asked {
                    Some(asked) => asked,
                    None => return,
                },
            };
            match asked {
                Asked::Look => {
                    let went_well = self.look_now(&mut found, &log).await;
                    next = tokio::time::Instant::now()
                        + if went_well { LOOK_EVERY } else { LOOK_AGAIN };
                }
                Asked::Install => {
                    if let Some(newer) = &found {
                        self.install_now(newer, &log).await;
                    }
                }
            }
        }
    }

    /// Says whether GitHub answered.
    async fn look_now(&self, found: &mut Option<Newer>, log: &Log) -> bool {
        // A version already found stays offered while a newer one still is
        // looked for, and if that fails.
        let offered = self.standing().stage == Stage::Available;
        self.change(|standing| {
            standing.trouble = None;
            if !offered {
                standing.stage = Stage::Looking;
            }
        });
        let looked = tokio::task::spawn_blocking(|| zyr_update::look(Version::ours()))
            .await
            .unwrap_or_else(|e| Err(Fact::new("update.unreachable").with("detail", e)));
        match looked {
            Ok(newer) => {
                if newer != *found
                    && let Some(newer) = &newer
                {
                    log.write(&format!(
                        "ZyrDesk {} is published, this is {}",
                        newer.version,
                        Version::ours()
                    ));
                }
                self.change(|standing| {
                    standing.looked = now();
                    match &newer {
                        Some(newer) => {
                            standing.stage = Stage::Available;
                            standing.version = newer.version.to_string();
                            standing.changes = newer.changes.clone();
                            standing.bytes = newer.installer.bytes;
                            standing.here = 0;
                        }
                        None => standing.stage = Stage::UpToDate,
                    }
                });
                *found = newer;
                true
            }
            Err(why) => {
                if offered {
                    log.write(&format!("{why}"));
                } else {
                    self.failed(why, log);
                }
                false
            }
        }
    }

    async fn install_now(&self, newer: &Newer, log: &Log) {
        log.write(&format!(
            "installing ZyrDesk {} is asked for",
            newer.version
        ));
        self.change(|standing| standing.trouble = None);
        // Before it is brought down too: a picture has better use for the
        // line.
        self.wait_for_the_last_session(log).await;
        self.change(|standing| {
            standing.stage = Stage::Fetching;
            standing.here = 0;
        });
        let (telling, installer) = (self.clone(), newer.installer.clone());
        let brought = tokio::task::spawn_blocking(move || {
            zyr_update::bring_down(&installer, &paths::updates_dir(), |here| {
                telling.change(|standing| standing.here = here);
            })
        })
        .await
        .unwrap_or_else(|e| Err(Fact::new("update.unreachable").with("detail", e)));
        let program = match brought {
            Ok(program) => program,
            Err(why) => return self.failed(why, log),
        };
        log.write(&format!("{} is here, and whole", program.display()));
        self.wait_for_the_last_session(log).await;
        self.change(|standing| standing.stage = Stage::Installing);
        tokio::time::sleep(SAID_BEFORE).await;
        if let Err(why) = self.run(&program, newer.version) {
            return self.failed(why, log);
        }
        log.write("the installer is running, and stops this service");
        tokio::time::sleep(STOPPED_WITHIN).await;
        // Still here: the note would have the next start believe in an
        // update that never took place.
        let _ = fs::remove_file(paths::updates_dir().join(NOTE));
        self.failed(
            Fact::new("update.not_installed").with("version", newer.version),
            log,
        );
    }

    async fn wait_for_the_last_session(&self, log: &Log) {
        if !zyr_system::a_session_is_open() {
            return;
        }
        log.write("a session is open: the update waits for it to end");
        self.change(|standing| standing.stage = Stage::Waiting);
        while zyr_system::a_session_is_open() {
            tokio::time::sleep(SESSION_WATCH).await;
        }
    }

    fn run(&self, installer: &Path, version: Version) -> Result<(), Fact> {
        let not_started = |e: std::io::Error| Fact::new("update.not_started").with("detail", e);
        write_note(&paths::updates_dir(), version).map_err(not_started)?;
        zyr_system::start_apart(installer, &["/S"]).map_err(|e| {
            let _ = fs::remove_file(paths::updates_dir().join(NOTE));
            not_started(e)
        })
    }
}

fn write_note(folder: &Path, version: Version) -> std::io::Result<()> {
    files::replace(&folder.join(NOTE), &format!("version = {version}\n"))
}

/// Reads the note and takes it away: it speaks to one start only.
fn take_note(folder: &Path) -> Option<String> {
    let note = folder.join(NOTE);
    let written = fs::read_to_string(&note).ok()?;
    let _ = fs::remove_file(&note);
    files::settings(&written)
        .find(|(key, _)| *key == "version")
        .map(|(_, version)| version.to_string())
}

/// Whatever was brought down has served, or never will.
fn empty(folder: &Path, log: &Log) {
    if let Err(e) = fs::remove_dir_all(folder)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log.write(&format!("{} could not be emptied: {e}", folder.display()));
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_made_by_hand_is_never_offered_a_published_one() {
        assert_eq!(Updates::new().standing().stage, Stage::ByHand);
    }

    #[test]
    fn the_note_left_on_the_way_out_is_read_by_the_next_to_start() {
        let folder = std::env::temp_dir().join(format!(
            "zyrdeskd-updates-{}",
            zyr_proto::random::alphanumeric_string(8)
        ));
        assert_eq!(take_note(&folder), None);
        write_note(&folder, "0.1.12".parse().unwrap()).unwrap();
        assert_eq!(take_note(&folder).as_deref(), Some("0.1.12"));
        assert_eq!(take_note(&folder), None);
        fs::remove_dir_all(&folder).unwrap();
    }
}
