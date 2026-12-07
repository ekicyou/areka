//! 数える窓の受け手を包み、本番で既定の消えている観測（`wintf::tick`・`wintf::mem`）を消えたままにする。
//!
//! 数える窓の受け手はどの線にも「点いている」と答えるので、包まないと本番では通らない観測の行の
//! 組み立ての確保まで数に入る。

use std::any::TypeId;

use alloc_count_kit::CountSessionMarker;
use log_capture_kit::CaptureWindowMarker;
use tracing::subscriber::Interest;
use tracing::{Dispatch, Metadata, span};
use wintf::ecs::world::{mem_diag::MEM_TARGET, tick_diag::TICK_TARGET};

pub struct DiagChannelsOff(Dispatch);

impl DiagChannelsOff {
    /// 今の既定（数える窓）を包んだ受け手を、呼んだスレッドの既定に据える。
    pub fn install() -> tracing::dispatcher::DefaultGuard {
        let inner = tracing::dispatcher::get_default(Dispatch::clone);
        let guard = tracing::dispatcher::set_default(&Dispatch::new(DiagChannelsOff(inner)));
        tracing::callsite::rebuild_interest_cache();
        guard
    }
}

impl tracing::Subscriber for DiagChannelsOff {
    fn register_callsite(&self, _meta: &'static Metadata<'static>) -> Interest {
        Interest::sometimes()
    }
    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        !matches!(meta.target(), TICK_TARGET | MEM_TARGET) && self.0.enabled(meta)
    }
    fn new_span(&self, attrs: &span::Attributes<'_>) -> span::Id {
        self.0.new_span(attrs)
    }
    fn record(&self, span: &span::Id, values: &span::Record<'_>) {
        self.0.record(span, values)
    }
    fn record_follows_from(&self, span: &span::Id, follows: &span::Id) {
        self.0.record_follows_from(span, follows)
    }
    fn event(&self, event: &tracing::Event<'_>) {
        self.0.event(event)
    }
    fn enter(&self, span: &span::Id) {
        self.0.enter(span)
    }
    fn exit(&self, span: &span::Id) {
        self.0.exit(span)
    }
    unsafe fn downcast_raw(&self, id: TypeId) -> Option<*const ()> {
        // 目印は大きさ 0・整列 1 の型なので、null でない `self` の番地はその正しい値を指す。
        (id == TypeId::of::<Self>()
            || id == TypeId::of::<CaptureWindowMarker>()
            || id == TypeId::of::<CountSessionMarker>())
        .then_some(self as *const Self as *const ())
    }
}
