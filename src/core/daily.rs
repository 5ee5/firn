//! The daily board: which day it is, and the seed everyone gets for it.
//!
//! Days are counted in UTC, so the board changes at the same moment all over the world and
//! two people comparing times on the same day have always played the same one.

/// Whole days since 1 January 1970, UTC, from seconds since then.
pub fn day_of(when: u64) -> u64 {
    when / 86_400
}

/// Mixed into the day, so daily seeds aren't just small numbers someone might also type in.
const SALT: u64 = 0xF1_24_DA_11_B0_A2_D5_0D;

const MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

/// The seed for day `day`.
pub fn seed(day: u64) -> u64 {
    day.wrapping_mul(MULTIPLIER) ^ SALT
}

/// Undoes the multiplication in [`seed`]: the odd multiplier's inverse, found by doubling the
/// number of right bits (3, 6, 12, ... 96).
const UNDO: u64 = {
    let by: u64 = MULTIPLIER;
    let mut inverse = by;
    let mut i = 0;
    while i < 5 {
        inverse = inverse.wrapping_mul(2u64.wrapping_sub(by.wrapping_mul(inverse)));
        i += 1;
    }
    inverse
};

/// The day `seed` is the daily lake's seed for. Every number is some day's, so it's only worth
/// something if the day is a likely one.
pub fn day_from_seed(seed: u64) -> Option<u64> {
    let day = (seed ^ SALT).wrapping_mul(UNDO);
    // A hundred thousand days is the year 2243.
    (day < 100_000).then_some(day)
}

/// A day of the calendar from days since 1970, as `(year, month 1–12, day 1–31)`.
pub fn civil_date(day: u64) -> (i64, u32, u32) {
    // Howard Hinnant's days-to-civil algorithm.
    let z = day as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The first day of the month `back` months before the one `day` is in.
pub fn month_start(day: u64, back: u32) -> u64 {
    // From the 1st, a day back is in the month before.
    let first = |day: u64| day.saturating_sub(u64::from(civil_date(day).2) - 1);
    (0..back).fold(first(day), |start, _| first(start.saturating_sub(1)))
}

/// How many days the month beginning on day `start` has.
pub fn month_length(start: u64) -> u64 {
    // The first day that's in another month.
    let month = civil_date(start).1;
    (28..)
        .find(|&n| civil_date(start + n).1 != month)
        .unwrap_or(31)
}

/// The day of the week, Monday 0 to Sunday 6.
pub fn weekday(day: u64) -> usize {
    // 1 January 1970 was a Thursday.
    ((day + 3) % 7) as usize
}

/// The month `day` is in, as `December 2026`.
pub fn format_month(day: u64) -> String {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let (y, m, _) = civil_date(day);
    format!("{} {y}", NAMES[m as usize - 1])
}

/// `day` as `18 Dec 2026`.
pub fn format_date(day: u64) -> String {
    let (y, m, d) = civil_date(day);
    format!("{d} {} {y}", MONTHS[m as usize - 1])
}

/// `day` as `18 Dec`.
pub fn format_day(day: u64) -> String {
    let (_, m, d) = civil_date(day);
    format!("{d} {}", MONTHS[m as usize - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_changes_at_midnight_utc() {
        assert_eq!(day_of(0), 0);
        assert_eq!(day_of(86_399), 0);
        assert_eq!(day_of(86_400), 1);
    }

    #[test]
    fn every_day_has_its_own_seed() {
        let seeds: std::collections::HashSet<u64> = (20_000..24_000).map(seed).collect();
        assert_eq!(seeds.len(), 4000);
        for day in 20_000..20_400 {
            assert_eq!(day_from_seed(seed(day)), Some(day));
        }
        assert_eq!(day_from_seed(12_345), None);
    }

    #[test]
    fn months_begin_and_end_where_they_do() {
        // 22 December 2026 is a Tuesday.
        let today = 20_809;
        assert_eq!(format_date(today), "22 Dec 2026");
        assert_eq!((weekday(today), weekday(0), weekday(4)), (1, 3, 0));
        let month = |back| {
            let start = month_start(today, back);
            (format_date(start), month_length(start))
        };
        assert_eq!(month(0), ("1 Dec 2026".to_owned(), 31));
        assert_eq!(month(1), ("1 Nov 2026".to_owned(), 30));
        assert_eq!(month(10), ("1 Feb 2026".to_owned(), 28));
        assert_eq!(month(34), ("1 Feb 2024".to_owned(), 29));
        assert_eq!(month(12), ("1 Dec 2025".to_owned(), 31));
        assert_eq!(format_month(today), "December 2026");
        assert_eq!(month_start(3, 5), 0);
    }

    #[test]
    fn dates_read_as_the_calendar() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(day_of(951_782_400)), (2000, 2, 29));
        assert_eq!(format_date(day_of(1_795_996_800)), "30 Nov 2026");
        assert_eq!(format_day(day_of(1_795_996_800)), "30 Nov");
    }
}
