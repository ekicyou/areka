# ギャップ分析: idle-talk-growth-followup

> 対象: `requirements.md`（Requirement 1〜7・仮定 A1〜A5）と今の作業木（`552e970c2`＝main `c742bb6ff` の上）。コードの位置と行数はこの時点のもの。
> 分析の型: 既存の道具（`tools/perf/`）と描画の作り（`crates/wintf/`）を読み、要件ごとに「在る／足りない／調べが要る／縛り」を付けた。決めは出さず、案と損得を並べる。

## 1. 分析の要約

- **読みの核（`tools/perf/heap_map.py` 361 行）は、新しい範囲の塊だけに経路を結ぶ作り**で、要件 1 の 3 つ（窓の前の確保の解放・古い範囲の生き残り・トークごとのまとめ）はどれも今は無い。しかも `HeapFree` の出来事は大きさを持たない（欄は `__Reserved`）ので、窓の前の確保の解放の大きさは出来事だけからはほぼ分からない（分かるのは `HeapRealloc` の `OldSize` の分だけ）。
- **トークの区切りを読みが知らない**。`heap-map.py` は ETL だけを読み、トークの時刻（`run.log` の `steady_talk`／`steady_talk_done`）も、ETL の時刻と実時計の対応も持たない。上流は対応を手で見立てた（±1.5 秒）。要件 1.2・1.3・1.8 の前提になる仕組みが丸ごと足りない。
- **読みを 5 分以内（要件 1.7）にしながら、経路を結ぶ相手を全部の塊へ広げる（要件 1.2）**のは向きが逆の注文。今の読みは約 38 万行／秒で heap-final2 の形に 889 秒。遅いのが xperf の記号の解き（`-symbols`）か Python の行の読みかが分かっていない（調べが要る）。
- **走りの起こし方**: `talk-rig.ps1 -WithStack` の窓は 2 分＋4 分で、heap-final2 の 4 分＋5 分と違い、トークなしの走りも必ず並べて起こす。要件 2.2 の組み方を 1 コマンドで回す口が無い。仲介役（`heap-trace-broker.ps1`）は xperf の引数が固定で、記録の形を変える案はどれも仲介役の書き換えと入れ直しを伴う。
- **直しの側（要件 5）は帰属しだい**。下地（`SurfaceComposite::reuse`・`SurfaceGraphics` の `spare`・`composite_reuse_tests.rs`・`alloc_*` の檻・`alloc-count-kit`）は在る。外の部品の中の確保の回数を数える継ぎ目は今は絵の同一性での数えだけ。
- 規模の見立て: **M〜L**（道具の読みの直しと速さの調べが中心・直しの量は帰属で決まる）。危うさ: **中〜高**（ETL の読みの速さと時刻の対応が未知・ドライバの中は見えない）。

## 2. 今の資産（読んだもの）

### 2.1 測りの道具（`tools/perf/`）

| ファイル | 行 | 今していること | この spec との関わり |
|---|---|---|---|
| `heap_map.py`（核） | 361 | 出来事を時刻順に `HeapMap.apply` へ。`_ranges`（`HeapExtend` で足した新しい範囲）・`_live`（生きている塊）・`_kept`（新しい範囲に入った塊）を持つ。`_alloc` は新しい範囲に入った塊だけ `_stack_target` に置いて経路を結ぶ。`_free` は `_live` に在る塊（＝窓の中で確保した物）だけを引き、無い番地の解放は黙って捨てる。`_mark_live` は 1 ms ごとに生きている量を持つ。`steps` は範囲を時刻の間隔（既定 5 秒）でまとめ、留め具（`free_ms is None`）か範囲の最も埋まった時点の塊で `areka`／`external`／`none` に帰す | 要件 1.1（`_free` の窓の前の扱い）・1.2（経路を全部の塊へ）・1.4（段の式は変えない）の触る所 |
| `heap-map.py`（入口） | 308 | `xperf -a tracestats`（失った buffer・event）と `xperf -symbols -quiet -a dumper` を起こし、出力を流し読み。`Stack` の行は待つ確保が無ければ解かずに数えるだけ（速い道）。書き出しは 4 ファイル（steps・pins・extents・summary）、端末は `HEAP-MAP RESULT …` の 1 行と進みの 2 行（ASCII）。欠けは終了コード 4 でファイルを書かない。`--dump` で書き出し済みの dumper の文字を読み直せる | 要件 1.5（端末の行）・1.8（欠けで失敗）は今の形をそのまま延ばせる。トークの時刻を受け取る引数は無い |
| `heap_map_selftest.py` | 563 | 核の場合分け 19 件ほか（`case_one_step`・`case_realloc`・`case_extents_and_live`・`case_stack_matching`・`case_entry`・`case_fixtures` など）。`fixtures-heap-map/` の dumper の小さな写し 3 本と期待の 4 ファイル 2 組 | 要件 1.6 の自己較正の置き場。`perf-loop.ps1 selftest`（全体テストの段 `perf loop selftest`）が `heap-map.py --selftest` を回す |
| `heap-trace.ps1` | 449 | 走り（`invoke-perf-run.ps1`）を裏で起こし、pid を見つけ、起動＋60 秒＋`-DelayMinutes` で記録を始め、`-TraceMinutes` の後の最初の `steady_talk_done` を見た時点で止めを頼む（`040b75982`）。`heap-trace.txt` に `trace_start_utc`・`stop_request_utc`・`trace_stop_utc` を書く。`-Broker` で仲介役を通す | 要件 2.2・2.3 の大半は在る。`trace_start_utc` は仲介役の始めの返事の後の時刻で、ETL の 0 秒とはずれる（仲介役の始めは最大 600 秒待つ作り） |
| `talk-rig.ps1` | 334 | 実行体の組と検体を写し、写しの `pasta.toml` の `talk_interval_min/max` を 10 秒（なしは 86400 秒）にし、保存を消す。`heap-trace.ps1 -Broker -Profile rig` とトークなしの走りを同時に起こす。`-WithStack` は窓 2＋4 分。出力先は `target\perf\idle-talk-growth\<Name>\` に固定 | 要件 2.4（検体の写しだけで間隔を短く）は在る。要件 2.2 の 4＋5 分の窓・トークなしを起こさない形は無い |
| `heap-trace-broker.ps1`・`-install.ps1` | — | 管理者の側で固定の引数の xperf だけを起こす（経路あり: カーネル `PROC_THREAD+LOADER+VIRT_ALLOC`＋`-stackwalk VirtualAlloc`、ヒープ `-Pids <pid> -stackwalk HeapAlloc+HeapRealloc`）。install は作業コピーの `heap-trace-broker.ps1` を `C:\ProgramData\areka-heap-trace\` へ写して登録する | 記録の形を変える案（ヒープの写し・DXGI の出来事・起動からの記録）は、ここを書き換えて入れ直す要がある |
| `perf-loop.ps1` の `$SELFTEST_TOOLS` | — | 全体テストで回す自己較正の一覧。`heap-map.py --selftest` は在るが、`heap-trace.ps1 -SelfTest`・`talk-rig.ps1 -SelfTest`・`talk_rig.py --selftest` は無い | 触る道具の自己較正が全体テストに守られていない（決めの項目 9） |
| `judge-perf.py` の `talk_spans` | — | `run.log` の `steady_talk`／`steady_talk_replace`／`steady_talk_done` からトークの区間を作る（入れ子は畳む・閉じない区間は最後の時刻で閉じる） | トークの区切りの読みに使い回せる |
| `talk_rig.py` の `read_heap` | — | `heap-trace.txt` の `trace_start_utc`／`trace_stop_utc` を読む | 時刻の対応の仮の手がかり（精度は足りない） |

### 2.2 出来事の形（`fixtures-heap-map/one-step.dump.txt` の頭の行）

- `HeapAlloc`: `TimeStamp, Process, ThreadID, HeapHandle, Address, Size, Source`
- `HeapFree`: `TimeStamp, Process, ThreadID, HeapHandle, Address, __Reserved, Source` ← **大きさが無い**
- `HeapRealloc`: `NewAddress, OldAddress, NewSize, OldSize`（自己較正の作りから）← 窓の前の塊を再確保したときだけ大きさが分かる
- `HeapExtend`: `Address, CommittedSize, FreeSpace, CommittedSpace, ReservedSpace, NoOfUCR, AllocatedSize` ← `AllocatedSize`（ヒープ全体の確保済みの量）を今は読んでいない
- `HeapContract`: `DeCommitAddr, DeCommitSize, …, AllocatedSize`
- `Stack`: `TimeStamp, ThreadID, No., Address, Image!Function`（`-stackwalk HeapAlloc+HeapRealloc` なので解放には経路が無い）
- `HeapHandle` は今は読まずに捨てている（ヒープの別を問わず範囲をまとめる）。

### 2.3 描画の側（直しの候補）

- `crates/wintf/src/ecs/graphics/composite.rs`（692 行）: `SurfaceComposite::new` → `storage`（入れ物の絵と 1×1 の写し先）・`reuse`（大きくなるときだけ絵を作り直す＝上流の直し 1）・`shift`（スクロールの写しの作業用の絵を呼び出しの中だけ作って捨てる）・`read_all`（読み戻しの写し先を毎回作る）。
- `crates/wintf/src/ecs/graphics/components.rs`: `SurfaceGraphics` の `spare`（描画面の大きさが変わると入れ物を控えへ移す）。
- `crates/wintf/src/ecs/graphics/systems/render.rs`（417 行）: `render_surface`。
- 檻: `crates/wintf/src/ecs/graphics/composite_reuse_tests.rs`（絵を作るのは伸びる回だけ・1×1 の写し先は同じ物＝絵の同一性で数える）・`crates/areka/src/runtime_tests/alloc_idle_tests.rs`・`alloc_talk_tests.rs`・`alloc_talk_ways_tests.rs`・`alloc_talk_shiori_tests.rs`（＋`_test_support*.rs`）・`crates/alloc-count-kit/`。

### 2.4 今の main で待機に加わった物

- `crates/areka/src/main.rs` が起動で `reactor::install` を呼び、`crates/areka-reactor/src/reactor_thread/`（`app.rs`・`host.rs`・`notify_icon.rs`・`menu.rs`）が同じプロセスの中の reactor のスレッドで WinUI3 と通知領域のアイコンを動かす。ヒープの記録は pid 単位なので、このスレッドと WinUI3 が自分で起こすスレッドの確保も記録に入る。reactor のスレッドのフレームは areka.exe の中なので、その下の WinUI3 の確保は `areka-called` に、WinUI3 が自分のスレッドで行う確保は `external-thread` に帰る（要件 3.8 の判定の入口になる）。

## 3. 要件と資産の対応（ギャップの印: 足りない／調べが要る／縛り）

| 要件 | 要ること | 今在る物 | 印 |
|---|---|---|---|
| 1.1 窓の前の確保の解放 | `_free` が `_live` に無い番地の解放を数える。大きさが分かれば生きている量から引く | `_free` は黙って捨てる。`HeapFree` に大きさが無い。`HeapRealloc` は `OldSize` を持つ | **足りない**（数えるのは易しい）。**縛り**: 大きさは `HeapRealloc` のときしか出来事から分からない。生きている量を正しくするには別の源（ヒープ全体の `AllocatedSize`・ヒープの写し）が要る＝**調べが要る** |
| 1.2 トークごとの生き残り（古い範囲を含む）を経路つきで | 窓の中の全部の確保に経路を結ぶ（今は新しい範囲の塊だけ）。トークの区切りと ETL の時刻の対応 | 経路を結ぶ仕組み（`_stack_target`・`add_stack`）は在る。トークの区間は `judge-perf.py` の `talk_spans` | **足りない**（全部へ広げる・トークの入力・時刻の対応）。**調べが要る**（時刻の対応の源・全部へ広げた時の読みの重さ） |
| 1.3 経路と大きさでまとめた一覧 | 生き残りを (経路の名前, 大きさ) でまとめ、トークごとの数の並びを書く | `render_pins` に経路でまとめる形が在る | **足りない**（書き出しの新しいファイル）。易しい |
| 1.4 段の式を変えない | `steps`・`_attribute`・`_at_peak` に触らない | 在る | 縛り（新しい読みは段とは別の道に置く） |
| 1.5 端末は ASCII の数行 | `HEAP-MAP RESULT` に要約の欄を足すか 1 行足す | 在る | 縛り: `talk_rig.py`（`read_heap`）が `HEAP-MAP RESULT` の欄を字面で読む＝足すのは良いが、名と並びを変えない |
| 1.6 自己較正 | 新しい読みの小さな入力と期待の出力 | `heap_map_selftest.py`・`fixtures-heap-map/` の型 | 型は在る。新しい場合の作りが要る |
| 1.7 読み 5 分以内 | heap-final2 の形（約 3.4 億行）を約 3 倍速く、かつ 1.2 で経路を結ぶ相手を広げる | 約 38 万行／秒・889 秒 | **調べが要る**（遅いのは xperf か Python か）。決めの項目 3 |
| 1.8 欠けで失敗 | トークの区切りが読めない・`run.log` が無い・時刻の対応が取れない、を欠けとして足す | 終了コード 4 の道が在る | 足りない（欠けの種類を足すだけ） |
| 2.1 今の main で組み直す・行の情報は組み方だけで | `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で `cargo build -p areka --release` と i686 の SHIORI の手伝い | 上流の exe-base の手順（記録 1 節）・`perf-loop.ps1` の `$PDB_BUILD_HINT` | 在る（手順だけ） |
| 2.2 rig の走り 1 本・温めを窓の前に | 4 分＋5 分の窓・経路つき・トークありだけ | `heap-trace.ps1` は窓を引数で取れる。`talk-rig.ps1 -WithStack` は 2＋4 分でトークなしも起こす | **足りない**（1 コマンドの口） |
| 2.3 止めをトークの終わりの直後に | 窓の後の最初の `steady_talk_done` で止めを頼む | 在る（`040b75982`） | 在る。止めの遅れ（約 28 秒）の間に次のトークが来ないかは間隔しだい（rig は 10 秒の間隔＝トークの終わりから次の始まりまで約 50 秒） |
| 2.4 間隔を検体の写しだけで | 写しの `pasta.toml` を書き換え保存を消す | `talk-rig.ps1` の `New-GhostCopy` | 在る |
| 2.5・2.6 欠けた走りを使わない・記録に書く | 走りの名・sha256・commit・窓・トークの回数・失った数・結果の行 | `heap-trace.txt`・`HEAP-MAP RESULT` に大半が在る。窓の中のトークの回数は今は手で数えた | 足りない（トークの回数は 1.2 の読みが出せば揃う） |
| 3.1〜3.8 帰属と判定表 | 段と生き残りごとに持ち主・確保の場所・寿命・仕組み | 上流の 4 節の判定表の型・xperf の `-range` で 1 ms を書き出して経路を全部読む手（記録 3.4） | 型と手は在る。中身は走りの後 |
| 3.3 外の crate のソースで仕組みを確かめる | bevy_ecs・concurrent-queue・std の版の写し | 上流が同じ手で確かめた（cargo の registry の写し） | 在る（手順） |
| 4.1 外のスレッドの生き残りのトークごとの増え | 1.2・1.3 の一覧を外のスレッドにも出す | — | 1.2 に含まれる |
| 4.2 外のスレッドの確保の時刻と描画の呼び出しの時刻の突き合わせ | `CreateBitmap`・合成・提示の時刻 | 記録はヒープの出来事だけで、描画の呼び出しの出来事は無い。時刻の代わりになるのは、経路にその関数を持つ確保だけ | **足りない**・**調べが要る**（決めの項目 7） |
| 4.3〜4.6 | 判定と記録 | — | 走りの後 |
| 5.1〜5.5 直し | 帰属しだい | `SurfaceComposite::reuse`・`spare`・写す物を安くした上流の直し | 走りの後。直す所が `crates/areka-emo-text/` や `crates/areka-reactor/src/` のメニューなら同じウェーブの持ち物（要件 7.6） |
| 5.6 檻 | Rust の確保は `alloc-count-kit` で 0 を、D2D・DWrite・ドライバの下は作る回数・呼ぶ回数を数で | Rust 側は在る。D2D の下は `composite_reuse_tests.rs` の絵の同一性だけ。呼ぶ回数を数える継ぎ目は無い | 直しが決まったら足りない物が決まる（決めの項目 11） |
| 5.7・5.10 既存の檻とテストを緑に | — | 在る | 縛り |
| 6.1 `areka_steps=0` | — | 上流 7.2: 記録は最後のトークの直後に止まるので、最後の 1〜2 トークの塊と通り道の今の塊が必ず留め具に残り、`areka_steps` はそれも数える | **縛り**: 今の式のままでは 0 にほぼ届かない作り。実際の完了は 6.2 の道になる見込み（要件の側の気づき 5） |
| 7.1〜7.2 | メモリだけの走り・`target\` の下 | `heap-trace.ps1`・`talk-rig.ps1` が `target\` の外を断る | 在る |
| 7.3〜7.4 仲介役の入れ直し・外す | メインの作業コピーの `heap-trace-broker-install.ps1` | 在る | **縛り**: 仲介役を書き換える案は、書き換えが main に入るまでメインの作業コピーから入れ直せない（決めの項目 8） |
| 7.8 見出しの `spec:` の行 | `talk-rig.ps1:5`（`spec: idle-talk-growth（TalkRigLauncher）`）・`heap-trace.ps1:5`（`spec: idle-memory-growth（要件 6.1 / 6.2 / 6.8・design「HeapTraceProcedure」）`） | — | 足りない（直すだけ）。ほかに spec の名を持つ所: `talk-rig.ps1:17`・`:262`（出力先 `perf\idle-talk-growth\`）、`heap-trace.ps1:19`・`:335`（既定の出力先 `perf\idle-memory-growth\heap-1`）、`heap-trace-broker.ps1:64`（自己較正の例の道）（決めの項目 10） |
| 7.8 後半 端末の文を字面で読む相手 | — | `talk_rig.py` が `HEAP-MAP RESULT` と `heap-trace.txt` の鍵を読む。`talk-rig.ps1` が `heap-trace.ps1` の終了コードを読む。`heap-trace.ps1` が `run.log` の `event="steady_talk_done"` を字面で読む | 縛り（変える前に u{XXXX} を解いて grep） |

## 4. 実装の道の案

### 案 A: 今の道具を延ばす（`heap_map.py` と `heap-map.py` に足す）

- `HeapMap` に「窓の前の解放」の数え（`_free` の外れの道で数と、`HeapRealloc` の `OldSize` の分の大きさ）と、全部の確保への経路の結び（`_alloc` の新しい範囲の外の道で `_stack_target` を外さない）と、トークごとの生き残りのまとめを足す。`heap-map.py` に `--run-log`（トークの区切り）と時刻の対応の入力を足し、書き出しを 2 ファイル（生き残りの全部・経路と大きさのまとめ）増やす。
- `talk-rig.ps1` に窓の引数とトークなしを起こさない選びを足す（または `-WithStack` の窓を 4＋5 分へ変える）。
- 損得: ✅ 今の流し読み・欠けの扱い・自己較正の型をそのまま使える。✅ 触るファイルがウェーブの表の範囲に収まる。❌ 全部の確保に経路を結ぶと `Stack` の行を全部解くことになり、今の速い道（待つ確保が無ければ解かない）が効かなくなる＝要件 1.7 と真っ向でぶつかる。❌ `heap_map.py` が 361 行から大きく伸びる（1,000 行の目安の内には収まる見込み）。

### 案 B: 読みを 2 段に分ける（新しい部品を足す）

- 1 段目: 今の読み（段・留め具）に、経路を結ばない「生き残りの番地と確保の時刻・スレッド・大きさ」の書き出しを足す（速い道のまま）。
- 2 段目: 生き残りの組（記録の終わりに生きている窓の中の確保＝数百〜数千件）だけに経路を結ぶ。⑴ dumper をもう 1 回流して、鍵（スレッド・時刻）が合う確保の `Stack` の行だけを解く、⑵ 記号を解かない dumper（`-symbols` なし・番地だけ）で 1 段目を速くし、生き残りの経路の番地だけを後で記号に解く（上流が手で行った `xperf -range` の書き出しを道具にする形を含む）。
- 新しい部品の置き場の案: `tools/perf/heap_talks.py`（トークの区切りと生き残りのまとめ・純粋な核）＋入口は `heap-map.py` の引数で。
- 損得: ✅ 段の式（1 段目）に触らずに済み、要件 1.4 の守りが明らか。✅ 経路を結ぶ相手が小さく、Python の重さが増えない。❌ ⑴ は xperf の流しが 2 回で、xperf が遅い側なら読みが倍になる。❌ ⑵ は番地から記号への解き（読み込んだ像の基の番地＝`LOADER` の出来事と PDB）を自前で持つか、xperf を小さな範囲で何度も起こす（1 回ごとの記号の読み込みの重さが分からない）。

### 案 C: 記録の取り方を足す（ヒープの写し・hybrid）

- 窓の始めと終わりにヒープの写し（Windows のヒープの写し＝WPR の `-snapshotconfig heap`・`-singlesnapshot heap <pid>`）を取り、2 枚の差で「窓の前から生きている塊・窓の中で生まれて残った塊」を経路つきで読む。段は今の出来事の記録で今のとおり出す（要件 1.4）。
- 損得: ✅ 窓の前の確保・古い範囲の塊を出来事を全部流さずに直に読める（要件 1.1・1.2 の芯を最も素直に満たす）。✅ 読む量が出来事の流れより小さい見込み（読み 5 分の余地）。❌ 写しの経路は、プロセスの起動の前に写しの設定（管理者・プロセス名ごと）を入れておく要がある＝仲介役の書き換えと入れ直し・起動の前の手順。❌ xperf の dumper や手元の道具で写しを読めるかが分かっていない（WPA や TraceProcessing の側の機能の見込み）。❌ 確保のたびに経路を取る負荷が起動から入る（ただし今の記録も確保の振る舞いを変える前提）。

### 案 A＋B の混ぜ（見込みの強い形）

- 窓の前の解放は案 A の数え（数と `HeapRealloc` の大きさ）を足し、生きている量の確かめは `HeapExtend`／`HeapContract` の `AllocatedSize`（ヒープ全体の確保済みの量）と突き合わせる形で補う（出来事だけで取れる範囲）。
- 生き残りと経路は案 B の 2 段で、1 段目の速さを先に測ってから ⑴ か ⑵ を選ぶ。
- 案 C は、案 A＋B で「古い範囲の生き残り」が出し切れないと分かったときの次の手として残す。

## 5. 決めの項目（要件の討議・設計へ渡す）

1. **窓の前の確保の解放の大きさ**: `HeapFree` に大きさが無い。⑴ 数だけ（`HeapRealloc` の `OldSize` の分は大きさつき）で出す、⑵ ヒープ全体の `AllocatedSize` で生きている量を確かめる、⑶ ヒープの写し（案 C）で窓の前の塊を直に読む、のどれを要件 1.1 の満たし方にするか。
2. **経路を結ぶ相手を全部の確保へ広げる道**: 1 回の流しで全部に結ぶ（案 A）か、生き残りだけに 2 段で結ぶ（案 B ⑴ dumper 2 回／⑵ 番地だけの dumper と後の記号の解き）か。
3. **読み 5 分（要件 1.7・仮定 A1）の当て方**: 遅い側（xperf の記号の解きか Python の行の読みか）を先に測ってから道を選ぶか。届かないとき要件 1.7 をどう扱うか（目安に下げる・窓を縮める・読みの道具を替える）。
4. **トークの区切りと ETL の時刻の対応の源**: ⑴ `heap-trace.txt` の `trace_start_utc`（仲介役の返事の後の時刻でずれる）、⑵ ETL の頭に書かれた記録の始めの時刻を読む、⑶ ETL の中の目印（トークの始まりの関数を経路に持つ確保など）で合わせる、⑷ 上流と同じ手の見立て。どこまでの誤差を許すか。
5. **「そのトークの間に確保」の区切り**: トークの区間（`steady_talk` から `steady_talk_done`）か、トークの周期（あるトークの始まりから次のトークの始まりまで・待機を含む）か。上流の残りの塊にはトークの後の待機で確保された物（54,200 B・1,711 B）があり、区間だけだとどのトークにも入らない塊が出る。
6. **「トークを重ねるごとに増えていく」の判定の形（要件 1.3・3.2）**: 記録の終わりには最後の 1〜2 トークの塊が必ず生きている。トーク k ごとの生き残りの数の並びで、最後の 1〜2 トークだけに在る（一時の高水位）か、どのトークにも残っていて積み上がる（増える）かを分ける規則を読みに持たせるか、判定表で人が読むか。
7. **描画の呼び出しの時刻の源（要件 4.2）**: 記録にはヒープの出来事しか無い。⑴ 経路に `CreateBitmap`・`SurfaceComposite::compose`／`present` を持つ確保の時刻で代える（経路を名前に畳む前の全部のフレームを持つ要がある）、⑵ 仲介役に DXGI・D3D の出来事の提供元を足して提示の時刻を記録に入れる（仲介役の書き換え）、⑶ areka の記録（`RUST_LOG` の debug の行）を使う。
8. **仲介役の書き換えの扱い**: 案 C や決めの項目 7 ⑵ のように記録の形を変えるなら `heap-trace-broker.ps1` を書き換える。要件 7.3 は「メインの作業コピーの install を入れ直す」なので、書き換えを先に main へ入れるか、この作業木の install を入れ直してもらうか。
9. **触る道具の自己較正を全体テストに入れるか**: `heap-trace.ps1 -SelfTest`・`talk-rig.ps1 -SelfTest`・`talk_rig.py --selftest` は `perf-loop.ps1` の `$SELFTEST_TOOLS` に無い。触るならここへ足すか（`perf-loop.ps1` はウェーブの表の ④ の触るファイルに無いが、ほかの 5 本も触らない）。
10. **spec の名を持つ既定の出力先**: 要件 7.8 は見出しの `spec:` の行だけ。`talk-rig.ps1` の出力先 `target\perf\idle-talk-growth\<Name>\` と `heap-trace.ps1` の既定 `target\perf\idle-memory-growth\heap-1` もコードの中の spec の名。合わせて直すか（直すなら走りの置き場の名も決める）。
11. **外の部品の下の直しを固定する数え方**: 直しが D2D・DWrite・ドライバの下の確保なら、作る回数・呼ぶ回数を数える継ぎ目が要る。今は `composite_reuse_tests.rs` が絵の同一性で数える形だけ。同じ形で足りるか、呼ぶ回数を数える継ぎ目を新しく置くか（直しが決まってからの設計）。
12. **新しい読みの置き場**: `heap_map.py` に足す（案 A）か、新しい核のファイル（案 B の `heap_talks.py` など）を置くか。
13. **走りの 1 コマンドの口**: `talk-rig.ps1` に窓の引数とトークなしを起こさない選びを足すか、`-WithStack` の窓を heap-final2 の形（4＋5 分）へ変えるか、`heap-trace.ps1` を直に起こす手順（検体の写しは `talk-rig.ps1` の関数）にするか。

## 6. 要件の側の気づき（`requirements.md` は直していない）

1. **要件 1.1 の「大きさが記録から分かるとき」**: `HeapFree` は大きさを持たないので、窓の前の塊の解放で大きさが分かるのは `HeapRealloc`（`OldSize`）のときだけ。ほとんどが「分からない解放」になる。「窓の前の確保の解放を数え（生きている量から引く）」の目的（生きている量を正しくする）は、出来事だけでは満たせない見込み。満たし方（決めの項目 1）を要件か設計で決める要がある。
2. **要件 1.2 と 1.7 の向きの逆**: 1.2 は経路を結ぶ相手を全部の塊へ広げ、1.7 は読みを今の約 3 分の 1 にする。読みの遅い側が xperf の記号の解きなら、Python の直しでは 5 分に届かない。届かないときの扱い（仮定 A1 の目安の意味）が要件に無い。
3. **トークの区切りの源と時刻の対応が要件に無い**: 1.2・1.3・1.8 は「トーク」を前提にするが、読みが何からトークを知るか（`run.log`）と、ETL の時刻との対応の精度が書かれていない。「そのトークの間」の区切り（区間か周期か）も決まっていない（決めの項目 4・5）。
4. **要件 1.2 の「古い範囲」**: 記録には窓の前の `HeapExtend` が無いので、古い範囲は名を挙げられない。読みでは「新しい範囲の外の塊」（別のヒープ・大きな塊の直の確保を含む）として扱うことになる。用語の定義と合うかの確かめが要る。
5. **要件 6.1 の `areka_steps=0`**: 上流 7.2 のとおり、記録は最後のトークの直後に止まるので、最後の 1〜2 トークの塊と通り道の今の塊が留め具に残り、今の式（変えない＝6.3）ではそれも数える。0 には作りの上ほぼ届かず、完了は 6.2 の道（残る段を根拠つきで示す）になる見込み。要件の文としては正しいが、期待をそろえておく価値がある。
6. **要件 4.2 の「areka の描画の呼び出しの時刻」**: 今の記録にはその出来事が無い。源（決めの項目 7）を決めないと満たし方が定まらない。
7. **要件 7.3 と仲介役の書き換え**: 記録の形を変える案を取ると、メインの作業コピーの install では書き換えた仲介役が入らない（決めの項目 8）。
8. **要件 7.8 の範囲**: 見出しの `spec:` の行のほかに、出力先の既定の道（`perf\idle-talk-growth\`・`perf\idle-memory-growth\heap-1`）と `perf-loop.ps1` の `$SELFTEST_TOOLS` の `Task` の欄（`idle-alloc-churn 2.3` ほか・どこからも読まない注記の値）も spec の名を持つ。どこまで直すかが要件では見出しに限られている（決めの項目 10）。
9. **brief の古い記述**: brief の「Adjacent」は `text-reveal-fade` を挙げるが、これは着地済みで、同じウェーブの emo-text の持ち主は `balloon-scroll-fade`（要件はこちらで正しい）。brief の Approach の「`-DelayMinutes 4 -TraceMinutes 5`・exe-final と同じ組み方」は heap-final2 の窓で、`talk-rig.ps1 -WithStack` の窓（2＋4 分）とは違う。

## 7. 規模と危うさ

- 規模: **M〜L**。道具の直し（窓の前の解放・全部の確保の経路・トークの区切りと時刻の対応・書き出し・自己較正・走りの口）で 4〜6 タスク、速さの調べと直しで 1〜2、走りと帰属と判定表で 2〜3、直しと檻は帰属しだいで 0〜6、最後の判定 1。brief の 8〜14 の見立ての上の側に寄る。
- 危うさ: **中〜高**。ETL の読みの速さの律速と時刻の対応の源が未知で、ドライバ（`igd10umt64xe.dll`）の中はソースが無く観測の事実でしか判定できない。直しの道（wintf の描画）は既存の型（`reuse`・`spare`・`composite_reuse_tests.rs`）に乗れるので、帰属が areka の側を指す場合の危うさは低い。

## 8. 設計へ持ち越す調べ（Research Needed）

- R1: `xperf -symbols -a dumper` 単独の流しの速さと、Python の行の読みの速さの分け（`heap-map.py` の `SCANNED lines=… lines_per_sec=…` と、出力を捨てる dumper 単独の時間を同じ ETL で比べる）。記号なしの dumper の速さも同時に。
- R2: ETL の時刻（dumper の `TimeStamp`）と実時計の対応の源（記録の頭の始めの時刻を xperf・tracerpt で読めるか、ETL の頭を自前で読むか）。
- R3: `HeapExtend`／`HeapContract` の `AllocatedSize` がヒープごとの確保済みの量として、窓の中の確保と解放の差と合うか（`HeapHandle` ごとに分ける要があるか）。
- R4: ヒープの写し（WPR の heap snapshot）を xperf の dumper か手元の道具で読めるか、仲介役でどう起こすか、起動の前の設定の要否。
- R5: 経路を全部の確保に結んだときの Python の重さ（`Stack` の行の解きの数）と、生き残りだけに結ぶ 2 段の重さの比べ。
- R6: 描画の呼び出しの時刻の源（経路のフレームで足りるか、DXGI の提供元を足す要があるか）。
- R7: reactor のスレッドと WinUI3 の自前のスレッドが待機のトークでヒープに確保するか（今の main で組んだ実行体の最初の走りで見る）。

## 9. 次の段

- 要件の討議で 5 節の決めの項目と 6 節の気づきを扱い、その後 `/kiro-design idle-talk-growth-followup` で設計へ進む。
