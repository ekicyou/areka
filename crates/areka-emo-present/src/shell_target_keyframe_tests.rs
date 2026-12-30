//! 読み込みの入口を通した、キーフレームの値と記録の決定論テスト。

use areka_emo_atlas::{ElementId, MemoryDecoder, WicDecoderArm};
use areka_emo_compose::keyframe::{ElementKey, KeyframeBody, ShellKeyframes};
use areka_emo_compose::{
    BindSet, ComposeMethod, Composer, DrawPlan, PatternFrame, PatternState, SurfaceMaster,
};
use areka_parsers::shell::{ElementOptions, parse_all};
use log_capture_kit::{LineFormat, capture, capture_lines};
use temp_path_kit::TempPath;

use super::super::source_tests::FixedLocator;
use super::super::test_support::{
    CapturedEvent, SHELL_TARGET, claudia_shell_dir, decoder_with, emo2_shell_dir, insert_solid,
    konnoyayame_shell_dir, r_post_and_komainu_shell_dir, with_com_initialized, write_descript,
};
use super::super::*;
use super::read_keyframes;

/// 今の読み手の記録になる範囲の行を、キーフレームの間違いより後ろに置く。
const SURFACES: &str = "\
charset,UTF-8
keyframe.揺れ
{
target,rotate
time,600ms
tiem, 5
frame,0%,0deg
frame,100%,10deg
}
surface0
{
element0,overlay,base.png,0,0,--name,体,--keyframe,揺れ
element1,overlay,200,0,0,--name,腕,--keyframe,hop
keyframe,swing
}
surface1-3
{
element0,overlay,base.png,0,0,--keyframe, 無い
}
surface5-9000
{
element0,overlay,base.png,0,0
}
";

const UNKNOWN_LINE: &str = "shell: surfaces.txt の 6 行目（ブレス `keyframe.揺れ`）の `tiem, 5` は知らない名前の行なのでこの行を無視します";
const MISSING_NAME: &str = "shell: surfaces.txt の 18 行目（ブレス `surface1-3`）の `element0,overlay,base.png,0,0,--keyframe, 無い` は`無い` という名前の定義が無いのでその名前を無視します";

fn shell() -> (TempPath, MemoryDecoder) {
    let dir = TempPath::under_target("shell-keyframe");
    std::fs::write(dir.child("surfaces.txt"), SURFACES).expect("書ける");
    write_descript(dir.path());
    std::fs::File::create(dir.child("200.png")).expect("置ける");
    let mut dec = decoder_with(dir.path(), &["base.png", "200.png"]);
    dec.insert_pna(dir.child("base.png"));
    (dir, dec)
}

/// 警告より重い、入口の記録の（重さ, 文言）。
fn loud(events: &[CapturedEvent]) -> Vec<(tracing::Level, &str)> {
    events
        .iter()
        .filter(|e| e.target == SHELL_TARGET && e.level <= tracing::Level::WARN)
        .map(|e| (e.level, e.message()))
        .collect()
}

/// サーフェス `id` の element `number` の固有名と、当たる定義の名前。
fn element(keyframes: &ShellKeyframes, id: u32, number: u32) -> (Option<&str>, Vec<&str>) {
    let surface = keyframes.surface(id).expect("サーフェスに割り当てが在る");
    let row = &surface.elements[&ElementKey { number, nth: 0 }];
    let names = row.target.applied.iter().map(|one| &*one.def().name);
    (row.name.as_deref(), names.collect())
}

#[test]
fn a_load_applies_the_keyframes_and_records_each_mistake_once_after_the_readers() {
    let (dir, dec) = shell();
    let (target, events) = capture(|| load_shell_target(dir.path(), &dec).expect("読める"));

    let loud = loud(&events);
    assert_eq!(loud.len(), 4, "{loud:#?}");
    assert_eq!(loud[0].0, tracing::Level::ERROR);
    assert!(loud[0].1.contains("`5-9000`"), "{loud:#?}");
    let warn = tracing::Level::WARN;
    assert_eq!(loud[1..3], [(warn, UNKNOWN_LINE), (warn, MISSING_NAME)]);
    assert!(loud[3].1.contains(".pna"), "{loud:#?}");

    let world = target.build_world();
    let keyframes = world.keyframes();
    let shake = keyframes.table().get("揺れ").expect("引ける");
    assert!(matches!(shake.body, KeyframeBody::Motion(_)));
    assert_eq!(element(keyframes, 0, 0), (Some("体"), vec!["揺れ"]));
    assert_eq!(element(keyframes, 0, 1), (Some("腕"), vec!["hop"]));
    let own = keyframes.surface(0).and_then(|one| one.own.as_ref());
    assert_eq!(&*own.expect("在る").applied[0].def().name, "swing");
}

#[test]
fn a_silent_load_records_nothing_and_gives_equal_keyframes() {
    let (dir, dec) = shell();
    let shown = load_shell_target(dir.path(), &dec).expect("読める");
    let (quiet, events) = capture(|| load_shell_target_quiet(dir.path(), &dec).expect("読める"));

    assert_eq!(loud(&events), []);
    let (shown, quiet) = (shown.build_world(), quiet.build_world());
    assert_eq!(quiet.keyframes(), shown.keyframes());
    assert_ne!(**quiet.keyframes(), ShellKeyframes::default());
}

#[test]
fn loading_twice_gives_equal_keyframes_and_the_same_records_in_order() {
    let (dir, dec) = shell();
    let load = || capture(|| load_shell_target(dir.path(), &dec).expect("読める"));
    let ((first, first_events), (second, second_events)) = (load(), load());

    assert_eq!(loud(&first_events), loud(&second_events));
    let (first, second) = (first.build_world(), second.build_world());
    assert_eq!(first.keyframes(), second.keyframes());
    assert_ne!(**first.keyframes(), ShellKeyframes::default());
}

#[test]
fn every_world_shares_one_value_and_rebuilding_records_nothing() {
    let (dir, dec) = shell();
    let mut target = load_shell_target(dir.path(), &dec).expect("読める");
    let (worlds, events) = capture(|| {
        target.set_compose_mode(ComposeMode::F16);
        let (first, second) = (target.take_world(), target.take_world());
        [first, second, target.build_world()]
    });

    assert_eq!(loud(&events), []);
    assert_eq!(
        element(worlds[0].keyframes(), 0, 0),
        (Some("体"), vec!["揺れ"])
    );
    for world in &worlds {
        assert!(Arc::ptr_eq(world.keyframes(), target.keyframes()));
    }
}

#[test]
fn a_composite_shell_keeps_its_own_keyframes_and_records_them_once() {
    let tmp = TempPath::under_target("shell-keyframe-composite");
    let (own, lender) = (tmp.child("me"), tmp.child("a"));
    let place = |dir: &Path, surfaces: &str| {
        std::fs::create_dir_all(dir).expect("作れる");
        std::fs::write(dir.join("surfaces.txt"), surfaces).expect("書ける");
        write_descript(dir);
    };
    place(
        &lender,
        "charset,UTF-8\nsurface1\n{\nelement0,overlay,p1.png,0,0\n}\n",
    );
    let borrow = "sakura.surface.alias\n{\n10,[a:1]\n}\n";
    place(&own, &format!("{SURFACES}{borrow}"));
    std::fs::File::create(own.join("200.png")).expect("置ける");
    let mut dec = decoder_with(&own, &["base.png", "200.png"]);
    dec.insert(lender.join("p1.png"), 1, 1, 4, vec![1, 2, 3, 255], true);
    let locator = FixedLocator {
        dir: lender,
        asked: Default::default(),
    };
    let source = ShellSource {
        dir: &own,
        ghost_dir: tmp.path(),
        locator: &locator,
    };
    let mode = LoadMode::Display(AnimationLimits::current());
    let (target, events) = capture(|| load_shell_target_from(&source, &dec, mode).expect("読める"));

    let world = target.build_world();
    assert!(world.lenders().is_composite());
    let loud = loud(&events);
    let count = |text| loud.iter().filter(|(_, message)| *message == text).count();
    assert_eq!((count(UNKNOWN_LINE), count(MISSING_NAME)), (1, 1));
    assert_eq!(element(world.keyframes(), 0, 0), (Some("体"), vec!["揺れ"]));
    assert_eq!(element(world.keyframes(), 0, 1), (Some("腕"), vec!["hop"]));
}

// ── 今までのシェルを変えない ──────────────────────────────────────────────────

/// `«…»` の中が、キーフレームの書き方で足した所。
const MARKED: &str = "\
charset,UTF-8
descript
{
version,1
}
«keyframe.揺れ
{
target,rotate
time,600ms
frame,0%,0deg
frame,100%,10deg
}
keyframe.合わせ
{
keyframe,揺れ,hop
}
»balloon.札
{
size,40,20
}
sakura.cursor
{
mouseup0,頭,system:hand
}
sakura.tooltips
{
頭,なでる
}
surface0
{
element0,overlay,base.png,0,0«,--name,体,--keyframe,揺れ,--delay,200ms»
element1,overlay,20,3,4«,--transform-origin,50%,50%»
element2,overlay,part.png,1,1«,--name,腕»,--alpha,50
element3,overlay,part.png,5,5«,--keyframe,合わせ»,--opacity,50
element4,overlay,part.png,2,2,--delay,1s
element5,blend-add-glow,base.png,0,0«,--keyframe,揺れ»
element6,overlay,missing.png,0,0«,--name,無い絵»
element7,balloon,札,1,2
«keyframe,swing,--rate,50%
»collision0,0,0,4,4,頭
collisionex1,腕,ellipse,1,1,5,5
animation1.interval,bind
animation1.pattern0,overlay,21,0,1,1
«animation1.name,着せ替え
animation1.keyframe,hop
»animation2.interval,random,4
animation2.pattern0,overlay,777,0,0,0
animation2.pattern1,overlay,20,100,2,2
}
surface11-13,15
{
element0,overlay,part.png,0,0«,--name,体»
«keyframe,揺れ
»0interval,always
0pattern0,21,10,overlay,1,1
«animation0.keyframe,swing
»}
surface20,21
{
element0,overlay,part.png,0,0
}
surface0
{
element0,overlay,part.png,7,0«,--keyframe,hop»
collision1,1,1,2,2,足
}
surface.append0,11-12
{
element0,overlay,part.png,0,7«,--name,足»
collision2,0,7,4,9,追記
animation3.interval,bind
animation3.pattern0,insert,1
«animation3.keyframe,揺れ
»}
surface.append99
{
element0,overlay,part.png,0,0«,--name,届かない»
«keyframe,hop
»}
surface1,abc
{
element0,overlay,part.png,0,0
}
";

/// [`MARKED`] に続けると、相手のシェルの 1 番を借りて書き足す合成シェルになる。
const MARKED_BORROW: &str = "\
sakura.surface.alias
{
借りた,[a:1]
}
surface.append,a:1
{
element5,overlay,base.png,3,3«,--name,足した,--keyframe,揺れ»
«keyframe,揺れ
»}
";

const MARKED_LENDER: &str = "\
charset,UTF-8
surface1
{
element0,overlay,base.png,0,0«,--name,相手,--keyframe,hop»,--opacity,50
collision0,0,0,2,2,相手
«keyframe,swing
»animation1.interval,always
animation1.pattern0,overlay,2,0,1,0
«animation1.name,動き
»}
surface2
{
element0,overlay,part.png,0,0
}
";

/// 足した所を除いた文面。
fn plain(marked: &str) -> String {
    let mut parts = marked.split('«');
    let head = parts.next().expect("頭").to_owned();
    parts.fold(head, |text, part| {
        text + part.split_once('»').expect("閉じている").1
    })
}

/// 足した所を残した文面。
fn added(marked: &str) -> String {
    marked.replace(['«', '»'], "")
}

/// 読み込みの結果と、そのときの全部の重さの記録の行（置き場所は `<dir>` と書く）。
fn load_texts(own: &str, lender: &str) -> (ShellTarget, Vec<String>) {
    let tmp = TempPath::under_target("shell-keyframe-unchanged");
    let locator = FixedLocator {
        dir: tmp.child("a"),
        asked: Default::default(),
    };
    let own_dir = tmp.child("me");
    let mut dec = MemoryDecoder::new();
    for (dir, text) in [(&own_dir, own), (&locator.dir, lender)] {
        std::fs::create_dir_all(dir).expect("作れる");
        std::fs::write(dir.join("surfaces.txt"), text).expect("書ける");
        write_descript(dir);
        insert_solid(&mut dec, dir, "base.png", (8, 9), [10, 20, 30, 255]);
        insert_solid(&mut dec, dir, "part.png", (4, 3), [40, 50, 60, 255]);
    }
    let source = ShellSource {
        dir: &own_dir,
        ghost_dir: tmp.path(),
        locator: &locator,
    };
    let mode = LoadMode::Display(AnimationLimits::current());
    let (target, lines) = capture_lines(LineFormat::LevelFields, || {
        load_shell_target_from(&source, &dec, mode).expect("読める")
    });
    let shown = tmp.path().display().to_string();
    let lines = lines.iter().map(|line| {
        line.replace(&shown.replace('\\', "\\\\"), "<dir>")
            .replace(&shown, "<dir>")
    });
    (target, lines.collect())
}

/// 警告と、警告より重い行。
fn loud_lines(lines: &[String]) -> Vec<&str> {
    let loud = |line: &&str| line.starts_with("level=WARN") || line.starts_with("level=ERROR");
    lines.iter().map(String::as_str).filter(loud).collect()
}

/// 自前だけの検体の記録。キーフレームを読まない版で採った行を写してある。
const OWN_RECORDS: &[&str] = &[
    r#"level=INFO message=self_alpha: 透過の扱いを決めた kind="shell" key="seriko.use_self_alpha" dir=<dir>\me treatment="1" declared=true"#,
    r#"level=DEBUG message=未知の合成メソッド名: Unknown シームへ吸収 method=blend-add-glow"#,
    r#"level=DEBUG message=surface id 重複: 前の定義へ後のブレスの行を足す id=0"#,
    r#"level=WARN message=element番号の二重定義: 前の行も残して両方を足す（SSP と同じ） surface_id=0 element=0 count=1"#,
    r#"level=WARN message=collision番号の二重定義: 前の行も残して両方を足す（SSP と同じ） surface_id=0 collision=1 count=1"#,
    r#"level=WARN message=element番号の二重定義: 前の行も残して両方を足す（SSP と同じ） surface_id=0 element=0 count=1"#,
    r#"level=WARN message=element番号の二重定義: 前の行も残して両方を足す（SSP と同じ） surface_id=11 element=0 count=1"#,
    r#"level=WARN message=element番号の二重定義: 前の行も残して両方を足す（SSP と同じ） surface_id=12 element=0 count=1"#,
    r#"level=WARN message=surface.append 対象 id が未存在: 新設せずスキップ（存在条件付き） id=99"#,
    r#"level=WARN message=shell: surfaces.txt のブレス `surface0` の element3 のオプション `--opacity,50` はareka が描画に映さないので使わない"#,
    r#"level=WARN message=shell: surfaces.txt のブレス `surface0` の element4 のオプション `--delay,1s` はareka が描画に映さないので使わない"#,
    r#"level=WARN message=shell: surfaces.txt のブレス `surface1,abc` の `abc` は番号が読めないので飛ばした"#,
    r#"level=WARN message=shell: surfaces.txt は旧書式の行（ブレス `surface11-13,15` の `0interval,always`）と新しい書式の行（ブレス `surface0` の `animation1.interval,bind`）が混ざっているので両方読んだ（版の宣言は`version,1`）"#,
    r#"level=WARN message=shell: コマの相手の面が宣言も画像も無い（描かずに続行） surface_id=0 target=777"#,
    r#"level=ERROR message=shell: shell bake で脱落した element error=bake: decode failed: decode: file not found: <dir>\me\missing.png"#,
    r#"level=WARN message=shell: areka が描けない描画メソッドの element定義を描かない heading="surface0" element="5" method="blend-add-glow""#,
    r#"level=INFO message=shell: 箱を読んだ（書かれた balloon.*ブレスの数・箱の置き場所を持つサーフェスの数） braces=1 surfaces=1"#,
    r#"level=INFO message=shell: シェルの面の画像の一覧が終わった shell_dir=<dir>\me recognized=0 used=0 shadowed=0"#,
];

/// 合成シェルにすると増える記録の行。採り方は [`OWN_RECORDS`] と同じ。
const LENT_RECORDS: &[&str] = &[
    r#"level=INFO message=shell: 借りる相手を読んだ event="shell_lender_loaded" name="a" borrower="<dir>\\me" folder=<dir>\a tier=Home surfaces=2 pixels=84"#,
    r#"level=DEBUG message=shell: surfaces.txt のブレス `surface1` の element0 のオプション `--opacity,50` はareka が描画に映さないので使わない folder=<dir>\a"#,
    r#"level=DEBUG message=shell: surfaces.txt の版の宣言（宣言なし（0 として読む））とブレス `surface1` の `animation1.interval,always` の書式が食い違うが読んだ folder=<dir>\a"#,
];

#[test]
fn a_shell_without_keyframes_keeps_its_records() {
    let (own, lender) = (plain(MARKED), plain(MARKED_LENDER));
    let (_, lines) = load_texts(&own, &lender);
    assert_eq!(lines, OWN_RECORDS, "{lines:#?}");

    let (_, mut lines) = load_texts(&(own + &plain(MARKED_BORROW)), &lender);
    // 描けない語の `debug!` は、合成シェルでは 2 度出る。
    assert_eq!(lines.len(), OWN_RECORDS.len() + 1 + LENT_RECORDS.len());
    lines.retain(|line| !OWN_RECORDS.contains(&line.as_str()));
    assert_eq!(lines, LENT_RECORDS, "{lines:#?}");
}

/// 再生のオプションは持つが、キーフレームも名前も変形の中心も無い element の行。
const PLAY_OPTIONS_ONLY: &str = "\
charset,UTF-8
surface0-2
{
element0,overlay,base.png,0,0,--alpha,50,--foo,--time,5
element1,overlay,part.png,0,0,--delay,1s,--iteration-count,infinite
element2,overlay,part.png,0,0,--clipping,0,0,2,2,--scaling,200,--fill-mode,both
element3,overlay,part.png,0,0,--rate,50%,--clipping,1
}
";

#[test]
fn element_rows_with_only_play_options_keep_their_records() {
    let (_, lines) = load_texts(PLAY_OPTIONS_ONLY, "");
    assert_eq!(
        loud_lines(&lines),
        [
            r#"level=WARN message=shell: surfaces.txt のブレス `surface0-2` の element0 のオプション `--foo,--time,5` はareka が描画に映さないので使わない"#,
            r#"level=WARN message=shell: surfaces.txt のブレス `surface0-2` の element1 のオプション `--delay,1s,--iteration-count,infinite` はareka が描画に映さないので使わない"#,
            r#"level=WARN message=shell: surfaces.txt のブレス `surface0-2` の element2 のオプション `--scaling,200,--fill-mode,both` はareka が描画に映さないので使わない"#,
            r#"level=WARN message=shell: surfaces.txt のブレス `surface0-2` の element3 のオプション `--rate,50%,--clipping,1` は`--clipping` の値が 4 つに足りないのでその `--clipping` は書かれていないものとして扱う"#,
            r#"level=WARN message=shell: surfaces.txt のブレス `surface0-2` の element3 のオプション `--rate,50%` はareka が描画に映さないので使わない"#,
        ],
        "{lines:#?}"
    );
}

/// 実在のシェルの（フォルダ, 記録の行の数）。数は、キーフレームを読まない版で採った。
fn real_shells() -> [(PathBuf, usize); 4] {
    [
        (emo2_shell_dir(), 5),
        (r_post_and_komainu_shell_dir(), 12),
        (konnoyayame_shell_dir(), 20),
        (claudia_shell_dir(), 4),
    ]
}

#[test]
fn real_shells_keep_their_records() {
    with_com_initialized(|| {
        let dec = WicDecoderArm::new().expect("WIC の復号器");
        for (dir, count) in real_shells() {
            let (_, lines) = capture_lines(LineFormat::LevelFields, || {
                load_shell_target(&dir, &dec).expect("読める")
            });
            assert_eq!(lines.len(), count, "{lines:#?}");
            assert_eq!(loud_lines(&lines), [""; 0]);
        }
    });
}

/// `«…»` の中の `animation*.name` の行だけが新しい書き方。空の名前と、pattern の無い番号も書く。
const NAMED_ANIMATIONS: &str = "\
charset,UTF-8
descript
{
version,1
}
surface0,1
{
element0,overlay,base.png,0,0
animation1.interval,bind
animation1.pattern0,overlay,2,0,1,1
«animation1.name,前の名前
animation1.name,着せ替え
»animation2.interval,always
animation2.pattern0,overlay,2,0,2,2
«animation2.name,
animation9.name,無い
»}
surface2
{
element0,overlay,part.png,0,0
}
surface.append0
{
animation3.interval,bind
animation3.pattern0,overlay,2,0,3,3
«animation3.name,足した
»}
";

#[test]
fn animation_names_alone_add_no_record() {
    let (mut before, before_lines) = load_texts(&plain(NAMED_ANIMATIONS), "");
    let (mut after, lines) = load_texts(&added(NAMED_ANIMATIONS), "");
    assert_eq!(loud_lines(&lines), [""; 0]);
    assert_eq!(lines, before_lines);
    assert_same_pictures(&mut before, &mut after, NAMED_ANIMATIONS);
    assert_eq!(**before.keyframes(), ShellKeyframes::default());
    let names = |id| {
        let surface = after.keyframes().surface(id).expect("割り当てが在る");
        let animations = surface.animations.iter();
        animations
            .map(|(&number, one)| (number, one.name.as_deref()))
            .collect::<Vec<_>>()
    };
    let (dress, more) = ((1, Some("着せ替え")), (3, Some("足した")));
    assert_eq!((names(0), names(1)), (vec![dress, more], vec![dress]));
}

/// element の行の後ろに足した欄（どれも `,` で始まる）。短い物が長い物の一部を消さないように、長い順に並べる。
fn inline_parts(marked: &str) -> Vec<&str> {
    let parts = marked.split('«').skip(1);
    let mut parts: Vec<_> = parts
        .map(|part| part.split_once('»').expect("閉じている").0)
        .filter(|part| part.starts_with(','))
        .collect();
    parts.sort_by_key(|part| std::cmp::Reverse(part.len()));
    parts
}

/// オプションの原文から、足した欄を除く。
fn without_inline(options: &mut ElementOptions, inline: &[&str]) {
    let mut text = format!(",{}", options.as_str());
    for part in inline {
        text = text.replace(part, "");
    }
    *options = ElementOptions::new(text.trim_start_matches(',').to_owned());
}

/// サーフェスの全部の、element・当たり判定・アニメーションの表。
fn surfaces(world: &EmoWorld, inline: &[&str]) -> Vec<SurfaceMaster> {
    let ids = world.surface_ids();
    let mut surfaces: Vec<_> = ids
        .map(|id| world.surface(id).expect("在る").clone())
        .collect();
    let elements = surfaces.iter_mut().flat_map(|one| &mut one.elements);
    elements.for_each(|element| without_inline(&mut element.options, inline));
    surfaces
}

/// サーフェスの全部の、着せ替えとコマの在る無しごとの描く計画。
fn plans(target: &ShellTarget, world: &EmoWorld) -> Vec<DrawPlan> {
    let mut frames = PatternState::default();
    let frame = PatternFrame {
        surface_id: 2,
        method: ComposeMethod::Overlay,
        x: 5,
        y: 6,
    };
    frames.set(2, frame);
    let mut plans = Vec::new();
    for id in world.surface_ids() {
        for (binds, frames) in [
            (vec![], PatternState::default()),
            (vec![1, 3], PatternState::default()),
            (vec![1], frames.clone()),
        ] {
            let binds = BindSet::from_ids(binds);
            let plan = Composer::new().plan(world, target.atlas(), id, &binds, &frames);
            plans.push(plan.expect("計画を組める"));
        }
    }
    plans
}

/// 読み込みで組んだ面の表と、後から組み直した面の表の両方で、足す前と後の絵が等しいかを見る。
fn assert_same_pictures(before: &mut ShellTarget, after: &mut ShellTarget, marked: &str) {
    let inline = inline_parts(marked);
    let keys = |atlas: &AtlasTable| {
        let ids = (0..atlas.len() as u32).map(ElementId);
        ids.map(|id| atlas.key(id).clone()).collect::<Vec<_>>()
    };
    assert_eq!(keys(after.atlas()), keys(before.atlas()));
    for _ in ["読み込みで組んだ表", "組み直した表"] {
        let (old, new) = (before.take_world(), after.take_world());
        assert_eq!(surfaces(&new, &inline), surfaces(&old, &[]));
        assert_eq!(new.alias_snapshot(), old.alias_snapshot());
        for id in old.surface_ids() {
            assert_eq!(new.hit_regions(id), old.hit_regions(id));
        }
        let (old, new) = (plans(before, &old), plans(after, &new));
        assert!(old.iter().any(|plan| plan.items.len() > 3), "{old:#?}");
        assert_eq!(new, old);
    }
}

#[test]
fn adding_keyframes_changes_neither_the_pictures_nor_the_records() {
    for own in [MARKED.to_owned(), MARKED.to_owned() + MARKED_BORROW] {
        let (mut before, before_lines) = load_texts(&plain(&own), &plain(MARKED_LENDER));
        let (mut after, lines) = load_texts(&added(&own), &added(MARKED_LENDER));

        assert_same_pictures(&mut before, &mut after, &(own + MARKED_LENDER));
        assert_eq!(lines, before_lines);
        assert_eq!(before.keyframes().surfaces().count(), 0);
        assert_eq!(element(after.keyframes(), 0, 0), (Some("体"), vec!["揺れ"]));
        assert_eq!(element(after.keyframes(), 11, 0), (Some("体"), vec![]));
    }
}

/// キーフレームの転記のほかの欄が、足す前と等しいかを見る。
fn assert_same_text(before: &str, after: &str, inline: &[&str]) {
    let (before, mut after) = (parse_all(before), parse_all(after));
    assert_eq!(before.keyframes, Default::default());
    assert_ne!(std::mem::take(&mut after.keyframes), before.keyframes);
    let surfaces = after.shell.surfaces.iter_mut().map(|one| &mut one.elements);
    let appends = after.shell.appends.iter_mut().map(|one| &mut one.elements);
    for element in surfaces.chain(appends).flatten() {
        without_inline(&mut element.options, inline);
    }
    assert_eq!(after, before);
}

#[test]
fn adding_keyframes_changes_no_other_field_of_the_text() {
    for marked in [MARKED, MARKED_BORROW, MARKED_LENDER, NAMED_ANIMATIONS] {
        assert_same_text(&plain(marked), &added(marked), &inline_parts(marked));
    }
}

/// 実在のシェルの element の行に足す欄。
const REAL_INLINE: &str = ",--name,体,--keyframe,hop";

/// 実在のシェルの文面の、サーフェスのブレスと、element の行と、pattern の在る番号の全部へ参照を足す。
fn with_references(text: &str) -> String {
    let mut rows = Vec::new();
    let mut heading = "";
    for row in text.lines().map(str::trim_end) {
        let inline = if row.starts_with("element") {
            REAL_INLINE
        } else {
            ""
        };
        rows.push(format!("{row}{inline}"));
        if row == "{" && heading.starts_with("surface") {
            rows.push("keyframe,swing".to_owned());
        }
        if let Some((number, _)) = row.split_once(".pattern0,") {
            rows.push(format!("{number}.name,名前\n{number}.keyframe,hop"));
        }
        if !row.is_empty() {
            heading = row;
        }
    }
    rows.join("\n")
}

#[test]
fn adding_references_to_real_shells_changes_no_other_field_and_no_surface() {
    for (dir, _) in real_shells() {
        let bytes = std::fs::read(dir.join("surfaces.txt")).expect("読める");
        let before = decode(&bytes, DefaultEncoding::Ansi);
        let after = with_references(&before);
        let inline = [REAL_INLINE];
        assert_same_text(&before, &after, &inline);
        let world = |text: &str| {
            let text = parse_all(text);
            let reading = read_keyframes(&text.keyframes, &text.shell, None, Default::default());
            EmoWorld::build_with_keyframes(
                &text.shell,
                &Default::default(),
                Default::default(),
                Default::default(),
                reading,
                false,
            )
            .0
        };
        let old = surfaces(&world(&before), &[]);
        assert!(!old.is_empty(), "{}", dir.display());
        assert_eq!(surfaces(&world(&after), &inline), old);
    }
}
