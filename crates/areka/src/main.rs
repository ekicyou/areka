#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! areka 本番アプリ骨格
//!
//! 起動と終了の中身は `areka-session` にあり、`main` は次の順につなぐ「アプリ起動の器」に徹する。
//! 座標・配置は `areka-placement` が持ち、骨格自身は座標を一切持たない。
//! - 中継の引数（`--mcp-bridge`）が在れば、中継だけを動かして終わる
//! - ログ初期化（`RUST_LOG` が使えなければ info）・パニックハンドラ・起動オプションの読み取り
//! - MSIX 版かの判定と、利用者ごとの置き場が使えるかの確かめ。使えなければ告知して終了コード 1
//! - 起動前の解決（根 → ゴースト → バルーン → 構成入力）と書けるかの確かめ。決まらなければ告知して終了コード 1
//! - UI ランタイム起動（`WinApp::with_exit_policy(ExitPolicy::Explicit)`・失敗は `error!` に残す）
//! - 系の登録（`BODY_SYSTEMS` で本体だけの系を渡す）と起動の文脈の据え付け
//! - 起動窓シーム（`ghost_session::prepare_ghost_windows`・`commit_ghost_windows`）と最初のゴーストの起動（`ghost_session::boot_ghost`）。
//!   窓を開けない・起動中の印を書けないときは告知して終了コード 1。実 sink の結線が成立しなければ
//!   `LogSink` へ倒れて続ける
//! - WinUI3 の部品の土台（`reactor::install`）を起こす。待たずに次へ進み、使えなくても記録だけで続ける
//! - `main` 自身が所有するメッセージループ（`app.run()`）。戻るのは `app_exit::quit_app` の終了の指示のとき
//! - `run()` 復帰後の後始末（`finish_after_run`）: 降ろす（loop ticker → 終了統括 → seriko join）→ 起動中の印の始末
//!   → 書いている最中の背景の仕事を待つ → WinUI3 の部品の土台（reactor のスレッド）を止める（上限 3 秒・
//!   答えは終了コードに混ぜない）→ 告知 → CPU 報告の最後の 1 枚。終了コードは最後に決める

use bevy_ecs::prelude::*;
use windows_core::Result;
use wintf::*;

#[cfg(test)]
#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

/// 配置の crate は本体を使えないので、配置と本体のほかの部分をまたぐテストと判定器はここに置く。
#[cfg(test)]
mod placement_tests;
/// `areka-runtime` は本体を使えないので、本体の部品も使う runtime のテストはここに置く。
#[cfg(test)]
mod runtime_tests;
/// 本体のテストへ emo2 検体を配る入口（crate ごとに 1 つ）。
#[cfg(test)]
mod sample_test_support;
/// 集めた層は本体を使えないので、本体の部品も使う session のテストはここに置く。
#[cfg(test)]
mod session_tests;

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;

/// 生の値から Win32 の取っ手を組む（この crate で取っ手を組み直すのはここだけ）。
fn handle_from_raw<T>(raw: *mut std::ffi::c_void) -> *mut T {
    raw as *mut T
}

/// tick の門を起動時に入れる口と、それを上書きする読み口（`AREKA_TICK_GATE=1|0`）。
mod tick_gate_config;

mod markdown;
mod mcp;
mod menu;
mod settings;
mod write_queue;

/// ほかのアプリの通知を拾ってゴーストへ届ける。
mod os_notification;

/// 乗算済み BGRA → 透過 PNG（MCP とオフラインの書き出しが共有）。
mod png_image;
/// WinUI3 の部品の土台（`areka-reactor`）を本体につなぐ窓口。
mod reactor;

/// アクタースレッドの役割名の宣言。
/// `areka-actor` のスレッド開始フックを導入し、生成されるアクタースレッド 1 本ごとに
/// 役割名を宣言して wintf のスレッド名簿へ登録する。
mod thread_roles;

/// スレッド別・プロセス全体の CPU 報告器。
/// target `areka::perf` が点いているときだけ報告スレッドを起こし、名簿を舐めた
/// `perf(thread)` 行と `perf(process)` 行を周期＋終了直前に出す。消灯時は費用 0。
mod perf_thread_report;

/// `.nar` を入れる手続き。
mod install;

/// ゴースト・シェル・バルーンのネットワーク更新。
mod update;

mod file_drop;
mod key_press;
mod taskbar_button;

/// 台本のインストール・更新の要求を席ごとに受ける器。
mod seat_cues;

/// 変わった最上位のシェルを使っている席の記録。
mod shared_shell_users;

/// ベースウェアの根の並びの決め方。
mod roots;

/// 起動オプションの読み方。
mod cli;

/// オフラインの書き出し（`--offline-dump`）。
mod offline_dump;
mod panic_report;

/// 起動の引数の 2 体目以降を、1 体目の起動の直後に起こす。
mod seat_extra_boot;

/// スコープごとに既定の着せ替えと名前が分かれる検体（試験専用・画面と書き出しの試験が共有）。
#[cfg(test)]
mod scope_bind_fixture_test_support;

// ---------------------------------------------------------------------------
// Entry Point
// ---------------------------------------------------------------------------

fn main() -> Result<()> {
    use areka_session::{
        alert,
        boot_config::{self, default_app_profile_dir, default_helper_dir},
        boot_request, exit_wait, ghost_session, log_file, log_history, package, readonly,
        session_mark::{Teardown, settle_session_mark},
        write_failure,
    };
    // 中継は標準出力とファイルに記録を出さないので、panic の受け手と記録の用意より前に分かれる。
    if let Some(request) = cli::bridge::request() {
        return cli::bridge::run(&request);
    }
    panic_report::install();

    // RUST_LOG が未設定・非UTF-8・不正な構文なら "info" へフォールバックする（panic 経路なし）。
    log_history::init();
    // MSIX 版かをここで 1 度だけ判定して記録する（以後の読み手は覚えた値を使う）。
    package::run();

    // 起動オプションを 1 度だけ読む（記録はここで出る）。`--help` は起動の解決・書けるかの確かめ・
    // MCP・アプリの窓のどれよりも前に説明書を開いて戻る（開けなければ 0 でない終了）。
    let opts = cli::read();
    if opts.help {
        return cli::help::run();
    }
    // `--offline-dump` は書き出しだけ走らせ、その終了コードで終える（役目の登録・起動の解決・MCP・窓より前）。
    if let Some(req) = &opts.offline {
        log_file::discard();
        std::process::exit(offline_dump::run(req));
    }
    // 起動の依頼の持ち物（`--install` と exe の隣の initial_install.nar）は早い戻りの後に作る。
    let mut startup_install = install::startup::StartupInstall::new(opts.install);
    // 読み取りだけかを 1 度だけ立てる（置き場の形と受け口が決まる前）。
    readonly::engage(opts.readonly);
    // 置き場を使う最初の処理（ログのファイル）より前に確かめる。使えないときに隣の置き場へ書かないため。
    write_failure::check_user_root().map_err(write_failure::stop_boot)?;
    log_file::start();
    if opts.modules == boot_request::ModulePolicy::Skip {
        tracing::info!(
            event = "shiori_skipped",
            "[main] --option dontloadmodule により、SHIORI を読まずに起動する"
        );
    }

    // アクタースレッドの役割宣言フックを導入する。以後 `spawn_actor` で起きるスレッドは走り始めに
    // 自分の役割名を宣言して wintf のスレッド名簿へ載る。**すべての結線より前**に置くのは、
    // これより前に起きたスレッドが名簿から漏れるため。
    thread_roles::install();
    // 背景のエンジンが届けた答えを、刻みを省いている間でも次の刻みで汲む。
    tick_gate_config::install_delivery_wake();

    // スレッド別 CPU の報告器。点灯の判定はここで 1 度だけ行い、`RUST_LOG` に `areka::perf=debug` が
    // 無ければ報告スレッドを起こさない（既定運転の費用 0）。取っ手は終了直前まで持ち回り、最後の 1 枚を出す。
    let perf_report = perf_thread_report::start();

    // 起動前の解決（`WinApp` 構築の前）: 根 → ゴースト → バルーン → 構成入力。決まらなければ告知して
    // 終了コード 1 で終える（`warn!` で起動を続ける経路は作らない）。決まった経路とフォルダは boot の
    // 分岐まで持ち越す（boot 成功直後の記憶の書き込みに使う）。4 つ目は起動中の印の値＝前回きれいに
    // 終わらなかったゴーストの名前（読むだけで消さない）で、初回の起動の由来になる。
    let (cfg, ghost_decision, balloon_decision, halted, resolved_roots, restore) =
        match install::startup::resolve_boot(&opts.boot, &mut startup_install) {
            Ok(resolved) => resolved,
            Err(scene) => {
                alert::raise(&scene, alert::suppressed());
                return Err(windows_core::Error::from_hresult(bindings::E_FAIL));
            }
        };
    // 書けるかの確かめ（argv の起動も同じ道・写しの後の置き場を見る）。
    write_failure::check_boot(readonly::is_on(), &cfg, &default_app_profile_dir())
        .map_err(write_failure::stop_boot)?;

    // MCP の待受。畳むのは取っ手の `Drop` で、`down?` の早い戻りを含む `main` のどの出口でも閉じる。
    // `app` より先に宣言する＝`app` の後に落ちる。待受の失敗は `error!` に残すだけで終了コードには
    // 響かない。待受の候補は `--sstp-listen` の指定で決まる。登録表の受け口は `register_systems` の
    // 後で World へ置く。3 つ目は help の Claude Desktop の設定例に載せる中継の場所＝起動した exe の
    // 本当の場所の隣（補助 exe と同じ決まり。場所が取れなければ「なし」）。MSIX 版では起動用の別名。
    let (mcp_tools, mcp_inbox) = areka_mcp::tools::all_entrances(areka_mcp::tools::REPLY_WAIT);
    let _mcp = cli::listen::start_mcp(
        &opts.listen,
        mcp_tools,
        cli::listen::bridge_command(
            package::is_msix(),
            boot_config::exe_location().as_deref(),
            std::env::var_os("LOCALAPPDATA").as_deref(),
        ),
    );

    // 実行ファイル隣接の 32bit SHIORI helper パスを一度だけ解決する。実 sink 結線経路と `LogSink`
    // フォールバック boot 経路の双方が使う。
    let helper_dir = default_helper_dir();

    // UI ランタイム起動（COM/DPI 初期化・World 生成・終了の受け口 `AppExit` の据え付け）。実 sink 結線
    // （`wire_runtime`）は UI 基盤の後なので、`WinApp` 構築はすべての boot より前に置く。
    // `Explicit`: 窓 0 では終了せず、`quit_app` の終了の指示でだけ `run()` が戻る。
    let app = WinApp::with_exit_policy(ExitPolicy::Explicit).inspect_err(|e| {
        tracing::error!(event = "winapp_init_failed", error = %e, "[main] UI の基盤を初期化できませんでした")
    })?;

    // 系の登録（プロセスに 1 回・ここ 1 か所）。kanade の知らせの channel は起動ごとに作られ、受信端は席が持つ。
    ghost_session::register_systems(app.world().borrow_mut().world_mut(), BODY_SYSTEMS);
    mcp::install(app.world().borrow_mut().world_mut(), mcp_inbox);
    roots::install(app.world().borrow_mut().world_mut());
    readonly::install(app.world().borrow_mut().world_mut());
    package::install(app.world().borrow_mut().world_mut());
    install::startup::install(app.world().borrow_mut().world_mut(), startup_install);
    taskbar_button::install(app.world().borrow_mut().world_mut());

    // 起動の文脈と起動入力の作り口（本番版）を据える（切替と右クリックメニューの「ゴースト」枠が読む）。
    install_boot_context(
        app.world().borrow_mut().world_mut(),
        areka_interface::boot_context::BootContext {
            roots: resolved_roots.roots,
            roots_origin: resolved_roots.origin,
            app_profile_dir: default_app_profile_dir(),
            helper_dir,
            // argv で始まったプロセスか（ここで 1 度だけ決め、以後変えない）。
            argv_session: ghost_decision.route == areka_interface::seat_current::GhostRoute::Argv,
            startup: areka_interface::seat_current::CurrentGhost {
                cfg: cfg.clone(),
                ghost: ghost_decision.clone(),
                balloon: balloon_decision.clone(),
            },
        },
        opts.modules,
    );
    app.world()
        .borrow_mut()
        .world_mut()
        .insert_non_send(ecs::window::OtherWindows::win32());
    // 最初の絵を読み込む前に、覚えた動く絵の上限を据える。
    settings::load_at_boot(&default_app_profile_dir());
    os_notification::install(app.world().borrow_mut().world_mut());

    // tick の門を入れる（`AREKA_TICK_GATE=1|0` が A/B と安全弁として上書きする）。
    tick_gate_config::apply(&mut app.world().borrow_mut());

    // 起動窓シーム: ゴースト定義から本物のゴースト窓（キャラ窓＋バルーン窓）を配置・生成する。
    // 準備が通らなければ（モニタ 0 台・起動中の削除等）「起動窓を開けない」を告知して終了コード 1 で
    // 終える（窓 0 で居座る経路は作らない。配置の失敗と作業プールの欠落は同じ告知）。窓の閉包は窓に
    // 席の印を付けるので、投函は起動の席が決まった後に行う。準備の descript は配置準備が
    // **1 度だけ**読んだ descript 由来の値で、作者基準 DPI は採寸の k₀ と直下の `wire_runtime`
    // （→`attach_target`）の双方へ渡る＝採寸と表示が別々の宣言を見る食い違いを排除する。shell の
    // `seriko.zorder` も同じ搬送に乗せ、重なりの基底の出所を配置と同じ 1 度の読取に揃える。
    let prepared = ghost_session::prepare_ghost_windows(app.world().borrow_mut().world_mut(), &cfg);
    let prepared = match prepared {
        Ok(prepared) => prepared,
        Err(err) => {
            alert::raise(
                &alert::AlertScene::StartupWindow {
                    reason: err.to_string(),
                },
                alert::suppressed(),
            );
            return Err(windows_core::Error::from_hresult(bindings::E_FAIL));
        }
    };

    areka_session::smoke_exit::arm(&app);

    // ゴーストごとの結線（`ghost_session::boot_ghost`）: 実 sink 結線を試み、成立しなければ `LogSink` 1 本と `DiscardSink` 1 本の
    // fallback へ倒す。3 ハンドル（ゴースト実行系・seriko・loop ticker）は `GhostSession` に束ねて起動の席
    // （`GhostSeats`）へ入れる（切替が入れ替え、`run()` の後にここへ取り出して降ろす）。印の値が在れば
    // 由来は「前回落ちた」。起こす前に起動中の印を書く（argv で始まったプロセスは書かない）。
    let seat = boot_first_ghost(
        app.world().borrow_mut().world_mut(),
        &cfg,
        first_boot_origin(halted),
        &prepared.descript,
        &ghost_decision,
        &balloon_decision,
    )
    .map_err(write_failure::stop_boot)?;
    ghost_session::commit_ghost_windows(app.world().borrow_mut().world_mut(), prepared, seat);
    seat_extra_boot::boot_restored(app.world().borrow_mut().world_mut(), &restore);
    seat_extra_boot::boot_extras(app.world().borrow_mut().world_mut(), &opts.extra_ghosts);
    // 起こすのを待たずにループへ進む（起動の上限は汲む系が見る）。
    reactor::install(app.world().borrow_mut().world_mut());

    // `main` 所有のブロッキングメッセージループ。窓が 0 になっても戻らず、`app_exit::quit_app` の
    // 終了の指示で `run()` が戻る。失敗でも後始末は通すので `?` で抜けない。
    let run = app.run();
    taskbar_button::note_after_run(app.world().borrow_mut().world_mut());
    // 溜まった要求を即座に "shutting down" で返すため、`begin_close` より前に外す。
    mcp::close(app.world().borrow_mut().world_mut());
    let run_ok = run.is_ok();
    // 終了を始める: 背景の仕事の門を閉じ、待っている依頼を捨てる。書いている最中の仕事は、降ろして
    // 印の始末を済ませた後・告知の前に、ここから数えて上限まで待つ。
    let exit_budget = areka_kanade::WaitBudget {
        started: std::time::Instant::now(),
        limit: exit_wait::EXIT_WAIT_LIMIT,
    };
    let closing = exit_wait::begin_close(app.world().borrow_mut().world_mut());
    // 背景で降ろし中の席を同じ上限で待つ（OS のセッションの終了で済んでいれば待つ席は無い）。
    let reap_failed = areka_session::seat_closing::wait_reaping(
        app.world().borrow_mut().world_mut(),
        exit_budget,
    );

    // 置き場の単位を取り出し、最初に終了を指示した出所から告知の場面と印の判定の材料を組む。窓は
    // `quit_app` が閉じ、残りは `run()` が壊してから戻るので、告知の背後に窓は無い。ゴースト名は
    // 降ろす前にここで読む。
    let AfterRun {
        seats,
        scene,
        mark,
        mut roster,
        fault,
    } = after_run(app.world().borrow_mut().world_mut());
    // 降ろす途中の書き込みの失敗の受け手（OS のセッションの終了で処理済みなら `None`）。
    let late = write_failure::take_receiver(app.world().borrow_mut().world_mut());
    // 閉包は World を握らないので、席と同じく先に取り出す（OS のセッションの終了で止めてあれば止める相手は無い）。
    let reactor_desk = app
        .world()
        .borrow_mut()
        .world_mut()
        .remove_non_send::<reactor::ReactorDesk>();

    // 後始末（降ろす → 印の始末 → 書いている最中の仕事を待つ → 土台を止める → 告知 → 降ろした結果 → ④）を成否によらず 1 回通し、終了コードは最後に
    // 決める。告知は降ろした後。① で loop ticker は止まっており、降ろす結果は告知の後で返すので ②③ が
    // 失敗しても告知は出る。利用者が閉じたらそのまま進む。
    finish_after_run(run, fault, move || {
        // 全部の席を降ろす（席ごとに ① loop ticker Close → ② ghost.shutdown → ③ seriko join）。終了理由は
        // 全窓 close funnel＝ユーザ操作起点。席が空なのは切替の途中の致命か、OS のセッションの終了で降ろし済み
        // （`session_end`）のとき。成否は全部の席の論理積。
        let down = if seats.is_empty() {
            tracing::info!(
                event = "ghost_slot_empty",
                "[main] 置き場が空（切替の途中の致命か、OS のセッションの終了で降ろし済み）——降ろすゴーストは無い"
            );
            None
        } else {
            Some(areka_session::ghost_seats_shutdown::shutdown_all_seats(
                seats,
                areka_kanade::CloseReason::User { scope: 0 },
                None,
            ))
        };

        // 起動中の印の始末: 降ろして記憶の書き出しが済んだ後に、アプリ全体の判定と席ごとの結果で
        // 消すか残すかを名簿へ渡す。
        let clear_failed = mark.as_ref().and_then(|mark| {
            settle_session_mark(
                mark,
                &Teardown {
                    run_ok,
                    unclean: down
                        .as_ref()
                        .map(areka_session::ghost_seats_shutdown::SeatsDown::unclean)
                        .unwrap_or_default(),
                },
                roster.as_mut(),
            )
            .1
        });
        let down = down.map_or(Ok(()), |down| down.result);

        // 書いている最中の背景の仕事を待つ（印の始末の後＝待つ間に終わらされても印は済んでいる）。
        closing.wait(exit_budget);

        if let Some(mut desk) = reactor_desk {
            desk.stop(areka_kanade::WaitBudget {
                started: std::time::Instant::now(),
                limit: reactor::STOP_LIMIT,
            });
        }

        // 告知を 1 つだけ選ぶ（出所の場面 → 印を消せない → 降ろす途中の失敗・抑止なら記録だけ）。
        let told = write_failure::tell_at_close(
            scene,
            clear_failed.or(reap_failed),
            late,
            alert::suppressed(),
        );
        down?;

        // ④ スレッド別 CPU の最後のスナップショット。終了直前に 1 枚出してから報告スレッドを畳む。
        // ②③ の失敗で早く戻る経路では最後の 1 枚が出ない（周期のスナップショットまでが残る）。
        // 消灯時は `None` で何もしない。
        if let Some(handle) = perf_report {
            handle.stop_and_report_final();
        }

        told
    })
}

/// 本体だけのモジュールの系の登録（`register_systems` へ渡す）。
pub(crate) const BODY_SYSTEMS: areka_session::body_systems::BodySystems =
    areka_session::body_systems::BodySystems {
        menu_poll: menu::register_menu_poll,
        after_input: register_body_after_input,
        after_char_pointer: menu::attach_release_handlers,
        after_balloon_pointer: attach_body_receivers,
        after_runtime_wired: wire_body_after_runtime,
        bind_seat: bind_body_seat,
        forget_seat: forget_body_seat,
        on_switch_end: update::desk::on_switch_end,
        on_steady: tell_desks_steady,
        overwrite_between: install::desk::run_overwrite_between,
        update_busy: update::desk::is_busy,
        install_busy: install::desk::is_busy,
        cue_sinks: seat_cues::cue_sinks,
        stop_reactor: reactor::stop,
        open_readme: menu::readme_window::show_readme,
        open_settings: settings::open_from_script,
    };

fn register_body_after_input(world: &mut World) {
    seat_cues::register(world);
    install::register(world);
    update::register(world);
    mcp::register(world);
    reactor::register(world);
    menu::readme_window::register(world);
    settings::register(world);
}

fn bind_body_seat(world: &mut World, seat: areka_placement::seat::GhostSeatId) {
    menu::bind_pending_menu(world, seat);
    seat_cues::bind_pending(world, seat);
}

fn forget_body_seat(world: &mut World, seat: areka_placement::seat::GhostSeatId) {
    menu::forget_seat_menu(world, seat);
    seat_cues::forget(world, seat);
}

fn attach_body_receivers(world: &mut World, seat: areka_placement::seat::GhostSeatId) {
    // 投げ込みの受け手をゴースト窓（キャラ窓・バルーン窓）へ差す。起こし直しもこの閉包を通るので、
    // 回数によらず新しい窓に差さる。
    file_drop::attach_file_drop_receivers(world, seat);
    // 位置初期化の近道の受け手も同じ窓へ差す。
    // 窓がキーの入力先のときだけ届くので、ほかのアプリの同じキーは横取りしない。
    menu::shortcut::attach_shortcut_receivers(world, seat);
}

fn wire_body_after_runtime(world: &mut World, runtime: &areka_ghost::GhostRuntime) {
    // 右クリックメニューの結線: 終了の項目が先に済んだ入力の結線（`wire_mouse_input`）を使う。
    menu::wire_menu(world, runtime.kanade().clone());
    // 枠の登記: `wire_menu` が預ける登記の口は新品なので、起こすたびにやり直す（席を据えるとき `bind_pending_menu` がその席へ移す）。
    menu::ghost_frame::register(world);
    menu::ghost_swap_frame::register(world);
    menu::shell_frame::register(world);
    menu::balloon_frame::register(world);
    menu::install_frame::register(world);
    menu::roots_frame::register(world);
    menu::update_frame::register(world);
    menu::reset_pos_frame::register(world);
    menu::reset_balloon_pos_frame::register(world);
    menu::close_all_frame::register(world);
    menu::os_notification_frame::register(world);
    // 置換語 %lastghostname・%lastobjectname の載せ直し（記憶の置き場は起こすたびに新しくなる）。
    install::names::reseed(world, runtime);
}

fn tell_desks_steady(world: &mut World) {
    // インストールの窓口へ（送り直しの頼みは定常到達の回数で見直す）。
    install::desk::on_steady(world);
    // 更新の窓口へ（`homeurl` の写しを消して照会し直す）。
    update::desk::on_steady(world);
}

/// `run()` の結果を受けて後始末へ進む判断。
///
/// 後始末は成否によらず必ず 1 回通す。`run` の失敗・後始末の失敗・Fault のどれか 1 つでも
/// あれば `Err`（終了コード 1）、なければ `Ok`（0）。後始末の失敗は後始末の中で、Fault は
/// `quit_app` の `app_exit` で記録済みなので、ここで記録するのは `run` の失敗だけ。
fn finish_after_run(
    run: Result<()>,
    fault: bool,
    cleanup: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if let Err(err) = &run {
        tracing::error!(error = %err, "メッセージループが失敗で戻りました（後始末は続けます）");
    }
    let cleaned = cleanup();
    run?;
    cleaned?;
    if fault {
        return Err(windows_core::Error::from_hresult(bindings::E_FAIL));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 置き場と起動の文脈
// ---------------------------------------------------------------------------

/// 起動の文脈と起動入力の作り口（本番版）を World へ据える（系の登録の直後に 1 回）。
/// 作り口は本番の入力の組み立て（[`areka_session::ghost_session::GhostBootInputs::production`]）を文脈の helper の
/// パスと文脈の記憶の置き場で閉じたもの（切替が相手のゴーストを起こすときにも同じ入力になる）。
fn install_boot_context(
    world: &mut World,
    ctx: areka_interface::boot_context::BootContext,
    modules: areka_session::boot_request::ModulePolicy,
) {
    use areka_session::ghost_session;
    let helper_dir = ctx.helper_dir.clone();
    // 記憶の置き場は文脈のもの（本番は `default_app_profile_dir()` と同じ値）。
    let app_profile_dir = ctx.app_profile_dir.clone();
    world.insert_resource(ctx);
    world.insert_non_send(ghost_session::GhostBootInputsSource(Box::new(
        move |cfg, origin| {
            ghost_session::GhostBootInputs::production(
                cfg,
                helper_dir.clone(),
                origin,
                Some(app_profile_dir.clone()),
                modules,
            )
        },
    )));
}

/// 初回の起動の由来: 起動中の印の値（前回きれいに終わらなかったゴーストの名前）が在れば
/// 「前回落ちた」（`OnBoot` の Ref6/7）、無ければ「ふつう」。
fn first_boot_origin(halted: Option<String>) -> areka_kanade::BootOrigin {
    match halted {
        Some(ghost_name) => areka_kanade::BootOrigin::Halted { ghost_name },
        None => areka_kanade::BootOrigin::Plain,
    }
}

/// 初回の起動: 起動入力の作り口で入力を組んで起こし（fallback へ倒れる `boot_ghost`）、
/// 起動の席として据える（`GhostSeats`）。席の決めは起動の文脈の起動の決め（`startup`）。作り口は [`install_boot_context`] が先に据えている。
///
/// 起こす前（ゴーストの実行系がまだ 1 つも無い時点）に、起こすゴーストを名簿へ加える（起動中の印に
/// 載る・argv で始まったプロセスは名簿が書かない）。覚えていた交代モードもこの時点で据える。席を据えるとき（`seat_session`）に名簿の項目へ結ぶ。
fn boot_first_ghost(
    world: &mut World,
    cfg: &areka_interface::seat_current::ConfigInputs,
    origin: areka_kanade::BootOrigin,
    descript: &areka_session::ghost_session::StartupDescriptValues,
    ghost: &areka_interface::seat_current::GhostDecision,
    balloon: &areka_interface::seat_current::BalloonDecision,
) -> std::result::Result<areka_placement::seat::GhostSeatId, areka_sylphya::PersistFailure> {
    use areka_session::{boot_resolve, ghost_session, ghost_swap, seat_roster};
    let (argv_session, startup) = match world
        .get_resource::<areka_interface::boot_context::BootContext>()
    {
        Some(ctx) => (ctx.argv_session, Some(ctx.startup.clone())),
        None => {
            tracing::warn!(
                event = "boot_context_missing",
                "[main] 起動の文脈が無いので起動中の印を書けません（このゴーストが落ちても次の起動は前回落ちたと気付きません）"
            );
            (false, None)
        }
    };
    let folder = boot_resolve::running_folder(ghost);
    // 書けなければゴーストを起こさない（`main` が起動を止める）。
    seat_roster::try_update(world, |roster, dir| roster.add(dir, &folder))?;
    let swap_mode = world
        .get_resource::<areka_interface::boot_context::BootContext>()
        .is_some_and(|ctx| ghost_swap::read_remembered(&ctx.app_profile_dir));
    ghost_swap::set_remembered(world, swap_mode);
    let inputs = (world.non_send::<ghost_session::GhostBootInputsSource>().0)(cfg, origin);
    let session = ghost_session::boot_ghost(world, inputs, descript, ghost, balloon);
    // LogSink へ倒れたら、このプロセスは終わり方によらず印を残す。帰結を 1 件だけ記録する（倒れた先の
    // 成否は `boot_ghost` が記録済み）。argv なら印に触れないので `debug!`。
    if session.logsink_fallback() {
        if argv_session {
            tracing::debug!(
                event = "session_mark_pinned_by_fallback",
                "[main] 起動が LogSink へ倒れた——argv で始まったプロセスなので起動中の印には触れません"
            );
        } else {
            tracing::warn!(
                event = "session_mark_pinned_by_fallback",
                "[main] 起動が LogSink へ倒れた——このプロセスは終わり方によらず起動中の印を残す（次の起動は既定のゴーストで Ref6/7 付き）"
            );
        }
    }
    let current = startup.unwrap_or_else(|| areka_interface::seat_current::CurrentGhost {
        cfg: cfg.clone(),
        ghost: ghost.clone(),
        balloon: balloon.clone(),
    });
    Ok(ghost_session::seat_session(
        world,
        session,
        current,
        ghost_session::GhostSeatOrigin::Startup,
    ))
}

/// `run()` の後に置き場と起動の文脈から組むもの。
struct AfterRun {
    /// 降ろす順に並べた席のセッション（空＝切替の途中の致命か、OS のセッションの終了で降ろし済み）。
    seats: Vec<areka_session::ghost_seats_shutdown::SeatToDown>,
    /// 告知の場面（最初の出所が Fault か記憶を書けなかったもので、OS のセッションの終了を処理していないときだけ）。
    scene: Option<areka_session::alert::AlertScene>,
    /// 起動中の印の判定の材料（起動の文脈が無いか、OS のセッションの終了で済んでいれば `None`＝
    /// 印に触れない）。判定は降ろした後。
    mark: Option<areka_session::session_mark::MarkInputs>,
    /// 起動中の印と最後に使ったゴーストの並びの名簿（World から取り出した）。
    roster: Option<areka_session::seat_roster::SeatRoster>,
    /// 終了コードを 1 にするか（最初の出所に失敗の中身がある＝`fault_of`／`write_failure_of`・告知の場面の有無とは独立）。
    fault: bool,
}

/// 全部の席のセッションを降ろす順に取り出し、最初に終了を指示した出所から告知の場面と印の判定の材料を組む。
///
/// 告知のゴーストは後始末の読み手の席（終わりを起こした席 → 残りの最も先に起きた席）から読む（名前は単位の名前、
/// 根は席の今のゴーストの根＝切替後の今のゴースト）。倒れた旗は全部の席の論理和。
/// 切替の途中の致命（既定へ戻せなかった）では置き場が空で、席の今のゴーストは最後に起きた
/// ゴーストのまま残るので、起こそうとしていた既定ゴーストの名前（フォルダ名）と場所で組む
/// （致命になるのは既定ゴーストを起こせなかったときだけ＝`ghost_switch::fatal` の呼び手）。
fn after_run(world: &mut World) -> AfterRun {
    use areka_interface::exit;
    use areka_session::{
        alert, boot_resolve, ghost_seats_shutdown, ghost_session, seat_roster::SeatRoster,
        session_end, session_mark::MarkInputs,
    };
    let seat = ghost_seats_shutdown::lead_seat(world);
    let seats = ghost_seats_shutdown::take_seats_for_exit(world);
    let logsink_fallback = seats
        .iter()
        .any(|s| ghost_session::GhostSession::logsink_fallback(&s.session));
    let roster = world.remove_resource::<SeatRoster>();
    let session = seats
        .iter()
        .find(|s| Some(s.seat) == seat)
        .map(|s| &s.session);
    let first = world
        .get_resource::<exit::FirstExit>()
        .map(|first| first.0.clone());
    let fault = first.as_ref().and_then(exit::fault_of).cloned();
    let write = first.as_ref().and_then(exit::write_failure_of).cloned();
    let fault_exit = fault.is_some() || write.is_some();
    if world.contains_resource::<session_end::SessionEnded>() {
        // OS のセッションの終了の中で降ろして印も始末した。告知は OS の終了を塞ぐので出さない。
        tracing::info!(
            event = "session_end_already_handled",
            first = ?first,
            "[main] OS のセッションの終了で後始末は済んでいる——告知を出さず、起動中の印にも触れません"
        );
        return AfterRun {
            seats,
            scene: None,
            mark: None,
            roster,
            fault: fault_exit,
        };
    }
    let Some(ctx) = world.get_resource::<areka_interface::boot_context::BootContext>() else {
        // `main` が系の登録の直後に据える。無ければ配線の誤りで、告知の場所も記憶の置き場も組めない。
        tracing::error!(
            event = "boot_context_missing",
            "[main] 起動の文脈が無い——告知を組めず、起動中の印も消せません（次の起動は前回落ちたとして Ref6/7 付きになります）"
        );
        return AfterRun {
            seats,
            scene: None,
            mark: None,
            roster,
            fault: fault_exit,
        };
    };
    let current = seat.and_then(|seat| ghost_session::seat_current(world, seat));
    let (ghost_name, ghost_root) = match first {
        Some(exit::ExitOrigin::GhostFallbackFailed(_)) => (
            Some(boot_resolve::DEFAULT_GHOST_FOLDER.to_owned()),
            // 既定ゴーストの場所は和から引く（どの根にも無ければ並びの先頭の根の下）。
            areka_ghost::catalog_roots::find_ghost(&ctx.roots, boot_resolve::DEFAULT_GHOST_FOLDER)
                .map(|e| e.dir)
                .unwrap_or_else(|| {
                    ctx.roots
                        .roots()
                        .first()
                        .map(|r| r.ghost_dir(boot_resolve::DEFAULT_GHOST_FOLDER))
                        .unwrap_or_default()
                }),
        ),
        _ => (
            session
                .and_then(ghost_session::GhostSession::ghost_name)
                .or_else(|| current.and_then(|c| c.ghost.folder.clone())),
            current
                .map(|c| c.cfg.ghost_root.clone())
                .unwrap_or_default(),
        ),
    };
    let mark = MarkInputs {
        app_profile_dir: ctx.app_profile_dir.clone(),
        argv_session: ctx.argv_session,
        first,
        logsink_fallback,
    };
    let scene = fault
        .map(|fault| alert::AlertScene::ShioriFault {
            ghost_name,
            // argv で相対パスを渡されても告知には絶対パスを載せる。
            ghost_root: std::path::absolute(&ghost_root).unwrap_or(ghost_root),
            fault,
        })
        .or_else(|| {
            write.map(|failure| alert::AlertScene::MemoryWrite {
                failure,
                moment: alert::WriteMoment::Running,
            })
        });
    AfterRun {
        seats,
        scene,
        mark: Some(mark),
        roster,
        fault: fault_exit,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// `finish_after_run` の単体テスト。
#[cfg(test)]
#[path = "main_finish_after_run_tests.rs"]
mod finish_after_run_tests;

/// 据え付けと `run()` の後・起動中の印のテスト。
#[cfg(test)]
#[path = "main_session_mark_tests.rs"]
mod session_mark_tests;

/// UI の基盤の初期化の失敗が記録に残ることの本文の確かめ。
#[cfg(test)]
#[path = "main_winapp_log_tests.rs"]
mod main_winapp_log_tests;

/// 起動の並び（判定と置き場の確かめ）の本文の確かめ。
#[cfg(test)]
#[path = "main_package_order_tests.rs"]
mod main_package_order_tests;
