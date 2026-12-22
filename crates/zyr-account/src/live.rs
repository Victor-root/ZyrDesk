//! The live channel, from the device's side.
//!
//! One task holds the WebSocket for as long as the link exists: it
//! answers the challenge, keeps what the server says in a snapshot the
//! rest of the product reads, passes on what a session needs, and comes
//! back on its own when the connection breaks, with a wait that grows
//! and never gives up. Silence for a minute and a half is a break.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::http::Request;
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream};
use zyr_broker::live::{FromDevice, FromServer, Peer, Relay};
use zyr_broker::proof::{Purpose, challenge_message};
use zyr_broker::rest::{Access, ContactInfo, DeviceInfo, ServerInfo, ShareInfo, paths};
use zyr_broker::{Code, PROTOCOL, Signed};
use zyr_proto::fact::Fact;
use zyr_transport::Identity;
use zyr_transport::trust::{Trust, Untrusted, client_config};

use crate::address::host_and_port;
use crate::link::Link;

/// How long the server gets to open with its challenge, and to welcome.
const PATIENCE: Duration = Duration::from_secs(10);

/// A ping goes out this often, so the silence below is never ours.
const HEARTBEAT: Duration = Duration::from_secs(30);

/// A server that has said nothing for this long is gone.
const SILENCE: Duration = Duration::from_secs(90);

/// The wait before coming back, at first and at most.
const RETRY_FIRST: Duration = Duration::from_secs(5);
const RETRY_MOST: Duration = Duration::from_secs(120);

/// What the rest of the product reads of the account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The channel is open and welcomed.
    pub connected: bool,
    pub server: Option<ServerInfo>,
    /// This device's identifier at the server.
    pub me: Option<String>,
    pub devices: Vec<DeviceInfo>,
    pub contacts: Vec<ContactInfo>,
    pub shares: Vec<ShareInfo>,
    /// Why the last attempt failed, while it stays disconnected.
    pub trouble: Option<Fact>,
}

impl Snapshot {
    /// Takes in what the server said.
    pub fn apply(&mut self, told: &FromServer) {
        match told {
            FromServer::Welcome {
                server,
                me,
                devices,
                contacts,
                shares,
                ..
            } => {
                self.connected = true;
                self.trouble = None;
                self.server = Some(server.clone());
                self.me = Some(me.clone());
                self.devices = devices.clone();
                self.contacts = contacts.clone();
                self.shares = shares.clone();
            }
            FromServer::Presence {
                device,
                online,
                access,
            } => {
                for known in self
                    .devices
                    .iter_mut()
                    .chain(self.shares.iter_mut().map(|share| &mut share.device))
                {
                    if known.id == *device {
                        known.online = *online;
                        known.access = *access;
                    }
                }
            }
            FromServer::DeviceAdded { device } | FromServer::DeviceRenamed { device } => {
                match self.devices.iter_mut().find(|known| known.id == device.id) {
                    Some(known) => *known = device.clone(),
                    None => self.devices.push(device.clone()),
                }
                for share in &mut self.shares {
                    if share.device.id == device.id {
                        share.device = device.clone();
                    }
                }
            }
            FromServer::DeviceRevoked { device } => {
                self.devices.retain(|known| known.id != *device);
                self.shares.retain(|share| share.device.id != *device);
            }
            FromServer::ContactRequested { contact } | FromServer::ContactAnswered { contact } => {
                match self
                    .contacts
                    .iter_mut()
                    .find(|known| known.id == contact.id)
                {
                    Some(known) => *known = contact.clone(),
                    None => self.contacts.push(contact.clone()),
                }
            }
            FromServer::ContactRemoved { contact } => {
                self.contacts.retain(|known| known.id != *contact);
            }
            FromServer::ShareGiven { share } => {
                match self.shares.iter_mut().find(|known| known.id == share.id) {
                    Some(known) => *known = share.clone(),
                    None => self.shares.push(share.clone()),
                }
            }
            FromServer::ShareRemoved { share } => {
                self.shares.retain(|known| known.id != *share);
            }
            FromServer::Challenge { .. }
            | FromServer::SessionStart { .. }
            | FromServer::SessionCandidates { .. }
            | FromServer::SessionEnd { .. }
            | FromServer::SessionRefused { .. }
            | FromServer::Bye { .. } => {}
        }
    }

    /// What the channel leaves behind as it breaks.
    fn disconnected(&mut self, why: Fact) {
        self.connected = false;
        self.trouble = Some(why);
    }
}

/// A session the server has just matched, seen from this side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub session: String,
    pub ticket: Signed,
    pub peer: Peer,
    pub relay: Option<Relay>,
}

/// What the channel passes on, for whoever drives sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    SessionStart(Box<Start>),
    SessionCandidates {
        session: String,
        candidates: Vec<std::net::SocketAddr>,
    },
    SessionEnd {
        session: String,
    },
    SessionRefused {
        to: String,
        code: Code,
    },
    /// The server handed a fresh token: the link is to be written again
    /// with it.
    TokenRenewed(String),
    /// The account goes by another name at the server now: the link is
    /// to be written again with it.
    Renamed(String),
    /// This device is no longer of the account: the link is to be
    /// forgotten.
    Revoked,
    /// The server was not believed: the link is to be looked at.
    Untrusted(Untrusted),
}

enum Order {
    Say(FromDevice),
    Access(Access),
    Stop,
}

/// The channel, held by the service for as long as the link exists.
pub struct Live {
    snapshot: Arc<Mutex<Snapshot>>,
    orders: mpsc::UnboundedSender<Order>,
}

impl Live {
    /// Opens the channel and keeps it open.
    ///
    /// What the server says of the account lands in the snapshot; what a
    /// session needs comes out of the receiver.
    pub fn open(
        link: Link,
        identity: Arc<Identity>,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> (Self, mpsc::UnboundedReceiver<Event>) {
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let (orders, taking_orders) = mpsc::unbounded_channel();
        let (events, taking_events) = mpsc::unbounded_channel();
        tokio::spawn(keep_open(
            link,
            identity,
            log,
            snapshot.clone(),
            taking_orders,
            events,
        ));
        (Self { snapshot, orders }, taking_events)
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().expect("account snapshot").clone()
    }

    /// Takes in at once what an answer of the server already said.
    ///
    /// The channel says it too, a moment later: the window asking again
    /// right after a change would otherwise see the account as it was.
    /// Taking the same news twice changes nothing.
    pub fn learn(&self, told: &FromServer) {
        self.snapshot.lock().expect("account snapshot").apply(told);
    }

    /// Tells the server whether this device accepts remote access.
    pub fn set_access(&self, access: Access) {
        let _ = self.orders.send(Order::Access(access));
    }

    pub fn say(&self, said: FromDevice) {
        let _ = self.orders.send(Order::Say(said));
    }

    /// Closes the channel for good.
    pub fn stop(&self) {
        let _ = self.orders.send(Order::Stop);
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop();
    }
}

type Channel = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Why one opening of the channel ended.
enum Ended {
    /// Told to stop, or revoked: no coming back.
    ForGood,
    /// Broken, or refused for now: come back later.
    ForNow(Fact),
}

/// A channel that broke, and what broke it, in a journal's words.
fn broken(detail: impl std::fmt::Display) -> Fact {
    Fact::new("account.link_broken").with("detail", detail)
}

async fn keep_open(
    link: Link,
    identity: Arc<Identity>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    snapshot: Arc<Mutex<Snapshot>>,
    mut orders: mpsc::UnboundedReceiver<Order>,
    events: mpsc::UnboundedSender<Event>,
) {
    let mut access = Access::Off;
    let mut wait = RETRY_FIRST;
    // The sessions that ended while the server could not be told: said
    // late, or it would hold them open for as long as this computer is
    // connected.
    let mut owed = Vec::new();
    loop {
        let ended = serve_once(
            &link,
            &identity,
            &log,
            &snapshot,
            &mut orders,
            &events,
            &mut access,
            &mut owed,
            &mut wait,
        )
        .await;
        let why = match ended {
            Ended::ForGood => break,
            Ended::ForNow(why) => why,
        };
        snapshot
            .lock()
            .expect("account snapshot")
            .disconnected(why.clone());
        log(&format!(
            "account channel down ({why}), back in {} s",
            wait.as_secs()
        ));
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            order = orders.recv() => match order {
                Some(Order::Access(new)) => access = new,
                Some(Order::Say(said)) => owe(&mut owed, said),
                Some(Order::Stop) | None => break,
            }
        }
        wait = (wait * 2).min(RETRY_MOST);
    }
    snapshot.lock().expect("account snapshot").connected = false;
}

/// Keeps what the server has to know however late it hears it, which is
/// that a session ended: anything else said to a server that is not there
/// is said of a moment that has gone.
fn owe(owed: &mut Vec<FromDevice>, said: FromDevice) {
    if let FromDevice::SessionEnd { .. } = said {
        owed.push(said);
    }
}

#[allow(clippy::too_many_arguments)]
async fn serve_once(
    link: &Link,
    identity: &Identity,
    log: &Arc<dyn Fn(&str) + Send + Sync>,
    snapshot: &Arc<Mutex<Snapshot>>,
    orders: &mut mpsc::UnboundedReceiver<Order>,
    events: &mpsc::UnboundedSender<Event>,
    access: &mut Access,
    owed: &mut Vec<FromDevice>,
    wait: &mut Duration,
) -> Ended {
    let mut channel = match connect(link).await {
        Ok(channel) => channel,
        Err(Failure::Untrusted(why)) => {
            let _ = events.send(Event::Untrusted(why.clone()));
            return Ended::ForNow(why.fact());
        }
        Err(Failure::Broken(why)) => return Ended::ForNow(why),
    };
    let mut heard_at = Instant::now();
    let nonce = match next(&mut channel, &mut heard_at, PATIENCE).await {
        Ok(Some(FromServer::Challenge { nonce })) => nonce,
        Ok(Some(other)) => {
            return Ended::ForNow(broken(format!("the server opened with {other:?}")));
        }
        Ok(None) => return Ended::ForNow(broken("the server closed without a word")),
        Err(why) => return Ended::ForNow(broken(why)),
    };
    let signature =
        match identity.sign(&challenge_message(&link.signing_key, &nonce, Purpose::Live)) {
            Ok(signature) => signature,
            Err(e) => return Ended::ForNow(broken(e)),
        };
    if let Err(why) = say(
        &mut channel,
        &FromDevice::Hello {
            protocol: PROTOCOL,
            build: zyr_proto::BUILD.to_string(),
            signature: BASE64.encode(signature),
        },
    )
    .await
    {
        return Ended::ForNow(broken(why));
    }
    match next(&mut channel, &mut heard_at, PATIENCE).await {
        Ok(Some(welcome @ FromServer::Welcome { .. })) => {
            if let FromServer::Welcome {
                token: Some(token), ..
            } = &welcome
            {
                let _ = events.send(Event::TokenRenewed(token.clone()));
            }
            if let FromServer::Welcome { username, .. } = &welcome
                && let Some(renamed) = renamed(&link.username, username)
            {
                let _ = events.send(Event::Renamed(renamed));
            }
            snapshot.lock().expect("account snapshot").apply(&welcome);
        }
        Ok(Some(FromServer::Bye { code })) => {
            return match code {
                Code::DeviceRevoked => {
                    let _ = events.send(Event::Revoked);
                    Ended::ForGood
                }
                other => Ended::ForNow(other.fact()),
            };
        }
        Ok(Some(other)) => {
            return Ended::ForNow(broken(format!("expected a welcome, got {other:?}")));
        }
        Ok(None) => return Ended::ForNow(broken("the server closed before its welcome")),
        Err(why) => return Ended::ForNow(broken(why)),
    }
    log(&format!("account channel open with {}", link.server));
    *wait = RETRY_FIRST;
    if *access != Access::Off
        && let Err(why) = say(&mut channel, &FromDevice::State { access: *access }).await
    {
        return Ended::ForNow(broken(why));
    }
    while let Some(ended) = owed.first() {
        if let Err(why) = say(&mut channel, ended).await {
            return Ended::ForNow(broken(why));
        }
        owed.remove(0);
    }

    let mut heartbeat = tokio::time::interval(HEARTBEAT);
    heartbeat.tick().await;
    loop {
        tokio::select! {
            order = orders.recv() => {
                let said = match order {
                    Some(Order::Say(said)) => said,
                    Some(Order::Access(new)) => {
                        *access = new;
                        FromDevice::State { access: new }
                    }
                    Some(Order::Stop) | None => {
                        let _ = channel.close(None).await;
                        return Ended::ForGood;
                    }
                };
                if let Err(why) = say(&mut channel, &said).await {
                    owe(owed, said);
                    return Ended::ForNow(broken(why));
                }
            }
            _ = heartbeat.tick() => {
                if channel.send(Message::Ping(Vec::new().into())).await.is_err() {
                    return Ended::ForNow(broken("the heartbeat did not leave"));
                }
            }
            heard = next(&mut channel, &mut heard_at, SILENCE) => match heard {
                Ok(Some(told)) => {
                    snapshot.lock().expect("account snapshot").apply(&told);
                    match told {
                        FromServer::SessionStart { session, ticket, peer, relay } => {
                            let _ = events.send(Event::SessionStart(Box::new(Start {
                                session,
                                ticket,
                                peer,
                                relay,
                            })));
                        }
                        FromServer::SessionCandidates { session, candidates } => {
                            let _ = events.send(Event::SessionCandidates { session, candidates });
                        }
                        FromServer::SessionEnd { session } => {
                            let _ = events.send(Event::SessionEnd { session });
                        }
                        FromServer::SessionRefused { to, code } => {
                            let _ = events.send(Event::SessionRefused { to, code });
                        }
                        FromServer::Bye { code: Code::DeviceRevoked } => {
                            let _ = events.send(Event::Revoked);
                            return Ended::ForGood;
                        }
                        FromServer::Bye { code } => {
                            return Ended::ForNow(code.fact());
                        }
                        _ => {}
                    }
                }
                Ok(None) => return Ended::ForNow(broken("the server closed the channel")),
                Err(why) => return Ended::ForNow(broken(why)),
            },
        }
    }
}

/// Why the channel could not be opened.
enum Failure {
    Untrusted(Untrusted),
    Broken(Fact),
}

async fn connect(link: &Link) -> Result<Channel, Failure> {
    let (host, port) = host_and_port(&link.server).map_err(|e| Failure::Broken(e.fact()))?;
    let stream = tokio::time::timeout(
        PATIENCE,
        TcpStream::connect((host.trim_matches(['[', ']']), port)),
    )
    .await
    .map_err(|_| {
        Failure::Broken(
            Fact::new("account.server_silent").with("address", format!("{host}:{port}")),
        )
    })?
    .map_err(|e| Failure::Broken(broken(format!("{host}:{port}: {e}"))))?;
    let trust = match link.pin {
        Some(pin) => Trust::Pinned(pin),
        None => Trust::PublicOnly,
    };
    let (config, verifier) = client_config(trust);
    let request = Request::builder()
        .uri(format!("wss://{host}:{port}{}", paths::LIVE))
        .header("Authorization", format!("Bearer {}", link.token))
        .header("Host", format!("{host}:{port}"))
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header(
            "Sec-WebSocket-Key",
            tokio_tungstenite::tungstenite::handshake::client::generate_key(),
        )
        .body(())
        .map_err(|e| Failure::Broken(broken(e)))?;
    match tokio_tungstenite::client_async_tls_with_config(
        request,
        stream,
        None,
        Some(Connector::Rustls(config)),
    )
    .await
    {
        Ok((channel, _)) => Ok(channel),
        Err(e) => Err(match verifier.why_refused() {
            Some(why) => Failure::Untrusted(why),
            None => Failure::Broken(broken(e)),
        }),
    }
}

/// The next thing the server says, no longer than that after it was last
/// heard; pings and pongs count as saying something, so that a quiet
/// server is not a gone one.
///
/// When it was last heard is kept by the caller: this wait is let go of
/// each time this end has something to say, its own heartbeat included,
/// and counted from its start it would never come to its end.
async fn next(
    channel: &mut Channel,
    heard_at: &mut Instant,
    within: Duration,
) -> Result<Option<FromServer>, String> {
    loop {
        let frame = tokio::time::timeout_at(*heard_at + within, channel.next())
            .await
            .map_err(|_| "the server has gone silent".to_string())?;
        *heard_at = Instant::now();
        match frame {
            None | Some(Ok(Message::Close(_))) => return Ok(None),
            Some(Err(e)) => return Err(e.to_string()),
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(text.as_str())
                    .map(Some)
                    .map_err(|e| format!("the server said something unreadable: {e}"));
            }
            Some(Ok(_)) => {}
        }
    }
}

async fn say(channel: &mut Channel, said: &FromDevice) -> Result<(), String> {
    let text = serde_json::to_string(said).map_err(|e| e.to_string())?;
    channel
        .send(Message::Text(text.into()))
        .await
        .map_err(|e| e.to_string())
}

/// The account's new name, when the server's is not the one the link
/// holds. A server too old to say it says nothing, and changes nothing.
fn renamed(held: &str, told: &str) -> Option<String> {
    (!told.is_empty() && told != held).then(|| told.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zyr_broker::rest::{ContactStatus, Permission, Registration};
    use zyr_transport::Identity;

    fn device(id: &str, online: bool) -> DeviceInfo {
        DeviceInfo {
            id: id.into(),
            name: format!("PC {id}"),
            fingerprint: Identity::generate().unwrap().fingerprint(),
            online,
            access: if online { Access::Ready } else { Access::Off },
            last_seen: None,
        }
    }

    fn share(id: &str, device: DeviceInfo) -> ShareInfo {
        ShareInfo {
            id: id.into(),
            device,
            owner: "friend".into(),
            with: "victor".into(),
            permissions: Permission::ALL.to_vec(),
            expires: None,
            created: 1,
        }
    }

    #[test]
    fn only_the_end_of_a_session_is_worth_saying_late() {
        let ended = FromDevice::SessionEnd {
            session: "s1".into(),
        };
        let mut owed = Vec::new();
        owe(&mut owed, FromDevice::SessionOpen { to: "d1".into() });
        owe(&mut owed, ended.clone());
        assert_eq!(owed, [ended]);
    }

    #[tokio::test]
    async fn a_server_gone_silent_is_noticed_however_much_this_end_says() {
        let within = Duration::from_millis(400);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        // The far end is there and never says a word.
        let (_far, _) = listener.accept().await.unwrap();
        let mut channel = WebSocketStream::from_raw_socket(
            MaybeTlsStream::Plain(near),
            tokio_tungstenite::tungstenite::protocol::Role::Client,
            None,
        )
        .await;
        let start = Instant::now();
        let mut heard_at = start;
        let mut heartbeat = tokio::time::interval(within / 4);
        let ended = loop {
            assert!(start.elapsed() < within * 10, "never noticed");
            tokio::select! {
                _ = heartbeat.tick() => {
                    channel.send(Message::Ping(Vec::new().into())).await.unwrap();
                }
                heard = next(&mut channel, &mut heard_at, within) => break heard,
            }
        };
        assert_eq!(ended, Err("the server has gone silent".to_string()));
    }

    #[test]
    fn the_snapshot_follows_what_the_server_says() {
        let mut snapshot = Snapshot::default();
        let server = ServerInfo {
            name: "Home".into(),
            version: "0.1.0".into(),
            build: "abc1234 2026-01-01".into(),
            protocol: PROTOCOL,
            registration: Registration::Invitation,
            relay: false,
            udp_port: None,
            signing_key: zyr_broker::ServerKey::generate().public(),
        };
        snapshot.apply(&FromServer::Welcome {
            server: server.clone(),
            me: "d1".into(),
            username: "camille".into(),
            devices: vec![device("d1", true), device("d2", false)],
            contacts: vec![],
            shares: vec![share("p1", device("d9", false))],
            token: None,
        });
        assert!(snapshot.connected);
        assert_eq!(snapshot.me.as_deref(), Some("d1"));
        assert_eq!(snapshot.server, Some(server));

        // Presence touches the account's devices and those of the shares.
        snapshot.apply(&FromServer::Presence {
            device: "d2".into(),
            online: true,
            access: Access::Ready,
        });
        snapshot.apply(&FromServer::Presence {
            device: "d9".into(),
            online: true,
            access: Access::EngineMissing,
        });
        assert!(snapshot.devices[1].online);
        assert_eq!(snapshot.shares[0].device.access, Access::EngineMissing);

        // Added, renamed, revoked.
        snapshot.apply(&FromServer::DeviceAdded {
            device: device("d3", false),
        });
        assert_eq!(snapshot.devices.len(), 3);
        let mut renamed = device("d3", false);
        renamed.name = "Portable".into();
        snapshot.apply(&FromServer::DeviceRenamed {
            device: renamed.clone(),
        });
        assert_eq!(snapshot.devices[2], renamed);
        snapshot.apply(&FromServer::DeviceRevoked {
            device: "d3".into(),
        });
        assert_eq!(snapshot.devices.len(), 2);

        // Contacts and shares.
        let contact = ContactInfo {
            id: "c1".into(),
            username: "friend".into(),
            status: ContactStatus::Pending,
            asked_by_me: false,
            online: true,
        };
        snapshot.apply(&FromServer::ContactRequested {
            contact: contact.clone(),
        });
        snapshot.apply(&FromServer::ContactAnswered {
            contact: ContactInfo {
                status: ContactStatus::Accepted,
                ..contact
            },
        });
        assert_eq!(snapshot.contacts.len(), 1);
        assert_eq!(snapshot.contacts[0].status, ContactStatus::Accepted);
        snapshot.apply(&FromServer::ContactRemoved {
            contact: "c1".into(),
        });
        assert!(snapshot.contacts.is_empty());
        snapshot.apply(&FromServer::ShareRemoved { share: "p1".into() });
        assert!(snapshot.shares.is_empty());
        snapshot.apply(&FromServer::ShareGiven {
            share: share("p2", device("d8", true)),
        });
        assert_eq!(snapshot.shares.len(), 1);

        snapshot.disconnected(broken("cut"));
        assert!(!snapshot.connected);
        assert_eq!(snapshot.trouble, Some(broken("cut")));
        // The lists stay: that is what the home screen shows in grey.
        assert_eq!(snapshot.devices.len(), 2);
    }

    #[test]
    fn only_a_name_the_server_says_and_the_link_lacks_is_a_new_one() {
        assert_eq!(renamed("admin", "camille").as_deref(), Some("camille"));
        assert_eq!(renamed("camille", "camille"), None);
        assert_eq!(renamed("camille", ""), None);
    }
}
