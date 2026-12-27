mod app;
pub mod clickthrough;
pub mod common;
pub mod cursor;
pub mod dola;
pub mod drag;
mod graphics;
pub mod layout;
pub mod pointer;
#[cfg(test)]
pub(crate) mod test_support;
pub mod tooltip;
pub mod types;
pub mod widget;
pub mod window;
mod window_proc;
pub mod world;

pub use dola::{DolaAnimator, tick_dola_animators};
pub use types::{ColorF, InsetsPx, Point, PointF, PointI, Rect, RectI, SizeI};

pub use app::*;
pub use bevy_ecs::hierarchy::{ChildOf, Children};
pub use common::tree_system::*;
pub use drag::{
    DragConfig, DragConstraint, DragEndEvent, DragEvent, DragStartEvent, DraggingState, OnDrag,
    OnDragEnd, OnDragStart, WindowDragContext, WindowDragContextResource, WindowDragging,
    dispatch_drag_events,
};
pub use graphics::*;
pub use layout::*;
pub use pointer::{
    DoubleClick, EventHandler, OnPointerEntered, OnPointerExited, OnPointerMoved, OnPointerPressed,
    OnPointerReleased, Phase, PhysicalPoint, PointerButton, PointerEventHandler, PointerLeave,
    PointerState, WheelDelta, clear_transient_pointer_state, debug_pointer_leave,
    debug_pointer_state_changes, dispatch_pointer_events,
};
pub use tooltip::{
    OnTooltip, TooltipArea, TooltipEndReason, TooltipNotice, TooltipOsError, TooltipRange,
    TooltipRangeId, TooltipRegisterError, TooltipSupply, TooltipTurn, TooltipTurnToken,
};
pub use widget::{
    BitmapSource, BitmapSourceGraphics, BitmapSourceResource, BoxedCommand, CommandSender, WicCore,
    WintfTaskPool, draw_bitmap_sources,
};
pub use widget::{
    Typewriter, TypewriterEvent, TypewriterEventKind, TypewriterState, TypewriterTalk,
    TypewriterTimeline, TypewriterToken, draw_typewriters, update_typewriters,
};
pub use window::monitor::*;
pub use window::{
    AlwaysClickThrough, CursorHandle, DPI, DpiChangeContext, DpiSuggestedRectPolicy, ExpectedOrder,
    KeepDirectlyAbove, ModuleHandle, MonitorHandle, ReassertZOrder, SetWindowPosCommand,
    ShowWithoutActivation, ThreadHandle, Window, WindowHandle, WindowHidden, WindowPos,
    WindowStyle, ZOrder, ZOrderPairStrategy, apply_zorder_pair_maintenance, establish_owner_links,
    find_owner_window, flush_window_pos_commands, guarded_set_window_pos, is_self_initiated,
};
pub(crate) use window_proc::WindowMessage;
pub(crate) use window_proc::dispatch_window_message;
pub use world::{
    FrameCount, FrameFinalize, Input, Layout, PostLayout, PreLayout, PreRenderSurface, UISetup,
    Update,
};
