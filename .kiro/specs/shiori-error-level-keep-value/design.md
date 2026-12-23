# Design Document: shiori-error-level-keep-value

## Overview

**Purpose**: 辞書に小さなエラーが在っても、SHIORI が返した台詞と値をゴーストの利用者へ届ける。エラーが起きたことは WARN の記録 1 行で作者へ伝える。

**Users**: ゴーストの利用者と、辞書の作者。

**Impact**: `areka-shiori-client` の判定 2 か所を狭め、記録を 1 種類足す。kanade から先のコードは変えない（説明の文だけ直す）。

### Goals
- 状態が 204 を除く 200 番台で `Value` が在れば、`ErrorLevel` が付いていても値を使う。
- 他のゴーストからの NOTIFY の成否も、同じ 1 つの条件で決める。
- 値を使ったときも、WARN を応答 1 つにつき 1 行残す。

### Non-Goals
- エラーを画面で知らせること（作らないと決めた。決め 9）。
- 400・500 の扱い、見出しの読み取り、バイト値 1 で区切った値の分解。
- 403・501 などが `ErrorLevel` なしで `Value` を返したときの扱い（今のまま再生する）。

## Boundary Commitments

### This Spec Owns
- `ErrorLevel` の付いた応答の値を使うかの条件（`keeps_value`）と、それを使う判定 2 か所。
- 記録 `shiori_reply_with_error_level` の名前・欄・出す時点。
- 上の条件を書いた説明の文、`doc/COMPAT_ARCHITECTURE.md` の 2 行、網羅台帳の 4 行とその写し。

### Out of Boundary
- `read_header_fields`（`shiori3.rs`・`shiori4.rs`）の読み取りと、`ParsedResponse`・`ValueReply` の欄。
- kanade の `round_trip_folding`・`read_reply` と、今の記録 `shiori_error_response`・`translate_reply`。
- 応答を読まない NOTIFY（`notify_with_headers`）。

### Allowed Dependencies
- 今在る `tracing` と、テストの `log-capture-kit` だけを使う。クレートも公開の関数も足さない。
- 判定は `areka-shiori-client` の中で閉じる。kanade へ `ErrorLevel` を渡さない。

### Revalidation Triggers
- `ParsedResponse` を読む口が増えるとき: `parse_for` か、同じ記録の関数を通す。
- 判定の条件か記録の名前を変えるとき: `mcp-shiori-query`・`ondestroy-on-exit` を見直す。
- SSP の測定が仮の答えと違ったとき: 「測る値と仮の答え」に従う。

## Architecture

### Existing Architecture Analysis

- GET は全部 `get_with_headers` → `parse_for` → `map_get_reply` → `map_get_result` を通る。イベント・リソースの問い合わせ・`OnTranslate`・起動の先読みのどれも同じ道である。
- 他のゴーストからの NOTIFY は `read_notify_status` で成否を決める。GET の道とは別の関数である。
- `Err` になった応答の記録は、kanade が 1 行残す。`Ok` になった応答の `ErrorLevel` は `areka-shiori-client` で捨てられるので、値を使うときの記録はこのクレートで書く。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Get[GET response] --> ParseFor[parse_for]
    ParseFor --> MapGet[map_get_result]
    Notify[NOTIFY from other ghost] --> ReadNotify[read_notify_status]
    ParseFor --> Warn[warn helper]
    ReadNotify --> Warn
    Warn --> Keeps[keeps_value]
    MapGet --> Keeps
    ReadNotify --> Keeps
    MapGet --> Kanade[kanade real.rs]
    ReadNotify --> Kanade
```

| 決め | 理由 | 採らなかった案 |
|---|---|---|
| 条件を `keeps_value` 1 つに書き、判定 2 か所と記録が呼ぶ | GET と NOTIFY、判定と記録が食い違わない | 各所に式を書く案は、測定で条件が変わったとき直し忘れる |
| 記録は `parse_for` と `read_notify_status` で出す | どちらも要求の ID を知り、窓なしでテストできる | `map_get_result` は ID を知らない。`ValueReply` で kanade へ運ぶ案は 7 か所を直し、`ghost-communicate` と同じ行に触る |
| 値は `?`（Debug）で書く | CR とバイト値 1 が `\r`・`\u{1}` になり、1 行に収まる | `%`（Display）は制御文字をそのまま渡す |

### Technology Stack

今の `areka-shiori-client`（Rust 2024・`tracing`）だけを使う。

## 測る値と仮の答え

Windows の SSP が要り、**まだ 1 つも測っていない**。最初のタスクで測り、結果と SSP の版を `research.md` と COMPAT の行に書く。

| 測る値 | 仮の答え | 外れたら |
|---|---|---|
| 200・`Value` あり × `warning`・`critical`（決め 1・2） | 台詞を再生する | **実装へ進まず、開発者に報告する**。要件 1.1 から決め直す |
| 200・`Value` あり × `info`・`notice`・`error`・知らない語・空・`warning` と `critical` をバイト値 1 で並べた値（決め 2） | 再生する | 開発者に報告する。上の 2 つが再生されていれば実装は進め、SSP との違いを COMPAT に書く |
| 403・501・204 × `Value` あり × `critical`。403・501 は `ErrorLevel` なしも流す（決め 4） | 再生しない | `keeps_value` の範囲と表のテスト、要件 1.3・4.3。403・501 を再生するなら、`read_notify_status` の 400〜599 の条件と、要件 4.5・4.6 も見直す |
| 200・空の `Value`・`critical`。会話中に流す（決め 5） | `ErrorLevel` の無い空の `Value` と同じ動き | `keeps_value` に「空でない」を足し、表のテストと要件 1.4 を直す |
| `username` に 200・値あり・`critical`（決め 8） | 名前が使われる | 開発者に報告する。条件は ID を見ないので、要件 2.1 の決め直しになる |
| `OnTranslate` に 200・値あり・`critical`（決め 8） | 訳が使われる | 同上（要件 1.7） |

**測り方**

- YAYA の `request` 関数は、返した文字列がそのまま応答になる見込みである（この作り自体も最初に確かめる）。システム辞書の代わりに、要求の ID で応答の文字列を選ぶ小さな `request` を書き、最小のゴーストにする。
- YAYA も検体もリポジトリに入っていない。手元の検体の写しから DLL を取り、作ったゴーストはリポジトリに入れない。辞書の全文は `research.md` に写す。
- `OnBoot` で選択肢を並べ、選んだ ID に各組の応答を返す。台詞には組の番号を書く。空の `Value` の組だけは、会話中に起こせる `OnMouseDoubleClick` で返す。知らない ID には 204 を返す。
- `OnTranslate` は台詞ごとに届くので、その組を選んだ直後の 1 回だけ訳を返し、ほかは 204 を返す。`username` は起動のときに問われるので、応答を替えて起動し直す。
- 先に `ErrorLevel` の無い 200 と、`ErrorLevel` の無い空の `Value` を流し、比べる基準にする。
- `ssp_shiori_log.txt` で、意図した応答が届いたことを確かめる。台詞が出たか、エラーログ、「○○レベル以上のエラー発生を通知」の設定も控える。
- 実装の後、同じゴーストを areka で動かし、台詞と WARN を見る。

## File Structure Plan

### 新しいファイル
- `crates/areka-shiori-client/src/client_error_level_tests.rs` — `ErrorLevel` の表のテストと記録のテスト。`client_tests.rs`（753 行）にほかの spec もテストを足すので分ける。

### 変えるファイル（コード）
- `crates/areka-shiori-client/src/client.rs` — `keeps_value`・記録の関数・判定 2 か所・説明・テストの接続宣言。491 行から約 40 行増える。
- `crates/areka-shiori-client/src/client_tests.rs` — 逆にする 1 件。
- 説明の文だけ: `crates/areka-shiori-client/src/shiori3.rs`・`error.rs`、`crates/areka-kanade/src/msg.rs`・`other_ghost.rs`・`shiori/real.rs`。

### 変えるファイル（文書・実装のときだけ）
- `doc/COMPAT_ARCHITECTURE.md` — 325 行と 397 行。
- `doc/ukadoc-coverage/briefing-shiori.md`・`doc/ukadoc-coverage/ledger/shiori.toml` — 群 12 と該当の 4 行。
- `doc/ukadoc-coverage/report/shiori.md`・`report/summary.md` — 機械が作り直す。

`briefing.md`・`linkage.md`・`roadmap-draft.md` は変えない。`briefing.md` の件数の囲みに `spec_shiori3` のページは無く、`ErrorLevel` の `priority`（`A18`）も状態では変わらない。`main` の写しで状態だけを `degraded` にして道具を走らせ、変わるのが報告 2 本だけであることと、`check` と `--test consistency`（105 件）が通ることを確かめた（2026-12-23・Linux）。

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Contracts |
|-----------|-------|--------|--------------|-----------|
| KeepRule（`client.rs`） | 線の層 | 値を使う条件と、GET・NOTIFY の判定 | 1.1〜1.4, 1.9, 2.1, 2.2, 4.1〜4.7 | Service |
| KeptValueRecord（`client.rs`） | 線の層 | WARN 1 行 | 3.1〜3.5 | Event |
| ErrorLevelTests（`client_error_level_tests.rs`・`client_tests.rs`） | テスト | 新しい扱いと変えない扱いの固定 | 5.1〜5.4 | — |
| Documents（`doc/`） | 文書 | 実装と同じことを書く | 6.1〜6.5 | — |

### KeepRule

```rust
/// `ErrorLevel` が付いていても値を使う応答か（204 を除く 200 番台で、値の見出しが在る）。
fn keeps_value(parsed: &ParsedResponse) -> bool {
    (200..300).contains(&parsed.status) && parsed.status != 204 && parsed.value.is_some()
}
```

- `map_get_result` のエラーの条件: `status == 400 || status == 500 || (error_level.is_some() && !keeps_value(&parsed))`。204 の枝より先に見る順は保つ。逆にすると、204 に `ErrorLevel` が付いた応答の記録が消える。
- `read_notify_status` のエラーの条件: `(400..600).contains(&status) || (error_level.is_some() && !keeps_value(&parsed))`。
- レベルの中身は見ない。空の `Value` は `Some("")` なので、値が在るとして扱う。

**真理値表**（3.0 と SHIORI4。「W」は WARN 1 行。太字が今と変わる所）

| 状態 | `Value` | `ErrorLevel` | GET | NOTIFY（他のゴーストから） |
|---|---|---|---|---|
| 204 を除く 200 番台 | あり（空も） | あり | **値を使う・新しい W**（今は返事なし・W） | **届いた・新しい W**（今は断られた・W） |
| 同上 | あり（空も） | なし | 値を使う・記録なし | 届いた・記録なし |
| 同上 | なし | あり | 返事なし・W | 断られた・W |
| 同上 | なし | なし | 返事なし・記録なし | 届いた・記録なし |
| 204 | 問わない | あり | 返事なし・W | 断られた・W |
| 204 | 問わない | なし | 返事なし・記録なし | 届いた・記録なし |
| 400・500 | 問わない | 問わない | 返事なし・W | 断られた・W |
| ほかの 400・500 番台 | 問わない | あり | 返事なし・W | 断られた・W |
| 同上 | 問わない | なし | 値を使う（無ければ返事なし）・記録なし | 断られた・W |
| 200〜599 の外と 300 番台 | 問わない | あり | 返事なし・W | 断られた・W |
| 同上 | 問わない | なし | 値を使う（無ければ返事なし）・記録なし | 届いた・記録なし |

今の条件との差は「`ErrorLevel` が在り、`keeps_value` が真」の応答だけである。そのときは 400・500 番台に当たらないので、変わるのは 1 行目に限られる。SHIORI/2.x は `error_level` がいつも `None` なので、どの行も変わらない。

### KeptValueRecord

```rust
/// `ErrorLevel` が付いていても値を使う応答を、警告で 1 行書く（当たらない応答では何もしない）。
fn warn_kept_value(req: &ShioriRequest<'_>, parsed: &ParsedResponse);
```

| 項目 | 値 |
|---|---|
| 段・target・event | WARN・`areka-shiori-host`・`shiori_reply_with_error_level` |
| `method` | `"GET"`・`"NOTIFY"`（`Method` を `match` で写す。kanade の記録の `method` と同じ綴り） |
| `id` | `req.id` |
| `status` | 応答の状態 |
| `error_level` | Debug で書く |
| `error_description` | 在るときだけ Debug で書く（`Option` を `tracing::field::debug` で写す。先例は `crates/areka/src/menu/trigger.rs`） |
| 文 | 「SHIORI の応答に ErrorLevel が付いている——成功した応答として扱う」 |

- 出す条件は「`error_level` が在り、`keeps_value` が真」だけである。判定より前に呼んでも、`Err` になる応答では出ない。
- 呼ぶ所は 2 つ: `parse_for` の `note_response` の後と、`read_notify_status` の成功の腕。1 つの応答はどちらか片方だけを 1 度通る。
- `Err` の応答は今までどおり kanade が記録する。同じ応答に両方の記録は出ない。
- 長さの上限は置かない。今のエラー応答の記録と同じである。

### 説明の直し

コードの説明に spec の名前・要件の番号を書かない。

| 所 | 今の文 | 直す中身 |
|---|---|---|
| `client.rs` 冒頭の「責務」 | 「200 は `Some(Value)`／204 は `None`／400・500・`ErrorLevel` は `Err(RequestError::Shiori)` を返す」 | `ErrorLevel` は、204 を除く 200 番台に値が在れば `Err` にせず、値を返して警告を 1 行書く |
| 同「失敗経路のログ規律」 | 「SHIORI エラー応答（400/500/ErrorLevel）も panic せず」 | 「400・500 と、値を使わない `ErrorLevel` つき」 |
| `get` | 「400 / 500 / `ErrorLevel` あり → `Err(…)`」と `# Errors` の「SHIORI エラー応答（400/500/ErrorLevel）」 | 同上 |
| `notify_reading_status_with_headers` | 「400 番台・500 番台・`ErrorLevel` つきの応答は」 | GET なら値を使う応答は成功にする。前の行の「`ErrorLevel` の扱いは GET と同じ」は、直した後は正しいので残す |
| `parse_for` | 記録の説明に無い | `ErrorLevel` つきで値を使う応答に警告を 1 行書く |
| `read_notify_status` | 「400 番台・500 番台・`ErrorLevel` つきを状態の番号つきのエラーにし」 | 値を使う応答は成功にし、警告を 1 行書く |
| `map_get_result` | 「`status == 400 \|\| status == 500 \|\| error_level.is_some()` なら」「200 でも `ErrorLevel` 付きならエラーとして扱うため」 | 新しい条件と、204 より先に見る理由 |
| `shiori3.rs` の `ParsedResponse` | 「その意味論的判断（400/500/`ErrorLevel` → エラー）は」 | 「どの応答をエラーとするかの判断は」。条件を写さない |
| `error.rs` の `ShioriError` | 「SHIORI エラーステータス（400 / 500・`ErrorLevel` / `ErrorDescription` 付き）」 | 「エラーとして扱う応答」 |
| `error.rs` の `Status` | 「SHIORI が非成功ステータスを返した（400 / 500）。」 | 200 で値の無い `ErrorLevel` つきもここへ来ることを足す |
| `kanade/msg.rs` の `ShioriFailure::Status` | 「（400・500・`ErrorLevel` つき）」 | 「（400・500 と、値を使わない `ErrorLevel` つきなど）」 |
| `kanade/other_ghost.rs` の `OtherGhostOutcome::Declined` | 「NOTIFY: 400 番台・500 番台。」 | 「NOTIFY: 400 番台・500 番台と、値を使わない `ErrorLevel` つき。」 |
| `kanade/shiori/real.rs` 119 行 | 「（400・500・`ErrorLevel` つきを `Err` にする）」 | 「（400・500 番台と、値を使わない `ErrorLevel` つきを `Err` にする）」 |

### Documents

直す順は、COMPAT → `briefing-shiori.md` の群 12 → 台帳の頭の注記（節の全体を貼り直す）→ 台帳の 4 行 → 道具、とする。

**COMPAT 325 行**。2 つ目の欄の「エラー応答は返事なし（204）と同じ扱いにして」の前後を次のように改め、残りの文は保つ。

> **しない**。エラー応答とするのは、400・500 と、`ErrorLevel` の付いた応答のうち値を使わないもの（`Value` が無い・状態が 204・状態が 200 番台でない）である。……（今の文）……
> **`Value` の在る 200 番台（204 を除く）の応答は、`ErrorLevel` が付いていても値を使う**。レベルは問わず、空の `Value` も在るとして扱う。記録を 1 件残す（`warn!`・target `areka-shiori-host`・`event="shiori_reply_with_error_level"`）。他のゴーストから届いた NOTIFY は、`ErrorLevel` については同じ条件で成否を決め、ほかに 400〜599 番も断られたとする。定義点＝`crates/areka-shiori-client/src/client.rs` の `keeps_value`。
> **正典との違い**: 正典は `ErrorLevel` を「ユーザーになにかしらのエラーが起きたことが通知される」とするが、areka は画面に出さず記録だけに残す（開発者の決め 2026-12-23「SHIORI の辞書のエラーは、画面には出さず記録だけに残す」）。理由は、失敗をゴーストの台詞で伝える方針であることと、見て直せるのが主に辞書の作者で、記録で確かめられることである。

根拠の欄に足す文: 正典は 200 を「成功、返り値(Value)あり。」とし、台詞を捨てるとは書いていない。YAYA と里々は値と一緒に `ErrorLevel` を返す。SSP で測った結果と版（最初のタスクの結果を写す）。判定のテストの名前も足す。1 つ目の欄の「`ErrorLevel` 付き」は「値を使わない `ErrorLevel` 付き」に、担当の欄には本 spec を足す。

**COMPAT 397 行**（`OnTranslate`）。「エラー応答（400・500 等）」に「何をエラー応答とするかは『SHIORI のエラー応答』の行と同じ。`Value` の在る 200 番台（204 を除く）は、`ErrorLevel` が付いていても訳を採る」を足す。

**台帳の共通の文**（群 12 の写し 2 か所と 4 行）

```
壊れ方: 該当なし。areka はステータスコードと Value・ErrorLevel・ErrorDescription を読み取って
使っている。
値を使う条件: ErrorLevel が付いていても、204 を除く 200 番台で Value が在れば値を使う（空の Value も
在るとして扱い、レベルは問わない）。
ログ: 値を使うときは warn（shiori_reply_with_error_level）を 1 行残す。400・500（他のゴーストからの
NOTIFY では 400〜599 番）と、ErrorLevel が
付いていて値を使わない応答は SHIORI のエラーとして呼び出し元へ返り、kanade が返事なしに写して
warn（shiori_error_response。OnTranslate では translate_reply）を 1 行残す。ステータス行から数値が
取れない応答と、UTF-8 でない SHIORI4 の応答は読み取り失敗になり、error（他のゴーストからの NOTIFY
では warn）を残す。3.0 の応答の読めないバイトは代替文字に替えて読み続ける。
根拠の場所: crates/areka-shiori-client/src/shiori3.rs の parse_response（ステータス行）と
read_header_fields（ヘッダの分岐）、crates/areka-shiori-client/src/client.rs の keeps_value・
map_get_result・read_notify_status。
```

`ErrorLevel` の行だけ、1 つ目の段落を次に替える。群 12 の共通の文の下にも、この差し替えを書く。

```
壊れ方: 黙っては壊れない。値は使い、エラーが起きたことも記録に残るが、画面には出さない。
正典との違い: 正典は「ユーザーになにかしらのエラーが起きたことが通知される」とする。areka は画面に
出さず、記録だけに残す。開発者の決め（2026-12-23）「SHIORI の辞書のエラーは、画面には出さず記録だけに
残す」による。先送りではなく、作らない。理由: areka は失敗をゴーストの台詞で伝える方針である。
見て直せるのは主に辞書の作者で、記録で確かめられる。
```

行ごとの末尾の文も直す。

| 行 | 直し |
|---|---|
| `ErrorLevel` | `status = "degraded"`。「有無だけでエラーの枝へ倒す（ステータスコードが 200 でも倒れる）」を、「有無と keeps_value で決め、値の中身は見ない」に替える |
| `ErrorDescription` | 「値を使うときは、在れば記録に添える」を足す |
| `Value` | 分岐の場所を `read_header_fields` に直す |
| ステータスコード | 「204 を除く 200 番台かどうかは、ErrorLevel の付いた応答の値を使うかの条件にも使う」を足す。SHIORI/2.x の段落は変えない |

- 4 行の `owner` は変えない。
- `degraded` の行に正典 URL の証拠は要らないが、`shiori3.rs` の URL の行は残す。在っても検査は通る。

**`briefing-shiori.md` のほかの所**

| 所 | 直し |
|---|---|
| 群 12 の「状態」（489 行） | `ErrorLevel` は `degraded`、ほかの 3 件は `implemented` |
| 群 12 の「判断の根拠の場所」 | `read_header_fields`・`keeps_value`・`read_notify_status` を足す |
| 群 12 の「優先度」 | 「`A18`（調査時点は `""`）」。台帳の 4 行に合わせる |
| 群 12 の本文（1358 行から） | 「失うものは無い」を、画面の知らせが無いこと（決めと日付つき）に直す。「相手が失敗を返したときは黙って捨てず」に、値を使う条件を足す |
| 対応の表（1453 行） | `implemented` 3・`degraded` 1。群の件数 4 と、部ごとの合計は変わらない |
| 冒頭の件数（8・12・28・29・58 行） | 数は変えず、28 行の表の直後に「この表と本文の件数は調査時点（2026-09-06）のもの。今の件数は `report/shiori.md` を見る」と 1 文足す |

冒頭の `implemented` 21 は調査時点の数で、台帳は今 122 である。ほかの spec も直してこなかったので、1 だけ引くと、どの時点とも合わない数になる。

**道具**（この順）

1. `cargo run -p ukadoc-survey -- report` — `report/shiori.md` が変わる（実装済み 122 → 121・縮退 3 → 4。`spec_shiori3` は 14 → 13・1 → 2）。ほかの 3 本は変わらない。
2. `cargo run -p ukadoc-survey -- report-summary` — `report/summary.md` が変わる（480 → 479・25 → 26）。
3. `cargo run -p ukadoc-survey -- check`
4. `cargo test -p ukadoc-survey`

数は 2026-12-23 のもので、ほかの spec が先に着地すれば変わる。`ledger-init` は走らせない。群 12 の写しは検査が見ないので、`#` を外した台帳の注記と `briefing-shiori.md` を行単位で比べて一致を確かめる。

## Requirements Traceability

| Requirement | Summary | Components | 確かめ |
|-------------|---------|------------|--------|
| 1.1, 1.2, 1.3, 1.4 | レベルを問わず、200 番台の値を使う | KeepRule | 新 1・逆 1・測定 |
| 1.5 | `SecurityLevel` は今の規則 | KeepRule | 新 1、`external_reply_level_reaches_the_outcome` |
| 1.6, 1.7, 1.8 | 起動・終了・翻訳・外からのイベント | KeepRule | 下の「kanade の今のテスト」 |
| 1.9 | SHIORI4 も同じ | KeepRule | 新 1 |
| 2.1, 2.2 | リソースの値と既定の値 | KeepRule | 新 1、`caption_value_is_returned_verbatim`・`prefetch_maps_outcomes_to_resource_outcome` |
| 3.1, 3.2, 3.3, 3.4, 3.5 | WARN 1 行 | KeptValueRecord | 新 2・新 3 |
| 4.1, 4.2, 4.3 | ほかのエラー応答は変えない | KeepRule | 新 1、`actor_error_response_tests.rs` |
| 4.4 | 回数で終わらせない | KeepRule | 状態を持たない関数で、数える所を足さない |
| 4.5, 4.6 | NOTIFY の成否 | KeepRule | 新 3、`the_plain_notify_never_reads_status_and_the_new_one_never_adopts` |
| 4.7 | 2.x は読まない | KeepRule | 新 4 |
| 5.1, 5.2, 5.3, 5.4 | 決定論テスト | ErrorLevelTests | 新 1〜4・逆 1 |
| 6.1, 6.2, 6.3, 6.4, 6.5 | 文書 | Documents | 道具と、写しの行単位の比較 |

## Error Handling

新しいエラーの型は無い。値を使わない応答は、今までどおり `ShioriError::Status` で kanade へ渡り、致命の失敗にならない。

## Testing Strategy

### 新しいテスト（`client_error_level_tests.rs`）

応答はバイト列から作り、`ParsedResponse` を直に組まない。`ghost-communicate` が欄を足しても直さずに済む。期待値は状態ごとに表へ直に書き、`keeps_value` を呼んで求めない。`client_tests.rs` の補助の関数は非公開なので、`client_shiori2_tests.rs` と同じく自分の分を書く。Debug で書いた欄は `field_str` で取れないので、`field` で比べる。

1. **GET の表**: 状態（200・201・299・204・300・311・403・501・400・500）× `Value`（なし・空・あり）× `ErrorLevel`（なし・正典の 5 つ・空・知らない語・バイト値 1 の並び）を、3.0 と SHIORI4 の両方で `parse_for` と `map_get_reply` に通す。`SecurityLevel` の付いた 1 組も見る。
2. **GET の記録**: 値を使う応答で 1 行だけ出て、段・target・`method`・`id`・`status`・`error_level`・`error_description` が合う。`ErrorDescription` が無ければその欄も無い。CR とバイト値 1 を含む値でも、欄に生の制御文字が無い。1 の表のほかの応答では 0 行である。
3. **NOTIFY の表と記録**: 真理値表の NOTIFY の列を `read_notify_status` で確かめる。値を使う応答では記録が 1 行、ほかは 0 行である。
4. **2.x**: `Sentence` と `ErrorLevel` の在る 200 で値が返り、記録が 0 行である。

### 今のテスト

- **逆にする 1 件**: `client_tests.rs` の `map_get_result_200_with_error_level_is_error`。名前を `map_get_result_200_with_value_and_error_level_is_some` に変え、値が返ることを確かめる。直前の説明と固定値 `"ignored"` も直す。
- **変えない**: `a_3_0_notify_reading_status_with_error_level_is_a_status_error`（応答に `Value` が無い）、`a_2x_notify_reading_status_ignores_error_level_like_get`、`map_get_result_500_is_shiori_status_error`。`actor_other_ghost_tests.rs` は偽の SHIORI が成否を直に返すので影響しない。

### kanade の今のテスト

kanade が受け取る `ShioriOutcome::Value` に `ErrorLevel` の欄は無いので、値が返った後の動きは `ErrorLevel` の無い応答と分かれようがない。その動きは次の今のテストが守る。

| 要件 | テスト |
|---|---|
| 1.6 | `boot_type_value_skips_onboot_and_starts_talk`・`farewell_talk_without_quit_tag_still_terminates` |
| 1.7 | `value_with_text_is_adopted_as_replaced`・`empty_value_is_adopted_as_empty` |
| 1.8 | `notify_reaches_shiori_and_answers_the_script_before_translation`・`get_with_a_script_is_delivered_and_the_talk_starts`・`notify_goes_to_the_status_reading_entrance_and_maps_its_status` |

kanade にテストは足さない。足しても、偽の SHIORI に `Value` を返させる今のテストと同じものになる。

### 走らせるもの

`cargo test -p areka-shiori-client -p areka-kanade -p ukadoc-survey` を Windows で走らせる。この文書を作った環境は Linux で、`areka-shiori-client` と `areka-kanade` は組み立てもテストもしていない。

## ほかの spec との順

どれも `main` に文書だけが在る（2026-12-23）。

| spec | 本 spec が先に着地 | 相手が先に着地 |
|---|---|---|
| `shiori-capability-notify` | 相手のコードは変わらない。相手の要件の決め 4 の「状態が 200 でも台詞を捨てて返事なしとして扱う」は古くなるので直す | 本 spec は見出しも `ParsedResponse` の欄も足さないので、相手の突き合わせのテストに当たらない。`shiori3.rs` の説明に `eq_ignore_ascii_case(` と書かない（個数を数える検査が在る）。報告 2 本は作り直す |
| `ondestroy-on-exit` | 相手は `read_notify_status` をそのまま使う。`OnDestroy` の返事に値と `ErrorLevel` が在れば、`shiori_error_response` の代わりに本 spec の警告が 1 行出る。相手の設計の「`ErrorLevel` つきの返事は `shiori_error_response`」は、値を使わない応答だけの話に直す | `other_ghost_notify_unreadable` の改名を保つ。新しい記録の文は他のゴーストに限らない言い方なので、直さず使える |
| `mcp-shiori-query` | 相手の `exchange_get` は `parse_for` を通す（通せば記録が出る）。要件の「エラー応答」の定義と、設計の「400・500・`ErrorLevel` 付き」の行を直す。`carried_reply` のテストは、200＋`ErrorLevel` を値ありと値なしに分ける | 記録は `parse_for` に足すだけで済む。`exchange_get` が `parse_for` を通ることを確かめ、上の文書とテストを本 spec で直す |
| `ghost-communicate` | 相手は `parse_for` に上限の警告を並べて足す。設計の「値ごと `Err` になるので、宛先も届かない」は、値を使わない応答だけの話に直す | `keeps_value` は足された欄を見ない。上限の警告とは event の名前が違い、1 つの応答に両方出てもよい |

## タスクの見込み

大きなタスクは 5 つ、細目を入れて 8〜10 件の見込みである。

1. SSP を測る（`warning` か `critical` が再生されなければ、ここで止める）。
2. `keeps_value`・記録・判定 2 か所と、テスト。
3. 説明の文を直す（`areka-shiori-client`・`areka-kanade`）。
4. COMPAT・`briefing-shiori.md`・台帳を直し、報告を作り直す。
5. 測定のゴーストを areka で動かして確かめる。

2 と 3 は同じ `client.rs` に触るので並べない。

## Open Questions / Risks

- **未決 1**: SSP の動きは全部測っていない。
- **未決 2**: `briefing-shiori.md` の冒頭の件数は、数を変えず「調査時点」と断る案で書いた。要件 6.5 の「件数を書いた文書」を、今の数に合わせることと読むなら、台帳から全部の状態を数え直す。
- **危険**: `error` や `critical` でも台詞が出るので、作者が画面でエラーに気付く機会は増えない。記録で見る（決め 9）。
