//! 名指しから窓までの順の約束の檻（フレームの切れ目と線の取り出しの前後を変えて回す）。

use log_capture_kit::CapturedEvent;
use tracing::Level;

use super::super::super::run_text_phase;
use super::*;

/// 1 フレームの中で出来事を挟める所: 名指しの相・表示の指令の取り出し・文字の相の、それぞれの前。
const POINTS: usize = 3;
/// 出来事を置くフレームの数（この後に出来事の無いフレームを回して落ち着かせる）。
const VARIED_FRAMES: usize = 2;
const SETTLE_FRAMES: usize = 3;

/// 届く順の決まった出来事: 名指し → 面の指令（シェルとバルーン）→ 文字 → 資産の到着。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    Name,
    Surface,
    Text,
    Arrive,
}

const EVENTS: [Event; 4] = [Event::Name, Event::Surface, Event::Text, Event::Arrive];

#[derive(Debug, PartialEq)]
struct Outcome {
    /// スコープ 3 の表示対象へ当たった指令（対象・中身）を当たった順に。
    applied: Vec<(String, String)>,
    errors: Vec<String>,
    unresolved_warns: usize,
    text_attached: bool,
}

fn applied_to_scope_three(events: &[CapturedEvent]) -> Vec<(String, String)> {
    let targets = [
        format!("{:?}", shell_target(3)),
        format!("{:?}", balloon_target(3)),
    ];
    events
        .iter()
        .filter_map(|e| {
            let what = match e.message() {
                "apply(ShowSurface): 表示・マスクを更新" => {
                    format!("show {}", e.field("surface_id")?)
                }
                "apply(Hide): 非表示へ" => "hide".to_owned(),
                _ => return None,
            };
            let target = e.field("target_id")?;
            targets
                .contains(&target.to_owned())
                .then(|| (target.to_owned(), what))
        })
        .collect()
}

/// 出来事ごとに置き場（フレーム × 挟む所の通し番号）を受け、出来事を置きながらフレームの相を回す。
fn run(slots: [usize; 4], surface: impl Fn() -> Vec<PresentCommand>) -> (Rig, Outcome) {
    let mut rig = Rig::new();
    let (present, rx) = areka_actor::retained_channel();
    rig.wiring.rx = rx;
    let mut arrive_due = false;
    let mut delivered = false;
    let ((), events) = log_capture_kit::capture(|| {
        for frame in 0..VARIED_FRAMES + SETTLE_FRAMES {
            for point in 0..POINTS {
                let slot = frame * POINTS + point;
                for (event, _) in EVENTS.iter().zip(slots).filter(|&(_, s)| s == slot) {
                    match event {
                        Event::Name => rig.name(3),
                        Event::Surface => {
                            for cmd in surface() {
                                present.send(cmd).expect("線は生きている");
                            }
                        }
                        Event::Text => rig.say(3, "文字"),
                        Event::Arrive => arrive_due = true,
                    }
                }
                // 組み立ては名指しを取り出した後にしか頼まれないので、届くのは頼まれた後。
                if arrive_due && !delivered && !rig.requested().is_empty() {
                    rig.deliver_real(0);
                    delivered = true;
                }
                match point {
                    0 => rig.phase(),
                    1 => run_drain_phase(&mut rig.wiring, SEAT, &mut rig.world),
                    _ => run_text_phase(
                        &mut rig.wiring,
                        SEAT,
                        &mut rig.world,
                        Some(at_ms(16 * frame as i64)),
                    ),
                }
            }
        }
    });
    assert!(delivered, "{slots:?}: 資産が届いていない");
    let outcome = Outcome {
        applied: applied_to_scope_three(&events),
        errors: events
            .iter()
            .filter(|e| e.level == Level::ERROR)
            .map(|e| e.message().to_owned())
            .collect(),
        unresolved_warns: events
            .iter()
            .filter(|e| e.level == Level::WARN && e.message().contains("未解決"))
            .count(),
        text_attached: rig
            .wiring
            .runtime
            .borrow()
            .is_attached(&ActorKey::from("3")),
    };
    (rig, outcome)
}

/// 出来事の順を保ったまま 1 フレームの中の置き場を全部並べ、隣り合う出来事の間にフレームの切れ目を挟む置き場を足す。
/// 資産の到着は「すぐ」か「1 フレーム後」かだけが効き、同じフレームの同じ相の前に置いた出来事は見分けがつかない。
fn schedules() -> Vec<[usize; 4]> {
    let mut all = Vec::new();
    for a in 0..POINTS {
        for b in a..POINTS {
            for c in b..POINTS {
                for d in c..POINTS {
                    all.push([a, b, c, d]);
                }
            }
        }
    }
    all.extend([
        [0, 3, 3, 3],
        [0, 0, 3, 3],
        [0, 0, 0, 3],
        [1, 4, 4, 4],
        [2, 5, 5, 5],
        [0, 3, 4, 5],
        [2, 3, 5, 5],
    ]);
    assert!(all.iter().flatten().all(|&s| s < VARIED_FRAMES * POINTS));
    all
}

#[test]
fn naming_surface_text_and_arrival_apply_the_same_commands_whatever_the_frame_cuts() {
    let surface = || vec![show(shell_target(3), 10), show(balloon_target(3), 0)];
    let (_rig, reference) = run([0, 0, 0, 0], surface);
    assert_eq!(
        reference
            .applied
            .iter()
            .filter(|(target, _)| *target == format!("{:?}", shell_target(3)))
            .map(|(_, what)| what.as_str())
            .collect::<Vec<_>>(),
        vec!["show 10"],
        "シェルの面の指令が 1 回だけ当たる: {reference:#?}"
    );
    assert!(
        reference.errors.is_empty() && reference.unresolved_warns == 0 && reference.text_attached,
        "{reference:#?}"
    );
    for slots in schedules() {
        let (_rig, outcome) = run(slots, surface);
        assert_eq!(outcome, reference, "置き場 {slots:?}");
    }
}

#[test]
fn naming_then_hide_makes_the_window_and_keeps_it_hidden() {
    let hide = || {
        vec![PresentCommand::Hide {
            target: shell_target(3),
            reply: None,
        }]
    };
    for slots in [[0, 0, 0, 0], [1, 1, 1, 1], [0, 1, 2, 3], [2, 2, 3, 4]] {
        let (rig, outcome) = run(slots, hide);
        assert!(outcome.errors.is_empty(), "{slots:?}: {outcome:#?}");
        assert_eq!(rig.window_scopes(), vec![0, 1, 3], "{slots:?}");
        assert_eq!(
            rig.wiring.presenter().target_visible(shell_target(3)),
            Some(false),
            "{slots:?}: 窓はできて、シェルは出さない"
        );
    }
}
