//! Jobs that wait in line. When Claude's limit is used up they wait until it renews and then go on by themselves.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// So many jobs fit into the line.
pub const MOST: usize = 20;
/// The limit is not asked in the very second it renews.
pub const MARGIN: i64 = 90;
const HALFWAY: &str = "You stopped halfway because the usage limit was reached. Look at what is already done and finish this request:\n\n";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wish {
    pub id: u32,
    pub name: String,
    pub path: PathBuf,
    pub prompt: String,
    pub session: Option<String>,
    /// The copy of the project from before the job began.
    pub copy: Option<PathBuf>,
    pub tries: u32,
}

impl Wish {
    /// What the person wrote, without what Kavra puts before it.
    pub fn goal(&self) -> &str {
        self.prompt.strip_prefix(HALFWAY).unwrap_or(&self.prompt)
    }
}

/// A list with one job in each line becomes several jobs. Anything else stays one.
pub fn split(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let mark = regex_lite::Regex::new(r"^([-•*–]|\d{1,2}[.)])\s+").expect("a fixed rule");
    let wishes: Vec<String> = lines.iter().filter_map(|line| mark.find(line).map(|found| line[found.end()..].to_string())).collect();
    if wishes.len() > 1 && wishes.len() == lines.len() { wishes } else { vec![text.into()] }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Queue {
    pub wishes: Vec<Wish>,
    /// The one that is being done.
    pub now: Option<Wish>,
    /// Nothing starts before this second.
    pub hold: Option<i64>,
    pub paused: bool,
}

impl Queue {
    pub fn holding(&self, now: i64) -> bool {
        self.hold.is_some_and(|time| time > now)
    }

    pub fn ready(&self, now: i64) -> bool {
        !self.paused && self.now.is_none() && !self.wishes.is_empty() && !self.holding(now)
    }

    /// The limit has stopped this one. It goes to the front and waits.
    pub fn wait(&mut self, mut wish: Wish, renews: Option<i64>, now: i64, margin: i64) {
        if wish.session.is_some() && wish.tries == 0 {
            wish.prompt = format!("{HALFWAY}{}", wish.prompt);
        }
        wish.tries += 1;
        // Something keeps stopping it, so somebody should look.
        self.paused |= wish.tries > 5;
        self.wishes.insert(0, wish);
        self.hold = Some(renews.map_or(now + 1800, |time| time.max(now)) + margin);
    }

    /// Kavra starts again. What was being done comes back into the line, and nothing goes on without a word from the person.
    pub fn wake(&mut self) {
        if let Some(now) = self.now.take() {
            self.wishes.insert(0, now);
        }
        self.paused = !self.wishes.is_empty();
        if self.wishes.is_empty() {
            self.hold = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wish(id: u32, session: Option<&str>) -> Wish {
        Wish { id, prompt: format!("job {id}"), session: session.map(String::from), ..Wish::default() }
    }

    #[test]
    fn splits() {
        assert_eq!(split("1. run the tests\n2) fix them\n- commit"), ["run the tests", "fix them", "commit"]);
        assert_eq!(split("Fix this:\n- one\n- two"), ["Fix this:\n- one\n- two"]);
        assert_eq!(split("- only one"), ["- only one"]);
    }

    #[test]
    fn waits_for_the_limit() {
        let mut line = Queue { wishes: vec![wish(2, None)], ..Queue::default() };
        assert!(line.ready(0));
        line.wait(wish(1, Some("s")), Some(500), 100, 90);
        assert_eq!((line.hold, line.wishes[0].id, line.wishes[0].goal(), line.wishes[0].tries), (Some(590), 1, "job 1", 1));
        assert!(line.wishes[0].prompt.starts_with("You stopped halfway") && !line.ready(589) && line.ready(590));
        // A time that is over does not make it try again and again.
        let mut line = Queue::default();
        line.wait(wish(1, None), Some(5), 100, 90);
        assert_eq!((line.hold, line.wishes[0].prompt.as_str()), (Some(190), "job 1"));
        line.wait(Wish { tries: 5, ..wish(3, None) }, None, 100, 90);
        assert!(line.paused && line.hold == Some(1990));
    }

    #[test]
    fn wakes() {
        let mut line = Queue { wishes: vec![wish(2, None)], now: Some(wish(1, None)), hold: Some(9), paused: false };
        assert!(!line.ready(99), "one at a time");
        line.wake();
        assert!(line.paused && line.now.is_none() && line.wishes.iter().map(|wish| wish.id).eq([1, 2]));
        let text = serde_json::to_string(&line).unwrap();
        assert_eq!(serde_json::from_str::<Queue>(&text).unwrap(), line);
        let mut empty = Queue { hold: Some(9), ..Queue::default() };
        empty.wake();
        assert_eq!(empty, Queue::default());
    }
}
