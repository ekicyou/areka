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

## 2026-12-08 棚卸52の再測定（main 899249f7）

- **前提の変化**: `sakura-raise-directive` が着地した。新しい受け口は `crates/areka-ghost/src/script_raise_sink.rs`（新しいファイル）に置き、`crates/areka-ghost/src/runtime.rs:797` で受け口の束へ足し、`consumer_ledger.rs` に行を足す形だった＝`crates/areka-runtime/src/lib.rs` に触れない先例。この spec も同じ形で置ける。`\__v` は今も `absent`・持ち主なし。受け口の束は `spawn_talk` のたびに写される（`runtime.rs:109`）。
- **触るファイル**: `crates/areka-parsers/src/sakura/decode.rs`（490）・`crates/areka-sakura/src/compile.rs`（589・`\__v` の運び）・`crates/areka-ghost/src/` の新しい置き場と受け口のファイル・`crates/areka-ghost/src/{lib,runtime}.rs`（885・登録）・`crates/areka-runtime/src/consumer_ledger.rs`（419）と `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`・網羅台帳の行。どれも `windows` を使うファイルの一覧に無い。
- **規模**: 8〜12 タスク。
- **先に要るもの**: 働きの上では無い（`backlog-marks-rollback` の前の先頭・パラレルの流れの区別は `parallel-visual-script` が来るまで全部を主の流れとして扱う）。ただし `idle-talk-growth` の後に置く（下の穴）。
- **優先度の区分**: C（ukadoc の拾い残し＝正典のバックログと `\__v`）。
- **要件定義のモデル**: Opus（受け口の束に 1 つ足す先例＝`script_raise_sink.rs`）。
- **分割の案**: なし。
- **同じウェーブに置かない相手**: `consumer_ledger.rs`・`compile.rs`・`decode.rs`・`runtime.rs` を分け合う `sound-canon-tags`、`consumer_ledger.rs`・`compile.rs` を分け合う `window-timed-directives`・`talk-fast-forward`・`parallel-visual-script`・`sakura-time-directives` ほか。
- **見つけた穴**: バックログはトークごとに字を貯める（上限まで伸びる）。これは `idle-talk-growth` が消そうとしている「トークごとに残る物」と同じ形で、同 spec の檻（`crates/areka/src/runtime_tests/alloc_talk_tests.rs` のトークの残骸 0）と 1 時間の走りの判定（`mem verdict=settled`）に混ざる。設計では、上限をバイトで持ち、上限に届いた後は使い回して伸びないこと・檻と判定の走りでの数え方を決める。
- **v0.2.0 の間の割り込み**: 不可（`windows-rs-migration` の着地の後）。触るファイルは `windows` の一覧に無いが、`areka-runtime` は移行が書き換えるクレート（`Cargo.toml` と `windows` を使う 13 ファイル）。`idle-talk-growth` は版に縛らない列へ移ったので、その測りとは並ばない。貯め場は上の穴のとおりバイトの上限と使い回しを持たせる。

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
