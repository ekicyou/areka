# Brief: end-task-helper-tree

> 2026-12-11 `taskbar-button` の完了の棚卸で `/kiro-discovery` から起票した。見つけたのは実機の確かめ（run7）。その場で直さなかった訳は 2 つ。直し方が複数あって裁定が要ること、確かめに実機の走りを何度も要すること。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

タスクマネージャーの「タスクの終了」で areka を閉じると、別れの台詞が出ないまま終わる。終了コードは 1 で、起動中の印も残る。次の起動は「前回はきれいに終わらなかった」として、既定のゴースト（emo2）で起きる。ユーザーが普通に閉じただけなのに、落ちた扱いになる。

## Current State

- 閉鎖要求は届いている。`taskbar-button` で入ったタスクバー用の窓（`crates/areka/src/taskbar_button.rs`）が `WM_CLOSE` を受けると、`areka_session::app_exit::on_taskbar_close` が全部の席に別れの台詞を頼む。run7 の記録は `close_request_accepted` → `steady_close_pending` まで進んでいる。
- その約 0.2 秒後に、子の SHIORI の手伝いのプロセス（`areka-shiori-host`）が終わる。記録は `helper_exited Abnormal(1)`（`crates/areka-kanade/src/shiori/real.rs`）。続いて `shiori_failed` → `Fault` の終わり（終了コード 1）→ `session_mark_kept`（`crates/areka-session/src/boot_resolve.rs`）→ `alert ShioriFault` と進む。
- タスクマネージャーは、アプリのプロセスの木（子のプロセスを含む）をまとめて終わらせる。手伝いのプロセスは、孤児にしないためにジョブオブジェクトに入れてある（`crates/areka-shiori-client/src/job.rs`）。親が残る間に子だけが先に消えることは、今の終わり方の分け方では「SHIORI の故障」に当たる。
- `/F` なしの `taskkill` は別の件で、reactor の土台の窓が `WM_CLOSE` を捨てているのが原因（受け持ちは `reactor-popup-menu` の brief の申し送り）。この spec では扱わない。
- 記録の正本: `completed/taskbar-button/tasks.md` の「実機の確かめの記録」の ⑷（run7）。

## Desired Outcome

- 「タスクの終了」で閉じたとき、落ちた扱いにならない。少なくとも次の起動が「前回はきれいに終わらなかった」に回らず、`alert ShioriFault` も出ない。
- 別れの台詞を言わせられるかどうかは、要件の段で決める（手伝いのプロセスが先に消えれば、SHIORI に台詞を頼めない）。
- どの終わり方になったかは記録で分かる（ログ無しの失敗の道を作らない）。

## Approach

要件の段で次の案から選ぶ（裁定が要る）。

1. **閉じる途中の手伝いの死を、正常の終わりとして扱う**: 閉鎖要求を受け付けた後（`steady_close_pending` の間）に手伝いのプロセスが消えたら、`Fault` でなく閉鎖の終わりとして扱う。印を消し、警告も出さない。台詞は出ない。
2. **手伝いのプロセスを、タスクマネージャーが終わらせる木から外す**: 手伝いを木の外に置き、親の閉じる道が終わるまで生かす。台詞まで出せる見込みがある。ただし、孤児にしない仕組み（ジョブオブジェクト）との両立と、タスクマネージャーが実際に何を終わらせるかを一次資料と実機で確かめる必要がある。
3. **今のまま記録だけ足す**: 振る舞いは変えず、終わりの記録に「閉鎖の途中の手伝いの死」を書き分ける。

案 1 が小さく確実。案 2 は台詞まで出せるが、OS の振る舞いの調べが要る。

## Scope

- **In**: 「タスクの終了」で閉じたときの、手伝いのプロセスの死の扱い・印の扱い・警告の扱い・記録。実機での確かめ。
- **Out**: `/F` なしの `taskkill`（`reactor-popup-menu`）。`taskkill /F` などの強制終了（何も受け取れないので対象外）。閉じる道そのもの（`taskbar-button` で入ったもの）。

## Boundary Candidates

- 終わり方の分け方（`ExitOrigin` と、手伝いの死を `Fault` に回す判定）
- 手伝いのプロセスの起こし方（ジョブオブジェクト・木の外に置くか）

## Out of Boundary

- 別れの台詞の中身や順（閉じる道の既存の決まり）
- reactor の土台の窓の `WM_CLOSE` の扱い

## Upstream / Downstream

- **Upstream**: ✅ `taskbar-button`（閉鎖要求の受け口）。SHIORI の手伝いのプロセスと終わり方の完了 spec。
- **Downstream**: 無し。

## Existing Spec Touchpoints

- **Extends**: 無し（新しい境界）。
- **Adjacent**: `reactor-popup-menu`（`taskkill` の件）。`areka-session-running-mark` 系の決まり（印は正常終了でだけ消す）。

## Constraints

- 印は正常終了でだけ消す決まりがある。案 1 は「閉鎖要求を受け付けた後の手伝いの死」を正常終了に数えることになるので、その決まりとの関係を要件で決める。
- ログ無しの失敗の道を作らない（`error!` と `Err`）。
- 確かめは実機で「タスクの終了」を押すので、排他テストの机を取る。

- 規模: S〜M（5〜9 タスク）。分割の案: なし。
- 版: 致命的でない（終わるときだけの扱いの違い・データを失わない）＝バグの決まりで次の版の **v0.4.0**。
- 優先度の区分: B（バグ）。
- 要件定義のモデル: Opus（案の裁定はあるが骨組みを決める分かれ道でない）。

## 2026-12-19 棚卸58の再測定（main f4274d0dd）

- **前提の変化**: この spec の件は手つかず。`other-ghost-talk`（PR#650）が着地し、kanade の `schedule/mod.rs`（他のゴーストの入力の腕・空の返事の腕・`step_with` の印つけ）・`schedule/types.rs`（`Input::OtherGhostEvent`・`State` の 2 欄）・`schedule/translate.rs`・`msg.rs`（`ShioriFailure::Status` ほか）を変えたが、手伝いの死を `Fault` に回す道は変わっていない。交代モードの「すべて終了」では、隠れている席は別れの台詞なしにその場で降ろす（`crates/areka-session/src/seat_closing.rs` の `close_hidden`）＝閉じる途中の手伝いの死が効くのは、表示中の席と、交代モードでないときの席。
- **直す場所（案 1）**: 4 か所は今も全部 `crates/areka-kanade/src/schedule/mod.rs` の `to_unloading_fault`（519 行目）を通る（呼び手＝同じファイルの 241 行目の `ShioriDown` の腕・657 行目の `on_shiori_reply`、`host_complete.rs` 125 行目、`schedule/translate.rs` 304 行目）。ここで「閉じる途中か」を見れば 1 か所で済み、今の止まり方の種類（`CloseSilent` など）へ写せば `crates/areka-session` の側は触らずに揃う。
- **触るファイル（案 1・必ず）**: `crates/areka-kanade/src/schedule/mod.rs`(779) と兄弟のテスト。止まり方の種類を増やすときだけ: `schedule/types.rs`(445)・`msg.rs`(683)・`actor_stop.rs`(139)・`crates/areka-session/src/{app_exit.rs(398), session_mark.rs(165), seat_closing.rs(612), ghost_switch_notice.rs(289)}`。案 2 のときだけ: `crates/areka-shiori-client/src/{process_host.rs(505), job.rs(180), bindings.rs(190)}` と `crates/tool-bindings/src/areka-shiori-client.txt`(51)。
- **規模**: 5〜9 タスク。**分割の案**: 無し。**まとめ**: 無し。依存のクレートの足し外しは無し。emo-text に触らない。
- **先に要るもの**: 無し（先頭）。確かめは実機で「タスクの終了」を押すので、排他テストの机を取る。
- **重なり**（同じウェーブに置けない）: `parallel-visual-script`（`schedule/mod.rs`）・ほかに `schedule/mod.rs` を挙げる `balloon-link-hover`・`inputbox-user-input`・`key-press-event`・`network-update-canon-order`・`ondestroy-on-exit`・`sakura-embed-directive`・`sakura-time-critical`。`window-timed-directives`・`seriko-animation-options` とは 0。`mouse-hover-event` とは `msg.rs` だけが候補＝同じウェーブの約束: `msg.rs` を触らない（止まり方の種類も `ShioriFailure` の腕も足さず、今の `CloseSilent` などへ写す）。案 2 でも `msg.rs` は要らない。
- **優先度の区分**: B（バグ）。**要件定義のモデル**: Opus（案の裁定はあるが骨組みを決める分かれ道でない）。
- **見つけた穴**: ⑴ `to_unloading_fault` は今の相を見ないので、もう正常の終わり（`Unloading`）に入った後に死の知らせが届いても `Fault` で上書きする＝同じ所で直す。⑵ 手伝いが消えるのが閉鎖要求の受け付けより先になったとき（UI が忙しいなど）の扱いは、案 1 だけでは決まらない＝要件の段で決める。⑶ 待たせたときにタスクマネージャーが areka 本体も終わらせるかは分かっていない（案 2 を採る前に確かめる）。
