# Design Document: menu-thumbnail-preview

## Overview

**Purpose**: 右クリックメニューの一覧でゴースト・シェル・バルーンの行を指している間、その行のサムネイルをメニューの横に出す。

**Users**: 利用者は、名前を覚えていなくても絵を見て選べる。作者は、SSP 向けに同梱したサムネイルをそのまま使える。

**Impact**: 今の一覧は `thumbnail.png` の有無だけを調べ、絵を読まない。この設計は、reactor のスレッドが「指している行」を主スレッドへ知らせる道と、主スレッドが wintf の窓に絵を出す仕組みを足す。メニューの並びと、項目を選んだ後の動作は変えない。

### Goals

- 指している行の絵を、メニューの段と重ならない位置に、透けたまま、動く絵は動かして出す。
- メニューを閉じさせず、入力先も前面の窓も変えない。
- 探し方・候補の選び方・透け方・コマの選び方・置き方・出し入れを、窓を出さない試験で固定する。

### Non-Goals

- Win32 のメニューでの表示、出すかを切り替える設定、動く GIF の再生、サムネイルの `.pna`。
- メニューの並び・行の絵・行の間隔の変更。
- 読んだ絵をメニューの表示をまたいで取っておくこと。同じメニューの中でも、指し直すたびに読む。

## Boundary Commitments

### This Spec Owns

- サムネイルのファイルを探す決まり（`areka-ghost` の `catalog.rs`）。本番で使われていない `Identity::has_thumbnail` は消す。
- 「指している行」の決め方と、それを主スレッドへ知らせる `areka-reactor` の口。
- サムネイルを読む・置く・動かす・消す処理（`crates/areka/src/menu/thumbnail.rs` と `thumbnail/`）。
- 絵 1 枚を上限と透け方の決まりどおりに読む `areka-emo-atlas` の公開の関数 1 つ。
- wintf の 2 つの足し: 初めからクリックを素通しする窓の印と、メモリの画素から `BitmapSourceResource` を作る関数。

### Out of Boundary

- メニューの項目の登記と並び（`popup-menu-redesign`）、シェルの `menu.*`（`popup-menu-shell-look`）。
- プロパティ `thumbnail` の値（`property-catalog-lists`）。
- シェルの絵を焼く処理の動作。`areka-emo-atlas` の `animated::load` は中を分けるだけで、結果と記録の文面は変えない。
- キャラクターとバルーンの窓のクリックの素通し（wintf の `clickthrough`）。
- 設定の項目 P09 の実装。

### Allowed Dependencies

- `crates/areka` → `areka-reactor`・`areka-ghost`・`areka-session`・`areka-emo-atlas`・`wintf`・`dola`。どれも今の `Cargo.toml` に在る。クレートの依存も外部の依存も足さない。
- `areka-reactor` は wintf とサムネイルを知らない。知らせるのは項目の番号と矩形だけにする。
- `areka-ghost` は絵の中身を読まない。返すのはファイルの並びだけにする。
- 触らない物: `crates/areka/src/main.rs`、`Cargo.toml`、`Cargo.lock`、`areka-ghost` の `lib.rs`、`areka-kanade` の `events_allowed.rs`。

### Revalidation Triggers

- `PointedRow` の欄か、`PendingOutcome::pointed` の意味が変わる。
- `thumbnail_files` の探す順が変わる。
- `load_picture` の上限か透け方の決まりが変わる。
- メニューの窓の作り方が変わる（段ごとに別の最上位の窓、という前提が崩れる）。
- wintf の窓の生成の順（拡張スタイルを当ててから `ShowWindow`）が変わる。

## Architecture

### Existing Architecture Analysis

| 今在る物 | 場所 | 使い方 |
|---|---|---|
| reactor のスレッドと主スレッドの橋（`Event`・受け口 `Slot`） | `areka-reactor/src/bridge.rs:40`・`foundation.rs:236` | `PartOpened` と同じ形で知らせを 1 種類足す。`Event` を送ると主スレッドの刻みが起きる |
| メニューの段の窓を数える `thread_popups` | `reactor_thread/menu.rs:512` | 段の矩形に使う。矩形は影を含む |
| 開いているメニュー `OpenMenu` と系の並び | `menu/reactor_show.rs:58`・`menu/mod.rs:366` | `poll_menu_outcome` の後に系を 1 つ足す |
| 裏の仕事 `WintfTaskPool` | `wintf/src/ecs/widget/bitmap_source/task_pool.rs` | 読む処理を裏のスレッドで行う。結果は `Input` 段で World に入り、送ると刻みが起きる |
| 絵を描く `draw_bitmap_sources` | 同 `systems.rs:77` | 乗算済み BGRA の絵を `Arrangement.size` の大きさに描く。資源を差し替えると描き直す |
| 前面を取らない窓 `ShowWithoutActivation`、常に手前の `StayOnTop` | `runtime/window_factory.rs:53`・`:65` | そのまま使う |
| 予約の起床 `TickWaker::wake_at` | `ecs/world/tick_waker.rs:53` | 次のコマの時刻を預ける。預かるのは全体で最も早い 1 つなので、刻みのたびに預け直す |
| 動く絵の上限と読み | `areka-emo-atlas` の `animated.rs:35`・`limits.rs:239` | 中を分けて、絵 1 枚を読む関数と共用する |
| 無作為の番号 `pick_index` | `areka-session/src/boot_resolve.rs:351` | そのまま使う。標準ライブラリだけで動く |

`ClickThroughRegistryHandle::register` は使わない。登録しても、素通しの指定が窓に付くのは後の非同期の判定で、付いたかを知る口も無い。窓が見えてから素通しになるまでの間、クリックを受けてしまう。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph ReactorThread
        Rows[menu rows events]
        Pointed[pointed state]
        Rows --> Pointed
    end
    subgraph MainThread
        Slot[PendingOutcome slot]
        Desk[thumbnail desk]
        Place[place rule]
        Film[film rule]
        Win[thumbnail window]
        Slot --> Desk
        Desk --> Place
        Desk --> Film
        Desk --> Win
    end
    subgraph TaskPool
        Job[load job]
        Search[catalog thumbnail files]
        Atlas[atlas load picture]
        Job --> Search
        Job --> Atlas
    end
    Pointed --> Slot
    Desk --> Job
    Job --> Desk
```

- **形**: reactor は「今どの行を指しているか」という状態だけを知らせ、主スレッドはそれに合わせて窓を出し入れする。知らせは最新の 1 つだけを受け口に置くので、行を素早く動いても途中の行の知らせは溜まらない。
- **並び**: `thumbnail::follow` は、`Input` 段で `poll_menu_outcome` の後に走る。窓は同じ刻みの `UISetup` で作られ、絵は同じ刻みの `Draw` 以降で描かれる。
- **steering との一致**: 描画は wintf、WinUI3 の扱いは `areka-reactor`、ファイルの決まりは `areka-ghost` に分ける今の形を保つ。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| メニュー | `areka-reactor`（windows-reactor・今の版） | 指している行の知らせ | `tool-bindings` の一覧に名前を足して束縛を作り直す |
| 窓と描画 | wintf（WUC・Direct2D） | サムネイルの窓 | 同上（`CreateBitmapFromMemory`） |
| 絵の読み | `areka-emo-atlas`（WIC・`image`） | 形式の見分け・コマ・上限・透け方 | 公開の関数を 1 つ足す |
| 時刻 | `dola::now`・`TimePoint` | コマの経過時間 | 変更なし |

外部の依存は足さない。

## File Structure Plan

### New Files

```
crates/
├── areka/src/menu/
│   ├── thumbnail.rs                 # 机（今の行・世代・出ている絵・警告の控え）と系 follow・届いた絵の受け取り
│   ├── thumbnail_tests.rs           # 出し入れの試験（窓なしの World）
│   └── thumbnail/
│       ├── place.rs                 # 置く位置と大きさ（純粋な関数）
│       ├── place_tests.rs
│       ├── film.rs                  # 経過時間から出すコマと次の時刻（純粋な関数）
│       ├── film_tests.rs
│       ├── load.rs                  # 裏の仕事: 探す・選ぶ・読む・画素を WIC の絵にする
│       ├── load_tests.rs
│       ├── window.rs                # 窓を作る・コマを差し替える・消す
│       └── window_tests.rs          # 束の中身の試験と、窓を出す gui_ の試験（#[ignore]）
├── areka-reactor/src/reactor_thread/
│   ├── pointed.rs                   # 指している行の決め方（純粋）と、行の矩形の計算
│   ├── pointed_tests.rs
│   ├── routed_handler.rs            # 処理済みのイベントでも呼ばれるカーソルの受け手の登録
│   └── routed_handler_tests.rs
├── areka-emo-atlas/src/
│   ├── picture.rs                   # 絵 1 枚を読む公開の関数
│   └── picture_tests.rs
└── areka-ghost/src/
    └── catalog_thumbnail_tests.rs   # 探し方の試験（catalog_tests.rs は 817 行なので分ける）
```

### Modified Files

C52 の行に在る物:

- `crates/areka/src/menu/mod.rs` — `ItemBody` に枝 `Choice` を足す。`mod thumbnail` を宣言し、`register_menu_poll` で `thumbnail::follow` を登記する。
- `crates/areka/src/menu/plan.rs` — `MenuPlan` に、項目の番号からサムネイルを探すフォルダの並びを引く表を足す。
- `crates/areka/src/menu/reactor_show.rs` — `OpenMenu` に通し番号を足し、`OutcomeSource` と `FakeFoundation` に指している行を返す口を足す。
- `crates/areka/src/menu/ghost_frame.rs`・`call_ghost_frame.rs`・`shell_frame.rs`・`balloon_frame.rs` — 行の `body` を `Choice` にし、探すフォルダを渡す。`skin_frame` は `Identity` と一緒にフォルダのパスを受ける。同じ名前の `_tests.rs` も直す。
- `ItemBody` の枝を全部並べている試験 — `menu/{info_frame,mod_wiring,roots_frame,seat_pair}_tests.rs` と `session_tests/shell_balloon_switch_session_tests.rs`。最後の 1 つは `Choice` の動作も受けるようにする。
- `FakeFoundation` の欄を全部書いている試験 — `reactor/icon_actions_tests.rs`・`settings/{flow,settings}_tests.rs` ほか。足す欄を書く。
- `crates/areka-reactor/src/api.rs` — `ScreenRect`・`PointedRow` を足す。
- `crates/areka-reactor/src/reactor_thread/mod.rs`・`menu.rs` — 行のイベントの登録と、知らせの送り口。
- `crates/areka-ghost/src/catalog.rs` — 探す関数を足し、`has_thumbnail` と `THUMBNAIL_FILE` を消す。`catalog_test_support.rs` と `catalog_tests.rs` から、この値を見る所を除く。

C52 の行に無い物（ほかの 5 本の spec の文書を検索し、どれも挙げていないことを確かめた）:

- `crates/areka-reactor/src/bridge.rs`・`foundation.rs`・`ledger.rs`・`lib.rs` — 知らせの種類・受け口・帳簿の枝・型の公開。
- `crates/areka-reactor/src/bindings.rs`・`crates/tool-bindings/src/areka-reactor.txt` — 束縛（生成物と一覧）。
- `crates/areka-emo-atlas/src/animated.rs`・`limits.rs`・`normalize.rs`・`decode.rs`・`decode/image_arm.rs`・`lib.rs` — 読みの中を分けることと、公開の関数。
- `crates/wintf/src/ecs/window/components.rs`・`ecs/mod.rs`・`runtime/window_factory.rs` — 素通しの窓の印。
- `crates/wintf/src/ecs/widget/bitmap_source/resource.rs`・`crates/wintf/src/bindings.rs`・`crates/tool-bindings/src/wintf.txt` — 画素から絵の資源を作る関数と束縛。
- `crates/areka/src/bindings.rs`・`crates/tool-bindings/src/areka.txt` — 窓の拡張スタイルの定数（生成物と一覧）。
- `crates/areka/src/tick_gate_config_producers_tests.rs` — 起床の時刻を預けるファイルの表に 1 行。
- `crates/areka-session/src/boot_resolve.rs`・`crates/wintf/src/ecs/widget/bitmap_source/wic_core.rs` — コメントだけ。
- `book/src/usage-menu.md`・`authors.md`・`install.md`・`trouble.md`・`doc/settings-map.md` — 文書。

## System Flows

### 指してから出るまで

```mermaid
sequenceDiagram
    participant Row as Menu row
    participant Slot as Slot
    participant Desk as Thumbnail desk
    participant Pool as Task pool
    participant Win as wintf window
    Row->>Slot: PartPointed with row and stages
    Desk->>Slot: read latest
    Desk->>Win: despawn old window
    Desk->>Pool: load job with new generation if idle
    Pool->>Pool: search pick decode
    Pool->>Desk: arrive with generation
    alt generation is current
        Desk->>Desk: place
        Desk->>Win: spawn window with first frame
    else stale
        Desk->>Desk: drop pictures
        Desk->>Pool: load job for current row
    end
```

- 世代は、指している行が変わるたび・メニューが閉じるたびに 1 つ進む数である。仕事は、探す前・絵を読む前・画素を絵の資源にする前に今の世代と比べ、違えばそこで終わる。届いたときにもう一度比べる。
- 読む仕事は同時に 1 つだけ走らせる。走っている間に行が変わったら、窓を消して世代を進めるだけにし、仕事の終わりが届いたときに、その時点で指している行の仕事を始める。待ち行列は持たない。
- 届いた絵を受け取る処理と `follow` は、どちらが先に走っても同じ結果になる。受け取りが先なら、`follow` が同じ刻みで窓の実体を消すので、`UISetup` は窓を作らない。`follow` が先なら、世代が進んでいるので受け取りが絵を捨てる。どちらでも、前の行の絵は 1 フレームも出ない。

### 指している行の決め方

```mermaid
stateDiagram-v2
    [*] --> None
    None --> A: enter move or key on A
    A --> B: enter move or key on B
    A --> None: leave or blur A
    B --> B: leave or blur A
    B --> None: leave or blur B
```

カーソルが来た・キーで選ばれたは、その行を今の行にする。離れた・選択が去ったは、その行が今の行のときだけ「無し」にする。行 A から B へ移るときに、A の「離れた」と B の「来た」のどちらが先に来ても、結果は B になる。

今の行と一緒に、それを決めた物（カーソルかキー）を持つ。行が同じでも、決めた物は後から来た方に置き換える。

| 合図 | 数える条件 | すること |
|---|---|---|
| `PointerEntered`・`PointerMoved` | カーソルの位置が、最後に数えたキーの時と違う | 今の行にする。決めた物はカーソル |
| `GotFocus` | 行の `FocusState` が `Keyboard` | 今の行にする。決めた物はキー。その時のカーソルの位置を覚える |
| `PointerExited` | `PointerEntered` と同じ | 今の行なら「無し」にする |
| `LostFocus` | いつも | 今の行なら「無し」にする |
| カーソルがメニューの外に在る（`PointerOutside`） | 今の行をカーソルが決めている | 「無し」にする |
| `EffectiveViewportChanged` | 今の行の物 | 行は変えず、矩形を読み直して同じ行をもう一度知らせる |

- **`FocusState` を見る理由**: WinUI3 は、カーソルを見出しに止めて子の段が開いたときと、タイマーで段が閉じたときにも、選択の印を動かして `GotFocus` を出す。カーソルが乗っただけでは出さない。キーを続けて速く押すと、通り過ぎた行の `GotFocus` が、選択が次の行へ移った後に届き、`FocusState` は `Unfocused` になる。その行は数えない。選択が止まった行は、届いた時にも選択を持っているので必ず数える。
- **カーソルの位置を比べる理由**: キーで一覧がスクロールすると、止まっているカーソルの下へ来た行に `PointerEntered` が来る。手がカーソルを動かすまで、キーで選んだ行を保つ。位置を読めないときは数える。
- **`PointerMoved` も数える理由**: `PointerEntered` は行の外から入ったときにしか来ない。キーの後に同じ行の中で手を動かしたときと、外へ出たことにした後で同じ行へ戻ったときは、`PointerMoved` で決まる。
- **外に在るかを見に行く理由**: カーソルが 1 回でメニューの外へ飛び出すと、WinUI3 が `PointerExited` を出さないことがある。今の行をカーソルが決めている間だけ、100 ms ごとに `GetCursorPos` を読み、開いている段のどれにも入っていなければ「無し」にする。キーが決めた行では、カーソルが外に在っても絵を出し続けるので見ない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2 | カーソルとキーボードで出す | PointedRows, ThumbnailDesk | `PartPointed` | 指してから出るまで |
| 1.3 | 指し続ける間は出す | ThumbnailDesk | `step` | 同上 |
| 1.4, 1.5, 1.6 | 別の行・対象外・離れたときに替える・消す | PointedRows, ThumbnailDesk | `PointedState`, `step` | 指している行の決め方 |
| 1.7 | 選べない項目では出さない | ThumbnailTargets | `MenuPlan::thumbnail_dirs` | — |
| 1.8 | 後から指した方だけ | PointedRows | `PointedState` | 指している行の決め方 |
| 1.9 | 印の付いた項目でも出す | ThumbnailTargets | `ItemBody::Choice` | — |
| 1.10 | 開き方によらず同じ | ThumbnailTargets, ThumbnailDesk | 開いた後の道は 1 本 | — |
| 1.11 | 同時に読むのは 1 枚だけ | ThumbnailDesk, LoadJob | `start_if_idle` | 指してから出るまで |
| 2.1, 2.4, 2.6 | 1 つのフォルダの探し方 | ThumbnailSearch | `thumbnail_files` | — |
| 2.2, 2.3 | ゴースト・シェル・バルーンの探す所 | ThumbnailSearch, ThumbnailTargets | `ghost_thumbnail_dirs` | — |
| 2.5 | 形式を中身で見分ける | PictureLoader | `load_picture` | — |
| 2.7 | 開き直すと新しい絵 | LoadJob | 絵を取っておかない | — |
| 2.8 | 無作為に 1 枚 | LoadJob | `pick_index` | 指してから出るまで |
| 3.1, 3.2, 3.3, 3.4 | 透け方 | PictureLoader | `load_picture` | — |
| 3.5, 3.6 | `.pna` と `descript.txt` を使わない | PictureLoader, LoadJob | 引数に持たない | — |
| 3.7 | 絵だけを出す | ThumbnailWindow | 窓の束 | — |
| 4.1, 4.2, 4.3, 4.4, 4.5 | コマの進め方 | FilmRule, ThumbnailDesk | `frame_at` | — |
| 4.6 | 合計 0 は 1 枚目だけ | FilmRule, ThumbnailDesk | `Film::new` | — |
| 4.7 | 上限を超えたら 1 枚目だけ | PictureLoader | `Shrunk` | — |
| 4.8 | 動く GIF は 1 枚目 | PictureLoader | `load_picture` | — |
| 5.1, 5.2, 5.3, 5.5, 5.6, 5.7, 5.8 | 置く位置 | PlaceRule | `place` | — |
| 5.4, 5.9 | 大きさ | PlaceRule | `place` の `dpi` | — |
| 5.10 | 手前に出す | ThumbnailWindow | `StayOnTop` | — |
| 6.1 | メニューを閉じず前面を変えない | ThumbnailWindow | `ShowWithoutActivation` | — |
| 6.2 | クリックの素通し | AlwaysClickThrough, ThumbnailWindow | 窓の生成 | — |
| 6.3 | タスクバーと Alt+Tab に出さない | ThumbnailWindow | `WS_EX_TOOLWINDOW` | — |
| 6.4, 6.5 | 読む間に止めない | LoadJob | `WintfTaskPool` | 指してから出るまで |
| 6.6 | 遅れて届いた絵を出さない | ThumbnailDesk | 世代 | 指してから出るまで |
| 6.7 | 閉じたら消して捨てる | ThumbnailDesk | `follow` | — |
| 6.8 | 選んだ後の動作を変えない | ThumbnailTargets | `ItemBody::Choice` の `action` | — |
| 6.9 | Win32 のメニューは今のまま | ThumbnailDesk | `OpenMenu` が在るときだけ働く | — |
| 7.1, 7.2, 7.3 | 読めないとき | PictureLoader, ThumbnailDesk | `Shrunk`, `DecodeError` | — |
| 7.4 | 窓を出せないとき | ThumbnailDesk, AlwaysClickThrough | `WindowCreationFailed` | — |
| 7.5 | 同じ警告は 1 回 | ThumbnailDesk | `warned` | — |
| 7.6, 7.7 | 代わりを出さない・ほかへ響かせない | LoadJob, ThumbnailDesk | 仕事ごとに独立 | — |
| 8.1 | 窓を出さない試験 | 純粋な関数の全部 | Testing Strategy | — |
| 8.2, 8.3 | 実機の記録 | Testing Strategy | 実機の確かめ | — |
| 8.4, 8.5, 8.6 | 文書 | Documents | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| ThumbnailSearch | `areka-ghost` | サムネイルのファイルを探す | 2.1–2.4, 2.6 | なし | Service |
| ThumbnailTargets | `areka` メニュー | 項目と探すフォルダを結ぶ | 1.7, 1.9, 1.10, 2.2, 2.3, 6.8 | ThumbnailSearch (P0) | State |
| PointedRows | `areka-reactor` | 指している行を決めて知らせる | 1.1–1.6, 1.8 | WinUI3 (P0) | Event |
| PictureLoader | `areka-emo-atlas` | 絵 1 枚を読む | 2.5, 3.1–3.6, 4.7, 4.8, 7.1–7.3 | WIC・`image` (P0) | Service |
| AlwaysClickThrough | wintf | 初めから素通しの窓を作る | 6.2, 7.4 | `win_style` (P0) | State |
| LoadJob | `areka` メニュー | 裏で探し、選び、読む | 1.11, 2.7, 2.8, 3.5, 3.6, 6.4, 6.5, 7.6, 7.7 | ThumbnailSearch, PictureLoader (P0) | Batch |
| PlaceRule | `areka` メニュー | 位置と大きさを決める | 5.1–5.9 | なし | Service |
| FilmRule | `areka` メニュー | 出すコマを決める | 4.1–4.6 | なし | Service |
| ThumbnailWindow | `areka` メニュー | 窓を作る・替える・消す | 3.7, 5.10, 6.1–6.3 | wintf (P0) | State |
| ThumbnailDesk | `areka` メニュー | 全部をつなぐ系と状態 | 1.1–1.6, 1.11, 4.1–4.6, 6.6, 6.7, 6.9, 7.1–7.5, 7.7 | 上の全部 (P0) | State |
| Documents | 文書 | マニュアルと設定の地図 | 8.4–8.6 | なし | — |

### areka-ghost

#### ThumbnailSearch

```rust
/// フォルダの並びを順に見て、最初に候補の在ったフォルダのサムネイルのファイルを、名前の順で返す。
pub fn thumbnail_files(dirs: &[PathBuf]) -> Vec<PathBuf>;
/// ゴーストのサムネイルを探すフォルダ（最上位、`ghost/master/` の順）。
pub fn ghost_thumbnail_dirs(top: &Path) -> Vec<PathBuf>;
```

- 1 つのフォルダでは、直下のファイルの名前を 1 回だけ読み、ASCII の大小を区別せずに比べる。拡張子を `png`・`pnr`・`jpg`・`jpeg`・`webp`・`apng`・`bmp`・`gif` の順に見て、`thumbnail` の後ろが空か数字だけの名前が最初に見つかった拡張子の、合う名前の全部を候補にする。
- フォルダが無いときは空を返し、記録しない。それ以外の理由でフォルダを読めないときは `warn!`（フォルダと理由）を残し、そのフォルダは候補なしとして次へ進む。
- `Identity::has_thumbnail` を消す。一覧を作るときには探さず、有無を知りたい所は `thumbnail_files` を呼ぶ。
- `catalog` は公開のモジュールなので、`lib.rs` は変えない。

### crates/areka のメニュー

#### ThumbnailTargets

- `ItemBody` に `Choice { action: MenuAction, thumbnail_dirs: Vec<PathBuf> }` を足す。4 つの一覧の行だけがこの枝を使う。`MenuItem` に欄を足さないのは、`MenuItem` を組む所が 70 を超え、そのほとんどがサムネイルに関わらないからである。
- `plan.rs` の `convert` は、`Choice` を `Action` と同じに番号と動作へ直す。`enabled` が真のときだけ、番号とフォルダの並びを `MenuPlan::thumbnail_dirs: HashMap<u32, Vec<PathBuf>>` に入れる。`PlanEntry` と `describe` は変えない。
- ゴーストの 2 つの一覧は `ghost_thumbnail_dirs(&entry.dir)`、シェルとバルーンは `vec![entry.dir]` を渡す。

#### PlaceRule

```rust
pub(super) struct Screen { pub work: RectI, pub dpi: u32 }
/// 置く矩形（物理 px）。置けないときは `None`。
pub(super) fn place(row: ScreenRect, stages: &[ScreenRect], screen: &Screen, image: (u32, u32)) -> Option<RectI>;
```

1. 行の中心を含む段を「自分の段」とする。無ければ `None`。
2. 大きさは `image × dpi ÷ 96` を四捨五入し、1 px を下限にする。高さが作業領域を超えるなら、縦横の比を保って作業領域の高さまで縮める。
3. 上端は行の上端とし、下にはみ出す分だけ上げ、作業領域の上端より上へは出さない。
4. 絵の上下の範囲と重なる、ほかの段だけを障害とする。
   - 右の空き: 自分の段の右端から、作業領域の右端か、右端が自分の段の右端より右に在る障害の左端のうち、最も左まで。負なら 0。
   - 左の空き: 作業領域の左端から、自分の段と障害の左端のうち最も左まで。負なら 0。
   - どちらの空きも、作業領域の中だけで測る。自分の段がタスクバーの上などへはみ出していても、絵は作業領域の中に置く。
5. 右の空きに幅が入れば、右の空きの左端に付けて置く。入らず、左の空きに入れば、左の空きの右端に付けて置く。
6. どちらにも入らなければ、広い側（同じなら右）の幅まで縦横の比を保って縮め、上端を 3 で決め直して置く。広い側の幅が 0 なら `None`。

縮めた後の上下の範囲は、縮める前の範囲の中に収まる。4 で見なかった段と新しく重なることは無い。計算の幅はすべて `i64` で持つ。ゴーストの表示倍率は引数に無い。

`Screen` は、行の中心を含む wintf の `Monitor`（`window/monitor.rs:68`）の `work_area` と `dpi` から作る。

#### FilmRule

```rust
pub(super) struct Film { /* 各コマの終わりの時刻の積み上げ・周の数 */ }
impl Film {
    /// コマが 1 枚か、待ち時間の合計が 0 なら `None`。
    pub(super) fn new(delays_ms: &[u32], loop_count: LoopCount) -> Option<Film>;
    /// 経過時間で出すコマと、次に替わるまでの、始まりからの時間（止まった後は `None`）。
    pub(super) fn frame_at(&self, elapsed: Duration) -> (usize, Option<Duration>);
}
```

- 経過時間を 1 周の合計で割った余りが、積み上げの値より小さい最初のコマを出す。決まった回数を終えたら、最後のコマと `None` を返す。
- 待ち時間 0 のコマは、合計が 0 でない限り飛ばす。シェルの動く絵（`areka-emo-compose/src/film.rs`）と同じ扱いである。1 枚目の待ち時間が 0 なら、2 枚目以降の最初に待ち時間の在るコマから見える。
- `film.rs` の処理は surface の表に結び付いていて、絵 1 枚には使えない。式だけを同じにする。

#### LoadJob

```rust
pub(super) struct Loaded { pub size: (u32, u32), pub frames: Vec<BitmapSourceResource>, pub delays_ms: Vec<u32>, pub loop_count: LoopCount }
pub(super) struct Report { pub path: Option<PathBuf>, pub warnings: Vec<String>, pub loaded: Option<Loaded> }
/// 候補から 1 つを `pick` で選ぶ。候補が無ければ `None`。
pub(super) fn choose(files: Vec<PathBuf>, pick: impl Fn(usize) -> usize) -> Option<PathBuf>;
pub(super) fn start(world: &World, dirs: Vec<PathBuf>, generation: u64, latest: Arc<AtomicU64>) -> bool;
```

- `start` は `WintfTaskPool::spawn` に仕事を渡す。仕事は、世代が今のままかを見てから、`thumbnail_files` → `choose`（本番は `areka_session::boot_resolve::pick_index`）→ `load_picture` → コマごとの `BitmapSourceResource` の順に進み、`thumbnail::arrive(world, generation, report)` を呼ぶ命令を送る。
- 仕事は、どの終わり方でも `arrive` を呼ぶ命令を必ず 1 つ送る。途中で異常終了（panic）しても送れるように、送る処理を drop で動く番人の値に持たせ、理由を警告に入れる。送らないと、机が「読んでいる途中」のままになり、次の絵を読めなくなる。
- WIC の読み手 `WicDecoderArm` は、仕事の中で作る。wintf の `WicCore` がプロセスの終わりまで MTA を保つので、裏のスレッドで COM を初期化し直さない。`WicCore` か `WintfTaskPool` が World に無いときは `warn!` を残し、仕事を始めずに `false` を返す。
- 選んだファイルを読めなくても、ほかの候補を試さない。候補が無いときは、警告の無い空の `Report` を返す。
- 拡張子が `.pnr`（大小を区別しない）かどうかだけを `load_picture` に渡す。

#### ThumbnailWindow

窓の実体と、絵を持つ子の実体を 1 つずつ作る。大きさと位置はどちらも物理 px で持ち、`BoxStyle`（DIP）は付けない。キャラクターの窓と同じ持ち方で、拡大率の端数による 1 px のずれが起きない。

- **窓**: `Window`（題は空）、`WindowStyle`（`WS_POPUP`、`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`）、`WindowPos`（位置と大きさ）、`StayOnTop`、`ShowWithoutActivation`、`AlwaysClickThrough`、`HitTest::none()`、`DpiSuggestedRectPolicy::ExternalAuthority`。
- **子**: `Arrangement`（ずらし 0・倍率 1・大きさ＝物理 px）、`Visual`、`BitmapSourceGraphics`、`BitmapSourceResource`（出すコマ）、`HitTest::none()`、`ChildOf(窓)`。`BitmapSource` の部品は付けない。付けると、パスから 1 枚だけを読む別の仕事が走る。
- **コマの差し替え**: 子の `BitmapSourceResource` を、次のコマの `source()` を複製した物に替える。画素は写さない。
- **消す**: 窓の実体を despawn する。子も一緒に消え、OS の窓は同じ刻みの `FrameFinalize` で壊れる。タスクバー用の窓が在り続けるので、窓が 0 枚になって areka が終わることは無い。
- 絵ごとに窓を作り直し、隠して使い回さない。使い回すと、大きさの変更・画面をまたぐ移動・前の絵の残りを扱う状態が要る。

#### ThumbnailDesk

```rust
struct PointKey { menu: u64, item: u32 }
enum Step { Keep, Clear, Load }
/// 前の行と今の行から、次にすることを決める。`target` は今の行に探すフォルダが在るか。
fn step(before: Option<PointKey>, now: Option<PointKey>, target: bool) -> Step;
```

World の資源 `ThumbnailDesk` が、今の行の鍵と `PointedRow`、世代（`Arc<AtomicU64>`）、出ている絵（窓と子の実体・`Loaded`・`Film`・出し始めの `TimePoint`・今のコマ）、読む仕事が走っているかの印 `loading`、警告の控え（メニューの通し番号と `HashSet<(Option<PathBuf>, String)>`）を持つ。ファイルを選ぶ前に異常終了した仕事の警告には、ファイルの場所が無い。鍵にメニューの通し番号を含めるのは、項目の番号がメニューごとに同じ数から始まるためである。

**`follow`（毎刻み）**:

1. 開いているメニューから、通し番号・指している行・探すフォルダを読む。`OpenMenu` が無ければ（閉じた・Win32 のメニュー）行は無しとする。行が同じで矩形だけ違えば、`place` を引き直す。置く矩形が今と同じなら何もしない。位置だけが違えば窓を動かす。大きさも違えば、読み終えた絵から窓を作り直し、ファイルは読み直さない。どの段にも入らない矩形（一覧がスクロールして見えなくなった行）なら、窓を消して警告にせず、読み終えた絵は残す。窓がまだ無く、絵が在れば作る。
2. `step` が `Clear` か `Load` なら、窓を消し、絵を捨て、世代を進める。`Load` なら `start_if_idle` を呼ぶ。これは `loading` が偽のときだけ、今の行のフォルダと世代で `load::start` を呼び、仕事を始められたときだけ `loading` を真にする。
3. メニューの通し番号が替わったら、警告の控えを空にする。
4. 出ている窓に `WindowCreationFailed` が付いていたら、`warn!` を残して窓を消し、絵を捨てる。これは 1 より先に行う。同じ刻みに行が替わっても、警告を失わないためである。
5. 動く絵が出ていれば、`dola::now()` との差で `frame_at` を引き、コマが替わっていれば差し替え、次の時刻を `TickWaker::wake_at` に預ける。時間は、絵が初めて窓に出た時から数え、同じ絵の窓を作り直しても、行が隠れて窓が無い間も数え続ける。作り直した窓には、その時の経過時間のコマを出す。

**`arrive`（裏の仕事の結果）**:

0. `loading` を偽にする。
1. 警告を、控えに無い物だけ `warn!` で残す。行が替わった後に届いた警告も残す。その後で `follow` を 1 回呼ぶ。命令が同じ刻みの `follow` より先に届いても、今の行と今の矩形で決めるためである。前の行の絵の窓は一度も作らない。警告を先に残すのは、`follow` が、メニューの替わったときに控えを空にするためである。
2. 世代が今と違えば、絵を捨て、今の行に探すフォルダが在れば `start_if_idle` を呼んで終わる。`follow` に任せないのは、次の刻みがいつ来るか決まっていないためである。1 の `follow` が仕事を始めていれば、`start_if_idle` は何もしない。
3. `Film::new` が `None` でコマが 2 枚以上なら、待ち時間の合計が 0 という警告を残し、1 枚目だけにする。
4. `Monitor` を引いて `place` を呼び、`Some` なら窓を作る。画面が見つからないときは、1 と同じ控えを通して `warn!` を残す。自分の段が無いとき（スクロールで見えなくなった行）と、置ける幅が無いときは要件どおりの動作なので、`debug!` に留める。

### areka-reactor

#### PointedRows

```rust
// api.rs
pub struct ScreenRect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
/// 指している項目と、知らせた時点で開いている段（影を含む窓の矩形）。どれも画面の物理 px。
pub struct PointedRow { pub id: ItemId, pub row: ScreenRect, pub stages: Vec<ScreenRect> }
// bridge.rs
Event::PartPointed { ticket: Ticket, pointed: Option<PointedRow> }
// foundation.rs
impl PendingOutcome { pub fn pointed(&self) -> Option<PointedRow>; }
// reactor_thread/pointed.rs
enum Setter { Pointer, Key }
struct PointedState { current: Option<(u32, Setter)>, key_cursor: Option<(i32, i32)> }
/// `changed` は今の行が変わったか、`tell` は知らせるか、`record` は記録に残すか。
struct Applied { changed: bool, tell: bool, record: bool }
impl PointedState { fn apply(&mut self, signal: Signal, row: u32, cursor: Option<(i32, i32)>) -> Applied; }
```

- `append_entries` は、項目と見出しの行の全部に通し番号を振り、`PointerEntered`・`PointerMoved`・`PointerExited`・`GotFocus`・`LostFocus`・`EffectiveViewportChanged` を登録する。登録した物は `Registrations` にまとめて `Shown` に入れ、メニューと一緒に取り消す。登録に失敗したら `warn!` を残し、メニューはそのまま出す。
- カーソルの 3 つは、処理済みでも呼ばれる `AddHandler`（`handledEventsToo` = true）で登録する。見出しの行が `PointerEntered` を処理済みにするためである。`AddHandler` は、受け手を `IReference<PointerEventHandler>` の箱で受け取る。windows-core が総称の型から作る IID は WinUI3 の物と違うので、正しい IID の箱を `routed_handler.rs` に置く。取り消しは、同じ箱を `RemoveHandler` に渡す。
- 外に在るかを見る時計は、土台の窓の `SetTimer`（100 ms）で動かし、`Shown` が持つ。今の行が無くなる・キーが決めた行になる・メニューが閉じる・次のメニューに替わるときに止める。
- 記録は `menu_pointed_signal` に残す。並びは `row`・`item`・`signal`・`changed`・`focus_state`（`GotFocus` のときだけ）・`current`・`by_key`・`cursor` とする。数えなかった `GotFocus` も残す。`PointerMoved` は今の行か決めた物が変わったときだけ、`EffectiveViewportChanged` は今の行の物だけ残す。
- `PointedState` は、メニューを組み立てるたびに新しく作り、`Shown` と一緒に捨てる。行の通し番号はメニューごとに 0 から始まるので、前のメニューの値を残すと最初の知らせが消えるためである。
- 今の行が変わったときと、今の行の矩形か段の矩形が変わったときだけ知らせる。見出しを指したときは `None` を知らせる。選べない項目は WinUI3 がこれらのイベントを出さないので、前の行の「離れた」で `None` になる。
- 行の矩形は、`TransformToVisual(null)` で得た左上と `ActualWidth`・`ActualHeight` に `XamlRoot.RasterizationScale` を掛け、土台の窓の `ClientToScreen` を足して作る。段の矩形は `thread_popups` の戻りを使う。どちらも、知らせるたびに 1 回読む。読めなければ `warn!` を残して `None` を知らせる。
- `pump` は `PartOpened` と同じ道で受け口の `pointed` を上書きする。メニューが閉じて受け口が無くなった後の知らせは捨てられる。
- `ledger.rs` の `on_event` は、この知らせを `PartOpened` と同じに素通しする。
- `tool-bindings/src/areka-reactor.txt` に足す名前: `IUIElement::{add_GotFocus, add_LostFocus, get_FocusState, AddHandler, RemoveHandler, TransformToVisual}`、`UIElement::{get_PointerEnteredEvent, get_PointerExitedEvent, get_PointerMovedEvent}`、`PointerEventHandler`、`FocusState`、`GetCursorPos`、`IFrameworkElement::{get_ActualWidth, get_ActualHeight, add_EffectiveViewportChanged}`（`IUIElement::ActualSize` は `windows_numerics` の型を返し、依存を足さないと使えない）、`IGeneralTransform::TransformPoint`、`IXamlRoot::get_RasterizationScale`、`ClientToScreen`。

### areka-emo-atlas

#### PictureLoader

```rust
pub struct Picture { pub frames: Vec<PictureFrame>, pub loop_count: LoopCount, pub shrunk: Vec<Shrunk> }
pub struct PictureFrame { pub image: NormalizedImage, pub delay_ms: u32 }
/// 動く絵を 1 枚へ縮めた理由。`Display` で記録に出す文になる。
pub enum Shrunk { OverLimit(Exceeded), Unreadable(DecodeError), FirstFrameUnreadable(DecodeError) }
pub fn load_picture(decoder: &impl ElementDecoder, path: &Path, limits: AnimationLimits, key_top_left: bool) -> Result<Picture, DecodeError>;
```

- `animated::load` を、読んで縮めた理由を値で返す部分と、その理由を今の文面で記録する部分に分ける。`load_picture` は前の部分だけを使う。上限の判定（`judge`）・コマの検査・縮める 3 段は 1 か所のままになる。`Exceeded` は公開にする。
- 上限は `AnimationLimits::current()` を呼び手が渡す。合計の画素は、この絵 1 枚だけで数える。`judge` に渡す `PackConfig` は、シェルの絵と同じ `PackConfig::default()` にする。頁の一辺の上限も、シェルの絵と同じになる。
- 透け方は `AlphaRule` で表す。`key_top_left` が偽なら、透明度を持つ絵はそのまま、持たない絵は不透明にする（今の `Full` と同じ）。真なら、透明度を残し、1 枚目の左上の 4 つの値と同じ画素を全部のコマで透明にする。
- `key_top_left` が真のときは、色に透明度を掛けない読み（`decode_unmultiplied` など）で比べ、抜いてから掛ける。掛けた後の値で比べると、半透明の別の色が同じ値になり、誤って抜けることがある。掛ける式は `image_arm.rs` の今の関数を crate の中で共用する。
- 動く GIF は `probe_animation` が動く絵と答えないので、今の 1 枚読みで 1 枚目だけになる。

### wintf

#### AlwaysClickThrough

- 窓の実体に付ける印の部品。`EcsWindowFactory::create_window` は、この印の在る窓に、`ShowWindow` の前で `apply_layered_companion` と `apply_click_through(hwnd, true)` を当てる。見える前に素通しになるので、間が空かない。
- 当てるのに失敗したら、作った窓を捨てて `mark_creation_failed` を呼ぶ。素通しでない窓を出さない。
- 印を後から付け外しする動作は持たない。

#### BitmapSourceResource::from_pbgra

```rust
pub fn from_pbgra(wic: &WicCore, width: u32, height: u32, stride: u32, pixels: &[u8]) -> windows_core::Result<Self>;
```

- `IWICImagingFactory::CreateBitmapFromMemory` を呼ぶ。今の束縛では使えない穴埋めの欄なので、`tool-bindings/src/wintf.txt` に名前を足して作り直す。
- `unsafe` の `// SAFETY:` に書く条件: `pixels.len() >= stride * height` を呼ぶ前に確かめ、満たさなければ `Err` を返すこと。WIC は呼び出しの間だけ画素を読み、写しを持つこと。

### 文書

- `book/src/usage-menu.md`: 一覧の項目を指すとサムネイルが出ること、出る一覧、出ない場合（Windows App Runtime が無い・絵が無い・選べない項目）。
- `book/src/authors.md`: 節「サムネイルの絵」。名前・番号付きの名前・場所・探す順・透け方・動く絵。ukadoc に載る名前は `thumbnail.png`・`.jpg`・`.pnr` で、ほかの名前と形式は SSP で出ない場合があること。
- `doc/settings-map.md`: P09 の行（266 行目）に、働きが在り、切り替える項目がまだ無いことを書く。未完了の spec の行（638 行目）から P09 を外し、件数を直す。

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| フォルダが無い・候補が無い | 出さない | 残さない（要件 2.6） |
| フォルダを読めない | 候補なしとして進む | `warn!`（フォルダ・理由） |
| 絵を読めない・画素から絵の資源を作れない | 出さない。ほかの候補を試さない | `warn!`（ファイル・理由）を 1 回のメニューで 1 回 |
| 途中のコマを読めない・上限を超える・待ち時間の合計が 0 | 1 枚目だけを出す | 同上（上限は、どれを超えたか） |
| `WicCore`・`WintfTaskPool`・画面が無い | 出さない | `warn!`（理由） |
| 自分の段が無い（一覧のスクロールで行が見えない） | 出さない。見えたら出す | `debug!` |
| 外に在るかを見る時計を始められない | 飛び出したときに絵が残る。ほかは使える | `areka-reactor` の `warn!` |
| 読む仕事が異常終了した | 出さない。次の行は読める | `warn!`（理由） |
| 窓を作れない・素通しにできない | 出さない | wintf の `error!` と、`follow` の `warn!` |
| 行の矩形を読めない・イベントを登録できない | 出さない。メニューは使える | `areka-reactor` の `warn!` |
| 描画の失敗・装置の失い | wintf の今の道で記録し、作り直す | 今のまま |

### Monitoring

`event` の語を `menu_thumbnail_` で始めてそろえる。出したとき（ファイル・大きさ・矩形・コマの数・指してからの時間）、消したとき、遅れて届いて捨てたときを `debug!` で残す。実機の確かめは、この記録と画面の写しで行う。

## Testing Strategy

試験は兄弟のファイルに置き、コメントと名前に spec の番号を書かない。

### Unit Tests

- `thumbnail_files`: 拡張子の順、番号付きの名前、大小の混ざった名前、`thumbnail_a.png` を候補にしないこと、最上位に在れば `ghost/master/` を見ないこと。
- `PointedState`: 「離れた」と「来た」の順の入れ替え、カーソルとキーボードの食い違い、見出し、`Keyboard` でない `GotFocus`、同じ行で決めた物が替わること、キーの後にカーソルが止まっている間のカーソルの合図、手が動いた後の合図、カーソルの位置を読めないとき、外へ出た後に同じ行へ戻ること、同じ行の中の動きを知らせず記録もしないこと、今の行の位置だけを知らせ直すこと。
- `RoutedHandler` の箱: 正しい IID で答え、渡した受け手を返すこと。
- `step`: 同じ行・別の行・対象外・メニューの替わり（同じ項目の番号）。
- `place`: 右・左・上下の寄せ・高さでの縮め・幅での縮め・同じ幅なら右・置けない・子の段が左へ開いた並び・縦に重ならない段を障害にしないこと・拡大率 100% と 150%・原点が負の画面。
- `Film`: 境目の時刻、遅れて数コマ進む、決まった回数の終わり、終わりなし、待ち時間 0 のコマ、合計 0。
- `choose`: `pick` の値どおりに選び、候補 1 つでも動くこと。
- `load_picture`: 透明度の在る `.pnr` の半透明の画素が残ること、透明度の無い `.pnr`、`.pnr` でない絵の左上が残ること、動く絵で 1 枚目の色を全部のコマから抜くこと、掛けた後だけ同じ値になる画素を抜かないこと、上限・途中のコマの失敗の理由。`animated` の今の試験は、直さずに通る。

### Integration Tests

- `FakeFoundation` に指している行を置き、窓なしの World で `follow` と `arrive` を回す。行を変える・閉じる・遅れて届く・読めない・同じ警告が 1 回だけ、の実体の数と記録を見る。行の矩形だけが変わったときに同じ窓が動くこと、どの段にも入らない行の窓が警告なしで消え、戻ると出ることも見る。読んでいる途中に行を 3 つ続けて変え、走る仕事が 1 つだけで、終わりが届いた後に最後の行だけを読むこと、仕事が異常終了しても次の行を読めることも見る。受け取りと `follow` の順を入れ替えても、同じ刻みで前の絵の実体が残らないことを確かめる。
- 4 つの一覧の行が正しいフォルダを持ち、選べない行が表に入らないこと。`FakeFoundation` で Win32 の道へ逃げたとき、サムネイルの実体が 0 であること。

### GUI Tests（`gui_`＋`#[ignore]`）

- `gui_always_click_through_window_is_transparent_before_it_is_shown`（wintf）: 作った刻みの終わりに `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST` が付き、前面の窓が変わらないこと。
- `gui_thumbnail_window_has_the_placed_rect`（`areka`）: 拡大率の違いによらず、窓の矩形が `place` の値と 1 px も違わないこと。

### 実機の確かめ

検体 `emo2`・`konnoyayame`・`claudia`（とそのバルーン 2 つ）・`StayseeBalloon` と、半透明の動く絵 1 つを、拡大率 100% と 100% でない画面で出す。矩形の記録と画面の写しを残す。

## 最初のタスク: 実機の確かめ

ほかの実装より先に、行のイベントの登録・矩形の記録・固定の絵を出す窓だけを本番の置き場所に作り、実機の WinUI3 のメニューで次を確かめる。ここで作った物は、後のタスクがそのまま使う。

| 確かめること | 悪い結果のときに変えること |
|---|---|
| 窓を作る・壊す・大きさの違う窓に替えると、メニューが閉じるか。前面の窓と入力先が変わるか | 窓を壊すと閉じるなら、`WindowHidden` で隠して使い回す形に変え、`ThumbnailWindow` だけを直す。作る・見せるだけで閉じるなら、この設計は成り立たないので、`research.md` の案の比べに戻って開発者に聞く |
| `ShowWindow` の前に素通しの指定を当てた窓で、絵が見え、クリックが後ろへ届くか | 絵が見えないなら、`AlwaysClickThrough` の当てる所を、隠して作った後・見せる前に移す |
| `PointerEntered`・`PointerExited`・`GotFocus`・`LostFocus` の順。カーソルを外へ出した後に、カーソルによる `GotFocus` が遅れて来るか | カーソルが乗っただけでは `GotFocus` は来ないが、段がタイマーで閉じると約 0.4 秒後に来る。`FocusState` が `Keyboard` の `GotFocus` だけを数える。`PointedState` には、今の行を決めた物と、キーの時のカーソルの位置を持たせる |
| 行が 4 つのイベントのどれかを処理済みにして、登録した関数が呼ばれないことが無いか | 呼ばれないなら、処理済みでも呼ばれる `AddHandler` で登録する |
| 選べない行・見出し・子の段を開いたときのイベント。子の行の `GotFocus`・`LostFocus` が、親の見出しの関数にも届くか | 選べない行がイベントを出すなら、選べない項目も見出しと同じに `None` を知らせる。親にも届くなら、イベントの `OriginalSource` が自分の行のときだけ数える |
| 行の座標が、子の段の行と、拡大率 100% でない画面でも正しいか | ずれるなら、行の座標を段の窓ごとの原点から計算する。変えるのは `pointed.rs` の矩形の計算だけ |
| 画面に入りきらない長い一覧で、キーボードの選択が画面の外の行へ動いたとき、行の矩形を読んだ後に一覧がスクロールするか | キーでもホイールでもスクロールする。今の行の位置が変わるたびに（`EffectiveViewportChanged`）、同じ行をもう一度知らせる。`follow` は、次の行と同じく窓の位置を直す。まだ絵を読んでいる途中なら、届いたときに新しい矩形を使う |
| 段が開いた直後の `thread_popups` の矩形が、その後も変わらないか | 変わるなら、段の `Opened` と大きさの変化のときに、同じ行をもう一度知らせる。`follow` は、行が同じで矩形だけ違うときに窓の位置を直す |

## Open Questions / Risks

1〜4 は、最初のタスクの実機の確かめで分かった事実である（証拠は `research.md` の 13 節）。

1. **行の座標**: `TransformToVisual(null)` は、段が別の窓でも、土台の窓を原点とする座標を返す。200% と 150%、子の段の行で、画面の写しと 1 px も違わない。
2. **カーソルによる選択の印**: カーソルが乗っただけでは、WinUI3 は `GotFocus` を出さない。カーソルを見出しに止めて段が開いたときと、段がタイマーで閉じたときに出す。後の方は、カーソルが見出しを離れてから約 0.4 秒後に来る。
3. **段の矩形の落ち着き**: 行のイベントが来た時点で、段の窓の矩形は最後の値になっている。段は出た直後の数 ms だけ動くが、最初の行を知らせるのはその後である。
4. **素通しの指定を先に当てた窓の描画**: 見せる前に当てても、絵は描かれ、クリックは後ろへ届く。
5. **メニューとの隙間**: 段の矩形は影を含むので、絵は一覧の見える端から影の幅だけ離れる。重ならないという要件は満たし、開発者は隙間を許した。目立つかは、実機の写しで開発者が見る。

**大きさの心配**: 上限いっぱいの動く絵は、1 枚で 268 MB ほどのメモリを使う。別の行を指すかメニューを閉じると捨てる。同時に読むのは 1 枚だけなので、読んでいる絵が何枚も重なることは無い。
