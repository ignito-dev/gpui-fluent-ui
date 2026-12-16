//! `today` reads the system clock and time zone, so the only thing a test can
//! hold it to is that it agrees with the clock to within a zone's offset.

use jiff::{Timestamp, tz::TimeZone};

#[test]
fn today_is_the_date_where_the_system_is() {
    let utc = Timestamp::now().to_zoned_datetime(TimeZone::UTC).date();
    let today = planner_core::today();

    // No zone is more than a day from UTC.
    assert!(today >= utc.yesterday().unwrap(), "{today} against {utc}");
    assert!(today <= utc.tomorrow().unwrap(), "{today} against {utc}");
}
