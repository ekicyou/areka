//! 配置のテストだけが使う一時フォルダと合成の検体（`temp-path-kit` に頼る・`#[cfg(test)]`）。
//!
//! 外のテストも使う支えは `test_support`、見本のゴーストの入口は `sample_test_support`。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use areka_emo_compose::ScaleRatio;
use log_capture_kit::CapturedEvent;
use temp_path_kit::TempPath;
use wintf::ecs::DPI;

use crate::config::{PlacementConfig, ScopeConfig};
use crate::default_pos::{DefaultCoord, DefaultPos, Mark};
use crate::follow::OffsetBase;
use crate::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use crate::test_support::point;

use super::sample_test_support::balloon_root;

/// えも？？ の絵を写した一時フォルダへ、本物の えも？？ と同じ透過の宣言 `1` だけを書いた
/// `descript.txt` を置く。写しが宣言なしの決まりに当たり、絵の中身しだいで結果が変わることを
/// 防ぐ（下の合成の補助も同じ宣言を書く）。`key` はシェルなら
/// `seriko.use_self_alpha`、バルーンなら `use_self_alpha`。
pub(super) fn write_self_alpha_one_descript(dir: &Path, key: &str) {
    fs::write(
        dir.join("descript.txt"),
        format!("charset,UTF-8\n{key},1\n"),
    )
    .expect("descript.txt に透過の宣言 1 を書く");
}

/// 窓の端（`defaultleft`／`defaulttop`）を画面の座標 `v` に置く既定位置。
pub(crate) fn screen_edge(v: i32) -> DefaultPos {
    DefaultPos {
        mark: Mark::Edge,
        coord: DefaultCoord::Screen(v),
    }
}

/// 窓の基準点（X は幅の中央・Y は下端）を画面の座標 `v` に置く既定位置。
pub(crate) fn base_point(v: i32) -> DefaultPos {
    DefaultPos {
        mark: Mark::BasePoint,
        coord: DefaultCoord::Screen(v),
    }
}

/// バルーンの関門の檻が使う placement（`balloon_pos` は `char_pos + balloon_offset`・寸法は呼び手が渡す）。
pub(super) fn placement_sized(
    scope: usize,
    char_pos: PointPx,
    balloon_offset: PointPx,
    balloon_limit: bool,
    char_size: SizePx,
    balloon_size: SizePx,
) -> ScopePlacement {
    ScopePlacement {
        scope,
        char_pos,
        char_size,
        balloon_pos: point(char_pos.x + balloon_offset.x, char_pos.y + balloon_offset.y),
        balloon_size,
        balloon_offset,
        balloon_offset_base: OffsetBase::unpinned(balloon_offset),
        balloon_limit,
        anchor: Anchor::Free,
        balloon_keyword_base: None,
    }
}

/// スコープごとの構成だけを持つ `PlacementConfig`（descript 由来の生の値はどれも未指定）。
pub(super) fn cfg_of(scopes: Vec<(usize, ScopeConfig)>) -> PlacementConfig {
    PlacementConfig {
        scopes: scopes.into_iter().collect(),
        zorder_raw: None,
        sticky_window_raw: None,
    }
}

/// テスト用の拡大率 k（分子・分母はテストが書く非ゼロの値なので `expect`）。
pub(super) fn k(num: u32, den: u32) -> ScaleRatio {
    ScaleRatio::new(num, den).expect("テストの k は非ゼロ")
}

/// スコープ番号の並びを集合にする。
pub(super) fn scopes(raw: &[u32]) -> BTreeSet<u32> {
    raw.iter().copied().collect()
}

/// 捕捉したイベントのうち、欄 `event` が `name` のものだけを順に取り出す。
pub(super) fn events_with<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

/// 欄 `event` が `name` のイベントがちょうど 1 件あることを主張し、それを返す。
pub(super) fn one_event_with<'a>(events: &'a [CapturedEvent], name: &str) -> &'a CapturedEvent {
    let hits = events_with(events, name);
    assert_eq!(
        hits.len(),
        1,
        "`{name}` がちょうど 1 件ではない: {events:?}"
    );
    hits[0]
}

/// 捕捉したイベントに `needle` を含むメッセージが無いことを主張する。
///
/// 空虚化しないための前提として、呼び手は**同じ `events` から対の観測点を 1 件取り出した後**に
/// 呼ぶこと（捕捉が生きていることが確認済みの集合に対してのみ「無い」を主張する）。
pub(super) fn assert_no_event(events: &[CapturedEvent], needle: &str) {
    let hits: Vec<&CapturedEvent> = events
        .iter()
        .filter(|e| e.message().contains(needle))
        .collect();
    assert!(hits.is_empty(), "`{needle}` が出てはならない: {hits:?}");
}

/// `windowposition` 供給層の観測点（`lib.rs` の `merge_scope_windowpositions` が scope ごとに出す
/// info 行・実機サインオフの grep 対象）の本文の一部。檻がこの行を拾う目印。
pub(super) const WINDOWPOSITION_SUPPLY_NEEDLE: &str = "windowposition を初期既定位置の調整量へ";

/// 決定論テストが [`super::resolver::resolve_placement`] へ渡す**採寸 DPI**（正典既定 96）。
///
/// 配置式 P1〜P5 は採寸 DPI を 1 度も読まない——値は基準対
/// （`ScopePlacement::balloon_offset_base`）へ刻まれるだけである。ゆえに幾何の檻は
/// この既定を渡せばよく、採寸 DPI の決め方そのものの檻は `placement_prepare_tests.rs`
/// が持つ。
pub(super) const MEASURE_DPI: DPI = DPI {
    dpi_x: 96,
    dpi_y: 96,
};

// ── テスト用一時ディレクトリ（共通窓口 `temp-path-kit` の薄い包み）──

/// Drop 時に自身を再帰削除する一時ディレクトリ。
///
/// 名前の組み立ては共通窓口 [`TempPath`] へ一本化してある。
/// 出来上がる名前は `areka-placement-prepare-{プロセス識別子}-{連番}`。
pub(super) struct TempDir(TempPath);

impl TempDir {
    pub(super) fn new() -> Self {
        TempDir(TempPath::new("placement-prepare"))
    }

    pub(super) fn path(&self) -> &Path {
        self.0.path()
    }
}

/// バルーン定義だけの最小合成ディレクトリを組む（テスト補助）。
///
/// 中身は既定設定 `descript.txt` ＋ 面 0 の画像 1 枚のみ。`resolve_balloon_faces` は
/// **ファイル名の列挙**しか行わない（画像を復号しない）ため、これだけで面 0 の連鎖が
/// 解決でき、採寸も COM 初期化も不要な軽量検体になる。
///
/// `extra_lines` は既定設定へそのまま追記される行（末尾改行込みで渡すこと）。
/// `windowposition.limit,2` のような**数値化を経ない生値の語彙検体**を、転記層まで
/// 素通しで届けるための口である（同じ値を `synth_declared_dpi_ghost` の
/// `Option<(i32, i32)>` 引数では表現できない）。
pub(super) fn synth_balloon_dir(root: &TempDir, name: &str, extra_lines: &str) -> PathBuf {
    let balloon_dir = root.path().join(name);
    fs::create_dir_all(&balloon_dir).expect("create balloon dir");
    fs::write(
        balloon_dir.join("descript.txt"),
        format!("charset,UTF-8\ndpi,96\nuse_self_alpha,1\n{extra_lines}"),
    )
    .expect("balloon descript");
    fs::copy(
        balloon_root().join("balloons0.png"),
        balloon_dir.join("balloons0.png"),
    )
    .expect("balloons0.png 複写");
    balloon_dir
}

/// 一時フォルダの道は、ワークツリーの `target\test-roots\` の下にある（`%TEMP%` の下ではない）。
#[test]
fn temp_dir_lives_under_the_worktree_target_test_roots() {
    let dir = TempDir::new();
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-roots")
        .canonicalize()
        .expect("ワークツリーの target/test-roots が在る（窓口が作る）");
    let path = dir.path().canonicalize().expect("一時フォルダが実在する");
    assert!(
        path.starts_with(&base),
        "一時フォルダが target/test-roots の外: {}",
        path.display()
    );
}
