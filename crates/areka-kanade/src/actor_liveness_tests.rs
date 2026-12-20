//! 閉じる途中の失敗の返事を入れ直す前に、殻が置き場の旗を運行状態へ写すことの檻。

use std::sync::mpsc;
use std::thread;

use super::{Drive, drive_translating};
use crate::change::KanadeNotice;
use crate::msg::{
    CloseReason, KanadeStopCause, KanadeStopped, ShioriFailure, ShioriMsg, ShioriOutcome,
};
use crate::schedule::Input;
use crate::schedule::translate_test_support::{config, steady_none};
use crate::shiori::ShioriProbe;
use crate::talk::TalkCommand;
use crate::translate::TranslateSeams;

fn timeout_then_unload_shiori() -> (mpsc::Sender<ShioriMsg>, thread::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<ShioriMsg>();
    let helper = thread::spawn(move || {
        while let Ok(msg) = rx.recv() {
            match msg {
                ShioriMsg::Request { reply, .. } => {
                    let _ = reply.send(ShioriOutcome::Failed(ShioriFailure::Timeout("30s".into())));
                }
                ShioriMsg::Unload { reply } => {
                    let _ = reply.send(ShioriOutcome::Unloaded);
                }
                ShioriMsg::Close => break,
            }
        }
    });
    (tx, helper)
}

fn stop_cause_after_close_request(probe: &ShioriProbe) -> KanadeStopCause {
    let (shiori_tx, helper) = timeout_then_unload_shiori();
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let (notice_tx, notice_rx) = mpsc::channel::<KanadeNotice>();
    let mut state = steady_none();

    let (flow, _) = drive_translating(
        &mut state,
        Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        },
        &config(),
        &shiori_tx,
        &sakura_tx,
        &(Box::new(|_, _| {}) as crate::schedule::resources::ResourceSink),
        Some(&notice_tx),
        &TranslateSeams::passthrough(),
        probe,
        false,
    );

    assert!(matches!(flow, Drive::Stop));
    drop(shiori_tx);
    helper.join().expect("fake shiori joins");
    notice_rx
        .try_iter()
        .find_map(|n| match n {
            KanadeNotice::Stopped(KanadeStopped { cause, .. }) => Some(cause),
            _ => None,
        })
        .expect("a stop notice")
}

#[test]
fn timeout_while_closing_after_the_helper_exited_stops_as_silent_close() {
    let probe = ShioriProbe::default();
    probe.note_helper_exited();
    assert_eq!(
        stop_cause_after_close_request(&probe),
        KanadeStopCause::CloseSilent
    );
}

#[test]
fn timeout_while_closing_with_a_live_helper_stops_as_fault() {
    let cause = stop_cause_after_close_request(&ShioriProbe::default());
    assert!(matches!(cause, KanadeStopCause::Fault(_)), "{cause:?}");
}
