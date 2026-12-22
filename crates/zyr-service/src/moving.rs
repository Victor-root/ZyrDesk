//! Moving in: a copy of ZyrDesk just installed takes over what the one
//! Windows started until now had kept.
//!
//! The product keeps everything in one folder, beside its program. A copy
//! built on this machine and the one an installer lays down are two
//! programs in two places: installed as it is, the new one would be a
//! stranger, with another identity, no account and no settings, and every
//! other computer would have to be told of it again.
//!
//! Copied and not moved: whoever built the first still has it whole. And
//! once only, on a copy that never ran: what it has kept since is its own.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use zyr_proto::paths;

/// What stays behind: the journals tell of the other copy, and what was
/// being pasted is of a session long gone.
const LEFT_BEHIND: [&str; 2] = ["logs", "pasted"];

/// The folder a computer's identity is kept in, under the data: there from
/// the first start on, and never before.
const IDENTITY: &str = "identity";

/// What moving in came to.
#[derive(Debug, PartialEq, Eq)]
pub enum MovedIn {
    /// So many files were taken over, from there.
    From { data: PathBuf, files: usize },
    /// There was nothing to take over.
    Nothing,
    /// This copy has already kept things of its own.
    AlreadyAtHome,
}

/// Takes over, into `ours`, what the program Windows starts with that
/// command had kept.
pub fn move_in(command: &str, ours: &Path) -> io::Result<MovedIn> {
    let theirs = paths::data_dir_of(&program_of(command));
    if theirs == ours || !holds_something(&theirs.join(IDENTITY)) {
        return Ok(MovedIn::Nothing);
    }
    if holds_something(&ours.join(IDENTITY)) {
        return Ok(MovedIn::AlreadyAtHome);
    }
    // The identity last: it is what says this copy has moved in, and one
    // stopped half way has to be able to start over.
    let mut files = copy(&theirs, ours, &|name| {
        name == IDENTITY || LEFT_BEHIND.contains(&name)
    })?;
    files += copy(&theirs.join(IDENTITY), &ours.join(IDENTITY), &|_| false)?;
    Ok(MovedIn::From {
        data: theirs,
        files,
    })
}

/// The program at the head of a command, quoted or not.
fn program_of(command: &str) -> PathBuf {
    let command = command.trim();
    if let Some(quoted) = command.strip_prefix('"') {
        return PathBuf::from(quoted.split('"').next().unwrap_or_default());
    }
    // Windows quotes a path only when it holds a space: the first one is
    // where the arguments start.
    PathBuf::from(command.split(' ').next().unwrap_or_default())
}

fn holds_something(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|mut held| held.next().is_some())
}

/// Copies a folder into another, less what `but` names at its top, and
/// says how many files went.
fn copy(from: &Path, to: &Path, but: &dyn Fn(&str) -> bool) -> io::Result<usize> {
    fs::create_dir_all(to)?;
    let mut files = 0;
    for held in fs::read_dir(from)? {
        let held = held?;
        let name = held.file_name();
        if but(&name.to_string_lossy()) {
            continue;
        }
        let kind = held.file_type()?;
        if kind.is_dir() {
            files += copy(&held.path(), &to.join(&name), &|_| false)?;
        } else if kind.is_file() {
            fs::copy(held.path(), to.join(&name))?;
            files += 1;
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy built from its sources, which has run, and the folder of one
    /// just installed.
    struct Two {
        root: PathBuf,
        program: PathBuf,
        ours: PathBuf,
    }

    impl Two {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "zyrdesk-moving-{}",
                zyr_proto::random::alphanumeric_string(8)
            ));
            let sources = root.join("my sources");
            let program = sources.join("target").join("release").join("zyrdeskd.exe");
            let write = |path: &str, said: &str| {
                let path = sources.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, said).unwrap();
            };
            write("Cargo.toml", "[workspace]");
            write("data/identity/key", "secret");
            write("data/account.conf", "server = example");
            write("data/screen/vdd_settings.xml", "<vdd/>");
            write("data/logs/service.log", "a long story");
            write("data/pasted/half.zip", "PK");
            Self {
                program,
                ours: root.join("installed").join("data"),
                root,
            }
        }

        fn command(&self) -> String {
            format!("\"{}\" --run-as-service", self.program.display())
        }
    }

    impl Drop for Two {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_new_copy_takes_over_who_this_computer_is_and_what_was_chosen() {
        let two = Two::new();
        let moved = move_in(&two.command(), &two.ours).unwrap();
        let MovedIn::From { files, .. } = moved else {
            panic!("{moved:?}");
        };
        assert_eq!(files, 3);
        let read = |path: &str| fs::read_to_string(two.ours.join(path)).unwrap();
        assert_eq!(read("identity/key"), "secret");
        assert_eq!(read("account.conf"), "server = example");
        assert_eq!(read("screen/vdd_settings.xml"), "<vdd/>");
        assert!(!two.ours.join("logs").exists());
        assert!(!two.ours.join("pasted").exists());
        // The first copy is left whole.
        assert!(two.root.join("my sources/data/identity/key").exists());
    }

    #[test]
    fn a_copy_that_has_run_keeps_what_is_its_own() {
        let two = Two::new();
        // The folder alone is nothing: an installer makes it ahead.
        fs::create_dir_all(two.ours.join("identity")).unwrap();
        assert!(matches!(
            move_in(&two.command(), &two.ours).unwrap(),
            MovedIn::From { .. }
        ));
        fs::write(two.ours.join("account.conf"), "server = mine").unwrap();
        assert_eq!(
            move_in(&two.command(), &two.ours).unwrap(),
            MovedIn::AlreadyAtHome
        );
        assert_eq!(
            fs::read_to_string(two.ours.join("account.conf")).unwrap(),
            "server = mine"
        );
    }

    #[test]
    fn there_is_nothing_to_take_from_oneself_nor_from_a_copy_that_never_ran() {
        let two = Two::new();
        let its_own = two.root.join("my sources").join("data");
        assert_eq!(move_in(&two.command(), &its_own).unwrap(), MovedIn::Nothing);
        fs::remove_dir_all(its_own.join("identity")).unwrap();
        assert_eq!(
            move_in(&two.command(), &two.ours).unwrap(),
            MovedIn::Nothing
        );
        assert!(!two.ours.exists());
    }

    #[test]
    fn the_program_is_read_at_the_head_of_what_windows_runs() {
        for (command, program) in [
            (
                r#""C:\Program Files\ZyrDesk\zyrdeskd.exe" --run-as-service"#,
                r"C:\Program Files\ZyrDesk\zyrdeskd.exe",
            ),
            (
                r"C:\ZyrDesk\zyrdeskd.exe --run-as-service",
                r"C:\ZyrDesk\zyrdeskd.exe",
            ),
            (r"C:\ZyrDesk\zyrdeskd.exe", r"C:\ZyrDesk\zyrdeskd.exe"),
        ] {
            assert_eq!(program_of(command), PathBuf::from(program));
        }
    }
}
