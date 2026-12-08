//! ワークスペース走査の部品（`workspace_scan`）の**自己較正**。
//!
//! ここで縛るのは「走査の部品が正しく動くこと」だけで、実際の違反検知（迂回検知・
//! 1,000 行番人）はこの部品を消費する別の見張りテストが行う。
//!
//! # なぜ較正が要るのか
//!
//! 見張りテストはいずれも「違反が **0 件**なら緑」という形をとる。この形は**道具が壊れていても
//! 緑になる**——列挙が 1 ファイルも拾えていなくても、語の一致規則が何にも当たらなくても、
//! 結果は同じ空集合である。よって次の 3 つを別立てで固定する。
//!
//! 1. 既知の陽性（自前で捕捉先を差す文字列）で `scan_tokens` が確かに 1 件返す。
//! 2. コメントだけの見本では 0 件になる（コメント除去が効いている）。
//! 3. 例外表から 1 件外すと `over_limit` が当該ファイルを返す（例外表が効いている）。
//!
//! あわせて列挙が実行例・統合テスト・兄弟テストファイルの**実在するファイル**を拾うことを
//! 確かめる（被覆が黙って縮まないこと）。
//!
//! # 走査語を逐語で書かない理由
//!
//! 本ファイルは `crates/` の下にあるので、走査の対象そのものでもある。走査語を逐語で置くと
//! ⑴ 迂回検知の見張りが本ファイルを違反として拾い、例外表が較正の見本で膨らむ
//! ⑵ 捕捉サイト計数の母数が動く。
//! そこで見本の中の走査語は `concat!` で 2 片から組み立て、ファイルの字面には現れないようにする。

mod workspace_scan;

use workspace_scan::{
    FileLines, GENERATED_BINDINGS_COUNT, LINE_LIMIT, generated_bindings_paths, line_count,
    needs_left_anchor, over_limit, production_dependencies_on, scan_tokens, skip_dir,
    strip_comments, walk_workspace_sources, workspace_root,
};

/// 走査語（逐語で置かないため 2 片に割る。上の module doc を参照）。
const TOKEN_WITH_DEFAULT: &str = concat!("with_", "default(");
const TOKEN_SET_DEFAULT: &str = concat!("set_", "default(");
const TOKEN_SET_GLOBAL_DEFAULT: &str = concat!("set_global_", "default(");

fn tokens() -> Vec<&'static str> {
    vec![
        TOKEN_WITH_DEFAULT,
        TOKEN_SET_GLOBAL_DEFAULT,
        TOKEN_SET_DEFAULT,
    ]
}

/// 既知の陽性見本: 自前で捕捉先を差す素の呼出が 4 行目にある。
fn positive_fixture() -> String {
    [
        "//! 見本".to_string(),
        "fn body() {".to_string(),
        "    let sub = make_subscriber();".to_string(),
        format!("    tracing::subscriber::{TOKEN_WITH_DEFAULT}sub, || {{}});"),
        "}".to_string(),
    ]
    .join("\n")
}

#[test]
fn scan_tokens_reports_the_known_positive_direct_call_once() {
    let hits = scan_tokens(&positive_fixture(), &tokens());
    assert_eq!(
        hits,
        vec![(4usize, TOKEN_WITH_DEFAULT.to_string())],
        "既知の陽性見本は 4 行目に 1 件だけ出るはず"
    );
}

#[test]
fn scan_tokens_reports_nothing_when_the_same_call_is_only_in_comments() {
    let call = format!("tracing::subscriber::{TOKEN_WITH_DEFAULT}sub, || {{}});");
    let fixture = [
        format!("//! 説明: かつては {call} と書いていた"),
        format!("/// 行 doc: {call}"),
        format!("// 素の {call}"),
        "/* 塊コメント".to_string(),
        format!("   {call}"),
        "*/".to_string(),
        format!("fn body() {{}} // 行末に {call}"),
    ]
    .join("\n");

    assert_eq!(
        scan_tokens(&fixture, &tokens()),
        Vec::new(),
        "コメントの中の走査語は 1 件も出てはいけない"
    );
}

#[test]
fn scan_tokens_anchors_the_token_so_an_identifier_suffix_is_not_a_hit() {
    // 名前の終わりがたまたま走査語と同じ関数（`test_off` ＋ `set_default` ＋開き括弧の形）。
    // アンカーが無いと偽陽性になる。
    let decoy = format!("fn test_off{TOKEN_SET_DEFAULT}) {{}}");
    assert_eq!(
        scan_tokens(&decoy, &tokens()),
        Vec::new(),
        "識別子の途中に現れた走査語は一致してはいけない"
    );

    // 較正の裏側: 語頭がきちんと立っていれば同じ語で 1 件出る（規則が「常に空」ではない）。
    let real = format!("    let g = tracing::subscriber::{TOKEN_SET_DEFAULT}sub);");
    assert_eq!(
        scan_tokens(&real, &tokens()),
        vec![(1usize, TOKEN_SET_DEFAULT.to_string())],
        "語頭が立った呼出は拾えねばならない"
    );
}

#[test]
fn scan_tokens_finds_the_process_wide_variant_as_one_hit() {
    // この見本の 3 語のうち一番長いものが、途中で切れたり分割されたりせず 1 件で出ること。
    // （これは「重なりの規則」ではない——この見本の 3 語はどの 2 語も重ならない。重なりの規則は
    //  `scan_tokens_returns_the_longer_of_two_tokens_that_start_at_the_same_place` と
    //  `scan_tokens_does_not_count_one_call_twice_when_a_longer_token_contains_a_shorter_one` が縛る。）
    let src = format!("    tracing::subscriber::{TOKEN_SET_GLOBAL_DEFAULT}sub).unwrap();");
    assert_eq!(
        scan_tokens(&src, &tokens()),
        vec![(1usize, TOKEN_SET_GLOBAL_DEFAULT.to_string())],
        "プロセス全体へ差す語も 1 件として出るはず"
    );
}

#[test]
fn scan_tokens_returns_the_longer_of_two_tokens_that_start_at_the_same_place() {
    // 2 語が**同じ位置**で当たるのは、一方が他方の接頭辞のときだけ。
    // この見本の 3 語にはその組が無いので、規則を縛るには接頭辞の組を自分で作るしかない。
    // 語の並びは**わざと短い方を先に**渡す——`scan_tokens` 側の長さ降順の並べ替えが
    // 消えると、呼出側の並び順がそのまま結果を決めてしまうことを露出させるため。
    let short = TOKEN_SET_DEFAULT;
    let long = concat!("set_", "default(sub");
    let src = format!("    tracing::subscriber::{TOKEN_SET_DEFAULT}sub, || {{}});");

    assert!(
        long.starts_with(short),
        "この較正は接頭辞の組でなければ意味がない"
    );
    assert_eq!(
        scan_tokens(&src, &[short, long]),
        vec![(1usize, long.to_string())],
        "同じ位置に 2 語が当たるときは長い方を 1 件だけ返すはず（短い方が返ったら並べ替えが死んでいる）"
    );
}

#[test]
fn scan_tokens_does_not_count_one_call_twice_when_a_longer_token_contains_a_shorter_one() {
    // 修飾つきの語と裸の語を両方持つと、1 つの呼出の**内側**で裸の語がもう一度当たる
    //（`::` の直後なのでアンカーは通ってしまう）。当たった語の内側を飛ばさないと 2 件になる。
    let qualified = concat!("subscriber::set_", "default(");
    let bare = TOKEN_SET_DEFAULT;
    let src = format!("    tracing::subscriber::{TOKEN_SET_DEFAULT}sub);");

    assert!(
        qualified.contains(bare) && !qualified.starts_with(bare),
        "この較正は「長い語の内側に短い語が現れる」組でなければ意味がない"
    );
    assert_eq!(
        scan_tokens(&src, &[qualified, bare]),
        vec![(1usize, qualified.to_string())],
        "1 つの呼出が 2 件に数えられてはいけない"
    );
}

#[test]
fn strip_comments_keeps_line_numbers_and_does_not_cut_string_literals() {
    let src = [
        "// 先頭のコメント行".to_string(),
        "fn body() {".to_string(),
        r#"    let url = "http://example.invalid//path"; // 行末コメント"#.to_string(),
        format!("    tracing::subscriber::{TOKEN_WITH_DEFAULT}sub, || {{}});"),
        "}".to_string(),
    ]
    .join("\n");

    let stripped = strip_comments(&src);
    assert_eq!(
        stripped.lines().count(),
        src.lines().count(),
        "コメント除去で行数が変わってはいけない（行番号が狂う）"
    );
    assert!(
        stripped.contains("http://example.invalid//path"),
        "文字列リテラルの中の 2 連斜線をコメントと誤認してはいけない: {stripped}"
    );
    assert!(
        !stripped.contains("行末コメント"),
        "行末コメントは落ちているはず: {stripped}"
    );
    assert_eq!(
        scan_tokens(&src, &tokens()),
        vec![(4usize, TOKEN_WITH_DEFAULT.to_string())],
        "文字列リテラルを含む見本でも行番号は保たれる"
    );
}

#[test]
fn strip_comments_handles_raw_strings_and_nested_block_comments() {
    let src = [
        r##"    let re = r#"// これはコメントではない"#;"##.to_string(),
        "    /* 外 /* 内 */ まだ塊の中 */ let live = 1;".to_string(),
    ]
    .join("\n");

    let stripped = strip_comments(&src);
    assert!(
        stripped.contains("// これはコメントではない"),
        "raw 文字列の中身は残るはず: {stripped}"
    );
    assert!(
        stripped.contains("let live = 1;"),
        "入れ子の塊コメントを正しく閉じられていない: {stripped}"
    );
    assert!(
        !stripped.contains("まだ塊の中"),
        "入れ子の内側で塊コメントを閉じてしまっている: {stripped}"
    );
}

#[test]
fn strip_comments_does_not_confuse_a_lifetime_with_a_char_literal() {
    let src = [
        "fn f<'a>(s: &'a str) -> &'a str { s } // 落ちる".to_string(),
        r#"    let quote = '"'; // これも落ちる"#.to_string(),
        "    let live = 2;".to_string(),
    ]
    .join("\n");

    let stripped = strip_comments(&src);
    assert!(
        !stripped.contains("落ちる"),
        "ライフタイム注記を文字リテラルと誤読してコメント除去が止まっている: {stripped}"
    );
    assert!(
        stripped.contains("let live = 2;"),
        "文字リテラルの中の引用符で文字列状態に入ってしまっている: {stripped}"
    );
}

#[test]
fn line_count_matches_the_newline_definition_used_by_the_inventory() {
    assert_eq!(line_count(""), 0);
    assert_eq!(line_count("a\n"), 1);
    assert_eq!(line_count("a\nb\n"), 2);
    assert_eq!(
        line_count("a\nb"),
        1,
        "末尾に改行が無い行は着手前インベントリと同じく数えない"
    );
    assert_eq!(line_count("a\r\nb\r\n"), 2, "CRLF でも改行の個数は 2");
}

#[test]
fn the_limit_is_the_one_thousand_lines_the_rule_names() {
    // 上限そのものを縛る。下の見本を `LINE_LIMIT` からの**相対**で書くと、閾値を
    // 動かしても assert が一緒に動いて 1 本も赤にならない（見張りが恒真になる穴）。
    // よって見本は逐語の行数で書き、閾値はここで 1 度だけ直に主張する。
    assert_eq!(
        LINE_LIMIT, 1000,
        "1 ファイル 1,000 行は要件 10.1 と structure.md の Unit Tests の節が名指しした値"
    );
}

/// 見本の行数は**逐語**。1618／1006 は実在のファイルで測った
/// 最大と最小の行数、1001 はちょうど 1 行超過、1000 は境界、12 は普通のファイル。
fn sample_files() -> Vec<FileLines> {
    vec![
        FileLines::new("crates/demo/src/huge_tests.rs", 1618),
        FileLines::new("crates/demo/src/big.rs", 1006),
        FileLines::new("crates/demo/src/just_over.rs", 1001),
        FileLines::new("crates/demo/src/exactly_at_limit.rs", 1000),
        FileLines::new("crates/demo/src/small.rs", 12),
    ]
}

#[test]
fn over_limit_is_empty_while_every_known_offender_is_listed() {
    let allow = [
        "crates/demo/src/huge_tests.rs",
        "crates/demo/src/big.rs",
        "crates/demo/src/just_over.rs",
    ];
    assert_eq!(
        over_limit(&sample_files(), &allow),
        Vec::new(),
        "例外表に全件載っていれば違反は 0 件"
    );
}

#[test]
fn over_limit_returns_the_file_that_was_dropped_from_the_allow_list() {
    // 較正: 「0 件なら緑」の検査は道具が壊れていても緑になるので、
    // 例外を 1 件外したときに確かにその 1 件が返ることを固定する。
    let allow = [
        "crates/demo/src/huge_tests.rs",
        "crates/demo/src/just_over.rs",
    ];
    assert_eq!(
        over_limit(&sample_files(), &allow),
        vec![FileLines::new("crates/demo/src/big.rs", 1006)],
        "例外表から外した 1 件だけが返るはず"
    );
}

#[test]
fn over_limit_treats_the_limit_itself_as_within_bounds() {
    let files = vec![
        FileLines::new("crates/demo/src/exactly_at_limit.rs", 1000),
        FileLines::new("crates/demo/src/just_over.rs", 1001),
    ];
    assert_eq!(
        over_limit(&files, &[]),
        vec![FileLines::new("crates/demo/src/just_over.rs", 1001)],
        "1000 ちょうどは超過ではなく 1001 は超過（着手前インベントリの境界と同じ）"
    );
}

/// 列挙が実際に拾わねばならない既知ファイル。
/// 上から「統合テストの入れ子」「実行例」「本番の隣に置いた兄弟テストファイル」「共有 crate 自身」。
const KNOWN_SOURCES: &[&str] = &[
    "crates/areka-ghost/tests/ghost/spine_e2e_test.rs",
    "crates/areka/examples/emo-present/balloon.rs",
    "crates/areka/src/runtime_tests/spine_display_tests.rs",
    "crates/log-capture-kit/tests/capture_calibration_test.rs",
];

#[test]
fn walk_includes_examples_integration_tests_and_sibling_test_files() {
    let found = walk_workspace_sources();
    assert!(
        found.len() > 500,
        "列挙が極端に少ない＝走査が空振りしている疑い: {} 件",
        found.len()
    );
    for known in KNOWN_SOURCES {
        assert!(
            found.iter().any(|p| p == known),
            "列挙に既知ファイルが含まれていない: {known}"
        );
    }
}

#[test]
fn walk_does_not_vacuously_contain_everything() {
    // 較正: 上の検査が「何を渡しても真」で通っていないことを示す。
    let found = walk_workspace_sources();
    assert!(
        !found
            .iter()
            .any(|p| p == "crates/areka/src/this_file_does_not_exist.rs"),
        "存在しないパスが列挙に現れている＝比較が壊れている"
    );
}

#[test]
fn walk_stays_inside_crates_and_skips_only_build_output() {
    let root = workspace_root();
    for path in walk_workspace_sources() {
        assert!(path.ends_with(".rs"), "拡張子が .rs でない: {path}");
        assert!(path.starts_with("crates/"), "走査範囲の外: {path}");
        assert!(
            !path.contains('\\'),
            "区切り文字が正規化されていない: {path}"
        );
        // `target` の段に入ってよいのは、親に `Cargo.toml` が無いとき（モジュールのフォルダ）だけ。
        let segments: Vec<&str> = path.split('/').collect();
        for (at, segment) in segments.iter().enumerate() {
            if *segment == "target" && at + 1 < segments.len() {
                let parent = root.join(segments[..at].join("/"));
                assert!(
                    !parent.join("Cargo.toml").is_file(),
                    "ビルドの出力を拾っている: {path}"
                );
            }
        }
    }
}

#[test]
fn only_a_target_next_to_a_manifest_is_skipped() {
    assert!(
        skip_dir("target", true),
        "Cargo.toml の隣の target はビルドの出力なので飛ばす"
    );
    assert!(
        !skip_dir("target", false),
        "モジュールを割った target フォルダを飛ばすと、割ったファイルが見張りから黙って消える"
    );
    for name in ["vendors", ".git"] {
        assert!(
            !skip_dir(name, true),
            "{name} は名前だけで飛ばさない（走査は crates/ から始まる）"
        );
    }
}

/// コメント除去の枝ごとに「走る行」と「隠れる行」を対で縛る（表の 1 行が 1 つの枝）。
///
/// どの行も、リテラルの中に `//` を置き、その後ろに走るコードと本物の行末コメントを置く。
/// 枝が壊れるとリテラルが早く閉じて（または閉じずに）、走るコードが消えるか隠れる行が残る。
#[test]
fn strip_comments_keeps_code_after_every_literal_kind() {
    // (枝, 入力, 走る行, 隠れる行)
    let rows: [(&str, &str, &str, &str); 6] = [
        (
            "# 付きで中に引用符を含む生の文字列",
            r##"let s = r#"a "// b"#; live_raw(); // hidden_raw"##,
            "live_raw();",
            "hidden_raw",
        ),
        (
            "逃がした引用符",
            r#"let s = "a \" // b"; live_escape(); // hidden_escape"#,
            "live_escape();",
            "hidden_escape",
        ),
        (
            "バイト文字列",
            r#"let s = b"a // b"; live_byte(); // hidden_byte"#,
            "live_byte();",
            "hidden_byte",
        ),
        (
            "# 付きのバイトの生の文字列",
            r##"let s = br#"a "// b"#; live_raw_byte(); // hidden_raw_byte"##,
            "live_raw_byte();",
            "hidden_raw_byte",
        ),
        (
            "逃がした単引用符の文字",
            r#"let c = ('\'','"'); live_char(); // hidden_char"#,
            "live_char();",
            "hidden_char",
        ),
        (
            "CRLF の行をまたぐ文字列",
            "let s = \"a\r\n// b\"; live_crlf(); // hidden_crlf\r\nnext_line();\r\n",
            "live_crlf();",
            "hidden_crlf",
        ),
    ];
    for (branch, src, live, hidden) in rows {
        let stripped = strip_comments(src);
        assert!(
            stripped.contains(live),
            "{branch}: 走るコードが消えている: {stripped:?}"
        );
        assert!(
            !stripped.contains(hidden),
            "{branch}: 行末コメントが残っている: {stripped:?}"
        );
        assert_eq!(
            stripped.matches('\n').count(),
            src.matches('\n').count(),
            "{branch}: 改行の数が変わった（行番号が狂う）: {stripped:?}"
        );
    }
}

#[test]
fn walk_result_is_sorted_and_free_of_duplicates() {
    let found = walk_workspace_sources();
    let mut sorted = found.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        found, sorted,
        "列挙は昇順・重複無しで返るはず（失敗の再現性のため）"
    );
}

/// 較正: 本番依存表の抽出は**引数のクレート名**で答えを変える。
///
/// 引数がただの飾りだと
/// 「どの名前を渡しても同じ答え」になるので、同じ見本に 2 つの名前を渡して**違う答え**が
/// 返ることを固定する。
#[test]
fn production_dependencies_on_answers_for_the_crate_name_it_is_given() {
    let src = "[package]
name = \"demo\"

[dependencies]
sample-ghost-kit = { path = \"../sample-ghost-kit\" }
";

    let hit = production_dependencies_on(src, "sample-ghost-kit");
    assert_eq!(hit.len(), 1, "渡した名前の依存は拾うはず: {hit:?}");
    assert_eq!(hit[0].line, 5, "行番号は元の manifest のもの");

    assert_eq!(
        production_dependencies_on(src, "log-capture-kit"),
        Vec::new(),
        "渡していない名前の依存を拾ってはいけない（引数が飾りになっている）"
    );

    // `_` 表記の別名も同じ名前として拾う（`-` を `_` に置いた形）。
    let underscore = "[dependencies]
demo = { package = \"sample_ghost_kit\" }
";
    assert_eq!(
        production_dependencies_on(underscore, "sample-ghost-kit").len(),
        1,
        "`_` 表記の名前を拾えていない"
    );
}

/// 較正: TOML のコメント除去は**開いた引用符の種類**を覚え、`"…"` の中の逃がしを飛ばす。
///
/// 取り違えると引用符の内側の `#` で行が切れ、依存の行が消えて本番依存の見張りが見逃す。
#[test]
fn a_hash_inside_a_quoted_value_with_the_other_quote_is_not_a_comment() {
    for value in [
        r#""https://x/it's#v""#,
        r##"'https://x/a"#v'"##,
        r##""https://x/a\"#v""##,
    ] {
        let src =
            format!("[dependencies]\ndemo = {{ git = {value}, package = \"log-capture-kit\" }}\n");
        assert_eq!(
            production_dependencies_on(&src, "log-capture-kit").len(),
            1,
            "引用符の取り違えで行が切れている: {value}"
        );
    }
}

/// 左端のアンカーは**識別子で始まる語にだけ**効く。
///
/// 区切り文字から始まる語（＝「名前を継ぎ足した形」だけを狙う語）にまでアンカーを
/// 適用すると、直前が識別子文字である限り絶対に当たらない恒真の走査語になる。
/// 検体パスの見張り（`sample_path_guard_test.rs`）の ⑷ がこの形の語を持つ。
#[test]
fn scan_tokens_anchors_only_tokens_that_start_with_an_identifier_char() {
    // 区切りから始まる語: 直前が識別子文字でも当たる。
    let sep_token = "/name\"";
    assert_eq!(
        scan_tokens(
            "    let p = root.join(\"ghost/emo2/name\");\n",
            &[sep_token]
        ),
        vec![(1usize, sep_token.to_string())],
        "区切りから始まる語がアンカーで潰されている（恒真の走査語になる）"
    );
    assert!(!needs_left_anchor(sep_token));

    // 識別子から始まる語: 従来どおりアンカーが効く。
    let ident_token = "name(";
    assert_eq!(
        scan_tokens("    let p = filename(1);\n", &[ident_token]),
        Vec::new(),
        "識別子で始まる語のアンカーが外れている（末尾がたまたま同じ助走関数を拾う）"
    );
    assert_eq!(
        scan_tokens("    let p = name(1);\n", &[ident_token]),
        vec![(1usize, ident_token.to_string())],
        "対の陽性が当たらない＝上の 0 件は何も意味しない"
    );
    assert!(needs_left_anchor(ident_token));
}

/// 生成物の一覧は宣言した数と合い、載る道はすべて列挙に現れる（例外が黙って増えも空振りもしない）。
#[test]
fn generated_bindings_match_the_declared_count_and_all_exist() {
    let generated = generated_bindings_paths();
    assert_eq!(
        generated.len(),
        GENERATED_BINDINGS_COUNT,
        "指示書の出力先の数が宣言と食い違う。指示書を足したら GENERATED_BINDINGS_COUNT も直すこと: {generated:?}"
    );
    let walked = walk_workspace_sources();
    let missing: Vec<&String> = generated
        .iter()
        .filter(|p| !p.starts_with("crates/") || walked.binary_search(p).is_err())
        .collect();
    assert!(
        missing.is_empty(),
        "指示書の出力先に生成物が無い（束縛を作り直していないか、道が化けている）: {missing:?}"
    );
}
