//! シェルの本文から読み込みの口を通した、合成の計画・当たり判定・測りの大きさ・読み込みの記録の行を、
//! 1 つの写しとしてまとめて固定する。

use std::collections::BTreeMap;
use std::path::Path;

use areka_emo_atlas::{AtlasTable, DecodedImage, ElementDecoder, MemoryDecoder, WicDecoderArm};
use areka_emo_compose::{
    BindSet, ComposeMethod, Composer, DrawPlan, EmoWorld, Fit, PathStep, PatternFrame,
    PatternState, PlanItem, shell_bounds,
};
use areka_parsers::shell::CollisionShape;
use log_capture_kit::{LineFormat, capture_lines};
use temp_path_kit::TempPath;

use crate::shell_target::test_support::{EMO2, insert_solid, with_com_initialized};
use crate::shell_target::{ShellTarget, load_shell_target, load_shell_target_quiet};

const DESCRIPT: &str = "charset,UTF-8\nseriko.use_self_alpha,1\n";

/// 着せ替えは、1 枚を重ねる 1・2 枚を重ねる 2・絵を取り込む 3・別の着せ替えを差し込む 4・背面の 5。
/// 6 は動いている間だけコマを持ち、7 はいつも出る。部品の 10 番も同じ番号 1 の着せ替えを持つ。
/// 12 番は `surface12.png` だけで建ち、`surface.append` で足される。13 番は画像と `element0` の両方を持つ。
const SURFACES: &str = r#"charset,UTF-8
descript
{
version,1
}
surface0
{
name,通常
element0,overlay,body.png,0,0
element1,overlay,10,3,4
element2,asis,part.png,1,1
element3,overlay,part.png,5,5,--opacity,50,--scaling,200
collision0,0,0,20,10,頭
collisionex1,胸,region,mask.png,255,0,0
collisionex2,外,region,mask.png,255,0,0,true
animation1.interval,bind
animation1.pattern0,overlay,20,0,1,1
animation2.interval,bind
animation2.pattern0,overlay,21,0,2,2
animation2.pattern1,replace,20,0,6,6
animation3.interval,bind
animation3.pattern0,import,dress/hat.png,0,5,6
animation4.interval,bind
animation4.pattern0,insert,1
animation5.interval,bind
animation5.option,background
animation5.pattern0,overlay,21,0,-1,-1
animation6.interval,random,4
animation6.pattern0,overlay,20,100,9,9
animation7.interval,always
animation7.pattern0,overlay,21,0,7,0
animation7.pattern1,overlay,20,100,7,0
}
surface10
{
element0,overlay,part.png,0,0
element1,overlay,11,2,2
collision0,0,0,4,4,目
collisionex1,瞳,region,mask.png,255,0,0
animation1.interval,bind
animation1.pattern0,overlay,20,0,1,0
}
surface11
{
element0,overlay,dress/hat.png,0,0
}
surface.append12
{
element1,overlay,part.png,16,0
animation1.interval,bind
animation1.pattern0,base,21,0,0,0
}
surface13
{
element0,overlay,part.png,0,0
}
surface20
{
element0,overlay,ribbon.png,0,0
}
surface21
{
element0,overlay,part.png,0,0
}
sakura.surface.alias
{
照れ,[12,0]
}
"#;

/// 絵を 1 色で入れた復号器。
fn pictures(dir: &Path, sizes: &[(&str, (u32, u32))]) -> MemoryDecoder {
    let mut dec = MemoryDecoder::new();
    for &(name, size) in sizes {
        insert_solid(&mut dec, dir, name, size, [10, 20, 30, 255]);
    }
    dec
}

/// 本文をフォルダへ書き、`surface*.png` の名前だけのファイルを置く。
fn write_shell(dir: &TempPath, surfaces: &str, faces: &[&str]) {
    std::fs::write(dir.child("surfaces.txt"), surfaces).expect("surfaces.txt を書ける");
    std::fs::write(dir.child("descript.txt"), DESCRIPT).expect("descript.txt を書ける");
    for face in faces {
        std::fs::write(dir.child(face), "").expect("面の画像の名前を置ける");
    }
}

/// 上の [`SURFACES`] の頭に `head` を足したシェルを、出す口と出さない口で読む。
fn own_shells(label: &str, head: &str) -> [Loaded; 2] {
    let dir = TempPath::under_target(label);
    write_shell(
        &dir,
        &SURFACES.replacen("descript\n{\n", &format!("descript\n{{\n{head}"), 1),
        &["surface12.png", "surface13.png"],
    );
    let mut dec = pictures(
        dir.path(),
        &[
            ("body.png", (20, 30)),
            ("part.png", (4, 4)),
            ("dress/hat.png", (8, 5)),
            ("ribbon.png", (6, 3)),
            ("surface12.png", (16, 9)),
            ("surface13.png", (64, 64)),
        ],
    );
    for (name, (width, height), bgra) in [
        (
            "mask.png",
            (3, 1),
            vec![0, 0, 255, 255, 0, 255, 0, 255, 0, 0, 255, 255],
        ),
        ("part.png", (4, 4), vec![255; 64]),
    ] {
        dec.insert_unmultiplied(
            dir.child(name),
            DecodedImage {
                width,
                height,
                stride: width * 4,
                bgra,
                has_alpha: true,
            },
        );
    }
    load_both(dir.path(), &dec)
}

/// 出す口と出さない口で読む。
fn load_both(dir: &Path, dec: &impl ElementDecoder) -> [Loaded; 2] {
    [
        Loaded::new(dir, || load_shell_target(dir, dec)),
        Loaded::new(dir, || load_shell_target_quiet(dir, dec)),
    ]
}

/// 読み込んで面の表に絵を付けるまでの記録の行（宛先は省き、フォルダは `<dir>` と書く）と、その結果。
struct Loaded {
    logs: String,
    world: EmoWorld,
    atlas: AtlasTable,
}

impl Loaded {
    fn new<E: std::fmt::Debug>(
        dir: &Path,
        load: impl FnOnce() -> Result<ShellTarget, E>,
    ) -> Loaded {
        let ((world, atlas), logs) = capture_lines(LineFormat::LevelFields, || {
            let mut target = load().expect("シェルを読める");
            (target.take_world(), target.atlas().clone())
        });
        let shown = dir.display().to_string();
        let logs = logs.join("\n");
        let logs = logs
            .replace(&shown.replace('\\', "\\\\"), "<dir>")
            .replace(&shown, "<dir>");
        Loaded { logs, world, atlas }
    }

    /// 面 `surface` に `binds` を着せ、`frames`（アニメーションの番号・面・位置）のコマを出した計画の写し。
    fn plan(&self, surface: u32, binds: &[u32], frames: &[(u32, u32, i64, i64)]) -> String {
        let mut pattern = PatternState::default();
        for &(animation, surface_id, x, y) in frames {
            let method = ComposeMethod::Overlay;
            pattern.set(
                animation,
                PatternFrame {
                    surface_id,
                    method,
                    x,
                    y,
                },
            );
        }
        let plan = Composer::new()
            .plan(
                &self.world,
                &self.atlas,
                surface,
                &BindSet::from_ids(binds.iter().copied()),
                &pattern,
            )
            .expect("計画を組める");
        let mut lines = vec![format!(
            "{surface} {binds:?} {frames:?}: {}x{} base={}",
            plan.extent.w, plan.extent.h, plan.base_surface
        )];
        lines.extend((0..plan.items.len()).map(|at| self.item(&plan, at)));
        lines.join("\n  ")
    }

    fn item(&self, plan: &DrawPlan, at: usize) -> String {
        let fitted = |fit: &Option<Fit>| {
            fit.map_or(String::new(), |f| {
                format!(" {:?}->{:?} flip{:?}", f.from, f.to, f.flip)
            })
        };
        let shown = match &plan.items[at] {
            PlanItem::Image {
                element,
                fit,
                transform,
                opacity,
                mix,
                range,
            } => {
                let key = self.atlas.key(*element);
                format!(
                    "{} {:?} {:?}{} {opacity} {mix} {}",
                    key.rel_path,
                    key.kind,
                    transform.offset(),
                    fitted(fit),
                    range.map_or("-".into(), |r| format!("{},{} {}x{}", r.x, r.y, r.w, r.h)),
                )
            }
            PlanItem::Fill { rect } => {
                format!("fill {},{} {}x{}", rect.x, rect.y, rect.w, rect.h)
            }
            PlanItem::GroupBegin {
                fit,
                transform,
                opacity,
                mix,
                range,
                ..
            } => format!(
                "( {:?}{} {opacity} {mix} {}",
                transform.offset(),
                fitted(fit),
                range.map_or("-".into(), |r| format!("{},{} {}x{}", r.x, r.y, r.w, r.h)),
            ),
            PlanItem::GroupEnd => return ")".into(),
        };
        let path = plan.path_of(plan.item_origins[at]);
        let steps: Vec<String> = path
            .steps
            .iter()
            .map(|step| match step {
                PathStep::Element { number, nth } => format!("e{number}.{nth}"),
                PathStep::Animation(id) => format!("a{id}"),
                PathStep::Surface { id, nth } => format!("s{id}.{nth}"),
            })
            .collect();
        format!("{shown} < {}", steps.join("/")).trim_end().into()
    }

    /// 面 `surface` の当たり判定。`region` は置く位置と、画像の 1 行目の当たる画素（1）で写す。
    fn hits(&self, surface: u32) -> String {
        let masks = self.world.region_masks().expect("マスクの集まりが在る");
        let regions = self.world.hit_regions(surface).expect("面が在る");
        let shown: Vec<String> = (regions.iter())
            .map(|c| {
                let shape = match &c.shape {
                    CollisionShape::Rect(b) => {
                        format!("{},{},{},{}", b.left, b.top, b.right, b.bottom)
                    }
                    CollisionShape::Region(r) => {
                        let mask = masks.get(r).expect("マスクが在る");
                        let row: String = (0..mask.width())
                            .map(|x| if mask.is_set(x, 0) { '1' } else { '0' })
                            .collect();
                        format!("region {},{} {row}", r.x, r.y)
                    }
                    other => panic!("この検体に無い形: {other:?}"),
                };
                format!("{}={} {shape}", c.index, c.name.as_str())
            })
            .collect();
        shown.join("\n")
    }

    /// 測りの大きさ: 面ごとの外形と、シェル全体の外形（左・上・右・下）。
    fn sizes(&self) -> String {
        let mut by_size = BTreeMap::<(u32, u32), Vec<u32>>::new();
        for id in self.world.surface_ids() {
            let (binds, pattern) = Default::default();
            let plan = Composer::new().plan(&self.world, &self.atlas, id, &binds, &pattern);
            let extent = plan.expect("計画を組める").extent;
            by_size.entry((extent.w, extent.h)).or_default().push(id);
        }
        let mut lines: Vec<String> = (by_size.iter())
            .map(|((w, h), ids)| format!("{w}x{h} {ids:?}"))
            .collect();
        let b = shell_bounds(&self.world, &self.atlas);
        lines.push(format!("{} {} {} {}", b.left, b.top, b.right, b.bottom));
        lines.join("\n")
    }
}

/// 読み込みの崩れと欠けを 1 つずつ持つ本文。
const BROKEN: &str = r#"charset,UTF-8
descript
{
version,1
animation-sort,sideways
}
balloon.札
{
size,40,20
}
balloon.大きさ無し
{
font.height,12
}
surface0
{
element0,overlay,body.png,0,0
element1,overlay,C:\a.png,1,2
element2,overlay,C:/b.png,3,4
element3,overlay,missing.png,0,0
element4,overlay,888,0,0
element5,overlay,0,0,0
element6,blend-add-glow,body.png,0,0
element7,balloon,札,0,0
elementx,overlay,body.png,0,0
collisionex0,頭,region,C:\mask.png,255,0,0
animation0.interval,random,4
animation0.pattern0,overlay,777,0,0,0
animation1.interval,bind
animation1.pattern0,auto,1,0,0,0
}
surface abc
{
element0,overlay,body.png,0,0
}
surface1,abc
{
element0,overlay,body.png,7,0
}
surface.append abc
{
element1,overlay,body.png,0,0
}
surface.append1,abc
{
element1,overlay,body.png,0,8
}
surface.append5
{
element1,overlay,body.png,0,0
}
surface2-9000
{
element0,overlay,body.png,0,0
}
sakura.surface.alias
{
照れ,[abc]
怒り,[abc,1]
}
surface3
{
element0,overlay,body.png,0,0
"#;

fn broken_shells() -> [Loaded; 2] {
    let dir = TempPath::under_target("shell-transcript-broken");
    write_shell(
        &dir,
        BROKEN,
        &["surface0.png", "surface00.png", "surface99999999999.png"],
    );
    std::fs::write(
        dir.child("alias.txt"),
        "charset,UTF-8\nkero.surface.alias\n{\n困り,[abc,0]\n}\n",
    )
    .expect("alias.txt を書ける");
    let mut dec = pictures(dir.path(), &[("body.png", (20, 30))]);
    dec.insert_pna(dir.child("body.png"));
    load_both(dir.path(), &dec)
}

const OWN_SIZES: &str = r#"4x4 [13, 21]
6x3 [20]
8x5 [11]
10x7 [10]
20x9 [12]
20x30 [0]
-1 -1 20 30"#;

/// 重なりの順: 入れ子・`import`・差し込み・背面・コマが、着せ替えの有無のどれでも番号の昇順に積まれる。
#[test]
fn own_shell_plans_stack_in_the_same_order() {
    let [shown, measured] = own_shells("shell-transcript-own", "");
    let plans = |l: &Loaded| {
        [
            l.plan(0, &[], &[]),
            l.plan(0, &[1, 2, 3, 5], &[]),
            l.plan(0, &[1, 2, 4], &[(6, 20, 9, 9)]),
            l.plan(0, &[1], &[(1, 21, 3, 3)]),
            l.plan(12, &[], &[]),
            l.plan(12, &[1], &[]),
            l.plan(13, &[], &[]),
        ]
        .join("\n")
    };
    let got = plans(&shown);
    assert_eq!(
        got,
        r#"0 [] []: 20x30 base=0
  body.png Normal (0, 0) 1 d2d-source-over - < e0.0
  part.png Normal (3, 4) 1 d2d-source-over - < e1.0/s10.0/e0.0
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < e1.0/s10.0/e1.0/s11.0/e0.0
  part.png Asis (1, 1) 1 d2d-source-over - < e2.0
  part.png Normal (5, 5) 1 d2d-source-over - < e3.0
  part.png Normal (7, 0) 1 d2d-source-over - < a7/s21.0/e0.0
0 [1, 2, 3, 5] []: 20x30 base=0
  part.png Normal (-1, -1) 1 d2d-source-over - < a5/s21.0/e0.0
  ( (0, 0) 1 d2d-source-over - <
  body.png Normal (0, 0) 1 d2d-source-over - < e0.0
  part.png Normal (3, 4) 1 d2d-source-over - < e1.0/s10.0/e0.0
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < e1.0/s10.0/e1.0/s11.0/e0.0
  ribbon.png Normal (4, 4) 1 d2d-source-over - < e1.0/s10.0/a1/s20.0/e0.0
  part.png Asis (1, 1) 1 d2d-source-over - < e2.0
  part.png Normal (5, 5) 1 d2d-source-over - < e3.0
  ribbon.png Normal (1, 1) 1 d2d-source-over - < a1/s20.0/e0.0
  part.png Normal (2, 2) 1 d2d-source-over - < a2/s21.0/e0.0
  ( (6, 6) 1 d2d-bounded-source-copy 6,6 6x3 < a2
  ribbon.png Normal (0, 0) 1 d2d-source-over - < a2/s20.1/e0.0
  )
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < a3
  part.png Normal (7, 0) 1 d2d-source-over - < a7/s21.0/e0.0
  )
0 [1, 2, 4] [(6, 20, 9, 9)]: 20x30 base=0
  body.png Normal (0, 0) 1 d2d-source-over - < e0.0
  part.png Normal (3, 4) 1 d2d-source-over - < e1.0/s10.0/e0.0
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < e1.0/s10.0/e1.0/s11.0/e0.0
  ribbon.png Normal (4, 4) 1 d2d-source-over - < e1.0/s10.0/a1/s20.0/e0.0
  part.png Asis (1, 1) 1 d2d-source-over - < e2.0
  part.png Normal (5, 5) 1 d2d-source-over - < e3.0
  part.png Normal (2, 2) 1 d2d-source-over - < a2/s21.0/e0.0
  ( (6, 6) 1 d2d-bounded-source-copy 6,6 6x3 < a2
  ribbon.png Normal (0, 0) 1 d2d-source-over - < a2/s20.1/e0.0
  )
  ribbon.png Normal (1, 1) 1 d2d-source-over - < a1/s20.0/e0.0
  ribbon.png Normal (9, 9) 1 d2d-source-over - < a6/s20.0/e0.0
  part.png Normal (7, 0) 1 d2d-source-over - < a7/s21.0/e0.0
0 [1] [(1, 21, 3, 3)]: 20x30 base=0
  body.png Normal (0, 0) 1 d2d-source-over - < e0.0
  part.png Normal (3, 4) 1 d2d-source-over - < e1.0/s10.0/e0.0
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < e1.0/s10.0/e1.0/s11.0/e0.0
  ribbon.png Normal (4, 4) 1 d2d-source-over - < e1.0/s10.0/a1/s20.0/e0.0
  part.png Asis (1, 1) 1 d2d-source-over - < e2.0
  part.png Normal (5, 5) 1 d2d-source-over - < e3.0
  part.png Normal (3, 3) 1 d2d-source-over - < a1/s21.0/e0.0
  part.png Normal (7, 0) 1 d2d-source-over - < a7/s21.0/e0.0
12 [] []: 20x9 base=12
  surface12.png Normal (0, 0) 1 d2d-source-over - < e0.0
  part.png Normal (16, 0) 1 d2d-source-over - < e1.0
12 [1] []: 20x9 base=21
  part.png Normal (0, 0) 1 d2d-source-over - < a1/s21.0/e0.0
13 [] []: 4x4 base=13
  part.png Normal (0, 0) 1 d2d-source-over - < e0.0"#,
        "{got}"
    );
    assert_eq!(plans(&measured), got);
}

/// `animation-sort,ascend` は着せ替えとコマの順だけを逆にし、`element` の順と外形は変えない。
#[test]
fn ascending_sort_reverses_only_the_animations() {
    let [shown, _] = own_shells("shell-transcript-ascend", "animation-sort,ascend\n");
    let got = [
        shown.plan(0, &[1, 2, 3, 5], &[]),
        shown.plan(0, &[1, 2, 4], &[(6, 20, 9, 9)]),
    ]
    .join("\n");
    assert_eq!(
        got,
        r#"0 [1, 2, 3, 5] []: 20x30 base=0
  part.png Normal (-1, -1) 1 d2d-source-over - < a5/s21.0/e0.0
  ( (0, 0) 1 d2d-source-over - <
  body.png Normal (0, 0) 1 d2d-source-over - < e0.0
  part.png Normal (3, 4) 1 d2d-source-over - < e1.0/s10.0/e0.0
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < e1.0/s10.0/e1.0/s11.0/e0.0
  ribbon.png Normal (4, 4) 1 d2d-source-over - < e1.0/s10.0/a1/s20.0/e0.0
  part.png Asis (1, 1) 1 d2d-source-over - < e2.0
  part.png Normal (5, 5) 1 d2d-source-over - < e3.0
  part.png Normal (7, 0) 1 d2d-source-over - < a7/s21.0/e0.0
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < a3
  part.png Normal (2, 2) 1 d2d-source-over - < a2/s21.0/e0.0
  ( (6, 6) 1 d2d-bounded-source-copy 6,6 6x3 < a2
  ribbon.png Normal (0, 0) 1 d2d-source-over - < a2/s20.1/e0.0
  )
  ribbon.png Normal (1, 1) 1 d2d-source-over - < a1/s20.0/e0.0
  )
0 [1, 2, 4] [(6, 20, 9, 9)]: 20x30 base=0
  body.png Normal (0, 0) 1 d2d-source-over - < e0.0
  part.png Normal (3, 4) 1 d2d-source-over - < e1.0/s10.0/e0.0
  dress/hat.png Normal (5, 6) 1 d2d-source-over - < e1.0/s10.0/e1.0/s11.0/e0.0
  ribbon.png Normal (4, 4) 1 d2d-source-over - < e1.0/s10.0/a1/s20.0/e0.0
  part.png Asis (1, 1) 1 d2d-source-over - < e2.0
  part.png Normal (5, 5) 1 d2d-source-over - < e3.0
  part.png Normal (7, 0) 1 d2d-source-over - < a7/s21.0/e0.0
  ribbon.png Normal (9, 9) 1 d2d-source-over - < a6/s20.0/e0.0
  ribbon.png Normal (1, 1) 1 d2d-source-over - < a1/s20.0/e0.0
  part.png Normal (2, 2) 1 d2d-source-over - < a2/s21.0/e0.0
  ( (6, 6) 1 d2d-bounded-source-copy 6,6 6x3 < a2
  ribbon.png Normal (0, 0) 1 d2d-source-over - < a2/s20.1/e0.0
  )"#,
        "{got}"
    );
    assert_eq!(shown.sizes(), OWN_SIZES);
}

/// 当たり判定の並び（持ち込んだ分が奥）と `region` のマスク、表示の読みと測りの読みで等しい大きさ、
/// 記録の行（測りの読みは 0 行）。
#[test]
fn own_shell_keeps_its_hits_sizes_and_records() {
    let [shown, measured] = own_shells("shell-transcript-records", "");
    let got = shown.hits(0);
    assert_eq!(
        got,
        r#"0=目 3,4,7,8
1=瞳 region 3,4 101
0=頭 0,0,20,10
1=胸 region 0,0 101
2=外 region 0,0 010"#,
        "{got}"
    );
    for loaded in [&shown, &measured] {
        let got = loaded.sizes();
        assert_eq!(got, OWN_SIZES, "{got}");
    }
    let got = &shown.logs;
    assert_eq!(
        got,
        r#"level=INFO message=self_alpha: 透過の扱いを決めた kind="shell" key="seriko.use_self_alpha" dir=<dir> treatment="1" declared=true
level=WARN message=shell: surfaces.txt のブレス `surface0` の element3 のオプション `--opacity,50,--scaling,200` はareka が描画に映さないので使わない
level=DEBUG message=shell: element0 が在るため面の画像を土台に使わなかった surface_id=13 file="surface13.png"
level=INFO message=shell: シェルの面の画像の一覧が終わった shell_dir=<dir> recognized=2 used=1 shadowed=1"#,
        "{got}"
    );
    assert_eq!(measured.logs, "");
}

/// 崩れと欠けの記録の行と順。`:\` を含む欄は書いたままのパスとして開きに行き、読めない番号は
/// 書かれた字を名指す。測りの読みに残るのは、読み込みの記録でない `debug!` だけ。
#[test]
fn broken_shell_keeps_every_record_line_in_order() {
    let [shown, measured] = broken_shells();
    let got = &shown.logs;
    assert_eq!(
        got,
        r#"level=WARN message=shell: 同じ番号へ解決する面の画像が複数在る（ファイル名の辞書順で最小を採用） surface_id=0 adopted="surface0.png" dropped=["surface00.png"]
level=DEBUG message=shell: 数字が面の番号として大きすぎるので面の画像と認めない file="surface99999999999.png"
level=WARN message=shell: alias.txt のブレス `kero.surface.alias` の `abc` は番号が読めないので飛ばした path=<dir>\alias.txt
level=INFO message=self_alpha: 透過の扱いを決めた kind="shell" key="seriko.use_self_alpha" dir=<dir> treatment="1" declared=true
level=DEBUG message=未知の合成メソッド名: Unknown シームへ吸収 method=blend-add-glow
level=WARN message=surface.append 対象 id が未存在: 新設せずスキップ（存在条件付き） id=5
level=WARN message=shell: region の画像が読めないので、その当たり判定を塗らない file="C:\\mask.png" reason="decode: file not found: C:\\mask.png"
level=WARN message=shell: surfaces.txt のブレス `surface0` の `elementx` は番号が読めないので飛ばした
level=WARN message=shell: surfaces.txt のブレス `surface abc` の ` abc` は番号が読めないので飛ばした
level=WARN message=shell: surfaces.txt のブレス `surface1,abc` の `abc` は番号が読めないので飛ばした
level=WARN message=shell: surfaces.txt のブレス `surface.append abc` の ` abc` は番号が読めないので飛ばした
level=WARN message=shell: surfaces.txt のブレス `surface.append1,abc` の `abc` は番号が読めないので飛ばした
level=ERROR message=shell: surfaces.txt のブレス `surface2-9000` の範囲 `2-9000` を足すとシェル全体の範囲の幅の合計が上限 8193 を越えるので飛ばした
level=WARN message=shell: surfaces.txt のブレス `sakura.surface.alias` の `abc` は番号が読めないので飛ばした
level=WARN message=shell: surfaces.txt のブレス `sakura.surface.alias` の `abc` は番号が読めないので飛ばした
level=WARN message=shell: surfaces.txt の 61 行目のブレス `surface3` が終わりまで閉じていないので中身を読まない
level=WARN message=shell: surfaces.txt の animation-sort の値 `sideways` が ascend／descend でないので descend として組む
level=WARN message=shell: 絵に添えてある .pna を使わずに表示する shell_dir=<dir> ignored_pna=1
level=DEBUG message=shell: element0 が在るため面の画像を土台に使わなかった surface_id=0 file="surface0.png"
level=WARN message=shell: コマの相手の面が宣言も画像も無い（描かずに続行） surface_id=0 target=777
level=ERROR message=shell: shell bake で脱落した element error=bake: decode failed: decode: file not found: C:/b.png
level=ERROR message=shell: shell bake で脱落した element error=bake: decode failed: decode: file not found: C:\a.png
level=ERROR message=shell: shell bake で脱落した element error=bake: decode failed: decode: file not found: <dir>\missing.png
level=WARN message=shell: element定義が指したサーフェスが無いので置かない surface=0 element=4 target="888"
level=WARN message=shell: element定義の参照が循環するので、先祖へ戻る参照を置かない surface=0 element=5 target=0
level=WARN message=shell: areka が描けない描画メソッドの pattern を描かない surface_id=0 animation_id=1 pattern=0 method="auto"
level=WARN message=shell: size の無い balloon.*ブレスを採らない name="大きさ無し"
level=WARN message=shell: 子として置かれたサーフェスの箱は親の中に置かない parent=0 child=0 name="札"
level=WARN message=shell: areka が描けない描画メソッドの element定義を描かない heading="surface0" element="6" method="blend-add-glow"
level=INFO message=shell: 箱を読んだ（書かれた balloon.*ブレスの数・箱の置き場所を持つサーフェスの数） braces=2 surfaces=1
level=INFO message=shell: シェルの面の画像の一覧が終わった shell_dir=<dir> recognized=1 used=0 shadowed=1
level=DEBUG message=atlas 未束縛 element: resolve 失敗（None として記録） set=0 surface_id=0 path="C:\\a.png"
level=DEBUG message=atlas 未束縛 element: resolve 失敗（None として記録） set=0 surface_id=0 path="C:/b.png"
level=DEBUG message=atlas 未束縛 element: resolve 失敗（None として記録） set=0 surface_id=0 path="missing.png""#,
        "{got}"
    );
    let got = &measured.logs;
    assert_eq!(
        got,
        r#"level=DEBUG message=未知の合成メソッド名: Unknown シームへ吸収 method=blend-add-glow
level=DEBUG message=atlas 未束縛 element: resolve 失敗（None として記録） set=0 surface_id=0 path="C:\\a.png"
level=DEBUG message=atlas 未束縛 element: resolve 失敗（None として記録） set=0 surface_id=0 path="C:/b.png"
level=DEBUG message=atlas 未束縛 element: resolve 失敗（None として記録） set=0 surface_id=0 path="missing.png""#,
        "{got}"
    );
    for loaded in [&shown, &measured] {
        let got = loaded.sizes();
        assert_eq!(
            got,
            r#"27x38 [0, 1]
0 0 27 38"#,
            "{got}"
        );
    }
    let got = shown.plan(1, &[], &[]);
    assert_eq!(
        got,
        r#"1 [] []: 27x38 base=1
  body.png Normal (7, 0) 1 d2d-source-over - < e0.0
  body.png Normal (0, 8) 1 d2d-source-over - < e1.0"#,
        "{got}"
    );
}

/// 同梱の検体 emo2: 既定の着せ替え・まばたきのコマ（着ていなければ描かない）の計画と、記録の行・測りの大きさ。
#[test]
fn emo2_keeps_its_plans_records_and_sizes() {
    with_com_initialized(|| {
        let dir = EMO2.folder().join("shell").join("master");
        let dec = WicDecoderArm::new().expect("WIC の復号器を作れる");
        let [shown, measured] = load_both(&dir, &dec);
        let got = [
            shown.plan(0, &[], &[]),
            shown.plan(10, &[], &[]),
            shown.plan(1000, &[], &[]),
            shown.plan(1000, &[1100, 1207, 1302, 1500, 1800], &[]),
            shown.plan(1000, &[1100, 1207, 1302, 1402, 1500], &[(1402, 1412, 0, 0)]),
            shown.plan(1000, &[1100], &[(1402, 1412, 0, 0)]),
        ]
        .join("\n");
        assert_eq!(
            got,
            r#"0 [] []: 434x687 base=0
  surface0.png Normal (0, 0) 1 d2d-source-over - < e0.0
10 [] []: 336x400 base=10
  CityPop\surface0010.png Normal (0, 0) 1 d2d-source-over - < e0.0
1000 [] []: 382x547 base=1000
1000 [1100, 1207, 1302, 1500, 1800] []: 382x547 base=1000
  purple/0/base1.png Normal (0, 0) 1 d2d-source-over - < a1100/s1100.0/e0.0
  purple/2/niko.png Normal (0, 0) 1 d2d-source-over - < a1207/s1207.0/e0.0
  purple/4/normal.png Normal (0, 0) 1 d2d-source-over - < a1302/s1302.0/e0.0
  purple/3/normal.png Normal (0, 0) 1 d2d-source-over - < a1500/s1500.0/e0.0
  purple/a/ribbon.png Normal (0, 0) 1 d2d-source-over - < a1800/s1800.0/e0.0
1000 [1100, 1207, 1302, 1402, 1500] [(1402, 1412, 0, 0)]: 382x547 base=1000
  purple/0/base1.png Normal (0, 0) 1 d2d-source-over - < a1100/s1100.0/e0.0
  purple/2/niko.png Normal (0, 0) 1 d2d-source-over - < a1207/s1207.0/e0.0
  purple/4/normal.png Normal (0, 0) 1 d2d-source-over - < a1302/s1302.0/e0.0
  purple/a/eyebase.png Normal (0, 0) 1 d2d-source-over - < a1402/s1412.0/e0.0
  purple/4/toji.png Normal (0, 0) 1 d2d-source-over - < a1402/s1412.0/e1.0
  purple/3/normal.png Normal (0, 0) 1 d2d-source-over - < a1500/s1500.0/e0.0
1000 [1100] [(1402, 1412, 0, 0)]: 382x547 base=1000
  purple/0/base1.png Normal (0, 0) 1 d2d-source-over - < a1100/s1100.0/e0.0"#,
            "{got}"
        );
        let got = &shown.logs;
        assert_eq!(
            got,
            r#"level=INFO message=self_alpha: 透過の扱いを決めた kind="shell" key="seriko.use_self_alpha" dir=<dir> treatment="1" declared=true
level=DEBUG message=bake: element が全透明（α=0）でトリム後 0 寸です set=0 rel_path="purple/a/null.png" original_w=382 original_h=547
level=DEBUG message=shell: element0 が在るため面の画像を土台に使わなかった surface_id=0 file="surface0.png"
level=DEBUG message=shell: element0 が在るため面の画像を土台に使わなかった surface_id=10 file="surface10.png"
level=INFO message=shell: シェルの面の画像の一覧が終わった shell_dir=<dir> recognized=2 used=0 shadowed=2"#,
            "{got}"
        );
        assert_eq!(measured.logs, "");
        for loaded in [&shown, &measured] {
            let got = loaded.sizes();
            assert_eq!(
                got,
                r#"336x400 [10, 2100, 2101, 2102, 2103, 2104, 2105, 2106, 2107, 2108, 2109, 2110, 2200, 2201, 2202, 2203, 2204, 2205, 2206, 2207, 2208, 2209, 2210]
382x547 [1000, 1100, 1101, 1200, 1201, 1202, 1203, 1204, 1205, 1206, 1207, 1208, 1209, 1210, 1211, 1300, 1301, 1302, 1303, 1304, 1305, 1410, 1411, 1412, 1413, 1414, 1500, 1501, 1502, 1503, 1600, 1700, 1701, 1800, 1801]
434x687 [0]
0 0 434 687"#,
                "{got}"
            );
        }
    });
}
