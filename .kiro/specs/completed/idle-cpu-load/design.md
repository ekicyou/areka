# 設計: idle-cpu-load

> 本設計が決めるのは 4 つだけである: ⑴ 足す時間の印（置き場・target・行の形・既定の INFO で費用 0 にする守り）、⑵ 測り方（道具の足し方・WorkingSet の採り方・走りごとの条件の記録）、⑶ 判定の手順（⑷a の合否・交互の測りの採否）、⑷ 直しの候補の順の付いた一覧（仮説）。**直しそのものは設計しない。** 直しのタスクは、内訳の数が出た後に足す。
>
> コードの位置と行の番号は、C33（`multi-ghost-closing`・`extra-character-windows`）の着地の後の main（`bfeb69459`）で引き直した（末尾「C33 の着地の後に確かめ直すこと」）。

## Overview

**目的**: areka が何もしていないあいだに使う CPU を、SSP の水準（`judge-perf.py` の判定式 ⑷a＝定常の平均 3.0% 未満）まで下げる。そのために、待機の CPU と WorkingSet の内訳を今の main の数で出し、内訳の大きい所から 1 つずつ直し、直しの前後を交互に測って採否を決める。

**使う人**: v0.2.0 を公開する開発者（合否と SSP との並びを `verification.md` で読む）、直す所を決める人（内訳の表を読む）、自走の改善ループ（内訳の表と台帳を読んで直しを選ぶ）。

**変えること**: `tools/perf/` に SSP などの相手のプロセスを同じ数え方で採る口と WorkingSet の採取と内訳の集計を足し、wintf と areka-seriko に新しい時間の印を足し、既存の自走の改善ループに本 spec の目標を載せる。直しはループが 1 周に 1 つずつ入れる。

### Goals

- emo2（release・`short`）で、SSP で emo2 を動かし続けたまま、判定式 ⑷a が 2 本以上の走りの全部で通る。
- 待機の CPU の内訳（10 区分）と WorkingSet の内訳（3 区分）が、areka と SSP の同じ時の数と並んで `verification.md` に残る。
- 件 2（SSP と同時の走りのコマの適用の間隔の遅れ）が、areka の側か外の取り合いかに分けられ、areka の側なら直っている。

### Non-Goals

- コマ送りの回数・時刻を変えること。差分の描き直しの決まり。適用の中の 16 ms を超える尾（`present-emit-tail-latency`）。
- 既存の記録の行の形、判定式の較正値を変えること。
- WorkingSet を縮める直し（内訳を出すまで）。
- 直しの中身の設計（直しの候補は仮説として並べるだけ）。

## Boundary Commitments

### This Spec Owns

- **測りの道具の足し**: `invoke-perf-run.ps1` の相手のプロセスと WorkingSet の採取（`procs.csv`）と走りの条件の欄、走りの前にカーソルを定位置へ置くこと（`invoke-perf-run.facts.ps1`）とその自己較正（`invoke-perf-run.selftest.ps1`）、内訳の集計 `idle-breakdown.py`、自走の改善ループの目標 `idle-cpu-load` とその目標を回すための道具の足し。
- **新しい時間の印**: target `wintf::cost`（tick・クリック透過の評価）と `areka_seriko::cost`（SERIKO の刻み）の `[cost]` 行。target `areka_runtime::frame_cost` の `[frame_cost]` 行（毎フレームの処理の相別の所要・`crates/areka-runtime/src/frame/phase_cost.rs`）。bevy のタスクプールのワーカーをスレッド名簿へ載せること（確かめは専用のテストバイナリ `crates/wintf/tests/compute_pool.rs`）。
- **内訳と測りの記録**: `.kiro/specs/idle-cpu-load/verification.md`・`loop-ledger.md`・`results/`。
- **直し**: ループが内訳から選んで入れる直し。場所がほかの spec の持ち物（刻みを省く門〔`tick-gate-adoption`〕・背景の結果で tick を起こす仕組み〔`background-result-tick-wake`〕）でも、本 spec の中で入れる。
- **件 2 の切り分け**と、areka の側なら直し。
- **刻みを省く門の公開の口（F1）**: wintf の公開の口 `TickWaker`・`WakingSender`・`waking_channel`（背景のスレッドから次の tick を起こす）と `EcsWorld::set_tick_gate`（門の有効をアプリが組み立て時に決める）。wintf に依存しないエンジンが届けた後に呼ぶ `areka-actor` の配送の呼ばれ口（`crates/areka-actor/src/delivery.rs` の `install_delivery_hook`・`delivered`）。門を有効にしても wintf の部品がすべて正しく動くこと（文字送りを含む）。

### Out of Boundary

- 既存の行（`wintf::damage`・`perf(apply_show)`・`[tick] kind=window`・`perf(thread)`／`perf(process)`・発話区間の `event=`）の文言・欄・順・水準・target。
- `cpu.csv` の見出し（`timestamp,cpu_percent_1core`）と、`judge-perf.py` の判定式と較正値（⑷a の 3.0%・⑴ の 172.5ms・ウォームアップ 60 秒ほか）。
  - 例外: ⑴ の窓 C の条件 5（アニメが止まった後の空白を間隔に数えない・`judge-perf.py` 0.6.0）。較正値は変えない（`requirements.md` の改訂欄 2026-12-06）。
- コマ送りの回数と時刻、差分の描き直しの条件、動く絵の再生の決まり。
- WorkingSet を縮める直し。描画面の数と大きさを変えること（`wintf-surface-auto-promotion`・`balloon-text-visual-tree` の持ち物）。
- SSP とぱすたの検体の中身（取り寄せて使うだけ）。

### Allowed Dependencies

- `tools/perf/` の既存の道具（`invoke-perf-run.ps1`・`check-quiet.ps1`・`judge-perf.py`・`perf-rank.py`・`perf-compare.py`・`perf-loop.ps1`・`perf-ledger.py`・`perf_lines.py`）を呼び、その出力を読む。
- Windows の性能カウンタ（`Get-Counter` の `\Process(*)\…`・`\GPU Process Memory(*)\…`）。新しい外部の依存は足さない（Python のパッケージは変更 0）。Cargo.toml は 7 本を変える: wintf に機能 `test-support`（試しの口 `tick_waker::testing`）を足し、areka・areka-runtime・areka-session・areka-input・areka-placement・areka-emo-text の 6 本が wintf をその機能つきで dev-dependency に足す。外部のクレートは足さない。
- `tracing` の debug の行と `tracing::enabled!` の前置ガード（`tick_diag.rs`・`render.rs` と同じ型）。
- wintf のスレッド名簿 `thread_registry::register_current_thread`、bevy_tasks 0.19 の `TaskPoolBuilder::on_thread_spawn`（wintf は `bevy_tasks` を既に直接の依存に持つ）。
- 依存の向き: `areka` → `areka-runtime` → `areka-seriko`／`wintf`。areka-seriko は wintf に依存しない（印の集計の型は各クレートに置く）。
- 門の起こし方でも依存は足さない: kanade・`areka-sylphya`・`areka-mcp`・`areka-actor` は wintf に依存しない。これらは線へ届けた後に `areka-actor` の配送の呼ばれ口（`delivered`）を呼ぶだけで、呼ばれ口へ `TickWaker::wake` を結ぶのは areka の 1 か所（`tick_gate_config::install_delivery_wake`）。areka が自分で線を作る所は `WakingSender` に包む。

### Revalidation Triggers

- 新しい `[cost]` 行の文言・欄・target を変えたとき → `idle-breakdown.py` とその自己較正、`tools/perf/README.md` の節。
- スレッド名簿の役割名を足したとき → `perf-rank.py` の段②と `perf(thread)` を読むクレートのテスト。
- 目標の定義の鍵を足したとき → `perf_ledger_goal.py` の `GOAL_SCHEMA`・`perf-loop.ps1 selftest`・`draw-load-parity` の目標が今までどおり読めること。
- 本 spec の完了の手続きで spec のフォルダが `completed/` へ移るとき → `goals/idle-cpu-load.toml` の `spec_dir`。
- C33 の着地（末尾の節）。

## Architecture

### Existing Architecture Analysis

待機中に回っているものと、今の記録で読めるかは次のとおり（ギャップ分析 §1.3・§2）。

| 回るもの | スレッド（名簿の役割名） | 待機中の頻度 | 今読める印 |
|---|---|---|---|
| ECS の tick（13 本） | `ui` | 画面の更新ごと（この機械は約 120 回/秒） | `[tick] kind=window`（1 秒窓・壁時計と `ui_cpu_us`） |
| 多スレッドの実行器の 7 本の係・`tree_system` の並列の巡回 | bevy の `ComputeTaskPool`（名簿に無い＝`unregistered_rest`） | tick ごと | 無い |
| クリック透過の評価 `evaluate_targets` | `ui`（tick の外） | vblank ごと | 無い |
| カーソル監視 `GetCursorPos` | `cursor_monitor` | 12ms ごと | `perf(thread)` |
| SERIKO の 16ms の刻みと `on_tick` | `ticker_loop`・`actor:*` | 62.5 回/秒 | スレッドの CPU だけ |
| 表示の適用・描き直し | `ui` | 変化のあるときだけ | `perf(apply_show)`・`wintf::damage` |
| WUC の暗黙の反映 | `ui`（メッセージの汲み上げの中）と OS のスレッド | 画面の更新ごと | 無い（差し引きでだけ読める） |

- 合成層は WUC で、明示の commit は無い（`CommitComposition` のスケジュールは係が 0 本）。要件の「DComp の commit に当たる所」は、本設計では「UI スレッドの tick の外の時間」として差し引きで出す。
- 自走の改善ループ（`perf-loop.ps1`・スキル `perf-loop-iteration`・係 `perf-analyze`／`perf-implement`／`perf-measure`／`perf-review`・台帳）は、目標 `draw-load-parity` で同じ合否（⑷a）を目指して作られた。道具は目標の定義（`goals/<名前>.toml`）で切り替わるが、係の文書と目標の文の雛形に `draw-load-parity` の前提が書き込まれている。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Machine
        SSP[SSP running emo2]
        Areka[areka exe]
        Helper[SHIORI helper]
    end
    subgraph Marks
        WintfCost[wintf cost marks]
        SerikoCost[seriko cost mark]
        PoolRoles[task pool roles]
        Existing[existing perf lines]
    end
    subgraph Tools
        Run[invoke perf run]
        Procs[procs sampler]
        Breakdown[idle breakdown]
        Judge[judge perf]
        Compare[perf compare]
        Loop[perf loop]
    end
    subgraph Spec
        Ledger[loop ledger]
        Verification[verification md]
    end
    Areka --> WintfCost
    Areka --> SerikoCost
    Areka --> PoolRoles
    Areka --> Existing
    Run --> Areka
    Run --> Procs
    Procs --> SSP
    Procs --> Helper
    Procs --> Areka
    WintfCost --> Breakdown
    SerikoCost --> Breakdown
    Existing --> Breakdown
    Procs --> Breakdown
    Run --> Judge
    Judge --> Compare
    Loop --> Run
    Loop --> Breakdown
    Loop --> Compare
    Loop --> Ledger
    Ledger --> Verification
    Breakdown --> Verification
```

**Architecture Integration**:
- 選んだ形: **既存の道具と行を延ばす**（ギャップ分析の案 A）。SSP の採取は別の道具にせず、`invoke-perf-run.ps1` の採取の輪の中で areka と同じ瞬間に同じカウンタで採る。SSP はどの emo2 の走りでも areka と同時に動いているので、areka の走りの外で SSP だけを採る場面が無い。
- 境界: 印（Rust）は「行を出す」だけで集計しない。集計と区分の算定は `idle-breakdown.py` の 1 か所に閉じる。採否は `perf-compare.py`、合否は `judge-perf.py` のまま。
- 守る型: 前置ガード（`tracing::enabled!` を 1 回見て、偽なら時刻も取らない）、1 秒窓の集計行（`[tick] kind=window` と同じ考え方）、`cpu.csv` を変えずに別のファイルを足す、目標の定義の 1 ファイルが合否と水準の唯一の所在。
- 新しい部品の理由: `procs.csv` は要件 1.7・2.3・5 の「同じ数え方」と WorkingSet を 1 本の採取で満たすため。`idle-breakdown.py` は要件 3.2 の表（回数・中央値・p95・積）を出す読み手が無いため。`[cost]` 行は、印の無い 3 区分（tick 1 回ごとの分布・クリック透過の評価・SERIKO の刻み）のため。
- steering: 時刻は正確に（印は時刻を読むだけで、刻みの時刻を変えない）、ログ無しの失敗経路を作らない、トークンの負荷を先に抑える（道具の端末の出力は ASCII 数行）。

### Technology Stack

| 層 | 選ぶもの | 役割 | 備考 |
|---|---|---|---|
| 印（Rust） | `tracing` 0.1（既存）・`std::time::Instant` | `[cost]` 行の時刻と所要 | 新しい依存 0 |
| スレッドの名簿 | wintf `thread_registry`・`bevy_tasks` 0.19 `TaskPoolBuilder` | プールのワーカーを役割名で登録 | 既存の依存 |
| 採取（PowerShell 7） | `Get-Counter`（`\Process(*)\% Processor Time`・`Working Set`・`Private Bytes`・`ID Process`、`\GPU Process Memory(*)\Dedicated Usage`・`Shared Usage`） | areka・helper・SSP の CPU と WorkingSet | `cpu.csv` と同じ 15 秒の刻み・同じ瞬間 |
| 集計（Python 3） | 標準ライブラリだけ・`perf_lines.py` を共有 | 内訳の表・WorkingSet の見積もり・件 2 の並べ | 新しいパッケージ 0 |
| ループ | 既存の `perf-loop.ps1`・`perf-ledger.py`・係 4 つ | 直しの選び・実装・交互の測り・採否 | 目標 `idle-cpu-load` を足す |

## File Structure Plan

### Directory Structure

```
tools/perf/
├── invoke-perf-run.procs.ps1      # 新規。相手のプロセスと WorkingSet の採取（procs.csv）・走りの前の確かめ・条件の欄を集める（invoke-perf-run.ps1 が dot-source）
├── idle-breakdown.py              # 新規。内訳の表・WorkingSet の内訳・件 2 の並べ・前後の内訳の差
├── idle_breakdown_selftest.py     # 新規。idle-breakdown.py の自己較正（兄弟の fixture を読む）
├── fixtures-breakdown/            # 新規。[cost] 行・既存の行・procs.csv の見本の走り（数を手で検算できる大きさ）
└── goals/
    ├── idle-cpu-load.toml         # 新規。本 spec の目標の定義
    └── idle-cpu-load.goal.md      # 新規。/goal に貼る文（goal-text の出力と字で一致）

crates/wintf/src/ecs/world/
├── cost_diag.rs                   # 新規。[cost] 行の 1 秒窓の集計と行の組み立て（target wintf::cost）
└── cost_diag_tests.rs             # 新規。行の形・窓の閉じ方・守りが偽のとき何もしないこと

crates/wintf/src/ecs/world/
├── tick_waker.rs                  # 新規。TickWaker・WakingSender・waking_channel と試しの口 tick_waker::testing（機能 test-support）
└── tick_waker_tests.rs            # 新規。起こしの旗と期限・届いた送りの旗

crates/wintf/tests/
└── compute_pool.rs                # 新規。World を組むと ComputeTaskPool のワーカーが名簿に載る（プールはプロセスに 1 つなので専用のテストバイナリ）

crates/areka-runtime/src/frame/
├── phase_cost.rs                  # 新規。[frame_cost] 行（target areka_runtime::frame_cost・席ごとの相の壁時計を 1 秒の窓でまとめる・既定 OFF）
└── phase_cost_tests.rs            # 新規。行の形・窓の閉じ方

crates/areka-actor/src/
├── delivery.rs                    # 新規。配送の呼ばれ口（install_delivery_hook・delivered）
└── delivery_tests.rs              # 新規。フックの導入と呼び出し

crates/areka-seriko/src/
├── cost_diag.rs                   # 新規。同じ形の [cost] 行（target areka_seriko::cost・cat=seriko_tick）
└── cost_diag_tests.rs             # 新規。wintf 側と同じ見本の行で形を固定

.kiro/specs/idle-cpu-load/
├── verification.md                # 実装の段で作る。測りの条件・数・内訳・ループの各周・件 2・引き取った範囲
├── loop-ledger.md                 # ループの init が作る台帳
└── results/                       # ループが判定の出力を写す先
```

### Modified Files

- `tools/perf/invoke-perf-run.ps1` — `-Companions`（相手のプロセス名の列）を受け、採取の輪で `invoke-perf-run.procs.ps1` を呼ぶ。`run-meta.txt` に条件の欄を足す（既存の欄は変えない）。走りの前の確かめが通らなければ走りを始めない。
- `tools/perf/invoke-perf-run.facts.ps1` — 走りの前にカーソルを定位置（物理 px (8,8)）へ置き、`run-meta.txt` の `cursor_park` に書く（`Move-CursorToPark`）。
- `tools/perf/invoke-perf-run.selftest.ps1` — 相手のプロセスの引数の確かめ・静かさの確かめの答えの扱いほか、足した道の自己較正。
- `tools/perf/perf-loop.measure.ps1`・`perf-loop.common.ps1` — 目標の定義の新しい鍵（下の「目標の定義」）を読む: 出力の根、相手のプロセス、順位付けと交互の走りの `RUST_LOG` の足し、判定の走りの本数と判定式の選び。`rank` と `compare` の後に `idle-breakdown.py` を呼ぶ。
- `tools/perf/perf_ledger_goal.py` — `GOAL_SCHEMA` に任意の鍵を足す。`GOAL_TEXT_TEMPLATE` の合否の文を目標の定義（判定の走りの本数・判定式・水準）から組む。
- `tools/perf/perf-loop.selftest*.ps1`・`perf_ledger_selftest.py` — 新しい鍵の有無の両方で今までの結果が変わらないことを足す。
- `tools/perf/README.md` — `[cost]` 行・`procs.csv`・`idle-breakdown.py`・目標 `idle-cpu-load`・面 1002 の対の走りの手順の節を足す。§16（SSP 参考値）に `-Companions` での採り方を足す。
- `.claude/agents/perf-analyze.md` — 台帳と設計の在り処を目標の定義の `spec_dir` から引く。候補の一覧を目標ごとに読む（`idle-cpu-load` は本設計の「直しの候補」）。`breakdown.txt` を読む。
- `.claude/agents/perf-measure.md` — `breakdown.txt` と `breakdown-compare.txt` の要点を返す。
- `.claude/agents/perf-review.md`・`perf-implement.md` — 目標の名前の書き込みを外す（制約の中身は変えない）。
- `.claude/skills/perf-loop-iteration/SKILL.md` — 出力の根を目標の定義から引く（`%LOCALAPPDATA%` の書き込みを外す）。終了コード 6（相手のプロセスの確かめ）の行を表に足し、TOOLFIX へ入れない。
- `tools/perf/perf-loop.common.ps1` — `$EXIT_COMPANION = 6` を足す。
- `tools/perf/perf-compare.py`・`perf_compare_selftest.py` — 目標の定義の `[secondary_metrics] noise_floor` を読み、床の規則で悪化を判定する。床が無いときの結果は今と同じ（自己較正で確かめる）。
- `crates/wintf/src/runtime/tick_bridge.rs` — `tick_one_frame_with` の所要を `cat=tick` へ渡す（守りが偽なら何もしない）。
- `crates/wintf/src/ecs/clickthrough/controller.rs` — `run_click_through` の `evaluate_targets` の所要を `cat=clickthrough` へ渡す。
- `crates/wintf/src/ecs/world/thread_registry.rs` — 役割名 `compute_pool`・`decode_pool` を固定語彙に足す。
- `crates/wintf/src/ecs/world/mod.rs` — World を組む所で `ComputeTaskPool` を `TaskPoolBuilder`（スレッド数は今の既定と同じ）と `on_thread_spawn` で初期化し、ワーカーを `compute_pool` で登録する。
- `crates/wintf/src/ecs/widget/bitmap_source/task_pool.rs` — `WintfTaskPool::new` のワーカーを `decode_pool` で登録する（スレッド数は変えない）。
- `crates/areka-seriko/src/actor.rs` — `dispatch_message` の `SerikoMsg::Tick` の腕の `on_tick` の所要を `cat=seriko_tick` へ渡す。
- `vendors/sample_ghost/emo2.nar` — 差し替え済み（pasta v0.6.6・上流の `.sha256` と一致をタスク 1 で確かめた）。測りの前の確かめで版を記録する。
- 直しのファイル — 内訳の後に、ループの周ごとに決まる（「直しの候補」の表が見込みを並べる）。

## System Flows

### spec の段の流れ

```mermaid
flowchart TB
    S0[C33 landed and main merged] --> S1[recheck assumptions]
    S1 --> S2[tools and marks]
    S2 --> S3[baseline runs]
    S3 --> S4[breakdown and workingset]
    S4 --> S5[issue 2 split]
    S5 --> S6[improvement loop]
    S6 --> S7{final 4a two runs}
    S7 -->|fail| S6
    S7 -->|pass| S8[surface 1002 after]
    S8 --> S9[verification md complete]
```

- S3 の直す前の走り: emo2 は印を出さない走り 2 本（⑷a・⑴〜⑶ の基準）と印を出す走り 2 本（内訳・印の費用）。面 1002 は areka と SSP を同時に 1 本ずつの対で 2 対。どれも SSP を動かし続けたまま。
- S5 は S3 の走りの記録を読むだけで、走りを足さない。原因の切り分けに要るときだけ SSP を止めた走りを足す（要件 10.5）。
- S6 は開発者の承認を待たない。S7 の不合格は S6 の順位付けへ戻る（既存のループの FINAL→RANK の戻り）。

### ループの 1 周と本 spec の要件の対応

```mermaid
sequenceDiagram
    participant Skill as loop skill
    participant Measure as perf measure
    participant Analyze as perf analyze
    participant Impl as perf implement
    participant Review as perf review
    participant Ledger as ledger
    Skill->>Measure: rank run with marks
    Measure-->>Skill: rank txt and breakdown txt
    Skill->>Analyze: select one fix
    Analyze-->>Skill: hypothesis and plan
    Skill->>Impl: implement one fix
    Impl-->>Skill: files and tests
    Skill->>Review: check constraints
    Review-->>Skill: approved or rejected
    Skill->>Measure: A B A B with marks
    Measure-->>Skill: verdict and breakdown compare
    Skill->>Ledger: record iteration
```

| 相 | 本 spec の要件 | 変わる所 |
|---|---|---|
| PREFLIGHT | 1.2・1.4・1.5 | 相手のプロセス（SSP）が居て emo2 を出していることと検体の版の確かめを足す |
| BASELINE | 2.1・2.5・3.5 | 水準を `short`・本数を 2 本に（目標の定義の鍵で） |
| RANK | 3.1〜3.4・6.5 | 順位付けの走りに `[cost]` 等の target を足し、`breakdown.txt` を出す |
| SELECT | 6.1 | `perf-analyze` が `breakdown.txt` と本設計の「直しの候補」を読む |
| IMPLEMENT・TEST | 7.1〜7.6・8.1・8.2 | 既存のまま（13 本の順序・Z 指令のテスト・既存の行の語彙・前置ガード・追随チェック） |
| REMEASURE・DECIDE | 6.3・6.4 | 交互の走りでも印を出し、`breakdown-compare.txt` で区分の差を出す |
| RECORD | 6.2・8.3・11.1 | 周の記録に区分の差と引き取った spec の名前を書く |
| FINAL | 9.1〜9.4・9.6 | 水準 `short`・release を 2 本・合否は ⑷a だけ・⑴〜⑶ は直す前の走りと比べる |

## Requirements Traceability

| 要件 | 要約 | 部品 | 契約 | 流れ |
|---|---|---|---|---|
| 1.1 | `tools/perf/` の手順で測る・単発で決めない | 判定の手順・ループの目標 | 目標の定義 | 段の流れ |
| 1.2 | 静かな机で 1 本ずつ | invoke-perf-run（`-AutoQuiet`）・ループ | `[quiet]` | PREFLIGHT |
| 1.3 | 根と記録は `target\` の下 | ループの目標（出力の根）・invoke-perf-run（`-OutDir`） | `[goal] out_root` | 全部 |
| 1.4 | 最新の検体・両方で同じ版 | 走りの前の確かめ | run-meta の検体の欄 | PREFLIGHT |
| 1.5 | 確かめが通らなければ始めない | 走りの前の確かめ | 終了コード 2・理由の語 | PREFLIGHT |
| 1.6 | 条件の記録 | invoke-perf-run.procs | run-meta の足した欄 | 全部 |
| 1.7 | 同じ数え方 | procs 採取・idle-breakdown | `procs.csv`・定常の窓の共有 | 全部 |
| 1.8 | SSP の emo2 を動かし続け、並べる | 走りの前の確かめ・procs 採取 | `[companions]` | 全部 |
| 2.1 | emo2 の直す前（CPU・WorkingSet） | ループ BASELINE・procs 採取 | `verdict_runs` | S3 |
| 2.2 | 面 1002 の直す前 | 面 1002 の手順 | 面の確かめ | S3 |
| 2.3 | SSP の emo2 と面 1002 | procs 採取・面の確かめ | `procs.csv` | S3 |
| 2.4 | brief の数と並べる | verification.md の表 | 記録の構成 | S3 |
| 2.5 | ⑴〜⑶ の記録 | judge-perf（verdict） | 既存 | S3 |
| 3.1 | 10 区分 | 区分の算定・`[cost]` 行・プールの役割名 | 区分の表 | S4 |
| 3.2 | 回数・中央値・p95・積 | idle-breakdown | `breakdown.txt` | S4 |
| 3.3 | 区分の和と CPU・そのほか（0 も明記） | idle-breakdown | `breakdown.txt` | S4 |
| 3.4 | そのほかが大きいとき | 段③の関数別・区分の足し | 判定の手順 | S4 |
| 3.5 | 印の費用 | 判定の手順（印を出す走りと出さない走り） | `breakdown.txt` の印の費用の行 | S3 |
| 4.1 | 新しい印の行 | wintf／seriko の cost_diag・プールの役割名 | `[cost]` 行 | — |
| 4.2 | 既存の行を変えない | 全部の印 | 行の形の固定テスト | — |
| 4.3 | 詳しい水準のときだけ | 前置ガード | `tracing::enabled!` | — |
| 4.4 | 同じ時刻の基準 | `tracing` の fmt の層 | 行頭の時刻 | — |
| 4.5 | fixture の判定の結果を変えない | 道具の自己較正 | selftest | — |
| 4.6 | 文書に書く | README の節 | — | — |
| 5.1 | WorkingSet の 3 区分 | idle-breakdown（WorkingSet） | WorkingSet の表 | S4 |
| 5.2 | 見積もりと実測 | idle-breakdown・procs 採取 | 見積もりの式 | S4 |
| 5.3 | そのほか・SSP との差 | idle-breakdown | WorkingSet の表 | S4 |
| 5.4 | 増え続けていない | idle-breakdown（傾き） | 増えの判定 | S3 |
| 5.5 | 目標を置かない・縮めない | 境界 | — | — |
| 6.1 | 大きい区分から選ぶ・理由 | perf-analyze・台帳 | `skipped_candidates` | SELECT |
| 6.2 | 自律・1 周 1 直し・記録 | ループ | 台帳 | ループ |
| 6.3 | 交互の測り・CPU と区分の差 | perf-compare・idle-breakdown（差） | `compare.json`・`breakdown-compare.txt` | REMEASURE |
| 6.4 | 下がったと言えなければ採らない | perf-compare の採否 | ADOPTED 以外は戻す | DECIDE |
| 6.5 | 採ったら内訳を測り直す | ループ RANK | — | RECORD→RANK |
| 7.1 | コマ送りの時刻と回数を保つ | 直しの制約・追随チェック | — | TEST |
| 7.2 | 時刻を遅らせない・丸めない | 直しの制約 | — | TEST |
| 7.3 | 絵が同じ | 直しの制約・既存の描画のテスト | — | TEST |
| 7.4 | 当たり・クリック透過・窓 | 追随チェック（clickthrough・drag・dpi・balloon_follow） | `[followup]` | TEST |
| 7.5 | イベントと既定の動作を変えない | 直しの制約・perf-review | — | TEST |
| 7.6 | 失敗の記録と直前の表示 | 直しの制約 | — | TEST |
| 8.1 | 直しは本 spec の中 | ループの候補の一覧 | — | SELECT |
| 8.2 | 門を入れるなら背景の結果も | 候補 F1 の制約 | — | IMPLEMENT |
| 8.3 | 引き取った範囲の記録 | 台帳・verification.md | 引き取りの節 | RECORD |
| 9.1 | 直した後の short・SSP と同時 | ループ FINAL | `[companions]` | FINAL |
| 9.2 | ⑷a・2 本以上の全部 | ループ FINAL | `verdict_runs`・`final_criteria` | FINAL |
| 9.3 | SSP と同じ表 | idle-breakdown・verification.md | `procs.csv` | FINAL |
| 9.4 | ⑴〜⑶ が悪くなっていない | ループ FINAL | 直す前との比べ | FINAL |
| 9.5 | 面 1002 の後の数（記録だけ） | 面 1002 の手順 | — | S8 |
| 9.6 | 通らなければループへ | ループ FINAL→RANK | — | S7 |
| 10.1 | 長い間隔と区分の行を並べる | idle-breakdown（件 2） | `gaps.txt`・`[cost] kind=slow` | S5 |
| 10.2 | 区分ごとに分けて書く | idle-breakdown（件 2） | 分けの規則 | S5 |
| 10.3 | areka の側なら直して交互に測る | 件 2 の直しの手順 | 採否の規則 | S5 |
| 10.4 | 外なら根拠を残して閉じる | verification.md | 件 2 の節 | S5 |
| 10.5 | p50・p95・最大・本数を並べる | idle-breakdown（件 2） | `gaps.txt` | S5・FINAL |
| 11.1 | verification.md に残す | verification.md | 記録の構成 | 全部 |
| 11.2 | 出どころの走りと呼び方 | verification.md | 各数の出どころの欄 | 全部 |
| 11.3 | tick の固定費と SERIKO を分けて書く | verification.md | 門の採否の根拠の節 | S4 |
| 11.4 | 未解決の点 | verification.md | 未解決の節 | S9 |

## Components and Interfaces

| 部品 | 層 | 意図 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| procs 採取 | tools/perf（PowerShell） | 相手のプロセスと WorkingSet を areka と同じ瞬間に採る・走りの前の確かめ・条件の欄 | 1.4〜1.8・2.1〜2.3・5.2・5.4 | invoke-perf-run（P0）・Get-Counter（P0） | Batch |
| idle-breakdown | tools/perf（Python） | 内訳の表・WorkingSet の内訳・件 2 の並べ・前後の差 | 3.1〜3.5・5.1〜5.4・6.3・10.1・10.2・10.5 | perf_lines（P0）・judge-perf の系列の定義（P1） | Batch |
| ループの目標 | tools/perf・goals | 目標 `idle-cpu-load` と、それを回すための道具の足し | 1.1〜1.3・2.1・6.1〜6.5・9.1〜9.4・9.6 | perf-loop（P0）・perf_ledger_goal（P0） | Batch・State |
| ループの係とスキルの直し | .claude | 目標の名前の書き込みを外し、内訳と候補の一覧を読ませる | 6.1・6.2・8.1・8.3 | 係 4 つ（P0） | — |
| wintf の cost 印 | wintf（Rust） | `cat=tick`・`cat=clickthrough` の `[cost]` 行 | 3.1・3.2・4.1〜4.4・10.1 | tracing（P0） | Event |
| seriko の cost 印 | areka-seriko（Rust） | `cat=seriko_tick` の `[cost]` 行 | 3.1・3.2・4.1〜4.4・10.1 | tracing（P0） | Event |
| プールの役割名 | wintf（Rust） | bevy のプールのワーカーを名簿に載せる | 3.1・3.3 | bevy_tasks（P0）・thread_registry（P0） | State |
| 門の公開の口 | wintf（Rust） | 背景のスレッドから次の tick を起こす・門の有効をアプリが決める | 8.2 | tick_wake（P0） | Service |
| 判定の手順 | 手順（本設計） | 直す前・印の費用・採否・完了・件 2 の規則 | 1.1・3.5・6.3・6.4・9.2・9.4・10.3 | judge-perf（P0）・perf-compare（P0） | — |
| 面 1002 の手順 | 手順（本設計） | 面 1002 の対の走り | 2.2・2.3・9.5 | MCP（areka・SSP）（P1） | — |
| 直しの候補 | 一覧（本設計） | 内訳から選ぶ直しの仮説 | 6.1・8.1・8.2 | — | — |
| verification.md | spec の記録 | 条件・数・内訳・各周・件 2・引き取り・未解決 | 2.4・8.3・11.1〜11.4 | 台帳（P0） | — |

### 測りの道具

#### procs 採取（`invoke-perf-run.procs.ps1`）

| Field | Detail |
|---|---|
| Intent | `cpu.csv` と同じ採取の輪の同じ瞬間に、areka・helper・相手のプロセスの CPU と WorkingSet を `procs.csv` に書き、走りの前の確かめと条件の欄を `run-meta.txt` に足す |
| Requirements | 1.4, 1.5, 1.6, 1.7, 1.8, 2.1, 2.2, 2.3, 5.2, 5.4 |

**Responsibilities & Constraints**
- `cpu.csv` の書き方・見出し・刻みを変えない。`procs.csv` は同じ輪の同じ `Get-Counter` の呼び出しの結果から書く（同じ瞬間・同じ 15 秒・同じ約 1 秒幅・同じ 1 コア換算）。
- 相手のプロセスは名前の列（`-Companions ssp`）で受け、`ID Process` で pid を引く。同じ名前のプロセスが 2 つ以上あれば確かめの失敗とする。
- 走りの前の確かめ（どれか 1 つでも通らなければ areka を起こさず、理由の語を `run-meta.txt` と端末の 1 行に残して**終了コード 6**〔`$EXIT_COMPANION`・新しい値。「静かでない」の 2 とは分ける〕で終える）:
  - `companion_absent`: 相手のプロセスが居ない。
  - `companion_ambiguous`: 同じ名前の相手のプロセスが 2 つ以上居る（どれを測るか決められない）。
  - `companion_ghost_mismatch`: 求めたゴースト（`-CompanionGhost` のフォルダ名。emo2 の走りは `emo2`・面 1002 の走りは `pasta-in-windows`）が SSP の起動中のゴーストに居ない。SSTP の `GetProperty` で `activeghostlist.count` を読み、`activeghostlist.index(<i>).path`（i は 0 から count−1）の末尾のフォルダ名を `-CompanionGhost` と比べ、同じものが 1 つも無ければ失敗とする（ほかのゴーストが並んでいてもよい）。SSP の名前（`えも？？` など）では比べない。
  - `sample_version_mismatch`: areka が使う検体と SSP のゴーストの `ghost\master` の `pasta.dll` の sha256 が違う。
- 採取の途中で相手のプロセスが消えたら、その行から相手の欄を空にし、走りの終わりに `companion_lost_at` を記録する（走りは止めない。採否の主指標は areka の数だけなので）。

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger: `invoke-perf-run.ps1 -Companions <名前,…> [-CompanionGhost <フォルダ名>] [-CompanionSurface <番号>]`。ループからは目標の定義の `[companions]` が渡す。
- Input / validation: 名前は `[A-Za-z0-9_-]+` だけ。`-CompanionGhost` は SSP の `ghost\` の下のゴーストのフォルダ名（`emo2`・`pasta-in-windows`）で、SSP の名前（`えも？？`・`窓際のぱすたさん`）は受けない。`-CompanionSurface` は 0 以上の整数。
- Output / destination: `<OutDir>\procs.csv`（下の「データの形」）と `run-meta.txt` の足した欄。
- Idempotency & recovery: 出力先は空であること（今の `-OutDir` の決まりのまま）。

**Implementation Notes**
- SSP のゴーストと面と場所は、SSTP の `EXECUTE`（`GetProperty`）を 127.0.0.1:9801 へ送って読む（PowerShell の道具は MCP を呼べない。先例は完了 `animated-surface-log-flood` の 5.3 の測り）。読む名前は `activeghostlist.count` と、SSP 側の `ghost\master\pasta.dll` の場所を引くためのゴーストのフォルダのプロパティ（汎用プロパティ名 `path`＝`activeghostlist.index(<i>).path`）と、走りの前の確かめで `-CompanionGhost` のフォルダが見つかった位置 i のゴーストの `activeghostlist.index(<i>).name`・`activeghostlist.index(<i>).scope(0).surface.num`（末尾「着手のときに引いた名前と値」）。`currentghost` は前に居るゴーストで、ほかのゴーストが並ぶと相手のゴーストと違うため、`-CompanionGhost` を渡した走りでは読まない（渡さない走りだけ `currentghost.name`・`currentghost.scope(0).surface.num`）。位置 i で読む前に毎回 `activeghostlist.index(<i>).path` が同じフォルダかを確かめ、違えば値を書かない（`[conditions]` は `(unavailable: …)`・`procs.csv` の `surface` は空）。走りの最初と最後と、`-CompanionSurface` を渡したときは毎回の採取の後に読む。MCP は手で回す面 1002 の面合わせ（`sakurascript`）にだけ使う。
- `\GPU Process Memory(pid_<pid>_*)\…` は実体ごとに分かれるので、pid の頭で当たる実体を足し合わせる。
- 画面の更新周期は `Win32_VideoController.CurrentRefreshRate`（全部の出力）、拡大率は `HKCU:\Control Panel\Desktop\WindowMetrics\AppliedDPI` を 96 で割った値で採る。
- 端末へ出す文は ASCII だけ。

#### idle-breakdown（`idle-breakdown.py`）

| Field | Detail |
|---|---|
| Intent | 1 本の走りの記録から内訳の表と WorkingSet の内訳と件 2 の並べを出し、2 組の走りから区分の差を出す |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 5.1, 5.2, 5.3, 5.4, 6.3, 10.1, 10.2, 10.5 |

**Responsibilities & Constraints**
- 読むのは `run.log`・`cpu.csv`・`procs.csv`・`run-meta.txt` だけ。ログの行の読み方は `perf_lines.py` を使い、新しい読み方は `[cost]` 行の 1 つだけを足す。
- 定常の窓は `judge-perf.py` と同じ（最初の perf の行＋60 秒から終わりまで）。SSP の数も同じ窓の同じ時刻の行だけで出す（要件 1.7）。
- ⑴ の系列（コマの適用の間隔）は `judge-perf.py` の系列の定義を `importlib` で読み、写しを持たない。
- 判定はしない（合否は `judge-perf.py`、採否は `perf-compare.py`）。件 2 の分けだけは本設計の規則で出す。
- 終了コード: 0 完了、3 引数の誤り、4 必須の記録が無い（`run.log`・`cpu.csv`）。区分の行が無いだけなら 0 で、その区分を「—（行が無い）」と書く。

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger:
  - `python tools/perf/idle-breakdown.py run <走りのフォルダ> [--marks-off <印を出さない走りのフォルダ>…]` → `<走り>\breakdown.txt`
  - `python tools/perf/idle-breakdown.py gaps <走りのフォルダ>` → `<走り>\gaps.txt`
  - `python tools/perf/idle-breakdown.py compare --a <A1> <A2> --b <B1> <B2> --out <フォルダ>` → `breakdown-compare.txt`
  - `python tools/perf/idle-breakdown.py --selftest`
- Output: 下の「データの形」。端末には `IDLE-BREAKDOWN <sub> code=<n> out=<path>` の 1 行だけ。
- Idempotency: 同じ入力から同じ出力（時刻や乱数を出力に入れない）。

### 時間の印

#### wintf の cost 印（`crates/wintf/src/ecs/world/cost_diag.rs`）

| Field | Detail |
|---|---|
| Intent | tick 1 回ごとの所要とクリック透過の評価 1 回ごとの所要を 1 秒窓に集め、`[cost]` 行で出す |
| Requirements | 3.1, 3.2, 4.1, 4.2, 4.3, 4.4, 10.1 |

**Responsibilities & Constraints**
- target は `wintf::cost`。水準は debug。既存の行の target・文言と重ならない（行頭は `[cost]`）。
- 呼ぶ側は 1 回ごとに `tracing::enabled!(target: "wintf::cost", DEBUG)` を 1 度見て、偽なら `Instant::now()` も呼ばず窓にも触らない（既定の INFO の費用は、ガードの 1 回の判定だけ）。
- 窓の状態は呼ぶ側が持つ（tick は tick の駆動の閉包、クリック透過は `run_click_through` の局所）。グローバルな状態・ロックを持たない。
- 窓は壁時計で 1 秒。窓を閉じるのは次の記録の時（記録が来なければ行も出ない＝待機中に新しい起床を作らない）。
- 1 回の所要がしきい値（16,000µs）以上なら、窓とは別にその場で `kind=slow` の 1 行を出す（件 2 の並べのため）。
- 所要は呼ぶ前後の `Instant` の差（壁時計）。あわせて呼ぶ前後で `QueryThreadCycleTime`（今のスレッドのサイクル）を読み、その差を窓の中で足して `cyc` に、窓の始めと終わりのサイクルの差を `thread_cyc` に出す（守りが真のときだけ）。区分の CPU は「`perf(thread)` のそのスレッドの CPU × `cyc ÷ thread_cyc`」で出す。`GetThreadTimes` は 15.6ms 刻みで 1 回の所要に使えず、既存の `[tick]` の `ui_cpu_us` は窓のあいだの UI スレッドの CPU の全部（tick の外を含む）なので、tick の中の CPU には使わず検算にだけ使う。

**Contracts**: Event [x]

##### Event Contract
- Published events（行）:
  - `[cost] kind=window cat=<区分の語> t_ms=<窓の実長> n=<回数> sum_us=<合計> p50_us=<中央値> p95_us=<p95> max_us=<最大> cyc=<呼んだ回の中のサイクルの和> thread_cyc=<窓のあいだのスレッドの全サイクル>`
  - `[cost] kind=slow cat=<区分の語> dur_us=<所要>`
- 区分の語: wintf は `tick`（`tick_one_frame_with` の全体＝門の判定・13 本・窓の位置の流し出し）と `clickthrough`（`evaluate_targets` 1 回）。
- 順序: 1 本のスレッドの上で時刻順。行頭の時刻は `tracing` の fmt の層の既定（既存の perf の行と同じ基準）。
- 欄の名前と順は `cost_diag.rs` の 1 つの組み立ての関数が権威で、兄弟のテストが字で固定する。

**Implementation Notes**
- 中央値と p95 は窓の中の所要の列から出す。列の入れ物は守りが真のときだけ作り、窓ごとに使い回す。
- 既存の `[tick] kind=window`・`tick_diag.rs` には触らない。

#### seriko の cost 印（`crates/areka-seriko/src/cost_diag.rs`）

| Field | Detail |
|---|---|
| Intent | SERIKO の刻み 1 回（`SerikoMsg::Tick` の腕の `on_tick` と表示の指令の発行）の所要を、wintf と同じ形の `[cost]` 行で出す |
| Requirements | 3.1, 3.2, 4.1, 4.2, 4.3, 4.4, 10.1 |

- target は `areka_seriko::cost`、区分の語は `seriko_tick`。行の形・守り・窓・しきい値は wintf の cost 印と同じ。
- areka-seriko は wintf に依存しないので、集計と組み立ては同じ形の小さな写しを置く。両方の兄弟のテストが同じ見本の行を字で比べ、形がずれたら両方が赤になる（下の前提 A6）。
- 窓の状態はアクターのスレッドの局所に持つ。刻みの時刻・順序・回数には触らない（時刻を読むだけ）。

#### プールの役割名（`thread_registry.rs`・`world/mod.rs`・`task_pool.rs`）

| Field | Detail |
|---|---|
| Intent | bevy の `ComputeTaskPool` と `WintfTaskPool` のワーカーを名簿に載せ、`perf(thread)` で区分「bevy のタスクプールのワーカー」を読めるようにする |
| Requirements | 3.1, 3.3 |

**Contracts**: State [x]

##### State Management
- 役割名 `compute_pool`（`ComputeTaskPool`）と `decode_pool`（`WintfTaskPool`）を固定語彙に足す。`perf(thread)` の行の欄・順・文言は変わらず、役割名の値が増えるだけ。
- `ComputeTaskPool` は World を組む所で、最初の `get_or_init` より前に `TaskPoolBuilder`（スレッド数は今の `TaskPool::default` と同じ＝論理 CPU 数〔bevy_tasks 0.19.1 の `available_parallelism()`・この机では 22〕）と `on_thread_spawn` で初期化する。プールの形（スレッド数・名前以外の設定）は変えない。
- 登録はスレッド 1 本につき 1 度。tick の経路には入らない。登録の失敗は `warn!` を出して続ける（既存の登録と同じ扱い）。
- 既に初期化済みなら（テストで World を 2 度組むとき）何もしない。

### 刻みを省く門の公開の口（wintf）

#### `TickWaker`・`WakingSender`・`waking_channel`（`crates/wintf/src/ecs/world/tick_waker.rs`）と `EcsWorld::set_tick_gate`

| Field | Detail |
|---|---|
| Intent | wintf を areka 以外のアプリも使える汎用の部品のまま、門を有効にしたアプリが背景のスレッドの結果で次の tick を起こせるようにする |
| Requirements | 8.2 |

**Contracts**: Service [x]

##### Service Interface
```rust
// wintf::ecs::world
#[derive(Clone, Copy, Debug, Default)]
pub struct TickWaker { /* 中身は持たない */ }
impl TickWaker {
    pub const fn new() -> Self;
    pub fn wake(&self);                    // 次の画面更新で tick を回させる
    pub fn wake_after(&self, after: Duration); // after 経った後の最初の画面更新で回させる
    pub fn wake_at(&self, at: TimePoint);      // 時刻 at の後の最初の画面更新で回させる
}
pub struct WakingSender<T> { /* mpsc::Sender<T> の包み */ }
impl<T> WakingSender<T> {
    pub fn new(inner: mpsc::Sender<T>) -> Self;
    pub fn send(&self, value: T) -> Result<(), mpsc::SendError<T>>; // 送ってから起こす
}
impl<T> Clone for WakingSender<T>;
pub fn waking_channel<T>() -> (WakingSender<T>, mpsc::Receiver<T>);
impl EcsWorld {
    pub fn set_tick_gate(&mut self, enabled: bool); // 既定は無効
    pub fn tick_gate_enabled(&self) -> bool;
}

// 機能 `test-support` でだけ組む（アプリのテストが公開の口で起こしたかを確かめる）
pub mod tick_waker::testing {
    pub fn lock() -> MutexGuard<'static, ()>; // 起こした跡を読むテストどうしの錠
    pub fn clear();                           // 旗と期限をすべて倒す
    pub fn woken() -> bool;                   // 公開の口で起こされていたか
    pub fn due_by(at: TimePoint) -> bool;     // 時刻 at で期限が来ているか
}
```
- 事前条件: なし。どのスレッドからでも、門が無効でも呼んでよい（無効なら回す回は変わらない）。
- 事後条件: `wake` の後の最初の画面更新で tick が回る。`send` は値が受け手の列に入った後に起こすので、回った tick の汲みで値が見える。受け手が居ないと起こさずに値を返す。
- 不変: アプリは起床の旗（`tick_wake`）に直に触らない。`tick_wake` は `pub(crate)` で、wintf の外からは見えない。公開の口が立てる旗は `APP`（ビット 5・ログの起床の理由の名前に出る）の 1 本で、旗は全部で 10 本。
- 旗の名前 `APP`: 以前は areka の表示の受け渡し（`PresentBridge`）が `PRESENT` を立てていた。公開の口を通すと、tick の中の areka の系の起こしと背景のスレッドの起こしを wintf は区別できない（区別する理由も無い）ので、別の旗（`BACKGROUND`）を足さずに `PRESENT` を `APP`（アプリが公開の口で起こした）へ改名して 1 本にまとめた。
- 試しの口 `testing` は機能 `test-support`（`#[cfg(any(test, feature = "test-support"))]`）の中だけに組む。本番の利用者には旗の掃除と錠を見せない。areka の各クレートは開発時の依存でだけこの機能を点ける。
- `WintfTaskPool` の送り口（`CommandSender`）はこの `WakingSender` で、画像の復号などのプールの結果は送るだけで tick を起こす。

##### 決め（門の周・開発者の裁定）
- 門の正しさは wintf の持ち物: 門を有効にしても wintf の部品はすべて正しく動く。文字送り（`update_typewriters`）は次の文字の時刻を期限に預け、控えの無いトーク・入れた直後・再開・飛ばしでは次の画面更新を予約する。描画面への写しの失敗・モニタ 0 台の読み直し・tick の中で届いたメッセージも旗を立てる。
- 起こし方は公開の口: アプリは背景のスレッドの結果を `TickWaker`・`WakingSender` で知らせる。tick の中の areka の系（文字の層の期限・待ちの間の次のフレームの予約など）も同じ口を使う（案 (i)）。wintf の外に `tick_wake` を使う所が無くなったので `pub(crate)` にした。
- areka の結び方は 3 つ:
  - 台本の指令の受け口（切り替え・reload・readme・ユーザーの中断・移動など）は、送れた後に `TickWaker::new().wake()` を呼ぶ。
  - areka が作る線（インストール・更新・根の選択・写し・席の片付け）は、作る所で `waking_channel()` にする。資産の組み立てのスレッドは送った後の手で起こす。
  - wintf に依存しないエンジンの線（kanade の知らせ・保存の失敗・MCP の要求・返信端 `ReplySender`）は、届けた後に `areka_actor::delivered()` を呼ぶ。`ReplySender` は `Drop` で呼ぶので、送った返事も送らずに落ちた返信端（受け手には「切断」という答え）も起こす。呼ばれ口は `areka_actor::install_delivery_hook`（プロセスに 1 度・最初の導入が勝つ）で、areka が起動の早い段階で `TickWaker::wake` を結ぶ。
- 送る側の無い待ち（MCP の後回しの答えのうち GPU の読み戻し・席の結線を待つもの）は、待ちが残る間 `poll_later` が毎フレーム次のフレームを起こす。待ちは MCP の側の上限で捨てられるので有界である。
- 見送りの次のフレームの予約は有界にする: 連鎖の確定と並べ直しの見送りは、止まりの診断を報告する（`CHAIN_FINALIZE_STALL_FRAMES`＝600 巡）までだけ起こす。報告の後は心拍で試し直す。
- 文字送りの `REARM` は配置の控え（`TypewriterLayoutCache`）を作ったときに 1 度だけ立てる。控えの無い再生中のトークに毎フレーム立てると、控えを作れないトークが門を開けっ放しにする。
- 有効にする口は公開の API: wintf の既定は無効（使うアプリが選ぶ）。areka は組み立て時に `set_tick_gate(true)` を呼び、`AREKA_TICK_GATE` は上書き（安全弁）としてだけ残す。
- 順: areka で門を有効にするのは最後。穴をすべてテストつきで直した後に入れる。

### 改善ループ

#### ループの目標（`goals/idle-cpu-load.toml` と道具の足し）

| Field | Detail |
|---|---|
| Intent | 既存の自走ループを、本 spec の合否・水準・相手のプロセス・内訳で回せるようにする |
| Requirements | 1.1, 1.2, 1.3, 2.1, 6.1, 6.2, 6.3, 6.4, 6.5, 9.1, 9.2, 9.3, 9.4, 9.6 |

**Responsibilities & Constraints**
- 目標の定義の既存の鍵は `draw-load-parity` と同じ意味で使う。足す鍵はどれも任意で、無ければ今の振る舞い（`draw-load-parity` の結果は変わらない）。

| 節・鍵 | 値（idle-cpu-load） | 無いときの振る舞い | 読む所 |
|---|---|---|---|
| `[goal] name` | `idle-cpu-load` | —（必須） | 既存 |
| `[goal] spec_dir` | `.kiro/specs/idle-cpu-load` | —（必須） | 既存 |
| `[goal] out_root`（足す） | `target/perf-loop`（リポジトリ根＝ワークツリーからの相対） | `%LOCALAPPDATA%\areka-diag\perf-loop` | perf-loop.common |
| `[target] idle_cpu_release_max_pct` | `3.0` | — | 既存 |
| `[target] builds_final` | `["release"]` | — | 既存 |
| `[target] final_criteria`（足す） | `["4a"]` | 判定式の全部 | perf-loop.measure・perf_ledger_goal |
| `[levels] short_profile`・`long_profile` | どちらも `short` | — | 既存 |
| `[levels] verdict_runs`（足す） | `2`（BASELINE と FINAL の release の本数） | `1` | perf-loop.measure |
| `[levels] rank_rust_log_extra`（足す） | `wintf::tick=debug,areka::perf=debug,wintf::damage=debug,wintf::cost=debug,areka_seriko::cost=debug,areka_runtime::frame_cost=debug` | 今の定数 | perf-loop.measure |
| `[levels] ab_rust_log_extra`（足す） | 上と同じ | 空（印を出さない） | perf-loop.measure |
| `[primary_metric]`・`[secondary_metrics]`・`[stop]`・`[followup]` | `draw-load-parity` と同じ値 | — | 既存 |
| `[secondary_metrics] noise_floor`（足す） | `{ frame_interval_p95_ms = 10.0 }` | 床を持たない（今の 1.05 倍の規則だけ） | perf-compare・perf-loop.measure |
| `[quiet]` | `draw-load-parity` と同じ値（`heavy_process_presence` に SSP を入れない） | — | 既存 |
| `[companions] names`（足す） | `["ssp"]` | 相手を採らない | invoke-perf-run |
| `[companions] ghost`（足す） | `emo2`（SSP の `ghost\` の下のフォルダ名。`-CompanionGhost` へ渡す） | 確かめない | invoke-perf-run・perf-loop-iteration |
| `[levels] recheck_profile`（足す） | `long` | 測り直さない | perf-loop.measure・perf-loop-iteration |
| `[levels] recheck_noise_pct`（足す） | `1.0` | 測り直さない | perf-loop-iteration |

- FINAL は release を `verdict_runs` 本回し、`final_criteria` の判定式（⑷a）が全部の走りで通れば合格。⑴〜⑶ は BASELINE の走りの平均と `perf-compare.py` の副指標の規則（`_ms`・`_pct` は 1.05 倍まで、数は増えないこと）で比べ、悪化があれば不合格として RANK へ戻る。
- `noise_floor` を持つ副指標は、B の平均が A の平均を `max(1.05 倍の幅, |A1−A2|, 床)` より大きく超えたときだけ悪化とする（SSP と同時の走りの ⑴ の p95 はぶれが大きく、CPU を下げた直しを ⑴ のぶれで落とさないため）。FINAL では BASELINE の 2 本のぶれ `|B1−B2|` を `|A1−A2|` の代わりに使う。床の無い副指標と `draw-load-parity` の振る舞いは今のまま。
- `rank` の後と `compare` の後に `idle-breakdown.py` を呼ぶ。`idle-breakdown.py` の失敗は警告の 1 行を残して続ける（主指標の採否を止めない）。
- `GOAL_TEXT_TEMPLATE` の合否の文は `final_criteria`・`verdict_runs`・水準から組む。`draw-load-parity` の文は今と字で同じになる（自己較正で確かめる）。

**Contracts**: Batch [x] / State [x]

##### State Management
- 台帳は `.kiro/specs/idle-cpu-load/loop-ledger.md`。状態の鍵・相・周の 16 の鍵・判定の語は今のまま。周の記録の `reason` に、区分の差（`breakdown-compare.txt` の要点）と、ほかの spec の持ち物を直したときはその spec の名前を書く（要件 8.3）。

#### ループの係とスキルの直し

- `perf-analyze`: 台帳と設計の在り処を目標の定義の `spec_dir` から引く。候補の一覧は `spec_dir` の `design.md` の「直しの候補」の表を読む（`draw-load-parity` は今の C16〜C20 のまま）。順位表に加えて `breakdown.txt` を読み、大きい区分から選び、選ばなかった区分と理由を `skipped_candidates` に返す。自分を除く spec の名前を `spec_dir` の末尾のフォルダ名から作る。
- `perf-measure`: `breakdown.txt`・`breakdown-compare.txt` の要点（区分ごとの CPU と差）を数行で返す。
- `perf-implement`・`perf-review`: 制約（Cargo.toml を変えない・13 本の順序・Z 指令のテスト・既存の行の語彙・前置ガード・1,000 行・兄弟の置き場）はそのまま本 spec の要件 4.2・4.3・7 に合う。目標の名前の書き込みだけを外す。
- `perf-loop-iteration`: 出力の根を目標の定義から引く。開発者に質問しない決まりは今のまま（要件 6.2）。足す扱いは次の 3 つ。
  - **終了コード 6（相手のプロセス）**: ループが自分で直してから 1 度だけ同じ走りを回し直す。`companion_absent` なら、直前の走りの `run-meta.txt` の `companion_ssp_path`（走っている SSP の `Get-Process` の `Path` から記録）の SSP を起こし、SSTP が答えるまで待つ（上限 60 秒）。`companion_ghost_mismatch` なら、SSP の `ghostlist` で `path` の末尾のフォルダ名が `[companions] ghost` と同じゴーストの名前を引いて `\![call,ghost,<その名前>]`（emo2 なら `\![call,ghost,えも？？]`）を SSP の MCP の `sakurascript` で送る。SSP とほかのゴーストを閉じることはしない。回し直しでもまた 6 なら `STOPPED reason=companion_missing`。
  - **差が見えないときの測り直し**: 交互の比較が `NO_DIFF` で、その `noise` が `[levels] recheck_noise_pct` 以上なら、同じ候補を `measure-ab -Iter <n> -Recheck`（水準は `recheck_profile`・出力は `iter-<n>\ab-recheck\`）で 1 度だけ測り直し、その結果で採否を決める。測り直しは 1 周に 1 度で、周の数は増やさない。
  - **止まりの規則に当たったとき**（`plateau`・`iteration_cap`）: spec の完了にしない。`STOPPED` の報告に、最後の `breakdown.txt` の区分の表・⑷a までの残りの差・試した候補と結果を数で並べる。これは承認を仰ぐ問いではなく、進めなくなったことの報告。段③（昇格が要る）が要るときは、開発者の手が要る旨を添える。

### 判定の手順

| 場面 | 走り | 判定 |
|---|---|---|
| 直す前（emo2） | release・`short`・SSP（emo2）と同時・印を出さない 2 本＋印を出す 2 本 | 記録だけ。⑷a・⑴〜⑶ は印を出さない 2 本の `judge-perf.py --mode verdict`、内訳は印を出す 2 本の `breakdown.txt` |
| 印の費用（3.5） | 上の 4 本 | 印を出す 2 本の平均 − 出さない 2 本の平均を「印の費用」として書く。上限は置かない |
| 1 つの直しの採否（6.3・6.4） | A→B→A→B（release・`short`・SSP と同時・印を出す） | `perf-compare.py` の ADOPTED だけを採る（`noise = max(|A1−A2|, 0.30)`・`delta ≤ −noise`・副指標の悪化なし。⑴ の p95 は `noise_floor` の規則）。NO_DIFF・WORSE・MEASURE_FAILED は戻す。ただし NO_DIFF で `noise` が 1.0 ポイント以上なら、`long`（25 分）の A→B→A→B で 1 度だけ測り直し、その結果で決める。区分の差は `breakdown-compare.txt` に書く |
| 完了（9.1〜9.4） | release・`short`・SSP（emo2）と同時・印を出さない 2 本 | 2 本とも ⑷a が通り、⑴〜⑶ が直す前の 2 本より悪くない（⑴ の p95 は `noise_floor` の規則で、直す前の 2 本のぶれを幅にする） |
| 件 2 の直し（10.3） | A→B→A→B（SSP と同時） | ⑴ の間隔の p95 の B の平均が A の平均より `max(|A1−A2|, 10ms)` 以上小さく、`perf-compare.py` が WORSE でない（下の前提 A8） |

- 単発の 1 本で採否・合否を決めない（要件 1.1）。どの走りも `-AutoQuiet`（静かな机）で、出力は `target\` の下（目標の `out_root`、手で回す走りは `-OutDir` に `target\perf\idle-cpu-load\…`）。
- 「そのほか」が `areka.exe` の CPU の 25% 以上を占めたら、段③（`invoke-cpu-sample.ps1`・昇格が要る）で関数別に割り、割り当てる区分を足して測り直すか、割れない理由を数と並べて書く（要件 3.4・前提 A5）。段③が使えない（昇格できない）ときは既存のループの「能力不足」の扱いで続け、理由を書く。

### 面 1002 の手順

| Field | Detail |
|---|---|
| Intent | ぱすた（フォルダ `pasta-in-windows`・SSP の名前 `窓際のぱすたさん`）の面 1002 を areka と SSP の両方で出したまま、同時に測る |
| Requirements | 2.2, 2.3, 9.5 |

- 根は `doc/pasta-real-run.md` の手順で `target\` の下に組み、検体は最新（`target\nar-samples\fetched\` に取り寄せ、sha256 を記録）。
- areka は `invoke-perf-run.ps1 -GhostRoot <ぱすたの根> -Companions ssp -CompanionGhost pasta-in-windows -CompanionSurface 1002` で起こす。areka と SSP の面は、それぞれの MCP の `sakurascript` で `\0\s[1002]\e` を送って合わせる（前提 A3）。
- SSP のゴーストは、対の走りの前に SSP の MCP の `sakurascript` で emo2 からぱすたへ `\![change,ghost,…]` で替え、測り終えたら emo2 へ戻す（`\![change,ghost,…]` には SSP の名前を渡す。`ghostlist` で `path` の末尾のフォルダ名から引き、emo2＝`えも？？`・ぱすた＝`窓際のぱすたさん`。末尾「着手のときに引いた名前と値」）。どちらも AI が行う。
- 判定は `judge-perf.py --mode baseline` の ⑷a の値だけを読み、⑴ は使わない（系列が emo2 の定義に決まっているため）。合否には使わない。
- 直す前と直した後に、対（areka と SSP の同時）を 2 本ずつ。

### 直しの候補（仮説・順は見込みの大きい順）

直しの中身は設計しない。ループの `perf-analyze` は、`breakdown.txt` の大きい区分に当たる候補を選ぶ。どれもまず内訳の数で確かめる。

| 番号 | 候補 | 当たる区分 | 仮説 | 見込みの場所 | 守ること | 持ち主の spec |
|---|---|---|---|---|---|---|
| F1 | 刻みを省く門を既定で有効にし、背景の結果で tick を起こす仕組みを入れる | tick の固定費・プールのワーカー | 変化の無い回の 13 本（過去の数で tick の 98%）を回さない。門の点灯で定常 3.30% の前例 | `crates/wintf/src/ecs/world/tick_gate.rs`・`world/mod.rs`・`crates/areka/src/main.rs`・背景の結果を返す所 | 背景の結果を門のために遅らせない（7.2・8.2）。疑わしいときは回す | `tick-gate-adoption`・`background-result-tick-wake` |
| F2 | 多スレッドの実行器の 7 本の係の回し方（単一スレッドの実行器・プールの大きさ） | プールのワーカー | tick ごとに 7 回ワーカーを起こして待つ費用。過去の A/B は差 −12.19・ばらつき 12.80 で判定できず | `crates/wintf/src/ecs/world/mod.rs`（`single_threaded_schedules`）・`tree_system.rs` | 13 本の順序・係の順・結果を変えない | なし |
| F3 | クリック透過の評価を、カーソルが動いた回と描画面が替わった回に絞る（カーソル監視の 12ms の見直しを含む） | クリック透過 | vblank ごとの評価の大半は入力が同じ | `crates/wintf/src/ecs/clickthrough/controller.rs`・`monitor.rs`・`tick_bridge.rs` の `relay_vblank` | 当たりと透明な所の通し方を変えない（7.4） | なし |
| F4 | SERIKO の 16ms の固定の刻みを、次のコマの時刻で起きる形へ | SERIKO | 表示中の slot が無い刻みも 62.5 回/秒のスレッドの往復 | `crates/areka-ghost/src/ticker.rs`・`crates/areka-runtime/src/lib.rs`・`crates/areka-seriko/src/actor.rs` | コマ替えの時刻と回数を変えない・遅らせない・丸めない（7.1・7.2） | なし |
| F5 | 描き直しの経路の詰め（入れ物への合成・描画面への写し） | 合成・写し・適用 | 面 1002 は毎コマ全部の合成 | `crates/wintf/src/ecs/graphics/systems/render.rs`・`composite.rs`・emo-present の適用 | 差分の描き直しの条件・絵を変えない（7.3） | なし（決まりは `wintf-visual-damage-redraw`） |
| F6 | UI スレッドの tick の外（WUC の暗黙の反映・メッセージの汲み上げ） | UI の tick の外 | WUC の反映が画面の更新ごとに起きる費用 | 段③で場所を決める | 窓・絵を変えない | なし |
| F7 | 記録を書く処理（既定の水準で出る行・同期の書き込み） | 記録（内数） | 待機中に出る行の数と 1 行の費用 | `crates/areka-session/src/log_history.rs`・行を出す所 | 既存の行の形を変えない（4.2） | なし |

- F1 を選んだときは、`tick-gate-adoption` と `background-result-tick-wake` の範囲を本 spec の中で行い、引き取った範囲を台帳と `verification.md` に書く。完了の手続きで両 spec の brief を閉じるか狭める材料にする。
- F1 の形は「刻みを省く門の公開の口（wintf）」の節の決めに従う（門の正しさは wintf が持つ・起こし方は公開の口・wintf の既定は無効で areka が組み立て時に有効にする・有効にするのは最後）。
- 1 周に 1 つの直し。採ったら次の周の RANK で内訳を測り直してから選ぶ（要件 6.5）。

## Data Models

### 内訳の区分と算定

区分の語は `breakdown.txt` の行の名前。CPU はどれも定常の窓の 1 コアに対する割合（`cpu_s ÷ 壁時計の秒 × 100`）。

| 区分（語） | 要件 3.1 の区分 | CPU の出どころ | 回数（/秒） | 1 回の所要（中央値・p95） |
|---|---|---|---|---|
| `tick_fixed` | ECS の tick の固定費 | `perf(thread)` の `ui` × `[cost] cat=tick` の `cyc ÷ thread_cyc` − `apply` − `compose` − `present`（tick の中で回る分だけ）＋ `perf(thread)` の `vblank` | `[cost] cat=tick` の n | `[cost] cat=tick` の p50・p95 |
| `task_pool` | bevy のタスクプールのワーカー | `perf(thread)` の `compute_pool`＋`decode_pool` | tick の回数 × 多スレッドの係の本数（起床の上限） | 平均だけ（スレッドの区分・前提 A4） |
| `apply` | emo-present の表示の適用 | `perf(apply_show)` の全体の所要の和 | 行の数 | 行の全体の所要 |
| `compose` | wintf の入れ物への合成 | `wintf::damage` の `compose_us` の和 | 行の数 | `compose_us` |
| `present` | WUC の描画面への写し | `wintf::damage` の `present_us` の和 | 行の数 | `present_us` |
| `ui_outside_tick` | WUC の描画面の反映（DComp の commit に当たる所） | `perf(thread)` の `ui` × （1 − `cat=tick` の `cyc ÷ thread_cyc` − `cat=clickthrough` の `cyc ÷ thread_cyc`）− tick の外で回る `apply` | —（差し引き） | —（差し引き） |
| `clickthrough` | クリック透過の評価とカーソルの監視 | `perf(thread)` の `ui` × `[cost] cat=clickthrough` の `cyc ÷ thread_cyc` ＋ `perf(thread)` の `cursor_monitor` | `[cost]` の n | `[cost]` の p50・p95 |
| `seriko` | SERIKO のコマ送りと刻み | `perf(thread)` の `ticker_loop`＋`actor:seriko*`＋`ticker_dispatcher_kanade` | `[cost] cat=seriko_tick` の n | `[cost]` の p50・p95 |
| `logging`（内数） | 記録を書く処理 | 行の数/秒 × 1 行の費用（印を出す走りと出さない走りの CPU の差 ÷ 行の数の差） | `run.log` の行の数 | 平均だけ |
| `other` | そのほか | `perf(process)` − 上の区分の和（`logging` は足さない） | — | — |

- `logging` は行を出したスレッドの区分の中に既に入っているので、和に足さず「内数」と書く。
- `apply`・`compose`・`present` が tick の中で回るか外で回るかは、実装の着手時にコードで確かめ、`tick_fixed` か `ui_outside_tick` のどちらか一方からだけ引く（二重に引かない）。壁時計の所要を CPU から引く近似であることを表に書く。
- UI スレッドの上の 3 区分（`tick_fixed`＋`apply` 等の tick の中の分・`clickthrough` の UI の分・`ui_outside_tick`）の和は `perf(thread)` の `ui` と一致する（サイクルの割合で割るので二重に数えない）。`[tick]` の `ui_cpu_us` の和は `perf(thread)` の `ui` の検算に使う。
- `other` には名簿の外（`unregistered_rest`＝GPU のドライバ・WUC・OS のスレッド）と、上に割り当てない役割（shiori のアクター・`perf_report` ほか）が入り、行ごとに内訳を添える。0 でも `0.00` と書く。
- 区分の和と並べる CPU は 2 つ: `perf(process)` の定常の平均（区分と同じ窓）と `cpu.csv` の定常の平均（⑷a と同じ数）。

### WorkingSet の区分と見積もり

| 区分 | 見積もり | 実測 |
|---|---|---|
| 描画面と入れ物のテクスチャ | 描画面ごとの `wintf::damage` の `surface_area`（最後の値）×（入れ物の画素の大きさ〔`U8` 4 B・`F16` 8 B〕＋ WUC の描画面 4 B ＋ 当たりの ID の描き先 4 B） | `procs.csv` の `gpu_dedicated_bytes`＋`gpu_shared_bytes` |
| 画像の覚え | 合成メモの容量（3）× 最大の描画面の `surface_area` × 4 B | —（見積もりだけ・前提 A7） |
| そのほか | `working_set_bytes` − 上の 2 つ（テクスチャが WorkingSet に入る分だけ） | `working_set_bytes`・`private_bytes` |

- 合成の色空間（`U8`／`F16`）はゴーストの `descript.txt` の `areka.compose`（無ければ `U8`）から読み、`run-meta.txt` に書く。
- テクスチャが WorkingSet に数えられるか（CPU 内蔵の GPU の共有のメモリ）は、直す前の最初の走りで `working_set_bytes` と GPU のカウンタを並べて決め、`verification.md` に書く（研究の残り）。
- 増え続けていないことの確かめ: 定常の窓の `working_set_bytes` の最小二乗の傾き（MB/分）と最大 − 最小を書き、傾きが 0.1 MB/分以下なら「増え続けていない」とする（前提 A9）。
- SSP との差は同じ走りの `procs.csv` の SSP の行で出し、区分ごとに何 MB かを書く。

### データの形

**`[cost]` 行**（target `wintf::cost`・`areka_seriko::cost`・debug）

```
[cost] kind=window cat=tick t_ms=1003 n=120 sum_us=69360 p50_us=541 p95_us=812 max_us=1904 cyc=171840000 thread_cyc=243600000
[cost] kind=slow cat=clickthrough dur_us=17250
```

- 欄はこの順で固定。値は 10 進の整数。`cat` の語は `tick`・`clickthrough`・`seriko_tick` の 3 つ。`kind=slow` の行は `cyc` を持たない。

**`procs.csv`**（`cpu.csv` と同じ採取の瞬間に 1 行ずつ・プロセスごと）

```
timestamp,process,pid,cpu_percent_1core,working_set_bytes,private_bytes,gpu_dedicated_bytes,gpu_shared_bytes,surface
```

- `process` は `areka`・`helper`・相手の名前（`ssp`）。`surface` は相手の面を確かめた走りだけ値を持ち、ほかは空。`areka` の行の `cpu_percent_1core` は `cpu.csv` と同じ値になる。

**`run-meta.txt` に足す欄**（既存の欄と順は変えず、末尾の新しい節 `[conditions]` に置く）

| 欄 | 中身 |
|---|---|
| `display_refresh_hz` | 出力ごとの画面の更新周期（`,` 区切り） |
| `display_scale_pct` | 拡大率 |
| `machine_cpu_mean_pct` | 走りのあいだの機械ぜんたいの CPU（`\Processor(_Total)\% Processor Time` を同じ採取の輪で読んだ平均） |
| `companions` | 相手のプロセス名（無ければ `none`＝SSP が動いていなかったことの記録） |
| `companion_<名前>_version` | SSP の実行ファイルの版 |
| `companion_<名前>_ghost`・`companion_<名前>_surface_start`・`_end` | SSP が出していたゴーストと面 |
| `sample_name`・`sample_sha256`・`sample_commit` | 検体（emo2.nar またはぱすたの書庫）の名前・sha256・リポジトリの最後のコミット |
| `sample_pasta_dll_sha256` | areka 側と SSP 側の `pasta.dll` の sha256（同じであること） |
| `compose_mode` | `U8`／`F16` |
| `rust_log_profile` | `marks-on`／`marks-off` |
| `precheck` | `ok` か失敗の理由の語 |

**`breakdown.txt`**（ASCII の鍵＝値の行。人が読む表は `verification.md` へ写す）

```
run=<走りのフォルダ> window_sec=<定常の秒> process_cpu_pct=<perf(process)> cpu_csv_mean_pct=<cpu.csv> cpu_csv_p50_pct=… cpu_csv_p95_pct=… cpu_csv_max_pct=…
cat=tick_fixed cpu_pct=… rate_per_s=… p50_us=… p95_us=… source=…
…（区分の表の順）
cat=other cpu_pct=… detail=unregistered_rest:…;actor:shiori:…
companion=ssp cpu_mean_pct=… cpu_p50_pct=… cpu_p95_pct=… cpu_max_pct=… ws_mb=…
ws area=textures est_mb=… measured_mb=… / ws area=image_cache est_mb=… / ws area=other mb=…
ws slope_mb_per_min=… range_mb=… growing=<yes|no>
marks_cost_pct=…（--marks-off を渡したときだけ）
```

**`gaps.txt`**（件 2）: 走りの間隔の `count p50 p95 max` の 1 行と、上限（172.5ms）を超えた間隔ごとに `start end dur_ms held_by=<区分の語|none> held_us=… evidence=…` の 1 行。

**`breakdown-compare.txt`**: 区分ごとに A の平均・B の平均・差。

### `verification.md` の構成

1. 測りの条件（走りごとの表: 版・コミット・ゴーストと面・SSP の版とゴースト・同時に動いていたもの・機械ぜんたいの CPU・画面の更新周期と拡大率・出力先・道具の呼び方）
2. 直す前の数（emo2・面 1002・SSP・brief の数との並び・⑴〜⑶）
3. 待機の CPU の内訳（emo2・面 1002・区分の表・そのほか・印の費用）
4. 刻みを省く門の採否の根拠（`tick_fixed` と `seriko` を分けた表）
5. WorkingSet の内訳（区分・見積もりと実測・SSP との差・増え）
6. 改善ループの各周（台帳の写し: 選んだ理由・数・採否・区分の差）
7. 件 2（並べ・分け・直しと交互の測り、または閉じた根拠）
8. 完了の確かめ（2 本の ⑷a・SSP との同じ表・⑴〜⑶ の比べ・面 1002 の後の数）
9. 引き取った範囲（ほかの spec の名前と範囲）
10. 未解決の点（直さなかった区分・残りの差・理由と数）

各数に、出どころの走りのフォルダ（`target\…`）と道具の呼び方を並べる。

## Error Handling

### Error Strategy

- **走りの前の確かめの失敗**: 走りを始めない。静かでないときは既存の終了コード 2（`not_quiet`）。相手のプロセスの確かめ（`companion_absent`・`companion_ambiguous`・`companion_ghost_mismatch`・`sample_version_mismatch`）は終了コード 6 と理由の語を `run-meta.txt` と端末の 1 行に残す。端末の 1 行は印字できる ASCII だけにする（SSTP の地域語の例外文やゴーストのフォルダ名の ASCII でない字は `?` に替える）。`companion_ambiguous` は同じ名前の相手のプロセスが 2 つ以上居るとき。ループは 6 を道具の不具合として扱わない（TOOLFIX に入らない）。ループは前提 A2 のとおり SSP を起こし直して 1 度だけ回し直し、それでも 6 なら `STOPPED reason=companion_missing` で止まる。
- **採取の途中の失敗**: 相手のプロセスが消えたら相手の欄を空にして続け、`companion_lost_at` を残す。areka の `Get-Counter` が読めなければ既存のとおり計測失敗（終了コード 4）。
- **集計の失敗**: `idle-breakdown.py` が読めない走りは終了コード 4 と理由を残す。ループでは警告にとどめ、採否は `perf-compare.py` だけで決める。
- **印**: 時刻の取得に失敗の道は無い。登録の失敗は `warn!`（既存の名簿の扱い）。印は表示・刻みの経路の結果を変えない。
- **直し**: 直しの中で起きた失敗は記録し、直前に成立した表示を保つ（要件 7.6）。`perf-review` の差し戻しと TEST 相の赤は、既存のループの規則で戻す。

### Monitoring

- 道具が端末へ出す文は ASCII の数行（`PERF-LOOP RESULT …`・`IDLE-BREAKDOWN …`）。詳しい中身はファイルへ。
- 台帳の STATUS 行の形は変えない。

## Testing Strategy

### 単体（Rust・兄弟のファイル）

- `cost_diag_tests.rs`（wintf）: 見本の窓から組んだ行が `[cost] kind=window cat=tick t_ms=… n=… sum_us=… p50_us=… p95_us=… max_us=… cyc=… thread_cyc=…` と字で一致する。所要の列から中央値と p95 が決まった値になる。しきい値以上で `kind=slow` が 1 行出る。守りが偽のとき窓に触らず時刻も取らない（行が 0 本）。
- `cost_diag_tests.rs`（areka-seriko）: wintf と同じ見本の行で字が一致する（形のずれを両側で捕まえる）。`SerikoMsg::Tick` の腕で、守りが真でも偽でも `on_tick` の返す指令と発行の順が同じ。
- `thread_registry` の固定語彙のテスト: `compute_pool`・`decode_pool` が語彙に入り、既存の語の値と順が変わらない。
- `ComputeTaskPool` の初期化: スレッド数が `TaskPool::default` と同じで、ワーカーが `compute_pool` で名簿に載る。2 度目の World の組み立てで何もしない。

### 既存の行と判定を変えないこと（4.2・4.5）

- `judge-perf.py --selftest`・`perf-loop.ps1 selftest`・`perf_compare_selftest.py`・`perf_ledger_selftest.py`・`invoke-perf-run.ps1 -SelfTest` が本 spec の前と同じ結果（fixture の判定の結果が 1 つも変わらない）。
- `draw-load-parity` の目標で `goal-text` の出力が `draw-load-parity.goal.md` と字で一致したまま（足した鍵が無いときの振る舞いが今と同じ）。
- 既存の行（`[tick]`・`wintf::damage`・`perf(apply_show)`・`perf(thread)`・`event=`）の形を固定するクレートのテストが緑のまま。

### 集計の自己較正（`idle_breakdown_selftest.py`）

- `fixtures-breakdown/` の手で検算できる走り（`[cost]`・`[tick]`・`perf(thread)`・`perf(process)`・`wintf::damage`・`perf(apply_show)`・`cpu.csv`・`procs.csv`）から、区分ごとの CPU・回数・中央値・p95、`other`（0 のときも `0.00`）、印の費用、WorkingSet の見積もりと傾きが決まった値になる。
- 長い間隔の見本で、区分の行が重なる間隔は `held_by=<区分>`、重ならない間隔は `held_by=none` になる。
- `procs.csv` の SSP の行が定常の窓の外にあれば数に入らない（同じ窓の確かめ）。

### 実機（静かな机・`target\` の下・SSP で emo2 を動かし続けたまま）

- `invoke-perf-run.ps1 -Companions ssp -DryRun` と短い 1 本で、`procs.csv` と `run-meta.txt` の足した欄が出て、`cpu.csv` が前と同じ形であること。
- SSP を止めた状態で走りが始まらず `companion_absent` が残ること。
- 直す前・ループ・完了の走りは「判定の手順」のとおり。負荷の走りは赤が出たものだけに絞り、所要（`short` 1 本＝7 分＋ビルド）を先に伝える。

## C33 の着地の後に確かめ直すこと

実装は C33（`multi-ghost-closing`・`extra-character-windows`）の着地の後に、main を取り込んでから始める。そのときに次を今の木で引き直し、違えば設計とタスクを直す。

| 前提 | 確かめる所 | 違ったときの効き | 確かめた結果（`bfeb69459`＝#555・#556 の取り込みの後） |
|---|---|---|---|
| 走りの終わり方（`AREKA_APP_SMOKE_EXIT_MS` と目印の文言・終了コード） | `crates/areka-session/src/smoke_exit.rs`・`app_exit.rs`・`session_end.rs` | `invoke-perf-run.ps1` の採取が終わらない・失敗する。`-DryRun` と短い 1 本で確かめる | **同じ**。環境変数の名前 `AREKA_APP_SMOKE_EXIT_MS`（`smoke_exit.rs:41`）・目印の文言「smoke 自動 close ゲート有効」（`smoke_exit.rs:17`・`invoke-perf-run.ps1` の `$LOG_MARKER_SMOKE_GATE`）・閉じ方 `app_exit::quit_app(.., ExitOrigin::Smoke)`（`app_exit.rs:111`）は変わらない。#555 は OS の閉鎖要求とメニューの「終了」を席の止まりの判定へ回しただけで、smoke の経路と終了コード 0 は変わらない。短い 1 本はタスク 5.2 |
| 発話区間の印の `event=` の名前 | `crates/areka-kanade/src/schedule/*.rs` | `judge-perf.py` の `talk_peak_cpu_pct` が黙って空になる | **同じ**。`judge-perf.py` の `J_TALK_START_EVENTS`・`J_TALK_END_EVENTS` の 19 語は全部、書いてあるファイル（`boot.rs`・`steady.rs`・`sstp.rs`・`steady_choice_script.rs`・`close.rs`・`change.rs`・`mod.rs`）にそのまま在る。#555 の `close_all.rs` が足した語（`close_all_no_content`・`close_all_pending_input_ignored`）は発話区間の印ではない |
| 門の読みと `perf(thread)` の報告器の起動の場所 | `crates/areka/src/main.rs` | F1 と役割名の登録の場所 | **同じ**。報告器は `perf_thread_report::start()`（`main.rs:125`・役割名の宣言 `thread_roles::install()` の直後）、門の読みは `tick_gate_config::apply_from_env`（`main.rs:195`・`WinApp` を組んだ直後・最初の窓の準備の前） |
| SERIKO の 16ms の刻みの結線 | `crates/areka-runtime/src/lib.rs` | seriko の cost 印と F4 の場所 | **同じ**。`spawn_loop_ticker`（`areka-ghost/src/ticker.rs:295`）を `areka-runtime/src/lib.rs:688` で 16ms・`dola::now` で起こし、`SerikoSink` の写しへ `Tick` を送る。席ごとに 1 本 |
| emo2 の窓の数（3 人目からの窓）とクリック透過の評価の対象の数・描画面の数 | `extra-character-windows` の変更・実機の `wintf::damage` の entity の数 | `clickthrough` と WorkingSet の見積もり | **同じ**。emo2（`vendors/sample_ghost/emo2.nar` の `ghost/master/descript.txt`）は `sakura.name`・`kero.name` だけで `char2.*` が無い。#556 は `char{n}`（n≧2）を持つか台本が `\p[n]`（n≧2）を名指したときだけ窓を足すので、emo2 の窓はキャラクター 2・バルーン 2 のまま、クリック透過の評価の対象と描画面の数も前と同じ。ぱすた（`pasta-in-windows`）も sakura・kero の 2 人。実機の `wintf::damage` の entity の数はタスク 5.2 の走りで確かめる |
| スレッドの数と役割名（席ごとの kanade・seriko の束） | 直す前の最初の印を出す走りの `perf(thread)` | 区分の算定の `actor:*` の割り当て | **同じ**（コードで登録の形を確かめた。実機の `perf(thread)` の行はタスク 5.2）。固定語彙は `thread_registry.rs` の `vblank`・`cursor_monitor`・`ui`・`ticker_dispatcher_kanade`・`ticker_loop`・`actor:`・`perf_report`・`unregistered_rest`。アクターは `thread_roles.rs` が名前から割り当てる（`ticker`→`ticker_dispatcher_kanade`・`loop-ticker`→`ticker_loop`・ほかは `actor:<名前>`）。席ごとに `actor:kanade`・`actor:shiori`・`actor:seriko`・`actor:ghost-dispatcher`・`actor:prop-write-queue` と 2 本の ticker が立つ。#555・#556 は新しいスレッドを足していない |
| 記録の層の場所 | `crates/areka-session/src/log_history.rs` | F7 の場所 | **同じ**。`init`（`log_history.rs:555`）が標準出力の層・履歴の層（`HistoryLayer`・`:427`）・写しの層を据える |
| `tick_one_frame_with`・`run_click_through`・`dispatch_message` の Tick の腕の形 | 各ファイル | 印の差し込み口 | **同じ**。`tick_one_frame_with`（`wintf/src/runtime/tick_bridge.rs:221`）と `run_click_through`（`wintf/src/ecs/clickthrough/controller.rs:320`・`evaluate_targets` の呼び出しは `:349`）は wintf ごと設計の後に変更なし。`dispatch_message`（`areka-seriko/src/actor.rs:646`）の `SerikoMsg::Tick { now }` の腕（`:659`）は `loop_runtime.on_tick` を回して `emit_display` で出す形のまま。#556 は別の腕（`ScopeAdded`・`Reshow`）を足しただけ |

### 着手のときに引いた名前と値

| 項目 | 値 | 出どころ |
|---|---|---|
| SSP のゴーストのフォルダを引くプロパティ | 汎用プロパティ名 `path`（「対象のパス。」）。起動中のゴーストは `activeghostlist(<ゴースト名>).path`、入っているゴーストは `ghostlist(<ゴースト名>).path`。値は末尾が `\` のフォルダ（例: `C:\wintools\ssp\ghost\emo2\`）で、`pasta.dll` はその下の `ghost\master\pasta.dll` | ukadoc https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#path ・ https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#activeghostlist 。SSP の MCP の `get_property` で `ghostlist(えも？？).path` が上の値を返すことを確かめた |
| 道具が SSTP で起動中のゴーストを引く名前 | `activeghostlist.count` と `activeghostlist.index(<i>).path`（i は 0 から count−1）。この SSP は飾りの無い SSTP の `GetProperty[activeghostlist]` に 204（No Content）を返し、名前の並びが取れないため、`activeghostlist(<ゴースト名>).path` の形は道具では使わない | 実装の時に SSTP（127.0.0.1:9801）へ送って確かめた |
| 道具が SSTP で相手のゴーストの名前と面を引く名前 | `activeghostlist.index(<i>).name` と `activeghostlist.index(<i>).scope(0).surface.num`（i は `-CompanionGhost` のフォルダが見つかった位置。汎用プロパティ名を `activeghostlist.index(ID).` の後ろに付ける形）。`currentghost.*` は前に居るゴーストを返すので使わない | ukadoc https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#activeghostlist.index-ID 。実装の時に SSTP（127.0.0.1:9801）へ送り、`activeghostlist.index(0).scope(0).surface.num` が `1000`、`.scope(1).surface.num` が `2108`、範囲の外の `activeghostlist.index(1).…` が 204 を返すことを確かめた |
| SSP の emo2 のゴーストの名前 | `えも？？`（フォルダ `emo2`）。`\![call,ghost,…]`・`\![change,ghost,…]` にはこの名前を、`-CompanionGhost`・`[companions] ghost` にはフォルダ名 `emo2` を渡す | SSP の `ghostlist`（31 体）と `ghost\emo2\ghost\master\descript.txt` の `name` |
| SSP のぱすたのゴーストの名前 | `窓際のぱすたさん`（フォルダ `pasta-in-windows`）。`\![change,ghost,…]` にはこの名前を、`-CompanionGhost` にはフォルダ名 `pasta-in-windows` を渡す | SSP の `ghostlist(窓際のぱすたさん).path` ＝ `C:\wintools\ssp\ghost\pasta-in-windows\` |
| `ComputeTaskPool` の既定のスレッド数 | 論理 CPU 数（この机では 22）。bevy_tasks 0.19.1（`multi_threaded` が有効）の `TaskPool::default` は `TaskPool::new` で、`TaskPoolBuilder` の `num_threads` が無ければ `available_parallelism()`＝`std::thread::available_parallelism()` を使う。bevy_ecs 0.19.1 の多スレッドの実行器と wintf の `tree_system.rs:132` はどちらも `ComputeTaskPool::get_or_init(TaskPool::default)`。`WintfTaskPool::new` も `TaskPool::new()` で同じ数 | `bevy_tasks-0.19.1/src/task_pool.rs`（`new_internal`・`impl Default`）・`src/lib.rs`（`available_parallelism`）・`bevy_ecs-0.19.1/src/schedule/executor/multi_threaded.rs:274` |
| 検体 `vendors/sample_ghost/emo2.nar` | 上流と同じ（差し替え不要）。sha256 `54ba08c5aa3a9e59c5bbc5cd68cefd9d42ceb834d6d0c989af2b7d8ff5bc6c99`・4,899,203 バイト | https://ekicyou.github.io/ghost_dev/emo2/emo2.nar.sha256 の値と一致 |
| 検体の `ghost\master\pasta.dll` の sha256 | `5f43f6931a904011da7e2ac2e3fe1a0fde30623cd316d244835f9f38823c9bc7` | 書庫を `target\` の下に展開して測った |
| SSP の emo2 の `ghost\master\pasta.dll` の sha256 | `5f43f6931a904011da7e2ac2e3fe1a0fde30623cd316d244835f9f38823c9bc7`（検体と同じ） | 着手の時は `917b68b5…`（古い版）だったので、SSP の MCP の `sakurascript` で `\![execute,install,path,<検体の写し>]` を送り、上書きの問い 2 つ（ゴースト `emo2`・同梱のバルーン `emo2-kakukaku`）に「はい」で答えて入れ直した。SSP は閉じていない |

着手の時、SSP で動いていたのは `えも2DEBUG`（`C:\home\maz\git\ghost_dev\debug\emo2-debug\`・`pasta.dll` は検体と同じ `5f43f693…`）で、`えも？？` ではなかった。走りの前の確かめ（`companion_ghost_mismatch`）は `path` の末尾のフォルダ名が `emo2` のゴーストを求め、`えも2DEBUG` のフォルダ名は `emo2-debug` なので通らない。測りの前に `\![call,ghost,えも？？]` で呼ぶ（前提 A2）。ぱすた（`窓際のぱすたさん`）の `pasta.dll` は `917b68b5…` のままで、面 1002 の走りの前に更新する（タスク 6.2）。

## 前提（設計討議で確定）

| 番号 | 前提 | 決めた形 |
|---|---|---|
| A1 | ループの出力の根 | 目標の定義に `out_root = "target/perf-loop"` を足し、ワークツリーの `target\` の下へ出す |
| A2 | ループの前に SSP を起こすのは誰か | ループ（AI）が起こす。居なければ SSP を起こし、起動中のゴーストに `path` の末尾のフォルダ名が `emo2` のものが居なければ、SSP の `ghostlist` で `path` の末尾のフォルダ名が `[companions] ghost` と同じゴーストの名前を引いて `\![call,ghost,<その名前>]`（emo2 なら `\![call,ghost,えも？？]`）で呼ぶ。SSP とほかのゴーストは閉じない。直して 1 度回し直してもまた 6 なら `STOPPED reason=companion_missing` |
| A3 | SSP と areka の面とゴーストの確かめ方 | SSP は SSTP の `GetProperty`（127.0.0.1:9801）で、走りの最初と最後（面 1002 の走りは毎回の採取の後）に読む。areka の面 1002 は MCP の `sakurascript` で `\0\s[1002]\e` を送って合わせる（手で回す走りだけ） |
| A4 | スレッド単位の区分（`task_pool`・`seriko` の CPU）の 1 回の所要の中央値と p95 | `task_pool` は CPU ÷ 起床の回数の平均だけを書き、中央値と p95 は「スレッドの区分のため無し」と書く。`seriko` は `[cost]` の分布を書く |
| A5 | 「そのほか」が大きいの線 | `areka.exe` の CPU の 25% 以上で段③へ進む |
| A6 | `[cost]` の集計の置き場 | wintf と areka-seriko に同じ形の小さな写しを置き、両側のテストが同じ見本の行で形を固定する（共有の葉のクレートは作らない） |
| A7 | 画像の覚えの実測 | 見積もりだけ（合成メモの容量 × 最大の描画面）。atlas・復号した画像は「そのほか」に入る |
| A8 | 件 2 の直しの採否 | ⑴ の p95 の差が `max(|A1−A2|, 10ms)` 以上・CPU が WORSE でない |
| A9 | WorkingSet が「増え続けていない」の線 | 定常の窓の傾きが 0.1 MB/分以下 |
| A10 | 件 2 の分けの規則 | 長い間隔の中に `[cost] kind=slow`・`[tick]` の `max_us`・`apply`・`wintf::damage` の所要が、間隔の超過（間隔 − 走りの中央値）の半分以上を持っていれば areka の側（最大の区分の名を書く）、持っていなければ外。「持つ」は入れ子でない区分の所要の和で読む: `[tick]` の `max_us` は `apply`・`wintf::damage` の compose・present を中に含むので、tick が重なる間隔ではその 3 つを和に足さず（二重に数えない）、重ならない間隔では 3 つを足す。名を書くのは和に入れた区分のうち最大のもの |
| A11 | 交互の走りで印を出すこと | A/B の 4 本とも印を出す（区分の差を同じ走りで出すため）。完了の判定は印を出さない走りで取る |
| A12 | 面 1002 の走りの SSP の状態 | AI が SSP のゴーストを emo2（`えも？？`）からぱすた（フォルダ `pasta-in-windows`・SSP の名前 `窓際のぱすたさん`）へ替えて面 1002 に合わせ、測り終えたら emo2 へ戻す（emo2 の走りとは別の時に取る） |
| A13 | 差が見えないとき・ループが止まりそうなとき | 短い交互で `NO_DIFF` かつ `noise` ≥ 1.0 ポイントなら `long` の交互で 1 度だけ測り直す。止まりの規則（3 周続けて効果なし・30 周）に当たったら完了にせず、内訳と残りの差を数で報告して止まる |
