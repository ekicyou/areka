//! バルーンを出す側の型。

/// キャラクターから見て、バルーンを出す側。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BalloonDirection {
    #[default]
    Left,
    Right,
    Above,
    Below,
}
