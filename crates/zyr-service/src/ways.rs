//! The ways out this computer holds.
//!
//! A way is one tunnel towards one remote computer, with the local link
//! its player connects to. The service holds it, not the program that
//! asked for it: that is what lets an interface be closed, or crash,
//! without taking the session down with it.
//!
//! A way that nobody uses is a leak. It closes once its player has come
//! and gone, once the process it is tied to is gone, and after a short
//! grace period when no player ever came, since whoever asked for it
//! never came back.
//!
//! Each way also remembers which computer it leads to. That is what an
//! interface opened in the middle of a session reads to name it: it was
//! not there when it started, and nothing else survived.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::task::JoinHandle;
use zyr_control::{Reached, Session, WayId};
use zyr_link::{Access, LinkListener};
use zyr_media::service::ToPlayer;
use zyr_proto::clipboard::Clip;
use zyr_proto::fact::Fact;
use zyr_proto::fingerprint::Fingerprint;
use zyr_proto::log::Log;
use zyr_proto::net::{EVERY_INTERFACE, Leaving, TUNNEL_PORT};
use zyr_proto::paths;
use zyr_proto::session::WantedScreen;
use zyr_system::still_running;
use zyr_transport::relay::{Holding, hold_a_branch};
use zyr_transport::{
    Connection, Identity, Junction, Media, MediaProfile, Road, Sending, TunnelEndpoint,
    first_to_answer,
};
use zyr_tunnel::{Presence, ServiceEnd, Tunnel, aside, nudge, service_channel};

use crate::account::{self, Rendezvous};
use crate::history::History;
use crate::preferences::Remembered;
use crate::said::{self, Said};

/// What this module's lines are filed under.
const TAG: &str = "way";

/// How long after a session opens the far computer is asked for its
/// wallpaper.
const WALLPAPER_AFTER: Duration = Duration::from_secs(2);

/// How long a computer presented by the server gets to answer through
/// one of the addresses named, both sides probing all the while.
const MEETING_PATIENCE: Duration = Duration::from_secs(15);

/// How long a way waits for its player before it is closed.
///
/// It covers everything between the way being opened and the player
/// connecting to its link, the far computer's screen being prepared in
/// between. Cutting the way sooner would close the tunnel under a session
/// that was going to make it; whoever really abandoned an attempt costs
/// an idle tunnel for two minutes, which nothing else is waiting on.
const GRACE: Duration = Duration::from_secs(120);

/// How often the player is told how the tunnel stands.
const TELLING: Duration = Duration::from_secs(1);

/// How often the ways are looked over.
const SWEEP: Duration = Duration::from_secs(2);

/// How often a session looks at what was copied, on either computer.
///
/// A fifth of a second is what the helper takes to notice, so a turn
/// slightly longer than that: between copying on one machine and being
/// able to paste on the other sits half a second at the very worst, which
/// is less than the walk from one keyboard to the next.
const CLIPBOARD_TURN: Duration = Duration::from_millis(250);

/// How to reach a computer.
pub enum Knock {
    /// At these addresses, the one to try first at the front.
    At(Vec<SocketAddr>),
    /// Through the meeting the server arranged: a junction probes what
    /// both sides name, and the transport speaks to the card. Boxed
    /// because a meeting carries everything a session was given, where
    /// the other kind carries a list of addresses.
    Through(Box<Rendezvous>),
}

impl Knock {
    /// The session the server opened, when it did.
    pub fn session(&self) -> Option<String> {
        match self {
            Knock::At(_) => None,
            Knock::Through(meeting) => Some(meeting.session.clone()),
        }
    }
}

/// A task that ends with what holds it.
struct Aborting(JoinHandle<()>);

impl Drop for Aborting {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What a way opened through a meeting stands on: its junction, the
/// card it speaks to, and what keeps feeding the junction.
struct Crossing {
    junction: Junction,
    card: SocketAddr,
    _feeding: Aborting,
    _asking: Aborting,
    /// The branch of relay being opened, until it is: an attempt given
    /// up must not leave one opening behind it.
    _relaying: Option<Aborting>,
}

/// A connection and what it stands on, for one question or for a way.
struct Word {
    endpoint: TunnelEndpoint,
    connection: Connection,
    crossing: Option<Crossing>,
}

/// What one way out is made of. Dropping it closes it.
struct Open {
    tunnel: Tunnel,
    _endpoint: TunnelEndpoint,
    /// The way itself, kept open to speak to the far ZyrDesk rather than
    /// to its engine: everything the engine has no business carrying
    /// travels this way.
    connection: Connection,
    /// The junction under it, when the server arranged the meeting.
    crossing: Option<Crossing>,
    /// What the journal has already been told about this way.
    said: Said,
    /// What this computer reaches outside itself, written down for as
    /// long as the way lasts and dropped with it.
    _outside: crate::outside::Watching,
    /// This computer's Wi-Fi putting the session first, for as long as the
    /// way lasts.
    _wifi: zyr_system::Favouring,
    /// This service going before the computer's other programs, which
    /// every packet of the session crosses.
    _ahead: zyr_system::Ahead,
    /// What this computer does, written down for as long as the way lasts.
    _vitals: Option<crate::vitals::Sampling>,
    /// What tells the player how the tunnel stands, and hears it.
    _telling: Aborting,
}

impl Open {
    /// The road the way takes right now: where its packets go, whether
    /// that is the server's relay, and how long they take to come back.
    fn road(&self) -> Option<Road> {
        match &self.crossing {
            Some(crossing) => crossing.junction.road(crossing.card),
            None => Some(Road {
                through: self.connection.remote_address(),
                relayed: false,
                round_trip: self.connection.round_trip(),
            }),
        }
    }
}

/// Nobody answered in time, said with what was even tried.
///
/// The two cases read very differently to whoever is stuck: a server
/// with a relay that did not carry is a network problem worth looking
/// at, and a server without one is a server that cannot serve this
/// network at all.
fn nobody_answered(host: &str, offered_a_relay: bool) -> Fact {
    let fact = if offered_a_relay {
        Fact::new("reach.nobody_answered")
    } else {
        Fact::new("reach.no_direct_road")
    };
    fact.with("host", host)
        .with("waited", MEETING_PATIENCE.as_secs())
}

/// The far computer refused to open the session, and why.
///
/// Its person saying no, or nobody there answering, comes as a fact of
/// its own and is told as such, with the computer's name; anything else
/// it said is a sentence of its journal, carried as it is.
fn not_opened(host: &str, refused: &str) -> Fact {
    match refused.parse::<Fact>().as_ref().map(Fact::code) {
        Ok("reach.declined") => Fact::new("reach.declined").with("host", host),
        Ok("reach.unanswered") => Fact::new("reach.unanswered").with("host", host),
        _ => Fact::new("reach.not_opened")
            .with("host", host)
            .with("detail", refused),
    }
}

/// Reaching a computer went wrong on this side, before any road was
/// tried: what did is in the journal's words.
fn not_prepared(detail: impl fmt::Display) -> Fact {
    Fact::new("reach.not_prepared").with("detail", detail)
}

/// The computer a way leads to.
///
/// Kept because the service is the only thing that outlives everything:
/// an interface opened after the session started never knew where it
/// was going, and has to be told.
struct Towards {
    /// Address of the remote computer, as the person named it.
    host: String,
    peer: Fingerprint,
    /// The local link the player of this way connects to: from this
    /// computer, the far one only exists there.
    at: String,
}

/// The process a way serves, and since when.
struct Serving {
    process: u32,
    since: Instant,
}

/// One way, and what it is for.
struct Kept<T> {
    thing: T,
    towards: Towards,
    /// Process it serves, once tied to one.
    user: Option<Serving>,
    opened: Instant,
}

/// The ways, and who they are for.
///
/// Nothing here touches the network: it is the bookkeeping alone, so it
/// can be checked without two computers.
struct Register<T> {
    kept: HashMap<WayId, Kept<T>>,
    next: u64,
}

impl<T> Register<T> {
    fn new() -> Self {
        Self {
            kept: HashMap::new(),
            next: 1,
        }
    }

    /// Writes down a way that is now open.
    fn settle(&mut self, towards: Towards, thing: T) -> WayId {
        let way = WayId(self.next);
        self.next += 1;
        self.kept.insert(
            way,
            Kept {
                thing,
                towards,
                user: None,
                opened: Instant::now(),
            },
        );
        way
    }

    /// What a way stands on, for as long as it stands.
    fn thing(&self, way: WayId) -> Option<&T> {
        self.kept.get(&way).map(|kept| &kept.thing)
    }

    /// Ties a way to the process using it.
    fn hold(&mut self, way: WayId, process: u32) -> bool {
        match self.kept.get_mut(&way) {
            Some(kept) => {
                kept.user = Some(Serving {
                    process,
                    since: Instant::now(),
                });
                true
            }
            None => false,
        }
    }

    /// Takes a way out of the register, handing back what has to be
    /// dropped, with the session it served and for how long, if it served
    /// one. Dropping it here would mean closing a tunnel while holding
    /// the lock every other way is waiting on.
    fn release(&mut self, way: WayId) -> Option<(T, Option<(Towards, Duration)>)> {
        let kept = self.kept.remove(&way)?;
        let served = kept
            .user
            .map(|serving| (kept.towards, serving.since.elapsed()));
        Some((kept.thing, served))
    }

    /// Ways with nothing left to serve: the process they were tied to is
    /// gone, or no player came to them in time.
    ///
    /// A player that came and went ends its way by itself, its link
    /// closing ending the tunnel.
    fn finished(
        &self,
        alive: impl Fn(u32) -> bool,
        connected: impl Fn(&T) -> bool,
        now: Instant,
    ) -> Vec<WayId> {
        self.kept
            .iter()
            .filter(|(_, kept)| {
                kept.user
                    .as_ref()
                    .is_some_and(|serving| !alive(serving.process))
                    || (!connected(&kept.thing) && now.duration_since(kept.opened) > GRACE)
            })
            .map(|(way, _)| *way)
            .collect()
    }

    /// The sessions being served, oldest way first, each with the road
    /// it takes as `road` reads it.
    ///
    /// A way nobody has claimed yet is left out: it is an attempt under
    /// way, watched by whoever started it, and gone on its own if they
    /// never come back. Announcing it as a session would put a picture
    /// on screen where there is none.
    fn held(&self, now: Instant, road: impl Fn(&T) -> Option<Road>) -> Vec<Session> {
        let mut sessions: Vec<Session> = self
            .kept
            .iter()
            .filter_map(|(way, kept)| {
                let serving = kept.user.as_ref()?;
                let road = road(&kept.thing);
                Some(Session {
                    way: *way,
                    towards: kept.towards.host.clone(),
                    peer: kept.towards.peer,
                    process: serving.process,
                    at: kept.towards.at.clone(),
                    since: now.duration_since(serving.since),
                    via: road
                        .map(|road| road.through.to_string())
                        .unwrap_or_default(),
                    relayed: road.is_some_and(|road| road.relayed),
                    round_trip_ms: road.map_or(0, |road| road.round_trip.as_millis() as u64),
                })
            })
            .collect();
        // The register is a map, and its order changes on its own. A
        // list that reshuffles between two questions would redraw the
        // interface for nothing.
        sessions.sort_by_key(|session| session.way);
        sessions
    }

    fn count(&self) -> usize {
        self.kept.len()
    }
}

/// The ways out, as the service holds them.
#[derive(Clone)]
pub struct Ways {
    register: Arc<Mutex<Register<Open>>>,
    alive: fn(u32) -> bool,
    /// What the person asked of this computer, for the two network
    /// switches a way opens under.
    remembered: Remembered,
    /// Where the sessions served are written down as they end.
    history: History,
    log: Log,
}

impl Ways {
    pub fn new(log: Log, remembered: Remembered, history: History) -> Self {
        let log = log.about(TAG);
        Self {
            register: Arc::new(Mutex::new(Register::new())),
            alive: still_running,
            remembered,
            history,
            log,
        }
    }

    /// Opens a way to a remote computer, and keeps it.
    ///
    /// `host` is the computer as the person named it, kept on the way for
    /// whoever asks about it later; `knock` is how to reach it.
    pub async fn open(
        &self,
        host: &str,
        peer: Fingerprint,
        media: MediaProfile,
        knock: Knock,
    ) -> Result<Reached, Fact> {
        // Written down before anything is tried. What the person sees of
        // a failure is a sentence in a window they will have closed by
        // the time anyone looks; the trace is what remains, and it is
        // worth as much as the attempt itself.
        self.log.write(&self.opening(host, peer, &knock)?);

        let identity =
            Arc::new(Identity::load_or_create(&paths::identity_dir()).map_err(not_prepared)?);

        let reached = self
            .dig(knock, host, peer, media, identity)
            .await
            .inspect_err(|e| self.log.write(&format!("no way to {host}: {e}")))?;
        self.bring_back_the_wallpaper(reached.way, peer);
        Ok(reached)
    }

    /// Asks the far computer for a thumbnail of its wallpaper once its
    /// session has settled, and keeps it for its card. Asked of every
    /// session, so the card follows a wallpaper that changed.
    fn bring_back_the_wallpaper(&self, way: WayId, peer: Fingerprint) {
        let ways = self.clone();
        tokio::spawn(async move {
            // A moment after the session opened, not during: its first
            // pictures go first, and a session closed at once still
            // brings the wallpaper back.
            tokio::time::sleep(WALLPAPER_AFTER).await;
            let Ok(connection) = ways.connection_of(way) else {
                return;
            };
            match aside::ask_for_the_wallpaper(&connection).await {
                Ok(picture) => {
                    let kept =
                        crate::wallpapers::keep(&paths::far_wallpapers(), peer, picture.as_deref());
                    ways.log.write(&match (kept, picture) {
                        (Err(e), _) => format!("way {way}: its wallpaper could not be kept: {e}"),
                        (Ok(()), Some(bytes)) => {
                            format!("way {way}: its wallpaper kept, {} bytes", bytes.len())
                        }
                        (Ok(()), None) => format!("way {way}: it shows no wallpaper"),
                    });
                }
                Err(e) => ways
                    .log
                    .write(&format!("way {way}: its wallpaper was not given: {e}")),
            }
        });
    }

    /// Opens a connection to a computer for one question, and no more.
    ///
    /// A way is a session's worth of machinery: an engine brought up on
    /// the far computer, a local link for the player, and a register
    /// entry that outlives the window which asked. None of that is wanted
    /// for a single question, so the connection is opened, asked, and
    /// dropped, and the far computer is left as it was found.
    ///
    /// The word comes back with what it stands on, because that has to
    /// outlive it: an endpoint dropped on its own takes the socket
    /// underneath, and a junction dropped takes its paths.
    async fn a_word_with(&self, host: &str, peer: Fingerprint, knock: Knock) -> Result<Word, Fact> {
        self.log.write(&self.opening(host, peer, &knock)?);
        let identity =
            Arc::new(Identity::load_or_create(&paths::identity_dir()).map_err(not_prepared)?);
        let word = self
            .reach(knock, host, peer, MediaProfile::default(), identity)
            .await?;
        self.log.write(&format!(
            "a word with {}, for one question",
            word.connection.remote_address()
        ));
        Ok(word)
    }

    /// Fetches another computer's journal, and what it has measured of
    /// its own access to the Internet, both over the one connection
    /// this costs: two questions asked of a computer already reached,
    /// rather than two attempts at reaching it, on a road where an
    /// attempt does not always land.
    ///
    /// Asked of a computer nobody is watching, most of the time, which is
    /// exactly when it is wanted: what is being looked for is usually the
    /// reason nobody can watch it. What it reaches answers a question the
    /// journal alone cannot: whether that machine, and not the road to
    /// it, is the one that went quiet. Best-effort, and never the reason
    /// the journal itself is refused: a computer old enough to answer
    /// the first question and not the second still hands over what it
    /// can.
    pub async fn ask_a_computer_for_its_journal(
        &self,
        host: &str,
        peer: Fingerprint,
        knock: Knock,
        sift: &str,
    ) -> Result<(String, Option<String>), Fact> {
        let word = self.a_word_with(host, peer, knock).await?;
        let text = aside::ask_for_the_journal(&word.connection, sift)
            .await
            .map_err(|e| {
                Fact::new("far.journal_refused")
                    .with("host", host)
                    .with("detail", e)
            })?;
        self.log.write(&format!(
            "{host} handed its journal over, {} characters",
            text.len()
        ));
        let reach = match aside::ask_for_the_reach_log(&word.connection).await {
            Ok(reach) => {
                self.log.write(&format!(
                    "{host} handed over what it reaches, {} characters",
                    reach.len()
                ));
                Some(reach)
            }
            Err(e) => {
                self.log
                    .write(&format!("{host} did not hand over what it reaches: {e}"));
                None
            }
        };
        Ok((text, reach))
    }

    /// Asks another computer to empty its journal.
    ///
    /// The other half of reading one: a fault is found by emptying both
    /// journals, doing the thing that goes wrong, and reading both, and
    /// emptying only one of the two leaves the walk to the other machine
    /// exactly where it was.
    pub async fn ask_a_computer_to_empty_its_journal(
        &self,
        host: &str,
        peer: Fingerprint,
        knock: Knock,
    ) -> Result<(), Fact> {
        let word = self.a_word_with(host, peer, knock).await?;
        aside::ask_to_empty_the_journal(&word.connection)
            .await
            .map_err(|e| {
                Fact::new("far.journal_not_emptied")
                    .with("host", host)
                    .with("detail", e)
            })?;
        self.log.write(&format!("{host} emptied its journal"));
        Ok(())
    }

    /// The line that opens an attempt in the journal, or the refusal
    /// when there is nowhere to knock.
    fn opening(&self, host: &str, peer: Fingerprint, knock: &Knock) -> Result<String, Fact> {
        Ok(match knock {
            Knock::At(candidates) => match candidates[..] {
                [] => return Err(Fact::new("reach.no_address").with("host", host)),
                [only] => format!("opening a way to {host} at {only}, expecting {peer}"),
                _ => format!(
                    "opening a way to {host} ({peer}), racing {} addresses: {}",
                    candidates.len(),
                    candidates
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            },
            Knock::Through(meeting) => format!(
                "opening a way to {host} ({peer}) through session {}, probing what both sides name",
                meeting.session
            ),
        })
    }

    /// Reaches the computer, one way or the other.
    async fn reach(
        &self,
        knock: Knock,
        host: &str,
        peer: Fingerprint,
        media: MediaProfile,
        identity: Arc<Identity>,
    ) -> Result<Word, Fact> {
        let meeting = match knock {
            Knock::Through(meeting) => *meeting,
            Knock::At(candidates) => {
                let endpoint = TunnelEndpoint::client(
                    &identity,
                    peer,
                    media,
                    SocketAddr::new(EVERY_INTERFACE, 0),
                )
                .map_err(not_prepared)?;
                if let Some(room) = endpoint.room() {
                    let (how, line) = zyr_transport::room_said(&room);
                    said::into_the_journal(&self.log)(how, &line);
                }
                let (connection, took, through) = race(&endpoint, &candidates, zyr_system::leaving)
                    .await
                    .map_err(|e| {
                        Fact::new("reach.port_silent")
                            .with("host", host)
                            .with("port", TUNNEL_PORT)
                            .with("detail", e)
                    })?;
                if candidates.len() > 1 {
                    self.log
                        .write(&format!("{through} answered first, after {took} ms"));
                }
                return Ok(Word {
                    endpoint,
                    connection,
                    crossing: None,
                });
            }
        };

        // A junction of its own, on a socket of its own: the addresses
        // the far computer will see this one at belong to that socket,
        // and no other will carry the tunnel.
        let say = said::into_the_journal(&self.log);
        let marking = self.remembered.wire().marking;
        let junction = Junction::bind(
            SocketAddr::new(EVERY_INTERFACE, 0),
            identity.clone(),
            say.clone(),
            Arc::new(zyr_system::leaving),
            marking,
        )
        .map_err(not_prepared)?;
        let card = junction.expect(peer, &meeting.session);
        junction.add_candidates(card, meeting.known.iter().copied());
        let port = junction.local_address().map_err(not_prepared)?.port();
        meeting.say_candidates(account::where_this_computer_answers(port));
        let Rendezvous {
            session,
            candidates: mut named,
            mirror,
            relay,
            account,
            ..
        } = meeting;
        let feeding = Aborting(tokio::spawn({
            let junction = junction.clone();
            async move {
                while let Some(batch) = named.recv().await {
                    junction.add_candidates(card, batch);
                }
            }
        }));
        // The mirror is asked from this socket too, and what it answers
        // is one more address the far computer may try.
        let asking = Aborting(tokio::spawn({
            let junction = junction.clone();
            let session = session.clone();
            async move {
                if let Some(mirror) = mirror
                    && let Some(seen) = junction.ask_the_mirror(mirror).await
                {
                    account.say_candidates(&session, vec![seen]);
                }
            }
        }));
        // One live shape for this way: the tunnel and the branch of
        // relay carry the same session, and are sized on the same thing.
        let carried: Media = media.into();
        // The branch of relay opens beside them, and the connection
        // below does not wait for it: whichever road answers first
        // carries the session.
        let relaying = relay.map(|relay| {
            Aborting(tokio::spawn(hold_a_branch(
                Holding {
                    relay: relay.address,
                    fingerprint: relay.fingerprint,
                    pass: relay.pass.to_bytes(),
                    identity: identity.clone(),
                    junction: junction.clone(),
                    card,
                    session: session.clone(),
                    // This computer is the one watching, and what its
                    // branch carries is a hand on a keyboard.
                    sending: Sending::Inputs,
                    media: carried.clone(),
                    marking,
                },
                say,
            )))
        });

        let offered_a_relay = relaying.is_some();
        let endpoint =
            TunnelEndpoint::client_at(&identity, peer, carried, &junction).map_err(not_prepared)?;
        let started = Instant::now();
        let connection = tokio::time::timeout(MEETING_PATIENCE, endpoint.connect(card))
            .await
            .map_err(|_| nobody_answered(host, offered_a_relay))?
            .map_err(|e| {
                Fact::new("reach.silent")
                    .with("host", host)
                    .with("detail", e)
            })?;
        self.log.write(&match junction.road(card) {
            Some(road) => format!(
                "{host} answered through {}{} after {} ms, round trip {} ms",
                road.through,
                if road.relayed { " (the relay)" } else { "" },
                started.elapsed().as_millis(),
                road.round_trip.as_millis()
            ),
            None => format!("{host} answered after {} ms", started.elapsed().as_millis()),
        });
        Ok(Word {
            endpoint,
            connection,
            crossing: Some(Crossing {
                junction,
                card,
                _feeding: feeding,
                _asking: asking,
                _relaying: relaying,
            }),
        })
    }

    /// Everything between the far computer being reached and the way
    /// being written down.
    async fn dig(
        &self,
        knock: Knock,
        host: &str,
        peer: Fingerprint,
        media: MediaProfile,
        identity: Arc<Identity>,
    ) -> Result<Reached, Fact> {
        let Word {
            endpoint,
            connection,
            crossing,
        } = self.reach(knock, host, peer, media, identity).await?;

        // The first real exchange, and the moment authorisation is
        // proven: a connection succeeds before the other computer has
        // judged our certificate, so nothing may be announced as
        // established until this answers. It is answered once the far
        // engine is up.
        aside::ask_to_open(&connection, media)
            .await
            .map_err(|e| not_opened(host, &e.to_string()))?;

        // Who may connect: the system, and whoever is signed in at this
        // computer, exactly who may already drive sessions through the
        // service's own channel.
        let player = LinkListener::create(Access::SystemAndInteractive)
            .map_err(|e| not_prepared(format!("the player's link could not be made: {e}")))?;
        let link = player.name().to_string();
        let (side, service) = service_channel();
        let tunnel = Tunnel::client(connection.clone(), player, side, Some(self.log.clone()));

        // Where the road starts, so the journal has something to compare
        // the rest of the session against: an address that answered
        // quickly can still be routed the long way round a minute later,
        // and the only trace of it was a number in a window.
        let opened_at = connection.round_trip();
        let road = crossing
            .as_ref()
            .map(|crossing| (crossing.junction.clone(), crossing.card));
        let telling = Aborting(tokio::spawn(tell_the_player(
            service,
            tunnel.presence(),
            connection.clone(),
            road,
            host.to_string(),
            self.log.clone(),
        )));
        let vitals = crate::vitals::sample_session(
            &self.log,
            crossing.as_ref().map(|crossing| crossing.junction.clone()),
            connection.remote_address(),
        );
        let way = self.register.lock().expect("register of ways").settle(
            Towards {
                host: host.to_string(),
                peer,
                at: link.clone(),
            },
            Open {
                tunnel,
                _endpoint: endpoint,
                connection,
                crossing,
                said: Said::from(opened_at),
                _outside: crate::outside::watch(&self.log),
                _wifi: zyr_system::favour_latency(&self.log),
                _ahead: zyr_system::put_ahead(&self.log),
                _vitals: vitals,
                _telling: telling,
            },
        );
        self.log.write(&format!(
            "way {way} open towards {host}, its player expected on {link}, round trip {} ms",
            opened_at.as_millis()
        ));

        Ok(Reached { way, link })
    }

    /// The connection a way stands on.
    ///
    /// Taken out from under the lock before anything waits on the
    /// network, because every other way is queueing behind it.
    fn connection_of(&self, way: WayId) -> Result<Connection, Fact> {
        self.register
            .lock()
            .expect("register of ways")
            .thing(way)
            .map(|open| open.connection.clone())
            .ok_or_else(|| Fact::new("way.gone").with("way", way))
    }

    /// Asks the far computer to press Ctrl+Alt+Del on itself.
    pub async fn ask_for_the_secure_attention(&self, way: WayId) -> Result<(), Fact> {
        let connection = self.connection_of(way)?;
        aside::ask_for_the_secure_attention(&connection)
            .await
            .map_err(|e| Fact::new("far.sas_failed").with("detail", e))?;
        self.log.write(&format!("way {way} asked for Ctrl+Alt+Del"));
        Ok(())
    }

    /// Asks the far computer to silence its own speakers for the length
    /// of the session, or to let them play again.
    pub async fn ask_to_hush(&self, way: WayId, quiet: bool) -> Result<(), Fact> {
        let connection = self.connection_of(way)?;
        aside::ask_to_hush(&connection, quiet)
            .await
            .map_err(|e| Fact::new("far.hush_failed").with("detail", e))?;
        self.log.write(&format!(
            "way {way} asked the far computer's speakers to {}",
            if quiet { "be silent" } else { "play again" }
        ));
        Ok(())
    }

    /// Asks the far computer to wake its virtual screen for a picture
    /// like that one, or, with nothing asked for, to put it back to sleep.
    ///
    /// Asked at the opening of a session and answered before the picture
    /// is opened: the far engine films that screen, and it only films one
    /// that is already there. Asked again with nothing at the end, so the
    /// screen does not outlive the session that wanted it.
    pub async fn ask_for_a_screen(
        &self,
        way: WayId,
        wanted: Option<WantedScreen>,
    ) -> Result<Option<(u32, u32)>, Fact> {
        let connection = self.connection_of(way)?;
        let showing = aside::ask_for_a_screen(&connection, wanted)
            .await
            .map_err(|e| Fact::new("far.screen_failed").with("detail", e))?;
        self.log.write(&match wanted {
            Some(screen) => {
                format!("way {way} asked the far computer to wake its virtual screen for {screen}")
            }
            None => format!("way {way} asked the far computer to keep its own screen"),
        });
        if let Some((wide, high)) = showing {
            self.log.write(&format!(
                "way {way}: the far computer is showing {wide}x{high}"
            ));
        }
        Ok(showing)
    }

    /// Asks the far computer what shape its pointer has right now.
    ///
    /// The one question of this whole file asked several times a second,
    /// and the only one whose answer is written down nowhere: a shape is
    /// worth nothing a moment after it was read, and a journal carrying
    /// it would carry nothing else. A way that has gone answers a plain
    /// refusal, which whoever asked reads as « stop asking » rather than
    /// as a fault.
    pub async fn ask_what_shape_its_pointer_has(
        &self,
        way: WayId,
    ) -> Result<zyr_proto::session::Pointer, Fact> {
        let connection = self.connection_of(way)?;
        aside::ask_for_the_pointer(&connection)
            .await
            .map_err(|e| Fact::new("far.pointer_failed").with("detail", e))
    }

    /// Asks the far computer which screens it is showing on.
    ///
    /// A machine with two screens plugged in serves one of them, and the
    /// list is what the session's menu offers to choose from. Nothing
    /// said back is « it has not said ».
    pub async fn ask_what_screens_it_has(&self, way: WayId) -> Result<String, Fact> {
        let connection = self.connection_of(way)?;
        let listed = aside::ask_what_screens_it_has(&connection)
            .await
            .map_err(|e| Fact::new("far.screens_failed").with("detail", e))?;
        self.log.write(&format!(
            "way {way}: the far computer is showing on {}",
            if listed.is_empty() {
                "screens it has not named".to_string()
            } else {
                listed.lines().collect::<Vec<_>>().join("; ")
            }
        ));
        Ok(listed)
    }

    /// Asks the far computer to serve its picture from that screen.
    ///
    /// Its engine changes screen where it stands, so this may be asked
    /// at any moment of a session.
    pub async fn ask_to_film_this_screen(
        &self,
        way: WayId,
        id: Option<String>,
    ) -> Result<(), Fact> {
        let connection = self.connection_of(way)?;
        let named = id.clone();
        aside::ask_to_film_this_screen(&connection, id)
            .await
            .map_err(|e| Fact::new("far.film_failed").with("detail", e))?;
        self.log.write(&format!(
            "way {way}: the far computer serves from {}",
            named.as_deref().unwrap_or("its main screen")
        ));
        Ok(())
    }

    /// Asks the far computer to put its lock screen up.
    ///
    /// This is what stands in for Windows+L, which cannot travel: Windows
    /// keeps that one where no program can reach it, at both ends of a
    /// session.
    pub async fn ask_to_lock(&self, way: WayId) -> Result<(), Fact> {
        let connection = self.connection_of(way)?;
        aside::ask_to_lock(&connection)
            .await
            .map_err(|e| Fact::new("far.lock_failed").with("detail", e))?;
        self.log
            .write(&format!("way {way} asked the far computer to lock itself"));
        Ok(())
    }

    pub fn hold(&self, way: WayId, process: u32) -> bool {
        let held = self
            .register
            .lock()
            .expect("register of ways")
            .hold(way, process);
        if held {
            self.log
                .write(&format!("way {way} now serves process {process}"));
        }
        held
    }

    pub fn release(&self, way: WayId) -> bool {
        let closed = self.register.lock().expect("register of ways").release(way);
        let Some((open, served)) = closed else {
            return false;
        };
        if let Some((towards, lasted)) = served {
            self.history.ended(true, towards.peer, towards.host, lasted);
        }
        // Everything the way carried, said once and at the only moment
        // it can still be read: what it holds goes with it.
        self.log.write(&format!(
            "way {way} closed, {}",
            said::carried(&open.tunnel.reading(), &open.connection.carrying())
        ));
        true
    }

    pub fn count(&self) -> usize {
        self.register.lock().expect("register of ways").count()
    }

    /// Whether that way still stands.
    pub fn still_open(&self, way: WayId) -> bool {
        self.register
            .lock()
            .expect("register of ways")
            .thing(way)
            .is_some()
    }

    /// The sessions this computer is holding towards others.
    pub fn held(&self) -> Vec<Session> {
        self.register
            .lock()
            .expect("register of ways")
            .held(Instant::now(), Open::road)
    }

    /// Keeps the two clipboards in step, on every way this computer holds
    /// open, for as long as the service runs.
    ///
    /// Only this side asks. The channel inside the tunnel is asked on by
    /// whoever opened the way and answered by whoever took it, and that
    /// is enough for something that goes both ways: one message hands
    /// over what was copied here and brings back what was copied there.
    ///
    /// What both ends last agreed on is remembered per way, and it is
    /// what makes this cost almost nothing: a clipboard changes a few
    /// times an hour, so nearly every turn is one stamp going out and one
    /// word coming back. It is also what stops what somebody copied from
    /// bouncing between two machines, since a thing put on a clipboard
    /// reads back with the very stamp it arrived under.
    ///
    /// Nothing at all happens while the switch is off, and nothing while
    /// no way is open: this computer's clipboard is then never read, and
    /// no helper is started to read it.
    pub async fn keep_the_clipboards_in_step(self) {
        let mut shared: HashMap<WayId, Option<zyr_proto::clipboard::Stamp>> = HashMap::new();
        // The ways whose last turn did not go, so that what went wrong is
        // written once and not four times a second. A far computer of an
        // older build refuses every one of these turns, and a journal
        // with four such lines a second in it has nothing else in it.
        let mut stuck: HashSet<WayId> = HashSet::new();
        loop {
            tokio::time::sleep(CLIPBOARD_TURN).await;
            let open = self.the_open_ways();
            shared.retain(|way, _| open.iter().any(|(open, _)| open == way));
            stuck.retain(|way| open.iter().any(|(open, _)| open == way));
            if open.is_empty() || !self.remembered.read().preferred.shared_clipboard {
                continue;
            }
            // Read once for all the ways, since there is one clipboard on
            // this computer however many sessions it holds.
            let here = crate::clipboard::what_this_computer_has(&self.log);
            for (way, connection) in open {
                let seen = shared.get(&way).copied().flatten();
                let pushing = here.clone().filter(|clip| Some(clip.stamp()) != seen);
                let agreed = pushing.as_ref().map(Clip::stamp).or(seen);
                let went = match aside::ask_about_the_clipboard(&connection, pushing, seen).await {
                    // Left out of what is agreed when it could not be put
                    // on, so the next turn asks for it again: a clipboard
                    // held by another program for a moment is the
                    // ordinary case and not a fault.
                    Ok(Some(theirs)) => {
                        let stamp = theirs.stamp();
                        crate::clipboard::give_it(&theirs, &self.log).map(|()| {
                            shared.insert(way, Some(stamp));
                        })
                    }
                    Ok(None) => {
                        shared.insert(way, agreed);
                        Ok(())
                    }
                    Err(e) => Err(e.to_string()),
                };
                // Said in the journal and nowhere else, and the turn
                // after tries again. A way that has gone is closed by the
                // watch beside this one, and until it is, there is
                // nothing here worth stopping a session over.
                match went {
                    Ok(()) => {
                        if stuck.remove(&way) {
                            self.log
                                .write(&format!("way {way}: the clipboard is shared again"));
                        }
                    }
                    Err(refused) => {
                        if stuck.insert(way) {
                            self.log.write(&format!(
                                "way {way}: the clipboard is not being shared: {refused}"
                            ));
                        }
                    }
                }
            }
        }
    }

    /// Carries the bytes of copied files, a piece at a time, on every way
    /// this computer holds open.
    ///
    /// Beside the clipboard above rather than inside it, because the two
    /// have nothing like the same pace. The clipboard is a stamp four
    /// times a second for ever; this is nothing at all until somebody
    /// pastes, and then as fast as the link will carry it until the last
    /// byte is there.
    ///
    /// One piece is in flight at a time in each direction, which is the
    /// whole of what keeps a file from eating the picture it travels
    /// beside: nothing is ever asked for before the last piece arrived,
    /// so a file can never hold more of the link than one piece, whatever
    /// it weighs.
    ///
    /// Nothing is asked at all while no file is in play. A paste on this
    /// computer is one reason to ask; files copied here that the far
    /// computer might paste are the other, and that one has to be asked
    /// about, since a far end that pastes can only say so in an answer
    /// and answers only come to questions.
    pub async fn carry_the_pieces(self) {
        // What each far computer is still waiting for, which is what it
        // said at the end of the last turn.
        let mut owed: HashMap<WayId, aside::Wanted> = HashMap::new();
        // Which way last handed a piece over, since one copy comes from
        // one computer and the others would only refuse.
        let mut gave: Option<WayId> = None;
        // The ways whose last turn did not go, so that a far computer of
        // an older build is one line and not four a second.
        let mut stuck: HashSet<WayId> = HashSet::new();
        loop {
            let mut open = self.the_open_ways();
            owed.retain(|way, _| open.iter().any(|(open, _)| open == way));
            stuck.retain(|way| open.iter().any(|(open, _)| open == way));
            if open.is_empty() || !self.remembered.read().preferred.shared_clipboard {
                tokio::time::sleep(CLIPBOARD_TURN).await;
                continue;
            }
            // Read once and weighed twice, here and at each way below:
            // the two used to say different things, and a knock let
            // through by the first was turned away by the second.
            let may_be_wanted = crate::clipboard::files_may_be_wanted_here();
            let mut asking = crate::clipboard::what_a_paste_here_wants(&self.log);
            if asking.is_none() && owed.is_empty() && !may_be_wanted {
                tokio::time::sleep(CLIPBOARD_TURN).await;
                continue;
            }
            if let Some(gave) = gave
                && let Some(at) = open.iter().position(|(way, _)| *way == gave)
            {
                open.swap(0, at);
            }

            let mut moved = false;
            for (way, connection) in open {
                // A piece that cannot be read costs that ask and not the
                // session: the file was moved, or this clipboard has gone
                // on to something else, and the far end stops asking of
                // its own accord.
                let giving = match owed.remove(&way).map(crate::clipboard::a_piece_of) {
                    Some(Ok(piece)) => Some(piece),
                    Some(Err(refused)) => {
                        self.log
                            .write(&format!("way {way}: nothing was handed over: {refused}"));
                        None
                    }
                    None => None,
                };
                // Nothing to ask and nothing to hand over is still worth
                // a knock while files copied here may be wanted: that
                // knock is the only moment a far end that is pasting them
                // gets to say so, since it may only speak in an answer.
                if asking.is_none() && giving.is_none() && !may_be_wanted {
                    continue;
                }
                let handed = giving.is_some();
                match aside::ask_for_pieces(&connection, asking, giving).await {
                    Ok((given, wanted)) => {
                        moved |= handed;
                        if stuck.remove(&way) {
                            self.log
                                .write(&format!("way {way}: files are crossing again"));
                        }
                        if let Some(wanted) = wanted {
                            owed.insert(way, wanted);
                        }
                        if let Some(given) = given {
                            asking = None;
                            gave = Some(way);
                            moved = true;
                            if let Err(refused) = crate::transfer::take(&given, &self.log) {
                                self.log
                                    .write(&format!("way {way}: the paste here stops: {refused}"));
                            }
                        }
                    }
                    // Said in the journal and nowhere else, and the turn
                    // after tries again. A way that has gone is closed by
                    // the watch beside this one.
                    Err(e) => {
                        if stuck.insert(way) {
                            self.log
                                .write(&format!("way {way}: files are not crossing: {e}"));
                        }
                    }
                }
            }
            // Straight on to the next piece while any are moving, and
            // back to looking about four times a second when none are.
            if !moved {
                tokio::time::sleep(CLIPBOARD_TURN).await;
            }
        }
    }

    /// The ways open right now, each with the connection to speak on.
    ///
    /// Taken and let go of in one move, so that nothing waiting on the
    /// far computer is waiting under the register's lock as well.
    fn the_open_ways(&self) -> Vec<(WayId, Connection)> {
        let register = self.register.lock().expect("register of ways");
        register
            .kept
            .iter()
            .map(|(way, kept)| (*way, kept.thing.connection.clone()))
            .collect()
    }

    /// Closes the ways with nothing left to serve, for as long as the
    /// service runs.
    pub async fn keep_tidy(self) {
        loop {
            tokio::time::sleep(SWEEP).await;
            for way in self.how_the_ways_are_doing() {
                self.release(way);
            }
            let finished = self.register.lock().expect("register of ways").finished(
                self.alive,
                |open| open.tunnel.connected(),
                Instant::now(),
            );
            for way in finished {
                self.log
                    .write(&format!("way {way} has nothing left to serve"));
                self.release(way);
            }
        }
    }

    /// Says out loud when a way stops carrying what it is handed, when
    /// the road it takes changes length, and when its tunnel has stopped
    /// altogether. What is worth saying, and when, is decided in
    /// [`crate::said`], which the door uses too.
    ///
    /// Gives back the ways whose tunnel has stopped. Nothing here waits
    /// on a tunnel, unlike the door: a pump that dies used to leave a
    /// way that carried nothing and said nothing, and the session died
    /// several seconds later at the far end, of a silence.
    ///
    /// The lines are worked out under the lock and written outside it:
    /// every other way queues behind that lock, and nothing waiting on
    /// it has any business waiting on a file as well.
    fn how_the_ways_are_doing(&self) -> Vec<WayId> {
        let mut lines = Vec::new();
        let mut stopped = Vec::new();
        {
            let mut register = self.register.lock().expect("register of ways");
            for (way, kept) in register.kept.iter_mut() {
                let named = format!("way {way} towards {}", kept.towards.host);
                let reading = kept.thing.tunnel.reading();
                let path = kept.thing.connection.carrying();
                lines.extend(kept.thing.said.what_changed(&named, &reading, &path));
                if let Some(crossing) = &kept.thing.crossing
                    && crossing.junction.recovered(crossing.card)
                {
                    match nudge(&kept.thing.connection) {
                        Ok(()) => lines.push(format!(
                            "{named}: the road came back after being quiet, nudging the \
                             connection so it does not wait out its own retry timer"
                        )),
                        Err(e) => lines.push(format!(
                            "{named}: the road came back after being quiet, but the connection \
                             could not be nudged: {e}"
                        )),
                    }
                }
                if let Some(outcome) = kept.thing.tunnel.stopped() {
                    lines.push(match outcome {
                        Ok(()) => format!("{named}: the tunnel stopped"),
                        Err(e) => format!("{named}: the tunnel stopped, {e}"),
                    });
                    stopped.push(*way);
                }
            }
        }
        for line in lines {
            self.log.write(&line);
        }
        stopped
    }
}

/// Tells the player how the tunnel stands, once a second while it is
/// there, and hears what it says to the service, for as long as the way
/// lasts.
///
/// The road the tunnel takes is the junction's to say when the server
/// arranged the meeting, and the connection's own otherwise.
async fn tell_the_player(
    mut service: ServiceEnd,
    player: Presence,
    connection: Connection,
    road: Option<(Junction, SocketAddr)>,
    host: String,
    log: Log,
) {
    let mut every = tokio::time::interval(TELLING);
    // Once a second at most, even after a stall: what the player missed
    // meanwhile is stale, and is not worth a burst.
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // What the player says that the service has no use for is written
    // once: it could say it as fast as its link carries.
    let mut already_written = false;
    loop {
        tokio::select! {
            _ = every.tick() => {
                // Only while it is there: what the service says before it
                // connects would reach it late and stale.
                if !player.here() {
                    continue;
                }
                let (round_trip, relayed) = road
                    .as_ref()
                    .and_then(|(junction, card)| junction.road(*card))
                    .map_or((connection.round_trip(), false), |road| {
                        (road.round_trip, road.relayed)
                    });
                let told = ToPlayer::Tunnel {
                    rtt_us: u32::try_from(round_trip.as_micros()).unwrap_or(u32::MAX),
                    relayed,
                };
                if service.to_link.try_send(told.encode()).is_err() {
                    log.debug(&format!(
                        "way towards {host}: the player was not told how the tunnel stands, it \
                         is not reading what the service says"
                    ));
                }
            }
            said = service.from_link.recv() => match said {
                Some(said) if !already_written => {
                    already_written = true;
                    log.write(&format!(
                        "way towards {host}: the player said something the service has no use \
                         for ({} bytes), and what else it says of the kind goes unwritten",
                        said.len()
                    ));
                }
                Some(_) => {}
                None => return,
            },
        }
    }
}

/// The start a straight road has on a detour, when a computer is tried
/// at several of its addresses.
///
/// Long enough for any computer on this network to have answered by its
/// real card, a Wi-Fi one just woken included; short enough that one
/// only reachable by a VPN is still reached in a moment.
const HEAD_START: Duration = Duration::from_millis(400);

/// Opens towards every address at once and keeps whichever answers
/// first, dropping the rest, the addresses a VPN leads to leaving a
/// little later than the others.
///
/// A computer on the same desk often has several addresses, and they are
/// not worth the same at all. Two of them answer within a millisecond of
/// each other, one by the cable and one by a VPN laid over it, and the
/// session kept whichever won that toss, for as long as it lasted: every
/// packet of the picture then went through something that wraps it up a
/// second time.
async fn race(
    endpoint: &TunnelEndpoint,
    candidates: &[SocketAddr],
    leaving: impl Fn(IpAddr) -> Leaving,
) -> Result<(Connection, u128, SocketAddr), String> {
    let started = Instant::now();
    let mut refused = Vec::new();
    let delays = delays(candidates, leaving);
    let won = first_to_answer(
        candidates.iter().copied(),
        |address| {
            let towards = endpoint.clone();
            let delay = delays.get(&address).copied().unwrap_or_default();
            async move {
                tokio::time::sleep(delay).await;
                towards.connect(address).await
            }
        },
        |address, e| refused.push(format!("{address}: {e}")),
    )
    .await;
    match won {
        Some((address, connection)) => Ok((connection, started.elapsed().as_millis(), address)),
        None => Err(refused.join("; ")),
    }
}

/// How long each address waits before it is tried: nothing for the
/// straightest there are, [`HEAD_START`] for the others.
fn delays(
    candidates: &[SocketAddr],
    leaving: impl Fn(IpAddr) -> Leaving,
) -> HashMap<SocketAddr, Duration> {
    let roads: Vec<(SocketAddr, Leaving)> = candidates
        .iter()
        .map(|address| (*address, leaving(address.ip())))
        .collect();
    let straightest = roads.iter().map(|(_, leaving)| *leaving).min();
    roads
        .into_iter()
        .map(|(address, leaving)| {
            let delay = if Some(leaving) == straightest {
                Duration::ZERO
            } else {
                HEAD_START
            };
            (address, delay)
        })
        .collect()
}

/// Where the tunnel has to knock to reach a computer named by its
/// address: every way there worth trying, the one that was asked for
/// first.
///
/// First because it is the one somebody named, or the one the product
/// wrote down, and a race whose entrants all answer should be won by the
/// expected one. A name can lead to several addresses, and nothing says
/// which of them answers: all of them are tried. The others come from what that computer answered on: a
/// machine with two cards answers on both, and only trying tells which
/// one is the cable and which is a detour. Only the port is ours to add.
pub fn where_to_knock(host: &str, also: &[IpAddr]) -> Result<Vec<SocketAddr>, Fact> {
    let mut ways = resolve(host)?;
    for address in also {
        let candidate = SocketAddr::new(*address, TUNNEL_PORT);
        if !ways.contains(&candidate) {
            ways.push(candidate);
        }
    }
    Ok(ways)
}

fn resolve(host: &str) -> Result<Vec<SocketAddr>, Fact> {
    use std::net::ToSocketAddrs;
    let unknown = |detail: &dyn fmt::Display| {
        Fact::new("reach.unknown_address")
            .with("host", host)
            .with("detail", detail)
    };
    let mut ways = Vec::new();
    for address in format!("{host}:{TUNNEL_PORT}")
        .to_socket_addrs()
        .map_err(|e| unknown(&e))?
    {
        if !ways.contains(&address) {
            ways.push(address);
        }
    }
    if ways.is_empty() {
        return Err(unknown(&"the name leads to no address"));
    }
    Ok(ways)
}

#[cfg(test)]
mod tests {
    use super::*;

    use zyr_transport::Marking;

    #[test]
    fn a_person_saying_no_is_told_as_such_and_anything_else_as_the_far_computer_said_it() {
        let refused = not_opened("PC-SALON", &Fact::new("reach.declined").to_string());
        assert_eq!(refused.code(), "reach.declined");
        assert_eq!(refused.value("host"), Some("PC-SALON"));
        let refused = not_opened("PC-SALON", &Fact::new("reach.unanswered").to_string());
        assert_eq!(refused.code(), "reach.unanswered");
        let refused = not_opened("PC-SALON", "the engine went before its link was made");
        assert_eq!(refused.code(), "reach.not_opened");
        assert_eq!(
            refused.value("detail"),
            Some("the engine went before its link was made")
        );
    }

    #[test]
    fn a_computer_reached_by_a_cable_and_by_a_vpn_is_tried_by_the_cable_first() {
        let cable: SocketAddr = "192.168.1.5:47000".parse().unwrap();
        let vpn: SocketAddr = "10.0.0.5:47000".parse().unwrap();
        let leaving = |to: IpAddr| {
            if to == vpn.ip() {
                Leaving::Tunnel
            } else {
                Leaving::Card
            }
        };
        let both = delays(&[vpn, cable], leaving);
        assert_eq!(both[&cable], Duration::ZERO);
        assert_eq!(both[&vpn], HEAD_START);
        // The only road there is waits for nothing.
        assert_eq!(delays(&[vpn], leaving)[&vpn], Duration::ZERO);
    }

    fn register() -> Register<&'static str> {
        Register::new()
    }

    /// The register knows nothing of roads: what stands on a way is a
    /// word here.
    fn no_road(_: &&'static str) -> Option<Road> {
        None
    }

    fn peer() -> Fingerprint {
        "0829cc7ecb9e9ba53cd36e6f342268ddf3c8ef05a49d1d7944ac6332c89cf237"
            .parse()
            .unwrap()
    }

    fn towards(host: &str) -> Towards {
        Towards {
            host: host.to_string(),
            peer: peer(),
            at: r"\\.\pipe\ZyrDesk-link-8fKq2Lr0aZ3x9Wm1".to_string(),
        }
    }

    /// Whether a player came to a way, which the register knows nothing
    /// of either: what stands on a way is a word here.
    fn nobody_came(_: &&'static str) -> bool {
        false
    }

    fn somebody_came(_: &&'static str) -> bool {
        true
    }

    #[test]
    fn a_closed_way_is_gone_and_the_next_one_is_another() {
        let mut register = register();
        let way = register.settle(towards("192.168.1.20"), "session");
        assert_eq!(
            register.release(way).map(|(thing, _)| thing),
            Some("session")
        );
        let next = register.settle(towards("192.168.1.20"), "session");
        assert_ne!(next, way);
    }

    #[test]
    fn only_a_way_that_served_a_session_says_so_as_it_closes() {
        let mut register = register();
        let tried = register.settle(towards("192.168.1.20"), "session");
        assert!(matches!(register.release(tried), Some((_, None))));
        let served = register.settle(towards("192.168.1.21"), "session");
        register.hold(served, 11248);
        let (_, said) = register.release(served).unwrap();
        assert_eq!(
            said.map(|(towards, _)| towards.host).as_deref(),
            Some("192.168.1.21")
        );
    }

    #[test]
    fn releasing_a_way_twice_is_not_an_error() {
        let mut register = register();
        let way = register.settle(towards("192.168.1.20"), "session");
        assert!(register.release(way).is_some());
        assert!(register.release(way).is_none());
    }

    #[test]
    fn a_way_whose_process_is_gone_is_finished() {
        let mut register = register();
        let way = register.settle(towards("192.168.1.20"), "session");
        assert!(register.hold(way, 4242));

        let now = Instant::now();
        assert!(register.finished(|_| true, somebody_came, now).is_empty());
        assert_eq!(register.finished(|_| false, somebody_came, now), vec![way]);
    }

    #[test]
    fn a_way_no_player_came_to_is_finished_after_the_grace_period() {
        let mut register = register();
        let way = register.settle(towards("192.168.1.20"), "session");
        let now = Instant::now();
        assert!(register.finished(|_| true, nobody_came, now).is_empty());
        // Whoever asked for it never came back to use it, held or not.
        let later = now + GRACE + Duration::from_secs(1);
        assert_eq!(register.finished(|_| true, nobody_came, later), vec![way]);
        register.hold(way, 4242);
        assert_eq!(register.finished(|_| true, nobody_came, later), vec![way]);
    }

    #[test]
    fn a_way_its_player_came_to_is_not_swept_for_being_old() {
        let mut register = register();
        let way = register.settle(towards("192.168.1.20"), "session");
        // A long session is the normal case, not an abandoned one: it
        // ends when its player goes, held or not.
        let much_later = Instant::now() + GRACE * 100;
        assert!(
            register
                .finished(|_| true, somebody_came, much_later)
                .is_empty()
        );
        register.hold(way, 4242);
        assert!(
            register
                .finished(|_| true, somebody_came, much_later)
                .is_empty()
        );
    }

    #[test]
    fn holding_a_way_that_is_gone_says_so() {
        let mut register = register();
        assert!(!register.hold(WayId(7), 4242));
    }

    #[test]
    fn only_a_way_that_serves_a_process_counts_as_a_session() {
        let mut register = register();
        let way = register.settle(towards("192.168.1.20"), "session");

        // Opened, not yet claimed: an attempt under way, not a picture
        // on screen.
        assert!(register.held(Instant::now(), no_road).is_empty());

        register.hold(way, 4242);
        let held = register.held(Instant::now(), no_road);
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].way, way);
        assert_eq!(held[0].towards, "192.168.1.20");
        // And it says where its player connects.
        assert_eq!(held[0].at, towards("192.168.1.20").at);

        register.release(way);
        assert!(register.held(Instant::now(), no_road).is_empty());
    }

    #[test]
    fn a_session_says_how_long_the_picture_has_been_up() {
        let mut register = register();
        let way = register.settle(towards("192.168.1.20"), "session");
        // The session is as old as the picture, not as old as the
        // tunnel.
        register.hold(way, 4242);

        let held = register.held(Instant::now() + Duration::from_secs(600), no_road);
        assert!(held[0].since >= Duration::from_secs(600), "{:?}", held[0]);
    }

    #[test]
    fn the_sessions_come_back_in_the_same_order_every_time() {
        let mut register = register();
        for _ in 0..8 {
            let way = register.settle(towards("192.168.1.20"), "session");
            register.hold(way, 4242);
        }
        // Ordered by the register itself, since what reads it redraws
        // only when the list actually changed.
        let ways: Vec<WayId> = register
            .held(Instant::now(), no_road)
            .into_iter()
            .map(|session| session.way)
            .collect();
        let mut sorted = ways.clone();
        sorted.sort();
        assert_eq!(ways, sorted);
    }

    /// A computer presented by the server is reached through a junction
    /// of its own, at its card, by probing what was named: here the far
    /// computer's real address, as the local network would have named
    /// it, with nothing coming from the server.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_computer_presented_by_the_server_is_reached_through_its_card() {
        let folder = std::env::temp_dir().join(format!(
            "zyrdeskd-ways-{}",
            zyr_proto::random::alphanumeric_string(8)
        ));
        let log = Log::open(&folder.join("service.log")).unwrap();
        let far_identity = Arc::new(Identity::generate().unwrap());
        let near_identity = Arc::new(Identity::generate().unwrap());
        let near = near_identity.fingerprint();

        // The far computer: its door on a junction, expecting this one.
        let far = Junction::bind(
            "127.0.0.1:0".parse().unwrap(),
            far_identity.clone(),
            Arc::new(|_, _: &str| {}),
            Arc::new(zyr_system::leaving),
            Marking::Ecn,
        )
        .unwrap();
        far.expect(near_identity.fingerprint(), "s1");
        let far_end = TunnelEndpoint::host_at(
            &far_identity,
            near_identity.fingerprint(),
            MediaProfile::default(),
            &far,
        )
        .unwrap();
        let accepting = tokio::spawn(async move { far_end.accept().await });

        let (_naming, candidates) = tokio::sync::mpsc::unbounded_channel();
        let meeting = Rendezvous {
            session: "s1".to_string(),
            peer: far_identity.fingerprint(),
            name: "PC".to_string(),
            candidates,
            known: vec![far.local_address().unwrap()],
            mirror: None,
            relay: None,
            account: crate::account::Account::at(folder.join("account.conf"), log.clone()),
        };
        let history = History::at(folder.join("session-history.txt"), log.clone());
        let ways = Ways::new(
            log,
            Remembered::at(folder.join("preferences.conf")),
            history,
        );
        let word = ways
            .reach(
                Knock::Through(Box::new(meeting)),
                "PC",
                far_identity.fingerprint(),
                MediaProfile::default(),
                near_identity,
            )
            .await
            .unwrap();
        let accepted = tokio::time::timeout(Duration::from_secs(5), accepting)
            .await
            .expect("the PC never saw the connection coming")
            .unwrap()
            .unwrap();

        // Both ends speak to cards, and the junction knows the road.
        let crossing = word.crossing.as_ref().unwrap();
        assert_eq!(word.connection.remote_address(), crossing.card);
        assert_eq!(
            crossing.junction.road(crossing.card).unwrap().through,
            far.local_address().unwrap()
        );
        assert_eq!(
            accepted.remote_address(),
            zyr_transport::card_of(near, "s1")
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_count_follows_what_is_open() {
        let mut register = register();
        assert_eq!(register.count(), 0);
        let way = register.settle(towards("192.168.1.20"), "session");
        assert_eq!(register.count(), 1);
        register.release(way);
        assert_eq!(register.count(), 0);
    }
}
