//! Time zone data from Windows, one zone and one year at a time.

use windows::Win32::Foundation::{ERROR_SUCCESS, SYSTEMTIME};
use windows::Win32::System::Time::{
    DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation, GetDynamicTimeZoneInformation,
    GetTimeZoneInformationForYear, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION,
};

use crate::calendar::date::{Date, DateTime, Span, Time, Weekday};
use crate::calendar::zone::{DaylightPeriod, UtcOffset, YearOffsets};

/// Windows knows about 140 zones. The limit only stops an enumeration that
/// would never end.
const MAX_ZONES: u32 = 2_048;
/// The first year Windows can describe.
const FIRST_YEAR: u16 = 1601;
const SECONDS_PER_MINUTE: i32 = 60;
const DAYS_PER_WEEK: u16 = 7;
/// In a change written as "the nth weekday of a month", this n means the
/// last one.
const LAST_WEEK: u16 = 5;
/// Windows writes a change at midnight as the last millisecond of the day
/// before it.
const END_OF_DAY_MILLISECONDS: u16 = 999;

/// Every zone of this Windows installation.
pub(super) fn all_zones() -> Vec<DYNAMIC_TIME_ZONE_INFORMATION> {
    (0..MAX_ZONES).map_while(zone_at).collect()
}

fn zone_at(index: u32) -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
    // SAFETY: `zone` is valid for writes during the call.
    let status = unsafe { EnumDynamicTimeZoneInformation(index, &mut zone) };
    (status == ERROR_SUCCESS.0).then_some(zone)
}

/// The zone the user has set in Windows.
pub(super) fn current_zone() -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
    // SAFETY: `zone` is valid for writes during the call.
    let status = unsafe { GetDynamicTimeZoneInformation(&mut zone) };
    (status != TIME_ZONE_ID_INVALID).then_some(zone)
}

/// The name Windows keeps a zone under.
pub(super) fn key_name(zone: &DYNAMIC_TIME_ZONE_INFORMATION) -> String {
    let name = &zone.TimeZoneKeyName;
    let length = name
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(name.len());
    String::from_utf16_lossy(&name[..length])
}

/// The offsets of a zone during one year, or `None` when Windows has no
/// data for that year.
pub(super) fn year_offsets(zone: &DYNAMIC_TIME_ZONE_INFORMATION, year: i32) -> Option<YearOffsets> {
    let windows_year = u16::try_from(year)
        .ok()
        .filter(|year| *year >= FIRST_YEAR)?;
    let mut info = TIME_ZONE_INFORMATION::default();
    // SAFETY: `zone` points to a complete structure that Windows filled in,
    // and `info` is valid for writes during the call.
    unsafe {
        GetTimeZoneInformationForYear(windows_year, Some(std::ptr::from_ref(zone)), &mut info)
    }
    .ok()?;
    convert(year, &info)
}

/// Turns the Windows description of a year into offsets. Windows counts
/// minutes west of UTC and names the days on which the clocks change.
pub(super) fn convert(year: i32, info: &TIME_ZONE_INFORMATION) -> Option<YearOffsets> {
    let has_daylight = info.StandardDate.wMonth != 0 && info.DaylightDate.wMonth != 0;
    let daylight = if has_daylight {
        daylight_period(year, info)
    } else {
        None
    };
    // Without a change of clocks Windows ignores the standard bias.
    let standard_bias = if daylight.is_some() {
        info.StandardBias
    } else {
        0
    };
    Some(YearOffsets {
        standard: offset(info.Bias.checked_add(standard_bias)?)?,
        daylight,
    })
}

fn daylight_period(year: i32, info: &TIME_ZONE_INFORMATION) -> Option<DaylightPeriod> {
    Some(DaylightPeriod {
        offset: offset(info.Bias.checked_add(info.DaylightBias)?)?,
        begins: change(year, &info.DaylightDate)?,
        ends: change(year, &info.StandardDate)?,
    })
}

fn offset(bias_minutes: i32) -> Option<UtcOffset> {
    UtcOffset::from_seconds(bias_minutes.checked_mul(-SECONDS_PER_MINUTE)?)
}

/// The clock reading at which a change happens in the given year.
fn change(year: i32, date: &SYSTEMTIME) -> Option<DateTime> {
    let month = u8::try_from(date.wMonth).ok()?;
    let day = if date.wYear == 0 {
        // No year: "the nth weekday of the month", weekdays counted from
        // Sunday.
        if date.wDayOfWeek >= DAYS_PER_WEEK {
            return None;
        }
        let from_monday = (date.wDayOfWeek + DAYS_PER_WEEK - 1) % DAYS_PER_WEEK;
        let weekday = Weekday::from_days_from_monday(u8::try_from(from_monday).ok()?);
        let nth = if date.wDay >= LAST_WEEK {
            -1
        } else {
            i8::try_from(date.wDay).ok()?
        };
        Date::nth_weekday_of_month(year, month, weekday, nth)?
    } else {
        Date::new(i32::from(date.wYear), month, u8::try_from(date.wDay).ok()?)?
    };
    let time = Time::new(
        u8::try_from(date.wHour).ok()?,
        u8::try_from(date.wMinute).ok()?,
        u8::try_from(date.wSecond).ok()?,
    )?;
    let clock = day.at(time);
    Some(if date.wMilliseconds == END_OF_DAY_MILLISECONDS {
        clock.plus(Span::seconds(1))
    } else {
        clock
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::testing::{at, hours, utc};

    fn nth_weekday(month: u16, weekday: u16, nth: u16, hour: u16) -> SYSTEMTIME {
        SYSTEMTIME {
            wMonth: month,
            wDayOfWeek: weekday,
            wDay: nth,
            wHour: hour,
            ..SYSTEMTIME::default()
        }
    }

    /// Central European time the way the registry spells it.
    fn romance() -> TIME_ZONE_INFORMATION {
        TIME_ZONE_INFORMATION {
            Bias: -60,
            StandardDate: nth_weekday(10, 0, 5, 3),
            StandardBias: 0,
            DaylightDate: nth_weekday(3, 0, 5, 2),
            DaylightBias: -60,
            ..TIME_ZONE_INFORMATION::default()
        }
    }

    #[test]
    fn a_registry_year_becomes_offsets_and_change_readings() {
        let year = convert(2024, &romance()).unwrap();
        assert_eq!(year.standard, hours(1));
        let daylight = year.daylight.unwrap();
        assert_eq!(daylight.offset, hours(2));
        assert_eq!(daylight.begins, at(2024, 3, 31, 2, 0));
        assert_eq!(daylight.ends, at(2024, 10, 27, 3, 0));
        assert_eq!(year.offset_at(utc(2024, 3, 31, 0, 59)), hours(1));
        assert_eq!(year.offset_at(utc(2024, 3, 31, 1, 0)), hours(2));
    }

    #[test]
    fn a_year_without_change_dates_ignores_the_standard_bias() {
        let info = TIME_ZONE_INFORMATION {
            Bias: 300,
            StandardBias: 45,
            ..TIME_ZONE_INFORMATION::default()
        };
        let year = convert(2024, &info).unwrap();
        assert_eq!(year.standard, hours(-5));
        assert_eq!(year.daylight, None);
    }

    #[test]
    fn a_change_at_the_last_millisecond_means_midnight() {
        let mut info = romance();
        info.DaylightDate = SYSTEMTIME {
            wHour: 23,
            wMinute: 59,
            wSecond: 59,
            wMilliseconds: 999,
            // The second Saturday of March.
            ..nth_weekday(3, 6, 2, 0)
        };
        let daylight = convert(2024, &info).unwrap().daylight.unwrap();
        assert_eq!(daylight.begins, at(2024, 3, 10, 0, 0));
    }

    #[test]
    fn a_change_with_a_year_is_a_plain_date() {
        let mut info = romance();
        info.DaylightDate = SYSTEMTIME {
            wYear: 2024,
            wMonth: 4,
            wDay: 7,
            wHour: 2,
            ..SYSTEMTIME::default()
        };
        let daylight = convert(2024, &info).unwrap().daylight.unwrap();
        assert_eq!(daylight.begins, at(2024, 4, 7, 2, 0));
    }

    #[test]
    fn nonsense_change_dates_leave_the_year_on_standard_time() {
        for broken in [
            nth_weekday(13, 0, 5, 2),
            nth_weekday(3, 7, 5, 2),
            nth_weekday(3, 0, 0, 2),
            nth_weekday(3, 0, 5, 24),
        ] {
            let mut info = romance();
            info.DaylightDate = broken;
            let year = convert(2024, &info).unwrap();
            assert_eq!(year.daylight, None);
            assert_eq!(year.standard, hours(1));
        }
        let mut info = romance();
        info.Bias = i32::MAX;
        assert_eq!(convert(2024, &info), None);
    }
}
