# Design Document: tasktray-minimize

> 実物の確認は **2026-12-30・本ブランチ**（`421c442`・コードは `main` 51b6da6 と同じ）。パスは、断りが無ければ `crates/` からの相対で書く。
> この環境は Linux で、Windows の組み立て・テスト・実測はしていない。確かめていない事には**未確認**と書き、「Windows でしか測れない値」に仮の答えと外れたら直す所を置く。測ることをタスクの先頭に置く。
> 比べた案と調べた経過は `research.md`（15 章からが設計の段の追記）に在る。結論はこの文書だけで読める。

## Overview

**Purpose**: ゴーストを終わらせずに画面から片付け、通知領域のアイコンから戻す働きを作る。

**Users**: キャラクターを一時的に隠したい利用者と、隠れたことに合わせて台詞や絵を変えたいゴーストの作者。

**Impact**: 今、窓を隠すのは交代モードだけで、隠すかどうかは交代モードの盤だけで決まる。この設計は、席ごとに「アイコン化している」という状態を 1 つ足し、窓を隠す印を 2 つの理由から決める。kanade の `Status` に `minimizing` の出どころを足し、メニュー・台本・アイコンのクリック・利用者の切り替えの 4 つの入口を、1 つのモジュール `iconify` に集める。

語は requirements.md に従う。この文書では次の語を足す。

- **席**: 起きているゴースト 1 体分の場所（`GhostSeatId`）。ゴーストが切り替わる間も残る。
- **預かり**: すぐにアイコン化できないときに、頼みを席に置いて待つこと。
- **イベントを送れる**: その席の kanade が定常に入っていて、席が切り替え・終了の途中でないこと。

### Goals
- 4 つの入口のどれから来ても、同じ順（イベントを送る → `Status` を立てる → 隠す）で 1 回だけアイコン化する。
- 隠したゴーストが戻せなくなる場面を作らない。
- どのゴーストもアイコン化していない間、窓・アイコン・イベント・`Status` を今と同じに保つ。
- 測りの結果がどちらでも、部品の分け方を変えずに済む形にする。

### Non-Goals
- 再生・時計・選択肢の時間を止めて再開する仕組み。
- 最小化の台詞を見せてから隠すこと。
- 全部まとめてのアイコン化・キーボードショートカット・アイコン化の記憶。
- 利用者の切り替えを OS から受け取ること（`os-state-events`）、パッシブモード（`surface-restore-event`）、アイコンの絵を動かすこと（`tasktray-icon-animation`）。

## Boundary Commitments

### This Spec Owns
- 席ごとのアイコン化の状態（`Iconified`）・その理由・入る／戻る／断る／預かる判断。
- 窓を隠す 2 つの理由（交代モード・アイコン化）の合わせ方。
- `OnWindowStateMinimize`・`OnWindowStateRestore` を送る場面と順、`Status` の `minimizing` の出どころ、`OnSecondChange` を NOTIFY にする条件への 1 語。
- ほかのゴーストのイベントを `minimized` で断ること。
- メニューの枠「アイコン化」と、アイコン化の間のアイコンの絵と文言。
- アイコン 1 個ずつが通知領域に出ているかを、主スレッドへ知らせる道。
- アイコン化した窓に前面が残らないようにすること。

### Out of Boundary
- 交代モードの盤 `Board` の意味（`is_hidden` を含む）・順番・占有。読むだけで変えない。
- wintf の印 `WindowHidden` の形と、付け外しを窓の指令へ写す系。
- 台本の差し替えの値と重ね方（`tasktray-ghost-icon` の `ScriptIcon`・`compose`）。渡す元の値だけを替える。
- `os-state-events`・`surface-restore-event`・`minute-hour-events`・`check-script-arg-checks`・`tasktray-icon-animation` の設計。つなぎは「ほかの spec との約束」に書く。
- アイコンの登録の試し直しの間隔と手順。

### Allowed Dependencies
- 依存の向きは今のまま: `areka` → `areka-session` → `areka-input` → `areka-runtime` → `areka-placement`・`areka-kanade`・`areka-ghost`・`wintf`。左が右を引き、逆は引かない。
- `areka-session` は `areka-reactor` を引かない。アイコンが出ているかは、本体が席に書いた部品 `IconPresence`（型は `areka-interface`）で読む。
- `areka-kanade` は World・席・窓を知らない。
- 下の層から上の層を呼び返す口は足さない。下の層が読む上の層の値（`Iconified`・`IconPresence`）は、`areka-interface` の型を席の entity の部品にして書く。台本の頼みは、知らせ `LayerNotice::MinimizeAsked` で上の層へ伝える。
- クレートの依存を足さない。Windows の束縛は wintf に `GetShellWindow`・`SetForegroundWindow` の 2 つを足す。
- 先に着地が要る spec は `tasktray-ghost-icon`（`SeatIcon`・`OwnIcon`・`compose`・`send_current`・`probe_icon` を使う）の 1 本。

### Revalidation Triggers
- `GhostSeatCurrent` を、席を据える・据え直す以外の所で入れ直す変更 → 9.1・9.2。
- `reseat_session` と `commit_ghost_windows` の順の変更 → 9.1。
- `areka-runtime` の `seat_hidden` の隠す条件か、`sync_seat`・`sync_seat_windows` の呼ばれる場所の変更 → 1.3・9.7。
- kanade へ届く知らせの順の保証の変更 → 6.4・6.5。
- `OwnIcon`・`compose`・`SeatIcon` の形の変更 → 7 章。
- 窓を隠す 3 つ目の理由が現れる → `seat_hidden` の合わせ方と 9.8。
- この spec の `Iconified`・`IconPresence`・`talk_playable` の形の変更 → `surface-restore-event`・`os-state-events`・`minute-hour-events`・`tasktray-icon-animation`。

## Architecture

### Existing Architecture Analysis

| 今の作り | 根拠 | この設計での使い方 |
| --- | --- | --- |
| 印 `WindowHidden` が付くと隠す指令、外れると出す指令が、同じ刻みの `UISetup` で積まれ、刻みの後に流れる | `wintf/src/ecs/window/window_hidden.rs:33-108`・`wintf/src/ecs/world/mod.rs:245-250` | そのまま使う |
| 印を付け外しする本番の関数は `areka-runtime` の `seat_hidden::apply` だけで、隠すかは同じファイルの `compute` が決める。窓を作った直後とスコープを足した直後は `sync_seat_windows` が、窓の増減の知らせ `SeatWindowsChanged`・鍵を席に結んだとき・表示の切り替え・交代モードの入り切りは `areka-session` の `sync_seat` が呼ぶ。`sync_seat` は、消音とバルーンを畳むことも行う | `areka-runtime/src/seat_hidden.rs:38-82`・`frame/scope_add.rs:400`・`areka-session/src/ghost_session.rs:300`・`ghost_swap/windows.rs:15`・`session_notices.rs:29`・`ghost_swap/gate.rs:151`・`director.rs:197-199`・`ghost_swap/mod.rs:177,200` | `compute` の条件に「アイコン化している」を足せば、後から作る窓も隠れたまま生まれる |
| `Board::is_hidden` は、終了の握手を省く判断・切り替えの断り・イベントを止める判断にも使われる | `areka-interface/src/swap_board.rs:23-45`・`areka-session/src/seat_closing.rs:135`・`ghost_swap/handover.rs:138` | アイコン化を混ぜない。混ぜると別れの台詞なしで閉じる |
| `\v` と「常に手前」は `WindowBandQueue` に積まれ、確定の段で窓へ直に書かれる。隠れた窓も対象になる | `areka-runtime/src/frame/window_state.rs:104-120`・`wintf/src/ecs/window/window_band.rs:166-233` | 戻すときの「手前へ」も同じ列に積む。書き込みが先、表示が後になる |
| 起きた席の kanade が定常に入ると `KanadeNotice::Steady` が届く。定常の前に送った `RaiseEvent` は捨てられる | `areka-kanade/src/schedule/boot.rs:115-122`・`change.rs:88-118` | 「イベントを送れる」の印にする |
| kanade は 1 通ずつ順に処理し、起動の往復を全部済ませてから次の知らせを読む | `areka-kanade/src/actor.rs:137-215` | 送った順がそのまま `Status` に効く。読み直しの後の `minimizing` は、起動の値として渡す必要がある |
| `reseat_session` は、席の部品の入れ直し → セッションを置く の順に進み、窓を作る閉包はその後で投函され、次の `Input` の段で動く | `areka-session/src/ghost_seats.rs:195-215`・`ghost_switch_boot.rs:434-435`・`ghost_session.rs` の `commit_ghost_windows` | 入れ直しの直前に状態を消せば、窓が作られる時には必ず消えている |
| アイコンの登録の失敗は reactor のスレッドで閉じ、2 秒ごとに終わりなく試し直される | `areka-reactor/src/reactor_thread/tray.rs:377-400`・`:626` | 主スレッドへの知らせを足す |

### Architecture Pattern & Boundary Map

**選んだ形**: 状態を席の entity の部品に置き、判断を `areka-session` の 1 つのモジュールに集める（research.md 4 章の案 C）。入口は頼むだけで、窓・イベント・`Status` に触るのは `iconify` だけにする。

```mermaid
graph TB
    subgraph Entrances
        Menu[menu iconify frame]
        Click[icon click]
        Tag[window state phase]
        Session[os events driver]
    end
    subgraph AppBody
        Presence[icon presence]
        Picture[minimized icon]
    end
    subgraph SessionLayer
        Iconify[iconify]
        Judge[judge]
        Sync[sync seat and seat hidden]
        Director[ghost swap director]
    end
    State[Iconified on seat entity]
    Kanade[kanade per seat]
    Wintf[wintf hidden mark and band queue]
    Reactor[reactor thread tray]
    Menu --> Iconify
    Click --> Iconify
    Tag --> Iconify
    Session --> Iconify
    Director --> Iconify
    Presence --> Iconify
    Reactor --> Presence
    Iconify --> Judge
    Iconify --> State
    Iconify --> Kanade
    Iconify --> Sync
    Sync --> Wintf
    State --> Picture
    State --> Sync
    Picture --> Reactor
```

**Key Decisions**（番号は research.md 10 章の D1〜D14）

| # | 決め | 理由と、採らなかった案 |
| --- | --- | --- |
| D1 | 状態は席の entity の部品 `Iconified`。型は `areka-interface`、判断は `areka-session/src/iconify.rs` に置く | 席が消えると一緒に消える。型を `areka-interface` に置くのは、窓を隠す印を付け外しする `areka-runtime` の `seat_hidden` も読むため。`Board` に足す案（A）は 9.3 を破り、wintf の印に理由を持たせる案（B）は印を読む所を全部直すことになる |
| D2 | `seat_hidden` は「交代モードで隠す、**または** アイコン化している」で印を決める。バルーンを畳むのは交代モードの理由のときだけ。アイコン化の間に交代モードでも隠れたときは、その時に 1 回畳む | 畳むと 2.7・5.6 を満たせない。交代モードの「隠すときは畳む」は 9.7 により変えない |
| D3 | 状態を消すのは `reseat_session` の中で、`GhostSeatCurrent` を入れ直す直前。席が降りるときは部品ごと消える | 切り替え・読み直し・代わりの起動の全部がここを 1 回だけ通り、シェルやバルーンの切り替えと SHIORI だけの読み直しは通らない。9.1 と 9.2 の区別とちょうど一致する |
| D4 | 台本の頼みは、`areka-runtime` の相が知らせ `LayerNotice::MinimizeAsked { seat }` を送り、`areka-session` の知らせの受け手（`session_notices.rs`）が同じ刻みの `frame_system` の後の取り出しで `iconify::asked_by_script` を呼ぶ | 相の最中は席の結線 `RuntimeWiring` が表から外れていて、その場では行えない。預かった頼み（1.8・4.8・8.3）は `iconify::drive` が刻みごとに見直す。下の層から上の層を直に呼ぶ口は、層の間のやり取りの決まり（`structure.md`）が許さない |
| D5 | `minimizing` は、順番の守られる知らせ `ExecutionStateUpdate::Minimizing` で運ぶ。SHIORI だけの読み直しの後は、起動の由来 `BootOrigin::Reloaded` に値を載せる | 共有の値を毎回読む形（`online`）だと、2 つのイベント自身に `minimizing` が載りうる。読み直しの後に知らせを送り直す案は、起動の往復が全部済んでから届くので、`OnInitialize` などに載らない |
| D6 | `ExecutionSnapshot::talk_playable()` を作り、`on_second_change` が読む。名前と意味は `surface-restore-event` の設計と同じにする | 後に着地した側は語を 1 つ足すだけになる |
| D7 | 前面は、アイコン化の間の刻みごとに見て、隠した窓に在れば、前面を受けられるほかのアプリの窓へ `SetForegroundWindow` で渡す（wintf の `release_foreground`）。**areka 自身の窓は全部、渡す先から除く** | areka のタスクバーのボタンの窓は、見える・道具の窓でないという条件を満たす。そこへ渡すと、次の Alt+F4 が「すべて終了」になる（`taskbar_button.rs:122-149`・`app_exit.rs` の `on_taskbar_close`）。`SWP_NOACTIVATE` を外して OS に選ばせる案は、選ばれる窓が文書に無く、交代モードの指令も変わる（10.2）。`menu/reactor_show.rs` の `release_foreground` は、アイコンのメニューで控えた窓へ戻すだけで、その控えが隠した窓のことも在る。刻みごとに見れば、この戻しが後から届いても直る |
| D8 | 戻すときは、同じ呼び出しの中で印を外し、続けて `BandOp::Raise` を積む | 手前へ上げる書き込みは刻みの中、出す指令は刻みの後に流れるので、手前に居る状態で出る |
| D9 | 縮小表示の相手がアイコン化したら空の絵にする（要件 1.7 で決定済み） | `thumbnail_ghost` は印を読むので、足すコードは無い |
| D10 | 隠すときに、窓の外へ出たときと同じ始末を呼ぶ（`areka_input::seat_route::leave_windows`） | 時間切れを止める滞在の記録と、選択肢の強調の両方を消す。隠した窓に `WM_MOUSELEAVE` が届くかによらない |
| D11 | `Notice::IconPlaced` を足し、アイコン 1 個ずつの出た・出ていないを主スレッドへ知らせる（決定済み） | 2 秒ごとの試し直しが 5 回続けて当たらなければ「出ていない」とする。1 回で知らせると、エクスプローラーの立ち上げ直しで自動の戻しが働く。今の `refusals` は、アイコンを送るたびに増えるので使わない |
| D12 | `minimized` は kanade が返す | `timecritical` などの 3 つの理由と同じ所で判定しないと、6.7 の順を守れない |
| D13 | 交代モードの切り替えの相手を戻すのは、表示が替わる時（`director.rs` の `take`）で、原因が `GhostSwitch`・`GhostCall` のときだけ | 予約の時点で戻すと、予約が取り消されたときに戻ったままになる。待ち行列の番（`Queue`）と穴埋め（`Vacancy`）では戻さない（9.7） |
| D14 | descript の `icon.minimize` の字は `sync_seat`（アイコン）が控え、アイコン化の出入りで絵と文言を組み直す | アイコン化のたびに descript.txt を読み直すと、読み直していない `icon` の書き換えが効いてしまい、`tasktray-ghost-icon` の決め（読み直すまで効かない）に反する |

**Architecture Integration**:
- 今の形を保つ所: 席の番号がアイコンの鍵であること・observer は仕事を積むだけにすること・受け口は送るだけにすること・`Board` の答え。
- スレッド: `iconify` は全部 UI スレッドの World で動く。kanade・reactor とは知らせだけでやり取りし、返事を待たない。
- 新しい部品の理由: 入口が 4 つ、隠す理由が 2 つ、待つ理由が 4 つ在るので、判断を純粋な関数 `judge` に分け、組み合わせを World なしで試す。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
| --- | --- | --- | --- |
| World | `bevy_ecs` 0.20.1 | 席の部品・observer・`Update` の系 | 追加なし |
| 窓 | `wintf`（`WindowHidden`・`WindowBandQueue`） | 隠す・出す・手前へ・前面を渡す | 束縛に 2 つ足す |
| SHIORI | `areka-kanade` | イベント・`Status`・断り | 追加なし |
| 通知領域 | `areka-reactor` | アイコンの出た・出ていないの知らせ | `Notice` に 1 種 |
| 絵 | `tasktray-ghost-icon` の `probe_icon`・`compose` | `icon.minimize` が読めるかと、差し替えとの重ね | 先に着地が要る |

## File Structure Plan

### 新しいファイル
```
crates/areka-interface/src/
├── iconified.rs                     # 席の部品の型（Iconified・IconifyReason・IconPresence）と、読む関数 is_iconified
└── iconified_tests.rs               # 3 つの理由の語と、部品の無い席の答え
crates/areka-session/src/
├── iconify.rs                       # 入る・戻る・預かる・自動の戻し・利用者の切り替え（約 400 行）
├── iconify_tests.rs                 # 順・回数・Reference0・2 体・記録
├── iconify_wait_tests.rs            # 預かり（起動・アイコン・メニュー・ドラッグ・読み直し）
├── iconify_seat_tests.rs            # 切り替え・終了・読み直し・代わりの起動・位置の記憶
├── iconify_swap_tests.rs            # 交代モードとの組み合わせ
├── iconify_session_tests.rs         # 利用者の切り替え（要件 13）
└── iconify/
    ├── judge.rs                     # 頼みの可否を決める純粋な関数（約 120 行）
    └── judge_tests.rs               # 理由 × 事実の表
crates/areka-kanade/src/schedule/minimizing_tests.rs   # Status・NOTIFY・断り・読み直しの起動
crates/areka-reactor/src/reactor_thread/tray_placed_tests.rs   # 出た・出ていないの知らせ
crates/wintf/src/ecs/window/
├── foreground_release.rs            # 隠した窓の前面を、受けられる窓へ渡す
└── foreground_release_tests.rs
crates/areka/src/menu/
├── iconify_frame.rs                 # 枠「アイコン化」の供給と動作
└── iconify_frame_tests.rs
crates/areka/src/reactor/
├── icon_presence.rs                 # アイコンが使えるかを席の部品 IconPresence に写す
├── icon_presence_tests.rs
├── minimized_icon.rs                # アイコン化の間の元の値を組む・出入りで送り直す observer
└── minimized_icon_tests.rs
crates/areka/src/session_tests/iconify_round_trip_tests.rs   # 本物の kanade と 2 体で、台本から戻しまでの通し
crates/areka/tests/iconify_real_run.rs                       # 実機の確かめ（11.6）
crates/areka/menu-icons/iconify.svg                          # 図形の原本
```

### 直すファイル（行数は 2026-12-31 の実測）

| ファイル（行数） | 変えること |
| --- | --- |
| `areka-runtime/src/window_state_cue.rs`（169） | `WindowStateDirective::Minimize`・第 2 引数 `minimize` の腕と正典の URL・冒頭の説明 |
| `areka-runtime/src/frame/window_state.rs`（245） | `Minimize` を受けたら知らせ `MinimizeAsked` を送る。窓と「常に手前」の状態には触らない |
| `areka-interface/src/layer_notice.rs`・`lib.rs` | 変種 `MinimizeAsked { seat }`・モジュールの宣言 |
| `areka-runtime/src/seat_hidden.rs`（97） | 隠す理由の合わせ方。`HiddenPlan` に欄 `by_swap` を足す |
| `areka-runtime/src/layer_notice_drain.rs` | `drain_after_frame` を `pub` にする（`drive` をその後に置くため） |
| `areka-runtime/src/consumer_ledger.rs`（468） | 担当の説明の文 |
| `areka-input/src/seat_route.rs`（193）・`balloon_exit.rs`（124）・`shell_box_handler.rs`（406） | 離脱の 2 つの系から、対象の窓を受ける中身を分け、`leave_windows` から呼ぶ |
| `areka-session/src/ghost_swap/windows.rs`（52） | 畳む条件 |
| `areka-session/src/session_notices.rs` | `MinimizeAsked` の腕（`iconify::asked_by_script` を呼ぶ） |
| `areka-session/src/ghost_swap/director.rs`（256） | `take` で、名指しの相手を戻す。`dragging` を `pub(crate)` に |
| `areka-session/src/ghost_seats.rs`（352） | `reseat_session` の先頭で状態を消す |
| `areka-session/src/ghost_session_runtime.rs`（292） | 外す前に「送れない」にする。`BootOrigin::Reloaded` に今の値を載せる |
| `areka-session/src/ghost_switch_notice.rs`（299） | `Steady` の腕で「送れる」にする |
| `areka-session/src/ghost_session.rs`（801）・`lib.rs` | `register_systems` に 1 行・モジュールの宣言 |
| `areka-session/src/reload.rs` | `BootOrigin::Reloaded` の欄（ゴーストの読み直しは偽） |
| `areka-session/src/other_ghost_failure.rs`（56）・`other_ghost_raise.rs`（295） | `FailureReason::Minimized` と、名前に本体側の名前を使う腕 |
| `areka-kanade/src/status.rs`（387） | `ExecutionSnapshot`・`ExternalStates`・`ExecutionStateUpdate`・`derive` の行・`talk_playable` |
| `areka-kanade/src/schedule/types.rs`（486）・`mod.rs`（831）・`events.rs`（815）・`boot.rs` | 写しの 2 か所・記録の語・`on_second_change` の条件・読み直しの起動の初めの値 |
| `areka-kanade/src/change.rs` | `BootOrigin::Reloaded { scope, minimizing }` |
| `areka-kanade/src/other_ghost.rs`（46）・`actor_other_ghost.rs`（69）・`schedule/other_ghost.rs`（119）・`actor.rs`（968・`input_of` の引数だけ） | `OtherGhostOutcome::Minimized` と断り |
| `areka-kanade/src/schedule/events_allowed.rs`（200）・`resources.rs`（351） | イベント 2 語・資源 1 語と、数を書いた説明 |
| `areka-ghost/src/catalog.rs`（702） | `TrayIconKeys` に 2 欄 |
| `areka-reactor/src/api.rs`（543）・`reactor_thread/tray.rs`（793）・`reactor_thread/mod.rs`（674） | `Notice::IconPlaced` と、知らせる時点 |
| `wintf/src/ecs/window/mod.rs`（61）・`tool-bindings/src/wintf.txt` と生成物 | モジュールの宣言・束縛 2 つ |
| `areka/src/menu/mod.rs`（588）・`layout.rs`（60）・`captions.rs`（362）・`icons.rs`（80） | 枠 `Frame::Iconify`（17 → 18）と、`wire_runtime_menu` での枠の登記 1 行・並び・項目名・図形 |
| `areka/src/reactor/icon_actions.rs`（180）・`seat_icons.rs`・`icon_override.rs`・`mod.rs`（33） | クリックの振り分け・`IconPlaced` の受け・`SeatIcon` の欄 2 つ・登録 |
| `areka/menu-icons/README.md` | 図形の割り当てと作り方 |

`seat_icons.rs`・`icon_override.rs` は `tasktray-ghost-icon` の着地の後の形を直す。どのファイルも 1,000 行を超えない。`actor.rs`（968）は、渡す引数を替えるだけで行を増やさない。

**直す今のテスト**（「最小化は無い」と確かめているものと、数を固定したもの）: `window_state_cue_tests.rs`・`zorder_wiring_tests.rs`（読めない値の見本を別の語へ）・`spawn_zorder_pair_deferred_tests.rs`（対照を、素の全文だけに在る別の語へ）・`events_tests.rs`（許す名前の写し）・資源の名前の数のテスト・`layout_tests.rs`・`mod_registry_tests.rs`・`captions_tests.rs`・`icons_tests.rs`・`plan_tests.rs`（枠の数 18）・`catalog_standard_balloon_tests.rs:192`（欄）・`BootOrigin::Reloaded` を書くテスト（欄）。`ExecutionSnapshot` を書くテストのうち、`..INACTIVE` で継ぎ足していないものには欄を足す。`zorder_*`・`spawn.rs`・`diag.rs` には `minimize` の語を足さない（`zorder_pair_deferred_vocabulary_tests.rs` が見張る）。

**互換の記録に書く項目**: `OnWindowStateMinimize` の返事の台詞を見せないこと・1 回のクリックで戻すこと・アイコンが無いと断ることに加えて、`OnWindowStateRestore` を送れるまで待つ時機、順番待ちの台本が復帰の台詞に替わること、`OnSessionReconnect` → `OnWindowStateRestore` の順。

**文書**（実装のとき）: `dist/README.txt`・`book/src/usage.md`・`usage-menu.md`・`trouble.md`・`authors.md`・`doc/compat-architecture.md`・`doc/ukadoc-coverage/ledger/{shiori,sakura-script,assets}.toml` と作り直した `report/`。

## System Flows

### 状態

```mermaid
stateDiagram-v2
    [*] --> Shown
    Shown --> Waiting: 頼みを預かる
    Shown --> Iconified: 頼みを受ける
    Waiting --> Iconified: 待つ理由が無くなる
    Waiting --> Shown: 断る クリックで取り消す 切り離しの頼みは復帰で捨てる
    Iconified --> Shown: 戻す
    Iconified --> [*]: 席が降りる
    Waiting --> [*]: 席が降りる
    Iconified --> Shown: 据え直し イベントなし
    Waiting --> Shown: 据え直し イベントなし
```

交代モードの表示中・非表示は別の状態で、この図に入らない。窓が出るのは「表示中」かつ「`Iconified` でない」ときだけである。

### 頼みの判断（`judge`）

上から順に見て、最初に当たった行で決める。空欄は「見ない」。

| 順 | 事実 | `user` | `script` | `system` |
| --- | --- | --- | --- | --- |
| 1 | すでにアイコン化している | 何もしない | 何もしない | 何もしない |
| 2 | 席が終わりに入った | 断る `closing` | 同左 | 同左 |
| 3 | ゴーストの切り替えか読み直しの送り出しの途中（SHIORI だけの読み直しを除く） | 断る `ghost_switch` | 同左 | 同左 |
| 4 | アイコンが使えない | 断る（使えない理由） | 断る（同左・警告） | |
| 5 | アイコンの土台か登録がまだ | 断る `icon_starting` | 預かる `icon_starting` | |
| 6 | イベントを送れない（起動・迎え入れ・SHIORI だけの読み直しの途中） | 預かる `shiori_not_ready` | 預かる（同左） | 預かる（同左） |
| 7 | メニューが開いている・その席の窓をドラッグしている | | 預かる `menu`・`drag` | |
| 8 | どれでもない | 受ける | 受ける | 受ける |

- 5 で `user` を断るのは、そのときメニューの項目が選べない状態だからである。`script` は、5 の間に使えないと決まれば 4 に当たって断られる（8.3）。
- 3 で断るのは、前のゴーストの送り出しと写しの待ちまでである。迎え入れ（次のゴーストの起動の途中）は、起動の挨拶（4.8）と同じに 6 で預かる。
- 7 で `user` を見ないのは、項目を選んだ時点の動作がメニューの門を閉じたまま呼ばれるためである（`areka/src/menu/reactor_show.rs:281-292`）。
- 7 のメニューの門はアプリに 1 つなので、ほかのゴーストのメニューが開いている間も待つ。交代モードの番と同じ待ち方で、害は待つことだけである。
- 7 を `system` で見ないのは、切り離された画面では利用者がメニューを閉じられず、13.1 を満たせなくなるためである。
- パッシブモードの行は、つなぐ側が `user` の列の 2 と 3 の間に足す。

### アイコン化する

```mermaid
sequenceDiagram
    participant T as 台本の再生
    participant W as window state phase
    participant D as iconify
    participant K as kanade
    participant S as sync seat
    participant I as minimized icon
    participant O as wintf
    T->>W: Minimize の指令
    W->>D: 知らせ MinimizeAsked（frame_system の後に届く）
    D->>D: judge
    D->>K: RaiseEvent OnWindowStateMinimize NOTIFY
    D->>K: ExecutionState Minimizing true
    D->>D: Iconified を付ける
    D-->>I: 付いたことを observer が受ける
    I->>I: 絵と文言を組んで送る
    D->>S: 印と消音を合わせる
    D->>D: 離脱と同じ始末と記録
    D->>O: 隠した窓に前面が在れば渡す
    O->>O: 刻みの後に窓を全部まとめて隠す
```

- イベントの依頼を先に、`minimizing` を後に同じ線へ送るので、`OnWindowStateMinimize` の `Status` に `minimizing` は載らない（6.5）。kanade がまだ前のイベントの返事を待っていても、順は変わらない。
- 約束するのは「送る指示を出してから隠す」ことまでで、SHIORI が受け取る前に窓が消えることは在る（6.1）。
- メニューからの頼みは `Input` の段で同じ関数 `enter` を直に呼ぶ。前面を見るのは、どの入口でも同じ刻みの `drive` の終わりである。
- 再生・時計・バルーンの表示の状態には触らない。

### 戻す

```mermaid
sequenceDiagram
    participant C as icon actions
    participant F as iconify restore
    participant S as sync seat
    participant B as WindowBandQueue
    participant K as kanade
    participant O as wintf
    C->>F: IconActivated の席がアイコン化している
    F->>F: Iconified を外す
    F->>S: 印を外して消音を解く
    F->>B: 席の窓の全部へ Raise を積む
    F->>K: ExecutionState Minimizing false
    F->>K: RaiseEvent OnWindowStateRestore GET
    O->>O: UISetup で出す指令を積む
    O->>O: 確定の段で隠れたまま手前へ書く
    O->>O: 刻みの後にまとめて出す
```

- **2 回目のクリック**（2.2）: 1 回目で `Iconified` が外れているので、今の「手前に出す」に入る。同じ刻みに 2 つ届くと、窓が OS の上でまだ見えず `no_visible_window` の記録だけになる。1 回目が手前へ出し終えているので、結果は同じである。
- **見え方を問わずに上げる**: `raise_seat_windows` は見えている窓だけを選ぶので使わない。席の窓の全部を渡し、窓どうしの順は `WindowBandQueue` が奥から当てて保つ。隠れている間に台本が変えた順と「常に手前」は、窓に書いてあるものがそのまま残る（1.4・2.4）。
- **「話すときに手前に出る」**: 隠れている間は働くのを待ち、戻した後に台本の字が見えた刻みでもう 1 回手前へ出る（`raise_on_talk.rs:97-102`）。もう手前に居るので、見た目は変わらない。
- **交代モードで隠れている席**: 印は外れず、`Raise` も積まない。イベントだけを送る（9.8）。
- **イベントを送れないとき**: 窓はすぐ戻し、`OnWindowStateRestore` だけを預かる。送れるようになった刻みに送り、送る前に席が降りるか据え直されたら捨てる。
- 順番待ちの台本を持つ隠れた席にも送る。交代モードの「順番待ちの席へイベントを送らない」決まり（`withhold_event`）は通さない。`\![raiseother]` が同じ扱いをしている（`doc/compat-architecture.md` の交代モードの行）。返った台本は、今の置き換えの決まりで待っていた台本に替わる。

### SHIORI だけの読み直し

1. 切り替えの予約が立つと、`judge` の 6 に当たり、新しい頼みは預かられる。
2. `rebuild_runtime_in_place` は、実行系を外す前に `shiori_replaced` を呼び、起動の由来に `minimizing: is_iconified(席)` を載せる。kanade は `Boot` を受けた時に写しへ入れるので、`OnInitialize` から載る（6.4・9.2）。
3. 新しい `MouseWiring` は開いた状態で生まれるが、`gate::bind_pending` が `sync_seat` を呼んで閉じ直す（今と同じ）。
4. `Steady` が届くと「送れる」に戻り、預かった `OnWindowStateRestore`、預かった頼みの順に済ませる。

### アイコンが使えるか

```mermaid
stateDiagram-v2
    [*] --> Starting
    Starting --> Shown: 土台が使えて登録が通った
    Starting --> Gone: 土台が使えないか 試し直しが 5 回続けて外れた
    Shown --> Gone: 土台が終わったか 試し直しが 5 回続けて外れた
    Gone --> Shown: 試し直しで登録が通った
```

- 試し直しは 2 秒ごとに終わりなく続くので、「試し直している途中」と「断られている」の境を決める必要がある。試し直しの 5 回（約 10 秒）を境にする。数えるのは時計の試し直し（`RetryDue`）だけで、絵や文言を送ったときの断りは数えない。数えると、台本の差し替えやこま送りが続く間は 1 秒もせずに 5 回へ届き、エクスプローラーの立ち上げ直しの途中でゴーストが勝手に戻る。立ち上げ直しの知らせ（`TaskbarCreated`）が来たら 0 に戻す（足りるかは R7）。
- `Gone` になった刻みに、`drive` が理由 `user`・`script` の席を戻す（8.4）。その後で `Shown` に戻っても、窓はそのままである。
- 画面が切り離されている間は 8.4 を行わない。戻った後の刻みで見る（13.3）。

### 利用者の切り替え

```mermaid
sequenceDiagram
    participant O as os events driver
    participant B as seat broadcast
    participant I as iconify
    participant K as kanade of each seat
    O->>B: OnSessionDisconnect の変化
    B->>K: OnSessionDisconnect
    O->>I: on_session_connection false
    I->>K: OnWindowStateMinimize system
    O->>B: OnSessionReconnect の変化
    B->>K: OnSessionReconnect
    O->>I: on_session_connection true
    I->>K: OnWindowStateRestore system
```

- 切り離し: 今在る席の全部へ理由 `system` で頼む。すでにアイコン化している席は `judge` の 1 で変わらない。起動の途中の席は預かる。
- 復帰: `system` の預かりを捨て、理由が `system` の席だけを戻す。切り離しの間に起きた席は、頼まれていないので何も起きない（13.5）。
- 復帰で 2 つの台本が返ったときは、後から届いた `OnWindowStateRestore` のものが残る。`os-state-events` の決め 7 と同じ考えである。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
| --- | --- | --- | --- | --- |
| 1.1 | 全部同時に消し、アイコンを残す | iconify・sync_seat | `enter`・`WindowHidden` | アイコン化する |
| 1.2 | ほかのゴーストを変えない | iconify | 席ごとの部品 | アイコン化する |
| 1.3 | 新しい窓も出さない | sync_seat | 隠す理由の合わせ方・今の `create_windows` | — |
| 1.4 | 隠れたまま順と状態だけ変える | 今の window_state・window_band | 変更なし・テストを足す | 戻す |
| 1.5 | ツールチップを消す | 今の wintf の tooltip | `WindowHidden` を見て閉じる・テストを足す | — |
| 1.6 | 見えない窓へキーを渡さない | foreground_release・iconify | `release_foreground` | アイコン化する |
| 1.7 | 縮小表示を空にする | 今の `thumbnail_ghost` | `WindowHidden`・テストを足す | — |
| 1.8 | メニューとドラッグを待つ | judge・iconify | 預かり `menu`・`drag` | 判断 |
| 1.9 | 窓が消えたことのイベントを出さない | sync_seat・leave_windows | `set_muted`・畳まない | アイコン化する |
| 2.1 | クリックで戻す | icon_actions・iconify | `restore(IconClick)` | 戻す |
| 2.2 | ダブルクリックでも 1 回 | icon_actions | `is_iconified` で分ける | 戻す |
| 2.3 | 同じ位置・動いた先の位置 | 今の配置の層 | 隠しても位置を書き、拡大率に従う | 戻す |
| 2.4 | 前後の順と「常に手前」 | 今の window_band | 窓に書かれた順のまま | 戻す |
| 2.5 | ほかのアプリの手前へ | iconify | `BandOp::Raise` | 戻す |
| 2.6 | 最初のフレームから今の絵 | iconify・wintf | 1 つの刻みで外して上げる | 戻す・R1 |
| 2.7 | 開いているはずのバルーンだけ | sync_seat | 畳まない・表示の状態は今の可視性の相 | — |
| 2.8 | アイコン化していなければ今と同じ | icon_actions | 今の `raise_seat_windows` | — |
| 2.9 | 右クリックのメニュー | 今の `open_from_tray` | 窓の見え方を読まない・テストを足す | — |
| 3.1 | 「情報」の次に 1 つ | layout・iconify_frame | `Frame::Iconify` | — |
| 3.2 | 選ぶと `user` でアイコン化 | iconify_frame | `iconify_by_user` | 判断 |
| 3.3 | 印と、選ぶと戻ること | iconify_frame | `checked`・`restore(Menu)` | 戻す |
| 3.4 | `hidebutton.caption` | captions・resources | `FRAME_CAPTIONS`・許す資源名 | — |
| 3.5 | 行の寸法と画風 | icons・iconify.svg | 今の行の作り | — |
| 3.6 | Windows の標準の見た目 | 今の `plan.rs`・`win32.rs` | 同じ計画を読む・テストを足す | — |
| 3.7 | パッシブモードで選べない | つなぎ | `UserOperation` | ほかの spec との約束 |
| 3.8 | パッシブモードでも戻せる | iconify | `restore` は断らない | — |
| 4.1 | 達した所でアイコン化 | window_state_cue・window_state | `WindowStateDirective::Minimize` | アイコン化する |
| 4.2 | 続きを再生する | WindowStateCueSink | 送るだけで待たない | — |
| 4.3 | 二度目は何もしない | judge | 判断の 1 | 判断 |
| 4.4 | どの入口の台本も同じ | WindowStateCueSink | 出どころを見ない・パラレルの列にも在る | — |
| 4.5 | どのスコープでも全部 | WindowStateCueSink | 演者の欄を読まない | — |
| 4.6 | 綴りと第 3 引数 | parse_window_state | 小文字ちょうど・余りの記録 | — |
| 4.7 | パッシブモードでも断らない | judge | `script` の列にモードの行を足さない | 判断 |
| 4.8 | 起動の挨拶 | iconify | 預かり `shiori_not_ready`・`Steady` | 判断 |
| 4.9 | `check_script` | consumer_ledger | 行は今のまま・後の側が語を外す | ほかの spec との約束 |
| 5.1 | 再生を止めない | iconify | 再生に触らない | — |
| 5.2 | `OnSecondChange` は NOTIFY・0 | ExecutionSnapshot | `talk_playable` | — |
| 5.3 | 届いた台本で戻さない | iconify | 戻す入口を 5 つに限る | — |
| 5.4 | 窓を使わないタグ | 変更なし | 再生に触らない | — |
| 5.5 | 時間切れを今と同じに | leave_windows | 滞在の記録を消す | — |
| 5.6 | 選択肢が押せる | sync_seat | 畳まない・消音を解く | 戻す |
| 5.7 | アニメーションを今の時刻から | 今の SERIKO | 隠れた窓でも進む | — |
| 6.1 | 送ってから隠す・返事を使わない | iconify | `RaiseEvent`（NOTIFY） | アイコン化する |
| 6.2 | 戻した後に GET で 1 回 | iconify | `RaiseEvent`（GET） | 戻す |
| 6.3 | Reference0 | IconifyReason | `wire` | — |
| 6.4 | `Status` に `minimizing` | status・types・boot | `ExternalStates.minimizing` | SHIORI だけの読み直し |
| 6.5 | 2 つのイベントには載せない | iconify | 送る順 | アイコン化する・戻す |
| 6.6 | `get_status` | 今の `status_query` | 同じ `State::snapshot`・テストを足す | — |
| 6.7 | `minimized` で断る | schedule other_ghost・other_ghost_failure | `other_ghost_refusal` | — |
| 6.8 | 交代モードでは送らない | sync_seat | `Iconified` を変えない | — |
| 7.1 | `icon.minimize` の絵 | minimized_icon | `minimized_own` | アイコン化する |
| 7.2 | 使えなければ `icon`・標準 | minimized_icon | `resolve`・`probe_icon`・警告 | — |
| 7.3 | 決まりは `icon` と同じ | minimized_icon | 今の `icon_image::resolve` | — |
| 7.4 | 既定の文言 | minimized_icon | `OwnIcon.tip` | — |
| 7.5 | 差し替えが優先 | icon_override | `compose` | — |
| 7.6 | 取り消した後の絵と文言 | icon_override | `SeatIcon.minimized` を下に敷く | — |
| 7.7 | 戻したら元の絵と文言 | minimized_icon | `Remove<Iconified>` | 戻す |
| 7.8 | 動く画像と間隔 | minimized_icon | 1 コマ目・記録 | ほかの spec との約束 |
| 7.9 | 出し直し | seat_icons・今の `reapply` | `sync_seat` が組み直す | — |
| 8.1 | アイコンが無ければ選べない | iconify_frame・icon_presence | `user_can_iconify` | アイコンが使えるか |
| 8.2 | 台本は断って続ける | judge・iconify | 判断の 4・警告 | 判断 |
| 8.3 | 土台の起動中は預かる | judge | 判断の 5 | 判断 |
| 8.4 | 使えなくなったら戻す | iconify・icon_presence・tray | `restore(IconLost)` | アイコンが使えるか |
| 8.5 | タスクバーの「閉じる」 | 変更なし | `on_taskbar_close`・テストを足す | — |
| 9.1 | 次のゴーストは見える | ghost_seats・iconify | `forget_for_new_ghost` | 状態 |
| 9.2 | ほかの読み直しでは続ける | iconify・ghost_session_runtime | 部品が残る | SHIORI だけの読み直し |
| 9.3 | 終了と別れの台詞 | 今の seat_closing | `ghost_swap::is_hidden` に混ぜない | — |
| 9.4 | 途中では断る | judge | 判断の 2・3 | 判断 |
| 9.5 | 呼ばれたゴーストは見える | iconify | 新しい席に部品が無い | — |
| 9.6 | 次の起動は見える | iconify | 記憶に書かない | — |
| 9.7 | 2 つの状態を別々に | sync_seat | 論理和 | 状態 |
| 9.8 | 交代モードで隠れた席のクリック | iconify | 表示を替えず、イベントだけ | 戻す |
| 9.9 | 位置の記憶を書き換えない | sync_seat | 位置を書かない指令 | — |
| 9.10 | 切り替えの相手を戻す | director | `restore(SwapHandover)` | — |
| 10.1 | 使わなければ今と同じ | 全体 | 部品が無ければ何もしない | — |
| 10.2 | 交代モードの動き | sync_seat | 畳む条件を保つ・wintf の指令を変えない | — |
| 10.3 | 読めない第 2 引数 | parse_window_state | `Unrecognized` | — |
| 10.4 | 設定と説明書の窓 | sync_seat | 席の窓だけを見る | — |
| 10.5 | メッセージボックスを出さない | iconify | 記録だけ | — |
| 11.1 | 入った・戻った記録 | iconify | `iconify_entered`・`iconify_left` | — |
| 11.2 | 断った・預かった記録 | iconify | `iconify_refused` ほか | — |
| 11.3 | 決定論テスト | Testing Strategy | 代役 | — |
| 11.4 | 時間を待たないテスト | Testing Strategy | 注入した時計 | — |
| 11.5 | SSP の測り | 測りのタスク | R6 | — |
| 11.6 | 実機の確かめ | `iconify_real_run.rs` | R1〜R3・R7 | — |
| 11.7 | 今のテスト | File Structure Plan | 直すテストの一覧 | — |
| 12.1 | 説明書 | 文書 | — | — |
| 12.2 | 互換の記録 | 文書 | — | — |
| 12.3 | 網羅台帳 | 文書 | — | — |
| 12.4 | `alwaystrayiconvisiblebutton.caption` | 文書 | — | — |
| 13.1 | 切り離しで `system` | iconify | `on_session_connection(false)` | 利用者の切り替え |
| 13.2 | 復帰で戻す | iconify | `on_session_connection(true)` | 利用者の切り替え |
| 13.3 | `user`・`script` を変えない | judge・iconify | 判断の 1・理由で絞る | 利用者の切り替え |
| 13.4 | 断らない | judge | `system` の列 | 判断 |
| 13.5 | 切り離しの間に起きた席 | iconify | 頼むのは知らせの時の席だけ | 利用者の切り替え |
| 13.6 | 知らせが無い間は今と同じ | iconify | 呼ばれなければ何もしない | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
| --- | --- | --- | --- | --- | --- |
| iconified | areka-interface | アイコン化の印・理由・アイコンが使えるかの型 | 6.3, 8.1 | 席の表 P0 | State |
| window_state_cue・window_state | areka-runtime | タグを読み、頼みを知らせで上へ伝える | 4.1–4.6, 10.3 | `LayerNotice` P0 | Event |
| iconify・judge | areka-session | 入る・戻る・預かる・断る | 1, 2, 4.8, 6.1–6.5, 8, 9, 13 | kanade P0・sync_seat P0 | Service, State |
| seat_hidden・sync_seat・director | areka-runtime・areka-session | 2 つの理由を合わせる・相手を戻す | 1.3, 9.7, 9.8, 9.10, 10.2 | `Board` P0 | State |
| leave_windows | areka-input | 隠した窓の滞在と強調を消す | 1.9, 5.5 | 離脱の系 P0 | Service |
| 実行の状態と断り | areka-kanade | `minimizing`・`talk_playable`・`minimized` | 5.2, 6.4–6.7 | — | State |
| release_foreground | wintf | 前面を渡す | 1.6 | Win32 P0 | Service |
| IconPlaced・icon_presence | areka-reactor・areka | アイコンが使えるか | 8.1–8.4 | `TrayIcons` P0 | Event, State |
| minimized_icon | areka | アイコン化の間の絵と文言 | 7 | `tasktray-ghost-icon` P0 | State |
| iconify_frame・icon_actions | areka | メニューとクリック | 2.1, 2.2, 2.8, 3 | iconify P0 | — |

### areka-interface

#### iconified

```rust
/// アイコン化の理由（2 つのイベントの Reference0）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconifyReason { User, Script, System }
impl IconifyReason {
    /// `user`・`script`・`system`。
    pub fn wire(self) -> &'static str;
}
/// アイコン化している席の印（書くのは areka-session の iconify だけ）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Iconified(pub IconifyReason);
pub fn is_iconified(world: &World, seat: GhostSeatId) -> bool;
/// 席のアイコンが通知領域に出ているか（本体が席の entity に書く。無ければ `Starting`）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconPresence { Starting, Shown, Gone(&'static str) }

// layer_notice.rs の LayerNotice に足す変種
/// 台本が席の最小化を頼んだ。
MinimizeAsked { seat: GhostSeatId },
```

- `sakuraapi` は作らない（要件の範囲の外）。

### areka-runtime

#### window_state_cue・window_state

- `parse_window_state` は、第 2 引数が `minimize` ちょうどのときに `WindowStateDirective::Minimize` を返す。余りは今の `debug!` が残す（4.6）。
- `run_window_state_phase` は、指令を届いた順に見て、`Minimize` なら `layer_notice::tell(world, LayerNotice::MinimizeAsked { seat })` だけを行う。`decide_transition` には渡さない。窓の表が無い間は今と同じく汲まないので、起動の台本の頼みも落ちない。

#### seat_hidden（直す所だけ）

```rust
// compute の中。hidden と gated は今のまま盤から読む
let by_swap = hidden && gated;
let hidden = by_swap || is_iconified(world, seat);
// HiddenPlan に足す欄
//   by_swap: bool    交代モードの理由で隠すか（sync_seat がバルーンを畳むかを決める）
```

- `sync_seat_windows` も同じ `compute` を読むので、アイコン化の間に足したスコープの窓は、作った直後に印が付く（1.3）。
- 記録 `ghost_swap_seat_kept_shown` の条件（盤では隠す席なのに門が無い）と `Board` は変えない。

### areka-input

#### leave_windows

```rust
/// 席の窓の全部を、ポインタが外へ出たときと同じに始末する（窓を畳まずに隠すときに呼ぶ）。
pub fn leave_windows(world: &mut World, seat: GhostSeatId);
```

- `clear_balloon_hover_on_leave`（`balloon_exit.rs:42`）と `clear_box_hover_on_leave`（`shell_box_handler.rs:330`）は、頭で `PointerLeave` の窓を集め、残りで始末している。残りを、対象の列を受ける関数に分け、2 つの系と `leave_windows` の両方から呼ぶ。系の働きは変えない。
- SHIORI へは何も送らない。`OnMouseLeave` は見張り（`char_watch`）が送るもので、消音の間は捨てられる。

### areka-session

#### judge（`iconify/judge.rs`）

```rust
pub(super) enum Verdict { Enter, Already, Wait(&'static str), Refuse(&'static str) }
pub(super) struct Facts {
    pub iconified: bool,
    pub leaving: bool,
    /// ゴーストを降ろす切り替え・読み直しの送り出しの途中。
    pub replacing: bool,
    pub events_ready: bool,
    pub icon: IconPresence,
    /// `menu`・`drag`。
    pub busy: Option<&'static str>,
}
pub(super) fn judge(reason: IconifyReason, facts: &Facts) -> Verdict;
```

- `events_ready` は、`IconifyDesk.events_ready` が真・`switch_in_flight` が無い・`seat_leaving` が偽、の 3 つの積。`events_ready(world, seat)` の 1 つに置き、`judge` の材料・`drive` の 1・`restore` の全部が同じ関数を読む。席の覚えだけを見ると、SHIORI だけの読み直しの送り出しの間に、イベントが捨てられて `minimizing` だけが立つ。
- `leaving` は `areka_interface::seat_closing::seat_leaving`。`replacing` は、`switch_in_flight` の段が `SendOff`・`CopyWait` で、`reload::wants_runtime_only` が偽のとき。`busy` は `areka_runtime::hold::is_held` と `director::dragging`。

#### iconify

| Field | Detail |
| --- | --- |
| Intent | アイコン化の状態を動かす唯一の所 |
| Requirements | 1.1, 1.2, 1.6, 1.8, 2.1, 2.5, 4.3, 4.8, 5.3, 6.1, 6.2, 6.3, 6.5, 8.2, 8.3, 8.4, 9.1, 9.2, 9.4, 9.5, 9.6, 9.8, 11.1, 11.2, 13.1–13.6 |

**Contracts**: Service [x] / State [x]

```rust
/// 戻したきっかけ（記録の語）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreTrigger { IconClick, Menu, IconLost, SessionReconnected, SwapHandover }

/// メニューの項目を選べるか（`judge(User, …)` が `Refuse` でない）。
pub fn user_can_iconify(world: &World, seat: GhostSeatId) -> bool;
/// 理由 `user` で頼む。
pub fn iconify_by_user(world: &mut World, seat: GhostSeatId);
/// 戻す。アイコン化していなければ、預かった頼みを捨てて偽を返す。断る理由は無い。
pub fn restore(world: &mut World, seat: GhostSeatId, trigger: RestoreTrigger) -> bool;
/// 動いている画面が切り離された（偽）・戻った（真）。
pub fn on_session_connection(world: &mut World, connected: bool);

pub(crate) fn register(world: &mut World);
/// 理由 `script` で頼む（知らせ `MinimizeAsked` の受け手が呼ぶ）。
pub(crate) fn asked_by_script(world: &mut World, seat: GhostSeatId);
/// kanade が定常に入った。
pub(crate) fn shiori_ready(world: &mut World, seat: GhostSeatId);
/// SHIORI だけを組み直す。次の `shiori_ready` まで送れない。
pub(crate) fn shiori_replaced(world: &mut World, seat: GhostSeatId);
/// 次のゴーストのために状態と預かりを消す（イベントは送らない）。
pub(crate) fn forget_for_new_ghost(world: &mut World, seat: GhostSeatId);

/// 席の預かり（非公開の部品）。
#[derive(Component, Default)]
struct IconifyDesk {
    events_ready: bool,
    /// 預かった頼みと、最後に記録した待つ理由。
    asked: Option<(IconifyReason, &'static str)>,
    /// 送れるようになるまで預かった `OnWindowStateRestore` の理由。
    restore_event: Option<IconifyReason>,
}
/// 画面が切り離されている間だけ在る。
#[derive(Resource)]
struct SessionAway;
/// `Update`・`frame_system` の後の知らせの取り出し（`drain_after_frame`）の後の系。
fn drive(world: &mut World);
```

- 事前条件: どれも UI スレッドで、`frame_system` の相の外から呼ぶ。
- 不変の条件: `Iconified` を付け外しするのは `enter`・`restore`・`forget_for_new_ghost` だけ。`Iconified` が在る席の `asked` は空。預かりは席に高々 1 つで、先の頼みと理由を保つ。ただし `user` の頼みがすぐ受けられたときは、預かっていた頼みを捨てて `user` で入る。
- `asked_by_script` は、その場で理由 `script` で判断し、受ける・断る・預かるを済ませる。同じ刻みの `drive` はその後に動く。
- **`drive` の 1 回**（席を起きた順に）:
  1. 送れるなら、預かった `OnWindowStateRestore` を送る。
  2. 預かった頼みを判断し直す。待つ理由が替わったときだけ記録する。
  3. 理由が `user`・`script` で、`IconPresence` が `Gone`、`SessionAway` が無く、席が終わりに入っていなければ、`restore(IconLost)`。
  4. アイコン化している席が在れば、その窓を集めて `release_foreground` を 1 回呼ぶ。入った刻みには 200 ms 後の起床を預け、アイコンのメニューが後から前面を戻す場合も見る。
  5. 預かりが残っていれば 100 ms 後の起床を預ける（交代モードの `BLOCKED_RECHECK` と同じ間隔）。
- どの席にも部品が無ければ、席の表を 1 回見るだけで戻る。刻みは起こさない（10.1）。
- **送れなかったとき**（kanade が止まっている）: 警告を残し、窓の出し入れは続ける。
- 実行系の無い席（SHIORI へ結べずに起きたゴースト）には `Steady` が来ない。`system` の頼みは預かられたまま、復帰で捨てられる。メニューも台本も無いので、ほかの入口からは来ない。

#### sync_seat（直す所だけ）

- `sync_seat` の中で畳むのは、`HiddenPlan` の `by_swap` が真で、今と同じ条件（印の合わない OS の窓が在る）のときだけ。
- アイコン化している席が交代モードでも隠れたときは、印がもう付いていて上の条件に当たらない。表示中の席が隠れる 2 か所（`director.rs` の `take` の `from`、交代モードに入るときの `sync_all`）で、`by_swap` かつアイコン化している席だけ `fold_balloons` を直に呼ぶ。アイコン化していない席の動きは変わらない（10.2）。
- 消音は今と同じ所で行い、`HiddenPlan` の `hidden` に従わせる。

#### director（直す所だけ）

- `take` で表示を替えると決まったとき、原因が `SwitchCause::GhostSwitch`・`GhostCall` なら、`sync_seat(from)` の後、`sync_seat(to)` の前に `iconify::restore(world, to, SwapHandover)` を呼ぶ。盤の表示中の席はもう `to` なので、窓が出て手前に来る。
- 交代モードで隠れている席のアイコンのメニューから切り替えや「呼ぶ」を選んだときは、今の交代モードが `NotDisplayed` で断る（`handover.rs:37-38`）。この断りは変えないので、相手は戻らない。相手のアイコンのクリックで戻せる。

#### 席の寿命（直す所だけ）

- `reseat_session`: `GhostSeatCurrent` を入れ直す前に `forget_for_new_ghost`。窓を作る閉包はこの後の `Input` の段で動くので、`sync_seat` は必ず「アイコン化していない」を読む。順は `iconify_seat_tests.rs` の 1 本で固定する。
- `forget_for_new_ghost` が `Iconified` を外すと、前のゴーストのふつうのアイコンが 1 回送られ、続けて新しいアイコンが送られる。同じ呼び出しの中の 2 回の書き直しで、受け入れる。
- `on_notice` の `Steady` の腕: 切り替えの予約を下ろした後に `shiori_ready`。

#### ほかのゴーストへの失敗の理由（直す所だけ）

- `FailureReason::Minimized` を足し、`wire` は `minimized`。`reason_of` は `OtherGhostOutcome::Minimized` をこれに写し、名前は状態の番号のときと同じく受け手の本体側の名前にする。

### areka-kanade

```rust
// status.rs
pub enum ExecutionStateUpdate { NoUserBreak(bool), Balloons(Vec<BalloonBinding>), Minimizing(bool) }
// ExternalStates と ExecutionSnapshot に `pub minimizing: bool`
impl ExecutionSnapshot {
    /// 今、トークを始められるか（GET と NOTIFY の別と Reference3 が読む唯一の値）。
    pub fn talk_playable(&self) -> bool; // !(talk_active || minimizing)
}
// change.rs
Reloaded { scope: ReloadScope, /* アイコン化したまま読み直したか */ minimizing: bool }
// other_ghost.rs
pub enum OtherGhostOutcome { /* 今の 4 つ */ Minimized }
// schedule/other_ghost.rs
/// 名前つきの送り手のイベントを、受け手の状態で断る結果（`None` は断らない）。
pub(crate) fn other_ghost_refusal(state: &State, from: Option<&Arc<str>>) -> Option<OtherGhostOutcome>;
```

- `snapshot_with_choice` と `snapshot_without_talk` の両方が `minimizing` を写す。終了・切り替えの要求にも載る（6.4）。並びは `canonical_index` が決める。
- `boot::boot_start` は、由来が `Reloaded { minimizing: true, .. }` なら、`OnInitialize` を組む前に写しへ入れる。
- `on_second_change` の条件を `snapshot.talk_playable()` に替える。NOTIFY の返事は型の上で台本を運べないので、捨てる処理は書かない。GET か NOTIFY かを「今、話せるか」で決めている所は、今のコードではここ 1 か所である（`events.rs:333`）。
- `other_ghost_refusal`: `from` が `None`（`OnOtherGhostTalk`）と、`drop_reason` が在るとき（理由は今の `notfound` のまま）は `None`。`minimizing` なら `Minimized`。`on_event` は `drop_reason` の次に見て、`info!(other_ghost_event_not_accepted, reason = "minimized")` を残して送らない。殻は `input_of(event, &state)` で同じ答えを `OtherGhostReply` に控え、`answer` は控えが在ればそれを返す。
- `ALLOWED_EVENT_IDS` に `OnWindowStateMinimize`・`OnWindowStateRestore`、`ALLOWED_RESOURCE_IDS` に `hidebutton.caption` を、正典の URL つきで足す。

### wintf

#### foreground_release

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForegroundRelease {
    /// 前面は `hidden` の窓でなかった。
    NotHeld,
    Released,
    /// 渡す先へ渡せなかった。
    Refused,
}
/// 前面の窓が `hidden` の 1 枚なら、前面を受けられる窓へ渡す。
pub fn release_foreground(world: &World, hidden: &[Entity]) -> ForegroundRelease;

/// 渡す先になれるか（純粋）。
struct HeirFacts { ours: bool, visible: bool, minimized: bool, cloaked: bool, ex_style: u32 }
fn can_take_foreground(facts: &HeirFacts) -> bool;
```

- 渡す先は、いちばん手前から順に見て最初に `can_take_foreground` を満たす窓。見えていて、最小化も覆い隠しもされておらず、`WS_EX_TOOLWINDOW`・`WS_EX_NOACTIVATE` が無く、**自分のプロセスの窓でない**ものに限る（`window_band.rs:374` の `os_is_ours` を使う）。これで、ほかのゴーストの窓・設定の窓・areka のタスクバーのボタンの窓が外れ、Windows のタスクバーは `WS_EX_TOOLWINDOW` で外れる。無ければデスクトップの窓（`GetShellWindow`）に渡す。
- areka は前面のプロセスなので、`SetForegroundWindow` を呼べる条件を満たす（Microsoft の文書。実機は R2）。
- 刻みの中で呼ぶので、`WM_ACTIVATE` が入れ子で届く。窓の手続きは World を借りる前に始末する作りである（`wintf/src/runtime/wndproc_bridge.rs:31-71`）。
- `Refused` は続けて起きる間に 1 回だけ警告する。

### areka-reactor

```rust
pub enum Notice { /* 今の 5 つ */
    /// アイコンが通知領域に出た（真）・続けて断られて出ていない（偽）。替わったときだけ届く。
    IconPlaced { id: IconId, placed: bool },
}
// tray.rs
/// 時計の試し直しが続けてこの回数外れたら、出ていないと知らせる。
const ABSENT_AFTER_ROUNDS: u32 = 5;
impl<S: IconShell> TrayIcons<S> {
    /// 溜まった `IconPlaced` を取り出す。
    pub(crate) fn take_placed(&mut self) -> Vec<Notice>;
}
```

- `Slot` に、外れた試し直しの回数 `missed_rounds: u32` と、最後に知らせた値 `Option<bool>` を足す。`missed_rounds` は、`RetryDue` の 1 回が済んだ時に、まだ `pending` のアイコンの全部で 1 ずつ増やす。時間切れで 1 個しか試せなかった回も、残りを含めて数える。当たったときと `ShellRestarted` を受けたときに 0 に戻し、`set` では変えない。今の `refusals`（記録の段を決める数）には触らない。
- 当たったら真、`missed_rounds` が 5 に達したら偽、絵が 1 つも作れず当てられないときはすぐに偽を、替わったときだけ積む。
- `handle` の返り値は変えず、`install_tray` の呼び手が `handle` の後に `take_placed` を汲む。今のテストは変わらない。
- 試し直しと記録は変えない。偽を知らせた後に当たれば、真を知らせる。

### areka（本体）

#### icon_presence

```rust
/// `IconPlaced` を席に覚える。
pub(super) fn on_placed(world: &mut World, id: IconId, placed: bool);
/// 土台の状態と席ごとの覚えから `IconPresence` を求め、替わった席にだけ書く。`None` は土台が無い。
pub(super) fn sync(world: &mut World, foundation: Option<&FoundationState>);
```

| 土台 | 席の覚え | `IconPresence` |
| --- | --- | --- |
| 無い・`Stopped` | — | `Gone("no_foundation")` |
| `Unavailable(理由)` | — | `Gone` に理由の語（`runtime_missing`・`runtime_too_old`・`start_failed`・`ended`） |
| `Starting` | — | `Starting` |
| `Usable` | 無い | `Starting` |
| `Usable` | 真 | `Shown` |
| `Usable` | 偽 | `Gone("refused")` |

- 呼ぶのは `icon_actions::run`（毎刻み・`Input` の段）で、届いた知らせを捌いた後と、早く戻る 2 つの道の前。土台の知らせと状態の変化は刻みを起こすので、同じ刻みの `drive` が読む。

#### icon_actions（直す所だけ）
- `IconActivated`: `iconify::restore(IconClick)` を呼び、真なら `clicked(…, "restore")`、偽なら今の `raise_seat_windows`。アイコン化を待っている間のクリックは、待っている頼みを捨てて窓を手前に出す。
- `IconPlaced`: `icon_presence::on_placed`。

#### minimized_icon

```rust
/// アイコン化の間の元の値。`icon.minimize` が使えなければ `own` の絵を入れる。
fn minimized_own(
    own: &OwnIcon,
    written: Option<&str>,
    probe: impl FnMut(&Path) -> Result<(), String>,
) -> (OwnIcon, Option<UnusablePicture>);
pub(super) fn register(world: &mut World);
// icon_override.rs の SeatIcon に足す欄
//   minimize: MinimizeKeys          descript の icon.minimize と icon.minimize.interval の字
//   minimized: Option<OwnIcon>      アイコン化の間だけ在る元の値
```

- 絵を決める順は、`icon.minimize` を今の `icon_image::resolve` で解く → `probe_icon` で読めるかを見る → どちらかに失敗したら警告を残し、`own.image` を入れる。`own.image` が無ければ標準のアイコンになる（7.2）。書かれていないときは警告しない。
- 文言は `areka[Minimize]/{名前}`。長さと制御文字は今の `tip_units` が当てる。
- `Insert<Iconified>` の observer は `minimized` を組んで `send_current`、`Remove<Iconified>` の observer は `minimized` を消して `send_current` する仕事を積む。席が消えた後と `FirstExit` の後は何もしない。
- `send_current` は `compose(minimized があればそれ、無ければ own, script)` を送る。`seat_icons::sync_seat` は `minimize` を控え、席がアイコン化していれば `minimized` も組み直す（descript の読み直し・7.9）。
- `icon.minimize.interval` が書かれていれば、アイコン化したときに `tray_icon_minimize_interval_ignored` を残す（7.8）。

#### iconify_frame

| 欄 | 値 |
| --- | --- |
| 位置 | `SECTIONS` の「情報」の次（同じまとまりの末尾） |
| 項目名 | `(Some("hidebutton.caption"), Frame::Iconify, "アイコン化")` |
| `checked` | `Some(is_iconified)` |
| `enabled` | `is_iconified \|\| user_can_iconify` |
| 動作 | 選んだ時点でアイコン化していれば `restore(Menu)`、いなければ `iconify_by_user` |

- `iconify_by_user` の後に、`release_foreground` へタスクバーのボタンの窓（`TaskbarButtonWindow`）を渡して 1 回呼ぶ。アイコンから Windows の標準のメニューを開いたときは、この窓を前面にしたまま戻さない（`menu/trigger.rs:73-83`・`menu/win32.rs:49`）ので、放っておくと次の Alt+F4 が全部のゴーストを終わらせる。前面がこの窓でなければ何も起きない。
- 動作は選んだ時点の状態を見直すので、開いた後に状態が替わっても、断る決まりは同じに当たる。
- 図形は、窓が下の線へ畳まれる形を手で描く（`bell.svg` と同じ作り方・`menu-icons/README.md` の画風）。

## Data Models

| 部品・値 | 置き場 | 書き手 | 読み手 | 寿命 |
| --- | --- | --- | --- | --- |
| `Iconified` | 席の entity | iconify | seat_hidden・メニュー・minimized_icon | アイコン化の間。席の据え直しと降ろしで消える |
| 知らせ `MinimizeAsked` | 知らせの線 | window_state の相 | iconify::asked_by_script | 同じ刻みの取り出しまで |
| `IconifyDesk` | 席の entity | iconify | iconify | 据え直しで初めの値に戻る |
| `IconPresence` | 席の entity | icon_presence | iconify | 席と同じ |
| `IconPlacedMemo(bool)` | 席の entity | icon_presence | icon_presence | 席と同じ。最後に届いた `IconPlaced` の値 |
| `SessionAway` | World の資源 | iconify | iconify | 切り離しの間 |
| `SeatIcon` の `minimize`・`minimized` | 席の entity | seat_icons・minimized_icon | send_current | 席と同じ |
| `ExternalStates.minimizing` | kanade の `State` | `iconify` の知らせ・読み直しの起動の値 | `snapshot` の 2 つ | kanade と同じ |

- `Iconified` の在る無しと kanade の `minimizing` は、知らせが届くまでの間だけ食い違う。
- どれもファイルや記憶に書かない（9.6）。

**送るイベント**

| 名前 | 種類 | Reference0 | 時点 |
| --- | --- | --- | --- |
| `OnWindowStateMinimize` | NOTIFY | 今回の理由 | `minimizing` を立てる前・窓を隠す指令の前 |
| `OnWindowStateRestore` | GET | アイコン化を始めた理由 | `minimizing` を下ろした後・窓を出す印を外した後 |

## ほかの spec との約束

どの組も、**後に着地した側がつなぐ**。先に着地した側は、相手のためのコードを先に足さない（この spec の `on_session_connection` は、要件 13 をテストするために例外として作る）。

| 相手 | この spec が後に着地するとき | 相手が後に着地するとき |
| --- | --- | --- |
| `os-state-events`（13） | 向こうの `os_events.rs` の系で、手順 ⑷ の 1 つの変化を `broadcast` へ渡した直後に、先頭のイベントが `OnSessionDisconnect` なら `on_session_connection(world, false)`、`OnSessionReconnect` なら `true` を呼ぶ | 向こうが同じ 1 か所で同じ関数を呼ぶ |
| `surface-restore-event`（3.7・3.8・4.7・5.2・6.7） | `UserOperation::Minimize` を足し、パッシブモードの間だけ断る。`iconify_by_user` の頭で `refuse`、`user_can_iconify` で `refused` を見る。`talk_playable` に `minimizing` を足す。`other_ghost_refusal` は、向こうの関数でモードの次に `minimizing` を見る | 向こうが上の 2 か所に `refuse`・`refused` を足し、`talk_playable` に 2 語、`other_ghost_refusal` の先頭にモードの行を足す |
| `sakura-time-critical`（6.7） | 向こうの `timecritical` の判定の後に `other_ghost_refusal` を置く | 向こうが先頭に足す |
| `minute-hour-events`（5.2） | 向こうの `begin` の手順 3 と `OnMinuteChange` の組み立てを `talk_playable()` に替える。アイコン化の間のテストを足す | 向こうが `talk_active` でなく `talk_playable()` を読む |
| `tasktray-icon-animation`（7.8） | `icon.minimize.interval` の字を、`icon.interval` と同じ道で `OwnIcon` に添えて渡し、「働かせない」記録を消す | 向こうが同じことを行う |
| `check-script-arg-checks`（4.9） | `UNSUPPORTED_WINDOW_STATE` と、その行のテストの見本から `minimize` を外す | 向こうが `minimize` を未対応に数えない |
| `tasktray-balloon` | つなぎは無い。`Notice` と `events_allowed.rs` の行が隣り合う | 同左 |

**`os-state-events` のつなぎの場所を選んだ理由**: 向こうの `SessionWatch` は、同じ知らせの繰り返しを除き、スリープからの復帰を見分ける間（最大 2 秒）は知らせを待たせる。OS の知らせ `OsNotice::Session` に直につなぐと、`OnSysResume` より先に `OnWindowStateRestore` が出たり、同じ知らせで 2 回働いたりする。変化を配った後につなげば、向こうの判定をそのまま使え、終了の途中に何もしない決まり（手順 ⑴）にも従う。向こうの型・判定・イベントの順は変わらない。

**相手の文書へ渡す文**（文書だけのウェーブでは自分のフォルダの外を触れないので、次の棚卸で渡す）

| 相手 | 渡す文 |
| --- | --- |
| `os-state-events` | `tasktray-minimize` が先に着地していたら、`OnSessionDisconnect`・`OnSessionReconnect` の変化を配った直後に `areka_session::iconify::on_session_connection` を呼ぶ。設計は変えない。 |
| `minute-hour-events` | 話せるかどうかは `ExecutionSnapshot::talk_playable()` を読む。`tasktray-minimize` のアイコン化の間は、話していなくても話せない。 |
| `surface-restore-event` | `talk_playable`・`other_ghost_refusal` は、先に着地した側が作った関数に語を足す。`seat_hidden` に「アイコン化している」を混ぜる必要は無い（アイコン化の間の `OnSecondChange` は NOTIFY なので、判断に進まない）。 |

### ファイルの重なり

| spec | 重なるファイル | 重さ |
| --- | --- | --- |
| `tasktray-ghost-icon` | `reactor/{mod,seat_icons,icon_override}.rs` | 先に着地が要る |
| `tasktray-icon-animation` | `reactor/seat_icons.rs`・`icon_override.rs`・`catalog.rs`・`tray.rs` | 重い。直列 |
| `popup-menu-shell-look`・`start-menu-entry` | `menu/{mod,layout,captions,icons}.rs` と数のテスト | 重い。直列 |
| `surface-restore-event`・`sakura-time-critical` | `status.rs`・`schedule/{types,events,other_ghost}.rs`・`actor_other_ghost.rs`・`other_ghost_failure.rs`・`menu/` | 中。直列 |
| `os-state-events`・`minute-hour-events`・`tasktray-balloon`・`desktop-change-events`・`now-playing-events`・`update-check-options` | `events_allowed.rs`・`events_tests.rs`（末尾に行を足す）・`tray.rs`（`tasktray-balloon`） | 軽い |

## Error Handling

断る・預かる・失敗するときは、台本を止めず、メッセージボックスも出さない。戻すことは断らない。

| event | 段 | 欄 | いつ |
| --- | --- | --- | --- |
| `iconify_entered` | info | seat・ghost・reason・waited（預かった後か） | アイコン化した（11.1） |
| `iconify_left` | info | seat・ghost・reason・trigger（`icon_click`・`menu`・`icon_lost`・`session_reconnected`・`swap_handover`）・why（`icon_lost` のとき、`IconPresence::Gone` の語）・displayed（交代モードで表示中か） | 戻した（11.1） |
| `iconify_refused` | 理由 `script` でアイコンが使えないときは warn、ほかは info | seat・ghost・reason・why | 断った（8.2・9.4） |
| `iconify_waiting` | info | seat・ghost・reason・why | 預かった・待つ理由が替わった |
| `iconify_ignored` | info | seat・ghost・reason・why（`already`・`already_waiting`） | 何もしなかった（4.3） |
| `iconify_dropped` | info | seat・ghost・reason・why（`new_ghost`・`session_reconnected`・`superseded`・`icon_click`） | 預かりか状態を、イベントなしで消した |
| `iconify_event_waiting` | info | seat・ghost・name | `OnWindowStateRestore` を預かった |
| `iconify_event_undelivered` | warn | seat・ghost・name | kanade へ送れなかった |
| `iconify_foreground_released` | debug | seat の数 | 前面を渡した |
| `iconify_foreground_refused` | warn | seat の数 | 前面を渡せなかった（続く間は 1 回） |
| `tray_icon_minimize_image_unusable` | warn | seat・ghost・file・reason | `icon.minimize` が使えない（7.2） |
| `tray_icon_minimize_interval_ignored` | info | seat・ghost・value | 間隔を働かせなかった（7.8） |
| `tray_icon_placed` | info | seat・ghost・placed | アイコンの出た・出ていないが替わった |

## Testing Strategy

本物の通知領域・前面・SHIORI に頼らない。通知領域は `FakeTray` と `FakeShell`、kanade は受信箱、席は `add_seat_for_test`、時計は注入した時刻、前面と重なりは wintf の代役を使う。組み立てと実行には Windows が要る。

### Unit Tests
- `judge_tests.rs`: 3 つの理由 × 判断の表の 8 行。複数の事実が重なったときに、上の行が勝つこと（1.8・4.3・8.2・8.3・9.4・13.4）。
- `window_state_cue_tests.rs`: `minimize` だけが指令になり、`Minimize`・空・`minimized` は読めない値のままで、第 3 引数は記録されること（4.6・10.3）。`\1` の中でも同じ指令になること（4.5）。
- `minimizing_tests.rs`: `Status` の並びと、終了・切り替えの要求にも載ること（6.4）。話していないときの `OnSecondChange` が NOTIFY・Reference3＝`0` で、戻ると GET・`1` になること（5.2）。`RaiseEvent` → `Minimizing(true)` と `Minimizing(false)` → `RaiseEvent` の順で、2 つのイベントに載らないこと（6.5）。読み直しの起動の `OnInitialize` から載ること（9.2）。`from` の在るイベントだけが `Minimized` で断られ、終了の保留中は今の答えのままであること（6.7）。
- `tray_placed_tests.rs`: 初めて出たときに真が 1 回・試し直しが 4 回外れても何も出ず、5 回目に偽が 1 回・断られている間に `Set` を 10 回送っても偽が出ないこと・時間切れが続く 2 個のアイコンが同じ回に偽になること・立ち上げ直しの知らせで数が 0 に戻ること・その後に当たれば真・立ち上げ直しですぐ当たれば何も出ないこと（8.4）。絵が作れないときの偽。
- `foreground_release_tests.rs`: 隠した窓が前面でなければ何もしない・道具の窓と最小化した窓を飛ばす・隠した窓を選ばない・自分のプロセスの、道具の窓でない見える窓（タスクバーのボタンの窓の形）を飛ばす・候補が無ければデスクトップ（1.6）。
- `minimized_icon_tests.rs`: 絵を決める 4 通り（使える・書かれていない・見つからない・読めない）と警告の数（7.1〜7.3）。文言（7.4）。

### Integration Tests（World を使う）
- `iconify_tests.rs`: 3 つの入口それぞれで、受信箱に NOTIFY・`Minimizing(true)`、戻すと `Minimizing(false)`・GET の順に 1 回ずつ届き、Reference0 が始めた理由であること（6.1〜6.3）。2 体の片方だけに印が付き、もう片方の受信箱が空であること（1.2）。クリック 2 回で GET が 1 回・`Raise` の列に席の窓の全部が入ること（2.2・2.5）。隠している間に足したスコープの窓が、印つきで生まれること（1.3）。バルーンの滞在を付けてから隠すと、時間切れが今と同じ時刻に来ること（5.5・11.4）。選択肢を出したまま隠して戻すと、`target_visible` が真のままであること（5.6）。
- `iconify_wait_tests.rs`: 起動の挨拶のタグが `Steady` の後に 1 回だけ入ること（4.8）。アイコンの起動中に預かり、`Shown` で入り、`Gone` で断って警告すること（8.3）。メニューの門とドラッグを解いた刻みに入ること（1.8）。預かりの間の 2 つ目の頼みが先の理由を変えないこと。預かりの間にアイコンをクリックすると、頼みが捨てられ、後から隠れないこと。
- `iconify_seat_tests.rs`: 据え直しで `OnWindowStateRestore` が 0 件・次の窓が見えること（9.1・R5 の順）。SHIORI だけの読み直しで状態が残り、その間に戻すと GET が `Steady` の後に 1 回届くこと。送り出しの間の頼みは預かられ、`minimizing` だけが先に立たないこと（9.2）。「終了」「すべて終了」で握手を通ること（9.3）。切り替えの送り出しの途中で断ること（9.4）。隠して降ろしても位置の記憶の書き込みが 0 件であること（9.9）。
- `iconify_swap_tests.rs`: 2 つの状態の 4 通りの組み合わせで窓が出るのは 1 通りだけ（9.7）。隠れた席のクリックで表示が替わらず GET が 1 回（9.8）。切り替えと「呼ぶ」で戻り、待ち行列の番では戻らないこと（9.10）。表示が替わっても 2 つのイベントが 0 件（6.8）。アイコン化したまま交代モードで隠れたときだけ 1 回畳むこと（D2）。
- `iconify_session_tests.rs`: `system` で全部隠れ、復帰で `system` だけが戻ること。`user` と `script` の席の受信箱が空のままであること。切り離しの間に据えた席が見えること。アイコンが無くても隠れること。預かりの途中で復帰すると 0 件であること。切り離しの間にアイコンが消えても戻らず、復帰の後に戻ること（13.1〜13.5・8.4）。
- `icon_presence_tests.rs`・`icon_actions_tests.rs`: 土台と覚えの表・`IconActivated` の振り分け（2.1・2.8）。
- `minimized_icon_tests.rs`: 差し替えの 4 通り（無い・絵だけ・文言だけ・両方）で、差し替えていない側だけが替わり、取り消すと最小化用の値になること（7.5・7.6）。名前の書き直しで組み直すこと（7.9）。戻すと元の値（7.7）。
- `iconify_frame_tests.rs`: 位置・項目名・印・選べない状態が、WinUI3 と Win32 の計画で同じこと（3.1〜3.6）。開いた後にアイコンが使えなくなると断ること。Windows の標準のメニューから選んだとき、タスクバーのボタンの窓に前面が残らないこと（1.6）。
- 今の動きの固定（1.4・1.5・1.7・2.9・6.6・8.5）: それぞれの部品のテストに、アイコン化した席の 1 例を足す。1.4 には「話すときに手前に出る」を入れた席も含める。
- 使わない間（10.1）: 状態を 1 度も付けない World で `drive` を回し、受信箱・`FakeTray`・帯の列・起床の頼みがどれも 0 であること。

**直す前の動きを赤にするテスト**（検証の重大な指摘 2 件）: ⑴ 渡す先の候補の先頭にタスクバーのボタンの窓の形を置き、自分のプロセスの判定を外すと赤になる。⑵ 断られている間に `Set` を 10 回送り、`set` で数える作りだと偽が出て赤になる。どちらも、判定を外した版で赤になることを 1 度確かめてから、直した版で通す。

### E2E
- `iconify_round_trip_tests.rs`: 偽の SHIORI と本物の kanade・再生で、`あ\w9\![set,windowstate,minimize]い` を流す。タグの前の字と待ちの後に隠れ、続きが最後まで流れ、クリックで復帰の台詞が出ること（4.1・4.2・5.1・5.3）。
- `iconify_real_run.rs`（Windows 11・画面のロックを外した机）: 11.6 の 6 つ。結果は spec のフォルダの `measurements.md` に残す。

## Windows でしか測れない値

**最初のタスクは R6（SSP）と R2・R3（前面とマウス）を測ることにする。** R1 は、隠す・戻すが動いた時点ですぐ測る。

| 番号 | 測ること | 仮の答え | 外れたら直す所 | 骨組みが変わるか |
| --- | --- | --- | --- | --- |
| R1 | 戻した最初のフレーム。隠れている間に表情・大きさ・拡大率が替わったとき、バルーンが開いたままのとき、同じ刻みに絵が替わったとき | 隠れている間も描かれているので、今の絵が出る。手前に上がってから出る | wintf の指令の流し方（絵の確定の後に出す指令を流す）。1 フレーム遅らせる直しは採らない（brief の制約） | 変わらない。`iconify` は印を外すだけのまま |
| R2 | 前面の窓を隠した後、キーがどこへ届くか。メニュー（キャラクター・アイコンの両方）から選んだとき | `release_foreground` が、手前から最初の普通の窓へ渡す | `foreground_release.rs` の渡し方か、選ぶ条件だけ。渡せないなら、アイコン化で隠す前面の窓だけ `SWP_NOACTIVATE` を外して隠す（交代モードの指令は変えない） | 変わらない。呼ぶ所は `drive` の 1 か所 |
| R3 | 隠した窓に `WM_MOUSELEAVE` が届くか | どちらでもよい | 無し。届けば同じ始末がもう 1 回走るだけで、届かなくても `leave_windows` が済ませている | 変わらない |
| R4 | `dot_sakura` が NOTIFY の `OnWindowStateMinimize` で `freeze` を立てるか | 立てる | 無し。立てなくても `OnSecondChange` は NOTIFY なので話さない。互換の記録に結果を書く | 変わらない |
| R6 | SSP で、2 つのイベントの `Status` に `minimizing` が載るか。`OnWindowStateMinimize` が GET か NOTIFY か | 載らない。NOTIFY | 載るなら `enter`・`restore` の中で送る順を入れ替え、6.4・6.5 を直す。GET なら、`enter` の種類の値と 6.1 を直す | 変わらない。ただし、SSP の既定が「台詞を見せてから隠す」で、それに合わせると決め直すなら、**台詞の終わりを待つ状態が増えて骨組みが変わる**。そのときは止めて開発者に報告する（Q2 で採らないと決めた案である） |
| R7 | エクスプローラーを立ち上げ直したとき、時計の試し直しが何回続けて外れるか | 4 回まで | `ABSENT_AFTER_ROUNDS` の値 | 変わらない |
| R8 | `icon.minimize` の `probe_icon` を主スレッドで呼ぶ時間 | `tasktray-ghost-icon` の W1 と同じ（`.ico` と 256×256 の PNG は 16 ms 以下） | W1 が外れて背景へ移っていたら、`minimized_icon` も同じ道に載せる。結果が来るまでは `icon` の絵を出す | 変わらない |

R5（席の据え直しと、窓を作る閉包の順）は、コードで確かめた（上の「Existing Architecture Analysis」）。

## Security Considerations

- `icon.minimize` は descript の値で、`icon` と同じ囲いの判定を通る。ゴーストのフォルダの外は読まない（7.3）。
- 外から届いた台本でもアイコン化できる（4.4）。戻す道はアイコンに必ず在り、無いときは断るので、外の台本がゴーストを隠したままにはできない。
- 前面を渡すのは、前面が自分の隠した窓のときだけである。ほかのアプリの前面は動かさない。

## 作る順

1. 測り（1〜2）: R6・R4（SSP と検体）、R2・R3（小さな確かめ）。
2. kanade（3）: `Status` と `talk_playable`／イベント・資源・読み直しの起動／`minimized` の断り。
3. タグと部品の型（1）、`leave_windows`（1）、`release_foreground`（1）。
4. `judge` と `iconify`・`sync_seat`（3）。ここで R1 を測る。
5. 席の寿命・読み直し・交代モード・利用者の切り替え（3）。
6. `IconPlaced` と `icon_presence`（2）、`minimized_icon`（1）、クリックの振り分け（1）。
7. メニューの枠と図形（2）。
8. つなぎ（1）: 先に着地した相手とつなぎ、まだの相手には渡す文が届いているかを見る。
9. 通しのテスト（1）・実機（1）・文書（2）。

タスクの数は `tasks.md` が持つ。2・3・6 の `IconPlaced` は互いに触るファイルが無く、並べられる。

## 設計の話し合いで決めたことと、残る危険

2026-12-30 の話し合いで、全部を承認した。

| # | 決め | 理由 | ほかの案 |
| --- | --- | --- | --- |
| 1 | アイコンが「断られている」とみなすのは、2 秒ごとの試し直しが 5 回続けて外れたとき（約 10 秒） | 試し直しに終わりが無く、要件 8.4 の「試し直している途中を除く」の境が要る | 1 個ずつの断りでは自動で戻さず、8.1・8.2 だけに使う |
| 2 | 別れの台詞・切り替えの送り出し・SHIORI だけの読み直しの途中に戻したときは、窓はすぐ出し、`OnWindowStateRestore` は送れるようになるまで預かる。席が終わるか次のゴーストになったら送らない | kanade は定常でない間のイベントを捨てる | 送れるようになるまで窓も出さない／捨てて記録だけ残す |
| 3 | 画面が切り離されている間は、アイコンが使えなくなっても自動で戻さず、復帰の後に戻す | 8.4 と 13.3 が両方当たるので、誰も見ていない間にイベントを送らない方を採る | 切り離しの間でも 8.4 を行う |
| 4 | 順番待ちの台本を持つ隠れたゴーストを戻したときも `OnWindowStateRestore` を送る。返った台本は待っていた台本に替わる | 9.8 は送ると書き、交代モードの決まりは順番待ちの席へ送らないと書く。`\![raiseother]` の先例に合わせた | 順番待ちの間だけ送らず記録する |
| 5 | 台本のアイコン化は、ほかのゴーストのメニューが開いている間も待つ | メニューの門がアプリに 1 つしか無い | 門に席を持たせる（`areka-input` の変更が増える） |
| 6 | 復帰のときは `OnSessionReconnect` → `OnWindowStateRestore` の順に送る | 向こうの設計を変えずにつなげる | 逆の順（配る前につなぐ） |
| 7 | アイコン化を待っている間にアイコンをクリックしたら、待っている頼みを捨てる | 捨てないと、手前に出した窓が後から消える | 取り消せないままにする |
| 8 | メニューの図形は手で描く | 生成には外の有料のサービスが要り、`bell.svg` の先例が在る | 今の原本と同じ生成の手順で作る |

残る危険:
- **席を据え直すとき、前のゴーストのふつうのアイコンが一瞬送られる。** 2 回の書き直しは同じ呼び出しの中で続くので、見えない見込みである（未確認）。
- **ドラッグの途中で画面が切り離されると、ドラッグ中の窓を隠す。** ボタンを離した知らせが来るかは確かめていない。来ない間は、今と同じくバルーンの時間切れが止まる。
