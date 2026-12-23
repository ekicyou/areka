use std::sync::TryLockError;

use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::*;
use crate::log_history::inside_layers;

const TODAY: Day = day(22);

const fn day(day: u16) -> Day {
    Day {
        year: 2026,
        month: 12,
        day,
    }
}

fn profile(label: &str) -> TempPath {
    let tmp = TempPath::under_target(label);
    fs::create_dir_all(tmp.path()).unwrap();
    tmp
}

fn log_path(profile: &TempPath, day: Day) -> PathBuf {
    profile.child("logs").join(file_name(day))
}

fn log_text(profile: &TempPath, day: Day) -> String {
    fs::read_to_string(log_path(profile, day)).unwrap()
}

/// 記録の半分だけを書いて失敗する書き込み。
fn write_half(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(&bytes[..bytes.len() / 2])?;
    Err(io::Error::other("disk full"))
}

#[test]
fn creates_the_folder_and_keeps_the_lines_already_there() {
    let tmp = profile("log_file_append");
    let now = Instant::now();
    let mut first = DayFile::new(tmp.path().to_path_buf(), TODAY);
    first.append(b"one\n", TODAY, now);
    first.append(b"two\n", TODAY, now);
    drop(first);
    let mut second = DayFile::new(tmp.path().to_path_buf(), TODAY);
    second.append(b"three\n", TODAY, now);

    assert_eq!(log_text(&tmp, TODAY), "one\ntwo\nthree\n");
    assert!(!second.due.prune);
    assert_eq!(second.due.notice, None);
}

#[test]
fn follows_the_date_forward_and_back() {
    let tmp = profile("log_file_day_change");
    let now = Instant::now();
    let mut file = DayFile::new(tmp.path().to_path_buf(), TODAY);
    file.append(b"a\n", TODAY, now);
    assert!(!file.due.prune);

    file.append(b"b\n", day(23), now);
    assert!(std::mem::take(&mut file.due.prune));
    file.append(b"c\n", day(23), now);
    assert!(!file.due.prune);

    file.append(b"d\n", TODAY, now);
    assert!(file.due.prune);

    assert_eq!(log_text(&tmp, TODAY), "a\nd\n");
    assert_eq!(log_text(&tmp, day(23)), "b\nc\n");
}

#[test]
fn the_open_file_can_be_read_and_copied_but_not_deleted() {
    let tmp = profile("log_file_share");
    let now = Instant::now();
    let mut file = DayFile::new(tmp.path().to_path_buf(), TODAY);
    file.append(b"a\n", TODAY, now);
    let path = log_path(&tmp, TODAY);

    assert_eq!(fs::read_to_string(&path).unwrap(), "a\n");
    fs::copy(&path, tmp.child("copy.log")).unwrap();
    assert_eq!(fs::read_to_string(tmp.child("copy.log")).unwrap(), "a\n");
    fs::remove_file(&path).unwrap_err();

    file.append(b"b\n", TODAY, now);
    assert_eq!(log_text(&tmp, TODAY), "a\nb\n");
    drop(file);
    fs::remove_file(&path).unwrap();
}

#[test]
fn an_unwritable_folder_is_noticed_once_and_retried_after_ten_seconds() {
    let tmp = profile("log_file_unwritable");
    let logs = tmp.child("logs");
    fs::write(&logs, "x").unwrap();
    let start = Instant::now();
    let at = |millis| start + Duration::from_millis(millis);
    let mut file = DayFile::new(tmp.path().to_path_buf(), TODAY);

    file.append(b"lost\n", TODAY, at(0));
    assert!(file.due.notice.take().is_some_and(|why| !why.is_empty()));
    file.append(b"lost\n", TODAY, at(10_000));
    assert_eq!(file.due.notice, None);

    fs::remove_file(&logs).unwrap();
    file.append(b"lost\n", TODAY, at(19_999));
    assert!(!logs.exists());
    file.append(b"back\n", TODAY, at(20_000));
    file.append(b"next\n", TODAY, at(20_000));
    assert_eq!(log_text(&tmp, TODAY), "back\nnext\n");
    assert_eq!(file.due.notice, None);

    file.append_with(b"zz", TODAY, at(20_001), |_, _| {
        Err(io::Error::other("again"))
    });
    assert_eq!(file.due.notice.as_deref(), Some("again"));
}

#[test]
fn a_new_day_retries_at_once_without_a_second_notice() {
    let tmp = profile("log_file_unwritable_day_change");
    let logs = tmp.child("logs");
    fs::write(&logs, "x").unwrap();
    let now = Instant::now();
    let mut file = DayFile::new(tmp.path().to_path_buf(), TODAY);
    file.append(b"lost\n", TODAY, now);
    assert!(file.due.notice.take().is_some());

    file.append(b"lost\n", day(23), now);
    assert_eq!(file.due.notice, None);
    fs::remove_file(&logs).unwrap();
    file.append(b"back\n", day(24), now);
    assert_eq!(log_text(&tmp, day(24)), "back\n");
}

#[test]
fn the_first_record_after_a_torn_one_starts_on_a_new_line() {
    let tmp = profile("log_file_torn");
    let start = Instant::now();
    let later = start + Duration::from_secs(10);
    let mut file = DayFile::new(tmp.path().to_path_buf(), TODAY);
    file.append(b"one\n", TODAY, start);
    file.append_with(b"broken\n", TODAY, start, write_half);
    assert_eq!(file.due.notice.as_deref(), Some("disk full"));
    file.append(b"lost\n", TODAY, start);
    assert_eq!(log_text(&tmp, TODAY), "one\nbro");

    let mut writes = Vec::new();
    file.append_with(b"two\n", TODAY, later, |file, bytes| {
        writes.push(bytes.to_vec());
        file.write_all(bytes)
    });
    file.append(b"three\n", TODAY, later);

    assert_eq!(writes, [b"\ntwo\n"]);
    assert_eq!(log_text(&tmp, TODAY), "one\nbro\ntwo\nthree\n");
}

#[test]
fn a_new_day_after_a_torn_record_starts_without_a_blank_line() {
    let tmp = profile("log_file_torn_day_change");
    let now = Instant::now();
    let mut file = DayFile::new(tmp.path().to_path_buf(), TODAY);
    file.append_with(b"broken\n", TODAY, now, write_half);
    file.append(b"first\n", day(23), now);
    assert_eq!(log_text(&tmp, day(23)), "first\n");
}

#[test]
fn two_writers_keep_every_line_whole() {
    const RECORDS: usize = 2_000;
    let tmp = profile("log_file_two_writers");
    let line = |writer: usize, n: usize| {
        let fill = ["a", "b"][writer].repeat(40 + n % 200);
        format!("{writer} {n} {fill}")
    };
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for writer in 0..2 {
            let (tmp, start, line) = (&tmp, &start, &line);
            scope.spawn(move || {
                let mut file = DayFile::new(tmp.path().to_path_buf(), TODAY);
                let now = Instant::now();
                start.wait();
                for n in 0..RECORDS {
                    file.append(format!("{}\n", line(writer, n)).as_bytes(), TODAY, now);
                }
                assert_eq!(file.due.notice, None);
            });
        }
    });

    let text = log_text(&tmp, TODAY);
    let (first, second): (Vec<&str>, Vec<&str>) = text.lines().partition(|l| l.starts_with("0 "));
    for (writer, lines) in [first, second].into_iter().enumerate() {
        let expected: Vec<String> = (0..RECORDS).map(|n| line(writer, n)).collect();
        assert_eq!(lines, expected);
    }
}

fn writing(profile: &TempPath) -> Mutex<Dest> {
    Mutex::new(Dest::Writing(DayFile::new(
        profile.path().to_path_buf(),
        TODAY,
    )))
}

fn pending(records: &[&str]) -> Mutex<Dest> {
    Mutex::new(Dest::Pending(
        records.iter().map(|r| r.as_bytes().to_vec()).collect(),
    ))
}

fn is_locked(dest: &Mutex<Dest>) -> bool {
    matches!(dest.try_lock(), Err(TryLockError::WouldBlock))
}

fn is_off(dest: &Mutex<Dest>) -> bool {
    matches!(*lock_dest(dest), Dest::Off)
}

/// 1 件を書き、スレッドへ渡そうとした用を返す。
fn write_at(dest: &Mutex<Dest>, record: &str, today: Day, now: Instant) -> Option<Job> {
    let mut handed = None;
    write_on(
        dest,
        record.as_bytes(),
        || (today, now),
        |job| {
            handed = Some(job);
            Ok(())
        },
    );
    handed
}

fn no_profile() -> PathBuf {
    panic!("記憶の置き場を決めた")
}

fn no_job(_: Job) {
    panic!("用を渡した")
}

#[test]
fn starting_writes_the_pending_records_in_order_and_prunes() {
    let tmp = profile("log_file_start");
    let old = log_path(&tmp, day(1));
    let dest = pending(&["one\n", "two\n"]);
    let mut ran = false;

    start_on(
        &dest,
        false,
        || {
            assert!(!is_locked(&dest));
            assert!(!inside_layers());
            assert!(!tmp.child("logs").exists());
            assert!(write_at(&dest, "deciding\n", TODAY, Instant::now()).is_none());
            fs::create_dir_all(tmp.child("logs")).unwrap();
            fs::write(&old, "old").unwrap();
            tmp.path().to_path_buf()
        },
        || {
            assert!(is_locked(&dest));
            assert!(inside_layers());
            (TODAY, Instant::now())
        },
        |job| {
            ran = true;
            assert!(!is_locked(&dest));
            assert!(!inside_layers());
            assert_eq!(log_text(&tmp, TODAY), "one\ntwo\ndeciding\n");
            assert_eq!(job.due.notice, None);
            upkeep(job);
        },
    );

    assert!(ran);
    assert!(!old.exists());
    assert!(write_at(&dest, "after\n", TODAY, Instant::now()).is_none());
    assert_eq!(log_text(&tmp, TODAY), "one\ntwo\ndeciding\nafter\n");
}

#[test]
fn a_readonly_start_drops_the_records_without_deciding_the_profile() {
    let dest = pending(&["one\n"]);
    start_on(&dest, true, no_profile, clock, no_job);
    assert!(is_off(&dest));
    assert!(write_at(&dest, "after\n", TODAY, Instant::now()).is_none());
    assert!(is_off(&dest));
}

#[test]
fn starting_does_nothing_unless_records_are_pending() {
    let off = Mutex::new(Dest::Off);
    start_on(&off, false, no_profile, clock, no_job);
    assert!(is_off(&off));

    let tmp = profile("log_file_start_twice");
    let dest = writing(&tmp);
    assert!(write_at(&dest, "one\n", TODAY, Instant::now()).is_none());
    start_on(&dest, false, no_profile, clock, no_job);
    assert!(write_at(&dest, "two\n", TODAY, Instant::now()).is_none());
    assert_eq!(log_text(&tmp, TODAY), "one\ntwo\n");
}

#[test]
fn a_discard_while_the_profile_is_decided_keeps_it_off() {
    let tmp = profile("log_file_discard_race");
    let dest = pending(&["one\n"]);
    let decide = || {
        discard_on(&dest);
        tmp.path().to_path_buf()
    };
    start_on(&dest, false, decide, clock, no_job);
    assert!(is_off(&dest));
    assert!(!tmp.child("logs").exists());
}

/// プロセスに 1 つの状態に触るテストはこの 1 本だけにする（ほかは自分の状態を持つ）。
#[test]
fn the_process_wide_dest_goes_from_off_to_pending_and_back() {
    let write = |text: &str| writer().write(text.as_bytes()).unwrap();
    let pending = || match &*lock_dest(&DEST) {
        Dest::Pending(records) => Some(records.concat()),
        _ => None,
    };
    let lost = (write("lost"), pending());
    begin_pending();
    let first = (write("one"), pending());
    begin_pending();
    let second = (write("three"), pending());
    discard();
    let after = (write("lost"), pending());

    assert_eq!(lost, (4, None));
    assert_eq!(first, (3, Some(b"one".to_vec())));
    assert_eq!(second, (5, Some(b"onethree".to_vec())));
    assert_eq!(after, (4, None));
    assert!(is_off(&DEST));
}

#[test]
fn a_change_of_day_hands_over_one_prune() {
    let tmp = profile("log_file_prune_once");
    let dest = writing(&tmp);
    let now = Instant::now();
    let mut jobs = Vec::new();
    for (record, today) in [("a\n", 22), ("b\n", 23), ("c\n", 23), ("d\n", 22)] {
        jobs.extend(write_at(&dest, record, day(today), now));
    }
    let handed: Vec<_> = jobs
        .into_iter()
        .map(|job| (job.profile, job.today, job.due.prune, job.due.notice))
        .collect();
    let expected = [23, 22].map(|d| (tmp.path().to_path_buf(), day(d), true, None));
    assert_eq!(handed, expected);
}

#[test]
fn the_clock_is_read_under_the_lock_and_the_job_is_handed_over_after_it() {
    let tmp = profile("log_file_lock_order");
    let dest = writing(&tmp);
    let outer = InsideMark::enter();
    let mut handed = false;
    write_on(
        &dest,
        b"a\n",
        || {
            assert!(is_locked(&dest));
            (day(23), Instant::now())
        },
        |_| {
            handed = true;
            assert!(!is_locked(&dest));
            assert!(inside_layers());
            Ok(())
        },
    );
    assert!(handed);
    assert!(inside_layers());
    drop(outer);
    assert!(!inside_layers());

    let held = lock_dest(&dest);
    assert!(inside_layers());
    drop(held);
    assert!(!inside_layers());
}

#[test]
fn writes_on_after_a_panic_that_poisoned_the_lock() {
    let tmp = profile("log_file_poisoned");
    let dest = writing(&tmp);
    std::thread::scope(|scope| {
        let broken =
            scope.spawn(|| write_on(&dest, b"lost\n", || panic!("poison the lock"), |_| Ok(())));
        broken.join().unwrap_err();
    });
    assert!(dest.is_poisoned());
    assert!(write_at(&dest, "back\n", TODAY, Instant::now()).is_none());
    assert_eq!(log_text(&tmp, TODAY), "back\n");
}

#[test]
fn an_unwritable_folder_is_warned_about_once() {
    let tmp = profile("log_file_warn_once");
    let logs = tmp.child("logs");
    fs::write(&logs, "x").unwrap();
    let start = Instant::now();
    let dest = pending(&["lost\n"]);

    let ((), events) = capture(|| {
        start_on(
            &dest,
            false,
            || tmp.path().to_path_buf(),
            || (TODAY, start),
            upkeep,
        );
        for seconds in [0, 10, 20] {
            let now = start + Duration::from_secs(seconds);
            assert!(write_at(&dest, "lost\n", TODAY, now).is_none());
        }
    });
    let warned: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("log_file_unwritable"))
        .collect();
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0].level, tracing::Level::WARN);
    let expected = log_path(&tmp, TODAY).display().to_string();
    assert_eq!(warned[0].field("path"), Some(expected.as_str()));
    assert!(warned[0].field_str("reason").is_some_and(|r| !r.is_empty()));

    fs::remove_file(&logs).unwrap();
    let later = start + Duration::from_secs(30);
    assert!(write_at(&dest, "back\n", TODAY, later).is_none());
    assert_eq!(log_text(&tmp, TODAY), "back\n");
}

#[test]
fn a_job_that_could_not_be_handed_over_is_tried_again_at_the_next_record() {
    let tmp = profile("log_file_spawn_failed");
    fs::write(tmp.child("logs"), "x").unwrap();
    let dest = writing(&tmp);
    let now = Instant::now();
    let refuse = |newer: Option<&str>| {
        let mut tried = None;
        write_on(
            &dest,
            b"lost\n",
            || (day(23), now),
            |job| {
                assert!(!is_locked(&dest));
                if let (Some(newer), Dest::Writing(file)) = (newer, &mut *lock_dest(&dest)) {
                    file.due.notice = Some(newer.to_owned());
                }
                tried = Some(job);
                Err::<(), _>(io::Error::other("no thread"))
            },
        );
        tried.unwrap().due
    };

    let first = refuse(None);
    assert!(first.prune);
    let again = refuse(Some("newer"));
    assert!(again.prune);
    assert_eq!(again.notice, first.notice);
    assert!(again.notice.is_some());

    let last = write_at(&dest, "lost\n", day(23), now).unwrap();
    assert!(last.due.prune);
    assert_eq!(last.due.notice.as_deref(), Some("newer"));
    assert!(write_at(&dest, "lost\n", day(23), now).is_none());
}

#[test]
fn the_upkeep_thread_is_named_and_prunes() {
    let tmp = profile("log_file_upkeep_thread");
    let old = log_path(&tmp, day(1));
    fs::create_dir_all(tmp.child("logs")).unwrap();
    fs::write(&old, "old").unwrap();
    let job = Job {
        profile: tmp.path().to_path_buf(),
        today: TODAY,
        due: Due {
            prune: true,
            notice: None,
        },
    };
    let thread = spawn_upkeep(job).unwrap();
    assert_eq!(thread.thread().name(), Some("areka-log-upkeep"));
    thread.join().unwrap();
    assert!(!old.exists());
}

#[test]
fn a_record_starts_with_the_local_time_and_the_process_id() {
    let t = SYSTEMTIME {
        wYear: 2026,
        wMonth: 1,
        wDay: 5,
        wHour: 4,
        wMinute: 3,
        wSecond: 2,
        wMilliseconds: 7,
        ..Default::default()
    };
    let mut text = String::new();
    write_stamp_of(&mut Writer::new(&mut text), &t, 42).unwrap();
    assert_eq!(text, "2026-01-05 04:03:02.007 [42]");

    let mut now = String::new();
    write_stamp(&mut Writer::new(&mut now)).unwrap();
    assert!(now.ends_with(&format!(" [{}]", std::process::id())));
}
