# 記録: idle-memory-growth

数は `results/<run>/` のファイルから写した。写した元のファイル名を表に書く。手で数えた数は「手で数えた」と書く。

## 走りの一覧

| 走り | 水準 | 状態 | 判定に使うか |
|---|---|---|---|
| `memlong-1-recount` | long（25 分・`idle-cpu-load` の走りの生の採取を数え直したもの） | 数え直し済み | 使わない（道具の確かめと要件の数の突き合わせ） |
| `hour-before-1-FAILED` | hour（60 分） | 始まってすぐ終わった（areka の終了コード 1・2026-12-06T09:15:13.483Z。run-meta は `shiori_helper_present = False`＝32bit の SHIORI ヘルパ `areka-shiori-host.x86.exe` が無かった）。採取は `target\perf\idle-memory-growth\hour-before-1-FAILED\` の `FAILED.txt`・`run-meta.txt` に残し、`results/` へは写さない | 使わない |
| `hour-before-1` | hour（60 分） | 判定済み（`rising`） | 使う（直しの前の 1 本） |

## 条件の表

出どころは各走りの `run-meta.txt`。

| 項目 | memlong-1-recount | hour-before-1 |
|---|---|---|
| 水準 `profile` | long | hour |
| 走りの長さ（`env_smoke_exit_ms`） | 1,500,000 ms（定常状態 `steady_sec` 1424 秒） | 3,600,000 ms（定常状態 `steady_sec` 3524 秒・`elapsed_sec` 3602.7・`areka_exit_code` 0） |
| ビルド `build` | release（`git_head` 4cee9c2a6faa4042ccf23b1c0eb6955cc3c8b74a） | release（`git_head` 57ed305193229327d8b86d9efa53b36b057fa73f・`git_dirty_files` 0） |
| 実行体 | `idle-cpu-load` の `iter-7` の `bin-B\areka.exe`（15,071,744 バイト） | 本作業場の `target\release\areka.exe`（15,071,744 バイト・`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で組んだ。組み方は run-meta に欄が無い） |
| `exe_sha256` | BDBC56ED991A0631DEACC2D6E79E88867DE79A5617FFB7B1CCF485DDB6280DC4 | 2D6C9C448D22D65D8D97F7D86D9ACCBF4BE6DF395B9F8E31F4E1BF261E18DE47 |
| 32bit の SHIORI ヘルパ `shiori_helper_present` | True | True（`target\release\areka-shiori-host.x86.exe`） |
| 検体 | emo2（`sample_sha256` 54ba08c5aa3a9e59c5bbc5cd68cefd9d42ceb834d6d0c989af2b7d8ff5bc6c99・`sample_commit` acefad7ba85ebb58e6041067107862e5778f2980） | emo2（`sample_sha256` 54ba08c5aa3a9e59c5bbc5cd68cefd9d42ceb834d6d0c989af2b7d8ff5bc6c99・`sample_commit` a03fe3d25abc05d5f1ecb71bac914eddcbff26c7） |
| 同時に動かすもの | SSP 2.9.42.3000 の えも？？（`companion_ssp_ghost`・面 1000 のまま） | SSP なし（`companions = none`） |
| 走りの前の確かめ `precheck` | ok | ok |
| `RUST_LOG` | `info,areka_emo_present=debug` | `info,areka_emo_present=debug` |
| カーソル退避 `cursor_park` | 8,8 | 8,8 |
| 静かな机の確認 `quiet_confirmed` | False（`quiet_mode = auto`） | False（`quiet_mode = not_required`・机なしでほかの作業と並走） |
| 機械全体の CPU の平均 `machine_cpu_mean_pct` | 6.69 | 65.00 |
| 開始時刻 `started_utc` | 2026-12-06T02:58:14Z | 2026-12-06T09:17:49.527Z |
| 採取の置き場 | `target\perf\idle-memory-growth\memlong-1-recount\`（元は別の作業場の `target\perf-loop\idle-cpu-load\iter-7\memlong-1\`・同一のバイトであることを `cmp` で確かめた） | `target\perf\idle-memory-growth\hour-before-1\`（`breakdown.txt`・`judge.txt`・`run-meta.txt`・`procs.csv` を `results/hour-before-1/` へ写し、同一のバイトであることを `cmp` で確かめた。`run.log` は `target\` に置いたまま） |
| 内訳の道具 | `tools/perf/idle-breakdown.py run`（`mem` の行あり） | `tools/perf/idle-breakdown.py run`（`mem` の行あり）・`tools/perf/judge-perf.py --mode baseline`（`judge.txt`） |

比べるときの違い:

- 走りの長さ: 25 分（定常状態 1424 秒）と 60 分（定常状態 3524 秒）。判定に要る長さと差の上限も水準で違う（`required_sec` 1200 と 3300・`diff_max_mb` 0.120 と 0.300。各 `breakdown.txt` の `mem verdict`）。
- 同時に動かすもの: `memlong-1-recount` は SSP の emo2 が同時に動いていた。`hour-before-1` は SSP なし。
- 静かな机: どちらも `quiet_confirmed = False`。`memlong-1-recount` は `quiet_mode = auto`、`hour-before-1` は `quiet_mode = not_required` で、ほかの作業と並走した。機械全体の CPU の平均は 6.69 と 65.00（各 `run-meta.txt`）。
- ビルド: `git_head` と `exe_sha256` が違う（大きさは同じ 15,071,744 バイト）。検体は `sample_sha256` が同じで、`sample_commit` が違う。
- 同じもの: release・emo2・`RUST_LOG`・`cursor_park`・`precheck = ok`・32bit の SHIORI ヘルパあり。

## 25 分の数え直しと比べの表

| 量 | ⑴ 要件の数（`idle-cpu-load` の 25 分の結果から。窓は分の範囲で取った） | ⑵ 新しい読みの 25 分（`memlong-1-recount/breakdown.txt`） | ⑶ 1 時間（`hour-before-1/breakdown.txt`） |
|---|---|---|---|
| 毎分の底の private | 1 分目 246.9 MB → 24 分目 248.2 MB（5 分目 247.05 → 24 分目 248.16 MB） | 1 分目 246.871 → 24 分目 248.160 MB（24 個。`mem floors` の行に全部） | 1 分目 246.410 → 59 分目 251.551 MB（59 個。`hour-before-1/breakdown.txt` の `mem floors` の行に全部） |
| 前半の傾き（private） | 0.109 MB/分（前半 10 分） | 0.1319 MB/分（定常状態を時間で 2 つに分けた前半・`mem halves`） | 0.0902 MB/分（`mem halves`） |
| 後半の傾き（private） | 0.064 MB/分（後半 10 分） | 0.0511 MB/分（同・後半。判定の後半の窓 3〜4 の傾きも同じ 0.0511） | 0.0526 MB/分（`mem halves`。判定の後半の窓 3〜4 の傾きも同じ 0.0526） |
| 前半の傾き（WorkingSet） | 0.181 MB/分 | 0.1948 MB/分 | 0.1411 MB/分（`mem halves`） |
| 後半の傾き（WorkingSet） | 0.080 MB/分 | 0.0735 MB/分 | −5.3816 MB/分（`mem halves`。WorkingSet の刈り込みのため、この走りでは読めない。下の注） |
| トークの回数 | 5〜24 分目で 52 回（全体 65 回） | 定常状態で 63 回・後半の窓で 32 回（`mem talks`） | 定常状態で 157 回・後半の窓で 79 回（`mem talks`） |
| トーク 1 回あたりの増え | 約 22 KB（5〜24 分目の底の上がり約 1.1 MB を 52 回で割った値） | 19.6 KB（後半の窓の傾き × 窓の長さ ÷ 後半の窓のトーク数・`mem talks`） | 20.5 KB（同じ定義・`mem talks`） |
| WorkingSet − private | 約 32 MB で一定 | 31.217 → 32.156 MB（`mem ws_minus_private`） | 31.278 → −163.578 MB（`mem ws_minus_private`。終わりは WorkingSet の刈り込みのため読めない。下の注） |
| 同時の SSP の private（後半） | 0.18 MB/分 | 0.2273 MB/分（参考・`mem companion`） | `mem companion` の行なし（SSP なし） |
| 判定 `mem verdict` | （判定の行は無かった） | `rising` | `rising` |

窓の取り方の違い:

- ⑴ は、1 分ごとの底を分の番号で切った範囲（前半 10 分・後半 10 分・トークは 5〜24 分目）で数えた。起動直後の落ち着きを除く位置が、道具の決まりと同じとは限らない。
- ⑵⑶ は、道具の定常状態の除き方（起動直後の落ち着きを除く既存の決まり）を通した後の定常状態を、時間で半分に分けた前半と後半、または 4 つの窓のうち 3〜4 番目（後半の窓）で読む。トークの数え方も同じ後半の窓の範囲に限る。
- ⑵ と ⑶ は同じ定義で、並べてよい（条件の違いは条件の表に書いた）。⑴ との差は定義の差であり、同じ値にはならない。傾きは窓の位置で変わる（前半の傾きの方が後半より大きい）ことは、⑴ と ⑵ のどちらでも同じ向きに出ている。

## 判定

### 25 分の数え直し（`memlong-1-recount`）

`mem verdict=rising`（`memlong-1-recount/breakdown.txt`。`latter_slope_mb_per_min=0.0511` が上限 `slope_max_mb_per_min=0.010` を超え、末尾の窓と中間の窓の平均の差 `diff_mb=0.619` が上限 `diff_max_mb=0.120` を超える。定常状態 1424 秒は要る長さ 1200 秒に届いている）。

要件 4.2 の見込み（25 分の走りの後半は「増え続ける」側に入る）と合っている。判定は `rising` なので、見込みとの違いはない。

この 25 分では、頭打ちか遅い増えかは分けられない。分けるのは 1 時間の走りである（`hour-before-1`）。

WorkingSet の刈り込み（`hour-before-1`）: `hour-before-1/procs.csv` の areka の行で、WorkingSet が 2026-12-06T10:09:47Z に 284.3 → 197.5 MB、2026-12-06T10:16:02Z に 184.7 → 89.2 MB と落ち、最後の行（10:17:47Z）は約 88 MB で終わる。同じ間 private は約 251〜253 MB のままで、最後の行は約 251.8 MB である（MB は `procs.csv` のバイトを 1,048,576 で割って手で数えた）。private が減らずに WorkingSet だけが落ちているので、OS が areka の頁を WorkingSet から外したと読める。ほかの作業と並走していたことによるメモリの圧迫が考えられるが、原因は確かめていない。判定は private の毎分の底で読むので、この落ちは判定に入らない。一方、この走りの WorkingSet の後半の傾き（−5.3816 MB/分）と WS − private の終わり（−163.578 MB）は、この落ちを含むので、増えが private ヒープにあるかの読みには使えない。始めの WS − private（31.278 MB）は 25 分の走り（31.217 MB）と同じ水準である。

### 1 時間の走り（`hour-before-1`）

`mem verdict=rising`（`hour-before-1/breakdown.txt`。`latter_slope_mb_per_min=0.0526` が上限 `slope_max_mb_per_min=0.010` を超え、末尾の窓と中間の窓の平均の差 `diff_mb=1.725`（`tail_mean_mb=251.037`・`middle_mean_mb=249.312`）が上限 `diff_max_mb=0.300` を超える。定常状態 3524 秒は要る長さ 3300 秒に届いている。`reason=-`）。

判定に使う走りは `hour-before-1`（直しの前の 1 本）である。判定は `rising` なので、`inconclusive` の走り直しは要らず、`settled` の閉じ方にも当たらない。

25 分の走りとの比べ（どちらも各 `breakdown.txt` の `mem` の行）: 後半の傾きは 0.0511 と 0.0526 MB/分、トーク 1 回あたりの増えは 19.6 と 20.5 KB で、ほぼ同じである。60 分の走りの後半でも、25 分の走りの後半と同じ速さで増えており、60 分の中で頭打ちに向かう様子は出ていない。毎分の底は 59 分目まで上がり続ける（1 分目 246.410 → 59 分目 251.551 MB）。

次に進む枝: `rising` なので、タスク 4（原因の調べ）へ進む。

## 原因・直しと確かめ・閉じ方

直しの前の 1 時間の走りは `rising` で、原因の調べ（タスク 4）から書く。
