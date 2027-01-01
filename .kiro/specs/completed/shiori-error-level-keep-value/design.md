# Design Document: shiori-error-level-keep-value

## Overview

**Purpose**: 辞書に小さなエラーが在っても、SHIORI が返した台詞と値をゴーストの利用者へ届ける。エラーが起きたことは 記録 1 行（初めての中身は WARN）で作者へ伝える。

**Users**: ゴーストの利用者と、辞書の作者。

**Impact**: `areka-shiori-client` の判定 2 か所を狭め、記録を 1 種類足し、ふつうの NOTIFY の応答から `ErrorLevel` を読む。kanade から先のコードは変えない（説明の文だけ直す）。

### Goals
- 状態が 204 を除く 200 番台で `Value` が在れば、`ErrorLevel` が付いていても値を使う。
- 他のゴーストからの NOTIFY の成否も、同じ 1 つの条件で決める。
- 値を使ったときと、ふつうの NOTIFY の応答に `ErrorLevel` が付いていたときに、記録を応答 1 つにつき 1 行残す。初めての中身は WARN、同じ中身の 2 度目からは DEBUG にする。

### Non-Goals
- エラーを画面で知らせること（作らないと決めた。決め 9）。
- 400・500 の扱い、見出しの読み取り、バイト値 1 で区切った値の分解。
- 403・501 などが `ErrorLevel` なしで `Value` を返したときの扱い（今のまま再生する）。

## Boundary Commitments

### This Spec Owns
- `ErrorLevel` の付いた応答の値を使うかの条件（`keeps_value`）と、それを使う判定 2 か所。
- 記録 `shiori_reply_with_error_level` の名前・欄・出す時点・段と、同じ中身を覚える集まり。
- 上の条件を書いた説明の文、`doc/compat-architecture.md` の 3 行、網羅台帳の 4 行とその写し、NOTIFY の応答を読まないと書いた 2 行の文。

### Out of Boundary
- `read_header_fields`（`shiori3.rs`・`shiori4.rs`）の読み取りと、`ParsedResponse`・`ValueReply` の欄。
- kanade の `round_trip_folding`・`read_reply` と、今の記録 `shiori_error_response`・`translate_reply`。
- ふつうの NOTIFY の成否と、応答の `Charset` を採らない決め（`notify_with_headers` の結果は変えない）。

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
- ふつうの NOTIFY（`notify_with_headers`）は応答を読まずに捨てる。`ErrorLevel` が付いていても、どこにも残らない。
- `Err` になった応答の記録は、kanade が 1 行残す。`Ok` になった応答の `ErrorLevel` は `areka-shiori-client` で捨てられるので、値を使うときの記録はこのクレートで書く。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Get[GET response] --> ParseFor[parse_for]
    ParseFor --> MapGet[map_get_result]
    Notify[NOTIFY from other ghost] --> ReadNotify[read_notify_status]
    Plain[plain NOTIFY] --> PlainNote[warn_notify_error_level]
    ParseFor --> Warn[warn_kept_value]
    ReadNotify --> Warn
    PlainNote --> Record[write record]
    Warn --> Record
    Record --> Seen[seen set in negotiator]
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
| ふつうの NOTIFY は `read_notify_status` を通さず、`ErrorLevel` を見て記録するだけの関数を通す | 成否を今のまま成功にし、400・500 で止まる道を作らない | `notify_reading_status_with_headers` へ寄せる案は、エラー応答の扱いまで変わる |
| 同じ中身は 2 度目から DEBUG。覚える集まりは `CharsetNegotiator` に置く | 接続と同寿命で、読み直すと作り直される。同じ型に「初出なら警告、以後は DEBUG」の先例（`charset_unmappable_replaced` など）が在る | 新しい型を接続と `Shiori3Client` に足す案は、公開の作り方が変わり、組み立てる所を全部直す |
| 値は `?`（Debug）で書く | CR とバイト値 1 が `\r`・`\u{1}` になり、1 行に収まる | `%`（Display）は制御文字をそのまま渡す |

### Technology Stack

今の `areka-shiori-client`（Rust 2024・`tracing`）だけを使う。

## 測る値と仮の答え

SSP 2.9.53 で全部の組を測り、どれも仮の答えのとおりだった（2026-12-31・`research.md` の 17 章）。結果と SSP の版は COMPAT の行にも書く。

| 測る値 | 仮の答え | 外れたら |
|---|---|---|
| 200・`Value` あり × `warning`・`critical`（決め 1・2） | 台詞を再生する | **実装へ進まず、開発者に報告する**。要件 1.1 から決め直す |
| 200・`Value` あり × `info`・`notice`・`error`・知らない語・空・`warning` と `critical` をバイト値 1 で並べた値（決め 2） | 再生する | 開発者に報告する。上の 2 つが再生されていれば実装は進め、SSP との違いを COMPAT に書く |
| 403・501・204 × `Value` あり × `critical`。403・501 は `ErrorLevel` なしも流す（決め 4） | 再生しない | `keeps_value` の範囲と表のテスト、要件 1.3・4.3。403・501 を再生するなら、`read_notify_status` の 400〜599 の条件と、要件 4.5・4.6 も見直す |
| 200・空の `Value`・`critical`。会話中に流す（決め 5） | `ErrorLevel` の無い空の `Value` と同じ動き | `keeps_value` に「空でない」を足し、表のテストと要件 1.4 を直す |
| `username` に 200・値あり・`critical`（決め 8） | 名前が使われる | 開発者に報告し、決め直すまで実装を止める。条件は ID を見ないので、要件 2.1 の決め直しになる |
| `OnTranslate` に 200・値あり・`critical`（決め 8） | 訳が使われる | 同上（要件 1.7） |

**測り方**

- YAYA の `request` 関数は、返した文字列がそのまま応答になる見込みである（この作り自体も最初に確かめる）。システム辞書の代わりに、要求の ID で応答の文字列を選ぶ小さな `request` を書き、最小のゴーストにする。
- YAYA も検体もリポジトリに入っていない。手元の検体の写しから DLL を取り、作ったゴーストはワークツリーの `target\` の下に置き、リポジトリに入れない。辞書の全文は `research.md` に写す。
- `OnBoot` で選択肢を並べ、選んだ ID に各組の応答を返す。台詞には組の番号を書く。空の `Value` の組だけは、会話中に起こせる `OnMouseDoubleClick` で返す。知らない ID には 204 を返す。
- `OnTranslate` は台詞ごとに届くので、その組を選んだ直後の 1 回だけ訳を返し、ほかは 204 を返す。`username` は起動のときに問われるので、応答を替えて起動し直す。
- 先に `ErrorLevel` の無い 200 と、`ErrorLevel` の無い空の `Value` を流し、比べる基準にする。
- `ssp_shiori_log.txt` で、意図した応答が届いたことを確かめる。台詞が出たか、エラーログ、「○○レベル以上のエラー発生を通知」の設定も控える。
- 実装の後、同じゴーストを areka で動かし、台詞と WARN を見る。

## File Structure Plan

### 新しいファイル
- `crates/areka-shiori-client/src/client_error_level_tests.rs` — `ErrorLevel` の表のテストと記録のテスト。`client_tests.rs`（816 行）にほかの spec もテストを足すので分ける。

### 変えるファイル（コード）
- `crates/areka-shiori-client/src/client.rs` — `keeps_value`・記録の関数・判定 2 か所・説明・テストの接続宣言。549 行から約 70 行増える。
- `crates/areka-shiori-client/src/charset.rs` — 記録した中身を覚える集まりと、初めてかを答える関数。約 20 行。
- `crates/areka-shiori-client/src/client_tests.rs` — 逆にする 2 件、`the_plain_notify_never_reads_status_and_the_new_one_never_adopts` の直し、`read_notify_status` の呼び方の直し。
- `crates/areka-shiori-client/src/client_shiori2_tests.rs` — `read_notify_status` の呼び方の直し（1 か所）。
- 説明の文だけ: `crates/areka-shiori-client/src/shiori3.rs`・`error.rs`、`crates/areka-kanade/src/msg.rs`・`other_ghost.rs`・`shiori/real.rs`、`crates/areka-ghost/src/shiori_wiring.rs`。

### 変えるファイル（文書・実装のときだけ）
- `doc/compat-architecture.md` — 289 行・327 行・399 行。
- `doc/ssp-mcp/areka-tools.md` — `query_shiori` の「エラー応答とは」の項（627 行）。
- `doc/ukadoc-coverage/briefing-shiori.md`・`doc/ukadoc-coverage/ledger/shiori.toml` — 群 12 と該当の 4 行、応答の `Charset` と `SecurityLevel` の行の 1 文ずつ。
- `doc/ukadoc-coverage/report/shiori.md`・`report/summary.md` — 機械が作り直す。

`briefing.md`・`linkage.md`・`roadmap-draft.md` は変えない。`briefing.md` の件数の囲みに `spec_shiori3` のページは無く、`ErrorLevel` の `priority`（`A18`）も状態では変わらない。`main` の写しで状態だけを `degraded` にして道具を走らせ、変わるのが報告 2 本だけであることと、`check` と `--test consistency`（105 件）が通ることを確かめた（2026-12-23・Linux）。

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Contracts |
|-----------|-------|--------|--------------|-----------|
| KeepRule（`client.rs`） | 線の層 | 値を使う条件と、GET・NOTIFY の判定 | 1.1〜1.9, 2.1, 2.2, 4.1〜4.7 | Service |
| ErrorLevelRecord（`client.rs`・`charset.rs`） | 線の層 | 記録 1 行と、その段 | 3.1〜3.8, 4.6 | Event, State |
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

**真理値表**（3.0 と SHIORI4。「W」は記録 1 行で、「新しい W」の段は下の ErrorLevelRecord が決める。太字が今と変わる所）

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

### ErrorLevelRecord

```rust
/// `ErrorLevel` が付いていても値を使う応答を 1 行記録する（当たらない応答では何もしない）。
fn warn_kept_value(negotiator: &mut CharsetNegotiator, req: &ShioriRequest<'_>, parsed: &ParsedResponse);

/// ふつうの NOTIFY の応答に `ErrorLevel` が在れば 1 行記録する（成否も文字コードも変えない）。
fn warn_notify_error_level(
    version: ShioriVersion, negotiator: &mut CharsetNegotiator,
    req: &ShioriRequest<'_>, resp: &[u8], is_resource: bool,
);

// charset.rs（CharsetNegotiator）
/// この中身の記録が、この接続で初めてか（覚えた数が上限なら、新しい中身はいつも真）。
pub(crate) fn first_error_level(&mut self, id: &str, level: &str, description: Option<&str>) -> bool;
```

どちらも中の 1 つの関数で書き、欄と文をそろえる。

| 項目 | 値 |
|---|---|
| target・event | `areka-shiori-host`・`shiori_reply_with_error_level` |
| 段 | `first_error_level` が真なら WARN、偽なら DEBUG |
| `method` | `"GET"`・`"NOTIFY"`（`Method` を `match` で写す。kanade の記録の `method` と同じ綴り） |
| `id` | `req.id` |
| `status` | 応答の状態 |
| `error_level` | Debug で書く |
| `error_description` | 在るときだけ Debug で書く（`Option` を `tracing::field::debug` で写す。先例は `crates/areka/src/menu/trigger.rs`） |
| 文 | 「SHIORI の応答に ErrorLevel が付いている」 |

- **値を使う応答**: 出す条件は「`error_level` が在り、`keeps_value` が真」だけである。判定より前に呼んでも、`Err` になる応答では出ない。呼ぶ所は 2 つで、`parse_for` の `note_response` の後と、`read_notify_status` の成功の腕である。
- **ふつうの NOTIFY**: `notify_with_headers` は受けた応答を `warn_notify_error_level` へ渡し、いつも `Ok(())` を返す。関数は `parse_by_version` で読み、`error_level` が在れば、状態と `Value` によらず記録する。`parse_for` と `note_response` は呼ばない。読めない応答と、`ErrorLevel` の無い 400・500 では、今と同じく何も書かない。
- 1 つの応答は、上の 3 つの道のどれか 1 つだけを 1 度通る。`Err` の応答は今までどおり kanade が記録し、同じ応答に両方の記録は出ない。
- `read_notify_status` の `negotiator` は `&mut` に変える。覚える集まりに足すだけで、文字コードは採らない。
- 長さの上限は置かない。今のエラー応答の記録と同じである。

**記録の量**（2026-12-23 にコードで確かめた）

| 出口 | 今の決まり |
|---|---|
| ログのファイル | 1 日 1 ファイル・既定で 7 日残す。**大きさの上限も、同じ中身を間引く仕組みも無い**（`areka-session` の `log_file.rs`） |
| `get_log` の履歴 | WARN 以上は種別 error に入り、1 種別 1,000 件・2 MiB まで。超えると古い物から捨てる（`log_history.rs` の `PER_KIND_CAP`）。DEBUG は残さない |
| 標準出力 | 絞り込みは既定で `info` |

`OnSecondChange` は、会話していない間は GET、会話中は NOTIFY で毎秒届く。毎回 WARN を書くと、履歴は約 17 分で一杯になり、ほかのエラーを押し出す。ファイルは 1 行 300 バイトとして 1 日に約 26 MB 増える（見積もり）。そこで、同じ中身は 2 度目から DEBUG に下げる。DEBUG は既定ではどの出口にも出ない。

- 「同じ中身」は、ID・`ErrorLevel`・`ErrorDescription` の 3 つが全部同じことを指す。GET と NOTIFY の違いと状態の番号は見ない。
- 覚える数の上限は 64（`WARNED_LIMIT` と同じ値）。警告済みの文字コードの集まりとは別に持つ。**上限に達した後の新しい中身は WARN のままにする。** 今の `first_time` は上限の後を DEBUG に下げるので、そのまま使うと初めの 1 行が消える。
- 時刻や乱数を説明に含むエラーは、毎回違う中身になるので下がらない。
- 値を使わないエラー応答の記録（kanade の `shiori_error_response`）は変えない。GET の 204 に毎秒 `ErrorLevel` が付くゴーストでは、今と同じく毎秒 1 行出る。

### 説明の直し

コードの説明に spec の名前・要件の番号を書かない。

| 所 | 今の文 | 直す中身 |
|---|---|---|
| `client.rs` 冒頭の「責務」 | 「200 は `Some(Value)`／204 は `None`／400・500・`ErrorLevel` は `Err(RequestError::Shiori)` を返す」 | `ErrorLevel` は、204 を除く 200 番台に値が在れば `Err` にせず、値を返して警告を 1 行書く |
| 同「失敗経路のログ規律」 | 「SHIORI エラー応答（400/500/ErrorLevel）も panic せず」 | 「400・500 と、値を使わない `ErrorLevel` つき」 |
| `client.rs` 冒頭の `notify` の項と `Shiori3Client` の説明 | 「返却 response（例 204）を破棄して」「同期往復・応答破棄」 | `ErrorLevel` だけを読んで記録し、ほかは捨てる |
| `charset.rs` の `CharsetNegotiator` | 「交渉状態と採用規則」 | `ErrorLevel` の記録で、同じ中身を覚える集まりも持つことを足す。交渉には使わない |
| `areka-ghost/src/shiori_wiring.rs` の `OnInitialize` の説明 | 「`notify` が破棄するだけで」 | 「`notify` が `ErrorLevel` を記録に残すだけで」 |
| `get` | 「400 / 500 / `ErrorLevel` あり → `Err(…)`」と `# Errors` の「SHIORI エラー応答（400/500/ErrorLevel）」 | 同上 |
| `notify_reading_status_with_headers` | 「400 番台・500 番台・`ErrorLevel` つきの応答は」 | GET なら値を使う応答は成功にする。前の行の「`ErrorLevel` の扱いは GET と同じ」は、直した後は正しいので残す |
| `notify`・`notify_with_headers` | 「応答破棄」「bytes を受け取って**破棄**するだけでよい（解析も surface もしない）」「返却 response（例 204）は破棄する」 | `ErrorLevel` だけを読んで記録し、ほかは捨てる。成否と文字コードには使わない |
| `parse_for` | 記録の説明に無い | `ErrorLevel` つきで値を使う応答に警告を 1 行書く |
| `read_notify_status` | 「400 番台・500 番台・`ErrorLevel` つきを状態の番号つきのエラーにし」 | 値を使う応答は成功にし、警告を 1 行書く |
| `map_get_result` | 「`status == 400 \|\| status == 500 \|\| error_level.is_some()` なら」「200 でも `ErrorLevel` 付きならエラーとして扱うため」 | 新しい条件と、204 より先に見る理由 |
| `shiori3.rs` の `ParsedResponse` | 「その意味論的判断（400/500/`ErrorLevel` → エラー）は」 | 「どの応答をエラーとするかの判断は」。条件を写さない |
| `error.rs` の `ShioriError` | 「SHIORI エラーステータス（400 / 500・`ErrorLevel` / `ErrorDescription` 付き）」 | 「エラーとして扱う応答」 |
| `error.rs` の `Status` | 「SHIORI が非成功ステータスを返した（400 / 500）。」 | 200 で値の無い `ErrorLevel` つきもここへ来ることを足す |
| `kanade/msg.rs` の `ShioriFailure::Status` | 「（400・500・`ErrorLevel` つき）」 | 「（400・500 と、値を使わない `ErrorLevel` つきなど）」 |
| `kanade/other_ghost.rs` の `OtherGhostOutcome::Declined` | 「NOTIFY: 400 番台・500 番台。」 | 「NOTIFY: 400 番台・500 番台と、値を使わない `ErrorLevel` つき。」 |
| `kanade/shiori/real.rs` 146 行 | 「（400・500・`ErrorLevel` つきを `Err` にする）」 | 「（400・500 番台と、値を使わない `ErrorLevel` つきを `Err` にする）」 |

### Documents

COMPAT は台帳と別に直してよい。台帳の側は、`briefing-shiori.md` の群 12 → 台帳の頭の注記（節の全体を貼り直す）→ 台帳の行 → 道具、の順に直す。

**COMPAT 327 行**。2 つ目の欄の「エラー応答は返事なし（204）と同じ扱いにして」の前後を次のように改め、残りの文は保つ。

> **しない**。エラー応答とするのは、400・500 と、`ErrorLevel` の付いた応答のうち値を使わないもの（`Value` が無い・状態が 204・状態が 200 番台でない）である。……（今の文）……
> **`Value` の在る 200 番台（204 を除く）の応答は、`ErrorLevel` が付いていても値を使う**。レベルは問わず、空の `Value` も在るとして扱う。記録を 1 件残す（初めての中身は `warn!`、同じ接続での 2 度目からは `debug!`・target `areka-shiori-host`・`event="shiori_reply_with_error_level"`）。他のゴーストから届いた NOTIFY は、`ErrorLevel` については同じ条件で成否を決め、ほかに 400〜599 番も断られたとする。定義点＝`crates/areka-shiori-client/src/client.rs` の `keeps_value`。
> **正典との違い**: 正典は `ErrorLevel` を「ユーザーになにかしらのエラーが起きたことが通知される」とするが、areka は画面に出さず記録だけに残す（開発者の決め 2026-12-23「SHIORI の辞書のエラーは、画面には出さず記録だけに残す」）。理由は、失敗をゴーストの台詞で伝える方針であることと、見て直せるのが主に辞書の作者で、記録で確かめられることである。

根拠の欄に足す文: 正典は 200 を「成功、返り値(Value)あり。」とし、台詞を捨てるとは書いていない。YAYA と里々は値と一緒に `ErrorLevel` を返す。SSP で測った結果と版（最初のタスクの結果を写す）。判定のテストの名前も足す。1 つ目の欄の「`ErrorLevel` 付き」は「値を使わない `ErrorLevel` 付き」に、担当の欄には本 spec を足す。

**COMPAT 289 行**（片道のイベントの応答の `Charset`）。採用しない決めは変えない。「従来どおり破棄し」を「`ErrorLevel` だけを読んで記録に残し、ほかは破棄し」に、根拠の「『読まずに捨てる』と決めてある（完了仕様 `areka-P0-host32-request` 要件 4.8）」を「成否にも文字コードにも使わないと決めてある（同要件 4.8 のうち、`ErrorLevel` を記録に残す点だけを本 spec が改めた）」に直す。327 行にも「ふつうの NOTIFY の応答に付いた `ErrorLevel` も同じ記録に残す」と足す。完了した spec の文書は直さない。

**COMPAT 399 行**（`OnTranslate`）。「エラー応答（400・500 等）」に「何をエラー応答とするかは『SHIORI のエラー応答』の行と同じ。`Value` の在る 200 番台（204 を除く）は、`ErrorLevel` が付いていても訳を採る」を足す。

**`query_shiori` の説明**（`doc/ssp-mcp/areka-tools.md` 627 行）。答えの文と形は変えない。値を使う応答は台本が再生されるので `OK:` で正しく、エラーは記録だけに残す（決め 9）。627 行の項を次に替える。

> - エラー応答とは、状態が 400 か 500 の応答と、`ErrorLevel` の付いた応答のうち値を使わないもの（`Value` が無い・状態が 204・状態が 200 番台でない）である。データの行は付くが、台本が入っていても再生されず、`Script: ` の行も付かない。
> - `Value` の在る 200 番台（204 を除く）の応答は、`ErrorLevel` が付いていても `OK:` で答え、台本を再生する。答えには `ErrorLevel` が付いていたことも、`ErrorLevel` と `ErrorDescription` の中身も入らない。`get_log` で `shiori_reply_with_error_level` を探す。同じ中身の 2 度目からは DEBUG になり、`get_log` に出ない。

**台帳の共通の文**（群 12 の写し 2 か所と 4 行）

```
壊れ方: 該当なし。areka はステータスコードと Value・ErrorLevel・ErrorDescription を読み取って
使っている。
値を使う条件: ErrorLevel が付いていても、204 を除く 200 番台で Value が在れば値を使う（空の Value も
在るとして扱い、レベルは問わない）。
ログ: 値を使うときと、ふつうの NOTIFY の応答に ErrorLevel が在るときは shiori_reply_with_error_level を
1 行残す（初めての中身は warn、同じ接続での 2 度目からは debug）。400・500（他のゴーストからの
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

ほかの 2 行も、NOTIFY の応答を読まないと書いた文だけを直す（状態と担当は変えない）。

- 応答の `Charset` の行: 「片道のイベント（NOTIFY）の応答は、ErrorLevel を記録に残すほかは使わないので、採用の根拠に用いない」
- 応答の `SecurityLevel` の行: 「NOTIFY の応答の SecurityLevel は今どおり使わない」

そのほかの決まり:

- 4 行の `owner` は変えない。
- `degraded` の行に正典 URL の証拠は要らないが、`shiori3.rs` の URL の行は残す。在っても検査は通る。

**`briefing-shiori.md` のほかの所**

| 所 | 直し |
|---|---|
| 群 12 の「状態」（497 行） | `ErrorLevel` は `degraded`、ほかの 3 件は `implemented` |
| 群 12 の「判断の根拠の場所」 | `read_header_fields`・`keeps_value`・`read_notify_status` を足す |
| 群 12 の「優先度」 | 「`A18`（調査時点は `""`）」。台帳の 4 行に合わせる |
| 群 12 の本文（1369 行から） | 「失うものは無い」を、画面の知らせが無いこと（決めと日付つき）に直す。「相手が失敗を返したときは黙って捨てず」に、値を使う条件を足す |
| 対応の表（1464 行） | `implemented` 3・`degraded` 1。群の件数 4 と、部ごとの合計は変わらない |
| 冒頭の件数（8・12・28・29・58 行） | 数は変えず、28 行の表の直後に「この表と本文の件数は調査時点（2026-09-06）のもの。今の件数は `report/shiori.md` を見る」と 1 文足す |

冒頭の `implemented` 21 は調査時点の数で、台帳は今 125 である。ほかの spec も直してこなかったので、1 だけ引くと、どの時点とも合わない数になる。

**道具**（この順）

1. `cargo run -p ukadoc-survey -- report` — `report/shiori.md` が変わる（実装済み 125 → 124・縮退 2 → 3。`spec_shiori3` は 14 → 13・1 → 2）。ほかの 3 本は変わらない。
2. `cargo run -p ukadoc-survey -- report-summary` — `report/summary.md` が変わる（489 → 488・24 → 25）。
3. `cargo run -p ukadoc-survey -- check`
4. `cargo test -p ukadoc-survey`

数は 2026-12-31 のもので、ほかの spec が先に着地すれば変わる。`install-package-type` も同じ報告を作り直すので、後から着地する側が `main` を取り込んだ後に道具で作り直す。`ledger-init` は走らせない。群 12 の写しは検査が見ないので、`#` を外した台帳の注記と `briefing-shiori.md` を行単位で比べて一致を確かめる。

## Requirements Traceability

| Requirement | Summary | Components | 確かめ |
|-------------|---------|------------|--------|
| 1.1, 1.2, 1.3, 1.4 | レベルを問わず、200 番台の値を使う | KeepRule | 新 1・逆 1・逆 2・測定 |
| 1.5 | `SecurityLevel` は今の規則 | KeepRule | 新 1、`external_reply_level_reaches_the_outcome` |
| 1.6, 1.7, 1.8 | 起動・終了・翻訳・外からのイベント | KeepRule | 下の「kanade の今のテスト」 |
| 1.9 | SHIORI4 も同じ | KeepRule | 新 1 |
| 2.1, 2.2 | リソースの値と既定の値 | KeepRule | 新 1、`caption_value_is_returned_verbatim`・`prefetch_maps_outcomes_to_resource_outcome` |
| 3.1, 3.2, 3.3, 3.4, 3.5 | 記録 1 行 | ErrorLevelRecord | 新 2・新 3 |
| 3.6 | ふつうの NOTIFY の記録 | ErrorLevelRecord | 新 5 |
| 3.7, 3.8 | 同じ中身の段と上限 | ErrorLevelRecord | 新 6 |
| 4.1, 4.2, 4.3 | ほかのエラー応答は変えない | KeepRule | 新 1、`actor_error_response_tests.rs` |
| 4.4 | 回数で終わらせない | KeepRule | 覚える集まりは記録の段を選ぶだけで、成否の判定には使わない。回数で終わらせる所は足さない |
| 4.5, 4.6 | NOTIFY の成否 | KeepRule, ErrorLevelRecord | 新 3・新 5、`the_plain_notify_never_judges_by_the_reply_and_the_status_reading_one_never_adopts` |
| 4.7 | 2.x は読まない | KeepRule | 新 4 |
| 5.1, 5.2, 5.3, 5.4 | 決定論テスト | ErrorLevelTests | 新 1〜6・逆 1・逆 2 |
| 6.1, 6.2, 6.3, 6.4, 6.5 | 文書 | Documents | 道具と、写しの行単位の比較 |

## Error Handling

新しいエラーの型は無い。値を使わない応答は、今までどおり `ShioriError::Status` で kanade へ渡り、致命の失敗にならない。

## Testing Strategy

### 新しいテスト（`client_error_level_tests.rs`）

応答はバイト列から作り、`ParsedResponse` を直に組まない。`ghost-communicate` が欄を足しても直さずに済む。期待値は状態ごとに表へ直に書き、`keeps_value` を呼んで求めない。`client_tests.rs` の補助の関数は非公開なので、`client_shiori2_tests.rs` と同じく自分の分を書く。Debug で書いた欄は `field_str` で取れないので、`field` で比べる。同じ中身の 2 度目は段が下がるので、6 のほかは組ごとに新しい `CharsetNegotiator` を使う。

1. **GET の表**: 状態（200・201・299・204・300・311・403・501・400・500）× `Value`（なし・空・あり）× `ErrorLevel`（なし・正典の 5 つ・空・知らない語・バイト値 1 の並び）を、3.0 と SHIORI4 の両方で `parse_for` と `map_get_reply` に通す。`SecurityLevel` の付いた 1 組も見る。
2. **GET の記録**: 値を使う応答で 1 行だけ出て、段・target・`method`・`id`・`status`・`error_level`・`error_description` が合う。`ErrorDescription` が無ければその欄も無い。CR とバイト値 1 を含む値でも、欄に生の制御文字が無い。1 の表のほかの応答では 0 行である。
3. **NOTIFY の表と記録**: 真理値表の NOTIFY の列を `read_notify_status` で確かめる。値を使う応答では記録が 1 行、ほかは 0 行である。
4. **2.x**: `Sentence` と `ErrorLevel` の在る 200 で値が返り、記録が 0 行である。
5. **ふつうの NOTIFY**: `warn_notify_error_level` に、200・204・400・500 × `Value` あり・なし × `ErrorLevel` あり・なしと、読めない応答を渡す。`ErrorLevel` が在れば 1 行、ほかは 0 行である。`Charset` の付いた応答を渡しても、交渉の状態は変わらない。
6. **段と上限**: 同じ中身を 2 回流すと、WARN 1 行の後に DEBUG 1 行になる。ID・レベル・説明のどれかが違えば WARN になる。GET の後に同じ中身の NOTIFY を流すと DEBUG になる。64 種類を覚えた後の新しい中身は、何度流しても WARN になる。新しい `CharsetNegotiator` では WARN から始まる。

### 今のテスト

- **逆にする 1 件目（逆 1）**: `client_tests.rs` の `map_get_result_200_with_error_level_is_error`。名前を `map_get_result_200_with_value_and_error_level_is_some` に変え、値が返ることを確かめる。直前の説明と固定値 `"ignored"` も直す。
- **逆にする 2 件目（逆 2）**: 同じファイルの `carried_reply_keeps_the_status_and_headers_beside_the_get_judgment`。200・`ErrorLevel`・`Value` の行の期待を、エラーから値の返る `Some(Some("hi"))` に変える。`Value` の無い行はエラーのまま残す。
- **直す 1 件**: `the_plain_notify_never_reads_status_and_the_new_one_never_adopts` は、本文に `let _discarded` が在ることを見る。代わりに `warn_notify_error_level(` が在ることを見る。`read_notify_status` を呼ばないことの確かめは残す。名前と説明も「成否に使わない」に合わせる。
- **そのまま通る**: `the_one_way_event_body_contains_no_adoption_path`（`parse_for`・`note_response`・`parse_response` が本文に無いこと）。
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

`cargo test -p areka-shiori-client -p areka-kanade -p areka-ghost -p ukadoc-survey` を Windows で走らせる。この文書を作った環境は Linux で、`areka-shiori-client` と `areka-kanade` は組み立てもテストもしていない。

## ほかの spec との順

`mcp-shiori-query` は着地した（2026-12-27）。ほかは `main` に文書だけが在る（2026-12-31）。

| spec | 本 spec が先に着地 | 相手が先に着地 |
|---|---|---|
| `shiori-capability-notify` | 相手のコードは変わらない。相手の要件の決め 4 の「状態が 200 でも台詞を捨てて返事なしとして扱う」と、設計の「応答を読まずに捨てる」は古くなるので直す | 本 spec は見出しも `ParsedResponse` の欄も足さないので、相手の突き合わせのテストに当たらない。`shiori3.rs` の説明に `eq_ignore_ascii_case(` と書かない（個数を数える検査が在る）。報告 2 本は作り直す |
| `ondestroy-on-exit` | 相手は `read_notify_status` をそのまま使う。`OnDestroy` の返事に値と `ErrorLevel` が在れば、`shiori_error_response` の代わりに本 spec の警告が 1 行出る。相手の設計の「`ErrorLevel` つきの返事は `shiori_error_response`」は、値を使わない応答だけの話に直す。要件の「NOTIFY への返事の状態を読まない」は、`ErrorLevel` だけは記録のために読むと直す | `OnDestroy` は `read_notify_status` を通るので、ふつうの NOTIFY の記録とは重ならない。`other_ghost_notify_unreadable` の改名を保つ。新しい記録の文は他のゴーストに限らない言い方なので、直さず使える |
| `mcp-shiori-query` | （相手が先に着地した） | `exchange_get` は `parse_for` を通るので、記録は `parse_for` に足すだけで `query_shiori` でも出る。本 spec で直すのは、逆 2 のテストと `doc/ssp-mcp/areka-tools.md`（下の「`query_shiori` の説明」）である。完了した相手の文書は直さない |
| `makoto-dll-host` | 相手は本 spec の着地を待つ。相手は自分の `CharsetNegotiator` を持ち、`note_response` を使う。本 spec は採用の決まりを変えないので、相手の設計は変わらない | （この順にはならない） |
| `ghost-communicate` | 相手は `parse_for` に上限の警告を並べて足す。設計の「値ごと `Err` になるので、宛先も届かない」は、値を使わない応答だけの話に直す | `keeps_value` は足された欄を見ない。上限の警告とは event の名前が違い、1 つの応答に両方出てもよい |

**誰が直すか**: 後から着地する側が直す。本 spec が先なら、相手は実装を始めるときの `/kiro-validate-design` で上の表のとおり直す。相手が先なら、本 spec の実装でコード・テスト・`doc/` の説明を直す。完了した spec の文書（`completed/` に在る物）は直さない。

## タスクの見込み

大きなタスクは 5 つ、細目を入れて 9〜11 件の見込みである。分け方は `tasks.md` に従う。

## Open Questions / Risks

- **SSP との違い**: 会話中のふつうのイベントに空の `Value` を返すと、SSP では `ErrorLevel` の有無によらず今の台詞が続く（`OnMouseDoubleClick` で測った）。areka では、`ErrorLevel` が無ければ今の台詞と入れ替わる。要件 1.4 を実装すると、`ErrorLevel` が付いていても入れ替わるようになる（どちらも実機で確かめた。`research.md` の 19 章）。台本の `\![raise]` で起こしたイベントでは、areka も今の台詞を続けるので違わない（`research.md` の 17 章）。空の `Value` で台詞を入れ替える決まりは `ErrorLevel` と関係なく在るので、この spec では直さない。
- **危険**: `error` や `critical` でも台詞が出るので、作者が画面でエラーに気付く機会は増えない。記録で見る（決め 9）。
- **危険**: 2 度目からの記録は既定では見えないので、エラーが続いている回数は分からない。`RUST_LOG` で `areka-shiori-host=debug` にすれば見える。
