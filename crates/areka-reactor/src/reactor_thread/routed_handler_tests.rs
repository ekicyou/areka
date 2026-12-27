use std::ptr::null_mut;

use windows_core::GUID;
use windows_core::imp::ConstBuffer;

use super::*;

#[test]
fn the_box_answers_to_the_reference_of_the_delegate_and_gives_the_same_handler() {
    let signature = ConstBuffer::from_slice(
        b"pinterface({61c17706-2d65-11e0-9ae8-d48564015472};delegate({a48a71e1-8bb4-5597-9e31-903a3f6a04fb}))",
    );
    assert_eq!(HandlerReference::IID, GUID::from_signature(signature));

    let handler = PointerEventHandler::new(|_, _| {});
    let reference = boxed(handler.clone()).cast::<HandlerReference>().unwrap();
    let mut raw = null_mut();
    // SAFETY: `raw` is a live out-parameter, and the reference written to it is taken over below.
    let taken = unsafe {
        (reference.vtable().value)(reference.as_raw(), &mut raw)
            .ok()
            .unwrap();
        PointerEventHandler::from_raw(raw)
    };
    assert_eq!(taken, handler);
}
