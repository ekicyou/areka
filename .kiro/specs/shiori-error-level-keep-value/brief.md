# Brief: shiori-error-level-keep-value

## Problem

- **ゴーストの利用者と作者**: 辞書に小さなエラーがあると、SHIORI が台詞を返しているのに、areka はその台詞を再生しない。応答に `ErrorLevel` が付いていると、状態が 200 で `Value` が在っても、areka が応答をまるごとエラーとして扱うため。利用者には、ゴーストがその回だけ黙ったように見える。

## Current State

2026-12-23 に main `23fc674` のコードと文書を読んで確かめた。areka も SSP も動かしていない。

- **areka**: `crates/areka-shiori-client/src/client.rs` の `map_get_result` は、`status == 400 || status == 500 || error_level.is_some()` を先に見て `Err` を返す。200 の `Value` はここで消える。kanade はこれを返事なし（204）と同じに写し、WARN の `shiori_error_response` を 1 行残す。`client_tests.rs` の `map_get_result_200_with_error_level_is_error` がこの形を固定している。
- **正典（ukadoc の SHIORI/3.0 の response）**: `ErrorLevel` の `info` は「情報。エラーではない。」、`warning` は「警告。記述ミスなどがあり、処理は停止していないが対処したほうがいいもの。」。「このヘッダがある場合は、ユーザーになにかしらのエラーが起きたことが通知される。」とあり、台詞を捨てるとは書いていない。
- **YAYA**: 検体 `claudia`・`konnoyayame`・`emily4` のシステム辞書は、`Value` を書いた後に、新しいエラーが在れば `ErrorLevel` と `ErrorDescription` を足す。
- **里々**: ソース（`ukatech/satoriya-shiori` の `master`）では、エラーが在れば状態や `Value` に関わらず `ErrorLevel` を足し、`Value` は消さない。
- **今の決め**: `doc/compat-architecture.md` の「SHIORI のエラー応答」の行（開発者裁定 2026-09-24・`areka-P0-shiori-fault-notice`）は、`ErrorLevel` 付きの応答も返事なしと同じ扱いにすると書く。裁定の中心は「エラー応答をアプリの致命の失敗にしない」こと。

## Desired Outcome

- 状態が 200 で `Value` が在れば、`ErrorLevel` が付いていても台詞を再生する。
- エラーが起きたことは、今と同じく記録に 1 行残る。
- 400・500 の応答と、`ErrorLevel` だけで `Value` の無い応答の扱いは変わらない。

## Approach

- `map_get_result` のエラーの条件を、「400・500」か「`ErrorLevel` が在って `Value` が無い」に狭める。台詞を返すときも WARN を 1 行残す。

## Scope

- **In**: `map_get_result` の条件・記録・テスト（逆にする 1 件と、足す 2〜3 件）・`doc/compat-architecture.md` の「SHIORI のエラー応答」の行・網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `ErrorLevel` と `ErrorDescription` の行。
- **Out**: エラーを利用者へ画面で知らせること・400 と 500 の扱い・`capability` の通知（`shiori-capability-notify`）。

## Boundary Candidates

- 応答の解釈（`areka-shiori-client`）と、記録（kanade）。

## Out of Boundary

- 見出しの読み取りそのもの（`shiori3.rs` の `read_header_fields`）。

## Upstream / Downstream

- **Upstream**: なし。`shiori-capability-notify` とどちらが先でもよい。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: `areka-P0-shiori-fault-notice`（完了）の決めのうち、「`ErrorLevel` 付きは返事なしと同じ」の部分を改める。
- **Adjacent**: `shiori-capability-notify`（この不具合を見つけた spec。`response.errorlevel` を「読める」と知らせる）。

## Constraints

- 規模の見立て XS〜S。版と優先度は次の棚卸で決める（roadmap にはまだ登記していない）。
- `username` などの問い合わせの返事も同じ関数を通るので、`ErrorLevel` の付いた値も使われるようになる。

## 要件の段で決めること

1. SSP は、200 で `Value` と `ErrorLevel` の両方が在る応答の台詞を再生するか。Windows で測る。まだ測っていない。
2. `ErrorLevel` が `error`・`critical` のときも台詞を再生するか。里々のソースは、値をいつも `critical` で返す。
3. 記録の段を、`info` のときも WARN にするか。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: `mcp-shiori-query` が先に着地した。設計の「ほかの spec との順」の表の「相手が先に着地」の列で進める。`exchange_get` は `parse_for` を通るので、記録は `parse_for` に足すだけで `query_shiori` にも出る。
- `mcp-shiori-query` の着地で直す所（設計の「変えるファイル」に無い物）:
  - `client_tests.rs` の `carried_reply_keeps_the_status_and_headers_beside_the_get_judgment`。`ErrorLevel` と `Value` が在る 200 の行の期待値を、値が返る形に変える。
  - `doc/ssp-mcp/areka-tools.md` の `query_shiori` の節（618 行目）。「`ErrorLevel` の付いた応答（状態が 200 でも）」はエラー応答だと書いている。着地の後は、値の在る 200 は `OK:` で答え、台本も再生する。
- `ParsedResponse` に欄 `pass_thru` が増えた。設計のテストは応答をバイト列から作るので、影響しない。`shiori/real.rs` の説明の直しは、GET の腕が `outcome_of_get` と `carry_call` に分かれた後の文に合わせる。
- 今の行数: `client.rs` 549（約 70 増える）・`charset.rs` 293・`client_tests.rs` 816・`shiori3.rs` 400・`kanade/msg.rs` 759・`shiori/real.rs` 786。
- 古くなった位置: 設計の `doc/compat-architecture.md` の 287・325・397 行目は、今は 289・327・399 行目。
- `composite-shell` と重なるのは `doc/compat-architecture.md` だけ。取り込む口は無い。
- 触るファイル: 設計の File Structure Plan のとおりと、上の 2 つ。`kanade/msg.rs` は説明の文だけ。`Cargo.lock`・`main.rs`・`actor.rs`・`events_allowed.rs` には触らない。
- 先に要るもの: 無し。最初のタスクで SSP を測る。
- 同じウェーブに置かない相手: `kanade/msg.rs` を触る spec（`minute-hour-events`・`timer-raise-directives`・`shell-tooltip`・`click-wait-tag`・`dressup-change-events`）。
- 規模: 10 タスク。分割はしない。優先度の区分: B。要件定義のモデル: 済み（実装から始める）。
