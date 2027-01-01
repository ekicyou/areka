use super::{
    AliasOwner, AliasTarget, AppendTarget, BoxDefinition, BulkAlias, CollisionShape, DefRef,
    ElementPath, LenderId, LenderName, LentFault, LentSurface, LentTargets, LentText, RefusedLent,
    ShellIssue, ShellText, parse, parse_alias_file, parse_all, split_lent_picture,
};

#[test]
fn paths_read_from_text_belong_to_the_shell_itself() {
    let shell =
        parse("surface0\n{\nelement0,overlay,a.png,0,0\ncollisionex0,R,region,m.png,1,2,3\n}\n");
    let surface = &shell.surfaces[0];
    assert_eq!(surface.elements[0].path, ElementPath::new("a.png".into()));
    assert_eq!(surface.elements[0].path.lender(), LenderId(0));
    let CollisionShape::Region(region) = &surface.collisions[0].shape else {
        panic!("{:?}", surface.collisions);
    };
    assert_eq!(region.file.as_str(), "m.png");
    assert_eq!(region.file.lender(), LenderId(0));
}

#[test]
fn lent_path_keeps_its_lender_and_differs_from_own() {
    let lent = ElementPath::lent("a.png".into(), LenderId(2));
    assert_eq!((lent.as_str(), lent.lender()), ("a.png", LenderId(2)));
    assert_ne!(lent, ElementPath::new("a.png".into()));
}

fn table(heading: &str, rows: &str) -> ShellText {
    parse_all(&format!("{heading}\n{{\n{rows}\n}}\n"))
}

fn name(text: &str) -> LenderName {
    LenderName::new(text).unwrap()
}

fn lent(lender: &str, side: u32, id: u32) -> AliasTarget {
    AliasTarget::Lent(LentSurface {
        lender: name(lender),
        side,
        id,
    })
}

fn bulk(alias: usize, owner: AliasOwner, prefix: &str, lender: &str, side: u32) -> BulkAlias {
    BulkAlias {
        alias,
        owner,
        prefix: prefix.into(),
        lender: name(lender),
        side,
    }
}

fn refused(text: &str, fault: LentFault) -> RefusedLent {
    RefusedLent {
        text: text.into(),
        fault,
    }
}

fn unreadable(heading: &str, text: &str) -> ShellIssue {
    ShellIssue::UnreadableNumber {
        heading: heading.into(),
        text: text.into(),
    }
}

fn rows(text: &ShellText) -> Vec<(&str, AliasOwner, &[u32])> {
    (text.shell.aliases.iter())
        .map(|a| (a.key.as_str(), a.owner, a.ids.as_slice()))
        .collect()
}

#[test]
fn shared_table_reads_every_form_of_target() {
    let text = table(
        "surface.alias",
        "さくら/微笑み,[confiserie:1]\nうにゅう/微笑み,[citypop:kero.11]\nエモ/通常,[emo2/master:0]\n三人目,[trio:char2.7]\n本人,[trio:sakura.8]\nまりか/*,[marika:*]\n",
    );
    let own: &[u32] = &[];
    assert_eq!(
        rows(&text),
        [
            "さくら/微笑み",
            "うにゅう/微笑み",
            "エモ/通常",
            "三人目",
            "本人"
        ]
        .map(|key| (key, AliasOwner::Shared, own))
    );
    assert_eq!(text.shell.definitions.len(), 5);
    let targets: Vec<_> = (text.lent.aliases.iter())
        .map(|a| (a.alias, a.targets.clone()))
        .collect();
    assert_eq!(
        targets,
        [
            (0, vec![lent("confiserie", 0, 1)]),
            (1, vec![lent("citypop", 1, 11)]),
            (2, vec![lent("emo2/master", 0, 0)]),
            (3, vec![lent("trio", 2, 7)]),
            (4, vec![lent("trio", 0, 8)]),
        ]
    );
    assert_eq!(
        text.lent.bulks,
        [bulk(5, AliasOwner::Shared, "まりか/", "marika", 0)]
    );
    assert!(text.lent.uses_syntax);
    assert!(text.lent.refused.is_empty() && text.lent.overrides.is_empty());
    assert!(text.issues.is_empty(), "{:?}", text.issues);
}

/// 積まない行（断った行・まとめ書き）が前に在っても、添字は積んだ別名を指す。
#[test]
fn lent_alias_index_skips_rows_that_are_not_stored() {
    let text = table(
        "surface.alias",
        "通常,[0]\n10,[citypop:0]\nま/*,[marika:*]\n照れ,[citypop:1]",
    );
    let [lent_alias] = &text.lent.aliases[..] else {
        panic!("{:?}", text.lent.aliases);
    };
    assert_eq!(text.shell.aliases[lent_alias.alias].key.as_str(), "照れ");
    assert_eq!(lent_alias.alias, 1);
}

#[test]
fn lender_name_splits_into_ghost_and_shell() {
    let both = name("emo2/master");
    assert_eq!((both.ghost(), both.shell()), (Some("emo2"), "master"));
    let shell = name("foo..bar");
    assert_eq!((shell.ghost(), shell.shell()), (None, "foo..bar"));
}

#[test]
fn side_is_read_only_after_the_colon() {
    let text = table("surface.alias", "a,[citypop.kero:11]");
    assert_eq!(text.lent.aliases[0].targets, [lent("citypop.kero", 0, 11)]);
}

#[test]
fn character_tables_take_lent_targets_even_for_numeric_keys() {
    for (heading, owner) in [("sakura", 0), ("kero", 1), ("char2", 2)] {
        let text = table(&format!("{heading}.surface.alias"), "10,[citypop:0]");
        assert_eq!(rows(&text), [("10", AliasOwner::Character(owner), &[][..])]);
        assert_eq!(text.lent.aliases[0].targets, [lent("citypop", 0, 0)]);
        assert!(text.lent.uses_syntax && text.issues.is_empty(), "{heading}");
    }
}

#[test]
fn own_numbers_and_lenders_mix_in_written_order() {
    let text = table("sakura.surface.alias", "前,[1]\n照れ,[3, citypop:0 ,x,5]");
    assert_eq!(rows(&text)[1].2, [3, 5]);
    assert_eq!(text.lent.aliases.len(), 1);
    assert_eq!(text.lent.aliases[0].alias, 1);
    assert_eq!(
        text.lent.aliases[0].targets,
        [
            AliasTarget::Own(3),
            lent("citypop", 0, 0),
            AliasTarget::Own(5)
        ]
    );
    assert_eq!(text.issues, [unreadable("sakura.surface.alias", "x")]);
}

#[test]
fn shared_table_reads_rows_with_own_numbers_only() {
    let text = table("surface.alias", "通常,[0,2]\n照れ,[x]");
    assert_eq!(
        rows(&text),
        [
            ("通常", AliasOwner::Shared, &[0, 2][..]),
            ("照れ", AliasOwner::Shared, &[][..])
        ]
    );
    assert_eq!(text.issues, [unreadable("surface.alias", "x")]);
    assert_eq!(
        text.lent,
        LentText {
            uses_syntax: true,
            ..LentText::default()
        }
    );
}

#[test]
fn shared_table_refuses_numeric_keys() {
    let text = table("surface.alias", "10,[citypop:0,1]\n0,[1]\n2a,[1]");
    assert_eq!(rows(&text), [("2a", AliasOwner::Shared, &[1][..])]);
    assert_eq!(
        text.lent.refused,
        [
            refused("10,[citypop:0,1]", LentFault::NumericSharedKey),
            refused("0,[1]", LentFault::NumericSharedKey),
        ]
    );
    assert!(text.lent.aliases.is_empty() && text.issues.is_empty());
}

#[test]
fn bulk_rows_keep_written_order_and_their_owner() {
    let text = parse_all(
        "kero.surface.alias\n{\nうにゅう/*,[citypop:kero.*]\n*,[base:*]\n}\nsurface.alias\n{\nま*,[emo2/marika:char3.*]\n}\n",
    );
    assert_eq!(
        text.lent.bulks,
        [
            bulk(0, AliasOwner::Character(1), "うにゅう/", "citypop", 1),
            bulk(0, AliasOwner::Character(1), "", "base", 0),
            bulk(0, AliasOwner::Shared, "ま", "emo2/marika", 3),
        ]
    );
    assert!(text.shell.aliases.is_empty() && text.shell.definitions.is_empty());
    assert!(text.lent.uses_syntax && text.issues.is_empty());
}

#[test]
fn bulk_rows_without_a_usable_prefix_are_refused() {
    for (heading, row, fault) in [
        ("surface.alias", "*,[base:*]", LentFault::BareSharedBulk),
        ("surface.alias", "1*,[base:*]", LentFault::NumericBulkPrefix),
        (
            "kero.surface.alias",
            "1*,[base:*]",
            LentFault::NumericBulkPrefix,
        ),
    ] {
        let text = table(heading, row);
        assert_eq!(text.lent.refused, [refused(row, fault)], "{heading}");
        assert!(text.lent.bulks.is_empty() && text.shell.aliases.is_empty());
        assert!(text.lent.uses_syntax && text.issues.is_empty());
    }
}

/// `*` が片方だけの行・相手を書かない `*`・行き先が 2 つの行は、ふつうの別名の行。
#[test]
fn star_without_a_bulk_pair_is_an_ordinary_row() {
    let heading = "sakura.surface.alias";
    let text = table(heading, "表情*,[citypop:3]\n表情*,[4]");
    assert_eq!(
        rows(&text),
        [
            ("表情*", AliasOwner::Character(0), &[][..]),
            ("表情*", AliasOwner::Character(0), &[4][..])
        ]
    );
    assert_eq!(text.lent.aliases[0].targets, [lent("citypop", 0, 3)]);
    assert!(text.lent.bulks.is_empty() && text.issues.is_empty());

    for (row, dropped) in [
        ("a,[base:*]", vec!["base:*"]),
        ("*,[*]", vec!["*"]),
        ("1*,[*]", vec!["*"]),
        ("a*,[x:*,y:*]", vec!["x:*", "y:*"]),
        ("a*,[x:1*]", vec!["x:1*"]),
    ] {
        let text = table(heading, row);
        assert_eq!(rows(&text).len(), 1, "{row}");
        assert_eq!(text.lent, LentText::default(), "{row}");
        let dropped: Vec<_> = dropped.iter().map(|t| unreadable(heading, t)).collect();
        assert_eq!(text.issues, dropped, "{row}");
    }
}

#[test]
fn unsearchable_lender_names_are_refused_and_only_that_target_is_dropped() {
    for (target, fault) in [
        ("..:0", LentFault::RelativePath),
        ("../x:0", LentFault::RelativePath),
        ("x/..:0", LentFault::RelativePath),
        (r"..\x:0", LentFault::RelativePath),
        (".:0", LentFault::RelativePath),
        (".. :0", LentFault::RelativePath),
        (r"C:\x:0", LentFault::AbsolutePath),
        ("C:/x:0", LentFault::AbsolutePath),
        ("/x:0", LentFault::AbsolutePath),
        (r"\\server\x:0", LentFault::AbsolutePath),
        ("a/b/c:0", LentFault::TooManySlashes),
    ] {
        let text = table("sakura.surface.alias", &format!("照れ,[1,{target}]"));
        assert_eq!(text.lent.refused, [refused(target, fault)]);
        assert_eq!(rows(&text)[0].2, [1], "{target}");
        assert!(text.lent.aliases.is_empty(), "{target}");
        assert!(text.lent.uses_syntax && text.issues.is_empty(), "{target}");
    }
    let text = table("surface.alias", "ま/*,[../x:*]");
    assert_eq!(
        text.lent.refused,
        [refused("ま/*,[../x:*]", LentFault::RelativePath)]
    );
    assert!(text.lent.bulks.is_empty() && text.shell.aliases.is_empty());
}

/// 番号とも借りる書き方とも読めない行き先は、番号の崩れとして残すだけ。
#[test]
fn targets_in_neither_notation_stay_unreadable_numbers() {
    let heading = "kero.surface.alias";
    for target in [
        "abc",
        "citypop:",
        "citypop:abc",
        "citypop:-1",
        "citypop:char1.3",
        "citypop:char0.3",
        "citypop:kero.",
        "citypop:mob.3",
        ":3",
        "emo2/:3",
        "a:b:3",
        r"a\b:3",
        r"C:\a.png",
    ] {
        let text = table(heading, &format!("9,[1,{target}]"));
        assert_eq!(rows(&text)[0].2, [1], "{target}");
        assert_eq!(text.issues, [unreadable(heading, target)]);
        assert_eq!(text.lent, LentText::default(), "{target}");
    }
}

#[test]
fn fields_after_the_target_field_stay_unreadable() {
    let heading = "kero.surface.alias";
    let text = table(heading, "9,citypop:0,3\nま*,[marika:*],4");
    assert_eq!(text.lent.aliases[0].targets, [lent("citypop", 0, 0)]);
    assert_eq!(text.lent.bulks.len(), 1);
    assert_eq!(
        text.issues,
        [unreadable(heading, "3"), unreadable(heading, "4")]
    );
}

#[test]
fn alias_file_does_not_read_the_lending_notation() {
    let file = parse_alias_file(
        "kero.surface.alias\n{\n10,[citypop:0,2]\nま/*,[marika:*]\n1*,[../x:*]\n}\nsurface.alias\n{\n通常,[0]\n}\n",
    );
    let rows: Vec<_> = (file.aliases.iter())
        .map(|a| (a.key.as_str(), a.owner, a.ids.as_slice()))
        .collect();
    let kero = AliasOwner::Character(1);
    assert_eq!(
        rows,
        [
            ("10", kero, &[2][..]),
            ("ま/*", kero, &[][..]),
            ("1*", kero, &[][..])
        ]
    );
    assert_eq!(
        file.issues,
        ["citypop:0", "marika:*", "../x:*"].map(|t| unreadable("kero.surface.alias", t))
    );
}

#[test]
fn text_without_the_notation_gives_an_empty_result() {
    let text = parse_all(
        "surface0\n{\nelement0,overlay,C:\\a.png,0,0\nname,笑顔\n}\nsakura.surface.alias\n{\n照れ,[0]\n}\n",
    );
    assert_eq!(text.lent, LentText::default());
    assert_eq!(
        text.shell.surfaces[0].elements[0].path.as_str(),
        r"C:\a.png"
    );
}

fn heading(text: &str) -> ShellText {
    table(text, "element0,overlay,a.png,0,0\nelement1,balloon,箱,1,2")
}

/// ブレスの本体を持つ側の、見出しに書かれた自前の記述子。箱の転記も同じ並びを持つ。
fn own_targets(text: &ShellText) -> Vec<(DefRef, Vec<AppendTarget>)> {
    let shell = &text.shell;
    let own: Vec<_> = (shell.definitions.iter())
        .map(|&def| match def {
            DefRef::Surface(at) => (def, shell.surfaces[at].targets.clone()),
            DefRef::Append(at) => (def, shell.appends[at].targets.clone()),
            other => panic!("{other:?}"),
        })
        .collect();
    let (mut surfaces, mut appends) = (0, 0);
    let boxes: Vec<_> = (text.boxes.iter())
        .map(|b| match b {
            BoxDefinition::Surface(lines) => {
                surfaces += 1;
                assert_eq!(lines.elements.len(), 1);
                (DefRef::Surface(surfaces - 1), lines.targets.clone())
            }
            BoxDefinition::Append(lines) => {
                appends += 1;
                assert_eq!(lines.elements.len(), 1);
                (DefRef::Append(appends - 1), lines.targets.clone())
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(own, boxes);
    own
}

fn range(start: u32, end: u32) -> AppendTarget {
    AppendTarget::Range { start, end }
}

#[test]
fn headings_split_own_numbers_from_lent_ones() {
    use AppendTarget::{Exclude, ExcludeRange, Single};
    let conf = |target| (name("confiserie"), target);
    for (numbers, own, lent) in [
        (",confiserie:5", vec![], vec![conf(Single(5))]),
        (",confiserie:0", vec![], vec![conf(Single(0))]),
        (",confiserie:0-9", vec![], vec![conf(range(0, 9))]),
        (
            ",confiserie:0-9,confiserie:!3",
            vec![],
            vec![conf(range(0, 9)), conf(Exclude(3))],
        ),
        (
            ",confiserie:0-9,confiserie:!3-5",
            vec![],
            vec![conf(range(0, 9)), conf(ExcludeRange { start: 3, end: 5 })],
        ),
        (
            ", confiserie: 0-9 , emo2/master:7",
            vec![],
            vec![conf(range(0, 9)), (name("emo2/master"), Single(7))],
        ),
        ("1,confiserie:0-9", vec![Single(1)], vec![conf(range(0, 9))]),
        (
            "1-5,confiserie:0-9,!3,7,citypop.kero:2",
            vec![range(1, 5), Exclude(3), Single(7)],
            vec![conf(range(0, 9)), (name("citypop.kero"), Single(2))],
        ),
        (",4,confiserie:5", vec![Single(4)], vec![conf(Single(5))]),
        (" 1,confiserie:5", vec![Single(1)], vec![conf(Single(5))]),
    ] {
        for (word, brace) in [
            ("surface", DefRef::Surface(0)),
            ("surface.append", DefRef::Append(0)),
        ] {
            let text = heading(&format!("{word}{numbers}"));
            assert_eq!(
                own_targets(&text),
                [(brace, own.clone())],
                "{word}{numbers}"
            );
            let expected = LentText {
                uses_syntax: true,
                overrides: vec![LentTargets {
                    file: 0,
                    brace,
                    targets: lent.clone(),
                }],
                ..LentText::default()
            };
            assert_eq!(text.lent, expected, "{word}{numbers}");
            assert!(text.issues.is_empty(), "{:?}", text.issues);
        }
    }
}

/// 上書きは、前後のふつうのブレスを挟んでも、本体と箱の行の同じブレスを指す。
#[test]
fn overrides_point_at_their_own_brace_among_ordinary_ones() {
    let body = "{\nelement0,overlay,a.png,0,0\nelement1,balloon,箱,1,2\n}\n";
    let headings = [
        "surface0",
        "surface,abc",
        "surface,confiserie:5",
        "surface.append0",
        "surface.append,confiserie:0-9",
        "surface.append confiserie:1",
        "surface1,confiserie:6",
        "surface.append1",
    ];
    let text = parse_all(&headings.map(|h| format!("{h}\n{body}")).concat());
    use AppendTarget::Single;
    assert_eq!(
        own_targets(&text),
        [
            (DefRef::Surface(0), vec![Single(0)]),
            (DefRef::Surface(1), vec![]),
            (DefRef::Append(0), vec![Single(0)]),
            (DefRef::Append(1), vec![]),
            (DefRef::Surface(2), vec![Single(1)]),
            (DefRef::Append(2), vec![Single(1)]),
        ]
    );
    let overrides: Vec<_> = (text.lent.overrides.iter())
        .map(|o| (o.brace, o.targets[0].1.clone()))
        .collect();
    assert_eq!(
        overrides,
        [
            (DefRef::Surface(1), Single(5)),
            (DefRef::Append(1), range(0, 9)),
            (DefRef::Surface(2), Single(6)),
        ]
    );
}

#[test]
fn headings_refuse_sides_and_unsearchable_names_one_item_at_a_time() {
    for (item, fault) in [
        ("citypop:kero.11", LentFault::SideInHeading),
        ("citypop:sakura.0-9", LentFault::SideInHeading),
        ("citypop:char2.!3", LentFault::SideInHeading),
        ("citypop:!kero.3", LentFault::SideInHeading),
        ("../x:5", LentFault::RelativePath),
        (r"C:\x:5", LentFault::AbsolutePath),
        ("a/b/c:5", LentFault::TooManySlashes),
    ] {
        let text = heading(&format!("surface.append,{item}"));
        assert_eq!(text.lent.refused, [refused(item, fault)]);
        assert!(own_targets(&text).is_empty() && text.lent.overrides.is_empty());
        assert!(text.lent.uses_syntax && text.issues.is_empty(), "{item}");

        let text = heading(&format!("surface1,{item},confiserie:5"));
        assert_eq!(text.lent.refused, [refused(item, fault)]);
        assert_eq!(
            own_targets(&text),
            [(DefRef::Surface(0), vec![AppendTarget::Single(1)])]
        );
        assert_eq!(
            text.lent.overrides[0].targets,
            [(name("confiserie"), AppendTarget::Single(5))]
        );
    }
}

#[test]
fn headings_split_by_a_blank_are_refused_whole() {
    for written in [
        "surface confiserie:5",
        "surface.append confiserie:0-9",
        "surface.append confiserie:0-9,confiserie:!3,7",
        "surface.append1 confiserie:0-9",
        "surface.append\tconfiserie:0-9",
        "surface ../x:5",
    ] {
        let text = heading(written);
        assert_eq!(
            text.lent,
            LentText {
                uses_syntax: true,
                refused: vec![refused(written, LentFault::BlankInHeading)],
                ..LentText::default()
            }
        );
        assert!(own_targets(&text).is_empty() && text.issues.is_empty());
    }
}

/// 相手を指すと読めない項目だけの見出しは、番号の崩れとして残すだけ。
#[test]
fn headings_without_a_readable_lender_stay_unreadable_numbers() {
    for (written, dropped) in [
        ("surface,abc", &["", "abc"][..]),
        ("surface,confiserie:", &["", "confiserie:"]),
        ("surface.append,confiserie:abc", &["", "confiserie:abc"]),
        ("surface.append,confiserie:-1", &["", "confiserie:-1"]),
        ("surface,:5", &["", ":5"]),
        ("surface,a:b:5", &["", "a:b:5"]),
        ("surface abc:x", &[" abc:x"]),
        ("surfaceconfiserie:5", &["confiserie:5"]),
    ] {
        let text = heading(written);
        assert_eq!(text.lent, LentText::default(), "{written}");
        assert!(own_targets(&text).is_empty(), "{written}");
        let dropped: Vec<_> = dropped.iter().map(|t| unreadable(written, t)).collect();
        assert_eq!(text.issues, dropped);
    }
    let written = "surface.append,confiserie:0-9,,confiserie:x";
    let text = heading(written);
    assert_eq!(text.lent.overrides[0].targets.len(), 1);
    assert_eq!(
        text.issues,
        [unreadable(written, ""), unreadable(written, "confiserie:x")]
    );
}

#[test]
fn lent_ranges_share_the_width_cap_with_own_ones() {
    let text = heading("surface.append0-9,confiserie:0-4294967295,confiserie:3");
    assert_eq!(
        text.lent.overrides[0].targets,
        [(name("confiserie"), AppendTarget::Single(3))]
    );
    let [ShellIssue::RangeTooWide { text, .. }] = &text.issues[..] else {
        panic!("{:?}", text.issues);
    };
    assert_eq!(text, "confiserie:0-4294967295");
}

#[test]
fn lent_pictures_keep_the_written_field_and_mark_the_shell() {
    for field in [
        "confiserie:ribbon.png",
        "emo2/master:parts/ribbon.png",
        "confiserie:5",
        "a:b.png",
        "../x:a.png",
    ] {
        for heading in ["surface0", "surface.append0", "surface,confiserie:0"] {
            let text = table(heading, &format!("element0,overlay,{field},3,4"));
            assert!(text.lent.uses_syntax, "{field}");
            assert!(text.lent.refused.is_empty() && text.issues.is_empty());
            let shell = &text.shell;
            let surfaces = shell.surfaces.iter().flat_map(|s| &s.elements);
            let elements: Vec<_> = surfaces
                .chain(shell.appends.iter().flat_map(|a| &a.elements))
                .collect();
            assert_eq!(elements[0].path, ElementPath::new(field.into()));
            assert_eq!((elements[0].x, elements[0].y), (3, 4));
        }
    }
    for field in [r"C:\a.png", "c:/a", "a.png", "5", "confiserie:", ":a.png"] {
        let text = table("surface0", &format!("element0,overlay,{field},0,0"));
        assert_eq!(text.lent, LentText::default(), "{field}");
        assert_eq!(text.shell.surfaces[0].elements[0].path.as_str(), field);
    }
    let text = table(
        "surface0",
        "element0,balloon,a:b,0,0\nanimation0.pattern0,import,a:b.png,0,0,0\ncollisionex0,R,region,a:b.png,1,2,3",
    );
    assert_eq!(text.lent, LentText::default());
}

#[test]
fn a_picture_field_splits_into_the_lender_and_the_picture() {
    for (field, lender, picture) in [
        ("confiserie:ribbon.png", "confiserie", "ribbon.png"),
        ("emo2/master:parts/a.png", "emo2/master", "parts/a.png"),
        ("confiserie:kero.png", "confiserie", "kero.png"),
        ("confiserie:kero.5", "confiserie", "kero.5"),
        ("confiserie: 5", "confiserie", "5"),
        ("confiserie:../a.png", "confiserie", "../a.png"),
        ("c:a.png", "c", "a.png"),
    ] {
        assert_eq!(
            split_lent_picture(field),
            Some((Ok(name(lender)), picture)),
            "{field}"
        );
    }
    assert_eq!(
        split_lent_picture("../x:a.png"),
        Some((Err(LentFault::RelativePath), "a.png"))
    );
    for field in [
        r"C:\a.png",
        "c:/a",
        "C:/x:a.png",
        "a.png",
        "confiserie:",
        ":a.png",
        "a:b:c.png",
    ] {
        assert_eq!(split_lent_picture(field), None, "{field}");
    }
}
