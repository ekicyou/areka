use std::panic::panic_any;
use std::ptr::null_mut;

use super::*;
use crate::gate::tests::{PanicsOnDrop, runtime_lock};

fn forwarded(message: &[u8]) -> String {
    let mut seen = None;
    // SAFETY: the pointer and the length come from one slice.
    unsafe {
        forward(message.as_ptr().cast(), message.len(), |text| {
            seen = Some(text.to_owned());
        });
    }
    seen.expect("the message is forwarded")
}

#[test]
fn message_is_read_by_length_with_replacement_characters() {
    assert_eq!(forwarded(b"ok\0\xffend"), "ok\0\u{fffd}end");
    assert_eq!(forwarded(b""), "");
}

#[test]
fn null_message_is_ignored() {
    // SAFETY: NULL is allowed.
    unsafe { forward(null_mut(), 3, |_| panic!("nothing to forward")) };
    // SAFETY: as above.
    unsafe { relay(null_mut(), null_mut(), 3) };
}

#[test]
fn panic_in_the_receiver_does_not_leave_the_relay() {
    // SAFETY: the pointer and the length come from one literal.
    unsafe { forward(c"text".as_ptr(), 4, |_| panic!("receiver")) };
    // SAFETY: as above.
    unsafe { forward(c"text".as_ptr(), 4, |_| panic_any(PanicsOnDrop)) };
}

#[test]
fn relay_works_without_a_subscriber() {
    let _lock = runtime_lock();
    // SAFETY: the pointer and the length come from one literal.
    unsafe { relay(null_mut(), c"\xfftext".as_ptr(), 5) };
}
