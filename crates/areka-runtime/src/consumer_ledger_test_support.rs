//! `consumer_ledger_agreement_tests.rs` の檻と上の層のテストが使う見本の表と台帳の鍵。
//!
//! 受け口のテストが使う cue の作り手（汎用キャリアの `carrier_cue`・演者つきの `actor_carrier_cue`・
//! 開けない荷物の `broken_custom_cue`）もここに置く。受け口ごとに写しを持たない。
//! 見本の台本を組む `tag`、表の行との突き合わせ `row_covers`、組めた cue を数える `cues_of` もある。

use super::{ConsumerLedger, LedgerKey};
use areka_ghost::prop_sink::PROP_SET_CUE_NAME;
use areka_parsers::sakura::{JUMP_TAG_CARRIER, MARKER_COMMAND, RAISE_TAG_CARRIER, parse};
use areka_sakura::contract::{
    APPEND_TAG_CARRIER, FONT_TAG_CARRIER, SCOPE_TAG_CARRIER, SURFACE_FOLLOWS_MARK,
};
use areka_sakura::{SystemVarSnapshot, compile, compile_parallel};
use dola::DynamicValue;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use std::collections::BTreeSet;

// ---------------------------------------------------------------- 見本

/// 絶対パスの書庫（`install_cue_tests.rs` の見本と同じ形。fs は読まない）。
const ABSOLUTE: &str = r"C:\areka-install-cue-test\in\hana.nar";

/// 表の各行の見本＝（名前, 選別子, 引数の列）。引数の列は第 1 引数から書く。
///
/// どれも担当の受け口（またはクレート）の既存のテストが受理を確かめている形から取った。
pub fn samples() -> Vec<(&'static str, Option<&'static str>, Vec<&'static str>)> {
    vec![
        // move_cue_move_sink_tests.rs の move_carrier_sends_directive
        ("move", None, vec!["-353", "", "", "0", "base", "base"]),
        // areka-seriko の actor_bind_loop_tests.rs
        ("bind", None, vec!["腕", "伸び", "1"]),
        // zorder_cue_tests.rs の set_zorder_becomes_a_set_directive_carrying_the_element_tokens／reset_zorder_becomes_a_reset_directive
        ("set", Some("zorder"), vec!["zorder", "1", "0"]),
        ("reset", Some("zorder"), vec!["zorder"]),
        // readme_cue_tests.rs の classify_window_open_reads_the_two_spellings
        ("open", Some("readme"), vec!["readme"]),
        // readme_cue_tests.rs の open_forms_and_jump_send_classified_destination
        // （`open` の 5 組と `\j`）
        ("open", Some("file"), vec!["file", "notepad.exe"]),
        (
            "open",
            Some("browser"),
            vec!["browser", "https://example.com/"],
        ),
        ("open", Some("explorer"), vec!["explorer", r"C:\x"]),
        ("open", Some("editor"), vec!["editor", "a.txt", "3"]),
        ("open", Some("mailer"), vec!["mailer", "a@b.c"]),
        // readme_cue_tests.rs の classify_window_open_reads_the_two_spellings
        (
            "open",
            Some("configurationdialog"),
            vec!["configurationdialog", "ghost2"],
        ),
        (JUMP_TAG_CARRIER, None, vec!["http://example.com/"]),
        // user_break_cue_tests.rs の enter／leave
        ("enter", Some("nouserbreakmode"), vec!["nouserbreakmode"]),
        ("leave", Some("nouserbreakmode"), vec!["nouserbreakmode"]),
        // areka-emo-text の actor_choice_contract_tests.rs
        (FONT_TAG_CARRIER, None, vec!["height", "40"]),
        // areka-sakura の compile_scope_tests.rs
        (SCOPE_TAG_CARRIER, None, vec![SURFACE_FOLLOWS_MARK]),
        // change_cue_tests.rs／switch_cue_tests.rs
        ("change", Some("ghost"), vec!["ghost", "B"]),
        ("change", Some("shell"), vec!["shell", "S"]),
        ("change", Some("balloon"), vec!["balloon", "Y"]),
        // call_cue_tests.rs
        ("call", Some("ghost"), vec!["ghost", "B"]),
        // install_cue_tests.rs の script_string_becomes_one_script_request_with_the_path
        (
            "execute",
            Some("install"),
            vec!["install", "path", ABSOLUTE],
        ),
        // move_cue_move_sink_tests.rs の execute_resetwindowpos_sends_reset
        ("execute", Some("resetwindowpos"), vec!["resetwindowpos"]),
        // update_cue_tests.rs の four_entry_forms_become_the_expected_request
        ("updatebymyself", None, vec![]),
        ("update", None, vec!["all"]),
        ("updateother", None, vec!["--balloon=B", "--shell=S"]),
        // areka-sakura の compile_choice_timeout_tests.rs
        ("set", Some("choicetimeout"), vec!["choicetimeout", "5000"]),
        // areka-sakura の compile_parallel_tests.rs の印
        (areka_talk::PARALLEL_COMMAND, None, vec!["1"]),
        // areka-ghost の prop_sink.rs の boot_count_carrier_is_persisted
        (PROP_SET_CUE_NAME, None, vec!["areka.boot.count", "1"]),
        // talk_lifecycle_signals_tests.rs の待ち時間の指定
        (
            "set",
            Some("balloontimeout"),
            vec!["balloontimeout", "3000"],
        ),
        // reload_cue_tests.rs の picked_spellings_send_one_request_each
        ("reload", Some("ghost"), vec!["ghost"]),
        ("reload", Some("shiori"), vec!["shiori"]),
        ("reload", Some("shell"), vec!["shell"]),
        ("reload", Some("balloon"), vec!["balloon"]),
        ("reload", Some("descript"), vec!["descript", "ghost shell"]),
        ("reloadsurface", None, vec![]),
        // move_cue_move_sink_tests.rs の窓の組・吸着・バルーン位置初期化
        (
            "set",
            Some("alignmenttodesktop"),
            vec!["alignmenttodesktop", "top"],
        ),
        (
            "set",
            Some("alignmentondesktop"),
            vec!["alignmentondesktop", "free"],
        ),
        (
            "set",
            Some("sticky-window"),
            vec!["sticky-window", "0", "1"],
        ),
        ("reset", Some("sticky-window"), vec!["sticky-window"]),
        ("execute", Some("resetballoonpos"), vec!["resetballoonpos"]),
        // move_cue_balloon_lock_tests.rs
        ("lock", Some("balloonmove"), vec!["balloonmove"]),
        ("unlock", Some("balloonmove"), vec!["balloonmove"]),
        // move_cue_balloon_script_tests.rs
        (
            "set",
            Some("balloonoffset"),
            vec!["balloonoffset", "@-10", "200"],
        ),
        ("set", Some("balloonalign"), vec!["balloonalign", "right"]),
        // window_state_cue_tests.rs の常に手前の指令と `\v`
        ("set", Some("windowstate"), vec!["windowstate", "stayontop"]),
        (RAISE_TAG_CARRIER, None, vec![]),
        // areka-seriko の着せ替えの別名
        ("bind-noevent", None, vec!["腕", "伸び", "1"]),
        // areka-seriko の actor_cast_tests.rs の登場と退場
        ("actor", Some("enter"), vec!["enter", "さくら", "0"]),
        ("actor", Some("leave"), vec!["leave", "さくら"]),
        // areka-sakura の compile_append_tests.rs の追記の合図
        (APPEND_TAG_CARRIER, None, vec![]),
        // 文字の層の印の合図
        (MARKER_COMMAND, None, vec![]),
        // 文字の現れ方の指示
        ("text", Some("reveal"), vec!["reveal", "fade", "150"]),
        // areka-ghost の prop_get_sink.rs のプロパティの読み
        (
            "get",
            Some("property"),
            vec!["property", "OnX", "currentghost.scope(0).scaling"],
        ),
        ("set", Some("property"), vec!["property", "名前", "値"]),
        // areka-ghost の script_raise_sink.rs の受け口
        ("raise", None, vec!["OnX", "r0"]),
        ("notify", None, vec!["OnX", "r0"]),
        // other_ghost_cue_tests.rs の受け口
        ("raiseother", None, vec!["Other", "OnX", "r0"]),
        ("notifyother", None, vec!["Other", "OnX", "r0"]),
        (
            "set",
            Some("otherghosttalk"),
            vec!["otherghosttalk", "after"],
        ),
        // move_cue_timed_sink_tests.rs／look_cue_args_tests.rs の時間つきの指令
        ("moveasync", None, vec!["100", "200", "500"]),
        ("set", Some("scaling"), vec!["scaling", "150", "150", "500"]),
        ("set", Some("alpha"), vec!["alpha", "50", "500"]),
        // 本体の tray_icon_sink_tests.rs の差し替えのタグ
        (
            "set",
            Some("tasktrayicon"),
            vec!["tasktrayicon", "a.ico", "テキスト"],
        ),
    ]
}

/// 表の行の組（名前, 選別子）の全部。
pub fn ledger_keys(ledger: &ConsumerLedger) -> BTreeSet<LedgerKey> {
    ledger.table.keys().cloned().collect()
}

/// `\![name,args...]` の汎用キャリア cue を `\0` の演者で組む（各受け口のテストと同じ正準形）。
pub fn carrier_cue(name: &str, args: &[&str]) -> TalkCue {
    actor_carrier_cue("0", name, args)
}

pub use dola::cue::test_support::carrier_cue as actor_carrier_cue;

/// 開けない `Custom`（`params` が String 配列でない）を宛名 `command` と演者 `actor` で組む。
///
/// `DynamicValue::Null` は配列ではないので `as_command_carrier()` は `None` を返す。
/// それでも宛名（`Custom{command}`）は読めるため、受け口の宛名で分ける枝へ入る。
pub fn broken_custom_cue(actor: &str, command: &str) -> TalkCue {
    let cue = TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from(actor),
        CueCommand::Custom {
            command: command.to_string(),
            params: DynamicValue::Null,
        },
        dola::TimeSpan::ZERO,
    );
    assert_eq!(
        cue.command.as_command_carrier(),
        None,
        "params=Null は開封できない形である（宛名で分ける枝に入る前提）"
    );
    cue
}

// ---------------------------------------------------------------- 当てるタグの表との突き合わせ

/// 名前と引数の列を台本の字にする（`\!` でない綴りの運び手は、名前がそのままタグの綴り）。
pub fn tag(name: &str, args: &[&str]) -> String {
    let args = args.join(",");
    match (name.starts_with('\\'), args.is_empty()) {
        (true, true) => name.to_owned(),
        (true, false) => format!("{name}[{args}]"),
        (false, true) => format!(r"\![{name}]"),
        (false, false) => format!(r"\![{name},{args}]"),
    }
}

/// 表の行 `row` が、名前 `name`・引数 `args` のタグに当たるか。
pub fn row_covers(row: &[&str], name: &str, args: &[&str]) -> bool {
    row[0] == name && args.starts_with(&row[1..])
}

/// パラレルの 1 本に書いたタグの合図の数。区間に書いても同じ合図になることも確かめる。
pub fn cues_of(tag: &str) -> usize {
    let alone = compile_parallel(&parse(&format!(r"\![parallel]{tag}")));
    let section = compile(
        &parse(&format!(r"\![parallel,1]{tag}\![parallel,0]")),
        &SystemVarSnapshot::default(),
    )
    .sections;
    let expected: Vec<_> = (!alone.is_empty()).then_some(&alone).into_iter().collect();
    assert_eq!(
        format!("{section:?}"),
        format!("{expected:?}"),
        "{tag}: 区間に書いた形"
    );
    alone.cues().len()
}
