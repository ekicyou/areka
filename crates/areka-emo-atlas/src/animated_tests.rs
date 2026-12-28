//! 焼く入口の動く絵の枝の結合テスト。
//!
//! 偽の読み手 `MemoryDecoder` で、全コマを読めた動く絵が本番と同じ入口 `bake_with_limits` を
//! 通ってアトラスへ載ることを確かめる。ファイルにも検体にも依存しない。
use crate::decode::{AnimatedImage, AnimationFrame, AnimationInfo, DecodedImage, MemoryDecoder};
use crate::limits::AnimationLimits;
use crate::manifest::SurfaceSet;
use crate::normalize::UseSelfAlpha;
use crate::pack::PackConfig;
use crate::table::{AtlasTable, ElementId, LoopCount, SetId};
use crate::test_support::{
    BROKEN, FELL_BACK, KEYED, OVER, dump, elem, full, params, surface, view,
};
use crate::{BakeResult, bake_with_limits};
use areka_parsers::shell::Surface;
use std::num::NonZeroU32;
use std::path::Path;

type Px = [u8; 4];

const BASE: &str = "shell/master";
const CLEAR: Px = [0, 0, 0, 0];
const K0: Px = [10, 20, 30, 255];
const K1: Px = [40, 50, 60, 255];
const X: Px = [70, 80, 90, 255];
const Y: Px = [100, 110, 120, 255];

/// 名前を並べたシェル（面 0 に 1 層ずつ）。
fn shell_of(names: &[&str]) -> Vec<Surface> {
    let elements = names
        .iter()
        .enumerate()
        .map(|(layer, path)| elem(layer as u32, path))
        .collect();
    vec![surface(0, elements)]
}

/// 2×2 の絵（画素は左上から行順）。
fn image(px: [Px; 4], has_alpha: bool) -> DecodedImage {
    crate::test_support::image(2, 2, has_alpha, &px)
}

fn animated(frames: &[([Px; 4], u32)], has_alpha: bool) -> AnimatedImage {
    AnimatedImage {
        frames: frames
            .iter()
            .map(|&(px, delay_ms)| AnimationFrame {
                image: image(px, has_alpha),
                delay_ms,
            })
            .collect(),
        loop_count: LoopCount::Finite(NonZeroU32::new(3).unwrap()),
    }
}

/// 静止画 a.png・c.png を登録した偽の読み手。
fn stills() -> MemoryDecoder {
    let mut dec = MemoryDecoder::new();
    for (rel, px) in [("a.png", [X; 4]), ("c.png", [Y; 4])] {
        insert_still(&mut dec, rel, image(px, true));
    }
    dec
}

/// anim.png を動く絵として登録した偽の読み手（全コマの答えだけを使う）。
fn with_animation(anim: AnimatedImage) -> MemoryDecoder {
    let mut dec = stills();
    insert_anim(
        &mut dec,
        "anim.png",
        anim.frames.len() as u32,
        Err("first frame is not used here".into()),
        Ok(anim),
    );
    dec
}

fn bake(dec: &MemoryDecoder) -> BakeResult {
    let result = bake_in(
        dec,
        &["a.png", "anim.png", "c.png"],
        AnimationLimits::default(),
        PackConfig::default(),
    );
    assert!(result.errors.is_empty(), "no failures: {:?}", result.errors);
    result
}

/// 名前を並べたシェルを上限・設定つきで焼く（失敗の一覧は見ない）。
fn bake_in(
    dec: &MemoryDecoder,
    names: &[&str],
    limits: AnimationLimits,
    cfg: PackConfig,
) -> BakeResult {
    bake_as(dec, names, UseSelfAlpha::On, limits, cfg)
}

/// 名前を並べたシェルを宣言・上限・設定つきで焼く（失敗の一覧は見ない）。
fn bake_as(
    dec: &MemoryDecoder,
    names: &[&str],
    use_self_alpha: UseSelfAlpha,
    limits: AnimationLimits,
    cfg: PackConfig,
) -> BakeResult {
    let surfaces = shell_of(names);
    let sets = [SurfaceSet {
        surfaces: &surfaces,
        base_dir: Path::new(BASE),
        alpha_params: params(use_self_alpha),
        appends: 0..0,
    }];
    bake_with_limits(&sets, dec, cfg, limits)
}

/// `bake_in` に捕捉したログを添える。
fn bake_logged(
    dec: &MemoryDecoder,
    names: &[&str],
    limits: AnimationLimits,
    cfg: PackConfig,
) -> (BakeResult, String) {
    crate::log_capture::capture_logs(|| bake_in(dec, names, limits, cfg))
}

fn three_frames() -> AnimatedImage {
    animated(
        &[
            ([K0, X, X, X], 100),
            ([X, K0, X, X], 0),
            ([X, X, Y, K0], 70),
        ],
        true,
    )
}

/// 静止画の番号は動く絵を静止画に替えた場合と同じ・コマは末尾・鍵で 0 番・各コマが引ける。
#[test]
fn frames_follow_the_key_entries_and_the_key_resolves_to_frame_zero() {
    let anim = bake(&with_animation(three_frames())).table;
    let mut still_dec = stills();
    insert_still(&mut still_dec, "anim.png", image([K0, X, X, X], true));
    let still = bake(&still_dec).table;

    for rel in ["a.png", "anim.png", "c.png"] {
        assert_eq!(
            anim.resolve(SetId(0), rel),
            still.resolve(SetId(0), rel),
            "{rel}: same number as when the picture is still"
        );
    }
    assert_eq!(anim.len(), still.len() + 2, "two more frames at the tail");

    let parent = anim.resolve(SetId(0), "anim.png").unwrap();
    let a = anim.animation(parent).expect("parent answers its frames");
    assert_eq!(a.frames, vec![parent, ElementId(3), ElementId(4)]);
    assert_eq!(a.delays_ms, vec![100, 0, 70]);
    assert_eq!(a.loop_count, LoopCount::Finite(NonZeroU32::new(3).unwrap()));

    let want = [[K0, X, X, X], [X, K0, X, X], [X, X, Y, K0]];
    for (n, id) in a.frames.iter().enumerate() {
        assert_eq!(full(&anim, *id), want[n].to_vec(), "frame {n} pixels");
        assert_eq!(
            anim.key(*id),
            anim.key(parent),
            "frame {n} carries the parent key"
        );
    }
    assert_eq!(
        full(&anim, parent),
        full(&still, parent),
        "key shows frame 0"
    );
    for id in [
        anim.resolve(SetId(0), "a.png").unwrap(),
        ElementId(3),
        ElementId(4),
    ] {
        assert!(anim.animation(id).is_none(), "{id:?}: not a parent");
    }
}

/// 同じ入力から 2 回焼いて同じ表。
#[test]
fn baking_twice_gives_the_same_table() {
    let dec = with_animation(three_frames());
    assert_eq!(dump(&bake(&dec).table), dump(&bake(&dec).table));
}

/// 透明度の無い動く絵は、0 番のコマの左上の色だけを全コマから消す。
#[test]
fn opaque_animation_clears_only_frame_zero_top_left_from_every_frame() {
    let dec = with_animation(animated(
        &[
            ([K0, X, X, K0], 100),
            ([K1, K0, X, K0], 100),
            ([K0, K1, K0, X], 100),
        ],
        false,
    ));
    let table = bake(&dec).table;
    let parent = table.resolve(SetId(0), "anim.png").unwrap();
    let frames = table.animation(parent).unwrap().frames.clone();
    let want = [
        [CLEAR, X, X, CLEAR],
        [K1, CLEAR, X, CLEAR],
        [CLEAR, K1, CLEAR, X],
    ];
    for (n, id) in frames.iter().enumerate() {
        assert_eq!(full(&table, *id), want[n].to_vec(), "frame {n}");
    }
}

/// 全透明のコマは位置無しで番号と待ち時間を残し、全透明の記録は出さない。
#[test]
fn transparent_frame_keeps_its_number_and_delay_without_warning() {
    let dec = with_animation(animated(
        &[([K0; 4], 100), ([CLEAR; 4], 40), ([X; 4], 70)],
        true,
    ));
    let (result, log) = crate::log_capture::capture_logs(|| bake(&dec));
    let table = result.table;
    let parent = table.resolve(SetId(0), "anim.png").unwrap();
    let a = table.animation(parent).unwrap();
    assert_eq!(a.frames.len(), 3, "the transparent frame is not dropped");
    assert_eq!(a.delays_ms, vec![100, 40, 70]);
    let empty = table.entry(a.frames[1]);
    assert!(
        empty.placement.is_none(),
        "transparent frame has no placement"
    );
    assert_eq!((empty.original.w, empty.original.h), (2, 2));
    assert!(!log.contains("level=WARN"), "no warning: {log}");
}

/// 0 番のコマだけが全透明（見えない所から始まる動く絵）でも、鍵のエントリは位置無しで残り、
/// 全透明の記録は出さない。静止画なら記録する唯一の分かれ目。
#[test]
fn transparent_frame_zero_keeps_the_key_entry_without_warning() {
    let dec = with_animation(animated(
        &[([CLEAR; 4], 100), ([K0; 4], 40), ([X; 4], 70)],
        true,
    ));
    let (result, log) = crate::log_capture::capture_logs(|| bake(&dec));
    let table = result.table;
    let parent = table.resolve(SetId(0), "anim.png").unwrap();
    let a = table.animation(parent).unwrap();
    assert_eq!(a.delays_ms, vec![100, 40, 70]);
    let key = table.entry(parent);
    assert!(key.placement.is_none(), "frame 0 has no placement");
    assert_eq!((key.original.w, key.original.h), (2, 2));
    assert!(!log.contains("全透明"), "no all-transparent record: {log}");
}

/// 全部のコマが透明な動く絵にだけ、全透明の `debug!` を 1 回出す。
#[test]
fn all_transparent_animation_logs_one_debug() {
    let dec = with_animation(animated(&[([CLEAR; 4], 100), ([CLEAR; 4], 40)], true));
    let (result, log) = crate::log_capture::capture_logs(|| bake(&dec));
    let table = result.table;
    let parent = table.resolve(SetId(0), "anim.png").unwrap();
    assert_eq!(table.animation(parent).unwrap().frames.len(), 2);
    assert!(!log.contains("level=WARN"), "no warning: {log}");
    assert_eq!(log.matches("全透明").count(), 1, "one record: {log}");
    assert!(log.contains("anim.png"), "names the picture: {log}");
}

// ---- 1 枚へ縮める 3 段 ----

/// 上限で縮むときの全コマの答え。`decode_frames` が呼ばれれば `reason` にこの文が出る。
const NOT_READ: &str = "all frames must not be read";
/// 3 つの `warn!` に共通の欄。どの絵も組 0 に在る。
const SET: &str = " set=0 ";
const TARGET: &str = "target=areka_emo_atlas ";

/// `rel` を動く絵として登録する（見出しは 2×2・`frame_count` コマ）。
fn insert_anim(
    dec: &mut MemoryDecoder,
    rel: &str,
    frame_count: u32,
    first: Result<DecodedImage, String>,
    frames: Result<AnimatedImage, String>,
) {
    let info = AnimationInfo {
        width: 2,
        height: 2,
        frame_count,
    };
    let path = Path::new(BASE).join(rel);
    // 乗算しない読みも同じ画素で答える（`0` の宣言の焼きが読む側）。
    dec.insert_animated_unmultiplied(&path, first.clone(), frames.clone());
    dec.insert_animated(path, info, first, frames);
}

/// 今までの 1 枚読み（段 2）の答えを登録する。乗算しない読みも同じ画素で答える。
fn insert_still(dec: &mut MemoryDecoder, rel: &str, img: DecodedImage) {
    dec.insert_unmultiplied(Path::new(BASE).join(rel), img.clone());
    let DecodedImage {
        width,
        height,
        stride,
        bgra,
        has_alpha,
    } = img;
    dec.insert(
        Path::new(BASE).join(rel),
        width,
        height,
        stride,
        bgra,
        has_alpha,
    );
}

fn warns(log: &str) -> Vec<&str> {
    log.lines().filter(|l| l.contains("level=WARN")).collect()
}

/// 透明度を持たない 3 コマの動く絵。0 番の左上の色 K0 を抜くと 0 番は右下の 1 画素だけになる。
fn opaque_frames() -> AnimatedImage {
    animated(
        &[
            ([K0, K0, K0, X], 100),
            ([X, K0, K0, K0], 0),
            ([K1, X, X, X], 70),
        ],
        false,
    )
}

/// 縮める理由 1 つ。
struct Reason {
    name: &'static str,
    limits: AnimationLimits,
    cfg: PackConfig,
    /// `decode_frames` の答え。
    frames: Result<AnimatedImage, String>,
    /// 出るべき `warn!` の文と、その行に在るべき欄。
    warn: &'static str,
    says: &'static str,
}

/// 縮める理由 7 つと、寸法の食い違い。見出しはどれも 2×2・3 コマ。
fn reasons(anim: &AnimatedImage) -> Vec<Reason> {
    let d = AnimationLimits::default();
    let over = |name, limits, cfg, says| Reason {
        name,
        limits,
        cfg,
        frames: Err(NOT_READ.into()),
        warn: OVER,
        says,
    };
    let broken = |name, frames, says| Reason {
        name,
        limits: d,
        cfg: PackConfig::default(),
        frames,
        warn: BROKEN,
        says,
    };
    let mut two = anim.clone();
    two.frames.pop();
    let mut small = anim.clone();
    small.frames[2].image = DecodedImage {
        width: 1,
        height: 1,
        stride: 4,
        bgra: X.to_vec(),
        has_alpha: false,
    };
    vec![
        over(
            "frames",
            AnimationLimits { max_frames: 2, ..d },
            PackConfig::default(),
            "exceeded=\"frames\"",
        ),
        over(
            "pixels",
            AnimationLimits {
                max_pixels: 11,
                ..d
            },
            PackConfig::default(),
            "exceeded=\"pixels\"",
        ),
        over(
            "total pixels",
            AnimationLimits {
                max_total_pixels: 11,
                ..d
            },
            PackConfig::default(),
            "exceeded=\"total_pixels\"",
        ),
        // 2 + 2×1 > 3 で見出しはページに入らないが、切り詰めた 1 画素は入る。
        over(
            "page side",
            d,
            PackConfig {
                page_size: 3,
                padding: 1,
            },
            "exceeded=\"page_side\"",
        ),
        broken("frame count mismatch", Ok(two), "got 2 frames"),
        // 読めない形式（16 ビットの APNG など）も同じ道（`decode_frames` が文を返す）で、文が違うだけ。
        broken(
            "frame failure",
            Err("frame 2 is broken".into()),
            "frame 2 is broken",
        ),
        broken("frame size mismatch", Ok(small), "2x2, 2x2, 1x1"),
    ]
}

/// どの理由でも 1 枚へ縮み、その 1 枚は上限を広げて全コマを焼いたときの 0 番のコマと同じ
/// （透明度なしでも 0 番の左上の色が抜ける）。`warn!` は 1 回・失敗の一覧は空。上限なら全コマを
/// 読まず、段 1 で済むので今までの 1 枚読み（別の絵 Y を登録）は出ない。
#[test]
fn each_reason_shrinks_to_frame_zero_of_the_full_bake() {
    let anim = opaque_frames();
    let wide = bake(&with_animation(anim.clone())).table;
    let wide_parent = wide.resolve(SetId(0), "anim.png").unwrap();
    assert!(
        wide.animation(wide_parent).is_some(),
        "wide bake keeps all frames"
    );
    let want = view(&wide, wide_parent);

    for r in reasons(&anim) {
        let mut dec = stills();
        insert_anim(
            &mut dec,
            "anim.png",
            3,
            Ok(anim.frames[0].image.clone()),
            r.frames,
        );
        insert_still(&mut dec, "anim.png", image([Y; 4], true));
        let (result, log) = bake_logged(&dec, &["a.png", "anim.png", "c.png"], r.limits, r.cfg);
        let name = r.name;
        assert!(
            result.errors.is_empty(),
            "{name}: no failure: {:?}",
            result.errors
        );
        let table = result.table;
        let parent = table.resolve(SetId(0), "anim.png").unwrap();
        assert!(
            table.animation(parent).is_none(),
            "{name}: shrunk to one picture"
        );
        assert_eq!(view(&table, parent), want, "{name}: same as frame 0");
        assert_eq!(
            full(&table, parent)[0],
            CLEAR,
            "{name}: top-left key color cleared"
        );

        let w = warns(&log);
        assert_eq!(w.len(), 1, "{name}: one warning: {log}");
        for part in [r.warn, r.says, SET, TARGET, "rel_path=\"anim.png\""] {
            assert!(w[0].contains(part), "{name}: warning has {part}: {log}");
        }
        if r.warn == OVER {
            for part in ["frame_count=3", "width=2", "height=2"] {
                assert!(w[0].contains(part), "{name}: warning has {part}: {log}");
            }
        }
        assert!(
            !log.contains(NOT_READ),
            "{name}: all frames not read: {log}"
        );
    }
}

/// 2 コマ・2×2（8 画素）の動く絵を 3 つ登録する。`broken` の絵だけ全コマの読み込みが失敗する。
fn three_animations(broken: Option<&str>) -> MemoryDecoder {
    let mut dec = MemoryDecoder::new();
    for (rel, px) in [("anim1.png", K0), ("anim2.png", K1), ("anim3.png", X)] {
        let anim = animated(&[([px; 4], 100), ([Y; 4], 50)], true);
        let frames = if broken == Some(rel) {
            Err("frame 1 is broken".into())
        } else {
            Ok(anim.clone())
        };
        insert_anim(&mut dec, rel, 2, Ok(anim.frames[0].image.clone()), frames);
    }
    dec
}

const ANIMS: [&str; 3] = ["anim1.png", "anim2.png", "anim3.png"];

/// 合計の上限 16 画素: 3 つ目だけが縮み、2 回焼いても同じ絵が縮む（合計は呼び出しごとに 0 から）。
/// 縮めた絵は合計に足さないので、1 つ目が読めずに縮むと 2 つ目・3 つ目は両方載る。
#[test]
fn total_limit_shrinks_only_the_third_animation() {
    let limits = AnimationLimits {
        max_total_pixels: 16,
        ..AnimationLimits::default()
    };
    let animated_of = |table: &AtlasTable| {
        ANIMS.map(|rel| {
            let id = table.resolve(SetId(0), rel).unwrap();
            table.animation(id).is_some()
        })
    };

    let dec = three_animations(None);
    let (first, log) = bake_logged(&dec, &ANIMS, limits, PackConfig::default());
    assert!(first.errors.is_empty(), "{:?}", first.errors);
    assert_eq!(animated_of(&first.table), [true, true, false]);
    // 2 つの動く絵のコマは、鍵のエントリ 3 つの後ろへ親の番号の昇順・コマの番号の昇順に並ぶ。
    let frames_of = |rel| {
        let id = first.table.resolve(SetId(0), rel).unwrap();
        first.table.animation(id).unwrap().frames.clone()
    };
    assert_eq!(frames_of("anim1.png"), vec![ElementId(0), ElementId(3)]);
    assert_eq!(frames_of("anim2.png"), vec![ElementId(1), ElementId(4)]);
    let anim3 = first.table.resolve(SetId(0), "anim3.png").unwrap();
    assert_eq!(full(&first.table, anim3), vec![X; 4], "frame 0 of anim3");
    let w = warns(&log);
    assert_eq!(w.len(), 1, "{log}");
    assert!(w[0].contains("rel_path=\"anim3.png\"") && w[0].contains("exceeded=\"total_pixels\""));
    assert!(w[0].contains(SET) && w[0].contains(TARGET), "{log}");
    let second = bake_in(&dec, &ANIMS, limits, PackConfig::default());
    assert_eq!(
        dump(&first.table),
        dump(&second.table),
        "same picture shrinks"
    );

    let dec = three_animations(Some("anim1.png"));
    let result = bake_in(&dec, &ANIMS, limits, PackConfig::default());
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(animated_of(&result.table), [false, true, true]);
}

/// 段 1 が `Err` なら段 2（今までの 1 枚読み）の絵が出て `warn!` は 2 回（2 回目に段 1 の理由）。
/// 段 2 も `Err` なら段 3: 失敗の一覧に 1 件で、ほかの絵は載る。
#[test]
fn first_frame_failure_falls_back_to_the_old_reader_then_to_the_failure_list() {
    let broken = |legacy: bool| {
        let mut dec = stills();
        insert_anim(
            &mut dec,
            "anim.png",
            3,
            Err("16-bit first frame".into()),
            Err("16-bit APNG is not supported".into()),
        );
        if legacy {
            insert_still(&mut dec, "anim.png", image([Y; 4], true));
        } else {
            dec.insert_corrupt(Path::new(BASE).join("anim.png"), "old reader fails too");
        }
        bake_logged(
            &dec,
            &["a.png", "anim.png", "c.png"],
            AnimationLimits::default(),
            PackConfig::default(),
        )
    };

    // 段 2。
    let (result, log) = broken(true);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    let parent = result.table.resolve(SetId(0), "anim.png").unwrap();
    assert!(result.table.animation(parent).is_none());
    assert_eq!(
        full(&result.table, parent),
        vec![Y; 4],
        "old reader's picture"
    );
    let w = warns(&log);
    assert_eq!(w.len(), 2, "{log}");
    assert!(w[0].contains(BROKEN), "{log}");
    assert!(
        w[1].contains(FELL_BACK) && w[1].contains("16-bit first frame"),
        "{log}"
    );
    assert!(w[1].contains("rel_path=\"anim.png\""), "{log}");
    assert!(w[1].contains(SET) && w[1].contains(TARGET), "{log}");

    // 段 3。
    let (result, log) = broken(false);
    assert_eq!(result.errors.len(), 1, "{:?}", result.errors);
    assert!(
        result.errors[0]
            .to_string()
            .contains("old reader fails too"),
        "{:?}",
        result.errors
    );
    assert_eq!(warns(&log).len(), 2, "{log}");
    let table = result.table;
    assert!(
        table.resolve(SetId(0), "anim.png").is_none(),
        "not in the table"
    );
    for (rel, px) in [("a.png", X), ("c.png", Y)] {
        let id = table.resolve(SetId(0), rel).expect("other pictures stay");
        assert_eq!(full(&table, id), vec![px; 4], "{rel}");
    }
}

// ---- 宣言ごとの動く絵と `.pna` ----

/// 半透明（乗算済みの 0,0,64・α=128）。
const H: Px = [0, 0, 64, 128];

/// anim.png だけのシェルを宣言つきで焼き、全部のコマの画素とログを返す（失敗の一覧は空）。
fn frames_as(anim: AnimatedImage, decl: UseSelfAlpha) -> (Vec<Vec<Px>>, String) {
    let dec = with_animation(anim);
    let (result, log) = crate::log_capture::capture_logs(|| {
        bake_as(
            &dec,
            &["anim.png"],
            decl,
            AnimationLimits::default(),
            PackConfig::default(),
        )
    });
    assert!(result.errors.is_empty(), "{decl:?}: {:?}", result.errors);
    let table = result.table;
    let parent = table.resolve(SetId(0), "anim.png").unwrap();
    let frames = table
        .animation(parent)
        .expect("all frames kept")
        .frames
        .clone();
    (frames.iter().map(|id| full(&table, *id)).collect(), log)
}

/// `0` の動く絵: 全部のコマで α を 255 にしてから、1 枚目の左上（α を 255 にした後）と同じ色を
/// 全部のコマから抜く。どのコマにも半透明が無い。抜いた色を 1 回だけ記録する。
#[test]
fn off_animation_clears_frame_zero_top_left_from_every_frame_and_leaves_no_translucency() {
    // 1 枚目の左上は半透明 H → 抜く色は 0,0,64,255。2 枚目の H も同じ色になって抜かれる。
    let (frames, log) = frames_as(
        animated(&[([H, X, K0, CLEAR], 100), ([K0, H, CLEAR, X], 50)], true),
        UseSelfAlpha::Off,
    );
    let black = [0, 0, 0, 255];
    assert_eq!(frames[0], vec![CLEAR, X, K0, black], "frame 0");
    assert_eq!(frames[1], vec![K0, CLEAR, black, X], "frame 1");
    for px in frames.concat() {
        assert!(px[3] == 0 || px[3] == 255, "translucent pixel {px:?}");
    }
    assert_eq!(log.matches(KEYED).count(), 1, "{log}");
}

/// `full` × α なしの動く絵: 全部のコマが不透明で、左上と同じ色も抜かれない。
/// 抜かないので抜いた色の記録は出ない。
#[test]
fn full_animation_without_alpha_is_opaque_in_every_frame() {
    let (frames, log) = frames_as(
        animated(&[([K0, X, X, K0], 100), ([K0, X, H, X], 50)], false),
        UseSelfAlpha::Full,
    );
    assert_eq!(frames[0], vec![K0, X, X, K0], "frame 0");
    assert_eq!(frames[1], vec![K0, X, [0, 0, 64, 255], X], "frame 1");
    assert!(!log.contains(KEYED), "{log}");
}

/// 宣言なしの動く絵は 1 枚目の中身で決め、全部のコマが同じ側になる。
/// 1 枚目が半透明を持てば、全部不透明な 2 枚目も抜かない。1 枚目が全部不透明なら、
/// 半透明を持つ 2 枚目からも 1 枚目の左上の色を抜く。
#[test]
fn undeclared_animation_follows_frame_zero_in_every_frame() {
    let (frames, log) = frames_as(
        animated(&[([K0, H, X, X], 100), ([K0, K0, X, Y], 50)], true),
        UseSelfAlpha::Undeclared,
    );
    assert_eq!(frames[0], vec![K0, H, X, X], "alpha side: frame 0");
    assert_eq!(frames[1], vec![K0, K0, X, Y], "alpha side: frame 1");
    assert!(!log.contains(KEYED), "{log}");

    let (frames, log) = frames_as(
        animated(&[([K0, X, X, K0], 100), ([K0, H, K0, X], 50)], true),
        UseSelfAlpha::Undeclared,
    );
    assert_eq!(frames[0], vec![CLEAR, X, X, CLEAR], "key side: frame 0");
    assert_eq!(frames[1], vec![CLEAR, H, CLEAR, X], "key side: frame 1");
    assert_eq!(log.matches(KEYED).count(), 1, "{log}");
}

/// `.pna` を添えた α なしの絵（静止画と動く絵）は、4 通りの宣言のどれでも `.pna` が無いときと
/// 同じ画素で載り、失敗の一覧は空で、`ignored_pna` は添えた枚数に等しい。
#[test]
fn pna_is_ignored_and_counted_for_every_declaration() {
    let names = ["anim.png", "s.png"];
    let decoder = |pna: bool| {
        let mut dec = with_animation(opaque_frames());
        insert_still(&mut dec, "s.png", image([K0, X, X, K0], false));
        if pna {
            for rel in names {
                dec.insert_pna(Path::new(BASE).join(rel));
            }
        }
        dec
    };
    for decl in [
        UseSelfAlpha::On,
        UseSelfAlpha::Full,
        UseSelfAlpha::Off,
        UseSelfAlpha::Undeclared,
    ] {
        let bake = |pna| {
            bake_as(
                &decoder(pna),
                &names,
                decl,
                AnimationLimits::default(),
                PackConfig::default(),
            )
        };
        let (with, without) = (bake(true), bake(false));
        assert!(with.errors.is_empty(), "{decl:?}: {:?}", with.errors);
        assert!(without.errors.is_empty(), "{decl:?}: {:?}", without.errors);
        assert_eq!(with.ignored_pna, names.len(), "{decl:?}");
        assert_eq!(without.ignored_pna, 0, "{decl:?}");
        assert_eq!(
            with.table.len(),
            4,
            "{decl:?}: two keys and two more frames"
        );
        assert_eq!(dump(&with.table), dump(&without.table), "{decl:?}");
    }
}

/// 2 つ目の組（借りた相手）の絵の崩れは、ファイルのパスを添えた `debug!`。上限の `warn!` は残る。
/// 添えてある `.pna` は組 0 の分だけを数える。
#[test]
fn broken_pictures_of_a_later_set_are_debug_with_the_file_path() {
    let broken = || {
        let mut dec = stills();
        insert_anim(
            &mut dec,
            "anim.png",
            3,
            Err("first is broken".into()),
            Err("frame 2 is broken".into()),
        );
        insert_still(&mut dec, "anim.png", image([X; 4], true));
        dec.insert_pna(Path::new(BASE).join("a.png"));
        dec
    };
    let surfaces = shell_of(&["a.png", "anim.png"]);
    let own = shell_of(&["a.png"]);
    let set = |surfaces| SurfaceSet {
        surfaces,
        base_dir: Path::new(BASE),
        alpha_params: params(UseSelfAlpha::On),
        appends: 0..0,
    };
    let sets = [set(&own), set(&surfaces)];
    let run = |limits| {
        crate::log_capture::capture_logs(|| {
            bake_with_limits(&sets, &broken(), PackConfig::default(), limits)
        })
    };
    let path = format!("path={}", Path::new(BASE).join("anim.png").display());

    let (result, log) = run(AnimationLimits::default());
    assert_eq!(result.ignored_pna, 1);
    assert!(warns(&log).is_empty(), "{log}");
    for words in [BROKEN, FELL_BACK] {
        let mut lines = log.lines().filter(|l| l.contains(words));
        let line = lines.next().expect("記録が在る");
        assert!(
            line.starts_with("level=DEBUG") && line.contains(&path),
            "{line}"
        );
        assert!(lines.next().is_none(), "{log}");
    }
    assert_eq!(log.matches(".pna を使いません").count(), 1, "{log}");

    let (_, log) = run(AnimationLimits {
        max_frames: 2,
        ..AnimationLimits::default()
    });
    let warns = warns(&log);
    assert_eq!(warns.len(), 1, "{log}");
    assert!(warns[0].contains(OVER) && warns[0].contains(&path), "{log}");
}

/// 焼けなかった絵は、どの組のものかを添えて返す。
#[test]
fn a_failure_carries_the_set_of_the_picture() {
    let surfaces = shell_of(&["gone.png"]);
    let set = |surfaces| SurfaceSet {
        surfaces,
        base_dir: Path::new(BASE),
        alpha_params: params(UseSelfAlpha::On),
        appends: 0..0,
    };
    let result = crate::bake(
        &[set(&[]), set(&surfaces), set(&surfaces)],
        &stills(),
        PackConfig::default(),
    );
    assert_eq!(result.errors.len(), 2);
    assert_eq!(result.error_sets, [1, 2].map(SetId));
}

/// 縮めた理由は、読む部分だけを呼んでも起きた順に値で返り、読む部分は `warn!` を出さない。
#[test]
fn reading_returns_the_shrink_reasons_as_values_without_logging() {
    use crate::animated::{Loaded, Shrunk, read};
    use crate::limits::Exceeded;

    let path = Path::new(BASE).join("anim.png");
    let run = |first: Result<DecodedImage, String>, frames, limits, cfg| {
        let mut dec = MemoryDecoder::new();
        insert_anim(&mut dec, "anim.png", 3, first, frames);
        insert_still(&mut dec, "anim.png", image([Y; 4], true));
        let (reading, log) =
            crate::log_capture::capture_logs(|| read(&dec, &path, limits, cfg, 0, true));
        assert!(warns(&log).is_empty(), "reading does not warn: {log}");
        reading
    };
    let anim = opaque_frames();
    let first = anim.frames[0].image.clone();

    for r in reasons(&anim) {
        let name = r.name;
        let want = match name {
            "frames" => Some(Exceeded::Frames),
            "pixels" => Some(Exceeded::Pixels),
            "total pixels" => Some(Exceeded::TotalPixels),
            "page side" => Some(Exceeded::PageSide),
            _ => None,
        };
        let reading = run(Ok(first.clone()), r.frames, r.limits, r.cfg);
        assert!(
            matches!(&reading.loaded, Loaded::Still(img) if img.bgra == first.bgra),
            "{name}: frame 0"
        );
        match (reading.shrunk.as_slice(), want) {
            ([Shrunk::OverLimit(got)], Some(want)) => assert_eq!(*got, want, "{name}"),
            ([Shrunk::Unreadable(e)], None) => {
                assert!(e.to_string().contains(r.says), "{name}: {e}")
            }
            (other, _) => panic!("{name}: unexpected reasons {other:?}"),
        }
    }

    let d = AnimationLimits::default();
    let cfg = PackConfig::default();
    let reading = run(Err("no first".into()), Err("no frames".into()), d, cfg);
    assert!(matches!(&reading.loaded, Loaded::Still(img) if img.bgra == Y.repeat(4)));
    assert!(
        matches!(
            reading.shrunk.as_slice(),
            [Shrunk::Unreadable(all), Shrunk::FirstFrameUnreadable(one)]
                if all.to_string().contains("no frames") && one.to_string().contains("no first")
        ),
        "both steps are reported in order: {:?}",
        reading.shrunk
    );

    let reading = run(Ok(first.clone()), Ok(anim.clone()), d, cfg);
    assert!(matches!(&reading.loaded, Loaded::Frames(got, 12) if got.frames.len() == 3));
    assert!(reading.shrunk.is_empty(), "a full read has no reason");
}
