//! This computer, as everything answering for it has to see it.
//!
//! The service holds five things that outlive any one session: whether
//! this computer can be reached, the ways out it has open, what its
//! owner asked for, who it sees on the network, and the account it is
//! attached to when it is. The desk answers the interface from them, the
//! door answers other computers from them, and neither owns any of it.
//!
//! It is also where a journal is gathered. That page says two kinds of
//! thing: what any program on the machine can read for itself, which
//! `zyr_proto::journal` writes, and what only the service knows, which is
//! written here. Gathered in one place because it is asked for twice
//! over: by the person sitting at the machine, and by a computer reading
//! this one's journal from where it is rather than walking over.

use std::sync::{Arc, Mutex};

use zyr_account::Snapshot;
use zyr_broker::rest::DeviceInfo;
use zyr_control::{Holdup, OfAccount, PROTOCOL};
use zyr_lan::Found;
use zyr_proto::fingerprint::Fingerprint;
use zyr_proto::journal::Journal;
use zyr_proto::log::Log;
use zyr_proto::net::TUNNEL_PORT;
use zyr_proto::paths;
use zyr_proto::sifting::Sifting;
use zyr_transport::{Junction, Media};

use crate::account::{self, Account};
use crate::history::History;
use crate::incoming::Incoming;
use crate::known::{self, Known};
use crate::preferences::Remembered;
use crate::ways::Ways;

/// Whether this computer can be reached right now, and what is in the
/// way when it is not.
///
/// The supervisor opens it once the door is standing, and holds it back
/// whenever something stops that from happening. It is the one thing
/// nothing else can work out on its own, and the reason matters as much
/// as the fact: an engine that cannot run and a door that is opening look
/// alike from a window, and only one of the two is worth waiting for.
#[derive(Clone)]
pub struct Hosting(Arc<Mutex<Option<Holdup>>>);

impl Hosting {
    /// Not reachable yet, and nothing wrong with that.
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Some(Holdup::Starting))))
    }

    /// The tunnel stands: this computer can be reached.
    pub fn open(&self) {
        *self.0.lock().expect("remote access state") = None;
    }

    /// It cannot, for this reason.
    pub fn held_by(&self, holdup: Holdup) {
        *self.0.lock().expect("remote access state") = Some(holdup);
    }

    /// What is in the way, or nothing at all.
    pub fn standing(&self) -> Option<Holdup> {
        *self.0.lock().expect("remote access state")
    }
}

impl Default for Hosting {
    fn default() -> Self {
        Self::new()
    }
}

/// The junction the door stands on, for as long as the door is open,
/// and what the sessions coming through it ask to be served.
///
/// Held here because the door comes and goes, and the account outlives
/// it: when the server presents a computer, it is
/// the junction of the moment that has to expect it, and the branch of
/// relay opened for that computer carries the same session as the
/// tunnel, so it is sized on the same thing.
#[derive(Clone, Default)]
pub struct Door {
    junction: Arc<Mutex<Option<Junction>>>,
    media: Media,
}

impl Door {
    pub fn opened(&self, junction: Junction) {
        *self.junction.lock().expect("door") = Some(junction);
    }

    /// The door is closed, and the sessions it was expecting with it:
    /// what waits on one holds the junction's port, which the door
    /// opened again needs back.
    pub fn closed(&self) {
        if let Some(junction) = self.junction.lock().expect("door").take() {
            junction.forget_everyone();
        }
    }

    /// The junction of the open door, or nothing while it is closed.
    pub fn junction(&self) -> Option<Junction> {
        self.junction.lock().expect("door").clone()
    }

    /// What the tunnel and its branches of relay are being asked to
    /// carry. Handed out to be told, and to be read by the transport.
    pub fn media(&self) -> Media {
        self.media.clone()
    }
}

/// What this computer holds, for as long as the service runs.
///
/// None of it belongs to one session: reaching another computer, being
/// reachable, what its owner asked for, who is on the network and the
/// account it is attached to all outlive any number of sessions and of
/// doors opening and closing.
#[derive(Clone)]
pub struct Machine {
    pub hosting: Hosting,
    pub ways: Ways,
    /// Who is connected to this computer right now: the reverse of
    /// `ways`, and the same shape.
    pub incoming: Incoming,
    /// The sessions that took place, both ways.
    pub history: History,
    /// The cards of the computers of this network, to wake them.
    pub cards: crate::waking::Cards,
    pub remembered: Remembered,
    pub neighbours: Found,
    pub account: Account,
    pub door: Door,
    /// The contacts waiting at the door for someone here to say yes.
    pub accord: crate::accord::Accord,
}

impl Machine {
    /// This computer's journal, heading and files.
    ///
    /// The same page whoever asked, which is the whole point of it being
    /// written here: a journal read from another computer that differed
    /// from the one read on the spot would be worth nothing to compare.
    pub fn journal(&self, fingerprint: Fingerprint, log: &Log, sift: &Sifting) -> String {
        let mut journal = Journal::of_this_computer();
        journal.says(
            "Service",
            &format!("{}, dialect {PROTOCOL}", zyr_proto::BUILD),
        );
        journal.says("Fingerprint", &fingerprint.to_string());
        journal.says("Remote access", &self.remote_access());
        journal.says("Tunnel", &self.tunnel_line());
        journal.says(
            "Local network",
            if self.remembered.trust_local_network() {
                "trusted computers"
            } else {
                "no trust granted"
            },
        );
        journal.says("Account", &self.account_line());
        journal.says("Open sessions", &self.ways.count().to_string());
        journal.says("Computers seen", &self.computers_seen(log));
        journal.sifted(sift)
    }

    /// Where this computer really listens.
    ///
    /// The one thing a journal never said, and the first thing an
    /// unreachable machine turns on. The port is not always the
    /// product's: a switch in the settings hands the choice to Windows,
    /// and a computer listening on a port Windows picked is reachable
    /// through a meeting the server arranges and by nothing else. From
    /// the other machine that looks exactly like a network dropping the
    /// packets, and the only line that ever said otherwise was written
    /// at startup, which emptying the journal before a test destroys.
    ///
    /// Read from the socket and not from what was asked for: what a
    /// session knocks on is the port that is really open, and a journal
    /// that reported the intention would be wrong exactly when it
    /// matters.
    fn tunnel_line(&self) -> String {
        let Some(junction) = self.door.junction() else {
            return "closed, this computer listens nowhere".to_string();
        };
        let Ok(at) = junction.local_address() else {
            return "open, but the system does not say on which port".to_string();
        };
        if at.port() == TUNNEL_PORT {
            return format!("port {TUNNEL_PORT}");
        }
        format!(
            "port {}, chosen by Windows: « Listen on port {TUNNEL_PORT} » is off in the \
             settings, so only a session through the account can get through here",
            at.port()
        )
    }

    /// The link to an account, as it stands, in one line.
    ///
    /// A server that cannot be reached is named with the reason: two
    /// computers of one account that never see each other is a fault
    /// whose whole explanation is on this line, on one of the two.
    fn account_line(&self) -> String {
        let Some(account) = self.account.standing() else {
            return "none".to_string();
        };
        let state = match account.trouble {
            _ if account.connected => "linked".to_string(),
            Some(why) => format!("unreachable: {why}"),
            None => "unreachable".to_string(),
        };
        format!("{} on {}, {state}", account.username, account.server)
    }

    /// What remote access amounts to right now, in the same words the
    /// home screen uses.
    fn remote_access(&self) -> String {
        if !self.remembered.remote_access() {
            return "off".to_string();
        }
        match self.hosting.standing() {
            None => "on, ready to be controlled".to_string(),
            Some(Holdup::Starting) => "on, starting".to_string(),
            Some(Holdup::EngineMissing) => {
                "on, but FFmpeg is missing from vendor/ffmpeg: no picture can be made".to_string()
            }
            Some(Holdup::Unseen) => "on, but ZyrDesk is not open on this computer's screen: \
                                     nobody here would see it being taken over"
                .to_string(),
        }
    }

    /// The computers this one shows, by name.
    ///
    /// The first thing anyone wonders when nothing appears on the home
    /// screen, and the list on screen does not say whether it is empty
    /// for want of a neighbour or for want of an answer.
    fn computers_seen(&self, log: &Log) -> String {
        let seen = self.on_screen(log);
        if seen.is_empty() {
            return "none".to_string();
        }
        seen.iter()
            .map(|peer| format!("{} ({})", peer.name, peer.host))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The computers the home screen shows.
    ///
    /// Those announcing themselves on the local network, then those
    /// written down by hand that are not announcing anything, then those
    /// the account names that neither carries. A computer on several
    /// lists is one card: what the network says of it is fresher than
    /// what was written down months ago, its address most of all, and
    /// the account's word goes on that card rather than on a second one.
    pub fn on_screen(&self, log: &Log) -> Vec<zyr_control::Peer> {
        let written = match known::read(&paths::known_computers()) {
            Ok(written) => written,
            Err(e) => {
                log.write(&format!("written-down computers unreadable: {e}"));
                Vec::new()
            }
        };
        let mut shown = merged(
            self.neighbours.peers(),
            written,
            self.account.snapshot().as_ref(),
        );
        let wallpapers = paths::far_wallpapers();
        for peer in &mut shown {
            peer.wallpaper = crate::wallpapers::stamp(&wallpapers, peer.fingerprint);
            peer.wakeable = self.cards.knows(peer.fingerprint);
        }
        shown
    }
}

/// The computers of the three lists, as one list.
fn merged(
    seen: Vec<zyr_lan::Peer>,
    written: Vec<Known>,
    account: Option<&Snapshot>,
) -> Vec<zyr_control::Peer> {
    let of_account = |fingerprint: Fingerprint| -> Option<OfAccount> {
        every_device_of(account?)
            .find(|(device, _)| device.fingerprint == fingerprint)
            .map(|(device, shared_by)| OfAccount {
                device: device.id.clone(),
                online: device.online,
                access: device.access,
                shared_by,
            })
    };

    let mut shown: Vec<zyr_control::Peer> = seen
        .into_iter()
        .map(|peer| zyr_control::Peer {
            written: written
                .iter()
                .any(|known| known.fingerprint == peer.fingerprint),
            account: of_account(peer.fingerprint),
            round_trip_ms: peer.round_trip.map(in_milliseconds),
            name: peer.name,
            fingerprint: peer.fingerprint,
            host: peer.address.to_string(),
            port: peer.port,
            seen: true,
            wallpaper: None,
            wakeable: false,
        })
        .collect();

    for computer in written {
        if shown
            .iter()
            .any(|peer| peer.fingerprint == computer.fingerprint)
        {
            continue;
        }
        shown.push(zyr_control::Peer {
            account: of_account(computer.fingerprint),
            name: computer.name,
            fingerprint: computer.fingerprint,
            host: computer.host,
            port: TUNNEL_PORT,
            seen: false,
            written: true,
            round_trip_ms: None,
            wallpaper: None,
            wakeable: false,
        });
    }

    // Reached by its road at the server, since nothing here knows an
    // address for it: the desk asks the account for the meeting.
    for (device, shared_by) in account.into_iter().flat_map(every_device_of) {
        if shown
            .iter()
            .any(|peer| peer.fingerprint == device.fingerprint)
        {
            continue;
        }
        shown.push(zyr_control::Peer {
            name: device.name.clone(),
            fingerprint: device.fingerprint,
            host: account::road_to(&device.id),
            port: TUNNEL_PORT,
            seen: false,
            written: false,
            account: Some(OfAccount {
                device: device.id.clone(),
                online: device.online,
                access: device.access,
                shared_by,
            }),
            round_trip_ms: None,
            wallpaper: None,
            wakeable: false,
        });
    }
    shown
}

/// A round trip in whole milliseconds, rounded up: a road that takes
/// four tenths of one is not a road that takes none.
fn in_milliseconds(round_trip: std::time::Duration) -> u32 {
    u32::try_from(round_trip.as_micros().div_ceil(1000)).unwrap_or(u32::MAX)
}

/// Every computer the account names, this one left out: its own, then
/// those shared with it, each with the username of its owner.
///
/// The shares the account gave are in the same list as those it was
/// given, and name its own computers: those are already there, and were
/// not shared with it by anyone.
fn every_device_of(snapshot: &Snapshot) -> impl Iterator<Item = (&DeviceInfo, Option<String>)> {
    let own = |id: &str| snapshot.devices.iter().any(|device| device.id == id);
    snapshot
        .devices
        .iter()
        .filter(|device| Some(&device.id) != snapshot.me.as_ref())
        .map(|device| (device, None))
        .chain(
            snapshot
                .shares
                .iter()
                .filter(move |share| !own(&share.device.id))
                .map(|share| (&share.device, Some(share.owner.clone()))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(what: &str) -> (Machine, Log, std::path::PathBuf) {
        let folder = std::env::temp_dir().join(format!(
            "zyrdeskd-machine-{}-{what}",
            zyr_proto::random::alphanumeric_string(8)
        ));
        let log = Log::open(&folder.join("service.log")).unwrap();
        let remembered = Remembered::at(folder.join("preferences.conf"));
        let history = History::at(folder.join("session-history.txt"), log.clone());
        let machine = Machine {
            hosting: Hosting::new(),
            ways: Ways::new(log.clone(), remembered.clone(), history.clone()),
            incoming: Incoming::new(history.clone()),
            history,
            cards: crate::waking::Cards::at(folder.join("cards-to-wake.conf"), log.clone()),
            remembered,
            neighbours: Found::new(),
            account: Account::at(folder.join("account.conf"), log.clone()),
            door: Door::default(),
            accord: crate::accord::Accord::default(),
        };
        (machine, log, folder)
    }

    fn fingerprint(seed: u8) -> Fingerprint {
        format!("{seed:02x}").repeat(32).parse().unwrap()
    }

    fn device(id: &str, seed: u8, name: &str) -> DeviceInfo {
        DeviceInfo {
            id: id.to_string(),
            name: name.to_string(),
            fingerprint: fingerprint(seed),
            online: true,
            access: zyr_broker::rest::Access::Ready,
            last_seen: None,
        }
    }

    #[test]
    fn the_account_is_the_third_place_a_computer_comes_from() {
        let address: std::net::IpAddr = "192.168.1.20".parse().unwrap();
        let seen = vec![zyr_lan::Peer {
            name: "PC-BUREAU".to_string(),
            fingerprint: fingerprint(1),
            address,
            addresses: vec![address],
            port: TUNNEL_PORT,
            round_trip: Some(std::time::Duration::from_micros(400)),
        }];
        let snapshot = Snapshot {
            me: Some("d0".to_string()),
            devices: vec![
                device("d0", 9, "Moi"),
                device("d1", 1, "PC du bureau"),
                device("d2", 2, "Portable"),
            ],
            shares: vec![zyr_broker::rest::ShareInfo {
                id: "p1".to_string(),
                device: device("d7", 7, "PC de l'atelier"),
                owner: "ami".to_string(),
                with: "victor".to_string(),
                permissions: zyr_broker::rest::Permission::ALL.to_vec(),
                expires: None,
                created: 1,
            }],
            ..Snapshot::default()
        };

        let shown = merged(seen, Vec::new(), Some(&snapshot));
        // The PC seen on the network and attached to the account is
        // a single card: the network's address, with the account's
        // word on it.
        assert_eq!(shown.len(), 3, "{shown:?}");
        assert_eq!(shown[0].name, "PC-BUREAU");
        assert_eq!(shown[0].host, "192.168.1.20");
        assert_eq!(
            shown[0].account.as_ref().map(|it| it.device.as_str()),
            Some("d1")
        );
        // How far it is, which only the network measures, rounded up to
        // the millisecond rather than down to none.
        assert_eq!(shown[0].round_trip_ms, Some(1));
        assert_eq!(shown[1].round_trip_ms, None);
        // The laptop, which nothing else carries, is reached by its road
        // at the server.
        assert_eq!(shown[1].name, "Portable");
        assert_eq!(shown[1].host, "account:d2");
        assert!(!shown[1].seen && !shown[1].written);
        // And the shared machine says by whom.
        assert_eq!(
            shown[2]
                .account
                .as_ref()
                .and_then(|it| it.shared_by.clone()),
            Some("ami".to_string())
        );
        // This computer is not a card: one does not connect to oneself.
        assert!(shown.iter().all(|peer| peer.name != "Moi"));

        // Without an account, nothing that existed changes.
        let shown = merged(Vec::new(), Vec::new(), None);
        assert!(shown.is_empty());
    }

    #[test]
    fn a_computer_the_account_lends_is_still_its_own() {
        let snapshot = Snapshot {
            me: Some("d0".to_string()),
            devices: vec![device("d0", 9, "Moi"), device("d1", 1, "PC du bureau")],
            shares: vec![
                zyr_broker::rest::ShareInfo {
                    id: "p1".to_string(),
                    device: device("d1", 1, "PC du bureau"),
                    owner: "victor".to_string(),
                    with: "ami".to_string(),
                    permissions: vec![zyr_broker::rest::Permission::Connect],
                    expires: None,
                    created: 1,
                },
                // Lending this very computer does not make it a card.
                zyr_broker::rest::ShareInfo {
                    id: "p2".to_string(),
                    device: device("d0", 9, "Moi"),
                    owner: "victor".to_string(),
                    with: "ami".to_string(),
                    permissions: vec![zyr_broker::rest::Permission::Connect],
                    expires: None,
                    created: 1,
                },
            ],
            ..Snapshot::default()
        };

        let shown = merged(Vec::new(), Vec::new(), Some(&snapshot));
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert_eq!(shown[0].name, "PC du bureau");
        assert_eq!(
            shown[0]
                .account
                .as_ref()
                .and_then(|it| it.shared_by.clone()),
            None
        );
    }

    #[test]
    fn what_stands_in_the_way_is_named_rather_than_left_to_be_guessed() {
        let (machine, _, folder) = machine("access");

        // An engine that cannot run and a door that is opening look too
        // much alike for a journal to settle for "not ready".
        assert!(machine.remote_access().contains("starting"));
        machine.hosting.held_by(Holdup::EngineMissing);
        assert!(machine.remote_access().contains("FFmpeg"));
        machine.hosting.open();
        assert!(machine.remote_access().contains("ready"));

        // And access turned off on purpose is not a fault.
        machine.remembered.set_remote_access(false).unwrap();
        assert_eq!(machine.remote_access(), "off");

        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_journal_says_what_only_the_service_knows() {
        let (machine, log, folder) = machine("journal");
        let fingerprint: Fingerprint =
            "0829cc7ecb9e9ba53cd36e6f342268ddf3c8ef05a49d1d7944ac6332c89cf237"
                .parse()
                .unwrap();

        let text = machine.journal(fingerprint, &log, &Sifting::everything());
        // What the window cannot read by itself, and which is half of
        // what one opens a journal to find out.
        assert!(text.contains(&fingerprint.to_string()), "{text}");
        assert!(text.contains(&format!("dialect {PROTOCOL}")), "{text}");
        assert!(text.contains("Remote access"), "{text}");
        // With no neighbour, the line says so rather than staying
        // empty: an empty list and a missing list do not read the
        // same. The account likewise.
        assert!(text.contains("Computers seen   : none"), "{text}");
        assert!(text.contains("Account"), "{text}");
        assert_eq!(machine.account_line(), "none");

        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_journal_says_on_which_port_this_computer_is_really_waiting() {
        let (machine, _, folder) = machine("tunnel");

        // Door closed: nothing is listening, and that is something
        // other than a port nothing is known about.
        assert!(machine.tunnel_line().contains("listens nowhere"));

        // Open on a port the system chose, that is, with the switch
        // turned off: the line names the switch, because from over there
        // this computer cannot be told apart from a network that throws
        // the packets away.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _guard = runtime.enter();
        let identity =
            std::sync::Arc::new(zyr_transport::Identity::load_or_create(&folder).unwrap());
        let say: zyr_transport::junction::Say = std::sync::Arc::new(|_, _: &str| {});
        let junction = Junction::bind(
            "0.0.0.0:0".parse().unwrap(),
            identity,
            say,
            std::sync::Arc::new(zyr_system::leaving),
            zyr_transport::Marking::default(),
        )
        .unwrap();
        let port = junction.local_address().unwrap().port();
        machine.door.opened(junction);

        let line = machine.tunnel_line();
        assert_ne!(port, TUNNEL_PORT, "the system picked the product's port");
        assert!(line.contains(&format!("port {port}")), "{line}");
        assert!(
            line.contains(&format!("Listen on port {TUNNEL_PORT}")),
            "{line}"
        );

        // Given back while its runtime still stands: otherwise the
        // door would outlive what keeps it running.
        machine.door.closed();
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
