# 設計の検証: shiori-error-level-keep-value

- 日付: 2026-12-23
- 対象: `design.md`（コミット `7113e449`）と `requirements.md`。コードと文書は同じ作業木で読んだ
- 走らせたもの: リポジトリの写しで、台帳の `ErrorLevel` の状態だけを `degraded` に変え、`ukadoc-survey` の `report`・`report-summary`・`check` と `--test consistency` を実行した（Linux）
- 走らせていないもの: `areka-shiori-client` と `areka-kanade` の組み立てとテスト（Windows 向けのため）、SSP の測定

## まとめ

`keeps_value` を 1 つだけ置いて GET・NOTIFY・記録が同じ条件を使う形は、今のコードに合う。逆にするテストは設計の挙げた 1 件だけで、ほかに赤になるテストは見つからなかった。文書の下書きに実装と合わない所が 1 つ在るが、文の追記で直り、コードの設計は変わらない。

**判定: GO**（重要な指摘 1 は、タスクを作る前に `design.md` へ反映する）

## 重要な指摘

### 🔴 指摘 1: 文書の下書きが、片道のイベント（NOTIFY）で実装と合わない

- **問題**: 2 か所が合わない。
  - ⑴ 台帳の `ErrorLevel` の行の下書きは「黙っては壊れない。値は使い、エラーが起きたことも記録に残る」と書く。COMPAT の下書きも「画面に出さず記録だけに残す」とだけ書く。しかし、ふつうの NOTIFY は `notify_with_headers` が応答を読まずに捨てるので、`ErrorLevel` が付いていても記録は 1 行も残らない。
  - ⑵ COMPAT の下書きは、エラー応答を「400・500 と、値を使わない `ErrorLevel` 付き」と定め、「他のゴーストから届いた NOTIFY の成否も同じ条件で決める」と書く。実際の `read_notify_status` は、`ErrorLevel` が無くても 400〜599 を全部断る。設計の真理値表は正しく、下書きだけが違う。台帳の共通の文にも同じ抜けが在る。
- **影響**: 作者が NOTIFY の中で起こしたエラーは、画面にも記録にも出ない。文書を読んだ人は「記録を見れば分かる」と誤って受け取る。要件 6.2 の「実装と合うように改める」を満たさない。
- **直し方**: コードは変えない（要件 4.6 が「読まないままにする」と定める）。下書きに次の文を足す。
  - COMPAT 325 行と台帳の `ErrorLevel` の行:「応答を読まない片道のイベント（NOTIFY）では、`ErrorLevel` が付いていても記録も残らない。」
  - 台帳の `ErrorLevel` の行の 1 文目:「壊れ方: 値は在れば使い、応答を読む往復ではエラーが起きたことも記録に残る。画面には出さない。」
  - COMPAT 325 行:「他のゴーストから届いた NOTIFY は、`ErrorLevel` については同じ条件で成否を決め、ほかに 400〜599 番も断られたとする。」
  - 台帳の共通の文の「400・500 と」の後:「（他のゴーストからの NOTIFY では 400〜599 番と）」
- **要件**: 4.6・6.1・6.2・6.3・6.4
- **根拠**: `design.md` の「Documents」と「KeepRule」の真理値表。`crates/areka-shiori-client/src/client.rs` の `notify_with_headers`（`let _discarded`）と `read_notify_status`

## 軽い指摘

| 番号 | 所 | 問題 | 直し方 |
|---|---|---|---|
| 軽 1 | 「測る値と仮の答え」の 403・501・204 の行 | SSP が 403 を再生したとき、`keeps_value` を広げても `read_notify_status` は 400〜599 を先に断る。GET は「届いた」、NOTIFY は「断られた」に分かれ、要件 4.5 に反する | 「外れたら」の欄に「`read_notify_status` の 400〜599 の条件と、要件 4.5・4.6 も見直す」を足す |
| 軽 2 | KeptValueRecord の `method` | `?req.method` は `Get`・`Notify` と出る。`shiori_error_response` と `shiori_request` の `method` は `GET`・`NOTIFY` なので、同じ欄で絞り込めない | `Method` を `match` で `"GET"`・`"NOTIFY"` に写して書く。表の値とテスト 2・3 の期待値もそろえる |
| 軽 3 | KeptValueRecord の先例 | `areka-seriko` の `trigger.rs` が使うのは `tracing::field::display` で、`debug` ではない | 先例を `crates/areka/src/menu/trigger.rs`（`map(tracing::field::debug)`）に替える |
| 軽 4 | 説明の直しの表 | `crates/areka-kanade/src/other_ghost.rs` の `OtherGhostOutcome::Declined` の説明が「NOTIFY: 400 番台・500 番台。」で、値を使わない `ErrorLevel` つきが抜けている | 表と「変えるファイル」に足し、「NOTIFY: 400 番台・500 番台と、値を使わない `ErrorLevel` つき。」に直す |
| 軽 5 | `briefing-shiori.md` の群 12 | 「判断の根拠の場所」が `map_get_result` だけを挙げる。「優先度」は `""` だが、台帳の 4 行は `A18` である。節の全体を台帳へ貼り直すと、古い文も写る | 直す所の表に 2 行足す。根拠の場所に `read_header_fields`・`keeps_value`・`read_notify_status` を加え、優先度は「`A18`（調査時点は `""`）」にする |
| 軽 6 | 新しいテストのファイル | `client_tests.rs` の `a_request`・`parse3`・`notify3` は非公開なので、隣のファイルから呼べない。Debug で書いた欄は `field_str` では取れず `None` になる | 「補助の関数は新しいファイルに自分の分を書く（`client_shiori2_tests.rs` と同じ）。`error_level`・`error_description` は `field` で比べる」を足す |
| 軽 7 | 逆にする 1 件 | 名前と主張だけを挙げる。直前の説明「200 だが `ErrorLevel` 付き → エラー扱い」と、固定値の `"ignored"` も古くなる | 「説明の文と固定値も直す」を足す |
| 軽 8 | 測り方 | `OnTranslate` は台詞ごとに届く。いつも訳を返すと、ほかの組の台詞も選択肢も置き換わり、測れない | 「`OnTranslate` は、その組を選んだ直後の 1 回だけ訳を返し、ほかは 204 を返す」を足す。`username` は起動時に問われるので、測るときは起動し直すとも書く |
| 軽 9 | ほかの spec との順の `shiori-capability-notify` | 相手の要件の決め 4 は「状態が 200 でも台詞を捨てて返事なしとして扱う」と書く。本 spec の着地で古くなるが、表に無い | 「相手の要件の決め 4 の説明を直す。コードは変わらない」と書く |

## 良い点

- **条件が 1 か所に在る**。GET の判定・NOTIFY の判定・記録が同じ `keeps_value` を呼ぶので、SSP の測定で条件が変わっても、`ErrorLevel` の扱いの直し忘れが起きにくい。204 の枝より先にエラーを見る順も理由つきで残しており、204 の記録が消える失敗を防いでいる。
- **測っていないことを隠していない**。SSP の測定を最初のタスクに置き、`warning` か `critical` が再生されなければ止めると決めている。ほかの組も、外れたときに直す所が書いてある。

## 確かめたこと

| 設計の主張 | 結果 |
|---|---|
| 逆にするテストは 1 件だけ | 合う。`ErrorLevel` を持つ応答を `map_get_result`・`map_get_reply`・`read_notify_status` に通すテストを全クレートで探した。値と `ErrorLevel` の両方が在るのは `map_get_result_200_with_error_level_is_error` だけだった |
| `client.rs` の本文を読むテスト 3 件は通る | 合う。`the_one_way_event_body_contains_no_adoption_path`・`the_probe_body_contains_no_adoption_path`・`the_plain_notify_never_reads_status_and_the_new_one_never_adopts` が見る本文を、設計は変えない |
| `crates/areka` の `map_get_reply` の呼び手に影響しない | 合う。`alloc_talk_test_support_shiori.rs` に `ErrorLevel` は出てこない |
| 真理値表の「今」と「後」 | 合う。変わるのは 1 行目だけである。NOTIFY の成否は `outcome_of` と `reason_of` までたどった |
| 名前を挙げた kanade のテスト | すべて在る |
| 台帳の状態を変えたときの報告 | 合う。変わるのは `report/shiori.md` と `report/summary.md` の 2 本だけで、122 → 121・3 → 4・480 → 479・25 → 26 も一致した。`consistency` は 105 件とも通った |
| COMPAT 325・397 行、`briefing-shiori.md` 489・1358・1453 行 | 引用した文と行が合う |
| `ghost-communicate`・`mcp-shiori-query`・`ondestroy-on-exit` の記述 | 引用した文が在る |

## 次にすること

1. 重要な指摘 1 と軽い指摘を、設計の話し合い（`/kiro-design-discussion shiori-error-level-keep-value`）で `design.md` に反映する。
2. 設計の「未決 2」（`briefing-shiori.md` の冒頭の件数を直さず「調査時点」と断る案）を、同じ話し合いで決める。冒頭の `implemented` 21 は台帳の 122 と既に合わないので、設計の案を推す。
3. 承認の後、`/kiro-spec-tasks shiori-error-level-keep-value` でタスクを作る。
