//! 受け口の 1 つの接続の扱いと、受け口のスレッドの回し。

use std::time::Instant;

/// 受け口につながった 1 本の接続の口。
pub(crate) trait Connection {
    /// `buf` が埋まるまで読む。
    fn read_exact(&mut self, buf: &mut [u8], deadline: Instant) -> Result<(), ConnError>;
    /// `bytes` を全部書く。
    fn write_all(&mut self, bytes: &[u8], deadline: Instant) -> Result<(), ConnError>;
    /// 相手がまだつながっているか。
    fn peer_connected(&mut self) -> bool;
    /// 相手が閉じるか期限まで待つ。
    fn wait_peer_close(&mut self, deadline: Instant);
}

/// 接続の読み書きが終わらなかった理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConnError {
    TimedOut,
    /// 受け口を止める合図が来た。
    Stopped,
    /// つながりが切れた（OS のエラーの番号）。
    Broken(u32),
}
