//! 借りる相手（ほかのシェル）を指す型。

/// 借り口の番号。0 は合成シェル自身。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LenderId(pub u32);
