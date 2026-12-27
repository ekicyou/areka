//! 処理済みのイベントでも呼ばれるカーソルの受け手の登録（`UIElement.AddHandler`）。

use std::ffi::c_void;

use tracing::warn;
use windows_core::{
    HRESULT, IInspectable, IInspectable_Vtbl, IUnknown, IUnknownImpl, Interface, RuntimeName,
    implement,
};

use crate::bindings::{IUIElement, PointerEventHandler, RoutedEvent};

// `IReference<PointerEventHandler>`, the box `AddHandler` takes the handler out of. The signature
// windows-core has for a delegate lacks the `delegate(...)` wrapper, so the IID it derives for the
// generic interface is not the one WinUI asks for.
windows_core::imp::define_interface!(
    HandlerReference,
    HandlerReference_Vtbl,
    0xa136a7c3_b398_5438_95ce_2b47b9052db6,
    inspectable
);
windows_core::imp::interface_hierarchy!(HandlerReference, IUnknown, IInspectable);
impl RuntimeName for HandlerReference {}

#[repr(C)]
#[allow(non_camel_case_types)]
pub struct HandlerReference_Vtbl {
    base: IInspectable_Vtbl,
    value: unsafe extern "system" fn(this: *mut c_void, value: *mut *mut c_void) -> HRESULT,
}

impl HandlerReference_Vtbl {
    const fn new<Identity: IUnknownImpl<Impl = BoxedHandler>, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn value<
            Identity: IUnknownImpl<Impl = BoxedHandler>,
            const OFFSET: isize,
        >(
            this: *mut c_void,
            value: *mut *mut c_void,
        ) -> HRESULT {
            // SAFETY: `this` is the interface pointer `OFFSET` words away from a live `Identity`,
            // as `#[implement]` lays it out, and `value` is the caller's out-parameter, which takes
            // over the reference written to it.
            unsafe {
                let object = &*(this as *const *const c_void)
                    .offset(OFFSET)
                    .cast::<Identity>();
                value.write(object.get_impl().0.clone().into_raw());
            }
            HRESULT(0)
        }
        Self {
            base: IInspectable_Vtbl::new::<Identity, OFFSET>(),
            value: value::<Identity, OFFSET>,
        }
    }

    fn matches(iid: &windows_core::GUID) -> bool {
        *iid == HandlerReference::IID
    }
}

#[implement(HandlerReference)]
struct BoxedHandler(PointerEventHandler);

// SAFETY: `PointerEventHandler::new` only takes a `Send + Sync` closure and counts its references
// atomically, so the handler may be called and released on any thread.
unsafe impl Send for BoxedHandler {}
// SAFETY: as above.
unsafe impl Sync for BoxedHandler {}

fn boxed(handler: PointerEventHandler) -> IInspectable {
    BoxedHandler(handler).into()
}

/// 登録した受け手。落とすと登録を取り消す。
pub(super) struct RoutedHandler {
    element: IUIElement,
    event: RoutedEvent,
    handler: IInspectable,
}

impl RoutedHandler {
    pub(super) fn add(
        element: &IUIElement,
        event: RoutedEvent,
        handler: PointerEventHandler,
    ) -> windows_core::Result<Self> {
        let handler = boxed(handler);
        element.AddHandler(&event, &handler, true)?;
        Ok(Self {
            element: element.clone(),
            event,
            handler,
        })
    }
}

impl Drop for RoutedHandler {
    fn drop(&mut self) {
        if let Err(e) = self.element.RemoveHandler(&self.event, &self.handler) {
            warn!(
                event = "routed_handler_not_removed",
                error = %e,
                "[routed_handler::drop] RemoveHandler failed"
            );
        }
    }
}

#[cfg(test)]
#[path = "routed_handler_tests.rs"]
mod tests;
