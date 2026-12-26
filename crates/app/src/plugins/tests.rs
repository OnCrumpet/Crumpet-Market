use super::*;

#[test]
fn what_people_share_is_read_again_after_a_while() {
    let read = 1_800_000_000;
    assert!(!read_again(read, false, read + HOUR - 1) && read_again(read, false, read + HOUR));
    assert!(!read_again(read, true, read + 5 * MINUTE - 1) && read_again(read, true, read + 5 * MINUTE));
    assert!(read_again(read, false, read - HOUR), "the device's clock was put back");
}

#[test]
fn reports_are_read_until_they_are_had_and_then_a_few_times_a_day() {
    let read = 1_800_000_000;
    assert!(reports_again(0, 0, read));
    let failed = read;
    assert!(!reports_again(0, failed, read + MINUTE) && reports_again(0, failed, read + 5 * MINUTE));
    assert!(!reports_again(read, read, read + HOUR) && reports_again(read, read, read + 6 * HOUR));
    assert!(reports_again(read, read, read - HOUR), "the device's clock was put back");
}
