//! 実物の emo2 の表で、刻みが普通に届く間の発行列と乱数の消費を固定する檻。
//!
//! # 期待値の出どころ
//!
//! 下の `EXPECTED_SHOWS`・`EXPECTED_RNG_CALLS` は、部品の経路を足す**前の HEAD**
//! （`eb1a7e77`）で本テストを走らせて採った値を、そのままリテラルで書き込んだもの。
//! 新しいコードどうしの比べ合いではない。部品の経路が入った後もこの値のまま緑であることが、
//! 刻みが普通に届く間は emo2 の絵・発行列・乱数の消費が部品の経路を足す前と同じことの檻になる。
//!
//! emo2 では `\1` のまばたき（`surface.append10,2100`・`surface.append2200` の `animation0`）の
//! 2 枚目のコマ 2110／2210 が、自分のアニメーション（`surface.append2110`・`surface.append2210`）を
//! 持つ。2110／2210 が絵に出るのは発火の 40ms 後〜120ms 後だけで、次の抽選の境界とは、発火の
//! 刻みが境界から 880ms 以上遅れたときしか重ならない。
//! 本テストの刻みの間隔は 33〜67ms なので、その端には触れない。

use super::tests::{cfg, pattern_of};
use super::*;
use crate::bind::build_static_bindset;
use crate::resolve::SurfaceTarget;
use crate::state::ApplyOutcome;
use areka_emo_compose::{ComposeMethod, PatternState};
use dola::TimeSpan;
use dola::time::testing::{at_ms, ms};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// 乱数の種（本番と同じ `seeded_rng`）。
pub(crate) const SEED: u64 = 20_261_004;
/// 回す長さ（ms）。`\1` のまばたきが何度も発火する長さ。
pub(crate) const RUN_MS: i64 = 60_000;
/// この時刻を越えた最初の刻みの前に、`\1` を 10 → 2200 へ切り替える（2210 側も回すため）。
pub(crate) const SWITCH_MS: i64 = 30_000;

/// 実物の emo2 のシェルの表（本番と同じ `EmoWorld::build` → `AnimationTable::from_world`）。
pub(crate) fn emo2_shell_table() -> AnimationTable {
    let path = crate::sample_test_support::emo2_root()
        .join("shell")
        .join("master")
        .join("surfaces.txt");
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("emo2 surfaces.txt を読めること: {}: {e}", path.display()));
    crate::test_support::table_of(&content)
}

/// `seeded_rng` を包み、呼ばれた回数を数える乱数。
fn counting_seeded_rng(seed: u64) -> (LoopRng, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let mut inner = seeded_rng(seed);
    let rng: LoopRng = Box::new(move |bound| {
        counter.fetch_add(1, Ordering::Relaxed);
        inner(bound)
    });
    (rng, calls)
}

/// 33〜67ms の決まった揺らぎを持つ「普通の」刻みの間隔（880ms には遠く届かない）。
pub(crate) fn step(i: u64) -> TimeSpan {
    ms(33 + (i * 13 % 35) as u32)
}

/// 行の頭に書く時刻（ミリ秒の整数。期待の行はこの形で採ってある）。
fn ms_text(t: TimePoint) -> i64 {
    t.as_ticks() / ms(1).as_ticks()
}

/// 発行された `Show` 1 件を `"時刻 scope 面 [animation:コマ ...]"` の 1 行にする。
///
/// コマは emo2 では全部 overlay・位置 0,0 なのでここで確かめ、行には番号だけを残す。
/// `PatternState` が一番上のコマ以外を何も運んでいないことも、走査で組み直した値との
/// 等しさで確かめる（部品の欄が入った後に、普通の刻みで部品のコマが載らないことの檻）。
fn show_line(now: TimePoint, cmd: &DisplayCommand, binds: &areka_emo_compose::BindSet) -> String {
    let DisplayCommand::Show {
        scope,
        surface_id,
        binds: shown_binds,
        ..
    } = cmd
    else {
        panic!("Show を期待: {cmd:?}");
    };
    assert_eq!(shown_binds, binds, "着せ替えの集合は回す間ずっと同じ");
    let pattern = pattern_of(cmd);
    let mut rebuilt = PatternState::default();
    let mut frames = Vec::new();
    for (id, f) in pattern.iter() {
        assert!(
            matches!(f.method, ComposeMethod::Overlay) && f.x == 0 && f.y == 0,
            "emo2 のコマは overlay・0,0: {f:?}"
        );
        rebuilt.set(id, f.clone());
        frames.push(format!("{id}:{}", f.surface_id));
    }
    assert_eq!(&rebuilt, pattern, "一番上のコマ以外を運ばない");
    format!(
        "{} {} {surface_id} [{}]",
        ms_text(now),
        scope.as_str(),
        frames.join(" ")
    )
}

/// 実物の emo2 の表で、`\0`＝1000（着せ替え・まばたき 1400 を ON）、`\1`＝10 → 2200 を
/// 普通の刻みで回し、`Show` の列と乱数の呼び出し回数を、HEAD で採ったリテラルと比べる。
#[test]
fn emo2_normal_ticks_match_head_shows_and_rng_calls() {
    // emo2 の既定オン集合 {1100,1207,1302,1500,1800} に、`\0` のまばたき（1400・bind+random）を
    // 足す。`\0` 側も乱数を消費させ、scope 昇順の消費順まで固定するため。
    let binds = build_static_bindset(&[1100, 1207, 1302, 1400, 1500, 1800]);
    let (rng, calls) = counting_seeded_rng(SEED);
    let mut rt = LoopRuntime::new(cfg(emo2_shell_table(), rng));
    let mut states = ScopeStates::new(crate::DefaultBinds::uniform(binds.clone()));
    let sakura = ActorKey::from("0");
    let kero = ActorKey::from("1");
    states.apply(&sakura, SurfaceTarget::Show(1000));
    states.apply(&kero, SurfaceTarget::Show(10));

    let mut lines = Vec::new();
    let mut switched = false;
    let mut now = at_ms(0);
    let mut i = 0;
    while now <= at_ms(RUN_MS) {
        if !switched && now > at_ms(SWITCH_MS) {
            // actor の Emote の扱い（apply が Changed なら発行し、その slot の再生を捨てる）と同じ手順。
            let left = states.surface_of(&kero, Slot::Shell).unwrap_or_default();
            if let ApplyOutcome::Changed(cmd) = states.apply(&kero, SurfaceTarget::Show(2200)) {
                lines.push(format!("switch {}", show_line(now, &cmd, &binds)));
                rt.on_surface_changed(&kero, Slot::Shell, left, StopCause::SurfaceChanged, now);
            }
            switched = true;
        }
        for cmd in rt.on_tick(now, &mut states) {
            lines.push(show_line(now, &cmd, &binds));
        }
        now = now + step(i);
        i += 1;
    }

    let actual_calls = calls.load(Ordering::Relaxed);
    assert_eq!(
        lines, EXPECTED_SHOWS,
        "emo2 の Show の列が HEAD と違う（rng 呼び出し {actual_calls} 回）\n実際:\n{lines:#?}"
    );
    assert_eq!(
        actual_calls, EXPECTED_RNG_CALLS,
        "emo2 の乱数の呼び出し回数が HEAD と違う"
    );
}

/// HEAD（`eb1a7e77`）で採った `Show` の列。
const EXPECTED_SHOWS: &[&str] = &[
    "4053 1 10 [0:2106]",
    "4138 1 10 [0:2110]",
    "4200 1 10 []",
    "9038 1 10 [0:2106]",
    "9079 1 10 [0:2110]",
    "9200 1 10 []",
    "10010 0 1000 [1400:1412]",
    "10190 0 1000 [1400:1410]",
    "12000 1 10 [0:2106]",
    "12089 1 10 [0:2110]",
    "12153 1 10 []",
    "14000 0 1000 [1400:1412]",
    "14000 1 10 [0:2106]",
    "14079 1 10 [0:2110]",
    "14138 1 10 []",
    "14175 0 1000 [1400:1410]",
    "15043 1 10 [0:2106]",
    "15104 1 10 [0:2110]",
    "15195 1 10 []",
    "17010 0 1000 [1400:1412]",
    "17190 0 1000 [1400:1410]",
    "21000 0 1000 [1400:1412]",
    "21175 0 1000 [1400:1410]",
    "22043 0 1000 [1400:1412]",
    "22043 1 10 [0:2106]",
    "22104 1 10 [0:2110]",
    "22195 0 1000 [1400:1411]",
    "22195 1 10 []",
    "22260 0 1000 [1400:1410]",
    "26000 1 10 [0:2106]",
    "26089 1 10 [0:2110]",
    "26153 1 10 []",
    "27043 0 1000 [1400:1412]",
    "27043 1 10 [0:2106]",
    "27109 1 10 [0:2110]",
    "27210 0 1000 [1400:1411]",
    "27210 1 10 []",
    "27245 0 1000 [1400:1410]",
    "29043 0 1000 [1400:1412]",
    "29195 0 1000 [1400:1411]",
    "29260 0 1000 [1400:1410]",
    "switch 30038 1 2200 []",
    "34043 1 2200 [0:2206]",
    "34109 1 2200 [0:2210]",
    "34210 1 2200 []",
    "36043 0 1000 [1400:1412]",
    "36195 0 1000 [1400:1411]",
    "36260 0 1000 [1400:1410]",
    "38010 1 2200 [0:2206]",
    "38053 1 2200 [0:2210]",
    "38143 1 2200 []",
    "42000 1 2200 [0:2206]",
    "42079 1 2200 [0:2210]",
    "42138 1 2200 []",
    "46053 0 1000 [1400:1412]",
    "46240 0 1000 [1400:1410]",
    "48043 0 1000 [1400:1412]",
    "48210 0 1000 [1400:1411]",
    "48245 0 1000 [1400:1410]",
    "51038 1 2200 [0:2206]",
    "51079 1 2200 [0:2210]",
    "51200 1 2200 []",
    "53053 1 2200 [0:2206]",
    "53138 1 2200 [0:2210]",
    "53200 1 2200 []",
    "54000 0 1000 [1400:1412]",
    "54153 0 1000 [1400:1411]",
    "54195 0 1000 [1400:1410]",
    "57043 1 2200 [0:2206]",
    "57104 1 2200 [0:2210]",
    "57195 1 2200 []",
    "59010 0 1000 [1400:1412]",
    "59190 0 1000 [1400:1410]",
];

/// HEAD（`eb1a7e77`）で採った乱数の呼び出し回数。
const EXPECTED_RNG_CALLS: usize = 118;

// ── 端: 刻みが 880ms 以上止まった直後に 2110 が絵に出ている ─────────────────

/// 決めた値を順に返し、呼ばれた回数を数える乱数（列を使い切ったら赤）。
fn scripted_rng(values: &'static [u32]) -> (LoopRng, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let rng: LoopRng = Box::new(move |_bound| {
        let n = counter.fetch_add(1, Ordering::Relaxed);
        *values.get(n).unwrap_or_else(|| {
            panic!(
                "乱数が {} 回目まで呼ばれた（用意は {} 回）",
                n + 1,
                values.len()
            )
        })
    });
    (rng, calls)
}

/// 実物の emo2 の表で `\1`＝10 だけを出し、`ticks` の刻みを回して `Show` の列と乱数の回数を返す。
///
/// 行は `"時刻 scope 面 [animation:コマ ...] 部品:[animation:コマ ...]"`。部品の欄は
/// `PatternState::part` で 2106・2110 を引く（emo2 で pattern定義が指す `\1` 側の部品の全部）。
fn run_kero(ticks: &[TimePoint], rng: (LoopRng, Arc<AtomicUsize>)) -> (Vec<String>, usize) {
    let (rng, calls) = rng;
    let mut rt = LoopRuntime::new(cfg(emo2_shell_table(), rng));
    let mut states = crate::test_support::empty_states();
    states.apply(&ActorKey::from("1"), SurfaceTarget::Show(10));
    let mut lines = Vec::new();
    for &now in ticks {
        for cmd in rt.on_tick(now, &mut states) {
            let DisplayCommand::Show {
                scope, surface_id, ..
            } = &cmd
            else {
                panic!("Show を期待: {cmd:?}");
            };
            let pattern = pattern_of(&cmd);
            let frames = |it: &mut dyn Iterator<Item = (u32, &areka_emo_compose::PatternFrame)>| {
                it.map(|(id, f)| format!("{id}:{}", f.surface_id))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let mut line = format!(
                "{} {} {surface_id} [{}]",
                ms_text(now),
                scope.as_str(),
                frames(&mut pattern.iter())
            );
            for part in [2106, 2110] {
                if pattern.part(part).next().is_some() {
                    line.push_str(&format!(" {part}:[{}]", frames(&mut pattern.part(part))));
                }
            }
            lines.push(line);
        }
    }
    (lines, calls.load(Ordering::Relaxed))
}

/// 刻みが 0 → 1960 と 960ms 止まり（境界 1000 から 960ms 遅れ）、その刻みで `\1` のまばたきが
/// 発火すると、次の境界 2000 の刻みで 2 枚目のコマ 2110 が絵に出ている（発火の 40ms 後）。
/// このとき 2110 は部品として抽選され（乱数を 1 回多く消費）、当たれば 2110 の `animation0`
/// （2106 を 0ms から 160ms まで）が部品の欄に載る。ただし 2110 自身が `\1` の `animation0` で
/// 120ms（発火から）に `-1` で消えるので、2106 が重なるのは 2000〜2080 の 80ms だけ。
/// 消えた後の 2110 の時計は見えない間触られず、次のまばたき（3040 に 2110）で経過 1040ms＝
/// `-1` の先なので止まり、2106 は 2 度目には重ならない。規則どおりの動きで、
/// 例外は足さない。
#[test]
fn emo2_part_lottery_after_stalled_ticks_is_one_extra_draw_and_at_most_80ms() {
    // 端: 境界 2000 の刻みで 2110 が見えている。
    let edge = [0, 1960, 2000, 2079, 2080, 3000, 3040].map(at_ms);
    // 比べる相手: 同じ境界を跨ぐが、跨ぐ刻み（2080）ではまばたきが終わっていて 2110 が見えない。
    let control_ticks = [0, 1960, 2080, 3000, 3040].map(at_ms);

    let (control, control_calls) = run_kero(&control_ticks, scripted_rng(&[0, 1, 0]));
    assert_eq!(
        control,
        [
            "1960 1 10 [0:2106]",
            "2080 1 10 []",
            "3000 1 10 [0:2106]",
            "3040 1 10 [0:2110]",
        ],
        "部品が境界で見えないなら部品のコマは載らない"
    );
    // 2080 はまばたきが `-1` に着いた刻みなので、一番上が抽選される（外れ・部品の抽選ではない）。
    assert_eq!(
        control_calls, 3,
        "一番上の抽選 3 回（1960・2080・3000）だけ"
    );

    // 当たり: 2000 の部品の抽選が 0 を引く。
    let (hit, hit_calls) = run_kero(&edge, scripted_rng(&[0, 0, 0]));
    assert_eq!(
        hit,
        [
            "1960 1 10 [0:2106]",
            // 2110 の部品の欄に 2106（2110 の animation0 の pattern0）が載る。
            "2000 1 10 [0:2110] 2110:[0:2106]",
            // 2079 は変化なし（2106 は重なったまま）で発行なし。2080 に 2110 ごと消える＝80ms。
            "2080 1 10 []",
            "3000 1 10 [0:2106]",
            // 次のまばたきでは 2110 の時計は `-1` の先で止まり、2106 は重ならない。
            "3040 1 10 [0:2110]",
        ],
        "当たれば 2106 が 2000〜2080 の 80ms だけ重なる"
    );
    // 端の 2080 は境界を跨がないので一番上の抽選は無い。一番上の 2 回（1960・3000）に部品の 1 回（2000）。
    assert_eq!(hit_calls, 3, "一番上の 2 回に部品の抽選の 1 回だけ多い");

    // 外れ: 2000 の部品の抽選が 1 を引く。乱数の 1 回の上乗せは同じで、絵は前と同じ。
    let (miss, miss_calls) = run_kero(&edge, scripted_rng(&[0, 1, 0]));
    assert_eq!(
        miss,
        [
            "1960 1 10 [0:2106]",
            "2000 1 10 [0:2110]",
            "2080 1 10 []",
            "3000 1 10 [0:2106]",
            "3040 1 10 [0:2110]",
        ],
        "外れなら部品のコマは載らない"
    );
    assert_eq!(
        miss_calls, 3,
        "外れでも一番上の 2 回に部品の抽選の 1 回だけ多い"
    );
}
