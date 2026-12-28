//! A word to whoever comes back to the computer: once in the morning, at noon, in the evening and at night. mac/Sources/Greet.swift does the same, and shared/greet.txt keeps the two equal.
use crate::town::Town;
use chrono::{DateTime, Days, Local, NaiveDate, Timelike};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Word {
    pub title: String,
    pub text: String,
    /// The project to go on with: its key in the city, and its name.
    pub next: Option<(String, String)>,
}

/// 0 is the morning, 1 the afternoon, 2 the evening and 3 the night.
fn part(hour: u32) -> u8 {
    match hour {
        5..12 => 0,
        12..17 => 1,
        17..22 => 2,
        _ => 3,
    }
}

/// The day somebody means. After midnight it is still the one before.
fn day(now: DateTime<Local>) -> NaiveDate {
    if now.hour() < 5 { now.date_naive() - Days::new(1) } else { now.date_naive() }
}

/// Who was greeted under this name needs no greeting until it is another.
pub fn key(now: DateTime<Local>) -> String {
    format!("{} {}", day(now), part(now.hour()))
}

pub fn word(town: &Town, now: DateTime<Local>, turkish: bool) -> Word {
    let l = |english: String, local: String| if turkish { local } else { english };
    let done = |day: NaiveDate| town.houses.values().filter_map(|house| house.days.get(&day)).map(|day| day.0).sum::<u64>();
    let (today, before) = (done(day(now)), done(day(now) - Days::new(1)));
    let jobs = |count: u64| if count == 1 { "job" } else { "jobs" };
    let next = town.houses.iter().filter(|(key, house)| !key.is_empty() && !house.name.is_empty() && now.timestamp() - house.last < 14 * 86_400).max_by_key(|(key, house)| (house.last, key.as_str())).map(|(key, house)| (key.clone(), house.name.clone()));
    let (title, text) = match part(now.hour()) {
        0 => (l("Good morning".into(), "Günaydın".into()), match before {
            0 => l("A new day. What do we build?".into(), "Yeni bir gün. Bugün ne yapıyoruz?".into()),
            _ => l(format!("You finished {before} {} yesterday.", jobs(before)), format!("Dün {before} iş bitirdin.")),
        }),
        1 => (l("Good afternoon".into(), "Tünaydın".into()), match today {
            0 => l("The day is not over yet.".into(), "Gün daha bitmedi.".into()),
            _ => l(format!("{today} {} finished so far today.", jobs(today)), format!("Bugün şimdiden {today} iş bitti.")),
        }),
        2 => (l("Good evening".into(), "İyi akşamlar".into()), match today {
            0 => l("Your last project is waiting for you.".into(), "Son projen seni bekliyor.".into()),
            _ => l(format!("You finished {today} {} today. Well done.", jobs(today)), format!("Bugün {today} iş bitirdin, eline sağlık.")),
        }),
        _ => (l("Still up?".into(), "Hâlâ ayakta mısın?".into()), match today {
            0 => l("Do not make it too late.".into(), "Çok geçe kalma.".into()),
            _ => l(format!("You finished {today} {} today. Do not make it too late.", jobs(today)), format!("Bugün {today} iş bitirdin. Çok geçe kalma.")),
        }),
    };
    // Without a project nobody waits.
    let text = if next.is_none() && part(now.hour()) == 2 && today == 0 { l("Time for something new?".into(), "Yeni bir şeye başlamaya ne dersin?".into()) } else { text };
    Word { title, text, next }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::House;
    use chrono::TimeZone;
    use std::collections::BTreeMap;

    #[test]
    fn as_on_the_mac() {
        let at = |day, hour, minute| Local.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap();
        let day = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        let mut town = Town::default();
        let empty = town.clone();
        town.houses.insert(String::new(), House { days: BTreeMap::from([(day(27), (1, 5))]), last: at(28, 11, 0).timestamp(), ..House::default() });
        town.houses.insert("/w/shop".into(), House { name: "shop".into(), days: BTreeMap::from([(day(26), (1, 9)), (day(27), (2, 9)), (day(28), (5, 9))]), last: at(28, 10, 0).timestamp(), ..House::default() });
        town.houses.insert("/w/old".into(), House { name: "old".into(), last: at(1, 9, 0).timestamp(), ..House::default() });
        let mut all = Vec::new();
        for (day, hour, minute) in [(28, 5, 0), (28, 11, 59), (28, 12, 0), (28, 16, 59), (28, 17, 0), (28, 21, 59), (28, 22, 0), (29, 0, 30), (29, 4, 59), (29, 5, 0), (30, 13, 0), (30, 18, 0), (27, 9, 0)] {
            let now = at(day, hour, minute);
            for (town, turkish) in [(&town, true), (&town, false), (&empty, true)] {
                let word = word(town, now, turkish);
                all.push(format!("{}|{}|{}|{}", key(now), word.title, word.text, word.next.map(|next| next.1).unwrap_or_default()));
            }
        }
        let (all, file) = (all.join("\n"), concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/greet.txt"));
        if std::env::var_os("KAVRA_WRITE").is_some() {
            std::fs::write(file, &all).unwrap();
        }
        assert_eq!(all, std::fs::read_to_string(file).unwrap().replace("\r\n", "\n"));
    }
}
