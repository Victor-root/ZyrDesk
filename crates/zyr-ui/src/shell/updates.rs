//! How this computer stands with the published versions, kept in sight.
//!
//! The service looks for newer versions and installs the one that is
//! wanted; what it says of it is read here, now and then while nothing
//! happens and several times a second while one is on its way, and handed
//! to the home window. A newer one is said out of the icon too, once: the
//! window is most often closed.

// Only the home window asks; the watching is compiled and checked
// everywhere.
#![cfg_attr(not(windows), allow(dead_code))]

use std::time::Duration;

use zyr_control::{Answer, Request, Stage, Updating};
use zyr_proto::fact::Fact;

use crate::shell::app::App;
use crate::shell::service;

/// What this module's lines are filed under.
const TAG: &str = "update";

/// Writes a line under this module's tag.
fn note(what: &str) {
    crate::shell::journal::note_about(TAG, what);
}

/// How often it is asked, while nothing moves and while something does.
const NOW_AND_THEN: Duration = Duration::from_secs(3);
const ON_ITS_WAY: Duration = Duration::from_millis(250);

/// Whether something is going on that the window should follow closely.
fn moves(stage: Stage) -> bool {
    matches!(
        stage,
        Stage::Looking | Stage::Waiting | Stage::Fetching | Stage::Installing
    )
}

/// Keeps an eye on it for as long as the program runs.
pub fn watch(app: App) {
    crate::shell::app::spawn(async move {
        let mut last: Option<Updating> = None;
        let mut told_of = String::new();
        loop {
            // No answer while it installs is the service being replaced,
            // which is what was announced: what is shown stays.
            if let Ok(standing) = standing().await {
                if last.is_none() && standing.just_done {
                    note(&format!("updated to {}", standing.ours));
                    crate::home::updated(&app, &standing.ours);
                }
                if standing.stage == Stage::Available && standing.version != told_of {
                    told_of.clone_from(&standing.version);
                    crate::shell::tray::tell(
                        &zyr_i18n::say!("update.available"),
                        &zyr_i18n::say!("tray.update", version = standing.version),
                    );
                }
                if last.as_ref() != Some(&standing) {
                    last = Some(standing.clone());
                    crate::home::update_stands(&app, standing);
                }
            }
            let busy = last.as_ref().is_some_and(|last| moves(last.stage));
            tokio::time::sleep(if busy { ON_ITS_WAY } else { NOW_AND_THEN }).await;
        }
    });
}

async fn standing() -> Result<Updating, Fact> {
    match service::ask(&Request::Update).await? {
        Answer::Update(standing) => Ok(standing),
        other => Err(other.unexpected()),
    }
}

/// Looks for a newer version now.
pub async fn look() -> Result<(), Fact> {
    service::ask(&Request::LookForUpdate).await.map(|_| ())
}

/// Installs the one that was found.
pub async fn install() -> Result<(), Fact> {
    note("the newer version is wanted");
    service::ask(&Request::InstallUpdate).await.map(|_| ())
}
