# 検証の記録: idle-cpu-load

各数の出どころは、ワークツリーの根からの相対の走りのフォルダ（`target\perf\idle-cpu-load\…`）と道具の呼び方で示す。`<W>` はワークツリーの根（`C:\home\maz\git\areka\.claude\worktrees\kiro-start-clip-bake-warn-append-heading-3b4656`）。

## 1. 測りの条件

### 直す前（emo2・release・`short`・SSP の emo2 と同時）

| 走り | 出力先 | 印 | 始まり（UTC） | SSP のゴースト（起動中の数） | SSP の面（始め→終わり） | 機械ぜんたいの CPU | precheck |
|---|---|---|---|---|---|---|---|
| 1 | `target\perf\idle-cpu-load\b61-nomarks-1` | なし（`marks-off`） | 2026-12-05T08:02:41Z | えも？？（1 体） | 1000→1000 | 8.77% | ok |
| 2 | `target\perf\idle-cpu-load\b61-marks-1` | あり（`marks-on`） | 2026-12-05T08:11:44Z | えも？？（1 体） | 1000→1000 | 8.28% | ok |
| 3 | `target\perf\idle-cpu-load\b61-nomarks-2` | なし（`marks-off`） | 2026-12-05T08:20:50Z | えも？？（1 体） | 1000→1000 | 7.13% | ok |
| 4 | `target\perf\idle-cpu-load\b61-marks-2` | あり（`marks-on`） | 2026-12-05T08:29:40Z | えも？？（1 体） | 1000→1000 | 6.48% | ok |

4 本に共通の条件（各走りの `run-meta.txt` の `[対象]`・`[マシン]`・`[ソース]`・`[conditions]`）:

| 項目 | 値 |
|---|---|
| 版 | release（`target\release\areka.exe`・`exe_sha256` `55022BB6B570F2353D93A21750C4FDC93870BBF29521512113657EF4BC5F0C94`・4 本とも同じ） |
| コミット | `217219ed0c4008d23dbb35fda886ecf439c99717`（`git_dirty_files = 0`） |
| 32bit SHIORI ヘルパ | `target\release\areka-shiori-host.x86.exe`（`cargo build --release -p areka-shiori-host --target i686-pc-windows-msvc` の出力を写した）・`shiori_helper_present = True` |
| ゴーストと面 | emo2（`target\nar-samples\manual\emo2\ghost\emo2`・バルーン `…\ghost\emo2\balloon\emo2-kakukaku`）・面 1000 の系列で判定 |
| 検体 | `emo2.nar`・sha256 `54ba08c5…6c99`・commit `acefad7b…2980` |
| `pasta.dll` | areka と SSP の両方 `5f43f6931a904011da7e2ac2e3fe1a0fde30623cd316d244835f9f38823c9bc7`（同じ） |
| 合成の色空間 | `U8` |
| SSP | 2.9.42（`2, 9, 42, 3000`）・`C:\wintools\ssp\ssp.exe`・ゴーストはえも？？（フォルダ `emo2`）だけ |
| 同時に動いていたもの | SSP（えも？？の 1 体）。areka の SHIORI ヘルパの CPU は 4 本とも全部の採取で 0.0% |
| 画面 | 更新周期 120Hz・拡大率 200% |
| 機械 | NAGI・Intel Core Ultra 9 185H（論理 22）・32 GB・Windows 11 Pro 26300 |
| 静かさ | `-AutoQuiet -Goal idle-cpu-load`、4 本とも 1 回目で QUIET（各フォルダの `quiet-before.txt`） |
| CPU の数え方 | areka と SSP を同じ `Get-Counter` の呼び出し・同じ 15 秒の刻みで採る（`cpu.csv`・`procs.csv`）。SSP の数は `idle-breakdown.py` が areka と同じ定常の窓で出す |

SSP の扱い: 開発者の指示で、SSP はふだん止めておき、走りごとに起こして止める。走り 1 は起こしたときにえも2DEBUG とえも？？の 2 体で起きたので、えも2DEBUG に `\-` を送って閉じ、えも？？だけにしてから測った。走り 2〜4 は起こしたときからえも？？だけだった。どの走りも、始める前に SSP の MCP の `get_active_ghost_list` で 1 体だけであることをその場で確かめ、30 秒置いてから始め、終わった後にえも？？へ `\-` を送って SSP を終わらせ、プロセスが消えたことを確かめた。表の「SSP のゴースト」のうち名前（えも？？）は各 `run-meta.txt` の `companion_ssp_ghost` にあるが、起動中の数（1 体）は `target\` の下のどのファイルにも残っていない。数の根拠は、この `get_active_ghost_list` の確かめだけ。

道具の呼び方（印を出さない走り。印を出す走りは末尾に `-RustLogExtra` を足す）:

```powershell
pwsh -NoProfile -File tools/perf/invoke-perf-run.ps1 -Profile short -Build release `
    -GhostRoot <W>\target\nar-samples\manual\emo2\ghost\emo2 `
    -BalloonRoot <W>\target\nar-samples\manual\emo2\ghost\emo2\balloon\emo2-kakukaku `
    -OutDir <W>\target\perf\idle-cpu-load\<走り> -AutoQuiet -Goal idle-cpu-load `
    -Companions ssp -CompanionGhost emo2 `
    [-RustLogExtra 'wintf::tick=debug,areka::perf=debug,wintf::damage=debug,wintf::cost=debug,areka_seriko::cost=debug']
```

- 印を出さない走りの `RUST_LOG` は `info,areka_emo_present=debug`、印を出す走りは `info,areka_emo_present=debug,wintf::tick=debug,areka::perf=debug,wintf::damage=debug,wintf::cost=debug,areka_seriko::cost=debug`（目標の `rank_rust_log_extra` と同じ）。
- 走りの順は、印なし→印あり→印なし→印ありの交互にした。

## 2. 直す前の数

### emo2（SSP の emo2 と同時）

出どころ: areka の CPU・⑴〜⑶ は `python tools/perf/judge-perf.py <走り>\run.log <走り>\cpu.csv --mode verdict --build release`（出力を各フォルダの `judge-verdict.txt` に残した）。SSP の CPU と WorkingSet は `python tools/perf/idle-breakdown.py run <走り>`（各フォルダの `breakdown.txt` の `companion=ssp`・`ws total_mb`）。

| 走り | areka の定常の平均 | p50 | p95 | 最大 | ⑷a（< 3.0%） | SSP の定常の平均 | SSP の最大 | areka の WorkingSet | SSP の WorkingSet |
|---|---|---|---|---|---|---|---|---|---|
| 1 `b61-nomarks-1`（印なし） | **8.48%** | 7.78% | 17.10% | 17.11% | 不合格 | 2.27% | 3.11% | 269.62 MB | 81.76 MB |
| 3 `b61-nomarks-2`（印なし） | **10.82%** | 9.34% | 23.33% | 23.33% | 不合格 | 1.36% | 3.11% | 277.20 MB | 79.29 MB |
| 印なし 2 本の平均 | **9.65%** | | | | | 1.82% | | 273.41 MB | 80.53 MB |
| 2 `b61-marks-1`（印あり・参考） | 9.51% | 9.32% | 21.76% | 24.81% | 不合格 | 1.81% | 6.22% | 283.57 MB | 79.25 MB |
| 4 `b61-marks-2`（印あり・参考） | 15.22% | 15.54% | 23.32% | 23.35% | 不合格 | 1.68% | 4.67% | 268.86 MB | 78.30 MB |

- 合否と直す前の数は印を出さない 2 本で取る（要件 3.5・設計の「判定の手順」）。印を出す 2 本は内訳のためで、並べるのは参考。
- 定常の窓は `judge-perf.py` の定常（ウォームアップ除外後）で、各 n=24 の採取（15 秒刻み）。
- WorkingSet は定常の窓の `procs.csv` の `working_set_bytes` の平均。

### brief の数との並び

| | brief（main `e4522ac0` と同じ木・2026-12-05 棚卸㊾の後） | 今回（`217219ed0`・印なし 2 本） |
|---|---|---|
| areka（SSP なし） | 10.88%（`target\perf\inv49-idle`） | —（取っていない。要件の討議の結論 2: emo2 はいつも SSP と同時） |
| areka（SSP の emo2 と同時） | 14.83%（`target\perf\inv49-pair\areka`） | 8.48%・10.82%（平均 9.65%） |
| SSP の emo2 | 1.55%（最大 4.67%） | 2.27%（最大 3.11%）・1.36%（最大 3.11%）（平均 1.82%） |
| ⑷a までの差 | | 印なし 2 本の平均で 6.65 ポイント（9.65% − 3.0%） |

- areka は SSP の約 5.3 倍（9.65% ÷ 1.82%）。brief の同時の走り（14.83% ÷ 1.55% ≒ 9.6 倍）より差は小さいが、走りどうしのぶれ（下の「走りごとのぶれ」）を考えると、brief の 14.83% から下がったとは言えない。
- 参考: `tools/perf/README.md` §16 の SSP の参考値（2026-08-15・25 分）は 3.05%。合否には使わない。

### ⑴〜⑶

| 走り | ⑴ 系列 TargetId(0)/1000 の p95（上限 172.5ms） | 本数 | p50 | 最大 | ⑵ 追いつき | ⑶ 新規確保 |
|---|---|---|---|---|---|---|
| 1 `b61-nomarks-1` | 166.599ms（合格） | 132 | 152.449ms | 4,874.960ms | 0 件（合格） | 0（合格） |
| 3 `b61-nomarks-2` | 169.599ms（合格） | 98 | 153.164ms | 3,883.124ms | 0 件（合格） | 0（合格） |
| 2 `b61-marks-1`（参考） | **692.732ms（不合格）** | 91 | 152.808ms | 5,299.692ms | 0 件 | 0 |
| 4 `b61-marks-2`（参考） | 169.022ms（合格） | 115 | 158.255ms | 7,883.665ms | 0 件 | 0 |

- 出どころは各フォルダの `judge-verdict.txt` の「⑴」「⑵」「⑶」の節。
- brief の数: SSP なしの走りは p95 167.1ms（103 本）、SSP と同時の走りは p95 883.7ms（98 本・最大 8,191ms・p50 158ms）。今回は SSP と同時の 4 本のうち 1 本（印あり）だけが ⑴ を超えた。件 2 の切り分けはタスク 6.3（節 7）で行う。

### 走りごとのぶれ

- 同じ実行体・同じ条件で、印なしの 2 本は 8.48% と 10.82%（差 2.34 ポイント）、印ありの 2 本は 9.51% と 15.22%（差 5.71 ポイント）だった。機械ぜんたいの CPU は 8.77%・8.28%・7.13%・6.48% で、ぶれの向きと合わない（CPU の高い走り 4 で機械は最も静か）。
- このぶれは、交互の採否（`perf-compare.py` の `noise = max(|A1−A2|, 0.30)`）の幅に直接効く。

## 3. 待機の CPU の内訳

### emo2（印を出す 2 本）

出どころ: `python tools/perf/idle-breakdown.py run <W>\target\perf\idle-cpu-load\b61-marks-1 --marks-off <W>\target\perf\idle-cpu-load\b61-nomarks-1 <W>\target\perf\idle-cpu-load\b61-nomarks-2`（`b61-marks-2` も同じ形）。各フォルダの `breakdown.txt`。CPU はどれも定常の窓（300 秒）の 1 コアに対する %。

| 区分（語） | 走り 2 `b61-marks-1` cpu_pct | 走り 4 `b61-marks-2` cpu_pct | 2 本の平均 | 回数（/秒・走り 2／4） | 1 回の所要 p50／p95（走り 2） | 1 回の所要 p50／p95（走り 4） |
|---|---|---|---|---|---|---|
| `tick_fixed` | 3.86 | 6.14 | 5.00 | 120.01／120.06 | 502／1,795µs | 517／1,662µs |
| `task_pool` | 2.94 | 6.49 | 4.72 | 840.08／840.44（起床の上限） | 無し（スレッドの区分・前提 A4） | 無し |
| `apply` | 0.04 | 0.06 | 0.05 | 0.80／0.84 | 258／2,605µs | 278／2,761µs |
| `compose` | 0.03 | 0.03 | 0.03 | 3.88／3.33 | 79／208µs | 83／241µs |
| `present` | 0.06 | 0.06 | 0.06 | 3.88／3.33 | 177／327µs | 182／310µs |
| `ui_outside_tick` | 0.47 | 0.77 | 0.62 | —（差し引き） | — | — |
| `clickthrough` | 0.26 | 0.29 | 0.28 | 119.61／119.67 | 9／20µs | 10／16µs |
| `seriko` | 0.54 | 0.60 | 0.57 | 62.53／62.53 | 24／72µs | 23／68µs |
| `logging`（内数・和に足さない） | 読めない（−0.18） | 読めない（7.58） | — | 11.67／11.29 行 | — | — |
| `other`（そのほか） | 0.12（1.44%） | 0.24（1.67%） | 0.18 | — | — | — |
| 区分の和（`logging` を除く） | 8.22 | 14.44 | 11.33 | | | |
| `perf(process)` | 8.34 | 14.69 | 11.52 | | | |
| `cpu.csv` の定常の平均 | 9.51 | 15.22 | 12.37 | | | |

- 区分の和は `perf(process)` に一致する（差＝`other` の 0.12・0.24）。`other` の内訳は走り 2 が `unregistered_rest` 0.04・`actor:ghost-dispatcher` 0.04・`actor:sakura-talk-*` 0.02・ほか 0.01 以下、走り 4 が `actor:ghost-dispatcher` 0.10・`unregistered_rest` 0.10・`actor:sakura-talk-*` 0.03・ほか 0.01 以下。
- `tick_fixed` と `task_pool` の 2 区分で `perf(process)` の 81%（走り 2: 6.80／8.34）・86%（走り 4: 12.63／14.69）を占める。2 本の差（6.35 ポイント）もほぼこの 2 区分の差（`tick_fixed` +2.28・`task_pool` +3.55）で、ほかの区分は 2 本でほぼ同じ。tick の回数（120 回/秒）と 1 回の所要の中央値（502・517µs）は 2 本で同じなので、差は tick の 1 回あたりのサイクル（p95 の裾と `task_pool` のワーカーの起床の費用）にある。
- `apply`・`compose`・`present` は壁時計の所要の和で、`tick_fixed` からだけ引いている（tick の中で回る・`tools/perf/README.md` §18）。

### 「そのほか」の割合（要件 3.4・前提 A5）

`other` は `areka.exe` の CPU（`perf(process)`）の 1.44%（走り 2）と 1.67%（走り 4）で、25% の線よりずっと下。段③（関数別）で割る必要はない。

### 印の費用（要件 3.5）

| 比べ方 | 値 | 出どころ |
|---|---|---|
| 走り 2 − 印なし 2 本の平均 | −0.14 ポイント（9.51% − 9.65%） | `b61-marks-1\breakdown.txt` の `marks_cost_pct` |
| 走り 4 − 印なし 2 本の平均 | +5.57 ポイント（15.22% − 9.65%） | `b61-marks-2\breakdown.txt` の `marks_cost_pct` |
| 印あり 2 本の平均 − 印なし 2 本の平均 | **+2.72 ポイント**（12.37% − 9.65%） | 上の 4 本の `cpu.csv` の定常の平均 |

- 1 本ずつの組では印の費用は読めない。走りどうしのぶれ（印なしの 2 本で 2.34 ポイント、印ありの 2 本で 5.71 ポイント）が、印の費用の大きさと同じかそれより大きいため。−0.14 と +5.57 は同じ量の 2 つの読みで、符号まで違う。
- そのため、平均どうしの +2.72 ポイントを印の費用の見立てとして書く。ただしこれもぶれの幅の中にあり、印が CPU を 2.72 ポイント上げたとは言い切れない。上限は置かない（要件 3.5）。
- 同じ理由で `logging`（行の数の差で印の費用を割る内数）は、走り 2 で −0.18、走り 4 で 7.58 と出て読めない。行の数は印ありで 11.67・11.29 行/秒。
- 待機の CPU の合否は印を出さない走りで取る（要件 3.5・9）。

### 面 1002

（タスク 6.2 で埋める）

## 4. 刻みを省く門の採否の根拠

刻みを省く門（候補 F1）が省くのは「表示に変化の無い回の tick」で、`tick_fixed` と、tick ごとに起こされる `task_pool` に効く見込み。SERIKO の刻み（`seriko`）は門の外で回る。要件 11.3 に従い、2 つを分けて書く。

| 区分 | 走り 2 `b61-marks-1` | 走り 4 `b61-marks-2` | 2 本の平均 | `perf(process)` に占める割合（走り 2／4） | 回数 | 1 回の所要 p50／p95 |
|---|---|---|---|---|---|---|
| `tick_fixed`（ECS の tick の固定費） | 3.86% | 6.14% | 5.00% | 46%／42% | 120 回/秒（画面の更新周期 120Hz と同じ） | 502／1,795µs・517／1,662µs |
| `seriko`（SERIKO のコマ送りと刻み） | 0.54% | 0.60% | 0.57% | 6.5%／4.1% | 62.5 回/秒（16ms の固定の刻み） | 24／72µs・23／68µs |
| 参考: `task_pool`（tick ごとのワーカー） | 2.94% | 6.49% | 4.72% | 35%／44% | 840 回/秒（tick × 7 本の係の上限） | 無し（スレッドの区分） |

- 出どころは各フォルダの `breakdown.txt`（呼び方は節 3）。
- 読み: `tick_fixed` は `seriko` の約 9 倍（平均 5.00% と 0.57%）。`tick_fixed`＋`task_pool` は 2 本の平均で 9.72%＝`perf(process)` の 84%。`seriko` は 1 回の所要が小さく（p50 24µs）、刻みの回数（62.5 回/秒）が要の費用で、門では減らない。
- 採否はここでは決めない。直しの選びは改善ループ（タスク 7）が `breakdown.txt` の大きい区分から行う。

## 5. WorkingSet の内訳

### テクスチャが WorkingSet に数えられるか（研究の残り）

結論: **数えられていない**。CPU 内蔵の GPU（Intel Core Ultra 9 185H の内蔵 GPU）の共有のメモリにある D3D の資源（`procs.csv` の `gpu_shared_bytes`＝`\GPU Process Memory(pid_*)\Shared Usage`）は、areka の `working_set_bytes` に入っていない。`gpu_dedicated_bytes` は 4 本とも 0。

根拠（各フォルダの `procs.csv` の areka の行・15 秒刻みの採取を並べた）:

GPU の共有のメモリだけが減り、WorkingSet は平らなままの区間:

| 走り | 時刻（UTC） | `gpu_shared_bytes` の変化 | 同じ時の `working_set_bytes` の変化 |
|---|---|---|---|
| 1 `b61-nomarks-1` | 08:06:46→08:08:46 | 187.1→124.2 MB（−62.9 MB） | 271.7→272.9 MB（+1.2 MB） |
| 2 `b61-marks-1` | 08:16:04→08:16:49 | 225.8→151.0 MB（−74.8 MB） | 297.8→298.6 MB（+0.8 MB） |
| 4 `b61-marks-2` | 08:33:30→08:34:45 | 192.7→151.8 MB（−40.9 MB） | 271.0→273.3 MB（+2.3 MB） |

3 つがそろって増えた段（1 刻み）:

| 走り | 時刻（UTC） | `working_set_bytes` | `private_bytes` | `gpu_shared_bytes` |
|---|---|---|---|---|
| 1 `b61-nomarks-1` | 08:04:01→08:04:16 | 243.8→271.1 MB（+27.3） | 212.1→239.4 MB（+27.3） | 160.3→189.8 MB（+29.5） |
| 2 `b61-marks-1` | 08:15:49→08:16:04 | 270.6→297.8 MB（+27.2） | 238.8→266.0 MB（+27.2） | 192.3→225.8 MB（+33.5） |
| 4 `b61-marks-2` | 08:31:15→08:31:30 | 244.4→271.8 MB（+27.4） | 213.0→240.3 MB（+27.3） | 166.2→198.9 MB（+32.7） |

- 相関の出し方: 各 `procs.csv` の areka の行の最後の 24 行（`breakdown.txt` の `ws … rows=24` と同じ定常の窓）を MB に直し、隣り合う 2 行の差（23 個）どうしの Pearson の相関を取った。起動の直後の採取（`gpu_shared_bytes`＝0）は窓の外で、入れていない。
- `gpu_shared_bytes` の差と `working_set_bytes` の差の相関は +0.43（走り 1）・+0.42（走り 2）・−0.00（走り 3）・+0.55（走り 4）。`private_bytes` の差との相関もほぼ同じ（+0.44・+0.43・−0.02・+0.56）。
- 正の相関は、上の「3 つがそろって増えた段」の 1 刻みから来ている。段のある走り 1・2・4 からその 1 刻みを除くと、相関は +0.32・+0.07・−0.38 に落ちる（段の無い走り 3 は −0.00 のまま）。
- 段でテクスチャが WorkingSet に入ったのではない、と読む根拠は 2 つ。(1) 段では WorkingSet と private が同じだけ（27.2〜27.4 MB）増える。WorkingSet の差と private の差の相関は 4 本とも +0.995 以上で、段は areka の private のメモリの増えとして説明がつく。(2) 段の後、GPU の共有のメモリだけが 40.9〜74.8 MB 減り、WorkingSet は平らなまま（上の 1 つめの表。走り 2 の区間は段の直後の 08:16:04 から始め、段を含まない）。テクスチャが WorkingSet に入っているなら、この減りが WorkingSet にも出るはず。
- 一方で `working_set_bytes` − `private_bytes` は 4 本とも 31.5〜31.9 MB でほぼ一定（269.62−237.68・283.57−251.85・277.20−245.44・268.86−237.33）。WorkingSet は、プロセスの private のメモリと共有の写像（DLL など）約 32 MB でできている。
- これを受けて、道具（`idle-breakdown.py`）の `ws area=other` と `ws companion=… other_mb` はテクスチャの見積もりを引かない（定数 `TEXTURES_IN_WORKING_SET = False`）。設計の「そのほか ＝ `working_set_bytes` − 上の 2 つ（テクスチャが WorkingSet に入る分だけ）」の、入る分が 0 の場合。下の表の「そのほか」は道具の出力そのまま。

### 区分ごとの値（emo2・印を出す 2 本）

出どころ: 各フォルダの `breakdown.txt` の `ws` の行（呼び方は節 3）と `procs.csv`。

| 区分 | 走り 2 `b61-marks-1` | 走り 4 `b61-marks-2` | WorkingSet に入るか |
|---|---|---|---|
| 描画面と入れ物のテクスチャ（見積もり） | 15.45 MB | 11.17 MB | 入らない |
| 描画面と入れ物のテクスチャ（実測・`gpu_dedicated`＋`gpu_shared` の平均） | 178.30 MB | 175.33 MB | 入らない（上の根拠） |
| 画像の覚え（見積もり・合成メモ 3 × 最大の描画面 × 4 B・前提 A7） | 9.57 MB | 6.15 MB | 見積もりだけ（実測なし） |
| そのほか（`working_set_bytes` − 画像の覚え） | 274.00 MB | 262.71 MB | 入る |
| `working_set_bytes`（定常の平均） | 283.57 MB | 268.86 MB | — |
| `private_bytes`（定常の平均） | 251.85 MB | 237.33 MB | — |
| 参考: 道具の `ws area=other`（上の「そのほか」と同じ値） | 274.00 MB | 262.71 MB | — |

- テクスチャの見積もり（11〜15 MB）と実測（175〜178 MB）は 10 倍以上違う。見積もりは描画面ごとの `surface_area` の最後の値から出しており、atlas・復号した画像・動く絵のコマ・D2D と WUC の内部の資源は入らない（前提 A7）。見積もりの 2 本の差は、走りの終わりの `surface_area` の違い。
- 印を出さない 2 本は `wintf::damage` の行が無いので見積もりが 0 になる。WorkingSet の実測は 269.62 MB（走り 1）・277.20 MB（走り 3）、GPU の共有のメモリは 172.09 MB・198.35 MB（各 `breakdown.txt`）。

### SSP との差

| 走り | areka の WorkingSet | SSP の WorkingSet | 差 | 差のうち画像の覚え（見積もり） | 差のうちそのほか | 差のうちテクスチャ |
|---|---|---|---|---|---|---|
| 2 `b61-marks-1` | 283.57 MB | 79.25 MB | 204.32 MB | 9.57 MB | 194.75 MB | 0 MB（WorkingSet の外） |
| 4 `b61-marks-2` | 268.86 MB | 78.30 MB | 190.56 MB | 6.15 MB | 184.41 MB | 0 MB（WorkingSet の外） |
| 1 `b61-nomarks-1` | 269.62 MB | 81.76 MB | 187.86 MB | — | — | — |
| 3 `b61-nomarks-2` | 277.20 MB | 79.29 MB | 197.91 MB | — | — | — |

- 差・画像の覚え・そのほかは各 `breakdown.txt` の `ws companion=ssp` の行の `diff_mb`・`image_cache_mb`・`other_mb`。
- 差の大部分（184〜195 MB）は WorkingSet の「そのほか」＝areka のプロセスの private のメモリ。テクスチャは WorkingSet の外に別に 172〜198 MB ある（SSP の `gpu_shared_bytes`・`gpu_dedicated_bytes` は 4 本とも 0）。

### 増え続けていないことの確かめ（要件 5.4・前提 A9）

| 走り | 傾き（MB/分） | 最大 − 最小 | `growing` |
|---|---|---|---|
| 1 `b61-nomarks-1` | 2.661 | 30.91 MB | yes |
| 2 `b61-marks-1` | 7.346 | 30.82 MB | yes |
| 3 `b61-nomarks-2` | 1.454 | 8.28 MB | yes |
| 4 `b61-marks-2` | 3.455 | 29.45 MB | yes |

- 4 本とも傾きが 0.1 MB/分の線を超え、「増え続けていない」とは言えない。出どころは各 `breakdown.txt` の `ws slope_mb_per_min` の行。
- 形は一様な増えではなく段で、`procs.csv` では 1 刻みで約 28 MB 増えて、その後は平らに戻る（走り 2 の 08:15:49→08:16:04 は 270.6→297.8 MB、その後 298.6〜300.4 MB）。7 分の走りでは、この段が続くのか止まるのかは分からない。

### 目標と直し

WorkingSet には目標の値を置かない。本 spec では WorkingSet を縮める直しをしない（要件 5.5）。上の数は内訳の記録だけで、増えの段（傾き 1.45〜7.35 MB/分）も本 spec では直さない。

### 面 1002

（タスク 6.2 で埋める）

## 6. 改善ループの各周

（後のタスクで埋める）

## 7. 件 2

（後のタスクで埋める）

## 8. 完了の確かめ

（後のタスクで埋める）

## 9. 引き取った範囲

（後のタスクで埋める）

## 10. 未解決の点

（後のタスクで埋める）
