# 設計の確かめ: end-task-helper-tree

- 対象: `design.md`（2026-12-19 生成）・`requirements.md`・`research.md`・`brief.md`
- 進め方: `kiro-validate-design`（分析 → 重大な問題 → 良い点 → GO／NO-GO）。対話なしで判定まで書く。
- 照らし合わせたコード: `crates/areka-kanade/src/schedule/{mod.rs, types.rs, change.rs, post_settle.rs}`・`actor.rs`・`actor_stop.rs`・`shiori/{real.rs, probe.rs}`・`crates/areka-shiori-client/src/lifecycle.rs`・`crates/areka-ghost/src/runtime.rs`・`crates/areka-session/src/{seat_closing.rs, ghost_quit.rs, ghost_switch_notice.rs, ghost_switch_boot.rs}`

## まとめ

設計は、故障へ進む 4 つの入口がすべて `to_unloading_fault`（`schedule/mod.rs` 519 行目）を通るという今のコードの形に合っていて、判定をそこ 1 か所に置き、公開の止まり方は今ある `CloseSilent` へ写す。`msg.rs` に触れない同じウェーブの約束も守れている。ただし、失敗の直後に手伝いの終わりを待つ仕掛けが SHIORI のエラー応答にもかかり、生きている手伝いへの往復ごとに kanade を最大 100 ms 止める。この点と、要件 3.1 の文と設計の決め方のずれは、設計の議論で直す必要がある。どちらも骨組みを変えずに直せるので、判定は GO とする。

## コードで確かめたこと

| 設計の主張 | 確かめた結果 |
|------------|--------------|
| 故障へ進む入口は 4 つで、どれも `to_unloading_fault` を通る | 合う。`mod.rs` 241 行目（`ShioriDown`）・657 行目（`on_shiori_reply`）・`host_complete.rs` 125 行目・`translate.rs` 304 行目。今は相を見ずに `Unloading{Fault}` で上書きする |
| `ChangeClosePending`／`ChangeCloseTalkWait` は終了の要求で取りやめた後だけ閉じる途中に入る | 合う。`change.rs` の `yield_to_close` が `ClosePending`／`CloseTalkWait` へ移すか、`pending_close` を立てる |
| `stop_cause_of` と `stop_term` は wildcard なしで、`TermCause` を足すとコンパイルで判断を求められる | 合う（`actor_stop.rs`） |
| `post_settle::never_sends` は今 `Fault` と `Stopped` だけ | 合う。`HelperExitedWhileClosing` を足す必要がある |
| 手伝いの死の観測は `report_exit_once` で、メッセージを受けるたびと手空き 500 ms ごと | 合う（`shiori/real.rs`）。`HelperLifecycle::status` は sticky な `try_wait` |
| 殻は失敗の返事を同じ処理の中で運行表へ入れ直す | 合う（`actor.rs` の `drive_translating`）。そのため受信箱の `ShioriDown` は後で読まれる |
| `spawn_kanade_translating` の呼び手は `areka-ghost/src/runtime.rs` と `tests/kanade/translate_test.rs` の 2 か所 | 合う |
| `GhostRuntime::shiori_probe()` と `GhostSession::runtime()` は今ある | 合う。`ShioriProbe` は `Arc` を包む `Clone` の型で、旗を 1 つ足しても複製は同じ置き場を指す |
| 既存の試験 `shiori_down_after_the_farewell_stops_without_the_script`・`shiori_down_goes_to_unloading_fault`・`error_shiori_down_logs` | 3 つとも在る |
| SHIORI のエラー応答（`Shiori`／`Status`）は kanade の `round_trip_folding` で「返事なし」に写す | 合う。**ただし shiori のアクターから kanade へは `Failed(Status)`／`Failed(Shiori)` のまま届く**（問題 1） |

## 重大な問題

🔴 **問題 1**: 失敗の直後の待ち（`HELPER_EXIT_GRACE`）が SHIORI のエラー応答にもかかる

- **Concern**: 設計は `run_shiori_loop` で「`handle_call` の結果が `Failed(_)` なら、返事の前に `status_within(HELPER_EXIT_GRACE)` を呼ぶ」とする。ところが SHIORI のエラー応答（400・500 など）も shiori のアクターでは `Failed(Shiori)`／`Failed(Status)` で、畳むのは kanade の `round_trip_folding` の側（`actor.rs` 637 行目）。手伝いは返事をしたので生きていて、`status_within` は毎回上限の 100 ms を待ち切る。kanade の殻は往復を同期で待つので、その間は運行表も止まる。
- **Impact**: 知らないイベントへ 400 を返す SHIORI は珍しくない。`OnSecondChange`・マウスのイベント・他のゴーストの話への NOTIFY などでエラー応答が続くと、往復ごとに 100 ms 遅れる。要件 3.3（エラー応答の扱いを変えない）と 3.5（手伝いの死が起きない終わり方を変えない）に触れ、閉じる操作と関係のない定常の応答まで遅くする。
- **Suggestion**: 待ちを、手伝いの死の一態様になりうる失敗（`Ipc`・`Timeout`・`Handshake`）に限る。`Shiori`／`Status` は手伝いが返事をした証なので待たず、旗も立てない。`real_liveness_tests.rs` に「`Err(Shiori)`／`Err(Status)` では `status_within` を呼ばない」の 1 本を足す。待ちを入れる位置（`probe.set_busy(Idle)` の前か後か）も、上限の見張りとの関係で明記する。
- **Traceability**: 3.3, 3.5, 1.7
- **Evidence**: design.md「HelperLivenessProbe」の Service Interface の後の箇条（`run_shiori_loop` の `Request` の腕）と Implementation Notes

🔴 **問題 2**: 要件 3.1 の「受け付けより先に消えた」と、設計の「受け付けより先に観測された」がずれている

- **Concern**: 要件 3.1 は「UI が閉鎖を受け付けるより先に手伝いが消えた場合も故障として扱う」と書く。設計は、死を shiori のアクターが観測した時点で判断し（`gone_at_accept` は受け付けの時点の旗）、実際の死から観測まで最大 500 ms（手空きの確かめ）遅れる。受け付けの直前に消えた手伝いは閉鎖に数えられる。また、受け付けの前に観測された死でも、`ShioriDown` が kanade の受信箱で終了の要求より後に届けば閉鎖に数える。設計はこれを Open Questions と Risks に書いているが、追跡表は 3.1 を満たすとしている。
- **Impact**: 実装とレビューは要件の文に照らして判断するので、どちらが正しいかで食い違いが起きる。決定論テストも「消えた時刻」を固定できず、要件の文どおりの檻は作れない。
- **Suggestion**: 設計の決め方（観測の時点で判断する）を採るなら、要件 3.1 を「受け付けの時点で手伝いの死が観測済みなら故障」に直し、観測の遅れ（最大 500 ms）と受信箱の順の揺れを境界の注記へ移す。文どおりにするなら、プロセスの終わりの時刻と受け付けの時刻を比べる仕掛けが要る。前者は利用者にとって有利な側に倒れるので、前者を推す。
- **Traceability**: 3.1, 5.1
- **Evidence**: design.md「SeatCloseReclassify」の Risks・「Open Questions / Risks」2 項目め・「Requirements Traceability」の 3.1 の行

🔴 **問題 3**: areka-session の拾い直しが、切り替えの段の止まりを取りこぼす

- **Concern**: 設計は「切り替えの止まり（`drop_switch_for_close`・`stop_closing_target`・`ghost_switch_not_accepted`）も最後に `on_seat_stopped` を呼ぶので、同じ入口を通る」とする。実際は、`ghost_switch_notice.rs` の `on_ghost_stopped` の迎え入れの段で `Fault` を受けると、先に `ghost_switch_target_fault`／`ghost_switch_default_fault` を `error!` で記録する。さらに既定のゴーストの失敗で他の席が残るときは `on_seat_lost` へ進み、`on_seat_stopped` を通らない。
- **Impact**: 「すべて終了」の途中で、切り替えの迎え入れの段にある席の手伝いが死ぬと、その席は拾い直されず故障として降ろされるか、故障の記録が先に残ってから閉鎖の記録が出る。要件 1.8（各席への適用）と 4.4（記録と決めた終わり方が食い違わない）に触れる。起きる場面は狭いが、記録だけで見分けるという要件 4 の狙いを崩す。
- **Suggestion**: 拾い直しを `on_seat_stopped` の先頭でなく、`ghost_quit.rs` の `run_ghost_quit_phase` で停止の知らせを取り出した直後（`switch_in_flight` の分かれより前）に置く。kanade の停止の知らせはすべてここを通るので、切り替えの道と席の止まりの道の両方を 1 か所で覆える。`ghost_switch_boot.rs` が自分で組む `Fault`（kanade の知らせでないもの）は拾い直しの対象にならないことも、この位置なら自然に守れる。
- **Traceability**: 1.8, 4.1, 4.4, 5.2
- **Evidence**: design.md「SeatCloseReclassify」の Dependencies（Inbound）と State Management

## 良い点

- **判定を 1 か所に集め、公開の語彙を増やさない**: 4 つの入口を触らず `to_unloading_fault` の中だけで「保つ・閉鎖・故障」を決め、運行表は純粋関数のまま、外の状態は殻が `State::helper_gone` へ写す（`sync_online` と同じ作法）。内部の `TermCause` を 1 つ足して公開の `CloseSilent` へ写すので、`msg.rs` と areka-session の終了コード・印・告知の判定（`fault_of`・`session_mark_verdict`）に触れずに要件 1.5・1.6 を満たす。wildcard を置かない表に足すので、取りこぼしはコンパイルで分かる。終わり方が決まった後の上書き（brief の穴 ⑴）も同じ所で直す。
- **順の揺れを具体的に詰めている**: 旗を立ててから `ShioriDown` と失敗の返事を出す順、旗を写すのを失敗の返事の入れ直しの直前に限る理由（受信箱の `ShioriDown` を追い越さない）、kanade が終了の要求を読む前の死を areka-session で拾い直す 2 段の形が、run7 の記録の順と合っている。areka-session の拾い直しは、kanade が待ちの上限を超えて故障にした回も、降ろしの時点で死が観測されていれば救う。閉じる途中の各段と切り替えの相を表で固定する決定論テストの計画もある。

## 判定

- **Decision**: **GO**
- **Rationale**: 骨組み（運行表の 1 か所の判定＋areka-session の拾い直し＋公開の `CloseSilent` への写し）は今のコードの形と依存の向きに合い、要件 1・2・4 を満たす道がはっきりしている。3 つの問題はどれも、待ちの条件の絞り込み・要件の文の直し・拾い直しの置き場の移動で、構造を変えずに直せる。
- **Next Steps**:
  1. 設計の議論（`/kiro-design-discussion end-task-helper-tree`）で上の 3 件を議題にし、design.md（問題 1・3）と requirements.md の 3.1（問題 2）へ反映する。
  2. 反映の後に `/kiro-spec-tasks end-task-helper-tree` でタスクを作る。

## 議論へ渡す補足（重大ではないもの）

- 閉じる途中の手伝いの死でも、入口の記録（`shiori_down`・`shiori_failed` は `error`、shiori-actor の `helper_exited` も `error`）はそのまま残る。普通に閉じただけで `error` の行が 2〜3 件出る。要件 4.3 が `helper_exited` を今のまま残すと決めているので直さないが、実機の確かめで「`error` の行は出るが `close_helper_exited` と `CloseSilent` で閉鎖と分かる」ことを報告に書いておくと、後で読む人が迷わない。
- `HELPER_EXIT_GRACE` の 100 ms は仮の値。問題 1 の絞り込みの後は、待つのは通信の失敗の後だけになるので、値は実機の記録の順で決めてよい。
- `Keep` の腕は今の殻では本番の道を通らない（設計の Risks のとおり）。不変条件としての試験は残す。
