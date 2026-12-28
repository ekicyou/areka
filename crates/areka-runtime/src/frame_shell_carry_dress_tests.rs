//! 合成シェルの着せ替えを、本物の読みと装着の相でゴーストの読み直しに通す: 借り口ごとの集合と名前の控えが戻ること、
//! 無くなった物だけが落ちること、初めの `Show` が着せ替えた姿であること。

use std::sync::Arc;

use areka_emo_compose::{BindSet, Lenders};
use areka_parsers::shell::LenderId;
use areka_placement::seat::SeatMapForTest as _;
use areka_seriko::DisplayCommand;
use dola::cue::test_support::carrier_cue;
use dola::cue::{CueSink, TalkCue};
use log_capture_kit::{CapturedEvent, capture};

use super::shell_carry_composite_tests::{attach, emote, present};
use super::*;
use crate::assets::composite_tests::{Fixture, alias, fixture, surface, write_shell};
use crate::shell_carry::{ShellCarry, capture_for_reload};

/// 自前の着せ替え。小物は複数着けられず、鈴を初めから着る。
const OWN: &str = "sakura.bindgroup10.name,小物,鈴\nsakura.bindgroup10.default,1\n\
    sakura.bindgroup11.name,小物,傘\n";

/// 服は複数着けられ、Y を初めから着る。革の靴も初めから履く。
const A: &str = "sakura.bindgroup10.name,服,X\nsakura.bindgroup11.name,服,Y\n\
    sakura.bindgroup11.default,1\nsakura.bindgroup12.name,服,Z\n\
    sakura.bindoption0.group,服,multiple\n\
    sakura.bindgroup20.name,靴,革\nsakura.bindgroup20.default,1\n";

/// 服の名前は [`A`] と同じで、複数は着けられない。帽子はこちらにだけ在る。
const B: &str = "sakura.bindgroup10.name,服,X\nsakura.bindgroup11.name,服,Y\n\
    sakura.bindgroup11.default,1\nsakura.bindgroup12.name,服,Z\n\
    sakura.bindgroup30.name,帽子,麦わら\n";

/// 名前を書く着せ替えの番号。
const NUMBERS: [u32; 7] = [9, 10, 11, 12, 20, 30, 31];

/// 相手 `folder` の着せ替えを `descript` に書き換える。
fn write_lender(fixture: &Fixture, folder: &str, descript: &str) {
    let faces = surface(0, "p20") + &surface(5, "p50");
    write_shell(&fixture.ghost(), folder, &faces, descript);
}

/// 笑が `a`・怒が `b` のサーフェスになる合成シェル。
fn dressed() -> Fixture {
    let faces = "笑,[a:5]\n怒,[b:5]";
    let own = alias("sakura", &format!("0,[a:0]\n{faces}")) + &alias("kero", faces);
    let fixture = fixture(&own);
    write_shell(&fixture.ghost(), "own", &own, OWN);
    write_lender(&fixture, "a", A);
    write_lender(&fixture, "b", B);
    fixture
}

fn bind(scope: &str, tokens: &[&str]) -> TalkCue {
    carrier_cue(scope, "bind", tokens)
}

/// 着ている物を `相手のフォルダ:着せ替えの番号` の並びで書く（自前は `own`）。
fn worn(lenders: &Lenders, binds: &BindSet) -> String {
    let mut out: Vec<String> = Vec::new();
    for lender in (0..).map(LenderId) {
        let folder = match (lender.0, lenders.facts(lender)) {
            (0, _) => "own".to_owned(),
            (_, Some(facts)) => {
                let folder = facts.key.lender.0.rsplit(['/', '\\']).next();
                folder.expect("末尾").to_lowercase()
            }
            (_, None) => break,
        };
        let on = |id: &u32| (lenders.gate_of(lender, *id)).is_some_and(|gate| binds.contains(gate));
        out.extend((NUMBERS.iter().copied().filter(on)).map(|id| format!("{folder}:{id}")));
    }
    assert_eq!(out.len(), binds.ids().len(), "名前の無い鍵: {binds:?}");
    out.join(" ")
}

struct Reloaded {
    /// 読み直しの前の、スコープ 0・1・2 の着ている物（2 は窓が無い）。
    before: [String; 3],
    /// 読み直した後の、スコープ 0・1・2 の着ている物。
    after: [String; 3],
    /// 読み直した後に出た（スコープ, 着ている物）。
    shows: Vec<(String, String)>,
    /// 装着の間の記録。
    events: Vec<CapturedEvent>,
}

/// 起こしてから降ろすまでの 1 回分。
struct Session {
    worn: [String; 3],
    /// スコープ 1 の最後の面の（借り口, 相手での番号）。
    last_of_kero: Option<(LenderId, u32)>,
    shows: Vec<(String, String)>,
    events: Vec<CapturedEvent>,
    carry: ShellCarry,
}

/// `carry` つきで起こし、`cues` を流し、次の読み直しの控えを取って降ろす。
fn session(fixture: &Fixture, carry: Option<ShellCarry>, cues: Vec<TalkCue>) -> Session {
    let ((_gpu, mut world, mut wiring, mut seated), events) = capture(|| attach(fixture, carry));
    for cue in cues {
        seated.sink.emit(cue);
    }
    seated.sink.close().expect("seriko の受け口が在る");
    seated.actor.join().expect("seriko が止まる");
    present(&mut world, &mut wiring, &seated.records);
    let lenders = Arc::clone(wiring.static_binds.lenders());
    let worn_by = [0, 1, 2].map(|scope: u32| {
        let key = ActorKey::from(scope.to_string());
        let binds = seated.sink.worn_binds(scope);
        let binds = binds.unwrap_or_else(|| wiring.static_binds.for_scope(&key).clone());
        worn(&lenders, &binds)
    });
    let shows = (seated.records.lock().unwrap().iter())
        .filter_map(|command| match command {
            DisplayCommand::Show { scope, binds, .. } => {
                Some((scope.to_string(), worn(&lenders, binds)))
            }
            _ => None,
        })
        .collect();
    world.put_first_seat_map(wiring);
    let carry = capture_for_reload(&world, Some(GhostSeatId::FIRST), true);
    Session {
        worn: worn_by,
        last_of_kero: (seated.sink.last_surface(1)).and_then(|id| lenders.lent(id)),
        shows,
        events,
        carry: carry.expect("控える"),
    }
}

/// `cues` を流してから、`edit` の後にゴーストを読み直し、`later` を流す。
fn reload(
    fixture: &Fixture,
    cues: Vec<TalkCue>,
    edit: impl FnOnce(),
    later: Vec<TalkCue>,
) -> Reloaded {
    let before = session(fixture, None, cues);
    edit();
    let after = session(fixture, Some(before.carry), later);
    Reloaded {
        before: before.worn,
        after: after.worn,
        shows: after.shows,
        events: after.events,
    }
}

/// `event` の記録の `欄=値`。
fn lines(events: &[CapturedEvent], event: &str, fields: &[&str]) -> Vec<String> {
    (events.iter())
        .filter(|e| e.field_str("event") == Some(event))
        .map(|e| {
            let field = |name: &&str| e.field(name).unwrap_or("-").to_owned();
            let row: Vec<String> = fields.iter().map(field).collect();
            row.join(" ")
        })
        .collect()
}

fn no_errors(events: &[CapturedEvent]) {
    let errors: Vec<_> = (events.iter())
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

/// 笑を出し、服の X と Z を順に着け、靴を脱ぎ、自前の傘を着ける。
fn dressing() -> Vec<TalkCue> {
    vec![
        emote(0, "笑"),
        bind("0", &["服", "X", "1"]),
        bind("0", &["服", "Z", "1"]),
        bind("0", &["靴", "革", "0"]),
        bind("0", &["小物", "傘", "1"]),
    ]
}

/// 着けた物・脱いだ既定・カテゴリの設定の違う借り口の差が全部そのまま戻り、初めの 1 件の `Show` から着せ替えた姿になる。
#[test]
fn a_ghost_reload_restores_every_lender_before_the_first_show() {
    let fixture = dressed();
    let reloaded = reload(&fixture, dressing(), || {}, Vec::new());
    let dressed = "own:11 a:10 a:11 a:12 b:12".to_owned();
    assert_eq!(reloaded.before[0], dressed, "前提");
    assert_eq!(reloaded.after, reloaded.before);
    assert_eq!(reloaded.shows, [("0".to_owned(), dressed)]);
    no_errors(&reloaded.events);
    let dropped = lines(&reloaded.events, "reload_shell_bind_dropped", &["part"]);
    assert_eq!(dropped, [""; 0]);
}

/// 隠れているスコープの着せ替えも戻り、何も出さない。次に出したときに着せ替えた姿になる。
#[test]
fn a_hidden_scope_comes_back_dressed_without_a_show() {
    let fixture = dressed();
    let mut cues = vec![emote(1, "怒"), emote(1, "-1")];
    cues.push(bind("1", &["帽子", "麦わら", "1"]));
    cues.push(bind("1", &["服", "Y", "0"]));
    let hidden = reload(&fixture, cues.clone(), || {}, Vec::new());
    assert_eq!(hidden.before[1], "a:20 b:30", "前提");
    assert_eq!(hidden.after, hidden.before);
    assert_eq!(hidden.shows, []);

    let shown = reload(&fixture, cues, || {}, vec![emote(1, "怒")]);
    assert_eq!(shown.shows, [("1".to_owned(), "a:20 b:30".to_owned())]);
}

/// 一度も面を出していないスコープと、窓の無いスコープの着せ替えと控え（着せ替えを変えなかった操作の控えだけの
/// スコープも）は、何も出さずに続けて 2 回の読み直しを越える。
#[test]
fn a_dress_put_on_before_any_surface_survives_two_reloads() {
    let fixture = dressed();
    let mut cues = vec![bind("1", &["靴", "革", "1"])];
    for scope in ["0", "2"] {
        cues.push(bind(scope, &["帽子", "麦わら", "1"]));
        cues.push(bind(scope, &["服", "Y", "0"]));
    }
    let first = session(&fixture, None, cues);
    let dressed = ["own:10 a:20 b:30", "a:11 a:20 b:11", "a:20 b:30"].map(str::to_owned);
    assert_eq!(first.worn, dressed, "前提");
    assert_eq!(first.shows, [], "前提: 面を出していない");

    let second = session(&fixture, Some(first.carry), Vec::new());
    assert_eq!((second.worn, second.shows), (dressed, Vec::new()));
    no_errors(&second.events);

    let toggles = vec![
        bind("0", &["帽子", "麦わら"]),
        bind("1", &["靴", "革"]),
        bind("2", &["帽子", "麦わら"]),
    ];
    let third = session(&fixture, Some(second.carry), toggles);
    let flipped = ["own:10 a:20", "a:11 b:11", "a:20"].map(str::to_owned);
    assert_eq!(third.worn, flipped, "控えの反対になる");
    assert_eq!(third.shows, []);
}

/// 隠れているスコープの着せ替え・控え・最後の面は、出さないまま続けて 2 回読み直しても残る。
#[test]
fn a_hidden_dress_survives_two_reloads() {
    let fixture = dressed();
    let cues = vec![
        emote(1, "怒"),
        emote(1, "-1"),
        bind("1", &["帽子", "麦わら", "1"]),
        bind("1", &["服", "Y", "0"]),
        // 自前にも怒の相手にも無い名前なので、控えだけが着脱を決める。
        bind("1", &["靴", "革", "1"]),
    ];
    let first = session(&fixture, None, cues);
    assert_eq!(first.worn[1], "a:20 b:30", "前提");
    let face = Some((LenderId(2), 5));
    assert_eq!(first.last_of_kero, face, "前提");

    let second = session(&fixture, Some(first.carry), Vec::new());
    assert_eq!(
        (second.worn[1].as_str(), second.last_of_kero),
        ("a:20 b:30", face)
    );
    let toggle = vec![bind("1", &["靴", "革"])];
    let third = session(&fixture, Some(second.carry), toggle);
    assert_eq!((third.worn[1].as_str(), third.last_of_kero), ("b:30", face));
    assert_eq!((second.shows, third.shows), (Vec::new(), Vec::new()));
}

/// 同じフォルダの 2 つの側と、直にも相手を通しても借りた同じシェルの着せ替えは、それぞれの借り口へ戻る。
#[test]
fn both_sides_of_one_folder_and_an_indirect_lender_come_back() {
    let own = alias(
        "sakura",
        "0,[a:0]\n笑,[a:sakura.5]\n怒,[a:kero.5]\n哀,[b:5]\nほか/*,[a:sakura.*]",
    );
    let fixture = fixture(&own);
    let kero = "kero.bindgroup30.name,服,X\nkero.bindgroup31.name,服,Z\n";
    let faces = surface(0, "p20") + &surface(5, "p50") + &alias("sakura", "7,[b:5]");
    write_shell(&fixture.ghost(), "a", &faces, &format!("{A}{kero}"));
    write_lender(&fixture, "b", B);
    let cues = vec![
        emote(0, "笑"),
        bind("0", &["服", "X", "1"]),
        bind("0", &["服", "Z", "1"]),
        bind("0", &["靴", "革", "0"]),
    ];
    let reloaded = reload(&fixture, cues, || {}, Vec::new());
    let dressed = "a:10 a:11 a:12 a:31 b:12 b:10 b:11 b:12";
    assert_eq!(reloaded.before[0], dressed, "前提");
    assert_eq!(reloaded.after[0], dressed);
    assert_eq!(reloaded.shows, [("0".to_owned(), dressed.to_owned())]);
}

/// 着脱を書かない形は、読み直しの前の控えの反対になる（今の面にも自前にも無い名前・今の姿を変えなかった操作も）。
#[test]
fn a_stateless_toggle_after_the_reload_flips_the_noted_operation() {
    let fixture = dressed();
    for (before, on) in [(Some("1"), false), (Some("0"), true), (None, true)] {
        let mut cues = vec![emote(0, "笑")];
        cues.extend(before.map(|on| bind("0", &["帽子", "麦わら", on])));
        let reloaded = reload(&fixture, cues, || {}, vec![bind("0", &["帽子", "麦わら"])]);
        let worn = reloaded.after[0].contains("b:30");
        assert_eq!(worn, on, "{before:?}: {:?}", reloaded.after);
    }
}

/// 相手の着せ替えが増えて鍵が替わっても、同じ借り口の同じ名前へ戻る。増えた既定は効く。
#[test]
fn reassigned_keys_are_followed_by_lender_and_name() {
    let fixture = dressed();
    let keys = |fixture: &Fixture| {
        let (assets, _) = fixture.boot(&[0]);
        let lenders = assets.static_binds.lenders();
        [1, 2].map(|lender| lenders.gate_of(LenderId(lender), 12))
    };
    let old = keys(&fixture);
    let grown = format!("sakura.bindgroup9.name,髪,紐\nsakura.bindgroup9.default,1\n{A}");
    let edit = || write_lender(&fixture, "a", &grown);
    let reloaded = reload(&fixture, dressing(), edit, Vec::new());
    let new = keys(&fixture);
    assert!(new[0] != old[0] && new[1] != old[1], "前提: 鍵が替わる");
    assert_eq!(reloaded.after[0], "own:11 a:9 a:10 a:11 a:12 b:12");
}

/// 無くなった名前と借り口の分だけを `warn!` に残して落とし、残りは戻す。
#[test]
fn only_missing_names_and_lenders_are_dropped() {
    let fixture = dressed();
    let edit = || write_lender(&fixture, "a", &A.replace("服,Z", "服,W"));
    let reloaded = reload(&fixture, dressing(), edit, Vec::new());
    assert_eq!(reloaded.after[0], "own:11 a:10 a:11 b:12");
    let fields = ["category", "part", "on"];
    let dropped = |r: &Reloaded| lines(&r.events, "reload_shell_bind_dropped", &fields);
    assert_eq!(dropped(&reloaded), ["服 Z true"]);
    no_errors(&reloaded.events);

    let fixture = dressed();
    let gone = || std::fs::remove_dir_all(fixture.ghost().join("shell").join("b")).unwrap();
    let reloaded = reload(&fixture, dressing(), gone, Vec::new());
    assert_eq!(reloaded.after[0], "own:11 a:10 a:11 a:12");
    assert_eq!(dropped(&reloaded), ["服 Z true", "服 Y false"]);
}

/// 着けていたパーツが新しい既定になった借り口では、既定のままにして出し直さない（同じカテゴリのほかの既定も外さない）。
#[test]
fn a_part_that_became_a_default_is_left_to_the_new_defaults() {
    let fixture = dressed();
    let both = "sakura.bindgroup12.name,服,Z\nsakura.bindgroup12.default,1\n";
    let text = B.replace("sakura.bindgroup12.name,服,Z\n", both);
    let edit = || write_lender(&fixture, "b", &text);
    let cues = vec![emote(0, "怒"), bind("0", &["服", "Z", "1"])];
    let reloaded = reload(&fixture, cues, edit, Vec::new());
    assert_eq!(reloaded.before[0], "own:10 a:11 a:12 a:20 b:12", "前提");
    assert_eq!(reloaded.after[0], "own:10 a:11 a:12 a:20 b:12");
    let restored = lines(
        &reloaded.events,
        "reload_shell_bind_restored",
        &["side", "part", "on"],
    );
    assert_eq!(restored, ["0 Z true", "0 Y false"]);
}

/// 何も借りなくなったシェルには自前の分だけが戻り、何も借りていなかったシェルの分は、同じ名前が相手に在っても
/// 自前にだけ戻る。
#[test]
fn only_the_own_dress_crosses_between_an_ordinary_and_a_composite_shell() {
    let plain = [0, 5].map(|id| surface(id, "p50")).concat();
    let own = format!("{OWN}{}", A.replace("bindgroup1", "bindgroup3"));
    let write_plain = |fixture: &Fixture, descript: &str| {
        write_shell(&fixture.ghost(), "own", &plain, descript);
    };

    let fixture = dressed();
    let reloaded = reload(
        &fixture,
        dressing(),
        || write_plain(&fixture, OWN),
        Vec::new(),
    );
    assert_eq!(reloaded.after[0], "own:11");

    let fixture = dressed();
    let composite =
        std::fs::read_to_string(fixture.ghost().join("shell/own/surfaces.txt")).unwrap();
    write_plain(&fixture, &own);
    let cues = vec![
        emote(0, "5"),
        bind("0", &["小物", "傘", "1"]),
        bind("0", &["服", "X", "1"]),
    ];
    let edit = || write_shell(&fixture.ghost(), "own", &composite, &own);
    let reloaded = reload(&fixture, cues, edit, Vec::new());
    assert_eq!(reloaded.before[0], "own:11 own:20 own:30 own:31", "前提");
    assert_eq!(
        reloaded.after[0],
        "own:11 own:20 own:30 own:31 a:11 a:20 b:11"
    );
}

/// `m` が `b` を、`b` が `c` をまとめて借り、`b` は `c` の 5 番に自分の帽子を足す。`m` は同じ名前の帽子を初めから着せる。
fn hatted(own: &str, descript: &str) -> Fixture {
    let faces = surface(0, "p20") + &surface(5, "p50");
    let bulk = |name: &str| alias("sakura", &format!("{name}/*,[{name}:*]"));
    let hat = "surface.append,c:5\n{\nanimation30.interval,bind\n\
               animation30.pattern0,overlay,0,0,0,0\n}\n";
    let fixture = fixture(own);
    let ghost = fixture.ghost();
    write_shell(&ghost, "c", &faces, "");
    write_shell(&ghost, "b", &(faces.clone() + &bulk("c") + hat), B);
    write_shell(&ghost, "m", &hat_on_m().0, hat_on_m().1);
    write_shell(&ghost, "own", own, descript);
    fixture
}

fn hat_on_m() -> (String, &'static str) {
    let faces = surface(0, "p20") + &alias("sakura", "b/*,[b:*]");
    let hat = "sakura.bindgroup9.name,帽子,麦わら\nsakura.bindgroup9.default,1\n";
    (faces, hat)
}

/// `b` が `c` の 5 番に足した帽子の鍵。
fn hat_on_c(lenders: &Lenders) -> u32 {
    let ends = |folder: &str, name| folder.rsplit(['/', '\\']).next() == Some(name);
    let mut all = (1..).map_while(|k| Some((k, &lenders.facts(LenderId(k))?.key)));
    let (k, _) = (all.find(|(_, key)| ends(&key.borrower.0, "B") && ends(&key.lender.0, "C")))
        .expect("b の借りた c");
    lenders.gate(1_000_000_000 + (k - 1) * 1_000_000 + 5, 30)
}

/// 相手が別の相手に足した着せ替えの既定は、相手を単体で使うときと同じになり、ほかの相手の有無で変わらない。
#[test]
fn the_default_of_a_part_a_lender_added_to_another_is_the_same_as_used_alone() {
    let (m, descript) = hat_on_m();
    let on = |own: &str, descript: &str| {
        let (assets, _) = hatted(own, descript).boot(&[0]);
        let key = hat_on_c(assets.static_binds.lenders());
        let binds = assets.static_binds.for_scope(&ActorKey::from("0"));
        binds.contains(key)
    };
    let alone = on(&m, descript);
    for rows in ["m/*,[m:*]", "m/*,[m:*]\nb/*,[b:*]", "b/*,[b:*]\nm/*,[m:*]"] {
        let me = surface(0, "p20") + &alias("sakura", rows);
        assert_eq!(on(&me, OWN), alone, "{rows}");
    }
}

/// 操作は、相手が別の相手に足した着せ替えにも名前で届き、続けて 2 回の読み直しを越える。一覧には 1 件だけ載る。
#[test]
fn a_part_a_lender_added_to_another_is_dressed_by_name_and_survives_two_reloads() {
    let me = surface(0, "p20") + &alias("sakura", "笑,[b:5]\nb/*,[b:*]\nm/*,[m:*]");
    let fixture = hatted(&me, OWN);
    let wears = || {
        let (assets, _) = fixture.boot(&[0]);
        hat_on_c(assets.static_binds.lenders())
    };
    let key = wears();
    let cues = vec![emote(0, "笑"), bind("0", &["帽子", "麦わら", "1"])];
    let first = session(&fixture, None, cues);
    let hats = |worn: &str| worn.matches("b:30").count();
    // 直に借りた `b`・`m` の借りた `b`・`c` に足した行の持ち主。
    assert_eq!(hats(&first.worn[0]), 3, "{:?}", first.worn);
    let before = first.worn.clone();
    let second = session(&fixture, Some(first.carry), Vec::new());
    assert_eq!(second.worn, before);
    let off = vec![bind("0", &["帽子", "麦わら", "0"])];
    let third = session(&fixture, Some(second.carry), off);
    assert_eq!(hats(&third.worn[0]), 0, "{:?}", third.worn);
    assert_eq!(wears(), key, "読み直しても同じ鍵");
    no_errors(&second.events);

    let (assets, _) = fixture.boot(&[0]);
    let mut states = areka_seriko::ScopeStates::new(assets.static_binds.clone());
    let scope = ActorKey::from("0");
    let face = areka_seriko::SurfaceTarget::Show(1_000_000_005);
    states.apply(&scope, face);
    let items = areka_seriko::dress_list(&assets.bind_resolver, &states, &scope);
    let hats = items.iter().filter(|item| item.category == "帽子");
    assert_eq!(hats.count(), 1, "{items:?}");
}

/// 借りた面に足した自前の帽子は、続けて 2 回のゴーストの読み直しで自前の番号のまま戻り、初めの `Show` から
/// 足した面で点く。同じ番号の相手の着せ替えは着かない。
#[test]
fn an_own_part_added_to_a_lent_surface_survives_two_reloads() {
    let own = alias("sakura", "0,[a:0]\n笑,[a:5]")
        + "surface.append,a:0-5\n{\nanimation20.interval,bind\n\
           animation20.pattern0,overlay,900,0,0,0\n}\n"
        + &surface(900, "p20");
    let fixture = fixture(&own);
    let table = "sakura.bindgroup20.name,帽子,赤\nsakura.bindgroup9.name,帽子,青\n\
                 sakura.bindgroup9.default,1\n";
    write_shell(&fixture.ghost(), "own", &own, table);
    write_lender(&fixture, "a", "sakura.bindgroup20.name,靴,革\n");
    let cues = vec![emote(0, "笑"), bind("0", &["帽子", "赤", "1"])];
    let first = session(&fixture, None, cues);
    let second = session(&fixture, Some(first.carry), Vec::new());
    let third = session(&fixture, Some(second.carry), Vec::new());
    let hat = "own:20".to_owned();
    for (worn, shows) in [(second.worn, second.shows), (third.worn, third.shows)] {
        assert_eq!(worn[0], hat);
        assert_eq!(shows, [("0".to_owned(), hat.clone())]);
    }
    let (assets, _) = fixture.boot(&[0]);
    let lenders = assets.static_binds.lenders();
    assert_eq!(lenders.gate(1_000_000_005, 20), 20, "足した面の鍵");
}
