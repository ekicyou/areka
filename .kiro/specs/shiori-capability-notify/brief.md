# Brief: shiori-capability-notify

## Problem

- **ゴーストの作者・SHIORI の作者**: ベースウェアがどの見出しを送り、どの見出しを読めるかを、正典の `capability` で知る。YAYA のシステム辞書は、これを `SHIORI3FW.Capability` に受けている。areka は送らないので、辞書は areka の対応状況が分からない。記録も出ず、「知らせが来ないまま進む」形でだけ現れる。
- **areka の開発者**: 後で新しい見出しを足すとき（`areka-script` の `ArekaScript:` など）、相手へ「読める」と伝える道が要る。

## Current State

main `436b5074` で確かめた。

- **正典（ukadoc）**:
  - `capability`（https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#capability ）: 「SHIORI拡張実装状態を通知。[NOTIFY]」。Reference* に 1 つずつ、`request.(見出しの名前の小文字)`（例 `request.status`）と `response.(見出しの名前の小文字)`（例 `response.marker`）を送る。対応は SSP。
  - SHIORI/3.0 の仕様の「実装対応状況の検知」: 「拡張ヘッダの実装対応状況については、ID: capabilityでSHIORI実行の初期に通知される。」
- **areka は送らない**: 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `capability` の行は absent・持ち主なし。kanade が送ってよい名前の表 `ALLOWED_EVENT_IDS` にも無い。
- **同じ形の手本**: `basewareversion`（NOTIFY）。組み立ては `crates/areka-kanade/src/schedule/events.rs` の `baseware_version`、送る所は `schedule/boot.rs` で、起動の知らせの後。
- **今の見出し**（`crates/areka-shiori-client/src/shiori3.rs`）:
  - 要求に書く物: `Charset`・`SecurityLevel`・`SecurityOrigin`・`Sender`・`SenderType`・`Status`・`ID`・`Reference*`。
  - 返事から読む物: `Charset`・`Value`・`ErrorLevel`・`ErrorDescription`・`SecurityLevel`。`Marker`・`ValueNotify`・`BalloonOffset`・`Age` などは読み飛ばす。
- **SSP の測り**（`doc/compat-architecture.md` の SHIORI/2.x の節）: SSP は `capability` を 3.0 の相手へ送り、2.x の相手へは送らない。

## Desired Outcome

- SHIORI/3.0 のゴーストに、起動の始めに 1 度、`capability` が [NOTIFY] で届く。
- 並ぶのは、areka が実際に送る・読む見出しだけ。読み飛ばしている見出しは載せない。
- 見出しを足したり外したりしたとき、一覧が実物とずれたらテストが赤になる。
- SHIORI/2.x の相手へは送らない。

## Approach

- `basewareversion` と同じ組み立てと送り方にする。
- 一覧は、見出しを読み書きする所のそば（`areka-shiori-client`）に 1 つだけ持ち、kanade はそれを写して送る。一覧を 2 か所で手書きしない。

## Scope

- **In**: `capability` の組み立てと送出・見出しの一覧・一覧と実物の突き合わせのテスト・2.x へ送らないこと・網羅台帳の行・`doc/compat-architecture.md` の該当の記述。
- **Out**: 今読んでいない見出しの対応（`Marker`・`ValueNotify` など）・`ArekaScript:` の読み取り（`areka-script`）・ゴーストの側の対応状況を調べること。

## Boundary Candidates

- 見出しの一覧（`areka-shiori-client`）と、通知の組み立てと順（kanade）。

## Out of Boundary

- 見出しの読み書きそのもの。

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: `areka-script`（`response.arekascript` を足す。据え置き）・見出しを足す spec の全部（一覧に 1 行足す）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `balloon-markers`（`Marker` の見出しを読むなら、一覧に足す）・kanade の進行の列の spec（`schedule/{boot,events}.rs` を分け合う）。

## Constraints

- 区分 C・版は「いつか」。規模の見立て XS〜S（2〜4 タスク）。Opus。
- `schedule/events.rs` は 986 行で、1,000 行の上限に近い。組み立ては新しいファイルへ置く。
- kanade の進行の列の spec と同時に走らせない。

## 要件の段で決めること

1. 起動のどの時点で送るか。正典は「SHIORI実行の初期」。SSP で、起動の知らせ（`OnBoot` など）と `basewareversion` との前後を測る。
2. 一覧に、拡張でない見出し（`ID`・`Reference` など）を含めるか。SSP が実際に並べる中身を測って合わせる。
3. ゴーストの切り替えと読み直しのときにも送るか。SSP に合わせる。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化（SSP の記録が既に在る）: 「要件の段で決めること」の 1 と 3 は、完了 spec の測りで読める。SSP の並びは `OnInitialize` → `ownerghostname` → `basewareversion` → `capability` → `otherghostname` → … → `OnBoot`（`completed/ghost-call/research.md` の「起動の順」）。`\![reload,ghost]`・`\![reload,shiori]` でも同じ並びで送る（`completed/areka-P0-mcp-reload/research.md` の 10.2）。
- areka との差: areka は `basewareversion` を `OnBoot` の返事の後に送る（`crates/areka-kanade/src/schedule/boot.rs`）。`capability` を SSP と同じく起動の台詞の前に置くか、`basewareversion` の隣に置くかを要件で決める。
- まだ測っていないもの: 議題 2（一覧に `ID`・`Reference` など拡張でない見出しを含めるか）。一覧の中身だけの違いなので、実装の最初のタスクで SSP の要求を見て決めてよい。
- 触るファイル: `crates/areka-shiori-client/src/shiori3.rs` のそばの一覧・`schedule/boot.rs`（364）と新しいファイル・`schedule/events.rs`。
- 古くなった記述: `schedule/events.rs` は 986 行でなく、ちょうど 1,000 行。許す名前の 1 行も足せないので、先に減らす（`minute-hour-events` が先ならその後）。
- 規模: 3〜5 タスク。先に要るもの: なし（ファイルの順だけ）。優先度の区分: C。要件定義のモデル: Opus。

## 申し送り（`crate-tangle-owners` より・2026-12-24）

- `areka-kanade` の `real.rs` に `announced_references` の再公開を足さない。`events_baseware.rs` が `areka_shiori_client` から直接引く。
- 設計とタスクの文は、この形に直してある。
- 出どころ: `completed/crate-tangle-owners/design.md`「再公開を足す 5 本」。

## 申し送り（`key-press-event` より・2026-12-24）

- 許す名前の表 `ALLOWED_EVENT_IDS` は `crates/areka-kanade/src/schedule/events_allowed.rs` へ移った。`events.rs` から同じ名前で再公開しているので、呼ぶ側は変わらない。`capability` の 2 行（URL と名前）は、新しいファイルの表の末尾に足す。
- `events.rs` は 810 行に減った。設計の「1,000 行で、上限に達している」と、行数を減らすために `baseware_version` を別のファイルへ移す決めは、前提が変わった。移すかどうかを、実装を始めるときの /kiro-validate-design で見直す。
- 出どころ: `completed/key-press-event/design.md`「許す名前の表」。

## 申し送り（`mcp-shiori-query` より・2026-12-27）

- areka は、応答の `X-MCP-PassThru-*` と `X-SSTP-PassThru-*` を読み飛ばさずに集め、要求には `X-MCP-PassThru-*` を書く（`query_shiori` のときだけ）。
- 見出しの表に入れる 3 行と突き合わせのテストの直し方は、同 spec の設計の「運ぶ見出しの行」に書いた。
- 要件の文が、これに合っていない。要件 2.3 は応答の `X-SSTP-PassThru-*` を「読み飛ばしている」と書き、2.4 の載せない見出しに運ぶ見出しが無い。`capability` に載せないことは変わらない。実装を始めるときの /kiro-validate-design で文を直す。
- 出どころ: `completed/mcp-shiori-query/design.md`「ほかの spec との順」。
