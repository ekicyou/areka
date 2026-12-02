//! `FrameTiming`（timing.rs）の単体檻。
//!
//! 固定するのは perf サマリ行のスキーマそのもの（コード⇔判定スクリプト間の唯一のデータ契約）である。
//! 判定スクリプト `tools/perf/judge-perf.py` はこの固定文言とフィールド名だけを頼りに行を機械抽出するため、
//! 文言・水準・フィールド集合は観測状態と同格の契約であり、1 つでも欠ければ下流の集計が黙って部分集計になる
//! （行単位欠落検出が成立しなくなる）。
//!
//! # 実時間を合否条件に使わない
//!
//! 段の所要は私有シーム `start_at` / `mark_at` / `emit_at` へ**任意の [`Instant`] を注入**して
//! 与える。単調時計の差分だけで値が決まるため、測定マシンの速度・スケジューリングに一切
//! 依存しない（`sleep` もスピンも使わない）。公開シーム `start` / `mark` / `emit`（実時計）
//! は別テストでスキーマの成立だけを確認する。
//!
//! # 捕捉の流儀
//!
//! 捕捉窓は硬化機構の唯一の定義元 [`log_capture_kit::capture`] へ委譲する。
//!
//! 「`tracing::subscriber::with_default` はスレッドローカルだから安全」は誤りである。callsite の interest
//! キャッシュはプロセス全体で 1 つしかなく、その発行点をプロセス内で最初に踏んだスレッドの判定が焼き付く。
//! 捕捉窓を持たないスレッドの既定は `NoSubscriber` で判定は「不要」なので、先に踏まれると `never` が大域へ
//! 焼き付き、自分のスレッドへ捕捉先を差していても以後そのイベントは早期 return で捨てられる。つまり問題は
//! 他テストのイベントの混入ではなく自分が見るはずのイベントの取りこぼしで、存在を主張する本ファイルの檻は
//! 捕捉 0 件で確率的に赤になる（偽陽性）。共有機構は ⑴ プロセス寿命の probe 常駐 ⑵ 窓の内側での interest
//! 再計算 ⑶ 窓の内側で発火する対照イベント（番兵）による空振り検出、の 3 点でこれを塞ぐ（番兵は返却前に
//! 取り除かれるので件数は変わらない）。
//!
//! 本ファイルは「ログが出ないこと」は主張しない。既存の表示成立点の行の不変性と陰陽対の観測は
//! `presenter_perf_log_tests` が担う。

use super::*;

use areka_emo_compose::{BlendKind, BlendMode, ComposeMethod, CompositeRule, PatternFrame};

// ── 捕捉窓（硬化機構は共有 crate に 1 箇所だけ） ────────────────────────────────────

use super::super::test_support::{CapturedEvent, capture, field, pattern_overlay_at};

/// 捕捉列から perf サマリ行だけを抜く（固定文言 [`PERF_LINE_MESSAGE`] の完全一致）。
fn perf_lines(events: &[CapturedEvent]) -> Vec<CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field("message").is_some_and(|m| m == PERF_LINE_MESSAGE))
        .cloned()
        .collect()
}

/// perf サマリ行スキーマの全段フィールド名（`judge-perf.py` の契約面）。
///
/// 段は 5（キャッシュ照会・合成・合成メモへの挿入・頁と葉の用意・節の写し）。`t_nodes_us` は `frame` の後ろの欄。リサンプル段は撤去済みで `t_resample_us` は
/// 行に現れない。
const STAGE_FIELDS: [&str; 5] = [
    "t_cache_us",
    "t_compose_us",
    "t_mask_us",
    "t_upload_us",
    "t_total_us",
];

/// perf サマリ行スキーマの確保計数フィールド名。
///
/// リサンプル関連の確保計数（`alloc_resample_dst`／`alloc_xmap`）は行に現れない。
const ALLOC_FIELDS: [&str; 2] = ["alloc_compose_dst", "alloc_mask"];

/// `frame` の後ろに足した節の写しの欄（所要・計画の項の数とまとめの数・作り直した項の数・計画の確保）。
const NODE_FIELDS: [&str; 5] = [
    "t_nodes_us",
    "plan_items",
    "plan_groups",
    "node_rebuilds",
    "alloc_plan",
];

/// フィールド集合スキーマ（11 フィールド＋`frame`＋節の写しの 5 欄）: 段・確保計数の他に
/// 同定 4 種（`target_id`／`surface_id`／`cache_hit`／`key_hash`）と `frame` を持つ。
/// `STAGE_FIELDS`（5）＋ `ALLOC_FIELDS`（2）＋ 同定 4 ＋ `frame` 1 ＋ `NODE_FIELDS`（5）＝ 17（`message` を除く）。
fn expected_field_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = STAGE_FIELDS
        .iter()
        .chain(ALLOC_FIELDS.iter())
        .chain(NODE_FIELDS.iter())
        .copied()
        .chain(["target_id", "surface_id", "cache_hit", "key_hash", "frame"])
        .collect();
    names.sort_unstable();
    names
}

fn ctx() -> EmitContext {
    EmitContext {
        target_id: TargetId(7),
        surface_id: 1410,
        cache_hit: false,
        key_hash: 0xdead_beef,
        // 値は任意の固定値でよい（注入時刻シームで `FrameTiming` を単体検査するだけ）。
        frame: 909,
        plan_items: 6,
        plan_groups: 2,
    }
}

fn allocs() -> BudgetDelta {
    BudgetDelta {
        alloc_plan: 3,
        node_rebuilds: 5,
    }
}

// ── 檻 ────────────────────────────────────────────────────────────────────────────────

/// 1 適用 = 1 行で、固定文言・debug 水準・全段フィールド常時出現・実行されなかった段は 0、が成立する。
///
/// 注入した [`Instant`] は互いに弁別可能な区間（1ms / 7ms / 2ms・合計 12ms）で組むため、段の取り違え
/// （cache と compose の入替・total と upload の混同）はすべて RED になる。Insert は `mark` を呼ばない
/// ——これが「実行されなかった段」で、フィールドが消えても 0 以外が出ても RED になる。フィールド名の集合は
/// ちょうどで固定し（部分一致でなく名前集合の等価）、撤去済みフィールド（リサンプル段・その確保計数）が
/// 行に現れないことも併せて固定する。
///
/// # 殺す誤実装
///
/// - スキップ段のフィールドを出さない（`Option` を条件付き emit する）→ フィールド欠落で RED
/// - 段の区間を「起点からの累積」で取る → t_compose_us が 8000 になり RED
/// - `t_total_us` を段の総和で埋める → 10000 になり RED（合計は起点〜emit の全区間）
/// - `debug!` を `trace!`／`info!` へ動かす → level assert で RED
/// - 固定文言を変える → 行が 1 本も見つからず RED
/// - 撤去済みフィールド（`t_resample_us` 等）を出す／段数を 4 以外に戻す → 名前集合の等価が RED
#[test]
fn emits_single_debug_line_with_all_stage_fields_and_zero_for_skipped_stages() {
    let t0 = Instant::now();
    let mut timing = FrameTiming::start_at(t0);
    timing.mark_at(Stage::CacheLookup, t0 + Duration::from_millis(1));
    timing.mark_at(Stage::Compose, t0 + Duration::from_millis(8));
    // Insert は実行されなかった段（mark を呼ばない）。
    timing.mark_at(Stage::Upload, t0 + Duration::from_millis(10));
    timing.mark_at(Stage::Nodes, t0 + Duration::from_millis(11));

    let ((), events) = capture(|| {
        timing.emit_at(&ctx(), allocs(), t0 + Duration::from_millis(12));
    });

    let lines = perf_lines(&events);
    assert_eq!(
        lines.len(),
        1,
        "1 適用 1 行の契約が壊れている（捕捉列: {events:?}）"
    );
    let ev = &lines[0];

    assert_eq!(
        ev.level,
        tracing::Level::DEBUG,
        "perf サマリ行は開発者向け詳細水準（debug）の常設ログであること（Requirement 1.2）"
    );

    assert_eq!(field(ev, "t_cache_us"), "1000", "キャッシュ照会段の区間");
    assert_eq!(
        field(ev, "t_compose_us"),
        "7000",
        "合成段の区間（累積でない）"
    );
    assert_eq!(
        field(ev, "t_mask_us"),
        "0",
        "実行されなかった段は 0 で出ること"
    );
    assert_eq!(field(ev, "t_upload_us"), "2000", "頁と葉の用意の段の区間");
    assert_eq!(field(ev, "t_nodes_us"), "1000", "節の写しの段の区間");
    assert_eq!(
        field(ev, "t_total_us"),
        "12000",
        "合計は起点〜emit の全区間（段の総和ではない）"
    );

    // 適用対象の識別子・引き当ての可否・合成キーのハッシュ。
    assert_eq!(field(ev, "target_id"), "TargetId(7)");
    assert_eq!(field(ev, "surface_id"), "1410");
    assert_eq!(field(ev, "cache_hit"), "false");
    assert_eq!(field(ev, "key_hash"), format!("{}", 0xdead_beef_u64));

    // 確保計数（値は呼び手から素通し）。
    assert_eq!(
        field(ev, "alloc_compose_dst"),
        "0",
        "CPU の合成先はもう無い"
    );
    assert_eq!(field(ev, "alloc_mask"), "0", "α マスクはもう作らない");
    assert_eq!(field(ev, "alloc_plan"), "3");
    assert_eq!(field(ev, "node_rebuilds"), "5");
    assert_eq!(field(ev, "plan_items"), "6");
    assert_eq!(field(ev, "plan_groups"), "2");

    // フィールド名の集合を「ちょうど」で固定する（部分一致でなく名前集合の等価）。`message` は tracing の
    // 既定フィールドなので比較対象から除く。
    let actual_names: Vec<&str> = ev
        .field_names_sorted()
        .into_iter()
        .filter(|name| *name != "message")
        .collect();
    assert_eq!(
        actual_names,
        expected_field_names(),
        "perf サマリ行のフィールド集合が段 5・フィールド 11(+frame+節の写しの 5 欄) と一致しない（{:?})",
        ev.fields
    );
}

/// 1 段も記録されなかった適用でも 4 段すべてのフィールドが 0 で出る（早期の成立・全段スキップという
/// 極端形でも行の形が崩れない）。
///
/// これは「フィールドを記録済みの段だけ出す」実装を構造的に殺す檻である。
#[test]
fn all_stage_fields_appear_as_zero_when_nothing_was_marked() {
    let t0 = Instant::now();
    let timing = FrameTiming::start_at(t0);

    let ((), events) = capture(|| {
        timing.emit_at(
            &ctx(),
            BudgetDelta::default(),
            t0 + Duration::from_micros(42),
        );
    });

    let lines = perf_lines(&events);
    assert_eq!(lines.len(), 1, "全段スキップでも 1 行は出ること");
    let ev = &lines[0];

    for name in [
        "t_cache_us",
        "t_compose_us",
        "t_mask_us",
        "t_upload_us",
        "t_nodes_us",
    ] {
        assert_eq!(
            field(ev, name),
            "0",
            "実行されなかった段 `{name}` は 0 で出ること"
        );
    }
    assert_eq!(field(ev, "t_total_us"), "42", "合計は起点〜emit の全区間");
    for name in ALLOC_FIELDS {
        assert_eq!(field(ev, name), "0", "既定の確保計数は 0");
    }
}

/// 公開シーム（実時計）でも同一スキーマの行が 1 本出る。
///
/// `start`／`mark` は subscriber 未設置でも呼べて panic しない（＝表示経路がログ設定で分岐しない）ことを、
/// subscriber スコープの外で計測してから中で emit する形で示す。実時間の値には assert しない。
#[test]
fn public_clock_seam_emits_the_same_schema() {
    let mut timing = FrameTiming::start();
    timing.mark(Stage::CacheLookup);
    timing.mark(Stage::Compose);
    timing.mark(Stage::Upload);

    let ((), events) = capture(|| {
        timing.emit(&ctx(), allocs());
    });

    let lines = perf_lines(&events);
    assert_eq!(lines.len(), 1, "公開シームでも 1 適用 1 行");
    let ev = &lines[0];
    for name in STAGE_FIELDS.iter().chain(ALLOC_FIELDS.iter()) {
        assert!(
            ev.field(name).is_some(),
            "公開シーム経由でもフィールド `{name}` が出ること（{:?}）",
            ev.fields
        );
    }
    // 実行されなかった段は実時計でも 0（値が時間依存にならない唯一の段）。
    assert_eq!(field(ev, "t_mask_us"), "0");
}

/// 同一段の二重記録は `debug_assert` で拒否する。
///
/// 常時テストは debug_assertions 有効で走るため檻として成立する。release ビルドでは
/// `debug_assert` が消えるので、このテストは `debug_assertions` 下でのみ有効にする。
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "同一段の二重記録")]
fn marking_the_same_stage_twice_is_rejected() {
    let t0 = Instant::now();
    let mut timing = FrameTiming::start_at(t0);
    timing.mark_at(Stage::Compose, t0 + Duration::from_millis(1));
    timing.mark_at(Stage::Compose, t0 + Duration::from_millis(2));
}

/// `key_hash` は run 内で安定（同一キー → 同一値）かつ、キー要素（surface_id・binds・pattern）の
/// いずれか 1 つでも違えば別値になる。
///
/// 表示スケール k はキー要素ではない（`compose_key_hash` は k 引数を持たず、合成結果は原寸で k に依らない）
/// ので、k 差を弁別する檻はここでは持たない。
///
/// 判定スクリプトはこの値の異なり数を「必要スロット数の実測根拠」として数えるため、
/// ⑴同一キーで揺れる（プロセス毎ランダム化ハッシュ）→ 異なり数が過大になり裁定材料が壊れる
/// ⑵キー要素を取りこぼす（例: pattern を混ぜない）→ 異なり数が過少になり同じく壊れる。
/// 本檻は両方向を殺す。
#[test]
fn compose_key_hash_is_stable_and_separates_every_key_element() {
    let binds = BindSet::from_ids([1, 2, 3]);
    let pattern = pattern_overlay_at(5, 20, 3, -4);

    let base = compose_key_hash(1000, &binds, &pattern);

    // ⑴ 同一キーは同一値（同一 run 内での安定性）。
    assert_eq!(
        base,
        compose_key_hash(1000, &binds, &pattern),
        "同一キーで key_hash が揺れている（非ランダム化ハッシュであること）"
    );
    // 別インスタンスから組み直した等価キーでも同一値（値等価に従う）。
    assert_eq!(
        base,
        compose_key_hash(1000, &BindSet::from_ids([3, 2, 1]), &pattern.clone()),
        "値等価なキーは同一 key_hash になること（BindSet は昇順正準）"
    );

    // ⑵ キー要素ごとの弁別。
    assert_ne!(
        base,
        compose_key_hash(1001, &binds, &pattern),
        "surface_id 差が key_hash に現れていない"
    );
    assert_ne!(
        base,
        compose_key_hash(1000, &BindSet::from_ids([1, 2]), &pattern),
        "binds 差が key_hash に現れていない"
    );
    let other_pattern = pattern_overlay_at(5, 21, 3, -4);
    assert_ne!(
        base,
        compose_key_hash(1000, &binds, &other_pattern),
        "pattern 差（コマの surface_id）が key_hash に現れていない"
    );
    let shifted_pattern = pattern_overlay_at(5, 20, 3, -5);
    assert_ne!(
        base,
        compose_key_hash(1000, &binds, &shifted_pattern),
        "pattern 差（コマのオフセット）が key_hash に現れていない"
    );
    assert_ne!(
        base,
        compose_key_hash(1000, &binds, &PatternState::default()),
        "pattern 不在との差が key_hash に現れていない"
    );

    // ⑶ コマの描画メソッド差。`ComposeMethod` は判別子で混ぜるが、`Blend` は**内側の
    // [`BlendMode`] が意味を分ける**ため、判別子だけでは `Blend(Multiply)` と `Blend(Screen)` が
    // 同一ハッシュになる（系統的衝突＝異なりキー数を過少に見積もる向き）。
    let with_method = |method: ComposeMethod| {
        let mut p = PatternState::default();
        p.set(
            5,
            PatternFrame {
                surface_id: 20,
                method,
                x: 3,
                y: -4,
            },
        );
        p
    };
    assert_ne!(
        base,
        compose_key_hash(1000, &binds, &with_method(ComposeMethod::Replace)),
        "描画メソッド差（variant）が key_hash に現れていない"
    );
    let blend_multiply = with_method(ComposeMethod::Blend(BlendMode::new(BlendKind::Multiply)));
    let blend_screen = with_method(ComposeMethod::Blend(BlendMode::new(BlendKind::Screen)));
    assert_ne!(
        compose_key_hash(1000, &binds, &blend_multiply),
        compose_key_hash(1000, &binds, &blend_screen),
        "Blend の内側ブレンド種別差（Multiply / Screen）が key_hash に現れていない"
    );
    let blend_multiply_atop =
        with_method(ComposeMethod::Blend(BlendMode::atop(BlendKind::Multiply)));
    assert_ne!(
        compose_key_hash(1000, &binds, &blend_multiply),
        compose_key_hash(1000, &binds, &blend_multiply_atop),
        "Blend の SOURCE_ATOP の組の差が key_hash に現れていない"
    );
}

/// 部品の欄・動く絵の子の欄・「消えている」も鍵に混ざる。どれか 1 つだけが
/// 違う形で鍵が分かれないと、動く部品と動く絵の異なりキー数が過少になる。
///
/// 一番上の欄だけの `PatternState` の鍵は、混ぜる欄を足す前に採った値と
/// 同じ値に固定する——前の run の perf の行と異なりキー数を比べられるようにするため。
#[test]
fn compose_key_hash_mixes_part_film_and_blank_cells_and_keeps_top_only_keys() {
    use areka_emo_compose::import::ImportKey;
    use areka_emo_compose::{FilmId, ImportFrame};

    let frame = |surface_id: u32| PatternFrame {
        surface_id,
        method: ComposeMethod::Overlay,
        x: 3,
        y: -4,
    };
    let binds = BindSet::from_ids([1, 2, 3]);
    let top_only = {
        let mut p = PatternState::default();
        p.set(5, frame(20));
        p.set(7, frame(30));
        p
    };

    // 一番上の欄だけの鍵は前と同じ値（混ぜる欄を足す前に採った値）。
    assert_eq!(
        compose_key_hash(1000, &binds, &top_only),
        TOP_ONLY_KEY_BEFORE_4_1,
        "一番上の欄だけの鍵が前の値から変わった"
    );
    assert_eq!(
        compose_key_hash(1000, &binds, &PatternState::default()),
        EMPTY_KEY_BEFORE_4_1,
        "空の pattern の鍵が前の値から変わった"
    );

    let with = |edit: &dyn Fn(&mut PatternState)| {
        let mut p = top_only.clone();
        edit(&mut p);
        compose_key_hash(1000, &binds, &p)
    };

    // ⑴ 部品の欄だけが違う（在る／無い・コマ違い・部品の番号違い）。
    let part_a = with(&|p| p.set_part(40, 0, frame(41)));
    assert_ne!(
        part_a,
        compose_key_hash(1000, &binds, &top_only),
        "部品の欄の有無が鍵に現れていない"
    );
    assert_ne!(
        part_a,
        with(&|p| p.set_part(40, 0, frame(42))),
        "部品の欄のコマ違いが鍵に現れていない"
    );
    assert_ne!(
        part_a,
        with(&|p| p.set_part(43, 0, frame(41))),
        "部品の番号違いが鍵に現れていない"
    );

    // ⑵ 動く絵の子の欄だけが違う（在る／無い・絵の番号違い・子の番号違い）。
    let film_a = with(&|p| p.set_film(FilmId(1), 3));
    assert_ne!(
        film_a,
        compose_key_hash(1000, &binds, &top_only),
        "子の欄の有無が鍵に現れていない"
    );
    assert_ne!(
        film_a,
        with(&|p| p.set_film(FilmId(1), 4)),
        "子の欄の絵の番号違いが鍵に現れていない"
    );
    assert_ne!(
        film_a,
        with(&|p| p.set_film(FilmId(2), 3)),
        "子の番号違いが鍵に現れていない"
    );

    // ⑶ 「消えている」だけが違う（一番上・部品の両方。消えている欄と載っていない欄を分ける）。
    assert_ne!(
        with(&|p| p.set_blank(9)),
        compose_key_hash(1000, &binds, &top_only),
        "一番上の「消えている」が鍵に現れていない"
    );
    assert_ne!(
        with(&|p| p.set_blank(9)),
        with(&|p| p.set_blank(8)),
        "「消えている」の animation の番号違いが鍵に現れていない"
    );
    assert_ne!(
        with(&|p| p.set_part_blank(40, 0)),
        compose_key_hash(1000, &binds, &top_only),
        "部品の「消えている」が鍵に現れていない"
    );
    assert_ne!(
        with(&|p| p.set_part_blank(40, 0)),
        part_a,
        "部品の「消えている」とコマの違いが鍵に現れていない"
    );

    // ⑷ 取り込んだ絵のコマと取り込んだ絵の子の欄だけが違う。
    let pic = |picture, x| ImportFrame { picture, x, y: 0 };
    let import_a = with(&|p| p.set_import(9, pic(3, 0)));
    assert_ne!(
        import_a,
        compose_key_hash(1000, &binds, &top_only),
        "取り込んだ絵のコマの有無が鍵に現れていない"
    );
    assert_ne!(
        import_a,
        with(&|p| p.set_import(9, pic(4, 0))),
        "取り込んだ絵の番号違いが鍵に現れていない"
    );
    assert_ne!(
        import_a,
        with(&|p| p.set_import(9, pic(3, 1))),
        "取り込んだ絵の位置違いが鍵に現れていない"
    );
    assert_ne!(
        with(&|p| p.set_part_import(40, 0, pic(3, 0))),
        compose_key_hash(1000, &binds, &top_only),
        "部品の取り込んだ絵のコマが鍵に現れていない"
    );
    let key = |position| ImportKey {
        surface: 1000,
        animation: 9,
        position,
    };
    let child_a = with(&|p| p.set_import_child(key(0), 3));
    assert_ne!(
        child_a,
        compose_key_hash(1000, &binds, &top_only),
        "取り込んだ絵の子の欄の有無が鍵に現れていない"
    );
    assert_ne!(
        child_a,
        with(&|p| p.set_import_child(key(1), 3)),
        "取り込んだ絵の子の鍵違いが鍵に現れていない"
    );
}

/// 混ぜる欄を足す前（`fb2fe2da`）で採った、一番上の欄だけの鍵（`top_only`）。
const TOP_ONLY_KEY_BEFORE_4_1: u64 = 14_085_681_545_705_343_205;
/// 同じく、空の pattern の鍵。
const EMPTY_KEY_BEFORE_4_1: u64 = 15_420_910_580_374_833_391;

/// 未知の描画メソッドは名前まで鍵に混ぜる——判別子だけだと名前の違う `Unknown` が同じ
/// `key_hash` になり、perf の行の異なり鍵の数を少なく数える（`Blend` の内側と同じ穴）。
#[test]
fn compose_key_hash_separates_unknown_methods_by_name() {
    let key = |name: &str| {
        let mut pattern = PatternState::default();
        pattern.set(
            5,
            PatternFrame {
                surface_id: 20,
                method: ComposeMethod::Unknown(name.into()),
                x: 0,
                y: 0,
            },
        );
        compose_key_hash(1000, &BindSet::from_ids([1]), &pattern)
    };
    assert_ne!(
        key("future"),
        key("other"),
        "名前の違う未知のメソッドが同じ鍵"
    );
    assert_eq!(
        key("future"),
        key("future"),
        "同じ名前の未知のメソッドで鍵が揺れる"
    );
}

/// 重ね方 13 のコマは規則ごとに鍵が分かれる——全部が 1 つの鍵に潰れると、perf の行の異なり鍵の数を
/// 少なく数える（`Blend` の内側と同じ穴）。
#[test]
fn compose_key_hash_separates_composite_rules() {
    let key = |rule: CompositeRule| {
        let mut pattern = PatternState::default();
        pattern.set(
            5,
            PatternFrame {
                surface_id: 20,
                method: ComposeMethod::Composite(rule),
                x: 0,
                y: 0,
            },
        );
        compose_key_hash(1000, &BindSet::from_ids([1]), &pattern)
    };
    assert_ne!(
        key(CompositeRule::Xor),
        key(CompositeRule::Plus),
        "規則の違う重ね方のコマが同じ鍵"
    );
    let keys: std::collections::HashSet<u64> = CompositeRule::ALL.iter().map(|&r| key(r)).collect();
    assert_eq!(keys.len(), CompositeRule::ALL.len());
}
