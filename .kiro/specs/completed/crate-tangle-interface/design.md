# Design Document: crate-tangle-interface

## Overview

**Purpose**: 背骨の 4 クレート（areka → areka-session → areka-input → areka-runtime）の間で、下の層が上の層を関数ポインタで呼び返す口を 0 にする。層の間で受け渡す型は新しいクレート `areka-interface` に置く。下の層は状態を World から直接読み書きし、上の層へ伝えることはチャンネルの知らせで送る。

**Users**: areka の開発者が、機能を足すときと、流れを追うときに使う。機能を足すときに下の層の束を直さずに済み、`Cargo.toml` の依存の向きが呼び出しの向きと一致する。

**Impact**: 4 つの束（`SessionHooks`・`BodySystems`・`InputHooks`・`TooltipPort`）と、何もしない束 `NO_BODY`、据え忘れの記録が無くなる。利用者と SHIORI から見た動きは、起こすのを待たせる条件（5.13）と、シェルの後にバルーンが続く読み直し（5.14）の 2 件を除いて変えない。

パスは `crates/` からの相対で書く。行番号はこのブランチの今のコードのものである（`crates/` の下は main `56ceff094` と同じ）。

### Goals

- 対象の口を 0 にし、`crate-survey gate` の上限 0 の行で見張る。
- 層の間のやり取りを、状態・印・知らせ・自分での登録・下への移動・上での順の組み立ての 6 つの形だけにする。
- 知らせを送ったフレームの中で、受け手が処理を終える。同じフレームの後ろの相が読む状態と、SHIORI が読む値は、知らせにせずその場で書く。
- 記録の文・名前・出所と、SHIORI へ送るイベントの順と中身を変えない。

### Non-Goals

- 利用者に見える振る舞いの変更（5.13 と 5.14 を除く）と、新しい機能。
- 本体の `runtime_tests/`・`session_tests/` の引っ越し（`crate-tangle-tests-home`）。
- `src/` のフォルダ分け（`crate-tangle-src-folders`）。
- 背骨の外のクレート（wintf・areka-kanade・areka-reactor ほか）の中の構成。
- 本体の機能をクレートに分けること。
- 依存の行の数を減らすこと。

## Boundary Commitments

### This Spec Owns

- クレート `areka-interface` と、その中の型（状態・印・知らせ・受け口の列）。
- 対象の口の全部の置き換えと、呼び出し元（本番・テスト・テストの支え）の書き直し。
- 知らせの仕組み（送り口の列・取り出しの段・取り出しを回す系）。
- 下へ移す処理: 終了の統合操作（`quit_app` ほか）・入力の門（`hold.rs`）・席の窓を隠す印の付け外し・シェルの層の記憶の置き場の決め（`layer_root`）・最後のシェルとバルーンの記憶の投函。
- areka-session のテストだけの差し替え口 2 つ（`ScopeMonitorReadSeam`・`ScopeRectReadSeam`）を、機能 `test-support` の下へ移すこと。
- 起動入力の作り口 `GhostBootInputsSource`（`areka-session/src/ghost_session.rs:446`）を、本体が据えるクロージャの箱から値へ替えること。本番のクロージャは `GhostBootInputs::production` を値（helper のパス・記憶の置き場・モジュールの指定）で閉じただけである（`areka/src/main.rs:524-534`）。モジュールの指定の型 `ModulePolicy`（`areka-session/src/boot_request.rs`）を areka-interface へ降ろして `BootContext` に置き、areka-session が切替のとき（`ghost_session_runtime.rs:208`）に自分で組む。テストが偽の SHIORI を返す差し替えは、機能 `test-support` の下に置く（2.12・6.1）。
- areka-ghost の `BootCueSink` に足すメソッド 1 つ（`bind_boot`）と、起動の鍵の型 `BootKey`。
- 口の束の外で上の層の関数を呼ぶ 2 つの置き換え（`research.md` 16.3）: 終了の門の片付け（`GateEntry::on_close`）を知らせに替え、`wire_runtime` の引数 `boot_runtime` を消す。
- `limits.toml` の行、`structure.md`・`tech.md` の節、未完了の spec の文書の直し。

### Out of Boundary

- wintf の口（`OnCloseRequest`・`OnSessionEnd` ほか）と、wintf の刻みの段の並び。
- areka-placement の `GhostSeatForgetters` の形。登録先として使うだけで、型は変えない。
- areka-ghost の `GhostRuntime` の形と、`BootCueSink` の今あるメソッド。配送（dispatcher）の中も変えない。
- areka-talk の名前と中身。
- 完了した spec の文書と `roadmap-history.md`。

### Allowed Dependencies

- `areka-interface` の内部依存は、自分の型が名指す型の持ち主だけにする: areka-parsers・areka-placement・areka-ghost・areka-kanade・areka-seriko・areka-sylphya・areka-talk・areka-actor・dola・wintf。外部は bevy_ecs だけ。
- `areka-interface` は背骨の 4 クレートに、本番でもテストでも依存しない。
- 背骨の 4 クレートは `areka-interface` に直接依存し、型を再公開しない。
- areka-input と areka-session は areka-reactor に依存しない。
- 背骨の向き（areka → areka-session → areka-input → areka-runtime）は変えない。

### Revalidation Triggers

- `LayerNotice` の変種を足す・消す・運ぶ値を変える。
- 取り出しの段（`LayerNoticeDrain`）を回す位置を変える。
- 席のゴースト（`SeatGhost`）を席の表へ入れる関数と、取り出す関数を増やす。
- 印（`BusyMarks`・`BootHold`・`LastNameWords`・`TooltipAvailability`）を書く所を増やす。
- 下の層か同じクレートへの呼び出しを、知らせに替える。
- `areka-interface` に内部依存を足す。

## Architecture

### Existing Architecture Analysis

- 束は 4 つで、口は 35 ある（`areka-runtime/src/session_hooks.rs:21` 14・`areka-session/src/body_systems.rs:12` 16・`areka-input/src/hooks.rs` 1・`areka-input/src/tooltip_port.rs:51` 4）。areka-session にはほかに、テストだけが据える差し替え口の束が 2 つ在る（`ghost_session_scope_monitor.rs:28`・`ghost_session_scope_rect.rs:100`）。
- エンジンの間はチャンネルのメッセージでやり取りする（規約は `areka-actor/src/lib.rs` の冒頭）。主スレッドの側も、台本の指令は受け口がチャンネルへ送り、`Input` の系が取り出す（`areka-session/src/runtime_boot.rs:69` の `runtime_sinks`）。
- 1 回の刻みは、wintf がフレーム番号 `FrameCount` を進めてから、13 本の段を `Input` → `Update` → … → `FrameFinalize` の順に回す（`wintf/src/ecs/world/mod.rs:597-599,635-659`）。毎フレームの相 `frame_system` は `Update` に在り、終わる相 `ghost_quit_system` はその前に走る（`areka-session/src/ghost_quit.rs:115-119`）。窓は `UISetup` で OS の窓になる。
- 窓の手続きから World を借りて呼ばれる関数は 5 種で、刻みの外で走る（`OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`・`OnKeyDown`・`OnIconicThumbnail`。`wintf/src/ecs/window_proc/` の `lifecycle.rs:100,154`・`drop_files.rs:146`・`keyboard.rs:121`・`iconic_thumbnail.rs:40`）。ほかに、窓の手続きとクリック透過の判定が `&World` で呼ぶ読むだけの型 `CursorQuery` が 1 種在る（`wintf/src/ecs/cursor/mod.rs:53`。areka の関数は `areka-input/src/cursor_answer.rs:76,157`）。World を書き換えられないので、知らせを送らない。ポインタとドラッグの関数（`OnPointer*`・`OnDrag*`）は `Input` の系が呼ぶ。
- 同じ関数が、刻みの外と中の両方から呼ばれることがある。`on_taskbar_close` は窓の手続きからも、`Input` の系 `icon_actions::run` からも呼ばれる（`areka/src/taskbar_button.rs:149`・`areka/src/reactor/icon_actions.rs:69`）。
- 起動は「実行系を起こす → 結線する → 席を据える」を 1 つの同期の処理で終える。areka-session と areka-input の預かり（`PendingReadme`・入力の結線・切替の線・交代の門）は 1 件だけで、この順に頼っている（`areka-session/src/ghost_seats.rs:243-254`）。
- `Input` の系の順は、名前で決めたもの（`.after(dispatch_pointer_events)` など）のほかは、登録の順で決まっている。今の走る順は、`dispatch_pointer_events` の後では登録の逆順である（`research.md` 16.8）。本体の系は、areka-session の登録の途中の 2 か所で登録される（`areka-session/src/ghost_session.rs:79,85`）。
- `crate-survey` は、本番の `Resource` の構造体が持つ関数ポインタとクロージャの箱を口に数える。`#[cfg(any(test, feature = "test-support"))]` の付いた部分はテストに数え、口に入れない（`doc/crate-survey.md` の「本番とテスト」）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Body[areka]
    Session[areka-session]
    Input[areka-input]
    Runtime[areka-runtime]
    Interface[areka-interface]
    Lower[parsers placement ghost kanade seriko sylphya talk actor]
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
| | `after_runtime_wired` のうち、置換語の載せ直し | 値 `LastNameWords` を降ろし、areka-session が結線の位置で載せる |
| 印を読む（2.3） | `update_busy`・`install_busy` | `BusyMarks` |
| | `overwrite_between` | `BootHold` と、知らせ `SwitchBootHeld` |
| | `TooltipPort::ready` | `TooltipAvailability` |
| 知らせを送る（2.4） | `skin_phase_ended` | `LayerNotice::SkinPhaseEnded` |
| | `scope_windows_changed` のうち上の層の受け手の分・`after_char_pointer`・`after_balloon_pointer` | `LayerNotice::SeatWindowsChanged` |
| | `after_runtime_wired` のうちメニューの結線・`bind_seat` | `LayerNotice::RuntimeWired`・`LayerNotice::SeatBound` |
| | `on_switch_end`・`on_steady` | `LayerNotice::SwitchEnded`・`LayerNotice::SeatSteady` |
| | `TooltipPort::show`・`hide`・`progress` | `TooltipOrder`・`TooltipReport` |
| | 終了の門の片付け `GateEntry::on_close` のうち、本体の分（束の外） | `LayerNotice::ExitStarted`。areka-session の分は `begin_close` が直接呼ぶ |
| 自分で登録する（2.5） | `menu_poll`・`after_input` | areka-input が公開する系の組 `InputSlot` へ、本体が自分の系を登録する |
| | `cue_sinks`・`open_readme`・`open_settings` | 本体の機能が `ScriptCueSinks` へ、元になる受け口を 1 つずつ登録する |
| | `forget_seat` | 本体が `GhostSeatForgetters` へ登録する |
| 処理を下へ移す（2.6） | `escape` | `quit_app` を areka-runtime へ移し、areka-input が直接呼ぶ |
| | `menu_open` | 入力の門 `hold.rs` を areka-runtime へ移し、直接読む。中身はスレッドごとの値と wintf の呼び出しなので、型だけのクレートには置かない。areka-input と本体は areka-runtime の `hold` を直接引く |
| | `scope_windows_changed` のうち、足した窓へ隠す印を付ける分 | 印の付け外しを areka-runtime の `seat_hidden` へ移し、窓を足した系がその場で呼ぶ |
| 順を上で組む（2.7） | `stop_reactor` | 本体が OS のセッションの終了の受け手を持ち、順に呼ぶ |
| | `wire_runtime` の引数 `boot_runtime`（束の外） | `wire_runtime` を起こす前と後の 2 つに分け、areka-session が間で `boot_runtime` を呼ぶ |

`resolve_skin_target`・`resolve_special_name` の `pick` のように、呼んだ 1 回の中だけで使う型引数のクロージャは、この置き換えの対象にしない。

### 知らせにしないもの

知らせは、下の層が上の層へ伝えるときだけに使う。次の 3 つは知らせにしない。

1. **下の層と同じクレートへの呼び出しは、直接呼ぶ。** 窓を作る閉包（`areka-session/src/ghost_session.rs:276-310`）は、areka-input の差し込み（`attach_char_pointer_handlers`・`attach_balloon_pointer_handlers`）と、隠す印の付け外し `seat_hidden::sync_seat_windows` を、直接呼ぶ。マウスの知らせの開け閉めは、同じ刻みに `SeatWindowsChanged` の受け手の `sync_seat` が行う（席を据えた時にも済んでいる）。本体の受け手の分だけを `SeatWindowsChanged` で送る。席を据えるときの結線の移し（`bind_pending_input`・`bind_pending_readme`）も直接呼ぶ。
2. **同じフレームの後ろの相が読む状態は、その場で書く。** スコープの窓を足す系（`areka-runtime/src/frame/scope_add.rs:215,434,528`）は、足した直後に窓を隠す印 `WindowHidden` を自分で付ける。同じ `frame_system` の後ろの相が、この印で窓を選ぶためである（`areka-runtime/src/frame/raise_on_talk.rs:169`）。
3. **SHIORI が読む値は、その場で書く。** 置換語 `lastghostname`・`lastobjectname` は、areka-session が結線の位置（`areka-session/src/ghost_session_runtime.rs:43`）で、起こしたゴーストの sylphya へ載せる。知らせにすると、起動の台本が先に置換語を読みうる。

知らせにするものについて、送ってから取り出すまでの間に読まれる状態は次のとおり。取り出しの位置は「notice の取り出し」の節に書く。

| 知らせ | 送る所 | 取り出す位置 | 間に走る系が読む、受け手の書く状態 |
|---|---|---|---|
| `SeatWindowsChanged`（窓を作る閉包） | `Input` の `drain_task_pool_commands` | `frame_system` の前 | 無い。受け手が差すのは本体の関数（メニューの解放・投げ込み・近道）で、窓は `UISetup` まで OS の窓でないので、間に入力は届かない |
| `SeatWindowsChanged`（スコープを足す） | `Update` の `frame_system` | `frame_system` の後 | 窓を隠す印だけ。その場で付けるので、読む相は今と同じ値を読む。入力の差し込み・マウスの知らせを閉じること・本体の関数は、窓が OS の窓になる前に済む |
| `RuntimeWired`・`SeatBound` | 刻みの外（起動）・`Input`（切替の取り出し）・`Update`（`ghost_quit_system`） | 戻る前・`frame_system` の前 | 席のメニューの結線。`Input` で今ある席を据え直した刻みは、`icon_actions::run` → `open_from_tray` が前の結線を読みうるので、`open_from_tray` の先頭でメニューの知らせを取り出す（Risks 1）。台本の要求の席は、受け端が汲む時に自分で `SeatBound` を読むので遅れない |
| `SwitchEnded`・`SeatSteady` | `Update` の `ghost_quit_system`、OS のセッションの終了 | 知らせを送った `on_notice` の直後（`run_ghost_quit_phase` が 1 件ごとに `drain_before_frame` を呼ぶ） | 無い。まとめて後で取り出すと、同じ刻みに続く `BootTalkEnded` の処理が先に走り、ほかのゴーストへの `homeurl` の問い合わせと `OnOtherGhostBooted` の順が入れ替わる（7.3 のレビューで見つけた） |
| `SwitchBootHeld` | 切替で降ろした直後（`Input` か `Update`） | 知らせを送った直後（`switch_to` の中の `boot_or_hold` が `drain_before_frame` を呼ぶ・7.5） | 無い。起こす材料は areka-session の `BetweenHold` が持つ |
| `SkinPhaseEnded` | `Update` の `frame_system`（`frame/switch.rs:100`） | `frame_system` の後 | 読み直しの印 `ReloadInFlight`。同じ `frame_system` の後ろの相に読むものは無い（Risks 2） |
| `ExitStarted` | `begin_close`（刻みの外の 2 か所） | `begin_close` が戻る前 | 無い。送った手続きの中で受け手が済む |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| ECS | bevy_ecs 0.20.1（今のまま） | 状態と印の置き場、取り出しの段、系の組 | bevy の `Message` とオブザーバーは使わない |
| チャンネル | `std::sync::mpsc`・`wintf::ecs::world::WakingSender` | 知らせ・台本の要求・ツールチップの注文 | 知らせは、刻みの外で送ったときだけ次の刻みを起こす |
| クレート | `areka-interface`（新設・`publish = false`） | 層の間の型 | 外部のクレートは足さない（1.9） |

## File Structure Plan

### Directory Structure

```
crates/areka-interface/
├── Cargo.toml
└── src/
    ├── lib.rs               # 何を置き、何を置かないかの説明と mod の列（再公開なし）
    ├── layer_notice.rs      # LayerNotice・LayerNoticeSubscribers・LayerNoticeDrain・LayerNoticeOrder・tell・subscribe
    ├── marks.rs             # BusyMarks・BootHold
    ├── last_name_words.rs   # LastNameWords（置換語 lastghostname・lastobjectname の値）
    ├── cue_sinks.rs         # ScriptCueSinks（元になる受け口の列）
    ├── tooltip.rs           # TooltipRequest ほか・TooltipOrder・TooltipReport・TooltipAvailability・TooltipLines
    ├── seat_ghost.rs        # SeatGhost と読み書きの関数
    ├── seat_current.rs      # GhostSeatCurrent・CurrentGhost・ConfigInputs・GhostDecision・BalloonDecision・GhostRoute・BalloonRoute
    ├── boot_context.rs      # BootContext・RootsOrigin
    ├── switch_in_flight.rs  # SwitchInFlight・SwitchTarget・PrevGhost・SwitchStage・WelcomeAttempt・SwitchCopy
    ├── seat_closing.rs      # SeatClosing と、名指す型と、読み書きのメソッド
    ├── reload_in_flight.rs  # ReloadInFlight・ReloadStage・SkinStep・ReloadOrigin・ReloadTarget・DescriptParts
    ├── skin.rs              # SkinKind・SkinCandidate
    ├── swap_board.rs        # SwapBoard と is_hidden・is_gated・withholds_events
    ├── swap_board/board.rs  # Board と受理の決まり（今の ghost_swap/board.rs）
    ├── exit.rs              # ExitOrigin・FirstExit・fault_of・write_failure_of
    └── *_tests.rs           # 型の決まりのテスト（board の 6 本を含む）
```

機能 `test-support` は、テストが状態を組む関数（`SeatGhost::for_test`・盤を「隠れて台本を待たせている」状態にする関数）だけを開ける。

### Modified Files

**areka-ghost**
- `src/sink.rs` — 起動の鍵 `BootKey` と、`BootCueSink::bind_boot`（既定は何もしない）を足す。

**areka-runtime**
- `src/session_hooks.rs`・`src/session_hooks_test_support.rs` — 消す。
- `src/layer_notice_drain.rs`（新規） — 取り出しを回す関数と、段と系の登録。
- `src/seat_hidden.rs`（新規） — 席の窓へ隠す印を付け外しする関数。
- `src/app_exit.rs`（新規） — `quit_app`・`close_windows_for_restart`・`WindowsClosed`・窓を消す私有の部品。
- `src/hold.rs`（areka-input から移す） — 入力の門。
- `src/shell_memory.rs`（新規） — `layer_root`。
- `src/last_skin.rs`（新規） — `record_last_shell`・`record_last_balloon`。
- `src/frame/switch.rs`・`scope_add.rs`・`move_complete.rs`・`scale_notice.rs`・`status_report.rs`・`default_pos_query.rs`・`attach.rs`・`window_state.rs`・`raise_on_talk.rs`、`src/balloon_visibility_phase.rs`・`shell_carry.rs`・`shell_carry_dress.rs` — 口の呼び出しを、状態の読み書きと `tell` に替える。`scope_add.rs` は窓を足した 3 か所で `seat_hidden::sync_seat_windows` を呼ぶ。
- `src/skin_switch.rs`・`shell_balloon_resolve.rs`・`reload_args.rs` — 降ろした型の定義を消し、`areka_interface` から引く。
- `src/lib.rs` — `register_frame_system` が取り出しの段と系も登録する。`wire_runtime` を `prepare_runtime` と `PreparedRuntime::finish` に分け、`BootRuntimeFn` を消す。
- `src/wire_tests.rs` — 3 本を分けた形に直す。

**areka-input**
- `src/hooks.rs`・`src/hooks_tests.rs`・`src/tooltip_port.rs`・`src/hold.rs` — 消す（`hold.rs` は移す）。
- `src/input_slot.rs`（新規） — 系の組 `InputSlot` と、組の順を決める関数。
- `src/lib.rs` — 強制退避が `areka_runtime::app_exit::quit_app` を直接呼ぶ。
- `src/tooltip_turn.rs` — 印を読み、注文を送り、報告を受ける形にする。
- `src/char_watch.rs` — seriko の送り手を `SeatGhost` から読む。
- `src/seat_route.rs` — 知らせの受け手 `drain_input_notices` と、登録の関数 `register_notice_receiver`。

**areka-session**
- `src/hooks.rs`・`src/body_systems.rs` と、そのテスト — 消す。
- `src/app_exit.rs` — 窓への閉鎖要求の受け手だけを残す。`install_input_hooks` を消す。
- `src/ghost_session.rs`・`ghost_session_handle.rs`・`ghost_seats.rs`・`ghost_seats_shutdown.rs`・`ghost_switch_boot.rs`・`ghost_session_runtime.rs`・`seat_closing.rs` — セッションを「席のゴースト」と「席に残る分」に分け、席の表へ入れる所と取り出す所を 1 つずつの関数にまとめる。`ghost_session_runtime.rs` は結線の位置で置換語を載せ、`RuntimeWired` を送る。
- `src/ghost_swap/` — `board.rs` と盤のテストを移し、`GhostSwap` から盤を外す。`windows.rs` の `sync_seat` は、印の付け外しを areka-runtime の `seat_hidden` に任せ、マウスの知らせの開け閉めとバルーンを畳むことを残す。
- `src/ghost_switch.rs`・`ghost_switch_notice.rs`・`ghost_switch_between.rs`・`ghost_switch_entry.rs`・`reload.rs`・`shell_balloon_switch.rs`・`ghost_swap/director.rs` — 印を読み、知らせを送る。
- `src/ghost_quit.rs` — `ghost_quit_system` を、`frame_system` の前の取り出しより前に置く。
- `src/exit_wait.rs` — `on_close` を消し、`begin_close` が同じクレートの片付けを直接呼んで `ExitStarted` を送る。
- `src/reload.rs`・`shell_balloon_switch.rs`・`ghost_call_progress.rs` — `register_gate` の呼び出しから片付けを外し、片付けの関数を `pub(crate)` にする。
- `src/ghost_session.rs`（`boot_wired`） — `prepare_runtime` → `boot_runtime` → `finish` の順に呼ぶ。
- `src/session_end.rs` — 終わる相の直後に知らせを取り出す。後始末が終わりの記録の取っ手を返す。土台を止める呼び出しを消す。
- `src/runtime_boot.rs` — 起動の鍵を振り、`ScriptCueSinks` の受け口を複製して自分の受け口の後ろに並べる。
- `src/readme.rs`・`readme/readme_cue.rs` — 説明書と設定の窓の綴りを受け口から外し、綴りの読み分けの関数を公開する。
- `src/ghost_session_scope_monitor.rs`・`ghost_session_scope_rect.rs` — 差し替え口と、それを読む枝を `test-support` の下へ移す。
- `src/session_notices.rs`（新規） — 知らせの受け手 `drain_session_notices` と登録。
- `src/boot_config.rs`・`boot_resolve.rs`・`roots/resolve.rs`・`shell_memory.rs`・`switch_copy.rs` — 降ろした型と移した関数を消す。

**areka**
- `src/main.rs` — `BODY_SYSTEMS` と 6 つの関数を消し、登録の関数 `register_body` を呼ぶ。起動の後に知らせを取り出す。
- `src/install/mod.rs`・`update/mod.rs`・`os_notification/mod.rs` — `register_gate` から片付けを外し、`ExitStarted` の受け手を置く。
- `src/runtime_tests/zorder_wiring_tests.rs` — 結線の行を探す字面を `finish` の呼び出しに替える。
- `src/body_register.rs`（新規） — `register_body`（各機能の登録の関数を順に呼ぶ）と、席の消し方の登録。知らせの受け手は、各機能のモジュール（`menu/`・`file_drop.rs`・`install/`・`update/`・`seat_cues.rs`）が自分で持つ。
- `src/desk_notices.rs`（新規） — インストールと更新の窓口が、切替の終わりと定常到達を今の順で受ける共通の受け手。
- `src/session_end_body.rs`（新規） — OS のセッションの終了の受け手と、ゴーストの窓へ受け手を差す系。
- `src/seat_cues.rs` — 起動の鍵と席の対応と、全部の席に 1 つの受け端の型 `BootInbox`。預かり（`PendingSeatCues`）と `bind_pending` を消す。
- `src/window_open_cue.rs`（新規） — 説明書と設定の窓の綴りを受ける受け口と、取り出しの系。
- `src/install/install_cue.rs`・`update/update_cue.rs` — 受け口が起動の鍵を持ち、要求に鍵を添えて送る。
- `src/install/names.rs` — 値の型を消し、`LastNameWords` を書く。`reseed` を消す。
- `src/install/desk.rs`・`install/overwrite.rs`・`update/desk.rs` — 窓口の出入りを 1 つの関数に通し、印を書く。自分の知らせの受け手を持つ。
- `src/reactor/tooltip.rs`・`reactor/desk.rs` — 注文を取り出し、報告を送り、印を書く。
- `src/taskbar_button.rs`・`file_drop.rs`・`menu/shortcut.rs` — 窓の手続きから呼ばれる受け手が、戻る前に知らせを取り出す。`OnSessionEnd` には本体の受け手を差す。
- `src/menu/mod.rs`・`menu/readme_window.rs`・`settings/mod.rs` — 系を `InputSlot` の組へ登録する。呼び出し元の変更に合わせる。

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
    participant Subs as LayerNoticeSubscribers
    participant Runner as 取り出しを回す系
    participant Recv as 受け手の系
    Sender->>Subs: tell
    Note over Sender: 受け手を待たずに先へ進む
    Runner->>Recv: LayerNoticeDrain の段を回す
    Recv->>Recv: 自分の受信端から取り出して処理する
    Runner->>Subs: 送った数が増えていれば段をもう 1 回回す
```

- 取り出しを回す系は、刻みの中の 3 か所に置く。`Input` の頭、`Update` の `frame_system` の前（`ghost_quit_system` の後）、`frame_system` の後である。このほかに、`run_ghost_quit_phase` が kanade の通知を 1 件処理するたびに（7.3）、`boot_or_hold` が `SwitchBootHeld` を送った直後に（7.5）、`drain_before_frame` を呼ぶ。
- `Input` と `ghost_quit_system` で送った知らせは、`frame_system` の前に処理が終わる。`frame_system` は、今と同じに、受け手の処理が済んだ状態を読む。`frame_system` で送った知らせは、その直後に処理が終わり、同じ刻みの `UISetup`（窓が OS の窓になる段）と描画の段より前に済む（3.3・3.4）。
- 受け手が処理の中で次の知らせを送ることがある。取り出しは、送った数が増えなくなるまで段を回す。8 回で止まらなければ `error!` を残して抜ける。
- 段の中の順は areka-input → areka-session → areka の順にする（`LayerNoticeOrder` の 3 つの組）。

### OS のセッションの終了

```mermaid
sequenceDiagram
    participant Wnd as 窓の手続き
    participant Body as 本体の受け手
    participant Session as session_end
    participant Runner as drain_layer_notices
    participant Reactor as reactor desk
    Wnd->>Body: OnSessionEnd
    Body->>Session: end_session_from 予算
    Session->>Session: 終わる相を回す
    Session->>Runner: 知らせを取り出す
    Session->>Session: 窓を閉じ ゴーストを降ろし 背景の仕事を待つ
    Session-->>Body: 終わりの記録の取っ手
    Body->>Runner: 知らせを取り出す
    Body->>Reactor: stop 同じ予算
    Body->>Session: 取っ手で終わりを記録する
```

- 予算（出発点と上限 3 秒）は本体の受け手が作り、3 つの呼び出しに同じ値を渡す（5.9）。
- 1 回目の取り出しは、終わる相 `run_ghost_quit_phase` の直後（`areka-session/src/session_end.rs:120` の後・`quit_app` の前）に置く。今はこの相の中で、本体の窓口が定常到達と切替の終わりを受けている。受け手は、今と同じく、窓を閉じる前・ゴーストを降ろす前の状態を読む。
- 2 回目の取り出しは、土台を止める前に置く。後始末の残りが送った知らせを、戻る前に処理するためである（3.5）。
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
| 1.8 | 機能の名前を持たない | marks・last_name_words・layer_notice | 理由の語は値 | — |
| 1.9 | 外のクレートを足さない | Cargo | — | — |
| 2.1 | 口を数え直して表にする | 進め方の段 0 | 置き換えの表 | — |
| 2.2 | 状態を降ろす | SeatGhost ほか・LastNameWords | 読み書きの関数 | — |
| 2.3 | 印を読む | BusyMarks・BootHold・TooltipAvailability | — | — |
| 2.4 | 知らせに置き換える | layer_notice・終了の始まり | `tell`・`subscribe` | フレームの中の知らせ |
| 2.5 | 自分で登録する | InputSlot・ScriptCueSinks・GhostSeatForgetters | `register_body` | — |
| 2.6 | 処理を下へ移す | areka-runtime の app_exit・hold・seat_hidden | `quit_app` ほか | — |
| 2.7 | 順を上で組む | session_end_body・prepare_runtime | `PreparedRuntime::finish` | OS のセッションの終了 |
| 2.8 | 口が 0 | limits | `hooks` 5 行 | — |
| 2.9 | 別の形へ移さない | 知らせの送り口の列・受け口の列 | 関数を値に持たない | — |
| 2.10 | ほかの束も同じ決まり | 段 0 | — | — |
| 2.11 | 当てはまらない口は報告 | 段 0 | — | — |
| 2.12 | テストだけの差し替え口 | areka-session の 2 つの口 | `test-support` | — |
| 3.1 | 送って先へ進む | layer_notice | `tell` | フレームの中の知らせ |
| 3.2 | 受け手は自分の受信端 | 各層の受け手の系 | `subscribe` | — |
| 3.3 | 同じフレームで終える | layer_notice_drain | 刻みの中の 3 か所 | フレームの中の知らせ |
| 3.4 | 描画の前に窓の差し込み | 受け手の系・seat_hidden | `SeatWindowsChanged` | — |
| 3.5 | フレームの外の知らせ | layer_notice_drain | 外の手続きが `drain_layer_notices` を呼ぶ | OS のセッションの終了 |
| 3.6 | 次の操作は今ある頼み方 | 受け手の系 | 下の層の関数 | — |
| 3.7 | 所有の値だけ | LayerNotice | `Send + 'static` | — |
| 3.8 | 起きた事を表す | LayerNotice | 変種の名前 | — |
| 3.9 | 受け手が無くても続ける | layer_notice | 記録しない | — |
| 3.10 | 登録の関数とテスト | 各層と本体の各機能 | `register_*` | — |
| 4.1 | 1 か所だけに置く | SeatGhost ほか | 値を移す | — |
| 4.2 | 生まれて消える時点 | 席へ入れる・取り出す関数 | — | — |
| 4.3 | 送り手が落ちる時点 | 送り手の落ちる道の表 | `take_session` | — |
| 4.4 | 上でしか使わない物は残す | GhostSession・SeatedSession | — | — |
| 4.5 | 盤を降ろす | SwapBoard | `is_hidden`・`withholds_events` | — |
| 4.6 | 機能が印を書く | 窓口の `with_desk` | `BusyMarks` | — |
| 4.7 | 入口が印を読む | 切替・読み直し・シェルとバルーンの入口 | — | — |
| 4.8 | 印を書く所は 1 か所 | `with_desk` | 窓口のテスト | — |
| 4.9 | 起こすのを待たせる印 | BootHold | `SwitchBootHeld` | — |
| 4.10 | 名前が空のとき | SeatGhost | `ref_name` | — |
| 4.11 | 状態の型は型ごと降ろす | 降ろす状態の型 | — | — |
| 5.1 | 動きを変えない | 全体 | — | — |
| 5.2 | 同じフレーム | layer_notice_drain | — | フレームの中の知らせ |
| 5.3 | SHIORI のイベント | switch.rs・tooltip_turn.rs・置換語 | 同期の読み書き | — |
| 5.4 | 記録の出所 | 移した関数 | `target:` | — |
| 5.5 | 据え忘れの記録を消す | 4 つの束 | — | — |
| 5.6 | ツールチップの理由の語 | tooltip_turn・reactor/tooltip | — | ツールチップの番 |
| 5.7 | 本体の処理の回数 | 本体の各機能の受け手 | — | — |
| 5.8 | 強制退避 | areka-input の lib.rs | `quit_app` | — |
| 5.9 | 終了の上限の時間 | session_end_body | 同じ予算 | OS のセッションの終了 |
| 5.10 | 今あるテスト | Testing Strategy | — | — |
| 5.11 | 消すテスト | Testing Strategy | — | — |
| 5.12 | 警告なしで組める | 段ごとの確かめ | — | — |
| 5.13 | 起こすのを待たせる条件 | BootHold を読む所 | `ghost_switch_boot.rs` | — |
| 5.14 | シェルの後のバルーンの読み直し | 段の終わりの知らせの受け手 | `research.md` 16.7 の Risks 2・テスト `crates/areka-session/src/reload_skin_tests.rs` の `the_next_step_starts_in_the_cycle_whose_frame_phase_ends` | — |
| 6.1 | 上を呼ばない | 全体・終了の始まり・prepare_runtime | 受け口だけを除く | — |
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
| layer_notice | areka-interface | 知らせの型と送り口の列 | 2.4, 3.1–3.9 | wintf (P0) | Event |
| layer_notice_drain | areka-runtime | 取り出しの段を回す | 3.3–3.5, 5.2 | layer_notice (P0) | Batch |
| marks | areka-interface | 忙しさの印と、起こすのを待たせる印 | 2.3, 4.6–4.9, 5.13, 1.8 | — | State |
| LastNameWords | areka-interface・areka-session | 起こすたびに載せ直す置換語の値 | 2.2, 5.3, 1.8 | areka-sylphya (P0) | State |
| SeatGhost | areka-interface | 席のゴーストについて下の層が使う値 | 2.2, 4.1–4.4, 4.10 | areka-ghost (P0) | State |
| 降ろす状態の型 | areka-interface | 席の決め・予約・止まりかけ・読み直し・起動の文脈 | 2.2, 4.1, 4.2, 4.11 | — | State |
| SwapBoard と seat_hidden | areka-interface・areka-runtime | 交代モードの盤と、窓を隠す印の付け外し | 4.5, 2.6, 3.4 | areka-talk (P0) | State |
| cue_sinks | areka-interface・areka-ghost | 台本の指令の、元になる受け口の列 | 2.5, 2.9, 6.1 | areka-ghost (P0) | Service |
| tooltip | areka-interface・areka-input・areka | ツールチップの注文と報告 | 2.3, 2.4, 5.6, 6.3 | — | Event, State |
| app_exit | areka-runtime | 終了の統合操作 | 2.6, 5.8 | exit (P0) | Service |
| input_slot | areka-input | 本体の系が入る、`Input` の 3 つの位置 | 2.5 | wintf (P0) | Service |
| session_end_body | areka | OS のセッションの終了の順 | 2.7, 5.9 | areka-session (P0) | Service |
| 受け手の系 | 各層と本体の各機能 | 知らせを取り出して処理する | 3.2, 3.6, 3.10, 5.7 | layer_notice (P0) | Event |
| 台本の要求の受け端 | areka | 全部の席の要求を 1 つの受け端で受け、席へ当てる | 2.5, 5.1 | cue_sinks (P0) | Event |
| 窓口の印 | areka | 忙しさの印を 1 か所で書く | 4.6, 4.8 | marks (P0) | State |

### areka-interface

#### layer_notice

| Field | Detail |
|---|---|
| Intent | 起きた事を表す型と、受け手の送り口の列 |
| Requirements | 2.4, 2.9, 3.1, 3.2, 3.7, 3.8, 3.9 |

**Responsibilities & Constraints**
- 知らせは 1 つの列挙型にまとめる。受け手は自分の受信端を 1 本持ち、自分に要る変種だけを処理する。種類の違う知らせの順が、受け手の中で保たれる。
- 型の名前は `LayerNotice` とする。`areka_reactor::Notice`（`areka-reactor/src/api.rs:269`）と flele の `Notice`（`flele/src/types.rs:216`）が在り、本体は前者も引く（`areka/src/reactor/icon_actions.rs:8`）。
- 送り口の列は `Sender<LayerNotice>` の `Vec` で、関数も自前のトレイトの箱も持たない（2.9）。
- 登録が 0 件のとき、`tell` は何もせず、記録もしない（3.9）。受信端が落ちた送り口は、送れなかった時に列から外す。
- `tell` は `&World` で呼べる。列と数は、内側で書き換えられる包み（`Mutex`）に入れる。
- `tell` は、刻みが走っていないときだけ次の刻みを起こす（`TickWaker`）。刻みの中で送った知らせは同じ刻みで処理が終わるので、起こさない。刻みの数は今と変わらない。

**Contracts**: Event [x]

##### Event Contract

```rust
#[derive(Clone, Debug)]
pub enum LayerNotice {
    /// 席の差し替えの相が終わった。
    SkinPhaseEnded { seat: GhostSeatId, kind: SkinKind, dir: PathBuf },
    /// 席の窓が増減した。
    SeatWindowsChanged { seat: GhostSeatId },
    /// 実行系の結線が済んだ（席はまだ決まっていないことがある）。
    RuntimeWired { boot: BootKey, kanade: Sender<KanadeMsg> },
    /// 席を据えた（実行系の無い席は `boot` が `None`）。
    SeatBound { seat: GhostSeatId, boot: Option<BootKey> },
    /// 切替が終わった（真は切替先が定常に入った）。
    SwitchEnded { seat: GhostSeatId, reached_target: bool },
    /// 席のゴーストが定常に入った。
    SeatSteady { seat: GhostSeatId },
    /// 切替で前のゴーストを降ろして窓を閉じ、印に従って起こすのを待たせた。
    SwitchBootHeld { seat: GhostSeatId },
    /// 終了が始まった（背景の仕事の門を全部閉じた後）。
    ExitStarted,
}

#[derive(Resource, Default)]
pub struct LayerNoticeSubscribers { /* Mutex<送り口の列・送った数・済んだ数・済んでいない最初の知らせのフレーム番号・終えた刻みのフレーム番号> */ }

/// 受け手の無いときは何もしない。
pub fn tell(world: &World, notice: LayerNotice);
/// 受信端を作り、送り口を列へ足す（列が無ければ据える）。
pub fn subscribe(world: &mut World) -> Receiver<LayerNotice>;
/// 取り出しの済んでいない知らせの数と、その最初の知らせを送ったフレーム番号。
pub fn unsettled(world: &World) -> Option<Unsettled>;
/// 今までに送った分を「済んだ」にする（取り出しを回す関数が、段を回し終えた時に呼ぶ）。
pub fn settle(world: &World);
/// 刻みが走っているか（wintf の `FrameCount` が、終えた刻みの番号と違う）。
pub fn tick_running(world: &World) -> bool;
/// 今の `FrameCount` を、終えた刻みの番号として控える。
pub fn note_tick_finished(world: &World);

pub struct Unsettled { pub count: u64, pub since_frame: u32 }

/// 取り出しの段。
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct LayerNoticeDrain;

/// 取り出しの段の中の順（下の層が先）。
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum LayerNoticeOrder { Input, Session, Body }
```

- 起動の鍵 `BootKey` は areka-ghost の型である（「cue_sinks」の節）。
- 送る層と時点:

| 知らせ | 送る所 | 受け手 |
|---|---|---|
| `SkinPhaseEnded` | `areka-runtime/src/frame/switch.rs:100` | areka-session（読み直しの窓口） |
| `SeatWindowsChanged` | `areka-runtime/src/frame/scope_add.rs:215,434,528`、`areka-session/src/ghost_session.rs:301-302` の後（窓を作る閉包） | areka-input・areka-session・areka（メニュー・投げ込み・近道） |
| `RuntimeWired` | `areka-session/src/ghost_session_runtime.rs:43` の位置 | areka（メニュー） |
| `SeatBound` | 席を据えるときの結線の移し（`areka-session/src/ghost_seats.rs:247`・`ghost_session_runtime.rs:236`） | areka（メニュー・台本の要求の受け端） |
| `SwitchEnded`・`SeatSteady` | `areka-session/src/ghost_switch_notice.rs:159,173,190` | areka（インストールと更新の窓口） |
| `SwitchBootHeld` | `areka-session/src/ghost_switch_boot.rs:95` の位置 | areka（インストールの窓口） |
| `ExitStarted` | `areka-session/src/exit_wait.rs` の `begin_close` | areka（インストール・更新・OS の通知） |

- 順と届け方: 1 つの受け手の中では送った順に届く。受け手ごとに 1 回ずつ届く。
- `SeatWindowsChanged` を受けた areka-input は、キャラ窓とバルーン窓の差し込みと、外したスコープの入力の覚えの消去（`forget_gone_windows`）を行う。areka-session は `sync_seat` を呼ぶ。どれも重ねて呼んで害が無い関数である（`areka-session/src/hooks.rs:131-137`）。窓を作る閉包がその場で済ませた分は、受け手がもう 1 回同じ結果を書くだけになる。
- `RuntimeWired` は、記憶の書き手と SHIORI のフォルダを運ばない。置換語を areka-session が載せるので、本体の受け手が使うのは kanade の送り手だけである（`areka/src/main.rs:459-476`）。

**Implementation Notes**
- Integration: `LayerNoticeDrain` と `LayerNoticeOrder` は型だけで、段を作って系を足すのは areka-runtime と各層の登録の関数である（1.2）。
- Risks: `FrameCount` と `TickWaker` を名指すので wintf に直接依存する。areka-placement がすでに wintf に依存しているので、輪にならない。

#### marks

| Field | Detail |
|---|---|
| Intent | 上の層の事情を下の層へ伝える印 |
| Requirements | 1.8, 2.3, 4.6, 4.7, 4.8, 4.9, 5.13 |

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
/// `seat` は切替を頼んだ席（決まっていなければ `None`）。
pub struct BootHoldFor { pub folder: String, pub seat: Option<GhostSeatId> }
```

- 語は 2 つで、areka-session が定数で持つ（`BUSY_UPDATE = "update"`・`BUSY_INSTALL = "install"`）。入口は今と同じ順で印を読み、今と同じ断りの語（`RefusedReason::Updating` ほか）を自分で付ける（4.7）。聞く順は今のまま保つ: 読み直しは更新 → インストール、シェルとバルーンの切替は更新 → インストール、ゴーストの切替の入口は更新だけ、交代の進行はインストール → 更新。
- `BootHold` を読むのは `ghost_switch_boot.rs` の、降ろして窓を閉じた直後である（今の `:93-95`）。**切り替える席**の切替先のフォルダ名が印と同じ（`areka_ghost::catalog_roots::same_folder_name`）で、印の席が無いか切り替える席と同じなら、起こす材料を `BetweenHold` に預けて `SwitchBootHeld` を送る。そうでなければ、そのまま起こす。
- 今は、どの席の切替から呼ばれても、頼んだ席の予約の切替先で決めている（`areka/src/install/overwrite.rs:155-176`）。頼んだ席でない席が先に降ろし終えると、その席を待たせて「降ろした」を背景のスレッドへ返す。頼んだ席のゴーストはまだ動いている。5.13 は、この場合に待たせず、「降ろした」も返さない形に直す。ほかに振る舞いが変わるのは、5.14 だけである。

#### LastNameWords

| Field | Detail |
|---|---|
| Intent | 起こすたびにゴーストの記憶へ載せ直す、置換語 2 つの値 |
| Requirements | 1.8, 2.2, 5.3, 5.4 |

**Contracts**: State [x]

```rust
/// 置換語 `lastghostname`・`lastobjectname` の値（プロセスで 1 つ・書くまでは World に無い）。
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct LastNameWords {
    pub ghost: Option<String>,
    pub object: Option<String>,
}
impl LastNameWords {
    /// 値の在る語だけを、載せる形（語と値の組）にする。
    pub fn flat(&self) -> Vec<(String, String)>;
}
```

- 今の `LastInstallNames`（`areka/src/install/names.rs:19`）を、この型に置き換える。値は 1 か所だけに在る（4.1）。型と欄の名前は、機能の名前を持たない（1.8）。
- 書くのは本体のインストールの機能である（`install::names::update`）。書庫を入れ終えた時に値を替え、今のゴーストへ載せる動きは、今のまま本体に残す。
- 起こしたゴーストへ載せ直すのは areka-session である。`rewire_runtime_consumers` の、今 `after_runtime_wired` を呼んでいる位置（`ghost_session_runtime.rs:43`）で、値が在れば `runtime.sylphya_publisher()` へ `publish_static` する。問い合わせ元は今と同じ `ghost_asker_id(&runtime.mount().shiori.dir)` を使う。
- 記録 `install_names_reseeded` は、今の文と欄（`ghost`・`object`・`asker`）のまま、`target: "areka::install::names"` を付けて出す（5.4）。値が無ければ、今と同じに何もしない。

#### SeatGhost

| Field | Detail |
|---|---|
| Intent | 席に居るゴーストについて、下の層が読み書きする値 |
| Requirements | 2.2, 4.1, 4.2, 4.3, 4.4, 4.10 |

**Responsibilities & Constraints**
- 持つ値は 4 つ: 実行系 `GhostRuntime`（起動の鍵つき）・kanade の送り手・seriko の送り手・ゴーストの根。4 つは 1 つの型で、ばらばらに移さない。
- 読み口は `SeatGhost` だけが持つ。areka-session の `GhostSession` から、これらの値の読み口と書き口（`runtime`・`kanade`・`seriko_sink`・`names`・`ghost_name`・`memory_publisher`・`current_shell_dir`・`current_shell_folder`・`ghost_dir`・`set_shell_dir`・`set_balloon_dir`・`set_names`・`dispatcher`。`areka-session/src/ghost_session_handle.rs:8-124,180`）を消す。今の読み口を呼ぶ所は、書き直すまでコンパイルが通らない。
- 置き場は 1 つである。areka-session は、セッションを 2 つの型に分ける。

| 型 | 持つ物 | 在る所 |
|---|---|---|
| `GhostSession` | `SeatGhost` と `SeatedSession` を 1 つずつ | 席に据えていない間（起こした直後・席から取り出した後）に、呼び手が値として持つ |
| `SeatedSession` | seriko のアクターの取っ手・loop ticker・受け口の送出端の束・kanade の知らせの受信端・毎フレームの相の結線・倒れ先の旗・合成の方式 | 席に据えている間、`GhostSeats` に在る |
| `SeatGhost` | 上の 4 つの値 | 席に据えていない間は `GhostSession` の欄、据えている間は席の表 `GhostSeatMap<SeatGhost>` |

- `SeatedSession` は席のゴーストの値を持たないので、席に居るセッションから実行系や送り手を読む書き方ができない。席に居る間の読みは `seat_ghost(world, seat)` だけになる。
- 席の表へ入れる関数と、取り出す関数は、areka-session の `ghost_seats.rs` に 1 つずつ置く（`store_session`・`take_session`）。`GhostSeats::take` と `put`（今は `pub`・`ghost_seats.rs:33-40`）は、このモジュールの私有にする。ほかの所から `GhostSeats` だけ、または席の表だけを出し入れする道は作れない。
- テストが記憶の書き手を差し替える欄（今の `memory_publisher_for_test`）は、機能 `test-support` の下で `SeatGhost` へ移す。

**Contracts**: State [x]

##### State Management

```rust
pub struct SeatGhost {
    runtime: Option<(GhostRuntime, BootKey)>,
    kanade: Option<Sender<KanadeMsg>>,
    seriko: Option<SerikoSink>,
    ghost_dir: PathBuf,
}
impl SeatGhost {
    pub fn runtime(&self) -> Option<&GhostRuntime>;
    pub fn boot(&self) -> Option<BootKey>;
    pub fn kanade(&self) -> Option<&Sender<KanadeMsg>>;
    pub fn seriko(&self) -> Option<&SerikoSink>;
    pub fn ghost_dir(&self) -> &Path;
    pub fn names(&self) -> Option<&GhostNames>;
    /// descript の `name`、無ければフォルダ名（`name` が空の文字なら空のまま）。
    pub fn ref_name(&self) -> String;
    pub fn memory_publisher(&self) -> Option<&SylphyaPublisher>;
    pub fn current_shell_dir(&self) -> Option<&Path>;
    pub fn set_shell_dir(&mut self, dir: PathBuf, memory_root: PathBuf) -> bool;
    pub fn set_balloon_dir(&self, dir: &Path) -> bool;
    pub fn set_names(&mut self, names: GhostNames) -> bool;
    /// 実行系だけを外し、kanade の送り手も落とす。
    pub fn split_runtime(&mut self) -> Option<GhostRuntime>;
    pub fn attach_runtime(&mut self, runtime: GhostRuntime, boot: BootKey);
    /// 降ろす手順のために、4 つの値へ分ける。
    pub fn into_parts(self) -> SeatGhostParts;
}
pub fn seat_ghost(world: &World, seat: GhostSeatId) -> Option<&SeatGhost>;
pub fn seat_ghost_mut(world: &mut World, seat: GhostSeatId) -> Option<&mut SeatGhost>;
pub fn seat_kanade(world: &World, seat: GhostSeatId) -> Option<&Sender<KanadeMsg>>;
pub fn seat_seriko(world: &World, seat: GhostSeatId) -> Option<&SerikoSink>;
/// 席にゴーストが無ければ空。
pub fn seat_ref_name(world: &World, seat: GhostSeatId) -> String;
```

- 席の表に値が無いとき、読む関数は `None`・偽・空を返す。今の「席にセッションが無い」ときの答えと同じである。実行系の無い席（`LogSink` へ倒れた起動）も `SeatGhost` を持ち、実行系だけが `None` になる。
- `ref_name` は今の口と同じ式で求める（`areka-session/src/hooks.rs:59-68`）。席の名前 `GhostSeatNames` は使わない。`name` が空の文字のとき、こちらはフォルダ名を持つためである（4.10）。
- 実行系は、下の層が使う値である。シェルの層の付け替え（`GhostRuntime::set_shell_dir`）を、areka-runtime が `OnShellChanged` より前に行う（`areka-ghost/src/runtime.rs:264-279`・`areka-runtime/src/frame/switch.rs:796-812`）。

**席の表へ入れる・取り出す関数**

```rust
// areka-session の ghost_seats.rs。
/// 席のゴーストを席の表へ、残りを `GhostSeats` へ入れる。入れるのはこの関数だけである。
fn store_session(world: &mut World, seat: GhostSeatId, session: GhostSession);
/// 2 つの置き場から取り出して、1 つのセッションへ戻す。取り出すのはこの関数だけである。
pub(crate) fn take_session(world: &mut World, seat: GhostSeatId) -> Option<GhostSession>;
```

- 今の `put_session`（`ghost_seats.rs:243-254`）は、結線の移しを済ませてから `store_session` を呼ぶ。
- テストの支えは、機能 `test-support` の下に、この 2 つを呼ぶ公開の関数を持つ。テストが `GhostSeats` の `take`・`put` を直接呼んでいる所（areka-session と本体で 20 か所余り）は、この関数に替える。

**送り手の落ちる道**（4.3）。どの道も `take_session` を通るか、席の表の `SeatGhost` を直接書き換える。

| 道 | 今の場所 | 今の落ちる時点 | 置き換えた後 |
|---|---|---|---|
| 席を降ろす | `ghost_seats.rs:257` の `unseat`（取り出しは `:260`） | 呼び手の `detach_for_reap`（seriko）と `SessionRemains` の終わり（kanade） | `take_session` が 1 つのセッションへ戻すので同じ |
| 席が忘れられた | `ghost_seats.rs:300` の `forget_session`（取り出しは `:303`） | 続く `shutdown` の中 | 同じ |
| 切替で降ろす | `ghost_switch_boot.rs:327` の `take_down`（取り出しは `:330`） | 続く `shutdown` の中 | 同じ |
| 終わりに全部取り出す | `ghost_seats_shutdown.rs:63` の `take_seats_for_exit`（取り出しは `:79`。呼び手は本体の `after_run` と `session_end.rs:124`） | `shutdown_all_seats` の中 | 同じ |
| 実行系だけ外す | `ghost_session_handle.rs:87` の `split_runtime`（`ghost_session_runtime.rs:179`） | 外した時に kanade が落ちる。seriko は残る | 席の表の `SeatGhost::split_runtime` が同じ時点で落とす |
| 実行系を付け直す | `ghost_session_handle.rs:94` の `attach_runtime`（`ghost_session_runtime.rs:242`） | 新しい kanade の送り手を写す | `SeatGhost::attach_runtime`。kanade の知らせの受信端は `SeatedSession` が受ける |
| 降ろす手順の ① | `ghost_session_handle.rs:245` の `detach_for_reap` | loop ticker・seriko の送り手・束を UI スレッドで落とす。kanade は `SessionRemains` が最後まで持つ | `into_parts` で分け、seriko の送り手を同じ行で落とし、実行系と kanade を `SessionRemains` へ渡す |
| 起動に失敗する | `ghost_session.rs` の `boot_wired`・`boot_ghost` | `GhostSession` を作らないか、席を据える前に落ちる | 値は `GhostSession` の中に在るので同じ |
| テストの取り出しと据え直し | `ghost_seats_test_support.rs:57,111` ほか | — | `take_session` と `store_session` を使う |

- 席の消し方の列には `SeatGhost` の消し方を足さない。落とす所を増やさないためである。席が忘れられたときは、今と同じく `forget_session` が `take_session` で取り出して降ろす。
- 受け口の送出端の束（`CueSinkSources`）と loop ticker が持つ seriko の送り手は、`SeatedSession` に在り、今と同じ行で落ちる。

#### 降ろす状態の型

次の型は、名指す型と一緒に型ごと降ろす。1 つの型を、下の層が読む欄と上の層に残す欄に分けない（4.11）。分けると、予約の印と消す時点を 2 か所でそろえることになる。

| 型 | 今の場所 | 下の層の使い方 |
|---|---|---|
| `GhostSeatCurrent`・`CurrentGhost`・`ConfigInputs` | `areka-session/src/ghost_seats.rs`・`boot_config.rs:15,188` | areka-runtime がフォルダ名を読み（`window_state.rs:222`）、バルーンの決めを書く（`switch.rs:874`） |
| `GhostDecision`・`BalloonDecision`・`GhostRoute`・`BalloonRoute` | `areka-session/src/boot_resolve.rs:40-91` | 上の型が名指す |
| `BootContext`・`RootsOrigin` | `boot_config.rs:173`・`roots/resolve.rs:25` | areka-runtime の `layer_root` が根の並びを読む |
| `SwitchInFlight` と、名指す 5 つの型 | `ghost_switch.rs:94-141`・`switch_copy.rs:24-32` | areka-runtime（`switch.rs:395`）と areka-input（`tooltip_turn.rs:109`）が有無を読む |
| `SeatClosing` と、名指す型 | `seat_closing.rs:67-74` | areka-input が「席が終わりに入ったか」を読む |
| `ReloadInFlight`・`ReloadStage`・`SkinStep`・`ReloadOrigin` | `reload.rs:102-131` | areka-runtime が予約の鍵を読み、済んだ印を書く（`switch.rs:806,870`） |
| `ReloadTarget`・`DescriptParts`・`SkinKind`・`SkinCandidate` | `areka-runtime/src/reload_args.rs`・`skin_switch.rs:28`・`shell_balloon_resolve.rs:24` | 上の型が名指す（輪を避ける） |
| `ExitOrigin`・`FirstExit`・`fault_of`・`write_failure_of` | `areka-session/src/app_exit.rs:37-106` | areka-runtime の `quit_app` が書く |

- どの型も、スレッドの取っ手と窓の取っ手を持たない。`SwitchCopy::Running` は写しの答えの受信端を、`ReloadStage::AwaitingDestroy` は SHIORI の返事の受信端を持つ（`switch_copy.rs:29`・`reload.rs:113`）。この 2 つは型の段の中身なので、型と一緒に動く。作る所と読む所は、今のまま areka-session に在る。
- どの型も、作る所と消す所は今の関数のまま変えない（4.2）。変わるのは型の道だけである。
- `SeatClosing` の欄は非公開のまま保ち、今の関数が行う読み書きをメソッドにする。「席を降ろすか、アプリを終えるか」の判定は areka-session に残す。
- `reload_in_flight.rs` は、今の `skin_is_reload` と `skin_applied`（`reload.rs:762,769`）を、型の値を読み書きする関数として持つ。

#### SwapBoard と seat_hidden

| Field | Detail |
|---|---|
| Intent | 交代モードの盤と、盤から読む答えと、席の窓を隠す印の付け外し |
| Requirements | 4.5, 4.4, 2.6, 3.4 |

- `Board` と、盤が名指す型（`GateKey`・`Mode`・`Turn`・`Held` ほか）を `swap_board/board.rs` へ移す。受理の決まりのメソッドは型と一緒に動く。
- 資源は `SwapBoard(pub Arc<Mutex<Board>>)` とする。areka-session の `GhostSwap` は盤の欄を消し、時計 `TalkClock` と預かりの鍵だけを持つ。`TalkClock` は下の層が読まないので、areka-runtime に残す（4.4）。
- 配送のスレッドは、今と同じく `Arc` の複製を通して盤を書き換える（`ghost_swap/gate.rs`）。

```rust
// areka-interface
#[derive(Resource, Default)]
pub struct SwapBoard(pub Arc<Mutex<Board>>);
/// 窓を隠している席か。
pub fn is_hidden(world: &World, seat: GhostSeatId) -> bool;
/// 門の在る席か（SHIORI へ結べずに起きたゴーストの席は偽）。
pub fn is_gated(world: &World, seat: GhostSeatId) -> bool;
/// イベントを止めている席か（隠れていて、台本が順番を待っている）。
pub fn withholds_events(world: &World, seat: GhostSeatId) -> bool;

// areka-runtime の seat_hidden.rs
/// 席の窓のうち、印が今の状態（隠す・出す）と違う窓。
pub struct HiddenPlan { pub hidden: bool, pub stale: Vec<Entity> }
/// 盤を読み、付け外しの要る窓を並べる（門の無い席は隠さない）。
pub fn plan(world: &World, seat: GhostSeatId) -> HiddenPlan;
/// 並べた窓へ `WindowHidden` を付けるか外す。1 枚でも変えたら次の刻みを起こす。
pub fn apply(world: &mut World, plan: &HiddenPlan);
/// `plan` と `apply` を続けて行う。
pub fn sync_seat_windows(world: &mut World, seat: GhostSeatId);
```

- 今の `sync_seat`（`areka-session/src/ghost_swap/windows.rs:16-64`）は、盤と席の窓のほかに、areka-input の `MouseWiring::set_muted` と `user_break::fold_balloons` を使う。areka-runtime は areka-input を呼べないので、関数の全部は移せない。移すのは、盤を読んで窓へ印を付け外しする部分である。
- areka-session の `sync_seat` は、今の順を保つ。隠すときは、マウスの知らせを閉じる → OS の窓になっている窓が在ればバルーンを畳む → `apply`。出すときは、`apply` → マウスの知らせを開く。
- スコープの窓を足す系は、足した直後に `sync_seat_windows` を呼び、続けて `SeatWindowsChanged` を送る。`sync_seat_windows` は `ghost_swap_seat_kept_shown` を記録しない。記録は、受け手の `sync_seat` が呼ぶ `plan` だけが出し、窓の増減 1 回につき今と同じ 1 行にする。マウスの知らせを閉じることは席の単位で、席を隠した時に済んでいる。足した窓は OS の窓になる前なので、畳むバルーンも無い。受け手の `sync_seat` は、同じ刻みの `frame_system` の後に、マウスの知らせとバルーンを今と同じ結果にそろえる。
- 記録 `ghost_swap_seat_kept_shown` は、`target: "areka_session::ghost_swap::windows"` を付けて出所を保つ（5.4）。
- 盤のテスト 6 本（`board_*_tests.rs` と `board_test_support.rs`）は型と一緒に移す。盤は記録を出さないので、出所は変わらない。

#### cue_sinks

| Field | Detail |
|---|---|
| Intent | 上の層の機能が、台本の指令の受け口を自分で足す列 |
| Requirements | 2.5, 2.9, 6.1 |

**Contracts**: Service [x]

```rust
// areka-ghost の sink.rs に足す。
/// 起動 1 回の鍵（実行系を起こすたびに振る・使い回さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BootKey(pub u64);

pub trait BootCueSink: CueSink + Send {
    // 今あるメソッドはそのまま。
    /// この複製が受け持つ起動の鍵。起こす側が、列の受け口を複製した直後に 1 回だけ呼ぶ。
    /// 既定は何もしない。鍵が要る受け口だけが上書きし、トークごとの複製（`clone_box`）へ鍵を写す。
    fn bind_boot(&mut self, _boot: BootKey) {}
}

// areka-interface
/// 元になる受け口の列（機能が 1 つずつ登録する）。
#[derive(Resource, Default)]
pub struct ScriptCueSinks { /* Mutex<Vec<Box<dyn BootCueSink>>> */ }
impl ScriptCueSinks {
    pub fn register(&mut self, prototype: Box<dyn BootCueSink>);
    /// 起動 1 回ぶんの受け口。登録の順に `clone_box` し、`bind_boot` を呼んだ物を返す。
    pub fn for_boot(&self, boot: BootKey) -> Vec<Box<dyn BootCueSink>>;
}
```

- 機能は、元になる受け口を 1 つだけ登録する。受け口は機能の受け端への送り口を持ち、要求に起動の鍵を添えて送る。機能の受け端は、全部の席に 1 つである（アクターの受け箱と同じ形）。受け端を席ごとに作って預かり、席を据えるときに移す仕組み（`areka/src/seat_cues.rs:33-83`）は無くなる。
- areka-session の `runtime_boot::boot_runtime` は、起こすたびに鍵を振り、自分の受け口の後ろに `for_boot` の受け口を並べる。鍵は、実行系と一緒に返す。
- 鍵を渡す道は `bind_boot` だけである。トークの付帯情報（`TalkMeta`・`ScriptOrigin`）は、実行するゴーストの名前と置き場までで、起動を見分ける値を持たない（`areka-talk/src/meta.rs:13-23`）。
- 配送は、トークごとに受け口を `clone_box` で複製する。インストールと更新の受け口は、`Clone` を持たずに `clone_box` を自分で書いている（`areka/src/install/install_cue.rs`・`update/update_cue.rs`）。この `clone_box` が鍵も写す。配送は変えない。区切りを解く送り口を 1 回だけ渡して複製へ写す `bind_release_line` と同じ形である（`areka-ghost/src/sink.rs`）。
- 鍵を受けていない受け口が自分宛の指令を受けたら、`error!` を残して送らない。結線の誤りである。
- 登録が 0 件でも、areka-session は自分の受け口だけで起こせる（2.9 の、除く条件）。配送が受け口の `emit` を呼ぶのは、トレイトの箱を通した上の層の呼び出しに当たる。要件 6.1 は、受け口をこの決まりから除いている。
- 受け口の並び: 今は、インストールと更新が 9・10 番目、説明書と設定の窓が 6 番目の受け口の中に在る。置き換えた後は、どれも areka-session の受け口の後ろに並ぶ。重なりから後ろの受け口は、名前と第 1 引数で自分宛だけを拾い、文字の合図に頼らない（`runtime_boot.rs:66-67`）。並びが動いても、SHIORI と利用者から見た動きは変わらない。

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
- **出す・消す。** areka-input が番号を振り、`Show` を送って `Opening` の段へ進む。本体は組 `InputSlot::AfterCharWatch` で、`char_watch` が送った注文を同じ刻みに取り出す（土台を汲む系より前）。汲む系の後で取り出すと、土台がその刻みに終わったときの失敗の理由の語と、ツールチップを閉じてからメニューを開く順が、今と変わる。土台が使えなければ `Failed` を報告する。報告は土台を汲んだ後に送り、進み具合が変わったら次の刻みを起こす（今の `wake_on_change` と同じ時点）。土台を止めた後にも 1 回送る。送らないと、止めたことで終わったツールチップの報告が、今より 1 刻み遅れて届く。
- **線の作り方。** areka-input の登録の関数が 2 本の線を作り、`TooltipLines` を据え、注文の受信端を `NonSend` の資源 `TooltipOrdersRx` に置く。本体は自分の登録でそれを取り出す。印の資源が無いとき、areka-input は `Declined` も `Show` も送らない。本体が居ない World で、読まれない注文は溜まらない。

**Implementation Notes**
- Integration: `tooltip_turn.rs` の `TooltipTurn` から `port` の欄を消す。`show`・`hide` は送るだけになり、`progress` は「番号ごとに最後に届いた報告」を読む。届いていなければ `Opening` とする。
- 印は、土台を汲んだ直後の状態である。土台の状態は、帳簿が出来事を受けた時だけ変わる（`areka-reactor/src/ledger.rs:43-68`）。出来事を受けるのは汲む系なので、印は今の口と同じ値を答える。

### areka-runtime

#### layer_notice_drain

| Field | Detail |
|---|---|
| Intent | 取り出しの段を作り、回す |
| Requirements | 3.3, 3.4, 3.5, 5.2 |

**Contracts**: Batch [x]

```rust
/// 刻みの外の手続きが、戻る前に呼ぶ。刻みが走っている間と、取り出しの最中は、何もせずに戻る。
pub fn drain_layer_notices(world: &mut World);
/// 取り出しの段と、刻みの中の系を登録する。
pub(crate) fn register(world: &mut World);

// 刻みの中の系（どれも、済んでいない知らせが無ければ段を回さずに戻る）。
fn drain_at_tick_head(world: &mut World);   // Input・`drain_task_pool_commands` の前
pub fn drain_before_frame(world: &mut World); // Update・`frame_system` の前
fn drain_after_frame(world: &mut World);    // Update・`frame_system` の後
fn close_tick(world: &mut World);           // FrameFinalize・`note_tick_finished` を呼ぶ
```

**取り出しの中身**（4 つの入口が同じ関数を呼ぶ）: 済んでいない知らせが在る間、`LayerNoticeDrain` の段を回す。回した後に送った数が増えていなければ `settle` して終える。8 回回しても増え続けるなら、`error!(event = "layer_notice_drain_not_settled")` を残して抜ける。

**刻みの中の位置**

| 位置 | 系 | 処理する知らせ |
|---|---|---|
| `Input` の頭 | `drain_at_tick_head` | この刻みが始まる前から残っている知らせ（在れば誤り） |
| `Update` の `frame_system` の前 | `drain_before_frame` | `Input` と `ghost_quit_system` で送った知らせ |
| `Update` の `frame_system` の後 | `drain_after_frame` | `frame_system` で送った知らせ |

- areka-session は `ghost_quit_system` を `.before(drain_before_frame)` で登録する。areka-runtime は上の層の系を名指さない。
- wintf の 13 本の段の最初は `Input` で、その最初の系は `drain_task_pool_commands` である（`wintf/src/ecs/world/mod.rs:197-208`）。窓を作る閉包はこの系の中で走る。`drain_at_tick_head` は、この系の前に置く。

**刻みが走っているかの決め方**

- wintf は刻みの頭で、どの段より先に `FrameCount` を 1 進める（`wintf/src/ecs/world/mod.rs:597-599`）。`close_tick` は `FrameFinalize` で、その時の `FrameCount` を「終えた刻みの番号」として控える。
- 刻みが走っている ⇔ `FrameCount` が、終えた刻みの番号と違う。刻みの最初の系から真になり、`close_tick` の後は偽になる。`Input` の系の並びに頼らない。最初の刻みの前は、どちらも 0 なので偽である。`FrameCount` の無い World（テスト）では、いつも偽とする。
- 取り出しの最中かは、取り出しの中身が段を回す間だけ立てる旗で決める。

**守り**

1. **刻みの頭で、残りを誤りとして記録する。** `tell` は、済んでいない最初の知らせを送った時の `FrameCount` を控える。`drain_at_tick_head` は、その番号が今の `FrameCount` より前なら `error!(event = "layer_notice_left_undrained")` を数と番号つきで残し、続けて取り出す。前の番号の知らせが残るのは、次の 2 つの場合だけである。どちらも決まりを破った道なので、分けずに誤りとする。
   - 刻みの外で送り、取り出さずに戻った。
   - 前の刻みの、`frame_system` の後の取り出しより後で送った。
   - 番号が今の刻みと同じ知らせは、`Input` の中で `drain_at_tick_head` より先に走った系が送ったもので、誤りではない。そのまま取り出す。
   - 送った時の番号で見分けるので、`drain_at_tick_head` が `Input` の本当の先頭でなくても、誤って記録しない。「起こされたから回った刻み」と「残りが在る刻み」も、これで分かれる。刻みの頭で数だけを比べる形は、先に走った系が送った知らせを残りと数えてしまうので、取らない。
2. **刻みが走っている間の `drain_layer_notices` は、何もしない。** `on_taskbar_close` は窓の手続きからも、`Input` の系からも呼ばれる（`areka/src/reactor/icon_actions.rs:69`）。関数の末尾の呼び出しは、刻みの外では取り出し、刻みの中では何もせずに戻る。刻みの中で送った知らせは、同じ刻みの `frame_system` の前に処理される。取り出しの最中の呼び出しも、何もせずに戻る。受け手の中から呼んでも、段を入れ子で回さない。
3. **回し直しは 8 回まで。** 残った知らせは、次の刻みの頭で `layer_notice_left_undrained` と一緒に処理される。今の知らせの連なりは最長 2 段（待たせた切替を続けて起こす → 席を据える）である。

**刻みの外で送る手続き**（3.5）。どれも、戻る前に `drain_layer_notices` を呼ぶ。

| 手続き | 場所 | 呼ぶ位置 |
|---|---|---|
| 最初・復元・追加のゴーストを起こす | `areka/src/main.rs:286-297` | `boot_first_ghost`・`commit_ghost_windows`・`boot_restored`・`boot_extras` の後に 1 回 |
| `OnCloseRequest` | ゴーストの窓の `on_ghost_os_close`（差す所は `areka-session/src/app_exit.rs:382`）、タスクバーの窓の `on_taskbar_close`（`areka/src/taskbar_button.rs:149`） | 関数の末尾 |
| `OnSessionEnd` | 本体の `on_os_session_end`（ゴーストの窓とタスクバーの窓。今は `app_exit.rs:383`・`taskbar_button.rs:150`） | 終わる相の直後と、土台を止める前 |
| `OnFilesDropped` | `on_ghost_files_dropped`（`areka/src/file_drop.rs:32`） | 関数の末尾 |
| `OnKeyDown` | `on_ghost_key_down`（`areka/src/menu/shortcut.rs:110`） | 関数の末尾 |
| `OnIconicThumbnail` | `thumbnail::answer_thumbnail`（`areka/src/taskbar_button.rs:151`） | 関数の末尾 |
| Win32 のメニューを閉じた後 | `finish`（`areka/src/menu/trigger.rs`。`spawn_local` の仕事。項目の動作がその場で席を起こしうる） | `act` の後 |
| 終了の始まり | `begin_close`（呼び手は `areka-session/src/session_end.rs:107` と `areka/src/main.rs:314`） | 関数の末尾。呼び手は直さない |

- ポインタ・ドラッグ・ツールチップの関数（`OnPointer*`・`OnDrag*`・`OnTooltip`）は wintf の系が呼ぶので、取り出しを呼ばない。
- wintf の、World を借りて呼ぶ関数の型を足すときは、この表に足す。段 0 で数え直した結果は `research.md` 16.7 に在る。読むだけの `CursorQuery` はこの表に入れない。
- Idempotency: 済んでいない知らせが無ければ、段を回さずに戻る。

#### prepare_runtime

| Field | Detail |
|---|---|
| Intent | 結線を、実行系を起こす前と後に分け、起こすのは上の層が自分で呼ぶ |
| Requirements | 2.7, 5.1, 6.1 |

```rust
/// 今の `wire_runtime` の、`boot_runtime` を呼ぶ前まで。失敗は記録して `None`。
pub fn prepare_runtime(
    inputs: &RuntimeInputs,
    scopes: &[u32],
    author_dpi: AuthorDpi,
    shell: Option<&str>,
    default_surfaces: &DefaultSurfaces,
) -> Option<PreparedRuntime>;

pub struct PreparedRuntime { /* 非公開: CueSinkSources・seriko の取っ手・表示の受信端と資産ほか */ }
impl PreparedRuntime {
    /// 起こすときに複製する受け口の束。
    pub fn sources(&self) -> &CueSinkSources;
    /// 実行系が起きた後の残り（`RuntimeWiring` を組み、loop ticker を起こす）。
    pub fn finish(self, zorder_descript: Option<&str>) -> RuntimeOutcome;
}
```

- areka-session の `boot_wired` は、`prepare_runtime` → `runtime_boot::boot_runtime(world, inputs, prepared.sources(), kanade_stop, shell)` → `finish` の順に呼ぶ。前の 2 つのどちらかが失敗すれば `Err(BootWiringFailed)` を返す。
- `boot_runtime` が失敗したときは、`PreparedRuntime` を落とすだけにする。seriko の送り手が全部落ち、スレッドは今と同じに終わる。取っ手より先に送り手の束が落ちるように、欄を並べる。
- loop ticker 用と呼び手へ返す用の seriko の送り手は、`finish` の中で束から複製する。起こせなかったときに落とし忘れる送り手が無くなる。
- 実行系は areka-session が持ったままにするので、`RuntimeOutcome` から `ghost` と `wired` を消す。ほかの欄は変えない。
- `wire_runtime` と `BootRuntimeFn` は消す。記録の文と順は変えない（「wire 成立」は `finish` が出す）。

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
| 席の窓へ隠す印を付け外しする部分 | `areka-runtime/src/seat_hidden.rs` | `target: "areka_session::ghost_swap::windows"`（`ghost_swap_seat_kept_shown`） |

- 出所の名前は、移した先のモジュールに定数で 1 回書き、マクロの `target:` に渡す（5.4）。
- `finish_shell` と `finish_balloon` は、今と同じ順で同期に書く: シェルの層の付け替え → 読み直しかの判定 → 記憶の投函 → `OnShellChanged`。層の付け替えと記憶の投函を知らせにすると、イベントの送信より後になり、SHIORI がイベントの処理の中で古い値を読みうる。そのため知らせにしない（5.3）。
- 今の警告（`skin_shell_dir_not_set`・`skin_current_balloon_not_set`・`skin_memory_not_recorded`）は、同じ条件で同じ所に残る。

### areka-input

#### input_slot

| Field | Detail |
|---|---|
| Intent | 本体の系が入る `Input` の 3 つの位置を、系の組の名前で公開する |
| Requirements | 2.5, 5.2 |

```rust
/// 上の層の系が入る、`Input` の中の位置。
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum InputSlot {
    /// `char_watch` の後・`dispatch_pointer_events` の前（見張りが送ったツールチップの注文を取り出す）。
    AfterCharWatch,
    /// `dispatch_pointer_events` の後・入力の 3 つの系（選択の取り出し・枠の離脱・バルーンの離脱）の前。
    BeforeChoiceDrain,
    /// 入力の 3 つの系の後・areka-session の取り出しの系の前。
    AfterBalloonLeave,
}
/// 組の順を決める（入力の系の登録と一緒に 1 回）。
pub fn register_input_slots(world: &mut World);
```

- 今、本体の系は areka-session の登録の途中の 2 か所で登録される（`areka-session/src/ghost_session.rs:78-85`）。順を名前で決めていない系は、`dispatch_pointer_events` の後では登録の逆順で走る（測った順は `research.md` 16.8）。口を消して本体が後から登録すると、この順が動くので、今の走る順を組の名前で決める。
- 走る順は `char_watch` → `AfterCharWatch` → `dispatch_pointer_events` → `BeforeChoiceDrain` → `drain_choice_selections` → `clear_box_hover_on_leave` → `clear_balloon_hover_on_leave` → `AfterBalloonLeave` → areka-session の 6 つの系である。本体の窓を開く要求の取り出しは、6 つの系の `drain_change_requests` と `drain_readme_requests` の間に入る。
- `AfterCharWatch` へ入れる系: `reactor::tooltip::take_orders`。
- `BeforeChoiceDrain` へ入れる系: `install::desk::drain`・`update::desk::drain`・`mcp::drain`・`reactor::desk::pump`・`drain_readme_loads`・`settings::collect_written`。組の中の順は、測った順（`research.md` 16.8）を名前で決める: `collect_written` → `pump` → `drain_readme_loads` → `mcp::drain` → `update::desk::drain` → `install::desk::drain`。各機能の登録が、1 つ前の系への `.after` を付ける。名前で決めていない順は登録の並びでは決まらず、制約の組み方で変わる（7.1 の実装で、組だけを付けると順が変わることを測って確かめた）。
- `AfterBalloonLeave` へ入れる系: `trigger::poll_menu_query`・`reactor_show::poll_menu_outcome`・`icon_actions::run`・`thumbnail::follow`。後の 3 つの `.after(ReactorPumped)` は、汲む系の入る `BeforeChoiceDrain` が先に走るので輪にならない。
- `startup_call::run` と `reset_pos_frame::poll_reset_raise` は、今と同じに組も順も付けない。
- ほかに、名前で決める順を 3 つ足す。`roots::desk::drain` に `.after(handle_deliveries)` と `.before(InputSlot::BeforeChoiceDrain)`、`os_notification::handle_deliveries` に `.before(InputSlot::BeforeChoiceDrain)`、areka-session の 6 つの系（`drain_other_ghost_lines`・`drain_call_requests`・`reload::drain`・`drain_switch_requests`・`drain_change_requests`・`drain_readme_requests`）に `.after(InputSlot::AfterBalloonLeave)` を付ける。どれも 7.1 で組んで、輪が無く、測った順になることを確かめた。6 つの系どうしも、この並びのとおりに `.after` で決める。同じ刻みに 2 つの要求（たとえば `\![call,ghost,X]` と `\![change,ghost,Y]`）が届くと、先に走った系の要求が通り、後の要求は断られうるので、順が変わると利用者に見える動きが変わる。

### areka-session

#### 終了の始まり

| Field | Detail |
|---|---|
| Intent | 終了の門が、上の層の片付けを呼び返さずに始まりを伝える |
| Requirements | 2.4, 3.5, 5.1, 6.1 |

```rust
pub fn register_gate(world: &mut World, name: &'static str, gate: Arc<WorkGate>);
pub fn begin_close(world: &mut World) -> ClosingWaits;
```

- `begin_close` は、門を閉じて記録した後、同じクレートの片付け 3 つ（読み直し・シェルとバルーンの切替・呼び出しの控え）を直接呼び、`tell(ExitStarted)` をして `drain_layer_notices` を呼んでから戻る。呼び手 2 つは直さない。
- 片付けの順は「areka-session → 本体」で、前の登記の順と同じである。それぞれが触る状態は重ならない。本体の片付けは、今と同じく `begin_close` が戻る前（終わる相より前）に済む。
- `main.rs:314` は `app.run()` が戻った後で、刻みは走っていない（`try_tick_world` は 13 本の段を最後の `FrameFinalize` まで続けて回す）。取り出しは実際に走る。
- `begin_close` は今と同じに、登記された門を表から取り出して閉じる。門が残っていなければ（OS のセッションの終了の後の `main` の 2 回目）、片付けも `ExitStarted` も行わずに戻る。片付けと知らせは今と同じく 1 回だけになる（5.7）。
- 門の登記は残す。`is_closing` は今と同じに読める。

#### 受け手の系と、登録

| Field | Detail |
|---|---|
| Intent | 自分宛の知らせを処理し、印を読んで断る・待たせる |
| Requirements | 3.2, 3.6, 3.10, 4.7, 4.9 |

- `drain_session_notices` が処理する知らせは 2 つ: `SkinPhaseEnded` → `reload::skin_phase_ended`、`SeatWindowsChanged` → `ghost_swap::windows::sync_seat`。
- `register_systems(world)` は引数を取らない。順に、状態の据え付け → 系の登録（areka-input の `register_input_slots` を含む。取り出しの 6 つの系は `InputSlot::AfterBalloonLeave` の後と決める） → 受け手の登録（areka-input のものを含む）を行う。
- 席を据えるときの結線の移しは、今の順を保つ: areka-input の `bind_pending_input` → 説明書の `bind_pending_readme` → `tell(SeatBound)`（今の `bind_seat` の位置。`areka-session/src/body_systems.rs:58-64`）。
- `end_session_from(world, budget) -> Option<SessionEndDone>` とする。`SessionEndDone` は `#[must_use]` で、`done(self)` が `os_session_end_done` を今の文と欄で記録する。`on_os_session_end` と `end_session_within` は消し、テストは `end_session_from` と `done` を使う。
- `attach_os_close_request` は `OnCloseRequest` だけを差す。`on_ghost_os_close` と `on_taskbar_close` は、末尾で `drain_layer_notices` を呼ぶ。
- 説明書の受け口 `ReadmeCueSink` は、外を開く綴り（ファイル・ブラウザほか）だけを送る。綴りの読み分けは 1 つの関数にして公開し、本体の受け口と分け合う（「台本の要求の受け端」の節）。

### areka

#### 受け手の系と登録

| Field | Detail |
|---|---|
| Intent | 本体の機能が、自分の系・受け口・席の消し方・知らせの受け手を登録する |
| Requirements | 2.5, 3.2, 3.10, 5.7 |

- `register_body(world)` を `register_systems(world)` の直後に呼ぶ。中身は、各機能の登録の関数を順に呼ぶことと、席の消し方 2 つ（`menu::forget_seat_menu`・`seat_cues::forget`）の登録と、ゴーストの窓へ `OnSessionEnd` を差す系の登録である。
- 本体の受け手は機能ごとに分ける（3.10）。各機能は、自分の受信端と取り出しの系を持ち、自分の登録の関数の中で `subscribe` する。`register_body` は、機能の受け手を 1 本にまとめて配らない。機能を足すときに直すのは、その機能のモジュールと、`register_body` の 1 行である。

| 機能 | 受ける知らせ | 処理（今の関数） | 回数 |
|---|---|---|---|
| メニュー（`menu/`） | `SeatWindowsChanged` | `attach_release_handlers` | 窓の増減 1 回につき 1 回 |
| | `RuntimeWired` | `wire_menu`・枠の登記 11 本 | 結線 1 回につき 1 回 |
| | `SeatBound` | `bind_pending_menu` | 席を据えるたびに 1 回 |
| 投げ込み（`file_drop.rs`） | `SeatWindowsChanged` | `attach_file_drop_receivers` | 窓の増減 1 回につき 1 回 |
| 近道（`menu/shortcut.rs`） | `SeatWindowsChanged` | `attach_shortcut_receivers` | 同じ |
| 台本の要求の席（`seat_cues.rs`） | `SeatBound` | 起動の鍵を席へ当てる | 席を据えるたびに 1 回 |
| 2 つの窓口の共通の受け手（`desk_notices.rs`） | `SwitchEnded` | `update::desk::on_switch_end` | 今と同じ |
| | `SeatSteady` | `install::desk::on_steady` → `update::desk::on_steady` | 今と同じ |
| インストール（`install/`） | `SwitchBootHeld` | `install::overwrite::run_between` | 待たせた切替 1 回につき 1 回 |
| インストール・更新 | `ExitStarted` | 各 `desk::discard_for_exit` | 終了の始まり 1 回につき 1 回 |
| OS の通知（`os_notification/`） | `ExitStarted` | `close` | 同じ |

- `SwitchEnded` と `SeatSteady` は、2 つの窓口で 1 つの受け手が処理する。機能ごとに受け手を分けると、インストールが頼む切替が更新の `OnUpdateResult` より先に kanade へ届き、`OnUpdateResult` が捨てられる（Risks 3・`research.md` 16.10）。順は「更新の切替の終わり → インストールの定常 → 更新の定常」で、今と同じである。機能ごとに分ける決まりの例外は、この 2 つの知らせだけとする。
- メニューの結線の預かりは、今と同じ 1 件のままにする。1 つの受け手の中では送った順に届くので、`RuntimeWired` → `SeatBound` の組が起動ごとに並ぶ。
- `run_between` は、印を取り下げ、「降ろした」を背景のスレッドへ返す。返せないとき（段が合わない・起動の文脈が無い）は、`resume_between` を呼んで続きを起こす。今は待たせずに起こす所で、同じ刻みの取り出しの中で起こすことになる。

#### 台本の要求の受け端

| Field | Detail |
|---|---|
| Intent | 全部の席の台本の要求を、機能ごとに 1 つの受け端で受け、起動の鍵から席へ当てる |
| Requirements | 2.5, 5.1, 5.4 |

```rust
// seat_cues.rs
/// 機能 1 つの受け端（全部の席に 1 つ）。
pub(crate) struct BootInbox<T> { /* 受信端・席が決まるのを待つ要求の列 */ }
/// 受け口と、メニューの選ぶ画面が持つ送り口。
pub(crate) struct BootSender<T> { /* 送り口・起動の鍵・鍵と席の対応表 */ }
/// 届いている要求を、席の順・席の中は届いた順に取り出す。席の決まっていない要求は残す。
pub(crate) fn take<T: 'static>(world: &mut World) -> Vec<(GhostSeatId, T)>;
```

- 受け端を持つ機能は 3 つ: インストール（`RawInstallRequest`）・更新（`RawUpdateRequest`）・窓を開く要求（説明書と設定の窓）。それぞれ、元になる受け口を `ScriptCueSinks` へ 1 つ登録する。
- **鍵と席の対応。** `seat_cues` は、自分の知らせの受信端で `SeatBound` を受け、席の今の鍵を対応表に置く。席を忘れるときは、席の消し方が消す。対応表は `Arc<Mutex<…>>` で、送り口と分け合う。受け端が全部の席に 1 つなので、席を据え直すか忘れた後の送り口が、今と同じに送れず警告を残すには、自分の鍵が閉じたかを送る側が知る必要が在る。鎖を持ったまま記録・送信・ほかの関数の呼び出しはしない。
- **遅れない取り出し。** `take` は、先に自分の知らせの受信端を読んで対応を新しくしてから、要求を席へ当てる。取り出しの段を待たないので、席を据えた刻みに届いている要求は、今と同じ刻みで窓口へ渡る。取り出しの段の受け手の系も、同じ関数で対応を新しくする。
- **席の決まっていない要求。** 起動の台本は、席を据える前に要求を送ることがある。鍵がどの席にも当たらず、今までに当てた鍵のどれよりも新しい要求は、届いた順のまま待たせる。`SeatBound` を読んだ `take` が、その場で渡す。起動は「起こす → 席を据える」を 1 つの同期の処理で終えるので、新しい鍵の要求は、今起こしている最中の起動のものである。
- **捨てる要求。** 席の鍵が替わるとき（据え直し）、前の鍵で残っている要求は捨て、今と同じ警告 `seat_cue_requests_dropped`（席・インストールの数・更新の数）を残す。席を据えずに終わった起動の要求（当てた鍵より古く、どの席にも当たらない）は、今と同じに記録を出さずに捨てる。
- **順。** 今は、席の順に、席の中は届いた順で取り出す（`seat_cues.rs:99-117`）。受け端が 1 つだと届いた順になるので、`take` が 1 回に取り出した分を席の順に安定に並べ替える。窓口へ渡る順は今と同じである。
- **メニューの送り口。** 送り口は、自分の鍵がどの席にも当たらず、当てた一番新しい鍵より新しくもないとき、閉じたとみなす。メニューの選ぶ画面は、席のインストールの送り口を持って背景のスレッドから注文を送る（`areka/src/install/desk.rs:267-269`）。置き換えた後の送り口は、席の今の鍵を添える。席を据え直すか忘れると、送り口は送れなくなり、今と同じ `install_pick_send_failed` になる。
- **説明書と設定の窓。** 本体の受け口 `WindowOpenCueSink`（`window_open_cue.rs`）が、引数なしの説明書の綴りと、設定の窓の綴りを受ける。綴りの読み分けは areka-session の関数（今の `ReadmeCueSink::emit` の読み分け。`areka-session/src/readme/readme_cue.rs`）を使う。引数つきの説明書の綴りの警告 `readme_cue_unsupported` と、送れなかったときの `readme_cue_send_failed` は、`target: "areka_session::readme::readme_cue"` を付けて出所を保つ。areka-session の受け口は、この 2 つの綴りを記録なしで読み飛ばす。担当外の記録 `readme_cue_skip` は、今と同じに areka-session の受け口だけが出す。
- 本体は `Input` の系（`drain_change_requests` の後・`drain_readme_requests` の前）で窓を開く要求を取り出し、`menu::readme_window::show_readme`・`settings::open_from_script` を呼ぶ。説明書の綴りと外を開く綴りが同じ刻みに届いたとき、取り出す系が分かれるので、2 つの処理の順は変わりうる（5.2）。`AfterBalloonLeave` の組に入れると、同じ刻みに切替や読み直しが届いたとき、前のゴーストの説明書や設定を開く。今は、席を据え直したら要求を捨てて警告を残し、読み直したら新しい置き場を開く。席を据え直すとき、窓を開く要求と外を開く要求の両方が残っていれば、警告 `readme_requests_dropped` は 2 行に分かれ、数の合計は変わらない。
- areka-session だけの World では、説明書と設定の窓の綴りを受ける物が無い。説明書を OS の関連付けで開く動きは、何もしない束の中身で、本番では走らない。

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
- インストールの窓口は、同じ所で `BootHold` も書く。預かりの段が「切替を頼んだ」（`Stage::Requested`）の間だけ、宛先のフォルダと頼んだ席（今の `requested_seat`。`areka/src/install/overwrite.rs:328-337`）を置く。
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
| `GhostSeats`（`SeatedSession` の表） | NonSend | areka-session | areka-session、areka |
| `GhostSeatCurrent` | Component | areka-session、areka-runtime（バルーンの決め） | 4 層 |
| `BootContext` | Resource | areka、areka-session | 4 層 |
| `GhostSeatMap<SwitchInFlight>`・`GhostSeatMap<ReloadInFlight>` | NonSend | areka-session、areka-runtime（済んだ印） | 4 層 |
| `SeatClosing` | Resource | areka-session | areka-input ほか |
| `SwapBoard` | Resource | areka-session と配送のスレッド | areka-runtime ほか |
| `LayerNoticeSubscribers` | Resource | 受け手の登録、送る層、取り出しを回す系 | 同じ |
| `ScriptCueSinks` | Resource | areka の各機能 | areka-session |
| `BusyMarks`・`BootHold`・`TooltipAvailability` | Resource | areka | areka-session・areka-input |
| `LastNameWords` | Resource | areka | areka-session、areka |
| `TooltipLines` | Resource | areka-input | areka |
| `FirstExit` | Resource | areka-runtime | areka |
| 機能ごとの `BootInbox<T>`・席の今の鍵の表 | NonSend | areka | areka |

## Error Handling

- 受け手の無い知らせは、誤りにしない（3.9）。
- 取り出しの段が 8 回回っても知らせが止まらないときは、`error!(event = "layer_notice_drain_not_settled")` を残して抜ける。
- 刻みの頭で、前の刻みより前に送った知らせが残っていたら、`error!(event = "layer_notice_left_undrained")` を残してから処理する。取り出しを忘れた道と、取り出しの後で送る系を、テストと実機の記録で見つけるための記録である。
- 鍵を受けていない受け口が自分宛の指令を受けたら、`error!` を残して送らない。
- 状態や印が World に無いとき、読む関数は「無い」ときの答え（`None`・偽・空・使えない）を返し、記録しない。据え忘れの記録 3 種は消す（5.5）。`tooltip_port_missing` は文書コメントだけに在り、記録としては出ていないので、コメントを消す。設定の窓を開く口の既定の記録 `settings_open_skipped`（`areka-session/src/body_systems.rs:48-55`）も、何もしない束と一緒に消える。本番では出ない記録である。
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
| `overwrite_between` で待たせる（`HOLDING`） | 4 | 切り替える席の切替先のフォルダと席で `BootHold` を置く |
| `stop_reactor` の順を記録する | 1 | 本体の `session_end_body` のテストへ移し、順を確かめる |
| `open_readme`・`open_settings` を記録する | 2 | 本体の受け口 `WindowOpenCueSink` のテストへ移す |
| 束をそのまま渡す・据える | 23 | 引数と据え付けを消す |
| 束の 1 口を直接呼ぶ | 5 | 降ろした関数を呼ぶ形にする |

- 束を据えずに World を組んでいるテストは、直さなくてよい。降ろした関数は、状態が無いときに今の `NO_BODY` と同じ答えを返す。
- `areka-runtime/src/session_hooks_test_support.rs` の 4 つの支え（`seated_sink`・`seat_sink`・`SeatedSeriko`・`SerikoWorld`）は、`SeatGhost` を席の表へ置く形に書き直し、`areka-runtime` のテストの支えに残す。
- areka-runtime と areka-input のテストは、areka-session に依存せずに状態を組める（6.6）。本体の `runtime_tests/` の 12 ファイルが呼ぶ `areka_session::hooks::install` は消える。
- セッションの読み口（`runtime`・`kanade` ほか）を呼ぶテストと、`GhostSeats` の `take`・`put` を直接呼ぶテストは、`seat_ghost` と、テストの支えの出し入れの関数に替える。
- 2 つの差し替え口を据えるテストは、areka-session（`ghost_session_scope_monitor_tests.rs:504-505`・`ghost_session_scope_rect_tests.rs:479,540`）と本体（`mcp/get_property_tests.rs:254,433`・`session_tests/ghost_session_scope_rect_boot_tests.rs:37,169`）に在る。本体は、テストの依存で areka-session の `test-support` を付けているので、書き方は変わらない。

### 消すテスト

実装の記録に、名前と理由を残す（5.11）。

| テスト | 場所 | 理由 |
|---|---|---|
| `escape_without_hooks_logs_and_still_requests_exit` | `areka-input/src/hooks_tests.rs:7` | 据え忘れの動き |
| `register_systems_installs_the_escape_hook` の、束が在ることの確かめ | `areka-session/src/app_exit_escape_tests.rs:157` | 束が在ることだけ（強制退避で窓が閉じる確かめは残す） |
| `register_systems_installs_body_systems`・`missing_body_systems_logs_and_answers_idle` | `areka/src/session_tests/body_systems_tests.rs:27,38` | 束が在ること・据え忘れの動き |
| `no_body_open_settings_only_records_a_debug_line`・`no_body_open_readme_hands_the_file_to_the_opener` | `areka-session/src/readme_tests.rs:397,412` | 何もしない束の中身 |
| `window_slots_sit_between_the_input_attachments` | `areka-session/src/body_systems_tests.rs:244` | 口を呼ぶ順（口の組み立て方）。本体の関数が差す部品の型は、areka-input の差し込みと重ならない（`areka/src/menu/mod.rs:406-427`・`areka-input/src/lib.rs:431-441`） |
| `boots_twice_in_one_process_without_double_registration` の、束が在ることの確かめ | `areka/src/session_tests/ghost_session_restart_tests.rs:471-475` | 束が在ることだけ |
| `menu_open_hook_…`・`the_seat_leaving_hook_…` の、`NO_BODY` の答えの確かめ | `hooks_seat_tests.rs:54`・`seat_closing_tests.rs:281` | 何もしない束の中身 |
| `begin_close_runs_registered_cleanup` | `areka-session/src/exit_wait_tests.rs:252` | 登記した片付けを呼ぶ形が無くなる（`ExitStarted` が届くテストに替える） |

### 形を直すテスト（期待する値は変えない）

- `menu_poll_and_after_input_sit_in_the_registration_order`（`body_systems_tests.rs:214`）: 口を呼んだ順の代わりに、組の位置を確かめる。areka-input のテストが、2 つの組に記録の系を 1 つずつ入れ、`dispatch_pointer_events` と入力の 3 つの系の前後に置いた記録の系と一緒に `Input` を 1 回回し、記録の並びを確かめる。本体のテストは、`register_systems` と `register_body` の後の `Input` の段が輪なしで組めること、自分の系が入れた組の位置で走ること、`handle_deliveries` が `BeforeChoiceDrain` の前・areka-session の 6 つの系が `AfterBalloonLeave` の後に走ることを確かめる。
- `busy_slots_are_asked_update_first`（同 `:104`）: 印を立てて、断りの語の優先（更新 → インストール）を確かめる。口を呼んだ順の記録はやめる。
- `registration_registers_one_seat_forgetter_per_seat_store`（同 `:194`）: areka-session だけの数を確かめる。本体の 2 つは本体のテストで確かめる。
- `body_slots_follow_the_boot_and_switch_order`（同 `:289`）: 起動と切替で届く知らせの列（`RuntimeWired`・`SeatBound`・`SeatSteady`・`SwitchEnded`・`SeatWindowsChanged`）と回数を確かめる。
- `hooks_scope_windows_tests.rs` の 3 本: 知らせを送って取り出しを回し、今と同じ結果（受け手が付く・入力の覚えが消える・重ねても害が無い）を確かめる。
- `areka/src/seat_cues_tests.rs` の 4 本（`:21,60,75,102`）: 受け口を鍵つきで複製し、`SeatBound` を送る形にする。期待（要求が起こした席に届く・忘れた席には届かない・据え直しがほかの席の要求に触らない・捨てた数の警告）は変えない。
- `session_end_deadline_body_tests.rs`: 字面で探す関数の名前を、新しい名前に替える。
- `log_history_tests.rs:752,776`: 型のモジュールの道から出所を求めている 2 行を、出所の文字列に替える。
- `an_unusable_or_starting_foundation_neither_asks_nor_shows_later`（`tooltip_turn_state_tests.rs:300`）: 口の代わりに印を置く。期待する記録は変えない。
- `areka/src/install/names_tests.rs` の、起こしたゴーストへ載せ直す確かめ: areka-session のテストへ移し、結線の後に置換語が sylphya へ載ることと、記録の出所を確かめる。

### 新しく足すテスト

- **areka-interface**: 受け手が 0 件の `tell` は何も起こさない。2 件の受け手に同じ順で届く。落ちた受信端は列から外れる。`ref_name` の 3 つの場合（名前が在る・無い・空の文字）。`BusyMarks` の立て下ろし。`ScriptCueSinks::for_boot` は登録の順に複製し、鍵を渡す。
- **areka-runtime（取り出し）**:
  - 受け手が処理の中で送った知らせも、同じ呼び出しの中で届ける。8 回で止めて記録する。
  - `register_frame_system` の後、`Input` と `Update` に 3 つの系が決めた位置で在る。
  - 刻みの外で送って取り出さずに刻みを回すと、`layer_notice_left_undrained` が 1 件出て、知らせは処理される。同じ刻みの `Input` で送った知らせでは出ない。
  - 刻みの中（`Input` の系）から `drain_layer_notices` を呼んでも段が回らず、知らせは `frame_system` の前に処理される。受け手の中から呼んでも入れ子にならない。
  - `frame_system` は、`Input` で送った知らせの受け手が書いた状態を読む。
- **areka-runtime（隠す印）**: 隠れている席へスコープの窓を足すと、同じ `frame_system` の中で窓が `WindowHidden` を持ち、「話すときに手前に出る」の相がその窓を選ばない。門の無い席は隠さない。
- **登録が受け手を据えること**（3.10）: areka-input・areka-session・本体の各機能のテストが、登録の関数を呼んだ World で `tell` → 取り出しを行い、自分の処理が 1 回走ったことを確かめる。
- **席のゴースト**（4.1・4.3）:
  - 表の道ごとに、道を通した後で seriko の送り手の受信端が切れていること（`try_recv` が `Disconnected`）を確かめる。実行系だけを外す道は、kanade が落ちて seriko が残ることを確かめる。
  - 席へ入れた後は、`GhostSeats` と席の表の両方に値が在る。取り出した後は、両方に無い。
- **置換語**（5.3）: 値を書いた後に起こしたゴーストの sylphya へ、結線の同じ処理の中で 2 つの語が載る。値が無ければ載せない。
- **台本の要求**:
  - 2 つの席を続けて起こしても、要求が起こした席に届く。
  - 席を据える前に送った要求は待ち、`SeatBound` の後の最初の取り出しで、届いた順に渡る。
  - 1 回の取り出しは、席の順・席の中は届いた順に並ぶ。
  - 受け口のトークごとの複製が鍵を引き継ぐ（インストール・更新・窓を開く要求の 3 つ）。
  - 説明書と設定の窓の綴りが、本体の受け口から 1 回だけ届く。引数つきの綴りの警告は、今の出所で 1 回だけ出る。
- **起こすのを待たせる条件**（5.13）: 2 つの席で、頼んだ席でない席が先に降ろし終えたとき、その席を待たせず、`SwitchBootHeld` も送らない。頼んだ席が降ろし終えたときは待たせる。切替先のフォルダが違う切替は待たせない。
- **本体**: OS のセッションの終了の受け手が、後始末 → 知らせの取り出し → 土台の停止 → 終わりの記録の順で、同じ予算で呼ぶ。終わる相で送った `SeatSteady` は、ゴーストを降ろす前に窓口へ届く。`SwitchBootHeld` を受けて返せないときに `resume_between` を呼ぶ。ゴーストの窓とタスクバーの窓の両方に、同じ受け手が付く。
- **終了の始まり**: `begin_close` が戻る時点で、受け手が `ExitStarted` を 1 回受け終えている。2 回目の `begin_close` では届かない。本体の 3 つの機能は、今ある `begin_close` のテストの期待を変えずに通る（テストの World は、各機能の登録の関数で受け手を据える）。
- **結線の分割**: `wire_tests.rs` の 3 本は、起点の無い根で `prepare_runtime` が `None` を返す形と、`prepared.sources()` へ台本を流して落とす形にする。期待する記録は変えない。
- **ツールチップ**: 印が `Starting`・`Unavailable` のとき、SHIORI へ聞かず、今と同じ理由の語で記録する。報告 `Failed` で `shell_tooltip_show_failed` を出す。番号の違う報告を読み捨てる。
- **差し替え口**: `crate-survey measure` の `hook_bundles` に、背骨の 4 クレートの束が 1 つも出ない。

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
| 0 | `crate-survey measure --out` で前の値を取る。対象の口を数え直し、置き換えの表を作る（2.1・2.10・2.11）。未完了の spec の一覧を作り直す（8.1）。走っているほかの spec との重なりを数える（10.3）。Risks の 1・2 と、刻みの外で World を借りて呼ばれる関数の型を確かめる | 文書だけ |
| 1 | `areka-interface` を作り、状態の型（席の決め・起動の文脈・予約・止まりかけ・読み直し・シェルとバルーンの型・終了の出所）を移す。`limits.toml` に `areka-interface` の行を足す | 型の道だけが変わる。束は残る |
| 2 | `layer_notice`・`layer_notice_drain`・`marks`・`last_name_words`・`cue_sinks` と、areka-ghost の `BootKey`・`bind_boot` を足す。使う所はまだ無い | 新しいテストだけが増える |
| 3 | セッションを `SeatGhost` と `SeatedSession` に分け、出し入れを 2 つの関数にまとめる。盤を移し、隠す印の付け外しを `seat_hidden` へ移す。`hold.rs`・`quit_app` ほかを areka-runtime へ移す。2 つの差し替え口を `test-support` の下へ移す。束の中身は、降ろした関数を呼ぶだけになる | 束は残るが、中身は 1 行ずつ |
| 4 | areka-runtime と areka-input の呼び出しを直接の読み書きと `tell` に替え、`SessionHooks` と `NO_BODY` を消す | `SessionHooks` が 0 |
| 5 | 強制退避を直接の呼び出しに替え、`InputHooks` を消す | `InputHooks` が 0 |
| 6 | 本体の登録・系の組・受け手・台本の要求の受け端・置換語・印・OS のセッションの終了の順を入れ、`BodySystems` を消す。起こすのを待たせる条件を 5.13 の形にする | `BodySystems` が 0 |
| 7 | ツールチップを印と注文と報告に替え、`TooltipPort` を消す | 口が 0 |
| 8 | コメント（9.1）・`Cargo.toml`（6.4・6.5）・`Cargo.lock` と `THIRD-PARTY-NOTICES.md`（6.7・`tools/test-all.ps1 -License`）・`limits.toml`・steering・未完了の spec の文書を直す。`crate-survey measure --baseline` と `gate` を回して報告する（7.1〜7.3・7.6）。`cargo doc` の解けないリンクを前と比べる（9.5） | 着地できる |

### 許す値の表に足す行

| metric | 鍵 | max |
|---|---|---|
| `hooks` | `crate` = areka・areka-session・areka-input・areka-runtime・areka-interface（5 行） | 0 |
| `reexports` | `crate = "areka-interface"`・`class = "all"` | 0 |
| `dep_edge` | `crate = "areka-interface"` から areka・areka-session・areka-input・areka-runtime へ、`kind` は `normal` と `dev`（8 行） | 0 |
| `dep_edge` | areka-input → areka-reactor、areka-session → areka-reactor、`kind` は `normal` と `dev`（4 行） | 0 |

- 今の測りでは、背骨の 4 クレートの口の束は 6 つである: 消す 4 つと、areka-session の差し替え口 2 つ（`crate-survey measure` の `hook_bundles`）。差し替え口を `test-support` の下へ移すと、`crate-survey` はテストに数えるので、areka-session の行も 0 で通る。本体は今も 0 である。
- 門は、自前のトレイトの箱と、`NonSend` の構造体が持つ関数を数えない（`doc/crate-survey.md` の「数えないもの」）。この 2 つの形で上の層を呼ぶ物が無いことは、タスクごとのレビューの確かめの項目に入れる。この設計で関数でない物を持つ列は、知らせの送り口の列と、受け口の列の 2 つだけである。
- `doc/crate-survey.md` の例の束の名前（`SessionHooks`）は、例として読める別の名前に替える。

### steering の直し

- `structure.md`: `areka-interface` の節を足す（置く物: 層の間の状態・印・知らせ・受け口の列の型と、その値を読み書きする関数。置かない物: 系の登録・ファイルの読み書き・窓の操作・スレッドの起動・ほかのクレートの型の再公開）。`:303`・`:305`・`:318`・`:347`・`:354`・`:364`・`:503` の、束と口の説明を着地した形に直す。`:343` の `wire_runtime` を分けた後の名前にする。背骨の 4 本の依存の一覧（`:326`・`:346`・`:357`・`:367`）に `areka-interface` を足す。
- `structure.md` の「Code Organization Principles」に、層の間のやり取りの決まりを 1 か所で書く（9.3）:
  - 下の層が上の層の値を使うときは、型を `areka-interface` に置く。
  - 上の層へ伝えるときは、知らせか印を使う。上の層を呼び返す口は足さない。
  - 下の層と同じクレートへは直接呼び、知らせにしない。同じフレームの後ろの相が読む状態と、SHIORI が読む値は、その場で書く。
  - 知らせを送る系は、`frame_system` の後の取り出しより前に置く。刻みの外で知らせを送りうる手続きは、戻る前に `drain_layer_notices` を呼ぶ。
  - テストだけが据える差し替え口は、`test-support` の下に置く。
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
| `tasktray-balloon`・`tasktray-ghost-icon` | `cue_sinks` の長さ | `ScriptCueSinks` へ、元になる受け口を登録する |
| `timer-raise-directives` | 席の消し方の数「13 から 14」 | 着地の後の数から 1 増やす |
| `file-watch-directives` | `GhostSeatForgetters` への登録・`overwrite_between` | 登録はそのまま。口の名前を直す |
| `balloon-link-hover` | `TooltipPort` の 4 口 | 印・注文・報告 |
| `currentghost-property-others`・`master-folder-resolve`・`property-catalog-lists` | `hooks.rs` の `set_shell_dir`・`set_current_balloon`・`reload_skin_applied` の中の処理 | areka-runtime の `frame/switch.rs` と `shell_memory.rs` |
| `double-boot-guard`・`dressup-change-events`・`overlap-offscreen-events`・`check-script-arg-checks`・`makoto-dll-host` | 束と口の名前 | 降ろした関数と知らせの名前 |
| `crate-tangle-src-folders` | `research.md` のファイルの数 | 消えたファイルを外す |

完了した spec の文書と `roadmap-history.md` は直さない（8.5）。

## Risks

残るのは、実装の中で確かめる点（1〜8）である。

| # | 危うい所 | 確かめ方 | 段 |
|---|---|---|---|
| 1 | `Input` で今ある席を据え直した刻みでは、`RuntimeWired`・`SeatBound` の処理が `frame_system` の前まで待つ。後ろで走る `icon_actions::run` → `open_from_tray` が、席の前のメニューの結線（`MenuWiring`）を読みうる（`research.md` 16.7） | メニューの受信端から知らせを取り出して処理する関数を 1 つ作り、取り出しの段の系と `open_from_tray` の先頭（`refusal` より前）の両方から呼ぶ。席を据え直した後、取り出しの前に `open_from_tray` を呼ぶと新しい結線で聞くことをテストで固定する | 6 |
| 2 | `SkinPhaseEnded` の処理が `frame_system` の後になる。同じ `frame_system` の後ろの相が、読み直しの印を読むと今と違う値になる | 調べた結果、読む相は無い（`research.md` 16.7）。印はその場で書かず、`reload::skin_phase_ended` の全部を `SkinPhaseEnded` の受け手で行う | 0 |
| 3 | インストールの受け手と更新の受け手が別の系になるので、`SwitchEnded` と `SeatSteady` が続けて届いたとき、「更新の切替の終わり → インストールの定常 → 更新の定常」の順が「インストールの定常 → 更新の切替の終わり → 更新の定常」になる | 7.3 で両方の順を流したところ、送る依頼の順が違い、`OnUpdateResult` が失われた。2 つの受け手を 1 つの系にまとめた | 6 |
| 4 | 送り手の落ちる時点がずれると、seriko のスレッドの終わりを待つ所が止まる | 道ごとのテスト（Testing Strategy） | 3 |
| 5 | OS のセッションの終了の受け手を差す所が、areka-session から本体へ動く。差し忘れると、ゴーストの窓が受けたときに後始末が走らない | 本体のテストで、ゴーストの窓とタスクバーの窓の両方に同じ関数が付くことを確かめる | 6 |
| 6 | 刻みの外で送った知らせは、次の刻みを 1 回起こす。今は起きない道で、刻みが 1 回増えうる | 刻みの数を固定しているテストを、取り出しを入れた段で通す。増えた道が在れば、その道の受け手が今も刻みを起こしているかを調べ、起こしていなければ報告する | 2・4 |
| 7 | `OnTooltip` の関数が、刻みの外から呼ばれることがあるか | `wintf/src/ecs/tooltip/system.rs:257-259` を呼ぶ所をたどる。刻みの外なら、取り出しを呼ぶ表に足す | 0 |
| 8 | 名前で順を決めていない `Input` の系は、`dispatch_pointer_events` の後では登録の逆順で走る（`research.md` 16.8）。本体が後から登録すると今の順が変わる | 組の位置は測った順に合わせる（input_slot の節）。7.1 で変える前と後の順を測り、組だけでは順が変わったので、順が要る所を全部名前で決めた。`Input` へ系を足すタスクは、順を名前で決めてから測り直す | 6 |

## Supporting References

- 調べと、選ばなかった案は `research.md` の 14 章と 15 章に書く。
- 記録の種別の決まり: `doc/ssp-mcp/log-convention.md`・`areka-session/src/log_history.rs:124`。
- アクターの規約: `areka-actor/src/lib.rs` の冒頭。
