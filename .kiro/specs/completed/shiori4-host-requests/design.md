# Design Document

> 実物の確認は **2026-12-03・本ブランチ**（main `85f5cd9c` の上）。コードは「何の定義か」（型名・関数名＋ファイルパス）で指す。
> 語の正本は上流 `ekicyou/shiori4` の `doc/host-protocol.md`（以下「host-protocol」・areka が引く版は `shiori4_host` 0.1.1）。調べの詳細と捨てた案は `research.md` の 10 章。
> 入力だけでは決めきれなかった所は、2026-12-03 の設計討議で決めた。決めは末尾の「確定事項」にまとめてある。

## Overview

**Purpose**: v4 の SHIORI からベースウェアへの 3 つの口（同期の問い合わせ・post・log）に、areka の本体が答える中身を入れる。ゴーストの作者は、台本を通さずにプロパティを読み書きでき、好きな時に台本の再生とイベントを頼め、頼んだ台本の行方（最後まで流れた・切られた・流れなかった）を `OnHostComplete` で知れる。

**Users**: v4 の SHIORI を書くゴーストの作者と、記録で post の行方を追う人。

**Impact**: 今は既定の断り（`RejectingHostSink`）である受け側を、`areka-ghost` の本物の受け側に替える。kanade の運行表に、再生を待たせる列と、完了の知らせの帳簿を足す。殻（`actor.rs`）の「一括を全部実行し、最後の往復の答えだけを入れ直す」形は変えない。SHIORI/3.0 の DLL・v3 互換モード・MCP の動きは変えない。

### Goals

- `getproperty`／`setproperty` が、台本の指令・MCP と同じ 1 つの読み口・書き口・判定を通る（要件 1〜3）。
- post の `SEND`／`NOTIFY` が、MCP の `sakurascript`／`raise_event` と同じ運行表の腕を通る。入口ごとの違いは「頼んだ者」の値 1 つに集める（要件 4〜6・11）。
- 待ちの列と完了の知らせの順を、運行表の純粋な `step` の出口の規則 4 つで決め、実際の時間に頼らない試験で確かめられる（要件 7〜10・13.5）。
- 列も完了も無いとき、`step` の結果が本 spec の前と同じである（要件 13.1〜13.4）。

### Non-Goals

- host-protocol の語を決める・変えること。SSTP の受け口そのもの（`sstp-receive`）。
- `\t`（`sakura-time-critical`）・`\x` の待ち（`talk-fast-forward`）・台本の `\![raise]`（`sakura-raise-directive`）の実装。
- MCP の `sakurascript`／`raise_event` に `nobreak`・`notranslate` を足すこと。
- 同じプロセスで SHIORI を読む試験用の道（`ShioriWiring::InProc`）への結線（`shiori4-com-retire` が消す）。
- 断る `NOTIFY` のイベント名を置くこと（断る形 400＋`Reason: forbidden` だけを席として持つ）。
- 殻の一括の実行の形（`drive_translating`・`execute_batch`）を変えること。

## Boundary Commitments

### This Spec Owns

- **本体の受け側** `GhostHostSink`（`areka-ghost`）: 問い合わせに答える・post を読んで kanade へ渡す・log を記録へ出す。
- **post の読み方**（`Command`・`Script`・`Event`・`Reference*`・`Option`・`Tag` と、不正の決め）。
- **kanade の入口の広げ方**: メッセージ `KanadeMsg::HostPost`（返事なし）と、運行表の入力に載る「頼んだ者」`SstpAsk`。
- **待ちの列** `WaitQueue` と、その並び・取り出し・捨ての決まり。
- **完了の帳簿** `CompleteState`（結果の決め・送る順・終了や切り替えとの前後）と、`OnHostComplete` の要求の組み立て。
- **追加のヘッダの席**: `RequestHeaders::extra`（`areka-shiori-client`）と、`EventId::HostComplete` が運ぶ値。
- post から起きた要求・台本の出どころの定数 `ScriptOrigin::HOST_POST`。
- 上の全部の記録（`target: "kanade"` と受け側の記録）。

### Out of Boundary

- 受け側の口の形（`HostRequestSink`）・受信スレッド・helper との運び（`shiori4-api`・着地済み）。本 spec は口の約束を守る側。
- 名前ごとの書ける・書けないの決め（鍵の表 `rule_of`）と、読み書きの口（`SylphyaReader::resolve_dotted_str`・`Kvs::set`）の中身。
- 台本の指令 `\![get,property]`・`\![set,property]`（`property-query-channels`）と、その書きの列（`PropWriteQueue`）。
- 再生の層（`areka-sakura`・dispatcher）。トークの終わりは今の `TalkDone` をそのまま使い、新しい知らせを足さない。
- 殻の往復の実行（`round_trip_request`・`round_trip_raw`）と、エラー応答を 204 に写す決まり。
- `Cargo.toml`・`Cargo.lock`（どのクレートの依存も足さない・変えない）。

### Allowed Dependencies

- `areka-ghost` → `areka-shiori-client`（`HostRequestSink`・公開し直した `host_protocol`）・`areka-sylphya`（読みと書きの口）・`areka-kanade`（`KanadeMsg`・`HostPost`・`sstp::validate_notify`）。どれも今ある依存。
- `areka-kanade` → `areka-talk`（`ScriptOrigin`）。`areka-shiori-client` への依存は今どおり `shiori/real.rs` に閉じる（`Cargo.toml` に今も在る）。**運行表（`schedule/`）と `host_post` は `areka-shiori-client` を引かない。kanade は `areka-sylphya` を引かない**（今のまま）。
- `areka-shiori-client` → `shiori4_host`（今ある依存）。`shiori4_host::protocol` を `host_protocol` の名で公開し直す。
- 運行表の中の向き: `crate::host_post`（型）← `schedule::sstp` ← `schedule::wait_queue` ← `schedule::host_complete` ← `schedule::post_settle` ← `schedule::step`。逆向きに引かない。

### Revalidation Triggers

- `HostRequestSink` の約束（呼ばれるスレッド・待ってよい相手）が変わる → `GhostHostSink` を見直す。
- host-protocol の語（第 3〜8 章）が変わる・`shiori4_host` の版が上がる → 受け側の読みと、kanade の語の定数を照らす試験を見直す。
- 殻が一括の往復の結果の入れ直し方を変える → 出口の規則 ⑵⑷ を見直す。
- `Phase` に相が足される → 「生きている相」「SHIORI へ送れる相」の分け（`post_settle`）を見直す。
- `sstp-receive` が SSTP の `nobreak` を列へ乗せる → `SstpAsk` に値を足すだけで済むかを確かめる。
- `talk-fast-forward`・`sakura-time-critical`・`sakura-raise-directive` → 末尾の「後の spec への申し送り」。

## Architecture

### Existing Architecture Analysis

- **受け側の口**: `HostRequestSink`（`request`／`post`／`log`）は受信スレッド 1 本から呼ばれる。SHIORI が要求に答えている最中にも呼ばれる。shiori アクターと、それを同期で待つ者（＝kanade）を待ってはならない。
- **kanade の殻**: 1 つのメッセージを処理する間、運行表の `step` が返した一括を先頭から全部実行し、**最後の往復の答えだけ**を次の `step` へ入れ直す。往復が尽きるまで繰り返す（以下、この繰り返し全体を「1 つの依頼の処理」と呼ぶ）。SHIORI との往復も翻訳（`OnTranslate`）も同期で、この中で済む。
- **運行表**: `step` は純粋な関数。`route`（腕への振り分け）の前後に、出口の規則（`translate::before`／`after`・`talk_origin::stamp`・`talk_gap::observe`・`balloon_events::settle`）が並ぶ。
- **トークの枠は 1 つ**（`Phase::Steady{talk}`）。置き換えは `start_talk` が枠を書き換えるだけで、切られた側のために何かをする所は無い。
- **出どころ**: 要求の 4 つのヘッダは `EventId` の種類から `RequestOrigin::of_event` が決める。呼び手は選べない。
- **結線**: 受け側を渡す所（`runtime.rs` の `ShioriWiring::Helper` の腕）は、kanade の送り口より先に在る。同じ関数に、先に作った線 `down_tx` を後から kanade へ中継する先例（`down-relay`）が在る。

この形から出る設計の芯は 2 つ。

1. **1 つの一括に、答えを使う往復を 2 つ並べない。** 並べると片方の答えを失う。完了の知らせは、ほかの往復が尽きた一括にだけ 1 本足す。
2. **「切られた」を腕ごとに拾わない。** 枠を書き換える腕は多い（選択肢・マウス・時間切れ・通常の応答・SEND）。`step` の入口で控えを取り、出口で枠と見比べて決める。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Helper
        Shiori[v4 SHIORI]
    end
    subgraph ShioriClient[areka-shiori-client]
        Inbox[HostInbox 受信スレッド]
        Builder[共有の組み立て push_header_lines]
    end
    subgraph Ghost[areka-ghost]
        Sink[GhostHostSink]
        Parse[host_post_parse]
        Relay[down-relay]
    end
    subgraph Sylphya[areka-sylphya]
        Reader[SylphyaReader]
        Kvs[Kvs]
    end
    subgraph Kanade[areka-kanade]
        Shell[殻 actor]
        Arms[sstp の腕]
        Settle[post_settle 出口の規則]
        Queue[WaitQueue]
        Complete[CompleteState]
        Real[shiori real]
    end
    Shiori --> Inbox
    Inbox --> Sink
    Sink --> Reader
    Sink --> Kvs
    Sink --> Parse
    Sink --> Relay
    Relay --> Shell
    Shell --> Arms
    Arms --> Queue
    Arms --> Complete
    Settle --> Queue
    Settle --> Complete
    Shell --> Real
    Real --> Builder
    Builder --> Shiori
```

**Architecture Integration**:

- **選んだ形**: 入口のメッセージは post 用を足す（返事なし）。運行表の入力は今の `SstpSend`／`SstpNotify` のまま、「頼んだ者」`SstpAsk` を 1 つ持たせる（ギャップ分析の案 C）。判断（受け付け・掃除・置き換え・列）は運行表の 1 か所に残る。
- **列と完了は `step` の出口の規則**として足す。腕は「列へ入れる」「完了を控える」だけを行い、取り出し・送出・終了との前後は規則が決める。
- **守る今の形**: 殻の一括の実行・送出の檻（`refuse_unless_allowed`）・`ShioriCall` の形・出どころを `EventId` から導く規則・翻訳の出口の規則・`accepts` の判定。
- **足す部品の理由**: `WaitQueue`（待たせる所が無い）・`CompleteState`（完了を覚える所が無い）・`post_settle`（4 つの規則の順を 1 か所に書く）・`GhostHostSink`（受け側の中身）・`host_post_parse`（語の読み・純粋）。
- **steering との整合**: kanade は sylphya を引かず、shiori-client に触れるのは今どおり `shiori/real.rs` だけ。v4 だけの語（`Tag`・結果の `Status`）は、線の組み立てでは汎用の「追加のヘッダ」の席に入る。1,000 行に近いファイル（`steady.rs`・`events.rs`・`actor.rs`・`runtime.rs`）へは数行しか足さず、中身は新しい兄弟ファイルに置く。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 語の解析と応答の組み立て | `shiori4_host::protocol` 0.1.1（`Headers`・定数・`getproperty_response`・`rejection_response`） | 問い合わせと post の読み・問い合わせの答え | `areka-shiori-client` が `host_protocol` の名で公開し直す。`host_complete` は使わない（下の決め） |
| プロパティ | `areka-sylphya`（`SylphyaReader::resolve_dotted_str`・`Kvs::set`・`WriteOutcome`） | `getproperty`／`setproperty` の中身 | 呼ぶだけ |
| 運行 | `areka-kanade` の運行表（純粋な `step`） | 入口・列・完了・順 | 新しい依存なし |
| 線の組み立て | `areka-shiori-client` の `push_header_lines` | `Tag`・`Status` の行を書く | `RequestHeaders::extra` を足す |
| 記録 | `tracing` | 要件 12 | steering `logging.md` |

新しい外部の依存は 0。`Cargo.lock` は変わらない。

## File Structure Plan

### Directory Structure

```
crates/areka-kanade/src/
├── host_post.rs                     # 新: 入口の型（HostPost・PostOptions・PostTicket）と完了の語の定数
├── actor_host_post.rs               # 新: 殻の写し（KanadeMsg::HostPost → Input）
├── actor_host_post_tests.rs         # 新: 殻の写しと post の受け箱
├── actor_host_complete_tests.rs     # 新: 殻の一括の実行で OnHostComplete が並べた順に出る
├── shiori/
│   ├── real_host_post_tests.rs      # 新: 追加のヘッダと完了の語の綴り
│   └── real_shutdown_bound_tests.rs # 新: 完了の控えが残っても終了が見張りの上限の内に終わる
└── schedule/
    ├── wait_queue.rs                # 新: 待ちの列（Waiting・WaitQueue・入れる・捨てる・先頭を始める）
    ├── host_complete.rs             # 新: 完了の帳簿（結果・控え・送出・応答の腕・要求の組み立て）
    ├── post_settle.rs               # 新: step の入口の控えと出口の規則 4 つ（順の正本）
    ├── wait_queue_tests.rs          # 新: 列の単体
    ├── host_complete_tests.rs       # 新: 結果の決めと要求の形
    ├── host_complete_reply_tests.rs # 新: OnHostComplete の応答の腕
    ├── post_settle_order_tests.rs   # 新: 順の筋書き（step の列で確かめる）
    ├── post_settle_shutdown_tests.rs# 新: 終了・切り替えとの前後
    ├── post_settle_idle_tests.rs    # 新: 列も完了も無いとき何も変えない
    ├── post_settle_invariant_tests.rs # 新: Tag ごとの完了がちょうど 1 つ
    ├── sstp_post_tests.rs           # 新: post の頼みで腕が分かれる所（SEND）
    ├── sstp_notify_post_tests.rs    # 新: post の NOTIFY の分かれ
    └── sstp_origin_invariant_tests.rs # 新: MCP の頼みの出どころと行動の列が今と同じ
crates/areka-ghost/src/
├── host_request_sink.rs             # 新: GhostHostSink（問い合わせの答え・post の受け渡し・log）
├── host_post_parse.rs               # 新: post の原文 → HostPost（純粋）
├── host_request_sink_tests.rs       # 新: 問い合わせの答え
├── host_request_sink_port_tests.rs  # 新: 受け側の口（post・log・送り口を閉じる）
└── host_post_parse_tests.rs         # 新
crates/areka-ghost/tests/ghost/
└── shiori4_host_sink_e2e_test.rs    # 新: 本物の helper と試験用 v4 DLL を通す
```

試験の置き場の追加: `crates/areka-session/src/ghost_switch_reload_tests.rs`（SHIORI の読み直しとゴーストの切り替えで列と控えが新品になる）。

### Modified Files

- `crates/areka-kanade/src/msg.rs` — `KanadeMsg::HostPost(HostPost)` を足す。`EventId::Sstp` に頼んだ者の出どころ（`RequestOrigin`）を持たせる。`EventId::HostComplete(Vec<(String, String)>)` と `EventId::extra_headers` を足す。
- `crates/areka-kanade/src/request_origin.rs` — `of_event` の腕（`Sstp` は持っている出どころ・`HostComplete` は areka＋`ScriptOrigin::GHOST`）。
- `crates/areka-kanade/src/schedule/types.rs` — `Input::SstpSend`／`SstpNotify` に `ask: SstpAsk`。`Input::PostInvalid`。`State` に `waits`・`completes`。
- `crates/areka-kanade/src/schedule/sstp.rs` — `SstpAsk`。`on_send`・`on_notify`・`on_notify_reply` が出どころ・送り手・`nobreak`・`notranslate`・控えを `ask` から読む。`NotifyStage` が `ask` と送った GET の `source` を持つ。
- `crates/areka-kanade/src/schedule/mod.rs` — `step` に `post_settle::before`／`settle` を足し、`translate` の控えの書き直しを `settle` の後へ、`talk_meta::stamp_runner` を `settle` の後へ動かす。`route` に完了の応答の腕と `Input::PostInvalid` の腕。
- `crates/areka-kanade/src/schedule/translate.rs` — `ScriptSource::SstpSend` が出どころを持つ。`after` の後半を `note_last_round_trip` に切り出す。`capture` に「翻訳しない印のトークは預けない」を足す。
- `crates/areka-kanade/src/schedule/events.rs` — `sstp_notify`・`on_translate_sstp` が出どころを引数で受ける（数行）。
- `crates/areka-kanade/src/schedule/script_log.rs` — 列から始めたトークの表示の語の素を受ける。
- `crates/areka-kanade/src/actor.rs` — MCP の 2 つの腕が `SstpAsk` を詰める。`KanadeMsg::HostPost` の腕（1〜2 行）。往復の名札と送出の檻の網羅の `match` に `HostComplete` の腕。
- `crates/areka-kanade/src/actor_translate.rs` — `on_translate_sstp` へ出どころを渡す。
- `crates/areka-kanade/src/shiori/real.rs` — `RequestHeaders` に `id.extra_headers()` を詰める。
- `crates/areka-kanade/src/lib.rs` — `pub mod host_post`。
- `crates/areka-talk/src/origin.rs` — `ScriptOrigin::HOST_POST`。
- `crates/areka-shiori-client/src/request_headers.rs` — `RequestHeaders::extra`。
- `crates/areka-shiori-client/src/shiori3.rs` — `push_header_lines` が `ID` の直後に追加のヘッダを書く。
- `crates/areka-shiori-client/src/host_sink.rs` — log の段階の写しを関数 `log_to_tracing` に出す。`From<ShioriResponse> for HostAnswer`。
- `crates/areka-shiori-client/src/lib.rs` — `pub use shiori4_host::protocol as host_protocol;` と上の関数の公開。
- `crates/areka-ghost/src/runtime.rs` — `ShioriWiring::Helper` の腕で `RejectingHostSink` を `GhostHostSink` に替える（`down_tx` の複製・読み口・問い手を渡す）。受け側の `Arc` を持ち、SHIORI を止める手順と `into_parts`（部品を取り出して手順の外で止める道）で `close` を呼ぶ。数行。
- `crates/areka-ghost/src/lib.rs` — モジュールの宣言。
- `crates/areka-shiori-testdll-v4/src/lib.rs` — 試験用: `OnTestPost` が Reference0 以降を 1 行ずつつないで post する・`OnHostComplete` を受けたら全ヘッダを `Name: value` を ` | ` でつないだ info の 1 行（`shiori_v4: host complete ...`）で log へ写す・NOTIFY を受けたら `shiori_v4: notify <ID> dir=<dir>` を log へ残す（終了の `OnClose` の到着を E2E が見る）。
- 既存のテスト — `Input::SstpSend`／`SstpNotify`・`EventId::Sstp`・`ScriptSource::SstpSend`・`RequestHeaders` を組む所に引数が増える。MCP の値を詰める補助の関数（`SstpAsk::mcp_send`・`SstpAsk::mcp_notify`）で吸う。

触らないもの: `schedule/steady.rs`・`schedule/boot.rs`・`schedule/close.rs`・`schedule/change.rs`・`schedule/balloon_events.rs`・`schedule/user_break.rs`・`actor_sstp.rs`・`areka-sylphya`・`crates/areka/src/mcp/`・`shiori_inproc.rs`・全クレートの `Cargo.toml`・`Cargo.lock`。

## System Flows

### 出口の規則（`post_settle`）

`step` は `route` の前に `post_settle::before` を、翻訳の出口の規則の後に `post_settle::settle` を呼ぶ。`settle` は次の 4 つ（と、⑵ に続く後始末 ⑵′）を、この順に 1 回ずつ通す。

```mermaid
flowchart TD
    A[route と翻訳の出口の規則の後] --> B{再生中の控えが在るか}
    B -- 在る --> C[規則1 最後まで か 切られた を決めて完了の控えへ]
    B -- 無い --> D
    C --> D{生きている相から出たか}
    D -- 出た --> E[規則2 列を全部捨てる 完了の控えを最初の往復の前へ並べる]
    D -- 出ていない --> F
    E --> F{一括に往復が無いか}
    F -- 往復が在る --> Z[そのまま返す]
    F -- 無い --> G{枠が空で 終了や切り替えの控えも 切れ目を待つ操作も無く 列に待つ台本が在るか}
    G -- 在る --> H[規則3 先頭を新しいトークとして始める]
    G -- 無い --> I
    H --> I{まだ往復が無く 完了の控えが在るか}
    I -- 在る --> J[規則4 OnHostComplete を 1 本足す]
    I -- 無い --> Z
    J --> Z
```

言葉の決め:

- **往復の行動**: `Action::ShioriRequest`・`Action::ShioriUnload`・`Action::Translate`。
- **生きている相**: `Idle`・`Boot*`・`Steady`。ここから出た時（`ClosePending`・`Change*`・`Unloading` へ入った時）が、要件 7.8・10.3 の「終了・切り替えの手順が始まったとき」。終了・切り替えの要求を控えただけ（`pending_close`・`pending_change`）では始まっていない。
- **SHIORI へ送れる相**（規則 ⑷）: `Steady`・`Close*`・`Change*`。`Boot*` の間は完了の控えを持ち越す。`Unloading` では ⑷ は送らない。
- **この先も送れない相**: 原因が故障の `Unloading`・`Stopped`。規則 ⑵ は出口がこれ以外なら（`Unloading{Forced|Quit|CloseSilent}` を含む）並べる。

| 規則 | いつ | すること |
|---|---|---|
| ⑴ 再生中の控えの決着 | `before` が取り出した控え（トークの番号と post の控え）が在る | 入力がそのトークの `TalkDone`（`Ended`・`Quit`）なら `completed`。そうでなく、今の枠のトークがその番号でなければ `interrupted`。どちらでもなければ控えを戻す |
| ⑵ 終了・切り替えの始まり | 入口で生きている相・出口でそうでない | 列を全部捨てる（控えつきは 204 を完了の控えへ）。出口がこの先も送れない相でなければ、完了の控えを全部、一括の最初の往復の行動の直前へ GET として並べる（答えは殻が捨てる）。降ろしの途中で後から決まった完了は送らず、`Stopped` で ⑵′ が数える |
| ⑵′ 送れない相の後始末 | 出口が、この先も送れない相（原因が故障の `Unloading`・`Stopped`）で、完了の控え・再生中の控え・列のどれかが残っている（相の出入りに依らず、毎回の `step` で見る） | 残りを全部捨てて、送れなかった `Tag` の件数を warn に 1 件残す |
| ⑶ 列の先頭の再生 | 一括に往復が無い・相が `Steady{talk: None}`・終了や切り替えの要求を控えていない・台詞の切れ目を待つ操作（`State::talk_gap`。結果が決まって殻が取り出す前を含む）が無い・列が空でない | 先頭を 1 つ取り出し、`start_talk` で始める。翻訳に通す台本は `translate::defer` で預ける（一括は翻訳の依頼 1 つになる） |
| ⑷ 完了を 1 つ送る | ⑶ の後も一括に往復が無い・完了の控えが在る・SHIORI へ送れる相 | 先頭の 1 つを GET として一括の末尾へ足し、応答待ちの控えを置く |

1 つの依頼の処理は、往復の無い一括で終わる。だから ⑶⑷ は依頼の処理ごとに必ず順番が回り、完了の控えは同じ依頼の処理の中で空になる（`Boot*` の間を除く）。メッセージをまたいで後回しにはしない。

### 筋書き 1: `Tag` 付きのトークに SEND が割り込む

```mermaid
sequenceDiagram
    participant S as SHIORI
    participant G as GhostHostSink
    participant K as 運行表
    participant P as 再生の層
    Note over K: Tag 7 のトーク T1 を再生中
    S->>G: post SEND Tag 8
    G->>K: HostPost Send
    K->>K: on_send T2 を始める 規則1 で T1 は interrupted
    K->>S: OnTranslate 往復
    S-->>K: 翻訳の結果
    K->>P: StartTalk T2
    K->>S: OnHostComplete Tag 7 interrupted 規則4
    S-->>K: 応答の台本 R
    K->>K: R を列へ T2 は切らない
    Note over P: T2 が最後まで流れる
    P->>K: TalkDone T2 Ended
    K->>K: 規則1 T2 は completed 規則3 R を始める
    K->>S: OnTranslate 往復
    S-->>K: 翻訳の結果
    K->>P: StartTalk R
    K->>S: OnHostComplete Tag 8 completed 規則4
```

翻訳の往復と `OnHostComplete` の往復は、別の一括に分かれる。どちらの答えも失わない。割り込んだトークの再生の開始は、`OnHostComplete` の往復より先に再生の層へ出る（要件 10.2）。

### 筋書き 2: 利用者の中断（`OnBalloonBreak` と `OnHostComplete`）

1. `TalkDone{Interrupted}` の `step`: 規則 ⑴ が `interrupted` を控える。`balloon_events::after_talk_done` が一括の末尾に `OnBalloonBreak` の GET を足す。一括に往復が在るので ⑶⑷ は動かない。
2. `OnBalloonBreak` の応答の `step`: 台本が在れば今どおりすぐ新しいトークとして始まる（翻訳へ預ける）。
3. 翻訳の結果の `step`: 再生の開始だけの一括になる。規則 ⑷ が `OnHostComplete` を足す。
4. `OnHostComplete` の応答の `step`: 台本は列へ入り、`OnBalloonBreak` の応答のトークの後に流れる。

`OnBalloonBreak` → `OnHostComplete` の順になり、2 つの応答の台本はどちらも失わない（要件 8.4）。終了の要求を控えていて `OnBalloonBreak` を出さない場面では、同じ `step` で終了の握手が始まり、規則 ⑵ が `OnHostComplete` を `OnClose` の前へ並べる（要件 8.5・10.3）。

### 筋書き 3: 終了・切り替え

```mermaid
sequenceDiagram
    participant U as 利用者
    participant K as 運行表
    participant S as SHIORI
    Note over K: Tag 7 のトークを再生中 列に Tag 9 の台本
    U->>K: 終了の要求
    K->>K: pending_close に控える 列はそのまま
    Note over K: トークが最後まで流れる
    K->>K: 規則1 Tag 7 は completed 終了の握手を始める
    K->>K: 規則2 列を捨てる Tag 9 は 204
    K->>S: OnHostComplete Tag 7 completed
    K->>S: OnHostComplete Tag 9 204
    K->>S: OnClose
    S-->>K: OnClose の応答だけが入れ直される
```

終了の握手の一括は `[OnHostComplete …, OnClose]` になる。殻が入れ直すのは最後の `OnClose` の答えだけなので、`OnHostComplete` の応答の台本は構造で捨てられる（要件 10.6）。切り替え（`OnGhostChanging`）・強制終了（`OnClose` の NOTIFY）・台本の `\-` による終了（`ShioriUnload`）も同じ規則 ⑵ を通る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 在れば 200＋`Value` | GhostHostSink | `request`・`resolve_dotted_str`・`getproperty_response` | — |
| 1.2 | 無ければ 204 | GhostHostSink | 同上 | — |
| 1.3 | ほかの入口と同じ解決 | GhostHostSink | `resolve_dotted_str`（問い手はそのゴースト） | — |
| 1.4 | 大文字小文字を区別しない | GhostHostSink | `parse_dotted`（読み口の中・足さない） | — |
| 1.5 | 値の CR・LF を除く | GhostHostSink | `getproperty_response` | — |
| 1.6 | `Reference0` 無しは 400 | GhostHostSink | `rejection_response(None)` | — |
| 1.7 | 読みを断る名前を作らない | GhostHostSink | 受け側に名前の表を持たない | — |
| 1.8 | 読めない名前は 204＋警告 | GhostHostSink | `resolve_dotted_str` の今の動き | — |
| 2.1 | 書けたら 204 | GhostHostSink | `Kvs::set(PersistScope::Ghost, ..)` | — |
| 2.2 | 同じ 1 つの判定・ゴーストの層 | GhostHostSink | `Kvs::set`・`rule_of` | — |
| 2.3 | 書けない鍵は 400＋`forbidden` | GhostHostSink | `WriteOutcome::Refused` | — |
| 2.4 | 中の失敗は 500 | GhostHostSink | `WriteOutcome::Failed` | — |
| 2.5 | 控えたら 400＋`forbidden` | GhostHostSink | `WriteOutcome::Withheld` | — |
| 2.6 | 引数が無ければ 400・空の値は書く | GhostHostSink | `Headers::reference` | — |
| 2.7 | 書いた値がどの入口からも読める | GhostHostSink | `Kvs::set` は番人の返事を待って戻る | — |
| 3.1 | 知らない `ID` は 400 | GhostHostSink | `request` の振り分け | — |
| 3.2 | 答える間 SHIORI を呼ばない | GhostHostSink | sylphya だけを呼ぶ（kanade・shiori アクターに触れない） | — |
| 3.3 | 答えを作れなければ 500 | GhostHostSink・HostInbox | `Failed` → 500・受信スレッドの既存の 500 | — |
| 3.4 | 起動・終了の途中も普通に答える | GhostHostSink | 読み口・書き口は受け側より先に在る | — |
| 3.5 | 断り・失敗を記録（値は残さない） | GhostHostSink | 記録の表 | — |
| 4.1 | `Command` で分ける | host_post_parse | `parse_post` | — |
| 4.2 | 宛先は post した SHIORI | host_post_parse・結線 | 受け側はゴーストごとに 1 つ・宛先のヘッダを読まない | — |
| 4.3 | `Option` の読み | host_post_parse | `PostOptions` | — |
| 4.4 | 不正は何もせず警告 | host_post_parse・sstp の腕 | `HostPost::Invalid`・`validate_notify` | — |
| 4.5 | 併せて在るヘッダを読まない | host_post_parse | `parse_post` | — |
| 4.6 | イベント名に制限なし | host_post_parse・送出の檻 | `EventId::Sstp` は許可表を通らない（今のまま） | — |
| 4.7 | すぐ戻る | GhostHostSink | `post` は線へ送るだけ | — |
| 4.8 | 出した順 | GhostHostSink・結線 | 1 本の線＋`down-relay`＋kanade の受け箱 | — |
| 4.9 | `Reference*` の番号は 0〜999 | host_post_parse | `parse_post`（外の行は読まずに warn） | — |
| 5.1 | 割り込んで再生 | sstp の腕 | `on_send` | 筋書き 1 |
| 5.2 | Owned SSTP と同じ強さ | sstp の腕 | `accepts`・`on_send`（今の判定のまま） | — |
| 5.3 | `nobreak` は列へ | sstp の腕・WaitQueue | `on_send`・`WaitQueue::push` | — |
| 5.4 | 安全度は `local` | areka-talk | `ScriptOrigin::HOST_POST` | — |
| 5.5 | `strict` | sstp の腕 | `SstpAsk::strict`・`mark_strict` | — |
| 5.6 | `notranslate` | sstp の腕・WaitQueue | `SstpAsk::notranslate`・`Waiting::translate` | — |
| 5.7 | CR・LF・NUL・空の台本 | host_post_parse・sstp の腕 | 空は不正・NUL は `on_send` の掃除 | — |
| 5.8 | 受けられない時は捨てる | sstp の腕 | `accepts`・`PostResult::Dropped` | — |
| 6.1 | イベントを送る | sstp の腕 | `on_notify`・`events::sstp_notify` | — |
| 6.2 | 応答の台本が割り込む | sstp の腕 | `on_notify_reply` | — |
| 6.3 | `nobreak` の応答は列へ | sstp の腕・WaitQueue | `on_notify_reply`・`WaitQueue::push` | — |
| 6.4 | 台本なしは何もしない | sstp の腕 | `on_notify_reply`（今のまま） | — |
| 6.5 | 応答にも `strict`・`notranslate` | sstp の腕・translate | `NotifyStage::ask`・`capture` の印 | — |
| 6.6 | 受けられない時は捨てる | sstp の腕 | `accepts`・`PostResult::Dropped` | — |
| 7.1 | 空ならすぐ再生 | post_settle | 規則 ⑶（入れた同じ `step` で始まる） | 出口の規則 |
| 7.2 | 再生中・先客ありは最後へ | WaitQueue | `push` | — |
| 7.3 | 入った順 | WaitQueue | `VecDeque`・入る時は腕が決める | — |
| 7.4 | トークの終わりで先頭を再生 | post_settle | 規則 ⑶ | 筋書き 1 |
| 7.5 | 割り込みは列を変えない | sstp の腕・post_settle | 腕は列に触れない・規則 ⑶ は枠が空のときだけ | — |
| 7.6 | 始めたトークは普通のトーク | post_settle | `start_talk`・取り出したら戻さない | — |
| 7.7 | 通常のイベントを遅らせない | post_settle | 規則は腕の後・腕の判定に列を使わない | — |
| 7.8 | 終了・切り替えで全部捨てる | post_settle・sstp の腕 | 規則 ⑵・生きていない相では入れない | 筋書き 3 |
| 7.9 | 起動の挨拶の後に再生 | sstp の腕・post_settle | `on_send`（`accepts` が偽でも列へ）・規則 ⑶ | — |
| 7.10 | 上限なし | WaitQueue | `VecDeque`（上限を置かない） | — |
| 7.11 | 置いた・始めた・捨てたを記録 | WaitQueue | 記録の表 | — |
| 8.1 | post の割り込みで `OnBalloonBreak` を出さない | balloon_events（今のまま） | 中断の控えが無ければ出ない | — |
| 8.2 | 通常の応答が切られても知らせない | CompleteState | 控えの無いトークは規則 ⑴ の外 | — |
| 8.3 | `Tag` 付きは `interrupted` | post_settle・CompleteState | 規則 ⑴ | 筋書き 1 |
| 8.4 | 中断は `OnBalloonBreak` → `OnHostComplete` | post_settle | 規則 ⑴⑷ | 筋書き 2 |
| 8.5 | `OnBalloonBreak` を出さない場面でも完了を出す | post_settle | 規則 ⑴⑵ | 筋書き 2 |
| 9.1 | ちょうど 1 つ | CompleteState | 控えは 1 か所から 1 回だけ結果になる | — |
| 9.2 | 6.2 のヘッダ・状態の `Status` 無し | CompleteState・共有の組み立て | `complete_call`・`RequestHeaders::extra` | — |
| 9.3 | 最後まで → 200＋`completed` | post_settle | 規則 ⑴ | 筋書き 1 |
| 9.4 | 切られた → 200＋`interrupted` | post_settle | 規則 ⑴ | 筋書き 1 |
| 9.5 | 一度も再生せず → 204 | sstp の腕・post_settle | `PostResult::Dropped`・分かれ目は `start_talk` | 筋書き 3 |
| 9.6 | NOTIFY は答えた時に 200 | sstp の腕 | `on_notify_reply` | — |
| 9.7 | 往復の失敗は 500 | sstp の腕 | `PostResult::Failed` | — |
| 9.8 | 不正は 400 | actor_host_post・CompleteState | `Input::PostInvalid`・`PostResult::Invalid` | — |
| 9.9 | 応答の台本は列へ | CompleteState・WaitQueue | `on_complete_reply` | 筋書き 1 |
| 9.10 | request で送る | CompleteState | `ShioriCall::Get` | — |
| 9.11 | 空の `Tag` も `Tag` 付き | host_post_parse | `Headers::get` が `Some("")` | — |
| 10.1 | 決まった順に 1 つずつ | CompleteState | 完了の控えは `VecDeque` | — |
| 10.2 | 再生を待たせない | post_settle | 規則 ⑶ が ⑷ より先・再生の開始は往復より前 | 筋書き 1 |
| 10.3 | 終了のイベントより前 | post_settle | 規則 ⑵ | 筋書き 3 |
| 10.4 | 送れなければ件数を記録 | post_settle・CompleteState | 規則 ⑵ の捨て・応答の腕の失敗 | — |
| 10.5 | 読み直した後の SHIORI へ送らない | 結線 | `State` は kanade アクターの中・アクターは SHIORI と同じ実行系で作り直される | — |
| 10.6 | 終了の途中の応答の台本は捨てる | post_settle・CompleteState | 規則 ⑵（殻が答えを捨てる）・`on_complete_reply`（生きていない相） | 筋書き 3 |
| 11.1 | NOTIFY は `internal`・`local` | request_origin | `EventId::Sstp(_, origin)`・`ScriptOrigin::HOST_POST` | — |
| 11.2 | `OnHostComplete` は `internal`・`local`・`null` | request_origin | `EventId::HostComplete` → areka＋`ScriptOrigin::GHOST` | — |
| 11.3 | 翻訳の要求も `internal`・`local` | translate | `ScriptSource::SstpSend(origin)`・`RequestOrigin::for_translated` | — |
| 11.4 | 共有の組み立て | 共有の組み立て | `push_header_lines` | — |
| 12.1 | log は今どおり | GhostHostSink | `log_to_tracing` | — |
| 12.2 | post の行方を記録 | 全部 | 記録の表 | — |
| 12.3 | 記録なしに失わない | GhostHostSink・WaitQueue・CompleteState | 記録の表 | — |
| 12.4 | 本文と値を info 以上に載せない | 全部 | 記録の表 | — |
| 13.1 | 使わなければ同じ | post_settle | 列・控えが空なら何もしない | — |
| 13.2 | MCP の動きを変えない | sstp の腕・request_origin | `SstpAsk::mcp_send`・`mcp_notify` は今の値 | — |
| 13.3 | 3.0・v3 互換は変えない | 結線 | post・問い合わせが来ない | — |
| 13.4 | 試験用の道につながない | 結線 | `ShioriWiring::InProc` の腕は触らない | — |
| 13.5 | 決定論の試験 | post_settle | 純粋な `step` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| GhostHostSink | areka-ghost | 問い合わせに答え、post を kanade へ渡し、log を記録へ出す | 1, 2, 3, 4.7, 4.8, 12 | SylphyaReader (P0)・Kvs (P0)・host_post_parse (P0)・`Sender<KanadeMsg>` (P0) | Service |
| host_post_parse | areka-ghost | post の原文を `HostPost` に読む（純粋） | 4.1〜4.6, 5.7, 9.11 | `host_protocol::Headers` (P0)・`validate_notify` (P1) | Service |
| 入口の型（`host_post`） | areka-kanade | 受け側と運行表の間の値 | 4, 9.8 | — | State |
| sstp の腕（`SstpAsk`） | areka-kanade 運行表 | 外からの台本・イベントの受け付け・再生・列への振り分け | 5, 6, 7.9, 9.5〜9.7, 13.2 | WaitQueue (P0)・CompleteState (P0)・translate (P0) | Service, State |
| WaitQueue | areka-kanade 運行表 | 待つ台本を並べる・捨てる・先頭を始める | 7 | translate (P0) | State |
| CompleteState | areka-kanade 運行表 | 完了の結果を覚え、`OnHostComplete` を組み、応答を受ける | 8.3〜8.5, 9, 10 | WaitQueue (P0) | State, Event |
| post_settle | areka-kanade 運行表 | 出口の規則 4 つの順 | 7.1, 7.4, 7.8, 8.4, 8.5, 9.3, 9.4, 10, 13.1, 13.5 | WaitQueue (P0)・CompleteState (P0) | Batch |
| actor_host_post | areka-kanade 殻 | `KanadeMsg::HostPost` を入力へ写す | 4.8, 9.8 | — | Service |
| 追加のヘッダの席 | areka-shiori-client・kanade | `Tag`・`Status` を共有の組み立てで書く | 9.2, 11.4 | — | API |
| 出どころ | areka-talk・kanade | post から起きた要求・台本の札 | 5.4, 11 | — | State |

### areka-ghost

#### GhostHostSink

| Field | Detail |
|-------|--------|
| Intent | 受け側の口 `HostRequestSink` の本物の実装 |
| Requirements | 1.1〜1.8, 2.1〜2.7, 3.1〜3.5, 4.7, 4.8, 12.1〜12.4 |

**Responsibilities & Constraints**

- `request`: `host_protocol::Headers::parse` で読み、`ID` で分ける。sylphya の読み口・書き口だけを呼ぶ。kanade・shiori アクターには触れない。
- `post`: 受け取りを 1 件記録し、`host_post_parse::parse_post` で読み、`KanadeMsg::HostPost` を線へ送って戻る。待たない。
- `log`: `areka_shiori_client::log_to_tracing` を呼ぶ（今の写しのまま）。
- 錠や借りをメソッドの外へ持ち越さない（口の約束）。持つのは複製できる口だけ。

**Dependencies**

- Inbound: `HostInbox`（受信スレッド）— 3 つのメソッドを呼ぶ (P0)
- Outbound: `SylphyaReader`・`Kvs` — 読み書き (P0)／`Sender<KanadeMsg>`（`down_tx` の複製）— post の受け渡し (P0)
- External: `shiori4_host::protocol`（`host_protocol` 経由）— 解析と応答 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
pub(crate) struct GhostHostSink { /* reader: SylphyaReader, asker: AskerContext, kvs: Kvs, kanade: Mutex<Option<Sender<KanadeMsg>>> */ }

impl GhostHostSink {
    /// 書き口 `kvs` は `reader.kvs(asker)` で作る（引数に取らない）。
    pub(crate) fn new(reader: SylphyaReader, asker: AskerId, kanade: Sender<KanadeMsg>) -> Self;
    /// 問い合わせの答えの本体（`request` はこれを呼ぶ）。試験はこれを直に呼ぶ。
    pub(crate) fn answer(&self, request: &str) -> HostAnswer;
    /// 送り口を落とす。SHIORI を止める手順と `GhostRuntime::into_parts` が呼ぶ。この後の post は warn を残して捨てる。
    pub(crate) fn close(&self);
}
impl HostRequestSink for GhostHostSink { /* request / post / log */ }
```

問い合わせの答え（`request`）:

| 入力 | 呼ぶ所 | 答え |
|---|---|---|
| `ID: getproperty`・`Reference0` 在り | `resolve_dotted_str(&asker, name)` | `Value(v)` → `getproperty_response(Some(v))`（200＋`Value`・CR と LF を除く）／`NotFound` → 204 |
| `ID: getproperty`・`Reference0` 無し | — | 400（`Reason` 無し） |
| `ID: setproperty`・`Reference0` と `Reference1` 在り | `kvs.set(PersistScope::Ghost, name, value)` | `Written` → 204／`Refused` → 400＋`Reason: forbidden`／`Withheld` → 400＋`Reason: forbidden`／`Failed(_)` → 500 |
| `ID: setproperty`・どちらかが無い | — | 400（`Reason` 無し） |
| ほかの `ID`（`property` を含む）・`ID` 無し | — | 400（`Reason` 無し） |

- Preconditions: 受信スレッドから呼ばれる。同時に 2 つは動かない。
- Postconditions: `request` は必ず答えを返す。書きは sylphya の番人の返事（錠の待ちは最長 1 秒）を待って戻るので、204 の後はどの入口からも書いた値が読める。
- Invariants: 名前の表・許可の表を受け側に持たない。`ID` の値は大文字小文字を区別して比べる（ヘッダの名前は `Headers` が区別せずに読む）。

**Implementation Notes**

- Integration: `runtime.rs` の `ShioriWiring::Helper` の腕で `Arc::new(GhostHostSink::new(sylphya_reader.clone(), ghost_asker.clone(), down_tx.clone()))` を渡す。`down_tx` は kanade より先に在る線で、今の `down-relay` が kanade の受け箱へ中継する。受け側が kanade の起動より前に送った post も線に溜まり、順のまま届く。
- 終了の順: 今の終了は「shiori の停止で `down_tx` が落ち、`down-relay` が終わる」を前提に上限なしで join している。受け側は `down_tx` の複製を持ち、受信スレッドが止まらずに置き去りになると複製が残る。だから `runtime.rs` は受け側の `Arc` を手元にも持ち、SHIORI を止める手順（`down-relay` の join より前）で `GhostHostSink::close` を呼んで複製を落とす。線は 1 本のままなので post の順は崩れない。
- Validation: `log-capture-kit` の「同期の送信の許可表」「1,000 行の番人」に新しいファイルを照らす。`Kvs::set` に読めない名前を渡すと `Refused` になること（要件 2.3）を受け側の試験で確かめる。
- Risks: `getproperty` は台本の書きの列（`PropWriteQueue`）の待ち合わせをしない（MCP の `get_property` と同じ）。確定事項 9。

#### host_post_parse

| Field | Detail |
|-------|--------|
| Intent | post の原文を読んで `HostPost` にする純粋な関数 |
| Requirements | 4.1〜4.6, 4.9, 5.7, 9.11 |

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// 読んだ結果。`Invalid` は不正で `Tag` 付き（記録して 400 のために渡す）、`Unreportable` は不正で `Tag` も無い（記録だけして kanade へ渡さない）。
pub(crate) enum ParsedPost {
    Deliver(areka_kanade::host_post::HostPost),
    Invalid { post: areka_kanade::host_post::HostPost, reason: &'static str },
    Unreportable { reason: &'static str },
}
pub(crate) fn parse_post(message: &str) -> ParsedPost;
```

読みの決まり:

| 見る所 | 決まり |
|---|---|
| `Command` | 値が `SEND`・`NOTIFY` に一字一句一致するものだけを受ける。無い・ほかの値は不正 |
| `Tag` | ヘッダが在れば `Tag` 付き。値が空でも `Tag` 付き。値は変えずに運ぶ |
| `Option` | カンマで区切り、前後の空白を落として `nobreak`・`notranslate`・`strict` だけを拾う。ほか（`nodescript`・`notify` を含む）は無視 |
| `SEND` | `Script` を読む。無い・値が空は不正。`Event` は読まない |
| `NOTIFY` | `Event` と `Reference*` を読む。`Event` が無い・`validate_notify` を破るなら不正。`Script` は読まない |
| `Reference*` | 名前を大文字小文字を区別せずに読み、番号の位置へ置く。欠番は空文字列で埋める。同じ番号が 2 つ在れば最初のもの。番号が 0〜999 の外の行は読まずに warn（`host_post_reference_out_of_range`・ヘッダの名前だけ）を残す |
| 読まないヘッダ | `IfGhost`・`Ghost`・`Sender`・`Charset` ほか |
| 不正で `Tag` 付き | `ParsedPost::Invalid { post: HostPost::Invalid { command, tag }, reason }`（`command` は `Command` の値・無ければ空。受け側が理由の warn を残して渡す） |
| 不正で `Tag` 無し | `Unreportable`（受け側が warn を 1 件残して終わる） |
| `Tag` の値に CR が残る | `Unreportable`（値を変えずに返せないので完了を出せない。host-protocol 4.6 に反する post） |

### areka-kanade（入口と腕）

#### 入口の型（`crate::host_post`）

```rust
/// post の `Option` のうち効く 3 つ。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PostOptions { pub nobreak: bool, pub notranslate: bool, pub strict: bool }

/// 受け側が読み終えた post（返事を持たない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostPost {
    Send { script: String, options: PostOptions, tag: Option<String> },
    Notify { event: String, references: Vec<String>, options: PostOptions, tag: Option<String> },
    /// 不正だった `Tag` 付きの post（400 を返すためだけに運ぶ）。
    Invalid { command: String, tag: String },
}

/// `Tag` 付きの post の控え（完了の知らせの宛て）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PostTicket { pub command: String, pub tag: String }
```

- `KanadeMsg::HostPost(HostPost)` は返信端を持たない。殻の腕は `actor_host_post::input_of` で入力へ写すだけで、返事の控え（`SstpReply`）を作らない。
- 完了の語の定数（`COMPLETE_EVENT = "OnHostComplete"`・`HEADER_TAG`・`HEADER_STATUS`・`OUTCOME_COMPLETED`・`OUTCOME_INTERRUPTED`）は `pub` で置く（運行表が `areka-shiori-client` を引かないため、値は kanade が持つ）。綴りが上流の定数と同じことは、kanade の `shiori/real.rs` の兄弟の試験で `areka_shiori_client::host_protocol` の定数と照らして固定する。

#### sstp の腕と `SstpAsk`

| Field | Detail |
|-------|--------|
| Intent | 外からの台本・イベントの入口。入口ごとの違いを `SstpAsk` 1 つで受ける |
| Requirements | 5.1〜5.8, 6.1〜6.6, 7.9, 9.5〜9.7, 13.2 |

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

```rust
/// 外からの台本・イベントを頼んだ者。
pub(crate) struct SstpAsk {
    /// 要求と台本の出どころ（`Sender`・`SenderType`・レベル）。
    pub origin: RequestOrigin,
    /// 始めるトークの送り手の名札。
    pub sender: TalkSender,
    pub strict: Option<bool>,
    /// 真なら今のトークを切らずに列へ入れる。
    pub nobreak: bool,
    /// 真なら翻訳に通さない。
    pub notranslate: bool,
    /// 結果の知らせの宛て（`Tag` 付きの post だけ）。
    pub ticket: Option<PostTicket>,
}
impl SstpAsk {
    pub(crate) fn mcp_send(strict: Option<bool>) -> Self;   // MCP_SEND・Tool("sakurascript")・ほかは偽と None
    pub(crate) fn mcp_notify(strict: Option<bool>) -> Self; // MCP_NOTIFY・Tool("raise_event")・ほかは偽と None
    pub(crate) fn post(options: PostOptions, tag: Option<String>, command: &str) -> Self; // areka＋HOST_POST・Runner
}
```

入力: `Input::SstpSend { script, ask }`・`Input::SstpNotify { event, references, ask }`・`Input::PostInvalid { ticket }`。

`on_send` の分かれ:

| 条件 | すること | 完了（控えが在るとき） |
|---|---|---|
| `ask.nobreak`・生きている相 | 台本の CR・LF・NUL を除き、列の最後へ入れる（`accepts` が偽でも入れる＝起動の挨拶の途中・終了や切り替えの控えの間） | 再生の後に ⑴ が決める |
| `ask.nobreak`・生きていない相 | 捨てて記録 | 204 |
| `nobreak` でない・`accepts` が真 | 今どおり: 掃除・選択肢の帳簿の掃除・`start_talk`・strict と送り手の印・翻訳へ預ける（`ask.notranslate` か空なら預けない）。控えが在れば「再生中の控え」に置く | 再生の後に ⑴ が決める |
| `nobreak` でない・`accepts` が偽 | 今どおり何もしない（post なら捨てたことを info で記録） | 204 |

`on_notify` の分かれ: `accepts` が偽 → 送らない（控えが在れば 204）。検査を破る → 送らない（控えが在れば 400）。それ以外 → 応答待ちの控え `NotifyStage { ask, source }`（`source` は送った GET。`translate::before` が `route` の前に応答の出どころを取り出すので、`nobreak` の列の出どころは控えに持つ）を置いて GET を 1 つ返す。`nobreak` はイベントの送出を待たせない。

`on_notify_reply` の分かれ:

| 応答 | すること | 完了（控えが在るとき） |
|---|---|---|
| 空でない台本・`nobreak` でない | 今どおり `start_talk`（出どころと送り手は `ask` から）。`ask.notranslate` なら翻訳しない印を置く | 200 |
| 空でない台本・`nobreak` | 出どころを応答のレベルで下げ、列の最後へ入れる | 200 |
| 空・204（エラー応答は殻が 204 に写す） | 何もしない | 200 |
| 失敗（輸送路） | 今どおり故障の遷移へ | 500（送れないので ⑵ が件数を記録） |

- Invariants: MCP の頼み（`mcp_send`・`mcp_notify`）では、どの分かれも今と同じ行動の列・同じ出どころ・同じ記録になる。`nobreak`・`notranslate`・控えが無いので、新しい枝へ入らない。
- 応答の `SecurityLevel` による下げは今の仕組みのまま（割り込む応答は `talk_origin::stamp`、列へ入る応答は腕が同じ式 `base.lowered_by(level)` で下げ、同じ記録 `script_security_lowered` を残す）。

#### actor_host_post

`pub(crate) fn input_of(post: HostPost) -> Input`。`Send`／`Notify` は `SstpAsk::post` を詰めた `Input::SstpSend`／`SstpNotify` へ、`Invalid` は `Input::PostInvalid` へ写す。`Input::PostInvalid` の腕は 400 を完了の控えへ入れるだけ。

### areka-kanade（列・完了・出口の規則）

#### WaitQueue

| Field | Detail |
|-------|--------|
| Intent | 待つ台本の列。誰が入れたかを見ない |
| Requirements | 7.1〜7.11 |

**Contracts**: Service [ ] / API [ ] / Event [ ] / Batch [ ] / State [x]

```rust
/// 待つ台本 1 つ（入れる側が、始めるのに要る物を全部そろえて渡す）。
pub(crate) struct Waiting {
    pub script: String,
    /// `ActiveTalk::origin`（記録用の綴り）。
    pub label: &'static str,
    /// 再生の開始に付ける出どころ（応答のレベルで下げた後）。
    pub origin: ScriptOrigin,
    pub sender: TalkSender,
    pub strict: bool,
    /// 出どころ（翻訳の要求と、始めたトークの記録の表示の語の元）。
    pub source: ScriptSource,
    /// 取り出した時に翻訳へ通すか。
    pub translate: bool,
    /// post の `Command`（記録用・post でない台本は空）。
    pub command: &'static str,
    /// post に `Tag` が在ったか（記録用）。
    pub tagged: bool,
    pub ticket: Option<PostTicket>,
}

pub(crate) struct WaitQueue { /* entries: VecDeque<Waiting> */ }
impl WaitQueue {
    pub(crate) fn push(&mut self, waiting: Waiting);                       // 記録: 置いた（列の長さ）
    pub(crate) fn purge(&mut self, reason: &'static str) -> Vec<PostTicket>; // 記録: 捨てた（理由と件数）
    pub(crate) fn is_empty(&self) -> bool;
}
/// 先頭を取り出して新しいトークとして始める（規則 ⑶ の本体）。
pub(super) fn start_next(state: &mut State) -> Option<(Vec<Action>, ScriptSource)>;
```

- 入れるのは 3 か所だけ: `on_send`（⒜・`source` は `SstpSend(ask.origin)`）・`on_notify_reply`（⒝・`source` は `Event(元のイベント)`）・`on_complete_reply`（⒞・`source` は `Event(控えた元のイベント)`・`translate` は真）。⒜⒝ の `translate` は `!notranslate`。入る時は腕が呼ばれた時＝要件 7.3 の時。
- `start_next` は `ScriptSource` を返し、列から始めたトークの記録の語は、すぐ始める道と同じ素から作る。
- `start_next`: `start_talk(label, script, origin)`・strict と送り手の印・控えが在れば「再生中の控え」へ。`translate` が真で台本が空でなければ `translate::defer` で預ける。翻訳は再生の直前（取り出した時）に 1 回だけ通す。
- 取り出した台本は戻さない。上限は置かない。
- 列が空なら、どの関数も状態を変えない。

#### CompleteState

| Field | Detail |
|-------|--------|
| Intent | `Tag` 付きの post の結果を 1 つずつ決め、順に送る |
| Requirements | 8.3〜8.5, 9.1〜9.11, 10.1〜10.6 |

**Contracts**: Service [ ] / API [ ] / Event [x] / Batch [ ] / State [x]

```rust
pub(crate) enum PostResult { Completed, Interrupted, Answered, Dropped, Invalid, Failed }

pub(crate) struct Completion { pub ticket: PostTicket, pub result: PostResult }

pub(crate) struct CompleteState {
    /// 結果が決まって、まだ送っていない完了（決まった順）。
    pub pending: VecDeque<Completion>,
    /// 再生中のトークが `Tag` 付きの SEND のものなら、その番号と控え。
    pub playing: Option<(TalkId, PostTicket)>,
    /// 送った `OnHostComplete` の応答待ち（送る直前に置き、応答で必ず取り出す）。
    pub awaiting: Option<SourceEvent>,
    /// 翻訳に通さないと決めたトーク（翻訳の出口の規則が 1 回だけ読む）。
    pub no_translate: Option<TalkId>,
}
pub(super) fn complete_call(completion: &Completion) -> ShioriCall;
pub(super) fn on_complete_reply(state: State, outcome: ShioriOutcome, origin: &'static str, config: &KanadeConfig) -> (State, Vec<Action>);
```

##### Event Contract

- Published events: `OnHostComplete`（GET）。

| `PostResult` | 追加のヘッダ `Status` | `Reference1` | 出る場面 |
|---|---|---|---|
| `Completed` | 200 | `completed` | SEND のトークが最後まで流れた |
| `Interrupted` | 200 | `interrupted` | SEND のトークが始まった後に切られた |
| `Answered` | 200 | 無し | NOTIFY のイベントに SHIORI が答えた |
| `Dropped` | 204 | 無し | 一度も再生せず・送らずに捨てた |
| `Invalid` | 400 | 無し | 不正な post |
| `Failed` | 500 | 無し | NOTIFY の往復の失敗 |

- 要求の形（`complete_call`）: `ShioriCall::Get { id: EventId::HostComplete(vec![("Tag", tag), ("Status", code)]), references: [command] か [command, 結果の語], status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE) }`。ベースウェアの状態の `Status` は空の集合なので行が出ない。出どころは `RequestOrigin::of_event` が areka＋`ScriptOrigin::GHOST`（`internal`・`local`・`null`）を返す。送出の檻は `HostComplete` を常に通す（名前は固定）。
- 安全上の理由で断る 400＋`Reason: forbidden` は、同じ追加のヘッダに `("Reason", "forbidden")` を足せば表せる。本 spec では断る名前を置かないので、作る道も `PostResult` の値も置かない。
- Ordering / delivery guarantees: 完了の控えは決まった順。送るのは出口の規則 ⑵⑷ だけ。`Tag` 付きの post 1 つは、次のどれか 1 か所でちょうど 1 回だけ結果になる — 腕（204・400・NOTIFY の 200・500）・規則 ⑴（`completed`・`interrupted`）・規則 ⑵ の列の捨て（204）。送り直さない。

`on_complete_reply`（応答待ちの控えが在るときの `Input::ShioriReply` の腕。`route` がほかの応答の腕より先に呼ぶ）:

| 応答 | すること |
|---|---|
| 空でない台本・生きている相 | `Waiting { label: "HostComplete", origin: ScriptOrigin::GHOST を応答のレベルで下げた値, sender: Runner, strict: false, source: Event(控えた元のイベント), translate: true, command: "", tagged: false, ticket: None }` を列の最後へ |
| 空でない台本・生きていない相 | 捨てて記録（要件 10.6・`host_complete_reply_dropped`・info） |
| 空・204 | 何もしない |
| 失敗（輸送路） | 送れなかった 1 件を warn（`host_complete_failed`）に残し、`on_shiori_reply` を通さず `shiori_failed`（error）を残して `to_unloading_fault` へ直に進む（`CloseTalkWait`・`ChangeTalkWait` では `on_shiori_reply` が `unexpected_reply` に落ちて故障の遷移にならないため）。残りは規則 ⑵′ が件数を記録 |

#### post_settle

| Field | Detail |
|-------|--------|
| Intent | `step` の入口の控えと、出口の規則 4 つの順の正本 |
| Requirements | 7.1, 7.4, 7.8, 8.4, 8.5, 9.3, 9.4, 10.1〜10.4, 10.6, 13.1, 13.5 |

**Contracts**: Service [ ] / API [ ] / Event [ ] / Batch [x] / State [ ]

```rust
/// `route` の前に取る控え。
pub(super) struct Before {
    playing: Option<(TalkId, PostTicket)>,  // 状態から取り出す（腕が新しい控えを置けるように）
    live: bool,                              // 入口で生きている相だったか
    ended: Option<TalkId>,                   // 入力が TalkDone（Ended・Quit）ならその番号
}
pub(super) fn before(state: &mut State, input: &Input) -> Before;
/// 規則 ⑴〜⑷ を順に通す。返すのは一括と、規則 ⑶ が始めたトークの表示の語の素。
pub(super) fn settle(state: &mut State, before: Before, actions: Vec<Action>) -> (Vec<Action>, Option<ScriptSource>);
```

##### Batch / Job Contract

- Trigger: 毎回の `step`。`step` の中の並びは次のとおり。
  1. `talk_gap::marked_reply`・`translate::before`・**`post_settle::before`**・`script_log::source_of`
  2. `route`
  3. `talk_origin::stamp`
  4. `translate::after`（翻訳の出口の規則）
  5. **`post_settle::settle`**
  6. `translate::note_last_round_trip`（最後の往復の控えの書き直し。`after` の後半を切り出したもの）
  7. `talk_meta::stamp_runner`
  8. `talk_gap::observe`・`balloon_events::settle`・`script_log::record`
- Input / validation: 規則の条件は「System Flows」の表のとおり。
- Output / destination: 一括（行動の列）と状態。
- Idempotency & recovery: 列・完了の控え・再生中の控え・応答待ちの控えがどれも空なら、`before` も `settle` も状態と一括を変えない（要件 13.1 の根拠）。
- 依頼の処理の始まりでは完了の控えが空（`Boot*` を除く）なので、殻が返事の材料にする「最初の一括の往復の写し」（MCP の `raise_event`・汎用の通知の入口）に `OnHostComplete` の答えが紛れることは無い。試験で固定する。

`settle` を翻訳の出口の規則の後に置く理由: 規則 ⑶ が始めるトークは、その `step` の入力（別の応答）の台本ではない。翻訳の出口の規則より前に置くと、入力の応答の出どころで札を付け直され、入力の応答の台本として翻訳に預けられてしまう。

台詞の切れ目を待つ操作（ゴーストの切り替え・再読み込み・シェルやバルーンの切り替えが使う `AwaitTalkGap`）は、列より先に切れ目を使う。トークが 1 つ終わった所が切れ目で、待つ操作が在る間、規則 ⑶ は列の先頭を始めない。だから `settle` の後の `talk_gap::observe` は空の枠を見て答える。操作が済んで待ちが消えた後、次の `step` の出口で規則 ⑶ が列を続ける。利用者の操作を、列の長さで遅らせない。

### 線の組み立てと出どころ

#### 追加のヘッダの席

```rust
// areka-shiori-client/src/request_headers.rs
pub struct RequestHeaders<'a> {
    pub security_level: &'a str,
    pub security_origin: &'a str,
    pub sender: &'a str,
    pub sender_type: &'a str,
    /// `ID` の直後に、この順で、名前と値を解釈せずに書く行。
    pub extra: &'a [(String, String)],
}
```

- `push_header_lines` は `ID` の行の後・`Reference*` の前に `extra` を書く。空なら今と同じバイト列になる（3.0 と今の v4 の要求は変わらない）。
- `OnHostComplete` の並びは host-protocol 6.2 の例と同じになる: `SecurityLevel`・`SecurityOrigin`・`Sender`・`SenderType`・`ID`・`Tag`・`Status`・`Reference0`・`Reference1`（先頭の 4 つの並びは今の共有の組み立てのまま）。
- kanade の側: `EventId::extra_headers(&self) -> &[(String, String)]`（`HostComplete` だけが空でない）。`shiori/real.rs` の `handle_call` が `RequestHeaders` に詰める。`ShioriCall` の形は変えない。

#### 出どころ

| 要求・台本 | `EventId`／出どころ | 線に出る値 |
|---|---|---|
| post の NOTIFY のイベント | `EventId::Sstp(name, {areka, HOST_POST})` | `Sender: areka`・`SenderType: internal`・`SecurityLevel: local` |
| MCP の `raise_event` | `EventId::Sstp(name, {MCP, MCP_NOTIFY})` | 今のまま（`MCP`・`external,sstp`・`local`） |
| `OnHostComplete` | `EventId::HostComplete(..)` → `{areka, GHOST}` | `areka`・`internal`・`local`・`null` |
| post の SEND の台本の翻訳 | `ScriptSource::SstpSend({areka, HOST_POST})` → `EventId::Translate` | `areka`・`internal`・`local` |
| post の NOTIFY の応答の翻訳 | `RequestOrigin::for_translated`（今の式） | `areka`・`internal`・`local` |
| MCP の `sakurascript` の翻訳 | `ScriptSource::SstpSend(MCP_SEND_TRANSLATE)` | 今のまま |

- `ScriptOrigin::HOST_POST` は `internal`・Owned・`local`（中身は `MCP_SEND` と同じ。名前が入口を言うので別の定数にする）。SEND の台本・NOTIFY の要求・NOTIFY の応答の台本の基本の出どころに使う。
- `EventId::Sstp` を作るのは今どおり `events::sstp_notify` の 1 か所。出どころは引数で受ける。

## Data Models

### Domain Model

`State` に足す帳簿は 2 つ。どちらもゴーストの実行系（kanade アクター）ごとに新品で、SHIORI を降ろす・読み直すと一緒に消える。保存しない。

| 帳簿 | 中身 | 不変条件 |
|---|---|---|
| `State::waits: WaitQueue` | 待つ台本の列 | 生きていない相では空。入れる所は 3 つの腕だけ。取り出す所は規則 ⑶ だけ。捨てる所は規則 ⑵ だけ |
| `State::completes: CompleteState` | 完了の控え・再生中の控え・応答待ちの控え・翻訳しない印 | 依頼の処理の切れ目では、完了の控えと応答待ちの控えは空（`Boot*` の間の完了の控えを除く）。再生中の控えの番号は、在れば今の枠のトークの番号と同じ |

控えの一生:

```mermaid
stateDiagram-v2
    [*] --> Queued: nobreak の SEND を列へ
    [*] --> Playing: 割り込む SEND を始めた
    [*] --> Decided: 捨てた 不正 NOTIFY の答え
    Queued --> Playing: 規則3 で始めた
    Queued --> Decided: 規則2 で捨てた 204
    Playing --> Decided: 規則1 completed か interrupted
    Decided --> Sent: 規則2 か 規則4 で送った
    Decided --> Lost: 送れない相 件数を記録
    Sent --> [*]
    Lost --> [*]
```

204 と `interrupted` の分かれ目は `Queued` から `Playing` へ移ったか（＝`start_talk` を通ったか）で決まる。翻訳の往復の失敗で画面に出なかったトークも `interrupted`。選択肢を出したまま時間切れで閉じたトークも、最後まで流れていないので `interrupted`。

起動の指示の前（`Idle`）に強制終了したときも、規則 ⑵ は控えた完了を SHIORI へ送る（SHIORI は load 済みで、post を出した本人である）。

## Error Handling

### Error Strategy

- **SHIORI の誤り**（不正な問い合わせ・不正な post）は 400。**書けない・控えた**は 400＋`Reason: forbidden`。**areka の中の失敗**は 500。**無い**は 204。
- 受け側は落ちない。panic は受信スレッドの既存の受け（500 を返す・記録）に任せる。
- post は、受け取り・行方のどこかで必ず 1 件は記録に残る。
- 完了を送れないとき（故障で降ろす・停止後）は送り直さず、件数を warn に残す。

### Error Categories and Responses

| 場面 | 答え・動き | 記録（target・event・段階） |
|---|---|---|
| 知らない `ID`・引数の欠け | 400 | `shiori4-host`・`host_request_invalid`・warn（`ID` と名前） |
| 書けない鍵 | 400＋`forbidden` | `host_request_refused`・info（理由の warn は sylphya が出す） |
| 読み取りだけの走り | 400＋`forbidden` | `host_request_withheld`・info |
| 書きの失敗・番人の停止 | 500 | `host_request_failed`・error |
| 不正な post（`Tag` 無し） | 何もしない | `host_post_invalid`・warn（理由・`Command`） |
| 不正な post（`Tag` 付き） | 400 の完了 | 同上＋完了の記録 |
| kanade が居ない（線が閉じた・受け側の送り口を閉じた後） | post を捨てる | `host_post_undeliverable`・warn |
| 受けられない状態の post | 捨てる（`Tag` 付きは 204） | `kanade`・`host_post_dropped`・info（理由・`Command`・`Tag` の有無） |
| 終了・切り替えで列を捨てる | `Tag` 付きは 204 | `wait_queue_purged`・info（理由・件数） |
| 完了を送れない | 捨てる | `host_complete_undelivered`・warn（件数） |
| `OnHostComplete` の往復の失敗 | 故障の遷移（どの相でも `to_unloading_fault` へ直に） | `host_complete_failed`・warn＋`shiori_failed`・error |
| kanade が止まった後に受け箱へ残った post | 失う（host-protocol 6.8 の「間に合わない unload」） | 受け側の受け取りの記録（`host_post_received`・debug）だけが残る |

### Monitoring

記録の表（要件 12.2）。post ごとの記録は `Command` と `Tag` の有無（`tagged`）を載せ、台本の本文・プロパティの値・`Tag` の値は info 以上に載せない。`wait_queue_purged` と `host_complete_undelivered` は理由・件数だけを載せる（post ごとの行方は `wait_queue_pushed` と `host_complete_decided` で追う）。既存の台本の履歴（`areka::log::script`・全トークの本文を info で残す）はこの表の範囲の外。

| event | 段階 | いつ |
|---|---|---|
| `host_post_received` | debug | 受け側が post を受け取った |
| `host_post_reference_out_of_range` | warn | post の `Reference*` の番号が 0〜999 の外（target `shiori4-host`・ヘッダの名前だけ） |
| `host_request_invalid`・`host_request_refused`・`host_request_withheld`・`host_request_failed` | warn・info・info・error | 問い合わせの断りと失敗（「Error Categories and Responses」の表。`ID` と名前だけで値は載せない） |
| `sstp_send_started`・`sstp_notify_sent`・`sstp_notify_talk`・`sstp_notify_invalid`（今ある・`command`・`tagged` を足した） | info・debug・info・warn | 受け付けて始めた・送った・応答の台本を始めた・検査を破った |
| `wait_queue_pushed` | info | 列に置いた（`command`・`tagged`・列の長さ） |
| `wait_queue_started` | info | 列から再生を始めた（`command`・`tagged`・トークの番号・残りの長さ） |
| `wait_queue_purged` | info | 捨てた（理由・件数） |
| `host_complete_decided` | info | 結果が決まった（`completed`／`interrupted`／204／400／500） |
| `host_complete_sent` | debug | `OnHostComplete` を送った |
| `host_complete_reply_dropped` | info | 生きていない相で `OnHostComplete` の応答の台本を捨てた（相の名） |
| `translate_skipped_notranslate` | debug | 翻訳しない印のトークを翻訳に通さなかった |

## Testing Strategy

順の約束は、運行表の `step` に入力を順に与え、返る一括の中身と並びを見る試験で確かめる（時計を使わない）。殻は変えないので、殻の結合の試験は「一括の実行で、並べた順に SHIORI へ出る」ことだけを足す。

### Unit Tests

- `host_post_parse`: `Command` の分け・`Option` の 3 語と無視する語・空の `Tag`・`SEND` に `Event`／`NOTIFY` に `Script` が併せて在る・`Reference*` の欠番と番号の外・不正の 5 通り（4.1〜4.5・5.7・9.11）。
- `GhostHostSink::request`: 上の答えの表の全行を、偽の読み口・書き口で。`WriteOutcome` の 4 つの形 → 204／400＋`forbidden`／500（1.1〜1.8・2.1〜2.6・3.1・3.3）。断り・失敗の記録に値が載らない（3.5・12.4）。
- `complete_call`: 6 つの `PostResult` の追加のヘッダ・Reference・状態の `Status` が無いこと（9.2〜9.8）。`Tag` が一字も変わらない（空・空白・全角を含む）。
- `push_header_lines`: `extra` が `ID` の直後に並ぶ・空なら今と同じバイト列（9.2・11.4・13.3）。
- 完了の語の定数が `host_protocol` の定数と同じ綴り（kanade の `shiori/real.rs` の兄弟の試験）。

### Integration Tests（運行表の `step` の列）

- **割り込みと完了**（筋書き 1）: `Tag` 付きのトークへ SEND → 一括の列が `[Translate]` → `[StartTalk, OnHostComplete(interrupted)]` → 応答の台本が列へ入り、割り込んだトークは切られない（5.1・8.3・9.4・9.9・10.2）。
- **切れ目を待つ操作**: 列に待つ台本が在る間に `AwaitTalkGap` が来る → 今のトークの終わりで操作が答えを受け、列の先頭は始まらない。待ちが消えた後の `step` で列が続く（7.7）。
- **列の順**: `nobreak` の SEND を 3 つ → 入れた順に 1 つずつ始まる。途中で割り込む SEND・通常のイベントの応答が来ても列の中身と順が変わらず、割り込んだトークの後に先頭から続く（7.1〜7.7）。
- **利用者の中断**（筋書き 2）: `OnBalloonBreak` が先・`OnHostComplete` が後・2 つの応答の台本がどちらも流れる。終了の控えが在る場面では `OnBalloonBreak` 無しで `OnHostComplete` が `OnClose` の前（8.4・8.5）。
- **終了・切り替え・強制終了・`\-`**（筋書き 3）: 一括が `[OnHostComplete…, 終了のイベント]` の並びになる・列が空になる・その後の待つ台本は 204・故障では送らず件数の記録（7.8・10.3〜10.6）。
- **終了の途中の失敗**: `CloseTalkWait`・`ChangeTalkWait` の間に届いた `Tag` 付きの post の 204 を送る往復が失敗 → 残りの控えの件数が warn に残る（10.4・12.3）。
- **起動の途中**: 起動の挨拶のトークの間の `nobreak` の SEND は列に残り、挨拶の後に始まる。`nobreak` の無い SEND と NOTIFY は 204（5.8・6.6・7.9）。
- **NOTIFY**: 応答の台本あり・なし・`nobreak`・検査を破る名前で、完了の 200／400 と、割り込む・列へ入るの分かれ（6.1〜6.5・9.6・9.8）。
- **ちょうど 1 つ**: 上の筋書きの全部で、`Tag` ごとの `OnHostComplete` の数が 1（9.1）。
- **何も変えない**: 列も控えも空の状態で、既存の筋書き（起動・定常・選択肢・終了）の `step` の結果が `settle` の有無で変わらない。MCP の頼みで出どころ・行動の列が今と同じ（13.1・13.2）。
- **出どころ**: post の NOTIFY・`OnHostComplete`・翻訳の要求の 4 つのヘッダ（11.1〜11.3）。

### E2E Tests（本物の helper と試験用 v4 DLL）

- `getproperty`／`setproperty`: 試験用 DLL の `OnTestQuery` から読み書きし、書いた値が `SylphyaReader` から読める（1.1・2.1・2.7・3.4）。
- `Tag` 付きの SEND: `OnTestPost` で post → 再生の開始が出る → 試験用 DLL が受けた `OnHostComplete` のヘッダ（log へ写したもの）に `Tag`・`Status: 200`・`Reference1: completed` が在る（5.1・9.2・9.3・11.2）。
- 終了: 列に `Tag` 付きの `nobreak` の SEND を残して終了 → `OnHostComplete`（204）が `OnClose` より前に SHIORI へ届く（10.3）。
- 終了の上限: 完了の控え N 本・応えない SHIORI で、終了が見張りの上限の内に終わる（殻の結合の試験）。
- 普通の終了で `down-relay` が終わる（受け側の送り口を閉じる順の確かめ）。
- 既存の `emo2_mcp_real_run.rs` は変えずに通る（13.2。重い試験なので完了の全体テストで 1 回）。

## Security Considerations

- post と問い合わせの主は、そのゴーストの SHIORI 自身である。信用度は `internal`・`local`（MCP の `sakurascript` の台本と同じ扱い）。新しい規則は作らない。
- 書ける名前は鍵の表が決める。受け側は表を持たないので、`setproperty` だけが書ける名前は生まれない。
- SHIORI の応答が `SecurityLevel: external` を返したら、その台本は今の仕組みで外部扱いへ下がる（割り込む応答も、列へ入る応答も同じ）。
- `Tag`・追加のヘッダの値は、行で読んだ値（LF を含まない）をそのまま書く。CR が残る `Tag` の post は受けない。

## Performance & Scalability

- 列・完了の控えが空のとき、`step` に足す仕事は空の判定だけである。毎秒の刻みの道に確保を足さない。
- 列に上限は置かない（要件 7.10）。台本は UI スレッドの外（kanade のスレッド）に溜まる。件数は記録で追える。
- 終了・切り替えのとき、完了の控えの数だけ同期の往復が終了のイベントの前に並ぶ。本数に上限は置かない（上限を置くと「`Tag` 1 つに完了 1 つ」が破れる）。終わりの上限は今ある終了の見張り（`shutdown_within`）に任せる。
- 完了の知らせは 1 つにつき SHIORI との往復 1 回。同じ依頼の処理の中で順に送るので、その間 kanade は次のメッセージを読まない（今の翻訳の往復と同じ性質）。

## 後の spec への申し送り

- `sakura-time-critical`: post の SEND は `\t` の中でも割り込める（host-protocol 5.2）。`on_send` の受け付けの判定に `\t` を足すとき、頼んだ者が Owned（`HOST_POST`・`MCP_SEND`）なら割り込ませる。
- `talk-fast-forward`: `\x` で待っているトークは `TalkDone` を出さないこと。出さなければ、列は進まず完了も出ない（規則 ⑴⑶ は `TalkDone` と枠だけを見る）。
- `sakura-raise-directive`: 台本の出どころは `StartTalk::origin` で再生の層まで届いている。post の SEND の台本は `HOST_POST`。その中の `\![raise]` のイベントに `internal,raise`・`local` を付ける。
- `sstp-receive`: SSTP の `nobreak` は `SstpAsk { nobreak: true, .. }` を詰めれば同じ列に乗る。列は誰が入れたかを見ない。
- `shiori4-com-retire`・`multi-ghost-runtime`・`ghost-call`: `runtime.rs` の `ShioriWiring::Helper` の腕と `msg.rs` に触るので、本 spec の着地の後に走る。

## 確定事項（設計討議 2026-12-03）

入力だけでは決めきれなかった所。開発者が全部を下の「決め」で承認した。8 は下書きから改め、15・16 は設計の検証（`design-validation.md`）の指摘から足した。

| 番号 | 論点 | 決め |
|---|---|---|
| 1 | `OnHostComplete` の往復と、殻の「最後の往復の答えだけ入れ直す」の折り合い | 殻は変えない。完了の知らせは、ほかの往復が尽きた一括にだけ 1 本足す（規則 ⑷）。同じ依頼の処理の中で送り切り、メッセージをまたがない。終了・切り替えでは最初の往復の前へ並べ、答えは殻に捨てさせる（規則 ⑵） |
| 2 | 「終了・切り替えの手順が始まった」の時点 | 握手の往復を出す時（生きている相から出た時）。要求を控えただけの間は列を捨てない（控えた切り替えは取りやめになりうるので、先に捨てると台本を無駄に失う）。控えの間の `nobreak` の無い SEND・NOTIFY は、今の MCP と同じく受け付けない（204） |
| 3 | `Tag`・結果の `Status` の席 | `RequestHeaders::extra`（`ID` の直後に書く汎用の行）。結果の `Status` も `extra` に入れ、状態の `Status` の席は空にする。kanade は語の定数を自分で持ち、上流の定数と同じ綴りであることを試験で固定する |
| 4 | 入口の形 | 案 C: メッセージは `KanadeMsg::HostPost`（返事なし）を足し、運行表の入力は今の `SstpSend`／`SstpNotify` に `SstpAsk` を持たせる。`EventId::Sstp` と `ScriptSource::SstpSend` が出どころを持つ（既存のテストの組み立てに引数が増える） |
| 5 | 受け付けない時の MCP との差 | 差は `SstpAsk` の値（`nobreak`・控え）から出る。腕は 1 つ。MCP の頼みは値が無いので今の動きのまま |
| 6 | NOTIFY の「往復の失敗＝500」の範囲 | 輸送路の失敗だけを 500 にする。SHIORI のエラー応答（殻が 204 に写す）は「答えた」として 200。500 は故障の遷移と重なるので、実際には送れずに件数の記録になる |
| 7 | `Script` の値が空の SEND | 不正（`Tag` 付きなら 400）。MCP の `sakurascript` が空の台本を断るのと同じ扱い |
| 8 | 台詞の切れ目を待つ操作（ゴーストの切り替え・再読み込み・シェルやバルーンの切り替えが使う `AwaitTalkGap`）と列 | 操作が先に切れ目を使う。待つ操作が在る間は列の先頭を始めず、操作が済んだら列を続ける（下書きの「列が先」から改めた。列に上限が無いので、列が先だと利用者の操作が SHIORI 次第で止まる） |
| 9 | `getproperty` と台本の書きの列（`PropWriteQueue`） | 待ち合わせない（MCP の `get_property` と同じ）。台本の `\![set,property]` の直後の `getproperty` は、書きが済む前の値を読みうる。`setproperty` は列を通さず `Kvs::set` を直に呼ぶ（MCP の `set_property` と同じ） |
| 10 | `Reference*` の番号の上限 | 0〜999。外の行は読まずに warn（大きな番号 1 つで巨大な列を確保しないための守り） |
| 11 | 再生の層では最後まで流れたが、その `TalkDone` が届く前に kanade の枠が置き換えられたトーク | `interrupted`（kanade は古いトークの `TalkDone` を見分けずに捨てる今の決まりのまま） |
| 12 | 列の台本を翻訳に通す時 | 再生の直前（列から取り出した時）に 1 回。列へ入れた時には通さない |
| 13 | 台本の `\-` で終わるとき・黙って切り替えるとき（`OnClose` を送らない道） | 降ろす往復（`ShioriUnload`）の前に `OnHostComplete` を並べて送る |
| 14 | 切り替えの送り出しの台詞を利用者が中断して、切り替えが取りやめになったとき | 捨てた列は戻さない（204 を送り済み） |
| 15 | 完了の控えが記録なしに消える出口と、終了のときの往復の本数 | 捨てて件数を記録する条件を「この先も送れない相で控えが残っている」にする（規則 ⑵′）。本数に上限は置かず、終わりの上限は今ある終了の見張りに任せ、試験で固定する |
| 16 | 受け側が持つ送り口と終了の順 | 受け側の送り口を外から閉じられる形にし、SHIORI を止める手順で閉じる。線は 1 本のまま |
| 17 | kanade が止まった後に線へ残った post | 受け取りの記録（debug）だけで失う（host-protocol 6.8 の「間に合わない unload」） |
