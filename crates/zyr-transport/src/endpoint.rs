//! Setting up the encrypted connection between two devices.
//!
//! Where the shape of a connection is decided: what each end presents,
//! whom it accepts, and what the path under it is allowed to do. Every
//! other module of the product knows nothing but `Connection` and the
//! two stream types below.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{
    AckFrequencyConfig, AsyncUdpSocket, ClientConfig, Endpoint, ServerConfig, TransportConfig,
    VarInt,
};
use rustls::pki_types::CertificateDer;
use zyr_proto::fingerprint::Fingerprint;

use crate::congestion::{Media, MediaController, Sending};
use crate::identity::{AllowedPeers, AnyPeer, Identity, PinnedPeer};
use crate::junction::{Junction, Room, make_room, room_of};
use crate::marking::Marking;
use crate::path::{DegradedPath, Path};

/// Payload carried around, without a copy when it changes hands.
pub use bytes::Bytes;

/// Sending half of a reliable stream.
pub type SendStream = quinn::SendStream;
/// Receiving half of a reliable stream.
pub type RecvStream = quinn::RecvStream;

/// Protocol announced during the handshake, so we answer nothing else.
const PROTOCOL: &[u8] = b"zyrdesk/1";

/// The same, for the connection a device holds towards a relay: another
/// conversation entirely, and never to be mistaken for a tunnel.
const RELAY_PROTOCOL: &[u8] = b"zyrdesk-relay/1";

/// Past this, the session counts as lost.
///
/// The patience of the whole product, held in one place so the engines
/// and the tunnel cannot drift apart (`UNHEARD_LIMIT`). Read by the
/// congestion controller too: it is the longest a packet can go
/// unanswered on a connection that is still alive, and its window is
/// sized never to fill in that time.
pub(crate) const MAXIMUM_IDLE: Duration = zyr_proto::net::UNHEARD_LIMIT;

/// Keeps the mapping alive in the network equipment along the way.
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(5);

/// Receive queue, sized to absorb a burst of frames.
const RECEIVE_QUEUE: usize = 8 * 1024 * 1024;

/// Smallest packet QUIC requires every path to carry.
///
/// This is not a choice of ours. A connection whose path cannot carry
/// this cannot exist at all, and it is exactly what the transport falls
/// back to the moment it decides the path has stopped carrying anything
/// bigger. Whatever else happens to a path while a session runs, this
/// much of it holds.
pub const GUARANTEED_MTU: u16 = 1200;

/// Smallest packet the branch towards a relay is built on.
///
/// A relayed packet is a whole packet of the tunnel, `GUARANTEED_MTU`
/// bytes, inside a datagram of the outer connection: that outer path has
/// to carry those bytes plus its own envelope, some forty of them. The
/// floor of IPv6, which is what every ordinary network carries, leaves
/// exactly the room for it. A path that cannot even do that makes the
/// relay useless, and the branch says so rather than opening onto
/// packets that would all be refused.
const RELAY_MTU: u16 = 1280;

#[derive(Debug)]
pub enum EndpointError {
    Configuration(String),
    Network(std::io::Error),
    Connection(String),
    /// The far end hung up, which is how a session ends when somebody
    /// closes it. Told apart from the rest because it is not a fault:
    /// read as one, every ordinary end of every session was written down
    /// as « connection failed », and a journal that calls the normal
    /// case a failure is a journal nobody can read a real failure out of.
    Ended,
    Closed,
}

impl std::fmt::Display for EndpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EndpointError::Configuration(e) => write!(f, "transport configuration: {e}"),
            EndpointError::Network(e) => write!(f, "network error: {e}"),
            EndpointError::Connection(e) => write!(f, "connection failed: {e}"),
            EndpointError::Ended => write!(f, "the far computer hung up"),
            EndpointError::Closed => write!(f, "the endpoint is closed"),
        }
    }
}

/// What the end of a live connection means.
///
/// A peer that closes with no code and nothing to say is a session being
/// closed, and nothing else here can tell that from a session that
/// broke: both arrive as the same kind of error, at the same three
/// places, once the connection has been standing.
fn how_it_ended(e: quinn::ConnectionError) -> EndpointError {
    match &e {
        quinn::ConnectionError::ApplicationClosed(close)
            if close.error_code == quinn::VarInt::from_u32(0) && close.reason.is_empty() =>
        {
            EndpointError::Ended
        }
        _ => EndpointError::Connection(e.to_string()),
    }
}

impl std::error::Error for EndpointError {}

/// What the path under a connection is carrying right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carrying {
    /// Payload one datagram can carry at this instant.
    pub usable_datagram: u16,
    /// Times the transport decided the path had stopped carrying the
    /// packet size it had settled on, and fell back to the floor.
    ///
    /// Anything but zero on a session whose picture froze is the answer:
    /// the engine was told a size the path then stopped accepting, and
    /// it cannot be told another one until the next session.
    pub narrowings: u64,
    /// Datagrams that actually went out.
    pub sent: u64,
    /// Packets the transport itself saw lost on the path.
    pub lost: u64,
    /// What may be out on the wire unanswered at once. Nothing goes out
    /// beyond it, and it is sized so that nothing reaches it for as long
    /// as the connection lives: a journal line showing it full is a
    /// fault of the transport, not of the road.
    pub window: u64,
    pub round_trip: Duration,
}

/// What went over the path under a connection, counted since it opened.
///
/// For whoever writes what a second carried: the differences between two
/// readings are that second. Packets against the times the system was
/// asked to send or to receive tells how many went out or came in
/// together, which is what a picture leaving in one burst looks like.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Traffic {
    pub packets_sent: u64,
    /// Times the system was handed packets to send.
    pub sends: u64,
    pub packets_received: u64,
    /// Times the system handed packets over.
    pub receives: u64,
    /// Packets the transport saw lost on the path.
    pub lost: u64,
    pub round_trip: Duration,
    /// The shortest round trip seen on the path: what is above it is
    /// queueing somewhere on the way.
    pub least_round_trip: Duration,
}

/// A datagram could not be handed over.
#[derive(Debug)]
pub enum DatagramError {
    /// Bigger than the path accepts. To be dropped: fragmenting it would
    /// cost more than losing it.
    TooLarge,
    /// The connection is gone.
    Lost(String),
}

impl std::fmt::Display for DatagramError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DatagramError::TooLarge => write!(f, "datagram too large for the path"),
            DatagramError::Lost(e) => write!(f, "connection lost: {e}"),
        }
    }
}

impl std::error::Error for DatagramError {}

impl From<std::io::Error> for EndpointError {
    fn from(e: std::io::Error) -> Self {
        EndpointError::Network(e)
    }
}

/// Settings shared by both ends.
///
/// The window follows the session, since the controller works it out
/// afresh at every ask; the queue cannot, being settled here once and
/// for all, so it is sized on what this end sends and never moves.
/// `Sending` says why the two ends do not get the same one.
fn transport(media: Media, sending: Sending) -> TransportConfig {
    let mut config = TransportConfig::default();
    if sending == Sending::Pictures {
        config.ack_frequency_config(Some(sending_pictures_acks()));
    }
    config.datagram_send_buffer_size(sending.queue());
    config.congestion_controller_factory(Arc::new(MediaController::new(media, sending)));
    config.datagram_receive_buffer_size(Some(RECEIVE_QUEUE));
    config.max_idle_timeout(Some(
        MAXIMUM_IDLE.try_into().expect("idle timeout representable"),
    ));
    config.keep_alive_interval(Some(KEEP_ALIVE_INTERVAL));
    config
}

/// Packets the end that receives the picture takes in before answering
/// for them, past the first.
///
/// Left to the transport, it answers every second packet: at 40 Mb/s,
/// some two thousand five hundred answers a second going the other way.
/// On Wi-Fi each of them waits for its turn on the air like a packet of
/// the picture, and every turn it takes is one the picture does not get.
/// None of them is of any use to the picture, which nothing sends again;
/// the reliable streams lose at most the answer's wait, the transport's
/// usual 25 ms, before what they lost is sent again.
const PACKETS_PER_ANSWER: u32 = 15;

/// What the end that sends the picture asks of the one receiving it:
/// an answer every `PACKETS_PER_ANSWER` packets, or as soon as one is
/// missing, and within the transport's usual delay otherwise.
fn sending_pictures_acks() -> AckFrequencyConfig {
    let mut acks = AckFrequencyConfig::default();
    acks.ack_eliciting_threshold(VarInt::from_u32(PACKETS_PER_ANSWER));
    acks
}

/// The same, on a path of its own: packet discovery finds what it
/// carries, which is the ordinary case of a tunnel opened at an address.
fn transport_discovering(media: Media, sending: Sending) -> Arc<TransportConfig> {
    Arc::new(transport(media, sending))
}

/// The same, on a junction: one packet size, and it never moves.
///
/// A junction changes the road under a connection without the connection
/// knowing, and two roads do not carry the same packet. Discovery would
/// find what the road of the moment carries, and the next road would
/// then be handed packets it cannot take: the transport would see them
/// vanish, decide the path had gone black, and fall back, all of it
/// invisibly and in the middle of a session. So every packet is the
/// smallest QUIC requires of any path at all, which is what every road
/// carries by definition, the relay's included.
///
/// It costs a few dozen bytes a packet on the reliable streams, which
/// carry nothing large. The video was already sized on this floor
/// (`guaranteed_usable_datagram`) and loses nothing.
fn transport_on_a_junction(media: Media, sending: Sending) -> Arc<TransportConfig> {
    let mut config = transport(media, sending);
    config.mtu_discovery_config(None);
    config.initial_mtu(GUARANTEED_MTU);
    Arc::new(config)
}

/// The same, towards a relay: a floor high enough for a whole packet of
/// the tunnel, and discovery above it.
fn transport_towards_a_relay(media: Media, sending: Sending) -> Arc<TransportConfig> {
    let mut config = transport(media, sending);
    config.min_mtu(RELAY_MTU);
    config.initial_mtu(RELAY_MTU);
    Arc::new(config)
}

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// What the end that waits presents, and whom it lets in.
fn server_config(
    identity: &Identity,
    verifier: Arc<dyn rustls::server::danger::ClientCertVerifier>,
    alpn: &[u8],
    transport: Arc<TransportConfig>,
) -> Result<ServerConfig, EndpointError> {
    let mut tls = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| EndpointError::Configuration(e.to_string()))?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![identity.certificate().clone()], identity.key())
        .map_err(|e| EndpointError::Configuration(e.to_string()))?;
    tls.alpn_protocols = vec![alpn.to_vec()];

    let quic =
        QuicServerConfig::try_from(tls).map_err(|e| EndpointError::Configuration(e.to_string()))?;
    let mut config = ServerConfig::with_crypto(Arc::new(quic));
    config.transport_config(transport);
    Ok(config)
}

/// What the end that goes presents, and whom it expects.
fn client_config(
    identity: &Identity,
    peer: Fingerprint,
    alpn: &[u8],
    transport: Arc<TransportConfig>,
) -> Result<ClientConfig, EndpointError> {
    let mut tls = rustls::ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| EndpointError::Configuration(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedPeer::new(peer)))
        .with_client_auth_cert(vec![identity.certificate().clone()], identity.key())
        .map_err(|e| EndpointError::Configuration(e.to_string()))?;
    tls.alpn_protocols = vec![alpn.to_vec()];

    let quic =
        QuicClientConfig::try_from(tls).map_err(|e| EndpointError::Configuration(e.to_string()))?;
    let mut config = ClientConfig::new(Arc::new(quic));
    config.transport_config(transport);
    Ok(config)
}

/// What a tunnel's waiting end presents, and the fingerprints it lets
/// in.
fn pinned_host(
    identity: &Identity,
    allowed: impl Into<AllowedPeers>,
    transport: Arc<TransportConfig>,
) -> Result<ServerConfig, EndpointError> {
    server_config(
        identity,
        Arc::new(PinnedPeer::new(allowed)),
        PROTOCOL,
        transport,
    )
}

/// Binds the socket of an endpoint of our own, and asks the system to
/// hold room for what arrives on it as it does for a junction's.
///
/// The endpoint the transport binds for itself leaves that room at
/// whatever the system felt like, a few dozen kilobytes on Windows: a
/// picture is sent as a burst of a hundred packets or more, and any
/// moment this program is not given the processor costs some of them
/// before anything here can count them.
///
/// An end that goes is bound as the transport binds it for itself, on
/// both IP versions when it listens on version six.
fn bind_with_room(
    listen: SocketAddr,
    going: bool,
) -> Result<(std::net::UdpSocket, Room), EndpointError> {
    use socket2::{Domain, Protocol, Socket, Type};

    let socket = Socket::new(
        Domain::for_address(listen),
        Type::DGRAM,
        Some(Protocol::UDP),
    )?;
    if going && listen.is_ipv6() {
        // Best effort: a system that keeps it to version six is not a
        // reason to refuse.
        let _ = socket.set_only_v6(false);
    }
    socket.bind(&listen.into())?;
    let socket = std::net::UdpSocket::from(socket);
    make_room(&socket);
    let room = room_of(&socket);
    Ok((socket, room))
}

/// Opens the endpoint on the requested path.
fn open(
    listen: SocketAddr,
    server: Option<ServerConfig>,
    path: Path,
) -> Result<(Endpoint, Room), EndpointError> {
    let runtime = quinn::default_runtime()
        .ok_or_else(|| EndpointError::Configuration("no async runtime".to_string()))?;
    let (socket, room) = bind_with_room(listen, server.is_none())?;
    let socket = runtime.wrap_udp_socket(socket)?;
    let socket: Arc<dyn AsyncUdpSocket> = match path {
        Path::Direct => socket,
        Path::Degraded {
            loss_per_thousand,
            lapses,
        } => Arc::new(DegradedPath::new(socket, loss_per_thousand, lapses)),
    };
    let endpoint = Endpoint::new_with_abstract_socket(
        quinn::EndpointConfig::default(),
        server,
        socket,
        runtime,
    )?;
    Ok((endpoint, room))
}

/// Opens a going endpoint on a socket of its own, marked or not.
fn open_marked(listen: SocketAddr, marking: Marking) -> Result<(Endpoint, Room), EndpointError> {
    let runtime = quinn::default_runtime()
        .ok_or_else(|| EndpointError::Configuration("no async runtime".to_string()))?;
    let (socket, room) = bind_with_room(listen, true)?;
    let socket = marking.applied(runtime.wrap_udp_socket(socket)?);
    Ok((open_on(socket, None)?, room))
}

/// Opens the endpoint on a socket somebody else holds: a junction, or
/// the doorway a server puts its relay on.
fn open_on(
    socket: Arc<dyn AsyncUdpSocket>,
    server: Option<ServerConfig>,
) -> Result<Endpoint, EndpointError> {
    let runtime = quinn::default_runtime()
        .ok_or_else(|| EndpointError::Configuration("no async runtime".to_string()))?;
    Ok(Endpoint::new_with_abstract_socket(
        quinn::EndpointConfig::default(),
        server,
        socket,
        runtime,
    )?)
}

/// One end of the tunnel.
///
/// Cloneable, and cheaply: the thing underneath is a handle several
/// owners are meant to hold. What wants that is opening towards a
/// computer's several addresses at once, each attempt on its own task.
#[derive(Clone)]
pub struct TunnelEndpoint {
    endpoint: Endpoint,
    /// What the system holds for the socket this end bound for itself.
    /// Nothing when the socket is somebody else's, a junction's, which
    /// tells it on its own.
    room: Option<Room>,
}

impl TunnelEndpoint {
    /// The end that waits for the other device to connect.
    pub fn host(
        identity: &Identity,
        allowed: impl Into<AllowedPeers>,
        media: impl Into<Media>,
        listen: SocketAddr,
    ) -> Result<Self, EndpointError> {
        Self::host_on_path(identity, allowed, media, listen, Path::Direct)
    }

    /// The same, on a path whose quality is imposed.
    ///
    /// Reserved for the measurement bench: this is how congestion
    /// control is tested without a degraded network at hand.
    pub fn host_on_path(
        identity: &Identity,
        allowed: impl Into<AllowedPeers>,
        media: impl Into<Media>,
        listen: SocketAddr,
        path: Path,
    ) -> Result<Self, EndpointError> {
        let config = pinned_host(
            identity,
            allowed,
            transport_discovering(media.into(), Sending::Pictures),
        )?;
        let (endpoint, room) = open(listen, Some(config), path)?;
        Ok(Self {
            endpoint,
            room: Some(room),
        })
    }

    /// The end that waits, on a junction: reached through a card by the
    /// computers the junction expects, and at its real address by the
    /// others.
    pub fn host_at(
        identity: &Identity,
        allowed: impl Into<AllowedPeers>,
        media: impl Into<Media>,
        junction: &Junction,
    ) -> Result<Self, EndpointError> {
        let config = pinned_host(
            identity,
            allowed,
            transport_on_a_junction(media.into(), Sending::Pictures),
        )?;
        Ok(Self {
            endpoint: open_on(Arc::new(junction.clone()), Some(config))?,
            room: None,
        })
    }

    /// The end a relay waits on: every device is let in, and what
    /// decides is the pass each of them presents afterwards.
    ///
    /// The socket is the doorway the mirror answers on, so one UDP port
    /// serves both.
    pub fn relay_on(
        identity: &Identity,
        media: impl Into<Media>,
        socket: Arc<dyn AsyncUdpSocket>,
    ) -> Result<Self, EndpointError> {
        let config = server_config(
            identity,
            Arc::new(AnyPeer::default()),
            RELAY_PROTOCOL,
            transport_towards_a_relay(media.into(), Sending::Pictures),
        )?;
        Ok(Self {
            endpoint: open_on(socket, Some(config))?,
            room: None,
        })
    }

    /// The end that goes towards the other device.
    pub fn client(
        identity: &Identity,
        peer: Fingerprint,
        media: impl Into<Media>,
        listen: SocketAddr,
    ) -> Result<Self, EndpointError> {
        Self::client_on_path(identity, peer, media, Sending::Inputs, listen, Path::Direct)
    }

    /// The same, on a path whose quality is imposed, and sending what
    /// `sending` says: the measurement bench sends pictures from both
    /// ends, where a session only ever does from one.
    pub fn client_on_path(
        identity: &Identity,
        peer: Fingerprint,
        media: impl Into<Media>,
        sending: Sending,
        listen: SocketAddr,
        path: Path,
    ) -> Result<Self, EndpointError> {
        let config = client_config(
            identity,
            peer,
            PROTOCOL,
            transport_discovering(media.into(), sending),
        )?;
        let (mut endpoint, room) = open(listen, None, path)?;
        endpoint.set_default_client_config(config);
        Ok(Self {
            endpoint,
            room: Some(room),
        })
    }

    /// The end that goes, on a junction: what it connects to is the
    /// card of the computer the junction expects.
    pub fn client_at(
        identity: &Identity,
        peer: Fingerprint,
        media: impl Into<Media>,
        junction: &Junction,
    ) -> Result<Self, EndpointError> {
        let config = client_config(
            identity,
            peer,
            PROTOCOL,
            transport_on_a_junction(media.into(), Sending::Inputs),
        )?;
        let mut endpoint = open_on(Arc::new(junction.clone()), None)?;
        endpoint.set_default_client_config(config);
        Ok(Self {
            endpoint,
            room: None,
        })
    }

    /// The end that goes towards a relay.
    ///
    /// The same machinery as a tunnel, under a protocol name of its own
    /// and on a packet floor of its own: what travels here is a whole
    /// packet of a tunnel, and it has to fit in one piece.
    pub fn towards_the_relay(
        identity: &Identity,
        relay: Fingerprint,
        media: impl Into<Media>,
        sending: Sending,
        marking: Marking,
        listen: SocketAddr,
    ) -> Result<Self, EndpointError> {
        let config = client_config(
            identity,
            relay,
            RELAY_PROTOCOL,
            transport_towards_a_relay(media.into(), sending),
        )?;
        let (mut endpoint, room) = open_marked(listen, marking)?;
        endpoint.set_default_client_config(config);
        Ok(Self {
            endpoint,
            room: Some(room),
        })
    }

    pub fn local_address(&self) -> Result<SocketAddr, EndpointError> {
        Ok(self.endpoint.local_addr()?)
    }

    /// What the system holds for the socket this end bound for itself,
    /// if it did.
    pub fn room(&self) -> Option<Room> {
        self.room
    }

    /// Goes to the remote device.
    ///
    /// The name we ask for is not checked: the fingerprint is what
    /// counts.
    ///
    /// The return only announces half of the authorisation, the host's
    /// by the client. The client's certificate leaves last and is only
    /// judged afterwards; a refused client therefore sees its connection
    /// succeed and then break straight away. A session must never be
    /// announced as established before the first successful exchange.
    pub async fn connect(&self, remote: SocketAddr) -> Result<Connection, EndpointError> {
        let connection = self
            .endpoint
            .connect(remote, "zyrdesk")
            .map_err(|e| EndpointError::Connection(e.to_string()))?
            .await
            .map_err(|e| EndpointError::Connection(e.to_string()))?;
        Ok(Connection::new(connection))
    }

    /// Waits for the remote device to connect, handshake included.
    pub async fn accept(&self) -> Result<Connection, EndpointError> {
        self.accept_knock(|_| true).await?.taken().await
    }

    /// Waits for the next knock, turning away whoever the caller will
    /// not have, and hands it over before the handshake.
    ///
    /// Two reasons, and both belong to a door anybody on the Internet
    /// may knock on. Refusing on the address alone costs nothing, where
    /// refusing after the handshake would already have cost a signature
    /// per knock. And handing the knock over unfinished lets the caller
    /// take the next one at once: a knock that goes quiet halfway
    /// through would otherwise hold up every other for as long as a
    /// connection takes to give up.
    pub async fn accept_knock(
        &self,
        allowed: impl Fn(SocketAddr) -> bool,
    ) -> Result<Knocking, EndpointError> {
        loop {
            let incoming = self.endpoint.accept().await.ok_or(EndpointError::Closed)?;
            if !allowed(incoming.remote_address()) {
                incoming.refuse();
                continue;
            }
            return Ok(Knocking(incoming));
        }
    }

    /// Waits for the connections in progress to end.
    pub async fn close(&self) {
        self.endpoint.close(0u32.into(), b"end of session");
        self.endpoint.wait_idle().await;
    }
}

/// A device that has knocked and is still shaking hands.
pub struct Knocking(quinn::Incoming);

impl Knocking {
    /// Where it knocked from, known before anything is agreed.
    pub fn from(&self) -> SocketAddr {
        self.0.remote_address()
    }

    /// Waits for the handshake to finish.
    ///
    /// A refusal names where it came from: nothing of it survives the
    /// failure, and without the address « somebody was turned away »
    /// reads exactly like « nobody came ».
    pub async fn taken(self) -> Result<Connection, EndpointError> {
        let from = self.from();
        let connection = self
            .0
            .await
            .map_err(|e| EndpointError::Connection(format!("{from}: {e}")))?;
        Ok(Connection::new(connection))
    }
}

/// Connection established with the remote device.
#[derive(Clone)]
pub struct Connection {
    inner: quinn::Connection,
}

impl Connection {
    fn new(inner: quinn::Connection) -> Self {
        Self { inner }
    }

    /// Where the other end of this connection is: a place on a network,
    /// or the card of a computer reached through a junction.
    ///
    /// Written the plain way, whatever the socket speaks: on one that
    /// speaks IPv6, the transport writes an IPv4 address in its mapped
    /// form, which nobody else does.
    pub fn remote_address(&self) -> SocketAddr {
        let remote = self.inner.remote_address();
        SocketAddr::new(remote.ip().to_canonical(), remote.port())
    }

    /// The fingerprint of the certificate the other end presented.
    ///
    /// Known to both ends of a tunnel in advance, and to nobody in
    /// advance at a relay, which is the one place this is read: a device
    /// arrives unannounced, and its certificate is what says whose pass
    /// it may present. TLS has already proven it holds that key.
    pub fn peer_fingerprint(&self) -> Option<Fingerprint> {
        let presented = self.inner.peer_identity()?;
        let chain = presented.downcast::<Vec<CertificateDer<'static>>>().ok()?;
        Some(Fingerprint::of(chain.first()?))
    }

    /// Payload one datagram can carry on the current path.
    ///
    /// It moves with path discovery: this is what decides the packet
    /// size we ask the engine for.
    pub fn usable_datagram(&self) -> Option<u16> {
        self.inner
            .max_datagram_size()
            .map(|size| u16::try_from(size).unwrap_or(u16::MAX))
    }

    /// Payload one datagram is certain to carry for the whole life of
    /// this connection.
    ///
    /// Not what the path offers at this instant: what it can never stop
    /// offering. The two are very different, and the difference is a
    /// session that freezes.
    ///
    /// The transport probes upwards for a bigger packet, and when those
    /// bigger packets start disappearing it decides the path has stopped
    /// carrying them and drops straight back to the smallest packet QUIC
    /// requires of any path at all. That happens a second or two into a
    /// session, on exactly the paths where it matters: a private tunnel
    /// carried inside another one, where the first probe gets through
    /// and nothing does once real video is flowing.
    ///
    /// The engine cannot follow. It is told a packet size once, as it
    /// starts, and keeps it for the whole session. Sized on the
    /// measurement of the moment, every video packet became too large to
    /// send the instant the transport dropped back, and every one of
    /// them was thrown away. The connection went on perfectly, the
    /// control channel with it, and the picture simply stopped: the
    /// worst shape a failure can take, because nothing anywhere says it
    /// happened.
    ///
    /// So the size is taken from the floor rather than the ceiling. What
    /// it costs is a few more packets for the same picture on a path
    /// that would have carried larger ones. What it buys is a session
    /// that cannot be killed by the path narrowing under it.
    pub fn guaranteed_usable_datagram(&self) -> Option<u16> {
        let usable = self.usable_datagram()?;
        // What the transport spends on its own headers. Measured rather
        // than worked out: it depends on the length of the connection
        // identifiers and on what the far end announced, and it does not
        // change with the size of the packet carrying it.
        let overhead = self.inner.stats().path.current_mtu.checked_sub(usable)?;
        GUARANTEED_MTU.checked_sub(overhead)
    }

    pub fn round_trip(&self) -> Duration {
        self.inner.rtt()
    }

    /// What the path is doing, read in one go.
    ///
    /// Together and not one call at a time, because these numbers are
    /// only worth anything beside each other: room left with nothing
    /// dropped is a healthy path, the same room with packets dropped is
    /// a session whose picture has stopped, and neither reads as
    /// anything on its own.
    pub fn carrying(&self) -> Carrying {
        let stats = self.inner.stats();
        Carrying {
            usable_datagram: self.usable_datagram().unwrap_or(0),
            narrowings: stats.path.black_holes_detected,
            sent: stats.frame_tx.datagram,
            lost: stats.path.lost_packets,
            window: stats.path.cwnd,
            round_trip: stats.path.rtt,
        }
    }

    /// What went over the path so far.
    pub fn traffic(&self) -> Traffic {
        let stats = self.inner.stats();
        Traffic {
            packets_sent: stats.udp_tx.datagrams,
            sends: stats.udp_tx.ios,
            packets_received: stats.udp_rx.datagrams,
            receives: stats.udp_rx.ios,
            lost: stats.path.lost_packets,
            round_trip: stats.path.rtt,
            least_round_trip: stats.path.min_rtt,
        }
    }

    /// Datagrams that actually went out on the network.
    ///
    /// To compare against the number of datagrams handed over: the
    /// difference is what the transport dropped from its send queue for
    /// want of room. It does so silently, sacrificing the oldest, which
    /// is the right call for video but is still a loss that has to be
    /// told apart from the network's.
    pub fn datagrams_sent(&self) -> u64 {
        self.inner.stats().frame_tx.datagram
    }

    /// Packets the transport itself observed as lost on the path.
    pub fn packets_lost(&self) -> u64 {
        self.inner.stats().path.lost_packets
    }

    /// Opens a reliable stream towards the peer.
    pub async fn open_stream(&self) -> Result<(SendStream, RecvStream), EndpointError> {
        self.inner.open_bi().await.map_err(how_it_ended)
    }

    /// Waits for a reliable stream the peer opens.
    pub async fn accept_stream(&self) -> Result<(SendStream, RecvStream), EndpointError> {
        self.inner.accept_bi().await.map_err(how_it_ended)
    }

    /// Room left in the queue of datagrams waiting to go out.
    ///
    /// Handing over more than this makes the transport throw the oldest
    /// away, which is the right call and still a loss: it is the only
    /// place where a packet the engine produced disappears without
    /// anything anywhere saying so.
    pub fn send_queue_room(&self) -> usize {
        self.inner.datagram_send_buffer_space()
    }

    /// Hands over a datagram, with no promise of delivery or order.
    ///
    /// When the send queue is full, the transport makes room by dropping
    /// the oldest: a stale frame is worth nothing.
    pub fn send_datagram(&self, payload: Bytes) -> Result<(), DatagramError> {
        self.inner.send_datagram(payload).map_err(|e| match e {
            quinn::SendDatagramError::TooLarge => DatagramError::TooLarge,
            other => DatagramError::Lost(other.to_string()),
        })
    }

    /// Waits for a datagram from the peer.
    pub async fn read_datagram(&self) -> Result<Bytes, EndpointError> {
        self.inner.read_datagram().await.map_err(how_it_ended)
    }

    /// Waits for the connection to break.
    pub async fn closed(&self) {
        self.inner.closed().await;
    }

    /// Shows the far end out, saying nothing.
    ///
    /// The ordinary end of a session, and the one the far end reads back
    /// as [`EndpointError::Ended`] rather than as a fault.
    pub fn close(&self) {
        self.inner.close(0u32.into(), b"");
    }

    /// A number that tells this connection from another, for as long as
    /// it lives: two connections of one device, one replacing the other,
    /// are otherwise indistinguishable.
    pub fn stable_id(&self) -> usize {
        self.inner.stable_id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::congestion::MediaProfile;

    /// Past this, a connection that should have broken has not.
    const PATIENCE: Duration = Duration::from_secs(5);

    fn local() -> SocketAddr {
        "127.0.0.1:0".parse().unwrap()
    }

    /// Both ends and their connection, kept alive together.
    struct Pair {
        _host: TunnelEndpoint,
        _client: TunnelEndpoint,
        host_side: Connection,
        client_side: Connection,
    }

    /// Brings both ends up and puts them in touch.
    async fn pair() -> Pair {
        let host_identity = Identity::generate().unwrap();
        let client_identity = Identity::generate().unwrap();
        let profile = MediaProfile::default();

        let host = TunnelEndpoint::host(
            &host_identity,
            client_identity.fingerprint(),
            profile,
            local(),
        )
        .unwrap();
        let address = host.local_address().unwrap();
        let client = TunnelEndpoint::client(
            &client_identity,
            host_identity.fingerprint(),
            profile,
            local(),
        )
        .unwrap();

        let (host_side, client_side) = tokio::join!(host.accept(), client.connect(address));
        Pair {
            _host: host,
            _client: client,
            host_side: host_side.unwrap(),
            client_side: client_side.unwrap(),
        }
    }

    #[tokio::test]
    async fn an_end_of_our_own_holds_more_room_than_a_plain_socket_gets() {
        let plain = std::net::UdpSocket::bind(local()).unwrap();
        let by_default = room_of(&plain);
        let host = TunnelEndpoint::host(
            &Identity::generate().unwrap(),
            Identity::generate().unwrap().fingerprint(),
            MediaProfile::default(),
            local(),
        )
        .unwrap();
        let room = host.room().expect("it bound its own socket");
        assert!(
            room.arriving > by_default.arriving,
            "{} bytes held, {} by default",
            room.arriving,
            by_default.arriving
        );
        assert!(
            room.leaving > by_default.leaving,
            "{} bytes held of what leaves, {} by default",
            room.leaving,
            by_default.leaving
        );
    }

    impl Pair {
        /// Sends a word on a reliable stream and reads it at the far end.
        ///
        /// What tells a connection still carries: a stream is answered
        /// for and sent again until it arrives, where a datagram is
        /// allowed to vanish on the way.
        async fn word_across(&self, word: &'static [u8]) -> Vec<u8> {
            let receiver = self.host_side.clone();
            let waiting = tokio::spawn(async move {
                let (_, mut reading) = receiver.accept_stream().await.unwrap();
                reading.read_to_end(64).await.unwrap()
            });

            let (mut writing, _) = self.client_side.open_stream().await.unwrap();
            writing.write_all(word).await.unwrap();
            writing.finish().unwrap();

            waiting.await.unwrap()
        }
    }

    #[tokio::test]
    async fn two_devices_that_know_each_other_connect() {
        let pair = pair().await;
        assert!(pair.client_side.usable_datagram().is_some());
        assert!(pair.host_side.usable_datagram().is_some());
    }

    /// A picture datagram worth sending: below this, a key frame takes
    /// hundreds more of them, and each one costs its headers.
    const A_PICTURE_DATAGRAM: u16 = 1024;

    #[tokio::test]
    async fn the_usable_datagram_allows_a_video_packet() {
        let pair = pair().await;
        let usable = pair.client_side.usable_datagram().unwrap();
        let budget =
            crate::mtu::datagram_budget(usable).expect("a local path must allow a datagram");
        assert!(budget >= A_PICTURE_DATAGRAM, "{budget}");
    }

    #[tokio::test]
    async fn the_room_promised_is_never_more_than_the_room_of_the_moment() {
        // The datagram size the engine is told holds for the whole
        // session, while the road, for its part, can narrow along the
        // way: the transport then falls back to the guaranteed floor. A
        // size taken from the measurement of the moment then no longer
        // got through at all, and the picture froze with nothing saying
        // so.
        let pair = pair().await;
        let now = pair.client_side.usable_datagram().unwrap();
        let promised = pair.client_side.guaranteed_usable_datagram().unwrap();
        assert!(
            promised <= now,
            "{promised} promised against {now} measured"
        );
        // And enough of it is left for a real video packet, or the
        // caution would only serve to refuse sessions.
        let budget = crate::mtu::datagram_budget(promised).expect("the floor must stay usable");
        assert!(
            budget >= A_PICTURE_DATAGRAM,
            "{budget} bytes a datagram (promised {promised}, measured {now})"
        );
    }

    #[tokio::test]
    async fn a_datagram_crosses_the_tunnel() {
        let pair = pair().await;
        pair.client_side
            .send_datagram(Bytes::from_static(b"frame"))
            .unwrap();
        let received = pair.host_side.read_datagram().await.unwrap();
        assert_eq!(&received[..], b"frame");
    }

    #[tokio::test]
    async fn a_session_the_far_end_closes_reads_as_an_end_and_not_as_a_fault() {
        // What the computer being watched sees when the person closes
        // their session: the other end hangs up, with no code and
        // without a word. Read as a fault, every ordinary end of a
        // session was written as "connection failed" in its journal,
        // and a real fault could no longer be told apart from anything
        // there.
        let pair = pair().await;
        drop(pair.client_side);
        let ended = tokio::time::timeout(PATIENCE, pair.host_side.read_datagram()).await;
        assert!(matches!(ended, Ok(Err(EndpointError::Ended))), "{ended:?}");
    }

    #[tokio::test]
    async fn a_datagram_bigger_than_the_path_is_refused() {
        let pair = pair().await;
        let huge = Bytes::from(vec![0u8; 64 * 1024]);
        assert!(matches!(
            pair.client_side.send_datagram(huge),
            Err(DatagramError::TooLarge)
        ));
    }

    #[tokio::test]
    async fn a_burst_bigger_than_the_send_queue_leaves_the_connection_alive() {
        // A key frame leaves in one block, and the pump pushes it faster
        // than the transport puts it on the wire: the send queue
        // overflows at every key frame, on the best of networks. What
        // overflows is thrown away, and that is intended. What must never
        // happen is the connection itself going down with it, and that is
        // what a transport whose queue accounting goes off the rails
        // does: the session dies without a single journal line saying
        // why.
        let pair = pair().await;
        let room = pair.client_side.guaranteed_usable_datagram().unwrap() as usize;
        let packet = Bytes::from(vec![0u8; room]);

        // No waiting in the loop: nothing leaves while it runs, so
        // the queue overflows several times.
        for _ in 0..(Sending::Pictures.queue() / room * 8) {
            pair.client_side.send_datagram(packet.clone()).unwrap();
        }

        // What must survive is the connection, not the packets. A
        // datagram sent after a burst made to overflow everything has
        // every reason to get lost, and asking for it would be asking
        // the transport for a promise it does not make: it is a
        // reliable stream that says whether the connection is still
        // there.
        let said = tokio::time::timeout(PATIENCE, pair.word_across(b"after")).await;
        assert_eq!(
            said.expect("the connection did not survive the burst"),
            b"after"
        );
    }

    #[tokio::test]
    async fn the_end_receiving_the_picture_answers_for_many_packets_at_once() {
        // On Wi-Fi every answer takes its turn on the air like a packet of
        // the picture: answering every second packet took turns from the
        // picture by the thousand each second.
        let pair = pair().await;
        let room = pair.host_side.guaranteed_usable_datagram().unwrap() as usize;
        let packet = Bytes::from(vec![0u8; room]);
        // One at a time, as a road narrower than this computer delivers
        // them: packets that arrive together are answered together
        // whatever is asked.
        const PACKETS: u64 = 300;
        let before = pair.client_side.traffic().packets_sent;
        for _ in 0..PACKETS {
            pair.host_side.send_datagram(packet.clone()).unwrap();
            tokio::time::timeout(PATIENCE, pair.client_side.read_datagram())
                .await
                .expect("the packet arrives")
                .unwrap();
            // Half a millisecond apart: a sleep of a millisecond takes a
            // whole tick of the system's clock on Windows, past the delay
            // within which an answer goes anyway.
            let apart = std::time::Instant::now();
            while apart.elapsed() < Duration::from_micros(500) {
                std::hint::spin_loop();
            }
        }
        let answers = pair.client_side.traffic().packets_sent - before;
        assert!(
            answers * 8 < PACKETS,
            "{answers} packets sent back for {PACKETS} received"
        );
    }

    #[tokio::test]
    async fn a_reliable_stream_crosses_the_tunnel() {
        let pair = pair().await;
        assert_eq!(pair.word_across(b"negotiation").await, b"negotiation");
    }

    #[tokio::test]
    async fn an_unknown_device_is_refused() {
        let host_identity = Identity::generate().unwrap();
        let expected_identity = Identity::generate().unwrap();
        let intruder_identity = Identity::generate().unwrap();
        let profile = MediaProfile::default();

        // The host expects one device and one only.
        let host = TunnelEndpoint::host(
            &host_identity,
            expected_identity.fingerprint(),
            profile,
            local(),
        )
        .unwrap();
        let address = host.local_address().unwrap();
        let intruder = TunnelEndpoint::client(
            &intruder_identity,
            host_identity.fingerprint(),
            profile,
            local(),
        )
        .unwrap();

        let (host_side, attempt) = tokio::join!(host.accept(), intruder.connect(address));
        assert!(host_side.is_err(), "the host accepted an unknown device");

        // The intruder may briefly have believed its connection was up:
        // it presents its certificate last and only learns of the refusal
        // when the connection breaks. Nothing will have travelled.
        if let Ok(connection) = attempt {
            let broken = tokio::time::timeout(PATIENCE, connection.closed()).await;
            assert!(broken.is_ok(), "the intruder kept its connection");
        }
    }

    #[tokio::test]
    async fn an_impersonated_host_is_refused() {
        let host_identity = Identity::generate().unwrap();
        let client_identity = Identity::generate().unwrap();
        let other_identity = Identity::generate().unwrap();
        let profile = MediaProfile::default();

        let host = TunnelEndpoint::host(
            &host_identity,
            client_identity.fingerprint(),
            profile,
            local(),
        )
        .unwrap();
        let address = host.local_address().unwrap();
        // The client expects a fingerprint the host cannot present.
        let client = TunnelEndpoint::client(
            &client_identity,
            other_identity.fingerprint(),
            profile,
            local(),
        )
        .unwrap();

        let (_, attempt) = tokio::join!(host.accept(), client.connect(address));
        assert!(attempt.is_err(), "the client accepted an impersonated host");
    }
}
