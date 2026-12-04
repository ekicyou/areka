# 設計の検証: seriko-stage-face-first-cue

- 検証日: 2026-12-04
- 対象: `design.md`（要件は承認済み・`requirements.md`）、`research.md`、steering（`product.md`・`tech.md`・`structure.md`）
- 突き合わせたコード: `crates/areka-seriko/src/state.rs`（`apply_balloon`・`balloon_face`・`note_stage`・`shown_slots`・`stage_slots`）、`actor.rs`（`\b` の経路・`on_stage`・`on_surface_shown`・`leaving`）、`looper.rs`（`on_tick` の抽選の輪・`on_surface_shown`）、`looper_stage.rs`（`on_surface_changed`）、`looper_refresh.rs`（`refresh`・`catch_up`）、`parts_calls.rs`、テストの `state_stage_tests.rs`・`actor_stage_close_tests.rs`・`actor_event_time_tests.rs`、表示の層の `areka-runtime/src/frame/status_report.rs`・`frame/attach.rs`・`adapter.rs`、`areka-emo-present/src/presenter/{hub.rs,show.rs}`、`doc/COMPAT_ARCHITECTURE.md` §8
- 進め方: 非対話（質問はせず、議題は下の「決めること」に出す）

## Design Review Summary

設計は、`apply_balloon` の「同じ面か」の物差しを既にある `balloon_face`（`\b` の記録が無ければ窓の知らせの面）へそろえる、という状態の層の 1 か所の直しで要件 2 を満たし、actor の経路は `ApplyOutcome` の値で分かれる今の作りをそのまま使う。コードと突き合わせた主張（`balloon_face` の意味・`Unchanged` の道が指し直しと同じ・`Shown(n)` を記録すれば `shown_slots` と続く知らせの `Explicit` が今と同じ・表示の層の面が知らせの面とずれない）はどれも実物どおりで、設計の段に試しで既存テストの全緑も確かめている。残る懸念はテストの 1 本の比べ方とコメントの食い違いで、どちらも実装の段で直せる大きさである。

## Critical Issues

🔴 **Critical Issue 1**: A1 の「双子の回」の比べ方の前提が確かめられていない
**Concern**: A1 (b) は「`\b[1]`（1600）の回」と「同じ時刻に刻み 1600 を流しただけの回」の欄が一致することを期待する。しかし `\b` の `Unchanged` の道が出すのは `catch_up`＝`LoopRuntime::refresh(at)` の絵で、`refresh` は `last_seen` を進めず（`looper_refresh.rs` の doc「出来事の時刻は刻みの単調性の番人に入れない」）、抽選の境目（`LotteryBoundary::poll`）も見ない。刻みの `on_tick` は両方を動かす。`WORDS`（抽選なし・`always_fire`）ならたぶん一致するが、設計の段の試しは既存テストの全緑だけで、この比べ方は走らせていない。
**Impact**: 双子の差が spec と関わらない所（`last_seen`・`crossed`）から出ると、A1 が赤になって実装係が期待値をいじる、または比べる欄を狭めて要件 2.1 の「出る指令とコマも指し直しと同じ」の固定が弱まる。
**Suggestion**: A1 の主たる判定は (a) 止めた記録 0 行・(c) `periodic` が 3050 に `(1, 111)`・(d) 1600 より後に 101 が出ない、の明示の値に置き、(b) は「`\b[1]` を送らず何もしない回」（刻みも流さない）とも比べて、どちらが一致するかを実装の最初に走らせて決める、と設計に 1 文足す。
**Traceability**: 2.1・2.2・3.1
**Evidence**: design.md「Testing Strategy」A1 (b)・research.md §7.1 (c)

🔴 **Critical Issue 2**: 「状態が実際に変化したときだけ発行」の文言が、新しい振る舞いと食い違ったまま残る
**Concern**: 場面では `self.balloon` が「無い」から `Shown(n)` へ変わるのに `Unchanged` を返す。設計は `apply_balloon` の doc の箇条だけを直すとしているが、同じ doc の前置きの段落「状態が実際に変化したときだけ発行すべき `DisplayCommand` を `ApplyOutcome::Changed` で返す」と、`actor.rs:777` のコメント「状態更新＋発行: 状態が実際に変化したときだけ単一発行点から発行する（冪等）」が残る。`actor.rs` は「触らない」と境界で決めている。
**Impact**: 公開の doc が実物と食い違う（CLAUDE.md「## Comments」の「公開の doc は正確に」に反する）。後の読み手が「状態は変わらない」と読み、`Unchanged` でも `Shown(n)` を入れる理由（続く知らせを `Explicit` にする・抽選の対象を今と同じ時点から入れる）を消す直しを入れる恐れがある。
**Suggestion**: `apply_balloon` の前置きの段落を「今の面（`\b` の記録が無ければ窓の知らせの面）が替わったときだけ」に直すことを File Structure Plan に明記する。`actor.rs` の 1 行のコメントは、(i) 要件 5.1 の「コードの変更」に当たらないコメントの直しとして 1 語（「状態」→「今の面」）だけ直す、(ii) 触らず残す、のどちらかを決める（推奨は (i)。製品の振る舞いは変えず、行数も変わらない）。
**Traceability**: 2.1・2.3・5.1
**Evidence**: design.md「Components and Interfaces」実装の注意・「Boundary Commitments」Out of Boundary（`actor.rs` を変えない）

## Design Strengths

1. **判定を 1 か所の既存の物差しへそろえる形**: `balloon_face` は既に `surface_of`・`stage_slots`・`leaving` が使う「今の面」で、`apply_balloon` だけが違う物差しで比べていた。これをそろえるだけで、場面・指し直し・`\b[-1]` の後・閉じた知らせが 1 つの決まりにまとまり、一番上と部品が同じ `ApplyOutcome` に従うので要件 2.5 の食い違いが構造上起きない。新しい型・口・ファイルが要らず、`actor.rs`（925 行）にも製品のコードを足さない。
2. **隣り合う場面と crate の外への影響を事実で押さえている**: System Flows の表が 6 つの場面の `balloon_face` と答えを並べ、`shown_slots` が `self.balloon` だけを見る（一番上の抽選の輪）ことを踏まえて `Unchanged` でも `Shown(n)` を記録する理由を示している。表示の層の面が seriko の指令と装着の面 0・差し替えでしか変わらないこと（`attach.rs` の `ShowSurface { surface_id: 0 }`、`Hide` を出すのは seriko の `HideBalloon` だけ）もコードどおりで、指令を省いても面がずれない前提は Revalidation Triggers に載っている。

## Final Assessment

- **Decision**: GO
- **Rationale**: 既存の層と分担に沿った最小の直しで要件 1〜5 を満たす道がはっきりしており、コードとの突き合わせで設計の主張に誤りは見つからなかった。2 つの懸念はテストの比べ方とコメントの文言で、設計の討議で決めて design.md に 1〜2 文足せば足りる。
- **Next Steps**:
  1. 設計の討議（`/kiro-design-discussion seriko-stage-face-first-cue`）で上の 2 件を決め、design.md に反映する。
  2. その後 `/kiro-spec-tasks seriko-stage-face-first-cue` でタスクを作る。

## 決めること（設計の討議へ）

1. A1 の (b) の比べる相手（刻み 1600 を流す回か、何もしない回か）を実装の最初に走らせて決める、と設計に書くか。推奨: 書く。主たる判定は明示の値 (a)(c)(d)。
2. `actor.rs:777` のコメントの「状態」を直すか。推奨: 1 語だけ直す（振る舞いと行数は変えない）。あわせて `apply_balloon` の doc の前置きの段落も直す。

## 参考（決めに上げない小さな気づき）

- 要件 1.6 は状態の層の S2 だけで見る。`LoopRuntime` の再生と引き金もスコープの鍵で分かれ、actor の経路を変えないので足りる。
- 抽選の一番上の輪（`shown_slots`）が知らせだけのバルーンを含まない今の作りは、本 spec の範囲外で今のまま（場面の後に `Shown(n)` が入る時点は今と同じ）。
