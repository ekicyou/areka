use temp_path_kit::TempPath;

use super::*;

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
