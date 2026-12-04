# 設計: multi-ghost-runtime

## Overview

**目的**: areka が 2 体以上のゴーストを 1 つのプロセス・1 つの World の中で同時に動かすための「席と区別」を作る。ゴーストごとに席を持ち、窓・重なりの鎖・入力・メニュー・バルーン・台本の再生・kanade の知らせ・切り替え・読み直し・MCP の宛先・`\![move]` の他のゴーストの基準を、どの席のものかで分ける。

**利用者**: SSP から乗り換えて複数のゴーストを並べる利用者（後の `ghost-call` で入口が開く）と、この上に止まり方（`multi-ghost-closing`）・呼ぶ働き（`ghost-call`）・劇（`play-package`）を作る開発者。本 spec の間は 2 体目は検査用の入口からだけ起き、利用者に見える振る舞いは変わらない。

**変えるもの**: World に 1 つずつ置いていた「ゴーストの置き場」（`GhostSlot`・起動ごとに差し替わる結線・窓の正本 `GhostWindows`・配置の台帳・wintf の重なりの鎖 `ZOrderChainPlan`・kanade の知らせの受け口 `KanadeNoticeRx`・起動の文脈の `current`）を、席の識別子を鍵にした 3 つの器（席の entity の Component・席の表 `GhostSeatMap<T>`・席の識別子つきの窓の印）へ移す。操作は必ず席の識別子を明示して下へ渡し、「今処理中の席」のような暗黙の現在値は置かない。

### Goals

- 2 体以上の席を同時に持ち、どの出来事も「どの席のものか」を型で運ぶ（取り違えを型で防ぐ）。
- 1 体だけ動かす今の使い方は、終了の握手から `ghost_quit` までを含めて今と同じ振る舞いのまま。
- 2 体の World を決定論テストで組み、11 の区別のそれぞれで漏れが無いことを確かめる。
- `multi-ghost-closing` が席ごとの止まり方・切り替え・記憶の並びを、本 spec の席の表と送り主つきの知らせの上にそのまま作れる。

### Non-Goals

- 1 体だけの終了（`OnClose`）・`OnCloseAll`・最後の 1 体／すべて終了／OS のシャットダウンの順・席ごとのゴーストの切り替え・起動中の印と記憶の並び・前回の並びの復元・メニューの「終了」と「すべて終了」の出し分け（`multi-ghost-closing`）。
- 利用者向けの「他のゴーストを呼ぶ」・`\![call,ghost]`・`OnGhostCalled`／`OnOtherGhostClosed` ほか（`ghost-call`）。
- ゴースト同士の掛け合い・消滅・3 人目からのキャラクター窓・タスクトレイ・設定画面。
- ゴーストごとにプロセスや World を分けること。
- kanade・SHIORI・プロパティのスレッドの記録に席の欄を足すこと（要件 1.3 の確定どおり名前の欄のまま）。

## Boundary Commitments

### This Spec Owns

- 席の識別子 `GhostSeatId`（プロセスの中で使い回さない番号）と、席の表（起きた順）・席の entity・席の識別子つきの窓の印。
- 席ごとの結線の器 `GhostSeatMap<T>` と、席を降ろしたときにすべての器から席を消す手順（`GhostSeatForgetters`）。
- 席ごとの窓の側の状態（`GhostWindows`・配置の台帳・初回の配置の確定・閉じた回数ほか）の持ち方と、席だけを閉じる `close_windows_for_restart(world, seat)`。
- wintf の重なりの鎖の受け口を「鍵つきの複数の鎖」に広げる契約（鍵の意味は wintf は知らない）と、areka の側の鎖の出し方（席の識別子を鍵にする）。
- 入力・メニュー・ドロップ・インストール・更新・readme・ユーザーの中断・選択肢の配り先を、窓の entity → 席の識別子 → 席の結線で引く道。
- kanade の知らせを席ごとの channel で受け、席の識別子を付けて捌く終わりの相。
- 切り替え・読み直しの予約と「最中なら断る」判定を席ごとにすること、2 体以上の間のゴーストの切り替えを断ること。
- アプリが終わるときに全部の席を降ろす繰り返し（終了を起こした席は今の握手の道、ほかは今の強制終了の道）。
- 検査用の入口（本番の関数 `boot_extra_seat`・文書に載せない起動の引数 `--test-extra-ghost`・`test-support` の 2 体の World の支え）。
- MCP の `get_active_ghost_list` の全員の一覧（CRLF・末尾の改行なし）と `ghost_name` の宛先の解き方（省けば最も後に起きた席）。
- `\![move]` の基準の「本体側名」「本体側名/ID」を走っている席の窓へ解くこと。
- 本体の側の記録（席・窓・入力・配置・毎フレームの処理・MCP）に `seat` と `ghost` の欄を載せる決まり。
- 先に行うファイルの分割（`ghost_switch.rs`・`areka-placement/src/lib.rs`・`zorder_chain_apply.rs`）。

### Out of Boundary

- 席ごとに止まる流れ（1 体の `OnClose`・`OnCloseAll`・最後の 1 体の判定）・席ごとの切り替え・App の範囲の記憶を UI のスレッド 1 か所へ集めること・記憶の並び・`OnBoot` の Reference6／7 をゴーストごとに出すこと（`multi-ghost-closing`）。本 spec は「どの席の終了でもアプリを終える」今の振る舞いを保つ。
- kanade（`areka-kanade`）・SHIORI・sylphya・seriko の作り方と、そのスレッドの記録。
- `crates/areka-ghost/src/runtime.rs` と `crates/areka-session/src/boot_config_ghost_wiring_tests.rs`（同じウェーブの約束・本設計は触らない）。`crates/areka/src/session_tests/boot_config_module_policy_tests.rs` は 2 か所だけ変える（`install_boot_context` の送り口の引数を外す・`BootContext` の欄の名前 `current` → `startup`）。`shiori4-com-retire` の着地を取り込んでから直す（両セッションで合意済み・相手は同じファイルの別の行を変える）。
- 利用者向けの入口（メニューの「他のゴーストを呼ぶ」・さくらスクリプト・README の記述）。
- 劇を起こす入口（`play-package`）。

### Allowed Dependencies

- クレートの向き: `wintf` → `areka-placement` → `areka-runtime` → `areka-input` → `areka-session` → `areka`（本体）。新しい型はそれを使う最も下のクレートに置く（`GhostSeatId`・`GhostSeatMap<T>`・窓の印の席は `areka-placement`）。上向きの import は不可。
- wintf は areka を知らない。鎖の鍵は wintf にとって意味の無い `u64` の新しい型 `ZOrderChainKey`。
- `areka-ghost` の `boot_with_balloon(…, Option<Sender<KanadeNotice>>, …)` をそのまま使う（`runtime.rs` は変えない）。
- `bevy_ecs`（ワークスペースの版のまま）の Component・Resource・NonSend・Component の hook。新しい外部クレートは足さない。

### Revalidation Triggers

- `GhostSeatId` の振り方（使い回さない・切り替えで保つ）や席の表の順（起きた順）を変えるとき → `multi-ghost-closing`・`ghost-call`・MCP の宛先の試験を見直す。
- `GhostSeatMap<T>` に新しい器を足すとき → `GhostSeatForgetters` に消し方を足す（足さないと席を降ろしても残る）。
- `ZOrderChainPlan` の鍵つきの形・`CrossOwnerLink.key` を変えるとき → wintf の鎖の試験と areka の鎖の出し方を見直す。
- `SessionHooks` の関数の引数（席の識別子）を変えるとき → areka-runtime の相の全部。
- `KanadeNotice` の受け方（席ごとの channel）を変えるとき → `multi-ghost-closing` の止まり方。
- `--test-extra-ghost` を利用者向けにするとき → `dist/README.txt` と要件 10.3（本 spec では変えない）。

## Architecture

### Existing Architecture Analysis

- **1 体前提の置き場が広い**: `GhostSlot`（本番 15 ファイル）・`RuntimeWiring`（本番 16 ファイル 20 か所）・`GhostWindows`（本番 26 ファイル）・`BootContext.current`（本番 20 ファイル）・`SessionHooks`（10 本の `fn(&World)`）・配置の台帳（`ChainFinalized` ほか 12 種）・wintf の `ZOrderChainPlan { chain: Option<ChainPlan> }`。どれも起動ごとに `insert_*` で置き換わる＝2 体目を今の道で起こすと 1 体目を上書きする。
- **型の制約**: `RuntimeWiring`（`Rc<RefCell<…>>`・`EmoPresenter`）・`MouseWiring`（`Box<dyn FnMut>`）・受信端（`Receiver` は `!Sync`）は `Send + Sync` でないので Component にも Resource にもできない。Entity と座標だけの窓の側の値は Component にできる。
- **使える型**: `frame_system` は `RuntimeWiring` を取り出して相を回し戻す形（席の数だけ回せる）。入力のハンドラは wintf の窓ごとの手続き `fn(&mut World, …, entity, …)` で、触られた窓の entity を受け取る（窓の印から席を引ける）。`MouseWiring` の押下・出入り・ホイールは窓の entity が鍵で、`CharCursors` も entity が鍵（席に分けなくてよい）。kanade・SHIORI・sylphya・seriko・loop ticker・時刻のイベントは起動ごとに作られ、もうゴーストごとに独立している（要件 1.7・5.4 は今の作りで満たす）。
- **知らせの送り口は `runtime.rs` の外で作れる**: `Sender<KanadeNotice>` は `main.rs` が 1 本作り、`GhostBootInputs.kanade_stop` → `boot_ghost`／`boot_ghost_strict` → `wire_runtime` → `runtime_boot::boot_runtime` → `boot_with_balloon` と渡るだけ。
- **守る型**: 「イベントを投げ、さくらスクリプトが返ったら再生する」流れ・終了の握手 → `run_ghost_quit_phase` → `quit_app` の道・`close_windows_for_restart` → `reopen_ghost_windows` の切り替えの道は、席の識別子を足すだけで形を変えない。

### Architecture Pattern & Boundary Map

**選んだ形**: 席の識別子を明示して渡す「席の表」（ギャップ分析の案 D）。

- 窓の側の値（`Send + Sync`）＝**席の entity の Component**。席を 1 つの entity にし、`GhostWindows`・配置の台帳・初回の配置の確定・閉じた回数・起動の決め（`GhostSeatCurrent`）を付ける。`Added<ChainFinalized>` のような変化の検出が席ごとに効き、席の entity を despawn すれば窓の側の状態がまとめて消える。
- `!Send` の結線＝**席の表 `GhostSeatMap<T>`**（NonSend・`BTreeMap<GhostSeatId, T>`）。クレートごとに自分の型で持つ（`GhostSeatMap<RuntimeWiring>`・`GhostSeatMap<MouseWiring>`・`GhostSeatMap<MenuWiring>` …）。
- 窓の entity＝**窓の印に席**。`GhostWindowMarker { seat }` が全部のゴーストの窓に付き、`seat_scope(world, entity)` で `(GhostSeatId, scope)` を引く。
- 「操作を起こした席」は入口で決めて引数で下へ渡す。入口は 5 種類だけ: 窓の entity（入力・メニュー・ドロップ）・席の繰り返し（毎フレームの相・受け口の汲み出し・終わりの相）・MCP の宛先・台本（その席の kanade から来た受け口）・注文に載せた席（インストール・更新）。

```mermaid
graph TB
    subgraph Bin
        Cli[cli parse test extra ghost]
        Mcp[mcp resolve]
        Menu[menu drop install update]
    end
    subgraph Session
        Seats[GhostSeats table]
        Extra[boot_extra_seat]
        Quit[quit phase per seat]
        Switch[switch reload per seat]
        End[shutdown all seats]
    end
    subgraph Input
        Route[seat routing of pointer choice break]
    end
    subgraph Runtime
        Frame[frame_system per seat]
        Hooks[SessionHooks with seat]
        Move[move other ghost base]
    end
    subgraph Placement
        SeatCore[GhostSeatId GhostSeatMap seat entity]
        Windows[per seat windows and ledgers]
        Compose[publish chain per seat]
    end
    subgraph Wintf
        Chains[ZOrderChainPlan keyed chains]
    end
    Cli --> Extra
    Extra --> Seats
    Mcp --> Seats
    Menu --> Seats
    Route --> SeatCore
    Seats --> SeatCore
    Quit --> Seats
    Switch --> Seats
    End --> Seats
    Frame --> Windows
    Frame --> Hooks
    Hooks --> Seats
    Move --> SeatCore
    Windows --> SeatCore
    Compose --> Chains
    Frame --> Compose
```

**守る型**: 起動ごとに部品を作る道・終了の握手・切り替えの「閉じて開き直す」道・ファサードで割る分割の型（`structure.md`）・テストの兄弟ファイルの型。

**新しい部品の理由**: 席の表と席の entity は「1 つだけ」の置き場を N へ広げる唯一の器。`GhostSeatForgetters` は器が 3 クレート＋本体に散るので、席を降ろすときの消し漏れを 1 か所で防ぐため。検査用の入口は利用者向けの「呼ぶ」が無い間の唯一の 2 体目の道。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| ECS | bevy_ecs（ワークスペースの版のまま） | 席の entity と Component・NonSend の席の表・Component の hook（`GhostWindowMarker` の on_remove） | 新しい依存なし |
| UI 基盤 | wintf（木の中） | 鍵つきの重なりの鎖 | 鍵は `u64` の新しい型 |
| 知らせ | `std::sync::mpsc` | 席ごとの `KanadeNotice` の channel | 中継スレッドは作らない |
| 記録 | tracing | 行ごとの `seat`・`ghost` の欄 | span は `get_log` の履歴に載らないので使わない |

## File Structure Plan

### 先に行う分割（最初のタスク・振る舞いを変えない純移動）

| 元のファイル（行数） | 分け方 | 結果の見込み |
|---|---|---|
| `crates/areka-session/src/ghost_switch.rs`（970） | ファサードに型・`end_switch`・再輸出・テストの接続を残し、`ghost_switch_entry.rs`（`ChangeRx` と汲み出し・`request_ghost_switch(_with)`・`reserved`・`resolve_switch_target`・`accept_switch`）・`ghost_switch_notice.rs`（`on_ghost_stopped`・`on_notice`・`record_steady_memory`）・`ghost_switch_boot.rs`（`switch_to`・`switch_to_default`・`take_down`・`boot_into`・`set_stage`・`fatal`）へ | 約 250／310／200／270 行。テストが `super::*` で引く非公開の項目はファサードから `pub(super) use` で見せる |
| `crates/areka-placement/src/lib.rs`（915） | 550〜779 行（scope の windowposition の読み・合わせ・語彙）を `scope_windowposition.rs` へ、449〜549 行（バルーンのずらしの作者倍率）を `balloon_offset_scale.rs` へ。外から引く名前は `pub use` で同じ道に残す | lib.rs 約 585 行 |
| `crates/wintf/src/ecs/window/zorder_chain_apply.rs`（897） | ファサード（問い合わせの型・系・鍵ごとの回し・`nudge_round`）に、`zorder_chain_apply_exec.rs`（命令の実行・離れる窓の切り離し・帳簿の区間）・`zorder_chain_apply_pair.rs`（組の結び目の外しと戻し）・`zorder_chain_apply_nudge.rs`（後押しと順の測り）・`zorder_chain_apply_os.rs`（`hwnd_of` と OS の口 6 本）を `#[path]` の子として | 約 360／250／170／75／110 行。`zorder_chain_apply_tests.rs` の `include_str!` の構造テストは兄弟ファイルも走査し、差し替えの目印を `_os.rs` へ移す |

伸びる見込みで 1,000 行に近いファイル（`spawn.rs` 791・`drain_resnap.rs` 784・`boot_config.rs` 775・`reload.rs` 758・`frame/switch.rs` 747・`update/desk.rs` 739・`install/desk.rs` 701）には新しい手続きを足さず、席を引く処理は下の新しいファイルに置く。`ghost_switch_test_support.rs`（842）にも足さず、2 体の支えは新しいファイルに置く。各タスクの終わりで `file_length_guard_test.rs` を回し、例外表には足さない。
- `crates/areka-placement/src/follow/window_move.rs`（1,177 行・行数の見張りの例外表 `OVER_LIMIT_ALLOWED` に載る既存の例外）は伸ばさない。`GhostWindows` を読む 2 か所（795 行の既定位置の追跡・986 行のバルーンの上限の関門）を、席を引く形にするときに兄弟のファイル（`window_move_default_pos.rs`・`window_move_balloon_limit.rs`）へ出す。その結果 1,000 行以下になったら、見張りの試験は例外表に載ったまま 1,000 行以下のファイルを赤にするので、表から外し件数 `OVER_LIMIT_ALLOWED_COUNT` を 1 つ減らす（表に足すのではない）。
- `spawn.rs`（791）は窓の印の席と on_remove の hook の書き換えだけにし、閉包が席の entity に状態を付ける手続き・ハンドラを新しい席の窓にだけ付ける絞りは `seat_windows.rs` に置く。

### 新しいファイル

```
crates/wintf/src/ecs/window/
├── zorder_chain_apply_exec.rs       # 分割（上表）
├── zorder_chain_apply_pair.rs       # 分割（上表）
├── zorder_chain_apply_nudge.rs      # 分割（上表）
└── zorder_chain_apply_os.rs         # 分割（上表）
crates/areka-placement/src/
├── seat.rs                          # GhostSeatId・GhostSeat・GhostSeatIndex・GhostSeatNames・GhostSeatMap<T>・GhostSeatForgetters・seat_scope・seat_entity
├── seat_tests.rs                    # 席の表・印からの引き・消し漏れの試験
├── seat_windows.rs                  # 席の entity の窓の側の状態の引き口（seat_windows/seat_windows_mut ほか）・席ごとの閉じた回数・閉包が席の entity に状態を付ける手続き・ハンドラの席の絞り
├── follow/window_move_default_pos.rs     # window_move.rs から出す既定位置の追跡（席を引く形）
├── follow/window_move_balloon_limit.rs   # window_move.rs から出すバルーンの上限の関門（席を引く形）
├── scope_windowposition.rs          # 分割（上表）
└── balloon_offset_scale.rs          # 分割（上表）
crates/areka-runtime/src/
├── frame/seat_loop.rs               # frame_system の席ごとの繰り返し（席の結線の取り出しと戻し）
├── frame/move_base_wait.rs          # \![move] の基準の窓の居場所と初めの面の待ち（基準が他の席の窓でも引く）
├── frame/drain_resnap_defer.rs      # 起動時の鎖の確定の見送りを席ごとに数え、待ちを超えたら一度だけ診断を出す
└── move_cue_other_ghost.rs          # 本体側名 → 席 → スコープの窓の解き
crates/areka-input/src/
└── seat_route.rs                    # 窓の entity から席の結線を引く共通の口と、引けないときの記録・入力の結線の預かり（PendingSeatInput）
crates/areka-session/src/
├── ghost_seats.rs                   # GhostSeats（GhostSlot の後継）・席を据える／降ろす・同じゴーストの判定・GhostSeatOrigin・GhostSeatCurrent・app_scope_seat
├── ghost_seats_tests.rs
├── ghost_seat_extra.rs              # 検査用の入口の本番の関数 boot_extra_seat と断りの型
├── ghost_seat_extra_tests.rs
├── ghost_seats_shutdown.rs          # 全部の席を降ろす繰り返し（終わりの道 2 本が共有）・startup_seat・take_seats_for_exit・shutdown_all_seats
├── ghost_seats_shutdown_tests.rs
├── switch_seat.rs                   # 切り替え・読み直しの受信端と最中の印を席の表に置く（席を据えるまでの預かりと消し方）
├── ghost_seats_pair_test_support.rs # test-support: 2 体の World の支え（SeatFixture・add_seat_for_test・偽の窓）
├── ghost_seats_pair_wiring_test_support.rs  # test-support: 席ごとの毎フレームの相の偽の結線
├── ghost_seats_pair_input_test_support.rs   # test-support: 席ごとの入力の偽の結線（マウス・選択肢・中断）
├── ghost_seats_pair_switch_test_support.rs  # test-support: 席ごとの切り替え・読み直しの偽の受信端
├── ghost_seats_pair_readme_test_support.rs  # test-support: 席ごとの説明書の偽の結線
├── ghost_switch_entry.rs            # 分割（上表）
├── ghost_switch_notice.rs           # 分割（上表）
└── ghost_switch_boot.rs             # 分割（上表）
crates/areka/src/
├── seat_extra_boot.rs               # 起動の引数の 2 体目を、1 体目の起動の直後に boot_extra_seat へ渡す
├── seat_cues.rs                     # 台本のインストール・更新の要求を席ごとに受ける器（席を据えるまでの預かり・bind_pending）
├── seat_cues_test_support.rs        # test-support: 席ごとの台本の要求の偽の受け端
├── install/order_seat.rs            # インストールの注文の席（イベントと結果の宛先）と、席が降りたかの判定
└── menu/seat_pair_test_support.rs   # test-support: 席ごとのメニューの偽の結線
```

メニューの表示 1 枚の旗と返事待ちは、新しいファイルを作らず `menu/mod.rs` のプロセスに 1 つの `MenuDesk`（NonSend）に置く。

2 体の World の漏れの試験は 1 つのファイルにまとめず、区別のテーマごとに試す対象の兄弟へ置く。

| テーマ | 試験のファイル |
|---|---|
| 窓・毎フレームの相 | `areka-session/src/ghost_seats_pair_frame_tests.rs`・`areka-runtime/src/balloon_visibility_phase_seat_tests.rs`・`areka-runtime/src/frame/seat_loop_tests.rs` |
| 入力・バルーンの選択 | `areka-session/src/ghost_seats_pair_input_tests.rs`・`areka-input/src/seat_route_pair_tests.rs` |
| メニュー | `areka/src/menu/seat_pair_tests.rs` |
| kanade の知らせ・終わり | `areka-session/src/seat_notices_tests.rs`・`areka-session/src/ghost_quit_seats_tests.rs`・`areka-session/src/app_exit_seat_tests.rs` |
| 切り替え・読み直し | `areka-session/src/ghost_seats_pair_switch_tests.rs`・`areka-session/src/ghost_switch_pair_tests.rs`・`areka-session/src/hooks_seat_tests.rs` |
| インストール・更新・説明書 | `areka/src/install/desk_seat_pair_tests.rs`・`areka/src/update/desk_seat_pair_tests.rs`・`areka-session/src/readme_seat_pair_tests.rs`・`areka/src/seat_cues_tests.rs` |
| MCP の宛先 | `areka/src/mcp/resolve_seats_tests.rs` |
| `\![move]` の他のゴーストの基準 | `areka-runtime/src/move_cue_other_ghost_tests.rs`・`areka-runtime/src/frame/move_base_wait_tests.rs` |
| 重なりの鎖・配置 | `areka-placement/src/zorder_chain_compose_seat_tests.rs`・`areka-placement/src/follow_sticky_seat_tests.rs`・`areka-placement/src/persist_seat_tests.rs`・`areka-placement/src/seat_windows_tests.rs` |

### Modified Files

**wintf**
- `crates/wintf/src/ecs/window/zorder_chain.rs` — `ZOrderChainPlan` を `chains: BTreeMap<ZOrderChainKey, ChainEntry>` へ、`CrossOwnerLink` に `key`、`pair_released_by_any_chain`、鎖をまたぐ同じ窓の判定（小さい鍵が勝つ純粋な関数）。
- `crates/wintf/src/ecs/window/zorder_chain_apply.rs` — 鍵ごとの回し（離れる窓の切り離しは全体で 1 回・全部の鎖の切り離し → 組の操作を全体で 1 回 → 全部の鎖の付け → 動いた鎖ごとの後押し）。
- `zorder_pair_establish.rs`・`zorder_pair_maintain.rs`・`zorder_pair_sink.rs` — 組の外れの判定を全部の鎖で引く。
- wintf の鎖の試験 11 ファイルの組み立て — 鍵つきの形へ（試験の意図は変えない・組み立ての補助を 1 つ置く）。`zorder_chain_tests.rs` の記録の数の固定は、足した記録の分だけ数え直す。

**areka-placement**
- `spawn.rs` — `GhostWindowMarker { seat }`・on_remove の hook が席の entity の `GhostWindows` から落とす。閉包が席の entity に状態を付ける手続きとハンドラの席の絞りは `seat_windows.rs` から呼ぶ（`spawn.rs` に手続きを足さない）。
- `chain_finalize.rs`・`chain_realign.rs`・`chain_rule.rs`・`follow/*`（特に `sticky_follow.rs` の相手の窓をスコープ番号で探す 2 か所）・`balloon_lock.rs`・`sticky_group_ledger.rs`・`persist_save.rs`・`reset_pos.rs`・`reset_balloon_pos.rs`・`script_balloon.rs`・`face_windowposition.rs`・`reseed.rs`・`window_move.rs`・`work_area_clamp.rs`・`script_alignment.rs`・`balloon_syncscale.rs`・`keyword_base.rs`・`transition_diag.rs` — Resource の読みを席の entity の Component の読みへ、席の識別子を引数に。
- `zorder_chain_compose.rs` — `publish_chain_plan(world, seat, Option<ChainPlan>)`。
- `follow/work_area.rs` — モニタの写しは無いときだけ入れる。

**areka-runtime**
- `frame.rs`・`frame/wiring.rs` — `frame_system` は `AppExit` とモニタの同期を巡に 1 回、相を `seat_loop` で席ごとに。
- `frame/attach.rs`・`drain_resnap.rs`・`move_hold.rs`・`move_shift.rs`・`scale_text.rs`・`switch.rs`・`window_state.rs`・`zorder_drain.rs`・`dpi.rs`・`status_report.rs`・`scale_notice.rs`・`balloon_visibility_phase.rs`・`shell_carry.rs`・`shell_cursor_assets.rs`・`skin_switch.rs`・`reload_cue.rs` — 席の識別子を引数に・席の器から読む。
- `session_hooks.rs` — 10 本の関数を `fn(&World, GhostSeatId) -> …` へ。
- `move_cue.rs`・`move_cue_args.rs`・`move_cue_place.rs` — `MoveBase::OtherGhost { sakura_name, scope }`・解きは `move_cue_other_ghost.rs`。
- `lib.rs` — `wire_runtime` が `GhostSeatMap<RuntimeWiring>` へ席の識別子で入れる。

**areka-input**
- `lib.rs`・`balloon.rs`・`balloon_*.rs`・`choice_drain.rs`・`user_break.rs`・`cursor_answer.rs`・`click.rs`・`drag.rs`・`char_watch.rs`・`shell_box_handler.rs` — 席の表から結線を引く（`seat_route.rs` の口）・`MouseWiring.throttle` と `BalloonWiring.hover` のスコープ鍵は席の中に入るので衝突が消える・`ChoiceSelection` を席ごとの受け口で受ける。

**areka-session**
- `ghost_session.rs` — `GhostSlot` を `GhostSeats` へ（`ghost_seats.rs`）・`boot_ghost`／`boot_ghost_strict` が起動ごとに知らせの channel を作り受信端を `GhostSession` に持たせる・`register_systems` から process の受信端を外す。
- `ghost_session_handle.rs` — `GhostSession` に知らせの受信端と席の識別子・降ろすときに受信端に残った知らせを汲んで記録。
- `ghost_session_runtime.rs`・`runtime_boot.rs` — 結線の据え先を席の表へ・作り直しでも席の channel を使う。
- `ghost_quit.rs` — `KanadeNoticeRx` を外し、席を起きた順に汲む・止まりでアプリを終えた席を `QuitSeat`（Resource・このファイルに置く）に残す（SeatNotices）。
- `ghost_switch*.rs`・`shell_balloon_switch.rs`・`reload.rs` — 予約を席の表へ・「最中なら断る」を席の中で・2 体以上の間のゴーストの切り替えを断る。
- `app_exit.rs` — `close_windows_for_restart(world, seat)`・`despawn_seat_windows(world, seat)`・`quit_app` は全部の席の窓と閉じた回数・`WindowsClosed { seat }`。
- `session_end.rs`・`hooks.rs`・`boot_seam.rs`・`boot_config.rs`・`readme.rs`・`readme/opener.rs`・`ghost_session_scope_rect.rs` — 席の識別子を引数に・`on_boot_ok` は席の由来で App の範囲を書くか決める。

**areka（本体）**
- `main.rs` — process の知らせの channel を作らない・`after_run` は `ghost_seats_shutdown` を呼ぶ・起動の引数の 2 体目を `seat_extra_boot` へ。
- `cli/parse.rs`・`cli/mod.rs` — 表に `test-extra-ghost`（`Arity::One`・繰り返し可）・`StartupOptions.extra_ghosts: Vec<PathBuf>`。
- `menu/*`（`mod.rs`・`trigger.rs`・`ghost_frame.rs`・`balloon_frame.rs`・`shell_frame.rs`・`shortcut.rs`・`reset_*_frame.rs`）— `GhostSeatMap<MenuWiring>`・`MenuContext { seat, scope }`・印は席の `GhostSeatCurrent` から。
- `file_drop.rs`・`install/{mod,desk,overwrite,names}.rs`・`update/{mod,desk,readonly_refusal}.rs`・`roots/edit.rs` — 注文に席を載せる・`roots/edit.rs` の App の範囲は起動の道の席の publisher で書く。
- `mcp/{resolve,mod,get_active_ghost_list,get_property,set_property,get_expression_table,get_log,check_script,dump_balloon,dump_surface}.rs` — 全員の一覧・宛先の席から読む。

**横断（SeatLog）**
- 新しいファイルは作らない。上の各ファイルの席に関わる記録の行に `seat`・`ghost` の欄を足す（同じタスクの中で、その行を触るファイルごとに）。

**文書**
- `doc/COMPAT_ARCHITECTURE.md` §8 の `\![move]` の基準の行（他のゴーストを走っている席の窓へ解く・当たらなければスコープ 0 と記録）。
- `dist/README.txt` は変えない（要件 10.3）。

## System Flows

### 検査用の入口で 2 体目を起こす

```mermaid
sequenceDiagram
    participant Main as main
    participant Extra as boot_extra_seat
    participant Seats as GhostSeats
    participant Boot as boot_ghost_strict
    participant Win as window closure
    Main->>Main: boot_first_ghost seat 1
    Main->>Extra: ghost dir from test extra ghost
    Extra->>Seats: same folder already seated
    alt already seated
        Extra-->>Main: Refused DuplicateGhost and warn
    else not seated
        Extra->>Extra: resolve ghost and balloon like startup
        Extra->>Boot: inputs with per boot notice channel
        alt boot failed
            Boot-->>Extra: Err
            Extra-->>Main: Refused BootFailed and error
        else booted
            Extra->>Seats: insert seat 2 with origin TestEntry
            Extra->>Win: prepare windows for seat 2 with seat epoch
            Win-->>Seats: seat 2 entity gets GhostWindows and ledgers
        end
    end
```

- 2 体目は倒れ先（LogSink）の無い厳格な入口で起こす。失敗したら席を残さない（要件 1.5・2.7）。
- 起動のイベントは 1 体目と同じ順・`BootOrigin::Plain`（Reference6／7 は前回きれいに終わった扱い・要件 2.5）。
- 2 体目の `on_boot_ok` は席の由来 `TestEntry` を見て App の範囲（`areka.last.ghost`・`areka.last.running`）を書かず、Ghost の範囲（最後のシェル・バルーン）は書く（要件 2.6）。
- 窓を作る閉包は `(seat, epoch)` を捕まえ、自分の席の閉じた回数とだけ比べる（1 体目の切り替え・読み直しで 2 体目の窓が作られなくならない）。

### 入力の配り先

```mermaid
sequenceDiagram
    participant W as wintf handler
    participant R as seat_route
    participant M as GhostSeatMap
    participant K as seat kanade
    W->>R: entity
    R->>R: GhostWindowMarker seat and scope
    alt marker has no seat entry
        R-->>W: warn and drop
    else found
        R->>M: get seat wiring
        M-->>R: MouseWiring of seat
        R->>K: mouse event with scope
    end
```

選択肢・アンカー・中断・メニュー・ドロップも同じ口で席を決め、その席の受け口と送り口だけを使う（要件 4.1〜4.5）。

### 知らせと終わりの相

```mermaid
sequenceDiagram
    participant KA as kanade of seat A
    participant KB as kanade of seat B
    participant Q as quit phase
    participant X as quit_app
    participant End as shutdown all seats
    KA->>Q: Stopped via seat A channel
    KB->>Q: Settled via seat B channel
    Q->>Q: drain seats in boot order
    Q->>Q: seat B Settled goes to seat B only
    Q->>X: first Stopped without seat switch reservation
    Q->>Q: QuitSeat is seat A
    X->>End: after run
    End->>End: seat A shutdown as today
    End->>End: seat B force quit with OnClose notify and log
```

- 送り主は channel の構造で決まる（届いた順に頼らない・要件 6.3）。同じ巡に届いた知らせは同じ巡で捌く（要件 11.3）。
- 終了の握手の最中に B から届いた知らせは B の席に当たるだけで、A の握手の完了と取り違えない（要件 7.4）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 席を 2 つ以上 | SeatCore・SessionSeats | `GhostSeats`・`GhostSeatIndex` | — |
| 1.2 | 重ならない識別子 | SeatCore | `GhostSeatId::next` | 2 体目 |
| 1.3 | 本体の側の記録に席と名前 | SeatLog | 欄 `seat`・`ghost` | — |
| 1.4 | 2 体目で 1 体目を止めない | ExtraSeatEntry・SeatWindows・SessionSeats | `boot_extra_seat`・席ごとの閉じた回数 | 2 体目 |
| 1.5 | 失敗で席を残さない | ExtraSeatEntry | `ExtraSeatRefusal::BootFailed` | 2 体目 |
| 1.6 | 同じゴーストを断る | SessionSeats | `GhostSeats::seat_of_folder` | 2 体目 |
| 1.7 | 部品を共有しない | SessionSeats | 起動ごとの部品（今の作り）・席ごとの channel | — |
| 2.1 | 2 体目の入口 | ExtraSeatEntry | `boot_extra_seat` | 2 体目 |
| 2.2 | メニュー・台本・README に出さない | ExtraSeatEntry・CliExtra | 入口は本体の起動の引数と test-support だけ | — |
| 2.3 | テストで窓なしに席を組む | SeatTestSupport | `add_seat_for_test` | — |
| 2.4 | 文書に載せない起動の引数 | CliExtra | `--test-extra-ghost <dir>` | 2 体目 |
| 2.5 | 同じ起動のイベント | ExtraSeatEntry | `BootOrigin::Plain` | 2 体目 |
| 2.6 | App の範囲を書かない | SessionSeats・ExtraSeatEntry | `GhostSeatOrigin`・`on_boot_ok` | 2 体目 |
| 2.7 | 見つからない・読めない | ExtraSeatEntry | `ExtraSeatRefusal::NotFound`／`Unreadable` | 2 体目 |
| 3.1 | 窓の取り違え | SeatCore・SeatWindows | `GhostWindowMarker { seat }`・`seat_scope` | 入力 |
| 3.2 | ほかの席の窓を消さない | SeatWindows・SwitchReloadPerSeat | `close_windows_for_restart(world, seat)` | — |
| 3.3 | 鎖を席ごとに独立 | ZOrderMultiChain・SeatWindows | `ZOrderChainPlan.chains`・`publish_chain_plan(world, seat, …)` | — |
| 3.4 | 位置の記憶を席へ | SeatWindows | `GhostSeatMap<PersistWiring>`・`persist_entries(world, seat, …)` | — |
| 3.5 | DPI とモニタの追従 | FrameSeatLoop | 席ごとの `run_dpi_phase`・モニタの同期は巡に 1 回 | — |
| 3.6 | 常に手前は指令の席だけ | FrameSeatLoop | 席の `RuntimeWiring` の `StayOnTopState`・`window_state` は席の窓だけ | — |
| 4.1 | マウス | InputRouting | `seat_route::mouse_wiring` | 入力 |
| 4.2 | 選択肢・アンカー | InputRouting | `GhostSeatMap<BalloonWiring>`・席ごとの受け口 | 入力 |
| 4.3 | 中断 | InputRouting | `user_break::on_left_press(world, seat, scope)` | 入力 |
| 4.4 | メニュー | BodyOperations | `MenuContext { seat, scope }`・`GhostSeatCurrent` | 入力 |
| 4.5 | ドロップとインストール | BodyOperations | `InstallOrder.seat` | 入力 |
| 4.6 | readme と自分の更新 | BodyOperations | `opener::submit(world, seat)`・`UpdateOrder.seat` | — |
| 4.7 | 「今のゴースト」を読む所 | BodyOperations・FrameSeatLoop | 席の識別子を引数に・暗黙の現在値を置かない | — |
| 5.1 | 再生を席の窓で | FrameSeatLoop | 席ごとの相 | — |
| 5.2 | ほかを止めない | FrameSeatLoop | 席ごとの相・席ごとの kanade | — |
| 5.3 | サーフェスとアニメーション | FrameSeatLoop | `SessionHooks::seriko_sink(world, seat)` | — |
| 5.4 | 時刻のイベント | SessionSeats | 起動ごとの loop ticker（今の作り）＋試験 | — |
| 6.1 | 知らせを送り主の席へ | SeatNotices | 席ごとの channel・`run_ghost_quit_phase` | 知らせ |
| 6.2 | 降ろす席の残りを捨てて記録 | SeatNotices | `GhostSession::drain_notices_on_remove` | — |
| 6.3 | 届いた順に頼らない | SeatNotices | channel の構造 | 知らせ |
| 6.4 | シェル・バルーンの切り替え | SwitchReloadPerSeat | `GhostSeatMap<SwitchRx>`・`GhostSeatMap<SkinSwitchInFlight>` | — |
| 6.5 | 読み直し | SwitchReloadPerSeat | `GhostSeatMap<ReloadRx>`・`GhostSeatMap<ReloadInFlight>` | — |
| 6.6 | 断る判定は席の中 | SwitchReloadPerSeat | `reserved(world, seat)` | — |
| 6.7 | 2 体以上ならゴーストの切り替えを断る | SwitchReloadPerSeat | `request_ghost_switch_with` の判定 | — |
| 6.8 | 1 体なら今どおり | SwitchReloadPerSeat | 同上の分岐 | — |
| 7.1 | 終了でアプリを終える | SeatNotices | `run_ghost_quit_phase` → `quit_app` | 知らせ |
| 7.2 | 全部の席の SHIORI を降ろす | SeatsShutdown | `shutdown_all_seats` | 知らせ |
| 7.3 | 起こした席は握手・ほかは強制終了の道 | SeatsShutdown | `QuitSeat`・`GhostSession::shutdown_within` | 知らせ |
| 7.4 | 握手の取り違え | SeatNotices | 席ごとの channel | 知らせ |
| 8.1 | 全員を起きた順・CRLF | McpSeats | `get_active_ghost_list` | — |
| 8.2 | 1 体なら今と同じ本文 | McpSeats | 同上 | — |
| 8.3 | 名前・本体側名・パスで解く | McpSeats | `resolve(&[ActiveGhost], …)` | — |
| 8.4 | 当たらない | McpSeats | 今の失敗の本文 | — |
| 8.5 | 省けば最も後に起きた席 | McpSeats | `resolve` の省略の分岐 | — |
| 8.6 | 同じ名前は一覧の先・記録 | McpSeats | `resolve` の重なりの分岐 | — |
| 9.1 | 本体側名と ID を解く | MoveOtherGhost | `MoveBase::OtherGhost`・`resolve_other_ghost_base` | — |
| 9.2 | 当たらなければスコープ 0 と記録 | MoveOtherGhost | 今の `move_arg_substituted` | — |
| 9.3 | 窓が無ければ `screen` | MoveOtherGhost | 今の決まり | — |
| 9.4 | 自分の名前なら自分のスコープ | MoveOtherGhost | 同上の分岐 | — |
| 9.5 | 動かすのは自分の窓だけ | MoveOtherGhost | 動かす先は指令の席の窓 | — |
| 10.1 | 1 体の互換 | 全部 | 1 席の World＝今の振る舞い | — |
| 10.2 | 既存テストを落とさない | SeatTestSupport | 組み立ての補助 1 つへ寄せる | — |
| 10.3 | README を変えない | CliExtra | 文書に載せない | — |
| 11.1 | 漏れの決定論テスト | SeatTestSupport | テーマごとの兄弟の試験（`*_pair_tests`・`*_seat_tests` ほか） | — |
| 11.2 | 黙って捨てない | 全部 | `warn!`／`error!` と `Err` | — |
| 11.3 | 1 フレーム遅らせない | SeatNotices・InputRouting・FrameSeatLoop | 同じ巡で席を決める | — |
| 11.4 | 1,000 行 | 分割 | 先に行う分割 | — |
| 11.5 | §8 の行 | MoveOtherGhost | `doc/COMPAT_ARCHITECTURE.md` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| SeatCore | areka-placement | 席の識別子・席の entity・席の表の器・印からの引き | 1.1, 1.2, 3.1 | bevy_ecs (P0) | Service, State |
| SeatWindows | areka-placement・areka-session | 窓の側の状態を席の entity へ・席だけを閉じる | 1.4, 3.1, 3.2, 3.4 | SeatCore (P0) | State |
| ZOrderMultiChain | wintf・areka-placement | 鍵つきの複数の鎖 | 3.3 | wintf window (P0) | Service, State |
| FrameSeatLoop | areka-runtime | 毎フレームの相を席ごとに回す・`SessionHooks` に席 | 3.5, 3.6, 4.7, 5.1〜5.3 | SeatCore (P0)・SessionSeats (P0) | Service |
| InputRouting | areka-input | 窓 → 席 → 席の結線 | 4.1〜4.3, 11.3 | SeatCore (P0) | Service |
| SessionSeats | areka-session | 席の表 `GhostSeats`・据える／降ろす・同じゴーストの判定・席の由来 | 1.1, 1.5〜1.7, 2.6, 5.4 | SeatCore (P0) | Service, State |
| SeatNotices | areka-session | 席ごとの知らせの channel と終わりの相 | 6.1〜6.3, 7.1, 7.4, 11.3 | SessionSeats (P0) | Event |
| SwitchReloadPerSeat | areka-session・areka-runtime | 切り替え・読み直しの予約と断りを席ごとに | 3.2, 6.4〜6.8 | SessionSeats (P0)・SeatWindows (P0) | Service, State |
| SeatsShutdown | areka-session・本体 | 全部の席を降ろす繰り返し | 7.2, 7.3 | SessionSeats (P0) | Batch |
| ExtraSeatEntry | areka-session | 検査用の入口の本番の関数 | 1.4〜1.6, 2.1, 2.5〜2.7 | SessionSeats (P0) | Service |
| CliExtra | 本体 | 文書に載せない起動の引数 | 2.2, 2.4, 10.3 | ExtraSeatEntry (P0) | Service |
| SeatTestSupport | areka-session（test-support）・本体の試験 | 2 体の World の支えと漏れの試験 | 2.3, 10.2, 11.1 | SessionSeats (P0) | Service |
| BodyOperations | 本体・areka-session | メニュー・ドロップ・インストール・更新・readme の席 | 4.4〜4.7 | SessionSeats (P0) | Service |
| McpSeats | 本体 | 全員の一覧と宛先 | 8.1〜8.6 | SessionSeats (P0) | API |
| MoveOtherGhost | areka-runtime | 他のゴーストの基準 | 9.1〜9.5, 11.5 | SeatCore (P0)・SeatWindows (P0) | Service |
| SeatLog | 全部 | 記録の欄 `seat`・`ghost` | 1.3, 11.2 | tracing (P1) | — |

### areka-placement（席の芯）

#### SeatCore

| Field | Detail |
|-------|--------|
| Intent | 席の識別子・席の entity・席の表の器・窓の印からの席の引きを 1 か所に置く |
| Requirements | 1.1, 1.2, 3.1 |

**Responsibilities & Constraints**
- `GhostSeatId` はプロセスの中で 1 から増やし、使い回さない（Entity の番号は despawn の後に使い回されるので識別子にしない）。
- 席の entity を `GhostSeatIndex`（`BTreeMap<GhostSeatId, Entity>`）で引く。識別子の順＝席を作った順＝起きた順。
- 窓の印 `GhostWindowMarker { seat }` を全部のゴーストの窓に付け、`CharWindowMarker{scope}`・`BalloonWindowMarker{scope}` と合わせて `(seat, scope)` を引く。
- `GhostSeatMap<T>` は NonSend の席の表。席が降りたとき、`GhostSeatForgetters` に登録した消し方を全部呼ぶ。

**Dependencies**
- Inbound: areka-runtime・areka-input・areka-session・本体 — 席を引く（P0）
- External: bevy_ecs — Component・Resource・NonSend・hook（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct GhostSeatId(u32);

impl GhostSeatId {
    pub fn get(self) -> u32;
    pub fn chain_key(self) -> wintf::ZOrderChainKey;
}
impl std::fmt::Display for GhostSeatId { /* "1" */ }

/// 席の entity に付く印。
#[derive(Component)]
pub struct GhostSeat { pub id: GhostSeatId }

/// 席の名前（記録の欄・`\![move]`・MCP が読む）。
#[derive(Component, Clone)]
pub struct GhostSeatNames { pub name: String, pub sakura_name: String }

#[derive(Resource, Default)]
pub struct GhostSeatIndex { /* next: u32, seats: BTreeMap<GhostSeatId, Entity> */ }

impl GhostSeatIndex {
    pub fn allocate(world: &mut World, names: GhostSeatNames) -> (GhostSeatId, Entity);
    pub fn entity(&self, seat: GhostSeatId) -> Option<Entity>;
    pub fn in_boot_order(&self) -> impl Iterator<Item = GhostSeatId> + '_;
    pub fn len(&self) -> usize;
}

/// 席を降ろす。席の entity を despawn し、登録された器から席を消す。
pub fn forget_seat(world: &mut World, seat: GhostSeatId);

pub struct GhostSeatMap<T>(BTreeMap<GhostSeatId, T>);
impl<T> GhostSeatMap<T> {
    pub fn get(&self, seat: GhostSeatId) -> Option<&T>;
    pub fn get_mut(&mut self, seat: GhostSeatId) -> Option<&mut T>;
    pub fn insert(&mut self, seat: GhostSeatId, value: T) -> Option<T>;
    pub fn remove(&mut self, seat: GhostSeatId) -> Option<T>;
}

/// 各クレートが自分の器の消し方を登録する（系の登録のときに 1 回）。
#[derive(Resource, Default)]
pub struct GhostSeatForgetters(Vec<fn(&mut World, GhostSeatId)>);

#[derive(Component)]
pub struct GhostWindowMarker { pub seat: GhostSeatId }

pub fn seat_scope(world: &World, window: Entity) -> Option<(GhostSeatId, usize)>;
```
- 事前条件: `allocate` は席の名前を受け、識別子と席の entity を返す。
- 事後条件: `forget_seat` の後、`GhostSeatIndex`・席の entity・登録済みの器のどれにもその席が無い。
- 不変条件: 識別子は単調に増え、同じ値を 2 度返さない。

##### State Management
- 席の entity の Component が席の窓の側の状態の正本。`GhostSeatMap<T>` は `!Send` の結線の正本。どちらも席の識別子だけが鍵。
- 並行性: UI スレッドだけが触る（World の中）。

**Implementation Notes**
- Integration: `GhostWindowMarker` は unit struct から席つきへ変わる。on_remove の hook は印の席で席の entity の `GhostWindows` を引いて項目を落とす。
- Validation: 席を 2 つ作って片方を降ろし、もう片方の器が残ること・降ろした席がどの器にも無いことを `seat_tests.rs` で確かめる。器を足したのに消し方を登録し忘れた形を防ぐため、各クレートの登録の試験で「登録した消し方の数」を固定する。
- Risks: 器の数が多いので、消し方の登録漏れが「降ろした席の結線が残る」形で出る（上の試験で防ぐ）。

#### SeatWindows

| Field | Detail |
|-------|--------|
| Intent | 窓の側の席ごとの状態を席の entity に置き、席だけを閉じる・開き直す |
| Requirements | 1.4, 3.1, 3.2, 3.4 |

**Responsibilities & Constraints**
- 席の entity の Component にするもの: `GhostWindows`・`DefaultPlacementBasis`・`RestoredPositionsClamped`・`StickyGroupLedger`・`BalloonLockLedger`・`ChainRealignPending`・`ChainFinalized`（印）・`ChainFinalizeStall`・`BalloonSyncScaleState`・`ZOrderAbsentReports`・`ScopeRectWiring`・`SeatWindowsEpoch`（席ごとの閉じた回数）。
- 起動のシェルの選びは席の entity に置かない。選びは席を据えるより前（準備 → 起動）に決まり、起動の中で取り出されて消えるので、ゴーストの根を鍵にした `BootShellChoices`（World の Resource）に置く。同じフォルダの席は 1 つまで（同じゴーストの断り）なので根の鍵で取り違えない。席の台帳の引き口は `seat_state`／`seat_state_mut`／`seat_state_or_default`／`put_seat_state`（`seat_windows.rs`）。
- `rejudge_balloons_after_chain_finalize` は `resource_added::<ChainFinalized>` から `Query<Entity, Added<ChainFinalized>>` へ変わり、確定した席のバルーンだけを判定し直す。
- `GhostSeatMap<T>` にするもの（`!Send`）: `PersistWiring`・`ShellCursorAssets`・`BalloonHover`／`ShellBoxHover`（マウスは 1 つだが、滞在は席の窓のスコープで持つ。同じスコープの他の席の窓を滞在中に読まない。入力の結線と同じく席を据えるとき空で置き、席を降ろすとき消す）。
- プロセスに 1 つのまま: `MonitorSnapshot`・`MonitorDpiTable`・`MonitorWatch`（窓を作る閉包は無いときだけ入れる）・`CharCursors`（窓の entity が鍵）・`LastInstalled*`（プロセスの「最後に入れたもの」）・`CharDragSession`（ドラッグは 1 つ・席を持たせ、閉じる席のドラッグのときだけ消す）。
- 全部の窓を回す読み手は席で絞る: `sticky_follow.rs` の相手の窓の探し 2 か所・`balloon_lock.rs`・`sticky_group_ledger.rs`・`balloon_visibility_phase.rs` のドラッグ中の判定・`shell_cursor_assets.rs` のカーソル配り。
- ハンドラを付ける手続き（`attach_char_pointer_handlers` ほか 5 つ）は、閉包を作った席の窓にだけ付ける。

**Contracts**: State [x]

##### Service Interface（席だけを閉じる）
```rust
/// 席の窓を閉じ、席の entity から窓の側の状態を外す（席の結線と席そのものは残す）。
pub fn close_windows_for_restart(world: &mut World, seat: GhostSeatId) -> WindowsClosed;

pub struct WindowsClosed { pub seat: GhostSeatId /* 今の欄はそのまま */ }

/// アプリの終わり。全部の席の窓を閉じ、全部の席の閉じた回数を進める。
pub fn quit_app(world: &mut World, origin: ExitOrigin);
```
- 事後条件: `close_windows_for_restart(world, A)` の後、席 B の窓・`GhostWindows`・台帳・閉じた回数は変わらない。

**Implementation Notes**
- Integration: 窓を作る閉包は `(seat, epoch)` を捕まえ、走るときに席の entity が無い・回数が違えば `ghost_windows_stale` を記録して何もしない（今の記録の語を保ち、`seat` の欄を足す）。
- Validation: 2 体の World で A の切り替えの閉じ・開き直しの間に B の窓の数と位置と B の閉包が変わらないこと。
- Risks: `GhostWindows` の読み手は本番 26 ファイルに及ぶ。読みの形は `seat_windows(world, seat) -> Option<&GhostWindows>` の 1 つに揃え、Resource の読みを残さない（残ると型の誤りで組み立たないので漏れは出ない）。

### wintf（鍵つきの複数の鎖）

#### ZOrderMultiChain

| Field | Detail |
|-------|--------|
| Intent | 重なりの鎖を鍵ごとに独立に持ち、ある鎖の操作でほかの鎖を変えない |
| Requirements | 3.3 |

**Responsibilities & Constraints**
- 鍵 `ZOrderChainKey(u64)` は wintf にとって意味を持たない。areka は席の識別子を入れる。
- 帳簿 `CrossOwnerLink` に `key` を持たせ、鍵ごとの比べ（今の結び目と望む鎖）はその鍵の帳簿だけで行う。鍵が表から消えた帳簿は切り離す。
- 1 巡の順: ⑴ 離れる窓の切り離し（全体で 1 回）→ ⑵ 全部の鍵の切り離し → ⑶ 組の結び目の操作（全体で 1 回・「どれかの鎖が外す」で判定）→ ⑷ 全部の鍵の付け → ⑸ 動いた鍵ごとの後押し。「切り離しを全部、付けを後」は鎖をまたいで保つ。
- 同じ窓が 2 つの鍵に現れたら、小さい鍵が勝つ（純粋な関数で決め、負けた側の付けを外したことを記録する）。areka の席は窓を共有しないので本番では起きない。
- 後押し（`nudge_command`）は自分の鎖の窓だけを名指しし、`SWP_NOACTIVATE` を保つ。鎖をまたいだ前後は OS の窓の順のまま。
- `dirty` と「持ち越しを告げた」（`carry_announced`）は鍵ごと。全体の `dirty` は鍵ごとの `dirty` の論理和として扱う（どれかの鍵が動けば適用の系が走る）。
- 後押しの取りこぼしを防ぐ: ある巡に鍵 A の鎖を外し、鍵 B の鎖が残っているとき、A で結び直した組（キャラクターとバルーン）はどの鎖の `members` にも無い。どの鎖の `members` にも無い結び直した組は、組ごとに後押しする（鍵 B の後押しに任せない）。

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ZOrderChainKey(pub u64);

pub struct ChainEntry { pub plan: ChainPlan, pub dirty: bool /* 持ち越しの告知も鍵ごと */ }

#[derive(Resource, Default)]
pub struct ZOrderChainPlan { pub chains: BTreeMap<ZOrderChainKey, ChainEntry>, pub dirty: bool }

impl ZOrderChainPlan {
    /// `None` はその鍵を外す（ほかの鍵は残す）。
    pub fn publish(&mut self, key: ZOrderChainKey, plan: Option<ChainPlan>);
}

#[derive(Component)]
pub struct CrossOwnerLink { pub key: ZOrderChainKey, /* 今の欄 */ }

pub fn pair_released_by_any_chain(plan: &ZOrderChainPlan, balloon: Entity, peer: Entity) -> bool;
```
- areka の側: `publish_chain_plan(world, seat: GhostSeatId, plan: Option<ChainPlan>)` は内容が変わったときだけ書く（今の比べを鍵ごとに）。
- アプリの再起動の `remove_resource::<ZOrderChainPlan>()` は全部の席を閉じるときだけ。席の閉じでは `publish(key, None)`。

**Implementation Notes**
- Validation: 純粋な関数の試験（2 つの鍵の切り離しが互いを外さない・組の外れの判定が全部の鎖を見る・同じ窓の重なりで小さい鍵が勝つ）と、適用の系の試験（偽の OS の口で、鍵 A の後押しが鍵 B の窓を名指ししない）。
- Risks: 組の結び目の判定を 1 本の鎖で見る所が 4 か所（apply・establish・maintain・sink）あり、1 つでも残ると「外した組を戻す」往復になる。4 か所を `pair_released_by_any_chain` に揃える。実機の確かめの記録（`settled`・`linked` の行）に鍵の欄を足すと、確かめの道具の読みに効くので、足す前に `signoff-scan.ps1` の読みを確かめる。

### areka-runtime（毎フレームの相）

#### FrameSeatLoop

| Field | Detail |
|-------|--------|
| Intent | `frame_system` の相を席ごとに回し、本体の口に席を渡す |
| Requirements | 3.5, 3.6, 4.7, 5.1, 5.2, 5.3 |

**Responsibilities & Constraints**
- 巡の頭で `AppExit` を見て、モニタの同期（`sync_monitor_snapshot`）を 1 回行い、席を起きた順に 1 つずつ `GhostSeatMap<RuntimeWiring>` から取り出して相を回し戻す。取り出している間に同じ席の結線を読む所は無い（今の `remove_non_send` と同じ約束を席の中で保つ）。
- 相は `seat: GhostSeatId` を受け、`GhostWindows` ほかを席の entity から読み、鎖は `publish_chain_plan(world, seat, …)` で出す。
- `SessionHooks` の 10 本は `fn(&World, GhostSeatId) -> …`（書く 3 本は `fn(&mut World, GhostSeatId, …)` の今の形に席を足す）。「今処理中の席」を World に置いて hook が引く形は取らない（入口を 1 つでも忘れると別の席を読むため）。
- 席の数だけ相を回すので、1 席の台本の長い再生がほかの席の相を待たせない（どの席の相も毎巡回る）。

**Contracts**: Service [x]

##### Service Interface
```rust
pub struct SessionHooks {
    pub kanade: fn(&World, GhostSeatId) -> Option<Sender<KanadeMsg>>,
    pub seriko_sink: fn(&World, GhostSeatId) -> Option<SerikoSink>,
    pub ghost_ref_name: fn(&World, GhostSeatId) -> Option<String>,
    pub ghost_folder: fn(&World, GhostSeatId) -> Option<String>,
    pub set_shell_dir: fn(&mut World, GhostSeatId, PathBuf),
    pub set_current_balloon: fn(&mut World, GhostSeatId, BalloonDecision),
    pub record_last_skin: fn(&mut World, GhostSeatId, SkinRecord),
    pub ghost_switch_in_flight: fn(&World, GhostSeatId) -> bool,
    pub reload_skin_applied: fn(&mut World, GhostSeatId, SkinKind),
    pub skin_phase_ended: fn(&mut World, GhostSeatId),
}
```
（上の塊の型名は略記。型は今の `crates/areka-runtime/src/session_hooks.rs` のまま正とし、変えるのは席の引数 `GhostSeatId` を足すことだけ。）

**Implementation Notes**
- Validation: 2 体の World で A に長い台本を再生させたまま、B の時刻のイベントと SERIKO の刻みが進むこと。B の `\![set,windowstate,stayontop]` が A の窓の状態を変えないこと。DPI の変化の知らせで両方の席の窓が追従すること。
- Risks: 相の数が多い（13 本）。相の関数の引数に席を足すと、渡し忘れは組み立ての誤りになるので漏れは静かには出ない。

#### MoveOtherGhost

| Field | Detail |
|-------|--------|
| Intent | `\![move]` の基準の本体側名を走っている席のスコープの窓へ解く |
| Requirements | 9.1, 9.2, 9.3, 9.4, 9.5, 11.5 |

**Responsibilities & Constraints**
- 読みの段（`read_base`）: 正典の語でも数でもない基準を `MoveBase::OtherGhost { sakura_name, scope }` に残す。最後の `/` の後ろが `u32` に読めればそれを ID、読めなければ全体を本体側名・ID 0。読みの段では置き換えない。
- 解く段（`move_cue_other_ghost.rs`）: 起きた順に `GhostSeatNames.sakura_name` と比べ、最初に当たった席を使う。指令の席自身なら自分の ID 番のスコープ（9.4）。当たらなければ `MoveBase::Scope(0)` に置き換え、今の `move_arg_substituted` の記録（`OtherGhostBase`）を解く段で残す（9.2）。当たった席にそのスコープの窓が無ければ今の「窓の無いスコープの基準は `screen`」（9.3）。
- 動かすのは指令の席の窓だけ（9.5）。基準の窓は読むだけ。
- 基準の窓の初めのサーフェスを待つ今の決まり（`move_hold`）は、他の席の窓にも同じに当てる。

**Contracts**: Service [x]

##### Service Interface
```rust
pub enum MoveBase { Scope(u32), Screen, PrimaryScreen, Me, Global,
    OtherGhost { sakura_name: String, scope: u32 } }

pub enum OtherGhostBase { Seat { seat: GhostSeatId, scope: u32 }, NotRunning }

pub fn resolve_other_ghost_base(world: &World, mover: GhostSeatId, sakura_name: &str, scope: u32) -> OtherGhostBase;
```

**Implementation Notes**
- Validation: 純粋な判断の試験（`sakura`・`sakura/1`・`a/b/2`・`a/x`・自分の名前・当たらない）と、2 体の World で A が `\![move,--base=Bの名前/1]` を出したとき A の窓だけが B のスコープ 1 の窓を基準に動くこと。
- `doc/COMPAT_ARCHITECTURE.md` §8 の `\![move]` の基準の行を新しい振る舞いへ直す（11.5）。

### areka-input（入力の配り先）

#### InputRouting

| Field | Detail |
|-------|--------|
| Intent | 窓の entity から席を決め、その席の結線と送り口だけを使う |
| Requirements | 4.1, 4.2, 4.3, 11.3 |

**Responsibilities & Constraints**
- `seat_route.rs` の口: `seat_wiring::<T>(world, entity) -> Option<(GhostSeatId, usize, &T)>`。印に席が無い・席の表に無いときは `warn!`（`seat`・`entity` の欄）で記録して捨てる（11.2）。
- 席の表へ移すもの: `MouseWiring`・`BalloonWiring`・`ChoiceSelectionInbox`・`ChoiceForwarder`・`UserBreakWiring`。選択肢の受け口は席ごとの channel で、汲み出しは席を起きた順に回し、その席の dispatcher へだけ送る（4.2）。
- `user_break::on_left_press(world, seat, scope)`（4.3）。`drain_no_user_break_signals` は席を回す。
- `RuntimeWiring` を読むハンドラ（`resolve_hit_owned` ほか）は席の `GhostSeatMap<RuntimeWiring>` から引く。frame_system が取り出している間はハンドラが走らない（同じ UI スレッドの別の段）。
- `hooks::escape`（Ctrl+Shift のダブルクリック）はプロセスの働きのまま。

**Contracts**: Service [x]

**Implementation Notes**
- Validation: 2 体の World で A の窓のクリック・ダブルクリック・ホイール・なでる・ドラッグが A の偽の kanade にだけ届き、B の偽の kanade に何も届かないこと。A のバルーンの選択が B の再生中の台本を進めないこと。
- Risks: wintf のハンドラの中で席を引けなかったとき、今の「置き場が無い」の無操作の枝へ黙って落ちないよう、全部の枝で記録する。

### areka-session（席の表と止まり方の保ち）

#### SessionSeats

| Field | Detail |
|-------|--------|
| Intent | `GhostSlot` の後継の席の表。席を据える・降ろす・同じゴーストを断る・席の由来を持つ |
| Requirements | 1.1, 1.5, 1.6, 1.7, 2.6, 5.4 |

**Responsibilities & Constraints**
- `GhostSeats`（NonSend・`GhostSeatMap<GhostSession>` の名前つきの包み）が席ごとの `GhostSession` を持つ。`GhostSession` は知らせの受信端・席の識別子を持つ。
- 席の entity に `GhostSeatCurrent(CurrentGhost)`（今のゴースト・シェル・バルーンの決め）と `GhostSeatOrigin`（`Startup`／`TestEntry`）を付ける。`BootContext.current` は名前を `BootContext.startup`（起動の決め＝引数と記憶から決めた最初の席の決め）に変え、最初の席の作りでだけ読む。ほかの読み手（20 ファイル）は席の `GhostSeatCurrent` を読み、切り替えと `set_current_balloon` は席の `GhostSeatCurrent` を書く（確定事項 2）。
- 同じゴーストの判定はゴーストのフォルダの比べ（MCP の `same_path` と同じ正規化・大小を区別しない）。
- 席の識別子は 1 体のときのゴーストの切り替えで保つ（席を降ろさず、中の `GhostSession` と窓を入れ替える。確定事項 3）。ゴーストの切り替えと descript の読み直しで、席の `GhostSeatNames`（名前・本体側名）を書き直す（記録の欄・MCP・`\![move]` が新しい名前を読む）。
- App の範囲の記憶（`areka.last.ghost`・`areka.last.running`・`BasewareRoots`）を書くのは由来が `Startup` の席だけ。`TestEntry` の席の起動・読み直し・作り直し（`record_last_used_at_boot`・`record_steady_memory`・`write_switch_drop`）は App の範囲を書かず、Ghost の範囲は書く。

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
pub struct GhostSeats(GhostSeatMap<GhostSession>);

impl GhostSeats {
    pub fn get(&self, seat: GhostSeatId) -> Option<&GhostSession>;
    pub fn in_boot_order<'a>(&'a self, index: &'a GhostSeatIndex) -> impl Iterator<Item = (GhostSeatId, &'a GhostSession)>;
    pub fn seat_of_folder(&self, ghost_dir: &Path) -> Option<GhostSeatId>;
    pub fn latest(&self, index: &GhostSeatIndex) -> Option<GhostSeatId>;
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum GhostSeatOrigin { Startup, TestEntry }

#[derive(Component)]
pub struct GhostSeatCurrent(pub CurrentGhost);

/// 席を据える（席の entity・名前・由来・結線の器への登録）。
pub fn seat_session(world: &mut World, session: GhostSession, current: CurrentGhost, origin: GhostSeatOrigin) -> GhostSeatId;

/// 席を降ろす（受信端に残った知らせを汲んで記録・窓を閉じる・forget_seat）。
pub fn unseat(world: &mut World, seat: GhostSeatId) -> Option<GhostSession>;
```

**Implementation Notes**
- Integration: `boot_ghost`／`boot_ghost_strict`／`rebuild_runtime_in_place` が起動ごとに `channel::<KanadeNotice>()` を作り（作り直し＝読み直しで kanade を作り直すときも新しい channel を作り、古い受信端は切り替えと同じく汲み切ってから捨て、残りを 6.2 の記録で残す）、送り口を `boot_with_balloon` へ渡す道に乗せ、受信端を `GhostSession` に入れる。`GhostBootInputs.kanade_stop`・`GhostBootInputs::production` の送り口の引数・`install_boot_context` の送り口の引数・`main.rs` の channel は使い道が無くなるので外す（確定事項 1）。
- 起こす先の席: 起動は席を据える前に起こし（`BootTarget::STARTUP`＝席なし・由来 `Startup`）、据えるのは呼び手の `seat_session`。検査用の入口は席なし・由来 `TestEntry`、作り直し（読み直し・切り替え）は残した席とその由来で起こす。起動の中で作る入力・メニュー・切り替え・台本の要求・説明書の受け端は席を据えるまで預かり、`seat_session`（と作り直しの後）の `put_session` が据えた席へ移す（`bind_pending_input`・`bind_pending_menu`・`seat_cues::bind_pending`・`bind_pending_readme`・`bind_pending_switch_lines`）。「ただ 1 つの席」を引く近道は持たない。
- Validation: 席を 2 つ据えて 1 つ降ろす・同じフォルダを断る・`TestEntry` の席の起動と読み直しで App の範囲の書き込みが 0 で Ghost の範囲は書かれる（偽の publisher で数える）。
- Risks: `GhostSlot(Some(` の組み立て 51 か所（40 ファイル）。組み立ての補助 `seat_for_test(world, session)` 1 つへ寄せてから型を変える（10.2）。

#### SeatNotices

| Field | Detail |
|-------|--------|
| Intent | 席ごとの channel の知らせを、席の識別子を付けて終わりの相で捌く |
| Requirements | 6.1, 6.2, 6.3, 7.1, 7.4, 11.3 |

**Responsibilities & Constraints**
- `run_ghost_quit_phase` は席を起きた順に回し、席ごとに `try_iter` で汲み、`(seat, notice)` で捌く。止まり以外は `ghost_switch::on_notice(world, seat, …)`。止まりは、その席に切り替えの予約があれば `on_ghost_stopped(world, seat, …)`、無ければ最初の 1 件で `quit_app` を呼び、その席を `QuitSeat` に残す（どの席の止まりでもアプリを終える＝7.1）。
- 席の中では今の FIFO の約束（止まった kanade は止まりの後に何も出さない・切替先は汲み終えてから起こす）を保つ。切り替えで新しい kanade は新しい channel を持つので、旧い kanade の知らせと混ざらない。
- 席を降ろすとき、受信端に残った知らせを汲んで `warn!`（`seat`・`ghost`・件数・種類）で記録して捨てる（6.2）。降ろした後に送られた知らせは送り口が切れて届かない。

**Contracts**: Event [x]
- 受ける知らせ: `KanadeNotice`（止まった・切り替えの取り消し・落ち着いた）。送り主は channel の持ち主の席。
- 順: 席の中は届いた順。席をまたぐ順は起きた順（意味を持たない）。

**Implementation Notes**
- Validation: A の止まりと B の落ち着きが同じ巡に届いたとき、B の落ち着きが B にだけ当たり、A の止まりでアプリを終え `QuitSeat` が A。A の終了の握手の最中に B の止まりが届いても A の握手を終えた扱いにしない。今の 1 体の試験（`ghost_quit*_tests` ほか約 10 ファイル）は process の受け口の代わりに席の受け口へ入れる形に書き直す（意図は変えない）。

#### SwitchReloadPerSeat

| Field | Detail |
|-------|--------|
| Intent | 切り替え・読み直しの受け口と予約を席ごとにし、ほかの席を変えない |
| Requirements | 3.2, 6.4, 6.5, 6.6, 6.7, 6.8 |

**Responsibilities & Constraints**
- 席の表へ移すもの: `ChangeRx`・`SwitchRx`・`ReloadRx`・`SwitchInFlight`・`SkinSwitchInFlight`・`ReloadInFlight`。汲み出しの系は席を回す。
- 「最中なら断る」（`reserved` ほか 3 か所）は、求めた席の予約だけを見る（6.6）。
- `ReloadGate`（終わりの待ちの印）・`update_busy`・`install_busy` はプロセスに 1 つのまま（終わりの待ちと机は全体の働き）。
- 読み直し（ゴースト・descript）で窓を閉じるときは `close_windows_for_restart(world, seat)`。
- 2 体以上の間のゴーストの切り替え: `request_ghost_switch_with` の `reserved` の直後・カタログを読む前に、席の数が 2 以上なら断り、`warn!`（求めた `seat`・`ghost`・理由 `multiple_seats_running`）で記録する。メニュー・台本・インストール・更新はどれもこの関数を通る（6.7）。1 体なら今と同じ（6.8）。読み直しの「ゴーストの切り替えを使う道」（`reload::start_switch` → `accept_switch`）は断りの対象にしない（同じゴーストの読み直しで、ゴーストの切り替えではない）。

**Contracts**: Service [x] / State [x]

**Implementation Notes**
- Validation: 2 体の World で A のシェルの切り替え・バルーンの切り替え・`\![reload,shiori]`・`\![reload,ghost]` が B の台本・窓・SHIORI を変えない。A の切り替えの最中に B の切り替えが通る。2 体の間の `\![change,ghost]` は断られて記録が 1 行・どの席も降りない。
- Risks: `end_switch` → `reload::on_switch_end`・`skin_phase_ended`・`reload_skin_applied` のつながりは全部同じ席の中で引く（席の識別子を引数で通す）。

#### SeatsShutdown

| Field | Detail |
|-------|--------|
| Intent | アプリの終わりに全部の席を降ろす |
| Requirements | 7.2, 7.3 |

**Responsibilities & Constraints**
- 終わりの道 2 本（`main::after_run` → `finish_after_run`・`session_end::end_session_from`）が `shutdown_all_seats` を共有する。
- 順: 終了を起こした席（`QuitSeat`）を先に、残りを起きた順に。起こした席の kanade は握手で止まっているので、今の降ろし方がそのまま当たる。ほかの席は `GhostSession::shutdown_within(reason, budget)`＝今の強制終了の道（`OnClose` の NOTIFY が届き、台詞は待たない）。席ごとに降ろしたことを `info!`（`seat`・`ghost`・理由）で記録する。
- 期限: OS のセッションの終了の 3 秒は 1 つの `WaitBudget`（同じ始まり）を順に渡す。先に `ForceQuit` を全部へ送ってから待つ形は取らない（`GhostRuntime::shutdown` が送り直し、降ろし途中の kanade が `OnClose` を 2 度送るため）。
- 席の `SwitchInFlight` は全部の席から外す（今の 1 つを外す所の繰り返し）。`discard_for_exit` も席を回す。
- `main::after_run` の段の形（今の 1 体の順を保つ）: ⑴ `after_run` が席の表から、降ろす順（`QuitSeat` → 残りを起きた順）に並べた `GhostSession` の列を取り出し、`AfterRun` に持たせる。⑵ 今と同じ `finish_after_run` の閉包の中で、その列を `shutdown_all_seats` で降ろす。⑶ 成否 `down_ok` は全部の席の成否の論理積。⑷ 起動中の印の始末 `settle_session_mark` は、全部の席を降ろした後に 1 回だけ、⑶ の成否で行う（1 席でも降ろしに失敗したら印を消さない）。⑸ `logsink_fallback` と告知に使うゴーストの名前は、由来が `Startup` の席から読む。
- 1 席の World でこの順が今と同じこと（降ろす → 成否 → 印の始末の順・成否の値・読む名前）を `main_finish_after_run_tests`・`main_session_mark_tests` の今の試験で固定したまま通す（意図を変えない書き直しだけ）。
- ほかの席の理由: 終了を起こした理由の種類と同じ（利用者の終了なら `CloseReason::User { scope: 0 }`、OS の終わりなら `System`。確定事項 4）。

**Contracts**: Batch [x]
- Trigger: `after_run`・`end_session_from`。
- Output: 全部の席の SHIORI と中継のプロセスが降りる・席の表が空。
- Idempotency: 降ろした席は表から消えるので 2 度は降ろさない。

#### ExtraSeatEntry

| Field | Detail |
|-------|--------|
| Intent | 指定したゴーストを 2 体目以降の席として起こす本番の関数 |
| Requirements | 1.4, 1.5, 1.6, 2.1, 2.5, 2.6, 2.7 |

**Responsibilities & Constraints**
- 呼び手は本体の起動の引数（`seat_extra_boot.rs`）と試験だけ。メニュー・さくらスクリプト・MCP の道具からは呼ばない（2.2）。
- 判断の順: ⑴ 同じフォルダの席が在れば断る（1.6）→ ⑵ ゴーストのフォルダを起動のときと同じ判断（`boot_resolve`）で読み、無い・読めなければ断る（2.7）→ ⑶ 窓の準備（`prepare_ghost_windows`）→ ⑷ 検査用の厳格な起動 `boot_extra_strict`（`boot_ghost_strict` と同じだが席の無いゴーストとして起こし、App の範囲を書かない）で起こし、失敗なら席を作らず断る（1.5）→ ⑸ `seat_session(…, GhostSeatOrigin::TestEntry)` → ⑹ 窓を作る閉包を `commit_ghost_windows(world, prepared, seat)` で席の閉じた回数とともに出す。
- 起動のイベントは 1 体目と同じ順・`BootOrigin::Plain`（2.5）。
- すでに動いている席の窓・台本・アニメーション・SHIORI に触る手続きを呼ばない（1.4）。

**Contracts**: Service [x]

##### Service Interface
```rust
pub enum ExtraSeatRefusal {
    DuplicateGhost { seated: GhostSeatId },
    NotFound,
    Unreadable { reason: String },
    BootFailed { reason: String },
}

pub fn boot_extra_seat(world: &mut World, ghost_dir: &Path) -> Result<GhostSeatId, ExtraSeatRefusal>;
```
- 断りはどれも `warn!`（重なり・見つからない）か `error!`（読めない・起動の失敗）で理由を記録してから `Err` を返す。

#### CliExtra

| Field | Detail |
|-------|--------|
| Intent | 文書に載せない起動の引数で 2 体目を起こす |
| Requirements | 2.2, 2.4, 10.3 |

**Responsibilities & Constraints**
- `cli/parse.rs` の表に `spec("test-extra-ghost", None, Arity::One, Kind::ExtraGhost)`。繰り返し可・`StartupOptions.extra_ghosts: Vec<PathBuf>`。
- `--help` は README を開くだけで、README（`dist/README.txt`）にこの引数を書かない。
- `main.rs` は 1 体目の起動（`boot_first_ghost`）の直後に `seat_extra_boot::boot_extras(world, &options.extra_ghosts)` を呼び、1 本ずつ `boot_extra_seat` へ渡す。1 体目が倒れ先（LogSink）で動いているときも呼ぶ（2 体目は 1 体目に依らない）。
- 引数の名前に `test` を入れ、利用者向けの働きでないことを名前で示す（確定事項 6）。

**Implementation Notes**
- Validation: `parse_tests.rs` に読みの行（1 本・2 本・値なし）。README に `test-extra-ghost` の語が無いことを試験で固定する。

#### SeatTestSupport

| Field | Detail |
|-------|--------|
| Intent | 実際の窓や外部のプロセスなしに 2 体の World を組む |
| Requirements | 2.3, 10.2, 11.1 |

**Responsibilities & Constraints**
- `ghost_seats_pair_test_support.rs`（`test-support` feature）: `add_seat_for_test(world, SeatFixture) -> GhostSeatId`。`SeatFixture` は名前・本体側名・ゴーストのフォルダ・偽の kanade の送り口・知らせの送り口の写し・偽の窓（スコープごとに印と `GhostWindows` の項目を付けた entity・HWND なし）。
- 既存の組み立て 51 か所は `seat_for_test(world, GhostSession::for_test(…))` 1 つへ寄せる（1 体の World は席 1 つ）。
- 席ごとの偽の結線は相手のクレートごとの支えに分ける: 毎フレームの相（`ghost_seats_pair_wiring_test_support.rs`・`put_fake_wiring_for_test`）・入力（`ghost_seats_pair_input_test_support.rs`）・切り替えと読み直し（`ghost_seats_pair_switch_test_support.rs`）・説明書（`ghost_seats_pair_readme_test_support.rs`）・メニュー（`menu/seat_pair_test_support.rs`）・台本のインストールと更新（`seat_cues_test_support.rs`）。
- 漏れの試験は要件 11.1 の 11 の区別を、試す対象の兄弟のテーマごとのファイルに置く（1 ファイル 1,000 行・一覧は File Structure Plan の表）。

### 本体（areka）

#### BodyOperations

| Field | Detail |
|-------|--------|
| Intent | メニュー・ドロップ・インストール・更新・readme を、操作を起こした席へ当てる |
| Requirements | 4.4, 4.5, 4.6, 4.7 |

**Responsibilities & Constraints**
- メニュー: `GhostSeatMap<MenuWiring>`（席ごとの登録と kanade）。`MenuContext { seat, scope }`。表示 1 枚の旗と、開いた窓の席を持つ保留の問い合わせ 1 つは、プロセスに 1 つの `MenuDesk` が持つ（メニューは 1 つずつ開く）。印は席の `GhostSeatCurrent` から読む（今のシェル・バルーン・ゴースト）。項目の働き（切り替え・閉じる・位置を戻す）は `MenuContext.seat` へ当てる。ショートカット `on_ghost_key_down` は窓の entity から席を引く。
- ドロップ: `on_ghost_files_dropped(world, entity, paths)` が席を引き、`InstallOrder { seat: Option<GhostSeatId>, … }`。インストールの机は 1 つのまま、注文と保留のイベントに席を持つ。結果の知らせは注文の席へ送り、その席が降りていれば `warn!`（`install_event_seat_gone`・`install/order_seat.rs`）で記録して捨てる。台本からのインストール・更新の要求は席ごとの受け端（`seat_cues.rs`）で受け、受け口を作ったゴーストの席の注文になる。URL からのインストールは頼んだ席を取得の待ち行列に載せて運ぶ（`install/desk.rs` の待ち行列の `(seat, url)`・取得の済んだ受け端の `(seat, rx)`・`take_fetched` が席を付けて取り出す。取得のスレッドへ渡す `FetchJob` は URL と送り口だけ）。席を持たない注文（起動の引数・初めの書庫）は `ghost_seats::app_scope_seat`（App の範囲を書く席のうち最も先に起きた席）へ当てる。
- 更新: `update::submit(world, seat, raw, reason)`。机の段は注文の席を読み、`here()` ほか 4 か所の席の読みを注文の席へ。
- readme: `GhostSeatMap<ReadmeWiring>`・`opener::submit(world, seat)`。台本からの道（`submit_for_talk`）は今も呼び手の runner を持つので変えない。
- `roots/edit.rs` の `BasewareRoots`（App の範囲）は由来 `Startup` の席の publisher で書く。

**Contracts**: Service [x]

**Implementation Notes**
- Validation: 2 体の World で B の窓のメニューの印が B のシェル・バルーン・ゴーストを指し、選んだ切り替えが B の席へ届く。B の窓へのドロップのイベントとインストールの結果が B の偽の kanade にだけ届く。

#### McpSeats

| Field | Detail |
|-------|--------|
| Intent | 動いている全員の一覧と、`ghost_name` による宛先の席 |
| Requirements | 8.1, 8.2, 8.3, 8.4, 8.5, 8.6 |

**Responsibilities & Constraints**
- `active(world) -> Vec<ActiveGhost>`（起きた順）。`ActiveGhost { seat, name, sakura_name, root }`。
- `resolve(actives: &[ActiveGhost], ghost_name: Option<&str>, omitted: Omitted) -> Result<&ActiveGhost, Refusal>`: 省けば最後（最も後に起きた席・8.5）。渡されれば名前・本体側名・ルートのフルパスで一覧の順に比べ、最初に当たった席（8.3）。2 つ以上当たれば先の席を選び `warn!` で記録（8.6）。当たらなければ今の本文 `NG:Cannot find active ghost from specified name`（8.4）。省くと断る道具（`get_expression_table`）は今どおり。
- `get_active_ghost_list`: 一覧の値を `"\r\n"` で繋ぎ、末尾に改行を付けない（8.1・8.2）。
- `ask_kanade`・`get_property`・`set_property`・`get_expression_table`・`check_script`・`dump_balloon`・`dump_surface`・`get_log` は解いた席の結線・窓・kanade だけを読む。生きているかの確かめは `actives.contains(&ghost)`。

**Contracts**: API [x]

| 道具 | 変わる所 | 失敗 |
|------|---------|------|
| `get_active_ghost_list` | 全員・起きた順・CRLF・末尾の改行なし | 0 体なら今と同じ空 |
| `ghost_name` を取る道具全部 | 宛先の席を解く | 今の失敗の本文 |

**Implementation Notes**
- Validation: 純粋な判断の試験（`resolve_tests.rs` を広げる: 省略・名前・本体側名・パス・重なり・当たらない）と、2 体の World で `sakurascript` が `ghost_name` の席の偽の kanade にだけ届くこと。
- 利用者が窓をクリックしても省いた宛先は替わらない（SSP の測り・確定事項 5）。宛先は最も後に起きた席のまま。

### 横断

#### SeatLog

| Field | Detail |
|-------|--------|
| Intent | 本体の側の席に関わる記録に `seat` と `ghost` の欄を載せる |
| Requirements | 1.3, 11.2 |

**Responsibilities & Constraints**
- 対象: areka-placement・areka-runtime・areka-input・areka-session・本体の、席に関わる行（席・窓・入力・配置・毎フレームの処理・MCP）。kanade・SHIORI・プロパティのスレッドの行は今の名前の欄のまま。
- 形: 行ごとの欄 `seat = %seat, ghost = seat_ghost_name(world, seat)`（tracing の span は `get_log` の履歴の層が読まないので使わない）。席の名前は `GhostSeatNames.name`。欄の決まりの細部（`Option` の席は `seat.map(GhostSeatId::get)` で席が無ければ欄ごと出さない・もとから別の意味の `ghost` を持つ行と `world` に届かない行は `seat` だけ・席を据え直すとき預かりの受け端の汲み残しを捨てる `*_requests_dropped` の `warn!`）と道具の読みの確かめは `.kiro/specs/completed/multi-ghost-runtime/log-field-check.md` を正とする。
- 1 体だけの World でも同じ欄を載せる（欄が足されるだけで文の語は変えない）。実機の確かめの道具が字面で読む行（`signoff-scan.ps1`・`tools/perf` の `.ps1`）は、欄を足す前に読みの形を確かめる。

## Data Models

### Domain Model

```mermaid
graph LR
    SeatIndex[GhostSeatIndex] --> SeatEntity[seat entity]
    SeatEntity --> SeatComps[GhostSeat GhostSeatNames GhostSeatOrigin GhostSeatCurrent GhostWindows ledgers epoch]
    SeatMaps[GhostSeatMap of wirings] --> SeatId[GhostSeatId]
    Seats[GhostSeats sessions] --> SeatId
    WindowEntity[window entity] --> Marker[GhostWindowMarker seat]
    Marker --> SeatId
    SeatEntity --> SeatId
    ChainPlan[ZOrderChainPlan] --> ChainKey[ZOrderChainKey from seat]
```

- 集まりの根は `GhostSeatId`。席の entity・席の表・窓の印・鎖の鍵はどれもこの値で結ぶ。
- 不変条件: ⑴ `GhostSeatIndex` に在る席だけが席の表・窓の印に現れる（`forget_seat` で全部から同時に消える）。⑵ 1 つの窓の entity は 1 つの席にだけ属する。⑶ 同じゴーストのフォルダの席は 1 つまで。⑷ 席の識別子は使い回さない。

### Data Contracts & Integration

- MCP の `get_active_ghost_list` の本文: `名前1\r\n名前2`（起きた順・末尾の改行なし・1 体なら 1 行・0 体なら今と同じ）。
- 記録の欄: `seat`（`u32`）・`ghost`（ゴーストの名前）。

## Error Handling

### Error Strategy

| 場面 | 振る舞い | 記録 |
|------|---------|------|
| 窓の entity に席が無い・席の表に無い | 出来事を捨てる | `warn!`（`entity`・`seat`） |
| 2 体目の同じゴースト | 起こさない | `warn!`（`seat`=動いている席・フォルダ） |
| 2 体目が見つからない・読めない | 起こさない | `warn!`／`error!`＋`Err` |
| 2 体目の起動の失敗 | 席を残さない・1 体目は動き続ける | `error!`＋`Err` |
| 2 体以上の間のゴーストの切り替え | 断る・どの席も降ろさない | `warn!`（求めた `seat`・`ghost`・理由） |
| 席を降ろすときに残った知らせ | 捨てる | `warn!`（件数・種類） |
| MCP の名前の重なり | 先の席 | `warn!` |
| `\![move]` の基準のゴーストが動いていない | スコープ 0 | 今の `move_arg_substituted` |
| インストール・更新の結果の席が降りている | 捨てる | `warn!` |
| 鎖をまたぐ同じ窓 | 小さい鍵が勝つ | wintf の記録 1 行 |
| 窓を作る閉包が古い | 何もしない | 今の `ghost_windows_stale`＋`seat` |

panic は使わない。メッセージボックスは出さない。

## Testing Strategy

- **純粋な判断**（単体）: `GhostSeatIndex` の振り方と順・`forget_seat` の消し漏れ（登録した消し方の数の固定を含む）・同じフォルダの判定・`resolve`（MCP の 6 分岐）・`get_active_ghost_list` の本文（1 体・2 体・0 体）・`read_base` と `resolve_other_ghost_base`（名前・`/ID`・自分・当たらない）・wintf の鍵つきの `plan_chain_ops`／`pair_released_by_any_chain`／同じ窓の重なり・`--test-extra-ghost` の読み。
- **2 体の World の漏れ**（決定論・偽の SHIORI と偽の窓・テーマごとの兄弟の試験のファイル（File Structure Plan の表））: 窓（A の切り替えで B の窓が変わらない）・入力（A の窓のマウスが B へ届かない）・メニュー（B の印と働きが B へ）・バルーンの選択（A の選択が B の台本を進めない）・台本の再生（A の長い台本の間に B の時刻のイベントと SERIKO が進む）・kanade の知らせ（同じ巡の A の止まりと B の落ち着きが取り違わない・握手の最中の B の知らせ）・シェルとバルーンの切り替え・読み直し（A だけ・A の最中に B が通る）・MCP の宛先・`\![move]` の他のゴーストの基準・重なりの鎖（A の鎖の並べ直しで B の鍵が変わらない）。
- **検査用の入口**: 2 体目の起動のイベントの順が 1 体目と同じ・Reference6／7 が前回きれいに終わった扱い・App の範囲の書き込み 0 と Ghost の範囲の書き込み・同じフォルダ・見つからない・起動の失敗で席が残らず 1 体目が動き続ける。
- **終わり**: 2 体からの終了で全部の席が降り、終了を起こした席が握手の道・ほかが強制終了の道で、席ごとに記録が 1 行。OS のセッションの終了で 1 つの期限を順に使う。
- **1 体の互換**: 今の決定論テスト全部（席 1 つへ組み立てを寄せるだけで意図は変えない）。特に終了の握手 → `ghost_quit` の経路・切り替え・読み直し。
- **wintf の鎖**: 分割の後の構造テストが兄弟ファイルも走査すること・鍵ごとの後押しが他の鍵の窓を名指ししないこと（偽の OS の口）。
- **実機の確かめ**（決定論の後）: `areka.exe --test-extra-ghost <2 体目>` で 2 体を起こし、記録の `seat` の欄で区別を grep する。2 体目は pasta でないゴーストを選ぶ（pasta のゴーストはデバッグの口 127.0.0.1:9276 を握るので 2 体目の LOAD が落ちる。落ちる枝の確かめには使える）。実機の根・検体はワークツリーの `target\` の下だけ。

## Migration Strategy

タスクの順（各段で全部のテストが緑・1 段 1 コミット）:

1. 分割 3 本（`ghost_switch.rs`・`areka-placement/src/lib.rs`・`zorder_chain_apply.rs`）＝純移動。
2. 席の芯（`seat.rs`）と、既存の組み立てを 1 つの補助へ寄せる（型はまだ変えない）。
3. `GhostSlot` → `GhostSeats`・席の entity と `GhostSeatCurrent`・起動ごとの知らせの channel（1 体の World で今の振る舞い）。
4. 窓の側の状態を席の entity へ・`GhostWindowMarker { seat }`・席ごとの閉じた回数と閉じ。
5. wintf の鍵つきの鎖 → areka の席ごとの鎖の出し方。
6. `frame_system` の席の繰り返しと `SessionHooks` の席の引数。
7. 入力・メニュー・ドロップ・インストール・更新・readme の席。
8. 切り替え・読み直しの席・ゴーストの切り替えの断り。
9. 終わりの相の席・全部の席を降ろす繰り返し。
10. 検査用の入口（本番の関数・起動の引数・test-support）と App の範囲の書き分け。
11. MCP の全員・`\![move]` の他のゴースト・§8 の行。
12. 記録の欄・2 体の漏れの試験の仕上げ・実機の確かめ。

各段の間は 1 体の World で今と同じに動く（席 1 つ）。2 体目が起きうるのは 10 の後。

## Decisions / Risks

（2026-12-04 の設計の議論で、全議題を推奨案で確定した。）

1. **ウェーブの約束の試験ファイルに触る**（確定: 外す）: 席ごとの知らせの channel にすると、`main.rs` の process の channel・`install_boot_context` の送り口の引数・`GhostBootInputs.kanade_stop`・`GhostBootInputs::production` の送り口の引数は使い道が無くなる。あるべき形はこれを外すことで、そのとき `crates/areka/src/session_tests/boot_config_module_policy_tests.rs` の 74〜75 行（`let (tx, _rx) = channel(); install_boot_context(&mut world, ctx, tx, policy);`）の呼び方が変わる（送り口の引数を外す 1 か所）。確定: 外す。`shiori4-com-retire` のセッションと合意済み（相手が変えるのは同じファイルの 36 行の 1 行だけで、74〜75 行と `BootContext` の字面には触らない）。相手の着地を取り込んでから直す。`boot_config_ghost_wiring_tests.rs` と `runtime.rs` には触らない。
2. **`BootContext.current` の扱い**（確定: 名前を `startup` に変える）: 席ごとの `GhostSeatCurrent` を正本にすると、`BootContext.current` は「起動の決め」（引数と記憶から決めた最初の席の決め）としてだけ残る。外すと同じ試験ファイルの `BootContext { …, current }` の組み立てに触る。確定: 「起動の決め」として残し、中身と合わなくなる名前を `startup` に変える（名前は中身に合わせて変える取り決め）。最初の席を作るときだけ読む（ほかの読み手 20 ファイルは席を読む・切り替えと `set_current_balloon` は席の `GhostSeatCurrent` を書く）。同じ試験ファイルの `BootContext { …, current }` の組み立ても、相手の着地の後に `startup` へ直す（相手へ知らせ済み）。
3. **席の識別子をゴーストの切り替えで保つか**: 確定: 保つ（席は「場所」で、中のゴーストが替わる。`multi-ghost-closing` の席ごとの切り替えにそのまま乗る）。記録の `ghost` の欄は替わった後の名前になる。
4. **アプリの終わりでほかの席へ渡す `OnClose` の理由**: 確定: 終了を起こした理由の種類と同じ（利用者の終了 → `User { scope: 0 }`・OS の終わり → `System`）。
5. **MCP の省いた宛先が窓のクリックで替わるか**: 確定: 替わらない（最も後に起きた席のまま）。2026-12-04 に SSP で測った（Emily を呼んだ状態でぱすたさんの窓を SendInput で左クリックしても、省いた宛先は Emily のまま）。
6. **検査用の起動の引数の名前と繰り返し**: 確定: `--test-extra-ghost <ゴーストのフォルダ>`・繰り返し可・1 体目の起動の直後に順に起こす。
7. **MCP の `set_property` の App の層を `TestEntry` の席が書くこと**: その席の sylphya を通して書く（SQLite の鍵ごとの書き込みで壊れはしない）。確定: 今のまま通す（App の範囲の書き手を 1 か所へ集めるのは `multi-ghost-closing`）。
8. **記録の欄の名前**: 確定: `seat`・`ghost`（実機の確かめの道具 `signoff-scan.ps1`・`tools/perf` の `.ps1` が字面で読む行は、欄を足す前に読みの形を確かめる）。`ghost` は `get_log` の履歴が台本と誤りの target でだけ読む欄で、ほかの target に足しても絞り込みは変わらない。
9. **規模**（知らせのみ）: ギャップ分析の XL のとおり、読み手が 3 クレート＋本体＋wintf に広い。見込みは約 28 タスク（brief の 12〜15 を上回る）。1 本の spec のまま進める。

- **危うさ**: 席の器の消し漏れ（消し方の数の固定で防ぐ）・組の結び目の判定の 1 本の鎖の読み残り（4 か所を揃える）・全部の窓を回す読み手の絞り漏れ（`sticky_follow.rs` の相手探しが最も危ない・2 体の試験で捕まえる）・実機の確かめの道具が字面で読む行。
