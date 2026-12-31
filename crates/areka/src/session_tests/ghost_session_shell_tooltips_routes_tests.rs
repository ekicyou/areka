//! ツールチップの文字への同じ SET が、台本・SHIORI・MCP の 3 つの道で同じ定義リストと同じ警告になる。
//!
//! 道ごとに席を起こし、台本は起動の台本の `\![set,property]`、SHIORI は本物の helper に載せた試験用の
//! v4 DLL からの `setproperty`、MCP は受け口へ送る `set_property` で書く。期待は 3 つとも同じ字面と比べる。
//! 断りの警告は番人のスレッドから出るので、席は捕捉の窓の中で起こす。SHIORI の問い合わせを受けるスレッドは
//! 窓に入らない（受け側が警告を重ねないことは `areka-ghost` の `host_request_sink_tests.rs` が見る）。

use areka_session::ghost_seats_test_support::ghost_for_test;
use std::path::Path;
use std::sync::mpsc;

use areka_ghost::ShioriWiring;
use areka_kanade::KanadeMsg;
use areka_kanade::sstp::SstpNotifyOutcome;
use areka_mcp::tools::{ToolCall, outcome, set_property};
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_session::GhostBootInputsSource;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_shiori_client::helper_select::{HelperArch, HelperSet};
use log_capture_kit::capture;

use super::ghost_session_shell_tooltips_boot_tests::{table, tooltip_rig};
use super::ghost_session_switch_tests::ghost_a;
use crate::body_switch_tests::property_set_ports_tests::{ask, references_of};

const HEAD: &str = "currentghost.seriko.tooltip.scope(0).textlist(Head).text";
const BUST: &str = "currentghost.seriko.tooltip.scope(0).textlist(Bust).text";
const SKIRT: &str = "currentghost.seriko.tooltip.scope(0).textlist(Skirt).text";
const OUT_OF_RANGE: &str = "currentghost.seriko.tooltip.scope(0).textlist.index(9).text";

/// 替える・足す・足す・（間の 1 件を）消す・範囲の外。シェルの定義は `Head` の 1 行。
const SETS: [(&str, &str); 5] = [
    (HEAD, "替えた"),
    (BUST, "消える"),
    (SKIRT, "足した"),
    (BUST, ""),
    (OUT_OF_RANGE, "届かない"),
];

/// 席を起こして `sets` で書き、スコープ 0 の定義リストと、ツールチップの名前が載った警告が期待の字面と
/// 同じことを見る。
fn assert_route(mut rig: SwitchRig, sets: impl FnOnce(&mut SwitchRig)) {
    let (steady, events) = capture(|| {
        rig.boot("A");
        let steady = rig.wait_steady();
        sets(&mut rig);
        steady
    });
    let table = table(&rig);
    let list: Vec<_> = (0..table.count(0))
        .filter_map(|at| table.by_index(0, at as u32))
        .map(|entry| (entry.name, entry.text))
        .collect();
    let down = rig.shutdown();
    let warns: Vec<_> = events
        .iter()
        .filter(|e| {
            e.level == tracing::Level::WARN
                && e.fields
                    .iter()
                    .any(|(_, value)| value.debug.contains("seriko.tooltip"))
        })
        .map(|e| (e.field_str("event"), e.field_str("key")))
        .collect();

    assert_eq!(
        (steady, list, warns, down),
        (
            true,
            vec![
                ("Head".to_owned(), "替えた".to_owned()),
                ("Skirt".to_owned(), "足した".to_owned()),
            ],
            vec![(
                Some("property_set_rejected"),
                Some("currentghost.seriko.tooltip.scope(0).textlist.index(9).text")
            )],
            true
        ),
        "（定常に着いた・定義リスト・警告・降ろせた）"
    );
}

/// 同じ台本の中で、SET の前の GET は前の文字を、後の GET は新しい文字を返す。
#[test]
fn the_script_tag_sets_the_tooltips_and_a_later_get_in_the_same_script_reads_them() {
    let script = || {
        let sets: String = SETS
            .iter()
            .map(|(name, value)| format!(r"\![set,property,{name},{value}]"))
            .collect();
        format!(
            r"\0A\![get,property,OnBefore,{HEAD}]{sets}\![get,property,OnAfter,{HEAD},{SKIRT}]\e"
        )
    };
    let a = FakeShiori::Scripted(Box::new(move || {
        standard_script(&script())
            .get("OnBefore", Ok(None))
            .get("OnAfter", Ok(None))
    }));
    assert_route(tooltip_rig(a), |rig| {
        rig.pump_talking_until(|rig| references_of(rig, "OnAfter").is_some());
        assert_eq!(
            (
                references_of(rig, "OnBefore"),
                references_of(rig, "OnAfter")
            ),
            (
                Some(vec!["written".to_owned()]),
                Some(vec!["替えた".to_owned(), "足した".to_owned()])
            ),
            "（SET の前の GET・後の GET）"
        );
    });
}

#[test]
fn the_mcp_tool_sets_the_tooltips_like_the_script_tag() {
    let mut rig = tooltip_rig(ghost_a(r"\0A\e", None));
    let (requests, inbox) = mpsc::channel();
    crate::mcp::install(&mut rig.world, inbox);
    assert_route(rig, |rig| {
        let answers = SETS.map(|(name, value)| {
            ask(
                rig,
                &requests,
                ToolCall::SetProperty(set_property::Args {
                    property_name: name.to_owned(),
                    value: value.to_owned(),
                    layer: set_property::Layer::Ghost,
                    ghost_name: None,
                }),
            )
        });
        let written = || Some(outcome::ok("written to the ghost layer"));
        assert_eq!(
            answers,
            [
                written(),
                written(),
                written(),
                written(),
                Some(outcome::ng(
                    "no tooltip definition at this index; nothing was written"
                )),
            ]
        );
    });
}

#[test]
fn the_shiori_setproperty_request_sets_the_tooltips_like_the_script_tag() {
    let mut rig = tooltip_rig(ghost_a(r"\0A\e", None));
    load_v4_dll_through_the_helper(&mut rig);
    assert_route(rig, |rig| {
        let answers = SETS.map(|(name, value)| {
            let mut answer = None;
            // 起動の挨拶の間は受け付けられないので、台詞を進めながら送り直す。
            rig.pump_talking_until(|rig| {
                answer = shiori_set(rig, name, value);
                answer.is_some()
            });
            answer
        });
        let written = || Some("204 ".to_owned());
        assert_eq!(
            answers,
            [
                written(),
                written(),
                written(),
                written(),
                Some(r"400 Reason: forbidden\r\n".to_owned()),
            ]
        );
    });
}

/// 試験用の DLL に `setproperty` を 1 件頼ませ、DLL が受け取った答え（状態と本文）を返す。受け付けられなければ `None`。
fn shiori_set(rig: &SwitchRig, name: &str, value: &str) -> Option<String> {
    let (reply, outcome) = areka_actor::reply_channel();
    ghost_for_test(&rig.world)
        .and_then(|session| session.kanade())
        .expect("置き場に実行系がある")
        .send(KanadeMsg::SstpNotify {
            event: "OnTestQuery".to_owned(),
            references: vec![
                "ID: setproperty".to_owned(),
                format!("Reference0: {name}"),
                format!("Reference1: {value}"),
            ],
            strict: None,
            reply,
        })
        .expect("kanade が居る");
    match outcome.recv_timeout(SPIN_WAIT).expect("DLL の答えが届く") {
        SstpNotifyOutcome::Script(answer) => Some(answer),
        SstpNotifyOutcome::NotAccepted => None,
        other => panic!("DLL の答えでない: {other:?}"),
    }
}

/// A の SHIORI を試験用の v4 DLL に替え、本番と同じ結線（helper のプロセス）で起こさせる。
fn load_v4_dll_through_the_helper(rig: &mut SwitchRig) {
    let (arch, suffix, triple) = if cfg!(target_arch = "aarch64") {
        (HelperArch::Arm64, "arm64", "aarch64-pc-windows-msvc")
    } else {
        (HelperArch::X64, "x64", "x86_64-pc-windows-msvc")
    };
    let master = rig.cfg("A").ghost_root.join("ghost").join("master");
    std::fs::copy(
        shiori_v4::locate_built_dll(),
        master.join(shiori_v4::DLL_FILE_NAME.replace(".dll", &format!(".{suffix}.dll"))),
    )
    .expect("試験用の DLL を写せる");
    let descript = master.join("descript.txt");
    let lines: Vec<String> = std::fs::read_to_string(&descript)
        .expect("descript.txt は UTF-8")
        .lines()
        .filter(|line| !line.starts_with("shiori"))
        .map(str::to_owned)
        .chain([format!("shiori,{}", shiori_v4::DLL_FILE_NAME)])
        .collect();
    std::fs::write(&descript, lines.join("\r\n")).expect("descript.txt を書き換える");

    let built = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(triple)
        .join("debug/areka-shiori-host.exe");
    let helper_dir = rig.root.dir().join("helpers");
    std::fs::create_dir_all(&helper_dir).expect("helper の置き場を作れる");
    std::fs::copy(&built, helper_dir.join(HelperSet::file_name(arch))).unwrap_or_else(|e| {
        panic!(
            "{} を写せない（{e}）。先に建てること: cargo build -p areka-shiori-host --target {triple}",
            built.display()
        )
    });

    let source = rig
        .world
        .remove_non_send::<GhostBootInputsSource>()
        .expect("作り口が据えてある")
        .into_replaced();
    rig.world
        .insert_non_send(GhostBootInputsSource::Replaced(Box::new(
            move |cfg, origin, modules| {
                let mut inputs = source(cfg, origin, modules);
                inputs.wiring.shiori = ShioriWiring::Helper {
                    helper_dir: helper_dir.clone(),
                };
                inputs
            },
        )));
}
