use super::UserNotificationListenerAccessStatus as Status;
use super::*;

#[test]
fn only_the_allowed_status_is_read_as_allowed() {
    let cases = [
        (Status::Unspecified, Access::Unspecified),
        (Status::Allowed, Access::Allowed),
        (Status::Denied, Access::Denied),
        (Status(7), Access::Unknown(7)),
    ];
    for (status, expected) in cases {
        assert_eq!(to_access(status), expected);
    }
}

#[test]
fn elements_are_all_read_in_order() {
    let view = IVectorView::<i32>::from(vec![3, 1, 2]);
    assert_eq!(elements(&view).unwrap(), [3, 1, 2]);
}
