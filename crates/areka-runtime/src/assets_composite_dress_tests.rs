//! 借りたサーフェスに足した自前の着せ替え: 本物のシェルのフォルダから読み、seriko を通し、描いた画素で見る。

use areka_emo_present::OffscreenRenderer;
use areka_seriko::{
    DressItem, ScopeStates, SerikoReplace, ShellSurfaceFallback, SkinFacts, SurfaceTarget,
    dress_list,
};

use super::*;

/// 色と、画素の列に書く字。`.` は顔の地。
const PAINTS: [(&str, [u8; 3], char); 7] = [
    ("face", [128, 128, 128], '.'),
    ("arm", [0, 255, 0], 'A'),
    ("tail", [255, 255, 0], 'T'),
    ("hat", [255, 0, 0], 'H'),
    ("ribbon", [0, 0, 255], 'R'),
    ("cap", [0, 255, 255], 'C'),
    ("blue", [255, 0, 255], 'B'),
];

/// 借りる行。どの側からも相手の番号をそのまま呼べる。
const BORROW: &str = "surface.alias\n{\na/*,[a:*]\nb/*,[b:*]\n}\n\
    sakura.surface.alias\n{\n0,[a:0]\n}\nkero.surface.alias\n{\n10,[a:0]\n}\n";

/// 自前の小物。500 は自前の絵と相手の絵を並べた帽子、501 は青い帽子。
const PARTS: &str = "surface500\n{\nelement0,overlay,hat.png,0,0\nelement1,overlay,a:ribbon.png,10,0\n}\n\
    surface501\n{\nelement0,overlay,blue.png,0,0\n}\n";

fn lit(id: u32, interval: &str, part: u32, x: u32) -> String {
    format!("animation{id}.interval,{interval}\nanimation{id}.pattern0,overlay,{part},0,{x},0\n")
}

/// 赤い帽子（900・左から 3 と 4 枠目）と青い帽子（901・6 枠目）を足す行。
fn hats() -> String {
    let rows = lit(900, "bind", 500, 20) + &lit(901, "bind", 501, 50);
    format!("surface.append,a:0-9,b:0\n{{\n{rows}}}\n")
}

/// 両側の帽子の名前。`rows` は両側へ足す行（`@` が側）。
fn names(rows: &str) -> String {
    let both = "@.bindgroup900.name,帽子,赤\n@.bindgroup901.name,帽子,青\n";
    ["sakura", "kero"]
        .map(|side| format!("{both}{rows}").replace('@', side))
        .concat()
}

/// 相手 `a` は、どの面にも腕（10・1 枠目）を、3 番と 10 番には尻尾（900・2 枠目）を持つ。相手 `b` は帽子の赤
/// （20・5 枠目）を持つ。
struct Stage {
    fixture: Fixture,
    assets: BootAssets,
}

fn stage(rows: &str, descript: &str) -> Stage {
    let fixture = fixture("");
    let own = format!("{BORROW}{PARTS}{rows}");
    write_shell(&fixture.ghost(), "own", &own, descript);

    let face =
        |id: u32, rows: &str| format!("surface{id}\n{{\nelement0,overlay,face.png,0,0\n{rows}}}\n");
    let arm = lit(10, "bind", 100, 0);
    let tail = lit(900, "bind", 101, 10);
    let a = [0, 1, 9].map(|id| face(id, &arm)).concat()
        + &[3, 10].map(|id| face(id, &(arm.clone() + &tail))).concat()
        + &surface(100, "arm")
        + &surface(101, "tail");
    let table = "sakura.bindgroup10.name,腕,上げ\nsakura.bindgroup900.name,尻尾,長い\n";
    write_shell(&fixture.ghost(), "a", &a, table);
    let b = face(0, &lit(20, "bind", 100, 40)) + &surface(100, "cap");
    let table = "sakura.bindgroup20.name,帽子,赤\n";
    write_shell(&fixture.ghost(), "b", &b, table);

    for folder in ["own", "a", "b"] {
        for (name, [r, g, b], _) in PAINTS {
            let width = if name == "face" { 60 } else { 10 };
            let path = fixture.ghost().join("shell").join(folder);
            image::RgbaImage::from_pixel(width, 10, image::Rgba([r, g, b, 255]))
                .save(path.join(format!("{name}.png")))
                .unwrap();
        }
    }
    let (assets, _) = fixture.boot(&[0, 1]);
    Stage { fixture, assets }
}

fn bind(scope: &str, tokens: &[&str]) -> TalkCue {
    carrier_cue(scope, "bind", tokens)
}

/// seriko へ流す物 1 つ。
enum Step {
    Cue(TalkCue),
    /// この時刻（ms）まで刻む。
    Tick(i64),
    /// スコープのこの当たり判定の名前に乗る（`None` は離れる）。
    Hover(u32, Option<&'static str>, i64),
    /// 同じシェルへ差し替える（`\![reload,shell]`）。
    Reload,
}

use Step::{Cue, Hover, Reload, Tick};

impl Stage {
    /// 描いた面を 10 画素の枠ごとの字で書く。
    fn look(&self, id: u32, binds: &BindSet, pattern: &areka_emo_compose::PatternState) -> String {
        let shell = &self.assets.shells[0];
        let picture = OffscreenRenderer::warp()
            .expect("WARP の描き手")
            .render(&shell.emo_world, &shell.atlas, id, binds, pattern)
            .expect("描ける");
        (0..6)
            .map(|slot| {
                let at = (5 * picture.stride() + (slot * 10 + 5) * 4) as usize;
                let [b, g, r] = picture.bytes()[at..at + 3].try_into().unwrap();
                let paint = PAINTS.iter().find(|(_, rgb, _)| *rgb == [r, g, b]);
                paint
                    .unwrap_or_else(|| panic!("知らない色: {:?}", [r, g, b]))
                    .2
            })
            .collect()
    }

    /// 本物の表を持つ seriko に `steps` を順に流し、`Show` と差し替えた姿を（スコープ, 見え方）で返す。
    fn play(&self, steps: Vec<Step>) -> Vec<(String, String)> {
        let assets = &self.assets;
        let resolver = || SurfaceResolver::from_keys(assets.boxes.aliases.clone());
        let config = SerikoLoopConfig {
            shell_table: assets.loop_tables.shell.clone(),
            text_routing: assets.boxes.text_routing(),
            ..SerikoLoopConfig::disabled()
        };
        let out = MockSurfaceOutput::new();
        let records = out.records();
        let (mut sink, handle) = spawn_seriko(
            resolver(),
            assets.static_binds.clone(),
            assets.bind_resolver.clone(),
            config,
            out,
        );
        for step in steps {
            match step {
                Cue(cue) => sink.emit(cue),
                Tick(at) => sink.send_tick(at_ms(at)),
                Hover(scope, region, at) => {
                    sink.send_hover(scope, region.map(str::to_string), at_ms(at));
                }
                Reload => {
                    let replace = SerikoReplace::Shell {
                        epoch: 1,
                        at: at_ms(0),
                        resolver: resolver(),
                        static_binds: assets.static_binds.clone(),
                        bind_resolver: assets.bind_resolver.clone(),
                        shell_table: assets.loop_tables.shell.clone(),
                        fallback: ShellSurfaceFallback {
                            surface_ids: assets.shells[0].emo_world.surface_ids().collect(),
                            ..Default::default()
                        },
                        text_routing: assets.boxes.text_routing(),
                        naming_defaults: assets.naming_defaults.clone(),
                        keep: ["0", "1"].map(ActorKey::from).into(),
                    };
                    let facts =
                        SkinFacts::new(Default::default(), Default::default(), Default::default());
                    assert!(sink.send_replace(replace, facts));
                }
            }
        }
        sink.close().expect("Close を送れる");
        handle.join().expect("Close で正常終了する");
        let mut looks = Vec::new();
        for command in records.lock().unwrap().iter() {
            match command {
                DisplayCommand::Show {
                    scope,
                    surface_id,
                    binds,
                    pattern,
                } => looks.push((scope.to_string(), self.look(*surface_id, binds, pattern))),
                DisplayCommand::Rebased { shows, .. } => {
                    looks.extend(shows.iter().filter_map(|show| {
                        let look = self.look(show.surface_id?, &show.binds, &Default::default());
                        Some((show.scope.to_string(), look))
                    }));
                }
                _ => {}
            }
        }
        looks
    }

    /// `binds` を流してからスコープに `face` を出したときの、最後の見え方。
    fn wearing(&self, scope: &str, face: &str, binds: &[[&str; 3]]) -> String {
        let mut steps: Vec<_> = binds.iter().map(|b| Cue(bind(scope, b))).collect();
        steps.push(Cue(emote(scope, face)));
        let (shown, look) = self.play(steps).pop().expect("面を出す");
        assert_eq!(shown, scope);
        look
    }

    /// スコープに `face` を出したときの、着せ替えの一覧。
    fn listed(&self, scope: &str, face: &str) -> Vec<String> {
        let actor = ActorKey::from(scope);
        let resolver = SurfaceResolver::from_keys(self.assets.boxes.aliases.clone());
        let mut states = ScopeStates::new(self.assets.static_binds.clone());
        let SurfaceKeyOutcome::Show(id) = resolve_for_text(
            &resolver,
            &self.assets.boxes.surface_ids,
            &actor,
            SurfaceRef::Key(face),
        ) else {
            panic!("{face} が在る")
        };
        states.apply(&actor, SurfaceTarget::Show(id));
        let items = dress_list(&self.assets.bind_resolver, &states, &actor);
        let row = |item: DressItem| {
            let worn = if item.worn { "+" } else { "" };
            format!("{}/{}{worn}", item.category, item.part)
        };
        items.into_iter().map(row).collect()
    }
}

const RED: [&str; 3] = ["帽子", "赤", "1"];
const OFF: [&str; 3] = ["帽子", "赤", "0"];
const BLUE: [&str; 3] = ["帽子", "青", "1"];
const TAIL: [&str; 3] = ["尻尾", "長い", "1"];
const ARM: [&str; 3] = ["腕", "上げ", "1"];

/// 自前の帽子は、足した面の全部に自前の絵と相手の絵で出る。同じ番号の相手の尻尾は、足していない面でも、番号が
/// 重なって相手が残った面でも点かない。尻尾を着けても帽子は出ない。どちらのスコープでも同じ。
#[test]
fn an_own_hat_shows_on_every_lent_surface_and_never_lights_the_same_number_of_the_lender() {
    let stage = stage(&hats(), &names(""));
    let table = [
        // （面, 何も着けない, 帽子, 尻尾, 腕と帽子）
        ("a/0", "......", "..HR..", "......", "A.HR.."),
        ("a/1", "......", "..HR..", "......", "A.HR.."),
        ("a/9", "......", "..HR..", "......", "A.HR.."),
        ("a/3", "......", "......", ".T....", "A....."),
        ("a/10", "......", "......", ".T....", "A....."),
    ];
    for scope in ["0", "1"] {
        for (face, bare, hat, tail, both) in table {
            let at = format!("{scope} {face}");
            assert_eq!(stage.wearing(scope, face, &[]), bare, "{at}");
            assert_eq!(stage.wearing(scope, face, &[RED]), hat, "{at}");
            assert_eq!(stage.wearing(scope, face, &[TAIL]), tail, "{at}");
            assert_eq!(stage.wearing(scope, face, &[ARM, RED]), both, "{at}");
        }
    }
}

/// 置き換えた面に書いた帽子も、帽子を足した面を部品に置いた自前の面でも、自前の着せ替えで出る。
#[test]
fn an_own_hat_shows_on_a_replaced_surface_and_inside_an_own_surface() {
    let hat = lit(900, "bind", 500, 20);
    let rows = format!(
        "surface,a:3\n{{\nelement0,overlay,face.png,0,0\n{hat}}}\n\
         surface.append,a:1\n{{\n{hat}}}\nsurface600\n{{\nelement0,overlay,a:1,0,0\n}}\n"
    );
    let stage = stage(&rows, &names(""));
    for scope in ["0", "1"] {
        assert_eq!(stage.wearing(scope, "a/3", &[ARM, TAIL, RED]), "..HR..");
        assert_eq!(stage.wearing(scope, "a/3", &[TAIL]), "......");
        assert_eq!(stage.wearing(scope, "600", &[ARM, RED]), "A.HR..");
        assert_eq!(stage.wearing(scope, "600", &[]), "......");
    }
}

/// 同じ名前が相手にも在れば、1 つの操作で両方が着き、両方が外れる。面を出した後の操作でも 1 度に出る。
#[test]
fn one_operation_moves_the_own_part_and_the_part_of_the_lender() {
    let stage = stage(&hats(), &names(""));
    let steps = vec![
        Cue(emote("0", "b/0")),
        Cue(bind("0", &RED)),
        Cue(bind("0", &OFF)),
        Cue(bind("0", &["帽子", "赤"])),
        Cue(bind("0", &BLUE)),
    ];
    let looks: Vec<_> = (stage.play(steps).into_iter())
        .map(|(_, look)| look)
        .collect();
    assert_eq!(looks, ["......", "..HRC.", "......", "..HRC.", ".....B"]);
}

/// 自前の着せ替えは、書いた側のスコープでだけ着けられる。相手の着せ替えはどちらでも着けられる。
#[test]
fn a_hat_written_for_one_side_is_worn_by_that_side_only() {
    for (side, scope, other) in [("sakura", "0", "1"), ("kero", "1", "0")] {
        let table = format!("{side}.bindgroup900.name,帽子,赤\n");
        let stage = stage(&hats(), &table);
        assert_eq!(stage.wearing(scope, "a/1", &[ARM, RED]), "A.HR..", "{side}");
        assert_eq!(stage.wearing(other, "a/1", &[ARM, RED]), "A.....", "{side}");
        // 相手 `b` にも在る名前なので操作は通り、相手の分だけが着く。
        assert_eq!(stage.wearing(other, "b/0", &[RED]), "....C.", "{side}");
        assert_eq!(stage.listed(scope, "a/1").last().unwrap(), "帽子/赤");
        assert_eq!(stage.listed(other, "a/1"), ["腕/上げ", "尻尾/長い"]);
    }
}

/// 一覧は、借りた面でも自前の面でも、自前の着せ替えを含む。相手と同じ名前は 1 件になる。
#[test]
fn the_list_holds_the_own_hat_and_the_parts_of_the_shown_lender_once() {
    let stage = stage(&hats(), &names("@.bindgroup900.default,1\n"));
    for scope in ["0", "1"] {
        let own = ["帽子/赤+", "帽子/青"];
        assert_eq!(
            stage.listed(scope, "a/1"),
            ["腕/上げ", "尻尾/長い", own[0], own[1]]
        );
        assert_eq!(stage.listed(scope, "b/0"), own);
        assert_eq!(stage.listed(scope, "500"), own);
    }
}

/// 初めから着る帽子は起動から出て、相手の同じ名前にも効く。シェルを読み直すと、外した帽子が既定へ戻る。
#[test]
fn a_default_hat_is_on_at_boot_and_back_after_a_shell_reload() {
    let stage = stage(&hats(), &names("@.bindgroup900.default,1\n"));
    for scope in ["0", "1"] {
        assert_eq!(stage.wearing(scope, "a/1", &[]), "..HR..");
        assert_eq!(stage.wearing(scope, "b/0", &[]), "..HRC.");
        let steps = vec![
            Cue(emote(scope, "a/1")),
            Cue(bind(scope, &OFF)),
            Cue(bind(scope, &BLUE)),
            Reload,
        ];
        let looks: Vec<_> = (stage.play(steps).into_iter())
            .filter(|(shown, _)| shown == scope)
            .map(|(_, look)| look)
            .collect();
        assert_eq!(looks, ["..HR..", "......", ".....B", "..HR.."]);
    }
}

/// 自前のカテゴリの選び方が、借りた面の上でも効く。
#[test]
fn the_choice_policy_of_the_own_category_holds_on_lent_surfaces() {
    for (option, both, bare) in [
        ("", ".....B", "......"),
        ("mustselect", ".....B", "..HR.."),
        ("multiple", "..HR.B", "......"),
    ] {
        let row = match option {
            "" => String::new(),
            _ => format!("@.bindoption0.group,帽子,{option}\n"),
        };
        let stage = stage(&hats(), &names(&row));
        for scope in ["0", "1"] {
            assert_eq!(stage.wearing(scope, "a/1", &[RED, BLUE]), both, "{option}");
            assert_eq!(stage.wearing(scope, "a/1", &[RED, OFF]), bare, "{option}");
        }
    }
}

/// 着けている間だけ動く自前のアニメーションは借りた面で動き、外すとコマが消える。働きのコマが指す番号は、
/// その面に在る番号で、相手の番号も自前の番号も呼べる。
#[test]
fn an_own_moving_hat_runs_on_a_lent_surface_and_calls_numbers_of_that_surface() {
    let moving = |id: u32, interval: &str| {
        lit(id, interval, 501, 50)
            + &format!(
                "animation{id}.pattern1,overlay,500,100,20,0\nanimation{id}.pattern2,overlay,501,100,50,0\n"
            )
    };
    // 900 は動く帽子、901 は自前の 902 と相手の 11 を呼ぶ。
    let calls = "animation901.interval,bind+runonce\nanimation901.pattern0,start,902\n\
                 animation901.pattern1,start,11,0\n";
    for interval in ["bind+runonce", "bind+always"] {
        let rows = moving(900, interval) + calls + &lit(902, "never", 501, 50);
        let rows = format!("surface.append,a:0-9\n{{\n{rows}}}\n");
        let mut stage = stage(&rows, &names(""));
        let a = "surface0\n{\nelement0,overlay,face.png,0,0\n}\n\
                 surface1\n{\nelement0,overlay,face.png,0,0\n"
            .to_owned()
            + &lit(11, "never", 101, 10)
            + "}\n"
            + &surface(101, "tail");
        let table = "sakura.bindgroup11.name,尻尾,長い\n";
        write_shell(&stage.fixture.ghost(), "a", &a, table);
        stage.assets = stage.fixture.boot(&[0, 1]).0;

        for scope in ["0", "1"] {
            // 着けてから 210ms まで刻み、外してもう 1 度刻む。
            let looks = |tokens: &[&str]| -> Vec<String> {
                let mut steps = vec![Cue(emote(scope, "a/1")), Cue(bind(scope, tokens))];
                steps.extend([0, 50, 110, 210].map(Tick));
                steps.push(Cue(bind(scope, &OFF)));
                steps.push(Tick(310));
                stage.play(steps).into_iter().map(|(_, l)| l).collect()
            };
            let bare = "......";
            assert_eq!(looks(&TAIL), [bare; 2], "{interval}");
            let ran = [bare, ".....B", "..HR..", ".....B", bare];
            assert_eq!(looks(&RED), ran, "{interval}");
            assert_eq!(looks(&BLUE), [bare, ".T...B"], "{interval}");
        }
    }
}

/// 相手の当たり判定に乗っている間だけ着る自前の帽子は、借りた面で出て、離れると消える。台本で着けた帽子は
/// 離れても残る。同じ番号の相手の尻尾は、乗っても点かない。
#[test]
fn an_own_hat_worn_by_hovering_shows_on_lent_surfaces_only_while_hovering() {
    let stage = stage(&hats(), &names("@.bindgroup900.hover,頭\n"));
    for (at, scope) in [(0, "0"), (1, "1")] {
        let looks = |face: &str, worn: &[&[&str]]| -> Vec<String> {
            let mut steps: Vec<_> = worn.iter().map(|b| Cue(bind(scope, b))).collect();
            steps.push(Cue(emote(scope, face)));
            steps.extend([Some("足"), Some("頭"), None].map(|region| Hover(at, region, 100)));
            stage.play(steps).into_iter().map(|(_, l)| l).collect()
        };
        let (bare, hat) = ("......", "..HR..");
        for face in ["a/0", "a/1", "a/9"] {
            assert_eq!(looks(face, &[]), [bare, hat, bare], "{scope} {face}");
        }
        assert_eq!(looks("a/1", &[&BLUE]), [".....B", "..HR.B", ".....B"]);
        assert_eq!(looks("a/1", &[&RED]), [hat]);
        let lit = looks("a/3", &[]);
        assert!(lit.iter().all(|look| look == bare), "{scope} {lit:?}");
    }
}
