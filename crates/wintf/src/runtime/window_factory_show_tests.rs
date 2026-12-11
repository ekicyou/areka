//! 窓を作った直後の出し方（前面を取らない印の有無）。

use super::*;
use crate::bindings::SW_SHOWNA;

#[test]
fn marker_selects_show_na() {
    assert_eq!(initial_show_command(true), SW_SHOWNA);
}

#[test]
fn no_marker_selects_show() {
    assert_eq!(initial_show_command(false), SW_SHOW);
}
