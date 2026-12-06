# 記録: idle-memory-growth

数は `results/<run>/` のファイルから写した。写した元のファイル名を表に書く。手で数えた数は「手で数えた」と書く。

## 走りの一覧

| 走り | 水準 | 状態 | 判定に使うか |
|---|---|---|---|
| `memlong-1-recount` | long（25 分・`idle-cpu-load` の走りの生の採取を数え直したもの） | 数え直し済み | 使わない（道具の確かめと要件の数の突き合わせ） |
| `hour-before-1` | hour（60 分） | 未（タスク 3.1・3.2 で足す） | 直しの前の走り |

## 条件の表

出どころは各走りの `run-meta.txt`。

| 項目 | memlong-1-recount | hour-before-1 |
|---|---|---|
| 水準 `profile` | long | （3.2 で足す） |
| 走りの長さ（`env_smoke_exit_ms`） | 1,500,000 ms（定常状態 `steady_sec` 1424 秒） | |
| ビルド `build` | release（`git_head` 4cee9c2a6faa4042ccf23b1c0eb6955cc3c8b74a） | |
| 実行体 | `idle-cpu-load` の `iter-7` の `bin-B\areka.exe`（15,071,744 バイト） | |
| `exe_sha256` | BDBC56ED991A0631DEACC2D6E79E88867DE79A5617FFB7B1CCF485DDB6280DC4 | |
| 検体 | emo2 | |
| 同時に動かすもの | SSP 2.9.42.3000 の えも？？（`companion_ssp_ghost`・面 1000 のまま） | SSP なし |
| `RUST_LOG` | `info,areka_emo_present=debug` | |
| カーソル退避 `cursor_park` | 8,8 | |
| 静かな机の確認 `quiet_confirmed` | False（`quiet_mode = auto`） | |
| 開始時刻 `started_utc` | 2026-12-06T02:58:14Z | |
| 採取の置き場 | `target\perf\idle-memory-growth\memlong-1-recount\`（元は別の作業場の `target\perf-loop\idle-cpu-load\iter-7\memlong-1\`・同一のバイトであることを `cmp` で確かめた） | |
| 内訳の道具 | `tools/perf/idle-breakdown.py run`（`mem` の行あり） | |

比べるときの違い: 走りの長さ（25 分と 60 分）、同時に動かすもの（memlong-1 は SSP の emo2 が同時に動いていた・hour-before-1 は SSP なし）、静かな机の確認の有無、ビルドと `git_head` の違いは、`hour-before-1` を足すときに本表へ書く。

## 25 分の数え直しと比べの表

| 量 | ⑴ 要件の数（`idle-cpu-load` の 25 分の結果から。窓は分の範囲で取った） | ⑵ 新しい読みの 25 分（`memlong-1-recount/breakdown.txt`） | ⑶ 1 時間（`hour-before-1`） |
|---|---|---|---|
| 毎分の底の private | 1 分目 246.9 MB → 24 分目 248.2 MB（5 分目 247.05 → 24 分目 248.16 MB） | 1 分目 246.871 → 24 分目 248.160 MB（24 個。`mem floors` の行に全部） | （3.2 で足す） |
| 前半の傾き（private） | 0.109 MB/分（前半 10 分） | 0.1319 MB/分（定常状態を時間で 2 つに分けた前半・`mem halves`） | |
| 後半の傾き（private） | 0.064 MB/分（後半 10 分） | 0.0511 MB/分（同・後半。判定の後半の窓 3〜4 の傾きも同じ 0.0511） | |
| 前半の傾き（WorkingSet） | 0.181 MB/分 | 0.1948 MB/分 | |
| 後半の傾き（WorkingSet） | 0.080 MB/分 | 0.0735 MB/分 | |
| トークの回数 | 5〜24 分目で 52 回（全体 65 回） | 定常状態で 63 回・後半の窓で 32 回（`mem talks`） | |
| トーク 1 回あたりの増え | 約 22 KB（5〜24 分目の底の上がり約 1.1 MB を 52 回で割った値） | 19.6 KB（後半の窓の傾き × 窓の長さ ÷ 後半の窓のトーク数・`mem talks`） | |
| WorkingSet − private | 約 32 MB で一定 | 31.217 → 32.156 MB（`mem ws_minus_private`） | |
| 同時の SSP の private（後半） | 0.18 MB/分 | 0.2273 MB/分（参考・`mem companion`） | |
| 判定 `mem verdict` | （判定の行は無かった） | `rising` | |

窓の取り方の違い:

- ⑴ は、1 分ごとの底を分の番号で切った範囲（前半 10 分・後半 10 分・トークは 5〜24 分目）で数えた。起動直後の落ち着きを除く位置が、道具の決まりと同じとは限らない。
- ⑵⑶ は、道具の定常状態の除き方（起動直後の落ち着きを除く既存の決まり）を通した後の定常状態を、時間で半分に分けた前半と後半、または 4 つの窓のうち 3〜4 番目（後半の窓）で読む。トークの数え方も同じ後半の窓の範囲に限る。
- ⑵ と ⑶ は同じ定義で、並べてよい。⑴ との差は定義の差であり、同じ値にはならない。傾きは窓の位置で変わる（前半の傾きの方が後半より大きい）ことは、⑴ と ⑵ のどちらでも同じ向きに出ている。

## 判定

`mem verdict=rising`（`latter_slope_mb_per_min=0.0511` が上限 `slope_max_mb_per_min=0.010` を超え、末尾の窓と中間の窓の平均の差 `diff_mb=0.619` が上限 `diff_max_mb=0.120` を超える。定常状態 1424 秒は要る長さ 1200 秒に届いている）。

要件 4.2 の見込み（25 分の走りの後半は「増え続ける」側に入る）と合っている。判定は `rising` なので、見込みとの違いはない。

この 25 分では、頭打ちか遅い増えかは分けられない。分けるのは 1 時間の走りである（`hour-before-1`）。

## 原因・直しと確かめ・閉じ方

1 時間の走りの判定の後に書く（タスク 3.2 以降）。
