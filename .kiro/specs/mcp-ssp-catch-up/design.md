# 設計: mcp-ssp-catch-up

## Overview

**目的**: areka の MCP を SSP 2.9.42 の MCP に追いつかせる。`tools/list` の `get_status` と `dump_balloon` の定義を SSP 2.9.42 の逐語へ差し替え、`get_status` に旗 `scriptbusy`（台本の再生待ち・再生中と、読み直しの間）を出し、`dump_balloon` に引数 `hide` を受けさせる。

**使う人**: SSP と areka の両方に MCP でつなぐエージェントと、その道具（pasta の VSCode 拡張など）。台本を送ってから「`talking` と `scriptbusy` が両方消えるまで待つ」待ち方と、`hide` 付きの `dump_balloon` を、SSP と同じ呼び方のまま areka にも使う。

**変わること**: kanade の状態の問い合わせ（`KanadeMsg::StatusQuery`）の返事が「SHIORI へ送る `Status` と同じ集合」から「その集合＋台本が忙しいかの真偽」の組になる。本体の `get_status` は、宛先の席に読み直しの印があれば kanade に問わずに `scriptbusy` と答える。SHIORI の `Status` ヘッダの語の写像（`status.rs`）には手を入れない。

### Goals

- `get_status`・`dump_balloon` の定義と 10 本の並びが、保存した SSP 2.9.42 の `tools/list` と 1 字も違わない（1.1〜1.5）。
- `scriptbusy` を正典（ukadoc SSTP「EXECUTE」の GetStatus）の意味で出す。`sakurascript`・`raise_event` の `OK` の直後の 1 回目の `get_status` でも必ず出す（2.1〜2.9）。
- 読み直しを受け付けてから読み直しの間が終わるまで、`get_status` は `NG:` も待ちの上限も出さず `scriptbusy` を返す（3.1〜3.10）。
- SHIORI の `Status` ヘッダと `currentghost.status` には `scriptbusy` が載らないことを、型と決定論テストで守る（4.1〜4.3）。
- `dump_balloon` が `hide` を SSP と同じ意味で受け、知らない値を `-32602` で断る（5.1〜5.10）。
- 文書と決定論テストを今の振る舞いに合わせる（6.1〜6.5・7.1〜7.5）。

### Non-Goals

- SSTP の受信（EXECUTE GetStatus の `scriptbusy` ほか）＝`sstp-receive`。本設計の返事の型はそのまま使える形にするが、SSTP の口は作らない。
- バルーンの印（`balloonmarker`・`balloonnum`）を描くこと＝`balloon-markers`。
- SHIORI の `Status` ヘッダの語彙と、`talking` など既存の旗の出る条件を変えること。
- 読み直しでない普通のゴースト切替の途中の `get_status`（今の `NG:` のまま）と、読み直しの間の `get_status` 以外のツールの答え。
- `get_active_ghost_list` の答えの形を SSP 2.9.42 に合わせること。

## Boundary Commitments

### This Spec Owns

- `get_status`・`dump_balloon` の定義の逐語（`crates/areka-mcp/src/tools/{get_status,dump_balloon}.rs` の `DEFINITION`）と、10 本の定義の出典の記述・定義の一致のテストの基準（保存の JSON）。
- 保存した SSP 2.9.42 の `tools/list`（`doc/ssp-mcp/tools-list-ssp-2.9.42.json`・新しいファイル）。
- 台本が忙しいかの導き（`scriptbusy` の判定）と、その真偽を運ぶ状態の問い合わせの返事の型 `StatusQueryReply`（kanade）。語 `scriptbusy` の綴りの持ち主はこの型。
- 本体の `get_status` の答え方（読み直しの印を読む覆い・読み直し中の席の宛先の解決）。
- `dump_balloon` の `hide` の受け取り（値の検査・詰め替え・答えの本文の分岐）。
- `doc/ssp-mcp/` の 2.9.42 の実測の節・差の一覧の行・利用者向けの説明。

### Out of Boundary

- `ExecutionStatus::derive` と正典の 10 語の写像（`crates/areka-kanade/src/status.rs`）。触らない。
- 読み直しの印 `ReloadInFlight` の置き方・下ろし方（`crates/areka-session/src/reload.rs`）。読むだけで、変えない。`reload.rs` に足すのは、`drain` の前半（台本の読み直しの要求を窓口へ渡す所）を切り出した公開の関数 `accept_script_requests` 1 つだけ（`drain` はそれを呼んでから `poll_destroy` を回す・振る舞いは今のまま）。
- kanade の運行表（`schedule/` の各ファイル）。状態は `State` の既存の欄を読むだけで、運行の判断を足さない。
- バルーンの印の描画と、その層を `hide` で外す処理（`balloon-markers` が印の層を足すときに、本設計の `Args::hide` を読んで外す）。
- 中継（`areka-mcp-bridge`）と `areka-mcp` の `tools/bridge.rs`・`server.rs`。

### Allowed Dependencies

- 本体の `mcp/` → `areka_session::reload::{ReloadInFlight, accept_script_requests}`（印は読むだけ・`accept_script_requests` は溜まった台本の読み直しの要求を窓口へ渡すだけで、`poll_destroy` を回さない）、`areka_placement::seat::in_seat_map`、`areka_kanade::{KanadeMsg, StatusQueryReply, SCRIPT_BUSY}`。
- kanade の `status_query.rs` → `crate::schedule::State`（`snapshot()`・`waits`・`translate` を読むだけ）と `crate::status::{ExecutionStatus, ExecutionSnapshot}`。
- `areka-mcp` の `handler.rs` → `crate::tools::check_values`（ツールの名前で引く値の検査）。
- 新しい外部のクレートは足さない。外部クレートのフォークや `[patch]` もしない。
- 同じウェーブ（C35）の約束: kanade の `schedule/boot.rs`・`change.rs` に触らない。areka-session は `reload.rs` に `accept_script_requests` を切り出す所だけ触る（ウェーブの約束の「本体が `reload.rs` から席の読み直しの最中を読む関数を 1 つ足す」の内）。`areka-mcp` の `tools/bridge.rs`・`server.rs` に触らない。

### Revalidation Triggers

- `StatusQueryReply` の形（欄・`render` の並び）を変えたとき → `sstp-receive`（EXECUTE GetStatus が同じ判定を使う）と本体の `get_status` を確かめ直す。
- `ReloadInFlight` の寿命（置く時点・下ろす時点）を変えたとき（`reload.rs`・ゴースト切替の終わりの知らせ） → 読み直しの間の `scriptbusy` の決定論テストを回し直す。
- 台本の `\![reload,…]` の受け口の送り出しを、その台本の `TalkDone` の後ろへ動かしたとき → 「台本の読み直しの隙間」の閉じ方（下の §System Flows の前提）が崩れる。
- `balloon-markers` が印を描くようになったとき → 印の層を `Args::hide` で外すこと（5.4）を `balloon-markers` が満たす。
- `currentghost.status` を実装するとき（`currentghost-property-others`） → 値を `ExecutionStatus` から作り、`StatusQueryReply` から作らないこと（4.2）。

## Architecture

### 今の構成（Existing Architecture Analysis）

- MCP の要求は `areka-mcp` の `handler.rs` が `check_arguments`（schema の必須・型・`enum`）で調べ、誤りを JSON-RPC の `-32602` にする。通った引数はツールごとの `parse` が `ToolCall` へ詰め替え、本体の UI スレッドの `mcp::drain`（Input 段）が席を解いて各ツールの `handle` へ渡す。
- `get_status` は宛先の席の kanade へ `StatusQuery` を送り、返事を後から答える口（`later`）で毎フレーム覗く（`resolve::ask_kanade`）。kanade は状態機械を通さず、知らせと知らせの間の `State` から `ExecutionStatus::derive(&state.snapshot())` を作って答える。
- kanade は `SstpSend`・`RaiseEvent` の処理の中で再生の枠（`Phase::Steady{talk: Some}`）を立ててから返事を送る。`TalkDone` を処理する `step` の出口で、列（`State.waits`）の先頭を始める（`start_queued`）。
- 選択待ちの帳簿 `State.choice` は、台本を終わりまで表示して選択肢の待ちに入った知らせで置かれる。選択待ちの間も再生の枠は立ったまま（`talking,choosing`）。
- 読み直しの印 `ReloadInFlight`（`pub` の型・`pub` の欄）は、窓口 `request_reload` が受理と同じ呼び出しの中で席の表に置き、対象ごとの終わり（成功でも失敗でも）と終了の片付けで必ず下ろす。台本の `\![reload,…]` は、再生のスレッドの受け口が受信端 `ReloadRx` へ送り、UI の `reload::drain`（Input 段）が取り出して窓口へ渡す。
- `dump_balloon` は「最後に表示した背景」に「呼ばれた時点の文字の面と矢印の面」を GPU から読み戻して重ねる。`balloonmarker`・`balloonnum` は描いていない。

### 構成と境界の図

```mermaid
graph TB
    Client[MCP client] --> Handler[areka-mcp handler]
    Handler --> SchemaCheck[check arguments]
    Handler --> ValueCheck[tools check values]
    Handler --> Parse[tool parse]
    Parse --> Drain[areka mcp drain]
    Drain --> GetStatus[areka get status]
    Drain --> DumpBalloon[areka dump balloon]
    GetStatus --> ReloadMark[ReloadInFlight read only]
    GetStatus --> ReloadAccept[accept script requests]
    GetStatus --> Kanade[kanade status query]
    Kanade --> Reply[StatusQueryReply]
    Reply --> Derive[ExecutionStatus derive unchanged]
    Shiori[SHIORI Status header] --> Derive
```

**構成の決め**:
- 選んだ形: 既存の問い合わせの返事を広げる（研究の案 A）＋読み直しの印で覆う（案 R1）＋ツールの名前で引く値の検査（案 H1）＋今の重ね合わせのまま本文だけ分ける（案 D1）。
- 境界: `scriptbusy` の判定は kanade が持ち、読み直しの間の判定は本体の `get_status` が印を読んで持つ。2 つは同じ答えの中で「印があれば印、無ければ kanade」の順で合わさり、持ち主が重ならない。
- 既存の形の維持: `ExecutionStatus` と `derive` は無改変。SHIORI の要求は `ExecutionSnapshot` から `ExecutionStatus` を作る今の道のまま。`scriptbusy` は `ExecutionState` の語ではないので、SHIORI へ出る型に入りようが無い（4.1〜4.3 を型で守る）。
- 新しい物の理由: `status_query.rs` は問い合わせの返事の型と判定と答える処理を 1 か所に置くため（`actor.rs` は 890 行で上限に近く、`answer_status` をここへ移す）。保存の JSON は 1.3 の正本。
- steering との整合: イベントを投げ台本が返ったら再生する仕組みには手を入れない（運行表に判断を足さない・読むだけ）。失敗の枝はどれも既存の `warn!`／`debug!` に乗る。各ファイルは 1,000 行の内に収まる。

### Technology Stack

| 層 | 選んだもの / 版 | この機能での役 | 備考 |
|---|---|---|---|
| MCP サーバー | `rmcp`（既存の版） | `-32602` の `ErrorData::invalid_params` | 新しい依存なし |
| 状態の問い合わせ | `areka-actor` の返信端（既存） | `StatusQueryReply` を 1 回返す | 型の差し替えのみ |
| UI スレッドの配線 | `bevy_ecs`（既存） | 席の表 `in_seat_map` を読む | 系の登録の順は変えない |
| JSON | `serde_json`（既存） | `hide` の配列の読み取り | — |

## File Structure Plan

### Directory Structure

```
crates/areka-kanade/src/
├── status_query.rs              # 新: StatusQueryReply・SCRIPT_BUSY・script_busy の判定・答える処理（actor.rs から移す）
└── status_query_tests.rs        # 新: 判定と描き方の単体テスト（SHIORI の値に出ないことを含む）
crates/areka-kanade/tests/kanade/
└── status_query_script_busy_test.rs  # 新: 殻を通した旗の時点の検査（OK の直後・列の合間・終わった後）
crates/areka/src/mcp/
└── get_status_reload_tests.rs   # 新: 読み直しの間の答え・宛先の解決・台本の読み直しの隙間
doc/ssp-mcp/
└── tools-list-ssp-2.9.42.json   # 新（設計の段で取得済み）: SSP 2.9.42 の tools/list の結果（生の HTTP の応答の result）
```

### Modified Files

- `crates/areka-session/src/reload.rs` — `drain` の前半を公開の `accept_script_requests` に切り出し、`drain` はそれを呼んでから `poll_destroy` を回す（振る舞いは今のまま）。
- `crates/areka-mcp/src/tools/get_status.rs` — `DEFINITION` を 2.9.42 の逐語へ。出典の記述を 2.9.42 の保存へ。
- `crates/areka-mcp/src/tools/dump_balloon.rs` — `DEFINITION` を 2.9.42 の逐語へ。`HideItem` と `Args::hide`、`parse` の `hide` の詰め替え（大小文字を問わず・重複を除く）、`check_values`（知らない値の理由の文）。
- `crates/areka-mcp/src/tools/{get_active_ghost_list,get_expression_table,get_property,get_log,sakurascript,raise_event,reload,dump_surface}.rs` — `DEFINITION` の出典の記述だけを 2.9.42 の保存へ（定義の中身は 2.9.42 と同じ・1.4）。
- `crates/areka-mcp/src/tools/mod.rs` — 並びの正本のコメントを 2.9.42 へ。ツールの名前で値の検査へ振り分ける `check_values` を足す。
- `crates/areka-mcp/src/handler.rs` — `check_arguments` の後に `tools::check_values` を呼び、誤りを同じ `-32602` にする。
- `crates/areka-mcp/src/testkit.rs` — `SAVED_LIST` を 2.9.42 の保存へ。
- `crates/areka-mcp/src/tools/{tools_tests,tools_own_socket_tests}.rs`・`crates/areka-mcp/src/handler_tests.rs` — `Args::hide` の欄の追加と、`hide` の詰め替え・断り（`-32602`）のテスト。
- `crates/areka-kanade/src/msg.rs` — `StatusQuery` の返信端の型を `ReplySender<StatusQueryReply>` へ。
- `crates/areka-kanade/src/actor.rs` — `StatusQuery` の腕を `crate::status_query::answer` の呼び出しへ。`answer_status` を消す（行数が減る）。
- `crates/areka-kanade/src/lib.rs` — `pub mod status_query;` と `pub use status_query::{StatusQueryReply, SCRIPT_BUSY};`。
- `crates/areka-kanade/tests/kanade.rs` — 新しいテストファイルの `mod` の行。`tests/kanade/status_query_test.rs`・`translate_test.rs`・`src/shiori/real_shutdown_bound_tests.rs` は返事の型の変更に合わせる。
- `crates/areka/src/mcp/get_status.rs` — 答えを `StatusQueryReply::render` へ。読み直しの覆い（印の確かめと台本の読み直しの要求の取り出し）を `ask_kanade_covered` へ渡す。
- `crates/areka/src/mcp/resolve.rs` — `ask_kanade_covered`（覆いつきの問い合わせ・`ask_kanade` はこれに覆い無しで委ねる）と `active_or_reloading`（読み直し中の席も数える宛先の一覧）。
- `crates/areka/src/mcp/mod.rs` — `ToolCall::GetStatus` の腕だけ、宛先を `active_or_reloading` の一覧で解く。
- `crates/areka/src/mcp/dump_balloon.rs` — `hide` が空でなければ答えの本文を描き直しの文にする。
- `crates/areka/src/mcp/dump_surface_judge.rs` — 描き直しの文 `balloon_redrawn_text(scope)` を足す。
- `crates/areka/src/mcp/{get_status_tests,resolve_tests,check_script_tests,mcp_tests,dump_balloon_tests,dump_balloon_gpu_tests,dump_surface_gpu_test_support,get_property_tests}.rs` — 返事の型と `Args::hide` の追加に合わせる（`dump_balloon_gpu_tests.rs` は実 GPU のテストで、`Args` のリテラルを 3 か所組む）。`hide` の本文と `currentghost.status` のテストを足す。
- `doc/ssp-mcp/survey.md` — 「SSP 2.9.42 の実測」の節。
- `doc/ssp-mcp/areka-tools.md` — SSP と同じツールの使い方の節（`scriptbusy`・待ち方・`hide`）と、`ghost_name` を省いたときの宛先の記述の直し。
- `doc/ssp-mcp/get-status-diff-areka.md`・`doc/ssp-mcp/dump-images-diff-areka.md` — 差の行と古い行の直し。
- `doc/ssp-mcp/transport-diff-areka.md`・`doc/README.md` — 保存した `tools/list` を指す記述を 2.9.42 へ。

## System Flows

### `get_status` の答え方（読み直しの覆いつき）

```mermaid
sequenceDiagram
    participant Agent
    participant Ui as areka mcp
    participant Reload as reload window
    participant Kanade
    Agent->>Ui: get_status
    Ui->>Ui: resolve by active_or_reloading
    Ui->>Reload: accept script reload requests
    alt mark on seat
        Ui-->>Agent: scriptbusy
    else no mark
        Ui->>Kanade: StatusQuery
        loop every frame until reply
            Ui->>Reload: accept requests and read mark
        end
        Kanade-->>Ui: StatusQueryReply
        Ui->>Reload: accept requests and read mark
        alt mark on seat
            Ui-->>Agent: scriptbusy
        else no mark
            Ui-->>Agent: rendered flags
        end
    end
```

**流れの決め**:
- 覆いは「印があれば `scriptbusy` だけ」と答える（案 R1）。kanade に問わないので、古い kanade が止まった間・SHIORI との往復の最中・席に実行系が無い間のどれでも、`NG:` と 10 秒の待ちの上限が出ない（3.2）。覆いは問い合わせの前・返事を待つ毎フレーム・返事が届いた時・返信端が落ちた時・送れなかった時に確かめる。
- 読み直しの間の答えは `scriptbusy` だけで、`talking` も `balloon(…)` も載せない（3.8・3.10）。
- **台本の読み直しの隙間の閉じ方**: 台本の `\![reload,…]` の受け口は、再生のスレッドでその台本の `TalkDone` より前に受信端へ送る。kanade が `TalkDone` の後に答えた返事が UI に届いた時点で、受信端には要求が入っている（送りの順が届きの順を保つ）。そこで返事が届いた時に `reload::accept_script_requests` で要求を窓口へ渡してから印を読む。受理されれば印があるので `scriptbusy`、断られれば印は無いので kanade の答えのまま（3.6）。1 フレーム待つ形ではなく、届いた返事を読む前に取り出しを済ませる順の決めである。
- 一次情報源は窓口が置く印だけで、「送ったがまだ受理していない数」のような第 2 の持ち物は作らない。`accept_script_requests` は席を起きた順に回して全席の要求を渡す（通常の `drain` と同じ順なので、席をまたぐ断りの結果も変わらない）。取り出しは消費なので二重には渡らない。`poll_destroy`（切れ目の返事を覗き、ゴースト切替の予約へ進みうる処理）は回さないので、読み取りのツールが切替を進めることは無い。
- 決定論テストで、`get_status` の覆いが `poll_destroy` を進めないこと（切れ目を待つ印が覆いの後も同じ段にあること）を固定する。

### `scriptbusy` の判定（kanade）

```mermaid
flowchart TD
    Start[StatusQuery] --> Queued{waits not empty or translate wait}
    Queued -- yes --> Busy[script_busy true]
    Queued -- no --> Talk{talk slot active}
    Talk -- no --> Idle[script_busy false]
    Talk -- yes --> Choice{choice ledger active}
    Choice -- yes --> Idle
    Choice -- no --> Busy
```

- 再生の枠は `StartTalk` の時点で立ち、`TalkDone` で下りる。`\x` のクリック待ちは枠が立ったまま＝忙しい（2.5）。
- 選択肢の待ちは、台本を終わりまで表示した知らせで帳簿が置かれるので「再生の終わった後」に当たり、その台本のためには立てない（2.9）。列に別の台本があれば立つ。
- 列（`waits`）に台本があれば、再生の枠が空でも立つ（2.3）。列が止められている間（起動の各段・台詞の切れ目の見張り・終了や切替の保留）もこれで覆う。保留の後に捨てられた台本は列から消えるので、その時点で下りる（2.4）。
- 翻訳の待ち（`State.translate`）は、受け付けた台本がまだ再生を始めていない状態なので忙しいに数える（再生の枠が既に立っていれば重なるだけ）。

## Requirements Traceability

| 要件 | 概要 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 2 本の定義を 2.9.42 の逐語に | 定義と保存 | `DEFINITION` | — |
| 1.2 | 10 本の並びと独自のツールの後置 | 定義と保存 | `TABLE`・`OWN_TABLE` | — |
| 1.3 | 2.9.42 の全文を新しいファイルに保存・2.9.05 は残す | 定義と保存 | `tools-list-ssp-2.9.42.json` | — |
| 1.4 | 出典の記述とテストの基準を 2.9.42 へ | 定義と保存 | `SAVED_LIST`・10 本の doc コメント | — |
| 1.5 | 1 字の違いでテストが落ちる | 定義と保存 | `definitions_are_verbatim_copies_of_saved_list` | — |
| 2.1 | 再生待ち・再生中は `scriptbusy` | 状態の問い合わせの返事 | `script_busy`・`StatusQueryReply::render` | 判定 |
| 2.2 | `sakurascript`・`raise_event` の `OK` の直後 | 状態の問い合わせの返事 | 返事の前に枠が立つ既存の順 | 判定 |
| 2.3 | 列の合間で外さない | 状態の問い合わせの返事 | `waits` を数える | 判定 |
| 2.4 | 全部無くなったら外す | 状態の問い合わせの返事 | `script_busy` | 判定 |
| 2.5 | `\x` の待ちは再生中 | 状態の問い合わせの返事 | 枠が立ったまま | 判定 |
| 2.6 | 他の旗と書式は今のまま | 状態の問い合わせの返事 | `ExecutionStatus` 無改変・`render` | — |
| 2.7 | `scriptbusy` は末尾 | 状態の問い合わせの返事 | `StatusQueryReply::render` | — |
| 2.8 | 宛先の席の台本だけ | 本体の `get_status` | 席ごとの kanade に問う既存の形 | 答え方 |
| 2.9 | 選択肢の待ちでは立てない | 状態の問い合わせの返事 | `choice_active` で外す | 判定 |
| 3.1 | 受理の直後から終わりまで | 本体の `get_status` | 覆い（印を読む） | 答え方 |
| 3.2 | `NG:`・待ちの上限を出さない | 本体の `get_status` | `ask_kanade_covered` | 答え方 |
| 3.3 | 読み直し中のゴーストの名前で解決 | 本体の `get_status` | `active_or_reloading` | 答え方 |
| 3.4 | 終わり（成功・失敗）で外す | 本体の `get_status` | 印が下りれば kanade の答え | 答え方 |
| 3.5 | 終わった後の `raise_event` は届く | 本体の `get_status` | 印は新しい kanade の定常の知らせで下りる（既存） | 答え方 |
| 3.6 | 断られた要求では立てない | 本体の `get_status` | 断りでは印が無い（既存） | 答え方 |
| 3.7 | 出どころと対象を問わず同じ | 本体の `get_status` | 窓口 1 本の印・台本の隙間の閉じ方 | 答え方 |
| 3.8 | `talking` を新たに立てない | 本体の `get_status` | 覆いの答えは `scriptbusy` だけ | 答え方 |
| 3.9 | 他の席には出さない | 本体の `get_status` | 印は席ごと | 答え方 |
| 3.10 | `scriptbusy` を必ず含める | 本体の `get_status` | 覆いの答え | 答え方 |
| 4.1 | `Status` ヘッダに載せない | 状態の問い合わせの返事 | `ExecutionState` に語が無い | — |
| 4.2 | `currentghost.status` に載せない | 状態の問い合わせの返事・文書 | 未実装のまま・テストで固定 | — |
| 4.3 | ヘッダの値は前と同じ | 状態の問い合わせの返事 | `status.rs` 無改変 | — |
| 5.1 | `hide` 無しは今のまま | 本体の `dump_balloon` | 本文の分岐 | — |
| 5.2 | 描き直しの文と絵 | 本体の `dump_balloon` | `balloon_redrawn_text` | — |
| 5.3 | 画面を変えない | 本体の `dump_balloon` | 読み戻しだけの既存の形 | — |
| 5.4 | 指定した項目を描かない | 本体の `dump_balloon` | 印を描く層が無い・`Args::hide` を残す | — |
| 5.5 | 知らない値は `-32602` | `hide` の値の検査 | `tools::check_values` | — |
| 5.6 | 配列でない・文字列でない要素は `-32602` | `hide` の値の検査 | 既存の `check_arguments` | — |
| 5.7 | 宛先・スコープの断りは同じ | 本体の `dump_balloon` | 既存の判定の後に分岐 | — |
| 5.8 | 空の配列は `hide` 無しと同じ | 定義と保存 | `parse` が空の列 | — |
| 5.9 | 重複は 1 回と同じ | 定義と保存 | `parse` が重複を除く | — |
| 5.10 | 大小文字を問わない | 定義と保存・値の検査 | `HideItem::parse` | — |
| 6.1 | survey の 2.9.42 の節 | 文書 | `survey.md` | — |
| 6.2 | 利用者向けの説明 | 文書 | `areka-tools.md` | — |
| 6.3 | `ghost_name` の省略の記述の直し | 文書 | `areka-tools.md` | — |
| 6.4 | 差の一覧の行と古い行の直し | 文書 | 2 つの差の一覧 | — |
| 6.5 | 保存を指す記述を 2.9.42 へ | 文書 | `survey.md` ほか | — |
| 7.1 | 旗の時点のテスト | テスト | kanade の単体と殻・本体 | 判定 |
| 7.2 | 読み直しの間のテスト | テスト | `get_status_reload_tests.rs` | 答え方 |
| 7.3 | SHIORI の値に出ないテスト | テスト | `status_query_tests.rs`・`get_property_tests.rs` | — |
| 7.4 | `hide` のテスト | テスト | areka-mcp と本体の `dump_balloon` | — |
| 7.5 | 定義の一致のテスト | テスト | `tools_tests.rs` | — |

## Components and Interfaces

| 部品 | 層 | 役 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| 定義と保存 | areka-mcp | 定義の逐語・`hide` の詰め替え・保存の JSON | 1.1〜1.5・5.8〜5.10 | 保存の JSON（P0） | Service |
| `hide` の値の検査 | areka-mcp | 知らない値を `-32602` で断る | 5.5・5.6・5.10 | `handler.rs`（P0） | API |
| 状態の問い合わせの返事 | kanade | `scriptbusy` の判定と返事の型 | 2.1〜2.7・2.9・4.1〜4.3 | `State`（P0） | Service・State |
| 本体の `get_status` | 本体 `mcp/` | 読み直しの覆い・宛先の解決・答えの本文 | 2.8・3.1〜3.10 | `ReloadInFlight`（P0）・kanade（P0） | Service |
| 本体の `dump_balloon` | 本体 `mcp/` | `hide` のときの本文の分岐 | 5.1〜5.4・5.7 | 今の重ね合わせ（P1） | Service |
| 文書 | `doc/ssp-mcp/` | 実測の節・差の一覧・利用者向けの説明 | 4.2・6.1〜6.5 | — | — |
| テスト | 各クレート | 決定論テスト | 7.1〜7.5 | 上の全部 | — |

### areka-mcp

#### 定義と保存

| 欄 | 中身 |
|---|---|
| 役 | 10 本の定義を保存した SSP 2.9.42 の `tools/list` と 1 字も違わない形に保ち、`dump_balloon` の `hide` を型の付いた引数へ詰め替える |
| 要件 | 1.1, 1.2, 1.3, 1.4, 1.5, 5.8, 5.9, 5.10 |

**責務と制約**
- `get_status`・`dump_balloon` の `DEFINITION` は保存の JSON の同じツールの 1 個ぶんを逐語で貼る（言い換えない）。他の 8 本は中身が 2.9.42 と同じなので、出典の記述だけを替える。
- 保存の JSON は、SSP 2.9.42 の `POST /api/mcp/v1` に `tools/list` を送った生の HTTP の応答の `result`（2.9.05 の保存と同じ形 `{"tools":[…]}`）。MCP クライアントの表示から写さない（クライアントが `scope` の型を書き換えて見せる見込みがあるため）。
- 2.9.05 の保存は消さない。完了した spec の文書が 2.9.05 を指す記述は直さない。
- `hide` は大小文字を問わず照らし、重複を除き、並びを決まった順にそろえる。空の配列と省略は同じ（空の列）。

**依存**
- Outbound: `doc/ssp-mcp/tools-list-ssp-2.9.42.json` — 定義の一致のテストの基準（P0）
- External: SSP 2.9.42 の MCP サーバー — 保存は設計の段で取得済み（P1・research.md §9.2）

**契約**: Service [x]

##### Service Interface

```rust
// crates/areka-mcp/src/tools/dump_balloon.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HideItem {
    BalloonMarker,
    BalloonNum,
}

impl HideItem {
    /// 値の綴り（理由の文に並べる順）。
    pub const NAMES: [&'static str; 2] = ["balloonmarker", "balloonnum"];
    /// 半角の英字の大小を同じとみなして照らす。前後の空白は除かない。
    pub fn parse(text: &str) -> Option<HideItem>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub scope: Option<i64>,
    pub ghost_name: Option<String>,
    /// 除く項目（昇順・重複なし）。空なら `hide` 無しと同じ。
    pub hide: Vec<HideItem>,
}

/// 検査を通った arguments の `hide` の要素のうち、hide の項目でない値を断る（理由は英文）。
pub(crate) fn check_values(args: &serde_json::Map<String, serde_json::Value>) -> Result<(), String>;
```

- 事前条件: `parse`・`check_values` は `check_arguments` を通った後にしか呼ばれない（`hide` は文字列の配列か、省略か `null`）。
- 事後条件: `Args::hide` は昇順・重複なし。`check_values` が `Ok` なら全要素が `HideItem::parse` で `Some`。
- 不変条件: `DEFINITION` は保存の JSON と 1 字も違わない（テストで守る）。

**実装の注意**
- 結線: `Args` の構造体のリテラルで組む所（areka-mcp と本体のテスト・支え）に `hide` の欄が要る。
- 確かめ: 保存は設計の段で SSP 2.9.42（`serverInfo.version`）から生の HTTP で取り、2.9.05 の保存と同じ書式（2 字下げ・非 ASCII をそのまま・末尾に改行）で `doc/ssp-mcp/tools-list-ssp-2.9.42.json` に置いた。2.9.05 との違いは `get_status` の説明文と `dump_balloon` の `hide` の 2 つだけ（`scope` は `integer` のまま）。`hide` に配列でない値・文字列でない要素を送ったときの SSP の答えは `-32602`・`Invalid params`（research.md §9.2）。
- 危うさ: 2.9.42 の生の応答に、brief の機械の突き合わせで見えなかった違いがあれば、定義の一致のテストが落ちて見つかる（そのときは違いを survey に書き、定義を逐語に合わせる）。

#### `hide` の値の検査

| 欄 | 中身 |
|---|---|
| 役 | schema に `enum` が無い `hide` の要素の値を、定義の外の表で調べて `-32602` にする |
| 要件 | 5.5, 5.6, 5.10 |

**責務と制約**
- 定義は逐語なので `items.enum` を足せない。値の表の正本は `HideItem`（`tools/dump_balloon.rs`）。
- `tools/mod.rs` の `check_values(tool: &str, args)` がツールの名前で振り分ける（今は `dump_balloon` だけ・ほかは `Ok`）。
- `handler.rs` は `check_arguments` が通った後に `check_values` を呼び、`Err(reason)` を `check_arguments` の誤りと同じ `ErrorData::invalid_params(reason, None)` にする。
- 理由の文: `argument hide items must be one of balloonmarker, balloonnum`。既存の決まり（英文の理由・`failed to deserialize parameters:` で始めない）に従う。SSP は `message`・`data` とも `Invalid params` なので、違いは差の一覧に書く。
- 配列でない値・文字列でない要素は既存の `check_arguments` が `argument hide must be array` ／ `argument hide must be array of string` で断る（5.6・変更なし）。

**契約**: API [x]

##### API Contract

| 方法 | 入口 | 要求 | 応答 | 誤り |
|---|---|---|---|---|
| `tools/call` | `dump_balloon` | `hide`: 文字列の配列（省略可） | ツールの結果（`OK:`／`NG:`＋絵） | `-32602`（配列でない・文字列でない要素・hide の項目でない値） |

**実装の注意**
- 結線: `handler.rs` の検査の段は 1 か所。`tools/bridge.rs`・`server.rs` には触らない。
- 危うさ: 値の表がツールの名前の文字列で結ばれる。名前は `DEFINITION` の `name` と同じ綴りで、テスト（知らない値が `-32602` になること）が食い違いを見つける。

### kanade

#### 状態の問い合わせの返事

| 欄 | 中身 |
|---|---|
| 役 | 知らせの間の `State` から、SHIORI と同じ `ExecutionStatus` と「台本が忙しいか」を同じ時点で取り、1 回の返事で返す |
| 要件 | 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.9, 4.1, 4.2, 4.3 |

**責務と制約**
- 判定 `script_busy` は純粋な関数で、`ExecutionSnapshot` の `talk_active`・`choice_active` と「列に台本があるか（`waits` が空でない、または翻訳の待ちがある）」だけを読む。運行表には判断を足さない。
- `ExecutionStatus::derive` と `ExecutionState` は無改変。`SCRIPT_BUSY` の綴りはこの部品だけが持ち、`StatusQueryReply::render` だけが出す。SHIORI の要求は `ExecutionSnapshot` → `ExecutionStatus` の今の道のままで、`StatusQueryReply` を経ない。
- `answer` は `actor.rs` の `answer_status` を移したもの。受け手がもう居ないときは今と同じ `debug!(status_query_reply_dropped)`。

**依存**
- Inbound: 本体の `get_status`（返事を読む・P0）、後に `sstp-receive`（P2）
- Outbound: `crate::schedule::State` — `snapshot()`・`waits`・`translate` を読む（P0）

**契約**: Service [x] / State [x]

##### Service Interface

```rust
// crates/areka-kanade/src/status_query.rs
/// `get_status`（と SSTP の GetStatus）だけが出す旗の綴り。SHIORI の `Status` には出さない。
pub const SCRIPT_BUSY: &str = "scriptbusy";

/// 状態の問い合わせの返事（同じ時点の値の組）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusQueryReply {
    /// SHIORI へ送る `Status` と同じ集合。
    pub status: ExecutionStatus,
    /// 再生待ちまたは再生中の台本があるか。
    pub script_busy: bool,
}

impl StatusQueryReply {
    /// 語をカンマでつないだ本文。`scriptbusy` は末尾。何も無ければ空の文字列。
    pub fn render(&self) -> String;
}

/// 台本が忙しいかの判定（純粋）。選択肢の待ちに入った台本は再生の終わった後として扱う。
pub(crate) fn script_busy(snapshot: &ExecutionSnapshot, queued: bool) -> bool;

/// `KanadeMsg::StatusQuery` に答える（読むだけ）。
pub(crate) fn answer(state: &State, reply: ReplySender<StatusQueryReply>);
```

- 事前条件: `answer` は殻が知らせと知らせの間に呼ぶ（SHIORI との往復の最中には呼ばれない・今の形のまま）。
- 事後条件: `render` は `status.render()` の値の後ろに、`script_busy` なら `,scriptbusy`（値が無ければ `scriptbusy` だけ）を付ける。
- 不変条件: `script_busy(s, q) == (s.talk_active && !s.choice_active) || q`。

##### State Management

- 状態の持ち主は kanade の `State`（再生の枠 `phase`・選択帳簿 `choice`・列 `waits`・翻訳の待ち `translate`）。新しい欄は足さない。
- 返事は 1 回の問い合わせで同じ時点の値をそろえる（`talking` と `scriptbusy` が別の時点にならない）。

**実装の注意**
- 結線: `msg.rs` の `StatusQuery` の返信端の型を替え、`actor.rs` の腕を `crate::status_query::answer(&state, reply)` にする。`lib.rs` に mod と再公開の行。返事の型を推論で受ける既存のテスト（areka-session の `ghost_switch_talk_clock_tests.rs`）は触らずに通る。
- 確かめ: 翻訳の待ちが知らせの切れ目で見えるか（見えなければ数えても重なるだけ）を、実装の段で `translate_test.rs` の形で確かめる。
- 危うさ: 返事の型を使うテスト（kanade の殻のテスト・本体の `get_status`・`resolve`・`check_script` のテスト）が一斉に変わる。

### 本体 `mcp/`

#### 本体の `get_status`

| 欄 | 中身 |
|---|---|
| 役 | 宛先の席に読み直しの印があれば `scriptbusy` と答え、無ければ kanade の返事を本文にする |
| 要件 | 2.8, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 3.10 |

**責務と制約**
- 覆い: `areka_session::reload::accept_script_requests(world)` で溜まった台本の読み直しの要求を窓口へ渡してから、`in_seat_map::<ReloadInFlight>(world, seat)` を読む。在れば本文 `scriptbusy`（`isError: false`）。
- 覆いは問い合わせの前・返事を待つ毎フレーム・返事が届いた時・返信端が落ちた時・送れなかった時・送り口が無い時に確かめ、在ればそれで答える。無ければ今の答え方（返事の本文・「降りた」の `NG:`・送り口が無いときの `NG:Status is not available` と `warn!`）。
- 宛先の解決: `ToolCall::GetStatus` だけ、`active_or_reloading(world)` の一覧で解く。起きた順の席のうち、実行系のある席は `active()` と同じ値、実行系が無くても印のある席は、名前に印の `ghost` 欄（`get_active_ghost_list` と同じ綴り）、ルートフォルダに席の `GhostSession::ghost_dir()`（席が無ければ空のパス）を使う。省いたときの宛先は起きた順で最も後の席（今の決まりのまま）。
- 他のツールの解決と答えは変えない（`ask_kanade` は覆い無しで `ask_kanade_covered` に委ねる）。

**依存**
- Inbound: `mcp::dispatch`（P0）
- Outbound: `areka_session::reload::{ReloadInFlight, accept_script_requests}`（印は読むだけ・P0）、`areka_kanade::StatusQueryReply`（P0）、`areka_placement::seat::{in_seat_map, GhostSeatIndex}`（P0）

**契約**: Service [x]

##### Service Interface

```rust
// crates/areka/src/mcp/resolve.rs
/// 起きた順の席のうち、実行系のある席と、実行系が無くても読み直しの印のある席を数える（get_status の宛先）。
pub(crate) fn active_or_reloading(world: &World) -> Vec<ActiveGhost>;

/// `ask_kanade` に覆いを足したもの。`cover` が `Some` を返したら、その場でそれを答えにする。
pub(crate) fn ask_kanade_covered<T: Send + 'static>(
    world: &mut World,
    ghost: &ActiveGhost,
    ghost_name: Option<&str>,
    ask: KanadeAsk,
    reply: ReplyTo,
    msg: impl FnOnce(ReplySender<T>) -> KanadeMsg,
    answer: impl FnMut(T, &'static str) -> ToolOutcome + 'static,
    cover: impl FnMut(&mut World) -> Option<ToolOutcome> + 'static,
);

// crates/areka/src/mcp/get_status.rs
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo);
```

- 事前条件: `handle` は UI スレッドの Input 段（`mcp::drain`）から呼ばれる。
- 事後条件: 宛先の席に印がある間に覆いが確かめられたなら、答えは `scriptbusy` で `NG:` ではない。
- 不変条件: 覆いの答えは `scriptbusy` だけ（`talking` を含めない）。他の席の印は読まない。

**実装の注意**
- 結線: `mod.rs` の `GetStatus` の腕で一覧を替えるだけ。系の登録の順（`mcp::drain` と `reload::drain` の前後）は変えない（覆いが要求の受け渡しを自分で済ませるので順に頼らない）。
- 確かめ: 席が実行系の無いままフレームをまたぐ場面（切替先を起こすのを待つ場合）が読み直しで起きるかは未確かめ。起きなくても `active_or_reloading` は `active()` と同じ一覧を返すだけで害は無い。
- 危うさ: 実行系の無い間は `sakura.name` で引けない（印に無いため）。差の一覧には載せず、決定論テストで名前と省略の 2 つを固定する。

#### 本体の `dump_balloon`

| 欄 | 中身 |
|---|---|
| 役 | `hide` が空でないとき、答えの本文を描き直しの文にする。絵は今の重ね合わせ |
| 要件 | 5.1, 5.2, 5.3, 5.4, 5.7 |

**責務と制約**
- 判定（窓・スコープ・宛先）は今のまま先に行い、断りは `hide` の有無によらず同じ `NG:`（5.7）。
- 成功の本文は `hide` が空なら `balloon_text(scope)`（今のまま）、空でなければ `balloon_redrawn_text(scope)`＝`balloon of scope <N> redrawn from its current state without the hidden items (before scaling and transparency)`。
- 絵は呼ばれた時点で今の文字の面と矢印の面を読み戻し、最後に表示した背景に重ねる今の道（GPU の読み戻し・別スレッドの重ね合わせ）。印（`balloonmarker`・`balloonnum`）は描いていないので外す層は無く、`hide` の絵は除くものの無い今の状態の絵になる（5.4）。画面の表示には触らない（5.3）。
- 層の組み立てに `hide` を渡す口は今は置かない。`balloon-markers` が印の層を足すときに `Args::hide` を読んで外す（Revalidation Triggers）。

**契約**: Service [x]（`handle` の形は今のまま・本文の分岐だけ）

**実装の注意**
- 確かめ: 隠したバルーンへの `hide` の SSP の答えは未実測。areka は隠していても最後に表示した背景と今の文字の面を重ねる（今の `as last drawn` と同じ素）。差の一覧に未実測の行として書く。

### 文書

**責務**（要件 4.2, 6.1, 6.2, 6.3, 6.4, 6.5）
- `survey.md`: 新しい節「SSP 2.9.42 の実測」に、`tools/list` の 2.9.05 との違い 2 つ、`scriptbusy` の実測（旗の並び・`\x`・選択肢の待ち・`raise_event` の直後・列の合間・読み直しの直後の `talking,scriptbusy`）、`hide` の実測（成功の文・空・重複・大小文字・`-32602`）、変わっていないと確かめた文言と輸送、SSP の側で直った欠陥（`get_log` の逆斜線・`get_expression_table` の文字化け）を書く。読み直しの対象ごとの測り（3.7・research.md §9.2）も同じ節に書く。保存を指す記述を 2.9.42 へ。
- `areka-tools.md`: 新しい節「SSP と同じツールの使い方」に、`scriptbusy` の意味（読み直しの間を含む）、読み直しの後の待ち方（`talking` と `scriptbusy` が両方消えるまで待つ）、`dump_balloon` の `hide` を書く。14・27・323 行の「`ghost_name` を省くと起動中の 1 体」を「2 体以上が起きているときは最も後に起きた席」に直す。
- `get-status-diff-areka.md`: 行を足す — `scriptbusy` の出る条件、読み直しの間の答え（areka は `scriptbusy` だけ・SSP は `talking,scriptbusy`・3.8）、読み直しの対象ごとの SSP の答え（ゴーストは約 0.9 秒 `NG:Cannot find active ghost…` の後に `talking,scriptbusy`・シェル・バルーン・descript は 100ms 以内に済み旗を捉えられない・SHIORI はぱすたの開発のセッションの実測で `talking,scriptbusy`。areka は対象を問わず読み直しの間ずっと `scriptbusy`・3.7）、選択肢の待ちの間の `talking`（areka は `talking,choosing`・SSP は `choosing`）、`currentghost.status` は areka に無いこと（4.2）。「ゴーストの切替の途中に届いた呼び出し」の行に、読み直しの間は `NG:` でなく `scriptbusy` と答えることを書き分ける。
- `dump-images-diff-areka.md`: 行を足す — `hide` の知らない値の `message` の文（5.5）、`hide` に配列でない値・文字列でない要素（SSP は `-32602`・`Invalid params`、areka は既存の理由の文）、隠したバルーンへの `hide`（未実測）。「矢印を描かない」の古い行を、矢印の面を重ねる今の振る舞いに直す。
- `transport-diff-areka.md`・`doc/README.md`: 保存を指す記述を 2.9.42 へ。

## Data Models

### Domain Model

- `StatusQueryReply`（値オブジェクト）: `status: ExecutionStatus`＋`script_busy: bool`。同じ時点の 1 組。`ExecutionStatus` には変換されない（SHIORI へ出る道が無い）。
- `HideItem`（列挙）: `BalloonMarker`・`BalloonNum`。綴りは小文字が正本、照らすのは大小文字を問わない。
- `ReloadInFlight`（既存・読むだけ）: 席ごとに高々 1 つ。在る間が読み直しの間。

### Data Contracts & Integration

- `get_status` の本文: 正典順の語のカンマ連結、その後ろに `scriptbusy`。読み直しの間は `scriptbusy` だけ。何も無ければ空の本文。`isError: false`。
- `dump_balloon` の `hide`: JSON の文字列の配列。値は `balloonmarker`・`balloonnum`（大小文字を問わない）。空・重複は受ける。
- 保存の JSON: `{"tools":[…]}`（`tools/list` の `result`）。UTF-8・SSP の応答の並びのまま。

## Error Handling

### Error Strategy

- 引数の誤り（`hide` の型・要素の型・値）は `handler.rs` の検査の段で JSON-RPC の `-32602` にし、ツールの処理を呼ばない。
- 読み直しの間は `get_status` を誤りにしない（覆いが先に答える）。読み直しでない場面の「降りた」「送り口が無い」「待ちの上限」は今の答え方のまま。
- `dump_balloon` の断り（無いスコープ・宛先が居ない・窓が無い）は `hide` の有無によらず今の `NG:`。

### Monitoring

- 新しい失敗の枝は作らない。既存の `warn!(mcp_get_status_unavailable)`・`debug!(mcp_get_status_kanade_gone)`・`debug!(mcp_get_status_reply_dropped)`・`debug!(status_query_reply_dropped)` は覆いで答えなかったときだけ出る（覆いで答えたときは失敗ではない）。
- 成功の枝は今と同じく記録を出さない（橋が `debug!` を 1 行残す）。`-32602` の断りは橋の既存の記録に乗る。
- 台本の読み直しの要求を `get_status` が取り出したときの記録は、窓口の既存の `reload_started`／`reload_refused` がそのまま残す。

## Testing Strategy

### 単体テスト（kanade・areka-mcp）

- `status_query_tests.rs`: `script_busy` の真理表（枠あり・選択なし→真、枠あり・選択あり→偽、枠なし・列あり→真、選択あり・列あり→真、全部なし→偽）。`StatusQueryReply::render` の 4 通り（`talking,balloon(0=0),scriptbusy`・`scriptbusy` だけ・`scriptbusy` 無し・空）（2.1・2.3〜2.5・2.7・2.9・7.1）。
- `status_query_tests.rs`: 列に台本を積み再生の枠を立てた `State` で、`answer` の返事は `scriptbusy` を含み、同じ `State` から作る SHIORI の `ExecutionStatus::derive(&state.snapshot()).render()` は `scriptbusy` を含まず、語と並びが前と同じ（4.1・4.3・7.3）。
- `tools_tests.rs`: 10 本の定義が保存した 2.9.42 の JSON と一致（1.1・1.2・1.5・7.5）。`dump_balloon::parse` の `hide`: 空→空の列、重複→1 つ、`BalloonMarker`→`BalloonMarker`、並びの正規化（5.8〜5.10・7.4）。
- `handler_tests.rs`: `hide:["bogus"]` → `-32602` と理由の文、`hide:"balloonmarker"` → `-32602`、`hide:[1]` → `-32602`、`hide:["BalloonNum"]` → 通る（5.5・5.6・5.10・7.4）。

### 結合テスト（kanade の殻・本体の `mcp/`）

- `status_query_script_busy_test.rs`（kanade の殻）: `SstpSend` の返事の直後の問い合わせに `scriptbusy`（2.2）。`RaiseEvent` が台本を再生する返事の直後に `scriptbusy`（2.2）。`nobreak` の SEND で列に積んだ台本が始まる前は `talking` 無しで `scriptbusy` 有り（2.3）。`\x` のクリック待ちで `scriptbusy`（2.5）。選択肢の待ちで `scriptbusy` 無し（2.9）。`TalkDone` の後は無し（2.4）（7.1）。
- `get_status_tests.rs`: 偽の kanade の返事 `StatusQueryReply` の本文がそのまま答えになる。2 つの席で、他の席だけが忙しいとき宛先の答えに `scriptbusy` が無い（2.6・2.8・7.1）。
- `get_status_reload_tests.rs`: 席に印を置くと kanade に問わずに `scriptbusy`（3.1・3.10）。印があり kanade の送り口が閉じていても `scriptbusy`（`NG:` でない・3.2）。印があり返事が来ないまま毎フレーム覗いても `scriptbusy` で答え、待ちの上限に掛からない（3.2）。実行系の無い席に印があるとき、印の名前と省略の両方で解ける（3.3）。他の席の印は宛先の答えに出ない（3.9）。印を下ろした後は kanade の答え（3.4）。読み直しの窓口で成功と失敗の終わりまで進めた後に `scriptbusy` が無い（3.4・7.2）。断られた要求の後に `scriptbusy` が無い（3.6・7.2）。受信端に台本の読み直しの要求を入れ、偽の kanade が空の返事を返したとき、答えが `scriptbusy`（台本の隙間・3.7）。印が下りた後の `raise_event` が席の今の kanade に届く（3.5）。
- `get_property_tests.rs`: 台本の再生中に `currentghost.status` を読んだ答えに `scriptbusy` が無い（今は `NG:Cannot find such property name.` のまま・4.2・7.3）。
- `dump_balloon_tests.rs`: `hide` 無し・空の配列は `as last drawn` の文（5.1・5.8）。`hide:["balloonmarker"]`・重複・大小文字違いは描き直しの文（5.2・5.9・5.10）。無いスコープに `hide` を付けても同じ `NG:`（5.7）（7.4）。

### 実機

- 受け入れの条件にはしない（要件の Boundary Context）。SSP から取るのは 2.9.42 の `tools/list` の保存と、3.7 の読み直しの対象ごとの測りだけ。

## Open Questions / Risks

- **台本の読み直しの隙間の前提（確かめ済み）**: 受け口の送り出しは、その台本の `TalkDone` より前に同じ再生のスレッドで行われる（`player.tick` が合図を同期で出し、その後に `send_done`＝`areka-sakura/src/drive.rs` 357〜372 行。合図の `emit` は `tx.send`＝`areka-runtime/src/reload_cue.rs` 79〜80 行。配り手は Done を受けてから `TalkDone` を送る＝`areka-ghost/src/dispatcher.rs` 312〜322 行）。`get_status_reload_tests.rs` の隙間のテストで固定する。
- **UI スレッドが止まる間の待ちの上限**: 「`NG:` と 10 秒の待ちの上限が出ない」は UI スレッドが回っていることが前提。10 秒の上限は中継の側（`areka-mcp` の `tools/bridge.rs` 113〜116 行）にあり、`switch_to`・`rebuild_runtime_in_place` が UI スレッドで長く同期で走れば、覆いが確かめる前に上限に掛かりうる。本設計はこの上限を変えない（UI スレッドを長く止めないことは読み直しの側の持ち物）。
- **読み直しの対象ごとの SSP の測り（3.7）**: 設計の段で済ませた（research.md §9.2）。areka の振る舞いは変えず、違いを差の一覧に書く。
- **翻訳の待ちを数えること**: 意味の上で「受け付けて再生を始めていない台本」なので数える。知らせの切れ目で見えなければ重なるだけ。

### 設計の討議で確定したこと

1. **読み直しの間の答えの形**: `scriptbusy` だけを返し、kanade に問わない（案 R1）。どの対象でも `NG:` と待ちの上限が出ないことを構造で保つ。読み直しの間に `talking`・`balloon(…)` が答えから消えることは 3.8・3.10 の許す範囲。
2. **台本の `\![reload,…]` の隙間の閉じ方**: `reload.rs` に要求の受け渡しだけの `accept_script_requests` を切り出し、`get_status` の覆いはそれを呼んでから印を読む。`reload::drain` 全体（`poll_destroy` を含む）は呼ばない。受け口に「送ったがまだ受理していない数」を持たせる案は、読み直しの最中を表す持ち物が 2 つに分かれるので採らない。
3. **`hide` の値の検査**: `handler.rs` の検査の段で、ツールの名前で引く値の検査（案 H1）。`message` は `argument hide items must be one of balloonmarker, balloonnum`（SSP は `Invalid params`・違いは差の一覧へ）。
4. **`hide` の絵**: 今の重ね合わせのまま本文だけを描き直しの文にする（案 D1）。印の層を外すのは `balloon-markers` の持ち物（Revalidation Triggers）。
5. **`currentghost.status` のテストの形（4.2・7.3）**: 台本の再生中に `get_property` で読んだ答えに `scriptbusy` が無いことを固定し、`currentghost-property-others` には値を `ExecutionStatus` から作ることを Revalidation Triggers で申し送る。
6. **実行系の無い読み直し中の席の宛先**: `get_status` だけ、印のある席を宛先の一覧に入れ、名前は印の `ghost` 欄で引く。ほかのツールの宛先は今のまま。
7. **SSP の測り**: 読み直しの対象ごとの測り（3.7）、2.9.42 の `tools/list` の生の HTTP での保存、`hide` に配列でない値を渡したときの答えを、設計の段で 1 回の SSP の起動にまとめて測る（`reload` 4 回は開発者の承認を得た）。結果は research.md §9 に書く。
