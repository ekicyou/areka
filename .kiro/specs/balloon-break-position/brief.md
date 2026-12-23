# Brief: balloon-break-position

> 起票: 2026-10-05（`areka-P0-balloon-lifecycle-events` の要件の討議 議題 1。開発者裁定「中断位置は今は作らない。起票を行え」）。`balloon-lifecycle-events` は `OnBalloonBreak` の Reference2 を空で送り、互換対応表に縮退として記録する。本 spec はその空を埋める。

## Problem

ゴーストの作者は、利用者がどこで話を止めたかを `OnBalloonBreak` の Reference2（中断位置）で受け取れない。正典（ukadoc `list_shiori_event.html#OnBalloonBreak`）では Reference2 は「スクリプト先頭からの文字数。さくらスクリプトのタグも含めて数える」。止められた箇所から話を続ける・言い直す辞書は、areka では位置を知る手段が無い。

## Current State

2026-10-05 時点（main `44fc0a61`・`balloon-lifecycle-events` のギャップ分析 §4 の A）:

- 台本の中の位置を持ち運ぶ仕組みはどこにも無い。
  - 字句の走査の本体（`crates/areka-parsers/src/sakura/lexer.rs` の `scan`）は字句ごとにバイトの区間を渡すが、`lex` が捨てている。
  - `Instruction`・台本のコンパイル（`crates/areka-sakura/src/compile.rs`）・dola の cue・再生（`crates/areka-sakura/src/drive.rs`）・完了の知らせ `areka_talk::TalkDone`（`crates/areka-talk/src/lib.rs` の定義＝`talk_id`・`reason`・`quit_reserved` の 3 欄）のどれにも位置が無い。
- `TalkDone {` を組んでいる所は 27 ファイル・60 か所（kanade 19・sakura 3・ghost 2・talk 2・areka 1）。欄を足すなら全部に手が入る。
- 送る側は `balloon-lifecycle-events` が作る（kanade の中断の完了の腕で `OnBalloonBreak` を組み立て、Reference2 は空）。本 spec は「位置を完了の知らせまで通す」と「その値を Reference2 に入れる」だけを足す。

## Desired Outcome

利用者の中断で `OnBalloonBreak` が送られるとき、Reference2 に正典どおりの中断位置（台本の先頭からの文字数・タグも数える）が入る。互換対応表と網羅の台帳の縮退の記録が外れ、`OnBalloonBreak` の行が実装済みになる。

## Approach

字句の段で捨てている区間を残し、命令 → cue → 再生 → 完了の知らせへ「いま流している命令が台本のどこから来たか」を通す。中断の時点で最後に発火した（または進行中の）命令の位置を完了の知らせに載せ、kanade が Reference2 に入れる。詳しい方式は要件・設計で決める。

## Scope

- **In**: 台本の中の位置を字句から完了の知らせまで通すこと・`OnBalloonBreak` の Reference2 に入れること・縮退の記録を外すこと・決定論のテスト。
- **Out**: `OnBalloonBreak` を送る時機と Reference0・Reference1（`balloon-lifecycle-events` が持つ）・中断の操作そのもの（完了 `balloon-break`）・ほかのイベントへの位置の利用。

## Boundary Candidates

- 位置の源（字句・命令に区間を残す）／位置の運搬（cue・再生・完了の知らせ）／Reference2 への写し（kanade）。

## Out of Boundary

- 位置の数え方以外の正典の残り（`OnBalloonBreak` の他の Reference・`OnBalloonClose`・`OnBalloonTimeout`）。

## Upstream / Downstream

- **Upstream**: `areka-P0-balloon-lifecycle-events`（**先行必須**＝`OnBalloonBreak` の送り口と Reference2 の空の口）。
- **Downstream**: 中断位置を使う辞書（実ゴーストの適合）。

## Existing Spec Touchpoints

- **Extends**: `areka-P0-balloon-lifecycle-events`（Reference2 の縮退を埋める）。
- **Adjacent**: 台本のコンパイルの列（`open-external-tags`・`anchor-tag-canon`・`range-choice-tag`・`talk-fast-forward`・`sakura-time-directives` が `compile.rs`・`sakura/decode.rs` を触る）＝同時に走らせない。kanade の列（`schedule/`）。

## Constraints

- 要件で決める未知が 3 つある:
  1. 数え方：正典は「文字数」だが、走査の区間はバイト。UTF-16 の単位で数えるか、Unicode の文字で数えるか。
  2. どの台本の中の位置か：`OnTranslate` で書き換えた後の台本（`balloon-lifecycle-events` が Reference0 に入れるもの）か。`%` の環境変数の置き換え（`lexer.rs` の `substitute_system_vars`）の前か後か。
  3. 待機（`\w` など）の途中で止めたとき、位置はその待機タグの前か後か。
- 規模の見込み: M〜L（12〜18 タスク）。`TalkDone` の 60 か所は、欄を `Option` にして既定値の組み立てを足すなどで機械的な手直しを減らせるかを設計で詰める。
- 1 ファイル 1,000 行未満・決定論のテスト必達・時刻ではなく位置なので丸めの問題は無い。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化: 位置を運ぶ道の半分は `mcp-strict-errors` が作った。`crates/areka-sakura/src/compile.rs` の `compile_strict` は、合図ごとの台本の範囲（`StrictTrace` の `cue_spans`）を残し、`strict_tap.rs` が配った合図の順番から範囲を引き、`strict.rs` の `CharCursor` がバイトを Unicode の文字の数へ直す。ただし strict の台本でだけ動く。本 spec は、同じ控えをふつうの台本でも取り、止まった所の位置を完了の知らせへ載せる。
- 引き継ぎ: `balloon-lifecycle-events` は着地済み（`OnBalloonBreak` は Reference 3 個で Reference2 が空）。再生が読む台本と Reference0 の控えは、環境変数の置き換えと `OnTranslate` を済ませた同じ文字列＝位置はその中で数える（Constraints の未知 2 は解けている）。
- 触るファイル: `crates/areka-sakura/src/{compile.rs 667, drive.rs 794, strict_tap.rs}`・`crates/areka-talk/src/lib.rs`（201）・kanade の `schedule/{events.rs, balloon_events.rs 350}`（`events.rs` は 1,000 行ちょうど＝引数を足すなら先に行を減らすか移す）・`TalkDone {` の字面の在る 47 ファイル・76 か所（型の定義などを含む）・台帳 `shiori.toml` の `OnBalloonBreak` を `implemented` へ・`doc/COMPAT_ARCHITECTURE.md` §8。
- 規模: 8〜12 タスク。分割なし。
- 先に要るもの: 無し。`parallel-visual-script` とは `compile.rs`・`drive.rs`・`TalkDone` を分け合うだけ（中断は主のトークの出来事）。`range-choice-tag` ほか台本のコンパイルの列とも同じ。
- 優先度の区分: C。
- 要件定義のモデル: Opus（前の節の Fable は取り消し。残る未知は 2 つの小さい決めで、数え方は `check_script` と strict の記録が Unicode の文字で数える先例を持つ）。
- 議題: Constraints の未知 1（文字の数え方）と 3（待ちの途中で止めたときは待ちのタグの前か後か）。どちらも ukadoc は黙っている。SSP で 1 回測れば決まる値で、骨組みは変わらない。`TalkDone` に欄を足すか、欄を足さずに運ぶかは設計で決める。
- 古くなった記述: Current State の「台本の中の位置を持ち運ぶ仕組みはどこにも無い」「27 ファイル・60 か所」、Adjacent の `open-external-tags`・`anchor-tag-canon`（着地済み）。

## 申し送り（`text-combine-upright` より・2026-12-24）

- 後に着地する側が、`glyphs_of` で縦中横のタグの字数を数える。読み手が返す `text` を `clusters` で数え、このタグの後は `text` の字の数だけ進める。
- 出どころ: `text-combine-upright/design.md`「着地の順と重なり」。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `\_s` で組の全員に置いた字は、同じ時刻の合図が 2 つ以上になる。`ReachMark::items` は、この字だけ「作った合図の全部まで」にする。控えの話し手は組の全員にする。
- `glyphs_of` は `SyncSpeech`・`WaitFromBase` を 0 とする。`text_char_ends` は `Token::Verbatim` を 1 字ずつ進む。空の台本では `marks` も空にする。
- 設計には、この場面が無い。`talk-flow-tags` が先に着地していれば、実装を始めるときの /kiro-validate-design で足す。この spec が先なら、向こうが直す。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」の「中断位置の控え」。
