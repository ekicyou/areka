# Implementation Plan

> 実装は C33（`multi-ghost-closing`・`extra-character-windows`）の着地の後に、main を取り込んでから始める（タスク 1）。
> 直しの中身はここに前もって書かない。直しは内訳の数が出た後に、改善ループが 1 周に 1 つずつ選んで入れる（タスク 7）。件 2 の直しも、切り分けで areka の側と出たときにだけ足す（タスク 6.4）。
> 測りはどれも静かな机で 1 本ずつ、SSP で emo2 を動かし続けたまま、出力はワークツリーの `target\` の下。

- [x] 1. C33 の着地の後の木で前提を確かめ直す
  - main を取り込み、設計の「C33 の着地の後に確かめ直すこと」の表の 8 行（走りの終わり方・`event=` の名前・門の読みと報告器の起動の場所・SERIKO の刻みの結線・窓と描画面とクリック透過の対象の数・スレッドと役割名・記録の層の場所・印の差し込み口の 3 関数の形）を今のコードで引き直す
  - 違った行があれば design.md とこの tasks.md の該当の所を直してコミットする
  - SSP のゴーストのフォルダを引くプロパティの名前（ukadoc）と、ぱすたのゴーストの名前（SSP の `ghostlist`）を引いて design.md に書く
  - `vendors/sample_ghost/emo2.nar` が上流の最新（ghost_dev の Pages の `.sha256`）と同じかを確かめ、古ければ差し替える。SSP に入っている emo2 の `ghost\master\pasta.dll` の sha256 が検体と同じかを確かめ、違えば SSP の emo2 を同じ版へ更新する（SSP は閉じない）
  - bevy の `TaskPool::default` のスレッド数が論理 CPU 数であることを、使っている bevy_tasks の版のソースで確かめる
  - 完了の形: 8 行それぞれに「同じ」か「違った・直した所」が書かれ、未確定だった 2 つの名前とスレッド数が design.md に入り、検体と SSP の emo2 の `pasta.dll` の sha256 が記録されて等しい
  - _Dispatch: standard — 今の木を読んで設計との差を判断する_
  - _Requirements: 1.1, 4.1, 4.2_

- [x] 2. 時間の印とスレッドの名簿
- [x] 2.1 (P) wintf の `[cost]` 行の集計と組み立てを作る
  - target `wintf::cost`・debug、`kind=window` と `kind=slow`（16,000µs 以上）の 2 つの行を、設計の欄の順のまま組み立てる 1 つの関数を置く
  - 1 秒窓（壁時計・次の記録で閉じる）、所要の列から中央値と p95、`QueryThreadCycleTime` の差の和 `cyc` と窓の `thread_cyc` を持つ（`unsafe` には `// SAFETY:`）
  - 守りが偽のとき時刻も取らず窓にも触らない形にする
  - 完了の形: 兄弟のテストで、見本の窓の行が設計の見本と字で一致し、中央値と p95 が決まった値になり、しきい値以上で `kind=slow` が 1 行出て、守りが偽のとき行が 0 本で通る
  - _Boundary: wintf cost_diag（`world/mod.rs` の部品の宣言を含む）_
  - _Dispatch: standard — 窓の集計とサイクルの読みを新しく書く_
  - _Requirements: 3.1, 3.2, 4.1, 4.3, 4.4, 10.1_

- [x] 2.2 wintf の tick とクリック透過の評価に印を差し込む
  - tick の駆動の 1 回（門の判定・13 本・窓の位置の流し出しの全体）の所要を `cat=tick` へ、`evaluate_targets` 1 回の所要を `cat=clickthrough` へ渡す。窓の状態はそれぞれ呼ぶ側の局所に持つ
  - 既存の `[tick] kind=window` と `tick_diag.rs` には触らない
  - 完了の形: wintf のテストが全部緑で、既存の行（`[tick]`・`wintf::damage`）の形を固定するテストが変更なしで通り、`RUST_LOG=wintf::cost=debug` の短い起動で `[cost] kind=window cat=tick` と `cat=clickthrough` の行が出る
  - _Depends: 2.1_
  - _Dispatch: standard — 既存の駆動の経路に守り付きで差し込む_
  - _Requirements: 3.1, 4.1, 4.2, 4.3, 7.1, 7.2_

- [x] 2.3 (P) areka-seriko の `[cost]` 行を作り、SERIKO の刻みに差し込む
  - target `areka_seriko::cost`・区分の語 `seriko_tick`、行の形・守り・窓・しきい値は wintf と同じ小さな写しを置く
  - `SerikoMsg::Tick` の腕の `on_tick` と表示の指令の発行の所要を渡す。窓の状態はアクターのスレッドの局所に持ち、刻みの時刻・順序・回数には触らない
  - 完了の形: 兄弟のテストで wintf と同じ見本の行が字で一致し、守りが真でも偽でも `on_tick` の返す指令と発行の順が同じで、areka-seriko のテストが全部緑
  - _Boundary: areka-seriko cost_diag, actor_
  - _Dispatch: standard — 写しの形は 2.1 と同じだが刻みの経路への差し込みを含む_
  - _Requirements: 3.1, 3.2, 4.1, 4.2, 4.3, 4.4, 7.1, 7.2, 10.1_

- [x] 2.4 bevy のタスクプールのワーカーをスレッドの名簿に載せる
  - 固定語彙に `compute_pool`・`decode_pool` を足す（既存の語の値と順は変えない）
  - World を組む所で、最初の `get_or_init` より前に `ComputeTaskPool` を今の既定と同じスレッド数の `TaskPoolBuilder` と `on_thread_spawn` で初期化し、ワーカーを `compute_pool` で登録する。初期化済みなら何もしない
  - `WintfTaskPool` のワーカーを `decode_pool` で登録する（スレッド数は変えない）。登録の失敗は `warn!` で続ける
  - 完了の形: テストで語彙に 2 語が入り既存の語が変わらないこと、プールのスレッド数が既定と同じでワーカーが `compute_pool` で名簿に載ること、2 度目の World の組み立てで何もしないことが確かめられ、wintf のテストが全部緑
  - 2.1 が `world/mod.rs` に印の部品を宣言した後に行う（同じファイルを触るため並べない）
  - _Depends: 2.1_
  - _Dispatch: standard — プールの初期化の順を既存の get_or_init の前へ置く_
  - _Requirements: 3.1, 3.3, 4.2_

- [x] 3. 測りの道具
- [x] 3.1 (P) 相手のプロセスと WorkingSet の採取、走りの前の確かめ、条件の欄を足す
  - `invoke-perf-run.ps1` に `-Companions`・`-CompanionGhost`・`-CompanionSurface` を足し、採取の輪の同じ `Get-Counter` の結果から `procs.csv`（設計の見出し）を書く。`cpu.csv` の書き方・見出し・刻みは変えない
  - 走りの前の確かめ `companion_absent`・`companion_ghost_mismatch`（SSTP `GetProperty` の `activeghostlist` の各ゴーストの `path` の末尾のフォルダ名を `-CompanionGhost` のフォルダ名と比べる）・`sample_version_mismatch`（`pasta.dll` の sha256）を行い、失敗なら areka を起こさず理由の語を残して終了コード 6（共通の定義に `$EXIT_COMPANION = 6`）で終える
  - `run-meta.txt` の末尾に `[conditions]` の節（設計の欄の表・`companion_ssp_path` を含む）を足し、途中で相手が消えたら相手の欄を空にして `companion_lost_at` を残す
  - 完了の形: `invoke-perf-run.ps1 -SelfTest` が前と同じ結果で通り、新しい引数の検査（名前の文字種・面の番号）の自己較正が足されて通る
  - _Boundary: invoke-perf-run, invoke-perf-run.procs, perf-loop.common の終了コードの定義_
  - _Dispatch: standard — 採取の輪と SSTP の読みを新しく足す_
  - _Requirements: 1.4, 1.5, 1.6, 1.7, 1.8, 2.1, 2.2, 2.3, 5.2, 5.4_

- [x] 3.2 (P) 内訳の集計 `idle-breakdown.py run` と WorkingSet の内訳を作る
  - `run.log`・`cpu.csv`・`procs.csv`・`run-meta.txt` から、設計の 10 区分（`logging` は内数）の CPU・回数・中央値・p95 と、`other`（0 でも `0.00`）、`perf(process)` と `cpu.csv` の定常の平均を `breakdown.txt` に書く。定常の窓は `judge-perf.py` と同じ、行の読み方は `perf_lines.py` に `[cost]` 行の読みだけを足す
  - `--marks-off` を渡したとき印の費用を書き、SSP の数を同じ窓の同じ時刻の行だけで出す
  - WorkingSet の 3 区分の見積もりと実測、SSP との差、傾きと最大 − 最小と `growing` を書く
  - `fixtures-breakdown/` に手で検算できる走りを置き、`idle_breakdown_selftest.py`（`--selftest`）で区分の値・`other`・印の費用・WorkingSet の見積もりと傾き・窓の外の SSP の行を除くことを決まった値で確かめる
  - 完了の形: `python tools/perf/idle-breakdown.py --selftest` が通り、端末の出力が `IDLE-BREAKDOWN <sub> code=<n> out=<path>` の 1 行だけ
  - _Boundary: idle-breakdown, perf_lines, fixtures-breakdown_
  - _Dispatch: standard, effort high — 区分の差し引きの算定を新しく書く_
  - _Requirements: 1.7, 3.1, 3.2, 3.3, 3.4, 3.5, 5.1, 5.2, 5.3, 5.4_

- [x] 3.3 `idle-breakdown.py` に件 2 の並べと前後の区分の差を足す
  - `gaps` は ⑴ の系列を `judge-perf.py` の定義から `importlib` で読み、間隔の `count p50 p95 max` と、172.5ms を超えた間隔ごとの `held_by`（前提 A10 の規則）を `gaps.txt` に書く
  - `compare` は A の 2 本と B の 2 本の `breakdown.txt` から区分ごとの平均と差を `breakdown-compare.txt` に書く
  - 完了の形: 自己較正に長い間隔の見本（区分の行が重なる間隔は `held_by=<区分>`・重ならない間隔は `held_by=none`）と比べの見本が足されて通る
  - _Depends: 3.2_
  - _Dispatch: standard — 分けの規則と比べを新しく書く_
  - _Requirements: 6.3, 10.1, 10.2, 10.5_

- [x] 3.4 (P) 副指標の床 `noise_floor` を採否に足す
  - 目標の定義の `[secondary_metrics] noise_floor` を、今の `perf-compare.py` が目標を読むのと同じ形（自前の `tomllib`）で読み（`GOAL_SCHEMA` の足しは 3.5）、床を持つ副指標は B の平均が A の平均を `max(1.05 倍の幅, |A1−A2|, 床)` より大きく超えたときだけ悪化とする
  - 完了の形: `perf_compare_selftest.py` に床の有無の両方の見本が足されて通り、床が無いときの既存の見本の結果が 1 つも変わらない
  - _Boundary: perf-compare_
  - _Dispatch: mechanical — 設計が規則の式を与えている_
  - _Requirements: 4.5, 6.3, 6.4_

- [x] 3.5 (P) 目標の定義の鍵と目標 `idle-cpu-load` を足す
  - `GOAL_SCHEMA` に任意の鍵（`out_root`・`final_criteria`・`verdict_runs`・`rank_rust_log_extra`・`ab_rust_log_extra`・`noise_floor`・`[companions]`・`recheck_profile`・`recheck_noise_pct`）を足し、`GOAL_TEXT_TEMPLATE` の合否の文を `final_criteria`・`verdict_runs`・水準から組む
  - `goals/idle-cpu-load.toml` を設計の表の値で、`goals/idle-cpu-load.goal.md` を `goal-text` の出力と字で一致させて置く
  - 完了の形: `perf_ledger_selftest.py` が通り、`draw-load-parity` の `goal-text` の出力が `draw-load-parity.goal.md` と字で一致したままで、`idle-cpu-load` の出力が新しい `.goal.md` と字で一致する
  - _Boundary: perf_ledger_goal, goals_
  - _Dispatch: standard — スキーマと文の雛形の組み立てを広げる_
  - _Requirements: 1.1, 1.3, 2.1, 9.1, 9.2_

- [x] 3.6 ループの測りの手順に新しい鍵と内訳の呼び出しと測り直しを足す
  - `perf-loop.measure.ps1`・`perf-loop.common.ps1` が出力の根・相手のプロセス・順位付けと交互の走りの `RUST_LOG` の足し・判定の走りの本数と判定式の選びを目標の定義から読む
  - BASELINE と FINAL で release を `verdict_runs` 本回し、FINAL は `final_criteria` が全部で通り、⑴〜⑶ が BASELINE の 2 本より悪くない（床を持つ副指標は BASELINE の 2 本のぶれを幅にする）ときだけ合格にする
  - `rank` と `compare` の後に `idle-breakdown.py` を呼び、失敗は警告の 1 行で続ける。`measure-ab -Iter <n> -Recheck` で `recheck_profile` の水準の A→B→A→B を `iter-<n>\ab-recheck\` へ出す
  - 完了の形: `perf-loop.ps1 selftest` に新しい鍵の有無の両方の見本が足されて通り、鍵が無いときの既存の結果が変わらない
  - _Depends: 3.1, 3.2, 3.3, 3.4, 3.5_
  - _Dispatch: standard, effort high — ループの相の分岐を複数の鍵で広げる_
  - _Requirements: 1.1, 1.2, 1.3, 2.1, 3.5, 6.3, 6.5, 9.1, 9.2, 9.4, 9.6_

- [x] 3.7 `tools/perf/README.md` に新しい行と道具の節を書く
  - `[cost]` 行（target・欄・語）、役割名 `compute_pool`・`decode_pool`、`procs.csv`、`run-meta.txt` の `[conditions]`、終了コード 6、`idle-breakdown.py` の 3 つの使い方、目標 `idle-cpu-load`、面 1002 の対の走りの手順、§16 の `-Companions` での SSP の採り方を書く
  - 完了の形: README に上の節があり、書いた欄の名前と順がコードとテストの見本と字で一致する
  - _Depends: 2.2, 2.3, 2.4, 3.6_
  - _Dispatch: mechanical — 設計の文言を写す_
  - _Requirements: 4.6_

- [x] 4. 改善ループの係とスキル
- [x] 4.1 (P) ループの係 4 つから目標の名前の書き込みを外し、内訳と候補を読ませる
  - `perf-analyze` は台帳と設計の在り処を目標の定義の `spec_dir` から引き、`spec_dir` の `design.md` の「直しの候補」と `breakdown.txt` を読み、大きい区分から選んで選ばなかった区分と理由を `skipped_candidates` に返す。ほかの spec の持ち物を直すときはその spec の名前を返す
  - `perf-measure` は `breakdown.txt`・`breakdown-compare.txt` の要点を数行で返す。`perf-implement`・`perf-review` は目標の名前の書き込みだけを外す（制約の中身は変えない）
  - 完了の形: 4 つの係の文書に `draw-load-parity` の決め打ちが残らず、`draw-load-parity` の目標で読んだときの手順が今と同じになっている
  - _Boundary: .claude/agents_
  - _Dispatch: standard — 係の手順を目標の定義に従わせる書き換え_
  - _Requirements: 6.1, 6.2, 8.1, 8.3_

- [x] 4.2 (P) スキル `perf-loop-iteration` に出力の根・終了コード 6・測り直し・止まりの報告を足す
  - 出力の根を目標の定義から引く（`%LOCALAPPDATA%` の書き込みを外す）。終了コード 6 は TOOLFIX へ入れない
  - 終了コード 6 のとき、`companion_absent` なら `run-meta.txt` の `companion_ssp_path` の SSP を起こして SSTP を最大 60 秒待ち、`companion_ghost_mismatch` なら SSP の `ghostlist` で `path` の末尾のフォルダ名が `[companions] ghost` と同じゴーストの名前を引き、SSP の MCP で `\![call,ghost,<その名前>]`（emo2 なら `えも？？`）を送り、1 度だけ回し直す。また 6 なら `STOPPED reason=companion_missing`。SSP とほかのゴーストは閉じない
  - `NO_DIFF` で `noise` ≥ `recheck_noise_pct` なら `-Recheck` で 1 度だけ測り直して採否を決める。`plateau`・`iteration_cap` では完了にせず、最後の内訳・⑷a までの残りの差・試した候補と結果を数で並べて止まる
  - 完了の形: スキルの相の表に 3 つの扱いが入り、開発者に質問しない決まりが残っている
  - _Boundary: .claude/skills/perf-loop-iteration_
  - _Depends: 3.6_
  - _Dispatch: standard — ループの相の扱いを設計どおりに足す_
  - _Requirements: 1.8, 6.2, 6.4, 9.6_

- [x] 5. 道具と印を確かめる
- [x] 5.1 自己較正とテストで既存の判定と行が変わらないことを確かめる
  - `judge-perf.py --selftest`・`perf-loop.ps1 selftest`・`perf_compare_selftest.py`・`perf_ledger_selftest.py`・`invoke-perf-run.ps1 -SelfTest`・`idle-breakdown.py --selftest` を回す
  - 触ったクレート（wintf・areka-seriko）と、既存の行の形を固定するクレートのテストを回す
  - `perf-rank.py` の段②が役割名 `compute_pool`・`decode_pool` を名簿の役割として数える（`unregistered_rest` に落ちない）ことを確かめ、落ちるなら段②の役割の扱いを直して自己較正に見本を足す
  - 完了の形: fixture の判定の結果が本 spec の前と 1 つも変わらず、全部緑
  - _Depends: 2.2, 2.3, 2.4, 3.6_
  - _Dispatch: standard — 結果次第で perf-rank の役割の扱いを直す_
  - _Requirements: 4.2, 4.5_

- [x] 5.2 実機で採取と確かめと印の行を確かめる
  - 静かな机で SSP の emo2 を動かしたまま、`invoke-perf-run.ps1 -Companions ssp -DryRun` と短い 1 本（印を出す）を回す
  - SSP を止めた状態で走りが始まらず `companion_absent` と終了コード 6 が残ることを確かめる（終わったら SSP を起こして emo2 に戻す）
  - 完了の形: `procs.csv` と `[conditions]` の欄が出て `cpu.csv` が前と同じ形、`run.log` に `[cost]` の 3 つの語の行と `compute_pool`・`decode_pool` の `perf(thread)` の行が出て、`idle-breakdown.py run` と `gaps` がその走りで code=0 で終わる
  - _Depends: 5.1_
  - _Dispatch: standard — 実機の確かめで失敗の切り分けがありうる_
  - _Requirements: 1.2, 1.3, 1.5, 1.6, 1.7, 1.8, 4.1, 4.3, 4.4_

- [x] 6. 直す前の数と内訳と件 2
- [x] 6.1 emo2 の直す前の走りを取り、内訳を出す
  - release・`short`・SSP の emo2 と同時で、印を出さない 2 本と印を出す 2 本を回す（ループの init と BASELINE・RANK を使ってよい）
  - 印を出さない 2 本で ⑷a・⑴〜⑶（`judge-perf.py --mode verdict`）、印を出す 2 本で `breakdown.txt`（`--marks-off` で印の費用）を出す
  - テクスチャが WorkingSet に数えられるかを `working_set_bytes` と GPU のカウンタで決める。「そのほか」が 25% 以上なら段③で割るか、割れない理由を数と並べる
  - `verification.md` を作り、測りの条件・直す前の数（brief の数との並び・SSP の数）・内訳・門の採否の根拠（`tick_fixed` と `seriko` を分けた表）・WorkingSet の内訳を、出どころの走りのフォルダと道具の呼び方つきで書く
  - WorkingSet には目標の値を置かず、縮める直しはしないことを節 5 に書く
  - 完了の形: `verification.md` の節 1〜5 に emo2 の数が入り、各数に `target\` の下の出どころがある
  - _Depends: 5.2_
  - _Dispatch: standard — 実機の測りと数の読み_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.6, 1.7, 1.8, 2.1, 2.4, 2.5, 3.1, 3.2, 3.3, 3.4, 3.5, 5.1, 5.2, 5.3, 5.4, 5.5, 11.1, 11.2, 11.3_

- [x] 6.2 面 1002 の直す前の対の走りを取る
  - 最新のぱすたの検体で根を `target\` の下に組み（sha256 を記録）、SSP に入っているぱすたの `pasta.dll` の sha256 が同じかを確かめ（違えば SSP のぱすたを同じ版へ更新する）、SSP のゴーストを MCP で emo2 からぱすたへ替え、areka と SSP の両方で面 1002 を出して、`-Companions ssp -CompanionGhost pasta-in-windows -CompanionSurface 1002` の対を 2 本取る。測り終えたら SSP を emo2 へ戻す
  - `judge-perf.py --mode baseline` の ⑷a の値と `breakdown.txt` を出す（⑴ は使わない）
  - 完了の形: `verification.md` の節 1〜3・5 に面 1002 の areka と SSP の CPU と WorkingSet と内訳が brief の数（15.4%・176 MB／5.6%・94 MB）と並んで入り、SSP が測りのあいだ面 1002 を出していたことが `surface` の欄で示されている
  - _Depends: 6.1_
  - _Dispatch: standard — 実機の手順と数の読み_
  - _Requirements: 2.2, 2.3, 2.4, 3.1, 5.1, 5.2, 5.3, 5.4, 11.1, 11.2_

- [x] 6.3 件 2 を切り分ける
  - 6.1 の SSP と同時の走りに `idle-breakdown.py gaps` をかけ、長い間隔ごとに区分の行と時刻で並べて `held_by` を読む
  - 間隔の p50・p95・最大と本数を、brief の SSP なしの走りの数（p95 167.1ms・103 本）と並べる。原因の切り分けに要るときだけ SSP を止めた走りを足す（終わったら SSP を起こして emo2 に戻す）
  - どの区分も持っていなければ外の取り合いとして根拠を書いて閉じる。areka の区分が持っていれば、その区分と数を書いて 6.4 を足す
  - 完了の形: `verification.md` の節 7 に並べと分けと、閉じた根拠か直す区分のどちらかが書かれている
  - _Depends: 3.3, 6.1_
  - _Dispatch: standard — 時刻の並べから原因を判断する_
  - _Requirements: 10.1, 10.2, 10.4, 10.5_

- [x] 6.4 件 2 が areka の側なら直して交互に測る
  - 6.3 で areka の側と出たときだけ行う（外なら「該当なし」と書いて閉じる）。直しのタスクの中身は 6.3 の数が出た後にここへ書き足す
  - 直しは要件 7 の守りの下で入れ、SSP と同時の A→B→A→B で、⑴ の p95 の B の平均が A の平均より `max(|A1−A2|, 10ms)` 以上小さく、`perf-compare.py` が WORSE でないときだけ採る
  - 完了の形: `verification.md` の節 7 に直しの前後の間隔の p95 と採否が書かれているか、「該当なし」と書かれている
  - _Depends: 6.3_
  - _Dispatch: standard, effort high — 直しの中身は数が出るまで決まらない_
  - _Requirements: 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 10.3, 10.5_

- [x] 7. 改善ループを回して ⑷a を通す
  - 目標 `idle-cpu-load` でスキル `perf-loop-iteration` を、開発者の承認を待たずに FINAL の合格か `STOPPED` まで回す。1 周に 1 つの直し、採ったら次の周で内訳を測り直してから選ぶ
  - 直しは要件 7 の守り（コマ送りの時刻と回数・時刻を遅らせない・絵・当たりとクリック透過と窓・イベントの流れ・失敗の記録）の下で入れ、ほかの spec の持ち物（F1 の `tick-gate-adoption`・`background-result-tick-wake` を含む）も本 spec の中で直し、その spec の名前と引き取った範囲を台帳に書く
  - 各周の選んだ理由・数・採否・区分の差を `verification.md` の節 6 へ写す
  - 完了の形: 台帳が FINAL の合格（release の 2 本とも ⑷a が通り、⑴〜⑶ が直す前より悪くない）を記録しているか、止まりの規則で `STOPPED` になり内訳と残りの差と試した候補が数で報告されている
  - _Depends: 4.1, 4.2, 6.4_
  - _Dispatch: standard, effort high — 直しはループの周ごとに内訳から決まる_
  - _Requirements: 6.1, 6.2, 6.3, 6.4, 6.5, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 8.1, 8.2, 8.3, 9.1, 9.2, 9.3, 9.4, 9.6_

- [x] 8. 完了の記録をまとめる
- [x] 8.1 面 1002 の直した後の対の走りを取る
  - 6.2 と同じ手順で、直した後の areka と SSP の対を 2 本取る（終わったら SSP を emo2 へ戻す）
  - 完了の形: `verification.md` の節 8 に面 1002 の直した後の CPU と WorkingSet が直す前と SSP と並んで入り、合否に使わないことが書かれている
  - _Depends: 6.2, 7_
  - _Dispatch: standard — 実機の手順と数の読み_
  - _Requirements: 9.5, 11.1, 11.2_

- [x] 8.2 `verification.md` を仕上げる
  - 節 8 に FINAL の 2 本の ⑷a・SSP と同じ表・⑴〜⑶ の比べ、節 7 に件 2 の直した後の間隔（直す前と並べて）、節 9 に引き取った範囲（spec の名前と範囲）、節 10 に未解決の点（直さなかった区分・残りの差・理由と数）を書く
  - 完了の形: 設計の `verification.md` の構成の 10 節が全部埋まり、どの数にも出どころの走りと道具の呼び方がある
  - _Depends: 6.4, 8.1_
  - _Dispatch: mechanical — 台帳と走りの出力を構成どおりに写す_
  - _Requirements: 8.3, 9.3, 10.5, 11.1, 11.2, 11.3, 11.4_

## Implementation Notes
- 4.2 への申し送り: SKILL.md の `skipped_candidates` の語の一覧に `no_candidate`（区分に当たる候補が無い）を足し、`--event no_candidate`（全部除外）と書き分ける。`templates/agent-prompts.md` の「候補の中身は C16〜C20」と SKILL.md の例の目標名 `draw-load-parity` を目標の定義に従う書き方へ直す。
- 3.3 への申し送り: 印を出さない走りに `idle-breakdown.py run` をかけると、tick の `[cost]` が無いのに apply・compose・present を和に足すため `other` が detail の和より小さく出る。tick の行が無いときの扱いを detail と揃えるか考える。
- 範囲外（完了の棚卸へ）: invoke-perf-run.ps1 の既存の `Stop-Run` の文（trap の `Format-UnexpectedError`・出力先や `-BinDir` のパス・静かさの確かめの起動の失敗）は、日本語の環境や非 ASCII のパスで端末に非 ASCII を出しうる。`Stop-Run` の中で 1 度 `ConvertTo-PrintableAscii` を通せばまとめて覆える。
- 3.7 への申し送り: `breakdown.txt` の apply・compose・present の行は、tick の `[cost]` が無い走りで `inner=ui` を持つ（和に足さない）。README に書く。
- 6.1 への申し送り: t52-marks の `[conditions]` の `companion_ssp_ghost`・面は直す前の道具で書いたもの（えも2DEBUG）なので verification.md へ写さない。SSP のゴーストと面は直した後の走りの値を使う。
- 面 1002 の測りで SSP・areka のぱすたがランダムトークで面を戻す（SSP のぱすたは 60〜90 秒ごと）。走りの前に両方へ `OnPastaCallFunction`「自動トーク停止」を送る（保存されない・SSP を落とせば元どおり）。8.1 も同じ手順。
- 7・8 への申し送り: ⑴ の窓 C（`judge-perf.py` の `judge_window_intervals`）は、まばたきのアニメの空白（bind が 1400 を止めた所や 1402 の 1 巡の終わりから、次の bind の適用まで）を長い間隔として数え、トークとの重なりしだいで p95 が跳ぶ。タスク 7 の ⑴ の採否と FINAL の BASELINE との比べが歪みうるので、窓 C を直すか判定のときに ⑴ を確かめ直すかを 7・8 で決める。
- 範囲外（完了の棚卸へ）: カーソルがキャラ窓の上で止まっている間、`on_char_pointer_moved`（`crates/areka-input/src/lib.rs`）が毎 tick 当たり判定を解き、間引きがその結果を捨てている。解く前に間引きと同じ位置の比べで返す直しとそのテストは `target\perf-loop\idle-cpu-load\iter-4\deferred-hit-test` に置いてある（README に根拠と変異の確かめ）。採るには、A/B の走りでカーソルをキャラ窓の上に置く選択肢が道具に要る（測りの走りはカーソルを窓の外の定位置へ置く）。
- 完了時にその場で解決: check-quiet.ps1 の 4（カウンタの読み損ね）を、走行の前（invoke-perf-run.ps1 の `Get-QuietAttemptStep`）と後（perf-loop.measure.ps1 の `Invoke-MeasureQuietAfter`）の両方で 2 と同じく `[quiet] retry_max` の回数だけ確かめ直すようにした。使い切ってもなお 4 なら今までどおり MEASURE_FAILED。
- 完了時にその場で解決: invoke-perf-run.ps1 の `Stop-Run` の入口で理由の文に `ConvertTo-PrintableAscii` を 1 度通し、端末の failed: の行を ASCII だけにした（perf-loop が読む moved to: の行は実在のパスのまま）。
- 完了時にその場で解決: perf_ledger_goal.py の `[secondary_metrics] noise_floor` の検査を perf-compare.py と同じ「0 より大きく有限」にそろえた（goal-check が 0 を通さない）。
- 完了時にその場で解決: invoke-perf-run.ps1 の使い方の `-Companions` の行の spec 名と、perf-loop.ps1 の自己較正の一覧の `Task = 'idle-cpu-load 3.6'` を外した（Task はどこからも読まれないので検査の束の名前 `goal-optional-keys` にした）。
- 完了時にその場で解決: 3.3 の申し送り（印を出さない走りで `other` が detail の和より小さく出る）は 3.3 で直っていた（tick の `[cost]` が無ければ apply・compose・present を和に足さず `inner=ui` を付け、`idle_breakdown_selftest.py` の no_tick が other と detail の和の一致を固定する）。コードは変えていない。
