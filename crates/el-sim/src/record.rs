//! The record (`.elr`): a match as what it was given, tick by tick (`docs/NETCODE.md`, "The
//! record"). Its seed and champions, then every tick's applied input for all ten seats (bots' and
//! people's alike), each augment screen's key as the screen opens (drawn from a secret the server
//! keeps, so a record says no offer before its time), and the state's hash every [`HASH_EVERY`]
//! ticks. Stepping a fresh match through
//! it gives the match again, to the bit: that is a replay, a spectator's feed, and the referee's
//! check, which fails at the first hash that differs.
//!
//! A record is frames, `[u8 kind][u16 length][payload]`, so a live one can be cut at any frame and
//! read as far as it goes. Writing a frame allocates nothing ([`write_tick`] and the rest write into
//! a caller's buffer): the shard thread writes them as it steps.

use el_proto::{BitReader, BitWriter, DecodeError, Order};

use crate::game::{MAX_ORDERS_TICK, Match, SeatInput};
use crate::map::Map;
use crate::path::PathScratch;
use crate::units::SEATS;

/// The file's first bytes.
pub const MAGIC: [u8; 4] = *b"ELR1";
/// Bumped whenever the content (champions, items, augments, the map, the rules) changes what a
/// match does with the same inputs: a record names the content it was played on.
pub const CONTENT_VERSION: u32 = 11;
/// The encoding of what a record carries (the tick frames' inputs and orders), named in its header.
/// It is the wire protocol's version as it was when that encoding last changed, and stays put while
/// the wire changes elsewhere (the lobby's JSON, the control stream), so a server that speaks a new
/// protocol still re-steps the records, checkpoints and replays the last one wrote. Bump it, with a
/// new value of the golden record test below, when an input or order's bytes change.
pub const RECORD_PROTOCOL: u16 = 6;
/// Ticks between the state's hashes.
pub const HASH_EVERY: u32 = 30;
/// The longest frame (a tick of ten seats, each with its most orders, fits with room to spare).
pub const MAX_FRAME: usize = 512;

/// A frame's kind.
pub mod kind {
    pub const HEADER: u8 = 1;
    pub const TICK: u8 = 2;
    pub const HASH: u8 = 3;
    pub const OUTCOME: u8 = 4;
    pub const SEAT: u8 = 5;
    pub const KEY: u8 = 6;
    pub const PRACTICE: u8 = 7;
}

/// What a record is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub protocol: u16,
    pub content: u32,
    pub seed: u64,
    pub picks: [u8; SEATS],
}

impl Header {
    pub fn new(seed: u64, picks: [u8; SEATS]) -> Self {
        Self { protocol: RECORD_PROTOCOL, content: CONTENT_VERSION, seed, picks }
    }
}

/// One frame, read. (A tick's frame is large; boxing it would allocate, and frames are read one at
/// a time anyway.)
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Frame {
    Header(Header),
    /// The inputs the match was stepped with at `tick`.
    Tick {
        tick: u32,
        inputs: [SeatInput; SEATS],
    },
    /// The state's hash once the match had stepped every tick before `tick`.
    Hash {
        tick: u32,
        hash: u64,
    },
    Outcome {
        tick: u32,
        winner: u8,
    },
    /// A person took the seat (`joined`) or left it to the bots, from `tick`.
    Seat {
        tick: u32,
        seat: u8,
        joined: bool,
    },
    /// The key `seat`'s augment offers on `screen` came from, drawn from the server's secret as the
    /// screen opened at `tick` (written after that tick's step; a referee takes it before).
    Key {
        tick: u32,
        seat: u8,
        screen: u8,
        key: u32,
    },
    /// The match is a practice one (`crate::practice`): written just after the header, before any
    /// tick. A record without one is a match like any other.
    Practice,
}

/// Writes a frame's prefix and the payload `body` writes; its length, or 0 if `out` is too small.
fn frame(out: &mut [u8], kind: u8, body: impl FnOnce(&mut BitWriter<'_>)) -> usize {
    if out.len() < 3 {
        return 0;
    }
    let (head, rest) = out.split_at_mut(3);
    let mut w = BitWriter::new(rest);
    body(&mut w);
    if w.overflowed() {
        return 0;
    }
    let n = w.bytes_written();
    head[0] = kind;
    head[1..3].copy_from_slice(&(n as u16).to_le_bytes());
    n + 3
}

fn write_u64(w: &mut BitWriter<'_>, v: u64) {
    w.write_u32(v as u32);
    w.write_u32((v >> 32) as u32);
}

fn read_u64(r: &mut BitReader<'_>) -> u64 {
    u64::from(r.read_u32()) | u64::from(r.read_u32()) << 32
}

pub fn write_practice(out: &mut [u8]) -> usize {
    frame(out, kind::PRACTICE, |w| w.write_u8(1))
}

pub fn write_header(out: &mut [u8], h: &Header) -> usize {
    frame(out, kind::HEADER, |w| {
        for b in MAGIC {
            w.write_u8(b);
        }
        w.write_u16(h.protocol);
        w.write_u32(h.content);
        write_u64(w, h.seed);
        for p in h.picks {
            w.write_u8(p);
        }
    })
}

/// The inputs of `tick`: a bit a seat for whether it did anything, then each one's steer and orders.
pub fn write_tick(out: &mut [u8], tick: u32, inputs: &[SeatInput; SEATS]) -> usize {
    frame(out, kind::TICK, |w| {
        w.write_u32(tick);
        let mut mask = 0u32;
        for (s, i) in inputs.iter().enumerate() {
            if i.steer != 0 || i.n > 0 {
                mask |= 1 << s;
            }
        }
        w.write_bits(mask, SEATS as u32);
        for i in inputs.iter().filter(|i| i.steer != 0 || i.n > 0) {
            w.write_bits(u32::from(i.steer), 4);
            w.write_bits(u32::from(i.n), 3);
            for o in i.orders() {
                o.write(w);
            }
        }
    })
}

pub fn write_hash(out: &mut [u8], tick: u32, hash: u64) -> usize {
    frame(out, kind::HASH, |w| {
        w.write_u32(tick);
        write_u64(w, hash);
    })
}

pub fn write_outcome(out: &mut [u8], tick: u32, winner: u8) -> usize {
    frame(out, kind::OUTCOME, |w| {
        w.write_u32(tick);
        w.write_u8(winner);
    })
}

pub fn write_seat(out: &mut [u8], tick: u32, seat: u8, joined: bool) -> usize {
    frame(out, kind::SEAT, |w| {
        w.write_u32(tick);
        w.write_u8(seat);
        w.write_bool(joined);
    })
}

pub fn write_key(out: &mut [u8], tick: u32, seat: u8, screen: u8, key: u32) -> usize {
    frame(out, kind::KEY, |w| {
        w.write_u32(tick);
        w.write_u8(seat);
        w.write_u8(screen);
        w.write_u32(key);
    })
}

/// Reads the frame at the start of `bytes`: it and its length, `Ok(None)` if `bytes` holds only
/// part of one (a live record cut mid-frame).
pub fn read_frame(bytes: &[u8]) -> Result<Option<(Frame, usize)>, DecodeError> {
    if bytes.len() < 3 {
        return Ok(None);
    }
    let len = usize::from(u16::from_le_bytes([bytes[1], bytes[2]]));
    if bytes.len() < 3 + len {
        return Ok(None);
    }
    let mut r = BitReader::new(&bytes[3..3 + len]);
    let f = match bytes[0] {
        kind::HEADER => {
            let magic = [r.read_u8(), r.read_u8(), r.read_u8(), r.read_u8()];
            if magic != MAGIC {
                return Err(DecodeError::WrongKind);
            }
            let protocol = r.read_u16();
            let content = r.read_u32();
            let seed = read_u64(&mut r);
            let mut picks = [0u8; SEATS];
            for p in &mut picks {
                *p = r.read_u8();
            }
            Frame::Header(Header { protocol, content, seed, picks })
        }
        kind::TICK => {
            let tick = r.read_u32();
            let mask = r.read_bits(SEATS as u32);
            let mut inputs = [SeatInput::default(); SEATS];
            for (s, input) in inputs.iter_mut().enumerate() {
                if mask & (1 << s) == 0 {
                    continue;
                }
                input.steer = r.read_bits(4) as u8;
                let n = r.read_bits(3) as usize;
                if n > MAX_ORDERS_TICK || input.steer > 8 {
                    return Err(DecodeError::Invalid);
                }
                for _ in 0..n {
                    input.push(Order::read(&mut r)?);
                }
            }
            Frame::Tick { tick, inputs }
        }
        kind::HASH => Frame::Hash { tick: r.read_u32(), hash: read_u64(&mut r) },
        kind::OUTCOME => Frame::Outcome { tick: r.read_u32(), winner: r.read_u8() },
        kind::SEAT => Frame::Seat { tick: r.read_u32(), seat: r.read_u8(), joined: r.read_bool() },
        kind::KEY => {
            Frame::Key { tick: r.read_u32(), seat: r.read_u8(), screen: r.read_u8(), key: r.read_u32() }
        }
        kind::PRACTICE => {
            if r.read_u8() != 1 {
                return Err(DecodeError::Invalid);
            }
            Frame::Practice
        }
        _ => return Err(DecodeError::WrongKind),
    };
    if r.overflowed() {
        return Err(DecodeError::Truncated);
    }
    Ok(Some((f, 3 + len)))
}

/// The frames of a record, in order, as far as it goes whole.
pub struct Frames<'a> {
    bytes: &'a [u8],
    pos: usize,
    /// Where reading stopped on a frame that didn't decode.
    pub error: Option<(usize, DecodeError)>,
}

impl<'a> Frames<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0, error: None }
    }

    /// Bytes read so far.
    pub fn read(&self) -> usize {
        self.pos
    }
}

impl Iterator for Frames<'_> {
    type Item = Frame;

    fn next(&mut self) -> Option<Frame> {
        if self.error.is_some() {
            return None;
        }
        match read_frame(&self.bytes[self.pos..]) {
            Ok(Some((f, used))) => {
                self.pos += used;
                Some(f)
            }
            Ok(None) => None,
            Err(e) => {
                self.error = Some((self.pos, e));
                None
            }
        }
    }
}

/// Where a replay and the record part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divergence {
    /// The state's hash at `tick` isn't the one recorded: something between the last hash that
    /// matched and this one stepped differently.
    Hash { tick: u32, recorded: u64, replayed: u64 },
    /// A tick's inputs came for another tick than the match was at (the record skips or repeats).
    Gap { expected: u32, got: u32 },
    /// The record was made by another protocol or other content.
    Version { protocol: u16, content: u32 },
    /// A frame came before the header.
    NoHeader,
}

/// Steps a match through a record, frame by frame, and checks every hash on the way: a replay,
/// a spectator's feed, and the referee are all this.
///
/// A tick is stepped once its frames are all in: the keys a tick drew are written after its step,
/// so a tick's inputs wait until the next frame that isn't a key ([`Referee::flush`] steps the
/// last one at a record's end).
pub struct Referee {
    pub m: Match,
    scratch: PathScratch,
    /// Hashes that matched.
    pub checked: u32,
    pub outcome: Option<(u32, u8)>,
    started: bool,
    /// The tick read and not yet stepped.
    pending: Option<[SeatInput; SEATS]>,
    /// Resumed from a checkpoint at this tick: the record's frames up to its hash are passed over.
    skip_to: Option<u32>,
}

impl Referee {
    /// A referee for records of matches on `map` (its match is set up by the record's header).
    pub fn new(map: &'static Map) -> Self {
        Self::with_scratch(map, PathScratch::new())
    }

    /// A referee that is lent a path scratch for each frame ([`take_with`](Self::take_with)), as a
    /// server's referees share one a thread: it owns none of its own.
    pub fn sharing(map: &'static Map) -> Self {
        Self::with_scratch(map, PathScratch::empty())
    }

    fn with_scratch(map: &'static Map, scratch: PathScratch) -> Self {
        Self {
            m: Match::new(map, 0, [0; SEATS]),
            scratch,
            checked: 0,
            outcome: None,
            started: false,
            pending: None,
            skip_to: None,
        }
    }

    /// Starts from a checkpoint instead of the record's first tick: the record is then read from
    /// its start as usual, and every frame up to the checkpoint's hash is passed over (the header's
    /// versions still checked). The checkpoint must have been taken just after a hash, as the
    /// shard takes them; nothing before it is checked again.
    pub fn resume(&mut self, checkpoint: &[u8]) -> Result<(), crate::snapshot::SnapError> {
        crate::snapshot::read(checkpoint, &mut self.m)?;
        self.checked = 0;
        self.outcome = self.m.outcome.map(|w| (self.m.tick, w));
        self.started = true;
        self.pending = None;
        self.skip_to = Some(self.m.tick);
        Ok(())
    }

    /// Writes the match as it stands into `out` (a checkpoint, `snapshot::write`): right after a
    /// hash, where nothing is waiting to be stepped (else it writes nothing and returns 0).
    pub fn checkpoint(&self, out: &mut [u8]) -> usize {
        if self.pending.is_some() {
            return 0;
        }
        crate::snapshot::write(&self.m, out)
    }

    /// Passing over the frames before a checkpoint it resumed from.
    pub fn skipping(&self) -> bool {
        self.skip_to.is_some()
    }

    /// Steps the tick read and waiting, if one is.
    pub fn flush(&mut self) {
        let mut s = core::mem::replace(&mut self.scratch, PathScratch::empty());
        self.flush_with(&mut s);
        self.scratch = s;
    }

    /// [`flush`](Self::flush) with a lent scratch.
    pub fn flush_with(&mut self, scratch: &mut PathScratch) {
        if let Some(inputs) = self.pending.take() {
            self.m.step(&inputs, scratch);
        }
    }

    /// Takes the next frame.
    pub fn take(&mut self, f: &Frame) -> Result<(), Divergence> {
        let mut s = core::mem::replace(&mut self.scratch, PathScratch::empty());
        let r = self.take_with(f, &mut s);
        self.scratch = s;
        r
    }

    /// [`take`](Self::take) with a lent scratch.
    pub fn take_with(&mut self, f: &Frame, scratch: &mut PathScratch) -> Result<(), Divergence> {
        if let Some(at) = self.skip_to {
            match *f {
                Frame::Header(h) if h.protocol != RECORD_PROTOCOL || h.content != CONTENT_VERSION => {
                    return Err(Divergence::Version { protocol: h.protocol, content: h.content });
                }
                Frame::Hash { tick, .. } if tick == at => self.skip_to = None,
                Frame::Tick { tick, .. } if tick >= at => {
                    return Err(Divergence::Gap { expected: at, got: tick });
                }
                _ => {}
            }
            return Ok(());
        }
        if !matches!(f, Frame::Key { .. }) {
            self.flush_with(scratch);
        }
        match *f {
            Frame::Header(h) => {
                if h.protocol != RECORD_PROTOCOL || h.content != CONTENT_VERSION {
                    return Err(Divergence::Version { protocol: h.protocol, content: h.content });
                }
                self.m.reset(h.seed, h.picks);
                self.checked = 0;
                self.outcome = None;
                self.started = true;
                self.pending = None;
                self.skip_to = None;
            }
            _ if !self.started => return Err(Divergence::NoHeader),
            Frame::Tick { tick, ref inputs } => {
                if tick != self.m.tick {
                    return Err(Divergence::Gap { expected: self.m.tick, got: tick });
                }
                self.pending = Some(*inputs);
            }
            Frame::Key { tick, seat, screen, key } => {
                if self.pending.is_none() || tick != self.m.tick {
                    return Err(Divergence::Gap { expected: self.m.tick, got: tick });
                }
                self.m.give_offer_key(seat, screen, key);
            }
            Frame::Hash { tick, hash } => {
                if tick != self.m.tick {
                    return Err(Divergence::Gap { expected: self.m.tick, got: tick });
                }
                let replayed = self.m.hash();
                if replayed != hash {
                    return Err(Divergence::Hash { tick, recorded: hash, replayed });
                }
                self.checked += 1;
            }
            Frame::Outcome { tick, winner } => self.outcome = Some((tick, winner)),
            // Who holds a seat decides who votes.
            Frame::Seat { seat, joined, .. } => self.m.set_seated(usize::from(seat), joined),
            Frame::Practice => {
                if self.m.tick != 0 {
                    return Err(Divergence::Gap { expected: 0, got: self.m.tick });
                }
                self.m.set_practice();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use el_proto::{Aim, UnitRef};
    use glam::Vec2;

    #[test]
    fn every_frame_reads_back_as_it_was_written() {
        let mut buf = [0u8; MAX_FRAME];
        let h = Header::new(0xDEAD_BEEF_0123_4567, [0, 1, 2, 3, 4, 4, 3, 2, 1, 0]);
        let n = write_header(&mut buf, &h);
        assert_eq!(read_frame(&buf[..n]).unwrap(), Some((Frame::Header(h), n)));

        // The most a tick can say: every seat steering and giving its most orders.
        let mut inputs = [SeatInput::default(); SEATS];
        for (s, i) in inputs.iter_mut().enumerate() {
            i.steer = (s % 9) as u8;
            for k in 0..MAX_ORDERS_TICK {
                let o = match k {
                    0 => Order::Move { to: Vec2::new(1_000.0 + s as f32, 2_000.0) }.quantized(),
                    1 => Order::Cast { slot: 3, aim: Aim::Unit(UnitRef { slot: 40, generation: 7 }) },
                    2 => Order::Cast { slot: 0, aim: Aim::Point(Vec2::new(5_000.0, 1_000.0)) }.quantized(),
                    _ => Order::Buy { item: 13 },
                };
                i.push(o);
            }
        }
        inputs[3] = SeatInput::default();
        let n = write_tick(&mut buf, 123_456, &inputs);
        assert!(n > 0 && n < MAX_FRAME, "{n} bytes");
        assert_eq!(read_frame(&buf[..n]).unwrap(), Some((Frame::Tick { tick: 123_456, inputs }, n)));
        // Cut anywhere, it's a frame still to come, never a wrong one.
        for cut in 0..n {
            assert_eq!(read_frame(&buf[..cut]).unwrap(), None);
        }
        let n = write_hash(&mut buf, 30, u64::MAX - 5);
        assert_eq!(read_frame(&buf[..n]).unwrap(), Some((Frame::Hash { tick: 30, hash: u64::MAX - 5 }, n)));
        let n = write_outcome(&mut buf, 99, 1);
        assert_eq!(read_frame(&buf[..n]).unwrap(), Some((Frame::Outcome { tick: 99, winner: 1 }, n)));
        let n = write_seat(&mut buf, 7, 9, true);
        assert_eq!(read_frame(&buf[..n]).unwrap(), Some((Frame::Seat { tick: 7, seat: 9, joined: true }, n)));
        let n = write_key(&mut buf, 8, 4, 2, 0xFEED_F00D);
        let key = Frame::Key { tick: 8, seat: 4, screen: 2, key: 0xFEED_F00D };
        assert_eq!(read_frame(&buf[..n]).unwrap(), Some((key, n)));
        // An idle tick: the prefix, the tick and a bit a seat.
        assert_eq!(write_tick(&mut buf, 5, &[SeatInput::default(); SEATS]), 9);
    }

    /// The bytes a record's frames are written as, pinned: a change to an input's or an order's
    /// encoding fails here, and is the moment to bump [`RECORD_PROTOCOL`] with the new value (the
    /// wire's own version moves for other reasons and must not orphan the records).
    #[test]
    fn the_records_encoding_is_pinned_to_its_protocol() {
        let mut bytes = [0u8; 4 * MAX_FRAME];
        // The content's number is a value the header carries, not how it's written: held still, so a
        // bump of [`CONTENT_VERSION`] leaves the pin where it was.
        let header =
            Header { content: 6, ..Header::new(0x0123_4567_89AB_CDEF, [9, 8, 7, 6, 5, 4, 3, 2, 1, 0]) };
        let mut n = write_header(&mut bytes, &header);
        let mut inputs = [SeatInput::default(); SEATS];
        for (s, i) in inputs.iter_mut().enumerate() {
            i.steer = (s % 9) as u8;
            i.push(Order::Move { to: Vec2::new(700.0 + 13.0 * s as f32, 4_100.5) }.quantized());
            i.push(Order::Cast {
                slot: (s % 4) as u8,
                aim: Aim::Unit(UnitRef { slot: 3 + s as u8, generation: 2 }),
            });
            i.push(Order::Buy { item: s as u8 });
        }
        n += write_tick(&mut bytes[n..], 4_321, &inputs);
        n += write_hash(&mut bytes[n..], 4_320, 0x0F0E_0D0C_0B0A_0908);
        n += write_seat(&mut bytes[n..], 4_322, 6, false);
        n += write_outcome(&mut bytes[n..], 4_400, 1);
        let fnv = bytes[..n]
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
        assert_eq!((RECORD_PROTOCOL, n, fnv), (6, 169, 0x7e3d_922b_1180_720e));
    }

    #[test]
    fn a_bad_frame_stops_the_reading() {
        let mut buf = [0u8; 64];
        let n = write_hash(&mut buf, 30, 1);
        buf[0] = 99;
        let mut frames = Frames::new(&buf[..n]);
        assert_eq!(frames.next(), None);
        assert_eq!(frames.error, Some((0, DecodeError::WrongKind)));
    }
}
