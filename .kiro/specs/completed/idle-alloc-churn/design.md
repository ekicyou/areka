# 設計: idle-alloc-churn

## Overview

**目的**: 待機の areka のヒープが段を踏んで広がり（Extents の段）、private の底が伸び続ける件を、確保の番地と寿命で説明し、作りで取り除く。そのために、ヒープの記録から段を経路と寿命に分ける道具と、テストの中で確保を数える仕掛けを先に作る。

**使う人**: ゴーストを何時間も何日も出したままにする利用者（メモリの底が伸びない）と、伸びの元を直す開発者（段の原因を番地の事実で言い、直しを決定論テストで固定する）。

**変えること**: 待機の毎フレームの経路（UI スレッド・seriko のアクター・刻みを送るスレッド・vblank のスレッド）を、温まりの後は Rust の確保を 0 にする作りへ替える。スレッドをまたいで毎フレーム運ぶ物の運び手を、容量を保つ受け口に替える。トークだけの物はトークの持ち主が持ち、トークの終わりに返す。段の原因が決まった後の直しは、この設計の枠（「原因しだいの直しの枠」）の中で選ぶ。

> 段の原因はまだ分かっていない。この設計は原因を決めない。決めるのは要件 3 の調べ（道具で取った番地の事実）で、設計は「調べの手順」と「原因しだいの直しを入れる枠」までを定める。

### Goals

- ヒープの記録から、Extents の段ごとに、新しく確定した範囲・そこに置かれた塊・経路・確保と解放の時刻・留め具（窓の終わりまで生きて範囲を返せなくしている塊）を挙げる道具（`heap-map`）。
- テストのバイナリの中だけで、印を付けたスレッドの確保と解放を区間ごとに数える仕掛け（`alloc_count`）。
- 待機の毎フレームの経路の確保 0 と、トークの残骸 0 を、数の 0 として書いた決定論テストで固定し、確保を 1 つ足すと赤になる較正を持たせる。
- 直しの前後のヒープの記録の比べで「areka に帰す段が 0」、1 時間の走りで `mem verdict` が `settled`。

### Non-Goals

- OS のヒープの設定（LFH・ヒープの種類）や本番の `#[global_allocator]` の差し替えで広がりを隠すこと。
- 上限のある控え（MCP の記録の履歴・字の幅の控え）。
- 待機の CPU の改善そのもの（記録は参考だけ）。GPU のドライバの確保。
- 刻みの格子（16 ms）・tick の門（心拍 30 フレーム・起動から 600 フレームの全走）・`mem verdict` の式と上限の変更。

## Boundary Commitments

### This Spec Owns

- **道具**: `tools/perf/heap-map.py`（入口）・`tools/perf/heap_map.py`（核）・その自己較正と見本、`heap-trace.ps1` の窓の長さの引数、`perf-loop.ps1` の自己較正の一覧への 1 行、README の §21。
- **数える仕掛け**: テスト専用の新しいクレート `alloc-count-kit`（割り当て器・区間・印・数の型）と、その自己較正のテスト。
- **運び手**: `areka-actor` の容量を保つ受け口（`RetainedSender`／`RetainedReceiver`・`spawn_actor_retained`）。既存の `spawn_actor` は変えない。
- **待機の毎フレームの経路の作り**: seriko の刻み（`areka-seriko`・`areka-emo-compose` の `PatternState`／`BindSet`）、コマが進むフレームの UI 側の提示（`areka-emo-present` の presenter の `apply_show` から描く計画・wintf の描き直しの依頼まで）、文字の毎フレームの提示（`areka-emo-text`）、wintf の毎フレームの系（描画の木の更新・昇格の判定・毎フレームの `world.query()`・入力の段・当たり判定・継ぐ筆の解決）、`areka-runtime` のバルーンの見え方の相と `PresentCommand` の通り道、`areka-placement` の追従の系の `world.query()`（毎フレーム通る時）。
- **トークの寿命の規則**: トークだけの物（合図の写し・文字送りの作業の入れ物・組み上げの途中の物）の持ち主とその返し時。
- **確保の数の決定論テスト**（毎フレームの 0・トークの残骸 0・較正）と、直しの前の振る舞いを固定するテスト（触る経路に無いとき）。
- **調べの記録**: `.kiro/specs/completed/idle-alloc-churn/results/`（`record.md` と走りごとのフォルダ）。

### Out of Boundary

- `mem verdict` の式と上限（`idle_memory.py`）、`judge-perf.py` の判定、`invoke-perf-run.ps1` の走りの形。
- 仲介役（`heap-trace-broker*.ps1`）の作り。外す操作は完了の報告で開発者へ渡すだけ。
- `areka-session/src/log_history.rs`・`areka-emo-text/src/draw_metrics.rs`・kanade・`areka-ghost`・`consumer_ledger.rs`・`areka-mcp`・`areka-input`・`areka-session` の `roots/` と `boot_resolve.rs`（ウェーブ C36 の約束。要るときは「持ち場の外との順の合わせ」の手順）。
- kanade・`areka-ghost`・`areka-mcp` のアクターの inbox（今の `spawn_actor` の std `mpsc` のまま）。
- 刻みの格子・tick の門・`DwmFlush` の待ち（原因しだいの枠に入るまでは変えない）。
- GPU で描く仕組み（D2D）。描画を CPU へ移す案は取らない。

### Allowed Dependencies

- 外のクレートは足さない。足すのはワークスペースの中のテスト専用クレート `alloc-count-kit`（`publish = false`）1 つと、それへの dev 依存の線（檻を置くクレート: seriko・emo-text・runtime・wintf・areka・areka-actor・emo-present、placement は要る時だけ）だけ。`Cargo.lock` はこの分だけ変わる（同じウェーブのほかの spec は `Cargo.lock` に触らないので衝突しない）。
- 道具は Python 3.11 の標準ライブラリと xperf（Windows Performance Toolkit）と pwsh 7 だけ。
- Windows の API は今の `windows` クレートの使い方の範囲。新しい API の面は足さない（原因しだいの枠で `DwmFlush` に替わる待ち方を取るときだけ、足す面を挙げて開発者に諮る）。
- 依存の向き: `alloc-count-kit` → `log-capture-kit`（アクターのスレッドの印に捕捉の窓の引き継ぎを使う）。`log-capture-kit` は今のまま leaf（ワークスペースの内に依存しない）。各クレート → `alloc-count-kit` は dev 依存だけ。`areka-actor`（std だけ）← seriko・runtime。wintf は `areka-actor` を引かない（wintf の毎フレームの経路にスレッドをまたぐ運び手は無い）。

### Revalidation Triggers

- `spawn_actor` の作り（起こす側の窓の受け手を子に据えてから区間を作る順）を変える変更 → `alloc_count` の印の付き方の自己較正を回し直す。
- `SurfaceOutput`・`PresentCommand`・`PatternState`・`BindSet` の形を変える変更 → seriko・runtime・emo-present の使い手を確かめ直す。
- wintf の公開の型（当たり判定の名前の型）を変える変更 → wintf は crates.io に出すので、次の版で版を上げる。areka の当たり判定の使い手を確かめ直す。
- 原因しだいの枠で dola の `CueSink` の合図の型を変える場合 → dola は crates.io に出す公開の API。kanade・sakura・emo-text・seriko の受け手を確かめ直す。
- xperf の dumper の書き出しの形（欄の名前・`Stack` の行）が変わる → `heap-map` の自己較正の見本を作り直す。

## Architecture

### Existing Architecture Analysis

- 待機の毎フレームは 4 本のスレッドに分かれる: loop-ticker（`areka-ghost` の `spawn_loop_ticker`・16 ms の格子・クロージャで `SerikoSink::send_tick`）→ seriko のアクター（`LoopRuntime::on_tick`・変わった時だけ `PresentCommand`）→ UI スレッド（vblank の知らせと tick の門で `try_tick_world`・13 本のスケジュール）、vblank のスレッド（`vsync_once` が `DwmFlush` を待って知らせる）。
- 運び手: seriko の inbox は `spawn_actor` の std `mpsc::channel`、`PresentCommand` は `areka-runtime/src/lib.rs:513` の std `mpsc::channel`。std の連結の形は 31 通ごとに塊を確保する。
- 描く呼び出しは既に変わった時だけ（`Changed<SurfaceGraphicsDirty>`）。木の巡り（`update_draw_trees`・`run_round`）・emo-text の作業の入れ物・seriko の `stage_slots` は、変わらない刻みでも作られる（研究メモ 1.3）。
- 守る型: `with_cached_query`（`QueryState` の持ち越し）・`ActorKey = Arc<str>`・`PositionedGlyph.text: Arc<str>`・`PatternState` の `Arc<Tables>`・`FrameMemo`・捕捉の窓の子への引き継ぎ（`spawn_actor`）。
- 決まり: GPU の描画は D2D のまま。1 フレーム遅らせる手は取らない（状態の持ち方を変える）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Tools
        HeapTrace[heap-trace ps1]
        HeapMap[heap-map reader]
        Record[results record]
    end
    subgraph TestOnly
        AllocCount[alloc_count kit]
        Gates[alloc count gates]
    end
    subgraph IdlePath
        Ticker[loop ticker thread]
        Retained[RetainedChannel]
        Seriko[seriko actor]
        UiThread[UI thread schedules]
        Vblank[vblank thread]
    end
    HeapTrace --> HeapMap
    HeapMap --> Record
    Ticker --> Retained
    Retained --> Seriko
    Seriko --> Retained
    Retained --> UiThread
    Vblank --> UiThread
    AllocCount --> Gates
    Gates --> Seriko
    Gates --> UiThread
    Gates --> Vblank
```

**Architecture Integration**:
- 選んだ形: **測る道具 → 調べ → 作りの直し → 決定論の檻** の 4 段。道具と檻は原因に依らず作り、直しは「原因に依らず要る直し（要件 5・10）」と「原因しだいの直し（要件 4.1）」に分ける。
- 境の分け方: 道具（`tools/perf`）とテストの仕掛け（`alloc-count-kit`）は本番の実行体に入らない。本番の直しは各クレートの持ち場の中で閉じ、クレートをまたぐ型の変化は `PresentCommand`・`PatternState`・`BindSet`・運び手の 4 つに限る。
- 守る型: 上の「守る型」。
- 新しい部品の理由: `heap-map`（段を番地で経路に分ける読み手が無い）、`alloc_count`（発生点の名前で数える `FrameBudget` は発生点の外の確保を数えない）、`RetainedChannel`（std の連結の形は塊を確保する・`sync_channel` は送り手が詰まる・外のクレートは足せない）。
- steering: 依存を足さない・`Cargo.lock` を変えない・GPU の描画は GPU・道具の端末の文は ASCII・実機の根は `target\` の下・決定論テスト・コメントに spec の名前を書かない。

### Technology Stack

| 層 | 選んだ物／版 | この spec での役 | 注記 |
|---|---|---|---|
| 道具 | Python 3.11（標準ライブラリ）・xperf（WPT）・pwsh 7 | `heap-map` の読み手・自己較正・`heap-trace.ps1` | `subprocess` で xperf の標準出力を流し読みする。新しいパッケージは足さない |
| テストの仕掛け | Rust std（`GlobalAlloc`・`System`・`thread_local!` の `const` 初期化・`AtomicU64`・`Mutex`）・tracing（既存） | `alloc-count-kit` | テスト専用クレート（`publish = false`）。依存は std・tracing・`log-capture-kit` だけ |
| 運び手 | Rust std（`Mutex<VecDeque<T>>`・`Condvar`） | `RetainedChannel` | Windows では SRWLOCK／条件変数で、待ちに確保しない |
| 本番の系 | bevy_ecs 0.19・D2D／DWrite（既存） | 毎フレームの経路の作りの直し | 新しい依存なし |

## File Structure Plan

### Directory Structure

```
tools/perf/
├── heap-map.py                    # 入口: xperf を起こす／dump を読む・引数・終了コード・ASCII の要約
├── heap_map.py                    # 核: dumper の行の解釈・番地の地図・段の検出・帰し方・書き出し（入出力なし）
├── heap_map_selftest.py           # 自己較正（見本の再現・欠けと失った数の失敗・摂動）
└── fixtures-heap-map/             # 見本: 段のある dump・段の無い dump・欠けた dump・失った数の tracestats・期待の出力
crates/alloc-count-kit/
├── Cargo.toml                     # publish = false・依存は tracing と log-capture-kit
├── src/lib.rs                     # 数える割り当て器・区間・スレッドの印・数の型・確保の場所の採取
└── tests/alloc_count_test.rs      # 仕掛けの自己較正（専用のバイナリ・#[global_allocator] を持つ）
crates/areka-actor/src/
├── retained.rs                    # 容量を保つ受け口（std mpsc と同じ形の送り口・受け口・誤りの型）
└── retained_tests.rs              # 受け口の振る舞いと、温まりの後の確保 0
.kiro/specs/completed/idle-alloc-churn/results/
├── record.md                      # 調べの記録の正本（段ごとの説明・手がかりの当たり外れ・直しと結果）
└── <run-name>/                    # 走りごとの小さな出力（heap-map の書き出し・run-meta・judge）。ETL は target\ の下
```

### Modified Files

**道具**
- `tools/perf/heap-trace.ps1` — `-DelayMinutes`（既定 10）と `-TraceMinutes`（既定 20）を足す。既定は今の窓のまま。自己試験に引数の検査を足す。
- `tools/perf/perf-loop.ps1` — `SELFTEST_TOOLS` に `heap-map.py --selftest` の 1 行を足す（全体テストの段 `perf loop selftest` で回る）。
- `tools/perf/README.md` — §21「Extents の段を番地で読む（heap-map）」を足す。

**数える仕掛け**
- `crates/log-capture-kit/src/lib.rs`・`capture.rs` — 目印 `CaptureWindowMarker` を `alloc-count-kit` から使えるよう公開の口に出す（形は変えない・依存の向きは `alloc-count-kit` → `log-capture-kit`）。
- 檻を置く各クレートの `Cargo.toml` — `[dev-dependencies]` に `alloc-count-kit` の 1 行。

**運び手**
- `crates/areka-actor/src/lib.rs` — `retained` の再輸出。`#[cfg(test)] #[global_allocator]` と接続。
- `crates/areka-actor/src/spawn.rs` — スレッドの起こし方（名前・窓の引き継ぎ・区間・フック）を `spawn_actor` と `spawn_actor_retained` で共有する内部の関数へ分ける。`spawn_actor` の振る舞いと署名は変えない。

**seriko の刻み**
- `crates/areka-seriko/src/actor.rs` — inbox を `spawn_actor_retained` へ。`SerikoSink` の送り口の型を替える（公開の署名 `close() -> Result<(), SendError<SerikoMsg>>` は std の誤りの型のまま）。Tick の腕は `on_tick` の結果を `Vec` で受けず、出力へ直に出す。
- `crates/areka-seriko/src/looper.rs` — `on_tick` を「出す物の無い刻みは何も作らずに抜ける」形にし、出す指令を呼び手の出口へ直に渡す。抽選の境の `shown_slots`・`anims` の並べ替えは、定義が入った時（apply）に 1 度だけ作る表から読む。再生の欄（`SlotPlayback`）は空になっても消さず、中身を空けて持ち続ける。
- `crates/areka-seriko/src/state.rs` — `stage_slots` の答えを、変わる時（apply・舞台の印・バルーンの変化）にだけ作り直して持つ（世代の数で古さを見る）。毎刻みは持っている答えを借りて読む。
- `crates/areka-seriko/src/looper_calls.rs`・`looper_trigger.rs`・`trigger.rs` — 毎刻みの `Vec`（`playing_ids`・`due`・`next_starts`・部品の呼び出しの列）を、持ち主（`LoopRuntime`）が持つ作業の入れ物へ。
- `crates/areka-seriko/src/lib.rs` — `#[cfg(test)] #[global_allocator]` の 1 行と、確保の数のテストの接続。
- 新: `crates/areka-seriko/src/looper_alloc_tests.rs`（`LoopRuntime` を直に回す・emo2 の検体）・`crates/areka-seriko/tests/alloc_count.rs`（公開の口 `spawn_seriko` のアクターのスレッドまで数える）。

**PatternState と BindSet**
- `crates/areka-emo-compose/src/pattern.rs` — コマが変わる刻みで表を深く写さない。作業の表から次の状態を組み、同じ中身の `Arc<Tables>` を据える口（`PatternState::from_shared`・中身の比べの口）を足す（下の「SerikoIdleTick」）。
- 新: `crates/areka-seriko/src/pattern_intern.rs`（＋`pattern_intern_tests.rs`）— コマの状態を内容で引く表 `PatternInterner`（apply で捨てる）。
- `crates/areka-emo-compose/src/bind.rs` — `BindSet` の中身を `Arc<[u32]>` にする（着せ替えが変わる時だけ作り直し、写しは参照の数だけ）。

**コマの提示（UI 側）**（下の「PresenterFrameIdle」）
- `crates/areka-emo-present/src/presenter/show.rs`・`refresh.rs`・`replace.rs`・`snapshot.rs`・`hub.rs` — コマが進むフレームの `apply_show` から描く計画を引いて描き直しを頼むまでの作業の入れ物を、presenter が持つ入れ物へ。描く計画の控え（`cache.rs`）が当たるコマは確保しない。既存の `FrameBudget`（名を付けた発生点の数え）はそのまま残し、発生点の外の確保は新しい檻で捕まえる。
- `crates/areka-emo-present/src/lib.rs` — `#[cfg(test)] #[global_allocator]` と接続。
- 新: `crates/areka-emo-present/src/presenter/show_alloc_tests.rs`（実 GPU・コマが進むフレームの UI 側の提示と描き直しの確保 0）。

**文字の毎フレームの提示**
- `crates/areka-emo-text/src/actor_present.rs` — フレームの全体が前と同じことを示す鍵（`FrameWholeKey`・下の TextFrameIdle）が当たったら作業の入れ物を作る前に抜ける。当たらないフレームの `places`・`boxes`・`presented` は持ち主（アクターの状態）の入れ物を使い回す。`resolved.clone()` は `Arc` の写しにする。
- `crates/areka-emo-text/src/actor_scroll.rs`・`viewbox_draw_render.rs`・`viewbox_draw_nodes.rs`・`viewbox_draw_decoration.rs` — `placed_markers`・`overhangs`・`gone`・`runs`／`underlines`／`ids` を持ち主の入れ物へ。
- `crates/areka-emo-text/src/canvas.rs` — `GlyphRunContent.glyphs` を `Arc<[PositionedGlyph]>` にする（組み上げの時に 1 度作り、以後は共有）。
- `crates/areka-emo-text/src/viewbox_diff.rs` — `LineKey` は中身を `Arc` で持ち、比べは借用で行う（行ごとの深い写しをやめる）。
- `crates/areka-emo-text/src/inline_marker.rs` — `line_text` は行の字の並びを借りて返す（`String` を作らない）。
- `crates/areka-emo-text/src/draw_line_store.rs` — 引く鍵を借用で比べる（引くためだけの鍵を作らない）。
- `crates/areka-emo-text/src/draw.rs` — `ResolvedFont` を共有で持つ（`Arc`）。
- `crates/areka-emo-text/src/lib.rs` — `#[cfg(test)] #[global_allocator]` と接続。`PURE_SOURCES` の一覧に新しいテストのファイルを載せる。
- 新: `crates/areka-emo-text/src/actor_present_alloc_tests.rs`（実 GPU・待機の面が残っているフレームと文字が進まないフレームの 0）。

**wintf の毎フレームの系**
- `crates/wintf/src/ecs/graphics/visual/systems.rs` — `update_draw_trees` は、木の形と描く物が前のフレームから変わっていなければ（追加・削除・`Changed` の検知が 0）、木を巡らず `run_round` を回さずに抜ける。巡る時の `written`／`seen` は `Local` の入れ物を `clear` して使い回し、`*autos = seen` の作り直しは入れ替え（`swap`）にする。
- `crates/wintf/src/ecs/graphics/visual/promotion_round.rs` — `decide()` の `vec![false; n]`・`host_visited`・`segments`／`autos` を持ち主の入れ物へ。
- `crates/wintf/src/ecs/pointer/buffers.rs`・`crates/wintf/src/ecs/tooltip/system.rs`・`crates/wintf/src/ecs/window/window_band.rs` — 毎フレームの `world.query()` を `with_cached_query` へ。
- `crates/wintf/src/ecs/pointer/dispatch/mod.rs` — `targets`・`build_bubble_path` の列を `Local` の入れ物へ。
- `crates/wintf/src/ecs/graphics/systems/brushes.rs` — 継ぐ筆の解決は継ぐ物が変わったフレームだけ回し、`pending`・表は `Local` の入れ物へ。
- `crates/wintf/src/ecs/layout/hit_test/mod.rs` — 名前つきの当たりの名前を `Arc<str>` で持ち、当たるたびの `to_string()` をやめる（公開の型が変わる: Revalidation Triggers）。
- `crates/wintf/src/lib.rs` — `#[cfg(test)] #[global_allocator]` と接続。
- 新: `crates/wintf/tests/alloc_count.rs`（装置なしの `EcsWorld` の `try_tick_world` の 0）・`crates/wintf/src/runtime/tick_bridge_alloc_tests.rs`（`vsync_once` の 1 回分の 0）・実 GPU の描画の木の 0 は `crates/wintf/tests/graphics/` の足場に 1 本。

**areka-runtime**
- `crates/areka-runtime/src/balloon_visibility_phase.rs` — scope ごとの `ActorKey` は scope が足された時に 1 度作って持つ。`scopes`・`actors`・`boxes`・`box_scopes`・`observed` は、入力（scope の表・表示の状態）が変わったフレームだけ作り直し、作り直す時は持ち主の入れ物を使い回す。481・494 行の `world.query()` は毎フレーム通るなら `with_cached_query` へ。
- `crates/areka-runtime/src/lib.rs` — `PresentCommand` の通り道を `retained_channel` へ。
- `crates/areka-runtime/src/adapter.rs`・`crates/areka-runtime/src/frame/wiring.rs` — 送り口・受け口の型を替える。
- `crates/areka-runtime/src/lib.rs` — `#[cfg(test)] #[global_allocator]` と接続。
- 新: `crates/areka-runtime/src/frame_alloc_tests.rs`（頭なしの `EmoPresenter` で回す相の 0）・`crates/areka-runtime/tests/alloc_count.rs`（`spawn_loop_ticker`＋`spawn_seriko`＋`PresentBridge` の通り道の、刻みを送るスレッドと seriko のアクターの 0）。

**areka-placement**
- `crates/areka-placement/src/follow/sticky_follow.rs` — 66 行の `world.query()` が毎フレーム通るなら `with_cached_query` へ。

**系の全体の檻**
- `crates/areka/src/lib.rs` — `#[cfg(test)] #[global_allocator]`。
- 新: `crates/areka/src/runtime_tests/alloc_idle_tests.rs`（spine の足場で、待機の時間の並びを 2 回回し 2 回目を数える）・`crates/areka/src/runtime_tests/alloc_talk_tests.rs`（同じトークを 2 回・残骸 0）。`runtime_tests` の親から `#[path]` で繋ぐ。

**トークの寿命の物**（下の「TalkLifetimeOwnership」）
- `crates/areka-actor/src/retained.rs` — 受け口の列を定常の列とトークの列の 2 本にし、トークの列の容量を返す口を足す（「RetainedChannel」の追補）。
- `crates/areka-seriko/src/actor.rs`・`output.rs` — トークの物をトークの列へ積み、トークの終わり（`SerikoMsg::TalkEnded`）で inbox のトークの列を返す。合図から出る表示の指令をトークの道（`SurfaceOutput::send_talk`）へ出す。
- `crates/areka-runtime/src/adapter.rs`・`frame/drain_resnap.rs` — `PresentBridge::send_talk` がトークの列へ積み、取り出しの相がトークの列から取ったフレームの終わりに列の容量を返して作業の入れ物を待機の大きさへ戻す。
- `crates/areka-emo-text/src/state.rs` — トークの組み上げの状態（文字送りの作業の物・組み上げの途中の物）をトークの持ち主の欄にまとめ、表示に要る物（見えている行）と分ける。
- `crates/areka-emo-text/src/viewbox_draw_record.rs` — 文字が 1 つ進むフレームの作業の物（`dots`・`tiles`）をトークの持ち主の欄から借りる。
- `crates/areka-emo-text/src/actor.rs` — 合図の列が終わった時（トークの終わり）にトークの持ち主の欄を捨てる。
- `crates/areka-emo-text/src/sink.rs` — 先読み（`preview`）の写しをトークの持ち主の欄に置き、トークの終わりに捨てる（写しを軽くする直しは原因しだいの枠）。

**原因しだいの直しの枠**（要件 3 の調べで当たった時だけ触る。下の「CauseFixSlot」）
- `crates/dola/src/cue/runtime.rs`・`crates/dola/src/cue/sink.rs`・`crates/areka-emo-text/src/sink.rs` — 合図を `Arc` で共有して配る。
- `crates/wintf/src/runtime/tick_bridge.rs` — vblank の待ち方（`DwmFlush` の呼ぶ回数・待ち方）。
- `crates/wintf/src/ecs/graphics/composite.rs`・`color_effects.rs` — 効果を装置ごとに控える（描画は GPU のまま）。
- 長く生きる物の確保の時点（トークの始めにまとめる）: 当たった経路の持ち主のファイル。

## System Flows

### 調べと直しの繰り返し

```mermaid
flowchart TD
    Base[基準のヒープの記録を今のmainで取る] --> Map[heap-mapで段を経路と寿命に分ける]
    Map --> Explain[段ごとの説明をrecordに書く]
    Explain --> Class{留め具の種別}
    Class -->|areka自身かarekaが呼ぶ外| Fix[作りで直す]
    Class -->|外の部品の自分のスレッドだけ| Report[根拠を書いて開発者へ]
    Fix --> Gate[確保の数のテストと短い窓の記録]
    Gate --> Map
    Gate --> Hour[区切りで1時間の走り]
    Hour -->|rising| Map
    Hour -->|inconclusive| Hour
    Hour -->|settled| Done[完了の根拠がそろう]
```

- 毎回の確かめは、確保の数のテストと短い窓のヒープの記録（`-TraceMinutes` を短く）で行う。1 時間の走りは直しの前の基準と直しの後の判定だけ。
- 走り（記録・1 時間）は机・伝言・画面の帯なしで並走させ、走っている間に次の直しの実装とレビューを進める。
- 2026-12-08 07:30 までは、完了の根拠がそろっても残る段と確保を追う。過ぎたら新しい案を考え始めず、考え始めていた案は実装と調べまで終える。それでも根拠がそろわなければ閉じずに報告する。

### 刻みの通り道（直しの後）

```mermaid
sequenceDiagram
    participant LT as loop ticker
    participant RQ as seriko inbox retained
    participant SA as seriko actor
    participant PQ as present queue retained
    participant UI as UI thread
    LT->>RQ: Tick now
    RQ->>SA: recv
    SA->>SA: on_tick early return when nothing due
    SA->>PQ: PresentCommand only on frame change
    UI->>PQ: try_recv in frame phase
    UI->>UI: schedules skip unchanged work
```

- 運ぶ物の順と型は変えない（tick と合図は同じ inbox に FIFO で並ぶ）。変わるのは運ぶ箱だけ。

### ヒープの記録の読み（heap-map）

```mermaid
flowchart LR
    Etl[heap etl] --> Stats[xperf tracestats]
    Etl --> Dump[xperf dumper with symbols]
    Stats --> Check{欠けと失った数}
    Check -->|0でない| Fail[失敗として終える]
    Dump --> Scan[1回の流し読み]
    Check -->|0| Scan
    Scan --> MapModel[確定した範囲と生きている塊の表]
    MapModel --> Steps[段の検出]
    Steps --> Attr[留め具と帰し方]
    Attr --> Files[書き出しのファイル]
    Attr --> Summary[ASCIIの要約]
```

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 番地の地図を時刻順に組む | HeapMapReader | `HeapMap::apply` | heap-map の読み |
| 1.2 | 段ごとの範囲・塊・経路・時刻 | HeapMapReader | `steps.txt` | heap-map の読み |
| 1.3 | 留め具を経路ごとにまとめる | HeapMapReader | `pins.txt` | heap-map の読み |
| 1.4 | `heap-extents.txt` と同じ区切り | HeapMapReader | `extents.txt` | heap-map の読み |
| 1.5 | 欠け・失った数で失敗 | HeapMapReader | 終了コード 4・`missing=`・`lost_*=` | heap-map の読み |
| 1.6 | 端末は ASCII の数行 | HeapMapReader | `HEAP-MAP RESULT` 行 | — |
| 1.7 | 自己較正を全体テストで | HeapMapSelfTest | `--selftest`・`SELFTEST_TOOLS` | — |
| 2.1 | テストのバイナリだけ | AllocCountKit | `#[cfg(test)] #[global_allocator]`・`tests/alloc_count.rs` | — |
| 2.2 | 区間の回数・大きさ・生きている量 | AllocCountKit | `AllocTally` | — |
| 2.3 | 区間の外は数えず `System` へ | AllocCountKit | `CountingAlloc` | — |
| 2.4 | 測る対象でないスレッドを数えない | AllocCountKit | スレッドの印 | — |
| 2.5 | 外のクレートを足さない | AllocCountKit | ワークスペースの中のテスト専用クレート | — |
| 2.6 | 何度回しても同じ数 | AllocCountKit・AllocGates | 温まり・終わりの印 | — |
| 2.7 | ほかのテストを変えない | AllocCountKit | 区間の外は素通し | — |
| 3.1 | 段ごとの説明 | InvestigationProcedure・HeapMapReader | `record.md` | 調べと直し |
| 3.2 | 手がかり 2 つの当たり外れ | InvestigationProcedure | `record.md` の節 | 調べと直し |
| 3.3 | 経路を 3 種に分ける | HeapMapReader | `PathClass` | heap-map の読み |
| 3.4 | 外だけなら報告して委ねる | InvestigationProcedure | 報告の形 | 調べと直し |
| 3.5 | `results/` に残す | InvestigationProcedure | 走りのフォルダ | — |
| 3.6 | 今の `main` で基準を取り直す | InvestigationProcedure・HeapTraceWindow | `heap-base` | 調べと直し |
| 4.1 | 作りで取り除く | CauseFixSlot・Idle 系の部品 | 直しの枠 | 調べと直し |
| 4.2 | areka に帰す段が 0 | HeapMapReader・InvestigationProcedure | `areka_steps=0` | 調べと直し |
| 4.3 | 1 時間で `settled` | InvestigationProcedure | `mem verdict` | 調べと直し |
| 4.4 | `rising` なら追い続ける | InvestigationProcedure | — | 調べと直し |
| 4.5 | `inconclusive` は走り直す | InvestigationProcedure | — | 調べと直し |
| 4.6 | 完了の根拠 | InvestigationProcedure | `record.md` の結び | — |
| 5.1 | 待機の 1 刻みの確保 0 | RetainedChannel・SerikoIdleTick・PresenterFrameIdle・DrawTreeIdle・TextFrameIdle・BalloonVisibilityIdle・AllocGates | 各テスト | 刻みの通り道 |
| 5.2 | 変わらないフレームは仕事をしない | SerikoIdleTick・DrawTreeIdle・TextFrameIdle・BalloonVisibilityIdle | 変化の検知で早く抜ける | 刻みの通り道 |
| 5.3 | 変わらない情報を深く写さない | PatternBindShare・TextFrameIdle・BalloonVisibilityIdle・SerikoIdleTick | `Arc`・借用・持つ答え | — |
| 5.4 | 0 を数で固定 | AllocGates | `assert_eq!(…, 0)` | — |
| 5.5 | 摂動の較正 | AllocGates・AllocCountKit | 較正のテスト | — |
| 5.6 | トーク中の文字が進まないフレーム 0 | TextFrameIdle・AllocGates | 実 GPU のテスト | — |
| 5.7 | 外の部品の確保は数の外 | AllocCountKit・HeapMapReader | 数えるのは Rust の確保だけ | — |
| 6.1 | コマの時刻と順 | SerikoIdleTick | emo2 の決定論テストを緑のまま | — |
| 6.2 | 当たり判定とクリック透過 | DrawTreeIdle | 当たり判定のテストを緑のまま | — |
| 6.3 | 描画の結果 | DrawTreeIdle・TextFrameIdle | 読み戻しのテストを緑のまま | — |
| 6.4 | 既存のテストを緑に | 全部の直し | 全体テスト | — |
| 6.5 | 固定のテストを先に | AllocGates（前の振る舞いの固定） | 直す前のテスト | — |
| 7.1 | CPU の数を並べる | InvestigationProcedure | `judge.txt` を `record.md` へ | — |
| 7.2 | 参考で採否に使わない | InvestigationProcedure | — | — |
| 7.3 | 静かな机を取らない | InvestigationProcedure | 並走 | — |
| 8.1 | 短い記録とテストで確かめる | HeapTraceWindow・AllocGates | `-TraceMinutes` | 調べと直し |
| 8.2 | 走りを待たずに並べる | InvestigationProcedure | — | 調べと直し |
| 8.3 | 時刻まで繰り返す | InvestigationProcedure | — | 調べと直し |
| 8.4 | 走りの記録の項目 | InvestigationProcedure | `run-meta.txt` の写し | — |
| 8.5 | `target\` の下だけ | HeapTraceWindow・InvestigationProcedure | `-OutDir` の検査 | — |
| 8.6 | 時刻の後は新しい案を始めない | InvestigationProcedure | — | 調べと直し |
| 8.7 | 根拠がそろわなければ報告 | InvestigationProcedure | 報告の形 | 調べと直し |
| 9.1 | 仲介役で取る | HeapTraceWindow | `-Broker` | — |
| 9.2 | 外す案を出さない | InvestigationProcedure | — | — |
| 9.3 | 外すコマンドを渡す | InvestigationProcedure | 完了の報告 | — |
| 9.4 | 作業木の道具を使わない | InvestigationProcedure | メインの作業コピーの絶対パス | — |
| 10.1 | トークの物を全部返す | TalkLifetimeOwnership | 持ち主と返し時 | — |
| 10.2 | 次のトークで前を残さない | TalkLifetimeOwnership | 置き換えで返す | — |
| 10.3 | トークの間の増えは許す | TalkLifetimeOwnership | — | — |
| 10.4 | 残骸 0 を数で固定 | AllocGates | `live_delta == 0` と較正 | — |
| 10.5 | 上限のある控えは数えない | TalkLifetimeOwnership・AllocGates | 2 回目の窓で測る | — |

## Components and Interfaces

| 部品 | 層 | 役 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| HeapMapReader | 道具 | ヒープの記録から段を経路と寿命に分ける | 1.1–1.6, 3.1, 3.3, 4.2, 5.7 | xperf (P0) | Batch, Service |
| HeapMapSelfTest | 道具 | 見本の再現と摂動 | 1.7 | HeapMapReader (P0) | Batch |
| HeapTraceWindow | 道具 | 記録の窓の長さを選べる | 3.6, 8.1, 8.5, 9.1 | 仲介役 (P0) | Batch |
| AllocCountKit | テスト | 印のあるスレッドの確保を区間で数える | 2.1–2.7, 5.5, 5.7 | std・tracing (P0) | Service, State |
| AllocGates | テスト | 0 と残骸 0 の檻・較正・前の振る舞いの固定 | 5.1, 5.4–5.6, 6.5, 10.4, 10.5 | AllocCountKit (P0) | Service |
| RetainedChannel | 本番・運び手 | 容量を保つ受け口 | 5.1 | std (P0) | Service |
| SerikoIdleTick | 本番・seriko | 刻みの確保 0・早く抜ける | 5.1–5.3, 6.1 | RetainedChannel (P0)・PatternBindShare (P1) | State |
| PatternBindShare | 本番・emo-compose | コマ・着せ替えの写しを軽く | 5.3 | — | State |
| PresenterFrameIdle | 本番・emo-present | コマが進むフレームの UI 側の提示の確保 0 | 5.1, 5.3, 6.1, 6.3 | — | State |
| TextFrameIdle | 本番・emo-text | 提示のフレームの確保 0 | 5.1–5.3, 5.6, 6.3 | — | State |
| DrawTreeIdle | 本番・wintf | 毎フレームの系の確保 0・変わらなければ巡らない | 5.1, 5.2, 6.2, 6.3 | `with_cached_query` (P1) | State |
| BalloonVisibilityIdle | 本番・runtime | 見え方の相の確保 0 | 5.1–5.3 | — | State |
| TalkLifetimeOwnership | 本番・規則 | トークの物の持ち主と返し時 | 10.1–10.3, 10.5 | — | State |
| CauseFixSlot | 本番・枠 | 原因しだいの直しを入れる枠 | 3.4, 4.1 | 調べの結果 (P0) | — |
| InvestigationProcedure | 手順 | 調べ・走り・記録・締め切り・仲介役 | 3.1–3.6, 4.2–4.6, 7.1–7.3, 8.1–8.7, 9.1–9.4 | 全部の道具 (P0) | Batch |

### 道具

#### HeapMapReader

| 欄 | 中身 |
|---|---|
| 役 | ヒープの記録（ETL）から番地の地図を時刻順に組み、Extents の段ごとに範囲・塊・経路・寿命・留め具を挙げる |
| 要件 | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 3.1, 3.3, 4.2, 5.7 |

**責務と決まり**
- 入力は ETL（`xperf -i <etl> -a dumper -add_fieldnames -symbols` と `-a tracestats` を自分で起こして流し読み）か、書き出し済みの dumper の文字（`--dump`。自己較正と読み直し用）。ETL は全部を 1 回だけ読む（`-range` は ETL の全体を読むので、何度も読まない）。
- 地図は 2 つの表で持つ:
  - **確定した範囲の表**: `HeapExtend`（`Address` をページの頭へ切り上げた番地・`CommittedSize`）で足し、`HeapContract`（`DeCommitAddr`・`DeCommitSize`）で引く。`HeapCommit` は `HeapExtend` と 1 対 1 で同じ大きさの対で出るので足さない（両方を足すと `heap-4` の T=2・T=4 で 2 倍になる）。`HeapDecommit` と `HeapContract` の対は `heap-4` の較正で確かめる。窓の始めより前から確定していた範囲は「前から」として持ち、新しい範囲だけを段の材料にする。
  - **生きている塊の表**: `HeapAlloc`（番地・大きさ・スレッド・時刻・直後の `Stack` の行）で足し、`HeapFree` で引き、`HeapRealloc` は古い番地の解放と新しい番地の確保の対にする。新しい範囲に落ちる塊だけ、確保と解放の時刻の履歴を残す（ほかの塊は生きている間だけ表に置く）。
  - LFH の区画（`HeapSubsegment*`）は、区画の番地と塊の大きさが分かる範囲で塊をまとめる。区画に結べない塊は「区画不明」の束に入れる。帰し方は区画に頼らない（下）。
- **Extents の式（較正で確かめる）**: 窓の始めからの「確定の足し − 返しの引き」の累計。`heap-4` の `heap-extents.txt` の 11 点（T=2〜21 の Extents KB）を同じ ETL から 1 KB 単位で再現できることを、初めの実装の確かめにする。再現できなければ、`HeapExtend` の `CommittedSpace` の差を使う式へ切り替えて同じ確かめをする。
- **段**: 確定の足しが、前の足しから 5 秒以内に続くものを 1 つの段にまとめる（引数 `--step-gap-sec` で変えられる）。段の大きさは足した KB の和。
- **経路**: 確保の `Stack` の行を内側から読み、記号の解けた最も内側の `areka.exe` のフレームを経路の名前にする（`heap-alloc-count.txt` と同じ名付け）。`areka.exe` のフレームが無ければ、最も内側の外の部品のフレーム（`image!関数`）を名前にする。
- **種別（3.3）** `PathClass`:
  - `areka`: 塊を確保した最も内側の呼び手が areka の Rust の確保（`__rust_alloc` の系）を通る。
  - `areka-called`: 経路に `areka.exe` のフレームがあり、確保したのは外の部品（`dwmapi.dll`・`d2d1.dll`・`DWrite.dll`・ドライバの DLL など）。
  - `external-thread`: 経路に `areka.exe` のフレームが無い（外の部品が自分のスレッドで確保した）。
  - `unknown`: 確保にスタックが無い（経路が分からない）。帰し方では areka の側に数え、段に `no_stack` の印を付ける（`areka_steps=0` が偽の緑にならないため）。
- **帰し方（議題 9）**: 段ごとに、窓の終わりに生きていてその段の範囲に残る塊（留め具）の種別で帰す。留め具に `areka` か `areka-called` が 1 つでもあれば「areka に帰す段」。留め具がすべて `external-thread` なら「外に帰す段」。留め具が 0 なら、範囲が最も埋まっていた時点に居た塊の種別で同じ規則を当て、印 `unpinned` を付ける。
- 端末には ASCII の数行だけ。詳しい一覧はファイルへ。

**依存**
- 外: xperf（WPT）— 記録の読み・記号・失った数（P0）。記号の在り処は `_NT_SYMBOL_PATH` か `--symbol-path`（release の PDB の在る `target\release`）。
- 内: なし（`idle_memory.py` などの既存の判定には触らない）。

**契約**: Service [x] / Batch [x]

##### Service Interface（核 `heap_map.py`）

```python
class PathClass(enum.Enum):
    AREKA = "areka"
    AREKA_CALLED = "areka-called"
    EXTERNAL_THREAD = "external-thread"
    UNKNOWN = "unknown"

@dataclasses.dataclass(frozen=True)
class Block:
    address: int
    size: int
    thread_id: int
    alloc_ms: float
    free_ms: float | None          # None = 窓の終わりまで生きている
    path: str
    path_class: PathClass
    subsegment: int | None         # None = 区画不明

@dataclasses.dataclass(frozen=True)
class Step:
    start_ms: float
    end_ms: float
    ranges: tuple[tuple[int, int], ...]   # (番地, 大きさ)
    added_kb: float
    occupants: tuple[Block, ...]          # 範囲に置かれた塊のすべて（1.2）
    pins: tuple[Block, ...]               # 窓の終わりに生きている塊（1.3）
    attributed_to: Literal["areka", "external", "none"]
    unpinned: bool

class HeapMap:
    def apply(self, event: DumperEvent) -> None: ...      # 1 行ずつ時刻順に足す
    def extents_at(self, t_ms: float) -> float: ...       # KB
    def live_kb_at(self, t_ms: float) -> float: ...
    def steps(self, gap_sec: float) -> list[Step]: ...

def parse_dumper_line(line: str, header: Mapping[str, Sequence[str]]) -> DumperEvent | None: ...
def check_completeness(seen_kinds: set[str], tracestats: TraceStats) -> list[str]: ...  # 欠けと失った数の名前
def write_reports(out_dir: Path, steps: list[Step], bins: list[float], hm: HeapMap) -> None: ...
```

- 前提: 出来事は記録の時刻順に渡す（dumper の出力の順）。
- 後に保つこと: 範囲の表の累計は `extents_at` と一致する。どの塊も高々 1 つの段の範囲に属する。
- 不変: 核はファイルも端末も触らない（入口だけが触る）。

##### Batch Contract（入口 `heap-map.py`）

- 起こし方: `python tools/perf/heap-map.py <heap.etl> --out <dir> [--symbol-path <dir>] [--step-gap-sec 5] [--bins 2,4,…,20,21]`／`python tools/perf/heap-map.py --dump <dumper.txt> --tracestats <tracestats.txt> --out <dir>`／`python tools/perf/heap-map.py --selftest`。
- 出力のファイル（`--out` の下・UTF-8）:
  - `heap-map-steps.txt` — 段ごとに、時刻・範囲（番地と大きさ）・置かれた塊（大きさ・経路・種別・確保の時刻・解放の時刻か `LIVE`）。
  - `heap-map-pins.txt` — 段ごと・範囲ごとに、留め具を経路でまとめた数と大きさの合計と種別、段の帰し方と `unpinned` の印。
  - `heap-map-extents.txt` — `heap-extents.txt` と同じ区切り（既定は `T=2,4,…,20` と窓の終わり）で、Extents KB と生きている KB。
  - `heap-map-summary.txt` — 要約の行と、出来事の種類ごとの数・失った buffer と event の数・使った式と引数。
- 端末: 最後に 1 行 `HEAP-MAP RESULT code=<n> steps=<n> areka_steps=<n> external_steps=<n> unpinned_steps=<n> lost_buffers=<n> lost_events=<n> out=<dir>`（ASCII）。前に高々 2 行の進み。
- 終了コード: 0＝読めた／1＝xperf が非 0・読めない／3＝引数の不正・出力先が既に在る・`--out` が作業木の `target\` の外（ETL から読む時）／4＝欠けた出来事か失った数が 0 でない（`missing=<種類,…>`・`lost_buffers=`・`lost_events=` を要約の行に出し、部分の結果のファイルは書かない）。
- 冪等: 同じ入力から同じバイトのファイル（並びは時刻・番地・経路の名前で決める）。

**実装の注記**
- Integration: `heap-trace.ps1` の出力（`heap.etl`）をそのまま読む。結果の小さなファイルは `results/<run>/` へ写す（ETL は写さない）。
- Validation: 初めの実装で `heap-4` の ETL から 11 点の再現を確かめ、`record.md` に書く。
- Risks: `-symbols` 付きの流し読みの時間（未測定）。長すぎれば短い窓で回す。

#### HeapMapSelfTest

| 欄 | 中身 |
|---|---|
| 役 | 見本から期待の出力をバイトで再現し、欠けと失った数で決まった失敗になることを確かめる |
| 要件 | 1.7 |

- 見本（`tools/perf/fixtures-heap-map/`）: dumper の書き出しの断片（数十行）で、(1) 段のある記録（範囲 1 つ・留め具 1 つが `areka`・解放された塊 1 つ）、(2) 段の無い記録、(3) `HeapExtend` が欠けた記録、(4) 失った event が 1 の tracestats。それぞれ期待の出力ファイルを持つ。
- 摂動: (1) の留め具の塊に `HeapFree` を 1 行足すと、留め具が 0・`unpinned` になり、期待と違うことを確かめる（空の緑を防ぐ）。
- 結線: `perf-loop.ps1` の `SELFTEST_TOOLS` に `heap-map.py --selftest` を足す。全体テスト（`tools/test-all.ps1`）の段 `perf loop selftest` で回る。

#### HeapTraceWindow

| 欄 | 中身 |
|---|---|
| 役 | 仲介役を通した記録の窓の長さを選べるようにする |
| 要件 | 3.6, 8.1, 8.5, 9.1 |

- `heap-trace.ps1` に `-DelayMinutes`（既定 10＝今の 600 秒）・`-TraceMinutes`（既定 20＝今の 1,200 秒）を足す。判定に使う記録（要件 4.2）は既定のまま取る。繰り返しの確かめは `-TraceMinutes` を短く取る（仮定: 6 分）。
- 記録を止めて `heap.etl` をまとめた時点で、別の行 `HEAP-TRACE TRACE-DONE trace_stop=<utc> etl=<heap.etl>` を端末と `heap-trace.txt` に出す（`HEAP-TRACE RESULT` は走りの終わりの合図のまま残す）。areka の走りはプローブの形（36 分の自動終了）のまま裏で終わりまで回り、その間に `heap-map` を読ませてよい（要件 8.2）。
- 出力先は今の検査（`-OutDir` が `target\` の下）のまま。この spec の置き場は `target\perf\idle-alloc-churn\<run>\`。自己試験に、2 つの引数の検査（正の整数・止めの時刻が自動終了より前）を足す。
- 仲介役（`-Broker`）は今のまま使う。外す案は出さない。

### テストの仕掛け

#### AllocCountKit

| 欄 | 中身 |
|---|---|
| 役 | テストのバイナリの中で、印を付けたスレッドの確保と解放を区間ごとに数える |
| 要件 | 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 5.5, 5.7 |

**責務と決まり**
- 置き場はテスト専用の新しいクレート `alloc-count-kit`（名前を中身に合わせ、`*-kit` の並びで引ける）。本番の `[dependencies]` には現れない（`with_default_guard_test.rs` と同じ形の見張りを足す）。
- 数えるのは Rust の確保（`GlobalAlloc` を通る物）だけ。外の部品が `HeapAlloc` を直に呼ぶ確保は数の外（5.7）で、ヒープの記録で見る。
- 区間の外、印の無いスレッド、仕掛け自身の中（場所の採取・印の付け）は数えずに `System` へ渡すだけ（2.3・2.4・2.7）。
- スレッドの印は `thread_local!` の `const` 初期化の `Cell`（初期化も破棄も確保しない）。印は区間の世代の数を持ち、今開いている区間の世代と同じ印のスレッドだけを数える（前の区間で閉じ忘れたアクターが次の区間の数に混ざらない）。区間が開いているかはプロセスの `AtomicBool`、数はプロセスの `AtomicU64`（UI の役のスレッドと seriko のアクターの両方が数に入るため）。
- 1 つのテストのバイナリの中で、区間の持ち主（`AllocSession`）は同時に 1 つ（プロセスの `Mutex` で並べる）。

**印の付き方（議題 3）**
- テストのスレッド: `AllocSession::begin` が呼んだスレッドに印を付ける（UI スレッドの役）。
- アクターのスレッド: `begin` は、呼んだスレッドの既定の受け手を「数える窓」の受け手（`CaptureWindowMarker` と `CountSessionMarker` に答え、出来事は全部捨てる受け手）にする。`spawn_actor`／`spawn_actor_retained` はこの受け手を子のスレッドへ引き継ぎ、子のスレッドで区間（`actor`）を作る。受け手は、自分が既定のスレッドで区間が作られた時にそのスレッドに印を付ける。区間の外で起こしたアクター・ほかのテストが起こしたアクターには印が付かない。
- vblank のスレッド: ループの 1 回分（`vsync_once`）をテストのスレッドで回して数える（スレッドそのものは起こさない）。

##### Service Interface

```rust
/// テストのバイナリが 1 行で宣言する割り当て器。
pub struct CountingAlloc;
impl CountingAlloc {
    pub const fn new() -> Self;
}
unsafe impl core::alloc::GlobalAlloc for CountingAlloc { /* System へ渡し、条件を満たす時だけ数える */ }

/// 区間の持ち主。begin で錠を取り、呼んだスレッドに印を付け、数える窓を既定に据える。
pub struct AllocSession { /* 錠・既定の受け手の守り */ }
impl AllocSession {
    pub fn begin() -> AllocSession;
    /// 区間を開いて body を回し、閉じて数を返す。区間は入れ子にしない。
    pub fn window<R>(&self, body: impl FnOnce() -> R) -> (R, AllocTally);
    /// 数に加えて、初めの max_sites 個の確保の場所（大きさ・スレッドの名前・呼び出しの経路）を採る。
    pub fn window_with_sites<R>(&self, max_sites: usize, body: impl FnOnce() -> R)
        -> (R, AllocTally, Vec<AllocSite>);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocTally {
    pub allocs: u64,
    pub reallocs: u64,
    pub frees: u64,
    pub bytes_allocated: u64,
    pub bytes_freed: u64,
}
impl AllocTally {
    /// 区間の終わりに生きている量の増え（確保した大きさ − 解放した大きさ）。
    pub fn live_delta(&self) -> i64;
}

#[derive(Debug)]
pub struct AllocSite {
    pub size: usize,
    pub thread: String,
    pub backtrace: String,
}
```

- 前提: 各テストのバイナリが `#[global_allocator] static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();` を 1 度だけ宣言する（lib のテストは `lib.rs` に `#[cfg(test)]` 付きで、専用のバイナリは入口のファイルに）。宣言の無いバイナリで `begin` を呼ぶと、較正の確保（`Box::new` 1 つ）が 1 と数えられないことで気付いて panic する（空の緑を防ぐ）。
- 後に保つこと: 区間を閉じた後、数はそのまま変わらない（区間の外の確保は数に入らない）。
- 不変: 割り当て器は確保の結果（番地・失敗）を変えない。`realloc` は 1 回の `reallocs` と、大きさの差を `bytes_allocated`／`bytes_freed` に足す。

**State Management**
- 区間の状態はプロセスの原子の値、印はスレッドごとの値。区間をまたいで残す物は無い。
- 並べ方: `AllocSession` の錠で 1 つずつ。区間の中の確保は印のあるどのスレッドからでも数える。

**実装の注記**
- Integration: 割り当て器の宣言が在るバイナリのほかのテストは、区間が開かないので今と同じに動く（`send_timeout_tests.rs` の先例）。
- Validation（自己較正・`crates/alloc-count-kit/tests/alloc_count_test.rs`）: (1) 区間の中で `Box::new` 1 つ → `allocs == 1`、(2) 印の無いスレッドの確保 → 0、(3) 区間の外の確保 → 0、(4) 窓の中で起こしたアクター（`std::thread` と同じ形の引き継ぎを `tracing` の既定で再現）で 1 つ → 1、(5) 同じ本体を 2 回 → 同じ数、(6) `Box` を区間の中で確保して外で解放 → `live_delta` が大きさと一致。
- Risks: 印の付き方は `spawn_actor` の作り（受け手を据えてから区間を作る）に頼る。`areka-actor` の側に「窓の中で起こしたアクターが 1 つ確保すると 1 と数える」較正を置き、順が変わると赤になるようにする。

#### AllocGates

| 欄 | 中身 |
|---|---|
| 役 | 待機の毎フレームの 0 とトークの残骸 0 を数で固定し、摂動で較正する。直す前の振る舞いを固定する |
| 要件 | 5.1, 5.4, 5.5, 5.6, 6.5, 10.4, 10.5 |

**温まりと数え方（5.1・2.6）**
- 検体は emo2 の本物の定義（`surfaces.txt`）と本番の種（`seeded_rng(20_261_004)`）、時間の並びは既存の決定論テスト（`emo2_normal_ticks_match_head_shows_and_rng_calls`）と同じ 60 秒・33〜67 ms ごと・30 秒で `\1` を切り替える並び。
- 1 回目の並びを丸ごと回して温め、2 回目の同じ並びの**すべての刻み**を数える。刻みごとに区間を開いて閉じ、`assert_eq!(tally.allocs, 0)` と `assert_eq!(tally.reallocs, 0)` を数の 0 として書く。
- アクターのスレッドをまたぐ時は、刻みを送った後、アクターがその刻みを処理し終えたこと（出口に届いた印か、送った数だけ処理した数）を確かめてから区間を閉じる（区間の後の確保の取りこぼしを無くす）。
- 0 でない時は、同じ並びを `window_with_sites` で回し直し、初めの確保の場所を失敗の文に出す（直す所を名指す）。

**檻の一覧**

| 檻 | 置き場 | 数えるスレッド | 固定すること |
|---|---|---|---|
| seriko の刻み | `areka-seriko/src/looper_alloc_tests.rs`（lib） | テストのスレッド | `LoopRuntime::on_tick` の 2 回目の全刻み 0（コマが進む刻み・進まない刻み・抽選の境・まばたき・`\1` の切り替え） |
| seriko のアクター | `areka-seriko/tests/alloc_count.rs` | アクター | `spawn_seriko` の inbox を通る刻み 0 |
| 刻みの通り道 | `areka-runtime/tests/alloc_count.rs` | loop-ticker・アクター | `spawn_loop_ticker`＋`spawn_seriko`＋`PresentBridge` の刻み 0（実時間の 16 ms の格子・数は刻みの数に依らず 0） |
| 運び手 | `areka-actor/src/retained_tests.rs` | テストのスレッド・アクター | 温まりの後の送受 0 |
| コマの提示（UI 側） | `areka-emo-present/src/presenter/show_alloc_tests.rs`（実 GPU） | テストのスレッド | 温まりの後、コマが進むフレームの `apply_show` から wintf の描き直しまで 0（emo2 の検体のコマの並びの 2 回目） |
| 文字の提示 | `areka-emo-text/src/actor_present_alloc_tests.rs`（実 GPU） | テストのスレッド | 待機で面が残るフレーム 0・トーク中の文字が進まないフレーム 0（5.6） |
| wintf の系 | `wintf/tests/alloc_count.rs`・`wintf/tests/graphics/` の実 GPU の 1 本 | テストのスレッド | 装置なしの `try_tick_world` 0・描画の木が変わらないフレーム 0・tick の門の心拍のフレーム 0 |
| vblank | `wintf/src/runtime/tick_bridge_alloc_tests.rs` | テストのスレッド | `vsync_once` の 1 回分 0 |
| 相 | `areka-runtime/src/frame_alloc_tests.rs` | テストのスレッド | バルーンの見え方の相・`PresentCommand` の受け取り 0 |
| 系の全体 | `areka/src/runtime_tests/alloc_idle_tests.rs` | テストのスレッド・seriko のアクター | spine の足場で待機の並びの 2 回目 0。spine の足場が wintf の描画のスケジュールまで回すかを実装の初めに確かめて記録に書き、回さない部分はコマの提示・描画の木・文字の提示の実 GPU の檻で埋める |
| トークの残骸 | `areka/src/runtime_tests/alloc_talk_tests.rs` | テストのスレッド・seriko のアクター | 同じトークを 2 回。2 回目のトークの始めから表示の終わりまでを 1 つの区間にし、`assert_eq!(tally.live_delta(), 0)` |
| 高水位の残り | `areka/src/runtime_tests/alloc_talk_tests.rs` | テストのスレッド・seriko のアクター | 長いトーク（合図と行の多いもの）→ 短いトークと、短いトーク → 短いトークを、それぞれ同じ温まりの後に回し、短いトークの終わりに生きている量（区間の始めからの `live_delta` の累計）が 2 つで同じであること（長いトークの山が何も残さない） |

**較正（5.5・10.4）**
- 0 の檻のそれぞれに、同じ並びの 1 刻みに確保を 1 つ足す（テストの中の差し込み口で `Box::new` を 1 つ・印のあるスレッドで）と `allocs == 1` になり檻の判定が失敗する、という較正のテストを 1 本ずつ置く。アクターのスレッドを数える檻では、差し込みをアクターのスレッドで起こす（試験の足場の出口 `SurfaceOutput` の実装が、指定した刻みで 1 つ確保する。本番のコードに差し込み口は足さない）。
- 残骸の檻には、2 回目のトークの中で 1 つの確保を区間の外まで持ち越す（テストの中の置き場に入れる）と `live_delta` が 0 でなくなる較正を置く。高水位の檻には、トークの終わりの `shrink_to` を外す（試験の足場の切り替え）と長いトークの側の量が大きくなり赤になる較正を置く。
- 上限のある控え（字の幅の控え・MCP の記録の履歴）は、1 回目のトークで温まった後の 2 回目の区間では増えない（同じトークなので控えは当たる）。それでも増える控えがあれば、それは上限のある控えではない（残骸として直す）。区間を 2 回目に置くことで 10.5 を満たす。

**直す前の振る舞いの固定（6.5）**
- 触る経路に固定のテストが無いと分かったら、直しの前に、今の振る舞い（コマの時刻と順・当たりの結果・描画の読み戻し）を固定するテストを足してから直す。既存の檻（seriko の emo2 の決定論テスト・当たり判定のテスト・描画の読み戻し）を先に挙げ、足りない所だけ足す。

### 本番の直し（原因に依らず要る物）

#### RetainedChannel

| 欄 | 中身 |
|---|---|
| 役 | 送受の箱を使い回し、温まりの後は確保しない受け口 |
| 要件 | 5.1 |

**責務と決まり**
- 中身は `Arc<(Mutex<State<T>>, Condvar)>`。`State` は `VecDeque<T>` と、生きている送り口の数と、受け口が生きているか。`VecDeque` は伸びた容量を保つ（縮めない）。
- 振る舞いは std の `mpsc::channel` と同じ: 上限なし・送りは詰まらない・FIFO・送り口を全部捨てると受けは `Disconnected`・受け口を捨てると送りは `SendError`。誤りの型は std の `SendError`・`RecvError`・`RecvTimeoutError`・`TryRecvError` をそのまま使う（呼び手の型を変えない）。
- `spawn_actor_retained` は、スレッドの起こし方（名前・窓の引き継ぎ・区間・フック）を `spawn_actor` と共有し、inbox だけを容量を保つ受け口にする。
- 使うのは待機の毎フレームの通り道だけ（seriko の inbox・`PresentCommand`）。kanade・`areka-ghost`・`areka-mcp` の inbox は変えない。

##### Service Interface

```rust
pub fn retained_channel<T>() -> (RetainedSender<T>, RetainedReceiver<T>);

#[derive(Clone)]
pub struct RetainedSender<T> { /* 共有の状態 */ }
impl<T> RetainedSender<T> {
    pub fn send(&self, value: T) -> Result<(), std::sync::mpsc::SendError<T>>;
}

pub struct RetainedReceiver<T> { /* 共有の状態 */ }
impl<T> RetainedReceiver<T> {
    pub fn recv(&self) -> Result<T, std::sync::mpsc::RecvError>;
    pub fn recv_timeout(&self, timeout: std::time::Duration)
        -> Result<T, std::sync::mpsc::RecvTimeoutError>;
    pub fn try_recv(&self) -> Result<T, std::sync::mpsc::TryRecvError>;
}

pub fn spawn_actor_retained<M, F>(name: &str, body: F) -> (RetainedSender<M>, ActorHandle)
where
    M: Send + 'static,
    F: FnOnce(RetainedReceiver<M>) + Send + 'static;
```

- 後に保つこと: 積まれた数の高水位までの容量は再確保しない。送りは錠の中で `push_back` して 1 つ起こすだけ。
- 不変: 送った順に受ける。

**実装の注記**
- Integration: `SerikoSink` の送り口の型と `PresentBridge` の送り口・`FrameWiring` の受け口の型が替わる。`spawn_seriko` の戻りの形は変わらない。
- Validation: std の `mpsc` と同じ振る舞いのテスト（順・切断・時間切れ）と、温まりの後の送受の確保 0。
- 容量を返す口: `RetainedReceiver::release_burst()`。受け口の持ち主が、トークの終わり（合図の列の終わり）を知った時に呼び、トークの山で伸びた容量を返す（戻す時の確保はトークの間の一時の確保として許す・要件 10.3）。形は下の追補。

##### 追補: 2 本の列（定常の列とトークの列）

上の「責務と決まり」の `State` の `VecDeque<T>` 1 本と Service Interface を、次の形に置き換える。

```rust
impl<T> RetainedSender<T> {
    pub fn send(&self, value: T) -> Result<(), std::sync::mpsc::SendError<T>>;
    pub fn send_burst(&self, value: T) -> Result<(), std::sync::mpsc::SendError<T>>;
}

impl<T> RetainedReceiver<T> {
    pub fn capacity(&self) -> usize;
    pub fn burst_capacity(&self) -> usize;
    pub fn burst_taken(&self) -> u64;
    pub fn release_burst(&self);
}
```

- 受け口は列を 2 本持つ。**定常の列**（`send`）は待機の毎フレームの物を運び、伸びた容量を保つ。**トークの列**（`send_burst`）はトークの物を運び、受け口の持ち主が `release_burst` で容量を返す（列が空の時だけ返す。積み残しがあれば何もしない）。
- どちらの列の値にも送った順の通し番号を付け、受けは 2 本の先頭のうち番号の小さい方を取る。列をまたいでも送った順に受ける（不変「送った順に受ける」はそのまま）。
- 容量が伸びるのは積む時なので、どちらの列に積むかは送り手が積む時に決める。受ける側で「今の容量が待機の物か」を推し量らない。定常の列にはトークの物が積まれないので、その容量は待機の高水位のまま残る（測って持つ値は無い）。
- `capacity` は定常の列の容量、`burst_capacity` はトークの列の容量。`burst_taken` はトークの列から受けた通算の数（減らない）で、持ち主は取り出しの前後の差で「トークの物を取ったか」を知る。
- seriko の inbox: `SerikoSink` が送る合図・置き直しの知らせ・トークの終わり（`SerikoMsg::TalkEnded`。トークの物を送った複製が落ちる時に 1 回）はトークの列、刻み・窓の知らせ・差し替えの依頼などは定常の列に積む。受信ループは `TalkEnded` を受けた時に `release_burst` を呼ぶ（別のトークの物が積み残っていれば、そのトークの終わりで返る）。
- 表示の指令: seriko は合図と置き直しの知らせを捌く間に出る指令を `SurfaceOutput::send_talk` へ出し、`PresentBridge` はそれをトークの列へ積む。`send_talk` の既定は `send` と同じで、上書きしない出口ではトークの指令も定常の列に積まれる。取り出しの相（`run_drain_phase`）は取り出しの前後の `burst_taken` を比べ、トークの列から 1 つでも取ったフレームの終わりに `release_burst` を呼び、取り出しの作業の入れ物 5 つ（受けた物・残す物・後の表示の控え・当てる指令・表示した target）を待機の大きさへ戻す。取らなかったフレームでは、その時の容量を待機の大きさ（それまでの最大）として持つ。
- Validation: 列をまたぐ順、`burst_taken` の数え方、`release_burst` が空の時だけ返し定常の列の容量を変えないこと、長いトークの後に inbox の定常の列の容量が変わらずトークの列の容量が 0 であること、1 フレームの上限を越えるトークの山の後に取り出しの作業の入れ物が待機の大きさへ戻ること、同じ量を定常の列で送ると待機の大きさとして残ること（較正）。

#### SerikoIdleTick

| 欄 | 中身 |
|---|---|
| 役 | seriko の刻みを、温まりの後は確保せず、出す物の無い刻みでは何も作らずに抜ける作りにする |
| 要件 | 5.1, 5.2, 5.3, 6.1 |

**State Management**
- **舞台の答え（`stage_slots`）**: `ScopeStates` が答え（`Vec<(ActorKey, Slot, u32, bool)>`）と世代の数を持つ。apply・舞台の印・バルーンの変化で世代を進め、次に読む時に作り直す（作り直しは入れ物を `clear` して使い回す）。毎刻みは借りて読む。`BTreeSet<&ActorKey>` は作らない（scope の表の順で並べる）。
- **抽選の境**: 抽選に掛ける animation の並べ替えた表は、定義が入った時（apply）に 1 度だけ作って持つ。境の刻みはその表と今の表示の欄を読むだけ。
- **再生の欄**: `SlotPlayback` は空になっても消さず中身を空ける。まばたきのたびに表を作り直さない。
- **毎刻みの作業**: `playing_ids`・`due`・`next_starts`・部品の呼び出しの列は `LoopRuntime` が持つ作業の入れ物を `clear` して使う。
- **出口**: `on_tick` は指令を `Vec` で返さず、呼び手が渡す出口（`&mut impl FnMut(DisplayCommand)` か `SurfaceOutput`）へ直に出す。
- **早く抜ける**: 表示中の slot が無い、または期限の来た物も抽選の境も無い刻みは、何も作らずに抜ける。刻みの格子（16 ms）と抽選の境の取り方は変えない（刻みを飛ばすと乱数の引き方が変わりうるため）。
- **コマの写し**: コマが変わる刻みの `put_top` が `Arc::make_mut` で表を深く写すのは、受け手の控え（`areka-emo-present/src/cache.rs` の描く計画の控えが鍵として `PatternState` を持つ）と送った `PresentCommand` が同じ `Arc` を持ち続けるから。控えの鍵は内容の一致で引く必要があるので、受け手に持つのをやめさせる形は取らない。代わりに seriko の側に**コマの状態を内容で引く表**（同じ中身の `Arc<Tables>` を使い回す・`PatternInterner`）を持つ。次の状態は `LoopRuntime` が持つ作業の表に作り、同じ中身の `Arc` を表から引いて `PatternState` に据える。温まりの後は出る状態の組がみな表に在るので確保しない。表に上限は置かない（上限を超えた所で確保が始まると待機の 0 が崩れる）。表の大きさはシェルの定義が出しうる状態の組で決まり、シェルの差し替え（apply）で捨てる。組の数は `record.md` に書き、表の物が範囲の留め具になっていないかを `heap-map` で見る。留め具になっていれば原因しだいの直しの枠で扱う。
- **着せ替え**: `commit_pattern` の `Changed` で `BindSet` を写すのは、`BindSet` の `Arc<[u32]>` 化（PatternBindShare）で参照の数の写しになる。

**実装の注記**
- Integration: 指令の順と時刻は変えない（6.1）。emo2 の決定論テスト・`looper_*_tests.rs`・`tests/loop_integration.rs` を緑のまま保つ。
- Validation: AllocGates の「seriko の刻み」「seriko のアクター」。
- Risks: 世代の進め忘れで古い答えを読む。世代を進める所（apply・舞台の印・バルーンの変化）を 1 か所の関数に集め、そこを通らない書き換えをテストで見張る。

#### PatternBindShare

| 欄 | 中身 |
|---|---|
| 役 | コマと着せ替えの情報を、刻みの間に深く写さない形にする |
| 要件 | 5.3 |

- `BindSet(Vec<u32>)` → `BindSet(Arc<[u32]>)`。作るのは着せ替えが変わる時だけで、`Clone` は参照の数の足しだけ。公開の口（`from_ids`・読み口）の形は変えない。
- `PatternState` の `Arc<Tables>` は今のまま。深く写さないのは seriko の側のコマの状態を内容で引く表で達する（SerikoIdleTick）。emo-present の控え（`cache.rs`）の鍵の形は変えない。
- emo-present・seriko・runtime の使い手は `BindSet` の内側の型を見ない（読み口を通す）。

#### TextFrameIdle

| 欄 | 中身 |
|---|---|
| 役 | 文字の毎フレームの提示を、表示が変わらないフレームで仕事も確保もしない形にする |
| 要件 | 5.1, 5.2, 5.3, 5.6, 6.3 |

**State Management**
- **フレームの全体の鍵を先に**: 今の `FrameMemo` は場所ごとの物で `present_actor` の途中で引かれ、鍵にスクロール・原点・`\_l` の手動の位置を含まない。当たった後もスクロールの判定・印の出し入れ・`render_styled`・`present_markers` は毎フレーム回るので、`FrameMemo` だけで頭から抜けると描画が変わる（6.3）。そこで、フレームの全体が前と同じことを示す鍵 `FrameWholeKey` を明示して持つ。中身は場所ごとの `FrameKey` の並び・解決済みの文字の設定・スクロールの状態・出す印・拡大率と原点・装置の世代・片付けの残り（消す面の数）。`present_frame` は初めにこの鍵を前のフレームの鍵と比べ（比べは借用・鍵は持ち主の欄に上書きして持つので確保しない）、同じなら作業の入れ物も引く鍵も作らずに抜ける（待機で面が残る間と、トーク中の文字が進まないフレーム）。
- **門の見張り**: 試験の足場で、門を通した答え（描いた面と印）と、門を外して全部回した答えを毎フレーム比べるテストを置く（鍵の欄の漏れで描画が変わるのを捕まえる）。
- **当たらないフレーム**: `places`・`boxes`・`presented`・`placed_markers`・`overhangs`・`gone`・装飾の `runs`／`underlines`／`ids` は、アクターの状態が持つ作業の入れ物を `clear` して使う。
- **写しを軽く**: `GlyphRunContent.glyphs` を `Arc<[PositionedGlyph]>` にし、組み上げの時に 1 度作る。`LineKey` は中身を `Arc` で持ち、比べは借用で行う。`line_text` は行の字を借りて返す。行の絵の控え（`LineLayoutStore`）を引く鍵は借用で比べる。`ResolvedFont` は `Arc` で共有する。
- **文字が 1 つ進むフレーム**: 伸びる最後の行を記録し直す（`dots`・`tiles`・CommandList・タイルの `CreateBitmap`）のは一時の確保として許す（5.6）。その時の作業の物はトークの持ち主が持ち、トークの終わりに返す（TalkLifetimeOwnership）。
- 描画は D2D のまま（GPU）。

**実装の注記**
- Integration: `actor_frame_memo_tests.rs`・`actor_runtime_frame_tests.rs`・描画の読み戻しのテストを緑のまま保つ（6.3）。純粋層の一覧（`PURE_SOURCES`／`SOURCES_OUTSIDE_THE_PURE_SCAN`）に新しいファイルを載せる。
- Risks: `draw_metrics.rs`（字の幅の控え）は持ち場の外。台本が届いた時の組み上げ（`advance_styled` の `font_key`）は 5.6 で許すので触らない。原因の調べでそこが段に効くと分かった時だけ「持ち場の外との順の合わせ」の手順に乗せる。

#### PresenterFrameIdle

| 欄 | 中身 |
|---|---|
| 役 | コマが進むフレームの UI 側の提示（`apply_show` → 描く計画 → wintf の描き直しの依頼）を、温まりの後は確保しない形にする |
| 要件 | 5.1, 5.3, 6.1, 6.3 |

- 作業の入れ物は presenter が持ち、`clear` して使い回す。描く計画の控え（`cache.rs`・鍵は `PatternState`）が当たるコマは、計画を作らずに控えから借りる。
- 既存の `FrameBudget` の 0 の檻（名を付けた発生点）は残す。発生点の外の確保（bevy の内部・作業の入れ物・写し）は AllocGates の「コマの提示（UI 側）」で数える。
- Validation: presenter の既存のテスト（`snapshot_tests.rs`・`timing_tests.rs`・`transition_record_tests.rs` ほか）を緑のまま、AllocGates の「コマの提示（UI 側）」で 0。

#### DrawTreeIdle

| 欄 | 中身 |
|---|---|
| 役 | wintf の毎フレームの系を、変わらないフレームでは巡らず、巡る時も確保しない形にする |
| 要件 | 5.1, 5.2, 6.2, 6.3 |

**State Management**
- **変化の門**: `update_draw_trees` は、描画の木に関わる追加・削除・`Changed` の検知と `needs_rebuild` が 0 なら、木を巡らず `run_round` を回さずに抜ける。tick の門の心拍で回るフレームも同じ門を通る（門そのものは変えない）。門の判定は bevy の変化の検知（既存の `Changed<…>`／`RemovedComponents`）で行い、比べるための写しを持たない。
- **巡る時の入れ物**: `written`／`seen`（`HashSet`）・`decide()` の `vec![false; n]`・`host_visited`・`segments`／`autos` は `Local` の入れ物を `clear` して使う。`*autos = seen` は入れ替え（`std::mem::swap` と `clear`）にする。
- **QueryState の持ち越し**: 毎フレームの `world.query()`（`transfer_buffers_to_world`・`tooltip_frame` の `decide`・`apply_window_band`、毎フレーム通るなら `sticky_follow`・`balloon_visibility_phase` の 2 か所）は `with_cached_query` に替える。
- **入力の段**: `dispatch_pointer_events` の `targets`・`build_bubble_path` の列は `Local` の入れ物へ。`resolve_inherited_brushes` は継ぐ物が変わったフレームだけ回し、作業の表は `Local` の入れ物へ。
- **当たり判定**: 名前つきの当たりの名前を `Arc<str>` で持ち、当たるたびに名前を写さない（公開の型が変わる）。
- 描く呼び出しの門（`Changed<SurfaceGraphicsDirty>`）は今のまま。

**実装の注記**
- Integration: 当たり判定・クリック透過のテスト（6.2）、描画の木の実 GPU のテストと合成の答えの画素のテスト（6.3）を緑のまま保つ。
- Risks: 変化の門の見落とし（変わったのに巡らない）。門を通らずに木を書き換える経路を、門の前後で木の答えが同じことを確かめるテストで見張る（全部巡った答えと門を通した答えを毎フレーム比べる試験の足場）。

#### BalloonVisibilityIdle

| 欄 | 中身 |
|---|---|
| 役 | バルーンの見え方の相を、入力が変わらないフレームで仕事も確保もしない形にする |
| 要件 | 5.1, 5.2, 5.3 |

- scope ごとの `ActorKey` は scope が足された時に 1 度作り、相の状態に持つ（毎フレームの `ActorKey::from(scope.to_string())` をやめる）。
- `scopes`・`actors`・`boxes`・`box_scopes`・`observed` は、scope の表か表示の状態が変わったフレームだけ作り直し、作り直す時は相の状態が持つ入れ物を使い回す。
- 毎フレーム通る `world.query()` は `with_cached_query` へ。
- Validation: `balloon_visibility_phase_*_tests.rs` を緑のまま、AllocGates の「相」で 0。

#### TalkLifetimeOwnership

| 欄 | 中身 |
|---|---|
| 役 | トークだけの物の持ち主と返し時を決め、トークをまたいで残る物を無くす |
| 要件 | 10.1, 10.2, 10.3, 10.5 |

**State Management（規則）**
- **トークの持ち主**: 合図の写し（dola の `CuePlayer` が受け手ごとに配る合図・`EmoTextSink::preview` の先読み）・文字送りの作業の入れ物・組み上げの途中の物は、トークの寿命の持ち主（トークごとに作られて捨てられる物: sakura の per-talk の再生・dola のトークの `CuePlayer`・emo-text のトークの組み上げの状態）の欄に置く。合図の列が終わった時（トークの終わり）に持ち主ごと捨てる。
- **残してよい物**: 画面に出ている物を描くのに要る物（`TextLayerState` の見えている行・見えている行の絵の控え・面）。次のトークの物に置き換わった時に返す（置き換えは代入で、前の物は捨てられる）。
- **大きさがトークの中身で決まる物**: 運び手の容量（トークの合図の山で伸びる）と、文字の作業の入れ物（トークの行の数で伸びる）は、トークの終わりに待機の大きさへ戻す。運び手はトークの物をトークの列に積み、列の容量ごと返す（「RetainedChannel」の追補）。文字の作業の入れ物は `shrink_to`・捨てて作り直す。戻す時の確保はトークの間の一時の確保として許す（10.3）。
- **大きさがシェルと scope で決まる物**: seriko・wintf・バルーンの見え方・コマの提示の作業の入れ物は、長く生きる持ち主が持ち続ける（大きさはシェルの定義と scope の数で決まり、トークでは伸びない）。
- **上限のある控え**: 字の幅の控え・MCP の記録の履歴は残骸に数えない（別の spec が上限を持つ）。
- **守り方**: AllocGates の「トークの残骸」（同じトークを 2 回・2 回目の区間の `live_delta == 0`）と「高水位の残り」（長いトーク → 短いトークと、短いトーク → 短いトークで、短いトークの後に生きている量が同じ）。

**実装の注記**
- Risks: トークの持ち主の欄へ移すと、今は長く生きる持ち主にある作業の入れ物（文字送りの入れ物）がトークごとに作られ捨てられる。トークの間の確保は許される（10.3）。待機の毎フレームには乗らない（5.6 で文字が進むフレームは許される）。線引きは上の 2 つ（トークの中身で決まる物／シェルと scope で決まる物）。

### 原因しだいの直し

#### CauseFixSlot

| 欄 | 中身 |
|---|---|
| 役 | 要件 3 の調べで段の原因と分かった経路にだけ、作りの直しを足す枠 |
| 要件 | 3.4, 4.1 |

- 枠に入る直しは、調べの記録（`record.md`）に「どの段の・どの留め具の・どの経路を取り除くか」を書いてから入れる。確保の回数を割合で減らすだけの直しは入れない。
- 今の事実から見える候補（どれを入れるかは調べで決める・入れる時は設計の追記として `record.md` に書く）:

| 候補 | 効く形 | 中身 | 触る所 |
|---|---|---|---|
| 長命の物の確保の時点を分ける | 手がかり 1（短命の嵐の中の長命の塊が範囲を留める） | 長く生きる物（トークごとの文字の絵の控え・行の絵の控え・合図の列）を、短命の確保と混ざらない時点（トークの始め）にまとめて確保する | 当たった経路の持ち主 |
| 合図を共有で配る | 合図の写しが留め具になる時 | `CuePlayer::step` と `register_sink` は合図を `Arc` で配り、`EmoTextSink::preview` は借りて読む | `dola/src/cue/runtime.rs`・`dola/src/cue/sink.rs`・`areka-emo-text/src/sink.rs`（dola の公開の API） |
| vblank の待ち方 | `DwmFlush` の中の `dwmapi.dll` の確保が留め具・嵐の元の時 | areka が `DwmFlush` を呼ぶ回数・呼び方・待ち方を変える（vblank の時刻の取り方とコマの時刻を変えない範囲・6.1）。新しい Windows の API の面を足す時は、面を挙げて開発者に諮る | `wintf/src/runtime/tick_bridge.rs` |
| D2D の効果の控え | present のたびに作る効果が留め具の時 | 効果を装置ごとに 1 度作って持つ（描画は GPU のまま） | `wintf/src/ecs/graphics/composite.rs`・`color_effects.rs` |

- 段が外の部品の自分のスレッドの確保だけにあると番地の事実で分かった時は、直さずに根拠を `record.md` に書いて開発者へ報告し、閉じ方を委ねる（3.4）。OS のヒープの設定や本番の割り当て器の差し替えは提案しない。

### 手順

#### InvestigationProcedure

| 欄 | 中身 |
|---|---|
| 役 | 調べ・走り・記録・締め切り・仲介役の扱いを決める |
| 要件 | 3.1–3.6, 4.2–4.6, 7.1–7.3, 8.1–8.7, 9.1–9.4 |

##### Batch / Job Contract

- **基準（3.6）**: 今の `main` の release の実行体で `heap-trace.ps1 -Broker -OutDir <worktree>\target\perf\idle-alloc-churn\heap-base` を既定の窓（10 分後・20 分）で取り、`heap-map` で読む。`heap-4` の数は基準に使わない。同じ実行体で 1 時間の走り（`invoke-perf-run.ps1 -Profile hour`＋`idle-breakdown.py`）を `hour-base` として取る。
- **記録の正本** `results/record.md` の節:
  1. 走りの一覧（名前・実行体の sha256・`git_head`・未コミットのファイルの数・窓・失った buffer と event の数・機械全体の CPU の平均）（3.5・8.4）
  2. 段ごとの説明（時刻・範囲・留め具の経路と大きさと寿命・帰し方）（3.1）
  3. 手がかり 1・2 の当たり外れ（どちらでもない形ならその形）（3.2）
  4. 経路の 3 種の分け（3.3）と、外だけの時の報告（3.4）
  5. 直しの一覧（どの段のどの留め具を取り除くか・どの部品の直しか）（4.1）
  6. 直しの前後の比べ（areka に帰す段の数・Extents の並び・`mem verdict`・`judge.txt` の `steady_idle_cpu_mean_pct` と機械全体の CPU の平均＝参考）（4.2・4.3・4.6・7.1・7.2）
- **走りのフォルダ** `results/<run>/`: `heap-map-*.txt`・`run-meta.txt` の写し・`judge.txt`・`idle-breakdown` の `mem` の行。ETL と areka の走りの根は作業木の `target\` の下だけ（8.5）。
- **判定**:
  - 「段が消えた」＝判定の窓（10 分後・20 分）の記録で `areka_steps=0`（4.2）。
  - 1 時間の走りで `mem verdict` が `settled`（4.3）。`rising` なら残る段を `heap-map` で追い、直しを続ける（4.4）。`inconclusive` はその走りを判定に使わず、理由を `record.md` に書いて走り直す（4.5）。
  - 完了の根拠は「直しの前後の記録の比べ」と「`settled`」の 2 つだけ。確保の回数の割合は根拠にしない（4.6）。
- **回し方**:
  - 毎回の確かめは AllocGates のテストと短い窓（`-TraceMinutes` を短く）の記録。1 時間の走りは基準と直しの後の判定だけ（8.1）。
  - 走りは机・伝言・画面の帯なしで並走させる。静かな机は取らず、CPU を比べるためだけの A→B→A→B の走りは回さない（7.3）。CPU の数は参考で、採否に使わない（7.2）。
  - 走りや長いテストの間は待たずに、次の直しの実装とレビューを並べて進める（8.2）。
  - 2026-12-08 07:30 までは、測る → 当てる → 直すを繰り返す。根拠がそろっても時刻までは残る段と確保を追う（8.3）。過ぎたら新しい案を考え始めない。考え始めていた案は実装と調べ（記録・数えるテスト・要るなら 1 時間の走り）まで終える（8.6）。それでも根拠がそろわなければ閉じずに、残る段と原因の見立てを開発者へ報告する（8.7）。
- **仲介役（9）**: 記録は仲介役を通して昇格なしで取る（9.1）。この spec の途中では外す案を出さない（9.2）。`/kiro-complete` の報告で、メインの作業コピーを最新に取り込んでから管理者の PowerShell で打つ形のコマンド `pwsh -NoProfile -File C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1 -Uninstall` を渡す（9.3）。作業木の道の道具は使わない（9.4）。

## Data Models

### Domain Model

- **ヒープの地図**（道具の中だけ）: 確定した範囲（番地・大きさ・確定の時刻・「前から」か）と、生きている塊（番地・大きさ・スレッド・確保の時刻・経路）。段は確定の足しのまとまりで、範囲の集まりと、範囲に置かれた塊（`occupants`）と、留め具（`pins`）を持つ。
- **確保の数**（テストの中だけ）: `AllocTally`（区間ごとの値）。区間をまたいで残る物は無い。
- **待機の経路の状態**（本番）: 持ち主が持つ答え（`stage_slots` の答え・抽選の表・scope ごとの `ActorKey`）と、その古さを見る世代の数。作業の入れ物は持ち主の欄で、表示の状態で大きさの上限がある。
- **トークの寿命の物**（本番）: トークの持ち主の欄。合図の列が終わると捨てる。

### Data Contracts & Integration

- `PresentCommand` の中身と順は変えない。`BindSet` の内側の型は `Arc<[u32]>` になるが、読み口は同じ。
- 当たり判定の名前の型（wintf の公開の型）は `Arc<str>` になる（Revalidation Triggers）。
- `heap-map` の書き出しのファイルは UTF-8 の文字で、並びは時刻・番地・経路の名前で決める（同じ入力から同じバイト）。

## Error Handling

### Error Strategy

- **道具**: 記録が足りない（欠けた出来事・失った数）時は、部分の結果を出さず、終了コード 4 で欠けの種類と数を要約の行に出す。xperf が非 0 なら 1。引数・置き場の不正は 3。端末の文は ASCII。
- **数える仕掛け**: 割り当て器は確保の結果を変えない（`System` の答えをそのまま返す）。宣言の無いバイナリでの `begin`・区間の入れ子は panic（テストの誤りとして早く落とす）。
- **運び手**: std の誤りの型で返す。切断は今の `send_tick` と同じく `debug!` で観測して戻る（止める時の期待事象）。
- **本番の直し**: 誤りの経路を足さない。答えの古さ（世代の数の進め忘れ）はテストで見張る。

### Monitoring

- 本番のログの語彙は変えない。新しい毎フレームの `info!` は足さない（待機の毎フレームの経路で記録の確保を起こさないため）。
- 調べの観測は `heap-map` の書き出しと `record.md`。

## Testing Strategy

- **単体（道具）**: `heap-map.py --selftest` — 段のある見本の出力のバイトの再現（範囲・留め具 1・`areka` に帰す）、段の無い見本で `steps=0`、`HeapExtend` の欠けで終了コード 4 と `missing=HeapExtend`、失った event 1 で `lost_events=1`、留め具に `HeapFree` を足す摂動で `unpinned` に変わること。
- **単体（仕掛け）**: `alloc-count-kit/tests/alloc_count_test.rs` — 区間の中の 1 つの確保が 1、印の無いスレッドと区間の外が 0、窓の中で起こした子のスレッドの確保が 1、同じ本体 2 回で同じ数、`live_delta` が残した大きさと一致。
- **単体（運び手）**: `areka-actor/src/retained_tests.rs` — std の `mpsc` と同じ順・切断・時間切れ・`try_recv`、温まりの後の送受の確保 0、`spawn_actor_retained` が窓を子へ引き継ぐ（印の較正）。
- **結合（0 の檻）**: AllocGates の表の 10 本。どれも 2 回目の並びの全刻みで `allocs == 0`・`reallocs == 0` を数の 0 で書き、1 刻みに確保を 1 つ足す較正で赤になることを確かめる。実 GPU の檻（文字の提示・描画の木）は実のハードウェア GPU で回す（WARP にしない）。
- **結合（残骸の檻）**: 同じトークを 2 回、2 回目の区間の `live_delta == 0`。1 つ持ち越す較正で赤。
- **見た目を変えない（6.1–6.4）**: seriko の emo2 の決定論テスト（コマの時刻・順・乱数の呼び出しの数）、当たり判定とクリック透過のテスト、描画の読み戻しのテストを直しの前後で緑のまま。触る経路に固定が無い時は直しの前に足す（6.5）。全体テスト（`tools/test-all.ps1`）で確かめる。
- **実機（調べ）**: ヒープの記録（基準・繰り返しの短い窓・判定の窓）と 1 時間の走り（基準・直しの後）。判定は `heap-map` の `areka_steps` と `mem verdict`。

## Performance & Scalability

- 目標: 待機の毎フレームの Rust の確保 0（温まりの後）、判定の窓で areka に帰す段 0、1 時間の `mem verdict` が `settled`。
- 待機の CPU は参考の記録だけ（`steady_idle_cpu_mean_pct`・機械全体の CPU の平均）。確保が減った結果として下がるのは構わない。
- `heap-map` は ETL を 1 回だけ読む。記号つきの読みの時間は未測定で、長ければ繰り返しは短い窓で回す。

## 持ち場の外との順の合わせ

| 所 | 持ち場 | この設計で要るか | 要る時の扱い |
|---|---|---|---|
| `areka-input/src/balloon_wheel.rs:45` の `world.query()` | 割り込みの spec（`areka-input`） | 毎フレーム通ると確かめた時だけ | `with_cached_query` へ替える 1 か所の直し。この spec を優先し、持ち場の spec へ伝言で順を合わせる（割り込みの側が譲る） |
| `areka-emo-text/src/draw_metrics.rs` | `dwrite-metrics-cache-cap` | 要らない（台本が届いた時の組み上げは 5.6 で許す） | 調べで段に効くと分かった時だけ伝言で順を合わせる |
| `areka-ghost`（`spawn_loop_ticker`） | 割り込みの spec | 要らない（運び手は seriko の側で替え、ticker はクロージャのまま） | — |
| kanade・`areka-mcp`・`consumer_ledger.rs`・`areka-session` の `roots/`・`boot_resolve.rs`・`log_history.rs` | 各 spec | 要らない | — |
| `areka-actor`（約束の一覧の外） | 共有の機構 | 足すだけ（`spawn_actor_retained`・`retained_channel`）。`spawn_actor` は変えない | kanade・`areka-ghost`・`areka-mcp` の inbox は変わらないので伝言は要らない |
| `Cargo.lock` | ウェーブの約束 ⑸（触る spec は 0） | `alloc-count-kit` の行だけ変わる | 同じウェーブのほかの 5 本は触らないので衝突しない。共有の覚え書きで知らせる |

## 設計の議論で決めたこと（2026-12-07）

1. **数える仕掛けの置き場**: テスト専用の新しいクレート `alloc-count-kit` に置く（名前を中身に合わせる）。`Cargo.lock` はこの spec の新しいクレートの行だけ変わる（要件 2.5 を「外のクレートを足さない」に改めた）。
2. **刻みの通り道**: 容量を保つ受け口（`RetainedChannel`）で seriko の inbox と `PresentCommand` の箱を替える。seriko が自分で刻む形は取らない（刻みと合図の順を組み直し、乱数を引く時点が変わりうる）。
3. **道具の決め**: Extents は「確定の足し − 返しの引き」の累計（`heap-4` の 11 点の再現で較正し、合わなければ `CommittedSpace` の差の式へ）。5 秒以内に続く足しを 1 つの段。留め具に `areka` か `areka-called` が 1 つでもあれば areka に帰す（留め具 0 は最も埋まっていた時点の塊で帰し `unpinned`）。記号は `xperf -symbols` で 1 回読む。繰り返しの短い窓は 6 分。
4. **トークの山で伸びた容量**: 大きさがトークの中身で決まる物（運び手の容量・文字の作業の入れ物）はトークの終わりに待機の大きさへ戻す。シェルと scope で決まる物は持ち続ける。檻に「高水位の残り」（長いトーク → 短いトーク／短いトーク → 短いトーク）を足す。
5. **コマの状態の表の上限**: 置かない。組の数を記録に書き、留め具になっていないかを `heap-map` で見る。
6. **wintf の公開の型**: 当たり判定の名前を `Arc<str>` にし、wintf の版は次のリリースで上げる。

危うさ:
- 段の原因が外の部品の自分のスレッドだけにある筋（同じヒープを分け合っている）。その時は 3.4 の報告に回る。
- 1 時間の走りの判定は機械の CPU の揺れの影響を受ける（`inconclusive` は走り直す）。
- 変化の門の見落とし（変わったのに巡らない）は描画の誤りになる。全部巡った答えとの比べで見張る。
