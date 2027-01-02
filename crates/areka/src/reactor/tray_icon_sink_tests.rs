use std::path::PathBuf;

use areka_interface::layer_notice::{LayerNotice, tell};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_runtime::consumer_ledger::test_support::{broken_custom_cue, carrier_cue};
use areka_runtime::tray_icon_cue::{PictureField, TrayIconDirective};
use areka_talk::{GhostPlace, TalkSender};
use bevy_ecs::world::World;
use dola::cue::CueSink;
use log_capture_kit::{CapturedEvent, capture, events_named, warn_or_worse};
use tracing::Level;

use super::*;
use crate::seat_cues::test_support::{BoundReceiver, bound_channel, play_into};
use crate::seat_cues::{self, BootSender};

fn runner(name: &str) -> TalkRunner {
    let root = PathBuf::from(r"C:\ghost").join(name);
    TalkRunner {
        name: name.to_owned(),
        place: Some(GhostPlace {
            master: root.join(r"ghost\master"),
            root,
        }),
    }
}

fn begin(sink: &mut dyn BootCueSink, origin: ScriptOrigin, sender: TalkSender, name: &str) {
    let meta = TalkMeta {
        runner: runner(name),
        sender,
        ..TalkMeta::default()
    };
    sink.begin_talk(TalkId(1), origin, &meta);
}

/// ゴースト「hana」の台本を受け持つ受け口。
fn talking_sink() -> (TrayIconCueSink, BoundReceiver<TrayIconCue>) {
    let (tx, rx) = bound_channel();
    let mut sink = TrayIconCueSink::new(tx);
    begin(&mut sink, ScriptOrigin::GHOST, TalkSender::Runner, "hana");
    (sink, rx)
}

fn emit_one(name: &str, args: &[&str]) -> (Vec<TrayIconCue>, Vec<CapturedEvent>) {
    let (mut sink, rx) = talking_sink();
    let ((), events) = capture(|| sink.emit(carrier_cue(name, args)));
    (rx.try_iter().collect(), events)
}

fn set(written: &str, text: Option<&str>) -> TrayIconDirective {
    TrayIconDirective::Set {
        picture: PictureField::File {
            written: written.to_owned(),
            numbered: false,
        },
        text: text.map(str::to_owned),
    }
}

fn from_hana(directive: TrayIconDirective) -> TrayIconCue {
    TrayIconCue {
        directive,
        runner: runner("hana"),
    }
}

/// 記録がちょうど 1 件で、その名前・段・欄が期待どおりか。
fn assert_only_record(
    events: &[CapturedEvent],
    event: &str,
    level: Level,
    fields: &[(&str, &str)],
) {
    let [record] = events else {
        panic!("記録は 1 件: {events:?}");
    };
    assert_eq!(record.field_str("event"), Some(event));
    assert_eq!(record.level, level, "{event}");
    assert_eq!(record.field_str("ghost"), Some("hana"), "{event}");
    for (name, value) in fields {
        let found = record.field_str(name).or(record.field(name));
        assert_eq!(found, Some(*value), "{event} の {name}");
    }
}

#[test]
fn a_script_sends_each_tag_with_its_runner_in_order() {
    let (sink, rx) = talking_sink();
    let script = r#"\0\![set,tasktrayicon,a.png,"お知らせ,1件"]あ\![set,tasktrayicon,]\![set,tasktrayicon,--reset]\e"#;
    let ((), events) = capture(|| play_into(script, sink));

    let restore = TrayIconDirective::Set {
        picture: PictureField::Restore,
        text: None,
    };
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [
            from_hana(set("a.png", Some("お知らせ,1件"))),
            from_hana(restore),
            from_hana(TrayIconDirective::Reset),
        ]
    );
    assert!(warn_or_worse(&events).is_empty(), "{events:?}");
}

#[test]
fn every_origin_is_sent_for_the_talking_ghost() {
    let origins = [
        (ScriptOrigin::GHOST, TalkSender::Runner),
        (
            ScriptOrigin::MCP_SEND,
            TalkSender::Tool("sakurascript".to_owned()),
        ),
        (ScriptOrigin::RAISE, TalkSender::Ghost("yuki".to_owned())),
    ];
    for (origin, sender) in origins {
        let (tx, rx) = bound_channel();
        let mut sink = TrayIconCueSink::new(tx);
        begin(&mut sink, origin, sender, "hana");
        sink.emit(carrier_cue("set", &["tasktrayicon", "a.ico"]));
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            [from_hana(set("a.ico", None))],
            "{origin:?}"
        );
    }
}

#[test]
fn other_cues_leave_only_debug_records() {
    let cases: [(&str, &[&str]); 5] = [
        ("set", &["trayicon", "a.ico", "text"]),
        ("set", &["zorder", "1", "0"]),
        ("set", &[]),
        ("reset", &["tasktrayicon"]),
        ("tasktrayicon", &["set"]),
    ];
    for (name, args) in cases {
        let (sent, events) = emit_one(name, args);
        assert!(sent.is_empty(), "{name} {args:?}");
        let levels: Vec<_> = events.iter().map(|e| e.level).collect();
        assert_eq!(levels, [Level::DEBUG], "{name} {args:?}");
    }

    let (mut sink, rx) = talking_sink();
    let ((), events) = capture(|| sink.emit(broken_custom_cue("0", "set")));
    assert_eq!(rx.try_iter().count(), 0);
    let levels: Vec<_> = events.iter().map(|e| e.level).collect();
    assert_eq!(levels, [Level::DEBUG], "開けない荷物");
}

#[test]
fn a_refused_tag_warns_with_its_reason_and_sends_nothing() {
    let cases: [(&[&str], &str, &str); 3] = [
        (&["tasktrayicon"], "no_file_field", ""),
        (
            &["tasktrayicon", "--interval=random,5", "text"],
            "option_in_file_field",
            "--interval=random,5",
        ),
        (
            &["tasktrayicon", "--foo", "text"],
            "option_in_file_field",
            "--foo",
        ),
    ];
    for (args, reason, arg) in cases {
        let (sent, events) = emit_one("set", args);
        assert!(sent.is_empty(), "{args:?}");
        assert_only_record(
            &events,
            "tray_icon_tag_refused",
            Level::WARN,
            &[("reason", reason), ("arg", arg)],
        );
    }
}

#[test]
fn ignored_arguments_are_recorded_and_the_rest_is_sent() {
    type Case<'a> = (
        &'a [&'a str],
        Option<&'a str>,
        &'a str,
        Level,
        (&'a str, &'a str),
    );
    let cases: [Case; 3] = [
        (
            &["tasktrayicon", "a.gif", "--reset"],
            None,
            "tray_icon_tag_option_as_text",
            Level::WARN,
            ("arg", "--reset"),
        ),
        (
            &[
                "tasktrayicon",
                "a.gif",
                "text",
                "--interval=random",
                "5",
                "--duration",
            ],
            Some("text"),
            "tray_icon_tag_playback_ignored",
            Level::INFO,
            ("options", r#"["--interval=random", "5", "--duration"]"#),
        ),
        (
            &["tasktrayicon", "a.gif", "text", "more", "words"],
            Some("text"),
            "tray_icon_tag_extra_ignored",
            Level::WARN,
            ("args", r#"["more", "words"]"#),
        ),
    ];
    for (args, text, event, level, field) in cases {
        let (sent, events) = emit_one("set", args);
        assert_eq!(sent, [from_hana(set("a.gif", text))], "{args:?}");
        assert_only_record(&events, event, level, &[field]);
    }
}

#[test]
fn a_closed_receiver_warns_and_the_script_goes_on() {
    let (sink, rx) = talking_sink();
    drop(rx);
    let script = r"\0\![set,tasktrayicon,a.png]あ\![set,tasktrayicon,--reset]\e";
    let ((), events) = capture(|| play_into(script, sink));

    let failed = events_named(&events, "tray_icon_tag_send_failed");
    assert_eq!(failed.len(), 2, "2 つ目のタグまで届く: {events:?}");
    for record in failed {
        assert_eq!(record.level, Level::WARN);
        assert_eq!(record.field_str("ghost"), Some("hana"));
    }
}

/// 起動の鍵はトークごとの複製へ写り、前のトークのゴーストは写らない。
#[test]
fn a_clone_keeps_the_boot_key_and_forgets_the_last_runner() {
    let mut world = World::new();
    let names = GhostSeatNames {
        name: String::new(),
        sakura_name: String::new(),
    };
    let seat = GhostSeatIndex::allocate(&mut world, names).0;
    let tx: BootSender<TrayIconCue> = seat_cues::open(&mut world);
    let mut boot_sink = TrayIconCueSink::new(tx).clone_box();
    boot_sink.bind_boot(BootKey(1));
    let boot = Some(BootKey(1));
    tell(&world, LayerNotice::SeatBound { seat, boot });

    let mut first = boot_sink.clone_box();
    begin(&mut *first, ScriptOrigin::GHOST, TalkSender::Runner, "hana");
    let mut second = first.clone_box();
    for sink in [&mut first, &mut second] {
        sink.emit(carrier_cue("set", &["tasktrayicon", "a.png"]));
    }

    let nobody = TrayIconCue {
        directive: set("a.png", None),
        runner: TalkRunner::default(),
    };
    assert_eq!(
        seat_cues::take::<TrayIconCue>(&mut world),
        [(seat, from_hana(set("a.png", None))), (seat, nobody)]
    );
}
