# 記録: idle-talk-growth-followup

## 1. 走りの一覧

| 名前 | 実行体（sha256・commit） | 窓 | 窓の中のトーク | 失った buffer／event | 結果の行 |
|---|---|---|---|---|---|
| `heap-base` | `exe-base`（`d7cc8c60…`・`1387c3da`） | 記録の始め 01:53:40.665Z（tracestats）〜止めの頼み 01:58:52.409Z（起こし 01:53:45.289Z・起動 01:48:21.097Z から止めの頼みまで 10.5 分） | 止めの頼みまでは 31 回（01:53:47〜01:58:47 の `steady_talk`。間隔 10 秒の検体の写し）。止めの遅れで ETL のヒープの出来事は 366.5 秒（01:59:47Z ごろ）まで続き、読みが窓の中に数えたトークは 35 回（talk_id 31〜65・01:53:47〜01:59:27） | 0／0 | `TALK-RIG RESULT code=1 name=heap-base mode=stack reason=heap_map_failed heap_map_code=1`（読みの入口の関数名の定数が未着地で止まった。ETL は残した）。直した読みで読み直した結果（`on\heap-map-sym1`）: `HEAP-MAP RESULT code=0 steps=12 areka_steps=9 external_steps=1 unpinned_steps=8 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none no_stack_mode=0 talks=35 survivors=2416 growing_groups=25 growing_live_groups=5 growing_areka_groups=21 high_water_groups=159 prewindow_frees=26928 prewindow_frees_unknown=1589 read_sec=1865.0` |

- `heap-base` の補い: 1 本目の起こしは検体（`target\nar-samples\manual\emo2`）が無く `code=3` で走らずに止まった（`cargo run -p sample-ghost-kit --bin nar-sample-path -- emo2` で作って起こし直した）。`trace_stop_utc` 02:05:28.642Z は仲介役の止めと ETL の合わせ（merge）の終わりの時刻で、記録の出来事は止めの頼みの直後で終わる。走りの終わりの読みは `SCANNED lines=134481721 sec=1729.4 cpu_sec=973.5` まで進んだ。

実行体の組:
- `exe-base`（`target\perf\talk-rig\exe-base\`）: 組んだ commit `1387c3dabb2254f66b159f62724a5e427ac9d5ed`（今の main `c742bb6ff` を含む枝の先頭。製品のコードは main と同じ）。作業木の根で `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` を環境変数だけで与え、`cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc`。`Cargo.toml`・`Cargo.lock` は変えていない。
  - `areka.exe` `d7cc8c60662eb687d7a0781d850f3341e387a50934ad154e588d6f644558f508`
  - `areka.pdb` `a3ad21c775485fd15b59c44940af9b693ba98fbb0f997a924da8fa739f8f28a6`
  - `areka-shiori-host.x86.exe` `447168d547283a37733c0209d433689cef785be85c0193d842831051edaf640d`

## 2. 読みの速さ

基準の記録 `heap-base`（`on\heap.etl`、dumper の行 134,481,721 行）で測った。目標は `read_sec` ≤ 300 秒。

| 測り | 中身 | 秒 |
|---|---|---|
| ⑴ | 記号の控えを空の `target\perf\symcache-cold` にして `xperf -i heap.etl -symbols -quiet -a dumper` を捨て先へ | 1928 |
| ⑵ | 同じく `-symbols` なしの dumper を捨て先へ | 1467 |
| ⑶ | 今の読み（入口＋核、記号つき）。`HEAP-MAP SCANNED lines=134481721 sec=1729.4 cpu_sec=973.5` | 1729 |

- ⑶ の測り直し（直した読み・`--run-dir` つき・出力先 `on\heap-map-sym1`）: `HEAP-MAP SCANNED lines=134481721 sec=1760.0 lines_per_sec=76411 cpu_sec=1034.8`、`read_sec=1865.0`。裁定により分かれ道 S・P は当てない（5.2・5.3 は実施せず、5.4 は閉じる）。後の記録（窓 2 分・間隔 6 秒）の読みの秒は `heap-final` で測って書く。
- ⑵ が 300 秒以上なので、分かれ道 S も P も当てずに開発者の裁定を仰いだ（2026-12-11）。記号を外しても dumper の流しだけで 1467 秒あり、入口の解きを軽くする P も記号を後から解く S も、この床より速くはならない。
- 記号なしの dumper の `Stack` の行の形（分かれ道 S の読み方の前提）:
  `Stack, TimeStamp, ThreadID, No., Address, Image!Function` の `Image!Function` が `ntoskrnl.exe!0xfffff8079d54d834` のように「像の名!番地」になる。像の名はそのまま出るので種別（`classify`）は記号なしでも決まり、関数の名は像の読み込みの番地から相対の番地を出して DbgHelp で解くことになる。

## 3. 時刻の対応

- 対応の源: `on\tracestats.txt` の `Start time (UTC)` 2026/12/11:01:53:40.6647829 を ETL の 0 とし、`run.log` の `steady_talk` の UTC を（UTC − 記録の始め）× 1000 で ETL の ms に写した（`heap_talks.py` の `read_etl_start`・`read_talk_marks`・`TimeBase`）。
- 0 の確かめの目印: `SCRIPT_RECEIVE_FUNCTION = "on_shiori_reply"`（`areka_kanade::schedule::on_shiori_reply`。SHIORI の返りを受けて台本から `start_talk` を起こす関数）。
- 読み方: `heap-base` の `on\heap.etl` を、トークの始まりの前後 400 ms に絞って `xperf -i heap.etl -symbols -quiet -a dumper -range <始め µs> <終わり µs>`（`_NT_SYMBOL_PATH` は `bin-on`、`_NT_SYMCACHE_PATH` は `target\perf\symcache-cold`）で読んだ。1 区間 約 1.5 分。
- 選ばなかった名: `start_talk` はトークごとに 1 回だが、確保が `steady_talk` の記録より約 20 µs 前（4 回とも）で、読みの目印の区切り（トークの始まり〜次の始まり）では前の周期に入り、その周期の最初の当たりが次のトークの確保になって差が約 +10 秒にずれる。`TalkDriver::on_start` はトークごとに記録の後（+11〜+27 ms）に現れるが、フレームの名が `on_start<enum2$<…> >` と型の引数で終わり、名の照合（同じか `::名` で終わる）に合わない。`parse_response_with` は台本の無い返りでも現れる。
- 確かめた行（`on_shiori_reply` を経路に持つ確保。トークごとに、記録の前の確保 1 つと記録の後の最初の確保 1 つ。後のものが目印になる）:

| talk_id | `steady_talk`（UTC） | `steady_talk`（ETL ms） | 記録の前の確保（ETL ms） | 目印（ETL ms） | 差（ms） | 目印の行 |
|---|---|---|---|---|---|---|
| 33 | 01:54:07.059907 | 26395.124 | 26395.101 | 26395.985 | +0.861 | `HeapAlloc, 26395985, areka.exe (8124), 7948, …, 0x000000c0` ← `steady::step` ← `dispatch_phase` ← `on_shiori_reply` |
| 34 | 01:54:17.062258 | 36397.475 | 36397.456 | 36398.108 | +0.633 | `HeapAlloc, 36398108, areka.exe (8124), 7948, …, 0x000000c0` ← 同じ経路 |
| 35 | 01:54:27.061946 | 46397.163 | 46397.141 | 46397.808 | +0.645 | `HeapAlloc, 46397808, areka.exe (8124), 7948, …, 0x000000c0` ← 同じ経路 |
| 38 | 01:54:57.077181 | 76412.398 | 76412.380 | 76417.519 | +5.121 | `HeapAlloc, 76417519, areka.exe (8124), 7948, …, 0x000000c0` ← 同じ経路 |

- 4 回とも目印は記録の後 1 秒以内で、tracestats の 0 のまま（ずらさない）で合う見込み。全トークでの中央値は読みの `zero_` の欄で確かめる。
- 区間の書き出しは `target\perf\task17\t33.txt`・`t34.txt`・`t35.txt`・`t38.txt`。

- 全体の読み（`heap-map-sym1`）での 0 の確かめ: `zero_checked=1 markers=35 marker_median_ms=2.700 marker_spread_ms=274.235 offset_ms=0.000`。35 トークのすべてで目印が見つかり、差の中央値 2.7 ms で 1 秒の幅に収まるので、記録の始めの時刻（tracestats）のままずらさない。境の近くの生き残り `near_boundary_survivors=626`。
- 読みの結果の行: `HEAP-MAP RESULT code=0 steps=12 areka_steps=9 external_steps=1 unpinned_steps=8 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none no_stack_mode=0 talks=35 survivors=2416 growing_groups=25 growing_live_groups=5 growing_areka_groups=21 high_water_groups=159 prewindow_frees=26928 prewindow_frees_unknown=1589 read_sec=1865.0`

## 4. 項目 1〜3 の帰属

### 項目 1

#### 読み方

- 入力: `heap-base` の `on\heap-map-sym1\` の 7 ファイル（段は `heap-map-pins.txt`・`heap-map-steps.txt`、まとめは `heap-map-talks.txt`、塊ごとの周期と確保の時刻は `heap-map-survivors.txt`、経路は `heap-map-stacks.txt`）。大きなファイルは道具（`target\perf\task71\` の小さな python）で要る行だけを抜いて読んだ。
- 周期: 周期 0 は窓の始め〜トーク 31 の始め、周期 k（1〜35）はトーク 30+k の始め〜次のトークの始め。生き残りは「窓の中で確保され、記録の終わりに生きている塊」で、周期の並びはその塊を確保した周期ごとの数。最後の 2 周期（34・35＝トーク 64・65）だけに居るまとめは今の式で `high-water`（最後のトークの今の塊）になる。
- 経路の名前: 最も内側の areka.exe のフレーム。`areka-called` はその下で外の部品（D2D・D3D・DComp・GPU ドライバ）が確保した塊。
- 名前の読み替え 2 つ: ⑴ `tracing_subscriber::layer::layered::impl$1::event<…CaptureLayer…>` は層を重ねた全体の型の引数で名が付いた 1 つの関数で、中身は `HistoryLayer::on_event`（インライン化）。⑵ `areka_emo_text::bindings::ID2D1DeviceContext::CreateBitmap` は wintf の `composite::create_bitmap` からも呼ばれる（同じ機械語の関数が 1 つの名にまとめられている）ので、どちらの道かは経路の 1 つ外のフレームで分けた。
- 細かい確かめ: 87 B の塊の解放の有無を見るため、トーク 41 の行の描きの 0.9 秒（ETL の 112.9〜113.8 秒）だけを `xperf -range 112900000 113800000` で書き出した（`target\perf\task71\r113.txt`）。

#### 段ごとの帰属（12 段）

| 段 | 始まり（ETL ms） | トーク（始まりからの秒） | 足した KB | 帰し方 | 留め具（記録の終わりに生きる塊）と範囲を一時に埋めた物 | 判定 |
|---|---|---|---|---|---|---|
| 1 | 26,597.7 | 33（+0.2） | 48 | areka | 留め具 73 個: 最後の 2 トーク（338〜351 秒の確保）の描画の塊 59 個（`render_surface`・`CreateBitmap` の下の 1,711／112／24 B、先渡しの `lookahead::advance_state` 24 B×19・`state::clone`・`StyleTable::canonical`）と、GPU ドライバの 87 B 14 個（270・300・310 秒の確保。`sync_lines` の `CreateBitmap`・`SurfaceComposite::present`・`areka::main` の下） | 最後の 2 トークの塊は一時の高水位（引き継ぎ）。87 B は判定表の「ドライバの中に残る 87 B の対ほか」（直す相手） |
| 2 | 36,606.1 | 34（+0.2） | 8 | areka（留め具無し） | 範囲を埋めたのは `SurfaceComposite::present`・`CreateBitmap`・`render_surface` の下の塊（寿命の中央 52 ms・最大 74 秒）で全部解放 | 一時の山（引き継ぎ） |
| 3 | 46,412.6 | 35（+0.0） | 180 | external | ドライバのスレッド 1316 の 32,807 B（250 秒）・スレッド 14984 の ntdll だけの経路の 54,200 B（280 秒） | 外のスレッドだけの段。項目 2（7.2）で扱う |
| 4 | 58,458.5 | 36（+2.1） | 24 | areka | 留め具 13 個: 最後のトークの `CreateBitmap` の下の 47 B×8・`draws_bitmap_glyphs` の 56 B・`event_listener::Event::listen` の 56 B（348〜352 秒）、`UiSender::send<TextMsg>` の 4,224 B（350 秒）、`areka::main` の下の 72 B×2（310 秒・トーク 61 のテクスチャの作りの塊の組） | 一時の高水位と通り道の今の塊（引き継ぎ） |
| 5 | 96,542.6 | 40（+0.1） | 24 | areka（留め具無し） | `sync_lines`・`present`・`CreateBitmap`・`areka::main` の下の塊（寿命の中央 1.4 ms・最大 29 秒）で全部解放 | 一時の山（引き継ぎ） |
| 6 | 156,838.6 | 46（+0.4） | 8 | none | 範囲に入った塊は 0 | 残る塊なし |
| 7 | 230,508.2 | 53（+4.1） | 132 | areka | 留め具 116 個: ドライバのスレッド 1316 の 256 B×93（230〜340 秒）とスレッド 14984 の `D3DCompiler_47.dll` 256 B×2・`Microsoft.ui.xaml.dll` 264 B（280 秒）、最後の 2 トークの `render_surface`・`CreateBitmap`・`present_actor`・`draws_bitmap_glyphs` の下の 20 個（338〜351 秒） | 外のスレッドの塊は項目 2（7.2）。areka の側は一時の高水位（引き継ぎ） |
| 8 | 277,357.0 | 58（+1.0） | 132 | areka（留め具無し） | `sync_lines` の閉包の下 257 KB・`sakura::lexer::scan` 65 KB（寿命の最大 21 ms）で全部解放 | 一時の山（引き継ぎ） |
| 9 | 286,502.1 | 59（+0.1） | 48 | areka（留め具無し） | `sync_lines` 52 KB・`lexer::scan` 36 KB（最大 1.4 ms） | 一時の山（引き継ぎ） |
| 10 | 316,428.9 | 62（+0.0） | 68 | areka（留め具無し） | `TalkDriver::on_start` 20 KB（最大 9 ms） | 一時の山（引き継ぎ） |
| 11 | 326,442.2 | 63（+0.0） | 68 | areka（留め具無し） | `sync_lines` 69 KB・`sink::preview`・`apply_held`（最大 5.7 秒） | 一時の山（引き継ぎ） |
| 12 | 338,106.4 | 64（+1.7） | 36 | none | 範囲に入った塊は 0 | 残る塊なし |

- `areka_steps=9` は段 1・2・4・5・7・8・9・10・11。そのうち留め具のある段 1・4・7 を留めているのは、最後の 2 トークの塊（今の式の作りで必ず残る）と、下の 87 B の塊と、外のスレッドの塊だけ。

#### `present` が 2 以上のまとめの帰属（63 まとめ）

`heap-map-talks.txt` の `group` の行は 340、そのうち `present` が 2 以上が 63（`growing` 25・`high-water` 35・`once` 3）。持ち主が同じまとめは 1 行に寄せ、行の名を判定表（5 節）の持ち主の列に合わせた。まとめは「印・種別・大きさ・経路の番号（stacks）」で書く。

| まとめ（印・種別・大きさ・stacks・周期の並びの要点） | 持ち主（判定表の行） |
|---|---|
| growing areka 519 B・464 B（866）、once areka 505 B（866）、growing areka 104 B（868・35 周期に 1 個ずつ）・20 B と 12 B（867・同じ）、growing-live の `body_text`（866・0→16,417 B）と `tracing…event`（867・868・1224・0→5,136 B） | ログの履歴の置き場 `History`（script の種別の列） |
| growing areka 32 B（1093・1189・周期 1〜18 に 11 個、どれも別のスレッド）、growing-live（0→352 B・周期 19 から平ら） | 変換の伝播の作業の待ち行列 `WorkQueue::local_queue` |
| growing areka-called 1,536／168／88 B（1204／1205／1203）と `CreateCommandList` の 232 B（1200）・40 B（1201・1202）。どれも周期 2・11・17 に 1 個ずつ、growing-live（1,792→3,584→5,376 B で以後平ら） | GPU のアトラスの葉の命令の列（引き継ぎ） |
| growing areka-called 87 B `CreateBitmap`（697・698・1395・1396・present 19・65 個）、87 B `SurfaceComposite::present`（1358・1359・周期 8・27・31）、`render_surface` の 56 B（1253）と 32 B のうち 1254（周期 4・13）、once areka-called 87 B `render_surface`（313〜315・周期 32・34・35） | ドライバの中に残る 87 B の対ほか |
| growing areka-called 224 B `sync_lines::closure$2`（1236・present 12・16 個・周期 3〜30） | D2D の中に残る 224 B（行の記録の下） |
| growing areka-called 479 B `CreateBitmap`（540・601・present 22・25 個） | 合成の入れ物の作り直しの 479 B。**項目 3（7.5）で扱う**。経路は 2 つ: 601 は `SurfaceComposite::new` → `storage` → `create_bitmap`、540 は `render_surface` → `create_bitmap`（`SurfaceComposite::new` を通らない） |
| `CreateCommandList` 232 B・40 B のうち周期 35 の 153・156・157・158、`render_surface` 32 B のうち 1254 のほかの 12 経路（285 ほか・周期 32・34・35）、high-water areka-called の `render_surface` 34 まとめ（5,319〜16 B）と `areka::main` 224 B（673）、once areka-called 6,919 B `render_surface`（312・周期 32・34・35） | 描画の最後の 1〜2 トークの D2D・DComp・ドライバの塊（引き継ぎ） |
| growing external-thread 8 まとめ（`igd10umt64xe.dll` の 3,376／1,344／288／256／120／80／60／20 B）と growing-live external-thread（0→158,594 B） | 外のスレッド。**項目 2（7.2）で扱う** |

- reactor のスレッドと通知領域のアイコン: reactor のスレッド（31016。経路は `areka_reactor::foundation` の起こしの中の `windows_reactor::native::bindings::impl$51::Start::closure$0` → `Microsoft.ui.xaml.dll` の受け取りの回し → `user32` → `combase`・`rpcrt4`）の生き残りは周期 5（46,457 ms）の 3 個 2,608 B（1,120・8・1,480 B）だけで、その経路の量は周期 5 から終わりまで 2,608 B のまま（判定表の「reactor のスレッドの COM の受け取りの塊」）。通知領域のアイコンの道（`areka-reactor` の `reactor_thread/notify_icon.rs`、reactor のスレッドで動く）の経路を持つ生き残りと段の留め具は 0。外のスレッドの 128 B の生き残りは 29 個で、29 個とも周期 28（280,658.7〜280,659.9 ms）・スレッド 14984、DLL ごとに 1 個ずつ（経路の名が `Microsoft.UI.*`・`Microsoft.ui.xaml.dll`・`dcompi.dll`・Intel の `ControlLib.dll`・`IntelControlLib.dll` など 29 本の DLL。`heap-map-talks.txt` では `once external-thread size=128` の 29 まとめ）。周期 5 の外のスレッドの生き残りは、スレッド 31892 の `rpcrt4.dll`（4,172 B×5・1,480 B・656 B×2・152 B・80 B・32 B）と `bcryptprimitives.dll` 304 B、ドライバのスレッド 1316 の 20 B×36・256 B×18 で、128 B は無い。これらとスレッド 14984 のほかの塊（スレッド 14984 の生き残りは 128 B の 29 個を含めて 110 個で、どれも周期 28）は areka のフレームを持たないので項目 2（7.2）で扱う。
- トークごとの残りの量（最後の 2 周期を除く周期 0〜33・areka の側）: ログの履歴が 1 トーク約 630 B（34 トークで 20.4 KB）、ドライバの 87 B の対が平均約 0.9 対（約 160 B）、D2D の 224 B が約 0.5 個（約 110 B）、479 B が約 0.7 個（項目 3）。ほかの areka の側の生き残りは 1 回限りの物か上限で止まる物。

#### 87 B と 224 B の確かめ（上流の判定を判定し直した根拠）

- 87 B の対: 確保はどれも GPU ドライバ（`igd10umt64xe.dll`）の同じ関数 `…c08dda` を通り（`render_surface` の 313〜315 のほかは、その外の `…ae42d7` → `…aaf798`／`…aaf7aa` まで同じ）、その上は d3d11 → d2d1 → `CreateBitmap`（行の記録の閉包 `sync_lines::closure$2` から 60 個、wintf の `render_surface` → `create_bitmap`・`SurfaceComposite::present`／`compose` から 17 個）。2 個ずつ、多くは 20〜150 µs の間に確保される。
- 解放の有無と、絵の作りとの数の比（`r113.txt`・ETL の 112.9〜113.8 秒・トーク 41 の行の描き。`target\perf\task71\cnt.py` で数えた）: `sync_lines` の閉包の下で `CreateBitmap` を通った確保は、大きな塊が 1,711 B×32（区間の中で 28 個解放）・2,303 B×24（23 個解放）、5,319 B ほか 14 種の大きさが 8 個ずつ（7〜8 個解放）。同じ道の 87 B は 6 個（3 対。113,398.483／.504・113,506.967／.989・113,550.901／551.046 ms）だけで、区間の中の解放は 0、6 個とも生き残りに居る（記録の終わりまで 250 秒以上生きた）。87 B の対は `CreateBitmap` のたびには現れない（大きな塊 56 個・8 個ずつの組に対して 3 対）。同じ区間の `render_surface` の下の `CreateBitmap` の確保（1,711 B×2・2,303 B×3・479 B×1 ほか）に 87 B は無い。1,711 B・2,303 B の `CreateBitmap` の下の生き残りは最後の 2 周期にしか無い（大きな塊は解放されている）。周期 0（4.3〜4.6 秒）の 10 個は窓の終わりまで 360 秒生きた。生き残りの数は周期 0 の 10 個から周期 31 までに 60 個へほぼまっすぐ増え、窓の中で頭打ちが見えない。
- 224 B: 確保は d2d1 の中の CRT の確保（`msvcrt` ← d2d1 `…a5bc83` ← `…91a26a` …）で、その外は d2d1 の入口 `…cf531` → `sync_lines::closure$2`（`GpuAtlas::leaf_with` の命令の列の作りの経路と同じ入口）。周期 3〜30 の 16 個は窓の終わりまで生きた。0.9 秒の書き出しには、この d2d1 の経路の 224 B の確保が 0 個で、この経路の塊が解放されるところは観測していない。書き出しに居る `sync_lines` の閉包の下の 224 B は 1 個で、経路は別（`draws_bitmap_glyphs` → DWrite → `ucrtbase`）、51.5 ms で解放された（ほかに `overhang_metrics` → DWrite の 224 B が 2 個、0.7〜1.9 ms で解放）。大きさが同じ別の確保なので、d2d1 の経路の塊が解放される根拠にも残る根拠にもならない。d2d1・ドライバの中の控えで、いずれ使い回される余地は残る。
- 上流の「行の絵の D2D の塊（1,536 B・24／47 B）」「wintf の描画の系の下の D2D・DComp の塊」は、この読みでも最後の 2 周期にしか居ない（1,711 B・47 B など）ので引き継ぐ。87 B と 224 B は上流の表に無い塊で、「次のトークで置き換わる」が成り立たない（35 トークをまたいで残る）ので、新しい持ち主として判定した。
- 直しの効きは推定: 観測したのは「`CreateBitmap` の道（87 B）と d2d1 の入口の道（224 B）で確保され、窓の中で解放が見えない」ことまでで、ドライバ・D2D の中でこの塊が何に付いて生まれるかは観測していない。areka の側の絵の作りを減らす直しでこの塊が減るかは、直しの後の `heap-final` の読みで決める。減らなければ要件 6.7 のとおり重点改修項目へ渡す。

#### 項目 1 の閉じ

- `growing` のまとめ 25 と、`present` が 2 以上のまとめ 63 のすべてを、上の表で持ち主へ帰した（外のスレッドの 8 まとめは項目 2、479 B の 1 まとめは項目 3 へ渡す）。12 段もすべて持ち主へ帰した。
- areka の側で「解放・使い回し・定期的な回収の仕組みが確かめられない」のは、ドライバの中に残る 87 B の対ほかと、D2D の中に残る 224 B の 2 つ。どちらも外の部品の中の仕組みは観測できないので、areka の側の呼び出し（絵の作り）を減らす直す相手として 6 節の一覧に載せた（直しで減るかは推定。`heap-final` で決める）。ほかは上限と仕組みの根拠でリークでない。
- `growing_areka_groups=21` の内訳: `growing` の areka 6 と areka-called 11 の 17 まとめに、`growing-live` の areka の側 4（areka 3＝`body_text`・`tracing…event`・`propagate_descendants_unchecked`、areka-called 1＝`GpuAtlas::leaf_with`）を足した数。`growing` の残り 8 と `growing-live` の残り 1 は external-thread。
- 上流（`idle-talk-growth` の記録 4 節）でリークでないとした持ち主のうち、この読みの `present` 2 以上のまとめに現れなかった物は、5 節の判定表の「上流から引き継ぐ持ち主」の行に、反する根拠が無いことの確かめと合わせて書いた（要件 3.7）。

### 項目 2

### 項目 3

## 5. 判定表

| 持ち主 | 確保の場所 | 寿命 | 解放の仕組み | 使い回しの仕組み | 定期的な回収 | 待機の中で起きるか | 判定 | 根拠 | 引き継ぎ |
|---|---|---|---|---|---|---|---|---|---|
| ログの履歴の置き場 `areka_session::log_history::History` の script の種別の列（記録 1 件＝`Arc<Record>` 104 B と名・表示の語の 20／12 B と本文 約 470 B、列の `VecDeque` の伸び）。まとめ: growing areka 519／464 B と once 505 B（866）・104 B（868）・20／12 B（867）、growing-live の 866 と 867・868・1224 | kanade のスレッドの `areka_kanade::schedule::step` が出す台本のログ → `tracing_core::event::Event::dispatch` → 履歴の層（`HistoryLayer::on_event`。名は層の全体の `Layered::event<…>`）→ `body_text`（`format_inner`）・`box_new_uninit`・`VecDeque::grow` | 1 トーク 1 件。周期 1〜35 に 1 個ずつ確保して記録の終わりまで生きる（窓では解放 0）。量は 0→16,417 B（本文）と 0→5,136 B（記録の箱と列） | 種別ごとの件数が `PER_KIND_CAP`（1,000）かバイトの和が `PER_KIND_BYTE_CAP`（2 MiB）を超えると `push` が最古から `pop_front` で捨てる | 列は最新 1,000 件の環。本文は `fit_text` で 4,096 字に切り詰めて長さに縮める | 1,000 件を超えた後は 1 件積むたびに 1 件捨てる | 起きる（トークのたびの `push`。満ちるまでは伸びるだけ） | リークでない（上限のある控えの満ちる途中。1 件 約 630 B×1,000 件で 約 630 KB と列の 8 KB が上限で、2 MiB には届かない） | `crates/areka-session/src/log_history.rs` の `PER_KIND_CAP`・`PER_KIND_BYTE_CAP`・`History::push` の `while … pop_front`。`log_history_cap_tests.rs` が上限を固定。読みの 104 B が 35 トークに 1 個ずつ（`present=35 count=35`） | 新しい持ち主（上流の表に無い） |
| 変換の伝播の作業の待ち行列 `wintf::ecs::common::tree_system::WorkQueue::local_queue`（`Parallel<Vec<Entity>>`＝スレッドごとの `Vec<Entity>`）。まとめ: growing areka 32 B（1093・1189）と growing-live（0→352 B） | `propagate_parent_transforms` の `for_each_init` と `propagation_worker` → `propagate_descendants_unchecked` → `Vec::reserve`（bevy の作業のスレッド） | 周期 1〜18 に 11 個。11 個とも別のスレッド（23740・25540・33076・7324・14900・23804・24176・27228・28692・29548・33776）で 1 個ずつ。周期 19 から終わりまで 352 B のまま | 系の資源（`Local<WorkQueue>`）の寿命 | 送ったら `outbox.clear()`（容量は残す）で空にし、同じスレッドの次の伝播で使い回す。スレッドごとに 1 本で、本数は作業のスレッドの数で上限 | — | 起きる（毎フレームの伝播で使い回し） | リークでない（上限のある控えの満ちる途中。作業のスレッドが初めて触れたときに 1 本できる） | `tree_system.rs` の `WorkQueue`・`send_batches_with`、bevy_utils 0.20.1 `src/parallel_queue.rs`（`Parallel { locals: ThreadLocal<RefCell<T>> }`・`borrow_local_mut`）、thread_local 1.1.10（スレッドごとに 1 席） | 新しい持ち主 |
| GPU のアトラスの葉の命令の列（`GpuAtlas::leaf_with` と、その中の `CreateCommandList`）。まとめ: growing areka-called 1,536／168／88 B（1204／1205／1203）・232 B（1200）・40 B（1201・1202） | `EmoPresenter::apply_show` → `GpuAtlas::prepare` → `leaf_with` → `CreateCommandList` → d2d1（UI スレッド） | 周期 2・11・17 に 1 組ずつ（初めて描く element）。量は 1,792→3,584→5,376 B で以後平ら | 装置を作り直すと捨てる | `leaves` は `vec![None; atlas.len()]` で element の数が上限。1 度作れば以後使い回す | — | 初めて描く element のときだけ | リークでない（上限のある控えの満ちる途中） | `crates/areka-emo-present/src/gpu_atlas.rs` の `leaves`・`leaf_with`（上流の 4 節と同じ） | 引き継ぎ |
| ドライバの中に残る 87 B の対ほか（GPU ドライバ `igd10umt64xe.dll` が UI スレッドで絵（テクスチャ）を作るときに確保する塊）。まとめ: growing areka-called 87 B `CreateBitmap`（697・698・1395・1396）・87 B `SurfaceComposite::present`（1358・1359）・`render_surface` の 56 B（1253）と 32 B の 1254（Intel の `igdgmm64.dll`）、once areka-called 87 B `render_surface`（313〜315） | ⑴ 行の記録 `areka_emo_text::viewbox_draw::record::sync_lines::closure$2` → `CreateBitmap`（行の絵 `bake_tile` かフェードの絵 `bake_fade_tile`。インライン化で経路からは分けられない）→ d2d1 → d3d11 → ドライバの `…c08dda`：60 個 ⑵ wintf の `render_surface` → `composite::create_bitmap`・`SurfaceComposite::present`／`compose` と、DComp の中の描き（`areka::main` の受け取りの回しの下）：87 B 17 個 ⑶ `render_surface` の下の `igdgmm64.dll` の 32／56 B：6 個（周期 4・13） | 87 B は平均 1 トーク 約 0.9 対で、周期 0 の 10 個から周期 31 までに 60 個へほぼまっすぐ増える。窓の中で解放は見えない（0.9 秒の書き出しの確保 6 個はすべて記録の終わりまで生存）。同じ絵の作りの大きな塊（1,711・2,303 B ほか）は次のトークまでに解放され、生き残りは最後の 2 周期だけ | areka の側は絵を捨てる（行の絵は次の台詞の切れ目、wintf の絵は作り直し）。ドライバの中のこの塊の解放は見えない（ソースが無く確かめられない） | areka の側は行の記録・フェードの記録のたびに新しい絵を `CreateBitmap` で作り、使い回さない。ドライバの側の控えかどうかは観測できない | 見えない | — | **直す相手**（ドライバの中の解放の仕組みは確かめられない。観測したのは、`CreateBitmap` の道で確保されて窓の中で解放が見えないことと、87 B の対が `CreateBitmap` のたびには現れないこと（`r113.txt` の `sync_lines` の下で大きな塊 1,711 B×32・2,303 B×24 に対して 3 対）まで。areka の側の絵の作りを減らす直しで減るかは推定で、`heap-final` で決める。減らなければ要件 6.7 の重点改修項目へ渡す） | 4 節の「87 B と 224 B の確かめ」。`heap-map-survivors.txt` の 87 B の周期の並び、`target\perf\task71\r113.txt`（ETL の 112.9〜113.8 秒）の 87 B の確保 6 個と経路 | 判定し直し（新しい塊。上流の「行の絵の D2D の塊（1,536・24／47 B）」は下の行で引き継ぐ） |
| D2D の中に残る 224 B（行の記録の下の d2d1 の CRT の確保）。まとめ: growing areka-called 224 B（1236）。同じ道の 1 回限りの 8,192 B（1429・周期 21）・240 B（1431・周期 22）・96 B（1360・周期 8） | `sync_lines::closure$2` → d2d1 の入口 `…cf531` → … → `…91a26a` → `…a5c1de` → `…a5bc83` → `msvcrt`（UI スレッド） | 周期 3〜30 の 12 周期に 16 個（1 トーク 約 0.5 個）。記録の終わりまで生きる。0.9 秒の書き出し（`r113.txt`）にこの経路の確保は 0 個（同じ大きさで 51.5 ms で解放された 1 個は `draws_bitmap_glyphs` → DWrite の別の経路） | D2D の中（見えない） | 見えない | 見えない | — | **直す相手**（D2D の中の仕組みは確かめられない。観測したのは、この経路の 16 個が窓の中で解放されないことまで。D2D・ドライバの中の控えである余地は残る。行の記録・フェードの記録の回数を減らす直しで減るかは推定で、`heap-final` で決める。減らなければ要件 6.7 の重点改修項目へ渡す） | `heap-map-survivors.txt` の 1236 の 16 個の周期の並び。`sync_lines` の経路の量は周期 21 に 8,192 B の 1 回限りの伸びで 13.9→21.8 KB へ上がり、以後 22〜26 KB で平ら | 判定し直し（新しい塊） |
| 合成の入れ物の作り直しで残る 479 B（growing areka-called 479 B・540・601） | 601: `render_surface` → `SurfaceComposite::new` → `storage` → `create_bitmap` → ドライバ。540: `render_surface` → `create_bitmap` → ドライバ | 25 個・22 周期（周期 0〜34） | — | — | — | — | 項目 3（7.5）で判定する | 項目 3 | 項目 3 で扱う |
| 描画の最後の 1〜2 トークの D2D・DComp・ドライバの塊（high-water areka-called の `render_surface` 34 まとめと `areka::main` 224 B（673）、`CreateCommandList` と `render_surface` 32 B の周期 32・34・35 の経路、once areka-called 6,919 B `render_surface`（312）） | `render_surface` と `areka::main`（DComp の受け取りの回し）の下の d2d1・d3d11・ドライバ（UI スレッド） | 確保は周期 32・34・35（トーク 62・64・65＝今の描画面の絵）。窓の後の解放は見えない（記録が終わる） | D2D・DComp・ドライバの中で、後のトークの描画で解放（同じまとめの塊は周期 32 より前に生き残りが無い） | 次か次の次のトークの塊に置き換わる | 後のトークの描画 | 起きる（トークのたび） | リークでない（一時の高水位） | 周期の並び（最後の 2 周期か周期 32 だけ）。上流の 4 節の「wintf の描画の系の下の D2D・DComp の塊」「行の絵の D2D の塊」と同じ持ち主で、この読みでも 1,711／47 B などは最後の 2 周期にしか居ない | 引き継ぎ |
| トークの一時の山（段 2・5・8〜11 を埋めた塊） | `sync_lines` の閉包の下・`sakura::lexer::scan`・`TalkDriver::on_start`・`SurfaceComposite::present`・`CreateBitmap`・`sink::preview`・`apply_held` | 段ごとに中央 0.6〜52 ms・最大 74 秒で全部解放 | 使い終わりで解放 | ヒープの空きへ戻り、後のトークの山が使う | — | 起きる | リークでない（一時の高水位。留め具 0） | `heap-map-steps.txt` の段 2・5・8〜11 の塊（`free_ms=LIVE` 0 個） | 引き継ぎ |
| 字の合図を UI アクターへ渡す通り道の今の塊（4,224 B・段 4 の留め具）と、ほかの通り道の今の塊（`Block<TalkCommand>` 6,208 B・`KanadeMsg` の 2,984 B・`round_trip` の 4,472 B。どれも経路の量が平らか 0 と今の 1 塊の間を行き来し、`present` 2 以上のまとめに無い） | `UiSender::send<TextMsg>` → async-channel の塊・std の `mpmc::list::Block` | 今の塊 1 個（周期の並びで量が平ら） | 受け手が塊の最後の通を読むと塊ごと解放 | 塊を使い切るたびに次の塊を 1 つ | 31 通ごと | 起きる | リークでない（定期的に回収される） | 上流の 4 節と同じ（concurrent-queue 2.5.0・std の `BLOCK_CAP = 31`）。この読みの経路の量は 4,224・6,208 B のまま | 引き継ぎ |
| reactor のスレッドの COM の受け取りの塊（1,120・8・1,480 B） | reactor のスレッド 31016: `areka_reactor::foundation` の起こし → `windows_reactor::native::bindings::impl$51::Start::closure$0` → `Microsoft.ui.xaml.dll` の受け取りの回し → `user32` → `combase`・`rpcrt4` | 周期 5（46,457 ms）に 1 回 3 個。以後その経路の量は 2,608 B のまま（周期 5〜34） | COM の中（見えない） | — | — | — | リークでない（1 回限り。トークを重ねて増えない） | `heap-map-talks.txt` の `windows_reactor…Start::closure$0` の経路の量が周期 5 から 2,608 B で平ら。reactor のスレッドの生き残りはこの 3 個だけ | 新しい持ち主（reactor） |
| 通知領域のアイコン（`areka-reactor` の `reactor_thread/notify_icon.rs`） | — | 生き残り 0・段の留め具 0 | — | — | — | — | 残り無し | 生き残りと経路の書き出しに通知領域のアイコンの道の名が 0（reactor のスレッドの生き残りは上の 3 個だけ） | 新しい持ち主（reactor） |
| 上流から引き継ぐ持ち主 ⑴ 字の幅の控え `ProbeCache`（上流 12,816 B） | 上流の 4 節と同じ（`DWriteMetrics::measure_default` → `ProbeCache::keep`） | この読みでは生き残り 0・段の塊 0 | 上流と同じ（上限で `admit` が表を手放す） | 上流と同じ（上限 4 MiB） | 上限に届いたとき | 新しい字が来たとき | リークでない（上限のある控え） | 反する根拠なし: `ProbeCache`・`measure_default` の名が `heap-map-survivors`・`stacks`・`talks`・`pins`・`steps` の 5 ファイルに 0 行。12,816 B の areka の側のまとめも 0（窓は起動の 5.3 分後からで、窓の中で表は伸びていない） | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑵ 着せ替えの合成の控え `ComposeCache` と `last_show` の BindSet（上流 40／48 B） | 上流と同じ（`areka-emo-present` の `cache.rs`・`presenter/hub.rs`） | この読みでは最後の周期の 1 組だけ | 上流と同じ（満杯で最も古い 1 件を捨てる・次の提示で置き換え） | 上流と同じ（`CAPACITY = 3` の LRU） | 置き換えのたび | トークの着せ替え | リークでない（上限のある控え） | 反する根拠なし: `ComposeCache`・`BindSet`・`last_show`・`take_recycled` の名が 5 ファイルに 0 行。着せ替えの道の生き残りは `areka_seriko::bind::apply_named_bind` の 40 B 1 個（stacks 38）と `areka_emo_compose::pattern` の 584 B・112 B（stacks 51・50）で、どれも `high-water`・周期 35 だけ（`present=1`）。48 B の areka の側のまとめは 0 | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑶ bevy の entity の番号の表（上流 6,144 B） | 上流と同じ（`Entities::set_location` → `ensure_index_index_is_valid::expand`） | この読みでは生き残り 0・段の塊 0 | world の寿命 | 上流と同じ（手元の空き 128 個の仕組みで番号を使い回す） | 手元の空きが 128 個たまるたび | トークの行の節の spawn・despawn | リークでない（上限のある表） | 反する根拠なし: `ensure_index_index_is_valid` の名が 5 ファイルに 0 行、6,144 B の areka の側のまとめも 0（窓の中で表は伸びていない） | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑷ `areka_emo_compose::plan_mix::push_items` の計画の `Vec`（上流 +704 B を 1 回） | 上流と同じ（`plan_mix.rs`） | この読みでは生き残り 0・段の塊 0 | 持ち主の寿命 | 伸びた容量を使い回す | — | — | リークでない（上限のある控え） | 反する根拠なし: `plan_mix`・`push_items` の名が 5 ファイルに 0 行。704 B のまとめは `render_surface` の areka の `high-water`（周期 35 だけ・stacks 250）1 つで別の持ち主 | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑸ 行の TextLayout の控え `LineLayoutStore`（上流 48 B×2） | 上流と同じ（`ViewboxExecutor::line_layout_for`） | 台詞の切れ目まで。この読みの生き残りは最後の周期の物だけ | `request_clear` の `line_store.clear()` | 同じ行の鍵で使い回す | 台詞の切れ目 | 起きる | リークでない（台詞の寿命） | 反する根拠なし: `line_layout_for` の生き残り 6 個（920・468・42・33・21・15 B）と、その下の `create_line_layout` の 384・36・32・20 B は、どれも `high-water`・周期 35 だけ。経路の量は 35 回の控えで 1.0〜2.1 KB（`line_layout_for`）・1.8〜3.2 KB（`create_line_layout`）の間を行き来して伸びない。段の塊（`heap-map-steps.txt` の 274 行）に `free_ms=LIVE` は 0 | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑹ 先渡しの区間の全文の控え（上流 136 B。`TalkLookahead::rehearse` → `keep`） | 上流と同じ（`lookahead.rs`） | 次のトークの先渡しまで。この読みの生き残りは最後の周期の物だけ | 上流と同じ（`install` が取り出して今の区間だけ持ち越す） | 場所ごとに今のトークの区間だけ | トークの先渡しのたび | 起きる | リークでない（トークの寿命の控え） | 反する根拠なし: `TalkLookahead::keep` の生き残りは 6,704 B 1 個（周期 35・stacks 998）で、経路の量は 35 回の控えで 6,704 B のまま。`lookahead::advance_state`・`state::clone` のまとめも `high-water`・周期 35 だけで、経路の量は 1.8〜4.2 KB・1.5〜3.1 KB の間を行き来して伸びない。136 B の areka の側のまとめは 0 | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑺ emo2 の SHIORI の檻の 2 本目のトークに残る 48 B | 未特定（上流と同じ。檻の中だけで見えた量） | — | — | — | — | — | リークでない（1 回限りの伸び） | 反する根拠なし: この読みに 48 B の areka・areka-called のまとめは 0（48 B のまとめは external-thread の `once` 2 つだけ）。上流の檻（`alloc_talk_shiori_tests.rs`）は変えていない | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑻ heap-final の D2D の下の 128 B（`render_surface` の下と、`sync_lines` の閉包 → `CreateBitmap` の下） | 上流と同じ | 次か次の次のトークまで | D2D・DComp・ドライバの中で後のトークの描画で解放 | 次か次の次のトークの塊に置き換わる | 後のトークの描画 | 起きる | リークでない（一時の高水位） | 反する根拠なし: 128 B の areka-called のまとめは 3 つで、`render_surface`（36 個・周期 34・35）・`CreateBitmap`（20 個・周期 35）・`draws_bitmap_glyphs`（1 個・周期 35）と最後の 2 周期だけ。`r113.txt` では `sync_lines` の下の `CreateBitmap` の 128 B 40 個のうち 35 個、`render_surface` の下の 4 個は全部が 0.9 秒の区間の中で解放 | 引き継ぎ |
| 上流から引き継ぐ持ち主 ⑼ そのほか（kanade から SHIORI への通り道 4,472 B・`Block<TalkCommand>` 6,208 B・`CuePlayer::register_sink`・行の絵の D2D の塊 1,536 B） | 上流と同じ | 上の「通り道の今の塊」「トークの一時の山」「描画の最後の 1〜2 トーク」の行と同じ | 同じ | 同じ | 同じ | 起きる | リークでない | 反する根拠なし: `round_trip` の生き残りは 4,472 B 1 個（`high-water`・周期 34）で経路の量は 4,472〜4,568 B、`Block<TalkCommand>` は 6,208 B のまま。`register_sink` は生き残り 0 で段の塊 382 行に `free_ms=LIVE` 0。`sync_lines` の閉包の 1,536 B は 6 個とも周期 35（stacks 161） | 引き継ぎ |
| 外のスレッドの塊（growing external-thread 8 まとめ、段 3 の 32,807 B・54,200 B、段 7 のドライバのスレッドの 256 B ほか、スレッド 14984 の `D3DCompiler_47.dll`・`Microsoft.ui.xaml.dll`・ntdll だけの塊、周期 5 のスレッド 31892 の `rpcrt4.dll`・`bcryptprimitives.dll` の塊、周期 28 のスレッド 14984 の Intel の制御の DLL（`ControlLib.dll`・`IntelControlLib.dll` の 128 B・968 B）の塊） | areka のフレームの無いスレッド（1316・14984・31892 ほか） | — | — | — | — | — | 項目 2（7.2）で判定する | 項目 2 | 項目 2 で扱う |

## 6. 直しと申し送り

### 直す相手の一覧（項目 1）

| 番 | 持ち主 | 直す場所（確保のきっかけ） | 残る物（heap-base・周期 0〜33） | 直しの案（FixPolicy の選び順） | 扱い |
|---|---|---|---|---|---|
| 1 | ドライバの中に残る 87 B の対と D2D の中に残る 224 B のうち、行の記録の下の物 | `crates/areka-emo-text/src/viewbox_draw_record.rs` の `sync_lines` の記録の閉包から呼ぶ `bake_tile`（`CreateBitmap(行の絵)`）と `viewbox_draw_fade.rs` の `bake_fade_tile`（`CreateBitmap(残りの絵)`・`CreateBitmap(字の絵)`）。同じ閉包の下で絵を作る候補として `viewbox_draw_glyphs.rs` の `to_art`（色つきの字形の続きの絵の `CreateBitmap`）と、`viewbox_draw_record.rs` の `dot_bitmap`（丸の印の絵の `CreateBitmap(丸の印の絵)`。`record_line_with` と `viewbox_draw_fade.rs` の `bake_split` から呼ぶ）もある（`sync_lines::closure$2` にインライン化されると経路の名に出ない。`r113.txt` と `heap-map-stacks.txt` に `to_art`・`bake_tile`・`bake_fade_tile`・`dot_bitmap` の名のフレームはどれも 0 行で（同じ grep で `sync_lines` は 768 行・169 行）、4 つのどれが 87 B の対の確保の時に動いていたかは経路から分けられない）。`bake_tile`・`bake_fade_tile`・`to_art` は行やフェードの区切りを記録し直すたびに新しい絵を作る。`dot_bitmap` だけは性質が違い、既に控え（`viewbox_draw.rs` の `dots`。k・中心の端数の位相・半径・色が鍵の `HashMap`）があって、台詞の切れ目（`request_clear`）と合成の色空間の切り替え（`set_compose_mode`）で空にした後、鍵ごとに最初の 1 回だけ絵を作る | 87 B 60 個（1 トーク 約 0.9 対）・224 B 16 個（約 0.5 個） | ⑴ 写す物を安くする: 当たらない（写しでなく GPU の絵の作り）。⑵ 作り直しを止めて使い回す: 捨てた行の絵・フェードの絵を寸ごとの上限つきの控えへ戻し、同じ寸の次の記録で取り出して `clear` してから焼く（wintf の合成の入れ物の `spare` と同じ形）。記録し直しの回数そのものを減らせる道があれば先に取る。見た目（字・字の現れ方・フェードの時刻）は変えない。檻は形 2（温めの後の同じトークで `CreateBitmap` を呼ぶ回数を数として固定） | 同じウェーブの `balloon-scroll-fade`（emo-text の行の絵を触る）と重なるので、この spec では直さず、持ち主・場所（`to_art`・`dot_bitmap` を含む 4 か所。`dot_bitmap` は既に台詞の寿命の控えがあることも添える）・案・檻の形を相手の brief へ申し送る（8.2）。相手の着地の後に直す。直しの効きは推定（87 B の対は `CreateBitmap` のたびには現れず、`r113.txt` で大きな塊 56 個に対して 3 対。224 B は D2D の中の控えの余地が残る）で、直しの後の `heap-final` で決める。減らなければ要件 6.7 の重点改修項目へ渡す |
| 2 | ドライバの中に残る 87 B の対と `igdgmm64.dll` の 32／56 B のうち、wintf の描画面の絵の作りの下の物 | `crates/wintf/src/ecs/graphics/systems/render.rs` の `render_surface` → `composite::create_bitmap`（`SurfaceComposite::new` を通らない道を含む）と、`composite.rs` の `SurfaceComposite::present`／`compose` | 87 B 17 個（周期 8・9・11・27・31・32 ほか）・32／56 B 6 個（周期 4・13） | 項目 3 の 479 B と同じ場所・同じきっかけ（描画面の絵の作り直し）。⑵ 作り直しを止めて控え（`spare`）を通す道へ寄せる。7.5 で 479 B の道（540 の `render_surface` → `create_bitmap` を含む）を特定した結果と合わせて 1 つの直しにする | この spec で直す（8.2）。7.5 の結果で直す道を決める。87 B と 32／56 B への効きは推定で、`heap-final` で決める（減らなければ要件 6.7 の重点改修項目へ） |

- 直さない物: 5 節の判定表でリークでないとした持ち主（ログの履歴の置き場・変換の伝播の作業の待ち行列・アトラスの葉の命令の列・最後の 1〜2 トークの描画の塊・トークの一時の山・通り道の今の塊・reactor のスレッドの COM の塊・上流から引き継ぐ持ち主 ⑴〜⑼）。外のスレッドの塊は項目 2（7.2）、479 B は項目 3（7.5）で決める。

## 7. 完了の判定

## 8. 重点改修項目

## 9. 決めの記録

- 2026-12-11 `TALK-RIG STACK` の行の廃止の前の確かめ: tools/・.claude/skills・crates の追跡されたファイル 4447 本を、PowerShell の `` `u{XXXX} `` の逃がしを解いた（逃がしを含むファイルは 8 本）うえで grep し、その文を字面で読む道具は 0 本（当たりは書き手の `talk-rig.ps1` の自分の見出しと出力の行だけ）。読み手が無いので廃して `TALK-RIG RESULT … mode=stack` へ寄せた。
- 2026-12-11 トークの読みのまとめと書き出しの読み方の決め: ⑴ `growing_live_of` は、増えを最後の 2 控えを除いた並びで数え（2 回以上）、「一度も減らない」は並び全体で確かめる（最後の 2 控えで減る並びも `growing-live` にしない）。⑵ `heap-map-talks.txt` の `pathlive` の行は、量が一度でも 1 KB を超えたまとめに加え、`growing-live` のまとめを 1 KB の下でも必ず書く（RESULT の `growing_live_groups`・`growing_areka_groups` の数とファイルの行を合わせるため。設計の Data Models の「1 KB を超えたまとめだけ」からの外れ）。`rule` の行に `pathlive_shown=over_min_bytes_or_growing_live` を書いて規則をファイルに示す。⑶ 書き出しの関数の形は設計から変えた: `render_survivors(hm, base, cycles, meta: TraceMeta, zero: ZeroCheck)`（頭の範囲の確かめと 0 の確かめの欄のため `alignment` の代わりに `meta` と `zero` を受ける）、`render_talks(groups, path_live, cycles, frees)`（`path_live` を足した）。RESULT の末尾の欄は `counts(groups, path_live, survivors, frees, cycles)` が欄の並びで返す（`read_sec` を除く）。
- 2026-12-11 `HEAP-MAP SCANNED` の行に `cpu_sec` を足す前の確かめ: tools/・.claude/skills・crates の追跡されたファイル 4449 本を、PowerShell の `` `u{XXXX} `` の逃がしを解いた（逃がしを含むファイルは 8 本）うえで `SCANNED|lines_per_sec` で grep し、その文を字面で読む道具は 0 本（当たりは書き手の `heap-map.py` の行と、無関係な Rust の定数 `SCANNED_VOCAB_TABLES` だけ。`HEAP-MAP` を読む道具も `RESULT` の行のほかに無い）。読み手が無いので行の末尾に `cpu_sec=` を足した。
- 2026-12-11 読みの出力先の決まり: 手で読み直すたびに、走りの `on\` の下へ新しいフォルダ `heap-map-<印>`（`<印>` は読みの道と回を表す短い名。例 `heap-map-sym1`・`heap-map-s1`・`heap-map-p1`）を作って `--out` に渡す。既に在るフォルダへは書かない（`heap-map.py` は `--out` が在れば終了コード 3 で断る）。走りの起こし役が走りの終わりに読む出力先は `heap-map` のまま。

- 2026-12-11 0 の確かめの目印の関数を `on_shiori_reply` に決めた（`heap_talks.py` の `SCRIPT_RECEIVE_FUNCTION`）。`heap-base` の 4 トーク（33・34・35・38）で、記録の後の最初の確保が +0.6〜+5.1 ms に現れる。`start_talk` は記録の前に確保して前の周期へ入るので外した。根拠の行は §3。設計の「最初の `heap-map-stacks.txt` で名前を決める」は、その書き出しがまだ無いので同じ記録の絞った書き出しで代えた。
- 2026-12-11 読みの速さの裁定（開発者）: ⑵ 1467 秒で読み 300 秒に届かないため、経路つきの記録を窓 2 分（`-DelayMinutes 4 -TraceMinutes 2`）・トークの間隔 6 秒に縮め、読みの目標を約 10 分に読み替えた。分かれ道 S・P は当てない。間隔は、1 回のトークが約 4.3 秒で、pasta はトークの最中に次のトークを起こさないので、トークの後に約 2 秒の待機が残る 6 秒にした（10 秒でもバルーンの時間切れの前に次のトークが始まっていたので、記録に映る道は変わらない）。`heap-base`（窓 5 分・間隔 10 秒）はそのまま読んで帰属に使い、`heap-final` から新しい形で取る。

- 2026-12-11 項目 1 の帰属の決め（推奨案で決めた）: ⑴ 87 B の対と 224 B は外の部品（GPU ドライバ・D2D）の中の確保で仕組みが確かめられないため、上流の 479 B と同じ扱いで「直す相手（作るきっかけを減らす）」とした。窓の 5.8 分のあいだ解放が見えず、生き残りがトークを重ねてほぼまっすぐ増えることを根拠にした。上流の「行の絵の D2D の塊（1,536・24／47 B）」は、この読みでも最後の 2 周期にしか居ないので引き継いだ。⑵ 行の記録の下の物（直す相手 1）は、brief のとおり同じウェーブの `balloon-scroll-fade` と重なるので直さず申し送る。wintf の下の物（直す相手 2）は項目 3 と同じ場所なので 7.5 の結果と合わせて 8.2 で直す。⑶ ログの履歴の置き場は 1 トーク 約 630 B ずつ伸びるが、1,000 件（約 630 KB）で最古から捨てる上限のある控えなのでリークでないとした（上限を下げる案は出さない）。⑷ 変換の伝播の作業の待ち行列はスレッドごとに 1 本の使い回しの `Vec` で、本数は作業のスレッドの数で上限なのでリークでないとした。⑸ 持ち主が同じまとめは判定表の 1 行に寄せ、行ごとにまとめ（印・種別・大きさ・stacks）を書いた。⑹ 走りの一覧の `heap-base` の窓の中のトークは、止めの頼みまでの 31 回に加え、止めの遅れでヒープの出来事が 366.5 秒まで続いたため読みが数えた 35 回を並べて書いた。
- 2026-12-11 87 B の解放の確かめは、ETL を全部読まず、トーク 41 の行の描きの 0.9 秒（112.9〜113.8 秒）だけを `xperf -range` で書き出して確かめた（約 2 分）。書き出しは `target\perf\task71\r113.txt`。
- 2026-12-11 項目 1 の書き直し（レビューの差し戻し）: ⑴ 87 B と 224 B の直しの効きは推定と明記し、`heap-final` で決める（減らなければ要件 6.7）。ドライバ・D2D の中の仕組みは観測した数だけで書いた。⑵ `r113.txt` で 51.5 ms で解放された 224 B は、stacks 1236 の d2d1 の経路でなく `draws_bitmap_glyphs` → DWrite の別の経路だったので、「同じ確保が解放された」の記述を取り下げた（d2d1 の経路の 224 B は 0.9 秒の区間に 0 個）。⑶ 上流でリークでないとした持ち主のうち、この読みに現れなかった物を判定表に「上流から引き継ぐ持ち主 ⑴〜⑼」として足した。確かめは `target\perf\task71\own.py`（名で経路とまとめを引く）と 5 ファイルの grep。
- 2026-12-11 項目 1 の直し 2 つ（レビューの差し戻し 2 回目）: ⑴ 外のスレッドの 128 B を「周期 5 に 1 個ずつ」と書いたのは誤りで、29 個とも周期 28・スレッド 14984・DLL ごとに 1 個に直した。周期 5 の外のスレッドの塊はスレッド 31892 の `rpcrt4.dll`・`bcryptprimitives.dll` とドライバのスレッド 1316 の 20 B・256 B で、Intel の制御の DLL（`ControlLib.dll`・`IntelControlLib.dll`）の塊は周期 28 の側（4 節と 5 節の外のスレッドの行）。⑵ 直す相手 1 の絵の作りの候補に `dot_bitmap`（丸の印の絵。既に台詞の寿命の控え `dots` がある）を足して 4 か所にし、申し送る場所の数も 4 にした。`r113.txt` と `heap-map-stacks.txt` に `dot_bitmap` の名のフレームは 0 行。

## 10. 開発者へのコマンド

- 2026-12-11 仲介役の入れ直し（管理者の権限・メインの作業コピーの install）:
  `Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1'`
  - 渡した時点の `install.txt` の最後の行は `code=0 uninstall=True detail=removed`（外れている）。
  - 2026-12-11 開発者が実施。AI の確かめ: `install.txt` の最後の行 `HEAP-TRACE-BROKER INSTALL RESULT code=0 uninstall=False detail=installed task=areka-heap-trace dir=C:\ProgramData\areka-heap-trace user=NAGI\maz-o`、`schtasks /query /tn areka-heap-trace` にタスク `areka-heap-trace` が在る。
