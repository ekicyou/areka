//! `dump_balloon` の決定論テスト。
//!
//! 結線状態の無い空の World で呼ぶと、その場で `NG:This ghost has no window`（isError: true・
//! content は本文 1 つ）を返す。

use areka_mcp::tools::dump_balloon::HideItem;
use areka_mcp::tools::{ToolCall, ToolRequest};

use super::super::dump_surface::dump_surface_tests::assert_success_record;
use super::*;
use crate::mcp::kanade_fake_test_support::{self, body_and_error, ghost};

#[test]
fn answers_no_window_with_an_empty_world() {
    let ghost = ghost();
    let args = Args {
        scope: Some(0),
        ghost_name: Some("Emily/Phase4.5".to_string()),
        hide: vec![],
    };
    let (req, pending) = ToolRequest::new(ToolCall::DumpBalloon(args.clone()));

    handle(&mut World::new(), &ghost, args, req.reply);

    assert_eq!(
        body_and_error(&kanade_fake_test_support::answer(&pending)),
        ("NG:This ghost has no window".to_string(), true)
    );
}

/// 文字の層の無い 1×1 の仕事の成功の記録の欄。
#[test]
fn success_record_carries_ui_us_and_encode_us() {
    assert_success_record(balloon_job(0, vec![0, 0, 0, 0], (1, 1), None, None, false));
}

#[test]
fn answer_text_follows_whether_anything_is_hidden() {
    assert_eq!(
        answer_text(1, false),
        "balloon of scope 1 as last drawn (before scaling and transparency; kept even if the balloon is hidden now)"
    );
    assert_eq!(
        answer_text(1, true),
        "balloon of scope 1 redrawn from its current state without the hidden items (before scaling and transparency)"
    );
}

#[test]
fn hide_does_not_change_the_refusal_on_a_missing_window() {
    let ghost = ghost();
    let mut bodies = Vec::new();
    for hide in [vec![], vec![HideItem::BalloonMarker]] {
        let args = Args {
            scope: Some(7),
            ghost_name: None,
            hide,
        };
        let (req, pending) = ToolRequest::new(ToolCall::DumpBalloon(args.clone()));
        handle(&mut World::new(), &ghost, args, req.reply);
        bodies.push(body_and_error(&kanade_fake_test_support::answer(&pending)));
    }
    assert_eq!(bodies[0], bodies[1]);
}
