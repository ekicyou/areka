# 技術設計: ghost-call

## Overview

**Purpose**: 利用者と台本が、今のゴーストを残したまま別のゴーストを隣の新しい席に「呼ぶ」働きと、呼ぶ・呼ばれる・周りへの 6 つのイベント（`OnGhostCalling`・`OnGhostCalled`・`OnGhostCallComplete`・`OnOtherGhostBooted`・`OnOtherGhostClosed`・`OnOtherGhostChanged`）を、ukadoc の Reference の並びで届ける。あわせて、同じゴーストが 2 つの席で同時に起きる競合（件 1）を、起こされる側が起きる時点で確かめる 1 つの規則で断つ。

**Users**: SSP から乗り換えて 2 体以上のゴーストを並べたい利用者（右クリックのメニューの「他のゴーストを呼ぶ」）と、台本で相方を呼ぶゴーストの作者（`\![call,ghost,…]`）。

**Impact**: 完了 `multi-ghost-runtime` の「席を 1 つ足して起こす」口（`boot_extra_seat`）と、完了 `multi-ghost-closing` の席ごとの終わり・切り替え・並びの記憶の上に、入口（メニュー・台本・起動オプション）と、呼び出しの途中の控え・起き終わりの控え・周りへの知らせを載せる。kanade には起動の由来「呼ばれた」、起動の台詞を終えた知らせ、印の台詞の台本、止まったゴーストの最後の台本を足す。席を起こすすべての道（切り替え先・既定への戻し・呼び出し・前回の並びの復元・検査用の入口）が同じ 1 つの判定で二重起動を断つ。

### Goals
- メニューと台本 `\![call,ghost,…]`（`lastinstalled`・`random`・`sequential` を含む）で、動いていないゴーストを新しい席に起こす。
- 6 つのイベントを、SSP/2.9.42 の測りと要件討議の決めどおりの場面・Reference・順で送り、`OnGhostCalled` の 204 を `OnBoot` へ落とす。
- 呼べなかった道のどれでも、メッセージボックスもイベントも出さず、記録を 1 件以上残す。
- 同じゴースト（同じフォルダ名）を 2 つの席で同時に動かさないことを、起こす時点の 1 つの判定で保証する。
- 1 体だけで使う今の振る舞いを変えない。

### Non-Goals
- 席の集まり・識別子・窓とバルーンの作りと置き場所・`get_active_ghost_list` の作り（`multi-ghost-runtime`）。
- 止まり方・「すべて終了」・並びの記憶と復元の仕組みそのもの（`multi-ghost-closing`）。
- `OnOtherGhostTalk`・`\![set,otherghosttalk]`・`\![raiseother]`・`OnOtherGhostVanished`・呼んだ履歴のメニュー・`activeghostlist`・UUID での指定。

## Boundary Commitments

### This Spec Owns
- 呼び出しの入口 3 つ（メニューの枠 `CallGhost`・台本の受け口 `CallCueSink`・起動オプション `--option callghost` の起動の後の呼び出し）と、その名前の解決（呼び出し用の候補の絞り）。
- 呼ぶ側の席ごとの呼び出しの控え `CallInFlight`（`OnGhostCalling` の台詞の待ち・ユーザーの置き場への写しの待ち・起こす）。
- 起こされた席ごとの起き終わりの控え `ArrivalPending`（呼ばれた席の `OnGhostCallComplete`／`OnOtherGhostBooted`、切り替わった席の `OnOtherGhostChanged`）。
- 周りへの知らせの受け手の絞りと Reference の組み立て（`OnOtherGhostClosed` を含む）。
- 二重起動の判定 `seat_running`（1 つの関数）と、それを起こすすべての道と受け付けの道に当てること。
- kanade の語彙の追加: `BootOrigin::Called`（既存の `ChangedFrom` を使い回す）・`KanadeNotice::BootTalkEnded`・`TalkGap::Reached.script`・`KanadeStopped.closing_script`、`OnGhostCalled` の起動の根の行、6 つのイベント（起動の根の `OnGhostCalled` を含む）と 1 つのリソースの許可表の行、台本の控え（`talk_record`）。
- `check_script` の表の行、網羅台帳の 7 行、`doc/COMPAT_ARCHITECTURE.md` §8 の行、`dist/README.txt` の該当の行。

### Out of Boundary
- 席の作り（`GhostSeatIndex`・窓の置き場所・結線）、`boot_extra_strict`・`boot_ghost_strict` の中身。本 spec は呼ぶだけ。
- 1 体の終了・「すべて終了」・OS のシャットダウンの流れと名簿の書き方の決まり。本 spec は `take_down_seat` の手前に知らせを足し、呼び出しの起動の途中で止まった席の扱い（既定へ戻さない）を足すだけ。
- 切り替えの段（`SwitchStage`）と `end_switch` の時点。`OnOtherGhostChanged` は `end_switch` を動かさず、別の控えで待つ。
- シェル・バルーンの切り替えと読み直しの台詞の切れ目の扱い（`shell_balloon_switch.rs`・`reload.rs`）。本 spec は読むだけで直さない。
- kanade の起動の順そのもの（`OnInitialize` → … → 起動の根 → `basewareversion`）。

### Allowed Dependencies
- 層の向き: `areka-kanade`（語彙・運行表）→ `areka-runtime`（台本の受け口・台帳）→ `areka-session`（呼び出し・控え・知らせ・席の表）→ `areka` 本体（メニュー・起動オプション）。逆向きの参照は作らない。
- `areka-session` は `areka_runtime::skin_switch::SkinSwitchInFlight` と `reload::ReloadInFlight` を**読むだけ**（呼ぶ側の席の台詞の切れ目が使用中かの判定）。
- 既存の部品を使い回す: `resolve_switch_target`・`resolve_special_name`・`LastInstalledGhost`・`switch_copy::start`・`boot_extra_seat` の内側・`seat_session`・`SeatRoster`・`KanadeMsg::RaiseEvent`／`AwaitTalkGap`・`exit_wait::register_gate`・`GhostSeatForgetters`。
- kanade で触るのは `change.rs`・`schedule/boot.rs`・`schedule/events.rs`・`schedule/resources.rs`・`schedule/talk_gap.rs`・`schedule/mod.rs`・`schedule/types.rs`・新しい `schedule/talk_record.rs`・`msg.rs`・`actor.rs`・`actor_stop.rs`。`lib.rs` には触らない。`msg.rs`・`actor.rs`・`schedule/` の行と着地の順は、実装の前に `mcp-ssp-catch-up` と共有メモで合わせる。
- 本体の `main.rs` に触らない。areka-session の `reload.rs`・areka-mcp に触らない。`Cargo.lock` に触らない。新しい依存のクレートは足さない。

### Revalidation Triggers
- `KanadeNotice`・`TalkGap`・`KanadeStopped`・`BootOrigin` の形を変えるとき（UI の照合の腕が動く）。
- `seat_running` の比べ方（フォルダ名）や「動いている」の定義（席がセッションを持つ）を変えるとき（件 1 の保証が動く）。
- `boot_into`／`boot_extra_seat_with` 以外に席へゴーストを起こす道を足すとき（判定を通すこと）。
- `GhostSeatOrigin` の App の範囲の書き方を変えるとき（呼ばれた席の名簿）。
- kanade の台詞の切れ目の見張りを複数持てるように変えるとき（呼ぶ側の先回りの断りが要らなくなる）。

## Architecture

### Existing Architecture Analysis
- 2 体目を起こす口 `boot_extra_seat`（`ghost_seat_extra.rs`）は、断るとき記録して `Err` を返し、席も窓も残さない。kanade への起動の由来は `BootOrigin::Plain` に固定。
- 切り替えは `request_ghost_switch_with` → `accept_switch`（`SwitchInFlight` を席の表へ）→ 握手 → `switch_to` → `boot_into`（同期で SHIORI と窓を起こす唯一の点）→ `Steady` で `end_switch`。失敗は `switch_to_default` で既定へ 1 回戻し、戻せなければ `on_seat_lost`。
- 「行き先はほかの席に居るか」の判定は 3 か所で見る物も比べ方もばらばら（`other_seat_of`＝絶対パス・`default_elsewhere`＝`seat_current` のフォルダ名・`seat_of_folder`＝絶対パス）。どれも切り替えの途中の行き先を見ず、`boot_into` は確かめ直さない。
- kanade の `KanadeNotice::Steady` は `basewareversion` の完了で出る（起動の台詞の再生の完了ではない）。起動の台詞は `ActiveTalk{origin: "boot", script}` として追跡されている。
- 台詞の切れ目の口 `AwaitTalkGap` は kanade ごとに見張りを 1 つしか持たず、新しい依頼が古い返信端を捨てる。
- kanade が閉じるときは `OnClose` → 台詞 → SHIORI の unload → `KanadeNotice::Stopped` の順で、UI が止まりを知るのは unload の後。閉じるときに `OnDestroy` は送らない。
- 台本の文字列（SHIORI の返した台本）は kanade の中にだけあり、UI へ返る道は `ChangeHandoff.script` だけ。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Body
        MenuCall[CallGhost frame]
        StartupCall[startup call]
    end
    subgraph Runtime
        CallCue[CallCueSink]
        Ledger[consumer ledger]
    end
    subgraph Session
        CallEntry[ghost call entry]
        CallProgress[ghost call progress]
        Arrival[seat arrival]
        Notice[other ghost notice]
        SeatRun[seat running]
        ExtraBoot[boot extra seat]
        SwitchBoot[switch boot into]
        Closing[seat closing]
    end
    subgraph Kanade
        BootRoot[boot root]
        TalkRecord[talk record]
        TalkGapK[talk gap]
        Events[events allow list]
    end
    MenuCall --> CallEntry
    StartupCall --> CallEntry
    CallCue --> CallProgress
    CallProgress --> CallEntry
    CallEntry --> SeatRun
    CallProgress --> TalkGapK
    CallProgress --> ExtraBoot
    ExtraBoot --> SeatRun
    SwitchBoot --> SeatRun
    Closing --> SeatRun
    ExtraBoot --> BootRoot
    TalkRecord --> Arrival
    Arrival --> Notice
    Closing --> Notice
    Notice --> Events
```

**Architecture Integration**:
- Selected pattern: 研究の案 C（呼び出しは新しい部品・判定と起動の由来は既存へ足す）。呼び出しは送り出しの握手を持たない（呼ぶ側は止まらない）ので、`SwitchStage` を広げず別の控え `CallInFlight` にする。
- 境界の分け方: 入口（本体・runtime）→ 呼び出しの控え（session）→ 席を起こす口（session 既存）→ kanade。起き終わりの知らせは kanade が押し出し（`BootTalkEnded`）、session の起き終わりの控えが受けて周りへ配る。
- 既存の型を保つもの: `*_cue.rs` の自己選別と送り出し、席の表 `GhostSeatMap<T>`、`exit_wait` の門、席を忘れる口 `GhostSeatForgetters`、kanade の起動の根の表、許可表を通す汎用の入口。
- Steering compliance: イベントを投げ台本を再生する仕組みのまま足す（ベースウェアに判断やモードを足さない）。1 フレーム遅らせる解を取らない（起こす時点の同期の判定）。値の出し方は「変わった時点が分かるならプッシュ」（起動の台詞の終わりは kanade が知る＝押し出し）。

### Key Design Decisions

| # | 決め | 理由 | 退けた案 |
|---|---|---|---|
| D1 | 二重起動の判定は `ghost_seats::seat_running(world, folder, except)` の 1 関数。「動いている」＝その席が `GhostSeats` にセッションを持つ。比べ方はフォルダ名（`areka_ghost::same_folder_name`＝目録 `list_ghosts` と同じ `fold_key`） | 目録は同じフォルダ名を 1 つに畳むので、フォルダ名が areka のゴーストの同一性。絶対パスはユーザーの置き場への写しと元の置き場でずれる（`--test-extra-ghost` で実際に取り逃す）。`seat_current` は切り替えの `take_down` の後も前のゴーストを指すので「動いている」に使えない | 絶対パスで比べる／途中の行き先（`SwitchInFlight.target`）も数える（要件討議 議題 3 で起きる時点の確かめに決まった） |
| D2 | 起きる時点の確かめは `boot_into`（切り替え先と既定への戻し）と `boot_extra_seat_with`（呼び出し・復元・検査用の入口）の先頭、窓と SHIORI を起こす前に置く | 席にゴーストが起きる点はこの 2 つだけで、どちらも同期。`hold_between` で起動が後へずれても確かめは実際に起こす時点で走る | 受け付けの時点だけで断る（競合の窓が残る） |
| D3 | 呼び出しの控え `CallInFlight` を呼ぶ側の席の表に置く（呼ぶ側 1 席に 1 つ） | 呼ばれる側の席は起こすまで無い。呼ぶ側の止まり・席の忘れで一緒に片付く | `SwitchInFlight` を広げる（握手の段と噛み合わず、`end_switch` が読み直しの窓口へ告げる約束に混ざる） |
| D4 | `OnGhostCalling` は印つきの `AwaitTalkGap` で送り、印の台詞の台本を `TalkGap::Reached.script` で返す | `OnShellChanging` の前例どおり台詞の終わり・利用者の中断・終了の割り込みを kanade が決める。台本は kanade の `ActiveTalk.script` に既にある | `RaiseEvent`（台詞の終わりを待てず、台本も返らない） |
| D5 | 起動の台詞を終えたことは kanade が `KanadeNotice::BootTalkEnded { script }` で押し出す（起動ごとにちょうど 1 回・止まった起動では送らない） | 終わりの時点を知っているのは kanade だけ。UI から `AwaitTalkGap` で待つと見張りが 1 つのため、同じ席のシェルの切り替え・読み直しと重なって落ちる | 印なしの `AwaitTalkGap`／`Steady` を目印にする（台詞の再生の完了ではない） |
| D6 | 止まったゴーストの閉じるきっかけになった台本（「終了」の握手で `OnClose` が返した台本・`\-` を含む台本）は `KanadeStopped.closing_script` に載せる。強制・失敗・きっかけの台本が無いときは `None` | 止まりの知らせが止まりの中身を全部運ぶ（`handoff` と同じ型） | 止まる直前の別の知らせ（同じ線で順は保たれるが、UI が 2 通の間の控えを持つことになる） |
| D7 | `OnGhostCalled` は `BootOrigin::Called(ChangedFrom)` と `boot_root` の 1 行（欄が同じ既存の `ChangedFrom` を使い回し、kanade の `lib.rs` に触らない）。204 → `OnBoot` は既存の BootType の腕がそのまま効く | §8「範囲外の根は表に行を足すだけで入る」の前例 | 呼ばれた後に UI から `OnGhostCalled` を送る（起動の根が 2 つになる） |
| D8 | 呼ばれるゴーストのフォルダは `switch_copy::start` で背景に写してから起こす | 切り替えと同じユーザーの置き場の決まり。写しは UI スレッドの外（ゴーストの大きさを甘く見ない） | 同期の `writable_copy`（UI を止める）／写さない（保存が置き場の外へ書かれる） |
| D9 | 周りへの知らせ（`OnGhostCallComplete` を含む 5 つ）は session が Reference を組み、各席の kanade へ `RaiseEvent`（GET）で送る | 受け手の絞りと順は席の表を持つ session の仕事。kanade の汎用の入口の決まり（定常でだけ送る・台本が返れば今の台詞を置き換える）にそのまま乗る | kanade どうしで直に送る（席を知らない） |
| D10 | `OnOtherGhostClosed` は `take_down_seat` の先頭、`unseat` の前に送る | 閉じる席のすべての道（握手・`\-`・SHIORI の失敗・強制・既定へ戻せない）が通る 1 点で、閉じる席の名前とシェルがまだ読める | 終了の要求の時点（`\-`・失敗の道が通らない・別れの台詞がまだ無い） |
| D11 | `--option callghost` は起動の前の決めを `StartupCallGhost` の資源に置き、本体の `install::register` が登録する 1 回きりの系が最初の刻みで呼ぶ。起動の経路 `GhostRoute::CallGhost` は撤去する | 本体の `main.rs` に触らずに「起動の席と前回の並びの後」に呼べる（`resolve_boot` → `install::startup::install` → `boot_first_ghost`・`boot_restored` → 最初の刻み、の順） | 復元の並びの末尾に足す（`OnGhostCalled` にならない） |
| D12 | 呼び出しの起動を終えていない席（`ArrivalPending::Called` を持つ席）が止まったら、既定へ戻さずに降ろし、周りへ `OnOtherGhostClosed` も送らない | 要件 9.3（既定を足さない）と 6.4・9.5（呼べなかった扱い・知らせを送らない）。周りは `OnOtherGhostBooted` を受けていない | 普通の席と同じに既定へ戻す（利用者が求めていないゴーストが増える） |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI・席 | `bevy_ecs`（ワークスペースの版）・`areka-session` | 呼び出しの控え・起き終わりの控え・周りへの知らせ・判定 | 新しい依存なし |
| 運行 | `areka-kanade`（自前） | 起動の根・起動の台詞の終わりの知らせ・台本の控え・許可表 | 語彙の追加と運行表の観測 1 つ |
| 台本 | `dola::cue::CueSink`・`areka-runtime` | `\![call,ghost]` の受け口・台帳 | `*_cue.rs` の同型 |
| 記録 | `tracing` | すべての断り・取りやめ・失敗・知らせの記録 | `logging.md` の規約 |

## File Structure Plan

### Directory Structure（新しいファイル）
```
crates/
├── areka-kanade/src/schedule/
│   ├── talk_record.rs              # 台本の控え: 閉じるきっかけの台本・起動の台詞の見張りと BootTalkEnded の押し出し
│   └── talk_record_tests.rs
├── areka-runtime/src/
│   ├── call_cue.rs                 # \![call,ghost,…] の受け口（自己選別・名前と option の読み・送り出し・刻みを起こす）
│   └── call_cue_tests.rs
├── areka-session/src/
│   ├── ghost_call.rs               # 呼び出しの型（CallRequest・CallVerdict・CallInFlight）と入口 request_ghost_call（解決・断り・受け付け）
│   ├── ghost_call_progress.rs      # 呼び出しの進み: 台本の受信端の汲み取り・台詞の切れ目と写しの待ち・起こす・取りやめ・門と席の忘れ
│   ├── seat_arrival.rs             # 起き終わりの控え ArrivalPending（呼ばれた席・切り替わった席）と BootTalkEnded の受け手
│   ├── other_ghost_notice.rs       # 周りへの知らせ: 受け手の絞り・5 つのイベントの Reference の組み立て（純粋）・送り
│   ├── ghost_call_tests.rs         # 入口の分かれ目（名前の解決・断り）
│   ├── ghost_call_progress_tests.rs# 進みの分かれ目（台詞の切れ目の結果×写し・取りやめ・起動の失敗）
│   ├── seat_arrival_tests.rs       # 知らせの順・送らない場面・呼んだ側が居ないとき
│   ├── other_ghost_notice_tests.rs # Reference の並び（純粋）
│   └── seat_running_race_tests.rs  # 件 1: 2 席の競合の組み合わせと判定の分かれ目
└── areka/src/
    ├── menu/call_ghost_frame.rs    # 「他のゴーストを呼ぶ」の枠（一覧・印と灰色・選んだら呼ぶ）
    ├── menu/call_ghost_frame_tests.rs
    ├── install/startup_call.rs     # --option callghost の起動の後の 1 回きりの呼び出し
    └── install/startup_call_tests.rs
```

### Modified Files
- `crates/areka-kanade/src/change.rs` — `BootOrigin::Called(ChangedFrom)`（型は既存）・`KanadeNotice::BootTalkEnded { script }`・`TalkGap::Reached` に `script` を足す。
- `crates/areka-kanade/src/schedule/boot.rs` — `boot_root` に `Called` の行。`to_baseware_version` で起動の台詞の見張りを始める（`talk_record::begin_boot`）。
- `crates/areka-kanade/src/schedule/events.rs` — `on_ghost_called` の組み立て。`ALLOWED_EVENT_IDS` に `OnGhostCalling`・`OnGhostCallComplete`・`OnOtherGhostBooted`・`OnOtherGhostClosed`・`OnOtherGhostChanged` の 5 行。
- `crates/areka-kanade/src/schedule/resources.rs` — `ALLOWED_RESOURCE_IDS` に `callghostrootbutton.caption`（数の試験を 16 へ）。
- `crates/areka-kanade/src/schedule/talk_gap.rs` — 印の台詞を控えるときに `ActiveTalk.script` を写し、`Reached { marked, script }` で返す。
- `crates/areka-kanade/src/schedule/mod.rs` — `mod talk_record;` と、終わりの系列の入口で `talk_record::note_closing`、`step` の末尾で `talk_record::observe_boot_talk` を呼ぶ 2 行。
- `crates/areka-kanade/src/schedule/types.rs` — `State` に `talk_record: TalkRecord` の 1 欄。
- `crates/areka-kanade/src/msg.rs` — `KanadeStopped` に `closing_script: Option<String>`。
- `crates/areka-kanade/src/actor_stop.rs`・`crates/areka-kanade/src/actor.rs`（552 行の 1 行） — 止まりの知らせに最後の台本を載せる。
- `crates/areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs`・`script_restriction_tests.rs`・`lib.rs` — `CommandConsumer::CallSink` と `("call", Some("ghost"))` の行・見本・`probe_for` の腕・`pub mod call_cue`。
- `crates/areka-runtime/src/frame/switch.rs` — `TalkGap::Reached` の照合を `script` を含む形に（値は使わない）。
- `crates/areka-session/src/ghost_seats.rs` — `seat_running`・`GhostSeatOrigin::Called`（App の範囲を書く）。`seat_of_folder` は呼び手が無くなるので消す。
- `crates/areka-session/src/ghost_seat_extra.rs` — `boot_extra_seat_with(world, dir, origin, boot)` を足し、`boot_extra_seat` はそれを `BootOrigin::Plain` で呼ぶ。二重の断りを `seat_running` に替える。
- `crates/areka-session/src/ghost_switch_entry.rs` — `other_seat_of` を `seat_running` に替える。
- `crates/areka-session/src/ghost_switch.rs` — `PrevGhost` に `shell_folder` を足す。
- `crates/areka-session/src/ghost_switch_boot.rs` — `boot_into` の先頭の確かめ。`switch_to` で `ArrivalPending::Changed` を置く。`switch_to_default` で台本を空にし（Ref2）、既定がほかの席に居るかを `seat_running` で見る。
- `crates/areka-session/src/ghost_switch_notice.rs` — `on_notice` に `BootTalkEnded` の腕（`seat_arrival::on_boot_talk_ended` へ）。
- `crates/areka-session/src/ghost_session_handle.rs` — 知らせの名前の腕。
- `crates/areka-session/src/seat_closing.rs` — `default_elsewhere` を `seat_running` に替える。`on_seat_stopped` に呼び出しの起動の途中の席の腕。`take_down_seat` の先頭で `OnOtherGhostClosed`（最後の台本を引数で受ける）。
- `crates/areka-session/src/switch_seat.rs` — 台本の線に `call` を足す（預かり・席へ結ぶ・席を忘れるときの数え）。
- `crates/areka-session/src/runtime_boot.rs` — `CallCueSink` の channel と受け口の列の末尾。
- `crates/areka-session/src/ghost_session.rs` — `register_systems` で `ghost_call_progress::register` を呼ぶ 1 行。
- `crates/areka-session/src/switch_copy.rs` — 写しの答えの覗きを `&mut SwitchCopy` で受ける形にして呼び出しと分け合う。
- `crates/areka-session/src/boot_config.rs`・`boot_resolve.rs` — `call_ghost` の入力と `GhostRoute::CallGhost` を撤去（復元を飛ばす枝も）。
- `crates/areka-session/src/lib.rs` — 新しい 4 モジュールの宣言。
- `crates/areka/src/menu/mod.rs`・`captions.rs`・`plan.rs`・`ghost_frame.rs` — `Frame::CallGhost`（`Ghost` の直後・`ORDER` は 14）・見出しの行・区切りの群・`ghost_frame::register` から呼ぶ枠を登録。一覧の作りは `ghost_frame.rs` の関数を分け合う。
- `crates/areka/src/install/startup.rs`・`install/mod.rs` — `decide_call_ghost` の結果を起動の選びへ渡さず `StartupCallGhost` として残し、`install::register` が 1 回きりの系を登録する。
- 文字の見張りの試験: `crates/areka/src/runtime_tests/zorder_wiring_tests.rs`（受け口の列の字面）・`tick_gate_config_producers_tests.rs`（刻みを起こすファイルの表 42 → 43）・`runtime_tests/consumer_ledger_agreement_tests.rs`・`menu/mod_registry_tests.rs`・`menu/captions_tests.rs`。
- 文書: `doc/ukadoc-coverage/ledger/sakura-script.toml`（`call,ghost` の行）・`shiori.toml`（6 行）・`doc/COMPAT_ARCHITECTURE.md` §8・`dist/README.txt`。§8 には、台本の Reference を展開の前の形で載せること（SSP は展開の後）、`OnOtherGhostClosed` を「席と窓を降ろす前」に送ること（areka は閉じるときに `OnDestroy` を送らない）、背景で降ろし中の席を動いていない扱いにすることを書く。

## System Flows

### 呼び出し（メニュー・`--option=raise-event` つき）

```mermaid
sequenceDiagram
    participant Entry as ghost call entry
    participant Prog as ghost call progress
    participant CallerK as caller kanade
    participant Extra as boot extra seat
    participant CalleeK as callee kanade
    participant Arr as seat arrival
    participant Others as other kanades
    Entry->>Entry: resolve name and pre check seat running
    Entry->>CallerK: AwaitTalkGap with OnGhostCalling
    Entry->>Prog: CallInFlight on caller seat and copy start
    CallerK-->>Prog: TalkGap Reached with script
    Prog->>Prog: wait copy done
    Prog->>Extra: boot extra seat with Called origin
    Extra->>Extra: seat running check at boot time
    Extra->>CalleeK: boot with OnGhostCalled root
    CalleeK-->>Arr: Steady then BootTalkEnded with script
    Arr->>CallerK: OnGhostCallComplete
    Arr->>Others: OnOtherGhostBooted in boot order
```

- `--option=raise-event` の無い台本と起動オプションでは `AwaitTalkGap` を送らず、写しが要らなければ受け付けた同じ系の呼び出しの中で起こす（要件 2.6）。
- 台詞の切れ目の結果: `Reached` → 起こす（`script` を `OnGhostCalled` の Ref1 へ）。`CancelledByUser`・`Left{Closing|GhostChange|NotSteady}`・`NotSent` → 取りやめ。受信端が切れた → 呼ぶ側の席が止まった・見張りが置き換わった、のどちらでも取りやめ。
- 写しと台詞の切れ目は並んで待ち、両方が揃った刻みで起こす。

### 起こす時点の判定（件 1）

```mermaid
flowchart TD
    Start[boot into or boot extra seat with] --> Check{seat running elsewhere}
    Check -->|no| Boot[open windows and SHIORI]
    Check -->|yes switch target| Fallback[same as target boot failure]
    Check -->|yes default ghost| Lost[on seat lost take seat down]
    Check -->|yes call restore test entry| Refuse[refuse no seat left]
    Fallback --> DefaultCheck{default running elsewhere}
    DefaultCheck -->|no| BootDefault[boot default once]
    DefaultCheck -->|yes| Lost
```

- 判定は同じ刻みの中で、起こす時点の席の状態で決める（要件 10.6）。先回りの断り（受け付け・候補の絞り・メニューの印・`OnGhostCalling` の前）も同じ関数を今の席に当てる（要件 10.3）。

### 周りへの知らせの場面

```mermaid
stateDiagram-v2
    [*] --> Booting: called seat booted
    Booting --> Arrived: BootTalkEnded
    Booting --> Failed: stopped before end
    Arrived --> [*]: send OnGhostCallComplete then OnOtherGhostBooted
    Failed --> [*]: take down without default and log only
```

- 切り替わった席は `switch_to` で `ArrivalPending::Changed` を置き、`BootTalkEnded` で `OnOtherGhostChanged` を送る（既定へ戻ったときは Ref2 を空・Ref0/4/14 を前のゴーストに保つ）。
- 席が 1 体の終了で降ろされるときは `take_down_seat` の先頭で `OnOtherGhostClosed`。「すべて終了」・アプリの終わり・最後の 1 体は `take_down_seat` に来ないか `CloseScope::All` なので送らない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 「他のゴーストを呼ぶ」の一覧（切り替えと同じ名前と順） | CallGhostFrame | `ghost_frame::ghost_entries` | — |
| 1.2 | 選ぶと残したまま新しい席で起こす | CallGhostFrame・GhostCallEntry | `request_ghost_call` | 呼び出し |
| 1.3 | 動いているゴーストに印・灰色 | CallGhostFrame・SeatRunning | `seat_running` | — |
| 1.4 | 項目名のリソース `callghostrootbutton.caption` | CallGhostFrame・kanade resources | `FRAME_CAPTIONS`・`ALLOWED_RESOURCE_IDS` | — |
| 1.5 | メニューは `OnGhostCalling`（manual） | GhostCallEntry | `CallRequest{raise_event: true, origin: Manual}` | 呼び出し |
| 2.1 | 台本で残したまま呼ぶ | CallCueSink・GhostCallProgress | `CallRequestRaw` | 呼び出し |
| 2.2 | raise-event つきは `OnGhostCalling`（automatic） | CallCueSink・GhostCallEntry | `ChangeOrigin::Automatic` | 呼び出し |
| 2.3 | raise-event 無しは送らない | GhostCallEntry | `CallRequest.raise_event` | 呼び出し |
| 2.4 | 名前が空なら記録して続ける | CallCueSink | `call_ghost_no_name` | — |
| 2.5 | 知らない option は記録して無視 | CallCueSink | `call_cue_unknown_option` | — |
| 2.6 | 次の刻みを待たない | CallCueSink・GhostCallProgress | `TickWaker::wake`・同じ系で起こす | 呼び出し |
| 2.7 | 出どころで断らない | 台帳（`script_restriction` に行を足さない） | — | — |
| 3.1 | `\![change,ghost]` と同じ名前の解決 | GhostCallEntry | `resolve_switch_target` | — |
| 3.2 | `lastinstalled` | GhostCallEntry | `resolve_special_name`・`LastInstalledGhost` | — |
| 3.3 | `random` は動いているゴーストを外す | GhostCallEntry・SeatRunning | `call_candidates` | — |
| 3.4 | `random` の候補が無ければ呼べなかった | GhostCallEntry | `CallVerdict::NotFound` | — |
| 3.5 | `sequential` は呼んだゴーストの次・動いていれば飛ばす | GhostCallEntry | `call_candidates`（回した並び） | — |
| 4.1 | 決まって動いていないと確かめた後に `OnGhostCalling`（Ref0〜3＝呼ばれる側） | GhostCallEntry・OtherGhostNotice | `calling_refs` | 呼び出し |
| 4.2 | 台詞が終わってから起こす | GhostCallProgress・kanade talk_gap | `TalkGap::Reached` | 呼び出し |
| 4.3 | 中断・終了で取りやめ | GhostCallProgress | `TalkGap::CancelledByUser`・`Left` | 呼び出し |
| 4.4 | 204・送らないときは待たない | GhostCallProgress・kanade talk_gap | `MarkedEnd::NoTalk` | 呼び出し |
| 4.5 | 止まりかけ・切り替え中は断る | GhostCallEntry | `CallVerdict::CallerUnavailable` | — |
| 5.1 | `OnGhostCalled` の Reference | kanade boot・events | `BootOrigin::Called(ChangedFrom)`・`on_ghost_called` | 呼び出し |
| 5.2 | 204 なら `OnBoot` | kanade boot（既存の腕） | `boot_root` | 呼び出し |
| 5.3 | 台本なら起動の台詞・`OnBoot` を送らない | kanade boot（既存の腕） | — | 呼び出し |
| 5.4 | 初めての起動は `OnFirstBoot` | kanade boot（`first_boot` 最優先） | `boot_root` | — |
| 5.5 | 根のほかは 1 体目と同じ起動のイベント | kanade boot（順は不変） | — | — |
| 5.6 | 窓とバルーンは今の置き場所の決めで・呼んだ側を止めない | ExtraSeatBoot（既存） | `boot_extra_seat_with` | — |
| 6.1 | `OnGhostCallComplete`（起動の台詞の後・Ref0/1/2/7） | SeatArrival・OtherGhostNotice・kanade talk_record | `BootTalkEnded`・`call_complete_refs` | 周り |
| 6.2 | `OnOtherGhostBooted` を他の全員へ | SeatArrival・OtherGhostNotice | `recipients` | 周り |
| 6.3 | 呼んだ側が先・他は起きた順 | SeatArrival | `in_boot_order` | 周り |
| 6.4 | 起動の台詞の前に止まったら送らず呼べなかった | SeatArrival・SeatClosing | `is_call_booting`・`ghost_call_failed` | 周り |
| 6.5 | 呼んだ側が居なければ送らず記録 | SeatArrival | `ghost_call_complete_skipped` | 周り |
| 6.6 | 呼び出しでない起動では送らない | SeatArrival（控えが無い） | — | — |
| 6.7 | 起動の台詞を終えていない呼ばれた席への切り替えを断る | SwitchBoot（`request_ghost_switch_with`）・SeatArrival | `call_booting` | 周り |
| 7.1 | 1 体の終了で `OnOtherGhostClosed`（降ろす前・閉じるきっかけの台本） | SeatClosing・OtherGhostNotice・kanade talk_record | `take_down_seat`・`KanadeStopped.closing_script` | 周り |
| 7.2 | 既定へ戻さず降ろしたとき（Ref1 空） | SeatClosing | `StopHow::Fault`・`Lost` | 周り |
| 7.3 | 全員が止まる場面では送らない | SeatClosing | `CloseScope::All`・`app_ending` | 周り |
| 7.4 | 止まりかけには送らない | OtherGhostNotice | `recipients` | — |
| 8.1 | `OnOtherGhostChanged`（起動の台詞の後・Ref0〜15） | SeatArrival・OtherGhostNotice・SwitchBoot | `ArrivalPending::Changed`・`changed_refs` | 周り |
| 8.2 | 既定へ戻したときも（Ref2 空） | SwitchBoot・SeatArrival | `switch_to_default` | 周り |
| 8.3 | 1 体のときは送らない | OtherGhostNotice | `recipients`（空） | — |
| 8.4 | 止まりかけ・切り替え中には送らない | OtherGhostNotice | `recipients` | — |
| 9.1 | 決められなかったら何も起こさず記録 | GhostCallEntry | `ghost_call_unknown` | — |
| 9.2 | もう動いていれば断る | GhostCallEntry・SeatRunning | `ghost_call_refused` | — |
| 9.3 | 起こせなければ席を残さず・既定へ戻さない | GhostCallProgress・ExtraSeatBoot・SeatClosing | `ExtraSeatRefusal`・`on_seat_stopped` の腕 | 周り |
| 9.4 | メッセージボックスを出さない | 全体（UI 部品を使わない） | — | — |
| 9.5 | 失敗の知らせのイベントを送らない | GhostCallEntry・GhostCallProgress・SeatArrival | — | — |
| 9.6 | どの失敗の道にも記録 | 全体 | 「Error Handling」の表 | — |
| 10.1 | 同じゴーストを 2 席で動かさない | SeatRunning・SwitchBoot・ExtraSeatBoot | `seat_running` | 件 1 |
| 10.2 | 起きる時点の 1 つの規則 | SwitchBoot・ExtraSeatBoot | `boot_into`・`boot_extra_seat_with` | 件 1 |
| 10.3 | 先回りの断りも同じ判定 | GhostSwitchEntry・GhostCallEntry・CallGhostFrame・SeatClosing | `seat_running` | 件 1 |
| 10.4 | 切り替え先の二重は起動できなかったと同じ | SwitchBoot | `boot_target` → `switch_to_default` | 件 1 |
| 10.5 | 呼び出しの二重は呼べなかった | GhostCallProgress・ExtraSeatBoot | `ExtraSeatRefusal::DuplicateGhost` | 件 1 |
| 10.6 | 1 フレーム遅らせない | SeatRunning（同期） | — | 件 1 |
| 10.7 | 競合を決定論のテストで | `seat_running_race_tests.rs` | — | 件 1 |
| 10.8 | 1 体のときは今と同じ | SeatRunning（他の席が無ければ常に `None`） | — | — |
| 11.1 | 起動中の印と並びの末尾へ | ExtraSeatBoot・`GhostSeatOrigin::Called` | `writes_app_scope` | — |
| 11.2 | 起きなければ外す | ExtraSeatBoot・SeatClosing | `roster.withdraw`・`remove_clean` | — |
| 11.3 | 引数指定・読み取りだけでは触れない | SeatRoster（既存の `enabled`） | — | — |
| 11.4 | `--option callghost` を起動の後に呼ぶ | StartupCall | `StartupCallGhost` | — |
| 11.5 | もう起きていれば重ねない | StartupCall・SeatRunning | `seat_running` | — |
| 12.1 | `check_script` が知っている命令と答える | ConsumerLedger | `CommandConsumer::CallSink` | — |
| 12.2 | 網羅台帳の 7 行 | 文書 | — | — |
| 12.3 | §8 の行 | 文書 | — | — |
| 12.4 | 説明書 | 文書 | — | — |
| 13.1 | 1 体のときは今と同じ・6 つを送らない | OtherGhostNotice・SeatArrival | `recipients`（空） | — |
| 13.2 | 席と名前つきの記録 | 全体 | 「Error Handling」の表 | — |
| 13.3 | Reference・場面・順・204・解決の決定論テスト | テスト一式 | — | — |
| 13.4 | MCP の一覧と宛先に含める | 席の表（既存・`seat_session`） | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| SeatRunning | session（席の表） | 二重起動の判定 1 つ | 1.3, 3.3, 3.5, 9.2, 10.1–10.8, 11.5 | GhostSeats (P0) | Service |
| GhostCallEntry | session | 呼び出しの入口（解決・断り・受け付け） | 1.2, 1.5, 2.2, 2.3, 3.1–3.5, 4.1, 4.5, 9.1, 9.2, 9.5 | SeatRunning (P0), resolve_switch_target (P0), kanade AwaitTalkGap (P0) | Service, State |
| GhostCallProgress | session | 汲み取りと進み（待ち・起こす・取りやめ） | 2.1, 2.6, 4.2–4.4, 9.3, 9.5, 10.5 | ExtraSeatBoot (P0), switch_copy (P1) | State, Batch |
| ExtraSeatBoot | session（既存の拡張） | 由来つきで席を起こす・起きる時点の判定 | 5.6, 9.3, 10.2, 10.5, 11.1, 11.2 | SeatRunning (P0) | Service |
| SwitchBoot | session（既存の拡張） | 切り替え先・既定の起きる時点の判定・切り替わった控え | 8.1, 8.2, 10.2, 10.4 | SeatRunning (P0), SeatArrival (P1) | Service |
| SeatArrival | session | 起き終わりの控えと受け手 | 6.1–6.6, 8.1, 8.2 | OtherGhostNotice (P0), kanade BootTalkEnded (P0) | State, Event |
| OtherGhostNotice | session | 受け手の絞り・Reference・送り | 4.1, 6.1–6.3, 7.1–7.4, 8.1–8.4, 13.1 | kanade RaiseEvent (P0) | Service |
| SeatClosing | session（既存の拡張） | 閉じた知らせ・呼び出しの起動の途中で止まった席 | 6.4, 7.1–7.3, 9.3, 11.2 | OtherGhostNotice (P0) | Service |
| CallCueSink | runtime | `\![call,ghost]` の受け口 | 2.1, 2.4–2.6 | dola CueSink (P0) | Event |
| ConsumerLedger | runtime（既存） | `check_script` の表 | 2.7, 12.1 | — | State |
| CallGhostFrame | 本体 menu | 「他のゴーストを呼ぶ」の枠 | 1.1–1.5 | GhostCallEntry (P0), SeatRunning (P0) | — |
| StartupCall | 本体 install | 起動の後の 1 回の呼び出し | 11.4, 11.5 | GhostCallEntry (P0) | Batch |
| KanadeCallVocab | kanade | 起動の根・起動の台詞の終わり・台本の受け渡し・許可表 | 1.4, 4.2, 5.1–5.5, 6.1, 7.1, 8.1 | — | Event, State |

### session（席の表と呼び出し）

#### SeatRunning

| Field | Detail |
|-------|--------|
| Intent | 「そのゴーストはほかの席で動いているか」を答える唯一の関数 |
| Requirements | 1.3, 3.3, 3.5, 9.2, 10.1–10.8, 11.5 |

**Responsibilities & Constraints**
- 「動いている」＝その席が `GhostSeats` にセッションを持つ（切り替えの `take_down` から `reseat_session` までの席は持たない＝動いていない）。止まりかけ（終わりの握手の途中）の席はセッションを持つので動いている。
- 比べ方は、席のセッションの `ghost_dir` のフォルダ名と問いのフォルダ名を `areka_ghost::same_folder_name` で比べる。
- 起こす口 2 つ（`boot_into`・`boot_extra_seat_with`）と、受け付けの道（切り替えの受け付けと候補の絞り・呼び出しの受け付けと候補の絞り・メニューの印・既定への戻しの前の確かめ）のすべてがこの関数を使う。ほかに同じ判定を書かない。

##### Service Interface
```rust
/// ほかの席でそのゴースト（フォルダ名）が動いているか。`except` の席は数えない。
pub fn seat_running(world: &World, folder: &str, except: Option<GhostSeatId>) -> Option<GhostSeatId>;
```
- Preconditions: `folder` は目録の項目のフォルダ名（パスでない）。
- Postconditions: 返る席は `except` でなく、セッションを持ち、フォルダ名が一致する最も早く起きた席。
- Invariants: 他の席が無ければ常に `None`（要件 10.8・1 体のときの振る舞いは今と同じ）。
- 背景で降ろしている途中の席（`SeatReaper` が窓を片付けている席）はセッションを持たないので「動いていない」と数える。SHIORI の unload は `Stopped` の前に済んでいるので、同じゴーストを呼び直しても SHIORI が 2 つ同時に動くことはない。この扱いは `doc/COMPAT_ARCHITECTURE.md` §8 の件 1 の行に書く。

#### GhostCallEntry

| Field | Detail |
|-------|--------|
| Intent | 呼ぶ相手を決め、断るか受け付けて `CallInFlight` を置く |
| Requirements | 1.2, 1.5, 2.2, 2.3, 3.1–3.5, 4.1, 4.5, 9.1, 9.2, 9.5 |

**Responsibilities & Constraints**
- 判定の順（どの断りも `warn!` で `caller`（席）・`name`（呼ぶゴースト）・`reason` を残し、イベントは送らない）:
  1. 呼ぶ側の席が止まりかけ（`seat_closing::is_closing`）か `SwitchInFlight` を持つ → `CallerUnavailable{reason: closing|switching}`（4.5）。
  2. 呼ぶ側の席が既に `CallInFlight` を持つ → `Busy`。
  3. `raise_event` のとき、呼ぶ側の席が `SkinSwitchInFlight` か `ReloadInFlight` を持つ → `CallerUnavailable{reason: talk_gap_busy}`（kanade の見張りが 1 つのため・未決の点 2）。
  4. 起動の文脈が無い → `NoContext`。
  5. 名前の解決（下の表）。決まらない → `NotFound`（`ghost_call_unknown{reason, name}`・9.1・3.4）。
  6. `seat_running(folder, None)` が席を返す（呼ぶ側自身を含む）→ `RunningInOtherSeat{seat}`（9.2）。
  7. 受け付け: 呼ぶ側の名前と、呼ばれる側の `sakura_name`（`catalog::sakura_name`）を控え、`switch_copy::start` で写しを始め、`raise_event` なら `AwaitTalkGap{raise: OnGhostCalling}` を送る。`CallInFlight` を置き `info!(ghost_call_requested)`。写しが要らず `raise_event` も無ければ、その場で `GhostCallProgress::advance` を呼んで同じ系の中で起こす（2.6）。
- 名前の解決（目録 `list_ghosts` を 1 回読む）:

| 名前 | 候補 | 決め方 |
|---|---|---|
| ふつうの名前 | 目録の全部 | `resolve_switch_target(GhostSpec::Name)`（descript の `name` → フォルダ名・3.1） |
| `lastinstalled` | 目録の全部 | `resolve_special_name`（控え `LastInstalledGhost`・3.2）。動いていれば手順 6 で断る |
| `random` | 動いていない項目 | `resolve_special_name(current: None)`。候補 0 → `RandomEmpty`（3.3・3.4） |
| `sequential` | 呼ぶ側のゴーストの次から回した目録の並びのうち、動いていない項目 | `resolve_special_name(current: None)` が先頭を選ぶ＝呼ぶ側の次で動いていない最初の項目。候補 0 → `SequentialEmpty`（3.5） |
| メニュー・起動オプション | — | `GhostSpec::Folder`（目録の項目そのもの） |

- `resolve_special_name` の `UnresolvedReason` は切り替え用の文言（「切替を無視する」）を持つので、呼び出しの記録には `reason` の綴りだけを使い、`event` は `ghost_call_unknown` にする。

##### Service Interface
```rust
pub struct CallRequest {
    pub ghost: GhostSpec,          // Name（台本）か Folder（メニュー・起動オプション）
    pub raise_event: bool,         // 真なら呼ぶ側へ OnGhostCalling
    pub origin: ChangeOrigin,      // Manual（メニュー）／Automatic（台本・起動オプション）
}

pub enum CallVerdict {
    Accepted,                                  // 控えを置いた（待ちあり）
    Booted(GhostSeatId),                       // 同じ系の中で起こした
    Busy,
    CallerUnavailable { reason: &'static str },// closing | switching | talk_gap_busy | no_session
    NoContext,
    NotFound,
    RunningInOtherSeat { seat: GhostSeatId },
    Failed { reason: &'static str },           // 同じ系の中で起こせなかった（ExtraSeatRefusal の綴り）
}

pub fn request_ghost_call(world: &mut World, caller: GhostSeatId, req: CallRequest) -> CallVerdict;
```
- Postconditions: `Accepted` のときだけ呼ぶ側の席に `CallInFlight` が在る。断りではどの席・窓・SHIORI も増えない。

#### GhostCallProgress

| Field | Detail |
|-------|--------|
| Intent | 台本の受信端を汲み、控えを毎刻み進め、揃えば起こし、だめなら取りやめる |
| Requirements | 2.1, 2.6, 4.2–4.4, 9.3, 9.5, 10.5 |

**Responsibilities & Constraints**
- 系 `drain_call_requests` を `Input` の `dispatch_pointer_events` の後に登録（`ghost_session::register_systems` から 1 回）。先に各席の `CallRx` を汲んで `request_ghost_call(Name, raw.raise_event, Automatic)`、次に `CallInFlight` を持つ席ごとに `advance`。
- `advance` の決め（どの取りやめも `warn!(ghost_call_cancelled{caller, name, reason})`）:
  - 呼ぶ側の席が止まりかけ → 取りやめ `closing`（4.3）。
  - 台詞の切れ目: `Ok(None)` 待つ／`Reached{script}` → 台本を控えて揃い待ちへ／`CancelledByUser` → `user_break`（4.3）／`Left{Closing}` → `closing`／`Left{GhostChange}` → `ghost_change`／`Left{NotSteady}` → `not_steady`／`NotSent` → `error!` で `not_sent`／受信端が切れた → 席がセッションを持てば `gap_overtaken`、持たなければ `caller_stopped`。
  - 写し: `SwitchCopy::Running` は答えを覗く（`switch_copy::take_done`）。答えの無いまま切れた → 元のフォルダで起こす（`error!(ghost_call_copy_lost)`・切り替えの前例と同じ）。
  - 台詞と写しが揃ったら `boot_extra_seat_with(dir, GhostSeatOrigin::Called, BootOrigin::Called(ChangedFrom{caller の sakura_name, script（無ければ空）, caller の name, caller のフォルダの絶対パス}))`。成功 → 呼ばれた席に `ArrivalPending::Called` を置き `info!(ghost_call_booted)`。`Err` → `warn!(ghost_call_failed{reason})`（`DuplicateGhost` は `running_in_other_seat`・10.5）。どちらでも `CallInFlight` を外す。
- 席を忘れる口: 呼ぶ側の席が忘れられたら控えを捨て `warn!(ghost_call_dropped{reason: caller_gone})`。
- 終わりの門: `exit_wait::register_gate(world, "ghost-call", …)` で、アプリの終わりに全部の控えを捨てて記録する。

##### State Management
```rust
pub(crate) struct CallInFlight {
    pub target: CallTarget,        // dir（目録）・folder・name・sakura_name
    pub caller: CallerFace,        // folder・name・sakura_name・dir（受け付けた時点の呼ぶ側）
    pub origin: ChangeOrigin,
    pub gap: CallGap,
    pub copy: SwitchCopy,
}
pub(crate) enum CallGap {
    NotRaised,                               // OnGhostCalling を送らない
    Waiting(ReplyReceiver<TalkGap>),
    Done { script: Option<String> },         // 表示した OnGhostCalling の台本（204 は None）
}
```
- 持ち場: `GhostSeatMap<CallInFlight>`（呼ぶ側の席・1 席に 1 つ）。
- 並び: 呼ぶ側の席が違えば同時に複数の控えが在りうる。同じ相手を 2 つの席が呼んだら、後に起こす方が起きる時点の判定で断られる（10.5）。

#### ExtraSeatBoot（`ghost_seat_extra.rs` の拡張）

**Responsibilities & Constraints**
- `boot_extra_seat_with(world, dir, origin, boot: BootOrigin)` を足し、手順 8 の `BootOrigin::Plain` を引数にする。`boot_extra_seat(world, dir, origin)` は `boot_extra_seat_with(.., BootOrigin::Plain)` を呼ぶだけにする（`--test-extra-ghost`・前回の並びの復元の呼び手は変えない）。
- 手順 1 の二重の断りを `seat_running(folder_of(dir), None)` に替える（絶対パスの比べを捨てる）。窓・名簿・SHIORI より前（10.2）。
- `GhostSeatOrigin::Called` は `writes_app_scope() == true`（名簿の `add` → `bind`・`running`、失敗で `withdraw`・11.1・11.2）。引数指定の起動と読み取りだけの起動は名簿の `enabled` で既に書かない（11.3）。

```rust
pub fn boot_extra_seat_with(
    world: &mut World,
    ghost_dir: &Path,
    origin: GhostSeatOrigin,
    boot: BootOrigin,
) -> Result<GhostSeatId, ExtraSeatRefusal>;
```

#### SwitchBoot（`ghost_switch_boot.rs`・`ghost_switch_entry.rs` の拡張）

**Responsibilities & Constraints**
- `boot_into` の先頭（前提の確かめの後・`reopen_ghost_windows` の前）で `seat_running(&running_folder(ghost), Some(seat))`（`GhostDecision.folder` は `Option` なので、`None` のときも `boot_resolve::running_folder` がフォルダの末尾を返す）。席が返れば `warn!(ghost_switch_boot_refused{seat, ghost, other_seat, reason: running_in_other_seat})` を残して `false` を返す。呼び手の今の道がそのまま効く: 切り替え先なら `switch_to_default`（既定へ 1 回）、既定なら `fatal` → `on_seat_lost`（10.4）。
- `switch_to_default` の「既定はほかの席に居るか」と `seat_closing::default_elsewhere` は `seat_running(DEFAULT, Some(seat))` を呼ぶ（判定の 1 本化）。
- `request_ghost_switch_with` の `other_seat_of` と候補の絞りも `seat_running` を呼ぶ（10.3）。
- `request_ghost_switch_with` は、席が `ArrivalPending::Called` を持つ間（呼ばれて起動の台詞を終えていない間）の切り替えを受け付けの時点で断る（`warn!(ghost_switch_refused{seat, reason: call_booting})`）。台本の `\![change,ghost]`・メニューのどちらの切り替えも同じ。呼び出しの控えが切り替えで上書きされる道を作らない。
- `accept_switch` は `PrevGhost` に前のゴーストのシェルのフォルダ名（`runtime().mount().shell.dir` のフォルダ名）を控える。
- `switch_to` は起動の由来が `ChangedFrom` のときだけ（読み直し・ネットワーク更新を除く）、席に `ArrivalPending::Changed{prev: PrevGhost の名前とシェル, script: handoff.script}` を置く。`switch_to_default` は控えの `script` を `None` にする（8.2 の Ref2＝空）。`fall_back_seat`（動いていたゴーストの SHIORI の失敗）は落ちたゴーストを `prev` にした控えを置く。

#### SeatArrival

| Field | Detail |
|-------|--------|
| Intent | 起き終わったら呼んだ側と周りへ知らせる控え |
| Requirements | 6.1–6.6, 8.1, 8.2 |

##### State Management
```rust
pub(crate) enum ArrivalPending {
    /// 呼び出しで起きた席。
    Called { caller: GhostSeatId, caller_folder: String },
    /// 切り替わった席（既定への戻しを含む）。
    Changed { prev: GhostFace, script: Option<String> },
}
pub(crate) struct GhostFace { pub sakura_name: String, pub name: String, pub shell_folder: String }

pub(crate) fn on_boot_talk_ended(world: &mut World, seat: GhostSeatId, script: Option<String>);
pub(crate) fn is_call_booting(world: &World, seat: GhostSeatId) -> bool;
```
- 持ち場: `GhostSeatMap<ArrivalPending>`（起きた席・1 席に 1 つ・控えの無い席の `BootTalkEnded` は何もしない＝6.6）。
- `Called` の受け: 呼ばれた席の顔（名前・シェルのフォルダ名）と起動の台本で Reference を組む。呼ぶ側の席がセッションを持ち、そのフォルダ名が `caller_folder` と同じで、止まりかけでなければ `OnGhostCallComplete` を先に送る。違えば送らず `info!(ghost_call_complete_skipped{reason: caller_gone|caller_changed|caller_closing})`（6.5）。続けて呼ぶ側の席と呼ばれた席を除く受け手へ `OnOtherGhostBooted` を起きた順に送る（6.2・6.3）。
- `Changed` の受け: その席を除く受け手へ `OnOtherGhostChanged`（8.1・8.2）。
- 止まり・席の忘れで控えが残っていたら: `Called` は `warn!(ghost_call_failed{reason: stopped_before_boot_talk_end})`（6.4）、`Changed` は `debug!` で捨てる。
- 送る時点は `BootTalkEnded` を受けた系の中（同じ刻み・遅らせない）。

#### OtherGhostNotice

| Field | Detail |
|-------|--------|
| Intent | 周りへの知らせの受け手・Reference・送りを 1 か所に |
| Requirements | 4.1, 6.1–6.3, 7.1–7.4, 8.1–8.4, 13.1, 13.2 |

**Responsibilities & Constraints**
- 受け手 `recipients(world, exclude)`: 席を起きた順に回し、セッションを持ち、止まりかけでなく、`SwitchInFlight` を持たず、呼び出しの起動の途中（`is_call_booting`）でない席。`exclude` の席を除く（7.4・8.3・8.4）。
- 送り `send_get(world, seat, id, refs)`: その席の kanade へ `RaiseEvent{method: Get, reply: None}`。送れたら `debug!(other_ghost_notice_sent{event, seat, ghost})`、送れなければ `warn!(other_ghost_notice_send_failed)`。受け手が 0 なら `debug!(other_ghost_notice_none{event})` だけ（1 体のとき静か・13.1）。kanade が定常でなければ kanade が `raise_event_not_steady` を記録して捨てる（今の汎用の入口の決まり）。
- Reference の組み立ては純粋な関数（欠番は空文字・詰めない）:

| イベント | Reference |
|---|---|
| `OnGhostCalling` | 0＝呼ばれる側の本体側の名前・1＝`manual`／`automatic`・2＝呼ばれる側の名前・3＝呼ばれる側のフォルダの絶対パス |
| `OnGhostCalled`（kanade の根） | 0＝呼んだ側の本体側の名前・1＝表示した `OnGhostCalling` の台本（送らない・204 は空）・2＝呼んだ側の名前・3＝呼んだ側のフォルダの絶対パス・4〜6＝空・7＝呼ばれた側のシェル名 |
| `OnGhostCallComplete`／`OnOtherGhostBooted` | 0＝呼ばれた側の本体側の名前・1＝起動の台本（無ければ空）・2＝呼ばれた側の名前・3〜6＝空・7＝呼ばれた側のシェル名 |
| `OnOtherGhostClosed` | 0＝終わったゴーストの本体側の名前・1＝最後の台本（失敗の道は空）・2＝名前・3〜6＝空・7＝シェル名 |
| `OnOtherGhostChanged` | 0＝前の本体側の名前・1＝新しい本体側の名前・2＝前の `OnGhostChanging` の台本（既定への戻しは空）・3＝新しいゴーストの起動の台本・4＝前の名前・5＝新しい名前・6〜13＝空・14＝前のシェル名・15＝新しいシェル名 |

- 「シェル名」は今の `OnGhostChanged` の Ref7 と同じ形＝シェルのフォルダ名（kanade の `KanadeConfig.shell_folder`、UI では `runtime().mount().shell.dir` のフォルダ名）。パスの書き方は今の `OnGhostChanging` の Ref3 と同じ（`std::path::absolute` の文字列）。

```rust
pub(crate) fn recipients(world: &World, exclude: &[GhostSeatId]) -> Vec<GhostSeatId>;
pub(crate) fn calling_refs(target: &CallTarget, origin: ChangeOrigin) -> Vec<String>;
pub(crate) fn arrived_refs(face: &GhostFace, script: Option<&str>) -> Vec<String>;   // CallComplete・OtherGhostBooted・OtherGhostClosed
pub(crate) fn changed_refs(prev: &GhostFace, prev_script: Option<&str>, now: &GhostFace, now_script: Option<&str>) -> Vec<String>;
pub(crate) fn send_get(world: &World, seat: GhostSeatId, id: &'static str, refs: Vec<String>) -> bool;
```

#### SeatClosing（`seat_closing.rs` の拡張）

**Responsibilities & Constraints**
- `on_seat_stopped` の先頭近く（アプリの終わりの腕の後・既定への戻しの判定の前）に腕を足す: `is_call_booting(seat)` なら、既定へ戻さず `take_down_seat` で降ろし、名簿から席の項目を外し（11.2）、`warn!(ghost_call_failed{reason: stopped_before_boot_talk_end, how})`。周りへの `OnOtherGhostClosed` は送らない（D12）。
- `take_down_seat(world, seat, how, scope, reason, closing_script)` の先頭（`unseat` の前）で、`scope == One` かつ `app_ending` でなく呼び出しの起動の途中でないとき、`recipients(exclude: [seat])` へ `OnOtherGhostClosed` を起きた順に送る。Ref1 は `how` が `Handshake`／`ScriptEnd`／`Forced` なら `closing_script`、`Fault`／`Lost`／`Unwired`（kanade と結線していない席の `close_unwired`）なら空（7.1・7.2）。「すべて終了」は `CloseScope::All` で送らない。最後の 1 体は `quit_without_reservation` の道で `take_down_seat` に来ない（7.3）。
- `closing_script` は `on_seat_stopped` が `KanadeStopped.closing_script` から渡し、`on_seat_lost` は `None` を渡す。

### runtime（台本の受け口と台帳）

#### CallCueSink

**Responsibilities & Constraints**
- `change_cue.rs` と同じ型の兄弟。`("call", "ghost")` だけを自己選別し、ほかは `debug!(call_cue_skip)`。名前が空 → `warn!(call_ghost_no_name)` で送らない（2.4）。`--option=raise-event` は完全一致で真、ほかの option は `warn!(call_cue_unknown_option)` で無視して送る（2.5）。送れたら `TickWaker::new().wake()`（2.6）、送れなければ `warn!(call_cue_send_failed)`。
- `runtime_sinks` は channel を作って列の末尾に足し、受信端は `PendingSwitchLines.call` で預かって席に結ぶ（`CallRx`）。

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRequestRaw { pub name: String, pub raise_event: bool }
#[derive(Clone)]
pub struct CallCueSink { tx: Sender<CallRequestRaw> }
impl CallCueSink { pub fn new(tx: Sender<CallRequestRaw>) -> Self; }
impl dola::cue::CueSink for CallCueSink { fn emit(&mut self, cue: TalkCue); }
```

#### ConsumerLedger
- `CommandConsumer::CallSink`（ukadoc の URL の行は素の形で書く）と `CANONICAL_ROWS` の `("call", Some("ghost"), CallSink)`。見本 `samples()` に `("call", Some("ghost"), vec!["ghost", "B"])`。`script_restriction` には行を足さない（2.7）。`check_script` は表を引くので `\![call,ghost]` を知っている命令と答え、ゴーストは何もしない（12.1）。

### 本体（入口）

#### CallGhostFrame（summary）
- `Frame::CallGhost` を `Frame::Ghost` の直後に置く。見出しは `(Some("callghostrootbutton.caption"), Frame::CallGhost, "他のゴーストを呼ぶ")`（1.4）。
- 子の一覧は `ghost_frame.rs` の一覧の作り（目録の順・descript の `name`、無ければフォルダ名）を分け合う（1.1）。`seat_running(folder, None)` が席を返す項目は `checked: true, enabled: false`（1.3）。
- 選んだら `request_ghost_call(world, menu.seat, CallRequest{Folder(folder), raise_event: true, origin: Manual})` と `debug!(menu_call_ghost_selected, verdict)`（1.2・1.5）。
- 登録は `ghost_frame::register` の中から（本体の `main.rs` に触らない）。

#### StartupCall（summary）
- `install/startup.rs` の `run_before_boot` は `decide_call_ghost` が `Choose{folder}` を返しても起動の選びへ渡さず、`StartupInstall.call_after_boot` に残す。`install::startup::install` が `StartupCallGhost(folder)` を資源に置く。
- `install::register` が `Input` に 1 回きりの系 `startup_call::run` を登録する。最初の刻みで資源を取り、起動の席（起きた順の最初の席）を呼ぶ側に、`folder` が `seat_running` で動いていれば `info!(startup_callghost_already_running)` で何もしない（11.5）。そうでなければ `request_ghost_call(caller, CallRequest{Folder(folder), raise_event: false, origin: Automatic})`（11.4・`OnGhostCalled` の Ref1＝空）。起動の席が無ければ `warn!(startup_callghost_no_caller)`。
- 起動の経路 `GhostRoute::CallGhost` と、それで前回の並びの復元を飛ばす枝を撤去する（ふだんの選び方と復元で起動した後に呼ぶ）。

### kanade

#### KanadeCallVocab

**Contracts**: Event, State

```rust
// change.rs
/// 呼ばれた起動。中身は呼んだゴーストの情報（`OnGhostCalled` の Ref0〜3）で、欄が同じ既存の `ChangedFrom` を使う。
pub enum BootOrigin { /* 既存 */ Called(ChangedFrom) }

pub enum KanadeNotice {
    /* 既存 */
    /// 起動の台詞を終えた（起動ごとに 1 回・定常に入った後）。`script` は起動の台本（無ければ None）。
    BootTalkEnded { script: Option<String> },
}

pub enum TalkGap {
    /// `script` は印の台詞の台本（印の無い依頼・印が台詞を返さなかったときは None）。
    Reached { marked: Option<MarkedEnd>, script: Option<String> },
    /* 既存 */
}

// msg.rs
pub struct KanadeStopped {
    pub cause: KanadeStopCause,
    pub handoff: Option<ChangeHandoff>,
    /// 閉じるきっかけになった台本（`OnClose` の返した台本か `\-` を含む台本。強制・失敗・無ければ None）。
    pub closing_script: Option<String>,
}
```

- 起動の根: `boot_root` に `BootOrigin::Called(from) => Some(events::on_ghost_called(from, &config.shell_folder, snapshot))`。`first_boot` は先に返るので初めての起動は `OnFirstBoot`（5.4）。BootType の `NoContent` は既存の腕で `OnBoot`（Ref6・7 は `Plain` と同じ＝前回きれいに終わった扱い・5.2）。台本なら `OnBoot` を飛ばす既存の腕（5.3）。根も殻の送り出しで許可表を通る（`OnGhostChanged` と同じ）ので、`OnGhostCalled` も許可表に載せる。
- 許可表: `ALLOWED_EVENT_IDS` に 6 行（5 つのイベントと起動の根の `OnGhostCalled`）、`ALLOWED_RESOURCE_IDS` に 1 行。
- 台本の控え `talk_record`（`State.talk_record`）:
  - `note_closing(state, script)`: 終わりの系列に入るとき、きっかけの台本を控える。「終了」の握手は `OnClose` が返した台本（204 なら控えない）、台本の `\-` は `\-` を含む今のトーク。強制・SHIORI の失敗では控えない。
  - `begin_boot(state, talk: Option<(TalkId, String)>)`: `to_baseware_version` が起動の台詞（無ければ `None`）を控える。
  - `observe_boot_talk(state) -> Option<Action>`: 見張りがあり、相が `Steady` で、終了・切替の保留が無く、今のトークが起動の台詞でない（終わった・中断・置き換わった・無かった）とき、`Action::Notice(KanadeNotice::BootTalkEnded{script})` を 1 回だけ返して見張りを外す。`step` の末尾で `talk_gap::observe` の後に呼ぶ。終了系列・切替の相へ入ったら送らない（止まる）。
  - 止まりの知らせ: 殻が `notify_stop` に `closing_script` を渡す。
- 台詞の切れ目: `observe` が印の応答の後に今のトークを印の台詞として控えるとき、その `ActiveTalk.script` を見張りに写し、`Reached` に載せる。

**Implementation Notes**
- 1 体だけの起動でも `BootTalkEnded` は出るが、控えの無い席では UI が何もしない（SHIORI へのイベントは変わらない・13.1）。
- `KanadeNotice` と `TalkGap` の照合の腕: `ghost_switch_notice::on_notice`・`ghost_session_handle` の名前・`areka-runtime/src/frame/switch.rs`（`Reached` の形）。`reload.rs` は `Reached { .. }` で変更不要。

## Data Models

### Domain Model
- **呼び出し**（呼ぶ側の席に属す・寿命＝受け付けから起こすか取りやめるまで）: `CallInFlight`。
- **起き終わりの控え**（起きた席に属す・寿命＝起こしてから `BootTalkEnded` か止まりまで）: `ArrivalPending`。
- **席の同一性**: フォルダ名（`fold_key`）。どの時点でも、セッションを持つ席どうしでフォルダ名は重ならない（不変条件・10.1）。
- **台本の控え**（kanade の `State` に属す）: 閉じるきっかけの台本・起動の台詞の見張り。

### Data Contracts & Integration
- UI → kanade: `AwaitTalkGap{raise: GapRaise{id: "OnGhostCalling", references, method: Get}}`・`RaiseEvent{id, references, method: Get, reply: None}`。
- kanade → UI: `KanadeNotice::BootTalkEnded{script}`・`TalkGap::Reached{marked, script}`・`KanadeStopped{.., closing_script}`。
- 台本の文字列は SHIORI が返した台本そのもの（環境変数の展開の前・未決の点 3）。

## Error Handling

### Error Strategy
- 呼び出しの失敗はメッセージボックスもイベントも出さず、記録だけ（9.4・9.5）。呼ぶ側とほかの席は止めない。
- 断る・取りやめる・失敗する道のどれでも、`caller`（席）・`ghost`（名前）・`reason` つきの記録を 1 件以上残す（9.6・13.2）。

| 場面 | 記録 | 結果 |
|---|---|---|
| 名前が空（台本） | `warn call_ghost_no_name` | 送らない・台本は続く |
| 知らない option | `warn call_cue_unknown_option` | 無視して送る |
| 送り出しの失敗 | `warn call_cue_send_failed` | 呼ばない |
| 呼ぶ側が止まりかけ・切り替え中・台詞の切れ目が使用中・控え済み | `warn ghost_call_refused{reason}` | 呼ばない |
| 名前が決まらない（名前・`lastinstalled` の控え無しか指す先無し・`random`／`sequential` の候補無し） | `warn ghost_call_unknown{reason, name}` | 呼ばない |
| もう動いている（受け付け） | `warn ghost_call_refused{reason: running_in_other_seat, other_seat}` | 呼ばない |
| `OnGhostCalling` の取りやめ（中断・終了・切替・定常でない・見張りの置き換え・呼ぶ側の停止） | `warn ghost_call_cancelled{reason}` | 呼ばない |
| `OnGhostCalling` を送れなかった | `error ghost_call_cancelled{reason: not_sent}` | 呼ばない |
| 写しの答えが届かない | `error ghost_call_copy_lost` | 元のフォルダで起こす |
| 起こす時点でもう動いている | `warn extra_seat_duplicate` ＋ `warn ghost_call_failed{reason: running_in_other_seat}` | 席を残さない |
| フォルダ・バルーン・窓が読めない・SHIORI が起きない・名簿が書けない | 既存の `extra_seat_*` ＋ `warn ghost_call_failed{reason}` | 席を残さない（名簿が書けないのは既存どおり `write_failure::fatal`） |
| 起動の台詞の前に止まった | `warn ghost_call_failed{reason: stopped_before_boot_talk_end, how}` | 既定へ戻さず降ろす・名簿から外す |
| 呼んだ側が居ない・変わった・止まりかけ | `info ghost_call_complete_skipped{reason}` | `OnOtherGhostBooted` だけ送る |
| 呼ぶ側の席が忘れられた・アプリの終わり | `warn ghost_call_dropped{reason}` | 控えを捨てる |
| 切り替え先が起こす時点でほかの席で動いている | `warn ghost_switch_boot_refused{reason: running_in_other_seat}` | 既定へ 1 回戻す（今の道） |
| 呼ばれて起動の台詞を終えていない席への切り替え | `warn ghost_switch_refused{reason: call_booting}` | 切り替えない |
| 周りへの知らせを送れなかった | `warn other_ghost_notice_send_failed` | 次の受け手へ続ける |

### Monitoring
- 成功の道: `info ghost_call_requested`・`info ghost_call_booted`・`debug other_ghost_notice_sent`。`get_log` の履歴（info 以上）で呼び出しの受け付けと起動が追える。

## Testing Strategy

すべて決定論（実時間・実 GPU を判定に使わない）。kanade は運行表の純粋な `step`、session は既存の偽の SHIORI と 2 席の足場（`ghost_seats_pair_*_test_support`・`SwitchRig`・`FakeShiori`）で組む。

### Unit Tests
- kanade `boot_root_tests`: `Called` の根の Reference（0〜7）、204 → `OnBoot`（Ref6・7 が `Plain` と同じ）、台本 → `OnBoot` なし、`first_boot` → `OnFirstBoot` が勝つ（5.1〜5.4）。
- kanade `talk_record_tests`: `BootTalkEnded` が 204 の起動で `Steady` の直後に 1 回、起動の台詞が起動中に終わった・定常で終わった・中断・置き換わったで 1 回、終了の保留・切替・`\-` で 0 回。`closing_script` が握手の `OnClose` の台本・`\-` を含む台本で、`OnClose` の 204・強制・失敗で `None`（6.1・7.1）。
- kanade `talk_gap_tests`: `Reached.script` が印の台詞の台本・`NoTalk` で `None`・印なしで `None`（4.2・4.4）。許可表の数の試験（6 行・1 行）。
- runtime `call_cue_tests`: 自己選別・名前・空の名前・`raise-event`・知らない option・刻みを起こす（2.1〜2.6）。台帳の見本と `check_script` の判定（12.1）。
- session `other_ghost_notice_tests`: 5 つの Reference の並び（欠番の空文字・Ref14/15 の位置）と受け手の絞り（止まりかけ・切り替え中・呼び出しの起動の途中・除く席）（4.1・6.1・7.1・8.1・7.4・8.4）。

### Integration Tests（session）
- `ghost_call_tests`: 名前の解決の分かれ目（ふつう・`lastinstalled` の控え無し／指す先無し／動いている・`random` の候補の絞りと空・`sequential` の回しと飛ばしと空・自分自身）と断りの順（止まりかけ・切り替え中・控え済み・台詞の切れ目が使用中・文脈無し）。断りで席・窓・名簿が増えず、どのイベントも送られず、記録が 1 件以上（3.1〜3.5・4.5・9.1・9.2・9.5・9.6）。
- `ghost_call_progress_tests`: 台詞の切れ目の結果 × 写し（無し・走っている・切れた）の表。`raise-event` 無しで写しが要らなければ同じ系の中で `Booted`。取りやめの各理由。起こした席の `OnGhostCalled` の Ref1（台本・空）（2.6・4.2〜4.4・5.1）。
- `seat_arrival_tests`: `OnGhostCallComplete` → `OnOtherGhostBooted` の順と受け手（呼んだ側には `OnOtherGhostBooted` を送らない）、呼んだ側が止まった・切り替わった・止まりかけ、起動の台詞の前に止まった（既定へ戻さない・名簿から外す・`OnOtherGhostClosed` を送らない）、呼び出しでない起動で送らない、起動の台詞を終えていない呼ばれた席への切り替え（台本・メニュー）が `call_booting` で断られ控えが残る、`OnOtherGhostChanged` の送る時点（`BootTalkEnded`）と既定への戻しの Ref2 空、1 体で送らない（6.1〜6.6・8.1〜8.4・9.3・11.2・13.1）。
- `seat_closing` の既存の試験に足す: `OnOtherGhostClosed` の握手・`\-`・失敗（既定がほかの席・既定も起きない）の Ref1、「すべて終了」・最後の 1 体・アプリの終わりで 0 件、送る時点が `unseat` の前（7.1〜7.4）。
- `seat_running_race_tests`（件 1）: 席 A の切り替え先 X の受け付け後・起こす前に、席 B が X への切り替え／X の呼び出し／既定への戻しを受け付ける各組み合わせ。結果＝先に起こした方が X を持ち、後の方は起こす時点で断られ（切り替えは既定へ 1 回・既定もほかの席なら降ろす／呼び出しは席を残さない）、同時に 2 席が X を持つ時点が無い。先回りの断り（動いている X の受け付け・候補・メニューの印）。`hold_between` で起動がずれた場合。1 体のときの切り替えと既定への戻しが今と同じ。比べ方がフォルダ名（元の置き場と写しのパスが違っても同じゴースト）（10.1〜10.8）。
- `ghost_seat_extra` の既存の試験: `Called` の由来で名簿の `add`／`bind`／`running`／失敗の `withdraw`、引数指定の起動で触れない（11.1〜11.3）。

### 本体の試験
- `call_ghost_frame_tests`: 一覧の名前と順が「ゴースト」と同じ、動いている項目が印つきで灰色、見出しのリソースと既定の名前、選んだら `Manual`・`raise_event` の呼び出し（1.1〜1.5）。`mod_registry_tests`・`captions_tests` の 14 枠。
- `startup_call_tests`: `--install`＋`callghost` で起動の後に 1 回呼ぶ（`raise_event` 無し）、もう動いていれば呼ばない、`--install` 無し・読み取りだけ・起動の引数でゴースト指定では呼ばない（11.4・11.5）。
- 字面の見張り: `zorder_wiring_tests`（受け口の列）・`tick_gate_config_producers_tests`（43 行）・`consumer_ledger_agreement_tests`（`CallSink` の到達）。

### 実機の確かめ（排他テストの机・終わったら即手放す）
- emo2 から `\![call,ghost,…,--option=raise-event]` で 2 体目を呼び、`RUST_LOG` を呼び出しの判定の分岐まで開けて、`ghost_call_requested` → `ghost_call_booted` → `other_ghost_notice_sent` の順と、メニューの「他のゴーストを呼ぶ」の印を確かめる。

## Migration Strategy
- `--option callghost` の意味が「起動するゴーストを選ぶ」から「起動の後に 2 体目として呼ぶ」へ変わる。`GhostRoute::CallGhost`・`GhostInputs.call_ghost`・その試験（`boot_resolve_option_tests` ほか）は撤去し、`startup_call_tests` に置き換える。`dist/README.txt` の 44・75 行を直す。
- 前回の並びに既に居るゴーストを `--install`＋`callghost` で入れ直したときは、復元で起きるので重ねて呼ばない（11.5）。

## 設計討議で決めたこと（2026-12-06）

設計の下書きの未決の点と検証の重大な指摘を、推奨案で一括して決めた。

1. **kanade の約束の外のファイル**: 呼ばれた起動の中身は欄が同じ既存の `ChangedFrom` を使い回し、`lib.rs` に触らない。閉じるきっかけの台本は止まりの知らせ `KanadeStopped` に載せる（止まりの知らせ 1 通が中身を全部運ぶ）。`msg.rs`・`actor.rs`・`actor_stop.rs`・`schedule/` で触る行と着地の順は、実装の前に `mcp-ssp-catch-up` と共有メモで合わせる。
2. **呼ばれた席の起動の途中の切り替え**: 呼ばれて起動の台詞を終えていない席への切り替えは、受け付けの時点で `call_booting` として断り記録する（起き終わりの控えが記録なしに上書きされる道を作らない）。
3. **台詞の切れ目の見張りが 1 つ**: 呼ぶ側の席でシェルの切り替えか読み直しが進んでいれば `OnGhostCalling` つきの呼び出しを先回りで断り（`talk_gap_busy`）、待ちの間に見張りが置き換わったら取りやめる（`gap_overtaken`）。見張りを複数にはしない。
4. **Reference の台本**: SHIORI が返したままの台本（環境変数の展開の前）を載せ、SSP との違いを §8 に書く。
5. **`OnOtherGhostClosed` の Ref1**: 閉じるきっかけになった台本だけを載せる（握手の `OnClose` の台本・`\-` を含む台本）。`OnClose` の 204・強制・失敗では空。古いトークを載せない。
6. **既定へ戻ったときの `OnOtherGhostChanged`**: 前の欄（Ref0・4・14）は周りが最後に見ていたゴースト（切り替えの元）、Ref2 は空。動いていたゴーストの SHIORI の失敗で戻ったときは落ちたゴースト。
7. **起動の台詞の前に閉じた呼ばれた席**: `OnOtherGhostClosed` を送らず、呼べなかったとして記録し、名簿から外す。
8. **受け手の絞り**: 5 つのイベントで 1 つの決まりにそろえ、止まりかけ・切り替え中・呼び出しの起動の途中の席を外す（要件 7.4 も同じ形に直した）。
9. **メニューの位置**: 「ゴースト」の直後・同じ区切りの群。
10. **写しの待ち（`OnGhostCalling` の台詞の後）の間に呼ぶ側が切り替わり始めたとき**: 受け付けた時点の呼ぶ側で続け、取りやめるのは呼ぶ側の終了だけ。呼んだゴーストが変わっていれば `OnGhostCallComplete` を送らず記録する。`OnGhostCalling` の台詞の再生中に切り替わり始めたら、kanade の見張りが切れるので `ghost_change` で取りやめる。
11. **呼ばれた席の由来**: `GhostSeatOrigin::Called` を足し、名簿の書き方は起動の席と同じ。
12. **「`OnDestroy` より前」の読み**: 「席と窓を降ろす前」と読み、§8 に書く。

**Risks**
- `KanadeNotice`・`TalkGap`・`KanadeStopped` の形の変更で、試験の構造体の字面が約 26 か所動く（機械的）。
- `--option callghost` の意味の変更は利用者に見える振る舞いの変更（説明書で知らせる）。
