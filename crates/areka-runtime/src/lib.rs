//! 統合結線モジュール（「emo2 が起動して喋る」最初の可視結果）。
//!
//! seriko／sakura／emo-present／emo-text／actor＋dola のエンジンを束ねて「動くアプリ」にする
//! 最後の一結線を所有する。新規機構は作らず、シェルアニメーション側の表示指令を表示層の指令へ
//! 変換するアダプタ 1 個＋各エンジンの結線＋二段の観測に徹する。
//!
//! 各サブモジュールが機能の実装を持つ。

pub mod adapter;
/// 終了の統合操作。全窓を閉じてから終了を指示する `quit_app` を持つ。
pub mod app_exit;
pub mod assets;
/// バルーン面 0 の原点画素から背景色を導く（無効表示の混色の相手）。
mod balloon_background;
pub mod balloon_face_cue;
pub mod balloon_face_facts;
/// バルーンの上の滞在の集合（可視性の相が読み、入力の側が書く）。
pub mod balloon_hover;
pub mod balloon_props;
pub(crate) mod balloon_props_derive;
pub mod balloon_visibility;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;
/// `\![call,ghost,…]` の受け口。
pub mod call_cue;
/// `\![change,ghost,…]` の受け口。
pub mod change_cue;
pub mod consumer_ledger;
pub mod frame;
pub mod hit_region;
pub mod hold;
pub(crate) mod hover_inject;
/// タグの影響の段の表と、段を引く関数。
pub mod impact_table;
/// 差し替えたシェル・バルーンを記憶へ投函する。
pub mod last_skin;
/// 層の間の知らせの取り出しの段を回す関数と系。
pub mod layer_notice_drain;
/// `\![set,scaling]`・`\![set,alpha]` の引数の読み。
pub mod look_cue_args;
pub mod move_cue;
/// 他のゴーストとのやりとりのタグとトークの始まり・終わりの受け口。
pub mod other_ghost_cue;
pub mod reload_args;
/// `\![reload,…]`・`\![reloadsurface]` の受け口。
pub mod reload_cue;
/// 表示倍率の値を書いて、書けたときだけ席へ知らせる口。
pub mod scaling_write;
/// 1 スコープぶんの資産と採寸を背景のスレッドで作る。
pub mod scope_build;
/// スコープの名指しの受け口と上限越えを落とす包み。
pub mod scope_cue;
/// スコープの倍率の表と倍率の文字（読み手と倍率の通知が引く）。
pub mod scope_scale;
/// 影響の記録（演技を超えるタグと、残る値の書き込み）。
pub mod script_impact;
/// 出どころで実行を制限するタグの判定の表。
pub(crate) mod script_restriction;
/// 席の窓へ隠す印を付け外しする。
pub mod seat_hidden;
/// 本体の口の束（本体の状態を同期で読む関数のポインタ）。
pub mod session_hooks;
/// シェル・バルーンの切替先の名前の解決とインストールの控え。
pub mod shell_balloon_resolve;
/// 箱の束（置き場所の表・別名の写し・在るサーフェス番号・フォントの探す場所）。
pub mod shell_box_assets;
/// 箱の上の滞在と毎フレームの整え（可視性の相が読み、入力の側が書く）。
pub mod shell_box_hover;
/// ghost の読み直しで表示中の面を作り直した窓へ持ち越す。
pub mod shell_carry;
pub mod shell_cursor_assets;
pub mod shell_cursor_table;
/// 合成シェルが借りる相手を、根の並びで探す口。
pub mod shell_locator;
/// シェルの層の記憶の置き場を決める。
pub mod shell_memory;
pub mod shell_tooltip_table;
/// 表示の層から今のシェルとバルーンの事実を写す。
pub mod skin_facts_copy;
/// シェル・バルーンの切替の型。
pub mod skin_switch;
pub mod special_name;
/// strict の記録の areka の判定（`\!` の台帳と `\f` の分類）。
pub mod strict_judges;
/// シェル・バルーンの差し替えの資産を背景で作る部品と荷物の置き場。
pub mod switch_assets;
/// `\![change,shell|balloon,…]` の受け口。
pub mod switch_cue;
pub mod talk_clock;
pub mod talk_lifecycle;
pub mod target_map;
pub mod user_break_cue;
/// `\v`／`\![set,windowstate,…]` の受け口。
pub mod window_state_cue;
pub mod zorder_cue;

// 決定論 spine テストハーネスのうち本体を引かない待ちの部品と台本の SHIORI。
// 自分のテストと、本体のテスト（`test-support` で付く）が使う。背骨の足場は本体の
// `runtime_tests/spine.rs` にある。
#[cfg(any(test, feature = "test-support"))]
pub mod spine;

// テストのプロセスの落ちの報告。捕まえられなかった例外で落ちたスレッドと
// GPU の装置の許可の持ち手を標準エラーへ書く。
#[cfg(any(test, feature = "test-support"))]
pub mod crash_report_test_support;

#[cfg(test)]
#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

// emo2 検体の共有の受け口。`runtime` 配下のテストが
// 検体をここから引くので、保持（＝検体の木の複製）はテストバイナリあたり 1 回で済む。
#[cfg(test)]
pub(crate) mod sample_test_support;

// 席の表へ、seriko の送り手を持つゴーストを置く補助。
#[cfg(test)]
pub(crate) mod seat_ghost_test_support;

// areka-runtime のテストと本体のテストの両方が使う補助。
#[cfg(any(test, feature = "test-support"))]
pub mod source_text_test_support;

// film の E2E（本物の読み手から合成まで）。
#[cfg(test)]
mod film_playback_e2e_tests;

// 同じ台本は、届く順と届く時刻を変えた受け手のどれで再生しても同じに見える。
#[cfg(test)]
mod same_script_everywhere_tests;

// 書き足しの後も、口の動きの始まりは文字の層の字の時刻と一致する。
#[cfg(test)]
mod same_script_append_tests;

// 台本を本物の再生機で刻み、文字の層・バルーンの寿命・seriko の受け手へ与える足場。
#[cfg(test)]
mod same_script_test_support;

// 受け手どうしは、置き直し・遅れた知らせ・次の台本・中断の後も追従する。
#[cfg(test)]
mod receivers_follow_tests;

// 字の場所をまたぐ台詞と印を含む台詞でも、文字の層と seriko は同じ字に同じ時刻を持つ。
#[cfg(test)]
mod receivers_follow_place_tests;

// タグ入口の結線の檻。受け渡し口・入口の登録・
// 受け渡し構造・相の呼出という 4 点は、削っても判断のテストが 1 本も赤くならない性質を
// 持つので、到達性・相順・字面の 3 方向でここが受け持つ。
#[cfg(test)]
mod zorder_wiring_tests;

// 毎フレームの相の登録先の檻。
#[cfg(test)]
mod frame_schedule_tests;

// 実行系の結線の決定論テスト（本体の起動を引かないもの）。
#[cfg(test)]
mod wire_tests;

// 本体を引かず、配置と runtime だけを使うテストと判定器の置き場。
#[cfg(test)]
mod placement_tests;

// 余白・値・面・倍率・位置が同じフレームに変わる並びを、フレームごとに読むテスト。
#[cfg(all(test, target_pointer_width = "64"))]
#[path = "frame_overflow_order_tests.rs"]
mod overflow_order_tests;
// 窓の余白の有無と幅を変えて同じ操作を流し、立つ矩形・覚えた値・バルーンの位置を比べるテスト。
#[cfg(all(test, target_pointer_width = "64"))]
#[path = "frame_overflow_parity_memory_tests.rs"]
mod overflow_parity_memory_tests;
#[cfg(all(test, target_pointer_width = "64"))]
#[path = "frame_overflow_parity_move_tests.rs"]
mod overflow_parity_move_tests;
#[cfg(all(test, target_pointer_width = "64"))]
#[path = "frame_overflow_parity_presenter_tests.rs"]
mod overflow_parity_presenter_tests;
#[cfg(all(test, target_pointer_width = "64"))]
#[path = "frame_overflow_parity_test_support.rs"]
mod overflow_parity_test_support;
#[cfg(all(test, target_pointer_width = "64"))]
#[path = "frame_overflow_parity_tests.rs"]
mod overflow_parity_tests;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use areka_emo_compose::ComposeMode;
use areka_emo_present::shell_locator::ShellLocator;
use areka_emo_present::shell_target::ShellLoadError;
use areka_emo_present::{EmoPresenter, PresentCommand};
use areka_emo_text::actor::{TextLayerRuntime, spawn_emo_text};
use areka_emo_text::sink::EmoTextSink;
use areka_emo_text::state::TextLayerConfig;
use areka_ghost::sink::BootKey;
use areka_ghost::ticker::{LoopTickerConfig, Tick, TickerMsg, spawn_loop_ticker};
use areka_ghost::{GhostBootError, ShioriWiring, TickerMode};
use areka_kanade::{BootOrigin, KanadeNotice};
use areka_parsers::package::MountError;
use areka_seriko::{
    AnimationTable, SerikoLoopConfig, SerikoSink, SurfaceResolver, seeded_rng, spawn_seriko,
};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use tracing::{error, info, warn};
use wintf::ecs::{Update, update_typewriters};

use areka_placement::{AuthorDpi, DefaultSurfaces};

use self::adapter::PresentBridge;
use self::assets::{
    BootAssets, LoopTables, actor_keyed_balloon_tables, build_boot_assets_with_shell,
};
use self::frame::{RuntimeWiring, frame_system};
use self::move_cue::PositionCue;
use self::shell_locator::boot_locator;
use self::talk_clock::TalkClock;
use self::talk_lifecycle::TalkLifecycleSignal;
use self::window_state_cue::WindowStateDirective;
use self::zorder_cue::ZOrderDirective;

/// 受け口の送出端の束（窓の側が 1 度作り、実行系を起こすたびに複製して sink を組む）。
#[derive(Clone)]
pub struct CueSinkSources {
    /// seriko の送り手（Clone）。
    pub surface: SerikoSink,
    /// 文字の層の送り手（Clone）。
    pub text: EmoTextSink,
    /// 現実の出来事に時刻を付ける時計（`BalloonLifecycleSink` と利用者の中断の口が同じ時計を読む）。
    pub clock: TalkClock,
    /// バルーンのプロパティの表（`\b[ID]` の受け口が台本の順の今の面を書く・`RuntimeWiring` と同じ表）。
    pub balloon_props: balloon_props::BalloonPropsTable,
    /// `\![move]` の線の送出端（受信端は `RuntimeWiring`）。
    pub move_tx: Sender<PositionCue>,
    /// 表示ライフサイクルの線の送出端（受信端は `RuntimeWiring`）。
    pub lifecycle_tx: Sender<TalkLifecycleSignal>,
    /// 重なりの線の送出端（受信端は `RuntimeWiring`）。
    pub zorder_tx: Sender<ZOrderDirective>,
    /// 常に手前の線の送出端（受信端は `RuntimeWiring`・SHIORI だけの読み直しでも同じ線に届く）。
    pub window_state_tx: Sender<WindowStateDirective>,
    /// 名指しの線の送出端（受信端は `RuntimeWiring`）。
    pub scope_tx: scope_cue::ScopeNamingTx,
}

/// 実行系の側の起動（本番は `areka_session::runtime_boot::boot_runtime`・[`wire_runtime`] の手順 5 で呼ぶ）。
/// 同期の関数のポインタで受け、`wire_runtime` を総称にしない（字面 `pub fn wire_runtime(` を照合するテストのため）。
/// 成立したら、実行系と、起こす側が振った起動の鍵を返す。
/// `Err` は `areka_ghost::boot_with_origin` の失敗そのもの（分類した記録は起動の関数が残す）。
pub type BootRuntimeFn = fn(
    &mut World,
    RuntimeInputs,
    &CueSinkSources,
    Sender<KanadeNotice>,
    Option<&str>,
) -> Result<(areka_ghost::GhostRuntime, BootKey), GhostBootError>;

/// 統合結線の構築時（load-time）失敗を観測可能化する誤り型（log-first）。
///
/// 各段（mount／shell 読み込み＝一覧＋読取＋parse＋bake／balloon 組立）の失敗を
/// `#[from]` 変換で集約する。呼び手（`wire_runtime`／`classify_wiring_error`）が
/// `MountError::StartPointMissing` 系＝想定内 `warn!`・他＝`error!` に分類して `wired=false` を
/// 返し（`ghost_session::boot_ghost` は `LogSink` 1 本と `DiscardSink` 1 本のフォールバック boot へ倒し、
/// `ghost_session::boot_ghost_strict` は `Err` を返す）、本型はバリアントを観測可能にするのみ
/// （panic せず `Err` を返す）。
///
/// load-time バリアント: 構築入力の組立（`build_boot_assets`）が返す
/// `Mount`／`Decoder`／`ShellRead`／`ShellEmpty`／`Balloon` を集約する。
///
/// `#[from]` は変換元が `std::error::Error` を実装する型のみに用いる。
/// `areka_parsers::package::MountError` は `std::error::Error` 未実装のため
/// `#[from]`/`#[source]` にせず値保持し `Debug` 表示する（placement `PlacementError`
/// と同流儀）。
#[derive(Debug, thiserror::Error)]
pub enum BootWiringError {
    /// ゴーストのマウント解決（`areka_parsers::package::resolve_with_shell`）失敗。
    ///
    /// `MountError`（`StartPointMissing`／`ShellDirMissing` 等）は `std::error::Error`
    /// 未実装のため `#[from]` にせず値保持する（呼び手が variant 内容で warn/error 分類）。
    #[error("ゴーストのマウント解決に失敗: {0:?}")]
    Mount(areka_parsers::package::MountError),

    /// WIC デコーダ（COM）の生成失敗。呼び出しスレッドの COM 未初期化が主因。
    #[error("WIC デコーダの生成に失敗（COM 未初期化？）")]
    Decoder(#[source] windows_core::Error),

    /// shell の読み取り失敗（I/O）。`surfaces.txt`／`descript.txt` のほか、シェルの
    /// フォルダそのものの一覧に失敗した場合もここへ畳む（`path` はそのフォルダになる・
    /// 下の `From<ShellLoadError>`）。
    #[error("shell ファイルの読み取りに失敗: {path}")]
    ShellRead {
        /// 読み取れなかったファイルのパス。
        path: PathBuf,
        /// 元の I/O エラー。
        #[source]
        source: std::io::Error,
    },

    /// シェルに面が 1 つも無い——`surfaces.txt` が無いか面を定義せず、面の画像も無い
    /// （bake/表示対象なし）。
    #[error("シェルに面が 1 つも無い: {path}")]
    ShellEmpty {
        /// シェルのフォルダ（`surfaces.txt` が無い場合があるため、そのファイルではない）。
        path: PathBuf,
    },

    /// バルーン表示対象（`areka_emo_present::build_balloon_target`）の構築失敗。
    ///
    /// `BalloonLoadError` は `thiserror` 派生（`std::error::Error` 実装）ゆえ `#[from]` で畳む。
    #[error("バルーン表示対象の構築に失敗")]
    Balloon(#[from] areka_emo_present::BalloonLoadError),
}

/// シェル読み込みの権威の失敗を、起動結線の既存の枝へ写す（枝の追加 **0 件**）。
///
/// 対応は次のとおりで、失敗の真因のログは権威（`areka_emo_present::shell_target`）が
/// 既に `error!` で出している（ここでは出し直さない・log-first の二重記録を作らない）。
///
/// - [`ShellLoadError::List`]（シェルのフォルダの一覧が取れない）→ [`BootWiringError::ShellRead`]。
///   `path` はシェルのフォルダそのものになる（読めなかった対象がファイルではなくフォルダ）。
/// - [`ShellLoadError::Read`]（`surfaces.txt` が在るのに読めない）→ [`BootWiringError::ShellRead`]。
/// - [`ShellLoadError::Empty`]（シェルに面が 1 つも無い）→ [`BootWiringError::ShellEmpty`]。
///   `path` はシェルのフォルダのまま運ぶ。
impl From<ShellLoadError> for BootWiringError {
    fn from(error: ShellLoadError) -> Self {
        match error {
            ShellLoadError::List { path, source } | ShellLoadError::Read { path, source } => {
                BootWiringError::ShellRead { path, source }
            }
            ShellLoadError::Empty { path } => BootWiringError::ShellEmpty { path },
        }
    }
}

// ===========================================================================
// wire_runtime 統合結線 — 完成済みの各トラックを束ねる最後の一結線。
// ===========================================================================

/// `wire_runtime` の結果（`ghost_session` の結線ありの腕が `GhostSession` へ束ね、
/// 終了処理（`GhostSession::shutdown`）で消費する）。
///
/// - `ghost`: boot 成立時の [`areka_ghost::GhostRuntime`] と、その起動の鍵（不成立時は `None`）。
/// - `seriko`: seriko アクターの [`areka_actor::ActorHandle`]（不成立時は `None`）。
/// - `wired`: 実 sink 結線が成立したか（`false` の帰結は呼び手が決める: `boot_ghost` は `LogSink` 1 本と `DiscardSink` 1 本の
///   フォールバックへ倒し、`boot_ghost_strict` は `Err` を返す）。
/// - `loop_ticker`: SERIKO ループ ticker（[`spawn_loop_ticker`]）の停止端（不成立時 `None`）。
/// - `seriko_sink`: seriko の送り手の複製（不成立時 `None`・持ち主は `SeatGhost` だけ）。
/// - `sources`: 受け口の送出端の束（不成立時 `None`）。
pub struct RuntimeOutcome {
    /// boot 成立時の ghost ランタイムと、その起動の鍵（不成立時 `None`）。
    pub ghost: Option<(areka_ghost::GhostRuntime, BootKey)>,
    /// seriko アクターの join ハンドル（不成立時 `None`）。
    pub seriko: Option<areka_actor::ActorHandle>,
    /// 実 sink 結線が成立したか（`false` の帰結は呼び手が決める）。
    pub wired: bool,
    /// SERIKO ループ ticker（16ms 実時計・[`spawn_loop_ticker`]）の停止端。
    /// 終了処理（`GhostSession::shutdown`）が [`TickerMsg::Close`] を送って ticker を止める
    /// （不成立時は ticker を起こさないため `None`）。
    pub loop_ticker: Option<std::sync::mpsc::Sender<TickerMsg>>,
    /// seriko の送り手の複製（シェル・バルーンの差し替えを seriko へ頼む口・不成立時 `None`）。
    /// 持ち主は `SeatGhost` だけで、降ろす最初の段（loop ticker の停止）で落ちる——降ろした後も
    /// World に残る置き場（`RuntimeWiring` ほか）に持たせると、seriko の join が戻らない。
    pub seriko_sink: Option<SerikoSink>,
    /// 受け口の送出端の束（実行系を組み直すたびに複製して sink を組む・不成立時 `None`）。
    /// 持ち主は `GhostSession` で、降ろす最初の段で落とす。
    pub sources: Option<CueSinkSources>,
    /// 起動で読んだゴーストの合成の色空間（シェル・バルーンの切り替えはこの値で作り直す・不成立時は既定）。
    pub compose_mode: ComposeMode,
    /// 毎フレームの相の結線（不成立時 `None`）。席を据える所が席の識別子で席の表へ入れる。
    pub wiring: Option<RuntimeWiring>,
}

/// `wire_runtime` の入力の束（ゴーストごとに変わる値と、SHIORI の結線の差し替え口）。
///
/// `GhostBootOptions` には欄を足さず、`ghost_root`・`shiori`・`ticker`・`app_profile_dir` の
/// 値の出所をここへ移すだけである。本番は `Helper { helper_dir }`・`Real` 既定・
/// `Some(default_app_profile_dir())` を詰め、テストは偽の SHIORI（`Custom`）を差す。
/// `ShioriWiring::Custom` は複製できないので値渡しで受ける。
pub struct RuntimeInputs {
    /// ゴーストの根。
    pub ghost_root: PathBuf,
    /// バルーンの根。
    pub balloon_root: PathBuf,
    /// SHIORI の結線（本番 `Helper`・テスト `Custom`）。
    pub shiori: ShioriWiring,
    /// ticker の起動方式（本番 `Real`・テスト `Disabled`）。
    pub ticker: TickerMode,
    /// アプリのプロファイルの置き場（本番 `Some`・テスト `None`）。
    pub app_profile_dir: Option<PathBuf>,
    /// 起動の由来（ふつう・切替で来た・前回落ちた）。`areka_ghost::boot_with_origin` へ渡る
    /// （`GhostBootOptions` に欄を足さない）。
    pub boot_origin: BootOrigin,
    /// 合成シェルが借りる相手を探す根の並び（窓の大きさの測りと同じ値・`None` なら相手は見つからない）。
    pub roots: Option<areka_ghost::BasewareRoots>,
}

/// [`build_boot_assets_with_shell`] へ作者基準 DPI を供給する**唯一の呼び出し点**。
///
/// `build_boot_assets(.., shell_author_dpi, balloon_author_dpi)` は**隣接する 2 つの `u16`**
/// を取り、入れ替えてもコンパイルが通る——通ったまま「シェルだけバルーンの縮尺で描かれる」
/// 静かな誤表示になる（`frame::AuthorDpis` が attach 側で防ぐのと同じ罠が、こちらは
/// 構築側にある）。名前付きフィールドを持つ [`AuthorDpi`] から**この 1 箇所だけ**で
/// 位置引数へ落とし、その 1 箇所を檻に入れる（`wire_runtime` は生の `u16` を触らない）。
/// `shell` は起動のシェル（`None` は既定のシェル）。
#[allow(clippy::too_many_arguments)]
fn build_boot_assets_for(
    ghost_root: &Path,
    balloon_root: &Path,
    scopes: &[u32],
    author_dpi: AuthorDpi,
    shell: Option<&str>,
    locator: &dyn ShellLocator,
    default_surfaces: &DefaultSurfaces,
    compose_mode: ComposeMode,
) -> Result<BootAssets, BootWiringError> {
    build_boot_assets_with_shell(
        ghost_root,
        balloon_root,
        scopes,
        author_dpi.shell,
        author_dpi.balloon,
        shell,
        locator,
        default_surfaces,
        compose_mode,
    )
}

/// 分類して log-first 観測する。
///
/// 起動前の解決（`install::startup::resolve_boot`）が `ghost/master/descript.txt` の実在を確かめてから
/// 結線するので、`MountError::StartPointMissing` は解決後の消失（起動中の削除等）に限られ
/// `warn!` どまり。他（読取不能／bake／
/// balloon 失敗等）は真に予期しない失敗として `error!` で区別する（`areka-session` の `boot_config.rs` の
/// `is_benign_boot_error` と同じ分類方針）。boot 自体の
/// `GhostBootError` は別途 `areka-session` の `is_benign_boot_error` が分類する。
fn classify_wiring_error(err: &BootWiringError) {
    match err {
        BootWiringError::Mount(MountError::StartPointMissing { .. }) => {
            warn!(
                error = %err,
                "runtime: 構築入力の起点が見つかりません（実 sink 結線は不成立・帰結は呼び手が記録）"
            );
        }
        _ => {
            error!(
                error = %err,
                "runtime: 構築入力の組立に失敗（実 sink 結線は不成立・帰結は呼び手が記録）"
            );
        }
    }
}

/// `spawn_seriko` が返す [`SerikoSink`] が boot の型境界（`dola::cue::CueSink + Clone + Send +
/// 'static`）を満たすことをコンパイル時に固定する（upstream `areka-seriko` の `Clone`／`CueSink`
/// 契約の回帰檻）。
///
/// dispatcher は talk ごとに sink を clone する（構造的に `Clone` 必須）。upstream の契約が外れると
/// 本アサーションがコンパイルを止め、境界破れを早期検出する。
const _: fn() = || {
    fn assert_boot_surface_bounds<S: dola::cue::CueSink + Clone + Send + 'static>() {}
    assert_boot_surface_bounds::<SerikoSink>();
};

/// UI 基盤構築後・`run()` 前に呼ぶ統合結線（UI スレッド）。
///
/// seriko／sakura／emo-present／emo-text／actor＋dola のエンジンを束ねて「動くアプリ」にする最後の一結線。
/// `main.rs` 私有型（`ConfigInputs`）へは結合せず解決済みルートパスを受け取る。**新規機構は作らない**
/// ——構築入力の組立と各エンジンの結線＋二段の観測に徹する。
///
/// # 手順
/// 1. `build_boot_assets_for`（`scopes` は配置の準備が descript から導いた窓のスコープの集まり。作者基準 DPI は
///    引数 `author_dpi`＝placement の準備が読んだ値をそのまま搬送。シェルは引数 `shell`＝配置の準備が
///    決めた起動のシェルで、手順5 の起動へも同じ値を渡す）。`Err` は `classify_wiring_error`
///    （起点不在＝`warn!`・他＝`error!`）の上 `wired=false` を呼び手へ返す
///    （`ghost_session::boot_ghost` は `LogSink` 1 本と `DiscardSink` 1 本のフォールバック boot へ
///    倒し、`ghost_session::boot_ghost_strict` は `Err` を返す）。
/// 2. [`EmoPresenter::new`]／[`TextLayerRuntime::new`]（`Rc<RefCell<>>`）／[`spawn_emo_text`]
///    （UI スレッド前提）。
/// 3. [`TalkClock::new`]（`dola::now` 注入）。
/// 4. `areka_actor::retained_channel::<PresentCommand>()`／[`PresentBridge::new`]（差し替えの荷物の置き場を
///    `RuntimeWiring` と共有）／[`spawn_seriko`]（seriko は時計を持たず、刻み・合図・窓の知らせが運ぶ時刻で動く）。
///    **SurfaceResolver 突き合わせ**: `resolver`（非 Clone）は `spawn_seriko`
///    が値消費し、`static_binds`（Clone）は clone して seriko へ渡す。`RuntimeWiring` が保持する
///    `BootAssets` の `resolver` は attach で読まれないため無害なプレースホルダ（空 alias 表）で埋める。
/// 5. 受け口の送出端の束（`CueSinkSources`）を組み、実行系の側の起動（引数 `boot_runtime`＝[`BootRuntimeFn`]）
///    （束の複製から sink を組んで `areka_ghost::boot_with_origin`・成立後にだけ受信端を据える）を呼ぶ。
///    `shiori`／`ticker`／`app_profile_dir` は [`RuntimeInputs`] の値＝本番は `Helper`／`Real`。`Err` は
///    `areka-session` の `is_benign_boot_error` で分類（起点不在＝`warn!`・他＝`error!`）＋`wired=false`。停止通知の送出端は
///    引数 `kanade_stop`（起動ごとに呼び手が作った channel の送出端）をそのまま渡す（ここでは channel を
///    作らない・受信端は呼び手が席のセッションに持たせる）。
/// 6. [`RuntimeWiring`] を組み、shell 設定由来の重なりの基底を据えてから（`zorder_descript`＝
///    placement の準備が読んだ `seriko.zorder` の値）`RuntimeOutcome::wiring` で返す（席を据える所が
///    席の表 `GhostSeatMap<RuntimeWiring>` へ入れる・毎フレームの相の
///    `Update` への登録は [`register_frame_system`] が `ghost_session::register_systems` から
///    プロセスに 1 回行う・self-gating）。成立時
///    `info!`「wire 成立」マーカーを発火（実 fixture の smoke テストがこの存在を assert する）。
/// 7. `RuntimeOutcome{ ghost: Some, seriko: Some, wired: true }` を返す。
///
/// # 失敗（log-first・panic しない）
/// いずれの手順の失敗も `warn!`／`error!`＋`RuntimeOutcome{ ghost: None, seriko: None,
/// wired: false }` を呼び手へ返す（`ghost_session::boot_ghost` は `LogSink` 1 本と `DiscardSink` 1 本の boot へ倒し、
/// `ghost_session::boot_ghost_strict` は `Err` を返す）。boot の前に
/// 起こした seriko は、boot 失敗時 `surface_sink` drop で inbox 切断→worker 自然終了ゆえ handle を
/// drop（非 RAII・detach）して打ち切る（hang させない）。
#[allow(clippy::too_many_arguments)]
pub fn wire_runtime(
    world: &mut World,
    inputs: RuntimeInputs,
    scopes: &[u32],
    author_dpi: AuthorDpi,
    zorder_descript: Option<&str>,
    kanade_stop: Sender<KanadeNotice>,
    shell: Option<&str>,
    default_surfaces: &DefaultSurfaces,
    boot_runtime: BootRuntimeFn,
) -> RuntimeOutcome {
    /// 実 sink 結線が成立しなかった結果（`wired=false`・帰結は呼び手が決める: `boot_ghost` は `LogSink` 1 本と `DiscardSink` 1 本の
    /// boot へ倒し、`boot_ghost_strict` は `Err` を返す）。
    fn fallback() -> RuntimeOutcome {
        RuntimeOutcome {
            ghost: None,
            seriko: None,
            wired: false,
            loop_ticker: None,
            seriko_sink: None,
            sources: None,
            compose_mode: ComposeMode::default(),
            wiring: None,
        }
    }

    // 作者基準 DPI は placement の準備が **1 度だけ**読んだ値を
    // `main` から `ghost_session::boot_ghost` 経由で受け取る（採寸 k₀ と attach が同じ宣言を見る）。
    // 隣接 u16 2 引数への落とし込みは [`build_boot_assets_for`] 1 箇所に閉じる。
    // `shell` は配置の準備が決めた起動のシェル（`areka-session` の `ghost_session::BootShellChoices`）で、実行系の起動にも同じ値を渡す。
    let compose_mode = assets::read_ghost_compose_mode(&inputs.ghost_root);
    let assets = match build_boot_assets_for(
        &inputs.ghost_root,
        &inputs.balloon_root,
        scopes,
        author_dpi,
        shell,
        boot_locator(inputs.roots.clone()).as_ref(),
        default_surfaces,
        compose_mode,
    ) {
        Ok(assets) => assets,
        Err(err) => {
            classify_wiring_error(&err);
            return fallback();
        }
    };

    let presenter = EmoPresenter::new();
    let line_config = TextLayerConfig::default();
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(line_config)));
    let balloon_props = balloon_props::BalloonPropsTable::default();
    let (emo_text_sink, _emo_text_join) = spawn_emo_text(Rc::clone(&runtime));

    let clock_fn: Arc<dyn Fn() -> dola::TimePoint + Send + Sync> = Arc::new(dola::now);
    let clock = TalkClock::new(clock_fn);

    // SurfaceResolver の突き合わせ: resolver（非 Clone）は spawn_seriko が値消費し、
    // static_binds（Clone）は clone して seriko と RuntimeWiring の双方へ配る。RuntimeWiring 側
    // BootAssets の resolver は attach で読まれないため空 alias 表のプレースホルダで埋める
    // （実 resolver は seriko が保持）。
    let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
    // 差し替えの荷物の置き場: 1 つ作り、表示の橋渡しに
    // 持たせ、RuntimeWiring には弱い参照だけを渡す（置き場を強く持つのは橋渡しだけ＝seriko が倒れれば
    // 荷物の返信の送り手も消える。seriko の送り手は RuntimeWiring に持たせない）。
    let swap_slot = switch_assets::SwapSlot::default();
    let bridge = PresentBridge::new(tx).with_swap_slot(swap_slot.clone());
    // 受信端が窓の側にある 4 本の線（PresentBridge と同型の配線）: talk スレッドの受け口が送出端、
    // UI スレッドの RuntimeWiring が受信端を持つ。送出端は束（`CueSinkSources`）に載り、実行系を
    // 起こすたびに複製されて受け口になる（起動の関数［引数 `boot_runtime`］の側）。
    // - move: frame 相の drain が消費。
    // - 表示ライフサイクル: 会話の開始と、待機を含む占有区間の終端が台本の時刻で
    //   届き、タイムアウト計測の破棄と起点になる。
    // - 重なり: 解釈前のトークン列を運び、意味付けは
    //   台帳の状態を要するので取り出しの相（run_zorder_drain_phase）が行う。
    // - 常に手前: 読み分けた指令を運び、取り出しの相
    //   （run_window_state_phase）がゴーストの状態へ当てる。
    let (move_tx, move_rx) = std::sync::mpsc::channel::<PositionCue>();
    let (lifecycle_tx, lifecycle_rx) = std::sync::mpsc::channel::<TalkLifecycleSignal>();
    let (zorder_tx, zorder_rx) = std::sync::mpsc::channel::<ZOrderDirective>();
    let (window_state_tx, window_state_rx) =
        std::sync::mpsc::channel::<window_state_cue::WindowStateDirective>();
    let (scope_tx, scope_rx) = std::sync::mpsc::channel::<scope_cue::ScopeNamed>();
    let scope_generation = std::sync::Arc::<std::sync::atomic::AtomicU64>::default();
    let scope_tx =
        scope_cue::ScopeNamingTx::new(scope_tx, std::sync::Arc::clone(&scope_generation));
    let BootAssets {
        shells,
        balloons,
        resolver,
        static_binds,
        bind_resolver,
        loop_tables,
        shell_author_dpi,
        balloon_author_dpi,
        boxes,
        cursors,
        tooltips,
        naming_defaults,
        shell_source,
    } = assets;
    // SERIKO ループ構成: シェル／バルーンの 2 表は
    // `BootAssets.loop_tables`（`EmoWorld` スナップショットから `from_world` で構築）を
    // 値移送し、乱数は実 entropy から。seed は `std::hash::RandomState`（プロセスごとにランダム鍵で
    // 初期化される `BuildHasher`）から u64 を実現する（新規 crates.io 依存なし）。空書込みの
    // `finish()` はその hasher のランダム鍵由来値を返すため、実行ごとに異なる seed が得られる。
    let LoopTables {
        shell: shell_table,
        balloon: balloon_scope_tables,
    } = loop_tables;
    // バルーン表の転送: `LoopTables.balloon` は既に scope 別の写像（`build_balloon_assets_with_limits` の
    // 構築ループ内で単一導出済み）ゆえ、ここは scope キーをアクタ鍵語彙へ写す値移送だけを行う。
    let balloon_tables = actor_keyed_balloon_tables(balloon_scope_tables);
    // 選び（`alternative*`）の種は抽選とは別に引く。
    let (seed, pick_seed, wait_seed) = entropy_seeds();
    // 再現可能性の観測点: 本番 seed を info! に出力し、同一 seed で run を再現可能にする。
    info!(
        seed,
        pick_seed,
        wait_seed,
        "runtime: SERIKO ループ乱数 seed（抽選・選び・待ち／RandomState 由来・実 entropy・再現用）"
    );
    let loop_config = SerikoLoopConfig {
        shell_table,
        balloon_tables,
        rng: seeded_rng(seed),
        pick_rng: seeded_rng(pick_seed),
        wait_rng: seeded_rng(wait_seed),
        text_routing: boxes.text_routing(),
        naming_defaults,
    };
    // boot は S: dola::cue::CueSink + Clone を要求する。SerikoSink は upstream `areka-seriko` で
    // `CueSink` と `Clone` を実装しているので spawn_seriko の戻り値を直接 surface sink として束へ載せる。
    // `bind_resolver`（実名前解決表）を seriko の起動へ値渡しで配線する。bind cue（`\![bind]`）の
    // 着せ替え名解決はこの実表が担う。
    let (surface_sink, seriko_handle) = spawn_seriko(
        resolver,
        static_binds.clone(),
        bind_resolver.clone(),
        loop_config,
        bridge,
    );
    let wiring_assets = BootAssets {
        shells,
        balloons,
        // attach は resolver を一切読まないため無害なプレースホルダ。
        resolver: SurfaceResolver::new(BTreeMap::new()),
        static_binds,
        // 実 bind_resolver の写し: attach は ghost の読み直しで持ち越す着せ替えの名前を引くのにだけ使う
        // 名前の解決そのものは seriko の写しが担う。
        bind_resolver,
        // 実 loop_tables は loop_config へ移送済み（attach は loop_tables を読まない）ため空表プレースホルダ。
        loop_tables: LoopTables {
            shell: AnimationTable::empty(),
            balloon: BTreeMap::new(),
        },
        // 作者基準 DPI は搬送のみ（本相は値を解釈しない）。
        shell_author_dpi,
        balloon_author_dpi,
        // 箱の束は装着の相が文字の層へ渡す（seriko へ渡す箱の材料は上で組み済み）。
        boxes,
        // シェルのカーソルも装着の相が箱の束の隣で入れる。
        cursors,
        tooltips,
        // 名指しの既定は loop_config へ移送済み（attach は読まない）。
        naming_defaults: Default::default(),
        shell_source,
    };

    // loop ticker 用の tick 送出端: SerikoSink を 1 本 clone して保持する。全 clone は単一 seriko
    // inbox への送信端で配送意味は同一。boot 失敗時はこの clone が inbox を生かし続けない
    // よう明示 drop する（worker 自然終了・下記）。
    let tick_sink = surface_sink.clone();
    // セッションへ返す複製（シェル・バルーンの差し替えの口）。
    // 持ち主は `SeatGhost` だけで、降ろす最初の段で落ちる。boot 失敗時は下で tick_sink と一緒に落とす。
    let session_sink = surface_sink.clone();
    // 起動の最初の台本は装着より先に流れ得るので、起動のスコープの値を表へ、面の集まりを seriko へ、
    // 実行系を起こす前に入れる。`set_facts` は strict の判定まで装着の前から始めてしまうので呼ばない。
    frame::prefill_boot_props(&balloon_props, &wiring_assets.balloons, &line_config);
    surface_sink.send_balloon_faces(
        (wiring_assets.balloons.iter())
            .map(|b| (b.scope, b.emo_world.surface_ids().collect::<BTreeSet<_>>()))
            .filter(|(_, ids)| !ids.is_empty())
            .map(|(scope, ids)| (ActorKey::from(scope.to_string()), ids))
            .collect(),
    );
    // 受け口の送出端の束: 窓の側がここで 1 度組み、実行系を
    // 起こすたびに複製から sink を組む。
    let sources = CueSinkSources {
        surface: surface_sink,
        text: emo_text_sink,
        clock: clock.clone(),
        balloon_props: balloon_props.clone(),
        move_tx,
        lifecycle_tx,
        zorder_tx,
        window_state_tx,
        scope_tx,
    };

    // スコープを後から足すときの組み立ての材料（面の表の元を残さない合成の資産では据えない＝名指しは
    // 材料なしの失敗として記録される）。
    let scope_sources = wiring_assets
        .shell_source
        .clone()
        .map(|shell| frame::ScopeSources {
            ghost_root: inputs.ghost_root.clone(),
            shell,
            balloon_root: inputs.balloon_root.clone(),
            author_dpi,
            compose_mode,
            default_surfaces: default_surfaces.clone(),
        });

    // 実行系の側の起動（引数 `boot_runtime`）。sink の並び・boot の失敗の分類と記録・
    // 受信端が窓の側に無い線（readme・中断・ghost の切替・shell/balloon の切替・読み直し）の
    // 据え付けは向こうが持ち、Err のとき World は変わっていない。停止通知の送出端は引数
    // `kanade_stop`（起動ごとに呼び手が作った channel の送出端）をそのまま渡す（受信端は呼び手が
    // 席のセッションに持たせる）。これが在ることで、終了挨拶を再生し終えてから窓が閉じる。
    let Ok(ghost_runtime) = boot_runtime(world, inputs, &sources, kanade_stop, shell) else {
        // spawn 済み seriko の後始末: tick 用 clone（tick_sink）・セッションへ返す複製（session_sink）・
        // 束（sources）が inbox を生かし続けるため、ここで明示 drop する。全 Sender が消えると inbox
        // 切断→worker 自然終了する。ActorHandle は非 RAII（drop で detach）ゆえ join せず drop で
        // 打ち切る（万一 boot が dispatcher へ move 後に失敗しても hang しない）。
        drop(tick_sink);
        drop(session_sink);
        drop(sources);
        drop(seriko_handle);
        return fallback();
    };

    let mut wiring = RuntimeWiring::new(
        presenter,
        rx,
        move_rx,
        lifecycle_rx,
        zorder_rx,
        runtime,
        clock,
        wiring_assets,
    );
    wiring.swap_slot = std::sync::Arc::downgrade(&swap_slot);
    wiring.set_balloon_props(balloon_props, line_config);
    // shell 設定（`seriko.zorder`）由来の基底を、席の表へ載せる前に据える。ここはまだこの結線状態で走る
    // 最初の `Update` の手前であり、取り出しの相も 1 度も走っていない——ゆえに基底は**タグの実行を待たずに**
    // 最初の維持の巡から効く。解釈できない値は理由とともに記録され、グループを 1 本も
    // 載せずに起動が続く（この呼出は失敗を返さない）。
    wiring.seed_zorder_descript_base(zorder_descript);
    // 常に手前の指令の受信端も同じ所で渡す（状態は既定のオフから）。
    wiring.attach_window_state_rx(window_state_rx);
    if let Some(scope_sources) = scope_sources {
        wiring.install_scope_adds(scope_rx, scope_generation, scope_sources);
    }

    // SERIKO ループ ticker 起動: 既定の 16ms・時計 `dola::now`（`TalkClock` と同じ関数）で駆動し、各 Tick を tick_sink（SerikoSink クローン）経由で seriko
    // へ届ける。ghost の loop ticker は seriko を一切知らず、クロージャがその継ぎ目（依存方向: areka が
    // ghost の spawn_loop_ticker を seriko の SerikoSink へ結線・ghost→seriko 依存は張らない）。
    let (loop_ticker_stop, _loop_ticker_handle) = spawn_loop_ticker(
        LoopTickerConfig::default(),
        Box::new(move |tick: Tick| {
            tick_sink.send_tick(tick.now);
        }),
    );

    // wire 成立マーカー（実 fixture の smoke テストがこの info! の存在を assert する）。
    info!("runtime: 実 sink 結線が成立しました（wire 成立）");

    RuntimeOutcome {
        ghost: Some(ghost_runtime),
        seriko: Some(seriko_handle),
        wired: true,
        loop_ticker: Some(loop_ticker_stop),
        seriko_sink: Some(session_sink),
        sources: Some(sources),
        compose_mode,
        wiring: Some(wiring),
    }
}

/// 毎フレームの相（`frame_system`）を `Update` へ登録する（self-gating）。
///
/// 相の登録先は `Update`——上流の `Update` 鎖（表示構成の検知 → モニタ表の更新 → 依存する
/// 部品の無効化 → 文字送りの更新）の**最後の系より後**という 1 点だけを指定する。
/// 1 巡のスケジュールは
/// `Input → Update → PreLayout → Layout → PostLayout → UISetup → GraphicsSetup → Draw
///  → PreRenderSurface → RenderSurface → Composition → CommitComposition → FrameFinalize`
/// の順で回るので、相がここで挿した描画命令と配置は、同じ巡の伝播（`PostLayout`）・面の
/// 生成（`PreRenderSurface`）・描画（`RenderSurface`）が拾う。末尾の段に載せると絵の着地が
/// 次の巡へずれ、文字だけが 1 コマ先に出る。
/// 重なりの鎖の適用系（末尾の段）との前後は、`.before` ではなくこの相順そのものが
/// 担う（段をまたぐ順序指定は書けない）——`Update` は末尾の段より前なので、相が組んだ
/// 望む鎖は同じ巡のうちに適用系が読む。
/// 上流の鎖より後に置くのは、拡大率の相が読むモニタ表がその巡の最新であるため。
///
/// 層の間の知らせの取り出し（[`layer_notice_drain`]）も、相の前後の位置へ一緒に登録する。
pub fn register_frame_system(world: &mut World) {
    world
        .resource_mut::<Schedules>()
        .add_systems(Update, frame_system.after(update_typewriters));
    layer_notice_drain::register(world);
}

/// 実 entropy の種（`RandomState` はプロセスごとのランダム鍵で初期化され、作るたびに鍵が変わる）。
/// 空書込みの `finish()` はその鍵由来の値を返す（新規 crates.io 依存なし）。
fn entropy_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

/// 抽選の種・選び（`alternative*`）の種・待ちの種を別々に引く。
fn entropy_seeds() -> (u64, u64, u64) {
    (entropy_seed(), entropy_seed(), entropy_seed())
}
