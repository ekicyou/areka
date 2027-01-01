use nicxlive_sys::nicx_layout;

use super::*;
use crate::gate::tests::runtime_lock;

fn no_text() -> String {
    panic!("the last error text must not be read")
}

#[test]
fn ok_and_invalid_argument_do_not_read_the_text() {
    assert!(to_result("op", NICX_OK, no_text).is_ok());
    assert!(matches!(
        to_result("op", NICX_INVALID_ARGUMENT, no_text),
        Err(Error::InvalidArgument { what: "op" })
    ));
}

#[test]
fn failure_and_exception_carry_the_text() {
    let failure = to_result("op", NICX_FAILURE, || "broken".into());
    assert!(matches!(failure, Err(Error::Native { op: "op", message }) if message == "broken"));
    let exception = to_result("op", NICX_EXCEPTION, || "thrown".into());
    assert!(
        matches!(exception, Err(Error::Exception { op: "op", message }) if message == "thrown")
    );
}

#[test]
fn unknown_result_is_a_failure_without_the_stale_text() {
    let unknown = to_result("op", 4, no_text);
    assert!(matches!(unknown, Err(Error::Native { op: "op", message }) if message.contains('4')));
}

#[test]
fn text_that_is_not_utf8_is_read_with_replacement_characters() {
    let text = b"bad \xff\x83 text\0end";
    let read = read_text(|buffer, capacity, length| {
        if capacity > 0 {
            assert_eq!(capacity, text.len());
            // SAFETY: `read_text` gives a buffer of `capacity` bytes, checked to be the length of `text`.
            unsafe { buffer.copy_from_nonoverlapping(text.as_ptr().cast(), text.len()) };
        }
        *length = text.len();
        Ok::<_, ()>(())
    })
    .unwrap();
    assert_eq!(read, "bad \u{fffd}\u{fffd} text\0end");
}

#[test]
fn text_that_cannot_be_read_gives_the_error_of_either_call() {
    for good_calls in [0, 1] {
        let mut calls = 0;
        let read = read_text(|_, _, _| {
            calls += 1;
            if calls > good_calls {
                Err(calls)
            } else {
                Ok(())
            }
        });
        assert_eq!(read, Err(good_calls + 1));
    }
}

#[test]
fn shim_failure_leaves_its_text_for_this_thread() {
    let _lock = runtime_lock();
    // SAFETY: the shim checks for NULL outputs.
    let result = unsafe { nicx_layout(0, null_mut(), 0, null_mut()) };
    assert_eq!(last_error_text(), "nicx_layout: NULL output");
    assert!(matches!(
        check("nicx_layout", result),
        Err(Error::InvalidArgument {
            what: "nicx_layout"
        })
    ));
    assert!(matches!(
        check("nicx_layout", NICX_FAILURE),
        Err(Error::Native { message, .. }) if message == "nicx_layout: NULL output"
    ));
}
