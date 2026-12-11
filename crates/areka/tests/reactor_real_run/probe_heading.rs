//! 筋書き `probe` の子 0 の使えない見出しが開かないかを、根のメニューの左の列をなぞって測る走り。

use std::thread::sleep;
use std::time::Duration;

use super::{
    DESK, Probe, Records, gate_closed, heading_answer, heading_stays_shut, mouse, park_cursor,
    submenu_bands, trial_point,
};

/// 根のメニューの高さを割る数（行の高さより細かく、閉じるまでの 30 秒に収まる）。
const HOVER_SAMPLES: i32 = 24;
/// サブメニューが乗せただけで開くまでの間（OS の既定の 400ms より長く）。
const HOVER_GAP: Duration = Duration::from_millis(700);

// 矢印は使えない項目を飛ばすので、見出しの上で右を押す試しは作れない。乗せて開くかで測る。
#[test]
fn probe_empty_heading_does_not_open_when_hovered() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(super::OUT_DIR, "heading");
    let (point, work) = trial_point();
    park_cursor(work);
    let p = Probe::start(point);
    rec.add(format!("# point={point:?} root={:?}", p.rect));
    if p.closed_before_input(&mut rec, &["empty_heading"]) {
        return p.end(&mut rec);
    }
    let shot = rec
        .shot("heading", p.rect)
        .map(|path| path.display().to_string());
    let r = p.rect;
    let x = r[0] + (r[2] - r[0]) / 4;
    let samples: Vec<(i32, Option<[i32; 4]>)> = (1..HOVER_SAMPLES)
        .map(|i| {
            let y = r[1] + (r[3] - r[1]) * i / HOVER_SAMPLES;
            mouse(0, x, y);
            sleep(HOVER_GAP);
            (y, p.submenu().map(|w| w.rect))
        })
        .collect();
    let bands = submenu_bands(&samples);
    let stays_shut = heading_stays_shut(bands.len());
    rec.add(format!(
        "empty_heading shot={shot:?} faded=visual x={x} samples={} bands={} band_spans={bands:?} \
         stays_shut={stays_shut} answer={}",
        samples.len(),
        bands.len(),
        heading_answer(stays_shut)
    ));
    p.end(&mut rec);
}
