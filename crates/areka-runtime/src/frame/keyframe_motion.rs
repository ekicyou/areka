//! シェルに書かれたキーフレームの動きの相。席の台帳を持ち、余白と、今の時刻の動きの値を表示の層へ渡す。

use std::collections::HashMap;
use std::sync::OnceLock;

use areka_emo_compose::motion::{
    MotionInput, MotionIssue, MotionOutput, Presence, ShellMotions, Widths,
};
use areka_emo_present::balloon_definitions::ScopeBalloonDefinitions;
use areka_emo_present::{EmoPresenter, OverflowMargin, TargetId};
use areka_emo_text::draw::DEFAULT_FONT_HEIGHT;
use bevy_ecs::change_detection::Tick;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::TimePoint;
use dola::runtime::NextChange;
use wintf::ecs::world::TickWaker;
use wintf::ecs::{GraphicsCore, WindowHandle, WindowHidden};

use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::GhostWindows;

use super::scale_text::arm_wake_at;
use super::{RuntimeWiring, resolve_frame_now, shell_target};
use crate::target_map::window_scope;

/// 席 1 つの動きの台帳と、相がフレームをまたいで使い回す入れ物。
pub(super) struct KeyframeMotionPhase {
    motions: ShellMotions,
    /// 台帳が返した、使えない動きの記録（スコープごとに残して空にする）。
    issues: Vec<MotionIssue>,
    /// 動きの在るスコープ（番号の順）。
    scopes: Vec<u32>,
    /// 最後に見た、描く装置の変化の印。
    device: Option<Tick>,
}

impl KeyframeMotionPhase {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            motions: ShellMotions::new(seed).skipping(widths()),
            issues: Vec::new(),
            scopes: Vec::new(),
            device: None,
        }
    }
}

/// 見た目が変わらない時刻を飛ばさず、値が変わるたびに描かせる環境変数。飛ばした絵と見比べるのに使う。
const EVERY_CHANGE_ENV: &str = "AREKA_KEYFRAME_DRAW_EVERY_CHANGE";

/// 描き直す幅。環境変数はプロセスで 1 度だけ読む。
fn widths() -> Widths {
    #[cfg(test)]
    if EVERY_CHANGE.get() {
        return Widths::EVERY_CHANGE;
    }
    static ASKED: OnceLock<bool> = OnceLock::new();
    let every_change = *ASKED.get_or_init(|| {
        let set = std::env::var_os(EVERY_CHANGE_ENV).is_some_and(|value| !value.is_empty());
        if set {
            tracing::info!(env = EVERY_CHANGE_ENV, "動きの値が変わるたびに描く");
        }
        set
    });
    if every_change {
        Widths::EVERY_CHANGE
    } else {
        Widths::DEFAULT
    }
}

#[cfg(test)]
thread_local! {
    static EVERY_CHANGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 持っている間にこのスレッドで作った相は、値が変わるたびに描く。
#[cfg(test)]
pub(super) struct EveryChange(());

#[cfg(test)]
pub(super) fn draw_every_change() -> EveryChange {
    EVERY_CHANGE.set(true);
    EveryChange(())
}

#[cfg(test)]
impl Drop for EveryChange {
    fn drop(&mut self) {
        EVERY_CHANGE.set(false);
    }
}

/// 動きの相（席ごとに 1 フレーム 1 回）。シェルの動きが 1 つも無い席では、表示の層への書き込みも起床も無い。
/// そのとき確保するのは、台帳を初めて作るフレームだけ。
///
/// 動きの在るスコープでは、余白・値の順に表示の層へ渡す。余白は見えていない間も渡し、値は見えている間だけ渡す。
/// 値は、最後に渡した姿から見た目が変わる時刻と、絵が描き直されるフレームにだけ渡す。次に渡す見込みの時刻か、
/// 待つ間は次に変わる時刻に、もう 1 度起こす。
pub(super) fn run_keyframe_motion_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    frame_now_override: Option<TimePoint>,
) {
    if !wiring.attached {
        return;
    }
    let RuntimeWiring {
        presenter,
        present_drain,
        balloon_definitions,
        balloon_author_dpi,
        keyframe_motion:
            KeyframeMotionPhase {
                motions,
                issues,
                scopes,
                device,
            },
        ..
    } = wiring;
    let windows = seat_windows(world, seat);
    // フレームの時刻が無くても先に捨てる。スコープが外れると窓の余白は 0 に戻るので、台帳が残ると、
    // 同じシェルのまま付け直したスコープへ余白を渡し直せない。
    motions.retain_scopes(|scope| {
        windows.is_some_and(|windows| windows.char_window(scope as usize).is_some())
    });
    let Some(now) = resolve_frame_now(frame_now_override, world) else {
        return;
    };
    scopes.clear();
    let present = windows.into_iter().flat_map(GhostWindows::scopes);
    scopes.extend(present.filter_map(window_scope).filter(|&scope| {
        presenter
            .motion_subject(shell_target(scope))
            .is_some_and(|subject| motions.has_motion(scope, subject.world.keyframes()))
    }));
    let reappeared = present_drain.take_reappeared();
    // 装置が替わると、表示の層が前に渡した値のまま描き直す。
    let redrawn = !scopes.is_empty() && {
        let seen = world.get_resource_change_ticks::<GraphicsCore>();
        let seen = seen.map(|ticks| ticks.changed);
        std::mem::replace(device, seen) != seen
    };
    for &scope in scopes.iter() {
        let target = shell_target(scope);
        // 台帳は、返した余白を渡せたと数える。装着されていない対象では尋ねない。
        let Some(subject) = presenter.motion_subject(target) else {
            continue;
        };
        let em = em_px(
            balloon_definitions,
            *balloon_author_dpi,
            scope,
            subject.author_dpi,
        );
        let margin = motions.margin(scope, subject.world, subject.atlas, em);
        motions.on_screen(scope, screen_scale(presenter, target), redrawn);
        let without_plan = subject.plan.is_none();
        let input = MotionInput {
            scope,
            world: subject.world,
            atlas: subject.atlas,
            plan: subject.plan,
            surface: subject.surface,
            shown_serial: subject.shown_serial,
            presence: window_presence(world, subject.window, subject.shown),
            reappeared: reappeared.as_slice().contains(&target),
            em,
            now,
        };
        let MotionOutput { looks, mut next } = motions.advance(input, issues);
        if let Some([left, top, right, bottom]) = margin {
            let margin = OverflowMargin {
                left,
                top,
                right,
                bottom,
            };
            // 上限には口が収める。口が失敗するのは装着されていない対象だけで、上で除いてある。
            let _ = presenter.set_target_overflow(world, target, margin);
        }
        if let Some(looks) = looks {
            // 失敗の記録は口が残す。
            if presenter.set_target_looks(world, target, looks).is_err() {
                motions.looks_failed(scope);
                // 描けない間に起こすと、直るまで毎フレーム失敗する。
                next = NextChange::Never;
            } else if without_plan && presenter.shown_plan(target).is_some() {
                // 計画が戻ったので、替わったサーフェスの動きを次のフレームで始める。戻らないままで頼むと、
                // 毎フレーム起き続ける。
                next = NextChange::EveryFrame;
            }
        }
        // 起こす口は一番早い時刻だけを残すので、スコープごとに頼んでも席で一番早い時刻に起きる。
        match next {
            NextChange::EveryFrame => TickWaker::new().wake(),
            NextChange::At(at) => arm_wake_at(at, now),
            NextChange::Never => {}
        }
        for issue in issues.drain(..) {
            note_ignored(scope, &issue);
        }
    }
}

/// 使えない動きを記録に残す。借りた相手が書いた定義は、シェルの作者が直せないので `debug!` にする。
fn note_ignored(scope: u32, issue: &MotionIssue) {
    const EVENT: &str = "keyframe_motion_ignored";
    if issue.keyframe.is_lent() {
        tracing::debug!(event = EVENT, scope, "{}", issue.message());
    } else {
        tracing::warn!(event = EVENT, scope, "{}", issue.message());
    }
}

/// 作者の DPI が `shell_dpi` のシェルの絵での、スコープの 1em の画素の数。
/// バルーンの面 0 の定義だけから決め、台本が変えた面や文字の大きさは見ない。
fn em_px(
    definitions: &HashMap<u32, ScopeBalloonDefinitions>,
    balloon_dpi: u16,
    scope: u32,
    shell_dpi: u16,
) -> f64 {
    let Some(definitions) = definitions.get(&scope) else {
        return f64::from(DEFAULT_FONT_HEIGHT);
    };
    let height = match definitions.face0().model.font().height() {
        None | Some(0) => f64::from(DEFAULT_FONT_HEIGHT),
        Some(height) => f64::from(height),
    };
    height * f64::from(shell_dpi) / f64::from(balloon_dpi)
}

/// シェルの絵の 1 画素が、画面の物理画素のいくつに当たるか（横と縦の大きい方）。まだ描いていなければ 1。
fn screen_scale(presenter: &EmoPresenter, target: TargetId) -> f64 {
    let (x, y) = presenter.target_tag_scale(target).axes();
    let tag = x.abs().max(y.abs());
    presenter.applied_scale(target).map_or(1.0, f64::from) * tag
}

/// 装着先の窓の今の様子から、スコープの絵が見えているかを決める。`shown` は面が出ているか。
/// まだ作られていない窓は、隠す印が無ければこのフレームの後の段で見えるので、見えていると数える。
fn window_presence(world: &World, window: Entity, shown: bool) -> Presence {
    let hidden = world.get::<WindowHidden>(window).is_some();
    let handle = world.get::<WindowHandle>(window);
    presence(
        shown,
        hidden,
        handle.is_some_and(WindowHandle::is_minimized),
    )
}

fn presence(shown: bool, hidden: bool, minimized: bool) -> Presence {
    if !shown {
        Presence::Gone
    } else if hidden || minimized {
        Presence::Covered
    } else {
        Presence::Seen
    }
}

#[cfg(test)]
#[path = "keyframe_motion_tests.rs"]
mod tests;
