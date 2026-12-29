//! Friends: who they are, how two people get to know each other, and what one sees of the other's city.
//! Every two friends have a key that only their two computers know. What a friend may see is locked with it and put into a box on the server,
//! which can neither open it nor say whose it is. mac/Sources/Friends.swift does the same, and shared/friends.txt keeps the two equal.
//!
//! How two people meet: one sends a link with a secret in it. The other puts a public key into a box that follows from the secret, and the first one answers with his.
//! He has promised that key in the first box already, so nobody in between can look for one that suits. Then both see the same four signs and say yes.
use crate::town::House;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, ChaCha20Poly1305};
use chrono::{DateTime, Local};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use x25519_dalek::{PublicKey, StaticSecret};

type Key = [u8; 32];
const DAY: i64 = 86_400;
/// Friends, with the ones who are still on the way.
pub const MOST: usize = 30;
const HOUSES: usize = 120;
pub const SHAPES: [&str; 5] = ["house", "block", "tower", "steps", "round"];
pub const ROOFS: [&str; 5] = ["none", "garden", "mast", "pool", "sign"];
const SIGNS: [&str; 64] = [
    "🐶", "🐱", "🐭", "🐰", "🦊", "🐻", "🐼", "🐸", "🐵", "🐔", "🐧", "🦆", "🦉", "🐝", "🐢", "🐙", "🐳", "🐘", "🌵", "🌲", "🌻", "🍄", "🌙", "⭐", "⚡", "🔥", "🌈", "❄️", "🍎", "🍋", "🍉", "🍇",
    "🍓", "🥕", "🌽", "🍕", "🍔", "🍩", "🍪", "🎂", "⚽", "🏀", "🎾", "🎲", "🎸", "🎺", "🥁", "🎨", "🚗", "🚌", "🚜", "🚲", "🚀", "⛵", "✈️", "🚂", "⏰", "💡", "🔑", "🔔", "🎁", "📷", "☂️", "👑",
];

fn text(data: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(data)
}

fn key(text: &str) -> Option<Key> {
    URL_SAFE_NO_PAD.decode(text).ok()?.try_into().ok()
}

pub fn random() -> Key {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("Windows has no random numbers");
    bytes
}

/// Another secret out of a secret, one for each purpose.
fn derive(secret: &[u8], salt: &[u8], purpose: &str) -> Key {
    let mut out = [0; 32];
    Hkdf::<Sha256>::new(Some(salt), secret).expand(purpose.as_bytes(), &mut out).expect("32 bytes are few");
    out
}

const SALT: &[u8] = b"kavra friends 1";

/// Locks something for one box. All of them are as long as a multiple of a kilobyte, so that the length says little.
fn seal(lock: &Key, place: &str, data: &[u8], nonce: [u8; 12]) -> Vec<u8> {
    let mut plain = (data.len() as u16).to_le_bytes().to_vec();
    plain.extend_from_slice(data);
    plain.resize(plain.len().next_multiple_of(1024), 0);
    let mut all = nonce.to_vec();
    all.extend(ChaCha20Poly1305::new(lock.into()).encrypt(&nonce.into(), Payload { msg: &plain, aad: place.as_bytes() }).expect("it is short"));
    all
}

fn unseal(lock: &Key, place: &str, all: &[u8]) -> Option<Vec<u8>> {
    let (nonce, locked) = all.split_at_checked(12)?;
    let mut plain = ChaCha20Poly1305::new(lock.into()).decrypt(nonce.into(), Payload { msg: locked, aad: place.as_bytes() }).ok()?;
    let size = usize::from(u16::from_le_bytes([*plain.first()?, *plain.get(1)?]));
    plain.drain(..2);
    (size <= plain.len()).then(|| plain[..size].to_vec())
}

fn fresh() -> [u8; 12] {
    random()[..12].try_into().unwrap()
}

/// A name without line breaks, invisible signs and signs that turn the writing around.
pub fn clean(name: &str) -> String {
    let odd = |sign: &char| sign.is_control() || matches!(*sign, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    name.chars().filter(|sign| !odd(sign)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(24).collect::<String>().trim().into()
}

// ---- what a friend sees

/// One house, as a friend sees it. Neither its folder nor what was asked there ever gets in here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    /// The name of the project, only for friends who may see it.
    pub n: String,
    /// The person's own house.
    pub o: bool,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub r: u8,
    pub w: u8,
    pub l: u8,
    /// Finished.
    pub f: bool,
    /// Jobs, days with work, jobs of today, and the day of the last one.
    pub j: u32,
    pub d: u32,
    pub t: u32,
    pub a: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct City {
    pub at: i64,
    pub who: String,
    pub name: String,
    /// The day it is about, and the jobs of the seven days up to it.
    pub day: String,
    pub week: Vec<u32>,
    pub tokens: u64,
    pub houses: Vec<Card>,
}

/// Picks what a friend may see. Everything that is not named here stays on this computer.
pub fn city(houses: &BTreeMap<String, House>, looks: &Value, who: &str, names: bool, now: DateTime<Local>) -> City {
    let today = now.date_naive();
    let mut week = vec![0u32; 7];
    let mut tokens = 0;
    let mut all = Vec::new();
    for (key, house) in houses {
        let look = &looks["all"][key];
        if !look.is_object() || look["hidden"] == true {
            continue;
        }
        for (day, (jobs, used)) in &house.days {
            let ago = (today - *day).num_days();
            if (0..7).contains(&ago) {
                week[6 - ago as usize] += *jobs as u32;
                tokens += used;
            }
        }
        let small = |name: &str, most: u64| look[name].as_u64().unwrap_or(0).min(most) as u8;
        let kind = |name: &str, all: &[&str]| all.iter().position(|one| look[name] == *one).unwrap_or(0) as u8;
        let own = key.is_empty();
        let name = look["name"].as_str().filter(|name| !name.is_empty()).unwrap_or(if own { "" } else { &house.name });
        all.push(Card {
            n: if names { clean(name) } else { String::new() },
            o: own,
            x: small("x", 14),
            y: small("y", 14),
            s: kind("shape", &SHAPES),
            r: kind("roof", &ROOFS),
            w: small("wall", 5),
            l: small("light", 3),
            f: look["flag"] == true,
            j: house.days.values().map(|day| day.0).sum::<u64>() as u32,
            d: house.days.values().filter(|day| **day != (0, 0)).count() as u32,
            t: house.days.get(&today).map_or(0, |day| day.0 as u32),
            a: house.last / DAY * DAY,
        });
    }
    all.sort_by_key(|card| (std::cmp::Reverse(card.j), card.x, card.y));
    all.truncate(HOUSES);
    City { at: now.timestamp(), who: who.into(), name: clean(looks["town"].as_str().unwrap_or("")), day: today.to_string(), week, tokens, houses: all }
}

/// What a friend has sent is nothing but data: every number is held to its limits, and every name is cleaned.
pub fn tidy(mut city: City) -> City {
    city.who = clean(&city.who);
    city.name = clean(&city.name);
    city.day = city.day.chars().filter(|sign| sign.is_ascii_digit() || *sign == '-').take(10).collect();
    city.week.resize(7, 0);
    city.week.iter_mut().for_each(|jobs| *jobs = (*jobs).min(99_999));
    city.tokens = city.tokens.min(1_000_000_000_000);
    city.houses.truncate(HOUSES);
    let mut taken = std::collections::HashSet::new();
    city.houses.retain(|card| card.x < 15 && card.y < 15 && taken.insert((card.x, card.y)));
    let mut own = false;
    for card in &mut city.houses {
        card.n = clean(&card.n);
        card.o = card.o && !own;
        own |= card.o;
        (card.s, card.r, card.w, card.l) = (card.s.min(4), card.r.min(4), card.w.min(5), card.l.min(3));
        (card.j, card.d, card.t) = (card.j.min(999_999), card.d.min(99_999), card.t.min(9999));
        card.a = card.a.clamp(0, 9_999_999_999);
    }
    city
}

// ---- who the friends are

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// The link is out, and nobody has used it yet.
    #[default]
    Sent,
    /// This person has used somebody's link and waits for the answer.
    Joined,
    /// Both keys are there. The person compares the signs and says yes or no.
    Met,
    Friend,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Friend {
    pub id: String,
    pub stage: Stage,
    pub name: String,
    /// When this stage began.
    pub since: i64,
    /// The four signs.
    pub signs: Vec<String>,
    /// This person made the link.
    first: bool,
    /// Only while they get to know each other: the secret of the link, the own secret key and the number that hides the promise.
    secret: String,
    own: String,
    salt: String,
    /// The key that only the two have.
    key: String,
    /// What the own boxes open with. The friend does not have it.
    pen: String,
    /// The friend may see the names of the projects.
    pub names: bool,
    /// The time of the newest city from the friend. An older one is not believed.
    pub seen: i64,
    /// What was sent last, and when.
    sum: String,
    sent: i64,
    #[serde(skip)]
    tried: i64,
    #[serde(skip)]
    looked: i64,
    /// The friend has emptied the box.
    pub gone: bool,
    #[serde(skip)]
    pub city: Option<City>,
}

/// What the first and the second box say. The first one gives its key only after the second one is there.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Hello {
    who: String,
    promise: String,
    key: String,
    salt: String,
}

/// The server, or something that plays it.
pub trait Boxes {
    /// Gives the code and what was in it. Nothing if nobody answered.
    fn take(&mut self, place: &str) -> Option<(u32, Vec<u8>)>;
    fn put(&mut self, place: &str, pen: &str, data: &[u8], brief: bool) -> Option<u32>;
    fn empty(&mut self, place: &str, pen: &str) -> Option<u32>;
}

#[derive(Debug, PartialEq)]
pub enum News {
    /// Somebody wants to be a friend, the person should look at the signs.
    Met(String),
    /// The first look at a friend's city.
    Friend(String),
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// The name that friends see.
    pub me: String,
    pub friends: Vec<Friend>,
    /// Boxes that are to be emptied: place, pen, and until when it is worth trying.
    trash: Vec<(String, String, i64)>,
    /// After trouble with the net it waits a little.
    #[serde(skip)]
    rest: i64,
}

fn promise(public: &[u8], salt: &[u8]) -> String {
    text(&Sha256::new().chain_update(b"kavra friends 1 promise").chain_update(public).chain_update(salt).finalize())
}

/// The key of two people, out of their keys and the secret of the link.
fn shared(own: &Key, theirs: &Key, first: bool, secret: &Key) -> Option<Key> {
    let own = StaticSecret::from(*own);
    let (mine, theirs) = (PublicKey::from(&own), PublicKey::from(*theirs));
    let both = own.diffie_hellman(&theirs);
    if !both.was_contributory() {
        return None;
    }
    let (one, two) = if first { (mine, theirs) } else { (theirs, mine) };
    let all = Sha256::new().chain_update(one.as_bytes()).chain_update(two.as_bytes()).finalize();
    Some(derive(both.as_bytes(), secret, &format!("friends {}", text(&all))))
}

fn signs(lock: &Key) -> Vec<String> {
    derive(lock, SALT, "signs")[..4].iter().map(|byte| SIGNS[usize::from(byte & 63)].to_string()).collect()
}

/// Place and key of a box: the one of the first or of the second person.
fn spot(secret: &Key, first: bool) -> (String, Key) {
    let who = if first { "first" } else { "second" };
    (text(&derive(secret, SALT, &format!("place of the {who}"))), derive(secret, SALT, &format!("lock of the {who}")))
}

fn pen(friend: &Friend, purpose: &str) -> String {
    text(&derive(friend.pen.as_bytes(), SALT, purpose))
}

impl Friend {
    fn new(first: bool, secret: Key, now: i64) -> Friend {
        Friend { id: text(&random())[..12].into(), stage: if first { Stage::Sent } else { Stage::Joined }, since: now, first, secret: text(&secret), own: text(&random()), salt: text(&random()), pen: text(&random()), ..Default::default() }
    }

    /// The box this computer fills and the one it reads.
    fn spots(&self) -> Option<((String, Key), (String, Key))> {
        let secret = key(if self.stage == Stage::Friend || self.stage == Stage::Met { &self.key } else { &self.secret })?;
        Some((spot(&secret, self.first), spot(&secret, !self.first)))
    }

    fn public(&self) -> Option<Key> {
        Some(PublicKey::from(&StaticSecret::from(key(&self.own)?)).to_bytes())
    }

    fn hello(&self, me: &str, open: bool) -> Option<Vec<u8>> {
        let public = self.public()?;
        let said = Hello { who: me.into(), promise: if self.first { promise(&public, &key(&self.salt)?) } else { String::new() }, key: if open || !self.first { text(&public) } else { String::new() }, salt: if open && self.first { self.salt.clone() } else { String::new() } };
        serde_json::to_vec(&said).ok()
    }

    /// Both keys are here.
    fn meet(&mut self, theirs: &Key, name: &str, now: i64) -> bool {
        let Some(lock) = key(&self.own).zip(key(&self.secret)).and_then(|(own, secret)| shared(&own, theirs, self.first, &secret)) else { return false };
        self.signs = signs(&lock);
        self.key = text(&lock);
        self.name = clean(name);
        (self.stage, self.since) = (Stage::Met, now);
        (self.secret, self.own, self.salt, self.sum, self.sent) = Default::default();
        true
    }
}

/// The secret in a link, or alone.
pub fn read(link: &str) -> Option<Key> {
    let link = link.trim();
    key(link.rsplit_once('#').map_or(link, |(_, end)| end)).filter(|_| link.len() < 300)
}

impl Book {
    /// Makes a link for one person. The page behind it only explains, the secret stands behind the # and never reaches the server.
    pub fn invite(&mut self, now: i64) -> bool {
        if self.me.is_empty() || self.friends.len() >= MOST {
            return false;
        }
        self.friends.push(Friend::new(true, random(), now));
        true
    }

    pub fn join(&mut self, link: &str, now: i64) -> bool {
        let Some(secret) = read(link) else { return false };
        // The own link does not lead to a friend.
        if self.me.is_empty() || self.friends.len() >= MOST || self.friends.iter().any(|friend| friend.secret == text(&secret)) {
            return false;
        }
        self.friends.push(Friend::new(false, secret, now));
        true
    }

    pub fn link(friend: &Friend, base: &str) -> Option<String> {
        (friend.stage == Stage::Sent).then(|| format!("{base}/friend/#{}", friend.secret))
    }

    /// The signs are the same.
    pub fn yes(&mut self, id: &str, now: i64) {
        if let Some(friend) = self.friends.iter_mut().find(|friend| friend.id == id && friend.stage == Stage::Met) {
            (friend.stage, friend.since, friend.tried) = (Stage::Friend, now, 0);
        }
    }

    /// No, or not any more. The key is forgotten at once, and the own box is emptied as soon as the server answers.
    pub fn no(&mut self, id: &str, now: i64) {
        let Some(at) = self.friends.iter().position(|friend| friend.id == id) else { return };
        let friend = self.friends.remove(at);
        if let Some(((place, _), _)) = friend.spots() {
            match friend.stage {
                Stage::Friend => self.trash.push((place, pen(&friend, "city"), now + 45 * DAY)),
                Stage::Sent | Stage::Joined => self.trash.push((place, pen(&friend, "hello"), now + DAY)),
                Stage::Met => {}
            }
        }
    }

    pub fn names(&mut self, id: &str, on: bool) {
        if let Some(friend) = self.friends.iter_mut().find(|friend| friend.id == id) {
            (friend.names, friend.sent, friend.tried) = (on, 0, 0);
        }
    }

    /// Whether anything is to be done without the person.
    pub fn busy(&self) -> bool {
        !self.friends.is_empty() || !self.trash.is_empty()
    }

    /// When to look again, in seconds.
    pub fn pause(&self, now: i64, open: bool, wait: i64) -> i64 {
        let next = self.friends.iter().map(|friend| match friend.stage {
            _ if friend.gone && friend.stage == Stage::Joined => i64::MAX,
            Stage::Sent | Stage::Joined => friend.tried + if open || now - friend.since < 900 { 12.min(wait) } else { 300 },
            Stage::Met => i64::MAX,
            Stage::Friend => friend.sent.max(friend.tried) + wait,
        });
        next.chain((!self.trash.is_empty()).then_some(now)).min().unwrap_or(i64::MAX).max(self.rest).saturating_sub(now).clamp(1, 3600)
    }

    /// Does at most one thing with the server. Says whether it did, and what is new. `open` is true while the person looks at the friends.
    pub fn step(&mut self, boxes: &mut dyn Boxes, houses: Option<(&BTreeMap<String, House>, &Value)>, open: bool, wait: i64, now: DateTime<Local>) -> (bool, Option<News>) {
        let time = now.timestamp();
        // A link lives for a day. Whoever does not answer the question for a week does not want to.
        self.friends.retain(|friend| match friend.stage {
            Stage::Sent | Stage::Joined => time - friend.since < DAY,
            Stage::Met => time - friend.since < 7 * DAY,
            Stage::Friend => true,
        });
        self.trash.retain(|(_, _, end)| time < *end);
        if time < self.rest {
            return (false, None);
        }
        let me = self.me.clone();
        for friend in &mut self.friends {
            let due = match friend.stage {
                Stage::Sent | Stage::Joined => !friend.gone && time - friend.tried >= if open || time - friend.since < 900 { 12.min(wait) } else { 300 },
                _ => false,
            };
            if !due {
                continue;
            }
            let Some((mine, theirs)) = friend.spots() else { continue };
            friend.tried = time;
            return match friend.greet(boxes, &me, mine, theirs, time) {
                None => {
                    self.rest = time + 20;
                    (true, None)
                }
                Some(news) => (true, news),
            };
        }
        if let Some((place, pen, _)) = self.trash.first().cloned() {
            match boxes.empty(&place, &pen) {
                None | Some(429 | 500..) => self.rest = time + 60,
                Some(_) => drop(self.trash.remove(0)),
            }
            return (true, None);
        }
        for friend in self.friends.iter_mut().filter(|friend| friend.stage == Stage::Friend && time - friend.sent.max(friend.tried) >= wait) {
            friend.tried = time;
            if let Some((houses, looks)) = houses {
                let mut city = city(houses, looks, &me, friend.names, now);
                let sum = { let mut same = city.clone(); same.at = 0; text(&Sha256::digest(serde_json::to_vec(&same).unwrap_or_default())) };
                // Without anything new only once a week, so that the box does not disappear.
                if sum == friend.sum && friend.sent != 0 && time - friend.sent < 7 * DAY {
                    continue;
                }
                let Some(((place, lock), _)) = friend.spots() else { continue };
                let data = loop {
                    let data = serde_json::to_vec(&city).unwrap_or_default();
                    if data.len() <= 18_000 || city.houses.pop().is_none() {
                        break data;
                    }
                };
                match boxes.put(&place, &pen(friend, "city"), &seal(&lock, &place, &data, fresh()), false) {
                    Some(200) => (friend.sum, friend.sent) = (sum, time),
                    // Somebody else has filled this box first. That cannot happen by itself.
                    Some(403) => friend.sent = time,
                    _ => self.rest = time + 60,
                }
                return (true, None);
            }
        }
        if open {
            for friend in self.friends.iter_mut().filter(|friend| friend.stage == Stage::Friend && time - friend.looked >= if friend.city.is_none() { 15 } else { 300 }.min(wait)) {
                friend.looked = time;
                let Some((_, (place, lock))) = friend.spots() else { continue };
                match boxes.take(&place) {
                    None | Some((429 | 500.., _)) => self.rest = time + 20,
                    Some((200, data)) => {
                        let new = unseal(&lock, &place, &data).and_then(|data| serde_json::from_slice::<City>(&data).ok()).map(tidy);
                        // The server could show an old one again. It is not believed.
                        if let Some(city) = new.filter(|city| city.at >= friend.seen && city.at <= time + DAY) {
                            let first = friend.seen == 0;
                            friend.gone = false;
                            friend.seen = city.at;
                            if !city.who.is_empty() {
                                friend.name = city.who.clone();
                            }
                            friend.city = Some(city);
                            return (true, first.then(|| News::Friend(friend.name.clone())));
                        }
                    }
                    Some(_) => {
                        friend.gone = friend.seen != 0;
                        friend.city = None;
                    }
                }
                return (true, None);
            }
        }
        (false, None)
    }

    /// What the page is told. Neither keys nor secrets, except for the link that the person is to send.
    pub fn told(&self, base: &str, visit: &str) -> Value {
        let all: Vec<Value> = self.friends.iter().map(|friend| {
            let city = friend.city.as_ref().map(|city| json!({ "day": city.day, "week": city.week, "tokens": city.tokens, "at": city.at, "name": city.name }));
            json!({ "id": friend.id, "stage": friend.stage, "name": friend.name, "signs": friend.signs, "names": friend.names, "gone": friend.gone, "seen": friend.seen != 0, "since": friend.since, "link": Book::link(friend, base), "city": city })
        }).collect();
        let guest = self.friends.iter().find(|friend| friend.id == visit).and_then(|friend| friend.city.as_ref());
        json!({ "me": self.me, "friends": all, "full": self.friends.len() >= MOST, "guest": guest })
    }
}

impl Friend {
    /// One step of getting to know each other. Nothing if the server did not answer.
    fn greet(&mut self, boxes: &mut dyn Boxes, me: &str, mine: (String, Key), theirs: (String, Key), now: i64) -> Option<Option<News>> {
        let good = |code: u32| (code != 429 && code < 500).then_some(code);
        // First the own box. The second one looks before that whether the link is still good.
        if self.sent == 0 && self.first {
            let code = good(boxes.put(&mine.0, &pen(self, "hello"), &seal(&mine.1, &mine.0, &self.hello(me, false)?, fresh()), true)?)?;
            self.sent = if code == 200 { now } else { 0 };
            return Some(None);
        }
        let (code, data) = boxes.take(&theirs.0)?;
        good(code)?;
        let said: Option<Hello> = if code == 200 { unseal(&theirs.1, &theirs.0, &data).and_then(|data| serde_json::from_slice(&data).ok()) } else { None };
        let Some(said) = said else { return Some(None) };
        if self.first {
            let Some(public) = key(&said.key) else { return Some(None) };
            // The answer has to be there before this one forgets what is in it.
            let answer = seal(&mine.1, &mine.0, &self.hello(me, true)?, fresh());
            let code = good(boxes.put(&mine.0, &pen(self, "hello"), &answer, true)?)?;
            return Some((code == 200 && self.meet(&public, &said.who, now)).then(|| News::Met(self.name.clone())));
        }
        self.name = clean(&said.who);
        if self.sent == 0 {
            // What the first one promised is kept. A key that comes later has to be this one.
            let code = good(boxes.put(&mine.0, &pen(self, "hello"), &seal(&mine.1, &mine.0, &self.hello(me, true)?, fresh()), true)?)?;
            if code == 200 {
                (self.sent, self.sum) = (now, said.promise);
            } else {
                // Somebody else was faster with this link.
                self.gone = true;
            }
            return Some(None);
        }
        let (Some(public), Some(salt)) = (key(&said.key), key(&said.salt)) else { return Some(None) };
        if promise(&public, &salt) != self.sum {
            self.gone = true;
            return Some(None);
        }
        let met = self.meet(&public, &said.who, now);
        Some(met.then(|| News::Met(self.name.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, TimeZone};
    use std::collections::HashMap;

    /// Plays the server.
    #[derive(Default)]
    struct Shelf(HashMap<String, (String, Vec<u8>)>, bool);

    impl Boxes for Shelf {
        fn take(&mut self, place: &str) -> Option<(u32, Vec<u8>)> {
            (!self.1).then(|| self.0.get(place).map_or((404, Vec::new()), |(_, data)| (200, data.clone())))
        }
        fn put(&mut self, place: &str, pen: &str, data: &[u8], _: bool) -> Option<u32> {
            assert!(data.len() <= 20_000 && place.len() == 43 && pen.len() == 43);
            if self.1 {
                return None;
            }
            if self.0.get(place).is_some_and(|(owner, _)| owner != pen) {
                return Some(403);
            }
            self.0.insert(place.into(), (pen.into(), data.into()));
            Some(200)
        }
        fn empty(&mut self, place: &str, pen: &str) -> Option<u32> {
            if self.0.get(place).is_none_or(|(owner, _)| owner != pen) {
                return Some(403);
            }
            self.0.remove(place);
            Some(200)
        }
    }

    fn at(time: i64) -> DateTime<Local> {
        Local.timestamp_opt(1_798_038_000 + time, 0).unwrap()
    }

    fn town() -> (BTreeMap<String, House>, Value) {
        let day = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        let houses = BTreeMap::from([
            (String::new(), House { days: BTreeMap::from([(day(20), (1, 50))]), ..Default::default() }),
            ("/w/hidden".into(), House { name: "hidden".into(), days: BTreeMap::from([(day(23), (100, 100))]), ..Default::default() }),
            ("/w/new".into(), House { name: "new".into(), days: BTreeMap::from([(day(23), (100, 100))]), ..Default::default() }),
            ("/w/secret-client".into(), House { name: "secret-client".into(), first: "Build the bank".into(), last: 1_798_037_940, days: BTreeMap::from([(day(1), (7, 7000)), (day(22), (0, 0)), (day(23), (2, 999))]), ..Default::default() }),
            ("/w/shop".into(), House { name: "shop".into(), last: 1_797_000_000, days: BTreeMap::from([(day(17), (3, 10)), (day(16), (5, 10_000))]), ..Default::default() }),
        ]);
        let looks = json!({ "town": "  My\u{202e} town ", "all": {
            "": { "x": 1, "y": 1, "shape": "house", "roof": "none", "wall": 2, "light": 0 },
            "/w/hidden": { "x": 5, "y": 5, "hidden": true },
            "/w/secret-client": { "x": 2, "y": 4, "shape": "tower", "roof": "pool", "wall": 99, "light": 1, "flag": true },
            "/w/shop": { "x": 4, "y": 2, "shape": "nonsense", "roof": "sign", "wall": 1, "light": 3, "name": "Dükkân \u{200b}🛒 of a very long name" },
        } });
        (houses, looks)
    }

    fn show(city: &City) -> String {
        let houses = city.houses.iter().map(|card| format!("{}|{}|{} {}|{} {} {} {}|{}|{} {} {}|{}", card.n, card.o, card.x, card.y, card.s, card.r, card.w, card.l, card.f, card.j, card.d, card.t, card.a));
        [format!("{} / {} / {} / {} / {:?} / {}", city.at, city.who, city.name, city.day, city.week, city.tokens)].into_iter().chain(houses).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn as_on_the_mac() {
        let (a, b, secret) = ([1u8; 32], [2u8; 32], [3u8; 32]);
        let public = |own: Key| PublicKey::from(&StaticSecret::from(own)).to_bytes();
        let lock = shared(&a, &public(b), true, &secret).unwrap();
        assert_eq!(Some(lock), shared(&b, &public(a), false, &secret));
        // A public key that gives everybody the same secret is no key.
        assert_eq!(shared(&a, &[0; 32], true, &secret), None);
        let (place, key) = spot(&secret, true);
        let sealed = seal(&key, &place, "Çiçek 🌻".as_bytes(), [9; 12]);
        assert_eq!(unseal(&key, &place, &sealed).unwrap(), "Çiçek 🌻".as_bytes());
        let (houses, looks) = town();
        let friend = Friend { pen: text(&[4; 32]), ..Default::default() };
        let wild = City {
            at: 5, who: " A\nB\u{202e}\u{feff}  C ".into(), name: "x".repeat(99), day: "2026-12-23<b>".into(), week: vec![1, u32::MAX], tokens: u64::MAX,
            houses: vec![Card { n: "<img src=x>".into(), o: true, x: 14, y: 0, s: 250, r: 9, w: 9, l: 9, j: u32::MAX, d: u32::MAX, t: u32::MAX, a: -5, f: true }, Card { x: 14, ..Default::default() }, Card { x: 15, ..Default::default() }, Card { x: 1, o: true, ..Default::default() }],
        };
        let all = [
            text(&lock), signs(&lock).join(" "), promise(&public(a), &[7; 32]), place.clone(), spot(&secret, false).0, text(&key), pen(&friend, "city"), text(&Sha256::digest(&sealed)), format!("{}", sealed.len()),
            show(&city(&houses, &looks, "Ann", false, at(0))), show(&city(&houses, &looks, "Ann", true, at(0))), show(&tidy(wild)),
        ].join("\n") + "\n";
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/friends.txt");
        if std::env::var_os("KAVRA_WRITE").is_some() {
            std::fs::write(file, &all).unwrap();
        }
        assert_eq!(all, std::fs::read_to_string(file).unwrap().replace("\r\n", "\n"));
    }

    #[test]
    fn says_only_what_it_should() {
        let (houses, looks) = town();
        let told = serde_json::to_string(&city(&houses, &looks, "Ann", false, at(0))).unwrap();
        for word in ["secret", "client", "bank", "/w", "shop", "hidden", "Dükkân"] {
            assert!(!told.contains(word), "{word}: {told}");
        }
        assert!(serde_json::to_string(&city(&houses, &looks, "Ann", true, at(0))).unwrap().contains("Dükkân"));
    }

    fn run(book: &mut Book, shelf: &mut Shelf, time: i64) -> Vec<News> {
        let (houses, looks) = town();
        let mut news = Vec::new();
        for _ in 0..9 {
            let (did, new) = book.step(shelf, Some((&houses, &looks)), true, 1800, at(time));
            news.extend(new);
            if !did {
                break;
            }
        }
        news
    }

    fn book(me: &str) -> Book {
        Book { me: me.into(), ..Default::default() }
    }

    /// Two who have the same signs before them.
    fn met(shelf: &mut Shelf) -> (Book, Book) {
        let (mut ann, mut can) = (book("Ann"), book("Can"));
        let now = at(0).timestamp();
        assert!(ann.invite(now));
        run(&mut ann, shelf, 0);
        let link = Book::link(&ann.friends[0], "https://x").unwrap();
        assert!(!ann.join(&link, now), "the own link");
        assert!(can.join(&format!(" {link}\n"), now) && !can.join(&link, now), "once");
        for time in [20, 40, 60] {
            run(&mut can, shelf, time);
            run(&mut ann, shelf, time);
        }
        (ann, can)
    }

    #[test]
    fn two_become_friends() {
        let mut shelf = Shelf::default();
        let (mut ann, mut can) = met(&mut shelf);
        assert_eq!((ann.friends[0].stage, can.friends[0].stage), (Stage::Met, Stage::Met));
        assert_eq!((ann.friends[0].name.as_str(), can.friends[0].name.as_str()), ("Can", "Ann"));
        assert!(ann.friends[0].signs.len() == 4 && ann.friends[0].signs == can.friends[0].signs);
        assert!(ann.friends[0].secret.is_empty() && can.friends[0].own.is_empty(), "what is no longer needed is gone");
        let boxes = shelf.0.len();
        // Nobody sees anybody before the yes.
        run(&mut ann, &mut shelf, 100);
        assert_eq!(shelf.0.len(), boxes);
        let (a, c) = (ann.friends[0].id.clone(), can.friends[0].id.clone());
        ann.yes(&a, at(100).timestamp());
        assert!(run(&mut ann, &mut shelf, 120).is_empty() && run(&mut can, &mut shelf, 120).is_empty() && can.friends[0].city.is_none(), "one yes is not enough");
        can.yes(&c, at(130).timestamp());
        assert_eq!(run(&mut can, &mut shelf, 140), [News::Friend("Ann".into())]);
        assert_eq!(run(&mut ann, &mut shelf, 160), [News::Friend("Can".into())]);
        let seen = ann.friends[0].city.clone().unwrap();
        assert!(seen.houses.len() == 3 && seen.houses.iter().all(|card| card.n.is_empty()) && seen.who == "Can");
        // Names only when he says so.
        can.names(&c, true);
        run(&mut can, &mut shelf, 600);
        run(&mut ann, &mut shelf, 600);
        assert!(ann.friends[0].city.clone().unwrap().houses.iter().any(|card| card.n == "secret-client"));
        // Nothing new, nothing sent, until the box would get old.
        let before = shelf.0.clone();
        run(&mut can, &mut shelf, 9000);
        assert!(before == shelf.0 && can.pause(at(9000).timestamp(), false, 1800) == 1800);
        // What the page and the file know.
        let told = ann.told("https://x", &a).to_string();
        assert!(!told.contains(&ann.friends[0].key) && !told.contains(&ann.friends[0].pen) && told.contains("\"guest\":{"));
        let kept: Book = serde_json::from_str(&serde_json::to_string(&ann).unwrap()).unwrap();
        assert!(kept.friends[0].key == ann.friends[0].key && kept.friends[0].city.is_none());
        // An old one that is shown again is not believed, nor one that was changed on the way.
        let place = ann.friends[0].spots().unwrap().1 .0;
        let now = shelf.0[&place].clone();
        let mut old = kept;
        old.friends[0].seen += 9999;
        run(&mut old, &mut shelf, 9600);
        assert!(old.friends[0].city.is_none());
        shelf.0.get_mut(&place).unwrap().1[50] ^= 1;
        let mut changed: Book = serde_json::from_str(&serde_json::to_string(&ann).unwrap()).unwrap();
        run(&mut changed, &mut shelf, 9600);
        assert!(changed.friends[0].city.is_none());
        shelf.0.insert(place.clone(), now);
        // Not friends any more.
        can.no(&c, at(9700).timestamp());
        assert!(can.friends.is_empty() && can.busy());
        run(&mut can, &mut shelf, 9700);
        assert!(!can.busy() && !shelf.0.contains_key(&place));
        run(&mut ann, &mut shelf, 9999);
        assert!(ann.friends[0].gone && ann.friends[0].city.is_none());
    }

    #[test]
    fn a_link_is_for_one() {
        let mut shelf = Shelf::default();
        let mut ann = book("Ann");
        ann.invite(at(0).timestamp());
        run(&mut ann, &mut shelf, 0);
        let link = Book::link(&ann.friends[0], "https://x").unwrap();
        let (mut can, mut eve) = (book("Can"), book("Eve"));
        can.join(&link, at(0).timestamp());
        eve.join(&link, at(0).timestamp());
        run(&mut can, &mut shelf, 10);
        run(&mut eve, &mut shelf, 10);
        assert!(eve.friends[0].gone && !can.friends[0].gone, "whoever is late is told so");
        for time in [30, 50] {
            run(&mut ann, &mut shelf, time);
            run(&mut can, &mut shelf, time);
            run(&mut eve, &mut shelf, time);
        }
        assert_eq!((ann.friends[0].stage, can.friends[0].stage, eve.friends[0].stage), (Stage::Met, Stage::Met, Stage::Joined));
        // Another day.
        run(&mut eve, &mut shelf, 90_000);
        assert!(eve.friends.is_empty());
    }

    #[test]
    fn somebody_between_them_is_seen() {
        // Eve has the link and the server, and gives each of them a key of her own.
        let mut shelf = Shelf::default();
        let mut ann = book("Ann");
        ann.invite(at(0).timestamp());
        run(&mut ann, &mut shelf, 0);
        let link = Book::link(&ann.friends[0], "https://x").unwrap();
        let mut other = Shelf::default();
        let mut eve = Book { me: "Ann".into(), friends: vec![Friend::new(true, read(&link).unwrap(), at(0).timestamp())], ..Default::default() };
        let mut half = book("Can");
        half.join(&link, at(0).timestamp());
        run(&mut eve, &mut other, 0);
        let mut can = book("Can");
        can.join(&link, at(0).timestamp());
        for time in [20, 40, 60] {
            run(&mut can, &mut other, time);
            run(&mut eve, &mut other, time);
            run(&mut half, &mut shelf, time);
            run(&mut ann, &mut shelf, time);
        }
        assert!(ann.friends[0].stage == Stage::Met && can.friends[0].stage == Stage::Met && ann.friends[0].signs != can.friends[0].signs);
        // Nor can she take another key than the one she promised.
        let (mut shelf, mut ann, mut can) = (Shelf::default(), book("Ann"), book("Can"));
        ann.invite(at(0).timestamp());
        run(&mut ann, &mut shelf, 0);
        can.join(&Book::link(&ann.friends[0], "https://x").unwrap(), at(0).timestamp());
        run(&mut can, &mut shelf, 20);
        ann.friends[0].own = text(&random());
        run(&mut ann, &mut shelf, 40);
        run(&mut can, &mut shelf, 60);
        assert!(can.friends[0].gone && can.friends[0].stage == Stage::Joined);
    }

    #[test]
    fn without_the_net_it_waits() {
        let mut shelf = Shelf(HashMap::new(), true);
        let mut ann = book("Ann");
        ann.invite(at(0).timestamp());
        assert!(run(&mut ann, &mut shelf, 0).is_empty() && ann.friends[0].sent == 0);
        assert!(ann.pause(at(1).timestamp(), true, 1800) > 5);
        shelf.1 = false;
        run(&mut ann, &mut shelf, 30);
        assert!(shelf.0.len() == 1);
        assert_eq!(book("").pause(at(0).timestamp(), true, 1800), 3600);
        assert!(!book("").invite(0) && !book("x").join("https://x/friend/#short", 0) && !book("").busy());
    }
}
