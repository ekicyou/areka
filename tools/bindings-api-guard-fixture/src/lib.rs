//! 公開の口の見張りの較正の検体。束縛の型の漏れ 6 つと、漏れでない物 3 つを公開の口に置く。

mod bindings;

pub fn leak_com() -> Option<bindings::IPersist> {
    None
}

pub struct LeakField {
    pub rect: bindings::RECT,
}

pub fn leak_handle(_hwnd: bindings::HWND) {}

pub use bindings::WM_CLOSE;

pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl From<bindings::POINT> for Point {
    fn from(p: bindings::POINT) -> Self {
        Point { x: p.x, y: p.y }
    }
}

pub trait Exposed {
    type Raw;
}

impl Exposed for Point {
    type Raw = bindings::RECT;
}

trait Internal {
    fn raw(&self) -> Option<bindings::RECT>;
}

impl Internal for Point {
    fn raw(&self) -> Option<bindings::RECT> {
        None
    }
}

pub fn interface_generic<T: windows_core::Interface>(_value: &T) {}

pub fn core_result() -> windows_core::Result<()> {
    Ok(())
}
