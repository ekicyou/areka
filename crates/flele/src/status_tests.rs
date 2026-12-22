use super::*;

#[test]
fn bus_starts_full_and_unmuted() {
    assert_eq!(
        BusStatus::default(),
        BusStatus {
            volume: 100.0,
            muted: false
        }
    );
}
