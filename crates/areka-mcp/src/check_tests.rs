//! `check` の決定論テスト（10 本の定義を使う）。

use serde_json::{Map, Value, json};

use super::{as_integer, check_arguments};
use crate::testkit::obj;

/// 手書きの schema。必須は `name`（string）と `ghost_name`（string）。他の欄は任意。
fn schema() -> Map<String, Value> {
    obj(json!({
        "type": "object",
        "properties": {
            "ghost_name": { "type": "string" },
            "name": { "type": "string" },
            "flag": { "type": "boolean" },
            "count": { "type": "integer" },
            "refs": { "type": "array", "items": { "type": "string" } },
            "loose": { "type": "array" },
            "other": { "type": "number" }
        },
        "required": ["name", "ghost_name"]
    }))
}

fn check(args: Value) -> Result<(), String> {
    check_arguments(&schema(), &obj(args))
}

/// 規則の表。`Ok` か、`Err` の理由の文そのもの。
#[test]
fn rules_table() {
    let missing_name = Err("missing required argument: name".to_owned());
    let cases: Vec<(&str, Value, Result<(), String>)> = vec![
        (
            "全部ある",
            json!({"ghost_name": "a", "name": "b", "flag": true, "count": -3, "refs": ["x", "y"], "loose": [1, "z"]}),
            Ok(()),
        ),
        // 必須
        ("必須の欠落", json!({}), missing_name.clone()),
        ("null の必須", json!({"name": null}), missing_name.clone()),
        // ghost_name の欠落・null は通る
        ("ghost_name の欠落", json!({"name": "b"}), Ok(())),
        (
            "ghost_name が null",
            json!({"name": "b", "ghost_name": null}),
            Ok(()),
        ),
        // 余計な欄は見ない
        ("余計な欄", json!({"name": "b", "extra": {"x": 1}}), Ok(())),
        // null の任意の欄は省略と同じ
        (
            "null の任意の欄",
            json!({"name": "b", "flag": null, "count": null, "refs": null}),
            Ok(()),
        ),
        // 型
        (
            "string に数",
            json!({"name": 1}),
            Err("argument name must be string".to_owned()),
        ),
        (
            "boolean に文字列",
            json!({"name": "b", "flag": "true"}),
            Err("argument flag must be boolean".to_owned()),
        ),
        (
            "integer に 1.5",
            json!({"name": "b", "count": 1.5}),
            Err("argument count must be integer".to_owned()),
        ),
        (
            "integer に文字列",
            json!({"name": "b", "count": "1"}),
            Err("argument count must be integer".to_owned()),
        ),
        (
            "integer に i64 を超える数",
            json!({"name": "b", "count": u64::MAX}),
            Err("argument count must be integer".to_owned()),
        ),
        (
            "integer に 1.0 は通る",
            json!({"name": "b", "count": 1.0}),
            Ok(()),
        ),
        (
            "array に文字列",
            json!({"name": "b", "refs": "x"}),
            Err("argument refs must be array".to_owned()),
        ),
        (
            "array の要素違反",
            json!({"name": "b", "refs": ["x", 2]}),
            Err("argument refs must be array of string".to_owned()),
        ),
        (
            "array の要素が null",
            json!({"name": "b", "refs": [null]}),
            Err("argument refs must be array of string".to_owned()),
        ),
        (
            "items の無い array は要素を見ない",
            json!({"name": "b", "loose": [1, null]}),
            Ok(()),
        ),
        // 未知の type は見ない
        ("未知の type", json!({"name": "b", "other": "x"}), Ok(())),
        // 必須 → 型 の順
        (
            "必須が型より先",
            json!({"count": "x"}),
            missing_name.clone(),
        ),
    ];
    for (label, args, want) in cases {
        assert_eq!(check(args), want, "{label}");
    }
}

/// 必須の欄は `required` の並び順で最初の欠落を返す。
#[test]
fn first_missing_follows_required_order() {
    let s = obj(json!({
        "properties": {"a": {"type": "string"}, "b": {"type": "string"}},
        "required": ["b", "a"]
    }));
    assert_eq!(
        check_arguments(&s, &Map::new()),
        Err("missing required argument: b".to_owned())
    );
}

/// `required`・`properties` の無い schema は何でも通す（`properties` に無い欄は見ない）。
#[test]
fn empty_schema_accepts_anything() {
    assert_eq!(
        check_arguments(&Map::new(), &obj(json!({"x": 1, "y": null}))),
        Ok(())
    );
}

/// `enum` の検査。並びの外は断り、並びの中・`null`・省略は通す。型の誤りが先に返る。
#[test]
fn enum_table() {
    let s = obj(json!({
        "properties": {
            "layer": { "type": "string", "enum": ["app", "ghost", "shell", "balloon"] },
            "mixed": { "enum": [1, true, "a", null] }
        }
    }));
    let layer_reason = "argument layer must be one of app, ghost, shell, balloon";
    let cases: Vec<(&str, Value, Result<(), String>)> = vec![
        (
            "並びの外",
            json!({"layer": "system"}),
            Err(layer_reason.to_owned()),
        ),
        (
            "大文字は外",
            json!({"layer": "Ghost"}),
            Err(layer_reason.to_owned()),
        ),
        ("並びの中", json!({"layer": "shell"}), Ok(())),
        ("null", json!({"layer": null}), Ok(())),
        ("省略", json!({}), Ok(())),
        (
            "型の誤りが先",
            json!({"layer": 1}),
            Err("argument layer must be string".to_owned()),
        ),
        ("文字列でない並びの中", json!({"mixed": true}), Ok(())),
        (
            "文字列でない並びの外",
            json!({"mixed": 2}),
            Err("argument mixed must be one of 1, true, a, null".to_owned()),
        ),
    ];
    for (label, args, want) in cases {
        let got = check_arguments(&s, &obj(args));
        if let Err(reason) = &got {
            assert!(
                !reason.starts_with("failed to deserialize parameters:"),
                "{label}"
            );
        }
        assert_eq!(got, want, "{label}");
    }
}

/// SSP と同じ 10 本と `check_script` の定義に `enum` は無い（検査を足しても答えは変わらない）。
#[test]
fn eleven_definitions_have_no_enum() {
    let mut schemas = table_schemas();
    schemas.extend(
        crate::tools::OWN_TABLE
            .iter()
            .map(|(definition, _, _)| {
                let spec = crate::tools::spec_from_definition(definition).expect("定義が読める");
                (spec.name, spec.input_schema)
            })
            .filter(|(name, _)| name == "check_script"),
    );
    assert_eq!(schemas.len(), 11);
    let enums: Vec<String> = schemas
        .iter()
        .flat_map(|(tool, schema)| {
            let props = schema.get("properties").and_then(Value::as_object);
            props
                .into_iter()
                .flatten()
                .filter(|(_, prop)| {
                    prop.get("enum").is_some() || prop["items"].get("enum").is_some()
                })
                .map(move |(name, _)| format!("{tool}.{name}"))
        })
        .collect();
    assert_eq!(enums, Vec::<String>::new());
}

/// オブジェクトの欄。値の型は `additionalProperties.type` で調べ、省略と `null` は通す。
#[test]
fn object_table() {
    let s = obj(json!({
        "properties": {
            "passthru": { "type": "object", "additionalProperties": { "type": "string" } },
            "loose": { "type": "object" }
        }
    }));
    let not_object = Err("argument passthru must be object".to_owned());
    let not_string = Err("argument passthru must be object of string".to_owned());
    let cases: Vec<(&str, Value, Result<(), String>)> = vec![
        ("省略", json!({}), Ok(())),
        ("null の引数", json!({"passthru": null}), Ok(())),
        ("空", json!({"passthru": {}}), Ok(())),
        (
            "文字列の値",
            json!({"passthru": {"a": "x", "b": ""}}),
            Ok(()),
        ),
        ("文字列", json!({"passthru": "a"}), not_object.clone()),
        ("配列", json!({"passthru": ["a"]}), not_object),
        (
            "数の値",
            json!({"passthru": {"a": "x", "b": 1}}),
            not_string.clone(),
        ),
        ("null の値", json!({"passthru": {"a": null}}), not_string),
        (
            "additionalProperties の無い object は値を見ない",
            json!({"loose": {"a": 1, "b": null}}),
            Ok(()),
        ),
    ];
    for (label, args, want) in cases {
        assert_eq!(check_arguments(&s, &obj(args)), want, "{label}");
    }
}

/// `as_integer` の読み方。
#[test]
fn as_integer_table() {
    let two53 = 9_007_199_254_740_992_i64; // 2^53
    let cases: Vec<(Value, Option<i64>)> = vec![
        (json!(0), Some(0)),
        (json!(-7), Some(-7)),
        (json!(i64::MAX), Some(i64::MAX)),
        (json!(i64::MIN), Some(i64::MIN)),
        (json!(1.0), Some(1)),
        (json!(-2.0), Some(-2)),
        (json!(-0.0), Some(0)),
        (json!(two53 as f64), Some(two53)),
        (json!(-(two53 as f64)), Some(-two53)),
        (json!(2.0 * two53 as f64), None),
        (json!(1.5), None),
        (json!(u64::MAX), None),
        (json!(i64::MAX as u64 + 1), None),
        (json!(1e300), None),
        (json!("1"), None),
        (json!(true), None),
        (Value::Null, None),
        (json!([1]), None),
    ];
    for (v, want) in cases {
        assert_eq!(as_integer(&v), want, "{v}");
    }
}

// ---- 10 本の定義に対する検査。定義は `tools::TABLE` から読む（保存した JSON は読まない）。

/// 1 本の定義の (ツール名, inputSchema)。
fn table_schemas() -> Vec<(String, Map<String, Value>)> {
    crate::tools::TABLE
        .iter()
        .map(|(definition, _)| {
            let spec = crate::tools::spec_from_definition(definition).expect("定義が読める");
            (spec.name, spec.input_schema)
        })
        .collect()
}

/// 欄の型に合う値。
fn valid_value(prop: &Value) -> Value {
    match prop["type"].as_str() {
        Some("string") => json!("x"),
        Some("boolean") => json!(true),
        Some("integer") => json!(1),
        Some("array") => json!(["a"]),
        other => panic!("定義に想定外の type: {other:?}"),
    }
}

/// 欄の型に合わない値と、そのときの理由の文。
fn wrong_values(name: &str, prop: &Value) -> Vec<(Value, String)> {
    let must = |ty: &str| format!("argument {name} must be {ty}");
    match prop["type"].as_str() {
        Some("string") => vec![(json!(1), must("string")), (json!(["x"]), must("string"))],
        Some("boolean") => vec![
            (json!("true"), must("boolean")),
            (json!(1), must("boolean")),
        ],
        Some("integer") => vec![
            (json!(1.5), must("integer")),
            (json!("1"), must("integer")),
            (json!(u64::MAX), must("integer")),
            (json!(true), must("integer")),
        ],
        Some("array") => vec![
            (json!("a"), must("array")),
            (json!([1]), must("array of string")),
            (json!(["a", null]), must("array of string")),
        ],
        other => panic!("定義に想定外の type: {other:?}"),
    }
}

fn names(list: Option<&Value>) -> Vec<String> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|v| v.as_str().expect("required は文字列").to_owned())
        .collect()
}

/// 10 本それぞれの定義を読み、欄が全部ある・必須の欄が無い・`null` の必須の欄・
/// 欄ごとの型違い・`null` の任意の欄・余計な欄・`1.0` を検査に通す。理由の文は逐語で比べる。
#[test]
fn ten_definitions_table() {
    let schemas = table_schemas();
    assert_eq!(schemas.len(), 10);
    for (tool, schema) in &schemas {
        let empty = Map::new();
        let props = schema
            .get("properties")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let required = names(schema.get("required"));
        let full: Map<String, Value> = props
            .iter()
            .map(|(k, p)| (k.clone(), valid_value(p)))
            .collect();
        // （場合の名前・引数・期待する検査の結果）
        type Case = (String, Map<String, Value>, Result<(), String>);
        let mut cases: Vec<Case> = Vec::new();
        let with = |k: &str, v: Value| {
            let mut a = full.clone();
            a.insert(k.to_owned(), v);
            a
        };

        cases.push(("全部ある".into(), full.clone(), Ok(())));
        cases.push((
            "余計な欄".into(),
            with("no_such_field", json!({"x": 1})),
            Ok(()),
        ));
        for name in required.iter().filter(|n| *n != "ghost_name") {
            let missing = Err(format!("missing required argument: {name}"));
            let mut absent = full.clone();
            absent.remove(name);
            cases.push((format!("{name} が無い"), absent, missing.clone()));
            cases.push((format!("{name} が null"), with(name, Value::Null), missing));
        }
        for (name, prop) in props {
            if !required.contains(name) || name == "ghost_name" {
                cases.push((format!("{name} が null"), with(name, Value::Null), Ok(())));
            }
            for (bad, reason) in wrong_values(name, prop) {
                cases.push((format!("{name} に {bad}"), with(name, bad), Err(reason)));
            }
            if prop["type"] == "integer" {
                cases.push((format!("{name} に 1.0"), with(name, json!(1.0)), Ok(())));
            }
        }

        // 空回りでないこと: 全部ある・余計な欄の 2 つに加え、欄ごとに 1 つ以上の型違いがある。
        assert!(cases.len() >= 2 + props.len(), "{tool}: {}", cases.len());
        for (label, args, want) in cases {
            assert_eq!(check_arguments(schema, &args), want, "{tool} {label}");
        }
    }
}

/// 表のどの欄を調べたかの釘。必須の欄（`ghost_name` を除く）は 4 本だけ、
/// `array` の欄は `raise_event` の `references` と `dump_balloon` の `hide` だけ、欄の無いツールは `get_active_ghost_list` だけ。
#[test]
fn ten_definitions_cover_the_named_fields() {
    let mut required = Vec::new();
    let mut arrays = Vec::new();
    let mut no_props = Vec::new();
    for (tool, schema) in table_schemas() {
        for name in names(schema.get("required")) {
            if name != "ghost_name" {
                required.push(format!("{tool}.{name}"));
            }
        }
        let props = schema.get("properties").and_then(Value::as_object);
        if props.is_none_or(Map::is_empty) {
            no_props.push(tool.clone());
        }
        for (name, prop) in props.into_iter().flatten() {
            if prop["type"] == "array" {
                arrays.push(format!("{tool}.{name}"));
            }
        }
    }
    assert_eq!(
        required,
        [
            "get_property.property_name",
            "sakurascript.script",
            "raise_event.event",
            "reload.target"
        ]
    );
    assert_eq!(arrays, ["raise_event.references", "dump_balloon.hide"]);
    assert_eq!(no_props, ["get_active_ghost_list"]);
}

/// `get_expression_table` の `ghost_name` は `required` に載っているが、無くても `null` でも通る。
#[test]
fn get_expression_table_without_ghost_name_passes() {
    let (_, schema) = table_schemas()
        .into_iter()
        .find(|(name, _)| name == "get_expression_table")
        .expect("表に在る");
    assert!(names(schema.get("required")).contains(&"ghost_name".to_owned()));
    assert_eq!(check_arguments(&schema, &Map::new()), Ok(()));
    assert_eq!(
        check_arguments(&schema, &obj(json!({"ghost_name": null}))),
        Ok(())
    );
}
