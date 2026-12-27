# Design Document: mcp-shiori-query

## Overview

**Purpose**: MCP で areka につなぐ AI エージェントが、ゴースト（SHIORI）へデータを添えてイベントを送り、答えをデータとして受け取れるようにする。

**Users**: AI エージェントと、答える側のゴーストの作者。後で SSTP の受信（`sstp-receive`）を作る開発者は、同じ運ぶ仕組みを頭の文字列だけ替えて使う。

**Impact**: areka 独自のツールが 3 本から 4 本になる。`raise_event` の要求・再生・答えは変えない。ほかの GET の動きも変えない。

### Goals
- ツール `query_shiori` を 1 本足し、`X-MCP-PassThru-*` を要求に付け、応答から読んで返す。
- 状態・データ・台本を、1 つの答えの中で取り違えずに読めるようにする。
- 台本の再生の規則を `raise_event` と同じ 1 か所のままにする。

### Non-Goals
- `raise_event` の定義・振る舞い・答えの文の変更。
- SSTP の受信と、`X-SSTP-PassThru-*` を実際に送る・返すこと。
- `ErrorLevel` の付いた 200 の応答で台本が消える不具合の直し（`shiori-error-level-keep-value`）。

## Boundary Commitments

### This Spec Owns
- ツール `query_shiori` の定義・引数の検査・答えの形。
- 運ぶ見出しの頭の一覧と、応答からの取り出し（`areka-shiori-client`）。
- 組の検査と、頭を選べる運ぶ値 `PassThru`（`areka-kanade`）。
- 応答の事実（状態・見出し・エラーか）を、SHIORI の回り役から kanade の殻へ渡す置き場。
- `areka-tools.md`・`compat-architecture.md`・台帳の該当の記述（実装のとき）。

### Out of Boundary
- 応答をエラーとみなす条件。`client.rs` の `map_get_result` が決め、この spec は結果を読むだけにする。
- 台本の再生・翻訳・中断の規則（`schedule/sstp.rs` の `on_notify_reply`）。中の分岐を変えない。
- `ShioriProbe` の見張りと打ち切りの仕組み。置き場を 1 つ足すだけで、`arm`・`try_fire` に触らない。
- `capability` に載せる見出し（`shiori-capability-notify`）。載せないと決めた（要件の K9）。

### Allowed Dependencies
- 向きは `areka-shiori-client` → `areka-kanade` → `areka`（アプリ本体）。`areka-mcp` は kanade を知らず、`areka` が両方をつなぐ。
- kanade の本番のコードで通信の型（`Shiori3Client` など）を引いてよいのは、今までどおり `shiori/real.rs` だけ。頭の文字列と `has_prefix` は、使うファイル（`pass_thru.rs`・`real.rs`）が持ち主から引く。
- 新しい外部クレートは足さない。`areka` は `serde_json` に依存していないので、JSON の行は `areka-mcp` の側で組む。

### Revalidation Triggers
- `map_get_result` の条件を変える（`shiori-error-level-keep-value`）: `query_shiori` の `OK:`・`NG:` の境も一緒に動く。コードは直さない。文書の「エラー応答」の説明を直す。
- 運ぶ見出しの頭を足す（`sstp-receive`）: 頭の一覧に 1 行足す。
- `EventId` の全種類や `ParsedResponse` の全欄を並べるテスト（`shiori-capability-notify`）: 「ほかの spec との順」のとおり合わせる。
- `SstpAsk` に欄を足す（`balloon-markers`）: `SstpAsk::mcp_query` にも値を書く。
- `ToolCall` に種類を足す: `dispatch` の宛先の名前の `match` がコンパイルで止める。

## Architecture

### Existing Architecture Analysis

- `raise_event` は、MCP → `KanadeMsg::SstpNotify` → `Input::SstpNotify` → `on_notify` → GET 1 回 → `on_notify_reply` と進む。この道の真ん中（`Input::SstpNotify` から先）を、そのまま使う。
- 要求の側には、追加の見出しを書く `RequestHeaders.extra` が在る。SHIORI/3.0 と SHIORI4 には書けるが、SHIORI/2.x の `build_request` は書かない。
- 応答の側は、状態の番号と知らない見出しを、読み・判定・写し・往復・返事の 5 つの段で順に捨てる。204 は `Ok(None)` になり、見出しの置き場が無い。
- 往復は 1 度に 1 つだけである。kanade は SHIORI の返事を同期で待つ。
- `ShioriProbe` は、SHIORI の回り役と kanade の殻が共有する置き場である。回り役が返事より先に「手伝いの死の旗」を書き、殻が返事の後に読む。本番では `crates/areka-ghost/src/runtime.rs` の 785 行で作った物を、828 行で kanade へ渡している。

### 応答の事実の運び方

research.md は、書き換わる受け取り口を `EventId` に持たせる案（R4）を推した。この設計は R4 を採らず、**`ShioriProbe` に置き場を 1 つ足す案（R8）** を採る。

| 案 | 中身 | 判断 |
|---|---|---|
| R4 | `EventId` に `Arc<Mutex<…>>` の口を持たせる | 採らない。`EventId` は名前を表す値で、複製・比較・表示ができる。書き換わる口を入れると「中身を見ずに等しいとする」という決めが要り、控えの写しからも同じ口へ書けてしまう |
| R5 | `ShioriOutcome` に、事実つきの種類を足す | 採らない。値だけで運べるが、`anchor.rs`・`mouse_events.rs`・`translate.rs`・`actor_sstp.rs` と、テスト `real_tests.rs` の網羅の `match` に、そこへ来ないはずの腕が要る |
| R6 | `ShioriCall` か `ShioriMsg` に、事実の返信端を足す | 採らない。`actor_raise_reply_tests.rs` などの偽の SHIORI が種類を全部挙げて分けるので、書き換えが要る（要件 7.3 に反する） |
| **R8** | 回り役が `ShioriProbe` へ事実を書き、殻が返事の後に取り出す | **採る**。`EventId` は純粋な値のまま、`ShioriOutcome` も `ShioriMsg` も変わらない。書く順と読む順は、手伝いの死の旗と同じである |

R8 の困る点は、置き場をつなぎ忘れてもコンパイルが通ることである。次の 3 つで防ぐ。

- 回り役は、組つきの要求が終わるたびに必ず置き場を上書きする（事実が無ければ `None`）。前の問いの事実は残らない。
- 殻は、返事を組むたびに必ず取り出す。受け付けなかったときも取り出す。
- 本番と同じつなぎ方（`areka-ghost` の起動）で 1 往復させるテストを置く。置き場が別物なら赤になる。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Tool[areka-mcp query_shiori] --> Handler[areka mcp query_shiori]
    Handler --> PassThru[kanade pass_thru]
    Handler --> Shell[kanade actor_sstp]
    Shell --> Schedule[schedule sstp on_notify]
    Schedule --> Worker[shiori real carry_call]
    Worker --> Client[shiori-client get_carrying]
    Client --> Codec[shiori3 shiori4 shiori2]
    Worker --> Slot[ShioriProbe answer slot]
    Shell --> Slot
```

**主な決め**

| # | 決め | 理由 | 採らなかった案 |
|---|---|---|---|
| D1 | 応答の事実は `ShioriProbe` の置き場で渡す | 上の表 | R4・R5・R6 |
| D2 | 応答の読み手は、一覧に在る頭の見出しをいつも集める | 1 回の読みで済む。一致が無ければ `Vec` の確保が起きない | 頼まれたときだけ別の関数で読む案は、復号が 2 回になる。知らない見出しを全部集める案は、どの応答でも確保が増える |
| D3 | `ShioriBackend` に、既定の実装を持つ手を 1 つ足す | 33 ある今の実装を直さずに済む | 今の手の戻り値を替える案は、本番とテストの上書きを直すことになる |
| D4 | エラーかどうかは `map_get_reply` の結果が `Err` かで決める | 判定が 1 か所に残り、`shiori-error-level-keep-value` とどちらが先でも合う | 状態の番号と `ErrorLevel` を自分で見る案は、条件が 2 か所に分かれる |
| D5 | 組は、検査を通った物だけが作れる型 `PassThru` で運ぶ | MCP の側が検査を忘れると、値を作れない | 文字列の組のまま運ぶ案は、後の呼び手が検査を忘れうる |
| D6 | `passthru` の型は `check.rs` で調べる | `array of string` と同じ書き方で、オブジェクトを一般に扱える | ツールごとの `check_values` に書く案は、次のツールでまた書くことになる |

### Technology Stack

今の `areka-shiori-client`・`areka-kanade`・`areka-mcp`・`areka`（Rust 2024）だけを使い、依存は足さない。

## System Flows

```mermaid
sequenceDiagram
    participant Agent
    participant Ui as areka mcp
    participant Shell as kanade shell
    participant Worker as shiori worker
    participant Ghost as SHIORI
    Agent->>Ui: query_shiori
    Ui->>Ui: resolve ghost, check event and pairs
    Ui->>Shell: KanadeMsg SstpQuery
    Shell->>Worker: GET with pairs
    Worker->>Ghost: request
    Ghost-->>Worker: status, headers, script
    Worker->>Worker: write facts to probe slot
    Worker-->>Shell: ShioriOutcome
    Shell->>Shell: start talk if a script returned
    Shell->>Shell: take facts from probe slot
    Shell-->>Ui: SstpQueryOutcome
    Ui-->>Agent: status line, JSON lines, Script line
```

- 宛先を解くのは引数の中身の検査より先である。`raise_event` と同じ順になる。
- 事実を書くのは返事より先なので、殻が返事を受けた時点で必ず読める。
- 翻訳の要求（`OnTranslate`）は組つきの要求ではないので、置き場に触らない。

**応答から答えへの対応**

| SHIORI の応答 | 置き場の事実 | 台本の扱い | 答えの 1 行目 |
|---|---|---|---|
| 200 など・台本あり | `Answered`・エラーでない | 再生する | `OK:status=<状態> headers=<n>; the ghost returned a script and it is being played.` |
| 200・204・503 など・台本なし | `Answered`・エラーでない | 何もしない | `OK:status=<状態> headers=<n>; the ghost returned no script.` |
| 400・500・`ErrorLevel` 付き | `Answered`・エラー | 204 と同じ | `NG:status=<状態> headers=<n>; the ghost returned an error.` |
| SHIORI4 の負の状態 | `Answered`・エラー・見出し 0 | 204 と同じ | `NG:status=<負の番号> headers=0; the ghost returned an error.` |
| 状態が読めない | `Unreadable` | 204 と同じ | `NG:the ghost returned an unreadable response.` |
| 通信の失敗・期限切れ | 無し | ゴーストの終了へ進む（今のまま） | 宛先が居ないときと同じ `NG:` |
| 受け付けない | 無し | 何もしない | `NG:the ghost cannot accept a script now` |
| 応答は在るのに事実が無い（つなぎの不具合） | 無し | 応答のとおり | `NG:the ghost returned an unreadable response.`（`warn!` を 1 件残す） |

## File Structure Plan

パスと今の行数は 2026-12-27 の `main`（`30f9eab82`）で確かめた（「新」を除く）。行数は、かっこの中が今、矢印の後が見込みである。上限は 1 ファイル 1,000 行。

### 新しいファイル

```
crates/areka-shiori-client/src/
├── pass_thru.rs               # 運ぶ見出しの頭の一覧と、頭の一致（約 45 行）
└── pass_thru_tests.rs         # 頭の一致・3 つの話し方の要求と応答
crates/areka-kanade/src/
├── pass_thru.rs               # PassThru・PairError・PassThruId・AnswerFacts（約 150 行）
├── pass_thru_tests.rs         # 組の検査
├── actor_query_tests.rs       # 殻から偽の SHIORI までの往復と、返事（actor_sstp.rs の子に置く）
└── shiori/real_carry_tests.rs # carry_call の事実・記録・既定の手
crates/areka-mcp/src/tools/
├── query_shiori.rs            # 定義・引数・help の 1 行・答えの本文（約 130 行）
└── query_shiori_tests.rs      # 定義・詰め替え・型の検査・本文
crates/areka/src/mcp/
├── query_shiori.rs            # 検査・kanade への依頼・答えへの写し（約 130 行）
└── query_shiori_tests.rs      # 断る条件・答え
crates/areka-ghost/tests/ghost/
└── sstp_query_test.rs         # 本番と同じつなぎで 1 往復
doc/ssp-mcp/query-shiori-probe/
├── main.lua                   # pasta の台本（自作・約 30 行）
├── mcp-probe.dic              # YAYA の辞書（自作）
├── dic-mcp-probe.txt          # 里々の辞書（自作）
└── mcp-probe.txt              # 華和梨の辞書（自作・文字コードは Shift_JIS）
```

### 変えるファイル（本番）

- `crates/areka-shiori-client/src/shiori3.rs`（386 → 約 400） — `ParsedResponse`・`HeaderFields` に欄 `pass_thru`。`read_header_fields` の最後に、頭が一致した行を集める腕を 1 つ。`build_request` の説明の「`X-SSTP-PassThru` は送出しない」を今の姿に直す。
- `crates/areka-shiori-client/src/shiori4.rs`（53 → 55） — 欄を写す 2 行。
- `crates/areka-shiori-client/src/shiori2.rs`（190 → 約 195） — `Event`・`ID` の行の直後（`TRANSLATE` では `Sender` の直後）に `extra` を書く。応答は `..parsed` で欄が残るので変えない。
- `crates/areka-shiori-client/src/client.rs`（491 → 約 560） — `CarriedReply`・`get_carrying`・`carried_reply`。
- `crates/areka-shiori-client/src/lib.rs` — `pub mod pass_thru;` と再び公開する名前。
- `crates/areka-kanade/src/msg.rs`（742 → 約 767） — `KanadeMsg::SstpQuery`・`EventId::PassThru` と、`as_str`・`extra_headers` の腕。
- `crates/areka-kanade/src/request_origin.rs`（144 → 145） — `of_event` の腕 1 つ。
- `crates/areka-kanade/src/sstp.rs`（56 → 約 95） — `SstpQueryOutcome`・`QueryAnswer`。
- `crates/areka-kanade/src/shiori/probe.rs`（311 → 約 330） — 置き場と、書く手・取り出す手。冒頭の説明の置き場の数も直す。
- `crates/areka-kanade/src/shiori/real.rs`（670 → 約 750） — `ShioriBackend::get_carrying`・`carry_call`。
- `crates/areka-kanade/src/actor_sstp.rs`（116 → 約 205） — `query_input`・`SstpReply::Query` と返事・`fold_error_response`（`actor.rs` から移す）。
- `crates/areka-kanade/src/actor.rs`（978 → 約 962） — 下の節。
- `crates/areka-kanade/src/schedule/sstp.rs`（356 → 約 393） — `QUERY_SHIORI_TOOL`・`SstpAsk::pass_thru`・`SstpAsk::mcp_query`・要求の組み立て・記録の欄 `tool`。
- `crates/areka-kanade/src/lib.rs` — `pub mod pass_thru;`。
- `crates/areka-mcp/src/check.rs`（97 → 約 112） — `object` と `additionalProperties.type`。
- `crates/areka-mcp/src/tools/outcome.rs`（43 → 46） — 行の区切り `SCRIPT_LINE_BREAK`。
- `crates/areka-mcp/src/tools/bridge.rs` — `call` の記録を、本文の最初の CR LF までにする。
- `crates/areka-mcp/src/tools/mod.rs`（265 → 約 276） — `pub mod`・`ToolCall::QueryShiori`・`name` の腕・`OWN_TABLE` の 4 行目。冒頭の説明のツールの名前。
- `crates/areka-mcp/src/handler.rs`（180） — `INSTRUCTIONS` の 6 文目と説明の数。
- `crates/areka/src/mcp/mod.rs`（209 → 約 226） — `mod`・`dispatch` の 2 か所の腕。
- `crates/areka/src/mcp/raise_event.rs`（94 → 約 96） — 検査の誤りの文を関数 `notify_arg_text` にし、区切りを `outcome::SCRIPT_LINE_BREAK` にする。出る字は変えない。

`crates/areka-kanade/src/schedule/events.rs`（810 行）には触らない。

### `actor.rs` の行数

`round_trip_folding` の中のエラー応答の写し（25 行）を、印の型 `Folded` が在る `actor_sstp.rs` へ移す。`round_trip_folding` の名前・引数・戻り値は変えないので、今のテストはそのまま通る。足すのは次の 4 か所である。

| 所 | 足す物 | 行 |
|---|---|---|
| 受信の `match` | `KanadeMsg::SstpQuery` の腕 | +5 |
| 記録の名札の `match` | `EventId::Sstp(..)` の腕に `\| EventId::PassThru(_)` | +2 |
| 送出の檻 `refuse_unless_allowed` | `EventId::PassThru(id) => id.is_sendable(references),` | +1 |
| `use` | `fold_error_response` | 0 |

この変更で 16 行減ることを、2026-12-23 に `actor.rs` の写しで確かめた（`rustfmt` をかけた。コンパイルはしていない）。今は 978 行なので、約 962 行になる。`currentghost-property-others`・`ondestroy-on-exit`・`sakura-time-critical`・`makoto-dll-host` が足す行は合わせて 10 行前後、`shell-tooltip` は 4 行、`timer-raise-directives` は 5 行で、全部で 20 行ほどになる。この spec の減りを含めれば 980 行台に収まる見込みである。ほかの spec が先に全部入ると 1,000 行に近づくので、そのときは `main` の行数を数え直してから、この spec の移動を先に行う。新しいテストのモジュールの宣言は `actor_sstp.rs` に書き、`actor.rs` の行を使わない。

### 変えるファイル（テスト）

- `crates/areka-shiori-client/src/client_tests.rs`（10 か所）・`shiori3_tests.rs`・`shiori4_tests.rs`（1 か所ずつ） — 値で組む `ParsedResponse` に `pass_thru: vec![]` を足す。
- `crates/areka-shiori-client/src/shiori2_tests.rs` — `extra` を書く行の確かめを足す。
- `crates/areka-kanade/src/shiori/real_resource_mark_tests.rs` — 手の表に `get_carrying` の行を足す。
- `crates/areka-mcp/src/tools/tools_own_tests.rs`・`tools_own_socket_tests.rs` — 13 本を 14 本に、指示文を 6 文にする。
- `crates/areka-mcp/src/help_snapshot_tests.rs` — help の全文の控え 2 つに、`query_shiori` の行を足す。`msix-single-application` も同じ控えの設定例の行を直す見込みなので、後に着地する側が `main` を取り込んで合わせる。
- `crates/areka-mcp/src/check_tests.rs` — `object` の確かめを足す。
- `crates/areka/src/mcp/ghost_swap_tests.rs` — 新しいテスト関数を 1 つ足す。今の関数は書き換えない。
- `crates/areka-ghost/tests/ghost.rs` — 新しいテストのファイルを読む 1 行。

`raise_event` を固定している次のテストは書き換えない（要件 7.3）: `areka/src/mcp/raise_event_tests.rs`・`areka-kanade` の `actor_sstp_tests.rs`・`actor_raise_reply_tests.rs`・`actor_error_response_tests.rs`・`schedule/sstp_notify_tests.rs`・`sstp_tests.rs`・`shiori/real_headers_tests.rs`・`request_origin_tests.rs`。

### 変えるファイル（文書・実装のときだけ）

- `doc/ssp-mcp/areka-tools.md` — 冒頭と ⑴ の本数と並び、⑹ の手順の表（`dispatch` の振り分け・`help_snapshot_tests.rs`・`doc/impact-tiers.md` の行）、新しい節 `query_shiori`。節には、ゴーストが `\![parallel]` で始まる台本を返したときは、今のトークを中断せずに再生すると書く。
- `doc/impact-tiers.md` — 道具の段の表に `query_shiori`（台本による・すべて）、「出どころの呼び名」の表に `mcp:query_shiori` を足す。道具の表は `tools_impact_doc_tests.rs` が登録と比べるので、ツールの登録と同じ変更で足す。呼び名は送り手の名前から作られるので、コードは足さない。
- `doc/compat-architecture.md` — 8 章に `X-MCP-PassThru-*` の項、SHIORI/2.x の表（`GET Sentence`・`GET String` の行）に見出しを足す。
- `doc/ukadoc-coverage/ledger/shiori.toml` — `X-SSTP-PassThru-*` の要求側と応答側の 2 行の `note`。`status` は `absent`、`owner` は空のままにし、「運ぶ仕組みは在る。SSTP の受信は `sstp-receive` が作る」と書く。`roadmap-draft.md` には触らない。応答側の「読み飛ばす」という説明は、`query_shiori` への応答では名前だけ DEBUG に残ることに合わせて直す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|-------------|---------|------------|--------------------|
| 1.1 | 14 本目として足す | QueryTool | `OWN_TABLE` |
| 1.2 | 引数 4 つ | QueryTool | `DEFINITION`・`Args` |
| 1.3 | GET を 1 回だけ | ScheduleAsk | `on_notify` をそのまま通る |
| 1.4 | `Sender` などを `raise_event` と同じに | ScheduleAsk | `RequestOrigin::MCP_NOTIFY` |
| 1.5 | 型違いは `-32602` | ArgumentCheck | `check_arguments` |
| 2.1 | 組を 1 行ずつ付ける | PassThruValue, HeaderCodec | `EventId::extra_headers` |
| 2.2 | 組が無ければ付けない | PassThruValue | 空の `PassThru` |
| 2.3 | 頼まれたイベントだけに付ける | ScheduleAsk | 翻訳は `EventId::Translate` |
| 2.4 | 表せない文字は数値文字参照 | HeaderCodec | 全文を 1 回で符号化する今の道 |
| 2.5 | 2.x・SHIORI4 でも同じ | HeaderCodec | `shiori2::build_request`・`read_header_fields` |
| 2.6 | `X-SSTP-PassThru-` を付けない | PassThruValue | 頭は 1 つの値に 1 つ |
| 2.7 | 頭を替えて使える | PassThruPrefixes, PassThruValue, CarryCall | `PassThru::new` の引数 |
| 3.1 | 使えない名前を断る | PassThruValue, QueryHandler | `PairError::UnusableName` |
| 3.2 | 頭つきの名前を断る | PassThruValue, QueryHandler | `PairError::HasPrefix` |
| 3.3 | 大小だけ違う重なりを断る | PassThruValue, QueryHandler | `PairError::Duplicate` |
| 3.4 | 値の CR・LF・NUL を断る | PassThruValue, QueryHandler | `PairError::LineBreak` |
| 3.5 | ほかの値はそのまま | PassThruValue | 値は書き換えない |
| 3.6 | `event`・`references` の誤りの文 | QueryHandler | `raise_event::notify_arg_text` |
| 4.1 | データを順に JSON で返す | HeaderCodec, QueryTool | `render` |
| 4.2 | 大小無視・綴りと値を保つ | PassThruPrefixes, HeaderCodec | `has_prefix` |
| 4.3 | `OK:` の 1 行目 | QueryTool | `render` |
| 4.4 | エラー応答の `NG:` | CarryCall, QueryTool | `is_error` |
| 4.5 | `Script: ` の行 | QueryShell, QueryTool | `QueryAnswer::script` |
| 4.6 | 区切りは CR LF | QueryTool | `outcome::SCRIPT_LINE_BREAK` |
| 4.7 | `X-SSTP-PassThru-*` は返さず記録 | CarryCall | `pass_thru_other_route` |
| 4.8 | 204 でも読む | ShioriCarry | `CarriedReply` |
| 4.9 | ほかの `NG:` は `raise_event` と同じ | QueryHandler | `ask_kanade` |
| 4.10 | 10 秒の時間切れ | QueryHandler | `bridge::call`・`later` |
| 4.11 | 読めない応答 | CarryCall, QueryHandler | `AnswerFacts::Unreadable` |
| 4.12 | 負の状態 | CarryCall | `ShioriError::Abi` |
| 5.1 | 再生の規則を揃える | ScheduleAsk | `on_notify_reply` |
| 5.2 | 台本が無ければ何もしない | ScheduleAsk | 同上 |
| 5.3 | 再生しない決まりを持たない | ScheduleAsk | 同上 |
| 5.4 | 資源の名前も同じ扱い | ScheduleAsk, ShioriCarry | `client(id, true)` |
| 5.5 | `raise_event` は変えない | ScheduleAsk, QueryShell | `pass_thru` が `None` の道 |
| 5.6 | ログで見分ける | ScheduleAsk | 欄 `tool` |
| 6.1 | 英文の案内 | QueryTool | `DEFINITION`・`INSTRUCTIONS` |
| 6.2 | help の 1 行 | QueryTool | `SUMMARY_JA` |
| 6.3 | `areka-tools.md` の節と手順 | Documents | — |
| 6.4 | SHIORI ごとの書き方 | Documents | — |
| 6.5 | COMPAT の記述 | Documents | — |
| 6.6 | 台帳の 2 行 | Documents | — |
| 7.1 | 決定論テスト | Tests | Testing Strategy |
| 7.2 | 3 つの話し方のテスト | Tests | `pass_thru_tests.rs`（線の層） |
| 7.3 | 今のテストを書き換えない | Tests | 上の一覧 |
| 7.4 | 実機の確かめ | ProbeGhost | 実機の確かめ |
| 7.5 | 確かめていない SHIORI を書く | Documents | 同上 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| PassThruPrefixes（`shiori-client/pass_thru.rs`） | 線の層 | 頭の一覧と一致 | 2.7, 4.2 | なし | Service |
| HeaderCodec（`shiori3.rs`・`shiori4.rs`・`shiori2.rs`） | 線の層 | 書く・集める | 2.1, 2.4, 2.5, 4.1, 4.2 | PassThruPrefixes（P0） | — |
| ShioriCarry（`client.rs`） | 線の層 | 状態と見出しを返す GET | 4.8, 5.4 | HeaderCodec（P0） | Service |
| PassThruValue（`kanade/pass_thru.rs`） | 進行の層 | 検査済みの組・事実の型 | 2.1, 2.2, 2.6, 2.7, 3.1〜3.5 | PassThruPrefixes（P0） | Service |
| CarryCall（`shiori/real.rs`・`probe.rs`） | 進行の層 | 事実を分けて置き場へ書く | 2.7, 4.4, 4.7, 4.11, 4.12 | ShioriCarry（P0） | Service, State |
| ScheduleAsk（`schedule/sstp.rs`・`msg.rs`） | 進行の層 | 要求の組み立てと再生 | 1.3, 1.4, 2.3, 5.1〜5.6 | PassThruValue（P0） | — |
| QueryShell（`actor_sstp.rs`・`actor.rs`・`sstp.rs`） | 進行の層 | 受け付けと返事 | 4.5, 5.5 | CarryCall（P0） | Service |
| ArgumentCheck（`areka-mcp/check.rs`） | MCP | オブジェクトの型の検査 | 1.5 | なし | — |
| QueryTool（`areka-mcp/tools/query_shiori.rs`） | MCP | 定義と本文 | 1.1, 1.2, 4.1, 4.3〜4.6, 6.1, 6.2 | なし | API |
| QueryHandler（`areka/mcp/query_shiori.rs`・`mod.rs`） | アプリ | 断る・頼む・写す | 3.1〜3.4, 3.6, 4.9〜4.11 | QueryShell（P0） | API |
| ProbeGhost（`doc/ssp-mcp/query-shiori-probe/`） | 検体 | 実機で答える | 7.4 | 検体の書庫 4 つ（P1） | — |
| Documents（`doc/` の 3 か所） | 文書 | 使い方と約束 | 6.3〜6.6, 7.5 | 実機の結果（P1） | — |

### 線の層

#### PassThruPrefixes

```rust
/// MCP の経路の頭。
pub const MCP_PASS_THRU: &str = "X-MCP-PassThru-";
/// SSTP の経路の頭（正典）。
pub const SSTP_PASS_THRU: &str = "X-SSTP-PassThru-";
/// 応答から集める頭の一覧。経路を足すときは、ここに 1 行足す。
pub const PASS_THRU_PREFIXES: [&str; 2] = [MCP_PASS_THRU, SSTP_PASS_THRU];

/// `name` が `prefix` で始まるか（ASCII の大文字と小文字を区別しない）。
pub fn has_prefix(name: &str, prefix: &str) -> bool;
```

- `has_prefix` は `name.get(..prefix.len())` で切ってから比べる。文字の途中で切れる名前は一致しない。
- 比べる関数をこのファイルに置くので、`shiori-capability-notify` が数える `shiori3.rs`・`shiori4.rs` の `eq_ignore_ascii_case(` の数は変わらない。

#### HeaderCodec

```rust
pub struct ParsedResponse {
    // 今の 7 つの欄はそのまま
    /// 頭が `PASS_THRU_PREFIXES` のどれかに一致した見出しの、名前と値（応答に現れた順）。
    pub pass_thru: Vec<(String, String)>,
}
```

- 名前は前後の半角の空白とタブを落とし、綴りはそのまま残す。値は `Value` と同じく頭の空白とタブだけを落とす（要件 4.2）。
- 同じ名前は後勝ちにせず、全部残す（要件 4.1）。
- 3.0・SHIORI4・2.x の読みは全部 `read_header_fields` を通るので、直す所は 1 つである。
- 2.x の要求では、`GET Sentence` の `Event`、`GET String` の `ID` の直後に書く。`event` に `OnTranslate` を渡すと、2.x の相手には `TRANSLATE` で届く。この要求には名前の行が無いので、`Sender` の直後に書く。areka が自分で送る `OnTranslate` は組を持たないので、今のバイト列は変わらない。post の完了の知らせ（`OnHostComplete`）の `extra` は SHIORI4 の相手だけに出るので、2.x の今の要求は変わらない。

#### ShioriCarry

```rust
/// 応答が読めた GET の事実。`result` の判定は `map_get_reply` だけが行う。
pub struct CarriedReply {
    pub status: u16,
    pub pass_thru: Vec<(String, String)>,
    pub result: Result<Option<ValueReply>, RequestError>,
}

impl Shiori3Client<'_> {
    /// `get_with_headers` と同じ GET を送り、状態と運ぶ見出しも返す。
    ///
    /// `Err` は応答が読めなかったとき（通信の失敗・`ShioriError::Parse`・`ShioriError::Abi`）だけ。
    pub fn get_carrying(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<CarriedReply, RequestError>;
}

/// 読めた応答を分ける純粋な関数。
fn carried_reply(parsed: ParsedResponse) -> CarriedReply;
```

- `get_with_headers` と `get_carrying` は、送って読むまでを中の関数 1 つで分け合う（`fn exchange_get(..) -> Result<Option<ParsedResponse>, RequestError>`）。読みは今と同じく `parse_for` を通す（`shiori-error-level-keep-value` がそこに記録を足す）。`None` は「2.x の相手へ送らない」で、GET では起きない。起きたら 204・見出しなしとして返す。
- `client.rs` の本文を読むテストが見るのは `notify_with_headers`・`notify_reading_status_with_headers`・`probe_version` だけで、この変更には当たらない。

### 進行の層

#### PassThruValue

```rust
/// 1 つの経路の頭と、検査を通った組。`new` だけが作る（欄は公開しない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassThru { prefix: &'static str, headers: Vec<(String, String)> }

impl PassThru {
    /// 名前の後半と値の組を検査し、頭を付ける。
    pub fn new(prefix: &'static str, pairs: Vec<(String, String)>) -> Result<Self, PairError>;
    /// MCP の頭で `new` を呼ぶ。
    pub fn mcp(pairs: Vec<(String, String)>) -> Result<Self, PairError>;
    pub fn prefix(&self) -> &'static str;
    /// 線に書く名前の全体と値。
    pub fn headers(&self) -> &[(String, String)];
}

/// 組を断る理由（名前はエージェントが渡した綴りのまま）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairError {
    UnusableName(String),
    HasPrefix(String),
    Duplicate(String, String),
    LineBreak(String),
}

/// 組つきのイベントの名前・出どころ・組（`EventId::PassThru` の中身）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassThruId { pub name: String, pub origin: RequestOrigin, pub pass_thru: PassThru }

impl PassThruId {
    /// 送出の檻が使う最後の守り。名前が空でなく、名前・Reference・組のどれにも、行を切る字が無いこと。
    pub(crate) fn is_sendable(&self, references: &[String]) -> bool;
}

/// 応答から読んだ事実。SHIORI の回り役が書き、殻が取り出す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerFacts {
    /// `status` は 3.0・2.x では応答の番号、SHIORI4 の負の状態ではその負の数。
    Answered { status: i32, headers: Vec<(String, String)>, is_error: bool },
    /// 状態の番号が読めない。
    Unreadable,
}
```

- **使える名前**: 1 字以上で、全部の字が `!`（0x21）から `~`（0x7E）までに在り、`:` を含まない（要件 3.1）。
- **調べる順**: 組を渡された順に見て、1 組ごとに 使えない名前 → 頭つき → 前の名前との重なり → 値の改行 の順に調べ、最初の誤りを返す。`serde_json` のオブジェクトはキーの順に並ぶので、同じ引数には同じ誤りを返す。
- **値**: CR・LF・NUL（今の `LINE_BREAKERS`）だけを断り、ほかは書き換えない（要件 3.5）。
- **2 段の守り**: 1 段目は `new` で、通らなければ値が作れない。2 段目は送出の檻で、`is_sendable` が、名前が空でないことと、行を切る字（CR・LF・NUL）が無いことだけをもう一度見る。破れていれば、今の `EventId::Sstp` と同じく `event_id_not_allowed` を残して送らず、ゴーストは内部の失敗として終わる。`new` を通った値では起きない。Reference と違い、取り除いて送ることはしない（要件 3.4）。
- 頭の文字列と `has_prefix` は、持ち主から引く。外へは文字列を出さず、`PassThru::mcp(pairs)` を公開する。中で `PassThru::new(MCP_PASS_THRU, pairs)` を呼ぶ。

#### CarryCall

```rust
pub trait ShioriBackend {
    /// 組つきの GET。既定は [`Self::get_with_headers`] を呼び、値が在れば 200、無ければ 204、
    /// `ShioriError::Status` ならその番号とし、見出しは空にする。
    fn get_carrying(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<CarriedReply, RequestError> { /* 既定 */ }
}

/// 組つきの GET を 1 件送り、事実を置き場へ書いてから、ふつうの GET と同じ結果を返す。
fn carry_call(
    backend: &mut dyn ShioriBackend,
    id: &EventId,
    pass_thru: &PassThru,
    references: &[String],
    status: Option<&str>,
    probe: &ShioriProbe,
) -> ShioriOutcome;
```

`ShioriProbe` に足す手:

```rust
/// 組つきの往復の事実を書く（SHIORI の回り役だけが、返事より先に呼ぶ）。無ければ `None` で上書きする。
pub(crate) fn set_answer(&self, facts: Option<AnswerFacts>);
/// 事実を取り出して空にする（kanade の殻だけが、返事の後に呼ぶ）。
pub(crate) fn take_answer(&self) -> Option<AnswerFacts>;
```

- `handle_call` は引数に `probe` を足し、`EventId::PassThru` の GET だけを `carry_call` へ回す。ほかの GET と NOTIFY は今の行のままにする。`handle_call` を直に呼ぶテストは無い。
- `ShioriOutcome` への写しは、今の GET の腕と `carry_call` が同じ関数を使う。`SecurityLevel` の読みとエラーの写しも同じになる。
- **事実の決め方**:

| `get_carrying` の結果 | 書く事実 |
|---|---|
| `Ok` | `Answered`。`is_error` は `result.is_err()` |
| `Err(Shiori(Abi { status }))` | `Answered { status, headers: [], is_error: true }` |
| `Err(Shiori(Parse))` | `Unreadable` |
| ほかの `Err` | `None` |

- **見出しの分け方**: `pass_thru.prefix()` で始まる物を `headers` に入れる。残りが 1 つでも在れば、DEBUG の `pass_thru_other_route`（欄は `id` と `names`）を 1 件残す。値は記録に載せない（要件 4.7）。
- `--option dontloadmodule` の `EmptyShiori` は既定の手のままで、`status=204 headers=0` と答える。

#### ScheduleAsk

```rust
/// MCP の `query_shiori` が頼むイベントの応答の送り手の名。
pub(crate) const QUERY_SHIORI_TOOL: &str = "query_shiori";

pub(crate) struct SstpAsk {
    // 今の欄はそのまま
    /// 要求に付ける組。`Some` なら応答の事実も読む（空の組でも `Some`）。
    pub pass_thru: Option<PassThru>,
}

impl SstpAsk {
    /// MCP の `query_shiori` の頼み。
    pub(crate) fn mcp_query(pass_thru: PassThru) -> Self;
}
```

- `on_notify` は、`ask.pass_thru` が `None` なら今の `events::sstp_notify` を、`Some` なら同じファイルの関数で `EventId::PassThru` の GET を組む。組は `ask` から取り出して `EventId` へ移す。`EventId` の控え（`NotifyStage`・`reply_source`・翻訳の出どころ）には組の写しが残るが、要求にもログにも使わない。
- `on_notify_reply` の分岐は変えない。`strict` は `None`、`nobreak`・`notranslate` は偽、`ticket` は `None` で、`raise_event` で `strict` を省いたときと同じになる。
- **記録**（要件 5.6）: `sstp_notify_sent`・`sstp_notify_talk` に欄 `tool` を足す。値は送り手の名前（`raise_event`・`query_shiori`）で、post では空にする。`sstp_notify_sent` には組の数 `pass_thru` も足す。`areka::log::script` の語（`Ghost:<イベント名>`）は、文書とテストが固定しているので変えない。

#### QueryShell

```rust
// msg.rs
pub enum KanadeMsg {
    /// 組を添えて外から頼まれたイベント（MCP の `query_shiori`・GET）。許可の表を通さない。
    SstpQuery(SstpQuery),
}
pub struct SstpQuery {
    pub event: String,
    pub references: Vec<String>,
    pub pass_thru: PassThru,
    pub reply: ReplySender<SstpQueryOutcome>,
}

// sstp.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SstpQueryOutcome {
    Answered(QueryAnswer),
    /// 応答の状態の番号が読めない。
    Unreadable,
    /// 起動・終了・切替の手順の途中で送らなかった。
    NotAccepted,
    /// 往復が失敗した、またはこの依頼の処理の中で kanade が止まった。
    Failed,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryAnswer {
    pub status: i32,
    /// 応答の運ぶ見出し（名前の全体と値・現れた順）。
    pub headers: Vec<(String, String)>,
    pub is_error: bool,
    /// 再生を始めた台本（SHIORI が返したまま・翻訳の前）。
    pub script: Option<String>,
}

// actor_sstp.rs
pub(crate) fn query_input(state: &State, query: SstpQuery, probe: &ShioriProbe) -> (Input, SstpReply);
pub(crate) fn fold_error_response(method: &'static str, id: &EventId, outcome: ShioriOutcome)
    -> (ShioriOutcome, Option<Folded>);
```

- `query_input` は `notify_accepted` で受け付けを控え、`Input::SstpNotify` を返す。`SstpReply::Query` は返信端・受け付け・置き場の写しを持つ。
- **返事の決め方**（`answer` の新しい腕。上から順に見る）: 止まった → `Failed`／受け付けなかった → `NotAccepted`／往復が無い → 今の `sstp_notify_no_round_trip` の `warn!` と `NotAccepted`／往復が失敗 → `Failed`／事実が `Unreadable` → `Unreadable`／事実が `Answered` → `Answered`（台本は `FirstReply::Script` のとき `Some`）／事実が無い → `warn!`（`sstp_query_no_facts`）と `Unreadable`。
- どの道でも、先に `take_answer` を 1 回呼んで置き場を空にする。
- 翻訳の往復で通信が切れると、データが届いていても `Failed` になる。`raise_event` と同じ扱いである。

### MCP とアプリの層

#### ArgumentCheck

- `matches_type` に `"object" => value.is_object()` を足す。
- 欄に `additionalProperties.type` が在り、値のどれかが合わなければ、`argument <名前> must be object of <型>` を返す。`array of <型>` と同じ書き方である。
- `passthru` の誤りは次の 2 つになる: `argument passthru must be object`・`argument passthru must be object of string`。`"passthru": null` は、ほかの任意の引数と同じく省略とみなす。値の `null` は文字列でないので断る。
- SSP と同じ 10 本の定義には `object` の欄が無いので、今の検査の結果は変わらない。

#### QueryTool

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub event: String,
    pub references: Vec<String>,
    pub passthru: Vec<(String, String)>,
    pub ghost_name: Option<String>,
}

/// 答えの本文を組む。`is_error` なら `NG:`・`isError: true`。
pub fn render(status: i32, headers: &[(String, String)], is_error: bool, script: Option<&str>) -> ToolOutcome;
```

- `render` は、1 行目・見出し 1 つにつき JSON の 1 行・（在れば）`Script: ` の行を CR LF でつなぐ。JSON は `serde_json` が作るので、値に制御文字や引用符が在っても 1 行に収まる。
- 定義の英文（要件 6.1 の 5 点を含む）:

  - `title`: `Query Ghost Data via SHIORI Event`
  - `description`: `areka's own tool (SSP does not have it). Sends a SHIORI event to a ghost like raise_event, and returns the data the ghost puts in its response headers. Each passthru pair is sent as a request header X-MCP-PassThru-<name>. The result starts with a status line, followed by one JSON line per X-MCP-PassThru-* response header. Only ghosts written to support X-MCP-PassThru-* answer with data; for other ghosts headers=0. If the ghost also returns a script, it is played and interrupts the current talk; a ghost that returns only headers stays silent. If this tool times out, the event may still have reached the ghost and it may talk later.`
  - `event`: `SHIORI event ID that the ghost answers (e.g. OnAgentQuery)`
  - `references`: `Optional: Reference0, Reference1, ... of the event`
  - `passthru`: `Optional: data for the ghost. Each key is the part of the header name after X-MCP-PassThru- (printable ASCII without spaces and colons); each value is a string without line breaks`
  - `ghost_name`: ほかのツールと同じ文

- 指示文の 6 文目: `query_shiori is another areka-only tool that SSP does not have: it sends a SHIORI event with your data to a ghost and returns the data in the X-MCP-PassThru-* headers of the response, which only ghosts written to support them provide; a script the ghost returns is played and interrupts the current talk, and after a timeout the event may still have reached the ghost and make it talk later.`
- help の 1 行: `ゴーストへデータを添えてイベントを送り、応答のヘッダに入ったデータを受け取る（X-MCP-PassThru- に対応したゴーストだけが答える。台本が返ると再生する）`

#### QueryHandler

検査の順は、`validate_notify`（`raise_event` と同じ文）→ `PassThru::mcp(…)` である。どちらかで断ったら kanade へ何も送らない。断る文は次のとおり。名前は Rust の `{:?}` で引用符を付け、制御文字を逃がす。

| 誤り | 文 |
|---|---|
| `UnusableName` | `NG:passthru name "<名前>" is not usable: use one or more printable ASCII characters without spaces and colons` |
| `HasPrefix` | `NG:passthru name "<名前>" must not include the prefix X-MCP-PassThru-: pass only the part after it` |
| `Duplicate` | `NG:passthru names "<先>" and "<後>" are the same except for letter case` |
| `LineBreak` | `NG:passthru value of "<名前>" contains CR, LF or NUL` |

- 依頼と返事は `ask_kanade` を使い、文言の部品は `raise_event` と同じ `NOT_NOW`・`UNAVAILABLE` を使う。記録の名前は `mcp_query_shiori_unavailable`・`_kanade_gone`・`_reply_dropped`・`_not_accepted`・`_failed` とする。
- `Unreadable` は `NG:the ghost returned an unreadable response.` と答える。
- **`dispatch` の直し**（`crates/areka/src/mcp/mod.rs` の 93 行）: 送らない時に記録する名前の `match` に `ToolCall::QueryShiori(args) => Some(args.event.clone())` を足す。あわせて `_ => None` をやめ、残りの種類を全部書き並べる。次にツールを足す人は、この腕の書き忘れをコンパイルで知る。
- 書き忘れを捕まえるテストは `ghost_swap_tests.rs` に足す（隠れていて台本が順番待ちのゴーストへ `query_shiori` を送ると、断られ、kanade に何も届かず、記録にイベント名が残る）。

## Error Handling

| 分類 | 例 | 答え | 記録 |
|---|---|---|---|
| 引数の型 | `passthru` が文字列 | JSON-RPC `-32602` | DEBUG（今の 1 行） |
| 引数の中身 | 名前に空白・値に改行 | `NG:`・SHIORI を呼ばない | 橋の DEBUG |
| 宛先 | 居ない・受け付けない | `raise_event` と同じ `NG:` | `raise_event` と同じ形 |
| ゴーストのエラー応答 | 400・500・負の状態 | `NG:status=…`・データも返す | WARN `shiori_error_response`（今のまま） |
| 読めない応答 | 1 行目が壊れている | `NG:the ghost returned an unreadable response.` | ERROR `shiori_response_unreadable`（今のまま） |
| 事実が無い | 置き場のつなぎの不具合 | 同上 | WARN `sstp_query_no_facts` |
| 通信の失敗 | 補助のプロセスが落ちた | 宛先が居ないときと同じ | 今のまま |

この spec が足す記録には、組の値とデータのヘッダの値を載せない。名前と数だけを載せる。今の記録のうち、値に触れるのは次の 2 つである。

- 橋の `call`（`crates/areka-mcp/src/tools/bridge.rs`）は、`isError: true` の本文を全部 DEBUG に残す。エラー応答ではデータのヘッダの値も載ってしまうので、**本文の最初の CR LF までだけを残す**ように直す。CR LF の入った `NG:` の本文を返しうるツールは、見た限り、呼び手が改行入りのエイリアスの行を渡したときの `set_property` だけである。このときも、答えの本文は全文のまま変わらない。
- `shiori_request` の TRACE は Reference の値を残す。`raise_event` と同じ今の動きなので変えない。組は載らない。

## Testing Strategy

どれも、実物の SHIORI と窓を使わない（要件 7.1）。

### 線の層（`areka-shiori-client`）
1. 3.0・SHIORI4・2.x（`GET Sentence`・`GET String`・`TRANSLATE`）の要求で、`ID`・`Event`（`TRANSLATE` では `Sender`）の直後に、与えた名前と値の行が出る。`extra` が空なら今のバイト列と同じになる（2.1、2.2、2.5、7.2）。
2. 同じ 3 つの話し方の応答から、見出しが現れた順・応答の綴りで集まる。大小の違う頭・同じ名前 2 つ・値の頭の空白・全角の空白・空の値・204 を含める（4.1、4.2、4.8、7.2）。
3. Shift_JIS の相手で、組の値の表せない文字が数値文字参照になり、置き換えた数に入る（2.4）。
4. `has_prefix` の表（頭より短い名前・多バイトの文字・大小）（4.2）。
5. `carried_reply`: 200・204・404・503・400・500・200＋`ErrorLevel`（`Value` の在る物と無い物を別の行にする）で、`status` が番号のまま残り、`result` が `map_get_reply` と同じになる（4.3、4.4）。

### 進行の層（`areka-kanade`）
6. `PassThru::new` の表: 使えない名前 6 種（空・空白・`:`・制御文字・日本語・DEL）、頭つき（大小違い）、大小だけ違う重なり、値の CR・LF・NUL。通る側はバイト値 1・空・前後の空白・`!`・`~`（3.1〜3.5）。
7. `PassThru::new` に `X-MCP-PassThru-` と `X-SSTP-PassThru-` を渡し、要求の見出しと `carry_call` の分け方が頭に従って入れ替わる（2.6、2.7）。
8. `is_sendable` は、行を切る字の在る組を断る（壊れた `PassThru` は欄が公開されていないので、`pass_thru.rs` の子の `pass_thru_tests.rs` で直に組む）。同じテストから往復の関数を呼び、檻は `event_id_not_allowed` を残し、何も送らない（3.4 の 2 段目）。
9. `carry_call`: 事実の決め方の表の 4 行・返さなかった名前の DEBUG がちょうど 1 件・在るべき頭だけなら 0 件・通信の失敗で前の事実が消える（4.4、4.7、4.11、4.12）。既定の `get_carrying` が、値あり → 200、値なし → 204、`ShioriError::Status` → その番号を返し、見出しを空にする。
10. 本物の回り役（`spawn_shiori_actor`）と偽の `ShioriBackend`、`spawn_kanade_translating` を同じ置き場でつなぎ（置き場まで分け合う先例は無いので、このファイルに起動の道具を新しく書く。`actor.rs` の中の `raise_reply_tests` の道具には手が届かない）、次を確かめる。
    - 台本と見出し → `Answered`・台本つき・再生の開始が 1 つ・返る台本は翻訳の前（4.5、5.1）。
    - 見出しだけの 204 と空の 200 → 再生の開始が 0・翻訳を送らない（5.2、5.3）。
    - GET は 1 回で、`OnTranslate` の要求に組が付かない（1.3、2.3）。
    - 要求の `Sender` などが、同じ引数の `SstpNotify` と等しい（1.4）。
    - `username` へ台本が返ると再生する（5.4）。
    - 続けて `SstpNotify` を送り、応答に `X-MCP-PassThru-*` が在っても `SstpNotifyOutcome` に足されない（5.5）。
    - 起動の前は `NotAccepted`、通信の失敗は `Failed`（4.9）。
    - 組つきの要求を続けて 2 回送り、1 回目の見出しが 2 回目の答えに混ざらない。
    - 返事の受け手を落としてから送っても、返った台本の再生は始まり、kanade は止まらない（4.10 の「取り消さない」。先例は `actor_sstp_tests.rs` の `dropped_reply_receiver_still_plays_and_keeps_running`）。
11. 置き場をつながない殻へ送ると、`Unreadable` と `warn!` が 1 件になる。
12. `sstp_notify_talk` の欄 `tool` が、2 つのツールで違う（5.6）。

### MCP とアプリの層
13. 14 本・14 本目の名前・先頭の 13 本の定義と並びが今と同じ・指示文の 6 文（1.1、1.2、6.1）。help の 1 行は、`OWN_TABLE` を回る今の `help_tests.rs` が新しいツールも見る（6.2）。全文の控え `help_snapshot_tests.rs` と、影響の段の表を見る `tools_impact_doc_tests.rs` も、行を足して緑にする。
14. 実ソケットで、`passthru` がオブジェクトでない・値が数・値が `null` → `-32602` と文（1.5）。
15. `render` の本文を逐語で固定する。要件の例・エラー応答・台本と見出しの両方・値に改行と引用符と `:`・見出し 0 件（4.1、4.3〜4.6）。
16. 断る 4 種と `event`・`references` の誤りで、kanade に何も届かず、文が表のとおりになる（3.1〜3.4、3.6）。
17. `SstpQueryOutcome` の 4 種 → 答えの文。`Failed` は `ghost_name` の有無で 2 通り（4.9、4.11）。
18. 隠れているゴーストへの依頼が断られる（4.9・`dispatch` の腕）。
19. 時間切れは `raise_event` と同じ橋を通る。上限を縮めた橋で `query_shiori` を呼び、`NG:` の文を確かめる（4.10）。橋の記録は、CR LF の在る `NG:` の本文なら 1 行目だけ、無い本文なら今と同じ全文を残す。

### 本番と同じつなぎ（`areka-ghost`）
20. 台本どおりに答える SHIORI（`ScriptedShioriBackend`）で起動し、`SstpQuery` が `Answered { status: 200, .. }` を返す。`runtime.rs` が別の置き場を渡すと `Unreadable` になり、赤になる。

### 実機の確かめ（Windows・実装の後）

**検体**: 文書か辞書の上で要求と応答の両方を扱える 4 つの SHIORI の全部で確かめる。どれも検体のゴーストがリポジトリに在り、取り寄せは要らない。

| SHIORI | 元の書庫（`vendors/sample_ghost/`） | 話し方 | 自作の台本を置く所（写しの `ghost\master\` の下） |
|---|---|---|---|
| pasta | `emo2.nar` | SHIORI/3.0 | `scripts\main.lua`（emo2 は持たないので上書きにならない） |
| YAYA | `claudia.nar`（全体が Unlicense） | SHIORI/3.0 | `dic\normal\mcp-probe.dic`（`yaya.txt` の `dicdir, dic/normal` が読む） |
| 里々 | `R_POST_and_KOMAINU.nar` | SHIORI/3.0 | `dic-mcp-probe.txt` |
| 華和梨 7.4 | `dot_sakura.nar` | SHIORI/2.x | `mcp-probe.txt`。写しの `kawari.ini` に `dict : mcp-probe.txt` を 1 行足す |

- pasta は、要求の見出しを読む `act.req.dic`（`pasta:lua/shiori-events:reg`）と、204 と 200 の両方に見出しを足す `RES.no_content(dic)`・`RES.ok(value, dic)`（`pasta:lua/shiori-events:res`）が文書に在るので、期待どおりに動く見込みが最も高い。**要件 7.4 の 2 つは pasta で必ず満たす。**
- YAYA は、辞書の `var.req.key`・`var.req.rawvalue` で読み、`SHIORI3FW.PushAdditionalReturn` で返す。どの応答にも `SHIORI3FW.GetAdditionalReturns` が付くので、204 でも残る見込みである（`shiori3.dic` を読んだ）。
- 里々は、（X-MCP-PassThru-Command）で読み、`＄返信ヘッダ「X-MCP-PassThru-Result」` で返す。204 に見出しが残るかは文書に無いので、ここで測る。
- 華和梨は、文書（`kawari:shiori/system-entries`）が書くのが Phase 8 で、検体は 7.4 である。7.4 が任意の見出しを読めるか・返せるかは**分かっていない**。SHIORI/2.x の実機での往復（要件 2.5）を見られる検体はこれだけなので、必ず試す。
- 里々・YAYA・華和梨が答えられなくても、areka の送った要求と受けた応答に誤りが無ければ、この spec の不合格にはしない。「この SHIORI は返せない」という結果を表に書く。areka の側の誤りなら直す。

**置き方**: 書庫を `target\` の下へ展開した写しに、自作のファイルを足す。`doc/` の下の名前は小文字・数字・`-`・`.` だけにする（`log-capture-kit` の `doc_tree_guard_test` が見張る）。SHIORI がその名前で読まないときは、写しに置くときだけ名前を変える。リポジトリに置くのは自作のファイルだけで、権利はリポジトリと同じ MIT とする。改変したゴーストはコミットせず、配らない。

pasta の台本（ほかの 3 つも、同じ 3 つのイベントに同じ見出しで答える。エラー応答を作る手段が無い SHIORI では `OnMcpProbeError` を省き、省いたと記録する）:

```lua
-- doc/ssp-mcp/query-shiori-probe/main.lua
local REG = require("pasta.shiori.event.register")
local RES = require("pasta.shiori.res")

local function data(act)
    return {
        ["X-MCP-PassThru-Result"] = "受け取った値=" .. (act.req.dic["X-MCP-PassThru-Command"] or "(なし)"),
        ["X-SSTP-PassThru-Hidden"] = "返らないはず",
    }
end

REG.OnMcpProbeData = function(act) return RES.no_content(data(act)) end
REG.OnMcpProbeTalk = function(act) return RES.ok("\\0データも返すよ。\\e", data(act)) end
REG.OnMcpProbeError = function(act) return RES.err("probe", data(act)) end
```

**確かめること**: `passthru: {"Command":"status"}` を付けて呼ぶ。

| イベント | 期待する答え | 見る物 |
|---|---|---|
| `OnMcpProbeData` | `OK:status=204 headers=1; the ghost returned no script.` と `Result` の行 | 喋らない・流れているトークが切れない（7.4 ⑴） |
| `OnMcpProbeTalk` | `OK:status=200 headers=1; …being played.`・`Result` の行・`Script: ` の行 | 喋る（7.4 ⑵） |
| `OnMcpProbeError` | `NG:status=500 headers=1; the ghost returned an error.` と `Result` の行 | 喋らない |

どれも `X-SSTP-PassThru-Hidden` は答えに出ず、DEBUG に名前が 1 件残る。4 つの SHIORI で同じ表を埋める。結果は `areka-tools.md` の SHIORI ごとの表へ書く。蒼空と湊は検体が無く、任意の見出しを返す手段も文書に無いので、確かめていないと名前を挙げて書く（要件 7.5）。

## 測る値と仮の答え

この spec の文書を作った環境は Linux で、Windows の組み立てもテストも動かしていない。次は**まだ確かめていない**。1〜3 はコードを書く前に測れる（3 は読む側と起動だけ）ので、タスクの先頭に置く。

| # | 測る値 | 仮の答え | 測り方 | 外れたら直す所 |
|---|---|---|---|---|
| 1 | emo2 の写しに `scripts\main.lua` を足して起動するか | 起動する。pasta の文書は、この場所をゴーストの作者が書く所としている | 写しに台本を置き、今の areka で起こして、起動の挨拶とログの誤りの有無を見る | 台本を `dic\` の `.pasta` ファイルの Lua の塊へ移す。だめなら、要件 7.4 の 2 つを満たす検体を YAYA の `claudia` に替える。本番のコードは変わらない |
| 2 | pasta が、知らない名前の要求の見出しを `act.req.dic` に綴りのまま入れるか | 入れる（`pasta:internals/shiori` に「どのヘッダも dic[ヘッダ名] に入る」と在る） | 今の areka は組を送れないので、`act.req.dic["SecurityOrigin"]` など、areka が送っていて pasta が個別に読まない見出しで確かめる | 検体の台本で、小文字の綴りも引く |
| 3 | YAYA・里々・華和梨の写しが、辞書を足しても起動し、見出しを読んで返す書き方が通るか | YAYA と里々は通る。華和梨 7.4 は分からない | 辞書の書き方と起動は、コードを書く前に見る（読む側は今も届く `Sender` などで試す）。返す側は実装の後の実機の確かめで見る | 検体の辞書の書き方。どうしても返せない SHIORI は、その結果を表に書く。本番のコードは変わらない |
| 4 | トークごとの確保を数えるテスト（`alloc_talk_*`）の数が変わらないか | 変わらない。一致する見出しが無ければ `Vec` は確保しない | 線の層の変更の直後に、そのテストだけを走らせる | `ParsedResponse::pass_thru` を集める所。頼まれたときだけ集める引数を `read_header_fields` に足す |
| 5 | 書き換えないと決めたテストが、そのままコンパイルして緑になるか | なる。種類を足す型（`KanadeMsg`・`EventId`）を網羅で分けるテストは見つからなかった | 各タスクの終わりに、触ったクレートのテストを走らせる | 1 つでも書き換えが要れば、直す前に開発者へ報告する（要件 7.3） |

どれが外れても、段の分け方と公開する型は変わらない。

## ほかの spec との順

- **`shiori-capability-notify`**（設計とタスクが `main` に在る）: 突き合わせのテストが `EventId` の全種類と `ParsedResponse` の全欄を挙げる。後に実装する方が次を行う。
  - この spec が後: `KnownHeader` に「頭だけ一致すればよい」印を足し、要求の `X-MCP-PassThru-`、応答の `X-MCP-PassThru-`・`X-SSTP-PassThru-` の 3 行を `announced: false` で置く。`EventId::PassThru` の値と、`pass_thru` の欄の割り当てを足す。突き合わせも直す: 読む見出しの等しさの確かめ（`eq_ignore_ascii_case("…")` の名前を集める物）からは印の付いた行を外し、代わりに `PASS_THRU_PREFIXES` と等しいことを確かめる。`extra_headers()` の名前は、印の付いた行とだけ頭で比べる。
  - 同 spec が後: 同じ 3 行と印を、同 spec が表を作るときに入れる。同 spec の「要る spec が `KnownHeader` に足す」は、この spec が先に在るときは表がまだ無いので、表を作る側が入れる。受け手の `shiori-capability-notify` の設計にはまだこの取り決めが無いので、この spec の実装の文書のタスクで、同 spec の `design.md`（まだ `completed/` に無い場合）にこの行と上の突き合わせの直しを書き足す。
- **`balloon-markers`**: 後に入る方が、`SstpAsk::mcp_query` の `show` を `None` にする（`raise_event` と同じ）。
- **`sakura-time-critical`**: `accepts` を通るので、`query_shiori` も `raise_event` と同じく区間の中で割り込める。合わせる行は無い。
- **`shiori-error-level-keep-value`**: 着地すると、200 で `Value` と `ErrorLevel` が在る応答は `OK:` になる。`Value` の無い応答はエラーのままである。この spec のコードは直さない。
- **同じウェーブに置かない**: `areka-tools.md` を触る `check-script-arg-checks`・`range-choice-tag`・`zorder-property`・`shell-tooltip`・`timer-raise-directives`・`click-wait-tag`（後の 3 つは `actor.rs` も触る）と、`client.rs`・`real.rs` を触る `shiori-error-level-keep-value`。

## タスクの順

1. 「測る値と仮の答え」の 1〜3 を測る。
2. 線の層: 頭の一覧・書く・集める・`get_carrying`。値 4 をここで測る。
3. 進行の層: `PassThru`・`EventId::PassThru`・置き場・`carry_call`。`EventId` の種類を足すと `actor.rs`・`request_origin.rs` のコンパイルが止まるので、`fold_error_response` の移動と同じタスクで直す。
4. 殻と運行表: `SstpQuery`・`mcp_query`・返事・記録の欄。`areka-ghost` のつなぎのテスト。
5. MCP の層: `check.rs`・定義・`OWN_TABLE`・指示文。`ToolCall` に種類を足すと `areka` の `dispatch` のコンパイルが止まるので、6 と同じタスクにする。
6. アプリの層: `query_shiori.rs`・`dispatch` の 2 か所。
7. 文書と台帳。`shiori-capability-notify` が未実装なら、同 spec の設計への書き足しもここで行う。
8. 実機の確かめと記録。

2 が終われば、5 の `check.rs` と `render` は 3・4 と並べて進められる。

## 決めたこと（2026-12-23 の設計の話し合い）

要件の K1〜K12 はそのまま使う。設計の議題は、次のように決めた。

1. 応答の事実は `ShioriProbe` の置き場で渡す（D1）。research.md の推し（R4）は採らない。
2. 応答は在るのに事実が無いとき（つなぎの不具合）は、読めない応答と同じ文で答え、`warn!` を 1 件残す。
3. 組を断る 4 つの文と、`argument passthru must be object`・`argument passthru must be object of string` の文面は、この設計のとおりにする。
4. 実機の検体は pasta・YAYA・里々・華和梨の 4 つにする。要件 7.4 の合否は pasta で決め、ほかの 3 つが返せないときは結果を記録する。
5. `shiori-capability-notify` とは、後に実装する方が見出しの表を合わせる。この spec が先なら、同 spec の `design.md` へ書き足すことを、この spec の実装のタスクに入れる。
6. 台帳の `X-SSTP-PassThru-*` の 2 行の `owner` は空のままにする（2026-12-27）。2 行を対応済みにするのは `sstp-receive` なので、担当は同 spec が実装のときに登記する。
