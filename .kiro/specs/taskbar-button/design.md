# 技術設計: taskbar-button

## Overview

**目的**: areka が動いている間、タスクバーに areka のボタンをちょうど 1 つ出し、そのボタンの OS のメニューの「ウィンドウを閉じる」で、今の「すべて終了」と同じ正規の終了の道を通って areka を終える。

**利用者**: areka の利用者は、タスクバーで areka が動いていることを確かめ、キャラクターを見失ってもタスクバーから終えられる。開発者は、ボタンが 1 つであることと閉じる道を決定論テストで確かめる。

**変わること**: 本体の UI スレッドの World に、目に見えない wintf の窓（タスクバー用の窓）を 1 枚足す。ゴーストの窓には触らない。閉鎖要求の受け手を 1 つ足し、「すべて終了」の受け付けに残っていた穴 2 つ（送り先が無いときに記録を残さない・ゴーストの切り替えの「起動中のゴーストへ入れる一周」の待ちで閉じられなくなる）を塞ぐ。

### Goals
- タスクバー用の窓 1 枚を起動の最初の刻みで作り、`run()` が戻るときまで同じ窓のまま保つ（1.1〜1.7）。
- ボタンの絵は `areka.exe` の資源の組の 1 番（大小）、題名は「areka」（2.1・2.2）。窓は 0×0 で画面の画素を変えない（2.3）。
- タスクバー用の窓への閉鎖要求（「ウィンドウを閉じる」・`/F` なしの `taskkill`・「タスクの終了」）を `seat_closing::request_close_all` へ渡す（3.1〜3.7）。ゴーストの切り替えのどの段でも終わる（4.1〜4.4）。重なった要求は 1 回だけ受け付け、捨てた方を記録する（5.1〜5.5）。
- 決定論テストで、窓が 1 枚であること・閉じる道・窓の型を固定する（8.1〜8.3）。実機の確かめ 5 件をタスクに置く（8.4）。

### Non-Goals
- ボタンの縮小図とゴースト名の題名（`taskbar-thumbnail`）。ジャンプリストの「タスク」の欄。左クリックでキャラクターを前に出す動き。
- 通知領域のアイコン（`areka-reactor` が出している。触らない）。
- アプリの識別名（AppUserModelID）・二重起動の防止。
- ゴーストの窓の型（ツールウィンドウのまま）・終了の握手そのもの・右クリックのメニュー（`crates/areka/src/menu/`）。

## Boundary Commitments

### This Spec Owns
- タスクバー用の窓の宣言（印 `TaskbarButtonWindow`・題名・スタイルのビット・0×0 の位置と大きさ・閉鎖要求とセッションの終了の受け手の差し込み）と、作れた／作れなかった／壊れたの記録。
- ボタンのアイコン（資源の組の 1 番を窓の DPI の大小 2 寸法で読み、`WM_SETICON` を `PostMessageW` で付ける。窓の DPI が変わったら付け直す）。
- wintf の「前面を取らずに出す」印 `ShowWithoutActivation` と、`create_window` の出し方の選び（印があれば `SW_SHOWNA`、無ければ今の `SW_SHOW`）。
- タスクバー用の窓の閉鎖要求の受け手 `app_exit::on_taskbar_close`（「すべて終了」の道へ渡す・出どころの記録 `kind="taskbar"`）。
- `seat_closing::request_close_all` の 2 つの穴の塞ぎ:
  - 送り先の席が 1 つも無いとき、捨てたことを `close_all_duplicate`（`why="no_open_seat"`）で残す。
  - 切替の「降ろした後・起こす前」の席（生きた kanade が無い席）を、結線の無い席と同じ `close_unwired` で閉じる。
- 閉じた後に、切替の続き（`boot_target`）が次のゴーストを起こさない門 `seat_closing::boot_withheld_for_close` と、その呼び出し 1 か所。
- 本体の束縛の指示書 `crates/tool-bindings/src/areka.txt` への名前の追加と、`crates/areka/src/bindings.rs` の作り直し。

### Out of Boundary
- 終了の握手・`quit_app`・`ExitOrigin` の種類（新しい出所は足さない）・終了の記録の印の判定（`session_mark`）。
- ゴーストの窓への閉鎖要求の受け手 `on_ghost_os_close`（今のまま。`taskkill` で届く順によって、先に届いた席に `OnClose` が送られうる点も変えない）。
- wintf の窓の手続きの配送表（この設計では変えない。実機の確かめが外れたときの次の手としてだけ、案 C の口を挙げる）。窓の作りは、上の「前面を取らずに出す」印の 1 か所だけを変える。
- 縮小図の絵の受け渡し（`WM_DWMSENDICONICTHUMBNAIL`・`DWMWA_*`）と題名をゴースト名にすること。
- インストールの窓口（`crates/areka/src/install/`）の展開の止め方・名簿の書き戻し。
- `crates/areka/src/menu/`・`crates/areka-reactor/`・`Cargo.toml`・`Cargo.lock`・`thread_roles.rs`。

### Allowed Dependencies
- `wintf` の公開の口: `Window`・`WindowStyle`・`WindowPos`・`DpiSuggestedRectPolicy`・`OnCloseRequest`・`OnSessionEnd`・`WindowHandle`・`WindowCreationFailed`・`DPI`・`FrameFinalize`・新しく足す `ShowWithoutActivation`。
- `areka-session` の公開の口: `app_exit::{on_taskbar_close, quit_app}`・`session_end::on_os_session_end`・`seat_closing::request_close_all`・`ghost_seats_shutdown::lead_seat`。
- 本体の非公開の束縛（`mod bindings;`）: `LoadImageW`・`GetModuleHandleW`・`GetSystemMetricsForDpi`・`PostMessageW`（既存）と定数。
- 依存の向き: `areka`（本体）→ `areka-session` → `areka-placement`／`wintf`。`areka-session` は本体を知らない。新しいクレートの依存は足さない。

### 隣の spec との受け渡し
- `taskbar-thumbnail`（後続）: 同じ窓を `TaskbarButtonWindow` の印で引き、UI スレッドの World で縮小図の絵を渡す。窓は wintf の宣言の窓なので、後続は wintf に「窓に関数を差す部品」（`WM_DWMSENDICONICTHUMBNAIL` 用）を `OnCloseRequest` と同じ型で 1 つ足し、HWND に `DWMWA_FORCE_ICONIC_REPRESENTATION`・`DWMWA_HAS_ICONIC_BITMAP` を付ければ足りる。縮小図の大きさは知らせの引数で決まり、窓が 0×0 でも渡せる（Microsoft Learn `DwmSetIconicThumbnail`）。この spec は絵の口を先に作らない。
- `tasktray-icon`: 通知領域のアイコンは `areka-reactor` の reactor のスレッドの持ち主の窓（ツールウィンドウ）が出しており、この窓とは独立。どちらの持ち物も相手を使わずに成り立つので、着地の順を問わない。

### Revalidation Triggers
- `TaskbarButtonWindow` の印の名前・置き場、または窓を wintf の宣言の窓でなくすること（`taskbar-thumbnail` が同じ窓を引く前提が崩れる）。
- タスクバー用の窓のスタイルのビット・大きさ（`taskbar-thumbnail` の縮小図、Alt+Tab の見え方、実機の確かめの結果が変わる）。
- `request_close_all` の送り先の決め方・`close_unwired` の扱い・`boot_withheld_for_close` の条件（切替と終了の試験が依る）。
- 窓を作る時点（`main.rs` の呼び出しの位置）。
- wintf が窓に付ける既定（`compute_ex_style` の `WS_EX_NOREDIRECTIONBITMAP`・作った直後の `ShowWindow(SW_SHOW)`／`ShowWithoutActivation` の窓の `SW_SHOWNA`）の変更。

## Architecture

### Existing Architecture Analysis
- wintf の窓は「`Window`＋`WindowStyle`＋`WindowPos` を付けた entity」を宣言すると、次の刻みの `create_windows` が共有クラス `wintf-winmsg-executor` で作り、`ShowWindow(SW_SHOW)` で出す。`WM_CLOSE`・`WM_ENDSESSION` は entity の `OnCloseRequest`・`OnSessionEnd` の関数を World の借用中に呼ぶ（`ecs/window_proc/lifecycle.rs`）。
- `quit_app` が消すのは `GhostWindowMarker` の窓だけ、切替の `close_windows_for_restart` は席の窓だけ。印の無い窓は切替をまたいで生き、`WinApp::run()` が戻るときに登録表ごと `DestroyWindow` される。
- `window_pos_sync_system` は配置の幅か高さが 0 以下なら `WindowPos` を書き換えない。0×0 の窓の大きさはレイアウトに上書きされない。
- 窓の帯（`StayOnTop`）・重なりの鎖（`ZOrderChainPlan`）・クリック透過は、どれもゴーストの窓の印を鍵にする。印の無い窓はそこに入らない。
- 「すべて終了」の受け付け `seat_closing::request_close_all(world, seat, scope)` は、止まりかけでない席へ起きた順に `UserAll{scope}`（`OnCloseAll`・Reference0 は `user`）を送り、送り口の無い席は `close_unwired` で閉じる。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Main[main rs call sites] --> TaskbarButton[taskbar_button rs]
    TaskbarButton --> WintfWindow[wintf declared window]
    TaskbarButton --> Bindings[areka bindings]
    WintfWindow --> OsClose[OnCloseRequest]
    WintfWindow --> OsSessionEnd[OnSessionEnd]
    OsClose --> TaskbarClose[app_exit on_taskbar_close]
    OsSessionEnd --> SessionEnd[session_end on_os_session_end]
    TaskbarClose --> CloseAll[seat_closing request_close_all]
    CloseAll --> Handshake[existing close handshake]
    CloseAll --> Unwired[seat_closing close_unwired]
    Unwired --> QuitApp[app_exit quit_app]
    Handshake --> QuitApp
    BetweenBoot[ghost_switch_between boot_target] --> Guard[seat_closing boot_withheld_for_close]
```

**Architecture Integration**:
- 選んだ形: 案 A（wintf の宣言の窓を本体が 1 つ spawn する）。閉鎖要求・セッションの終了・窓の寿命・UI スレッドの World への入り口が wintf の既存の口で揃い、wintf にも本体にも新しい窓の手続きを足さずに済む。
- 境界: 窓の宣言とアイコンは本体の新しいファイル、閉鎖要求から終了の受け付けへの結線と穴の塞ぎは `areka-session`。本体は `areka-session` の公開の関数を窓に差すだけで、判定を持たない。
- 守る既存の型: 「窓に関数を差す部品」（`OnCloseRequest`・`OnSessionEnd`）、`Added<WindowHandle>` を捉えて HWND に触る系、`FrameFinalize` の段、`error!`＋続行の失敗の扱い。
- 新しい部品の理由: タスクバー用の窓（ボタンの持ち主）・受け手（「すべて終了」への結線）・門（閉じた後に起こさない）。それぞれ要件の 1・3・4 に 1 対 1 で対応する。
- steering: 描画は GPU のまま（この窓は何も描かない）・メッセージボックスを出さない・ログを残して続ける・束縛は crate ごとに非公開・`main.rs` は呼び出しだけ。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI ランタイム | wintf（ワークスペースの版） | タスクバー用の窓の作り・閉鎖要求とセッションの終了の配送・窓の寿命 | 印 `ShowWithoutActivation` と出し方の選び 1 か所を足す |
| ECS | bevy_ecs 0.20 | 印の部品・`Added<WindowHandle>`／`Added<WindowCreationFailed>` を捉える系 | 既存 |
| Win32 | 本体の非公開の束縛（windows-bindgen 0.103 で生成） | `LoadImageW`・`GetModuleHandleW`・`GetSystemMetricsForDpi`・`PostMessageW`（既存）・`WM_SETICON` ほか定数 | `areka.txt` に名前を足す。新しい依存なし |
| 資源 | `crates/areka/icon/icons.res` の `RT_GROUP_ICON` 1 番 | ボタンの絵（16〜256 の 8 寸法から OS が寸法に近い絵を選ぶ） | 番号は変えない |

## File Structure Plan

### Directory Structure
```
crates/areka/src/
├── taskbar_button.rs          # タスクバー用の窓の宣言・作れた／作れなかった／壊れたの記録・アイコン
└── taskbar_button_tests.rs    # 窓の宣言の型・1 枚であること・切替と終了で消えないことの決定論テスト

crates/areka-session/src/
└── seat_closing_taskbar_tests.rs  # タスクバー用の窓の閉鎖要求が「すべて終了」へ渡ること・重なり・切替の段ごとの扱い・起こさない門の決定論テスト
```

### Modified Files
- `crates/areka/src/main.rs` — `mod taskbar_button;` と呼び出し 2 行: `register_systems` の直後に `taskbar_button::install(world)`、`app.run()` の直後に `taskbar_button::note_after_run(world)`。（今 700 行 → 703 行前後）
- `crates/areka-session/src/app_exit.rs` — `pub fn on_taskbar_close(world, entity)` を `on_ghost_os_close` の隣に足す。`ExitOrigin::OsClose` の説明に「生きた kanade の無い席を閉じて終えたとき」を足す（語彙は変えない）。
- `crates/areka-session/src/seat_closing.rs` — `request_close_all` の 2 つの穴の塞ぎ・`pub(crate) fn boot_withheld_for_close`・兄弟の試験の `#[path]` の行。
- `crates/areka-session/src/ghost_switch_between.rs` — `boot_target` の頭で `boot_withheld_for_close` を見て、真なら記録して起こさずに戻る（1 か所）。ウェーブ C40 の触るファイルの表に無いが、C40 のほかの spec とは重ならず、設計討議で触ってよいと決めた。
- `crates/wintf/src/ecs/window/components.rs` — 印 `ShowWithoutActivation`（`Component`・中身なし・`///` の 1 行）を足し、`wintf::ecs` から出す。
- `crates/wintf/src/runtime/window_factory.rs` — `create_window` の `ShowWindow` の出し方を、entity が `ShowWithoutActivation` を持てば `SW_SHOWNA`、持たなければ今の `SW_SHOW` にする（選びは小さな純関数にして兄弟の試験で固定する）。どちらも wintf の語の見張り（`zorder_*`・`window_band.rs`）の名簿の外のファイル。
- `crates/tool-bindings/src/areka.txt` — 下の「束縛に足す名前」。
- `crates/areka/src/bindings.rs` — `cargo run -p tool-bindings -- areka` で作り直す（手で書かない）。
- `crates/areka/icon/README.md` — 資源の番号の表の注記「まだ読むコードは無い」を「組の 1 番はタスクバーのボタンのアイコンとして `taskbar_button.rs` が引く」に直す（組の 2 番の注記はそのまま）。
- 本体に足すソースファイルの数を数える層の検査があれば、その一覧と数の行（要件 8.5 の例外）。

**束縛に足す名前**（`areka.txt` の `--filter`）: `GetModuleHandleW`・`GetSystemMetricsForDpi`・`ICON_BIG`・`ICON_SMALL`・`IMAGE_ICON`・`LoadImageW`・`SM_CXICON`・`SM_CYICON`・`SM_CXSMICON`・`SM_CYSMICON`・`WM_SETICON`・`WS_EX_APPWINDOW`・`WS_EX_TOOLWINDOW`・`WS_EX_TOPMOST`（試験が「持たない」を確かめる）・`WS_MAXIMIZEBOX`・`WS_MINIMIZEBOX`・`WS_THICKFRAME`（試験が「持たない」を確かめる）・`WS_POPUP`・`WS_SYSMENU`。`LoadImageW` の旗の型が要れば `IMAGE_FLAGS` の使う変種だけ。lib の束縛の「使っていない名前の警告 0」の決まりに従い、`src` の単体の試験だけが使う名前は数と名を記録する。

## System Flows

### 閉鎖要求から終了まで

```mermaid
sequenceDiagram
    participant OS
    participant Win as TaskbarWindow
    participant Recv as on_taskbar_close
    participant Judge as request_close_all
    participant Seat as each seat
    participant Exit as quit_app
    OS->>Win: WM_CLOSE
    Win->>Recv: OnCloseRequest
    Recv->>Recv: info os_close_request kind taskbar
    alt no seat index or empty
        Recv->>Exit: OsClose
    else lead seat found
        Recv->>Judge: lead seat scope 0
        alt refused app ending or close all done
            Judge->>Judge: info close_all_duplicate
        else no open seat
            Judge->>Judge: info close_all_duplicate no_open_seat
        else open seats
            Judge->>Seat: live kanade gets UserAll
            Judge->>Seat: between ghosts seat goes close_unwired
        end
    end
    Seat->>Exit: last seat stopped KanadeStopped Quit
```

- 送る先の決め方（起きた順・止まりかけを除く・送り口の無い席は `close_unwired`）は今の `request_close_all` のまま。足すのは「生きた kanade の無い席」の腕と「送り先 0」の記録だけ。
- 最後の席が止まったら、今の `on_seat_stopped` → `quit_without_reservation` → `quit_app(KanadeStopped(Quit))` で終わる。新しい出所は足さない。

### ゴーストの切り替えの段ごとの扱い（要件 4）

| 段 | 窓 | 生きた kanade | 席の扱い（この設計の後） | 別れの台詞 | 終わりの出所 |
| --- | --- | --- | --- | --- | --- |
| 送り出し（`SendOff`） | 前のゴーストの窓 | 前のゴースト | 今のまま `UserAll` を送り、止まりかけに数える。届いた引き継ぎは `drop_switch_for_close` が捨てる | 前のゴースト | `KanadeStopped(…)` |
| 写し待ち（`CopyWait`） | 前のゴーストの窓 | 無い（席にセッションは在る） | 今のまま。送りは失敗の `warn!` で止まりかけに数え、`switch_copy::poll_seat` が `drop_switch_for_close` で止まりとして扱う | 無し | `KanadeStopped(…)` |
| 降ろした後・起こす前（`BetweenHold`＝展開の待ちを含む） | 0 枚 | 無い（席にセッションが無い） | **新**: `close_unwired(…, All)`。ほかに席が無ければ `quit_app(OsClose)`、在ればその席だけを降ろす。待たせた起こしは門で止まる | 無し | `OsClose` |
| 次のゴーストを起こした直後（窓に HWND が付く前を含む） | 0 枚〜 | 次のゴースト | 今のまま `UserAll` を送る（迎え入れの段の止まり `ghost_switch_target_quit`） | 次のゴースト | `KanadeStopped(…)` |

- 「生きた kanade の無い席」の判定は、**`GhostSeats` が据わっていて、その席のセッションが無く、その席に切替の予約（`switch_in_flight`）が在る**ときだけ真にする。セッションの無い席は切替の `take_down` から `boot_into` までの間にしか生まれないので、この 3 つの論理積で他の道（席の表だけを据えた今の試験の足場を含む）の振る舞いを変えない。
- 門 `boot_withheld_for_close(world, seat)` は、アプリの終わりの最中（`FirstExit` が在る・`SeatClosing.app_ending`）か、席の表が据わっていてその席が無い（降ろした）ときに真。`boot_target` は真なら `info!(event="ghost_switch_boot_withheld_for_close")` を残して起こさずに戻る。単独の席では `quit_app` の後に展開の終わりの知らせが同じ刻みや次の刻みで来ても起こさない（4.3）。複数の席では降ろした席を起こさない。
- 展開の途中で終えたときの書庫・返信端の始末は、今の `install::desk::discard_for_exit`（終了の門）に任せる。名簿はすでに切替先へ書き換わっており、書き戻さない（次の起動は切替先で始める・設計討議で決定）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 起動の段のうちにボタンを出す | TaskbarButton | `install`（`register_systems` の直後・最初の刻みで作る） | — |
| 1.2 | ボタンはちょうど 1 つ | TaskbarButton | `install` を `main` から 1 回・印 `TaskbarButtonWindow` | — |
| 1.3 | 切替の最中も出たまま | TaskbarButton | 印がゴーストの窓の印と別＝`close_windows_for_restart` が消さない | 切替の段の表 |
| 1.4 | ゴーストの窓は出さない | （変更なし） | `spawn.rs` の型と既存の試験 | — |
| 1.5 | 握手の間は出したまま | TaskbarButton | `quit_app` は `GhostWindowMarker` だけを消す | 閉鎖要求の流れ |
| 1.6 | 終わったら消す | TaskbarButton | `WinApp::run()` が戻るときに `DestroyWindow` | — |
| 1.7 | 出し直さない | TaskbarButton | 印の窓を消す道が `run()` の復帰のほかに無い | — |
| 2.1 | アプリ用のアイコンの組（大小） | TaskbarButton, Bindings | `attach_icon`（`LoadImageW` 2 寸法＋`WM_SETICON` 2 通） | — |
| 2.2 | 題名「areka」 | TaskbarButton | `Window { title: "areka" }` | — |
| 2.3 | 画面に描かない | TaskbarButton | 0×0・枠なしの `WS_POPUP`・`WS_EX_NOREDIRECTIONBITMAP`（wintf の既定） | — |
| 2.4 | 通知領域のアイコンは今のまま | （変更なし） | `areka-reactor` に触らない | — |
| 3.1 | OS のメニューを妨げない | TaskbarButton | `WS_SYSMENU`・右クリックの処理を足さない | 実機 ⑴ |
| 3.2 | 「すべて終了」の道 | TaskbarCloseReceiver | `on_taskbar_close` → `request_close_all(lead_seat, 0)` | 閉鎖要求の流れ |
| 3.3 | 握手の後に閉じる | TaskbarCloseReceiver | 受け手は窓を消さない（`OnCloseRequest` の契約） | 閉鎖要求の流れ |
| 3.4 | 1 体なら「終了」と同じ結果 | TaskbarCloseReceiver | 1 体の「終了」も `UserAll` を送る今の判定 | — |
| 3.5 | ほかの閉鎖要求も同じ道 | TaskbarCloseReceiver | `WM_CLOSE` の出どころを区別しない受け手 | 実機 ⑷ |
| 3.6 | 2 回目を捨てて記録 | CloseAllGaps | `refusal_all`（`close_all_duplicate`） | 閉鎖要求の流れ |
| 3.7 | 出どころつきの記録 | TaskbarCloseReceiver | `info!(event="os_close_request", kind="taskbar")` | — |
| 4.1 | どの段でも終わる | CloseAllGaps, BetweenBootGuard | 生きた kanade の無い席 → `close_unwired`・門 | 切替の段の表 |
| 4.2 | 生きたゴーストは台詞の後に終える | （今の道） | `UserAll` を送る腕 | 切替の段の表 |
| 4.3 | 生きたゴーストがいなければ台詞なし・次を起こさない | CloseAllGaps, BetweenBootGuard | `close_unwired`・`boot_withheld_for_close` | 切替の段の表 |
| 4.4 | 次の起動で正規の終了 | CloseAllGaps | 出所は `OsClose` か `KanadeStopped(Quit)`（どちらも印を消す） | — |
| 5.1 | 重なっても 1 回 | CloseAllGaps | 席ごとの止まりかけの印・`FirstExit` の 1 度書き・`refusal`／`refusal_all` | 閉鎖要求の流れ |
| 5.2 | 捨てた方を記録 | CloseAllGaps | `close_all_duplicate`（`why` に `no_open_seat` を足す）・`close_request_duplicate` | — |
| 5.3 | セッションの終了は今と同じ | TaskbarButton | `OnSessionEnd(on_os_session_end)`・`SessionEnded` の印で 2 通目以降を捨てる | — |
| 5.4 | 窓 0 枚の間のセッションの終了 | TaskbarButton | タスクバー用の窓が切替をまたいで受ける | — |
| 5.5 | メニューの終了の後の「ウィンドウを閉じる」 | CloseAllGaps | `refusal_all`・送り先 0 の記録 | — |
| 6.1 | 左クリックで目に見える窓を出さない | TaskbarButton | 0×0・枠なし | 実機 ⑵ |
| 6.2 | 前後の並びを変えない | TaskbarButton | 持ち主の無い独立の窓・帯と鎖に入らない | 実機 ⑵ |
| 6.3 | キャラクターを前に出さない | TaskbarButton | 活性化の処理を足さない | — |
| 6.4 | Alt+Tab で変化を起こさない | TaskbarButton | 0×0・一覧に 1 項目は許す | 実機 ⑵ |
| 6.5 | ゴーストの窓の操作は今のまま | TaskbarButton | 0×0 で何も覆わない | — |
| 6.6 | 古い窓のメニューで広がらない | TaskbarButton | `WS_MAXIMIZEBOX`・`WS_MINIMIZEBOX`・`WS_THICKFRAME` を付けない | 実機 ⑸ |
| 7.1 | 作れなくても続ける・原因を記録 | TaskbarButton | wintf の `WindowCreationFailed`＋`error!(taskbar_button_create_failed)` | — |
| 7.2 | アイコンを付けられなくてもボタンは出す | TaskbarButton | `warn!(taskbar_button_icon_failed)`・付けずに続ける | — |
| 7.3 | メッセージボックスを出さない | TaskbarButton | 記録だけ | — |
| 7.4 | 作った・壊したの記録 | TaskbarButton | `info!(taskbar_button_created)`・`info!(taskbar_button_destroyed)` | — |
| 8.1 | 窓 1 枚の決定論テスト | Tests | `taskbar_button_tests.rs` | — |
| 8.2 | 閉じる道の決定論テスト | Tests | `seat_closing_taskbar_tests.rs` | — |
| 8.3 | 窓の型の決定論テスト | Tests | `taskbar_button_tests.rs`・既存の `spawn_zorder_pair_deferred_tests.rs` を緑のまま | — |
| 8.4 | 実機の確かめ 5 件 | （実装のタスク） | Testing Strategy の「実機の確かめ」の表 | — |
| 8.5 | 既存のテストを書き換えない | 全体 | 生きた kanade の無い席の判定を 3 つの論理積に絞る・同期の送信を使わない | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| TaskbarButton | 本体（`crates/areka`） | タスクバー用の窓の宣言・アイコン・記録 | 1.1〜1.7, 2.1〜2.4, 5.3, 5.4, 6.1〜6.6, 7.1〜7.4 | wintf の宣言の窓（P0）・本体の束縛（P1） | Service, State |
| TaskbarCloseReceiver | `areka-session`（`app_exit.rs`） | 閉鎖要求を「すべて終了」へ渡す | 3.2〜3.5, 3.7 | `request_close_all`（P0）・`lead_seat`（P0） | Service |
| CloseAllGaps | `areka-session`（`seat_closing.rs`） | 送り先 0 の記録・生きた kanade の無い席の閉じ方・起こさない門 | 3.6, 4.1, 4.3, 4.4, 5.1, 5.2, 5.5 | `GhostSeats`・`switch_in_flight`（P0） | Service |
| BetweenBootGuard | `areka-session`（`ghost_switch_between.rs`） | 閉じた後に切替の続きが起こさない | 4.1, 4.3 | `boot_withheld_for_close`（P0） | — |
| Bindings | `tool-bindings`／本体 | 足す Win32 の名前の生成 | 2.1, 8.3 | windows-bindgen 0.103（P0） | — |
| Tests | 各兄弟の試験 | 決定論の固定 | 8.1〜8.3, 8.5 | 既存の席の試験の足場（P1） | — |

### 本体

#### TaskbarButton

| Field | Detail |
|-------|--------|
| Intent | 目に見えないタスクバー用の窓を 1 枚宣言し、アイコンを付け、作れた／作れなかった／壊れたを記録する |
| Requirements | 1.1, 1.2, 1.3, 1.5, 1.6, 1.7, 2.1, 2.2, 2.3, 3.1, 5.3, 5.4, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 7.1, 7.2, 7.3, 7.4 |

**Responsibilities & Constraints**
- `install` は World に印 `TaskbarButtonWindow` の entity を 1 つ spawn し、系 `on_taskbar_window_events` を `FrameFinalize` に足す。`main` から 1 回だけ呼ぶ（2 回目の呼び出しの守りは持たない。1 回であることは呼び出しの位置と試験で固定する）。
- 窓の宣言（spawn する部品）:

| 部品 | 値 | 理由 |
| --- | --- | --- |
| `Name` | `"Taskbar-Button-Window"` | 記録の entity 名 |
| `TaskbarButtonWindow` | 印 | 後続の `taskbar-thumbnail` と試験が引く鍵 |
| `Window` | `title: "areka"`, `parent: None` | 題名の固定（2.2）・持ち主の無い窓（ボタンが出る条件） |
| `WindowStyle.style` | `WS_POPUP \| WS_SYSMENU` | 枠なし。`WS_VISIBLE` は持たせない（生成の後に型で立つと表示の切り替わりが起きず、シェルがボタンを出さないことがある。表示は wintf の `ShowWindow(SW_SHOWNA)`）。`WS_SYSMENU` が無いとボタンにアイコンが付かず「閉じる」が出ない恐れ。最小化・最大化・大きさ変えの箱と枠は付けない（6.6） |
| `WindowStyle.ex_style` | `WS_EX_APPWINDOW` | タスクバーに出る種類であることを明示（8.3）。`WS_EX_TOOLWINDOW`・`WS_EX_TOPMOST` は付けない。wintf が作るときに `WS_EX_NOREDIRECTIONBITMAP` を足す |
| `WindowPos` | 位置 (0,0)・大きさ 0×0 | 画素を変えず何も覆わない（2.3・6.5）。配置の幅と高さが 0 なので `window_pos_sync_system` は書き換えない |
| `DpiSuggestedRectPolicy::ExternalAuthority` | — | 画面の倍率が変わっても OS の提案の矩形へ広げない |
| `ShowWithoutActivation` | 印 | 作った直後に前面を取らない（`SW_SHOWNA`）。起動の直後の前面は今どおりゴーストの窓が決める。作る順（archetype の並び）に左右されない |
| `OnCloseRequest` | `areka_session::app_exit::on_taskbar_close` | 3.2・3.5 |
| `OnSessionEnd` | `areka_session::session_end::on_os_session_end` | 5.3・5.4 |

- 系 `on_taskbar_window_events`（`FrameFinalize`）:
  - `(With<TaskbarButtonWindow>, Added<WindowHandle>)`: `info!(event="taskbar_button_created", hwnd=…)` を残し、アイコンを付ける（`attach_icon`）。
  - `(With<TaskbarButtonWindow>, With<WindowHandle>, Changed<DPI>)`（`Added<WindowHandle>` の刻みを除く）: 窓の DPI が変わったら、その DPI でアイコンを付け直す（`attach_icon`）。
  - `(With<TaskbarButtonWindow>, Added<WindowCreationFailed>)`: `error!(event="taskbar_button_create_failed", entity=…)` を残す。原因の値は直前の wintf の `error!`（「ライブラリウィンドウ生成に失敗」・`error=?e`）が持つ。ボタン無しで続ける（7.1・7.3）。wintf の印が毎刻みの作り直しを止める。
- `attach_icon(hwnd, dpi)`: `GetModuleHandleW(None)` の資源から組の 1 番を `LoadImageW(…, IMAGE_ICON, cx, cy, 0)` で 2 回読む（大＝`GetSystemMetricsForDpi(SM_CXICON/SM_CYICON, dpi)`、小＝`SM_CXSMICON/SM_CYSMICON`）。`dpi` は `WindowHandle::get_dpi()`。読めた方を `PostMessageW(hwnd, WM_SETICON, ICON_BIG|ICON_SMALL, hicon)` で付ける。読めない・送れないときは `warn!(event="taskbar_button_icon_failed", size="big"|"small", error=…)` を残して付けずに続ける（7.2）。
  - 同期の送信（`SendMessageW`）は使わない（同期の送信の見張りの許可表に触れない・8.5）。`WM_SETICON` の戻り値（前のアイコン）は初めての付けなので無く、`PostMessageW` で失うものは無い。
  - 読んだアイコンの取っ手は、DPI ごとに 1 組を印の entity の部品（DPI を鍵にした小さな表）に覚え、同じ DPI に戻ったときは読み直さない。壊す呼び出しは持たない（`PostMessageW` は前のアイコンを返さず、届く前に壊すと窓が壊れた取っ手を持ちうるため。数は使った DPI の数で頭打ちになり、プロセスの終わりに OS が回収する）。
- `note_after_run(world)`: `run()` の後に呼び、印の entity が `WindowHandle` を持っていれば `info!(event="taskbar_button_destroyed", hwnd=…)` を残す（窓は `run()` が戻る前に壊している・7.4）。
- 描画の資源: wintf の窓として、合成の受け口（`DesktopWindowTarget`）と根の Visual が 1 組作られる。中身は無く、刻みごとの仕事は増えない（`Added<…>` の系 1 本だけ）。CPU で描く処理は足さない。

**Dependencies**
- Inbound: `main.rs` — `install`・`note_after_run` の呼び出し（P0）
- Outbound: `areka_session::app_exit::on_taskbar_close`・`areka_session::session_end::on_os_session_end` — 窓に差す関数（P0）
- External: wintf の宣言の窓・本体の束縛（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// タスクバーのボタンの持ち主の窓の印（areka 全体で 1 つ）。
#[derive(Component)]
pub(crate) struct TaskbarButtonWindow;

/// タスクバー用の窓を 1 枚宣言し、作れた・作れなかったときの系を登録する。
pub(crate) fn install(world: &mut World);

/// `run()` の後に、壊したタスクバー用の窓を記録する。
pub(crate) fn note_after_run(world: &mut World);

/// 宣言する部品一式（試験が型を確かめる）。
fn window_bundle() -> impl Bundle;
```
- 事前条件: `install` は `WinApp` を作り `register_systems` を呼んだ後（`Schedules` が在る）。
- 事後条件: `TaskbarButtonWindow` の entity がちょうど 1 つ在る。HWND は次の刻みの `create_windows` で付く。
- 不変条件: この印の entity を消す道は持たない（`quit_app`・`close_windows_for_restart` の標的にならない）。

##### State Management
- 状態は entity の部品だけ（印・`WindowHandle`・`WindowCreationFailed`）。プロセスで 1 つ。UI スレッドの World の中だけで読み書きする。

**Implementation Notes**
- Integration: `main.rs` の `ghost_session::register_systems(...)` の直後（`prepare_ghost_windows` より前）に `install`。ゴーストの窓より先に spawn するので、最初の刻みで先に作られる見込み（前後は要件で問わない）。`app.run()` の直後（`mcp::close` の前後どちらでも可）に `note_after_run`。
- Validation: `taskbar_button_tests.rs`（下の Testing Strategy）。
- Risks: ボタンの左クリックの後は、前面が見えない窓へ移る（OS の振る舞い・要件 6.2・6.4 の範囲で許す）。その間の Alt+F4 は「ウィンドウを閉じる」と同じ「すべて終了」になる。起動の直後に前面を取らないことは `ShowWithoutActivation` で決め、実機 ⑵ で確かめる。

### 終了の受け付け（`areka-session`）

#### TaskbarCloseReceiver

| Field | Detail |
|-------|--------|
| Intent | タスクバー用の窓への閉鎖要求を、出どころを記録して「すべて終了」の受け付けへ渡す |
| Requirements | 3.2, 3.3, 3.4, 3.5, 3.7 |

**Responsibilities & Constraints**
- `info!(event="os_close_request", kind="taskbar", seat=…)` を残す（`on_ghost_os_close` の `kind="ghost"` と同じ語彙）。
- 席は `ghost_seats_shutdown::lead_seat(world)`、スコープは 0。`request_close_all(world, seat, 0)` へ渡す。重なりの判定・捨てた記録は `request_close_all` に任せる。
- `lead_seat` が無い（席の表が無いか空）なら、別れの台詞を流す相手がいないので `quit_app(world, ExitOrigin::OsClose)` で直ちに終える。
- 窓は消さない。World の借用中に呼ばれる（wintf の契約）。

##### Service Interface
```rust
/// タスクバー用の窓への OS の閉鎖要求（「ウィンドウを閉じる」・`taskkill`・「タスクの終了」）の受け手。
pub fn on_taskbar_close(world: &mut World, entity: Entity);
```
- 事前条件: なし（席の表・判定の資源が無くても終える）。
- 事後条件: 「すべて終了」を受け付けたか、重なりとして捨てて記録したか、`quit_app` を呼んだかのどれか 1 つ。

#### CloseAllGaps

| Field | Detail |
|-------|--------|
| Intent | 「すべて終了」の受け付けの穴を塞ぎ、閉じた後に切替が次のゴーストを起こさない門を出す |
| Requirements | 3.6, 4.1, 4.3, 4.4, 5.1, 5.2, 5.5 |

**Responsibilities & Constraints**
- `request_close_all` の送り先を決めた後、送り先が 0 なら `info!(event="close_all_duplicate", why="no_open_seat", …)` を残す（今は記録なし）。`all` の印を立てる今の振る舞いは変えない。
- 送り先のうち「生きた kanade の無い席」（`GhostSeats` が在り・その席のセッションが無く・その席に切替の予約が在る）は、送り口の有無より先に `close_unwired(world, target, scope, CloseScope::All)` へ回す。記録は今の `close_unwired`（`all=true`）。
- `boot_withheld_for_close` は `app_ending(world) || (席の表 GhostSeatIndex が据わっていて、その席が無い)` を返す。席の表が据わっていない足場（今の切替の試験）では偽のまま。
- 送り口が在るのに送りが届かない今の `send` の振る舞い（`warn!` だけで真を返す）は変えない（写し待ちの段は今の `switch_copy::poll_seat` が終わらせる）。

##### Service Interface
```rust
/// 切替の続きが、閉じた後の席を起こさないか（アプリの終わりの最中・席を降ろした後なら真）。
pub(crate) fn boot_withheld_for_close(world: &World, seat: GhostSeatId) -> bool;

// 私有: 生きた kanade の無い切替の途中の席か。
fn between_ghosts(world: &World, seat: GhostSeatId) -> bool;
```

#### BetweenBootGuard
- `ghost_switch_between.rs` の `boot_target` の頭で `crate::seat_closing::boot_withheld_for_close(world, plan.seat)` を見る。真なら `info!(event="ghost_switch_boot_withheld_for_close", seat=…, ghost=plan.name)` を残して戻る（`boot_into` を呼ばない）。要件 4.1・4.3。
- 単独の席: `quit_app(OsClose)` の後に展開の終わり（`resume_between`）が来ても起こさない。複数の席: 降ろした席の待たせた起こしを捨てる。

## Error Handling

### Error Strategy
- 失敗はどれもログに残して動き続ける。メッセージボックスや別の窓は出さない（7.3）。

| 失敗 | 振る舞い | 記録 |
| --- | --- | --- |
| タスクバー用の窓を作れない | ボタン無しでゴーストを動かし続ける。作り直しは wintf の印が止める | wintf の `error!`（原因つき）＋ `error!(taskbar_button_create_failed)` |
| アイコンを読めない・付けられない | アイコン無し（OS の既定の絵）でボタンを出す | `warn!(taskbar_button_icon_failed, size, error)` |
| 閉鎖要求が重なる | 後の方を捨てる | `close_all_duplicate`／`close_request_duplicate` |
| 席の表が無い・空 | 直ちに終える | `os_close_request` の後に `app_exit`（`origin=OsClose`） |
| 閉じた後に切替の続きが来る | 起こさない | `ghost_switch_boot_withheld_for_close` |

### Monitoring
- 記録の語: `taskbar_button_created`・`taskbar_button_create_failed`・`taskbar_button_icon_failed`・`taskbar_button_destroyed`・`os_close_request`（`kind="taskbar"`）・`close_all_duplicate`（`why="no_open_seat"` を足す）・`ghost_switch_boot_withheld_for_close`。`steering/logging.md` の水準に従う。
- タスクバー用の窓は `run()` が戻るときに登録表ごと壊されるので、以後は終了のたびに wintf の `windows remained open` の info 行が出る。異常として数える道具や試験は無い（検証で確かめ済み）。

## Testing Strategy

### 単体テスト（`crates/areka/src/taskbar_button_tests.rs`）
1. `window_bundle` の型: `ShowWithoutActivation` を持つ・題名「areka」・親なし・型がちょうど `WS_POPUP|WS_SYSMENU`（`WS_VISIBLE` を持たない）で `WS_MINIMIZEBOX`・`WS_MAXIMIZEBOX`・`WS_THICKFRAME` を持たない・`WS_EX_APPWINDOW` を持ち `WS_EX_TOOLWINDOW`・`WS_EX_TOPMOST` を持たない・`WindowPos` が 0×0・`OnCloseRequest` と `OnSessionEnd` が `on_taskbar_close`・`on_os_session_end` を指す（8.3・2.2・2.3・6.6）。
2. `install` の後に印の entity がちょうど 1 つ（8.1・1.2）。
3. ゴーストの窓（`GhostWindowMarker`）を 2 席ぶん置いた World で、`close_windows_for_restart`（切替の窓の閉じ）と `quit_app` の後も印の entity が 1 つ残り、ゴーストの窓は消える（8.1・1.3・1.5・1.7）。
4. 窓の型の試験はゴーストの窓の既存の試験（`spawn_zorder_pair_deferred_tests.rs`・`spawn_assembly_tests.rs`）を書き換えずに緑のまま（8.3・8.5）。
5. DPI ごとのアイコンの表: 同じ DPI に戻ったときに読み直さないこと、DPI の変化で付け直しが走ること（Win32 を呼ぶ部分は関数を差し替えて数える）（2.1）。

### 単体テスト（wintf の兄弟の試験）
1. 出し方の選び: `ShowWithoutActivation` があれば `SW_SHOWNA`、無ければ `SW_SHOW`（今のほかの窓の振る舞いは変わらない）。

### 結合テスト（`crates/areka-session/src/seat_closing_taskbar_tests.rs`・既存の席の試験の足場を使う）
1. 席 1 つ: `on_taskbar_close` で `UserAll{scope:0}` がちょうど 1 通・`os_close_request` の `kind="taskbar"`・`close_request_accepted`（3.2・3.4・3.7）。席 2 つ: 両方へ 1 通ずつ（3.2）。
2. 重なり: 2 回目の `on_taskbar_close` は送らず `close_all_duplicate`（3.6）。メニューの「終了」（席 1 つ）の後は送らず `close_all_duplicate`（`why="no_open_seat"`）（5.5）。席 2 つで席 A をメニューの「終了」で閉じている最中の `on_taskbar_close` は、席 A へ重ねて送らず（`User` の 1 通だけ）、席 B へ `UserAll` を 1 通送る（5.5）。「すべて終了」の後は `why="close_all"`（5.5）。ゴーストの窓の閉鎖要求とタスクバーの閉鎖要求を両方の順で当て、各席への送りが 1 通（5.1・5.2）。
3. 切替の段: 降ろした後・起こす前（`GhostSeats` にセッション無し＋予約あり）の席 1 つで `quit_app(OsClose)`・`FirstExit` が `OsClose`・送り 0（4.1・4.3・4.4）。同じ段の席＋生きた席の 2 つで、生きた席へ `UserAll`・降ろす席は `close_unwired`（4.2・4.3）。迎え入れの段では次のゴーストへ `UserAll`（4.2）。
4. 門: `quit_app` の後と、席を降ろした後で `boot_withheld_for_close` が真・`resume_between` が `boot_into` を呼ばず `ghost_switch_boot_withheld_for_close` を残す。閉じていない席では偽で今どおり起こす（4.3）。
5. 席の表が空: `quit_app(OsClose)`（4.1）。セッションの終了: タスクバー用の窓とゴーストの窓の両方に `on_os_session_end` を当てても後始末は 1 回（`SessionEnded`）（5.3・5.4）。

### 実機の確かめ（要件 8.4・実装のタスクに置く・Windows 11）

| # | 確かめること | 決めること | 外れたときの次の手 |
| --- | --- | --- | --- |
| ⑴ | 見えない窓のボタンの右クリックに「ウィンドウを閉じる」が出て、選ぶと `os_close_request kind=taskbar` が記録に出て別れの台詞の後に終わる | `WS_SYSMENU` だけで足りるか | `WS_CAPTION` を足す（0×0 なので枠は見えない）か `WS_OVERLAPPED` 系へ替えて確かめ直す |
| ⑵ | 起動の直後の前面がゴーストの窓であること（合格の条件）。ボタンの左クリック（前面のときの 2 度目を含む）と Alt+Tab で、目に見える窓・枠・最小化と戻しの動きの絵が出ず、ゴーストの窓の前後と最前面の並びが変わらない。左クリックの後に前面が見えない窓へ移ることは許す | 最小化の箱を付けないことで最小化が起きないか | 動きの絵が出れば `DWMWA_TRANSITIONS_FORCEDISABLED`（`DwmSetWindowAttribute` を束縛に足す）。並びが乱れれば wintf に `WM_SYSCOMMAND` を窓に差す部品（案 C・`zorder_*`・`window_band.rs` の外のファイル）を足して `SC_MINIMIZE`・`SC_RESTORE` を捨てる |
| ⑶ | ボタン（まとめない表示）と Alt+Tab にアプリ用のアイコンが出る。まとめた表示で exe の絵が出る | `WM_SETICON` の大小で足りるか | 寸法の選び方を見直す。窓のアイコンが使われなければ `SetClassLongPtrW(GCLP_HICON…)` を検討する（共有クラスなので他の窓への影響を確かめる） |
| ⑷ | `/F` なしの `taskkill` とタスクマネージャーの「タスクの終了」が、タスクバー用の窓とゴーストの窓に届き、握手が各ゴースト 1 回・終わりが 1 回 | 届く順と重なりの扱いが試験どおりか | 「タスクの終了」が握手を待たずに強制終了するなら、OS の振る舞いとして結果を残す（この spec では直さない） |
| ⑸ | Shift＋右クリックの古い窓のメニューで、最大化・大きさ変え・最小化が選べないか、選んでも窓が広がらず、ゴーストの窓の操作を妨げない。「閉じる」は ⑴ と同じ道 | スタイルのビットで足りるか | ⑵ の案 C の部品で `SC_MAXIMIZE`・`SC_SIZE`・`SC_MOVE` を捨てる |

- 結果は spec の記録（実装の検証の報告）に残す。外れたときの次の手は、この表の範囲なら設計に戻らず実装の中で取る（設計討議で決定）。範囲を越えるときだけ報告する。

### 性能
- 足すのは窓 1 枚（合成の受け口と根の Visual が 1 組）と `Added<…>` の系 1 本で、刻みごとの割り当ては増えない。待機のメモリの測りは足さない。

## 設計討議の決定

1. `ghost_switch_between.rs`（`boot_target` の門）に触ってよい。ウェーブ C40 のほかの spec とは重ならない。
2. 窓の DPI が変わったらアイコンを付け直す（wintf の `DPI` の変化を捉える系・DPI ごとに 1 組を覚える）。
3. `taskkill` でゴーストの窓が先に届くと、その席には `OnClose`、残りには `OnCloseAll` が送られうる。許す（各ゴーストの握手は 1 回）。
4. 降ろした後・起こす前の段で閉じたとき、名簿は切替先を指したままにし、次の起動は切替先のゴーストで始める（展開が壊れていれば今の道で既定へ戻る）。名簿は書き戻さず、展開の始末は今の終了の門に任せる。
5. タスクバー用の窓は、wintf に足す `ShowWithoutActivation` の印で前面を取らずに出す（起動の直後の前面は今どおりゴーストの窓）。左クリックの後に前面が見えない窓へ移ることは許し、そのときの Alt+F4 は「すべて終了」と同じ扱い。実機 ⑵ の合格の条件に起動の直後の前面を足す。
6. 実機の確かめが外れたときの次の手は、表の範囲なら設計に戻らず実装の中で取る。
7. 生きた kanade の無い席を閉じて終えたときの出所は `OsClose` を使い回す（新しい出所は足さない）。
8. 席が 2 つ以上で、メニューの「終了」で席 A を閉じている最中の「ウィンドウを閉じる」は、席 A へ重ねて送らず、残りの席へ `UserAll` を送る（要件 5.5 を「同じゴーストへ重ねて送らない」の読みに直した）。
