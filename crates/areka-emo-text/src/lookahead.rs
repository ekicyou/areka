//! # lookahead — 合図 1 つで状態を進める唯一の規則と、先渡しの空回し（純粋層）
//!
//! 本番の合図の適用（[`crate::actor::TextLayerRuntime::apply_cue`]）と、トークの先渡しを
//! 空回しで流す側（[`TalkLookahead::install`]）は、どちらも [`advance_state`] を呼んで状態を
//! 進める。行き先（`\s` の解決を含む）を求める規則を 2 つに分けて持たないためである。
//! 追記の始まり（`\C` の合図・列の頭にだけ在る）だけは本番だけが当て（`actor_append.rs`）、空回しは
//! 切った後の状態から残りを流す。切る位置が画面に見せた字で決まり、空回しには分からないためである。
//!
//! [`TalkLookahead`] は空回しの結果を「場所 × 区間の番号 → 区間の全文」として覚える。区間の
//! 番号は「先渡しを受け取ってからの全消去の回数（場所に状態があるかに関わらず）＋その場所の
//! `\c` の回数」で、状態の層が数える消去の回数（状態のある場所だけ進む）は使わない——
//! 先渡しと頭の全消去の間にバルーンの装着で場所ができると、そちらは 1 つずれるため。
//!
//! **層規律**: 純粋層。時計も窓も `World` も見ない（`PURE_SOURCES` に載せて走査する）。

use std::collections::{BTreeMap, BTreeSet};

use dola::cue::{ActorKey, CueCommand, TalkCue};
use tracing::{debug, warn};

use crate::actor::SurfaceRef;
use crate::place::{PlaceKey, TextPlace};
use crate::reveal_fade::RevealMode;
use crate::segment::{SegmentPlan, segment_plan};
use crate::state::{ActorTextState, SurfaceKeyOutcome, TextLayerState, is_append_carrier};
use crate::talk_owner::TalkOwner;
use crate::typeset_plan::{TypesetPlan, TypesetRule, typeset_plan};

/// 借りた形の `\s` の閉包（[`crate::actor::SurfaceKeyResolver`] の中身）。
pub(crate) type ResolveSurface<'a> = dyn Fn(&ActorKey, SurfaceRef<'_>) -> SurfaceKeyOutcome + 'a;

/// 合図 1 つで状態を進める。`\s` は `resolve` で番号に解いて行き先へ渡し（閉包が無ければ読まない）、
/// そのあと `state.apply_cue(cue)` を呼び、その答え（名前の形の `\b` の箱が無かったか）を返す。
///
/// 同じ状態・同じ閉包・同じ合図なら同じ結果になる。描画の全消し要求や選択肢の写しの後始末は
/// 状態の外の話なので、ここでは扱わない（呼ぶ側の結線が持つ）。
pub(crate) fn advance_state(
    state: &mut TextLayerState,
    resolve: Option<&ResolveSurface<'_>>,
    cue: &TalkCue,
) -> bool {
    route_cue(state, resolve, cue);
    state.apply_cue(cue)
}

/// 合図が `\s` なら `resolve` で番号に解いて行き先へ渡す（閉包が無ければ読まない）。字の出方には触らない。
pub(crate) fn route_cue(
    state: &mut TextLayerState,
    resolve: Option<&ResolveSurface<'_>>,
    cue: &TalkCue,
) {
    let surface = match &cue.command {
        CueCommand::Emote { key } => Some(SurfaceRef::Key(key)),
        CueCommand::ShowSurface { id } => Some(SurfaceRef::Id(*id)),
        _ => None,
    };
    if let Some(surface) = surface {
        match resolve {
            Some(resolve) => state.route_surface(&cue.actor, resolve(&cue.actor, surface)),
            None => {
                debug!(actor = %cue.actor, ?surface, "解決の閉包が無い——\\s を読まない（行き先は普通のバルーン）")
            }
        }
    }
}

/// 先渡しを受け取ってからの消去の数え（区間の番号の元）。空回しと本番で同じ数え方をする。
#[derive(Clone, Default)]
struct ClearCounts {
    /// 全消去の回数（場所に状態があるかに関わらず進む）。
    all: u64,
    /// 場所ごとの `\c` の回数。
    by_place: BTreeMap<PlaceKey, u64>,
}

impl ClearCounts {
    /// 場所の今の区間の番号。
    fn number(&self, place: &PlaceKey) -> u64 {
        self.all + self.by_place.get(place).copied().unwrap_or(0)
    }

    /// 合図 1 つを数える（`dest` はその合図の行き先＝`\c` で消される場所）。
    fn count(&mut self, cue: &TalkCue, dest: &PlaceKey) {
        match cue.command {
            CueCommand::ClearAll => self.all += 1,
            CueCommand::Clear => *self.by_place.entry(dest.clone()).or_default() += 1,
            _ => {}
        }
    }
}

/// 区間の全文 1 つ: その区間が終わる時点の内容の写しと、その区切り（最初に要ったときに 1 度だけ計算）。
#[derive(Debug)]
struct Section {
    content: ActorTextState,
    plan: Option<SegmentPlan>,
    /// 禁則とぶら下げの計画と、それを作った設定。
    typeset: Option<(TypesetRule, TypesetPlan)>,
    /// `typeset` を作った回数（検査だけの数）。
    #[cfg(test)]
    typeset_runs: u32,
}

/// 配置に使う字の列（[`TalkLookahead::basis`] の答え）。
pub(crate) enum Basis<'a> {
    /// 区間の全文で配置する（届いた内容は全文の先頭と一致している）。
    Full {
        content: &'a ActorTextState,
        plan: &'a SegmentPlan,
    },
    /// 届いた字だけで配置する。
    Arrived,
}

/// 追記の台本の先渡しか（追記の合図は列の頭にだけ在る）。
pub(crate) fn is_append_talk(upcoming: &[TalkCue]) -> bool {
    upcoming
        .first()
        .is_some_and(|cue| is_append_carrier(&cue.command))
}

/// `full` の先頭が届いた内容 `arrived` と一致するか: 字の列（改行・カーソル移動を含む）・
/// 字ごとの装飾番号・装飾の表の 3 つとも、届いたぶんが全文の先頭と同じ。
fn begins_with(full: &ActorTextState, arrived: &ActorTextState) -> bool {
    full.items().starts_with(arrived.items())
        && full.glyph_styles().starts_with(arrived.glyph_styles())
        && full.styles().starts_with(arrived.styles())
}

/// 先渡しの空回しで求めた区間の全文の持ち主。
///
/// 正本ではない（届いた字の正本は `TextLayerState`）。本番の状態を書き換えない。
#[derive(Default)]
pub(crate) struct TalkLookahead {
    /// 場所 × 区間の番号 → その区間の全文。
    sections: BTreeMap<(PlaceKey, u64), Section>,
    /// 先渡しを受け取ってからの消去の数え（本番の合図で進む）。
    counts: ClearCounts,
    /// warn を出し済みの（場所, 区間の番号）。
    warned: BTreeSet<(PlaceKey, u64)>,
    /// トークの持ち主の欄（先渡しの列の写しを持つ）。
    pub(crate) talk: TalkOwner,
}

impl TalkLookahead {
    /// 先渡しを受け取る: 今の状態の写しで空回しし、区間の全文を入れ替える。
    /// 返すのは空回しが求めた区間の数（前のトークから持ち越した区間は数えない）。
    pub(crate) fn install(
        &mut self,
        state: &TextLayerState,
        resolve: Option<&ResolveSurface<'_>>,
        upcoming: &[TalkCue],
    ) -> usize {
        // 持ち越し: 場所ごとに今の区間の全文と warn 済みの印だけを取り置く。
        let counts = std::mem::take(&mut self.counts);
        let carried: Vec<(PlaceKey, Section)> = std::mem::take(&mut self.sections)
            .into_iter()
            .filter(|((place, n), _)| *n == counts.number(place))
            .map(|((place, _), content)| (place, content))
            .collect();
        let warned: Vec<PlaceKey> = std::mem::take(&mut self.warned)
            .into_iter()
            .filter(|(place, n)| *n == counts.number(place))
            .map(|(place, _)| place)
            .collect();
        // 空回しは自前の数えを 0 から振り、印つきの写しで流す（本番の数えは上の take で 0 に戻した）。
        self.rehearse(
            state.rehearsal_copy(),
            ClearCounts::default(),
            BTreeSet::new(),
            resolve,
            upcoming,
        );
        let derived = self.sections.len();
        // 持ち越しを番号 0 へ。空回しが番号 0 に控えた場所は空回しの側を採る。warn 済みの印も
        // 持ち越しの一部だが、空回しが全文を求め直した場所では空回しの側（印なし）を採る
        // ＝新しい全文との食い違いは改めて 1 度記録する。
        self.warned = warned
            .into_iter()
            .map(|place| (place, 0))
            .filter(|key| !self.sections.contains_key(key))
            .collect();
        for (place, section) in carried {
            self.sections.entry((place, 0)).or_insert(section);
        }
        // やり直しのために列を覚える。
        self.talk.upcoming = Some(upcoming.to_vec());
        self.talk.delivered = 0;
        derived
    }

    /// 追記の台本の先渡しなら列だけを控えて真を返す（全文・数え・warn 済みの印は前のまま）。
    /// 届いた字は合図が当たるまで切られないので、先に全文を替えると食い違う。
    pub(crate) fn hold_append(&mut self, upcoming: &[TalkCue]) -> bool {
        let append = is_append_talk(upcoming);
        if append {
            self.talk.upcoming = Some(upcoming.to_vec());
            self.talk.delivered = 0;
        }
        append
    }

    /// 本番の合図 1 つを見て、消去と届いた数を数える（状態を進める前に呼ぶ）。`dest` はその合図の行き先。
    /// 消去で番号が進んだ場所の、前の番号の全文と warn 済みの印はここで捨てる。
    /// 合図が先渡しの列の次の合図と同じでなければ、列を捨てる（以後やり直さない）。
    pub(crate) fn note_cue(&mut self, cue: &TalkCue, dest: &PlaceKey) {
        self.counts.count(cue, dest);
        if matches!(cue.command, CueCommand::Clear | CueCommand::ClearAll) {
            let counts = &self.counts;
            self.sections
                .retain(|(place, n), _| *n >= counts.number(place));
            self.warned.retain(|(place, n)| *n >= counts.number(place));
        }
        let Some(upcoming) = &self.talk.upcoming else {
            return;
        };
        if upcoming.get(self.talk.delivered) == Some(cue) {
            self.talk.delivered += 1;
        } else {
            debug!(actor = %cue.actor, delivered = self.talk.delivered, "先渡しの列に無い合図——列を捨てる（以後やり直さない）");
            self.talk.upcoming = None;
        }
    }

    /// 空回しをやり直す: 今の状態の写しから、先渡しの列のまだ届いていない残りを流し、
    /// 今の区間とそれより後の区間の全文を入れ替える。
    /// 先渡しの列が無ければ何もしない。追記の合図を待つ間も何もしない（合図を当てた直後にやり直す）。
    pub(crate) fn reinstall(
        &mut self,
        state: &TextLayerState,
        resolve: Option<&ResolveSurface<'_>>,
    ) {
        // 列が無い（受け取っていない・捨てた）なら今ある全文のまま。
        let Some(upcoming) = self.talk.upcoming.take() else {
            return;
        };
        if upcoming
            .get(self.talk.delivered)
            .is_some_and(|cue| is_append_carrier(&cue.command))
        {
            self.talk.upcoming = Some(upcoming);
            return;
        }
        // 印も全文も全部消す（今の番号より前のものは消去の合図で捨ててある）。
        self.warned.clear();
        self.sections.clear();
        // 数えは今の値の写しから始め（本番の数えには触れない）、内容のある場所は全部「足した」
        // ことにする＝残りが何も足さない場所でも、今の内容がそのまま今の区間の全文になる。
        let copy = state.rehearsal_copy();
        let added = copy
            .places()
            .filter(|(_, content)| !content.is_empty())
            .map(|(key, _)| key.clone())
            .collect();
        // まだ届いていない残りを流して控える。
        let rest = upcoming.get(self.talk.delivered..).unwrap_or_default();
        debug!(
            delivered = self.talk.delivered,
            rest = rest.len(),
            "空回しをやり直す（出発点が変わった）"
        );
        self.rehearse(copy, self.counts.clone(), added, resolve, rest);
        self.talk.upcoming = Some(upcoming);
    }

    /// 箱の場所の区間の全文と数えを捨てる（箱の束の差し替え）。warn 済みの印も区間と一緒に捨てる。
    pub(crate) fn forget_boxes(&mut self) {
        let is_box = |key: &PlaceKey| matches!(key.place, TextPlace::Box(_));
        self.sections.retain(|(place, _), _| !is_box(place));
        self.warned.retain(|(place, _)| !is_box(place));
        self.counts.by_place.retain(|place, _| !is_box(place));
    }

    /// 場所の今の区間の番号（検査の読み口）。
    #[cfg(test)]
    pub(crate) fn number(&self, place: &PlaceKey) -> u64 {
        self.counts.number(place)
    }

    /// 場所の今の区間の禁則の計画を作った回数（検査の読み口）。
    #[cfg(test)]
    pub(crate) fn typeset_runs(&self, place: &PlaceKey) -> u32 {
        self.sections[&(place.clone(), self.number(place))].typeset_runs
    }

    /// 写し `copy` で合図の列を空回しし、区間の全文を控える。番号は
    /// `counts` で振る。`added` は始めから「この区間に足した」ことにする場所。
    fn rehearse(
        &mut self,
        mut copy: TextLayerState,
        mut counts: ClearCounts,
        mut added: BTreeSet<PlaceKey>,
        resolve: Option<&ResolveSurface<'_>>,
        cues: &[TalkCue],
    ) {
        let _span = tracing::debug_span!("rehearsal").entered();
        for cue in cues {
            let dest = PlaceKey {
                actor: cue.actor.clone(),
                place: copy.destination(&cue.actor),
            };
            // 消去の前に、消される場所のうち「この区間に足した」ものを今の番号で控える。
            let cleared: Vec<PlaceKey> = match cue.command {
                CueCommand::ClearAll => std::mem::take(&mut added).into_iter().collect(),
                CueCommand::Clear => added.take(&dest).into_iter().collect(),
                _ => Vec::new(),
            };
            for place in cleared {
                self.keep(&copy, &counts, place);
            }
            counts.count(cue, &dest);
            advance_state(&mut copy, resolve, cue);
            if matches!(
                cue.command,
                CueCommand::Text(_)
                    | CueCommand::Choice { .. }
                    | CueCommand::NewLine { .. }
                    | CueCommand::Cursor { .. }
            ) || crate::inline_marker::is_marker_carrier(&cue.command)
            {
                added.insert(dest);
            }
        }
        for place in added {
            self.keep(&copy, &counts, place);
        }
    }

    /// 写しの場所の内容を、`counts` での今の番号の区間の全文として控える（区切りは `basis` で要ったときに）。
    fn keep(&mut self, copy: &TextLayerState, counts: &ClearCounts, place: PlaceKey) {
        if let Some(content) = copy.place_state(&place) {
            let n = counts.number(&place);
            let section = Section {
                content: content.clone(),
                plan: None,
                typeset: None,
                #[cfg(test)]
                typeset_runs: 0,
            };
            self.sections.insert((place, n), section);
        }
    }

    /// 場所の今の区間の全文（無いか、届いた内容と食い違えば `None`）。
    pub(crate) fn full_text(
        &self,
        place: &PlaceKey,
        arrived: &ActorTextState,
    ) -> Option<&ActorTextState> {
        self.sections
            .get(&(place.clone(), self.counts.number(place)))
            .map(|section| &section.content)
            .filter(|full| begins_with(full, arrived))
    }

    /// 場所の今の区間の全文のどこかに動きが在るか（全文が無いか、届いた内容と食い違えば偽）。
    pub(crate) fn has_motion(
        &self,
        place: &PlaceKey,
        arrived: &ActorTextState,
        default: RevealMode,
    ) -> bool {
        self.sections
            .get(&(place.clone(), self.counts.number(place)))
            .is_some_and(|section| {
                section.content.reveal().has_motion(default)
                    && begins_with(&section.content, arrived)
            })
    }

    /// 配置に使う字の列を答える。全文が無い・食い違うときは [`Basis::Arrived`] を返し、
    /// （場所, 区間）ごとに初回だけ warn を残す。届いた内容に字が 1 つも無ければ warn しない。
    pub(crate) fn basis(&mut self, place: &PlaceKey, arrived: &ActorTextState) -> Basis<'_> {
        let message =
            "文節の折り返しで区間の全文を使えない——届いた字だけで区切って配置する（修正前の動き）";
        let Some(section) = self.usable_section(place, arrived, message) else {
            return Basis::Arrived;
        };
        let plan = section
            .plan
            .get_or_insert_with(|| segment_plan(section.content.items()));
        Basis::Full {
            content: &section.content,
            plan,
        }
    }

    /// 区間の全文と、設定 `rule` でのその計画（設定が同じ間は使い回す）。全文が無い・食い違うときは
    /// `None`（記録の決まりと出し済みの印は [`basis`](Self::basis) と共有する）。
    pub(crate) fn typeset_basis(
        &mut self,
        place: &PlaceKey,
        arrived: &ActorTextState,
        rule: TypesetRule,
    ) -> Option<(&ActorTextState, &TypesetPlan)> {
        let message = "禁則・ぶら下げで区間の全文を使えない";
        let section = self.usable_section(place, arrived, message)?;
        section.typeset.take_if(|(built_for, _)| *built_for != rule);
        let (_, plan) = section.typeset.get_or_insert_with(|| {
            #[cfg(test)]
            {
                section.typeset_runs += 1;
            }
            (rule, typeset_plan(section.content.items(), rule))
        });
        Some((&section.content, plan))
    }

    /// 場所の今の区間。全文が無いか、届いた内容と食い違えば `None` を返し、`message` を
    /// （場所, 区間）ごとに 1 度だけ記録する。
    fn usable_section(
        &mut self,
        place: &PlaceKey,
        arrived: &ActorTextState,
        message: &str,
    ) -> Option<&mut Section> {
        let key = (place.clone(), self.counts.number(place));
        let reason = match self.sections.get(&key) {
            None => "先渡しが無い",
            Some(section) if !begins_with(&section.content, arrived) => {
                "届いた字が先渡しと食い違う"
            }
            Some(_) => return self.sections.get_mut(&key),
        };
        // 字の数は装飾番号の列の長さ（字ごとに 1 つ・改行とカーソル移動は数えない）。
        let arrived_glyphs = arrived.glyph_styles().len();
        if arrived_glyphs > 0 && !self.warned.contains(&key) {
            let full_glyphs = self
                .sections
                .get(&key)
                .map_or(0, |section| section.content.glyph_styles().len());
            warn!(
                actor = %place.actor,
                place = ?place.place,
                reason,
                arrived_glyphs,
                full_glyphs,
                "{message}"
            );
            self.warned.insert(key);
        }
        None
    }
}

#[cfg(test)]
#[path = "lookahead_tests.rs"]
mod tests;
