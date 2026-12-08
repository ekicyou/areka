//! 利用者の応答（選択肢・アンカーの答えとマウスの操作）の履歴の型と上限。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use areka_kanade::{AcceptedAnswer, AnswerKind, MouseEventKind, MouseInput};
use wintf::ecs::world::TickWaker;

/// 応答の履歴の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseKind {
    Choice,
    Anchor,
    Click,
    DoubleClick,
    Wheel,
    Drag,
    Move,
}

impl ResponseKind {
    pub const ALL: [ResponseKind; 7] = [
        ResponseKind::Choice,
        ResponseKind::Anchor,
        ResponseKind::Click,
        ResponseKind::DoubleClick,
        ResponseKind::Wheel,
        ResponseKind::Drag,
        ResponseKind::Move,
    ];

    /// 答えと引数に使う種別の名前。
    pub fn name(self) -> &'static str {
        match self {
            ResponseKind::Choice => "choice",
            ResponseKind::Anchor => "anchor",
            ResponseKind::Click => "click",
            ResponseKind::DoubleClick => "double_click",
            ResponseKind::Wheel => "wheel",
            ResponseKind::Drag => "drag",
            ResponseKind::Move => "move",
        }
    }

    /// 名前から種別を引く。知らない名前は None。
    pub fn from_name(name: &str) -> Option<ResponseKind> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// 種別の集合（空は「どれも」でなく空）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KindSet(u8);

impl KindSet {
    /// すべての種別。
    pub const ALL: KindSet = KindSet((1 << ResponseKind::ALL.len()) - 1);

    /// 種別を足した集合。
    pub const fn with(self, kind: ResponseKind) -> KindSet {
        KindSet(self.0 | 1 << kind as u8)
    }

    /// 種別を含むか。
    pub const fn contains(self, kind: ResponseKind) -> bool {
        self.0 & 1 << kind as u8 != 0
    }

    /// 空の集合か。
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// 応答の記録の中身。
#[derive(Debug, PartialEq, Eq)]
pub enum ResponseBody {
    Answer(AcceptedAnswer),
    /// 出入り（Hover）は積まない。
    Mouse(MouseInput),
}

impl ResponseBody {
    fn kind(&self) -> Option<ResponseKind> {
        Some(match self {
            ResponseBody::Answer(a) => match a.kind {
                AnswerKind::Choice => ResponseKind::Choice,
                AnswerKind::Anchor => ResponseKind::Anchor,
            },
            ResponseBody::Mouse(m) => match m.kind {
                MouseEventKind::ButtonUp { .. } => ResponseKind::Click,
                MouseEventKind::DoubleClick { .. } => ResponseKind::DoubleClick,
                MouseEventKind::Wheel { .. } => ResponseKind::Wheel,
                MouseEventKind::DragStart | MouseEventKind::DragEnd => ResponseKind::Drag,
                MouseEventKind::Move => ResponseKind::Move,
                MouseEventKind::Hover(_) => return None,
            },
        })
    }
}

/// 応答の記録 1 件（作られた後は変えない）。
#[derive(Debug, PartialEq, Eq)]
pub struct ResponseRecord {
    pub id: u64,
    pub at_unix_secs: u64,
    pub ghost: Arc<str>,
    pub body: ResponseBody,
    /// 記録に残さなかった引数の数（引数の数の上限を超えた分）。
    pub dropped_references: usize,
    kind: ResponseKind,
}

impl ResponseRecord {
    /// 記録の種別。
    pub fn kind(&self) -> ResponseKind {
        self.kind
    }
}

/// 履歴を読んだ結果。
#[derive(Debug)]
pub struct Snapshot {
    pub latest_id: u64,
    /// 選んだ種別の `since_id` より後の記録（番号の昇順）。
    pub records: Vec<Arc<ResponseRecord>>,
    /// 選んだ種別のどれかで `since_id` より後の記録を捨てたことがある。
    pub missed: bool,
}

/// 積んだ結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushResult {
    pub id: u64,
    /// 積んだ記録の種別が起こす種別の集合に含まれる。
    pub wake: bool,
}

pub const PER_KIND_CAP: usize = 256;
pub const PER_KIND_BYTE_CAP: usize = 256 * 1024;
pub const TEXT_CAP_CHARS: usize = 1024;
pub const TRUNCATED_SUFFIX: &str = " ...(truncated)";
pub const REFERENCES_CAP: usize = 32;

const _: () = assert!(
    (3 + REFERENCES_CAP) * (TEXT_CAP_CHARS * 4 + TRUNCATED_SUFFIX.len()) <= PER_KIND_BYTE_CAP
);

/// 1,024 字に切って印を付け、確保を長さまで縮める（冪等）。
pub fn fit_text(text: &mut String) {
    if let Some((cut, _)) = text.char_indices().nth(TEXT_CAP_CHARS) {
        // 切った結果をもう一度切っても同じ位置に同じ印が付くので冪等になる。
        text.truncate(cut);
        text.push_str(TRUNCATED_SUFFIX);
    }
    text.shrink_to_fit();
}

fn fit_body(body: &mut ResponseBody) -> usize {
    match body {
        ResponseBody::Answer(a) => {
            fit_text(&mut a.id);
            fit_text(&mut a.text);
            let dropped = a.references.len().saturating_sub(REFERENCES_CAP);
            a.references.truncate(REFERENCES_CAP);
            a.references.shrink_to_fit();
            a.references.iter_mut().for_each(fit_text);
            dropped
        }
        ResponseBody::Mouse(m) => {
            if let Some(region) = &mut m.region {
                fit_text(region);
            }
            0
        }
    }
}

/// 上限に数える記録のバイト数（文字列の項目の UTF-8 の長さの和）。
pub(crate) fn record_bytes(record: &ResponseRecord) -> usize {
    record.ghost.len()
        + match &record.body {
            ResponseBody::Answer(a) => {
                a.id.len() + a.text.len() + a.references.iter().map(String::len).sum::<usize>()
            }
            ResponseBody::Mouse(m) => m.region.as_ref().map_or(0, String::len),
        }
}

#[derive(Debug, Default)]
pub(crate) struct Lane {
    pub(crate) records: VecDeque<Arc<ResponseRecord>>,
    pub(crate) bytes: usize,
    /// 捨てた記録の最大の番号（捨てていなければ 0）。
    pub(crate) dropped_through: u64,
}

/// 応答の履歴の置き場（種別ごとの列・通し番号・起こす種別）。
#[derive(Debug)]
pub struct ResponseHistory {
    last_id: u64,
    pub(crate) lanes: [Lane; 7],
    wake_kinds: KindSet,
}

impl ResponseHistory {
    pub const fn new() -> Self {
        const LANE: Lane = Lane {
            records: VecDeque::new(),
            bytes: 0,
            dropped_through: 0,
        };
        Self {
            last_id: 0,
            lanes: [LANE; 7],
            wake_kinds: KindSet(0),
        }
    }

    /// 記録を積み、同じ種別の列を上限の内まで古い順に捨てる。出入りは積まず None。
    pub fn push(
        &mut self,
        ghost: Arc<str>,
        mut body: ResponseBody,
        at_unix_secs: u64,
    ) -> Option<PushResult> {
        let kind = body.kind()?;
        let ghost = if ghost.chars().nth(TEXT_CAP_CHARS).is_some() {
            let mut fitted = ghost.to_string();
            fit_text(&mut fitted);
            Arc::from(fitted)
        } else {
            ghost
        };
        let dropped_references = fit_body(&mut body);
        self.last_id += 1;
        let record = ResponseRecord {
            id: self.last_id,
            at_unix_secs,
            ghost,
            body,
            dropped_references,
            kind,
        };
        let lane = &mut self.lanes[kind.index()];
        lane.bytes += record_bytes(&record);
        lane.records.push_back(Arc::new(record));
        while (lane.records.len() > PER_KIND_CAP || lane.bytes > PER_KIND_BYTE_CAP)
            && lane.records.len() > 1
        {
            let Some(oldest) = lane.records.pop_front() else {
                break;
            };
            lane.bytes -= record_bytes(&oldest);
            lane.dropped_through = oldest.id;
        }
        Some(PushResult {
            id: self.last_id,
            wake: self.wake_kinds.contains(kind),
        })
    }

    /// 選んだ種別の `since_id` より後の記録と、最新の番号と取りこぼしの有無を返す。
    pub fn snapshot(&self, kinds: KindSet, since_id: u64) -> Snapshot {
        let mut records = Vec::new();
        let mut missed = false;
        for kind in ResponseKind::ALL.into_iter().filter(|&k| kinds.contains(k)) {
            let lane = &self.lanes[kind.index()];
            missed |= lane.dropped_through > since_id;
            records.extend(lane.records.iter().filter(|r| r.id > since_id).cloned());
        }
        records.sort_unstable_by_key(|r| r.id);
        Snapshot {
            latest_id: self.last_id,
            records,
            missed,
        }
    }

    /// 最新の通し番号（まだ積んでいなければ 0）。
    pub fn latest_id(&self) -> u64 {
        self.last_id
    }

    /// 積んだときに起こす種別の集合を差し替える。
    pub fn set_wake_kinds(&mut self, kinds: KindSet) {
        self.wake_kinds = kinds;
    }
}

impl Default for ResponseHistory {
    fn default() -> Self {
        Self::new()
    }
}

static STORE: Mutex<ResponseHistory> = Mutex::new(ResponseHistory::new());

// 積む口は kanade と UI のスレッドから呼ばれるので、毒されてもパニックせず中身を使い続ける。
fn store() -> MutexGuard<'static, ResponseHistory> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn push_to_store(ghost: Arc<str>, body: ResponseBody) {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let pushed = store().push(ghost, body, at);
    if pushed.is_some_and(|p| p.wake) {
        TickWaker::new().wake();
    }
}

/// kanade の外の口へ [`push_answer`] を設置する（2 度目以降は何もしない）。
pub fn connect_kanade() {
    let _ = areka_kanade::install_answer_outlet(push_answer);
}

/// kanade の外の口として設置する、受けた答えを積む関数。
pub fn push_answer(ghost: &str, answer: AcceptedAnswer) {
    push_to_store(Arc::from(ghost), ResponseBody::Answer(answer));
}

/// 送れたマウスの操作を積む。出入り（Hover）は捨てる。
pub fn push_mouse(ghost: &Arc<str>, input: MouseInput) {
    push_to_store(Arc::clone(ghost), ResponseBody::Mouse(input));
}

/// プロセスの履歴から、選んだ種別の `since_id` より後の記録を読む。
pub fn snapshot(kinds: KindSet, since_id: u64) -> Snapshot {
    store().snapshot(kinds, since_id)
}

/// プロセスの履歴の最新の通し番号。
pub fn latest_id() -> u64 {
    store().latest_id()
}

/// プロセスの履歴で、積んだときに tick を起こす種別の集合を差し替える。
pub fn set_wake_kinds(kinds: KindSet) {
    store().set_wake_kinds(kinds);
}
