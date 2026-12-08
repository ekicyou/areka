# ギャップ分析: idle-alloc-churn

> 2026-12-07・ブランチ `claude/kiro-start-idle-alloc-churn-a252d7`（HEAD 8d2e11409＝`main` の 8dfc7a88b の上に spec の初期化だけ）で読んだ。コードの位置は設計・実装の着手時に今の `main` で引き直すこと。
> 方針: 案と事実を並べ、決めは要件・設計の議論に渡す。推す理由に作業の量（タスクやテストの数）は使わない。

## 分析の要約

- **道具（要件 1）は今の記録で作れる。** `heap-4` の ETL（`target\perf\idle-memory-growth\heap-4\heap.etl`・3.7 GB・この作業木に残っている）を `xperf -a dumper` で読むと、`HeapAlloc`（番地・大きさ・LFH かどうか）・`HeapFree`・`HeapRealloc`・`HeapExtend`（番地・確定した大きさ）・`HeapCommit`・LFH の区画（subsegment）の出来事が時刻つきで出て、確保には呼び出しの経路が付く。Extents が 92 → 524 KB に上がった 2〜4 分目を含む範囲には `HeapExtend` 14 件・`HeapCommit` 14 件があった。番地の地図を時刻順に組み直すのに要る出来事はそろっている。足りないのは、出来事を流し読みして地図を組み、段ごとに塊を並べる読み手（今は無い）と、経路の記号の解き方。
- **段の元の大きな候補は「同じヒープを areka と OS の部品が分け合っている」こと。** Rust の `System` の確保はプロセスの既定のヒープへ行き、D2D・DWrite・GPU のドライバ・`dwmapi.dll` も同じヒープを使う（`heap-4` の Extents 1,276 KB は全部 1 つのヒープ `0x292d0370000` のもの）。areka の manifest に `heapType` は無く、NT ヒープ＋LFH で動いている。段が「areka の短命の確保の嵐」と「外の部品の長命の塊」の混ざりで起きているなら、要件 3.3・3.4 の分け方と要件 5.7 の「外の確保」の扱いが効いてくる。
- **待機の毎フレームの経路は、今も複数のスレッドで確保している。** 確かめた主なもの:
  - seriko: `stage_slots` の `BTreeSet`・`Vec`（毎刻み）。
  - 文字: `present_frame` の作業の `Vec`、`line_text` の `String`、`LineKey::new` が `ResidentContent` を深く写す。トークが終わった後も、面が残っていれば毎フレーム起きる。
  - wintf: `update_draw_trees` の `HashSet` と `run_round` の作業の `Vec`、`transfer_buffers_to_world` の `world.query`。
  - areka-runtime: `run_balloon_visibility_phase` が scope ごとに `ActorKey::from(scope.to_string())` を作る。
  - アクターの受け口: std の `mpsc::channel` は 31 通ごとに塊を確保する。
  - vblank のスレッド: `DwmFlush` の中で `dwmapi.dll` が確保する（20.7 分で 150,514 回）。

  直す形は、写す物を軽くする（`Arc`・`Copy`・借用）、持ち主が作業の入れ物を持つ、変わらない刻みでは仕事をしない、の 3 つで、どれも既存の型（`with_cached_query`・thread_local の入れ物・`FrameBudget`）がある。
- **確保を数える仕掛け（要件 2）の先例はある。** `crates/areka-shiori-host-ipc/src/send_timeout_tests.rs` が lib のテストのバイナリに `#[global_allocator]` を置いている（見張るのは解放だけ）。一方、`areka-emo-compose`・`areka-emo-present` の注記は「プロセス全体を汚す」として退けている。数える専用の結合テスト（`tests/*.rs` は別のバイナリ）なら注記の理由に当たらない。ただし seriko の `LoopRuntime` は `pub(crate)` で、公開の口（`spawn_seriko`）では刻みが別のスレッドで回るので、「どのスレッドを数えるか」を設計で決める必要がある。
- **ウェーブの約束で止まる所は少ない。** 見つかった衝突の候補は 3 つ:
  - `areka-input` の `balloon_wheel.rs:45` の `world.query`。毎フレーム通るかは未確認。
  - 字の幅の控え（`draw_metrics.rs`）の `advance_styled` の `font_key`。台本が届いた時だけ通る。
  - アクターの受け口の作り（`areka-actor`）。持ち場の外だが、kanade・`areka-ghost`・`areka-mcp` も使う。

  `Cargo.lock` は、新しいクレートを足すか、path の dev 依存の線を足すと変わる。

---

## 1. 現状の調べ

### 1.1 ヒープの記録の道具と、記録に入っている出来事

| 物 | 置き場 | 今できること | 足りないこと |
|---|---|---|---|
| 記録を取る | `tools/perf/heap-trace.ps1 -Broker`（383 行）・仲介役 `heap-trace-broker.ps1`（カーネル `PROC_THREAD+LOADER+VIRT_ALLOC`・`-stackwalk VirtualAlloc`、ヒープ `-heap -Pids <pid> -stackwalk HeapAlloc+HeapRealloc`） | 昇格なしで 20 分の窓の ETL を取る。`-SelfTest` 18 件 | 窓の長さ・始まりは固定（定常の始まり + 10 分から 20 分）。`-OutDir` の既定は `idle-memory-growth\heap-1`。この spec の置き場に合わせた引数で呼ぶ必要がある |
| 読む | README §20 の手書きの `xperf -a heap -stacks so`・`-range`・`-totals`。`heap-extents.txt` は `-range 0 T` を 2 分ごとに回した結果 | 経路ごとの残り・回数・窓の全体の Extents | 段を経路に分けられない（要件 1 の動機）。読む道具はスクリプトになっていない |
| 判定 | `tools/perf/idle-breakdown.py`（`mem` の行）・`idle_memory.py`（`mem verdict`。`settled` の式は `latter_slope <= slope_max and diff <= diff_max`） | 1 時間の走りの判定 | 変えない（要件の Adjacent） |
| 自分の検査 | `idle-breakdown.py --selftest`（`idle_breakdown_selftest.py`・`idle_memory_selftest.py`）・`heap-trace.ps1 -SelfTest` | 単独では回せる | **全体テストの段に入っていない。** `tools/perf/perf-loop.ps1` の `SELFTEST_TOOLS`（段 `perf loop selftest`）に無く、`tools/test-all.ps1` からも呼ばれない。要件 1.7 の「全体テストの段で回る」は新しく結線が要る |

`xperf -a dumper` で `heap-4` の ETL を読んで確かめたこと（`-add_fieldnames` の頭の行と数え上げ）:

- 出来事の形（頭の行のまま）:
  - `HeapAlloc`: TimeStamp, Process, ThreadID, HeapHandle, Address, Size, Source（例: `LOWFRAG`＝LFH）
  - `HeapFree`: …, HeapHandle, Address, Source
  - `HeapRealloc`: …, NewAddress, OldAddress, NewSize, OldSize, Source
  - `HeapExtend`: …, HeapHandle, Address, CommittedSize, FreeSpace, CommittedSpace, ReservedSpace, NoOfUCR, AllocatedSize
  - `HeapContract`: …, DeCommitAddr, DeCommitSize, …
  - `HeapCommit`／`HeapDecommit`: …, Block, Size, Caller
  - `HeapSubsegmentInit`／`HeapSubsegmentAlloc`／`HeapSubsegmentFree`／`SubsegmentAllocCache`／`SubsegmentFreeCache`／`HeapSubsegmentActivated`: …, SubSegment, SubSegSize／BlockSize, …
  - `HeapRangeReserve`／`HeapRangeRelease`（segment heap 用の形）
  - `Stack`: TimeStamp, ThreadID, 段の番号, 番地, `image!番地`（記号は `-symbols` なしでは解けない）
- 2〜4 分 10 秒（`-range 120000000 250000000`）の数:
  - 確保と解放: `HeapAlloc` 455,874・`HeapFree` 455,277・`HeapRealloc` 19,111
  - 広がりと確定: `HeapExtend` 14・`HeapCommit` 14・`HeapContract` 0・`HeapDecommit` 0
  - LFH の区画: `HeapSubsegmentInit` 1,139・`HeapSubsegmentActivated` 4,208・`SubsegmentAllocCache` 1,079・`SubsegmentFreeCache` 1,077・`HeapSubsegmentAlloc` 95・`HeapSubsegmentFree` 69
  - 同じ窓の `heap-extents.txt` は T=2 で 92 KB、T=4 で 524 KB。
- `VirtualAlloc` 544,564・`VirtualFree` 251,469 は機械全体の出来事（カーネルの記録）。areka の pid で絞って読む必要がある。
- 費用: 0.1 秒の範囲を書き出すだけで 56 秒かかった（`-range` を付けても ETL の全体を読む）。2 分 10 秒の範囲を流し読み（標準出力をパイプで受けた）しても 10 分の上限の内に終わった。20 分の窓を全部書き出すと、確保 386 万件に経路の行が付くので、数 GB〜十数 GB の文字になる見込み（**未測定**）。
- ヒープは 2 つ（`heap-4/heap-totals.txt`）。`0x292d0370000` が確保 3,588,127 回と Extents 1,276 KB の全部を持ち、`0x292d1e50000` は Extents 0。`crates/areka/areka.manifest` に `heapType` が無いので NT ヒープ＋LFH（Source の `LOWFRAG` と合う）。Rust の `System` の確保は `GetProcessHeap()` に行くので、大きい方がプロセスの既定のヒープで、D2D・DWrite・ドライバ・`dwmapi.dll` の確保と同じヒープを分け合っていると読める（**番地で確かめるのは道具の仕事**）。

読み: 要件 1.1〜1.3 の「番地の地図を時刻順に組み直し、新しく確定した領域に置かれた塊と経路・寿命を挙げる」は、`HeapExtend`／`HeapCommit` の番地と大きさ、LFH の区画の番地、`HeapAlloc`／`HeapFree` の番地を突き合わせれば組める。LFH の小さい塊は区画（subsegment）の中に置かれ、区画は後ろのヒープから切り出される。そのため「領域を返せなくしている塊」の判定は 2 段になる。区画の中の生きている塊が区画を返せなくし、区画が確定した領域を返せなくする。

### 1.2 確保を数える仕掛けの先例と退けた注記

| 物 | 置き場 | 中身 |
|---|---|---|
| 解放の見張り | `crates/areka-shiori-host-ipc/src/send_timeout_tests.rs:140-156`（`lib.rs:459` の `mod send_timeout_tests`） | lib のテストのバイナリに `#[global_allocator] static ALLOC: WatchingAlloc`。`System` へ渡し、見張る番地の解放だけを `AtomicUsize`／`AtomicBool` で記録。見張る試験どうしは `Mutex` で並べない。**同じクレートのほかのテストもこの割り当て器の下で動いている先例** |
| 容量不変の assert | `crates/areka-emo-compose/src/golden_tests_determinism_budget_tests.rs:65` | `#[global_allocator]` は「プロセス全体を汚染し既存テストを不安定化しうる」ので採らず、先頭ポインタと容量が変わらないことで再確保なしを示す |
| 確保の発生点を名前で数える | `crates/areka-emo-present/src/presenter/budget.rs:15`（`FrameBudget`） | 同じ理由で `#[global_allocator]` を採らず、発生点（`AllocSite::Plan`）ごとに数える |
| 数を持つ統計 | `areka-emo-text` の `DrawStats`（`viewbox_draw.rs:79-90`・`line_records`・`line_layout_creations`）・`segment.rs` の `SEGMENTED_CHARS` | 確保ではなく仕事の回数 |

読み:

- 要件 2 の「1 刻みの確保の数を数で言う」には、発生点ごとの数え（`FrameBudget` 型）では足りない。発生点の外の確保（`BTreeSet` の節・`String`・bevy の内部）が数に入らないから。`#[global_allocator]` を数える側に置くしかない。
- 退けた注記の理由（汚染・不安定化）は、数える割り当て器を「区間を開いた、測る対象のスレッドだけ数える」形にし、数える専用のテストのバイナリ（`tests/*.rs`）に置けば当たらない。`send_timeout_tests.rs` は、lib のテストのバイナリに置いてもほかのテストが動いている実例でもある。
- スレッドで分けるには、割り当て器の中で読むスレッドごとの旗が要る。`thread_local!` を `const` で初期化した `Cell<bool>`／`Cell<u64>` なら確保をしない。設計で確かめる（下の Research Needed）。

### 1.3 待機の毎フレームの経路（スレッドごとの地図）

待機の毎フレームの仕事は、少なくとも次のスレッドに分かれる。

| スレッド | 起こし手 | 毎刻みの仕事 |
|---|---|---|
| loop-ticker（`areka-ghost` の `spawn_loop_ticker`・`ticker.rs:295`・16 ms） | 時計 | クロージャで `SerikoSink::send_tick`（`areka-seriko/src/actor.rs:201`）→ std の `mpsc` |
| seriko のアクター | inbox | `LoopRuntime::on_tick`（`looper.rs`）→ 変わった時だけ `PresentCommand` を `mpsc` で送る |
| UI スレッド | vblank の知らせ＋tick の門（`wintf/src/ecs/world/tick_gate.rs`・心拍 30 フレーム・起動から 600 フレームは全走） | `try_tick_world`（13 本のスケジュール・全部 `SingleThreadedExecutor`・`wintf/src/ecs/world/mod.rs:185`）。その中で areka-runtime の相・emo-text の `present_frame` |
| vblank（`wintf/src/runtime/tick_bridge.rs:164-175`） | `DwmFlush` | 毎 vblank に `DwmFlush` |
| ドライバの自分のスレッド | GPU のドライバ | areka の外（`igd10umt64xe.dll > kernel32.dll` 62,593 回） |

`heap-4` の上位（直しの前の数。`heap-4` の後に 4 つの直しが入った）と、今のコードで残っている確保:

| 経路 | heap-4 の回数 | 今のコードで残る確保（場所） | 起きる刻み | 写している物 |
|---|---|---|---|---|
| seriko `LoopRuntime::on_tick` | 312,064 | ①`stage_slots`（`state.rs:744-762`）の `BTreeSet<&ActorKey>` と出力の `Vec`。`looper.rs:623` で毎刻み無条件に呼ぶ<br>②抽選の境の刻み（約 1 秒に 1 回）: `shown_slots`（`state.rs:677`）・`anims: Vec<&LoopAnimation>` を集めて並べ替え（`looper.rs:698-700`）<br>③再生のある間（まばたきなど）: `playing_ids` の `Vec`（`looper_calls.rs:209`・`looper.rs:389`）、`fire_top_triggers` の `due`（`looper_trigger.rs:118`）、`next_starts` の `Vec`（`trigger.rs:124-139`）、`run_part_calls`・`fire_part_triggers` の `Vec`<br>④コマが変わる刻み: `put_top` の `Arc::make_mut` が `PatternState` の表 4 本（`BTreeMap`）を深く写す（`pattern.rs:283-291`）。`commit_pattern` の `Changed` で `BindSet`（`Vec<u32>`）を写す（`state.rs:621`）<br>⑤`SlotPlayback` が空になると消し（`looper.rs:458-461`）、次のまばたきで `HashMap` を作り直す | ①は毎刻み<br>②は抽選の境<br>③④⑤はアニメの間 | ①は刻みの間に変わらない（apply・stage の印・バルーンの変化でだけ変わる）<br>②の表は読むだけ |
| seriko `ScopeStates::stage_slots` | 232,833 | 上の① | 毎刻み | 同上 |
| wintf `update_draw_trees` | 209,468 | `written`／`seen` の `HashSet`（`systems.rs:254-255`。`*autos = seen` で毎フレーム作り直して古いのを捨てる・`:302`・`:399`）<br>`run_round` の `decide()` の `vec![false; n]`（`promotion_round.rs:230`）<br>`drawn()` の `host_visited`（`:169`・`:430`）<br>`segments`／`autos`（`:170-187`） | 毎フレーム（木の作り直しが無くても `run_round` は回る・`needs_rebuild` は `systems.rs:161-168`） | 作業の入れ物 |
| bevy `FilteredAccess`・`fixedbitset` | 97,968・106,132 | 毎フレームの `world.query()`: `transfer_buffers_to_world`（`wintf/src/ecs/pointer/buffers.rs:229-233`）・`tooltip_frame` の `decide`（`tooltip/system.rs:80-81`）・`apply_window_band`（`window/window_band.rs:119-120`。`areka-placement/src/spawn.rs:718-725` が FrameFinalize に登録）<br>毎フレームかは未確認: `areka-placement/src/follow/sticky_follow.rs:66`・`areka-runtime/src/balloon_visibility_phase.rs:481/494`・`areka-input/src/balloon_wheel.rs:45` | 毎フレーム | `QueryState` の組み直し。`with_cached_query`（`wintf/src/ecs/common/cached_query.rs`）で直せる型 |
| 当たり判定 | （heap-4 で上位から消えた） | `HitTestMode::NamedRegions` が当たるたびに `region_name.to_string()`（`hit_test/mod.rs:451`）。`hit_test_in_window` は直後に捨てる（`:491`） | カーソルが窓の上にある間 | 名前の写し |
| 入力の段 | — | `dispatch_pointer_events` の `targets`（`pointer/dispatch/mod.rs:210`）・`build_bubble_path` の `vec![start]`（`:117-120`）<br>`resolve_inherited_brushes` の `pending`・`HashMap`（`graphics/systems/brushes.rs:25-31`。`BrushInherit` の物が在る間） | カーソルが窓の上にある間／毎フレーム | 作業の入れ物 |
| emo-text `present_frame` | 18,857 | 表示に変わりが無い（FrameMemo が当たる）フレームでも次を作る:<br>・`places`・`boxes`・`presented` の `Vec`（`actor_present.rs:90,97,101`）<br>・`placed_markers`（`actor_scroll.rs:161`）<br>・`overhangs`（`viewbox_draw_render.rs:77`）<br>・`gone`（`viewbox_draw_nodes.rs:68`） | トークが終わった後も、面が残っていれば毎フレーム | 作業の入れ物 |
| emo-text `line_text`・`line_layout_for` | 37,623・37,623 | 行ごとに `String` を作る（`inline_marker.rs:78-80`）。`line_styles` の `runs`・`underlines`・`ids`（`viewbox_draw_decoration.rs:124-153`）。`LineLayoutStore` は文字で比べて作り直さない（`draw_line_store.rs:173-179`）が、引く鍵を毎回作る | 同上 | 引くためだけの鍵 |
| emo-text の canvas の写し | 33,079（7.8 MB） | `collect_lines`（`viewbox_diff.rs:100-124`）が行ごとに `LineKey::new`（`:48-58`）を作り、`resident.content.clone()` で `GlyphRunContent.glyphs: Vec<PositionedGlyph>`（`canvas.rs:157-162`）を深く写す。`viewbox_draw_nodes.rs:130` でもう一度写す | 同上 | 読むだけの字の並び（`PositionedGlyph.text` は既に `Arc<str>`・`layout.rs:288`） |
| emo-text の文字送りのフレーム | `render_styled` 29,746・`CreateBitmap` 19,656 | 文字が 1 つ進むたびに、伸びる最後の行を記録し直す。`dots`・`tiles`・CommandList・タイルごとの `CreateBitmap`（`viewbox_draw_record.rs:163-246`）・`resolved.clone()`（`actor_present.rs:491`・`ResolvedFont` は `String` と `Vec<String>` を持つ） | トークの文字送りの間 | 要件 5.6 の範囲（下の OQ 2） |
| budouy `parse_boundaries_from_chars` | 29,951 | 字が届くたびに開いた区切りの末尾を解き直す（`segment.rs:292-302`）。フレームごとではない | 合図が届くたび | — |
| dola `CueCommand`・`Value` の写し | 45,846・75,492 | `CuePlayer::step`（`dola/src/cue/runtime.rs:205-211`）が届けた合図ごとに受け手の数だけ `sink.emit(cue.clone())`。`register_sink`（`:160-171`）がトークの始めに残りの合図を全部受け手ごとに写す。`EmoTextSink::preview` がさらに `upcoming.to_vec()`（`areka-emo-text/src/sink.rs:152`）<br>`tick` は毎フレーム（`areka-sakura/src/drive.rs:343`）だが、`Idle` では確保しない | トークの始めと合図が届くたび | 読むだけの合図（`Text(String)`・`Custom{command: String, params: DynamicValue}`・`Choice{Vec<String>}`） |
| areka-runtime `run_balloon_visibility_phase` | 25,261 | `scopes` の `Vec`（`balloon_visibility_phase.rs:95`）・`actors` と scope ごとの `ActorKey::from(scope.to_string())`（`:266-269`）・`boxes`（`:410-426`）・`box_scopes`（`:271`）・`observed` の `BTreeMap`（`:281`） | 毎フレーム | 刻みの間に変わらない鍵 |
| `SurfaceComposite::present` | 45,506 | `present_image`（`color_effects.rs:12`）が present のたびに D2D の効果を作る（`composite.rs:454` に自分で手抜きと書いてある） | 面を描き直す時だけ（`Changed<SurfaceGraphicsDirty>`） | — |
| `get_overhang_metrics` | 57,878（42.9 MB） | wintf のフレームからは呼ばない。`draw_line_store.rs:241/261`（行の絵の控えが外れた時）と `draw_metrics.rs:498`（控えあり） | 行の作り直し・トーク | — |
| `dwmapi.dll`（areka のフレーム無し） | 150,514 | vblank のスレッドの `DwmFlush` の中（1 vblank に約 2 回） | 毎 vblank | OS の部品の確保。呼ぶのは areka |
| アクターの受け口 | （集計に出ない） | `areka-actor/src/spawn.rs:80` の inbox は `std::sync::mpsc::channel`（無制限の連結の形）。31 通ごとに塊を確保して、読み終えたら解放する。seriko の刻み（16 ms）なら約 0.5 秒に 1 回 | 毎刻み（31 回に 1 回） | — |

「変わらないフレームでは仕事をしない」（要件 5.2）の今の姿:

- wintf の tick の門は、旗も期限も無ければ tick ごと飛ばす。ただし 30 フレームに 1 回の心拍と、起動から 600 フレームは全部回す。
- 描く呼び出しは既に変わった時だけ（`mark_dirty_surfaces` の `Changed<…>`・`graphics/systems/surface.rs:30-63`、`render_surface` の `Changed<SurfaceGraphicsDirty>`）。
- `update_draw_trees` は、作り直しが要らなくても木を全部辿り、`run_round` を回す（`systems.rs:315-317` の `continue` は書き込みだけを飛ばす）。
- seriko に刻みの丸ごとの早抜けは無い（スロットごとの早抜けは `looper.rs:646-649`・`794-806`）。
- emo-text は FrameMemo が当たっても、上の作業の `Vec` と鍵を作る。

### 1.4 決定論テストの足場

| 系 | テスト | GPU | 確保の数を数える足場になるか |
|---|---|---|---|
| seriko | `crates/areka-seriko/src/looper_parts_emo2_tests.rs`<br>・`emo2_normal_ticks_match_head_shows_and_rng_calls`（`:106`）: emo2 の本物の `surfaces.txt`・本番の `seeded_rng(20_261_004)`・60 秒・33〜67 ms ごと・30 秒で `\1` を 10→2200<br>・`emo2_part_lottery_after_stalled_ticks_is_one_extra_draw_and_at_most_80ms`（`:299`）<br>ほかに `looper_tests.rs`（13）・`looper_progress_tests.rs`・`looper_blink_tests.rs`・`looper_test_support.rs::shell_runtime`・結合 `tests/loop_integration.rs` | 不要 | 最有力。ただし `LoopRuntime` は `pub(crate)` で、直に回せるのは lib のテストのバイナリの中だけ。公開の口 `spawn_seriko` では刻みがアクターのスレッドで回る |
| wintf | `crates/wintf/tests/ecs/world_lifecycle_test.rs`（装置なしで `try_tick_world`）・`src/ecs/graphics/visual/systems_tests.rs`（`EcsWorld::new`） | 不要 | 結合テストのバイナリで UI スレッド＝テストのスレッドとして数えられる |
| wintf の描画の木 | `tests/graphics/draw_tree_systems_test.rs` | 実 GPU（`GraphicsCore::new()`） | 実 GPU の決まり（WARP にしない）に従う |
| areka-runtime | `frame_test_support.rs`（`single_threaded_schedule`・`:605`）・`balloon_visibility_phase_*_tests.rs`（頭なしの `EmoPresenter`） | 不要 | lib のテストのバイナリ（`tests/` は無い） |
| emo-text | `actor_frame_memo_tests.rs`（`frame_rebuilds`）・`actor_runtime_frame_tests.rs` ほか `present_frame` を呼ぶもの | 実 GPU（`actor_test_support.rs:263`） | 実 GPU の結合テストとして数えることはできる |
| dola | `crates/dola/tests/cue/runtime_test_*`（broadcast・preview） | 不要 | 合図の写しの数を数えられる |

---

## 2. 要件と資産の対応表

| 要件 | 使える資産 | ギャップ | 印 |
|---|---|---|---|
| 1.1 番地の地図を時刻順に組む | ETL の出来事（1.1 の表）・`xperf -a dumper` | 読み手が無い。全部を書き出すと量が多い（数 GB 以上） | Missing／Research Needed（費用・記号） |
| 1.2 段ごとに領域と塊・経路・寿命 | `HeapExtend`・`HeapCommit`・LFH の区画の出来事、確保の `Stack` | LFH の区画と後ろのヒープの 2 段の対応づけ。`HeapExtend` の `Address`／`CommittedSize` と `HeapCommit` の `Block`／`Size` の意味の確かめ | Missing／Research Needed |
| 1.3 返せなくしている塊を経路ごとにまとめる | `-a heap -stacks` の経路の名前の付け方（`heap-alloc-count.txt` の「最も内側の areka.exe のフレーム」） | 記号の解き方（`-symbols` は遅い） | Missing／Research Needed |
| 1.4 `heap-extents.txt` と同じ区切り | `heap-3`・`heap-4` の結果と ETL（この作業木の `target\` に残っている） | xperf の「Extents」の正確な定義を道具で写す必要（`HeapExtend` の和か、`CommittedSpace` の差か）。`heap-4` の T=2〜21 の数を再現できれば較正になる | Unknown |
| 1.5 欠けた出来事・失った数で失敗 | `xperf -a tracestats`（heap-3 の `tracestats.txt`） | 判定の実装 | Missing |
| 1.6 端末へは ASCII の数行 | 道具の慣わし（`HEAP-TRACE RESULT` 行） | — | — |
| 1.7 自己較正を全体テストで回す | `perf-loop.ps1` の `SELFTEST_TOOLS`（段 `perf loop selftest`）・python の `--selftest` の型 | 結線が無い（`idle-breakdown.py --selftest`・`heap-trace.ps1 -SelfTest` も今は全体テストの外）。見本の小さな記録（dumper の書き出しの断片）を作る | Missing |
| 2.1 テストのバイナリの中だけ | `send_timeout_tests.rs` の `#[global_allocator]` | 置き場（lib のテストか、専用の `tests/*.rs` か）。複数のクレートで使うときの共有の仕方（下の 3.2） | Constraint（`Cargo.lock`） |
| 2.2〜2.4 区間・スレッドで分ける | — | 割り当て器の中のスレッドの旗。seriko の公開の口では刻みがアクターのスレッドで回る | Missing |
| 2.6 何度回しても同じ数 | seriko の emo2 の種固定の検体 | 初回の遅延の初期化（`OnceLock`・`thread_local` の遅い初期化・`HashMap` の `RandomState`）が区間に入らない温まりの取り方 | Unknown |
| 3.1〜3.3 段の原因の記録 | 道具（要件 1）・`record.md` の書き方の型 | 道具ができるまで取れない | 要件 1 待ち |
| 3.6 今の `main` で基準を取り直す | `heap-trace.ps1 -Broker`（仲介役は入ったまま） | 置き場の引数（`-OutDir` を spec の名前に） | — |
| 4.1 作りで取り除く | 1.3 の表の候補 | 原因が決まるまで、どれが段を生むかは分からない | 要件 3 待ち |
| 4.3〜4.5 1 時間の走りと `mem verdict` | `invoke-perf-run.ps1 -Profile hour`・`idle-breakdown.py run` | — | — |
| 5.1 温まりの後の 1 刻み 0 | 1.3 の表 | 残る確保が複数のスレッド・複数のクレートにある。std の `mpsc` の塊の確保も 0 の妨げになる | Missing／Constraint |
| 5.2 変わらないフレームは仕事をしない | tick の門・`Changed<…>` | `update_draw_trees` の木の巡りと `run_round`、emo-text の FrameMemo が当たった時の作業 | Missing |
| 5.3 変わらない情報を深く写さない | `ActorKey = Arc<str>`・`PatternState` の `Arc` の共有（e0ade572b）・`PositionedGlyph.text: Arc<str>` | `LineKey` の `glyphs`・`CueCommand`・`BindSet`・`ResolvedFont`・`ActorKey::from(scope.to_string())` | Missing |
| 5.4〜5.5 0 を数で固定・摂動で較正 | — | 数える仕掛けができてから | 要件 2 待ち |
| 5.6 トーク表示中の毎フレームの 0 | FrameMemo・`DrawStats` | 文字送りのフレームは行の記録をし直す（`CreateBitmap` を含む）。「組み上がった文字の表示を進める毎フレームの経路」に文字送りのフレームが入るかで、範囲が大きく変わる（OQ 2） | Unknown |
| 5.7 外の確保を数の外に | — | `DwmFlush` の中の `dwmapi.dll` の確保を外と見るか（呼ぶのは areka） | Unknown（議題） |
| 6.1〜6.5 見た目を変えない | seriko の emo2 の決定論テスト・当たり判定・描画の読み戻しのテスト | 触る経路に固定のテストがあるかは、触る所が決まってから確かめる | — |
| 7.1〜7.3 CPU を悪くしない | `perf-compare.py`（判定は `ADOPTED`／`NO_DIFF`／`WORSE`）・`judge-perf.py` の `steady_idle_cpu_mean_pct` | — | — |
| 8.4〜8.5 走りの記録・置き場 | `invoke-perf-run.ps1` の `run-meta.txt`（sha256・`git_head`・未コミット数・CPU の平均） | — | — |
| 9 仲介役 | `heap-trace-broker-install.ps1 -Uninstall` | — | — |

---

## 3. 実装の取り方の案

### 3.1 ヒープの記録を読む道具（要件 1）

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| **T-A 既存の集計を組み合わせる** | `xperf -a heap -range` を段の前後で細かく回し、`-lifetime`（窓の終わりまで生きる塊）と `-size` で絞る。番地は見ない | 新しい読み手が小さい。記号は xperf が解く | 要件 1.1（番地の地図）と 1.2（新しく確定した領域に置かれた塊）を満たさない。段の時点に確保された物と、段で確定した領域に置かれた物を区別できない |
| **T-B dumper を流し読みする新しい読み手**（python の標準ライブラリだけ・`tools/perf/` の下） | `xperf -i heap.etl -a dumper [-symbols]` の標準出力を 1 回だけ流し読みし、ヒープの広がり（`HeapExtend`／`HeapCommit`）・LFH の区画・生きている塊の番地の表を時刻順に保つ。Extents が増えた時点ごとに、その領域に重なる塊と区画を、経路・確保の時刻・解放の時刻で挙げる | 要件 1.1〜1.5 をそのまま満たせる。道具の慣わし（python・`--selftest`・ASCII の要約）に合う。依存を足さない | 文字の量が多く、読む時間が長い（未測定）。経路の記号を解く方法を決める必要がある |
| **T-C 2 段の読み**（T-B の変形） | 1 段目は記号なしの dumper（速い）で地図を組み、段に効いている塊の経路の番地だけを集める。2 段目でその番地だけを記号に解く。解き方は、`xperf -a heap -stacks` の出力と経路の番地を突き合わせるか、`dbghelp.dll`（OS に付いてくる）を PowerShell から呼ぶ | 記号を解く量が段に効く塊の分だけで済む | 解き方の 2 本目の仕組みが増える。`dbghelp` を呼ぶなら `unsafe` の境（PowerShell の P/Invoke）の扱いが要る |

周りの決め:

- 範囲の切り方: 全部を 1 回で読むか、段の近くだけを `-range` で読むか。段の前に確保された長命の塊を見落とさないには、窓の始めから読む必要がある。
- `-a dumper` は `-range` を付けても ETL の全体を読む（0.1 秒の範囲に 56 秒）。何度も読むより、1 回で全部を流す方が安い見込み。
- 見本: 要件 1.7 の自己較正は、dumper の書き出しの断片（数十行）を見本として持てる。段のある記録と段の無い記録の 2 つ。

### 3.2 テストの中で確保を数える仕掛け（要件 2）

| 案 | 置き場 | 良い点 | 弱い点 |
|---|---|---|---|
| **C-A 数える専用の結合テストのバイナリ**（`crates/<crate>/tests/alloc_*.rs`） | その中に `#[global_allocator]`（`System` へ渡し、区間が開いていて旗の立ったスレッドだけ数える） | 退けた注記の理由（ほかのテストを汚す）に当たらない。`Cargo.lock` は変わらない | 公開の口しか使えない。seriko は `spawn_seriko` しか無く、刻みはアクターのスレッドで回るので、そのスレッドで旗を立てる手段が要る（スレッドの名前で見分ける・公開の試験用の口を足すなど）。UI スレッドの系（wintf）は結合テストで直に回せる |
| **C-B lib のテストのバイナリに置く**（`send_timeout_tests.rs` と同じ形） | `#[cfg(test)]` の中の `#[global_allocator]` | `pub(crate)` の `LoopRuntime::on_tick` を直に、テストのスレッドで回せる | 同じクレートのほかのテストも全部この割り当て器の下で動く（区間の外は `System` へ渡すだけなので振る舞いは同じだが、注記の理由に正面から答える必要がある） |
| **C-C 容量不変・発生点の名前で数える（今の型の延長）** | `FrameBudget` 型 | 新しい割り当て器が要らない | 発生点の外の確保（`BTreeSet` の節・bevy の内部・`String`）が数に入らず、要件 2.2（回数と大きさの合計）と要件 5.4（数の 0）を満たさない |

周りの決め:

- **複数のクレートで共有する形**:
  - 新しいワークスペースのクレートを足すと `Cargo.lock` が変わる（ワークスペースのクレートも `Cargo.lock` に載る）。
  - 既にあるクレートへ path の dev 依存の線を足しても、`Cargo.lock` の依存の並びが変わる。`tech.md:80` の `log-capture-kit` の例は「新しいクレートは増えない」と書くが、`Cargo.lock` のバイトは変わる。要件 2.5 の「`Cargo.lock` を変えない」をどちらの意味で読むかを決める必要がある。
  - 線を足さずに共有するなら、次の 3 つ:
    - (a) 使うクレートごとに書く。
    - (b) 1 つのファイルを `#[path = …]` で読み込む（`crates/areka/examples/emo-present.rs` に先例）。
    - (c) seriko・emo-text・runtime・wintf・emo-compose・emo-present が既に dev 依存に持つ `log-capture-kit` に入れる。ただし名前と中身が合わなくなる（名前の決まりに反する）。
- **スレッドの旗**: 割り当て器の中で `thread_local!` を読む。`const` 初期化の `Cell` は確保をしない見込みだが、Windows の MSVC の上で確かめる（Research Needed）。
- **温まり**: 区間の前に遅延の初期化を済ませる（OQ 6）。

### 3.3 段の原因を取り除く直し（要件 3〜5）

原因は要件 3 の調べで決まる。今の事実から見える形を 3 つ並べる。

| 案 | 中身 | 効く形 | 弱い点 |
|---|---|---|---|
| **F-A 毎フレームの経路の確保を 0 にする（作りで）** | 1.3 の表の残りを、写す物を軽くする・持ち主が入れ物を持つ・変わらない刻みは仕事をしないで消す。例:<br>・seriko: `stage_slots` を世代の数で控える<br>・`LineKey` を借用で比べるか `glyphs` を `Arc<[PositionedGlyph]>` にする<br>・`CueCommand` を `Arc` で共有する<br>・`balloon_visibility` の `ActorKey` を scope ごとに控える<br>・`update_draw_trees` の `HashSet` を持ち越し、木が変わらなければ `run_round` を回さない<br>・毎フレームの `world.query()` を `with_cached_query` にする<br>・アクターの受け口を確保しない形にする | 段の元が「短命の確保の嵐の中に長命の塊が混ざる」（brief の手がかり 1）なら、嵐そのものが無くなる。要件 5 はどちらにせよ要る | 段の元が外の部品の長命の塊だけなら、0 にしても段が残りうる。触るクレートが多い（seriko・emo-text・dola・areka-runtime・wintf・areka-actor） |
| **F-B 長命の物の確保の時と場所を分ける** | 長く生きる物（トークごとの文字の絵の控え・行の絵の控え・合図の列など）を、短命の確保と混ざらない時点（トークの始め）にまとめて確保し、毎フレームの確保の間に挟まらないようにする | 手がかり 1 の形に直接効く | 本番の確保の仕組みは変えない決まり（Out of scope）。areka の中の「確保の時点」をそろえるだけで足りるかは、道具の結果次第 |
| **F-C 外の部品の確保を呼ぶ回数を減らす** | `DwmFlush` を vblank ごとに呼ぶ作りを、確保をしない待ち方に替える（候補: `DCompositionWaitForCompositorClock`・`IDXGIOutput::WaitForVBlank`）。D2D の効果を present ごとに作る（`composite.rs:454`）のを控える | `dwmapi.dll` の確保（20.7 分で 150,514 回）は同じヒープに混ざるので、areka が呼ぶ回数を減らせば嵐が減る | 待ち方を替えると vblank の時刻の取り方が変わる（要件 6.1 のコマの時刻と、`windows-rs-migration` との順に注意）。待ち方ごとに確保をするかは未確認 |

組み合わせ（C 案＝F-A＋F-B／F-C を原因に合わせて選ぶ）が自然。

- F-A は要件 5 で必ず要る。
- F-B と F-C は、要件 3 の調べで当たった形にだけ足す。

---

## 4. ウェーブの約束との突き合わせ

| 持ち場（触らない） | この spec の直しで要りうる所 | 見立て |
|---|---|---|
| `areka-session/src/log_history.rs` | 毎フレームの経路から呼ばれない（トークごと・上限あり） | 要らない |
| 字の幅の控え（`areka-emo-text/src/draw_metrics.rs`） | `advance_styled`（`:404-412`）が字ごとに `look.font_key()` を作る（`FontNames` を持つ）。台本が届いて組み上げる時だけ通る。`measure`（`:319-334`）は当たれば確保しない | 要件 5.6 を「台本が届いた時の処理は確保してよい」で閉じるなら要らない。組み上げの確保まで追うなら要る（**旗**） |
| kanade・`areka-ghost` | loop-ticker（`areka-ghost/src/ticker.rs`）のクロージャと `recv_timeout` は確保しない見込み。tick を運ぶ通り道は `SerikoSink`（`areka-seriko`） | 要らない見込み |
| `areka-input` | `balloon_wheel.rs:45` の `world.query`（毎フレーム通るかは未確認）。`char_watch.rs`・`balloon_exit.rs`・`shell_box_handler.rs` は既に `with_cached_query` | 毎フレームなら要る（**旗**）。要件の Adjacent の取り決め（この spec を優先・持ち場の spec が譲る）に従って伝言で順を合わせる |
| `consumer_ledger.rs`・`areka-mcp`・`areka-session` の `roots/`・`boot_resolve.rs` | 毎フレームの経路に現れない | 要らない |
| `areka-actor`（持ち場の外） | inbox が std の `mpsc::channel`（31 通ごとに確保）。確保しない形（容量のある `sync_channel` など）に替えると、kanade・`areka-ghost`・`areka-mcp` のアクターの振る舞い（送り手が詰まりうる）も変わる | ファイルは持ち場の外だが、振る舞いが割り込みの 3 本に及ぶ（**旗**）。替えずに、毎刻みの tick を通り道から外す形（共有の時刻＋起こすだけの知らせ）もある |
| `Cargo.lock` | 新しいクレート・path の dev 依存の線 | 3.2 の (a)〜(c) なら変わらない |

---

## 5. 規模と危うさ

- **規模: L（1〜2 週）。**
  - 新しい読み手（番地の地図・LFH の 2 段・記号）と、テストの割り当て器を作る。
  - その後、seriko・emo-text・dola・areka-runtime・wintf の毎フレームの経路を作りで直し、測る → 当てる → 直すを繰り返す。
- **危うさ: 高。**
  - 段の原因はまだ分かっていない。外の部品（ドライバ・`dwmapi.dll`・D2D）がプロセスの既定のヒープを分け合っているので、areka の確保を 0 にしても段が残る筋がある（要件 3.4 の枝）。
  - 1 時間の走りの判定は機械の CPU の揺れの影響を受ける（`hour-after-1〜3` で機械の CPU の平均が 21.47・5.10・12.19 %）。
  - 道具の読む時間（数 GB の文字）が、繰り返しの速さを縛りうる。

---

## 6. 設計への申し送り

### 6.1 議題（要件・設計の議論で決める）

1. **道具の作り**: T-A／T-B／T-C のどれか。記号の解き方（`-symbols` で全部・番地だけ後で解く・`dbghelp`）。読む範囲（窓の全部を 1 回で流す・段の近くだけ）。
2. **数える仕掛けの置き場と共有**:
   - 置き場: C-A（専用の結合テスト）か C-B（lib のテスト）か。
   - 複数のクレートでの共有: (a) 書き写す・(b) `#[path]`・(c) `log-capture-kit` に入れる。
   - 要件 2.5 の「`Cargo.lock` を変えない」の読み方（新しいクレートを足さない、か、バイトを変えない、か）。
3. **数えるスレッドの見分け方**: seriko のアクターのスレッド（公開の口では別のスレッド）を数えるのか、`LoopRuntime` をテストのスレッドで直に回すのか。UI スレッド・seriko・vblank のどこまでを「系の 1 刻み」に含めるか。
4. **要件 5.1 の「毎フレームの経路」の境**:
   - std の `mpsc` の 31 通ごとの確保を 0 の内に数えるか。数えるなら、アクターの受け口（`areka-actor`）を替えるか、tick を通り道から外すか。
   - vblank のスレッドの `DwmFlush` の中の `dwmapi.dll` の確保を、要件 5.7 の「外」とするか、areka が呼ぶ回数の問題とするか（F-C）。
5. **要件 5.2 の範囲**: `update_draw_trees` の木の巡り・`run_round`、emo-text の FrameMemo が当たった時の作業、seriko の丸ごとの早抜けを「仕事をしない」に含めるか。tick の門の心拍（30 フレームごと）で回る刻みも 0 の対象か。
6. **要件 5.6 の範囲**（OQ 2 と同じ）: 文字送りのフレーム（伸びる行の記録し直し・`CreateBitmap`）を「組み上がった文字の表示を進める毎フレームの経路」に入れるか。
7. **段が外の部品だけにあった時の閉じ方**（OQ 4）: F-C（areka が外の部品を呼ぶ回数・呼び方を替える）を「作りで取り除く」に入れてよいか。
8. **`areka-input`・`draw_metrics.rs`・`areka-actor` に触る必要が出た時の順の合わせ方**（4 の旗の 3 件）。
9. **LFH の区画に areka と外の部品の塊が混ざった時の帰し方**（7 の 5）: 段を「areka の持つ経路」に帰すか「外」に帰すかの決まり。
10. **数える仕掛けが見る確保の範囲**: Rust の `#[global_allocator]` は Rust の確保だけを見る（外の部品が `HeapAlloc` を直に呼ぶ確保は見えない）。外の部品の確保はヒープの記録で見る、という分担を前提に数の範囲を組む。

要件の議論での扱い（2026-12-07）: 1・2・3・8・9・10 は設計の段で決める（議題 2 の置き場は要件では「ほかのテストの振る舞いを変えない」だけを決め、lib のテストか `tests/*.rs` かは設計で選ぶ）。4〜7 は要件の議論の議題に回した。

### 6.2 Research Needed（設計の段で調べる）

- xperf の「Extents KB」「Out Ext KB」の正確な定義（`HeapExtend` の `CommittedSize` の和か、`CommittedSpace` の差か、`HeapCommit` を含むか）。`heap-4` の `heap-extents.txt` の 11 点を読み手で再現して較正する。
- `HeapExtend` の `Address` と `HeapCommit` の `Block` の関係、LFH の区画（`HeapSubsegmentInit` の `SubSegment`・`BlockSize`・`BlockCount`）と後ろのヒープの塊の対応。
- 20 分の窓の dumper の書き出しの量と時間（記号あり／なし）。
- 割り当て器の中の `thread_local!`（`const` 初期化の `Cell`）が Windows の MSVC で確保しないこと。
- `DwmFlush` に替わる待ち方が確保をするか、vblank の時刻の取り方を保てるか（F-C を取る場合だけ）。
- 毎フレーム通るかが未確認の `world.query()`: `areka-placement/src/follow/sticky_follow.rs:66`・`areka-runtime/src/balloon_visibility_phase.rs:481/494`・`areka-input/src/balloon_wheel.rs:45`。

---

## 7. 要件の OPEN QUESTIONS にかかわる事実

1. **締め切り（要件 8.3）**: コードから言えることは無い。危うさが高い（5 の節）ので、時刻までに `settled` にならない場合の報告の形を決めておく価値がある。
2. **トーク表示中の確保 0 の範囲（要件 5.6）**: 文字送りのフレームは、伸びる最後の行の記録し直し（`dots`・`tiles`・CommandList・タイルごとの `CreateBitmap`・`resolved.clone()`）を毎回行う。BudouX の区切りは字が届くたび（フレームごとではない）。文字が進まない静かなフレームでも、作業の `Vec`・`line_text`・`LineKey` の深い写しが起きる。
   - 「組み上がった文字の表示を進める経路」に文字送りのフレームを含めると、行の絵の作り方（タイルとビットマップ）に手が入る。
   - 含めず「文字が進まないフレームを 0」とするなら、作業の入れ物と鍵の写しを直すだけで届く。
3. **CPU の比べ方（要件 7.2）**: `perf-compare.py` の判定語は `ADOPTED`／`NO_DIFF`／`WORSE`。差の帯の中で副指標だけが悪くなっても、安全側に倒して `WORSE` と出す（`perf-compare.py:29-36`）。仮定の「`WORSE` でないこと」はこの語でそのまま書ける。
4. **段が外の部品だけにあった時（要件 3.4）**: 外の部品と areka は同じヒープを分け合っている（1.1 の節）。`heap-4` の上位には、areka が呼ぶ外の部品の確保（`DwmFlush` の中の `dwmapi.dll` 150,514 回・D2D の `CreateBitmap`・`EndDraw`）と、ドライバの自分のスレッド（62,593 回）がある。前者は areka の呼び方で変わりうる（F-C）。「外だけ」と「areka が外を呼んでいる」を分けて書けるようにしておくと、閉じ方の議論がしやすい。
5. **「段が消えた」の基準（要件 4.2）**: `heap-4` の Extents は 2 分目 92 KB → 4 分目 524 KB と、窓の始め近くでも段がある。記録は定常の始まり（起動 + 60 秒）から 10 分後に始まる（README §20）ので、温まりは窓の前に済んでいる設計になっている。道具が段ごとに経路を分けられれば、「areka の持つ経路に帰す増えが 0」は数で書ける。ただし LFH の区画が areka と外の塊を同じ区画に混ぜる場合は、帰し方の決まり（区画の中で生きている塊の持ち主で決める、など）が要る。
6. **温まりの定め方（要件 5.1）**: seriko には emo2 の本物の `surfaces.txt`・本番の種（`20_261_004`）・60 秒の決定論テストがあり、抽選の境（約 1 秒）・まばたき・`\1` の切り替えを通る。遅延の初期化（`OnceLock`・`thread_local`）と、容量が上限まで伸びる作業の入れ物は、1 巡りで落ち着くものと、抽選の組み合わせ次第で後から伸びるものがある。特に、⑤の `SlotPlayback` の `HashMap` はまばたきのたびに作り直している。「取りうる状態を一通り」は、その検体の抽選の分岐を全部通った所と書ける。
7. **数える仕掛けの置き場（要件 2.1）**:
   - `tests/*.rs` は別のバイナリなので、注記の理由（ほかのテストを汚す）には当たらない。
   - 加えて、lib のテストのバイナリに `#[global_allocator]` を置いた先例（`areka-shiori-host-ipc/src/send_timeout_tests.rs`）が既にある。
   - 専用のバイナリでは公開の口しか使えず、seriko は刻みが別のスレッドで回る。
   - 複数のクレートで共有するときに `Cargo.lock` が変わる筋がある（3.2 の節）。

---

## 8. 設計の段の調べと決め（2026-12-07・kiro-spec-design）

> HEAD e23058101（`main` 8dfc7a88b の上に要件の文書だけ）。`origin/main` は 8dfc7a88b から進んでいない（調べた時点）。1.3 の表の位置はそのまま使える。

### 8.1 要約

- **調べの型**: 既存の系への拡張（light）。ただし触るクレートが多いので、1.3 の表の位置と、刻みを運ぶ通り道（`spawn_actor` の inbox・`PresentCommand` の通り道）と、試験の足場（捕捉の窓の引き継ぎ）を追加で読んだ。外のライブラリは足さないので、Web の調べはしていない。
- **使ったスキル**: `kiro-spec-design` の規則（design-principles・design-discovery-light・design-synthesis・design-review-gate）だけ。ゴーストの台本・pasta・画面の操作のスキルはこの spec の範囲に当たらないので読んでいない。
- **主な発見**:
  1. 待機の毎フレームの経路で、std の `mpsc`（連結の形）を通る物が 2 本ある。loop-ticker → seriko の inbox（`SerikoMsg::Tick`・16 ms ごと）と、seriko → UI スレッドの `PresentCommand`（`areka-runtime/src/lib.rs:513`・コマが変わる刻み）。どちらも 31 通ごとに塊を 1 つ確保し、読み終えた塊を解放する。中身が `Copy` でも 0 にならない。
  2. `spawn_seriko` の戻りは `SerikoSink`（送り口の型を包む）で、inbox の型は seriko の外へ出ていない。inbox を替えても、呼び手（`areka-runtime/src/lib.rs:583`・試験の足場 3 か所）の型は変わらない。loop-ticker（`areka-ghost` の `spawn_loop_ticker`）はクロージャで `send_tick` を呼ぶだけなので、`areka-ghost` に触らずに済む。
  3. `spawn_actor` は、起こす側のスレッドの既定の受け手が捕捉の窓（目印 `CaptureWindowMarker` に答える）なら、その受け手を子のスレッドの既定に据えてから `info_span!("actor")` を作る（`areka-actor/src/spawn.rs:113-128`）。数える仕掛けの「どのスレッドを数えるか」に、この引き継ぎがそのまま使える。スレッド開始のフック（`install_thread_start_hook`）は最初の導入だけが効き、`areka` の `thread_roles::install` と取り合うので使わない。
  4. 数える仕掛けを置く候補のうち、`Cargo.lock` を変えずに 1 か所で定義できるのは `log-capture-kit` だけ（seriko・emo-text・runtime・wintf・areka・areka-actor が既に dev 依存に持つ）。ワークスペースの `members = ["crates/*"]` なので、`crates/` の下にクレートでないフォルダを作って `#[path]` で読ませる形は取れない。
  5. `heap-4` の `heap-extents.txt` は `T=2,4,…,20,21` の 11 点で、列は「確保の回数・確保の KB・生きている数・生きている KB・…・Extents KB・Out Ext KB」。道具の較正の的にできる。

### 8.2 議題（研究メモ 6.1 の 1・2・3・8・9・10）の決め

| 議題 | 決め（設計の草案） | 退けた案と理由 |
|---|---|---|
| 1 道具の作り | **T-B**: `xperf -a dumper -add_fieldnames -symbols` を 1 回だけ流し読みする python の読み手（標準ライブラリだけ）。番地の地図は「確定した範囲」と「生きている塊」の 2 つの表で組み、LFH の区画は分かる範囲でまとめる（区画が分からない塊は「区画不明」の束に入れ、帰し方には使わない）。書き出した dumper の文字を `--dump` で読み直せる（何度も ETL を読まない） | T-A（`-a heap` の組み合わせ）は番地を見ないので要件 1.1・1.2 を満たさない。T-C（記号を後で `dbghelp` で解く 2 段）は記号の解き方の 2 本目の仕組みが増え、ctypes／P/Invoke の境が要る。xperf の `-symbols` という既にある仕組みを採る（Build vs Adopt）。`-symbols` の時間が許せないと分かったら窓を短くする（8.3 の OQ 5） |
| 2 置き場と共有 | **`log-capture-kit` に `alloc_count` のモジュールを足す**（`Cargo.lock` のバイトは変わらない）。`#[global_allocator]` の宣言は各テストのバイナリが 1 行で持つ。`pub(crate)` の口を回すときは lib のテストのバイナリ（`send_timeout_tests.rs` の先例）、公開の口で足りるときは `tests/alloc_count.rs` | (a) クレートごとに書き写す＝定義が割れる。(b) `#[path]` で 1 つのファイルを読む＝置き場がクレートの外に作れず（`crates/*`）、公開する `wintf` の包みからは外のファイルが落ちる。新しいクレート・名前の付け替え＝要件 2.5 に反する（`Cargo.lock` が変わる）。名前と中身の食い違いは OQ 1 |
| 3 数えるスレッド | 印のあるスレッドだけを数える。印は (1) テストのスレッドが自分で付ける（UI スレッドの役）、(2) 数える区間の窓の中で起こしたアクターのスレッド（seriko のアクター・loop-ticker）に、窓の受け手が子のスレッドで初めて呼ばれた時（`spawn_actor` が子で作る区間）に付く。vblank のスレッドは、ループの 1 回分（`vsync_once`）をテストのスレッドで回して数える | スレッドの名前で見分ける＝同じバイナリのほかのテストが起こした同じ名前のアクターが混ざる。`ThreadId` を割り当て器の中で読む＝`thread::current()` が初回に確保する。スレッド開始のフック＝`thread_roles::install` と最初の導入を取り合う |
| 8 持ち場の外の順の合わせ | 設計に要る所を design.md の「持ち場の外との順の合わせ」に挙げ、設計どおりに直す。`areka-input` の `balloon_wheel.rs` は毎フレーム通ると確かめた時だけ直す。`areka-ghost`・`draw_metrics.rs`・kanade には触らない設計にした | — |
| 9 LFH の混ざりの帰し方 | 段ごとに、窓の終わりに生きていてその範囲に残る塊（留め具）の種別で帰す。留め具に areka の種別（areka 自身・areka が呼ぶ外の部品）が 1 つでも在れば、その段は areka に帰す。留め具が外の部品の自分のスレッドだけなら外に帰す。留め具が 0（範囲は確定したまま空いている）なら、範囲が最も埋まっていた時点に居た塊の種別で帰し、印「空き」を付ける | 塊の数・大きさの多数決＝1 個の長命の塊が範囲を留める形（手がかり 1）を見落とす |
| 10 数の範囲 | Rust の確保（`#[global_allocator]` を通る物）だけを数える。外の部品が `HeapAlloc` を直に呼ぶ確保は、ヒープの記録の道具で見る（要件 5.7 のとおり） | — |

### 8.3 合成（design-synthesis）

- **一般化**:
  - 「スレッドをまたいで毎フレーム運ぶ物」は 2 本とも「中身は小さいのに、運ぶ箱（std `mpsc` の塊）が確保する」同じ問題。運び手を 1 つの原語（容量を保つ受け口＝`RetainedChannel`・`Mutex<VecDeque<T>>`＋`Condvar`）にして、seriko の inbox と `PresentCommand` の両方に使う。kanade・`areka-ghost`・`areka-mcp` のアクターは今の `spawn_actor` のまま（毎フレームの通り道でない）。
  - 毎フレームの作業の入れ物は、どの系でも「持ち主が入れ物を持ち、`clear` して使い回す」1 つの型（bevy の `Local<…>`、アクターの状態の欄）にそろえる。その前に、写す物を軽くする（`Arc` 共有・`Copy`・借用）か、変わらない刻みで仕事そのものをしない（変化の検知で早く抜ける）を先に当てる（`cheap-copies-before-buffer-reuse`）。
  - 「トークの残骸を残さない」と「待機の毎フレームで確保しない」は、どちらも「物の寿命を持ち主で決める」1 つの規則で書ける。待機の経路の入れ物は長く生きる持ち主（表示の状態の大きさで上限がある）、トークだけの物はトークの持ち主（トークの終わりに捨てる）。
- **Build vs Adopt**:
  - 採る: xperf の `-a dumper`・`-symbols`・`-a tracestats`（記号と失った数）／`log-capture-kit` の捕捉の窓の引き継ぎ（子のスレッドへの印）／`with_cached_query`（`QueryState` の持ち越し）／`idle-breakdown.py` の `mem verdict`（変えない）／`invoke-perf-run.ps1` の `run-meta.txt`（sha256・`git_head`・未コミット数・CPU の平均）。
  - 作る: 番地の地図の読み手（段を経路に分ける道具は無い）／数える割り当て器（依存を足せないので std だけで）／容量を保つ受け口（crossbeam などは足せない・std の `sync_channel` は送り手が詰まる）。
- **簡素化**:
  - `dbghelp` の 2 段目・LFH の区画を必須にする地図・seriko が自分で時を刻む形・全アクターの inbox の差し替えは入れない。
  - 原因が決まるまで、原因しだいの直し（長命の物の確保の時点・`DwmFlush` の待ち方・D2D の効果の控え・dola の合図の共有）は「候補」に留め、設計の枠（design.md の「原因しだいの直しの枠」）だけ置く。

### 8.4 退けた形（記録）

- **seriko が自分で時を刻む**（inbox を `recv_timeout(次の境まで)` で待ち、loop-ticker を使わない）: スレッドが 1 本減り、刻みの伝言そのものが無くなる。退けた理由: (1) `PresentCommand` の通り道は残るので、運び手の問題は別に解く必要がある、(2) tick と合図が同じ inbox に FIFO で並ぶ今の直列の保証（`SerikoSink::send_tick` の注記）を組み直す、(3) 結線（`areka-runtime` の `wire_runtime`）と、試験の足場が刻みを差し込む口（`send_tick`）の 2 つの道が要る。容量を保つ受け口なら、運ぶ物の順も型も変えずに確保だけが消える。OQ 2 で開発者に確かめる。
- **刻みの無い間は眠る（次に変わる時刻まで起きない）**: 変わらないフレームで仕事をしない形としては最も強いが、抽選の境の刻みを飛ばすと乱数の引き方が変わりうる（`emo2_part_lottery_after_stalled_ticks_is_one_extra_draw_and_at_most_80ms`）。要件 6.1（コマの時刻と順を変えない）を危うくするので、今の 16 ms の格子は保ち、刻みの中で早く抜ける。

### 8.5 危うさ（設計の段で足した分）

- `-symbols` 付きの dumper の流し読みの時間は測っていない（20 分の窓で数時間かかる筋もある）。→ 窓を短くする引数（`heap-trace.ps1 -TraceMinutes`）を足し、繰り返しは短い窓で回す。判定の窓（定常の始まりから 10 分後・20 分）は変えない。
- 数える区間の窓の受け手が子のスレッドで初めて呼ばれる所は、`spawn_actor` の作り（受け手を据えてから区間を作る順）に頼る。順が変わると、印が付かずに数が 0 のまま緑になる筋がある。→ 仕掛けの自己較正に「窓の中で起こしたアクターが 1 つ確保すると 1 と数える」を入れて、空の緑を防ぐ。
- 容量を保つ受け口は、トークの間に積まれた高水位の容量を返さない。上限は「同時に積まれる伝言の数」で、トークの合図の数に比例する。→ 要件 10 の試験（同じトークを 2 回）で積み上がらないことを数で固定する。返すかどうかは OQ 6。

## 9. 設計の議論の決め（2026-12-07・全議題を推奨案で承認）

1. 数える仕掛けはテスト専用の新しいクレート `alloc-count-kit` に置く。根拠: 名前を中身に合わせる決まり（`log-capture-kit` に入れると「ログの道具」の名前に確保の数えが入る）。`Cargo.lock` はこの spec の新しいクレートの行だけ変わり、ウェーブ C36 のほかの 5 本は `Cargo.lock` に触らないので衝突しない。要件 2.5 を改めた。
2. 刻みの通り道は `RetainedChannel`。根拠: `PresentCommand` はどちらの案でも直す必要があり、1 つの作りで 2 本を揃えられる。seriko が自分で刻む形は乱数を引く時点を変えうる。
3. 道具の式・段・帰し方・記号・窓は草案のまま（`heap-4` の 11 点で較正）。根拠: 帰し方を areka の側に倒すと原因を見逃さない。
4. トークの中身で大きさが決まる物（運び手の容量・文字の作業の入れ物）はトークの終わりに待機の大きさへ戻す。檻に「高水位の残り」を足す。根拠: 開発者の原則「アニメーションの合図の列が終われば全部返す・前のトークの残骸は設計の誤り」と、検証の指摘（同じトーク 2 回では高水位の残りを見られない）。
5. コマの状態の表に上限は置かない。根拠: 上限を超えた所で確保が始まると待機の 0 が崩れる。組の数を記録し、留め具になれば原因しだいの枠で扱う。
6. wintf の当たり判定の名前を `Arc<str>` にし、版は次のリリースで上げる。

