//! フォルダ選びの指定の選び分け。

use crate::bindings::{FILEOPENDIALOGOPTIONS, FOS_DONTADDTORECENT, FOS_PICKFOLDERS};

use super::dialog_options;

/// 読み取りだけなら、足した指定が「最近使った所に足さない」を含み、元の指定も残す。
#[test]
fn readonly_adds_dont_add_to_recent() {
    let pick = FOS_PICKFOLDERS as FILEOPENDIALOGOPTIONS;
    let recent = FOS_DONTADDTORECENT as FILEOPENDIALOGOPTIONS;
    let got = dialog_options(pick, true);
    assert_eq!(got & recent, recent);
    assert_eq!(got & pick, pick);
}

/// ふつうの起動なら、今の指定のまま。
#[test]
fn normal_run_keeps_base() {
    let pick = FOS_PICKFOLDERS as FILEOPENDIALOGOPTIONS;
    assert_eq!(dialog_options(pick, false), pick);
}
