# Brief: backlog-canon-store

> 依頼の正本: pasta の取り決め（取り決めの版 1）の依頼 03「目印とバックログ」（https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/03-mark-backlog.md ・食い違えば pasta のマニュアルの章「ベースウェアとの取り決め」`book/src/reference/baseware-contract.md` が正）。暫定設計は `doc/ideas/novel-redesign-2026-11-20/03-mark-backlog.md`（13 章の切り ㋐）。

## Problem

- **遊ぶ人**: ゴーストが話した字を、後から読み返したい。正典のバックログ（`\![open,backlogviewer]` で開く一覧）は、areka ではまだ何も貯まらない。
- **ゴーストの作者（pasta ほか）**: 貯めたくない区間（正典の `\__v[disable]`）を書けるのに、areka では効かない。バックログの目印と巻き戻し（`backlog-marks-rollback`）は、貯める所が無いと作れない。

## Current State

- バックログの置き場・項目・行の模型は areka に無い。`\__v` は網羅台帳で持ち主が無い。
- 主の流れで再生した 1 本の字を貯める道（受け口）も無い。

## Desired Outcome

- どの SHIORI のゴーストでも、さくらスクリプトを主の流れで再生すれば、バックログに項目が貯まる（ベースウェアの機能・pasta に依らない）。
- 主の流れの 1 本が 1 項目になる。項目の中は改行で何行にもなってよい。選択肢の在る 1 本は、出した字（選択肢の表示の文を含む）で 1 項目とし、選んだ答えを別の項目にしない。
- 字の無い 1 本は項目を作らない。パラレルの流れは何も貯めない。
- 正典の `\__v[disable]` の区間は貯めない。
- 項目の上限と寿命、項目を読む口（一覧の窓 `backlog-viewer` と、目印の `backlog-marks-rollback` が使う）を持つ。

## Approach

暫定設計の ㋐ のとおり、主の流れの受け口として、項目と行を置き場へ足す。読む口は、後の 2 本が同じ形で使えるように 1 つにする。正典の範囲だけで閉じ、`play` の命令を 1 つも含まない。

## Scope

- **In**: `\__v` の読む段と運び・バックログの置き場と模型（項目・行・顔）・主の流れの受け口・貯めない区間・選択肢の 1 本の項目・字の無い 1 本・上限と寿命・読む口・受け口の表の行・網羅台帳の行・決定論テスト。
- **Out**: 目印・巻き戻し・`play,clearlog`／`play,unmark`・出し直しの 1 本を貯めない（`backlog-marks-rollback`）。一覧の窓と選ぶ操作（`backlog-viewer`）。

## Boundary Candidates

- 置き場と模型（UI スレッドと台本のスレッドから読む）。
- 主の流れの受け口（項目を足す所）。

## Out of Boundary

- 項目を選んだ時の動き（目印・巻き戻し）。一覧の見た目。
- 声の聞き直し（依頼に無い）。

## Upstream / Downstream

- **Upstream**: 再生の流れ（主の流れとパラレルの流れの区別は `parallel-visual-script`。パラレルが無い間は、全部が主の流れ）。
- **Downstream**: `backlog-marks-rollback`・`backlog-viewer`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `parallel-visual-script`（パラレルは貯めない）・`talk-fast-forward`（1 本の形）・`consumer_ledger.rs`（受け口の表）。

## Constraints

- 区分 C（ukadoc の拾い残し）。正典のタグだけで、`play` の命令を含まないので、「`play` は v0.3.0 より後」の対象外。版はノベルゲーム基盤の段（v0.5.0・暫定）。置く波は棚卸で決める。
- 規模の見立て: S〜M（6〜8 タスク）。Opus。
- 意味は ukadoc から輸入する。ukadoc で読めない点（途中で置き換えられた 1 本の扱い・上限）は、議題にする前に SSP の MCP で測る。
- 既定の動作を変えない（一覧を開かないゴーストでは、見える違いが無い）。失敗を黙って捨てない。

## 2026-12-08 申し送り: pasta の用語の読み替え

この brief は、ノベルの働きを pasta の用語表（pasta の `.kiro/steering/novel-terms.md`）の言葉で書く。日付の付いた設計メモ（`doc/ideas/` の下）と `.kiro/steering/roadmap-history.md` は古い言葉のままなので、次の読み替えで読む。

- 早送り → **進める**（読み手が押して、今の 1 本の先へ進めること。`\![play,fastforward]` は「進める命令」。areka がバルーンのクリックで先へ進めるのも同じ働き。キーを押している間の送りは「キーを押している間だけ速く進める働き」と書く）
- 高速再生 → **既読スキップ**（`\![play,fastmode,1]`・`0` は「既読スキップモードの入切」。「スキップ」は単独で使わず、必ず「既読」を付ける）
- 並走・待たない印 → **パラレル**（パラレルの流れ・パラレルの区間。綴り `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` は変わらない。spec のセッションを同時に走らせる意味の「並走」は別の語で、そのまま使う）
- オートの時間 → **クリック待ち時間**（「オート」は単独の名前にせず、クリック待ちモードの値〈オート・クリック〉としてだけ使う）
- セーブ・ロード → **保存・読込**（DLL や辞書を読むことは「読み込み」と書いて分ける）
- 物語（演じている中身） → **演劇**（`type,play` の入れ物の「劇」とは別）
- 名前の種類は 3 つ: モード（「〜モード」で値を渡し、続く）・命令（その場で 1 回）・ト書き（その 1 本に効く）。要件ではこの区別で名付ける。
- pasta の取り決めの章（`book/src/reference/baseware-contract.md`）の見出しが 2 つ変わる: 「続き・早送り・高速再生」→「続き・進める・既読スキップ」、「並走」→「パラレル」。見出しへ飛ぶリンクを足すときは新しいアンカー（`#続き進める既読スキップ`・`#パラレル`）を使う。

## 2026-12-24 棚卸61の再測定（main 00a33be94）

- **前提の変化（`parallel-visual-script` の着地）**: 設計の「`parallel-visual-script` との合わせ方」を実装の前に当てる。
  1. 頭の全消しの条件は `!append && !parallel_script && !cues.is_empty()` になった（`crates/areka-sakura/src/compile.rs:625`）。合図は主の流れとパラレルの区間で別の表に積むので、`voice_marks` は主の流れの表の分だけを数える。
  2. `\__v` が読めるタグになると、パラレルの流れの中では `read_in_flow` が読み捨て、警告は `raw_ignored` から `parallel_tag_discarded` に替わる。`crates/areka-sakura/src/compile_parallel_tests.rs:360` は今の警告を固定しているので、直すファイルに足す（設計に無い）。
  3. パラレルの受け口の列 `parallel_sinks` に、バックログの受け口は入れない（設計のまま）。
- **行数**: `compile.rs` 848（設計は 667）・`consumer_ledger.rs` 464・`runtime_boot.rs` 264。
- **規模**: 17 タスク。**先に要るもの**: 無い。
- **`Cargo.lock` に触れる**: `areka-ghost` の開発用の依存に `alloc-count-kit` を足すため。`dist/README.txt` には触れない。
- **同じウェーブに置かない相手**: `range-choice-tag`（`decode.rs`・`compile.rs`）・`tasktray-ghost-icon`・`tasktray-balloon`（`consumer_ledger.rs`・`runtime_boot.rs`）・`master-folder-resolve`（`areka-session`）・`keyframe-definition`（`Cargo.lock`）・`sound-canon-tags`・`talk-fast-forward`・`sakura-time-directives`。
- **測ること**: 最初のタスクで SSP を測る。最後に 1 時間の走りでメモリを見る。
- **優先度の区分**: C。

## 申し送り（`text-combine-upright` より・2026-12-24）

- 後に着地する側が、`\![text,combine-upright,12]` の `12` が台詞の字として貯まるテストを足す。字は `CueCommand::Text` で届くので、コードの変更は要らない。
- 出どころ: `text-combine-upright/design.md`「次の棚卸へ渡すこと」と「着地の順と重なり」。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `\_s` で同時に話した発言は、1 つの行にまとめる。行の `scope` と `surface` を、話し手の列 `speakers` に替える。ふつうの行は 1 人、同時の発言は組の順に全員を入れる。組の間は、先頭のスコープの字だけを読む。
- `voice_marks` に `\_s`・`\_n` を数える。設計の、1 行に 1 人の話し手を持つ形と合わない。`talk-flow-tags` が先に着地していれば、実装を始めるときの /kiro-validate-design で直す。この spec が先なら、向こうが広げる。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」の「1 行の形」。
