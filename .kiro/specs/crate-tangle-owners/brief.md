# Brief: crate-tangle-owners

## Problem

- **areka の開発者**: 型と関数が、持ち主でないクレートを通って引かれている。同じ型に入口が 2〜3 つあり、どれが本当の依存か読めない。
- 1 行の関数のために、配置（areka-placement）がゴーストの結線の層（areka-ghost）へ依存している。その 1 本の線のせいで、配置の下に kanade・sakura・shiori-client・sylphya がまとめて付き、配置が依存の段 4 まで上がっている。

## Current State

main `1c55c5bf` で確かめた。構成の調べの全体は構成図（https://claude.ai/artifact/UaKSHW5nKHPfJJszKkDMvZ ）にある。

- **placement → ghost**: 本番の参照は `crates/areka-placement/src/persist.rs:38` の 1 か所だけ。引いているのは `areka_ghost::sylphya_wiring::profile_areka_root`（中身は `base.join("profile").join("areka")` の 1 行・`crates/areka-ghost/src/sylphya_wiring.rs:103`）。ほかの参照はテストの支え（`follow_test_support.rs`・`follow_drag_end_persist_tests.rs`）と、本体の `session_tests/` の 2 ファイル、areka-ghost の中の `runtime.rs` と結合テスト。placement は areka-sylphya へは直接依存している。
- **型の再公開**:
  - `crates/areka-sakura/src/contract.rs:44-69` が areka-talk の型と dola の型（`ActorKey`・`CueCommand`・`TalkCue`・`TimeDelta`・`TimePoint`・`TimeSpan` ほか）を再公開している。
  - `crates/areka-kanade/src/talk.rs:10` が `pub use areka_talk::*`。
  - `crates/areka-ghost/src/sink.rs:21` も areka-talk の型を再公開している。
  - その結果、`TalkId` などが `areka_talk`（10 ファイル）・`areka_kanade`（8 ファイル）・`areka_sakura::contract`（16 ファイル）の 3 通りで引かれている。
- **emo-text → sakura**: areka-emo-text の 23 ファイルが `areka_sakura` を引く。使い道の上位は `ActorKey` 72 回・`CueCommand` 48 回・`TalkCue` 26 回で、どれも dola の型。sakura に固有の物は `clusters`・`FONT_TAG_CARRIER` など一握り。

## Desired Outcome

- areka-placement が areka-ghost に依存しない。
- 型は持ち主のクレート（dola・areka-talk）から直接引く。再公開の入口は残さない。
- areka-emo-text が areka-sakura を引くのは、sakura に固有の物を使う所だけになる。sakura に固有の物を使わないなら、依存の行ごと消す。
- 振る舞いは何も変わらない。テストは全部そのまま緑。

## Approach

- `profile_areka_root` を areka-user-data か areka-sylphya へ移し、全部の呼び出し元を新しい道へ直す。どちらへ移すかは要件の段で決める。
- 再公開の `pub use` を消し、引く側の `use` を持ち主のクレートへ書き直す。機械的な置き換えで、名前と形は変えない。
- 依存の行は、使わなくなったものを `Cargo.toml` から消す。

## Scope

- **In**: `profile_areka_root` の引っ越しと呼び出し元の全部・areka-sakura・areka-kanade・areka-ghost の再公開の削除・引く側の `use` の書き直し（本番とテストの両方）・使わなくなった依存の削除。
- **Out**: 背骨 4 クレートの呼び返しの口（`crate-tangle-interface`）・本体の中のテストの引っ越し（`crate-tangle-tests-home`）・ファイルのフォルダ分け（`crate-tangle-src-folders`）・型の名前や形の変更。

## Boundary Candidates

- 関数 1 つの引っ越し（placement・ghost・user-data か sylphya）。
- 型の入口の整理（sakura・kanade・ghost と、引く側の全クレート）。

## Out of Boundary

- 型の持ち主を変えること（areka-talk をインターフェースのクレートへ取り込むかは `crate-tangle-interface` の議題）。

## Upstream / Downstream

- **Upstream**: `crate-tangle-survey`（着地の前後で数を比べる道具）。
- **Downstream**: `crate-tangle-interface`（型の入口が 1 つに揃っていると、状態の型を降ろすときの `use` の書き直しが機械的に済む）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `emo-text-color-glyph-reuse`（C45 の見込み・emo-text を触る）・emo-text・kanade・sakura を触る v0.4.0 の spec の全部。

## Constraints

- 着地の前後で `crate-tangle-survey` の数を比べて報告し、ほどいた所の門の表を締める。
- 区分 A・版に縛らない列。規模の見立て S〜M（5〜8 タスク）。Opus。
- 時期: v0.4.0 の C43 か C44 の割り込み。`crate-tangle-survey` の着地の後。emo-text を 23 ファイル触るので、emo-text を触る spec（C45 の `emo-text-color-glyph-reuse` など）と同じウェーブに置かない。着手のときに、走っている spec と触るファイルの重なりを数え直す。
- 振る舞いを変えない。`use` の道と `Cargo.toml` の依存の行だけを変える。

## 要件の段で決めること

1. `profile_areka_root` の引っ越し先を areka-user-data にするか areka-sylphya にするか。置き場の決め方を持つのは areka-user-data、記憶の根を使うのは sylphya。
2. areka-ghost の `sink.rs` の再公開も同じく消すか。ghost の公開の形の一部として残す理由があるかを確かめる。
3. 再公開を消した後、同じ物を再公開しないことをテストか lint で止めるか。止めるなら、どの形で止めるか。

## 2026-12-26 棚卸65の再測定（main cb4e13ef）

- 前提の変化: C50 の 6 本（`msix-app-identity`・`script-impact-tiers`・`doc-compat-architecture-rename` ほか）が着地した。走っている spec は 0 本。`crate-tangle-survey` も着地済みで、設計の C9 の 5 行はその道具の欄の名前と値に合う。`limits.toml` の行は 0。`gate` は全体テストに入っていないので手で回す。
- 設計は今の `main` でも成り立つ。対象の 3 クレートの再公開の文は `contract.rs` 5 つ・`talk.rs` 1 つ・`real.rs` 1 つ・`sink.rs` 2 つで、増えていない。配置が `areka_ghost` から引くのは `profile_areka_root` だけ（5 ファイル）。C2 の表の 7 本はどれも未実装のままで、タスク 2.2 は「当たる物なし」の見込み。
- `/kiro-validate-design` で見直す所:
  - 引く側の数。名前を書いた `.rs` は `areka_sakura` 399・`areka_kanade` 401・`areka_ghost` 283・`areka_talk` 92（コメントの字も含む）。
  - C3 の相手のファイルが変わった。`areka-user-data` の `lib.rs` は 327 行で、`<土台>/profile/areka` の組み立ては 319 行目。`establish.rs` は 441・442 行目、`boot_config.rs` は 721 行目。D7 の 4 か所のまま増えていない。`areka-user-data` の `test_support.rs` にも、テスト用の同じ組み立て `profile` が 1 つ在る。
  - `areka-user-data` が `windows-core` に依存するようになった。ワークスペースの本番のクレートへの依存は 0 のままなので、「依存を足さない」の決まりとは食い違わない。
  - 対象の 3 クレートの物を引く新しいファイルが 7 つ増えた（areka-runtime の `script_impact.rs`・areka-session・本体）。書き直しの台本が拾う。
  - areka-emo-text に `test-support` の機能が在る。C11 の決まりではこの形も単独で組むが、タスク 3.1 の終わった姿には書かれていない。
  - 1,000 行に近く、書き直しに当たるファイル。`visual_tree_answer_test.rs` は 997 行（設計は 995）、`draw_metrics_styled_tests.rs` は 996 行。999 行の 2 つ（`transition_judge_tests.rs`・`viewbox_draw_underline_tests.rs`）は対象の名前を書いていない。
- 触るファイル: 設計のとおり（約 500 ファイル・`Cargo.lock`）。ほかの spec とは並べない。
- 規模: 16 タスク。先に要るもの: 無し。優先度の区分: A。`/kiro-validate-design` から始める。分割の案: 無し。
- 古くなった記述: Constraints の「v0.4.0 の C43 か C44 の割り込み」、要件・設計・タスクの「`/release 0.4.0` の直後」（今の予定は C51）。
