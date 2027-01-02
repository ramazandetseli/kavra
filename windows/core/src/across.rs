//! Two computers beside each other with one mouse and one keyboard. Here is what both say to each other, how they make sure
//! that nobody else listens, and where the mouse goes. Nothing in this file touches the mouse itself.
//!
//! The Mac says the same things in mac/Sources/Across.swift, and check/peer.mjs plays the other computer for both checks.
use chacha20poly1305::{aead::Aead, ChaCha20Poly1305, KeyInit, Nonce};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream, UdpSocket};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use x25519_dalek::{PublicKey, StaticSecret};

pub const PORT: u16 = 47113;
const MARK: &[u8; 4] = b"KVA1";
/// The biggest single message. Pictures go in parts, so the mouse never waits behind one.
const MOST: usize = 70_000;
pub const PART: usize = 32_768;
/// A picture or a text that is bigger stays where it is.
pub const ROOM: usize = 40_000_000;

// ---- who may come in

/// No letters that look like another one.
const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Twelve letters, which is more than anybody can try out. They are good for ten minutes and for one computer.
pub fn code() -> String {
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    bytes.iter().enumerate().flat_map(|(at, byte)| (at % 4 == 0 && at > 0).then_some('-').into_iter().chain([LETTERS[usize::from(byte % 32)] as char])).collect()
}

/// The code as it was typed, without lines and spaces. Nothing if it cannot be one.
pub fn tidy(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|letter| !matches!(letter, '-' | ' ' | '–')).map(|letter| if matches!(letter, 'ı' | 'i' | 'İ') { 'I' } else { letter.to_ascii_uppercase() }).collect();
    (text.len() == 12 && text.bytes().all(|letter| LETTERS.contains(&letter))).then_some(text)
}

pub type Key = [u8; 32];

/// The key that comes from a code, for the one meeting in which both make a lasting one.
pub fn seed(code: &str) -> Key {
    Sha256::digest(format!("kavra across code {code}")).into()
}

fn tag(key: &Key, parts: &[&[u8]]) -> [u8; 16] {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any length is fine");
    parts.iter().for_each(|part| mac.update(part));
    mac.finalize().into_bytes()[..16].try_into().expect("32 bytes")
}

fn same(one: &[u8], other: &[u8]) -> bool {
    one.len() == other.len() && one.iter().zip(other).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

/// One direction of the line. Every message has its own number, so none can be said twice or left out.
struct Seal {
    with: ChaCha20Poly1305,
    count: u64,
}

impl Seal {
    fn nonce(&mut self) -> Nonce {
        let mut nonce = [0; 12];
        nonce[4..].copy_from_slice(&self.count.to_le_bytes());
        self.count += 1;
        nonce.into()
    }
}

fn wrong(why: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

pub struct Mouth(Seal);
pub struct Ear(Seal);

/// What two computers know after they have met.
pub struct Met {
    pub mouth: Mouth,
    pub ear: Ear,
    /// The key for the next time.
    pub lasting: Key,
    /// Which of the keys the other one had.
    pub which: usize,
}

/// Both show that they know the key without saying it, and make new keys for this talk only. Who hears the key later still cannot read it.
pub fn meet(stream: &mut (impl Read + Write), keys: &[Key], host: bool) -> Result<Met> {
    let mut bytes = Key::default();
    getrandom::fill(&mut bytes).map_err(|_| wrong("no random numbers"))?;
    let secret = StaticSecret::from(bytes);
    let mine = PublicKey::from(&secret).to_bytes();
    let mut theirs = [0u8; 52];
    let which = if host {
        stream.read_exact(&mut theirs)?;
        let known = keys.iter().position(|key| theirs.starts_with(MARK) && same(&theirs[36..], &tag(key, &[b"hello", &theirs[4..36]]))).ok_or_else(|| wrong("unknown computer"))?;
        stream.write_all(&[&MARK[..], &mine, &tag(&keys[known], &[b"welcome", &theirs[4..36], &mine])].concat())?;
        known
    } else {
        let key = keys.first().ok_or_else(|| wrong("no key"))?;
        stream.write_all(&[&MARK[..], &mine, &tag(key, &[b"hello", &mine])].concat())?;
        stream.read_exact(&mut theirs)?;
        if !theirs.starts_with(MARK) || !same(&theirs[36..], &tag(key, &[b"welcome", &mine, &theirs[4..36]])) {
            return Err(wrong("unknown computer"));
        }
        0
    };
    let other: Key = theirs[4..36].try_into().expect("32 bytes");
    let shared = secret.diffie_hellman(&PublicKey::from(other));
    if !shared.was_contributory() {
        return Err(wrong("a bad key"));
    }
    let (guest, house) = if host { (other, mine) } else { (mine, other) };
    let mut all = [0u8; 96];
    hkdf::Hkdf::<Sha256>::new(Some(&keys[which]), shared.as_bytes()).expand(&[b"kavra across".as_slice(), &guest, &house].concat(), &mut all).map_err(|_| wrong("no keys"))?;
    let seal = |from: usize| Seal { with: ChaCha20Poly1305::new_from_slice(&all[from..from + 32]).expect("32 bytes"), count: 0 };
    let (out, back) = if host { (32, 0) } else { (0, 32) };
    Ok(Met { mouth: Mouth(seal(out)), ear: Ear(seal(back)), lasting: all[64..].try_into().expect("32 bytes"), which })
}

impl Mouth {
    pub fn say(&mut self, to: &mut impl Write, word: &Word) -> Result<()> {
        let nonce = self.0.nonce();
        let sealed = self.0.with.encrypt(&nonce, word.bytes().as_slice()).map_err(|_| wrong("too much"))?;
        to.write_all(&[&(sealed.len() as u32).to_le_bytes()[..], &sealed].concat())
    }
}

impl Ear {
    /// A word of a newer version that this one does not know is passed over.
    pub fn hear(&mut self, from: &mut impl Read) -> Result<Option<Word>> {
        let mut size = [0; 4];
        from.read_exact(&mut size)?;
        let size = u32::from_le_bytes(size) as usize;
        if !(17..=MOST).contains(&size) {
            return Err(wrong("a bad size"));
        }
        let mut sealed = vec![0; size];
        from.read_exact(&mut sealed)?;
        let nonce = self.0.nonce();
        let open = self.0.with.decrypt(&nonce, sealed.as_slice()).map_err(|_| wrong("somebody changed it"))?;
        Ok(Word::read(&open))
    }
}

// ---- what they say

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

    pub fn name(self) -> &'static str {
        ["left", "right", "top", "bottom"][self as usize]
    }

    pub fn from(name: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|side| side.name() == name)
    }

    /// Where this computer stands, seen from the other one.
    pub fn other(self) -> Side {
        [Side::Right, Side::Left, Side::Bottom, Side::Top][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    /// The name, the system and the version, as JSON.
    Hello(String),
    Beat,
    /// The mouse comes in at the edge between both. How far along it, from 0 to 1.
    Enter(f32),
    /// The mouse goes back over the same edge.
    Leave(f32),
    /// The mouse of this computer is its own again, because somebody took it or something is wrong.
    Release,
    /// In points, not in pixels, so it is as fast on both.
    Move(f32, f32),
    /// 0 left, 1 right, 2 middle, 3 back, 4 forward
    Button(u8, bool),
    /// In notches of 120. A touch pad sends small ones.
    Wheel(f32, f32),
    /// A key by its place on the keyboard, as USB counts them.
    Key(u16, bool),
    /// Something was copied: what it is, and how big. The parts follow.
    Copied(Kind, u32),
    Part(Vec<u8>),
    /// A page that was carried over the edge.
    Page(String),
    /// Where the other computer stands now, as the one who hears it has to keep it.
    Stands(Side),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Text,
    Picture,
}

impl Word {
    pub fn bytes(&self) -> Vec<u8> {
        let two = |mark: u8, x: f32, y: f32| [&[mark][..], &x.to_le_bytes(), &y.to_le_bytes()].concat();
        match self {
            Word::Hello(text) => [&[1], text.as_bytes()].concat(),
            Word::Beat => vec![2],
            Word::Enter(at) => [&[3][..], &at.to_le_bytes()].concat(),
            Word::Leave(at) => [&[4][..], &at.to_le_bytes()].concat(),
            Word::Release => vec![5],
            Word::Move(x, y) => two(6, *x, *y),
            Word::Button(which, down) => vec![7, *which, u8::from(*down)],
            Word::Wheel(x, y) => two(8, *x, *y),
            Word::Key(key, down) => [&[9][..], &key.to_le_bytes(), &[u8::from(*down)]].concat(),
            Word::Copied(kind, size) => [&[10, u8::from(*kind == Kind::Picture)][..], &size.to_le_bytes()].concat(),
            Word::Part(data) => [&[11], data.as_slice()].concat(),
            Word::Page(address) => [&[12], address.as_bytes()].concat(),
            Word::Stands(side) => vec![13, *side as u8],
        }
    }

    pub fn read(data: &[u8]) -> Option<Word> {
        let (mark, rest) = data.split_first()?;
        let number = |at: usize| rest.get(at..at + 4).map(|part| f32::from_le_bytes(part.try_into().expect("4 bytes"))).filter(|number| number.is_finite());
        let text = || String::from_utf8(rest.to_vec()).ok();
        let small = |number: f32| number.clamp(-20_000.0, 20_000.0);
        Some(match mark {
            1 => Word::Hello(text()?),
            2 => Word::Beat,
            3 => Word::Enter(number(0)?.clamp(0.0, 1.0)),
            4 => Word::Leave(number(0)?.clamp(0.0, 1.0)),
            5 => Word::Release,
            6 => Word::Move(small(number(0)?), small(number(4)?)),
            7 => Word::Button(*rest.first().filter(|which| **which < 5)?, *rest.get(1)? != 0),
            8 => Word::Wheel(small(number(0)?), small(number(4)?)),
            9 => Word::Key(u16::from_le_bytes(rest.get(..2)?.try_into().ok()?), *rest.get(2)? != 0),
            10 => Word::Copied(if *rest.first()? == 1 { Kind::Picture } else { Kind::Text }, u32::from_le_bytes(rest.get(1..5)?.try_into().ok()?)),
            11 => Word::Part(rest.to_vec()),
            12 => Word::Page(text()?),
            13 => Word::Stands(*Side::ALL.get(usize::from(*rest.first()?))?),
            _ => return None,
        })
    }
}

/// Only pages of the web are opened for the other computer. Nothing that could start a program.
pub fn page(address: &str) -> Option<&str> {
    let address = address.trim();
    let lower = address.get(..8).unwrap_or(address).to_ascii_lowercase();
    let start = if lower.starts_with("https://") { 8 } else if lower.starts_with("http://") { 7 } else { return None };
    (address.len() > start && address.len() <= 8000 && !address.chars().any(|letter| letter.is_control() || letter.is_whitespace() || matches!(letter, '"' | '<' | '>'))).then_some(address)
}

/// The address bar of a browser leaves out how the page is fetched.
pub fn whole(shown: &str) -> Option<String> {
    let shown = shown.trim();
    if page(shown).is_some() {
        return Some(shown.into());
    }
    let host = shown.split(['/', '?', '#']).next()?;
    let plain = host.split(':').next()?;
    let fits = !shown.contains("://") && !shown.contains(char::is_whitespace) && plain.contains('.') && plain.split('.').all(|part| !part.is_empty()) || plain == "localhost";
    let address = format!("{}{shown}", if plain == "localhost" || plain.parse::<Ipv4Addr>().is_ok() { "http://" } else { "https://" });
    (fits && page(&address).is_some()).then_some(address)
}

// ---- the line to the other computer

/// What waits to be said. The mouse goes before what was copied, and steps of the mouse that wait are put together.
#[derive(Default)]
pub struct Out {
    wait: Mutex<Waiting>,
    bell: Condvar,
}

#[derive(Default)]
struct Waiting {
    quick: VecDeque<Word>,
    slow: VecDeque<Word>,
    shut: bool,
}

impl Out {
    fn lock(&self) -> std::sync::MutexGuard<'_, Waiting> {
        self.wait.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn say(&self, word: Word) {
        let mut wait = self.lock();
        if let (Some(Word::Move(x, y)), Word::Move(dx, dy)) = (wait.quick.back_mut(), &word) {
            (*x, *y) = (*x + dx, *y + dy);
        } else if wait.quick.len() < 5000 {
            wait.quick.push_back(word);
        } else {
            // Nobody takes anything any more. Better no line than one that leaves out that a key was let go.
            wait.shut = true;
        }
        self.bell.notify_one();
    }

    /// What was copied last. What was copied before and has not gone yet is not worth sending any more.
    pub fn copied(&self, kind: Kind, data: &[u8]) {
        let mut wait = self.lock();
        wait.slow = [Word::Copied(kind, data.len() as u32)].into_iter().chain(data.chunks(PART).map(|part| Word::Part(part.to_vec()))).collect();
        self.bell.notify_one();
    }

    pub fn shut(&self) {
        self.lock().shut = true;
        self.bell.notify_all();
    }

    /// Nothing once it is shut. A beat when nobody had anything to say for a second.
    fn next(&self) -> Option<Word> {
        let mut wait = self.lock();
        let end = Instant::now() + Duration::from_secs(1);
        loop {
            if wait.shut {
                return None;
            }
            if let Some(word) = wait.quick.pop_front().or_else(|| wait.slow.pop_front()) {
                return Some(word);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Some(Word::Beat);
            }
            wait = self.bell.wait_timeout(wait, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
    }

    /// Says everything until the line breaks.
    pub fn speak(&self, stream: &mut TcpStream, mut mouth: Mouth) {
        while let Some(word) = self.next() {
            if mouth.say(stream, &word).is_err() {
                break;
            }
        }
        let _ = stream.shutdown(Shutdown::Both);
    }
}

/// Puts the parts together again.
#[derive(Default)]
pub struct Parcel(Option<(Kind, usize, Vec<u8>)>);

impl Parcel {
    pub fn take(&mut self, word: &Word) -> Option<(Kind, Vec<u8>)> {
        match word {
            Word::Copied(kind, size) => {
                let size = *size as usize;
                self.0 = (size > 0 && size <= ROOM).then(|| (*kind, size, Vec::new()));
            }
            Word::Part(part) => {
                let (_, size, data) = self.0.as_mut()?;
                data.extend_from_slice(part);
                if data.len() > *size {
                    self.0 = None;
                } else if data.len() == *size {
                    return self.0.take().map(|(kind, _, data)| (kind, data));
                }
            }
            _ => {}
        }
        None
    }
}

/// Prepares a fresh connection: nobody has to wait for a full packet, and a silent other side is noticed.
pub fn ready(stream: &TcpStream, wait: Duration) -> Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(wait))?;
    stream.set_write_timeout(Some(wait))
}

// ---- finding each other in the same network

/// Asks everybody in the network for the one who has this key. Only that one understands the question and answers.
pub fn find(key: &Key, wait: Duration) -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.set_broadcast(true).ok()?;
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).ok()?;
    let ask = [&MARK[..], &nonce, &tag(key, &[b"where", &nonce])].concat();
    let end = Instant::now() + wait;
    while Instant::now() < end {
        let _ = socket.send_to(&ask, (Ipv4Addr::BROADCAST, PORT));
        // For a check on one computer, and for a program beside it.
        let _ = socket.send_to(&ask, (Ipv4Addr::LOCALHOST, PORT));
        socket.set_read_timeout(Some(Duration::from_millis(400))).ok()?;
        let mut answer = [0u8; 64];
        while let Ok((size, from)) = socket.recv_from(&mut answer) {
            if size == 20 && answer.starts_with(MARK) && same(&answer[4..20], &tag(key, &[b"here", &nonce])) {
                return Some(from.ip());
            }
        }
    }
    None
}

/// The answer to such a question, if it was meant for this computer.
pub fn answer(ask: &[u8], keys: &[Key]) -> Option<Vec<u8>> {
    if ask.len() != 36 || !ask.starts_with(MARK) {
        return None;
    }
    let nonce = &ask[4..20];
    let key = keys.iter().find(|key| same(&ask[20..], &tag(key, &[b"where", nonce])))?;
    Some([&MARK[..], &tag(key, &[b"here", nonce])].concat())
}

/// Where this computer is in its network, for somebody who has to type it.
pub fn address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Nothing is sent. The system only says which way it would take.
    socket.connect(SocketAddr::from(([192, 0, 2, 1], 9))).ok()?;
    socket.local_addr().ok().map(|address| address.ip()).filter(|address| !address.is_loopback())
}

// ---- where the mouse goes

/// A screen: left, top, right, bottom. The last two are the first ones outside.
pub type Screen = (f64, f64, f64, f64);

fn holds(screen: &Screen, x: f64, y: f64) -> bool {
    x >= screen.0 && x < screen.2 && y >= screen.1 && y < screen.3
}

fn bounds(screens: &[Screen]) -> Option<Screen> {
    screens.iter().copied().reduce(|one, two| (one.0.min(two.0), one.1.min(two.1), one.2.max(two.2), one.3.max(two.3)))
}

/// The mouse stands on `from` and wants to go to `to`. If that leads over the edge to the other computer: how far along it.
pub fn crosses(screens: &[Screen], side: Side, from: (f64, f64), to: (f64, f64)) -> Option<f32> {
    // A computer whose screens are off may have none. The way back stays open all the same.
    if screens.is_empty() {
        let step = [from.0 - to.0, to.0 - from.0, from.1 - to.1, to.1 - from.1][side as usize];
        return (step >= 1.0).then_some(0.5);
    }
    let here = screens.iter().find(|screen| holds(screen, from.0, from.1))?;
    let (x, y) = (to.0.clamp(here.0, here.2 - 1.0), to.1.clamp(here.1, here.3 - 1.0));
    let (out, next) = match side {
        Side::Left => (to.0 < here.0, (here.0 - 1.0, y)),
        Side::Right => (to.0 >= here.2, (here.2, y)),
        Side::Top => (to.1 < here.1, (x, here.1 - 1.0)),
        Side::Bottom => (to.1 >= here.3, (x, here.3)),
    };
    // Behind this edge may be another screen of this computer.
    if !out || screens.iter().any(|screen| holds(screen, next.0, next.1)) {
        return None;
    }
    let all = bounds(screens)?;
    Some(match side {
        Side::Left | Side::Right => (y - all.1) / (all.3 - all.1),
        Side::Top | Side::Bottom => (x - all.0) / (all.2 - all.0),
    } as f32)
}

/// Where the mouse comes in from the other computer.
pub fn enters(screens: &[Screen], side: Side, at: f32) -> (f64, f64) {
    let Some(all) = bounds(screens) else { return (0.0, 0.0) };
    let at = f64::from(at);
    let (flat, along) = match side {
        Side::Left | Side::Right => (true, all.1 + at * (all.3 - all.1)),
        Side::Top | Side::Bottom => (false, all.0 + at * (all.2 - all.0)),
    };
    // The screen that lies there. If there is a hole, the nearest one.
    let far = |screen: &Screen| {
        let (low, high) = if flat { (screen.1, screen.3) } else { (screen.0, screen.2) };
        (low - along).max(along - (high - 1.0)).max(0.0)
    };
    let out = |screen: &Screen| match side {
        Side::Left => screen.0,
        Side::Right => -screen.2,
        Side::Top => screen.1,
        Side::Bottom => -screen.3,
    };
    let screen = screens.iter().min_by(|one, two| far(one).total_cmp(&far(two)).then(out(one).total_cmp(&out(two)))).copied().unwrap_or(all);
    let along = if flat { along.clamp(screen.1, screen.3 - 1.0) } else { along.clamp(screen.0, screen.2 - 1.0) };
    match side {
        Side::Left => (screen.0 + 1.0, along),
        Side::Right => (screen.2 - 2.0, along),
        Side::Top => (along, screen.1 + 1.0),
        Side::Bottom => (along, screen.3 - 2.0),
    }
}

/// A step that stays on the screens.
pub fn stays(screens: &[Screen], from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    if screens.iter().any(|screen| holds(screen, to.0, to.1)) {
        return to;
    }
    let here = screens.iter().find(|screen| holds(screen, from.0, from.1)).or(screens.first());
    here.map_or(from, |here| (to.0.clamp(here.0, here.2 - 1.0), to.1.clamp(here.1, here.3 - 1.0)))
}

// ---- the keys

/// How Windows numbers the keys, and how USB does. The second list is for those with an E0 before them.
const PLAIN: &[(u8, u8)] = &[
    (0x01, 0x29), (0x02, 0x1e), (0x03, 0x1f), (0x04, 0x20), (0x05, 0x21), (0x06, 0x22), (0x07, 0x23), (0x08, 0x24), (0x09, 0x25), (0x0a, 0x26), (0x0b, 0x27), (0x0c, 0x2d), (0x0d, 0x2e), (0x0e, 0x2a), (0x0f, 0x2b),
    (0x10, 0x14), (0x11, 0x1a), (0x12, 0x08), (0x13, 0x15), (0x14, 0x17), (0x15, 0x1c), (0x16, 0x18), (0x17, 0x0c), (0x18, 0x12), (0x19, 0x13), (0x1a, 0x2f), (0x1b, 0x30), (0x1c, 0x28), (0x1d, 0xe0),
    (0x1e, 0x04), (0x1f, 0x16), (0x20, 0x07), (0x21, 0x09), (0x22, 0x0a), (0x23, 0x0b), (0x24, 0x0d), (0x25, 0x0e), (0x26, 0x0f), (0x27, 0x33), (0x28, 0x34), (0x29, 0x35), (0x2a, 0xe1), (0x2b, 0x31),
    (0x2c, 0x1d), (0x2d, 0x1b), (0x2e, 0x06), (0x2f, 0x19), (0x30, 0x05), (0x31, 0x11), (0x32, 0x10), (0x33, 0x36), (0x34, 0x37), (0x35, 0x38), (0x36, 0xe5), (0x37, 0x55), (0x38, 0xe2), (0x39, 0x2c), (0x3a, 0x39),
    (0x3b, 0x3a), (0x3c, 0x3b), (0x3d, 0x3c), (0x3e, 0x3d), (0x3f, 0x3e), (0x40, 0x3f), (0x41, 0x40), (0x42, 0x41), (0x43, 0x42), (0x44, 0x43), (0x57, 0x44), (0x58, 0x45), (0x46, 0x47),
    (0x47, 0x5f), (0x48, 0x60), (0x49, 0x61), (0x4a, 0x56), (0x4b, 0x5c), (0x4c, 0x5d), (0x4d, 0x5e), (0x4e, 0x57), (0x4f, 0x59), (0x50, 0x5a), (0x51, 0x5b), (0x52, 0x62), (0x53, 0x63), (0x56, 0x64),
];
const AFTER: &[(u8, u8)] = &[
    (0x1c, 0x58), (0x1d, 0xe4), (0x35, 0x54), (0x37, 0x46), (0x38, 0xe6), (0x45, 0x53), (0x47, 0x4a), (0x48, 0x52), (0x49, 0x4b), (0x4b, 0x50), (0x4d, 0x4f), (0x4f, 0x4d), (0x50, 0x51), (0x51, 0x4e), (0x52, 0x49), (0x53, 0x4c),
    (0x5b, 0xe3), (0x5c, 0xe7), (0x5d, 0x65),
];

pub fn usage(scan: u32, after: bool) -> Option<u16> {
    (if after { AFTER } else { PLAIN }).iter().find(|(known, _)| u32::from(*known) == scan).map(|(_, usage)| u16::from(*usage))
}

pub fn scan(usage: u16) -> Option<(u16, bool)> {
    let find = |list: &[(u8, u8)]| list.iter().find(|(_, known)| u16::from(*known) == usage).map(|(scan, _)| u16::from(*scan));
    find(PLAIN).map(|scan| (scan, false)).or_else(|| find(AFTER).map(|scan| (scan, true)))
}

/// What is Ctrl on Windows is Command on a Mac. So the shortcuts of the computer that is worked on stay where the fingers look for them.
pub fn turned(usage: u16) -> u16 {
    match usage {
        0xe0 => 0xe3,
        0xe3 => 0xe0,
        0xe4 => 0xe7,
        0xe7 => 0xe4,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::Arc;

    fn pair() -> (TcpStream, TcpStream) {
        let door = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let one = TcpStream::connect(door.local_addr().unwrap()).unwrap();
        (one, door.accept().unwrap().0)
    }

    fn met(guest: Key, host: Vec<Key>) -> (Result<Met>, Result<Met>, TcpStream, TcpStream) {
        let (mut one, mut two) = pair();
        for stream in [&one, &two] {
            ready(stream, Duration::from_secs(2)).unwrap();
        }
        let other = std::thread::spawn(move || {
            let met = meet(&mut two, &host, true);
            if met.is_err() {
                let _ = two.shutdown(Shutdown::Both);
            }
            (met, two)
        });
        let mine = meet(&mut one, &[guest], false);
        let (theirs, two) = other.join().unwrap();
        (mine, theirs, one, two)
    }

    #[test]
    fn codes() {
        let code = code();
        assert_eq!(code.len(), 14);
        assert_eq!(tidy(&code.to_lowercase()).unwrap(), code.replace('-', ""));
        assert_eq!(tidy("abcd efgh jklm").unwrap(), "ABCDEFGHJKLM");
        for bad in ["", "ABCD", "ABCD-EFGH-JKL0", "ABCD-EFGH-JKLMN", "ÇBCD-EFGH-JKLM"] {
            assert_eq!(tidy(bad), None);
        }
        assert_ne!(seed("ABCDEFGHJKLM"), seed("ABCDEFGHJKLN"));
    }

    #[test]
    fn two_who_know_each_other() {
        let (mine, theirs, mut one, mut two) = met(seed("B"), vec![seed("A"), seed("B")]);
        let (mut mine, mut theirs) = (mine.unwrap(), theirs.unwrap());
        assert_eq!((theirs.which, mine.lasting), (1, theirs.lasting));
        mine.mouth.say(&mut one, &Word::Key(4, true)).unwrap();
        mine.mouth.say(&mut one, &Word::Key(4, false)).unwrap();
        theirs.mouth.say(&mut two, &Word::Page("https://a.b".into())).unwrap();
        assert_eq!(theirs.ear.hear(&mut two).unwrap(), Some(Word::Key(4, true)));
        assert_eq!(theirs.ear.hear(&mut two).unwrap(), Some(Word::Key(4, false)));
        assert_eq!(mine.ear.hear(&mut one).unwrap(), Some(Word::Page("https://a.b".into())));
    }

    #[test]
    fn nobody_else_comes_in() {
        let (mine, theirs, ..) = met(seed("C"), vec![seed("A"), seed("B")]);
        assert!(mine.is_err() && theirs.is_err());
        let (mine, theirs, ..) = met(seed("C"), vec![]);
        assert!(mine.is_err() && theirs.is_err());
    }

    #[test]
    fn nothing_can_be_changed_or_said_twice() {
        let (mine, theirs, ..) = met(seed("A"), vec![seed("A")]);
        let (mut mine, mut theirs) = (mine.unwrap(), theirs.unwrap());
        let mut said = Vec::new();
        mine.mouth.say(&mut said, &Word::Button(0, true)).unwrap();
        assert!(theirs.ear.hear(&mut said.as_slice()).is_ok());
        assert!(theirs.ear.hear(&mut said.as_slice()).is_err());
        let mut said = Vec::new();
        mine.mouth.say(&mut said, &Word::Beat).unwrap();
        *said.last_mut().unwrap() ^= 1;
        assert!(theirs.ear.hear(&mut said.as_slice()).is_err());
        assert!(theirs.ear.hear(&mut [255u8; 40].as_slice()).is_err());
    }

    #[test]
    fn words() {
        let all = [
            Word::Hello("{\"name\":\"Çağrı\"}".into()), Word::Beat, Word::Enter(0.25), Word::Leave(1.0), Word::Release, Word::Move(-3.5, 12.0), Word::Button(4, true), Word::Wheel(0.0, -120.0), Word::Key(0xe7, false),
            Word::Copied(Kind::Picture, 70_000), Word::Copied(Kind::Text, 1), Word::Part(vec![1, 2, 3]), Word::Page("https://x.y/?q=ş".into()), Word::Stands(Side::Top),
        ];
        for word in all {
            let bytes = word.bytes();
            assert_eq!(Word::read(&bytes), Some(word));
            for cut in 0..bytes.len() {
                let _ = Word::read(&bytes[..cut]);
            }
        }
        for bad in [&[][..], &[99], &[7, 9, 1], &[13, 4], &[6, 0, 0, 0xc0, 0x7f, 0, 0, 0, 0]] {
            assert_eq!(Word::read(bad), None);
        }
    }

    #[test]
    fn only_pages_are_opened() {
        for good in ["https://github.com/a?b=c#d", "HTTP://x.y", " https://x.y "] {
            assert!(page(good).is_some(), "{good}");
        }
        for bad in ["", "https://", "file:///C:/a.exe", "javascript:alert(1)", "https://x.y/\" & calc", "https://x.y/a b", "ms-settings:x", "C:\\a.exe"] {
            assert!(page(bad).is_none(), "{bad}");
        }
        assert_eq!(whole("github.com/a/b").unwrap(), "https://github.com/a/b");
        assert_eq!(whole("localhost:3000/x").unwrap(), "http://localhost:3000/x");
        assert_eq!(whole("192.168.1.4:80").unwrap(), "http://192.168.1.4:80");
        assert_eq!(whole("http://x.y").unwrap(), "http://x.y");
        for bad in ["", "what is a cat", "chrome://settings", "file:///etc", "kedi", "a..b"] {
            assert_eq!(whole(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_mouse_goes_before_a_picture() {
        let out = Out::default();
        out.copied(Kind::Picture, &vec![7; PART * 2 + 5]);
        for _ in 0..3 {
            out.say(Word::Move(1.0, 2.0));
        }
        out.say(Word::Button(0, true));
        out.say(Word::Move(1.0, 0.0));
        assert_eq!(out.next(), Some(Word::Move(3.0, 6.0)));
        assert_eq!(out.next(), Some(Word::Button(0, true)));
        assert_eq!(out.next(), Some(Word::Move(1.0, 0.0)));
        let mut parcel = Parcel::default();
        let mut whole = None;
        for _ in 0..4 {
            whole = parcel.take(&out.next().unwrap());
        }
        assert_eq!(whole.unwrap(), (Kind::Picture, vec![7; PART * 2 + 5]));
        assert_eq!(parcel.take(&Word::Part(vec![1])), None);
        parcel.take(&Word::Copied(Kind::Text, 2));
        assert_eq!(parcel.take(&Word::Part(vec![1, 2, 3])), None);
        assert_eq!(out.next(), Some(Word::Beat));
        out.shut();
        assert_eq!(out.next(), None);
    }

    #[test]
    fn a_whole_talk() {
        let (mine, theirs, mut one, mut two) = met(seed("A"), vec![seed("A")]);
        let (mine, mut theirs) = (mine.unwrap(), theirs.unwrap());
        let out = Arc::new(Out::default());
        let speaker = { let out = out.clone(); std::thread::spawn(move || out.speak(&mut one, mine.mouth)) };
        let picture: Vec<u8> = (0..3_000_000u32).map(|at| (at % 251) as u8).collect();
        out.copied(Kind::Picture, &picture);
        out.say(Word::Key(4, true));
        let (mut parcel, mut key) = (Parcel::default(), false);
        loop {
            let word = theirs.ear.hear(&mut two).unwrap().unwrap();
            key |= word == Word::Key(4, true);
            if let Some((_, data)) = parcel.take(&word) {
                assert!(data == picture && key);
                break;
            }
        }
        out.shut();
        speaker.join().unwrap();
        assert!(theirs.ear.hear(&mut two).is_err());
    }

    #[test]
    fn they_find_each_other() {
        let keys = [seed("A"), seed("B")];
        let nonce = [5u8; 16];
        let ask = [&MARK[..], &nonce, &tag(&keys[1], &[b"where", &nonce])].concat();
        assert_eq!(answer(&ask, &keys).unwrap(), [&MARK[..], &tag(&keys[1], &[b"here", &nonce])].concat());
        assert_eq!(answer(&ask, &keys[..1]), None);
        assert_eq!(answer(b"hello", &keys), None);
    }

    #[test]
    fn the_edge() {
        let one = [(0.0, 0.0, 1920.0, 1080.0)];
        assert_eq!(crosses(&one, Side::Right, (1919.0, 540.0), (1925.0, 540.0)), Some(0.5));
        assert_eq!(crosses(&one, Side::Right, (1919.0, 540.0), (1919.0, 541.0)), None);
        assert_eq!(crosses(&one, Side::Left, (1919.0, 540.0), (1925.0, 540.0)), None);
        assert_eq!(crosses(&one, Side::Left, (0.0, 0.0), (-1.0, -9.0)), Some(0.0));
        // A second screen on the right, a little lower. Only its own right edge leads out, and the part that it does not cover.
        let two = [(0.0, 0.0, 1920.0, 1080.0), (1920.0, 200.0, 3840.0, 1280.0)];
        assert_eq!(crosses(&two, Side::Right, (1919.0, 540.0), (1925.0, 540.0)), None);
        assert!(crosses(&two, Side::Right, (1919.0, 100.0), (1925.0, 100.0)).is_some());
        assert!(crosses(&two, Side::Right, (3839.0, 540.0), (3841.0, 540.0)).is_some());
        for screens in [&one[..], &two[..]] {
            for side in Side::ALL {
                for at in [0.0, 0.3, 0.5, 0.99, 1.0] {
                    let (x, y) = enters(screens, side, at);
                    assert!(screens.iter().any(|screen| holds(screen, x, y)), "{side:?} {at} {x} {y}");
                    // Straight back out again, at the same place.
                    let (dx, dy) = [(-5.0, 0.0), (5.0, 0.0), (0.0, -5.0), (0.0, 5.0)][side as usize];
                    let back = crosses(screens, side, (x, y), (x + dx, y + dy)).unwrap();
                    assert!((back - at).abs() < 0.16, "{side:?} {at} {back}");
                }
            }
        }
        assert_eq!(crosses(&[], Side::Left, (0.0, 0.0), (-3.0, 0.0)), Some(0.5));
        assert_eq!(crosses(&[], Side::Left, (0.0, 0.0), (3.0, 9.0)), None);
        assert_eq!(enters(&two, Side::Right, 0.5).0, 3838.0);
        assert_eq!(stays(&one, (5.0, 5.0), (-4.0, 2000.0)), (0.0, 1079.0));
        assert_eq!(stays(&two, (1919.0, 500.0), (1930.0, 500.0)), (1930.0, 500.0));
    }

    #[test]
    fn every_key_comes_back() {
        for (list, after) in [(PLAIN, false), (AFTER, true)] {
            for (number, _) in list {
                let name = usage(u32::from(*number), after).unwrap();
                assert_eq!(scan(name), Some((u16::from(*number), after)));
                assert_eq!(turned(turned(name)), name);
            }
        }
        assert_eq!((usage(0x1e, false), usage(0x5b, true), usage(0x99, false)), (Some(4), Some(0xe3), None));
    }
}
