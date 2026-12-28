use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use log_capture_kit::capture;

use super::UserNotificationListenerAccessStatus as Status;
use super::*;
use crate::session_tests::count;

#[test]
fn only_the_allowed_status_is_read_as_allowed() {
    let cases = [
        (Status::Unspecified, Access::Unspecified),
        (Status::Allowed, Access::Allowed),
        (Status::Denied, Access::Denied),
        (Status(7), Access::Unknown(7)),
    ];
    for (status, expected) in cases {
        assert_eq!(to_access(status), expected);
    }
}

#[test]
fn elements_are_all_read_in_order() {
    let view = IVectorView::<i32>::from(vec![3, 1, 2]);
    assert_eq!(elements(&view).unwrap(), [3, 1, 2]);
}

#[test]
fn items_without_a_number_are_skipped_and_warned_once_until_the_code_changes() {
    let last = Cell::new(None);
    let other = || Error::from_hresult(windows_core::HRESULT(0x8007_0005_u32 as i32));
    let readings: [(Vec<Result<u32>>, usize); 6] = [
        (vec![Ok(1), Err(failure()), Ok(2)], 1),
        (vec![Ok(1), Err(failure()), Ok(2)], 0),
        (vec![Ok(1), Err(other()), Ok(2)], 1),
        (vec![Ok(1), Ok(2)], 0),
        (vec![Ok(1), Err(other()), Err(other()), Ok(2)], 1),
        (vec![Ok(1), Ok(2)], 0),
    ];
    for (ids, warnings) in readings {
        let items: Vec<_> = ids.into_iter().map(|id| (id, ())).collect();
        let (kept, events) = capture(|| numbered(items, &last));
        assert_eq!(kept, [(1, ()), (2, ())]);
        assert_eq!(
            count(&events, "os_notification_id_failed", tracing::Level::WARN),
            warnings
        );
    }
}

#[test]
fn a_value_that_cannot_be_read_is_empty_and_leaves_only_a_debug_record() {
    let (value, events) = capture(|| noted("family", Ok("made-up".to_owned())));
    assert_eq!(value.as_deref(), Some("made-up"));
    assert!(events.is_empty());

    let (value, events) = capture(|| noted("family", Err::<String, _>(failure())));
    assert_eq!(value, None);
    assert_eq!(events.len(), 1);
    assert_eq!(
        count(
            &events,
            "os_notification_value_missing",
            tracing::Level::DEBUG
        ),
        1
    );
}

const FAILED: i32 = 0x8000_4005_u32 as i32;

fn failure() -> Error {
    Error::from_hresult(windows_core::HRESULT(FAILED))
}

/// 印を立てて答えを頼む。
fn ask(operation: Result<IAsyncOperation<Status>>) -> (Receiver<Command>, Arc<AtomicBool>) {
    let (tx, rx) = channel();
    let waiting = Arc::new(AtomicBool::new(true));
    answer_later(operation, tx, waiting.clone());
    (rx, waiting)
}

/// 送り口が全部落ちるまで待ち、届いた答えが 1 つだけで、印が下りていることを確かめて返す。
fn only_answer(rx: &Receiver<Command>, waiting: &AtomicBool) -> std::result::Result<Access, i32> {
    let Ok(Command::Consent(answer)) = rx.recv_timeout(Duration::from_secs(10)) else {
        panic!("答えが届かない");
    };
    assert!(!waiting.load(Ordering::SeqCst), "印が下りていない");
    let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_secs(10)) else {
        panic!("答えが 2 つ届いたか、送り口が残っている");
    };
    answer
}

#[test]
fn every_way_of_answering_sends_one_consent_and_lowers_the_flag() {
    let cases = [
        (Ok(Status::Allowed), Ok(Access::Allowed)),
        (Ok(Status::Denied), Ok(Access::Denied)),
        (Ok(Status::Unspecified), Ok(Access::Unspecified)),
        (Err(failure()), Err(FAILED)),
    ];
    for (result, expected) in cases {
        let (rx, waiting) = ask(Ok(IAsyncOperation::ready(result)));
        assert_eq!(only_answer(&rx, &waiting), expected);
    }
}

#[test]
fn failing_to_ask_is_answered_as_a_failure() {
    let (rx, waiting) = ask(Err(failure()));
    assert_eq!(only_answer(&rx, &waiting), Err(FAILED));
}

/// `finish` へ送るまで終わらない問い合わせ。
fn pending() -> (IAsyncOperation<Status>, Sender<()>) {
    let (finish, wait) = channel::<()>();
    let operation = IAsyncOperation::spawn(move || {
        let _ = wait.recv();
        Ok(Status::Allowed)
    });
    (operation, finish)
}

#[test]
fn asking_does_not_wait_and_the_flag_stays_up_until_the_answer() {
    let (operation, finish) = pending();
    let (rx, waiting) = ask(Ok(operation));
    assert!(waiting.load(Ordering::SeqCst));
    assert!(rx.try_recv().is_err());

    finish.send(()).unwrap();
    assert_eq!(only_answer(&rx, &waiting), Ok(Access::Allowed));
}

#[test]
fn failing_to_register_for_the_answer_is_answered_as_a_failure() {
    let (operation, finish) = pending();
    // 受け口は 1 つしか登録できないので、先に埋めておく。
    operation.when(|_| {}).unwrap();
    let (rx, waiting) = ask(Ok(operation));
    assert!(only_answer(&rx, &waiting).is_err());
    finish.send(()).unwrap();
}

struct FakeOs {
    calls: Vec<OsCall>,
    result: std::result::Result<(), u32>,
}

impl OsPort for FakeOs {
    fn shell_execute(&mut self, call: &OsCall) -> std::result::Result<(), u32> {
        self.calls.push(call.clone());
        self.result
    }

    fn env_var(&self, _name: &str) -> Option<String> {
        None
    }
}

#[test]
fn settings_page_is_opened_once_and_a_failure_is_warned() {
    for (result, warnings) in [(Ok(()), 0), (Err(1155), 1)] {
        let mut os = FakeOs {
            calls: Vec::new(),
            result,
        };
        let ((), events) = capture(|| open_settings_page(&mut os));
        let [call] = os.calls.as_slice() else {
            panic!("開く呼び出しが 1 回でない");
        };
        assert_eq!(call.verb, Verb::Open);
        assert_eq!(call.file, "ms-settings:privacy-notifications");
        assert_eq!(
            count(
                &events,
                "os_notification_settings_failed",
                tracing::Level::WARN
            ),
            warnings
        );
    }
}
