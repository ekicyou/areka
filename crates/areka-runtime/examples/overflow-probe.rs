//! はみ出しの余白の実機の確かめ（emo2 のシェルを窓に出し、余白と後から当てる値をその場で替える）
//!
//! 公開の口だけで組む。台本・設定・MCP の入口は足さない。窓は手前に留まるが、始まるときに前面もキー入力も取らない。
//!
//! # 使い方
//!
//! ```text
//! cargo run --release -p areka-runtime --example overflow-probe
//! cargo run --release -p areka-runtime --example overflow-probe -- --script "move:300,300;margin:0,30,0,0;shift:0,-96;wait:3000"
//! ```
//!
//! キー（窓の絵を 1 度クリックしてから）:
//!
//! | キー | 動き |
//! |---|---|
//! | `1` `2` `3` `4` | 左・上・右・下の余白を 0 → 30 → 100 → 0 と替える（原寸 px） |
//! | `0` | 余白を 4 辺とも 0 にする |
//! | `M` | 余白を 4 辺とも上限まで広げる |
//! | `J` | 絵を上へ 96 px 跳ねさせる・戻す |
//! | 矢印 | 窓を 40 px 動かす（絵をつかんで動かしてもよい） |
//! | `Esc` | 終わる |
//!
//! 台本の段は `;` で区切る。最後の段の後で自分から終わる。
//!
//! | 段 | 動き |
//! |---|---|
//! | `margin:左,上,右,下`・`margin:max` | 余白（原寸 px） |
//! | `shift:X,Y` | 絵を原寸で右へ X・下へ Y ずらす（`0,0` で戻す） |
//! | `move:X,Y` | 立つ矩形の左上（画面の物理 px） |
//! | `scale:N` | 表示の倍率に掛ける百分率（200% の画面で `scale:50` なら原寸） |
//! | `loop:相手,相手,…` | 相手の全部を 4 秒の周期で動かし続ける（別の `loop` で相手を替え、`shift` で止まる） |
//! | `fps:N` | `loop` の値を当てる間隔を 1 秒に N 回にする（1〜1000。無ければ画面の更新ごと） |
//! | `wait:ms` | 次の段まで待つ |
//!
//! `wait` までの段は同じフレームで当てる。`loop` の動きは `wait` の間も続く。
//!
//! `loop` の相手は 3 種類で、番号の相手が 2 つ以上在れば根のサーフェスに近い方を選ぶ。描いていなければ終わる。
//!
//! | 相手 | 動き |
//! |---|---|
//! | `surface` | サーフェス自身が縦に縮んで戻る |
//! | `element番号` | element が上下に揺れる |
//! | `animation番号` | アニメーションのまとまりが左右に傾く |
//!
//! # 記録
//!
//! 標準出力に、時刻つきで出す。`overflow-probe: margin`（渡した値・使う値・物理の幅・替えた元）、
//! `overflow-probe: window`（OS の矩形・立つ矩形・倍率・モニタ・白の倍率のどれかが変わるたびに 1 行）、
//! `overflow-probe: loop`（およそ 1 秒ごとに、その間に値を当てて描き直した回数）、
//! `overflow-probe: press` と `overflow-probe: drop`（この窓が受けたクリックとファイル）。
//! フレームの間に行って戻った倍率と色は `RUST_LOG=info,wintf::transition=debug` と
//! `wintf::ecs::graphics::systems::surface_tone=debug` の行で見る。

use std::time::Duration;

use bevy_ecs::prelude::*;
use tracing_subscriber::EnvFilter;
use windows_core::Result;

use areka_placement::spawn::register_ghost_windows_click_through;
use wintf::ecs::{FrameFinalize, Update};
use wintf::*;

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms
)]
#[path = "../tests/support/bindings.rs"]
mod bindings;

#[path = "overflow-probe/drive.rs"]
mod drive;
#[path = "overflow-probe/motion.rs"]
mod motion;
#[path = "overflow-probe/script.rs"]
mod script;
#[path = "overflow-probe/setup.rs"]
mod setup;

use self::script::Step;

/// 台本の待ちの合計にこれだけ足しても終わらなければ、窓を閉じて終わる。
const SCRIPT_GRACE: Duration = Duration::from_secs(30);

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let steps = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => None,
        ["--script", text] => match script::parse(text) {
            Ok(steps) => Some(steps),
            Err(e) => {
                eprintln!("overflow-probe: {e}");
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("usage: overflow-probe [--script \"<step>;<step>;...\"]");
            std::process::exit(2);
        }
    };

    let mgr = WinApp::new()?;
    let world = mgr.world();
    if let Some(steps) = &steps {
        close_when_overdue(&mgr, steps);
    }
    world.borrow().spawn(|tx| async move {
        let command = Box::new(move |world: &mut World| setup::build(world, steps));
        if tx.send(command).is_err() {
            tracing::error!("overflow-probe: 起動の準備を UI へ送れない");
        }
    });
    world
        .borrow_mut()
        .add_systems(FrameFinalize, register_ghost_windows_click_through);
    world.borrow_mut().add_systems(Update, drive::drive);
    mgr.run()
}

/// 描画の用意が整わないなどで台本が進まないときも、必ず終わらせる。
fn close_when_overdue(app: &WinApp, steps: &[Step]) {
    let waits = steps.iter().map(|s| match s {
        Step::Wait(d) => *d,
        _ => Duration::ZERO,
    });
    let limit = waits.sum::<Duration>() + SCRIPT_GRACE;
    let world = std::rc::Rc::downgrade(&app.world());
    wintf::executor::spawn_local(async move {
        async_io::Timer::after(limit).await;
        if let Some(world) = world.upgrade() {
            tracing::error!(
                ?limit,
                "overflow-probe: 台本が時間の内に終わらない — 閉じる"
            );
            setup::close(world.borrow_mut().world_mut());
        }
    });
}
