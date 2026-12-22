//! What the service and the programs driving it say to each other.
//!
//! One message per line: a verb, then `key=value` fields separated by
//! spaces. The same shape as the files the product writes, and for the
//! same reason: a channel that can be read with the eyes is a channel
//! that can be diagnosed.
//!
//! Unknown fields are ignored rather than refused. A newer program
//! talking to an older service loses what the old one cannot do, instead
//! of failing outright, and an unknown verb says plainly which side is
//! behind.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use zyr_broker::rest::Access;
use zyr_proto::clipboard::HowFar;
use zyr_proto::fact::Fact;
use zyr_proto::fields::{bytes_packed, bytes_unpacked, packed, unpacked};
use zyr_proto::fingerprint::Fingerprint;
use zyr_proto::rights::Rights;
use zyr_proto::session::{Preferred, WantedScreen};

/// Version of this dialect.
///
/// It only ever grows, and the service announces it: two halves of the
/// product installed at different times must be able to say so rather
/// than misunderstand each other quietly. A field that goes counts as
/// much as one that arrives, since the two halves would then no longer
/// be saying the same things to each other.
pub const PROTOCOL: u32 = 41;

/// Identifies one way out, for as long as it stays open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WayId(pub u64);

impl fmt::Display for WayId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// What stands between a computer meant to be reachable and being one.
///
/// Only ever read when it is not reachable. Without it, an engine that
/// cannot run and a door that is opening look exactly alike from a
/// window, and the first one never stops looking like it is about to
/// work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Holdup {
    /// Nothing is wrong: it is on its way up.
    #[default]
    Starting,
    /// FFmpeg is missing from `vendor/ffmpeg`, and the engine cannot make
    /// a picture without it.
    EngineMissing,
    /// ZyrDesk is not running where the screen is, so nobody at this
    /// computer would see it being taken over.
    Unseen,
}

impl Holdup {
    fn spelled(self) -> &'static str {
        match self {
            Holdup::Starting => "starting",
            Holdup::EngineMissing => "engine-missing",
            Holdup::Unseen => "unseen",
        }
    }

    /// What a word means, the ordinary case standing in for anything
    /// this half of the product has never heard of.
    fn read(said: &str) -> Self {
        match said {
            "engine-missing" => Holdup::EngineMissing,
            "unseen" => Holdup::Unseen,
            _ => Holdup::Starting,
        }
    }
}

/// A line that did not say what it was supposed to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed(pub String);

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Malformed {}

/// What a program asks the service to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// What this computer is doing, and who it is.
    Standing,
    /// Opens a way to a remote computer, and keeps it open.
    Reach {
        host: String,
        peer: Fingerprint,
        /// The rate the session asks for, in kilobits per second, and
        /// its frames per second: what the tunnel is sized to carry.
        bitrate_kbps: u32,
        fps: u32,
        /// Whether the way may only be opened where this computer
        /// stands: at the addresses this local network announced, with
        /// nothing asked of any server.
        ///
        /// Ordinarily a computer of the account is reached through a
        /// meeting the server arranges, even one on this very network,
        /// because a meeting brings more roads than an address does. This
        /// asks for the opposite and asks for it plainly: one network,
        /// one road, no account, no meeting, no relay. It is what lets a
        /// session between two computers in the same room owe nothing to
        /// a line that leaves the house, and what lets anyone tell the
        /// two apart when a session goes quiet.
        only_here: bool,
    },
    /// Asks the far computer to press Ctrl+Alt+Del on itself.
    ///
    /// Through the way and never through the engines. Windows keeps that
    /// combination for itself at both ends: the computer watching never
    /// sees it, and no engine may type it on the computer being watched.
    /// The far ZyrDesk presses it on its own machine, which is the one
    /// program there the system will let.
    SecureAttention { way: WayId },
    /// Asks the far computer to put its lock screen up.
    ///
    /// What stands in for Windows+L, which cannot travel: Windows keeps
    /// that combination where no program can reach it, at both ends of a
    /// session, and it keeps the raising of a lock screen for programs
    /// sitting at the desk being locked. So the ask goes round the same
    /// way Ctrl+Alt+Del does, and the far ZyrDesk does it from the one
    /// place its own Windows will take it from.
    LockScreen { way: WayId },
    /// Asks the far computer to silence its own speakers for the length
    /// of the session, or to let them play again.
    ///
    /// A choice made by whoever is watching, which is why it travels at
    /// all: the person taking control of a machine in another room is the
    /// only one who knows that the room should go quiet, and a setting on
    /// that machine would have to be walked over to.
    Hush { way: WayId, quiet: bool },
    /// Asks the far computer to wake its virtual screen for a picture
    /// like that one, or, with nothing asked for, to put it back to sleep.
    ///
    /// That screen is what lets a computer be asked for a picture its own
    /// screen could not draw, and it sleeps whenever no session wants it:
    /// a machine nobody is looking at has the screens its owner plugged
    /// in and no others. Asked at the opening of a session and answered
    /// before the picture opens, because the picture is made at the size
    /// this answers.
    FarScreen {
        way: WayId,
        wanted: Option<WantedScreen>,
    },
    /// Asks the far computer what shape its pointer has right now.
    ///
    /// Asked through an open way, so during a session, and asked several
    /// times a second while a hand is moving: the pointer is drawn on
    /// this computer so that it follows the hand with no network in
    /// between, and this is the only thing that says what shape to draw.
    /// Nothing is remembered of it at either end; a shape is worth
    /// nothing a moment after it was read.
    FarPointer { way: WayId },
    /// Asks the far computer which screens it is showing on.
    ///
    /// Asked through an open way, so during a session: a machine with two
    /// screens plugged in serves one of them, and the list is what the
    /// session's menu offers to choose from. Nothing said back is « it
    /// has not said », never « that computer has no screen ».
    FarScreens { way: WayId },
    /// Asks the far computer to serve its picture from that screen.
    ///
    /// Nothing named is its main screen, which is what every session asks
    /// for until somebody says otherwise. Its engine changes screen where
    /// it stands, so this is answered like any other order carried out.
    FilmFarScreen { way: WayId, id: Option<String> },
    /// How far the files being pasted on this computer have got.
    ///
    /// Asked five times a second by whoever draws the bar, while a
    /// session runs: the service is the one bringing the bytes in, and
    /// the only one that knows.
    FilesComing,
    /// Ties an open way to the process using it: the way closes on its
    /// own once that process is gone, whatever became of whoever asked.
    Hold { way: WayId, process: u32 },
    /// Closes a way.
    Release { way: WayId },
    /// The ZyrDesk computers seen on the local network.
    Peers,
    /// The sessions this computer is holding towards others.
    ///
    /// What lets a window that was closed, updated or killed find the
    /// session again instead of opening on an empty home screen.
    Sessions,
    /// The computers connected to this one right now, controlling it.
    ///
    /// The reverse of `Sessions`, and asked for the same reason: a
    /// window showing this computer's own screen has no way of knowing
    /// who else is looking at it, and the interface it is drawn from
    /// needs an identity to put a name to, and to disconnect.
    Watching,
    /// The sessions that took place on this computer, the latest first:
    /// those it opened towards others and those others opened towards it.
    History,
    /// The thumbnail of that computer's wallpaper, as the last session
    /// with it brought it.
    Wallpaper { peer: Fingerprint },
    /// Wakes that computer of this network, switched off or asleep.
    Wake { peer: Fingerprint },
    /// Decides whether this computer accepts being controlled.
    ///
    /// A decision and not a state: it survives a restart, since a
    /// computer that let itself be reached again the next morning
    /// would be honouring nobody's wish.
    SetHosting { on: bool },
    /// Decides whether the ZyrDesk of the local network are let in
    /// without anyone having to recognise them one by one.
    SetTrust { on: bool },
    /// Decides whether the tunnel's packets carry their congestion mark.
    ///
    /// One of the two switches of a network comparison, and no more:
    /// the door is reopened on it, which ends a session opened towards
    /// this computer.
    SetEcn { on: bool },
    /// Decides whether the door listens on the product's own port or on
    /// one the system picks. The other switch of the same comparison.
    SetFixedPort { on: bool },
    /// Writes a computer down.
    ///
    /// What is left when the network announces nothing: on a network
    /// that drops the announcements, recognising the other machine by
    /// hand is the only way in, and it has to be doable from a window
    /// like everything else.
    ///
    /// The fingerprint alone lets that computer come in. With an address
    /// it is also kept on the home screen, so that reaching it again
    /// never costs anybody a second copying.
    Authorize {
        peer: Fingerprint,
        host: Option<String>,
        name: Option<String>,
    },
    /// Takes a computer written down off both lists: it no longer shows,
    /// and it no longer comes in.
    Forget { peer: Fingerprint },
    /// Closes the connection a computer is watching this one through,
    /// right now.
    ///
    /// Nothing asked of the far computer, and nothing said to it either:
    /// this is the door closing on its own connection, the same way
    /// turning hosting off does, except that this one is aimed and does
    /// not touch anybody else's.
    Kick { peer: Fingerprint },
    /// Decides whether this computer is reachable from the moment it
    /// powers on, before anybody has signed in.
    ///
    /// The service registers itself with Windows either way; this is the
    /// difference between Windows starting it on its own and it waiting
    /// to be asked.
    SetAtBoot { on: bool },
    /// Whether a newer version is published, and how far this computer is
    /// on its way to it.
    Update,
    /// Looks for one now, without waiting for the next time.
    LookForUpdate,
    /// Installs the one found, once no session is open.
    InstallUpdate,
    /// Asks the service to stop.
    ///
    /// What « quit » means, from an interface: closing the window has to
    /// be able to take everything with it. Stopping a service through
    /// Windows asks for administrator rights every single time, so the
    /// service stops itself instead, on a channel it already answers.
    Stop,
    /// This computer's journal, gathered.
    ///
    /// Asked of the service rather than read off the disk, because half
    /// of what a journal says is what the service holds: this computer's
    /// fingerprint, what stands in the way of it being reachable, who it
    /// sees on the network. A window reading the files by itself would
    /// have a page missing exactly the lines nobody can work out alone.
    ///
    /// `sift` is what was written in the box above the button, and it is
    /// carried here rather than applied to the page afterwards: only the
    /// last hundred and twenty lines of each file reach a page, and six
    /// lines about one thing are almost never among them.
    Journal { sift: String },
    /// Another computer's journal, fetched from it.
    ///
    /// The whole point of it: reading the far machine's journal spares
    /// walking to it, which is the errand a remote desktop exists to
    /// spare. It travels on the product's own channel, between the two
    /// halves of ZyrDesk, and no engine is any the wiser.
    FarJournal {
        host: String,
        peer: Fingerprint,
        sift: String,
    },
    /// Empties another computer's journal.
    ///
    /// The other half of reading it. A fault is found by emptying both
    /// journals, doing the thing that goes wrong, and reading both;
    /// being able to empty only one of the two leaves the walk to the
    /// other machine exactly where it was.
    ClearFarJournal { host: String, peer: Fingerprint },
    /// What a session opened from this computer is set to.
    Settings,
    /// Changes it, for this session and all the ones after.
    Choose { preferred: Preferred },
    /// Whether this computer is attached to an account, and how the
    /// link stands.
    Account,
    /// Attaches this computer to an account, on a server.
    ///
    /// The service does the attaching and keeps what comes of it: it is
    /// the one holding this computer's key, which is what the server
    /// asks to be proven, and the one that stays up once the window has
    /// gone. A server nobody vouches for is answered with the key it
    /// presented rather than taken or refused: the person compares it
    /// with what the installation showed, and asks again with it pinned.
    Attach(Attach),
    /// Takes this computer off its account: the link is forgotten here,
    /// and the device is revoked at the server.
    Detach,
    /// The devices of the account, this computer included.
    Devices,
    /// Renames one of them, at the server.
    RenameDevice { device: String, name: String },
    /// Revokes one of them: it can no longer speak for the account, and
    /// its sessions close.
    RevokeDevice { device: String },
    /// The contacts of the account, and the requests either way.
    Contacts,
    /// Asks someone to become a contact, by username.
    Invite { username: String },
    /// Says yes or no to a request someone made.
    AnswerContact { contact: String, accept: bool },
    /// Withdraws a request, or ends a contact: what it was lent goes
    /// with it.
    RemoveContact { contact: String },
    /// What the account lends its contacts, computer by computer.
    Lent,
    /// Lends a computer of the account to a contact, or changes what
    /// the contact may do on it.
    Lend {
        device: String,
        with: String,
        rights: Rights,
    },
    /// Takes back what was lent.
    TakeBack { share: String },
    /// The contacts waiting at the door for someone here to say yes.
    Knocks,
    /// Says yes, or no, to one of them.
    Accord { knock: u64, yes: bool },
}

impl Request {
    pub fn parse(line: &str) -> Result<Self, Malformed> {
        let (verb, rest) = split_verb(line);
        let fields = Fields(rest);
        match verb {
            "standing" => Ok(Request::Standing),
            "reach" => Ok(Request::Reach {
                host: unpacked(fields.text("host")?),
                peer: fields.parsed("peer")?,
                bitrate_kbps: fields.parsed("bitrate")?,
                fps: fields.parsed("fps")?,
                // Absent from an older half of the product, which knew
                // only the one way of reaching a computer: the one this
                // says no to.
                only_here: fields.flag("here", false),
            }),
            "sas" => Ok(Request::SecureAttention {
                way: WayId(fields.parsed("way")?),
            }),
            "lock" => Ok(Request::LockScreen {
                way: WayId(fields.parsed("way")?),
            }),
            "hush" => Ok(Request::Hush {
                way: WayId(fields.parsed("way")?),
                quiet: fields.text("quiet")? == "yes",
            }),
            "farscreen" => Ok(Request::FarScreen {
                way: WayId(fields.parsed("way")?),
                wanted: match fields.text("screen")? {
                    "none" => None,
                    asked => Some(asked.parse().map_err(Malformed)?),
                },
            }),
            "farpointer" => Ok(Request::FarPointer {
                way: WayId(fields.parsed("way")?),
            }),
            "farscreens" => Ok(Request::FarScreens {
                way: WayId(fields.parsed("way")?),
            }),
            "filmfar" => Ok(Request::FilmFarScreen {
                way: WayId(fields.parsed("way")?),
                id: match fields.text("screen")? {
                    "main" => None,
                    named => Some(named.to_string()),
                },
            }),
            "files-coming" => Ok(Request::FilesComing),
            "hold" => Ok(Request::Hold {
                way: WayId(fields.parsed("way")?),
                process: fields.parsed("process")?,
            }),
            "release" => Ok(Request::Release {
                way: WayId(fields.parsed("way")?),
            }),
            "peers" => Ok(Request::Peers),
            "sessions" => Ok(Request::Sessions),
            "watching" => Ok(Request::Watching),
            "history" => Ok(Request::History),
            "wallpaper" => Ok(Request::Wallpaper {
                peer: fields.parsed("peer")?,
            }),
            "wake" => Ok(Request::Wake {
                peer: fields.parsed("peer")?,
            }),
            "hosting" => Ok(Request::SetHosting {
                on: fields.text("on")? == "yes",
            }),
            "trusting" => Ok(Request::SetTrust {
                on: fields.text("on")? == "yes",
            }),
            "ecn" => Ok(Request::SetEcn {
                on: fields.text("on")? == "yes",
            }),
            "fixed-port" => Ok(Request::SetFixedPort {
                on: fields.text("on")? == "yes",
            }),
            "authorize" => Ok(Request::Authorize {
                peer: fields.parsed("peer")?,
                host: fields.text("host").ok().map(unpacked),
                name: fields.text("name").ok().map(unpacked),
            }),
            "forget" => Ok(Request::Forget {
                peer: fields.parsed("peer")?,
            }),
            "kick" => Ok(Request::Kick {
                peer: fields.parsed("peer")?,
            }),
            "at-boot" => Ok(Request::SetAtBoot {
                on: fields.text("on")? == "yes",
            }),
            "stop" => Ok(Request::Stop),
            "journal" => Ok(Request::Journal {
                sift: fields.said("sift"),
            }),
            "far-journal" => Ok(Request::FarJournal {
                host: unpacked(fields.text("host")?),
                peer: fields.parsed("peer")?,
                sift: fields.said("sift"),
            }),
            "clear-far-journal" => Ok(Request::ClearFarJournal {
                host: unpacked(fields.text("host")?),
                peer: fields.parsed("peer")?,
            }),
            "settings" => Ok(Request::Settings),
            "choose" => Ok(Request::Choose {
                preferred: fields.preferred(),
            }),
            "account" => Ok(Request::Account),
            "attach" => Ok(Request::Attach(Attach {
                server: unpacked(fields.text("server")?),
                username: unpacked(fields.text("username")?),
                password: unpacked(fields.text("password")?),
                register: fields.flag("register", false).then(|| Registering {
                    email: fields.text("email").ok().map(unpacked),
                    invitation: fields.text("invitation").ok().map(unpacked),
                }),
                name: fields.text("name").ok().map(unpacked).unwrap_or_default(),
                pin: fields.parsed("pin").ok(),
            })),
            "detach" => Ok(Request::Detach),
            "devices" => Ok(Request::Devices),
            "rename-device" => Ok(Request::RenameDevice {
                device: fields.text("device")?.to_string(),
                name: unpacked(fields.text("name")?),
            }),
            "revoke-device" => Ok(Request::RevokeDevice {
                device: fields.text("device")?.to_string(),
            }),
            "contacts" => Ok(Request::Contacts),
            "invite" => Ok(Request::Invite {
                username: unpacked(fields.text("username")?),
            }),
            "answer-contact" => Ok(Request::AnswerContact {
                contact: fields.text("contact")?.to_string(),
                accept: fields.flag("accept", false),
            }),
            "remove-contact" => Ok(Request::RemoveContact {
                contact: fields.text("contact")?.to_string(),
            }),
            "lent" => Ok(Request::Lent),
            "lend" => Ok(Request::Lend {
                device: fields.text("device")?.to_string(),
                with: unpacked(fields.text("with")?),
                rights: fields.rights(),
            }),
            "take-back" => Ok(Request::TakeBack {
                share: fields.text("share")?.to_string(),
            }),
            "knocks" => Ok(Request::Knocks),
            "update" => Ok(Request::Update),
            "look-for-update" => Ok(Request::LookForUpdate),
            "install-update" => Ok(Request::InstallUpdate),
            "accord" => Ok(Request::Accord {
                knock: fields.parsed("knock")?,
                yes: fields.flag("yes", false),
            }),
            other => Err(Malformed(format!("unknown verb {other:?}"))),
        }
    }
}

impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Request::Standing => f.write_str("standing"),
            Request::Reach {
                host,
                peer,
                bitrate_kbps,
                fps,
                only_here,
            } => write!(
                f,
                "reach host={} peer={peer} bitrate={bitrate_kbps} fps={fps} here={}",
                packed(host),
                said(*only_here)
            ),
            Request::SecureAttention { way } => write!(f, "sas way={way}"),
            Request::LockScreen { way } => write!(f, "lock way={way}"),
            Request::FarScreen { way, wanted } => match wanted {
                Some(screen) => write!(f, "farscreen way={way} screen={screen}"),
                None => write!(f, "farscreen way={way} screen=none"),
            },
            Request::Hush { way, quiet } => write!(f, "hush way={way} quiet={}", said(*quiet)),
            Request::FarPointer { way } => write!(f, "farpointer way={way}"),
            Request::FarScreens { way } => write!(f, "farscreens way={way}"),
            // « main » rather than nothing at all: a field with no value
            // is a field nobody wrote, and the identifiers themselves are
            // device paths, full of backslashes, which none is spelled as.
            Request::FilmFarScreen { way, id } => write!(
                f,
                "filmfar way={way} screen={}",
                id.as_deref().unwrap_or("main")
            ),
            Request::FilesComing => f.write_str("files-coming"),
            Request::Hold { way, process } => write!(f, "hold way={way} process={process}"),
            Request::Release { way } => write!(f, "release way={way}"),
            Request::Peers => f.write_str("peers"),
            Request::Sessions => f.write_str("sessions"),
            Request::Watching => f.write_str("watching"),
            Request::History => f.write_str("history"),
            Request::Wallpaper { peer } => write!(f, "wallpaper peer={peer}"),
            Request::Wake { peer } => write!(f, "wake peer={peer}"),
            Request::SetHosting { on } => write!(f, "hosting on={}", said(*on)),
            Request::SetTrust { on } => write!(f, "trusting on={}", said(*on)),
            Request::SetEcn { on } => write!(f, "ecn on={}", said(*on)),
            Request::SetFixedPort { on } => write!(f, "fixed-port on={}", said(*on)),
            Request::Authorize { peer, host, name } => {
                write!(f, "authorize peer={peer}")?;
                if let Some(host) = host {
                    write!(f, " host={}", packed(host))?;
                }
                if let Some(name) = name {
                    write!(f, " name={}", packed(name))?;
                }
                Ok(())
            }
            Request::Forget { peer } => write!(f, "forget peer={peer}"),
            Request::Kick { peer } => write!(f, "kick peer={peer}"),
            Request::SetAtBoot { on } => write!(f, "at-boot on={}", said(*on)),
            Request::Stop => f.write_str("stop"),
            Request::Journal { sift } => write!(f, "journal sift={}", packed(sift)),
            Request::FarJournal { host, peer, sift } => {
                write!(
                    f,
                    "far-journal host={} peer={peer} sift={}",
                    packed(host),
                    packed(sift)
                )
            }
            Request::ClearFarJournal { host, peer } => {
                write!(f, "clear-far-journal host={} peer={peer}", packed(host))
            }
            Request::Settings => f.write_str("settings"),
            Request::Choose { preferred } => write!(f, "choose {}", spelled(preferred)),
            Request::Account => f.write_str("account"),
            Request::Attach(attach) => {
                write!(
                    f,
                    "attach server={} username={} password={} name={}",
                    packed(&attach.server),
                    packed(&attach.username),
                    packed(&attach.password),
                    packed(&attach.name)
                )?;
                if let Some(pin) = attach.pin {
                    write!(f, " pin={pin}")?;
                }
                if let Some(registering) = &attach.register {
                    f.write_str(" register=yes")?;
                    if let Some(email) = &registering.email {
                        write!(f, " email={}", packed(email))?;
                    }
                    if let Some(invitation) = &registering.invitation {
                        write!(f, " invitation={}", packed(invitation))?;
                    }
                }
                Ok(())
            }
            Request::Detach => f.write_str("detach"),
            Request::Devices => f.write_str("devices"),
            Request::RenameDevice { device, name } => {
                write!(f, "rename-device device={device} name={}", packed(name))
            }
            Request::RevokeDevice { device } => write!(f, "revoke-device device={device}"),
            Request::Contacts => f.write_str("contacts"),
            Request::Invite { username } => write!(f, "invite username={}", packed(username)),
            Request::AnswerContact { contact, accept } => write!(
                f,
                "answer-contact contact={contact} accept={}",
                said(*accept)
            ),
            Request::RemoveContact { contact } => write!(f, "remove-contact contact={contact}"),
            Request::Lent => f.write_str("lent"),
            Request::Lend {
                device,
                with,
                rights,
            } => write!(
                f,
                "lend device={device} with={} {}",
                packed(with),
                Spelled(rights)
            ),
            Request::TakeBack { share } => write!(f, "take-back share={share}"),
            Request::Knocks => f.write_str("knocks"),
            Request::Update => f.write_str("update"),
            Request::LookForUpdate => f.write_str("look-for-update"),
            Request::InstallUpdate => f.write_str("install-update"),
            Request::Accord { knock, yes } => {
                write!(f, "accord knock={knock} yes={}", said(*yes))
            }
        }
    }
}

/// How what a visitor may do travels: one yes-or-no each.
struct Spelled<'a>(&'a Rights);

impl fmt::Display for Spelled<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "keyboard={} mouse={} unattended={}",
            said(self.0.keyboard),
            said(self.0.mouse),
            said(self.0.unattended)
        )
    }
}

/// How a yes-or-no travels.
fn said(yes: bool) -> &'static str {
    if yes { "yes" } else { "no" }
}

/// How whether a computer of the account accepts remote access travels:
/// the same words the holdup above uses for what stands in the way.
fn access_spelled(access: Access) -> &'static str {
    match access {
        Access::Off => "off",
        Access::Ready => "ready",
        Access::Starting => "starting",
        Access::EngineMissing => "engine-missing",
        Access::EngineWontStand => "engine-wont-stand",
    }
}

/// What a word means, a computer on its way up standing in for anything
/// this half of the product has never heard of, as for the holdup.
fn access_read(said: &str) -> Access {
    match said {
        "off" => Access::Off,
        "ready" => Access::Ready,
        "engine-missing" => Access::EngineMissing,
        "engine-wont-stand" => Access::EngineWontStand,
        _ => Access::Starting,
    }
}

/// The fields a set of preferences travels as, shared by the question
/// and the answer so the two can never drift apart.
fn spelled(preferred: &Preferred) -> String {
    format!(
        "asked={} bitrate={} codec={} display={} mouse={} stats={} hush={} keys={} \
         steady={} clipboard={}",
        preferred.asked,
        preferred.bitrate_kbps,
        preferred.codec,
        preferred.display_mode,
        if preferred.absolute_mouse {
            "desktop"
        } else {
            "game"
        },
        said(preferred.stats_overlay),
        said(preferred.mute_far_speakers),
        said(preferred.system_keys),
        said(preferred.steady_far_rate),
        said(preferred.shared_clipboard)
    )
}

/// What this computer is doing, and who it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// Dialect the service speaks.
    pub protocol: u32,
    /// The code the service was built from.
    ///
    /// The window shows it beside its own. Two halves of the product
    /// built at different times is the one fault nobody thinks to check
    /// for, and the one that wastes the most time.
    pub build: String,
    /// What other computers pin to reach this one.
    pub fingerprint: Fingerprint,
    /// Whether this computer can be reached right now.
    pub hosting: bool,
    /// What is in the way when it is not, which is meaningless when it
    /// is.
    pub holdup: Holdup,
    /// Whether it is meant to be. The two differ while the engine is
    /// starting, and after it has given up.
    pub wanted: bool,
    /// Whether the ZyrDesk of the local network are let in without
    /// anyone recognising them one by one.
    pub trusting: bool,
    /// Whether the packets of the tunnel carry their congestion
    /// mark.
    pub ecn: bool,
    /// Whether the door listens on the product's own port.
    pub fixed_port: bool,
    /// Whether Windows starts the service on its own, so that this
    /// computer answers before anybody has signed in.
    pub at_boot: bool,
    /// Ways out currently open.
    pub ways: usize,
}

/// A way open towards a remote computer, and where its player connects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reached {
    pub way: WayId,
    /// Name of the local link the player connects to: through it, the
    /// far computer's engine.
    pub link: String,
}

/// A ZyrDesk this computer can show on its home screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// Name its owner knows it by.
    pub name: String,
    pub fingerprint: Fingerprint,
    /// Where to reach it, as it was announced or as it was written.
    ///
    /// Text and not an address: a computer written down by hand is
    /// reached at whatever was typed, which is not always something this
    /// program gets to interpret.
    pub host: String,
    pub port: u16,
    /// Whether it is announcing itself right now.
    ///
    /// A computer written down by hand shows on a network that carries
    /// no announcement at all, and there it is never seen. Saying so is
    /// the difference between a machine that is off and one this network
    /// simply cannot hear.
    pub seen: bool,
    /// Whether somebody wrote it down by hand.
    ///
    /// Only those can be taken off again: what the network announces
    /// comes back the moment it is removed.
    pub written: bool,
    /// What the account says of it, when it is one of the account's own
    /// computers or one a contact shared.
    ///
    /// The third place a computer comes from, beside the network and the
    /// hand. A computer on the network and of the account is one card,
    /// with the network's address and the account's word on it.
    pub account: Option<OfAccount>,
    /// How long a question takes to come back from it, in milliseconds,
    /// when the local network has measured it. Nothing for a computer
    /// only the account or a hand knows: nothing here times the road to
    /// it.
    pub round_trip_ms: Option<u32>,
    /// When a thumbnail of its wallpaper last came from it, in seconds
    /// since 1970: what tells the window to ask for it again. Nothing
    /// before a first session brought one.
    pub wallpaper: Option<u64>,
    /// Whether it can be woken from here, its card being known.
    pub wakeable: bool,
}

/// What the account says of a computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfAccount {
    /// Its identifier at the server, which is what a session towards it
    /// is asked by when the network does not carry it.
    pub device: String,
    /// Whether it is connected to the server right now.
    pub online: bool,
    /// Whether it accepts remote access, and if not, why.
    pub access: Access,
    /// The username of its owner, when it was shared with this account
    /// rather than being one of its own.
    pub shared_by: Option<String>,
}

/// The link of this computer to an account, as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// `https://host:port`.
    pub server: String,
    /// What the server calls itself.
    pub name: String,
    pub username: String,
    /// This computer's identifier at the server.
    pub device: String,
    /// Whether the live channel to the server is open right now.
    pub connected: bool,
    /// Why it is not, while it is not.
    pub trouble: Option<Fact>,
}

/// Creating the account on the way, rather than entering one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Registering {
    pub email: Option<String>,
    pub invitation: Option<String>,
}

/// What attaching this computer to an account takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attach {
    /// The server, as the person typed it.
    pub server: String,
    pub username: String,
    pub password: String,
    /// Present when the account is to be created first.
    pub register: Option<Registering>,
    /// What this computer is called at the server. Empty takes the name
    /// Windows gives it.
    pub name: String,
    /// The key of a server nobody vouches for, confirmed by the person
    /// against what the installation showed.
    pub pin: Option<Fingerprint>,
}

/// One device of the account, as the server lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub fingerprint: Fingerprint,
    pub online: bool,
    pub access: Access,
    /// Whether it is this computer.
    pub this: bool,
    /// When it was last connected, in seconds since the epoch, when it
    /// is not now.
    pub last_seen: Option<u64>,
}

/// Someone the account is in touch with, or asked to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub id: String,
    pub username: String,
    /// Both said yes; otherwise a request still waiting for an answer.
    pub accepted: bool,
    /// Whether this account asked, or was asked.
    pub asked_by_me: bool,
    /// Whether any computer of theirs is connected to the server.
    pub online: bool,
}

/// One computer of the account lent to one contact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lent {
    pub share: String,
    /// The computer, by its identifier at the server.
    pub device: String,
    /// The contact, by username.
    pub with: String,
    pub rights: Rights,
}

/// A session this computer is holding towards another.
///
/// Described from the service's side, which is the only side that
/// survives everything: it holds the way whether or not the program that
/// asked for it is still there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub way: WayId,
    /// Remote computer, as the person named it when asking.
    pub towards: String,
    /// Fingerprint it was recognised by. What matches a session to a
    /// computer on screen, since an address can change and a name is
    /// not unique.
    pub peer: Fingerprint,
    /// Number the system knows the player by. What lets a window find
    /// the session's own window among all the others.
    pub process: u32,
    /// Name of the local link the player of this session connects to:
    /// from this computer, the far one only exists there.
    pub at: String,
    /// How long the picture has been up.
    pub since: Duration,
    /// The real address the packets go to right now: the road the
    /// session takes.
    pub via: String,
    /// Whether that address is the server's relay, which carries the
    /// session while no direct road does.
    pub relayed: bool,
    /// How long that road takes to come back, in milliseconds.
    pub round_trip_ms: u64,
}

/// A contact's computer waiting at the door for someone at this one to
/// say yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Knock {
    /// What the answer names it by.
    pub id: u64,
    /// Whose computer it is, by username.
    pub who: String,
    /// What it will be lent once in.
    pub rights: Rights,
    /// How long it still waits before it is turned away.
    pub left: Duration,
}

/// How far this computer is on its way to a newer version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    /// This build was made by hand: no published one is newer or older.
    #[default]
    ByHand,
    /// Whether there is one is being asked.
    Looking,
    /// None that was heard of.
    UpToDate,
    /// One is published, and waits for somebody to want it.
    Available,
    /// It is wanted, and waits for the last session to end.
    Waiting,
    /// It is being brought down.
    Fetching,
    /// It is being installed, which stops the service and the window and
    /// starts them again.
    Installing,
    /// Something went wrong, on the way or while looking.
    Failed,
}

impl Stage {
    const ALL: [(Stage, &str); 8] = [
        (Stage::ByHand, "by-hand"),
        (Stage::Looking, "looking"),
        (Stage::UpToDate, "up-to-date"),
        (Stage::Available, "available"),
        (Stage::Waiting, "waiting"),
        (Stage::Fetching, "fetching"),
        (Stage::Installing, "installing"),
        (Stage::Failed, "failed"),
    ];

    fn spelled(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(stage, _)| *stage == self)
            .map_or("", |(_, spelled)| spelled)
    }

    fn read(said: &str) -> Self {
        Self::ALL
            .iter()
            .find(|(_, spelled)| *spelled == said)
            .map_or_else(Self::default, |(stage, _)| *stage)
    }
}

/// This computer's version, and the way to the next.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Updating {
    pub stage: Stage,
    /// The version this computer runs.
    pub ours: String,
    /// The newer one, once found, and what changed since ours, the latest
    /// first.
    pub version: String,
    pub changes: Vec<String>,
    /// What its installer weighs, and how much of it is here.
    pub bytes: u64,
    pub here: u64,
    /// When GitHub last answered, in seconds since 1970; nought for never.
    pub looked: u64,
    /// Whether this service was started by the installer that brought this
    /// very version.
    pub just_done: bool,
    /// What went wrong, for `Failed`.
    pub trouble: Option<Fact>,
}

/// A computer connected to this one right now, as the service holds it.
///
/// The reverse of [`Session`]: that one is a way this computer opened
/// towards somewhere else, this one is a way somewhere else opened
/// towards this computer. Described the same way, and for the same
/// reason: an interface has to put a name to it, and to close it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watching {
    /// Fingerprint it was recognised by. What matches it to a computer
    /// on screen, and what closing this one connection is asked by.
    pub peer: Fingerprint,
    /// The address this connection really comes from.
    pub address: String,
    /// How long it has been connected.
    pub since: Duration,
}

/// A session that took place, as the service keeps it.
///
/// Written the same way to the window and to the file the service keeps
/// them in: fields alone, the verb of a message going in front of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    /// Whether this computer controlled the other, rather than the other
    /// this one.
    pub outgoing: bool,
    /// Fingerprint it was recognised by: what puts today's name on it.
    pub peer: Fingerprint,
    /// Where it was reached, or where it came from, for one no name is
    /// known for any more.
    pub address: String,
    /// When it began, in seconds since 1970, in universal time.
    pub began: u64,
    pub lasted: Duration,
}

impl fmt::Display for Past {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "direction={} peer={} address={} began={} lasted={}",
            if self.outgoing { "out" } else { "in" },
            self.peer,
            packed(&self.address),
            self.began,
            self.lasted.as_secs()
        )
    }
}

impl FromStr for Past {
    type Err = Malformed;

    fn from_str(said: &str) -> Result<Self, Malformed> {
        let fields = Fields(said);
        Ok(Past {
            outgoing: fields.text("direction")? == "out",
            peer: fields.parsed("peer")?,
            address: fields.said("address"),
            began: fields.parsed("began")?,
            lasted: Duration::from_secs(fields.parsed("lasted")?),
        })
    }
}

/// What the service answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Standing(Standing),
    Reached(Reached),
    /// One computer of a list. The list ends on `Done`.
    Peer(Peer),
    /// One session of a list. The list ends on `Done`.
    Session(Session),
    /// One computer connected to this one of a list. The list ends on
    /// `Done`.
    Watching(Watching),
    /// One session that took place. The list ends on `Done`.
    Past(Past),
    /// The thumbnail of a computer's wallpaper, a bitmap file, or nothing
    /// when none came from it.
    Wallpaper(Option<Vec<u8>>),
    /// What a session opened from this computer is set to.
    Settings(Preferred),
    /// The size the far computer is going to be showing.
    ///
    /// Answered to the one ask that has to come back with a number: a
    /// session told to leave that computer's screen as it is cannot know
    /// what that is until it asks. Empty when that computer could not
    /// measure itself, which leaves the session on what it guessed.
    Showing {
        size: Option<(u32, u32)>,
    },
    /// The shape the far computer's pointer has right now.
    Pointer(zyr_proto::session::Pointer),
    /// How far the files being pasted on this computer have got, or
    /// nothing when none are on their way.
    Coming(Option<HowFar>),
    /// The screens the far computer is showing on, one to a line.
    ///
    /// Folded onto one line to travel, like the journal below and for the
    /// same reason: a newline here would be read as the start of another
    /// message. Empty is « it has not said ».
    Screens(String),
    /// One computer's journal, whole.
    ///
    /// The only answer that carries a page rather than a handful of
    /// fields, and it travels folded onto one line: a newline would be
    /// read as the start of another message.
    Journal(String),
    /// Done, with nothing to report.
    Done,
    /// Not done, and why: a fact, which the program showing it puts
    /// into words.
    Refused(Fact),
    /// The link of this computer to an account, or none.
    Account(Option<Account>),
    /// The server presented a key nobody vouches for, and nothing was
    /// pinned: here it is, for the person to compare and confirm.
    ///
    /// Neither done nor refused. The attaching is asked again with that
    /// key pinned once the person has said it is the right one.
    Unpinned {
        presented: Fingerprint,
    },
    /// One device of the account. The list ends on `Done`.
    Device(Device),
    /// One contact or request. The list ends on `Done`.
    Contact(Contact),
    /// One computer lent to one contact. The list ends on `Done`.
    Lent(Lent),
    /// One contact waiting at the door. The list ends on `Done`.
    Knock(Knock),
    /// This computer's version and the way to the next.
    Update(Updating),
}

impl Answer {
    /// The service answering something else entirely: the two halves of
    /// the product were not installed at the same time.
    pub fn unexpected(&self) -> Fact {
        Fact::new("service.unexpected_answer").with("answer", self)
    }

    pub fn parse(line: &str) -> Result<Self, Malformed> {
        let (verb, rest) = split_verb(line);
        let fields = Fields(rest);
        match verb {
            "standing" => Ok(Answer::Standing(Standing {
                protocol: fields.parsed("protocol")?,
                build: unpacked(fields.text("build").unwrap_or_default()),
                fingerprint: fields.parsed("fingerprint")?,
                hosting: fields.text("hosting")? == "yes",
                holdup: Holdup::read(fields.text("holdup").unwrap_or_default()),
                wanted: fields.text("wanted")? == "yes",
                trusting: fields.flag("trusting", false),
                ecn: fields.flag("ecn", true),
                fixed_port: fields.flag("fixed-port", true),
                at_boot: fields.flag("at-boot", true),
                ways: fields.parsed("ways")?,
            })),
            "reached" => Ok(Answer::Reached(Reached {
                way: WayId(fields.parsed("way")?),
                link: unpacked(fields.text("link")?),
            })),
            "peer" => Ok(Answer::Peer(Peer {
                name: unpacked(fields.text("name")?),
                fingerprint: fields.parsed("fingerprint")?,
                host: unpacked(fields.text("address")?),
                port: fields.parsed("port")?,
                seen: fields.flag("seen", true),
                written: fields.flag("written", false),
                account: fields.text("device").ok().map(|device| OfAccount {
                    device: device.to_string(),
                    online: fields.flag("online", false),
                    access: access_read(fields.text("access").unwrap_or_default()),
                    shared_by: fields.text("shared").ok().map(unpacked),
                }),
                round_trip_ms: fields.parsed("rtt").ok(),
                wallpaper: fields.parsed("wallpaper").ok(),
                wakeable: fields.flag("wake", false),
            })),
            "session" => Ok(Answer::Session(Session {
                way: WayId(fields.parsed("way")?),
                towards: unpacked(fields.text("towards")?),
                peer: fields.parsed("peer")?,
                process: fields.parsed("process")?,
                at: unpacked(fields.text("at")?),
                since: Duration::from_secs(fields.parsed("since")?),
                via: unpacked(fields.text("via").unwrap_or_default()),
                relayed: fields.flag("relayed", false),
                round_trip_ms: fields.parsed("rtt").unwrap_or(0),
            })),
            "watching" => Ok(Answer::Watching(Watching {
                peer: fields.parsed("peer")?,
                address: fields.text("address")?.to_string(),
                since: Duration::from_secs(fields.parsed("since")?),
            })),
            "past" => rest.parse().map(Answer::Past),
            "wallpaper" => match rest.trim() {
                "none" => Ok(Answer::Wallpaper(None)),
                said => bytes_unpacked(said)
                    .map(|bytes| Answer::Wallpaper(Some(bytes)))
                    .ok_or_else(|| Malformed("a wallpaper that is not a picture".to_string())),
            },
            "settings" => Ok(Answer::Settings(fields.preferred())),
            "showing" => Ok(Answer::Showing {
                size: match fields.text("size")? {
                    "none" => None,
                    said => Some(
                        zyr_proto::session::parse_resolution(said)
                            .map_err(|e| Malformed(e.to_string()))?,
                    ),
                },
            }),
            // A shape this build does not know is the ordinary
            // arrow: reading cannot fail.
            "pointer" => Ok(Answer::Pointer(rest.trim().parse().unwrap_or_default())),
            "coming" => Ok(Answer::Coming(match rest.trim() {
                "none" => None,
                _ => Some(HowFar {
                    done: fields.parsed("done")?,
                    whole: fields.parsed("whole")?,
                    files: fields.parsed("files")?,
                }),
            })),
            "screens" => Ok(Answer::Screens(unfolded(rest.trim()))),
            "journal" => Ok(Answer::Journal(unfolded(rest.trim()))),
            "done" => Ok(Answer::Done),
            "no" => rest
                .trim()
                .parse()
                .map(Answer::Refused)
                .map_err(|e| Malformed(e.to_string())),
            "account" => Ok(Answer::Account(
                fields
                    .flag("linked", false)
                    .then(|| {
                        Ok::<Account, Malformed>(Account {
                            server: unpacked(fields.text("server")?),
                            name: fields.text("name").ok().map(unpacked).unwrap_or_default(),
                            username: unpacked(fields.text("username")?),
                            device: fields.text("device")?.to_string(),
                            connected: fields.flag("connected", false),
                            trouble: fields
                                .text("trouble")
                                .ok()
                                .and_then(|trouble| unpacked(trouble).parse().ok()),
                        })
                    })
                    .transpose()?,
            )),
            "unpinned" => Ok(Answer::Unpinned {
                presented: fields.parsed("presented")?,
            }),
            "device" => Ok(Answer::Device(Device {
                id: fields.text("id")?.to_string(),
                name: unpacked(fields.text("name")?),
                fingerprint: fields.parsed("fingerprint")?,
                online: fields.flag("online", false),
                access: access_read(fields.text("access").unwrap_or_default()),
                this: fields.flag("this", false),
                last_seen: fields.parsed("last-seen").ok(),
            })),
            "contact" => Ok(Answer::Contact(Contact {
                id: fields.text("id")?.to_string(),
                username: unpacked(fields.text("username")?),
                accepted: fields.flag("accepted", false),
                asked_by_me: fields.flag("asked-by-me", false),
                online: fields.flag("online", false),
            })),
            "knock" => Ok(Answer::Knock(Knock {
                id: fields.parsed("id")?,
                who: unpacked(fields.text("who")?),
                rights: fields.rights(),
                left: Duration::from_secs(fields.parsed("left")?),
            })),
            "update" => Ok(Answer::Update(Updating {
                stage: Stage::read(fields.text("stage").unwrap_or_default()),
                ours: fields.said("ours"),
                version: fields.said("version"),
                changes: fields.said("changes").lines().map(str::to_string).collect(),
                bytes: fields.parsed("bytes").unwrap_or(0),
                here: fields.parsed("here").unwrap_or(0),
                looked: fields.parsed("looked").unwrap_or(0),
                just_done: fields.flag("just-done", false),
                trouble: fields
                    .text("trouble")
                    .ok()
                    .and_then(|trouble| unpacked(trouble).parse().ok()),
            })),
            "lent" => Ok(Answer::Lent(Lent {
                share: fields.text("share")?.to_string(),
                device: fields.text("device")?.to_string(),
                with: unpacked(fields.text("with")?),
                rights: fields.rights(),
            })),
            other => Err(Malformed(format!("unknown answer {other:?}"))),
        }
    }
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Standing(standing) => write!(
                f,
                "standing protocol={} build={} fingerprint={} hosting={} holdup={} wanted={} trusting={} ecn={} fixed-port={} at-boot={} ways={}",
                standing.protocol,
                packed(&standing.build),
                standing.fingerprint,
                said(standing.hosting),
                standing.holdup.spelled(),
                said(standing.wanted),
                said(standing.trusting),
                said(standing.ecn),
                said(standing.fixed_port),
                said(standing.at_boot),
                standing.ways
            ),
            Answer::Reached(reached) => write!(
                f,
                "reached way={} link={}",
                reached.way,
                packed(&reached.link)
            ),
            Answer::Peer(peer) => {
                write!(
                    f,
                    "peer name={} fingerprint={} address={} port={} seen={} written={}",
                    packed(&peer.name),
                    peer.fingerprint,
                    packed(&peer.host),
                    peer.port,
                    said(peer.seen),
                    said(peer.written)
                )?;
                if let Some(of_account) = &peer.account {
                    write!(
                        f,
                        " device={} online={} access={}",
                        of_account.device,
                        said(of_account.online),
                        access_spelled(of_account.access)
                    )?;
                    if let Some(owner) = &of_account.shared_by {
                        write!(f, " shared={}", packed(owner))?;
                    }
                }
                if let Some(round_trip) = peer.round_trip_ms {
                    write!(f, " rtt={round_trip}")?;
                }
                if let Some(stamp) = peer.wallpaper {
                    write!(f, " wallpaper={stamp}")?;
                }
                if peer.wakeable {
                    f.write_str(" wake=yes")?;
                }
                Ok(())
            }
            Answer::Session(session) => write!(
                f,
                "session way={} towards={} peer={} process={} at={} since={} via={} relayed={} rtt={}",
                session.way,
                packed(&session.towards),
                session.peer,
                session.process,
                packed(&session.at),
                session.since.as_secs(),
                packed(&session.via),
                said(session.relayed),
                session.round_trip_ms
            ),
            Answer::Watching(watching) => write!(
                f,
                "watching peer={} address={} since={}",
                watching.peer,
                watching.address,
                watching.since.as_secs()
            ),
            Answer::Past(past) => write!(f, "past {past}"),
            Answer::Wallpaper(Some(bytes)) => write!(f, "wallpaper {}", bytes_packed(bytes)),
            Answer::Wallpaper(None) => f.write_str("wallpaper none"),
            Answer::Settings(preferred) => write!(f, "settings {}", spelled(preferred)),
            Answer::Showing { size } => match size {
                Some((wide, high)) => write!(f, "showing size={wide}x{high}"),
                None => f.write_str("showing size=none"),
            },
            Answer::Pointer(shape) => write!(f, "pointer {shape}"),
            Answer::Coming(None) => f.write_str("coming none"),
            Answer::Coming(Some(far)) => write!(
                f,
                "coming done={} whole={} files={}",
                far.done, far.whole, far.files
            ),
            Answer::Screens(listed) => write!(f, "screens {}", folded(listed)),
            Answer::Journal(text) => write!(f, "journal {}", folded(text)),
            Answer::Done => f.write_str("done"),
            // A fact travels on one line of its own.
            Answer::Refused(fact) => write!(f, "no {fact}"),
            Answer::Account(None) => f.write_str("account linked=no"),
            Answer::Account(Some(account)) => {
                write!(
                    f,
                    "account linked=yes server={} name={} username={} device={} connected={}",
                    packed(&account.server),
                    packed(&account.name),
                    packed(&account.username),
                    account.device,
                    said(account.connected)
                )?;
                if let Some(trouble) = &account.trouble {
                    write!(f, " trouble={}", packed(&trouble.to_string()))?;
                }
                Ok(())
            }
            Answer::Unpinned { presented } => write!(f, "unpinned presented={presented}"),
            Answer::Device(device) => {
                write!(
                    f,
                    "device id={} name={} fingerprint={} online={} access={} this={}",
                    device.id,
                    packed(&device.name),
                    device.fingerprint,
                    said(device.online),
                    access_spelled(device.access),
                    said(device.this)
                )?;
                if let Some(seen) = device.last_seen {
                    write!(f, " last-seen={seen}")?;
                }
                Ok(())
            }
            Answer::Contact(contact) => write!(
                f,
                "contact id={} username={} accepted={} asked-by-me={} online={}",
                contact.id,
                packed(&contact.username),
                said(contact.accepted),
                said(contact.asked_by_me),
                said(contact.online)
            ),
            Answer::Lent(lent) => write!(
                f,
                "lent share={} device={} with={} {}",
                lent.share,
                lent.device,
                packed(&lent.with),
                Spelled(&lent.rights)
            ),
            Answer::Update(update) => {
                write!(
                    f,
                    "update stage={} ours={} version={} changes={} bytes={} here={} looked={} \
                     just-done={}",
                    update.stage.spelled(),
                    packed(&update.ours),
                    packed(&update.version),
                    packed(&update.changes.join("\n")),
                    update.bytes,
                    update.here,
                    update.looked,
                    said(update.just_done),
                )?;
                match &update.trouble {
                    Some(trouble) => write!(f, " trouble={}", packed(&trouble.to_string())),
                    None => Ok(()),
                }
            }
            Answer::Knock(knock) => write!(
                f,
                "knock id={} who={} {} left={}",
                knock.id,
                packed(&knock.who),
                Spelled(&knock.rights),
                knock.left.as_secs()
            ),
        }
    }
}

/// Verb of a line, and everything after it.
fn split_verb(line: &str) -> (&str, &str) {
    let line = line.trim();
    match line.split_once(char::is_whitespace) {
        Some((verb, rest)) => (verb, rest),
        None => (line, ""),
    }
}

/// Folds a page onto a single line.
///
/// A journal and a list of screens are written over several lines. They
/// still have to travel as one message, and come out with their shape
/// intact.
fn folded(text: &str) -> String {
    text.replace('\\', r"\\").replace('\n', r"\n")
}

/// Gives a folded page its shape back.
fn unfolded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pieces = text.chars();
    while let Some(c) = pieces.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match pieces.next() {
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            // Anything else was never folded by us: kept as it came,
            // since a page is worth more slightly wrong than lost.
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Reads the `key=value` fields of a line.
struct Fields<'a>(&'a str);

impl<'a> Fields<'a> {
    fn text(&self, key: &str) -> Result<&'a str, Malformed> {
        self.0
            .split_whitespace()
            .filter_map(|piece| piece.split_once('='))
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
            .ok_or_else(|| Malformed(format!("field {key:?} missing")))
    }

    fn parsed<T: FromStr>(&self, key: &str) -> Result<T, Malformed> {
        self.text(key)?
            .parse()
            .map_err(|_| Malformed(format!("field {key:?} unreadable")))
    }

    /// Reads a yes-or-no, falling back when it is absent.
    ///
    /// How every field added after the fact is read: an older half of
    /// the product then costs the newer one that one thing instead of
    /// the whole exchange. Only a plain « yes » says yes, so a value
    /// nobody understands decides nothing either.
    fn flag(&self, key: &str, fallback: bool) -> bool {
        match self.text(key) {
            Ok(value) => value == "yes",
            Err(_) => fallback,
        }
    }

    /// Reads a text that may hold spaces, empty when it is absent.
    ///
    /// The same rule as the yes-or-no above and for the same reason: a
    /// field added after the fact costs an older half of the product
    /// that one thing instead of the whole exchange. Empty here is the
    /// useful fallback, since an empty filter is no filter at all.
    fn said(&self, key: &str) -> String {
        self.text(key).map(unpacked).unwrap_or_default()
    }

    /// Reads what a visitor may do. What is not said is not allowed.
    fn rights(&self) -> Rights {
        Rights {
            keyboard: self.flag("keyboard", false),
            mouse: self.flag("mouse", false),
            unattended: self.flag("unattended", false),
        }
    }

    /// Reads a whole set of preferences.
    ///
    /// A missing field falls back to what the product does by default
    /// rather than refusing the message: an older half of the product
    /// then loses one setting instead of the whole exchange.
    fn preferred(&self) -> Preferred {
        let fallback = Preferred::default();
        Preferred {
            asked: self.parsed("asked").unwrap_or(fallback.asked),
            bitrate_kbps: self.parsed("bitrate").unwrap_or(fallback.bitrate_kbps),
            codec: self.parsed("codec").unwrap_or(fallback.codec),
            display_mode: self.parsed("display").unwrap_or(fallback.display_mode),
            // Only a plain word turns a setting away from what the
            // product does by default, here as in the settings file: a
            // value nobody understands must not decide anything.
            absolute_mouse: match self.text("mouse") {
                Ok(mouse) => mouse != "game",
                Err(_) => fallback.absolute_mouse,
            },
            stats_overlay: self.flag("stats", fallback.stats_overlay),
            mute_far_speakers: self.flag("hush", fallback.mute_far_speakers),
            system_keys: self.flag("keys", fallback.system_keys),
            steady_far_rate: self.flag("steady", fallback.steady_far_rate),
            shared_clipboard: self.flag("clipboard", fallback.shared_clipboard),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fingerprint() -> Fingerprint {
        "0829cc7ecb9e9ba53cd36e6f342268ddf3c8ef05a49d1d7944ac6332c89cf237"
            .parse()
            .unwrap()
    }

    fn every_request() -> Vec<Request> {
        vec![
            Request::Standing,
            Request::Reach {
                host: "192.168.1.20".to_string(),
                peer: fingerprint(),
                bitrate_kbps: 20_000,
                fps: 60,
                only_here: false,
            },
            Request::Reach {
                // The same, but wanting nothing to do with anywhere
                // other than this network.
                host: "192.168.1.20".to_string(),
                peer: fingerprint(),
                bitrate_kbps: 20_000,
                fps: 60,
                only_here: true,
            },
            Request::Reach {
                // An address written by hand can carry a space: it
                // crosses the same field as the other texts.
                host: "pc de victor.local".to_string(),
                peer: fingerprint(),
                bitrate_kbps: 20_000,
                fps: 60,
                only_here: false,
            },
            Request::Hold {
                way: WayId(3),
                process: 11248,
            },
            Request::Release { way: WayId(3) },
            Request::SecureAttention { way: WayId(3) },
            Request::LockScreen { way: WayId(3) },
            Request::Hush {
                way: WayId(3),
                quiet: true,
            },
            Request::Hush {
                way: WayId(3),
                quiet: false,
            },
            // The magnification travels with the size: a screen at the
            // right size without it is somebody else's desktop at the
            // right resolution.
            Request::FarScreen {
                way: WayId(3),
                wanted: Some(WantedScreen {
                    wide: 1920,
                    high: 1200,
                    scale: 125,
                }),
            },
            // Nought means "none asked for", and it is what a session
            // that could not measure its own screen says.
            Request::FarScreen {
                way: WayId(3),
                wanted: Some(WantedScreen {
                    wide: 2560,
                    high: 1440,
                    scale: 0,
                }),
            },
            Request::FarScreen {
                way: WayId(3),
                wanted: None,
            },
            Request::Peers,
            Request::Sessions,
            Request::Watching,
            Request::History,
            Request::Wallpaper {
                peer: fingerprint(),
            },
            Request::Wake {
                peer: fingerprint(),
            },
            Request::SetHosting { on: true },
            Request::SetHosting { on: false },
            Request::SetTrust { on: true },
            Request::SetTrust { on: false },
            Request::SetEcn { on: false },
            Request::SetFixedPort { on: false },
            Request::Authorize {
                peer: fingerprint(),
                host: None,
                name: None,
            },
            Request::Authorize {
                peer: fingerprint(),
                host: Some("192.168.1.20".to_string()),
                name: Some("PC de Victor".to_string()),
            },
            Request::Forget {
                peer: fingerprint(),
            },
            Request::Kick {
                peer: fingerprint(),
            },
            Request::SetAtBoot { on: true },
            Request::SetAtBoot { on: false },
            Request::Stop,
            Request::Journal {
                sift: String::new(),
            },
            // A sift carries spaces and quotation marks, like anything
            // typed by hand.
            Request::Journal {
                sift: "tag:clipboard -\"two words\"".to_string(),
            },
            Request::FarPointer { way: WayId(7) },
            Request::FarScreens { way: WayId(7) },
            Request::FilesComing,
            // Nothing named means the main screen, and it is what every
            // session asks for as long as nobody has said otherwise.
            Request::FilmFarScreen {
                way: WayId(7),
                id: None,
            },
            Request::FilmFarScreen {
                way: WayId(7),
                id: Some(
                    r"MONITOR\GSM5B7F\{4d36e96e-e325-11ce-bfc1-08002be10318}\0003".to_string(),
                ),
            },
            Request::FilmFarScreen {
                way: WayId(7),
                id: Some(r"\\.\DISPLAY3".to_string()),
            },
            Request::FarJournal {
                host: "pc de victor.local".to_string(),
                peer: fingerprint(),
                sift: String::new(),
            },
            Request::FarJournal {
                host: "pc de victor.local".to_string(),
                peer: fingerprint(),
                sift: "tag:clipboard".to_string(),
            },
            Request::ClearFarJournal {
                host: "pc de victor.local".to_string(),
                peer: fingerprint(),
            },
            Request::Settings,
            Request::Choose {
                preferred: preferred(),
            },
            Request::Choose {
                preferred: Preferred::default(),
            },
            Request::Account,
            // A password carries spaces, and the name of the server is
            // what the person typed: both cross the same field as the
            // other texts.
            Request::Attach(Attach {
                server: "zyr.exemple.fr:8443".to_string(),
                username: "victor".to_string(),
                password: "at least twelve characters".to_string(),
                register: None,
                name: String::new(),
                pin: None,
            }),
            Request::Attach(Attach {
                server: "https://192.168.1.40".to_string(),
                username: "victor".to_string(),
                password: "another one".to_string(),
                register: Some(Registering {
                    email: Some("victor@exemple.fr".to_string()),
                    invitation: Some("AB12-CD34".to_string()),
                }),
                name: "PC de Victor".to_string(),
                pin: Some(fingerprint()),
            }),
            Request::Attach(Attach {
                server: "zyr.exemple.fr".to_string(),
                username: "victor".to_string(),
                password: "another one".to_string(),
                register: Some(Registering::default()),
                name: "PC".to_string(),
                pin: None,
            }),
            Request::Detach,
            Request::Devices,
            Request::RenameDevice {
                device: "d1".to_string(),
                name: "Living room PC".to_string(),
            },
            Request::RevokeDevice {
                device: "d1".to_string(),
            },
            Request::Contacts,
            Request::Invite {
                username: "Ami de Victor".to_string(),
            },
            Request::AnswerContact {
                contact: "c1".to_string(),
                accept: true,
            },
            Request::AnswerContact {
                contact: "c2".to_string(),
                accept: false,
            },
            Request::RemoveContact {
                contact: "c1".to_string(),
            },
            Request::Lent,
            Request::Lend {
                device: "d1".to_string(),
                with: "ami".to_string(),
                rights: Rights {
                    keyboard: true,
                    mouse: false,
                    unattended: true,
                },
            },
            Request::TakeBack {
                share: "p1".to_string(),
            },
            Request::Knocks,
            Request::Update,
            Request::LookForUpdate,
            Request::InstallUpdate,
            Request::Accord {
                knock: 3,
                yes: true,
            },
            Request::Accord {
                knock: 4,
                yes: false,
            },
        ]
    }

    fn preferred() -> Preferred {
        use zyr_proto::session::{Asked, Codec, DisplayMode};
        Preferred {
            asked: Asked::Fixed(2560, 1440),
            bitrate_kbps: 15_000,
            codec: Codec::Hevc,
            display_mode: DisplayMode::Windowed,
            absolute_mouse: false,
            stats_overlay: true,
            mute_far_speakers: true,
            system_keys: false,
            steady_far_rate: false,
            shared_clipboard: false,
        }
    }

    fn every_answer() -> Vec<Answer> {
        vec![
            Answer::Standing(Standing {
                protocol: PROTOCOL,
                // A build stamp carries a space: it crosses the same
                // `key=value` field as the rest.
                build: "599c1c4 2026-08-18".to_string(),
                fingerprint: fingerprint(),
                hosting: true,
                holdup: Holdup::Starting,
                wanted: true,
                trusting: true,
                ecn: true,
                fixed_port: true,
                at_boot: true,
                ways: 2,
            }),
            Answer::Standing(Standing {
                protocol: PROTOCOL,
                build: String::new(),
                fingerprint: fingerprint(),
                hosting: false,
                holdup: Holdup::EngineMissing,
                wanted: true,
                trusting: false,
                ecn: false,
                fixed_port: false,
                at_boot: false,
                ways: 0,
            }),
            // A pipe's name is full of backslashes, and a temporary folder
            // may hold a space: both cross the field whole.
            Answer::Reached(Reached {
                way: WayId(3),
                link: r"\\.\pipe\ZyrDesk-link-8fKq2Lr0aZ3x9Wm1".to_string(),
            }),
            Answer::Reached(Reached {
                way: WayId(4),
                link: "/tmp/my folder/zyrdesk-link-8fKq2Lr0/link".to_string(),
            }),
            Answer::Peer(Peer {
                // A computer name contains spaces far more often
                // than one would think.
                name: "PC de Victor".to_string(),
                fingerprint: fingerprint(),
                host: "192.168.1.20".to_string(),
                port: 47000,
                seen: true,
                written: false,
                account: None,
                round_trip_ms: Some(2),
                wallpaper: Some(1_791_000_000),
                wakeable: true,
            }),
            Answer::Peer(Peer {
                name: "Desktop PC".to_string(),
                fingerprint: fingerprint(),
                host: "192.168.1.20".to_string(),
                port: 47000,
                seen: false,
                written: true,
                account: None,
                round_trip_ms: None,
                wallpaper: None,
                wakeable: false,
            }),
            // A computer of the account that the network does not
            // carry: its road is its identifier at the server.
            Answer::Peer(Peer {
                name: "Portable".to_string(),
                fingerprint: fingerprint(),
                host: "account:d2".to_string(),
                port: 47000,
                seen: false,
                written: false,
                account: Some(OfAccount {
                    device: "d2".to_string(),
                    online: true,
                    access: Access::Ready,
                    shared_by: None,
                }),
                round_trip_ms: None,
                wallpaper: None,
                wakeable: false,
            }),
            // And a computer a contact has shared, also seen on the local
            // network: a single card, with the address from the network
            // and the word of the account.
            Answer::Peer(Peer {
                name: "Workshop PC".to_string(),
                fingerprint: fingerprint(),
                host: "192.168.1.30".to_string(),
                port: 47000,
                seen: true,
                written: false,
                account: Some(OfAccount {
                    device: "d9".to_string(),
                    online: false,
                    access: Access::EngineMissing,
                    shared_by: Some("a friend".to_string()),
                }),
                round_trip_ms: Some(1),
                wallpaper: None,
                wakeable: false,
            }),
            Answer::Session(Session {
                way: WayId(3),
                towards: "192.168.1.20".to_string(),
                peer: fingerprint(),
                process: 11248,
                at: r"\\.\pipe\ZyrDesk-link-8fKq2Lr0aZ3x9Wm1".to_string(),
                since: Duration::from_secs(742),
                via: "192.168.1.20:47000".to_string(),
                relayed: false,
                round_trip_ms: 12,
            }),
            Answer::Session(Session {
                way: WayId(4),
                towards: "Portable".to_string(),
                peer: fingerprint(),
                process: 11249,
                at: r"\\.\pipe\ZyrDesk-link-Qe0Lm4Tz9wX2c7Vb".to_string(),
                since: Duration::from_secs(12),
                via: "82.64.12.7:443".to_string(),
                relayed: true,
                round_trip_ms: 38,
            }),
            Answer::Watching(Watching {
                peer: fingerprint(),
                address: "192.168.1.20:58620".to_string(),
                since: Duration::from_secs(742),
            }),
            Answer::Past(Past {
                outgoing: true,
                peer: fingerprint(),
                address: "192.168.1.20".to_string(),
                began: 1_791_000_000,
                lasted: Duration::from_secs(2_520),
            }),
            // An address written by hand may hold a space.
            Answer::Past(Past {
                outgoing: false,
                peer: fingerprint(),
                address: "office computer".to_string(),
                began: 1_791_000_000,
                lasted: Duration::from_secs(3),
            }),
            Answer::Wallpaper(Some(vec![b'B', b'M', 0, 255, b' ', b'\n'])),
            Answer::Wallpaper(None),
            Answer::Settings(preferred()),
            Answer::Settings(Preferred::default()),
            // A whole page on one line, with what a journal really
            // carries: line breaks and Windows paths, whose backslashes
            // must not read back as line breaks.
            Answer::Journal(
                "ZyrDesk 0.1.0\nLogs             : C:\\ProgramData\\ZyrDesk\\logs\n\n\
                 --- The service (service.log) ---\na line\nanother one"
                    .to_string(),
            ),
            // One line per screen, folded to travel the way the
            // journal just above does.
            Answer::Screens(
                "MONITOR\\GSM5B7F\\0003 main 2560x1440 ROG PG279Q\n\\\\.\\DISPLAY2 other \
                 1920x1080 Dell U2412M"
                    .to_string(),
            ),
            Answer::Screens(String::new()),
            Answer::Coming(None),
            Answer::Coming(Some(HowFar {
                done: 1_250_000,
                whole: 4_000_000_000,
                files: 3,
            })),
            Answer::Done,
            Answer::Refused(
                Fact::new("reach.not_opened")
                    .with("host", "192.168.1.20")
                    .with("detail", "the far computer refused this one"),
            ),
            Answer::Account(None),
            Answer::Account(Some(Account {
                server: "https://zyr.exemple.fr:443".to_string(),
                name: "Home".to_string(),
                username: "victor".to_string(),
                device: "d1".to_string(),
                connected: true,
                trouble: None,
            })),
            // A trouble is a fact, and it travels inside a field.
            Answer::Account(Some(Account {
                server: "https://192.168.1.40:8443".to_string(),
                name: String::new(),
                username: "victor".to_string(),
                device: "d1".to_string(),
                connected: false,
                trouble: Some(
                    Fact::new("account.server_silent").with("address", "192.168.1.40:8443"),
                ),
            })),
            Answer::Unpinned {
                presented: fingerprint(),
            },
            Answer::Device(Device {
                id: "d1".to_string(),
                name: "PC de Victor".to_string(),
                fingerprint: fingerprint(),
                online: true,
                access: Access::Ready,
                this: true,
                last_seen: None,
            }),
            Answer::Device(Device {
                id: "d2".to_string(),
                name: "Portable".to_string(),
                fingerprint: fingerprint(),
                online: false,
                access: Access::Off,
                this: false,
                last_seen: Some(1_780_000_000),
            }),
            Answer::Contact(Contact {
                id: "c1".to_string(),
                username: "Ami de Victor".to_string(),
                accepted: true,
                asked_by_me: false,
                online: true,
            }),
            Answer::Contact(Contact {
                id: "c2".to_string(),
                username: "autre".to_string(),
                accepted: false,
                asked_by_me: true,
                online: false,
            }),
            Answer::Lent(Lent {
                share: "p1".to_string(),
                device: "d1".to_string(),
                with: "Ami de Victor".to_string(),
                rights: Rights {
                    keyboard: false,
                    mouse: true,
                    unattended: false,
                },
            }),
            Answer::Knock(Knock {
                id: 3,
                who: "Ami de Victor".to_string(),
                rights: Rights::WATCHING,
                left: Duration::from_secs(27),
            }),
            Answer::Update(Updating::default()),
            Answer::Update(Updating {
                stage: Stage::Failed,
                ours: "0.1.7".to_string(),
                version: "0.1.9".to_string(),
                changes: vec!["The sound is in step".to_string(), "Faster".to_string()],
                bytes: 15_000_000,
                here: 7,
                looked: 1_766_000_000,
                just_done: true,
                trouble: Some(Fact::new("update.refused").with("status", 503)),
            }),
        ]
    }

    #[test]
    fn every_request_survives_the_round_trip() {
        for request in every_request() {
            let line = request.to_string();
            assert_eq!(Request::parse(&line), Ok(request), "on « {line} »");
        }
    }

    #[test]
    fn every_answer_survives_the_round_trip() {
        for answer in every_answer() {
            let line = answer.to_string();
            assert_eq!(Answer::parse(&line), Ok(answer), "on « {line} »");
        }
    }

    #[test]
    fn no_message_ever_carries_a_newline() {
        // Two messages on what should be one line is the one mistake
        // this format cannot recover from.
        for line in every_request()
            .iter()
            .map(ToString::to_string)
            .chain(every_answer().iter().map(ToString::to_string))
        {
            assert!(!line.contains('\n'), "« {line} »");
        }
        let onto_one_line = Answer::Refused(
            Fact::new("reach.silent")
                .with("host", "PC")
                .with("detail", "two\nlines"),
        )
        .to_string();
        assert_eq!(onto_one_line, r"no reach.silent host=PC detail=two\nlines");
    }

    #[test]
    fn a_refusal_keeps_its_values_across_the_channel() {
        // What a refusal carries is shown to the person: a detail over
        // two lines, a Windows path, a backslash at the very end.
        for detail in [
            "refused.\n  On 192.168.1.20: zyr-cli host authorize 0829cc",
            r"no path C:\ZyrDesk\data",
            "a backslash at the end \\",
            "",
        ] {
            let refused = Fact::new("reach.silent")
                .with("host", "PC de Victor")
                .with("detail", detail);
            let sent = Answer::Refused(refused.clone()).to_string();
            assert!(!sent.contains('\n'), "« {sent} »");
            assert_eq!(
                Answer::parse(&sent),
                Ok(Answer::Refused(refused)),
                "« {sent} »"
            );
        }
        // A service from before, which wrote its refusals out in French,
        // is read as one that answers something else entirely.
        assert!(Answer::parse("no cet ordinateur a refusé l'accès").is_err());
    }

    #[test]
    fn a_field_added_later_does_not_upset_an_older_reader() {
        let line = "reach host=192.168.1.20 peer=0829cc7ecb9e9ba53cd36e6f342268ddf3c8ef05a49d1d7944ac6332c89cf237 bitrate=20000 fps=60 codec=av1";
        // And a window from before, which knew only one way to reach a
        // computer, does ask for that one: the way that wants nothing to
        // do with anywhere else is asked for, it is not assumed.
        assert!(matches!(
            Request::parse(line),
            Ok(Request::Reach {
                only_here: false,
                ..
            })
        ));
    }

    #[test]
    fn an_older_service_is_still_understood_minus_what_it_cannot_do() {
        // The service from before knows neither its own build stamp nor
        // network trust. The window must lose those two things, not the
        // conversation.
        let line = format!(
            "standing protocol=6 fingerprint={} hosting=yes wanted=yes ways=0",
            fingerprint()
        );
        let Ok(Answer::Standing(standing)) = Answer::parse(&line) else {
            panic!("« {line} » is not read back as a standing");
        };
        assert_eq!(standing.protocol, 6);
        assert!(standing.build.is_empty());
        assert!(!standing.trusting);
        // The two trial switches are missing from an older service:
        // they are then in their ordinary position.
        assert!(standing.ecn);
        assert!(standing.fixed_port);
        assert_eq!(standing.holdup, Holdup::Starting);
        assert!(standing.hosting);
    }

    #[test]
    fn a_computer_of_the_account_reads_back_with_the_account_s_word_on_it() {
        // A window older than the service does not know the account:
        // it must read the card without it, not lose it.
        let line = format!(
            "peer name=Portable fingerprint={} address=account:d2 port=47000 seen=no written=no",
            fingerprint()
        );
        let Ok(Answer::Peer(read)) = Answer::parse(&line) else {
            panic!("« {line} » is not read back as a computer");
        };
        assert_eq!(read.account, None);
        // Nor how far it is, which an older service never measured.
        assert_eq!(read.round_trip_ms, None);

        // And an access state this half has never heard of reads as
        // starting up, which is true for as long as it takes to update
        // it.
        assert_eq!(access_read("some-unheard-of-state"), Access::Starting);
        for access in [
            Access::Off,
            Access::Ready,
            Access::Starting,
            Access::EngineMissing,
            Access::EngineWontStand,
        ] {
            assert_eq!(access_read(access_spelled(access)), access);
        }
    }

    #[test]
    fn a_holdup_nobody_understands_reads_as_the_ordinary_case() {
        // An older half of the product must not show a made-up holdup:
        // it shows "starting", which is true for as long as it takes to
        // update it.
        assert_eq!(Holdup::read("some-unheard-of-holdup"), Holdup::Starting);
        assert_eq!(Holdup::read(""), Holdup::Starting);
        for holdup in [Holdup::Starting, Holdup::EngineMissing, Holdup::Unseen] {
            assert_eq!(Holdup::read(holdup.spelled()), holdup);
        }
    }

    #[test]
    fn a_setting_the_other_half_never_heard_of_falls_back() {
        // A half of the product older than the other loses the
        // setting it does not know, not the conversation.
        let Ok(Answer::Settings(read)) = Answer::parse("settings asked=2560x1440") else {
            panic!("« settings asked=2560x1440 » is not read back as settings");
        };
        assert_eq!(read.asked, zyr_proto::session::Asked::Fixed(2560, 1440));
        assert_eq!(read.bitrate_kbps, Preferred::default().bitrate_kbps);
        assert_eq!(read.codec, Preferred::default().codec);
        assert_eq!(read.absolute_mouse, Preferred::default().absolute_mouse);

        // And a value nobody understands is worth no more than a
        // missing one: the default, and the session opens all the same.
        let Ok(Answer::Settings(read)) = Answer::parse("settings asked=ultra bitrate=plenty")
        else {
            panic!("« settings asked=ultra » is not read back as settings");
        };
        assert_eq!(read.asked, Preferred::default().asked);
        assert_eq!(read.bitrate_kbps, Preferred::default().bitrate_kbps);
    }

    #[test]
    fn a_name_with_spaces_arrives_whole() {
        // The name of a computer and the address typed to reach it both
        // carry free text: both cross the same `key=value` field and
        // must come out of it whole.
        for name in [
            "PC de Victor",
            "  PC  ",
            r"a name\with a backslash",
            "computer",
        ] {
            let sent = Answer::Peer(Peer {
                name: name.to_string(),
                fingerprint: fingerprint(),
                host: "192.168.1.20".to_string(),
                port: 47000,
                seen: true,
                written: false,
                account: None,
                round_trip_ms: None,
                wallpaper: None,
                wakeable: false,
            })
            .to_string();
            let Ok(Answer::Peer(read)) = Answer::parse(&sent) else {
                panic!("« {sent} » is not read back as a computer");
            };
            assert_eq!(read.name, name, "on « {sent} »");

            let sent = Answer::Session(Session {
                way: WayId(1),
                towards: name.to_string(),
                peer: fingerprint(),
                process: 11248,
                at: r"\\.\pipe\ZyrDesk-link-8fKq2Lr0aZ3x9Wm1".to_string(),
                since: Duration::from_secs(0),
                via: String::new(),
                relayed: false,
                round_trip_ms: 0,
            })
            .to_string();
            let Ok(Answer::Session(read)) = Answer::parse(&sent) else {
                panic!("« {sent} » is not read back as a session");
            };
            assert_eq!(read.towards, name, "on « {sent} »");
        }
    }

    #[test]
    fn an_unknown_verb_names_itself() {
        let refusal = Request::parse("teleport way=1").unwrap_err();
        assert!(refusal.to_string().contains("teleport"), "{refusal}");
    }

    #[test]
    fn a_missing_field_names_itself() {
        let refusal = Request::parse("release").unwrap_err();
        assert!(refusal.to_string().contains("way"), "{refusal}");
    }
}
