//! Announcing this computer on the local network, finding the others,
//! and waking one that is switched off.
//!
//! Two computers on the same network should find each other without
//! anyone reading an address out loud. That is all this does: it says
//! « ZyrDesk is here, on this address, and this is its fingerprint »,
//! and it collects what the others say.
//!
//! What it deliberately does not do is decide anything. A computer found
//! here is a computer that exists, not a computer that is allowed: the
//! fingerprint still has to be recognised before a session opens. The
//! announcement carries no secret, only what is already public to
//! anyone who can reach the machine.
//!
//! It lives in the service rather than in the interface: the service is
//! what runs when nobody has opened a window, and a computer that only
//! appears once its owner opens the interface would be useless.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mdns_sd::{DaemonEvent, IfKind, ServiceDaemon, ServiceEvent, ServiceInfo};
use zyr_proto::fingerprint::Fingerprint;
use zyr_proto::net::TUNNEL_PORT;

mod calling;
mod waking;

pub use calling::PORT as CALLING_PORT;
pub use waking::wake;

/// The kind of service ZyrDesk answers to, in the shape mDNS expects.
///
/// The tunnel speaks UDP, and what is announced here is the tunnel: the
/// engines are never reachable from the network.
const SERVICE: &str = "_zyrdesk._udp.local.";

/// Port mDNS itself uses, which nobody gets to choose.
///
/// Named here because the firewall has to let it through: a computer
/// that cannot hear the announcements never finds anyone, and that looks
/// exactly like a product that does not work.
pub const PORT: u16 = 5353;

/// Key the fingerprint travels under.
const FINGERPRINT_KEY: &str = "fp";

/// Key the machine's name travels under.
const NAME_KEY: &str = "nom";

/// How long a computer stays listed after it was last heard from.
///
/// A computer that leaves properly says goodbye and is gone at once. This
/// is for the others: unplugged, asleep, crashed, out of range. Every
/// computer on the list is asked directly every few seconds, so missing
/// a handful of those is enough to conclude, and a green dot never
/// stands for a machine that went away a minute ago.
///
/// Short, and not shorter: a wireless card that stumbles for two seconds
/// must not take the card off the screen and put it back.
const FORGET_AFTER: Duration = Duration::from_secs(12);

/// Most computers kept on the list, and most addresses kept of one.
///
/// Far more than any house or office holds. What is said on a network
/// costs whoever says it nothing, and a list without an end is this
/// service's memory in the hands of anybody there.
const MOST_KNOWN: usize = 256;
const MOST_ADDRESSES: usize = 32;

/// A ZyrDesk found on the local network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// Name its owner knows it by.
    pub name: String,
    /// What has to be recognised before anything opens.
    pub fingerprint: Fingerprint,
    /// Where to reach it: the one shown and written down.
    pub address: IpAddr,
    /// Every address it announced, that one included and first.
    ///
    /// Kept and not thrown away, and that is the whole of what this field
    /// is for. A computer with a second card, a virtual adapter or a VPN
    /// announces several, they arrive in no order, and only one of them
    /// is a good way to reach it: the others go through something that
    /// wraps the traffic up and sends it somewhere else first. Picking
    /// one by its number and hoping is how a session ends up crossing a
    /// tunnel to reach a machine on the same desk.
    pub addresses: Vec<IpAddr>,
    pub port: u16,
    /// How long a question takes to come back from it, settled over the
    /// last few: nothing until it has answered one asked to its face.
    pub round_trip: Option<Duration>,
}

/// Everything found so far, forgotten when it stops answering.
#[derive(Clone, Default)]
pub struct Found(Arc<Mutex<HashMap<Fingerprint, Known>>>);

/// A computer on the list.
struct Known {
    peer: Peer,
    /// When it was last heard from.
    seen: Instant,
    /// Whether it was heard at the address it is reached at, rather than
    /// that address merely being one it named.
    heard_there: bool,
}

impl Found {
    pub fn new() -> Self {
        Self::default()
    }

    /// Computers heard from recently enough to be believed.
    pub fn peers(&self) -> Vec<Peer> {
        self.seen_at(Instant::now())
    }

    fn seen_at(&self, now: Instant) -> Vec<Peer> {
        let mut found = self.0.lock().expect("found peers");
        found.retain(|_, known| now.duration_since(known.seen) < FORGET_AFTER);
        let mut peers: Vec<Peer> = found.values().map(|known| known.peer.clone()).collect();
        // Sorted by name: a card that changes place at every refresh
        // is unbearable to use, and nothing in the order of arrival
        // means anything at all.
        peers.sort_by(|a, b| a.name.cmp(&b.name).then(a.address.cmp(&b.address)));
        peers
    }

    /// Where to ask each computer of the list whether it is still there:
    /// where it was heard, or everywhere it named until it was.
    fn to_ask(&self) -> Vec<IpAddr> {
        let found = self.0.lock().expect("found peers");
        found
            .values()
            .flat_map(|known| match known.heard_there {
                true => vec![known.peer.address],
                false => known.peer.addresses.clone(),
            })
            .collect()
    }

    /// Writes down a computer that announced itself, and the addresses it
    /// named. `true` when it was not already there.
    ///
    /// A machine re-announces itself for as long as it runs, so only the
    /// first time is worth telling anyone about.
    ///
    /// The addresses are gathered rather than replaced, and that is not
    /// bookkeeping. A computer with several cards answers a call on every
    /// one of them, each answer arriving separately: replacing left the
    /// last one to arrive standing, which is a coin toss, and the losing
    /// side of that toss is a session sent through whatever the other
    /// card leads to. All of them are kept, and the one worth using is
    /// found by trying, not by guessing.
    fn note(&self, peer: Peer, now: Instant) -> bool {
        self.write_down(peer, now, false)
    }

    /// The same, for a computer heard at the address it carries. That one
    /// is a way there for certain, where an announcement names them all
    /// alike, an adapter nobody else can reach among them: it is the one
    /// kept from then on.
    fn note_heard(&self, peer: Peer, now: Instant) -> bool {
        self.write_down(peer, now, true)
    }

    fn write_down(&self, peer: Peer, now: Instant, heard_there: bool) -> bool {
        let mut found = self.0.lock().expect("found peers");
        let room = found.len() < MOST_KNOWN;
        let Some(written) = found.get_mut(&peer.fingerprint) else {
            if !room {
                return false;
            }
            found.insert(
                peer.fingerprint,
                Known {
                    peer,
                    seen: now,
                    heard_there,
                },
            );
            return true;
        };
        written.seen = now;
        let known = &mut written.peer;
        if heard_there && !written.heard_there {
            known.address = peer.address;
            written.heard_there = true;
        }
        known.name = peer.name;
        known.port = peer.port;
        if let Some(measured) = peer.round_trip {
            known.round_trip = Some(settled(known.round_trip, measured));
        }
        for address in peer.addresses {
            if known.addresses.len() < MOST_ADDRESSES && !known.addresses.contains(&address) {
                known.addresses.push(address);
            }
        }
        false
    }

    /// Takes a computer off the list on its own say-so.
    ///
    /// Only from where that computer is known to be. Saying goodbye is
    /// the difference between a card that disappears the moment somebody
    /// quits and one that lingers for ten seconds, and it must not become
    /// a way for anyone on the network to sweep somebody else off a
    /// screen: the next round would bring it back, but the flicker would
    /// be a nuisance to inflict.
    ///
    /// Any of its addresses and not merely the first: a machine leaving
    /// says so on whichever card the routing table hands it, which is
    /// rarely the one it happened to be heard on first.
    fn forget_the_one_at(&self, fingerprint: Fingerprint, from: IpAddr) -> Option<String> {
        let mut found = self.0.lock().expect("found peers");
        let gone = found
            .get(&fingerprint)
            .filter(|known| known.peer.addresses.contains(&from))
            .map(|known| known.peer.name.clone())?;
        found.remove(&fingerprint);
        Some(gone)
    }

    /// Takes a computer off the list, and hands back the name it was
    /// known by when there was one to take off.
    fn forget(&self, name: &str) -> Option<String> {
        // The goodbye carries the announced name, not the fingerprint,
        // so the entry is found by what it was announced under.
        let mut found = self.0.lock().expect("found peers");
        let gone = found
            .values()
            .find(|known| announced_as(&known.peer.fingerprint) == name)
            .map(|known| known.peer.name.clone())?;
        found.retain(|_, known| announced_as(&known.peer.fingerprint) != name);
        Some(gone)
    }
}

/// A round trip, settled: each new one moves what is shown by a quarter
/// of the way.
///
/// What a person reads on a card is the computer's usual delay, not the
/// last packet's: a Wi-Fi that stumbles once must not make the figure
/// jump from two milliseconds to forty and back, and a road that really
/// slows down shows within a few rounds.
fn settled(before: Option<Duration>, measured: Duration) -> Duration {
    match before {
        Some(before) => (before * 3 + measured) / 4,
        None => measured,
    }
}

/// Name this computer is announced under.
///
/// The fingerprint rather than the machine name: two computers may well
/// be called the same thing, and mDNS needs the name to be unique. What
/// a person reads travels in the record's fields instead, and so does the
/// whole fingerprint.
///
/// Its first half alone: one word of such a name holds sixty-three
/// letters, and a fingerprint is sixty-four. Announced whole, it was a
/// message no computer could read, and none was ever found this way.
fn announced_as(fingerprint: &Fingerprint) -> String {
    let mut name = fingerprint.to_string();
    name.truncate(ANNOUNCED_LETTERS);
    name
}

/// Letters of a fingerprint a computer is announced under.
const ANNOUNCED_LETTERS: usize = 32;

/// The announcement and the search, for as long as this is held.
///
/// Dropping it takes this computer off the network properly, so the
/// others stop showing it at once instead of waiting to forget it.
pub struct Neighbourhood {
    daemon: ServiceDaemon,
    announced: String,
    found: Found,
    /// Held for as long as this is: dropping it stops the calling.
    ///
    /// Nothing else reads it. A computer that has stopped announcing
    /// itself must stop answering calls at the same moment, and this is
    /// what ties the two together.
    _calling: Option<calling::Calling>,
}

impl Neighbourhood {
    /// Says this computer is here, and starts listening for others.
    ///
    /// `noticed` is told what the network carries, as it arrives. Without
    /// it, a computer that never appears looks exactly like a computer
    /// that is switched off, and there is nothing to tell the two apart
    /// from the outside.
    pub fn open(
        name: &str,
        fingerprint: Fingerprint,
        busy: fn() -> bool,
        noticed: impl Fn(&str) + Send + Sync + 'static,
    ) -> Result<Self, mdns_sd::Error> {
        let daemon = ServiceDaemon::new()?;
        // By IPv4 alone. Whoever is heard is taken for a neighbour, and
        // the library does not say where a word came from: by IPv6, many
        // computers are reached from the whole Internet, where the box of
        // a home has always kept IPv4 to itself.
        // Nor within this computer, whose own address would be named to
        // the others as a way to it.
        daemon.disable_interface(vec![IfKind::IPv6, IfKind::LoopbackV4, IfKind::LoopbackV6])?;
        let instance = announced_as(&fingerprint);
        let noticed = Arc::new(noticed);

        // What the announcement itself is doing, before anything is
        // heard back. A computer can announce itself perfectly and be
        // announcing it on a card nobody else is on, and from both ends
        // that looks exactly like a computer switched off.
        let watching = daemon.monitor()?;
        let telling = noticed.clone();
        std::thread::spawn(move || watch(&watching, telling.as_ref()));

        let mut fields = std::collections::HashMap::new();
        fields.insert(FINGERPRINT_KEY.to_string(), fingerprint.to_string());
        fields.insert(NAME_KEY.to_string(), name.to_string());

        // The addresses are left to the library: it knows the interfaces
        // this machine actually has, and keeps up when one appears.
        let announcement = ServiceInfo::new(
            SERVICE,
            &instance,
            &format!("{instance}.local."),
            (),
            TUNNEL_PORT,
            fields,
        )?
        .enable_addr_auto();
        daemon.register(announcement)?;

        let found = Found::new();
        let listening = daemon.browse(SERVICE)?;
        let collecting = found.clone();
        let mine = fingerprint;
        let collecting_told = noticed.clone();
        std::thread::spawn(move || {
            // What has already been mentioned, so that a machine
            // re-announcing itself every minute does not fill the
            // journal with the same line. One entry per computer on the
            // network, which is a handful at worst.
            let mut mentioned = std::collections::HashSet::new();
            while let Ok(event) = listening.recv() {
                collect(
                    event,
                    &collecting,
                    mine,
                    &mut mentioned,
                    collecting_told.as_ref(),
                );
            }
        });

        // Beside the announcement, and never instead of it. A great many
        // boxes drop a multicast between a wired card and a wireless one
        // while carrying everything else perfectly, and on such a network
        // nothing above this line will ever find anybody.
        for line in calling::where_calls_go() {
            noticed(&line);
        }
        let _calling = match calling::start(
            name.to_string(),
            fingerprint,
            found.clone(),
            busy,
            noticed.clone(),
        ) {
            Ok(calling) => Some(calling),
            Err(e) => {
                noticed(&format!(
                    "calling out is unavailable on port {}: {e}",
                    calling::PORT
                ));
                None
            }
        };

        Ok(Self {
            daemon,
            announced: instance,
            found,
            _calling,
        })
    }

    /// What has been found so far.
    pub fn found(&self) -> Found {
        self.found.clone()
    }
}

impl Drop for Neighbourhood {
    fn drop(&mut self) {
        let _ = self
            .daemon
            .unregister(&format!("{}.{SERVICE}", self.announced));
        let _ = self.daemon.shutdown();
    }
}

/// Reports what the announcement itself is doing.
///
/// The other half of the diagnosis. The lines below say which addresses
/// this computer is announcing on and which cards the announcements
/// leave by, so a machine announcing itself only on a virtual adapter or
/// a VPN says so instead of looking switched off from every side.
///
/// An announcement goes out again for as long as the service runs, and
/// what is worth reading is the list of cards, not how many times each
/// was used: each is said once and then left alone. Addresses appearing
/// and disappearing are rare enough to be said every time.
fn watch(watching: &mdns_sd::Receiver<DaemonEvent>, noticed: &dyn Fn(&str)) {
    let mut already = std::collections::HashSet::new();
    while let Ok(event) = watching.recv() {
        let (line, every_time) = match event {
            DaemonEvent::IpAdd(address) => (format!("announcing on {address}"), true),
            DaemonEvent::IpDel(address) => (format!("{address} is no longer answering"), true),
            DaemonEvent::Announce(_, whence) => (format!("announcement sent from {whence}"), false),
            DaemonEvent::Respond(whence) => {
                (format!("a question was answered from {whence}"), false)
            }
            DaemonEvent::Error(e) => (format!("the local network refused something: {e}"), false),
            _ => continue,
        };
        if every_time || already.insert(line.clone()) {
            noticed(&line);
        }
    }
}

/// Turns what the network said into what we keep, or ignores it.
///
/// What is worth telling apart, and why each stage is reported: hearing
/// an announcement proves the network carries them at all, and reading
/// one proves it carries ours. A computer that never appears is one of
/// two very different faults, and only these lines say which.
fn collect(
    event: ServiceEvent,
    found: &Found,
    mine: Fingerprint,
    mentioned: &mut std::collections::HashSet<String>,
    noticed: &dyn Fn(&str),
) {
    match event {
        ServiceEvent::ServiceFound(_, fullname) => {
            let instance = instance_of(&fullname).to_string();
            if instance != announced_as(&mine) && mentioned.insert(instance.clone()) {
                noticed(&format!("an announcement was heard from {instance}"));
            }
        }
        ServiceEvent::ServiceResolved(info) => {
            let Some(peer) = read(&info) else {
                noticed("an announcement arrived incomplete and was left aside");
                return;
            };
            // This computer hears its own announcement: showing it in
            // the list of others would be absurd.
            if peer.fingerprint == mine {
                return;
            }
            let known = named(&peer);
            if found.note(peer, Instant::now()) {
                noticed(&format!("found {known} on the local network"));
            }
        }
        ServiceEvent::ServiceRemoved(_, fullname) => {
            let instance = instance_of(&fullname);
            mentioned.remove(instance);
            if let Some(gone) = found.forget(instance) {
                noticed(&format!("{gone} left the local network"));
            }
        }
        _ => {}
    }
}

/// The instance part of a full mDNS name, which is what a computer is
/// announced under.
fn instance_of(fullname: &str) -> &str {
    fullname.split('.').next().unwrap_or(fullname)
}

/// Reads a record, keeping only what is complete and makes sense.
///
/// Anything on the network can announce anything: a record missing a
/// field, or carrying something that is not a fingerprint, is dropped
/// rather than shown half-empty.
fn read(info: &mdns_sd::ResolvedService) -> Option<Peer> {
    let fingerprint: Fingerprint = info.get_property_val_str(FINGERPRINT_KEY)?.parse().ok()?;
    let name = info.get_property_val_str(NAME_KEY)?.trim();
    if name.is_empty() {
        return None;
    }
    let announced = in_order(
        info.addresses
            .iter()
            .map(|scoped| scoped.to_ip_addr())
            .filter(|address| leads_somewhere(*address))
            .collect(),
    );
    Some(Peer {
        name: name.to_string(),
        fingerprint,
        address: *announced.first()?,
        addresses: announced,
        port: info.port,
        round_trip: None,
    })
}

/// Whether an address another computer named can lead to it from here.
///
/// Its own loopback leads back to this computer, and an IPv6 address of
/// one card alone means nothing without saying which card.
fn leads_somewhere(address: IpAddr) -> bool {
    let of_one_card = matches!(address, IpAddr::V6(address) if address.is_unicast_link_local());
    !(address.is_loopback() || address.is_unspecified() || address.is_multicast() || of_one_card)
}

/// Puts the addresses a computer announced into a settled order.
///
/// A machine with a second card, a virtual adapter or a VPN announces
/// every address it has, and they arrive as a set, in no order at all:
/// taking « the first » would reach the same computer somewhere else
/// from one time to the next. Version four leads, being what the tunnel
/// is opened on.
fn in_order(mut announced: Vec<IpAddr>) -> Vec<IpAddr> {
    announced.sort_by_key(|address| (!address.is_ipv4(), *address));
    announced
}

/// How a computer just found is named in the journal.
///
/// Every address it answers at, and not only the one that will be tried
/// first: the day a computer is reached at the wrong one of its
/// addresses, this line is what says so. It is also the only place a
/// journal shows how many doors a session had to choose between, which
/// is worth more than it sounds when one of them leads through a VPN.
pub(crate) fn named(peer: &Peer) -> String {
    let elsewhere: Vec<String> = peer
        .addresses
        .iter()
        .filter(|address| **address != peer.address)
        .map(ToString::to_string)
        .collect();
    if elsewhere.is_empty() {
        return format!("{} at {}", peer.name, peer.address);
    }
    format!(
        "{} at {}, also answering at {}",
        peer.name,
        peer.address,
        elsewhere.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fingerprint(seed: u8) -> Fingerprint {
        // Written out then read back, as it travels over the network:
        // that is the only path by which a fingerprint enters this
        // module.
        format!("{seed:02x}").repeat(32).parse().unwrap()
    }

    fn peer(seed: u8, name: &str) -> Peer {
        at(seed, name, "192.168.1.20")
    }

    fn at(seed: u8, name: &str, address: &str) -> Peer {
        let address: IpAddr = address.parse().unwrap();
        Peer {
            name: name.to_string(),
            fingerprint: fingerprint(seed),
            address,
            addresses: vec![address],
            port: TUNNEL_PORT,
            round_trip: None,
        }
    }

    #[test]
    fn a_crowd_of_strangers_does_not_fill_the_list_for_ever() {
        let found = Found::new();
        let now = Instant::now();
        let stranger = |number: usize| Peer {
            fingerprint: format!("{number:064x}").parse().unwrap(),
            ..peer(1, "PC")
        };
        for number in 0..MOST_KNOWN {
            assert!(found.note(stranger(number), now));
        }
        assert!(!found.note(stranger(MOST_KNOWN), now));
        assert_eq!(found.seen_at(now).len(), MOST_KNOWN);
        // Those known go on being heard, and room comes back with those
        // who leave.
        let mut talkative = stranger(0);
        talkative.addresses = (0..100u8).map(|last| [10, 0, 0, last].into()).collect();
        assert!(!found.note(talkative, now));
        assert!(
            found
                .seen_at(now)
                .iter()
                .all(|peer| peer.addresses.len() <= MOST_ADDRESSES)
        );
        assert!(found.seen_at(now + FORGET_AFTER).is_empty());
        assert!(found.note(stranger(MOST_KNOWN), now));
    }

    #[test]
    fn a_computer_is_announced_under_a_name_every_computer_can_read() {
        // What one word of a name may hold, counted by the standard.
        let word = 63;
        let name = announced_as(&fingerprint(1));
        assert!(name.len() <= word, "{name}");
        assert!(fingerprint(1).to_string().starts_with(&name));
        assert_ne!(name, announced_as(&fingerprint(2)));
    }

    #[test]
    fn an_address_that_leads_back_here_or_nowhere_is_not_a_way_there() {
        let leads = |address: &str| leads_somewhere(address.parse().unwrap());
        for nowhere in ["127.0.0.1", "::1", "0.0.0.0", "224.0.0.251", "fe80::1"] {
            assert!(!leads(nowhere), "{nowhere}");
        }
        for there in ["192.168.1.20", "10.8.0.2", "2001:db8::1"] {
            assert!(leads(there), "{there}");
        }
    }

    #[test]
    fn where_a_computer_is_heard_wins_over_where_it_says_it_is() {
        let found = Found::new();
        let now = Instant::now();
        let named: Vec<IpAddr> = ["192.168.1.20", "192.168.56.1"]
            .iter()
            .map(|address| address.parse().unwrap())
            .collect();
        // Announced with an adapter of its own first, which nobody else
        // reaches: both are asked.
        found.note(
            Peer {
                addresses: vec![named[1], named[0]],
                ..at(1, "PC-BUREAU", "192.168.56.1")
            },
            now,
        );
        let mut asked = found.to_ask();
        asked.sort();
        assert_eq!(asked, named);
        // It answers from the other: that one is kept, and asked alone.
        found.note_heard(at(1, "PC-BUREAU", "192.168.1.20"), now);
        assert_eq!(found.peers()[0].address, named[0]);
        assert_eq!(found.to_ask(), [named[0]]);
        // And neither a further announcement nor an answer by another way
        // moves it.
        found.note(at(1, "PC-BUREAU", "192.168.56.1"), now);
        found.note_heard(at(1, "PC-BUREAU", "10.8.0.2"), now);
        assert_eq!(found.peers()[0].address, named[0]);
    }

    #[test]
    fn a_round_trip_settles_rather_than_jumps() {
        let ms = Duration::from_millis;
        assert_eq!(settled(None, ms(8)), ms(8));
        assert_eq!(settled(Some(ms(2)), ms(42)), ms(12));
        assert_eq!(settled(Some(ms(12)), ms(2)), Duration::from_micros(9_500));
    }

    #[test]
    fn a_sighting_that_measured_nothing_keeps_the_round_trip_known() {
        // An announcement says a computer is there and nothing of how far:
        // the figure measured by the last question asked to its face stays.
        let found = Found::new();
        found.note(
            Peer {
                round_trip: Some(Duration::from_millis(3)),
                ..peer(1, "PC-BUREAU")
            },
            Instant::now(),
        );
        found.note(peer(1, "PC-BUREAU"), Instant::now());
        assert_eq!(found.peers()[0].round_trip, Some(Duration::from_millis(3)));
    }

    #[test]
    fn a_computer_heard_from_is_listed() {
        let found = Found::new();
        found.note(peer(1, "PC-BUREAU"), Instant::now());
        assert_eq!(found.peers().len(), 1);
        assert_eq!(found.peers()[0].name, "PC-BUREAU");
    }

    #[test]
    fn only_the_first_sight_of_a_computer_is_worth_reporting() {
        // A machine re-announces itself for as long as it runs:
        // without this, the journal would fill up with the same line
        // every minute.
        let found = Found::new();
        assert!(found.note(peer(1, "PC-BUREAU"), Instant::now()));
        assert!(!found.note(peer(1, "PC-BUREAU"), Instant::now()));
    }

    #[test]
    fn a_departure_names_who_left_and_stays_quiet_otherwise() {
        let found = Found::new();
        found.note(peer(1, "PC-BUREAU"), Instant::now());

        assert_eq!(
            found.forget(&announced_as(&fingerprint(1))).as_deref(),
            Some("PC-BUREAU")
        );
        // A departure announced twice, or that of a machine never seen,
        // must not report anything at all.
        assert!(found.forget(&announced_as(&fingerprint(1))).is_none());
        assert!(found.forget("an-unknown-machine").is_none());
    }

    #[test]
    fn a_full_mdns_name_gives_back_what_the_computer_is_announced_under() {
        let announced = announced_as(&fingerprint(1));
        assert_eq!(instance_of(&format!("{announced}.{SERVICE}")), announced);
        assert_eq!(instance_of("no-dot"), "no-dot");
    }

    #[test]
    fn the_same_computer_twice_is_one_computer() {
        // A machine re-announces itself regularly, and answers every
        // question asked of the network: without the fingerprint as the
        // key, the list would fill up with copies.
        let found = Found::new();
        found.note(peer(1, "PC-BUREAU"), Instant::now());
        found.note(peer(1, "PC-BUREAU"), Instant::now());
        assert_eq!(found.peers().len(), 1);
    }

    #[test]
    fn a_renamed_computer_keeps_its_place() {
        let found = Found::new();
        found.note(peer(1, "PC-BUREAU"), Instant::now());
        found.note(peer(1, "PC-SALON"), Instant::now());
        assert_eq!(found.peers().len(), 1);
        assert_eq!(found.peers()[0].name, "PC-SALON");
    }

    #[test]
    fn every_address_a_computer_answers_at_is_kept() {
        // The fault that cost a session a day: a machine with several
        // cards makes itself heard on each of them, and the last to
        // arrive used to wipe out the ones before. So the session was
        // opened through an address drawn at random, one of which led
        // through a VPN and cost sixty milliseconds.
        let found = Found::new();
        found.note(at(1, "PC-BUREAU", "192.168.1.20"), Instant::now());
        found.note(at(1, "PC-BUREAU", "192.168.2.20"), Instant::now());
        found.note(at(1, "PC-BUREAU", "192.168.1.20"), Instant::now());

        let seen = found.peers();
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!(
            seen[0].addresses,
            [
                "192.168.1.20".parse::<IpAddr>().unwrap(),
                "192.168.2.20".parse().unwrap()
            ]
        );
        // The first one heard stays the one tried first.
        assert_eq!(seen[0].address, "192.168.1.20".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn a_computer_that_stops_answering_is_forgotten() {
        // Unplugged, asleep or crashed, it says nothing on its way out.
        let found = Found::new();
        let now = Instant::now();
        found.note(
            peer(1, "PC-BUREAU"),
            now - FORGET_AFTER - Duration::from_secs(1),
        );
        found.note(peer(2, "PC-SALON"), now);
        let still_there = found.seen_at(now);
        assert_eq!(still_there.len(), 1);
        assert_eq!(still_there[0].name, "PC-SALON");
    }

    #[test]
    fn a_goodbye_takes_the_computer_off_the_list() {
        let found = Found::new();
        found.note(peer(1, "PC-BUREAU"), Instant::now());
        found.forget(&announced_as(&fingerprint(1)));
        assert!(found.peers().is_empty());
    }

    #[test]
    fn a_goodbye_is_only_believed_from_where_that_computer_is() {
        // This port is open to the network: without this check, anyone
        // could make any computer disappear from anyone else's screen.
        let found = Found::new();
        found.note(peer(1, "PC-BUREAU"), Instant::now());

        let elsewhere: IpAddr = "192.168.1.99".parse().unwrap();
        assert_eq!(found.forget_the_one_at(fingerprint(1), elsewhere), None);
        assert_eq!(found.peers().len(), 1);

        let its_own: IpAddr = "192.168.1.20".parse().unwrap();
        assert_eq!(
            found.forget_the_one_at(fingerprint(1), its_own),
            Some("PC-BUREAU".to_string())
        );
        assert!(found.peers().is_empty());

        // Already gone: nothing to say, and above all not a second line
        // in the journal.
        assert_eq!(found.forget_the_one_at(fingerprint(1), its_own), None);
    }

    #[test]
    fn a_computer_with_several_cards_is_always_reached_at_the_same_one() {
        // A machine with two cards announces both its addresses, and
        // they arrive in no order: without a settled order, it would be
        // reached sometimes on one side and sometimes on the other, and
        // every other attempt would fail with nothing to explain it.
        let one: IpAddr = "192.168.1.20".parse().unwrap();
        let two: IpAddr = "192.168.2.20".parse().unwrap();
        let six: IpAddr = "fe80::1".parse().unwrap();
        assert_eq!(in_order(vec![two, one]), vec![one, two]);
        assert_eq!(in_order(vec![six, two, one]), vec![one, two, six]);
        // Version four first: that is what the tunnel is opened on.
        assert_eq!(in_order(vec![six, two]), vec![two, six]);
    }

    #[test]
    fn a_computer_found_says_where_else_it_answers() {
        // The line that was missing the day a session went out through
        // the wrong side of a machine with four addresses: the journal
        // showed only one of them, and nothing said there was a choice.
        let mut found = peer(1, "PC-BUREAU");
        assert_eq!(named(&found), "PC-BUREAU at 192.168.1.20");
        found.addresses.push("192.168.2.20".parse().unwrap());
        assert_eq!(
            named(&found),
            "PC-BUREAU at 192.168.1.20, also answering at 192.168.2.20"
        );
    }

    #[test]
    fn a_computer_is_announced_under_something_unique() {
        // Two machines called the same thing are common; two identities
        // the same are not.
        assert_ne!(announced_as(&fingerprint(1)), announced_as(&fingerprint(2)));
    }
}
