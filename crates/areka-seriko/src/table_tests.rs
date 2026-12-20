use super::*;
use crate::test_support::capture_text;
use areka_emo_compose::{BlendKind, BlendMode};
use areka_parsers::shell::{
    Animation, AppendTarget, DefRef, DrawMethod, Interval, Pattern, PatternWait, Shell, Surface,
};
use dola::time::testing::ms;

/// コマ 1 本（index/method/surface_id/wait/x/y）。
fn pat(index: u32, method: &str, surface_id: i64, wait: u32, x: i64, y: i64) -> Pattern {
    Pattern {
        index,
        method: DrawMethod::new(method.to_string()),
        surface_id,
        target: surface_id.to_string(),
        wait: PatternWait::fixed(wait),
        x,
        y,
    }
}

/// animation 1 本（id/interval/patterns）。
fn anim(id: u32, interval: Interval, patterns: Vec<Pattern>) -> Animation {
    Animation {
        options: Default::default(),
        id,
        interval,
        patterns,
    }
}

/// animation 群を持つ plain surface 1 件（単一 id 形）。
fn surface_with(id: u32, animations: Vec<Animation>) -> Surface {
    Surface {
        targets: vec![AppendTarget::Single(id)],
        elements: Vec::new(),
        collisions: Vec::new(),
        animations,
    }
}

/// surfaces を 1 対 1（登場順）で definitions に対応させた `Shell` を build して `EmoWorld` を得る。
fn world_of(surfaces: Vec<Surface>) -> EmoWorld {
    let definitions = (0..surfaces.len()).map(DefRef::Surface).collect();
    let shell = Shell {
        surfaces,
        appends: Vec::new(),
        aliases: Vec::new(),
        animation_sort: None,
        collision_sort: None,
        definitions,
    };
    EmoWorld::build(&shell)
}

// ── 3 点完了ケージ (1): 採録フィルタ ──────────────────────────────────────

/// (1) kero(`interval,random,4`)＋sakura(`interval,bind+random,4`)＋非駆動(Bind/Other) を含む
/// 世界から、抽選で動くのは Random/BindRandom の 2 アニメのみ。純 Bind は呼ばれるだけ（`CallOnly`）
/// として載り、**読み替えの対象でない** `Other` は非採録
/// かつ `debug!` で記録され、元語彙 `yen-e` を含む。読み替えの対象 2 語（`sometimes`・`rarely`）は
/// 採録側であり、別の檻 `table_interval_words_tests.rs` が留める。
#[test]
fn random_and_bindrandom_draw_bind_is_call_only_others_debug_logged() {
    // kero: surface10・animation0・random,4・疎 index 0/1/3（frames 2106→2110→-1 停止）。
    let kero = surface_with(
        10,
        vec![anim(
            0,
            Interval::Random { k: 4 },
            vec![
                pat(0, "overlay", 2106, 0, 0, 0),
                pat(1, "overlay", 2110, 40, 0, 0),
                pat(3, "overlay", -1, 80, 0, 0),
            ],
        )],
    );
    // sakura: surface20・animation7・bind+random,4・index 1/2/3（frames 1412→1411→1410）。
    let sakura = surface_with(
        20,
        vec![anim(
            7,
            Interval::BindRandom { k: 4 },
            vec![
                pat(1, "overlay", 1412, 0, 0, 0),
                pat(2, "overlay", 1411, 150, 0, 0),
                pat(3, "overlay", 1410, 22, 0, 0),
            ],
        )],
    );
    // 非駆動: surface30 に Bind（静的着せ替え）と Other("yen-e")（読み替えの対象でない語彙）。
    let non_driven = surface_with(
        30,
        vec![
            anim(1, Interval::Bind, vec![pat(0, "overlay", 1100, 0, 0, 0)]),
            anim(
                2,
                Interval::Other("yen-e".into()),
                vec![pat(0, "overlay", 1200, 0, 0, 0)],
            ),
        ],
    );

    let world = world_of(vec![kero, sakura, non_driven]);

    let mut table = None;
    let logs = capture_text(|| {
        table = Some(AnimationTable::from_world(&world));
    });
    let table = table.unwrap();

    // kero: 1 アニメ・Random{4}・pattern index 昇順（0/1/3・疎許容）。
    let kero_anims = table.animations(10);
    assert_eq!(kero_anims.len(), 1, "surface10 は kero アニメ 1 本のみ採録");
    assert_eq!(kero_anims[0].id, 0);
    assert_eq!(kero_anims[0].trigger, LoopTrigger::Random { k: 4 });
    let kero_surfaces: Vec<i64> = kero_anims[0].frames.iter().map(|f| f.surface_id).collect();
    assert_eq!(
        kero_surfaces,
        vec![2106, 2110, -1],
        "index 昇順で 2106→2110→-1（停止センチネル保持）"
    );
    let kero_waits: Vec<TimeSpan> = kero_anims[0].frames.iter().map(|f| f.wait.min()).collect();
    assert_eq!(
        kero_waits,
        vec![ms(0), ms(40), ms(80)],
        "wait は書かれたミリ秒のまま"
    );

    // sakura: 1 アニメ・BindRandom{4}・index 昇順 1/2/3。
    let sakura_anims = table.animations(20);
    assert_eq!(
        sakura_anims.len(),
        1,
        "surface20 は sakura アニメ 1 本のみ採録"
    );
    assert_eq!(sakura_anims[0].id, 7);
    assert_eq!(sakura_anims[0].trigger, LoopTrigger::BindRandom { k: 4 });
    let sakura_surfaces: Vec<i64> = sakura_anims[0]
        .frames
        .iter()
        .map(|f| f.surface_id)
        .collect();
    assert_eq!(sakura_surfaces, vec![1412, 1411, 1410]);

    // 非駆動 surface30 は純 Bind だけが呼ばれるだけとして載り、Other は非採録。
    let call_only: Vec<(u32, LoopTrigger)> = table
        .animations(30)
        .iter()
        .map(|a| (a.id, a.trigger))
        .collect();
    assert_eq!(
        call_only,
        vec![(1, LoopTrigger::CallOnly)],
        "純 Bind は CallOnly・Other は非採録"
    );

    // 全体で採録アニメは 3 本（kero・sakura・surface30 の CallOnly）。
    let recorded: usize = table.animations.values().map(Vec::len).sum();
    assert_eq!(
        recorded, 3,
        "採録は kero・sakura・surface30 の CallOnly の 3 本"
    );

    // debug! ログ: Other が非採録として記録され、元語彙 yen-e を含む。
    assert!(
        logs.contains("level=DEBUG"),
        "非採録は debug! で記録: {logs}"
    );
    assert!(
        logs.contains("yen-e"),
        "Other の元語彙 yen-e が debug! に記録される: {logs}"
    );
    assert!(
        logs.contains("vocab=\"yen-e\""),
        "元語彙は discriminating field vocab として載る: {logs}"
    );
}

// ── 3 点完了ケージ (2): 縮退ガード（k==0／コマ列空） ────────────────────────

/// (2) `k == 0`（1/0 定義不能）とコマ列空のアニメは非採録かつ `warn!`。
#[test]
fn zero_k_and_empty_frames_are_not_recorded_with_warn() {
    // surface40: k==0（コマは有るが k 不正）と、コマ列空（k は有効だが frames 空）。
    let degenerate = surface_with(
        40,
        vec![
            anim(
                1,
                Interval::Random { k: 0 },
                vec![pat(0, "overlay", 999, 0, 0, 0)],
            ),
            anim(2, Interval::Random { k: 4 }, Vec::new()),
        ],
    );

    let world = world_of(vec![degenerate]);
    let mut table = None;
    let logs = capture_text(|| {
        table = Some(AnimationTable::from_world(&world));
    });
    let table = table.unwrap();

    // どちらも非採録＝表は空。
    assert!(table.animations(40).is_empty(), "k==0／コマ空は非採録");
    assert!(table.is_empty(), "採録アニメ皆無＝表は空");

    // warn! が両ガードで発火する。
    assert!(
        logs.contains("level=WARN"),
        "縮退ガードは warn! で記録: {logs}"
    );
    assert!(
        logs.contains("k==0 は 1/N 抽選が定義不能"),
        "k==0 の非採録 warn!: {logs}"
    );
    assert!(
        logs.contains("コマ列が空のアニメは非採録"),
        "コマ列空の非採録 warn!: {logs}"
    );
}

// ── 3 点完了ケージ (3): method 解決＋pattern index 昇順整列 ──────────────────

/// (3) method は構築時に `ComposeMethod::from_name` で解決される（overlay→Overlay・
/// add/bind 同義→Overlay・base→Base・blend-multiply→Blend・未知→Unknown）。
/// コマは宣言順が乱れていても pattern index 昇順へ整列される（疎 index 許容）。
#[test]
fn method_is_resolved_and_frames_sorted_by_pattern_index() {
    // surface50: 宣言順を index 降順で与え（整列を証明）、多彩な method 語彙を混ぜる。
    let s = surface_with(
        50,
        vec![anim(
            3,
            Interval::Random { k: 2 },
            vec![
                pat(5, "someFutureMethod", 505, 0, 0, 0), // 未知 → Unknown
                pat(2, "blend-multiply", 502, 0, 0, 0),   // blend → Blend(Multiply)
                pat(0, "overlay", 500, 0, 0, 0),          // overlay → Overlay
                pat(1, "add", 501, 0, 0, 0),              // add 同義 → Overlay
                pat(4, "base", 504, 0, 0, 0),             // base → Base（シーム・未実装）
            ],
        )],
    );

    let world = world_of(vec![s]);
    let table = AnimationTable::from_world(&world);

    let anims = table.animations(50);
    assert_eq!(anims.len(), 1);
    let frames = &anims[0].frames;

    // pattern index 昇順へ整列（宣言順 5/2/0/1/4 → 0/1/2/4/5）。疎 index（3 欠番）許容。
    let ids: Vec<i64> = frames.iter().map(|f| f.surface_id).collect();
    assert_eq!(
        ids,
        vec![500, 501, 502, 504, 505],
        "pattern index 昇順に整列（疎許容）"
    );

    // method 解決（完全語彙の型値）。
    assert_eq!(frames[0].method, ComposeMethod::Overlay, "overlay→Overlay");
    assert_eq!(frames[1].method, ComposeMethod::Overlay, "add 同義→Overlay");
    assert_eq!(
        frames[2].method,
        ComposeMethod::Blend(BlendMode::new(BlendKind::Multiply)),
        "blend-multiply→Blend(Multiply)"
    );
    assert_eq!(frames[3].method, ComposeMethod::Base, "base→Base（シーム）");
    assert_eq!(
        frames[4].method,
        ComposeMethod::Unknown("someFutureMethod".into()),
        "未知→Unknown（原文保持）"
    );

    // 駆動判定は 7 つの意味（下流 method ゲートの土台）。
    assert!(frames[0].method.is_implemented());
    assert!(frames[1].method.is_implemented());
    assert!(frames[2].method.is_implemented());
    assert!(frames[3].method.is_implemented());
    assert!(!frames[4].method.is_implemented());
}

// ── 補助 API ／ 事後条件 ──────────────────────────────────────────────────

/// `empty()` は空表・`animations` は不在 id で空スライス・`is_empty` は真。
#[test]
fn empty_table_api() {
    let t = AnimationTable::empty();
    assert!(t.is_empty());
    assert!(t.animations(0).is_empty());
    assert!(t.animations(9999).is_empty());
}

/// 採録済み表の全アニメは frames 非空・抽選は `k >= 1`・`always` は周期＝待ちの合計（≥ 1）。
#[test]
fn recorded_anims_satisfy_postconditions() {
    let kero = surface_with(
        10,
        vec![
            anim(
                0,
                Interval::Random { k: 4 },
                vec![pat(0, "overlay", 2106, 0, 0, 0)],
            ),
            anim(
                1,
                Interval::Other("always".into()),
                vec![
                    pat(0, "overlay", 2106, 0, 0, 0),
                    pat(1, "overlay", 2110, 40, 0, 0),
                ],
            ),
        ],
    );
    let world = world_of(vec![kero]);
    let table = AnimationTable::from_world(&world);
    assert_eq!(table.animations(10).len(), 2);
    for anim in table.animations(10) {
        assert!(!anim.frames.is_empty(), "採録アニメの frames は非空");
        match anim.trigger {
            LoopTrigger::Random { k } | LoopTrigger::BindRandom { k } => {
                assert!(k >= 1, "採録アニメの k は >= 1");
            }
            LoopTrigger::Always { lap, .. } => {
                assert_eq!(
                    lap,
                    LapLength::Fixed(total_wait(&anim.frames)),
                    "周期は待ちの合計"
                );
            }
            // この検体は 3 語を書いていない（型が 0 を持てないので確かめる値も無い）。
            LoopTrigger::Runonce
            | LoopTrigger::Periodic { .. }
            | LoopTrigger::Talk { .. }
            | LoopTrigger::CallOnly => {}
        }
    }
}

/// 型で組んだ `periodic,0`・`talk,0` は採らず、語ごとに `warn!` を 1 行出す（読み手は 0 を型へ写さないが
/// 型は 0 を持てる）。
#[test]
fn zero_periodic_and_talk_are_warned_and_not_recorded() {
    let one = || vec![pat(0, "overlay", 2106, 0, 0, 0)];
    let s = surface_with(
        10,
        vec![
            anim(0, Interval::Periodic { secs: 0 }, one()),
            anim(1, Interval::Talk { n: 0 }, one()),
        ],
    );
    let world = world_of(vec![s]);
    let mut table = None;
    let logs = capture_text(|| table = Some(AnimationTable::from_world(&world)));
    assert!(table.unwrap().animations(10).is_empty(), "0 は採らない");
    assert_eq!(logs.matches("数値が無効ゆえ非採録").count(), 2, "{logs}");
    assert!(
        logs.contains("periodic,0") && logs.contains("talk,0"),
        "{logs}"
    );
}

/// 動く絵の子の待ちの合計が 0 なら子の行を採らず、パスを添えて `warn!` を 1 行出す（周期を作れない）。
#[test]
fn film_with_zero_total_wait_is_warned_and_not_recorded() {
    let world = crate::test_support::film_world(
        "surface0\n{\nelement0,overlay,still.apng,0,0\n}\n",
        &[("still.apng", FilmId(3))],
    );
    let sheet = crate::test_support::film_sheet(FilmId(3), "still.apng", &[0, 0], None);
    let mut table = None;
    let logs = capture_text(|| {
        table = Some(AnimationTable::from_world_and_films(
            &world,
            std::iter::once(&sheet),
            &[],
        ))
    });
    let table = table.unwrap();
    assert!(table.part_animations(PartKey::Film(FilmId(3))).is_empty());
    assert!(!table.has_animated_parts() && !table.is_continuous());
    assert_eq!(
        logs.matches("待ち時間の合計が 0 ゆえ非採録").count(),
        1,
        "{logs}"
    );
    assert!(logs.contains("still.apng"), "{logs}");
}

/// `AnimationTable` がスレッド越え所有に耐える（`Send`）。
#[test]
fn table_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<AnimationTable>();
    assert_send::<LoopAnimation>();
    assert_send::<LoopFrame>();
    assert_send::<LoopTrigger>();
}
