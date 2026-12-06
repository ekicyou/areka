# 設計の検証: mcp-ssp-catch-up

> 2026-12-06・`/kiro-validate-design`（下請け・聞き返しなしで実施）・対象は `design.md`（`d59c544d9`）。要件（`requirements.md`・承認済み）・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C35 の約束）と、設計が頼る所をコードで確かめた。

## 設計の検証の要約

設計は、kanade の状態の問い合わせの返事を「SHIORI と同じ `ExecutionStatus`＋台本が忙しいかの真偽」に広げ、本体の `get_status` が読み直しの印を読んで覆う形で、要件 1〜7 の全項に部品と決定論テストが対応している。設計が頼る事実（選択肢の待ちの帳簿の時点・`\![reload,…]` の受け口の送りが `TalkDone` より前・`ReloadInFlight` の公開・行数・並走の約束）はコードで確かめられ、崩れていない。重大な欠陥は無く、残るのは `reload::drain` の副作用の書き方と、要件 3.7 の SSP の測りが設計の段で未実施なことの 2 点で、どちらも設計の討議で決められる。

## コードで確かめたこと

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| 選択肢の待ちの帳簿は台本を終わりまで表示した後に置かれる（選択待ち ≠ 再生中） | `crates/areka-kanade/src/msg.rs:245-262`（`ChoiceWaiting` は `display_end`＝表示完了の時刻を運ぶ）・`crates/areka-kanade/src/schedule/steady.rs:166-215`（`on_choice_waiting` は現行トークと一致するときだけ帳簿を置く）・`crates/areka-sakura/src/drive.rs:357-380`（再生機が選択待ちに入ったことを検出して通知） | 正しい。選択待ちの間も再生の枠は立ったまま（`crates/areka-kanade/src/status.rs:237` の `talking,choosing`）なので、`script_busy = (talk_active && !choice_active) \|\| queued` で 2.5 と 2.9 を分けられる |
| 帳簿はトークの差し替えで消える（古い帳簿が新しい台本の `scriptbusy` を消さない） | `crates/areka-kanade/src/schedule/mod.rs:103-123`（`clear_choice_ledger` の不変条件「帳簿の対象 ≠ 現行トークなら即 `None`」） | 正しい |
| 台本の `\![reload,…]` の受け口の送りは、その台本の `TalkDone` より前 | `crates/areka-sakura/src/drive.rs:357-372`（`player.tick` の中で受け口へ同期に配り、完了なら受け口を落としてから `send_done`）・`crates/areka-runtime/src/reload_cue.rs:79-80`（`emit` の中で `tx.send`）・`crates/areka-ghost/src/dispatcher.rs:312-322`（`Done` を受けてから kanade へ `TalkDone`） | 正しい。送り → `Done` → `TalkDone` → kanade の返事 → UI の受け取り、の各段がチャネルの送りと受けで順を保つので、返事が届いた時点で受信端に要求が入っている。`design.md` の Open Questions の 1 つ目（545 行）は、この確かめで閉じてよい |
| `ReloadInFlight` は `pub` の型・`pub` の欄で、`in_seat_map` で読める | `crates/areka-session/src/reload.rs:100-106`・`crates/areka-placement/src/seat.rs:170-172` | 正しい。受理と同じ呼び出しの中で置く（`reload.rs:358`・`416`・`463`） |
| 1,000 行の決まり | `actor.rs` 890（`answer_status` を移すので減る）・`msg.rs` 650・`lib.rs` 112・本体 `mcp/resolve.rs` 199・`get_status.rs` 44・`mod.rs` 167・`dump_balloon.rs` 234・`dump_surface_judge.rs` 103・areka-mcp `handler.rs` 178・`tools/mod.rs` 243・`tools_tests.rs` 357・`testkit.rs` 354・kanade `tests/kanade/translate_test.rs` 707・`status_query_test.rs` 312 | どれも足す量を見込んで上限の内。新しいファイルは 4 つとも小さい |
| 並走の約束（C35） | `design.md` の Modified Files・`roadmap.md:117` の約束 ⑴〜⑷ | kanade の `schedule/boot.rs`・`change.rs` に触らない（`schedule/` のファイルは 1 つも触らない）。areka-mcp の `tools/bridge.rs`・`server.rs` に触らない。`ghost-call` は kanade の `msg.rs`・`actor.rs`・`lib.rs` に触らない約束なので、こちらが触っても重ならない。areka-session の `runtime_boot.rs` も触らない |
| 返事の型の変更の波及 | `StatusQuery` を使う所は 10 ファイル。`crates/areka-session/src/ghost_switch_talk_clock_tests.rs:153-154` は返事の型を推論で受ける | 設計の挙げた一覧と一致。areka-session のテストは触らずに通る見込み（設計の主張どおり） |
| `-32602` を出せるのは検査の段だけで、ツールの名前がそこで手に入る | `crates/areka-mcp/src/handler.rs:66-74`・`crates/areka-mcp/src/check.rs:14-17`（`array of <型>`・`must be one of`） | 正しい。`hide` の知らない値を `check_values` で断る置き場（案 H1）は成り立つ |
| 待ちの上限（10 秒）は中継の側 | `crates/areka-mcp/src/tools/bridge.rs:113-116` | 本設計は触らない。覆いが毎フレーム確かめるので、UI スレッドが回っていれば上限より前に答える |

## 重大な問題（2 件）

🔴 **重大な問題 1**: `get_status` から呼ぶ `reload::drain` は「取り出し」だけではない

**懸念**: 設計は覆いの中で `areka_session::reload::drain(world)` を呼び、これを「台本の読み直しの要求の取り出し」と書く（`design.md:49`・`182-183`・`424`）。実際の `drain`（`crates/areka-session/src/reload.rs:153-180`）は、全部の席の受信端を取り出して窓口へ渡した後、印のある全部の席で `poll_destroy` を回す。`poll_destroy` は shiori の切れ目の返事が来ていれば印を下ろして `start_switch` → `accept_switch`（`reload.rs:186-210`・`380-411`）へ進み、切替の予約を立てたり `reload_failed` を記録したりする。読み取りのツールの `poll_later` の中から、しかも返事を待つ毎フレーム・待っている `get_status` の数だけ、読み直しの運びが進む。
**影響**: 結果は「Input 段で `reload::drain` が `mcp::drain` より先に走った」順と同じなので壊れはしない見込みだが（2 つの系の前後は今も決まっていない・`reload.rs:145`）、設計の文が実際の働きより狭く、レビューと後の変更で「`get_status` が切替を始めうる」ことが見落とされる。
**提案**: どちらかを設計の討議で決める。(a) 窓口の受信端だけを取り出す狭い口（例: `reload::drain_script_requests(world)`）を `reload.rs` に足して覆いはそれだけを呼ぶ。C35 の約束 ⑵（`roadmap.md:117`）は「areka-session は `reload.rs` のほかに触らない」で `reload.rs` は触ってよく、設計の「`reload.rs` を含めて触らない」（`design.md:42`・`53`）は約束より狭い自主の縛り。(b) 今の `drain` を使うまま、`poll_destroy` まで進むことと、それが系の順の入れ替えと同じ結果になる理由を設計に書き、決定論テストで 1 回固定する。
**要件**: 3.1・3.6・3.7
**根拠**: `design.md` §System Flows「流れの決め」・§本体の `get_status` の責務と制約・§Allowed Dependencies

🔴 **重大な問題 2**: 要件 3.7 の SSP の測りが設計の段で未実施

**懸念**: 要件 3.7 は、読み直しの対象のうち SSP で測っていないもの（ゴースト・シェル・バルーン・descript）を「設計の段の頭で開発者の許可を 1 回ずつ得て」測り、`research.md` §9 に書き足すと定める。設計は聞き返しなしで作られたので未実施のまま（`design.md:546`）で、`get-status-diff-areka.md` の行（6.4）は「測っていない」の形の仮置きになっている（`design.md:490`）。1.3 の `tools/list` の生の応答の保存と、`hide` に配列でない値を送ったときの SSP の答えも実装の段へ回されている（`design.md:284`・`323`）。
**影響**: 振る舞いは測りの結果で変わらない（3.7 の但し書き）が、差の一覧の行の中身が決まらない。SSP を起こす走りが 2 回に分かれると、ぱすたの開発のセッションと同じウェーブの `idle-memory-growth` の SSP の走りへの声かけも 2 回になる。
**提案**: 設計の討議で、(1) 3.7 の測り・1.3 の保存・`hide` の配列でない値の測りを SSP を 1 回起こす機会にまとめるか、(2) 3.7 の測りを実装の段のタスク（許可を取る段つき）へ正式に移すかを決め、設計の Open Questions に決めを書く。どちらでも、測る前に `idle-memory-growth` の走りと時間を分ける伝言を入れる。
**要件**: 3.7・1.3・6.4
**根拠**: `design.md` §Open Questions / Risks・§定義と保存「実装の注意」・§文書

## 補足（軽微・重大ではない）

- **変えるファイルの一覧の抜け**: `crates/areka/src/mcp/dump_balloon_gpu_tests.rs` は `dump_balloon::Args` を構造体のリテラルで組む（16・503・726 行）が、`design.md:143` の一覧に無い。`Args::hide` を足すとこのファイルも直す。実 GPU のテストなので、タスクの境界に入れておく。
- **UI スレッドが止まる間の待ちの上限**: 覆いは `poll_later` で毎フレーム確かめるので、読み直しの途中で UI スレッドが同期の処理（`switch_to`・`rebuild_runtime_in_place`・皮の差し替え）に長く留まると、中継の 10 秒の上限（`bridge.rs:113-116`）は防げない。`design.md:180` の「`NG:` と 10 秒の待ちの上限が出ない」は「UI スレッドが回っている限り」という前提つきと書いておくとよい（今の振る舞いの範囲で、本設計が悪くするものではない）。
- **覆いの答えが本当の `talking` も隠すこと**: shiori の読み直しで切れ目を待つ間に古いゴーストが話していても、答えは `scriptbusy` だけになる。3.10 の許す範囲で、待ち方（両方消えるまで待つ）も崩れない。設計の討議の問い 1 のとおり。

## 設計の強み

1. **SHIORI へ `scriptbusy` が漏れないことを型で守っている**: `ExecutionStatus`・`ExecutionState`・`derive` を無改変のまま、`scriptbusy` の綴りを `StatusQueryReply::render` だけに持たせた。SHIORI の要求は `ExecutionSnapshot` → `ExecutionStatus` の今の道を通り、新しい型を経ないので、4.1〜4.3 は構造的に破れない。将来の `sstp-receive` も同じ返事の型を使える。
2. **持ち主の重ならない 2 つの判定の合わせ方**: 台本の忙しさは kanade の `State` から純粋な関数で導き（運行表に判断を足さない）、読み直しの間は本体が既存の印を読むだけ、という分け方で、「イベントを投げ台本が返ったら再生する」仕組みを変えずに、古い kanade が止まった間・席に実行系が無い間でも `NG:` を出さない。台本の `\![reload,…]` の隙間を「1 フレーム遅らせる」でなく、返事を読む前に受信端を取り出す順の決めで閉じたのも、決まり（0 フレームで解く）に合う。

## 最終の判定

**判定: GO**

**理由**: 要件 1〜7 の全項に部品・口・決定論テストが対応し、設計が頼るコードの事実はどれも確かめられた。重大な問題の 2 件は、どちらも振る舞いの大枠を変えずに設計の討議で決められる（1 は口の狭さと書き方、2 は測りの時機）。

**次の段**:
1. 設計の討議（`/kiro-design-discussion mcp-ssp-catch-up`）で、重大な問題 1・2 と、設計の問い 1〜6 を決める。
2. 決めを `design.md` に入れたら `/kiro-spec-tasks mcp-ssp-catch-up` でタスクを作る（補足の `dump_balloon_gpu_tests.rs` をタスクの境界に入れる）。
