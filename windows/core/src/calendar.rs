//! The days on a page of the calendar.
use chrono::{Datelike, Days, NaiveDate};

/// The month this many months away.
pub fn away(from: NaiveDate, months: i32) -> NaiveDate {
    let all = from.year() * 12 + from.month0() as i32 + months;
    NaiveDate::from_ymd_opt(all.div_euclid(12), all.rem_euclid(12) as u32 + 1, 1).unwrap_or(from)
}

/// Six weeks around a month, so the page never changes its height. `first` is the day a week starts with, 0 is Monday.
pub fn page(month: NaiveDate, first: u32) -> Vec<NaiveDate> {
    let start = month.with_day(1).unwrap_or(month);
    let before = (start.weekday().num_days_from_monday() + 7 - first % 7) % 7;
    (0..42).filter_map(|day| start.checked_sub_days(Days::new(before.into()))?.checked_add_days(Days::new(day))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn pages() {
        let december = page(day(2026, 12, 27), 0);
        assert_eq!((december.len(), december[0], december[1], december[41]), (42, day(2026, 11, 30), day(2026, 12, 1), day(2027, 1, 10)));
        assert_eq!(page(day(2026, 12, 1), 6)[0], day(2026, 11, 29));
        // A month that starts on the first day of the week starts in the first place.
        assert_eq!(page(day(2027, 2, 14), 0)[0], day(2027, 2, 1));
        assert!(page(day(2028, 2, 1), 0).contains(&day(2028, 2, 29)));
    }

    #[test]
    fn months() {
        assert_eq!(away(day(2026, 12, 31), 1), day(2027, 1, 1));
        assert_eq!(away(day(2026, 1, 31), -1), day(2025, 12, 1));
        assert_eq!(away(day(2026, 12, 27), -24), day(2024, 12, 1));
    }
}
