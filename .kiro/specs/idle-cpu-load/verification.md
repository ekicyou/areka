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

（後のタスクで埋める）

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
- 直した後の数は FINAL の走りで節 8 と並べてここへ足す（タスク 8）。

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

（後のタスクで埋める）

## 9. 引き取った範囲

（後のタスクで埋める）

## 10. 未解決の点

（後のタスクで埋める）
