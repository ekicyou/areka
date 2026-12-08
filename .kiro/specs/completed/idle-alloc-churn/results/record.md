# idle-alloc-churn 調べの記録

## 走りの一覧

基準の実行体は `target\perf\idle-alloc-churn\base-exe\areka.exe`（sha256 `568ccf88d35729532112b3bc3f76eadbc121f72cbdfdeb96fc5725e20caf69c9`）。作った時の `git_head` は `bce252a05`（`base-exe\git_head.txt`）で、本番のコードは `main` の `8dfc7a88` と同じ（差は `tools/perf/heap-trace.ps1` と spec の文書だけ）。記号は同じ所の `areka.pdb` で解いた（PDB の GUID `4f52da5a-4bef-4afc-b3ca-6d31f512b6f7`・age 1 が実行体の CodeView の記録と一致することを確かめた）。

| 名前 | 種類 | 実行体の sha256 | `git_head`（`run-meta.txt`） | 未コミットのファイル | 窓 | 失った buffer／event | 機械全体の CPU の平均 | 結果 |
|---|---|---|---|---|---|---|---|---|
| heap-base-FAILED-1 | ヒープの記録 | `568ccf88…`（基準と同じ） | `bce252a05` | 17 | 13:36:37Z に起こした（既定の窓） | 読んでいない | 記録なし | **使わない**。13:54:58Z に CPU の採りが 4 回続けて失敗し（機械の負荷）、`invoke-perf-run.ps1` が終了コード 4 で止めた（`FAILED.txt`）。`HEAP-TRACE RESULT code=1`。取り残された記録は仲介役の停止（`id=stop-leak-77191079`）で止めて併合し、フォルダごと `heap-base-FAILED-1` へ移した |
| heap-base | ヒープの記録（基準） | `568ccf88…`（`target\release\areka.exe` から起こした。sha256 が写しと同じ） | `75e6d5032`（走りを起こした時の作業木の HEAD。実行体は `bce252a05` で作った物） | 19 | 既定（定常の始まりから 10 分後・20 分）。trace on 14:25:27.694Z。ETL は 14:24:41.747Z〜14:51:10.729Z（ETL の頭の StartTime・EndTime） | 0／0 | 89.58 %（`machine_cpu_mean_pct`） | **使う**（下の注記） |
| hour-base-FAILED | 1 時間の走り | `568ccf88…`（写しから起こした） | `e07e9f383` | 42 | 15:46:36.8Z に起こした | — | 記録なし | **使わない**。16:42:58Z（起こしてから 56 分）に CPU の採りが 4 回続けて失敗し、終了コード 4（`FAILED.txt`） |
| hour-base | 1 時間の走り（基準） | `568ccf88…`（写しから `-BinDir` で起こした・`run-meta.txt` の `exe_sha256` で確かめた） | `6994d5a88` | 23 | 18:50:00.449Z に起こした・3601 s | — | 62.23 %（`machine_cpu_mean_pct`） | **使う**。CPU の採り 239 点・欠けなし。その前に 2 回、機械の負荷で CPU の採りが 4 回続けて失敗した（`hour-base-FAILED-184833962` ほか）ので走り直した |

heap-base の注記:

- `heap-trace.ps1` は停止の待ち（1800 秒）が切れて `HEAP-TRACE RESULT code=1` を書いた。仲介役の結果（`%LOCALAPPDATA%\areka-heap-trace\result.txt`）は `id=519d871e-bacc-49f1-8777-378f720bfc9a action=stop code=0 detail=Merged Etl: …\idle-alloc-churn\heap-base\heap.etl` で、記録は併合まで済んでいる。heap-map の読みも `lost_buffers=0 lost_events=0 missing=none` で欠けは無い。待ちは `a829b43c2` で開始 600 秒・停止 3600 秒に直した。
- 記録の止まりは既定の窓の終わり（trace on + 20 分 = 14:45:27.7Z）より 5 分 43 秒遅れた。そのため ETL には、窓の後の待機（14:45:27.7Z〜14:48:43.09Z）と、smoke の自動終了による areka の終わり（`run.log` の `[quit_app]` 14:48:43.090Z）が入っている。
- 道具の時刻（`start_ms`・区切りの `T=`）は ETL の頭（14:24:41.747Z）からの時間。段 19 の始め 1441.352 s ＝ 14:48:43.099Z が `run.log` の終わりの指示と合うので、時刻の基準はこれで確かめた。trace on は 45.9 s、既定の窓の終わりは 1245.9 s、areka の終わりは 1441.35 s。
- 道具の留め具（`LIVE`）は「ETL の終わりに生きている塊」で、ETL の終わりは areka の終わりより後。終わりの片付けで解放された塊は留め具に入らず、終わりの直前に確保された塊は留め具に入る（段 5・6・9・15・18 の留め具の一部か全部がこれ。段ごとの説明で分けた）。
- `results/heap-base/` に `run-meta.txt` の写し・`heap-trace.txt`・道具の小さな書き出し（`heap-map-summary.txt`・`heap-map-extents.txt`・`heap-map-pins.txt`）を置いた。`heap-map-steps.txt`（51 MB）と ETL（6.9 GB）は `target\perf\idle-alloc-churn\` の下だけ。

### 1 時間の走り（参考）

| 走り | `mem` の行（`idle-breakdown`） | `mem verdict` | `judge.txt` の主指標 `steady_idle_cpu_mean_pct` | 機械全体の CPU の平均 |
|---|---|---|---|---|
| hour-base | 私有の床の傾き 前半 0.3688・後半 0.0300 MB/分（1 分目 241.27 MB → 59 分目 254.31 MB）・トークごと 11.4 KB（後半 81 件）・WS−私有 31.69→32.88 MB | `rising`（後半の傾き 0.0300 ＞ 上限 0.010 MB/分・末尾の平均と中ほどの平均の差 1.754 ＞ 0.300 MB） | 6.58 | 62.23 % |

机なしで並走させた走りなので、CPU の数は参考で、直しの採否に使わない。

### heap-map の較正（heap-4 の 11 点）

`idle-memory-growth` の `heap-4` の ETL（`target\perf\idle-memory-growth\heap-4\heap.etl`）を `heap-map.py` で全部読み、xperf の `-a heap -totals` が出した `heap-extents.txt` の Extents 11 点を 1 KB 単位で再現した。式は **Extents = Σ `HeapExtend.CommittedSize` − Σ `HeapContract.DeCommitSize`**（`HeapCommit`・`HeapDecommit` は足さない。`HeapCommit` は `HeapExtend` と同じ大きさの対で出るので、足すと 2 倍になる）。生きている KB も xperf の Out KB と一致した。

| T（分） | 2 | 4 | 6 | 8 | 10 | 12 | 14 | 16 | 18 | 20 | 21 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| xperf の Extents KB | 92 | 524 | 620 | 800 | 800 | 908 | 908 | 908 | 916 | 1264 | 1276 |
| heap-map の `extents_kb` | 92.0 | 524.0 | 620.0 | 800.0 | 800.0 | 908.0 | 908.0 | 908.0 | 916.0 | 1264.0 | 1276.0 |
| xperf の Out KB | 509.6 | 1030.6 | 1190.1 | 1087.8 | 1100.5 | 1233.8 | 1160.7 | 1168.0 | 1273.5 | 1322.9 | 1405.0 |
| heap-map の `live_kb` | 509.6 | 1030.6 | 1190.1 | 1087.8 | 1100.5 | 1233.8 | 1160.7 | 1168.0 | 1273.5 | 1322.9 | 1405.0 |

- 読みの出力は 2.2 の確かめで書いた `target\heap-map-probe\out-etl-full\`（`HEAP-MAP RESULT code=0 steps=15 … lost_buffers=0 lost_events=0 missing=none`）。要約と Extents の 2 つと xperf の `heap-extents.txt` の写し（`heap-extents-xperf.txt`）を `results/heap-4-calib/` に置いた。
- `heap-4` には `HeapContract` が 1 件も無いので、式の引きの側は `heap-4` では確かめられていない。heap-base では待機の間の `HeapContract` は 0（T=2〜24 の Extents が段の足しの累計と 1 KB まで一致: 164・216・320・320・400・416・416・416・636・768・768・964）で、152 件は areka の終わりの後（区切り T=25 の −51,084 KB）にだけ入る。

## 段ごとの説明

`heap-base` の読み: `HEAP-MAP RESULT code=0 steps=19 areka_steps=13 external_steps=2 unpinned_steps=9 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none`（`results/heap-base/heap-map-summary.txt`）。`heap-4` の数は基準に使っていない。

読みの前提:

- **記号**: 経路の名前は大半が `areka.exe!sqlite3_threadsafe`・`areka.exe!__Data__` になった。PDB は実行体と一致するが、`[profile.release]` に `debug` が無いので PDB に公開の記号しか無く、LTO で内側に閉じた Rust の関数は手前の公開の記号の名で出る、と読む。したがって **areka.exe の中の関数の名は記号からは決まらない**。種別（areka／areka-called／external-thread）は経路の像（DLL）の並びで決まるので、記号が無くても正しい。
- **areka-called の DLL**: 道具の書き出しには areka-called の塊を確保した DLL の名が残らない。同じ大きさの確保の経路を、同じ機械・同じドライバで取った `heap-4` の dumper の断片（`target\heap-map-probe\dump-115-125.txt`・実行体は違う）で引いた。heap-base の経路そのものではないので、ここは見立て。

  | 大きさ | `heap-4` の断片での経路（内側から・UI スレッド） |
  |---|---|
  | 34,640・16,596・5,712・2,592 B | `DWrite.dll` ← `d2d1.dll` ← `areka.exe` ← `user32.dll`（窓の手続き） |
  | 1,711・143・255・87・128 B | `igd10umt64xe.dll`（Intel のドライバ） ← `d3d11.dll` ← `d2d1.dll`（一部は `dcomp.dll`） ← `areka.exe` |
  | 54,200 B | `ntdll.dll` だけ（areka のフレームなし） |

- **スレッド**: 39560 は areka-called の DWrite・D2D の確保が集まるので UI スレッドと読む（段の範囲に置かれた塊の 85 %）。38816 は `igd10umt64xe.dll` だけが確保するドライバの自分のスレッド。13420・38024・4164 は areka の Rust の確保のあるスレッド（名前は記録に無い）。
- **時刻**: 段はトーク（`OnSecondChange` の `steady_talk` の再生起動）の始めから 0.1〜4.4 s の内に起きる（段 8 だけは前のトークの表示の終わりから 13.5 s 後）。範囲は `0x2899ae50000` から `0x2899af35000` まで番地の順に続いて足される（1 つの区画の確定の先頭が上へ動く）。段 4・8 と段 5 の 4 KB だけが下の別の区画。

| 段 | 時刻（s）／トーク | 範囲（番地・KB） | 足しの時点の確保 | 留め具（経路・大きさ・寿命） | 帰し方（道具） | 待機の間の実の形 |
|---|---|---|---|---|---|---|
| 1 | 50.9〜54.2／talk 35 の +0.5 | `0x2899ae50000` 16・`…54000` 36・`…5d000` 36・`…66000` 20（108） | UI の areka-called 34,640・16,596 B（54.155 s に確保・1 ms で解放）と、UI の areka 21,008 B（54.151 s に確保・終わりまで） | 93。長く生きた物: external-thread（38816・`igd10umt64xe`）20 B×55（558〜559 s に確保・終わりまで）・2,511 B×1、areka（UI）21,008 B×2（54.2 s・169.2 s に確保・終わりまで）・24 B×11、スレッド 38024 の areka 12／20 B×4、areka-called（UI）32／143 B×4。ほかの 16 は終わりの前 60 s の内の確保 | pins → areka | 山で足し、後から長命の小さな塊が散って入った |
| 2 | 81.7／talk 36 の +0.5 | `0x2899ae6b000` 36・`…74000` 20（56） | UI の areka-called 16,596・9,568 B（1〜2 ms） | 94。長く生きた物: external-thread（38816）20 B×29、areka-called（UI・D2D → ドライバ）87 B×22（265〜266 s に確保）・143 B×5 ほか、areka（UI）24 B×18、スレッド 38024 の areka 104 B×6。どれも段の後（265 s 以降）の確保 | pins → areka | 同上 |
| 3 | 169.6／talk 40 の +0.4 | `0x2899ae79000` 16 | 同じ山の 34,640・16,596 B は前の段の範囲（`0x2899ae6a0d0`・`0x2899ae72830`）の穴に入り、足りない分で足した | 0（置かれた 29 塊は全部 UI の areka-called の DWrite の大きさで、1 s の内に解放） | peak → areka・`unpinned` | 一時の高水位 |
| 4 | 189.1／talk 41 の +2.0 | `0x2898f0aa000` 36（下の別の区画） | 窓の中で範囲に置かれた `HeapAlloc` の塊が 0 | 0 | none・`unpinned` | 経路が記録から分からない（`HeapAlloc` に出ない使い） |
| 5 | 261.5〜265.2／talk 44 の +0.3 | `0x2898acc2000` 4（下の区画・塊なし）・`0x2899ae7d000` 16 | UI の areka-called 5,600・2,592 B | 2: スレッド 38024 の areka 242 B（1043.2 s に確保）、UI の areka-called 240 B（1441.35 s＝終わりの片付け） | pins → areka | 足しの時点は一時の高水位。留め具は段の 13 分後と終わりに入った物 |
| 6 | 323.4／talk 47 の +0.3 | `0x2899ae81000` 12・`0x2899ae84000` 16 | UI の areka-called 13,624・5,600 B | 28: 長く生きた物は areka-called 143 B×1（1376.7 s）だけ。残り 27 は終わりの 8 s 前（1433.1 s）の areka-called 128〜143 B | pins → areka | 一時の高水位 |
| 7 | 351.3／talk 48 の +0.2 | `0x2899ae88000` 36・`…91000` 12・`…94000` 8（56） | UI の areka-called 16,596・10,424・10,400 B | 86。長く生きた物 62 は全部 external-thread（38816）: 20 B×61（1043〜1169 s）・13,335 B×1（497.6 s）。ほかの 24（areka-called 143 B ほか）は終わりの前 60 s の内の確保 | pins → areka | 長命の留め具はドライバのスレッドの塊だけ。areka に帰したのは終わり近くの areka-called のため |
| 8 | 496.2／前のトークの表示の終わりの +13.5 | `0x2898acc3000` 8（下の区画） | 範囲に置かれた塊が 0 | 0 | none・`unpinned` | 段 4 と同じ |
| 9 | 506.3〜507.6／talk 54 の +0.2 | `0x2899ae96000` 20・`…9b000` 36 | UI の areka-called 16,596・5,712 B | 2: UI の areka 2,352 B（1429.2 s）、ntdll だけの 54,200 B（1441.35 s＝終わり） | pins → areka | 待機の間は留め具 0＝一時の高水位 |
| 10 | 556.3／talk 56 の +0.1 | `0x2899aea4000` 16 | 同じ山の 34,640・16,596・15,096 B（556.30 s）は前の範囲に入り、足りない分で足した | 0（置かれた 9 塊は UI の areka-called 34,640 B×7 ほかで、1 s の内に解放） | peak → areka・`unpinned` | 一時の高水位 |
| 11 | 638.1／talk 60 の +0.9 | `0x2899aea8000` 16（区画の先頭の並びの中） | 範囲に置かれた塊が 0 | 0 | none・`unpinned` | 段 4 と同じ |
| 12 | 986.7／talk 74 の +2.6 | `0x2899aeac000` 36 | UI の areka-called 16,596 B | 15: external-thread（38816）256 B×15（1005.6〜1214.9 s に確保・終わりまで） | pins → external | 足したのは areka-called の山。留め具は段の後に入ったドライバのスレッドの塊 |
| 13 | 1005.3／talk 75 の +4.1 | `0x2899aeb5000` 132 | 足しの直前は範囲の外の小さな確保だけで、足しを起こした塊は記録の上で特定できない | 105。長く生きた物: external-thread（38816）256 B×76（1005.6〜1376.7 s）、areka-called（UI）255 B×2。ほかの 27 は終わりの前 60 s の内の確保 | pins → areka | 長命の留め具の大半はドライバのスレッドの塊 |
| 14 | 1022.5／talk 76 の +1.3 | `0x2899aed6000` 36・`0x2899aedf000` 16 | UI の areka-called 16,596・14,016・12,664・11,200 B | 0（置かれた 6 塊は全部この山で、1 s の内に解放） | peak → areka・`unpinned` | 一時の高水位 |
| 15 | 1163.2／talk 82 の +0.0 | `0x2899aee3000` 132 | 直前にスレッド 4164（areka の Rust の確保のあるスレッド）で ntdll だけの 54,200 B（1163.177 s・7.4 s で解放） | 1: UI の areka 6,352 B（1429.2 s） | pins → areka | 待機の間は留め具 0＝一時の高水位 |
| 16 | 1334.7／talk 89 の +0.5（窓の後の待機） | `0x2899af04000` 16 | UI の areka-called 5,600 B ほか | 0（置かれた 7 塊は 1 s の内に解放） | peak → areka・`unpinned` | 一時の高水位 |
| 17 | 1360.6／talk 90 の +4.4（窓の後の待機） | `0x2899af08000` 20・`…0d000` 12・`…10000` 16 | UI の areka-called 14,136・11,200 B | 0（置かれた 38 塊は 1 s の内に解放） | peak → areka・`unpinned` | 一時の高水位 |
| 18 | 1430.7／talk 93 の +1.5（窓の後の待機） | `0x2899af14000` 132 | UI の areka-called 14,200・10,400・9,792 B | 1: ntdll だけの 54,200 B（1441.35 s＝終わり） | pins → external | 待機の間は留め具 0＝一時の高水位 |
| 19 | 1441.4〜1442.0／areka の終わり | 下の区画を中心に 43 範囲（2,544） | — | 0 | none・`unpinned` | 終わりの片付け。待機の段ではないので調べの外 |

`unpinned` の 9 段（3・4・8・10・11・14・16・17・19）に留め具が無いわけ:

- 段 3・10・14・16・17: 範囲に置かれた塊は全部、足しの時点の山（UI の areka-called の DWrite の大きさ 5〜35 KB）か同じ形の後の山で、どれも 1 s の内に解放された。窓の終わりには範囲は空で、段は**一時の高水位**。空でも返されないのは、待機の間の `HeapContract` が 0 だから（走りの一覧の較正の節）。
- 段 4・8・11: 窓の中で範囲に `HeapAlloc` の塊が 1 つも置かれていない（`attributed=none`）。確定はしたが記録に出る確保で使われていない。経路は記録から分からない。段 4・8 は区画の先頭の並びの外（下の区画）。
- 段 19: areka の終わりの片付け。窓の外の出来事で、待機の段ではない。

留め具はあるが待機の間は実質 0 の段: 5・6・9・15・18（留め具が終わりの前 60 s の内か終わりの瞬間の確保だけ、または段の何分も後に入った 1 つ）。段の時点の形は一時の高水位と同じ。

## 手がかりの当たり外れ

- **手がかり 2（大きさの違う確保が高水位を押し上げる）: 当たり。** 段 19・塊の無い段 4・8・11・足しを起こした塊が特定できない段 13・直前の確保が ntdll の 54,200 B だった段 15 を除く 13 段すべてで、足しの時点に UI スレッドの areka-called の 5〜35 KB の塊（34,640・16,596・14,136・13,624・5,600 B ほか）がまとめて確保され、1〜2 ms で解放されている。窓の中の塊は 16〜256 B が大半（例: 段 2 の範囲の 153,458 塊の上位は 32・16・96・64 B）なので、2〜3 桁大きい。段 3・10 では同じ山の塊が前の段の範囲の穴に入り、入り切らない分で範囲を足した（段 3: 34,640 B を `0x2899ae6a0d0`、16,596 B を `0x2899ae72830` に置いた直後に 16 KB を足した）。山はトークの始めに来る。待機の間は `HeapContract` が 0 なので、山が前の高水位を超えるたびに Extents が上がり、戻らない（T=2〜24 の Extents は段の足しの累計そのもの）。
- **手がかり 1（短命の確保の嵐の中の長命の塊が範囲を留めて返せなくする）: 返せなくする形としては外れ。** 留め具の無い範囲（段 3・10・14・16・17）も、窓の終わりまで空のまま返されていない。返らないのは留め具のためではなく、待機の間に返し（`HeapContract`）が 1 件も起きないため。
  - ただし長命の小さな塊が前の範囲の中に散って入ること自体は番地で見える: 段 1 の範囲 `0x2899ae5d000` にドライバのスレッドの 20 B×55（`0x2899ae62c30`〜`0x2899ae631f0`・558〜559 s）、段 2 の範囲 `0x2899ae6b000` に UI の areka-called 87 B×22（`0x2899ae6d0f0`〜`0x2899ae6d750`・265〜266 s）、段 13 の範囲にドライバのスレッドの 256 B×76。どれも段より後の確保で、範囲を足した原因ではない。穴を割って次の山が前の範囲に入り切らない向きに働くと読めるが、段ごとの穴の大きさは道具が出さないので、これが次の段を起こしたことまでは番地で示せない。
- **形のまとめ**: 「トークの始めの文字の描画（D2D → DWrite）で数十 KB の一時の塊がまとめて生き、その山が今までの高水位を超えるたびに区画の確定の先頭が上がり、待機の間は返されない」。長命の小さな塊（ドライバのスレッドの 20／256 B・D2D → ドライバの 87／143／255 B・areka の 24 B ほか）は、その後で前の範囲に散って入る。

## 経路の 3 種の分け

| 種別 | 段を起こす塊（足しの時点の山） | 留め具（長く生きた塊） |
|---|---|---|
| areka（areka の Rust の確保） | 段 1 の UI の 21,008 B（山と同じ時刻に確保） | UI の 21,008 B×2（54.2 s・169.2 s に確保・終わりまで）・24 B×29、スレッド 38024 の 12〜242 B。関数の名は記号が無く決まらない |
| areka-called（areka が呼ぶ外の部品の中の確保） | UI スレッドの `DWrite.dll` ← `d2d1.dll` ← areka の 5〜35 KB（1〜2 ms）＝段 1〜3・5〜7・9・10・12・14・16〜18 の山 | UI スレッドの `igd10umt64xe.dll` ← `d3d11.dll` ← `d2d1.dll`／`dcomp.dll` ← areka の 87・143・255 B（分〜十数分） |
| external-thread（外の部品の自分のスレッドの確保） | 段 15 の直前の ntdll だけの 54,200 B（スレッド 4164。このスレッドには areka の Rust の確保もあるので、areka が起こしたスレッドの始めの ntdll の確保と見る） | ドライバの自分のスレッド 38816 の `igd10umt64xe.dll` 20・256・2,511・13,335 B（終わりまで）、終わりの瞬間の ntdll だけの 54,200 B |
| unknown（スタックなし） | 0（`no_stack_steps=0`） | 0 |

- **外だけの段は無い**。道具が external に帰した段 12・18 も、範囲を足したのは UI スレッドの areka-called の山で、留め具だけが外の部品のスレッドの塊（段 12）か終わりの瞬間の塊（段 18）だった。要件 3.4 の「外の部品の自分のスレッドだけに原因がある」には当たらないので、閉じ方を開発者に委ねる報告は要らない。

段を生む経路と、すでに直したタスク（基準は直しの前の実行体なので、直しが効いたかは直しの後の記録で見る）:

| 経路 | 当たる直し | 見立て |
|---|---|---|
| UI スレッドの `DWrite` ← `d2d1` ← areka の 5〜35 KB の山（全部の段の足し） | どれにも当たらない（13 の的） | 文字が進むフレームで D2D が DWrite に字を描かせる中の確保。8.1（字の並び・行の鍵の共有）と 8.2（変わらないフレームを早く抜ける）は Rust の側の写しと、変わらないフレームの描き直しを止めるもので、字を描くフレームのこの確保は残る |
| UI スレッドの `igd10umt64xe` ← `d3d11` ← `d2d1`／`dcomp` ← areka の 87・143・255 B（留め具） | どれにも当たらない（13 の的） | D2D の描画・提示の中でドライバが確保して長く持つ塊。7（UI 側の提示）・9.1（描画の木の門）は描き直しの回数を減らすが、この塊の寿命は変えない。13 の候補「D2D の効果の控え」に近い |
| UI スレッドの areka の 21,008 B（トークの始めに確保・終わりまで）・24 B | 決められない | 記号が無く関数が分からない。トークの始めに確保されて残るので、11.1（トークの物をトークの持ち主に集めて終わりに返す）の的の候補 |
| スレッド 38024 の areka の 12〜242 B | 決められない | 同上 |
| ドライバのスレッド 38816 の 20・256 B、スレッドの始めの ntdll の 54,200 B | 当たらない（areka のコードの外） | 外の部品のスレッドの確保。areka の直しの的ではない |
| 6.1・6.2・6.3（seriko）・9.2（入力の段と当たり判定）・10.1（バルーンの見え方）の経路 | — | 段の足しにも長命の留め具にも、これらの経路と分かる塊は出ていない（ただし UI の areka の短命の塊の中身は記号が無く名で分けられない） |

## 直す経路の固定の一覧

直す前のコードで、下の表のテストがすべて緑であることを確かめた（走らせたコマンドは表の下）。足したのはバルーンの見え方の相の 2 本だけで、ほかの経路は今あるテストが今の振る舞いを固定している。

| 経路 | 守るテスト（ファイル::名前） | 足したか |
|---|---|---|
| seriko の刻み（`looper.rs`・`state.rs`・`looper_calls.rs`・`looper_trigger.rs`・`trigger.rs`・`actor.rs`）— コマの時刻と順・乱数の呼び出しの数 | `areka-seriko/src/looper_parts_emo2_tests.rs::emo2_normal_ticks_match_head_shows_and_rng_calls`・`::emo2_part_lottery_after_stalled_ticks_is_one_extra_draw_and_at_most_80ms`／`looper_order_tests.rs::lottery_consumes_in_animation_id_order` ほか 5 本／`looper_lottery_end_tests.rs`（抽選の境 3 本）／`looper_blink_tests.rs`（まばたき 2 本）／`looper_balloon_tests.rs`（バルーンの時計 6 本）／`looper_calls_tests.rs`・`looper_trigger_tests.rs`・`trigger_tests.rs`（呼び出し・runonce・periodic）／`state_stage_tests.rs::without_notes_stage_slots_match_shown_slots`・`::shown_slots_go_scope_ascending_then_shell_then_balloon` ほか（舞台の答え）／`looper_stage_tests.rs::shell_table_replacement_rebuilds_at_the_request_time`（apply）／`actor_tick_tests.rs::tick_with_no_shown_slot_is_complete_no_op`・`::tick_commands_and_order_same_with_cost_mark_on_and_off`／`tests/loop_integration.rs::unchanged_tick_emits_nothing_full_path` ほか（inbox を cue と刻みが FIFO で共有し `close()`→`join()` で終える）／`SerikoSink` の送り口の型の替え（`close()` は std の誤りの型のまま）: `src/actor_dispatch_tests.rs::emit_forwards_cue_to_inbox`・`::close_stops_normally`・`::disconnect_stops_normally`・`::emit_after_actor_stopped_logs_no_panic` | 足していない（既存で足りる） |
| コマの状態と着せ替え（`areka-emo-compose` の `pattern.rs`・`bind.rs`） | `areka-emo-compose/src/pattern_cell_tests.rs::eq_is_insertion_order_stable_over_all_cells`・`::film_cell_enters_equality` ほか／`pattern_parts_tests.rs`／`plan_bind_tests.rs`・`bind.rs` の内のテスト（`from_ids_sorts_and_dedups`・`contains_reports_membership`・`default_is_empty`）／`bind_steps_tests.rs` | 足していない |
| コマの提示（`areka-emo-present` の `presenter/show.rs`・`refresh.rs`・`replace.rs`・`snapshot.rs`・`hub.rs`）— 描画の読み戻し・計画の使い回し | `areka-emo-present/src/screen_offscreen_gpu_tests.rs::frame_changes_update_the_nodes_in_place_and_match_a_fresh_full_container_on_real_gpu`・`::container_equals_last_shown_export_at_k1_on_real_gpu`・`::container_equals_scaled_native_answer_without_seams_at_k125_on_real_gpu`（実 GPU の読み戻し）／`presenter_budget_steady_state_tests.rs::a_steady_scaled_run_reuses_every_plan_and_allocates_nothing`・`::a_steady_identity_run_rotates_through_exactly_four_plans_and_allocates_nothing`／`presenter/snapshot_tests.rs`（6 本）／`presenter/timing_tests.rs`／`presenter/transition_record_tests.rs`／`presenter_replace_tests.rs`／`presenter_refresh_and_log_tests.rs`／`presenter_display_tests.rs`／`offscreen_emo2_tests.rs` | 足していない |
| コマの提示の当たり判定・クリック透過（presenter の側） | `areka-emo-present/src/presenter_keycolor_clickthrough_tests.rs::keyed_out_pixels_let_clicks_through_and_the_rest_stay_inside`／`presenter_hit_region_tests.rs`（6 本）／`presenter_surface_alpha_hit_tests.rs`（3 本）／`presenter_hit_shape_tests.rs`・`presenter_nesting_hit_tests.rs` | 足していない |
| 文字の毎フレームの提示（`areka-emo-text` の `actor_present.rs`・`actor_scroll.rs`・`viewbox_draw_render.rs`・`viewbox_draw_nodes.rs`・`viewbox_draw_decoration.rs`） | `areka-emo-text/src/viewbox_draw_sync_tests.rs::unchanged_frame_writes_no_component_and_logs_no_region_damage`・`::appended_glyph_records_only_the_last_line`・`::scroll_only_frame_records_no_line_and_moves_the_scroll_node`／`viewbox_draw_incremental_tests.rs::forward_and_backward_frames_match_a_fresh_draw`／`actor_underline_present_tests.rs::the_same_script_paints_the_same_pixels_twice`・`::revealing_the_bottom_row_frame_by_frame_paints_the_same_pixels_as_one_frame`／`actor_scroll_present_tests.rs::scrolling_back_matches_a_full_redraw_of_the_same_window`／`actor_box_present_tests.rs`／`actor_region_collapse_present_tests.rs`／`viewbox_draw_frame_render_tests.rs`／`viewbox_draw_decoration_tests.rs`・`viewbox_draw_nodes_tests.rs`／`tests/draw_readback_test.rs`・`tests/glyph_placement_readback_test.rs`・`tests/decoration_readback_test.rs`（実 GPU の読み戻し） | 足していない |
| 文字の部品（`canvas.rs` の字の並び・`viewbox_diff.rs` の `LineKey`・`inline_marker.rs` の `line_text`・`draw_line_store.rs` の引き・`draw.rs` の `ResolvedFont`） | `areka-emo-text/src/viewbox_line_range_tests.rs::same_input_gives_the_same_key_and_each_input_changes_it`／`inline_marker_tests.rs::line_text_reads_only_the_marker_glyph_as_a_full_width_space`／`draw_line_store_tests.rs::the_same_text_and_the_same_style_id_list_is_reused`・`::the_same_text_with_a_different_style_id_list_is_rebuilt`・`::a_changed_text_with_the_same_style_id_list_is_rebuilt`／`canvas.rs` の内の `from_layout_generates_one_glyph_resident_per_line` ほか／`draw_format_metrics_tests.rs`・`viewbox_draw_glyphs_tests.rs` | 足していない |
| wintf の描画の木（`visual/systems.rs` の `update_draw_trees`・`promotion_round.rs`） | `wintf/src/ecs/graphics/visual/systems_tests.rs::unchanged_round_neither_rebuilds_nor_marks`・`::mix_mode_change_rebuilds_and_marks_dirty`・`::node_opacity_change_rebuilds_and_marks_dirty`・`::needs_rebuild_truth_table` ほか／`systems_promotion_tests.rs::frequent_node_promotes_leaves_parent_and_returns_when_quiet`・`::auto_owner_missing_from_every_scan_demotes` ほか（静かなフレームの降格）／`promotion_round_tests.rs`・`promotion_round_log_tests.rs`／`tests/graphics/draw_tree_systems_test.rs`／`tests/graphics/composite_systems_test.rs`（実 GPU の読み戻し 5 本） | 足していない |
| wintf の当たり判定（`layout/hit_test/mod.rs` の名前つきの当たり） | `wintf/src/ecs/layout/hit_test/tests.rs`（`test_hit_test_*`）／`tests_ex/entity_ex.rs::test_hit_test_entity_ex_named_regions_rect_hit`・`::test_hit_test_entity_ex_named_regions_no_region` ほか／`tests_ex/tree_ex.rs::test_hit_test_ex_returns_region_name`／`surface_alpha_tests.rs`・`hit_test_shared_mask_tests.rs` | 足していない |
| wintf のクリック透過の切り替え | `wintf/src/ecs/clickthrough/controller_tests.rs::maps_hit_some_to_opaque_when_last_was_transparent`・`::maps_hit_none_to_transparent_when_last_was_opaque`・`::diff_guard_*`・`::dragging_*`／`pointer/nchittest_cache.rs` の内のテスト | 足していない |
| wintf のポインタ（`pointer/buffers.rs`・`pointer/dispatch/mod.rs`） | `wintf/src/ecs/pointer/buffers.rs` の内の `test_transfer_buffers_to_world_updates_position`・`test_transfer_buffers_to_world_empties_all_three_buffers` ほか／`pointer/dispatch/tests.rs::test_build_bubble_path_hierarchy`・`::test_dispatch_tunnel_order_is_root_to_sender`・`::test_dispatch_stop_propagation` ほか | 足していない |
| wintf のツールチップ（`tooltip/system.rs`） | `wintf/src/ecs/tooltip/system_tests.rs`（`without_any_range_table_os_is_never_called`・`dpi_144_hits_the_same_logical_rect`・`where_the_hit_test_misses_is_not_entered` ほか）／`system_apply_tests.rs` | 足していない |
| wintf の窓の帯（`window/window_band.rs` の `Added<WindowHandle>` の問い） | `wintf/src/ecs/window/window_band_tests.rs::stay_on_top_window_that_got_hwnd_this_frame_enters_band_if_outside`（次の巡には書かないことまで固定）・`::stay_on_top_window_with_unreadable_band_mark_enters_band`・`::queued_ops_apply_in_pushed_order_and_queue_ends_empty` ほか | 足していない |
| wintf の筆の継ぎ（`graphics/systems/brushes.rs`） | `wintf/tests/graphics/brushes_system_test.rs`（12 本: `parent_and_child_created_in_same_run_inherit_in_depth_order`・`entity_without_marker_is_untouched` ほか） | 足していない |
| バルーンの見え方の相（`areka-runtime` の `balloon_visibility_phase.rs`）— scope の表と観測の作り直し | `areka-runtime/src/balloon_visibility_phase_tests.rs` の既存 13 本（`scope_without_present_target_is_skipped_and_logged_once`・`pointer_residency_is_observed_per_scope` ほか）／`balloon_visibility_phase_box_tests.rs`・`_seat_tests.rs`・`_reappear_tests.rs`・`_wake_tests.rs`／**足した** `balloon_visibility_phase_tests.rs::observations_follow_hover_drag_and_glyphs_across_frames_with_the_same_scopes`・`::a_scope_added_between_frames_is_observed_from_the_next_frame` | **足した（2 本）**。既存は 1 フレームの観測か判定の中核だけで、同じ scope の表のままフレームをまたいでポインタ滞在・ドラッグ・文字の数が変わる場合と、フレームの間に scope の表が変わる場合を固定するテストが無かった |
| `PresentCommand` の通り道（`areka-runtime` の `lib.rs` の通り道を `retained_channel` へ・`adapter.rs` と `frame/wiring.rs` の送り口と受け口の型）— 送った順・受け取り・起こし | 送った順: `areka-runtime/src/adapter_rebased_tests.rs::commands_before_rebased_stay_before_replace_targets`（`PresentBridge` へ 3 つ送り、受け口で同じ順に着く）・`film_playback_e2e_tests.rs::close_then_show_race_keeps_order_through_the_bridge`（seriko → 橋渡し → 1 本の受け口で順を保つ）・`frame/drain_resnap_tests.rs::consecutive_shows_to_one_target_collapse_to_the_last_and_keep_other_commands_in_order`・`::drain_takes_at_most_the_cap_and_leaves_the_rest_in_order_with_a_warning`／受け取り: `adapter.rs` の内の `send_valid_delivers_mapped_present_command_exactly_once`・`send_after_receiver_dropped_does_not_panic_and_logs_debug`・`send_non_numeric_scope_emits_warn_and_sends_nothing`／`frame/drain_resnap_tests.rs::drain_returns_while_the_sender_keeps_sending`・`::exactly_the_cap_is_applied_in_one_frame_and_the_next_frame_has_nothing`／`frame/scope_add_tests.rs::naming_makes_and_attaches_windows_on_the_tick_the_result_arrives_then_replays_held_in_order`・`::held_shows_to_one_target_fold_to_the_last_within_a_run`／`film_playback_e2e_tests.rs::shell_films_play_from_the_real_reader_to_the_composer`・`::balloon_films_play_from_the_real_reader_to_the_composer`／`adapter_stage_tests.rs`・`adapter_move_shift_tests.rs`／起こし: `frame/drain_resnap_tests.rs::hitting_the_cap_wakes_the_next_frame`・`frame_receiver_wake_tests.rs::a_text_message_taken_after_a_lifecycle_driven_frame_wakes_the_next_frame`・`::a_frame_that_cannot_borrow_the_layer_rearms_and_the_next_frame_applies_the_queue` ほか 3 本 | 足していない（送った順に着くことは `commands_before_rebased_stay_before_replace_targets` と `close_then_show_race_keeps_order_through_the_bridge` が固定している） |
| 窓の追従（`areka-placement` の `follow/sticky_follow.rs` の `sync_drag_writer`） | `areka-placement/src/follow_sticky_follow_tests.rs::sync_drag_writer_follows_groups_and_anchors`・`::sync_drag_writer_without_ledger_uses_anchor_only` | 足していない |
| 運び手（`areka-actor` の `spawn.rs`） | `areka-actor/src/spawn_hook_tests.rs::hook_runs_on_the_spawned_thread_and_only_the_first_install_wins`／`spawn_log_capture_tests.rs`（窓の引き継ぎ 8 本） | 足していない |

走らせたコマンド（直す前のコード・`--ignored` なし）: `cargo test -p areka-seriko`・`cargo test -p areka-emo-compose`・`cargo test -p areka-emo-present`・`cargo test -p areka-emo-text`・`cargo test -p wintf --lib ecs::`・`cargo test -p wintf --test graphics`・`cargo test -p areka-runtime --lib balloon_visibility`・`cargo test -p areka-placement --lib sticky_follow`・`cargo test -p areka-actor`・`cargo test -p areka-runtime --lib adapter::`・`cargo test -p areka-runtime --lib frame::receiver_wake_tests`・`cargo test -p areka-runtime --lib drain_resnap`・`cargo test -p areka-runtime --lib scope_add`・`cargo test -p areka-runtime --lib film_playback_e2e`・`cargo test -p areka-seriko --lib actor::dispatch_tests`。

## 直しの一覧

### 直す前に足した調べ（`heap-base` の steps と `heap-4` の断片から）

- **段の時点で、前の段の範囲は大半が空いている。** 段 N の始めの 1 s 前に、それまでの段の範囲（区画の先頭の並び）に生きている塊を steps の書き出しで数えた。例: 段 14（1022.5 s）は範囲 540 KB に対して生きている塊 141 KB、段 15 は 592 KB に対して 102 KB、段 18 は 788 KB に対して 226 KB。空きの合計は足りているのに足されている（ここまでが記録の事実）。生きている塊が範囲の中に散っていて、山の塊（35 KB・17 KB・10〜13 KB）が続きで入る穴が無いためと読む（見立て。塊の位置と穴の大きさは突き合わせていない）。
- **その時に範囲に生きている一番大きい塊は、トークのスレッドの 54,200 B。** 段 9・10・12・13・14・16・17・18 の時点で、前の範囲に ntdll だけの 54,200 B が 1 つ生きている（段 15 はこの塊の確保そのものが足しを起こした）。この塊はトークごとに 1 つ、トークの始め（`steady_talk` の再生起動と同じ時刻）に確保され、その 4〜7 s 後（2 本だけ 54 s・63 s 後）に解放される。スレッドの番号は毎回違う（43956・17924・42956・7220・16928・25356 ほか。steps の書き出しに出るのは段の範囲に置かれた 22 本で、うち 2 本は areka の終わりの時の確保）。
- **54,200 B の正体は、Intel のドライバの DLL のスレッドごとの領域。** `heap-4` の断片で、この塊の確保の経路は ntdll の 7 フレームだけ（スレッドの始めの初期化）。areka のプロセスに載っている DLL の TLS の雛形の大きさを PE の頭から読むと、`igd10umt64xe.dll` が 54,136 B で、ほかは 328 B 以下（areka.exe は 2,952 B）。Windows はスレッドを起こすたびに、載っている DLL の TLS の雛形の大きさの塊をプロセスのヒープから取り、スレッドの終わりに返す。areka がスレッドを 1 本起こすたびに 54,200 B の塊がそのスレッドの寿命だけ生きる。
- **トークごとにスレッドを起こしているのは `areka-sakura` の `spawn_talk`**（`sakura-talk-{talk_id}` の名前のスレッドをトークごとに 1 本起こして終わりに捨てる）。経路の 3 種の分けの表でこの塊を external-thread に入れたのは経路に areka のフレームが無いためで、起こしているのは areka。
- **山の正体**（参考・直しの的ではない）: UI スレッドの `DWrite` ← `d2d1` の 34,640・16,596 B と続く 10〜13 KB の塊は、`ID2D1DeviceContext::EndDraw` の中の確保（`heap-4` の断片の d2d1 のフレーム `+0x17f531` は、同じ版の d2d1.dll（PE の時刻印 `0xfffce671`・大きさ `0x677000` が断片と一致）の仮想関数表の 49 番＝`EndDraw` の先頭 `+0x17f450` の内）。areka の側は行の絵を焼く `record_line` → `bake_tile` の `EndDraw`。字を進めるフレームの大半（`heap-4` の 10 s の窓で 40 回ほど）ではこの確保は無く、3 回だけ出る。D2D の字の絵の控えにまだ無い字を初めて焼く時に、DWrite が字の絵を作る作業の領域を取って返すものと読む（同じ形の描きを別のプロセスで DWrite の確保を数えて試したが、34,640 B は再現できていないので、ここは見立て）。

### 事実と見立ての分け

- **事実（記録から読んだ物）**:
  - 段 15 は、54,200 B の確保そのものが範囲の足しを起こした。
  - 段 9・10・12・13・14・16・17・18 の時点で、前の範囲に 54,200 B の塊が 1 つ生きていた。記録にあるのは「その時に生きていた」まで。
  - 54,200 B の塊はトークごとに 1 つ確保され、確保の経路は ntdll のスレッドの始めの初期化だけで、`igd10umt64xe.dll` の TLS の雛形の大きさ（54,136 B）と合う。トークごとにスレッドを起こしているのは `spawn_talk`。
- **見立て（まだ確かめていない）**: 段 9・10・12・13・14・16・17・18 で、生きていた 54,200 B が山の塊の入る穴を塞いでいたために範囲が足された、という因果。塊の番地と、山の塊が要る続きの大きさは突き合わせていない。
- **確かめ方**: 直しの後の短い窓（6 分）のヒープの記録で、54,200 B の確保がトークごとに出なくなったことと、これらの段が消えたかを見る。段 15 の型（54,200 B の確保が足しを起こす）は、確保そのものが無くなれば消える。残りの 8 段が消えなければ見立ては外れで、下の「直していない物」の次の候補へ進む。結果は「直しの前後の比べ」に書く。

### 直しの一覧

| 直し | どの段の | どの留め具・塊の | どの経路を取り除くか | 部品 | 守るテスト |
|---|---|---|---|---|---|
| トークのスレッドを使い回す | 段 15（事実: 54,200 B の確保そのものが足しを起こした）と、段 9・10・12・13・14・16・17・18（事実: 山の時に前の範囲に 54,200 B が 1 つ生きていた。見立て: その塊が山の塊の入る穴を塞いでいた＝直しの後の短い窓の記録で確かめる） | トークごとの ntdll だけの 54,200 B（ドライバの DLL の TLS の領域・トークの寿命）と、スレッドを起こすたびの小さな確保（スレッドの名前・join の受け口ほか） | `spawn_talk` → `spawn_actor` → `std::thread::Builder::spawn` でトークごとに OS のスレッドを起こして捨てる経路。トークの本体を、終わっても残るスレッドの上で回す（`areka-actor` の `spawn_actor_reused`）。同時に回るトークの数（多くて 2）だけスレッドが起き、その後のトークではスレッドを起こさない＝54,200 B は起動の後の 1〜2 回だけ確保され、プロセスの終わりまで動かない | `areka-actor`（`spawn.rs`）・`areka-sakura`（`drive.rs`）・`areka-ghost`（`dispatcher.rs`＝スレッドの持ち主を 1 つ持つ） | `areka-actor/src/spawn_reused_tests.rs`（続けて回す本体は同じスレッド・重なる本体は別のスレッド・panic は join で見えてスレッドは次も使える・捕捉の窓の引き継ぎは本体ごと）、`areka-actor/src/spawn_hook_tests.rs`（スレッド開始フックの panic も join で見える・フックはスレッドごとに 1 度で最初の本体の窓の中）、`areka-sakura/src/drive_lifecycle_tests.rs::a_talk_started_after_the_previous_one_ended_runs_on_the_same_thread` |

- **設計の追記（この直しで足した公開の面）**: `areka-actor` に `ActorCarriers`（本体を回すスレッドの持ち主）と `spawn_actor_reused` を足した（`ActorHandle` の公開の形は同じで、中に「スレッドの終わり」と「使い回すスレッドの上の本体の終わり」の 2 種を持つ）。`areka-sakura` に `spawn_talk_on(carriers, …)` を足し、`spawn_talk` は引数を変えずにプロセスで 1 つの持ち主の上でそれを呼ぶ。`areka-ghost` は公開の面を変えず、dispatcher が持ち主を 1 つ持って `spawn_talk_on` へ渡す。
- 候補の「長く生きる物の確保の時点を短命の確保から分ける」に当たる。長く生きる物はスレッド（と、それに付く 54,200 B）で、確保の時点をトークごとから起動の後の 1 度へ移す。トークの合図の配り・文字の組み上げ・コマの時刻は変えない（トークの本体は同じ関数のまま、回るスレッドだけが違う）。dola の公開の API と Windows の API の面は変えない。
- 見えている名前: 記録の区間（`actor{actor=sakura-talk-N}`）はトークごとに今のまま。OS のスレッドの名前とスレッドの名簿の役割名は、そのスレッドを起こした最初のトークの番号のまま残る（系統の名は `actor:sakura-talk-*` で変わらない）。
- **直していない物**: 山（`EndDraw` の中の DWrite の一時の塊）は D2D が呼ぶ DWrite の中の確保で、areka のコードからは無くせない。この直しの後の記録で山だけで足される段が残る時（上の見立てが外れた時を含む）の次の候補は、字が進むたびの `bake_tile` の `CreateBitmap`（`heap-4` の断片で 1 回につきドライバの 255〜5,319 B の塊を 15 ほど確保し、行が記録し直されるか台詞が替わるまで生きる）を行ごとに使い回す形。持ち場は emo-text の行の絵で、見た目のテスト（6.3）に触るので、記録で要ると分かってから入れる。ドライバの自分のスレッド（38816）の 20・256 B は areka のコードの外。

## 系の全体の檻（spine の足場の届く範囲）

檻は `crates/areka/src/runtime_tests/alloc_idle_tests.rs`（本体の lib のテストのバイナリ・割り当て器は `crates/areka/src/main.rs` の `#[cfg(test)]`）。emo2 を spine の足場で起こし、台本 `\0\s[1000]\1\s[10]\e` で面を出した後、60 秒・33〜67 ms ごとの待機の並びを 2 回回し、2 回目の 1,200 刻みをそれぞれ 1 つの区間で数える。

### spine の足場が回す物・回さない物

- **回す**: seriko のアクター（`spawn_seriko`・本番の種 `seeded_rng(20_261_004)`・刻みはテストのスレッドから `send_tick` で直に入れる）と、UI の役のテストのスレッドで回す `areka-runtime` の `frame_system`（作業領域の同期と席ごとの 21 の相の全部・表示の指令の取り出しと `apply_show` を含む）。フレームの終わりに本番の 1 巡と同じく `clear_trackers` を呼ぶ。
- **回さない**: wintf の描画のスケジュール（`try_tick_world` の 13 本の段・レイアウト・面の描き・提示）。`frame_system` は本番では wintf の `Update` 段の 1 つの系として回るが、spine はそれだけを直に呼ぶ。刻みを送るスレッド（loop-ticker は起こさない）と vblank のスレッド（`vsync_once`）も回さない。
- 1 刻みの区間には、seriko がその刻みを処理し終えるまで（次の刻みの頭で止まるまで）と、UI の 1 フレームが入る。seriko の刻みの頭は所要の観測の前置ガード（target `areka_seriko::cost`）で知り、受け手がそこで seriko を止める（本番のコードに差し込み口は足していない）。

### 待機の毎フレームの 4 本のスレッドと、数える檻

| スレッド | 数える檻 |
|---|---|
| UI スレッド | `areka/src/runtime_tests/alloc_idle_tests.rs`（`frame_system` の全部の相）／`areka-emo-present/src/presenter/show_alloc_tests.rs`（コマの提示・実 GPU・`apply_show` から wintf の描き直しまで）／`areka-emo-text/src/actor_present_alloc_tests.rs`（文字の提示・実 GPU）／`wintf/tests/alloc_count.rs`（装置なしの `try_tick_world`）・`wintf/tests/graphics/draw_tree_alloc_test.rs`（実 GPU の描画の木）／`areka-runtime/src/balloon_visibility_phase_alloc_tests.rs`・`areka-runtime/src/frame/drain_resnap_alloc_tests.rs`（相の単体） |
| seriko のアクター | `areka/src/runtime_tests/alloc_idle_tests.rs`／`areka-seriko/src/looper_alloc_tests.rs`（`LoopRuntime`）／`areka-seriko/tests/alloc_count.rs`（inbox を通る刻み） |
| 刻みを送るスレッド（loop-ticker） | `areka-runtime/tests/alloc_count.rs` |
| vblank のスレッド | `wintf/src/runtime/tick_bridge_alloc_tests.rs` |

`areka-input` の 3 本（`char_watch.rs`・`choice_drain.rs`・`user_break.rs`）と `areka-session` の席を回る系は wintf のスケジュールに載り、spine は回さない。待機のフレームでこれらが呼ぶのは `seats_in_map`（席の一覧）で、戻りを席が 8 つまではヒープを使わない写し（`areka-placement/src/seat.rs` の `SeatIds`）に替えた。同じ檻のファイルの `listing_up_to_eight_seats_allocates_nothing` が 0〜8 席で確保 0 を、`listing_a_ninth_seat_allocates_and_turns_the_seat_cage_red` が 9 席で確保が出ること（較正）を数で固定する。

### どの檻も数えていない系（ヒープの記録で見張る穴）

wintf のスケジュールに本体が載せる `frame_system` 以外の系のうち、次はどの檻の区間にも入らない。待機で毎フレーム回るので、繰り返しの段の短い窓のヒープの記録でこれらの関数が確保の場所に出ないかを見る。

- `areka-session`: `drain_call_requests`・`ghost_quit_system`・`accept_script_requests`・シェルとバルーンの切り替えの取り出し・`switch_copy::poll`
- `areka`: メニュー・MCP・インストール・更新・机の取り出しの系
- `areka-placement`: `rejudge_balloons_after_chain_finalize`・`reload_balloon_syncscale`

文字が出ている間は `areka-emo-text/src/actor_box.rs` の `sync_box_bindings`（あるべき箱の表 `desired` と古い箱の一覧 `stale`）と、バルーンが見えている間の `status_report.rs` の `collect_bindings`（組の `Vec`）が毎フレーム確保する。どちらもこの檻の待機の場面（文字なし・バルーンなし）の外。

### 本番と同じ形にした所と、消したままにした観測

- モニターの表（`s2_monitors(96)` の 2 台）を World に置く。置かないと作業領域の同期が毎フレーム「モニタ表が空」で作り直しの腕へ入り、本番では通らない確保が数に入る。
- キャラ窓の大きさ（`WindowPos` の `size`）を、表示している面の実表示寸にする（`land_char_windows`）。本番は窓の書き込みを OS が当てて大きさが着地するが、足場には OS の窓が無く、着地しないまま毎フレーム窓の大きさの当て直しの腕（`resnap_with` が列に積む）へ入り、本番の待機では通らない確保が数に入る。
- 席のゴーストに seriko の送り手を持たせる（`with_seriko_sink`）。持たせないと窓の知らせ（`report_stages`）が毎フレーム送り先なしで見送られ、台帳が進まずに本番では通らない確保が数に入る。
- 数える窓の受け手はどの線にも「点いている」と答えるので、包む受け手（`IdleChannels`）で次の 2 つを消したままにする。どちらも `DEBUG` の段の前置ガードで、本番の既定の絞り（`RUST_LOG` が無ければ `info`・`main.rs`）では消えている:
  - `areka_runtime::frame_cost`（`areka-runtime/src/frame/phase_cost.rs` の `is_enabled`・`tracing::Level::DEBUG`）
  - `areka_seriko::cost`（`areka-seriko/src/cost_diag.rs` の `is_enabled`・`tracing::Level::DEBUG`。門の印に使い、答えは常に「消えている」）

### 今の数（`frame_system` が待機の毎フレームに確保する物）

直しの前は 2 回目の 1,200 刻みのすべてで確保 22・再確保 0（コマが進む刻みも進まない刻みも同じ数）。seriko のアクターの確保は 0。

| 場所（相） | 直しの前 | 今 | 直し |
|---|---|---|---|
| `areka-runtime/src/frame/seat_loop.rs`（`any_seat_wired`・`for_each_wired_seat`）→ `areka-placement/src/seat.rs` の `seats_in_map` | 2 | 0 | 戻りをヒープを使わない写し（`SeatIds`）へ |
| `areka-runtime/src/frame/status_report.rs`（`run_status_report_phase`・`report_stages`・`report_balloons`） | 8 | 0 | scope の一覧・観測・scope ごとの `ActorKey` を台帳に持って使い回す |
| `areka-emo-text/src/actor_box.rs`（`sync_boxes`） | 1 | 0 | 箱も箱の文字も無いフレームは `shells` を組まずに戻る |
| `areka-runtime/src/frame/scale_text.rs`（`reconcile_reported_sizes`） | 1 | 0 | `GhostWindows` の表を `Arc` で持ち、写しは参照の数の上げ下げだけ |
| `areka-placement/src/script_balloon.rs`（`resettle_script_balloons`・`release_and_apply` から） | 1 | 0 | 同上 |
| `areka-runtime/src/frame/move_shift.rs`（`run_move_shift_with`） | 1 | 0 | 窓の `Vec` を作らず `GhostWindows` の写しを直に回る |
| `areka-runtime/src/frame/scale_text.rs`（`run_text_scale_phase`） | 6 | 0 | scope の一覧・`shell_views`・scope ごとの `ActorKey` を結線（`RuntimeWiring::text_scale`）に持って使い回す |
| `areka-runtime/src/frame/drain_resnap.rs`（`resnap_with`・`resnap_from_sizes`） | 2 | 0 | キャラ窓の大きさがすでに実表示寸と同じ scope は列に積まない（同じ大きさは下流でも書かない） |
| `areka-runtime/src/frame/move_base_wait.rs`（`Landed::of`・`drain_resnap.rs` の `release_and_apply` から） | 1 | 0 | 窓の大きさの写しの入れ物を結線（`RuntimeWiring::landed_sizes`）に持って使い回す |

今は 2 回目の 1,200 刻みのすべてで確保 0・再確保 0。檻（`every_idle_tick_of_the_whole_system_allocates_nothing_after_warm_up`）は緑で、3 回続けて回して同じ。

較正: 2 回目の 5 番目の刻みで seriko のスレッドに確保を 1 つ足すと、その刻みだけが 1 増え、ほかの 1,199 刻みは変わらない。区間が seriko のスレッドの刻みの仕事を取りこぼさずに含むことの裏付け。較正のテスト（`one_allocation_on_the_seriko_thread_in_one_tick_turns_the_cage_red`）も緑。

## 直しの前後の比べ

### トークのスレッドの使い回し（`850a63707`）の後の短い窓

- 走り: `heap-13`。実行体は `850a63707` で作った release（sha256 `f08390c3…`）。窓は起動から 6 分（trace on 21:06:35.997Z〜off 21:14:02.240Z）で、heap-base（定常の始まりから 10 分後・20 分）と窓の置き方が違う。段の数の比べには使わない。
- 読み: `HEAP-MAP RESULT code=0 steps=7 areka_steps=5 external_steps=1 unpinned_steps=3 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none`。書き出しは `target\verify13\target\perf\heap-13\map\` の下だけ。
- **事実: 54,200 B は段の書き出しに 1 つだけ。** 段 3（225.2 s・24 KB・external）の留め具で、窓の終わりまで生きている。使い回すスレッドが起動の後に 1 度起きた時の TLS の領域と合う。heap-base では段の範囲に置かれた 54,200 B が 22 本（スレッドの番号が毎回違う）あった。トークごとにスレッドを起こす経路は消えた。
- **事実: 段 15 の型（54,200 B の確保が足しを起こす）は、起動の後の 1 回（段 3）だけ。** トークごとには起きていない。
- **事実: 山だけの段は残る。** 段 4・6・7 は、UI のスレッド（5112）の areka-called の 5〜35 KB の塊（16,596・15,672・11,424・10,400・34,640 B ほか、1〜4 ms で解放）がまとめて確保された時の足しで、54,200 B は範囲に生きていない。heap-base の「手がかり 2」の山と同じ形。
- **見立ての判定**: 段 9・10・12・13・14・16・17・18 を「生きていた 54,200 B が穴を塞いだ」で説明する見立ては、この窓では確かめられない。54,200 B が無くても山だけで足しが起きている。山だけの段は 14.1 の繰り返しの的として残す（次の候補は上の「直していない物」のとおり）。

### トークを出したままの待機の毎フレーム（要件 5.6）

- 檻: `crates/areka/src/runtime_tests/alloc_idle_tests.rs` に、背骨の足場の系の全体の檻をトークの 2 通りで足した。`every_tick_with_the_finished_talk_still_shown_allocates_nothing_after_warm_up`（`\0あいう\e` を話し終え、`\![set,balloontimeout,0]` でバルーンを残す）と `every_tick_in_a_wait_between_characters_allocates_nothing_after_warm_up`（`\0あいう\_w[600000]えお\e` の長い待ちの途中）。台本の字を全部出し終えてから待機の並び（60 秒）を 2 回回し、2 回目の全部の刻みで確保 0・再確保 0 を数で書く。較正は `one_allocation_in_one_tick_with_the_talk_shown_turns_the_cage_red`（話し終えた形の 5 番目の刻みで seriko のスレッドに 1 つ足すと、その刻みだけ 1）。
- 数える刻み: 2 回目の並びは字が 1 つも進まない刻みだけ。台本の合図を当てるフレーム（面の切替・字の届き・トークの終わりの知らせ）は一時的な処理（要件 10.3）として足場の準備と 1 回目の並びに置き、数えない。トークの終わりが 1 回目の並びの間に届いて当たったことは、2 回目の頭で `talk_ends`（話し終えた形は 1・待ちの形は 0）を確かめる。
- **事実（直す前の赤）**: 話し終えた形の 2 回目の 0 番目の刻みで確保 2（16 B と 32 B・解放 2）。場所は `areka-runtime/src/balloon_visibility_wait.rs` の `decide_timeout`（見えている scope の `Vec<u32>`）と `areka-runtime/src/frame/status_report.rs` の `collect_bindings`（組の `Vec<BalloonBinding>`）。待ちの形も赤。トークを出していない待機の檻は緑のまま（バルーンが見えていない時はどちらの `Vec` も空で確保しない）。
- 直し:
  - `decide_timeout`: 見えている scope の列を `PhaseBuffers::visible` に持って取り出し → 空け → 詰め → 戻す。判断は残りを `decide_visible_timeout` に分けて借りた列で行う（満了の時だけ作る隠す対象の列は一時の物）。
  - `status_report.rs`: 組と番号の取れない scope の列を台帳（`BalloonStatusLedger::bindings`・`surface_unknown`）に持って使い回す。送る時は前に送った組と入れ替え（`mem::replace`）、送る組の写しは変わった時だけ。
  - `areka-emo-text/src/actor_box.rs`（`sync_boxes`・`sync_box_bindings`）: 箱に文字が出ている間の毎フレームに、`shells` の `Vec`・あるべき置き場所の `BTreeMap`（鍵の `PlaceKey` と `BoxPlacement` の名前の `String` の写しを含む）を作っていた。`shells` は `TextLayerRuntime::box_shells` に持って使い回し、登録済みの箱は置き場所を借りたまま比べ（`desired_view`）、写すのは登録し直す箱だけにした。
- **事実**: 直した後、上の 3 つの檻と較正、既存の待機の檻と較正（`alloc_idle` の 7 本）が緑。`areka-runtime` のテストは緑。
- 箱の檻: emo2 は箱を持たないので、系の全体の檻は `sync_box_bindings` の文字のある箱の腕を通らない。`areka-emo-text/src/actor_box_sync_tests.rs` の `same_placement_sync_with_box_text_allocates_nothing` で、置き場所が同じ同期の確保 0・再確保 0 を数で書き、拡大率を変えた同期で確保が出ること（較正）を見る。緑。
- **見立て**: 箱の腕の直す前の確保は、コードの読みから（`BTreeMap` の節・鍵と置き場所の名前の写し・`shells` の `Vec`）。直す前のコードでこの檻を回してはいない。

### 14.1 の短い窓（`0546e33f3`・heap-14a）

- 走り: release（sha256 `cfa12a61…`）・起動から 6 分（trace on 22:25:03.558Z〜off 22:32:15.829Z）。窓は heap-13 と同じ置き方で、heap-base とは段の数を比べない。
- 読み: `HEAP-MAP RESULT code=0 steps=9 areka_steps=6 external_steps=1 unpinned_steps=4 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none`（Extents の足しの合計 304 KB、段 1 は起動の 92 KB）。書き出しは `target\verify13\target\perf\heap-14a\map\` の下だけ。
- 事実: 54,200 B は段の書き出しに 1 つだけ（使い回すスレッドの分）で、heap-13 と同じ。
- 事実: 起動の後の段（2〜9）は 8〜56 KB で、areka に帰す段が残っている。判定は既定の窓（定常の始まりから 10 分後・20 分）の 14.2 の走りで行う。

### 14.2 の判定の走り（`3bbc1f5e8`・heap-14b と hour-after）

- 実行体: `3bbc1f5e8` で作った release（sha256 `9823ED4B…`）。2 本とも同じ実行体。写しは `results/heap-14b/`・`results/hour-after/`。
- heap-14b（既定の窓・起動 23:21:02.347Z・trace on 23:32:09.816Z〜off 23:53:43.354Z）: `HEAP-MAP RESULT code=0 steps=14 areka_steps=13 external_steps=0 unpinned_steps=7 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none`。
  - 事実: 段は 19 → 14、external は 2 → 0。areka に帰す段は heap-base と同じ 13 で、**完了の基準（areka_steps=0）に届いていない**。
  - 事実: 段の足しはどれも 12〜84 KB。Extents の足しの累計は窓の終わりで 660 KB（heap-base は 964 KB）。
- hour-after（1 時間）: `mem verdict=rising latter_slope_mb_per_min=0.0146 slope_max_mb_per_min=0.010 diff_mb=0.532 diff_max_mb=0.300`。
  - 事実: hour-base（`rising`・0.0300 MB/分・diff 1.754 MB）から増え方は約半分に減った。前半の傾きは 0.155 MB/分。**`settled` には届いていない**。
  - 事実: 後半の 1 トークあたりは 5.7 KB（steady_talk 155 回・後半 79 回）。
- 見立て: 残りはトークごとに少しずつ残る物と、山だけの段の足し。12.2 のトークの残骸の檻で見つかった残り（長いトークの後の約 60 KB・bevy の空いた実体の番号の使い回しの遅れ・作業の列の容量）が候補。確かめていない。

### トークの残骸 0 と高水位の残り（12.2）

- 檻: `crates/areka/src/runtime_tests/alloc_talk_tests.rs`（背骨の足場・emo2・SHIORI の往復は区間に入れない）。
  - `a_second_identical_talk_leaves_no_live_bytes`: 同じ短いトークを 2 回続け、2 回目の区間の `live_delta` が 0。
  - `one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red`: 2 回目の区間の中の 40 B の確保を 1 つ区間の外まで持ち越すと `live_delta` がちょうど 40（較正）。
  - `a_long_talk_leaves_nothing_beyond_a_short_one`: 短い → 短いの区間と、長い → 長い → 短いの区間の `live_delta` が同じ。
  - `talk_commands_kept_on_the_steady_lane_turn_the_high_water_cage_red`: 足場の切り替え（`GatedOutput.talk_lane = false`）で seriko のトークの指令を定常の列へ積むと、長い側が大きい（較正）。
- 数える区間: 区切りのトーク（`\e`）がトークのスレッドで止まっている時から、次の区切りのトークが同じスレッドで止まり、dispatcher と kanade が手前の物を捌き終えた時まで。区間に入るフレームは、トークの時刻の並びの全部（字が進む・面の合図だけ・何も進まない）と、トークの終わりを seriko（刻み 1 回）と UI（フレーム 2 回）が捌き終えるまで。区切りの始めの確保は区間の前と中に 1 つずつあり、中身が同じなので打ち消し合う。区切りのほかのトークは、頭に `\![set,balloontimeout,0]` を付けて時間切れなしにする（下の「長いトークの長さの直し」）。
- 長いトーク: `\_q` の中に 64 往復（面の切替 2 つ・改行つきの行 2 つを 1 往復。温まりのトークの 16 往復の 4 倍）。高水位の区間では 2 通りを続けて回す。山に積む形（UI のフレームを回さずにトークを終わりまで進め、seriko の終わりの後の刻みを待ってから最初のフレームで一度に捌く）と、フレームごとに捌く形。
- **事実（直す前の赤）**: 2 回目の区間の `live_delta` は 4,260 B（較正つきは 3,980 B で、走りごとに 2〜4 KB の間で動いた）。長い → 短いは 59,555 B、短い → 短いは 896 B。足場の切り替えの較正だけが緑だったが、この時点の差は下の残骸によるもので、列の容量によるものではなかった（残骸を直した後、同じ較正は差 0 で赤になった）。
- 見つけた残骸と直し（場所は、生きている塊を確保の経路ごとに差し引きする一時の割り当て器で採った。割り当て器はコミットしていない）:
  - **事実**: `TalkLookahead`（`areka-emo-text` の `lookahead.rs`）が、消去で番号の進んだ場所の前の番号の全文を次の先渡しまで持っていた（長いトークの全文が短いトークの間も番号 0 に残る）。直し: 消去の合図を数えた所（`note_cue`）で、番号の進んだ場所の前の番号の全文と warn 済みの印を捨てる。やり直し（`reinstall`）は残す全文が無くなったので全部消す。
  - **事実**: `ActorTextState::clear_content` が `items`・`choices`・`glyph_styles`・`styles` を `clear()` で空け、長いトークの容量を残していた。直し: 空の入れ物に置き換える。
  - **事実**: `LineLayoutStore::clear` が行の配置の控えの表の容量を残していた。直し: 空の表に置き換える。
  - **事実**: 文字の層の届いた物の列（`TextLayerRuntime` の `HeldQueue`）が山の容量を残していた。直し: トークの終わりを当てた時に列が空なら、空の列に置き換える（`areka-sakura` の型は変えていない）。
  - **事実**: バルーンの寿命の知らせの列（`areka-runtime` の `balloon_visibility_held.rs` の `HeldQueue<TalkLifecycleSignal>`）が、山に積んだ長いトークの知らせの数まで伸びた容量を残していた（長い側に 1,536 B）。直し: トークの終わりの知らせを取り出したフレームで列が空なら、空の列に置き換える。
  - **事実（走りごとの揺れ）**: トークの終わりを当てた直後の同じフレームの提示が最後の字を描き、戻したばかりの作業の入れ物（`text_buf`・`line_styles`・`overhangs`・行の記録の入れ物）をまた伸ばしていた。終わりの印が字と同じフレームに届くかどうかで残りが変わる。直し: 終わりを当てた時に戻し、その後の最初の提示の終わりにもう 1 度戻す（同じフレームの中・フレームを遅らせない）。待機のフレームは描かないので伸びない。
- **bevy の実体の番号の使い回し（上限のある外の控え・直していない）**:
  - 事実: 行の節（`LineNodes::sync`）と矢印の節（`MarkerSurface::draw`）は、出入りのたびに消して作る。bevy_ecs 0.19.1 は消した実体の番号を手元の 128 個の入れ物にため、あふれる時に共有の空き列へ移す（`entity/remote_allocator.rs` 956〜964 行の `Allocator::free`。入れ物は 905 行の `local_free: Box<ArrayVec<Entity, 128>>`）。移した後の確保はその番号を使い回す。
  - 事実: 使い回しが始まるまでは、節を作るたびに新しい番号を取り、番号で引く表（実体の表・疎な表）と、消した部品の知らせの入れ物が伸びる。直す前の走りでは、これが 2 回目の区間と長い側の両方に残って見えた。
  - 事実: 実体の番号の数（`World::entities().len()`）は 128 個ずつの刻みで増え、足場では 3 本目のトークで 256 になり、その後 45 本（節を約 400 個消して作る間）変わらなかった。
  - 扱い: いちばん大きい番号は「生きている実体の山 ＋ 128」ほどで止まるので、残骸ではなく上限のある外の控えとして数える。節を消さずに使い回す直しは入れていない（本番の得が無い）。足場の温まりで、使い回しが始まった後に数える。
- 温まりの選び（足場だけ・区間の数え方は変えていない）:
  - 起動の面を短いトークの終わりの面（`\0\s[1000]\1\s[10]`）にした。1 回目の短いトークも 2 回目と同じ面の切替を通る。
  - 初めに、字だけのトーク（面は変えない・`\_q` の中に 16 往復・長いトークの 64 往復の 4 分の 1）をフレームごとに捌く形で 2 本回す。バルーンに入る行の数（emo2 では \0 が 5 行・\1 が 4 行）で頭打ちになる物を先に作らせる。2 本目で、矢印の節を消して作り直す道も通る。
  - 次に、行の節を消して作らせるトーク（1 字の行・12 往復と 6 往復を交互＝見えている行の番号が重ならない）を山に積む形で回す。1 本ごとに、空の実体を 1 つ作って消し、その番号が使い回しの物（世代が最初でない）かを見る。使い回しが 2 本続き、本数が偶数になった所で終える（48 本で始まらなければ失敗）。
  - 山を捌く最初のフレームは、偶数番目と奇数番目に交互に置く。bevy は消した部品の知らせを 2 つの入れ物へフレームごとに交互に積む（`Messages::update` が入れ替える）ので、両方のバルーンの行の節 9 個を一度に消すフレームを両方に当てて、2 つとも先に伸ばす。
  - seriko へ送る終わりの後の刻みは、刻みごとに時刻を 1 秒以上進める。seriko の刻みは抽選の 1 秒の境を越えた時だけ面を見るので、越えるかどうかが実時計で変わると、刻みの作業の入れ物（320 B）を初めて作る区間が走りごとに変わった。
- **事実（直した後）**: 長いトークを 64 往復にした今の檻で、4 本とも緑を 3 回続けて確かめた（`cargo test -p areka --bin areka alloc_talk_tests:: -- --test-threads=1`・4 本で約 175 秒。24 往復の時は約 125 秒）。残骸の檻は 0、較正は 40、高水位の檻は両方 0。待機の檻（`alloc_idle_tests::`）も緑。
- **事実（較正の直し）**: 足場の切り替えの較正は、長いトークを山に積む形にして初めて列の容量で赤になった（長い側 17,760 B・短い側 0 B。温まりを今の形にする前の足場で 2 回・同じ値）。フレームごとに捌く形では、seriko の指令が 1 フレームに少ししか積まれず、定常の列は伸びない。
- 設計の調べ残しだった「areka-sakura の合図の変換の 48 B」: 直した後の 2 回目の区間に残っていない（差し引き 0）。
- **見立て**: 14.2 の 1 時間の走りの「1 トークあたり 5.7 KB」には、全文の持ち越しと作業の入れ物の残りのほか、bevy の番号の使い回しが始まるまでの表の伸びが入っていたと見る。直した後の 1 時間の走りでは確かめていない。
- **長いトークの長さの直し**（レビューで見つかった檻の穴）:
  - **事実（穴）**: 長いトークが 24 往復の時は、`clear_content` の `items` を `clear()` へ戻しても高水位の檻が緑のままだった（レビューの確かめ）。温まりのトーク（16 往復）と長いトーク（24 往復）の `items` が同じ容量の段に収まり、長いトークが温まりの残した容量の中に隠れた。
  - **事実（決まり）**: 入れ物は倍々で伸びるので、長いトークは温まりの残した容量の段を余裕をもって越える長さでなければ、トークの終わりに容量を返さない入れ物が檻から隠れる。直し: 長いトークを 64 往復（温まりの 4 倍）にした。温まりは 16 往復のまま（バルーンに入る行の数の上限には届いている）。
  - **事実（長くして出た物 1・待ちの打ち切り）**: 64 往復の長いトーク 1 本は、足場で 20 秒（山に積む形）〜27 秒（フレームごとに捌く形）かかる（トークの時刻で 35.2 秒。足場は 1 回の送りで時刻を 1 ms 進め、35,202 回送る）。「トークの終わり」の待ちの進みの目印がトークの始まりと終わりの数だけだったので、30 秒の「止まった」の打ち切りに当たった。直し（足場）: 進みの目印に seriko の送った指令の数を足した（長いトークは 1 往復ごとに面を替えるので、トークの間も目印が進む）。
  - **事実（長くして出た物 2・バルーンの時間切れ）**: 長い → 短いに 240 B が残った（短い → 短いは 0・2 回とも同じ値）。一時の割り当て器で採った場所は `TextLayerRuntime::hide_boxes` の「箱を隠す印」（`hidden_boxes` の `BTreeSet` の節 192 B ＋ 鍵 24 B × 2）で、呼び手は `balloon_visibility_phase.rs` の `hide_scope_boxes`（バルーンの時間切れ）。
    - 事実: 足場の 1 回の送りは実時計で 0.56〜0.77 ms なのに時刻を 1 ms 進めるので、フレームの時刻は実時計より先へ進み、差はトークを重ねるほど開く（64 往復の長いトーク 2 本で 15.4 秒 ＋ 8.0 秒）。トークの終わりの時刻は実時計（`BalloonLifecycleSink` の `Drop`）。
    - 見立て: 温まりの分と合わせて差が既定の時間切れ（30 秒）を超え、区間の最後の短いトークが終わった直後のフレームで時間切れが来た。差は 1 回の送りの速さで変わるので、PC の負荷で出たり出なかったりする。
    - 扱い: 「箱を隠す印」は次のトークの頭（`ClearAll`）で下ろす状態で、スコープの数で頭打ちなので、残骸ではない。本番のコードは変えず、足場のトークを時間切れなしにした（待機の檻の起動の台本と同じ `\![set,balloontimeout,0]`。区切りのトークは合図を出さず時間切れの数えに入らないので付けない。付けると、時刻を進めない区切りが終わらなくなる）。
    - 事実: 時間切れなしにした後、長い → 短いは 0。
  - **事実（容量を返す直しを 1 つずつ外した時の高水位の檻）**: 外して `a_long_talk_leaves_nothing_beyond_a_short_one` を回し、戻した（短い → 短いはどれも 0）。

    | 外した直し | 長い → 短い | 檻 |
    |---|---|---|
    | `clear_content` の `items` | 25,344 B | 赤 |
    | `clear_content` の `choices` | 0 | 緑（届かない） |
    | `clear_content` の `glyph_styles` | 2,112 B | 赤 |
    | `clear_content` の `styles` | 0 | 緑（届かない） |
    | `LineLayoutStore::clear` の控えの表 | 21,696 B | 赤 |
    | `release_talk` の文字の層の届いた物の列 | 64,512 B | 赤 |
    | `balloon_visibility_held.rs` の知らせの列 | 10,752 B | 赤 |
    | `note_cue` の前の番号の全文を捨てる行 | 46,572 B | 赤 |
    | `shrink_talk_work` の行の記録の入れ物 | 0 | 緑（届かない） |
- 檻の届かない所:
  - `clear_content` の `choices`: 檻のトークに選択肢が無い（選択肢つきのトークは選択の待ちが解けるまで終わらないので、この足場では回していない）。
  - `clear_content` の `styles`: 檻のトークは字の見た目を変えないので、装飾の表は短いトークでも長いトークでも同じ大きさ。
  - `shrink_talk_work` の行の記録の入れ物: トークの持ち主の欄の終わり（`TalkOwner::end`）が同じ入れ物を先に返す。この行が効くのは、終わりと同じフレームの提示が入れ物をまた伸ばした時だけで、檻のトークでは終わりの印が最後の字より後のフレームに届く。その道は `areka-emo-text` の `talk_end_returns_talk_work_and_keeps_the_drawn_surface` が固定している。
  - 箱の文字・装飾つきの字のトーク（emo2 の短いトークと行の多いトークだけを回している）。
  - バルーンの時間切れ（足場のトークは時間切れなし）。

### main を取り込んだ判定の走り（`3a486b9d6`・heap-14c と hour-merged）

- 実行体: 12.2 の後に origin/main（字の幅の控えの上限・MCP の記録の履歴の上限ほか）を取り込んだ `3a486b9d6` の release（sha256 `F5BCEF59…`）。写しは `results/heap-14c/`・`results/hour-merged/`。
- 事実: ヒープの記録（trace on 05:02:55.135Z〜off 05:24:08.050Z）は、1 時間の走りの areka（pid 35368・起動 04:51:34.649Z）に付いた。窓は起動から約 11 分後に始まり、既定の窓の置き方と合う。
- heap-14c: `HEAP-MAP RESULT code=0 steps=10 areka_steps=7 external_steps=2 unpinned_steps=6 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none`。Extents の足しの累計は窓の終わりで 620 KB。
  - 事実: areka に帰す段は 13（heap-base・heap-14b）→ 7。**完了の基準（areka_steps=0）には届いていない**。残る段は 32〜132 KB で、段 1（104 KB・留め具 31）と段 3（132 KB・留め具 14）が大きい。
- hour-merged: `mem verdict=rising latter_slope_mb_per_min=0.0169 slope_max_mb_per_min=0.010 diff_mb=0.561 diff_max_mb=0.300`。前半 0.0695 MB/分・後半 0.0169 MB/分。後半の 1 トークあたり 6.8 KB（steady_talk 155 回・後半 77 回）。CPU の平均 4.60%（全体テストと並走・参考にしない）。
  - 事実: hour-after（0.0146 MB/分）と同じ程度で、12.2 の直しの前後で後半の傾きは変わらなかった。**`settled` には届いていない**。

## 結び（完了の根拠がそろっていない）

- 届いた物: トークごとの 54,200 B の確保（トークのスレッドの起こし直し）が消えた。待機の毎フレームの確保 0 と、トークの残骸 0・高水位の残りの檻が数で固定された。後半の傾きは hour-base の 0.0300 MB/分から 0.0146〜0.0169 MB/分へ約半分になった。areka に帰す段は 13 → 7。
- 届かない物: 判定の窓の `areka_steps=0` と、1 時間の走りの `settled`（上限 0.010 MB/分・diff 0.300 MB）。
- 見立て（確かめていない）:
  - 後半の伸びは 1 トークあたり 6〜7 KB で、トークに比例する。12.2 の檻は emo2 の短いトークと行の多いトークだけを通るので、檻の届かない道（選択肢・字の装飾・箱の文字・バルーンの時間切れ・SHIORI の呼び出しの記録・kanade の経路）に残りがあるかもしれない。
  - 残る段は UI のスレッドの山（DWrite に近い 5〜35 KB の塊がまとめて確保される時）でヒープが足されたものと形が同じ。山だけの段は、確保の数を 0 にしても、山の大きさが前より大きくなるたびに起きる。
- 次の手（新しい案はここでは始めない）: 1 時間の走りの後半の伸びを、トークごとの短い窓のヒープの記録で留め具から帰す。12.2 の足場に、SHIORI を通したトーク（kanade の経路）と時間切れの道を足して数える。
