# Design Document: file-watch-directives

## Overview

**Purpose**: 台本の `\![execute,filewatch,パス,…]` で指定したファイルかフォルダの変化を OS から受け取り、正典の名前と Reference でゴーストの SHIORI へ GET で送る。始められないとき・続けられないときは、理由を付けた失敗のイベントを送る。

**Users**: ほかのアプリが書くファイルに反応したいゴーストの作者と、「悪役令嬢クローディア」の利用者が使う。

**Impact**: OS の変化の知らせを受ける部品を、新しい crate `areka-file-watch` に作る。台本のタグを拾う受け口、席との結び、kanade のイベントの種類は、`other-ghost-talk` と `sakura-raise-directive` の形に 1 つずつ足す。見張りを使わないゴーストの動きは変えない。

SSP と Windows で測る値は、どれもまだ確かめていない。この設計は仮の答えで組み、外れたときに直す所を「仮の答えと直す所」に書く。この文書を書いた環境（Linux）では、ビルドもテストも実行していない。

### Goals

- 時刻・種類・置き場の数・置き換えの決まりを、OS も実際の時間も使わずにテストできる 1 つの型に集める。
- 重ね合わせの入出力を 1 ファイルに収め、バッファの寿命を型の状態で守る。
- ゴーストを降ろすときとフォルダを入れ替えるときに、見張りの取っ手を先に閉じる。待ちには必ず上限を置く。
- 測った結果でネットワーク更新の後の扱い（要件 7.11）が変わっても、決める関数 1 つと始め直しの腕だけを直せば済む。

### Non-Goals

- 見張ったファイルの中身を読むこと、フォルダの中のどのファイルが変わったかを知らせること。
- OS が知らせてこない場所を一定の間隔で調べること。
- 見張っているフォルダより上のフォルダの名前の変更と、「安全な取り外し」への対応。
- `\![execute,schedule-add]` など、同じ版で増えたほかのタグ。

## Boundary Commitments

### This Spec Owns

- 見張りの表・まとめの判定・置き場の数え・OS の取っ手とバッファ（`crates/areka-file-watch/`）。
- `\![execute,filewatch]` と `\![cancel,filewatch]` の引数の読みと、外部扱いの台本を断る所（`file_watch_cue.rs`）。
- 席ごとの線・見張りの持ち主の番号・返事の待ち・降ろす理由から「解く／引き継ぐ」を決める関数（`areka-session` の `file_watch/`）。
- 変化のイベントと失敗のイベントを送る判断・空の返事・失敗の返事を後へ回す所（`areka-kanade` の `schedule/file_watch.rs`）。
- 制限の表の `\![execute,filewatch,…]` の行の旗、担当の表の 2 行。
- フォルダを入れ替える直前の呼ばれ口（`areka_nar::InstallRoots::before_replace`）。

### Out of Boundary

- 台本の出どころの判定と、制限の表の行数（5 行のまま）。
- 送れない状態の決まり（`drop_reason`）、交代モードの決まり（`withhold_event`）、待ちの列（`WaitQueue`）。呼ぶだけで変えない。
- `schedule/events.rs` と `steady.rs`。1 行も触らない。
- master フォルダの選び方（`master-folder-resolve`）、影響の段による扱い（`script-impact-tiers`）、`check_script` の引数の診断（`check-script-arg-checks`）、目録に項目を足すこと（`ukadoc-catalog-refresh`）。

### Allowed Dependencies

- 依存の向き: `areka-file-watch` ← `areka-session` ← `areka`。`areka-runtime`・`areka-kanade` は `areka-file-watch` を知らない。
- `areka-file-watch` が引くのは `areka-actor`・`dola`・`tracing`・`windows-core` だけにする。席・`World`・kanade・ゴーストを知らない。
- `areka` は `areka-session` が出す `FileWatchCloser` だけを使い、`areka-file-watch` を直に引かない。
- 新しい外部クレートは足さない。`Cargo.lock` と `THIRD-PARTY-NOTICES.md` には、ワークスペースの crate の行が 1 つ増えるので、実装のウェーブでは依存を足す spec と並べない。

### Revalidation Triggers

- `EventId`・`Waiting`・`FirstReply` の欄、または `reply_source`・`replied_source` の控え方が変わったとき。
- `take_down`・`rebuild_runtime_in_place`・`unseat`・`take_seats_for_exit` のほかに、実行系を降ろす道が増えたとき。
- フォルダごと名前を変えて入れ替える処理が、`areka_nar` の外に増えたとき。
- `runtime_sinks` の並びか、席を据えるときの結び方（`bind_pending_switch_lines`）が変わったとき。
- `master-folder-resolve` が着地したとき（基準のフォルダを引く 1 行を替える）。

## Architecture

### 今の作りで守ること

行はどれも今の作業木（`0b24edf`）で確かめた。

| 今ある物 | 場所 | 使い方 |
|---|---|---|
| 席ごとの線（起動で預け、席を据えるときに項目を作り直す） | `areka-session/src/other_ghost_line.rs:30-52`・`switch_seat.rs:45-54` | 同じ形で `file_watch/line.rs` を作る |
| kanade は 1 通を往復まで処理してから次を読む | `areka-kanade/src/actor.rs:138`（`run_inbox`） | 変化 → 失敗の順に送れば、その順で SHIORI へ届く |
| 送らない場面の判定 | `schedule/change.rs:108-118`（`drop_reason`） | そのまま呼ぶ。起動の手順は `Boot` 1 通の処理の中で終わるので、挨拶の間の知らせは `Steady` で送られる |
| 待ちの列は、話していなければその場で先頭を始める | `schedule/post_settle.rs:64`（`start_queued`）・`wait_queue.rs:66`（`start_next`） | 失敗の返事は、話の有無を問わず列へ入れる |
| 返信端は、送っても落としても次の刻みを起こす | `areka-actor/src/reply.rs`（`Drop`）・`areka/src/tick_gate_config.rs:60-62` | 返事が済んだことを UI が次の刻みで知る |
| 実行系を降ろす道は 4 本 | `ghost_switch_boot.rs:304`・`ghost_session_runtime.rs:78`・`ghost_seats.rs:257`（`unseat`）・`ghost_seats_shutdown.rs:63` | 4 本とも見張りを解く |
| 上書きインストールの書き込みは 1 本の関数を通る | `areka/src/install/destination.rs:274`（`install_into`） | 入れ替えの直前に見張りを閉じる口をここへ渡す |

research.md の 2.4 から 1 点直す。`other_ghost::wait_reply`（`schedule/other_ghost.rs:91-120`）は、列へ入れる台本の出どころを `ScriptOrigin::GHOST` に固定している。`notauthorized` の返事に使うと外部扱いが消え、要件 6.4 を満たさない。`file_watch.rs` は、元のイベントの出どころを応答のレベルで下げた値を自分で組んで列へ入れる。

### 部品と境界

```mermaid
graph LR
    Script[Talk thread sink]
    Line[Session line]
    Desk[Session desk]
    Watch[Watch thread]
    Book[Watch book]
    Opener[Helper threads]
    Kanade[kanade]
    Install[Install thread]
    Script -->|cue| Line
    Line -->|start cancel acked| Desk
    Desk -->|command| Watch
    Watch --> Book
    Watch -->|open and inspect jobs| Opener
    Opener -->|directory handle and findings| Watch
    Watch -->|notice| Line
    Line -->|event with done| Kanade
    Install -->|begin replace| Watch
```

### 決めたこと

| # | 決めること | 決め | 採らなかった案と理由 |
|---|---|---|---|
| D1 | OS の部品 | `ReadDirectoryChangesExW` を自前の束縛で呼ぶ。記録に属性が付くので、名前がフォルダかを後から調べずに済む。使えない置き場でだけ `ReadDirectoryChangesW` に替える | `notify` クレート: 63 の数え方・失敗の理由・閉じ終わりを待つ所を外の部品に預けることになり、依存とライセンスの行が増える。`FindFirstChangeNotificationW`: 変わった物の名前が分からず、要件 2.7 を満たせない |
| D2 | 置き場 | 新しい crate `areka-file-watch` | `areka-session` の中: テストの組み立てが重く（GPU の足場を引く）、`unsafe` が席の管理に混ざる |
| D3 | スレッド | 見張りのスレッド `file-watch` が 1 本。取っ手・合図・表を持ち、遠い置き場の調べをしない。開くこと・在るかの調べ・ネットワークの場所の調べは、手伝いのスレッド `file-watch-helper` がする。1 本が 1 つの仕事をして終わり、同時に 8 本まで | 見張りのスレッドだけ: 届かないネットワークの場所が 1 つあると、全部の見張りの知らせと取っ手を閉じることが止まる。手伝いを 1 本に固定: その 1 本が詰まると、ほかの見張りの始まりと調べが止まる。置き場ごとに 1 本: 最大 63 本が残る |
| D4 | スレッドの寿命 | 見張りのスレッドは、最初の見張りで起こし、アプリの終わりまで残す。手伝いのスレッドは仕事が済めば終わる。見張りが無い間は時間切れの無い待ちで眠る | 最後の見張りで止める: 止まりかけと新しい見張りの順を守る仕掛けが要るのに、減るのは眠っているスレッドだけである |
| D5 | 見張りの持ち主 | 実行系を据えるたびに振る番号 `WatchOwner` | 席の番号: 降ろす前に線へ入った知らせが、起こし直したゴーストに届きうる |
| D6 | 知らせの道 | 見張りのスレッド → UI のスレッド → kanade | 直に kanade へ送る: 交代モードの判定と席の付け替えが UI の側にある。遅れは 1 刻みで済む |
| D7 | 待ち方 | `WaitForMultipleObjects`（起こす合図 1 個 ＋ 置き場 63 個 ＝ 上限の 64 個） | 完了ポート: 63 か所までなら要らない |
| D8 | 名前の変更と移動 | 知らせが来るたびに `GetFinalPathNameByHandleW` で取っ手の今のパスを見る（要件 5.12） | 親のフォルダも見張る: 取っ手が 2 倍になり、D7 と 63 の数え方が崩れる |
| D9 | kanade の置き方 | `EventId::FileWatch` を 1 つ足し、判断は新しいファイルに置く。`actor.rs` から送出の檻を別のファイルへ移す | `RaiseEvent` を使う: 許す名前の表に無い名前を送れず、安全度も運べない |

### 先に `main` に入った設計に従う所

| 設計 | 従うこと |
|---|---|
| `timer-raise-directives` | 実行系を降ろす理由の型 `Restart`（6 つの値）と `Restart::of`、`take_down` が理由を引数で受ける形を決めている。本 spec は同じ型と同じ引数を使い、2 つ目の理由を作らない。先に着地した側がこの型を置く。見張りを解くのは実行系を止める前、予約の片付けは止めた後なので、呼ぶ所は重ならない。受け口の数は、着地の順に数え直す |
| `network-update-canon-order` | 更新の読み直しも読み直しの窓口を通り、`carries_shell_state` が真になる。このため理由は、`boot_event` を先に見て更新かどうかを決める |
| `audit-app-leftovers` | `take_down` と `rebuild_runtime_in_place` の「止めて測る」手順を 1 つの部品にまとめる。見張りを解く呼び出しは、その部品の前に置く |
| `script-impact-tiers` | 始めるタグの段は「高」、解くタグの段は「低」で、段の表に 2 つのタグの行が在る（着地済み）。台本は止めずに実行する。`FileWatchCueSink` は `begin_talk` で出どころの控えを作り、始める頼み（`Start`）を線へ送れた後に、影響の記録 `record_command` を 1 件残す。`notauthorized` と `invalid` で断ったとき・線へ送れなかったとき・解くタグでは残さない |
| `mcp-shiori-query` | `EventId::PassThru` の腕を送出の檻に足し、`actor.rs` の 25 行を `actor_sstp.rs` へ移す。先に着地していれば、檻と一緒にその腕も `actor_egress.rs` へ移す |
| `key-press-event`・`tasktray-balloon` | 許す名前の表は `events_allowed.rs` へ移る。本 spec の名前は表を通らないので、行を足さない |
| `shiori-capability-notify` | `EventId` に種類を足したら、`host_complete_tests.rs` の全種類の `match` に腕を 1 つ足す（先に着地していれば） |
| `sakura-time-critical` | `\t` の区間で止めるのはマウスのイベントだけなので、見張りのイベントに判定を足さない |
| `backlog-canon-store`・`tasktray-ghost-icon`・`tasktray-balloon` | 担当を足すときは `probe_for` と `runtime_sink_of` の `match` にも腕を足す。受け口の数を書いたテストは、着地の順に合わせて数を直す |
| `master-folder-resolve` | 着地した後は `GhostSession::home().master()` を基準にする。着地の前は `<ゴースト>\ghost\master` を使う |
| `sakura-time-critical`・`ondestroy-on-exit`・`currentghost-property-others`・`shell-tooltip`・`makoto-dll-host` | 合わせて 10 行ほどを `actor.rs`（988 行）に足す予定である。本 spec は送出の檻を移して約 100 行を空ける |
| `check-script-arg-checks` | `filewatch` の引数は診ない。`doc/ssp-mcp/areka-tools.md` の「診ていないもの」の行は、後から着地する側が足す |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| OS の知らせ | `ReadDirectoryChangesExW`（使えない置き場は `ReadDirectoryChangesW`）・`CancelIoEx`・`GetOverlappedResult`・`WaitForMultipleObjects` | 変化を受ける | 指示書 `crates/tool-bindings/src/areka-file-watch.txt` から束縛を作る |
| 時刻 | `dola::now()`・`TimePoint`・`TimeSpan` | 待ち時間の判定 | `tech.md` の時計の決まりに従う |
| スレッドと返信 | `areka_actor::{spawn_actor, reply_channel}` | 見張りと手伝いのスレッド・閉じ終わりの返事 | 役割名は `areka/src/thread_roles.rs` が名前から付ける |
| UI を起こす線 | `wintf::ecs::world::waking_channel` | 知らせを UI へ渡す | `areka-session` が閉包にして crate へ渡す |

## File Structure Plan

### Directory Structure

```
crates/areka-file-watch/
├── Cargo.toml                  # publish = false・機能 test-support
└── src/
    ├── lib.rs                  # 公開の型の宣言と再公開
    ├── path_key.rs             # 絶対パスの整え・同じ場所の鍵・使えない文字列の判定（入出力なし）
    ├── batch.rs                # まとめの時刻と種類の判定（純粋）
    ├── book.rs                 # 見張りの表: 入力 → 行動の列（純粋・63 の数え・置き換え・解除）
    ├── book_events.rs          # 表のうち、変化・消失・返事の済みを受ける腕（純粋）
    ├── records.rs              # 記録の列（属性つきの形と、属性なしの形）の読み（範囲を確かめる・安全な関数）
    ├── dir_io.rs               # 1 か所の取っ手とバッファの寿命（unsafe）
    ├── wait.rs                 # 起こす合図と、合図をまとめて待つこと（unsafe はここと dir_io.rs だけ）
    ├── helper.rs               # 手伝いのスレッド: 種類の判定・開くこと・在るかの調べ・遠い置き場の調べ
    ├── service.rs              # 見張りのスレッドの殻: 待つ → 表へ入れる → 行動を実行する
    ├── handle.rs               # 外から頼む口 WatchHandle・ReplaceGuard
    ├── bindings.rs             # 生成物
    └── *_tests.rs              # path_key・batch・book・book_events・records・dir_io・helper・service の兄弟テスト
crates/tool-bindings/src/areka-file-watch.txt        # 束縛の指示書
crates/areka-runtime/src/file_watch_cue.rs           # 台本の受け口（引数の読み・外部扱いを断る）
crates/areka-runtime/src/file_watch_cue_tests.rs
crates/areka-session/src/file_watch/
├── mod.rs                      # 登録・再公開
├── desk.rs                     # 見張りのスレッドの持ち主・始める／解く／閉じる頼み・FileWatchCloser
├── line.rs                     # 席ごとの線と項目・知らせを kanade へ送る・返事の待ち
├── fate.rs                     # 降ろす理由と、解くか引き継ぐかを決める関数
└── {desk,line,fate}_tests.rs
crates/areka-kanade/src/
├── file_watch.rs               # 境界の型 FileWatchEvent・FileWatchId・FileWatchKind
├── actor_egress.rs             # 送出の檻（actor.rs から移す。動きは変えない）
├── schedule/file_watch.rs      # 送る判断・空の返事・失敗の返事を列へ入れる
└── schedule/file_watch_tests.rs
crates/areka-ghost/tests/ghost/file_watch_event_test.rs   # 本物の kanade へイベントを送り、返事の再生までを見る
crates/areka/src/session_tests/file_watch_session_tests.rs # タグから返事の再生まで・起こし直し
```

どのファイルも 600 行以内に収める見込みである。テストで使うフォルダは `temp-path-kit` で `target\test-roots\` の下に作る。

### Modified Files

| ファイル | 今の行数 → 見込み | 変えること |
|---|---|---|
| `crates/areka-kanade/src/actor.rs` | 988 → 約 900 | `refuse_unless_allowed`・`clean_references`（759〜860 行）を `actor_egress.rs` へ移す。`KanadeMsg::FileWatch` の腕・名札の腕・処理の後に返信端を落とす 1 行を足す |
| `crates/areka-kanade/src/msg.rs`・`lib.rs` | 740・127 → 各 +5 前後 | `KanadeMsg::FileWatch`・`EventId::FileWatch`・`as_str` の腕・module の宣言 |
| `crates/areka-kanade/src/request_origin.rs` | 144 → 149 | `of_event` の腕: `ScriptOrigin::GHOST.lowered_by(level)` |
| `crates/areka-kanade/src/schedule/mod.rs`・`types.rs` | 823・481 → 各 +10 以内 | `Input::FileWatch` と、名札 2 つの応答の腕 |
| `crates/areka-runtime/src/consumer_ledger.rs`・`lib.rs` | 462・787 → 473・788 | 担当 `FileWatchSink` と行 `("execute", Some("filewatch"))`・`("cancel", Some("filewatch"))` |
| `crates/areka-runtime/src/script_restriction.rs` | 122 | `\![execute,filewatch,…]` の行を `enforced: true` にする |
| `crates/areka-session/src/runtime_boot.rs` | 238 → 246 | 受け口を列の末尾に足し、受信端を `file_watch::line::hold` へ渡す |
| `crates/areka-session/src/switch_seat.rs`・`ghost_call_progress.rs`・`lib.rs` | 各 +1〜2 | `other_ghost_line` の `bind`・`register` の隣で同じ口を呼ぶ |
| `crates/areka-session/src/ghost_switch_boot.rs` | 469 → 480 | `take_down` に引数 `restart: Restart` を足し（`timer-raise-directives` と分け合う 1 つの引数）、頭で見張りを解く |
| `crates/areka-session/src/ghost_session_runtime.rs` | 218 → 220 | `split_runtime` の直後に見張りを解く |
| `crates/areka-session/src/ghost_seats_shutdown.rs` | 163 → 165 | `take_seats_for_exit` の頭で見張りのスレッドへ終わりを頼む（待たない） |
| `crates/areka-session/Cargo.toml` | — | `areka-file-watch` |
| `crates/areka-nar/src/install.rs`・`lib.rs` | 772・450 → 各 +8 以内 | `InstallRoots::before_replace` と、`commit_all` の直前の呼び出し |
| `crates/areka/src/install/destination.rs`・`worker.rs`・`desk.rs` | 349・540・795 → +20・+10・+4 | 閉じる口を背景のスレッドへ渡し、入れ替えの間だけ閉じておく |
| `crates/tool-bindings/src/main.rs` | 190 → 191 | `INSTRUCTIONS` に `"areka-file-watch"` |
| テストの表 | — | `script_restriction_tests.rs`（`probe_for`・期待の旗）、`consumer_ledger_test_support.rs`（見本 2 つ）、`areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`（受け口 13 → 14）、`runtime_boot_tests.rs`（17 → 18）、`tick_gate_config_producers_tests.rs`（起こす側の一覧）、`request_origin_tests.rs`。影響の記録のテスト: `areka-runtime/src/impact_table_tests.rs`（`medium_and_high_commands_go_only_to_sinks_that_record` と `no_tag_restricted_by_its_origin_goes_to_a_sink_that_records` の担当の一覧に `FileWatchSink` を足す。後者では、制限で断るのが記録より前なので、`execute,filewatch` の行を例外にする）、`areka/src/runtime_tests/script_impact_tests.rs`（`low_tags_reach_every_recording_sink_and_add_no_record` と `each_install_and_update_tag_is_sent_and_leaves_one_impact_record` に `FileWatchCueSink` の登録を足すか、この見本を対象から外す） |
| `crates/areka-update/src/delete.rs`（**W4 が外れたときだけ**） | 167 → 約 175 | `remove_dir_all` の直前に `before_replace` と同じ口を足す |
| `crates/areka-update/src/lib.rs`・`crates/areka/src/update/worker.rs`（**W4 が外れたときだけ**） | — | 口を `areka_update::run` の引数から `delete.rs` まで渡す。`areka-update` は `areka-session` を知らないので、何もしない既定を持つ trait で受ける |
| 文書 | — | `doc/compat-architecture.md` §8、`doc/ssp-mcp/areka-tools.md`、`.kiro/steering/structure.md`（crate の節）、`THIRD-PARTY-NOTICES.md`（作り直す） |

`script_restriction_tests.rs` の `signal_came_out` は、引数を `[選別子]` から `[選別子, "probe"]` に変える。`NoUserBreakCueSink` は第 1 引数しか見ないので結果は変わらない。`FileWatchSink` の合図は「`FileWatchCue::Start` が出たか」とする。外部扱いのときに出る `Refused` は合図に数えない。

## System Flows

### 見張りを始めて知らせるまで

```mermaid
sequenceDiagram
    participant Sink as Cue sink
    participant UI as UI thread
    participant W as Watch thread
    participant O as Helper thread
    participant K as kanade
    Sink->>UI: Start with written path
    UI->>W: Start with owner and full path
    W->>O: Open
    O->>W: folder or file and directory handle
    W->>W: arm read
    W->>O: Probe existence
    O->>W: Baseline
    Note over W: change records arrive
    W->>UI: Changed after debounce
    UI->>K: FileWatch event with done sender
    K-->>UI: done sender dropped after round trip
    UI->>W: Acked
```

- 読みを始めてから、ファイルが在るかを調べる。順を逆にすると、間の変化を取りこぼす。`Baseline` が届くまでの記録は表に溜め、届いた後に古い順に数える。
- 送った後は `Acked` が届くまで、その見張りの次の知らせを出さない（要件 3.6）。交代モードで止めたとき・kanade が居ないときも、UI はその場で `Acked` を返す。
- 記録を受けたら、写しを取ってすぐ次の読みを始め、それから判定する。

### 置き場が無くなったとき

1. 読みが 0 バイトと `ERROR_NOTIFY_ENUM_DIR` のほかの失敗で終わる、読み直しを始められない、または取っ手の今のパスが開いたときと違う。このどれかで「無くなった」とする。
2. その置き場の見張りを全部「終わりかけ」にし、取っ手を閉じる。溜めていた変化は `deleted` に吸収する。
3. 前の知らせの返事が届いていなければ、届くまで待つ（要件 3.6）。待ち時間（`--debounce`）は待たない。
4. 前に知らせたときに在った見張りは `deleted`、続けて `notfound` を送る。無かったファイルの見張りは `notfound` だけを送る。
5. 表から消す。同じ場所が作り直されても始めない（要件 5.9）。

**まだ始まっていない見張り**: 最初の読みを始められない、または `Baseline` の前に置き場が無くなった見張りは、`Baseline` を待たずに `notfound` だけを送って終える（要件 5.5）。

### 降ろすときと、フォルダを入れ替えるとき

```mermaid
sequenceDiagram
    participant UI as UI thread
    participant W as Watch thread
    participant I as Install thread
    UI->>UI: drop seat item and owner
    UI->>W: Release owner with reply
    W->>W: cancel reads and wait up to 1s
    W-->>UI: closed
    Note over UI: waits up to 2s then continues
    UI->>UI: shut down runtime
    I->>W: BeginReplace folder
    W->>W: close places under folder
    W-->>I: closed
    W->>UI: deleted and notfound for other owners
    I->>I: rename folders
    I->>W: EndReplace
```

**行き詰まらない理由**

- UI のスレッドとインストールのスレッドは、見張りのスレッドの返事を待つ。見張りのスレッドは、どちらの返事も待たない。知らせの線は上限が無く、送っても止まらない。3 本が共有する錠も無い。
- 見張りのスレッドは、全部の取っ手に取り消しを頼んでから、合わせて 1 秒（`CLOSE_LIMIT`）まで完了を待つ。過ぎた分は下の「手放し」で閉じて返事をする。
- 呼び手の待ちは 2 秒（`REPLY_LIMIT`）で終わる。
- 手伝いのスレッドの終わりは待たない。開いている途中の見張りは表から消すだけにし、開き終えた結果が届いたときに、表に無い番号の取っ手を閉じる。閉じるまでの一瞬に入れ替えが重なっても、`rename_patiently` が 2 秒まで試し直す（`areka-nar/src/install.rs:739`）。

**時間切れのとき**: 警告 `file_watch_close_timeout`（席・ゴースト・待った時間）を残し、降ろすこと・入れ替えることを続ける。古い持ち主の知らせは UI の側で捨てるので、起こし直したゴーストには届かない。取っ手が自分のフォルダの中に残っていると、上書きインストールは今と同じ失敗として手続きへ返る。見張りのスレッドは遠い置き場の調べをしないので、ふつうは起きない。残るのは、遠い置き場で読みを始める所と取り消す所を OS が止めた場合である（W11）。

**入れ替えの間に始まる見張り**: `BeginReplace` から `EndReplace` までの間、そのフォルダの下を開き終えた見張りは取っ手を捨て、`notfound` で終える。これが無いと、閉じた直後にほかのゴーストが開き直せる。限りが 1 つある。アプリで最初の見張りが入れ替えの最中に始まると、`FileWatchCloser` がまだ見張りのスレッドを知らないので止められない。入れ替えは `rename_patiently` が 2 秒まで試し直し、それでも駄目なら今と同じ失敗として返る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2 | フォルダかファイルかの見分け | HelperThreads・WatchBook | `Found::{Folder, File}` | 始めて知らせる |
| 1.3 | master からの相対パス | FileWatchLine | `WatchTarget::resolve` の `base` | — |
| 1.4, 1.6 | 場所を絞らない・同じ場所の見分け | PathKey・HelperThreads | `PathKey`（ドライブの種類は見ない） | — |
| 1.5, 1.7 | 置き換え・ゴーストごと | WatchBook | 鍵は `(WatchOwner, PathKey)` | — |
| 1.8 | 台本を止めない | FileWatchCueSink | 線へ送って戻る | 始めて知らせる |
| 1.9 | 始めた時点を知らせない | WatchBook | `BookInput::Baseline` | 始めて知らせる |
| 1.10, 1.11, 3.4 | 読めない待ち時間・知らないオプション・省略は 500 | FileWatchCueSink | 引数の読み | — |
| 2.1, 2.2, 2.3 | ファイルの 3 種類 | DirRecords・WatchBook | 「記録の読み方」の表 | — |
| 2.4, 2.5 | 前と今の比べ | Batch | `file_kind` | — |
| 2.6, 2.7 | フォルダの直下だけ | WatchService・WatchBook | 「記録の読み方」の表 | — |
| 2.8, 2.9 | 読むだけ・あふれ | DirIo・WatchBook | 頼む種類・`ReadOutcome::Overflow` | — |
| 3.1, 3.2, 3.3, 3.5, 3.7 | 待ち時間の数え方・見張りごと | Batch・WatchBook | `Batch::due` | — |
| 3.6 | 返事まで溜める | WatchBook・FileWatchLine | `Acked`・`FileWatchEvent::done` | 始めて知らせる |
| 4.1, 4.11 | GET で 1 回・止めずに送る | KanadeFileWatch | `on_event` | 始めて知らせる |
| 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.14 | 変化のイベントの名前と Reference・名前に使えない文字 | FileWatchLine | 「名前と Reference」 | — |
| 4.8 | `internal` と `local` | KanadeFileWatch | `RequestOrigin::of_event` | — |
| 4.9, 4.10 | 返った台本・空の返事 | KanadeFileWatch | 今の `on_shiori_reply`・`on_empty_reply` | — |
| 4.12, 4.13 | 終了と切り替えの間・起動の挨拶の間 | KanadeFileWatch・FileWatchLine | `drop_reason`・今の受信箱の順 | — |
| 5.1, 5.2, 5.3 | 失敗のイベントの名前と中身 | FileWatchLine | 「名前と Reference」 | — |
| 5.4, 5.5 | `invalid`・`notfound` | FileWatchCueSink・PathKey・HelperThreads | `RefusedReason::Invalid`・`OpenFailure` | — |
| 5.6, 5.7 | 63 か所・置き場の数え | WatchBook | 「数え」 | — |
| 5.8, 5.9 | 無くなった・作り直されても始めない | DirIo・WatchBook | `BookInput::Gone` | 無くなったとき |
| 5.10 | 新しい指定が失敗したら前も終わる | WatchBook | 「置き換え」 | — |
| 5.11 | 失敗の台本は今の台詞の後 | KanadeFileWatch | `on_failure_reply` | — |
| 5.12 | 名前の変更・移動 | WatchService・DirIo | `DirIo::moved` | 無くなったとき |
| 5.13 | メッセージボックスを出さない | 全部 | `tracing` だけを使う | — |
| 6.1, 6.2, 6.3, 6.5, 6.6 | 外部扱いを断る・MCP・解除は通す | FileWatchCueSink・Restriction | `command_row`・`permits` | — |
| 6.4 | `external` と返った台本 | KanadeFileWatch | `FileWatchId::level`・`on_failure_reply` | — |
| 7.1, 7.2, 7.3, 7.8 | 解く・無ければ何もしない・ほかは続ける | WatchBook | `Cancel`・`Start`・`Close` | — |
| 7.4 | 終了・切り替え・異常で全部解く | FileWatchLine・FileWatchDesk | `release`・`forget` | 降ろすとき |
| 7.5, 7.11 | 起こし直しで解く・測って替える | Fate | `fate_of` | 「更新の後の扱い」 |
| 7.6, 7.7 | 切り替え・台本の後・隠れていても続ける | WatchBook | 実行系を降ろさない限り何も受けない（足すコードは無い） | — |
| 7.9 | 書き換え・削除・名前の変更を妨げない | HelperThreads | 共有の指定を全部付ける | — |
| 7.10, 7.12 | 更新と上書きを失敗させない | FileWatchDesk・FileWatchCloser・InstallHook | `release`・`close_under`・`before_replace` | 降ろすとき |
| 7.13 | 交代モードの順番待ち | FileWatchLine | `withhold_event` | — |
| 8.1, 8.2 | 使わなければ何もしない・調べに行かない | FileWatchDesk・WatchService | 最初の見張りで起こす・時間切れの無い待ち | — |
| 8.3, 8.4, 9.4 | ほかのタグを変えない・`check_script` | Ledger・Restriction | 選別子つきの 2 行・旗 1 つ | — |
| 9.1, 9.2, 9.3 | 記録 | WatchBook・FileWatchLine・FileWatchCueSink | 「Monitoring」の表 | — |
| 9.5, 9.6 | §8 と網羅台帳 | 「Documents」 | — | — |
| 10.1, 10.2, 10.3, 10.7 | テストと実機の確かめ | 「Testing Strategy」 | — | — |
| 10.4, 10.5, 10.6 | SSP の測り | 「仮の答えと直す所」 | `ssp-measurements.md` | — |

## Components and Interfaces

| Component | Layer | File | Intent | Req Coverage | Key Dependencies |
|---|---|---|---|---|---|
| PathKey | areka-file-watch | `path_key.rs` | 同じ場所の鍵と、使えない文字列の判定 | 1.4, 1.6, 5.5 | — |
| Batch | areka-file-watch | `batch.rs` | まとめの時刻と種類 | 2.4, 2.5, 3.1〜3.3, 3.5 | dola (P0) |
| WatchBook | areka-file-watch | `book.rs`・`book_events.rs` | 見張りの表 | 1.5〜1.9, 2.x, 3.6, 3.7, 5.6〜5.10, 7.1〜7.3, 7.8 | Batch・PathKey (P0) |
| DirRecords | areka-file-watch | `records.rs` | 記録の列の読み | 2.1〜2.3 | — |
| DirIo | areka-file-watch | `dir_io.rs` | 取っ手とバッファの寿命 | 2.8, 2.9, 5.8, 5.12 | bindings (P0) |
| HelperThreads | areka-file-watch | `helper.rs` | 種類の判定・開くこと・止まりうる調べ | 1.1, 1.2, 2.4, 2.7, 2.9, 5.5, 5.12, 7.9 | std・bindings (P0) |
| WatchService | areka-file-watch | `service.rs`・`handle.rs`・`wait.rs` | スレッドの殻と、頼む口 | 2.6, 2.7, 8.2 | WatchBook・DirIo (P0) |
| FileWatchCueSink | areka-runtime | `file_watch_cue.rs` | タグを拾い、断る | 1.8, 1.10, 1.11, 3.4, 5.4, 6.x, 9.3 | script_restriction (P0) |
| Ledger・Restriction | areka-runtime | `consumer_ledger.rs`・`script_restriction.rs` | 担当の行と旗 | 8.3, 8.4, 9.4 | — |
| FileWatchDesk・FileWatchCloser | areka-session | `file_watch/desk.rs` | スレッドの持ち主と、閉じる頼み | 7.4, 7.10, 7.12, 8.1 | WatchService (P0) |
| FileWatchLine | areka-session | `file_watch/line.rs` | 席の線・イベントの組み立て・返事の待ち | 1.3, 4.2〜4.7, 4.14, 5.1〜5.3, 7.4, 7.13 | FileWatchDesk・kanade (P0) |
| Fate | areka-session | `file_watch/fate.rs` | 解くか引き継ぐか | 7.5, 7.11 | — |
| KanadeFileWatch | areka-kanade | `file_watch.rs`・`schedule/file_watch.rs` | 送る判断と、返事の扱い | 4.1, 4.8〜4.13, 5.11, 6.4 | `drop_reason`・`WaitQueue` (P0) |
| InstallHook | areka-nar・areka | `install.rs`・`destination.rs` | 入れ替えの直前の口 | 7.12 | FileWatchCloser (P0) |

### areka-file-watch

#### 公開の型と口

```rust
/// 見張りの持ち主（実行系を据えるたびに新しい番号）。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct WatchOwner(pub u64);
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct WatchId(u64);

/// 1 件の指定。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WatchSpec {
    pub owner: WatchOwner,
    pub order: u64,             // UI が Start ごとに振る番号（古い知らせを捨てるため）
    pub ghost: Arc<str>,        // 記録に出すゴーストの名前
    pub written: String,        // 台本のパスの文字列（Reference1）
    pub async_id: String,       // --async の文字列（無ければ空）
    pub target: WatchTarget,    // 整えた絶対パスと鍵
    pub debounce: TimeSpan,
}

pub enum WatchNotice {
    /// `ack` が Some なら、返事が済んだら `acked` を呼ぶ。
    Changed { spec: Arc<WatchSpec>, kind: ChangeKind, ack: Option<WatchId> },
    Failed { spec: Arc<WatchSpec>, reason: WatchFailure, os_error: Option<i32> },
}
pub enum ChangeKind { Modified, Created, Deleted, Changed }
pub enum WatchFailure { NotFound, Limit }
pub enum ReleaseReason { End, Switch, NetworkUpdate, ReloadGhost, ReloadShiori, Fallback }

/// 頼む口（複製できる・どのスレッドからでも呼べる・どれも待たない）。
#[derive(Clone)]
pub struct WatchHandle { /* 送信端と、起こす合図 */ }
impl WatchHandle {
    pub fn start_thread(notify: Box<dyn Fn(WatchNotice) + Send>) -> WatchHandle;
    pub fn start(&self, spec: WatchSpec);
    pub fn cancel(&self, owner: WatchOwner, target: &WatchTarget);
    pub fn acked(&self, watch: WatchId);
    pub fn release(&self, owner: WatchOwner, reason: ReleaseReason) -> ReplyReceiver<()>;
    /// 閉じ終わりを `limit` まで待つ。返した物が落ちるまで、`tree` の下を開かない。
    pub fn begin_replace(&self, tree: &Path, limit: Duration) -> ReplaceGuard;
    pub fn shut_down(&self);
}
```

- 1 つの頼みは、送信端へ入れてから起こす合図を立てる。見張りのスレッドが倒れていれば送れないので、`error!` `file_watch_thread_gone` を残す。
- 機能 `test-support` は、スレッドの代わりに受信端を返す `WatchHandle` を作る。`areka-session` のテストが使う。

#### PathKey

```rust
impl WatchTarget {
    /// 相対なら `base` から組み、`.`・`..`・`/` を直した絶対パスと鍵を作る。入出力はしない。
    pub fn resolve(base: &Path, written: &str) -> Result<WatchTarget, UnusablePath>;
    pub fn full_path(&self) -> &Path;   // Reference3
    pub fn key(&self) -> &PathKey;
}
```

- `base.join(written)` を `std::path::absolute` に通し、根のほかは末尾の区切りを落とす。大文字と小文字は台本の綴りのまま残す。
- 鍵は、`\\?\` と `\\?\UNC\` の前置きを外し、1 字を 1 字の大文字へ畳んだ綴りである。規則は `areka_ghost::catalog_roots::fold_key` と同じにする。
- 文字の検査は、`\\?\` の前置きを外した後の文字列にかける。`UnusablePath` になるのは、制御文字・`<>"|?*`・ドライブの後ろでない `:` を含むときと、`absolute` が失敗したとき。理由は `notfound` にする。
- 短い名前（8.3）・ジャンクション・`subst` のドライブは、同じ場所とみなさない。

#### Batch

```rust
/// 1 つのまとまり（最初と最後の変化の時刻）。
pub struct Batch { first: TimePoint, last: TimePoint }
impl Batch {
    pub fn begin(at: TimePoint) -> Batch;
    pub fn touch(&mut self, at: TimePoint);
    /// 知らせる時刻 = min(last + wait, first + wait * 3)。あふれる長さなら None（知らせない）。
    pub fn due(&self, wait: TimeSpan) -> Option<TimePoint>;
}
/// 前に知らせたときと今の在る・無いから種類を決める。両方とも無ければ None。
pub fn file_kind(before: bool, now: bool) -> Option<ChangeKind>;
```

#### WatchBook

```rust
pub struct WatchBook { /* 見張り・置き場・入れ替え中のフォルダ */ }
impl WatchBook {
    pub fn step(&mut self, input: BookInput, now: TimePoint) -> Vec<BookAction>;
    /// 次に `Tick` を入れる時刻。待つまとまりが無ければ None。
    pub fn next_due(&self) -> Option<TimePoint>;
}
/// 開いた置き場の番号（開くたびに新しい番号。同じ場所を開き直しても変わる）。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PlaceId(u64);
pub enum Found { Folder { key: PathKey }, File { place: PathKey } }
pub enum OpenFailure { Os(i32) }
pub struct DirRecord { pub name: PathKey, pub change: DirChange, pub is_folder: bool }
pub enum DirChange { Added, Removed, Modified, RenamedFrom, RenamedTo }
pub enum BookInput {
    Start(WatchSpec), Cancel { owner: WatchOwner, key: PathKey },
    Release { owner: WatchOwner, reason: ReleaseReason },
    BeginReplace(PathKey), EndReplace(PathKey),
    Opened { watch: WatchId, found: Result<Found, OpenFailure> },
    /// 最初の読みを始めた結果。成功した時点が、フォルダの見張りの始まりになる。
    Armed { place: PlaceId, started: Result<(), i32> },
    Baseline { watch: WatchId, exists: bool },
    /// `at` は見張りのスレッドが記録を受けた時刻（手伝いを通っても変えない）。
    Records { place: PlaceId, records: Vec<DirRecord>, at: TimePoint },
    Overflow { place: PlaceId, at: TimePoint },
    Rescanned { place: PlaceId, present: Vec<(WatchId, bool)> },
    Gone { place: PlaceId, os_error: Option<i32> },
    Acked(WatchId), Tick,
}
pub enum BookAction {
    Open { watch: WatchId, target: WatchTarget },
    Adopt { watch: WatchId, place: PlaceId },   // 開いた取っ手を置き場として使う
    Probe { watch: WatchId, target: WatchTarget },              // 手伝いへ頼む
    Rescan { place: PlaceId, watches: Vec<(WatchId, WatchTarget)> }, // 手伝いへ頼む
    Close { place: PlaceId },
    Notify(WatchNotice),
}
```

- **状態**: 1 件の見張りは `Opening`（開くのを待つ）→ `Watching` → `Ending`（置き場が無くなり、返事を待つ）と進む。`Opening` は失敗・解除で、`Watching` は解除・置き換えで、`Ending` は最後の知らせを送って、それぞれ消える。
- **置き換え**: `Start` を受けた時点で、同じ持ち主と鍵の前の見張りを、溜めた変化ごと消す。新しい指定が失敗しても戻さない（要件 5.10）。`invalid` と `notauthorized` は表まで来ないので、前の見張りが残る。
- **数え**: 開き終えた置き場の種類の数を数える。新しい置き場で 63 を超えるなら `Limit` にする。理由は `invalid` → `notfound` → `limit` の順に見る。
- **`Release`・`Cancel`**: 知らせを 1 つも出さずに消す。置き場を指す見張りが無くなれば `Close` を出す。
- **`BeginReplace`**: 鍵がそのフォルダと同じか、下にある置き場を全部 `Gone` と同じに扱う。入れ替えるフォルダの持ち主のゴースト自身が見張っていても同じである。

**記録の読み方**

| 記録 | ファイルの見張り（名前が同じとき） | フォルダの見張り |
|---|---|---|
| 作成・名前の変更の後 | 今は在る | 数える |
| 削除・名前の変更の前 | 今は無い | 数える |
| 更新 | 今は在る | 記録の属性がフォルダなら捨てる。ほかは数える。属性の無い記録は、手伝いが調べて属性を埋める（無ければ捨てる。続けて削除の記録が来る） |
| あふれ | 在るかを調べ直して 1 回数える | 1 回数える |

- **あふれの後の順**: `Overflow` を受けてから `Rescanned` が届くまで、その置き場のファイルの見張りの記録を溜め、知らせも出さない。届いた後に古い順に数える。溜めないと、調べた後に消えたファイルを「在る」と数え直してしまう。調べ直しの途中でまたあふれたら、最後に頼んだ調べ直しが届くまで溜める。
- **始まりの順**: フォルダの見張りは、最初の読みを始められた時点（`Armed`）を始まりとし、`Probe` を頼まない。ファイルの見張りは `Baseline` を待つ。先に在る置き場に加わるファイルの見張りも同じである。先に読みが始まっている置き場に加わるフォルダの見張りは、加わった時点を始まりとする。
- 頼む種類は、ファイル名・フォルダ名・最終更新・大きさの 4 つにする。最終アクセスと属性は頼まない。属性だけの変化は知らせない。
- 見張っているファイルの名前でフォルダが現れたときも「在る」と数える。

#### DirIo（`unsafe` の寿命）

```rust
/// 1 か所の取っ手・合図・OS が書くバッファ。
pub(crate) struct DirIo {
    dir: File,                 // 共有の指定を全部付けて、重ね合わせで開いた取っ手
    event: OwnedHandle,        // 手動で戻す合図
    block: NonNull<IoBlock>,   // OVERLAPPED と 8 バイト境界の 16 KiB（Box から取り出した生の番地）
    state: IoState,            // Idle | Pending
    opened_as: Option<PathBuf>,
    far: bool,                 // 遠い置き場（下の「手伝いのスレッド」）
    extended: bool,            // 属性つきの記録を使えるか
}
pub(crate) enum ReadOutcome { NotYet, Records(Vec<RawRecord>), Overflow, Failed(i32) }
pub(crate) struct Closed { pub completed: bool, pub far_dir: Option<File> }
impl DirIo {
    /// `opened_as` と `far` は、開いた手伝いが調べた値。ここでは取っ手を調べない。
    pub(crate) fn new(dir: File, opened_as: Option<PathBuf>, far: bool) -> io::Result<DirIo>;
    /// Idle のときだけ読みを始め、受け付けられたら Pending にする。
    pub(crate) fn arm(&mut self) -> io::Result<()>;
    /// 待たずに完了を見る。完了していたら中身を写し、Idle に戻す。
    pub(crate) fn poll(&mut self) -> ReadOutcome;
    /// 開いたときと今のパスが違うか（読めない場所では偽）。
    pub(crate) fn moved(&self) -> bool;
    pub(crate) fn cancel(&self);
    /// 期限まで完了を待って閉じる。過ぎたらバッファと合図を残す。遠い置き場の取っ手は閉じずに返す。
    pub(crate) fn close_by(self, deadline: Instant) -> Closed;
}
```

守る決まりは次の 5 つで、`// SAFETY:` にはどれに頼るかを書く。

1. `Pending` の間、`IoBlock` を動かさない・読まない・書かない・解放しない。`Box` は番地の貸し借りの仮定が付くので、`Box::into_raw` で取り出した番地で持つ。
2. `Pending` を抜けるのは、`GetOverlappedResult` が「まだ」（`ERROR_IO_INCOMPLETE`）以外を返したときだけである。`CancelIoEx` が戻っただけでは抜けない。`ERROR_NOT_FOUND` は、完了が先だったことを示すので、同じように完了を見る。
3. 読みを始めるのも取り消すのも、見張りのスレッドだけが行う。読みを始めたスレッドが終わると OS が入出力を取り消すので、手伝いのスレッドでは始めない。
4. 閉じる順は、取り消し → 完了を見る → バッファを解放 → 取っ手と合図を閉じる、とする。`Drop` も、上限 0 の `close_by` を通る。本番では必ず `close_by` を呼び、`Drop` は倒れたときの備えにする。
5. **手放し**: 期限までに完了しなければ、バッファと合図を解放せずに残し、フォルダの取っ手だけを閉じる。遠い置き場では取っ手を返り値で渡し、`Close` の仕事に任せる。閉じると OS が残りの読みを終わらせる。後から OS が書いても、残したバッファなので壊れない。1 回に約 16 KiB が残り、警告 `file_watch_io_abandoned` を出す。

- 完了が 0 バイトか `ERROR_NOTIFY_ENUM_DIR` なら `Overflow` にする。ほかの失敗は `Failed` にする。
- `records.rs` は、OS が返したバイト数の中だけを読む。次の位置・名前の長さが範囲を出たら、読むのをやめて `Overflow` と同じに扱う。
- 開き方は `std::fs::OpenOptions` に、権利 `FILE_LIST_DIRECTORY`、共有 読み・書き・削除、旗 `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED` を付ける。`CreateFileW` の束縛は要らない。
- 束縛の名前は `ReadDirectoryChangesExW`・`ReadDirectoryChangesW`・`GetFileInformationByHandleEx`・`CancelIoEx`・`GetOverlappedResult`・`WaitForMultipleObjects`・`WaitForSingleObject`・`CreateEventW`・`SetEvent`・`ResetEvent`・`GetFinalPathNameByHandleW`・`OVERLAPPED`・`FILE_NOTIFY_EXTENDED_INFORMATION`・`FILE_NOTIFY_INFORMATION`・`FILE_REMOTE_PROTOCOL_INFO` と定数である。名前がメタデータ `windows-default` に在るかは、束縛を作るときに確かめる。無い定数は、`tech.md` の決まりどおり crate の中の定数で持つ。

#### WatchService と手伝いのスレッド

- **1 周**: `WaitForMultipleObjects`（起こす合図と、全部の置き場の合図）を、`next_due` までの長さで待つ。起きたら、頼みを全部読む → 待っている置き場を `poll` する → `Tick` を入れる。手伝いが調べている最中の遠い置き場は、待つ合図からも `poll` からも外し、結果が返ったら戻す（外さないと、次の読みが済んだ合図で待ちが空回りする）。起きるたびに全部を見るので、忙しい置き場がほかの置き場を遅らせない。
- **遠い置き場**（`far`）: 次のどちらかに当たる置き場である。
  - ネットワークの場所。開いた手伝いが、`GetFileInformationByHandleEx` の `FileRemoteProtocolInfo` が成功するかで決め、取っ手・開いたときのパスと一緒に返す。
  - `ReadDirectoryChangesExW` が使えない場所。最初の読みを始めた見張りのスレッドが、断られたら `ReadDirectoryChangesW` に替え、`extended` を偽、`far` を真にする。
- **手元の置き場**: 読みが済んだら、見張りのスレッドが `moved` を見る → 真なら `Gone`、偽なら次の読みを始めてから記録を表へ入れる。
- **遠い置き場の記録**: 見張りのスレッドは写しを取って次の読みを始め、取っ手の複製と記録を手伝いに渡す。手伝いは `moved` を見て、属性の無い更新の記録に属性を埋め、`Gone`・`Records`・`Overflow` のどれかとして返す。1 つの置き場で同時に頼むのは 1 つだけで、返るまでは次の完了を読み取らない。記録の順は変わらず、その間の変化は OS が溜める（あふれは 2.9 のとおり扱う）。
- **遠い置き場を閉じる所**: 読みの完了を見た後、取っ手を閉じることは手伝いに任せ、閉じ終わりを待たない。入れ替えとの重なりは `rename_patiently` の試し直しに任せる。
- どの調べも変化が届いた直後にだけするので、要件 8.2 に反しない。

```rust
/// 手伝いの 1 つの仕事。結果は見張りのスレッドの線へ `BookInput` か取っ手として返る。
pub(crate) enum HelperJob {
    Open { watch: WatchId, target: WatchTarget },
    Probe { watch: WatchId, target: WatchTarget },
    Rescan { place: PlaceId, watches: Vec<(WatchId, WatchTarget)> },
    /// 取っ手の複製で `moved` を見て、記録の属性を埋める。あふれなら `records` は None。
    Inspect { place: PlaceId, dir: File, records: Option<Vec<RawRecord>>, at: TimePoint },
    Close(File),
}
```

- **本数**: 仕事ごとに `spawn_actor` で 1 本起こし、済めば終わる。8 本が全部動いていれば列で待ち、1 本が終わるたびに古い順に始める。1 つの仕事が 1 秒を超えたら、`warn!` `file_watch_helper_slow`（仕事の種類・パス）を 1 回残す。戻らない仕事は自分で記録できないので、見張りのスレッドが「始めた時刻＋1 秒」を待ちの上限に加えて見る。
- **開く仕事**: `metadata` でフォルダなら自身、ほかは親を置き場として開く。先に在る置き場と同じなら、`Adopt` は先の取っ手を使い、後の取っ手を捨てる（遠い置き場なら `Close` に渡す）。
- **解いた後に終わった仕事**: 見張りか置き場の番号が表に無ければ、結果を捨てる。開いた取っ手も捨てる（遠い置き場なら `Close` に渡す）。番号は開くたびに変わるので、同じ場所を開き直した後に、古い仕事の結果が当たることは無い。アプリの終わりには待たない。
- 届かない場所が 8 か所を超えて同時に詰まった場合だけ、新しい見張りの始まりが遅れる。始まっている手元の見張りの知らせは遅れない。

### areka-runtime

#### FileWatchCueSink

```rust
pub enum FileWatchCue {
    Start(FileWatchArgs),
    Cancel { written: String },
    Refused { args: FileWatchArgs, reason: RefusedReason },
}
pub struct FileWatchArgs { pub written: String, pub async_id: String, pub debounce_ms: u64 }
pub enum RefusedReason { NotAuthorized, Invalid }
```

- 形は `OtherGhostCueSink`（`other_ghost_cue.rs`）と同じで、拾うのは `("execute", "filewatch")` と `("cancel", "filewatch")` だけである。
- **順**: 引数を読む → 制限の表を引く。断るなら `script_tag_refused` の警告を残し、`NotAuthorized` を送る。通ったら `Invalid` を見る。
- **パス**: 第 2 引数。無い・空・`--async=` か `--debounce=` で始まるときは `Invalid` にする。オプションは第 3 引数から読むので、`\![execute,filewatch,--async=OnX]` の失敗は `OnExecuteFileWatchFailure` で届き、Reference0 は空、Reference1 は `--async=OnX` になる。
- **オプション**: 第 3 引数から読む。`--async=` と `--debounce=` の綴りは小文字だけを受け、同じ物が 2 つあれば後を使う。ほかは警告 `file_watch_option_unknown` を残して読み飛ばす。
- **待ち時間**: 数字として読めなければ 500 にし、警告 `file_watch_debounce_unreadable` を残す。大きすぎる数は、いちばん大きい長さにする。
- `Cancel` のパスが無ければ、何も送らない。

### areka-session

#### FileWatchLine

席の項目 `FileWatchSeat` は、線の受信端・`WatchOwner`・返事の待ち（`Vec<(WatchId, ReplyReceiver<()>)>`）・**今の見張りの表**（`PathKey` → 今の `Arc<WatchSpec>`）を持つ。`hold`・`bind`・`forget`・`register` は `other_ghost_line.rs` と同じ形で、`Input` の段の系 1 つが次を順に行う。

1. 席を起きた順に回って線を汲む。`Start` は席の今のゴーストの master を基準に `WatchTarget::resolve` へ通し、`FileWatchDesk` へ渡す。このとき新しい番号 `order` を振り、今の見張りの表を書き換える。`Cancel` は表から消してから頼む。使えないパスは `NotFound` の失敗にする。
2. 見張りのスレッドの知らせを汲む。持ち主の番号に当たる席が無いか、`order` が今の見張りの表と違えば、`debug!` を残して捨て、`ack` が在れば `acked` を呼ぶ。解いた・置き換えた見張りの知らせが UI の線に残っていても届かない（要件 7.1・7.3）。`Failed` を送ったら表から消す。
3. 見張りのスレッドが倒れて知らせの線が切れていれば、表に在る見張りを全部 `NotFound` の失敗として送り、表を空にする（要件 5.1）。
4. 返事の待ちを覗き、値が届いたか返信端が落ちていれば `acked` を呼ぶ。

**名前と Reference**

- `async_id` が `On` で始まればその名前、ほかは決まった名前にする。失敗では、名前の後ろに `Failure` を付ける。`On` だけの 2 字も名前として使う。
- **改行・NUL を含む `async_id`**（要件 4.14）: 名前に使えないので、決まった名前で送り、警告 `file_watch_async_unusable` を残す。見張りは始める。Reference0 は、kanade の送出の口が改行と NUL を取り除いて送る。この名前を kanade へそのまま渡すと、送出の檻が内部の失敗を返し、ゴーストが故障の終了へ進む（`actor.rs:769-825`）。
- 変化のイベントの前に `withhold_event(world, seat, 名前)` を見る。真なら送らず、その場で `acked` を呼ぶ。失敗のイベントでは見ない（要件 7.13）。
- `switch_in_flight` は見ない。切り替えで来たゴーストの挨拶の間も送るためである（要件 4.13）。切り替えの途中かは kanade の `drop_reason` が決める。
- kanade が居ない・送れないときは `file_watch_not_sent` を残し、その場で `acked` を呼ぶ。

#### FileWatchDesk と FileWatchCloser

```rust
/// 席の項目を捨て、見張りを解き、取っ手が閉じるのを `REPLY_LIMIT` まで待つ（見張りのスレッドが無ければ何もしない）。
pub(crate) fn release(world: &mut World, seat: GhostSeatId, restart: Restart);
/// アプリの終わり: 待たずに見張りのスレッドを止める。以後の `Start` は捨てて記録する。
pub(crate) fn shut_down(world: &mut World);

/// 背景のスレッドがフォルダを入れ替える前に使う口（見張りのスレッドが起きていなければ何もしない）。
#[derive(Clone, Default, Resource)]
pub struct FileWatchCloser(Arc<OnceLock<WatchHandle>>);
impl FileWatchCloser {
    pub fn close_under(&self, tree: &Path) -> Option<ReplaceGuard>;
}
```

| 降ろす道 | 呼ぶ所 | 待つか |
|---|---|---|
| 切り替え・ネットワーク更新・`\![reload,ghost]`・既定への戻し | `take_down` の頭（席が空で戻る判定より前） | 待つ |
| `\![reload,shiori]` | `rebuild_runtime_in_place` の `split_runtime` の後（席の借用を切った後） | 待つ |
| 1 体の終了・異常で止まった席 | `GhostSeatForgetters` に登録した `forget` | 待たない（後でそのフォルダへ上書きするときは、頼みの順で `BeginReplace` が後に来る） |
| アプリの終わり | `take_seats_for_exit` の頭 | 待たない（プロセスの終わりに OS が閉じる） |

席の項目を先に捨てるので、降ろす途中に古い台本が書いたタグは、受け手の無い線へ入って消える。

#### Fate — 更新の後の扱い（要件 7.5・7.11）

```rust
pub(crate) enum WatchFate { Release, CarryOver }
/// 降ろす理由から、見張りを解くか引き継ぐかを決める。決めるのはこの関数だけ。
pub(crate) fn fate_of(restart: Restart) -> WatchFate;
```

理由の型は `timer-raise-directives` の `Restart { Update, ShioriOnly, ReloadGhost, SameGhost, Switch, FallBack }` を使う。`switch_to` は `Restart::of` の答えを渡し、`switch_to_default` は `FallBack`、`rebuild_runtime_in_place` は `ShioriOnly` を渡す。`Restart::of` は、`boot_event` が在れば `Update`、次に `carries_shell_state` が真なら `ReloadGhost`、次に同じフォルダなら `SameGhost`、ほかは `Switch` とする。逆の順に見ると、`network-update-canon-order` の着地の後に、更新が読み直しと取り違えられる。`fate_of` は 6 つの値を全部書き、`_` を置かない。

`areka-file-watch` は `Restart` を知らないので、`desk.rs` が記録用の `ReleaseReason` に写して渡す（`SameGhost` は `Switch` にする）。

| | 結果 1: SSP も解く（仮の答え） | 結果 2: SSP は更新の後も見張りを続ける |
|---|---|---|
| `fate_of`（`file_watch/fate.rs`） | どの理由でも `Release` | `Update` だけ `CarryOver` にする |
| 席の項目（`file_watch/line.rs`・`desk.rs`） | 無し | `CarriedWatches`（パスの文字列・`--async`・待ち時間の列）を足す。`release` が `CarryOver` のとき、席の「今の見張りの表」から指定を写して置き（閉じ終わりが間に合わなくても残る）、`bind` が取り出して、新しい持ち主の番号で `Start` を頼む。`FallBack` の `release` と `forget` が捨てる |
| 取っ手 | 閉じる | 同じように閉じる。引き継ぐのは指定だけ |
| パス | — | 台本の文字列から新しい master を基準に組み直す（同梱のゴーストは更新で場所が変わることがある） |
| 起こし直しの間の変化 | 捨てる | 捨てる（始め直した時点を知らせない・要件 1.9） |
| 文書 | §8 に「更新の後は解く。`OnUpdateComplete` の返事にも見張りを書く」と書く | 要件の A1 と 7.5 を確定した文に直し、§8 を直す |
| テスト | `fate_of` の表・更新の後に見張りが 0 件 | 上に加えて、更新では同じ指定が 1 回ずつ始まり、読み直し 2 つでは始まらず、既定への戻しで捨てる |

どちらの結果でも、`areka-file-watch` のスレッドと見張りの表・kanade・受け口は変わらない。測りをタスクの先頭に置き、結果 2 の直しは条件つきのタスクにする。

### areka-kanade

#### KanadeFileWatch

```rust
pub struct FileWatchEvent {
    pub id: FileWatchId,
    pub references: Vec<String>,
    /// 処理が済んだら落とす（値は送らない）。失敗のイベントでは None。
    pub done: Option<ReplySender<()>>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileWatchId { pub name: String, pub kind: FileWatchKind, pub level: SecurityLevel }
pub enum FileWatchKind { Change, Failure }

// schedule/file_watch.rs
pub(super) fn on_event(state: State, id: FileWatchId, references: Vec<String>) -> (State, Vec<Action>);
pub(super) fn on_empty_reply(state: State) -> (State, Vec<Action>);
pub(super) fn on_failure_reply(state: State, script: String, level: SecurityLevel) -> (State, Vec<Action>);
```

- **送る判断**: `drop_reason` → 名前の検査（`validate_notify` に空の Reference の列を渡す）の順に見る。`drop_reason` に当たれば警告 `file_watch_event_not_steady` を残して捨てる。Reference の改行は、`other_ghost.rs` と同じく送出の口に任せる。送出の檻（`actor_egress.rs`）の `FileWatch` の腕も、名前だけを空の Reference の列で検査する。`ScriptRaise` の腕と同じに書くと、改行を含む Reference0 でゴーストが故障の終了へ進む。トークの番号は見ない。
- **名札**は `FileWatchChange` と `FileWatchFailure` の 2 つにする。
  - 変化で値が空（`has_script` が偽）なら `on_empty_reply`。空でなければ今の `on_shiori_reply` へ進み、`value_replaces_active_talk` の一覧に無い名札なので今の台詞を置き換える。
  - 失敗で値が空なら `on_empty_reply`。空でなければ `on_failure_reply` が列へ入れる。話していなければ、同じ `step` の出口で `post_settle` がその場で始める。
- **列へ入れる台本の出どころ**: `RequestOrigin::base_of(元のイベントの ID)` を、応答のレベルで `lowered_for_queue` に通した値にする。`notauthorized` の返事は、応答に何も書かれていなくても外部扱いのままである。
- **返信端**: 殻は `done` を手元に移し、`drive_translating` が戻った後に落とす。

### areka-nar と areka

- `InstallRoots` に、何もしない既定の実装を持つ `fn before_replace(&self, destination: &Path) {}` を足す。`NarArchive::install` は `commit_all` の直前に、新しく置く物でない配置ごとに 1 回呼ぶ。今ある 4 つの実装のうち、書き足すのは `CatalogDestinations` だけである。
- `CatalogDestinations` は `FileWatchCloser` と `RefCell<Vec<ReplaceGuard>>` を持ち、`before_replace` で `close_under` の返り値を積む。`install` が終わって自身が落ちると、入れ替えの印も外れる。
- `FileWatchCloser` は、背景のスレッドを起こすときに `desk.rs` が `World` から写して渡す。`install_into` の引数は変えず、閉じる口を受ける関数を 1 つ足して `worker.rs` の 2 か所がそれを呼ぶ。起動の前のインストールは見張りが無いので、今の `install_into` のままにする。
- 動いていないゴースト・最上位のシェル・バルーンを入れ替えるときも、同じ道を通る。

## 仮の答えと直す所

SSP で測ることを、実装の最初のタスクにする。結果は `ssp-measurements.md` に、SSP の版・手順・答えを書いて残す。測れなかった項目は「未確認」と書く（要件 10.4・10.6）。正典とも仮の答えとも違えば、直す前に開発者へ報告する。

### SSP で測る値

| 番号 | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|
| A1 | 更新・`\![reload,ghost]`・`\![reload,shiori]` のどれでも解く | 更新だけ続くなら、上の「結果 2」。読み直しでも続くなら、要件 7.11 が引き継がないと決めているので §8 に違いを書く | 変わらない |
| A2 | 今の台詞を置き換える | `mod.rs` の変化の名札の腕を、失敗と同じ `on_failure_reply` へ向ける | 変わらない |
| A3 | `deleted` → `notfound` の順に両方。名前の変更は、次の変化で気づく | 片方だけ・逆順なら、`book_events.rs` の `Gone` の腕の `Notify` の列。名前の変更をすぐ知らせるなら、要件 5.12 の範囲内なので §8 に書く | 変わらない。合わせて親も見張ると決め直すときだけ、D7 と 63 の数え方が変わる |
| A7 | 前に知らせたときとの比べ | `batch.rs` の `file_kind` と、記録の読み方の表 | 変わらない |
| A8 | 返事の後に 1 回にまとめる | 待たずに送るなら、`Changed` の `ack` を常に `None` にする。イベントが溜まり続ける害は開発者に報告する | 変わらない |
| A9 | 500 を使う・読み飛ばす | `file_watch_cue.rs` の `FileWatchArgs::parse` | 変わらない |
| A11 | `internal` と `local`（`notauthorized` は `external`） | `request_origin.rs` の `FileWatch` の腕と、`line.rs` が渡すレベル | 変わらない |
| A13 | `\` 区切り・`.` と `..` なし・綴りは台本のまま | `path_key.rs` の `full_path`。OS の綴りに直すなら、開いた後に取っ手から引く 1 行を `helper.rs` に足す | 変わらない |
| A15 | 失敗の台本は今の台詞の後 | `mod.rs` の失敗の名札の腕を外し、変化と同じ道にする | 変わらない |
| B1 | 下のフォルダの中だけの変化は知らせない | 知らせるなら要件 2.7 を直し、更新の記録がフォルダでも数える | 変わらない |

### Windows で確かめる値

SSP は要らない。OS の部品のタスクの初めに、本物のフォルダのテストとして書いて確かめる。

| 番号 | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|
| W1 | 見張っているフォルダが消えると、読みが失敗で終わる（`ERROR_ACCESS_DENIED`） | 値が違うだけなら直す所は無い（あふれのほかの失敗は全部「無くなった」）。完了しないなら、`moved` に「開いた場所が在るか」を足す。きっかけが無くなるので、開発者に報告する | 完了しないときだけ、要件 5.8 と 8.2 が両立しなくなる |
| W2 | 共有の指定を全部付ければ、見張っているフォルダ自身を消せて、名前も変えられる | 要件 7.9 を満たせない。開発者に報告する | **変わりうる**。`fsnotify` と `notify` が同じ開き方をしているので、見込みは高い |
| W3 | 完了を見て閉じた直後に、フォルダの名前を変えられる | `CLOSE_LIMIT` の後の一息を `rename_patiently` の試し直しに任せる。足りなければ `close_under` の後に短い待ちを足す | 変わらない |
| W4 | `delete.txt` で消すフォルダを見張っていても、`remove_dir_all` が通る | `areka-update/src/delete.rs:155` の直前に `before_replace` と同じ口を足し、`areka` の更新の背景のスレッドから `areka_update::run` を通して渡す | 変わらない |
| W5 | 下のフォルダの中の増減は、そのフォルダの「更新」として届く | 届かなければ何もしなくてよい | 変わらない |
| W6 | 記録の名前は長い名前で届く | 短い名前でも届くなら、`~` を含む名前だけ `GetLongPathNameW` で直して比べる | 変わらない |
| W7 | `std::path::absolute` が `/`・`.`・`..`・末尾の空白と点を直す | `path_key.rs` の中で直す | 変わらない |
| W8 | `GetFinalPathNameByHandleW` は、名前を変えた後のパスを返す。ネットワークでは失敗することがある | 失敗する場所では `moved` が偽のままになり、要件 5.12 が効かない場所として §8 に書く | 変わらない |
| W10 | `ReadDirectoryChangesExW` は手元の NTFS で使え、フォルダの更新の記録に、フォルダの属性が付く | 付かないなら、手元の置き場も `far` と同じに手伝いを通す | 変わらない |
| W11 | 遠い置き場でも、読みを始める所と取り消す所は止まらずに戻る | 止まるなら、その置き場の読みだけを専用のスレッドへ移すかを開発者に報告する。確かめるには、切り離せるネットワークの場所が要る。無ければ「未確認」と書く | 変わりうる（遠い置き場だけ） |
| W9 | 上のフォルダの名前の変更は断られることがある | 直さない（要件の範囲外）。§8 に書く | 変わらない |

## Error Handling

### Error Strategy

| 起きること | 扱い |
|---|---|
| パスが無い・使えない・開けない・63 を超えた・無くなった | 失敗のイベントを 1 回送り、`warn!` を残す。台本の残りとほかの見張りは続く |
| 見張りのスレッドを起こせない | `spawn_actor` の今の決まり（`error!` を残して panic）に従う |
| 見張りのスレッドが倒れた | `error!` `file_watch_thread_gone` を残し、今の見張りを全部 `NotFound` にする。その後の `Start` も `NotFound` にし、起こし直さない |
| 閉じ終わりが間に合わない | 「降ろすときと、フォルダを入れ替えるとき」の時間切れのとおり |
| SHIORI がエラーを返した | 今の決まりのまま（エラー応答は返事なし、輸送の失敗は故障の終了） |

### Monitoring

| 出来事 | 記録 | 出す所 |
|---|---|---|
| 始めた・置き換えた・解いた（9.1） | `info!` `file_watch_started`・`file_watch_replaced`・`file_watch_released`（ゴースト・パス・待ち時間・理由） | WatchBook |
| 失敗した（9.2） | `warn!` `file_watch_failed`（席・ゴースト・パス・理由・OS のエラー番号） | FileWatchLine |
| 外部扱いを断った（9.3） | `warn!` `script_tag_refused`（今の `NoUserBreakCueSink` と同じ欄） | FileWatchCueSink |
| 送らなかった（4.12・7.13） | `warn!` `file_watch_event_not_steady`・`file_watch_not_sent`、交代モードは今の `ghost_swap_event_withheld` | KanadeFileWatch・FileWatchLine |
| 変化を送った | `debug!` `file_watch_event_sent`。回数が多いので `info!` にしない | KanadeFileWatch |

### Documents

- `doc/compat-architecture.md` §8: A1〜A17 と B1 の決めと根拠、W6・W8・W9 の限界、改行を含む `--async` の扱い（要件 4.14）、属性だけの変化を知らせないこと。
- 網羅台帳: 目録に 4 項目が在れば、状態・担当・根拠の URL を書く。無ければ `ukadoc-catalog-refresh` が行を足すときに書く。
- 担当の列挙の説明に、2 つのタグの ukadoc の URL を書く。

## Testing Strategy

### Unit Tests

1. **`batch_tests.rs`**（10.1）: 待ち時間の経過・数え直し・3 倍の打ち切りと次のまとまり・待ち時間 0・いちばん大きい長さを、作った時刻で確かめる。`file_kind` の 4 通り（2.4・2.5）。
2. **`path_key_tests.rs`**（1.6・4.7・5.5）: 区切り・大小・末尾・`.` と `..`・相対と絶対の組が同じ鍵になる。別の名前は違う鍵になる。使えない文字列を断る。
3. **`book_tests.rs`**: 置き換えで前の変化が消える（1.5・7.3）、2 つの持ち主（1.7・7.8）、63 か所と 64 か所・同じ置き場は 1 か所（5.6・5.7）、`notfound` の後に前の指定が残らない（5.10）、解いた後に知らせが出ない（7.1・7.4）、入れ替え中に開いた見張りが `notfound` になる（7.12）。
4. **`book_events_tests.rs`**: 記録の読み方の表の全部の升（2.1〜2.3・2.6・2.7）、あふれ（2.9）、返事まで溜めて 1 回（3.6）、見張りごとの待ち（3.7）、無くなったときの列と順・無かったファイルの場合・返事待ちとの重なり（5.8）、`Baseline` と `Rescanned` の前の記録の溜めと順、始まる前に置き場が無くなったときは `notfound` だけ（5.5）。
5. **`file_watch_cue_tests.rs`**: 引数の読み（1.10・1.11・3.4・5.4）、外部扱いで `Refused` だけが出て台本が続く（6.1・6.3）、MCP は通る（6.5）、外部扱いの解除は通る（6.6）。
6. **置き場の決まっていなかった要件**: 読むだけでは知らせない（2.8・`service_tests.rs`）。断っても前の見張りが続く（6.2・`line_tests.rs`）。シェルとバルーンの切り替えと読み直しの後も続く（7.6・`desk_tests.rs`）。見張りが無ければスレッドが起きない（8.1・`desk_tests.rs`）。始めた・置き換えた・解いた・失敗したの記録（9.1・9.2・`book_tests.rs` と `line_tests.rs`）。
7. **`schedule/file_watch_tests.rs`**: 出どころの欄（4.8・6.4）、空の返事（4.10）、台詞の置き換え（4.9）、失敗の台本が今の台詞の後に始まる・話していなければすぐ（5.11）、`notauthorized` の返事が列を通っても外部扱いのまま（6.4）、終了と切り替えの保留中は送らない（4.12）、選択肢とクリック待ちの間は送る（4.11）。

### Integration Tests

1. **`dir_io_tests.rs`・`service_tests.rs`**（10.3）: `target\test-roots\` の本物のフォルダで、作成・更新・削除・名前の変更・直下の変化が届く。W1〜W6・W8〜W10 を 1 つずつ確かめる（W7 は `path_key_tests.rs`、W11 は切り離せるネットワークの場所が在るときに手で確かめる）。待ちは今の決まりどおり上限を長く取る。
   - **止まった手伝い**（`helper_tests.rs`・`service_tests.rs`）: 仕事を止めておけるテスト用の差し込み口で、手伝いが 1 本詰まっても、ほかの置き場の知らせが届き、`release` が上限より前に戻ることを確かめる。8 本を超える仕事が列で待つこと、`far` の置き場で記録の順が変わらず、次の読みが済んでも待ちが空回りしないこと、同じ場所を開き直した後に古い仕事の結果が当たらないことも確かめる。
2. **寿命**: 読みの途中で閉じる・フォルダを消してから閉じる・何度も始めて閉じることを、`Pending` のまま落とす経路も含めて回す。閉じた後に `rename` が通ることを見る。
3. **`line_tests.rs`・`desk_tests.rs`**: 偽の `WatchHandle` で、名前と Reference（4.2〜4.7・5.2・5.3）、改行と NUL を含む `--async`（4.14）、古い持ち主の知らせを捨てる、知らせが UI の線に在るまま解く・置き換えると届かない（7.1・7.3）、スレッドが倒れると全部が `NotFound` になる（5.1）、交代モードで変化だけを止める（7.13）、4 本の降ろす道のそれぞれで `Release` か終わりの頼みが 1 回出る（7.4・7.5）、返事が来ないとき 2 秒の上限で戻ることを確かめる。
4. **インストール**: 偽の `FileWatchCloser` で、入れ替えの前に 1 回呼ばれ、新しい物では呼ばれない。見張っているゴーストの隣で上書きが成功し、`deleted` と `notfound` が届く（7.10・7.12）。
5. **`file_watch_event_test.rs`**（`areka-ghost`）: `KanadeMsg::FileWatch` を直に送る。起動の挨拶の間に届いた知らせが送られる（4.13）。変化の返事が今の台詞を置き換える（4.9）。失敗の返事が挨拶を切らない（5.11）。
   - **`file_watch_session_tests.rs`**（`areka`）: タグから返事の再生までを通す。起こし直した後に、前の見張りの知らせが届かない（7.5）。`areka-ghost` は `areka-session` を知らないので、通しのテストはここに置く。
6. **今あるテスト**: 担当の表・制限の表・受け口の数のテストを新しい期待に直す。ほかの 4 つの制限の期待は変えない（8.3・8.4・9.4）。`actor.rs` から移した檻のテストは変えずに通る。

### 実機の確かめ（10.7）

クローディアを 2 回目以降の起動で動かし、Claude Code のセッションの開始と返事待ちに声をかけること、ゴーストを切り替えた後に声をかけないことを見る。見張りの間に何も起きないとき、スレッド `file-watch` の CPU 時間が増えないことも見る（8.2）。

## Security Considerations

- 外から来た台本は受け口で断り、見張りの表まで届かない。断ったパスが在るかどうかは、失敗のイベントにも記録にも出さない。
- 見張りは変化があったことだけを知らせる。ファイルの中身は読まない。
- パスは利用者の手元の情報なので、記録は手元のログにだけ残し、外へ送らない。
