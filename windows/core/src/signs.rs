//! The small icons beside the clock, as programs hand them to the Windows taskbar. Nothing here asks Windows for anything.

/// What a program says about its icon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub message: u32,
    pub window: u32,
    pub id: u32,
    pub flags: u32,
    pub callback: u32,
    pub icon: u32,
    pub tip: String,
    pub state: (u32, u32),
    pub version: u32,
    pub guid: [u8; 16],
}

pub const ADD: u32 = 0;
pub const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const VERSION: u32 = 4;

const CALLBACK: u32 = 1;
pub const ICON: u32 = 2;
const TIP: u32 = 4;
const STATE: u32 = 8;
const GUID: u32 = 32;

/// Every such message begins with this number.
const MARK: u32 = 0x3475_3423;
/// The volume, the network, the battery, the notifications and the location of Windows itself. Kavra has its own signs for them.
const OWN: [[u8; 4]; 5] = [[0x73, 0xae, 0x20, 0x78], [0x74, 0xae, 0x20, 0x78], [0x75, 0xae, 0x20, 0x78], [0x76, 0xae, 0x20, 0x78], [0x77, 0xae, 0x20, 0x78]];

/// Reads the message. All programs send the same form, whether they have 32 or 64 bits. Old ones leave the end away.
pub fn read(data: &[u8]) -> Option<Note> {
    fn number(data: &[u8], at: usize) -> Option<u32> {
        data.get(at..at + 4).map(|part| u32::from_le_bytes([part[0], part[1], part[2], part[3]]))
    }
    if number(data, 0)? != MARK {
        return None;
    }
    let message = number(data, 4)?;
    let size = number(data, 8)? as usize;
    let data = &data[8..data.len().min(8 + size)];
    let get = |at: usize| number(data, at).unwrap_or(0);
    // The first form of all had room for 64 letters.
    let long = if size < 280 { 64 } else { 128 };
    let letters: Vec<u16> = data.get(24..).unwrap_or_default().chunks_exact(2).take(long).map(|two| u16::from_le_bytes([two[0], two[1]])).take_while(|letter| *letter != 0).collect();
    let mut guid = [0; 16];
    if let Some(part) = data.get(936..952) {
        guid.copy_from_slice(part);
    }
    Some(Note { message, window: get(4), id: get(8), flags: get(12), callback: get(16), icon: get(20), tip: plain(&String::from_utf16_lossy(&letters)), state: (get(280), get(284)), version: get(800), guid })
}

/// The name on one line, without empty ends.
fn plain(tip: &str) -> String {
    tip.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// An icon that is there now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sign {
    pub window: u32,
    pub id: u32,
    pub guid: [u8; 16],
    pub callback: u32,
    pub tip: String,
    pub hidden: bool,
    pub version: u32,
}

/// What a message did to the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Nothing,
    /// The icon at this place is new, or something about it is.
    At(usize, bool),
    Gone(usize),
}

pub fn take(all: &mut Vec<Sign>, note: &Note) -> Change {
    let named = note.flags & GUID != 0 && note.guid != [0; 16];
    if named && OWN.iter().any(|own| note.guid.starts_with(own)) {
        return Change::Nothing;
    }
    let known = all.iter().position(|sign| if named { sign.guid == note.guid } else { sign.window == note.window && sign.id == note.id });
    match (note.message, known) {
        (DELETE, Some(at)) => {
            all.remove(at);
            Change::Gone(at)
        }
        (VERSION, Some(at)) => {
            all[at].version = note.version;
            Change::At(at, false)
        }
        (ADD | MODIFY, known) => {
            // Somebody who was here before Kavra may only change what it has. Without a way to answer it is no use.
            if known.is_none() && (note.flags & CALLBACK == 0 || note.window == 0) {
                return Change::Nothing;
            }
            let at = known.unwrap_or_else(|| {
                all.push(Sign { window: note.window, id: note.id, ..Sign::default() });
                all.len() - 1
            });
            let sign = &mut all[at];
            let was = sign.clone();
            if named {
                (sign.guid, sign.window, sign.id) = (note.guid, note.window, note.id);
            }
            if note.flags & CALLBACK != 0 {
                sign.callback = note.callback;
            }
            if note.flags & TIP != 0 {
                sign.tip = note.tip.clone();
            }
            if note.flags & STATE != 0 && note.state.1 & 1 != 0 {
                sign.hidden = note.state.0 & 1 != 0;
            }
            Change::At(at, known.is_none() || was.hidden != sign.hidden)
        }
        _ => Change::Nothing,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tap {
    Left,
    Double,
    Right,
}

/// What the program hears when somebody clicks on its icon there. It is what the Windows taskbar would say.
pub fn words(sign: &Sign, tap: Tap, (x, y): (i32, i32)) -> Vec<(usize, isize)> {
    let (press, release) = match tap {
        Tap::Left => (0x201, 0x202),
        Tap::Double => (0x203, 0x202),
        Tap::Right => (0x204, 0x205),
    };
    let mut all = vec![0x200, press, release];
    if sign.version >= 3 {
        match tap {
            Tap::Left => all.push(0x400),
            Tap::Right => all.push(0x7b),
            Tap::Double => {}
        }
    }
    all.into_iter()
        .map(|word: u32| {
            if sign.version >= 4 {
                ((x as u16 as usize) | (y as u16 as usize) << 16, (word | (sign.id & 0xffff) << 16) as i32 as isize)
            } else {
                (sign.id as usize, word as isize)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(message: u32, id: u32, flags: u32, tip: &str, size: usize) -> Vec<u8> {
        let mut all = vec![0u8; 8 + size];
        let mut put = |at: usize, value: u32| all[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0, MARK);
        put(4, message);
        for (at, value) in [size as u32, 0x1234, id, flags, 0x401, 77].into_iter().enumerate() {
            put(8 + at * 4, value);
        }
        for (at, letter) in tip.encode_utf16().enumerate() {
            all[32 + at * 2..34 + at * 2].copy_from_slice(&letter.to_le_bytes());
        }
        all
    }

    #[test]
    fn reads_what_programs_send() {
        let note = read(&data(ADD, 5, CALLBACK | ICON | TIP, "Steam\r\nAğ yok", 956)).unwrap();
        assert_eq!((note.message, note.window, note.id, note.callback, note.icon, note.tip.as_str()), (ADD, 0x1234, 5, 0x401, 77, "Steam · Ağ yok"));
        let old = read(&data(ADD, 5, 7, &"x".repeat(64), 152)).unwrap();
        assert_eq!((old.tip.len(), old.version, old.guid), (64, 0, [0; 16]));
        // Whatever arrives, nothing breaks.
        let whole = data(ADD, 5, 7, "a", 956);
        for cut in 0..whole.len() {
            let _ = read(&whole[..cut]);
        }
        let mut wrong = whole.clone();
        wrong[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&wrong).is_some());
        wrong[8..12].copy_from_slice(&0u32.to_le_bytes());
        assert!(read(&wrong).is_some());
        assert_eq!(read(&[0; 964]), None);
    }

    #[test]
    fn keeps_the_list() {
        let mut all = Vec::new();
        let say = |message, id, flags, tip: &str| read(&data(message, id, flags, tip, 956)).unwrap();
        assert_eq!(take(&mut all, &say(MODIFY, 1, ICON, "")), Change::Nothing);
        assert_eq!(take(&mut all, &say(ADD, 1, CALLBACK | TIP, "one")), Change::At(0, true));
        assert_eq!(take(&mut all, &say(ADD, 2, CALLBACK | TIP, "two")), Change::At(1, true));
        assert_eq!(take(&mut all, &say(ADD, 1, CALLBACK | TIP, "one again")), Change::At(0, false));
        assert_eq!(take(&mut all, &say(MODIFY, 2, ICON, "")), Change::At(1, false));
        assert_eq!((all[0].tip.as_str(), all[1].tip.as_str()), ("one again", "two"));
        let hide = Note { state: (1, 1), flags: STATE, ..say(MODIFY, 2, 0, "") };
        assert_eq!(take(&mut all, &hide), Change::At(1, true));
        assert!(all[1].hidden);
        assert_eq!(take(&mut all, &Note { version: 4, ..say(VERSION, 1, 0, "") }), Change::At(0, false));
        assert_eq!(all[0].version, 4);
        assert_eq!(take(&mut all, &say(DELETE, 1, 0, "")), Change::Gone(0));
        assert_eq!(take(&mut all, &say(DELETE, 9, 0, "")), Change::Nothing);
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn leaves_out_what_kavra_has() {
        let mut volume = read(&data(ADD, 1, CALLBACK | GUID, "Speakers", 956)).unwrap();
        volume.guid = [0x73, 0xae, 0x20, 0x78, 0xe3, 0x23, 0x29, 0x42, 0x82, 0xc1, 0xe4, 0x1c, 0xb6, 0x7d, 0x5b, 0x9c];
        assert_eq!(take(&mut Vec::new(), &volume), Change::Nothing);
        // The same program may come back with another window. Its own name for the icon stays.
        let mut all = Vec::new();
        volume.guid[0] = 1;
        take(&mut all, &volume);
        take(&mut all, &Note { window: 9, ..volume });
        assert_eq!((all.len(), all[0].window), (1, 9));
    }

    #[test]
    fn says_what_windows_would_say() {
        let old = Sign { id: 7, ..Sign::default() };
        assert_eq!(words(&old, Tap::Right, (10, 20)), [(7, 0x200), (7, 0x204), (7, 0x205)]);
        let new = Sign { id: 7, version: 4, ..Sign::default() };
        assert_eq!(words(&new, Tap::Right, (10, 20)).last(), Some(&(10 | 20 << 16, 0x7007b)));
        assert_eq!(words(&new, Tap::Left, (-5, 20))[3], (0xfffb | 20 << 16, 0x70400));
        assert_eq!(words(&new, Tap::Double, (0, 0)).len(), 3);
    }
}
