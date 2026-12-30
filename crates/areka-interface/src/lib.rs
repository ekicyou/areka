//! 本体・集めた層・入力・実行系の 4 層（areka・areka-session・areka-input・areka-runtime）の間で
//! 受け渡す型のクレート。
//!
//! 置くもの: 層の間の状態・印・知らせ・受け口の列の型と、その型の値を読み書きする関数。
//!
//! 置かないもの: 系の登録・ファイルの読み書き・窓の操作・スレッドの起動・ほかのクレートの型の再公開。
//!
//! 上の 4 層には、本番の依存でもテストの依存でも依存しない。使う側はこのクレートから直接引く。

pub mod boot_context;
pub mod cue_sinks;
pub mod exit;
pub mod last_name_words;
pub mod layer_notice;
pub mod marks;
pub mod reload_in_flight;
pub mod seat_closing;
pub mod seat_current;
pub mod seat_ghost;
pub mod skin;
pub mod swap_board;
pub mod switch_in_flight;
pub mod tooltip;
