# Design Document: sstp-receive

> 2026-12-30 に、文書だけのウェーブ（クラウドの Linux）で書いた。ビルド・テスト・Windows での実行・SSP での測りはしていない。行番号は同日のコードのもの。
> 名前は `crate-tangle-interface` の着地の後の物で書く。今の名前との対応は「隣の spec との約束」に 1 度だけ置く。
> パスの省略: `sstp/`＝`crates/areka-sstp/src/`（新しいクレート）、`mcp/`＝`crates/areka-mcp/src/`、`kanade/`＝`crates/areka-kanade/src/`、`app/`＝`crates/areka/src/`、`ghost/`＝`crates/areka-ghost/src/`、`talk/`＝`crates/areka-talk/src/`、`runtime/`＝`crates/areka-runtime/src/`、`session/`＝`crates/areka-session/src/`。

## Overview

**Purpose**: SSTP を送る道具の利用者とゴーストの作者が、道具の設定を変えずに areka のゴーストへ台詞とイベントを送り、正典の形の応答を受け取れるようにする。

**Users**: SSTP を送る道具の利用者と作者、SSTP を前提に返事を書くゴーストの作者、この上に `direct-sstp` を足す開発者。

**Impact**: MCP の番号で受けた接続を、最初の行で SSTP と HTTP に分ける。UI スレッドの新しい入口が宛先を決め、台詞とイベントは kanade へ 1 種類の依頼で渡す。MCP の道具の動きは変えない。

### Goals

- 3 つの段に分けて着地でき、どの段の後も `main` は動く状態を保つ。
- 要求の読み・宛先・台本の選び・応答の組み立てを、Windows の要らない関数にする。
- 新しい外部クレートを足さない。

### Non-Goals

- Direct SSTP・SSP のゴーストへの送信（`direct-sstp`）。
- `external` の台本で使えるタグの制限を増やすこと（要件 16.5）。
- 名指しされたゴーストの一時的な起動・`Entry` と 210・`Quiet` などの働き・この PC の外からの要求・IPv6。

## Boundary Commitments

### This Spec Owns

- MCP と分け合う番号での、最初の行の見分けと、Socket の SSTP の接続の扱い（要求の区切り・待ち時間・接続を保つこと・切断）。
- `/api/sstp/v1` の受け口。
- クレート `areka-sstp`: 要求の読み、出どころのレベル、宛先と `IfGhost` の選び、`EXECUTE` の命令の表、応答の組み立て。
- UI スレッドの入口 `app/sstp/` と、kanade の依頼 `KanadeMsg::Sstp`。
- 送り手の種類 `TalkSender::Sstp`、送り主の種類 `SenderName::Sstp`、種類の語の印 `SpokenKinds` の `sstp_send`・`owned`・`remote`。
- `OnSSTPBreak`、`uniqueid` の値 `OwnedId` とその判定。
- descript の `sstp.allowunspecifiedsend`・`sstp.alwaystranslate` の読み取り。

### Out of Boundary

- 印の絵と字（`balloon-markers`）、`\t` の区間の判定（`sakura-time-critical`）、ゴースト同士の会話（`ghost-communicate`）、UUID の計算（`ghost-uuid`）、FMO（`ghost-fmo`）、MAKOTO の変換（`makoto-dll-host`）、通知領域（`tasktray-*`）。
- MCP の道具の定義・答え・宛先の決まり。

### Allowed Dependencies

- `areka-sstp` → `encoding_rs`（ワークスペースに在る）だけ。`tracing`・`areka-*`・Win32 に依存しない。
- `areka-mcp` → `areka-actor`・`areka-sstp`。tokio は `mcp` スレッドの中だけに置き、公開の型に tokio と hyper を出さない。`StatusCode` を使うのは今までどおり `dispatch.rs` だけとする。
- `areka` → 今の依存と、`areka-sstp`・`areka-interface`（後者は `crate-tangle-interface` が作る）。
- `areka-kanade` → 今の依存と `rand`。`areka-sstp` には依存しない。`areka` が `areka-sstp` の値を kanade の型へ写す。

### Revalidation Triggers

- `areka_sstp::Request`・`Reply`・`Via` の形が変わったとき: `direct-sstp`。
- `KanadeMsg::Sstp` の結果の種類が変わったとき: `direct-sstp`・`sakura-time-critical`。
- `TalkSender` の種類が増えたとき: `tasktray-balloon`・`makoto-dll-host`・影響の記録。
- 表「測る事と、違ったときに直す所」の行が測りで変わったとき: 要件・`doc/compat-architecture.md`。

## Architecture

### Existing Architecture Analysis

| 今在る物 | 使い方 |
| ---- | ---- |
| `mcp/server.rs:166` の `accept_loop` は、受けた接続を全部 hyper へ渡す | 渡す前に最初の行を見る |
| `mcp/gate.rs` の `check` は、パスを見る前に全部の HTTP にかかる（`mcp/dispatch.rs:88`） | そのまま使う。**`/api/sstp/v1` は同じ `dispatch::handle` の中の腕なので、`Origin` の検査は MCP の口と同じ 1 つの関数になる。写しは作らない** |
| `mcp/tools/bridge.rs` の `ReplyTo`・`Pending`・`Answer` は、中身が `ToolOutcome` に固定されている | 型の引数 `A`（既定は `ToolOutcome`）を足す。今の呼び手は書き換えない |
| `app/mcp/mod.rs` の `later` は、後から答える組を `ToolOutcome` で持つ | 返事ごと閉じ込めた関数を持つ形に変え、両方の返事に使う |
| `kanade/schedule/sstp.rs` の `SstpAsk`・`on_send`・`on_notify`・`on_notify_reply`・`accepts` | 腕を分け合う。`accepts` は変えない |
| `kanade/pass_thru.rs` の `PassThru` と、応答の事実 `AnswerFacts` | 頭を `SSTP_PASS_THRU` に替えて使う |
| `kanade/schedule/balloon_events.rs` の `ShownTalk` | 再生した台本と送り手を持つので、応答の `Script` と `OnSSTPBreak` の両方に使う |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Tool[SSTP client] --> Accept[areka-mcp accept and sniff]
    Page[Browser page] --> Accept
    Accept -->|SSTP line| Conn[sstp_conn]
    Accept -->|other| Http[hyper dispatch]
    Http -->|api mcp v1| Rmcp[MCP tools]
    Http -->|api sstp v1| Bridge[SstpPort]
    Conn --> Bridge
    Conn --> Wire[areka-sstp parse and render]
    Http --> Wire
    Bridge -->|SstpCall| Desk[areka sstp desk on UI thread]
    Desk --> Pick[areka-sstp target and script]
    Desk -->|KanadeMsg Sstp| Kanade[areka-kanade]
    Desk --> Exec[execute commands]
    Kanade --> Shiori[SHIORI]
```

依存の向きは `areka-sstp` ← `areka-mcp` ← `areka` である。

### 主な決め

| 番号 | 決め | 理由 | 採らなかった案 |
| ---- | ---- | ---- | ---- |
| D1 | SSTP の読み書きは、新しい葉のクレート `areka-sstp` に置く | `direct-sstp` は窓の側から同じ読み手を使う。Windows の無い PC でもテストできる | `areka-mcp` の中: `direct-sstp` が MCP のサーバー一式を引く。`areka-shiori-client`: SHIORI の通信と無関係の物が入る |
| D2 | 最初の行は、判断に要る分だけ読み、読んだ分を先頭に継ぎ足して hyper へ渡す | `peek` は、途中まで届いた状態で空回りする | `peek`・別の番号 |
| D3 | `COMMUNICATE` と `GIVE` は、読みの段で `Speak`（イベント 1 つと台本の列）に直す | 送るイベントの名前と Reference が違うだけなので、UI スレッドと kanade に 2 つの道を作らずに済む | メソッドごとの依頼 |
| D4 | kanade の依頼は 1 種類（`KanadeMsg::Sstp`）。結果は `State` に 1 つ置き、殻が最後に読む | 受け付けの判定を腕と殻の 2 か所に書かない。待つ列に入れたか・始めたかは腕だけが知っている | MCP の 3 つの依頼に欄を足す: MCP の動きを変えないことを守りにくい |
| D5 | 応答の `Script` は、始めた台詞なら `State::shown` から取る | 翻訳は同じ依頼の処理の中で終わり、`shown` には最終の台本が入る | 翻訳の結果を別に運ぶ |
| D6 | `Option: notify` のタグは、パラレルの流れに載せず、タグごとの今の働きを直に呼ぶ | 流れの受け口の並び（`session/runtime_boot.rs:126` の `parallel_sinks`）に、6 つのタグの受け口が 1 つも無い。6 つとも時間のかからないタグなので、再生が要らない | 流れに別の表と別の受け口の並びを足す（`research.md` 7.2 の案 B）: 再生・配送・台本の読みの 3 つのクレートに触る |
| D7 | ゴーストの設定（`sstp.*`）は席の部品に写す | `ghost-communicate` の `AllowCommunicate` と同じ場所と同じ時点になる | `MountModel` を直に読む: descript の読み直しで古い値が残る |
| D8 | HTTP で届いた要求は、どの ID を持っていても Owned にしない | 下の「出どころと Owned」 | `uniqueid` だけ認める |

### 出どころと Owned

出どころのレベルと Owned は、`areka-sstp` の `level_of` と `app/sstp/owned.rs` の `owner_of` だけで決める。

| 届き方 | `Origin` | 要求の `SecurityLevel` | `ID` | 結果 |
| ---- | ---- | ---- | ---- | ---- |
| Socket | — | 無い・`local` | 無い・一致しない | `local`・Owned でない |
| Socket | — | `external`・ほかの値 | 無い・一致しない | `external`・Owned でない |
| Socket | — | 問わない | 一致する | `local`・Owned |
| HTTP | この PC の中 | `local` | **問わない** | `local`・Owned でない |
| HTTP | この PC の中 | 無い・ほかの値 | **問わない** | `external`・Owned でない |
| HTTP | 無い | 問わない | **問わない** | `external`・Owned でない |
| HTTP | この PC の外・`null` | — | — | HTTP の 403（SSTP として読まない） |

**HTTP では、`uniqueid` で知らせた ID も FMO の識別 ID も、要求を Owned にしない。**理由は 3 つである。

1. HTTP の送り手には Web ページのスクリプトが含まれる。ID が 1 度漏れると、ページの台本がゴーストの内部と同じ強さで動き、`sstp.allow*` と `\t` の区間でも止まらない。
2. 正典は、HTTP の要求を「localhostから配信されたhtml等から送られた場合を除き、常にexternalとみなされる」と書く。
3. Owned の主な使い道は、SHIORI や SAORI が自分のゴーストへ Socket で送ることである。

HTTP の要求の `ID` は 17.6 と同じに扱い、照らし合わせもせず、一致したかを応答に出さない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
| ---- | ---- | ---- | ---- |
| 文字コード | `encoding_rs` 0.8（ワークスペースに在る） | 要求の読みと応答の書き | `areka-sstp` の依存に 1 行足す |
| 受け口 | `tokio` 1（`areka-mcp` に在る） | 接続の読み書き | 機能 `io-util` を足す。新しいクレートは入らない |
| HTTP | `hyper` 1・`hyper-util` 0.1（在る） | `/api/sstp/v1` | 変更なし |
| 乱数 | `rand` 0.10（ワークスペースに在る） | Owned の ID | `areka-kanade` の依存に 1 行足す |
| OS | `GetACP`（Win32） | `Charset` の無い要求の文字コード | `crates/tool-bindings/src/areka.txt` に 1 行足して束縛を作り直す |

## 段の分け方

1 つの spec のまま、3 つの段で順に着地できる。1 本の PR で出し、段は作業の順と、`main` が動くことを確かめる区切りとして使う（「話し合いで決めた点」の 4）。

| 段 | 中身 | 着地の後に、まだ無い物への答え |
| ---- | ---- | ---- |
| 1 受け口と `SEND`・`NOTIFY` | 測り、`areka-sstp` の読みと応答、最初の行の見分け、接続の扱い、宛先、`IfGhost`、`Option` の全部、`Event` と運ぶヘッダ、断りの番号、`OnSSTPBreak`、印の値の受け渡し | `COMMUNICATE`・`GIVE`・`EXECUTE` は、知らないメソッドと同じ 501。`/api/sstp/v1` は今と同じ 404。`ID` は使わないヘッダとして名前だけを記録する。`uniqueid` は送らない |
| 2 ほかのメソッド | `COMMUNICATE`・`GIVE`・`EXECUTE`、`uniqueid` と Owned | `/api/sstp/v1` は 404。「待つ」の命令は 501 |
| 3 SSTP over HTTP | `/api/sstp/v1`、説明の文書の仕上げ、実機の通し | 「待つ」の命令は、働きを作る spec の着地まで 501 |

タスクの分け方と番号は `tasks.md` に在る。

## File Structure Plan

### Directory Structure

```
crates/areka-sstp/                 # 新しい葉のクレート（encoding_rs だけに依存）
├── Cargo.toml
└── src/
    ├── lib.rs                     # 何を置くかの説明と mod の列
    ├── frame.rs                   # 最初の行の見分け・要求の終わりの探し・次の要求の前の読み飛ばし
    ├── request.rs                 # 要求の型と読み（版・メソッド・共通のヘッダ・文字コード・Note）
    ├── method.rs                  # SEND・NOTIFY・COMMUNICATE・GIVE を Speak へ直す
    ├── option.rs                  # Option の語
    ├── execute.rs                 # EXECUTE の命令の表とパラメータの読み
    ├── target.rs                  # 宛先と台本の選び（ゴーストの事実の値を受ける純粋な関数）
    ├── reply.rs                   # Status・Reply と、応答のバイト列の組み立て
    ├── code_page.rs               # コードページの番号から文字コードを引く
    └── *_tests.rs                 # ファイルごとのテスト

crates/areka-mcp/src/
├── sstp_port.rs                   # UI スレッドへの送り口 SstpPort・SstpCall と、返事の待ち
└── sstp_conn.rs                   # Socket の SSTP の接続 1 本の輪・本数の数え・切断

crates/areka-kanade/src/
├── sstp_receive.rs                # 依頼と結果の公開の型
├── owned_id.rs                    # OwnedId（作り・比べ・記録に出さない Debug）
└── schedule/sstp_receive.rs       # 運行表の腕 on_receive と、要求の台本への切り替え

crates/areka-session/src/
└── sstp_settings.rs               # 席の部品 SstpSettings と、写す関数

crates/areka/src/sstp/
├── mod.rs                         # 受け口・系・振り分け・外のスレッドで答える部品
├── seats.rs                       # World からゴーストの事実を集める
├── speak.rs                       # 喋らせる要求（設定・状態の断り、kanade への依頼、結果の写し）
├── notify_tags.rs                 # Option: notify のタグの実行
├── owned.rs                       # ID の持ち主を引く
├── execute.rs                     # EXECUTE の振り分けと、名前・版・状態・プロパティ・MoveAsync
├── lists.rs                       # 一覧の命令
└── dump.rs                        # DumpSurface
tools/sstp-send.ps1                # 要求のファイルを送り、応答のバイト列をそのまま出す（測りと実機で使う）
```

### Modified Files

見込みの行数は、どれも 1,000 行の内に収まる。

| ファイル | 今の行数 | 変更 | 段 |
| ---- | ---- | ---- | ---- |
| `mcp/server.rs` | 215 | `start` は今の引数のまま残し、本体を `start_with_sstp(…, Option<SstpPort>)` に移す。`accept_loop` の先頭で見分ける | 1 |
| `mcp/tools/bridge.rs` | 176 | `ReplyTo<A>`・`Pending<A>`・`Answer<A>`（既定は `ToolOutcome`）。待つ所を `wait` に取り出し、道具と SSTP の両方で使う | 1 |
| `mcp/dispatch.rs` | 265 | `/api/sstp/v1` の腕 | 3 |
| `mcp/lib.rs`・`Cargo.toml` | 39 | 宣言・公開・`areka-sstp`・`io-util` | 1 |
| `app/mcp/mod.rs` | 222 | `later` を返事の型によらない形に変える。最後まで続ける `later_to_end` を足す。終了の `close` に SSTP の受け口を足す | 1・2 |
| `app/cli/listen.rs`・`app/main.rs` | —・753 | `SstpPort` を作って渡し、受け口を据える（数行） | 1 |
| `kanade/actor.rs` | 968 | **先に** SSTP の 3 本の腕（`:214-244`）を `actor_sstp.rs` へ移して約 25 行空け、`KanadeMsg::Sstp` の腕を 5 行足す | 1 |
| `kanade/actor_sstp.rs` | 227 | 移した腕・`SstpReply::Receive` と、その答え | 1 |
| `kanade/msg.rs`・`lib.rs` | 770・128 | `KanadeMsg::Sstp`、`KanadeConfig::owned_id` | 1・2 |
| `kanade/request_origin.rs` | 145 | `SenderName::Sstp`、`security_origin` を送り主から出す | 1 |
| `kanade/pass_thru.rs` | 108 | `PassThru::with_surface` | 1 |
| `kanade/schedule/sstp.rs` | 408 | `SstpAsk` の欄・応答に台本が無いときの切り替え・post の見分けの直し | 1 |
| `kanade/schedule/{types,mod,translate,wait_queue,talk_spoken,script_log}.rs` | 486・831・356・99・72・82 | 結果の置き場・種類の語・切り替えたときの出どころ | 1 |
| `kanade/schedule/events.rs`・`events_allowed.rs` | 815・200 | `on_sstp_break`・`unique_id`・種類の語から作る Reference1、許可の 2 行 | 1・2 |
| `kanade/schedule/{talk_origin,steady_choice_script}.rs` | 61・61 | 控えの種類の語と印の値を、選択肢の `script:` の続きへ写す | 1 |
| `kanade/schedule/balloon_events.rs` | 372 | 名前の選び分け・`ShownTalk` に種類の語（と印の値）の控え | 1 |
| `kanade/private_event.rs` | 37 | `OnSSTPBreak`・`uniqueid` | 1・2 |
| `kanade/schedule/boot.rs` | 372 | `uniqueid` の NOTIFY | 2 |
| `talk/{origin,meta,spoken}.rs` | 204・85・78 | SSTP の出どころの定数 3 つ・`TalkSender::Sstp`・`SpokenKinds` | 1 |
| `runtime/script_impact.rs` | 123 | 呼び名 `sstp:<送り主>` | 1 |
| `crates/areka-parsers/src/package/{model,resolve_shell}.rs` | 145・231 | `sstp.*` の値 | 1・2 |
| `session/{ghost_seats,reload,lib}.rs` | 318・847・— | 部品を写す 3 か所 | 1 |
| `session/other_ghost_raise.rs` | 299 | `on_send` を公開する | 1 |
| `ghost/runtime.rs` | 940 | `uniqueid` の値を作って kanade へ渡し、`owned_id()` で読ませる（10 行まで） | 2 |
| `ghost/prop_get_sink.rs` | — | 引数から値を読んで依頼を組む所を関数に出し、受け口とタグの実行の両方で使う | 1 |
| `kanade/schedule/script_raise.rs`・`msg.rs` の `ScriptRaise` | 66 | `talk_id` を `Option` にする（トークの外から頼まれた分は番号を照らさない） | 1 |
| `crates/tool-bindings/src/areka.txt`・`app/bindings.rs` | — | `GetACP` | 1 |
| 文書 | — | 「記録と文書」の表 | 1〜3 |

`kanade/actor_egress.rs`（`file-watch-directives` が作る）が先に着地していれば、送出の檻の直しは無い。この spec は `EventId` に種類を足さないからである。

## System Flows

### Socket の `SEND`

```mermaid
sequenceDiagram
    participant C as client
    participant M as mcp thread
    participant U as UI thread
    participant K as kanade
    participant S as SHIORI
    C->>M: request bytes
    M->>M: sniff, frame, parse
    alt refused while reading
        M-->>C: 505 501 400 413 408
    else readable
        M->>U: SstpCall
        U->>U: target, settings, hidden seat
        alt refused
            U-->>M: 404 420 503 409
        else accepted
            U->>K: KanadeMsg Sstp
            K->>S: GET event if any
            S-->>K: script or none
            K->>S: OnTranslate
            K-->>U: outcome with script and headers
            U-->>M: Reply
        end
        M-->>C: 200 or 204
    end
```

- 返事を待つ上限は、今の `REPLY_WAIT`（10 秒）である。過ぎれば 408 を返し、kanade へ渡した依頼は取り消さない。
- UI スレッドは待たない。kanade の返事は `later` で毎フレーム覗く。

### 調べる順（要件 2.12）

| 順 | 調べる物 | 番号 | 所 |
| ---- | ---- | ---- | ---- |
| 1 | 版 | 505 | `areka-sstp` の `parse` |
| 2 | メソッド | 501 | 同上 |
| 3 | 形・文字コード・必須のヘッダ・`EXECUTE` の命令の形 | 400 | 同上 |
| 4 | ID の照らし合わせの後、`EXECUTE` のリモート不可の命令が `external`（420）・答えが決まっている命令（501・420） | 420・501 | `app/sstp/execute.rs` |
| 5 | 宛先 | 404・503（1 体も居ない） | `areka-sstp` の `pick_target` |
| 6 | 使う台本（`IfGhost`） | 404・400・420 | `areka-sstp` の `choose_script` |
| 7 | ゴーストの設定・読み取り専用 | 420 | `app/sstp/speak.rs`・`execute.rs` |
| 8 | 隠れて台本が待っている席 | 409 | `app/sstp/speak.rs` |
| 9 | 読み直しと切り替えの途中 | 503 | 同上 |
| 10 | 起動の挨拶・終了・切り替え・`\t` の区間 | 503・409 | kanade の `on_receive` |

413 と 408（要求がそろわない）は、読み終える前に決まるので表の外である。

### 接続の輪

```mermaid
stateDiagram-v2
    [*] --> Sniff
    Sniff --> Http: not SSTP
    Sniff --> Reading: SSTP
    Sniff --> Closed: 30s without a decision
    Reading --> Answering: request complete
    Reading --> Lingering: 413 or 408 written
    Reading --> Closed: peer closed
    Answering --> Idle: keep alive
    Answering --> Lingering: close
    Idle --> Answering: next request within 5s
    Idle --> Closed: 5s passed
    Lingering --> Closed: peer closed or limit
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
| ---- | ---- | ---- | ---- | ---- |
| 1.1, 1.2, 1.3, 1.4, 1.6 | 番号の共有・最初の行・終了 | Listener, Sniffer | `start_with_sstp`・`frame::sniff` | 接続の輪 |
| 1.5 | ほかを止めない | SstpConn, SstpDesk | 接続ごとのタスク・`later`・`answer_elsewhere` | Socket の `SEND` |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.9, 2.11, 2.12 | 形・版・文字コード・送り主・順 | RequestReader, CodePage, ExecuteDesk | `parse`・`Refusal`・`Note` | 調べる順 |
| 2.7, 2.8, 2.10, 2.13 | 上限・待ち時間・切断・余分なバイト | SstpConn, Framer | `MAX_REQUEST`・`FIRST_REQUEST_WAIT`・`skip_gap` | 接続の輪 |
| 3.1, 3.2, 3.6, 3.7, 4.8 | 応答の形・文字コード | ReplyWriter | `render` | — |
| 3.3, 3.4, 3.5 | 200 と 204・終わりを待たない | ReceiveArm, SpeakDesk | `SstpOutcome::Done` | Socket の `SEND` |
| 3.8, 3.9, 3.10 | 切断・返せなかったとき | SstpConn | `close_politely`・`sstp_reply_unsent` | 接続の輪 |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7 | 保つ・切る・本数・5 秒 | SstpConn, ReplyWriter | `Keep`・`MAX_KEPT`・`KEEP_WAIT` | 接続の輪 |
| 5.1, 5.2, 5.3, 5.5, 5.6, 5.7, 5.8, 5.9, 5.11 | 宛先 | TargetPicker, SeatFacts | `pick_target` | 調べる順 |
| 5.4, 5.12 | UUID・途中のゴースト | TargetPicker, SeatFacts | `GhostFacts::uuid`・`busy` | 調べる順 |
| 5.10 | 隠れたゴースト | SpeakDesk | `withholds_events` | 調べる順 |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6 | `IfGhost` | TargetPicker | `choose_script` | 調べる順 |
| 7.1, 7.5, 7.6, 7.7 | メソッド・Reference・字の検査・`Entry` | MethodReader, RequestReader | `Speak`・`EventCall`・`Note` | — |
| 7.2, 7.3, 7.4, 7.8, 7.9 | 台本とイベント | ReceiveArm | `on_receive`・`SstpAsk::fallback` | Socket の `SEND` |
| 8.1, 8.2, 8.5 | 語の読み・`notranslate`・`nodescript` | OptionReader, SpeakDesk, SstpSettings | `Options`・`always_translate`・`visible` | — |
| 8.3, 8.4, 8.7 | `nobreak`・`strict`・捨てた記録 | ReceiveArm | 今の `Waiting`・`strict`・`wait_queue_purged` | — |
| 8.6 | `notify` | NotifyTags, ReceiveArm | `run_notify_tags`・`SstpEvent::notify` | — |
| 9.1, 9.3, 9.4, 9.7, 9.8 | 送り主・種類の語・制限 | OriginWords | `SenderName::Sstp`・`SpokenKinds`・`is_external_treated` | — |
| 9.2, 16.5 | レベル | RequestReader | `level_of` | 出どころと Owned |
| 9.5, 9.6, 9.10 | 運ぶヘッダ | MethodReader, ReceiveArm | `PassThru`・`AnswerFacts` | — |
| 9.9 | 影響の記録 | ImpactName | `TalkSender::Sstp` | — |
| 10.1, 15.1, 15.8, 15.9 | 501 と命令の表 | MethodReader, CommandTable | `Command::read` | 調べる順 |
| 10.2, 13.5, 14.4 | `sstp.allow*` | SpeakDesk, SstpSettings | `allow_unspecified_send`・`AllowCommunicate` | 調べる順 |
| 10.3, 10.4 | 503・409 | ReceiveArm, SpeakDesk | `NotAccepted`・`Locked` | 調べる順 |
| 10.5, 10.6, 10.7 | 500・408・止めない | SstpPort, SpeakDesk | `Failed`・`REPLY_WAIT` | Socket の `SEND` |
| 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7 | 中断（`OnSSTPBlacklisting` は送らず、台帳にだけ書く） | BreakEvent | `Cause::Break`・`ShownTalk::sender` | — |
| 12.1, 12.2, 12.3, 12.4, 12.5 | 印 | SpeakDesk, ReceiveArm | `SstpAsk::show` | — |
| 13.1, 13.2, 13.4, 13.9, 14.1, 14.2, 14.3, 14.5 | `COMMUNICATE` と `GIVE` | MethodReader | `Speak` | — |
| 13.3, 13.6, 13.7, 13.8 | `Surface`・種類の語・会話・2.x | ReceiveArm, OriginWords | `with_surface`・`translate_kind`・`AddressBook` | — |
| 15.2, 15.3, 15.5, 15.6, 15.12 | 名前・版・状態・プロパティ・移動 | ExecuteDesk | `Reply::data`・`seat_kvs`・`MoveCueSink` | — |
| 15.4 | 一覧 | ExecuteLists | `list_reply` | — |
| 15.7, 15.13 | リモート不可・読み取り専用 | CommandTable, ExecuteDesk | `Command::local_only` | 調べる順 |
| 15.10, 15.11 | `DumpSurface` | SurfaceDump | `check_places` | — |
| 16.1, 16.2, 16.3, 16.4, 16.6, 16.7, 16.8 | HTTP の口 | HttpArm | `POST /api/sstp/v1`・`gate::check` | — |
| 17.1, 17.7 | `uniqueid`・記録に出さない | OwnedId, BootNotice | `KanadeConfig::owned_id`・`is_private` | — |
| 17.2, 17.3, 17.4, 17.5, 17.6 | 判定と扱い | OwnerLookup, SpeakDesk, ReceiveArm | `owner_of`・`SstpFrom::owned` | 出どころと Owned |
| 18.1 | 1 件の記録 | SstpPort | `sstp_answered` | — |
| 18.2, 18.3 | MCP と post を変えない | Bridge, ReceiveArm | 既定の型の引数・post の見分け | — |
| 18.4, 18.5, 18.6, 18.7, 18.8 | テスト・実機・台帳・文書・測り | （テストと文書） | Testing Strategy・「測る事」「記録と文書」 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
| ---- | ---- | ---- | ---- | ---- | ---- |
| Sniffer・Framer（`sstp/frame.rs`） | 線・純粋 | 最初の行と要求の区切り | 1.1, 1.2, 2.7, 2.13 | — | Service |
| RequestReader・MethodReader・OptionReader・CodePage（`sstp/`） | 線・純粋 | 要求を値にする | 2, 7, 8.1, 9, 13, 14, 16.5 | encoding_rs (P0) | Service |
| TargetPicker（`sstp/target.rs`） | 線・純粋 | 宛先と台本を選ぶ | 5, 6 | — | Service |
| CommandTable（`sstp/execute.rs`） | 線・純粋 | 命令の表とパラメータ | 15 | — | Service |
| ReplyWriter（`sstp/reply.rs`） | 線・純粋 | 応答のバイト列 | 3, 4.8 | encoding_rs (P0) | Service |
| Listener・SstpConn・SstpPort・Bridge（`mcp/`） | 受け口 | 接続と橋 | 1〜4, 10.6, 18.1 | tokio (P0), areka-sstp (P0) | Service, State |
| HttpArm（`mcp/dispatch.rs`） | 受け口 | HTTP の口 | 16 | gate (P0) | API |
| SstpDesk・SeatFacts・SpeakDesk・NotifyTags・OwnerLookup（`app/sstp/`） | UI | 宛先・断り・依頼 | 5, 8, 10, 12, 17 | areka-interface (P0), kanade (P0) | Service |
| ExecuteDesk・ExecuteLists・SurfaceDump（`app/sstp/`） | UI | 命令の実行 | 15 | areka-ghost (P0), emo-present (P1) | Service |
| ReceiveArm・BreakEvent・BootNotice・OriginWords（`kanade/`） | 進行 | 台本・イベント・中断・通知 | 7〜9, 11, 13, 17.1 | areka-talk (P0) | Service, State |
| OwnedId（`kanade/owned_id.rs`） | 進行 | ID の値 | 17.1, 17.7 | — | State |
| SstpSettings（`session/sstp_settings.rs`） | 席 | descript の値 | 8.2, 10.2 | areka-parsers (P0) | State |
| ImpactName（`runtime/script_impact.rs`） | 記録 | 呼び名 | 9.9 | areka-talk (P0) | — |

### 線の層（areka-sstp）

`Encoding` は `encoding_rs::Encoding` で、`lib.rs` が公開し直す。`areka-mcp` と `areka` は `encoding_rs` を直に引かない。

#### frame

```rust
pub enum Sniff { NeedMore, Sstp, Other }
/// 最初の空白の次が `SSTP/` か。空白の前が 64 バイトを超えるか、改行が先に来たら `Other`。
pub fn sniff(head: &[u8]) -> Sniff;
/// 要求の終わり（空行の次）の位置。
/// `from` は前に見終えた位置。1 度見た所を読み直さず、長い要求でも手間が長さに比例する。
pub fn request_end(buf: &[u8], from: usize) -> Option<usize>;
/// 次の要求の前の NUL と空行の長さ。
pub fn skip_gap(buf: &[u8]) -> usize;
```

ブラウザの HTTP の要求は `POST /… HTTP/1.1` の形で始まり、`SSTP/` の形にならない。よその Web ページが Socket の SSTP を装う道は無い。

#### request・method・option

```rust
pub struct Request {
    pub encoding: &'static Encoding,
    pub major: u8,
    pub sender: String,
    pub connection: ConnectionWish,          // Absent・KeepAlive・Other
    pub security_level: Option<Level>,       // 書かれた値（ほかの値は External と Note）
    pub security_origin: Option<String>,
    pub options: Options,
    pub address: Address,                    // ReceiverGhost* 3 つ・Ghost
    pub owned_id: Option<OwnedIdText>,
    pub method: Method,
    pub notes: Vec<Note>,
}
pub enum Method { Speak(Speak), Execute(Command) }
pub struct Speak {
    pub kind: SpeakKind,                     // Send・Communicate・Give
    pub event: Option<EventCall>,
    pub scripts: Vec<ScriptCase>,            // IfGhost の値（既定の台本は None）と台本
    pub marker: Option<String>,
}
pub struct EventCall {
    pub name: String,
    pub references: Vec<String>,             // 抜けた番号は空
    pub surface: Option<String>,
    pub pass_thru: Vec<(String, String)>,    // 頭を除いた名前と値（検査の済んだ分だけ）
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level { Local, External }
pub enum Via { Socket, Http { origin: Option<String> } }

/// 断り。応答の文字コードを必ず持つ（決まらなければ UTF-8）。
pub struct Refusal {
    pub status: Status, pub reason: &'static str, pub encoding: &'static Encoding, pub major: Option<u8>,
    pub connection: ConnectionWish, pub sender: Option<String>, pub method: Option<String>, pub notes: Vec<Note>,
}
pub fn parse(bytes: &[u8], fallback: &'static Encoding) -> Result<Request, Refusal>;
pub fn level_of(request: &Request, via: &Via) -> Level;
```

- **断り**: 断るときも、読めた分の送り主・メソッドの名前・`Connection`・`Note` を入れる。記録（10.1・18.1）と、接続を保つかの判断（4.1〜4.5）に使う。
- **文字コード**: 復号の前に、行の頭が `Charset`（大小を区別しない）の行をバイトのまま探す。`Encoding::for_label` で引けない名前、書き出しに使えない文字コード（UTF-16 など）、復号で置き換えが起きた要求は 400 とする。
- **`Charset` が無いとき**: `fallback` を使う。`fallback` は `code_page::of_code_page(GetACP())` で、起動のときに 1 度だけ決める。表に無い番号は Shift_JIS とする。
- **行の読み**: `:` の無い行と、番号が 1024 以上の `Reference` は 400 とする。値は頭の半角の空白とタブだけを削る。同じ名前の見出しが 2 つ在れば後の方を使う。`Script`・`IfGhost`・`X-SSTP-PassThru-*` は例外で、`Script` と `IfGhost` は順に全部、運ぶヘッダは先の方を使う（9.10）。既定の台本が 2 つ在れば先の方を使う（正典に決まりは無い。areka の決め）。
- **`SEND`・`NOTIFY`**: `Event` と `Script` を写す。イベントの名前が空（`str::trim` の後で空。全角の空白だけの名前も含む）なら 400。台本も `Event` も `IfGhost` も無ければ 400（6.6）。
- **`COMMUNICATE`**: `OnCommunicate` に直す。Reference0 は送り主（`user` と大小を問わず一致すれば `user`）、1 は `Sentence`、2 以降は要求の Reference0 以降。`Sentence` が空なら 400。
- **`GIVE`**: `Document` は Reference0＝`user`・1＝値の `OnCommunicate`、`Song` は Reference0＝値の `OnMusicPlay`。両方在れば `Document` を使って `Note::SongUnused` を残す。どちらも無ければ 400。
- **`SecurityOrigin`**: Socket では要求の値、HTTP では `Origin` の値を使う。無ければ kanade が `null` と書く。`parse` は届き方を知らないので、本文の値をそのまま返す。HTTP の腕（HttpArm）が、`parse` の後に `Request::security_origin` を `Origin` の値に置き換え、本文に値が在れば `Request::notes` に名前を足す。
- **字の検査**: イベントの名前・Reference・送り主・`Surface`・`Marker`・`SecurityOrigin` に CR・LF・NUL が在れば 400。`Script` の中の CR・LF・NUL は、今の `strip_line_breaks` が取り除く。
- **運ぶヘッダ**: 頭を除いた名前が空か、`:` か ASCII の図形文字でない字（空白・制御文字を含む）を含むか、頭をもう 1 度含むか、同じ名前の 2 つ目か、値に CR・LF・NUL が在れば、その行だけを捨てて `Note::PassThruDropped` を残す。`PassThru::new`（`kanade/pass_thru.rs:30`）が断る物を、ここで全部除く。
- **`Note`** は、使わなかったヘッダの名前・知らない `Option` の語・`SecurityLevel` のほかの値・`Entry` が在ったこと・捨てた運ぶヘッダの名前を持つ。**値は `SecurityLevel` だけを持つ。**1 つの名前は 64 字、1 つの要求は 32 件までで切る。
- **`OwnedIdText`** は `Debug` を自分で書き、`（省略）` とだけ出す。中身を取り出す関数は `matches(&self, known: &str) -> bool` だけである。

#### target

```rust
pub struct GhostFacts<'a> {
    pub sakura_name: &'a str, pub kero_name: &'a str, pub name: &'a str, pub uuid: Option<&'a str>,
    pub window: Option<u32>, pub displayed: bool, pub busy: bool,
}
pub struct Picked { pub index: usize, pub named: bool, pub rivals: usize }
/// `ghosts` は起動した順。`owner` は ID の持ち主。
pub fn pick_target(request: &Request, ghosts: &[GhostFacts], owner: Option<usize>) -> Result<Picked, Status>;
pub enum Chosen<'a> { Script(&'a str), None }
pub fn choose_script<'a>(speak: &'a Speak, ghost: &GhostFacts, allow_default: bool) -> Result<Chosen<'a>, Status>;
```

- `pick_target` は、`ReceiverGhostHWnd` → `ReceiverGhostUUID` → `ReceiverGhostName` → `Ghost` → `IfGhost` → `Sender: First`（`SEND` と `NOTIFY` だけ）→ ID の持ち主 → 表示中、無ければ最後、の順に見る。`ReceiverGhost*` か `Ghost` が在って当たらなければ 404 で止まる。
- `named` は、名指しで決まったときに真になる。ID の持ち主で決まったときは偽だが、Owned なので 10.2 には当たらない。
- 同じ名前のゴーストが 2 体以上当たれば、表示中、無ければ先に起動した方を選び、残りの数を `rivals` に入れる。呼び手が警告を残す。
- UUID の形は、base64 の 22 文字と `==` である。`uuid` が `None` のゴーストは、どの UUID とも一致しない。
- `choose_script` の `allow_default` は `sstp.allowunspecifiedsend` の値で、Owned の要求ではいつも真とする。`Event` が在るときは、台本が無くても断らない。

#### execute

```rust
pub enum Command {
    Name, Names, GhostName, ShellName, BalloonName, GhostNameList, ShellNameList, BalloonNameList,
    Version, ShortVersion, Status, GetProperty { name: String }, SetProperty { name: String, value: String },
    MoveAsync { args: Vec<String> }, DumpSurface(DumpArgs),
    EmptyList,                                // GetHeadlineNameList・GetPluginNameList
    Fixed { name: String, status: Status, local_only: bool },   // 答えが 501 か 420 に決まっている命令と、表に無い命令
}
impl Command {
    /// `Err` は形の誤り（400）だけ。働きの無い命令は `Fixed` になる。
    pub fn read(command: &str, references: &[String]) -> Result<Command, &'static str>;
    /// 正典が「リモート不可」とする命令か。
    pub fn local_only(&self) -> bool;
}
```

- `Command[a,b]` は、最初の `[` から最後の `]` までをカンマで分ける。引用符は見ない（正典が、カンマを含む値は `Reference0` 以降で渡すと書く）。
- **リモート不可の命令**（正典が印を付けた 9 個）: `SetTimeShift`・`Quiet`・`CompressArchive`・`ExtractArchive`・`DumpSurface`・`MoveAsync`・`SetTrayIcon`・`SetTrayBalloon`・`SetProperty`。`Restore` には印が無い。`GetFMO` は断らず、中身を伏せる（要件 15.7）。
- 断りは UI スレッドの入口が、`owner_of` でレベルを決めた後、宛先を選ぶ前に行う。リモート不可の命令が `external` なら 420、次に `Fixed` ならその番号を返す（要件 15.7 を先に見る）。Owned の要求は、`SecurityLevel` に何が書かれていても `local` になる（17.4）ので、読みの段では断らない。
- 「待つ」の 9 個の命令は、つなぐまで `read` が 501 の `Fixed` にする。つなぐときに `Command` の値にし、`app/sstp/execute.rs` の `match` に腕を足す。

**EXECUTE の命令のうち、働きの無い答えを返す物**

| 命令 | 答え | 理由 |
| ---- | ---- | ---- |
| `Quiet`・`Restore` | 501 | 台詞を止めておく状態が areka に無い |
| `CompressArchive`・`ExtractArchive` | 501 | 書庫を任意のフォルダへ作る・解く働きが無い。`ExtractArchive` はファイルを書く先の守りから作る必要が在る |
| `SetCookie`・`GetCookie` | 501 | 送り主ごとの保存の場所が無い |
| `SetTimeShift` | 420 とエラーログの警告 | 正典が、許可の起動オプションの無い起動ではこの答えと定める。areka にそのオプションは無い |
| `GetHeadlineNameList`・`GetPluginNameList` | 200・0 件 | areka はどちらも扱わないので、認識している数は 0 である |
| `GetFMO` | 501（`ghost-fmo` の着地まで） | FMO の 1 組の中身を作る関数が無い |
| `GetGhostUUIDList`・`GetBalloonUUIDList`・`GetShellUUIDList` | 501（`ghost-uuid` の着地まで） | UUID の計算が無い |
| `GetGhostMetaInfoList`・`GetBalloonMetaInfoList`・`GetShellMetaInfoList` | 501（`ghost-uuid` の着地まで） | `metainfo` と `githubrepo` を読む関数が無い |
| `SetTrayIcon` | 501（`tasktray-ghost-icon` の着地まで） | アイコンを差し替える受け口が無い |
| `SetTrayBalloon` | 501（`tasktray-balloon` の着地まで） | 通知を出す受け口が無い |
| `DumpSurface` に `アニメーションID` が在るとき | 501（1 枚も書かない） | コマごとの絵を書き出す働きが無い |
| 表に無い命令 | 501 | 正典に無い |

#### reply

```rust
pub enum Status { Ok, NoContent, BadRequest, NotFound, Timeout, Conflict, TooLarge, Refuse, Internal, NotImplemented, Unavailable, VersionNotSupported }
pub struct Reply { pub status: Status, pub script: Option<String>, pub headers: Vec<(String, String)>, pub data: Option<String>, pub reason: Option<&'static str> }
pub enum Keep { None, KeepAlive, Close }     // 応答に付ける Connection
pub struct Rendered { pub bytes: Vec<u8>, pub replaced: usize }
pub fn render(reply: &Reply, encoding: &'static Encoding, keep: Keep) -> Rendered;
```

- 並びは、状態の行・`Charset`・`Connection` と `Keep-Alive`・`Content-Length`（保つときに追加データが在れば）・`Script`・運ぶヘッダ・空行・追加データとする。
- **見出しの値から CR・LF・NUL を取り除いてから書く。**ゴーストの返した値で応答の行が増えることを防ぐ。
- 表せない字は 1 字ごとに `?` に替え、数を `replaced` に入れる。
- 追加データは、保つなら `Content-Length` で長さを示し、後ろに空行を付けない。保たないなら、改行で終わらせてから空行を 1 つ付ける。空の追加データは、無いのと同じに書く。
- 一覧は 1 件ごとに CR+LF で終える。`GetNames` の一覧の終わりの空行は、保つときは追加データの中に入れ、保たないときは応答の最後の空行と兼ねる。

### 受け口の層（areka-mcp）

#### SstpPort

```rust
/// UI スレッドへの送り口（`start_with_sstp` に渡す）。
pub struct SstpPort { /* Sender<SstpCall>・fallback・待つ上限 */ }
pub struct SstpCall { pub request: areka_sstp::Request, pub via: areka_sstp::Via, pub reply: ReplyTo<areka_sstp::Reply> }
pub fn sstp_entrance(fallback: &'static Encoding, limit: Duration) -> (SstpPort, Receiver<SstpCall>);
```

- 待ちは `bridge.rs` から取り出した `wait` を使う。送った直後に `delivered()` を呼ぶ所も `bridge.rs` の 1 つの関数に置く（`tick_gate_config_producers_tests.rs` がファイルごとの数を固定している）。時間切れは 408、答えずに手放された（終了の途中）は 503 とする。
- **記録**: 要求 1 つにつき `sstp_answered` を info で 1 件残す。欄は `sender`・`method`・`command`・`ghost`・`via`・`status`・`reason`・`ignored`（使わなかったヘッダの名前の列）である。断りの理由は `Reply::reason` と `Refusal::reason` から取る。台本・Reference・`ID` の値は載せない。
- 捨てた運ぶヘッダは `sstp_pass_thru_dropped`（warn・名前だけ）、`SetTimeShift` はエラーログ（宛先 `areka::log::error`）の warn に残す。
- 応答の置き換えが在れば `sstp_reply_unmappable`（warn）、送れなければ `sstp_reply_unsent`（info）、要求が終わる前に切れたら `sstp_peer_closed`（info）を残す。

#### SstpConn

| 定数 | 値 | 意味 |
| ---- | ---- | ---- |
| `MAX_REQUEST` | `MAX_BODY_BYTES`（4 MiB） | 要求の上限。空行までを数える |
| `FIRST_REQUEST_WAIT` | 30 秒 | 接続の始まりから。最初の行の見分けも含む |
| `KEEP_WAIT` | 5 秒 | 応答の後、次の要求がそろうまで |
| `MAX_KEPT` | 16 | 保つ接続の数。数は接続の終わりに必ず戻す（値の `Drop`） |
| `LINGER_BYTES`・`LINGER_WAIT` | 16 MiB・2 秒 | 切る前に読み捨てる上限 |

- 見分けの前に読んだ分は `Cursor` に入れ、残りの読みの側とつないで hyper へ渡す（`AsyncReadExt::chain` と `tokio::io::join`）。HTTP と決まった接続の動きは今と同じである。30 秒の内に見分けが付かなければ、何も返さずに閉じる。
- **`close_politely`**: 応答を書いた後、書きの側を閉じ、相手が閉じるか上限に達するまで読み捨ててから閉じる。応答の後に切る全部の道で使う。要求の後ろにゼロ終端などが残っていても、応答が失われないようにするためである。
- 切断の後も、始めた台詞は取り消さない。

#### HttpArm

##### API Contract

| Method | Endpoint | Request | Response | Errors |
| ---- | ---- | ---- | ---- | ---- |
| POST | `/api/sstp/v1` | `text/plain`・SSTP の要求 | 200・`text/plain`・SSTP の応答 | 403・405・415・411 |

- 調べる順は、`gate::check`（403）→ `POST` か（405・`Allow: POST`）→ `Content-Type`（415）→ `Content-Length`（411）である。403 はパスを見る前に、MCP の口と同じ関数で決まる。
- `Content-Type` は、`;` より前が `text/plain`（大小を区別しない）なら受ける。本文は SSTP の `Charset` で読む。応答の `Content-Type` には `charset` を付ける（`text/plain; charset=<応答の文字コード>`）。ブラウザは `charset` が無いと UTF-8 で読み、Shift_JIS の応答が化けるためである。
- 本文が 4 MiB を超えたら、`LINGER_BYTES`・`LINGER_WAIT` の内で残りを読み捨ててから、HTTP の 200 に SSTP の 413 を載せる。最後の空行が無くても読む。空行の後ろの余分は使わない。
- `Origin` が在れば、このパスの全部の応答に `Access-Control-Allow-Origin: <Origin の値>` と `Vary: Origin` を付ける。`text/plain` の `POST` は事前の確認（`OPTIONS`）が要らない形なので、`OPTIONS` は 405 のままとする。
- SSTP の `Connection` は見ず、応答にも付けない（`Keep::None`）。

### UI の層（areka）

#### SstpDesk

- 受け口 `SstpInbox(Receiver<SstpCall>)` を World に据え、`Input` の段の `mcp::drain` の後に `sstp::drain` を回す。1 件ごとに席を読み直す。
- `later` は、返事の型によらない形に変える。

```rust
pub(crate) fn later<A: Send + 'static>(world: &mut World, reply: ReplyTo<A>, poll: impl FnMut(&mut World) -> Option<A> + 'static);
/// 待つ側が居なくなっても、`poll` が答えるまで続ける（書き出しの途中で止めない）。
pub(crate) fn later_to_end<A: Send + 'static>(/* 同じ */);
/// 名前つきのスレッドで `work` を行い、そこから答える。
fn answer_elsewhere(reply: ReplyTo<Reply>, work: impl FnOnce() -> Reply + Send + 'static);
```

- 終了を始めた所（`mcp::close`）で SSTP の受け口も外す。預かっている要求は 503 になる。

#### SeatFacts

- 起きた順の席のうち、`seat_ghost(world, seat)` に実行系が在る席と、`ReloadInFlight` か `SwitchInFlight` の印が在る席を数える。印だけの席は `busy` とする。実行系も印も在る席は `busy` とせず、kanade の `NotAccepted` に任せる。
- 名前は `SeatGhost::names`、`busy` の席は席の部品 `GhostSeatNames` から取る。`busy` の席の相方側の名前だけは部品に無いので、`GhostSeatCurrent` のフォルダの descript を読む。
- 窓の番号は `seat_windows(world, seat)` の本体側の窓の `WindowHandle` の下 32 ビットを使う。Windows の窓の番号は 32 ビットに収まる。
- `displayed` は、交代モードの表示中の席（今の `displayed_seat`）である。

#### SpeakDesk

1. `owner_of` → `pick_target` → `choose_script`。
2. Owned でなければ、`named` が偽で `allow_unspecified_send` が偽なら 420。`SpeakKind::Communicate` で `AllowCommunicate` が偽なら 420。
3. `withholds_events` が真なら 409。
4. `busy` なら 503。
5. `KanadeMsg::Sstp` を送り、結果を `Reply` に写す。

| 結果 | 応答 |
| ---- | ---- |
| `Done`（台本かヘッダが在る） | 200 |
| `Done`（どちらも無い） | 204 |
| `NotAccepted` | 503 |
| `Locked` | 409 |
| `Invalid` | 400 |
| `Failed`・返信端が落ちた・送れない | 500 |

- `always_translate` が真なら、`notranslate` を偽にして渡す。
- 印の値は `SstpShow { sender: 送り主, marker: 要求の Marker, visible }` とする。`visible` は、`nodescript` が在ってレベルが `local` のときだけ偽になる。
- 返信端が、ゴーストの終わりで落ちたときも 500 とする。ただし、アプリの終了の途中なら SstpPort の側で 503 になる。

#### NotifyTags

```rust
/// 台本から、許すタグだけを順に実行する。実行しなかった字とタグの数を記録する。
pub(super) fn run_notify_tags(world: &mut World, seat: GhostSeatId, script: &str, origin: ScriptOrigin);
```

| タグ | 実行の仕方 |
| ---- | ---- |
| `\![raise]`・`\![notify]` | `KanadeMsg::ScriptRaise`（`talk_id: None`） |
| `\![raiseother]`・`\![notifyother]` | `session` の `on_send` |
| `\![set,property]` | `seat_kvs` の書きを `write_queue` に積む |
| `\![get,property]` | 同じ `write_queue` の中で値を読み、`KanadeMsg::PropertyEvent` を送る。同じ要求の先の書きが済んだ値になる |

- 台本の書きの列 `PropWriteQueue` の送り口は使わない。実行系の外に複製を持つと、終了のときの列の `join` が終わらなくなるためである（`ghost/runtime.rs:448`）。
- 台本は `areka_parsers::sakura::parse` で読む。`\![parallel]` の印と、ほかのタグと字は読み飛ばす。
- 順は、イベントの NOTIFY → タグ、とする。kanade の答えは `later_to_end` で待つ。408 を返した後でも、受け付けられたらタグを実行する。kanade が `NotAccepted` か `Locked` と答えたら、タグも実行しない。`Event` が無いときも、イベントと台本の無い依頼を送って受け付けるかを確かめる。
- `\![raise]` の返事の台本は、台本の `\![raise]` と同じ決まりで今の台詞を置き換えうる。要求の台本そのものは、台詞を始めない。

#### OwnerLookup

```rust
/// ID の持ち主。HTTP で届いた要求では、照らさずに `None`。
pub(super) fn owner_of(world: &World, via: &Via, id: &OwnedIdText, seats: &[Seat]) -> Option<usize>;
```

- 実行系の在る席の `GhostRuntime::owned_id()` と比べる。`ghost-fmo` が着地していれば、続けて FMO の識別 ID と比べる。読み直しの途中の席は ID を持たない。
- 一致しなければ `sstp_owned_id_unmatched`（info）を残す。HTTP なら `sstp_owned_id_ignored`（info）とする。どちらも値を載せない。

#### ExecuteDesk・ExecuteLists

| 命令 | 元 | スレッド |
| ---- | ---- | ---- |
| `GetName`・`GetGhostName` | 席の名前。`name` が無ければフォルダ名 | UI |
| `GetShellName` | `GhostRuntime::mount().shell.dir` の `descript_name` | 外 |
| `GetBalloonName`・`GetProperty` | `SylphyaReader::resolve_dotted_str`（問い手はゴースト自身） | UI |
| `GetVersion`・`GetShortVersion` | `areka/<版>`・`<版>`。版は `basewareversion` と同じ `CARGO_PKG_VERSION` | UI |
| `GetStatus` | `KanadeMsg::StatusQuery`。印の在る席は `scriptbusy` | UI（後から） |
| 一覧 4 つ | `list_ghosts`・`list_balloons`・`list_all_shells`・`sakura_name` | 外 |
| `SetProperty` | `seat_kvs` の書きを、今の書きの列 `write_queue` で行う | 外 |
| `MoveAsync` | `MoveCueSink` に合図を 1 つ渡す | UI |

- 一覧はその場でフォルダを読む。並びは今の走査の決まり（フォルダ名のバイト順）なので、入っている物が変わらなければ同じになる。`property-catalog-lists` の写しは使わない。UI スレッドの外で読めば足り、着地の順にも左右されないためである。
- UUID と metainfo の一覧は、`ghost-uuid` の着地の後に、同じ `list_ghosts` の項目の `Identity::uuid_keys` から作る。名前の一覧と並びがそろう。
- `SetProperty` は、今の `seat_kvs`（`app/settings/apply.rs:106`）でゴーストの層へ書く。書きが済むまで記憶を閉じない札が付いている。結果: `Written`＝204、`Refused`・`Rejected`・空の値＝400、`Withheld`＝420、`Failed`＝500。
- `MoveAsync` は、`parse_move_command` の結果を先に見る。パラメータが 1 つも無いか、`MoveNote::MalformedArg`・`UnparsableAxis` が在れば 400 とする。動かすのはスコープ 0 とする（正典に、スコープを選ぶ書き方が無い）。
- `readonly::of(world)` が真なら、`DumpSurface` も 420 とする。
- `SetProperty` と `DumpSurface` は、台本で行ったときと同じ段で、影響の記録に `sstp:<送り主>` の名で残す（MCP の `set_property_impact.rs` と同じ形）。
- `busy` の席への `EXECUTE` は、席の名前と一覧と版と状態には答え、実行系の要る命令は 503 とする。

#### SurfaceDump

- 絵は MCP の `dump_surface` と同じ `EmoPresenter::compose_alone`、PNG は `png_image::encode_png` を使う。1 フレームに 1 枚だけ合成し、PNG にすることと書き出しは外のスレッドで行う。`later_to_end` で最後まで続ける。
- サーフェスの並びは `offline_dump/surface_list.rs` の `read_surface_list` と `resolve` を使う。`__system_surface_all__` は `surface_ids` の全部、`__system_surface_defined__` は、シェルの `surfaces*.txt` に書かれた番号とする。
- **`check_places`**: 1 枚目を書く前に、全部の `png_path` を調べる。相対のディレクトリは、宛先のゴーストの `ghost/master` を元にする。`..` を解き、在る所までの親フォルダを `canonicalize` した道が、`BootContext::roots` のゴースト・シェル・バルーンの置き場（`ghost_store`・`shell_store`・`balloon_store`）の下に在ることを求める。`prefix` に `:` が在れば断る（NTFS の別の流れへ書けるため）。1 枚でも外れれば、1 枚も書かずに 400 とエラーログにする。
- `ゼロ位置切り出し` は読むが、絵は変わらない。areka の合成は、初めから原点より左と上を切るためである（`crates/areka-emo-compose/src/plan_bounds.rs` の説明）。0 のときに負の座標の部分が出ないことは、正典と違う。

### 進行の層（areka-kanade）

#### ReceiveArm

```rust
// kanade/sstp_receive.rs
pub struct SstpReceive {
    pub from: SstpFrom, pub event: Option<SstpEvent>, pub script: Option<String>,
    pub nobreak: bool, pub notranslate: bool, pub strict: bool,
    pub show: SstpShow,                      // balloon-markers の着地の後
    pub reply: ReplySender<SstpOutcome>,
}
pub struct SstpFrom { pub name: Arc<str>, pub security_origin: Option<Arc<str>>, pub level: SecurityLevel, pub owned: bool }
pub struct SstpEvent { pub name: String, pub references: Vec<String>, pub pass_thru: PassThru, pub notify: bool }
pub enum SstpOutcome {
    Done { script: Option<String>, headers: Vec<(String, String)> },
    NotAccepted, Locked, Failed,
    Invalid,                                 // 値の検査で断った。何も送っていない
}
```

`on_receive` は、`State::sstp_result` を空にし、イベントの値を今の `validate_notify` で調べてから、次の順に決める。検査に落ちれば `Invalid` を返し、何も送らない。**検査の前に送ると、送出の檻が `Failed` を返し、`to_unloading_fault` でゴーストが終わるためである。**

1. `\t` の区間（`sakura-time-critical` の `stage` が `Inside`）で、Owned でも `nobreak` でもなければ `Locked`。`accepts` には足さない。
2. イベントが在るか、`nobreak` が無いなら、`accepts` が偽のとき `NotAccepted`。`nobreak` の台本だけなら、`is_live_phase` が偽のとき `NotAccepted`（post の `nobreak` と同じ）。ただし改行を除いた台本の先頭が `\![parallel]` なら、待つ列に入らずその場で始まるので、`accepts` で決める。
3. イベントが在れば、`EventId::PassThru` の GET を送り、`NotifyStage` に控える。`notify` なら NOTIFY を送って終わる。
4. 台本だけなら、今の `on_send` へ渡す。どちらも無ければ何もせず `Done`（空）。

**応答に台本が無いとき**: `on_notify_reply` の「台本なし」の腕で、`SstpAsk::fallback`（台本と、その台本の `RequestOrigin`）が在れば取り出し、出どころを下の表の 3 行目の値に替えて `on_send` へ渡す。`on_send` は翻訳を `translate::defer` で直に頼むので、応答が台本なしでも翻訳される。このとき、`step_with` は応答の元のイベントを出どころ・元のイベント・記録の表示に使わない（`State` の印 `sstp_fell_back` を見る）。要求の台本に、イベントの出どころと Reference を付けないためである。

**結果の決め方**: 腕が `State::sstp_result` に置き、殻が依頼の処理の後に取り出す。`on_send` と `on_notify_reply` は MCP と post も使うので、置くのは頼みの送り手が `TalkSender::Sstp` のときだけとする。

| 腕の結果 | 応答の台本 |
| ---- | ---- |
| `Started(TalkId)` | `State::shown` の台本（番号が同じとき） |
| `Queued(台本)` | 待つ台本。同じ処理の中で始まっていれば（列が空で `shown` が替わった）`shown` の台本 |
| `Parallel(台本)` | その台本 |
| `Nothing` | 無し |

運ぶヘッダは `ShioriProbe::take_answer` の事実から取る。MCP の `query_shiori` と同じ置き場で、頭が違う見出しは入らない。

**SHIORI が返事を作る途中に、自分のゴーストへ同期に `SEND` したとき**: kanade はその SHIORI を待っているので、10 秒後の 408 まで返らない。届いた台本は後で再生される。`GetProperty` と一覧は kanade を通らないので、すぐ返る。この決まりは変えない。

#### OriginWords

| 使う所 | `Sender` | `SenderType` | `SstpKind` | レベル |
| ---- | ---- | ---- | ---- | ---- |
| `Event` の要求 | 送り主 | `external,sstp` | Owned なら `Owned`、ほかは `NotOwned` | 要求のレベル |
| `OnCommunicate` の要求 | 送り主 | `external,sstp,communicate` | 同上 | 同上 |
| 要求の台本の `OnTranslate` | `areka` | `internal` | 同上 | 同上 |
| 応答の台本の `OnTranslate` | `areka`（今のまま） | 元のイベントの値（今のまま） | 同上 | 応答のレベルで下げた値 |

- `SenderName::Sstp { name, security_origin }` を足し、`wire()` の `SecurityOrigin` はこの値から出す。ほかの送り主は今と同じ `null` である。`RequestOrigin` の欄は増えない。
- `is_external_treated` は、`NotOwned` ならレベルが `local` でも真になる（`talk/origin.rs:192`）。9.8 は値を入れるだけで満たせる。
- post の見分け（`kanade/schedule/sstp.rs:228`）は、`SenderName::Areka` でなく `TalkSender::Runner` で行う形に直す。上の表の 3 行目が `areka` を名乗るためである。
- `SpokenKinds` は `sstp_send_owned` を `sstp_send`・`owned`・`remote` に分ける。`communicate` は `ghost-communicate` と同じ欄とする。値は `SstpAsk` が持ち、`talk_spoken::seal` の MCP の名前との比べはやめる。`OnTranslate` の Reference1 も同じ値から作る。並びは `communicate`・`sstp-send`・`owned`・`remote`・`notranslate` である。
- **続きの台詞は、元の台詞と同じ 1 本として扱う。**対象は、選択肢の `script:` の続きと、`\![embed]` の続き（`sakura-embed-directive`）である。`ShownTalk` に再生を始めた台詞の種類の語を控え、続きを始める所で `notranslate` を除いて写す。選択肢の続きでは `talk_origin::of_shown` が送り手と一緒に返す。これが無いと、名前との比べをやめたときに、MCP の `sakurascript` の続きから `sstp-send,owned` が消える。返事でレベルが下がっても、語は変えない。許す・断るの判断には、語でなくレベルと `ScriptOrigin` を使う。
- 印の値（`meta.sstp`）も、同じ 2 つの続きへ同じ控えから写す。
- MCP の `sakurascript` は `sstp-send,owned` のまま、post は Reference1 だけ `sstp-send,owned`、喋りの知らせは空のまま変えない。

| SSTP の台本 | 種類の語 |
| ---- | ---- |
| 要求の台本 | `sstp-send`。Owned なら `owned`、レベルが `external` なら `remote` を足す |
| `OnCommunicate` の応答 | `communicate`。Owned なら `owned`、レベルが `external` なら `remote` を足す |
| ほかの `Event` の応答 | 無し（MCP の `raise_event` と同じ。正典が挙げる語に当たる物が無い） |

- `Surface` は `PassThru::with_surface` が、`ID` の直後に書く見出しの並びの先頭に入れる。`EventId` に種類は足さない。
- `OnCommunicate` かどうかは、イベントの名前が `OnCommunicate` かで決める。`SEND` で `Event: OnCommunicate` を送ったときも同じになる。

#### BreakEvent

`Cause::Break` のイベントの名前を、`State::shown` の送り手で選ぶ。`TalkSender::Sstp` なら `OnSSTPBreak`、ほかは `OnBalloonBreak` である。Reference・送る時・送らない時の決まりは同じ関数のままなので変わらない。印の値（`SstpShow`）は見ない。選択肢の `script:` で続いた台本は、今の決まりで元の送り手を引き継ぐので、SSTP の台詞として扱う。

`OnSSTPBreak` は `private_event.rs` の `SCRIPT_CARRIERS` にも足す。通知の文を含む台本を Reference0 に載せうるからである。

#### OwnedId と uniqueid

```rust
/// Owned SSTP の ID。`Debug` は中身を出さない。`Display` は持たない。
#[derive(Clone, PartialEq, Eq)]
pub struct OwnedId(Box<str>);
impl OwnedId { pub fn generate() -> Option<Self>; pub fn as_str(&self) -> &str; }
```

- **値**: `rand` の `rngs::SysRng`（OS の乱数）から `try_fill_bytes` で 16 バイト（128 ビット）を直に取り、32 桁の 16 進にする。`rand` は `dola` が既定の機能で使っているので、`areka-kanade` の依存に 1 行足すだけで、外部クレートは増えない。`RandomState` は、暗号に使える強さを標準ライブラリが約束していないので使わない。乱数を取れなければ `error!` を残し、`uniqueid` を送らず、どの `ID` も一致させない。
- **寿命**: `ghost/runtime.rs` の `boot_wired` が、実行系を起こすたびに作る。SHIORI の読み直しも実行系を起こし直すので、新しい値になる。値は `KanadeConfig::owned_id` と `GhostRuntime` が持ち、ファイルに書かない。
- **送る所**: `OnInitialize` の答えが来たときに、`username` の GET と同じ一括の先頭へ NOTIFY `uniqueid` を足す。殻は一括の最後の往復の答えだけを入れ直すので、相は増えない。先例は `BootDefaultPositions` と、強制終了の通知の列である。
- `KanadeConfig::owned_id` の既定は `None` で、そのときは送らない。kanade のテストの起動の並びは変わらず、`areka-ghost` と `areka-session` の通しのテストだけが 1 件増える。
- 2.x の相手には、今の線の層の決まりで `GET Sentence` として届く。

**ID を記録に出さない守り**

| 出うる所 | 今の動き | 守り |
| ---- | ---- | ---- |
| `shiori_request` の trace（`kanade/actor.rs` の `round_trip_raw`） | Reference を全部書く | `private_event::is_private` に `uniqueid` を足し、`（省略）` にする |
| kanade の設定と実行系の値の `Debug` | — | `OwnedId` の `Debug` が中身を出さない |
| SSTP の要求の中身 | 新しい受け口 | 要求の生のバイト列を記録する行を作らない。`OwnedIdText` の `Debug` は中身を出さない。`Note` は見出しの名前だけを持つ |
| MCP の `get_log` | tracing の記録だけを読む（`session/log_history.rs`） | 上の 2 つで元が無くなる |
| SHIORI の通信の層（`areka-shiori-client`・32bit の補助） | 要求の中身を書く記録は無い。読めない応答の 1 行目は GET の応答だけ | 変えない。テストで固定する |
| panic の知らせ（`app/panic_report.rs`） | 場所・文・積み上げだけを書く | ID を `panic!`・`expect` の文に入れない |

- 決定論のテストで、`uniqueid` を送る起動と `ID` つきの要求を trace まで捕まえ、記録の全文に ID が無いことを確かめる。
- **守れない所**: ゴースト自身が自分の記録や台本に書いた ID、OS が落ちたプロセスの記憶を丸ごと写したファイル。後者に残る値は、SHIORI を次に読み込めば使えなくなる。

### 席の層（areka-session）

`SstpSettings { allow_unspecified_send: bool, always_translate: bool }`（既定は真・偽）を席の entity の部品として置く。値は `MountModel` から写し、席を据えるとき・据え直すとき・descript を読み直したとき（`reload_names`）の 3 か所で書く。値の読みは、前後の空白を除いて `allowunspecifiedsend` は `0` だけを偽、`alwaystranslate` は `1` だけを真とする。`allowcommunicate` は `ghost-communicate` の `MountModel::allow_communicate` と `AllowCommunicate` を使い、無ければ同じ名前・同じ場所に作る。

## 測る事と、違ったときに直す所

**測ることは最初のタスクである。**`tools/sstp-send.ps1` で SSP（2.9.54 以降）と Windows へ送り、結果を `research.md` に書く。Windows か SSP が使えない環境では測らず、「今の答え」で進めて未測と書く。

| 番号 | 測る事 | 今の答え | 違ったときに直す所 |
| ---- | ---- | ---- | ---- |
| M1（Q2） | 名指しの無い要求の宛先（2 体） | 表示中、無ければ最後 | `sstp/target.rs` の `pick_target` の最後の段。要件 5.1 |
| M2（Q4） | `IfGhost` が宛先も決めるか・どれも一致しないときの番号 | 決める・404 | `pick_target` の `IfGhost` の段、`choose_script` の戻り値 |
| M3（Q5） | `Sender: First` の宛先 | 最初に起動したゴースト | `pick_target` の `First` の段 |
| M4（Q7） | `Entry` の値の形・選んだ選択肢の返し方・210 を返す条件 | 使わず記録する・210 を返さない | 形が分かれば要件に戻す。`sstp/request.rs` の `Note::Entry` が入口になる |
| M5（Q8） | 応答の `Script` が翻訳の前か後か・`nobreak` のとき・200 と 204 の分け方 | 後・待つ台本のまま・台本かヘッダが在れば 200 | `kanade/actor_sstp.rs` の `answer` の `Receive` の腕、`app/sstp/speak.rs` の写し |
| M6（Q9） | 応答に出る SHIORI のヘッダの範囲 | `X-SSTP-PassThru-*` だけ | `crates/areka-shiori-client/src/pass_thru.rs` の `PASS_THRU_PREFIXES` と読み手 |
| M7（Q10） | `SecurityLevel` を省いた Socket の要求の SHIORI での値・`remote` の付き方 | `local`・`external` のときだけ | `sstp/request.rs` の `level_of`、`kanade/schedule/sstp_receive.rs` の種類の語 |
| M8（Q13） | MCP の台本を中断したときのイベント | `OnBalloonBreak` | `kanade/schedule/balloon_events.rs` の名前の選び分け |
| M9（Q14） | 印の字の順・送り主に ` (local)` が付くか・`nodescript` と応答の `Marker` | 応答、要求の順・付かない・出さない | 順は `ghost-communicate` の `marker_show`、名前は `app/sstp/speak.rs` の `SstpShow` を作る所 |
| M10（Q16） | Owned で名指しが無いときの宛先 | ID の持ち主 | `pick_target` の持ち主の段 |
| M11（Q16） | `uniqueid` を送る時点・値の形 | `OnInitialize` の直後・32 桁の 16 進 | 時点は `kanade/schedule/boot.rs` の `on_reply`、形は `OwnedId::generate` |
| M12（D8） | HTTP の要求の `uniqueid` の ID が Owned になるか | ならない | 違っても直さない。正典との差として記録する |
| M13（Q20） | `COMMUNICATE` の Reference0 | 送り主のまま。`user` だけそろえる | `sstp/method.rs` の `COMMUNICATE` の読み |
| M14（Q21） | `allowunspecifiedsend,0` での `COMMUNICATE`・`GIVE`・`EXECUTE` | 前の 2 つは断る・`EXECUTE` は断らない | `app/sstp/speak.rs` の 2 の段、`execute.rs` |
| M15（Q24） | 無いプロパティ・空の値・書けない名前・リモートの命令・`GetVersion` の形 | 204・400・400・420・`areka/<版>` | `app/sstp/execute.rs` の写しと `version_text` |
| M16（Q25） | 外の `Origin` を SSP が受けたときに使えないタグ | 403 で拒む | 直さない。受ける設計を起こすときの材料として `research.md` に書く |
| M17（Q27） | `DumpSurface` の範囲の外の番号・相対の道の元・負の座標の絵 | 400・`ghost/master`・原点で切る | `app/sstp/dump.rs` の `check_places` と `base_dir` |
| M18 | 追加データと `GetNames` の終わりの改行の数 | 上の `reply` の決め | `sstp/reply.rs` の `render`、`app/sstp/lists.rs` の `list_reply` |
| M19 | `MoveAsync` が動かすスコープ | 0 | `app/sstp/execute.rs` の `MOVE_SCOPE` |
| M20 | `Content-Type: text/plain; charset=…` を SSP が受けるか・応答の `Content-Type` | 受ける・`charset` を付ける | `mcp/dispatch.rs` の SSTP の腕 |
| M21（Windows） | 読んでいないバイトを残して閉じると、応答が失われるか | 失われうる。読み捨ててから閉じる | `mcp/sstp_conn.rs` の `close_politely` と `LINGER_BYTES`・`LINGER_WAIT` |
| M22（Windows） | 日本語の Windows の `GetACP` の値（UTF-8 の設定を入れた PC も） | 932（入れた PC では 65001） | `sstp/code_page.rs` の `of_code_page` |
| M23（Windows） | hyper へ継ぎ足した流れで、今の MCP の全部のテストが通るか | 通る | `mcp/server.rs` の `accept_loop`。通らなければ、読みと書きをまとめた小さな型を自分で書く |

## 隣の spec との約束

設計が `main` に在る spec の決めに合わせる。どちらの順で着地してもよい。後に着地した方が、右の欄をつなぐ。

| spec | 先に着地していれば | この spec が先なら |
| ---- | ---- | ---- |
| `crate-tangle-interface` | この文書の名前のまま書く | 下の対応表の今の名前で書き、同 spec が移す |
| `balloon-markers` | `SstpAsk::show`・`Waiting::show` に値を入れる。続きの台詞へも写す | `SstpReceive::show` を持たず、印を渡さない（12.5）。同 spec が `SstpAsk` を直すときに、SSTP の分も埋め、続きの台詞へも写す |
| `ghost-communicate` | `AllowCommunicate`・`SpokenKinds::communicate`・`translate_kind`・`Annotated` を使う。`carry_call` の応答も `split_notes` を通ることを確かめる。`marker_show` に、下の「足す文」の SSTP の行をこの spec のコードで足す | `AllowCommunicate` と `communicate` の欄を同じ名前で作る。応答の `Marker` と宛先は読まない |
| `ghost-uuid` | `RunningUuid::uuid` を `GhostFacts::uuid` に、`Identity::uuid_keys` を一覧に使う | `uuid` は `None`・6 つの命令は 501 |
| `ghost-fmo` | 識別 ID を `owner_of` に、組の中身を `GetFMO` に使う | FMO の ID は一致しない・`GetFMO` は 501 |
| `sakura-time-critical` | `on_receive` の 1 の段で `stage` を見る | 1 の段を置かない |
| `overlap-offscreen-events` | `accepts` は取り出し後の形のまま使う | 直す所は無い |
| `file-watch-directives` | `\![execute,filewatch,…]` は `NotOwned` の台本で自動で断られる | 同じ |
| `makoto-dll-host` | 翻訳の口を通るので、直す所は無い。`notranslate` と `alwaystranslate` は口を呼ぶかだけを決める | 同じ |
| `tasktray-ghost-icon`・`tasktray-balloon` | 受け口に合図を 1 つ渡す（`MoveAsync` と同じ形） | 2 つの命令は 501 |
| `property-catalog-lists` | 使わない | 同じ |
| `sakura-embed-directive` | kanade の `request_origin.rs`（`of_event` の腕）・`msg.rs`（`EventId`）・`actor.rs`・`schedule/`、`areka-talk` の `meta.rs`・`origin.rs`、`ghost/runtime.rs` が重なるので、同じウェーブで実装しない。`\![embed]` の後の続きの台詞は、同 spec が元の台詞の送り手とレベルを写し、レベルは返事の `SecurityLevel` で下げるので、`OnSSTPBreak` と影響の記録の呼び名は変わらない。種類の語は、`\![embed]` の続きの開始（同 spec の `on_reply`）で、この spec の控えから写す。印の値も、`balloon-markers` が着地していれば同じに写す。まだなら、後に着地する `balloon-markers` が写す | 送り手とレベルは同じ。種類の語は、後に着地する同 spec が下の「足す文」のとおりに写す。印の値は、`balloon-markers` が着地していれば同 spec が、まだなら後に着地する `balloon-markers` が写す |

**今の名前との対応**

| 着地の後 | 今 |
| ---- | ---- |
| `areka_interface::seat_ghost`・`seat_kanade` | `World` の `GhostSeats` から取る `GhostSession` の `runtime()`・`kanade()`・`names()`・`ghost_dir()` |
| `areka_interface` の `ReloadInFlight`・`SwitchInFlight`・`BootContext`・`GhostSeatCurrent` | `areka_session` の `reload`・`ghost_switch`・`boot_config`・`ghost_session` の同じ名前 |
| `areka_interface::swap_board::withholds_events` | `areka_session::ghost_swap::withhold_event` |
| `SeatedSession` の受け口の束（`MoveAsync` の送り口） | `GhostSession::sink_sources()` |
| 本体が自分で系を登録する | `main.rs` の `register_body_after_input` に 1 行 |

### ほかの spec の文書へ足す文

この spec はほかの spec の文書に触らない。次の文は、後の棚卸で書く。

**`ghost-fmo`**（brief の申し送り）

> - `sstp-receive` の `EXECUTE` の `GetFMO` は、着地するまで 501 を返す。後に着地した方がつなぐ。本 spec が後なら、`FmoBody` の 1 組の書き手から areka の組だけを作る関数を公開し、`crates/areka-sstp/src/execute.rs` の `Command` と `crates/areka/src/sstp/execute.rs` の `match` に足す。レベルが `external` の要求には、`path`・`ghostpath` を除き、窓の番号を 0 にして答える。
> - 識別 ID `areka_fmo_head_…` は、Socket の SSTP の `ID` に書かれたときだけ Owned とみなす。HTTP ではみなさない。本 spec が後なら、席の今の識別 ID を返す関数を公開し、`crates/areka/src/sstp/owned.rs` の `owner_of` に足す。
> - 本 spec の `fmo_rows_written` が識別 ID を記録に書くことは変えなくてよい。同じ PC のどのアプリも FMO から読める値だからである。

**`tasktray-ghost-icon`**（brief の申し送り）

> - `sstp-receive` の `EXECUTE` の `SetTrayIcon` は、着地するまで 501 を返す。後に着地した方がつなぐ。引数は `\![set,tasktrayicon]` と同じで、`TrayIconCueSink` に合図を 1 つ渡して実行する。`parse_tray_icon` が `TagRefusal` を返す引数は 400 とし、レベルが `external` の要求は 420 とする。そのために `parse_tray_icon` を `pub(crate)` にする。

**`tasktray-balloon`**（brief の申し送り）

> - `sstp-receive` の `EXECUTE` の `SetTrayBalloon` は、着地するまで 501 を返す。後に着地した方がつなぐ。引数は `\![set,trayballoon]` と同じで、`TrayBalloonCueSink` に合図を 1 つ渡して実行する。本文が無ければ 400、レベルが `external` なら 420 とする。
> - 送り手の種類に `TalkSender::Sstp(送り主)` が増える。`tray_balloon_requested` の `origin` は `sstp`、`sender` は送り主の名前とする。

**`direct-sstp`**（brief の Upstream と申し送り）

> - `COMMUNICATE` の受け取りの持ち主は `sstp-receive` に決まった。Upstream の「まだ居ない」を消す。
> - 要求の読みと応答は `areka-sstp` の `parse`・`render`、宛先からの処理は `crates/areka/src/sstp/` の入口を使う。`areka_sstp::Via` に Direct SSTP の種類を足し、レベルと Owned の決めを 1 行ずつ足す。
> - Owned とみなすのは今は Socket だけである。Direct SSTP でも `uniqueid` の ID を認めるかは、本 spec で決める。認めるときは、UI スレッドが SHIORI を待つ間の扱いも決める。
> - SHIORI が返事を作る途中に自分のゴーストへ `SEND` すると、`sstp-receive` は 10 秒後に 408 を返し、台本は後で再生する。Direct SSTP は UI スレッドで受けるので、待たずに答える決まりが別に要る。
> - 送り手の種類は `TalkSender::Sstp` を使う。

**`ghost-communicate`**（design の `MarkerShow` の表の後）

> - **SSTP の頼み（`SstpAsk` が `TalkSender::Sstp`）の応答は、上の表の「ほか」の行を使わない。**`ask.show` を元にし、応答に `Marker` が在れば `marker` だけを替える。`sender` と `visible` は替えない。`visible` が偽なら `marker` も替えない（`Option: nodescript` の台詞では、印も字も出さない）。待つ列へ入れる腕（`on_notify_reply`）でも同じにする。
> - `SpokenKinds` の並びは `break`・`communicate`・`sstp-send`・`owned`・`remote`・`notranslate` とする。`translate_kind` は、`EventId::PassThru` の出どころの `SenderType` に `communicate` が在るときも `communicate` を返し、`owned`・`remote` を後ろに足す。
> - SSTP の `OnCommunicate` の `Surface` は、`CommunicateHead` でなく `PassThru::with_surface` が運ぶ。

**`balloon-markers`**（design の「KanadeSstpAsk」の節）

> - 続きの台詞は、元の台詞と同じ 1 本として扱う。選択肢の `script:` の続きと `\![embed]` の続きへ、元の台詞の印の値を写す。写さないと、台詞の途中で「from 送り主」が消える。
> - `sstp-receive` が先に着地していれば、`ShownTalk` の種類の語の控えの隣に `Option<SstpShow>` を足し、`talk_origin::of_shown` から写す。`sakura-embed-directive` も先に着地していれば、同 spec の `on_reply` でも写す。

**`sakura-embed-directive`**（design の「`on_reply` の扱い」の、続きの開始に付ける物の行）

> - 続きの開始の `meta.kinds` へ、`ShownTalk` に控えた種類の語（`sstp-send`・`owned`・`remote`・`communicate`）を写す。`notranslate` は写さない。返事の `SecurityLevel` でレベルが下がっても、語は変えない。許す・断るの判断には、語でなくレベルと `ScriptOrigin` を使う。
> - `balloon-markers` が着地していれば、`ShownTalk` に控えた印の値を続きの `meta.sstp` へ写す。
> - どちらも、本 spec と相手のうち、後に着地する側が写す。

**`sakura-time-critical`**（design の「409 の返事」の行）

> - 区間の 409 は、`sstp-receive` の `kanade/schedule/sstp_receive.rs` の `on_receive` が `stage(state) == Stage::Inside` を見て返す。本 spec が後なら、その 1 つの判定を足す。`Starting` では断らない。Owned の要求と `nobreak` の要求も断らない。

## 記録と文書

| 文書 | 書くこと | 段 |
| ---- | ---- | ---- |
| `doc/compat-architecture.md` | 下の一覧 | 1〜3 |
| `doc/impact-tiers.md` の「出どころの呼び名」 | `sstp:<送り主>`＝SSTP で届いた台本と、SSTP のイベントへの応答の台本 | 1 |
| `book/src/options.md`・`claude-desktop.md`・`privacy.md`・`dist/README.txt` | `--sstp-listen` の番号で SSTP も受けること。この PC の中だけであること。**手元の開発用サーバーのページなど、この PC の中から配ったページも SSTP over HTTP で台本を送れ、インストールのタグまで動くこと**（段 3） | 1・3 |
| 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml`・`assets.toml` | 要件 18.6 の行。`OnSSTPBlacklisting` は送らない理由を `note` に書く | 1〜3 |
| `.kiro/steering/structure.md`・`tech.md` | クレート `areka-sstp`、`areka-mcp` の依存（「`areka-actor` だけの葉」を直す。`areka-mcp-bridge` も間接に引く）、tokio の `io-util` | 1 |
| `THIRD-PARTY-NOTICES.md`・`Cargo.lock` | ワークスペースのクレートの一覧が替わるので作り直す | 1 |

**`doc/compat-architecture.md` に書く項目**

1. **`Entry` を使わず、210 を返さない**（正典と違う）。値の形と、選んだ選択肢を応答のどこに書くかが、正典にも SSP のヘルプにも無い。資料か SSP の測りが得られたら見直す。
2. **この PC の中でない `Origin` の HTTP の要求を 403 で拒む**（正典と違う）。正典はリモートとして受けて「強い制約」をかけるが、制約の中身を書いていない。今の areka が出どころで止めるタグは `\![enter,nouserbreakmode]` だけなので、受けると、開いた Web ページが台本からインストールや設定の書き込みを起こせる。
3. HTTP の要求は、`Origin` がこの PC の中でも、どの ID でも Owned にしない。SSP と違っていても直さない。
4. `external` の台本で止めるタグは今の制限だけである。
5. `SecurityLevel` を省いた Socket の要求は `local`、`remote` は `external` のときだけ。
6. 名指しの無い宛先・`IfGhost`・`Sender: First`・Owned の宛先。同じ名前のゴーストの選び方。
7. 起動していないゴーストを起動しない（SSP の既定と違う）。
8. 隠れたゴーストの 409、読み直しと切り替えの途中の 503。
9. 応答の `Script`・200 と 204・返すヘッダの範囲・表せない字の `?`・追加データの終わり・ゼロ終端を付けないこと。
10. 上限の数（4 MiB・30 秒・10 秒・5 秒・16 本・`Reference` 1023）と、切る前の読み捨て。
11. 見出しが 2 つ在るときの選び方。`Charset` の無い要求の読み方。
12. `Option: notify` で実行するタグの一覧と、しないタグ。`\![raise]` にゴーストが返した台本は、今の台詞を替えうること。
13. `OnSSTPBreak` を SSTP の受け口の台詞だけに送ること。`OnSSTPBlacklisting` を送らないこと。
14. `EXECUTE` の 501・420・0 件の一覧と理由、`GetVersion` の形、`MoveAsync` のスコープ、`DumpSurface` の範囲と負の座標。
15. `uniqueid` の時点と形。SHIORI の返事の途中の `SEND` が 408 になること。408 を返した後でも、届いた台本は再生し、`Option: notify` のタグも実行すること。
16. 種類の語の表。続きの台詞が、元の台詞の種類の語と印を引き継ぐこと。今の行「要求の `SecurityOrigin` の値」と「`OnTranslate` の Reference1」「SSTP との関係」も直す。
17. `INSTALL` は 501。

## Error Handling

- どの失敗も応答の番号と `sstp_answered` の理由で表し、`panic!` しない。要求の読みは、どのバイト列でも値か断りを返す。
- UI スレッドの処理が panic した場合の扱いは、今の MCP の道具と同じである。
- kanade の故障（SHIORI の通信の失敗）は、今の終了の道へ進む。この spec はゴーストを終わらせる新しい道を作らない。

| 出来事 | 応答 | 記録 |
| ---- | ---- | ---- |
| 読めない要求・無い宛先・設定の断り | 400 番台・501・505 | `sstp_answered` の `reason` |
| 相手が要求の途中で切った | 無し | `sstp_peer_closed` |
| 10 秒で答えない | 408 | `sstp_answered`（`reason=no_reply`） |
| アプリの終了の途中 | 503 | `sstp_answered`（`reason=shutting_down`） |
| `SetTimeShift` | 420 | エラーログの警告 |
| `DumpSurface` の範囲の外 | 400 | エラーログ |

## Testing Strategy

テストの名前とコードのコメントに、spec の名前と要件の番号を書かない。どのテストも `127.0.0.1` の空いた番号だけを使い、待ち時間の定数はテストから短く渡す。

### Unit Tests（`areka-sstp`・Windows が要らない）

1. **要求の読み**: 全角の空白だけのイベント名・制御文字や頭の重なりを持つ運ぶヘッダ・値の中の単独の CR も読みの段で断るか捨てる。同じ中身の UTF-8 と Shift_JIS が同じ値になる。`Charset` が 1 行目でも最後でも同じ。無い `Charset` は渡した文字コードで読む。壊れたバイト・知らない名前・UTF-16 は 400（2.1〜2.6、2.9）。
2. **誤りの順**: 版・メソッド・必須のヘッダの誤りを組み合わせ、最初の番号だけが返る（2.12）。
3. **壊れた入力**: 見本の要求を 1 バイトずつ切った物と、1 バイトずつ替えた物の全部で、panic せずに値か断りを返す（10.7）。
4. **`COMMUNICATE` と `GIVE`**: イベントの名前と Reference の全部（13.1〜13.4、14.1〜14.3）。`Option` の各語と知らない語（8.1、13.9）。
5. **宛先と台本**: 2 体と 3 体で、評価の順・404・同じ名前・表示中・途中の席・持ち主。`IfGhost` の 1 名・2 名・3 つの特別な名前・`allow_default` の真偽（5.1〜5.9、5.11、5.12、6.1〜6.6）。
6. **レベル**: 「出どころと Owned」の表の全部の行（9.2、16.5）。
7. **応答**: 台本だけ・ヘッダ・追加データ・保つ・保たない・表せない字・値の中の CR と LF（3.1、3.2、3.6、3.7、4.8）。
8. **命令の表**: 正典の 33 個と無い名前の答え・リモート不可の印（15.1、15.7〜15.9）。
9. **秘密**: `ID` を持つ `Request` の `Debug` に値が出ない（17.7）。

### Integration Tests

1. **受け口**（`mcp/sstp_conn_tests.rs`）: 同じ番号で SSTP と MCP に答える。1 バイトずつ届く要求。`SEND` でも `POST` でもない行が今までどおり HTTP になる。上限・時間切れ・保つ 2 つの要求・17 本目・間の NUL と空行。途中で止まった接続が在っても MCP が答える（1.1、1.2、1.5、2.7、2.8、2.13、4.1〜4.7）。
2. **橋**: 時間切れは 408、手放しは 503。MCP の今のテストが 1 つも変わらない（10.6、18.2）。
3. **運行表と殻**（`kanade/schedule/sstp_receive_tests.rs`・`actor_sstp_receive_tests.rs`）: 台本・イベント・切り替えの 3 つで、始めた台本・翻訳・出どころ・種類の語・応答の台本。`nobreak` の列。`external` の応答。`strict`。運ぶヘッダの往復。普段でない相の `NotAccepted`（起動の途中の `nobreak`＋`\![parallel]` を含む）。値の検査に落ちる依頼を直に渡しても、ゴーストが続き `Invalid` が返る。MCP の台本の後の SSTP の応答に、前の台本が混ざらない（3.3、3.4、7.2〜7.9、8.2〜8.4、9.1〜9.8、10.3）。
4. **中断と続き**: SSTP・MCP・ゴーストの台詞の 3 つで名前が分かれ、置き換えと閉じでは送らない（11.1〜11.6）。選択肢の `script:` の続きが、種類の語と、在れば印の値を引き継ぐ。MCP の `sakurascript` の続きの知らせは、今と同じ `sstp-send,owned` である（9.4、18.2）。
5. **post と MCP**: 今のテストの期待値を変えずに通る（18.2、18.3）。
6. **UI の入口**（`app/sstp/*_tests.rs`・偽の kanade）: 420・409・503・500 と、2 体の宛先。`Option: notify` の 6 つのタグと、しないタグ。408 の後に受け付けられたときもタグが動く。`SstpShow` の値（5.10、8.5、8.6、10.2、12.1〜12.5）。
7. **`EXECUTE`**: 「在る」の命令の中身。書けない名前・空の値・読み取り専用。`DumpSurface` の `prefix` に `..\`・絶対の道・`:` を入れても 1 枚も書かれない（15.2〜15.13）。
8. **Owned**: 起動と読み直しで値が替わり `uniqueid` が 1 度ずつ届く。Socket の一致・不一致。**HTTP で正しい ID を送っても Owned にならない。`Origin` がこの PC の中で `SecurityLevel: local` の要求でも同じ。**乱数を取れないときは送らず、どの ID も一致しない。trace までの記録に値が無い（17.1〜17.7）。
9. **HTTP**: 403・405・415・411・200 の中の 413、許可の見出し。403 が MCP のパスと同じ値になる（16.1〜16.8）。

### 直す前の動きを赤にするテスト

検証で見つけた 4 つの穴は、直す前の作り方ならば赤になるテストを先に書き、赤を見てから直す。

| 穴 | 赤になる見え方 |
| ---- | ---- |
| 値の検査を通さずに送る | 全角の空白だけのイベント名・Reference の単独の CR を kanade へ直に渡すと、ゴーストが終わる。運ぶ名前の制御文字と頭の重なりは `PassThru::new` が断るので、読みの段のテストで赤を見る |
| 前の結果が残る | MCP の台本の後、台本を返さないイベントの SSTP の応答に、前の台本が載る |
| 起動の途中の `nobreak`＋`\![parallel]` | 503 でなく 204 が返る |
| 408 の後の `Option: notify` | イベントは届き、タグが動かない |

### 実機の確かめ（Windows・段ごと）

`tools/sstp-send.ps1` で、その段のメソッドを 1 体と 2 体の起動で送る。台詞・応答・同じ番号の MCP の答え・中断したときの `OnSSTPBreak`・4 MiB を超える要求の 413（M21）を見る（18.5）。

## Security Considerations

- 待ち受けは 127.0.0.1 だけである。同じ PC のアプリは、もともと `SecurityLevel: local` を名乗れる。Owned で増える力は、`sstp.allow*` と `\t` の区間を越えることと、外部扱いの台本で止めているタグ（今は `\![enter,nouserbreakmode]` の 1 つ）である。
- Web ページからの要求は、`Origin` の検査（403）、HTTP では Owned にしないこと、`SecurityLevel: local` が要ることの 3 つで狭める。**この PC の中の `Origin`（手元の開発用のサーバーなど）から配ったページは、今の `external` の台本と同じだけのことができる。**インストールのタグも含む（要件 16.5 の決め）。
- 要求の値は、kanade へ渡す前に行を切る字を調べ、応答に書く前にも取り除く。
- `DumpSurface` は、最後のファイルの道で範囲を調べる。

## 仮定

確かめられずに置いた仮定で、違っていても設計の形は変わらない物を並べる。

1. 描画の層の `compose_alone` は、1 フレームに 1 枚なら操作を妨げない。大きなシェルの時間は測っていない。
2. シェルの `surfaces*.txt` に書かれた番号を集める関数は、`areka-parsers` の今の読み手から作れる。今の公開の関数だけで足りるかは確かめていない。
3. `GetACP` の束縛を `areka.txt` から作れる（`areka-shiori-client.txt` には在る）。

## 話し合いで決めた点

2026-12-30 の設計の話し合いで、どれも下の答えに決めた。要件の直しは済んでいる。

1. **HTTP の要求を Owned にするか。**
   - 問題: 要件 17.2 は届き方を分けずに「一致したら Owned」と書いていた。17.3 が HTTP を外すのは FMO の識別 ID だけだった。
   - 答え: HTTP では、どの ID でも Owned にしない（D8）。
   - 要件の直し: 17.2 を「When Socket で届いた要求の `ID` が、起動中のゴーストに最後に知らせた ID と一致した, the areka shall その要求を Owned の要求とする。HTTP で届いた要求では、どの ID も一致とみなさない【Q16】。」に替える。17.6 の頭を「If `ID` がどのゴーストの ID とも一致しないか、`ID` を持つ要求が HTTP で届いた, then」に替える。17.3 の最後の文は 17.2 と重なるので消す。Q16 の答えの「`ID` と一致すれば Owned とする」に「（Socket だけ）」を足す。
2. **`Option: notify` の `\![raise]` の返事。**
   - 問題: 要件 8.6 は「今の台詞を替えずに実行する」とだけ書いていたが、`\![raise]` は GET なので、ゴーストが台本を返すと今の台詞が替わる。
   - 答え: 替わる。タグの実行では替えず、返事の台本は台本の `\![raise]` と同じに扱う。正典の `ValueNotify` も `\![raise]` を許している。
   - 要件の直し: 8.6 に「`\![raise]` への応答の台本は、台本の `\![raise]` への応答と同じに扱い、今の台詞を替えてよい。」を足す。
3. **`DumpSurface` の負の座標。**
   - 問題: 正典は、`ゼロ位置切り出し` を省くと負の座標の部分も出す。areka の合成は初めから切る。
   - 答え: 切ったまま出し、正典との差として記録する。直すには合成の層の外形の決まりを変える必要が在る。
4. **段ごとに PR を分けるか。**
   - 問題: 進め方の決まりは「1 つの spec に 1 つの PR」である。段で着地させるなら、3 本に分けることになる。
   - 答え: 1 本にする。`main` へ入る道は spec を閉じる手順だけで、段だけを入れる手順が無い。段 1 を早く使いたくなったら、その手順を先に決める。
5. **`external` の `EXECUTE` の読みの命令。**
   - 問題: `GetProperty` と一覧は、正典がリモート不可としていないので、`Origin` の無い HTTP の要求にも答える。入っているゴーストの名前などが、`Origin` を付けない手元の道具に渡る。
   - 答え: 正典どおりに答える。Web ページは `Origin` の検査で断られるので、渡る相手はこの PC の中だけである。
