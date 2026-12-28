use super::*;
use crate::time::testing::{delta_ms, ms};

#[test]
fn barrier_kind_clone_debug_partial_eq() {
    let barrier = BarrierKind::WaitForInput;
    let clone = barrier.clone();
    assert_eq!(barrier, clone);
    let debug = format!("{:?}", barrier);
    assert!(debug.contains("WaitForInput"));
}

#[test]
fn cue_payload_from_conversions() {
    let cmd = CueCommand::Text("test".into());
    let payload: CuePayload = cmd.into();
    assert!(matches!(payload, CuePayload::Command(CueCommand::Text(_))));

    let barrier = BarrierKind::WaitForInput;
    let payload: CuePayload = barrier.into();
    assert!(matches!(payload, CuePayload::Barrier(_)));
}

#[test]
fn domain_types_serde_roundtrip() {
    let actor = ActorKey::from("sakura");
    let json = serde_json::to_string(&actor).unwrap();
    let parsed: ActorKey = serde_json::from_str(&json).unwrap();
    assert_eq!(actor, parsed);

    let target = CueTarget::Balloon;
    let json = serde_json::to_string(&target).unwrap();
    let parsed: CueTarget = serde_json::from_str(&json).unwrap();
    assert_eq!(target, parsed);

    let cmd = CueCommand::Text("hello".into());
    let json = serde_json::to_string(&cmd).unwrap();
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(cmd, parsed);

    let barrier = BarrierKind::WaitForChoice {
        timeout: Some(delta_ms(3000)),
    };
    let json = serde_json::to_string(&barrier).unwrap();
    let parsed: BarrierKind = serde_json::from_str(&json).unwrap();
    assert_eq!(barrier, parsed);
}

#[test]
fn cue_command_newline_serde_roundtrip() {
    let cmd = CueCommand::NewLine { ratio: 1.5 };
    let json = serde_json::to_string(&cmd).unwrap();
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(cmd, parsed);
}

#[test]
fn cue_command_balloon_surface_serde_roundtrip() {
    let cmd = CueCommand::BalloonSurface { key: "2".into() };
    let json = serde_json::to_string(&cmd).unwrap();
    // externally tagged で additive（既存 variant のワイヤ形は不変）。
    assert_eq!(json, r#"{"BalloonSurface":{"key":"2"}}"#);
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(cmd, parsed);

    // 名前形・非表示センチネルも不透明のまま忠実にラウンドトリップする。
    for key in ["バルーン１", "-1", "10"] {
        let cmd = CueCommand::BalloonSurface { key: key.into() };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: CueCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(cmd, parsed, "BalloonSurface(key={key:?}) must roundtrip");
    }
}

/// `Cursor`（カーソル位置指定 `\_l` の不透明転写）の additive 追加檻。
///
/// - x・y は**記述通りの不透明 String**であり、単位付き（`5em`/`2lh`/`50%`）・裸数値・
///   相対（`@` 前置）・空（省略）の区別を失わず往復する（dola は換算/解決しない）。
/// - externally tagged で additive（既存 variant のワイヤ形は不変）。
#[test]
fn cue_command_cursor_serde_roundtrip() {
    // 代表形: 単位付き。ワイヤ形は**バイト同一**に固定。
    let cmd = CueCommand::Cursor {
        x: "5em".into(),
        y: "2lh".into(),
    };
    let json = serde_json::to_string(&cmd).unwrap();
    assert_eq!(json, r#"{"Cursor":{"x":"5em","y":"2lh"}}"#);
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(cmd, parsed);

    // 双方空（省略）の区別を保つ——空でも欠落させず忠実に往復する。
    let empty = CueCommand::Cursor {
        x: "".into(),
        y: "".into(),
    };
    let json = serde_json::to_string(&empty).unwrap();
    assert_eq!(json, r#"{"Cursor":{"x":"","y":""}}"#);
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(empty, parsed);
    // 空は代表形と別物（区別保持）。
    assert_ne!(empty, cmd);

    // 裸数値・相対（`@` 前置）・%・片側空のいずれも不透明のまま忠実に往復する。
    for (x, y) in [
        ("50", "100"),  // 裸数値
        ("@10", "@-5"), // 相対（`@` 前置）
        ("50%", "25%"), // パーセント
        ("5em", ""),    // 片側のみ空（区別保持）
        ("", "2lh"),    // もう片側のみ空
    ] {
        let cmd = CueCommand::Cursor {
            x: x.into(),
            y: y.into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: CueCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(
            cmd, parsed,
            "Cursor(x={x:?}, y={y:?}) must roundtrip opaquely"
        );
    }
}

/// `Wait`（純粋な待ち）・`ClearAll`（全スコープ消去）の additive 追加檻。
///
/// 両者は unit variant ゆえ externally tagged のワイヤ形は裸の文字列
/// （`"Wait"` / `"ClearAll"`）になる。
#[test]
fn cue_command_wait_and_clear_all_serde_roundtrip() {
    for (cmd, wire) in [
        (CueCommand::Wait, r#""Wait""#),
        (CueCommand::ClearAll, r#""ClearAll""#),
    ] {
        let json = serde_json::to_string(&cmd).unwrap();
        assert_eq!(json, wire, "{cmd:?} は unit variant のワイヤ形を持つ");
        let parsed: CueCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(cmd, parsed, "{cmd:?} は往復で同一へ復元される");
    }
}

/// `Clear`（対象スコープのみ消去）と `ClearAll`（全スコープ消去）は峻別される
/// 別コマンドであり、ワイヤ上でも取り違えられない。
#[test]
fn clear_and_clear_all_are_distinct_commands() {
    assert_ne!(CueCommand::Clear, CueCommand::ClearAll);
    assert_ne!(
        serde_json::to_string(&CueCommand::Clear).unwrap(),
        serde_json::to_string(&CueCommand::ClearAll).unwrap()
    );

    // 一方のワイヤ形が他方へ deserialize されることはない。
    let parsed: CueCommand = serde_json::from_str(r#""Clear""#).unwrap();
    assert_eq!(parsed, CueCommand::Clear);
    let parsed: CueCommand = serde_json::from_str(r#""ClearAll""#).unwrap();
    assert_eq!(parsed, CueCommand::ClearAll);
}

/// `Wait` は action を持たない（unit variant）——時間は envelope `duration` が担う
/// （payload 埋め込みでなく envelope）。ワイヤ形にも duration は現れない。
#[test]
fn wait_carries_no_action_and_time_lives_in_envelope_duration() {
    // Wait 単体のワイヤ形に時間値は含まれない（payload は裸の "Wait" のみ）。
    assert_eq!(
        serde_json::to_string(&CueCommand::Wait).unwrap(),
        r#""Wait""#
    );

    // 待ち時間は envelope 側 `Cue.duration` が保持する。
    let cue = Cue {
        actor: ActorKey::from("0"),
        start_time: ms(1000),
        payload: CueCommand::Wait.into(),
        duration: ms(500),
    };
    let parsed: Cue = serde_json::from_str(&serde_json::to_string(&cue).unwrap()).unwrap();
    assert_eq!(parsed.payload, CueCommand::Wait.into());
    assert_eq!(parsed.start_time, ms(1000));
    assert_eq!(
        parsed.duration,
        ms(500),
        "Wait の時間は envelope duration が担う"
    );
}

/// 既存 7 variant のワイヤ形が Wait/ClearAll の additive 追加後も**完全に不変**である
/// ことを、期待 JSON リテラルで固定する。
///
/// Choice の期待 JSON は `references` キーを持たない（`references: vec![]`
/// が `skip_serializing_if = "Vec::is_empty"` で消える形）ため、本檻は references 追加**後**の
/// 7-variant バイト同一も固定する。
#[test]
fn existing_seven_variants_wire_forms_are_unchanged_by_additive_extension() {
    let expected: Vec<(CueCommand, &str)> = vec![
        (CueCommand::Text("hello".into()), r#"{"Text":"hello"}"#),
        (CueCommand::Clear, r#""Clear""#),
        (
            CueCommand::Emote {
                key: "smile".into(),
            },
            r#"{"Emote":{"key":"smile"}}"#,
        ),
        (
            CueCommand::Choice {
                id: "yes".into(),
                text: "はい".into(),
                references: vec![],
            },
            r#"{"Choice":{"id":"yes","text":"はい"}}"#,
        ),
        (
            CueCommand::Custom {
                command: "fade".into(),
                params: DynamicValue::Null,
            },
            r#"{"Custom":{"command":"fade","params":null}}"#,
        ),
        (
            CueCommand::NewLine { ratio: 1.0 },
            r#"{"NewLine":{"ratio":1.0}}"#,
        ),
        (
            CueCommand::BalloonSurface { key: "2".into() },
            r#"{"BalloonSurface":{"key":"2"}}"#,
        ),
    ];
    assert_eq!(expected.len(), 7, "既存 variant は 7 種");

    for (cmd, wire) in expected {
        let json = serde_json::to_string(&cmd).unwrap();
        assert_eq!(
            json, wire,
            "{cmd:?} のワイヤ形は additive 拡張後も不変でなければならない"
        );
        let parsed: CueCommand = serde_json::from_str(wire).unwrap();
        assert_eq!(parsed, cmd, "既存ワイヤ形の資産は従来どおり読める");
    }
}

/// `Choice.references` の additive 拡張檻。
///
/// - (a) references 空のシリアライズ形は現行と**バイト同一**（`references` キーが現れない
///   ＝`skip_serializing_if = "Vec::is_empty"`）。既存ワイヤ形不変の直接証跡。
/// - (b) references ありは `references` キー付きで往復する（欠落させず記述順を保つ）。
/// - (c) `references` を持たない旧 JSON 資産は `default` により空 vec へ復元される（後方互換）。
#[test]
fn choice_references_additive_wire_form() {
    // (a) 空 references は現行とバイト同一（キーが現れない）。
    let empty = CueCommand::Choice {
        id: "OnYes".into(),
        text: "はい".into(),
        references: vec![],
    };
    assert_eq!(
        serde_json::to_string(&empty).unwrap(),
        r#"{"Choice":{"id":"OnYes","text":"はい"}}"#,
        "references 空のシリアライズ形は現行とバイト同一（references キーは skip される）"
    );

    // (b) references ありはキー付きで往復し、記述順を保つ。
    let with_refs = CueCommand::Choice {
        id: "OnYes".into(),
        text: "はい".into(),
        references: vec!["r0".into(), "r1".into()],
    };
    let json = serde_json::to_string(&with_refs).unwrap();
    assert_eq!(
        json, r#"{"Choice":{"id":"OnYes","text":"はい","references":["r0","r1"]}}"#,
        "references ありは references キー付きで記述順を保ってシリアライズされる"
    );
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, with_refs, "references ありは往復で同一へ復元される");

    // (c) references を持たない旧 JSON は default で空 vec へ復元される。
    let legacy = r#"{"Choice":{"id":"OnYes","text":"はい"}}"#;
    let parsed: CueCommand = serde_json::from_str(legacy).unwrap();
    assert_eq!(
        parsed, empty,
        "references 欠落の旧資産は default で空 vec へ復元される（後方互換）"
    );
}

/// アンカーの開き・閉じ（`\_a`）の合図のワイヤ形（additive・選択肢の合図と同じ規約）。
///
/// - (a) 引数の列が空の開きは `references` キーを出さない（`skip_serializing_if = "Vec::is_empty"`）。
/// - (b) 引数の列がある開きは `references` キー付きで往復する（記述順のまま・空のトークンも保つ）。
/// - (c) `references` を持たない JSON は `default` で空の列として読める。
/// - (d) 閉じは中身なし（unit variant）＝裸の文字列 `"AnchorEnd"`。
/// - (e) ID が空の開き（`\_a[]`）も欠落させずに往復する。
#[test]
fn anchor_cue_wire_form() {
    // (a) 引数なしはキーが現れない。
    let empty = CueCommand::AnchorBegin {
        id: "OnJump".into(),
        references: vec![],
    };
    assert_eq!(
        serde_json::to_string(&empty).unwrap(),
        r#"{"AnchorBegin":{"id":"OnJump"}}"#,
        "引数の列が空の開きは references キーを出さない"
    );

    // (b) 引数ありはキー付きで往復し、記述順と空のトークンを保つ。
    let with_refs = CueCommand::AnchorBegin {
        id: "jump".into(),
        references: vec!["r2".into(), "".into(), "r4".into()],
    };
    let json = serde_json::to_string(&with_refs).unwrap();
    assert_eq!(
        json,
        r#"{"AnchorBegin":{"id":"jump","references":["r2","","r4"]}}"#
    );
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, with_refs);

    // (c) references の無い JSON は空の列として読める。
    let parsed: CueCommand = serde_json::from_str(r#"{"AnchorBegin":{"id":"OnJump"}}"#).unwrap();
    assert_eq!(parsed, empty);

    // (d) 閉じは裸の文字列。
    assert_eq!(
        serde_json::to_string(&CueCommand::AnchorEnd).unwrap(),
        r#""AnchorEnd""#
    );
    let parsed: CueCommand = serde_json::from_str(r#""AnchorEnd""#).unwrap();
    assert_eq!(parsed, CueCommand::AnchorEnd);

    // (e) ID が空の開きも往復する。
    let blank = CueCommand::AnchorBegin {
        id: "".into(),
        references: vec![],
    };
    let json = serde_json::to_string(&blank).unwrap();
    assert_eq!(json, r#"{"AnchorBegin":{"id":""}}"#);
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, blank);
}

// ── ギャップテスト ──

#[test]
fn actor_key_new_display_as_str() {
    let key = ActorKey::new("sakura");
    assert_eq!(key.as_str(), "sakura");
    assert_eq!(key.to_string(), "sakura"); // Display 実装

    assert_eq!(ActorKey::from("kero"), ActorKey::from("kero".to_string()));
}

#[test]
fn cue_payload_and_cue_serde_roundtrip() {
    let payloads = vec![
        CuePayload::Command(CueCommand::Custom {
            command: "fade".to_string(),
            params: DynamicValue::Null,
        }),
        CuePayload::Barrier(BarrierKind::WaitForChoice {
            timeout: Some(delta_ms(3000)),
        }),
    ];
    for payload in payloads {
        let json = serde_json::to_string(&payload).unwrap();
        let parsed: CuePayload = serde_json::from_str(&json).unwrap();
        assert_eq!(payload, parsed);
    }

    // Cue 全体（PartialEq 非導出のためフィールドごとに検証）
    let cue = Cue {
        actor: ActorKey::from("sakura"),
        start_time: ms(1500),
        payload: CueCommand::Text("hello".into()).into(),
        duration: TimeSpan::ZERO,
    };
    let json = serde_json::to_string(&cue).unwrap();
    let parsed: Cue = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.actor, cue.actor);
    assert_eq!(parsed.start_time, cue.start_time);
    assert_eq!(parsed.payload, cue.payload);
    assert_eq!(parsed.duration, cue.duration);
}

// ── duration（再生時間）envelope 檻 ──

#[test]
fn cue_duration_defaults_to_zero_when_field_absent() {
    // duration の欄が無い JSON は duration=0（瞬時）として読める。
    let without_duration = r#"{"actor":"0","start_time":0,"payload":{"Command":{"Text":"hi"}}}"#;
    let parsed: Cue = serde_json::from_str(without_duration).unwrap();
    assert_eq!(parsed.actor, ActorKey::from("0"));
    assert_eq!(parsed.start_time, TimeSpan::ZERO);
    assert_eq!(parsed.payload, CueCommand::Text("hi".into()).into());
    assert_eq!(
        parsed.duration,
        TimeSpan::ZERO,
        "duration の欄が無い JSON は 0（瞬時）として読めねばならない"
    );

    // Barrier ペイロード（duration 非該当）で duration の欄が無い JSON も同様に読める。
    let barrier_without_duration =
        r#"{"actor":"0","start_time":10000000,"payload":{"Barrier":"WaitForInput"}}"#;
    let parsed: Cue = serde_json::from_str(barrier_without_duration).unwrap();
    assert_eq!(parsed.duration, TimeSpan::ZERO);
}

#[test]
fn cue_duration_roundtrip_preserves_value() {
    // 新規往復では duration の値が保たれ、既存ペイロードのワイヤ形は変わらない。
    let cue = Cue {
        actor: ActorKey::from("sakura"),
        start_time: ms(1500),
        payload: CueCommand::Text("hello".into()).into(),
        duration: ms(250),
    };
    let json = serde_json::to_string(&cue).unwrap();
    assert!(
        json.contains(r#""payload":{"Command":{"Text":"hello"}}"#),
        "既存 variant のワイヤ形は envelope 拡張後も不変: {json}"
    );

    let parsed: Cue = serde_json::from_str(&json).unwrap();
    // Cue は PartialEq 非導出のためフィールドごとに検証する。
    assert_eq!(parsed.actor, cue.actor);
    assert_eq!(parsed.start_time, cue.start_time);
    assert_eq!(parsed.payload, cue.payload);
    assert_eq!(parsed.duration, ms(250));
}

#[test]
fn duration_is_uniform_envelope_field_across_all_payloads() {
    // 「再生時間フィールドを持たない cue」という概念を作らない——
    // 全 presentation cue（CueCommand 全 variant）が envelope duration を保持し、
    // 瞬時コマンドは明示的 0 を持つ（欠落でない）。
    let payloads: Vec<CuePayload> = vec![
        CueCommand::Text("hello".into()).into(),
        CueCommand::Clear.into(),
        CueCommand::Emote {
            key: "smile".into(),
        }
        .into(),
        CueCommand::Choice {
            id: "yes".into(),
            text: "はい".into(),
            references: vec![],
        }
        .into(),
        CueCommand::Custom {
            command: "fade".into(),
            params: DynamicValue::Null,
        }
        .into(),
        CueCommand::NewLine { ratio: 1.0 }.into(),
        CueCommand::BalloonSurface { key: "2".into() }.into(),
        CueCommand::Wait.into(),
        CueCommand::ClearAll.into(),
        CueCommand::AnchorBegin {
            id: "OnJump".into(),
            references: vec![],
        }
        .into(),
        CueCommand::AnchorEnd.into(),
        CueCommand::Cursor {
            x: "5em".into(),
            y: "2lh".into(),
        }
        .into(),
        // duration 非該当ペイロード（Barrier）も envelope としては
        // 一律にフィールドを持つ（値は 0・静的 duration タイムラインの外）。
        BarrierKind::WaitForInput.into(),
    ];

    for payload in payloads {
        // 瞬時（明示的 0）
        let instant = Cue {
            actor: ActorKey::from("sakura"),
            start_time: TimeSpan::ZERO,
            payload: payload.clone(),
            duration: TimeSpan::ZERO,
        };
        let parsed: Cue = serde_json::from_str(&serde_json::to_string(&instant).unwrap()).unwrap();
        assert_eq!(
            parsed.duration,
            TimeSpan::ZERO,
            "瞬時 cue は明示的 0 を保持する"
        );
        assert_eq!(parsed.payload, instant.payload);

        // 時間占有（duration が 0 より大きい）
        let timed = Cue {
            actor: ActorKey::from("sakura"),
            start_time: TimeSpan::ZERO,
            payload,
            duration: ms(1250),
        };
        let parsed: Cue = serde_json::from_str(&serde_json::to_string(&timed).unwrap()).unwrap();
        assert_eq!(parsed.duration, ms(1250));
        assert_eq!(parsed.payload, timed.payload);
    }
}

// ── `\!` 汎用キャリア正準形（command_carrier / as_command_carrier）檻──

/// 往復同一: `as_command_carrier(&command_carrier(n, t)) == Some((n, t))`。
/// 空トークン（省略スロット）を欠落させず保持する（fixture `\![move,-353,,,0,base,base]`
/// は空トークン 2 個を保った 6 トークン列）。
#[test]
fn command_carrier_round_trip_preserves_empty_tokens() {
    let tokens = vec![
        "-353".to_string(),
        "".to_string(),
        "".to_string(),
        "0".to_string(),
        "base".to_string(),
        "base".to_string(),
    ];
    let cmd = CueCommand::command_carrier("move", tokens.clone());
    let expected: Vec<&str> = tokens.iter().map(String::as_str).collect();
    assert_eq!(
        cmd.as_command_carrier(),
        Some(("move", expected)),
        "往復同一・空トークンを保持する"
    );
}

/// キャリアのワイヤ形（不変条件）: 正準コンストラクタは `Custom` の
/// `params: Array<String>` 正準形を単一箇所で構築し、毎回
/// **バイト同一**の JSON になる（ワイヤ形は固定）。
#[test]
fn command_carrier_wire_form_is_canonical() {
    let cmd = CueCommand::command_carrier(
        "move",
        vec![
            "-353".into(),
            "".into(),
            "".into(),
            "0".into(),
            "base".into(),
            "base".into(),
        ],
    );
    let json = serde_json::to_string(&cmd).unwrap();
    assert_eq!(
        json,
        r#"{"Custom":{"command":"move","params":["-353","","","0","base","base"]}}"#
    );
    let parsed: CueCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, cmd);
}

/// 非正準は `None`（消費側は記録付き良性スキップへ縮退）: `Custom` 以外／`params` が
/// Array でない／Array 要素に非 String が混じる、のいずれも `None`。
#[test]
fn as_command_carrier_returns_none_for_non_canonical() {
    // (a) `Custom` 以外の variant は非キャリア → None。
    assert_eq!(CueCommand::Text("hi".into()).as_command_carrier(), None);
    assert_eq!(CueCommand::Wait.as_command_carrier(), None);
    assert_eq!(
        CueCommand::BalloonSurface { key: "2".into() }.as_command_carrier(),
        None
    );

    // (b) `Custom` だが params が Array でない → None。
    assert_eq!(
        CueCommand::Custom {
            command: "move".into(),
            params: DynamicValue::Null,
        }
        .as_command_carrier(),
        None
    );

    // (c) `Custom` かつ Array だが非 String 要素が混じる → None（all-String でない）。
    assert_eq!(
        CueCommand::Custom {
            command: "move".into(),
            params: DynamicValue::Array(vec![
                DynamicValue::String("a".into()),
                DynamicValue::Integer(3),
            ]),
        }
        .as_command_carrier(),
        None
    );

    // 空 Array（トークン 0 個）は正準（all-String を空虚に満たす）→ Some(空列)。
    assert_eq!(
        CueCommand::command_carrier("raise", vec![]).as_command_carrier(),
        Some(("raise", Vec::<&str>::new()))
    );
}

// ── 配送エンベロープ（TalkCue）檻 ──
//
// TalkCue へ duration をそのまま複写して自身に等価を主張するだけの檻は意味がないので置かない。
// 「無変形の carry」の証明は、実 canonical 変換 `dola::cue::to_talk_schedule` を通す
// `crates/dola/tests/cue/sheet_test.rs` の
// `to_talk_schedule_carries_finite_duration_untransformed` と
// `to_talk_schedule_duration_uniform_across_every_command_variant` が担う。

/// 全 `CueCommand` variant が期待どおりの名前へ写ることを確認する。本体の `kind` は
/// catch-all を持たないので、variant が増えるとコンパイラが直しを迫る。このテストへの追加は手で行う。
#[test]
fn kind_covers_every_cue_command_variant() {
    assert_eq!(CueCommand::Text("x".into()).kind(), "Text");
    assert_eq!(CueCommand::Clear.kind(), "Clear");
    assert_eq!(
        CueCommand::Emote {
            key: "smile".into()
        }
        .kind(),
        "Emote"
    );
    assert_eq!(
        CueCommand::Choice {
            id: "yes".into(),
            text: "はい".into(),
            references: vec![],
        }
        .kind(),
        "Choice"
    );
    assert_eq!(
        CueCommand::Custom {
            command: "fade".into(),
            params: DynamicValue::Null,
        }
        .kind(),
        "Custom"
    );
    assert_eq!(CueCommand::NewLine { ratio: 1.0 }.kind(), "NewLine");
    assert_eq!(
        CueCommand::BalloonSurface { key: "2".into() }.kind(),
        "BalloonSurface"
    );
    assert_eq!(CueCommand::ShowSurface { id: 2100 }.kind(), "ShowSurface");
    assert_eq!(
        CueCommand::Cursor {
            x: "5em".into(),
            y: "2lh".into(),
        }
        .kind(),
        "Cursor"
    );
    assert_eq!(CueCommand::Wait.kind(), "Wait");
    assert_eq!(CueCommand::ClearAll.kind(), "ClearAll");
    assert_eq!(
        CueCommand::AnchorBegin {
            id: "OnJump".into(),
            references: vec![],
        }
        .kind(),
        "AnchorBegin"
    );
    assert_eq!(CueCommand::AnchorEnd.kind(), "AnchorEnd");
}
