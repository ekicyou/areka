mod command;
mod components;
mod dpi;
mod key_run;
pub mod monitor;
/// ほかの窓の事実の値と、読みと見張りを差し替えられる口。
mod other_window;
/// ほかの窓の知らせの登録・絞り込み・印と、読みを合わせた本番の口。
mod other_window_watch;
/// 余白のある窓の属するモニタと DPI を、立つ矩形で決める読み。
pub(crate) mod standing_monitor;
/// DPI／拡大率遷移の観測チャネル（専用 target・既定 OFF・レコード語彙の純関数）。
///
/// 判定側（`areka-runtime` の `transition_judge`）とサインオフ手順書が語彙を直接参照するため、
/// `pub` で crate 外へ開いてある。
pub mod transition_diag;
/// 帯の働き（窓の印・帯の指令の列・常に手前の帯を書く唯一の所）。
mod window_band;
/// 相手の窓の直上・直下に置く判断と書き込み・望む順の受け口・確かめる 2 つの系。
mod window_beside;
mod window_handle;
mod window_hidden;
/// 窓を立つ矩形より広げる余白と、OS との境目の足し引きの表。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "知らせとマウスの道がまだ呼ばない")
)]
pub(crate) mod window_insets;
mod window_pos;
pub(crate) mod window_system;
/// 鎖の受け口・帳簿・差分の純判断・後押しの選定・記録の唯一の出口。
mod zorder_chain;
/// 鎖の適用系（差分の書込・後押し 1 回・直後の実測）。
mod zorder_chain_apply;
/// 鎖系の記録行を組む純関数とタグ定数の唯一の所在（保全語彙 2 語の記録もここ）。
mod zorder_chain_diag;
mod zorder_pair;
/// 記録の行を組む純関数だけの層（マクロを含まない＝出力先を分裂させない）。
mod zorder_pair_diag;
mod zorder_pair_establish;
mod zorder_pair_maintain;
mod zorder_pair_sink;
#[cfg(test)]
pub(crate) mod zorder_pair_test_support;

pub use command::*;
pub use components::*;
pub use dpi::*;
pub use key_run::*;
pub use other_window::*;
pub use window_band::*;
pub use window_beside::*;
pub use window_handle::*;
pub use window_hidden::*;
#[cfg(any(test, feature = "test-support"))]
pub use window_insets::insets_double;
pub use window_insets::{WindowInsets, apply_window_insets, standing_rect, standing_to_client};
pub use window_pos::*;
pub use zorder_chain::*;
pub use zorder_chain_apply::*;
pub use zorder_chain_diag::*;
pub use zorder_pair::*;
pub use zorder_pair_establish::*;
pub use zorder_pair_maintain::*;
pub use zorder_pair_sink::*;
