//! trigger: 引き金の判定。
//!
//! `runonce`・`periodic,数値`・`talk,数値` の animation を「今の判定で始めるか・始めるなら何時に
//! 始まったことにするか」だけを決める。始まった後の進み方（コマの順・`-1` の停止・末尾の保持）は
//! 抽選の animation と同じ経路が受け持つので、ここは持たない。
//!
//! 状態は [`Armed`] 1 つ。面（一番上の面、または見えている部品 1 つ）が見え始めた時刻を起点に持ち、
//! 一番上でも部品でも同じ型・同じ関数を使う。乱数は読まない。始めない経路（隠れている・
//! 再生中・周の境目の前）は正常なので記録を出さない。
//!
//! - `runonce`: 見えている間に 1 回だけ。開始の時刻は見え始めの時刻。
//! - `periodic`: 見え始めからの経過を周期で割り（[`lap_of`]・丸めない）、周が進んだ判定で鳴る。
//!   開始の時刻は最新の周の境目そのもの（判定の時刻ではない）。
//! - 隠す・現す（バルーンの窓の閉じ・開き）: 隠れている間は鳴らず、現れた時刻が `periodic` の新しい
//!   起点になる。`runonce` の印は残る（開き直しでは鳴らない）。`talk` の数えは隠すと
//!   捨て、現すときに渡された数から数え直す。
//! - `talk`: 数え始めから数値分の文字ごとの区切りを、刻み 1 回分の文字の窓（[`TalkWindow`]）が
//!   越えた判定で鳴る。開始の時刻は区切りの文字が現れた時刻そのもの（判定の時刻ではない・見え始め
//!   より前なら見え始め）。
//!   1 回の窓で区切りを 2 つ以上越えたら、越えた区切りを古い順に全部、それぞれの開始の時刻で判定する
//!   （同じ時刻に重なった区切りは 1 つ）。数えは判定の後に [`Armed::advance_talk`] で進め、再生中に
//!   越えた区切りは後から鳴らない。消去で字が捨てられても、数えた字の数は減らない
//!   （[`Armed::realign_talk`]）。

use std::collections::{BTreeMap, BTreeSet};

use areka_sakura::ActorKey;
use dola::TimePoint;

use crate::state::Slot;
use crate::table::{LoopAnimation, LoopTrigger};
use crate::timeline::{elapsed_since, lap_of};

/// 面（一番上の面、または見えている部品 1 つ）が見え始めてからの引き金の状態。
pub(crate) struct Armed {
    /// 見えている間の起点。隠れている（バルーンの窓が閉じている）間は `None`。
    visible_since: Option<TimePoint>,
    /// `runonce` を鳴らした animation の番号（この状態が在る間は 2 度と鳴らさない）。
    fired: BTreeSet<u32>,
    /// `periodic` の animation ごとに、最後に判定した周（載っていなければ 0＝まだ）。
    last_lap: BTreeMap<u32, u64>,
    /// `talk` の数え（一番上の面の状態だけが持つ・部品は面の窓を借りるので `None`）。
    talk: Option<TalkCursor>,
}

/// スコープの文字の序数の数え。
pub(crate) struct TalkCursor {
    /// 最後の判定までに数えた序数（列の序数・消去で捨てた分だけ下がる）。
    seen: u64,
    /// 構えてから数えた字の数（単調非減少）。
    counted: u64,
}

/// 1 回の判定で `talk` に渡す文字の窓（面ごとに刻み 1 回作る・部品も同じ窓を使う）。
pub(crate) struct TalkWindow<'a> {
    /// 前の判定までに数えた字の数。
    pub(crate) counted: u64,
    /// 前の判定までに数えた序数。
    pub(crate) prev_seen: u64,
    /// 今見えている文字の序数。
    pub(crate) now_seen: u64,
    /// 序数 → 壁時刻。
    pub(crate) wall: &'a dyn Fn(u64) -> TimePoint,
}

impl Armed {
    /// 見え始めの時刻で構える（`open` が偽なら隠れた状態で構える）。
    ///
    /// `revealed` は今現れている文字の序数で、`talk` はここから 0 と数える（`None` なら数えを
    /// 持たない＝表に `talk` が無い面・窓が閉じている面・部品）。
    pub(crate) fn arm(at: TimePoint, open: bool, revealed: Option<u64>) -> Armed {
        Armed {
            visible_since: open.then_some(at),
            fired: BTreeSet::new(),
            last_lap: BTreeMap::new(),
            talk: revealed.map(TalkCursor::starting_at),
        }
    }

    /// 窓が閉じた: 起点と `talk` の数えを消す（`runonce` の印は残す。`periodic` の周は現すときに
    /// 置き直す）。隠れている間は文字を数えないので、数え終えた文字の刈り込みを止めない。
    pub(crate) fn hide(&mut self) {
        self.visible_since = None;
        self.talk = None;
    }

    /// 窓が開いた: 起点を置き直す（`periodic` の周は 0 から・`talk` は `revealed` を 0 と数え直す）。
    ///
    /// `revealed` は [`Armed::arm`] と同じ。
    pub(crate) fn show(&mut self, at: TimePoint, revealed: Option<u64>) {
        self.visible_since = Some(at);
        self.last_lap.clear();
        self.talk = revealed.map(TalkCursor::starting_at);
    }

    /// 在る状態へ窓の開け閉めを写す: 閉じたら隠し、開いたら `at` を新しい起点にして現す（同じなら
    /// 何もしない＝隠す・現すは 1 回ずつ）。`revealed` は [`Armed::arm`] と同じ。
    pub(crate) fn follow(&mut self, open: bool, at: TimePoint, revealed: Option<u64>) {
        match (open, self.visible_since.is_some()) {
            (true, false) => self.show(at, revealed),
            (false, true) => self.hide(),
            _ => {}
        }
    }

    /// 今の判定で `anim` を始めるなら、何時に始まったことにするかを、古い順に `out` へ入れ直す（再生中かは
    /// 見ず、状態も変えない）。
    ///
    /// 隠れている間は始めない。返すのは判定の時刻 `now` でなく開始の時刻（`runonce` は見え始め・
    /// `periodic` は周の境目・`talk` は区切りの文字が現れた時刻で、見え始めより前なら見え始め）。
    /// `runonce`・`periodic` は多くて 1 つ。`talk` は窓が越えた区切りの全部（同じ時刻は 1 つ）で、呼び手が
    /// 1 つずつ、その時刻に再生中かを測って決める。
    /// 呼び手は開始の時刻の順に並べ、その時刻までの働きのコマを当ててから、その時刻に再生中かを測って [`Armed::commit`] で決める。その時刻
    /// ちょうどに終わった再生は再生中でないので、長さが周期ちょうどの animation も毎周鳴り、遅れた刻みが
    /// 見た境目も、その時刻に再生中だったなら飛ばす。`talk` は `talk`（文字の
    /// 窓）が無ければ始めず、数えはここでは進めない（窓 1 つを一番上と部品の何本もの animation が読むので、
    /// 進めるのは全部の判定の後の [`Armed::advance_talk`]）。抽選の引き金と `always` はここへ来ない前提で、
    /// 来ても何も返さない。
    pub(crate) fn next_starts_into(
        &self,
        anim: &LoopAnimation,
        now: TimePoint,
        talk: Option<&TalkWindow<'_>>,
        out: &mut Vec<TimePoint>,
    ) {
        out.clear();
        let Some(since) = self.visible_since else {
            return;
        };
        match anim.trigger {
            LoopTrigger::Runonce => out.extend((!self.fired.contains(&anim.id)).then_some(since)),
            LoopTrigger::Periodic { period } => {
                let (lap, _) = lap_of(elapsed_since(now, since), period);
                // 周の数は経過を周期で割った商なので、掛け戻しは今の時刻を超えない。
                out.extend(
                    (lap > self.last_lap.get(&anim.id).copied().unwrap_or(0))
                        .then(|| since + period.mul_div(lap, 1)),
                );
            }
            LoopTrigger::Talk { every } => {
                let Some(window) = talk else {
                    return;
                };
                let every = u64::from(every.get());
                // 今見えている数が減った刻みは何も数えない。k 番目の区切りは k × every 字目で、
                // k × every − 1 ≥ counted なので序数は prev_seen 以後。
                let now_counted = window.counted + window.now_seen.saturating_sub(window.prev_seen);
                let first = window.counted / every + 1;
                // 見え始めより前には始めない（その刻みで新しく見えた部品は、見えた時刻に始まる）。
                out.extend((first..=now_counted / every).map(|k| {
                    (window.wall)(window.prev_seen + (k * every - 1 - window.counted)).max(since)
                }));
                // 字の時刻は単調なので、同じ時刻の区切りは隣り合う（最初の 1 つで始め、後ろは再生中）。
                out.dedup();
            }
            LoopTrigger::Random { .. }
            | LoopTrigger::BindRandom { .. }
            | LoopTrigger::Always { .. }
            | LoopTrigger::CallOnly => {}
        }
    }

    #[cfg(test)]
    pub(crate) fn next_starts(
        &self,
        anim: &LoopAnimation,
        now: TimePoint,
        talk: Option<&TalkWindow<'_>>,
    ) -> Vec<TimePoint> {
        let mut out = Vec::new();
        self.next_starts_into(anim, now, talk, &mut out);
        out
    }

    /// [`Armed::next_starts_into`] が返した `at` で決める（`playing` はその時刻に同じ animation が再生中か）。
    /// 再生中でなければ真を返す。再生中でも `periodic` は周の数えを進め、`runonce` は印を付ける（見送った
    /// 回は後から鳴らない＝過ぎた時刻で鳴り直して働きのコマを 2 度当てない）。
    pub(crate) fn commit(&mut self, anim: &LoopAnimation, at: TimePoint, playing: bool) -> bool {
        if let (LoopTrigger::Periodic { period }, Some(since)) = (anim.trigger, self.visible_since)
        {
            self.last_lap
                .insert(anim.id, lap_of(elapsed_since(at, since), period).0);
        }
        if anim.trigger == LoopTrigger::Runonce {
            self.fired.insert(anim.id);
        }
        !playing
    }

    /// `talk` の判定の後に、数えた序数を進める（面の窓 1 つにつき刻み 1 回）。
    ///
    /// 数えは単調: 今見えている数が減った刻み（消去で切り詰められた・起点が前へ飛んだ）は進めない。
    /// 数えを持たない状態（部品・表に `talk` が無い面）では何もしない。
    pub(crate) fn advance_talk(&mut self, now_seen: u64) {
        if let Some(cursor) = &mut self.talk
            && now_seen > cursor.seen
        {
            cursor.counted += now_seen - cursor.seen;
            cursor.seen = now_seen;
        }
    }

    /// 消去の知らせの後に呼ぶ: `dropped`（捨てた字の序数・昇順）のうち数え済みより前の数だけ数え済みの
    /// 序数を下げる（捨てた序数は次に届く字に振り直されるので、揃えないと次の字が数え済みに埋もれる）。
    /// 数えた字の数は変えない。前に無ければ何もしない。数えを持たなければ何もしない。
    pub(crate) fn realign_talk(&mut self, dropped: &[u64]) {
        if let Some(cursor) = &mut self.talk {
            cursor.seen -= dropped.partition_point(|&g| g < cursor.seen) as u64;
        }
    }

    /// 文字の窓を組むための（数えた字の数, 数え済みの序数）。数えを持たなければ `None`。
    pub(crate) fn talk_window_bounds(&self) -> Option<(u64, u64)> {
        self.talk
            .as_ref()
            .map(|cursor| (cursor.counted, cursor.seen))
    }
}

impl LoopTrigger {
    /// `runonce`・`periodic`・`talk` の 3 語か。
    pub(crate) fn is_word(&self) -> bool {
        matches!(
            self,
            LoopTrigger::Runonce | LoopTrigger::Periodic { .. } | LoopTrigger::Talk { .. }
        )
    }
}

/// 鳴らした記録（`runonce`・`periodic` は `info!`・`talk` は `debug!`）。`part` が `Some` なら欄 `part` と
/// 文言の「part 」を足す（一番上と部品で同じ行の形）。3 語でない引き金は記録しない。
pub(crate) fn log_fired(
    anim: &LoopAnimation,
    started_at: TimePoint,
    scope: &ActorKey,
    slot: Slot,
    part: Option<&dyn std::fmt::Display>,
) {
    let who = if part.is_some() { "part " } else { "" };
    // None の欄は記録されない（一番上の行は part の欄を持たない）。
    let part = part.map(tracing::field::display);
    match anim.trigger {
        LoopTrigger::Runonce => tracing::info!(
            scope = scope.as_str(),
            slot = ?slot,
            part,
            animation_id = anim.id,
            %started_at,
            "seriko: {who}trigger runonce を鳴らした（再生開始・先頭コマから・要件 2.1）"
        ),
        LoopTrigger::Periodic { .. } => tracing::info!(
            scope = scope.as_str(),
            slot = ?slot,
            part,
            animation_id = anim.id,
            %started_at,
            "seriko: {who}trigger periodic を鳴らした（再生開始・先頭コマから・要件 3.1）"
        ),
        LoopTrigger::Talk { .. } => tracing::debug!(
            scope = scope.as_str(),
            slot = ?slot,
            part,
            animation_id = anim.id,
            %started_at,
            "seriko: {who}trigger talk を鳴らした（再生開始・先頭コマから・要件 4.1）"
        ),
        _ => {}
    }
}

impl TalkCursor {
    /// `revealed` 文字が現れている時点から数え始める。
    fn starting_at(revealed: u64) -> TalkCursor {
        TalkCursor {
            seen: revealed,
            counted: 0,
        }
    }
}

#[cfg(test)]
#[path = "trigger_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "trigger_realign_tests.rs"]
mod realign_tests;
