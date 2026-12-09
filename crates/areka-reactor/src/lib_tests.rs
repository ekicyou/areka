//! 境界を字面で固定する常設の検査。

use crate::api::*;
use crate::bridge::*;

fn assert_owned<T: Send + 'static>() {}

#[test]
fn api_types_are_send_and_owned() {
    assert_owned::<FoundationState>();
    assert_owned::<UnavailableReason>();
    assert_owned::<StartFailure>();
    assert_owned::<RuntimeVersion>();
    assert_owned::<ScreenPoint>();
    assert_owned::<ItemId>();
    assert_owned::<PartDescription>();
    assert_owned::<MenuDescription>();
    assert_owned::<MenuItemDescription>();
    assert_owned::<Outcome>();
    assert_owned::<FoundationConfig>();
    assert_owned::<NotifyIconSource>();
    assert_owned::<RuntimeCheck>();
}

#[test]
fn bridge_types_are_send_and_owned() {
    assert_owned::<Job>();
    assert_owned::<Event>();
    assert_owned::<PartEnd>();
    assert_owned::<EndCause>();
}

#[test]
fn runtime_version_displays_dotted() {
    assert_eq!(REQUIRED_RUNTIME.to_string(), "2.6.4.0");
}
