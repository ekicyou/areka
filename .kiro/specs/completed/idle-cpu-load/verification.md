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

### 直す前（面 1002・ぱすた・release・`short`・SSP のぱすたの面 1002 と同時）

| 走り | 出力先 | 印 | 始まり（UTC） | SSP のゴースト（起動中の数） | SSP の面（始め→終わり・`procs.csv` の `surface`） | areka の面（`run.log`） | 機械ぜんたいの CPU | precheck | 扱い |
|---|---|---|---|---|---|---|---|---|---|
| 1 | `target\perf\idle-cpu-load\b62-1002-nomarks-1` | なし（`marks-off`） | 2026-12-05T08:53:22Z | 窓際のぱすたさん（1 体） | 1002→1000（28 行のうち 08:53:26〜08:54:12 の 4 行が 1002、08:54:27 から終わりまで 1000） | 08:53:31 から 1002 | 9.88% | ok | **SSP の側は無効**（参考に残す） |
| 2 | `target\perf\idle-cpu-load\b62-1002-nomarks-2` | なし（`marks-off`） | 2026-12-05T09:03:40Z | 窓際のぱすたさん（1 体） | 1002→1002（28 行すべて 1002） | 09:03:49 から 1002 | 8.69% | ok | 有効 |
| 3 | `target\perf\idle-cpu-load\b62-1002-marks-1` | あり（`marks-on`） | 2026-12-05T09:12:58Z | 窓際のぱすたさん（1 体） | 1002→1002（28 行すべて 1002） | 09:13:06 から 1002 | 6.62% | ok | 有効 |

- 対として使うのは走り 2（印なし）と走り 3（印あり）。
- 走り 1 の SSP の側が無効な理由: 定常の窓（08:54:25 から）のあいだ、SSP はずっと面 1000 だった（`run-meta.txt` の `companion_ssp_surface_end = 1000`）。SSP のぱすたが話して面を替えたため。SSP のぱすたの記憶 `C:\wintools\ssp\ghost\pasta-in-windows\ghost\master\profile\pasta\save\save.toml` で `pasta_talk_interval_min = 60`・`pasta_talk_interval_max = 90` になっていて（`pasta.toml` の `talk_interval_min = 180`・`talk_interval_max = 300` より短い）、60〜90 秒ごとに話していた。走り 1 では自動トークを止めていなかった。areka の側は、窓のあいだずっと面 1002 でトークも無かったので、areka の数は参考に残す。
- areka の面は、起動のトークで 1000→1001→1002 と替わり、1002 になった後の面 0（`TargetId(0)`）の `apply(ShowSurface)` の行は、終わりまで `surface_id=1002` だけ（3 本とも。動く絵のコマ替えごとに DEBUG の行が続き、1002 になった時からの行は走り 1・2・3 で 5,916・5,919・5,920 行）。どの走りでも、areka の面は areka の MCP で送らずに 1002 になっていた。トークの始まりの行（`event="steady_talk"`）も 3 本とも 0 件。

3 本に共通の条件（各走りの `run-meta.txt` の `[対象]`・`[ソース]`・`[conditions]`）:

| 項目 | 値 |
|---|---|
| 版 | release（`target\release\areka.exe`・`exe_sha256` `55022BB6B570F2353D93A21750C4FDC93870BBF29521512113657EF4BC5F0C94`。emo2 の 4 本と同じ実行体） |
| コミット | `f96ede7c7255c6c63a30d2f5721d65dd0ce65900`（`git_dirty_files = 0`）。`217219ed0` からの違いは spec の文書と `tools/perf/idle-breakdown.py` とその見本だけで、areka のコードは同じ |
| 32bit SHIORI ヘルパ | `target\release\areka-shiori-host.x86.exe`・`shiori_helper_present = True`。CPU は 3 本とも全部の採取で 0.0% |
| ゴーストと面 | ぱすた（`target\nar-samples\manual\pasta-in-windows\ghost\pasta-in-windows`・バルーン `…\ghost\pasta-in-windows\balloon\pasta_tategaki`）・面 1002 |
| 検体 | `pasta-in-windows.nar`・sha256 `28bcac1811a487d00031ea162f91be79dcf61512b8c3649ef1a93318d80a9f12`・3,412,031 バイト。`pwsh -NoProfile -File <W>\tools\sample-fetch.ps1` で取り寄せた（置き場の書庫は古い `49df1114…3ea1` だったので取り直した）。`cargo run -q --locked -p sample-ghost-kit --bin nar-sample-path -- pasta-in-windows` で `target\nar-samples\manual\pasta-in-windows` に開いた |
| `pasta.dll` | areka と SSP の両方 `5f43f6931a904011da7e2ac2e3fe1a0fde30623cd316d244835f9f38823c9bc7`（同じ・各 `run-meta.txt` の `sample_pasta_dll_sha256`） |
| SSP のぱすたの更新 | 着手の時の SSP の `C:\wintools\ssp\ghost\pasta-in-windows\ghost\master\pasta.dll` は `917b68b5be91cb97a225eda4b3a1dc8e78819f5e6b9ebe0e718a0693f5b87943`（古い版）。SSP が止まっていることを確かめてから、検体のゴーストのフォルダを `robocopy <検体の根> C:\wintools\ssp\ghost\pasta-in-windows /E /XD balloon profile` で上書きした（87 ファイル）。同梱のバルーンは `robocopy <検体の根>\balloon\pasta_tategaki C:\wintools\ssp\balloon\pasta_tategaki /E` で写した（20 ファイル）。写した後の `pasta.dll` は `5f43f693…c9bc7`（検体と同じ）で、もう 1 度 `robocopy … /L` をかけると差は 0。SSP の記憶（`profile`）は残した |
| 合成の色空間 | `U8` |
| SSP | 2.9.42（`2, 9, 42, 3000`）・`C:\wintools\ssp\ssp.exe`・ゴーストは窓際のぱすたさん（フォルダ `pasta-in-windows`）だけ |
| 画面 | 更新周期 120Hz・拡大率 200% |
| 静かさ | `-AutoQuiet -Goal idle-cpu-load`、3 本とも 1 回目で QUIET（各フォルダの `quiet-before.txt`） |

SSP の扱い（3 本とも）: SSP を起こすと、えも？？の 1 体で起きた。そこで、SSP の MCP の `sakurascript` でえも？？へ `\![change,ghost,窓際のぱすたさん]\e` を送ってぱすたへ替え、`get_active_ghost_list` が窓際のぱすたさんの 1 体だけであることを確かめた。続けて `\0\s[1002]\e` を送り、`get_property` の `activeghostlist.index(0).scope(0).surface.num` が 1002 を返すことを確かめた。30 秒置いてから始めた。終わった後は、`\![change,ghost,えも？？]\e` でえも？？へ戻し、`\-` を送って SSP を終わらせ、プロセスが消えたことを確かめた。起動中の数（1 体）は `target\` の下のどのファイルにも残っておらず、根拠はこの `get_active_ghost_list` の確かめだけ。

自動トークの止め方（走り 2・3）: ぱすたの自動トークの一時停止を使った。この停止は時報も止め、記憶には書かれない（SSP を終わらせると解ける）ので、戻すものは無い。

- SSP: ぱすたへ替えた後、`get_property` の `baseware.name` が `SSP` であることを確かめてから、SSP の MCP の `raise_event` で `OnPastaCallFunction`（Reference0 = `自動トーク停止`）を送った。答えは「the ghost returned no script」で、`get_log`（error）に新しい行は出なかった。その後に `\0\s[1002]\e` を送り、`get_status` が空（talking・scriptbusy が無い）になってから 30 秒置いて始めた。
- areka: `run.log` に起動のトークの終わり（`event="steady_talk_done"`）が出た後、areka の MCP の `get_property` で `baseware.name` が `areka` であることを確かめてから、areka の MCP の `raise_event` で同じイベントを送った（答えは同じく no script）。走り 1 の areka はトークしなかったが、念のため送った。
- 効いたことの確かめ: 走り 2・3 では、SSP の `surface` の欄が 28 行すべて 1002 で、areka の `run.log` にトークの始まりの行が無い。
- 代わりの手（`OnPastaSetSaveVariable` で `pasta_talk_interval_min`・`_max` を 3600 にして SHIORI を読み直す）は使っていない。SSP のぱすたの記憶の 60・90 は変えていない。

道具の呼び方（印を出さない走り。印を出す走り 3 は末尾に `-RustLogExtra` を足す）:

```powershell
pwsh -NoProfile -File tools/perf/invoke-perf-run.ps1 -Profile short -Build release `
    -GhostRoot <W>\target\nar-samples\manual\pasta-in-windows\ghost\pasta-in-windows `
    -BalloonRoot <W>\target\nar-samples\manual\pasta-in-windows\ghost\pasta-in-windows\balloon\pasta_tategaki `
    -OutDir <W>\target\perf\idle-cpu-load\<走り> -AutoQuiet -Goal idle-cpu-load `
    -Companions ssp -CompanionGhost pasta-in-windows -CompanionSurface 1002 `
    [-RustLogExtra 'wintf::tick=debug,areka::perf=debug,wintf::damage=debug,wintf::cost=debug,areka_seriko::cost=debug']
```

- 起こした PowerShell では、利用者の環境変数 `PASTA_DEBUG` を消してから SSP と道具を起こした（`doc/pasta-real-run.md` の 2 節）。
- `RUST_LOG` は emo2 の走りと同じ（走り 3 の `env_RUST_LOG` は `info,areka_emo_present=debug,wintf::tick=debug,areka::perf=debug,wintf::damage=debug,wintf::cost=debug,areka_seriko::cost=debug`）。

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

### 面 1002（SSP のぱすたの面 1002 と同時）

出どころ: areka の CPU は `python tools/perf/judge-perf.py <走り>\run.log <走り>\cpu.csv --mode baseline --build release`（出力を各フォルダの `judge-baseline.txt` に残した）の「[10] CPU 時系列」の「定常状態」（⑷a の値）と、`python tools/perf/idle-breakdown.py run <走り>`（各フォルダの `breakdown.txt` の `cpu_csv_*`。同じ窓の同じ値を小数 2 桁で出す）。SSP の CPU と WorkingSet と areka の WorkingSet は同じ `breakdown.txt` の `companion=ssp`・`ws total_mb`。⑴ は使わない（系列が emo2 の面に決まっているため・要件 2.5）。面 1002 の数は記録だけで、合否には使わない（要件 9.5）。

| 走り | areka の定常の平均（⑷a の値） | p50 | p95 | 最大 | SSP の定常の平均 | SSP の p50 | SSP の最大 | areka の WorkingSet | SSP の WorkingSet |
|---|---|---|---|---|---|---|---|---|---|
| 2 `b62-1002-nomarks-2`（印なし） | **13.91%** | 13.99% | 23.27% | 24.88% | **5.63%** | 6.22% | 9.33% | 258.64 MB | 90.96 MB |
| 3 `b62-1002-marks-1`（印あり） | 14.64% | 12.45% | 23.30% | 27.98% | 4.53% | 3.11% | 9.32% | 259.14 MB | 90.35 MB |
| 2 本の平均 | 14.28% | | | | 5.08% | | | 258.89 MB | 90.66 MB |
| 参考: 1 `b62-1002-nomarks-1`（印なし・SSP の側は無効） | 18.96% | 18.64% | 30.87% | 32.65% | 6.80%（面 1000） | 6.21% | 15.55% | 258.75 MB | 91.70 MB（面 1000） |

- 定常の窓は `judge-perf.py` の定常（最初の perf の行＋60 秒から）で、各 n=24 の採取（15 秒刻み）。
- 走り 2 の定常の窓を 4 等分した平均（`judge-baseline.txt` の「窓別平均」）は 18.65%→16.81%→11.66%→8.55% と下がった。
- 印を出さない走りは走り 2 の 1 本だけ（走り 1 は SSP の側が無効）。走り 1 と走り 2 の areka は、同じ実行体・同じ面 1002 で 18.96% と 13.91%（差 5.05 ポイント）。emo2 の走りどうしのぶれ（節 2「走りごとのぶれ」）と同じく、1 本の値の幅は大きい。

### 面 1002 の brief の数との並び

| | brief（2026-10-31・SSP 2.9.26・完了 `animated-surface-log-flood`） | 今回（`f96ede7c7`・走り 2／走り 3） |
|---|---|---|
| areka の CPU | 中央値 15.4%（直した後の 2 本・最大 30.0%。直す前は中央値 15.9%） | 平均 13.91%・中央値 13.99%（走り 2）／平均 14.64%・中央値 12.45%（走り 3） |
| areka の WorkingSet | 176 MB | 258.64 MB／259.14 MB |
| SSP の面 1002 の CPU | 中央値 5.6%（最大 7.2%） | 平均 5.63%・中央値 6.22%（走り 2）／平均 4.53%・中央値 3.11%（走り 3） |
| SSP の WorkingSet | 94 MB | 90.96 MB／90.35 MB |
| CPU の比（areka ÷ SSP） | 約 2.75 倍（15.4 ÷ 5.6） | 約 2.47 倍（走り 2）・約 3.23 倍（走り 3）・2 本の平均どうしで約 2.81 倍（14.28 ÷ 5.08） |
| WorkingSet の比 | 約 1.87 倍（176 ÷ 94） | 約 2.84 倍（258.64 ÷ 90.96） |

- 数え方が違う。brief は 5 秒ごとの値の中央値（`health.csv`）、今回は 15 秒ごとの `Get-Counter` の値で、⑷a の値は平均。中央値どうしで並べても、areka は 15.4% と 13.99%・12.45%。
- CPU は SSP の約 3 倍のまま。WorkingSet は brief の 176 MB から 259 MB へ約 83 MB 増え、SSP との比は約 2.8 倍に広がった。増えた理由はこのタスクでは調べていない（WorkingSet を縮める直しはしない・要件 5.5）。内訳は節 5。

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

出どころ: `python tools/perf/idle-breakdown.py run <W>\target\perf\idle-cpu-load\b62-1002-marks-1 --marks-off <W>\target\perf\idle-cpu-load\b62-1002-nomarks-2`（`b62-1002-marks-1\breakdown.txt`）。CPU は定常の窓（300 秒）の 1 コアに対する %。印を出す走りは走り 3 の 1 本だけ。

| 区分（語） | 走り 3 `b62-1002-marks-1` cpu_pct | `perf(process)` に占める割合 | 回数（/秒） | 1 回の所要 p50／p95 | 参考: emo2 の 2 本の平均（節 3） |
|---|---|---|---|---|---|
| `tick_fixed` | 5.32 | 32.0% | 119.94 | 499／2,911µs | 5.00 |
| `task_pool` | 6.05 | 36.4% | 839.61（起床の上限） | 無し（スレッドの区分・前提 A4） | 4.72 |
| `apply` | 1.80 | 10.8% | 14.29 | 1,276／2,994µs | 0.05 |
| `compose` | 0.30 | 1.8% | 14.29 | 204／271µs | 0.03 |
| `present` | 0.34 | 2.0% | 14.29 | 226／324µs | 0.06 |
| `ui_outside_tick` | 1.19 | 7.2% | —（差し引き） | — | 0.62 |
| `clickthrough` | 0.32 | 1.9% | 119.62 | 9／15µs | 0.28 |
| `seriko` | 0.72 | 4.3% | 62.53 | 35／67µs | 0.57 |
| `logging`（内数・和に足さない） | 1.79 | — | 48.09 行 | — | 読めない |
| `other`（そのほか） | 0.58 | 3.5% | — | — | 0.18 |
| 区分の和（`logging` を除く） | 16.05 | | | | 11.33 |
| `perf(process)` | 16.63 | | | | 11.52 |
| `cpu.csv` の定常の平均 | 14.64 | | | | 12.37 |

- 割合は各区分の cpu_pct ÷ `perf(process)` 16.63。区分の和と `perf(process)` の差は `other` の 0.58。`other` の内訳は `unregistered_rest` 0.55・`actor:ghost-dispatcher` 0.03・`perf_report` 0.01・ほか 0.00。
- 読み: `tick_fixed` と `task_pool` の 2 区分で 11.37%＝`perf(process)` の 68%。面 1002 でも、emo2 と同じく tick の固定費とプールのワーカーが大部分を占める。面 1002 に特有の分は、動く WebP のコマ替え（14.29 回/秒）ごとに回る `apply`・`compose`・`present` の和 2.44%（15%）。`ui_outside_tick` も emo2 の約 2 倍（1.19 と 0.62）。
- brief の「表示の適用が説明できるのは 1 コアの約 3%」は、今回の `apply` で 1.80%（1 回の p50 1,276µs × 14.29 回/秒）。
- `apply`・`compose`・`present` は壁時計の所要の和で、`tick_fixed` からだけ引いている（`tools/perf/README.md` §18）。
- 印を出さない走り 2 の `breakdown.txt` は、印の行が無いので `apply` のほかの区分が出ない。`perf(apply_show)` の行は印なしでも出るので、`apply` だけが 2.13%（14.28 回/秒・p50 1,315µs・p95 3,022µs）と出る。走り 3 は 1.80%。

#### 「そのほか」の割合と印の費用（面 1002）

- `other` は `perf(process)` の 3.50%（`breakdown.txt` の `share_pct`）。25% の線よりずっと下で、段③は要らない（要件 3.4・前提 A5）。
- 印の費用は `marks_cost_pct = 0.72` ポイント（走り 3 の 14.64% − 走り 2 の 13.91%・`breakdown.txt` の `marks_off_cpu_mean_pct`）。印あり・印なしが 1 本ずつの組なので、emo2 と同じ理由（走りどうしのぶれが同じかそれより大きい）で読めない。同じく、この差から割る `logging` の 1.79%（行は 48.09 行/秒）も読めない。上限は置かない（要件 3.5）。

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

出どころ: 各フォルダの `breakdown.txt` の `ws` の行（呼び方は節 2・節 3）と `procs.csv`。テクスチャを WorkingSet に数えない扱い（`TEXTURES_IN_WORKING_SET = False`）は上の emo2 の根拠のまま。

| 区分 | 走り 3 `b62-1002-marks-1` | 走り 2 `b62-1002-nomarks-2`（印なし） | WorkingSet に入るか |
|---|---|---|---|
| 描画面と入れ物のテクスチャ（見積もり） | 26.56 MB | 0（`wintf::damage` の行が無い） | 入らない |
| 描画面と入れ物のテクスチャ（実測・`gpu_dedicated`＋`gpu_shared` の平均） | 195.93 MB | 193.95 MB | 入らない |
| 画像の覚え（見積もり・前提 A7） | 17.35 MB | 0（同上） | 見積もりだけ |
| そのほか（`working_set_bytes` − 画像の覚え） | 241.79 MB | 258.64 MB | 入る |
| `working_set_bytes`（定常の平均） | 259.14 MB | 258.64 MB | — |
| `private_bytes`（定常の平均） | 226.83 MB | 225.89 MB | — |

- `gpu_dedicated_bytes` は areka・SSP とも 2 本で 0、SSP の `gpu_shared_bytes` も 0。
- テクスチャの見積もり（26.56 MB）は emo2（11〜15 MB）の約 2 倍、画像の覚え（17.35 MB）は emo2（6〜10 MB）の約 2 倍。実測のテクスチャ（194〜196 MB）は emo2（175〜178 MB）より約 20 MB 多い。
- `working_set_bytes` − `private_bytes` は 32.31 MB（走り 3）・32.75 MB（走り 2）で、emo2 と同じく共有の写像の約 32 MB。

#### SSP との差（面 1002）

| 走り | areka の WorkingSet | SSP の WorkingSet | 差 | 差のうち画像の覚え（見積もり） | 差のうちそのほか | 差のうちテクスチャ |
|---|---|---|---|---|---|---|
| 3 `b62-1002-marks-1` | 259.14 MB | 90.35 MB | 168.79 MB | 17.35 MB | 151.45 MB | 0 MB（WorkingSet の外。道具の `textures_mb=26.56` は見積もりで、差から引いていない） |
| 2 `b62-1002-nomarks-2` | 258.64 MB | 90.96 MB | 167.68 MB | — | 167.68 MB | 0 MB（WorkingSet の外） |
| 参考: 1 `b62-1002-nomarks-1`（SSP は面 1000） | 258.75 MB | 91.70 MB | 167.05 MB | — | 167.05 MB | 0 MB |

- 差・画像の覚え・そのほかは各 `breakdown.txt` の `ws companion=ssp` の行の `diff_mb`・`image_cache_mb`・`other_mb`。
- 差の大部分（151〜168 MB）は WorkingSet の「そのほか」＝areka のプロセスの private のメモリ。テクスチャは WorkingSet の外に、別に 194〜196 MB ある。
- brief の差（176 MB と 94 MB＝82 MB）から、今回は約 168 MB に広がった。広がりはほぼ areka の側（176→259 MB）で、SSP は 94→約 91 MB。

#### 増え続けていないことの確かめ（面 1002）

| 走り | 傾き（MB/分） | 最大 − 最小 | `growing` | 定常の窓の WorkingSet の最小〜最大（`procs.csv`） |
|---|---|---|---|---|
| 2 `b62-1002-nomarks-2` | 0.332 | 1.78 MB | yes | 257.71〜259.49 MB |
| 3 `b62-1002-marks-1` | 0.332 | 1.80 MB | yes | 258.20〜260.01 MB |
| 参考: 1 `b62-1002-nomarks-1` | 0.343 | 1.75 MB | yes | — |

- 3 本とも傾きが 0.1 MB/分の線を超え、「増え続けていない」とは言えない（`breakdown.txt` の `ws slope_mb_per_min`）。ただし定常の窓の中の幅は 1.8 MB 以下で、emo2 の走りに出た約 28 MB の段は無い。
- WorkingSet には目標の値を置かず、本 spec では縮める直しをしない（要件 5.5）。

## 6. 改善ループの各周

台帳は `.kiro/specs/idle-cpu-load/loop-ledger.md`（走行トークン `46098416`）。走りの出力は `target\perf-loop\idle-cpu-load\` の下（目標の `out_root`）。

### ループの前に決めたこと

#### ⑴ の窓 C（判定式の直し・`judge-perf.py` 0.5.0 → 0.6.0）

決め: **窓 C を直す**（判定のたびに `idle-breakdown.py gaps` の `held_by` で確かめ直す回り道は取らない）。

- 最初に効く所: BASELINE の 2 本の ⑴ の p95 が、FINAL で「直す前より悪くない」を比べる相手になる（要件 9.4）。周ごとの採否でも、`perf-compare.py` の副指標 `frame_interval_p95_ms` が A と B の 4 本で比べられる。0.5.0 のままだと、節 7 のとおりトークとの重なりしだいで p95 が 166〜169ms と 692ms の間を跳ぶので、BASELINE を取る前に直した。
- 直した形: 窓 C に条件 5「a の時点で、同じ scope の推定活性アニメ本数が 1 以上」を足した。アニメが bind で止められた所や、末尾残留で 1 巡を終えた最後のコマを a とする間隔（＝次の bind の適用までの空白）は、a の時点でアニメが走っていないので落ちる。区間の始め a で見るので、停止の記録が最後のコマの適用より先に出ても、遅れた最後のコマの間隔は落ちない。
- 確かめ:
  - 自己較正に 2 本の検体を足した。`P17_gap_after_animation_stopped`（0.5.0 は p95 2,828ms で不合格〔1〕・0.6.0 は 150ms で合格〔0〕）と `P18_late_last_frame_after_tail`（遅れた最後のコマ 250ms が残って両方とも不合格〔1〕。停止を区間の終わりに使う誤った直しなら合格に化ける）。`python tools/perf/judge-perf.py --selftest` は 48 件すべて期待どおり。
  - 節 1 の 4 本を 0.6.0 で判定し直した（`python tools/perf/judge-perf.py <走り>\run.log <走り>\cpu.csv --mode verdict --build release`）。条件 5 が落としたのは 172.5ms を超えた間隔ちょうど（節 7 の 3・3・5・4 本）で、サイクルの内側の間隔は 1 本も落ちなかった。

| 走り | 0.5.0 の ⑴（節 2） | 0.6.0 の ⑴ | 0.6.0 の最大 |
|---|---|---|---|
| 1 `b61-nomarks-1` | 166.599ms（132 本） | 161.494ms（129 本） | 166.886ms |
| 3 `b61-nomarks-2` | 169.599ms（98 本） | 168.866ms（95 本） | 170.347ms |
| 2 `b61-marks-1` | 692.732ms（91 本） | 166.006ms（86 本） | 166.785ms |
| 4 `b61-marks-2` | 169.022ms（115 本） | 168.687ms（111 本） | 169.331ms |

- 版を上げたので、目標の定義 `goals/idle-cpu-load.toml`・`goals/draw-load-parity.toml` の `judge_version` と `.goal.md` の文、`perf-compare.py` の検体（`fixtures-loop/compare/`）の版の字を 0.6.0 にそろえた。`tools/perf/README.md` の窓 C の節に条件 5 を書いた。

#### 直しの選びの順（開発者の指示・2026-12-05）

開発者の言葉（進行役から受けた）:「tick自身は１秒に120回、これは仕方ないと思ってるのです。ただ、何もしない1tickが重すぎるのか？何もしないときのtickを軽くするのが本筋かと。」続けて「tickを間引く案もあると思います。ただ、現状、ECSがシステムの根幹にあり、tickが間引かれると問題が出るかもなぁと。。。まずは何もしないときのtickを軽くする方策からですぇ。」

これを受けた選びの順:

1. まず、120Hz の tick を保ったまま、何もしない tick を軽くする（tick ごとの固定の仕事を減らす・仕事の無いプールのワーカーを起こさない・何も変わっていなければ早く戻る）。目安: 実の仕事が約 1.5% 残るとして ⑷a の 3.0% に届くには、`tick_fixed` と `task_pool` を合わせて 1 tick あたり約 125µs（今は約 800µs）。
2. それで ⑷a に届かないときだけ、tick を間引く・飛ばす案（候補 F1 の刻みを省く門を含む）を考える。そのときは、1 tick に 1 回回ることを前提にしている仕組み（時刻・SERIKO の時刻・入力・イベントの流れ）を先に列挙し、それぞれを要件 7 の守りの下で決定論のテストで固め、その分析を台帳に書く。

この順は各周の `perf-analyze` へ渡し、台帳の各周の `reason` にも書く。

#### 机の取り方

開発者の決めで、実機の走り（BASELINE・順位付け・交互の 1 本ずつ・FINAL）は 1 本ごとに静かな机を取り直し、走りのたびに SSP を起こして emo2（えも？？）だけにし、30 秒置いて走らせ、終わったら `\-` で SSP を閉じる。そのために `perf-loop.ps1` に `-OneRun`（新しい走りを 1 本だけ採って 0 で返す・残りは `-Resume -OneRun`）を足した（`perf-loop.selftest3.ps1` の `one-run`）。

#### 期限で FINAL へ（開発者の指示・2026-12-05）

開発者の言葉（進行役から受けた）:「FINALまでの判断を、％から時刻にしますか？３％を切っても切らなくても、明日朝６時を超えたタイミングでFINALに移行してください。朝７時には終わってる感じが良いね。」

決め:

- 2026-12-06 06:00（日本時間）までは、3.0% を切っていても周を続ける（RANK → SELECT → … → 交互の 4 本 → RECORD・選びの順は上のとおり）。
- 06:00 を過ぎた後の最初の相の境で FINAL へ移る（3.0% を満たしているかどうかに関わらない）。FINAL は 07:00 ごろに終えるので、06:20 ごろまでに始める。
- テスト・追随・交互の 4 本（約 70 分）で FINAL の始まりが 06:20 を過ぎる周は始めない（目安: 05:10 より後は新しい交互の測りを始めない）。残りの時間は SELECT・IMPLEMENT・差し戻しの判定が終わる分だけ使うか、早めに FINAL へ行く。
- 移る時点で採っていない変更を抱えていたら採らない。`crates/` を最後に採ったコミットへ `git show HEAD:<パス>` で byte ごと戻し、`verdict: NA`・`reason: deadline` で記録する。
- FINAL は ⑷a と ⑴〜⑶ をスキルの定めどおりに判定する。⑷a が通らなければ、数と残る内訳を付けて `STOPPED reason=deadline` で台帳に登記する（タスク 7 の結果として認められた形）。もう一度周へ戻ることはしない。

道具の直し: 台帳の遷移表に出来事 `deadline` を足した（RANK・SELECT・RECORD → FINAL、変更を抱えた IMPLEMENT・TEST・REMEASURE・DECIDE → RECORD）。FINAL 行の停止理由に `deadline` を足した。自己較正は `fixtures-loop/ledger/transitions`（33 遷移）と `final_line`。スキルに「期限で最終判定へ移るとき」の節を足した。いったん考えた「採った周の印ありの値から印の費用を引いて門と比べる」直しは、この決めに置き換わったので入れていない。

周 2 の RECORD の行き先（`ok` → 周 3 の RANK）は、この決めでも変わらない（期限の前なので周を続ける）。

### 各周

#### 直す前（周 0・BASELINE）

| 走り | 出力先 | areka の CPU（`verdict.txt` の平均＝／`cpu.csv` の定常の平均） | SSP の CPU | areka の WorkingSet | ⑴ の p95（0.6.0） | ⑵／⑶ |
|---|---|---|---|---|---|---|
| release-1（印なし） | `target\perf-loop\idle-cpu-load\baseline-20261205\release-1` | 6.5%／6.48% | 0.58% | 278.13 MB | 161.132ms（89 本） | 合格／合格 |
| release-2（印なし） | `…\baseline-20261205\release-2` | 6.4%／6.42% | 1.75% | 278.31 MB | 161.377ms（114 本） | 合格／合格 |
| rank（印あり・参考） | `…\baseline-20261205\rank` | —／10.95%（`perf(process)` 8.33%） | 1.55% | 278.75 MB | — | — |

- 台帳の `baseline_idle_cpu_pct` は 6.45（2 本の `平均=` の平均）。⑷a（< 3.0%）までの差は 3.45 ポイント。節 2 の 6.1 の印なし 2 本（8.48%・10.82%）より低いが、areka のコードは同じ（実行体の sha は作り直しで違う）。走りどうしのぶれの幅と読む。
- release-2 は、1 回目の採取で走りの前の静かさの確かめが `counter_read_failed`（性能カウンタが読めない）になった。道具の決まりで 1 度だけ採り直し、2 回目で走った（失敗した方は `release-2-FAILED`）。
- 順位付けの走りの内訳（`rank\breakdown.txt`）: `tick_fixed` 3.65%（120 回/秒・1 回の p50 515µs）、`task_pool` 3.22%（840 回起床/秒）、`ui_outside_tick` 0.48%、`seriko` 0.43%、`clickthrough` 0.25%、`other` 0.15%（1.81%）、`apply`＋`compose`＋`present` 0.14%。`tick_fixed`＋`task_pool` で `perf(process)` の 83%。
- 相別（`rank.txt` の段④）: tick 1 回の壁時計の平均は 560.6µs。そのうち多スレッドの実行器で回る 7 本（Update 27.3%・Draw 21.6%・Layout 11.7%・Input 8.1%・FrameFinalize 7.8%・PostLayout 7.0% ほか）が約 84%。

#### 周 1（`TESTS_RED`・戻した）

- 選んだもの: F2（`perf-analyze` の CANDIDATE `stage=thread rank=2 item=compute_pool share=27.5%`）。13 本のスケジュールをすべて UI スレッドの SingleThreadedExecutor で回し、毎 tick の 840 回のワーカーの起床と待ちを無くす。120Hz の tick は保つ（開発者の順 1）。
- 選んだ理由（数）: `task_pool` の 840.01 回/秒は 7 本 × 120Hz にちょうど合い、3.22% を使う。7 本の壁時計は 1 tick あたり約 467µs（全体の 84%）で、単一スレッドの 6 本は約 74µs。
- 選ばなかったもの: UI スレッドの 51.4%（段③が昇格なしで使えず、関数に割れない）、相別の Update・Draw ほか（多スレッドの実行器の配り直しと待ちを含み、係の費用と分けられない。この直しの後に測り直す）、F1 の門（開発者の順 2）、F3〜F7（各 0.5% 以下）。
- 引き取った範囲: `tick-gate-adoption` の持ち物の `crates/wintf/src/ecs/world/mod.rs` のうち、実行器の設定だけ（門の既定と `tick_gate.rs`・`tick_wake.rs` には触らない）。
- 結果: `cargo test -p wintf` は 2,155 本緑。ただし差し戻しの判定（`perf-review`）が REJECTED。書き直したテスト `world_stamps_match_frame_count_under_a_multi_threaded_executor`（`transition_diag_tests.rs`）が同じ絞り込みの 7 回のうち 2 回赤になった。libtest が並べて走らせる別のテストのスレッドが、共有の ComputeTaskPool の上でこのテストの観測の係を走らせ、`from_mirror=2` になる。
- 採否: `TESTS_RED`。スキルの決まり（REJECTED は直さずに記録へ進む）で戻した（`crates/` の 6 ファイルを HEAD の中身へ）。交互の測りは回していないので、CPU の差は無い。台帳の `streak_no_gain` は 1。

#### 周 2（`ADOPTED`・周 1 の再挑戦）

- 選んだもの: 周 1 と同じ F2（13 本のスケジュールをすべて UI スレッドの SingleThreadedExecutor で回す・120Hz の tick は保つ）。周 1 は何も採らず `crates/` は HEAD と同じだったので、順位表は BASELINE の rank を写して使い（`iter-2\rank\REUSED.txt`）、A 側の実行体も周 1 の `bin-A`（HEAD 5c16f634c）を写して使った（`iter-2\bin-A\REUSED.txt`）。
- テストの揺れの直し: 周 1 の揺れの元は、F2 で UI スレッドへ移った `tree_system` が `ComputeTaskPool::scope`（呼んだスレッドも大域の実行器を回す）を呼ぶことだった。libtest の別のテストのスレッドが自分の写し（`from_mirror=2`）を持ったまま、このテストの観測の係を拾う。刻印の 2 本のテスト（`transition_diag_tests.rs`・`monitor_systems_transition_tests.rs`）を、使い捨ての `std::thread::scope` のスレッドで単スレッドの実行器を回す形にした。大域のプールに載らないので揺れの道が無い。観測は必ず別のスレッドに載り（`assert_ne!(thread, ui_thread)`）、写しが 0 であることを毎回確かめる（前は「ワーカーに載ったときだけ」）。名前は `…_on_a_thread_other_than_the_ticking_one`。
- 確かめ: `cargo test -p wintf --lib` を 9 回続けて 1,788 本緑。`perf-review` は APPROVED（7 つの検査すべて PASS）。全体のテストは 1 回目が `code=101`（`areka-ghost` の `catalog::tests::sample_root_emo2_lists_one_ghost_one_balloon`＝検体 emo2 の新しい版が `id,emo2` を宣言・変更と無関係）。進行役がテストの期待を直し（5038aec99・テスト 1 ファイルだけ＝`bin-A` は有効のまま）、開発者の指示で 1 回目に走らなかった 33 パッケージだけを `--no-fail-fast` で回して 11,710 本緑（`code=0`・`iter-2\tests\workspace-2.log` の頭に絞りとパッケージの一覧）。見た目の追随は clickthrough・drag・dpi・balloon_follow すべて PASS（B 実行体 sha `9fb8ac4b…`）。
- 交互の測り（A/B は印あり＝`marks-on`。BASELINE の release 走行は印なしなので、A の値を BASELINE の 6.45 と比べない）:

| 走り | 側 | 定常のアイドル CPU | ⑴ の p95 | ⑵ catch-up | ⑶ allocs | SSP の CPU | areka の WorkingSet | 機械の CPU |
|---|---|---|---|---|---|---|---|---|
| A1 | A（HEAD） | 14.63% | 158.653ms | 0 | 0 | 1.94% | 280.21 MB | 9.53% |
| B1 | B（F2） | 3.69% | 166.670ms | 0 | 0 | 1.78% | 280.70 MB | 6.86% |
| A2 | A（HEAD） | 16.45% | 168.693ms | 0 | 0 | 1.61% | 282.36 MB | 6.50% |
| B2 | B（F2） | 3.82% | 162.067ms | 0 | 0 | 1.77% | 282.02 MB | 7.69% |

- 採否（`iter-2\compare.txt`）: 平均 A 15.54% → 平均 B 3.75%、差 −11.79、ばらつき 1.82（|A1−A2|）。副指標は p95 163.673 → 164.368ms（+5% の上限 173.713 の内）・catch-up 0 → 0・allocs 0 → 0 で同等。`ADOPTED`。
- 内訳の差（`iter-2\breakdown-compare.txt`・A の 2 本の平均 → B の 2 本の平均）: `task_pool` 7.07% → 0.08%（−6.99）、`tick_fixed` 6.67% → 2.28%（−4.39）、`ui_outside_tick` 0.73% → 0.41%、`clickthrough` 0.34% → 0.24%、`seriko` 0.52% → 0.48%。`apply`・`compose`・`present` は動かない。
- 要件 7（フレームの時刻と数・入力）: 多スレッドの実行器でも、tick の間 UI スレッドは `scope_with_executor(false, …)` の中でワーカーを待ち、メッセージを汲まない。F2 で入力を塞ぐ新しい道はできない。変わるのは tick の壁時計（係の和か、最長の道＋起床と待ちか）で、それは SERIKO のアニメが動く間の ⑴ の窓 C と ⑵ catch-up が見る。どちらも悪化しなかった（draw-load-parity の周 3 で同じ考えが catch-up と allocs で悪化した筋は、この周では出ていない）。トークの負荷だけを専ら見る確かめは無い。
- 引き取った範囲: 周 1 と同じ（`tick-gate-adoption` の `crates/wintf/src/ecs/world/mod.rs` のうち実行器の設定だけ）。
- 次: 採った変更の上で測り直し（周 3 の順位付け）。⑷a（< 3.0%）の合否は印なしの FINAL で決まる。印ありの B が 3.75% なので、印なしでは 3.0% に近いと見込む。

#### 周 3（`NO_DIFF`・戻した）

- 順位付け: 周 2 の採用（2a9b11ec5）の上で印ありの rank を 1 本（`iter-3\rank`）。定常のアイドル CPU は 3.89%。A 側の実行体は周 2 の `bin-B`（sha `9fb8ac4b…`）を写して使った（`iter-3\bin-A\REUSED.txt`）。
- 選んだもの: 相別の 4 位 PostLayout（9.0%・候補 C17）。F2 の後も `tree_system.rs` の `propagate_parent_transforms`（`roots.par_iter_mut`）・`sync_simple_transforms`（`par_iter_mut`）・末尾の `ComputeTaskPool::scope` が毎 tick プールのスコープを作り、ワーカーを起こしていた（`compute_pool` 0.156 cpu 秒／60 秒）。UI スレッドで順に歩く形へ替える（120Hz は保つ）。
- 選ばなかったもの: UI スレッド全体（段③が昇格なしで使えない）、Update（33.5%・係ごとの所要が無く 1 つに絞れない）、Input・PreRenderSurface ほか（空振りで軽い、または所要が測れていない）、vblank と刻みの門 F1（開発者の順 2）、SERIKO（時間の枠）、cursor_monitor（9µs）。
- 差し戻しの判定で足したもの: 受け手のロックが毒化すると、ワーカーが UI スレッドの上で回り続けて窓全体が止まる（この直しで UI スレッドへ移るので悪くなる）。毒化したら `error!` を 1 行出して打ち切る形にし、毒化させて 1 行だけ出ることを確かめるテストを足した。
- 確かめ: `cargo test -p wintf` は 3 回とも 2,162 本緑。`perf-review` は APPROVED（7 つの検査すべて PASS）。全体のテストは `--no-fail-fast` で 16,331 本緑・0 本赤（`code=0`）。見た目の追随は clickthrough・drag・dpi・balloon_follow すべて PASS（B 実行体 sha `36e2aca3…`）。
- 交互の測り（印あり＝`marks-on`）:

| 走り | 側 | 定常のアイドル CPU | ⑴ の p95 | ⑵ catch-up | ⑶ allocs | SSP の CPU | areka の WorkingSet | 機械の CPU |
|---|---|---|---|---|---|---|---|---|
| A1 | A（2a9b11ec5） | 6.41% | 166.894ms | 0 | 0 | 2.00% | 280.23 MB | 6.86% |
| B1 | B（プールを使わない歩き） | 5.76% | 159.047ms | 0 | 0 | 1.78% | 279.95 MB | 6.36% |
| A2 | A（2a9b11ec5） | 4.47% | 158.856ms | 0 | 0 | 2.39% | 279.95 MB | 9.23% |
| B2 | B（プールを使わない歩き） | 5.90% | 158.822ms | 0 | 0 | 1.44% | 280.09 MB | 5.35% |

- 採否（`iter-3\compare.txt`）: 平均 A 5.44% → 平均 B 5.83%、差 +0.39、ばらつき 1.94（|A1−A2|）。副指標は p95 162.875 → 158.935ms・catch-up 0 → 0・allocs 0 → 0。`NO_DIFF`。`crates/` は HEAD の中身へ戻した（`tree_system_tests.rs` は消した）。台帳の `streak_no_gain` は 1。
- 内訳の差（`iter-3\breakdown-compare.txt`）: `tick_fixed` 3.42% → 2.94%（−0.48）、`task_pool` 0.11% → 0.00%（−0.11）、`other` 0.12% → 0.23%。ほかは ±0.03 以内。プールの費用は消えたが、差はばらつきの内側。
- 走りの条件（周 2 と比べられない）: 4 本とも、見た目の追随のドラッグの検査が終わった位置（キャラ窓の不透明部・物理 px (2526,1694)）にカーソルが載ったまま走った。カーソルが窓に載っている間は、毎 tick 当たり判定を解き直す。印ありでは `[hit_region_client]` の DEBUG 行が毎秒約 120 行出る（各走り 48,467〜50,348 行。周 2 の B1・B2 は 0 行で、追随の直後の A1 だけ 48,686 行）。記録の行の速さは周 2 の B の毎秒 11.6〜12.3 行に対して毎秒 126.6〜131.5 行。同じ実行体（`9fb8ac4b…`）の水準は、周 2 の B（カーソルは窓の外）が 3.69%／3.82% で、周 3 の A が 6.41%／4.47%。周の中の比べは 4 本とも同じ条件なので成り立つが、周 3 の水準を周 2 とは比べない。run-meta（RUST_LOG・検体・静けさ）と SERIKO の速さ（毎秒 62.5）は同じ。SSP の CPU は 1.44〜2.39% で、areka の差を説明しない。
- 測り直し（目標の `recheck_noise_pct` 1.0 ≦ ばらつき 1.94）はしない。カーソルの条件が混ざった周なので、長い水準で採り直しても条件は直らない。期限の内で、道具の直し（走る前にカーソルを窓の外の定位置へ置く）を先にする（進行役の決め）。
- 次:
  - 道具の直し: 測る走りの前に、どの areka の窓にも掛からない定位置へカーソルを置き、その位置を run-meta に書く。見た目の追随は、終わったらカーソルを始めの位置へ戻す。自己検査を足す。
  - 周 4 は rank から。カーソルを置いた条件での新しい基準の水準になる。
  - 次の候補: カーソルが窓に載って止まっている間も、毎 tick 当たり判定を解き直している。カーソルが動いたとき、または当たりの領域が変わったときだけ解く（カーソルの移動は通知されるので、プッシュで受ける）。ポインタをゴーストの上に置いたままの、実際のアイドルの形。

#### 走りごとの水準のずれ（周 4 の順位付けで確かめた）

- 道具の直し（911963323）の後の周 4 の最初の rank（`iter-4\rank-reused-before-frame-cost`。相別の所要を足して採り直した rank は `iter-4\rank` で 3.50%）は、カーソルを (8,8) に置き（run-meta の `cursor_park = 8,8`）、`[hit_region_client]` の行は 0 行、記録の行は毎秒 12.16 行で周 2 の B と同じ条件になった。それでも定常のアイドル CPU は 6.35% で、同じコードの周 2 の B（3.69%／3.82%）と周 3 の rank（3.89%）より高い。
- 1 秒ごとの値は 15:16:30（UTC）を境に 9〜10% の並びから 0〜1.55% の並びへ割れた。tick の速さ（毎秒 120.0）と相ごとの割合は変わらない。値はどの走りも 1.55% 刻み（1 コアの 15.6ms の時計割り込み 1 回分）で、`% Processor Time` は時計割り込みでの抜き取りで数える。120Hz の短い仕事は割り込みとの位相で数えられ方が変わるので、走りごとに水準が 2 点ほど動く。
- このため、採否は周の中で A と B を交互に 4 本走らせた比べだけで決め、周をまたいだ水準の比べには使わない。⑷a の FINAL の 1 本も同じ幅で動きうる。

#### 周 4（`NO_DIFF`・戻した）

- 先送り: 止まったカーソルの当たり判定の直しは、カーソルを窓の外に置く A/B では差が見えないので見送った（直しとテストは `iter-4\deferred-hit-test`）。
- 相別の所要の観測（6598e58b8）: `frame_system` の席ごとの 21 の相の壁時計を 1 秒の窓で 1 行にする診断（既定 OFF・印ありの RUST_LOG だけで点く）を足し、rank を採り直した（`iter-4\rank`・前の rank は `rank-reused-before-frame-cost`）。何もしないアイドルで 1 席 1 回 73.1µs。文字 26.5µs（36%）・可視性 15.0µs（21%）・文字の拡大率 8.2µs（11%）で、ほかの相は各 5µs 以下。
- 選んだもの: 文字の相（候補 C18）。何も変わらないフレームでも、場所ごとに全部の行の実測のはみ出しを測り直していた。キャンバス・行の保持庫・k が同じ間は覚えたはみ出しを使う（描く時刻・回数・画素・当たり行は同じ）。
- 確かめ: `cargo test -p areka-emo-text` 1,402 本緑（覚えと毎回の測りで画素と記録が同じことを実 GPU で比べるテストを含む・鍵を壊すと赤）。`perf-review` は APPROVED。全体のテストは 16,336 本緑・0 本赤。見た目の追随は 4 検査すべて PASS。
- 交互の測り（印あり・カーソルは (8,8)）:

| 走り | 側 | 定常のアイドル CPU | tick の平均の壁時計 | 文字の相 | 21 の相の計 | SSP の CPU | areka の WorkingSet |
|---|---|---|---|---|---|---|---|
| A1 | A（6598e58b8） | 5.63% | 270.8µs | 28.8µs | 76.3µs | 2.27% | 279.2 MB |
| B1 | B（はみ出しを覚える） | 7.39% | 272.0µs | 22.2µs | 70.5µs | 1.62% | 278.5 MB |
| A2 | A（6598e58b8） | 6.87% | 283.3µs | 28.5µs | 74.6µs | 1.68% | 278.5 MB |
| B2 | B（はみ出しを覚える） | 6.29% | 284.3µs | 23.6µs | 70.9µs | 1.23% | 278.6 MB |

- 採否（`iter-4\compare.txt`）: 平均 A 6.25% → 平均 B 6.84%、差 +0.59、ばらつき 1.24。副指標は p95 166.704 → 167.288ms・catch-up 0 → 0・allocs 0 → 0。`NO_DIFF`。`crates/` は HEAD の中身へ byte で戻し、新しいテストのファイルは消した（直しは `iter-4\nodiff-overhang-memo`）。台帳の `streak_no_gain` は 2。
- 内訳の差（`iter-4\breakdown-compare.txt`）: `tick_fixed` 3.72% → 5.02%（+1.29）、`ui_outside_tick` 0.79% → 1.00%（+0.21）、`seriko` 0.54% → 0.61%（+0.08）。ほかは ±0.02 以内。差はばらつきの内側。
- 測り直し: ばらつき 1.24 は目標の `recheck_noise_pct` 1.0 以上なので、決まりでは long（25 分）の水準で 1 度測り直す。だが long の 4 本は約 1 時間 50 分かかり（short の 4 本は約 40 分）、06:00 の期限と 05:10 より後は新しい交互を始めない決めのもとでは、残りの時間を次の候補選びに使う方を採った。測り直さなかった理由は期限の予算。
- 副の証拠: 文字の相は 1 回 28.65µs → 22.90µs（−20%）、21 の相の計は 75.45µs → 70.70µs。tick の壁時計は +1.1µs で雑音の内。直しは効いたが、1 tick 約 6µs は工程の CPU の雑音（1 tick 約 150µs 相当）よりずっと小さい。
- 次: 数 µs の相を削る直しは工程の CPU に映らない。周 5 は、雑音を越える大きさ（UI スレッドで 1 tick 約 150µs 以上、または tick の外の仕事）の候補を探し、無ければ早めに FINAL へ移る（進行役の決め）。

#### 周 5（候補なし・期限で FINAL へ）

- 順位付けは周 4 の rank をそのまま使った（周 4 は戻したのでコードは同じ・`iter-5\rank\REUSED.txt`）。
- 選び: 期限（06:00・05:10 より後は新しい交互を始めない）の内に入れて測れる候補のうち、雑音（1.2〜2 点＝1 tick 約 150µs）を越えるものは無かった。何もしない tick の費用は 13 本に薄く広がり、どの相も 37µs 以下、`frame_system` の中も 27µs 以下。SERIKO の刻み（F4・0.54%）とクリック透過（F3・0.20%）は、全部消しても雑音の内。
- 雑音を越えうるのは刻みを省く門（F1）と、背景の結果で tick を起こす口（見込み −2.5〜−3.0 点。省略率 85〜90% の前提は今のコードで測っていない）。要件 8.1・8.2 により、この直しは本 spec の中で行う。期限の内に収まらなかったので、この周では入れていない。
- 頭打ちではない（`streak_no_gain` は 2/3）。ループは期限で止めた。台帳は SELECT から FINAL へ進めた。

#### 最終判定（FINAL・2026-12-06・期限で止めた）

- 走り: release を 2 本、印なし（`marks-off`）、カーソルは (8,8)、SSP で emo2 を動かしたまま。実行体は HEAD（6598e58b8）から作った同じもの。出力は `final-20261206\release-1`・`release-2`（判定の写しは `results\final-20261206\`）。

| 走り | 定常のアイドル CPU（⑷a） | ⑴ の p95 | ⑵ catch-up | ⑶ allocs | SSP の CPU | SSP の WorkingSet | areka の WorkingSet |
|---|---|---|---|---|---|---|---|
| release-1 | 2.91%（合格） | 161.144ms（合格） | 合格 | 合格 | 1.62% | 80.6 MB | 278.9 MB |
| release-2 | 5.70%（不合格） | 161.023ms（合格） | 合格 | 合格 | 1.82% | 78.9 MB | 277.5 MB |

- 総合: `final overall=FAIL criteria=4a worse=-`。⑷a は 2 本とも通ることを求めるので未達。⑴〜⑶ は BASELINE より悪くない。
- 2 本の差 2.79 点は、同じ実行体・同じ条件での走りごとの水準のずれ（上の「走りごとの水準のずれ」・`% Processor Time` の 15.6ms の抜き取り）。通るまで走らせ直すのは選り好みになるので、追加の走りはしない（進行役の決め）。
- 台帳: `PERF-LOOP FINAL: STOPPED run=46098416 reason=deadline best_idle_cpu=3.75 top_remaining=phase:update:37.0% iters=5`。対比表は `results\summary.md`。
- ⒜ 最後の順位付け（`iter-5\rank\breakdown.txt`・印あり・工程 2.24%）の区分: tick の固定費 0.99%・SERIKO 0.54%・tick の外の UI 0.23%・クリック透過 0.20%・その他 0.15%・プール 0.04%・提示 0.04%・適用 0.03%・合成 0.02%。tick の中は Update 37.0%・Input 12.9%・PreRenderSurface 11.8%・PostLayout 8.6%（壁時計の割合）。
- ⒝ ⑷a までの残り: 印ありの最良（周 2 の B）3.75% − 3.0% = 0.75 点。印なしの最終判定は 2.91% と 5.70% で、水準のずれ（約 ±2 点）がゲートを跨ぐ。
- ⒞ 試した候補: 周 1 単スレッドの実行器（`TESTS_RED`）／周 2 同じ直しの再挑戦（`ADOPTED`・15.54 → 3.75・ばらつき 1.82・2a9b11ec5）／周 3 PostLayout のプールを使わない歩き（`NO_DIFF`・+0.39・ばらつき 1.94）／周 4 文字の相のはみ出しの覚え（`NO_DIFF`・+0.59・ばらつき 1.24）／周 5 候補なし。
- 段③（関数別）は昇格が要って `UNAVAILABLE` のまま。ただし相別の所要（`[frame_cost]`）で `frame_system` の中まで割れ、1 か所に固まった重い所は無いと分かったので、昇格しても雑音を越える 1 か所が出る見込みは小さい。残る直し（刻みを省く門 F1 と背景の結果で tick を起こす口）は本 spec に残る（要件 8.1・8.2・`requirements.md` の改訂欄）。本 spec は完了しない（要件 9.6）。

#### 周 6（準備・毎 tick 1 回を前提にする所の洗い出しと固め・計測なし）

- 何のための周か: 刻みを省く門（F1）を既定で入れる前に、開発者の前提（「ECS は仕組みの芯なので、tick を省くと問題が出うる」）に従い、毎画面更新に 1 回 tick が回ることを前提にしている所を全部挙げ、決定論テストで固める。CPU を変える直しではないので交互の測りはしない。
- 台帳: FINAL（期限で止めた）から `set-phase IMPLEMENT --iteration 6` で開き直した。周 5 は SELECT から期限で FINAL へ進んだので周の記録が無く、作業場 `iter-5`（rank の写し）と分けるため 6 から始める。
- 門が省いた画面更新で起きること（`tick_bridge.rs` の `tick_one_frame_with`）: 13 本のスケジュールはどれも回らない（どの crate の係も走らない）。`FrameCount`・`FrameTime`・`TickStart` は進まない。窓の書き込みの流し（`flush_window_pos_commands`）だけは毎回走る。回るのは、旗（`tick_wake::mark`）が立った・預けた期限（`arm_deadline`／`arm_after`）が来た・起動から 600 回以内・前に回してから 30 回（120Hz で約 250ms）の心拍、のどれかのときだけ。
- 下の表の「穴」は、門を入れると心拍まで（最大約 250ms・中継の段ごとに）遅れる所。要件 7.2・8.2 により門を既定で入れる周で直し、直しと同じ周に決定論テストで固める。穴を残したまま門を既定で入れない。

##### 回数（フレームの番号・回数で測る待ち）

| 番号 | 場所 | 毎 tick を前提にしている所 | 門を入れた形で | 固め |
|---|---|---|---|---|
| N1 | `wintf` `ecs/world/mod.rs` `try_tick_world` | `FrameCount` は回した回だけ進む。読み手は記録の `frame=` と、`graphics/systems/surface.rs` の `mark_dirty_surfaces` の変化の印（値は読まない） | 番号は「回した回の数」になる。正しさには効かない | 既存 `world_tick_gate_tests.rs` `skipped_frames_advance_neither_frame_count_nor_frame_time_nor_tick_start` |
| N2 | `areka-placement` `dpi_sync.rs` | DPI の食い違いの待ちを `FrameCount` で 30 フレームまで数える（`DPI_SYNC_HOLD_MAX_FRAMES`） | **穴**: 回した回しか数えないので、ほかに起こす物が無いと打ち切りが 30 回の心拍（約 7.5 秒）まで延びる | 既存 `dpi_sync_tests` 3 本（打ち切りの境・番号の一周）。直し（待つ間は毎フレーム回す予約）とテストは門の周 |
| N3 | `areka-placement` `chain_finalize.rs` | 止まりの診断を 600 フレームで数える（`CHAIN_FINALIZE_STALL_FRAMES`） | 診断だけ。数えるのが回した回になり、報告が遅れる。doc に「門を既定で入れたら時刻で測る」と書いてある | 既存 `chain_finalize_tests` `resetting_the_stall_lets_a_second_wait_report_once_again`。時刻へ替えるかは門の周で決める |

##### 時刻とアニメ（コマ送り・文字送り・待ち時間）

| 番号 | 場所 | 毎 tick を前提にしている所 | 門を入れた形で | 固め |
|---|---|---|---|---|
| T1 | `wintf` `FrameTime` の読み手 | 回した回に `dola::now()` を入れ、読み手は絶対時刻で進める | 省いた後の回は正しい時刻へ飛ぶ。丸めない | 既存 N1 と同じテスト（`FrameTime` も見る） |
| T2 | SERIKO のコマ送り | SERIKO は自分の時計で回り、表示は `PresentBridge::deliver`（`areka-runtime` `adapter.rs`）で ECS へ届く | `PRESENT` の旗で次の画面更新に回る | 既存 `tick_gate_config_producers_tests.rs` `every_areka_producer_marks_the_tick_wake`（字面） |
| T3 | `wintf` `ecs/dola/mod.rs` `tick_dola_animators` | 動いているアニメータは毎 tick 進む | 動いている間は `ANIM` を立て続ける | **新** `dola/anim_wake_tests.rs` `a_running_animator_marks_the_anim_wake`（旗を消すと赤を確かめた）と既存の字面の名簿 |
| T4 | 文字送り・バルーンの見え方・ホイールの溜め | 次の時刻を毎 tick 見る | 期限（`arm_deadline`／`arm_after`）と `REARM` で起きる | 既存 `frame_receiver_wake_tests.rs` 4 本・`frame_text_advance_tests` `wake_deadline_is_the_cue_time_capped_at_one_hour_after_the_frame`・`balloon_visibility_phase_wake_tests.rs`・`char_watch_tests` `pending_wheel_arms_the_wake_deadline_for_the_rest_of_the_interval`・字面の `balloon_visibility_phase_arms_the_deadline`・`text_phases_arm_the_deadline` |
| T5 | `wintf` ツールチップ（`tooltip/system.rs`） | 出す待ち・巡回・試し直しを時刻で見る | 期限を預けて起きる | 既存 `turn_tests.rs` `deadline_is_rearmed_every_step_while_waiting_and_active`・`system_apply_tests.rs` `past_deadlines_are_not_rearmed_in_the_past`。**新** `tick_gate_tests.rs` `tooltip_arms_the_deadline`（旗の名簿は `mark` しか数えず、期限の呼出は見ていなかった） |
| T6 | `wintf` `widget/text/typewriter_draw.rs` `update_typewriters` | 文字を `FrameTime` で 1 字ずつ出す | **穴**（wintf の中だけ）: 旗も期限も無い。areka は使わない（使うのは wintf の例だけ。areka の文字の層は T4 の形で起きる） | 門の周で、既定を入れる場所（wintf か areka か）と合わせて扱いを決める |
| T7 | `wintf` 描画木の自動の格上げ（`graphics/visual/systems.rs`・`promotion_round.rs`） | 静かになって 3 秒で格下げ | 格下げが心拍 1 回ぶん遅れうる。絵は変わらない | 影響は CPU の持ち方だけなので固めない（理由をここに残す） |
| T8 | `areka` `menu/trigger.rs` の問い合わせの期限（1000ms・`Instant` で見る） | 返事が来ないときの打ち切りを毎 tick 見る | **穴**: 期限を預けていない | 直し（`arm_deadline`）とテストは門の周 |
| T9 | `areka-runtime` `frame/scale_text.rs` `text_layer_free`（47 行）・`frame/status_report.rs`（112・127 行） | 文字の層を借りられないフレームは仕事を見送り、次の画面更新で試し直す | 文字の相は見送るときに `REARM` を立てる。届けの相（`status_report`）は旗を立てないが、同じフレームのすぐ前の文字の相が同じ借りの不成立を見て `REARM` を立てるので、次のフレームは回る。害なし | 字面の名簿 `every_areka_producer_marks_the_tick_wake`（`frame/scale_text.rs` の `REARM`） |
| T10 | `areka-emo-text` の作り直し・描き始め（`actor.rs` 240・452 行の拡大率の再追従と全消しの後、`actor_attach.rs` 126・293・307・416 行の描画範囲の戻りと再追従、`actor_scroll.rs` の手動の送り） | 「次のフレームで作り直す・描く」 | 害なし: 作り直しの契機（拡大率の変化＝`WM_DPICHANGED`・表示指令＝`PRESENT`・押下とホイール＝`POINTER`）は旗の立つ回に起き、同じフレームの後ろの相（`frame.rs` の 21 の相で、文字の拡大率の相と文字の相は drain・装着より後）が同じ回のうちに作り直して描く | 固めない（相の並びが理由。並びは `frame.rs` `run_seat_phases` と既存 `phase_cost_tests` `run_seat_phases_laps_once_per_phase`） |
| T11 | `areka-runtime` `frame/move_hold.rs`・`frame/drain_resnap.rs` `run_move_drain_phase` の `\![move]` の預かり | 動かす窓と基準の窓の両方が最初の面を表示して拡大率が取れるまで預かり、毎フレーム解けるかを見る | 同じ席の窓を待つ預かりは害なし: 解ける契機（最初の面の表示）は同じ席の drain（`PRESENT`）で届き、同じフレームの後ろの相が見る。**穴**: 基準がほかの席の窓（`--base` がほかのゴースト）で、その席が席の繰り返しで後ろに回ると、解けるのは次に旗が立つ回か心拍になる | 直し（ほかの席の窓を待つ預かりが残る間は `REARM` を立てる）と、その腕で旗が立つ決定論テストは門の周。待つ相手の窓が出ないまま残ると門が省かなくなるので、P13 と同じく門を入れた走りで待機中に預かりが残らないことを確かめる |

##### 変化の検出

| 番号 | 場所 | 毎 tick を前提にしている所 | 門を入れた形で | 固め |
|---|---|---|---|---|
| C1 | `Changed`／`Added`（窓の手続きが書く `PointerState`・`WindowPos`・DPI など） | 次の tick で拾う | 書いたメッセージ自体が旗になり、省いた間の変化も次の回で 1 度だけ拾う | 既存 `world_tick_gate_tests.rs` `changes_made_during_skipped_frames_are_seen_by_the_next_run` |
| C2 | `RemovedComponents`（`tree_system.rs`・`surface.rs`・`visual_sync.rs`・ドラッグの終わりほか） | 外した記録は次の tick で読む | `clear_trackers` をどこも呼ばないので、省いた間に外した記録も残る | **新** `world_tick_gate_tests.rs` `removals_made_during_skipped_frames_are_seen_by_the_next_run`（省いた回に `clear_trackers` を呼ぶと赤を確かめた） |
| C3 | World を借りている間（tick の中）に届いたメッセージ（`wintf` `runtime/wndproc_bridge.rs` の借用中の枝） | 門の前から、受け手を呼ばずに既定の手続きへ流す（ドラッグの終わり 5 種だけ旗を立てる）。旗の写像（`dispatch_window_message` の頭の `tick_wake::mark`）を通らない | **穴**: tick の中で作った窓の `WM_SIZE`・`WM_MOVE`・`WM_SHOWWINDOW` など、その tick の仕事が起こしたメッセージが旗を立てない。前は次の画面更新が必ず回ったので拾えた。新しい窓を待つ相（P8・P11・預かりの列）は、次に誰かが旗を立てるか心拍まで待つ | 既存 `reentry_tests.rs` `handled_messages_raise_the_same_wake_bits_as_the_dispatch_table`・`wndproc_bridge_drag_cancel_tests.rs` の t07・t07b。直し（借用中の枝でも `wake_bits_for_message` の旗を立てる。受け手は呼ばないまま）と、その枝で旗が立つ決定論テストは門の周 |

##### 入力と当たり

| 番号 | 場所 | 毎 tick を前提にしている所 | 門を入れた形で | 固め |
|---|---|---|---|---|
| I1 | `wintf` `pointer/buffers.rs` → `transfer_buffers_to_world` | 窓の手続きが溜めた入力を毎 tick World へ移す | 6 つの入口がどれも `POINTER` を立てる | 既存 `tick_gate_tests.rs` `every_pointer_entry_point_calls_the_wake_helper`・`window_proc_dispatch_maps_the_message_to_bits` |
| I2 | ドラッグ | ドラッグ中は毎フレーム動かす | tick の末尾で `DRAG` を立て直す | 既存 `drag/systems.rs` `dragging_entity_rearms_the_next_frame`・`no_dragging_entity_leaves_the_flag_down` |
| I3 | `NCHITTEST` の覚え（`clear_nchittest_cache`） | 回した tick の終わりで消す | 省いた間は配置も変わらないので、覚えた答えは正しいまま。ボタンの変化は `POINTER` で回す | 変わらない（覚えの鍵は画面の点で、配置が変わるのは回した回だけ） |
| I4 | クリック透過（`relay_vblank`） | — | tick の外で毎 vblank 回るので門の影響を受けない | 変わらない |
| I5 | 押した・選んだの受け取り（`areka-input` `user_break.rs`・`balloon.rs`・`choice_drain.rs`） | 押した tick の中で受ける | `POINTER` で回った同じ tick の中で片付く | 変わらない |

##### 描画・提示

| 番号 | 場所 | 毎 tick を前提にしている所 | 門を入れた形で | 固め |
|---|---|---|---|---|
| P1 | 窓の書き込みの流し | 毎フレーム流す | 省いた回も流す。積む側は `WINDOW_CMD` を立てる | 既存 `tick_bridge.rs` `tick_one_frame_skips_the_world_tick_when_the_gate_finds_no_reason` |
| P2 | 描画基盤の初期化・喪失・描画の失敗（`graphics/core.rs`・`init.rs`・`render.rs`） | 毎 tick 試し直す | `GRAPHICS` を立てる | 既存の字面の名簿 `every_wintf_producer_marks_the_tick_wake` |
| P3 | `wintf` `graphics/composite.rs` `lose_present` → `surface_tone.rs` `retry_lost_present` | 描画面への写しに失敗すると透明にし、次の tick で試し直す | **穴**: 旗を立てないので、心拍まで透明のまま | 直し（`GRAPHICS` を立てる）とテストは門の周 |
| P4 | 表示の構成・出力の色合いの変化（`app.rs`） | — | `WM_GEOMETRY` を立てる | 既存の字面の名簿 |
| P5 | `wintf` `ecs/layout/systems/monitor_systems.rs` `detect_display_change_system`（219〜224 行） | モニタが 0 台と数えられたら表を保ち、表示の構成の変化の印を下ろさずに次の tick で読み直す | **穴**: 旗を立てないので、読み直しが心拍（約 4 回/秒）まで延びる。P3 と同じ形 | 直し（読み直しを待つ間は `REARM` で次のフレームを予約する）と、その腕で旗が立つ決定論テストは門の周 |
| P6 | `areka-placement` `follow/move_shift.rs` `apply_char_shift`・バルーンの同じ口（163・177・272 行。相は毎フレーム回る前提の `areka-runtime` `frame/move_shift.rs`） | 窓・位置・寸・作業領域のどれかが無いと `warn!` して当てず、当て直し待ちの印を残して次のフレームで当て直す | **穴**: 材料の多くは窓のメッセージ（`WM_GEOMETRY`）や表示の作り直しで届くが、同じ tick の後ろの係で付く材料は新しい旗を伴わない。疑わしいときは回す | 直し（当て直し待ちが残る間は `REARM` を立てる）と、材料の無い腕で旗が立つ決定論テストは門の周 |
| P7 | `areka-runtime` `frame/work_area_sync.rs`（93 行） | 見張りの印を進められないと、次のフレームで 1 回作り直す | 害なし: この回の作業領域の作り直しは済んでいて、次の作り直しは同じ表から同じ値を作る余分の 1 回（印のための作り直しで、出る値は変わらない）。遅れても見た目・位置は変わらないので直さない。診断ではなく見張りの印 | 固めない（理由をここに残す） |
| P8 | `areka-runtime` `frame/attach.rs` `run_attach_phase`（146〜166 行） | 席の窓・`GraphicsCore`・`WucGraphicsResource` が揃うまで資産を持ったまま、次のフレームで試し直す | **穴**: 起動から 600 回の間と、描画基盤の無効の間（P2 の `GRAPHICS`）は回るが、reload と切り替えの後に窓ができるのを待つ間は旗が無い（窓は tick の中で作るので C3 にも当たる） | 直し（資産を持って待つ間は `REARM` を立てる。装着か破棄で待ちは必ず終わる）と、その腕で旗が立つ決定論テストは門の周 |
| P9 | `areka-runtime` `frame/attach.rs`（503・553 行）・`areka-emo-text` `state_decoration.rs`（683 行）・`frame/scale_text.rs`（173 行）の `text_slot_view` が None の見送り | 文字の層の接続（拡大率の追従）を次のフレームへ回す | 害なし: 繋ぎ直しは置き場が取れた最初のフレームの文字の拡大率の相（`connect_balloon_text`）が行う。置き場は表示の確立（`ShowSurface`）で取れ、それは装着の相の中の同期の適用か、drain が受ける表示指令（`PRESENT`）で起きる。文字の拡大率の相はどちらよりも後ろで同じフレームに走る | 固めない（相の並びが理由・T10 と同じ） |
| P10 | `areka-runtime` `frame/scale_text.rs` `run_text_phase`（302・321〜327 行）・`areka-emo-text` `actor_present.rs`（68 行）・`lib.rs`（70 行） | `present_frame` が `Err` を返すと記録して次のフレームで試し直す | **穴**: `REARM`・期限を置くのは次に現れる字（`next_reveal`）が在るときだけ。全部の字が出た後の失敗は心拍まで描き直されない | 直し（`Err` のときも `REARM` を立てる。失敗が続く間は回り続けるが、失敗は `error!` で残る）と、`Err` の腕で旗が立つ決定論テストは門の周 |
| P11 | `areka-emo-text` `actor_present.rs`（57・113〜131・328 行）・`actor_attach.rs`（135・179 行）・`lib.rs`（79 行）の未解決の actor | 状態を溜めて描かず、次のフレームで試し直す | **穴**（P10 と同じ形）: 作っている途中の窓（`expected`）を待つ間も旗が無い。窓は tick の中で作るので C3 にも当たる | 直し（作っている途中の窓を待つ間は `REARM` を立てる）と、その腕で旗が立つ決定論テストは門の周。作る予定に無い未解決（`warn!` の腕）は `REARM` を立てない——解ける契機（窓の作成・登録）は C3 の直しと同じフレームの登録で起き、立て続けると解けない actor が 1 つあるだけで門が二度と省かなくなるため |
| P12 | `areka-emo-text` `viewbox_draw.rs`（95 行）・`viewbox_draw_record.rs`（57 行）・`viewbox_draw_render.rs`（57 行）・`viewbox.rs` の失敗の後の全部の行の記録し直し | 失敗したフレームは位置を確定せず、次のフレームで全部の行を記録し直す | 害なし（P10 の直しの後）: 装置の喪失は `wintf` `graphics/core.rs` `check_device_removed` が `GRAPHICS` を立てて次のフレームを回す（P2）。それ以外の記録の失敗は `present_frame` の `Err` として返り、P10 の直しで `REARM` が立つ。独自の直しは要らない | P2 の字面の名簿と、P10 の門の周のテスト |
| P13 | `areka-runtime` `frame/drain_resnap.rs`（487〜549・743・761 行）・`drain_resnap_defer.rs`・`areka-placement` `chain_realign.rs`（268・274・505 行）・`chain_finalize.rs` の連鎖の確定と並べ直しの見送り | 表示が出ていない・寸の反映が着地していない・窓が無いなどで見送り、次のフレームで試し直す | **穴**: 解ける契機の多く（表示＝`PRESENT`・窓の位置の反映＝`WM_WINDOWPOSCHANGED`・拡大率の待ち＝N2）は旗を立てるが、tick の中で作った窓（C3）と、ほかの席の窓を待つ形は旗が無い。疑わしいときは回す | 直し（見送りの印が残る間は `REARM` を立てる）と、見送りの腕で旗が立つ決定論テストは門の周。待ちが解けないまま残ると門が省かなくなるので、門を入れた走りで見送りの記録（`chain_finalize` の止まりの診断・N3）が待機中に出ないことを確かめる |
| P14 | `wintf` `window/zorder_pair_maintain.rs`（322・512 行） | 重なりの要求を残したまま、次の巡で実測して照合する | 要求か孤児が残る巡は `ZORDER` を立て直す（370〜378 行）。後ろの係が足した要求は次に回る回（最悪で心拍）まで待つと doc に書いてあり、`areka-placement` の確立は先に走る | 既存の字面の名簿 `every_wintf_producer_marks_the_tick_wake`（`ZORDER`） |
| P15 | `wintf` `graphics/systems/surface.rs` `deferred_surface_creation_system`（`visual_manager.rs` の説明・`world/mod.rs` の登録） | 寸が無効な実体・作成に失敗した実体を飛ばす | 害なし: この係は変化の印（`Changed<GlobalArrangement>` ほか）で絞っていて、毎 tick 試し直す形ではない。試し直すのは次に変化が起きた回で、門の前と同じ | 固めない（門の前から変化で動く） |

##### 背景の結果（他のスレッドが送り、ECS の係が毎 tick 汲む）

旗を立てている送り口（立てる所・固め）: SERIKO の表示 `adapter.rs`（`PRESENT`）・`move_cue.rs`（`PRESENT`）・`talk_lifecycle.rs`（`PRESENT`・既存 `frame_receiver_wake_tests` `a_text_message_taken_after_a_lifecycle_driven_frame_wakes_the_next_frame`）・`zorder_cue.rs`（`ZORDER`・既存 `the_zorder_wake_is_marked_after_the_self_selection`）・`window_state_cue.rs`（`ZORDER`・既存 `zorder_wake_is_marked_once_after_the_send`）・`scope_cue.rs`（`PRESENT`・既存 `naming_raises_the_present_wake_flag`）・`scope_build.rs`（既存 `emo2_scope_two_builds_on_worker_then_raises_the_wake_flag`）・`areka-emo-text` `actor_held.rs`（`PRESENT`・既存 `receipt_holds_without_applying_and_marks_present`）。どれも名簿の字面の検査（`every_areka_producer_marks_the_tick_wake` と逆向きの照合）にも載っている。

旗を立てていない送り口（**穴**・どれも門の周で直す。送った直後に旗を立てる形を先にとる）:

| 番号 | 送る所 | 汲む所 | 遅れると |
|---|---|---|---|
| B1 | `areka-runtime` `switch_cue.rs`（話のスレッド） | `areka-session` `shell_balloon_switch.rs` | シェル・バルーンの切り替えの始まり |
| B2 | `areka-runtime` `change_cue.rs` | `areka-session` `ghost_switch_entry.rs` | ゴーストの切り替えの始まり |
| B3 | `areka-runtime` `reload_cue.rs` | `areka-session` `reload.rs` | `\![reload]` |
| B4 | `areka-session` `readme/readme_cue.rs` | `areka-session` `readme.rs` | readme を開く |
| B5 | `areka` `install/install_cue.rs`・`update/update_cue.rs` | `areka` `seat_cues.rs` | 台本からのインストール・更新 |
| B6 | `areka-runtime` `user_break_cue.rs` | `areka-input` `user_break.rs` | 入力は同じ tick で正しい。kanade への状態の知らせだけ遅れる |
| B7 | `areka-runtime` `switch_assets.rs`（組み立てのスレッド・送った後の手が空） | `areka-runtime` `frame/switch.rs` | 皮の差し替え（`scope_build.rs` と同じく送った後の手で旗を立てれば足りる） |
| B8 | `areka-session` `switch_copy.rs`（写しのスレッド） | `switch_copy.rs` の受け（`ghost_switch_entry.rs` から） | brief `background-result-tick-wake` の元の件 |
| B9 | kanade の知らせ（`Stopped`・`Steady`・`ChangeCancelled`。線は `areka-session` `ghost_session.rs`・`ghost_session_runtime.rs` で作る） | `areka-session` `ghost_quit.rs` | 終わり・切り替えの受け渡し |
| B10 | `areka-session` `seat_reaper.rs`（片付けのスレッド） | `seat_reaper.rs` の受け（`ghost_quit.rs` から） | 席の片付けの帳簿 |
| B11 | 保存の書き手の失敗（`ghost_session.rs`・`runtime_boot.rs` で線を張る） | `areka-session` `write_failure.rs` | 失敗の知らせ |
| B12 | `areka` `install/worker.rs`（問いは答えが来るまで worker を止める） | `areka` `install/desk.rs` | 問いの往復ごとに遅れる |
| B13 | `areka` `install/fetch_url.rs`（取り寄せのスレッド） | `install/desk.rs`・`take_fetched` | 取り寄せた書庫 |
| B14 | ファイルを選ぶ画面のスレッド（`install/desk.rs` `spawn_pick`・`roots/desk.rs`） | `install/desk.rs`・`seat_cues.rs`・`roots/desk.rs` | 選んだファイル |
| B15 | `areka` `update/worker.rs` | `areka` `update/desk.rs` | 更新 |
| B16 | kanade の返事（メニューの見出し `menu/captions.rs`） | `areka` `menu/trigger.rs` | 右クリックからメニューが出るまで（マウスが止まっていると最大約 250ms） |
| B17 | kanade の返事（`menu/reset_pos_frame.rs`） | 同じファイルの受け | 位置の初期化 |
| B18 | kanade の返事（話の切れ目の待ち・`frame/switch.rs`・`shell_balloon_switch.rs`） | `areka-runtime` `frame/switch.rs` | 切り替えの待ち |
| B19 | kanade の返事（話の切れ目の待ち・`areka-session` `reload.rs`） | 同じファイルの受け | reload の待ち |
| B20 | kanade の返事（homeurl・`update/desk.rs`） | 同じファイルの受け | 更新先の問い |
| B21 | MCP の要求（`areka-mcp` `tools/bridge.rs`・wintf に依存しない） | `areka` `mcp/mod.rs` | MCP の道具の呼出ごと |
| B22 | MCP の後回しの答え（`mcp/resolve.rs` の kanade の返事・`dump_surface.rs` の符号化のスレッド・`set_property.rs` の仕事のスレッド） | `mcp/mod.rs` `poll_later` | 後回しの段ごと |
| B23 | 送る側の無い待ち（GPU の読み戻し `dump_balloon.rs`・席の結線を待つ段） | `poll_later` | 待つ間は毎フレーム回す予約が要る |
| B24 | 1 回で汲む上限（`frame/drain_resnap.rs` の `MAX_DRAIN_PER_FRAME`＝1024）を超えた残り | 次の汲み | 上限に当たったら次のフレームを予約する |
| B25 | `wintf` `widget/bitmap_source/task_pool.rs`（画像の復号・当たりの α の型・`EcsWorld::spawn`） | `drain_task_pool_commands`（Input） | 復号した絵と新しい当たりの型（見た目に出る） |

- B9・B16〜B20・B22 の送り手（kanade・`areka-actor`）は wintf に依存しない。送り口ごとに旗を立てる手を渡すか、受け取り口（線を作る所）を包むかは門の周で決める（brief `background-result-tick-wake` の Approach の 3 と同じ論点）。B21 は `main.rs` の `all_entrances` から起こす手を渡す形と、`areka-mcp` に wintf を足す形がある。
- 疑わしいときは回す: 送り手に手を渡せない所は、待ちが残る間は `REARM` で毎フレーム回す（B23 と同じ形）。背景の結果を門のために遅らせない（要件 8.2）。

##### 診断

| 番号 | 場所 | 毎 tick を前提にしている所 | 門を入れた形で | 固め |
|---|---|---|---|---|
| D1 | `wintf` `tick_diag`（`[tick] kind=window`） | 1 秒窓の数 | 省いた回を `skipped`、心拍を `heartbeat` で数える。判定の `tick_skip_ratio` はこれを読む | 既存 `tick_diag_tests.rs` `window_close_reports_counters_and_then_resets_them` |
| D2 | `wintf` `cost_diag` の `cat=tick`（`run_async_tick`） | 1 回の所要の p50・p95 | 回した回と省いた回が混ざる（`n` は vblank の数）。CPU の割合（サイクルの和）は正しい | 内訳の読み方として記録する（`tick_fixed` の所要の中央値は省いた回へ寄る） |
| D3 | `wintf` `transition_diag` の刻印 | 刻印の `frame=` と tick の始まりからの経過 | 省いた間の刻印は前に回した回の番号と始まりを使う（経過が 1 フレームより長く出る） | 診断だけ。直さない |
| D4 | `areka-runtime` `frame/phase_cost.rs`（`[frame_cost]`） | 1 秒窓は次に回した回で閉じる | 何もしない間は行が出ず、窓が長くなる | 既存 `phase_cost_tests` `the_window_closes_after_one_second_with_the_sums`。診断だけ |

##### 付録: 「次のフレームで試し直す」の洗い出し

- 引き方: `crates/` の下の `.rs` から、名前が `_test.rs`・`_tests.rs`・`/tests/`・`/examples/`・`test_support`・`testkit`・`/benches/` のものと、道具の crate（`areka-impl-watch`・`ukadoc-survey`・`surface-compare`・`real-run-kit`・`pilot`・`sample-ghost-kit`・`crash-report-kit`・`log-capture-kit`・`temp-path-kit`・`areka-shiori-testdll*`）を除き、`次フレーム|次の ?tick|次の刻み|次のフレーム|再試行|委ね|next frame|next tick|retry|retrie|defer|try again|試し直|やり直` を grep した（370 か所）。下の各行は「ファイル:行 → 行き先」。行き先は上の表の番号か、毎 tick の再試行に当たらない理由。
- 毎フレームの相の早い `return` も見た: `areka-runtime` `frame.rs` `run_seat_phases` の 21 の相（文字送り・装着・名指しのスコープ・装置の変化・DPI・作業領域・drain・差し替え・可視性・寸の突合・重なり・常に手前・シェルの再スナップ・move の取り出し・move のずれ・連鎖の確定・並べ直し・文字の拡大率・文字・届け・倍率の知らせ）。待ちの印を残したまま戻るのは P6・P8・P13・N2 と、`move_hold.rs` の預かり（T11）・`scope_add.rs` の作成待ちの列（窓の作成を待つ＝C3 の直しで起きる・資産の失敗は `fail_scope` で待ちを捨てる）・`switch.rs` の差し替えの段（B7・B18 の結果の到着で進む）・`window_state.rs`・`zorder_drain.rs`（受け口が空なら戻るだけで待ちを持たない）・`scale_notice.rs`（積まれた変化が無ければ戻るだけ）で、表に無い待ちは無かった。

- `crates/areka/src/main.rs`:380 → 起こすたびの登記・結線のやり直し（tick ごとではない）
- `crates/areka/src/mcp/check_script.rs`:40 → B22
- `crates/areka/src/mcp/dump_balloon.rs`:42 → B23
- `crates/areka/src/mcp/dump_surface.rs`:104,286 → B22
- `crates/areka/src/menu/ghost_frame.rs`:6 → 起こすたびの登記・結線のやり直し（tick ごとではない）
- `crates/areka/src/menu/install_frame.rs`:6 → 起こすたびの登記・結線のやり直し（tick ごとではない）
- `crates/areka/src/menu/mod.rs`:141 → 起こすたびの登記・結線のやり直し（tick ごとではない）
- `crates/areka/src/menu/roots_frame.rs`:6 → 起こすたびの登記・結線のやり直し（tick ごとではない）
- `crates/areka/src/menu/shell_frame.rs`:7 → 起こすたびの登記・結線のやり直し（tick ごとではない）
- `crates/areka/src/menu/trigger.rs`:77,107,247 → T8・B16
- `crates/areka/src/menu/trigger.rs`:275,292,350,364,368,370,371,377,380,383,388,390,392,545,547,549 → B16（右の二度押しの預け）
- `crates/areka/src/menu/trigger.rs`:469 → 再試行しない（失敗は記録だけ・同じ失敗を繰り返さない）
- `crates/areka/src/menu/update_frame.rs`:7 → 起こすたびの登記・結線のやり直し（tick ごとではない）
- `crates/areka/src/update/procedure.rs`:177,214,221,341 → 毎 tick の再試行ではない（イベントの後送りの列）
- `crates/areka-actor/src/lib.rs`:52 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-actor/src/ui.rs`:15 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-emo-atlas/src/pack.rs`:69,97,123 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-emo-compose/src/lib.rs`:169 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-emo-present/src/mount.rs`:5,38,170 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-present/src/presenter/refresh.rs`:61 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-present/src/presenter/show.rs`:233 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-present/src/shell_target.rs`:9 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/actor.rs`:240,452 → T10
- `crates/areka-emo-text/src/actor.rs`:633 → 毎 tick の再試行ではない（空回しのやり直し）
- `crates/areka-emo-text/src/actor_attach.rs`:126,293,307,416 → T10
- `crates/areka-emo-text/src/actor_attach.rs`:135,179 → P11
- `crates/areka-emo-text/src/actor_present.rs`:57,113,119,125,131,328 → P11
- `crates/areka-emo-text/src/actor_present.rs`:68 → P10
- `crates/areka-emo-text/src/actor_present.rs`:294,647 → P2
- `crates/areka-emo-text/src/actor_scroll.rs`:4 → T10
- `crates/areka-emo-text/src/balloon_overrides.rs`:44 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/canvas.rs`:296,516 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/draw_metrics.rs`:80,255,281,318,392 → 再試行しない（台詞の切れ目まで試し直さない）
- `crates/areka-emo-text/src/layout.rs`:72,203,375 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）（改行の遅延）
- `crates/areka-emo-text/src/layout_scan.rs`:123,130,209,421 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）（改行の遅延）
- `crates/areka-emo-text/src/layout_scan_glyph.rs`:39 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）（改行の遅延）
- `crates/areka-emo-text/src/lib.rs`:70 → P10
- `crates/areka-emo-text/src/lib.rs`:79 → P11
- `crates/areka-emo-text/src/lookahead.rs`:162,169,178,183,213 → 毎 tick の再試行ではない（空回しのやり直し）
- `crates/areka-emo-text/src/marker_surface.rs`:68 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/sink.rs`:24 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/state.rs`:16 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/state_decoration.rs`:683 → P9
- `crates/areka-emo-text/src/viewbox.rs`:6,67,75 → P12
- `crates/areka-emo-text/src/viewbox_draw.rs`:95,96 → P12
- `crates/areka-emo-text/src/viewbox_draw_decoration.rs`:19,20 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/viewbox_draw_record.rs`:57 → P12
- `crates/areka-emo-text/src/viewbox_draw_render.rs`:57 → P12
- `crates/areka-emo-text/src/wrap.rs`:91 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-emo-text/src/writing.rs`:368 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-input/src/lib.rs`:303,477,507,557 → B16
- `crates/areka-kanade/src/schedule/balloon_events.rs`:233,249 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-kanade/src/schedule/resources.rs`:207 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-kanade/src/schedule/sstp.rs`:145 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-kanade/src/schedule/steady.rs`:774 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-kanade/src/schedule/translate.rs`:51,210,215,226,284,303,318 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-kanade/src/schedule/wait_queue.rs`:79 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-kanade/src/shiori/mod.rs`:38 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-mcp/src/handler.rs`:4 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-mcp-bridge/src/service.rs`:543,544 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-nar/src/install.rs`:731 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-nar/src/lib.rs`:70,99 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-parsers/src/balloon/model.rs`:694 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-parsers/src/kv/parse.rs`:12 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-parsers/src/package/resolve_shell.rs`:5 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-parsers/src/sakura/decode.rs`:198 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-parsers/src/shell/model.rs`:5 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-placement/src/chain_finalize.rs`:530,663,667,668 → N3・P13
- `crates/areka-placement/src/chain_realign.rs`:82,268,274,505,520,523,527 → P13
- `crates/areka-placement/src/dpi_sync.rs`:261,277 → N2
- `crates/areka-placement/src/follow/drag_follow.rs`:300 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-placement/src/follow/move_shift.rs`:111 → N2
- `crates/areka-placement/src/follow/move_shift.rs`:137,152,181,281 → I2
- `crates/areka-placement/src/follow/move_shift.rs`:163,177,272 → P6
- `crates/areka-placement/src/follow/window_move.rs`:43,471,483,503,582,621,639 → N2・P6（見送りの経路の分類）
- `crates/areka-placement/src/follow.rs`:181 → N2・P6（見送りの経路の分類）
- `crates/areka-placement/src/measure.rs`:232,237 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-placement/src/resolver.rs`:389,496 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-placement/src/script_balloon.rs`:412,414,425,428,431,435 → 毎 tick の再試行ではない（台本の値を持ったまま、次に置き直す契機で使う）
- `crates/areka-placement/src/spawn.rs`:689,825,826 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-placement/src/transition_diag.rs`:153 → P13（見送りの段の名前）
- `crates/areka-placement/src/transition_diag.rs`:743 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-placement/src/zorder_group_ledger.rs`:728,729 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-runtime/src/adapter.rs`:104 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-runtime/src/assets.rs`:173 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-runtime/src/balloon_visibility.rs`:237,289,323,382,455,465 → T4
- `crates/areka-runtime/src/balloon_visibility_held.rs`:5 → T4
- `crates/areka-runtime/src/balloon_visibility_phase.rs`:688,766 → T4
- `crates/areka-runtime/src/balloon_visibility_timeout_suppression_cases.rs`:578,580,607 → T4
- `crates/areka-runtime/src/balloon_visibility_wait.rs`:125,249 → T4
- `crates/areka-runtime/src/frame/attach.rs`:146,161 → P8
- `crates/areka-runtime/src/frame/attach.rs`:503,553 → P9
- `crates/areka-runtime/src/frame/balloon_offset_follow.rs`:6 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-runtime/src/frame/drain_resnap.rs`:100,112 → B24
- `crates/areka-runtime/src/frame/drain_resnap.rs`:425 → N2
- `crates/areka-runtime/src/frame/drain_resnap.rs`:487,499,504,549,743,761,771,772,773 → P13
- `crates/areka-runtime/src/frame/drain_resnap_defer.rs`:3,17,22,25,29 → P13
- `crates/areka-runtime/src/frame/move_shift.rs`:10,78 → N2
- `crates/areka-runtime/src/frame/scale_text.rs`:47 → T9
- `crates/areka-runtime/src/frame/scale_text.rs`:57,62,82,305 → T4
- `crates/areka-runtime/src/frame/scale_text.rs`:117 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-runtime/src/frame/scale_text.rs`:173 → P9
- `crates/areka-runtime/src/frame/scale_text.rs`:239 → N2
- `crates/areka-runtime/src/frame/scale_text.rs`:302,325 → P10
- `crates/areka-runtime/src/frame/status_report.rs`:112,127 → T9
- `crates/areka-runtime/src/frame/work_area_sync.rs`:11,191 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-runtime/src/frame/work_area_sync.rs`:93 → P7
- `crates/areka-runtime/src/frame/work_area_sync.rs`:199,248 → N2
- `crates/areka-runtime/src/move_cue.rs`:101 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/areka-runtime/src/placement_tests/mod.rs`:11 → テストのファイル
- `crates/areka-runtime/src/placement_tests/transition_judge.rs`:646 → テストのファイル
- `crates/areka-seriko/src/calls.rs`:52,71,117 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-seriko/src/looper_refresh.rs`:104,188,231 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-seriko/src/parts_refresh.rs`:153 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-seriko/src/state.rs`:203 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-session/src/boot_seam.rs`:44,109 → 結線のやり直し・実行系へ委ねる説明（tick ごとではない）
- `crates/areka-session/src/ghost_quit.rs`:30 → B9
- `crates/areka-session/src/ghost_session_handle.rs`:58,69,110 → 結線のやり直し・実行系へ委ねる説明（tick ごとではない）
- `crates/areka-session/src/ghost_session_runtime.rs`:24,58,69 → 結線のやり直し・実行系へ委ねる説明（tick ごとではない）
- `crates/areka-shiori-client/src/charset.rs`:5,47 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-shiori-client/src/error.rs`:92 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-shiori-client/src/helper_select.rs`:78 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-shiori-client/src/lib.rs`:15 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-shiori-client/src/shiori3.rs`:181 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-shiori-host/src/window.rs`:258,396,428,455,456,468 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-sylphya/src/store/read.rs`:83,86,93,98 → ECS の係でない（毎 tick の再試行ではない）
- `crates/areka-sylphya/src/store/write.rs`:242,340 → ECS の係でない（毎 tick の再試行ではない）
- `crates/dola/src/cue/schedule/tests.rs`:110 → ECS の係でない（毎 tick の再試行ではない）
- `crates/wintf/src/api.rs`:228 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/ecs/app.rs`:48 → P4
- `crates/wintf/src/ecs/clickthrough/controller.rs`:42,45,47,108,114,191 → I4
- `crates/wintf/src/ecs/dola/mod.rs`:93,333 → T3（再試行ではない）
- `crates/wintf/src/ecs/drag/state/mod.rs`:50 → I2
- `crates/wintf/src/ecs/graphics/systems/init.rs`:102,169,190 → P2
- `crates/wintf/src/ecs/graphics/systems/surface.rs`:117,159,178,186,207,216,229,235,240,247,253,265,271,279 → P15
- `crates/wintf/src/ecs/graphics/systems/surface_tone.rs`:188 → P3
- `crates/wintf/src/ecs/graphics/visual_manager.rs`:14 → P15
- `crates/wintf/src/ecs/graphics/wuc_resource.rs`:43,120 → P2
- `crates/wintf/src/ecs/layout/hit_test/mod.rs`:154,226 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/ecs/layout/systems/monitor_systems.rs`:165,219,222 → P5
- `crates/wintf/src/ecs/pointer/buffers.rs`:416,425 → I1
- `crates/wintf/src/ecs/pointer/dispatch/mod.rs`:254 → I1
- `crates/wintf/src/ecs/pointer/dispatch/tests.rs`:226 → テストのファイル
- `crates/wintf/src/ecs/widget/bitmap_source/resource.rs`:67 → P2
- `crates/wintf/src/ecs/widget/bitmap_source/tests.rs`:261,265 → テストのファイル
- `crates/wintf/src/ecs/widget/text/draw_labels.rs`:72 → 再試行しない（失敗は記録だけ・同じ失敗を繰り返さない）
- `crates/wintf/src/ecs/widget/text/typewriter_draw.rs`:174 → 再試行しない（失敗は記録だけ・同じ失敗を繰り返さない）
- `crates/wintf/src/ecs/widget/text/typewriter_layout.rs`:106,114 → T6
- `crates/wintf/src/ecs/window/window_band.rs`:10 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/ecs/window/window_pos/mod.rs`:72,96,221,222,274 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）（SWP_DEFERERASE の旗）
- `crates/wintf/src/ecs/window/window_pos/tests.rs`:49,110,120,168 → テストのファイル
- `crates/wintf/src/ecs/window/zorder_chain.rs`:12 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/ecs/window/zorder_chain_apply_exec.rs`:170,171 → 再試行しない（失敗は記録だけ・同じ失敗を繰り返さない）
- `crates/wintf/src/ecs/window/zorder_pair.rs`:727,728,893,930,931 → 再試行しない（失敗は記録だけ・同じ失敗を繰り返さない）
- `crates/wintf/src/ecs/window/zorder_pair_establish.rs`:30,35,99 → 再試行しない（失敗は記録だけ・同じ失敗を繰り返さない）
- `crates/wintf/src/ecs/window/zorder_pair_maintain.rs`:33,171,265,318,322,512 → P14
- `crates/wintf/src/ecs/window_proc/lifecycle.rs`:234 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/ecs/window_proc/mouse_click.rs`:101 → I1
- `crates/wintf/src/ecs/window_proc/mouse_move.rs`:182,290,348 → 窓の手続きの中で済む（tick の外）
- `crates/wintf/src/ecs/window_proc/window_pos.rs`:418 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/ecs/world/mod.rs`:342,343,351,354,356 → P3・P15（係の登録の行）
- `crates/wintf/src/ecs/world/tick_wake.rs`:29,139 → P2（旗の説明）
- `crates/wintf/src/runtime/message_loop.rs`:13 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/runtime/tick_bridge.rs`:167 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）（DwmFlush の説明）
- `crates/wintf/src/runtime/window_factory.rs`:59 → 再試行しない（印を外す所が無い）
- `crates/wintf/src/runtime/wndproc_bridge.rs`:6 → 語の別の意味（委ねる・遅延・やり直しの説明で、毎 tick の再試行ではない）
- `crates/wintf/src/runtime/wndproc_bridge.rs`:80,161 → C3

##### 次（門の周）

1. 門を入れた走り（`AREKA_TICK_GATE=1`・印あり・rank の 7 分）を 1 本採り、`[tick]` の `skipped` と判定の `tick_skip_ratio` で省略率を測る（待機には背景の結果が来ないので、穴が残っていても省略率は変わらない）。
2. その後で、上の穴（N2・T8・T11・C3・P3・P5・P6・P8・P10・P11・P13・B1〜B25、T6 は扱いを決める）を直して決定論テストで固め、門を既定で入れる。既定を入れる場所（wintf の `EcsWorld::new` か、areka の `tick_gate_config`）もこのとき決める。`AREKA_TICK_GATE=0` で戻せる安全弁は残す。
   - P11 は 2 つの腕を決定論テストで固める: 作っている途中の窓（`expected`）を待つ間に `REARM` が立つ腕と、資産の失敗などで `scope_add.rs` の `fail_scope` が待ちを捨てた後は待ちが残らない（`REARM` を立て続けない）腕。
3. 交互の測り（A＝門なし・B＝門あり）と FINAL へ。

#### 周 7（門の周）・省略率の測り（門を環境変数で入れた走り・採否の走りではない）

- これは採否の走りではない。門の既定は今も切で、`AREKA_TICK_GATE=1` を環境変数で渡して門を入れた順位付けの走り（印あり・`short`・7 分）を 1 本採り、門を入れたときに待機の画面更新がどれだけ省かれるかを測った。A と B を交互に採っていないので、CPU の値は採否に使わない（参考）。周 6 の一覧の穴（背景の結果ほか）はまだ直していない。待機には背景の結果が来ないので、省略率は穴の有無で変わらない。
- 台帳: 周 6 の記録の後に `set-phase WAIT_RANK --iteration 7` で周 7 を始め、回収して `RANK` にした。
- 走り: `target\perf-loop\idle-cpu-load\iter-7\rank`（写しは `results\iter-7\rank\`）。実行体は aa56e320f から作った release（sha256 `77C54AA2…`）。カーソルは (8,8)。SSP は走りの直前に起こし、ゴーストがえも？？であることを確かめ、走りの後に `\-` で落とした。`run.log` の頭に `[set_tick_gate] tick gate enabled=true` と `[tick_gate_config] AREKA_TICK_GATE=1 -> gate=true` がある。

| 項目 | 値 |
|---|---|
| 省略率（判定の `tick_skip_ratio`・418 窓） | 0.939 |
| 省略率（`[tick]` の 61 窓目から・回した 2,121 回・省いた 41,027 回） | 0.951 |
| 回した回のうち心拍 | 1,106 回（約 52%・残り約 1,015 回は旗か期限で起きた回＝毎秒約 2.8 回） |
| 定常のアイドル CPU（`steady_mean`・p50／p95） | 1.69%（1.55／6.23） |
| `perf(process)` | 1.38% |
| SSP の CPU（平均・p50／p95） | 2.14%（1.56／4.67） |
| areka の WorkingSet（private） | 278.17 MB（246.37 MB） |
| SSP の WorkingSet | 80.17 MB |
| ⑴ の p95・⑵ catch-up・⑶ allocs | 166.697ms（108 本）・0・0 |
| 内訳 | `tick_fixed` 0.06%・`task_pool` 0.00%・`seriko` 0.54%・`clickthrough` 0.27%・`ui_outside_tick` 0.21%・`other` 0.16% |

- 参考の並び（交互ではない）: 同じ印ありの門なしの rank は、周 4 で 3.50%（`iter-4\rank`）・6.35%（`rank-reused-before-frame-cost`）、周 3 で 3.89%。走りごとの水準のずれ（約 ±2 点）があるので、差は門の周の交互の測りで決める。
- 待機中の見送り・預かりの記録: 周 6 の一覧の診断の語（連鎖の確定と並べ直しの見送り・move のずれの見送り・台本のバルーンの見送り・モニタ 0 台・`text_slot_view` が None・`present_frame` の失敗・未解決の actor・文字の層の借りの不成立・DPI の待ち・見張りの印・届けの借りの不成立・move の預かり・drain の上限）はどれも 0 件。`chain_finalize` の行は起動 4 秒目の確定の 1 行（INFO）だけ。WARN は 3 行（起動の SHIORI の版の注記・バルーンの折り返しの注記・終わりの強制終了）、ERROR は 0 行。

##### 回した 1 回の所要が約 4 倍に見える理由（積み残しではない）

- 見え方: `[frame_cost]` の 1 回あたりは、文字の相 170.4µs・drain 118.1µs・21 の相の計 372.0µs（周 4 の門なしの rank は 27.4µs・5.3µs・74.6µs）。`[tick]` の壁時計も 1 回あたり約 1,120µs（門なしは約 270µs）。
- 1 秒あたりに直すと減っている（`[frame_cost]` の 61 窓目から）:

| | 回数/秒 | 21 の相の計 µs/秒 | 文字 µs/秒 | drain µs/秒 | 可視性 µs/秒 |
|---|---|---|---|---|---|
| 周 4 の rank（門なし） | 120.0 | 8,955 | 3,293 | 637 | 1,798 |
| 周 7 の rank（門あり） | 5.9 | 2,183 | 1,000 | 693 | 210 |

- 話している窓（drain が 200µs を超えるか文字が 1 回 60µs を超える窓）と、話していない窓に分けると: 話している窓は、門なし 120.5 回/秒で文字 4,171µs/秒・drain 1,495µs/秒、門あり 8.7 回/秒で文字 2,046µs/秒・drain 1,510µs/秒。話していない窓は、門なし文字 2,838µs/秒・drain 175µs/秒、門あり 4.0 回/秒（心拍）で文字 142µs/秒・drain 11µs/秒。
- 読み: drain の 1 秒あたりの仕事は門の有無で同じ（話している窓で 1,495 と 1,510）。届く SERIKO のコマと表示指令の数は変わらず、省いた回の分が後の回に溜まって増えてはいない。1 回あたりが増えたのは、門なしでは毎秒 120 回のうち大半を占めていた何もしない回（文字の相で約 25µs）が消え、平均が仕事のある回（字が現れる期限・表示指令の到着）だけになったため。門ありの 1 回あたりの分布も二つの山（話していない窓は 1 回 50µs 未満が 247 窓、話している窓は 1 回 150〜500µs が 80 窓）。話している窓は OnSecondChange のトーク（例 23:55:42〜47）と重なる。
- 積み残しの道の確かめ: 字の時刻は期限（`arm_deadline`）で起きるので、字ごとに 1 回ずつ回る（周 6 の T4）。1 秒あたりの文字の仕事は門ありの方が小さい（何もしない回の分だけ）。コマ送りの時刻・回数は変えていない。直しは要らない。
- `[tick]` の壁時計も同じ: 1 秒あたりでは門なし約 32.4ms（270µs × 120 回）、門あり約 7.9ms（1,120µs × 7.07 回）。

##### 開発者の決め（門の周）と直しの 2 つの山

- 決め: 門の正しさは wintf の持ち物（文字送り T6 も直す）。背景のスレッドの結果は wintf の公開の口（`TickWaker`・`WakingSender`・`waking_channel`）で知らせ、アプリは起床の旗に直に触らない。門の有効は公開の API（`EcsWorld::set_tick_gate`）で、wintf の既定は無効、areka は組み立て時に有効にし `AREKA_TICK_GATE` は上書きにだけ残す。areka で門を有効にするのは最後。中身は design.md の「刻みを省く門の公開の口（wintf）」の節。
- 直しは 2 つに分けて見てもらう。山 1 は wintf の口と中の直し、山 2 は areka の結線（N2・T8・P6・P8・P10・P11・P13・T11・B1〜B24、最後に門を有効にする）。

##### 山 1（wintf の口と中の直し）

| 行 | 直し | テスト（兄弟のファイル） |
|---|---|---|
| 口 | `world/tick_waker.rs` を足す。`TickWaker`（`wake`・`wake_after`・`wake_at`）・`WakingSender`（送ってから起こす）・`waking_channel`。公開の口が立てる旗は `APP`（ビット 5）で、旗は 10 本のまま。`APP` は以前の `PRESENT`（areka の表示の受け渡しが立てていた）の改名で、tick の中の areka の起こしと背景の起こしを同じ口が立てるので 1 本にまとめた（別の旗 `BACKGROUND` は足さない）。`tick_wake` は `pub(crate)`。試しの口 `tick_waker::testing`（`lock`・`clear`・`woken`・`due_by`）は機能 `test-support` の中だけ | `tick_waker_tests.rs` 6 本（`wake` の旗・`wake_after` の期限・届いた送りの旗と値・受け手が居ない送りは値を返す・`wake_at` の期限・試しの口が読む跡）。旗の表と総なめ（147,456 通り）は 10 本のまま |
| B25 | `WintfTaskPool` の送り口 `CommandSender` を `WakingSender` にした（プールの結果は送るだけで起こす） | `task_pool_tests.rs` `a_command_sent_from_a_task_wakes_the_next_tick` |
| T6 | `update_typewriters` が再生中のトークの次の時刻（`TypewriterTalk::next_due`）を期限に預ける。配置の控え（`TypewriterLayoutCache`）を作ったとき・トークを入れたとき・再開・飛ばしでは `REARM`（控えの無い再生中のトークに毎フレーム立てる形は取らない。控えを作れないトークが門を開けっ放しにするため） | `typewriter/tests/wake.rs` 6 本（次の時刻の算定 2・期限を預ける・控えを作ったとき・入れたときと再開・飛ばし） |
| C3 | tick の中で届いたメッセージは、5 種に限らず `wake_bits_for_message` の旗を立てる（`drag/reentry.rs`） | `reentry_tests.rs` `messages_outside_the_five_kinds_still_raise_the_wake_bits` |
| P3 | `lose_present` が `GRAPHICS` を立てる（`graphics/composite.rs`） | `composite_tone_tests.rs` `lost_present_wakes_the_next_frame` |
| P5 | モニタが 0 台のとき `REARM` を立てて次の画面更新で読み直す（`apply_monitor_snapshot`） | `monitor_systems_tests.rs` `empty_snapshot_asks_for_the_next_frame_to_read_again` |
| 名簿 | wintf の旗を立てるファイルの名簿を 16 件にした（`composite.rs`・`monitor_systems.rs`・`typewriter/mod.rs`・`typewriter_layout.rs`・`tick_waker.rs` を足す） | 既存の双方向の照合 `the_wintf_table_lists_every_file_that_marks_the_wake` |

- 変異の確かめ: 文字送りの期限を預ける行を消すと `a_playing_talk_arms_the_time_of_its_next_glyph` が赤、`WakingSender::send` の起こす行を消すとプールと口の 2 本が赤、`TypewriterTalk::skip` の `REARM` を消すと `skipping_a_talk_asks_for_the_next_frame` が赤。
- `cargo test -p wintf` は全部緑。areka の各クレートと wintf の例は組み上がる（`CommandSender` の型を替えても呼び手は `send` と複製だけ）。

##### 山 2（areka の結線と門を入れる）

areka の tick の中の系も公開の口を使う（案 (i)）。結び方は design.md の「刻みを省く門の公開の口（wintf）」の節の 3 つ（受け口は送れた後に起こす・areka が作る線は `waking_channel`・wintf に依存しないエンジンは `areka_actor::delivered`）。

| 行 | 直し | テスト（兄弟のファイル） |
|---|---|---|
| 移し替え | areka の各クレートの `tick_wake::mark`・`arm_*` を `TickWaker` の `wake`・`wake_after`・`wake_at` へ移した。テストの跡読みは `tick_waker::testing` | 既存の各テスト（錠は `testing::lock`） |
| N2 | 拡大率の食い違いを待つ間（`apply_dpi_phase_gate` の待ちの腕）は次のフレームを起こす（`dpi_sync.rs`） | `dpi_sync_tests.rs` `holding_wakes_the_next_frame` |
| P6 | 材料が欠けて当てるのを見送ったら次のフレームを起こす（`follow/move_shift.rs` の 2 か所） | `follow_move_shift_tests.rs` `a_skipped_shift_wakes_the_next_frame` |
| P8 | 門の準備が整わず資産を持って待つ間は次のフレームを起こす（`frame/attach.rs`） | `frame_attach_tests.rs` `waiting_at_the_gate_with_assets_wakes_the_next_frame` |
| P10 | 文字の相で `present_frame` が失敗したら次のフレームを起こす（`frame/scale_text.rs`） | `frame_receiver_wake_tests.rs` `a_failed_present_in_the_text_phase_wakes_the_next_frame` |
| P11 | 作っている途中の窓（`expected`）を待つ間は次のフレームを起こす（`actor_present.rs`） | `actor_forget_tests.rs` `an_expected_actor_wakes_the_next_frame_while_unresolved`・`scope_add_tests.rs` の待ちの検査 |
| P13 | 連鎖の確定と並べ直しを見送る間は、止まりの診断を報告するまで（600 巡）次のフレームを起こす（`drain_resnap_defer.rs`・`chain_realign.rs`） | `frame_chain_finalize_tests.rs` `a_deferred_finalize_wakes_the_next_frame_until_the_report`・`frame_chain_realign_tests.rs` `a_deferred_realign_wakes_the_next_frame` |
| T11 | ほかの席の窓を待つ `\![move]` の預かりの間は次のフレームを起こす（`frame/move_hold.rs`） | `move_base_wait_tests.rs` `a_move_waiting_on_another_seat_wakes_the_next_frame` |
| T8 | メニューの問い合わせの期限（1000ms）に起きるよう `wake_after` を預ける（`menu/trigger.rs`） | `trigger_flow_tests.rs` `a_pending_query_arms_a_wake_at_its_deadline` |
| B1〜B4・B6 | 台本の指令の受け口（切り替え・ゴーストの切り替え・reload・readme・ユーザーの中断）は送れた後に起こす | 名簿 `AREKA_PRODUCERS`（双方向の照合） |
| B5・B12〜B15 | インストール・更新・根の選択の線を `waking_channel` で作り、送り口の型を `WakingSender` にした | 名簿 `AREKA_PRODUCERS` |
| B7・B8・B10 | 資産の組み立ては送った後の手で起こす（`switch_assets.rs`）。写し（`switch_copy.rs`）と席の片付け（`seat_reaper.rs`）は `waking_channel` | 名簿 `AREKA_PRODUCERS` |
| B9・B11・B16〜B22 | `areka-actor` に配送の呼ばれ口（`install_delivery_hook`・`delivered`）を足し、`ReplySender` は `Drop` で呼ぶ（送った返事も、送らずに落ちた返信端も）。kanade の知らせ（`notify_stop`・`send_notice`）・保存の失敗（`areka-sylphya` `guardian.rs`）・MCP の要求（`areka-mcp` `tools/bridge.rs`）は届けた後に呼ぶ。areka は起動の早い段階で呼ばれ口へ `TickWaker::wake` を結ぶ（`tick_gate_config::install_delivery_wake`） | `areka-actor` `delivery_tests.rs` 4 本・`areka-kanade` `actor_stop_delivery_tests.rs` 3 本・`tick_gate_config_tests.rs` `the_delivery_hook_wakes_the_next_tick`（フックを導入すると同じ実行体の返信端がすべて旗を立てるので、導入はせず結ぶ先の関数を見る）・名簿 `DELIVERY_REPORTERS`（呼出の数） |
| B23 | MCP の後回しの待ちが残る間は `poll_later` が次のフレームを起こす（送る側の無い待ちを含む。待ちは MCP の側の上限で捨てられるので有界） | `mcp_tests.rs` `a_wait_left_after_polling_wakes_the_next_frame` |
| B24 | 1 回で汲む上限（1024）に当たったら次のフレームを起こす（`frame/drain_resnap.rs`） | `drain_resnap_tests.rs` `hitting_the_cap_wakes_the_next_frame` |
| 門を入れる | areka は起動時に `set_tick_gate(true)` を据える（`tick_gate_config::apply`・既定 `TICK_GATE_DEFAULT`＝有効）。`AREKA_TICK_GATE`（`1`・`0`）は上書き（A/B と安全弁）としてだけ残す | `tick_gate_config_tests.rs` `the_gate_is_on_unless_the_env_turns_it_off` |

- 名簿 `AREKA_PRODUCERS` は 42 行（公開の口を使う本番ファイルと呼出の種類ごと）。逆向きの照合が、口を使うのに名簿に無いファイルを赤にする。
- 門の周より前の調べの表（「背景の結果」ほか）に出る旗 `PRESENT` は、今の `APP`。

##### 確かめと交互の比べ（採用）

- 全体テスト: `cargo test --workspace --no-fail-fast` 16,366 本緑・0 赤・80 無視、整形の検査も緑（コミット 3695b2a13）。
- 見た目の追随: `FOLLOWUP RESULT overall=PASS clickthrough=PASS drag=PASS dpi=PASS balloon_follow=PASS`（3695b2a13 の release・`AREKA_TICK_GATE=unset -> gate=true`）。
- 交互の比べは A＝aa56e320f（門を入れる前のコミット・門は無効）、B＝3695b2a13（門は既定で有効）。A の実行体は `git archive` で書き出したツリーから同じ release の設定（`line-tables-only`・32bit の SHIORI の手伝いつき）で組んだ。4 本とも走る直前に SSP を起こし（ゴーストはえも？？）、カーソルを (8,8) へ退け、走った後に SSP を `\-` で閉じた。

| 走り | 側 | areka CPU 定常の平均 | p50 | 回した tick/秒 | 省いた割合 | 回した 1 回の壁時計 | 1 秒あたりの壁時計 | SSP CPU | SSP WS | areka WS | 毎フレームの処理（回数・1 回・1 秒あたり） |
|---|---|---|---|---|---|---|---|---|---|---|---|
| A1 | A | 4.73% | 3.11% | 120.02 | 0.000 | 278µs | 33.3ms | 1.88% | 78.27MB | 279.25MB | 50,257 回・76.5µs・9.18ms |
| B1 | B | 2.20% | 1.56% | 7.65 | 0.936 | 1,099µs | 8.41ms | 1.55% | 78.54MB | 277.52MB | 3,208 回・308.7µs・2.36ms |
| A2 | A | 6.87% | 6.22% | 120.02 | 0.000 | 277µs | 33.3ms | 1.81% | 78.34MB | 278.38MB | 50,259 回・73.9µs・8.86ms |
| B2 | B | 4.66% | 4.66% | 7.53 | 0.937 | 1,081µs | 8.14ms | 2.27% | 78.13MB | 278.41MB | 3,156 回・297.0µs・2.24ms |

- 比べの結果: `PERF-COMPARE RESULT verdict=ADOPTED delta=-2.37 noise=2.14 code=0`（A の平均 5.80%・B の平均 3.43%・ばらつきは |A1−A2|）。差がばらつきの外なので、ばらつきが測り直しの閾値（1.0）を超えていても測り直さない（採否は変わらない）。
- 副の指標: 画面更新の間隔の p95 は A 161.0ms・B 161.2ms、取り返しと割り当ては両側とも 0。
- 内訳の差（`iter-7\breakdown-compare.txt`）: `tick_fixed` 3.71% → 0.86%（−2.85）、`task_pool` 0.18% → 0.01%（−0.17）、`ui_outside_tick` 0.78% → 0.67%（−0.11）、`clickthrough` 0.28% → 0.36%（+0.08）、`seriko` 0.52% → 0.63%（+0.11）。`apply`・`compose`・`present`・`other` は ±0.02 以内。
- 引き取った範囲: `tick-gate-adoption` からは、公開の `EcsWorld::set_tick_gate`、areka の `tick_gate_config` で門を既定で有効にすること（`AREKA_TICK_GATE` は上書きに残す）、穴 T6・C3・P3・P5・N2・P6・P8・P10・P11・P13・T11・T8 の直し。`background-result-tick-wake` からは、`TickWaker`・`WakingSender`・`waking_channel`、`areka_actor::delivered` と `ReplySender` の Drop の口、穴 B1〜B25 の直し。
- A1 と A2 の差 2.14 は、ほぼ全部が tick の固定費（1.46% → 5.96%）に乗っている。tick の数と 1 回の壁時計は同じなので、UI スレッドの CPU の割り付けの揺れと見ている（確かめていない）。
- メモリ: areka の WS は短い走り（約 5 分の窓）の中で両側とも増える（A 0.788・0.772 MB/分、B 0.462・0.566 MB/分。内訳の `growing=yes`）。門を入れる前からあり、門でおよそ半分になる。原因はまだ調べていない。
- 生の結果: `results/iter-7/`（`compare.txt`・`compare.json`・`breakdown-compare.txt`・`followup.txt`・`legs-frame-cost.txt`・走りごとの `judge.txt`・`breakdown.txt`・`run-meta.txt`）。

#### 周 7 の後: 待機の WorkingSet の増えを長い走りで見る（`memlong-1`・計測 1 本・直しなし）

上の短い走りで出た WS の増え（0.46〜0.79 MB/分）が頭打ちになるかを、25 分の走りで確かめた。直しはしていない。

- 走り: 3695b2a13 の release（`iter-7\bin-B`・門は既定で有効）、`long`（25 分）、印なし（`rust_log_profile = marks-off`）。走る直前に SSP を起こし（ゴーストはえも？？）、カーソルを (8,8) へ退け、走った後に SSP を `\-` で閉じた。1500.8 秒・CPU の採取 100 点・終了コード 0・台本の再生 131 回（`steady_talk`）。
- 呼び方: `pwsh -NoProfile -File tools\perf\invoke-perf-run.ps1 -Profile long -Build release -GhostRoot <emo2 の folder=> -BalloonRoot <balloon.emo2-kakukaku=> -OutDir target\perf-loop\idle-cpu-load\iter-7\memlong-1 -AutoQuiet -Goal idle-cpu-load -BinDir target\perf-loop\idle-cpu-load\iter-7\bin-B -Companions ssp -CompanionGhost emo2`（パスは実際には絶対パスで渡した）。内訳は `python tools/perf/idle-breakdown.py run <出力先>`、判定は `python tools/perf/judge-perf.py <出力先>\run.log <出力先>\cpu.csv --mode verdict --build release`。
- 出どころ: `target\perf-loop\idle-cpu-load\iter-7\memlong-1\procs.csv`（15 秒刻み）。`judge.txt`・`breakdown.txt`・`run-meta.txt` は `results/iter-7/memlong-1/` へ写した。

##### 先に見た短い走りの形（周 7 の 4 本と順位付けの 1 本）

- 起動の直後（最初の 15 秒）に約 +32 MB の段があり、これはウォームアップの中。定常の窓では、約 +1.6 MB 増えて 15〜30 秒で戻る山が 1 本に 2〜4 回あり、ときどき約 +1.0〜1.7 MB の段が戻らずに底が上がる。
- 1 分ごとの private の底は、A1 で 245.5 → 246.7 → 246.7 → 248.0 → 249.1 → 249.1 MB、順位付けの走りで 244.9 → 245.2 → 245.3 → 246.6 → 246.7 → 246.8 MB（最後の 3 分は平ら）。7 分の走りでは、頭打ちか増え続けかを分けられない。
- この待機は台本が多い。emo2 は 15〜30 秒ごとに OnSecondChange で話し（1 本に約 36 回）、そのたびにバルーンを隠して出し直す。山は台本の始まりの少し後に出るが、全部の台本の後に出るわけではない。
- MCP の記録の置き場（`areka_session::log_history`）は種別ごとに 1000 件の上限があり、1 本に入る台本の記録は約 19 件なので、増えの元ではない。

##### areka の 1 分ごとの底（MB・その分の中の最小）

| 分 | 1 | 3 | 5 | 8 | 10 | 12 | 15 | 18 | 20 | 21 | 24 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `private_bytes` | 246.9 | 245.5 | 247.1 | 247.2 | 247.6 | 247.6 | 247.7 | 247.9 | 247.9 | 248.2 | 248.2 |
| `working_set_bytes` | 278.1 | 276.9 | 278.8 | 279.1 | 279.4 | 279.5 | 279.7 | 280.0 | 280.1 | 280.3 | 280.4 |

- `working_set_bytes` − `private_bytes` は走りを通して約 32 MB（31.9〜32.2 MB）。増えは全部 private のヒープにある。
- 底の上に、約 +1.5 MB 増えて戻る山が短い走りと同じく乗る。分の中の最大は 249〜250 MB に届き、走りの最後の採取（250.04 MB）もこの山に当たる。

##### 傾き（MB/分・最小二乗）

| 窓 | `private_bytes` | `working_set_bytes` |
|---|---|---|
| 最初の 10 分（1.0〜10.8 分） | 0.109 | 0.181 |
| 最後の 10 分（14.8〜24.8 分） | 0.064 | 0.080 |
| 定常の全体（1.0〜24.8 分） | 0.065 | 0.102 |

- 道具の行は `ws slope_mb_per_min=0.102 range_mb=5.23 growing=yes`（`breakdown.txt`）。0.1 MB/分の線をわずかに超える。
- 5 分から 24 分までの底の増えは約 1.1 MB で、その間の台本は 108 回。台本 1 回あたり約 10 KB で、1 つの山（約 1.5 MB）より小さい。
- 同じ走りの SSP（えも？？）の `private_bytes` は 48.8 → 56.6 MB で、傾きは最初の 10 分 0.415 MB/分・最後の 10 分 0.183 MB/分・全体 0.357 MB/分（`working_set_bytes` は 77.2 → 84.4 MB・全体 0.312 MB/分）。同じ条件で SSP の方が速く増える。

##### 判断

- 短い走りの 0.46〜0.79 MB/分は、起動の後の落ち着きと、6 分の窓に入った山が大半だった。25 分では 0.06〜0.08 MB/分まで下がり、後半は前半の約半分の速さになる。
- ただし底はまだ少しずつ上がっており（約 0.06 MB/分）、25 分の中で頭打ちになったとは示せていない。台本ごとに数 KB ずつ残り、その増え方が鈍っていく形で、割り当て器の落ち着きに見えるが、確かめていない。
- 原因の調べと直しは新しい spec `idle-memory-growth`（brief は 1bdcfdc99）へ渡す。本 spec では記録だけで閉じ、コードは変えない（WorkingSet を縮める直しをしないのは §5 の「目標と直し」と同じ）。

##### 同じ走りの CPU（⑷a・⑷b）

- ⑷a は合格（定常の平均 2.62%・上限 3.0%・採取 96 点・1425 秒）。
- ⑷b（20 分を超えて上がり続けない）は不合格。後半窓の傾きは +0.0596 %/分で上限 0.05 %/分をわずかに超えた。もう 1 つの条件の末尾窓 − 中間窓は 3.30% − 3.24% = +0.07% で上限 0.3% の内。
- 目標定義（`tools/perf/goals/idle-cpu-load.toml`）は最終判定の水準を `long_profile = "short"`、最終判定の判定式を `final_criteria = ["4a"]` にしている。このため ⑷b は本 spec の完了の条件に入らず、この結果は記録だけにする。
- ⑴〜⑶ は合格（系列 TargetId(0)/1000 の p95 161.6ms・定常の取り返し 0 件・新しい割り当て 0）。

#### 最終判定（FINAL・2026-12-06・目標に届いた）

- 走り: release を 2 本、印なし（`marks-off`）、`short`。2 本とも走る直前に SSP を起こし（ゴーストはえも？？）、カーソルを (8,8) へ退け、走った後に SSP を `\-` で閉じた。実行体は HEAD（61102d75f・コードは 3695b2a13 と同じ）から作った同じもの（`sha256=bdbc56ed…`・門は既定で有効・`AREKA_TICK_GATE=unset -> gate=true`）。出力は `final-20261207\release-1`・`release-2`（`-Date 20261207` で名付けた。判定の写しは `results/final-20261207/`）。

| 走り | 定常のアイドル CPU（⑷a） | ⑴ の p95 | ⑵ catch-up | ⑶ allocs | SSP の CPU | SSP の WorkingSet | areka の WorkingSet |
|---|---|---|---|---|---|---|---|
| release-1 | 0.71%（合格） | 161.040ms（合格） | 0 件（合格） | 0（合格） | 1.36% | 78.71 MB | 277.82 MB |
| release-2 | 1.62%（合格） | 161.047ms（合格） | 0 件（合格） | 0（合格） | 1.42% | 78.98 MB | 277.80 MB |

- 走った後の静かさの確かめは 2 本とも `verdict=QUIET`（機械全体の CPU の平均 2.3%・3.3%）。⑷b は 20 分に満たないので適用外。
- 総合: `final overall=PASS criteria=4a worse=-`。⑷a は 2 本とも上限 3.0% の内。
- BASELINE（`baseline-20261205\release-1`・`release-2`）との比べ（`final-20261207\vs-baseline-release\compare.txt`）: 定常のアイドル CPU の平均 6.45%（6.48・6.42）→ 1.17%（0.71・1.62）、差 −5.28 点、ばらつき 0.30（床。|A1−A2| は 0.06）。副の指標は画面更新の間隔の p95 が 161.255ms → 161.043ms（改善）、取り返しと割り当ては両側とも 0（同等）。悪くなったものは無い（`verdict = ADOPTED`）。
- 台帳: `PERF-LOOP FINAL: GOAL_MET run=46098416 idle_cpu=1.17 judge=PASS iters=7 commits=2`（`idle_cpu` は release の 2 本の定常のアイドル CPU の平均 0.71% と 1.62% の平均）。

##### 最初の 1 本目（採り直した・`release-1-NOTQUIET-20261206034301904`）

- 最初に採った 1 本目は、走りそのものは終わった（421 秒・CPU の採取 28 点・`gate=true`）が、走った後の静かさの確かめで性能カウンタ `\Processor(_Total)\% Processor Time` が読めず、`check-quiet` が終了コード 4 を返した（`quiet-after.txt` は `verdict=MEASURE_FAILED`・`reason=counter_read_failed`・`machine_cpu_mean_pct=n/a`・`heavy_processes_found=0`）。perf-loop はここで 4 で止まり、判定と写しまで進まなかった。
- この 1 本の数値（手で `judge-perf.py --mode verdict --build release` を回したもの）: ⑷a 1.62%（合格）・p50 1.55%・⑴ の p95 160.971ms・⑵ 0 件・⑶ 0、SSP の CPU 2.59%・SSP の WorkingSet 78.31 MB・areka の WorkingSet 277.86 MB。走る前の静かさの確かめは `QUIET`。
- 道具の `-Resume` は、走った後の確かめが `QUIET` でない走りを使い回さず、`release-1-NOTQUIET-<時刻>` へ退けて採り直す。この走りを数えるには、道具の外で release-2 を採り、判定・BASELINE との比べ・写しを手で行う必要があった。手の段を証跡の鎖に入れるより 1 本多く走らせる方が安いので、道具の決まった道で 1 本目から採り直した（進行役の決め）。退けた出力先は消さずに残してある。
- 確かめの道具は、カウンタが 1 回読めないだけの終了コード 4 を採り直さずに止まる（静かでない 2 は待って確かめ直す）。4 も同じ回数の内で確かめ直すのが小さな直しだが、本 spec では道具を変えず、申し送りだけにする。

##### メモリ

- 2 本とも areka の WorkingSet は窓の中で増える（`ws slope_mb_per_min` 0.586・0.696・`growing=yes`）。周 7 の後の 25 分の走りと同じ形で、原因の調べと直しは `idle-memory-growth` へ渡してある。本 spec の完了の条件には入れない。

## 7. 件 2

出どころ: 長い間隔と `held_by` は `python tools/perf/idle-breakdown.py gaps <走り>`（各フォルダの `gaps.txt`）。間隔の中の tick の窓と、間隔の前後の台本と SERIKO の動きは、同じフォルダの `run.log` の `[tick] kind=window` の行（`ticks`・`skipped`・`heartbeat`・`max_us`）と、`kanade: 応答にスクリプト`・`areka_seriko` の `loop 抽選発火`・`loop 末尾残留`・`bind 適用`・`bind から外れた`・`loop 停止` の行を時刻で並べて読んだ。分けの規則は設計の前提 A10（tick が重なる間隔では apply・compose・present を和に足さない）。走りは節 1 の 4 本（SSP の emo2 と同時）で、SSP を止めた走りは取っていない。

```powershell
python tools/perf/idle-breakdown.py gaps <W>\target\perf\idle-cpu-load\b61-marks-1
python tools/perf/idle-breakdown.py gaps <W>\target\perf\idle-cpu-load\b61-marks-2
python tools/perf/idle-breakdown.py gaps <W>\target\perf\idle-cpu-load\b61-nomarks-1
python tools/perf/idle-breakdown.py gaps <W>\target\perf\idle-cpu-load\b61-nomarks-2
```

### 間隔の数（系列 TargetId(0)/1000・上限 172.5ms）

| 走り | 本数 | p50 | p95 | 最大 | 上限を超えた間隔（割合） |
|---|---|---|---|---|---|
| brief の SSP なし（`target\perf\inv49-idle`） | 103 | — | 167.1ms | — | — |
| brief の SSP と同時（`target\perf\inv49-pair\areka`） | 98 | 158ms | 883.7ms | 8,191ms | — |
| 1 `b61-nomarks-1`（印なし） | 132 | 152.449ms | 166.599ms | 4,874.960ms | 3 本（2.3%） |
| 3 `b61-nomarks-2`（印なし） | 98 | 153.164ms | 169.599ms | 3,883.124ms | 3 本（3.1%） |
| 2 `b61-marks-1`（印あり） | 91 | 152.808ms | **692.732ms** | 5,299.692ms | 5 本（5.5%） |
| 4 `b61-marks-2`（印あり） | 115 | 158.255ms | 169.022ms | 7,883.665ms | 4 本（3.5%） |

- 今回の 4 本の数は各 `gaps.txt` の先頭行（`count`・`p50_ms`・`p95_ms`・`max_ms`）で、節 2 の `judge-verdict.txt` の ⑴ と同じ。brief の 2 本は brief の数の写し（そのフォルダはこのワークツリーに無い）。
- 直した後の数は次の 4 行（BASELINE の 2 本と FINAL の 2 本・SSP の emo2 と同時・印なし）。

| 走り | 本数 | p50 | p95 | 最大 | 上限を超えた間隔 |
|---|---|---|---|---|---|
| 直す前の対 `baseline-20261205\release-1`（印なし・門は無効） | 89 | 158.201ms | 161.132ms | 169.581ms | 0 本 |
| 直す前の対 `baseline-20261205\release-2`（印なし・門は無効） | 114 | 158.314ms | 161.377ms | 162.096ms | 0 本 |
| 直した後 `final-20261207\release-1`（印なし・門は既定で有効） | 71 | 158.273ms | 161.040ms | 161.518ms | 0 本 |
| 直した後 `final-20261207\release-2`（印なし・門は既定で有効） | 76 | 158.226ms | 161.047ms | 162.415ms | 0 本 |

- 出どころ: 4 本とも `python tools/perf/idle-breakdown.py gaps target\perf-loop\idle-cpu-load\<baseline-20261205 か final-20261207>\release-<1 か 2>` の `gaps.txt` の先頭行（系列 TargetId(0)/1000・上限 172.5ms）。FINAL の 2 本の ⑴ の p95（161.040ms・161.047ms）は `results/final-20261207/release-<1・2>/verdict.txt` と同じ値。`gaps.txt` は `target\` の下の走りのフォルダにあり、`results/` へは写していない。
- 上の表の「直す前」は節 2 の `b61-*` の 4 本ではなく、改善ループの BASELINE の 2 本。`b61-*` の 4 本（上の表）では 3〜5 本あった 172.5ms 超の間隔（最大 7,883.665ms）が、BASELINE と FINAL の 4 本には 1 本も無い。`b61-*` と BASELINE・FINAL では実行体・カーソルの退避・⑴ の窓の切り方（0.6.0）・走る直前に SSP を起こす手順が違い、長い間隔が消えた理由は切り分けていない。
- 直した後の p95 は BASELINE の 2 本の p95（161.132ms・161.377ms）と同じ水準。本数の違い（71・76 と 89・114）の理由は調べていない。件 2 の結論（areka の側の遅れではない）は変わらない。
- brief の SSP なしの走り（103 本・p95 167.1ms）に対し、SSP と同時の直した後の p95 は 161.04〜161.05ms で、上限 172.5ms の内。

### 長い間隔ごとの並べ

「tick の窓」は間隔の中に入った `[tick] kind=window`（1 秒ごと）の数と、その中の最小の `ticks`。印なしの走りは tick の行が無いので `—`。「始まりの出来事」「終わりの出来事」は間隔の両端の `run.log` の行（scope 0 の `loop 抽選発火`・`loop 末尾残留`・`bind から外れた ID の再生を停止`／`保持コマを除去`、`bind 適用`、トークの `再生起動`）で、時刻は秒より下だけを書く。「発火から」は始まりの直前の scope 0 の `loop 抽選発火` から始まりまで。15 本とも、間隔の中に scope 0 の `loop 抽選発火` は無い。

| 走り | 始まり（UTC） | 終わり | 長さ | 超過 | `held_by` | `held_us` | 内訳（µs） | tick の窓 | 発火から | 始まりの出来事 | 終わりの出来事 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 2 `b61-marks-1` | 08:13:07.671 | 08:13:11.480 | 3,809.4ms | 3,656.6ms | none | 3,387 | tick 3,387・apply 372・present 297・compose 144 | 4 窓・最小 120・skipped 0 | 45.2ms | 07.620 トーク開始（`OnSecondChange`）→ 07.626 1400 の抽選発火 → 07.669 bind が 1400 の再生を停止 | 11.471 bind（`まばたき,ジトー` ほか）の適用 |
| | 08:13:35.787 | 08:13:37.671 | 1,883.3ms | 1,730.4ms | none | 2,926 | tick 2,926・present 356・compose 293・apply 226 | 2 窓・最小 120・skipped 0 | 161.2ms | 35.627 1402 の抽選発火 → 35.787 1402 の最終コマ（`loop 末尾残留`） | 37.620 トーク開始 → 37.669 bind で 1402 の保持コマを除去 |
| | 08:14:04.779 | 08:14:05.530 | 750.4ms | 597.6ms | none | 3,173 | tick 3,173・apply 856・present 274・compose 193 | 1 窓・最小 121・skipped 0 | 160.7ms | 04.619 1402 の抽選発火 → 04.779 1402 の最終コマ | 05.522 bind で 1402 の保持コマを除去 |
| | 08:16:53.673 | 08:16:58.972 | 5,299.7ms | 5,146.9ms | none | 5,390 | tick 5,390・apply 3,034・present 631・compose 268 | 6 窓・最小 120・skipped 0 | 44.4ms | 53.622 トーク開始 → 53.629 1400 の抽選発火 → 53.672 bind（`まばたき,----` ほか）が 1400 の再生を停止 | 58.973 bind（`まばたき,通常` ほか）の適用 |
| | 08:17:40.790 | 08:17:41.482 | 692.7ms | 539.9ms | none | 3,172 | tick 3,172・apply 290・present 224・compose 208 | 1 窓・最小 121・skipped 0 | 168.9ms | 40.621 1402 の抽選発火 → 40.781 1402 の最終コマ | 41.475 bind で 1402 の保持コマを除去 |
| 4 `b61-marks-2` | 08:31:01.806 | 08:31:03.689 | 1,883.2ms | 1,724.9ms | none | 3,836 | tick 3,836・present 373・apply 363・compose 304 | 2 窓・最小 120・skipped 0 | 167.7ms | 01.639 1402 の抽選発火 → 01.799 1402 の最終コマ | 03.632 トーク開始 → 03.682 bind で 1402 の保持コマを除去 |
| | 08:32:44.691 | 08:32:47.490 | 2,798.9ms | 2,640.6ms | none | 4,294 | tick 4,294・present 342・apply 314・compose 135 | 2 窓・最小 120・skipped 0 | 59.6ms | 44.632 1400 の抽選発火 → 44.634 トーク開始 → 44.684 bind が 1400 の再生を停止 | 47.485 bind（`まばたき,ジトー` ほか）の適用 |
| | 08:33:30.799 | 08:33:31.682 | 883.4ms | 725.2ms | none | 3,511 | tick 3,511・apply 290・present 285・compose 256 | 0 窓（前後の 30.741・31.742 の窓は 120・skipped 0） | 167.4ms | 30.632 1402 の抽選発火 → 30.792 1402 の最終コマ | 31.634 トーク開始 → 31.682 bind（`腕`・`紅`・`口`）の適用 |
| | 08:36:23.809 | 08:36:31.692 | 7,883.7ms | 7,725.4ms | none | 4,372 | tick 4,372・apply 359・compose 311・present 285 | 8 窓・最小 120・skipped 0 | 166.6ms | 23.643 1402 の抽選発火 → 23.802 1402 の最終コマ | 間に 29.769・30.761 scope 1 の loop 停止 → 31.635 トーク開始 → 31.686 bind で 1402 の保持コマを除去 |
| 1 `b61-nomarks-1` | 08:06:02.666 | 08:06:06.925 | 4,259.2ms | 4,106.7ms | none | 2,320 | apply 2,320 | — | 53.0ms | 02.614 1400 の抽選発火 → 02.615 トーク開始 → 02.664 bind が 1400 の再生を停止 | 06.917 bind（`口`・`眉` ほか）の適用 |
| | 08:08:05.784 | 08:08:07.518 | 1,733.4ms | 1,580.9ms | none | 291 | apply 291 | — | 162.5ms | 05.615 トーク開始 → 05.622 1402 の抽選発火 → 05.782 1402 の最終コマ | 07.518 bind で 1402 の保持コマを除去 |
| | 08:09:07.793 | 08:09:12.668 | 4,875.0ms | 4,722.5ms | none | 195 | apply 195 | — | 170.3ms | 07.623 1402 の抽選発火 → 07.783 1402 の最終コマ | 12.617 トーク開始 → 12.667 bind で 1402 の保持コマを除去 |
| 3 `b61-nomarks-2` | 08:23:01.801 | 08:23:02.685 | 884.3ms | 731.1ms | none | 278 | apply 278 | — | 168.1ms | 01.634 1402 の抽選発火 → 01.793 1402 の最終コマ | 02.626 トーク開始 → 02.676 bind（`口`・`眉`）の適用 |
| | 08:23:25.802 | 08:23:29.685 | 3,883.1ms | 3,730.0ms | none | 316 | apply 316 | — | 168.2ms | 25.634 1402 の抽選発火 → 25.794 1402 の最終コマ | 間に 25.808・26.801・28.800 scope 1 の loop 停止 → 29.628 トーク開始 → 29.677 bind で 1402 の保持コマを除去 |
| | 08:27:41.687 | 08:27:44.639 | 2,951.7ms | 2,798.5ms | none | 5,490 | apply 5,490 | — | 51.7ms | 41.629 トーク開始 → 41.636 1400 の抽選発火 → 41.680 bind が 1400 の再生を停止 | 44.632 bind（`腕`・`口`・`眉`）の適用 |

- トークはどれも `event="steady_talk"`・`origin="OnSecondChange"`。トークの再生の始まり（`grep -c '再生起動 event="steady_talk"' run.log`）は走りの順（1〜4）に 18・18・17・19 回。

### 分け

- **15 本すべて `held_by=none`**。`held_us` の最大は 5,490µs（`b61-nomarks-2` の 08:27:41）で、超過の半分の最小（`b61-marks-1` の 08:17:40 の 269.96ms）の約 2% にとどまる。areka の区分（tick・emo-present の適用・wintf の合成と写し・クリック透過・SERIKO の刻み）はどれも長い間隔の時間を持っていない。`[cost] kind=slow`（16ms 以上の 1 回）は間隔の中に 1 本も無い（印ありの 2 本の `kind=slow` は起動直後の 08:11:47・08:29:43 の tick の 4 本だけ）。
- **UI スレッドは間隔のあいだも止まっていない**。印ありの 2 本で間隔の中に入った tick の窓は 26 窓すべて `ticks` 120〜121・`skipped=0`・`heartbeat=0`、tick の 1 回の最大は 5,390µs。SSP との CPU・GPU・DWM の取り合いで areka の刻みが止まった形は、どの間隔にも無い。
- **長い間隔は、まばたきのアニメが止まるか 1 巡を終えてから、次の bind がコマを適用するまでの空白**。始まりは 2 つの形に分かれる。
  - 5 本（`b61-nomarks-1` の 08:06:02、`b61-marks-1` の 08:13:07・08:16:53、`b61-nomarks-2` の 08:27:41、`b61-marks-2` の 08:32:44）は、面 1000 のまばたき（animation 1400）の抽選発火の 44〜60ms 後に、emo2 の `OnSecondChange` のトーク（台本の頭の `\![bind,腕,…]`〜`\![bind,まばたき,…]`）の bind が 1400 を再生の途中で止めたところ（`bind から外れた ID の再生を停止`）で始まる。
  - 残る 10 本は、ジトーのまばたき（animation 1402・2 コマ・待ち 0 と 150）の 1 巡が終わって最終コマを適用したところ（`loop 末尾残留`・抽選発火の 161〜170ms 後）で始まる。
  - 15 本とも、終わりは次の bind（トークの台本の `\![bind,…]`）がコマを適用したところで、間隔の中に scope 0 の `loop 抽選発火` は無い。間隔のあいだは系列 TargetId(0)/1000 に適用するコマが無かった時間で、長さはゴーストの台本と SERIKO の抽選が決めている（brief の言う「emo2 のアニメの巡り合わせ」）。
- 印を出さない 2 本にも同じ形の間隔が 3 本ずつあり、印が作った間隔ではない。
- ⑴ の p95 が走りで分かれるのは、長い間隔が全体の 5% を超えたかどうか（`b61-marks-1` だけ 5 本／91 本＝5.5% で、p95 が長い間隔の最小 692.732ms に乗った）。brief の SSP と同時の走り（98 本・p95 883.7ms）も同じ形と読め、`b61-marks-2` にもほぼ同じ長さ（883.441ms）の間隔がある。brief の SSP なしの走り（103 本・p95 167.1ms）と今回の合格の 3 本（166.6〜169.6ms）の差は、SSP の有無でなくこの割合の差で説明できる。

### 結論

- 件 2 は **areka の側の遅れではない**として閉じる。どの areka の区分も長い間隔を持たず（要件 10.4）、タスク 6.4 は「該当なし」。
- 要件 10.4 の語では「外」に当たるが、根拠の数（刻みが毎秒 120 回回り続け、区分の所要が数 ms）は SSP との取り合いも示していない。長い間隔は、まばたきのアニメが bind で止まるか 1402 の 1 巡を終えてから次の bind がコマを適用するまで、系列 TargetId(0)/1000 に適用するコマが無かった時間。
- 長い間隔は遅れではなく、コマを適用しない時間を ⑴ の窓 C（`tools/perf/judge-perf.py` の `judge_window_intervals`）が拾ったもの。条件 3 が間隔を切るのは次の `loop 抽選発火` だけで、bind による適用や `loop 停止` では切らない。条件 2 の 172ms（`FRAME_INTERVAL_CYCLE_SPAN_MS`）は 1400 の 1 巡（待ち 0＋150＋22）なので、1402 の最終コマ（発火の 161〜170ms 後）も、bind が 1400 を止めた所（発火の 44〜60ms 後）も通る。このため ⑴ の p95 は、長い間隔が判定窓の 5% を超えるかどうか（トークとの重なりしだい）で 166.6〜169.6ms と 692.7ms の間を跳ぶ（各走りの `judge-verdict.txt` の ⑴）。
- SSP を止めた走りは足さなかった。今の 4 本で、区分の所要（`held_us`）と刻みの回数（`[tick]` の窓）とトークの時刻がそろって原因を決め、SSP の有無で分ける問いが残らないため。

## 8. 完了の確かめ

### emo2 の最終判定（FINAL の 2 本・SSP の emo2 と同時）

走りの条件は節 6「最終判定（FINAL・2026-12-06・目標に届いた）」と同じ（release・印なし・`short`・カーソル (8,8)・走る直前に SSP を起こしゴーストはえも？？・実行体 `sha256=bdbc56ed…`・門は既定で有効）。FINAL の判定の写しは `results/final-20261207/release-<1・2>/`（`verdict.txt`・`run-meta.txt`・`quiet-after.txt`）、走りの出力は `target\perf-loop\idle-cpu-load\final-20261207\release-<1・2>`。

出どころ: areka の CPU と ⑴〜⑶ は `python tools/perf/judge-perf.py <走り>\run.log <走り>\cpu.csv --mode verdict --build release`（perf-loop が走りの後に呼んだ出力が各 `verdict.txt`）。SSP の CPU と WorkingSet は `python tools/perf/idle-breakdown.py run <走り>`（各フォルダの `breakdown.txt` の `companion=ssp`・`ws total_mb`）。直す前は節 6「直す前（周 0・BASELINE）」の 2 本（`baseline-20261205\release-1`・`release-2`）で、同じ道具の同じ呼び方。比べは `target\perf-loop\idle-cpu-load\final-20261207\vs-baseline-release\compare.txt`（`perf-compare.py`）。

SSP と同じ表（areka の ⑷a の値と SSP の同じ時の CPU）:

| 走り | areka の定常の平均（⑷a・< 3.0%） | p50 | p95 | 最大 | SSP の定常の平均 | SSP の p50 | SSP の p95 | SSP の最大 | areka の WorkingSet | SSP の WorkingSet |
|---|---|---|---|---|---|---|---|---|---|---|
| FINAL release-1 | **0.71%（合格）** | 0.00% | 1.56% | 3.11% | 1.36% | 1.55% | 3.11% | 3.11% | 277.82 MB | 78.71 MB |
| FINAL release-2 | **1.62%（合格）** | 1.55% | 6.22% | 7.77% | 1.42% | 1.55% | 3.11% | 3.11% | 277.80 MB | 78.98 MB |
| FINAL の 2 本の平均 | **1.17%** | | | | 1.39% | | | | 277.81 MB | 78.85 MB |
| 直す前 `baseline-20261205\release-1` | 6.48% | | | | 0.58% | | | | 278.13 MB | |
| 直す前 `baseline-20261205\release-2` | 6.42% | | | | 1.75% | | | | 278.31 MB | |
| 直す前の 2 本の平均 | 6.45% | | | | 1.17% | | | | 278.22 MB | |

- 定常の窓は `judge-perf.py` の定常（最初の perf の行＋60 秒から）で、各 n=24 の採取（15 秒刻み）。p50・p95・最大は各 `breakdown.txt` の `cpu_csv_*` と `companion=ssp` の行。直す前の p50 以降は節 6 の表に載せていないので空欄にした。
- areka ÷ SSP は直す前が約 5.5 倍（6.45 ÷ 1.17）、直した後が約 0.84 倍（1.17 ÷ 1.39）。同じ時に動かした SSP の emo2 と同じ水準に下がった。
- ⑷a は 2 本とも上限 3.0% の内（`final overall=PASS criteria=4a worse=-`）。
- WorkingSet は直す前（278.22 MB）とほぼ同じ（277.81 MB）で、SSP との比は約 3.5 倍のまま。WorkingSet を縮める直しはしていない（要件 5.5・節 5「目標と直し」）。

⑴〜⑶ の比べ（直す前の対と同じ条件・同じ道具）:

| 走り | ⑴ 系列 TargetId(0)/1000 の p95（上限 172.5ms） | 本数 | ⑵ 追いつき | ⑶ 新規確保 |
|---|---|---|---|---|
| 直す前 `baseline-20261205\release-1` | 161.132ms（合格） | 89 | 0 件（合格） | 0（合格） |
| 直す前 `baseline-20261205\release-2` | 161.377ms（合格） | 114 | 0 件（合格） | 0（合格） |
| FINAL release-1 | 161.040ms（合格） | 71 | 0 件（合格） | 0（合格） |
| FINAL release-2 | 161.047ms（合格） | 76 | 0 件（合格） | 0（合格） |

- `compare.txt` の副の指標（A＝直す前の 2 本の平均・B＝FINAL の 2 本の平均）は、画面更新の間隔の p95 が 161.255ms → 161.043ms（改善）、取り返しが 0 → 0（同等）、割り当てが 0 → 0（同等）。悪くなったものは無い（要件 9.4）。
- 主指標は 6.45% → 1.17%、差 −5.28 点、ばらつき 0.30（床。|A1−A2| は 0.06）で `verdict = ADOPTED`。
- 走りのあとの静かさの確かめは 2 本とも `verdict=QUIET`（機械全体の CPU の平均 2.3%・3.3%）。
- 1 本目を採り直した経緯（走った後の `check-quiet` が終了コード 4）は節 6 の同じ小節に書いた。

### 完了の判定（まとめ）

- 要件 9.2（⑷a が 2 本とも通る）・9.3（SSP の CPU を同じ表へ）・9.4（⑴〜⑶ が直す前より悪くない）は上の 2 つの表で満たす。要件 9.5（面 1002）は下の小節で記録だけ残した。
- 台帳の最終行は `PERF-LOOP FINAL: GOAL_MET run=46098416 idle_cpu=1.17 judge=PASS iters=7 commits=2`。
- 本 spec の完了の条件に入らないもの: ⑷b・WorkingSet の増え（節 10）。

### 面 1002 の直した後の数（記録だけ・合否には使わない）

面 1002 の数は記録だけで、合否には使わない（要件 9.5）。⑷a の 3.0% は emo2 の待機で較正した値で、判定式 ⑴ の系列も emo2 の面に決まっているため。合否は emo2 の FINAL の 2 本の ⑷a だけで決める。

手順は節 2「直す前（面 1002・ぱすた・release・`short`・SSP のぱすたの面 1002 と同時）」と同じ。違いは実行体と、2 本とも初めから両側の自動トークを止めたことだけ。

| 走り | 出力先 | 印 | 始まり（UTC） | SSP のゴースト（起動中の数） | SSP の面（始め→終わり・`procs.csv` の `surface`） | areka の面（`run.log`） | 機械ぜんたいの CPU | precheck | 扱い |
|---|---|---|---|---|---|---|---|---|---|
| 1 | `target\perf\idle-cpu-load\a81-1002-nomarks-1` | なし（`marks-off`） | 2026-12-06T04:14:16Z | 窓際のぱすたさん（1 体） | 1002→1002（28 行すべて 1002） | 04:14:27 から 1002 | 7.93% | ok | 有効 |
| 2 | `target\perf\idle-cpu-load\a81-1002-marks-1` | あり（`marks-on`） | 2026-12-06T04:23:51Z | 窓際のぱすたさん（1 体） | 1002→1002（28 行すべて 1002） | 04:24:00 から 1002 | 7.09% | ok | 有効 |

2 本に共通の条件（各走りの `run-meta.txt`）:

| 項目 | 値 |
|---|---|
| 版 | release（`target\release\areka.exe`・`exe_sha256` `BDBC56ED991A0631DEACC2D6E79E88867DE79A5617FFB7B1CCF485DDB6280DC4`。FINAL の 2 本と同じ実行体） |
| コミット | `c636eb42e1fc37a2f4ffcbaeb94ce87dcf2347cc`（`git_dirty_files = 0`）。`3695b2a13`（刻みを省く門を既定で有効にした周 7）からの違いは spec の文書だけで、`crates`・`tools`・`Cargo.lock` は同じ |
| ゴーストと面 | 直す前と同じぱすたの根とバルーン・面 1002 |
| `pasta.dll` | areka と SSP の両方 `5f43f6931a904011da7e2ac2e3fe1a0fde30623cd316d244835f9f38823c9bc7`（直す前と同じ・各 `run-meta.txt` の `sample_pasta_dll_sha256`） |
| SSP | 2.9.42（`2, 9, 42, 3000`）・`C:\wintools\ssp\ssp.exe` |
| 静かさ | `-AutoQuiet -Goal idle-cpu-load`、2 本とも 1 回目で QUIET（各フォルダの `quiet-before.txt`） |
| カーソル | 走りの前に (8, 8) へ置いた |

SSP と自動トークの扱い（2 本とも）: 利用者の環境変数 `PASTA_DEBUG` を消した PowerShell から SSP を起こすと、えも？？の 1 体で起きた。SSP の MCP の `sakurascript` で `\![change,ghost,窓際のぱすたさん]\e` を送り、`get_active_ghost_list` が窓際のぱすたさんの 1 体だけであることと、`baseware.name` が `SSP` であることを確かめた。`raise_event` で `OnPastaCallFunction`（Reference0 = `自動トーク停止`）を送り（答えは「the ghost returned no script」・`get_log`（error）に新しい行なし）、`\0\s[1002]\e` を送って `activeghostlist.index(0).scope(0).surface.num` が 1002、`get_status` が空であることを確かめ、30 秒置いて道具を起こした。areka には、`run.log` に `event="steady_talk_done"` が出た後、`baseware.name` が `areka` であることを確かめてから同じイベントを送った（答えは同じく no script）。終わった後は `\![change,ghost,えも？？]\e` でえも？？へ戻したことを `get_active_ghost_list` で確かめ、`\-` を送って SSP を終わらせ、プロセスが消えたことを確かめた。

- 効いたことの確かめ: 2 本とも SSP の `surface` の欄が 28 行すべて 1002。areka の面 0（`TargetId(0)`）の `apply(ShowSurface)` の行は、起動のトークで 1000→1001→1002 と替わり、1002 になってからは終わりまで `surface_id=1002` だけ（`TargetId(0)` の `apply(ShowSurface)` の行を数えた。走り 1・2 で 5,910・5,917 行）。トークの始まりの行（`event="steady_talk"`）は 2 本とも 0 件。

道具の呼び方（印を出さない走り 1。印を出す走り 2 は末尾に `-RustLogExtra 'wintf::tick=debug,areka::perf=debug,wintf::damage=debug,wintf::cost=debug,areka_seriko::cost=debug'` を足す）:

```powershell
pwsh -NoProfile -File tools/perf/invoke-perf-run.ps1 -Profile short -Build release `
    -GhostRoot <W>\target\nar-samples\manual\pasta-in-windows\ghost\pasta-in-windows `
    -BalloonRoot <W>\target\nar-samples\manual\pasta-in-windows\ghost\pasta-in-windows\balloon\pasta_tategaki `
    -OutDir <W>\target\perf\idle-cpu-load\<走り> -AutoQuiet -Goal idle-cpu-load `
    -Companions ssp -CompanionGhost pasta-in-windows -CompanionSurface 1002
```

出どころ: areka の CPU は `python tools/perf/judge-perf.py <走り>\run.log <走り>\cpu.csv --mode baseline --build release`（各フォルダの `judge-baseline.txt`）の「[10] CPU 時系列」の「定常状態」と、`python tools/perf/idle-breakdown.py run <走り>`（各フォルダの `breakdown.txt` の `cpu_csv_*`。同じ窓の同じ値を小数 2 桁で出す）。SSP の CPU と WorkingSet と areka の WorkingSet は同じ `breakdown.txt` の `companion=ssp`・`ws total_mb`。2 本の `run-meta.txt`・`judge-baseline.txt`・`breakdown.txt`・`quiet-before.txt` を `results/after-1002-20261206/` に写した。

| 走り | areka の定常の平均（⑷a の値） | p50 | p95 | 最大 | SSP の定常の平均 | SSP の p50 | SSP の最大 | areka の WorkingSet | SSP の WorkingSet |
|---|---|---|---|---|---|---|---|---|---|
| 直した後 1 `a81-1002-nomarks-1`（印なし） | **4.86%** | 4.66% | 7.78% | 9.33% | **5.44%** | 6.22% | 10.89% | 258.00 MB | 90.41 MB |
| 直した後 2 `a81-1002-marks-1`（印あり） | **5.05%** | 4.66% | 7.77% | 17.09% | **5.18%** | 4.66% | 10.90% | 257.52 MB | 90.88 MB |
| 直した後の 2 本の平均 | 4.96% | | | | 5.31% | | | 257.76 MB | 90.65 MB |
| 直す前 2 `b62-1002-nomarks-2`（印なし・節 2） | 13.91% | 13.99% | 23.27% | 24.88% | 5.63% | 6.22% | 9.33% | 258.64 MB | 90.96 MB |
| 直す前 3 `b62-1002-marks-1`（印あり・節 2） | 14.64% | 12.45% | 23.30% | 27.98% | 4.53% | 3.11% | 9.32% | 259.14 MB | 90.35 MB |
| 直す前の 2 本の平均 | 14.28% | | | | 5.08% | | | 258.89 MB | 90.66 MB |

- 定常の窓は `judge-perf.py` の定常（最初の perf の行＋60 秒から）で、各 n=24 の採取（15 秒刻み）。`judge-baseline.txt` の丸め（小数 1 桁）では 4.9% と 5.1%。
- 窓を 4 等分した平均（`judge-baseline.txt` の「窓別平均」）は、走り 1 が 4.92%→5.44%→3.88%→5.18%、走り 2 が 7.51%→4.15%→5.18%→3.37%。直す前の走り 2 のような下がり続け（18.65%→8.55%）は無い。
- 走り 2 の最大 17.09% は 1 点だけ（p95 は 7.77%）。
- areka の CPU は、2 本の平均どうしで 14.28% から 4.96% へ 9.32 ポイント（約 65%）下がった。SSP との比（areka ÷ SSP）は約 2.81 倍から約 0.93 倍（4.96 ÷ 5.31）になり、同じ時の SSP と同じ水準になった。
- WorkingSet は直す前とほぼ同じ（areka は 258.89 MB から 257.76 MB・SSP との比は約 2.84 倍）。WorkingSet を縮める直しはしていない（要件 5.5）。2 本とも増え続けていない（`breakdown.txt` の `ws slope_mb_per_min` が 0.095・0.097、`growing=no`）。

## 9. 引き取った範囲

要件 8.1〜8.3 により、内訳から選んだ直しがほかの spec の持ち物に当たったので本 spec の中で行った。出どころは台帳 `loop-ledger.md` の周 7 の `reason` の `takeover:` の項、周 1・2 の `handoff:tick-gate-adoption`、要件の改訂欄、本書の節 6 の周 7（「確かめと交互の比べ（採用）」の「引き取った範囲」）。

| 引き取った spec | 本 spec が行った範囲 | 入れたコミットと確かめ |
|---|---|---|
| `tick-gate-adoption` | wintf の公開の口 `EcsWorld::set_tick_gate`。areka の `tick_gate_config` で刻みを省く門を既定で有効にすること（環境変数 `AREKA_TICK_GATE` は上書きに残す）。毎 tick 1 回を前提にする所の穴 T6・C3・P3・P5・N2・P6・P8・P10・P11・P13・T11・T8 の直し | 周 7 の 3695b2a13。交互の比べ `PERF-COMPARE RESULT verdict=ADOPTED delta=-2.37 noise=2.14`（A＝aa56e320f・門は無効、B＝3695b2a13・門は既定で有効）。省略率 0.936・0.937。全体テスト 16,366 本緑 |
| `background-result-tick-wake` | 背景の結果で tick を起こす口 `TickWaker`・`WakingSender`・`waking_channel`、`areka_actor::delivered` と `ReplySender` の Drop の口、穴 B1〜B25 の直し（背景の結果の反映を門のために遅らせない・要件 8.2） | 同じ 3695b2a13。見た目の追随 `FOLLOWUP RESULT overall=PASS`（clickthrough・drag・dpi・balloon_follow すべて PASS） |

- 周 1・周 2 の台帳の `handoff:tick-gate-adoption:crates/wintf/src/ecs/world/mod.rs` は、実行器の設定だけを引き取り、門には触らない形だった。周 2（`ADOPTED`・15.54 → 3.75）の直し（2a9b11ec5）がこれに当たる。
- 周 5 までのループが期限で止まった時点（改訂欄 2026-12-06）で、`tick-gate-adoption`・`background-result-tick-wake`（どちらも brief だけ）の持ち物へは移さず、本 spec のループの続きの周で入れると決めてあった。入れた範囲は上の表。
- 持ち物を引き取ったことで、`.kiro/specs/tick-gate-adoption/brief.md` と `.kiro/specs/background-result-tick-wake/brief.md` は、完了の手続き（要件 8.3）で閉じるか範囲を狭める材料になる。この小節は材料の記録で、その 2 つの brief はこのタスクでは書き換えていない。
- 引き取らなかった範囲: 面 1002 の止まったカーソルの当たり判定の直し（節 10）。

## 10. 未解決の点

要件 11.4 の「直さなかった区分・閉じた件 2 の判断・残りの差」を、理由と数とともに書く。待機の CPU は目標（⑷a < 3.0%）に届いたので、ここの項目は本 spec の完了の条件には入らない。

### 直さなかった区分と残りの差（CPU）

出どころ: 門を入れた後の印ありの順位付け `target\perf-loop\idle-cpu-load\iter-7\rank`（周 7・`results/iter-7/rank/` に写し・`python tools/perf/idle-breakdown.py run <走り>`）。FINAL の 2 本は印なしなので、`breakdown.txt` の区分は `apply` 0.05%（0.66〜0.74 回/秒）のほかは `-`（`other` は `detail=no_perf_process_snapshots`）で、区分ごとの数は出ない。

| 区分 | 直した後の値（周 7 の rank・印あり） | 直し方 |
|---|---|---|
| `seriko`（SERIKO の刻み） | 0.54% | 直していない（全部消しても ⑷a の水準に対して小さい。周 5 の判断） |
| `clickthrough`（クリック透過） | 0.27% | 直していない（同上） |
| `ui_outside_tick` | 0.21% | 直していない（0.21% は目標に対して小さく、周 5 の選びで雑音の 1.2〜2 点を越える候補が無かった） |
| `other` | 0.16% | 直していない（0.16% と小さく、どの区分にも入らない残りで 1 か所を指せない。関数別の段③は昇格が要り `UNAVAILABLE` のまま・節 6 周 5） |
| `tick_fixed` | 0.06%（周 7 の A（門なし）3.71% → B（門あり）0.86%・周 7 の交互の内訳の差） | 門で下げた（周 7） |
| `task_pool` | 0.00%（周 7 の A（門なし）0.18% → B（門あり）0.01%・周 7 の交互の内訳の差） | 門で下げた（周 7） |

- 周 7 の rank の定常のアイドル CPU は 1.69%（`perf(process)` 1.38%）。FINAL の 2 本は 0.71% と 1.62%（平均 1.17%）で、SSP の同じ時の平均 1.39% 以下。CPU の残りの差は無い。
- 周 3（PostLayout のプールを使わない歩き・`NO_DIFF`・+0.39・ばらつき 1.94）と周 4（文字の相のはみ出しの覚え・`NO_DIFF`・+0.59・ばらつき 1.24）は、効きがばらつきの内で戻した（`crates/` は HEAD の中身へ）。周 4 の観測では何もしないアイドルの 1 席 1 回が 73.1µs で、周 4 の直しは文字の相を 1 回 28.65µs → 22.90µs に下げたが、1 tick 約 6µs は雑音（約 150µs 相当）より小さかった。
- 走りごとの水準のずれ（約 ±2 点・`% Processor Time` が 15.6ms の時計割り込みの抜き取り）は残る。FINAL の 2 本の 0.71% と 1.62% の差もこの幅の内。採否は周の中の交互の 4 本でだけ決め、周をまたぐ水準の比べに使わない（節 6）。

### 面 1002（ぱすた）の CPU

- 直した後 4.96%（2 本平均）で SSP の 5.31% と同じ水準（節 8）。記録だけで、合否には使わない（要件 9.5）。残りの差は無い。

### WorkingSet（直さない・要件 5.5）

- areka の WorkingSet は直す前 278.22 MB・直した後 277.81 MB で、SSP の 78.85 MB の約 3.5 倍のまま。差の大部分（184〜195 MB）は private のメモリで、テクスチャは WorkingSet の外（節 5）。縮める直しは本 spec の対象にしない。
- 待機中の増え（`ws slope_mb_per_min`）: FINAL の 2 本は 0.586・0.696 MB/分（`growing=yes`）。25 分の走り `memlong-1`（節 6）は private の傾きが最初の 10 分 0.109・最後の 10 分 0.064 MB/分で、底はまだ少しずつ上がり、頭打ちになったとは示せていない。台本 1 回あたり約 10 KB。原因の調べと直しは新しい spec `idle-memory-growth`（`.kiro/specs/completed/idle-memory-growth/brief.md`）へ渡した。本 spec は記録だけで閉じ、完了の条件には入れない。

### 閉じた件 2

- 件 2 は areka の側の遅れではないとして閉じた（節 7・要件 10.4）。間隔は FINAL の 2 本で p95 161.04〜161.05ms・最大 162.4ms 以下・上限超過 0 本で、直す前の対と同じ水準。`b61-*` の 4 本にあった長い間隔が BASELINE 以降に出ない理由は切り分けていない（節 7）。SSP を止めた走りは取っていない。

### ⑷b（20 分を超えて上がり続けない）

- 周 7 の後の 25 分の走り（`memlong-1`）で ⑷a は合格（平均 2.62%・採取 96 点）、⑷b は不合格（後半窓の傾き +0.0596 %/分 > 上限 0.05 %/分。末尾窓 − 中間窓は +0.07% で上限 0.3% の内）。目標定義は最終判定の水準を `short`・判定式を `["4a"]` にしているので、⑷b は完了の条件に入らない（節 6「同じ走りの CPU」）。長い水準の傾きは、メモリの増えと同じ形で 25 分では収まらなかった。

### 道具と記録の点

- 走った後の静かさの確かめ（`check-quiet`）が、性能カウンタ `\Processor(_Total)\% Processor Time` を 1 回読めないだけで終了コード 4 を返し、採り直しもせず止まる（FINAL の最初の 1 本目）。4 も同じ回数の内で確かめ直す形が小さな直しだが、本 spec では道具を変えず、申し送りだけにした（節 6 の FINAL）。
- 印を出さない走り（`marks-off`）の内訳（`idle-breakdown.py run`）は、tick の `[cost]` が無いので区分が `-` になる。FINAL の `breakdown.txt` は `other` を `-`（`detail=no_perf_process_snapshots`）と出し、`apply`・`compose`・`present` の行は `inner=ui` を持つ（和に足さない・`tools/perf/README.md`）。この形で記録に使った。`other` が detail の和より小さく出る件（印なしの走りに `run` をかけたときの扱い）は、FINAL の数では `other` が `-` になり、数としては現れていない。区分の数は印を出す走りで取る。
- `tools/perf/invoke-perf-run.ps1` の既存の `Stop-Run` が出す文（trap の `Format-UnexpectedError`・出力先や `-BinDir` のパス・静かさの確かめの起動の失敗）は、日本語の環境や非 ASCII のパスで端末に非 ASCII を出しうる。`Stop-Run` の中で 1 度 `ConvertTo-PrintableAscii` を通せばまとめて覆えるが、本 spec では直していない（`tools/perf/invoke-perf-run.ps1` に `ConvertTo-PrintableAscii` は無い）。完了の棚卸の対象。

### 見送った直し（面の当たり判定）

- カーソルがキャラ窓の上で止まっている間、`dispatch_pointer_events` が毎 tick `OnPointerMoved` を配り、そのたびに `hit_region_client` を解き直す（周 3 の 4 本で `[hit_region_client]` の DEBUG 行が毎秒約 120 行・各走り 48,467〜50,348 行）。直しは `MouseMoveThrottle::seen_at(pos)` を足し、同じ位置なら解く前に返す形で、`cargo test -p areka-input` 316 本緑・変異で 2 本赤・`perf-review` は APPROVED だったが、周 4 の A/B はカーソルを (8,8) に置くので差が見えず、⑷a の FINAL も同じ置き方で測るのでゲートの数字は動かない。入れずに見送った。
- 直しとテストの置き場: `target\perf-loop\idle-cpu-load\iter-4\deferred-hit-test`（`README.md`・`change.diff`・`lib.rs`・`throttle.rs`・`char_pointer_tests.rs`）。持ち主の候補は `mouse-hover-event`・`shell-hover-animation`（台帳の周 4 の `handoff:`・`crates/areka-input/src/lib.rs`）。効くのは、ポインタをゴーストの上に置いたままの実際のアイドルだけで、その形の測りは A/B の走りでカーソルをキャラ窓の上へ置く道具（例 `-CursorAt client:<x>,<y>`）が要る。
