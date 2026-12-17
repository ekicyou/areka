use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use log_capture_kit::capture;

use super::*;

type Journal = Rc<RefCell<Vec<String>>>;

/// 落ちるときに日誌へ残る絵。
struct Pic {
    name: String,
    journal: Journal,
}

impl Drop for Pic {
    fn drop(&mut self) {
        self.journal
            .borrow_mut()
            .push(format!("drop {}", self.name));
    }
}

/// 通知領域の代役。持っている番号を覚え、書き直しと隠すのは在るときだけ・登録は無いときだけ通す。
#[derive(Default)]
struct FakeShell {
    journal: Journal,
    present: BTreeSet<u32>,
    refuse: Vec<(ShellOp, u32)>,
    time_out: Vec<(ShellOp, u32)>,
    unusable: Vec<PathBuf>,
    standard_broken: bool,
    size: u32,
    /// 読んだ寸法を読んだ順に。
    loads: Vec<u32>,
    timer: bool,
    arms: usize,
}

impl IconShell for FakeShell {
    type Picture = Pic;

    fn shell(&mut self, op: ShellOp, entry: &Entry<'_, Pic>) -> Result<(), ShellRefusal> {
        let tip = String::from_utf16_lossy(entry.tip.split(|&u| u == 0).next().unwrap());
        let picture = entry.picture.map_or("-", |p| p.name.as_str());
        self.journal.borrow_mut().push(format!(
            "{} {} msg={} pic={picture} tip={tip}",
            op.name(),
            entry.uid,
            entry.message
        ));
        if self.time_out.contains(&(op, entry.uid)) {
            return Err(ShellRefusal {
                error: format!("timed out {}", op.name()),
                timed_out: true,
            });
        }
        let refused = self.refuse.contains(&(op, entry.uid))
            || match op {
                ShellOp::Add => self.present.contains(&entry.uid),
                ShellOp::Modify | ShellOp::Delete | ShellOp::SetVersion | ShellOp::Hide => {
                    !self.present.contains(&entry.uid)
                }
            };
        if refused {
            return Err(ShellRefusal {
                error: format!("refused {}", op.name()),
                timed_out: false,
            });
        }
        match op {
            ShellOp::Add => {
                self.present.insert(entry.uid);
            }
            ShellOp::Delete => {
                self.present.remove(&entry.uid);
            }
            ShellOp::Modify | ShellOp::SetVersion | ShellOp::Hide => {}
        }
        Ok(())
    }

    fn icon_size(&mut self) -> u32 {
        self.size
    }

    fn load(&mut self, image: Option<&Path>, size: u32) -> Result<Pic, String> {
        self.loads.push(size);
        let broken = match image {
            Some(file) => self.unusable.iter().any(|u| u == file),
            None => self.standard_broken,
        };
        if broken {
            return Err("cannot read".to_string());
        }
        Ok(Pic {
            name: image.map_or("standard".to_string(), |f| f.display().to_string()),
            journal: self.journal.clone(),
        })
    }

    fn arm_retry(&mut self) {
        self.timer = true;
        self.arms += 1;
    }

    fn disarm_retry(&mut self) {
        self.timer = false;
    }
}

fn table() -> TrayIcons<FakeShell> {
    TrayIcons::new(FakeShell {
        size: 20,
        ..FakeShell::default()
    })
}

fn icon(name: &str, image: Option<&str>) -> TrayIcon {
    TrayIcon {
        tip: format!("areka/{name}"),
        label: name.to_string(),
        image: image.map(PathBuf::from),
    }
}

fn set(t: &mut TrayIcons<FakeShell>, seat: u32, name: &str, image: Option<&str>) {
    assert_eq!(
        t.handle(TrayInput::Set {
            id: IconId(seat),
            icon: icon(name, image),
        }),
        None
    );
}

fn take_journal(t: &TrayIcons<FakeShell>) -> Vec<String> {
    t.shell.journal.borrow_mut().drain(..).collect()
}

fn uid(t: &TrayIcons<FakeShell>, seat: u32) -> u32 {
    t.slots[&IconId(seat)].uid
}

fn message(t: &TrayIcons<FakeShell>, seat: u32) -> u32 {
    t.slots[&IconId(seat)].message
}

fn events_named<'a>(
    events: &'a [log_capture_kit::CapturedEvent],
    name: &str,
) -> Vec<&'a log_capture_kit::CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

#[test]
fn a_new_icon_goes_through_modify_then_add_then_version_and_touches_no_other_icon() {
    let mut t = table();
    set(&mut t, 10, "emo2", None);
    set(&mut t, 11, "emily4", None);
    take_journal(&t);

    let ((), events) = capture(|| set(&mut t, 12, "pasta", None));

    let m = message(&t, 12);
    assert_eq!(
        take_journal(&t),
        vec![
            format!("modify 4 msg={m} pic=standard tip=areka/pasta"),
            format!("add 4 msg={m} pic=standard tip=areka/pasta"),
            format!("set_version 4 msg={m} pic=standard tip=areka/pasta"),
        ]
    );
    let shown = events_named(&events, "tray_icon_shown");
    assert_eq!(shown.len(), 1, "{events:?}");
    assert_eq!(shown[0].level, tracing::Level::INFO);
    assert_eq!(shown[0].field("seat"), Some("12"));
    assert_eq!(shown[0].field_str("ghost"), Some("pasta"));
    assert_eq!(shown[0].field("uid"), Some("4"));
    assert_eq!(shown[0].field_str("picture"), Some("standard"));
    assert_eq!(shown[0].field("size"), Some("20"));
    assert_eq!(shown[0].field_str("why"), Some("new"));
}

#[test]
fn removing_one_icon_deletes_only_that_icon() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    set(&mut t, 12, "c", None);
    take_journal(&t);

    let (notice, events) = capture(|| t.handle(TrayInput::Remove { id: IconId(11) }));

    assert_eq!(notice, None);
    let m = message(&t, 10) + 1;
    assert_eq!(
        take_journal(&t),
        vec![
            format!("delete 3 msg={m} pic=- tip="),
            "drop standard".to_string()
        ]
    );
    assert_eq!(
        t.slots.keys().copied().collect::<Vec<_>>(),
        vec![IconId(10), IconId(12)]
    );
    let removed = events_named(&events, "tray_icon_removed");
    assert_eq!(removed.len(), 1, "{events:?}");
    assert_eq!(removed[0].field("seat"), Some("11"));
    assert_eq!(removed[0].field_str("ghost"), Some("b"));
    assert_eq!(removed[0].field("uid"), Some("3"));
}

#[test]
fn numbers_start_at_two_and_reuse_the_smallest_free_one() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    set(&mut t, 12, "c", None);
    assert_eq!((uid(&t, 10), uid(&t, 11), uid(&t, 12)), (2, 3, 4));

    t.handle(TrayInput::Remove { id: IconId(11) });
    set(&mut t, 13, "d", None);

    assert_eq!(uid(&t, 13), 3);
}

#[test]
fn the_same_key_keeps_its_number_and_is_rewritten_in_place() {
    let mut t = table();
    set(&mut t, 10, "emo2", None);
    set(&mut t, 11, "other", None);
    let (number, msg) = (uid(&t, 10), message(&t, 10));
    take_journal(&t);

    let ((), events) = capture(|| set(&mut t, 10, "emily4", Some("emily4.ico")));

    assert_eq!((uid(&t, 10), message(&t, 10)), (number, msg));
    assert_eq!(
        take_journal(&t),
        vec![
            format!("modify {number} msg={msg} pic=emily4.ico tip=areka/emily4"),
            "drop standard".to_string(),
        ]
    );
    let updated = events_named(&events, "tray_icon_updated");
    assert_eq!(updated.len(), 1, "{events:?}");
    assert_eq!(updated[0].field_str("picture"), Some("ghost"));
    assert_eq!(updated[0].field_str("why"), Some("changed"));
    assert!(events_named(&events, "tray_icon_shown").is_empty());
}

#[test]
fn an_icon_that_inherits_a_number_never_receives_the_old_registrations_notices() {
    let mut t = table();
    set(&mut t, 10, "first", None);
    let old = message(&t, 10);
    t.handle(TrayInput::Remove { id: IconId(10) });
    set(&mut t, 11, "second", None);
    assert_eq!(uid(&t, 11), 2);
    let new = message(&t, 11);
    assert_ne!(new, old);

    let (late, events) = capture(|| {
        t.handle(TrayInput::Callback {
            message: old,
            click: Click::Menu(ScreenPoint { x: 1, y: 2 }),
        })
    });
    assert_eq!(late, None);
    let ignored = events_named(&events, "tray_icon_click_ignored");
    assert_eq!(ignored.len(), 1, "{events:?}");
    assert_eq!(ignored[0].level, tracing::Level::INFO);
    assert_eq!(ignored[0].field_str("action"), Some("menu"));
    assert!(ignored[0].field_str("reason").is_some());

    let at = ScreenPoint { x: -30, y: 1040 };
    assert_eq!(
        t.handle(TrayInput::Callback {
            message: new,
            click: Click::Menu(at),
        }),
        Some(Notice::IconMenu { id: IconId(11), at })
    );
    assert_eq!(
        t.handle(TrayInput::Callback {
            message: new,
            click: Click::Activate,
        }),
        Some(Notice::IconActivated { id: IconId(11) })
    );
}

#[test]
fn an_unusable_picture_falls_back_to_the_standard_icon() {
    let mut t = table();
    t.shell.unusable.push(PathBuf::from("broken.png"));

    let ((), events) = capture(|| set(&mut t, 10, "emo2", Some("broken.png")));

    let journal = take_journal(&t);
    assert!(
        journal
            .iter()
            .all(|line| line.contains("pic=standard") || line.starts_with("drop")),
        "{journal:?}"
    );
    assert!(journal.iter().any(|line| line.starts_with("add 2")));
    let unusable = events_named(&events, "tray_icon_image_unusable");
    assert_eq!(unusable.len(), 1, "{events:?}");
    assert_eq!(unusable[0].level, tracing::Level::WARN);
    assert_eq!(unusable[0].field("seat"), Some("10"));
    assert_eq!(unusable[0].field_str("ghost"), Some("emo2"));
    assert!(unusable[0].field("file").unwrap().contains("broken.png"));
    assert_eq!(unusable[0].field_str("reason"), Some("cannot read"));
    assert_eq!(
        events_named(&events, "tray_icon_shown")[0].field_str("picture"),
        Some("standard")
    );
}

#[test]
fn a_replaced_picture_is_dropped_only_after_the_shell_has_the_new_one() {
    let mut t = table();
    set(&mut t, 10, "emo2", Some("old.ico"));
    take_journal(&t);

    set(&mut t, 10, "emo2", Some("new.ico"));

    let journal = take_journal(&t);
    assert_eq!(journal.len(), 2, "{journal:?}");
    assert!(journal[0].starts_with("modify 2") && journal[0].contains("pic=new.ico"));
    assert_eq!(journal[1], "drop old.ico");
}

#[test]
fn when_no_new_picture_can_be_made_the_previous_one_stays() {
    let mut t = table();
    set(&mut t, 10, "emo2", Some("old.ico"));
    t.shell.unusable.push(PathBuf::from("new.ico"));
    t.shell.standard_broken = true;
    take_journal(&t);

    let ((), events) = capture(|| set(&mut t, 10, "renamed", Some("new.ico")));

    assert_eq!(
        take_journal(&t),
        vec![format!(
            "modify 2 msg={} pic=old.ico tip=areka/renamed",
            message(&t, 10)
        )]
    );
    let unusable = events_named(&events, "tray_icon_image_unusable");
    assert_eq!(unusable.len(), 2, "{events:?}");
    assert_eq!(unusable[1].level, tracing::Level::ERROR);
}

#[test]
fn a_new_icon_without_any_picture_is_not_registered_and_waits() {
    let mut t = table();
    t.shell.standard_broken = true;

    let ((), events) = capture(|| set(&mut t, 10, "emo2", None));

    assert!(take_journal(&t).is_empty());
    assert!(t.slots[&IconId(10)].pending);
    assert_eq!(events_named(&events, "tray_icon_image_unusable").len(), 1);

    let ((), events) = capture(|| {
        t.handle(TrayInput::Remove { id: IconId(10) });
    });
    assert!(take_journal(&t).is_empty());
    assert!(t.slots.is_empty());
    assert!(events_named(&events, "tray_icon_remove_failed").is_empty());
}

#[test]
fn a_refused_registration_is_recorded_and_leaves_other_icons_alone() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    t.shell.refuse.push((ShellOp::Add, 3));
    take_journal(&t);

    let ((), events) = capture(|| set(&mut t, 11, "b", None));

    let journal = take_journal(&t);
    assert!(
        journal.iter().all(|line| line.contains(" 3 ")),
        "{journal:?}"
    );
    assert!(t.slots[&IconId(11)].pending);
    assert!(!t.slots[&IconId(10)].pending);
    let refused = events_named(&events, "tray_icon_refused");
    assert_eq!(refused.len(), 1, "{events:?}");
    assert_eq!(refused[0].level, tracing::Level::WARN);
    assert_eq!(refused[0].field("seat"), Some("11"));
    assert_eq!(refused[0].field_str("ghost"), Some("b"));
    assert_eq!(refused[0].field("uid"), Some("3"));
    assert_eq!(refused[0].field_str("op"), Some("add"));
    assert_eq!(refused[0].field_str("error"), Some("refused add"));
}

#[test]
fn a_refused_removal_still_leaves_the_table_and_work_goes_on() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    t.shell.refuse.push((ShellOp::Delete, 2));

    let (notice, events) = capture(|| t.handle(TrayInput::Remove { id: IconId(10) }));

    assert_eq!(notice, None);
    assert!(!t.slots.contains_key(&IconId(10)));
    let failed = events_named(&events, "tray_icon_remove_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, tracing::Level::WARN);
    assert_eq!(failed[0].field("seat"), Some("10"));
    assert_eq!(failed[0].field("uid"), Some("2"));
    assert_eq!(failed[0].field_str("op"), Some("delete"));
    assert_eq!(failed[0].field_str("error"), Some("refused delete"));

    take_journal(&t);
    t.handle(TrayInput::Remove { id: IconId(11) });
    set(&mut t, 12, "c", None);
    let journal = take_journal(&t);
    assert!(journal[0].starts_with("delete 3"), "{journal:?}");
    assert!(
        journal
            .iter()
            .any(|l| l.starts_with("modify 2") && l.ends_with("tip=areka/c")),
        "{journal:?}"
    );
    assert!(!t.slots[&IconId(12)].pending);
}

#[test]
fn clearing_removes_every_icon() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    take_journal(&t);

    assert_eq!(t.handle(TrayInput::Clear), None);

    let deletes: Vec<_> = take_journal(&t)
        .into_iter()
        .filter(|l| l.starts_with("delete"))
        .collect();
    assert_eq!(deletes.len(), 2);
    assert!(t.slots.is_empty());
    assert!(t.shell.present.is_empty());
}

fn shown(tip: &str) -> Vec<u16> {
    let units = tip_units(tip);
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    units[..end].to_vec()
}

#[test]
fn a_tip_of_exactly_127_units_is_kept_whole() {
    let tip = "a".repeat(127);
    assert_eq!(shown(&tip), tip.encode_utf16().collect::<Vec<_>>());
    assert_eq!(tip_units(&tip)[127], 0);
}

#[test]
fn a_longer_tip_ends_with_an_ellipsis_within_127_units() {
    let tip = format!("areka/{}", "名".repeat(200));
    let units = shown(&tip);
    assert_eq!(units.len(), 127);
    assert_eq!(units[126], '…' as u16);
    assert_eq!(
        units[..126],
        tip.encode_utf16().take(126).collect::<Vec<_>>()[..]
    );
}

#[test]
fn a_surrogate_pair_across_the_cut_is_not_split() {
    let tip = format!("{}😀b", "a".repeat(125));
    let units = shown(&tip);
    assert_eq!(
        String::from_utf16(&units).unwrap(),
        format!("{}…", "a".repeat(125))
    );
}

#[test]
fn control_characters_are_removed_from_the_tip() {
    assert_eq!(
        String::from_utf16(&shown("areka/em\r\no\t2\u{7f}")).unwrap(),
        "areka/emo2"
    );
}

#[test]
fn an_empty_name_still_gives_a_tip() {
    assert_eq!(String::from_utf16(&shown("areka/")).unwrap(), "areka/");
    assert_eq!(tip_units(""), [0; TIP_LEN]);
}

fn ops(journal: &[String]) -> Vec<String> {
    journal
        .iter()
        .filter(|l| !l.starts_with("drop"))
        .map(|l| l.split(" msg=").next().unwrap().to_string())
        .collect()
}

fn handle(t: &mut TrayIcons<FakeShell>, input: TrayInput) {
    assert_eq!(t.handle(input), None);
}

#[test]
fn only_refused_icons_are_retried_on_a_single_timer_that_stops_when_all_are_back() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    assert!(!t.shell.timer);
    t.shell.refuse.push((ShellOp::Add, 4));
    t.shell.refuse.push((ShellOp::Add, 5));
    set(&mut t, 12, "c", None);
    set(&mut t, 13, "d", None);
    assert!(t.shell.timer);
    assert_eq!(t.shell.arms, 1);

    t.shell.refuse.clear();
    take_journal(&t);
    let ((), events) = capture(|| handle(&mut t, TrayInput::RetryDue));

    assert_eq!(
        ops(&take_journal(&t)),
        [
            "modify 4",
            "add 4",
            "set_version 4",
            "modify 5",
            "add 5",
            "set_version 5"
        ]
    );
    assert!(!t.shell.timer);
    let shown = events_named(&events, "tray_icon_shown");
    assert_eq!(shown.len(), 2, "{events:?}");
    assert_eq!(shown[0].field("seat"), Some("12"));
    assert_eq!(shown[0].field_str("why"), Some("retry"));
    assert_eq!(shown[0].field("attempts"), Some("2"));

    handle(&mut t, TrayInput::RetryDue);
    assert!(take_journal(&t).is_empty());
}

#[test]
fn removing_the_last_refused_icon_stops_the_timer() {
    let mut t = table();
    t.shell.refuse.push((ShellOp::Add, 2));
    set(&mut t, 10, "a", None);
    assert!(t.shell.timer);

    handle(&mut t, TrayInput::Remove { id: IconId(10) });

    assert!(!t.shell.timer);
}

#[test]
fn a_retry_reuses_the_loaded_picture() {
    let mut t = table();
    t.shell.unusable.push(PathBuf::from("broken.png"));
    t.shell.refuse.push((ShellOp::Add, 2));
    set(&mut t, 10, "emo2", Some("broken.png"));
    let loads = t.shell.loads.len();
    take_journal(&t);

    let ((), events) = capture(|| {
        handle(&mut t, TrayInput::RetryDue);
        t.shell.refuse.clear();
        handle(&mut t, TrayInput::RetryDue);
    });

    assert_eq!(t.shell.loads.len(), loads);
    assert!(events_named(&events, "tray_icon_image_unusable").is_empty());
    let journal = take_journal(&t);
    assert!(
        journal.iter().all(|l| !l.starts_with("drop")),
        "{journal:?}"
    );
    assert!(
        journal
            .iter()
            .any(|l| l.starts_with("add 2") && l.contains("pic=standard"))
    );
    assert!(!t.shell.timer);
}

#[test]
fn continued_refusals_warn_once_then_debug_and_recovery_logs_the_attempts() {
    let mut t = table();
    t.shell.refuse.push((ShellOp::Add, 2));

    let ((), events) = capture(|| {
        set(&mut t, 10, "a", None);
        handle(&mut t, TrayInput::RetryDue);
        handle(&mut t, TrayInput::RetryDue);
        t.shell.refuse.clear();
        handle(&mut t, TrayInput::RetryDue);
    });

    let refused = events_named(&events, "tray_icon_refused");
    let levels: Vec<_> = refused.iter().map(|e| e.level).collect();
    assert_eq!(
        levels,
        [
            tracing::Level::WARN,
            tracing::Level::DEBUG,
            tracing::Level::DEBUG
        ]
    );
    let shown = events_named(&events, "tray_icon_shown");
    assert_eq!(shown.len(), 1, "{events:?}");
    assert_eq!(shown[0].level, tracing::Level::INFO);
    assert_eq!(shown[0].field("attempts"), Some("4"));
    assert_eq!(shown[0].field_str("why"), Some("retry"));
}

#[test]
fn a_timed_out_refusal_ends_the_round_and_the_next_round_resumes_after_it() {
    let mut t = table();
    for uid in [2, 3, 4] {
        t.shell.refuse.push((ShellOp::Add, uid));
    }
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    set(&mut t, 12, "c", None);
    t.shell.refuse.clear();
    t.shell.time_out.push((ShellOp::Modify, 3));
    take_journal(&t);
    let arms = t.shell.arms;

    handle(&mut t, TrayInput::RetryDue);

    assert_eq!(
        ops(&take_journal(&t)),
        ["modify 2", "add 2", "set_version 2", "modify 3"]
    );
    assert!(t.shell.timer);
    assert_eq!(t.shell.arms, arms + 1, "re-armed after the call returned");

    t.shell.time_out.clear();
    handle(&mut t, TrayInput::RetryDue);

    assert_eq!(
        ops(&take_journal(&t)),
        [
            "modify 4",
            "add 4",
            "set_version 4",
            "modify 3",
            "add 3",
            "set_version 3"
        ]
    );
    assert!(!t.shell.timer);
}

#[test]
fn an_immediate_refusal_does_not_end_the_round() {
    let mut t = table();
    for uid in [2, 3, 4] {
        t.shell.refuse.push((ShellOp::Add, uid));
    }
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    set(&mut t, 12, "c", None);
    t.shell.refuse.retain(|&(_, uid)| uid == 3);
    take_journal(&t);

    handle(&mut t, TrayInput::RetryDue);

    let journal = ops(&take_journal(&t));
    assert!(
        journal.contains(&"set_version 4".to_string()),
        "{journal:?}"
    );
    assert!(t.shell.timer);
}

#[test]
fn clearing_stops_after_one_timed_out_removal_and_records_it() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    set(&mut t, 12, "c", None);
    t.shell.time_out.push((ShellOp::Delete, 3));
    take_journal(&t);

    let ((), events) = capture(|| handle(&mut t, TrayInput::Clear));

    assert_eq!(ops(&take_journal(&t)), ["delete 2", "delete 3"]);
    assert!(t.slots.is_empty());
    assert!(!t.shell.timer);
    let stopped = events_named(&events, "tray_icons_clear_stopped");
    assert_eq!(stopped.len(), 1, "{events:?}");
    assert_eq!(stopped[0].level, tracing::Level::WARN);
    assert_eq!(stopped[0].field("left"), Some("1"));
}

#[test]
fn a_registration_that_timed_out_is_still_deleted() {
    let mut t = table();
    t.shell.time_out.push((ShellOp::Add, 2));
    set(&mut t, 10, "a", None);
    take_journal(&t);

    handle(&mut t, TrayInput::Remove { id: IconId(10) });

    assert_eq!(ops(&take_journal(&t)), ["delete 2"]);
}

#[test]
fn a_shell_restart_restores_every_icon_with_the_current_picture_and_tip() {
    let mut t = table();
    t.shell.present.insert(1);
    handle(&mut t, TrayInput::HideUpstream);
    set(&mut t, 10, "emo2", Some("old.ico"));
    set(&mut t, 10, "emily4", Some("new.ico"));
    set(&mut t, 11, "pasta", None);
    t.shell.present.clear();
    take_journal(&t);
    let loads = t.shell.loads.len();

    let ((), events) = capture(|| handle(&mut t, TrayInput::ShellRestarted));

    let journal = take_journal(&t);
    assert_eq!(
        ops(&journal),
        [
            "modify 2",
            "add 2",
            "set_version 2",
            "modify 3",
            "add 3",
            "set_version 3"
        ]
    );
    assert!(journal.iter().any(|l| l.starts_with("add 2")
        && l.contains("pic=new.ico")
        && l.ends_with("tip=areka/emily4")));
    assert!(journal.iter().any(|l| l.starts_with("add 3")
        && l.contains("pic=standard")
        && l.ends_with("tip=areka/pasta")));
    assert_eq!(t.shell.loads.len(), loads + 2);
    assert!(!t.shell.present.contains(&1));
    let shown = events_named(&events, "tray_icon_shown");
    assert_eq!(shown.len(), 2, "{events:?}");
    assert_eq!(shown[0].field_str("why"), Some("shell_restarted"));
    assert!(!t.shell.timer);
}

#[test]
fn a_pending_upstream_hide_is_dropped_by_a_shell_restart_and_number_one_is_never_registered() {
    let mut t = table();
    handle(&mut t, TrayInput::HideUpstream);
    assert!(t.shell.timer);
    set(&mut t, 10, "a", None);
    t.shell.present.clear();
    take_journal(&t);

    handle(&mut t, TrayInput::ShellRestarted);
    handle(&mut t, TrayInput::RetryDue);

    let journal = ops(&take_journal(&t));
    assert!(journal.iter().all(|l| !l.ends_with(" 1")), "{journal:?}");
    assert!(journal.contains(&"add 2".to_string()));
    assert!(!t.shell.timer);
}

#[test]
fn the_upstream_hide_is_retried_on_the_same_timer() {
    let mut t = table();
    let ((), events) = capture(|| handle(&mut t, TrayInput::HideUpstream));
    assert_eq!(ops(&take_journal(&t)), ["hide 1"]);
    assert!(t.shell.timer);
    let refused = events_named(&events, "tray_icon_refused");
    assert_eq!(refused.len(), 1, "{events:?}");
    assert_eq!(refused[0].field("uid"), Some("1"));
    assert_eq!(refused[0].field_str("op"), Some("hide"));

    t.shell.present.insert(1);
    handle(&mut t, TrayInput::RetryDue);

    assert_eq!(ops(&take_journal(&t)), ["hide 1"]);
    assert!(!t.shell.timer);
}

#[test]
fn a_size_change_rewrites_in_place_without_registering() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    take_journal(&t);
    t.shell.size = 30;

    let ((), events) = capture(|| handle(&mut t, TrayInput::ShellRestarted));

    assert_eq!(ops(&take_journal(&t)), ["modify 2", "modify 3"]);
    assert_eq!(t.shell.loads[t.shell.loads.len() - 2..], [30, 30]);
    let updated = events_named(&events, "tray_icon_updated");
    assert_eq!(updated.len(), 2, "{events:?}");
    assert_eq!(updated[0].field("size"), Some("30"));
    assert_eq!(updated[0].field_str("why"), Some("shell_restarted"));
}

#[test]
fn a_size_change_seen_by_a_display_message_rewrites_every_icon_at_the_new_size() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    set(&mut t, 11, "b", None);
    take_journal(&t);
    t.shell.size = 30;

    let ((), events) = capture(|| handle(&mut t, TrayInput::Rescale { why: "dpi_changed" }));

    assert_eq!(ops(&take_journal(&t)), ["modify 2", "modify 3"]);
    assert_eq!(t.shell.loads[t.shell.loads.len() - 2..], [30, 30]);
    let updated = events_named(&events, "tray_icon_updated");
    assert_eq!(updated.len(), 2, "{events:?}");
    assert_eq!(updated[0].field("size"), Some("30"));
    assert_eq!(updated[0].field_str("why"), Some("dpi_changed"));
}

#[test]
fn a_display_message_with_the_same_size_touches_nothing() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    take_journal(&t);
    let loads = t.shell.loads.len();

    let ((), events) = capture(|| {
        for why in ["display_change", "dpi_changed", "setting_change"] {
            handle(&mut t, TrayInput::Rescale { why });
        }
    });

    assert!(ops(&take_journal(&t)).is_empty());
    assert_eq!(t.shell.loads.len(), loads);
    let skipped = events_named(&events, "tray_rescale_skipped");
    let whys: Vec<_> = skipped.iter().map(|e| e.field_str("why")).collect();
    assert_eq!(
        whys,
        [
            Some("display_change"),
            Some("dpi_changed"),
            Some("setting_change")
        ]
    );
    assert!(skipped.iter().all(|e| e.level == tracing::Level::DEBUG
        && e.field("size") == Some("20")
        && e.field("current") == Some("20")));
}

#[test]
fn a_shell_restart_reapplies_even_at_the_same_size() {
    let mut t = table();
    set(&mut t, 10, "a", None);
    take_journal(&t);
    let loads = t.shell.loads.len();

    handle(&mut t, TrayInput::ShellRestarted);

    assert_eq!(ops(&take_journal(&t)), ["modify 2"]);
    assert_eq!(t.shell.loads.len(), loads + 1);
}

#[test]
fn a_slot_without_any_picture_reloads_on_retry_but_logs_the_unusable_picture_loudly_once() {
    let mut t = table();
    t.shell.unusable.push(PathBuf::from("broken.png"));
    t.shell.standard_broken = true;
    let ((), first) = capture(|| set(&mut t, 10, "emo2", Some("broken.png")));
    let loads = t.shell.loads.len();

    let ((), repeats) = capture(|| {
        handle(&mut t, TrayInput::RetryDue);
        handle(&mut t, TrayInput::RetryDue);
    });

    let levels = |events: &[log_capture_kit::CapturedEvent]| {
        events_named(events, "tray_icon_image_unusable")
            .iter()
            .map(|e| e.level)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        levels(&first),
        [tracing::Level::WARN, tracing::Level::ERROR]
    );
    assert_eq!(t.shell.loads.len(), loads + 4);
    assert_eq!(levels(&repeats), [tracing::Level::DEBUG; 4]);
    assert!(
        repeats
            .iter()
            .all(|e| e.level != tracing::Level::WARN && e.level != tracing::Level::ERROR),
        "{repeats:?}"
    );

    let ((), again) = capture(|| set(&mut t, 10, "emo2", Some("broken.png")));
    assert_eq!(
        levels(&again),
        [tracing::Level::WARN, tracing::Level::ERROR]
    );
}
