//! アプリケーション全体の状態を管理するリソース

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy_ecs::prelude::*;
use tracing::{debug, info};

use crate::com::display_info::AdvancedColorWatch;

/// アプリケーション全体の状態を管理するリソース
#[derive(Resource, Default)]
pub struct App {
    window_count: usize,
    display_configuration_changed: bool,
    // WinRT の event の受け手は World を借りられず、共有した旗を立てるだけなので原子で持つ。
    output_tone_stale: Arc<AtomicBool>,
    window_outputs: HashMap<Entity, WindowOutput>,
}

struct WindowOutput {
    monitor: isize,
    _watch: Option<AdvancedColorWatch>,
}

/// 窓のある画面を記録した結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorNote {
    First,
    Same,
    Moved,
}

thread_local! {
    static MISSED_DISPLAY_CHANGE: Cell<bool> = const { Cell::new(false) };
}

/// World の借用中に届いた画面の構成・作業領域の変化を控える（次の刻みの頭で [`App`] へ移る）。
pub(crate) fn note_display_change_while_world_busy() {
    MISSED_DISPLAY_CHANGE.set(true);
}

/// 控えてあった画面の変化を [`App`] の印へ移す。
pub(crate) fn transfer_missed_display_change(world: &mut World) {
    if MISSED_DISPLAY_CHANGE.take()
        && let Some(mut app) = world.get_resource_mut::<App>()
    {
        app.mark_display_change();
        app.mark_output_tone_stale();
    }
}

fn mark_output_tone(flag: &AtomicBool) {
    flag.store(true, Ordering::Release);
    crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::WM_GEOMETRY);
}

impl App {
    /// 新しいAppリソースを作成
    pub fn new() -> Self {
        Self::default()
    }

    /// ディスプレイ構成が変更されたことをマーク
    pub fn mark_display_change(&mut self) {
        // 表示構成が変わった＝幾何をやり直す仕事がある。
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::WM_GEOMETRY);
        self.display_configuration_changed = true;
        info!("[App] Display configuration changed");
    }

    /// ディスプレイ構成変更フラグをリセット
    pub fn reset_display_change(&mut self) {
        self.display_configuration_changed = false;
    }

    /// ディスプレイ構成が変更されたかどうかを取得
    pub fn display_configuration_changed(&self) -> bool {
        self.display_configuration_changed
    }

    /// 出口の明るさ（SDR の白・HDR）を読み直す印を立てる
    pub fn mark_output_tone_stale(&self) {
        mark_output_tone(&self.output_tone_stale);
    }

    /// 出口の明るさを読み直す印を読んで下ろす
    pub fn take_output_tone_stale(&mut self) -> bool {
        self.output_tone_stale.swap(false, Ordering::AcqRel)
    }

    /// どのスレッドからでも出口の明るさを読み直す印を立てられる関数を返す
    pub fn output_tone_notifier(&self) -> impl Fn() + Send + Sync + 'static {
        let flag = Arc::clone(&self.output_tone_stale);
        move || mark_output_tone(&flag)
    }

    /// 窓のある画面（HMONITOR の値）を記録し、前と違えば出口の明るさを読み直す印を立てる
    pub fn note_window_monitor(&mut self, entity: Entity, monitor: isize) -> MonitorNote {
        match self.window_outputs.get_mut(&entity) {
            None => {
                self.window_outputs.insert(
                    entity,
                    WindowOutput {
                        monitor,
                        _watch: None,
                    },
                );
                MonitorNote::First
            }
            Some(out) if out.monitor == monitor => MonitorNote::Same,
            Some(out) => {
                out.monitor = monitor;
                self.mark_output_tone_stale();
                MonitorNote::Moved
            }
        }
    }

    /// 窓の明るさの通知の購読を窓の寿命のあいだ持つ
    pub(crate) fn keep_output_watch(&mut self, entity: Entity, watch: AdvancedColorWatch) {
        if let Some(out) = self.window_outputs.get_mut(&entity) {
            out._watch = Some(watch);
        }
    }

    /// ウィンドウが作成されたときに呼ばれる
    pub fn on_window_created(&mut self, entity: Entity) {
        self.window_count += 1;
        debug!(
            entity = ?entity,
            total_windows = self.window_count,
            "[App] Window created"
        );
    }

    /// ウィンドウが破棄されたときに呼ばれる
    /// 最後のウィンドウが閉じられた場合はtrueを返す
    ///
    /// アプリ終了はこのメソッドではなく `WindowRegistry` の空遷移
    /// （`reconcile_window_registry` → `AppExit::request_exit`）が駆動する。
    pub fn on_window_destroyed(&mut self, entity: Entity) -> bool {
        self.window_count = self.window_count.saturating_sub(1);
        self.window_outputs.remove(&entity);
        debug!(
            entity = ?entity,
            remaining_windows = self.window_count,
            "[App] Window destroyed"
        );

        if self.window_count == 0 {
            info!("[App] Last window closed.");
            true
        } else {
            false
        }
    }

    /// 現在のウィンドウ数を取得
    pub fn window_count(&self) -> usize {
        self.window_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// テスト用のダミー Entity（World 不要）。
    fn entity(idx: u32) -> Entity {
        Entity::from_raw_u32(idx).expect("valid entity index")
    }

    /// `App::default` / `App::new` の初期状態を固定する（window_count=0・display フラグ false）。
    #[test]
    fn test_default_and_new_start_with_zero_windows_and_no_display_change() {
        let from_default = App::default();
        assert_eq!(from_default.window_count(), 0);
        assert!(!from_default.display_configuration_changed());

        let from_new = App::new();
        assert_eq!(from_new.window_count(), 0);
        assert!(!from_new.display_configuration_changed());
    }

    /// `on_window_created` が呼び出しごとに window_count を 1 ずつ増やす。
    #[test]
    fn test_on_window_created_increments_window_count() {
        let mut app = App::new();

        app.on_window_created(entity(1));
        assert_eq!(app.window_count(), 1);

        app.on_window_created(entity(2));
        assert_eq!(app.window_count(), 2);

        app.on_window_created(entity(3));
        assert_eq!(app.window_count(), 3);
    }

    /// 残りウィンドウがある間の `on_window_destroyed` は count を 1 減らし false を返す
    /// （= 最後のウィンドウではない）。
    #[test]
    fn test_on_window_destroyed_decrements_and_returns_false_while_windows_remain() {
        let mut app = App::new();
        app.on_window_created(entity(1));
        app.on_window_created(entity(2));
        assert_eq!(app.window_count(), 2);

        let was_last = app.on_window_destroyed(entity(2));
        assert!(!was_last, "破棄後も1ウィンドウ残るため false");
        assert_eq!(app.window_count(), 1);
    }

    /// 最後のウィンドウ破棄で count が 0 になり true を返す（最後のウィンドウ検出）。
    #[test]
    fn test_on_window_destroyed_returns_true_when_last_window_closed() {
        let mut app = App::new();
        app.on_window_created(entity(1));
        assert_eq!(app.window_count(), 1);

        let was_last = app.on_window_destroyed(entity(1));
        assert!(was_last, "最後のウィンドウ破棄で true");
        assert_eq!(app.window_count(), 0);
    }

    /// window_count=0 での `on_window_destroyed` は saturating_sub により 0 に留まり
    /// （アンダーフローしない）、count==0 のため true を返す。
    #[test]
    fn test_on_window_destroyed_saturates_at_zero_and_returns_true() {
        let mut app = App::new();
        assert_eq!(app.window_count(), 0);

        let was_last = app.on_window_destroyed(entity(7));
        assert!(
            was_last,
            "0 から破棄しても window_count==0 のため true（最後のウィンドウ扱い）"
        );
        assert_eq!(
            app.window_count(),
            0,
            "saturating_sub でアンダーフローしない"
        );
    }

    /// 作成・破棄の混在シーケンスで window_count が正しく増減し、
    /// 0 到達時のみ true を返す（増減ロジックの累積検証）。
    #[test]
    fn test_window_count_tracks_mixed_create_destroy_sequence() {
        let mut app = App::new();

        app.on_window_created(entity(1));
        app.on_window_created(entity(2));
        app.on_window_created(entity(3));
        assert_eq!(app.window_count(), 3);

        assert!(!app.on_window_destroyed(entity(3)));
        assert_eq!(app.window_count(), 2);

        app.on_window_created(entity(4));
        assert_eq!(app.window_count(), 3);

        assert!(!app.on_window_destroyed(entity(4)));
        assert!(!app.on_window_destroyed(entity(2)));
        assert_eq!(app.window_count(), 1);

        assert!(app.on_window_destroyed(entity(1)));
        assert_eq!(app.window_count(), 0);
    }

    #[test]
    fn output_tone_stale_is_taken_once() {
        let mut app = App::new();
        assert!(!app.take_output_tone_stale());
        app.mark_output_tone_stale();
        assert!(app.take_output_tone_stale());
        assert!(!app.take_output_tone_stale());
    }

    #[test]
    fn display_change_mark_is_separate_from_output_tone() {
        let mut app = App::new();
        app.mark_display_change();
        assert!(!app.take_output_tone_stale());
        app.mark_output_tone_stale();
        app.reset_display_change();
        assert!(app.take_output_tone_stale());
    }

    #[test]
    fn moving_to_another_monitor_marks_output_tone_stale() {
        let mut app = App::new();
        let w = entity(1);
        assert_eq!(app.note_window_monitor(w, 10), MonitorNote::First);
        assert!(!app.take_output_tone_stale(), "最初の記録では立てない");
        assert_eq!(app.note_window_monitor(w, 10), MonitorNote::Same);
        assert!(!app.take_output_tone_stale());
        assert_eq!(app.note_window_monitor(w, 20), MonitorNote::Moved);
        assert!(app.take_output_tone_stale());
        assert_eq!(app.note_window_monitor(w, 20), MonitorNote::Same);
        assert!(!app.take_output_tone_stale());
    }

    #[test]
    fn monitor_record_is_per_window_and_forgotten_on_destroy() {
        let mut app = App::new();
        let (a, b) = (entity(1), entity(2));
        app.on_window_created(a);
        app.note_window_monitor(a, 10);
        assert_eq!(app.note_window_monitor(b, 20), MonitorNote::First);
        assert!(!app.take_output_tone_stale());
        app.on_window_destroyed(a);
        assert_eq!(app.note_window_monitor(a, 20), MonitorNote::First);
        assert!(!app.take_output_tone_stale());
    }

    #[test]
    fn notifier_marks_output_tone_stale_from_another_thread() {
        let mut app = App::new();
        let notify = app.output_tone_notifier();
        std::thread::spawn(notify).join().unwrap();
        assert!(app.take_output_tone_stale());
    }
}
