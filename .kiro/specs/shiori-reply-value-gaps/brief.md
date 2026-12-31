# Brief: shiori-reply-value-gaps

> 2026-12-31 `/kiro-discovery` で起票。`shiori-error-level-keep-value` の完了時の棚卸で残った、SSP との違い 2 件。どちらも承認済みの決め（同 spec の決め 5 と `design.md` の Non-Goals）を変えるので、起票だけして直していない。

## Problem

- **ゴーストの作者と利用者**: 会話中のキャラクターをダブルクリックしたとき、SHIORI が「何も話さない」つもりで空の `Value` の 200 を返すと、areka では話の途中で台詞が止まる。SSP では最後まで続く。
- **ゴーストの作者**: SHIORI が 403（許していない）・501（作っていない）で断った応答に `Value` が付いていると、areka はその台詞を再生する。SSP は再生しない。

## Current State

どちらも SSP 2.9.53 と areka の実機で測った（2026-12-31。記録は `shiori-error-level-keep-value` の `research.md` の 17 章と 19 章）。

| 件 | 応答 | areka | SSP |
|---|---|---|---|
| 1 | 会話中のふつうのイベント（`OnMouseDoubleClick` で測った）に、200・空の `Value` | 今の台詞を空の台本と入れ替える。話は途中で止まる | 今の台詞を続ける |
| 2 | 403・501 で、`ErrorLevel` が無く `Value` が在る | 再生する | 再生しない |

- 件 1 は、`ErrorLevel` の有無によらず起きる。入れ替えているのは `crates/areka-kanade/src/schedule/steady.rs` の `on_reply` で、`ShioriOutcome::Value` なら中身を見ずに置き換える。
- 台本の `\![raise]`・`\![timerraise]` で起こしたイベントでは、areka も SSP も今の台詞を続ける。違うのはふつうのイベントだけ。
- 件 2 の判定は `crates/areka-shiori-client/src/client.rs` の `map_get_reply` に在る。エラーにするのは 400・500 と、値を使わない `ErrorLevel` つきだけ。他のゴーストからの NOTIFY を読む `read_notify_status` は、すでに 400〜599 番をまとめて断られたとしている。
- YAYA と里々の検体は、空の `Value` の 200 を返さなかった。里々は許していない呼び出しに 403 を返すが、`Value` が付くかは確かめていない。
- 今の扱いは `doc/compat-architecture.md` の「SHIORI のエラー応答」の行に、SSP との違いとして書いてある。

## Desired Outcome

- 2 件のそれぞれについて、SSP に合わせるか今のままにするかが決まっている。
- 合わせる件は、決定論のテストで固定し、`doc/compat-architecture.md` の行から違いの記述が消えている。

## Approach

提案（未決）:

- 件 1: 会話中に空の `Value` が返ったら、204 と同じに今の台詞を続ける。変えるのは `on_reply` の置き換えの腕だけにする。話していないときの空の `Value`・`OnTranslate` の空の訳・選択肢の段の扱いは変えない。
- 件 2: GET の応答でも、400〜599 番をエラーにする。`read_notify_status` と条件がそろう。

採らなかった案: `keeps_value` で空の `Value` を外す。`ErrorLevel` の有無で空の扱いが分かれ、`ErrorLevel` の無い応答の違いは残る。

## Scope

- **In**: 上の 2 件・決定論のテスト・`doc/compat-architecture.md` の行・`doc/ssp-mcp/areka-tools.md` の「エラー応答とは」の文。
- **Out**: `ErrorLevel` の付いた応答の決まりと記録（完了 `shiori-error-level-keep-value`）。空の `ErrorLevel` を記録すること。

## Boundary Candidates

- 件 1: kanade の進行（`schedule/steady.rs`）。
- 件 2: 応答の判定（`areka-shiori-client` の `client.rs`）。

## Out of Boundary

- 台詞の置き換えの決まり（`events::value_replaces_active_talk`）は変えない。

## Upstream / Downstream

- **Upstream**: なし（✅ `shiori-error-level-keep-value`）。
- **Downstream**: `query_shiori` の `OK:`・`NG:` の境は、件 2 の判定と一緒に動く。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `shiori-capability-notify`・`ondestroy-on-exit`・`ghost-communicate`・`makoto-dll-host`（`client.rs` か kanade の進行を触る）。同じウェーブに置くときはファイルの重なりを確かめる。

## Constraints

- 空の `Value` を在るとして扱うのは、開発者が承認した決めである。件 1 を直すなら、その決めを会話中だけ改める。

## 要件の段で決めること（議題の候補）

1. 件 1 を SSP に合わせるか。推奨は合わせる。利用者には、話が途中で消える不具合に見える。
2. 件 2 を SSP に合わせるか。推奨は合わせる。
3. 件 2 の範囲。測ったのは 403 と 501 だけなので、404・503 などと、311・312・300 番台を SSP で測ってから決める。
4. 件 1 で「続ける」にするイベントの範囲。測ったのは `OnMouseDoubleClick` だけなので、ほかの入力のイベントを 1 つ足して測る。

## 見立て

- 規模: XS〜S（4〜7 タスク）。優先度の区分: B。
- 要件定義のモデル: Opus
