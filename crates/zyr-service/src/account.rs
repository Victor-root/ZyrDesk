//! The link of this computer to an account, held for as long as the
//! service runs.
//!
//! Without a link there is nothing here: no server is known, no
//! connection goes out, and whoever asks is told there is none. With
//! one, the live channel is kept open and what it says is kept for the
//! desk and the door; and two things go through it that nothing else
//! could carry. Whether this computer accepts remote access, which the
//! other computers of the account read as a green dot. And the meeting
//! of two computers that cannot see each other: the server presents them
//! to one another with a signed ticket, the one gone towards lets the
//! other in on the strength of it, and each says where it may be
//! reached.
//!
//! A computer of the account is met through the server whenever a
//! meeting can be had, on the same network or across the world: the
//! meeting hands the junction every address this machine already knew
//! of it, every one the far computer names, and a relay, where an
//! address alone gives one road and no way back. Only a computer of no
//! account, or one whose server cannot be reached, is knocked on at its
//! address.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::task::JoinHandle;
use zyr_account::{
    AttachError, Credentials, Event, Link, Live, Registering, Rest, Snapshot, Start, Trust,
    Untrusted,
};
use zyr_broker::live::{FromDevice, FromServer, Relay};
use zyr_broker::rest::{Access, ContactStatus, Permission, ShareRequest};
use zyr_broker::ticket::CLOCK_SKEW;
use zyr_broker::{Code, Grant, Refusal, Verifier, now};
use zyr_control::{Holdup, WayId};
use zyr_proto::fact::Fact;
use zyr_proto::fingerprint::Fingerprint;
use zyr_proto::log::Log;
use zyr_proto::net::TUNNEL_PORT;
use zyr_proto::rights::Rights;
use zyr_transport::relay::{Holding, hold_a_branch};
use zyr_transport::{Identity, Sending};

use crate::machine::{Door, Hosting};
use crate::preferences::Remembered;
use crate::said;
use crate::ways::Ways;

/// What this module's lines are filed under.
const TAG: &str = "account";

/// What the road to a computer of the account starts with.
const ROAD: &str = "account:";

/// How long the server gets to answer a session asked of it.
const RENDEZVOUS_PATIENCE: Duration = Duration::from_secs(10);

/// How often what this computer says of itself is compared with what
/// the server was last told, and the ways opened by a meeting looked
/// over.
const TICK: Duration = Duration::from_secs(1);

/// The road to that device of the account, as a card carries it.
pub fn road_to(device: &str) -> String {
    format!("{ROAD}{device}")
}

/// The device a road names, when it is one of the account's.
pub fn device_of_road(host: &str) -> Option<&str> {
    host.strip_prefix(ROAD)
}

/// Why attaching did not happen.
#[derive(Debug)]
pub enum Attaching {
    /// The server presented a key nobody vouches for, and nothing was
    /// pinned: here it is, for the person to compare and confirm.
    Unpinned(Fingerprint),
    Refused(Fact),
}

/// Two computers presented to each other by the server: what the one
/// going knows of the other, and where it keeps learning from.
pub struct Rendezvous {
    pub session: String,
    pub peer: Fingerprint,
    /// What the far computer is called, for the journal.
    pub name: String,
    /// Where the far computer says it may be reached, batch by batch,
    /// as it finds out.
    pub candidates: mpsc::UnboundedReceiver<Vec<SocketAddr>>,
    /// Where this computer already knows it: what the local network saw.
    pub known: Vec<SocketAddr>,
    /// The server's mirror, to learn this computer's own address as seen
    /// from outside.
    pub mirror: Option<SocketAddr>,
    /// The server's relay and the pass into it, when it has one: the
    /// road that carries the session while no direct one answers.
    pub relay: Option<Relay>,
    pub(crate) account: Account,
}

impl Rendezvous {
    /// Tells the far computer, through the server, where this one may
    /// be reached.
    pub fn say_candidates(&self, candidates: Vec<SocketAddr>) {
        self.account.say_candidates(&self.session, candidates);
    }
}

impl std::fmt::Debug for Rendezvous {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rendezvous")
            .field("session", &self.session)
            .field("peer", &self.peer)
            .field("name", &self.name)
            .field("known", &self.known)
            .field("mirror", &self.mirror)
            .finish_non_exhaustive()
    }
}

/// Where a session waits for its meeting: the other computer, and the
/// addresses it will name.
type Matched = (Start, mpsc::UnboundedReceiver<Vec<SocketAddr>>);

/// This computer holds no link to an account.
fn not_attached() -> Fact {
    Fact::new("account.not_attached")
}

/// What a share says a contact may do, in the product's words.
///
/// A permission this half does not know grants nothing here either.
pub fn rights_of(permissions: &[Permission]) -> Rights {
    Rights {
        keyboard: permissions.contains(&Permission::Keyboard),
        mouse: permissions.contains(&Permission::Mouse),
        unattended: permissions.contains(&Permission::Unattended),
    }
}

/// The other way round. Seeing the computer and hearing it come with
/// any share: they are what lending a computer is.
fn permissions_of(rights: Rights) -> Vec<Permission> {
    let mut permissions = vec![Permission::Connect, Permission::Audio];
    for (allowed, permission) in [
        (rights.keyboard, Permission::Keyboard),
        (rights.mouse, Permission::Mouse),
        (rights.unattended, Permission::Unattended),
    ] {
        if allowed {
            permissions.push(permission);
        }
    }
    permissions
}

/// The link, as the service holds it.
#[derive(Clone)]
pub struct Account(Arc<Inner>);

struct Inner {
    /// Where the link is kept on disk.
    path: PathBuf,
    log: Log,
    /// What only exists once the service runs.
    started: Mutex<Option<Started>>,
    /// The link and its channel, when there is one.
    held: Mutex<Option<Held>>,
    /// The computers a ticket let in, each until the ticket expires, and
    /// under what: as the account's own, or under a share.
    admitted: Mutex<Vec<(Fingerprint, u64, Grant)>>,
    /// Woken whenever the admissions change, so the door reads them at
    /// once rather than at its next turn.
    changed: Notify,
    /// Sessions asked of the server and not yet matched, by the device
    /// gone towards.
    asked: Mutex<HashMap<String, oneshot::Sender<Result<Matched, Code>>>>,
    /// Sessions matched, waiting for where the far computer may be
    /// reached.
    expecting: Mutex<HashMap<String, mpsc::UnboundedSender<Vec<SocketAddr>>>>,
    /// Sessions this computer is gone towards in, and the card the door
    /// expects the far computer at for each.
    hosted: Mutex<HashMap<String, SocketAddr>>,
    /// The ways a meeting opened, and the session each stands for: the
    /// server is told when one closes.
    roads: Mutex<Vec<(WayId, String)>>,
}

struct Started {
    runtime: Handle,
    identity: Arc<Identity>,
    hosting: Hosting,
    remembered: Remembered,
    ways: Ways,
    door: Door,
}

struct Held {
    link: Link,
    live: Live,
    verifier: Verifier,
    following: JoinHandle<()>,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.following.abort();
    }
}

impl Account {
    /// The link kept at that path, not yet read: nothing runs until
    /// `start`.
    pub fn at(path: PathBuf, log: Log) -> Self {
        Account(Arc::new(Inner {
            path,
            log: log.about(TAG),
            started: Mutex::new(None),
            held: Mutex::new(None),
            admitted: Mutex::new(Vec::new()),
            changed: Notify::new(),
            asked: Mutex::new(HashMap::new()),
            expecting: Mutex::new(HashMap::new()),
            hosted: Mutex::new(HashMap::new()),
            roads: Mutex::new(Vec::new()),
        }))
    }

    /// Reads the link, and opens its channel when there is one.
    ///
    /// What this computer says of itself to the server is read from
    /// `hosting` and `remembered`; the ways opened by a meeting are
    /// watched in `ways`, so the server learns when one closes; and a
    /// computer the server presents is expected at the `door`.
    pub fn start(
        &self,
        runtime: &Handle,
        identity: Arc<Identity>,
        hosting: Hosting,
        remembered: Remembered,
        ways: Ways,
        door: Door,
    ) {
        let inner = &self.0;
        *inner.started.lock().expect("account") = Some(Started {
            runtime: runtime.clone(),
            identity,
            hosting,
            remembered,
            ways,
            door,
        });
        match Link::read(&inner.path) {
            Ok(None) => inner
                .log
                .write("no account link: this computer knows no server"),
            Ok(Some(link)) => self.open(link),
            Err(e) => inner.log.write(&format!("account link left aside: {e}")),
        }
    }

    /// Opens the channel of that link, and follows it.
    fn open(&self, link: Link) {
        let inner = &self.0;
        let started = inner.started.lock().expect("account");
        let Some(started) = started.as_ref() else {
            return;
        };
        let log = inner.log.clone();
        // The channel registers with the runtime as it opens, so it has
        // to be opened from inside it.
        let _guard = started.runtime.enter();
        // Held closed while the channel is opened and its follower
        // started: the follower reads what is held, and must not find
        // nothing there for the first thing the server says.
        let mut held = inner.held.lock().expect("account link");
        let (live, events) = Live::open(
            link.clone(),
            started.identity.clone(),
            Arc::new(move |line: &str| log.write(line)),
        );
        let following = started.runtime.spawn(follow(self.clone(), events));
        inner.log.write(&format!(
            "account link with {} as {}, this computer is device {} there",
            link.server, link.username, link.device
        ));
        *held = Some(Held {
            verifier: Verifier::new(link.signing_key),
            link,
            live,
            following,
        });
    }

    /// The link, as it stands, or nothing.
    pub fn standing(&self) -> Option<zyr_control::Account> {
        let held = self.0.held.lock().expect("account link");
        let held = held.as_ref()?;
        let snapshot = held.live.snapshot();
        Some(zyr_control::Account {
            server: held.link.server.clone(),
            name: snapshot
                .server
                .as_ref()
                .map_or_else(|| held.link.name.clone(), |server| server.name.clone()),
            username: held.link.username.clone(),
            device: held.link.device.clone(),
            connected: snapshot.connected,
            trouble: snapshot.trouble,
        })
    }

    /// What the server has said of the account, or nothing without a
    /// link.
    pub fn snapshot(&self) -> Option<Snapshot> {
        let held = self.0.held.lock().expect("account link");
        held.as_ref().map(|held| held.live.snapshot())
    }

    /// The devices of the account, this computer marked among them.
    pub fn devices(&self) -> Vec<zyr_control::Device> {
        let held = self.0.held.lock().expect("account link");
        let Some(held) = held.as_ref() else {
            return Vec::new();
        };
        held.live
            .snapshot()
            .devices
            .iter()
            .map(|device| zyr_control::Device {
                id: device.id.clone(),
                name: device.name.clone(),
                fingerprint: device.fingerprint,
                online: device.online,
                access: device.access,
                this: device.id == held.link.device,
                last_seen: device.last_seen,
            })
            .collect()
    }

    /// The device of the account that computer is, when the server can
    /// present it this instant.
    ///
    /// What decides is not « does this computer have an account » but
    /// « can a meeting be had right now ». A meeting is worth having
    /// even for a computer this machine already sees on its own network:
    /// it hands the junction those very addresses to probe first, plus
    /// the ones the far computer names, plus a relay, where the
    /// addresses alone give one road, no way to change it, and no way
    /// back when it stops carrying. Without a meeting to be had, those
    /// addresses are the only road, and they are the road it takes.
    pub fn met_through_the_server(&self, peer: Fingerprint) -> Option<String> {
        let held = self.0.held.lock().expect("account link");
        let snapshot = held.as_ref()?.live.snapshot();
        if !snapshot.connected {
            return None;
        }
        let device = snapshot
            .devices
            .iter()
            .chain(snapshot.shares.iter().map(|share| &share.device))
            .find(|known| known.fingerprint == peer)?;
        (device.online && device.access == Access::Ready).then(|| device.id.clone())
    }

    /// The computers a ticket let in, and still lets in.
    pub fn admitted(&self) -> Vec<Fingerprint> {
        self.still_admitted()
            .iter()
            .map(|(device, _, _)| *device)
            .collect()
    }

    /// Under what a ticket let that computer in, while it still does.
    pub fn admitted_under(&self, device: Fingerprint) -> Option<Grant> {
        self.still_admitted()
            .into_iter()
            .find(|(known, _, _)| *known == device)
            .map(|(_, _, grant)| grant)
    }

    /// The admissions whose ticket still lives, read with the same
    /// tolerance the ticket was: two honest clocks may differ, and the
    /// door must not close before the ticket does.
    fn still_admitted(&self) -> Vec<(Fingerprint, u64, Grant)> {
        let mut admitted = self.0.admitted.lock().expect("admitted by ticket");
        let moment = now();
        admitted.retain(|(_, until, _)| *until + CLOCK_SKEW.as_secs() >= moment);
        admitted.clone()
    }

    /// Whether the account, as this computer last heard of it, no longer
    /// has that computer among its own: it was revoked, from here or from
    /// another.
    ///
    /// A server out of reach revokes nobody: what was last heard stands.
    /// Nor does a computer that left its account, which knows of no other.
    pub fn was_revoked(&self, device: Fingerprint) -> bool {
        self.snapshot().is_some_and(|snapshot| {
            snapshot.server.is_some()
                && !snapshot
                    .devices
                    .iter()
                    .any(|known| known.fingerprint == device)
        })
    }

    /// To whom this computer is lent under that share, and what they may
    /// do here, for as long as the share stands.
    pub fn lent_under(&self, share: &str) -> Option<(String, Rights)> {
        let snapshot = self.snapshot()?;
        snapshot
            .shares
            .iter()
            .find(|known| known.id == share)
            .map(|known| (known.with.clone(), rights_of(&known.permissions)))
    }

    /// Waits for the admissions to change.
    pub async fn admissions_changed(&self) {
        self.0.changed.notified().await;
    }

    /// Attaches this computer to an account, and keeps the link.
    pub async fn attach(&self, asked: zyr_control::Attach) -> Result<(), Attaching> {
        let inner = &self.0;
        if inner.held.lock().expect("account link").is_some() {
            return Err(Attaching::Refused(Fact::new("account.already_attached")));
        }
        let identity = {
            let started = inner.started.lock().expect("account");
            started.as_ref().map(|started| started.identity.clone())
        };
        let Some(identity) = identity else {
            return Err(Attaching::Refused(Fact::new("account.not_ready")));
        };
        let trust = match asked.pin {
            Some(pin) => Trust::Pinned(pin),
            None => Trust::PublicOnly,
        };
        let credentials = Credentials {
            username: asked.username,
            password: asked.password,
            register: asked.register.map(|registering| Registering {
                email: registering.email,
                invitation: registering.invitation,
            }),
        };
        let name = match asked.name.trim() {
            "" => zyr_proto::machine::name(),
            named => named.to_string(),
        };
        let link =
            match zyr_account::attach(&asked.server, trust, &identity, &credentials, &name).await {
                Ok(link) => link,
                Err(AttachError::Untrusted(Untrusted::Unpinned { presented })) => {
                    inner.log.write(&format!(
                        "the server at {} presents a key nobody vouches for ({presented}), the \
                     person is asked",
                        asked.server
                    ));
                    return Err(Attaching::Unpinned(presented));
                }
                Err(e) => {
                    inner
                        .log
                        .write(&format!("attaching to {} refused: {e}", asked.server));
                    return Err(Attaching::Refused(e.fact()));
                }
            };
        link.write(&inner.path).map_err(|e| {
            Attaching::Refused(Fact::new("account.link_not_written").with("detail", e))
        })?;
        inner.log.write(&format!(
            "this computer is attached to {} as {} under the name « {name} »",
            link.server, link.username
        ));
        self.open(link);
        Ok(())
    }

    /// Takes this computer off its account.
    ///
    /// The link goes first, here, and the server is told last and only
    /// tried: a server that cannot be reached is no reason to stay
    /// attached, and the token dies with the file whatever it says.
    pub async fn detach(&self) -> Result<(), Fact> {
        let inner = &self.0;
        let (server, pin, token, device) = {
            let held = inner.held.lock().expect("account link");
            let held = held.as_ref().ok_or_else(not_attached)?;
            (
                held.link.server.clone(),
                held.link.pin,
                held.link.token.clone(),
                held.link.device.clone(),
            )
        };
        Link::remove(&inner.path)
            .map_err(|e| Fact::new("account.link_not_erased").with("detail", e))?;
        self.let_go();
        inner
            .log
            .write("this computer is detached from its account");
        let told = match Rest::new(&server, pin.map_or(Trust::PublicOnly, Trust::Pinned)) {
            Ok(rest) => rest
                .revoke_device(&token, &device)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        inner.log.write(&match told {
            Ok(()) => format!("and revoked at {server}"),
            Err(e) => format!("but {server} could not be told: {e}"),
        });
        Ok(())
    }

    /// Renames a device of the account, at the server.
    pub async fn rename(&self, device: &str, name: &str) -> Result<(), Fact> {
        let (rest, token, _) = self.door()?;
        rest.rename_device(&token, device, name)
            .await
            .map_err(|e| e.fact())?;
        self.0.log.write(&format!(
            "device {device} of the account renamed « {name} »"
        ));
        Ok(())
    }

    /// Revokes a device of the account. This one is detached instead:
    /// the server would say so a moment later anyway, and the link is
    /// better gone at once.
    pub async fn revoke(&self, device: &str) -> Result<(), Fact> {
        let (rest, token, me) = self.door()?;
        if device == me {
            return self.detach().await;
        }
        rest.revoke_device(&token, device)
            .await
            .map_err(|e| e.fact())?;
        self.0
            .log
            .write(&format!("device {device} revoked from the account"));
        Ok(())
    }

    /// The contacts of the account, and the requests either way.
    pub fn contacts(&self) -> Vec<zyr_control::Contact> {
        let Some(snapshot) = self.snapshot() else {
            return Vec::new();
        };
        snapshot
            .contacts
            .into_iter()
            .map(|contact| zyr_control::Contact {
                id: contact.id,
                username: contact.username,
                accepted: contact.status == ContactStatus::Accepted,
                asked_by_me: contact.asked_by_me,
                online: contact.online,
            })
            .collect()
    }

    /// What the account lends its contacts: the shares that name one of
    /// its own computers, the others being lent to it.
    pub fn lent(&self) -> Vec<zyr_control::Lent> {
        let Some(snapshot) = self.snapshot() else {
            return Vec::new();
        };
        snapshot
            .shares
            .iter()
            .filter(|share| {
                snapshot
                    .devices
                    .iter()
                    .any(|device| device.id == share.device.id)
            })
            .map(|share| zyr_control::Lent {
                share: share.id.clone(),
                device: share.device.id.clone(),
                with: share.with.clone(),
                rights: rights_of(&share.permissions),
            })
            .collect()
    }

    /// Asks someone to become a contact.
    pub async fn invite(&self, username: &str) -> Result<(), Fact> {
        let (rest, token, _) = self.door()?;
        let contact = rest
            .ask_contact(&token, username)
            .await
            .map_err(|e| e.fact())?;
        self.0
            .log
            .write(&format!("{username} asked to become a contact"));
        self.learn(&FromServer::ContactRequested { contact });
        Ok(())
    }

    /// Says yes or no to someone who asked.
    pub async fn answer_contact(&self, contact: &str, accept: bool) -> Result<(), Fact> {
        let (rest, token, _) = self.door()?;
        let answered = rest
            .answer_contact(&token, contact, accept)
            .await
            .map_err(|e| e.fact())?;
        self.0.log.write(&format!(
            "the request of {} {}",
            answered.username,
            if accept { "accepted" } else { "declined" }
        ));
        self.learn(&if accept {
            FromServer::ContactAnswered { contact: answered }
        } else {
            FromServer::ContactRemoved {
                contact: contact.to_string(),
            }
        });
        Ok(())
    }

    /// Withdraws a request, or ends a contact.
    pub async fn remove_contact(&self, contact: &str) -> Result<(), Fact> {
        let (rest, token, _) = self.door()?;
        rest.remove_contact(&token, contact)
            .await
            .map_err(|e| e.fact())?;
        self.0.log.write(&format!("contact {contact} removed"));
        self.learn(&FromServer::ContactRemoved {
            contact: contact.to_string(),
        });
        Ok(())
    }

    /// Lends a computer of the account to a contact, or changes what the
    /// contact may do on it.
    pub async fn lend(&self, device: &str, with: &str, rights: Rights) -> Result<(), Fact> {
        let (rest, token, _) = self.door()?;
        let share = rest
            .give_share(
                &token,
                &ShareRequest {
                    device: device.to_string(),
                    with: with.to_string(),
                    permissions: permissions_of(rights),
                    expires: None,
                },
            )
            .await
            .map_err(|e| e.fact())?;
        self.0.log.write(&format!(
            "{} lent to {with}, who may: {rights:?}",
            share.device.name
        ));
        self.learn(&FromServer::ShareGiven { share });
        Ok(())
    }

    /// Takes back what was lent.
    pub async fn take_back(&self, share: &str) -> Result<(), Fact> {
        let (rest, token, _) = self.door()?;
        rest.remove_share(&token, share)
            .await
            .map_err(|e| e.fact())?;
        self.0.log.write(&format!("share {share} taken back"));
        self.learn(&FromServer::ShareRemoved {
            share: share.to_string(),
        });
        Ok(())
    }

    /// Takes in what an answer of the server said, before the channel
    /// says it again.
    fn learn(&self, told: &FromServer) {
        if let Some(held) = self.0.held.lock().expect("account link").as_ref() {
            held.live.learn(told);
        }
    }

    /// The server's door, with this device's token and identifier.
    fn door(&self) -> Result<(Rest, String, String), Fact> {
        let held = self.0.held.lock().expect("account link");
        let held = held.as_ref().ok_or_else(not_attached)?;
        let trust = held.link.pin.map_or(Trust::PublicOnly, Trust::Pinned);
        let rest = Rest::new(&held.link.server, trust).map_err(|e| e.fact())?;
        Ok((rest, held.link.token.clone(), held.link.device.clone()))
    }

    /// Asks the server to present this computer to that device of the
    /// account, and waits for the meeting.
    ///
    /// What comes back is whom to expect and where to knock. The far
    /// computer has let this one in by then, on the strength of the same
    /// ticket.
    pub async fn rendezvous(&self, device: &str) -> Result<Rendezvous, Fact> {
        let inner = &self.0;
        let (snapshot, me, server) = {
            let held = inner.held.lock().expect("account link");
            let held = held.as_ref().ok_or_else(not_attached)?;
            (
                held.live.snapshot(),
                held.link.device.clone(),
                held.link.server.clone(),
            )
        };
        if !snapshot.connected {
            return Err(match &snapshot.trouble {
                Some(why) => Fact::new("account.server_away_because").because(why),
                None => Fact::new("account.server_away"),
            });
        }
        let target = snapshot
            .devices
            .iter()
            .chain(snapshot.shares.iter().map(|share| &share.device))
            .find(|known| known.id == device)
            .ok_or_else(|| Fact::new("account.no_such_device").with("device", device))?;
        if target.id == me {
            return Err(Fact::new("account.this_computer"));
        }
        if !target.online {
            return Err(Fact::new("account.peer_offline").with("name", &target.name));
        }
        if target.access != Access::Ready {
            return Err(Fact::new("account.peer_not_ready")
                .with("name", &target.name)
                .because(&target.access.fact()));
        }

        let (matched, waiting) = oneshot::channel();
        inner
            .asked
            .lock()
            .expect("sessions asked for")
            .insert(device.to_string(), matched);
        {
            let held = inner.held.lock().expect("account link");
            if let Some(held) = held.as_ref() {
                held.live.say(FromDevice::SessionOpen {
                    to: device.to_string(),
                });
            }
        }
        inner.log.write(&format!(
            "asking the server for a session towards {} ({device})",
            target.name
        ));
        let (start, candidates) = match tokio::time::timeout(RENDEZVOUS_PATIENCE, waiting).await {
            Ok(Ok(Ok(meeting))) => meeting,
            Ok(Ok(Err(refused))) => {
                return Err(Fact::new("account.meeting_refused")
                    .with("name", &target.name)
                    .because(&refused.fact()));
            }
            Ok(Err(_)) => {
                return Err(Fact::new("account.link_closed"));
            }
            Err(_) => {
                inner
                    .asked
                    .lock()
                    .expect("sessions asked for")
                    .remove(device);
                return Err(Fact::new("account.meeting_silent").with("name", &target.name));
            }
        };
        let mirror = mirror_of(
            &server,
            snapshot.server.as_ref().and_then(|server| server.udp_port),
        )
        .await;
        inner.log.write(&format!(
            "session {} matched with {} ({}), which will say where it answers",
            start.session, start.peer.name, start.peer.fingerprint
        ));
        Ok(Rendezvous {
            session: start.session,
            peer: start.peer.fingerprint,
            name: start.peer.name,
            candidates,
            known: Vec::new(),
            mirror,
            relay: start.relay,
            account: self.clone(),
        })
    }

    /// Tells the server where this computer may be reached for that
    /// session, for the far computer to try.
    pub(crate) fn say_candidates(&self, session: &str, candidates: Vec<SocketAddr>) {
        if candidates.is_empty() {
            return;
        }
        let held = self.0.held.lock().expect("account link");
        if let Some(held) = held.as_ref() {
            held.live.say(FromDevice::SessionCandidates {
                session: session.to_string(),
                candidates,
            });
        }
    }

    /// Notes that a meeting opened that way: the server is told when it
    /// closes.
    pub fn follow(&self, way: WayId, session: String) {
        self.0
            .roads
            .lock()
            .expect("account's ways")
            .push((way, session));
    }

    /// Tells the server that session is over.
    pub fn ended(&self, session: &str) {
        let inner = &self.0;
        inner
            .roads
            .lock()
            .expect("account's ways")
            .retain(|(_, road)| road != session);
        inner
            .expecting
            .lock()
            .expect("expected candidates")
            .remove(session);
        let held = inner.held.lock().expect("account link");
        if let Some(held) = held.as_ref() {
            held.live.say(FromDevice::SessionEnd {
                session: session.to_string(),
            });
        }
    }

    /// What the server said, as the follower hears it.
    fn heard(&self, event: Event) {
        let inner = &self.0;
        match event {
            Event::SessionStart(start) => self.matched(*start),
            Event::SessionCandidates {
                session,
                candidates,
            } => {
                // Gone towards in that session: the door is told where
                // to probe. Going: whoever is opening the way is told.
                let hosted = inner
                    .hosted
                    .lock()
                    .expect("hosted sessions")
                    .get(&session)
                    .copied();
                match hosted {
                    Some(card) => {
                        if let Some(junction) = self.junction() {
                            junction.add_candidates(card, candidates);
                        }
                    }
                    None => {
                        let expecting = inner.expecting.lock().expect("expected candidates");
                        if let Some(waiting) = expecting.get(&session) {
                            let _ = waiting.send(candidates);
                        }
                    }
                }
            }
            Event::SessionEnd { session } => {
                inner
                    .expecting
                    .lock()
                    .expect("expected candidates")
                    .remove(&session);
                let hosted = inner
                    .hosted
                    .lock()
                    .expect("hosted sessions")
                    .remove(&session);
                if let Some(card) = hosted
                    && let Some(junction) = self.junction()
                {
                    junction.forget(card, &session);
                }
                inner
                    .roads
                    .lock()
                    .expect("account's ways")
                    .retain(|(_, road)| *road != session);
                inner
                    .log
                    .write(&format!("the server says session {session} is over"));
            }
            Event::SessionRefused { to, code } => {
                if let Some(waiting) = inner.asked.lock().expect("sessions asked for").remove(&to) {
                    let _ = waiting.send(Err(code));
                }
                inner.log.write(&format!(
                    "the server refused a session towards {to}: {code}"
                ));
            }
            Event::TokenRenewed(token) => {
                let mut held = inner.held.lock().expect("account link");
                if let Some(held) = held.as_mut() {
                    held.link.token = token;
                    inner.log.write(&match held.link.write(&inner.path) {
                        Ok(()) => {
                            "the server renewed this device's token, the link is written again"
                                .to_string()
                        }
                        Err(e) => format!(
                            "the server renewed this device's token, and the link could not be \
                             written: {e}"
                        ),
                    });
                }
            }
            Event::Renamed(username) => {
                let mut held = inner.held.lock().expect("account link");
                if let Some(held) = held.as_mut() {
                    let before = std::mem::replace(&mut held.link.username, username);
                    inner.log.write(&match held.link.write(&inner.path) {
                        Ok(()) => format!(
                            "the account {before} is now {} at the server, the link is written again",
                            held.link.username
                        ),
                        Err(e) => format!(
                            "the account {before} is now {} at the server, and the link could not \
                             be written: {e}",
                            held.link.username
                        ),
                    });
                }
            }
            Event::Revoked => {
                inner
                    .log
                    .write("this device was revoked from the account, the link is forgotten");
                if let Err(e) = Link::remove(&inner.path) {
                    inner
                        .log
                        .write(&format!("the account link could not be erased: {e}"));
                }
                self.let_go();
            }
            Event::Untrusted(why) => inner
                .log
                .write(&format!("the server could not be believed: {why}")),
        }
    }

    /// A session the server matched: this computer is the one gone
    /// towards, and lets the other in; or the one going, and is told
    /// whom to expect.
    fn matched(&self, start: Start) {
        let inner = &self.0;
        let started = {
            let started = inner.started.lock().expect("account");
            started.as_ref().map(|started| {
                (
                    started.identity.clone(),
                    started.door.clone(),
                    started.runtime.clone(),
                    started.remembered.wire().marking,
                )
            })
        };
        let Some((identity, door, runtime, marking)) = started else {
            return;
        };
        let me = identity.fingerprint();
        let held = inner.held.lock().expect("account link");
        let Some(held) = held.as_ref() else {
            return;
        };
        let moment = now();
        match held.verifier.ticket_for_host(&start.ticket, me, moment) {
            Ok(ticket) => {
                if ticket.from != start.peer.fingerprint {
                    inner.log.write(&format!(
                        "session {}: the ticket names {} and the server names {}, so nobody is \
                         let in",
                        start.session, ticket.from, start.peer.fingerprint
                    ));
                    return;
                }
                self.admit(start.peer.fingerprint, ticket.expires, ticket.grant.clone());
                inner.log.write(&format!(
                    "{} ({}) is presented by the server for session {}, and may come in for as \
                     long as the ticket lives",
                    start.peer.name, start.peer.account, start.session
                ));
                // The door expects it at a card, and both sides start
                // saying where they may be reached: this computer's own
                // addresses now, what the mirror sees of it when it
                // answers.
                let Some(junction) = door.junction() else {
                    inner.log.write(&format!(
                        "session {}: the door is closed, the far computer will find nowhere to \
                         knock",
                        start.session
                    ));
                    return;
                };
                let card = junction.expect(start.peer.fingerprint, &start.session);
                // Named from the door itself rather than from the product's
                // port: the door may have been opened on any port at all.
                let port = junction
                    .local_address()
                    .map_or(TUNNEL_PORT, |address| address.port());
                inner
                    .hosted
                    .lock()
                    .expect("hosted sessions")
                    .insert(start.session.clone(), card);
                held.live.say(FromDevice::SessionCandidates {
                    session: start.session.clone(),
                    candidates: where_this_computer_answers(port),
                });
                // The branch of relay opens in parallel, and never in
                // the way: whichever road answers first carries the
                // session, and the far computer is the one knocking.
                if let Some(relay) = start.relay.clone() {
                    runtime.spawn(hold_a_branch(
                        Holding {
                            relay: relay.address,
                            fingerprint: relay.fingerprint,
                            pass: relay.pass.to_bytes(),
                            identity: identity.clone(),
                            junction: junction.clone(),
                            card,
                            session: start.session.clone(),
                            // This computer is the one being watched,
                            // and what its branch carries is a picture.
                            sending: Sending::Pictures,
                            media: door.media(),
                            marking,
                        },
                        said::into_the_journal(&inner.log),
                    ));
                }
                let server = held.link.server.clone();
                let udp_port = held
                    .live
                    .snapshot()
                    .server
                    .and_then(|server| server.udp_port);
                let account = self.clone();
                let session = start.session.clone();
                runtime.spawn(async move {
                    if let Some(mirror) = mirror_of(&server, udp_port).await
                        && let Some(seen) = junction.ask_the_mirror(mirror).await
                    {
                        account.say_candidates(&session, seen_from_outside(seen, port));
                    }
                });
                return;
            }
            Err(Refusal::NotForMe { .. }) => {}
            Err(refusal) => {
                inner
                    .log
                    .write(&format!("a ticket from the server is refused: {refusal}"));
                return;
            }
        }
        match held.verifier.ticket_for_client(&start.ticket, me, moment) {
            Ok(ticket) if ticket.to == start.peer.fingerprint => {
                let (naming, named) = mpsc::unbounded_channel();
                // Where the far computer answers is expected before the
                // meeting is handed over: it says so the moment it has let
                // this one in, which is before anybody here has asked.
                inner
                    .expecting
                    .lock()
                    .expect("expected candidates")
                    .insert(start.session.clone(), naming);
                let asked = inner
                    .asked
                    .lock()
                    .expect("sessions asked for")
                    .remove(&start.peer.device);
                let unheard = match asked {
                    Some(waiting) => waiting.send(Ok((start, named))).err(),
                    None => Some(Ok((start, named))),
                };
                // Whoever asked has given up since. Said to the server,
                // or the far computer would keep its door open for a
                // session nobody is coming to.
                if let Some(Ok((start, _))) = unheard {
                    inner
                        .expecting
                        .lock()
                        .expect("expected candidates")
                        .remove(&start.session);
                    held.live.say(FromDevice::SessionEnd {
                        session: start.session.clone(),
                    });
                    inner.log.write(&format!(
                        "session {} towards {} came too late, nobody here waits for it any \
                         more: the server is told it is over",
                        start.session, start.peer.name
                    ));
                }
            }
            Ok(ticket) => inner.log.write(&format!(
                "session {}: the ticket goes towards {} and the server names {}",
                start.session, ticket.to, start.peer.fingerprint
            )),
            Err(refusal) => inner
                .log
                .write(&format!("a ticket from the server is refused: {refusal}")),
        }
    }

    /// The junction of the door, while the door is open.
    fn junction(&self) -> Option<zyr_transport::Junction> {
        let started = self.0.started.lock().expect("account");
        started.as_ref().and_then(|started| started.door.junction())
    }

    /// Lets that computer in until then, under what the ticket says, and
    /// wakes the door.
    pub(crate) fn admit(&self, device: Fingerprint, until: u64, grant: Grant) {
        let mut admitted = self.0.admitted.lock().expect("admitted by ticket");
        admitted.retain(|(known, _, _)| *known != device);
        admitted.push((device, until, grant));
        self.0.changed.notify_one();
    }

    /// Once a second: what this computer says of itself, and the ways a
    /// meeting opened.
    fn every_second(&self, told: &mut Option<Access>) {
        let inner = &self.0;
        let started = inner.started.lock().expect("account");
        let Some(started) = started.as_ref() else {
            return;
        };
        let held = inner.held.lock().expect("account link");
        let Some(held) = held.as_ref() else {
            return;
        };
        let access = access_now(&started.hosting, &started.remembered);
        if *told != Some(access) {
            held.live.set_access(access);
            *told = Some(access);
            inner.log.write(&format!(
                "the server is told this computer's remote access is {access:?}"
            ));
        }
        let over: Vec<String> = {
            let mut roads = inner.roads.lock().expect("account's ways");
            let (open, closed): (Vec<_>, Vec<_>) = roads
                .drain(..)
                .partition(|(way, _)| started.ways.still_open(*way));
            *roads = open;
            closed.into_iter().map(|(_, session)| session).collect()
        };
        for session in over {
            held.live.say(FromDevice::SessionEnd {
                session: session.clone(),
            });
            inner.log.write(&format!(
                "its way closed, the server is told session {session} is over"
            ));
        }
    }

    /// Drops the link and everything that waited on it.
    fn let_go(&self) {
        let inner = &self.0;
        let gone = inner.held.lock().expect("account link").take();
        drop(gone);
        inner.admitted.lock().expect("admitted by ticket").clear();
        inner.changed.notify_one();
        inner.asked.lock().expect("sessions asked for").clear();
        inner.expecting.lock().expect("expected candidates").clear();
        inner.hosted.lock().expect("hosted sessions").clear();
        inner.roads.lock().expect("account's ways").clear();
    }
}

/// Follows the channel for as long as it is open.
async fn follow(account: Account, mut events: mpsc::UnboundedReceiver<Event>) {
    let mut told = None;
    let mut tick = tokio::time::interval(TICK);
    loop {
        tokio::select! {
            heard = events.recv() => match heard {
                Some(event) => account.heard(event),
                None => return,
            },
            _ = tick.tick() => account.every_second(&mut told),
        }
    }
}

/// Whether this computer accepts remote access, as the server is told.
fn access_now(hosting: &Hosting, remembered: &Remembered) -> Access {
    if !remembered.remote_access() {
        return Access::Off;
    }
    match hosting.standing() {
        None => Access::Ready,
        Some(Holdup::Starting) => Access::Starting,
        Some(Holdup::EngineMissing) => Access::EngineMissing,
        // Nobody there would see a session, which is what switched off
        // means to whoever looks from another computer.
        Some(Holdup::Unseen) => Access::Off,
    }
}

/// Where this computer may be reached on that port, card by card, for
/// the far one to try: its IPv4 addresses, and the IPv6 ones the whole
/// Internet routes, which reach it without any box in the way.
pub(crate) fn where_this_computer_answers(port: u16) -> Vec<SocketAddr> {
    zyr_proto::machine::addresses()
        .into_iter()
        .map(|card| SocketAddr::from((card.address, port)))
        .chain(
            zyr_proto::machine::global_ipv6_addresses()
                .into_iter()
                .map(|address| SocketAddr::from((address, port))),
        )
        .collect()
}

/// What the mirror's answer is worth naming: the address seen, and,
/// when the box changed the port on the way out, the same address on
/// this computer's own port, which is where a port forwarded on the box
/// by hand leads.
fn seen_from_outside(seen: SocketAddr, port: u16) -> Vec<SocketAddr> {
    let mut named = vec![seen];
    if seen.port() != port {
        named.push(SocketAddr::new(seen.ip(), port));
    }
    named
}

/// The server's mirror: the host the devices type, and the UDP port the
/// server announced. Nothing when it announced none.
///
/// By IPv4 when the name leads there both ways: that is where a box
/// stands between this computer and the Internet, and what only a mirror
/// can see through. An IPv6 address reads the same from both sides.
async fn mirror_of(server: &str, udp_port: Option<u16>) -> Option<SocketAddr> {
    let port = udp_port?;
    let (host, _) = zyr_account::address::host_and_port(server).ok()?;
    tokio::net::lookup_host(format!("{host}:{port}"))
        .await
        .ok()?
        .min_by_key(SocketAddr::is_ipv6)
}

#[cfg(test)]
mod tests {
    use super::*;

    use zyr_broker::rest::Registration;
    use zyr_control::Attach;
    use zyr_server::config::Config;
    use zyr_transport::Marking;
    use zyr_transport::identity::public_key_fingerprint;

    /// Past this, something that should have happened has not.
    const PATIENCE: Duration = Duration::from_secs(8);

    fn fingerprint(seed: u8) -> Fingerprint {
        format!("{seed:02x}").repeat(32).parse().unwrap()
    }

    #[test]
    fn what_the_mirror_saw_is_named_with_this_computers_own_port_beside_it() {
        let seen: SocketAddr = "82.64.12.7:53211".parse().unwrap();
        assert_eq!(
            seen_from_outside(seen, TUNNEL_PORT),
            vec![seen, "82.64.12.7:47000".parse().unwrap()]
        );
        // The port did not move on the way out: a single
        // address.
        let kept: SocketAddr = "82.64.12.7:47000".parse().unwrap();
        assert_eq!(seen_from_outside(kept, TUNNEL_PORT), vec![kept]);
    }

    #[test]
    fn the_road_to_a_computer_of_the_account_reads_back() {
        assert_eq!(road_to("d2"), "account:d2");
        assert_eq!(device_of_road("account:d2"), Some("d2"));
        assert_eq!(device_of_road("192.168.1.20"), None);
        assert_eq!(device_of_road("pc de victor.local"), None);
    }

    #[test]
    fn what_the_server_is_told_follows_the_switch_and_the_engine() {
        let folder = std::env::temp_dir().join(format!(
            "zyrdeskd-account-{}-access",
            zyr_proto::random::alphanumeric_string(8)
        ));
        let hosting = Hosting::new();
        let remembered = Remembered::at(folder.join("preferences.conf"));
        // Wanted and starting up: not ready yet, and that is said.
        assert_eq!(access_now(&hosting, &remembered), Access::Starting);
        hosting.open();
        assert_eq!(access_now(&hosting, &remembered), Access::Ready);
        hosting.held_by(Holdup::EngineMissing);
        assert_eq!(access_now(&hosting, &remembered), Access::EngineMissing);
        // Switched off on purpose, whatever the state of the engine:
        // that is what reads as grey on the other computers.
        remembered.set_remote_access(false).unwrap();
        hosting.open();
        assert_eq!(access_now(&hosting, &remembered), Access::Off);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_ticket_lets_a_computer_in_for_as_long_as_it_lives() {
        let folder = std::env::temp_dir().join(format!(
            "zyrdeskd-account-{}-admitted",
            zyr_proto::random::alphanumeric_string(8)
        ));
        let log = Log::open(&folder.join("service.log")).unwrap();
        let account = Account::at(folder.join("account.conf"), log);
        assert!(account.admitted().is_empty());

        let moment = now();
        account.admit(fingerprint(1), moment + 60, Grant::Owner);
        account.admit(
            fingerprint(2),
            moment.saturating_sub(CLOCK_SKEW.as_secs() + 1),
            Grant::Owner,
        );
        // The first is still admitted; the second expired longer ago
        // than two honest clocks drift apart.
        assert_eq!(account.admitted(), vec![fingerprint(1)]);
        assert_eq!(account.admitted_under(fingerprint(2)), None);
        // The same computer presented twice only gets in once, under
        // what the last ticket said.
        account.admit(
            fingerprint(1),
            moment + 120,
            Grant::Share {
                id: "p1".to_string(),
            },
        );
        assert_eq!(account.admitted(), vec![fingerprint(1)]);
        assert_eq!(
            account.admitted_under(fingerprint(1)),
            Some(Grant::Share {
                id: "p1".to_string()
            })
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A server on this machine, with a certificate nobody vouches for.
    struct Server {
        running: zyr_server::Running,
        folder: PathBuf,
        fingerprint: Fingerprint,
    }

    impl Server {
        async fn start() -> Self {
            let folder = std::env::temp_dir().join(format!(
                "zyrdeskd-account-{}-server",
                zyr_proto::random::alphanumeric_string(8)
            ));
            std::fs::create_dir_all(&folder).unwrap();
            let generated =
                rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
            let certificate = folder.join("server.crt");
            let key = folder.join("server.key");
            std::fs::write(&certificate, generated.cert.pem()).unwrap();
            std::fs::write(&key, generated.signing_key.serialize_pem()).unwrap();
            let fingerprint = public_key_fingerprint(generated.cert.der()).unwrap();
            let config = Config::parse(&format!(
                r#"
name = "Test"
data_dir = '{}'

[api]
listen = "127.0.0.1:0"
tls_cert = '{}'
tls_key = '{}'
public_url = "https://localhost"

[relay]
listen = "127.0.0.1:0"

[registration]
policy = "open"

[limits]
login_attempts_per_minute = 1000
"#,
                folder.display(),
                certificate.display(),
                key.display()
            ))
            .unwrap();
            let running = zyr_server::start(config).await.unwrap();
            Self {
                running,
                folder,
                fingerprint,
            }
        }

        fn address(&self) -> String {
            self.running.address.to_string()
        }

        async fn stop(self) {
            self.running.stop().await;
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    /// One computer of the account, with everything the service would
    /// hold for it: its door open on a junction of its own, with the
    /// transport reading the socket as the real door does.
    struct Computer {
        account: Account,
        identity: Arc<Identity>,
        hosting: Hosting,
        folder: PathBuf,
        junction: zyr_transport::Junction,
        _end: zyr_transport::TunnelEndpoint,
    }

    impl Computer {
        fn new(what: &str) -> Self {
            let folder = std::env::temp_dir().join(format!(
                "zyrdeskd-account-{}-{what}",
                zyr_proto::random::alphanumeric_string(8)
            ));
            let log = Log::open(&folder.join("service.log")).unwrap();
            let identity = Arc::new(Identity::generate().unwrap());
            let hosting = Hosting::new();
            let account = Account::at(folder.join("account.conf"), log.clone());
            let remembered = Remembered::at(folder.join("preferences.conf"));
            let junction = zyr_transport::Junction::bind(
                "127.0.0.1:0".parse().unwrap(),
                identity.clone(),
                Arc::new({
                    let log = log.clone();
                    move |_, line: &str| log.write(line)
                }),
                Arc::new(zyr_system::leaving),
                Marking::Ecn,
            )
            .unwrap();
            let end = zyr_transport::TunnelEndpoint::host_at(
                &identity,
                zyr_transport::AllowedPeers::default(),
                zyr_transport::MediaProfile::default(),
                &junction,
            )
            .unwrap();
            let door = Door::default();
            door.opened(junction.clone());
            account.start(
                &Handle::current(),
                identity.clone(),
                hosting.clone(),
                remembered.clone(),
                Ways::new(
                    log.clone(),
                    remembered,
                    crate::history::History::at(folder.join("session-history.txt"), log),
                ),
                door,
            );
            Self {
                junction,
                _end: end,
                account,
                identity,
                hosting,
                folder,
            }
        }

        async fn attach(&self, server: &Server, name: &str, register: bool) {
            self.account
                .attach(Attach {
                    server: server.address(),
                    username: "victor".to_string(),
                    password: "twelve characters".to_string(),
                    register: register.then(zyr_control::Registering::default),
                    name: name.to_string(),
                    pin: Some(server.fingerprint),
                })
                .await
                .unwrap();
        }

        /// Waits until what the account says satisfies `what`.
        async fn until(&self, why: &str, what: impl Fn(&Account) -> bool) {
            let deadline = tokio::time::Instant::now() + PATIENCE;
            while !what(&self.account) {
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "{why}: {:?}",
                    self.account.standing()
                );
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }

        /// Waits until this computer's journal carries that sentence.
        async fn until_it_says(&self, said: &str) {
            let journal = self.folder.join("service.log");
            let deadline = tokio::time::Instant::now() + PATIENCE;
            loop {
                let written = std::fs::read_to_string(&journal).unwrap_or_default();
                if written.contains(said) {
                    return;
                }
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "the journal never says « {said} »:\n{written}"
                );
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn two_computers_of_one_account_see_each_other_and_are_presented() {
        let server = Server::start().await;

        // A server nobody vouches for is refused as long as its key is
        // not pinned: that is what the window shows to ask for the
        // comparison.
        let pc = Computer::new("pc");
        let refused = pc
            .account
            .attach(Attach {
                server: server.address(),
                username: "victor".to_string(),
                password: "twelve characters".to_string(),
                register: Some(zyr_control::Registering::default()),
                name: "PC".to_string(),
                pin: None,
            })
            .await
            .unwrap_err();
        assert!(
            matches!(refused, Attaching::Unpinned(presented) if presented == server.fingerprint),
            "{refused:?}"
        );
        assert!(pc.account.standing().is_none());

        pc.attach(&server, "PC de Victor", true).await;
        let standing = pc.account.standing().unwrap();
        assert_eq!(standing.username, "victor");
        assert!(
            Link::read(&pc.folder.join("account.conf"))
                .unwrap()
                .is_some()
        );
        pc.until("the PC is never connected", |account| {
            account.standing().is_some_and(|it| it.connected)
        })
        .await;
        assert_eq!(
            pc.account
                .snapshot()
                .unwrap()
                .server
                .map(|s| s.registration),
            Some(Registration::Open)
        );

        // The PC accepts remote access; the server learns it at the
        // next turn, and the laptop sees it ready as it arrives.
        pc.hosting.open();
        let laptop = Computer::new("laptop");
        laptop.attach(&server, "Portable", false).await;
        laptop
            .until("the laptop never sees the PC ready", |account| {
                account.devices().iter().any(|device| {
                    device.name == "PC de Victor" && device.online && device.access == Access::Ready
                })
            })
            .await;
        let devices = laptop.account.devices();
        assert_eq!(devices.len(), 2);
        assert!(
            devices
                .iter()
                .any(|device| device.this && device.name == "Portable")
        );
        let pc_device = devices
            .iter()
            .find(|device| device.name == "PC de Victor")
            .unwrap()
            .id
            .clone();

        // The PC is ready and the server is there: it will be reached
        // through a meeting, even if the local network already shows
        // it.
        assert_eq!(
            laptop
                .account
                .met_through_the_server(pc.identity.fingerprint()),
            Some(pc_device.clone())
        );
        // A computer of no account is reached at its address and no
        // other way.
        assert_eq!(laptop.account.met_through_the_server(fingerprint(9)), None);

        // The rendezvous: the laptop is presented to the PC, which lets
        // it in on the strength of the ticket and says where it answers,
        // first its own addresses, then the one the server's mirror
        // sends back to it, that of its socket as seen from there.
        let mut met = laptop.account.rendezvous(&pc_device).await.unwrap();
        assert_eq!(met.peer, pc.identity.fingerprint());
        assert_eq!(met.name, "PC de Victor");
        let mirror = SocketAddr::new(
            "127.0.0.1".parse().unwrap(),
            server
                .running
                .app
                .udp_port
                .expect("the test server has a mirror"),
        );
        assert_eq!(met.mirror, Some(mirror));
        let named = tokio::time::timeout(PATIENCE, met.candidates.recv())
            .await
            .expect("the PC never said where it answers")
            .unwrap();
        // On the port of its door, which is the product's in
        // ordinary use and the one the system gave in this test.
        let port = pc.junction.local_address().unwrap().port();
        assert_eq!(
            named,
            where_this_computer_answers(port),
            "the PC says where it answers, which is this machine"
        );
        let seen = tokio::time::timeout(PATIENCE, met.candidates.recv())
            .await
            .expect("the mirror told the PC nothing")
            .unwrap();
        assert_eq!(
            seen,
            seen_from_outside(pc.junction.local_address().unwrap(), port)
        );
        pc.until("the PC never admitted the laptop", |account| {
            account.admitted() == vec![laptop.identity.fingerprint()]
        })
        .await;
        // And it opens its branch of relay in parallel, with nothing
        // waiting on it: the server gave it its pass with the ticket,
        // and the relay took it.
        assert!(met.relay.is_some(), "the laptop got no relay");
        pc.until_it_says("took the pass").await;
        assert_eq!(server.running.sessions_relayed(), 1);
        laptop.account.ended(&met.session);

        // And its branch closes with the session, instead of keeping its
        // place on the relay for as long as the service runs: the relay
        // carries a finite number of them, and on 4 September it was
        // refusing everyone at the tenth, each of them a session long
        // since over.
        let freed = async {
            while server.running.sessions_relayed() > 0 {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        tokio::time::timeout(PATIENCE, freed)
            .await
            .expect("the PC's branch keeps its place on the relay after the session");

        // A device that is not ready is refused right here, with the
        // reason, without bothering the server.
        pc.hosting.held_by(Holdup::EngineMissing);
        laptop
            .until("the laptop never sees the PC with no engine", |account| {
                account
                    .devices()
                    .iter()
                    .any(|device| device.id == pc_device && device.access == Access::EngineMissing)
            })
            .await;
        let refused = laptop.account.rendezvous(&pc_device).await.unwrap_err();
        assert_eq!(refused.code(), "account.peer_not_ready", "{refused}");
        assert_eq!(refused.cause(), Some(Access::EngineMissing.fact()));
        // And there is no longer any point going through the server to
        // reach it: what is known of it otherwise is all that is left.
        assert_eq!(
            laptop
                .account
                .met_through_the_server(pc.identity.fingerprint()),
            None
        );

        // Renamed from the laptop, the PC sees itself under its new name.
        laptop
            .account
            .rename(&pc_device, "PC du salon")
            .await
            .unwrap();
        pc.until("the PC never learns its new name", |account| {
            account
                .devices()
                .iter()
                .any(|device| device.this && device.name == "PC du salon")
        })
        .await;

        // Revoked from the PC, the laptop forgets its link by itself, and
        // the PC sends it away should it have a session open.
        let laptop_device = laptop.account.standing().unwrap().device;
        let stolen = laptop.identity.fingerprint();
        assert!(!pc.account.was_revoked(stolen));
        pc.account.revoke(&laptop_device).await.unwrap();
        pc.until("the PC still counts the laptop among its own", |account| {
            account.was_revoked(stolen)
        })
        .await;
        tokio::time::timeout(
            PATIENCE,
            crate::visitor::revoked(pc.account.clone(), stolen),
        )
        .await
        .expect("a session of the laptop would have gone on");
        laptop
            .until("the laptop keeps its link", |account| {
                account.standing().is_none()
            })
            .await;
        assert!(
            Link::read(&laptop.folder.join("account.conf"))
                .unwrap()
                .is_none()
        );
        assert!(laptop.account.devices().is_empty());

        // And the PC detaches itself: the file goes, and the server no
        // longer counts it.
        pc.account.detach().await.unwrap();
        assert!(pc.account.standing().is_none());
        assert!(
            !pc.account.was_revoked(stolen),
            "no account, nobody revoked"
        );
        assert!(
            Link::read(&pc.folder.join("account.conf"))
                .unwrap()
                .is_none()
        );
        assert_eq!(pc.account.detach().await.unwrap_err(), not_attached());

        server.stop().await;
    }
}
