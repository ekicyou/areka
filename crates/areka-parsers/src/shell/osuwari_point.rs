//! `point.osuwaripos.x`・`.y` の行の読み（お座り位置）。

use super::decode::Reading;
use super::model::OsuwariPoint;

/// ブレスの本体からお座り位置を読む。読めた軸が無ければ `None`。同じ軸は後の行が勝つ。
pub(super) fn read_osuwari_point(
    body: &[Vec<String>],
    reading: &mut Reading,
) -> Option<OsuwariPoint> {
    let mut point = OsuwariPoint::default();
    for fields in body {
        let axis = match fields.first().map(String::as_str) {
            Some("point.osuwaripos.x") => &mut point.x,
            Some("point.osuwaripos.y") => &mut point.y,
            _ => continue,
        };
        match fields.get(1).and_then(|value| value.parse::<i32>().ok()) {
            Some(value) => *axis = Some(value),
            None => reading.unreadable(&fields.join(",")),
        }
    }
    (point != OsuwariPoint::default()).then_some(point)
}
