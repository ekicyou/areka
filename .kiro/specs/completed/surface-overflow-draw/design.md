# Design Document: surface-overflow-draw

## Overview

**Purpose**: 後から当てた値で外形の外へ出た絵を、窓と描画面に足した余白の内側で見せる。

**Users**: 余白を渡すのは後続の仕様（`element-keyframe-motion`・`balloon-window-keyframe`）の開発者である。シェルの作者と利用者は、跳ねた頭や上げた腕が切れない絵を見る。

**Impact**: 今は「外形 × 倍率」の 1 つの矩形が、立つ位置・窓・描画面の 3 つを兼ねている。本設計は、窓と描画面だけを余白の分広げる。立つ位置の計算が読む `WindowPos` の意味は変えない。

行の番号は `44d1c8d`、「変えるファイル」の行数は `34e56ca5e` の物で、パスは `crates/` からの相対で書く。この設計は実コードの読みに基づく。Windows での組み立てと実測はまだしていない。

### Goals

- はみ出した絵が、余白の内側で外形の内側と続いた 1 枚の絵として見える。
- 位置・大きさ・座標を読む今のコードが、余白の有無に関わらず同じ値を読む。
- 余白が 0 のとき、窓・描画面・画素・描き直し・メモリの確保が今と同じである。
- 余白と後から当てる値を、同じフレームの相の中で続けて渡せる。

### Non-Goals

- 絵を時間で動かすこと、要る余白の見積もり、余白を広げる・戻す時機の判断。
- 外形の数え方を変えること、窓を回すこと。
- バルーンの窓の動きの約束（口の形は広げられるようにする）。
- 余白が変わる瞬間のずれを画面から無くすこと（測って記録する）。

## Boundary Commitments

### This Spec Owns

- 余白の値（原寸）の受け口・寿命・上限・記録と、使っている値の答え（`areka-emo-present`）。
- 余白を物理ピクセルの整数へ直す丸めと、裏返しでの左右・上下の入れ替え。
- 窓の余白（`WindowInsets`）: OS へ書く矩形と OS から受ける矩形・座標の足し引き（`wintf`）。
- 描画面の余白（`SurfaceInsets`）: 描画面の大きさ・原点・間引きの窓枠・当たりの読み（`wintf`）。
- 余白のある窓の、立つ矩形で決めるモニタと DPI。
- 立つ矩形をほかのスレッドから読む口（`standing_rect`）。

### Out of Boundary

- 余白の値を決めること、時計、フレームを起こすこと。本仕様の着地の時点で本番の呼び手は無い。
- `areka-placement` の位置の計算。`WindowPos` を読む所も書く所も変えない。
- 外形（`DrawPlan.extent`）・`NativeExtent`・`target_physical_size`・`EmoPresenter::drawn_extent` の意味。余白を混ぜない。`drawn_extent` は `areka-runtime` の倍率の相が読むので、余白が在っても同じ値を答える。
- 当たりの名前の範囲と、クリックの線（α が 128 以上）。
- 利用者の使う入口（台本・設定・MCP）を足すこと。

### Allowed Dependencies

- 向きは今のまま: `wintf` → `areka-emo-present` → `areka-placement` → `areka-runtime` → `areka-input`・`areka-session` → `areka`（右が左を使う）。逆向きの参照は誤りとする。
- `wintf` は外形・スコープ・原寸の語を知らず、物理ピクセルの余白（`InsetsPx`）だけを扱う。
- `areka-emo-present` は原寸の余白（`OverflowMargin`）を受け、`InsetsPx` に直して渡す。2 つは別の型で、混ぜるとコンパイルが通らない。
- 依存するクレートは足さない。`wintf` の Windows の束縛に `MonitorFromRect` を 1 つ足す。

### Revalidation Triggers

- `OverflowMargin` の単位、`set_target_overflow` の寿命か呼ぶ位置が変わる → `element-keyframe-motion`・`balloon-window-keyframe`。
- `WindowPos` が立つ矩形でなくなる → 配置・入力・`surfaces-basepos` の全部。
- `PointerState.client_point` が立つ矩形の左上から数えた値でなくなる → `areka-input`・`areka` のメニュー。
- 窓の根の Visual に掛けるずらしが変わる → 窓の直下に節を置く仕様（`balloon-window-keyframe`・`areka-emo-text`）。
- 描画面の持ち主の下に手動の持ち主を置く → `SurfaceInsets` の制約（下記）を見直す。

## Architecture

### Existing Architecture Analysis

- 描画面の大きさは `GlobalArrangement.bounds` の切り上げ（`wintf/src/ecs/graphics/systems/init.rs:31`・`surface.rs:154-157`）、間引きの窓枠は根の `Arrangement.size`（`visual/systems.rs:456`）、窓の大きさは `TagScale::extent` の四捨五入で決まる。3 つとも外形が元になる。
- 窓への書き込みは `enqueue_window_set_pos`（`areka-placement/src/follow/window_move.rs`・933 行）が指令を積み、`flush_window_pos_commands`（`wintf/src/ecs/window/command.rs`）が画面更新の後に 1 束で流す。指令を OS の引数へ写す所は `window_pos_args`（同 `:326`）の 1 か所である。`free` の窓のドラッグだけは `WM_MOUSEMOVE` が直に書く。
- キャラクターの窓は枠の無い `WS_POPUP` なので、クライアント領域と窓の矩形が同じである。
- フレームの順は `Update`（`frame_system`）→ `PostLayout` → `UISetup`（窓の指令を積む）→ `PreRenderSurface`・`RenderSurface`・`Composition`（絵）→ `flush`（窓）である。同じ `Update` の中で書いた値は、絵にも窓にも同じ画面更新で届く。
- `currentghost-property-others`・`ghost-fmo` の設計が `ghost_session_scope_rect.rs` を、`overlap-offscreen-events` の設計が `presenter/{target, hub}.rs` と `plan_extent.rs` の定数の公開を、本設計と分け合う。決めの食い違いは無い。先に着いた方のコードに合わせる。

### Architecture Pattern & Boundary Map

採る形は「1 枚の窓を広げ、OS との境目だけで余白を足し引きする」（調査の案 a-2 と P2）。

```mermaid
graph TB
    Caller[Motion spec caller]
    Port[TargetOverflow]
    Mount[VisualMount]
    WIn[WindowInsets]
    SIn[SurfaceInsets]
    Placement[Placement and WindowPos]
    Bound[OS boundary]
    Table[Insets table]
    OS[Windows]
    Draw[Draw tree and surface]
    Input[areka input]
    Session[scope rect reader]

    Caller --> Port
    Port --> Mount
    Mount --> SIn
    Port --> WIn
    SIn --> Draw
    WIn --> Bound
    Placement --> Bound
    Bound --> Table
    Bound --> OS
    OS --> Bound
    Bound --> Placement
    Bound --> Input
    Table --> Session
```

### 主な決め

| # | 決め | 理由 | 退けた形 |
|---|---|---|---|
| 1 | **窓は 1 枚のまま広げる**（案 a） | 動くときに絵が割れない（1.1・3.4）。重なりの順とクリックの抜けの仕組みが変わらない | 案 b・d は窓が 1 枚増え、所有の鎖・入力の付け先・DPI の従わせ方まで作り直す。3.2 は書き込みを揃える約束なので、2 枚を入れ替える必要が無い |
| 2 | **`WindowPos` は立つ矩形のまま持つ**（a-2） | 調査で数えた読み手 68 か所のうち、直すのは放した点の内外を見る 1 か所（`click.rs`）で済む。後から足す読み手も、何も知らずに正しい値を読む | a-1 は読む所を全部直す。引き忘れは余白 0 のテストでは見つからない |
| 3 | **描画面だけに整数の原点を持たせる**（P2） | 持ち主の `Arrangement` は原点 0・外形のままなので、`mount.rs:69-79` の決まりが保たれる。ずれが整数なので、外形の内側の画素が変わらない。例外は 3 つある。100% でない倍率では、外形の縁の 1 画素が外の画素と混ざる。傾けた element は、150%・200% で ±1 ずれうる。傾けたまとまりとサーフェス全体では、傾いた縁から原寸 1.5 px 以内のぼかしが変わり、ほかの画素も ±1 ずれうる | P1 は節を原寸の単位でずらすので、125% などで画素の途中に載る |
| 4 | **引く余白は「OS へ書いた余白」**（`applied`） | 指令を積んでから流すまでに届いた知らせは、まだ古い窓の矩形を運ぶ。求める値（`target`）で引くと立つ矩形がずれる。引かれる側は、知らせが運ぶ値でなく、OS が今答える窓の矩形にする（「流しの手順」の後の決まり） | 指令に余白を持たせる形は、合流の決まりと全部の積み手を変える |
| 5 | **4 辺は別々のまま窓に当てる** | 面積が増えない。2.9 の答えと窓の広がりが一致する | 左右・上下を同じ幅にする形（H2）は、効き目が実測（M2）待ちである |
| 6 | **DPI と色のモニタは立つ矩形で引き直す** | OS は広げた窓で決めるので、倍率の行き来が起きうる（7.1） | OS の値をそのまま使う形 |
| 7 | **余白の物理の幅は四捨五入** | 窓の大きさと同じ丸め（`ScaleRatio::scale_len`）になり、丸めの決まりが 1 つで済む | 切り上げは、倍率を戻したときの幅が外形の丸めと揃わない |

決め 2 で `char_watch.rs:212` も直さずに済む。この行は窓の外なら名前無しと答える。外形の外では名前を答えない決め（5.5）と同じ答えになる。

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 窓 | Win32（`SetWindowPos`・`DeferWindowPos`・`MonitorFromRect`・`GetDpiForMonitor`） | 広げた窓の書き込みと、立つ矩形のモニタ | `MonitorFromRect` を束縛に足す |
| 描画 | Direct2D ＋ WUC | 余白つきの描画面、窓の根のずらし | 新しい型は使わない |
| ECS | bevy_ecs 0.20 | 部品 2 つ、係 1 つ | `UISetup` に足す |

## File Structure Plan

### 新しいファイル

```
crates/
├── pilot/examples/pilot-window-overflow/{main.rs, README.md}  # 最初のタスクの検体（M1〜M4・M6〜M9）と結果。本番は頼らない
├── wintf/src/ecs/window/
│   ├── window_insets.rs            # WindowInsets・余白の表・足し引き・standing_rect・apply_window_insets
│   ├── window_insets_tests.rs      # 表と足し引き（画面なし）
│   ├── window_insets_real_tests.rs # 自分の見えない窓で OS の矩形を読む
│   ├── standing_monitor.rs         # 立つ矩形のモニタと DPI
│   └── standing_monitor_tests.rs
├── wintf/src/ecs/window_proc/insets_message_tests.rs  # 知らせとマウスの座標（画面なし）
├── wintf/src/ecs/graphics/visual/
│   ├── insets.rs                   # SurfaceInsets と、大きさ・原点・窓枠の計算
│   └── insets_tests.rs             # 計算（画面なし）と描画（WARP）
├── areka-emo-present/src/presenter/
│   ├── overflow.rs                 # OverflowMargin・TargetOverflow・口・上限・記録
│   ├── overflow_tests.rs           # 受け取り・上限・寿命・記録
│   ├── overflow_warp_tests.rs      # 見え方の画素
│   └── overflow_dump_tests.rs      # 書き出しと縮小の絵
├── areka-input/src/
│   ├── release_inside.rs           # 放した点が窓の中か
│   └── release_inside_tests.rs
└── areka-runtime/
    ├── src/frame_overflow_parity_tests.rs  # 余白の有無で同じ操作を比べる
    ├── src/frame_overflow_order_tests.rs   # 同じフレームに重なる変化
    └── examples/overflow-probe.rs          # 実機の確かめ（collision-probe と同じ形）
```

実測の記録は `.kiro/specs/completed/surface-overflow-draw/verification/` に置く。

### 変えるファイル

| ファイル（今の行数） | 変える事 |
|---|---|
| `tool-bindings/src/wintf.txt`・`wintf/src/bindings.rs` | `MonitorFromRect` を足して作り直す |
| `tool-bindings/src/pilot.dev.txt`・`pilot/tests/support/bindings.rs` | 検体が使う名前を足して作り直す |
| `wintf/src/ecs/types.rs`（474） | `InsetsPx` |
| `areka-emo-compose/src/plan_extent.rs`（264）・`plan.rs`・`lib.rs` | 上限の定数 `MAX_EXTENT`・`MAX_AREA` を `pub` にする。値も使い方も変えない |
| `wintf/src/ecs/mod.rs`・`window/mod.rs`・`graphics/visual/mod.rs`・`window_proc/mod.rs` | モジュールの宣言と再輸出 |
| `wintf/src/ecs/world/mod.rs`（728） | `apply_window_insets` の登録 |
| `wintf/src/ecs/window/command.rs`（970） | `window_pos_args` で広げ、流しの前後に表を更新する。足せるのは 30 行までなので、先に末尾の `mod tests`（約 60 行）を `command_tests.rs` へ移す |
| `wintf/src/ecs/window/transition_diag.rs`（858） | `ORIGIN_WINDOW_INSETS` |
| `wintf/src/ecs/window/window_handle.rs`（438） | 取っ手が外れるとき表から消す |
| `wintf/src/ecs/window/other_window.rs`（306） | 自分の窓の枠を立つ矩形で答える（`read_facts`） |
| `wintf/src/ecs/window_proc/window_pos.rs`（541） | 受けた矩形から余白を引き、DPI と画面の記録を立つ矩形で決める |
| `wintf/src/ecs/window_proc/mouse_move.rs`（525）・`mouse_click.rs`（562） | 座標の入口で余白を引く。ドラッグの直の書き込みで足す |
| `wintf/src/ecs/pointer/nchittest_cache.rs`（261）・`clickthrough/controller.rs`（376）・`cursor/answer.rs`（273） | `ScreenToClient` の答えから余白を引く。カーソルの DPI は窓の `DPI` から読む |
| `wintf/src/ecs/layout/hit_test/mod.rs`（583） | `SurfaceAlpha` の範囲と読む座標 |
| `wintf/src/ecs/graphics/systems/render.rs`（438）・`surface.rs`（362）・`visual_sync.rs`（430）・`surface_tone.rs`（207） | 原点・大きさ・Visual の位置・画面の読み |
| `wintf/src/ecs/graphics/visual/systems.rs`（585）・`graphics/offscreen.rs` | 窓枠と変化の門・窓枠を選べる書き出し |
| `areka-emo-present/src/mount.rs`（373）・`tag_scale.rs`・`offscreen.rs`（157）・`lib.rs`・`presenter.rs`（253） | 余白を書く口・丸めと裏返し・窓枠・再輸出 |
| `areka-emo-present/src/presenter/{hub, target, show, replace, hit, snapshot, read}.rs` | 欄の追加・表示のたびの当て直し・外したときの 0・負の座標・書き出しの窓枠・`TextSlotView` に右と下の見せている幅（`revealed_beyond`）を足す |
| `areka-emo-text/src/actor_box.rs`（583）・`actor.rs`・`actor_forget.rs`・`actor_present.rs`（976）・`actor_box_sync_tests.rs`（799） | 箱の文字の面と印の面を切る右と下（`image_limit`）を、外形から「外形＋見せている余白」に広げる。余白が変わっても箱は登録したままにし、切る端の変わった面だけ大きさを変える。箱が外形をはみ出したときの記録の文。「窓の端で切れる」を、余白が在ればその内側まで見える、という文に直す。テストの定数 `OVERFLOW_MESSAGE` も同じ文にそろえる |
| `areka-input/src/click.rs`（207）・`lib.rs`（675） | 内外の判定を `release_inside` へ移す |
| `areka/src/menu/win32.rs`（180） | メニューの位置に余白を足す |
| `areka-session/src/ghost_session_scope_rect.rs`（357） | `standing_rect` を先に読む |
| `doc/COMPAT_ARCHITECTURE.md`・`doc/keyframe-grammar.md` | 11.1〜11.4 |
| `areka-runtime/src/lib.rs`（787） | 新しいテスト 2 本（`frame_overflow_parity_tests`・`frame_overflow_order_tests`）の宣言だけ |

`areka-placement` の本番のファイルは変えない。`areka-runtime/src/frame.rs` も変えない。`raise-on-talk` が `frame.rs` を触るので、テストの宣言も `lib.rs` に置く。テストの足場は `crate::frame::test_support` から使える。

## System Flows

### 余白が変わるフレーム

```mermaid
sequenceDiagram
    participant C as Caller phase
    participant P as EmoPresenter
    participant W as World
    participant S as apply window insets
    participant G as Graphics schedules
    participant F as Flush
    participant O as Windows

    C->>P: set target overflow
    P->>W: WindowInsets and SurfaceInsets
    C->>P: set target looks
    P->>W: draw nodes
    Note over W: other phases move or resize WindowPos
    S->>W: read WindowInsets and WindowPos
    S->>F: target and full rect command
    G->>O: surface and root offset
    F->>F: applied becomes target
    F->>O: one DeferWindowPos batch
    O->>W: WM WINDOWPOSCHANGED minus applied
```

- `apply_window_insets` は `UISetup` で `create_windows` と `apply_window_pos_changes` の後、`apply_window_hidden` の前に回る。配置の相が積んだ指令より後に、今の `WindowPos` から「位置と大きさの両方」を積む。同じ窓の指令は今の合流で 1 本になるので、古い余白と新しい余白が混ざらない（3.2・3.3）。
- 1 つの束の `WM_WINDOWPOSCHANGED` は、束の全部が当たった後に届く。先の指令の知らせや、重なり・表示だけの指令の知らせは当たる前の矩形を運ぶので、余白のある窓では `GetWindowRect` の答えから `applied` を引く。
- 絵の値は `Composition` までに、窓の値は直後の流しで書く。保証するのはここまでで、画面で同時に見えることは約束しない（3.6）。
- 部品は `set_if_neq` で書く。同じ余白なら変化の印が立たず、指令も描き直しも起きない（3.5）。

### 座標

立つ矩形の左上を基準にした座標を「立つ座標」と呼ぶ。

| 向き | 計算 |
|---|---|
| 立つ矩形 → OS の窓 | 左上から（左, 上）を引き、大きさに（左＋右, 上＋下）を足す |
| OS の窓 → 立つ矩形 | 逆。余白は `applied` |
| OS のクライアント座標 → 立つ座標 | （左, 上）を引く |
| 立つ座標 → 描画面の画素 | `SurfaceInsets` の（左, 上）を足す |

ウィンドウの手続きの入口で立つ座標に直すので、`PointerState.client_point`・`hit_test_in_window`・`screen_point`・ツールチップは今の式のまま正しい。箱と文字の位置も、窓の根の Visual を（左, 上）だけずらせば変えずに済む（6.3）。

箱の見える範囲は、ずらしだけでは足りない。文字の層が、箱の文字の面と印の面を外形の右と下で切っているからである（`image_limit`。左と上は切らない）。切る端を次のように広げる（6.5）。

- 右と下の端を「外形＋見せている余白」にする。幅は `TextSlotView::revealed_beyond` が、画面の向き・原寸・切り上げで答える。箱は裏返したシェルでも裏返さずに並ぶので、裏返した軸では絵の左と上の余白が右と下に来る。
- 縦横の倍率が違うとき、箱は小さい方の倍率で並ぶ。余白が在る辺では、窓の端をその倍率で戻した所まで見せる。
- 余白 0 の辺は今と同じ所で切る（9.1）。面が箱より大きくなることは無い。
- 余白で広げた面は、文字の面の上限（一辺 16,384・面積 2^25）に収まる所で切る。面積では幅を先に広げ、残りで高さを広げる。余白 0 で切った大きさより小さくはしない。原寸 1px 以上を失うときは、箱ごとに状態の変わり目で 1 回だけ警告する。
- 箱の同期（`sync_boxes`、`run_text_scale_phase` の中）が毎フレーム読む。余白が変わっても登録し直さないので、文字の進み・送り・矢印は残る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.3, 1.4 | はみ出した分を続けて描く | SurfaceInsets | `surface_size_px`・`replay_transform`・`visible_rect` | 余白が変わるフレーム |
| 1.5 | 止まった絵の外の分も見せる | SurfaceInsets | `visible_rect`（項ごとの切り抜きは足さない） | — |
| 1.6, 1.7 | 倍率と裏返し | TargetOverflow | `TagScale::screen_insets` | — |
| 1.8 | `reduce` の消える範囲 | SurfaceInsets | `visible_rect` での間引き | — |
| 2.1, 2.2, 2.3 | 受け取りと寿命 | TargetOverflow | `set_target_overflow` | — |
| 2.4 | シェル・ゴーストの替わりで 0 | TargetOverflow | `detach_target` | — |
| 2.5, 2.6, 2.8 | 上限 | TargetOverflow | `fit` | — |
| 2.7 | 記録 | TargetOverflow | `warn!`（`noted`） | — |
| 2.9 | 使う値の答え | TargetOverflow | 戻り値・`target_overflow` | — |
| 3.1, 3.2, 3.3 | 同じ画面更新で書く | WindowInsets・InsetsTable | `apply_window_insets`・`settle` | 余白が変わるフレーム |
| 3.4 | 動いても割れない | 1 枚の窓 | — | — |
| 3.5 | 変わらなければ書かない | TargetOverflow・WindowInsets | `set_if_neq` | — |
| 3.6 | ずれの実測 | pilot・overflow-probe | `verification/` | — |
| 4.1, 4.2, 4.5 | 立つ位置を保つ | InsetsTable | `expand`・`contract`・`standing_rect` | 座標 |
| 4.3, 4.4 | `rect`・`currentmonitor` | InsetsTable・scope rect | `standing_rect` | — |
| 5.1, 5.2, 5.3 | α で受ける・通す | SurfaceInsets・座標の入口 | `surface_alpha_hits`・`to_standing_point` | 座標 |
| 5.4, 5.5 | 座標と名前 | hit | `hit_region_client` | 座標 |
| 5.6 | ドラッグの量 | InsetsTable | `to_os_origin` | — |
| 5.7 | 放した点 | ReleaseInside | `released_inside` | — |
| 6.1, 6.2, 6.4 | バルーンと重なり | 変更なし（`WindowPos` と所有の鎖） | — | — |
| 6.3, 6.5 | シェルの箱 | 窓の根のずらし・箱の面を切る端 | `visual_property_sync_system`・`TextSlotView::revealed_beyond`・`image_limit` | 座標 |
| 7.1, 7.5 | モニタと倍率 | StandingMonitor・TargetOverflow | `standing_dpi`・`monitor_of` | — |
| 7.2, 7.3, 7.4 | 隣のモニタと画面の端 | 1 枚の窓・変更なし（配置） | — | — |
| 8.1, 8.2 | 書き出し | Snapshot | `render_plan_at` の `reveal` | — |
| 8.3 | 縮小の絵を作り直さない | TargetOverflow | `ShownPictureChanged` を出さない | — |
| 9.1, 9.2, 9.4 | 余白 0 を変えない | 全部 | 部品が無ければ今の道 | — |
| 9.3 | 0 に戻す | InsetsTable・SurfaceInsets | `finish` | — |
| 10.1, 10.2, 10.3, 10.4, 10.5, 10.6 | 自動の確かめ | Testing Strategy | — | — |
| 10.7, 10.8, 10.9 | 実機の確かめ | pilot・overflow-probe | — | — |
| 11.1, 11.2, 11.3, 11.4 | 文書 | `doc/` | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req | Contracts |
|---|---|---|---|---|
| TargetOverflow | areka-emo-present | 余白を受け、上限に収め、物理の幅にして書く | 1.6, 1.7, 2.1〜2.9, 3.5, 7.5, 8.3 | Service, State |
| WindowInsets・InsetsTable | wintf | OS との境目で足し引きする | 3.1〜3.5, 4.1〜4.5, 5.6, 9.3 | Service, State |
| StandingMonitor | wintf | 立つ矩形のモニタと DPI | 7.1, 7.5 | Service |
| SurfaceInsets | wintf | 描画面を整数の原点つきで広げる | 1.1〜1.5, 1.8, 5.1, 5.2 | Service, State |
| 座標の入口 | wintf | クライアント座標を立つ座標へ直す | 5.1〜5.4 | Service |
| ReleaseInside | areka-input | 放した点の内外 | 5.7 | Service |
| Snapshot | areka-emo-present | 外形の大きさのまま画面と同じ間引きで描く | 8.1, 8.2 | Service |

### areka-emo-present

#### TargetOverflow（`presenter/overflow.rs`）

後続の仕様が使う口はこの 2 つだけである。

```rust
/// 外形の外に見せる幅（原寸のピクセル・絵の向きの左上右下）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OverflowMargin {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl EmoPresenter {
    /// 余白を渡し、今使う値を返す。次に渡すまで保つ。
    pub fn set_target_overflow(
        &mut self,
        world: &mut World,
        target: TargetId,
        margin: OverflowMargin,
    ) -> Result<OverflowMargin, PresentError>;

    /// 今使っている余白（収めた後の値）。未装着は `None`、未表示は 0。
    pub fn target_overflow(&self, target: TargetId) -> Option<OverflowMargin>;
}
```

- **呼ぶ位置**: フレームの相の中で、表示の指令の後に `set_target_looks` と続けて呼ぶ。2 つの順は問わない。シェルの箱も同じフレームで合わせるには、`run_text_scale_phase`（箱の同期）より前に呼ぶ。後に呼ぶと、箱だけ次のフレームで切り直す。フレームを起こす（`TickWaker`）のは呼び手である。
- **誤り**: 未装着は `error!` と `PresentError::TargetNotAttached`。ほかに失敗は無い。
- **見える前**: 一度も表示していない対象では値を置くだけで、最初の表示と同じフレームに効く。隠れている対象にはその場で当てるので、見える前に済ませられる。
- **バルーン**: 口は `TargetId` で受け、シェルかバルーンかを見ない。`balloon-window-keyframe` は同じ口を使える。本仕様が動きを確かめるのはキャラクターの窓だけである。

```rust
/// `PresentTarget.overflow`。
struct TargetOverflow {
    requested: OverflowMargin,
    used: OverflowMargin,
    noted: Vec<OverflowMargin>, // 記録済みの渡された値。16 種類まで
}

/// 外形・倍率に収めた余白と、窓と描画面へ書く幅（純粋な関数）。
fn fit(
    requested: OverflowMargin,
    native: (u32, u32),
    k: ScaleRatio,
    tag: TagScale,
) -> (OverflowMargin, InsetsPx);

impl TagScale {
    /// 画面の向きの幅。各辺を `scale_len` で丸め、負の軸は左右・上下を入れ替える。0 は 0、0 の軸も 0。
    pub(crate) fn screen_insets(self, k: ScaleRatio, m: OverflowMargin) -> InsetsPx;
}
```

`fit` の手順:

1. 渡された値が 4 辺とも 0 なら、何も計算せず 0 を返す（9.2）。
2. 各辺を外形の長い方の辺に収める（2.5）。
3. 見せる範囲を原寸と物理の両方で数え、どちらも一辺 16,384・面積 2^25 以下なら終わる。物理の外形は描画面と同じ切り上げで数える。上限の数は `areka-emo-compose` の `MAX_EXTENT`・`MAX_AREA` を公開して使う。
4. 越えるときは `各辺 × n / 65536`（切り捨て）が収まる最大の `n`（0〜65536）を二分探索で求める（2.6）。`n = 0` でも越えるなら 4 辺とも 0 にする。サーフェスの表示と倍率は変えない。
5. 渡された値と違えば、`target_id`・窓の名前（`Ghost-Char-Window-<スコープ>`）・渡された値・使う値を `warn!` に残す。`noted` に在る値では出さない。`noted` は 16 種類までとし、17 種類目では「以後は記録しない」と 1 度だけ出し、その後は何も出さない（2.7）。`noted` はシェルの差し替え（`apply_replace`）でも引き継ぐ。スコープは替わらないからである。

`fit` を呼ぶのは次の所で、結果は `VisualMount::set_insets` と `WindowInsets` へ続けて書く。

| 所 | 使う外形と倍率 |
|---|---|
| `set_target_overflow` | `native_size` と、最後に描いた倍率。どちらも無ければ値を置くだけ |
| `apply_show` の `mount.set_layout` の直後 | 今回の `native`・`scale`・`tag`（2.8・7.5・3.3） |
| `detach_target` | 窓の余白を 0 にする（2.4）。`apply_replace` は新しい装着を 0 から始め、余白を引き継がない |

`resize_hidden` は変えない。見えていない間は立つ矩形だけが新しい倍率になり、余白は次の表示で当て直される。

`WindowInsets`・`SurfaceInsets` は、0 でない値を初めて書くときに付ける。その後は外さずに 0 を書く。余白を渡していない窓には部品が無い（9.1・9.4）。

#### Hit（`presenter/hit.rs`）

- `alpha_hits` は立つ座標を `i32` のまま `surface_alpha_hits` へ渡す。負の座標を「当たらない」に倒す変換（`:170-175`）を外す。
- 縮約（`unscale_point`）と名前の描き先（外形の大きさの `IdTarget`）は変えない。外形の外は描き先の外なので、名前は出ず、座標だけが負か外形を越える値になる（5.4・5.5）。

#### Snapshot（`presenter/snapshot.rs`・`offscreen.rs`）

```rust
pub(crate) fn render_plan_at(
    gpu: &mut GpuAtlas,
    plan: &DrawPlan,
    compose: ComposeMode,
    asset: AssetColorSpace,
    size: (u32, u32),
    reveal: [f32; 4], // 原寸・絵の向きの左上右下。間引きの窓枠だけを広げる。絵の大きさと原点は変えない
) -> Result<ComposedSurface, PresentError>;
```

- `compose_last_shown`（`dump_surface` の今の見た目）だけが、使っている余白を `reveal` に渡す。余白の中の `reduce` が、画面と同じく外形の内側を消す（8.2）。
- 渡すのは原寸の余白そのものではなく、画面が実際に見せる幅である。画面の間引きは物理の画素へ丸めた余白で決まるので、`TagScale::revealed` が `screen_insets` の幅を倍率で割り、負の軸の左右・上下を戻して原寸にする。割り方は wintf の `visible_rect` と同じにし、縁にちょうど接する絵でも答えをそろえる。倍率は最後に描いた値（`applied_scales`）を使う。隠れている間に `resize_hidden` が窓だけを新しい倍率に合わせても、描画面と余白は最後に描いた倍率のままだからである。
- `last_shown` は、余白が 0 でない間は絵を返さず `Some((id, None))` とし、呼び手を `compose_last_shown` へ導く。値を映している間と同じ扱いである。書き出しの控えは余白を鍵に持たないためである。
- 縮小の絵（`compose_last_shown_within`）・単体の合成・オフラインの書き出しは `reveal` を 0 とする。余白だけが変わっても縮小の絵は変わらないので、作り直しも要らない（8.3）。

### wintf: 窓

#### WindowInsets と InsetsTable（`window/window_insets.rs`）

```rust
/// 物理ピクセルの幅（画面の向き）。`ecs/types.rs` に置く。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InsetsPx { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

/// 窓を立つ矩形より広げる幅。付ける窓は枠が無く、`DpiSuggestedRectPolicy::ExternalAuthority` を持つこと。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowInsets(pub InsetsPx);

/// 余白の変化・窓の生成・前の書き込みの失敗を見て、表の求める値を替え、位置と大きさの指令を積む。
/// 失敗は部品の変化に現れないので、変化の判定は中で行う。余白を持つ窓だけを回る。
pub fn apply_window_insets(
    windows: Query<(Ref<WindowHandle>, &WindowPos, Ref<WindowInsets>), With<Window>>,
);

/// 余白のある窓の立つ矩形（どのスレッドからも読める）。余白の無い窓は `None`。
pub fn standing_rect(window: WindowHandle) -> Option<RectI>;
/// 立つ座標 → OS のクライアント座標。
pub fn standing_to_client(window: WindowHandle, p: Point) -> Point;

pub(crate) fn to_standing_point(hwnd: HWND, p: (i32, i32)) -> (i32, i32);
pub(crate) fn to_os_origin(hwnd: HWND, p: (i32, i32)) -> (i32, i32);
pub(crate) fn expand(args: WindowPosArgs) -> WindowPosArgs;
pub(crate) fn contract(hwnd: HWND, os: RectI) -> RectI;
pub(crate) fn settle(commands: &[SetWindowPosCommand]);
pub(crate) fn write_failed(hwnd: HWND);
pub(crate) fn finish();
pub(crate) fn note_standing(hwnd: HWND, rect: RectI);
pub(crate) fn forget(hwnd: HWND);
```

**状態は 2 つに分ける。**

| 置き場 | 中身 | 読み手 |
|---|---|---|
| スレッドごとの表 `HWND → { target, applied, previous, retried }` | 求める余白・OS へ書いた余白・書く前の余白・積み直したか | UI スレッドの流し・ウィンドウの手続き |
| プロセスで 1 つの表 `HWND → 立つ矩形`（`RwLock`） | 最後に書いたか受けた立つ矩形 | `rect` の読み手（別のスレッド）・モニタの引き直し・お座りの相手の読み |

足し引きの表をスレッドごとに持つのは、並列に走るテストの偽の取っ手が同じ値になっても混ざらないようにするためである（`SELF_INITIATED_DEPTH` と同じ理由）。どちらも空なら 1 回の比べで抜け、確保もロックもしない（9.2）。

**流しの手順**（`flush_window_pos_commands`）:

1. `settle`: 位置と大きさの両方を書く指令が在り、`target ≠ applied` の窓だけ、`applied` を `target` にし、立つ矩形を指令の値にする。OS へ書く前に行う。`WM_WINDOWPOSCHANGED` が書き込みの内側で届くからである。
2. `window_pos_args` が `expand` を通す。`SWP_NOMOVE`・`SWP_NOSIZE` の付いた側は触らない。重なりだけの指令は変わらない。
3. 束が 1 件も当たらずに 1 本ずつの道へ回るときは、`unsettle` で `applied` を戻し、指令を書く直前に 1 本ごとの `settle` で替え直す。余白の指令より先の指令の知らせは、古い余白の窓の矩形で届くからである。1 本ずつの道で失敗した窓は `write_failed` で `applied` と立つ矩形を前の値へ戻す。次のフレームの `apply_window_insets` が、`target ≠ applied` の窓に 1 度だけ指令を積み直す。それも失敗したら、次に余白か窓が変わるまで積まない。
4. `finish`: `target` と `applied` がどちらも 0 の窓を両方の表から消す（9.3）。

**決まり**

- 指令（`SetWindowPosCommand`）の値は立つ矩形のまま。`WriteRecord` の `x`〜`cy` も立つ矩形で、読み戻した `after` は `contract` を通す。遷移の判定（`transition_judge*`）は 2 つの矩形を取り違えない。診断の行 O9（`log_window_write`）だけは、OS へ渡した値を出す。
- `WM_WINDOWPOSCHANGED` は、余白のある窓では `GetWindowRect` の矩形に（読めなければ `wp` の矩形に）`contract` を掛けてから今の処理へ渡し、`note_standing` で立つ矩形を写す。`note_standing` は足し引きの表に在る窓だけを書き換えるので、`forget` の後に届いた知らせで行が復活しない。
- ドラッグの始めの窓の位置（`DraggingState.initial_window_pos`）は立つ矩形で持つ。`WM_MOUSEMOVE` が直に書く所で `to_os_origin` を通す。つかんでいる間に余白が変わっても、始めの値を直さなくてよい（5.6）。
- 整合待ち（`DpiSyncHold`）の間に余白が変わると、`apply_window_insets` は今の立つ矩形のまま 1 回書く。位置も大きさも変えないので、待ちの目的に反しない。`enqueue_window_set_pos` を通らないので、見張りも鳴らない。
- `other_window.rs` の `read_facts` は、枠を読めた窓に限り、`standing_rect` が答えればその矩形を枠とする。隠れた窓と最小化の窓に枠を与えない。同じ areka のキャラクターに座るとき、相手の立つ矩形に座る（4.1）。別のプロセスの窓は表に無いので、余白を含む枠になる（11.3）。
- `ghost_session_scope_rect.rs` の `os_window_rect` は、先に `standing_rect` を読み、無ければ今の `GetWindowRect` を使う。`GetWindowRect` を使ったときは、その後で `standing_rect` をもう一度読み、答えればそちらを採る。初めての余白が 2 つの読みの間に当たっても、広げた矩形を答えないためである（4.3・4.4）。

#### StandingMonitor（`window/standing_monitor.rs`）

```rust
/// 窓の属するモニタ。余白のある窓は立つ矩形を `MonitorFromRect` に、ほかは今までどおり `MonitorFromWindow` に渡す。
pub(crate) fn monitor_of(hwnd: HWND, default_to: u32) -> HMONITOR;
/// 立つ矩形のモニタが OS の選ぶモニタと違うときの、立つ矩形のモニタの DPI。同じとき・余白の無い窓・読めないときは `None`。
pub(crate) fn standing_dpi(hwnd: HWND) -> Option<DPI>;
/// 位置の知らせの時点で、余白のある窓が持つべき DPI。モニタが同じで OS の窓の DPI と食い違うときは `None`。
pub(crate) fn dpi_after_move(hwnd: HWND) -> Option<DPI>;
```

`MonitorFromRect` は重なる面積の最も大きいモニタを返す。余白 0 の窓で OS が面積で決めるのと同じ選び方である。

- `standing_dpi` は、立つ矩形のモニタが `MonitorFromWindow` の答えと違うときだけ `GetDpiForMonitor` の値を返し、同じときは `None` を返す。同じモニタなら OS の値がそのまま正しく、設定で倍率を変えた直後の `GetDpiForMonitor` が新しい値を返すかを確かめていないためである。
- `WM_DPICHANGED`: `standing_dpi` が答えればその値を、答えなければ OS の知らせの値を使う。提案の位置は、余白のある窓では書かない。
- 余白のある窓では、今の `DPI` と違うときだけ書き、`windpi` の行もそのときだけ出す。同じ値を書くと `Changed<DPI>` が立って置き直しが走り、遷移の判定の数も増える。余白の無い窓の道は変えない（9.1）。
- `WM_WINDOWPOSCHANGED`: 余白のある窓では、立つ矩形を写した後で `dpi_after_move` を引き、答えがあって `DPI` と違えば書く。`dpi_after_move` は立つ矩形のモニタの DPI を答える。ただし、モニタが同じなのに `GetDpiForWindow` と値が違うときは答えない（`WM_DPICHANGED` に任せる）。OS は位置の知らせの後で窓の DPI を替えるので、この時点の `GetDpiForWindow` は前の値を返すことがあり、書くと倍率が行って戻るためである（実の 2 画面で確認）。広げた窓では、立つ矩形がモニタをまたいでも OS の知らせが来ないことがあるためである。
- `note_window_monitor` と `surface_tone.rs` の `read_window_output` は `monitor_of` を使う。
- モニタの構成の変化（`detect_display_change_system`）と作業領域は、`WindowPos` の中心で選ぶ今の決まりのまま変えない。
- カーソルの大きさ（`cursor/answer.rs`）は、余白のある窓では `GetDpiForWindow` でなく `DPI` を読む。

### wintf: 描画

#### SurfaceInsets（`graphics/visual/insets.rs`）

```rust
/// 描画面を持ち主の範囲より広げる幅。持ち主の `Arrangement` と `GlobalArrangement` は変わらない。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SurfaceInsets(pub InsetsPx);

/// 描画面の大きさ（今の切り上げの大きさ ＋ 余白）。
pub(crate) fn surface_size_px(g: &GlobalArrangement, i: Option<&SurfaceInsets>) -> Option<(u32, u32)>;
/// 根の間引きの窓枠（DIP）。余白が無ければ `size` の矩形そのもの。
pub(crate) fn visible_rect(size: Size, g: &GlobalArrangement, i: Option<&SurfaceInsets>) -> Aabb;
/// 入れ物へ合成するときの根の変換（`systems/render.rs` の今の関数に引数を足す）。裏返しのずらしに余白の左上を足す。
pub(crate) fn replay_transform(
    g: &GlobalArrangement,
    tree: Option<&DrawTree>,
    i: Option<&SurfaceInsets>,
) -> Matrix3x2;
```

| 使う所 | 変わる事 |
|---|---|
| `deferred_surface_creation_system` | 大きさ。見る変化に `Changed<SurfaceInsets>` を足す |
| `update_draw_trees` | 窓枠と、上げ下げの判断へ渡す `to_px`・`host_px`。変化の門と「組み直すか」に `SurfaceInsets` を足す。左右の合計が同じで原点だけが変わる回も、木の書き直しで描き直しの印が立つ |
| `render_surface` | 根の変換。変換が変わった回は、今の決まり（`FullReason::Scale`）で全部を描く |
| `visual_property_sync_system` | 持ち主の Visual の位置から（左, 上）を引く。窓の根の Visual には `WindowInsets` の（左, 上）を置く（今は窓を飛ばす）。`PropertySyncFilter` に `Changed<SurfaceInsets>` と `Changed<WindowInsets>` を足す。余白だけが変わる回は `Arrangement` も `GlobalArrangement` も変わらないので、足さないとこの係が動かず、絵が余白の分ずれたまま残る |
| `hit_test_entity_ex` の `SurfaceAlpha` | 範囲を余白の分だけ広げて内外を見る |
| `surface_alpha_hits` | 引数を持ち主の左上からの `i32` に変え、余白を足してから画素を読む。足して負なら当たらない |

描画面の持ち主の位置は `−(左, 上)`、窓の根は `+(左, 上)` なので、描画面は窓のクライアントの左上に重なる。

**制約**: `SurfaceInsets` を付ける持ち主は、切り抜き（`Visual.clip`）・`VisualTransform`・`SurfacePlacement` を持たず、下に手動の持ち主を持たない。シェルとバルーンの描画面（`emo-surface`）はこれを満たす。破ったら `warn!` を 1 度残す。

**今のコードがそのまま満たす事**

- `blend-dither` の点の原点（`draw/emit_dissolve.rs` の `dot_origin`）は、根の変換の平行移動から決まる。`replay_transform` が余白をその平行移動に足すので、点は余白が在っても外形の左上から数えられる。
- 計画には外形の外の項も残っている（`look_apply.rs:156`）。窓枠を広げれば、値の当たっていない絵の外の分も見える（1.5）。項ごとの切り抜きは足さない。
- `reduce` のような重ね方は、囲む切り抜きか描画面の全面で効く。窓枠が見せる範囲になれば、消す範囲も見せる範囲になる。間引かれるのは、見せる範囲の外へ全部出たときである（1.8）。中身の無いまとめ（`draw_nodes.rs` の `hollow`）は間引かれないための印なので、外形の大きさのままでよい。
- 原寸のまとめの 1 枚は、整数の原寸の矩形で切り出される（`builder.rs` の `sheet_aabb`）。負の座標まで広がっても、原寸の画素の格子は動かない。

`offscreen.rs` には、窓枠を引数に取る `render_tree_offscreen_in(device, world, root, size, root_transform, view: Aabb)` を足す。今の `render_tree_offscreen` は `view` に根の大きさを渡して呼ぶ。

### areka-input と areka

#### ReleaseInside（`release_inside.rs`）

```rust
/// 放した点（立つ座標）が窓の中か。
pub(crate) fn released_inside(world: &World, window: Entity, x: i64, y: i64) -> bool;
```

1. 立つ矩形の中なら真。大きさが無ければ今と同じく真とし、`trace!` を残す。
2. `WindowInsets` が無いか 0、または点が見せる範囲の外なら偽。
3. 残りは `hit_test_in_window` が何かに当たれば真。クリックの透過と同じ α の判定になる（5.7）。

余白が 0 のときは 1 だけで決まり、今と同じ答えになる。

#### メニューの位置（`areka/src/menu/win32.rs`）

`client_to_screen` は `standing_to_client` を通してから `ClientToScreen` を呼ぶ。`client_point` を OS へ渡す所はここだけである。

## Data Models

持つ値は次の 4 つで、保存はしない。

| 値 | 単位・向き | 持ち主 | 寿命 |
|---|---|---|---|
| `requested`・`used` | 原寸・絵の向き | `PresentTarget` | 装着の間。差し替えで 0 |
| `WindowInsets`・`SurfaceInsets` | 物理・画面の向き | ECS の部品 | 窓・描画面の間 |
| `target`・`applied` | 同上 | スレッドごとの表 | 窓の取っ手の間 |
| 立つ矩形 | 画面座標 | プロセスで 1 つの表 | 余白が 0 でない間 |

## Error Handling

| 起きる事 | 扱い |
|---|---|
| 未装着の対象へ渡した | `error!` と `TargetNotAttached`。何も変えない |
| 上限を越えた | 収めて続ける。`warn!` を渡された値ごとに 1 度、対象ごとに 16 種類まで |
| 描画面を作れない | 今の `error!` のまま。前の描画面が残るが、窓と Visual は新しい余白で動くので、次に作れるまで絵がずれうる。上限（`fit`）でこの場面を避ける |
| 窓の書き込みに失敗 | 今の `warn!`。`applied` と立つ矩形を戻す |
| 立つ矩形のモニタか DPI を読めない | OS の値を使い、`debug!` を残す |
| `rect` の読み手が表を読めない（ロックの毒） | 中身で続ける。今の `ScopeWindowTable` と同じ扱い |

## Testing Strategy

どれも Windows で動かす。**画面なし**は窓を出さず偽の取っ手で動く物、**WARP** はソフトウェアの装置で画素を読む物、**実の GPU** はその PC の GPU の装置で画素を読む物、**見えない窓**は自分の隠した窓で OS の答えを読む物、**実機**は人が画面を見る物である。

### 自動

| # | 場所 | 動く所 | 確かめる事 | 要件 |
|---|---|---|---|---|
| T1 | `overflow_tests.rs` | 画面なし | 既定 0・保持・隠れても残る・差し替えで 0・戻り値と照会・上限 3 種・同じ割合・外形だけで越えると 0・`warn!` 1 度・17 種類目で記録が止まる・外形と倍率の変化での当て直し・`drawn_extent` の答えが余白の有無で同じ | 10.3（2.1〜2.9） |
| T2 | `overflow_warp_tests.rs` | 実の GPU（`make_world_with_gpu`） | 対象 3 種 × 値 6 種で、上・左・右・下へ出た画素が余白の中に在り、外には無い。外形の内側は余白 0 の絵とバイトで一致する（倍率 100・125・150・200%。100% でない倍率では、補間が外の画素も混ぜるので外形の縁の 1 画素を除く。傾けた element は 150%・200% で ±1 を許す）。傾けたまとまりとサーフェス全体は例外で、せん断では傾いた縁から原寸 1.5 px 以内のぼかしの差を 24 まで許し、ほかの画素と回転は ±1 とする（作業用の絵の大きさが見せる範囲で変わるため。24 は Intel Arc での実測から決めたので、別の GPU では測り直す）。半透明の `blend-dither` の絵も、余白 0 と 4 辺違いで、倍率 100%・125% の内側を比べる（125% では縁の 1 画素を除き、±1 を許す）。余白の中の絵は、同じ絵を広い外形の内側に置いた絵とも比べる（乗算の絵を含む。まとまりとサーフェス全体のせん断は片方の軸だけ） | 10.2（1.1〜1.4・1.6） |
| T3 | 同上 | 同上 | 負の位置の element・数えない `random` のコマが見える。0 の辺では見えない。負の倍率で余白が入れ替わる。`reduce` は 1 画素でも残れば消し、全部出たらやめる | 10.2（1.5・1.7・1.8） |
| T4 | `overflow_dump_tests.rs` | 実の GPU（`make_world_with_gpu`） | 大きさと原点が同じ。外形の内側が T3 の `reduce` を含めて画面の絵と一致する（倍率 100%）。`reduce` が消すのをやめる境は、倍率 100・125・150% と裏返しで画面と同じになる。縮小の絵が同じで、作り直しの合図が出ない | 10.5（8.1〜8.3） |
| T5 | `presenter_valued_click_tests.rs`・`hit_test/surface_alpha_tests.rs` | 実の GPU（`make_world_with_gpu`） | はみ出した点の α 127・128 の境、負の座標、外では名前が無い、内側の名前は同じ | 10.5（5.1・5.2・5.4・5.5） |
| T6 | `window_insets_tests.rs` | 画面なし | 足し引きの往復、旗ごとの扱い、積んだ後・流す前に届いた矩形が古い余白で引かれる、失敗で戻る、0 で表が空になる | 10.4・10.5 |
| T7 | `insets_message_tests.rs` | 画面なし | マウスの移動・押し・ダブルクリック・ドラッグの量・`WM_WINDOWPOSCHANGED`・`WM_DPICHANGED` を余白の有無で比べる。立つ矩形のモニタを差し替え、OS の違う DPI を採らないこと。同じ DPI の知らせで `Changed<DPI>` も `windpi` の行も出ないこと。設定での倍率の変化は OS の値を採ること | 10.5（5.3・5.6・7.1・7.2・7.5） |
| T8 | `window_insets_real_tests.rs` | 見えない窓 | 流した後の `GetWindowRect` が立つ矩形 ＋ 余白、`standing_rect` と `read_facts` の枠が立つ矩形、画面の外へ出る余白でも立つ矩形が動かない | 10.5（4.3・7.3・7.4） |
| T9 | `frame_overflow_parity_tests.rs` | 画面なし | 4.1 の項目を 1 つずつ、余白 0・4 辺同じ・4 辺違いの 3 通りで流し、`WindowPos`・覚えた値・バルーンの位置・`OnMoveComplete` を比べる。バルーンの位置は、台本が置いて利用者が動かした後に拡大率の違うモニタへ移す場面も比べる。流した指令は `wintf` の `test-support` の口で、OS を呼ばずに `settle`・`expand`・`contract`・`finish` まで通す。立つ矩形の表はプロセスで 1 つなので、窓の取っ手はテストごとに別の値にする | 10.1・10.5（4.1〜4.5・6.1・6.2） |
| T10 | `frame_overflow_order_tests.rs` | 画面なし ＋ 実の GPU（`gpu_on`） | 余白・値・サーフェス・倍率・移動が同じフレームに変わる並びで、フレームごとに窓の指令が 1 本、広げた矩形と描画面の大きさと原点が同じ余白を使う。同じ余白なら指令も描き直しも 0。見えている間に余白だけを変える並びで、持ち主と窓の根の Visual のずらしの和が 0 になる | 10.4（3.1〜3.5） |
| T11 | `release_inside_tests.rs`・`shell_box_margin_tests.rs`・`actor_box_margin_tests.rs`・`overflow_target_tests.rs` への追加 | 画面なし | 放した点の 4 通り、箱の文字と選択肢の位置、はみ出した箱が当たる、余白の変化で箱の面を切り直す | 10.5（5.7・6.3・6.5） |
| T12 | 今ある檻と `wintf`・`areka-emo-present` の確保の数え | 画面なし・実の GPU | 余白 0 で部品が付かず、窓・描画面・描き直し・確保の数が変わらない。0 へ戻した後の大きさが元と同じ。別のスコープが変わらない。重なりの順の檻がそのまま通る | 10.6（9.1〜9.4・6.4） |

T9 の項目は、起動・並べ直し・キャラクターの並び・吸い付き・寄せ・見える範囲・大きさと倍率と作業領域の変化・記憶の往復・お座り（画面・ほかの窓・自分の窓）・`\![move]`（ほかのゴーストを含む）・時間つきの移動・面の `move`・窓の組の 13 で、4.1 の箇条書きを全部覆う。

### 実機

`overflow-probe` は、`collision-probe` と同じく公開の口だけで emo2 のシェルを窓に出し、`set_target_overflow` と `set_target_looks` をその場で呼ぶ。キーで余白と値を替え、`run_dpi_phase` を毎フレーム回す。利用者の使う入口は足さない（10.7）。

| # | 手順 | 要件 |
|---|---|---|
| R1 | 上へ 30 跳ねた頭が見える | 10.8 ⑴ |
| R2 | 見えている間に左か上の余白を 0 ↔ 30 で替え、ずれが見えるかを録画のコマで読む（200%。100% の画面では確かめず、そのことを記録する） | 10.8 ⑵・3.6 |
| R3 | 余白の透明な所をクリックし、ファイルを落として、後ろの窓に届く | 10.8 ⑶・5.3 |
| R4 | 倍率の違う 2 枚の境に置き、倍率と色の記録が 1 度も行き来しない | 10.8 ⑷・7.1 |

環境が無い項目は「確かめていない」と書き、合格にしない（10.9）。

## Windows で測る値

最初のタスクは `pilot-window-overflow` である。`wintf` を使わず、枠なしの窓・WUC の描画面・根のずらしだけで組むので、残りを作る前に答えが出る。

| # | 測る事 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| M1 | 左か上の余白を変えたとき絵が跳ねて見えるか | 見えうる | 作りは変えない。3.6 の記録と、`element-keyframe-motion` への申し送り（見える前に決める）を強める。見えなければ申し送りを緩める |
| M2 | 窓の中央へ置く設定（`RelativeOffsetAdjustment`）が大きさの変更と同じフレームで効くか | 使わない | 効くなら後で足せる。直すのは `screen_insets` の後で左右・上下を大きい方に揃える所と、根のずらしの 2 か所 |
| M3 | 余白だけが隣のモニタに載ったとき `WM_DPICHANGED` がいつ来るか。設定で倍率を変えたとき、知らせの時点で `GetDpiForMonitor` が新しい値を返すか | 来ても来なくてもよい。古い値を返しうる | 前者は無し。後者は、2 つのモニタの違う間に設定が変わる場合だけ、`redrive_window_dpi_for_updated_monitors` での直しに頼るかを見直す |
| M4 | 大きさの変更 1 回の所要 | 1 フレームに収まる | 渡す側が変える回数。作りは変えない |
| M5 | 上限まで広げたときの GPU のメモリと負荷（`overflow-probe` で測る） | 1000×1500 の 200% で約 820 MiB（面積の上限が無いときの計算）。上限まで広げた実測は、待ちで 350 MiB・動きで 580 MiB の増え（`verification/README.md`） | `fit` の面積の上限 |
| M6 | 画面より大きい枠なしの窓が指定どおりの大きさになるか | なる | `WM_GETMINMAXINFO` で上限を広げる。できなければ `fit` に足す |
| M7 | 余白の透明な所のクリックとドロップが抜けるか | 抜ける | 座標の入口（`to_standing_point`） |
| M8 | 窓の根の Visual に置いたずらしが、下の全部を動かすか | 動かす | 根と子の間にまとめの Visual を 1 つ挟む |
| M9 | `WM_DPICHANGED` の値を採らない窓を、OS が引き伸ばさないか | 引き伸ばさない（Per-Monitor v2） | **骨組みが変わる**。下記 |

**骨組みを変えうるのは M9 だけである。** OS が絵を引き伸ばすなら、広げた窓は隣のモニタの倍率に引かれ、7.1・7.2 を満たせない。そのときは、左右・上下を同じ幅にして OS の答えを立つ矩形に近づけるか、立つ窓を残して絵を別の窓に描く案 d を比べ直す。M9 は最初のタスクで測る。開発者が検体の結果を見て進めてよいと判断するまで、残りのタスクに進まない（`two-tunnel.md` の決まり）。M8 が外れても、変わるのはずらしを置く場所だけである。

## Performance

- 余白 0: 部品の有無と表の空の確かめだけが増える。確保は 0。
- 余白あり: 描画面の面積が増える分だけ、メモリと全部を描く回の負荷が増える。値だけが変わるフレームは、今の範囲だけの描き直しのままである。
- 余白が変わる回は、描画面を作り直して全部を描く。左右の合計と上下の合計が同じなら、作り直さずに描き直す。
- 0 に戻しても、合成の途中で使う絵のメモリは縮まない（9.3）。

## 文書

- `doc/COMPAT_ARCHITECTURE.md` §8: 856 行の「まだ見せない」の行を今の扱いに書き改める（11.1）。止まった絵と箱の外の分・クリックと座標・外では名前を答えないこと・`reduce` の範囲・書き出しに含めないこと・上限の 6 つを、出典の仕様名つきで足す（11.2）。ほかのアプリから見える窓の大きさと、別の areka が余白を含む端に座ることを書く（11.3）。
- `doc/keyframe-grammar.md` の 3 章・5 章: 上限と、見せる範囲の外は描かないことを照らし、食い違えば同じ変更の中で直す（11.4）。
- `element-keyframe-motion` への申し送りは、完了のときに M1 の結果と一緒に brief へ書く。

## 討議で決めたこと

2026-12-23、開発者が全議題を推奨案で承認した。

1. **M9 を待つ順**。タスク分解まで進める。実装の最初のタスクを検体での実測だけにし、開発者が結果を見て進めてよいと言うまで、残りのタスクに進まない。
2. **4 辺を別々に窓へ当てる**（決め 5）。M2 の結果が良ければ、左右・上下を揃える形を後で足せる。
3. **上限を越えたときの記録**（2.7）。対象ごとに 16 種類の値まで記録し、17 種類目で「以後は記録しない」と 1 度だけ `warn!` を出して止める。スコープは、番号の入った窓の名前（`Ghost-Char-Window-<スコープ>`）で示す。
4. **見えていない間の倍率の変化**（2.8・2.9）。余白は次の表示で当て直す。それまでの照会には前の値を答える。
5. **はみ出した箱の上で放したとき**（5.7）。窓の中で放したとみなす。
