//! The sound: datagrams in, decoded ten milliseconds at a time as the
//! sound card asks for them.
//!
//! Packets wait in a small jitter buffer that puts them back in order.
//! One that never came is passed over rather than waited for: the delay
//! a wait would add is heard for the rest of the session, a gap only
//! once. When nothing is there at all, the host being silent, the card is
//! given silence and nothing is counted.
//!
//! A sound cut off is a click, much louder to the ear than the few
//! milliseconds it lacks. So the sound before a gap dies away, played
//! backwards from its last sample, and the one after it rises; and a
//! delay grown too long is worked off by melting two packets into one.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use zyr_codec::{CodecError, Ffmpeg, OPUS_FRAME, OpusDecoder};
use zyr_media::audio::{JitterBuffer, Popped, read_audio};
use zyr_proto::log::{Log, Seldom};

use crate::lock;
use crate::tallies::{SoundTallies, Tallies};

/// The tag of the sound's lines in the journal.
pub const TAG: &str = "sound";

/// Samples in one packet, both channels interleaved.
pub const PACKET: usize = OPUS_FRAME * 2;

/// Frames over which a sound that stops dies away: five milliseconds.
const DYING: usize = 240;

/// Frames over which a sound that starts again rises: two milliseconds.
const RISING: usize = 96;

/// What one packet plays for.
const TURN: Duration = Duration::from_millis(10);

/// Whether the person asked for silence, read by the sound card's
/// thread each time it plays.
#[derive(Debug, Default)]
pub struct Muted(AtomicBool);

impl Muted {
    pub fn set(&self, muted: bool) {
        self.0.store(muted, Ordering::Relaxed);
    }

    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Packets in, samples out.
pub struct Sound {
    jitter: JitterBuffer,
    decoder: OpusDecoder,
    /// Samples decoded and not played yet, from `at` on.
    pending: Vec<f32>,
    at: usize,
    /// Whether nothing is being heard: before the first packet, and since
    /// the last gap.
    quiet: bool,
    counters: SoundTallies,
    malformed: Seldom,
    broken: Seldom,
    concealed: Seldom,
    tallies: Arc<Mutex<Tallies>>,
    log: Log,
}

impl Sound {
    pub fn open(
        ff: &Arc<Ffmpeg>,
        tallies: Arc<Mutex<Tallies>>,
        log: Log,
    ) -> Result<Self, CodecError> {
        Ok(Self {
            jitter: JitterBuffer::default(),
            decoder: OpusDecoder::open(ff)?,
            pending: Vec::with_capacity(PACKET),
            at: 0,
            quiet: true,
            counters: SoundTallies::default(),
            malformed: Seldom::default(),
            broken: Seldom::default(),
            concealed: Seldom::default(),
            tallies,
            log,
        })
    }

    /// Takes one datagram in.
    pub fn take(&mut self, datagram: &[u8], now: Instant) {
        match read_audio(datagram) {
            Ok((header, opus)) => self.jitter.push(header.sequence, opus),
            Err(e) => {
                self.counters.malformed += 1;
                self.malformed.note(&self.log, now, |times| {
                    format!("sound datagram refused: {e} ({times} since last said)")
                });
            }
        }
    }

    /// Fills `out`, stereo interleaved, with what is due now, and
    /// silence where there is nothing.
    pub fn fill(&mut self, out: &mut [f32], now: Instant) {
        let mut filled = 0;
        while filled < out.len() {
            if self.at < self.pending.len() {
                let count = (out.len() - filled).min(self.pending.len() - self.at);
                out[filled..filled + count]
                    .copy_from_slice(&self.pending[self.at..self.at + count]);
                self.at += count;
                filled += count;
                continue;
            }
            match self.jitter.pop() {
                Popped::Packet(packet) => match self.decoded(&packet, now) {
                    Some(samples) => self.play(samples),
                    None => self.pass_over(),
                },
                Popped::Melted(first, second) => {
                    // Both through the decoder, in their order: each
                    // packet leans on the one before it.
                    let first = self.decoded(&first, now);
                    let second = self.decoded(&second, now);
                    match (first, second) {
                        (Some(first), Some(second)) => self.play(melted(first, &second)),
                        (Some(samples), None) | (None, Some(samples)) => self.play(samples),
                        (None, None) => self.pass_over(),
                    }
                }
                Popped::Missing => {
                    self.counters.concealed += 1;
                    self.concealed.note(&self.log, now, |times| {
                        format!("sound packet missing, passed over ({times} since last said)")
                    });
                    self.pass_over();
                }
                Popped::Empty if !self.quiet => self.die_away(),
                Popped::Empty => {
                    out[filled..].fill(0.0);
                    break;
                }
            }
        }
        let mut tallies = lock(&self.tallies);
        tallies.jitter = self.jitter.counters();
        tallies.sound = self.counters;
    }

    /// A packet through the decoder, or nothing when it refuses it.
    fn decoded(&mut self, packet: &[u8], now: Instant) -> Option<Vec<f32>> {
        match self.decoder.decode(packet) {
            Ok(samples) => {
                self.counters.decoded += 1;
                Some(samples)
            }
            Err(e) => {
                self.counters.broken += 1;
                self.broken.note(&self.log, now, |times| {
                    format!("sound packet refused by the decoder: {e} ({times} since last said)")
                });
                None
            }
        }
    }

    /// Those samples are due next, rising from nothing after a gap.
    fn play(&mut self, mut samples: Vec<f32>) {
        if self.quiet {
            for (at, frame) in samples.chunks_mut(2).take(RISING).enumerate() {
                let loud = at as f32 / RISING as f32;
                frame.iter_mut().for_each(|sample| *sample *= loud);
            }
            self.quiet = false;
        }
        self.pending = samples;
        self.at = 0;
    }

    /// The end of the sound before a gap: what was just played, backwards
    /// from its last sample and dying away, which leaves nothing cut.
    fn die_away(&mut self) {
        let dying = DYING.min(self.pending.len() / 2);
        self.pending = (0..dying)
            .zip(self.pending.as_chunks::<2>().0.iter().rev())
            .flat_map(|(at, frame)| {
                let loud = 1.0 - (at + 1) as f32 / dying as f32;
                [frame[0] * loud, frame[1] * loud]
            })
            .collect();
        self.at = 0;
        self.quiet = true;
    }

    /// One packet's time with no packet to play in it: the sound before
    /// dies away, then silence.
    fn pass_over(&mut self) {
        if self.quiet {
            self.pending.clear();
        } else {
            self.die_away();
        }
        self.pending.resize(PACKET, 0.0);
        self.at = 0;
    }
}

/// Two packets that follow each other, in the time of one: the first
/// gives way to the second, which starts where the sound was and ends
/// where it goes on.
fn melted(mut first: Vec<f32>, second: &[f32]) -> Vec<f32> {
    let frames = first.len().min(second.len()) / 2;
    for (at, (frame, after)) in first
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(second.as_chunks::<2>().0)
        .enumerate()
    {
        let along = (at + 1) as f32 / frames as f32;
        for (sample, after) in frame.iter_mut().zip(after) {
            *sample += (after - *sample) * along;
        }
    }
    first
}

/// The sound thread with no sound card: packets are decoded at the pace
/// a card would ask for them, and go nowhere. What the tests and the
/// diagnostic command line hear.
pub fn run_headless(mut sound: Sound, input: &Receiver<Bytes>) {
    pace(&mut sound, input, None);
}

/// Takes packets and plays them into nothing, ten milliseconds at a
/// time, until `until` if given. False once the link has let go of
/// `input`.
pub fn pace(sound: &mut Sound, input: &Receiver<Bytes>, until: Option<Instant>) -> bool {
    let mut out = vec![0.0f32; PACKET];
    let mut next = Instant::now() + TURN;
    loop {
        let wake = until.map_or(next, |until| until.min(next));
        match input.recv_timeout(wake.saturating_duration_since(Instant::now())) {
            Ok(datagram) => sound.take(&datagram, Instant::now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return false,
        }
        let now = Instant::now();
        if now >= next {
            sound.fill(&mut out, now);
            next += TURN;
            // Fallen behind: a card plays on from now, it never plays
            // faster to catch up.
            if next < now {
                next = now + TURN;
            }
        }
        if until.is_some_and(|until| now >= until) {
            return true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    fn opened() -> (Sound, Arc<Mutex<Tallies>>) {
        let tallies = Arc::new(Mutex::new(Tallies::default()));
        let sound =
            Sound::open(&testing::ffmpeg(), Arc::clone(&tallies), testing::log(TAG)).unwrap();
        (sound, tallies)
    }

    #[test]
    fn a_missing_packet_is_passed_over_without_a_click_and_counted() {
        let (mut sound, tallies) = opened();
        let now = Instant::now();
        for (sequence, datagram) in testing::sound(6).iter().enumerate() {
            if sequence != 3 {
                sound.take(datagram, now);
            }
        }
        let mut played = Vec::new();
        let mut out = vec![1.0f32; PACKET];
        for _ in 0..7 {
            sound.fill(&mut out, now);
            played.push(out.clone());
        }
        let tallies = lock(&tallies).clone();
        assert_eq!(tallies.sound.decoded, 5);
        assert_eq!(tallies.sound.concealed, 1);
        let silent = |samples: &[f32]| samples.iter().all(|sample| *sample == 0.0);
        let heard = |samples: &[f32]| samples.iter().any(|sample| sample.abs() > 0.1);
        assert!(heard(&played[2]));
        // The sound dies away, then nothing until the next packet.
        assert!(silent(&played[3][DYING * 2..]));
        assert!(heard(&played[4]));
        assert!(heard(&played[5]));
        // Every packet played, the buffer then runs dry: the sound dies
        // away the same, and nothing is concealed.
        assert!(silent(&played[6][DYING * 2..]));
        assert_eq!(tallies.jitter.underruns, 1);
        // Nothing jumps anywhere, by more than the sound itself moves
        // from one sample to the next.
        let whole = played.concat();
        let steps = |samples: &[f32]| {
            samples
                .iter()
                .zip(&samples[2..])
                .map(|(before, after)| (after - before).abs())
                .fold(0.0f32, f32::max)
        };
        let ordinary = steps(&played[2]);
        assert!(
            steps(&whole) <= ordinary * 1.5,
            "{} for {ordinary}",
            steps(&whole)
        );
        assert!(whole[..2].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn two_packets_melted_start_where_the_first_does_and_end_where_the_second_does() {
        let frames = PACKET / 2;
        let ramp = |from: usize| -> Vec<f32> {
            (from..from + frames)
                .flat_map(|at| [at as f32, -(at as f32)])
                .collect()
        };
        let both = melted(ramp(0), &ramp(frames));
        assert_eq!(both.len(), PACKET);
        assert!((both[0] - 1.0).abs() <= 1.0, "{}", both[0]);
        assert_eq!(both[PACKET - 2], (2 * frames - 1) as f32);
        assert_eq!(both[PACKET - 1], -((2 * frames - 1) as f32));
        // And climbs all the way, twice as fast.
        for pair in both.as_chunks::<2>().0.windows(2) {
            assert!(pair[1][0] > pair[0][0]);
        }
    }

    #[test]
    fn a_delay_too_long_is_worked_off_with_every_packet_still_decoded() {
        let (mut sound, tallies) = opened();
        let now = Instant::now();
        let mut packets = testing::sound(600).into_iter();
        for datagram in packets.by_ref().take(5) {
            sound.take(&datagram, now);
        }
        let mut out = vec![0.0f32; PACKET];
        let mut turns = 0;
        for datagram in packets {
            sound.fill(&mut out, now);
            turns += 1;
            assert!(out.iter().any(|sample| sample.abs() > 0.1), "turn {turns}");
            sound.take(&datagram, now);
        }
        let tallies = lock(&tallies).clone();
        assert_eq!(tallies.jitter.melted, 2);
        assert_eq!(tallies.sound.decoded, turns + 2);
        assert_eq!((tallies.jitter.dropped, tallies.jitter.underruns), (0, 0));
    }

    #[test]
    fn a_card_asking_for_odd_amounts_gets_every_sample_in_order() {
        let (mut sound, _) = opened();
        let (mut whole, _) = opened();
        let now = Instant::now();
        for datagram in testing::sound(4) {
            sound.take(&datagram, now);
            whole.take(&datagram, now);
        }
        let mut expected = vec![0.0f32; PACKET * 3];
        whole.fill(&mut expected, now);
        let mut got = Vec::new();
        for size in [7, 480, 1, 959, 320, 1_113] {
            let mut out = vec![0.0f32; size];
            sound.fill(&mut out, now);
            got.extend(out);
        }
        assert_eq!(got[..PACKET * 3], expected[..]);
    }

    #[test]
    fn what_is_not_a_sound_packet_is_counted_and_passed_over() {
        let (mut sound, tallies) = opened();
        let now = Instant::now();
        sound.take(&[1, 0, 0], now);
        sound.take(&[9, 0, 0, 0, 0, 0, 0, 0, 1], now);
        let mut out = vec![1.0f32; PACKET];
        sound.fill(&mut out, now);
        assert!(out.iter().all(|sample| *sample == 0.0));
        assert_eq!(lock(&tallies).sound.malformed, 2);
    }
}
