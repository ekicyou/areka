//! 合成シェルが借りたサーフェスの、キーフレームの値と記録の決定論テスト。

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use areka_emo_atlas::{AnimationLimits, MemoryDecoder, SetId};
use areka_emo_compose::EmoWorld;
use areka_emo_compose::keyframe::{
    AppliedKeyframe, ElementKey, KeyframeBody, Length, LengthUnit, ShellKeyframes,
    SurfaceKeyframes, TargetKeyframes,
};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::tests::{Roots, sakura};
use crate::shell_locator::LoadMode;
use crate::shell_target::load_shell_target_from;

/// 記録 1 件の（重さ, 相手のフォルダの名前, 文言）。
type Record = (Level, Option<String>, String);

fn load_as(roots: &Roots, place: &str, mode: LoadMode) -> (EmoWorld, Vec<Record>) {
    let dec = MemoryDecoder::new();
    let (target, events) = capture(|| {
        roots.with_shell(place, |source| {
            load_shell_target_from(source, &dec, mode).expect("読める")
        })
    });
    let ours = |event: &&CapturedEvent| event.message().starts_with("shell: surfaces.txt の ");
    let records = events.iter().filter(ours).map(|event| {
        let folder = event.fields_map().get("folder").map(|folder| {
            let name = Path::new(folder).file_name().expect("フォルダの名前");
            name.to_string_lossy().into_owned()
        });
        (event.level, folder, event.message().to_string())
    });
    (target.build_world(), records.collect())
}

fn load(roots: &Roots) -> (EmoWorld, Vec<Record>) {
    let mode = LoadMode::Display(AnimationLimits::current());
    load_as(roots, "g/shell/me", mode)
}

fn def(name: &str, end: &str) -> String {
    format!("keyframe.{name}\n{{\ntarget,alpha\ntime,1s\nframe,100%,{end}\n}}\n")
}

/// 終わりの値が `end` の定義 `hop1` と、シェルごとに違う名前の定義。
fn defs(shell: &str, end: &str) -> String {
    def("hop1", end) + &def(&format!("{shell}だけ"), end)
}

fn brace(heading: &str, rows: &str) -> String {
    format!("{heading}\n{{\n{rows}\n}}\n")
}

/// 相手の番号 `n` を写したサーフェスの全部（（相手のフォルダの名前, 絵の組, 割り当てた番号））。
fn copies(world: &EmoWorld, n: u32) -> Vec<(String, SetId, u32)> {
    let lenders = world.lenders();
    let ids = world.surface_ids();
    let found = ids.filter_map(|id| Some((id, lenders.lent(id)?)));
    found
        .filter(|(_, (_, number))| *number == n)
        .map(|(id, (lender, _))| {
            let facts = lenders.facts(lender).expect("借り口");
            let folder = Path::new(&facts.key.lender.0).file_name();
            let folder = folder.expect("フォルダの名前").to_string_lossy();
            (folder.into_owned(), facts.set, id)
        })
        .collect()
}

/// 相手 `shell` の番号 `n` を写した、ただ 1 つのサーフェスの番号。
fn copy_of(world: &EmoWorld, shell: &str, n: u32) -> u32 {
    let mut found = copies(world, n);
    found.retain(|(folder, _, _)| folder == shell);
    assert_eq!(found.len(), 1, "{shell}:{n}");
    found[0].2
}

fn surface(keyframes: &ShellKeyframes, id: u32) -> &SurfaceKeyframes {
    keyframes.surface(id).unwrap_or_else(|| panic!("{id}"))
}

fn key(number: u32, nth: u32) -> ElementKey {
    ElementKey { number, nth }
}

/// 当てる定義の（書いたシェル, 名前）。
fn applied(target: &TargetKeyframes) -> Vec<(Option<u32>, &str)> {
    let defs = target.applied.iter().map(AppliedKeyframe::def);
    defs.map(|def| (def.shell.map(|set| set.0), &*def.name))
        .collect()
}

/// 定義を書いたシェルを除いた値。
fn without_shells(surface: &SurfaceKeyframes) -> SurfaceKeyframes {
    let strip = |target: &mut Arc<TargetKeyframes>| {
        for one in &mut Arc::make_mut(target).applied {
            let mut def = (**one.def()).clone();
            def.shell = None;
            *one = AppliedKeyframe::new(Arc::new(def), one.options());
        }
    };
    let mut surface = surface.clone();
    surface.own.iter_mut().for_each(strip);
    let elements = surface.elements.values_mut().map(|one| &mut one.target);
    elements.for_each(strip);
    let animations = surface.animations.values_mut().map(|one| &mut one.target);
    animations.for_each(strip);
    surface
}

const BOTH_SIDES: &str =
    "sakura.surface.alias\n{\na/*,[a:*]\n}\nkero.surface.alias\n{\na/*,[a:kero.*]\n}\n";

/// 番号の重なり・追記・絵だけのサーフェス・フォルダの外を指す絵の行を混ぜた相手。
const MIXED: &str = r"surface.append5
{
element1,overlay,..\out0.png,0,0
element1,overlay,b.png,0,0,--name,絵,--keyframe,hop1
}
surface0-3,!2,1
{
element1,overlay,..\out1.png,0,0
element1,overlay,..\out2.png,0,0,--name,外,--keyframe,hop1,無
element1,overlay,a.png,0,0
element1,overlay,..\out3.png,0,0
element1,overlay,b.png,0,0,--name,腕,--keyframe,hop1,swing
element0,overlay,b.png,0,0,--transform-origin,10,20
element2,overlay,b.png,0,0,--keyframe,aだけ,--delay,1s
keyframe,hop1
animation3.interval,always
animation3.pattern0,overlay,2,0,0,0
animation3.name,まばたき
animation3.keyframe,aだけ,--rate,2
}
surface1
{
element1,overlay,b.png,0,0,--name,後,--keyframe,hop1
keyframe,aだけ,--transform-origin,1,2
}
surface2
{
element0,overlay,b.png,0,0,--name,頭
}
surface.append0-2
{
element1,overlay,..\out4.png,0,0
element1,overlay,b.png,0,0,--name,追,--keyframe,swing
keyframe,swing
}
";

#[test]
fn a_lent_surface_has_the_values_the_lender_has_alone() {
    let mixed = defs("a", "20%") + MIXED;
    let inside = mixed.lines().filter(|line| !line.contains(r"..\out"));
    let inside: String = inside.map(|line| format!("{line}\n")).collect();
    let own = "element0,overlay,b.png,0,0,--name,自,--keyframe,hop1";
    let me = defs("me", "90%")
        + &brace("surface0", own)
        + &brace("surface.append0", "element0,overlay,b.png,0,0")
        + &brace("surface7", own)
        + BOTH_SIDES;
    let roots = Roots::new(&[
        ("g/shell/a", &mixed),
        ("g/shell/alone", &inside),
        ("g/shell/me", &me),
    ]);
    for shell in ["a", "alone"] {
        let picture = roots.dir("g/shell").join(shell).join("surface5.png");
        std::fs::write(picture, "").expect("書ける");
    }

    let mode = LoadMode::Display(AnimationLimits::current());
    let (alone, records) = load_as(&roots, "g/shell/alone", mode);
    let origin = |record: &Record| record.2.contains("変形の中心");
    assert!(records.iter().all(origin), "{records:#?}");
    let alone = alone.keyframes();
    let numbers: Vec<u32> = alone.surfaces().map(|(id, _)| id).collect();
    assert_eq!(numbers, [0, 1, 2, 3, 5]);

    let (world, _) = load(&roots);
    let keyframes = world.keyframes();
    for n in numbers {
        let copies = copies(&world, n);
        assert_eq!(copies.len(), 2, "{n}");
        for (_, _, id) in copies {
            let lent = surface(keyframes, id);
            assert_eq!(
                without_shells(lent),
                without_shells(surface(alone, n)),
                "{n}"
            );
            // 鍵は、描く側が並べた同じ番号の行の位置を指す。
            let master = world.surface(id).expect("面の表に在る");
            for at in lent.elements.keys() {
                let mut same = master.elements.iter().filter(|e| e.layer == at.number);
                let row = same.nth(at.nth as usize).expect("行が在る");
                assert_eq!(row.path.as_str(), "b.png", "{n} {at:?}");
            }
        }
    }
    // 自前のサーフェスには、相手の行が混ざらない。
    for id in [0, 7] {
        let own = surface(keyframes, id);
        assert_eq!(own.elements.len(), 1);
        let row = &own.elements[&key(0, 0)];
        assert_eq!(row.name.as_deref(), Some("自"));
        assert_eq!(applied(&row.target), [(Some(0), "hop1")]);
    }
    assert_eq!(keyframes.surfaces().count(), 2 + 2 * 5);
}

#[test]
fn each_row_finds_its_names_in_the_shell_that_wrote_it_whatever_was_named_before() {
    let row = "element0,overlay,b.png,0,0,--keyframe,hop1";
    let faces = brace("surface1", row);
    let over = brace(
        "surface.append,c:1",
        "element5,overlay,b.png,0,0,--keyframe,hop1,aだけ\nkeyframe,hop1",
    );
    let c = defs("c", "30%") + &brace("surface1", &format!("{row}\nkeyframe,hop1"));
    let me = defs("me", "90%")
        + &sakura("p,[none:1,u:1,me:0]\nq,[b:1]\nr/*,[a:*]\ns/*,[g/A:kero.*]\nt,[none:2]\nv,[c:1]");
    let roots = Roots::new(&[
        (
            "g/shell/a",
            &(defs("a", "20%") + &faces + &sakura("c/*,[c:*]") + &over),
        ),
        ("g/shell/b", &(defs("b", "10%") + &faces)),
        ("g/shell/c", &c),
        ("g/shell/u", &faces),
        ("g/shell/me", &me),
    ]);
    std::fs::remove_file(roots.dir("g/shell/u/descript.txt")).expect("消せる");

    let (world, records) = load(&roots);
    assert_eq!(records, []);
    let keyframes = world.keyframes();
    let copies = copies(&world, 1);
    let mut shells: Vec<_> = copies.iter().map(|(shell, ..)| shell.as_str()).collect();
    shells.sort();
    assert_eq!(shells, ["a", "a", "b", "c", "c"]);
    let set_of = |shell: &str| copies.iter().find(|copy| copy.0 == shell).expect("在る").1;
    let sets: BTreeSet<_> = ["a", "b", "c"].map(set_of).into();
    assert_eq!(sets, [1, 2, 3].map(SetId).into());

    let mut written_over = 0;
    for (shell, set, id) in &copies {
        let table = keyframes.table_of(*set).expect("表が在る");
        assert!(table.get(&format!("{shell}だけ")).is_some(), "{shell}");
        let Some(KeyframeBody::Motion(hop1)) = table.get("hop1").map(|entry| &entry.body) else {
            panic!("{shell}");
        };
        let one = surface(keyframes, *id);
        let row = &one.elements[&key(0, 0)].target;
        assert!(Arc::ptr_eq(row.applied[0].def(), hop1), "{shell}");
        // `a` が `c` へ書き足した行は、`a` の定義を指す。
        let (a, c) = (Some(set_of("a").0), Some(set_of("c").0));
        if let Some(over) = one.elements.get(&key(5, 0)) {
            written_over += 1;
            assert_eq!(shell, "c");
            assert_eq!(applied(&over.target), [(a, "hop1"), (a, "aだけ")]);
            let own = one.own.as_ref().expect("在る");
            assert_eq!(applied(own), [(c, "hop1"), (a, "hop1")]);
        }
    }
    assert_eq!(written_over, 1, "合成シェルが直に借りた `c` には当たらない");
    assert!(keyframes.table().get("meだけ").is_some());
}

#[test]
fn a_builtin_replaced_by_one_shell_stays_the_builtin_in_the_rows_of_the_other() {
    let row = |number| format!("element{number},overlay,b.png,0,0,--keyframe,hop,swing");
    let a = def("hop", "20%") + &brace("surface1", &row(0));
    let me = def("swing", "90%") + &sakura("x,[a:1]") + &brace("surface.append,a:1", &row(5));
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/me", &me)]);
    let (world, records) = load(&roots);
    assert_eq!(records, []);

    let lent = surface(world.keyframes(), copy_of(&world, "a", 1));
    let of = |number| applied(&lent.elements[&key(number, 0)].target);
    assert_eq!(of(0), [(Some(1), "hop"), (None, "swing")]);
    assert_eq!(of(5), [(None, "hop"), (Some(0), "swing")]);
}

#[test]
fn own_rows_on_a_lent_surface_come_after_the_lenders_and_stay_warnings() {
    let a = defs("a", "20%")
        + &brace(
            "surface1",
            "element0,overlay,b.png,0,0,--name,腕,--keyframe,hop1\nkeyframe,hop1,--transform-origin,1,1",
        );
    let me = sakura("x,[a:1]")
        + &brace(
            "surface.append,a:1",
            "element5,overlay,m.png,0,0,--name,腕,--keyframe,hop1\n\
             element6,overlay,m.png,0,0,--keyframe,aだけ,hop\n\
             keyframe,hop1,--transform-origin,2,2",
        )
        + &defs("me", "90%");
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/me", &me)]);
    let (world, records) = load(&roots);

    let one = surface(world.keyframes(), copy_of(&world, "a", 1));
    let element = |number| {
        let row = &one.elements[&key(number, 0)];
        (row.name.as_deref(), applied(&row.target))
    };
    assert_eq!(element(0), (Some("腕"), vec![(Some(1), "hop1")]));
    assert_eq!(element(5), (None, vec![(Some(0), "hop1")]));
    assert_eq!(element(6), (None, vec![(None, "hop")]));
    let own = one.own.as_ref().expect("在る");
    assert_eq!(applied(own), [(Some(1), "hop1"), (Some(0), "hop1")]);
    let px = |value| Length {
        value,
        unit: LengthUnit::Px,
    };
    assert_eq!(own.transform_origin, Some([px(2.0); 2]));

    let heading = "ブレス `surface.append,a:1`";
    assert_eq!(
        records,
        [
            (
                Level::WARN,
                None,
                format!(
                    "shell: surfaces.txt の 8 行目（{heading}）の `element5,overlay,m.png,0,0,--name,腕,--keyframe,hop1` は固有名 `腕` を先の行が使っているのでこの element には固有名を付けません（サーフェス a:1）"
                )
            ),
            (
                Level::WARN,
                None,
                format!(
                    "shell: surfaces.txt の 9 行目（{heading}）の `element6,overlay,m.png,0,0,--keyframe,aだけ,hop` は`aだけ` という名前の定義が無いのでその名前を無視します"
                )
            ),
            (
                Level::DEBUG,
                Some("a".to_string()),
                "shell: surfaces.txt の 17 行目（ブレス `surface1`）の `keyframe,hop1,--transform-origin,1,1` は後にも `--transform-origin` があるのでこの変形の中心を使わず、後の物を使います（サーフェス a:1）".to_string()
            ),
        ]
    );
}

#[test]
fn a_replaced_surface_keeps_no_reference_of_the_lender() {
    let row = |name: &str| format!("element0,overlay,b.png,0,0,--name,相手,--keyframe,{name}");
    let own = "element0,overlay,m.png,0,0,--name,自前,--keyframe,hop1";
    // `m` は、`a` の 1 番を置き換えてから貸す。
    let a = defs("a", "20%")
        + &brace(
            "surface1",
            &(row("hop1,無")
                + "\nkeyframe,hop1\nanimation1.interval,always\nanimation1.pattern0,overlay,2,0,0,0\nanimation1.name,瞬き"),
        )
        + &brace("surface2", &row("hop1"));
    let m = defs("m", "50%") + &sakura("a/*,[a:*]") + &brace("surface,a:1", own);
    let me = |rows: &str| defs("me", "90%") + &sakura(rows);
    let lent = me("a/*,[a:*]") + &brace("surface,a:1", own);
    for (me, writer) in [(lent, 0), (me("m/*,[m:*]"), 1)] {
        let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/m", &m), ("g/shell/me", &me)]);
        let (world, records) = load(&roots);
        assert_eq!(records, []);
        let replaced = surface(world.keyframes(), copy_of(&world, "a", 1));
        assert_eq!((&replaced.own, replaced.animations.len()), (&None, 0));
        assert_eq!(replaced.elements.len(), 1);
        let element = &replaced.elements[&key(0, 0)];
        assert_eq!(element.name.as_deref(), Some("自前"));
        assert_eq!(applied(&element.target), [(Some(writer), "hop1")]);
        let kept = surface(world.keyframes(), copy_of(&world, "a", 2));
        assert_eq!(kept.elements[&key(0, 0)].name.as_deref(), Some("相手"));
    }
}

#[test]
fn a_lenders_mistake_is_one_detail_record_however_often_it_is_lent() {
    let a = "keyframe.揺れ\n{\ntarget,rotate\ntime,1s\ntiem,5\nframe,100%,1deg\n}\n".to_string()
        + &brace(
            "surface1-3",
            "element0,overlay,b.png,0,0,--name,腕,--keyframe,無い\n\
             element1,overlay,b.png,0,0,--name,腕\n\
             element2,balloon,箱,0,0,--name,箱",
        );
    let me = brace(
        "surface0",
        "element0,overlay,m.png,0,0,--name,腕,--keyframe,hop",
    ) + "sakura.surface.alias\n{\nx,[a:1,a:2]\ny,[A:3,g/a:1]\n}\n\
         kero.surface.alias\n{\nx/*,[g/a:kero.*]\n}\n";
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/me", &me)]);
    let (world, records) = load(&roots);
    assert_eq!(copies(&world, 1).len(), 2);

    let detail = |text: &str| (Level::DEBUG, Some("a".to_string()), text.to_string());
    assert_eq!(
        records,
        [
            detail(
                "shell: surfaces.txt の 6 行目（ブレス `keyframe.揺れ`）の `tiem,5` は知らない名前の行なのでこの行を無視します"
            ),
            detail(
                "shell: surfaces.txt の 11 行目（ブレス `surface1-3`）の `element0,overlay,b.png,0,0,--name,腕,--keyframe,無い` は`無い` という名前の定義が無いのでその名前を無視します"
            ),
            detail(
                "shell: surfaces.txt の 12 行目（ブレス `surface1-3`）の `element1,overlay,b.png,0,0,--name,腕` は固有名 `腕` を先の行が使っているのでこの element には固有名を付けません（サーフェス a:1 ほか 5 個）"
            ),
            detail(
                "shell: surfaces.txt の 13 行目（ブレス `surface1-3`）の `element2,balloon,箱,0,0,--name,箱` はバルーンを置く行なので`--name`・`--keyframe`・`--transform-origin` を使わず、バルーンだけを置きます"
            ),
        ]
    );

    let (measured, records) = load_as(&roots, "g/shell/me", LoadMode::Measure);
    assert_eq!(records, []);
    assert_eq!(measured.keyframes(), world.keyframes());
}

#[test]
fn the_own_rows_spend_the_limit_before_the_lenders() {
    // 合成の名前と中の名前で、上限の 131,072 のちょうど半分を見る。
    let half = ",hop".repeat((1 << 16) - 1);
    let own = "element0,overlay,m.png,0,0,--keyframe,half";
    let me = format!("keyframe.half\n{{\nkeyframe{half}\n}}\n")
        + &sakura("x,[a:1]")
        + &brace("surface0", own)
        + &brace("surface.append0", own);
    let a = brace(
        "surface1",
        "element0,overlay,b.png,0,0,--name,腕,--keyframe,hop",
    );
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/me", &me)]);
    let (world, records) = load(&roots);

    let keyframes = world.keyframes();
    for nth in [0, 1] {
        let row = &surface(keyframes, 0).elements[&key(0, nth)];
        assert_eq!(applied(&row.target), [(None, "hop")]);
    }
    let lent = surface(keyframes, copy_of(&world, "a", 1));
    let row = &lent.elements[&key(0, 0)];
    assert_eq!(row.name.as_deref(), Some("腕"));
    assert_eq!(applied(&row.target), []);
    let refused = |record: &&Record| record.2.contains("上限を越える");
    let refused: Vec<_> = records.iter().filter(refused).collect();
    assert_eq!(refused.len(), 1);
    assert_eq!(
        (refused[0].0, refused[0].1.as_deref()),
        (Level::DEBUG, Some("a"))
    );
}
