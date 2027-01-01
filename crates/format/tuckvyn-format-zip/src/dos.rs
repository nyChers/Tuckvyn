//! Conversion between Unix timestamps and MS-DOS date/time fields.

use tuckvyn_core::TimeStamp;

/// Convert a timestamp to `(dos_time, dos_date)`.
///
/// The DOS fields hold a local wall-clock time without a time zone. Tuckvyn
/// treats them as UTC so that archives round-trip identically on every
/// machine. Dates outside 1980..=2107 are clamped to the representable range.
pub(crate) fn ts_to_dos(ts: TimeStamp) -> (u16, u16) {
    let secs = ts.secs;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = (rem / 3600) as u16;
    let minute = ((rem % 3600) / 60) as u16;
    let second = (rem % 60) as u16;
    let dos_time = (hour << 11) | (minute << 5) | (second / 2);
    let dos_date = if year < 1980 {
        0x0021
    } else if year > 2107 {
        0xFF9F
    } else {
        (((year - 1980) as u16) << 9) | ((month as u16) << 5) | day as u16
    };
    (dos_time, dos_date)
}

/// Convert MS-DOS date/time fields back to a timestamp.
pub(crate) fn dos_to_ts(dos_time: u16, dos_date: u16) -> TimeStamp {
    let year = 1980 + ((dos_date >> 9) & 0x7F) as i64;
    let month = ((dos_date >> 5) & 0x0F) as u32;
    let day = (dos_date & 0x1F) as u32;
    let hour = ((dos_time >> 11) & 0x1F) as u32;
    let minute = ((dos_time >> 5) & 0x3F) as u32;
    let second = ((dos_time & 0x1F) as u32) * 2;
    let days = days_from_civil(
        year,
        if month == 0 { 1 } else { month },
        if day == 0 { 1 } else { day },
    );
    let secs = days * 86_400 + (hour as i64) * 3600 + (minute as i64) * 60 + second as i64;
    TimeStamp::new(secs, 0)
}

/// Days since 1970-01-01 -> (year, month 1..=12, day 1..=31).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

/// (year, month 1..=12, day 1..=31) -> days since 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let m = m as i64;
    let d = d as i64;
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_even_seconds() {
        let ts = TimeStamp::new(1_715_949_296, 0); // 2024-05-17 12:34:56 UTC
        let (t, d) = ts_to_dos(ts);
        assert_eq!(dos_to_ts(t, d), ts);
        let (y, m, day) = civil_from_days(ts.secs.div_euclid(86_400));
        assert_eq!((y, m, day), (2024, 5, 17));
    }

    #[test]
    fn round_trip_odd_seconds_truncate_to_two() {
        let ts = TimeStamp::new(1_700_000_001, 0);
        let (t, d) = ts_to_dos(ts);
        assert_eq!(dos_to_ts(t, d), TimeStamp::new(1_700_000_000, 0));
    }

    #[test]
    fn clamps_out_of_range_years() {
        let (_, d1) = ts_to_dos(TimeStamp::new(-1_000_000_000, 0));
        assert_eq!(d1, 0x0021);
        let (_, d2) = ts_to_dos(TimeStamp::new(9_000_000_000, 0));
        assert_eq!(d2, 0xFF9F);
    }
}
