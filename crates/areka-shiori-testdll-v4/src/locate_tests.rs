use super::*;

fn c(path: &str, fp: Option<&str>) -> (PathBuf, Option<String>) {
    (PathBuf::from(path), fp.map(str::to_owned))
}

/// cargo 1.100 の実物の記録の形（数は 11-13 の実測）：deps の u64 は指紋のファイルの hex を小さい桁から読んだもの。
#[test]
fn linked_fingerprint_matches_the_fingerprint_file_form() {
    let json = r#"{"rustc":1,"deps":[[3713217444090848635,"shiori_abi",false,1],[10308109417370294510,"shiori_v4",false,1663381338026695859]]}"#;
    assert_eq!(
        linked_fingerprint(json).as_deref(),
        Some("b35c189383841517")
    );
    assert_eq!(linked_fingerprint(r#"{"deps":[]}"#), None);
}

#[test]
fn pick_takes_the_one_with_the_linked_fingerprint() {
    let got = pick(
        "aa",
        vec![
            c("old/out/a.dll", Some("bb")),
            c("new/out/a.dll", Some("aa")),
            c("bad/out/a.dll", None),
        ],
    );
    assert_eq!(got, Ok(PathBuf::from("new/out/a.dll")));
}

#[test]
fn pick_refuses_none_or_several() {
    assert!(pick("aa", vec![c("old/out/a.dll", Some("bb"))]).is_err());
    assert!(pick("aa", vec![]).is_err());
    assert!(
        pick(
            "aa",
            vec![c("x/out/a.dll", Some("aa")), c("y/out/a.dll", Some("aa"))]
        )
        .is_err()
    );
}
