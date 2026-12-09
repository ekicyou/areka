//! 起床の旗——「次の画面更新で仕事があるか」をプロセス共有のビット集合で持つ。
//!
//! # 何のためか
//!
//! 画面更新のたびに 13 本のスケジュールを全部回すと、見た目が 1 画素も変わらない回でも
//! CPU を使う。変化が生じた側が**旗を立て**、画面更新のたびに UI スレッドが**旗を読んで
//! 倒す**——この 1 往復だけで「回す／省略する」を決められるようにするのが本モジュールである。
//! 旗そのものは判断をしない。回すかどうかを決めるのは純関数 `tick_gate::should_run` で、
//! 両者をつなぐのは `EcsWorld::decide_tick` である。
//!
//! # 誰が立てるか（生産者）
//!
//! 旗は**変化を起こした側**が立てる。旗ごとの持ち主は次のとおり。
//!
//! - [`POINTER`] — ポインタ入力の投入（`pointer/buffers.rs`）とポインタ系メッセージの受理
//! - [`DRAG`] — ドラッグ中（毎画面更新で回す必要があるので、tick の末尾で自分で立て直す）
//!   World を借りられない間のドラッグの扱い（`drag/reentry.rs`）は、受けたメッセージを配送表と同じ写像で立てる
//! - [`WINDOW_CMD`] — 窓書込指令の積み上げ（`command.rs` の enqueue）
//! - [`ZORDER`] — Z 順の要求（`window/zorder_pair_maintain.rs` の `ReassertZOrder` 維持）
//!   この行は**ファイル名で**書く。決定論テスト（`tick_gate_tests.rs`）が「旗を立てている
//!   ファイルの名前がこの行に現れるか」を機械で照合しているので、型名や関数名へ言い換えると
//!   その照合が落ちる。
//! - [`WM_GEOMETRY`] — 幾何・DPI・表示構成・活性化・表示／破棄系メッセージの受理
//! - [`APP`] — アプリが公開の口（`tick_waker.rs` の `TickWaker`・`WakingSender`）で起こした
//! - [`ANIM`] — dola アニメータに活性がある
//! - [`REARM`] — 「まだ仕事がある」ので次の画面更新を予約する（文字送りの控え待ちなど）
//! - [`GRAPHICS`] — 描画基盤が無効・初期化待ち、作り直しや描画の失敗の試し直し
//! - [`FORCE`] — 明示の全走要求（起動直後・テスト・素性の分からない入来）
//!
//! 立てる側はどのスレッドからでもよく、何度立てても同じ（冪等）。錠は取らない。
//!
//! # 誰が読むか（消費者）
//!
//! 読むのは UI スレッドの 1 箇所だけで、画面更新（vblank）1 回につき [`take`] を 1 度呼ぶ。
//! [`take`] は旗を原子的に読み取って同時に倒すので、**倒した直後に立った旗は次の読み取りで
//! 拾える**。取りこぼしは起きず、遅れは最大でも画面更新 1 周期に収まる。
//!
//! # 待ち時間（期限）
//!
//! 「この時刻にもう一度見たい」という要求は預ける口が 2 つある。dola の時刻
//! （`dola::TimePoint`）を持つ側は [`arm_deadline`] でその時刻をそのまま預け、dola と関係ない
//! 側は [`arm_after`] で今からの長さを預ける（長さを時刻へ直すのは [`arm_after`] の中だけで、
//! そこだけが `dola::now()` を読む）。預かるのは**最も早い 1 つ**だけで、後から遅い時刻を
//! 入れても早い方が残る。[`take`] は渡された「今」（`dola::now()` の物差し）で期限が
//! 到来していれば `deadline_due` を立てて期限を倒し、まだなら期限をそのまま残す。
//!
//! # 疑わしいときは回す
//!
//! [`wake_bits_for_message`] は既知のウィンドウメッセージを旗へ写す純関数である。表に
//! 無いメッセージは [`FORCE`]（＝全走）へ落とす。旗を立て忘れて反応しなくなるより、
//! 余分に回る方が安全である——という判断であり、心拍・起動直後の全走と合わせて三重の
//! 安全網になっている。
//!
//! `WM_NCHITTEST` と `WM_SETCURSOR` を [`POINTER`] に入れているのは、この 2 つが
//! **ポインタが動いたときに届く**メッセージだからである（カーソルが止まっていれば 1 通も
//! 来ない）。したがって「ポインタ入力があった」の合図として過不足がない。

use std::ops::{BitOr, BitOrAssign};
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::time::Duration;

use dola::{TimePoint, TimeSpan};

use crate::bindings::{
    WM_ACTIVATE, WM_ACTIVATEAPP, WM_CANCELMODE, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEHOVER, WM_MOUSEHWHEEL, WM_MOUSELEAVE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE,
    WM_NCACTIVATE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMBUTTONDBLCLK, WM_NCMBUTTONDOWN, WM_NCMBUTTONUP, WM_NCMOUSELEAVE,
    WM_NCMOUSEMOVE, WM_NCRBUTTONDBLCLK, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WM_NCXBUTTONDBLCLK,
    WM_NCXBUTTONDOWN, WM_NCXBUTTONUP, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR,
    WM_SETTINGCHANGE, WM_SHOWWINDOW, WM_SIZE, WM_STYLECHANGED, WM_WINDOWPOSCHANGED,
    WM_WINDOWPOSCHANGING, WM_XBUTTONDBLCLK, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

// ============================================================ 旗のビット集合

/// 起床の理由を表すビット集合。1 本の旗はビット 1 つで、OR で束ねられる。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WakeBits(pub u32);

impl WakeBits {
    /// 旗が 1 本も立っていない状態。
    pub const NONE: WakeBits = WakeBits(0);

    /// 生のビットを取り出す。
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// `other` の旗をすべて含むか（部分集合の判定）。
    #[cfg(test)]
    pub const fn contains(self, other: WakeBits) -> bool {
        self.0 & other.0 == other.0
    }

    /// 2 つの旗を束ねる（`const` 文脈でも使える [`BitOr`] の別名）。
    pub const fn union(self, other: WakeBits) -> WakeBits {
        WakeBits(self.0 | other.0)
    }
}

impl BitOr for WakeBits {
    type Output = WakeBits;

    fn bitor(self, rhs: WakeBits) -> WakeBits {
        self.union(rhs)
    }
}

impl BitOrAssign for WakeBits {
    fn bitor_assign(&mut self, rhs: WakeBits) {
        self.0 |= rhs.0;
    }
}

/// ポインタ入力の投入・ポインタ系メッセージの受理。
pub const POINTER: WakeBits = WakeBits(1 << 0);
/// ドラッグ中（毎画面更新で回す・tick 末尾で自分で立て直す）。
pub const DRAG: WakeBits = WakeBits(1 << 1);
/// 窓書込指令の積み上げ（`command.rs` の enqueue）。
pub const WINDOW_CMD: WakeBits = WakeBits(1 << 2);
/// Z 順の要求（スコープ内ペアの維持・タグ入口）。
///
/// 生産者の名前はここに書かない——名簿はモジュール冒頭のただ 1 つとし、写しを増やさない
/// （[`APP`] と同じ流儀。写しが 2 つあると片方だけが古くなり、しかも静かに古くなる）。
pub const ZORDER: WakeBits = WakeBits(1 << 3);
/// 幾何・DPI・表示構成・活性化・表示／破棄系メッセージの受理。
pub const WM_GEOMETRY: WakeBits = WakeBits(1 << 4);
/// アプリが公開の口で起こした。
pub const APP: WakeBits = WakeBits(1 << 5);
/// dola アニメータに活性がある。
pub const ANIM: WakeBits = WakeBits(1 << 6);
/// 次の画面更新の予約（「まだ仕事がある」系）。
pub const REARM: WakeBits = WakeBits(1 << 7);
/// 描画基盤が無効・初期化待ち、作り直しや描画の失敗の試し直し。
pub const GRAPHICS: WakeBits = WakeBits(1 << 8);
/// 明示の全走要求（起動直後・テスト・素性の分からない入来）。
pub const FORCE: WakeBits = WakeBits(1 << 9);

/// 旗の名前表（ログと決定論テストが読む）。並びはビット 0..9 の順である。
pub const ALL: [(&str, WakeBits); 10] = [
    ("POINTER", POINTER),
    ("DRAG", DRAG),
    ("WINDOW_CMD", WINDOW_CMD),
    ("ZORDER", ZORDER),
    ("WM_GEOMETRY", WM_GEOMETRY),
    ("APP", APP),
    ("ANIM", ANIM),
    ("REARM", REARM),
    ("GRAPHICS", GRAPHICS),
    ("FORCE", FORCE),
];

// ================================================================ 読み取り結果

/// [`take`] が返す 1 回分の読み取り結果。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WakeSnapshot {
    /// 読み取った時点で立っていた旗（読み取りと同時に倒されている）。
    pub bits: u32,
    /// 預けてあった期限が到来していたか（到来していれば期限も倒されている）。
    pub deadline_due: bool,
}

impl WakeSnapshot {
    /// 旗も期限の到来も無い＝この画面更新で回す理由がない。
    pub fn is_empty(&self) -> bool {
        self.bits == 0 && !self.deadline_due
    }
}

// ==================================================================== 実体

/// 期限が預けられていないことを表す番兵。
const NO_DEADLINE: i64 = i64::MAX;

/// 旗と期限を持つ実体。
///
/// プロセス共有の [`GLOBAL`] が本番の唯一の実体だが、型としては素の構造体なので、
/// 決定論テストは自分専用の実体を作って調べられる（並列に走る他のテストの書き換えが
/// 見えない）。錠は 1 つも使わない——立てるのは `fetch_or`、期限は `fetch_min`、
/// 読み取りは `swap` で、いずれも待たない。
struct Wake {
    /// 立っている旗。
    bits: AtomicU32,
    /// 預かっている最も早い期限（`TimePoint::as_ticks` の 100ns の値。[`NO_DEADLINE`] なら無し）。
    deadline_ticks: AtomicI64,
}

impl Wake {
    /// 旗も期限も無い状態で作る。
    const fn new() -> Wake {
        Wake {
            bits: AtomicU32::new(0),
            deadline_ticks: AtomicI64::new(NO_DEADLINE),
        }
    }

    /// 旗を立てる（原子的な OR・冪等・任意のスレッドから）。
    fn mark(&self, bits: WakeBits) {
        if bits == WakeBits::NONE {
            return;
        }
        self.bits.fetch_or(bits.bits(), Ordering::AcqRel);
    }

    /// 期限を預ける。既に預かっている期限の方が早ければそちらを残す。
    ///
    /// 番兵の 1 つ手前で頭打ちにするので、[`NO_DEADLINE`] と取り違えることはない。
    fn arm_deadline(&self, at: TimePoint) {
        let ticks = at.as_ticks().min(NO_DEADLINE - 1);
        self.deadline_ticks.fetch_min(ticks, Ordering::AcqRel);
    }

    /// 旗を読んで倒し、期限の到来を添えて返す。
    ///
    /// 期限を倒すのは到来していたときだけで、しかも**読んだ値のままなら**倒す
    /// （`compare_exchange`）。読んでから倒すまでの隙間に、より早い期限が別スレッドから
    /// 預けられた場合、その期限は消えずに残る。
    fn take(&self, now: TimePoint) -> WakeSnapshot {
        let bits = self.bits.swap(0, Ordering::AcqRel);

        let deadline = self.deadline_ticks.load(Ordering::Acquire);
        let deadline_due = deadline != NO_DEADLINE && deadline <= now.as_ticks();
        if deadline_due {
            let _ = self.deadline_ticks.compare_exchange(
                deadline,
                NO_DEADLINE,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        }

        WakeSnapshot { bits, deadline_due }
    }
}

/// プロセス共有の実体（本番はこの 1 つだけ）。
static GLOBAL: Wake = Wake::new();

/// 旗を立てる（原子的な OR）。どのスレッドからでも何度でも呼んでよい（冪等）。
pub fn mark(bits: WakeBits) {
    GLOBAL.mark(bits);
}

/// 期限を dola の時刻で預ける。最も早い 1 つだけが残る。
pub fn arm_deadline(at: TimePoint) {
    GLOBAL.arm_deadline(at);
}

/// 期限を今からの長さで預ける。最も早い 1 つだけが残る。
pub fn arm_after(wait: Duration) {
    GLOBAL.arm_deadline(deadline_after(dola::now(), wait));
}

/// `now` から `wait` 後の時刻。`TimeSpan` に収まらない長さは端で止まる。
fn deadline_after(now: TimePoint, wait: Duration) -> TimePoint {
    now + TimeSpan::try_from(wait).unwrap_or(TimeSpan::MAX)
}

/// 旗を読んで倒す。画面更新 1 回につき UI スレッドが 1 度だけ呼ぶ。
///
/// 読み取りの後に立った旗は次の呼び出しで拾える。`now` は `dola::now()` の物差しの「今」。
pub fn take(now: TimePoint) -> WakeSnapshot {
    GLOBAL.take(now)
}

// ============================================================== 写像表

/// 既知のウィンドウメッセージと立てる旗の対応表。
///
/// [`wake_bits_for_message`] はこの表を引くだけなので、旗を足す・変えるのはここ 1 か所。
/// 幾何・DPI・表示構成・活性化・表示／破棄は窓の形と見え方が変わりうるので `WM_GEOMETRY`、
/// ポインタはポインタが動いた／押されたときにだけ届くので `POINTER`。
pub const KNOWN_MESSAGE_TABLE: &[(u32, WakeBits)] = &[
    // 幾何・DPI・表示構成・活性化・表示／破棄
    (WM_WINDOWPOSCHANGING as u32, WM_GEOMETRY),
    (WM_WINDOWPOSCHANGED as u32, WM_GEOMETRY),
    (WM_SIZE as u32, WM_GEOMETRY),
    (WM_MOVE as u32, WM_GEOMETRY),
    (WM_DPICHANGED as u32, WM_GEOMETRY),
    (WM_DISPLAYCHANGE as u32, WM_GEOMETRY),
    (WM_SETTINGCHANGE as u32, WM_GEOMETRY),
    (WM_ACTIVATE as u32, WM_GEOMETRY),
    (WM_ACTIVATEAPP as u32, WM_GEOMETRY),
    (WM_NCACTIVATE as u32, WM_GEOMETRY),
    (WM_SHOWWINDOW as u32, WM_GEOMETRY),
    (WM_DESTROY as u32, WM_GEOMETRY),
    (WM_NCDESTROY as u32, WM_GEOMETRY),
    (WM_CLOSE as u32, WM_GEOMETRY),
    (WM_STYLECHANGED as u32, WM_GEOMETRY),
    (WM_ENTERSIZEMOVE as u32, WM_GEOMETRY),
    (WM_EXITSIZEMOVE as u32, WM_GEOMETRY),
    // ポインタ（クライアント領域）
    (WM_MOUSEMOVE as u32, POINTER),
    (WM_MOUSELEAVE as u32, POINTER),
    (WM_MOUSEHOVER as u32, POINTER),
    (WM_SETCURSOR as u32, POINTER),
    (WM_NCHITTEST as u32, POINTER),
    (WM_MOUSEACTIVATE as u32, POINTER),
    (WM_LBUTTONDOWN as u32, POINTER),
    (WM_LBUTTONUP as u32, POINTER),
    (WM_LBUTTONDBLCLK as u32, POINTER),
    (WM_RBUTTONDOWN as u32, POINTER),
    (WM_RBUTTONUP as u32, POINTER),
    (WM_RBUTTONDBLCLK as u32, POINTER),
    (WM_MBUTTONDOWN as u32, POINTER),
    (WM_MBUTTONUP as u32, POINTER),
    (WM_MBUTTONDBLCLK as u32, POINTER),
    (WM_XBUTTONDOWN as u32, POINTER),
    (WM_XBUTTONUP as u32, POINTER),
    (WM_XBUTTONDBLCLK as u32, POINTER),
    (WM_MOUSEWHEEL as u32, POINTER),
    (WM_MOUSEHWHEEL as u32, POINTER),
    (WM_CAPTURECHANGED as u32, POINTER),
    (WM_CANCELMODE as u32, POINTER),
    // ポインタ（非クライアント領域）
    (WM_NCMOUSEMOVE as u32, POINTER),
    (WM_NCMOUSELEAVE as u32, POINTER),
    (WM_NCLBUTTONDOWN as u32, POINTER),
    (WM_NCLBUTTONUP as u32, POINTER),
    (WM_NCLBUTTONDBLCLK as u32, POINTER),
    (WM_NCRBUTTONDOWN as u32, POINTER),
    (WM_NCRBUTTONUP as u32, POINTER),
    (WM_NCRBUTTONDBLCLK as u32, POINTER),
    (WM_NCMBUTTONDOWN as u32, POINTER),
    (WM_NCMBUTTONUP as u32, POINTER),
    (WM_NCMBUTTONDBLCLK as u32, POINTER),
    (WM_NCXBUTTONDOWN as u32, POINTER),
    (WM_NCXBUTTONUP as u32, POINTER),
    (WM_NCXBUTTONDBLCLK as u32, POINTER),
];

/// ウィンドウメッセージを起床の旗へ写す純関数。
///
/// [`KNOWN_MESSAGE_TABLE`] を引き、表に無いメッセージは [`FORCE`]（全走）へ落とす——
/// **疑わしいときは回す**。旗を立て忘れて反応しなくなる方が、余分に 1 回回るより
/// 高くつくからである。
///
/// 副作用は無い。旗を立てるのは呼び出し側（メッセージの配送点）の仕事である。
pub fn wake_bits_for_message(msg: u32) -> WakeBits {
    KNOWN_MESSAGE_TABLE
        .iter()
        .find(|(known, _)| *known == msg)
        .map_or(FORCE, |(_, bits)| *bits)
}

#[cfg(test)]
#[path = "tick_wake_tests.rs"]
mod tests;
