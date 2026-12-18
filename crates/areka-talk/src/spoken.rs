//! 窓に出た台本の中身（元のイベント・種類・中断の印）の型。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// 喋った台本が答えたイベント。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeardEvent {
    pub id: Arc<str>,
    /// Reference をバイト値 1 で区切って並べた列。
    pub references: Arc<str>,
}

/// 喋りの種類のうち、トークを始める時に分かる印（`break` は中断の印で別に持つ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpokenKinds {
    /// MCP の `sakurascript` で送られた台本（`sstp-send,owned`）。
    pub sstp_send_owned: bool,
    /// 翻訳しない指定で翻訳を飛ばした台本（`notranslate`）。
    pub notranslate: bool,
}

/// 窓に出た台本 1 つ分の中身。
#[derive(Debug)]
pub struct SpokenTalk {
    pub script: Arc<str>,
    pub heard: Option<Arc<HeardEvent>>,
    pub kinds: SpokenKinds,
    broken: AtomicBool,
}

impl SpokenTalk {
    /// 中断の印が立っていない喋った中身を作る。
    pub fn new(script: Arc<str>, heard: Option<Arc<HeardEvent>>, kinds: SpokenKinds) -> Self {
        Self {
            script,
            heard,
            kinds,
            broken: AtomicBool::new(false),
        }
    }

    /// 利用者の中断を受けた印を立てる。
    pub fn mark_broken(&self) {
        self.broken.store(true, Ordering::Release);
    }

    pub fn was_broken(&self) -> bool {
        self.broken.load(Ordering::Acquire)
    }

    /// 種類の語の並び（ukadoc の順: break → sstp-send → owned → notranslate）。`break` は終わりの知らせ（`ended`）で中断の印があるときだけ入る。
    pub fn kinds_wire(&self, ended: bool) -> String {
        let mut words = Vec::new();
        if ended && self.was_broken() {
            words.push("break");
        }
        if self.kinds.sstp_send_owned {
            words.extend(["sstp-send", "owned"]);
        }
        if self.kinds.notranslate {
            words.push("notranslate");
        }
        words.join(",")
    }
}

impl PartialEq for SpokenTalk {
    fn eq(&self, other: &Self) -> bool {
        self.script == other.script && self.heard == other.heard && self.kinds == other.kinds
    }
}

impl Eq for SpokenTalk {}

#[cfg(test)]
#[path = "spoken_tests.rs"]
mod tests;
