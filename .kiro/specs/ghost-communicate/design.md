# Design Document: ghost-communicate

## Overview

**Purpose**: 複数のゴーストを並べる利用者へ、ゴースト同士の会話を届ける。SHIORI が応答の `Reference0` に相手の本体側名を書くと、台本を再生し終えた後で相手に `OnCommunicate` が届き、相手の返事が再生される。

**Users**: SSP 向けに掛け合いを書いたゴーストの作者は、辞書を直さずに使える。作者は `otherghostname` で、隣に誰が居るかも知る。

**Impact**: SHIORI の応答から読む見出し（`Reference*`・`Marker`・`MarkerSend`）と、起動の並びの通知 1 つが増える。kanade から UI への知らせと、UI から kanade への依頼も 1 種類ずつ増える。コミュニケートの返事と `Marker` の付いた応答では、バルーンのマーカーに文字が出る。`\![raiseother]` の宛先の引き方と失敗のイベントは変えない。

### Goals
- 応答の宛先を台本と一緒に運び、最後まで再生したときだけ `OnCommunicate` を 1 回送る。
- 受け手の扱い（置き換え・受け付けられない席・交代モードの順番）は、`\![raiseother]` の今の道をそのまま使う。
- 起きているゴーストの顔ぶれを、起動のときと変わったときに `otherghostname` で送る。
- 測りが外れたときに直す所を、決め 3 は 1 つの関数、決め 4 は受け手の kanade の中に収める。

### Non-Goals
- 利用者の入力欄からの `OnCommunicate`、SSTP の `COMMUNICATE`、`Age`、UUID での宛先。
- マーカーの絵と字を描くこと（`balloon-markers`）。
- FMO と `hwnd` の通知（`ghost-fmo`）。
- SHIORI/2.x の書き方を、測る前に決めること。測った後に、本書へ足す（「SHIORI/2.x の分」）。

## Boundary Commitments

### This Spec Owns
- 応答の `Reference*` の読み取りと、番号の上限。
- 宛先の控えと、「再生し終えたか」の判定（`kanade/schedule/communicate.rs`）。
- `OnCommunicate` の組み立て（`kanade/communicate.rs`）と、受け手を引いて渡す処理（`session/communicate.rs`）。
- 種類の語 `communicate`（`SenderType`・`OnTranslate` の Reference1・`OnOtherGhostTalk` の Reference2）を、ゴーストからの分に付けること。
- 顔ぶれの変化の口（`session/ghost_lineup.rs`）と、`otherghostname` の組み立て・送る時点（`kanade/schedule/lineup.rs`）。
- 受け手の descript の `sstp.allowcommunicate` の読み取り。
- 応答の `Marker`・`MarkerSend` の読み取りと、台詞ごとの表示の値 `TalkMeta::sstp` への書き込み（コミュニケートの返事と、`Marker` の付いた応答の分）。
- SHIORI/2.x の相手とのコミュニケートと顔ぶれの通知（測った後に足す）。
- 台帳と `doc/compat-architecture.md` の該当の行。

### Out of Boundary
- `\![raiseother]`・`\![notifyother]` の宛先の引き方・`SenderType`・失敗のイベント。
- 交代モードの待ち行列（`areka-interface` の `swap_board/board.rs`）と、`\t` の区間の判定（`sakura-time-critical`）。
- 今のサーフェスの表 `ShownSurfaces`（`currentghost-property-others`）。
- `activeghostlist`（`property-catalog-lists`）と FMO（`ghost-fmo`）。同じ「起きているゴースト」を見るが、値は各 spec が作る。
- 台本や MCP が名前を書いて頼んだ `OnCommunicate`・`otherghostname`。今の道をそのまま通す。

### Allowed Dependencies
- 向きは `areka-talk` → `areka-shiori-client` → `areka-kanade` → `areka-ghost` → `areka-runtime` → `areka-session`。逆向きの参照は作らない。`areka-parsers` は `areka-ghost` と `areka-session` から読む。
- kanade の本番のコードで `areka_shiori_client` の通信の型を引いてよいのは、今までどおり `kanade/shiori/real.rs` だけである。応答の見出しの型は、ここで kanade の型へ写す。
- kanade は席も宛先の相手も知らない。席を引くのは `areka-session` だけである。
- 新しい外部クレートは足さない。
- **先に着地していること**: `minute-hour-events`・`currentghost-property-others`・`balloon-markers`（どれも設計が `main` に在る）。`balloon-markers` は、`SstpShow`・`TalkMeta::sstp`・`Waiting::show` を作る。`currentghost-property-others` の `ShownSurfaces` が無いと、話し終えた時点のサーフェスの番号を正しく引けない（3.3）。

### Revalidation Triggers
- 応答から読む見出しか要求の見出しを足す: `capability` の見出しの表（`shiori-capability-notify` が作る `client/capability.rs`）。
- `EventId`・`OtherGhostId`・`KanadeNotice`・`KanadeMsg` の形を変える。
- 席の出入りの所（`put_session`・`take_down_seat`・`rewrite_seat_names`）を増やす・動かす: 顔ぶれの変化の口を呼ぶ所が増える。`ghost-fmo` も同じ口を使う。
- トークの終わり方（`TalkEndReason`）の意味を変える。
- 起動の並びか `Phase` を変える。
- SSP の測りが仮の答えと違う: 「測る値と仮の答え」のとおり直す。

## Architecture

パスの省略: `client/`＝`crates/areka-shiori-client/src/`、`kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`。「新」と書いたものは、今のコードに無い。

### Existing Architecture Analysis

- 応答は `ParsedResponse` → `ValueReply` → `ShioriOutcome::Value` → `Input::ShioriReply` と進む。`Reference*` は最初の段で捨てられている。
- トークの終わり方を正しく知るのは kanade の `on_talk_done`（`kanade/schedule/mod.rs`）だけである。席へ届く `OtherGhostCue::Ended` は、別の台本で置き換わったときも同じ形で来る。
- `kanade/schedule/post_settle.rs` は、再生中の台本に付いた控えを「終わったか・まだか・置き換わったか」に分けている。宛先の控えも同じ分け方にする。
- `OtherGhostEvent` に送り手の名前を付けて送ると、`Sender`、返事での置き換え、交代モードの返事の列、相の断りが今のまま働く。
- `kanade/schedule/events.rs` は 1,000 行ちょうど、`kanade/actor.rs` は 988 行である。上限は 1,000 行。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Shiori[sender SHIORI] --> Client[client reply references]
    Client --> Addr[kanade schedule communicate]
    Addr -->|Communicate notice| Deliver[session communicate]
    Deliver -->|OtherGhostEvent| Peer[receiver kanade]
    Peer --> PeerShiori[receiver SHIORI]
    Seats[seat arrival and leave] --> Lineup[session ghost lineup]
    Lineup -->|boot config and Lineup message| Names[kanade schedule lineup]
    Names --> PeerShiori
```

「混ぜる」形を採る。届ける道は `\![raiseother]` のものを使い回し、宛先の控えと顔ぶれの知らせは新しいファイルに置く。

**主な決め**（「議題」は `research.md` 10 章の番号）

| 議題 | 決め | 理由 | 採らなかった案 |
|---|---|---|---|
| 6 2.x へ送らない判断の置き場所 | `EventId` から決めた印を `RequestHeaders` の新しい欄 `v3_only` で渡し、`client/shiori2.rs` の `build_request` が真なら `None` を返す | 出どころで決まるので、台本の `\![raise,OnCommunicate]`（`ScriptRaise`）と MCP の依頼（`Sstp`）は今のまま届く。送らなかった記録 `shiori2_event_not_sent` もそのまま出る | `route` に名前を足す案は、台本と MCP の分まで止める。kanade に版を教える案は、版を知る所が 2 つになる |
| 8 応答の番号の上限 | 255。超えた番号は捨て、応答 1 つにつき警告を 1 件残す | 抜けた番号は欠番の印で埋めるので、上限が無いと番号の数だけ場所を取る。検体が応答に書くのは 2 までで、areka が送る中で多い `OnOtherGhostChanged` でも 16 である | 個数だけの上限は、`Reference4000000000` を 1 つ書かれると効かない |
| 9 `otherghostname` の位置 | `username` の応答と既定位置の照会の後、起動の台詞を求めるイベントの前 | UTF-8 を名乗る前の要求は Shift_JIS になり、日本語の名前が化ける見込みがある。SSP の並び（`capability` の後・起動の台詞の前）も守れる | `capability` の直後は、文字コードが決まる前になる |
| 10 宛先の運び方 | `ShioriOutcome` に宛先とマーカーつきの種類 `Annotated` を足し、殻が `step` の直前に `Value` と添え物（宛先とマーカー）へ分ける | `ShioriOutcome::Value(` を書く 171 行に触らない。欄を省かない `match` は、新しい種類でコンパイルが止まるので読み落としに気づける（`resources.rs` の `outcome_of` だけは `other =>` の腕が在るので、テストで固める） | 1-b は返事の往復の型を変えるので、偽の SHIORI を持つ 20 ファイルほどに触る。1-c は 171 行を直す |
| 11 起動の相 | 1 つ足す（`Phase::BootLineup`） | 殻が状態機械へ戻すのは、一括の最後の往復の結果だけである。次の GET と並べると、`otherghostname` の期限切れが消える。`capability` と同じ形になる | 並べる案はテストの直しが少ないが、失敗の扱いが起動のほかの通知と違ってしまう |
| 12 遅らせた通知の持ち主 | kanade が、まだ送っていない最新の顔ぶれを 1 つ持つ | 受けられる相かを知るのは kanade だけで、行き違いが無い。何度変わっても、最後の 1 つで済む | 席の側が持つと、相を推し量ることになる |
| 14 サーフェスの番号の出どころ | `currentghost-property-others` が作る `ShownSurfaces`（台本の順で決まる今のサーフェス）を読む。話しかけの番号は、送り手の kanade の殻が知らせを出す瞬間に読む。顔ぶれの番号は席の側が読む（`seat_surfaces`） | 話し終えた時点の番号を、台本の最後の `\s[…]` まで含めて引ける。待つ列の次の台本が始まる前に読むので、次の台本の番号も混ざらない | 今の `EmoPresenter::current_surface_id` は 1 つ前の番号を返しうる。席の側で読む案は、続けて始まる台本の番号を拾いうる。どちらも要件 3.3 を満たせない |
| 17 `sstp.allowcommunicate` の読み取り | descript を読む `areka-parsers` の `MountModel` に欄を足し、席の entity に部品として置く。`session/communicate.rs` が受け手を決めた後に見る | descript を読む所を増やさない。`sstp-receive` も同じ欄を使える。部品なので、実行系の無いテストの席でも値を置ける | kanade へ渡す案は、断ったことを送り手の側で記録するために、結果の種類が 1 つ増える |

### Technology Stack

今のワークスペースのクレート（Rust 2024）だけを使い、依存は足さない。

## 測る値と仮の答え

どれも Windows と SSP が要り、**まだ測っていない**。測ることをタスクの先頭に置き、結果は `research.md` に書く。1 と 2 が外れたときは設計の骨組みも変わるので、**開発者に報告してから直す**。

| 番号 | 測る値 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1（決め 3） | `\-` で終わる台本・別れの台詞・送り出しの台詞・中断・置き換え・選択肢のある台本で、SSP が `OnCommunicate` を送るか | 最後まで再生したら送り、ほかは送らない | `kanade/schedule/communicate.rs` の `verdict` の表だけ。知らせの形と `session/` は変わらない。要件 1.2・2.1・2.3・2.4 と `communicate_tests.rs` の表のテスト |
| 2（決め 4） | 受け手が話している間と、起動の台詞の途中に届いたとき、SSP が待たせるか | 待たせず、返事で置き換える | 受け手の kanade の中だけ。`kanade/schedule/other_ghost.rs` の `on_event` でコミュニケートだけを列に入れ、今のトークが終わった `step` の出口で送る。`OtherGhostOutcome` に「待たせた」を足し、`kanade/actor_other_ghost.rs` の `answer` が返す。送り手の側と `client/` は変わらない。要件 4.1・4.5 |
| 3（決め 7・11） | `OnCommunicate` の要求の全文（Reference1・`Sender`・`SenderType`・`Surface`・ほかの見出し） | 要件 3.1〜3.4 の形 | `kanade/communicate.rs` の `on_communicate` と `surface_header`、`areka-talk` の `ScriptOrigin::COMMUNICATE` |
| 4（決め 5） | `otherghostname` を送るきっかけ・`-1` の書き方・ほかに誰も居ないとき | 読み込みと顔ぶれの変化で送り、表示していない側は `-1`、居なければ Reference なし | 書き方は `kanade/lineup.rs` の `references`。きっかけは `session/ghost_lineup.rs` の `changed` を呼ぶ所と、`kanade/schedule/lineup.rs` の `differs` |
| 5（決め 6） | 同じ本体側名が 2 体居るときの宛先 | 1 体だけ。表示中、ほかは起きた順の先頭 | `session/other_ghost_target.rs` の `pick_one` をコミュニケートで使わず、`session/communicate.rs` で選ぶ |
| 6（決め 12） | 台本の無い応答（204・空の台本）の宛先へ送るか | 送らない | 空の台本は `verdict` の表。204 も送るなら、`client/client.rs` の `map_get_result` が値を捨てる所から直すので、開発者に報告する |
| 7 | 受け手がパッシブモード・インダクションモードの間に、SSP が `OnCommunicate` を届けるか | 届けない（正典が `OnRaiseOtherFailure` に `passivemode`・`inductionmode` を置く `\![raiseother]` と同じ） | 2 つのモードは `surface-restore-event` が作る。後に着地した側が、受け手の kanade の断りをコミュニケートにもつなぐ。届けるのが正しければ、`kanade/other_ghost.rs` の `communicate` の欄を見て断りから外す |
| 8（決め 13〜15） | `MarkerSend` の在る・無い話しかけと、`Marker` の付いた返事で、受け手のマーカーに何が出るか。いつ消えるか。`Marker` だけの応答で印の絵も出るか。`OnCommunicate` の要求に `Marker` の見出しが付くか | 在れば `MarkerSend`、無ければ `from 送り手`。返事の `Marker` が勝つ。次の台詞で消える。絵も出る。要求には付かない | 何を出すかは `kanade/schedule/communicate.rs` の `marker_show` の 1 つの関数。消える時と絵は `balloon-markers` の `StatusState`・`StatusPlan`。要求の見出しは `kanade/communicate.rs` |
| 9（要件 10） | SHIORI/2.x の相手とのコミュニケートの全部（「SHIORI/2.x の分」の表） | 決めない | 測った後に本書へ足す |

測り方は、SSP で里々のポストとクローディアを並べ、`ssp_shiori_log.txt` の要求を全部写す。1・2・5・6 は、応答に `Reference0` を付けて決まった台本を返す測り用の辞書を、検体の写しに書いて使う。SSP の版も書く。

## File Structure Plan

パスは 2026-12-23 の作業木（ソースは `main` と同じ）で確かめた。行数の「→」の右は見込みである。

### 新しいファイル

```
crates/areka-shiori-client/src/
├── reply_references.rs            # 応答の Reference の読み取りと上限
└── reply_references_tests.rs
crates/areka-kanade/src/
├── communicate.rs                 # 宛先・話し終えた知らせの型と、OnCommunicate の組み立て
├── communicate_tests.rs
├── lineup.rs                      # 顔ぶれの型と、otherghostname の Reference の組み立て
├── lineup_tests.rs
├── actor_lineup_tests.rs          # 起動の間に溜まった知らせのうち、最新の 1 つだけを送る
├── actor_egress.rs                # 送出の檻（actor.rs から移す refuse_unless_allowed・clean_references）と、欠番の例外
└── schedule/
    ├── communicate.rs             # 宛先の控え・再生し終えたかの判定・送らなかった記録
    ├── communicate_tests.rs       # 判定の表と、控えの一生
    ├── communicate_step_tests.rs  # step を通す（別れ・切り替え・待つ列・翻訳）
    ├── lineup.rs                  # 起動の通知と、遅らせて送る最新の 1 つ
    └── lineup_tests.rs
crates/areka-session/src/
├── communicate.rs                 # 受け手を引いて渡し、結果を記録する
├── communicate_tests.rs
├── communicate_conversation_tests.rs  # 2 体の偽の SHIORI の会話
├── ghost_lineup.rs                # 顔ぶれを組む・変化の口・サーフェスの番号を引く
└── ghost_lineup_tests.rs
```

### 変えるファイル（本番）

| ファイル | 変えること | 行数 |
|---|---|---|
| `client/shiori3.rs` | `ParsedResponse`・`HeaderFields` に `references`・`marker`・`marker_send`。`read_header_fields` の終わりの枝で読む | 386 → 398 |
| `client/shiori4.rs` | 同じ欄を写す | 53 → 55 |
| `client/shiori2.rs` | `parse_response` で欄を空にする。`build_request` が `v3_only` で `None` を返す | 190 → 196 |
| `client/request_headers.rs` | `ValueReply` に `references`・`marker`・`marker_send`、`RequestHeaders::v3_only` | 73 → 82 |
| `client/client.rs` | `map_get_reply` で写す。`parse_for` で上限の警告 | 491 → 503 |
| `client/lib.rs` | 宣言 | 76 → 77 |
| `kanade/actor.rs` | **先に** `refuse_unless_allowed` と `clean_references` を `actor_egress.rs` へ移す（約 90 行減。`file-watch-directives` の設計と同じ移し方。先に着地していれば移し済み）。その後、宛先を分ける 5 行と `KanadeMsg::Lineup` の腕を足す | 988 → 約 910 |
| `kanade/msg.rs` | `KanadeConfig::shown_surfaces`（`Box<dyn Fn() -> SurfacePair + Send>`・既定は両方 `None`。`BootRecordSink` と同じ形）、`ShioriOutcome::Annotated` と `split_notes`、`KanadeMsg::Lineup`、`KanadeConfig::lineup`、`EventId::v3_only`、`extra_headers` の腕 | 740 → 778 |
| `kanade/change.rs` | `KanadeNotice::Communicate` | 198 → 201 |
| `kanade/other_ghost.rs` | `OtherGhostEvent`・`OtherGhostId` に `communicate` の欄 | 46 → 52 |
| `kanade/actor_other_ghost.rs`・`kanade/actor_sstp.rs` | 欄を写す・`first_reply_of` の腕 | 各 +3 まで |
| `kanade/request_origin.rs` | コミュニケートなら `ScriptOrigin::COMMUNICATE` | 144 → 150 |
| `kanade/shiori/real.rs` | `handle_call` が宛先とマーカーを写して `Annotated` を作り、`headers_of` が `v3_only` を受ける | 670 → 690 |
| `kanade/lib.rs` | 宣言と公開 | 127 → 133 |
| `kanade/schedule/mod.rs` | 宣言・`step_with` の 3 か所・`route` の 1 腕・`phase_label`・`is_live_phase`・`dispatch_phase`・`awaits_reply` | 823 → 843 |
| `kanade/schedule/types.rs` | `Input::Lineup`・`Phase::BootLineup`・`State` の 2 欄 | 481 → 494 |
| `kanade/schedule/boot.rs` | `on_prefetch_reply` を 2 つに分け、間に `BootLineup` を挟む | 364 → 386 |
| `kanade/schedule/events.rs` | `on_translate` の Reference1 の 1 行を、行数を変えずに直す | 1,000 → 1,000 以下 |
| `kanade/schedule/events_allowed.rs` | `otherghostname` の行を末尾に足す（URL つき） | — |
| `kanade/schedule/wait_queue.rs` | `Waiting::to` と、捨てる宛先の取り出し | 99 → 112 |
| `kanade/schedule/sstp.rs`・`host_complete.rs`・`other_ghost.rs` | 列へ入れる 4 か所に `to` を書く。`other_ghost.rs` は欄の写しも | 各 +3 まで |
| `kanade/schedule/translate.rs` | `note_last_round_trip` で、欠番の印を空の値に替えて控える | 357 → 359 |
| `kanade/schedule/post_settle.rs` | 列を捨てる 2 か所の前で宛先を取り出す。`is_round_trip` を `pub(super)` に | 199 → 203 |
| `crates/areka-talk/src/origin.rs` | `ScriptOrigin::COMMUNICATE` | 204 → 215 |
| `crates/areka-talk/src/spoken.rs` | `SpokenKinds::communicate` と並びの 2 番目 | 78 → 84 |
| `crates/areka-parsers/src/package/model.rs`・`resolve_shell.rs` | `MountModel::allow_communicate` | 145 → 149・231 → 236 |
| `crates/areka-ghost/src/runtime_gate.rs` | 引数の束 `BootParts` と入口 `boot_with_parts` | 75 → 115 |
| `crates/areka-ghost/src/runtime.rs` | `boot_wired` が束を受け、`config.lineup` へ入れる | 891 → 892 |
| `session/runtime_boot.rs` | `boot_runtime` が顔ぶれを組んで渡す | 238 → 246 |
| `session/ghost_seats.rs` | `put_session` の終わりで `changed`。`seat_session`・`reseat_session` で `AllowCommunicate` を置く | 318 → 328 |
| `session/seat_closing.rs` | `take_down_seat` の `unseat` の後で `changed` | 637 → 642 |
| `session/reload.rs` | `reload_names` で `changed` と `AllowCommunicate` | 847 → 852 |
| `session/ghost_switch_notice.rs`・`session/ghost_session_handle.rs` | 知らせの腕を 1 つずつ | 289 → 292・299 → 300 |
| `session/other_ghost_line.rs` | 1 席分を汲む `drain_seat` を取り出す。最後にコミュニケートの結果も見回る | 120 → 128 |
| `session/other_ghost_target.rs` | 同じ名前から 1 体を選ぶ `pick_one` を取り出す | 95 → 103 |
| `session/other_ghost_raise.rs`・`session/other_ghost_talk.rs` | `communicate: None` の 1 行 | 各 +1 |
| `session/lib.rs` | 宣言 | 181 → 187 |

`events_allowed.rs` は `key-press-event` の設計が作るファイルである。まだ無ければ、同じ名前と同じ移し方（許可の表を丸ごと移し、`events.rs` から公開し直す）で本 spec が作る。`BootParts` は `makoto-dll-host` の設計と同じ名前にし、先に着地した側が作り、後の側が欄を足す。

### 変えるファイル（テスト）

- **欄が増えて直すテスト**: `ParsedResponse`・`ValueReply`・`RequestHeaders`・`OtherGhostId`・`Waiting` を直に組む所。`client/` の `client_tests.rs`・`shiori3_tests.rs`・`shiori4_tests.rs`・`request_headers_tests.rs`、`kanade/` の `actor_header_guard_tests.rs`・`actor_other_ghost_tests.rs`・`request_origin_tests.rs`、`kanade/schedule/` の `other_ghost_tests.rs`・`talk_spoken_tests.rs`・`wait_queue_tests.rs`・`sstp_post_tests.rs`・`sstp_notify_post_tests.rs`・`host_complete_reply_tests.rs`、`crates/areka-talk/src/spoken_tests.rs`、`session/other_ghost_talk_tests.rs`、`crates/areka-parsers/src/package/validation_tests.rs`、`crates/areka-ghost/src/config.rs`（`MountModel` を組むテスト）。
- **起動の並びが変わるテスト**: `shiori-capability-notify` の設計が挙げた「起動の応答を順に渡すテスト」「相を並べるテスト」「名前と並びを直に書くテスト」と同じファイル。`username` と既定位置の照会の後に `Notified` を 1 つ足す。並びの期待を作る共有の関数は `session/ghost_switch_test_support.rs` の `with_boot_default_positions` と、`crates/areka-ghost/tests/ghost/spine_e2e_test.rs` の `expected_boot_prefix_with` である。偽の SHIORI は、台本に `otherghostname` が無ければ `Ok(())` を補う（`crates/areka-runtime/src/spine.rs` と同じ e2e の台）。
- **偽の SHIORI**: `crates/areka-runtime/src/spine.rs` の `ScriptedShioriBackend` に、応答の Reference を返す口（`get_with_headers` の上書き）を足す。
- **2 体以上の席のテスト**: 席を据えると、先に居た席の偽の kanade へ `KanadeMsg::Lineup` が 1 件増える。届いた知らせの数を数えるテストだけを直す。直す数は数えていない。

### 変えるファイル（文書・実装のときだけ）

- `doc/ukadoc-coverage/ledger/shiori.toml` — `spec_shiori3` の `Marker` と `MarkerSend`（15784・15804 行）・`OnCommunicate`・`otherghostname`・`spec_shiori3` の `Reference0` と `Reference1_7e`・`OnOtherGhostTalk`（4714 行の「`communicate` は出どころが無く入らない」）の行。
- `doc/ukadoc-coverage/ledger/assets.toml` — `sstp.allowcommunicate` の行（3672 行）。
- `doc/ukadoc-coverage/` の件数と生成物 — `briefing.md`・`briefing-shiori.md` を数え直し、`ukadoc-survey` の `report`・`report-summary`・`check` と `cargo test -p ukadoc-survey --test consistency` を通す。
- `doc/compat-architecture.md` — §8 に「決めたこと」の表の分。文字コードを採用する前の要求の行（288 行）に、`otherghostname` は採用の後に送ると書く。

## System Flows

### 会話の 1 往復

```mermaid
sequenceDiagram
    participant SA as sender SHIORI
    participant KA as sender kanade
    participant UI as session
    participant KB as receiver kanade
    participant SB as receiver SHIORI
    SA-->>KA: Value with Reference0
    Note over KA: keep address with talk id
    KA->>KA: play until TalkDone
    KA->>UI: Communicate notice
    Note over UI: drain sender line, read sender name, pick receiver
    UI->>KB: OtherGhostEvent OnCommunicate
    KB->>SB: GET OnCommunicate
    SB-->>KB: Value with Reference0
    KB-->>UI: outcome
    Note over KB: play and repeat with round plus one
```

送り手は知らせを出した後、返事を待たずに先へ進む。返事の結果は、送らなかった理由を記録するためだけに使う。

### 宛先の控えの一生

`verdict` は、控えのあるトークについて `step` のたびに次の表を上から見る。**決め 3 はこの表だけに在る。**

| 起きたこと | 結果 | 記録の理由 |
|---|---|---|
| そのトークの `TalkDone` が `Ended` か `Quit`（控えは前の `step` までに捨てられていない） | 知らせを出す | — |
| そのトークの `ChoiceWaiting` が届いた（どの相でも） | 捨てる | `choice` |
| この `step` の一括に、そのトークへの `Action::ResolveChoice` が在る | 捨てる | `choice` |
| そのトークの `TalkDone` が `Interrupted` で、利用者の中断の控えが在る | 捨てる | `user_break` |
| そのトークの `TalkDone` が `Interrupted`（ほか） | 捨てる | `interrupted` |
| 今のトークがそのトークでなくなった | 捨てる | 新しいトークが始まれば `replaced`、故障で降りるなら `fault`、ほかは `closed` |
| どれでもない | 持ち続ける | — |

控えになる前に捨てる理由は、`empty_script`（応答か翻訳の後の台本が空）、`queue_dropped`（待つ列が捨てられた）、`not_played`（運行表が再生しなかった）の 3 つである。`OnTranslate` という名前のイベントへの応答の宛先は、理由を付けずに捨てる（要件 1.3）。

選択肢のある台本は `ChoiceWaiting` で控えを捨てる。このため、選んだ後に台本が終わりまで進んでも送らない。`\C` の台本が前の台本の選択肢を引き継ぎ（`kanade/schedule/choice_carry.rs`）、待ちに入る前に選ばれて 204 が返ると、`ChoiceWaiting` は出ないまま `Ended` で終わる。3 行目の `ResolveChoice` は、この場合のために在る。

### 送り手が降りるときの順（要件 2.1）

別れの台詞・`\-`・切り替えの送り出しの台詞では、送り手がこの後すぐに降りる。コードを追って、次の順になることを確かめた。

1. 再生の層は、受け口を落としてから `TalkDone` を送る（`crates/areka-sakura/src/drive.rs` の `settle_after_tick`）。喋り終えた知らせ `OtherGhostCue::Ended` は `TalkDone` より先に席の線に入る。例外は合図の列が空の台本で、「残る弱さ」に書く。
2. kanade は `TalkDone` で `Unloading` へ進み、一括に `Action::ShioriUnload` を載せる。**知らせはこの一括の先頭に置く。**殻は知らせを出すときに、今のサーフェスの番号を読んで入れる。次の台本の開始も同じ一括の後ろに在るので、次の台本の `\s[…]` は混ざらない。殻は一括を先頭から実行するので、SHIORI を降ろす前に UI へ出る。`OnHostComplete` や、`ondestroy-on-exit` が足す `OnDestroy` より前にもなる。
3. 止まった知らせ `KanadeNotice::Stopped` は、降ろした後に同じ送り端から出る。受信端は届いた順なので、UI は必ず先に話し終えた知らせを捌く。
4. UI は、起きた順に席を回り、席の中は届いた順に捌く（`session/ghost_quit.rs` の `run_ghost_quit_phase`）。話し終えた知らせを捌く時点では、送り手の席・名前・表示の結線がまだ在る。席を外すのは、次に捌く `Stopped` である。
5. 台本と安全度は kanade の控えから、サーフェスの番号は殻から知らせに載せる。席から読むのは本体側名だけである。
6. 渡した後の結果の控えは、送り手の席ではなく World に 1 つ置く。席に置く `\![raiseother]` の控えは、席が消えると捨てられるからである。

切り替えでは、知らせを捌いた後に `take_down` が走る。`GhostSeatNames` が新しいゴーストの名前に替わるのは、さらに後の `reseat_session` である。強制終了・期限切れ・故障では `Ended` も `Quit` も来ないので、送らない。

アプリの終わりで `run()` が戻った後に残った知らせは、受け手も同時に終わるので捌かない。

### `otherghostname`

```mermaid
sequenceDiagram
    participant UI as session
    participant K as kanade
    participant S as SHIORI
    UI->>K: boot with lineup in config
    K->>S: OnInitialize, capability, username, default positions
    K->>S: NOTIFY otherghostname
    Note over K: BootLineup waits for reply
    K->>S: boot event or basewareversion
    UI->>K: Lineup message after another ghost arrives or leaves
    alt steady and no round trip in batch
        K->>S: NOTIFY otherghostname
    else
        Note over K: keep only the latest and send when steady
    end
```

| `BootLineup` で届くもの | 次の動き |
|---|---|
| `Notified`（台本やエラーの付いた応答、2.x で送らなかったときを含む） | 読み直しなら `basewareversion`、ほかは起動の根か `OnBoot` へ進む |
| `Failed` | `awaits_reply` を通って `Unloading{Fault}`。`BootInit` と同じ |
| `CloseRequest` | `pending_close` に控える |
| 起きないはずの応答 | `boot_unexpected_reply` を残して相を保つ |

終わりのときは、`take_down_seat` が `OnOtherGhostClosed` を送った後に `unseat` を呼び、その後で顔ぶれを配る。同じ kanade の受信箱に順に入るので、要件 5.7 の順になる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1 | 宛先と追加の情報を台本と一緒に覚える | ReplyReferences, AddressBook | `Annotated`・宛先の控えの一生 |
| 1.2 | どのイベントからも読み、待つ台本でも失わない | AddressBook | `Waiting::to` |
| 1.3 | 資源・NOTIFY・`OnTranslate` では使わない | AddressBook | 往復が `step` へ宛先を渡さない |
| 1.4 | 本体側名で引く | CommunicateDelivery | `find_receiver` |
| 1.5 | 同じ名前は 1 体 | CommunicateDelivery | `pick_one` |
| 1.6 | 再生し終えた時点で決める | CommunicateDelivery | 知らせを捌く時に引く |
| 2.1 | 再生し終えたら 1 回送る | AddressBook, CommunicateDelivery | 送り手が降りるときの順 |
| 2.2, 2.3, 2.4 | 途中・中断・置き換えでは送らない | AddressBook | `verdict` |
| 2.5 | 台本の無い応答では送らない | AddressBook | `empty_script`・204 は `Ok(None)` |
| 2.6, 2.7 | 取り消さず、待たない | CommunicateDelivery | 送りは一方向 |
| 3.1, 3.2 | Reference の並び | CommunicateEvent, ReferenceCleaner | `on_communicate`・欠番の印 |
| 3.3 | `Surface` | CommunicateEvent | `KanadeConfig::shown_surfaces`・`FinishedCommunicate::surfaces`・`surface_header` |
| 3.4 | `Sender`・`SenderType` | CommunicateEvent | `ScriptOrigin::COMMUNICATE` |
| 3.5 | `external` を引き継ぐ | AddressBook, CommunicateEvent | 封をした時の安全度 |
| 3.6 | 返事と、続く会話 | AddressBook | 上限なし・`round` |
| 3.7 | 204・空・エラーで終わる | （今の `other_ghost.rs` の道） | 変えない |
| 3.8 | `OnTranslate` の Reference1 | CommunicateMark | `translate_kind` |
| 3.9 | `OnOtherGhostTalk` の Reference2 | CommunicateMark | `SpokenKinds::communicate` |
| 4.1 | 話している間も送る | CommunicateDelivery | `OtherGhostEvent` の今の道 |
| 4.2 | 受け付けられない席へは送らない | CommunicateDelivery | `recipients` |
| 4.3 | 交代モード | CommunicateDelivery | `TalkSender::Ghost` と返事の列（今のまま） |
| 4.4 | `\t` の区間 | CommunicateDelivery | `from` が在る `OtherGhostEvent`・`TimeCritical` |
| 4.5 | 送り直さない | CommunicateDelivery | 控えは結果を見て捨てる |
| 4.6 | `sstp.allowcommunicate` | AllowCommunicate | 席の部品 |
| 5.1 | 読み込みごとに 1 度 | LineupNotice | `Phase::BootLineup` |
| 5.2 | 変わったら 1 度ずつ | GhostLineup, LineupNotice | `changed`・`differs` |
| 5.3, 5.4 | 中身と、居ないとき | LineupNotice | `references` |
| 5.5 | 番号だけの変化では送らない | GhostLineup, LineupNotice | 番号を見て呼ぶ所を作らない |
| 5.6 | 起動の途中を含め、終わった席を含めない | GhostLineup | `lineup` |
| 5.7 | `OnOtherGhostClosed` の後 | GhostLineup | `take_down_seat` の順 |
| 5.8 | 応答を使わない | LineupNotice | NOTIFY の応答は読まずに捨てる |
| 5.9 | 遅らせて最新を 1 度 | LineupNotice | `settle` |
| 5.10 | 隠れているゴーストへも送る | GhostLineup | `withhold_event` を通さない |
| 5.11 | 「すべて終了」・アプリの終わりでは送らない | GhostLineup | `LineupChange::Left { ending_all }` |
| 6.1, 6.2, 6.3, 6.4 | 記録 | AddressBook, CommunicateDelivery | 記録の表 |
| 6.5 | 改行・NUL を除く | ReferenceCleaner | `clean_references` |
| 7.1 | 2.x を外す | V3Only | `v3_only`・`references` を空に |
| 7.2 | SHIORI4 は同じ | ReplyReferences | `read_header_fields` を分け合う |
| 7.3 | 宛先が無ければ今と同じ | ReplyReferences | `Value` のまま |
| 9.1, 9.3, 9.4, 9.6, 9.8 | マーカーに何を出すか | MarkerShow | `marker_show`・`TalkMeta::sstp` |
| 9.2, 9.5 | `MarkerSend` を受け手へ運ぶ | MarkerShow, CommunicateEvent | `CommunicateTo::marker_send`・`CommunicateHead::marker` |
| 9.7 | 使わない応答 | AddressBook | 往復が `step` へ添え物を渡さない |
| 10.1, 10.2, 10.3, 10.4 | 2.x を測ってから足す | （測りと文書） | SHIORI/2.x の分 |
| 7.4 | `\![raiseother]` などを変えない | V3Only, CommunicateEvent | `communicate: None` |
| 7.5 | ほかの順と中身を変えない | LineupNotice | 起動の並びのテスト |
| 8.1, 8.2 | 決定論のテスト | （テスト） | Testing Strategy |
| 8.3 | 測り | （測り） | 測る値と仮の答え |
| 8.4 | 実機 | （実機） | 実機の確かめ |
| 8.5, 8.6, 8.7 | 台帳と COMPAT | （文書） | 変えるファイル（文書） |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| ReplyReferences | `client/reply_references.rs` | 応答の Reference を読む | 1.1, 7.2, 7.3 | なし | Service |
| V3Only | `client/shiori2.rs`・`kanade/msg.rs` | 2.x へ送らない・読まない | 7.1, 7.4 | EventId (P0) | — |
| AddressBook | `kanade/schedule/communicate.rs` | 宛先の控えと判定 | 1.1〜1.3, 2.1〜2.5, 3.5, 3.6, 6.3 | ReplyReferences (P0) | State |
| CommunicateEvent | `kanade/communicate.rs` | `OnCommunicate` の組み立て | 3.1〜3.5 | OtherGhostEvent (P0) | Service, Event |
| CommunicateMark | `kanade/schedule/communicate.rs`・`areka-talk/src/spoken.rs` | 種類の語を付ける | 3.8, 3.9 | EventId (P0) | — |
| MarkerShow | `kanade/schedule/communicate.rs` | マーカーへ出す値を決める | 9.1〜9.8 | `TalkMeta::sstp` (P0) | Service |
| ReferenceCleaner | `kanade/actor_egress.rs` | 値の掃除と、欠番の例外 | 3.2, 6.5 | なし | — |
| CommunicateDelivery | `session/communicate.rs` | 受け手を引いて渡し、記録する | 1.4〜1.6, 2.6, 2.7, 4.1〜4.6, 6.1, 6.2, 6.4 | AddressBook (P0), recipients (P0) | Service |
| AllowCommunicate | `areka-parsers/src/package/`・`session/communicate.rs` | descript の可否 | 4.6 | なし | State |
| GhostLineup | `session/ghost_lineup.rs` | 顔ぶれと、変化の口 | 5.2, 5.3, 5.5〜5.7, 5.10, 5.11 | GhostSeats (P0), ShownSurfaces (P0) | Service |
| LineupNotice | `kanade/lineup.rs`・`kanade/schedule/lineup.rs` | `otherghostname` を送る | 5.1〜5.5, 5.8, 5.9, 7.5 | GhostLineup (P0) | State, Event |

### 線の層

#### ReplyReferences

```rust
/// 応答の `Reference` の番号の上限（これを超える番号は捨てる）。
pub const MAX_REPLY_REFERENCE: u32 = 255;

/// 応答の `Reference*`（番号の小さい順・同じ番号は後勝ち）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplyReferences {
    pub items: BTreeMap<u32, String>,
    /// 上限を超えて捨てた行の数。
    pub over_limit: usize,
}

impl ReplyReferences {
    /// 見出しの名前が `Reference<数字>` なら読んで真を返す。
    pub(crate) fn read(&mut self, name: &str, value: &str) -> bool;
}
```

- 名前の `Reference` は大文字と小文字を区別しない。後ろが ASCII の数字だけでなければ読まない。`u32` に入らない数字は、上限を超えたものとして数える。
- 値は `Value` と同じに、頭の半角の空白とタブだけを削る。`Reference0` の後ろの空白も残し、字面で突き合わせる。
- `ParsedResponse::references` と `ValueReply::references` は、この型か `items` を持つ。`parse_for` は `over_limit` が 0 でなければ `shiori_reply_reference_over_limit` を警告で 1 件残す。
- 2.x は `parse_response_with` を通った後で、ほかの 3 つの欄と同じ所で空に戻す。

#### V3Only

- `RequestHeaders::v3_only: bool`（既定は偽）。`EventId::v3_only()` は、`OtherGhost` で `communicate` が在るときと、`Static("otherghostname")` のときに真を返す。
- `\![notify,otherghostname]` は `ScriptRaise`、MCP の依頼は `Sstp` なので真にならない。
- 送らなかったとき、GET は `Ok(None)`、NOTIFY は `Ok(())` になる。どちらも今の `encode_for` の動きである。

### 進行の層

#### 宛先の型と `Annotated`

```rust
// kanade/communicate.rs
/// 応答に書かれた宛先と追加の情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommunicateTo {
    pub sakura_name: String,
    /// 応答の番号（1 以上）と値。小さい順。
    pub extra: Vec<(u32, String)>,
    /// 相手のマーカーに出す文字列（`MarkerSend`。空なら `None`）。
    pub marker_send: Option<String>,
}

/// 応答の台本に添えられていたもの。どちらかは必ず在る。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplyNotes {
    pub to: Option<CommunicateTo>,
    /// 自分のマーカーに出す文字列（`Marker`。空なら `None`）。
    pub marker: Option<String>,
}

/// 宛先のある台本を再生し終えた知らせの中身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedCommunicate {
    pub to: CommunicateTo,
    /// 窓に出した台本。
    pub script: Arc<str>,
    pub level: SecurityLevel,
    /// 会話の何回目の話しかけか（初回は 0）。
    pub round: u32,
    /// 再生し終えた時点の番号。殻がこの知らせを出すときに `KanadeConfig::shown_surfaces` から入れる。
    pub surfaces: SurfacePair,
}

// kanade/msg.rs
pub enum ShioriOutcome {
    // 既存の 5 種は変えない。
    /// GET 200 で、空でない `Reference0` か `Marker` が在る。殻が `step` の前に分ける。
    Annotated(String, SecurityLevel, Box<ReplyNotes>),
}
impl ShioriOutcome {
    pub(crate) fn split_notes(self) -> (ShioriOutcome, Option<ReplyNotes>);
}

// kanade/change.rs
pub enum KanadeNotice {
    // 既存の種類は変えない。
    Communicate(Box<FinishedCommunicate>),
}
```

- `handle_call` は、GET の応答に空でない `Reference0` か `Marker` が在るときだけ `Annotated` を作る。無ければ今と同じ `Value` になる（7.3）。
- `drive_translating` は、入れ直す直前に `split_notes` で分け、添え物を `State` に置いてから `Input::ShioriReply` を入れる。殻が `State` へ書く先例は `helper_gone` と `sync_online` である。**運行表の `match` は `Annotated` を見ない。**
- `username` の答えに `Reference0` が付いていても、答えの値は今と同じに使う。
- `first_reply_of`・`read_reply`（`OnTranslate`）・`outcome_of`（資源）は、`Annotated` を `Value` と同じに扱い、添え物を捨てる（1.3、9.7）。

#### AddressBook

```rust
/// 宛先の控え（`State::communicate`）。
#[derive(Default)]
pub(crate) struct AddressBook {
    /// 今の入力の応答に付いていた添え物（殻が置く・`step` の間だけ在る）。
    pub reply: Option<ReplyNotes>,
    /// 再生中の台本の宛先（高々 1 つ）。
    playing: Option<PlayingAddress>,
    /// 送らずに終わった宛先と理由（`step` の出口で記録して空にする）。
    unsent: Vec<(CommunicateTo, &'static str)>,
}

/// 宛先と、その台本が何回目の話しかけになるか。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Addressed { pub to: CommunicateTo, pub round: u32 }

/// `route` の前。再生中の控えを取り出し、終わり方の材料と回数を控える。
pub(super) fn before(state: &mut State, input: &Input) -> Before;
/// `route` の後・翻訳へ預ける前。前の控えの結果を決め、新しい控えを置き、知らせを一括の先頭へ入れる。
pub(super) fn after_route(state: &mut State, before: Before, actions: &mut Vec<Action>);
/// 喋った中身に封をした後。窓に出す台本と安全度を控えに写す。
pub(super) fn seal(state: &mut State, actions: &[Action]);
/// 出口で 1 回。送らずに終わった宛先を記録する。
pub(super) fn report(state: &mut State, ghost: &str);
```

- **State Management**: `playing` の番号は、常に今のトークか、`step` の途中で決着を待つ直前のトークである。`reply` は `step` の出口で必ず空になる。
- 殻は添え物だけを置き、`round` は `before` が埋める。待つ列へ入れる腕は、応答の元のイベントがコミュニケートでないので `round` に 0 を書く。
- 回数は、応答の元のイベントがコミュニケートなら `round + 1`、ほかは 0 である。元のイベントは `State::reply_source`（待つ列では `Waiting::to` に入れた値）から取る。
- `before` は `translate::before` より先に呼ぶ。`translate::before` が `reply_source` を取り出すからである。
- 待つ列へ入れる腕のうち応答の台本を入れる 3 か所（`sstp.rs` の `on_notify_reply`・`host_complete.rs` の `on_complete_reply`・`other_ghost.rs` の `wait_reply`）は、`reply` を取り出して `Waiting::to` に入れる。`sstp.rs` の `queue_send` は応答ではないので `None` を書く。`wait_queue::start_next` が、取り出した台本の番号と一緒に `playing` へ置く。
- 前の控えの結果は、新しい控えを置く前と、待つ列から次を始める前に決める。逆にすると、終わった台本の宛先が次の宛先で消える。
- `report` は `config.ghost_name` を受け取り、`communicate_not_sent` を 1 件ずつ残す。記録する所はここだけである。

#### CommunicateEvent

```rust
/// `OnCommunicate` の要求だけが持つ値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommunicateHead {
    /// `ID` の直後に書く見出し（`Surface`）。
    pub headers: Vec<(String, String)>,
    pub round: u32,
    /// 送り手の `MarkerSend`。要求の見出しには書かず、返事のマーカーに使う。
    pub marker: Option<String>,
}

/// 送り手の本体側名と話し終えた知らせから、受け手へ渡すイベントを作る。
pub fn on_communicate(
    from: Arc<str>,
    finished: &FinishedCommunicate,
    reply: ReplySender<OtherGhostOutcome>,
) -> OtherGhostEvent;

/// 本体側と相方側のサーフェスの番号（表示していない側は `None`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfacePair { pub sakura: Option<u32>, pub kero: Option<u32> }
```

**Event Contract**

| 項目 | 値 |
|---|---|
| 要求 | GET `OnCommunicate` |
| Reference0・1 | 送り手の本体側名・窓に出した台本 |
| Reference(n+1) | 応答の Reference(n)（n は 1 以上）。抜けた番号は行を出さない |
| `Surface` | `5,11` の形。表示していない側は `-1` |
| `Sender`・`SenderType` | 送り手の本体側名・`internal,communicate` |
| `SecurityLevel` | 送り手の台本が外部扱いなら `external`、ほかは `local` |

- `OtherGhostEvent` と `OtherGhostId` に `communicate: Option<CommunicateHead>` を足す。`\![raiseother]` と喋りの知らせは `None` である。
- 抜けた番号には欠番の印（`ABSENT_REFERENCE`）を入れる。応答の値そのものが印と同じなら、空の値に直してから入れる。
- `ReferenceCleaner` は、`communicate` が在るイベントの添字 2 以降でも印を残す。ほかの規則は変えない。
- 印の入った Reference を元のイベントとして控えるとき（`note_last_round_trip`）は、空の値に替える。`OnTranslate` の Reference3 と `OnOtherGhostTalk` の Reference5 に NUL を混ぜないためである。
- `Surface` は `EventId::extra_headers` が返す。3.0 と SHIORI4 は同じ書き手を使うので、両方に付く。

#### CommunicateMark

- `translate_kind(id: &EventId) -> &'static str`: コミュニケートなら `communicate`、ほかは欠番の印を返す。`on_translate` の Reference1 の 1 行がこれを呼ぶ。`balloon-communicatebox` は、利用者の入力の種類をこの関数に足す。
- 応答の元のイベントがコミュニケートなら、`after_route` が再生の開始の `meta.kinds.communicate` を真にする。
- `kinds_wire` の並びは `break` → `communicate` → `sstp-send` → `owned` → `notranslate`（正典の並び）。

#### MarkerShow

```rust
// kanade/schedule/communicate.rs
/// 始める台詞のマーカーの値。`None` なら `TalkMeta::sstp` を今のままにする。
fn marker_show(reply_to: Option<(&str, &CommunicateHead)>, own: Option<String>) -> Option<SstpShow>;
```

| 元のイベント | 応答の `Marker` | `MarkerSend` | `SstpShow`（`visible` はどれも真） |
|---|---|---|---|
| コミュニケート | 在る | — | `sender`＝送り手の本体側名、`marker`＝`Marker` |
| コミュニケート | 無い | 在る | `sender`＝送り手の本体側名、`marker`＝`MarkerSend` |
| コミュニケート | 無い | 無い | `sender`＝送り手の本体側名、`marker`＝`None`（`from 送り手` が出る） |
| ほか | 在る | — | `sender`＝空、`marker`＝`Marker` |
| ほか | 無い | — | 何も書かない |

- `SstpShow` は `balloon-markers` の設計が `areka-talk` に作る型で、`message_of` の優先の順は、渡された文字列 → `\![set,balloonmarker]` の字 → `from 送り主` である（正典 12 と同じ）。消えるのは、次の台詞の `begin_talk` が値を入れ替えるときである（9.6）。描く側には手を入れない。
- `after_route` が、再生の開始の `meta.sstp` へ書く。元のイベントがコミュニケートかは、種類の語と同じ所で分かる。
- 待つ列へ入る返事では、`Waiting::to` を書く 3 か所（`sstp.rs` の `on_notify_reply`・`host_complete.rs` の `on_complete_reply`・`other_ghost.rs` の `wait_reply`）の全部で、`balloon-markers` の `Waiting::show` に `marker_show` の値を入れる。値が `None` なら、`on_notify_reply` は `ask.show` を、ほかの 2 つは `None` を今のまま使う。
- `sender` が空で `marker` が在る値は、文字列だけを出す。`marker` は空でないときだけ作るので、`from ` だけが出ることは無い。
- 送り手に本体側名が無い話しかけでは、`MarkerSend` か `Marker` が在るときだけ値を作る。
- `MarkerSend` は、宛先が在るときだけ `CommunicateTo` に入る。送らずに終われば、宛先と一緒に捨てられる（9.5）。
- 改行の扱いは描く側の `single_line` に任せる。`OnCommunicate` の要求には載せない。
- `Marker` と `MarkerSend` の名前は大文字と小文字を区別せず、値は `Value` と同じに頭の半角の空白とタブだけを削る。残りが空なら無いのと同じに扱う。
- 2.x の相手では、`Reference` と同じ所で 2 つとも空に戻す。

#### LineupNotice

```rust
// kanade/lineup.rs
/// 顔ぶれの 1 体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineupGhost {
    /// ゴーストのフォルダ名（顔ぶれが変わったかの比べにだけ使う）。
    pub folder: String,
    /// 本体側名（無ければ空）。
    pub sakura_name: String,
    pub surfaces: SurfacePair,
}
/// UI から kanade へ渡す、変わった後の顔ぶれ。
#[derive(Debug, Clone)]
pub struct LineupUpdate {
    pub ghosts: Vec<LineupGhost>,
    seq: u64,
    /// この席へ最後に送った知らせの番号（席と全部の知らせが分け合う）。
    latest: Arc<AtomicU64>,
}
impl LineupUpdate {
    /// `latest` を 1 つ進め、その番号を持つ知らせを作る。
    pub fn next(latest: &Arc<AtomicU64>, ghosts: Vec<LineupGhost>) -> Self;
    /// 後から新しい知らせが送られていれば真。
    pub fn is_stale(&self) -> bool;
}
/// `otherghostname` の Reference（本体側名の無いゴーストは載せない）。
pub fn references(ghosts: &[LineupGhost]) -> Vec<String>;

// kanade/schedule/lineup.rs（State::lineup）
#[derive(Default)]
pub(crate) struct LineupState {
    /// 最後に送った顔ぶれ（起動の通知を送る前は `None`）。
    sent: Option<Vec<LineupGhost>>,
    /// まだ送っていない最新の顔ぶれ。
    waiting: Option<Vec<LineupGhost>>,
}
pub(super) fn boot_notice(state: &mut State, config: &KanadeConfig) -> Action;
pub(super) fn on_lineup(state: State, ghosts: Vec<LineupGhost>) -> (State, Vec<Action>);
pub(super) fn settle(state: &mut State, actions: &mut Vec<Action>);
```

- `boot_notice` は `KanadeConfig::lineup`（既定は空）を送り、`sent` に写す。ID は `EventId::Static("otherghostname")`、`Status` は起動のほかの通知と同じ `snapshot_without_talk` から作る。
- **届くのは最新の 1 つだけ**: kanade は起動の並びを 1 つの知らせとして処理し終えるまで受信箱を見ないので、その間の知らせは溜まる。殻は `KanadeMsg::Lineup` を取り出した時に `is_stale` を見て、真なら `step` へ入れずに捨てる。番号を進めてから送るので、捨てた知らせの後には必ず新しいものが届く。残る 1 つは最後に送ったものなので、同じ受信箱で先に入った `OnOtherGhostClosed` を追い越さない（5.7）。
- `on_lineup` は、`waiting` が在るか、`sent` とフォルダ名か本体側名の並びが違うときだけ `waiting` を置き換える。番号の違いは見ない（5.5）。まだ `boot_notice` を送っていない間は比べず、いつも `waiting` に置く（空の顔ぶれが先に届いても失わない）。
- `settle` は、相が `Steady` で、`waiting` が在り、一括に往復が無いときだけ、一括の末尾に NOTIFY を 1 つ足す。`post_settle::settle` の後、`note_last_round_trip` の前に呼ぶ。応答は `steady_notify_reply` の今の腕で終わる。
- **不変条件**: 1 つの知らせの処理が終わった時点で相が `Steady` なら、`waiting` は空である。応答の材料を取る依頼（`RaiseEvent`・`OtherGhostEvent` など）の一括に `otherghostname` が混ざると、送れなかった依頼が「送れた」と答えてしまう。定常へ入った一括か、その処理の最後の一括で必ず送り終えるので、次の依頼の一括には混ざらない。テストで固定する。
- 遅らせた分のサーフェスの番号は、UI が渡した時のものである。

### ゴースト間の層

#### CommunicateDelivery

```rust
/// 話し終えた知らせを捌く（`ghost_switch_notice.rs` の `on_notice` から）。
pub(crate) fn on_finished(world: &mut World, sender: GhostSeatId, finished: FinishedCommunicate);
/// 渡した相手の結果を見回り、届かなかったものを記録する。
pub(crate) fn poll(world: &mut World);
```

`on_finished` の順:

1. 送り手の席の線を汲む（`other_ghost_line::drain_seat`）。喋り終えた知らせ `OnOtherGhostTalk` を先に送るためである。後になると、その返事が `OnCommunicate` の返事を置き換える。
2. 送り手の本体側名（`seat_face`）を読む。サーフェスの番号は知らせに入っている。
3. 送り手を除く席から、本体側名が一致するものを起きた順に集め、`pick_one` で 1 体を選ぶ。居なければ警告を残して終える。
4. `recipients` に無い席・`AllowCommunicate` が偽の席なら、理由を記録して終える。
5. `on_communicate` で作ったイベントを `send_kanade` で渡し、結果の受け端を控えに足す。

- 控えは World の NonSend の資源 `CommunicateWaits`（新。中の `ReplyReceiver` がスレッドをまたげないため）に置き、送り手と受け手の名前を文字で持つ。どちらの席が消えても記録できる。
- `poll` は `OtherGhostOutcome` を欄を省かずに見る。`Delivered` と `Declined` は何も記録しない（応答の内容の問題で、届いてはいる）。`NotAccepted`・`Failed`・受け手の消失は記録する。`TimeCritical` は、後から着地した側が腕を足す。
- `withhold_event` は通さない（`\![raiseother]` と同じ）。
- 本体側名が空の宛先は無い（宛先に入れない）ので、名前の無いゴーストは引かれない。

**記録**

| 出来事 | レベル | 出す所 | 載せる値 | 要件 |
|---|---|---|---|---|
| `communicate_target_missing` | warn | session | 送り手・宛先・理由（`not_found`・`self_only`） | 6.1 |
| `communicate_not_delivered` | info | session | 送り手・受け手・理由（`unacceptable`・`disallowed`・`send_failed`・`not_accepted`・`receiver_failed`・`receiver_gone`・`time_critical`） | 6.2 |
| `communicate_sent` | info | session | 送り手・受け手・`round` | 6.4 |
| `communicate_not_sent` | info | kanade | 送り手・宛先・理由（上の表） | 6.3 |
| `shiori2_event_not_sent` | debug | client（今のまま） | イベント名 | 7.1 |

2.x の受け手では、`communicate_sent` の後に `shiori2_event_not_sent` が続く。`communicate_sent` は「受け手の kanade へ渡した」という記録である。

#### AllowCommunicate

- `MountModel::allow_communicate: bool`。値の前後の空白を除いて `0` のときだけ偽、ほかと未指定は真にする。
- SHIORI だけの読み直しは descript の値を席へ写し直さないので、本体側名もこの部品も変わらない（今の `\![raiseother]` の宛先と同じ）。
- 席の entity の部品 `AllowCommunicate(pub bool)`（新・`session/communicate.rs`）に写す。写すのは、席を据えるとき・据え直すとき・descript を読み直したときの 3 か所である。部品が無ければ真とみなす。

#### GhostLineup

```rust
/// 起きているゴースト（起きた順）。
pub(crate) fn lineup(world: &World) -> Vec<(GhostSeatId, LineupGhost)>;
/// これから起こすゴーストへ渡す顔ぶれ。
pub(crate) fn at_boot(world: &World) -> Vec<LineupGhost>;
/// 顔ぶれが変わった。変化ごとの配り先は、この関数の中だけに書く。
pub(crate) fn changed(world: &mut World, change: LineupChange);
/// 席の今のサーフェスの番号。
pub(crate) fn seat_surfaces(world: &World, seat: GhostSeatId) -> SurfacePair;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineupChange {
    Arrived(GhostSeatId),
    Renamed(GhostSeatId),
    /// `ending_all` は「すべて終了」かアプリの終わりの最中。
    Left { ending_all: bool },
}
```

- 起きているゴースト＝セッションを持ち、`kanade()` が在る席。起動の台詞の途中と隠れているゴーストを含む。起こす途中・実行系だけを組み直す途中の席は入らないので、`at_boot` に「自分を除く」引数は要らない。
- 呼ぶ所は 3 つ: `put_session` の終わり（`Arrived`）、`take_down_seat` の `unseat` の後（`Left`）、`reload_names` で名前を書き直した後（`Renamed`）。
- 番号は席の entity の部品 `LineupSeq(Arc<AtomicU64>)`（新）が持つ。席を初めて据えるとき（`put_session`）に無ければ 0 で置き、据え直しと読み直しでは作り直さない。`changed` が配るたびに `LineupUpdate::next` で進める。
- 配り先は、変わった席を除く起きている席の全部。各席には自分を除いた顔ぶれを渡す。来た席を除くのは、起動の設定で同じものを受け取っているからである。
- `Left { ending_all: true }` では `otherghostname` を配らない。それでも口は呼ばれるので、`ghost-fmo` は同じ関数に 1 行足せば、一覧を書き直せる。
- **席は在るがセッションが無い席（切り替えの途中）が 1 つでも在る間は配らない。**その間に配ると、切り替え中のゴーストが一度消えて、また現れる。切り替えは必ず `put_session` か `take_down_seat` で終わり、そこでもう一度呼ばれるので、変化は失われない。
- `seat_surfaces` は、席の `SerikoSink::shown_surfaces()` から `surface(0)` と `surface(1)` を読む。隠れている・まだ出していない側は `None`（線では `-1`）になる。

#### 起動への渡し方

- `boot_runtime`（ふつうの起動・切り替え・呼び出し・SHIORI だけの読み直しの全部が通る）が `at_boot` を呼び、`BootParts::lineup` に入れる。`boot_wired` が `KanadeConfig::lineup` へ移す。
- 同じ束の欄 `shown_surfaces` に、`ShownSurfaces::surface(0)` と `surface(1)` を読む関数を入れる。seriko は実行系より先に起きているので、表はもう在る。
- `BootParts` の欄は、着地する時点の `boot_with_gate` の引数の全部と `lineup` である。今は 7 つで、最後は `gate`。先に `main` に入った設計に合わせ、`property-catalog-lists` か `system-property-values` が着地していれば `gate` の代わりに `hooks: BootHooks`、`currentghost-property-others` が着地していれば `props: GhostPropsWiring`、`makoto-dll-host` が着地していれば `makoto` の欄も持つ。`boot_with_gate` は残し、空の顔ぶれで `boot_with_parts` を呼ぶ。窓に結べなかったときの倒れ先（`boot_ghost`）は、1 体目だけが通るので `boot_with_gate` のままでよい。

## 残る弱さ

- **起きたばかりのゴースト（5.3）**: 顔ぶれを配る時点では、まだ面を出していないので `-1,-1` になる。番号だけの変化では送り直さない（決め 5）ので、次に顔ぶれが変わるまでそのままである。検体の辞書は番号を使わない。
- **合図の無い台本**: `\-` だけのように合図の列が空の台本では、`drive.rs` の `on_start` が受け口を落とす前に `TalkDone` を送る。このときだけ `OnOtherGhostTalk` が `OnCommunicate` の後に届きうる。
- **文字コードが決まらない相手**: `username` の照会が失敗するか、応答に `Charset` が無ければ、`otherghostname` は初めの文字コードで送る。同じ相手への `OnBoot` も同じ文字コードになる。
- **行き違い**: 台本を最後まで再生した直後、`TalkDone` が届く前に別の台本で置き換わると、置き換えとして扱って送らない。今の `talk_done_stale` と同じ行き違いである。
- **話しかけの直後の知らせ**: 送り手が降りると、受け手には `OnCommunicate` の後に `OnOtherGhostClosed` が届く。受け手がその両方に台本を返すと、後の台本が会話の返事を置き換える。呼ばれたゴーストが起動の台詞に宛先を付けたときの `OnGhostCallComplete` も同じである。どちらも、今のイベントの決まりのとおりである。

## Error Handling

- **応答が読めない・エラー**: 今の道のまま。`ErrorLevel` の付いた応答では値ごと `Err` になるので、宛先も届かない。
- **`OnCommunicate` の通信の失敗**: 受け手の kanade が、ほかのイベントと同じに故障として扱う。送り手は `receiver_failed` を記録するだけで、止まらない。
- **`otherghostname` の通信の失敗**: 起動中は `BootLineup` から、定常では `Steady` から、今の決まりで `Unloading{Fault}` へ進む。
- **外から来る値**: 番号は上限で切り、改行と NUL は `ReferenceCleaner` が除く。サクラスクリプトとしての安全度は `external` を引き継ぐので、外から来た台本が会話を通って `local` になることは無い。
- **会話が止まらない**: 上限は置かない。`communicate_sent` の `round` で長さが分かり、利用者は中断（2.3）で止められる。

## SHIORI/2.x の分（測った後に足す）

本 spec が持つが、書き方が分かっていないので、まだ設計しない。測った結果で要件・設計・タスクをまとめ、本 spec で続けるか分けるかを開発者に決めてもらってから作る（要件 10）。測っても決まらなければ、止めて開発者に報告する。

| 測ること | 手掛かり（動かして確かめていない） | 決まると書けるもの |
|---|---|---|
| 応答の宛先の見出しと、追加の情報の見出し | 華和梨の文書: `To` が話しかける相手、`stop` で打ち切り | 2.x の応答から宛先を読む所（`client/shiori2.rs` の `parse_response`） |
| `OnCommunicate` に当たる要求 | 同: `GET Sentence` の SHIORI/2.3b。イベントとは別の入口 | 2.x の要求の組み立て（同じファイルの `route` と `build_request`） |
| 顔ぶれの通知 | SSP の記録: `NOTIFY OtherGhostName SHIORI/2.3`。ゴーストを書く見出しは分からない | `otherghostname` の 2.x の書き方 |
| 返事の続き方と、`Age`・`stop` の扱い | 正典 3: `Age` は「実質はSHIORI/2.x互換処理」 | 会話の回数を 2.x の要求に載せるか。`round` は今の設計で運んでいる |
| 3.0 の相手と 2.x の相手が話すときの、番号と文字コード | 無い | 2 つの書き方の間の写し替え |

- **測り方**: SSP に「．さくら」（`dot_sakura`・華和梨 7.4）とポストを並べ、両方の向きに話しかけさせて `ssp_shiori_log.txt` を写す。辞書に話しかけが無ければ、検体の写しに `System.Response.To` を書く台本を足す。
- **足す分の見積もり**: 6〜8 タスク。内訳は、応答の読み 1・要求の組み立て 1〜2・顔ぶれの通知 1・打ち切りと回数 1・2.x と 3.0 の会話のテスト 1・文書と実機 1〜2。
- **今の設計で変わらない見込みの所**: 宛先の控え・受け手の選び方・返事の道・顔ぶれの口。どれも版を知らない。変わるのは線の層と、`v3_only` を外すことである。
- **分けるかは測った後に決める**（2026-12-23 開発者「測ってから決める」）。今のタスクは 32 で、足すと 38〜40 になり、目安の 30 を超える。承認を求めるときに、本 spec で続ける案と別の spec に分ける案の両方を、測った後の見積もりを添えて出す。
- この決定が済むまで、本 spec を完了にしない。

## ほかの spec との順

`minute-hour-events`・`currentghost-property-others`・`balloon-markers` は、先に着地していることを着手の条件にする。ほかは、どの順で着地しても働くように書いた。後の側がすることは次のとおり。

| spec | 分け合う所 | 後に着地する側がすること |
|---|---|---|
| `shiori-capability-notify` | 見出しの表・起動の相 | 表の「載せない」に、応答の `Reference` と要求の `Surface` を足す。応答の `Marker` と `MarkerSend` は「知らせる」で足す（正典が SSP 拡張と記す。`capability` の頁の例にも `response.marker` が在る）。並びの中の位置は同 spec の測りに合わせる。`EventId` の突き合わせに、コミュニケートの値を 1 つ足す。`BootLineup` は `BootPrefetch` の後なので、`BootCapability` とは独立に入る |
| `key-press-event` | `events_allowed.rs` | 先の側が作り、後の側は行だけ足す |
| `balloon-markers` | `SstpShow`・`TalkMeta::sstp`・`Waiting::show` | **必ず先に着地させる。**本 spec は値を書くだけで、型と描く側を変えない。同 spec の要件 8.8 と `SstpShow` の説明は「`None` なら SSTP でない」と書くので、実装のときに「マーカーの表示を持つ台詞」へ直す。`Some` は「SSTP で届いた」という意味ではなくなる |
| `sstp-receive` | `TalkMeta::sstp` | SSTP の台詞の値は同 spec が書く。`OnSSTPBreak` を送るかは、この欄でなく台本の出どころで決める。SSTP の `NOTIFY` への応答に `Marker` が在るときの順は、同 spec が決める |
| `surface-restore-event` | 受け手のパッシブモード・インダクションモードの断り | 後に着地した側が、`\![raiseother]` の断りをコミュニケートにもつなぎ、`poll` に理由を足す。測る値 7 の結果に従う |
| `file-watch-directives` | `actor_egress.rs` | 先の側が移し、後の側は移し済みのものを使う |
| `mcp-shiori-query` | `ParsedResponse`・`carry_call` と GET の写しの共有 | `carry_call` もふつうの GET と同じに `Annotated` を返し、殻が同じ所で分ける。`query_shiori` への返事の台本も再生されるので、宛先と `Marker` は働く。MCP への答えには台本だけを載せる。`ParsedResponse` を値で組むテストに互いの欄を足す |
| `os-state-events` | 起動の相 `BootBattery` | `BootLineup` は `username` と既定位置の照会の後、起動のイベントの直前に置く。並びのテストを合わせる |
| `double-boot-guard` | `take_down_seat` の `unseat` の後 | 行を並べるだけ（互いに読まない） |
| `sakura-time-critical` | `OtherGhostOutcome::TimeCritical` | `session/communicate.rs` の `poll` に腕を足す。本 spec が後なら最初から書く |
| `ondestroy-on-exit` | 降ろす一括の並び・`actor.rs` | 知らせが `OnDestroy` より前に在ることをテストで確かめる |
| `makoto-dll-host` | `BootParts`・翻訳の後の台本 | 欄を足す。Reference1 は MAKOTO の後の台本になる（封をした台本を読むので、直す所は無い） |
| `property-catalog-lists`・`system-property-values` | `BootHooks` | `BootParts` の `gate` の欄を `hooks` に替える |
| `property-catalog-lists` | `put_session`・`unseat` | `put_session` では `settle` を `changed` より前に置く。終わるときは、同 spec が `OnOtherGhostClosed` の前に外し、本 spec は `unseat` の後に配る |
| `currentghost-property-others` | `ShownSurfaces`・`boot_with_gate` の引数 `props` | **必ず先に着地させる。**本 spec は `BootParts` に `props` の欄を入れ、起動の設定の `shown_surfaces` と席の側の `seat_surfaces` で `ShownSurfaces` を読む |
| `balloon-communicatebox` | `translate_kind`・種類の語 | 自分の種類を足す |
| `ghost-fmo` | `ghost_lineup::changed` | 1 行足す |

`minute-hour-events`・`os-state-events`・`overlap-offscreen-events` は、許可の表を `events_allowed.rs` へ移して末尾に行を足す同じ形なので、後の側は行を足すだけで済む。

`actor.rs` は、送出の檻を移さないまま全部の spec の行を足すと上限に着く。まだ `actor_egress.rs` が無ければ、本 spec の最初の実装タスクで移す。

## Testing Strategy

テストの名前とコードのコメントには、spec の名前も要件の番号も書かない。

### Unit Tests
1. **応答の読み**（`reply_references_tests.rs`）: 大文字と小文字、同じ番号の後勝ち、`Reference255` と `256`、`Reference4000000000`、`ReferenceX`。3.0 と SHIORI4 で同じ、2.x で空。`Marker` と `MarkerSend` の大文字と小文字・空の値・版の違いも同じファイルで確かめる（1.1、7.1〜7.3、9.1、9.2）。
2. **`verdict` の表**（`schedule/communicate_tests.rs`）: 上の表の 1 行ごとに、知らせか、理由つきの記録が 1 件だけ出る。引き継いだ選択肢を待ちの前に選んで 204 が返る場合も含む（2.1〜2.4、6.3）。
3. **`step` を通す**（`schedule/communicate_step_tests.rs`）: `OnClose` の別れの台詞・`OnGhostChanging` の台詞・`\-` の 3 つで、知らせが `ShioriUnload` より前に在る。待つ列から始まる台本（`nobreak` の post・`OnHostComplete` の応答）でも宛先が残る。翻訳で台本が替わればその台本が、`external` に下がればその安全度が載る。翻訳の後が空なら送らない。`username` の答えに `Reference0` が付いていても、答えは今と同じに使われる（1.2、1.3、2.1、2.5、3.1、3.5）。
4. **`OnCommunicate` の形**（`communicate_tests.rs`）: Reference の番号のずれと抜け、`Surface` の 4 通り、`SenderType`、`round`。線のバイト列で、抜けた番号の行が無い（3.1〜3.5）。
5. **種類の語**: `OnTranslate` の Reference1 が、コミュニケートで `communicate`、台本の `\![raise,OnCommunicate]` で欠番になる。`kinds_wire` の並び（3.8、3.9、7.4）。
6. **顔ぶれ**（`schedule/lineup_tests.rs`）: 起動の全部の由来で 1 度だけ、起動のイベントの前に出る。番号だけの違いでは出ない。切り替えの相の間に 2 度変わると、中止で定常へ戻った時に最後の 1 つだけが出る。起動の並びの間に顔ぶれが何度変わっても、起動の後に届くのは最新の 1 度だけで、間に入った `OnOtherGhostClosed` より後になる（殻を通す `actor_lineup_tests.rs`）。定常で依頼の返事に混ざらない（5.1〜5.5、5.9、7.5）。
7. **2.x の相手**（`client_shiori2_tests.rs`）: `v3_only` の GET と NOTIFY はバイト列を作らず、同じ名前の `v3_only` でない要求は作る（7.1、7.4）。
8. **マーカー**（`schedule/communicate_tests.rs`・`communicate_step_tests.rs`）: `marker_show` の表の 5 行。待つ列から始まる返事（`nobreak` 付きの post・完了の知らせ・ほかのゴーストのイベントの 3 つ）でも値が残る。`OnTranslate` と資源の応答の `Marker` は使わない。どちらも無い台詞の `TalkMeta::sstp` は今と同じ（9.1〜9.8）。

### Integration Tests
1. **会話の 1 本**（`communicate_conversation_tests.rs`）: 2 体の偽の SHIORI を本物の kanade で起こし、宛先のある台本 → `OnCommunicate` → 宛先のある返事 → 2 回目 → 宛先の無い返事、で終わる。`round` が 0、1 と進み、3 回目が無い（8.1、2.6、2.7、3.6、3.7）。1 通目の `MarkerSend` が受け手の返事に付き、2 通目は `from 送り手` になる（9.2、9.3）。
2. **受け手の決め方**（`session/communicate_tests.rs`）: 宛先が居ない・自分の名前だけ・同じ名前の 2 体（交代モードの入と切）・受け付けられない席・`sstp.allowcommunicate,0`・隠れているゴースト（1.4〜1.6、4.2、4.3、4.6、6.1、6.2）。
3. **送り手が降りる**: 同じ巡で「話し終えた」と「止まった」が届いても、送り手の名前と番号が正しく、`OnCommunicate` が `OnOtherGhostClosed` より先に届く。送り手の席が消えた後の `NotAccepted` も記録される（2.1、6.2）。
4. **喋りの知らせとの前後**: `otherghosttalk` が `after` の受け手には、`OnOtherGhostTalk` が先、`OnCommunicate` が後に届く（4.1）。
5. **顔ぶれの出入り**（`session/ghost_lineup_tests.rs`）: 呼び出し・切り替え・1 体の終了・呼ばれた席の途中の止まり・本体側名の読み直しで、残りの席へ 1 件ずつ。「すべて終了」とアプリの終わりで 0 件。1 体の終了では `OnOtherGhostClosed` が先。切り替えの途中に別の席が終わっても、配るのは切り替えが済んだ後の 1 度だけ（5.2、5.6、5.7、5.10、5.11）。

### 実機の確かめ（Windows・実装の後）
1. ポストとクローディアの会話で、返事のバルーンの下側にマーカーが出て、次の台詞で消える（9.3、9.6）。
2. ポストとクローディアを並べ、ポストのメニューから始めた会話が往復し、クローディアの返事で終わる（8.4）。見込みは 3 回の `OnCommunicate` である。
3. SHIORI/2.x の検体とポストを並べても、2.x の側に何も届かず、起動と会話がふつうに続く（7.1）。
4. 掛け合いを書いていない検体で、起動・切り替え・終了のイベントの並びが `otherghostname` のほかは今と同じ（7.5）。

この文書を作った環境では、Windows の組み立てもテストも SSP も動かしていない。テストの直しの範囲はコードを読んで決めた。

## タスクの順

1. SSP で 1〜9 を測る。1 か 2 が外れたら開発者に報告する。
2. 送出の檻が `actor_egress.rs` に無ければ移す。許可の表が `events_allowed.rs` に無ければ移す。
3. **塊 A（会話）**: 応答の読みと 2.x の印 → `Annotated` と `OnCommunicate` の形 → 宛先の控え → 種類の語とマーカー → 席の側の受け渡しと `sstp.allowcommunicate` → 会話のテスト。
4. **塊 B（顔ぶれ）**: `otherghostname` の組み立てと `BootLineup`（起動の並びのテストを同じタスクで直す） → 起動への渡し方 → 変化の口と 3 つの呼び所。
5. 文書を直し、実機で確かめる。
6. **塊 C（2.x）**: 1 の測りから要件・設計・タスクをまとめ、続けるか分けるかの決定を得て作る。

塊 A と塊 B は、`msg.rs`・`types.rs`・`schedule/mod.rs`・`lib.rs` の別々の行を触るほかは重ならない。`SurfacePair` は両方が使うので、塊 A で作る。`seat_surfaces` は顔ぶれだけが使う。

## 決めたこと（2026-12-23 の設計の話し合い）

開発者の指示に基づき、7 件を推奨どおりに確定した。

1. **サーフェスの番号**: `currentghost-property-others` を先に実装し、`ShownSurfaces` を読む。古い番号を送りうる期間を作らない。
2. **起動の間に届いた顔ぶれ**: 最新の 1 度だけを届ける。話し合いで示した「最新だけを入れる共有の置き場」は、先に届いていた知らせが後の顔ぶれを取り出し、`OnOtherGhostClosed` を追い越しうる。このため、通し番号で古い知らせを捨てる形にした。届く回数と中身は同じである。
3. **切り替えの途中**: 顔ぶれを配らず、済んだ後に 1 度配る。
4. **顔ぶれに載せる番号**: 起きたばかりのゴーストは `-1,-1`、交代モードで隠れているゴーストは持っている番号を送る。
5. **起動の相**: `BootLineup` を足す。
6. **応答の番号の上限**: 255。
7. **名前の扱い**: 宛先の後ろの空白は残して字面で比べる。本体側名が同じ別のゴーストへの切り替えでも、顔ぶれを送る。送り手に本体側名が無ければ、Reference0 と `Sender` を空にして送る。

範囲を広げた後に、次の 3 件も推奨どおりに確定した（同じ日）。

8. **`MarkerSend` の無い話しかけ**: 受け手の返事に `from 送り手の本体側名` を出す。
9. **返事の `Marker` と送り手の `MarkerSend`**: 返事の `Marker` を出す。
10. **消える時と優先**: 次の台詞が始まるまで出す。`Marker` と `MarkerSend` の字は `\![set,balloonmarker]` の字に勝ち、`from 送り手` は譲る。
