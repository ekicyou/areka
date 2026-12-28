//! シェルの本文から組んだ役者へ合図を流し、`\s` の答え・表示の指令の番号と着せ替えの番号の組・記録の行を、
//! 1 つの写しとしてまとめて固定する。

use areka_parsers::package::BindGroupDefaults;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::{LineFormat, capture_lines};

use super::SerikoMsg;
use super::test_support::{ActorRig, carrier_cue, emote_cue, fired, top_frames};
use crate::bind::tests::groups_of;
use crate::output::DisplayCommand;

const DESCRIPT: &str = "charset,UTF-8\r\n\
sakura.bindgroup11.name,帽子,麦わら\r\n\
sakura.bindgroup10.name,帽子,野球帽\r\n\
sakura.bindgroup20.name,服,制服\r\n\
sakura.bindgroup20.default,1\r\n\
sakura.bindgroup21.name,服,私服\r\n\
sakura.bindoption0.group,服,mustselect\r\n\
sakura.bindgroup30.name,飾り,星\r\n\
sakura.bindgroup31.name,飾り,月\r\n\
sakura.bindoption1.group,飾り,multiple\r\n\
sakura.bindgroup40.name,耳,赤\r\n\
sakura.bindgroup40.hover,頭\r\n\
kero.bindgroup10.name,帽子,野球帽\r\n\
char2.bindgroup50.name,帽子,野球帽\r\n";

/// 帽子の 10 は着ている間だけ動く絵、30 は 1 枚絵、番号 5 は着せ替えと関係なく動く絵。
const SURFACES: &str = "surface0\n{\nname,通常\ncollision0,0,0,10,10,頭\n\
animation5.interval,always\nanimation5.pattern0,overlay,105,0\nanimation5.pattern1,overlay,106,500\n\
animation5.pattern2,overlay,105,500\n\
animation10.interval,bind+always\nanimation10.pattern0,overlay,110,0\nanimation10.pattern1,overlay,111,500\n\
animation10.pattern2,overlay,110,500\n\
animation30.interval,bind\nanimation30.pattern0,overlay,130,0,0,0\n\
animation40.interval,bind+always\nanimation40.pattern0,overlay,140,0\nanimation40.pattern1,overlay,141,500\n\
animation40.pattern2,overlay,140,500\n}\n\
surface1\n{\nname,笑顔\n}\nsurface7\n{\n}\nsurface10\n{\n}\n\
surface105\n{\n}\nsurface106\n{\n}\nsurface110\n{\n}\nsurface111\n{\n}\nsurface130\n{\n}\n\
surface140\n{\n}\nsurface141\n{\n}\n\
sakura.surface.alias\n{\n照れ,[7,1]\n9,[7]\n}\nkero.surface.alias\n{\n照れ,[10]\n}\n";

enum Step<'a> {
    /// `\s[鍵]`。
    Surface(&'a str, &'a str),
    /// `\![bind,…]`。
    Bind(&'a str, &'a [&'a str]),
    /// スコープ 0 の当たり判定に乗る・離れる。
    Hover(Option<&'a str>),
    Tick,
}
use Step::{Bind, Hover, Surface, Tick};

/// 指令 1 件の面・着せ替えの番号・一番上のコマ（animation の番号:面）。
fn shown(command: &DisplayCommand) -> String {
    match command {
        DisplayCommand::Show {
            scope,
            surface_id,
            binds,
            pattern,
        } => {
            let frames: Vec<String> = (top_frames(pattern).iter())
                .map(|(id, surface)| format!("{id}:{surface}"))
                .collect();
            format!(
                "Show {scope} {surface_id} {:?} [{}]",
                binds.ids(),
                frames.join(" ")
            )
        }
        other => format!("{other:?}"),
    }
}

/// 時刻つきの手順を流し、手順ごとに「見出し・出た指令・記録の行（宛先は省く）」を並べた写しを返す。
fn transcript(rig: &mut ActorRig, steps: &[(i64, Step)]) -> String {
    let mut lines = Vec::new();
    for (at, step) in steps {
        let now = at_ms(*at);
        let (title, msg) = match step {
            Surface(scope, key) => (
                format!("{scope} s[{key}]"),
                SerikoMsg::Cue(fired(now, emote_cue(ms(0), scope, key))),
            ),
            Bind(scope, tokens) => (
                format!("{scope} bind,{}", tokens.join(",")),
                SerikoMsg::Cue(fired(now, carrier_cue(scope, "bind", tokens))),
            ),
            Hover(region) => (
                format!("0 hover {}", region.unwrap_or("-")),
                SerikoMsg::Hover {
                    scope: 0,
                    region: region.map(str::to_owned),
                    at: now,
                },
            ),
            Tick => ("tick".to_owned(), SerikoMsg::Tick { now }),
        };
        lines.push(format!("{at}: {title}"));
        let (commands, logs) = capture_lines(LineFormat::LevelFields, || rig.send(msg));
        lines.extend(commands.iter().map(|c| format!("  {}", shown(c))));
        lines.extend(logs.iter().map(|l| format!("  {l}")));
    }
    lines.join("\n")
}

fn own_stage(steps: &[(i64, Step)]) -> String {
    transcript(
        &mut ActorRig::from_shell(SURFACES, &groups_of(DESCRIPT)),
        steps,
    )
}

fn emo2_groups() -> BindGroupDefaults {
    areka_parsers::package::resolve_with_shell(
        &crate::sample_test_support::emo2_root(),
        areka_parsers::charset::DefaultEncoding::Utf8,
        None,
    )
    .expect("emo2 のシェルは解決できる")
    .bindgroups
}

/// `\s`: 話し手の別名（先頭の番号）→ 面の名前 → 番号の順に解く。シェルに無い番号はそのまま出し、解けない鍵は
/// 記録だけを残し、`-1` は隠す。隠した後の面も、そのスコープの既定の着せ替えで出る。
#[test]
fn surface_answers_carry_the_scope_defaults() {
    let got = own_stage(&[
        (0, Surface("0", "照れ")),
        (0, Surface("1", "照れ")),
        (0, Surface("0", "笑顔")),
        (0, Surface("1", "笑顔")),
        (0, Surface("0", "9")),
        (0, Surface("1", "9")),
        (0, Surface("0", "4040")),
        (0, Surface("0", "4040")),
        (0, Surface("0", "無い名前")),
        (0, Surface("0", "-2")),
        (0, Surface("0", "-1")),
        (0, Surface("0", "1")),
        (0, Surface("2", "照れ")),
        (0, Surface("2", "通常")),
    ]);
    assert_eq!(
        got,
        r#"0: 0 s[照れ]
  Show 0 7 [20] []
0: 1 s[照れ]
  Show 1 10 [] []
0: 0 s[笑顔]
  Show 0 1 [20] []
0: 1 s[笑顔]
  Show 1 1 [] []
0: 0 s[9]
  Show 0 7 [20] []
0: 1 s[9]
  Show 1 9 [] []
0: 0 s[4040]
  Show 0 4040 [20] []
0: 0 s[4040]
0: 0 s[無い名前]
  level=ERROR message=seriko: surface を解決できず読み飛ばす（未知 alias／範囲外など） key=無い名前 scope=0
0: 0 s[-2]
  level=ERROR message=seriko: surface を解決できず読み飛ばす（未知 alias／範囲外など） key=-2 scope=0
0: 0 s[-1]
  Hide { scope: ActorKey("0") }
0: 0 s[1]
  Show 0 1 [20] []
0: 2 s[照れ]
  level=ERROR message=seriko: surface を解決できず読み飛ばす（未知 alias／範囲外など） key=照れ scope=2
0: 2 s[通常]
  Show 2 0 [] []
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="2" slot=Shell animation_id=5"#,
        "{got}"
    );
}

/// 複数を選べないカテゴリ: Y を着けて外すと空になり、Y・Z を着けて Z を外しても Y は戻らない。外れた番号の
/// 動く絵のコマだけが消え、着せ替えと関係ない番号のコマは残る。
#[test]
fn a_single_choice_category_does_not_bring_the_former_part_back() {
    let got = own_stage(&[
        (0, Surface("0", "0")),
        (100, Bind("0", &["帽子", "野球帽", "1"])),
        (650, Tick),
        (700, Bind("0", &["帽子", "野球帽", "1"])),
        (750, Bind("0", &["帽子", "野球帽", "0"])),
        (800, Bind("0", &["帽子", "野球帽", "0"])),
        (900, Bind("0", &["帽子", "野球帽", "1"])),
        (1000, Bind("0", &["帽子", "麦わら", "1"])),
        (1100, Bind("0", &["帽子", "麦わら", "0"])),
    ]);
    assert_eq!(
        got,
        r#"0: 0 s[0]
  Show 0 0 [20] []
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="0" slot=Shell animation_id=5
100: 0 bind,帽子,野球帽,1
  Show 0 0 [10, 20] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=true
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="0" slot=Shell animation_id=10
650: tick
  Show 0 0 [10, 20] [5:106 10:111]
700: 0 bind,帽子,野球帽,1
  level=DEBUG message=seriko: bind 集合を更新（非表示/未知 scope または同値ゆえ発行なし） name="bind" scope=0 category=帽子 part=野球帽 id=10 on=true
750: 0 bind,帽子,野球帽,0
  Show 0 0 [20] [5:106]
  level=INFO message=seriko: bind から外れた ID の保持コマを除去 scope=0 id=10
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=false
  level=INFO message=seriko: loop bind から外れた ID の再生を停止（保持コマ除去・bindopt 7.3） scope="0" slot=Shell animation_id=10
800: 0 bind,帽子,野球帽,0
  level=DEBUG message=seriko: bind 集合を更新（非表示/未知 scope または同値ゆえ発行なし） name="bind" scope=0 category=帽子 part=野球帽 id=10 on=false
900: 0 bind,帽子,野球帽,1
  Show 0 0 [10, 20] [5:106]
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=true
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="0" slot=Shell animation_id=10
1000: 0 bind,帽子,麦わら,1
  Show 0 0 [11, 20] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=麦わら id=11 on=true
  level=INFO message=seriko: loop bind から外れた ID の再生を停止（保持コマ除去・bindopt 7.3） scope="0" slot=Shell animation_id=10
1100: 0 bind,帽子,麦わら,0
  Show 0 0 [20] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=麦わら id=11 on=false"#,
        "{got}"
    );
}

/// 残りの操作: `mustselect` は着ているパーツだけ外せず警告する・`multiple` は足し引き・着脱を書かない形と
/// パーツも書かない `,,` は反対へ替える・スコープごとに別の名前表・無い名前と壊れた形は記録だけ。
#[test]
fn every_other_dress_operation_keeps_its_pair_and_its_log_line() {
    let got = own_stage(&[
        (0, Bind("0", &["飾り", "星", "1"])),
        (0, Surface("0", "1")),
        (0, Bind("0", &["服", "制服", "0"])),
        (0, Bind("0", &["服", "私服", "0"])),
        (0, Bind("0", &["服", "私服", "1"])),
        (0, Bind("0", &["服", "私服"])),
        (0, Bind("0", &["服", "", "0"])),
        (0, Bind("0", &["服", "", ""])),
        (0, Bind("0", &["飾り", "月", "1"])),
        (0, Bind("0", &["飾り", "星", "0"])),
        (0, Bind("0", &["飾り", "", ""])),
        (0, Bind("0", &["帽子", "", ""])),
        (0, Bind("0", &["帽子", "", ""])),
        (0, Bind("0", &["帽子", "麦わら", ""])),
        (0, Bind("0", &["帽子", "野球帽", ""])),
        (0, Bind("0", &["帽子", "野球帽", ""])),
        (0, Surface("1", "10")),
        (0, Bind("1", &["帽子", "野球帽", "1"])),
        (0, Bind("1", &["飾り", "月", "1"])),
        (0, Surface("2", "10")),
        (0, Bind("2", &["帽子", "野球帽", ""])),
        (0, Bind("0", &["靴", "", "1"])),
        (0, Bind("0", &["", "麦わら", "1"])),
        (0, Bind("x", &["帽子", "麦わら", "1"])),
    ]);
    assert_eq!(
        got,
        r#"0: 0 bind,飾り,星,1
  level=DEBUG message=seriko: bind 集合を更新（非表示/未知 scope または同値ゆえ発行なし） name="bind" scope=0 category=飾り part=星 id=30 on=true
0: 0 s[1]
  Show 0 1 [20, 30] []
0: 0 bind,服,制服,0
  level=WARN message=seriko: mustselect カテゴリの脱衣指示を無視（正典・解除不可・bindopt 3.2） name="bind" scope=0 category=服 part=制服 id=20 on=false
0: 0 bind,服,私服,0
  level=DEBUG message=seriko: bind 集合を更新（非表示/未知 scope または同値ゆえ発行なし） name="bind" scope=0 category=服 part=私服 id=21 on=false
0: 0 bind,服,私服,1
  Show 0 1 [21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=服 part=私服 id=21 on=true
0: 0 bind,服,私服
  level=WARN message=seriko: mustselect カテゴリの脱衣指示を無視（正典・解除不可・bindopt 3.2） name="bind" scope=0 category=服 part=私服 id=21 on=false
0: 0 bind,服,,0
  level=DEBUG message=seriko: bind 集合を更新（非表示/未知 scope または同値ゆえ発行なし） name="bind" scope=0 category=服 part=制服 id=20 on=false
  level=WARN message=seriko: mustselect カテゴリの脱衣指示を無視（正典・解除不可・bindopt 3.2） name="bind" scope=0 category=服 part=私服 id=21 on=false
0: 0 bind,服,,
  Show 0 1 [21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=服 part=制服 id=20 on=true
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=服 part=私服 id=21 on=true
0: 0 bind,飾り,月,1
  Show 0 1 [21, 30, 31] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=飾り part=月 id=31 on=true
0: 0 bind,飾り,星,0
  Show 0 1 [21, 31] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=飾り part=星 id=30 on=false
0: 0 bind,飾り,,
  Show 0 1 [21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=飾り part=星 id=30 on=true
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=飾り part=月 id=31 on=false
0: 0 bind,帽子,,
  Show 0 1 [10, 21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=麦わら id=11 on=true
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=true
0: 0 bind,帽子,,
  Show 0 1 [10, 21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=麦わら id=11 on=true
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=true
0: 0 bind,帽子,麦わら,
  Show 0 1 [11, 21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=麦わら id=11 on=true
0: 0 bind,帽子,野球帽,
  Show 0 1 [10, 21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=true
0: 0 bind,帽子,野球帽,
  Show 0 1 [21, 30] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=false
0: 1 s[10]
  Show 1 10 [] []
0: 1 bind,帽子,野球帽,1
  Show 1 10 [10] []
  level=INFO message=seriko: bind 適用 name="bind" scope=1 category=帽子 part=野球帽 id=10 on=true
0: 1 bind,飾り,月,1
  level=ERROR message=seriko: bind の (カテゴリ, パーツ) を名前解決できず読み飛ばす（未宣言・状態不変・発行なし・R3.7・D8①） name="bind" scope=1 category=飾り part=月
0: 2 s[10]
  Show 2 10 [] []
0: 2 bind,帽子,野球帽,
  Show 2 10 [50] []
  level=INFO message=seriko: bind 適用 name="bind" scope=2 category=帽子 part=野球帽 id=50 on=true
0: 0 bind,靴,,1
  level=ERROR message=seriko: bind の (カテゴリ, パーツ) を名前解決できず読み飛ばす（未宣言・状態不変・発行なし・R3.7・D8①） name="bind" scope=0 category=靴 part=
0: 0 bind,,麦わら,1
  level=ERROR message=seriko: bind の破損入力（カテゴリ欠落・on/off 値破損）を読み飛ばす（D8③） name="bind" command=Custom { command: "bind", params: Array([String(""), String("麦わら"), String("1")]) }
0: x bind,帽子,麦わら,1
  level=WARN message=seriko: bind の scope 写像なし（数でない scope）で読み飛ばす（D7・D8⑤） name="bind" scope=x"#,
        "{got}"
    );
}

/// 当たり判定に乗る着せ替え: 乗っている間だけ組に入り、着ている組とは混ざらない。乗っている間に着せ替えの
/// 操作をしても、離れれば着ている組だけになる。乗って足されただけの番号は、反対へ替える形では着ていない扱い。
#[test]
fn a_hover_dress_is_added_only_while_hovered() {
    let got = own_stage(&[
        (0, Surface("0", "0")),
        (100, Hover(Some("足"))),
        (200, Hover(Some("頭"))),
        (250, Bind("0", &["耳", "赤", ""])),
        (300, Bind("0", &["帽子", "野球帽", "1"])),
        (400, Bind("0", &["耳", "赤", "1"])),
        (500, Bind("0", &["耳", "赤", ""])),
        (750, Tick),
        (800, Hover(None)),
        (900, Hover(Some("頭"))),
        (950, Surface("0", "1")),
        (1000, Hover(None)),
    ]);
    assert_eq!(
        got,
        r#"0: 0 s[0]
  Show 0 0 [20] []
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="0" slot=Shell animation_id=5
100: 0 hover 足
200: 0 hover 頭
  Show 0 0 [20, 40] []
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="0" slot=Shell animation_id=40
250: 0 bind,耳,赤,
  Show 0 0 [20, 40] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=耳 part=赤 id=40 on=true
300: 0 bind,帽子,野球帽,1
  Show 0 0 [10, 20, 40] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=帽子 part=野球帽 id=10 on=true
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="0" slot=Shell animation_id=10
400: 0 bind,耳,赤,1
  level=DEBUG message=seriko: bind 集合を更新（非表示/未知 scope または同値ゆえ発行なし） name="bind" scope=0 category=耳 part=赤 id=40 on=true
500: 0 bind,耳,赤,
  Show 0 0 [10, 20, 40] [5:106]
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=耳 part=赤 id=40 on=false
750: tick
  Show 0 0 [10, 20, 40] [5:106 40:141]
800: 0 hover -
  Show 0 0 [10, 20] [5:106 10:111]
900: 0 hover 頭
  Show 0 0 [10, 20, 40] [5:106 10:111]
  level=DEBUG message=seriko: loop 一番上の always の再生が生まれた scope="0" slot=Shell animation_id=40
950: 0 s[1]
  Show 0 1 [10, 20, 40] []
  level=DEBUG message=seriko: loop 停止（面の切り替えで捨てた） scope="0" slot=Shell animation_id=5
  level=DEBUG message=seriko: loop 停止（面の切り替えで捨てた） scope="0" slot=Shell animation_id=10
  level=DEBUG message=seriko: loop 停止（面の切り替えで捨てた） scope="0" slot=Shell animation_id=40
1000: 0 hover -
  Show 0 1 [10, 20] []"#,
        "{got}"
    );
}

/// 同梱の検体 emo2: 既定の組を着て出た面 1000 で、`mustselect` の目・そうでないまばたき（`bind+random`）と
/// 髪飾りを替え、相方は別名で面を出す。
#[test]
fn emo2_dresses_the_same_numbers() {
    let surfaces = std::fs::read_to_string(
        crate::sample_test_support::emo2_root().join("shell/master/surfaces.txt"),
    )
    .expect("emo2 の surfaces.txt を読める");
    let got = transcript(
        &mut ActorRig::from_shell(&surfaces, &emo2_groups()),
        &[
            (0, Surface("0", "1000")),
            (0, Surface("1", "静観")),
            (0, Surface("0", "静観")),
            (100, Bind("0", &["目", "笑顔", "1"])),
            (100, Bind("0", &["目", "笑顔", "0"])),
            (100, Bind("0", &["髪飾り", "ボンボン", "1"])),
            (100, Bind("0", &["髪飾り", "ボンボン", ""])),
            (100, Bind("0", &["まばたき", "通常", "1"])),
            (1000, Tick),
            (1050, Tick),
            (1060, Bind("0", &["まばたき", "ジトー", "1"])),
            (2000, Tick),
            (2050, Bind("0", &["まばたき", "ジトー", "0"])),
            (2060, Surface("0", "-1")),
            (2070, Surface("0", "1000")),
        ],
    );
    assert_eq!(
        got,
        r#"0: 0 s[1000]
  Show 0 1000 [1100, 1207, 1302, 1500, 1800] []
0: 1 s[静観]
  Show 1 2106 [] []
0: 0 s[静観]
  level=ERROR message=seriko: surface を解決できず読み飛ばす（未知 alias／範囲外など） key=静観 scope=0
100: 0 bind,目,笑顔,1
  Show 0 1000 [1100, 1207, 1303, 1500, 1800] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=目 part=笑顔 id=1303 on=true
100: 0 bind,目,笑顔,0
  level=WARN message=seriko: mustselect カテゴリの脱衣指示を無視（正典・解除不可・bindopt 3.2） name="bind" scope=0 category=目 part=笑顔 id=1303 on=false
100: 0 bind,髪飾り,ボンボン,1
  Show 0 1000 [1100, 1207, 1303, 1500, 1801] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=髪飾り part=ボンボン id=1801 on=true
100: 0 bind,髪飾り,ボンボン,
  Show 0 1000 [1100, 1207, 1303, 1500] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=髪飾り part=ボンボン id=1801 on=false
100: 0 bind,まばたき,通常,1
  Show 0 1000 [1100, 1207, 1303, 1400, 1500] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=まばたき part=通常 id=1400 on=true
1000: tick
1050: tick
1060: 0 bind,まばたき,ジトー,1
  Show 0 1000 [1100, 1207, 1303, 1402, 1500] []
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=まばたき part=ジトー id=1402 on=true
2000: tick
  Show 0 1000 [1100, 1207, 1303, 1402, 1500] [1402:1412]
  level=INFO message=seriko: loop 抽選発火（再生開始・先頭コマから） scope="0" slot=Shell animation_id=1402 k=4
2050: 0 bind,まばたき,ジトー,0
  Show 0 1000 [1100, 1207, 1303, 1500] []
  level=INFO message=seriko: bind から外れた ID の保持コマを除去 scope=0 id=1402
  level=INFO message=seriko: bind 適用 name="bind" scope=0 category=まばたき part=ジトー id=1402 on=false
  level=INFO message=seriko: loop bind から外れた ID の再生を停止（保持コマ除去・bindopt 7.3） scope="0" slot=Shell animation_id=1402
2060: 0 s[-1]
  Hide { scope: ActorKey("0") }
2070: 0 s[1000]
  Show 0 1000 [1100, 1207, 1303, 1500] []"#,
        "{got}"
    );
}
