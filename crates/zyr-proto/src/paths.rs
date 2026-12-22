//! Where the product keeps its files.
//!
//! Everything lives under a single `data` folder at the project root.
//! Nothing is scattered elsewhere on the machine: the contents can be
//! read, backed up and erased in one move.
//!
//! The `ZYRDESK_DATA` environment variable moves it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

const DATA_VAR: &str = "ZYRDESK_DATA";

/// Root of every file the product owns.
pub fn data_dir() -> PathBuf {
    resolve_data_dir(std::env::var_os(DATA_VAR), project_root)
}

/// The resolution rule, kept apart from the environment so it can be
/// checked.
fn resolve_data_dir(override_value: Option<OsString>, root: impl FnOnce() -> PathBuf) -> PathBuf {
    match override_value {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => root().join("data"),
    }
}

/// The same, for another copy of the product, known by one of its
/// programs.
pub fn data_dir_of(program: &Path) -> PathBuf {
    root_of(program).join("data")
}

/// Project root: the first ancestor of the executable that holds a
/// `Cargo.toml`. The executable lives under `target/<profile>/`, so
/// walking up lands on the repository root whatever the build profile.
/// Failing that, the executable's own folder.
fn project_root() -> PathBuf {
    std::env::current_exe().map_or_else(|_| PathBuf::from("."), |exe| root_of(&exe))
}

fn root_of(program: &Path) -> PathBuf {
    let mut candidate = program.parent();
    while let Some(folder) = candidate {
        if folder.join("Cargo.toml").is_file() {
            return folder.to_path_buf();
        }
        candidate = folder.parent();
    }
    program
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Executable file name, with the platform's extension.
pub fn executable_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Cryptographic identity of this machine.
///
/// It has to last: this is what other devices pin.
pub fn identity_dir() -> PathBuf {
    data_dir().join("identity")
}

/// Where the virtual screen keeps its settings and its own log.
///
/// Under our roof and not at the root of the disk, where the driver
/// would have put them if nobody had told it otherwise: what the product
/// leaves behind is what the product knows how to clean up.
pub fn virtual_screen_dir() -> PathBuf {
    data_dir().join("screen")
}

/// The virtual screen driver's own files, carried by the product.
///
/// Beside the program and not under the data folder, because that is
/// what they are: files nobody on this machine owns or may change,
/// signed as a set, where editing, renaming or repacking any one of them
/// makes Windows stop recognising the signature and refuse them all.
///
/// One name answering in both worlds. Run from the repository it lands
/// on `vendor/ecran-virtuel`, where the files are kept; installed, on
/// the same folder next to the program, where the installer lays them.
/// Nothing has to be copied anywhere for a build made on this machine to
/// find them.
pub fn virtual_screen_driver_dir() -> PathBuf {
    project_root().join("vendor").join("ecran-virtuel")
}

/// The FFmpeg libraries the engine loads when it starts, on either side
/// of a session, carried by the product.
///
/// Beside the program for the same reason as the driver above: they are
/// the product's own files, built once and never changed on this
/// machine, not something a person leaves behind.
///
/// One name answering in both worlds again. Run from the repository it
/// lands on `vendor/ffmpeg`, where the libraries are kept; installed,
/// on the same folder next to the program.
pub fn ffmpeg_dir() -> PathBuf {
    project_root().join("vendor").join("ffmpeg")
}

/// Where the service brings a newer version down before installing it.
///
/// Beside the programs and not under the data: anybody signed in at this
/// computer may write in the data of an installed copy, and what is here
/// is run by the system's own account.
pub fn updates_dir() -> PathBuf {
    project_root().join("update")
}

/// The window's program, beside whichever of ours asks.
pub fn window_program() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name(executable_name("ZyrDesk"))
}

/// Logs of every component.
pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

/// Where the service writes what it does.
///
/// Named here rather than inside the service because more than the
/// service writes into it: the errands and helpers it starts in the
/// session on screen are the same program, and what they have to say
/// belongs in the same journal.
pub fn service_log() -> PathBuf {
    logs_dir().join("service.log")
}

/// What this computer could reach outside itself while a session ran.
///
/// Its own file, and not a few lines in the service's journal: it holds
/// one measurement a second, which would drown everything else, and it
/// is read next to the journal rather than inside it.
pub fn reach_log() -> PathBuf {
    logs_dir().join("reach.log")
}

/// What a far computer last handed over of its own `reach_log`, fetched
/// alongside its journal.
///
/// Read next to this computer's own, for the same reason the two
/// journals are read side by side: a fault is diagnosed on both or on
/// neither.
pub fn reach_distant_log() -> PathBuf {
    logs_dir().join("reach-distant.log")
}

/// Fingerprints of the devices allowed to reach this computer.
pub fn authorized_devices() -> PathBuf {
    data_dir().join("authorized-devices.conf")
}

/// Computers written down by hand, kept on the home screen.
///
/// Apart from the authorised devices on purpose: one decides who may come
/// in, the other only spares somebody a copying.
pub fn known_computers() -> PathBuf {
    data_dir().join("known-computers.conf")
}

/// The thumbnails of the wallpapers of the computers this one reached,
/// one file to a computer, kept by the service for their cards.
pub fn far_wallpapers() -> PathBuf {
    data_dir().join("wallpapers")
}

/// The cards of the computers of this network, kept by the service to
/// wake them when they are off.
pub fn cards_to_wake() -> PathBuf {
    data_dir().join("cards-to-wake.conf")
}

/// The sessions that took place on this computer, kept by the service.
pub fn session_history() -> PathBuf {
    data_dir().join("session-history.txt")
}

/// What the person asked the service to do, kept across restarts.
pub fn preferences() -> PathBuf {
    data_dir().join("preferences.conf")
}

/// The note the service leaves while it holds this computer's speakers
/// down for a session.
///
/// Its whole reason for existing is the machine that is switched off, or
/// the service that falls over, in the middle of a session: Windows
/// remembers a muted device across a restart, and without this the
/// computer would stay silent for ever with nothing anywhere saying why.
pub fn hushed_speakers() -> PathBuf {
    data_dir().join("hushed-speakers.txt")
}

/// Where the computer being watched writes the shape its own pointer has
/// right now, on the session that owns its screen, for its own service
/// to read and hand over.
pub fn pointer_here() -> PathBuf {
    data_dir().join("pointer-here.txt")
}

/// Where the helper on the session that owns the screen writes what this
/// computer has on its clipboard.
///
/// Two files and not one, the line naming and a file beside it holding:
/// the service looks several times a second and a picture weighs a few
/// hundred thousand bytes, so what is looked at that often is a line of
/// two words. The bytes are written first and the line after them, so a
/// line that names bytes names bytes that are already there.
///
/// The same blindness as the pointer beside it, and the same answer: a
/// clipboard belongs to a window station, the service sits on one that
/// carries none, and no right makes it otherwise.
pub fn clipboard_here() -> PathBuf {
    data_dir().join("clipboard-here.txt")
}

/// Where the service leaves what this computer is to put on its
/// clipboard, for that same helper to pick up.
///
/// The other direction, and its own pair of files: what this computer
/// has and what it is being given are two different things, and the one
/// moment they are the same is the moment the giving is done.
pub fn clipboard_wanted() -> PathBuf {
    data_dir().join("clipboard-wanted.txt")
}

/// Where the files named by what is on this computer's clipboard really
/// are on this computer's disks, one path to a line, in the order the
/// listing names them.
///
/// Never crosses, and could not mean anything if it did: it names disks
/// and folders of this machine alone. It is what lets the service open
/// the right file when the far computer asks for the third of a list.
///
/// Beside the pair above rather than inside it, because it is not part of
/// what a clipboard holds: a clipboard holds the names, and this says
/// where those names point on this one machine.
pub fn clipboard_files() -> PathBuf {
    data_dir().join("clipboard-files.txt")
}

/// Where the helper says it is holding the far computer's files on this
/// computer's clipboard, and whether somebody has pasted them.
///
/// One word in one file, and it is read by both programs for two
/// different things. The helper writes it at every turn of its loop: the
/// word says how far the thing has got, and the file being fresh says the
/// helper is still there, which is what stops the service from starting a
/// second one beside it. The service takes it away when the last session
/// goes, and a helper that finds its own mark gone lets go of the
/// clipboard: what it was holding is files nobody can send any more.
pub fn clipboard_standing() -> PathBuf {
    data_dir().join("clipboard-standing.txt")
}

/// The folder the far computer's files land in while they are being
/// pasted.
///
/// Of the product's own and never where the person is pasting: Windows
/// does that last copy itself, out of what this product hands it, at the
/// moment and to the place the person chose. A product writing into
/// somebody's Documents folder by itself would be a product deciding
/// something that was never asked of it.
///
/// It goes when the last session goes. What was pasted is somewhere else
/// by then, and what was not is a transfer nobody finished.
pub fn pasted() -> PathBuf {
    data_dir().join("pasted")
}

/// The bytes that go with one of the two lines above.
///
/// Beside it under the same name, since the two are one thing written in
/// two files. Named here rather than at each of the four places that
/// open them: one rule, one spelling.
pub fn beside(named: &Path) -> PathBuf {
    named.with_extension("bin")
}

/// The link of this device to an account, when there is one: the
/// server, what it was called there, the token it presents, and what
/// it pinned of the server.
///
/// Beside the identity, and under the same limit as its key: the token
/// is what lets this device speak for the account, and it is held by
/// the service alone.
pub fn account() -> PathBuf {
    data_dir().join("account.conf")
}

/// Key combinations the window answers to during a session.
///
/// Apart from the preferences because nobody else needs them: they say
/// what a keyboard does on this machine, while the preferences say what
/// a session looks like, which the service has to know.
pub fn keyboard_shortcuts() -> PathBuf {
    data_dir().join("keyboard-shortcuts.conf")
}

/// Where the floating button of a session was last put down.
///
/// Apart for the same reason as the shortcuts: it says where a hand left
/// something on this screen, which is nobody else's business.
pub fn floating_button() -> PathBuf {
    data_dir().join("floating-button.conf")
}

/// Whether the interface follows Windows or was told to be light or
/// dark.
///
/// Apart for the same reason again: it says what somebody wants to look
/// at on this machine. It used to live in the browser's own store, which
/// went with the browser.
pub fn chosen_theme() -> PathBuf {
    data_dir().join("theme.conf")
}

/// Whether ZyrDesk's window was left maximised.
///
/// Apart for the same reason as the theme: it says how somebody likes to
/// look at the window on this machine.
pub fn window_layout() -> PathBuf {
    data_dir().join("window.conf")
}

/// How the computers of the home screen are laid out.
///
/// Apart for the same reason as the theme: it says how somebody likes to
/// look at their computers on this machine.
pub fn home_layout() -> PathBuf {
    data_dir().join("home-layout.conf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_lives_under_the_single_root() {
        let root = data_dir();
        for path in [
            identity_dir(),
            logs_dir(),
            authorized_devices(),
            known_computers(),
            preferences(),
            hushed_speakers(),
            pointer_here(),
            clipboard_here(),
            clipboard_wanted(),
            clipboard_files(),
            clipboard_standing(),
            pasted(),
            beside(&clipboard_here()),
            beside(&clipboard_wanted()),
            account(),
            keyboard_shortcuts(),
            floating_button(),
            chosen_theme(),
            home_layout(),
            window_layout(),
            session_history(),
            far_wallpapers(),
            cards_to_wake(),
        ] {
            assert!(
                path.starts_with(&root),
                "{} outside the root",
                path.display()
            );
        }
    }

    #[test]
    fn the_override_wins_over_the_project_root() {
        let project = || PathBuf::from("/the/project");
        assert_eq!(
            resolve_data_dir(Some(OsString::from("/elsewhere")), project),
            PathBuf::from("/elsewhere")
        );
    }

    #[test]
    fn without_an_override_the_data_sits_in_the_project() {
        let project = || PathBuf::from("/the/project");
        assert_eq!(
            resolve_data_dir(None, project),
            PathBuf::from("/the/project/data")
        );
        // An empty variable counts as no override at all.
        assert_eq!(
            resolve_data_dir(Some(OsString::new()), project),
            PathBuf::from("/the/project/data")
        );
    }

    #[test]
    fn the_ffmpeg_libraries_sit_beside_the_driver_and_not_under_the_data() {
        let ffmpeg = ffmpeg_dir();
        assert!(ffmpeg.ends_with(Path::new("vendor").join("ffmpeg")));
        assert_eq!(ffmpeg.parent(), virtual_screen_driver_dir().parent());
        assert!(!ffmpeg.starts_with(data_dir()), "{}", ffmpeg.display());
    }

    #[test]
    fn what_is_run_to_update_is_not_where_anybody_may_write() {
        assert!(!updates_dir().starts_with(data_dir()));
    }

    #[test]
    fn the_executable_extension_follows_the_platform() {
        let expected = if cfg!(windows) { "tool.exe" } else { "tool" };
        assert_eq!(executable_name("tool"), expected);
    }
}
