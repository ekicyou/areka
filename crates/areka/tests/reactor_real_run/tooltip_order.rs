//! 出たツールチップとキャラクターの重なりを、出た時点と、キャラクターを上げ直した後で測る。

use std::thread::sleep;
use std::time::{Duration, Instant};

use super::super::answers::contains;
use super::super::{TIP_OPENED, center, settled_tip};
use super::{
    OPEN_SECS, RAISED_BY_SCRIPT, RAISED_FOR_TALK, Region, SHORT, Stage, TALK, now_ms, stamp_ms,
};
use crate::bindings::HWND;
use crate::common::lines_with;
use crate::desktop::{Records, hwnds, windows_of};
use crate::probe::{menus_above, topmost, verdict};

const WRONG: &str = "unmeasured(not_shown_or_wrong_band)";

/// ツールチップがキャラクターより手前か。見えている土台の窓が 1 つでなければ `None`。
pub(super) fn in_front(stage: &Stage) -> Option<bool> {
    in_front_of(stage, stage.h)
}

/// ツールチップが窓 `under` より手前か。`None` は [`in_front`] と同じ。
pub(in super::super) fn in_front_of(stage: &Stage, under: HWND) -> Option<bool> {
    let wins = windows_of(stage.child.run.pid());
    let menus = stage.child.menus();
    let [tip] = menus.as_slice() else {
        return None;
    };
    menus_above(&hwnds(&wins), &[tip.h as isize], &[under as isize])
}

/// `limit` の間の、窓 `under` との重なりの読み（時刻と、手前か）。
pub(in super::super) fn watch(
    stage: &Stage,
    under: HWND,
    limit: Duration,
) -> Vec<(u64, Option<bool>)> {
    let until = Instant::now() + limit;
    let mut seen: Vec<(u64, Option<bool>)> = Vec::new();
    while Instant::now() < until {
        seen.push((now_ms(), in_front_of(stage, under)));
        sleep(Duration::from_millis(5));
    }
    seen
}

/// 読みの始めと、後ろへ回った最初の時刻。
pub(in super::super) fn order_of(seen: &[(u64, Option<bool>)]) -> (Option<bool>, Option<u64>) {
    let first = seen.first().and_then(|s| s.1);
    let behind = seen.iter().find(|s| s.1 == Some(false)).map(|s| s.0);
    (first, behind)
}

/// 出た後に手前へ上げ直されても、読んだすべての時点でツールチップがキャラクターより手前だったか。
pub(in super::super) fn raised_answer(
    opened: Option<u64>,
    raised: Option<u64>,
    seen: &[(u64, Option<bool>)],
) -> &'static str {
    let (Some(opened), Some(raised)) = (opened, raised) else {
        return "unmeasured(not_raised)";
    };
    if seen.iter().any(|s| s.1 == Some(false)) {
        verdict(false)
    } else if raised < opened {
        "unmeasured(raised_before_it_opened)"
    } else if seen.iter().any(|s| s.1.is_none()) {
        "unmeasured(no_single_window)"
    } else if !seen.iter().any(|s| s.0 > raised) {
        "unmeasured(no_reading_after_the_raise)"
    } else {
        verdict(true)
    }
}

/// 帯で止めて出し、出た時点の重なりと、`act` の後の重なりを 1 行にする。
fn record_order(
    rec: &mut Records,
    stage: &mut Stage,
    stay_on_top: bool,
    region: &Region,
    raise: &str,
    act: impl FnOnce(&mut Stage),
) {
    let (opened, raised) = (stage.count(TIP_OPENED), stage.count(raise));
    stage.enter(region);
    // Read as soon as the record is there: wait_new looks only every 100 ms.
    let until = Instant::now() + Duration::from_secs(OPEN_SECS);
    while stage.count(TIP_OPENED) == opened && Instant::now() < until {
        sleep(Duration::from_millis(2));
    }
    let mut seen = watch(stage, stage.h, Duration::from_millis(300));
    act(stage);
    seen.extend(watch(stage, stage.h, Duration::from_millis(2_500)));
    let line = lines_with(&stage.child.run, TIP_OPENED)
        .get(opened)
        .cloned();
    let opened_ms = line.as_deref().and_then(stamp_ms);
    let raised_ms = lines_with(&stage.child.run, raise)
        .get(raised)
        .and_then(|l| stamp_ms(l));
    let (at_open, behind) = order_of(&seen);
    let since = |from: Option<u64>| Some(behind? as i64 - from? as i64);
    let word = if stay_on_top { "on" } else { "off" };
    let tip = settled_tip(&stage.child).map(|(tip, _)| tip);
    if let Some([l, t, r, b]) = tip {
        let shot = rec.shot(
            &format!("order-{word}-{}", region.name),
            [l - 60, t - 60, r + 60, b + 60],
        );
        if let Err(e) = shot {
            rec.add(format!("# no shot: {e}"));
        }
    }
    let on_character = tip.is_some_and(|tip| contains(stage.rect, center(tip)));
    let wrong = line.is_none() || topmost(stage.h) != stay_on_top;
    rec.add(format!(
        "front stay_on_top={word} character_topmost={} region={} first_read_after_ms={:?} answer={}",
        topmost(stage.h),
        region.name,
        opened_ms.and_then(|from| Some(seen.first()?.0 as i64 - from as i64)),
        if wrong {
            WRONG.to_owned()
        } else {
            at_open.map_or("unmeasured(no_single_window)".to_owned(), |front| {
                verdict(front).to_owned()
            })
        }
    ));
    rec.add(format!(
        "raised stay_on_top={word} region={} raised_after_ms={:?} behind_after_open_ms={:?} behind_after_raise_ms={:?} at_the_end_in_front={:?} tooltip_over_the_character={on_character} answer={}",
        region.name,
        raised_ms.zip(opened_ms).map(|(r, o)| r as i64 - o as i64),
        since(opened_ms),
        since(raised_ms),
        seen.last().and_then(|s| s.1),
        if wrong {
            WRONG
        } else {
            raised_answer(opened_ms, raised_ms, &seen)
        }
    ));
    stage.leave();
}

pub(super) fn record_orders(rec: &mut Records, stage: &mut Stage, stay_on_top: bool) {
    record_order(rec, stage, stay_on_top, SHORT, RAISED_BY_SCRIPT, |stage| {
        stage.send(r"\v\e")
    });
    record_order(rec, stage, stay_on_top, TALK, RAISED_FOR_TALK, |_| {});
    // The balloon of the talk would lie over the menus and the next readings.
    sleep(Duration::from_secs(2));
}
