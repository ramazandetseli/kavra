//! A week goes from Monday 00:00 to Sunday 23:59. mac/Sources/Week.swift does the same.
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, Timelike};

pub fn monday(day: NaiveDate) -> NaiveDate {
    day - Days::new(day.weekday().num_days_from_monday().into())
}

/// The Monday of the newest week that is over. Its last minute already counts.
pub fn due(now: DateTime<Local>) -> NaiveDate {
    let monday = monday(now.date_naive());
    if now.date_naive() == monday + Days::new(6) && (now.hour(), now.minute()) == (23, 59) { monday } else { monday - Days::new(7) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logs::Reader;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap()
    }

    #[test]
    fn begins_on_monday() {
        let day = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        assert_eq!((monday(day(21)), monday(day(27)), monday(day(28))), (day(21), day(21), day(28)));
        assert_eq!((due(at(27, 23, 58)), due(at(27, 23, 59)), due(at(28, 0, 0)), due(at(30, 9, 0))), (day(14), day(21), day(21), day(21)));
    }

    #[test]
    fn as_on_the_mac() {
        let home = std::env::temp_dir().join(format!("kavra-week-{}", std::process::id()));
        let shared = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/");
        let files: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{shared}week.json")).unwrap()).unwrap();
        for (name, rows) in files.as_object().unwrap() {
            let path = home.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, rows.as_array().unwrap().iter().map(|row| format!("{row}\n")).collect::<String>()).unwrap();
        }
        let now = Local.timestamp_opt(1_798_038_000, 0).unwrap();
        let told = |snapshot: crate::Snapshot| format!("{} {:?} {} {}", snapshot.from, snapshot.days, snapshot.rows.iter().filter(|row| row.week > 0).map(|row| format!("{} {}", row.title, row.week)).collect::<Vec<_>>().join(", "), snapshot.projects);
        let this = monday(now.date_naive());
        let all = [told(Reader::new(home.clone(), "").read(now)), told(Reader::past(home.clone(), "", this, now)), told(Reader::past(home.clone(), "", this - Days::new(7), now))].join("\n");
        let _ = std::fs::remove_dir_all(home);
        assert_eq!(all, std::fs::read_to_string(format!("{shared}week.txt")).unwrap().trim_end().replace("\r\n", "\n"));
    }
}
