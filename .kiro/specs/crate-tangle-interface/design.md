# Design Document: crate-tangle-interface

## Overview

**Purpose**: 背骨の 4 クレート（areka → areka-session → areka-input → areka-runtime）の間で、下の層が上の層を関数ポインタで呼び返す口を 0 にする。層の間で受け渡す型は新しいクレート `areka-interface` に置く。下の層は状態を World から直接読み書きし、上の層へ伝えることはチャンネルの知らせで送る。

**Users**: areka の開発者が、機能を足すときと、流れを追うときに使う。機能を足すときに下の層の束を直さずに済み、`Cargo.toml` の依存の向きが呼び出しの向きと一致する。

**Impact**: 4 つの束（`SessionHooks`・`BodySystems`・`InputHooks`・`TooltipPort`）と、何もしない束 `NO_BODY`、据え忘れの記録が無くなる。利用者と SHIORI から見た動きは変えない。

パスは `crates/` からの相対で書く。行番号は main `56ceff094` のものである。

### Goals

- 対象の口を 0 にし、`crate-survey gate` の上限 0 の行で見張る。
- 層の間のやり取りを、状態・印・知らせ・自分での登録・下への移動・上での順の組み立ての 6 つの形だけにする。
- 知らせを送ったフレームの中で、受け手が処理を終える。
- 記録の文・名前・出所と、SHIORI へ送るイベントの順と中身を変えない。

### Non-Goals

- 利用者に見える振る舞いの変更と、新しい機能。
- 本体の `runtime_tests/`・`session_tests/` の引っ越し（`crate-tangle-tests-home`）。
- `src/` のフォルダ分け（`crate-tangle-src-folders`）。
- 背骨の外のクレート（wintf・areka-kanade・areka-ghost・areka-reactor ほか）の中の構成。
- 本体の機能をクレートに分けること。
- 依存の行の数を減らすこと。

## Boundary Commitments

### This Spec Owns

- クレート `areka-interface` と、その中の型（状態・印・知らせ・受け口の列）。
- 対象の口の全部の置き換えと、呼び出し元（本番・テスト・テストの支え）の書き直し。
- 知らせの仕組み（送り口の列・取り出しの段・取り出しを回す系）。
- 下へ移す処理: 終了の統合操作（`quit_app` ほか）・入力の門（`hold.rs`）・シェルの層の記憶の置き場の決め（`layer_root`）・最後のシェルとバルーンの記憶の投函。
- `limits.toml` の行、`structure.md`・`tech.md` の節、未完了の spec の文書の直し。

### Out of Boundary

- wintf の口（`OnCloseRequest`・`OnSessionEnd` ほか）と、areka-session の中で閉じる口。
- areka-placement の `GhostSeatForgetters` の形。登録先として使うだけで、型は変えない。
- areka-ghost の `GhostRuntime` と `BootCueSink` の形。
- areka-talk の名前と中身。
- 完了した spec の文書と `roadmap-history.md`。

### Allowed Dependencies

- `areka-interface` の内部依存は、自分の型が名指す型の持ち主だけにする: areka-placement・areka-ghost・areka-kanade・areka-seriko・areka-sylphya・areka-talk・areka-actor・dola・wintf。外部は bevy_ecs だけ。
- `areka-interface` は背骨の 4 クレートに、本番でもテストでも依存しない。
- 背骨の 4 クレートは `areka-interface` に直接依存し、型を再公開しない。
- areka-input と areka-session は areka-reactor に依存しない。
- 背骨の向き（areka → areka-session → areka-input → areka-runtime）は変えない。

### Revalidation Triggers

- `Notice` の変種を足す・消す・運ぶ値を変える。
- 取り出しの段（`NoticeDrain`）を回す場所を変える。
- 席のゴースト（`SeatGhost`）を席の表へ出す時点と、取り出す時点を変える。
- 印（`BusyMarks`・`BootHold`・`TooltipAvailability`）を書く所を増やす。
- `areka-interface` に内部依存を足す。

## Architecture

### Existing Architecture Analysis

- 束は 4 つで、口は 35 ある（`areka-runtime/src/session_hooks.rs:21` 14・`areka-session/src/body_systems.rs:12` 16・`areka-input/src/hooks.rs` 1・`areka-input/src/tooltip_port.rs:51` 4）。
- エンジンの間はチャンネルのメッセージでやり取りする（規約は `areka-actor/src/lib.rs` の冒頭）。主スレッドの側も、台本の指令は受け口がチャンネルへ送り、`Input` の系が取り出す（`areka-session/src/runtime_boot.rs:69` の `runtime_sinks`）。
- 1 回の刻みは 13 本の段を `Input` → `Update` → … → `FrameFinalize` の順に回す（`wintf/src/ecs/world/mod.rs:635-659`）。毎フレームの相 `frame_system` は `Update` に在り（`areka-runtime/src/lib.rs:800`）、終わる相 `ghost_quit_system` はその前に走る（`areka-session/src/ghost_quit.rs:117`）。窓は `UISetup` で作る。
- 窓の手続きから World を借りて呼ばれる関数（`OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`・`OnKeyDown`）は、刻みの外で走る（`wintf/src/ecs/window_proc/lifecycle.rs:100,154`）。
- `crate-survey` は、`Resource` の構造体が持つ関数ポインタとクロージャの箱を口に数える。`Vec` で包んでも数える（`doc/crate-survey.md` の「数の定義」）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Body[areka]
    Session[areka-session]
    Input[areka-input]
    Runtime[areka-runtime]
    Interface[areka-interface]
    Lower[placement ghost kanade seriko sylphya talk actor]
    Body --> Session
    Session --> Input
    Input --> Runtime
    Body --> Interface
    Session --> Interface
    Input --> Interface
    Runtime --> Interface
    Interface --> Lower
```

**Architecture Integration**:
- 選んだ形: 型だけのクレートを背骨の下に置く（前例は areka-talk）。上へ伝える道はチャンネルと、World に置く印だけにする。
- 既存の形を保つもの: 席の表 `GhostSeatMap<T>`・受け口 `BootCueSink`・席の消し方の列 `GhostSeatForgetters`・`Input` の取り出しの系。
- 新しい部品の理由: 知らせの送り口の列は、下の層が受け手を知らずに送るために要る。取り出しの段は、刻みの外で送った知らせを、送った手続きの中で取り出すために要る。

口ごとの置き換えは次のとおり。着手の時に、この表を今の `main` で作り直す（2.1）。

| 形 | 口 | 置き換えた後 |
|---|---|---|
| 状態を降ろす（2.2） | `kanade`・`seriko_sink`・`ghost_ref_name`・`set_shell_dir`・`record_last_skin` | 席のゴースト `SeatGhost` を席の表から直接読み書きする |
| | `ghost_folder`・`set_current_balloon` | `GhostSeatCurrent` を直接読み書きする |
| | `ghost_switch_in_flight`・`seat_leaving`・`reload_skin_applied` | `SwitchInFlight`・`SeatClosing`・`ReloadInFlight` を直接読み書きする |
| | `events_withheld` | 交代モードの盤 `SwapBoard` を直接読む |
| 印を読む（2.3） | `update_busy`・`install_busy` | `BusyMarks` |
| | `overwrite_between` | `BootHold` と、知らせ `SwitchBootHeld` |
| | `TooltipPort::ready` | `TooltipAvailability` |
| 知らせを送る（2.4） | `skin_phase_ended` | `Notice::SkinPhaseEnded` |
| | `scope_windows_changed`・`after_char_pointer`・`after_balloon_pointer` | `Notice::SeatWindowsChanged` |
| | `after_runtime_wired`・`bind_seat` | `Notice::RuntimeWired`・`Notice::SeatBound` |
| | `on_switch_end`・`on_steady` | `Notice::SwitchEnded`・`Notice::SeatSteady` |
| | `TooltipPort::show`・`hide`・`progress` | `TooltipOrder`・`TooltipReport` |
| 自分で登録する（2.5） | `menu_poll`・`after_input` | 本体が `register_systems` の後に自分の系を登録する |
| | `cue_sinks`・`open_readme`・`open_settings` | 本体が `ScriptCueSinks` へ受け口の元を登録する |
| | `forget_seat` | 本体が `GhostSeatForgetters` へ登録する |
| 処理を下へ移す（2.6） | `escape` | `quit_app` を areka-runtime へ移し、areka-input が直接呼ぶ |
| | `menu_open` | 入力の門 `hold.rs` を areka-runtime へ移し、直接読む（スレッドごとの値と wintf の呼び出しなので、型だけのクレートには置かない） |
| 順を上で組む（2.7） | `stop_reactor` | 本体が OS のセッションの終了の受け手を持ち、順に呼ぶ |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| ECS | bevy_ecs 0.20.1（今のまま） | 状態と印の置き場、取り出しの段 | bevy の `Message` とオブザーバーは使わない |
| チャンネル | `std::sync::mpsc`・`wintf::ecs::world::WakingSender` | 知らせとツールチップの注文 | 送ると次の刻みを起こす |
| クレート | `areka-interface`（新設・`publish = false`） | 層の間の型 | 外部のクレートは足さない（1.9） |

## File Structure Plan

### Directory Structure

```
crates/areka-interface/
├── Cargo.toml
└── src/
    ├── lib.rs               # 何を置き、何を置かないかの説明と mod の列（再公開なし）
    ├── notice.rs            # Notice・NoticeSubscribers・NoticeDrain・BootKey・tell・subscribe
    ├── marks.rs             # BusyMarks・BootHold
    ├── cue_sinks.rs         # ScriptCueSinkSource・ScriptCueSinks
    ├── tooltip.rs           # TooltipRequest ほか・TooltipOrder・TooltipReport・TooltipAvailability・TooltipLines
    ├── seat_ghost.rs        # SeatGhost と読み書きの関数
    ├── seat_current.rs      # GhostSeatCurrent・CurrentGhost・ConfigInputs・GhostDecision・BalloonDecision・GhostRoute・BalloonRoute
    ├── boot_context.rs      # BootContext・RootsOrigin
    ├── switch_in_flight.rs  # SwitchInFlight・SwitchTarget・PrevGhost・SwitchStage・WelcomeAttempt・SwitchCopy
    ├── seat_closing.rs      # SeatClosing と読み書きのメソッド
    ├── reload_in_flight.rs  # ReloadInFlight・ReloadStage・SkinStep・ReloadOrigin・ReloadTarget・DescriptParts
    ├── skin.rs              # SkinKind・SkinCandidate
    ├── swap_board.rs        # SwapBoard と is_hidden・withholds_events
    ├── swap_board/board.rs  # Board と受理の決まり（今の ghost_swap/board.rs）
    ├── exit.rs              # ExitOrigin・FirstExit・fault_of・write_failure_of
    └── *_tests.rs           # 型の決まりのテスト（board の 6 本を含む）
```

機能 `test-support` は、テストが状態を組む関数（`SeatGhost::for_test`・盤を「隠れて台本を待たせている」状態にする関数）だけを開ける。

### Modified Files

**areka-runtime**
- `src/session_hooks.rs`・`src/session_hooks_test_support.rs` — 消す。
- `src/notice_drain.rs`（新規） — 取り出しを回す系 `drain_notices` と、段の登録。
- `src/app_exit.rs`（新規） — `quit_app`・`close_windows_for_restart`・`WindowsClosed`・窓を消す私有の部品。
- `src/hold.rs`（areka-input から移す） — 入力の門。
- `src/shell_memory.rs`（新規） — `layer_root`。
- `src/last_skin.rs`（新規） — `record_last_shell`・`record_last_balloon`。
- `src/frame/switch.rs`・`scope_add.rs`・`move_complete.rs`・`scale_notice.rs`・`status_report.rs`・`default_pos_query.rs`・`attach.rs`・`window_state.rs`・`raise_on_talk.rs`、`src/balloon_visibility_phase.rs`・`shell_carry.rs`・`shell_carry_dress.rs` — 口の呼び出しを、状態の読み書きと `tell` に替える。
- `src/skin_switch.rs`・`shell_balloon_resolve.rs`・`reload_args.rs` — 降ろした型の定義を消し、`areka_interface` から引く。
- `src/lib.rs` — `register_frame_system` が `drain_notices` も登録する。

**areka-input**
- `src/hooks.rs`・`src/hooks_tests.rs`・`src/tooltip_port.rs`・`src/hold.rs` — 消す（`hold.rs` は移す）。
- `src/lib.rs` — 強制退避が `areka_runtime::app_exit::quit_app` を直接呼ぶ。
- `src/tooltip_turn.rs` — 印を読み、注文を送り、報告を受ける形にする。
- `src/char_watch.rs` — seriko の送り手を `SeatGhost` から読む。
- `src/seat_route.rs` — 知らせの受け手 `drain_input_notices` と、登録の関数 `register_notice_receiver`。

**areka-session**
- `src/hooks.rs`・`src/body_systems.rs` と、そのテスト — 消す。
- `src/app_exit.rs` — 窓への閉鎖要求の受け手だけを残す。`install_input_hooks` を消す。
- `src/ghost_session.rs`・`ghost_session_handle.rs`・`ghost_seats.rs`・`ghost_seats_shutdown.rs`・`ghost_switch_boot.rs`・`ghost_session_runtime.rs`・`seat_closing.rs` — 席のゴーストを席の表へ出し、取り出す所を 1 つの関数にまとめる。
- `src/ghost_swap/` — `board.rs` と盤のテストを移し、`GhostSwap` から盤を外す。
- `src/ghost_switch.rs`・`ghost_switch_notice.rs`・`ghost_switch_between.rs`・`ghost_switch_entry.rs`・`reload.rs`・`shell_balloon_switch.rs`・`ghost_swap/director.rs` — 印を読み、知らせを送る。
- `src/session_end.rs` — 後始末が終わりの記録の取っ手を返す。土台を止める呼び出しを消す。
- `src/runtime_boot.rs` — `ScriptCueSinks` から受け口を作る。
- `src/readme.rs`・`readme/readme_cue.rs` — 説明書と設定の窓の綴りを受け口から外し、綴りの読み分けの関数を公開する。
- `src/session_notices.rs`（新規） — 知らせの受け手 `drain_session_notices` と登録。
- `src/boot_config.rs`・`boot_resolve.rs`・`roots/resolve.rs`・`shell_memory.rs`・`switch_copy.rs` — 降ろした型と移した関数を消す。

**areka**
- `src/main.rs` — `BODY_SYSTEMS` と 6 つの関数を消し、登録の関数 `register_body` を呼ぶ。起動の後に知らせを取り出す。
- `src/body_register.rs`（新規） — `register_body`（各機能の登録の関数を順に呼ぶ）と、席の消し方の登録。知らせの受け手は、各機能のモジュール（`menu/`・`file_drop.rs`・`install/`・`update/`・`seat_cues.rs`）が自分で持つ。
- `src/session_end_body.rs`（新規） — OS のセッションの終了の受け手と、ゴーストの窓へ受け手を差す系。
- `src/seat_cues.rs` — 受け口の元を登録し、受け端を起動の鍵で預かる。説明書と設定の窓の受け端も持つ。
- `src/install/desk.rs`・`install/overwrite.rs`・`update/desk.rs` — 窓口の出入りを 1 つの関数に通し、印を書く。
- `src/reactor/tooltip.rs`・`reactor/desk.rs` — 注文を取り出し、報告を送り、印を書く。
- `src/taskbar_button.rs` — `OnSessionEnd` に本体の受け手を差す。
- `src/menu/mod.rs`・`menu/readme_window.rs`・`settings/mod.rs` — 呼び出し元の変更に合わせる。

**ほか**
- 背骨の 4 本の `Cargo.toml`、`Cargo.lock`、`THIRD-PARTY-NOTICES.md`。
- `crates/crate-survey/limits.toml`、`doc/crate-survey.md`（例の束の名前）。
- `real-run-kit/src/launch.rs`・`real-run-kit/src/bin/real-run-fake-areka.rs` は変えない（出所の名前を保つため）。
- `.kiro/steering/structure.md`・`tech.md`、未完了の spec の文書。

## System Flows

### フレームの中の知らせ

```mermaid
sequenceDiagram
    participant Sender as 送る層の系
    participant Subs as NoticeSubscribers
    participant Runner as drain_notices
    participant Recv as 受け手の系
    Sender->>Subs: tell
    Note over Sender: 受け手を待たずに先へ進む
    Runner->>Recv: NoticeDrain の段を回す
    Recv->>Recv: 自分の受信端から取り出して処理する
    Runner->>Subs: 送った数が増えていれば段をもう 1 回回す
```

- `drain_notices` は `Update` の `frame_system` の後に置く。`Input` と `Update` で送った知らせは、同じ刻みの `UISetup`（窓を作る段）と描画の段より前に処理が終わる（3.3・3.4）。
- 受け手が処理の中で次の知らせを送ることがある。`drain_notices` は、送った数が増えなくなるまで段を回す。8 回で止まらなければ `error!` を残して抜ける。
- 段の中の順は areka-input → areka-session → areka の順にする（`NoticeOrder` の 3 つの組）。

### OS のセッションの終了

```mermaid
sequenceDiagram
    participant Wnd as 窓の手続き
    participant Body as 本体の受け手
    participant Session as session_end
    participant Runner as drain_notices
    participant Reactor as reactor desk
    Wnd->>Body: OnSessionEnd
    Body->>Session: end_session_from 予算
    Session-->>Body: 終わりの記録の取っ手
    Body->>Runner: 知らせを取り出す
    Body->>Reactor: stop 同じ予算
    Body->>Session: 取っ手で終わりを記録する
```

- 予算（出発点と上限 3 秒）は本体の受け手が作り、3 つの呼び出しに同じ値を渡す（5.9）。
- 終わりの記録 `os_session_end_done` の `ms` は、今と同じく土台を止めた後の所要になる。
- 2 通目以降の受け手は、`end_session_from` が取っ手を返さないので、何もせずに戻る。

### ツールチップの番

```mermaid
stateDiagram-v2
    [*] --> Asking: 定義が無く SHIORI へ聞いた
    [*] --> Opening: 定義が在り Show を送った
    Asking --> Opening: 答えが届き Show を送った
    Asking --> [*]: 答えが無い または きっかけ
    Opening --> Shown: 報告 Shown
    Opening --> [*]: 報告 Closed か Failed または きっかけで Hide
    Shown --> [*]: きっかけで Hide または 報告 Closed か Failed
```

- 段は今と同じ 3 つで、変わるのは入口と、進み具合の読み方だけである。
- 入口は印 `TooltipAvailability` を読む。使えないか起動の途中なら、今と同じ理由の語（`unavailable`・`starting`）で記録し、SHIORI へ聞かずに戻る。
- 番号は areka-input が振る。報告は番号つきで届き、番の番号と違う報告は読み捨てる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 型を 1 つのクレートに置く | areka-interface | 全モジュール | — |
| 1.2 | 型と読み書きだけを持つ | areka-interface | 段を回す系は areka-runtime | — |
| 1.3 | 背骨に依存しない | Cargo と limits | `dep_edge` 8 行 | — |
| 1.4 | 依存は型の持ち主だけ | Cargo | Allowed Dependencies | — |
| 1.5 | 再公開しない | limits | `reexports` 0 | — |
| 1.6 | 背骨は直接引く | 背骨の 4 本 | `use areka_interface::…` | — |
| 1.7 | areka-talk は残す | — | 依存するだけ | — |
| 1.8 | 機能の名前を持たない | marks・notice | 理由の語は値 | — |
| 1.9 | 外のクレートを足さない | Cargo | — | — |
| 2.1 | 口を数え直して表にする | 進め方の段 0 | 置き換えの表 | — |
| 2.2 | 状態を降ろす | SeatGhost ほか | 読み書きの関数 | — |
| 2.3 | 印を読む | BusyMarks・BootHold・TooltipAvailability | — | — |
| 2.4 | 知らせに置き換える | Notice | `tell`・`subscribe` | フレームの中の知らせ |
| 2.5 | 自分で登録する | ScriptCueSinks・GhostSeatForgetters・本体の系 | `register_body` | — |
| 2.6 | 処理を下へ移す | areka-runtime の app_exit | `quit_app` | — |
| 2.7 | 順を上で組む | session_end_body | — | OS のセッションの終了 |
| 2.8 | 口が 0 | limits | `hooks` 5 行 | — |
| 2.9 | 別の形へ移さない | 知らせの送り口の列・受け口の元の列 | 関数を値に持たない | — |
| 2.10 | ほかの束も同じ決まり | 段 0 | — | — |
| 2.11 | 当てはまらない口は報告 | 段 0 | — | — |
| 3.1 | 送って先へ進む | notice | `tell` | フレームの中の知らせ |
| 3.2 | 受け手は自分の受信端 | 各層の受け手の系 | `subscribe` | — |
| 3.3 | 同じフレームで終える | notice_drain | `drain_notices` | フレームの中の知らせ |
| 3.4 | 描画の前に窓の差し込み | 受け手の系 | `SeatWindowsChanged` | — |
| 3.5 | フレームの外の知らせ | notice_drain | 外の手続きが `drain_notices` を呼ぶ | OS のセッションの終了 |
| 3.6 | 次の操作は今ある頼み方 | 受け手の系 | 下の層の関数 | — |
| 3.7 | 所有の値だけ | Notice | `Send + 'static` | — |
| 3.8 | 起きた事を表す | Notice | 変種の名前 | — |
| 3.9 | 受け手が無くても続ける | notice | 記録しない | — |
| 3.10 | 登録の関数とテスト | 各層 | `register_*` | — |
| 4.1 | 1 か所だけに置く | SeatGhost ほか | 値を移す | — |
| 4.2 | 生まれて消える時点 | 席を据える・取り出す関数 | — | — |
| 4.3 | 送り手が落ちる時点 | 送り手の落ちる道の表 | `take_session` | — |
| 4.4 | 上でしか使わない値は残す | GhostSession・GhostSwap | — | — |
| 4.5 | 盤を降ろす | SwapBoard | `is_hidden`・`withholds_events` | — |
| 4.6 | 機能が印を書く | 窓口の `with_desk` | `BusyMarks` | — |
| 4.7 | 入口が印を読む | 切替・読み直し・シェルとバルーンの入口 | — | — |
| 4.8 | 印を書く所は 1 か所 | `with_desk` | 窓口のテスト | — |
| 4.9 | 起こすのを待たせる印 | BootHold | `SwitchBootHeld` | — |
| 4.10 | 名前が空のとき | SeatGhost | `ref_name` | — |
| 5.1 | 動きを変えない | 全体 | — | — |
| 5.2 | 同じフレーム | notice_drain | — | フレームの中の知らせ |
| 5.3 | SHIORI のイベント | switch.rs・tooltip_turn.rs | 同期の読み書き | — |
| 5.4 | 記録の出所 | 移した関数 | `target:` | — |
| 5.5 | 据え忘れの記録を消す | 4 つの束 | — | — |
| 5.6 | ツールチップの理由の語 | tooltip_turn・reactor/tooltip | — | ツールチップの番 |
| 5.7 | 本体の処理の回数 | body_notices | — | — |
| 5.8 | 強制退避 | areka-input の lib.rs | `quit_app` | — |
| 5.9 | 終了の上限の時間 | session_end_body | 同じ予算 | OS のセッションの終了 |
| 5.10 | 今あるテスト | Testing Strategy | — | — |
| 5.11 | 消すテスト | Testing Strategy | — | — |
| 5.12 | 警告なしで組める | 段ごとの確かめ | — | — |
| 6.1 | 上を呼ばない | 全体 | — | — |
| 6.2 | 輪を作らない | Cargo | — | — |
| 6.3 | reactor に依存しない | tooltip | limits | — |
| 6.4 | 使わない行を消す | 段 8 | `crate-survey` の `files_prod` | — |
| 6.5 | 使う行は残す | 段 8 | — | — |
| 6.6 | 下のテストは上に依存しない | Testing Strategy | `test-support` | — |
| 6.7 | lock と通知の文書 | 段 8 | `tools/test-all.ps1 -License` | — |
| 7.1 | 前後を測る | 段 0・段 8 | `crate-survey measure` | — |
| 7.2 | 報告の中身 | 段 8 | — | — |
| 7.3 | 増えた分の理由 | 段 8 | — | — |
| 7.4 | 口の上限 0 | limits | `hooks` | — |
| 7.5 | 再公開と依存の上限 0 | limits | `reexports`・`dep_edge` | — |
| 7.6 | 門が 0 件 | 段 8 | `crate-survey gate` | — |
| 8.1 | 一覧を作り直す | 段 0 | 未完了の spec の表 | — |
| 8.2 | 消えた口を直す | 段 8 | — | — |
| 8.3 | 新しい口を当てはめる | 段 8 | — | — |
| 8.4 | 要件が変わるなら報告 | 段 8 | — | — |
| 8.5 | 完了した文書は直さない | 段 8 | — | — |
| 9.1 | コメント | 段 8 | — | — |
| 9.2 | structure.md の節 | 段 8 | — | — |
| 9.3 | やり取りの決まり | 段 8 | — | — |
| 9.4 | クレートの説明 | lib.rs の `//!` | — | — |
| 9.5 | 解けないリンク | 段 8 | `cargo doc` | — |
| 10.1 | 段ごとに組める | Migration Strategy | — | — |
| 10.2 | 1 本の spec、1 つの PR | Migration Strategy | — | — |
| 10.3 | 重なりを数える | 段 0 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| notice | areka-interface | 知らせの型と送り口の列 | 2.4, 3.1–3.9 | wintf (P0) | Event |
| notice_drain | areka-runtime | 取り出しの段を回す | 3.3–3.5, 5.2 | notice (P0) | Batch |
| marks | areka-interface | 忙しさの印と、起こすのを待たせる印 | 2.3, 4.6–4.9, 1.8 | — | State |
| SeatGhost | areka-interface | 席のゴーストについて下の層が使う値 | 2.2, 4.1–4.4, 4.10 | areka-ghost (P0) | State |
| 降ろす状態の型 | areka-interface | 席の決め・予約・止まりかけ・読み直し・起動の文脈 | 2.2, 4.1, 4.2 | — | State |
| SwapBoard | areka-interface | 交代モードの盤 | 4.5 | areka-talk (P0) | State |
| cue_sinks | areka-interface | 台本の指令の受け口の元の列 | 2.5, 2.9 | areka-ghost (P0) | Service |
| tooltip | areka-interface・areka-input・areka | ツールチップの注文と報告 | 2.3, 2.4, 5.6, 6.3 | — | Event, State |
| app_exit | areka-runtime | 終了の統合操作 | 2.6, 5.8 | exit (P0) | Service |
| session_end_body | areka | OS のセッションの終了の順 | 2.7, 5.9 | areka-session (P0) | Service |
| 受け手の系 | 各層 | 知らせを取り出して処理する | 3.2, 3.6, 3.10, 5.7 | notice (P0) | Event |
| 窓口の印 | areka | 忙しさの印を 1 か所で書く | 4.6, 4.8 | marks (P0) | State |

### areka-interface

#### notice

| Field | Detail |
|---|---|
| Intent | 起きた事を表す型と、受け手の送り口の列 |
| Requirements | 2.4, 2.9, 3.1, 3.2, 3.7, 3.8, 3.9 |

**Responsibilities & Constraints**
- 知らせは 1 つの列挙型にまとめる。受け手は自分の受信端を 1 本持ち、自分に要る変種だけを処理する。種類の違う知らせの順が、受け手の中で保たれる。
- 送り口の列は `WakingSender<Notice>` の `Vec` で、関数も自前のトレイトの箱も持たない（2.9）。
- 登録が 0 件のとき、`tell` は何もせず、記録もしない（3.9）。受信端が落ちた送り口は、送れなかった時に列から外す。`tell` は `&World` で呼べるよう、列と送った数は内側で書き換えられる包み（`Mutex`）に入れる。

**Contracts**: Event [x]

##### Event Contract

```rust
/// 起動 1 回の鍵（areka-session が起こすたびに振る・使い回さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BootKey(pub u64);

#[derive(Clone, Debug)]
pub enum Notice {
    /// 席の差し替えの相が終わった。
    SkinPhaseEnded { seat: GhostSeatId, kind: SkinKind, dir: PathBuf },
    /// 席の窓が増減した。
    SeatWindowsChanged { seat: GhostSeatId },
    /// 実行系の結線が済んだ（席はまだ決まっていないことがある）。
    RuntimeWired {
        boot: BootKey,
        kanade: Sender<KanadeMsg>,
        memory: SylphyaPublisher,
        shiori_dir: PathBuf,
    },
    /// 席を据えた（実行系の無い席は `boot` が `None`）。
    SeatBound { seat: GhostSeatId, boot: Option<BootKey> },
    /// 切替が終わった（真は切替先が定常に入った）。
    SwitchEnded { seat: GhostSeatId, reached_target: bool },
    /// 席のゴーストが定常に入った。
    SeatSteady { seat: GhostSeatId },
    /// 切替で前のゴーストを降ろして窓を閉じ、印に従って起こすのを待たせた。
    SwitchBootHeld { seat: GhostSeatId },
}

#[derive(Resource, Default)]
pub struct NoticeSubscribers { /* Vec<WakingSender<Notice>>・送った数 */ }

/// 受け手の無いときは何もしない。
pub fn tell(world: &World, notice: Notice);
/// 受信端を作り、送り口を列へ足す（列が無ければ据える）。
pub fn subscribe(world: &mut World) -> Receiver<Notice>;
/// 今までに送った数（取り出しを回す系が、回し直すかを決めるのに使う）。
pub fn told_count(world: &World) -> u64;

/// 取り出しの段。
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct NoticeDrain;

/// 取り出しの段の中の順（下の層が先）。
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum NoticeOrder { Input, Session, Body }
```

- 送る層と時点:

| 知らせ | 送る所 | 受け手 |
|---|---|---|
| `SkinPhaseEnded` | `areka-runtime/src/frame/switch.rs:100` | areka-session（読み直しの窓口） |
| `SeatWindowsChanged` | `areka-runtime/src/frame/scope_add.rs:215,434,528`、`areka-session/src/ghost_session.rs` の窓を作る閉包 | areka-input・areka-session・areka |
| `RuntimeWired` | `areka-session/src/ghost_session_runtime.rs:43` の位置 | areka |
| `SeatBound` | `areka-session/src/ghost_seats.rs` の `put_session` | areka |
| `SwitchEnded`・`SeatSteady` | `areka-session/src/ghost_switch_notice.rs:159,173,190` | areka |
| `SwitchBootHeld` | `areka-session/src/ghost_switch_boot.rs:95` の位置 | areka |

- 順と届け方: 1 つの受け手の中では送った順に届く。受け手ごとに 1 回ずつ届く。
- 窓を作る閉包は、今は areka-input の差し込みと隠す印の同期を直接呼んでいる。これも知らせに揃え、閉包は `tell` だけを呼ぶ。

**Implementation Notes**
- Integration: `NoticeDrain` と `NoticeOrder` は型だけで、段を作って系を足すのは areka-runtime と各層の登録の関数である（1.2）。
- Risks: `WakingSender` を名指すので wintf に直接依存する。areka-placement がすでに wintf に依存しているので、輪にならない。

#### marks

| Field | Detail |
|---|---|
| Intent | 上の層の事情を下の層へ伝える印 |
| Requirements | 1.8, 2.3, 4.6, 4.7, 4.8, 4.9 |

**Contracts**: State [x]

##### State Management

```rust
/// 切替・読み直し・シェルとバルーンの切替を断ってほしい事情（理由の語の集まり）。
#[derive(Resource, Default)]
pub struct BusyMarks { /* BTreeSet<&'static str> */ }
impl BusyMarks {
    pub fn set(&mut self, word: &'static str, raised: bool);
    pub fn is_raised(&self, word: &'static str) -> bool;
}
/// 資源が無ければ偽。
pub fn is_busy(world: &World, word: &'static str) -> bool;

/// このフォルダへの切替では、降ろした後に起こすのを待たせる（高々 1 件）。
#[derive(Resource, Default)]
pub struct BootHold(pub Option<BootHoldFor>);
pub struct BootHoldFor { pub folder: String, pub seat: Option<GhostSeatId> }
```

- 語は 2 つで、areka-session が定数で持つ（`BUSY_UPDATE = "update"`・`BUSY_INSTALL = "install"`）。入口は今と同じ順で印を読み、今と同じ断りの語（`RefusedReason::Updating` ほか）を自分で付ける（4.7）。聞く順は今のまま保つ: 読み直しは更新 → インストール、シェルとバルーンの切替は更新 → インストール、ゴーストの切替の入口は更新だけ、交代の進行はインストール → 更新。
- `BootHold` を読むのは `ghost_switch_boot.rs` の、降ろして窓を閉じた直後である。切替先のフォルダ名が印と同じ（`same_folder_name`）で、印の席が無いか切り替える席と同じなら、起こす材料を `BetweenHold` に預けて `SwitchBootHeld` を送る。印が無ければ、今と同じにそのまま起こす。

#### SeatGhost

| Field | Detail |
|---|---|
| Intent | 席に居るゴーストについて、下の層が読み書きする値 |
| Requirements | 2.2, 4.1, 4.2, 4.3, 4.4, 4.10 |

**Responsibilities & Constraints**
- 持つ値は 4 つ: 実行系 `GhostRuntime`・kanade の送り手・seriko の送り手・ゴーストの根。`GhostSession` の同じ欄は消し、値を移す（4.1）。
- 席を据える前と、席から取り出した後は、`GhostSession` が値を持つ。席を据えている間だけ、席の表 `GhostSeatMap<SeatGhost>` に在る。
- テストが記憶の書き手を差し替える欄（今の `memory_publisher_for_test`）は、機能 `test-support` の下で一緒に移す。
- seriko のアクターの取っ手・loop ticker・受け口の送出端の束・kanade の知らせの受信端・毎フレームの相の結線は `GhostSession` に残す（4.4）。

**Contracts**: State [x]

##### State Management

```rust
pub struct SeatGhost {
    runtime: Option<GhostRuntime>,
    kanade: Option<Sender<KanadeMsg>>,
    seriko: Option<SerikoSink>,
    ghost_dir: PathBuf,
}
impl SeatGhost {
    pub fn runtime(&self) -> Option<&GhostRuntime>;
    pub fn kanade(&self) -> Option<&Sender<KanadeMsg>>;
    pub fn seriko(&self) -> Option<&SerikoSink>;
    pub fn ghost_dir(&self) -> &Path;
    /// descript の `name`、無ければフォルダ名（`name` が空の文字なら空のまま）。
    pub fn ref_name(&self) -> String;
    pub fn memory_publisher(&self) -> Option<&SylphyaPublisher>;
    pub fn set_shell_dir(&mut self, dir: PathBuf, memory_root: PathBuf) -> bool;
    pub fn set_balloon_dir(&self, dir: &Path) -> bool;
    /// 実行系だけを外し、kanade の送り手も落とす。
    pub fn split_runtime(&mut self) -> Option<GhostRuntime>;
    pub fn attach_runtime(&mut self, runtime: GhostRuntime);
    /// seriko の送り手を落とす（降ろす手順の ①）。
    pub fn drop_seriko(&mut self);
}
pub fn seat_ghost(world: &World, seat: GhostSeatId) -> Option<&SeatGhost>;
pub fn seat_ghost_mut(world: &mut World, seat: GhostSeatId) -> Option<&mut SeatGhost>;
pub fn seat_kanade(world: &World, seat: GhostSeatId) -> Option<&Sender<KanadeMsg>>;
pub fn seat_seriko(world: &World, seat: GhostSeatId) -> Option<&SerikoSink>;
/// 席にゴーストが無ければ空。
pub fn seat_ref_name(world: &World, seat: GhostSeatId) -> String;
```

- 席の表に値が無いとき、読む関数は `None`・偽・空を返す。今の「本体の状態が無い」ときの答えと同じである。
- `ref_name` は今の口と同じ式で求める（`areka-session/src/hooks.rs:59-68`）。席の名前 `GhostSeatNames` は使わない。`name` が空の文字のとき、こちらはフォルダ名を持つためである（4.10）。

**送り手の落ちる道**（4.3）。席の表から値を取り出す所は、areka-session の `take_session(world, seat)` の 1 つにまとめる。この関数は `GhostSeats` と `GhostSeatMap<SeatGhost>` の両方から取り出し、`GhostSession` へ値を戻す。

| 道 | 今の場所 | 今の落ちる時点 | 置き換えた後 |
|---|---|---|---|
| 席を降ろす | `ghost_seats.rs:257` の `unseat` | 呼び手の `detach_for_reap`（seriko）と `SessionRemains` の終わり（kanade） | `take_session` が値を戻すので同じ |
| 席が忘れられた | `ghost_seats.rs:302` の `forget_session` | 続く `shutdown` の中 | 同じ |
| 切替で降ろす | `ghost_switch_boot.rs:327` の `take_down` | 続く `shutdown` の中 | 同じ |
| 終わりに全部取り出す | `ghost_seats_shutdown.rs:63` の `take_seats_for_exit`（本体の `after_run` と `session_end.rs:124`） | `shutdown_all_seats` の中 | 同じ |
| 実行系だけ外す | `ghost_session_handle.rs:87` の `split_runtime`（`ghost_session_runtime.rs:179`） | 外した時に kanade が落ちる。seriko は残る | 席の表の `SeatGhost::split_runtime` が同じ時点で落とす |
| 実行系を付け直す | `ghost_session_handle.rs:94` の `attach_runtime`（`ghost_session_runtime.rs:242`） | 新しい kanade の送り手を写す | `SeatGhost::attach_runtime` |
| 降ろす手順の ① | `ghost_session_handle.rs:245` の `detach_for_reap` | loop ticker・seriko の送り手・束を UI スレッドで落とす。kanade は `SessionRemains` が最後まで持つ | `drop_seriko` を同じ行で呼び、実行系と kanade を `SessionRemains` へ渡す |
| 起動に失敗する | `ghost_session.rs` の `boot_wired`・`boot_ghost` | `GhostSession` を作らないか、席を据える前に落ちる | 値は `GhostSession` の中に在るので同じ |
| テストの取り出し | `ghost_seats_test_support.rs:57,111` | — | `take_session` を使う |

- 席の消し方の列には `SeatGhost` の消し方を足さない。落とす所を増やさないためである。
- 受け口の送出端の束（`CueSinkSources`）と loop ticker が持つ seriko の送り手は、今のまま `GhostSession` に在り、同じ行で落ちる。

#### 降ろす状態の型

| 型 | 今の場所 | 下の層の使い方 |
|---|---|---|
| `GhostSeatCurrent`・`CurrentGhost`・`ConfigInputs` | `areka-session/src/ghost_seats.rs`・`boot_config.rs:15,188` | areka-runtime がフォルダ名を読み（`window_state.rs:222`）、バルーンの決めを書く（`switch.rs:874`） |
| `GhostDecision`・`BalloonDecision`・`GhostRoute`・`BalloonRoute` | `areka-session/src/boot_resolve.rs:40-91` | 上の型が名指す |
| `BootContext`・`RootsOrigin` | `boot_config.rs:173`・`roots/resolve.rs:25` | areka-runtime の `layer_root` が根の並びを読む |
| `SwitchInFlight` と、名指す 5 つの型 | `ghost_switch.rs:94-141`・`switch_copy.rs` | areka-runtime（`switch.rs:395`）と areka-input（`tooltip_turn.rs:109`）が有無を読む |
| `SeatClosing` | `seat_closing.rs:68` | areka-input が「席が終わりに入ったか」を読む |
| `ReloadInFlight`・`ReloadStage`・`SkinStep`・`ReloadOrigin` | `reload.rs:102-131` | areka-runtime が予約の鍵を読み、済んだ印を書く（`switch.rs:806,870`） |
| `ReloadTarget`・`DescriptParts`・`SkinKind`・`SkinCandidate` | `areka-runtime/src/reload_args.rs`・`skin_switch.rs:28`・`shell_balloon_resolve.rs:24` | 上の型が名指す（輪を避ける） |
| `ExitOrigin`・`FirstExit`・`fault_of`・`write_failure_of` | `areka-session/src/app_exit.rs:37-106` | areka-runtime の `quit_app` が書く |

- どの型も、作る所と消す所は今の関数のまま変えない（4.2）。変わるのは型の道だけである。
- `SeatClosing` の欄は非公開のまま保ち、今の関数が行う読み書きをメソッドにする。「席を降ろすか、アプリを終えるか」の判定は areka-session に残す。
- `reload_in_flight.rs` は、今の `skin_is_reload` と `skin_applied`（`reload.rs:762,769`）を、型の値を読み書きする関数として持つ。
- `BootContext` は要件の表に無い。`layer_root`（`areka-session/src/shell_memory.rs:14`）が根の並びを読むので、降ろす型に加える。

#### SwapBoard

| Field | Detail |
|---|---|
| Intent | 交代モードの盤と、盤から読む 2 つの答え |
| Requirements | 4.5, 4.4 |

- `Board` と、盤が名指す型（`GateKey`・`Mode`・`Turn`・`Held` ほか）を `swap_board/board.rs` へ移す。受理の決まりのメソッドは型と一緒に動く。
- 資源は `SwapBoard(pub Arc<Mutex<Board>>)` とする。areka-session の `GhostSwap` は盤の欄を消し、時計 `TalkClock` と預かりの鍵だけを持つ。`TalkClock` は下の層が読まないので、areka-runtime に残す（4.4）。
- 配送のスレッドは、今と同じく `Arc` の複製を通して盤を書き換える（`ghost_swap/gate.rs`）。

```rust
#[derive(Resource, Default)]
pub struct SwapBoard(pub Arc<Mutex<Board>>);
/// 窓を隠している席か（門の無い席は偽）。
pub fn is_hidden(world: &World, seat: GhostSeatId) -> bool;
/// イベントを止めている席か（隠れていて、台本が順番を待っている）。
pub fn withholds_events(world: &World, seat: GhostSeatId) -> bool;
```

- 盤のテスト 6 本（`board_*_tests.rs` と `board_test_support.rs`）は型と一緒に移す。盤は記録を出さないので、出所は変わらない。

#### cue_sinks

| Field | Detail |
|---|---|
| Intent | 上の層の機能が、台本の指令の受け口を自分で足す列 |
| Requirements | 2.5, 2.9 |

**Contracts**: Service [x]

```rust
/// 起動 1 回ぶんの受け口を作る元。
pub trait ScriptCueSinkSource: Send + Sync {
    fn sinks_for(&self, boot: BootKey) -> Vec<Box<dyn BootCueSink>>;
}
#[derive(Resource, Default)]
pub struct ScriptCueSinks { /* Vec<Box<dyn ScriptCueSinkSource>> */ }
impl ScriptCueSinks {
    pub fn register(&mut self, source: Box<dyn ScriptCueSinkSource>);
    pub fn sinks_for(&self, boot: BootKey) -> Vec<Box<dyn BootCueSink>>;
}
```

- 登録が 0 件でも、areka-session は自分の受け口だけで起こせる（2.9 の、除く条件）。
- areka-session の `runtime_sinks` は、自分の 15 本の後ろに登録された受け口を並べる。今は 9・10 番目に在る。後ろへ動かしてよい。どの受け口も名前と第 1 引数で自分宛だけを拾い、文字の合図に頼らないためである（`runtime_boot.rs:66-67`）。
- 元は World を受けない。本体の元は、作った受け端を起動の鍵と一緒に自分のチャンネルへ送り、本体の受け手が `SeatBound` の鍵と照らして席の表へ移す。今は預かりが 1 件だけなので、2 つの席が同じフレームで起きると後の起動が前の受け端を上書きする。鍵で照らすと、据えるのが後になっても取り違えない。

#### tooltip

| Field | Detail |
|---|---|
| Intent | ツールチップの注文・報告・使えるかの印 |
| Requirements | 2.3, 2.4, 5.3, 5.6, 6.3 |

**Contracts**: Event [x] / State [x]

```rust
pub struct TooltipRect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
pub struct TooltipRequest { pub text: String, pub at: (i32, i32), pub avoid: TooltipRect }
pub struct TooltipId(pub u64);
pub enum TooltipProgress { Opening, Shown, Closed, Failed(String) }

/// areka-input → 土台を持つ層。
pub enum TooltipOrder {
    Show { id: TooltipId, request: TooltipRequest },
    Hide { id: TooltipId },
    /// 出す機会が来たが、印が「使えない」だった。
    Declined,
}
/// 土台を持つ層 → areka-input。
pub struct TooltipReport { pub id: TooltipId, pub progress: TooltipProgress }

/// 土台が今使えるか（資源が無ければ「使えない」）。
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub enum TooltipAvailability { Ready, Starting, Unavailable(String) }

/// 2 本の線の端（注文の受信端は土台を持つ層、報告の受信端は areka-input が持つ）。
#[derive(Resource)]
pub struct TooltipLines { pub orders: Sender<TooltipOrder>, pub reports: Sender<TooltipReport> }
```

- **使えるかは印で読む。** 今は出す機会のたびに口 `ready` を呼び、使えなければ SHIORI へ `tooltip` を聞かない（`tooltip_turn.rs:129-136`）。使えるかをメッセージで聞くと、答えが届く前に SHIORI へ聞くことになり、SHIORI から見た動きが変わる（5.3）。そこで本体が、土台の状態が変わった時に印を書く。書く所は、土台を据えた所・土台を汲む系（`reactor/desk.rs` の `pump`）の末尾・土台を止めた所の 3 つで、1 つの関数にまとめる。据えた所で書かないと、最初の刻みの理由の語が `starting` でなく `unavailable` になる（`areka/src/reactor/tooltip.rs:63`）。
- **記録。** `shell_tooltip_opportunity` の `reason`（`unavailable`・`starting`）は、今と同じく areka-input が出す機会の時に出す。本体の `tooltip_unavailable`（理由ごとに 1 回）は、`Declined` を取り出した時に出す。時点は出す機会の時から、同じ刻みの注文の取り出しへ動く（5.6）。
- **出す・消す。** areka-input が番号を振り、`Show` を送って `Opening` の段へ進む。本体は `Input` の、土台を汲む系の後で注文を取り出す。土台が使えなければ `Failed` を報告する。進み具合が変わると報告を送り、次の刻みを起こす（今の `wake_on_change` と同じ時点）。
- **線の作り方。** areka-input の登録の関数が 2 本の線を作り、`TooltipLines` を据え、注文の受信端を `NonSend` の資源 `TooltipOrdersRx` に置く。本体は自分の登録でそれを取り出す。印の資源が無いとき、areka-input は `Declined` も `Show` も送らない。本体が居ない World で、読まれない注文は溜まらない。

**Implementation Notes**
- Integration: `tooltip_turn.rs` の `TooltipTurn` から `port` の欄を消す。`show`・`hide` は送るだけになり、`progress` は「番号ごとに最後に届いた報告」を読む。届いていなければ `Opening` とする。
- Risks: 印は、土台を汲んだ直後の状態である。土台の状態は、帳簿が出来事を受けた時だけ変わる（`areka-reactor/src/ledger.rs:43-68`）。出来事を受けるのは汲む系なので、印は今の口と同じ値を答える。

### areka-runtime

#### notice_drain

| Field | Detail |
|---|---|
| Intent | 取り出しの段を作り、回す |
| Requirements | 3.3, 3.4, 3.5, 5.2 |

**Contracts**: Batch [x]

```rust
/// 取り出しの段を、送った数が増えなくなるまで回す。
pub fn drain_notices(world: &mut World);
/// 段を単一スレッドの実行で作り、`drain_notices` を `Update` の `frame_system` の後へ足す。
pub(crate) fn register(world: &mut World);
```

- Trigger: 毎フレームの `Update`（`frame_system` の後）と、刻みの外で World を触る手続きの末尾。
- 刻みの外で呼ぶ所は次のとおり（3.5）。どれも、送った知らせを戻る前に取り出すために呼ぶ。

| 手続き | 場所 |
|---|---|
| 最初のゴーストと、復元・追加のゴーストを起こす | `areka/src/main.rs` の `boot_first_ghost`・`boot_restored`・`boot_extras` の後 |
| OS のセッションの終了 | `areka/src/session_end_body.rs` |
| ゴーストの窓とタスクバーの窓への閉鎖要求 | `areka-session/src/app_exit.rs` の `on_ghost_os_close`・`on_taskbar_close` の末尾 |
| 投げ込みと、キーの近道 | 本体の `OnFilesDropped`・`OnKeyDown` の受け手の末尾 |

- Idempotency: 取り出す知らせが無ければ、段を 1 回回して終わる。段が走っている最中に呼ばれることは無い（窓の手続きの関数は、World を借りられる時だけ呼ばれる）。
- 知らせを送る系は、`Update` の `drain_notices` より前に置く。今の送り手は `Input` と、`Update` の `ghost_quit_system`・`frame_system` だけである。
- 取り出しを忘れた道が在っても、送り口が次の刻みを起こすので、知らせは次の刻みで処理される。

#### app_exit

| Field | Detail |
|---|---|
| Intent | 全窓を閉じて終了を指示する操作と、起こし直しのために窓を閉じる操作 |
| Requirements | 2.6, 5.4, 5.8 |

- `quit_app`・`close_windows_for_restart`・`WindowsClosed`・窓を消す 3 つの私有の関数を、`areka-session/src/app_exit.rs` から移す。使う物は areka-placement・areka-runtime・wintf に在る（`app_exit.rs:112-147,216-296`）。私有の部品を単独で呼べない形は、同じモジュールに置くので保たれる。
- 記録は `target: "areka_session::app_exit"` を付けて、今の出所を保つ。実機の走りの道具がこの名前を使っている（`real-run-kit/src/launch.rs:389`）。
- 強制退避は、areka-input の `lib.rs:597` が `quit_app(world, ExitOrigin::Escape)` を直接呼ぶ。押した処理の中で全部の窓が閉じ、終わりが指示される（5.8）。

#### 下へ移すほかの処理

| 処理 | 移す先 | 記録の出所の保ち方 |
|---|---|---|
| `hold.rs` の全部 | `areka-runtime/src/hold.rs` | 記録を出さない |
| `layer_root` | `areka-runtime/src/shell_memory.rs` | `target: "areka_session::shell_memory"`（`shared_shell_in_use`） |
| `record_last_shell`・`record_last_balloon` | `areka-runtime/src/last_skin.rs` | `target: "areka_session::boot_resolve"`（`get_log` の種別 `status` を保つ） |
| `set_current_balloon` の中身 | `areka-runtime/src/frame/switch.rs` | 記録を出さない |

- 出所の名前は、移した先のモジュールに定数で 1 回書き、マクロの `target:` に渡す（5.4）。
- `finish_shell` と `finish_balloon` は、今と同じ順で同期に書く: シェルの層の付け替え → 読み直しかの判定 → 記憶の投函 → `OnShellChanged`。層の付け替えと記憶の投函を知らせにすると、イベントの送信より後になり、SHIORI がイベントの処理の中で古い値を読みうる。そのため知らせにしない（5.3）。
- 今の警告（`skin_shell_dir_not_set`・`skin_current_balloon_not_set`・`skin_memory_not_recorded`）は、同じ条件で同じ所に残る。

### areka-session

#### 受け手の系と、起こすのを待たせる流れ

| Field | Detail |
|---|---|
| Intent | 自分宛の知らせを処理し、印を読んで断る・待たせる |
| Requirements | 3.2, 3.6, 3.10, 4.7, 4.9 |

- `drain_session_notices` が処理する知らせは 2 つ: `SkinPhaseEnded` → `reload::skin_phase_ended`、`SeatWindowsChanged` → `ghost_swap::windows::sync_seat`。
- `register_systems(world)` は引数を取らない。順に、状態の据え付け → 系の登録 → 受け手の登録（areka-input のものを含む）を行う。
- `end_session_from(world, budget) -> Option<SessionEndDone>` とする。`SessionEndDone` は `#[must_use]` で、`done(self)` が `os_session_end_done` を今の文と欄で記録する。`on_os_session_end` と `end_session_within` は消し、テストは `end_session_from` と `done` を使う。
- `attach_os_close_request` は `OnCloseRequest` だけを差す。

### areka

#### 受け手の系と登録

| Field | Detail |
|---|---|
| Intent | 本体の機能が、自分の系・受け口・席の消し方・知らせの受け手を登録する |
| Requirements | 2.5, 3.2, 3.10, 5.7 |

- `register_body(world)` を `register_systems(world)` の直後に呼ぶ。中身は、今の `menu::register_menu_poll`・`register_body_after_input` の 7 つの登録・席の消し方 2 つ（`menu::forget_seat_menu`・`seat_cues::forget`）・受け口の元・知らせの受け手・ゴーストの窓へ `OnSessionEnd` を差す系である。
- 本体の系の順は、今と同じ名前（`dispatch_pointer_events`・`ReactorPumped`）で決まっている（`areka/src/menu/mod.rs:382-404`）。登録の時点が動いても、名前で決めた順は変わらない。名前で決めていない系どうしの順は変わりうる（5.2）。
- 本体の受け手は機能ごとに分ける（3.10）。メニュー・投げ込み・近道・インストール・更新・台本の受け端の預かりが、それぞれ自分の受信端と取り出しの系を持ち、自分の登録の関数の中で `subscribe` する。`register_body` は各機能の登録の関数を順に呼ぶだけにする。下の表は、知らせごとに、受ける機能と処理を並べたものである。

| 知らせ | 処理（今の関数） | 回数 |
|---|---|---|
| `SeatWindowsChanged` | `menu::attach_release_handlers`・`file_drop::attach_file_drop_receivers`・`menu::shortcut::attach_shortcut_receivers` | 窓の増減 1 回につき 1 回 |
| `RuntimeWired` | `menu::wire_menu`・枠の登記 11 本・`install::names::reseed` | 結線 1 回につき 1 回 |
| `SeatBound` | `menu::bind_pending_menu`・受け端を席の表へ移す | 席を据えるたびに 1 回 |
| `SwitchEnded` | `update::desk::on_switch_end` | 今と同じ |
| `SeatSteady` | `install::desk::on_steady` → `update::desk::on_steady` | 今と同じ |
| `SwitchBootHeld` | `install::overwrite::run_between` | 待たせた切替 1 回につき 1 回 |

- `install::names::reseed` は `&GhostRuntime` の代わりに、知らせの `memory` と `shiori_dir` を受ける。
- 説明書と設定の窓は、本体の受け口が台本の綴りを受ける。綴りの読み分けは areka-session の関数（今の `ReadmeCueSink` の中身）を公開して使い、引数つきの綴りの警告は今の出所（`areka_session::readme`）を `target:` で保つ。本体は `Input` の系で受け端を汲み、`menu::readme_window::show_readme`・`settings::open_from_script` を呼ぶ。
- `run_between` は、印を取り下げ、「降ろした」を背景のスレッドへ返す。返せないとき（段が合わない・起動の文脈が無い）は、`resume_between` を呼んで続きを起こす。今は待たせずに起こす所で、同じフレームの後ろで起こすことになる。

#### 窓口の印

| Field | Detail |
|---|---|
| Intent | 忙しさの印と、起こすのを待たせる印を、機能ごとに 1 か所で書く |
| Requirements | 4.6, 4.8, 4.9 |

```rust
// install/desk.rs と update/desk.rs のそれぞれに置く。
/// 窓口を借りて `f` を走らせ、戻る前に印を今の値に合わせる。窓口が無ければ `None`。
pub(crate) fn with_desk<R>(world: &mut World, f: impl FnOnce(&mut Desk) -> R) -> Option<R>;
```

- 窓口を書き換える所は、全部 `with_desk` を通す。`world.non_send_mut::<InstallDesk>()` を直接書く所を残さない。印は `with_desk` の末尾の 1 か所で書く。
- 忙しいかの式は今のまま窓口の中に残す（インストールは `busy`・待ちの列・預かりのどれかが在る。更新は段が `Idle` でないか、`after_switch` が在る）。
- インストールの窓口は、同じ所で `BootHold` も書く。預かりの段が「切替を頼んだ」（`Stage::Requested`）の間だけ、宛先のフォルダと頼んだ席を置く。
- 窓口のテストは、窓口の操作を 1 つ進めるたびに「印 == 忙しいかの式」を確かめる（4.8）。
- 窓口を据える所と、終了で外す所も `with_desk` と同じ関数で印を合わせる。

#### session_end_body

| Field | Detail |
|---|---|
| Intent | OS のセッションの終了の順を組む |
| Requirements | 2.7, 5.9 |

```rust
/// wintf の `OnSessionEnd` に差す関数。
pub(crate) fn on_os_session_end(world: &mut World, _entity: Entity);
/// HWND が付いたゴーストの窓へ `on_os_session_end` を差す系（`FrameFinalize`）。
fn attach_session_end(/* Added<WindowHandle> のゴーストの窓 */);
```

- 順は System Flows の図のとおり。タスクバーの窓（`taskbar_button.rs:150`）と、ゴーストの窓の両方に同じ関数を差す。今は areka-session がゴーストの窓へ自分の関数を差している（`app_exit.rs:383`）。どの窓が最初に受けても同じ順になるよう、差す所を本体へ移す。

## Data Models

新しく保存するデータは無い。World に置く値の置き場は次のとおり。

| 値 | 種類 | 書く層 | 読む層 |
|---|---|---|---|
| `GhostSeatMap<SeatGhost>` | NonSend | areka-session、areka-runtime（シェルとバルーンの付け替え） | 4 層 |
| `GhostSeatCurrent` | Component | areka-session、areka-runtime（バルーンの決め） | 4 層 |
| `BootContext` | Resource | areka、areka-session | 4 層 |
| `GhostSeatMap<SwitchInFlight>`・`GhostSeatMap<ReloadInFlight>` | NonSend | areka-session、areka-runtime（済んだ印） | 4 層 |
| `SeatClosing` | Resource | areka-session | areka-input ほか |
| `SwapBoard` | Resource | areka-session と配送のスレッド | areka-runtime ほか |
| `NoticeSubscribers`・`ScriptCueSinks` | Resource | 受け手の登録 | 送る層 |
| `BusyMarks`・`BootHold`・`TooltipAvailability` | Resource | areka | areka-session・areka-input |
| `TooltipLines` | Resource | areka-input | areka |
| `FirstExit` | Resource | areka-runtime | areka |

## Error Handling

- 受け手の無い知らせは、誤りにしない（3.9）。
- 取り出しの段が 8 回回っても知らせが止まらないときは、`error!(event = "notice_drain_not_settled")` を残して抜ける。残った知らせは次の刻みで処理される。
- 状態や印が World に無いとき、読む関数は「無い」ときの答え（`None`・偽・空・使えない）を返し、記録しない。据え忘れの記録 3 種は消す（5.5）。`tooltip_port_missing` は文書コメントだけに在り、記録としては出ていないので、コメントを消す。設定の窓を開く口の既定の記録 `settings_open_skipped`（`areka-session/src/body_systems.rs:43-51`）も、何もしない束と一緒に消える。本番では出ない記録である。
- 移した関数の失敗の記録（`app_exit_unwired` ほか）は、文・名前・出所を変えない。

## Testing Strategy

### 何もしない束を使うテストの書き直し

`NO_BODY` を名指すのは 37 ファイル 89 か所である（定義と `use` を含む）。使い方ごとに次のように直す。

| 今の書き方 | 件数 | 直し方 |
|---|---|---|
| `seriko_sink` を差し替える | 7 | `SeatGhost::for_test` に seriko の送り手を持たせて席の表へ置く |
| `kanade` を差し替える | 4 | 同じく kanade の送り手を持たせる |
| `events_withheld` を真にする | 2 | 盤を「隠れて台本を待たせている」状態にして `SwapBoard` を置く |
| `ghost_switch_in_flight`・`seat_leaving` を真にする | 2 | `SwitchInFlight`・`SeatClosing` を置く |
| `scope_windows_changed`・`after_balloon_pointer` で呼ばれたことを記録する | 2 | `subscribe` で受信端を取り、届いた知らせを確かめる |
| `update_busy`・`install_busy` を真にする | 6 | `BusyMarks` に語を立てる |
| `overwrite_between` で待たせる（`HOLDING`） | 4 | `BootHold` を置く |
| `stop_reactor` の順を記録する | 1 | 本体の `session_end_body` のテストへ移し、順を確かめる |
| `open_readme`・`open_settings` を記録する | 2 | 本体の受け口のテストへ移す |
| 束をそのまま渡す・据える | 23 | 引数と据え付けを消す |
| 束の 1 口を直接呼ぶ | 5 | 降ろした関数を呼ぶ形にする |

- 束を据えずに World を組んでいるテストは、直さなくてよい。降ろした関数は、状態が無いときに今の `NO_BODY` と同じ答えを返す。
- `areka-runtime/src/session_hooks_test_support.rs` の 4 つの支え（`seated_sink`・`seat_sink`・`SeatedSeriko`・`SerikoWorld`）は、`SeatGhost` を席の表へ置く形に書き直し、`areka-runtime` のテストの支えに残す。
- areka-runtime と areka-input のテストは、areka-session に依存せずに状態を組める（6.6）。本体の `runtime_tests/` の 12 ファイルが呼ぶ `areka_session::hooks::install` は消える。

### 消すテスト

実装の記録に、名前と理由を残す（5.11）。

| テスト | 場所 | 理由 |
|---|---|---|
| `escape_without_hooks_logs_and_still_requests_exit` | `areka-input/src/hooks_tests.rs:7` | 据え忘れの動き |
| `register_systems_installs_the_escape_hook` の、束が在ることの確かめ | `areka-session/src/app_exit_escape_tests.rs:157` | 束が在ることだけ（強制退避で窓が閉じる確かめは残す） |
| `register_systems_installs_body_systems`・`missing_body_systems_logs_and_answers_idle` | `areka/src/session_tests/body_systems_tests.rs:27,38` | 束が在ること・据え忘れの動き |
| `no_body_open_settings_only_records_a_debug_line`・`no_body_open_readme_hands_the_file_to_the_opener` | `areka-session/src/readme_tests.rs:397,412` | 何もしない束の中身 |
| `menu_poll_and_after_input_sit_in_the_registration_order`・`window_slots_sit_between_the_input_attachments` | `areka-session/src/body_systems_tests.rs:214,244` | 口を呼ぶ順（口の組み立て方） |
| `boots_twice_in_one_process_without_double_registration` の、束が在ることの確かめ | `areka/src/session_tests/ghost_session_restart_tests.rs:471-475` | 束が在ることだけ |
| `menu_open_hook_…`・`the_seat_leaving_hook_…` の、`NO_BODY` の答えの確かめ | `hooks_seat_tests.rs:54`・`seat_closing_tests.rs:281` | 何もしない束の中身 |

### 形を直すテスト（期待する値は変えない）

- `busy_slots_are_asked_update_first`（`body_systems_tests.rs:104`）: 印を立てて、断りの語の優先（更新 → インストール）を確かめる。口を呼んだ順の記録はやめる。
- `registration_registers_one_seat_forgetter_per_seat_store`（同 `:194`）: areka-session だけの数（12）を確かめる。本体の 2 つは本体のテストで確かめる。
- `body_slots_follow_the_boot_and_switch_order`（同 `:289`）: 起動と切替で届く知らせの列（`RuntimeWired`・`SeatBound`・`SeatSteady`・`SwitchEnded`・`SeatWindowsChanged`）と回数を確かめる。
- `hooks_scope_windows_tests.rs` の 3 本: 知らせを送って取り出しを回し、今と同じ結果（受け手が付く・入力の覚えが消える・重ねても害が無い）を確かめる。
- `session_end_deadline_body_tests.rs`: 字面で探す関数の名前を、新しい名前に替える。
- `log_history_tests.rs:752,776`: 型のモジュールの道から出所を求めている 2 行を、出所の文字列に替える。
- `an_unusable_or_starting_foundation_neither_asks_nor_shows_later`（`tooltip_turn_state_tests.rs:300`）: 口の代わりに印を置く。期待する記録は変えない。

### 新しく足すテスト

- **areka-interface**: 受け手が 0 件の `tell` は何も起こさない。2 件の受け手に同じ順で届く。落ちた受信端は列から外れる。`ref_name` の 3 つの場合（名前が在る・無い・空の文字）。`BusyMarks` の立て下ろし。
- **areka-runtime**: `drain_notices` は、受け手が処理の中で送った知らせも同じ呼び出しの中で届ける。8 回で止める。`register_frame_system` の後、`Update` に `drain_notices` が `frame_system` の後で在る。
- **登録が受け手を据えること**（3.10）: areka-input・areka-session・本体の各機能のテストが、登録の関数を呼んだ World で `tell` → `drain_notices` を行い、自分の処理が 1 回走ったことを確かめる。
- **送り手の落ちる時点**（4.3）: 表の 9 つの道ごとに、道を通した後で seriko の送り手の受信端が切れていること（`try_recv` が `Disconnected`）を確かめる。実行系だけを外す道は、kanade が落ちて seriko が残ることを確かめる。
- **本体**: OS のセッションの終了の受け手が、後始末 → 知らせの取り出し → 土台の停止 → 終わりの記録の順で、同じ予算で呼ぶ。`SwitchBootHeld` を受けて返せないときに `resume_between` を呼ぶ。2 つの席を同じフレームで起こしても、受け端が正しい席に付く。
- **ツールチップ**: 印が `Starting`・`Unavailable` のとき、SHIORI へ聞かず、今と同じ理由の語で記録する。報告 `Failed` で `shell_tooltip_show_failed` を出す。番号の違う報告を読み捨てる。

### 確かめ

- 段ごとに、触ったクレートのテストと、根のワークスペースの `cargo check --workspace --all-targets`（`test-support` を付けた形も）を通す（5.12・10.1）。
- 全体テストは、`/kiro-complete` の 1 回で行う。

## Migration Strategy

どの段の終わりでも、ワークスペースが組め、触ったクレートのテストが通る（10.1）。段 4〜7 は、束ごとに独立している。1 本の spec、1 つの PR で着地する（10.2）。

```mermaid
graph LR
    S0[段0 測りと表] --> S1[段1 クレートと型の引っ越し]
    S1 --> S2[段2 知らせの仕組み]
    S2 --> S3[段3 席のゴーストと盤]
    S3 --> S4[段4 SessionHooks を消す]
    S4 --> S5[段5 InputHooks を消す]
    S5 --> S6[段6 BodySystems を消す]
    S6 --> S7[段7 TooltipPort を消す]
    S7 --> S8[段8 片付けと文書]
```

| 段 | すること | 終わりの状態 |
|---|---|---|
| 0 | `crate-survey measure --out` で前の値を取る。対象の口を数え直し、置き換えの表を作る（2.1・2.10・2.11）。未完了の spec の一覧を作り直す（8.1）。走っているほかの spec との重なりを数える（10.3） | 文書だけ |
| 1 | `areka-interface` を作り、データだけの型（席の決め・起動の文脈・予約・止まりかけ・読み直し・シェルとバルーンの型・終了の出所）を移す。`limits.toml` に `areka-interface` の行を足す | 型の道だけが変わる。束は残る |
| 2 | `notice`・`notice_drain`・`marks`・`cue_sinks` を足す。使う所はまだ無い | 新しいテストだけが増える |
| 3 | `SeatGhost` を席の表へ出し、`take_session` にまとめる。盤を移す。`hold.rs`・`quit_app` ほかを areka-runtime へ移す。束の中身は、降ろした関数を呼ぶだけになる | 束は残るが、中身は 1 行ずつ |
| 4 | areka-runtime と areka-input の呼び出しを直接の読み書きと `tell` に替え、`SessionHooks` と `NO_BODY` を消す | `SessionHooks` が 0 |
| 5 | 強制退避を直接の呼び出しに替え、`InputHooks` を消す | `InputHooks` が 0 |
| 6 | 本体の登録・受け手・印・OS のセッションの終了の順を入れ、`BodySystems` を消す | `BodySystems` が 0 |
| 7 | ツールチップを印と注文と報告に替え、`TooltipPort` を消す | 口が 0 |
| 8 | コメント（9.1）・`Cargo.toml`（6.4・6.5）・`Cargo.lock` と `THIRD-PARTY-NOTICES.md`（6.7・`tools/test-all.ps1 -License`）・`limits.toml`・steering・未完了の spec の文書を直す。`crate-survey measure --baseline` と `gate` を回して報告する（7.1〜7.3・7.6）。`cargo doc` の解けないリンクを前と比べる（9.5） | 着地できる |

### 許す値の表に足す行

| metric | 鍵 | max |
|---|---|---|
| `hooks` | `crate` = areka・areka-session・areka-input・areka-runtime・areka-interface（5 行） | 0 |
| `reexports` | `crate = "areka-interface"`・`class = "all"` | 0 |
| `dep_edge` | `crate = "areka-interface"` から areka・areka-session・areka-input・areka-runtime へ、`kind` は `normal` と `dev`（8 行） | 0 |
| `dep_edge` | areka-input → areka-reactor、areka-session → areka-reactor、`kind` は `normal` と `dev`（4 行） | 0 |

`doc/crate-survey.md` の例の束の名前（`SessionHooks`）は、例として読める別の名前に替える。

### steering の直し

- `structure.md`: `areka-interface` の節を足す（置く物: 層の間の状態・印・知らせ・受け口の列の型と、その値を読み書きする関数。置かない物: 系の登録・ファイルの読み書き・窓の操作・スレッドの起動・ほかのクレートの型の再公開）。`:303`・`:305`・`:318`・`:347`・`:354`・`:364`・`:503` の、束と口の説明を着地した形に直す。背骨の 4 本の依存の一覧（`:326`・`:346`・`:357`・`:367`）に `areka-interface` を足す。
- `structure.md` の「Code Organization Principles」に、層の間のやり取りの決まりを 1 か所で書く（9.3）: 下の層が上の層の値を使うときは、型を `areka-interface` に置く。上の層へ伝えるときは、知らせか印を使う。上の層を呼び返す口は足さない。刻みの外で知らせを送りうる手続きは、戻る前に `drain_notices` を呼ぶ。
- `tech.md:85` の、dola を引くクレートの一覧に `areka-interface` を足す。

### 未完了の spec の文書

段 0 で作り直す。今の検索では 19 本が当たる（brief の「10 本」より多い）。

| spec | 直す所 | 当てはめ |
|---|---|---|
| `balloon-delete` | `BodySystems::balloon_being_deleted` | 印（消している最中のバルーンのフォルダ） |
| `network-update-canon-order` | `on_update_reload_end`・`on_boot_talk_ended`・`update_refuses_switch`・`update_yield`、`on_switch_end` の削除 | 知らせ 2 つ・印 1 つ。`update_yield` は答えをその場で使うので、当てはめを段 8 で決め、要件が変わるなら開発者へ報告する（8.4） |
| `surface-restore-event` | `SessionHooks::seat_hidden`・`BodySystems::leave_reachable` | 状態（`SwapBoard` の `is_hidden`）・印 |
| `dressup-state-save` | `SessionHooks::boot_dress` | 状態を降ろす（当てはまらなければ 8.4） |
| `shell-companion-balloon` | `record_last_skin` の引数の変更 | areka-runtime の `last_skin.rs` の関数の変更 |
| `tasktray-balloon`・`tasktray-ghost-icon` | `cue_sinks` の長さ | `ScriptCueSinks` への登録 |
| `timer-raise-directives` | 席の消し方の数「13 から 14」 | 着地の後の数から 1 増やす |
| `file-watch-directives` | `GhostSeatForgetters` への登録・`overwrite_between` | 登録はそのまま。口の名前を直す |
| `balloon-link-hover` | `TooltipPort` の 4 口 | 印・注文・報告 |
| `currentghost-property-others`・`master-folder-resolve`・`property-catalog-lists` | `hooks.rs` の `set_shell_dir`・`set_current_balloon`・`reload_skin_applied` の中の処理 | areka-runtime の `frame/switch.rs` と `shell_memory.rs` |
| `double-boot-guard`・`dressup-change-events`・`overlap-offscreen-events`・`check-script-arg-checks`・`makoto-dll-host` | 束と口の名前 | 降ろした関数と知らせの名前 |
| `crate-tangle-src-folders` | `research.md` のファイルの数 | 消えたファイルを外す |

完了した spec の文書と `roadmap-history.md` は直さない（8.5）。

## Open Questions / Risks

設計の話し合いで決める。各項は、この設計が置いた仮の決めである。

1. **実行系 `GhostRuntime` を席の表へ出すか（4.4 の読み方）。** 仮の決め: 出す。`set_shell_dir` はシェルの層の付け替えを `OnShellChanged` より前に行う必要があり（`areka-ghost/src/runtime.rs:264-279`・`areka-runtime/src/frame/switch.rs:796-812`）、知らせにすると順が変わる。4.4 の「実行系の取っ手」が `GhostRuntime` そのものを指すなら、この口は 2.2〜2.7 のどれにも当てはまらず、2.11 の報告になる。
2. **`ReloadInFlight` を型ごと降ろすか、予約の鍵と済んだ印だけを降ろすか。** 仮の決め: 型ごと降ろす。鍵だけを別の値にすると、読み直しの印と消す時点を 2 か所でそろえることになる。
3. **`BootContext` を降ろすこと。** 仮の決め: 降ろす。要件の表には無い。`layer_root` が根の並びを読むためである。
4. **説明書と設定の窓を、受け口にするか知らせにするか。** 仮の決め: 本体の受け口。areka-session だけで動かしたときに説明書を OS の関連付けで開く動き（今の何もしない束の中身）は無くなる。
5. **ツールチップの印の新しさ。** 仮の決め: 土台を汲んだ直後に書く。`Foundation::state` が汲む系の外で変わるなら、今より 1 刻み遅い値を読む。
6. **起こすのを待たせる条件。** 今の `run_between` は、頼んだ席の予約の切替先で決める（`areka/src/install/overwrite.rs:155-176`）。仮の決め: 切り替える席の切替先と印のフォルダで決める。2 つの席が同時に切り替わるときに答えが変わりうる。
7. **取り出しを回し直す上限 8 回。** 根拠は、今の知らせの連なりが最長 2 段（待たせた切替を続けて起こす → 席を据える）であること。
8. **登録された受け口の並び。** 仮の決め: areka-session の受け口の後ろ。インストールと更新の受け口は 9・10 番目から後ろへ動く。
9. **刻みの外で知らせを送る手続きの一覧。** 表の 4 種のほかに在るかは、段 0 で `OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`・`OnKeyDown` を差す所を全部数えて確かめる。

## Supporting References

- 調べと、選ばなかった案は `research.md` の 14 章に書く。
- 記録の種別の決まり: `doc/ssp-mcp/log-convention.md`・`areka-session/src/log_history.rs:124`。
- アクターの規約: `areka-actor/src/lib.rs` の冒頭。
