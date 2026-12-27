# Design Document: shiori-capability-notify

## Overview

**Purpose**: ゴーストの作者と SHIORI の作者へ、areka が送る・読む拡張の見出しを、起動の台詞より前に `capability`（[NOTIFY]）で知らせる。

**Users**: SHIORI/3.0 と SHIORI4 の辞書・SHIORI の作者。見出しを足す areka の開発者は、一覧の直し忘れをテストで知る。

**Impact**: 起動の並びに通知が 1 つ増える。見出しの読み書き、ほかのイベントの順と中身は変えない。

### Goals
- SHIORI を読み込むたびに、`OnInitialize` の直後に `capability` を 1 度送る。
- 送る中身を 1 つの表から作り、表と実物がずれたらテストを赤にする。
- SHIORI/2.x の相手へは送らない。

### Non-Goals
- 今読んでいない見出し（`Marker` など）の対応。
- `ErrorLevel` の付いた 200 の応答で台詞が消える不具合の直し（`shiori-error-level-keep-value`）。
- `basewareversion` を送る時点の変更と、`ownerghostname` などまだ送っていない通知。

## Boundary Commitments

### This Spec Owns
- 見出しの表（`areka-shiori-client` の `capability.rs`）。載せる見出しと載せない見出しの両方を持つ。
- `capability` の組み立て（`areka-kanade` の `events_baseware.rs`）と、起動の相 `BootCapability`。
- 表と、要求・応答の実物との突き合わせのテスト。
- 2.x の相手へ `capability` を送らない決まり。
- 網羅台帳の `capability` の行と、`doc/compat-architecture.md` の該当の記述。

### Out of Boundary
- `shiori3.rs`・`shiori4.rs` の見出しの読み書き。この spec はテストから読むだけで、本番の行を変えない。
- 応答のエラーの扱い、文字コードの交渉、SHIORI/2.x の見出しの対応表。
- `actor.rs` の往復と記録。今の仕組みをそのまま使う。

### Allowed Dependencies
- 向きは `areka-shiori-client` → kanade の `schedule/events_baseware.rs` → `schedule/boot.rs`。逆向きの参照は作らない。
- kanade の本番のコードで通信の型を引いてよいのは、今までどおり `shiori/real.rs` だけ。`announced_references` は `events_baseware.rs` が持ち主から引く。
- 新しい外部クレートは足さない。

### Revalidation Triggers
- 要求に見出しを足す、応答から読む見出しを足す（`areka-script`・`balloon-markers`・`mcp-shiori-query` など）: 表に 1 行足す。
- `EventId` に種類や欄を足す: 突き合わせのテストに、その種類の値を 1 つ足す。
- 起動の並びか `Phase` を変える: `awaits_reply` と起動の並びのテストを見直す。
- SSP で測った中身が仮の答えと違う: 下の「測る値と仮の答え」のとおり直す。

## Architecture

### Existing Architecture Analysis

- ふつうの起動・切り替え・呼び出し・ネットワーク更新・読み直しの全部が、`boot_start` → `Phase::BootInit` を 1 回通る。送る所はここ 1 か所で足りる。
- 状態機械へ戻る結果は、1 つのバッチにつき最後の往復の 1 つだけである。`OnInitialize` と同じバッチに `capability` を並べると、`OnInitialize` の失敗が消える。このため相を 1 つ足す。
- `awaits_reply` は `matches!` で書いてあり、相を足し忘れてもコンパイルが通る。足し忘れると、通信の失敗で起動が止まったままになる。
- `crates/areka-kanade/src/schedule/events.rs` は 1,000 行で、上限に達している。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Table[capability.rs header table] --> Builder[events_baseware.rs]
    Builder --> Boot[boot.rs BootCapability]
    Boot --> Actor[actor.rs round trip]
    Actor --> Codec[shiori3.rs and shiori4.rs]
    Actor --> V2[shiori2.rs not sent]
    Tests[matching tests] --> Table
    Tests --> Codec
```

**主な決め**

| 決め | 理由 | 採らなかった案 |
|---|---|---|
| 表・組み立て・送出を 3 つのファイルに分ける | 今の相の仕組みがそのまま効き、`events.rs` の行数も減る | 今のファイルを広げる案は `events.rs` に入らない。相を足さない案は、失敗を状態機械へ返す道を別に作ることになる |
| 読む見出しは、ソースの文字の検査と型の分解で確かめる | 本番の読み手に触らない | 読み手を表から動かす案は、「見出しの読み書きは変えない」に近づく |
| 追加の見出し（`extra`）は kanade のテストで確かめる | 名前を決めるのが kanade である | 表に `Tag` を書くだけの案は、後から足した名前を見つけられない |
| `events.rs` から `baseware_version` を移し、同じ名前で再び公開する | 呼び手を直さずに行数を減らせる | 許可の表ごと移す案は、台帳と多くの brief の記述を直すことになる |

### Technology Stack

今の `areka-shiori-client` と `areka-kanade`（Rust 2024）だけを使い、依存は足さない。

## 測る値と仮の答え

どちらも Windows が要り、**まだ測っていない**。2 つともコードを書く前に測れるので、タスクの先頭に置く。結果は `research.md` に書く。どちらが外れても、ファイルの分け方と相の作りは変わらない。

| 測る値 | 仮の答え | 測り方 | 外れたら直す所 |
|---|---|---|---|
| SSP が `capability` に並べる見出しの種類・綴り・順 | SSP の並びから areka が扱わない見出しを除くと、要件 2.1 の 6 つとその順になる | SSP で SHIORI/3.0 のゴースト（前の測りで記録が取れた `emily4`）を起こし、`ssp_shiori_log.txt` の `ID: capability` の Reference を全部写す。SSP の版も書く | `capability.rs` の表の行（`announced`・並び・綴り）と、`capability_tests.rs` の 6 つの期待値。`requirements.md` の 2.1・2.4 と決め 2 |
| 里々が `capability` を受けた後の、辞書のエラーの出し方 | `response.errorlevel` を載せれば今と同じ（応答の見出しで返す）。載せずに送るとダイアログを出す | 今の areka で、里々の検体の写しの辞書に台本 `\![notify,capability,…]` を書いて流す（外から流すと `SecurityLevel` が `external` になりうるため）。`response.errorlevel` を含む並びと含まない並びで、エラーの出る辞書の応答とダイアログの有無を比べる | 載せてもダイアログが出る、または応答が返らないときは、実装へ進まず開発者に報告する（決め 4 の決め直し）。直す所は表の 2 行と、同じ期待値 |

SSP の並びに areka が扱わない見出しが在っても載せない（要件 2.5）。SSP が拡張でない見出しも並べていて、areka がそれを扱うなら、その行の `announced` を `true` にする。

## File Structure Plan

パスは 2026-12-23 の作業木で在ることを確かめた（「新」を除く）。行数の上限は 1 ファイル 1,000 行。

### 新しいファイル

```
crates/areka-shiori-client/src/
├── capability.rs              # 見出しの表と、載せる見出しの文字列
└── capability_tests.rs        # 表と、要求・応答の実物の突き合わせ
crates/areka-kanade/src/schedule/
├── events_baseware.rs         # baseware_version（移す）と capability の組み立て
└── events_baseware_tests.rs   # capability の形
```

### 変えるファイル（本番）

- `crates/areka-shiori-client/src/lib.rs` — `pub mod capability;` と冒頭の一覧の 1 行。
- `crates/areka-shiori-client/src/shiori2.rs` — `route` の送らない行に `capability` を足す。
- `crates/areka-kanade/src/schedule/events.rs` — `baseware_version` を外して再び公開する。許可の表に 2 行（URL と名前）、冒頭の Reference の表に 1 行足す。増減の見込みは差し引き 10 行ほどの減り。
- `crates/areka-kanade/src/schedule/types.rs` — `Phase::BootCapability`。
- `crates/areka-kanade/src/schedule/mod.rs` — `pub mod events_baseware;`、`phase_label`・`is_live_phase`・`dispatch_phase`・**`awaits_reply`** に新しい相。
- `crates/areka-kanade/src/schedule/boot.rs` — `BootInit` の次を `BootCapability` にし、その応答の腕で `username` を問う。
- `crates/areka-kanade/src/lib.rs` — `events` の公開面に `capability`。
- `crates/areka-ghost/src/shiori_wiring.rs` — 注記だけ。既定の `Charset` を名乗る要求を 3 本から 4 本に直し、並びに `capability` を足す。

### 変えるファイル（テスト）

**偽の SHIORI**。台本に `capability` が無ければ `Ok(())` を 1 件補う。これで `OnInitialize` を台本に書く所の大半は直さずに済む。

- `crates/areka-runtime/src/spine.rs`
- `crates/areka-ghost/tests/ghost/spine_e2e_test.rs`（`expected_boot_prefix_with` にも 1 行足す。`spine_e2e_test_s1`・`s3`・`s4`・`s5` と `script_raise_e2e_test.rs` はこの関数から期待を作るので直さない）

**期待を作る共有の関数**

- `crates/areka-session/src/ghost_switch_test_support.rs` — `with_boot_default_positions` が `GET username` の直前に `NOTIFY capability` を入れる。名前は変えず、説明を直す。`areka-session` と `areka` の切り替え・呼び出し・更新のテスト 10 ファイルは、この 1 か所で合う見込み。

**起動の応答を順に渡すテスト**（`crates/areka-kanade/src/schedule/`。`OnInitialize` の応答の次に `Notified` を 1 つ足す）

- `boot_test_support.rs`・`boot_sequence_tests.rs`・`boot_reply_branch_tests.rs`・`boot_root_tests.rs`・`boot_reload_tests.rs`
- `external_state_tests.rs`・`translate_test_support.rs`・`translate_tests.rs`・`translate_path_tests.rs`
- `script_log_tests.rs`・`start_kind_tests.rs`・`talk_meta_tests.rs`・`talk_record_tests.rs`・`post_settle_idle_tests.rs`

`translate_tests.rs` の `reply_whose_batch_sends_the_next_get_notes_that_get` は、応答を 1 つ足すだけでは足りない。`capability` の段で注記が `None` であることも確かめる。

**相を並べるテスト**（`BootCapability` を足す）

- `crates/areka-kanade/src/actor_resources_tests.rs`
- `crates/areka-kanade/src/schedule/` の `close_all_tests.rs`・`helper_exit_tests.rs`・`host_complete_reply_tests.rs`。`external_state_tests.rs`・`boot_sequence_tests.rs`・`translate_test_support.rs` は上と同じファイル

**名前と並びを直に書くテスト**

- `crates/areka-kanade/src/schedule/events_tests.rs` — 許可の表の写しと、組み立ての関数の一覧。
- `crates/areka-kanade/src/actor_tests.rs`・`crates/areka-kanade/tests/kanade/full_run_test.rs`・`crates/areka-kanade/tests/kanade/prefetch_test.rs` — `actor_tests.rs` の `boot_prefetch_issues_username_…` と `prefetch_test.rs` の `prefetch_204_…` は、件数の `3 + default_positions.len()` も `4 + …` にする。
- `crates/areka-ghost/tests/ghost/emo2_greeting_e2e_test.rs`
- `crates/areka/src/update/worker_path_tests.rs` — 切り出しの番号 `5 + …` を `6 + …` にする。
- `crates/areka/src/runtime_tests/spine_boot_smoke_tests.rs` — `boot_len` の 6 を 7 にし、並びに 1 行。
- `crates/areka/src/runtime_tests/spine_conformance_script.rs` — 呼び出しの列と `Status` の列に 1 行ずつ。

**注記だけ直すテスト**: `crates/areka/src/runtime_tests/spine_test_support.rs`（「6／5 呼び出し」）・`crates/areka-ghost/tests/ghost/spine_e2e_test_s3_helper_liveness_detected.rs`（「6 本目」）。

**確かめを足すテスト**

- `crates/areka-shiori-client/src/shiori2_tests.rs`・`crates/areka-shiori-client/src/client_shiori2_tests.rs` — `basewareversion` のテストを、`capability` との 2 件の表にする。
- `crates/areka-kanade/src/schedule/host_complete_tests.rs` — 追加の見出しの突き合わせ（`EventId::PassThru` を含む。「運ぶ見出しの行」）。表は `areka_shiori_client::capability::KNOWN_HEADERS` を直に使う（テストでの先例は `actor_other_ghost_tests.rs`）。
- `crates/areka-kanade/tests/kanade/failure_test.rs` — `capability` での失敗とエラー応答。

中身を確かめるテストのうち、6 つの文字列を直に書くのは `capability_tests.rs` だけにする。ほかは `events::capability` から期待を作る。SSP の中身に合わせて直すとき、触るテストが 1 つで済む。

### 変えるファイル（文書・実装のときだけ）

- `doc/ukadoc-coverage/ledger/shiori.toml` — `capability` の行、群 4 の件数、`basewareversion` の行の「構築関数」の場所。
- `doc/ukadoc-coverage/briefing.md` — `implemented` と `absent` の件数（987・990 行と、982 行の文）。2026-12-23 の数え直しでは 75 → 76・211 → 210。ほかの spec が先に入っていたら数え直す。
- `doc/ukadoc-coverage/briefing-shiori.md` — 群 4 の件数（846 行と 866 行付近。25 → 24）、名前の並びから `capability` を外す、228 行からの文。この件数の間違いはテストが見つけない。
- `doc/ukadoc-coverage/` の生成物 — `ukadoc-survey` の `report`・`report-summary`・`check` をこの順に走らせ、最後に `cargo test -p ukadoc-survey --test consistency` を通す。`check` が通るだけでは、`briefing.md` の件数の食い違いは見つからない。
- `doc/compat-architecture.md` — SHIORI/2.x の節の「送らない行」、8 章の表、文字コードを採用する前の要求の行（288 行）。288 行は、要求を 2 件から 3 件（`OnInitialize` → `capability` → `username`）に直し、`capability` の Reference は ASCII だけだと書く。この行の「実測」は `capability` に及ばないことも書く。`shiori_wiring.rs` の注記が 1 件多いのは、`GET Version` を数えているためである。

## System Flows

```mermaid
sequenceDiagram
    participant Boot as boot.rs
    participant Actor as actor.rs
    participant Shiori as SHIORI
    Boot->>Actor: NOTIFY OnInitialize
    Actor->>Shiori: round trip
    Actor-->>Boot: Notified
    Note over Boot: BootInit to BootCapability
    Boot->>Actor: NOTIFY capability
    Actor->>Shiori: round trip, skipped for 2.x
    Actor-->>Boot: Notified
    Note over Boot: BootCapability to BootPrefetch
    Boot->>Actor: GET username
```

`username` より後の並びは変えない。

| `BootCapability` で届くもの | 次の動き |
|---|---|
| `Notified`（台詞やエラーの付いた応答、2.x で送らなかったときを含む） | `BootPrefetch` へ進み、`username` を問う |
| `Failed`（通信の断・期限切れなど） | `on_shiori_reply` が `Unloading{Fault}` へ進める。`BootInit` と同じ |
| `CloseRequest` | `pending_close` に控え、相は変えない |
| 起きないはずの応答（`Value`・`NoContent` など） | `boot_unexpected_reply` の WARN を残し、相を保つ。`BootInit` と同じ |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|-------------|---------|------------|--------------------|
| 1.1, 1.2 | `OnInitialize` の直後、`username` と起動の台詞より前 | BootCapability | System Flows |
| 1.3, 1.4 | 切り替え・呼び出し・更新・読み直しでも同じ | BootCapability | どの起動も同じ `BootInit` を通る |
| 1.5 | 2 度送らない | BootCapability | `Boot` は `Idle` でだけ受ける |
| 2.1, 2.2 | 6 つを順に、小文字で | HeaderTable, CapabilityBuilder | `announced_references` |
| 2.3 | 読まない・送らない見出しは載せない | HeaderTable, MatchingTests | 表に行を置かない。運ぶ見出しは `announced: false` の行 |
| 2.4 | 拡張でない見出しは載せない | HeaderTable | `announced: false` の行 |
| 2.5 | SSP の測りに合わせる | HeaderTable | 測る値と仮の答え |
| 3.1, 3.2 | 2.x へ送らず、記録 1 行で続ける | Shiori2Route | `shiori2_event_not_sent` |
| 3.3 | SHIORI4 へ同じ中身 | CapabilityBuilder | 版で分けない |
| 4.1, 4.2, 4.3 | ずれたらテストが失敗 | MatchingTests | 突き合わせの表 |
| 4.4 | 一覧は 1 か所 | HeaderTable | `KNOWN_HEADERS` |
| 4.5 | 実物の SHIORI と窓を使わない | MatchingTests | 純粋な関数とソースの文字だけ |
| 5.1, 5.2 | 台詞・エラーの付いた応答で変わらない | BootCapability | NOTIFY の応答は `client.rs` が読まずに捨てる |
| 5.3 | 失敗は `OnInitialize` と同じ | BootCapability | `awaits_reply` |
| 5.4 | 終了の指示を控える | BootCapability | `pending_close` |
| 5.5 | ほかの順と中身を変えない | BootCapability, CapabilityBuilder | 起動の並びのテスト |
| 5.6 | 送出の記録 | BootCapability | `round_trip_raw` の `shiori_request` |
| 6.1, 6.2, 6.3 | 文書 | Documents | 下の節 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| HeaderTable（`capability.rs`） | 線の層 | 見出しの表 | 2.1〜2.5, 4.4 | なし | Service |
| Shiori2Route（`shiori2.rs`） | 線の層 | 2.x へ送らない | 3.1, 3.2 | なし | — |
| CapabilityBuilder（`events_baseware.rs`） | 進行の層 | 通知の組み立て | 2.1, 2.2, 3.3 | HeaderTable（P0） | Service |
| BootCapability（`boot.rs`・`mod.rs`・`types.rs`） | 進行の層 | 送る時点と失敗の扱い | 1.1〜1.5, 5.1〜5.6 | CapabilityBuilder（P0） | State |
| MatchingTests（`capability_tests.rs`・`host_complete_tests.rs`） | テスト | 表と実物の突き合わせ | 4.1〜4.5 | HeaderTable（P0） | — |
| Documents（`doc/` の 3 か所） | 文書 | 実装と同じことを書く | 6.1〜6.3 | 測りの結果（P1） | — |

### 線の層

#### HeaderTable

```rust
/// 見出しの向き。
pub enum HeaderSide { Request, Response }

/// areka が扱う見出し 1 つ。
pub struct KnownHeader {
    pub side: HeaderSide,
    /// 線に書く綴り。番号の付く見出しは番号を除いて書く（`Reference`）。
    pub name: &'static str,
    /// `capability` に載せるか。
    pub announced: bool,
}

pub const KNOWN_HEADERS: &[KnownHeader];

/// `capability` の Reference に載せる文字列（表の順）。
pub fn announced_references() -> Vec<String>;
```

- 表の行（この順）:

| 向き | 載せる | 載せない |
|---|---|---|
| 要求 | `SecurityOrigin`・`SenderType`・`Status` | `Charset`・`Sender`・`SecurityLevel`・`ID`・`Reference`・`Tag` |
| 応答 | `SecurityLevel`・`ErrorLevel`・`ErrorDescription` | `Charset`・`Value` |

- `announced_references` は、`announced` の行を `request.` か `response.` と小文字の名前につないで返す。
- 同じ向きに同じ名前の行を 2 つ置かない。
- 表に無い見出しは「areka が扱わない」という意味になる。`Marker` や `BaseID` の行は置かない。
- 表の対象は 3.0 と SHIORI4 の線に書く・読む見出しである。2.x だけの見出し（`Event`・`Sentence`・`String`）は入れない（決め C）。
- 末尾の変わる名前（`X-MCP-PassThru-*` など）は、次の「運ぶ見出しの行」のとおり、頭の一致で扱う。

##### 運ぶ見出しの行（`mcp-shiori-query` との取り決め）

`query_shiori` は、名前の後半を呼び手が決める見出しを要求に書き、応答から読む。表を作るときに、`KnownHeader` へ「頭だけ一致すればよい」印の欄を足し（上のコードには書いていない）、次の 3 行を置く。

| 向き | `name` | `announced` | 印 |
|---|---|---|---|
| 要求 | `X-MCP-PassThru-` | `false` | 付ける |
| 応答 | `X-MCP-PassThru-` | `false` | 付ける |
| 応答 | `X-SSTP-PassThru-` | `false` | 付ける |

頭の綴りは `areka_shiori_client::pass_thru` の `MCP_PASS_THRU`・`SSTP_PASS_THRU` に在り、頭の一致は `has_prefix`（大文字と小文字を区別しない）で調べる。突き合わせのテストは次のように書く。

- **`EventId::PassThru`**: 全種類を作る所に値を 1 つ足し、`match` に腕を足す。値の組は `areka_kanade::pass_thru::PassThru::mcp` に 1 組以上を渡して作る（空の組では名前が出ない）。
- **`extra_headers()` の名前**: 印の付いた要求の行とは頭で比べ、ほかの行とは名前の全体で比べる。
- **読む見出し**: `eq_ignore_ascii_case("…")` で集めた名前と比べる相手から、印の付いた行を外す。代わりに、印の付いた応答の行の名前が `PASS_THRU_PREFIXES` と等しいことを確かめる（読み手は頭の一致を `has_prefix` で調べるので、この名前は集まらない）。
- **`ParsedResponse` の分解**: `pass_thru` の欄には、印の付いた応答の 2 行を割り当てる。

#### Shiori2Route

`route` の「2.x の相手へは送らない」の条件を、`basewareversion` か `capability` に広げる。記録は `encode_for` が今と同じ形で 1 行出し、`notify` は `Ok(())` を返す。

### 進行の層

#### CapabilityBuilder

```rust
/// `basewareversion`（NOTIFY・Ref0=バージョン／Ref1=本体識別）。
pub fn baseware_version(config: &KanadeConfig, snapshot: &ExecutionSnapshot) -> ShioriCall;

/// `capability`（NOTIFY・Ref*=areka が扱う拡張の見出し）。
pub fn capability(snapshot: &ExecutionSnapshot) -> ShioriCall;
```

- `capability` は `ShioriCall::Notify`、ID は `EventId::Static("capability")`、Reference は `announced_references()`、`status` は渡されたスナップショットから作る。
- SHIORI の版を引数に取らない。版ごとの違いは線の層だけが知る。
- `baseware_version` の中身は変えない。

#### BootCapability

- 送る時点の `status` は、`OnInitialize`・`username` と同じく `snapshot_without_talk()` から作る。
- 相は値を持たない。`talk` はまだ無い。
- `awaits_reply` に足したことは、`failure_test.rs` の期限切れのテストで確かめる。足し忘れると kanade が止まらず、このテストが期限で失敗する。

### 突き合わせのテスト

| 確かめ | 所 | 方法 | 赤になる変更 |
|---|---|---|---|
| 書く見出しは全部表に在る（4.1） | `capability_tests.rs` | `ShioriRequest` と `RequestHeaders` の欄を全部埋めて `build_request` を呼び、行の名前（末尾の番号を除く）を集める | `push_header_lines` に見出しを足した。欄を足したときはコンパイルが止まる |
| 追加の見出しは全部表に在る（4.1） | `host_complete_tests.rs` | `EventId` の全種類の値を 1 つずつ作り、どれも `extra_headers()` の名前を表と比べる。`HostComplete` の値は本番の `complete_call` から取る。作り忘れを防ぐため、欄を省かない `match` で全種類を挙げる | どれかの種類が運ぶ名前を足した。`EventId` に種類か欄を足したときはコンパイルが止まる |
| 読む見出しは全部表に在る（4.2） | `capability_tests.rs` | `include_str!` で `shiori3.rs` と `shiori4.rs` を読み、`eq_ignore_ascii_case("…")` の名前を集め、`Value` を足して、表の応答の名前と等しいことを、大文字と小文字を区別せずに確かめる | 読み手に名前を足した・外した |
| 読む欄は全部表に在る（4.2） | `capability_tests.rs` | `ParsedResponse` を `..` なしで分解し、欄ごとに見出しの名前か「見出しでない」を割り当てる | 欄を足したときはコンパイルが止まる |
| 載せる見出しは本当に書く（4.3） | `capability_tests.rs` | 1 行目で集めた名前に、`announced` の要求の行が全部在る | `push_header_lines` から外した |
| 載せる見出しは本当に読む（4.3） | `capability_tests.rs` | その見出しだけを持つ応答を `parse_response` に渡し、無いときと結果が変わる | 読み手から外した |

- **ソースの検査が空振りしないための備え**: `eq_ignore_ascii_case(` の数が、集めた名前の数に `value_header` を渡す 1 か所を足した数と等しいことも確かめる。名前を定数や変数で渡す書き方が増えると赤になる。
- **運ぶ見出し**: `EventId::PassThru`・`pass_thru` の欄・印の付いた行の比べ方は、「運ぶ見出しの行」に書いた。
- **見つけられないもの**: `ParsedResponse` に欄を足さず、`eq_ignore_ascii_case` も使わない読み方を足したとき。読み手を表から動かす形にすれば無くせるが、本番の読み手に触るので採らない。

### Documents

- **台帳**（6.1）: `capability` の行を `implemented` にし、送る時点（`OnInitialize` の直後）・6 つの中身・2.x の相手へ送らないこと・実装とテストの場所を書く。
- **COMPAT の 2.x の節**（6.2）: `capability` を、3.0 と SHIORI4 の相手へ送り、2.x の相手へは送らないと書く。
- **COMPAT の文字コードの行**: 上のファイルの一覧のとおり、採用する前の要求の件数と並びを直す。
- **COMPAT の 8 章**（6.3）: 載せる見出しの線引きと、`basewareversion` との前後が SSP と逆になることを、根拠と、SSP で測ったかどうかを添えて書く。

## Error Handling

新しいエラーの種類は無い。

- **エラー応答（400・500・`ErrorLevel`）**: `client.rs` の `notify_with_headers` が応答を読まずに捨てる。偽の SHIORI がエラーを返した場合も、`round_trip_folding` が WARN を残して `Notified` に写す。
- **通信の失敗**: `Unloading{Fault}` へ進む。停止の知らせの理由も `OnInitialize` のときと同じ形になる。
- **記録**: 送出は TRACE の `shiori_request`。2.x の相手では、この行に加えて DEBUG の `shiori2_event_not_sent` が 1 行出る。`basewareversion` と同じ形である。

## Testing Strategy

### Unit Tests
1. `announced_references()` が要件 2.1 の 6 つとその順に等しい。表に重なりが無い（2.1〜2.4）。
2. 突き合わせの表の 6 つ（4.1〜4.5）。
3. `capability()` が NOTIFY で、Reference が `announced_references()` と等しく、許可の表を通る（1.1、2.1）。
4. `BootInit` で `Notified` を受けると `capability` を 1 件、`BootCapability` で `Notified` を受けると `username` を 1 件出す（1.1、1.2、5.5）。
5. `BootOrigin` の全種類で起動から定常まで進め、`capability` が 1 回だけ、同じ中身で、`OnInitialize` の次に出る（1.3〜1.5）。
6. `BootCapability` で `CloseRequest` を受けても相が変わらず、`pending_close` に残る（5.4）。
7. 2.x の相手では `capability` のバイト列を作らず、DEBUG を 1 行出す（3.1）。

### Integration Tests
1. `full_run_test.rs`: 偽の SHIORI で起動から終了まで通し、`capability` のほかの並びと中身が今と同じ（1.2、5.5）。
2. `failure_test.rs`: `capability` を期限切れと通信の断で落とすと、`OnInitialize` と同じ停止の知らせが 1 つ出る（5.3）。
3. `failure_test.rs`: `capability` がエラー応答でも `OnBoot` まで進む（5.2）。

2.x の相手で起動が続くこと（3.2）は、送らなかった NOTIFY が `Ok(())` になる今の作りと、`Notified` で次へ進む上の Unit 4 で確かめる。SHIORI4（3.3）は、組み立てが版を受け取らないことと、`push_header_lines` を 3.0 と共に使うことで満たす。

### 実機の確かめ（Windows・実装の後）
- 里々の検体と YAYA の検体で起動し、`capability` の後に起動の台詞が今までどおり出る。SHIORI/2.x の検体で起動が続く（3.2、5.1、5.5）。

この spec の文書を作った環境では、Windows の組み立てもテストも動かしていない。直すテストの範囲は、コードを読んで決めた。

## タスクの順

1. SSP と里々を測る（上の「測る値と仮の答え」）。
2. 見出しの表・突き合わせのテスト・2.x へ送らない 1 行（`areka-shiori-client`）。
3. `baseware_version` を移し、`capability` の組み立てと許可の表の行を足す（`areka-kanade`）。
4. 先に偽の SHIORI を直す（並びは変わらない）。次に、相 `BootCapability`・期待を作る共有の関数・起動の並びのテストを 1 つのタスクで直す。分けると、途中でテストが赤になる。
5. 文書を直し、実機で確かめる。

`minute-hour-events`・`ondestroy-on-exit` とは同時に実装しない。前者は `events.rs`、後者は `schedule/mod.rs` を分け合う。

## 決めと未決

設計の話し合い（2026-12-23・開発者が推奨案を一括で承認）で、決め A〜C を確定した。

- **決め A**: 里々の測りが見込みと違ったら（ダイアログが出る・応答が返らない）、実装へ進まず開発者に報告する。測りは実装の前に行い、実装の後に本番の通知でもう一度確かめる。
- **決め B**: 読む見出しのずれは、ソースの検査と型の分解で見つける。本番の読み手は変えない。残る見逃しは「突き合わせのテスト」の節のとおり受け入れる。
- **決め C**: 要件 4 の「要求に書く見出し」「応答から読む見出し」は、3.0 と SHIORI4 のものを指す。`capability` を 2.x の相手へ送らないので、2.x だけの見出しは表に入れない。
- **未決 1**: SSP の中身は測っていない（仮の答えは要件 2.1）。
- **未決 2**: 里々の実機の動きは確かめていない（仮の答えは決め 4）。
- **未決 3**: 測りで使う台本の `\![notify,…]` は、本番の `capability` と `SenderType` などの見出しの値が違う。里々のソースは名前と Reference だけを見るので結果は同じと見込むが、実装の後に本番の通知でもう一度確かめる。
