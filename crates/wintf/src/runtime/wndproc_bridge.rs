//! ウィンドウ手続きブリッジ。
//!
//! ライブラリ（`wintf-winmsg-executor`）の `Window<S>` が受け取る wndproc クロージャの状態
//! `S = WndState` を定め、クロージャを ECS 層の配送純関数 `crate::ecs::dispatch_window_message`
//! （配送表の単一の真実の源）へ橋渡しする。`None` を返すとライブラリ既定手続き
//! （`DefWindowProcW`）へ委ねられる。
//!
//! World/Entity は生成時に確定した `WndState` をクロージャが直接 capture する
//! （`GWLP_USERDATA` もグローバル状態も使わない）。
//!
//! # 安全スキップ
//! `world.upgrade()`→`None`（破棄中）と World の `try_borrow` 失敗（再入）はいずれも `None` で飛ばす。
//!
//! 例外として `try_borrow` 失敗（再入）のときも、ドラッグを終える 5 種（ESC の押下〔`WM_KEYDOWN`〕・
//! `WM_CANCELMODE`・非活性化の `WM_ACTIVATE`・`WM_CAPTURECHANGED`・`WM_LBUTTONUP`）だけは捨てずに、
//! World を使わないドラッグの扱い（`crate::ecs::drag::handle_message_while_world_busy`）へ渡してから
//! `None` を返す。画面更新の途中の非活性化などでドラッグの状態が休まず残るのを防ぐため。
//! 5 種に限らず、再入のときに届いたメッセージはどれも起床の旗を立てる（同じ扱いの中で）。
//! World の破棄中は例外なく飛ばす。
//!
//! `try_borrow` 失敗（再入）のときに届いた `WM_CLOSE` は、閉じる要求が捨てられたことを
//! `warn!(wm_close_world_busy)` に残す（ライブラリは `WM_CLOSE` を既定の手続きへ渡さず
//! `LRESULT(0)` を返すので、窓は壊れずに要求だけが消える）。
//! 同じく `WM_DWMSENDICONICTHUMBNAIL` は縮小図の要求に答えられなかったことを
//! `warn!(iconic_thumbnail_world_busy)` に残す。
//! 最初の押下（`WM_KEYDOWN`・`WM_SYSKEYDOWN`）は、受け手へ渡せなかったことをキーを載せずに
//! `warn!(key_down_world_busy)` に残し、押しっぱなしの続き（`crate::ecs::window::key_run`）を切る。
//! 画面の構成と作業領域の変化（`WM_DISPLAYCHANGE`・`SPI_SETWORKAREA` の `WM_SETTINGCHANGE`）は
//! 控えて、次の刻みでモニタ表を読み直させる。
//!
//! 続きは非活性化の `WM_ACTIVATE` でも切る。World を借りる前に行うので、再入のときも漏れない。

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Weak;

use crate::bindings::{
    SPI_SETWORKAREA, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_DISPLAYCHANGE,
    WM_DWMSENDICONICTHUMBNAIL, WM_ENDSESSION, WM_KEYDOWN, WM_SETTINGCHANGE, WM_SYSKEYDOWN,
};
use bevy_ecs::prelude::Entity;
use tracing::warn;

use crate::ecs::drag::handle_message_while_world_busy;
use crate::ecs::window::break_key_run;
use crate::ecs::world::EcsWorld;
use crate::ecs::{WindowMessage, dispatch_window_message, note_display_change_while_world_busy};

/// wndproc クロージャが生成時に capture する共有状態。
///
/// `world`／`entity` はウィンドウ生成時に確定し、以後不変。`Weak` で掴むのは registry↔World の
/// 自己循環リークを避けるため。
pub(crate) struct WndState {
    /// 共有 World への弱参照（strong 所有者は `WinApp`）。
    pub world: Weak<RefCell<EcsWorld>>,
    /// このウィンドウに対応する ECS Entity。
    pub entity: Entity,
}

/// `Window::new_ex` 互換の wndproc クロージャを構築する。
///
/// ライブラリの `new_ex`（wndproc 再入可）へ渡す。再入を阻止する `new_checked_ex` を使わない
/// 理由は `window_factory` の `create_window` にある。`try_borrow` 失敗時は `WM_ENDSESSION`
/// （wParam 真）を `warn!(os_session_end_world_busy)` に残してから飛ばす。
pub(crate) fn make_wndproc()
-> impl Fn(Pin<&WndState>, crate::executor::util::WindowMessage) -> Option<isize> {
    move |state: Pin<&WndState>, raw: crate::executor::util::WindowMessage| -> Option<isize> {
        let msg = WindowMessage::from_executor(&raw);
        let entity = state.entity;

        if msg.msg == WM_ACTIVATE as u32 && (msg.wparam & 0xFFFF) as i32 == WA_INACTIVE {
            break_key_run();
        }

        let world = state.world.upgrade()?;

        // 借用ガードは dispatch に渡さない（dispatch は `Rc` を受け取り内部で借用する）。
        // ここでは借用可能かだけを試して即座に解放する。
        if world.try_borrow().is_err() {
            // OS のセッションの終了（wParam 真）だけは、受け手を呼べないことを黙って流さない。
            if msg.msg == WM_ENDSESSION as u32 && msg.wparam != 0 {
                warn!(
                    event = "os_session_end_world_busy",
                    entity = ?entity,
                    "[WM_ENDSESSION] World が借用中でセッションの終了の受け手を呼べない → \
                     後始末をせずに終わるので起動中の印が残り、次の起動は前回落ちた扱い（Ref6/7 付き）になる"
                );
            }
            // 閉じる要求はここで捨てられる（ライブラリは WM_CLOSE を既定の手続きへ渡さない）ので黙って流さない。
            if msg.msg == WM_CLOSE as u32 {
                warn!(
                    event = "wm_close_world_busy",
                    entity = ?entity,
                    "[WM_CLOSE] World が借用中で閉じる要求を扱えない → 要求を捨てた（閉じ直せば閉じる）"
                );
            }
            if msg.msg == WM_DWMSENDICONICTHUMBNAIL as u32 {
                warn!(
                    event = "iconic_thumbnail_world_busy",
                    entity = ?entity,
                    "[WM_DWMSENDICONICTHUMBNAIL] World が借用中で縮小図の受け手を呼べない → 既定の絵のまま"
                );
            }
            if msg.msg == WM_DISPLAYCHANGE as u32
                || (msg.msg == WM_SETTINGCHANGE as u32 && msg.wparam == SPI_SETWORKAREA as usize)
            {
                note_display_change_while_world_busy();
            }
            let first_press = (msg.lparam >> 30) & 1 == 0;
            if matches!(msg.msg as i32, WM_KEYDOWN | WM_SYSKEYDOWN) && first_press {
                warn!(
                    event = "key_down_world_busy",
                    entity = ?entity,
                    "[WM_KEYDOWN] World が借用中でキーの受け手を呼べない → 最初の押下を捨てた（押し直せば届く）"
                );
                break_key_run();
            }
            // 戻り値（扱ったか）は使わず、どの場合も既定の手続きへ委ねる。
            handle_message_while_world_busy(entity, &msg);
            return None;
        }

        dispatch_window_message(&world, entity, &msg)
    }
}

#[cfg(test)]
#[path = "wndproc_bridge_drag_test_support.rs"]
mod wndproc_bridge_drag_test_support;

#[cfg(test)]
#[path = "wndproc_bridge_drag_cancel_tests.rs"]
mod wndproc_bridge_drag_cancel_tests;

#[cfg(test)]
#[path = "wndproc_bridge_drag_release_tests.rs"]
mod wndproc_bridge_drag_release_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{WA_ACTIVE, WM_ERASEBKGND, WM_USER};
    use crate::ecs::window::key_run;
    use crate::executor::util::WindowMessage;
    use std::rc::Rc;

    fn make_state(world: &Rc<RefCell<EcsWorld>>) -> WndState {
        let entity = world.borrow_mut().world_mut().spawn(()).id();
        WndState {
            world: Rc::downgrade(world),
            entity,
        }
    }

    /// hwnd 等は配送に無関係。
    fn msg(message: i32) -> WindowMessage {
        WindowMessage {
            hwnd: std::ptr::null_mut(),
            msg: message as u32,
            wparam: 0,
            lparam: 0,
        }
    }

    /// World が drop 済み（`upgrade()`→`None`）のときクロージャは `None` を返し panic しない。
    #[test]
    fn closure_safe_skips_when_world_dropped() {
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();

        drop(world);

        let boxed = Box::pin(state);
        let ret = wndproc(boxed.as_ref(), msg(WM_ERASEBKGND));
        assert!(
            ret.is_none(),
            "World drop 後は upgrade→None で安全スキップ（None）すべき"
        );
    }

    /// World が借用中（`borrow_mut` 保持）のときクロージャは `None` を返し panic しない。
    #[test]
    fn closure_safe_skips_when_world_borrowed() {
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();

        let _held = world.borrow_mut();

        let boxed = Box::pin(state);
        let ret = wndproc(boxed.as_ref(), msg(WM_ERASEBKGND));
        assert!(
            ret.is_none(),
            "World 借用中は try_borrow 失敗で安全スキップ（None）すべき"
        );
    }

    /// World の借用中に `WM_ENDSESSION`（wParam 真）が届いたら、受け手を呼べないことを
    /// 帰結付きの `warn!` 1 件で残し、既定の手続きへ委ねる（`None`）。wParam 偽や他のメッセージでは
    /// 記録しない。
    #[test]
    fn closure_warns_session_end_only_while_world_borrowed() {
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();
        let boxed = Box::pin(state);
        let busy_warns = |m: WindowMessage| {
            let (ret, events) = log_capture_kit::capture(|| wndproc(boxed.as_ref(), m));
            let n = events
                .iter()
                .filter(|e| {
                    e.field_str("event") == Some("os_session_end_world_busy")
                        && e.level == tracing::Level::WARN
                })
                .count();
            (ret, n)
        };

        let _held = world.borrow_mut();
        let session_end = WindowMessage {
            wparam: 1,
            ..msg(WM_ENDSESSION)
        };
        assert_eq!(busy_warns(session_end), (None, 1));
        assert_eq!(
            busy_warns(msg(WM_ENDSESSION)),
            (None, 0),
            "wParam 偽で警告した"
        );
        assert_eq!(
            busy_warns(msg(WM_ERASEBKGND)),
            (None, 0),
            "他のメッセージで警告した"
        );
    }

    /// World の借用中に届いた `WM_CLOSE` は捨てられるので `warn!(wm_close_world_busy)` を 1 件残す。
    /// 他のメッセージでは記録しない。
    #[test]
    fn closure_warns_close_while_world_borrowed() {
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();
        let boxed = Box::pin(state);
        let busy = |m: WindowMessage| {
            let (ret, events) = log_capture_kit::capture(|| wndproc(boxed.as_ref(), m));
            let n = events
                .iter()
                .filter(|e| {
                    e.field_str("event") == Some("wm_close_world_busy")
                        && e.level == tracing::Level::WARN
                })
                .count();
            (ret, n)
        };

        let _held = world.borrow_mut();
        assert_eq!(busy(msg(WM_CLOSE)), (None, 1));
        assert_eq!(
            busy(msg(WM_ERASEBKGND)),
            (None, 0),
            "他のメッセージで警告した"
        );
    }

    /// World の借用中に届いた画面の構成と作業領域の変化は、次の刻みでモニタ表を読み直させる。
    /// 他の設定の変化では読み直さない。
    #[test]
    fn closure_keeps_display_change_while_world_borrowed() {
        use crate::ecs::Monitor;
        crate::runtime::ensure_process_dpi_awareness();
        for (message, wparam, reread) in [
            (WM_DISPLAYCHANGE, 0, true),
            (WM_SETTINGCHANGE, SPI_SETWORKAREA as usize, true),
            (WM_SETTINGCHANGE, 0, false),
        ] {
            let world = Rc::new(RefCell::new(EcsWorld::new()));
            let state = Box::pin(make_state(&world));
            let mut held = world.borrow_mut();
            let w = held.world_mut();
            let (monitor, mut table) = w
                .query::<(Entity, &mut Monitor)>()
                .iter_mut(w)
                .next()
                .expect("モニタが 1 台は在る");
            let actual = table.work_area;
            table.work_area.bottom -= 7;

            let m = WindowMessage {
                wparam,
                ..msg(message)
            };
            assert_eq!(make_wndproc()(state.as_ref(), m), None);
            held.try_tick_world();
            let now = held.world().get::<Monitor>(monitor).unwrap().work_area;
            assert_eq!(now == actual, reread, "{message} {wparam}");
        }
    }

    /// World の借用中に届いた `WM_DWMSENDICONICTHUMBNAIL` は `warn!(iconic_thumbnail_world_busy)` を 1 件残す。
    #[test]
    fn closure_warns_iconic_thumbnail_while_world_borrowed() {
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();
        let boxed = Box::pin(state);
        let _held = world.borrow_mut();
        let (ret, events) =
            log_capture_kit::capture(|| wndproc(boxed.as_ref(), msg(WM_DWMSENDICONICTHUMBNAIL)));
        let n = events
            .iter()
            .filter(|e| {
                e.field_str("event") == Some("iconic_thumbnail_world_busy")
                    && e.level == tracing::Level::WARN
            })
            .count();
        assert_eq!((ret, n), (None, 1));
    }

    /// World の借用中に失った最初の押下は、キーを載せない `warn!(key_down_world_busy)` を 1 件残して
    /// 続きの番号を進める。繰り返しと、借用中でない押下は、記録も番号も変えない。
    #[test]
    fn closure_records_lost_first_press_and_breaks_key_run() {
        const REPEAT: isize = 1 << 30;
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();
        let boxed = Box::pin(state);
        let send = |message: i32, lparam: isize| {
            let before = key_run();
            let press = WindowMessage {
                wparam: 0x41,
                lparam,
                ..msg(message)
            };
            let (ret, events) = log_capture_kit::capture(|| wndproc(boxed.as_ref(), press));
            let warns: Vec<_> = events
                .into_iter()
                .filter(|e| e.field_str("event") == Some("key_down_world_busy"))
                .collect();
            (ret, warns, key_run() != before)
        };

        for message in [WM_KEYDOWN, WM_SYSKEYDOWN] {
            let (_, warns, broken) = send(message, 1);
            assert!(warns.is_empty() && !broken, "借用中でない押下で切れた");

            let _held = world.borrow_mut();
            let (ret, warns, broken) = send(message, 1);
            assert_eq!((ret, warns.len(), broken), (None, 1, true));
            assert_eq!(warns[0].level, tracing::Level::WARN);
            assert_eq!(
                warns[0].field_names_sorted(),
                ["entity", "event", "message"],
                "キーを記録に載せた"
            );

            let (ret, warns, broken) = send(message, 1 | REPEAT);
            assert_eq!((ret, warns.len(), broken), (None, 0, false));
        }

        let _held = world.borrow_mut();
        let (_, warns, broken) = send(WM_ERASEBKGND, 1);
        assert!(warns.is_empty() && !broken, "他のメッセージで切れた");
    }

    /// 非活性化は、World の借用中でも続きの番号を進める。活性化は進めない。
    #[test]
    fn closure_breaks_key_run_on_deactivation_only() {
        // 上位 16 ビットは最小化の印。判断は下位だけで行う。
        const MINIMIZED: usize = 1 << 16;
        const WA_CLICKACTIVE: usize = 2;
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();
        let boxed = Box::pin(state);
        let breaks = |wparam: usize| {
            let before = key_run();
            let activate = WindowMessage {
                wparam,
                ..msg(WM_ACTIVATE)
            };
            assert_eq!(wndproc(boxed.as_ref(), activate), None);
            key_run() != before
        };
        let check = |when: &str| {
            for (wparam, expected) in [
                (WA_INACTIVE as usize, true),
                (WA_INACTIVE as usize | MINIMIZED, true),
                (WA_ACTIVE as usize, false),
                (WA_CLICKACTIVE, false),
            ] {
                assert_eq!(breaks(wparam), expected, "{when}: wparam={wparam:#x}");
            }
        };

        check("借用中でない");
        let _held = world.borrow_mut();
        check("借用中");
    }

    /// 生存・未借用 World で代表メッセージは `Some(LRESULT)`、非対応メッセージは `None`。
    #[test]
    fn closure_routes_representative_message() {
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let state = make_state(&world);
        let wndproc = make_wndproc();

        let boxed = Box::pin(state);

        let handled = wndproc(boxed.as_ref(), msg(WM_ERASEBKGND));
        assert_eq!(
            handled,
            Some(1),
            "代表メッセージ WM_ERASEBKGND は Some(1) を返すべき"
        );

        let unhandled = wndproc(boxed.as_ref(), msg(WM_USER));
        assert!(
            unhandled.is_none(),
            "非対応メッセージは None（既定手続き委譲）であるべき"
        );
    }
}
