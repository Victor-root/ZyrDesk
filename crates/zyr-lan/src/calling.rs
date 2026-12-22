//! Calling out, when nobody can hear an announcement.
//!
//! Discovery by mDNS asks a whole network at once, on a multicast
//! address. It is the right way to do it and it costs one packet, but it
//! rests on every box and every access point forwarding that multicast,
//! and a great many of them do not: between a wired card and a wireless
//! one in particular, the announcement is quietly dropped and the two
//! computers spend their lives shouting into a wall. Nothing in either
//! machine is wrong, and nothing anywhere says so.
//!
//! So this asks the same question the other way round: one small
//! datagram, sent to the network's broadcast address and, while nobody
//! has answered, to each of its addresses in turn. That is ordinary
//! traffic, the same kind a session is made of, and a network that
//! carries a session carries this.
//!
//! It runs beside mDNS rather than instead of it. Both fill the same
//! list, a computer found twice is one computer, and on a network where
//! the announcements do pass, nothing here ever has anything to do.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use zyr_proto::fingerprint::Fingerprint;
use zyr_proto::machine::{Address, is_on_a_network_of_ours};
use zyr_proto::net::TUNNEL_PORT;

use crate::{Found, Peer};

/// Port ZyrDesk calls out on.
///
/// Its own, beside the tunnel's: the tunnel's socket is held by the
/// transport, and mDNS owns the one it is given by the standard.
pub const PORT: u16 = 47001;

/// Version of what is said here, first word of every line.
///
/// Two computers running different builds of the product have to be able
/// to say so rather than misread each other.
///
/// Two, because a computer now names the addresses it answers at and the
/// version before this one did not. A build that reads a line the old
/// way would take the list of addresses for a fingerprint and the
/// fingerprint for a name, so the two builds say nothing to each other
/// rather than agree on something false.
const VERSION: u32 = 2;

/// What every line starts with, so that anything else arriving on this
/// port is dropped without a thought.
const MARK: &str = "zyrdesk";

/// How often this computer calls out.
///
/// Short, because it is also what keeps the list honest: every computer
/// already on it is asked directly at this rhythm, and a green dot that
/// stood for a machine gone half a minute ago would be a lie the whole
/// screen rests on.
const ROUND: Duration = Duration::from_secs(3);

/// How often the whole network is asked one address at a time, while
/// nobody has answered.
///
/// Slower than the broadcast, and it stops on its own the moment a
/// neighbour is found: a network that answers a broadcast never needs
/// this, and one that does not is not worth flooding.
const SWEEP: Duration = Duration::from_secs(30);

/// Most addresses a network may hold before it is only ever broadcast to.
const MOST: u32 = 256;

/// Most addresses a computer names for itself.
///
/// A machine with a stack of virtual adapters holds a great many, and
/// they are named in the order of their numbers, which says nothing of
/// which is the real card: enough of them that it is never the one left
/// out, and few enough that what is said stays one small datagram, within
/// what any version reads ([`LIMIT`]).
const MOST_OWN: usize = 16;

/// What stands in for a computer that named no address at all.
///
/// The field holds its place whatever happens: a line is read by
/// counting words, and an empty field would run two separators together
/// and shift everything written after it.
const NO_ADDRESS: &str = "-";

/// Longest thing anybody may say here.
///
/// A name, a fingerprint and a handful of addresses, and no more.
/// Anything longer is not ours.
const LIMIT: usize = 512;

/// How long the socket waits before letting the loop look at the clock.
const WAKE: Duration = Duration::from_millis(500);

/// What a computer says about itself, whether it is asking or answering.
///
/// The same three things either way, and that is the point: a computer
/// calling out is announcing itself exactly as plainly as one answering,
/// and there is no reason for only one of the two to be heard.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Itself {
    port: u16,
    fingerprint: Fingerprint,
    /// Every address this computer answers at.
    ///
    /// Said out loud, because the address a packet arrived from is the
    /// one address the far computer already knew: it is where it sent
    /// its question. A machine with a second card, a virtual adapter or
    /// a VPN holds several, answers on whichever one the routing table
    /// picked, and stays silent about the rest. Whoever heard it then
    /// knows one door out of four, has no way to guess the others, and
    /// opens every session through the door it happened to be told
    /// about, which on a bad day is the one that wraps the traffic up
    /// and sends it round the world first.
    ///
    /// Announcements over mDNS have always carried the whole list. This
    /// is the same list, on the path that works when mDNS does not.
    addresses: Vec<Ipv4Addr>,
    name: String,
}

impl Itself {
    fn said(&self) -> String {
        format!(
            "{} {} {} {}",
            self.port,
            written(&self.addresses),
            self.fingerprint,
            self.name
        )
    }

    /// Reads it back off what is left of a line.
    fn read<'a>(pieces: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let port = pieces.next()?.parse().ok()?;
        let addresses = read_addresses(pieces.next()?);
        // The fingerprint and the name travel together in what is left,
        // the name last since it is the only one that may hold a space.
        let (fingerprint, name) = pieces.next()?.split_once(' ')?;
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        Some(Itself {
            port,
            fingerprint: fingerprint.parse().ok()?,
            addresses,
            name: name.to_string(),
        })
    }
}

/// Writes the addresses a computer answers at as one word.
fn written(addresses: &[Ipv4Addr]) -> String {
    if addresses.is_empty() {
        return NO_ADDRESS.to_string();
    }
    addresses
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Reads them back, keeping whatever can be read.
///
/// An address that cannot be read is one that cannot be tried, and that
/// is the whole of what it costs. Throwing the line away over it would
/// lose a whole computer rather than one of its doors.
fn read_addresses(field: &str) -> Vec<Ipv4Addr> {
    if field == NO_ADDRESS {
        return Vec::new();
    }
    field
        .split(',')
        .filter_map(|address| address.parse().ok())
        .collect()
}

/// What is said on this port.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    /// Who is there, and this is who is asking.
    ///
    /// The asking half is what makes a neighbourhood work both ways. A
    /// computer only ever learns of another by hearing it say where it
    /// is, and until this it only said so when answering: the one that
    /// called learned, the one that was called learned nothing. On any
    /// network where both sides can call out, the two find each other
    /// within a round and nobody notices. On a network where only one
    /// side can, which is what a private tunnel between two machines
    /// looks like when one end holds a single address and no
    /// neighbourhood to sweep, the far computer stayed a stranger for
    /// ever and turned away every session as one.
    ///
    /// Said and not merely implied, because being called tells a
    /// computer an address and nothing else, and an address is not who
    /// somebody is.
    ///
    /// Absent from an older ZyrDesk, which asked without introducing
    /// itself, so it is read as a maybe and never as a promise. Such a
    /// question is still answered, exactly as before.
    Who { asking: Option<Itself> },
    /// This computer is, and this is how to reach it.
    Here(Itself),
    /// This computer is leaving, now.
    ///
    /// Waiting for it to stop answering works and takes ten seconds;
    /// saying so takes one packet and none at all. A machine that
    /// crashes says nothing, which is what the waiting is still there
    /// for.
    Bye { fingerprint: Fingerprint },
}

impl Said {
    fn read(line: &str) -> Option<Self> {
        // Five words and then the rest: the name is last because it is
        // the only one that may hold a space of its own.
        let mut pieces = line.trim().splitn(6, ' ');
        if pieces.next()? != MARK {
            return None;
        }
        if pieces.next()?.parse::<u32>().ok()? != VERSION {
            return None;
        }
        match pieces.next()? {
            "who" => Some(Said::Who {
                asking: Itself::read(&mut pieces),
            }),
            "bye" => Some(Said::Bye {
                fingerprint: pieces.next()?.trim().parse().ok()?,
            }),
            "here" => Some(Said::Here(Itself::read(&mut pieces)?)),
            _ => None,
        }
    }

    fn spoken(&self) -> String {
        match self {
            // An older ZyrDesk reads the words it knows and stops, so the
            // introduction rides along on a question it still understands
            // rather than on a word it would throw away.
            Said::Who { asking: None } => format!("{MARK} {VERSION} who"),
            Said::Who {
                asking: Some(itself),
            } => {
                format!("{MARK} {VERSION} who {}", itself.said())
            }
            Said::Here(itself) => format!("{MARK} {VERSION} here {}", itself.said()),
            Said::Bye { fingerprint } => format!("{MARK} {VERSION} bye {fingerprint}"),
        }
    }
}

/// The calling, for as long as it is held.
pub struct Calling {
    stop: Arc<AtomicBool>,
    /// The same socket the loop listens on, kept to say one last thing.
    saying_goodbye: UdpSocket,
    fingerprint: Fingerprint,
    found: Found,
}

impl Drop for Calling {
    /// Stops answering, and says so.
    ///
    /// The goodbye is the whole difference between a card that goes the
    /// moment somebody quits and one that lingers until the others have
    /// noticed the silence. It is sent to the computers already known,
    /// each at its own address, and to the network at large for whoever
    /// is not on that list yet.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let goodbye = Said::Bye {
            fingerprint: self.fingerprint,
        }
        .spoken();
        for peer in self.found.peers() {
            let _ = self
                .saying_goodbye
                .send_to(goodbye.as_bytes(), SocketAddr::new(peer.address, PORT));
        }
        for card in zyr_proto::machine::addresses() {
            if let Some(everyone) = card.broadcast {
                let _ = self
                    .saying_goodbye
                    .send_to(goodbye.as_bytes(), SocketAddr::from((everyone, PORT)));
            }
        }
    }
}

/// Starts calling out, and answering those who call.
pub fn start(
    name: String,
    fingerprint: Fingerprint,
    found: Found,
    busy: fn() -> bool,
    noticed: Arc<dyn Fn(&str) + Send + Sync>,
) -> std::io::Result<Calling> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT))?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(WAKE))?;

    let saying_goodbye = socket.try_clone()?;
    let stop = Arc::new(AtomicBool::new(false));
    let watching = stop.clone();
    let listing = found.clone();
    std::thread::spawn(move || {
        let mut me = Calls {
            socket,
            name,
            fingerprint,
            found,
            busy,
            noticed,
            called: None,
            swept: None,
            listed: Vec::new(),
            cards: Vec::new(),
            outsider_said: false,
            asked: HashMap::new(),
        };
        while !watching.load(Ordering::Relaxed) {
            me.once();
        }
    });
    Ok(Calling {
        stop,
        saying_goodbye,
        fingerprint,
        found: listing,
    })
}

/// Everything one round of calling needs.
struct Calls {
    socket: UdpSocket,
    name: String,
    fingerprint: Fingerprint,
    found: Found,
    /// Whether this computer carries a session right now.
    busy: fn() -> bool,
    noticed: Arc<dyn Fn(&str) + Send + Sync>,
    /// When this computer last called out, and when it last went through
    /// the network one address at a time.
    called: Option<Instant>,
    swept: Option<Instant>,
    /// Who was on the list at the end of the last round, so that a
    /// computer leaving is written down as plainly as one arriving. A
    /// list that only ever reports arrivals leaves the reader guessing
    /// when something went.
    listed: Vec<(Fingerprint, String)>,
    /// The cards this computer answers on, as of the last round.
    ///
    /// Read once a round rather than once a line said: it is a question
    /// to the system, and a machine being swept one address at a time
    /// answers a great many lines a second. Three seconds is also short
    /// enough that a card plugged in mid-session is named before anyone
    /// notices it was not.
    cards: Vec<Address>,
    /// Whether a call from the Internet was already said to be ignored.
    outsider_said: bool,
    /// When each computer already known was last asked to its face, by
    /// the address it was asked at: its answer says how long the road
    /// there and back takes, which is the delay its card shows. Only
    /// this round's questions: an answer later than a round is no
    /// measure of anything but a road gone bad.
    asked: HashMap<IpAddr, Instant>,
}

impl Calls {
    /// One turn: say what is due, then listen for as long as the socket
    /// is willing to wait.
    fn once(&mut self) {
        let now = Instant::now();
        if self.called.is_none_or(|last| now >= last + ROUND) {
            self.called = Some(now);
            self.cards = zyr_proto::machine::addresses();
            self.call_out(now);
        }
        self.listen();
    }

    /// Asks the networks this computer is on who else is there.
    fn call_out(&mut self, now: Instant) {
        let question = Said::Who {
            asking: Some(self.itself()),
        }
        .spoken();
        let around = self.found.peers();

        // Those already known are asked to their face, every round. It is
        // what keeps the list honest: a broadcast that a box drops would
        // otherwise leave a computer on the screen until it timed out,
        // and one that stopped answering has to fall off it quickly.
        self.asked.clear();
        for address in self.found.to_ask() {
            self.say(&question, SocketAddr::new(address, PORT));
            self.asked.insert(address, Instant::now());
        }
        self.say_who_came_and_went(&around);

        let one_by_one = self.knocks_everywhere(around.is_empty(), now);
        if one_by_one {
            self.swept = Some(now);
        }

        for card in &self.cards {
            if let Some(everyone) = card.broadcast {
                self.say(&question, SocketAddr::from((everyone, PORT)));
            }
            if !one_by_one {
                continue;
            }
            for address in card.neighbourhood(MOST) {
                self.say(&question, SocketAddr::from((address, PORT)));
            }
        }
    }

    /// Whether every address of the networks is to be asked, one at a
    /// time, now.
    ///
    /// Only while nobody has answered: a network that carries a broadcast
    /// never needs it, and one that does not is not worth knocking on
    /// twice a minute forever.
    ///
    /// And never while a session is open. Each address nobody answers at
    /// has the system ask the whole network whose it is, and on Wi-Fi such
    /// a question goes at the lowest speed there is: two hundred and fifty
    /// of them in a row take the air from the picture for a tenth of a
    /// second. A session across the Internet is exactly when no neighbour
    /// is there to stop it.
    fn knocks_everywhere(&self, alone: bool, now: Instant) -> bool {
        alone && !(self.busy)() && self.swept.is_none_or(|last| now >= last + SWEEP)
    }

    /// Writes down what changed on the list, and only that.
    fn say_who_came_and_went(&mut self, around: &[Peer]) {
        let now: Vec<(Fingerprint, String)> = around
            .iter()
            .map(|peer| (peer.fingerprint, peer.name.clone()))
            .collect();
        for (fingerprint, name) in &self.listed {
            if !now.iter().any(|(seen, _)| seen == fingerprint) {
                (self.noticed)(&format!("{name} left the local network"));
            }
        }
        self.listed = now;
    }

    /// Takes in whatever arrived, or comes back when nothing did.
    fn listen(&mut self) {
        let mut room = [0u8; LIMIT];
        let (read, from) = match self.socket.recv_from(&mut room) {
            Ok(heard) => heard,
            // A timeout is the ordinary case: it is how the loop gets to
            // look at the clock. Anything else is worth no more here,
            // since the next turn will try again in half a second.
            Err(_) => return,
        };
        // Being heard here is being trusted, where this computer trusts
        // its network: nobody is heard from beyond it, nor told what this
        // computer is called.
        if !is_on_a_network_of_ours(from.ip(), &self.cards) {
            if !std::mem::replace(&mut self.outsider_said, true) {
                (self.noticed)(&format!(
                    "a call from {}, outside this computer's networks, is ignored, and so is any \
                     other: UDP port {PORT} is open towards the Internet, which nothing here needs",
                    from.ip()
                ));
            }
            return;
        }
        let Ok(line) = std::str::from_utf8(&room[..read]) else {
            return;
        };
        let Some(said) = Said::read(line) else {
            return;
        };
        match said {
            Said::Who { asking } => {
                // Written down before the answer goes back out, so that
                // a computer which cannot call out is still known to the
                // one that can, and by the same rule: whoever says where
                // they are on a network this computer trusts is a
                // neighbour, asking or answering.
                if let Some(asking) = asking {
                    self.note(from, asking, None);
                }
                self.answer(from);
            }
            Said::Here(said) => {
                let round_trip = self.asked.remove(&from.ip()).map(|asked| asked.elapsed());
                self.note(from, said, round_trip);
            }
            Said::Bye { fingerprint } => self.goodbye(fingerprint, from),
        }
    }

    /// Takes a computer off the list, on its own say-so.
    fn goodbye(&mut self, fingerprint: Fingerprint, from: SocketAddr) {
        if let Some(name) = self.found.forget_the_one_at(fingerprint, from.ip()) {
            (self.noticed)(&format!("{name} said goodbye and left the local network"));
            self.listed.retain(|(seen, _)| *seen != fingerprint);
        }
    }

    /// What this computer says about itself, asking or answering.
    fn itself(&self) -> Itself {
        Itself {
            port: TUNNEL_PORT,
            fingerprint: self.fingerprint,
            addresses: self
                .cards
                .iter()
                .map(|card| card.address)
                .take(MOST_OWN)
                .collect(),
            name: self.name.clone(),
        }
    }

    /// Answers whoever asked, to their face and not to the whole network.
    fn answer(&self, asking: SocketAddr) {
        self.say(&Said::Here(self.itself()).spoken(), asking);
    }

    /// Writes down a computer that said where it is, and how long it took
    /// to say it when it was answering a question asked to its face.
    fn note(&self, from: SocketAddr, said: Itself, round_trip: Option<Duration>) {
        // This computer hears its own broadcast: it is not a neighbour.
        if said.fingerprint == self.fingerprint {
            return;
        }
        // Where the line came from leads the list, being the one address
        // proven to reach that computer from here, and everything it
        // named about itself follows. All of them are kept: which one is
        // worth using is found by trying, not by reading.
        let mut addresses = vec![from.ip()];
        for address in said.addresses {
            let address = IpAddr::V4(address);
            if !addresses.contains(&address) {
                addresses.push(address);
            }
        }
        let peer = Peer {
            name: said.name,
            fingerprint: said.fingerprint,
            address: from.ip(),
            addresses,
            port: said.port,
            round_trip,
        };
        let known = crate::named(&peer);
        if self.found.note_heard(peer, Instant::now()) {
            (self.noticed)(&format!("{known} answered a call on the local network"));
        }
    }

    /// Says one thing to one place, and lets a refusal pass.
    ///
    /// A card that has just been unplugged, a broadcast a firewall will
    /// not let out: neither is worth a line, and both would fill the
    /// journal a hundred times a minute if they were.
    fn say(&self, what: &str, to: SocketAddr) {
        let _ = self.socket.send_to(what.as_bytes(), to);
    }
}

/// Where this computer would send its calls, for the journal.
///
/// Written down once at the start: a machine whose only card has no
/// broadcast address, or sits on a network too wide to go through, will
/// never find anybody that way, and nothing else would say so.
pub fn where_calls_go() -> Vec<String> {
    zyr_proto::machine::addresses()
        .into_iter()
        .map(|card| match card.broadcast {
            Some(everyone) => format!(
                "calling on {} through {everyone}, {} addresses to try one by one",
                card.interface,
                card.neighbourhood(MOST).len()
            ),
            None => format!(
                "calling on {} with no broadcast address, {} addresses to try one by one",
                card.interface,
                card.neighbourhood(MOST).len()
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::net::IpAddr;

    fn fingerprint() -> Fingerprint {
        "0829cc7ecb9e9ba53cd36e6f342268ddf3c8ef05a49d1d7944ac6332c89cf237"
            .parse()
            .unwrap()
    }

    /// One computer, on a port the system hands out, so two of them can
    /// talk in one test without fighting over the real one.
    fn computer(name: &str, seed: u8, found: Found) -> Calls {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        Calls {
            socket,
            name: name.to_string(),
            fingerprint: format!("{seed:02x}").repeat(32).parse().unwrap(),
            found,
            busy: || false,
            noticed: Arc::new(|_: &str| {}),
            called: None,
            swept: None,
            listed: Vec::new(),
            cards: Vec::new(),
            outsider_said: false,
            asked: HashMap::new(),
        }
    }

    #[test]
    fn every_address_is_knocked_on_only_while_alone_and_with_no_session_open() {
        let now = Instant::now();
        let mut me = computer("PC-SALON", 1, Found::new());
        assert!(me.knocks_everywhere(true, now));
        assert!(!me.knocks_everywhere(false, now), "a neighbour answered");
        me.busy = || true;
        assert!(!me.knocks_everywhere(true, now), "a picture is passing");
        me.busy = || false;
        me.swept = Some(now);
        assert!(!me.knocks_everywhere(true, now + ROUND));
        assert!(me.knocks_everywhere(true, now + SWEEP));
    }

    #[test]
    fn a_computer_asked_to_its_face_is_timed() {
        // Known already, it is asked directly: its answer says how long
        // the road takes, there and back.
        let list = Found::new();
        let mut asking = computer("PC-PORTABLE", 1, list.clone());
        let mut answering = computer("PC-BUREAU", 2, Found::new());
        let door = answering.socket.local_addr().unwrap();

        asking.say(&Said::Who { asking: None }.spoken(), door);
        asking.asked.insert(door.ip(), Instant::now());
        answering.listen();
        asking.listen();

        let found = list.peers();
        assert_eq!(found.len(), 1, "{found:?}");
        let measured = found[0].round_trip.expect("a round trip");
        assert!(measured < Duration::from_secs(2), "{measured:?}");
        // Taken once: the next answer from there is no answer to it.
        assert!(asking.asked.is_empty());
    }

    #[test]
    fn a_computer_nobody_asked_is_not_timed() {
        // It answered a broadcast, or introduced itself: nothing was
        // asked of it, so nothing measures the road.
        let list = Found::new();
        let mut asking = computer("PC-PORTABLE", 1, list.clone());
        let mut answering = computer("PC-BUREAU", 2, Found::new());
        let door = answering.socket.local_addr().unwrap();

        asking.say(&Said::Who { asking: None }.spoken(), door);
        answering.listen();
        asking.listen();

        assert_eq!(list.peers()[0].round_trip, None);
    }

    #[test]
    fn one_computer_calls_and_the_other_answers() {
        // The whole of it: a question goes out, the other machine answers
        // the one that asked and that one alone, and it ends up in the
        // list with its name and the port of its tunnel.
        let list = Found::new();
        let asking = computer("PC-PORTABLE", 1, list.clone());
        let mut answering = computer("PC de Victor", 2, Found::new());

        let door = answering.socket.local_addr().unwrap();
        asking.say(
            &Said::Who {
                asking: Some(asking.itself()),
            }
            .spoken(),
            door,
        );
        answering.listen();

        let mut asking = asking;
        asking.listen();

        let found = list.peers();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].name, "PC de Victor");
        assert_eq!(found[0].port, TUNNEL_PORT);
        assert_eq!(found[0].address, IpAddr::V4(Ipv4Addr::LOCALHOST));
    }

    #[test]
    fn a_computer_that_is_called_learns_who_called_it() {
        // The fault that cost a whole computer. A machine only knew the
        // ones that had answered it, so only the one calling learnt
        // anything. On a private tunnel between two machines, where only
        // one of the two ends has a neighbourhood to sweep, the other
        // stayed a stranger forever and refused every session as coming
        // from one.
        let heard = Found::new();
        let asking = computer("PC-PORTABLE", 1, Found::new());
        let mut answering = computer("PC de Victor", 2, heard.clone());

        let door = answering.socket.local_addr().unwrap();
        asking.say(
            &Said::Who {
                asking: Some(asking.itself()),
            }
            .spoken(),
            door,
        );
        answering.listen();

        let found = heard.peers();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].name, "PC-PORTABLE");
        assert_eq!(found[0].port, TUNNEL_PORT);
    }

    #[test]
    fn a_question_from_an_older_zyrdesk_is_still_answered() {
        // The word "who" on its own is what the versions before said. It
        // introduces nobody, so it teaches nothing, but it must still
        // get its answer: otherwise an update on one side only would cut
        // discovery off instead of improving it.
        let heard = Found::new();
        let list = Found::new();
        let asking = computer("PC-PORTABLE", 1, list.clone());
        let mut answering = computer("PC de Victor", 2, heard.clone());

        let door = answering.socket.local_addr().unwrap();
        asking.say(&Said::Who { asking: None }.spoken(), door);
        answering.listen();
        assert!(heard.peers().is_empty(), "{:?}", heard.peers());

        let mut asking = asking;
        asking.listen();
        assert_eq!(list.peers().len(), 1, "{:?}", list.peers());
    }

    #[test]
    fn a_computer_never_finds_itself() {
        // A machine receives its own broadcast: without this safeguard it
        // would put itself down in the list of its own neighbours, and
        // the home window would show the computer it is open on.
        let list = Found::new();
        let mut me = computer("PC-BUREAU", 1, list.clone());
        let door = me.socket.local_addr().unwrap();

        me.say(
            &Said::Who {
                asking: Some(me.itself()),
            }
            .spoken(),
            door,
        );
        // The question, then the answer it gave itself.
        me.listen();
        me.listen();

        assert!(list.peers().is_empty(), "{:?}", list.peers());
    }

    #[test]
    fn a_computer_that_says_goodbye_is_off_the_list_at_once() {
        // Without this, a machine that has just been left stays shown in
        // green until the others notice its silence, and they go on
        // offering to connect to it.
        let list = Found::new();
        let mut asking = computer("PC-PORTABLE", 1, list.clone());
        let mut answering = computer("PC de Victor", 2, Found::new());

        let door = answering.socket.local_addr().unwrap();
        asking.say(
            &Said::Who {
                asking: Some(asking.itself()),
            }
            .spoken(),
            door,
        );
        answering.listen();
        asking.listen();
        assert_eq!(list.peers().len(), 1);

        answering.say(
            &Said::Bye {
                fingerprint: answering.fingerprint,
            }
            .spoken(),
            asking.socket.local_addr().unwrap(),
        );
        asking.listen();
        assert!(list.peers().is_empty(), "{:?}", list.peers());
    }

    #[test]
    fn anything_arriving_that_is_not_ours_leaves_no_trace() {
        // This port is open to the network: anything can arrive on it,
        // and none of that must become a computer.
        let list = Found::new();
        let mut listening = computer("PC-BUREAU", 1, list.clone());
        let door = listening.socket.local_addr().unwrap();
        let outside = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();

        for noise in [b"hello".as_slice(), b"zyrdesk 9 who", &[0xff, 0xfe, 0x00]] {
            outside.send_to(noise, door).unwrap();
            listening.listen();
        }
        assert!(list.peers().is_empty());
    }

    #[test]
    fn everything_said_here_survives_the_round_trip() {
        let card = Itself {
            port: TUNNEL_PORT,
            fingerprint: fingerprint(),
            addresses: vec![
                "192.168.1.20".parse().unwrap(),
                "192.168.2.20".parse().unwrap(),
                "10.141.87.37".parse().unwrap(),
            ],
            // A computer's name holds spaces, and it is written last
            // for that reason.
            name: "PC de Victor".to_string(),
        };
        let nowhere = Itself {
            addresses: Vec::new(),
            ..card.clone()
        };
        for said in [
            Said::Who { asking: None },
            Said::Who {
                asking: Some(card.clone()),
            },
            Said::Who {
                asking: Some(nowhere.clone()),
            },
            Said::Here(card),
            Said::Here(nowhere),
            Said::Bye {
                fingerprint: fingerprint(),
            },
        ] {
            let line = said.spoken();
            assert_eq!(Said::read(&line), Some(said), "on « {line} »");
            assert!(line.len() < LIMIT, "« {line} » is too long");
        }
    }

    #[test]
    fn a_line_stays_one_small_datagram_even_on_a_machine_full_of_cards() {
        // Every address named is one more door to try, and the line
        // must fit in a single datagram: a machine full of virtual
        // adapters would have twenty.
        let card = Itself {
            port: TUNNEL_PORT,
            fingerprint: fingerprint(),
            addresses: (0..MOST_OWN)
                .map(|step| Ipv4Addr::new(192, 168, step as u8, 200))
                .collect(),
            name: "A-VERY-LONG-WINDOWS-COMPUTER-NAME".to_string(),
        };
        let line = Said::Here(card.clone()).spoken();
        assert!(line.len() < LIMIT, "« {line} » is {} bytes", line.len());
        assert_eq!(Said::read(&line), Some(Said::Here(card)));
    }

    #[test]
    fn an_address_nobody_can_read_costs_that_address_and_nothing_more() {
        // Throwing the whole line away would lose the computer
        // entirely where only one of its doors is missing.
        assert_eq!(
            read_addresses("192.168.1.20,not-an-address,192.168.2.20"),
            [
                Ipv4Addr::new(192, 168, 1, 20),
                Ipv4Addr::new(192, 168, 2, 20)
            ]
        );
        assert!(read_addresses(NO_ADDRESS).is_empty());
    }

    #[test]
    fn a_computer_says_every_address_it_answers_at() {
        // The fault that made every session open through the same door:
        // the one the answer had arrived through. A machine with four
        // addresses named none of them, and the other end had nothing
        // to try.
        let list = Found::new();
        let mut asking = computer("PC-PORTABLE", 1, list.clone());
        let mut answering = computer("PC de Victor", 2, Found::new());
        answering.cards = ["192.168.1.20", "192.168.2.20"]
            .map(|address| Address {
                interface: "Ethernet".to_string(),
                address: address.parse().unwrap(),
                netmask: Ipv4Addr::new(255, 255, 255, 0),
                broadcast: None,
            })
            .to_vec();

        let door = answering.socket.local_addr().unwrap();
        asking.say(
            &Said::Who {
                asking: Some(asking.itself()),
            }
            .spoken(),
            door,
        );
        answering.listen();
        asking.listen();

        let found = list.peers();
        assert_eq!(found.len(), 1, "{found:?}");
        // The one the answer came from first, then the others.
        assert_eq!(
            found[0].addresses,
            [
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                "192.168.1.20".parse().unwrap(),
                "192.168.2.20".parse().unwrap()
            ]
        );
    }

    #[test]
    fn anything_that_is_not_ours_is_dropped() {
        // This port can receive anything: nothing that was not said by
        // this product must be read as a computer.
        for line in [
            "",
            "hello",
            "zyrdesk",
            "zyrdesk 2",
            "zyrdesk 2 hello",
            "somethingelse 2 who",
            // A version we do not speak: we keep quiet rather than guess.
            // The one before read the list of addresses as a fingerprint,
            // which is exactly the mistake not to make in silence.
            "zyrdesk 1 who",
            "zyrdesk 3 who",
            "zyrdesk 2 here",
            "zyrdesk 2 here 47000",
            "zyrdesk 2 here 47000 192.168.1.20",
            "zyrdesk 2 here 47000 192.168.1.20 not-a-fingerprint PC",
            "zyrdesk 2 here not-a-port 192.168.1.20 0829cc7ecb9e9ba53cd36e6f342268ddf3c8ef05a49d1d7944ac6332c89cf237 PC",
        ] {
            assert_eq!(
                Said::read(line),
                None,
                "« {line} » should have been ignored"
            );
        }
    }

    #[test]
    fn a_computer_without_a_name_is_not_a_computer() {
        // A card without a title cannot be recognised: better to ignore
        // the announcement than to show an empty line to click on.
        let line = format!(
            "{MARK} {VERSION} here {TUNNEL_PORT} {NO_ADDRESS} {} ",
            fingerprint()
        );
        assert_eq!(Said::read(&line), None);
    }
}
