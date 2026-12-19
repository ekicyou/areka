# ギャップ分析: other-ghost-talk

- 調べた版: ワークツリーの HEAD（`5bebfee11`・main `0bc5cd0c5` の上に spec の初期化 1 コミット）
- 調べ方: requirements.md・brief.md と、brief が挙げた前例のファイルを Grep／Read で読んだ。cargo は回していない。SSP は測っていない（【SSP に合わせる】の各項は「調べが要る」に回した）。
- この文書は判断の材料で、決めは要件の議論と設計に任せる。

## 1. 要点

- 前例のファイルは HEAD にすべて在る。台本の受け口（`CallCueSink`・`ScriptRaiseCueSink`）、周りへの知らせ（`other_ghost_notice.rs`）、任意の名前のイベントを送る kanade の腕（`script_raise.rs`・`change::on_property_event`・`sstp::on_notify`）、順番待ちの問い（`withhold_event`）を組み合わせれば、要件 1〜5 の大半は今の形の延長で書ける。
- 足りない仕組みは 3 つある。⑴ 返事の状態の番号（400・500）を送り手まで運ぶ道（今は kanade と SHIORI の口が 204 と同じに潰している）、⑵ 「窓に出始めた／出し終えた」を UI のスレッドへ運ぶ道（台本・イベント名・Reference つき）、⑶ 1 つのタグの複数の宛先の結果を待って 1 回の失敗のイベントにまとめる UI 側の控え。
- 要件の仮の決めのうち 2 つは今のコードと食い違う。`SenderType` の仮の値 `internal,raise` は自分宛ての `\![raise]` と同じ値で「区別できる」を満たさない（要件 2.4）。`\![notifyother]` の 400・500 は今の SHIORI の口が応答を読まずに捨てるので取れない（要件 3.7）。
- brief の「`10.send_failure.toml` の `OnNotifyOtherFailure` の行が誤っている」は HEAD では当たらない。説明・`category`・Reference の欄はそろっていて、分割のコミット（#7）から変わっていない。
- 規模は L（1〜2 週）、危うさは中〜高。体をまたぐ時の取り方と、SSP の振る舞いの未測定が主な理由。

## 2. 今あるもの（前例の確かめ）

| brief が挙げた前例 | HEAD での在り処と行数 | 実際の働き |
|---|---|---|
| `CallCueSink` | `crates/areka-runtime/src/call_cue.rs`（112） | `dola::cue::CueSink` の一括の実装（`Clone`）。`("call","ghost")` だけを受け、名前を字面のまま mpsc で UI へ送り `TickWaker` を起こす。トークの番号も安全度も受けない。 |
| `ScriptRaiseCueSink` | `crates/areka-ghost/src/script_raise_sink.rs`（136） | `BootCueSink` を自分で実装し、`begin_talk` でトークの番号と出どころを受ける。外からの台本なら `SecurityLevel::External`。`raise`／`notify` 以外は `debug!` で読み飛ばす。送り先は自分の kanade（`KanadeMsg::ScriptRaise`）。組み込みは `crates/areka-ghost/src/runtime.rs:793`。 |
| `CallRx`・`drain_call_requests` | `crates/areka-session/src/ghost_call_progress.rs`（300） | 席の表（`in_seat_map`）に席ごとの受信端を置き、Input の段で毎フレーム `try_iter` で汲む。受信端は起動ごとに新品（`runtime_boot::install_lines` → `switch_seat::hold_switch_lines`）。 |
| `ghost_call.rs` の名前の解き方 | `crates/areka-session/src/ghost_call.rs`（411）・`ghost_switch_entry.rs:78` | 後述（§3.1）。 |
| `other_ghost_notice.rs` | `crates/areka-session/src/other_ghost_notice.rs`（142） | `recipients(world, exclude)` が起きた順に、止まりかけ・切り替え中・呼ばれて起動中の席を外す。`send_get` は `withhold_event` を通してから `KanadeMsg::RaiseEvent { reply: None }` を送る。 |
| `KanadeNotice::BootTalkEnded` | `crates/areka-kanade/src/change.rs:73`・発生は `schedule/talk_record.rs:75` | 起動の台詞のトークが今のトークでなくなった時に 1 回だけ。kanade の相から判断しており、画面に出た時刻とは結んでいない。受けは `ghost_switch_notice.rs:210`。 |
| `schedule/script_raise.rs` | 66 行 | 相・保留 → 今のトークの番号 → 名前と Reference の検査、の順に止める。`EventId::ScriptRaise(name, level)` を組む唯一の所。`SenderType: internal,raise`。 |
| `KanadeMsg::RaiseEvent` | `crates/areka-kanade/src/msg.rs:290` | 許可表の名前だけ（`events::allowed_static`）。返信端 `RaiseOutcome` は `NotAllowed`・`NotSteady`・`Script`・`NoReply`・`Failed` の 5 つ。 |
| `ALLOWED_EVENT_IDS` | `crates/areka-kanade/src/schedule/events.rs:127` | 3 つのイベント名はどれも載っていない。 |
| `start_kind.rs` | 17 行 | 返事の台本を置き換えるかは `events::value_replaces_active_talk(origin)`。除外は `OnSecondChange` と倍率の 2 語だけで、ほかの名前は置き換える。 |
| `withhold_event` | `crates/areka-session/src/ghost_swap/mod.rs:91`（`pub`） | 順番待ちの隠れている席なら `info!(ghost_swap_event_withheld)` を残して真。 |
| `TalkGate::admit` | `crates/areka-ghost/src/talk_gate.rs`（20）・実装は `ghost_swap/gate.rs` の `SeatGate` | dispatcher の `on_start` が問う。`Hold` なら dispatcher が開始を持ち、`ReleaseHeld` で再生、`DropHeld` で捨てる。門は交代モードが切の時も据わっている（置き場が在れば必ず `enroll`）。 |
| `CANONICAL_ROWS` | `crates/areka-runtime/src/consumer_ledger.rs`（424） | `("raise", None)`・`("notify", None)` は在る。`raiseother`・`notifyother`・`("set", Some("otherghosttalk"))` は無い。行を足すと `consumer_ledger_test_support.rs` の見本と `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` の檻も足す必要がある。 |

固定している試験（どちらも要件 8.1 で書き換えが要る）:

- `crates/areka-ghost/src/script_raise_sink_tests.rs:55` の `other_commands_are_skipped_without_warning`（`raiseother`・`notifyother` を担当外として読み飛ばす）。新しい受け口を別に作るなら、この試験はそのまま通る。
- `crates/areka/src/mcp/check_script_judge_tests.rs:553` の `ordinary_script_reports_only_the_raise_nobody_handles`（`\![raiseother,OnX]` を担当の無い命令として報告する）。表に行を足すと赤になるので直す。

brief に無かった前例（使える）:

- `change::on_property_event`（`schedule/change.rs`）: 任意の名前の GET を、トークの番号で捨てずに送る腕。要件 2.8（送り手の台本が変わっても捨てない）にそのまま合う形。
- `sstp::on_notify`・`on_notify_reply`（`schedule/sstp.rs`）: 任意の名前の GET と、結果を返信端で 1 回だけ返す形（`SstpNotifyOutcome`）。ただし GET だけで、出どころは MCP・post に固定されている。
- `TalkSender::Ghost(String)`（`crates/areka-talk/src/meta.rs:37`）: 「実行するゴーストと別のゴースト」を表す枠が既に在り、本番では使われていない。`\![raiseother]` の返事の台本の送り手に当てられる。
- `BalloonLifecycleSink`（`crates/areka-runtime/src/talk_lifecycle.rs`）: dispatcher がトークを再生へ渡す時に複製され、落ちる時に `TalkEnded` を送る受け口。「画面に出始めた・出し終えた」を UI へ運ぶ道の前例。

## 3. 指定された確かめ（a〜d）

### 3.1 (a) `ghost_call.rs` の名前の解き方は起きている席の突き合わせに使えるか

そのままでは使えない。

- `request_ghost_call_with` は目録（置き場のフォルダの一覧＝`list_ghosts` で fs を読む）を引き、`resolve_switch_target`（`ghost_switch_entry.rs:78`）で項目を決めてから、`seat_running(world, folder)` でその項目が動いている席を探す。突き合わせの相手は目録で、起きている席ではない。
- `resolve_switch_target` の決まりは「`descript.txt` の `name` と大文字小文字を区別して突き合わせ、一致が無ければフォルダ名と突き合わせる」。特別な名前（`random` ほか）も解く。
- 起きている席のゴースト名は席の entity の `GhostSeatNames.name`（`areka-placement/src/seat.rs:44`）に在る。`ghost_seats::seat_names` が `descript.txt` の `name`、空ならフォルダ名を入れる。`seat_ghost_name(world, seat)` で引ける。

このため `\![raiseother]` の宛先は「`recipients` の席を回して `GhostSeatNames.name` と字面で比べる」小さな関数で書けて、目録も fs も読まない。決めの要る所は次の 3 つ（§6 の議題 6）。

1. ghost-call と同じに、名前が一致しないときフォルダ名でも突き合わせるか。要件 1.5 は「ゴースト名を字面で」と書き、Boundary は「突き合わせの決まりは ghost-call の持ち物を使う」と書いていて、ghost-call の決まりにはフォルダ名の後追いが含まれる。
2. 別のフォルダの 2 体が同じ `name` を持つとき、全部へ送るか、1 体だけか（ukadoc の UUID の決まりは「表示中、無ければ起動の並びの先頭」）。
3. 送り手と同じ名前のほかのゴーストが居るとき、要件 1.6 の「自分の名前は `notfound`」をどう読むか。

### 3.2 (b) 「画面に出始めた」「出し終えた」を見られる所

kanade の中と dispatcher の中で、時がずれる。

| 見る所 | 始め | 終わり | 交代モードで持たれた台本 | 台本・イベント名・Reference |
|---|---|---|---|---|
| kanade の `start_talk`（`schedule/mod.rs:150`）と `Input::TalkDone` | `Action::StartTalk` を出した時。翻訳（`OnTranslate`）が挟まると、さらに後で出す | `TalkDone` を受けた時 | 持たれている間も「始めた」になる。`DropHeld` で捨てた台本にも `TalkDone(Interrupted)` が来る | 台本は `ActiveTalk.script` に在る。イベント名と Reference は `translate::before` が応答の時に控える `SourceEvent`（`events.rs:833`）に在るが、`ActiveTalk` へは残していない |
| dispatcher の `play`（`crates/areka-ghost/src/dispatcher.rs:328`） | 門が `Pass` を返した時か `ReleaseHeld` の時。ここで各受け口の `begin_talk(talk_id, origin, &meta)` が呼ばれる | `on_done` で `TalkGate::ended`。受け口の複製が落ちる時（`BalloonLifecycleSink` の `TalkEnded`） | 持たれている間は呼ばれない。捨てた台本では一度も呼ばれない | `StartTalk` の全部（`script`・`meta`）を持つ。受け口の `begin_talk` は `meta` しか受けないので、台本とイベント名を受け口へ渡すには `TalkMeta` に欄を足すか、別の道で結ぶ |
| `SeatGate`（`ghost_swap/gate.rs`） | `admit(&StartTalk)` は「問われた時」で、`Hold` の台本の再生の始まりは門の外（`ReleaseHeld`）で起きる | `ended(talk_id)` | 状態機械（`Board`）は知っている | `StartTalk` を借りて見られる |

要件 6.4（隠れているゴーストの台本が順番待ちの間は喋り始めたことにしない）を満たすのは dispatcher の `play` だけ。brief の推す形 4（「kanade が台本の再生を始める直前と終えた直後に知らせる」）は交代モードでこの要件と食い違う。

利用者の中断（要件 6.6 の `break`）を知っている所:

- kanade: `schedule/user_break.rs` が受けたトークを `state.user_break_talk` に控え、完了の後に `OnBalloonBreak` を送るかを決める。受けるかの判断（押されたバルーンのトークが今のトークか）は kanade が持つ。
- UI: 押下の処理が `KanadeMsg::UserBreak { talk_id }` と `TalkLifecycleSignal::UserBreak` を送る。kanade が断った中断も UI 側では見える。
- dispatcher の `TalkEndReason` は `Ended`・`Quit`・`Interrupted` の 3 つで、中断と置き換えと閉じる指示を分けない。

### 3.3 (c) `10.send_failure.toml` の `OnNotifyOtherFailure`

brief の指摘は当たらない。`doc/shiori/fragments/events/10.send_failure.toml` の `OnNotifyOtherFailure` の行は、説明「`\![notifyother]` が失敗した際に発生。」・`category = "send_failure"`・Reference0〜3（3 は可変長）の欄がそろっていて、`OnRaiseOtherFailure` の行と同じ形をしている。このファイルは `b058ad9a7`（#7 の分割）から変わっていない。

`\a` の説明は `28.other.toml` の `OnAITalk`（`OnOtherGhostTalk` の直前の行）のもので、取り違えたと思われる。`28.other.toml` の `OnOtherGhostTalk` の行も Reference0〜5 がそろっている。要件 8.4 の「確かめて違う所を直す」は残るが、今のところ直す所は見つかっていない（ukadoc の原文との 1 字ずつの照合はしていない）。

### 3.4 (d) 1,000 行の手前のファイル

| ファイル | 行数 | この spec で触る見込み |
|---|---|---|
| `crates/areka-kanade/src/schedule/events.rs` | 986 | 許可表に 3 つ（ukadoc の URL の注釈つきで 6 行）足すと 992。イベントの組み立ての関数を足す余地は無い＝新しいファイルへ |
| `crates/areka-kanade/src/schedule/steady.rs` | 927 | 応答の腕を足すなら新しいファイルへ。`script_raise.rs` の形（`mod.rs` の `route` から直に呼ぶ）なら触らずに済む |
| `crates/areka-kanade/src/actor.rs` | 896 | `KanadeMsg` の腕を足すと、振り分け（139〜230 行）・`ShioriRequest` の名札（507 行）・送出の檻（729 行）の 3 か所に腕が増える。数十行で収まる |
| `crates/areka-kanade/src/schedule/mod.rs` | 760 | `route` に腕を足す |
| `crates/areka-kanade/src/msg.rs` | 675 | `KanadeMsg`・`EventId` に腕を足す |
| `crates/areka-kanade/src/schedule/types.rs` | 433 | `Input` に腕を足す |
| `crates/areka-runtime/src/consumer_ledger.rs` | 424 | 3 行と `CommandConsumer` の腕 |

`EventId` に腕を足すと、`request_origin.rs` の `of_event`（既定の腕を置かない＝コンパイラが求める）・`msg.rs` の `as_str`・`actor.rs` の 2 か所が必ず変わる。

## 4. 要件ごとの対応表

印: **在る**（今の物で足りる）・**足す**（前例の形で書ける）・**欠け**（仕組みが無い）・**不明**（調べが要る）・**制約**（今の形が縛る）

| 要件 | 使える物 | 状態 |
|---|---|---|
| 1.1〜1.3 宛先・複数の名前 | `recipients`・`GhostSeatNames` | 足す（名前の比べ方は §3.1） |
| 1.4 `__SYSTEM_ALL_GHOST__` | `recipients(world, &[sender])` | 足す。自分を含むかは不明（SSP） |
| 1.5〜1.7 起きているゴーストだけ・自分・UUID | §3.1 | 足す。フォルダ名の後追い・同名の扱いは議題 |
| 1.8 イベント名が無い | `ScriptRaiseCueSink` の `script_raise_empty_event` | 足す |
| 1.9 待たない | 受け口は送りっぱなし | 在る |
| 2.1・2.2 GET／NOTIFY で受け手へ | `on_property_event`・`script_raise` の形 | 足す（kanade の新しい腕） |
| 2.3 名前で絞らない | `EventId::ScriptRaise` と同じ扱い（`validate_notify` だけ） | 足す |
| 2.4 `SenderType` を区別 | `ScriptOrigin::RAISE`＝`internal,raise` | **制約**: 仮の値が `\![raise]` と同じ（§7 の 1） |
| 2.5 external を上げない | `ScriptOrigin::lowered_by`・`begin_talk` の出どころ | 足す |
| 2.6 返事は置き換え | `value_replaces_active_talk`（既定で置き換え） | 在る（新しい名札を除外に入れなければ置き換える） |
| 2.7・2.8 達していないタグ・送った後 | 受け口は届いた cue だけを送る・`on_property_event` は番号を見ない | 在る／足す（`script_raise` の番号の照合は写さない） |
| 3.1〜3.5 失敗のイベントと Reference | `RaiseEvent`（許可表に足す） | 足す。1 つのタグの結果をまとめる控えは**欠け**（UI 側に新しく作る） |
| 3.6 204 を失敗に | `RaiseOutcome::NoReply` | **制約**: 204・空の 200・エラー応答が同じ値に潰れる（§7 の 2） |
| 3.7 NOTIFY の 400・500 | `round_trip_request`・`Shiori3Client::notify` | **欠け**: NOTIFY の応答は SHIORI の口が読まずに捨てる（§7 の 2） |
| 3.8 受け手が落ちた・終わった | `RaiseOutcome::Failed`・返信端の `ReplyError::Dropped` | 足す |
| 3.9 全員で 0 体 | `send_to_recipients` の `other_ghost_notice_none` | 足す |
| 3.10 実行状態の理由 | `status.rs` の `ExecutionState`（SEAM） | 足す。語が違う（`minimizing`／`minimized`・`induction`／`inductionmode`・`passive`／`passivemode`）ので写しの表が要る |
| 3.11 送り手が受け付けられない席 | `is_closing`・`switch_in_flight`・`is_call_booting` | 足す |
| 4.1〜4.2 受け付けられない席 | `recipients` の絞り | 在る |
| 4.3〜4.5 交代モード | `withhold_event`・門の待ち行列 | 在る／足す |
| 5.1〜5.6 `otherghosttalk` の値 | 席ごとの受信端（起動ごとに新品） | 足す。SHIORI だけの読み直しも `switch_to` で実行系を組み直すので、起動ごとの値なら要件 5.4 は自然に満たせる |
| 6.1・6.2 before／after の配り | `send_to_recipients` の形 | 足す（許可表に `OnOtherGhostTalk`） |
| 6.3 待たない | 送りっぱなし | 在る |
| 6.4 画面で出始めた・出し終えた | dispatcher の `play`・`on_done` | **欠け**: UI へ運ぶ道が無い（§3.2） |
| 6.5 Reference0〜5 | 名前は席、台本は `StartTalk`、イベントと Reference は `SourceEvent` | **欠け**: イベント名と Reference を「画面で出始めた」所まで運ぶ道が無い |
| 6.6 `break` | kanade の `user_break_talk`・UI の押下 | 足す。どちらを元にするかは議題 |
| 6.7 イベントの返事でない台本 | `SourceEvent` が無い時 | 足す |
| 6.8 出どころで絞らない | dispatcher はどの台本も同じ道を通る | 在る |
| 6.9〜6.10 自分・受け付けられない席・順番待ち | `recipients`・`withhold_event` | 在る |
| 6.11 連鎖を止めない | 何もしない | 在る。止まらない往復は SSP の測りが要る |
| 6.12 204・空 | `StartTalk` が出ない | 在る（空白だけの台本の扱いは要確認: `has_script` は空白だけも台本に数える） |
| 7.1 長さで切らない | `RaiseEvent.references` は `Vec<String>` | 在る。ただし受け手ごとに `String` の写しが 1 つ要る（§7 の 5） |
| 7.2 画面を止めない | UI のスレッドでの写しと送り | 足す（写しの回数を設計で数える） |
| 7.3・7.4 記録・メッセージボックス無し | 記録の規律 | 足す |
| 7.5 仕組みを変えない | 受け手の SHIORI に送って返事を再生するだけ | 在る |
| 8.1 `check_script` | `CANONICAL_ROWS` | 足す（試験 2 本の扱い §2） |
| 8.2 ほかの `\![…]` を変えない | 受け口は自己選別 | 在る |
| 8.3 台帳の 6 行 | `doc/ukadoc-coverage/ledger/{sakura-script,shiori}.toml` の 6 行はどれも `absent`・`owner = ""`・`D4` | 足す |
| 8.4 fragments | §3.3 | 在る（直す所は今のところ無い） |
| 8.5 §8 の記録 | `doc/COMPAT_ARCHITECTURE.md` §8（123 行目から） | 足す |
| 8.6 2 体の試験 | `ghost_seats_pair_*_test_support.rs` | 在る |

## 5. 実装の形の案

3 つの働き（送る・失敗を返す・喋りを知らせる）のうち、送ると失敗を返すは前例の延長で、どの案でも形はほぼ同じになる。案が分かれるのは「喋りの知らせをどこで取るか」と「kanade の新しい口の形」。

### 共通の部分（どの案でも同じ）

- areka-runtime に台本の受け口を 1 つ足す（`BootCueSink` を自分で実装し `begin_talk` で安全度を受ける。`ScriptRaiseCueSink` と同じ）。`raiseother`・`notifyother`・`("set","otherghosttalk")` を受け、席ごとの受信端へ送る。`runtime_sinks` の末尾に足し、受信端は `hold_switch_lines` で席の表へ移す。
- areka-session に新しいファイルを足す: 受信端を汲む系・宛先を引く関数・1 つのタグの結果をまとめる控え（返信端を毎フレーム覗く。`reload.rs` の `AwaitingDestroy` と同じ形）・失敗のイベントと `OnOtherGhostTalk` の Reference の組み立て。
- `ALLOWED_EVENT_IDS` に `OnOtherGhostTalk`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure` を足し、送り手への失敗と知らせは今の `RaiseEvent` で送る。

### 案 A: kanade の中で取る（brief の推す形）

kanade が `start_talk` と `TalkDone` で `KanadeNotice` の新しい腕（始め・終わり。台本・`SourceEvent`・中断の印つき）を出し、UI が配る。

- 良い所: 台本・イベント名・Reference・中断の印がすべて kanade の 1 か所に在る。`BootTalkEnded` を一般にした形で、UI 側の受けも `ghost_switch_notice.rs` の延長。
- 悪い所: 交代モードで持たれた台本も「始めた」になり、要件 6.4 を満たさない。翻訳の待ちの間も始めたことになる。`DropHeld` で捨てた台本に「終わった」が出る。`schedule/mod.rs`・`steady.rs` の相の扱いへ手が入る。

### 案 B: dispatcher の受け口で取る

`begin_talk` と複製の落ちる時を使う受け口（`BalloonLifecycleSink` と同じ形）を足し、`TalkMeta` に「元のイベント（名前と Reference）」と台本（`Arc<str>`）の欄を足して kanade が詰める。

- 良い所: 門を通った後にだけ呼ばれるので、要件 6.4 をそのまま満たす。捨てた台本では何も出ない。MCP の台本・起動の台詞も同じ道を通る。
- 悪い所: `TalkMeta`（areka-talk）に欄が増え、kanade の `start_talk` と翻訳の差し替え（`translate.rs`）が欄を詰める。台本は `StartTalk.script` と別に 1 つ写しを持つ（知らせを頼んだゴーストが居なくても毎回）。中断の印は受け口から見えないので、UI の押下（`talk_id` つき）と結ぶか、kanade から別に運ぶ。

### 案 C: 取る所と中身を分ける（折衷）

画面の始めと終わりは案 B の受け口で取り（`talk_id` と時だけ）、中身（台本・`SourceEvent`・中断の印）は kanade が `KanadeNotice` で `talk_id` つきで送る。UI が `talk_id` で 2 つを結ぶ。

- 良い所: `TalkMeta` に欄を足さない。要件 6.4 を満たす。中断は kanade の判断（`user_break_talk`）を使える。
- 悪い所: 2 本の線の届く順が決まらないので、UI 側で片方を待つ控えが要る（席ごと・`talk_id` ごと）。控えの掃除（席の終わり・切り替え）も要る。

### kanade の新しい口の形（3 案）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| ⓐ `KanadeMsg` に新しい腕と `EventId` に新しい腕（例: ほかのゴーストから届いたイベント） | `on_property_event` の判断（相・保留・検査）を写し、返信端で結果を返す | 出どころ（`SenderType`）と応答の名札を型で分けられる。トークの番号で捨てない | `msg.rs`・`actor.rs`・`types.rs`・`mod.rs`・`request_origin.rs` に腕が増え、並走の spec（`parallel-visual-script`・`mouse-hover-event`・`end-task-helper-tree`）と重なる |
| ⓑ `RaiseEvent` を広げる（許可表の外も通す型を足す） | 今の腕と返信端を使う | 腕が増えない | 許可表を通す今の決まりに例外が入り、`RaiseEvent` の文書と檻を書き直す |
| ⓒ `SstpNotify` を使う | 任意の名前の GET と返信端が既に在る | 足す物が少ない | GET だけ。出どころが MCP・post に固定（`external,sstp`）。応答の台本の送り手が道具になる |

## 6. 議題の候補（要件の議論へ）

1. **喋りを取る所**: 案 A・B・C のどれにするか。要件 6.4 を守るなら A は外れる。
2. **元のイベント名と Reference を運ぶ道**: `TalkMeta` に欄を足すか、kanade の知らせと `talk_id` で結ぶか。翻訳を挟む台本では、Reference4 に翻訳の前と後のどちらの台本を入れるか（SSP の測りが要る）。
3. **kanade の新しい口**: ⓐ・ⓑ・ⓒ のどれにするか。返信端の結果に状態の番号を載せるか。
4. **`SenderType` の値**: 要件 2.4 の仮の値 `internal,raise` は `\![raise]` と同じ。区別を求めるなら新しい語（例: `SenderWord` の追加）が要り、値は SSP の測りで決める。
5. **状態の番号の取り方**: 要件 3.6・3.7 の「204」「400」を出すには、kanade の `round_trip_request` がエラー応答を 204 に写す所と、`Shiori3Client::notify` が NOTIFY の応答を読まずに捨てる所を変える。areka-shiori-client は brief の触るファイルの見積もりに入っていない。変えないなら、理由を `204` に寄せる（エラー応答も `204`）か、NOTIFY の失敗は送れたものとして扱う。
6. **名前の突き合わせ**: フォルダ名の後追いをするか、同じ名前の 2 体をどう扱うか、送り手と同名のほかのゴースト（§3.1）。
7. **`break` の元**: kanade の受けた中断（`user_break_talk`）か、UI の押下か。置き換えで終わった台本・閉じる指示で終わった台本で `after` を送るか（SSP の測りが要る）。
8. **Reference2 の種類**: §7 の 4 のとおり、`sstp-send`・`owned`・`notranslate` にも今の areka に出どころが在る。`OnTranslate` の Reference1（同じ語の並び）は今は常に欠番。そろえるかを決める。空にするか欠番の印にするかも決める（今の欠番の印は `OnTranslate` の Reference1 だけに許している＝`actor.rs` の `clean_references`）。
9. **失敗のイベントの再生の時**: 送り手はまだ `\![raiseother]` を書いた台本を喋っている途中のことが多い。`OnRaiseOtherFailure` の返事は今の決まり（`value_replaces_active_talk`）なら送り手の台本を置き換える。`notfound` だけなら同じフレームで決まるので、台本の途中で切れて見える。SSP の測りが要る。
10. **1 つのタグの結果を待つ長さ**: 受け手の 1 体が返事に時間をかけると、失敗のイベントが遅れる。上限を置くか（置くなら値）。
11. **`otherghosttalk` の値の置き場**: 起動ごとに新品になる受信端と同じ寿命で持つか、席の表（`GhostSeatForgetters`）に持って切り替え・読み直しで消すか。
12. **順番待ちの受け手**: `withhold_event` をそのまま通すと `info!` が残り、要件 4.4 の「失敗に含める」は呼び手が結果を見て足す。理由の語（仮の決めは `notfound`）。
13. **止まらない往復**: 2 体が互いに `after` で返事をし続ける場合。要件 6.11 は止めないと決めているが、SSP の測りの結果しだいで変わる。

## 7. 要件の前提と食い違う所

1. **要件 2.4**: 仮の決め `internal,raise` は、自分宛ての `\![raise]` が今送っている値と同じ（`ScriptOrigin::RAISE`・`crates/areka-talk/src/origin.rs:174`）。このままでは「自分宛ての `\![raise]` と区別できる値にする」を満たさない。
2. **要件 3.6・3.7**: kanade の `round_trip_request`（`actor.rs:611`）は SHIORI のエラー応答（400・500）を GET なら 204（`NoContent`）、NOTIFY なら完了（`Notified`）に写す。`RaiseOutcome::NoReply` は 204・空の 200・エラー応答・NOTIFY の完了をまとめている。さらに `Shiori3Client::notify`（`crates/areka-shiori-client/src/client.rs:212`）は NOTIFY の応答を解析せずに捨てるので、NOTIFY の 400・500 は kanade まで届かない。要件 3.7 を満たすには areka-shiori-client の変更が要る。要件 3.6 は「204 と空の 200 とエラー応答」を分けるかによって、kanade の写しの変更が要る。
3. **要件 6.4 と brief の推す形 4**: kanade の再生の始まり（`StartTalk` を出した時）は、交代モードの門（`TalkGate::admit` が `Hold`）と翻訳の待ちの分だけ、画面に出始めた時より早い。要件 6.4 は画面の時を求めているので、kanade の中で取る形（案 A）とは合わない。
4. **要件 6.6 と Boundary（Reference2 は `break` だけに出どころが在る）**: MCP の `sakurascript` の台本は Owned SSTP の SEND として扱っている（`ScriptOrigin::MCP_SEND` は `SstpKind::Owned`）。SHIORI の post にも `notranslate` の指定が在る（`SstpAsk.notranslate`）。`sstp-send`・`owned`・`notranslate` には今の areka にも出どころが在ると読める。一方で同じ語の並びを持つ `OnTranslate` の Reference1 は「areka には出所が無い」として常に欠番にしている。どちらにそろえるかを決める必要がある。
5. **要件 7.1・7.2 と brief の推す形 4（台本を受け手の数だけ写さない）**: `KanadeMsg::RaiseEvent` の Reference は `Vec<String>` で、受け手ごとに Reference4（台本の全文）の `String` を 1 つ作る必要がある。共有できるのは UI 側で配る直前までで、受け手の数だけの写しは今の口の形では避けられない。要件の文（長さで切らない・画面を目に見えて止めない）とは食い違わないが、設計で写しの回数と UI のスレッドでの所要を数える必要がある。
6. **要件 8.4 と brief の Current State**: brief が挙げた `OnNotifyOtherFailure` の行の誤りは HEAD に無い（§3.3）。要件 8.4 は「確かめて直す」なので要件の文は変えなくてよいが、Scope の「2 つのファイルの誤りの直し」は今のところ空になる。
7. **要件 1.5 と Boundary（名前の突き合わせは ghost-call の決まりを使うだけ）**: ghost-call の決まりは目録が相手で、フォルダ名の後追いを含む（§3.1）。要件 1.5 の「ゴースト名を字面で」と、使うと書いた決まりが一致しない。

## 8. 規模と危うさ

- 規模: **L（1〜2 週）**。areka-runtime・areka-session・areka-kanade・areka-talk の 4 クレート（状態の番号を取るなら areka-shiori-client も）にまたがり、約 25〜28 ファイル。新しい仕組みは UI 側の控え（タグの結果のまとめ・喋りの知らせの結び）と kanade の新しい口の 2 つ。
- 危うさ: **中〜高**。前例の形は在るが、⑴ 画面の時を取る道が新しく、スレッドをまたぐ順の決まりを設計で詰める必要がある、⑵ 【SSP に合わせる】の 9 項が未測定で、測りの結果で要件の文が変わりうる、⑶ kanade の `msg.rs`・`actor.rs`・`mod.rs`・`types.rs` が並走の spec と重なる。

## 9. 設計へ持ち越す調べ（Research Needed）

SSP の MCP で測るもの（要件の【SSP に合わせる】と §6 の議題から）:

- `\![raiseother]` で届いたイベントの `SenderType`・`SecurityLevel`（要件 2.4・2.5）
- `__SYSTEM_ALL_GHOST__` が送り手を含むか（要件 1.4）・自分の名前を書いたとき（要件 1.6）
- 204・空の 200 を失敗に数えるか、理由の綴り（要件 3.6）
- `\![notifyother]` の受け手が 400・500 を返したとき（要件 3.7）
- 受け手が喋っている最中の返事を置き換えるか後に並べるか（要件 2.6・6.13）
- 失敗のイベントの返事が送り手の今の台本を置き換えるか（§6 の 9）
- `OnOtherGhostTalk` の返事がさらに知らせを呼ぶか（要件 6.11）
- `before` のとき喋る側が待つか（要件 6.3）
- Reference4 が翻訳の前か後か、置き換え・閉じる指示で終わった台本に `after` が来るか、MCP の台本で Reference2 に何が入るか（要件 6.5〜6.8）
- フォルダ名で宛先を書いたとき届くか・同じ名前の 2 体（§3.1）

コードで詰めるもの:

- 「画面で出始めた」の知らせと中身を `talk_id` で結ぶときの届く順（案 C）
- 受け手の数 × 台本の長さの写しの所要（要件 7.2）
- 状態の番号を areka-shiori-client から kanade まで運ぶ型の変更の範囲（`ShioriFailure::Shiori` は今は文字列だけを持つ）

## 10. 設計への申し送り

- 送る・失敗を返すの 2 つは、共通の部分（§5）と kanade の口 ⓐ の組み合わせが前例に一番近い。決める前に議題 3〜5 の答えが要る。
- 喋りの知らせは要件 6.4 を残すなら案 B か C。どちらでも dispatcher の `play` が取る所になる。
- `events.rs` は 992 行になる見込みなので、イベントの組み立ての関数は新しいファイルに置く。`steady.rs` に手を入れずに済む形（`script_raise.rs` と同じく `route` から直に呼ぶ）を先に探す。
- 試験 2 本（§2）の書き換えと、台帳の見本・檻の追加を忘れない。

## 11. SSP の測り（2026-12-18・SSP/2.9.46）

測り方: SSP を起こし、`窓際のぱすたさんDEBUG`（pasta・SHIORI/3）と `．さくら`（`dot_sakura`・華和梨・SHIORI/2.x）の 2 体を並べた。`．さくら` は SSP が SHIORI へ送った要求を全部 `ghost\master\ssp_shiori_log.txt` に残すので、これを受け手・送り手にして差分を読んだ。台本は SSP の MCP の `sakurascript` で送った。バイト値 1 を含む台本は MCP では運べなかったので、SSTP の SEND（`ReceiverGhostName`）で送った。測り終えて SSP は落とした。設定の変更・読み直し・ゴーストの切り替えはしていない。`窓際のぱすたさんDEBUG` は名前の決まっていないイベントに 204 を返す（`OnMouseDoubleClick` を raiseother で送っても 204）。

| # | 台本（送り手） | 測った結果 | 効く要件 |
|---|---|---|---|
| 1 | `\![raiseother,．さくら,OnOgtProbeRaise,r0val,r1val]`（ぱすた） | `．さくら` へ GET で届いた。`Event: OnOgtProbeRaise`・`Reference0: r0val`・`Reference1: r1val`・`SecurityLevel: local`・`Sender: ぱすた`（送り手の本体側名）。SHIORI/2.x の受け手なので `SenderType` は見えない | 1.1・2.1・2.4 |
| 2 | `\![raiseother,存在しないゴースト,OnOgtProbeNF,a0,a1]`（．さくら） | `OnRaiseOtherFailure`: `Reference0: notfound`・`Reference1: 存在しないゴースト`・`Reference2: OnOgtProbeNF`・`Reference3: a0`・`Reference4: a1`。`Sender: SSP` | 3.1・3.3・3.5 |
| 3 | `\![raiseother,窓際のぱすたさんDEBUG,OnOgtProbe204,b0]`（．さくら） | 受け手が 204 を返し、`OnRaiseOtherFailure`: `Reference0: 204`・**`Reference1: ぱすた`（受け手の本体側名。書いた名前ではない）**・`Reference2: OnOgtProbe204`・`Reference3: b0` | 3.3・3.6 |
| 4 | `\![notifyother,窓際のぱすたさんDEBUG,OnOgtProbeNotify,c0]` と `\![notifyother,存在しないゴースト,OnOgtProbeNotifyNF,c1]`（．さくら） | 204 を返した前者は失敗にならない。後者だけ `OnNotifyOtherFailure`（`notfound`・`存在しないゴースト`・`OnOgtProbeNotifyNF`・`c1`） | 3.2・3.7 |
| 5 | `\![raiseother,__SYSTEM_ALL_GHOST__,OnOgtProbeAll,d0]`（．さくら） | 送り手の `．さくら` には届かない。ぱすたの 204 で `OnRaiseOtherFailure`（`204`・`ぱすた`・`OnOgtProbeAll`・`d0`） | 1.4・3.4 |
| 6 | `\![raiseother,．さくら,OnOgtProbeSelf,e0]`（．さくら・自分の名前） | 自分には届かず、**失敗のイベントも来ない**（黙って捨てる） | 1.6 |
| 7 | `\![raiseother,存在しないA<01>窓際のぱすたさんDEBUG<01>存在しないB,…]`（．さくら・SSTP で送った） | `OnTranslate` の `Sentence` にはバイト値 1 が届いていたが、**どこにも届かず、失敗のイベントも来ない** | 1.3・3.4 |
| 8 | `\![raiseother,存在しないA<01>．さくら,OnOgtProbeMulti3,h0]`（ぱすた・SSTP で送った） | `．さくら` に届かない。7 と合わせ、SSP/2.9.46 はバイト値 1 区切りの宛先を扱っていない（ukadoc とは違う） | 1.3 |
| 9 | `．さくら` に `\![set,otherghosttalk,true]`、ぱすたへ MCP で `\0OGTプローブの台詞です。\e` | `．さくら` へ `OnOtherGhostTalk`: `Reference0: 窓際のぱすたさんDEBUG`・`Reference1: ぱすた`・**`Reference2: sstp-send,owned`**・`Reference3:`（空）・`Reference4: \0OGTプローブの台詞です。\e`・`Reference5:`（空） | 6.5・6.7・6.8 |
| 10 | 9 の続き（ぱすたの `OnSecondChange` の返事。`\![bind,…]` だけで文字の無い台本） | これも `OnOtherGhostTalk` が来た。`Reference2:`（空）・`Reference3: OnSecondChange`・`Reference5: 143<01>0<01>1<01>1<01>0`（バイト値 1 区切り） | 6.5・6.12・語「喋る」 |
| 11 | `．さくら` に `\![set,otherghosttalk,before]`、ぱすたへ `\0BEFOREプローブ開始\_w[4000]終わり\e` | 台本を送った直後（07:39:59.35）に `OnOtherGhostTalk` が届いた。4 秒の待ちの後には来ない（`before` は始めの 1 回だけ） | 6.2 |

測れなかったもの: SHIORI/3 の受け手での `SenderType`（受け手の要求を残すゴーストが SHIORI/2.x だけだった）・受け手が喋っている最中の返事を置き換えるか（受け手が 204 しか返さなかった）・失敗のイベントの返事が送り手の台本を置き換えるか・`OnOtherGhostTalk` の返事がさらに知らせを呼ぶか・`before` で喋る側が待つか・`notifyother` の 400／500・フォルダ名の宛先・同じ名前の 2 体。

## 12. 要件の議論で設計へ回した事項

要件の議論（2026-12-18）で、次は how の判断として設計（`/kiro-design`）で決める。

1. 喋りを取る所（§5 の案 B か C。要件 6.4 を残すので案 A は使わない）と、取った時と中身を結ぶ道（`TalkMeta` に欄を足すか、kanade の知らせと `talk_id` で結ぶか）。
2. Reference4 に入れる台本を翻訳の前と後のどちらにするか（SSP の測りでは `OnTranslate` が 400 を返したので見分けられなかった）。
3. kanade の新しい口の形（§5 の ⓐ・ⓑ・ⓒ）と、返信端の結果に状態の番号を載せる型。
4. `break` の元を kanade の受けた中断（`user_break_talk`）にするか、UI の押下にするか。
5. 1 つのタグの結果を待つ控えの形と、待つ長さに上限を置くか（要件 3.8 の「返事の前に落ちた・終わった」を満たす範囲で）。
6. `otherghosttalk` の値の置き場（受信端と同じ寿命か、席の表か。要件 5.4 の戻し方を満たす方）。
7. 受け手の数だけ作る台本の写しの所要（§7 の 5・要件 7.2）。
8. `events.rs`（992 行の見込み）を超えないように、イベントを組む関数を新しいファイルへ置くこと。
9. 議題 10 の決め（要件 4.3〜4.8）で、`\![raiseother]` の返事を待ち行列の先頭側へ置く口を `crates/areka-session/src/ghost_swap/board.rs`（563 行）に足す。入れ替えで捨てる台本の記録と、`withholds_events` をこの 2 つのタグに当てはめない枝も要る。触るファイルが棚卸57の見積もりに加わるので、同じウェーブの spec と重ならないことを設計の段で確かめる。

## 13. 設計の段の調べと決め（2026-12-18）

### 13.1 調べ方

- 調べの種類: 既存の仕組みへの拡張（light）。新しい依存は無いので、外の資料は読んでいない。
- コードの調べは 3 つの下請け（kanade の口・受け口と dispatcher・areka-session の席の表と交代モード）に分け、要点だけを受け取った。設計の判断はこの文書と `design.md` で行った。
- 読んだスキル・規律: `kiro-spec-design`（設計の規律・light の調べ・統合・審査）・`japanese-writing`（文の書き方）・開発者の決め（イベントを投げて台本を再生する仕組みを壊さない・1 フレーム遅らせず状態の形で解く・あるべき形で選ぶ・台本の大きさを甘く見ない・写す物を軽くする・ログの無い失敗を作らない・決まった結果の試験で覆う）。

### 13.2 新しく分かった事実

- 受け口の `begin_talk(talk_id, origin, &meta)` は dispatcher の `play` でだけ呼ばれ、門で持たれた開始・捨てられた開始では呼ばれない。受け口の複製は、最後まで進んだとき・`Close` で止められたときのどちらでも、`send_done` の前に落ちる（`areka-sakura/src/drive.rs`）。
- `TalkMeta` は `runner` と `sender` だけを持つ。`TalkSender::Ghost(String)` は本番で使われていない（`sender_name()` の外に読む所が無い）。
- kanade の `step` の出口（`talk_meta::stamp_runner`）は、kanade が出すすべての `StartTalk` が通る 1 か所。翻訳へ預けた開始は、翻訳の後の step の出口を、翻訳の後の台本で通る。
- 元のイベント（`SourceEvent`）は `translate::before` が応答のときに取り出し、翻訳へ預ければ `TranslateWait.source`、待ちの列なら `Waiting.source` に在る。`StartTalk` へは残らない。
- 利用者の中断は、kanade が受けた時点（`state.user_break_talk` を立て、`Action::CancelChoice` を返す）で決まり、その後で dispatcher が `Close` する。受け口の複製が落ちるのはさらに後。
- 再生中に返った、置き換えない出どころの台本は今は捨てている（`steady.rs` の `steady_value_during_talk`）。後で再生する列（`WaitQueue`）は SSTP の `nobreak` と post が使っている。
- `RequestHeaders.sender` は借用の文字列で、送り手の名前を動的に載せられる。`OriginWire.sender` は `&'static str` なので、`headers_of` で上書きする。
- `Board.queue` は後ろへ足すか、同じ持ち主の項目を場所を保って入れ替えるだけ。列の先頭の番は、表示中のトークが休んでから `OCCUPANCY`（15 秒）待つ。
- areka-shiori-client の GET は 400・500・`ErrorLevel` だけを `Err(Status)` にする。200 で Value の無い応答は 204 と同じ `Ok(None)`。NOTIFY は応答を読まない。NOTIFY の呼び手は kanade の `shiori/real.rs` だけ。
- 新しい系は、`ghost_session.rs` に触らずに `ghost_call_progress::register` から登録できる。新しい線は `install_lines`（預ける）と `bind_pending_switch_lines`（席へ移す）の 2 か所で、起動・切り替え・SHIORI の読み直しのすべてを覆える。`hold_switch_lines` の引数は変えなくてよい。

### 13.3 §12 の各事項の決め

| §12 | 決め | 退けた案と理由 |
|---|---|---|
| 1 喋りを取る所・中身を結ぶ道 | 案 B。受け口の `begin_talk` と複製の Drop で取り、中身は kanade が `TalkMeta.spoken`（`Arc<SpokenTalk>`）に載せる | 案 A は要件 6.4 に合わない。案 C は 2 本の線の届く順が決まらず、UI に結び付けの控えと待ちが要る（1 フレームの遅れか控えの掃除が増える） |
| 2 Reference4 | 翻訳の後の台本（step の出口で封をする） | 翻訳の前の台本は kanade が残していない。残すと台本の写しが 1 つ増える。Open Question 1 |
| 3 kanade の口 | ⓐ。`KanadeMsg::OtherGhostEvent`・`EventId::OtherGhost`・`OtherGhostOutcome`（`Declined{status}`）。番号は `ShioriFailure::Status` と、往復の結果に添える番号で運ぶ | ⓑ は許可表の決まりに例外が入る。ⓒ は GET だけで出どころが MCP に固定。`ShioriOutcome` に腕を足す案は、応答の扱いの網羅の match をすべて動かすので取らない |
| 4 `break` の元 | kanade が受けた中断。受けた時点で `SpokenTalk.mark_broken()`。`Close` より前に立つので、受け口の `Ended` を受けた UI が読める | UI の押下は kanade が断った中断も含む。kanade から別の知らせで運ぶと、受け口の線と届く順が決まらない |
| 5 結果を待つ控え | 送り手の席の項目の `PendingTag`。毎フレーム `try_recv`。上限は置かない（SHIORI の往復の上限と、kanade が終われば返信端が落ちることで必ず決まる） | 別の上限の時間は、SHIORI の待ちの上限と二重になり、値の根拠が無い |
| 6 `otherghosttalk` の値の置き場 | 席の表の項目 `OtherGhostLink`（線の受信端と同じ項目・`bind` で作り直す） | 席の表に別の項目で持つと、切り替え・読み直しで戻す所を別に書くことになる |
| 7 写しの所要 | UI のスレッドでは `Arc` の複製だけ。台本の写しは kanade のスレッドで 1 トーク 1 回、受け手の kanade で要求を組む時に 1 回 | `RaiseEvent` の `Vec<String>` で送ると、UI のスレッドで受け手の数だけ台本を写す |
| 8 `events.rs` | 名前 2 つを許可表と置き換えの除外に足すだけ（約 992 行）。組み立てはすべて新しいファイル | — |
| 9 `board.rs` | `Held.lane`（`Answer`・`Ordinary`）。`TalkSender::Ghost` の開始を `Answer` の最後の後へ置き、同じ持ち主の待っていた開始は入れ替えて捨てる。`Answer` の先頭は `OCCUPANCY` を飛ばす | 返事を普通の列の後ろへ置くと、要件 4.4 の「先頭側」を満たさない。`StartKind` に種類を足す案は、置き換えの規則と列の並びを混ぜる |

### 13.4 統合（generalization・build vs adopt・simplification）

- 一般化: raiseother・notifyother と `OnOtherGhostTalk` は、どちらも「ほかのゴーストに関わるイベントを、共有した Reference で受け手の kanade へ送る」なので、kanade の口を 1 つ（`OtherGhostEvent`・`from` の有無で `Sender` を分ける）にした。失敗のイベントは送り手自身へのイベントで、返事の再生の決まり（今の台本の後）が名前で決まるので、今の `RaiseEvent` と許可表を使う。
- 一般化: 3 つのタグと喋りの始まり・終わりを 1 つの受け口・1 本の線にした。`\![set,otherghosttalk]` と、その後のトークの知らせの順が線の順で決まる。
- 採用: 席の表・後始末・Input の段の汲み取り・`recipients`・`withhold_event`・`reply_channel`・`WaitQueue`・`TalkSender::Ghost` を使い、新しい仕組みは足さない。
- 削った物: 実行状態の理由（`timecritical` ほか）の腕は足さない（判定の 1 か所 `reason_of` だけを用意する）。UUID の計算・待ちの上限の時間・受け手の数で写しを切り替える仕組みは作らない。棚卸の見積もりにあった `ghost_seats.rs`・`other_ghost_notice.rs`・`ghost_session_handle.rs`・`ghost_switch_notice.rs`・kanade の `change.rs` は触らずに済む。

### 13.5 危うさと手当て

- `actor.rs`（約 921 行）・`events.rs`（約 992 行）が 1,000 行に近づく → 判定と組み立ては新しいファイルへ。`events.rs` に足すのは名前だけ。
- NOTIFY の応答を読むことで、kanade の中に NOTIFY の `Failed(Shiori)` を畳まずに読む所があれば振る舞いが変わる → 最初のタスクで `ShioriCall::Notify` の道をすべて確かめる。自分宛ての `\![notify]` の試験を足す。
- `TalkMeta` の `PartialEq` を手で書く → `spoken` は中身で比べ、中断の印は比べない。試験で固定する。
- `StartTalk` を出す道が step の出口を通らなければ `spoken` が付かない → 受け口が `debug` で記録し、運行表の試験で 7 通りを覆う。
- 交代モードで返事の列が `OCCUPANCY` を飛ばすと、表示中のゴーストの見せる時間が短くなる → 設計の議論で決める（Open Question 4）。

## 14. 設計の議論の結果（2026-12-18）

- 設計の検証（GO）の重大な問題 3 つは、自明な直しとして design.md に反映した: 翻訳の `read_reply` が `ShioriFailure::Status` を `Shiori` と同じに受ける・状態を読む NOTIFY の口は他のゴーストへの NOTIFY だけに使い、今の NOTIFY は変えない・`Sender` は `SenderName::Ghost(Arc<str>)` の 1 か所から線のヘッダと記録の両方へ出す。
- 設計の 11 の議題はすべて推奨案で確定した（design.md の「決めた事項」）。設計の下書きから変えたのは 1 つだけ: 失敗のイベントは交代モードの順番待ちの問いを通さない（`resident-ghost-rotation` の決め d の「そのゴースト自身が頼んだ操作の続きは止めない」と同じ扱い）。
