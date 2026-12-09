//! emo-text-layer — 注入時刻駆動の観測用 example。
//!
//! emo2 fixture のバルーン枠（`balloons0.png`）2 窓（\0=sakura／\1=kero）を実表示し、
//! fixture スクリプト（`ghost/master/dic/boot.pasta` の起動朝挨拶）由来のハードコード
//! cue 列を **注入時刻駆動**（フレームの時刻 `TimePoint` を注入・実時間 sleep 不使用）
//! で流して、以下を **読み戻し（readback）述語**で自動判定し、最後に PASS/FAIL を 1 行出力する
//! （終了コード: PASS=0／FAIL=1）。
//!
//! 1. **typewriter 進行**: 可視ピクセル数の単調増加。
//! 2. **改行**: `NewLine` cue で行送り軸方向へインク範囲が拡大する。
//! 3. **あふれ→スクロール**: validrect あふれで先頭行が可視窓から消える
//!    （先頭バンドの行内インク範囲が縮む）ことを readback で確認。
//! 4. **全消去**: `Clear` cue でテキスト領域が全透明へ戻る。
//! 5. **複数 actor の振り分け**: \0/\1 が各自のバルーン（別 target・別供給面）へ
//!    独立に描画され、\0 側の更新・Clear が \1 側の供給面バイト列へ波及しない。
//!
//! # 使い方
//! ```text
//! cargo run -p areka-emo-text --example emo-text-layer               # 横書き（共有 fixture・既定 horizontal_tb）
//! cargo run -p areka-emo-text --example emo-text-layer -- --vertical # 縦書き（fixture 変種 emo2-vertical）
//! cargo run -p areka-emo-text --example emo-text-layer -- --hold     # 目視確認（自動クローズせず talk をループ・balloon 上ダブルクリックで終了）
//! ```
//! 既定ではシナリオが自動進行し（約 4.5 秒——最後のチェックポイントが talk 起点 3.8 秒）、
//! 完了すると窓を閉じて `PASS`／`FAIL` を出力して終了する。
//! `--hold` を付けると自動クローズせず talk をループ再生し、balloon 窓上での左ダブルクリックで終了する
//! （実機での目視確認用・`--vertical` と併用可）。`--hold` ではチェックポイントの確かめも
//! `PASS`／`FAIL` の出力も行わず、終了コードは判定に使わない（閉じれば 0）。ただし準備と装着の
//! 失敗は hold でも `FAIL (セットアップ失敗: …)` を出して終了コード 1 で終わり、watchdog の超過は
//! 窓を閉じずに `error!` を 1 回だけ残す。
//!
//! # fixture
//!
//! - **枠画像**: 共有 fixture（検体 emo2 の同梱バルーン `emo2-kakukaku`）。emo-present example と
//!   同じく窓口 `sample-ghost-kit` から得る。**共有 fixture は改変しない**。
//! - **balloon descript**: 通常起動は共有 fixture の `descript.txt`＋`balloons0s.txt`（2 層マージ）。
//!   `--vertical` は parse 入力だけを example ローカル変種 `examples/fixtures/emo2-vertical/`
//!   （`writing_mode,vertical_rl`＋有意な `wordwrappoint.y`・`balloons0s.txt` 上書き層）へ差し替える。
//!   縦書きでは折返しが縦書き用閾値（`wordwrappoint.y` 軸）・スクロールが横方向へ切り替わることを
//!   同じ述語群（軸読み替え）で観測する。
//!
//! # 自動判定を走らせるときの前提（k=1.0 への固定）
//!
//! readback 述語はどれも物理 1:1（合成スケール k=1.0）を前提にしている。k は
//! 「窓のモニタ DPI ÷ 作者基準 DPI（96）」で決まるので、**拡大縮小 200%（dpi=192）の
//! モニタでは k=2.0 になり、述語が前提を失って FAIL する**（実測）。
//! 高 DPI 機で自動判定を走らせるときは、プロセスを DPI 非対応にして dpi=96 を読ませる:
//!
//! ```text
//! # PowerShell
//! $env:__COMPAT_LAYER = "DPIUNAWARE"; cargo run -p areka-emo-text --example emo-text-layer
//! # sh
//! __COMPAT_LAYER=DPIUNAWARE cargo run -p areka-emo-text --example emo-text-layer
//! ```
//!
//! 起動ログの `scale_k` が 1.0 であることを必ず確かめる——1.0 でなければ判定結果は無効である。
//! （目視確認〔下記〕は逆に非 96 DPI で、`--hold` を付けて行う。）
//!
//! # 実 DPI（dpi≠96）の手動確認手順
//!
//! 起動時に各バルーン窓の実モニタ DPI と合成スケール k を `info!` でログする。
//! PASS/FAIL の自動判定は k≠1 では無効なので、**バルーン枠とテキストの整合は非 96 DPI 環境で
//! 実際に目視確認すること**（emo-present example の手順と同型）:
//!
//! 1. Windows「設定 → システム → ディスプレイ → 拡大縮小」で対象モニタのスケールを
//!    150%（dpi=144）または 200%（dpi=192）に設定する（あるいは既にそのスケールで
//!    動いているモニタへ窓を移動する）。
//! 2. 本 example を `--hold` 付きで起動し、ログの `実モニタ DPI` が非 96 であることを確認する。
//! 3. 観測する:
//!    - (a) バルーン枠が surface 原寸（物理 px・等倍）で描かれ、ぼやけ／膨張が無い。
//!    - (b) テキストが validrect 内（枠の内側余白）に収まり、枠画像とズレない。
//!    - (c) 窓が自分で閉じず talk がループし、balloon 上のダブルクリックで閉じる
//!      （自動の判定は飛ばすので PASS/FAIL は出ない）。
//! 4. 使用した DPI 値と (a)(b)(c) の結果を記録する。dpi=96 のみの確認は不十分である。
//!
//! 上流（emo-present/placement）は実モニタ DPI から k を供給している（200% で k=2.0）。

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;
#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    reason = "例ごとに使う名が違い、束縛を共有するため"
)]
#[path = "../tests/support/bindings.rs"]
mod bindings;

use bindings::{
    GetAsyncKeyState, GetCursorPos, IDWriteFactory2, POINT, VK_LBUTTON, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

use wintf::ecs::layout::HitTest;
use wintf::ecs::world::{PostLayout, PreRenderSurface, RenderSurface};
use wintf::ecs::{
    FrameFinalize, FrameTime, GraphicsCore, Point, SizeI, Window, WindowHandle, WindowPos,
    WindowStyle, WucGraphicsResource,
};
use wintf::{WinApp, WindowExStyleFlags, WindowStyleFlags};

use areka_actor::reply_channel;
use areka_emo_atlas::{AtlasTable, WicDecoderArm};
use areka_emo_compose::{BindSet, Composer, EmoWorld};
use areka_emo_present::{
    EmoPresenter, PresentCommand, PresentOutcome, TargetId, build_balloon_target,
};
use areka_emo_text::actor::{
    ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, present_frame, spawn_emo_text,
};
use areka_emo_text::draw::DWriteMetrics;
use areka_emo_text::layout::{GlyphMetrics, LayoutEngine, WrapPlan};
use areka_emo_text::sink::EmoTextSink;
use areka_emo_text::state::TextLayerConfig;
use areka_emo_text::viewbox_draw::DrawStats;
use areka_emo_text::writing::WritingMode;
use areka_parsers::balloon::{BalloonModel, parse_str};
use areka_parsers::charset::{DefaultEncoding, decode};
use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TalkCue, TimePoint, TimeSpan};
use areka_sakura::duration::text_playback_duration;

// `examples/` 直下に置くと Cargo が別のサンプルターゲットとして拾うため、サブディレクトリへ置いて
// パス属性で接続する（そのディレクトリに `main.rs` は作らない——別ターゲットになる）。
// 子は上の `use` 束縛を `use super::{…};` で引く。
#[path = "emo-text-layer/demo.rs"]
mod demo;
#[path = "emo-text-layer/drive.rs"]
mod drive;
#[path = "emo-text-layer/fixture.rs"]
mod fixture;
#[path = "emo-text-layer/scenario.rs"]
mod scenario;
#[path = "emo-text-layer/setup.rs"]
mod setup;
#[path = "emo-text-layer/verdict.rs"]
mod verdict;

// 子モジュールの項目もここで束ね直す（子同士は `use super::{…};` でこの束縛を引く）。
use self::demo::{Demo, actor0, actor1, build_and_spawn};
use self::drive::drive_demo_system;
use self::fixture::{LINE1, LINE2, LINE3, load_balloon_model, shared_balloon_dir};
use self::scenario::{GATE_KERO, GATE_SAKURA, T_CHECK, WATCHDOG, stage_cues};
use self::setup::{
    balloon_assets, balloon_model, balloon_size, create_balloon_window, decoder, gpu_ready,
    setup_abort, show_balloon,
};
use self::verdict::{
    Observations, Verdict, band_ink, block_extent, inline_extent_first_band, opaque_count,
};

// ---------------------------------------------------------------------------
// エントリポイント
// ---------------------------------------------------------------------------

fn main() -> windows_core::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let vertical = std::env::args().any(|a| a == "--vertical");
    let hold = std::env::args().any(|a| a == "--hold");

    let mgr = WinApp::new().inspect_err(|e| error!(error = %e, "WinApp の作成に失敗"))?;
    let world = mgr.world();

    world
        .borrow_mut()
        .world_mut()
        .insert_resource(Verdict::default());

    world.borrow().spawn(move |tx| async move {
        let _ = tx.send(Box::new(move |world: &mut World| {
            build_and_spawn(world, vertical, hold);
        }));
    });

    // 装着（GPU 資源到達で 1 回）とシナリオ駆動（毎フレーム・注入時刻）を担う排他 system。
    world
        .borrow_mut()
        .add_systems(FrameFinalize, drive_demo_system);

    println!();
    println!("areka emo-text-layer 観測 example");
    println!("================================================");
    println!(
        "  モード: {}（--vertical で縦書き fixture 変種へ切替）",
        if vertical {
            "縦書き vertical_rl"
        } else {
            "横書き horizontal_tb（既定）"
        }
    );
    if hold {
        println!("  シナリオ: typewriter 進行 → 改行 → あふれスクロール → Clear（ループ再生）");
        println!(
            "  モード: --hold（目視確認）— talk をループ再生し、balloon 上でダブルクリックすると終了"
        );
    } else {
        println!(
            "  シナリオ: typewriter 進行 → 改行 → あふれスクロール → Clear（自動・約 4.5 秒）"
        );
        println!(
            "  判定: readback 述語で自動判定し、最後に PASS/FAIL を 1 行出力（exit code 連動）"
        );
    }
    println!();

    mgr.run()
        .inspect_err(|e| error!(error = %e, "メッセージループが失敗で終わった"))?;

    // --hold は目視用: 判定も PASS/FAIL の出力もせず、閉じたら 0 で終わる。
    if hold {
        return Ok(());
    }

    let verdict = world.borrow_mut().world_mut().remove_resource::<Verdict>();
    match verdict {
        Some(v) if v.done && v.failures.is_empty() => {
            println!("[emo-text-layer] PASS ({} checks)", v.checks);
            Ok(())
        }
        Some(v) => {
            if !v.done {
                error!(checks = v.checks, "emo-text-layer: シナリオ完了前に終了");
                println!(
                    "[emo-text-layer] FAIL (シナリオ完了前に終了・{} checks 通過)",
                    v.checks
                );
            } else {
                println!(
                    "[emo-text-layer] FAIL ({} failures / {} checks)",
                    v.failures.len(),
                    v.checks
                );
            }
            for f in &v.failures {
                println!("  - FAIL: {f}");
            }
            std::process::exit(1);
        }
        None => {
            error!("emo-text-layer: 判定リソース不在");
            println!("[emo-text-layer] FAIL (判定リソース不在)");
            std::process::exit(1);
        }
    }
}
