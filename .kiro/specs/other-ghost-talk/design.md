# 設計書: other-ghost-talk

## Overview

**Purpose**: 同時に起きているゴースト同士が、台本の `\![raiseother]`・`\![notifyother]` でイベントを送り合い、`\![set,otherghosttalk]` で隣のゴーストの喋りを知らされるようにする。送れなかった相手があれば、送り手へ `OnRaiseOtherFailure`・`OnNotifyOtherFailure` が届く。

**Users**: 2 体以上のゴーストを起こして使う利用者と、ゴースト同士の掛け合いを書くゴーストの作者。

**Impact**: 今の areka では 3 つのタグに担当が無く、利用者から見るとタグが消えたのと同じになっている。本 spec は「台本の受け口 → UI のスレッドで宛先を引く → 受け手の kanade へイベントを送る → 返事を再生する」の道を足す。イベントを投げて台本が返ったら再生する、という今の仕組みは変えない。ゴースト同士のやり取りを判断して止めたり並べ替えたりする仕組みはベースウェアに足さない（交代モードの待ち行列の並びだけは要件 4.4 のとおり変える）。

### Goals

- `\![raiseother]`・`\![notifyother]` で名指しした起きているゴーストへ、GET または NOTIFY でイベントを届ける（1 体・バイト値 1 区切りの複数・`__SYSTEM_ALL_GHOST__`）。
- 送れなかった宛先を 1 つのタグごとにまとめ、送り手へ失敗のイベントを 1 回送る。理由には受け手の SHIORI が返した状態の番号を載せる。
- `\![set,otherghosttalk]` を書いたゴーストへ、ほかのゴーストが窓で喋り始める直前・喋り終えた後に `OnOtherGhostTalk` を届ける。長い台本でも UI のスレッドを止めない。
- 交代モードで、話しかけられた隠れているゴーストの返事を待ち行列の先頭側へ置く。
- 台本の検査・網羅の台帳・`doc/COMPAT_ARCHITECTURE.md` §8 をそろえる。

### Non-Goals

- UUID での宛先（名前に一致しない宛先として `notfound` にする）。
- `\![timerraiseother]`・`\![timernotifyother]`・`\![raiseplugin]`・`\![notifyplugin]`・`OnOtherGhostVanished`・`\![set,othersurfacechange]`。
- `OnOtherGhostTalk` の Reference2 の `communicate`・`remote`・`plugin-script`・`plugin-event`。
- 失敗の理由 `timecritical`・`passivemode`・`inductionmode`・`minimized` の出どころ。
- 置き場（目録）のゴーストを名前で引く決まり（`ghost-call` の持ち物）。
- ゴースト同士の言い合いを止める仕組み（止めるのは SHIORI の側）。

## Boundary Commitments

### This Spec Owns

- 台本の受け口 `OtherGhostCueSink`: 3 つのタグの受け取りと、トークが窓で始まった・終わった知らせを、席ごとの線で UI のスレッドへ運ぶこと。
- 席ごとの `otherghosttalk` の値（`TalkNoticeMode`）と、その寿命（起動・切り替え・SHIORI の読み直しで `Off` に戻る）。
- 起きているゴーストからの宛先の引き方（`descript.txt` の `name` の字面の比べ・同じ名前の 2 体の選び方・`__SYSTEM_ALL_GHOST__`）。
- 1 つのタグの結果をまとめる控え（`PendingTag`）と、失敗のイベントの Reference の組み立て。
- kanade の新しい口 `KanadeMsg::OtherGhostEvent` と、その結果 `OtherGhostOutcome`（状態の番号を運ぶ）。
- kanade の SHIORI の往復で、エラー応答の状態の番号を `ShioriFailure::Status` に残すこと。areka-shiori-client の NOTIFY の応答の読み取り。
- トークの「喋ったこと」の中身 `SpokenTalk`（翻訳の後の台本・元のイベント・種類・中断の印）を kanade が組み、`TalkMeta` に載せること。
- `OnOtherGhostTalk` の配り（受け手の絞り・Reference0〜5）。
- 交代モードの待ち行列の「返事の列」（`TalkSender::Ghost` の開始を先頭側へ置く）。
- 失敗のイベントの返事を、送り手の今の台本の後に再生する決まり（kanade の待ちの列へ入れる）。
- 網羅の台帳の 6 行・`doc/shiori/fragments/events/` の 3 行の照合・`doc/COMPAT_ARCHITECTURE.md` §8 の記録。

### Out of Boundary

- 周りへの知らせ（`OnOtherGhostBooted` ほか）の受け手の絞り方そのもの。本 spec は `other_ghost_notice::recipients` を呼ぶだけで、決まりは変えない。
- 交代モードの「順番待ちの間は時刻のほかのイベントを送らない」決まり（`ghost_swap::withhold_event`）。本 spec は raiseother・notifyother の送り口でこの問いを呼ばないだけで、問いの中身は変えない。
- 自分宛ての `\![raise]`・`\![notify]`（`ScriptRaiseCueSink`・`schedule/script_raise.rs`）の振る舞い。
- kanade の実行状態（`status.rs` の `ExecutionState`）の出どころ。
- dispatcher（`crates/areka-ghost/src/dispatcher.rs`）と交代モードの門（`ghost_swap/gate.rs`）の作り。本 spec は今の `begin_talk` と受け口の複製の落ちる時を使うだけ。
- `ghost_session.rs`・`areka-session` の `bindings.rs`・kanade の `schedule/resources.rs`（同じウェーブの別の spec が触る）。

### Allowed Dependencies

- 依存の向き: `areka-talk` → `areka-shiori-client` → `areka-kanade` → `areka-runtime` → `areka-session`。下の層から上の層を参照しない。
  - `areka-talk`: `SpokenTalk`・`HeardEvent`・`SpokenKinds` の型だけを持つ（kanade も UI も参照する）。
  - `areka-kanade`: `areka-talk`・`areka-shiori-client`・`areka-actor` に頼る。
  - `areka-runtime`: 受け口は `areka-kanade` の再公開（`areka_kanade::talk`）と `dola` に頼る。
  - `areka-session`: 受け口の型・kanade の口・`areka-placement` の席の表に頼る。
- 使う既存の部品: `other_ghost_notice::recipients`・`ghost_swap::{withhold_event, displayed_seat}`・`seat_ghost_name`・`GhostSeatNames`・`GhostSeatMap`（`put_in_seat_map` ほか）・`GhostSeatForgetters`・`areka_actor::{reply_channel, ReplySender, ReplyReceiver}`・`TickWaker`・kanade の `WaitQueue`。
- 依存のクレートは足さない。

### Revalidation Triggers

- `KanadeMsg::OtherGhostEvent`・`OtherGhostOutcome`・`EventId::OtherGhost` の形を変えたとき（受け手の結果の読み方が変わる）。
- `TalkMeta` の `heard`・`spoken`・`kinds` の欄、または `SpokenTalk` の欄を変えたとき（`OnOtherGhostTalk` の Reference が変わる）。
- `ShioriFailure::Status` と、状態を読む NOTIFY の口を変えたとき（翻訳の `read_reply`・`ShioriFault::from_failure` ほか、`ShioriFailure` を読む所すべて）。
- `Board` の待ち行列の並び（返事の列）を変えたとき（`resident-ghost-rotation` の決まり）。
- `other_ghost_notice::recipients` の絞りを変えたとき（受け付けられない席の扱いが変わる）。
- Reference2 の種類の出どころを足す spec（`balloon-communicatebox`・`sstp-receive`）が着地したとき（`SpokenKinds` に印を足す）。
- 実行状態の出どころが着地したとき（`FailureReason` に理由を足す）。

## Architecture

### Existing Architecture Analysis

- 台本の `\![…]` は、名前つきの荷物（`CueCommand::Custom`）として受け口まで運ばれ、受け口が名前で担当を選ぶ。`\!` の名前の表（`consumer_ledger.rs` の `CANONICAL_ROWS`）に行が無い命令は、台本の検査が「担当の無い命令」と報告する。
- 受け口は、トークごとに複製され（`clone_box`）、dispatcher の `play` で `begin_talk(talk_id, origin, &meta)` を受ける。`play` は交代モードの門を通った開始でだけ呼ばれ、門で捨てられた開始では呼ばれない。複製は、台本が最後まで進んだとき・`Close` で止められたときに落ちる（`areka-sakura` の `drive.rs`）。
- 台本から UI のスレッドへ頼みを運ぶ形は `CallCueSink` → `CallRx`（起動ごとに新しい線を作り、`bind_pending_switch_lines` で席の表へ移す）。毎フレーム Input の段で汲む。
- 周りのゴーストへ配る形は `other_ghost_notice.rs`（起きた順・受け付けられない席を外す）。
- kanade は SHIORI のエラー応答（400・500）を GET なら 204、NOTIFY なら完了に畳む（`round_trip_request`）。areka-shiori-client の NOTIFY は応答を読まない。
- kanade は始めたトークの元のイベント（`SourceEvent`）を、応答から再生の開始までしか持たない。`TalkMeta` に元のイベントの欄は無い。
- 再生中に返った台本で今のトークを置き換えるかは `events::value_replaces_active_talk` の 1 か所で決める。置き換えない出どころの台本は捨てている。後で再生する台本の列（`WaitQueue`）は SSTP の `nobreak` と post が使う。
- 交代モードの待ち行列（`Board.queue`）は後ろへ足すだけで、先頭側へ置く口が無い。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph SenderGhost
        SakuraA[sakura drive A]
        SinkA[OtherGhostCueSink A]
        KanadeA[kanade A]
    end
    subgraph UiThread
        Line[other ghost line per seat]
        Raise[raise path and pending tags]
        Notice[talk notice distribution]
        Board[rotation board]
    end
    subgraph ReceiverGhost
        KanadeB[kanade B]
        ShioriB[SHIORI B]
        DispatcherB[dispatcher B]
    end
    SakuraA --> SinkA
    SinkA --> Line
    Line --> Raise
    Line --> Notice
    Raise --> KanadeB
    Notice --> KanadeB
    KanadeB --> ShioriB
    KanadeB --> Raise
    KanadeB --> DispatcherB
    DispatcherB --> Board
    Raise --> KanadeA
```

**Architecture Integration**:

- 選んだ形: 受け口 → 席ごとの線 → UI のスレッドの系 → 受け手の kanade。`\![call,ghost]`（`CallCueSink`・`CallRx`）と周りへの知らせ（`other_ghost_notice.rs`）の 2 つの前例を組み合わせた形。
- 喋りの知らせは dispatcher の受け口で取る（ギャップ分析の案 B）。中身は kanade が `TalkMeta` に載せる。取った時と中身を後から結ぶ控えは作らない。
- 新しい部品の理由:
  - `OtherGhostCueSink`: 3 つのタグと喋りの始まり・終わりを、同じ線で順に運ぶ。同じゴーストの中では、`\![set,otherghosttalk]` と、そのゴーストのその後のトークの知らせの順が崩れない。別のゴーストの設定と喋りは別の線を通るので、同じフレームに届いた分の前後は席の順で決まる（別々のスレッドで同時に起きたことなので、順の約束は置かない）。
  - `KanadeMsg::OtherGhostEvent`: 許可表の外の名前を、送り手の台本の番号で捨てずに受け、状態の番号つきの結果を返す口。今の `RaiseEvent`（許可表の名前だけ・結果に番号が無い）と `ScriptRaise`（自分宛て・番号で捨てる）では足りない。
  - `SpokenTalk`: 「窓に出た台本」と元のイベントを、受け口がトークの始まりに受け取れるようにする。
- 守る前例: 席の表（`GhostSeatMap`）・席の後始末（`GhostSeatForgetters`）・Input の段での汲み取り・`recipients`・`withhold_event`・kanade の純粋な運行表と殻の分け方（`actor_sstp.rs` と同じ形）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI のスレッド | bevy_ecs（ワークスペースのピン）・`wintf::ecs::Input` の段 | 席ごとの線を汲む・宛先を引く・結果を待つ・知らせを配る | 新しい依存なし |
| 台本の再生 | `dola::cue`（`CueSink`）・`areka-ghost` の `BootCueSink` | 3 つのタグと喋りの始まり・終わりの受け取り | 既存の trait を実装するだけ |
| アクター | `areka-actor`（`reply_channel`） | kanade の結果を 1 回だけ返す | `reload.rs` の `AwaitingDestroy` と同じ使い方 |
| SHIORI の口 | `areka-shiori-client` | NOTIFY の応答の状態を読む | GET と同じ判定 |
| 共有 | `std::sync::Arc`・`AtomicBool` | 台本と Reference を写さずに配る・中断の印 | 標準ライブラリ |

## File Structure Plan

### Directory Structure

```
crates/
├── areka-talk/src/
│   └── spoken.rs                         # 新: SpokenTalk・HeardEvent・SpokenKinds（喋った中身の型）
├── areka-shiori-client/src/
│   └── client.rs                         # 変更: 状態を読む NOTIFY の口を足す（今の NOTIFY は変えない）
├── areka-kanade/src/
│   ├── other_ghost.rs                    # 新: OtherGhostEvent・OtherGhostOutcome・OtherGhostId（口の型）
│   ├── actor_other_ghost.rs              # 新: 殻の側の受理の判定と結果の返信（actor_sstp.rs と同じ形）
│   └── schedule/
│       ├── other_ghost.rs                # 新: 受けの判断・要求の組み立て・空の返事・送り手の印・失敗のイベントの返事の待ち
│       └── talk_spoken.rs                # 新: StartTalk の meta へ heard を載せ、出口で SpokenTalk を組む
├── areka-runtime/src/
│   └── other_ghost_cue.rs                # 新: OtherGhostCueSink と線の型 OtherGhostCue
└── areka-session/src/
    ├── other_ghost_line.rs               # 新: 席ごとの線と otherghosttalk の値・系の登録・後始末
    ├── other_ghost_target.rs             # 新: 宛先を引く（名前の比べ・同名の選び方・全員）
    ├── other_ghost_raise.rs              # 新: 受け手へ送る・1 つのタグの結果をまとめる・失敗のイベントを送る
    ├── other_ghost_failure.rs            # 新: FailureReason と失敗のイベントの Reference の組み立て（純粋）
    └── other_ghost_talk.rs               # 新: OnOtherGhostTalk の受け手の絞りと Reference0〜5
```

試験は各ファイルの兄弟に置く（`*_tests.rs`・`#[cfg(test)] #[path = …]`）。

### Modified Files

- `crates/areka-talk/src/lib.rs` — `spoken` のモジュールの宣言と再公開。
- `crates/areka-talk/src/meta.rs` — `TalkMeta` に `heard: Option<Arc<HeardEvent>>`・`kinds: SpokenKinds`・`spoken: Option<Arc<SpokenTalk>>` を足す。
- `crates/areka-shiori-client/src/client.rs` — 状態を読む NOTIFY の口 `notify_reading_status_with_headers` を足す（今の `notify_with_headers` は変えない）。
- `crates/areka-kanade/src/lib.rs` — `other_ghost`・`actor_other_ghost` のモジュールの宣言と再公開。
- `crates/areka-kanade/src/msg.rs` — `KanadeMsg::OtherGhostEvent`・`EventId::OtherGhost`・`as_str` の腕・`ShioriFailure::Status { status, detail }`。
- `crates/areka-kanade/src/actor.rs` — `KanadeMsg` から `Input` への腕・結果の返信の呼び出し・要求の名札の腕・送出の檻の腕（名前だけ検査）・往復の結果に畳んだ状態の番号を添える。
- `crates/areka-kanade/src/actor_sstp.rs` — 最初の返事の控え（`FirstReply`）に畳んだ状態の番号を添える。
- `crates/areka-kanade/src/request_origin.rs` — `of_event`・`base_of` の `OtherGhost` の腕。`SenderName::Ghost(Arc<str>)`・`Copy` を外す・`OriginWire.sender` を `Cow<'static, str>` に。
- `crates/areka-kanade/src/shiori/real.rs` — `map_error` が `ShioriError::Status` を `ShioriFailure::Status` へ写す・`ShioriBackend` に状態を読む NOTIFY の口を足し、`EventId::OtherGhost` の NOTIFY だけをそこへ送る。
- `crates/areka-kanade/src/schedule/mod.rs` — `route` の 2 つの腕（`Input::OtherGhostEvent`・空の返事）と、`step` の 2 つの呼び出し（`talk_spoken::stamp_heard` と `talk_spoken::seal`・`other_ghost::stamp_sender`）。
- `crates/areka-kanade/src/schedule/types.rs` — `Input::OtherGhostEvent`・`State.spoken`（封をした喋った中身の控え）。
- `crates/areka-kanade/src/schedule/events.rs` — 許可表に `OnRaiseOtherFailure`・`OnNotifyOtherFailure`、`value_replaces_active_talk` の除外に同じ 2 語（約 6 行・992 行の見込み）。
- `crates/areka-kanade/src/schedule/steady.rs` — 再生中の置き換えない出どころの台本の腕に、失敗のイベントを待ちの列へ入れる腕を 1 つ（`other_ghost::wait_reply` を呼ぶだけ・約 4 行）。
- `crates/areka-kanade/src/schedule/translate.rs` — 翻訳しない印で翻訳を飛ばした開始に `kinds.notranslate` を付ける。`read_reply` で `ShioriFailure::Status` を `Shiori` と同じ「元の台本で進む」腕で受ける。
- `crates/areka-kanade/src/schedule/user_break.rs` — 受けた中断で、今のトークの `SpokenTalk` に中断の印を付ける。
- `crates/areka-kanade/src/schedule/wait_queue.rs` — 列から始める開始に、`Waiting.source` から `heard` を載せる。
- `crates/areka-runtime/src/lib.rs` — `other_ghost_cue` のモジュールの宣言と再公開。
- `crates/areka-runtime/src/consumer_ledger.rs` — `CommandConsumer::OtherGhostSink` と 3 行（`raiseother`・`notifyother`・`("set","otherghosttalk")`）。
- `crates/areka-runtime/src/consumer_ledger_test_support.rs` — 3 行の見本。
- `crates/areka-runtime/src/script_restriction_tests.rs` — `probe_for` の腕。
- `crates/areka-session/src/lib.rs` — 5 つの新しいモジュールの宣言。
- `crates/areka-session/src/runtime_boot.rs` — `runtime_sinks` の末尾に受け口を足し、受信端を `RuntimeLines` に入れ、`install_lines` で `other_ghost_line::hold` を呼ぶ。
- `crates/areka-session/src/switch_seat.rs` — `bind_pending_switch_lines` の中で `other_ghost_line::bind` を呼ぶ（1 行）。`hold_switch_lines` の引数は変えない。
- `crates/areka-session/src/ghost_call_progress.rs` — `register` の中で `other_ghost_line::register` を呼ぶ（1 行。`ghost_session.rs` を触らずに系を登録するため）。
- `crates/areka-session/src/ghost_swap/board.rs` — `Held` に `lane: Lane` を足し、`admit` で `TalkSender::Ghost` の開始を返事の列へ置く・`turn_due` で返事の列の先頭は居座りの待ち（`OCCUPANCY`）を飛ばす。
- `crates/areka-session/src/ghost_swap/gate.rs` — 返事の列へ入れた開始を `ghost_swap_answer_queued` に記録する（記録だけ。Board は名前を知らないため、ほかの入れる時の記録と同じく門に置く）。
- `crates/areka/src/mcp/check_script_judge_tests.rs` — `ordinary_script_reports_only_the_raise_nobody_handles` の期待を直す（`\![raiseother]` は担当のある命令になる）。
- `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` — `runtime_sink_of` の腕・`reached()`・数（12 → 13）。
- `doc/ukadoc-coverage/ledger/sakura-script.toml`・`doc/ukadoc-coverage/ledger/shiori.toml` — 6 行（owner・present・未対応の注記）。`doc/ukadoc-coverage/report/` は作り直す。
- `doc/shiori/fragments/events/10.send_failure.toml`・`doc/shiori/fragments/events/28.other.toml` — ukadoc と照合し、違えば直す。
- `doc/COMPAT_ARCHITECTURE.md` §8 — areka の決めの記録を末尾へ足す。

### 同じウェーブ（C43）との重なり

| spec | 相手が触る所 | 重なり |
|---|---|---|
| `shell-hover-animation` | `areka-input`・`areka-parsers`・`areka-seriko` | 0 |
| `window-snap` | `areka-placement`・`areka-runtime` の `move_cue.rs`・`frame.rs`・`frame/` | 0（`areka-runtime` の `lib.rs`・`consumer_ledger.rs` は本 spec が触り、相手は触らない約束） |
| `taskbar-thumbnail` | `crates/areka/src/{taskbar_button,bindings}.rs`・`wintf` | 0 |
| `scope-currentmonitor-property` | `areka-session` の新しいファイル・`ghost_session.rs`・`bindings.rs`・`crates/areka/src/mcp/get_property_tests.rs` | 0（本 spec は `ghost_session.rs`・`bindings.rs` に触らない。`areka-session` の `lib.rs` は本 spec が触り、相手は触らない約束） |
| `version-info-menu` | `areka-reactor`・`crates/areka/src/menu/`・kanade の `schedule/resources.rs` | 0（本 spec は `resources.rs` に触らない） |

網羅の台帳は別々の行、`doc/COMPAT_ARCHITECTURE.md` §8 は末尾への追記で、許された重なりに当たる。

棚卸57の見積もりとの差:

- 足したファイル: `crates/areka-shiori-client/src/client.rs`・`crates/areka-session/src/ghost_swap/board.rs`（要件の議論で加えた 2 つ）、`crates/areka-talk/src/{lib,meta}.rs`、kanade の `actor_sstp.rs`・`shiori/real.rs`・`schedule/{translate,user_break,wait_queue}.rs`、`crates/areka-session/src/ghost_call_progress.rs`、`crates/areka-runtime/src/{consumer_ledger_test_support,script_restriction_tests}.rs`、`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`。どれも同じウェーブの 5 本の触るファイルに無い。
- 外したファイル: `crates/areka-session/src/{ghost_seats,other_ghost_notice,ghost_session_handle,ghost_switch_notice}.rs`・kanade の `change.rs`（今の関数を呼ぶだけで、変えずに済む）。
- 次のウェーブ（C44）の `mouse-hover-event`・`end-task-helper-tree`・`window-timed-directives` は、本 spec が触る kanade の `msg.rs`・`schedule/{events,mod}.rs`・`consumer_ledger.rs` の着地を待つ（棚卸57のとおり）。

### 1,000 行の手前のファイル

| ファイル | 今 | 足す見込み | 後 |
|---|---|---|---|
| `schedule/events.rs` | 986 | 名前 2 つの許可と除外（約 6 行） | 約 992 |
| `schedule/steady.rs` | 927 | 腕 1 つ（約 4 行） | 約 931 |
| `actor.rs` | 896 | 腕 4 つと返信の呼び出し（約 25 行。判定と結果の写しは `actor_other_ghost.rs`） | 約 921 |

組み立ての関数・判断はすべて新しいファイルに置く。

## System Flows

### `\![raiseother]` の往復と失敗のイベント

```mermaid
sequenceDiagram
    participant SinkA as Sink A
    participant Ui as UI thread
    participant KB as kanade B
    participant SB as SHIORI B
    participant KA as kanade A
    SinkA->>Ui: Send raiseother targets event refs level
    Ui->>Ui: resolve targets in boot order
    Ui->>KB: OtherGhostEvent GET with reply
    Ui->>Ui: push PendingTag with failures known now
    KB->>SB: GET event Sender A sakura name
    SB-->>KB: 200 script or 204 or 4xx 5xx
    KB-->>Ui: OtherGhostOutcome
    KB->>KB: start or replace talk of B
    Ui->>Ui: poll PendingTag each frame
    Ui->>KA: OnRaiseOtherFailure when any failure
    KA->>KA: play reply after current talk
```

- 宛先の引き方と、その場で決まる失敗（`notfound`）は、線を汲んだフレームで決まる。受け手の結果を待つ宛先が無ければ、同じフレームで失敗のイベントを送る。
- 受け手の結果は、毎フレーム `try_recv` で覗く。待つ長さに上限は置かない。受け手の kanade は SHIORI の往復の待ちの上限（`AREKA_SHIORI_REQUEST_TIMEOUT_MS`）で必ず結果を返し、kanade が終われば返信端が落ちて `ReplyError` になる（要件 3.8）。
- 送り手の台本の再生は、どの段でも待たない（要件 1.9）。

### 喋りの知らせ（`OnOtherGhostTalk`）

```mermaid
sequenceDiagram
    participant KA as kanade A
    participant DA as dispatcher A
    participant SinkA as Sink A copy
    participant Ui as UI thread
    participant KB as kanade B
    KA->>KA: seal SpokenTalk at step exit
    KA->>DA: StartTalk with meta spoken
    DA->>DA: gate admits or holds
    DA->>SinkA: begin_talk with meta
    SinkA->>Ui: Began spoken
    Ui->>KB: OnOtherGhostTalk to before listeners
    Note over DA,SinkA: talk plays then ends or is closed
    SinkA->>Ui: Ended spoken on drop
    Ui->>KB: OnOtherGhostTalk to after listeners
```

- 交代モードで門に持たれた開始は `begin_talk` を受けないので、順番を待つ間は喋り始めたことにならない（要件 6.4）。門で捨てられた開始は、始まりも終わりも知らせない。
- 中断の印は、kanade が利用者の中断を受けた時点（`Close` を頼む前）に `SpokenTalk` へ付く。受け口の複製が落ちるのは `Close` の後なので、`Ended` を受けた UI は印を読める。結び付けの控えも 1 フレームの遅れも要らない。

### 1 つのタグの控えの状態

```mermaid
stateDiagram-v2
    [*] --> Collecting
    Collecting --> Settled: every target settled
    Collecting --> Dropped: sender seat ends or rebinds
    Settled --> Sent: failures exist and sender accepts
    Settled --> Withheld: failures exist and sender unacceptable
    Settled --> Done: no failure
    Sent --> [*]
    Withheld --> [*]
    Done --> [*]
    Dropped --> [*]
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | raiseother を名前の一致する受け手へ GET | OtherGhostCueSink・OtherGhostTarget・OtherGhostRaise・kanade OtherGhostEvent | `OtherGhostCue::Send`・`resolve`・`KanadeMsg::OtherGhostEvent` | raiseother の往復 |
| 1.2 | notifyother を NOTIFY で | 同上 | `OtherGhostVerb::Notify`→`ShioriMethod::Notify` | 同上 |
| 1.3 | バイト値 1 区切りの複数 | OtherGhostTarget | `resolve` が `\u{1}` で割り、書いた順に返す | 同上 |
| 1.4 | `__SYSTEM_ALL_GHOST__` は送り手を除く全員 | OtherGhostTarget | `recipients(world, &[sender])` | 同上 |
| 1.5 | 起きているゴーストの `name` の字面・同名は表示中か起きた順の先頭 | OtherGhostTarget | `GhostSeatNames.name`・`displayed_seat` | 同上 |
| 1.6 | 自分の名前は送らず失敗にも含めない | OtherGhostTarget | `Target::Myself`（debug） | 同上 |
| 1.7 | 一致しない・UUID の形は notfound | OtherGhostTarget・OtherGhostFailure | `Target::Missing`→`FailureReason::NotFound` | 同上 |
| 1.8 | イベント名が無いタグは送らない | OtherGhostCueSink | `other_ghost_cue_no_event`（warn） | — |
| 1.9 | 返事を待たない | OtherGhostCueSink・OtherGhostRaise | 線へ送るだけ・結果は UI が覗く | 同上 |
| 2.1 | GET の返事を受け手の窓で再生 | kanade schedule::other_ghost | 応答は今の `on_shiori_reply` へ | 同上 |
| 2.2 | NOTIFY の返事は捨てる | kanade schedule::other_ghost | `ShioriCall::Notify` | — |
| 2.3 | 名前で絞らない | kanade actor（送出の檻） | `EventId::OtherGhost` は名前の空・制御文字だけを見る | — |
| 2.4 | Sender＝送り手の本体側名・SenderType＝`internal,raise` | kanade request_origin・shiori real | `OtherGhostId.from`・`ScriptOrigin::RAISE` | — |
| 2.5 | external の台本からは external | OtherGhostCueSink・kanade | `begin_talk` の `origin.is_external_treated()`→`level` | — |
| 2.6 | 受け手の今の台本を置き換える | kanade（既定の置き換え） | ラベル `OTHER_GHOST_ORIGIN` は除外に入れない | — |
| 2.7 | 達していないタグは送らない | OtherGhostCueSink | cue の発火でだけ送る | — |
| 2.8 | 送り手の台本が変わっても捨てない | kanade schedule::other_ghost | トークの番号を見ない | — |
| 3.1 | raiseother の失敗で OnRaiseOtherFailure を 1 回 | OtherGhostRaise・OtherGhostFailure | `PendingTag`→`KanadeMsg::RaiseEvent` | 控えの状態 |
| 3.2 | notifyother の失敗で OnNotifyOtherFailure | 同上 | 同上 | 同上 |
| 3.3 | Reference0〜3 以降 | OtherGhostFailure | `failure_references` | — |
| 3.4 | 複数の失敗を 1 回にまとめる | OtherGhostRaise・OtherGhostFailure | `PendingTag.slots` の順 | 同上 |
| 3.5 | 見つからない＝notfound | OtherGhostFailure | `FailureReason::NotFound` | — |
| 3.6 | raiseother の 204・エラーは状態の番号 | kanade（状態の番号を残す）・OtherGhostFailure | `OtherGhostOutcome::Declined{status}`・`ShioriFailure::Status` | raiseother の往復 |
| 3.7 | notifyother のエラーは番号・200/204 は成功 | shiori-client・kanade | NOTIFY の応答の読み取り・`Declined` は 400 番台と 500 番台だけ | 同上 |
| 3.8 | 落ちた・終わった＝notfound と記録 | OtherGhostRaise | `OtherGhostOutcome::Failed`・`ReplyError` | 同上 |
| 3.9 | 全員で 0 体なら失敗を送らない | OtherGhostTarget・OtherGhostRaise | `other_ghost_no_recipient`（debug） | — |
| 3.10 | 実行状態の理由を後で載せられる形 | OtherGhostFailure | `FailureReason` と判定の 1 か所 `reason_of` | — |
| 3.11 | 送り手が受け付けられない席なら送らず記録 | OtherGhostRaise | `other_ghost_failure_withheld`（info） | 控えの状態 |
| 3.12 | 失敗のイベントの返事は今の台本の後 | kanade events・steady・schedule::other_ghost | `value_replaces_active_talk` の除外・`wait_reply`→`WaitQueue` | raiseother の往復 |
| 4.1 | 受け付けられない席は送らず notfound | OtherGhostTarget | `Target::Unacceptable` | — |
| 4.2 | 全員のときは入れず数えない | OtherGhostTarget | `recipients` | — |
| 4.3 | 隠れて順番待ちのゴーストへも送る | OtherGhostRaise | `withhold_event` を呼ばない | — |
| 4.4 | 隠れているゴーストの返事を待ち行列の先頭側へ | kanade schedule::other_ghost・Board | `TalkSender::Ghost`・`Lane::Answer` | — |
| 4.5 | 隠れている送り手を止めない | OtherGhostCueSink | 席の見え方を見ない | — |
| 4.6 | 待っていた台本を返事と入れ替えて捨てる | Board | `admit` の入れ替え・`ghost_swap_answer_queued` と dispatcher の `talk_held_superseded` | — |
| 4.7 | 204 なら待ち行列を変えない | kanade（開始が出ない） | — | — |
| 4.8 | notifyother は待ち行列を変えない | kanade（NOTIFY は開始を出さない） | — | — |
| 5.1 | 席ごとの値・起動時は false | OtherGhostLine | `OtherGhostLink.notice = Off` | — |
| 5.2 | 4 つの値・true は after | OtherGhostCueSink・OtherGhostLine | `TalkNoticeMode::parse` | — |
| 5.3 | 不正な値は変えず warn | OtherGhostCueSink | `other_ghost_cue_bad_notice_mode` | — |
| 5.4 | 終了・切り替え・読み直しで false | OtherGhostLine | `bind`（新しい線と一緒に作り直す）・後始末 | — |
| 5.5 | ゴーストごとに別 | OtherGhostLine | 席の表の 1 項目 | — |
| 5.6 | 記憶に書かない | OtherGhostLine | 席の表（メモリだけ） | — |
| 6.1 | after の受け手へ起きた順に GET | OtherGhostTalk | `Ended`→`recipients`→`OtherGhostEvent` | 喋りの知らせ |
| 6.2 | before の受け手へ直前に | OtherGhostTalk・OtherGhostCueSink | `begin_talk`→`Began` | 同上 |
| 6.3 | 喋る側を遅らせない | OtherGhostCueSink | 線へ送るだけ | 同上 |
| 6.4 | 窓に出始めた・出し終えた時 | OtherGhostCueSink | dispatcher の `play` の `begin_talk`・複製の Drop | 同上 |
| 6.5 | Reference0〜5 | OtherGhostTalk・kanade talk_spoken | `SpokenTalk`・`talk_references` | 同上 |
| 6.6 | Reference2 の種類 | kanade talk_spoken・translate・user_break | `SpokenKinds`・`SpokenTalk::mark_broken` | 同上 |
| 6.7 | イベントの返事でなければ 3 と 5 は空 | kanade talk_spoken | `heard = None` | 同上 |
| 6.8 | 出どころを問わない | kanade talk_spoken | step の出口ですべての開始に `spoken` | 同上 |
| 6.9 | 自分へは送らない | OtherGhostTalk | `recipients(world, &[speaker])` | 同上 |
| 6.10 | 受け付けられない席・順番待ちへは送らない | OtherGhostTalk | `recipients`・`withhold_event` | 同上 |
| 6.11 | 連鎖を止めない | OtherGhostTalk・kanade | 何もしない | — |
| 6.12 | 204・空の台本は知らせない | kanade（開始が出ない） | — | — |
| 6.13 | 返事は受け手の今の台本を置き換える | kanade（既定の置き換え） | 2.6 と同じ | — |
| 6.14 | 終わり方を問わず after | OtherGhostCueSink | 複製の Drop（`Close` でも落ちる） | 同上 |
| 7.1 | 長さで切らない | 全体 | 上限を置かない・`Arc<str>` | — |
| 7.2 | 長い台本で画面を止めない | OtherGhostCueSink・OtherGhostTalk・kanade | UI のスレッドでは `Arc` の複製だけ | — |
| 7.3 | 記録 | 全体 | Error Handling の記録の表 | — |
| 7.4 | メッセージボックスを出さない | 全体 | 失敗のイベントだけ | — |
| 7.5 | 今の仕組みを変えない | 全体 | 受け手の SHIORI に送って返事を再生するだけ | — |
| 8.1 | check_script が報告しない | consumer_ledger | 3 行 | — |
| 8.2 | ほかの担当を変えない | OtherGhostCueSink | 名前と第 1 引数で自分の担当だけを選ぶ | — |
| 8.3 | 台帳の 6 行 | 文書 | `doc/ukadoc-coverage/ledger/` | — |
| 8.4 | fragments の照合 | 文書 | `doc/shiori/fragments/events/` | — |
| 8.5 | §8 の記録 | 文書 | `doc/COMPAT_ARCHITECTURE.md` | — |
| 8.6 | 2 体の試験 | 試験 | Testing Strategy | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| SpokenTalk 型 | areka-talk | 喋った中身と中断の印を運ぶ | 6.5, 6.6, 6.7, 6.14, 7.1, 7.2 | なし | State |
| NOTIFY の応答の読み取り | areka-shiori-client | NOTIFY のエラーの状態を Err にする | 3.7 | なし | Service |
| OtherGhostEvent の口 | areka-kanade | 他のゴーストからのイベントを受け、番号つきの結果を返す | 1.1, 1.2, 2.1〜2.8, 3.6〜3.8, 4.4, 4.7, 4.8 | SHIORI の往復（P0） | Service, Event |
| 状態の番号の保持 | areka-kanade | エラー応答の番号を畳む前に残す | 3.6, 3.7 | shiori-client（P0） | Service |
| SpokenTalk の封 | areka-kanade | すべての開始に `SpokenTalk` を載せる | 6.5〜6.8, 6.12, 6.14 | translate・user_break（P1） | State |
| 失敗のイベントの返事の待ち | areka-kanade | 送り手の今の台本の後に再生する | 3.12 | WaitQueue（P1） | State |
| OtherGhostCueSink | areka-runtime | 3 つのタグと喋りの始まり・終わりを線で運ぶ | 1.8, 1.9, 2.5, 2.7, 4.5, 5.2, 5.3, 6.2〜6.4, 6.14, 8.2 | dola・BootCueSink（P0） | Event |
| consumer_ledger の 3 行 | areka-runtime | 台本の検査に担当を知らせる | 8.1 | — | — |
| OtherGhostLine | areka-session | 席ごとの線・値・系の登録・後始末 | 5.1〜5.6 | GhostSeatMap（P0） | State |
| OtherGhostTarget | areka-session | 宛先を引く | 1.3〜1.7, 3.9, 4.1, 4.2 | recipients・GhostSeatNames（P0） | Service |
| OtherGhostRaise | areka-session | 送る・結果をまとめる・失敗を送る | 1.1, 1.2, 1.9, 3.1, 3.2, 3.4, 3.8, 3.9, 3.11, 4.3 | kanade の口（P0） | Service, State |
| OtherGhostFailure | areka-session | 理由と Reference の組み立て（純粋） | 3.3〜3.7, 3.10 | なし | Service |
| OtherGhostTalk | areka-session | OnOtherGhostTalk を配る | 6.1〜6.5, 6.9〜6.11 | recipients・withhold_event（P0） | Service |
| Board の返事の列 | areka-session ghost_swap | 隠れているゴーストの返事を先頭側へ | 4.4, 4.6 | dispatcher の門（P0） | State |
| 文書と台帳 | doc | 台帳・fragments・§8 | 8.3〜8.5 | — | — |

### areka-talk

#### SpokenTalk 型（`crates/areka-talk/src/spoken.rs`）

| Field | Detail |
|-------|--------|
| Intent | 窓に出た台本と、その元のイベント・種類・中断の印を、kanade から受け口と UI へ写さずに運ぶ |
| Requirements | 6.5, 6.6, 6.7, 6.14, 7.1, 7.2 |

**Responsibilities & Constraints**

- 中身は作った後に変えない。例外は中断の印（`AtomicBool`）だけで、kanade が立て、UI が読む。
- 台本は `Arc<str>` で 1 つだけ持ち、受け手の数だけ写さない。

**Contracts**: State [x]

```rust
/// 喋った台本が答えたイベント（OnOtherGhostTalk の Reference3・Reference5 の元）。
pub struct HeardEvent {
    pub id: Arc<str>,
    /// Reference をバイト値 1 で区切って並べた列。
    pub references: Arc<str>,
}

/// 喋りの種類のうち、トークを始める時に分かる印（`break` は中断の印で別に持つ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpokenKinds {
    /// MCP の `sakurascript` で送られた台本（`sstp-send,owned`）。
    pub sstp_send_owned: bool,
    /// 翻訳しない指定で翻訳を飛ばした台本（`notranslate`）。
    pub notranslate: bool,
}

/// 窓に出た台本 1 つ分の中身。
pub struct SpokenTalk {
    pub script: Arc<str>,
    pub heard: Option<Arc<HeardEvent>>,
    pub kinds: SpokenKinds,
    broken: AtomicBool,
}

impl SpokenTalk {
    pub fn new(script: Arc<str>, heard: Option<Arc<HeardEvent>>, kinds: SpokenKinds) -> Self;
    /// kanade が利用者の中断を受けた時に立てる（`Close` を頼む前）。
    pub fn mark_broken(&self);
    pub fn was_broken(&self) -> bool;
    /// Reference2 の語の並び（ukadoc の順: break → sstp-send → owned → notranslate）。
    pub fn kinds_wire(&self, ended: bool) -> String;
}
```

- `TalkMeta` に足す欄: `heard: Option<Arc<HeardEvent>>`（元のイベントが分かる所で kanade が載せる）・`kinds: SpokenKinds`・`spoken: Option<Arc<SpokenTalk>>`（kanade の step の出口で封をする）。`TalkMeta` は `PartialEq`・`Eq`・`Default` を導出しているので、`SpokenTalk` に `PartialEq`・`Eq` を手で書く（台本・heard・kinds で比べ、中断の印は比べない）。`HeardEvent` は導出でよい。
- Invariants: `spoken` が `Some` の開始では、`spoken.script` が `StartTalk.script` と同じ字面。

**Implementation Notes**

- Integration: `meta.rs` は欄を足すだけで、`TalkRunner`・`TalkSender` は変えない。
- Risks: `TalkMeta` を作る試験の支え（`Default`）はそのまま通る。`PartialEq` の手書きの漏れは試験で捕まえる。

### areka-shiori-client

#### NOTIFY の応答の読み取り（`client.rs`）

| Field | Detail |
|-------|--------|
| Intent | 他のゴーストへの NOTIFY だけ、応答の状態を読み、400・500・`ErrorLevel` つきを `Err(RequestError::Shiori(ShioriError::Status{..}))` にする |
| Requirements | 3.7 |

**Contracts**: Service [x]

- 今の `notify_with_headers` は変えない（応答を読まない）。`OnSecondChange`・`OnInitialize`・自分宛ての `\![notify]` ほか、今の NOTIFY の振る舞いと記録は 1 つも変わらない。
- 新しい口 `notify_reading_status_with_headers` を足す。応答の状態の行と `ErrorLevel` だけを判定し（400 番台・500 番台・`ErrorLevel` つきをエラーにする。`ErrorLevel` の扱いは GET と同じ）、Value は捨てる。応答の `Charset` を交渉の状態へ採らず、読めない応答で `error! shiori_response_unreadable` を残さない（`warn other_ghost_notify_unreadable` だけを残し、`Ok(())` として扱う）。
- kanade の `ShioriBackend` に同じ口を 1 つ足し、`handle_call` は `EventId::OtherGhost` の NOTIFY だけをこの口へ送る。
- Postconditions: 200・204・ほかの許容の状態は `Ok(())`。400 番台・500 番台・`ErrorLevel` つきは `Err(Status)`。GET の判定（400・500 だけ）は変えない。

**Implementation Notes**

- Integration: 新しい口を呼ぶのは kanade の `shiori/real.rs` の `EventId::OtherGhost` の NOTIFY だけ。ほかの NOTIFY は今の口のまま。
- Validation: SHIORI/2 と SHIORI/3 の両方の応答で、新しい口の 400・500・`ErrorLevel`・204・200・読めない応答の試験を足す（`client_tests.rs`・`client_shiori2_tests.rs`）。今の口が 400 の応答でも `Ok(())` のままで、Charset の交渉の状態も変わらないことを試験で固定する。
- Risks: `ShioriCall::Notify` はすべて `round_trip_request` を通る（設計の検証で確かめた）。

### areka-kanade

#### OtherGhostEvent の口（`other_ghost.rs`・`schedule/other_ghost.rs`・`actor_other_ghost.rs`）

| Field | Detail |
|-------|--------|
| Intent | 他のゴーストから届いたイベント（raiseother・notifyother・OnOtherGhostTalk）を受け、SHIORI へ送り、結果を 1 回返す |
| Requirements | 1.1, 1.2, 2.1〜2.8, 3.6〜3.8, 4.4, 4.7, 4.8, 6.1, 6.2, 6.13 |

**Responsibilities & Constraints**

- 受けの判断は `change::drop_reason`（相が Steady・終了と切り替えの保留が無い）と同じ。トークの番号は見ない（要件 2.8）。
- 名前の検査は空・空白だけ・制御文字だけ。許可表は見ない（要件 2.3）。Reference の改行と NUL は、今の `clean_references` が取り除いて `warn` を残す（断らない）。
- 応答の扱いは今の GET の応答と同じ道（`on_shiori_reply`）を通る。ラベル `OTHER_GHOST_ORIGIN` は置き換えの除外に入れないので、再生中なら今のトークを置き換える（要件 2.6・6.13）。空の台本の応答は何も始めない（`script_raise::on_empty_reply` と同じ扱い）。
- `from` が `Some` の GET の応答で始めるトークは、`meta.sender = TalkSender::Ghost(from)` にする（交代モードの返事の列の印）。

**Dependencies**

- Inbound: areka-session の OtherGhostRaise・OtherGhostTalk — イベントを送る（P0）
- Outbound: SHIORI の往復（`round_trip_request`）— 要求と応答（P0）
- Outbound: dispatcher — 返事の台本の開始（P0）

**Contracts**: Service [x] / Event [x]

```rust
/// 他のゴーストへ届けるイベント（送るのは UI のスレッド）。
pub struct OtherGhostEvent {
    pub id: String,
    /// 受け手の数だけ写さないよう、受け手どうしで共有する。kanade が自分のスレッドで String へ写す。
    pub references: Arc<[Arc<str>]>,
    pub method: ShioriMethod,
    /// Some: 送り手のゴーストの本体側名（`Sender` に使う・raiseother と notifyother）。
    /// None: areka が送る知らせ（OnOtherGhostTalk）。
    pub from: Option<Arc<str>>,
    pub level: SecurityLevel,
    pub reply: Option<ReplySender<OtherGhostOutcome>>,
}

/// 1 つの受け手での結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherGhostOutcome {
    /// GET: 中身のある台本が返った。NOTIFY: 200・204 ほかエラーでない状態。
    Delivered,
    /// GET: 中身のある台本が返らなかった（204・空の台本・エラー応答）。NOTIFY: 400 番台・500 番台。
    Declined { status: u16 },
    /// 受け手の kanade が受けられる相でなかった。
    NotAccepted,
    /// 受け手の SHIORI が返事をせずに失敗した・降ろされていた。
    Failed,
}

// msg.rs
KanadeMsg::OtherGhostEvent(OtherGhostEvent)
EventId::OtherGhost(OtherGhostId)

pub struct OtherGhostId {
    pub name: String,
    pub from: Option<Arc<str>>,
    pub level: SecurityLevel,
}
```

- 要求の出どころ（`RequestOrigin::of_event`）: `from` が `Some` なら `{ SenderName::Ghost(from), ScriptOrigin::RAISE.lowered_by(level) }`（`Sender`＝送り手の本体側名・`SenderType: internal,raise`・要件 2.4・2.5）。`None` なら `Static` と同じ `{ Areka, ScriptOrigin::GHOST }`。
- `Sender` の唯一の出どころ: `request_origin.rs` の `SenderName` に `Ghost(Arc<str>)` を足し、`SenderName`・`RequestOrigin` の `Copy` を外す（`Clone` は残す）。`OriginWire.sender` を `Cow<'static, str>` にする。線のヘッダ（`shiori/real.rs` の `headers_of`）と `actor.rs` の `shiori_request` の記録は、どちらも `RequestOrigin::of_event(..).wire()` の同じ値から `Sender` を取る。別の上書きの口（`sender_override` のような 2 つ目の出どころ）は作らない。`Copy` を外したことで要る `.clone()` は、コンパイラが示す所だけに足す。
- 試験: `OtherGhostEvent`（`from` が `Some`）の要求で、偽の SHIORI が受けた `Sender` と `shiori_request` の記録の `sender` が、どちらも送り手の本体側名になること（要件 2.4・7.3）。
- 結果の決め方（殻の側・`actor_other_ghost.rs`）:

| 受けの判断 | 最初の往復の結果 | GET の結果 | NOTIFY の結果 |
|---|---|---|---|
| 断った | — | `NotAccepted` | `NotAccepted` |
| 受けた | 中身のある台本 | `Delivered` | — |
| 受けた | 204・空の台本 | `Declined{204}` | `Delivered`（NOTIFY の 204） |
| 受けた | 畳んだエラー応答（番号 n） | `Declined{n}` | `Declined{n}` |
| 受けた | 完了（200） | — | `Delivered` |
| 受けた | `Failed`・`Unloaded` | `Failed` | `Failed` |

- 結果は、kanade が SHIORI の応答を受けた step の中で返す。返事の台本の再生を待たない。
- Ordering: 1 つの kanade の中では届いた順に 1 つずつ処理する（今のアクターの決まり）。

**Implementation Notes**

- Integration: `actor.rs` には `KanadeMsg` → `Input` の腕と、`actor_other_ghost::answer` の呼び出しだけを置く。判定と写しは `actor_other_ghost.rs` に置く（`actor_sstp.rs` と同じ形）。`EventId` に腕が増えるので、`as_str`・`of_event`・`base_of`・`execute_batch` の名札・`refuse_unless_allowed` の腕をコンパイラが求める。
- Validation: 運行表の純粋な試験（受けの判断・空の返事・送り手の印）と、殻の試験（偽の SHIORI で 200・204・空・400・500・失敗・断りの 7 通りの結果）。
- Risks: `actor.rs` が約 921 行になる。判定を新しいファイルへ出す約束を守る。

#### 状態の番号の保持（`msg.rs`・`shiori/real.rs`・`actor.rs`・`actor_sstp.rs`）

| Field | Detail |
|-------|--------|
| Intent | SHIORI のエラー応答の状態の番号を、今の畳み方を変えずに残す |
| Requirements | 3.6, 3.7 |

**Contracts**: Service [x]

- `ShioriFailure::Status { status: u16, detail: String }` を足す。`map_error` は `RequestError::Shiori(ShioriError::Status{status,..})` をこの腕へ、それ以外の `RequestError::Shiori` を今の `ShioriFailure::Shiori` へ写す。
- `round_trip_request` は `Shiori` と `Status` の両方を今どおり GET なら `NoContent`、NOTIFY なら `Notified` に畳む。畳んだときの番号（`Status` なら n、`Shiori` なら無し）を往復の結果に添え、殻の最初の返事の控え（`FirstReply`）がそれを持つ。添えた番号を読むのは `actor_other_ghost` だけで、ほかの道は今と同じに動く。
- 番号の無い畳んだエラー（解析できない応答など）は `Declined{204}` にし、`warn other_ghost_reply_unreadable` を残す。
- `ShioriFailure` に腕が増えるので、`Shiori` を名指しで読んでいる所をすべて `Shiori | Status` に直す。とくに翻訳（`schedule/translate.rs` の `read_reply`）は `round_trip_raw` を直に呼び、今は `Failed(ShioriFailure::Shiori(_))` だけを「元の台本で進む」にしている。ここを `Shiori(_) | Status { .. }` にしないと、`OnTranslate` に 400・500 を返すゴーストが喋るたびに故障の扱いになる（最後の `Failed(failure)` の腕があるので、コンパイラは知らせない）。`msg.rs` の `ShioriFault::from_failure` にも `Status` の腕を足す（`Shiori` と同じ種類）。
- 試験: `OnTranslate` が 400・500 を返しても元の台本で再生が進むこと（`translate` の運行表の試験）。`from_failure` の腕の試験（`msg_fault_tests.rs`）。

#### SpokenTalk の封（`schedule/talk_spoken.rs` ほか）

| Field | Detail |
|-------|--------|
| Intent | kanade が出すすべての `StartTalk` に、翻訳の後の台本・元のイベント・種類を載せる |
| Requirements | 6.5〜6.8, 6.12, 6.14 |

**Responsibilities & Constraints**

- 元のイベントを `meta.heard` に載せる所（元のイベントが分かる所すべて）:
  1. `step` が `route` の直後に、その入力が答えた GET（`replied.source`）から、まだ `heard` の無い開始へ載せる（`talk_spoken::stamp_heard`）。翻訳へ預ける前なので、預けた開始は `meta` ごと帳簿に残り、翻訳の後に同じ `heard` で出てくる。
  2. 待ちの列から始める開始は `Waiting.source`（`ScriptSource::Event`）から載せる（`wait_queue.rs`）。
- 種類: `sstp_send_owned` は `meta.sender == TalkSender::Tool("sakurascript")` で決める。`notranslate` は、翻訳しない印で翻訳を飛ばした所（`translate::capture`・`sstp::on_send`・`wait_queue::start_next`）がその開始に付ける。
- 封: `step` の出口（`talk_meta::stamp_runner` の隣）で、`Action::StartTalk` のうち `spoken` の無いものに `SpokenTalk::new(Arc::from(start.script.as_str()), meta.heard.take(), meta.kinds)` を載せる。翻訳へ預けた開始はこの時点の出口に居ないので、翻訳の後の step の出口で、翻訳の後の台本で封をされる（Reference4 は翻訳の後の台本）。
- 中断の印: 封をした `Arc<SpokenTalk>` を、相に依らず見える 1 か所（`State.spoken`＝トークの番号と `Arc` の組・封のたびに上書き）にも控える。`user_break::on_user_break` が中断を受けた時（`Action::CancelChoice` を返す前）に、番号の合う控えへ `mark_broken` を呼ぶ。終了や切り替えの別れの台詞の最中の中断にも印が付く。
- `HeardEvent` は `SourceEvent` から 1 回だけ作る（`id` の字面・Reference をバイト値 1 で結んだ列）。

**Implementation Notes**

- Integration: 台本の写しは 1 トークにつき kanade のスレッドで 1 回（`Arc<str>` を作る時）。
- Validation: 翻訳あり・翻訳なし・翻訳しない印・待ちの列・MCP の `sakurascript`・起動の台詞・中断の 7 通りで、`spoken` の中身を運行表の試験で確かめる。
- Risks: `StartTalk` を出す道が `step` の出口を通らない所があれば `spoken` が付かない。受け口は `spoken` の無い開始を `debug other_ghost_talk_unsealed` で記録して知らせない。

#### 失敗のイベントの返事の待ち（`schedule/events.rs`・`schedule/steady.rs`・`schedule/other_ghost.rs`）

| Field | Detail |
|-------|--------|
| Intent | `OnRaiseOtherFailure`・`OnNotifyOtherFailure` の返事を、送り手の今の台本を置き換えずに、終わった後で再生する |
| Requirements | 3.1, 3.2, 3.12 |

- 許可表（`ALLOWED_EVENT_IDS`）に 2 つの名前を足す。UI は今の `KanadeMsg::RaiseEvent`（GET・返信端なし）で送る。
- `value_replaces_active_talk` の除外に 2 つの名前を足す。話していない時の開始は `StartKind::WhenIdle` になる。
- 再生中に返った台本は、`steady.rs` の置き換えない出どころの腕で `other_ghost::wait_reply` へ渡し、今の `WaitQueue` へ入れる（SSTP の `nobreak` と同じ列）。列の台本は今のトークが終わった後に始まる。

### areka-runtime

#### OtherGhostCueSink（`other_ghost_cue.rs`）

| Field | Detail |
|-------|--------|
| Intent | 3 つのタグと、トークが窓で始まった・終わった知らせを、席ごとの 1 本の線で UI へ運ぶ |
| Requirements | 1.8, 1.9, 2.5, 2.7, 4.5, 5.2, 5.3, 6.2〜6.4, 6.14, 8.2 |

**Responsibilities & Constraints**

- `BootCueSink` を手で実装する（`begin_talk` で出どころと `meta.spoken` を受けるため。`Clone` にしない）。`clone_box` は「始まっていない」複製を返す。
- `begin_talk(talk_id, origin, meta)`: 安全度（`origin.is_external_treated()`）と `meta.spoken` を控え、`spoken` があれば `Began` を送る。
- `emit`: `as_command_carrier()` で `("raiseother", _)`・`("notifyother", _)`・`("set", "otherghosttalk")` だけを選ぶ。ほかは何もしない（記録もしない）。
  - raiseother・notifyother: 第 1 引数＝名前の欄、第 2 引数＝イベント名、第 3 引数以降＝Reference。イベント名が無い・空なら送らず `warn other_ghost_cue_no_event`（タグの字面つき・要件 1.8）。Reference は `Arc<[Arc<str>]>` にしてから送る（写しは再生のスレッドで 1 回）。
  - set otherghosttalk: 値を `TalkNoticeMode::parse` で読む。読めない・無いなら送らず `warn other_ghost_cue_bad_notice_mode`（要件 5.3）。
- `Drop`: `begin_talk` で `spoken` を受けていれば `Ended` を送る。最後まで進んだとき・`Close` で止められたときのどちらでも落ちる（要件 6.14）。
- 送るたびに `TickWaker::new().wake()` を呼ぶ。送れない（UI の受信端が落ちた）ときは `debug other_ghost_cue_line_closed`。

**Contracts**: Event [x]

```rust
pub enum OtherGhostCue {
    Send(OtherGhostSend),
    SetTalkNotice(TalkNoticeMode),
    Began(Arc<SpokenTalk>),
    Ended(Arc<SpokenTalk>),
}

pub struct OtherGhostSend {
    pub verb: OtherGhostVerb,
    /// 名前の欄（バイト値 1 区切りのまま・宛先を引くのは UI）。
    pub targets: String,
    pub event: String,
    pub references: Arc<[Arc<str>]>,
    pub level: SecurityLevel,
    /// 記録用（タグを書いたトーク）。
    pub talk_id: TalkId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherGhostVerb { Raise, Notify }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TalkNoticeMode { #[default] Off, Before, After }

impl TalkNoticeMode {
    /// `true`・`after` → After、`before` → Before、`false` → Off、ほか → None。字面は小文字だけを読む。
    pub fn parse(value: &str) -> Option<TalkNoticeMode>;
}
```

- Ordering: 1 つの席の線の中では、送った順に UI へ届く。同じ席の `SetTalkNotice` と、その席のその後のトークの `Began`・`Ended` の順は崩れない。席をまたぐ順（B の `SetTalkNotice` と A の `Began`）は約束しない。同じフレームに汲んだ分は、`drain_other_ghost_lines` が席を起きた順に回る順で扱う。
- 受け口の置き場: `runtime_sinks` の末尾（名前と第 1 引数で選ぶ受け口は末尾に足してよい、という今の決まり）。

#### consumer_ledger の 3 行

- `CommandConsumer::OtherGhostSink` を足し、`("raiseother", None)`・`("notifyother", None)`・`("set", Some("otherghosttalk"))` の 3 行を置く。見本（`consumer_ledger_test_support.rs`）・`script_restriction_tests.rs` の `probe_for`・`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` の `runtime_sink_of` と `reached()`（受け口の数は 13）を合わせる。

### areka-session

#### OtherGhostLine（`other_ghost_line.rs`）

| Field | Detail |
|-------|--------|
| Intent | 席ごとの線・`otherghosttalk` の値・1 つのタグの控えを 1 つの項目で持ち、起動・切り替え・読み直しで作り直す |
| Requirements | 5.1〜5.6 |

**Contracts**: State [x] / Service [x]

```rust
pub(crate) struct OtherGhostLink {
    rx: Receiver<OtherGhostCue>,
    notice: TalkNoticeMode,
    pending: Vec<PendingTag>,
}

/// install_lines から: 起動で作った受信端を、席が決まるまで預ける。
pub(crate) fn hold(world: &mut World, rx: Receiver<OtherGhostCue>);
/// bind_pending_switch_lines から: 預けた受信端で席の項目を作り直す（値は Off・控えは空）。
pub(crate) fn bind(world: &mut World, seat: GhostSeatId);
/// ghost_call_progress::register から: 系と後始末を登録する。
pub(crate) fn register(world: &mut World);
pub(crate) fn notice_mode(world: &World, seat: GhostSeatId) -> TalkNoticeMode;
```

- 系 `drain_other_ghost_lines`: `Input` の段で `dispatch_pointer_events` の後に走る。席を起きた順に回り、各席の線を `try_iter` で汲み（借用を切ってから扱う）、`Send` は OtherGhostRaise、`SetTalkNotice` は値の書き換え、`Began`・`Ended` は OtherGhostTalk へ渡す。最後に OtherGhostRaise の控えの見回りを呼ぶ。
- 寿命: `bind` は新しい起動・ゴーストの切り替え・SHIORI の読み直しのたびに呼ばれ、項目を作り直す。値は `Off`、控えは空に戻る（要件 5.4）。前の控えに残っていた宛先の数は `info other_ghost_pending_dropped` に残す。席が終われば `GhostSeatForgetters` の後始末が項目を捨てる（同じ記録）。
- 値は席の表（メモリ）にだけ持ち、記憶（保存のファイル）に書かない（要件 5.6）。
- 持ち分け: `OtherGhostLink` は入れ物だけを持つ。`PendingTag` の型と、控えを足す・覗く・取り出す振る舞いは OtherGhostRaise が持ち、OtherGhostLine は作り直しと捨てる時の数の記録だけをする。
- `hold` は `install_lines` の中で `hold_switch_lines` の隣に呼ぶ。切り替えの線を預ける道（起動・切り替え・SHIORI の読み直し）では、必ずこの線も預けられる。

#### OtherGhostTarget（`other_ghost_target.rs`）

| Field | Detail |
|-------|--------|
| Intent | 名前の欄から宛先の並びを引く |
| Requirements | 1.3〜1.7, 3.9, 4.1, 4.2 |

**Contracts**: Service [x]

```rust
pub(crate) enum Target {
    Seat(GhostSeatId),
    /// 一致する起きているゴーストが無い（UUID の形を含む）。
    Missing { written: String },
    /// 一致したが受け付けられない席（止まりかけ・切り替え中・呼ばれて起動中）。
    Unacceptable { written: String, seat: GhostSeatId },
}

pub(crate) fn resolve(world: &World, sender: GhostSeatId, field: &str, event: &str) -> Vec<Target>;
```

- 名前の欄をバイト値 1（`\u{1}`）で割り、書いた順に引く。
  - `__SYSTEM_ALL_GHOST__`: `recipients(world, &[sender])` を起きた順に `Target::Seat` で並べる。受け付けられない席は入らない（要件 4.2）。
  - 送り手のゴースト名と同じ字面: 並べず `debug other_ghost_self_skipped`（要件 1.6）。
  - それ以外: 席の表（`GhostSeatIndex`）を起きた順に回り、`GhostSeatNames.name` と字面で比べる。一致が 1 つ以上あれば、表示中の席（`ghost_swap::displayed_seat`）が一致に含まれればそれ、無ければ起きた順の先頭を選ぶ（要件 1.5）。選んだ席が受け付けられない席なら `Unacceptable`、受け付けられる席なら `Seat`。一致が無ければ `Missing`（`warn other_ghost_target_missing`・要件 1.7）。
- 目録も fs も読まない。フォルダ名・本体側名では引かない。
- 結果が空（全員で 0 体・自分の名前だけ）なら、呼び手は失敗を送らず `debug other_ghost_no_recipient` を残す（要件 3.9）。

#### OtherGhostRaise（`other_ghost_raise.rs`）

| Field | Detail |
|-------|--------|
| Intent | 宛先へイベントを送り、1 つのタグの結果をまとめ、失敗があれば送り手へ失敗のイベントを送る |
| Requirements | 1.1, 1.2, 1.9, 3.1, 3.2, 3.4, 3.8, 3.9, 3.11, 4.3 |

**Contracts**: Service [x] / State [x]

```rust
pub(crate) struct PendingTag {
    verb: OtherGhostVerb,
    event: String,
    references: Arc<[Arc<str>]>,
    /// 書いた順（全員のときは起きた順）の宛先。
    slots: Vec<Slot>,
}

enum Slot {
    Done,
    Failed(Failure),
    Waiting { written: String, receiver_sakura: String, reply: ReplyReceiver<OtherGhostOutcome> },
}

pub(crate) fn on_send(world: &mut World, sender: GhostSeatId, send: OtherGhostSend);
pub(crate) fn poll(world: &mut World);
```

- `on_send`: `resolve` の結果ごとに、`Seat` なら受け手の kanade へ `KanadeMsg::OtherGhostEvent`（`from` = 送り手の本体側名・返信端つき）を送って `Waiting`、`Missing`・`Unacceptable` は `Failed(NotFound)`。kanade へ送れなかった（送信端が落ちた）宛先も `Failed(NotFound)` にする。`ghost_swap::withhold_event` は呼ばない（要件 4.3）。控えを送り手の席の `OtherGhostLink.pending` に入れる。
- `poll`: 毎フレーム、各席の控えの `Waiting` を `try_recv` で覗き、結果を `Done`・`Failed` へ写す（写しは OtherGhostFailure の `reason_of`）。すべての宛先が決まった控えは取り出し、`Failed` が 1 つ以上あれば失敗のイベントを組んで送る。
- 失敗のイベントの宛先: 送り手の席が受け付けられない席なら送らず `info other_ghost_failure_withheld`（要件 3.11）。受け付けられる席なら `KanadeMsg::RaiseEvent { id: "OnRaiseOtherFailure"|"OnNotifyOtherFailure", method: Get, reply: None }`。
- 失敗のイベントは交代モードの順番待ちの問い（`withhold_event`）を通さない。送り手自身が頼んだことの続きなので、交代モードの設計の「そのゴースト自身が頼んだ操作の続きは止めない」と同じ扱いにする。送り手が順番待ちでも送り、返事の台本は kanade の待ちの列（要件 3.12）で今の台本の後に並ぶので、待っていた台本は消えない（設計の議論の議題 7）。

#### OtherGhostFailure（`other_ghost_failure.rs`）

| Field | Detail |
|-------|--------|
| Intent | 失敗の理由と、失敗のイベントの Reference を組む（純粋） |
| Requirements | 3.3〜3.7, 3.10 |

**Contracts**: Service [x]

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureReason {
    NotFound,
    Status(u16),
}

impl FailureReason {
    /// `notfound`・状態の番号の 10 進。
    pub(crate) fn wire(self) -> String;
}

pub(crate) struct Failure { pub reason: FailureReason, pub name: String }

/// 受け手の結果から失敗かを決める唯一の所（実行状態の理由が着地したら、ここに腕を足す）。
pub(crate) fn reason_of(outcome: Result<OtherGhostOutcome, ReplyError>) -> Option<FailureReason>;

pub(crate) fn failure_references(event: &str, references: &[Arc<str>], failures: &[Failure]) -> Vec<String>;
```

- `reason_of`: `Delivered` → 失敗でない。`Declined{n}` → `Status(n)`。`NotAccepted`・`Failed`・`Err(ReplyError)` → `NotFound`。
- 名前（Reference1）: `NotFound` は書かれた名前、`Status(n)` は受け手の本体側名（要件 3.3・SSP の測り）。
- Reference: 0＝理由をバイト値 1 で結んだ列、1＝名前をバイト値 1 で結んだ列、2＝イベント名、3 以降＝送ろうとしたイベントの Reference（長さで切らない）。
- 実行状態の理由（要件 3.10）: `timecritical` ほかの出どころが着地したら、`FailureReason` に腕を足し、`reason_of` の前に受け手の状態を見る 1 か所を足す。要件と Reference の組み方は変わらない。

#### OtherGhostTalk（`other_ghost_talk.rs`）

| Field | Detail |
|-------|--------|
| Intent | ゴーストが窓で喋り始める直前・喋り終えた後に、知らせを頼んだほかのゴーストへ `OnOtherGhostTalk` を送る |
| Requirements | 6.1〜6.5, 6.9〜6.11 |

**Contracts**: Service [x]

```rust
pub(crate) fn on_began(world: &World, speaker: GhostSeatId, spoken: &Arc<SpokenTalk>);
pub(crate) fn on_ended(world: &World, speaker: GhostSeatId, spoken: &Arc<SpokenTalk>);
fn talk_references(world: &World, speaker: GhostSeatId, spoken: &SpokenTalk, ended: bool) -> Arc<[Arc<str>]>;
```

- 受け手: `recipients(world, &[speaker])`（起きた順・自分と受け付けられない席を外す）のうち、`Began` なら値が `Before`、`Ended` なら `After` の席。順番待ちの隠れている席は `withhold_event(world, seat, "OnOtherGhostTalk")` で外す（記録は問いが残す・要件 6.10）。
- Reference: 0＝喋った席の `GhostSeatNames.name`、1＝`sakura_name`、2＝`spoken.kinds_wire(ended)`（`break` は `ended` で中断の印のあるときだけ）、3＝`heard.id`（無ければ空）、4＝`spoken.script`、5＝`heard.references`（無ければ空）。組むのは受け手が 1 体以上のときだけで、受け手のあいだで同じ `Arc` を共有する。
- 送り方: `KanadeMsg::OtherGhostEvent { id: "OnOtherGhostTalk", method: Get, from: None, level: Local, reply: None }`。
- 喋る側の再生を待たせない（要件 6.3）。連鎖を止める判断は置かない（要件 6.11）。

### areka-session ghost_swap

#### Board の返事の列（`ghost_swap/board.rs`）

| Field | Detail |
|-------|--------|
| Intent | 交代モードで、隠れているゴーストが raiseother へ返した台本を、待ち行列の先頭側に置き、表示中のトークが終わったら出す |
| Requirements | 4.4, 4.6 |

**Contracts**: State [x]

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lane { Answer, Ordinary }

struct Held { key: GateKey, talk_id: TalkId, kind: StartKind, lane: Lane }
```

- `admit`: 持つと決めた開始の `start.meta.sender` が `TalkSender::Ghost(_)` なら `Lane::Answer`、ほかは `Lane::Ordinary`。
  - `Answer`: 同じ持ち主の持っている開始があれば列から外し（入れ替えて捨てる・要件 4.6）、列の `Answer` の最後の後（`Ordinary` の前）に入れる。`info ghost_swap_answer_queued`（位置・捨てた番号）を残す。dispatcher は今どおり `superseded` で古い開始を捨て、`talk_held_superseded` を残す。
  - `Ordinary`: 今の決まりのまま（同じ持ち主なら場所を保って入れ替え、無ければ後ろへ）。
- `turn_due`: 切り替え・「他のゴーストを呼ぶ」の予約は今どおり列より先。列の先頭が `Answer` なら居座りの待ち（`OCCUPANCY`）を飛ばし、表示中のトークが終わった時点で番にする（設計の議論の議題 4）。
- 1 体の持ち主が列に持つ開始は 1 つのまま。

### 文書と台帳

- `doc/ukadoc-coverage/ledger/sakura-script.toml`: `\![raiseother]`・`\![notifyother]`・`\![set,otherghosttalk]` を `status = "present"`・`owner = "other-ghost-talk"`。raiseother・notifyother の行に「UUID の宛先は未対応（notfound）」を書く。
- `doc/ukadoc-coverage/ledger/shiori.toml`: `OnOtherGhostTalk`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure` を同じく present。`OnOtherGhostTalk` の行に「Reference2 の communicate・remote・plugin-script・plugin-event は出どころが無く入らない」を書く。
- `doc/shiori/fragments/events/10.send_failure.toml`・`28.other.toml`: ukadoc の MCP で 3 つのイベントの説明・`category`・Reference の欄を 1 行ずつ照合し、違えば直す。
- `doc/COMPAT_ARCHITECTURE.md` §8: 次を記録する。
  - SSP/2.9.46 で測った結果（Sender・`__SYSTEM_ALL_GHOST__` が送り手を含まない・自分の名前は黙って捨てる・204 の扱い・Reference1 の使い分け・`sstp-send,owned`・文字の無い台本も喋りに数える・before は始めの 1 回）。
  - UUID の宛先を外したこと。
  - 交代モードで、順番待ちの隠れているゴーストへも raiseother・notifyother を送り、返事を待ち行列の先頭側へ置くこと。
  - SSP/2.9.46 が扱わないバイト値 1 区切りの宛先を、ukadoc どおりに扱うこと。
  - 設計の議論で決めた事項（下の「決めた事項」の 1〜11）。

## Data Models

### Domain Model

- **席の項目 `OtherGhostLink`**（席ごとに 1 つ・起動ごとに作り直す）: 線の受信端・`TalkNoticeMode`・`PendingTag` の並び。
- **1 つのタグの控え `PendingTag`**: 送り手の席の中で、タグを汲んだ順に並ぶ。各宛先の `Slot` は `Waiting` から `Done` か `Failed` へ 1 回だけ移る。全部が決まったら取り出す。
- **喋った中身 `SpokenTalk`**: 1 トークに 1 つ。kanade が作り、受け口の複製と UI が `Arc` で共有する。中断の印のほかは変えない。
- **返事の列 `Lane`**: 交代モードの待ち行列の項目の印。`Answer` は `Ordinary` より前。

### Data Contracts & Integration

失敗のイベント（`OnRaiseOtherFailure`・`OnNotifyOtherFailure`）の Reference の例（`\![raiseother,A<01>B<01>C,OnX,r0]`・A は居ない・B は 204・C は届いた）:

| Reference | 値 |
|---|---|
| 0 | `notfound<01>204` |
| 1 | `A<01>`（B の本体側名） |
| 2 | `OnX` |
| 3 | `r0` |

`OnOtherGhostTalk` の Reference（MCP の `sakurascript` で送られた台本の after・中断なし）:

| Reference | 値 |
|---|---|
| 0 | 喋ったゴーストの `name` |
| 1 | 喋ったゴーストの `sakura.name` |
| 2 | `sstp-send,owned` |
| 3 | 空 |
| 4 | 翻訳の後の台本の全文 |
| 5 | 空 |

## Error Handling

### Error Strategy

- 失敗は送り手へ失敗のイベントで伝え、メッセージボックスは出さない（要件 7.4）。
- どの段でも、送らなかった・捨てた事実を記録し、黙って捨てない（要件 7.3）。
- 受け手の SHIORI のエラー応答は受け手の故障にしない（今の畳み方のまま）。SHIORI の輸送路の失敗は、受け手の kanade の今の故障の道（`Unloading{Fault}`）に任せ、送り手には `notfound` を返す。

### 記録の表

| 事象 | 段 | 水準 | イベント |
|---|---|---|---|
| イベント名の無いタグ | 受け口 | warn | `other_ghost_cue_no_event`（タグの字面・トークの番号） |
| otherghosttalk の値が読めない | 受け口 | warn | `other_ghost_cue_bad_notice_mode`（字面） |
| 線が閉じていた | 受け口 | debug | `other_ghost_cue_line_closed` |
| 自分の名前 | UI | debug | `other_ghost_self_skipped` |
| 一致する起きているゴーストが無い | UI | warn | `other_ghost_target_missing`（送り手・書いた名前・イベント名） |
| 一致したが受け付けられない席 | UI | warn | `other_ghost_target_unacceptable`（送り手・受け手・イベント名） |
| 全員で 0 体 | UI | debug | `other_ghost_no_recipient` |
| 受け手へ送った | UI | debug | `other_ghost_event_sent`（送り手・受け手・イベント名・GET/NOTIFY） |
| 受け手の kanade へ送れなかった | UI | warn | `other_ghost_event_send_failed` |
| OnOtherGhostTalk を受け手へ送った | UI | debug | `other_ghost_talk_sent`（喋った席・受け手・終わりか） |
| 受け手の kanade へ OnOtherGhostTalk を送れなかった | UI | warn | `other_ghost_talk_send_failed`（喋った席・受け手・終わりか） |
| 受け手の SHIORI が失敗・降ろされていた | UI | warn | `other_ghost_receiver_failed`（受け手・イベント名） |
| 返事の前に受け手が終わった | UI | warn | `other_ghost_receiver_gone`（受け手・イベント名） |
| 受け手が断った（相） | UI | warn | `other_ghost_receiver_not_accepted` |
| 失敗のイベントを組んだ | UI | info | `other_ghost_failure_sent`（送り手・理由・名前・イベント名） |
| 送り手が受け付けられない席 | UI | info | `other_ghost_failure_withheld` |
| 切り替え・読み直し・終了で控えを捨てた | UI | info | `other_ghost_pending_dropped`（席・宛先の数） |
| 順番待ちの受け手へ OnOtherGhostTalk を送らなかった | UI | info | `ghost_swap_event_withheld`（今の問いが残す） |
| `spoken` の無い開始 | 受け口 | debug | `other_ghost_talk_unsealed` |
| 番号の無いエラー応答 | kanade | warn | `other_ghost_reply_unreadable` |
| kanade が受けなかった（相） | kanade | info | `other_ghost_event_not_accepted`（相・理由） |
| 名前が空・空白だけ・制御文字だけ・CR/LF/NUL を含む（運行表で断り、受け手は Steady のまま） | kanade | warn | `other_ghost_event_invalid` |
| 返信の受け手が居ない（送り手の返信端が落ちた） | kanade | debug | `other_ghost_reply_dropped` |
| 他のゴーストから届いたイベントの返事が 200 で空 | kanade | debug | `other_ghost_empty_reply` |
| 失敗のイベントの返事の元の GET が分からない（構造上起きない） | kanade | warn | `other_ghost_failure_source_missing` |
| 返事の列へ置いた | UI（Board） | info | `ghost_swap_answer_queued` |

## Testing Strategy

決まった結果になる試験だけで組む。実機の SSP の測りは要件の段で済んでいる。

### Unit Tests

1. `OtherGhostCueSink`: raiseother・notifyother の引数の割り方、イベント名の無いタグの warn、`set,otherghosttalk` の 4 つの値と不正な値、外の台本での `External`、`begin_talk` の後の `Began`、複製の Drop での `Ended`、始まっていない複製の Drop で何も送らないこと、ほかの命令で何も送らないこと（`dola::cue::test_support::carrier_cue`）。
2. `other_ghost_target::resolve`: 1 体・バイト値 1 区切り・`__SYSTEM_ALL_GHOST__`（送り手を除く・起きた順・受け付けられない席を外す）・自分の名前・同名の 2 体（交代モードの表示中・起きた順の先頭）・一致なし・受け付けられない席（`ghost_seats_pair_test_support` の 2〜3 体の世界）。
3. `other_ghost_failure`: `reason_of` の 6 通り、Reference の組み方（理由と名前の列・書いた順・Reference3 以降を切らない）。
4. kanade の運行表: `Input::OtherGhostEvent` の受けの判断（Steady・終了保留・切り替え保留）・トークの番号を見ないこと・空の返事・`TalkSender::Ghost` の印・失敗のイベントの返事が再生中なら待ちの列へ入り、話していなければ `WhenIdle` で始まること。
5. `talk_spoken`: 封の 7 通り（翻訳あり・なし・翻訳しない印・待ちの列・MCP の `sakurascript`・起動の台詞・中断の印）と、Reference4 が翻訳の後の台本であること。

### Integration Tests

1. kanade の殻と偽の SHIORI: `OtherGhostEvent` の結果の 7 通り（200・204・空・400・500・SHIORI の失敗・断り）、`Sender` が送り手の本体側名で `SenderType` が `internal,raise`、外の台本で `SecurityLevel: external`。
2. areka-shiori-client: NOTIFY の 400・500・`ErrorLevel` が `Err(Status)`、200・204 が `Ok`（SHIORI/2・SHIORI/3）。kanade の自分宛ての `\![notify]` が今どおり「完了」になること。
3. 2 体の世界の raiseother: 送り手の線に `Send` を入れ、受け手の偽の kanade に `OtherGhostEvent`（GET・Reference・`from`）が届くこと。偽の kanade の返信で `Declined{204}` を返すと、送り手の偽の kanade に `OnRaiseOtherFailure`（`204`・受け手の本体側名）が 1 回届くこと。
4. 3 体の世界の複数の宛先: 居ない・204・届いた、の 3 つで、失敗のイベントが 1 回・書いた順の列になること。返信端を落とすと `notfound` になること。送り手が止まりかけなら送らず記録が残ること。
5. 交代モード: 順番待ちの隠れているゴーストへも raiseother が届き、OnOtherGhostTalk は届かずに `ghost_swap_event_withheld` が残ること。`Board` で、`TalkSender::Ghost` の開始が予約の後・普通の台本の前に入り、同じ持ち主の待っていた開始が捨てられること。表示中のトークが終わったら居座りの待ちなしに番になること。

### E2E（2 体の世界の通し）

1. `\![set,otherghosttalk,before]` の後に隣の席の `Began` を流すと、知らせを頼んだ席の偽の kanade に `OnOtherGhostTalk`（Reference0〜5）が届き、`after` の席には届かないこと。
2. `\![set,otherghosttalk,true]` の席に、中断の印のある `Ended` を流すと Reference2 が `break` を含むこと。切り替え（`bind`）の後は値が `Off` に戻り、届かないこと。
3. `\![raiseother]` の往復（`ghost_seats_pair_switch_tests.rs` と同じ、全部の系を登録した世界）: 送り手の線 → 受け手の kanade → 返信 → 失敗のイベント、を 1 本で確かめる。

### Performance

1. 1 MB の台本の `SpokenTalk` を 8 体の受け手へ配る試験で、受け手へ送る `OtherGhostEvent` の `references` が同じ `Arc`（`Arc::ptr_eq`）であること。UI のスレッドで台本の写しが起きないことを型と試験で固定する。
2. 1 MB の Reference を持つ raiseother を 8 体へ送る試験で、同じく `Arc` の共有を確かめる。

## Performance & Scalability

- UI のスレッドの仕事は、知らせ 1 つにつき「受け手の数 × `Arc` の複製」と、席の名前 2 つの写しだけ。台本の長さに比例する仕事は UI のスレッドに置かない（要件 7.2）。
- 台本の写しは 1 トークにつき kanade のスレッドで 1 回（`Arc<str>` を作る時）。受け手ごとの写しは受け手の kanade のスレッドで、SHIORI の要求を組む時に 1 回。
- 受け口の `Began`・`Ended` は、知らせを頼んだゴーストが居なくても送る（`Arc` の複製だけ）。UI は受け手が 0 体なら Reference を組まない。

## Security Considerations

- 外から来た台本（`SecurityLevel: external`）が書いた raiseother・notifyother は、受け手へ `external` で送る（要件 2.5）。安全度は下げることしかしない（`lowered_by`）。
- 名前で絞らない（要件 2.3）ので、受け手の SHIORI は任意の名前のイベントを受ける。areka の側では名前の空・制御文字だけを断る。
- `OnOtherGhostTalk` は areka が送る知らせなので `local` で送る。外の台本の中身が Reference4 に入ることは、`Sender` と `SenderType` の値で見分けられない。出どころは Reference2 の種類で見分ける（決めた事項の 9）。

## 決めた事項（設計の議論）

要件と測りで決まらず、設計の議論（2026-12-18）で推奨案のとおりに決めた所。

1. **Reference4 の台本は翻訳の後**: 窓に出た台本（翻訳の後）を入れる。翻訳の前の台本は kanade が今は残していない。SSP の測りでは `OnTranslate` が 400 を返したので見分けられなかった。
2. **200 で中身の無い返事の理由は `204`**: 空の台本・Value の無い 200 は、今の口では 204 と見分けられないので `204` を理由にする。見分けて `200` を出すなら、GET の結果に状態の番号を足す変更が要る。
3. **`notfound` の Reference1 はいつも書かれた名前**: 要件 3.3 の「受け手が見つかって失敗した宛先」を、状態の番号で失敗した宛先（`Status`）だけと読んだ。一致したが受け付けられない席・SHIORI が落ちた受け手も `notfound` なので、書かれた名前にする。
4. **返事の列は居座りの待ち（`OCCUPANCY` 15 秒）を飛ばす**: 要件 4.4 の「表示中のゴーストの今のトークが終わったら」を、終わった時点で切り替えると読んだ。待ちを守ると、掛け合いの 1 往復ごとに最大 15 秒の間が空く。
5. **`sstp-send,owned` は MCP の `sakurascript` の台本だけ**: `TalkSender::Tool("sakurascript")` で決める。SHIORI の post（`HOST_POST`）と MCP の `raise_event` の返事には付けない。
6. **受け手の kanade が Steady でない時は `notfound`**: 起動の台詞の最中（`BootVersion`）・終了や切り替えの保留中の受け手は断り、`notfound` にする（`change::drop_reason` と同じ）。SSP は測っていない。
7. **失敗のイベントは順番待ちの問いを通さない**: 送り手自身が頼んだことの続きなので、交代モードの「そのゴースト自身が頼んだ操作の続きは止めない」の決まりに合わせ、送り手が順番待ちでも送る。返事は kanade の待ちの列で今の台本の後に並ぶ。
8. **Reference の改行・NUL は取り除いて送る**: 自分宛ての `\![raise]` は断るが、ほかのゴーストへの道は今の `clean_references` で取り除いて `warn` を残す。`OnOtherGhostTalk` の Reference4 に台本を入れるため、断ると知らせが欠ける。
9. **`OnOtherGhostTalk` の安全度**: いつも `local` で送る。外から来た台本を喋ったときに Reference4 を受け手が見分ける手段は作らない。
10. **窓に何も出ないまま止められたトークにも after を送る**: `begin_talk` の後、最初の cue の前に `Close` されたトークにも、before を送ったので after を送る。
11. **`otherghosttalk` の値の字面は小文字だけ**: `TRUE`・`After` などは読めない値として warn にする。

## Supporting References

- 受け口の順と `runtime_sinks` の決まり: `crates/areka-session/src/runtime_boot.rs` の `runtime_sinks` の文書。
- 測りの記録: `research.md` §11。
- ギャップ分析と設計の調べ: `research.md` §1〜§10・§13。
