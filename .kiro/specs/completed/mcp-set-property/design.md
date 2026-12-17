# 設計: mcp-set-property

## Overview

**Purpose**: areka の MCP に、SSP に無い 2 本目の独自のツール `set_property` を足す。開発者と AI は、設定画面ができるまでのあいだ、areka が覚える値や property の値を名前で書き、`get_property` ですぐ読み返して試せる。

**Users**: MCP を使う AI と開発者（Claude Desktop などから stdio の橋渡し `areka-mcp-bridge` を通す使い方を含む）。

**Impact**: 道具の一覧が 11 本から 12 本になる。共通の引数の検査（`crates/areka-mcp/src/check.rs`）が JSON Schema の `enum` を見るようになる（SSP と同じ 10 本の定義に `enum` は無いので、10 本の答えは変わらない）。本体の `crates/areka/src/mcp/` に、名前で書く仕事を届いた順に 1 本のスレッドで行う「書きの列」が加わる。sylphya の名前で書く口 `Kvs::set` の、本番で最初の使い手になる。

### Goals
- `set_property` を `check_script` と同じ独自のツールの形（表の 1 行・同じ引数の検査・同じ宛先の解決・同じ 10 秒の上限）で足す。
- 書いてよいかの判断を sylphya の鍵の表だけに任せ、結果 4 つ（書けた・断った・書けなかった・控えた）を MCP の答えへ写す。
- 書きの待ち（錠に当たると最大約 1 秒）で UI スレッドを止めず、同じゴーストへの続けての書きを届いた順に行う。
- 答えの文の正本を `doc/ssp-mcp/areka-tools.md` に置き、試験がその表と答えを突き合わせる。

### Non-Goals
- 鍵の表の中身（どの鍵を名前で書けるか・覚えるか）。`crates/areka-sylphya/` は呼ぶだけで直さない。
- 値を消す操作（`Kvs::unset`）。
- `\![set,property]` の受け口と SHIORI の SetProperty（`property-query-channels`）。
- 表示倍率の値の意味（`shell-balloon-scale-setting`）・設定画面。
- 橋渡し（`areka-mcp-bridge`）のコードの変更。

## Boundary Commitments

### This Spec Owns
- `set_property` の定義（名前・説明の英文・引数 4 つ）・型の付いた引数（`Args`・層の列挙 `Layer`）・help の 1 行。
- `tools/list` の 12 本目への登録・接続の指示文の 1 文。
- 共通の引数の検査に足す `enum` の検査（文字列に限らず、値が `enum` の並びのどれかに等しいか）。
- 本体の `set_property` の処理: 宛先の実行系と問い手の取り出し・層の写し・書きの列への積み込み・結果から答えへの写し・ゴーストの替わりの確かめ・記録。
- 書きの列（名前で書く仕事を届いた順に 1 本のスレッドで行う部品）の起こし方・止め方・失敗の扱い。
- 答えの文（書けた・断った〔理由 3 つ〕・書けなかった・控えた）と、その正本の表（`doc/ssp-mcp/areka-tools.md` の `set_property` の節）。
- `.kiro/specs/completed/shell-balloon-scale-setting/brief.md` の手書きの記述の改め。

### Out of Boundary
- 鍵の表（`keytable.rs`）・語彙（`vocab/`）・番人（`guardian.rs`）・名前で書く口（`kvs.rs`）の振る舞い。断りの理由の分け方そのものも sylphya が持つ（本 spec は公開の `rule_of` を引き直して読むだけ）。
- 空の名前・`parse_dotted` で読めない名前の扱い（書くか断るか）。本 spec は名前を手直しせずに渡し、sylphya の結果で答える。`property-query-channels` が「読めない名前は書く前に断る」へ変えても、本 spec のコードは変えない。
- `doc/ssp-mcp/areka-tools.md` の `set_property` の節と本数の行のほか（112 行目付近の受け取り手の数は `property-query-channels` の持ち場）。
- `crates/areka/src/mcp/dump_balloon.rs`（`balloon-text-visual-tree` の持ち場）。
- 橋渡しの控え（`tools.json`）の扱い（今のコードのまま要件 6 を満たす）。
- steering `structure.md` の「11 本」の記述の改め（完了の段の文書の追随で行う）。

### Allowed Dependencies
- `areka-mcp` → `areka-actor`（今のまま）。`areka-mcp` は `areka-sylphya` に依存しない。層は `areka-mcp` の側の列挙 `Layer` で持つ。
- 本体 `areka` → `areka-mcp`・`areka-sylphya`（`Kvs`・`WriteOutcome`・`PersistScope`・`keytable::{rule_of, KEY_TABLE, ByName, Refusal}`）・`areka-ghost`（`ghost_asker_id`）・`areka-session`（`GhostSlot`）。どれも今の依存の中にあり、新しい依存（クレート）は足さない。
- 本体の `mcp/` の既存の部品: `resolved!`・`resolve::{active, NOT_ACTIVE, listed_value}`・`later`・`close`・`get_property::UNAVAILABLE`。

### Revalidation Triggers
- sylphya の `WriteOutcome`・`WriteFailed`・`Refusal` の変種が増減する（本体の写しの `match` が網羅でなくなり、コンパイルで分かる）。
- sylphya の `Kvs::set` が返事を待たない形・UI スレッドで呼んでよい形に変わる（書きの列が要らなくなりうる）。
- `property-query-channels` の鍵の表の改め（運行の命令・正準の語彙の当て方を名前の全体で見る・読めない名前を書く前に断る）。本 spec の試験はその前後のどちらでも分かれ方の変わらない名前だけを本番の道で使う（「試験の方針」）。
- 鍵の表に「名前で書いてよく、覚える値のファイルに住む」行が初めて足される（`shell-balloon-scale-setting` など）。要件 4.5 の起動し直しの試験はその spec が持つ。
- SSP が `set_property` を出す（定義を合わせ直す・本 spec の範囲ではない）。
- 共通の引数の検査（`check.rs`）の `enum` の検査の文。ほかの独自のツールが `enum` を使い始めたら同じ文になる。

## Architecture

### Existing Architecture Analysis
- 道具の一覧は `crates/areka-mcp/src/tools/mod.rs` の `TABLE`（SSP と同じ 10 本）に `OWN_TABLE`（独自のツール）を続けた `rows()` が正本で、登録・help・橋渡しの組み込みの一覧（`all_specs()`）が同じ行から組まれる。`OWN_TABLE` に 1 行足せば、help と橋渡しの組み込みの一覧にも出る。
- 引数の検査は `handler.rs` の写しの中で `check::check_arguments` が行い、誤りは `-32602`。理由の文は `failed to deserialize parameters:` で始めない（rmcp が `isError` の結果へ変える）。
- 本体は UI スレッドの Input の段で `mcp::drain` が要求を汲み、`dispatch` の `match` でツールへ振り分ける。その場で答えられない処理は `later` に「覗く関数」と `ReplyTo` を預け、毎フレーム覗く。`close` は終了の始めに預かりの置き場を外し、預けた `ReplyTo` が落ちて "shutting down" になる。
- 別のスレッドで仕事をする前例は `dump_surface.rs` の `work_elsewhere`（呼び出しごとに 1 本のスレッド）。これでは同じゴーストへの続けての書きの順が崩れうるので、書きには使わない（research.md の「書きのスレッドの形」）。
- `get_property` は UI スレッドで `runtime.sylphya_reader()` とゴースト自身の問い手（`ghost_asker_id(&runtime.mount().shiori.dir)`）から読む。`set_property` は同じ問い手の `Kvs` を作る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Client[MCP client] --> Handler[handler check_arguments]
    Handler --> Bridge[bridge call 10 s limit]
    Bridge --> Inbox[McpInbox]
    Inbox --> Dispatch[mcp dispatch resolved]
    Dispatch --> Handle[set_property handle]
    Handle --> Queue[WriteQueue thread]
    Handle --> Later[later poll]
    Queue --> Kvs[sylphya Kvs set]
    Kvs --> Guardian[sylphya guardian]
    Queue --> Later
    Later --> Answer[answer mapping]
    Answer --> Bridge
```

**Architecture Integration**:
- 選んだ形: 研究の候補 B と C の組み合わせ。書きは 1 本の長生きのスレッド（書きの列）が届いた順に行い、結果は `mpsc` で返して `later` の覗く関数で受け、純粋に近い写しの関数で答えにする。
- 境界: `areka-mcp` は定義・引数・層の名前まで。sylphya の型を知るのは本体の `set_property.rs` だけ。判断は sylphya の `Kvs::set` の中だけ。
- 今の型を保つ所: 表の 1 行・`resolved!`・`later`・`close`・`outcome::{ok, ng}`。
- 新しい部品とその理由: 書きの列（順を保つため・UI スレッドで待たないため）。`check.rs` の `enum` の検査（要件 2.2）。
- steering との合い方: 失敗の道はどれも記録を残す（`logging.md`）・試験は兄弟のファイル・コードに spec の名や要件の番号を書かない。

### Dependency Direction
`areka-mcp::tools::set_property`（定義・`Args`・`Layer`）→ `areka-mcp::tools::mod`（表・`ToolCall`）→ 本体 `mcp::mod`（振り分け・`later`・`close`）→ 本体 `mcp::set_property`（処理・書きの列・写し）→ `areka-sylphya`（`Kvs`・鍵の表）。逆向き（`areka-mcp` から本体・sylphya、sylphya から本体）の参照は作らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| MCP 受け口 | `areka-mcp`（rmcp は今の版のまま） | 定義・引数の検査・`-32602` | 依存の追加なし |
| 本体の処理 | `crates/areka/src/mcp/`（bevy_ecs の World・`std::thread`・`std::sync::mpsc`） | 振り分け・書きの列・答え | 標準ライブラリのスレッドと `mpsc` だけ |
| 値の置き場 | `areka-sylphya`（`Kvs::set`・`keytable`） | 名前で書く・判断・断りの理由の引き直し | 呼ぶだけで直さない |
| 文書 | `doc/ssp-mcp/areka-tools.md` | 答えの文の正本（印で挟んだ表） | 試験が `include_str!` で読む |

## File Structure Plan

### Directory Structure
```
crates/areka-mcp/src/tools/
├── set_property.rs          # 新規: DEFINITION・Layer・Args・parse・SUMMARY_JA
└── set_property_tests.rs    # 新規: 定義の形・説明の英文・parse の既定の層と 4 つの層
crates/areka/src/mcp/
├── set_property.rs          # 新規: handle・書きの列（WriteQueue）・覗く関数・答えの写し・層の写し
└── set_property_tests.rs    # 新規: 写しの表・本物の実行系での書きと読み返し・順・待たないこと・替わり・記録
```

### Modified Files
- `crates/areka-mcp/src/tools/mod.rs` — `pub mod set_property`・`ToolCall::SetProperty(set_property::Args)` と `name` の腕・`OWN_TABLE` を長さ 2 にして 2 行目を足す・`//!` 見出しの「今は `check_script`」を 2 本へ。
- `crates/areka-mcp/src/check.rs` — 型の検査の後に `enum` の検査を足す（`argument <名前> must be one of <値, …>`）。doc コメントの決まりの列挙に 1 項足す。
- `crates/areka-mcp/src/check_tests.rs` — `enum` の検査の試験を足す。
- `crates/areka-mcp/src/handler.rs` — `INSTRUCTIONS` に 4 文目を足す・doc コメントの「3 文」を「4 文」へ。
- `crates/areka-mcp/src/tools/tools_own_tests.rs` — 12 本・名前の並び・重複 0・`all_specs()` に `set_property` が在ること。
- `crates/areka-mcp/src/tools/tools_own_socket_tests.rs` — 一覧 12 本・`set_property` の型の付いた到着・`-32602` の 3 つ（`value` が無い・`layer` が数・`layer` が列挙の外）・指示文 4 文。
- `crates/areka-mcp/src/help_tests.rs` — help の独自のツールの節に `<code>set_property</code>` と日本語の 1 行が出ること。
- 指示文を字のまま見ている試験は `tools_own_socket_tests.rs` の `THREE_SENTENCES` だけ（`server_protocol_tests.rs`・橋渡しの試験は定数 `INSTRUCTIONS` を読むので直さない）。
- `crates/areka/src/mcp/mod.rs` — `mod set_property`・`dispatch` の腕 `ToolCall::SetProperty(args) => resolved!(set_property, args, Omitted::UseActive)`・`close` で書きの列を外す 1 行。
- `crates/areka/src/mcp/get_property.rs` — `UNAVAILABLE` を `pub(super)` にする（同じ文を 2 か所に書かないため。振る舞いは変えない）。
- `doc/ssp-mcp/areka-tools.md` — `set_property` の節（新しい ⑻ として ⑺ の後ろに置く）と本数の行（3 行目・11 行目・13 行目・⑸ の 153 行目と 158 行目・⑹ の本数）。13 行目は同じ行の「必須が無い・型が違う」に「決まった値のどれでもない」を足す。⑸ の表に `set_property` の行を足す。
- `.kiro/specs/completed/shell-balloon-scale-setting/brief.md` — 16 行目（`<root>/sylphya.toml` → 各層の `profile\areka\sylphya.sqlite`）と 24 行目（手で書く → `set_property` で書く・鍵の表の行を変える必要の注）。4 行目の出どころの引用は残す。

## System Flows

```mermaid
sequenceDiagram
    participant C as MCP client
    participant UI as UI thread drain
    participant Q as WriteQueue thread
    participant G as sylphya guardian
    C->>UI: tools call set_property
    UI->>UI: resolve ghost and runtime
    UI->>Q: push job with Kvs layer name value
    UI->>UI: later with poll
    Q->>G: Kvs set
    G-->>Q: WriteOutcome
    Q-->>UI: outcome over mpsc
    UI->>UI: poll checks ghost then maps outcome
    UI-->>C: OK or NG
```

- 覗く関数は毎フレーム、まず起動中のゴーストが積んだ時のゴースト（`ActiveGhost` の等しさ・`dump_surface` と同じ確かめ）かを見て、違えば結果を待たずに `NG:Specified ghost is not active` で答える。同じなら結果の受け口を 1 度覗き、届いていれば写して答える。
- 書きの列は 1 本のスレッドで仕事を 1 件ずつ終えてから次へ進む。番人も届いた順に処理するので、同じゴーストへの続けての書きは届いた順に書かれる（要件 5.5）。別々の要求が同じフレームに汲まれても、`drain` の汲む順＝積む順になる。
- 終了の始めの `close` は預かりの置き場と書きの列を外す。預けた `ReplyTo` が落ちて "shutting down" になり（要件 5.4）、書きの列のスレッドは今の仕事を終えると受け口が閉じて抜ける。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 12 本目に並ぶ | ToolDefinition・ToolTable | `OWN_TABLE`・`rows()` | — |
| 1.2 | 10 本と `check_script` を変えない | ToolTable | `TABLE` に触らない | — |
| 1.3 | 名前の重複 0 | ToolTable | `tools_own_tests.rs` | — |
| 1.4 | 説明の英文 4 点 | ToolDefinition | `DEFINITION.description` | — |
| 1.5 | 引数 4 つ | ToolDefinition | `inputSchema`・`Args` | — |
| 1.6 | 指示文の 1 文 | Instructions | `INSTRUCTIONS` | — |
| 1.7 | help の 1 行 | ToolDefinition | `SUMMARY_JA`（help は `OWN_TABLE` を読む） | — |
| 2.1 | 必須・型の誤りは `-32602` | ArgumentCheck | `check_arguments` | — |
| 2.2 | `layer` の列挙の誤りは `-32602` | ArgumentCheck・ToolDefinition | `enum` の検査 | — |
| 2.3 | 既定は `ghost` | ToolDefinition | `parse`（省略 → `Layer::Ghost`） | — |
| 2.4 | 空の名前は sylphya に任せる | SetPropertyHandler | 名前を手直しせず渡す | 書きの流れ |
| 2.5 | 空の値を書く | SetPropertyHandler | `Kvs::set(層, 名前, "")` | 書きの流れ |
| 2.6 | 省略は起動中の 1 体 | Dispatch | `resolved!(…, Omitted::UseActive)` | — |
| 2.7 | 宛先の誤りの `NG:` | Dispatch | `resolve::resolve` | — |
| 2.8 | 実行系が無い | SetPropertyHandler | `UNAVAILABLE`・warn `mcp_set_property_unavailable` | — |
| 3.1 | 問い手として 1 回渡す | SetPropertyHandler・WriteQueue | `reader.kvs(ghost_asker_id(…))`・仕事 1 件 | 書きの流れ |
| 3.2 | 判断は鍵の表だけ | SetPropertyHandler | MCP の側に名前の条件分けを持たない・`rule_of` は断った後の説明だけ | — |
| 3.3 | 書けた | AnswerMapping | `OK:written to the <layer> layer` | — |
| 3.4 | 断ったと理由 | AnswerMapping | `refusal_of`・理由 3 つの文 | — |
| 3.5 | 書けなかった | AnswerMapping | `NG:failed to write the property`・MCP の側で記録しない | — |
| 3.6 | 控えた | AnswerMapping | `NG:areka is running read-only; nothing was written`・warn `mcp_set_property_withheld` | — |
| 3.7 | 断りの記録は全体で 1 件 | AnswerMapping | sylphya の warn のみ（MCP の側は残さない） | — |
| 3.8 | ちょうど 1 回答える | SetPropertyHandler | `ReplyTo` は 1 度だけ・`later` の組は 1 つ | — |
| 3.9 | 答えの文の正本は文書 | AnswerMapping・Docs | 印 `set-property-answers` の表 | — |
| 4.1 | 書いてすぐ読み返せる | SetPropertyHandler | 番人が書いた後に返事する | 書きの流れ |
| 4.2 | 3 つの層は宛先の問い手だけ | SetPropertyHandler | ゴースト自身の問い手の `Kvs` | — |
| 4.3 | `app` はどのゴーストからも | SetPropertyHandler | `PersistScope::App` | — |
| 4.4 | 上の層が勝つ・答えは書いた層 | AnswerMapping | 答えは `Layer::as_str()` | — |
| 4.5 | 覚える鍵は起動し直しても | — | sylphya の住み場所のまま（今の表に該当なし） | — |
| 4.6 | 揮発の寿命 | — | sylphya の住み場所のまま・文書に書く | — |
| 5.1 | 待ちのあいだ止めない | WriteQueue・SetPropertyHandler | UI スレッドで `Kvs::set` を呼ばない | 書きの流れ |
| 5.2 | 返事の後の最初の機会に答える | SetPropertyHandler | 覗く関数（毎フレーム） | 書きの流れ |
| 5.3 | 10 秒 | 既存の橋 | `bridge::call`・`REPLY_WAIT` | — |
| 5.4 | 終了の途中 | Dispatch・WriteQueue | `close` が置き場と書きの列を外す | 書きの流れ |
| 5.5 | 届いた順に書く | WriteQueue | 1 本のスレッド・FIFO | 書きの流れ |
| 5.6 | 替わっていたら `NOT_ACTIVE` | SetPropertyHandler | 覗くたびに `resolve::active` と比べる | 書きの流れ |
| 6.1 | 受け取った一覧で控えを置き換える | 既存の橋渡し | `service.rs` のまま | — |
| 6.2 | 組み込みの一覧に含める | ToolTable | `all_specs()` | — |
| 6.3 | 古い控えは次の受け取りで置き換え | 既存の橋渡し | `service.rs` のまま | — |
| 7.1 | 文書の節 | Docs | `areka-tools.md` ⑻ | — |
| 7.2 | 本数の行 | Docs | 3・11・13・153・158 行目と ⑹ | — |
| 7.3 | brief の手順の改め | Docs | brief 24 行目 | — |
| 7.4 | brief の置き場の改め | Docs | brief 16 行目 | — |
| 8.1 | 一覧の試験 | Tests | `tools_own_tests.rs`・`tools_own_socket_tests.rs` | — |
| 8.2 | 誤りで何も書かない試験 | Tests | socket の `-32602`・本体の宛先の誤り | — |
| 8.3 | 結果 4 つの試験 | Tests | 写しの試験（全変種）＋本番の道（書けた・断った 2 種・書けなかった） | — |
| 8.4 | 読み返し・重ね・見え方の試験 | Tests | 本物の実行系の試験 | — |
| 8.5 | 待たないこと・順・替わりの試験 | Tests | 書きの列を塞ぐ仕事を先に積む試験 | 書きの流れ |
| 8.6 | 実 emo2 の確かめ | Tests | 実機の記録 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| ToolDefinition（`tools/set_property.rs`） | areka-mcp | 定義・引数・層の名前 | 1.4, 1.5, 1.7, 2.2, 2.3 | ToolTable (P0) | Service |
| ToolTable（`tools/mod.rs`） | areka-mcp | 12 本目の登録・`ToolCall` | 1.1, 1.2, 1.3, 6.2 | — | Service |
| ArgumentCheck（`check.rs`） | areka-mcp | `enum` の検査 | 2.1, 2.2 | handler (P0) | Service |
| Instructions（`handler.rs`） | areka-mcp | 指示文の 4 文目 | 1.6 | — | — |
| Dispatch（`mcp/mod.rs`） | 本体 | 振り分け・`close` | 2.6, 2.7, 5.4 | resolve (P0) | — |
| SetPropertyHandler（`mcp/set_property.rs`） | 本体 | 実行系・問い手・積み込み・覗く関数 | 2.4, 2.5, 2.8, 3.1, 3.2, 3.8, 4.1–4.3, 5.1, 5.2, 5.6 | sylphya Kvs (P0)・WriteQueue (P0) | Service, State |
| WriteQueue（`mcp/set_property.rs`） | 本体 | 届いた順に 1 本のスレッドで書く | 3.1, 5.1, 5.4, 5.5 | std::thread (P0) | Batch |
| AnswerMapping（`mcp/set_property.rs`） | 本体 | 結果 → 答えの文・記録 | 3.3–3.7, 3.9, 4.4 | keytable (P1) | Service |
| Docs（`areka-tools.md`・brief） | 文書 | 約束の正本 | 3.9, 4.5, 4.6, 7.1–7.4 | — | — |

### areka-mcp

#### ToolDefinition（`crates/areka-mcp/src/tools/set_property.rs`）

| Field | Detail |
|-------|--------|
| Intent | `set_property` の定義の文字列・型の付いた引数・層の列挙・詰め替え・help の 1 行 |
| Requirements | 1.4, 1.5, 1.7, 2.2, 2.3 |

**Responsibilities & Constraints**
- `DEFINITION` は `check_script` と同じ形の JSON。`property_name`・`ghost_name` の説明は `get_property` と同じ文（`Property name`・`Optional: target ghost name or full path of its root folder`）。
- `layer` は `{"type": "string", "enum": ["app", "ghost", "shell", "balloon"], "description": "Optional: layer to write to; ghost when omitted"}`。`required` は `["property_name", "value"]`。
- 説明の英文（文案）: `areka's own tool (SSP does not have it). Writes a property value by name, the counterpart of get_property. areka decides which names can be written; a name it does not allow is answered with an error and nothing is written. Read the written value back with get_property.` 要件 1.4 の 4 点（独自のツール・名前で書く・書けるかは areka が決め書けない名前は誤り・`get_property` で読み返せる）を含む。
- `SUMMARY_JA`（文案）: `名前を指定して値を書く（書いてよい名前は areka が決める・書いた値は get_property で読み返せる）`。`<`・`>`・`&` を書かない。

**Contracts**: Service [x]

##### Service Interface
```rust
pub(super) const DEFINITION: &str;
pub(super) const SUMMARY_JA: &str;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer { App, Ghost, Shell, Balloon }

impl Layer {
    /// 定義の `enum` と答えの文に載せる名前（"app"・"ghost"・"shell"・"balloon"）。
    pub fn as_str(self) -> &'static str;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub property_name: String,
    pub value: String,
    pub layer: Layer,
    pub ghost_name: Option<String>,
}

pub(super) fn parse(args: &Map<String, Value>) -> ToolCall; // ToolCall::SetProperty(Args)
```
- Preconditions: `parse` は `check_arguments` を通った後にだけ呼ばれる（`layer` は省略・`null`・4 つの名前のどれか）。
- Postconditions: `layer` の省略と `null` は `Layer::Ghost`。名前と値は手直ししない（空の文字列もそのまま）。
- Invariants: `Layer::as_str` の 4 つの名前と `DEFINITION` の `enum` の並びは同じ（試験で固定）。検査の後に読めない値が来たら、ほかの読み方と同じく panic せず既定（`Ghost`）に倒す。

#### ToolTable（`crates/areka-mcp/src/tools/mod.rs`）
- `OWN_TABLE: [(&str, Parse, &str); 2]` の 2 行目に `(set_property::DEFINITION, set_property::parse, set_property::SUMMARY_JA)`。`TABLE` には触らない（1.2）。
- `ToolCall::SetProperty(set_property::Args)` と `name()` の腕 `"set_property"`。本体の `dispatch` の網羅の `match` が足し忘れをコンパイルで知らせる。
- help（`help.rs`）と橋渡しの組み込みの一覧（`all_specs()`）は同じ行から組まれるので、コードは直さない（1.7・6.2）。

#### ArgumentCheck（`crates/areka-mcp/src/check.rs`）

| Field | Detail |
|-------|--------|
| Intent | 欄の `enum` に照らして値を確かめる |
| Requirements | 2.1, 2.2 |

**Responsibilities & Constraints**
- 調べる順: 必須（今のまま）→ 各欄の型（今のまま）→ 同じ欄の `items.type`（今のまま）→ 同じ欄の `enum`（足す）。`null` と `properties` に無い欄は今のまま調べない。
- `enum` が配列のとき、値がその要素のどれとも JSON の値として等しくなければ `argument <名前> must be one of <要素, …>`。要素の表し方は、文字列は引用符なしの中身、ほかは JSON の綴り、区切りは `, `（例: `argument layer must be one of app, ghost, shell, balloon`）。
- 理由の文は `argument ` で始まり、`failed to deserialize parameters:` で始まらない（rmcp の決まりとの両立）。
- SSP と同じ 10 本と `check_script` の定義に `enum` は無い（試験で固定）ので、11 本の答えは変わらない。

**Contracts**: Service [x]

##### Service Interface
```rust
pub(crate) fn check_arguments(
    schema: &Map<String, Value>,
    args: &Map<String, Value>,
) -> Result<(), String>; // 署名は変えない
```

#### Instructions（`crates/areka-mcp/src/handler.rs`）
- `INSTRUCTIONS` の後ろに 1 文足す（文案）: `set_property is another areka-only tool that SSP does not have: it writes a property value by name; areka decides which names can be written, and get_property reads the value back.` 今の 3 文は字のまま保つ（1.6）。橋渡しは定数を読むだけなので直さない。

### 本体（`crates/areka/src/mcp/`）

#### SetPropertyHandler（`set_property.rs` の `handle` と覗く関数）

| Field | Detail |
|-------|--------|
| Intent | 宛先の実行系から問い手の `Kvs` を作って書きの列へ積み、結果を `later` で受けて 1 回答える |
| Requirements | 2.4, 2.5, 2.8, 3.1, 3.2, 3.8, 4.1, 4.2, 4.3, 5.1, 5.2, 5.6 |

**Responsibilities & Constraints**
- UI スレッドでするのは、置き場（`GhostSlot`）の実行系の取り出し・問い手 `ghost_asker_id(&runtime.mount().shiori.dir)` の `Kvs` の取り出し（`runtime.sylphya_reader().kvs(asker)`・複製するだけで待たない）・`Layer` → `PersistScope` の写し・書きの列への積み込み・`later` への預けまで。`Kvs::set` は UI スレッドで呼ばない（5.1）。
- 実行系が無いとき: `warn!(event = "mcp_set_property_unavailable", ghost, property_name, …)` を 1 件残し、`get_property` と同じ `UNAVAILABLE` で `NG:` と答え、積まない（2.8）。
- 名前と値は手直しせずに仕事へ渡す（3.1・2.4・2.5）。MCP の側に名前を条件に分ける所を持たない（3.2）。
- 覗く関数（毎フレーム）:
  1. `resolve::active(world)` が積んだ時の `ActiveGhost` と等しくなければ、`debug!` を 1 件残して `NG:Specified ghost is not active` で答える（5.6）。結果は待たない。
  2. 結果の受け口を `try_recv` で 1 度覗く。まだなら `None`（次のフレームにもう 1 度）。届いていれば AnswerMapping で写して答える（5.2）。
  3. 送り手が答えずに消えていたら（書きの仕事が panic した）`error!` を 1 件残して `NG:failed to write the property` で答える。
- 答えはどの道でも `ReplyTo` を通して 1 度だけ（3.8）。10 秒の上限は橋（`bridge::call`）がそのまま持つ（5.3）。

**Dependencies**
- Inbound: Dispatch — `resolved!` が宛先を解いた後に呼ぶ（P0）
- Outbound: WriteQueue — 仕事を積む（P0）。`later` — 覗く関数を預ける（P0）
- External: `areka-sylphya` の `SylphyaReader::kvs`・`Kvs`（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo);
```
- Preconditions: `ghost` は `resolved!` が解いた起動中のゴースト。
- Postconditions: 返る前に答えたか、`later` に組を 1 つ預けたかのどちらか 1 つ。積んだ仕事は 1 件だけ。
- Invariants: UI スレッドで番人の返事を待たない。

##### State Management
- 状態: 預けた組ごとに（積んだ時の `ActiveGhost`・`Layer`・名前・結果の受け口 `mpsc::Receiver<WriteOutcome>`）。World には書きの列だけを置く。
- 並び: 書きの列が FIFO。覗く順は `later` の預けた順。

#### WriteQueue（`set_property.rs` の書きの列）

| Field | Detail |
|-------|--------|
| Intent | 名前で書く仕事を届いた順に、UI スレッドの外の 1 本のスレッドで 1 件ずつ行う |
| Requirements | 3.1, 5.1, 5.4, 5.5 |

**Responsibilities & Constraints**
- 前例は `crates/areka/src/roots/edit.rs` の `queue_change_log`（遅れて起こす 1 本の FIFO のスレッド・1 件ごとの `catch_unwind`・送れなければ起こし直す・1 件ごとに `areka_actor::CarriedLog::here()` を持たせスレッドの中で `enter()`）。本 spec はこの型に倣い、置き場だけを静的な `Mutex` でなく World の NonSend にする（`close` で外すため）。
- World の NonSend `WriteQueue(mpsc::Sender<(CarriedLog, Job)>)`。最初の `set_property` が積むときに起こす（名前 `mcp-set-property` のスレッド）。以後は同じ 1 本に積む。
- 仕事ごとに積んだ時の記録の行き先（`CarriedLog::here()`）を持たせ、スレッドの中で `enter()` してから走らせる。`Kvs::set` の中で sylphya が残す記録（番人が止まっていたときの warn など）は書きのスレッドで出るので、こうしないと積んだ側の記録の流れ（試験の記録の捕まえ方を含む）に載らない。
- 仕事の型は `Box<dyn FnOnce() + Send>`。本番の仕事は「`kvs.set(scope, &name, &value)` を呼び、結果を送り手で返す（受け手が居なければ捨てる）」だけ。型を閉じた形にしないのは、試験が書きの列を塞ぐ仕事を先に積めるようにするため（5.5・5.6・8.5 の決定論）。
- スレッドの体は受け口を順に読み、1 件ごとに `catch_unwind` で走らせる（1 件の panic で列が止まらない。panic した仕事の送り手は落ち、覗く関数が `error!` で答える）。
- 起こせないとき: `error!` を 1 件残し、その呼び出しを `NG:failed to write the property` で答える。次の呼び出しでもう一度起こす。
- 積めないとき（スレッドが居ない＝想定外）: `error!` を 1 件残し、置き場から外して `NG:failed to write the property` で答える。次の呼び出しで起こし直す。
- `close`（`mcp/mod.rs`）が `McpLater`・`McpInbox` と一緒に外す。送り手が落ちるとスレッドは今の仕事を終えてから抜ける。join はしない（UI スレッドで最大約 1 秒待つことになるため）。

**Contracts**: Batch [x]

```rust
type Job = Box<dyn FnOnce() + Send>;

/// World の NonSend。最初の積み込みで起こす。
struct WriteQueue(mpsc::Sender<(areka_actor::CarriedLog, Job)>);

/// 書きの列へ 1 件積む（無ければ起こす）。起こせない・積めないときは error! を 1 件残して Err。
/// handle と、列を塞ぐ仕事を先に積む試験（子のモジュール）が同じ口を通る。
fn push(world: &mut World, job: Job) -> Result<(), ()>;
```

##### Batch / Job Contract
- Trigger: `handle` の積み込み。
- Input / validation: 検査を通った名前・値・層と、宛先の問い手の `Kvs`。
- Output / destination: `WriteOutcome` を、その呼び出しの結果の受け口へ 1 件。
- Idempotency & recovery: 再送しない。時間切れ（10 秒）で答えた後も、積んだ仕事はそのまま書く（下の Risks）。

#### AnswerMapping（`set_property.rs` の写し）

| Field | Detail |
|-------|--------|
| Intent | `WriteOutcome` と断りの理由から答えの文と `isError` を作り、控えたときだけ記録を残す |
| Requirements | 3.3, 3.4, 3.5, 3.6, 3.7, 3.9, 4.4 |

**Contracts**: Service [x]

##### Service Interface
```rust
/// 断ったと分かった後に、公開の鍵の表を引き直して理由を読む（判断ではなく説明）。
fn refusal_of(name: &str) -> Option<Refusal>; // rule_of(KEY_TABLE, name).by_name の Refused の中身

fn answer(
    outcome: WriteOutcome,
    layer: Layer,
    refusal: Option<Refusal>, // outcome が Refused のときだけ Some になりうる
    ghost: &str,              // 記録の欄（listed_value）
    property_name: &str,      // 記録の欄
) -> ToolOutcome;
```

| 結果 | `isError` | 本文 | 記録 |
|---|---|---|---|
| `Written` | false | `OK:written to the <layer> layer` | なし |
| `Refused`・`RuntimeCommand` | true | `NG:this property cannot be written by name (reserved as a runtime command)` | MCP の側はなし（sylphya の warn 1 件） |
| `Refused`・`FixedWriterOnly` | true | `NG:this property cannot be written by name (only areka itself writes it)` | 同上 |
| `Refused`・`NotSettable` | true | `NG:this property cannot be written by name (a canonical name that cannot be set)` | 同上 |
| `Refused`・理由が引けない（鍵の表と結果の食い違い） | true | `NG:this property cannot be written by name` | `error!(event = "mcp_set_property_reason_missing", ghost, property_name)` 1 件（食い違いを知らせる） |
| `Failed(_)` | true | `NG:failed to write the property` | MCP の側はなし（sylphya が error か warn を 1 件） |
| `Withheld` | true | `NG:areka is running read-only; nothing was written` | `warn!(event = "mcp_set_property_withheld", ghost, property_name, layer)` 1 件 |

- `<layer>` は書いた層の名前（`Layer::as_str()`）。読み返しで上の層の値が勝っても、答えは書いた層のまま（4.4）。値が次の起動で残るかは添えない（3.3）。
- 理由の文の `match` は `Refusal` の 3 変種を網羅する（変種が増えたらコンパイルで分かる＝Revalidation Triggers）。
- 本文の文はこの表が正本ではなく、`doc/ssp-mcp/areka-tools.md` ⑻ の表（印 `<!-- set-property-answers:begin -->`〜`<!-- set-property-answers:end -->`）が正本。コードの文はそれを写したもので、試験が突き合わせる（3.9）。

### 文書

#### Docs（`doc/ssp-mcp/areka-tools.md`・下流の brief）
- ⑻ `set_property` の節: 引数（4 つ・`layer` の名前と既定 `ghost`）・答えの表（印で挟む・列は「場合」「isError」「本文」の 3 列。書けた・断った 3 種と理由が引けない場合・書けなかった・控えた・実行系が無い・引数の誤り〔`-32602`・理由の文の例〕・宛先の誤り・時間切れ・終了の途中・ゴーストが替わった）・層ごとの寿命と見え方（`app` はすべてのゴーストから見え areka を終えるまで残る・ほかの 3 つは宛先のゴーストの再読み込みか切り替えで消える）・重ねて読むことと読み返し（上の層が勝つ・答えは書いた層）・書ける名前と覚える名前は鍵の表が決めること（今は名前で書けて覚える名前は無い）・時間切れで答えた後も書かれうること・同じゴーストの再読み込みの途中に「書けた」と答えた値は消えうること・切り替えの途中の `app` の書きは `NG:Specified ghost is not active` と答えても書かれていることがあること・SSP との違い・根拠のファイル。
- 本数の行: 3 行目「今は `check_script` の 1 本」→ 2 本（`check_script`・`set_property`）。11 行目「今は 11 本で、11 本目が `check_script`」→ 12 本（11 本目 `check_script`・12 本目 `set_property`）。13 行目「11 本に無い名前も」→ 12 本、同じ行の「必須が無い・型が違う」に「決まった値のどれでもない」を足す。⑸ の表に `set_property` の行（在る・12 本目／無い）、158 行目を「独自のツールが増えても」「11 本目・12 本目が増えたことだけ」へ。⑹ の「本数（11 → 12）」は「本数（今の本数 → 1 つ増やす）」の一般の形へ。112 行目付近（`property-query-channels` の持ち場）には触らない。
- brief（`shell-balloon-scale-setting`）: 16 行目の置き場を各層の `profile\areka\sylphya.sqlite` に、24 行目を「それまでは MCP の `set_property` で書く（表示倍率の鍵が名前で書けて次の起動でも効くには、その鍵を鍵の表で『名前で書いてよく、覚える値のファイルに住む』と定める）」に改める。4 行目の引用は残す（7.3）。

## Data Models

### Domain Model
- 書きの 1 件 = (宛先の問い手, 層, 名前, 値)。問い手はゴーストの `shiori` のフォルダの絶対パス（`ghost_asker_id`）で、`get_property` の読みと同じ。
- 層の名前の写し（本体）: `Layer::App → PersistScope::App`・`Ghost → Ghost`・`Shell → Shell`・`Balloon → Balloon`。
- 住み場所と寿命は sylphya の鍵の表が決める（本 spec は持たない）。今の表で名前で書ける鍵は自由な鍵（メモリー）だけで、`app` は areka を終えるまで、ほかの 3 つは宛先のゴーストの再読み込みか切り替えまで残る。

## Error Handling

### Error Strategy
- 引数の誤りは受け口（`handler.rs`）で `-32602`。本体へ届かず、何も積まない（2.1・2.2）。
- 宛先の誤りは `resolved!` で `NG:` と `isError` 真。何も積まない（2.7）。
- 値の置き場の失敗は sylphya の結果をそのまま写す。記録は sylphya が残すものを数え、同じ出来事を MCP の側で重ねない（3.5・3.7）。
- 本 spec の部品（書きの列）の失敗は sylphya が知らないので、MCP の側で `error!` を 1 件残す（`logging.md`）。

### Error Categories and Responses

| 場合 | 答え | 記録（段・event） |
|---|---|---|
| 必須が無い・型が違う・`layer` が列挙の外 | `-32602` | `debug!`（今の `handler.rs` のまま） |
| 宛先を解けない | `NG:Specified ghost is not active`／`NG:Cannot find active ghost from specified name` | 今の `resolved!` のまま |
| 実行系が無い | `NG:Property system is not available` | `warn!` `mcp_set_property_unavailable` |
| 待つ間にゴーストが替わった | `NG:Specified ghost is not active` | `debug!` |
| 書きの列を起こせない・積めない | `NG:failed to write the property` | `error!` `mcp_set_property_queue_failed` |
| 書きの仕事が答えずに終わった（panic） | `NG:failed to write the property` | `error!` `mcp_set_property_job_lost` |
| 断った・書けなかった・控えた | AnswerMapping の表 | AnswerMapping の表 |
| 10 秒の上限・終了の途中 | 橋の今の文 | 橋の今の記録 |

### Monitoring
`get_log` で見えるのは info 以上（warn・error）。控えたときの warn・書きの列の error は `event` の欄で見分けられる。

## Testing Strategy

試験はどれも兄弟のファイルに置き、名前に spec の名や要件の番号を書かない。

書きのスレッドを待つ決まった点: 確かめたい仕事を積んだ後に、同じ `push` で合図の仕事（`mpsc` で 1 件送るだけ）を積み、試験は合図を期限付きで待ってから `drain`（覗く関数）を 1 度呼ぶ。列は FIFO なので、合図が届いた時点で前の書きは終わっている。眠りや回数で待たない。本番の鍵の表で起こせる結果は本番の道で、起こせない結果（控えた・断りの理由のうち表の改めで分かれ方が変わりうるもの）は写しの関数で確かめる。

### 断りの例の選び方
- 本番の道の「断った」は、`property-query-channels` の鍵の表の改めの前後どちらでも分かれ方が変わらない名前だけを使う: `surface.num`（運行の命令）・`areka.boot.count`（決まった書き手だけ）。期待の理由は試験の中で `keytable::rule_of(KEY_TABLE, 名前)` から導いて写しに通し、表の中身を試験に写さない。
- 「書けない正準の語彙」は写しの関数の試験で `Refusal::NotSettable` を直に渡して確かめる（本番の道で例の名前を固定しない）。
- 空の名前・`parse_dotted` で読めない名前を「書けた」と固定する試験は置かない。置くなら「MCP の側で `-32602` にならず、答えが写しの表のどれかの文になる」まで。

### Unit Tests（`areka-mcp`）
1. `set_property_tests.rs`: `DEFINITION` が JSON として読め、名前・欄 4 つ・`required` 2 つ・`layer` の `enum` が `Layer::as_str` の 4 つと同じ並び。説明の英文が要件 1.4 の 4 点の語（`areka's own tool`・`by name`・`get_property` ほか）を含む。`parse` が省略・`null` を `Ghost` に、4 つの名前をそれぞれの層にする。
2. `check_tests.rs`: `enum` の外の値は `argument layer must be one of app, ghost, shell, balloon`。`enum` の中・`null`・省略は通る。型の誤りが `enum` より先に返る。文が `failed to deserialize parameters:` で始まらない。`TABLE` の 10 本と `check_script` の定義に `enum` が 0 件。
3. `tools_own_tests.rs`: 12 本・先頭 10 本は `TABLE` と同じ・11 本目 `check_script`・12 本目 `set_property`・名前の重複 0・`all_specs()` の 12 本目が `set_property`（6.2）。
4. `help_tests.rs`: 独自のツールの節に `<code>set_property</code>` と `SUMMARY_JA`。

### Integration Tests（`areka-mcp` の実ソケット）
1. `tools_own_socket_tests.rs`: `tools/list` が 12 本で 12 本目が `set_property` の定義そのもの。全部の引数がある呼び出しが型の付いた `ToolCall::SetProperty` として受け手に届く。`value` が無い・`layer` が数・`layer` が `"global"` の 3 つが `-32602` で受け手に届かない（8.2）。指示文が 4 文と字のまま一致。

### Integration Tests（本体・`crates/areka/src/mcp/set_property_tests.rs`）
1. 写しの表: `WriteOutcome` の 4 変種（`Failed` は 3 つの理由すべて・`Refused` は理由 3 つと理由なし）× 層 4 つの答えが、`doc/ssp-mcp/areka-tools.md` の印 `set-property-answers` の表の行と本文・`isError` で一致する（3.3〜3.6・3.9）。`Withheld` のときだけ `mcp_set_property_withheld` の warn がちょうど 1 件、理由が引けない断りのときだけ `mcp_set_property_reason_missing` の error がちょうど 1 件、ほかは MCP の側の記録 0 件（3.5〜3.7）。
2. 実行系が無い（空の World）: `NG:Property system is not available` と warn `mcp_set_property_unavailable` 1 件・何も積まない（2.8）。
3. 本物の実行系（`switch_rig`・`wire_app_memory` で app の層の置き場を試験ごとに分ける）: 自由な鍵を `ghost` へ書くと `OK:written to the ghost layer`、続く `get_property` が書いた値（4.1）。空の値を書くと `get_property` が空の値（2.5）。`app` と `ghost` に同じ名前で違う値を書くと読み返しは `ghost` の値で、`app` への答えは `app` の層のまま（4.4）。`surface.num`・`areka.boot.count` は期待の理由（`rule_of` から導く）の `NG:` で、sylphya の warn が全体で 1 件・値は変わらない（3.4・3.7）。番人を止めてから書くと `NG:failed to write the property` で、書きのスレッドで出た sylphya の warn が積んだ側の記録の流れにちょうど 1 件・MCP の側の記録は 0 件（3.5）。どの場合も結果は上の合図で待ってから覗く。
4. 見え方と寿命: `ghost` と `app` に書いた後、本物の切り替え（台本の `\![change,ghost,B]`・`dump_surface_tests.rs` と同じ形）で B に替えると、B の宛先の `get_property` は `app` の値を返し `ghost` の値は返さない（4.2・4.3）。再読み込み（`rebuild_runtime_in_place`）の後は `ghost` の値が消え `app` の値が残る（4.6）。
5. 待たないことと順（書きの列を塞ぐ仕事を先に積む）: 塞いでいる間に `set_property` を 2 件（同じ名前に `1`・`2`）積み、その間に `get_property` を `dispatch` で呼ぶとその場で答える（5.1）。放してから合図を待つと、2 件とも `OK:written…` で、読み返しは `2`（5.5）。答えは合図の後の最初の覗きで届く（5.2）。
6. 替わり: 塞いでいる間に本物の切り替えを通すと、`NG:Specified ghost is not active` と `isError` 真・`[mcp]` の ERROR 0 件（5.6）。
7. 終了の途中: 塞いでいる間に `close` すると、預けた `ReplyTo` が答えずに落ちる（`Pending` は答えを受けず、橋の `bridge::call` が `NG:areka is shutting down` と答える道。橋の側の文は今の `bridge_tests.rs` が固定している）。`close` の後に置き場に書きの列が無い（5.4）。

### E2E（実機）
1. 実 emo2 を起動し、MCP の `set_property` で自由な鍵（例 `test.mcp_set_property`）を書いて `get_property` で読み返す。`areka.boot.count` は `NG:this property cannot be written by name (only areka itself writes it)` で、前後の `get_property` の値が変わらない。記録（答えの本文と `get_log` の該当行）を spec の実機の記録に残す（8.6）。

## Security Considerations
- 受け口は今のまま `127.0.0.1` だけで、`Origin`／`Host` の検査も変えない。書ける名前は鍵の表が決め、今は揮発の自由な鍵だけなので、`set_property` から覚える値・運行の命令・決まった書き手の値は書けない。
- 値の大きさの上限は新しく置かない（MCP の本文の上限 4 MiB のまま）。

## Performance & Scalability
- UI スレッドの仕事は 1 件あたり `Kvs` の複製と仕事の積み込みと毎フレームの `try_recv` 1 回で、番人の返事を待たない。
- 書きの列は 1 本のスレッドで、錠に当たった書き（最大約 1 秒）が続くと後ろの仕事が待つ。10 秒の上限に当たる数（10 件前後を一度に送る）は、人や AI が試す使い方では起きない想定。

## Risks
- **時間切れの後の書き**: 10 秒で `NG:areka did not respond within 10 seconds` と答えた後も、積んだ仕事は書く。取り消しの仕組みは持たない（番人に届いた書きは取り消せない）。文書の ⑻ に書く。
- **同じゴーストの再読み込みの途中の書き**: `ActiveGhost` は再読み込みの前後で等しいので替わりとしては見つからない。古い番人が止まっていれば `NG:failed to write the property`、止まる前に書けば「書けた」の後に再読み込みで消える（ゴーストの層の揮発の寿命どおり）。そのまま受け入れ、文書の ⑻ に書く。
- **切り替えの途中の `app` の書き**: 切り替えが始まってから古い番人が止まるまでの間に書きの仕事が走ると、`app` の層の値は書かれたまま、答えは `NG:Specified ghost is not active` になりうる。`app` の層はどのゴーストからも見える値なので害は小さい。そのまま受け入れ、文書の ⑻ に書く。
- **`property-query-channels` の鍵の表の改め**: 読めない名前を書く前に断る改めは、鍵の表の答え（`rule_of` が断る行と理由を返す）として出すよう、その spec へ申し送った。理由が新しい `Refusal` の変種になれば写しの `match` がコンパイルで止まり、答えの文を 1 行足す。それでも断ったのに理由が引けない場合は食い違いとして、理由なしの文で答え `error!` を 1 件残す。
