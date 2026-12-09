# 調べの記録: idle-talk-growth

終了時刻は 2026-12-10 18:30（日本時間）。走りの根・ETL・検体の写しは作業木の `target\perf\idle-talk-growth\` の下だけに置き、ここには小さな書き出しだけを置く。

## 1. 走りの一覧

| 名前 | 実行体 | sha256（areka.exe） | git_head | 窓 | 失った buffer / event | 結果 |
|---|---|---|---|---|---|---|
| heap-base | exe-base（写し A） | 187fc786…cecb4d4 | de683448a | probe 36 分・既定の窓（定常の始まり +10 分・20 分）・経路つき。記録の始まり 18:45:15Z（起動 +12 分）・ヒープの出来事の終わりは ETL の 1,355.3 秒（トーク 28 の始まりの 2.3 秒後） | 0 / 0 | 03:33 起動・04:15 終了（`HEAP-TRACE RESULT code=0`）。`HEAP-MAP RESULT code=0 steps=10 areka_steps=10 external_steps=0 unpinned_steps=1 no_stack_steps=0 missing=none`。窓の中のトーク 18 回（talk_id 11〜28）。帰属は 3 節 |
| hour-base | exe-base（写し B） | 187fc786…cecb4d4 | de683448a | hour 60 分 | — | 03:33 起動・54 分目に CPU の採りが 4 回続けて失敗して終了コード 4（`hour-base-FAILED`）。使わない。途中までの読み: steady_talk 43 回・後半 20 回・per_talk_kb=18.5・`mem verdict=inconclusive`（steady_below_required） |
| hour-base2 | exe-base（写し B） | 187fc786…cecb4d4 | de683448a | hour 60 分 | — | 04:31 起動・57 分目に同じ CPU の採りの失敗で終了コード 4（`hour-base2-FAILED`）。判定には使わない。途中までの読み: steady_talk 46 回・後半 22 回・per_talk_kb=22.5・`mem verdict=rising`（steady_sec=3450・後半の傾き 0.0167 MB/分） |
| hour-base3 | exe-base（写し B） | 187fc786…cecb4d4 | de683448a | hour 60 分 | — | 05:30 起動（CPU の採りを直した道具 `d5085f28f` で走り直し）・05:50 に開発者の裁定（1 時間の走りの取りやめ）で止めた。使わない |
| rig-base1 | exe-base | 187fc786…cecb4d4 | de683448a | rig 13 分×2（トークあり 10 秒・なし 86400 秒）・経路なしの記録は起動から 3〜9 分 | — | トークなしの走りが CPU の採りの失敗（`d5085f28f` で直した道具の欠陥）で終了コード 4。仕掛けの結果は出ていない（トークありの走りだけ残る） |
| rig-base2 | exe-base | 187fc786…cecb4d4 | de683448a | 同上 | 0 / 0 | `TALK-RIG RESULT code=0 elapsed_sec=957 talks_on=60 talks_off=0 per_talk_kb=98.9 on_per_talk_kb=99.5 off_per_min_kb=3.18 steps=21 extents_per_talk_kb=48.5 match=no ratio=4.42`（基準は hour-base2 の途中の 22.5 KB）。2 節 |

- exe-base: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で `cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc` を組み（`Cargo.toml` は変えない）、`target\perf\idle-talk-growth\exe-base\` へ写した。sha256 は同じフォルダの `sha256.txt`。areka.pdb `041c9c41…`・areka-shiori-host.x86.exe `fdfbee9b…`。
- 組んだ木は origin/main（#585 まで）を取り込んだ後のもの。作業中の檻の変更は試験の中だけで、実行体には入らない。

## 2. 測りの仕掛けの較正

rig-base2（exe-base・12-10 05:28〜05:44 ごろ）の数:

| 項目 | 値 |
|---|---|
| 温めの後のトーク数 | トークあり 60 回・トークなし 0 回（窓 10.0 分＝定常の始まり＋2 分から） |
| 窓の中の増え | トークあり 5.828 MB・トークなし 0.031 MB |
| トーク 1 回あたり（`per_talk_kb`・ありとなしの差） | 98.9 KB |
| トークありの 1 回あたり（`on_per_talk_kb`） | 99.5 KB。基準（hour-base2 の途中の 22.5 KB）の 4.42 倍で `match=no` |
| トークによらない 1 分あたり（`off_per_min_kb`） | 3.18 KB |
| 経路なしの段の数（`steps`） | 21（`extents_per_talk_kb=48.5`・失った buffer / event 0 / 0） |
| 走りの時間の内訳 | 全体 957 秒＝写し（実行体・検体）数秒・2 本の同時の走り 13 分（起動から定常まで約 1 分・温め 2 分・窓 10 分）・heap-map と読み 約 3 分。15 分を少し超えた |

- 合わない形: トークありの毎分の底は 3 分目 247.95 MB から 6 分目 248.50 MB まで緩く上がり、6〜7 分目の間に 1 度だけ 3.3 MB 跳ねて（251.77 MB）、その後はまた緩い（12 分目 252.19 MB）。窓の増え 4.2 MB のうち 3.3 MB がこの 1 度の跳ねで、回帰の傾きはそれに引かれる。同じ実行体の rig-base1 のトークありの走り（トークなしは rig-base2 の物を借りて読み直した）は跳ねが無く、`on_per_talk_kb=13.0`（比 0.58）。温めを 300 秒・420 秒に延ばして読み直すと rig-base1 は 14.7・15.4 KB、rig-base2 は 73.7・16.2 KB（420 秒で窓が跳ねの後になり比 0.72）。走りごとの 1 度の跳ねの有無で 1 回あたりが 6〜7 倍ぶれ、温め・窓の位置を動かしても安定して ±30% に入る形は見つからなかった（読み直しは道具の既定を変えずに行い、仕掛けの数は変えていない）。
- 決め（12-10 05:50）: 1 時間の走りは開発者の裁定で取りやめ（12-10 05:50・静かな机は用意できず、1 時間は長すぎる）。較正の基準が無いので、ここからは檻の数と経路つきの短い記録で採否を決める。仕掛けの数（`per_talk_kb` ほか）は直しの採否に使わない。rig-base3 以降の走りは起こしていない。

## 3. 段ごと・塊ごとの帰属

### 3.1 読み方

- 入力は `target\perf\idle-talk-growth\heap-base\heap-map\`（`heap-map.py` が exe-base-A の `areka.pdb` で読んだもの）。経路の名前は「最も内側の areka.exe のフレーム」で、`areka-called` はその下で外のライブラリ（D2D・DComp・ドライバ）が確保した塊、`external-thread` は areka のフレームが無いスレッドの塊。
- 時刻の合わせ: 段の時刻（ETL の秒）＝記録の始まり（18:45:15.148Z）からの秒＋約 32 秒。10 段すべてがトークの始まりの 0.6〜1.3 秒後（段 1 だけ 6 秒後）に始まる。段は、トークの最中の一時の山が既にある空きに入りきらず、ヒープが新しい範囲を取ったもの。
- 記録の終わり: ヒープの出来事は ETL の 1,355.27 秒で終わる。トーク 28（1,353.0 秒に始まり 1,357.3 秒に終わる）の最中で、留め具（記録の終わりに生きている塊）には、走り中のトーク 28 の塊（1,352.9 秒より後の確保）と、それより前のトークの残りが混じる。下の表は確保の時刻で 2 つに分けた。
- 止めの落ち方: 止めは「20 分の後の最初の `steady_talk_done` の 30 秒後」（トーク 27 の終わり＋30 秒）に出たが、止めの遅れでトーク 28 の最中に落ちた。段 7・8・10 は走り中のトーク 28 の塊だけで areka に帰り、段 9 は留め具 0 で範囲の最も埋まった時点の塊で areka に帰っている。最後の判定の記録が同じ落ち方をすると、`areka_steps` が残りでなく走り中の山を数える。
- 見えない所: `heap-map-steps.txt` は新しい範囲に入った塊しか出さず、古い範囲に残る塊は見えない。`heap-map-extents.txt` の `live_kb` は窓の前に確保された塊の解放を引かない（`heap_map.py` の `_free` は窓の中で確保した塊だけを引く）ので、窓の前の物を窓の中で置き換えるだけで上がる。トーク 1 回あたりの残りの量には使わない。

### 3.2 段ごとの帰属（既定の窓・10 段・2,220 KB）

| 段 | ETL の秒 | トーク（始まりからの秒） | 足した KB | 山を作った塊（どれも 1 ms 前後で解放） | 留め具のうち走り中のトーク 28 の塊 | 留め具のうちそれより前の残り | 帰し方 |
|---|---|---|---|---|---|---|---|
| 1 | 83.0 | 11（+6） | 28 | 行の絵を作る `viewbox_draw::record::sync_lines` の閉包の下の 10〜14 KB（areka-called）・`present_places`・`sakura::lexer::scan` 9 KB・`render_surface`・`dola::cue::runtime::CuePlayer::register_sink` | 16 個・257 B | 23.4 KB＝ドライバのスレッド（`igd10umt64xe.dll`・スレッド 42552）の 16,423 B×1 と 256 B×26、`render_surface` の下の 24／16 B×15（トーク 26・27） | areka の山＋D2D とドライバのスレッドの留め具 |
| 2 | 152.6 | 12（+0.6） | 44 | `SurfaceComposite::compose` の下 261 KB・`sync_lines` 192 KB | 7 個・10.8 KB | 18.4 KB＝ドライバのスレッドの 256 B×30、1,536 B×7（`render_surface`×3・`sync_lines`×2・`GpuAtlas::leaf_with`×1・wintf の bevy の系×1。すべてトーク 26・27） | 同上 |
| 3 | 440.6 | 16（+0.6） | 204 | `sync_lines` 1,041 KB・`CuePlayer::register_sink` 912 KB・`lexer::scan` 121 KB・`present_places` 118 KB | 255 個・124 KB | 28.4 KB＝`DWriteMetrics::measure_default` の 12,816 B×1（トーク 17）、ドライバのスレッドの 256 B×44、`ID2D1DeviceContext::CreateBitmap` の下の 479 B×9（見えた 9 トーク（16〜26 のうち）に 1 つずつ） | areka（479 B・12,816 B）＋ドライバのスレッド |
| 4 | 523.3 | 17（+1.3） | 28 | `sync_lines` 322 KB・`CreateBitmap` 212 KB・`SurfaceComposite::present` 118 KB | 2 個・3.4 KB | 1.7 KB＝`render_surface` の下の 1,711 B×1（トーク 27 の後の待機） | areka の山＋D2D の留め具 |
| 5 | 598.1 | 18（+1.0） | 36 | `sync_lines` 483 KB・`present` 323 KB・`CreateBitmap` 233 KB・ntdll 108 KB | 6 個・10.3 KB | 59.3 KB＝ntdll だけの経路の 54,200 B×1（スレッド 33200・areka のフレーム無し・トーク 25 の後の待機）、`render_surface` の下の 1,711 B×3（同上） | 同上＋外のスレッド |
| 6 | 980.7 | 23（+0.7） | 96 | `sync_lines` 495 KB・std の通り道の `mpmc::list::Block<TalkCommand>` 348 KB（6,208 B の塊）・`areka::main` の下の外 287 KB | 55 個・9.2 KB | 0.9 KB＝ドライバのスレッドの 20／16 B×29、bevy の系の 24／16 B×8、`line_layout_for` の 48 B×2、`CreateBitmap` の下の 24 B×2（トーク 25〜27 と、その後の待機） | 同上 |
| 7 | 1,070.6 | 24（+0.6） | 32 | `sync_lines` 254 KB・`mpmc` の Block 161 KB | 1 個・2.8 KB（`apply_held`） | 0 | 走り中のトーク 28 の塊だけ |
| 8 | 1,205.8 | 26（+0.8） | 212 | `sync_lines` 392 KB・`CuePlayer::register_sink` 136 KB・`mpmc` の Block 56 KB | 45 個・73 KB | 0 | 走り中のトーク 28 の塊だけ |
| 9 | 1,293.7 | 27（+0.7） | 44 | `sync_lines` 149 KB | 0（`unpinned`） | 0 | 留め具無し（範囲の最も埋まった時点の塊で areka） |
| 10 | 1,354.3 | 28（+1.3） | 1,496 | 留め具そのもの | 490 個・1,236 KB＝ドライバのスレッド 826 KB と `areka::main` の下の外（D3D・DComp・ドライバ）386 KB。50,479 B の塊が両方で 20 個（areka-called 8・external-thread 12）。全部 1,354.7〜1,355.3 秒の確保 | 0 | 走り中のトーク 28 の一時の山 |

- まとめ: 10 段とも、トークの最中の一時の山（行の絵の下回り・`CuePlayer` の受け口の登録・std の通り道の塊・字句の読み）が新しい範囲を取ったもので、山の塊は全部すぐ解放される。範囲を留めているのは小さな長生きの塊である。段 7〜10（1,784 KB）は、それより前の残りが 0 で、止めがトーク 28 に落ちたための走り中の山。段 1〜6（436 KB）を留める前のトークの残りを、3.3 で持ち主へ帰した。
- 外のスレッドの確保だけの段は無い（`external_steps=0`）。どの段にも areka の山か areka-called の留め具がある。

### 3.3 トークごとに残る塊の帰属（前のトークの残り）

| 塊 | 分類・スレッド | 持ち主（確保の場所） | 寿命（記録の中） |
|---|---|---|---|
| 479 B×9 | areka-called・UI スレッド 37504 | `SurfaceComposite::new` の `CreateBitmap` の下のドライバ（`igd10umt64xe.dll`）の中。経路は 3.4 | トークの始まりの 2〜5 秒後に 1 つずつ確保（トーク 16・17・18・21・22・23・24・25・26）。トーク 19・20・27 に 479 B が見えないのは、`heap-map-steps.txt` が新しい範囲に入った塊しか出さないためで、その回に確保したかは分からない。同じトークで 2 つ目に確保した物はドライバが解放した（`0x…e0acc0` は `free_ms=874679.866`、`0x…e091a0` は `free_ms=1287687.038`）ので、ドライバの側の上限のある控えである余地は残る。**約 13 分の窓で 9 個が解放されず残った** |
| 256 B（ほか 20／16 B） | external-thread・スレッド 42552（`igd10umt64xe.dll`＝Intel の GPU ドライバ） | ドライバが自分のスレッドで確保する塊 | トーク 17〜23 は 1 回に 6〜23 個（1.5〜5.9 KB）が記録の終わりまで生きる。トーク 24・25 は 3 個・36 個（0.8 KB・2.4 KB。25 は 20／16 B の小さな塊）が残り、トーク 26・27 は同じ範囲で 386 個を確保して 1 個も残さない（全部 0.2 秒以内に解放） |
| 12,816 B×1 | areka・UI スレッド | `areka_emo_text::draw::metrics::DWriteMetrics::measure_default` → `ProbeCache::keep`（字の幅の控えの、台詞をまたいで残す段 `kept: HashMap<(CondId, char), GlyphProbe>`） | トーク 17 で新しい字が入り表が伸びた 1 回。記録の終わりまで生きる |
| 1,536／1,711／24／16 B | areka-called・UI スレッド | `wintf::ecs::graphics::systems::render::render_surface` と、wintf の bevy の系（`GraphicsCore` を引く系）の下の D2D・DComp | 記録の終わりに生きるのはトーク 26 より後の物だけ。それより前の同じ大きさの塊は 47〜84 秒（次か次の次のトーク）で解放 |
| 1,536 B×2・24 B×2 | areka-called・UI スレッド | `sync_lines` の閉包と `CreateBitmap` の下（行の絵の D2D の中） | 生きるのはトーク 27 の物だけ。前のトークの同じ塊は 68〜85 秒（次のトーク）で解放。行の絵の 47 B の塊も同じく次のトークで解放（寿命 72 秒など） |
| 1,536 B×1 | areka-called・UI スレッド | `areka_emo_present::gpu_atlas::GpuAtlas::leaf_with`（element ごとの葉の命令の列 `leaves[element]`） | トーク 26 で初めて描いた element の 1 回 |
| 48 B×2 | areka・UI スレッド | `areka_emo_text::viewbox_draw::ViewboxExecutor::line_layout_for`（行の TextLayout の控え） | トーク 27 の後の待機の 1 回。前のトークの物は残っていない |
| 54,200 B×1 | external-thread・スレッド 33200 | ntdll だけの経路（areka のフレーム無し） | トーク 25 の後の待機に 1 回。同じ経路は記録の中で 2 回（1 回は解放） |
| 16,423 B×1 | external-thread・スレッド 42552 | ドライバのスレッド | トーク 14 に 1 回 |

- 檻と既に分かっていたこと（3.2・3.3 と同じ持ち主の確かめ）:
  - emo-text の字の幅の控え（`ProbeCache`）は新しい字で伸びる。上限は重みの合計 4 MiB（`draw_probe_cache.rs` の `PROBE_CACHE_CAP_BYTES`）。
  - UI 側の着せ替えの合成の控え（`areka-emo-present` の `cache.rs` の `ComposeCache`・容量 `CAPACITY = 3` の LRU）と `presenter/hub.rs` の `last_show` の BindSet は、着せ替えの組が変わると 40／48 B で入れ替わる。`areka_emo_compose::plan_mix::push_items` の計画の `Vec` は 1 回だけ +704 B 伸びる。
  - emo2 の SHIORI の檻は、温めの後の 2 本目のトークにだけ決まって 48 B を 1 つ残し、3 本目以降は 0。持ち主は特定していない（檻の確保の場所を採るには試験の写しに手を入れる要があり、この調べでは行わなかった）。

### 3.4 479 B の呼び手

- 確かめ方: `heap.etl` を `xperf -i … -symbols -a dumper -range 525928000 525929000`（exe-base-A の `areka.pdb`）で 1 ms だけ書き出し、トーク 17 の 479 B（番地 `0x000001daf7e07e40`・ETL の 525,928.504 ms）の確保の経路を全部読んだ。
- 経路（内側から）: ntdll → `igd10umt64xe.dll`（Intel の GPU ドライバ・12 フレーム）→ `d3d11.dll`（12 フレーム）→ `d2d1.dll`（7 フレーム）→ `areka_emo_text::bindings::ID2D1DeviceContext::CreateBitmap` → `wintf::ecs::graphics::composite::create_bitmap` → `SurfaceComposite::storage` → `SurfaceComposite::new` → `wintf::ecs::graphics::systems::render::render_surface` → bevy の単一スレッドの実行 → `EcsWorld::try_tick_world` → `wndproc_typed` → `areka::main`。
- 持ち主: 描画面ごとの合成の入れ物 `SurfaceComposite`（`crates/wintf/src/ecs/graphics/composite.rs`）。`render_surface`（`systems/render.rs`）は描画面の大きさが変わると古い入れ物を捨てて（`*slot = None`）`SurfaceComposite::new` で作り直し、`storage` が入れ物の絵（`D2D1_BITMAP_OPTIONS_TARGET`）と 1×1 の写し先（`CPU_READ | CANNOT_DRAW`）の 2 枚を `CreateBitmap` で作る。バルーンの大きさはトークごとに変わるので、トークの始まりに 1 回（2 つの描画面が変わるトークは 2 回）作り直す。
- 残る物: D2D の絵の作りに伴ってドライバが UI スレッドで確保する 479 B。areka の側は古い入れ物を捨てているが、ドライバの中のこの塊は記録の中で解放されない。ドライバの中の仕組み（ソースは無い）は確かめられない。
- ほかの帰属の物: `text-reveal-fade` の持ち物（`viewbox_draw*.rs` ほか）ではない。`crates/wintf/` は同じウェーブのほかの spec の触るファイルに無く、この spec で直してよい。

### 3.5 7 つの道の外の道

- 帰属で 7 つの道の外の道は見つからなかった。段と残る塊はどれも、トークの台本を流して字と面を描く道（emo2 の実の台本・箱の文字）の中にある。
- 直す相手の `SurfaceComposite` の作り直しは、描画面の大きさが変わるトークの道の中で起きる。ただ残る塊は GPU ドライバの確保で、Rust の確保を数える檻には映らない。そのため道の檻は足さず、作る回数を数える決定論テストで固定する（6.1）。

## 4. リークの判定表

| 持ち主 | 確保の場所 | 寿命 | 解放の仕組み | 使い回しの仕組み（上限・使い回しの点） | 定期的な回収（何が・いつ） | 待機の中で起きるか | 判定 | 根拠 |
|---|---|---|---|---|---|---|---|---|
| 描画面の合成の入れ物 `SurfaceComposite` の作り直しでドライバに 見えた 9 トークに 1 つずつ残った 479 B（3.3 の 1 行目・3.4） | `wintf::ecs::graphics::systems::render::render_surface` → `SurfaceComposite::new` → `storage` → `create_bitmap` → `CreateBitmap` → d2d1 → d3d11 → `igd10umt64xe.dll`（UI スレッド） | トークの始まりの 2〜5 秒後に 1 つ。約 13 分の窓で 9 個が解放されず残った。同じトークで 2 つ目に確保した物はドライバが解放した（`0x…e0acc0` は `free_ms=874679.866`、`0x…e091a0` は `free_ms=1287687.038`）。トーク 19・20・27 に見えないのは `heap-map-steps.txt` が新しい範囲の塊しか出さないためで、その回に確保したかは分からない | areka の側は描画面の大きさが変わると古い入れ物を捨てる（`*slot = None`）。ドライバの中の解放は、2 つ目の塊のほかは記録の中に見えない | areka の側には無い（大きさが変わるたびに作り直し、前の入れ物を使い回さない）。ドライバの側の上限のある控えである余地は残る | 見えない | — | **直す相手**（ドライバの中の解放の仕組みは確かめられない（推定）。areka 側でトークごとの作り直しを止めればこの塊は生まれないので直す相手にする） | heap-base の段 3 の範囲で、トーク 16・17・18・21〜26 に 1 つずつ確保され、約 13 分の窓で 9 個が解放されず残った。経路は 3.4 |
| GPU ドライバ（`igd10umt64xe.dll`・Intel）が自分のスレッドで残す 256 B ほか | ドライバのスレッド 42552（areka のフレーム無し） | トーク 17〜25 は 1 回に 3〜36 個が記録の終わりまで生きる | ドライバの中（ソースは無い） | トーク 26・27 は同じ範囲で 386 個を確保して全部 0.2 秒以内に解放＝伸びが止まっている | 不明 | — | リークでない（areka の直す対象の外。外の部品が自分のスレッドで行う確保） | 要件 2.6 の外のスレッドの確保。areka のコードが呼ぶ箇所が経路に無く、作りで直せない。伸びは記録の後半で止まった。外のスレッドの確保だけの段は無い（`external_steps=0`）ので重点改修項目には入れない |
| 字の幅の控え `ProbeCache` の残す段（12,816 B） | `areka_emo_text::draw::metrics::DWriteMetrics::measure_default` → `ProbeCache::keep`（`kept: HashMap<(CondId, char), GlyphProbe>`） | ランタイムの寿命（新しい字で表が伸びる） | 上限に届くと `admit` が古い台詞の段 → 残す段（`drop_kept`）→ 自分の台詞の段の成功の順に表を丸ごと手放す | 上限 4 MiB（重みの合計・`PROBE_CACHE_CAP_BYTES`）。手放した字は要るときに測り直す | 上限に届いたとき（`admit`） | 起きる（トークで新しい字が来たとき。字が尽きれば伸びない） | リークでない（上限のある控えの満ちる途中） | `crates/areka-emo-text/src/draw_probe_cache.rs` の `PROBE_CACHE_CAP_BYTES`・`admit`・`drop_stale_talks`・`drop_kept` |
| UI 側の着せ替えの合成の控え `ComposeCache` と `last_show` の BindSet | `crates/areka-emo-present/src/cache.rs`（`ComposeCache::insert`）・`presenter/hub.rs`（`last_show`） | 着せ替えの組が変わるたびに 40／48 B が入れ替わる | 満杯で新しい鍵なら最も古い 1 件を捨てる・`last_show` は次の提示で置き換え | `CAPACITY = 3` の LRU（`take_recycled` で捨てる席の確保を回収） | 置き換えのたび | 起きる（トークの着せ替え） | リークでない（上限のある控え） | `cache.rs` の `CAPACITY`・`insert`・`take_recycled`。`presenter/show_alloc_tests.rs`・`presenter_cache_capacity_tests.rs` が固定 |
| `areka_emo_compose::plan_mix::push_items` の計画の `Vec` | `crates/areka-emo-compose/src/plan_mix.rs` の `push_items` | 1 回だけ +704 B（容量が要る大きさまで伸びる） | 持ち主の寿命で解放 | 伸びた容量を次の計画で使い回す | — | — | リークでない（上限のある控え。2 度目は伸びない） | SHIORI の檻の調べ（5 節の決めの記録） |
| emo2 の SHIORI の檻の 2 本目のトークに残る 48 B | 未特定（UI のフレームを回さない檻の区間の中の Rust の確保） | 温めの後の 2 本目のトークで 1 回。3 本目以降は 0 | — | 一度伸びた物を以後使い回すと見る | — | — | リークでない（1 回限りの伸び。繰り返さない） | 檻（`alloc_talk_shiori_tests.rs` の `residue`）が 3 本目で残り 0 を固定。トークを重ねても増えないので、伸び続ける物ではない。持ち主は特定していない |
| wintf の描画の系の下の D2D・DComp の塊（1,536／1,711／24／16 B） | `wintf::ecs::graphics::systems::render::render_surface` と bevy の系（`GraphicsCore` を引く系）の下 | 次か次の次のトークまで（47〜84 秒） | D2D・DComp の中で、後のトークの描画で解放 | 前のトークの塊が後のトークで解放され、記録の終わりに残るのはトーク 26 より後の物だけ | 後のトークの描画 | 起きる（トークのたび） | リークでない（一時の高水位。次のトークで置き換わる） | 3.3 の寿命。トーク 11〜25 の同じ大きさの塊は全部解放されている |
| 行の絵の D2D の塊（`sync_lines` の下の 1,536 B・`CreateBitmap` の下の 24／47 B） | `areka_emo_text::viewbox_draw::record::sync_lines`（`viewbox_draw_record.rs`） | 次のトークまで（68〜85 秒・47 B は 72 秒など） | 次のトークの台詞の切れ目で行の絵を捨てて解放 | 次のトークの行の絵に置き換わる | 台詞の切れ目（`request_clear`） | 起きる | リークでない（一時の高水位） | 記録の終わりに残るのはトーク 27 の物だけ |
| GPU のアトラスの葉の命令の列（1,536 B） | `areka_emo_present::gpu_atlas::GpuAtlas::leaf_with`（`leaves[element]`） | 装置の寿命 | 装置を作り直すと捨てる | `leaves` は `vec![None; atlas.len()]` で element の数で上限。初めて描く element で 1 度だけ作り、以後は使い回す | — | 初めて描く element のときだけ | リークでない（上限のある控えの満ちる途中） | `crates/areka-emo-present/src/gpu_atlas.rs` の `leaves`・`leaf_with` |
| 行の TextLayout の控え（48 B×2） | `areka_emo_text::viewbox_draw::ViewboxExecutor::line_layout_for` → `LineLayoutStore` | 台詞の切れ目まで | `request_clear` の `line_store.clear()` | 同じ行の鍵で使い回す | 台詞の切れ目 | 起きる | リークでない（台詞の寿命） | 記録の終わりに残るのはトーク 27 の後の物だけ。`viewbox_draw.rs` の `request_clear` |
| ntdll だけの経路の 54,200 B と、ドライバのスレッドの 16,423 B | 外のスレッド（33200・42552。areka のフレーム無し） | それぞれ 1 回 | — | — | — | — | リークでない（1 回限り。トークごとに増えない） | 窓の中で同じ経路の塊が増え続けない（54,200 B は 2 回のうち 1 回解放） |
| トークの一時の山（段を作った塊） | `sync_lines` の下の行の絵の下回り（10〜35 KB）・`dola::cue::runtime::CuePlayer::register_sink`・std の通り道の `mpmc::list::Block<TalkCommand>`（6,208 B）・`sakura::lexer::scan`・`SurfaceComposite::compose`／`present`。段 10 の走り中のトーク 28 のドライバのスレッドの塊 826 KB と、`areka::main` の下の D3D・DComp・ドライバの塊 386 KB（50,479 B の塊が 20 個）も同じ山で、記録の終わりがトークの最中に落ちたため生きて見える | 1 ms 前後（段 10 の塊は記録の終わりまでの 0.6 秒） | 使い終わりで解放 | ヒープの空きへ戻り、後のトークの山が使う | — | 起きる | リークでない（一時の高水位） | 3.2 の「山を作った塊」は全部解放されている。段が残るのは 3.3 の小さな長生きの塊が範囲を留めるため |

### 直す相手（6.1 へ渡す一覧）

1. `crates/wintf/src/ecs/graphics/composite.rs` の `SurfaceComposite`（`systems/render.rs` の `render_surface` の作り直し）。描画面の大きさがトークごとに変わるたびに入れ物の絵と 1×1 の写し先を作り直し、ドライバに 1 回 479 B が残る。直しの向き（設計の FixSlot の選び順の ⑶）: 入れ物を大きさが変わるたびに作り直さず、要る大きさを収める絵を上限つきで使い回す。1×1 の写し先は大きさに依らないので作り直さない。直しは `CreateBitmap` の回数を数える決定論テストで固定する（要件 3.10）。

- ほかの持ち主は、上の表の根拠でリークでない。ただし 3.1 の「見えない所」のとおり、古い範囲に残る塊はこの読みに出ない。hour-base の途中の読みの 1 回あたり 18.5 KB に対して、ここで見えたトークごとの残りは areka の側で 1 回 0.5 KB、ドライバのスレッドで 1 回 0〜5.9 KB で、差は説明できていない。

## 5. 決めの記録

- 2026-12-10 00:35 基準の走りの起動を、並走の release（v0.2.1）の全体テストと起動の確かめが終わるまで遅らせる（開発者の指示。全体テストの CPU とメモリの負荷で基準の数字が乱れるため）。終わりの知らせを受けて起こす。
- 2026-12-10 03:32 release は全体テストの赤で開発者の判断待ちになり、机を返して何も走らせていない。基準の走りを今起こすかを開発者に尋ねたが、03:32 まで返事が無く、推奨案（今起こす・release の回し直しは hour-base の終わり 04:35 ごろまで待ってもらう）で進めた。2 本は 03:33 に起動した。
- 起動の時点で、実機を使わない檻の決定論テスト（cargo test）が並んで走っている。CPU の採りは判定に使わず、メモリの観測だけに使う。
- 檻の「長いトークが温めの容量を越える」は、台本の数（選択肢・装飾の切り替え・改行が温めの数の 4 倍以上）の下限で主張する。容量そのものは檻から見えない。実の検出力は高水位の比べが持つ（選択肢の長いトークの 368 B の赤で確かめた）。
- 檻の選択肢の台本は `\![set,choicetimeout,0]` で時間切れを外す（足場の時刻が実時計より先へ進むので、既定 30 秒が区間に来うる）。時間切れの道は箱・時間切れの檻が受け持つ。

- SHIORI を通る檻（emo2・汎用・毎秒の往復）は、トークの最中に UI のフレームを回さず、トークの終わりの 2 フレームで着せ替えの合図をまとめて畳む。フレームを回すと、合図と UI のフレームが実時計で競り、途中の着せ替えの組の合成（`areka_emo_compose::plan_mix::push_items` の計画の Vec が 1 回だけ +704 B、`ComposeCache`〈容量 3 の LRU〉と `last_show` の BindSet が 40/48 B で入れ替わる）が走りごとに変わって、同じ入力で同じ数にならないため。どちらも上限のある控えでリークでない。このため SHIORI の檻は UI 側の途中の着せ替えの合成を数えない。そこは `crates/areka-emo-present/src/presenter/show_alloc_tests.rs` と `presenter_cache_capacity_tests.rs` が受け持つ（コマ違いの巡り）。「emo2 の檻が緑＝着せ替えの提示に残りなし」とは読まない。
- emo2 の SHIORI の檻は、温めの後の 2 本目のトークにだけ決まって 48 B を 1 つ残す（3 本目以降は 0）。檻は空回しの 2 区間の後の 3 本目で 0 を主張する。48 B の持ち主は帰属（3 節）で調べる。
- 04:31 hour-base は CPU の採りの失敗（並べて回した cargo の檻とヒープの読みの負荷の重なりと見る）で使えないので、設計の決まりどおり走り直す（hour-base2）。
- 05:30 hour-base2 も同じ失敗で落ちた。原因はほかの areka（檻の試験の実行体 areka-<hash>.exe・SHIORI の手伝い・並べた走り）の出入りで Get-Counter の標本が無効になり、呼び出しごと失敗する道具の作り。道具を直し（`d5085f28f`：無効な標本は捨て、測る相手が無事なら採りを続ける）、hour-base3 を走り直す。較正の比べには、hour-base3 が出るまで hour-base2 の途中の per_talk_kb=22.5 を仮に使う。
- 05:50 開発者の裁定:「静かな机が用意できることはありえない。1 時間の計測は長すぎる。諦める」。1 時間の走り（hour-base3 は止めた・最後の hour-final も起こさない）と、それを基準にする較正をやめる。直しの採否と最後の判定は、檻の数（残骸 0・較正・高水位）と経路つきの短いヒープの記録（段の数と持ち主）で決める。
- 同日の開発者の指摘:「要件では 10 分で計測を終わらせるよう言った。設計の都合で 15 分まで伸びたのは了承したが、1 時間を了承したことは一度もない」。1 時間の走りを計画に載せて回したのはこちらの誤り。以後の測りの 1 回は 15 分以内（測りの仕掛け・経路つきの短い記録）だけにする。

## 6. 直しの一覧と申し送り

- text-reveal-fade の持ち物（12-10 00:50 の知らせ・正本は共有メモ `side-session-notes\local_6baf2b16-e50b-4312-8f80-575f5c598ea8\text-reveal-fade-touched-files.md`）: 設計の一覧に `actor_decoration.rs`・`viewbox.rs`・`viewbox_draw_render.rs`・`viewbox_draw_glyphs.rs` が加わり、`actor_box.rs`・`viewbox_draw_nodes.rs` は外れた。帰属がこの持ち物を指したら直さずに申し送る。外れた 2 つはこの spec で直してよい。
- 直し 1（描画面の合成の入れ物の作り直し・4 節の直す相手 1）: 取り除く塊＝`SurfaceComposite::new` → `storage` → `CreateBitmap` の下でドライバに 1 トーク 1 つ残る 479 B。仕組み＝選び順の ⑶ 上限つきの使い回し。描画面の大きさが変わると `SurfaceGraphics::set_surface` が入れ物を捨てていたのを、控え（`spare`）へ移し、`render_surface` が次に作る回に控えを今の大きさへ直して使う。入れ物の絵は縦横それぞれ今までの最大へだけ伸ばし（縮めない）、収まる間は `CreateBitmap` を呼ばない。1×1 の写し先は作り直さない。上限＝その描画面がこれまでに要した最大の大きさ（その時点で要った分で、それ以上は持たない）。控えは描画面を放す・装置の失い（`clear`）・合成の失敗で捨てる。写し・読み戻しは描画面の大きさで切る。まとめの作業用の範囲は絵の大きさで切るが、画素ごとの混ぜなので描画面の内側の結果はバイトで同じ（テストで固定）。固定するテスト: 大きさ A→B→A→B で絵を作るのは伸びる回だけ・1×1 の写し先は同じ物（作る回数を絵の同一性で数える）、使い回した入れ物の読み・写しが作りたての入れ物とバイトで一致し描画面の外を出さない。

### 直さなかった物と渡し先（4 節の判定表から）

- 直さずに「リークでない」と報告する物（上限のある控え・定期的に回収される物）。根拠は 4 節の各行:
  - 字の幅の控え `ProbeCache` の残す段（12,816 B）: 上限 4 MiB（`PROBE_CACHE_CAP_BYTES`）、上限に届くと `admit` が表を手放す。渡し先: 報告のみ。
  - `ComposeCache`（`CAPACITY = 3` の LRU）と `last_show` の BindSet（40／48 B）: 着せ替えの組が変わるたびに入れ替わる。`show_alloc_tests.rs`・`presenter_cache_capacity_tests.rs` が固定。渡し先: 報告のみ。
  - `areka_emo_compose::plan_mix::push_items` の +704 B: 1 回だけの容量の伸びで、以後は使い回す。渡し先: 報告のみ。
  - `GpuAtlas::leaf_with` の 1,536 B: `leaves` が element の数で上限。初めて描く element で 1 度だけ。渡し先: 報告のみ。
  - 行の `TextLayout` の控え（48 B×2）: 台詞の切れ目（`request_clear`）で捨てる。渡し先: 報告のみ。
  - SHIORI の檻の 2 本目に残る 48 B: 1 回限りで、3 本目以降は 0（檻が固定）。持ち主は特定していない。渡し先: 報告のみ。
  - wintf の描画の系の下の D2D・DComp の塊と、行の絵の D2D の塊: 次か次の次のトークで解放される一時の高水位。渡し先: 報告のみ。
  - GPU ドライバ（`igd10umt64xe.dll`・Intel）が自分のスレッド 42552 で残す 256 B ほか: 外の部品が自分のスレッドで行う確保で、areka のコードが呼ぶ箇所が経路に無い。トーク 26・27 は同じ範囲で 386 個を確保して全部 0.2 秒以内に解放し、伸びは記録の後半で止まった。外のスレッドの確保だけの段は無い（`external_steps=0`）ので、要件 2.6 の段にも当たらない。渡し先: 報告のみ（4 節のとおり重点改修項目には入れない）。
  - ntdll だけの経路の 54,200 B と、ドライバのスレッドの 16,423 B: 1 回限り（54,200 B は 2 回のうち 1 回解放）。渡し先: 報告のみ。
  - トークの一時の山（段を作った塊）: 全部 1 ms 前後で解放される。渡し先: 報告のみ。
- 外の部品の中に仕組みが無く、公開の型で組めずに直せなかった物（要件 4.6）: 無い。4 節の直す相手（479 B）は直し 1 で作り直しを止めて取り除いた。
- 最後の判定へ渡す確かめ（2 件）: ⑴ 直し 1 の後に `CreateBitmap` の下の 479 B が段に出ないこと、⑵ 4 節末尾の説明できていない差（hour-base の途中の読みの 1 回あたり 18.5 KB に対し、帰属できたのは areka の側で 1 回 0.5 KB・ドライバのスレッドで 1 回 0〜5.9 KB）。渡し先: 7 節の最後の判定。`areka_steps=0` に届かなければ 8 節の重点改修項目と継続の spec の brief へ。
- text-reveal-fade の持ち物のファイルを指した直しは無かった。直した物（直し 1）の持ち主は `wintf`（`composite.rs`・`render.rs`）で、持ち物の外。持ち物のファイルの下にある塊は 3 つだけで、どれも直す相手でない: 行の絵の D2D の塊（`sync_lines`・`viewbox_draw_record.rs`）とトークの一時の山の行の絵の下回り（同じく `sync_lines` の下）は次のトークか 1 ms 前後で解放される一時の高水位、行の `TextLayout` の控え（`line_layout_for`・`viewbox_draw_render.rs`、捨てるのは `viewbox_draw.rs` の `request_clear`）は台詞の寿命の控え（4 節）。相手の brief へ伝える直しの中身は無く、伝言は送らない。

## 7. 最後の判定

## 8. 重点改修項目

- 4 節の判定表で、外の部品の中に仕組みが無く公開の型で組めずに直せなかった物（要件 4.6）は無い。ドライバのスレッドの 256 B ほかは、伸びが止まり外のスレッドだけの段も無い（`external_steps=0`）ため、4 節のとおりリークでないとして 6 節で報告に回した。
- 7 節の最後の判定で `areka_steps=0` に届かなかったときにここへ載せる候補（6 節の「最後の判定へ渡す確かめ」）:
  1. 直し 1 の後に残るドライバの中の解放（479 B）。根拠: 直し 1 は作り直しを止めて塊が生まれない形にしたので、ドライバの中の解放の仕組みは直す対象でなくなった（ドライバのソースは無く、仕組みは確かめられない）。直しの案: 最後の判定の経路つきの記録で `CreateBitmap` の下の 479 B が増えていないことを確かめる。増えていれば、直し 1 の使い回しが効いていない道（大きさが変わる描画面が `spare` を通らない道）を探す。
  2. 説明できていない差（4 節末尾）。hour-base の途中の読みの 1 回あたり 18.5 KB に対し、ここで帰属できたトークごとの残りは areka の側で 1 回 0.5 KB・ドライバのスレッドで 1 回 0〜5.9 KB。古い範囲に残る塊は読みに出ない（3.1 の「見えない所」）ことと、1 時間の走りをやめた（5 節）ことで、これ以上は詰められなかった。直しの案: 古い範囲の塊を窓の前の解放も含めて数えられる読み（`heap_map.py` の `_free` の窓の前の確保の扱い）にした、15 分以内の経路つきの記録を継続の spec で取る。

## 9. 結び
