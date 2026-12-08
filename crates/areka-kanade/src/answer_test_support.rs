//! 試験用の受けた答えの記録口（プロセスに 1 つ・ゴースト名で引き分ける）。

use crate::answer::{AcceptedAnswer, install_answer_outlet};
use std::sync::Mutex;

static RECORDED: Mutex<Vec<(String, AcceptedAnswer)>> = Mutex::new(Vec::new());

fn record(ghost: &str, answer: AcceptedAnswer) {
    RECORDED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((ghost.to_string(), answer));
}

pub(crate) fn install_recording_outlet() {
    install_answer_outlet(record);
}

pub(crate) fn answers_for(ghost: &str) -> Vec<AcceptedAnswer> {
    RECORDED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter(|(g, _)| g == ghost)
        .map(|(_, a)| a.clone())
        .collect()
}
