mod classify_tests {
    use super::super::*;
    use areka_shiori_host_ipc::frames;

    fn classify(tag: MsgTag, data: &[u8], now: u64) -> InboxAction {
        classify_inbox(tag.as_u32() as usize, data.len(), data, now)
    }

    #[test]
    fn host_request_before_the_deadline_is_a_query() {
        let frame = frames::encode_host_query(7, 1_000, "ID: getproperty\r\n");
        assert_eq!(
            classify(MsgTag::HostRequest, &frame, 999),
            InboxAction::Query {
                seq: 7,
                deadline: 1_000,
                text: "ID: getproperty\r\n".to_owned()
            }
        );
    }

    #[test]
    fn host_request_at_or_past_the_deadline_is_expired() {
        let frame = frames::encode_host_query(7, 1_000, "ID: x\r\n");
        assert_eq!(
            classify(MsgTag::HostRequest, &frame, 1_000),
            InboxAction::Expired {
                seq: 7,
                overdue_ms: 0
            }
        );
        assert_eq!(
            classify(MsgTag::HostRequest, &frame, 1_250),
            InboxAction::Expired {
                seq: 7,
                overdue_ms: 250
            }
        );
    }

    #[test]
    fn host_post_carries_the_original_text() {
        assert_eq!(
            classify(MsgTag::HostPost, b"ID: OnX\r\n", 0),
            InboxAction::Post("ID: OnX\r\n".to_owned())
        );
    }

    #[test]
    fn host_log_carries_level_and_text() {
        let frame = frames::encode_host_log(2, "warned");
        assert_eq!(
            classify(MsgTag::HostLog, &frame, 0),
            InboxAction::Log {
                level: 2,
                text: "warned".to_owned()
            }
        );
    }

    #[test]
    fn other_tags_are_ignored() {
        for tag in [
            MsgTag::Hello,
            MsgTag::Load,
            MsgTag::Request,
            MsgTag::Response,
            MsgTag::Unload,
            MsgTag::HostResponse,
        ] {
            assert_eq!(
                classify(tag, b"", 0),
                InboxAction::Ignore("not_for_inbox"),
                "{tag:?}"
            );
        }
    }

    #[test]
    fn broken_frames_are_ignored() {
        assert_eq!(
            classify_inbox(99, 0, b"", 0),
            InboxAction::Ignore("unknown_tag")
        );
        assert_eq!(
            classify_inbox(MsgTag::HostPost.as_u32() as usize, 5, b"abc", 0),
            InboxAction::Ignore("length_mismatch")
        );
        assert_eq!(
            classify(MsgTag::HostRequest, &[1, 2, 3], 0),
            InboxAction::Ignore("broken_frame")
        );
        assert_eq!(
            classify(MsgTag::HostLog, &[1, 2], 0),
            InboxAction::Ignore("broken_frame")
        );
    }

    #[test]
    fn non_utf8_text_is_ignored() {
        let mut query = frames::encode_host_query(1, 1_000, "");
        query.extend_from_slice(&[0xFF, 0xFE]);
        let mut log = frames::encode_host_log(3, "");
        log.push(0xFF);
        assert_eq!(
            classify(MsgTag::HostRequest, &query, 0),
            InboxAction::Ignore("invalid_utf8")
        );
        assert_eq!(
            classify(MsgTag::HostPost, &[0xFF], 0),
            InboxAction::Ignore("invalid_utf8")
        );
        assert_eq!(
            classify(MsgTag::HostLog, &log, 0),
            InboxAction::Ignore("invalid_utf8")
        );
    }

    struct PanickingSink;

    impl HostRequestSink for PanickingSink {
        fn request(&self, _: &str) -> HostAnswer {
            panic!("sink request panics")
        }
        fn post(&self, _: String) {}
        fn log(&self, _: i32, _: &str) {}
    }

    #[test]
    fn a_panicking_sink_request_answers_500_with_one_error_record() {
        let (answer, events) =
            log_capture_kit::capture(|| call_sink_request(&PanickingSink, 7, "GET x"));
        assert_eq!(answer.status, 500);
        assert!(answer.body.is_empty());
        let recs: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::ERROR)
            .collect();
        assert_eq!(recs.len(), 1, "{events:?}");
        assert_eq!(recs[0].field_str("event"), Some("host_query_failed"));
        assert_eq!(recs[0].field_str("reason"), Some("panic"));
    }
}

mod window_tests {
    use super::super::*;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Instant;

    use areka_shiori_host_ipc::{frames::send_copydata_detached, hwnd_from_u32};

    const FAKE_HELPER: u32 = 0x0BAD_F00D;
    const SEND_LIMIT: Duration = Duration::from_secs(10);

    /// `post` は合図が来るまで戻らない受け側の口。
    struct GatedSink {
        posts: AtomicUsize,
        entered: Mutex<Sender<()>>,
        release: Mutex<Receiver<()>>,
    }

    impl HostRequestSink for GatedSink {
        fn request(&self, _: &str) -> HostAnswer {
            unreachable!("no query is sent in these tests")
        }
        fn post(&self, _: String) {
            self.posts.fetch_add(1, Ordering::SeqCst);
            let _ = self.entered.lock().unwrap().send(());
            let _ = self.release.lock().unwrap().recv_timeout(SEND_LIMIT);
        }
        fn log(&self, _: i32, _: &str) {}
    }

    fn gated() -> (Arc<GatedSink>, Receiver<()>, Sender<()>) {
        let (entered_tx, entered_rx) = channel();
        let (release_tx, release_rx) = channel();
        let sink = Arc::new(GatedSink {
            posts: AtomicUsize::new(0),
            entered: Mutex::new(entered_tx),
            release: Mutex::new(release_rx),
        });
        (sink, entered_rx, release_tx)
    }

    fn post_from_helper(inbox_hwnd: u32) -> Result<(), areka_shiori_host_ipc::IpcError> {
        send_copydata_detached(
            hwnd_from_u32(inbox_hwnd),
            hwnd_from_u32(FAKE_HELPER),
            MsgTag::HostPost,
            b"ID: OnX\r\n".to_vec(),
            SEND_LIMIT,
        )
    }

    #[test]
    fn dropping_while_the_sink_never_returns_gives_up_at_the_limit_with_one_record() {
        let (sink, entered, release) = gated();
        let inbox = HostInbox::start_with(sink.clone(), Duration::from_millis(200)).unwrap();
        inbox.bind_helper(FAKE_HELPER);
        let hwnd = inbox.hwnd_u32();
        let sender = std::thread::spawn(move || post_from_helper(hwnd));
        entered.recv_timeout(SEND_LIMIT).expect("sink entered");

        let started = Instant::now();
        let ((), events) = log_capture_kit::capture(|| drop(inbox));
        let elapsed = started.elapsed();

        release.send(()).unwrap();
        sender.join().unwrap().expect("post delivered");
        assert!(elapsed < Duration::from_secs(3), "{elapsed:?}");
        let recs: Vec<_> = events
            .iter()
            .filter(|e| e.field_str("event") == Some("host_inbox_stop_timeout"))
            .collect();
        assert_eq!(recs.len(), 1, "{events:?}");
        assert_eq!(recs[0].level, tracing::Level::ERROR);
    }

    #[test]
    fn frames_after_the_stop_flag_do_not_reach_the_sink() {
        let (sink, _entered, _release) = gated();
        let inbox = HostInbox::start_with(sink.clone(), Duration::from_secs(5)).unwrap();
        inbox.bind_helper(FAKE_HELPER);
        inbox.shared.stop.store(true, Ordering::SeqCst);

        post_from_helper(inbox.hwnd_u32()).expect("post delivered");

        assert_eq!(sink.posts.load(Ordering::SeqCst), 0);
        let ((), events) = log_capture_kit::capture(|| drop(inbox));
        assert!(
            events
                .iter()
                .all(|e| e.field_str("event") != Some("host_inbox_stop_timeout")),
            "{events:?}"
        );
    }

    #[test]
    fn a_post_from_the_bound_helper_reaches_the_sink_and_others_do_not() {
        let (sink, entered, release) = gated();
        let inbox = HostInbox::start_with(sink.clone(), Duration::from_secs(5)).unwrap();
        let hwnd = inbox.hwnd_u32();

        post_from_helper(hwnd).expect("delivered before bind");
        assert_eq!(sink.posts.load(Ordering::SeqCst), 0);

        inbox.bind_helper(FAKE_HELPER);
        release.send(()).unwrap();
        post_from_helper(hwnd).expect("delivered after bind");
        entered.recv_timeout(SEND_LIMIT).expect("sink entered");
        assert_eq!(sink.posts.load(Ordering::SeqCst), 1);
    }
}
