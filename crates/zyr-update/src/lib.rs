//! The versions of ZyrDesk published on GitHub: whether there is one newer
//! than this, what it changes, and its installer brought down whole.
//!
//! Everything comes from one repository, by an encrypted connection whose
//! other end proves it is GitHub, and what is brought down is only kept
//! once it weighs what GitHub says and has the fingerprint GitHub gives.
//! Nothing here runs anything: what is done with an installer is the
//! service's to decide.
//!
//! Every call here waits on the network: never on a thread somebody
//! waits for.

use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use zyr_proto::fact::Fact;

/// Where the versions are listed, the latest first. More than one page of
/// them behind is far enough behind for its changes not to be all told.
const LISTED_AT: &str = "https://api.github.com/repos/Victor-root/ZyrDesk/releases?per_page=50";

/// Where every file of a version is: nothing is brought down from anywhere
/// else, whatever the list says.
const FILES_AT: &str = "https://github.com/Victor-root/ZyrDesk/releases/download/";

/// What a version of the Windows programs is published under, before its
/// number. The server's are in the same list, under names of their own.
const TAG: &str = "windows-";

/// The installer among the files of a version.
const INSTALLER: (&str, &str) = ("ZyrDesk-Setup-", ".exe");

/// How long GitHub is given to answer, and a file to come down: past it, a
/// line this slow is a line that is gone.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);
const DOWN_WITHIN: Duration = Duration::from_secs(60 * 60);

/// More than any installer weighs: past it, it is not one.
const HEAVIEST: u64 = 1 << 30;

/// The most of the list that is read, and of the changes that are told.
const LONGEST_LIST: u64 = 8 << 20;
const MOST_CHANGES: usize = 60;

/// The number of a version, as it is compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    /// The one this program is.
    pub fn ours() -> Self {
        zyr_proto::PRODUCT_VERSION
            .parse()
            .expect("this build has a version")
    }
}

impl FromStr for Version {
    type Err = ();

    fn from_str(said: &str) -> Result<Self, ()> {
        let mut parts = [0; 3];
        let mut said = said.split('.');
        for part in &mut parts {
            *part = said.next().ok_or(())?.parse().map_err(|_| ())?;
        }
        said.next().is_none().then_some(Self(parts)).ok_or(())
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, release] = self.0;
        write!(f, "{major}.{minor}.{release}")
    }
}

/// A version newer than ours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newer {
    pub version: Version,
    /// What changed since ours, the latest first, one line to each.
    pub changes: Vec<String>,
    pub installer: Installer,
}

/// The one file that installs a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installer {
    pub name: String,
    pub bytes: u64,
    url: String,
    /// Its SHA-256, as GitHub gives it.
    fingerprint: String,
}

/// A version as GitHub lists it.
#[derive(Deserialize)]
struct Listed {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    name: String,
    size: u64,
    browser_download_url: String,
    /// `sha256:` and the fingerprint, in hexadecimal.
    digest: Option<String>,
}

/// Asks GitHub for a version newer than that one.
pub fn look(than: Version) -> Result<Option<Newer>, Fact> {
    let mut answer = ask(LISTED_AT)?;
    let list = answer
        .body_mut()
        .with_config()
        .limit(LONGEST_LIST)
        .read_to_string()
        .map_err(|e| Fact::new("update.unreachable").with("detail", e))?;
    newest(&list, than)
}

/// The newest of the versions listed, when it is newer than that one.
fn newest(list: &str, than: Version) -> Result<Option<Newer>, Fact> {
    let listed: Vec<Listed> =
        serde_json::from_str(list).map_err(|e| Fact::new("update.unreadable").with("detail", e))?;
    let mut newer: Vec<(Version, Listed)> = listed
        .into_iter()
        .filter(|listed| !listed.draft)
        .filter_map(|listed| {
            let version: Version = listed.tag_name.strip_prefix(TAG)?.parse().ok()?;
            (version > than).then_some((version, listed))
        })
        .collect();
    newer.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    let changes = newer
        .iter()
        .flat_map(|(_, listed)| listed.body.as_deref().unwrap_or_default().lines())
        .filter_map(|line| line.strip_prefix("- "))
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .take(MOST_CHANGES)
        .collect();
    // One whose files are still on their way up has no installer yet: the
    // one before it will do until the next time.
    Ok(newer
        .into_iter()
        .find_map(|(version, listed)| Some((version, installer_of(listed.assets)?)))
        .map(|(version, installer)| Newer {
            version,
            changes,
            installer,
        }))
}

fn installer_of(files: Vec<File>) -> Option<Installer> {
    let (starts, ends) = INSTALLER;
    files.into_iter().find_map(|file| {
        let fingerprint = file.digest?.strip_prefix("sha256:")?.to_ascii_lowercase();
        // Its name becomes that of a file here: letters, digits, dots and
        // dashes, and nothing that leads elsewhere.
        let plain = file
            .name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        let ours = plain
            && file.name.starts_with(starts)
            && file.name.ends_with(ends)
            && file.browser_download_url.starts_with(FILES_AT)
            && fingerprint.len() == 64
            && (1..=HEAVIEST).contains(&file.size);
        ours.then_some(Installer {
            name: file.name,
            bytes: file.size,
            url: file.browser_download_url,
            fingerprint,
        })
    })
}

/// Brings an installer down into that folder, telling as it goes how many
/// bytes are here, and hands back where it is once it is known to be whole
/// and to be the one GitHub has.
pub fn bring_down(
    installer: &Installer,
    folder: &Path,
    told: impl Fn(u64),
) -> Result<PathBuf, Fact> {
    let mut answer = ask(&installer.url)?;
    // Never more than what was announced, whatever comes.
    let coming = answer
        .body_mut()
        .with_config()
        .limit(HEAVIEST)
        .reader()
        .take(installer.bytes + 1);
    keep(installer, coming, folder, told)
}

fn keep(
    installer: &Installer,
    mut coming: impl Read,
    folder: &Path,
    told: impl Fn(u64),
) -> Result<PathBuf, Fact> {
    let not_written = |e: std::io::Error| Fact::new("update.not_written").with("detail", e);
    fs::create_dir_all(folder).map_err(not_written)?;
    let path = folder.join(&installer.name);
    // Not under the name of an installer until it is one.
    let making = path.with_extension("part");
    let mut file = fs::File::create(&making).map_err(not_written)?;
    let mut weighed = Sha256::new();
    let mut here = 0;
    let mut piece = vec![0; 256 * 1024];
    loop {
        let read = coming
            .read(&mut piece)
            .map_err(|e| Fact::new("update.unreachable").with("detail", e))?;
        if read == 0 {
            break;
        }
        weighed.update(&piece[..read]);
        file.write_all(&piece[..read]).map_err(not_written)?;
        here += read as u64;
        told(here.min(installer.bytes));
    }
    file.sync_all().map_err(not_written)?;
    drop(file);
    let fingerprint: String = weighed
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if here != installer.bytes || fingerprint != installer.fingerprint {
        let _ = fs::remove_file(&making);
        return Err(Fact::new("update.damaged"));
    }
    fs::rename(&making, &path).map_err(not_written)?;
    Ok(path)
}

fn ask(url: &str) -> Result<ureq::http::Response<ureq::Body>, Fact> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(ANSWERS_WITHIN))
        .timeout_recv_response(Some(ANSWERS_WITHIN))
        .timeout_recv_body(Some(DOWN_WITHIN))
        // GitHub asks every program for a name; this says which product,
        // and nothing of whose computer it is.
        .user_agent("ZyrDesk")
        .build()
        .into();
    agent.get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(status) => Fact::new("update.refused").with("status", status),
        e => Fact::new("update.unreachable").with("detail", e),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(said: &str) -> Version {
        said.parse().unwrap()
    }

    /// A version as GitHub lists it, its installer weighing 7 bytes.
    fn listed(tag: &str, body: &str) -> serde_json::Value {
        let name = format!("ZyrDesk-Setup-{}.exe", tag.trim_start_matches(TAG));
        serde_json::json!({
            "tag_name": tag,
            "draft": false,
            "prerelease": true,
            "body": body,
            "assets": [
                { "name": "notes.txt", "size": 3, "digest": null,
                  "browser_download_url": format!("{FILES_AT}{tag}/notes.txt") },
                { "name": name, "size": 7,
                  "digest": format!("sha256:{}", "AB".repeat(32)),
                  "browser_download_url": format!("{FILES_AT}{tag}/{name}") },
            ],
        })
    }

    #[test]
    fn versions_are_compared_by_their_numbers() {
        assert!(version("0.1.1000") > version("0.1.999"));
        assert!(version("0.2.0") > version("0.1.1000"));
        assert_eq!(version("0.1.7").to_string(), "0.1.7");
        for wrong in ["", "1", "0.1", "0.1.2.3", "0.1.x", "v0.1.2"] {
            assert!(wrong.parse::<Version>().is_err(), "{wrong}");
        }
        let _ = Version::ours();
    }

    #[test]
    fn the_newest_is_offered_with_what_changed_since_ours() {
        let list = serde_json::json!([
            listed(
                "windows-0.1.9",
                "- The sound is in step\r\n- Faster\n\nInstaller : ...\n"
            ),
            listed("ffmpeg-abcdef", "- not a version"),
            listed("v1.0.0", "- the server's"),
            listed("windows-0.1.10", "- A new look\n"),
            listed("windows-0.1.8", "- what we have"),
        ])
        .to_string();
        let newer = newest(&list, version("0.1.8")).unwrap().unwrap();
        assert_eq!(newer.version, version("0.1.10"));
        assert_eq!(
            newer.changes,
            ["A new look", "The sound is in step", "Faster"]
        );
        assert_eq!(newer.installer.name, "ZyrDesk-Setup-0.1.10.exe");
        assert_eq!(newer.installer.fingerprint, "ab".repeat(32));
        assert_eq!(newest(&list, version("0.1.10")), Ok(None));
        assert_eq!(newest("[]", version("0.1.8")), Ok(None));
        assert_eq!(
            newest("<html>", version("0.1.8")).unwrap_err().code(),
            "update.unreadable"
        );
    }

    #[test]
    fn a_version_whose_installer_is_not_there_yet_waits_for_it() {
        let mut coming = listed("windows-0.1.10", "- A new look");
        coming["assets"] = serde_json::json!([]);
        let list = serde_json::json!([coming, listed("windows-0.1.9", "- Faster")]).to_string();
        let newer = newest(&list, version("0.1.8")).unwrap().unwrap();
        assert_eq!(newer.version, version("0.1.9"));
    }

    #[test]
    fn an_installer_from_elsewhere_or_without_a_fingerprint_is_no_installer() {
        let offered = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut one = listed("windows-0.1.9", "");
            change(&mut one["assets"][1]);
            newest(&serde_json::json!([one]).to_string(), version("0.1.8")).unwrap()
        };
        assert!(offered(&|_| {}).is_some());
        assert!(offered(&|file| file["digest"] = serde_json::Value::Null).is_none());
        assert!(offered(&|file| file["digest"] = "sha256:12".into()).is_none());
        assert!(
            offered(&|file| file["browser_download_url"] = "https://example.com/x.exe".into())
                .is_none()
        );
        assert!(offered(&|file| file["name"] = r"ZyrDesk-Setup-..\..\x.exe".into()).is_none());
        assert!(offered(&|file| file["size"] = 0.into()).is_none());
    }

    #[test]
    fn an_installer_is_kept_whole_or_not_at_all() {
        let folder = std::env::temp_dir().join(format!(
            "zyrdesk-update-{}",
            zyr_proto::random::alphanumeric_string(8)
        ));
        let wanted = b"MZ, really";
        let installer = Installer {
            name: "ZyrDesk-Setup-0.1.9.exe".to_string(),
            bytes: wanted.len() as u64,
            url: String::new(),
            fingerprint: Sha256::digest(wanted)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        };
        let heard = std::cell::Cell::new(0);
        let path = keep(&installer, &wanted[..], &folder, |here| heard.set(here)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), wanted);
        assert_eq!(heard.get(), wanted.len() as u64);
        fs::remove_file(&path).unwrap();
        // Cut short, longer than said, or another one altogether.
        for wrong in [&b"MZ, real"[..], b"MZ, really?", b"MZ, reaLLy"] {
            let refused = keep(&installer, wrong, &folder, |_| {}).unwrap_err();
            assert_eq!(refused.code(), "update.damaged");
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        fs::remove_dir_all(&folder).unwrap();
    }
}
