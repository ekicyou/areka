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
| heap-final | exe-final | 0eb8b839…6d467effb5 | 5aec4fa63 | rig 13 分・`-DelayMinutes 1 -TraceMinutes 8`・経路つき。記録の始まり 22:11:57Z（起動 +2 分 6 秒）・止めの依頼 22:21:14Z（トーク 10 の終わりの 0.4 秒後）・ヒープの出来事の終わりは ETL の 569.5 秒（止めの依頼の約 8 秒後・次のトークの前） | 0 / 0 | 07:09 起動・07:23 終了（`HEAP-TRACE RESULT code=0`）。`HEAP-MAP RESULT code=0 steps=7 areka_steps=5 external_steps=1 unpinned_steps=3 no_stack_steps=0 missing=none`。窓の中のトーク 8 回（talk_id 3〜10）。heap-map の読みは 1,349 秒。7 節 |
| heap-final2 | exe-final | 0eb8b839…6d467effb5 | 5aec4fa63 | rig 13 分・`-DelayMinutes 4 -TraceMinutes 5`・経路つき・検体は新しい写し（`sample-heap-final2`）。記録の始まり 23:02:06Z（起動 +5 分 40 秒）・止めの依頼 23:07:51.6Z（トーク 10 の終わりの 0.07 秒後）・記録の止まり 23:08:19.8Z（次のトーク 11 の 23:09:11Z より前） | 0 / 0 | 07:56 起動・08:09 終了（`HEAP-TRACE RESULT code=0`）。`HEAP-MAP RESULT code=0 steps=3 areka_steps=2 external_steps=0 unpinned_steps=2 no_stack_steps=0 missing=none`。窓の中のトーク 5 回（talk_id 6〜10）。heap-map の読みは 889 秒。走りの後半は ent-final と並んだ。7 節 |
| ent-final | exe-final の写し（`ent-final\exe`） | 0eb8b839…6d467effb5 | 5aec4fa63 | 13 分（`AREKA_APP_SMOKE_EXIT_MS=780000`）・`RUST_LOG=info,wintf::mem=debug`・ヒープの記録なし・検体は新しい写し | — | 08:02 起動・08:15 終了。bevy の entity の番号の表の長さを毎分の `[mem]` 行で見るだけの走り（heap-final2 と並べて回した）。`entities` は 1〜7 分 128・8〜12 分 256（`[mem]` 行は 12 本）。トーク 10 回。4 節の bevy の行の根拠 |

- exe-base: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で `cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc` を組み（`Cargo.toml` は変えない）、`target\perf\idle-talk-growth\exe-base\` へ写した。sha256 は同じフォルダの `sha256.txt`。areka.pdb `041c9c41…`・areka-shiori-host.x86.exe `fdfbee9b…`。
- 組んだ木は origin/main（#585 まで）を取り込んだ後のもの。作業中の檻の変更は試験の中だけで、実行体には入らない。
- exe-final: exe-base と同じ組み方で `5aec4fa63`（直し 1 の `c335d59da` を含む）から組み、`target\perf\idle-talk-growth\exe-final\` へ写した。sha256 は同じフォルダの `sha256.txt`。areka.exe `0eb8b839…`・areka.pdb `19587204…`・areka-shiori-host.x86.exe `fdfbee9b…`（exe-base と同じ）。組んだ時点の作業中の変更は `crates/areka/src/runtime_tests/`（`#[cfg(test)]`）の檻だけで、実行体には入らない。ワークスペースの既存の試験の緑は、exe-final では取っていない。最後の検証（`/kiro-validate-impl`）の全体テストで確かめる。
- heap-final の記録の止め: heap-base の止め（`steady_talk_done` の 30 秒後）は、仲介役の止めの遅れ（約 28 秒）と足されて次のトークの最中に落ちた。`tools/perf/heap-trace.ps1` を、窓の後の最初の `steady_talk_done` を見た時点ですぐ止めを頼む形に直し（自己較正 43 項 緑・`stop_right_after_talk_done` ほか 2 項を足した）、依頼の時刻を `heap-trace.txt` の `stop_request_utc` に書く。heap-final では記録がトーク 10 の終わりの約 8.5 秒後に止まり、走り中のトークの山は記録に入っていない。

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
| GPU ドライバ（`igd10umt64xe.dll`・Intel）が自分のスレッドで残す 256 B ほか | ドライバのスレッド 42552（areka のフレーム無し） | トーク 17〜25 は 1 回に 3〜36 個が記録の終わりまで生きる | ドライバの中（ソースは無い） | トーク 26・27 は同じ範囲で 386 個を確保して全部 0.2 秒以内に解放＝伸びが止まっている | 不明 | — | リークでない（areka の直す対象の外。外の部品が自分のスレッドで行う確保） | 要件 2.6 の外のスレッドの確保。areka のコードが呼ぶ箇所が経路に無く、作りで直せない。伸びは記録の後半で止まった。外のスレッドの確保だけの段は無い（`external_steps=0`）ので重点改修項目には入れない（ここまでは heap-base の読み）。heap-final では段 4（296 KB）がドライバのスレッドの塊だけの段になり（`external_steps=1`）、「外のスレッドだけの段は無い」の前提は崩れた。その段は 8 節の候補 3 へ渡す（7 節） |
| 字の幅の控え `ProbeCache` の残す段（12,816 B） | `areka_emo_text::draw::metrics::DWriteMetrics::measure_default` → `ProbeCache::keep`（`kept: HashMap<(CondId, char), GlyphProbe>`） | ランタイムの寿命（新しい字で表が伸びる） | 上限に届くと `admit` が古い台詞の段 → 残す段（`drop_kept`）→ 自分の台詞の段の成功の順に表を丸ごと手放す | 上限 4 MiB（重みの合計・`PROBE_CACHE_CAP_BYTES`）。手放した字は要るときに測り直す | 上限に届いたとき（`admit`） | 起きる（トークで新しい字が来たとき。字が尽きれば伸びない） | リークでない（上限のある控えの満ちる途中） | `crates/areka-emo-text/src/draw_probe_cache.rs` の `PROBE_CACHE_CAP_BYTES`・`admit`・`drop_stale_talks`・`drop_kept` |
| UI 側の着せ替えの合成の控え `ComposeCache` と `last_show` の BindSet | `crates/areka-emo-present/src/cache.rs`（`ComposeCache::insert`）・`presenter/hub.rs`（`last_show`） | 着せ替えの組が変わるたびに 40／48 B が入れ替わる | 満杯で新しい鍵なら最も古い 1 件を捨てる・`last_show` は次の提示で置き換え | `CAPACITY = 3` の LRU（`take_recycled` で捨てる席の確保を回収） | 置き換えのたび | 起きる（トークの着せ替え） | リークでない（上限のある控え） | `cache.rs` の `CAPACITY`・`insert`・`take_recycled`。`presenter/show_alloc_tests.rs`・`presenter_cache_capacity_tests.rs` が固定 |
| `areka_emo_compose::plan_mix::push_items` の計画の `Vec` | `crates/areka-emo-compose/src/plan_mix.rs` の `push_items` | 1 回だけ +704 B（容量が要る大きさまで伸びる） | 持ち主の寿命で解放 | 伸びた容量を次の計画で使い回す | — | — | リークでない（上限のある控え。2 度目は伸びない） | SHIORI の檻の調べ（5 節の決めの記録） |
| emo2 の SHIORI の檻の 2 本目のトークに残る 48 B | 未特定（UI のフレームを回さない檻の区間の中の Rust の確保） | 温めの後の 2 本目のトークで 1 回。3 本目以降は 0 | — | 一度伸びた物を以後使い回すと見る | — | — | リークでない（1 回限りの伸び。繰り返さない） | 檻（`alloc_talk_shiori_tests.rs` の `residue`）が 3 本目で残り 0 を固定。トークを重ねても増えないので、伸び続ける物ではない。持ち主は特定していない |
| wintf の描画の系の下の D2D・DComp の塊（1,536／1,711／24／16 B） | `wintf::ecs::graphics::systems::render::render_surface` と bevy の系（`GraphicsCore` を引く系）の下 | 次か次の次のトークまで（47〜84 秒） | D2D・DComp の中で、後のトークの描画で解放 | 前のトークの塊が後のトークで解放され、記録の終わりに残るのはトーク 26 より後の物だけ | 後のトークの描画 | 起きる（トークのたび） | リークでない（一時の高水位。次のトークで置き換わる） | 3.3 の寿命。トーク 11〜25 の同じ大きさの塊は全部解放されている |
| 行の絵の D2D の塊（`sync_lines` の下の 1,536 B・`CreateBitmap` の下の 24／47 B） | `areka_emo_text::viewbox_draw::record::sync_lines`（`viewbox_draw_record.rs`） | 次のトークまで（68〜85 秒・47 B は 72 秒など） | 次のトークの台詞の切れ目で行の絵を捨てて解放 | 次のトークの行の絵に置き換わる | 台詞の切れ目（`request_clear`） | 起きる | リークでない（一時の高水位） | 記録の終わりに残るのはトーク 27 の物だけ |
| GPU のアトラスの葉の命令の列（1,536 B） | `areka_emo_present::gpu_atlas::GpuAtlas::leaf_with`（`leaves[element]`） | 装置の寿命 | 装置を作り直すと捨てる | `leaves` は `vec![None; atlas.len()]` で element の数で上限。初めて描く element で 1 度だけ作り、以後は使い回す | — | 初めて描く element のときだけ | リークでない（上限のある控えの満ちる途中） | `crates/areka-emo-present/src/gpu_atlas.rs` の `leaves`・`leaf_with` |
| 行の TextLayout の控え（48 B×2） | `areka_emo_text::viewbox_draw::ViewboxExecutor::line_layout_for` → `LineLayoutStore` | 台詞の切れ目まで | `request_clear` の `line_store.clear()` | 同じ行の鍵で使い回す | 台詞の切れ目 | 起きる | リークでない（台詞の寿命） | 記録の終わりに残るのはトーク 27 の後の物だけ。`viewbox_draw.rs` の `request_clear` |
| ntdll だけの経路の 54,200 B と、ドライバのスレッドの 16,423 B | 外のスレッド（33200・42552。areka のフレーム無し） | それぞれ 1 回 | — | — | — | — | リークでない（1 回限り。トークごとに増えない） | 窓の中で同じ経路の塊が増え続けない（54,200 B は 2 回のうち 1 回解放）。ここまでは heap-base の読み。heap-final でも 54,200 B が段の範囲に 2 個見え（1 個は 70 秒で解放・1 個は記録の終わりまで 205 秒）、「1 回限り」ではなく繰り返し確保されて一部が長く残る塊だった。持ち主は読めないので 8 節の候補 3 に含めて渡す（7.2） |
| トークの一時の山（段を作った塊） | `sync_lines` の下の行の絵の下回り（10〜35 KB）・`dola::cue::runtime::CuePlayer::register_sink`・std の通り道の `mpmc::list::Block<TalkCommand>`（6,208 B）・`sakura::lexer::scan`・`SurfaceComposite::compose`／`present`。段 10 の走り中のトーク 28 のドライバのスレッドの塊 826 KB と、`areka::main` の下の D3D・DComp・ドライバの塊 386 KB（50,479 B の塊が 20 個）も同じ山で、記録の終わりがトークの最中に落ちたため生きて見える | 1 ms 前後（段 10 の塊は記録の終わりまでの 0.6 秒） | 使い終わりで解放 | ヒープの空きへ戻り、後のトークの山が使う | — | 起きる | リークでない（一時の高水位） | 3.2 の「山を作った塊」は全部解放されている。段が残るのは 3.3 の小さな長生きの塊が範囲を留めるため |
| kanade から SHIORI への通り道の塊（4,472 B） | `areka_kanade::actor::round_trip` → `std::sync::mpmc::Sender::send<ShioriMsg>` → `Block<ShioriMsg>`（std の通り道の 31 通ぶんの塊・kanade のスレッド） | 29〜31 秒（heap-final の段の範囲で 5 個確保・4 個解放。生きている 1 個は記録の終わりの 3.7 秒前の確保） | 受け手が塊の最後の通を読むと塊ごと解放する（`Block::destroy`） | 送りが塊を使い切るたびに次の塊を 1 つ作る。生きているのは今の塊（と、読み終わる前の 1 つ前） | 31 通ごと（毎秒の往復で約 30 秒ごと） | 起きる（毎秒の往復） | リークでない（定期的に回収される） | std の `sync/mpmc/list.rs` の `BLOCK_CAP = 31`・`Block::destroy`。経路は heap-final の ETL の 565,787.608 ms を xperf で書き出して読んだ。3.2 の「std の通り道の `mpmc::list::Block<TalkCommand>`」と同じ仕組み |
| 字の合図を UI アクターへ渡す通り道の塊（4,224 B） | `dola::cue::runtime::CuePlayer::tick` → `areka_emo_text::sink::EmoTextSink::deliver` → `areka_actor::ui::UiSender::send<TextMsg>` → async-channel（上限なし）の中の concurrent-queue の `Block`（31 通ぶんの塊・sakura のスレッド） | 61〜122 秒（heap-final の段の範囲で 4 個確保・3 個解放。生きている 1 個はトーク 10 の確保） | 受け手（UI アクターの読み出し）が塊の最後の通を読むと塊ごと解放する（`Block::destroy`） | 送りが塊を使い切るたびに次の塊を 1 つ作る。生きているのは今の塊（と、読み終わる前の 1 つ前） | 31 通ごと（字の合図はトークの間だけ流れるので、1〜2 トークに 1 回） | 起きる（トークのたび） | リークでない（定期的に回収される） | concurrent-queue 2.5.0 の `src/unbounded.rs` の `BLOCK_CAP = 31`・`Block::destroy`。経路は heap-final の ETL の 557,338.434 ms を xperf で書き出して読んだ |
| 先渡しの区間の全文の控え（136 B） | `areka_emo_text::actor::held::hold` → `TextLayerRuntime::apply_held` → `areka_emo_text::lookahead::TalkLookahead::rehearse` → `keep` → `ActorTextState` の clone（`sections: BTreeMap<(PlaceKey, u64), Section>`・UI スレッド） | 次のトークの先渡しまで（heap-final で生きているのはトーク 10 の始まりの 1 個だけ） | 次のトークの先渡しの受け取り（`install`）が `sections` を丸ごと取り出し、場所ごとに今の区間の 1 件だけを持ち越して残りを捨てる。やり直し（`reinstall`）は `sections.clear()` | 場所ごとに今のトークの区間だけ（場所の数で上限） | トークの先渡しのたび | 起きる（トークのたび） | リークでない（トークの寿命の控え） | `crates/areka-emo-text/src/lookahead.rs` の `install`・`reinstall`・`keep`。経路は heap-final の ETL の 555,842.196 ms を xperf で書き出して読んだ |
| heap-final の D2D の下の 128 B（上の「wintf の描画の系の下の塊」「行の絵の D2D の塊」と同じ持ち主） | ⑴ `wintf::ecs::graphics::systems::render::render_surface` の下（UI スレッド）⑵ `present_places` → `ViewboxExecutor::render_styled_in` → `sync_lines` の閉包 → `CreateBitmap` → d2d1 → d3d11 → `igd10umt64xe.dll`（UI スレッド。経路に `SurfaceComposite::new` は無い） | ⑴ 段の範囲に 15 個。2 個は 79.5 秒（トーク 9 →トーク 10）で解放、生きている 13 個はトーク 9 の終わりの 9 個とトーク 10 の始まりの 4 個 ⑵ 段の範囲に 75 個。70 個は 0.03〜77.1 秒で解放、生きている 5 個はトーク 10 の物 | D2D・DComp・ドライバの中で、後のトークの描画（⑵ は次のトークの台詞の切れ目で行の絵を捨てる）で解放 | 次か次の次のトークの塊に置き換わる | 後のトークの描画 | 起きる（トークのたび） | リークでない（一時の高水位。次か次の次のトークで置き換わる） | heap-final の `heap-map-steps.txt`。⑵ の経路は ETL の 557,497.684 ms を xperf で書き出して読んだ（その前後 162 ms で `CreateBitmap` を通った確保 226 件のどれにも `SurfaceComposite::new`・`storage` は無い） |
| bevy の entity の番号の表（6,144 B） | `areka_emo_text::viewbox_draw::ViewboxExecutor::render_styled_in`（行の節の spawn）→ `bevy_ecs::entity::Entities::set_location` → `ensure_index_index_is_valid::expand`（`meta: Vec<EntityMeta>` の伸び・UI スレッド） | world の寿命（heap-final ではトーク 9 の始まりの 3.0 秒後に 1 回） | world を捨てるときに解放 | despawn した番号は手元の空き一覧（`local_free`・128 個）にたまり、満杯になると共有の空き一覧へ移って、次の spawn が新しい番号より先に使い回す。番号の高水位は「同時に生きる entity の最大＋手元の 128 個」で止まり、表はその大きさまでしか伸びない | 手元の空きが 128 個たまるたび（`flush_freed`） | 起きる（トークごとに行の節を spawn・despawn する。`viewbox_draw_nodes.rs` の `LineNodes::sync`） | リークでない（上限のある表の満ちる途中） | bevy_ecs 0.20.1 の `src/entity/remote_allocator.rs`（`Allocator::free`・`flush_freed`・`local_free: Box<ArrayVec<Entity, 128>>`、`SharedAllocator::alloc` は空き一覧が先で、空なら新しい番号）と `src/entity/mod.rs`（`ensure_index_index_is_valid`）。ent-final（1 節）の `[mem]` 行で、表の長さ（`entities`＝`Entities::len`＝`meta.len()`）は起動 1〜7 分が 128、8 分目（トーク 7 の回）に 256 へ伸び、最後の行（12 分目）まで 256 のまま。伸びた回のトークは heap-final（トーク 9・86 字）も ent-final（トーク 7・62 字）もその走りで最も長いトークでない（起動のトークは 215 字、ent-final のトーク 3 は 124 字）。同時に生きる数の山でなく、despawn が 128 個たまるまで新しい番号を使う仕組みで 128 を越えたことと合う。256 を越える伸びは 13 分の走りの間に見ていない |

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
- 直し 2（檻の決定論・リークの直しではない）: `areka-ghost` の dispatcher の `on_done` が、自然に終わったトークを Close して join してから枠を空ける（`close_active_if_any`）。待たずに空けると次の Start が別のスレッドを起こし、dispatcher ごとのトークのスレッドが 2 本になりうる（檻の「トークはみな同じスレッドに乗る」が負荷の下で揺れた）。待つ間に止まる経路が無いことは審査で確かめた。固定するテスト: `done_returns_talk_thread_to_carriers_before_next_start`。exe-final（5aec4fa63）より後の直しなので、7 節のヒープの記録には含まれない。

### 直さなかった物と渡し先（4 節の判定表から）

- 直さずに「リークでない」と報告する物（上限のある控え・定期的に回収される物）。根拠は 4 節の各行:
  - 字の幅の控え `ProbeCache` の残す段（12,816 B）: 上限 4 MiB（`PROBE_CACHE_CAP_BYTES`）、上限に届くと `admit` が表を手放す。渡し先: 報告のみ。
  - `ComposeCache`（`CAPACITY = 3` の LRU）と `last_show` の BindSet（40／48 B）: 着せ替えの組が変わるたびに入れ替わる。`show_alloc_tests.rs`・`presenter_cache_capacity_tests.rs` が固定。渡し先: 報告のみ。
  - `areka_emo_compose::plan_mix::push_items` の +704 B: 1 回だけの容量の伸びで、以後は使い回す。渡し先: 報告のみ。
  - `GpuAtlas::leaf_with` の 1,536 B: `leaves` が element の数で上限。初めて描く element で 1 度だけ。渡し先: 報告のみ。
  - 行の `TextLayout` の控え（48 B×2）: 台詞の切れ目（`request_clear`）で捨てる。渡し先: 報告のみ。
  - SHIORI の檻の 2 本目に残る 48 B: 1 回限りで、3 本目以降は 0（檻が固定）。持ち主は特定していない。渡し先: 報告のみ。
  - wintf の描画の系の下の D2D・DComp の塊と、行の絵の D2D の塊: 次か次の次のトークで解放される一時の高水位。渡し先: 報告のみ。
  - GPU ドライバ（`igd10umt64xe.dll`・Intel）が自分のスレッド 42552 で残す 256 B ほか: 外の部品が自分のスレッドで行う確保で、areka のコードが呼ぶ箇所が経路に無い。トーク 26・27 は同じ範囲で 386 個を確保して全部 0.2 秒以内に解放し、伸びは記録の後半で止まった。heap-base では外のスレッドの確保だけの段は無かった（`external_steps=0`）ので、要件 2.6 の段に当たらないとした。ただし heap-final で外のスレッドだけの段が 1 つ出た（7.2）ので、渡し先は 8 節の候補 3（7.3 で決める）。
  - ntdll だけの経路の 54,200 B と、ドライバのスレッドの 16,423 B: 1 回限り（54,200 B は 2 回のうち 1 回解放）。渡し先: 報告のみ。
  - トークの一時の山（段を作った塊）: 全部 1 ms 前後で解放される。渡し先: 報告のみ。
- 外の部品の中に仕組みが無く、公開の型で組めずに直せなかった物（要件 4.6）: 無い。4 節の直す相手（479 B）は直し 1 で作り直しを止めて取り除いた。
- 最後の判定へ渡す確かめ（2 件）: ⑴ 直し 1 の後に `CreateBitmap` の下の 479 B が段に出ないこと、⑵ 4 節末尾の説明できていない差（hour-base の途中の読みの 1 回あたり 18.5 KB に対し、帰属できたのは areka の側で 1 回 0.5 KB・ドライバのスレッドで 1 回 0〜5.9 KB）。渡し先: 7 節の最後の判定。`areka_steps=0` に届かなければ 8 節の重点改修項目と継続の spec の brief へ。
- text-reveal-fade の持ち物のファイルを指した直しは無かった。直した物（直し 1）の持ち主は `wintf`（`composite.rs`・`render.rs`）で、持ち物の外。持ち物のファイルの下にある塊は 3 つだけで、どれも直す相手でない: 行の絵の D2D の塊（`sync_lines`・`viewbox_draw_record.rs`）とトークの一時の山の行の絵の下回り（同じく `sync_lines` の下）は次のトークか 1 ms 前後で解放される一時の高水位、行の `TextLayout` の控え（`line_layout_for`・`viewbox_draw_render.rs`、捨てるのは `viewbox_draw.rs` の `request_clear`）は台詞の寿命の控え（4 節）。相手の brief へ伝える直しの中身は無く、伝言は送らない。

## 7. 最後の判定

- 使った走り: heap-final と heap-final2（どちらも exe-final・経路つきの短いヒープの記録・1 節）。開発者の裁定（5 節 05:50）で 1 時間の走り hour-final は起こさない。測りの 1 回は 15 分以内の決まりに合わせ、走りはどちらも 13 分（rig）。heap-final の窓は起動 +2 分から 8 分（`-DelayMinutes 1 -TraceMinutes 8`・トーク 8 回）、heap-final2 の窓は起動 +5 分 40 秒から 5 分 45 秒（`-DelayMinutes 4 -TraceMinutes 5`・トーク 5 回）。走りは 13 分で終わるが、経路つきの heap-map の読みに heap-final は 1,349 秒（約 22 分）、heap-final2 は 889 秒（約 15 分）かかった。
- 判定に使う走り: **heap-final2**。温めが 5 分 40 秒あり、上限のある控えの初回の満ち（下の「温め 1 分の窓」）が窓の前に済んでいて、定常のトークだけを見ている。heap-final は窓が長い（8 トーク）代わりに初回の満ちと外のスレッドだけの段を含むので、補いの読みとして段ごとの判定を残す。
- 結果:
  - heap-final2: `HEAP-MAP RESULT code=0 steps=3 areka_steps=2 external_steps=0 unpinned_steps=2 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none`。3 段・84 KB。
  - heap-final: `HEAP-MAP RESULT code=0 steps=7 areka_steps=5 external_steps=1 unpinned_steps=3 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none`。7 段・596 KB。
  - どちらも **`areka_steps=0` には届かなかった**。heap-base の窓は 20 分・18 トーク・10 段で、窓の長さもトークの数も違うため、段の数を直には比べない。
- 479 B の確かめ（6 節の確かめ ⑴）: heap-final・heap-final2 の段の塊（`heap-map-steps.txt`）に 479 B の塊は 0 個。heap-final の `CreateBitmap` の下の塊は 128 B だけ（75 個。70 個は記録の中で解放、生きている 5 個はトーク 10 の物）で、経路は行の絵（`sync_lines`）で `SurfaceComposite::new` を通らない（4 節の「heap-final の D2D の下の 128 B」）。heap-final2 の段には `CreateBitmap` の下の塊が無い。`heap-map-steps.txt` は新しい範囲に入った塊しか出さない（3.1）ので、古い範囲に入った 479 B が無いことまではこの読みで言えない。

### 7.1 heap-final2 の段ごとの判定（判定の走り）

時刻の合わせは見立て（ETL の 0 秒 ≒ 23:02:03Z・±1.5 秒）。

| 段 | ETL の秒 | トーク | 足した KB | 帰し方 | 留め具（記録の終わりに生きる塊） | 当たる 4 節の行 | 判定 |
|---|---|---|---|---|---|---|---|
| 1 | 188.6 | 8 の終わりごろ | 16 | areka | `UiSender::send<TextMsg>` の 4,224 B×1（トーク 10 の終わりごろの確保） | 字の合図を UI アクターへ渡す通り道の塊 | リークでない（定期的に回収される通り道の、今の塊）。この範囲に入ったほかの塊は 3 個（`sync_lines` の閉包の下の 10,584 B・11,424 B と std の通り道の `Block<TalkCommand>` 6,208 B）で、どれも解放済み |
| 2 | 209.3 | 8 の後の待機（約 21 秒後） | 40 | 留め具無し（`attributed=none`） | 0（この範囲に入った塊は記録に 1 個も無い） | — | 残る塊なし。持ち主は読めない（範囲に塊が入らないまま記録が終わった） |
| 3 | 266.2 | 9 の終わりごろ | 28 | areka（留め具無し・範囲の最も埋まった時点の塊） | 0（範囲に入ったのは `sync_lines` の閉包の下の 13,432 B・12,984 B〈0.8〜12 ms で解放〉と dispatcher の受け口の通り道の塊 6,208 B〈1.5 秒で解放〉） | トークの一時の山 | リークでない（一時の高水位。残る塊なし） |

- 外のスレッドの確保だけの段は無い（`external_steps=0`）。
- `areka_steps=2` の中身は、定期的に回収される通り道の今の塊 1 個（段 1）と、残る塊の無い一時の山（段 3）。4 節で直す相手にした形の塊（トークごとに 1 つずつ残り続ける塊）は無い。

### 7.2 heap-final の段ごとの判定（補いの読み）

時刻の合わせ: ETL の 0 秒 ≒ 22:11:54.5Z。先渡しの控えの確保（ETL の 555.842 秒）がトーク 10 の台本の到着（22:21:10.27Z）の直後に来ること、毎秒の往復の塊の確保（565.788 秒）が秒の刻み（各秒の .27）に乗ることから合わせた。段 6・7 はトーク 8・9 の始まりと同時、ほかの段はトークの始まりの 1.4〜3.4 秒後か、トークの後の待機に始まる。

| 段 | ETL の秒 | トーク | 足した KB | 帰し方 | 留め具（記録の終わりに生きる塊） | 当たる 4 節の行 | 判定 |
|---|---|---|---|---|---|---|---|
| 1 | 130.2 | 4（+1.4 秒） | 28 | areka | ① `DWriteMetrics::measure_default` の 6,416 B×1（トーク 5 の +2.6 秒）② `UiSender::send<TextMsg>` の 4,224 B×1（トーク 10）③ ドライバのスレッド 42428 の 50,479 B×1（トーク 7） | ① 字の幅の控え `ProbeCache` ② 字の合図を UI アクターへ渡す通り道の塊 ③ GPU ドライバのスレッド | ① リークでない（上限 4 MiB の控えの満ちる途中）② リークでない（定期的に回収される今の塊）③ 外のスレッド（段 4 と同じ塊の組。8 節の候補 3） |
| 2 | 218.0 | 5（+3.2 秒） | 36 | 留め具無し（`attributed=none`） | 0（この範囲に入った塊は記録に 1 個も無い） | — | 残る塊なし。持ち主は読めない |
| 3 | 291.2 | 6（+3.4 秒） | 48 | areka（留め具無し・範囲の最も埋まった時点の塊） | 0（範囲に入ったのは `sync_lines` の閉包の下の 10,808 B×1。0.3 ms で解放） | トークの一時の山 | リークでない（一時の高水位。残る塊なし） |
| 4 | 351.6 | 7（+1.8 秒） | 296 | external | ドライバのスレッド 42428（`igd10umt64xe.dll`）の 50,479 B×2・32,903 B×1・24,495 B×1・6,679 B×1・487 B×18（確保は 351.6〜413.9 秒＝トーク 7〜8）、ntdll だけの経路の 54,200 B×1（スレッド 34460・364.0 秒＝段 5 と同じ時点） | GPU ドライバのスレッド・ntdll だけの経路 | **外のスレッドの確保だけの段**（要件 2.6）。areka のフレームが経路に無く、作りで直せない。8 節の候補 3 |
| 5 | 364.0 | 7 の終わりの約 10 秒後（待機） | 56 | areka（留め具無し） | 0（段の始まりは、外のスレッド 34460 が 4,144 B と段 4 の 54,200 B を確保した時点） | — | 残る塊なし。範囲はその後のトークの一時の山（std の通り道の `Block<TalkCommand>`・字句の読み）が使って返している |
| 6 | 413.8 | 8（+0.0 秒） | 20 | areka | `render_surface` の下の 128 B×13（トーク 9 の終わりの 0.5 秒後の 9 個・トーク 10 の始まりの 4 個）、`sync_lines` → `CreateBitmap` の下の 128 B×5（トーク 10）、先渡しの控えの 136 B×1（トーク 10 の始まり）、`round_trip` の 4,472 B×1（トーク 10 の終わりの 6 秒後） | heap-final の D2D の下の 128 B・先渡しの区間の全文の控え・kanade から SHIORI への通り道の塊 | リークでない（最後の 1〜2 トークの塊＝次か次の次のトークで置き換わる一時の高水位と、定期的に回収される通り道の今の塊） |
| 7 | 473.8 | 9（+0.0 秒） | 112 | areka | bevy の `ensure_index_index_is_valid::expand` の 6,144 B×1（トーク 9 の +3.0 秒） | bevy の entity の番号の表 | リークでない（上限のある表の満ちる途中。伸びは 1 回） |

- `areka_steps=5` の中身: 段 1・6・7 の留め具は 4 節でリークでないと判定した持ち主だけ、段 3・5 は残る塊が無い。4 節で直す相手にした形の塊（heap-base の段 3 の 479 B のように、トークごとに 1 つずつ残り続ける塊）は無い。記録は最後のトークの直後に止まるので、最後の 1〜2 トークの塊と通り道の今の塊は必ず留め具に残り、道具の `areka_steps` はこれらも数える。
- **外のスレッドだけの段（段 4・`external_steps=1`）**: heap-final では、ドライバのスレッド 42428 がトーク 7 で確保した塊（50,479 B×3 ほか・計 約 219 KB）が記録の終わりまで 218 秒（トーク 8〜10 をまたいで）生き、296 KB の段を外のスレッドの塊だけが留めた。4 節・6 節・8 節が heap-base の読みで書いた「外のスレッドの確保だけの段は無い（`external_steps=0`）ので、ドライバのスレッドの塊は要件 2.6 の段に当たらず重点改修項目に入れない」の前提は、この走りで崩れた。要件 2.6 のとおり、この段は根拠つきで重点改修項目へ渡す（8 節の候補 3）。同じ大きさ（50,479 B）の塊は heap-base では段 10 に 20 個あり、そこでは記録の終わりの 0.6 秒の走り中の山と読んだが、heap-final ではトーク 3 つをまたいで生きたので 1 ms 前後の山ではない。heap-final2（窓は起動 +5 分 40 秒から）の段には外のスレッドの塊が 1 個も無い。ドライバが上限まで持つ控えか、トークを重ねて増え続けるかは、この 2 本では決められない。
- ntdll だけの経路の 54,200 B（4 節では「1 回限り」）: heap-final の段の範囲に 2 個見え、1 個は 70 秒で解放、1 個（スレッド 34460・364.0 秒）は記録の終わりまで 205 秒生きた。heap-base でも 2 回のうち 1 回解放なので、繰り返し確保されて一部が長く残る塊である。areka のフレームが無く持ち主は読めない。候補 3 に含めて渡す。
- **温め 1 分の窓（heap-final）**: 記録の始まりが起動 +2 分（定常の始まり +1 分）なので、上限のある控えの初回の満ちが窓に入る。入ったのは、字の幅の控え `ProbeCache` の表の伸び（トーク 5・6,416 B）と bevy の entity の番号の表の伸び（トーク 9・6,144 B）で、4 節に書いた `GpuAtlas::leaf_with`（初めて描く element）と `plan_mix::push_items`（1 回だけの容量の伸び）も同じく窓に入りうる。これらは 4 節の判定のとおりリークに数えない。温めを 5 分 40 秒にした heap-final2 の段には、どれも出ていない。
- 走りの間の負荷: heap-final の ETL には、並んで動いたほかの作業の rustc.exe・link.exe が写っている。heap-final2 の後半は ent-final と並んだ。ヒープの記録は areka の 1 つの pid だけを採り、CPU の採りは判定に使っていない。
- 判定: `areka_steps` は heap-final2 で 2、heap-final で 5（どちらも 0 に届かない）。段ごとに留め具を持ち主へ帰すと、areka の側に直す相手（解放・使い回し・定期的な回収の仕組みが無い塊）は見つからなかった。残るのは ⑴ 外のスレッドだけの段（heap-final の段 4）と ⑵ 古い範囲に残る塊がこの読みに出ないこと（3.1）で、8 節の重点改修項目と継続の spec の brief へ渡す。

## 8. 重点改修項目

- 4 節の判定表で、外の部品の中に仕組みが無く公開の型で組めずに直せなかった物（要件 4.6）は無い。ドライバのスレッドの 256 B ほかは、伸びが止まり外のスレッドだけの段も無い（`external_steps=0`）ため、4 節のとおりリークでないとして 6 節で報告に回した。ただしこれは heap-base の読みで、heap-final では外のスレッドだけの段が 1 つ出た（7.2）。その段は下の候補 3 に載せる。
- 7 節の最後の判定で `areka_steps=0` に届かなかったときにここへ載せる候補（6 節の「最後の判定へ渡す確かめ」）:
  1. 直し 1 の後に残るドライバの中の解放（479 B）。根拠: 直し 1 は作り直しを止めて塊が生まれない形にしたので、ドライバの中の解放の仕組みは直す対象でなくなった（ドライバのソースは無く、仕組みは確かめられない）。直しの案: 最後の判定の経路つきの記録で `CreateBitmap` の下の 479 B が増えていないことを確かめる。増えていれば、直し 1 の使い回しが効いていない道（大きさが変わる描画面が `spare` を通らない道）を探す。
  2. 説明できていない差（4 節末尾）。hour-base の途中の読みの 1 回あたり 18.5 KB に対し、ここで帰属できたトークごとの残りは areka の側で 1 回 0.5 KB・ドライバのスレッドで 1 回 0〜5.9 KB。古い範囲に残る塊は読みに出ない（3.1 の「見えない所」）ことと、1 時間の走りをやめた（5 節）ことで、これ以上は詰められなかった。直しの案: 古い範囲の塊を窓の前の解放も含めて数えられる読み（`heap_map.py` の `_free` の窓の前の確保の扱い）にした、15 分以内の経路つきの記録を継続の spec で取る。
  3. 外のスレッドの確保だけの段（要件 2.6・heap-final の段 4・296 KB）。持ち主: GPU ドライバ `igd10umt64xe.dll`（Intel）のスレッド 42428 と、ntdll だけの経路のスレッド 34460。確保の場所: どちらも経路に areka のフレームが無い（外の部品が自分のスレッドで行う確保）。寿命: ドライバのスレッドはトーク 7 の始まりの 1.8 秒後から 50,479 B×3（1 個は段 1 の範囲）・32,903 B×1・24,495 B×1・6,679 B×1・487 B×18 を確保し、記録の終わりまで 218 秒（トーク 8〜10 をまたいで）生きた。54,200 B はトーク 7 の後の待機に 1 個（同じ経路の別の 1 個は 70 秒で解放）。根拠: heap-final の `heap-map-pins.txt` の段 4（`attributed=external`）と `heap-map-steps.txt` の `thread=42428`・`thread=34460` の塊。heap-final2 の段には外のスレッドの塊が無く、上限のある控えか増え続けるかは決められていない。直しの案: areka のコードが呼ぶ箇所が経路に無く、作りでは直せない。継続の spec で、⑴ 同じ大きさの塊がトークを重ねて増え続けるかを、古い範囲も数える読み（候補 2）で確かめる、⑵ ドライバのスレッドの確保の時刻を areka の描画の呼び出し（`CreateBitmap`・合成・提示）の時刻と突き合わせ、きっかけの呼び出しを減らせるかを見る。

### 8.1 重点改修項目の一覧（残る段ごと・取る順）

`areka_steps=0` に届かず、1 時間の走りは開発者の裁定（5 節 05:50）で取っていないので `mem verdict=settled` も測れていない（要件 6.1・6.2 は未達）。測りの仕掛けの最後の数は 2 節の rig-base2（`per_talk_kb=98.9`・基準 22.5 KB との比 4.42 倍で `match=no`）で、仕掛けの数は採否に使っていない。残りを項目にすると次のとおり。

| 取る順 | 項目 | 持ち主 | 確保の場所 | 寿命 | 直しの案 | 根拠 |
|---|---|---|---|---|---|---|
| 1 | 説明できていないトーク 1 回あたりの差（候補 2） | 未特定（areka の側かドライバの側か決められない） | 未特定。古い範囲に残る塊はこの読みに出ない（3.1） | hour-base の途中の読みで 1 回あたり 18.5 KB（hour-base2 の途中は 22.5 KB）。帰属できたのは areka の側 1 回 0.5 KB とドライバのスレッド 1 回 0〜5.9 KB | `heap_map.py` の `_free` が窓の前の確保も扱えるようにして、古い範囲の塊を数えられる読みを作り、15 分以内の経路つきの記録を取る。トークを重ねて増える塊を持ち主へ帰す | 3.1・4 節末尾・6 節の確かめ ⑵ |
| 2 | 外のスレッドの確保だけの段（候補 3・`external_steps=1`） | GPU ドライバ `igd10umt64xe.dll`（Intel）のスレッド 42428 と、ntdll だけの経路のスレッド 34460 | 経路に areka のフレームが無い（外の部品が自分のスレッドで行う確保） | ドライバのスレッドはトーク 7 の始まりの 1.8 秒後から 50,479 B×3 ほかを確保して記録の終わりまで 218 秒。54,200 B は繰り返し確保されて一部が長く残る | 作りでは直せない。⑴ 同じ大きさの塊がトークを重ねて増え続けるかを古い範囲も数える読み（項目 1）で確かめる ⑵ ドライバのスレッドの確保の時刻を areka の描画の呼び出し（`CreateBitmap`・合成・提示）の時刻と突き合わせ、きっかけの呼び出しを減らせるかを見る | 7.2 の段 4・heap-final の `heap-map-pins.txt` と `heap-map-steps.txt`。heap-final2 の段には外のスレッドの塊が無い |
| 3 | 直し 1 の後に 479 B が戻っていないことの確かめ（候補 1） | `SurfaceComposite`（`crates/wintf/src/ecs/graphics/composite.rs`）・`render_surface`（`systems/render.rs`） | `SurfaceComposite::new` → `storage` → `CreateBitmap`（UI スレッド・ドライバの中で 1 回 479 B が残った） | 直し前は 1 トーク 1 つ。heap-final・heap-final2 の段に 479 B は 0 個（7 節）。ただし古い範囲の塊は読みに出ない | 項目 1 の読みで 479 B が増えていないことを確かめる。増えていれば、大きさが変わる描画面が `spare` を通らない道を探す | 6 節の直し 1・7 節の 479 B の確かめ |

- 取る順の理由: 項目 1 の読みが項目 2・3 の確かめの前提になる（古い範囲の塊を数えられないと、どちらも「無い」と言い切れない）。

### 8.2 継続の spec の brief の下書き（要件 6.9）

- 名前の案: `idle-talk-growth-followup`（`/kiro-discovery` で起票する）。ゴールの版: v0.4.0。完了の基準: 15 分以内の経路つきのヒープの記録（rig の走り 1 本）で `areka_steps=0`、または残る段のすべてを上限のある控えの満ちる途中か上限のある一時の高水位と根拠つきで示すこと（判定の式は変えない）。あわせて檻（3.2・3.3・3.4 の決定論テスト）が緑。1 時間の走りは基準にも測りにも使わない。
- 残っていること:
  - トーク 1 回あたりの説明できていない差（8.1 の項目 1）。
  - 外のスレッドの確保だけの段（項目 2）。
  - 直し 1 の後の 479 B の確かめ（項目 3）。
- 測り方（1 回 15 分以内）: 経路つきの記録を 13 分の rig の走り 1 本で取り（`-DelayMinutes 4 -TraceMinutes 5` 程度・exe-final と同じ組み方）、`heap_map.py` を窓の前の確保も数える読みにして読む。heap-map の読みに 15 分近くかかった（7 節）ので、読みを軽くする道具の直しを先に入れる。仕掛けの数（`per_talk_kb`）は採否に使わない。1 時間の走りは取らない。静かな机も前提にしない（ほかの作業と並んだ走りで読めるよう、採否はヒープの記録の段の帰属と檻で決め、CPU の数は使わない）。
- 完了の形: 段ごとの判定表で、残る段が上限のある控えの満ちる途中か一時の高水位のいずれかと根拠つきで示せるか、`areka_steps=0`。外のスレッドの塊は、きっかけの呼び出しを減らす直しを入れるか、根拠つきで areka の直す対象から外す。
- 引き継ぐ物: 本 spec の `results/record.md`（4 節の判定表・7 節の段ごとの判定）、檻（3.2・3.3・3.4 の決定論テスト）、測りの仕掛けと道具の直し（`d5085f28f`・`040b75982`）。

## 9. 結び

### 9.1 帰属の要約

- 帰属した 7 つの道の外の道は無かった（3.5）。heap-base の 10 段のうち、areka 側の直す相手は 1 つだけで、描画面の合成の入れ物 `SurfaceComposite` の作り直しにドライバが残す 479 B（4 節・6 節の直し 1）。残りは上限のある控えの満ちる途中、定期的に回収される通り道、次か次の次のトークで置き換わる一時の高水位、外の部品が自分のスレッドで行う確保だった。

### 9.2 取り除いた物と道具の直し

- 取り除いた物: 直し 1（`c335d59da`）。描画面の大きさが変わるたびに作り直していた合成の入れ物を、上限つきで使い回す形にして、`CreateBitmap` を呼ぶ回数を減らし、トークごとに 1 つずつドライバに残る 479 B が生まれないようにした。
- 道具の直し: `d5085f28f`（CPU の採りで無効な標本を捨てて採りを続ける）・`040b75982`（ヒープの記録の止めを窓の後の最初の `steady_talk_done` の直後にする）。

### 9.3 最後の判定

- ヒープの記録: heap-final2（判定の走り）は `areka_steps=2`・`external_steps=0`。残る 2 段は、定期的に回収される通り道の今の塊 1 個（`UiSender::send<TextMsg>` の 4,224 B。読まれた後に解放される）と、残る塊の無い一時の山。補いの heap-final は `areka_steps=5`・`external_steps=1`（7.2）。`areka_steps=0` には届かなかった。
- メモリの判定: 開発者の裁定（5 節 05:50・12-10）で 1 時間の走りを取りやめたため、`mem verdict=settled` は測れておらず、判定は取っていない。

### 9.4 リークでないと判断した物（4 節）

要件 6.3 のとおり、判定の式は変えず、4 節の行ごとの根拠で次をリークでないと報告する。直したのは `SurfaceComposite` だけ。

- 上限のある控えの満ちる途中（直さない）:
  - 字の幅の控え `ProbeCache`: 上限 4 MiB・上限で表を手放す。
  - `ComposeCache`（`CAPACITY = 3` の LRU）と `last_show`: 入れ替わる。
  - `plan_mix::push_items` の計画の `Vec`: +704 B を 1 回だけ。
  - `GpuAtlas::leaf_with`: element の数で上限。
  - bevy の entity の番号の表: 128 から 256 へ 1 回伸びて止まる（ent-final の `[mem]` 行・上限は手元の空き 128 個の仕組み）。
- 定期的に回収される通り道の塊: `Block<TalkCommand>`・kanade から SHIORI への通り道（4,472 B）・UI アクターへ渡す通り道（`UiSender::send<TextMsg>` の 4,224 B。31 通ごとに塊ごと解放）。
- 一時の高水位（次か次の次のトークで置き換わる）: wintf の描画の系の下の D2D・DComp の塊・行の絵の D2D の塊・トークの一時の山（段を作った塊は 1 ms 前後で解放）。
- 1 回限りの伸び: emo2 の SHIORI の檻の 2 本目のトークに残る 48 B（3 本目以降は 0・檻が固定）。
- 寿命の控え（台詞やトークの終わりで捨てる）: 先渡しの区間の全文の控え・行の `TextLayout` の控え。
- 外の部品の 1 回限りの塊: heap-base のドライバのスレッド 42552 の 256 B ほかと 16,423 B は 4 節のとおりリークでない。heap-final のドライバのスレッド 42428 の塊と ntdll だけの経路の 54,200 B（スレッド 34460）は 7.2 のとおり 8.1 の項目 2 に渡した（リークでないとは言い切っていない）。
- 見えない所: 古い範囲に残る塊はこの読みに出ない（3.1）。「リークでない」は読めた範囲での判断。

### 9.5 檻の状況

- 檻 3.2・3.3: 緑。
- 3.4 の檻: 箱の文字（長いトーク 64 往復＝温め 16 往復の 4 倍）と時間切れの道の残骸 0・較正 40 B・高水位が緑（`alloc_talk_ways_tests` 12/12 を実装係と審査係の別の走りで 2 回、`alloc_` 31/31 を 1 回）。重い負荷の下で 1 回だけ、足場の温めの中の「トークはみな同じスレッドに乗る」が left 1 で赤だった。元は `areka-ghost` の `on_done` がトークのスレッドの戻りを待たずに枠を空けていたことで、直し 2（6 節）で塞いだ。

### 9.6 開発者への依頼

- ヒープの記録の仲介役を管理者の端末で外してください（要件 7.4）:
  `pwsh -NoProfile -File C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1 -Uninstall`
- 完了の承認の後、継続の spec を 8.2 の brief で `/kiro-discovery` から起票します。
