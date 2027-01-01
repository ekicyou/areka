//! MAKOTO の鎖の入れ物（台詞をゴースト側、シェル側の順に DLL へ通す）。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use areka_kanade::shiori::real::IDLE_INTERVAL;

use crate::makoto_link::{GraceOver, Link, LinkBoard, LinkCell, spawn_link};
use crate::makoto_wiring::{LinkPlan, MakotoLimits, MakotoSide};

/// 片側ずつの DLL。写しは同じ DLL を指し、最後の写しが落ちると DLL が降りる。
#[derive(Clone, Default)]
struct Sides {
    ghost: Arc<[Link]>,
    shell: Arc<[Link]>,
}

/// 1 体のゴーストの鎖。落とすと、全部の DLL が自分で降りる。
pub struct MakotoHost {
    limits: MakotoLimits,
    board: Arc<LinkBoard>,
    /// 接続のスレッドは [`LinkBoard`] を持つ。仕事の送り端をそこへ置くとスレッドが終わらないので、別に持つ。
    sides: Mutex<Sides>,
    next_seq: AtomicU64,
}

impl MakotoHost {
    /// 両側とも 0 本の鎖を作る。
    #[must_use]
    pub fn new(limits: MakotoLimits) -> Arc<Self> {
        Arc::new(Self {
            limits,
            board: Arc::default(),
            sides: Mutex::default(),
            next_seq: AtomicU64::new(0),
        })
    }

    /// 渡された上限。片付けの期限は、呼び手がこれから決める。
    #[must_use]
    pub fn limits(&self) -> MakotoLimits {
        self.limits
    }

    /// 台詞を鎖へ通し、最後の結果を返す。kanade のスレッドだけが呼ぶ。
    ///
    /// 読み込み中の DLL は待つ。使えない DLL は飛ばし、台詞が空になったら残りを呼ばない。
    /// 片付けの期限を過ぎたら、待っている DLL を切り、残りを呼ばずにそこまでの台詞を返す。
    #[must_use]
    pub fn translate(&self, script: &str, source_id: &str) -> String {
        let sides = self.lock_sides().clone();
        let mut script = script.to_owned();
        if script.is_empty() || sides.ghost.is_empty() && sides.shell.is_empty() {
            return script;
        }
        let _translating = self.board.start_translation();
        for link in sides.ghost.iter().chain(sides.shell.iter()) {
            if script.is_empty() {
                break;
            }
            let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
            match link.execute(seq, &script, source_id) {
                Ok(Some(result)) => script = result,
                Ok(None) => {}
                Err(GraceOver) => break,
            }
        }
        script
    }

    /// 片側の中身を入れ替え、前の中身の降ろしを始める。待たずに戻る。
    ///
    /// 翻訳の最中の台詞は前の中身のまま終え、前の DLL はその後で降りる。次の台詞から新しい中身を使う。
    ///
    /// # Errors
    /// 片付けに入った後は、DLL を 1 本も起こさずに断る。
    pub fn swap(
        self: &Arc<Self>,
        side: MakotoSide,
        plans: Vec<LinkPlan>,
    ) -> Result<RetiredLinks, TeardownBegun> {
        // 調べてから入れ終わるまで放さない。間に片付けに入っても、起こした DLL は降ろす手が見つける。
        let mut sides = self.lock_sides();
        if self.board.teardown_begun() {
            drop(sides);
            return Err(TeardownBegun);
        }
        let links = plans
            .into_iter()
            .map(|plan| spawn_link(&self.board, plan, IDLE_INTERVAL))
            .collect();
        let place = match side {
            MakotoSide::Ghost => &mut sides.ghost,
            MakotoSide::Shell => &mut sides.shell,
        };
        let retired = std::mem::replace(place, links);
        drop(sides);
        Ok(RetiredLinks {
            cells: retired.iter().map(|link| link.cell.clone()).collect(),
        })
    }

    /// 片付けに入る。応答と読み込みは `until` まで待つ。2 回目からは早い方の期限が残る。
    pub fn begin_teardown(&self, until: Instant) {
        self.board.begin_teardown(until, None);
    }

    /// 溜まった通知を捨てるか。片付けに入ったとき翻訳の最中だったら真で、その後は変わらない。
    #[must_use]
    pub fn discard_backlog(&self) -> bool {
        self.board.discard_backlog()
    }

    /// 残っている全部の DLL の降ろしを始める。待たずに戻る。
    ///
    /// 翻訳の最中の DLL は、その台詞が終わってから降りる。
    pub fn start_unload(&self) {
        let sides = std::mem::take(&mut *self.lock_sides());
        drop(sides);
    }

    /// 応答の期限と降ろしの期限を、それぞれ今より早い方へ縮める。片付けに入る前なら、片付けに入る。
    pub fn hurry(&self, reply_until: Instant, unload_until: Instant) {
        self.board.begin_teardown(reply_until, Some(unload_until));
    }

    /// 入れ替えで外した分も含め、全部の DLL が終わるのを待ち、`until` が来たら残りを終わらせる。
    ///
    /// 先に [`Self::start_unload`] を呼ぶこと（呼ばないと、動いている DLL も降ろさずに終わらせる）。
    /// 終わらせた DLL が片付くのは待たない。待つ間に [`Self::hurry`] が縮めた期限にも従う。
    pub fn wait_unloaded(&self, until: Instant) {
        self.board.wait_unloaded(until);
    }

    /// 持ち手が panic しても中身は送り端の並びなので、そのまま使い続ける。
    fn lock_sides(&self) -> MutexGuard<'_, Sides> {
        self.sides
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// 入れ替えで外した DLL。落としても降ろしは続く。
#[derive(Debug)]
pub struct RetiredLinks {
    /// 仕事の送り端は持たない。持つと、待っている間に DLL が降りない。
    cells: Vec<LinkCell>,
}

impl RetiredLinks {
    /// 外した DLL が全部終わるのを、`until` まで待つ。間に合わなかった DLL も終わらせず、降ろしを続けさせる。
    pub fn wait(self, until: Instant) {
        for cell in &self.cells {
            cell.wait_gone(until);
        }
    }
}

/// 片付けに入った後なので、鎖を入れ替えられない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeardownBegun;

#[cfg(test)]
#[path = "makoto_chain_tests.rs"]
mod makoto_chain_tests;
