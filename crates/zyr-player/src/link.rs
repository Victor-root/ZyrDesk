//! The player's end of the local link, on a small runtime of its own.
//!
//! One thread reads the link and sorts what arrives: the control
//! stream is read here, the video and sound datagrams go on to their
//! threads, and what the service says of the tunnel goes to the
//! measures. Everything the player says to the engine leaves from here
//! too, in the order it was said, with nothing held back to be grouped:
//! what is already waiting when a message leaves goes with it, nothing
//! more. The one exception is a mouse faster than anything that could
//! follow it, see [`BETWEEN_MOVES`].
//!
//! The media threads are never kept waiting by the link: a datagram
//! finding its thread behind is dropped and counted rather than queued
//! without end.

use std::io;
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use zyr_link::{Channel, Link, LinkWriter};
use zyr_media::MEDIA_VERSION;
use zyr_media::WireError;
use zyr_media::clock::Clock;
use zyr_media::codec::CodecSet;
use zyr_media::control::{ByeReason, ControlReader, ToEngine, ToPlayer, Wanted};
use zyr_media::input::{InputEvent, Outgoing};
use zyr_media::pointer::{Gathering, PointerPicture};
use zyr_media::road::{Arrival, Road};
use zyr_media::service;
use zyr_media::trace::Steps;
use zyr_proto::fact::Fact;
use zyr_proto::log::{Log, Seldom};

use crate::pointer::FarPointer;
use crate::stats::Tally;
use crate::tallies::{LinkTallies, Tallies};
use crate::video::{Crossed, Recover, VideoInput};
use crate::{Ending, Event, Events, lock};

/// How long the link may take to be reached. It is on this computer and
/// answers at once; this only bounds a service stuck elsewhere.
const CONNECT_WITHIN: Duration = Duration::from_secs(5);

/// How often the engine's clock is asked for.
const PING_EVERY: Duration = Duration::from_millis(500);

/// How long the last words to the engine may take to leave once the
/// session is over.
const FLUSH_WITHIN: Duration = Duration::from_secs(1);

/// How long the video thread may take to let go of the window once the
/// session is over.
const LET_GO_WITHIN: Duration = Duration::from_secs(2);

/// Control messages gathered into one frame of the link at most, in
/// bytes: whatever is waiting, up to this.
const GATHERED: usize = 64 * 1024;

/// How close together two messages made of nothing but mouse movement
/// may leave.
///
/// A mouse reports up to eight thousand times a second, and each report
/// sent alone is a packet for both services and a turn for the far
/// computer's own input queue, for a picture drawn a few hundred times a
/// second at most. Reports closer than this are added up instead. It is
/// half the period of an ordinary fast mouse, which is never kept
/// waiting; and a key, a button or the wheel takes with it at once what
/// was waiting.
const BETWEEN_MOVES: Duration = Duration::from_micros(500);

/// How often what the road did is written down, while pictures come.
const ROAD_EVERY: Duration = Duration::from_secs(1);

/// What the person's side asks of the player.
#[derive(Debug)]
pub enum Order {
    Change(Wanted),
    Input(InputEvent),
    /// The keyboard repeating a key held down.
    Repeat {
        scancode: u8,
        extended: bool,
    },
    ReleaseEverything,
    Resize {
        width: u32,
        height: u32,
    },
    Stop,
}

/// What the video thread asks of the link.
#[derive(Debug)]
pub enum Inner {
    /// The decoder is ready: the codecs it decodes.
    Hello(CodecSet),
    Recover(Recover),
    /// How a picture crossed the road.
    Crossed(Crossed),
    /// Nothing can be shown: the session ends, for this reason.
    Failed(Fact),
}

/// Everything the link thread works with.
pub struct Parts {
    pub name: String,
    pub wanted: Wanted,
    pub orders: UnboundedReceiver<Order>,
    pub inner: UnboundedReceiver<Inner>,
    pub video: SyncSender<VideoInput>,
    pub audio: SyncSender<Bytes>,
    /// Where the newest size of the surface waits for the video thread.
    pub size: Arc<Mutex<Option<(u32, u32)>>>,
    pub clock: Clock,
    pub tally: Arc<Mutex<Tally>>,
    pub tallies: Arc<Mutex<Tallies>>,
    /// Where the codecs the engine can encode are kept once it says.
    pub encodable: Arc<Mutex<Option<CodecSet>>>,
    /// Where what the far pointer looks like is kept.
    pub far_pointer: Arc<Mutex<FarPointer>>,
    pub events: Arc<Events>,
    /// Held for as long as the session lasts: the stats thread stops when
    /// it goes.
    pub stats_stop: std::sync::mpsc::Sender<()>,
    pub log: Log,
}

/// The link thread: reaches the link, says whether it could on
/// `connected`, then carries the session until it ends.
pub fn run(parts: Parts, connected: SyncSender<io::Result<()>>) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            let _ = connected.send(Err(e));
            return;
        }
    };
    runtime.block_on(async move {
        let reached = tokio::time::timeout(CONNECT_WITHIN, zyr_link::connect(&parts.name))
            .await
            .unwrap_or_else(|_| {
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the local link does not answer",
                ))
            });
        match reached {
            Ok(link) => {
                parts
                    .log
                    .write(&format!("connected to the engine through {}", parts.name));
                let _ = connected.send(Ok(()));
                session(link, parts).await;
            }
            Err(e) => {
                parts.log.write(&format!(
                    "the link {} could not be reached: {e}",
                    parts.name
                ));
                let _ = connected.send(Err(e));
            }
        }
    });
}

/// Where a session stands, as the link sees it.
struct Session {
    wanted: Wanted,
    /// What the road between the two computers bears.
    road: Road,
    hello_sent: bool,
    outgoing: Outgoing,
    control: ControlReader<ToPlayer>,
    /// The last notice from the engine, which a fatal goodbye explains.
    last_notice: Option<Fact>,
    relayed: Option<bool>,
    counters: LinkTallies,
    out: UnboundedSender<ToEngine>,
    video: SyncSender<VideoInput>,
    audio: SyncSender<Bytes>,
    size: Arc<Mutex<Option<(u32, u32)>>>,
    clock: Clock,
    tally: Arc<Mutex<Tally>>,
    tallies: Arc<Mutex<Tallies>>,
    encodable: Arc<Mutex<Option<CodecSet>>>,
    far_pointer: Arc<Mutex<FarPointer>>,
    /// The pieces of the far pointer's picture arrived so far.
    gathering: Gathering,
    events: Arc<Events>,
    /// How evenly the pointer's positions leave, which is how evenly the
    /// far screen can follow it.
    pointer: Steps,
    hushed: Hushed,
    log: Log,
}

#[derive(Default)]
struct Hushed {
    video_crowded: Seldom,
    sound_crowded: Seldom,
    too_early: Seldom,
    unreadable: Seldom,
    pointer_drawn: Seldom,
}

async fn session(link: Link, parts: Parts) {
    let Parts {
        wanted,
        mut orders,
        mut inner,
        video,
        audio,
        size,
        clock,
        tally,
        tallies,
        encodable,
        far_pointer,
        events,
        stats_stop,
        log,
        ..
    } = parts;
    let (mut reader, writer) = link.split();
    let (out, pending) = unbounded_channel();
    let writing = tokio::spawn(write(writer, pending, log.clone()));
    let mut session = Session {
        wanted,
        road: Road::new(wanted.bitrate_kbps, wanted.fps),
        hello_sent: false,
        outgoing: Outgoing::new(),
        control: ControlReader::new(),
        last_notice: None,
        relayed: None,
        counters: LinkTallies::default(),
        out,
        video,
        audio,
        size,
        clock,
        tally,
        tallies,
        encodable,
        far_pointer,
        gathering: Gathering::default(),
        events,
        pointer: Steps::default(),
        hushed: Hushed::default(),
        log,
    };
    let mut ping = tokio::time::interval(PING_EVERY);
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut road_said = tokio::time::interval(ROAD_EVERY);
    road_said.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let ending = loop {
        tokio::select! {
            frame = reader.next() => match frame {
                Ok(Some((channel, payload))) => {
                    if let Some(ending) = session.arrived(channel, payload) {
                        break ending;
                    }
                }
                Ok(None) => {
                    session.log.write("the link closed");
                    break Ending::LinkLost;
                }
                Err(e) => {
                    session.log.write(&format!("the link broke: {e}"));
                    break Ending::LinkLost;
                }
            },
            order = orders.recv() => {
                // Every handle of the player let go of is a stop too.
                if let Some(ending) = session.order(order.unwrap_or(Order::Stop)) {
                    break ending;
                }
            }
            Some(asked) = inner.recv() => {
                if let Some(ending) = session.inner(asked) {
                    break ending;
                }
            }
            _ = ping.tick(), if session.hello_sent => {
                let sent_us = session.clock.now();
                session.say(ToEngine::Ping { sent_us });
            }
            _ = road_said.tick() => session.road_said(),
        }
    };
    session.log.write(&format!("session over: {ending:?}"));
    let Session {
        out,
        video,
        audio,
        events,
        log,
        ..
    } = session;
    // The media threads stop once nothing more comes to them.
    drop((video, audio));
    // The last words to the engine leave before the link closes, unless
    // the service has stopped reading it.
    drop(out);
    if tokio::time::timeout(FLUSH_WITHIN, writing).await.is_err() {
        log.write("the last messages to the engine could not leave in time");
    }
    // The end is told once the video thread has let go of the window,
    // which it has when it lets go of its end of `inner`: the window may
    // be destroyed as soon as it hears the end.
    let let_go = async { while inner.recv().await.is_some() {} };
    if tokio::time::timeout(LET_GO_WITHIN, let_go).await.is_err() {
        log.write("the video thread did not let go of the window in time");
    }
    events.end(ending);
    drop(stats_stop);
}

impl Session {
    /// A frame from the link. The end of the session, if it says so.
    fn arrived(&mut self, channel: Channel, payload: Bytes) -> Option<Ending> {
        match channel {
            Channel::Control => {
                self.control.feed(&payload);
                while let Some(message) = self.control.next() {
                    let ending = match message {
                        Ok(message) => self.heard(message),
                        Err(e) => self.unreadable(e),
                    };
                    if ending.is_some() {
                        return ending;
                    }
                }
            }
            Channel::Video => {
                let arrived = Instant::now();
                self.road.datagram(payload.len(), arrived);
                let datagram = VideoInput::Datagram {
                    datagram: payload,
                    arrived,
                };
                if let Err(refused) = self.video.try_send(datagram) {
                    self.video_refused(refused);
                }
            }
            Channel::Audio => {
                if let Err(refused) = self.audio.try_send(payload) {
                    self.audio_refused(refused);
                }
            }
            Channel::Service => self.heard_from_service(&payload),
        }
        None
    }

    fn heard(&mut self, message: ToPlayer) -> Option<Ending> {
        match message {
            ToPlayer::Welcome {
                version,
                encodable,
                display_width,
                display_height,
            } => {
                self.log.write(&format!(
                    "the engine answers in version {version}, encodes {}, films a screen of \
                     {display_width}x{display_height}",
                    names(encodable)
                ));
                *lock(&self.encodable) = Some(encodable);
            }
            ToPlayer::Streaming {
                stream,
                codec,
                width,
                height,
                fps,
            } => {
                self.log.write(&format!(
                    "stream {stream}: {} {width}x{height} at {fps} fps",
                    codec.name()
                ));
                self.road.fps(fps);
                let (width, height) = (u32::from(width), u32::from(height));
                lock(&self.tally).streaming(codec, width, height);
                self.events.say(Event::Streaming {
                    codec,
                    width,
                    height,
                });
            }
            ToPlayer::Pong { sent_us, host_us } => {
                lock(&self.tally).pong(Instant::now(), sent_us, host_us);
            }
            ToPlayer::Notice { kind, fact } => {
                self.log
                    .write(&format!("notice from the engine ({kind:?}): {fact}"));
                self.last_notice = Some(fact.clone());
                self.events.say(Event::Notice(fact));
            }
            ToPlayer::Still { stream, frame } => {
                // Dropped with the thread behind: its picture is then
                // not current anyway.
                let _ = self.video.try_send(VideoInput::Still { stream, frame });
            }
            ToPlayer::PointerNamed => self.far_pointer(None),
            ToPlayer::PointerPiece {
                total,
                offset,
                bytes,
            } => match self.gathering.take(total, offset, &bytes) {
                Ok(Some(picture)) => self.far_pointer(Some(picture)),
                Ok(None) => {}
                Err(e) => return self.unreadable(e),
            },
            ToPlayer::Bye { reason } => {
                self.log
                    .write(&format!("the engine says goodbye: {reason:?}"));
                return Some(match reason {
                    ByeReason::Asked | ByeReason::ServiceStop => Ending::HostLeft,
                    ByeReason::Fatal => Ending::EngineFailed(
                        self.last_notice
                            .take()
                            .unwrap_or_else(|| Fact::new("engine.stopped")),
                    ),
                });
            }
        }
        None
    }

    /// The far pointer is now this picture, or one of the system's own
    /// shapes.
    fn far_pointer(&mut self, picture: Option<PointerPicture>) {
        if let Some(picture) = &picture {
            let log = &self.log;
            self.hushed
                .pointer_drawn
                .note(log, Instant::now(), |times| {
                    format!(
                        "the far pointer is drawn by its program: {}x{} {:?}, its picture came \
                     ({times} since last said)",
                        picture.width, picture.height, picture.kind
                    )
                });
        }
        lock(&self.far_pointer).set(picture);
        self.events.say(Event::PointerChanged);
    }

    /// A control message that could not be read. The stream cannot go
    /// on when its framing is lost, nor with an engine of another
    /// version; anything else costs that message alone.
    fn unreadable(&mut self, error: WireError) -> Option<Ending> {
        self.counters.unreadable += 1;
        self.publish();
        match error {
            WireError::Framing => {
                self.log
                    .write("the control stream from the engine lost its framing");
                Some(Ending::EngineFailed(Fact::new("engine.unreadable")))
            }
            WireError::Version(version) => {
                self.log.write(&format!(
                    "the engine speaks version {version}, this player {MEDIA_VERSION}"
                ));
                Some(Ending::EngineFailed(
                    Fact::new("engine.version_differs")
                        .with("here", MEDIA_VERSION)
                        .with("there", version),
                ))
            }
            other => {
                let log = &self.log;
                self.hushed.unreadable.note(log, Instant::now(), |times| {
                    format!("control message from the engine unreadable: {other} ({times} since last said)")
                });
                None
            }
        }
    }

    fn heard_from_service(&mut self, payload: &[u8]) {
        match service::ToPlayer::decode(payload) {
            Ok(service::ToPlayer::Tunnel { rtt_us, relayed }) => {
                lock(&self.tally).tunnel(Instant::now(), rtt_us);
                if self.relayed != Some(relayed) {
                    self.relayed = Some(relayed);
                    self.log.write(if relayed {
                        "the tunnel goes through the relay"
                    } else {
                        "the tunnel goes straight to the host"
                    });
                }
            }
            Err(e) => {
                self.counters.unreadable += 1;
                self.publish();
                let log = &self.log;
                self.hushed.unreadable.note(log, Instant::now(), |times| {
                    format!("message from the service unreadable: {e} ({times} since last said)")
                });
            }
        }
    }

    fn order(&mut self, order: Order) -> Option<Ending> {
        match order {
            Order::Change(wanted) => {
                self.wanted = wanted;
                // The engine forgets the road's ceiling with it.
                self.road.wanted(wanted.bitrate_kbps);
                // Before the hello, the hello itself carries it.
                if self.hello_sent {
                    self.log
                        .write(&format!("asking for {}", described(&wanted)));
                    self.say(ToEngine::Change { wanted });
                }
            }
            Order::Input(event) => {
                if !self.early() {
                    match self.outgoing.pass(event) {
                        Some(event) => self.input(event),
                        None => {
                            self.counters.pressed_again += 1;
                            self.publish();
                        }
                    }
                }
            }
            Order::Repeat { scancode, extended } => {
                if !self.early() {
                    let event = self.outgoing.pass_repeat(scancode, extended);
                    self.input(event);
                }
            }
            Order::ReleaseEverything => {
                for event in self.outgoing.release_everything() {
                    self.input(event);
                }
            }
            Order::Resize { width, height } => {
                *lock(&self.size) = Some((width, height));
                // A wake-up only: a thread too busy to take it reads the
                // size on its next turn anyway.
                let _ = self.video.try_send(VideoInput::Resized);
            }
            Order::Stop => {
                self.say(ToEngine::Bye);
                return Some(Ending::Asked);
            }
        }
        None
    }

    fn inner(&mut self, asked: Inner) -> Option<Ending> {
        match asked {
            Inner::Hello(decodable) => {
                self.log.write(&format!(
                    "hello to the engine: {}, decodes {}",
                    described(&self.wanted),
                    names(decodable)
                ));
                self.say(ToEngine::Hello {
                    version: MEDIA_VERSION,
                    wanted: self.wanted,
                    decodable,
                });
                self.hello_sent = true;
            }
            Inner::Recover(Recover { stream, frame }) => {
                self.say(ToEngine::Recover { stream, frame });
            }
            Inner::Crossed(crossed) => self.crossed(crossed),
            Inner::Failed(reason) => {
                self.say(ToEngine::Bye);
                return Some(Ending::EngineFailed(reason));
            }
        }
        None
    }

    /// Weighs how a picture crossed the road, and asks the engine to keep
    /// under what the road bears when that changed.
    fn crossed(&mut self, crossed: Crossed) {
        match crossed {
            Crossed::Whole {
                sent_us,
                first,
                last,
                key,
                bytes,
            } => self.road.whole(Arrival {
                sent_us,
                first_us: self.clock.micros(first),
                last_us: self.clock.micros(last),
                at: last,
                key,
                bytes,
            }),
            Crossed::Lost(at) => self.road.lost(at),
        }
        let Some(ceiling) = self.road.decide(Instant::now()) else {
            return;
        };
        self.log.write(&format!(
            "{}: {}, with {} kb/s arriving",
            ceiling.because,
            match ceiling.kbps {
                Some(kbps) => format!("the host is asked to keep under {kbps} kb/s"),
                None => format!(
                    "the host is asked for the {} kb/s chosen again",
                    self.wanted.bitrate_kbps
                ),
            },
            ceiling.arrived_kbps
        ));
        self.say(ToEngine::Ceiling { kbps: ceiling.kbps });
    }

    /// Writes down what the road did since the last time, if pictures
    /// came.
    fn road_said(&mut self) {
        let reading = self.road.reading(Instant::now());
        if reading.pictures > 0 {
            self.log.debug(&format!("road: {reading}"));
        }
    }

    /// Input before the hello: nothing is shown yet for it to aim at,
    /// and the engine would not know what to make of it.
    fn early(&mut self) -> bool {
        if self.hello_sent {
            return false;
        }
        self.counters.too_early += 1;
        self.publish();
        let log = &self.log;
        self.hushed.too_early.note(log, Instant::now(), |times| {
            format!("input before the session was open, not sent ({times} since last said)")
        });
        true
    }

    fn input(&mut self, event: InputEvent) {
        if let InputEvent::PointerAt { .. } = event {
            let now = Instant::now();
            self.pointer.came(now);
            if let Some(steps) = self.pointer.second(now) {
                self.log.debug(&format!("pointer: positions sent {steps}"));
            }
        }
        self.counters.sent += 1;
        self.publish();
        self.say(ToEngine::Input(event));
    }

    fn say(&self, message: ToEngine) {
        // The writer only goes away with the session.
        let _ = self.out.send(message);
    }

    fn video_refused(&mut self, refused: TrySendError<VideoInput>) {
        // A video thread gone has said why on its way out.
        if let TrySendError::Full(_) = refused {
            self.counters.video_crowded += 1;
            self.publish();
            let log = &self.log;
            self.hushed.video_crowded.note(log, Instant::now(), |times| {
                format!("video datagram dropped, the video thread being behind ({times} since last said)")
            });
        }
    }

    fn audio_refused(&mut self, refused: TrySendError<Bytes>) {
        let now = Instant::now();
        let log = &self.log;
        match refused {
            TrySendError::Full(_) => {
                self.counters.sound_crowded += 1;
                self.hushed.sound_crowded.note(log, now, |times| {
                    format!("sound datagram dropped, the sound thread being behind ({times} since last said)")
                });
            }
            TrySendError::Disconnected(_) => {
                if self.counters.sound_unplayed == 0 {
                    log.write("sound arrives with no sound card to play it: it is dropped");
                }
                self.counters.sound_unplayed += 1;
            }
        }
        self.publish();
    }

    fn publish(&self) {
        lock(&self.tallies).link = self.counters;
    }
}

/// Sends what the session says, gathering into one frame of the link
/// whatever is already waiting.
async fn write(mut writer: LinkWriter, mut pending: UnboundedReceiver<ToEngine>, log: Log) {
    let mut moved: Option<Instant> = None;
    while let Some(message) = pending.recv().await {
        let mut batch = Batch::default();
        batch.add(message);
        loop {
            while batch.bytes.len() < GATHERED {
                match pending.try_recv() {
                    Ok(message) => batch.add(message),
                    Err(_) => break,
                }
            }
            let due = moved.map(|moved| moved + BETWEEN_MOVES);
            let Some(due) = due.filter(|due| batch.only_moves() && Instant::now() < *due) else {
                break;
            };
            match tokio::time::timeout_at(due.into(), pending.recv()).await {
                Ok(Some(message)) => batch.add(message),
                Ok(None) | Err(_) => break,
            }
        }
        if batch.only_moves() {
            moved = Some(Instant::now());
        }
        if let Err(e) = writer.send(Channel::Control, &batch.whole()).await {
            log.write(&format!("the engine can no longer be told anything: {e}"));
            return;
        }
    }
}

/// Messages about to leave together, the mouse movements that follow one
/// another added up into one.
#[derive(Default)]
struct Batch {
    /// Written out, in the order they were said.
    bytes: Vec<u8>,
    /// The movement that comes after them, which the next one may still
    /// add to.
    moved: Option<InputEvent>,
}

impl Batch {
    fn add(&mut self, message: ToEngine) {
        if let ToEngine::Input(
            event @ (InputEvent::PointerBy { .. } | InputEvent::PointerAt { .. }),
        ) = message
        {
            let both = self.moved.and_then(|before| added_up(before, event));
            if both.is_none() {
                self.write_the_movement();
            }
            self.moved = Some(both.unwrap_or(event));
            return;
        }
        self.write_the_movement();
        message.write(&mut self.bytes);
    }

    /// Whether there is nothing here but one movement of the mouse.
    fn only_moves(&self) -> bool {
        self.bytes.is_empty() && self.moved.is_some()
    }

    fn write_the_movement(&mut self) {
        if let Some(moved) = self.moved.take() {
            ToEngine::Input(moved).write(&mut self.bytes);
        }
    }

    fn whole(mut self) -> Vec<u8> {
        self.write_the_movement();
        self.bytes
    }
}

/// Two movements that follow each other as one, or nothing when one
/// message cannot say both: a distance adds up, a place replaces the
/// place before it.
fn added_up(before: InputEvent, after: InputEvent) -> Option<InputEvent> {
    match (before, after) {
        (InputEvent::PointerBy { dx, dy }, InputEvent::PointerBy { dx: x, dy: y }) => {
            Some(InputEvent::PointerBy {
                dx: dx.checked_add(x)?,
                dy: dy.checked_add(y)?,
            })
        }
        (InputEvent::PointerAt { .. }, InputEvent::PointerAt { .. }) => Some(after),
        _ => None,
    }
}

fn names(codecs: CodecSet) -> String {
    let names: Vec<&str> = codecs.iter().map(|codec| codec.name()).collect();
    if names.is_empty() {
        "nothing".to_string()
    } else {
        names.join(" ")
    }
}

fn described(wanted: &Wanted) -> String {
    format!(
        "{}x{} at {} fps, {} kb/s, codec {:?}, pointer drawn {}, sound {}, steady {}",
        wanted.width,
        wanted.height,
        wanted.fps,
        wanted.bitrate_kbps,
        wanted.codec,
        wanted.draw_pointer,
        wanted.audio,
        wanted.steady
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use zyr_media::input::Button;

    fn batch(events: &[InputEvent]) -> Batch {
        let mut batch = Batch::default();
        for event in events {
            batch.add(ToEngine::Input(*event));
        }
        batch
    }

    fn written(events: &[InputEvent]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for event in events {
            ToEngine::Input(*event).write(&mut bytes);
        }
        bytes
    }

    fn by(dx: i16, dy: i16) -> InputEvent {
        InputEvent::PointerBy { dx, dy }
    }

    const CLICK: InputEvent = InputEvent::Button {
        button: Button::Left,
        down: true,
    };

    #[test]
    fn movements_that_follow_each_other_are_added_up() {
        let moves = batch(&[by(3, -1), by(4, 0), by(-2, 5)]);
        assert!(moves.only_moves());
        assert_eq!(moves.whole(), written(&[by(5, 4)]));
        // A place replaces the one before it.
        let places = [
            InputEvent::PointerAt { x: 1, y: 2 },
            InputEvent::PointerAt { x: 30, y: 40 },
        ];
        assert_eq!(batch(&places).whole(), written(&places[1..]));
    }

    #[test]
    fn a_click_leaves_at_once_between_the_movements_it_came_between() {
        let batch = batch(&[by(1, 1), by(1, 1), CLICK, by(5, 5), by(5, 5)]);
        assert!(!batch.only_moves());
        assert_eq!(batch.whole(), written(&[by(2, 2), CLICK, by(10, 10)]));
    }

    #[test]
    fn a_movement_too_long_for_one_message_goes_in_two() {
        let far = [by(i16::MAX, 0), by(1, 0)];
        assert_eq!(batch(&far).whole(), written(&far));
        // And a distance is never added to a place.
        let both = [InputEvent::PointerAt { x: 1, y: 2 }, by(1, 0)];
        assert_eq!(batch(&both).whole(), written(&both));
    }

    /// A mouse at eight thousand reports a second, through a real link:
    /// the whole distance arrives, in far fewer messages, with the click
    /// where it was.
    #[test]
    fn a_very_fast_mouse_arrives_whole_in_fewer_messages() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let listener = zyr_link::LinkListener::create(zyr_link::testing::in_tests()).unwrap();
            let name = listener.name().to_string();
            let (near, far) = tokio::join!(zyr_link::connect(&name), listener.accept());
            let (_reader, writer) = near.unwrap().split();
            let (mut reader, _writer) = far.unwrap().split();
            let (out, pending) = unbounded_channel();
            let writing = tokio::spawn(write(writer, pending, crate::testing::log("link")));
            let feeding = tokio::spawn(async move {
                let start = Instant::now();
                for report in 0..800u32 {
                    while start.elapsed() < Duration::from_micros(125) * report {
                        tokio::task::yield_now().await;
                    }
                    if report == 400 {
                        out.send(ToEngine::Input(CLICK)).unwrap();
                    }
                    out.send(ToEngine::Input(by(1, -1))).unwrap();
                }
            });
            let mut control = ControlReader::<ToEngine>::new();
            let (mut distance, mut messages, mut clicked_at) = (0, 0, None);
            while distance < 800 {
                let (_, payload) = reader.next().await.unwrap().unwrap();
                control.feed(&payload);
                for message in control.by_ref() {
                    match message.unwrap() {
                        ToEngine::Input(InputEvent::PointerBy { dx, dy }) => {
                            assert_eq!(dy, -dx);
                            distance += i32::from(dx);
                            messages += 1;
                        }
                        ToEngine::Input(CLICK) => clicked_at = Some(distance),
                        other => panic!("{other:?}"),
                    }
                }
            }
            feeding.await.unwrap();
            writing.await.unwrap();
            assert_eq!(clicked_at, Some(400));
            assert!(messages <= 260, "{messages} messages");
        });
    }
}
