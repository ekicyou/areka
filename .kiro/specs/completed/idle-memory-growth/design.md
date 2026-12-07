# 設計: idle-memory-growth

## Overview

**Purpose**: 待機中（emo2 が 15〜30 秒ごとに話し、SERIKO が回る）の areka の private ヒープが、頭打ちになるのか増え続けるのかを 1 時間の走りの数で決め、増え続けるなら溜まる元を根拠つきで特定して根本の 1 か所を直す。
**Users**: 溜まる元を直す開発者が、`tools/perf/` の道具で 1 時間の待機の走りを取り、内訳の道具の private の読みで直すか閉じるかを決める。直しが入れば、areka を何時間も何日も常駐させる利用者の機械の資源が食われ続けなくなる。
**Impact**: `tools/perf/` に 1 時間の水準（`hour`）と private の読み（`mem` の行）を足す。判定の道具は `hour` を長時間の走りとして受け付けるだけで、既存の判定式と総合判定は変えない。原因の調べは OS のヒープの追跡（xperf のヒープの記録）を先に使い、追跡で場所を指せない物だけ既定 OFF の数え上げ（wintf の `[mem]` 行）を足す。直しの場所は調べの結果で決まり、最有力の候補（bevy の除去の記録）の直しの形と確かめる点をこの設計で先に決めておく。

### Goals

- 1 時間の待機の走りを既存の道具で取り、private の毎分の底から「頭打ち」「増え続ける」「判定不能」を決まった基準で出す。
- 25 分の走りと 1 時間の走りの数を、同じ定義で spec のフォルダに並べて残す。
- 増え続けるなら、上限の無い溜まりを数の根拠つきで特定し、トークを繰り返す決定論テストで赤 → 直しで緑にし、直しの後の 1 時間の走りで確かめる。

### Non-Goals

- 待機の CPU の削減・判定式 ⑷a・刻みを省く門（`idle-cpu-load` の持ち物）。
- トーク直後の約 1.5 MB の一時的な段そのものの削減（正体が分かれば記録だけする）。
- SSP 側のメモリ（参考に並べるだけ）。
- 自走ループ（`perf-loop`）の仕組みの作り直し。`perf-loop` は `hour` を使わない。
- 既存の水準（`short`・`long`）と既存の判定式の較正値、既存の記録の行と内訳の行の形の変更。
- 溜まる増えでない WorkingSet を縮める直し。

## Boundary Commitments

### This Spec Owns

- 測りの道具の 1 時間の水準 `hour`（自動終了 60 分）と、その水準での静寂の関門の扱い。
- 判定の道具が `hour` を受け付けることと、途中で切れた `hour` の走りを判定不能にする枝。
- 内訳の道具の private の読み（毎分の底・前半と後半の傾き・トークあたりの増え・WorkingSet − private・SSP の参考の傾き）と、private の頭打ちの判定（`mem` の行）。
- 本 spec の走りの手順（条件・走りの前の確かめ・置き場）と、spec のフォルダの記録（`results/`）。
- 原因の調べの手順（xperf のヒープの記録）と、要るときだけ足す既定 OFF の数え上げ（wintf の `[mem]` 行）。
- 特定した上限の無い溜まりの決定論テストと、その根本の直し 1 か所。

### Out of Boundary

- 判定の道具の既存の判定式（⑴〜⑷）の式・較正値・総合判定・終了コード。private の判定はここへ入れない。
- `short`・`long` の水準の長さ・意味・静寂の関門。
- `perf-loop` の道具（`perf_ledger_goal.py` の `PROFILE_MINUTES` を含む）と、内訳の `cat=` の行を読む解析係（`perf-analyze`）。
- 同じウェーブの `ghost-call`・`windows-rs-boundary-prep`・`mcp-ssp-catch-up` の触るファイル（本体の `main.rs`・kanade・areka-mcp・areka-session・wintf の `Send`／`Sync` のファイル）。測りと原因の調べの段では触らない。直しがこれらに当たるなら、その spec の着地の後に入れる（7.3）。
- 上限のある集まり（記録の履歴の列・字の幅の控えなど）の上限の見直し。大きすぎれば `/kiro-discovery` で起票する（6.7）。

### Allowed Dependencies

- `tools/perf/idle-breakdown.py` → `judge-perf.py`（importlib で読む既存の形）。`idle_memory.py` は `idle-breakdown.py` が読んだ `judge_perf` を引数で受け取り、`split_windows`・`regression_slope_per_min`・窓の定数（`CONVERGENCE_*`）・走りの長さの定数（`LONG_RUN_MIN_SPAN_SEC`・`PROFILE_MIN_SPAN_SEC`）・発話の印の読み（`_talk_kind`）だけを使う。写しを持たない。
- `idle_memory.py` → `perf_lines.py`（`CpuSample`・`parse_timestamp`）。
- 測りの手順 → Windows Performance Toolkit の `xperf.exe`（この機械に在る）。昇格した端末が要る。
- wintf の `[mem]` 行 → bevy_ecs 0.19.1 の公開の口（`World::removed_components()`・`RemovedComponentMessages::iter()`・`Messages::len()`・`World::entities()`・`World::archetypes()`）。
- 依存の向き: `judge-perf.py` ← `idle_memory.py` ← `idle-breakdown.py`。`judge-perf.py` は内訳の道具を読まない。新しい外部の依存（crate・Python の包み）は足さない。

### Revalidation Triggers

- `mem` の行の欄の名前・順・意味を変えたとき → `results/record.md` の読み方と `tools/perf/README.md` を直す。
- `judge-perf.py` の `PROFILE_MIN_SPAN_SEC`・`CONVERGENCE_*` を変えたとき → private の判定の窓と必要な長さも動く（同じ定数を読むため）。`idle_memory_selftest.py` を回し直す。
- 判定の道具の受け付ける水準を増やす・減らすとき → 測りの道具の `-Profile` と README §3 をそろえる。
- 直しが wintf の除去の記録の捨て方（`World::clear_trackers`）に入るとき → `RemovedComponents` を読む全部の系（wintf・areka-session の `ghost_session_scope_rect.rs`）と、系の外から World の変化の印を読む所を確かめ直す。後のウェーブの `windows-rs-migration` は同じ `ecs/world/mod.rs` を触りうる。
- `[mem]` 行の文言を変えたとき → README の読み方を直す。

## Architecture

### Existing Architecture Analysis

- 測りの道具 `invoke-perf-run.ps1`（976 行）は `-Profile` を `short`／`long` に限り、run-meta に水準・自動終了ミリ秒・指紋・コミット・SSP の emo2 の同時の走り（`companion_ssp_*`・`precheck`）を書く。`procs.csv` は areka と SSP の `private_bytes`・`working_set_bytes` を 15 秒ごとに取っている。静寂の関門（`-ConfirmQuiet`／`-AutoQuiet`）はどの水準でも必須。
- 内訳の道具 `idle-breakdown.py`（633 行）は判定をせず、WorkingSet の傾きを 1 本（`ws slope_mb_per_min`）出す。自己試験は `run` の出力を期待のファイルと丸ごと比べる（`marks_on` だけが `procs.csv` を持つ）。
- 判定の道具 `judge-perf.py`（3817 行）は水準の門で `short`／`long` 以外を判定不能（2）にし、⑷b の「途中で切れた長い走り」を `profile == "long"` かつ時間幅 1200 秒未満のときだけ判定不能にする。判定式の fixture は終了コードで比べる。
- wintf の `EcsWorld::try_tick_world` は 13 本のスケジュールを毎回すべて回し、既定 OFF の観測（`tick_diag`）を前置きの判定で 1 度だけ評価する形を持つ。wintf はどこからも `World::clear_trackers` を呼ばず、bevy の除去の記録（`RemovedComponentMessages`）は捨てられない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Runner[invoke-perf-run hour] --> RunDir[run folder under target]
    RunDir --> Judge[judge-perf]
    RunDir --> Breakdown[idle-breakdown run]
    Breakdown --> Memory[idle_memory]
    Memory --> JudgeHelpers[judge-perf windows and slope]
    Judge --> Record[spec results]
    Breakdown --> Record
    HeapTrace[xperf heap trace] --> Record
    MemDiag[wintf mem diag lines] --> RunDir
    Record --> Fix[root fix and repro test]
    Fix --> Runner
```

**Architecture Integration**:
- Selected pattern: 既存の道具の延長（水準 1 本・判定の門の 1 語・内訳の兄弟モジュール 1 本）。新しい仕組みは作らない。
- Domain/feature boundaries: 測る（runner）・判定する（judge・CPU の判定式だけ）・読む（breakdown・private の判定はここ）・調べる（xperf と `[mem]` 行）・直す（調べで決まる 1 か所）を分ける。private の判定は内訳の出力だけに出し、judge の総合判定と終了コードに混ぜない（4.5）。
- Existing patterns preserved: 窓の切り方・傾きの式・定常の始まりは `judge-perf.py` の 1 か所の定義を読む。新しい行は新しい頭の語（`mem `）で足し、既存の行の前後と中身を変えない。既定 OFF の観測は `tick_diag` と同じ前置きの判定の形。
- New components rationale: `idle_memory.py` は `idle-breakdown.py` を 1,000 行の目安の内に保つための兄弟。`mem_diag.rs` は xperf で指せない ECS の中の記録の長さを数える唯一の口。
- Steering compliance: `tools/perf` の `.ps1`／`.py` は 1,000 行の目安の内（足す分は兄弟へ）。実機の根・記録は作業場の `target\` の下だけ。描画の前提（GPU）は変えない。1 フレーム遅らせる直しは取らない。`Cargo.toml` に触らない（記号は環境変数で付ける）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 測りの道具 | PowerShell 7（`invoke-perf-run.ps1`） | `hour` の水準・静寂の関門の扱い | 既存のまま延長 |
| 読み・判定 | Python 3（`idle-breakdown.py`・`idle_memory.py`・`judge-perf.py`） | private の読みと頭打ちの判定・水準の門 | 標準ライブラリだけ |
| 原因の調べ | Windows Performance Toolkit `xperf.exe`（ヒープの記録・`-a heap -stacks`） | 確保の経路ごとの残り | 昇格が要る。PDB は `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` の release ビルドで得る |
| 観測（要るときだけ） | Rust・bevy_ecs 0.19.1・tracing | `[mem]` 行（target `wintf::mem`・既定 OFF） | 新しい依存なし |

## File Structure Plan

### Directory Structure

```
tools/perf/
├── idle_memory.py              # 新: private の読みと頭打ちの判定（mem の行を組む）
├── idle_memory_selftest.py     # 新: idle_memory の自己試験（合成した走りのフォルダを work 下に作って回す）
└── fixtures/
    ├── L6_hour_cut_short/      # 新: profile=hour で 25 分しかない走り → 判定不能（2）
    └── L7_hour_flat_pass/      # 新: profile=hour で 57 分の平坦な CPU → 合格（0）

crates/wintf/src/ecs/world/
├── mem_diag.rs                 # 新（要るときだけ）: 既定 OFF の数え上げ。60 秒ごとに [mem] 行を 1 本
├── mem_diag_tests.rs           # 新（同上）: OFF なら行を出さない・ON なら欄がそろう
└── world_removed_messages_tests.rs  # 新（溜まりが除去の記録と分かったときだけ）: トークを繰り返す決定論テスト

.kiro/specs/idle-memory-growth/results/
├── record.md                   # 新: 本 spec の記録（条件・数・原因・閉じ方の根拠）
├── memlong-1-recount/          # 新: 25 分の走りを新しい読みで数え直した breakdown.txt と procs.csv
├── hour-before-1/              # 新: 直しの前の 1 時間の走り（breakdown.txt・judge.txt・run-meta.txt・procs.csv）
├── heap-1/                     # 新（増え続けるときだけ）: ヒープの記録の要約 heap-top.txt と条件
└── hour-after-1/               # 新（直したときだけ）: 直しの後の 1 時間の走り
```

> 判定不能で走り直した走りは `hour-before-2` のように番号を進めて同じ形で残す（5.5）。直しの決定論テストの置き場は、特定した溜まりを持つ crate の、その集まりのファイルの兄弟とする。上の `world_removed_messages_tests.rs` は最有力の候補（bevy の除去の記録）のときの置き場。

### Modified Files

- `tools/perf/invoke-perf-run.ps1` — `$SMOKE_EXIT_MS_HOUR = 3600000` と `-Profile hour` の腕・較正値の行・案内文。水準の正規化を静寂の関門より前へ上げ、`hour` では関門を求めず `quiet_mode = not_required` を書く。足す量は 15 行以内（976 → 991 以内）。超えるなら静寂の確かめの関数 3 本（`Read-QuietRetrySettingsFromToml`・`Get-QuietAttemptStep`・`Invoke-CheckQuietOnce`）を兄弟 `invoke-perf-run.quiet.ps1` へ移す。
- `tools/perf/invoke-perf-run.selftest.ps1` — `-Profile hour -DryRun` の run-meta（`profile = hour`・`env_smoke_exit_ms = 3600000`・`SMOKE_EXIT_MS_HOUR`）と、静寂の関門の扱い（`hour` は関門で止まらず、`short` は止まる）の 2 件。
- `tools/perf/judge-perf.py` — `HOUR_RUN_MIN_SPAN_SEC`・`PROFILE_MIN_SPAN_SEC`・`KNOWN_PROFILES` の定数、水準の門、⑷b の途中で切れた枝の一般化、較正値の一覧の行。発話の印（`steady_talk` ほか）を「既定 OFF の観測」と書く docstring とレポートの文言（53・522・1730・3178 行付近）を、info! で既定の `RUST_LOG` でも出る事実に合わせる（本 spec のトークの数えはこの印に頼る）。
- `tools/perf/fixtures/generate_more.py` — `case_L6`・`case_L7` を足す。
- `tools/perf/idle-breakdown.py` — `RunLog.talks`（発話の印の時刻と名前）を `scan_log` で集め、`breakdown_lines` の最後に `idle_memory.memory_lines` の行を足す。docstring の「判定はしない」に private の判定の例外を書く。
- `tools/perf/idle_breakdown_selftest.py` — `idle_memory_selftest.run_cases` を呼ぶ 1 行。
- `tools/perf/fixtures-breakdown/expected_marks_on.txt`・`expected_other_zero.txt` — 末尾に `mem` の行を足す（既存の行は 1 文字も変えない）。
- `tools/perf/README.md` — §3 に `hour` の行と使い分け、新しい節「待機の private ヒープの読み方とヒープの記録」、§9 の fixture の表に L6・L7 と `idle_memory_selftest.py`。
- `crates/wintf/src/ecs/world/mod.rs` — （要るときだけ）`mem_diag` の mod 宣言・`EcsWorld` の欄・`try_tick_world` の末尾の 1 呼び出し。（直しが除去の記録のとき）`try_tick_world` の末尾の `clear_trackers` と、テストの `#[path]` 宣言。
- `crates/wintf/src/runtime/mod.rs` — （直しが除去の記録のとき）「`clear_trackers` をどこでも呼ばない」と書く doc を、毎回の tick の末尾で呼ぶ事実に合わせる。

## System Flows

### 走りと調べと直しの流れ

```mermaid
stateDiagram-v2
    [*] --> Tools
    Tools --> Recount
    Recount --> BeforeRun
    BeforeRun --> Closed: settled
    BeforeRun --> BeforeRun: inconclusive rerun
    BeforeRun --> HeapTrace: rising
    HeapTrace --> MemDiag: not attributable
    HeapTrace --> Classify: attributable
    MemDiag --> Classify
    Classify --> ClosedOutside: outside areka
    Classify --> ClosedBounded: bounded only
    Classify --> ReproRed: unbounded found
    ReproRed --> FixPlan
    FixPlan --> WaitSiblings
    WaitSiblings --> FixGreen
    FixGreen --> AfterRun
    AfterRun --> Closed: settled or explained by bounded
    AfterRun --> HeapTrace: still rising
    Closed --> [*]
    ClosedOutside --> [*]
    ClosedBounded --> [*]
```

- **Tools**: 道具の変更と自己試験。ほかの 3 本とファイルの重なりは 0。
- **Recount**: 25 分の走り（memlong-1）の生の採取を作業場の `target\` へ写し、新しい読みで数え直して `results/memlong-1-recount/` に残す。
- **BeforeRun／AfterRun**: 判定に使う走り（5.6）。走りの前に、実行体と検体の根が `target\` の下に在ることを確かめる（1.6）。通らなければ始めず、理由を `record.md` に書く。ほかのセッションとの時間合わせ・SSP・`Get-Process areka` の確かめは要らない。
- **HeapTrace**: 判定に使わない調べの走り。同じ条件で走らせ、定常に入ってから xperf のヒープの記録をかける。
- **MemDiag**: xperf の経路が bevy の内部（`Messages::write` など）で止まり、どの部品の記録が溜まるかを指せないときだけ `[mem]` 行を足して数える。
- **Classify**: 見つけた溜まりを上限の無い物と上限のある物に分け、上限のある物は上限と上限に届いたときの大きさ（MB）を記録する。
- **ReproRed**: 決定論テストを書き、直しの無い状態で赤になる出力を `record.md` に写す。テストそのものはまだコミットしない（直しと同じコミットに入れる）。
- **FixPlan**: 溜まりの元・直しの形・確かめる点（RootFix の ⑴〜⑶ に当たるもの）を `record.md` に書く。ここまでは兄弟の着地を待たずに続けて進める。
- **WaitSiblings**: ほかの 3 本の着地を確かめ、本 spec の枝に `main` を取り込む（7.1）。直しのコードの変更はここから。実装の進行はここで一度止まり、3 本の着地を確かめてから再開する。
- **ClosedOutside**: 増えの元が areka の持つ集まりに現れないと根拠つきで分かったとき（6.6）。
- **ClosedBounded**: 上限の無い溜まりが無く、増えが上限のある集まりで数として説明がつくとき（5.4 の後段の条件を直しの前の走りに当てる）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 待機の走りの条件をそろえる | MeasurementProcedure, HourProfileRunner | README の走りのコマンド | BeforeRun, AfterRun |
| 1.2 | 同じ条件同士で比べ、違いは書く | MeasurementProcedure | `record.md` の条件の表 | Recount, AfterRun |
| 1.3 | 排他テストの机を取らず、静寂を前提にしない | HourProfileRunner, MeasurementProcedure | `-Profile hour` の関門の扱い・`quiet_mode = not_required` | BeforeRun |
| 1.4 | 根・記録・一時は `target\` の下 | MeasurementProcedure | `-OutDir` の置き場の決まり | 全部 |
| 1.5 | 走りごとの条件を記録 | HourProfileRunner, MeasurementProcedure | run-meta（既存の欄）・`record.md` | BeforeRun, AfterRun |
| 1.6 | 走りの前の確かめが通らなければ始めない | HourProfileRunner, MeasurementProcedure | 実行体と検体の根の確かめ | BeforeRun |
| 2.1 | 60 分の水準を受け付ける | HourProfileRunner | `-Profile hour` | Tools |
| 2.2 | `short`・`long` を変えない | HourProfileRunner, JudgeProfileGate | 既存の腕と定数をそのまま | Tools |
| 2.3 | run-meta に水準と長さ | HourProfileRunner | `profile = hour`・`env_smoke_exit_ms = 3600000` | Tools |
| 2.4 | `hour` を長時間として ⑷b まで当てる | JudgeProfileGate | `KNOWN_PROFILES`・⑷b の枝 | BeforeRun |
| 2.5 | 途中で切れた `hour` は判定不能 | JudgeProfileGate, PrivateHeapReading | `PROFILE_MIN_SPAN_SEC["hour"]` | BeforeRun |
| 2.6 | 知らない水準は判定不能 | JudgeProfileGate | 水準の門 | Tools |
| 2.7 | README・自己試験・既存 fixture の結果不変 | HourProfileRunner, JudgeProfileGate, PrivateHeapReading | 自己試験 3 本・L6・L7・`mem` の行は末尾に足すだけ | Tools |
| 3.1 | 毎分の底 | PrivateHeapReading | `mem floors` 行 | BeforeRun |
| 3.2 | 前半と後半の傾き（private・WS） | PrivateHeapReading | `mem halves` 行 | BeforeRun |
| 3.3 | トークの回数とトークあたりの増え・数えた印 | PrivateHeapReading | `mem talks` 行 | BeforeRun |
| 3.4 | WS − private の始めと終わり | PrivateHeapReading | `mem ws_minus_private` 行 | BeforeRun |
| 3.5 | 相手のプロセスの private の傾き（相手が居た走りだけ・参考） | PrivateHeapReading | `mem companion=` 行 | BeforeRun |
| 3.6 | 数えられないなら明示 | PrivateHeapReading | `-` と `reason=` | BeforeRun |
| 3.7 | 起動直後を同じ決まりで除く | PrivateHeapReading | `require_run` の `steady_from` | BeforeRun |
| 3.8 | 既存の行を変えず新しい行で足す | PrivateHeapReading | `mem ` の頭の行を最後に足す | Tools |
| 4.1 | 3 値の判定 | PrivateHeapReading | `mem verdict` 行 | BeforeRun, AfterRun |
| 4.2 | ⑷b の考え方・量・窓・上限を並べる | PrivateHeapReading | 窓の定数の共有・`MEM_PLATEAU_BUDGET_MB_PER_DAY` | BeforeRun |
| 4.3 | 長さが足りなければ判定不能と理由 | PrivateHeapReading | `reason=steady_below_required` ほか | BeforeRun |
| 4.4 | 頭打ちの水準と時刻 | PrivateHeapReading | `mem plateau` 行 | BeforeRun, AfterRun |
| 4.5 | judge の総合判定と終了コードに混ぜない | PrivateHeapReading, JudgeProfileGate | judge は `procs.csv` を読まない・内訳の終了コードは判定で変わらない | BeforeRun |
| 5.1 | 結果を spec のフォルダに残す（`procs.csv` も） | RunRecord | `results/<run>/` | BeforeRun, AfterRun |
| 5.2 | 25 分の数と 1 時間の数を並べる | RunRecord | `record.md` の比べの表 | Recount |
| 5.3 | 頭打ちなら根拠を書いて直さず閉じる | RunRecord | `record.md` の閉じ方の節 | Closed |
| 5.4 | 増え続けるときの閉じる条件 | RunRecord, RootFix | `record.md`・決定論テスト | AfterRun, ClosedBounded |
| 5.5 | 判定不能なら理由を書いて走り直す | RunRecord | `hour-before-N` | BeforeRun |
| 5.6 | 判定に使う走りは前 1 本・後 1 本 | RunRecord | `record.md` の走りの一覧 | BeforeRun, AfterRun |
| 6.1 | 何が溜まるかを数の根拠つきで特定 | HeapTraceProcedure, MemDiag, RunRecord | `heap-top.txt`・`[mem]` 行 | HeapTrace, MemDiag |
| 6.2 | まず OS のヒープの追跡、指せない物だけ数え上げ | HeapTraceProcedure, MemDiag | xperf の手順・`[mem]` 行 | HeapTrace, MemDiag |
| 6.3 | 数え上げは間隔ごと・既定 OFF・本 spec の後も残す | MemDiag | `wintf::mem` の前置きの判定・60 秒の窓 | MemDiag |
| 6.4 | 数え上げは既存の行を変えない | MemDiag | 新しい target と新しい文言 | MemDiag |
| 6.5 | トークを繰り返す決定論テストで赤 → 緑 | ReproTest | 特定した集まりの長さが繰り返しの回数で増えないことの assert | ReproRed, FixGreen |
| 6.6 | areka の外なら記録して閉じる | RunRecord | `record.md` の除いた候補の表 | ClosedOutside |
| 6.7 | 上限の無い物と上限のある物に分ける | RunRecord | `record.md` の分けの表（上限・上限での MB） | Classify |
| 6.8 | 一時的な段の正体を記録（直さない） | RunRecord, HeapTraceProcedure | `record.md` | HeapTrace |
| 7.1 | 直しはほかの 3 本の着地と `main` の取り込みの後 | RootFix | 手順の順 | WaitSiblings |
| 7.2 | 根本で直して決定論テストを緑 | RootFix, ReproTest | 最有力の候補の直しの形 | FixGreen |
| 7.3 | 並走の spec の触るファイルと重なれば待つ | RootFix | 重なりの確かめ | WaitSiblings |
| 7.4 | 利用者に見える動きを変えない | RootFix | 確かめる点の一覧 | FixGreen |
| 7.5 | 直しの後に同じ条件の 1 時間の走り | MeasurementProcedure, RunRecord | `hour-after-1` | AfterRun |
| 7.6 | 頭打ちにならず説明もつかなければ調べに戻る | RunRecord | 流れの戻り | AfterRun |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| HourProfileRunner | 測りの道具 | `hour` の水準と静寂の関門の扱い | 1.1, 1.3, 1.5, 1.6, 2.1, 2.2, 2.3, 2.7 | `invoke-perf-run.procs.ps1`（P0） | Batch |
| JudgeProfileGate | 判定の道具 | `hour` を長時間として受け、切れた走りを判定不能に | 2.2, 2.4, 2.5, 2.6, 2.7, 4.5 | 既存の ⑷b（P0） | Service |
| PrivateHeapReading | 内訳の道具 | private の読みと頭打ちの判定 | 2.5, 2.7, 3.1〜3.8, 4.1〜4.5 | `judge-perf.py` の窓と傾き（P0）・`perf_lines.py`（P0） | Service |
| MeasurementProcedure | 手順（README） | 走りの条件・前の確かめ・置き場 | 1.1〜1.6, 7.5 | HourProfileRunner（P0） | Batch |
| RunRecord | 記録 | spec のフォルダの記録と閉じ方 | 5.1〜5.6, 6.1, 6.6, 6.7, 6.8, 7.5, 7.6 | PrivateHeapReading（P0） | State |
| HeapTraceProcedure | 手順（README） | xperf のヒープの記録で経路ごとの残りを出す | 6.1, 6.2, 6.8 | `xperf.exe`（P0）・PDB（P0） | Batch |
| MemDiag | wintf の観測（要るときだけ） | ECS の中の記録の長さを 60 秒ごとに出す | 6.1, 6.2, 6.3, 6.4 | bevy_ecs 0.19.1 の公開の口（P0） | Event |
| ReproTest | 決定論テスト | 特定した溜まりをトークの繰り返しで再現 | 6.5, 7.2 | 特定した集まりの crate（P0） | Batch |
| RootFix | 直し（調べで決まる） | 上限の無い溜まりの根本の 1 か所 | 5.4, 7.1〜7.4 | ReproTest（P0） | State |

### 測りの道具

#### HourProfileRunner

| Field | Detail |
|-------|--------|
| Intent | `-Profile hour` で 60 分の待機の走りを取り、静寂の確認を前提にしない |
| Requirements | 1.1, 1.3, 1.5, 1.6, 2.1, 2.2, 2.3, 2.7 |

**Responsibilities & Constraints**
- `hour` は `$SMOKE_EXIT_MS_HOUR = 3600000`（60 分）の自動終了で areka を起こす。ほかの振る舞い（RUST_LOG・カーソルの退避・印の既定 OFF・`procs.csv`）は `long` と同じ。`-Companions` は付けず、SSP は動かさない。
- 水準の正規化（`Trim().ToLowerInvariant()`）を静寂の関門より前に置く。関門の拒否の条件に `$runProfile -ne 'hour'` を足す。`hour` で `-ConfirmQuiet`／`-AutoQuiet` のどちらも無いときは関門を素通りし、run-meta の `quiet_mode` に `not_required` を書く（`quiet_confirmed = False` は今のまま）。`hour` に `-AutoQuiet` を付ければ今と同じく機械の確かめを回す（CPU の数も採否に使いたい走りのため）。
- `short`・`long` の腕・定数・関門の振る舞いは 1 文字も変えない。不正な `-Profile` の案内文は 3 つの水準を挙げる形に変える（終了コード 3 は同じ）。
- `[較正値]` 節に `SMOKE_EXIT_MS_HOUR` の行を足す。ファイル冒頭の較正値の一覧にも 1 行足す。

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger: `pwsh -File <worktree>\tools\perf\invoke-perf-run.ps1 -Profile hour -Build release -GhostRoot <絶対パス> -BalloonRoot <絶対パス> -BinDir <絶対パス> -OutDir <worktree>\target\perf\idle-memory-growth\<run>`
- Input / validation: `-Profile` は `short`／`long`／`hour`。それ以外は 3 で止まる。`-OutDir` は既存なら 3（今のまま）。`-Companions` を付けない走りの run-meta は `companions = none`・`precheck = ok` を書く（1.6）。相手を付けた走りで確かめが通らなければ今のまま始めず、`precheck` に理由が残る。
- Output / destination: `-OutDir` に `run-meta.txt`（`profile = hour`・`env_smoke_exit_ms = 3600000`・`quiet_mode = not_required`）・`run.log`・`cpu.csv`・`procs.csv`。
- Idempotency & recovery: 走りごとに新しい `-OutDir`。途中で切れた走りは judge と内訳が判定不能にし、番号を進めて走り直す。

**Implementation Notes**
- Integration: 足す行は 15 行以内（976 → 991 以内）。超えるときは静寂の確かめの関数 3 本を兄弟 `invoke-perf-run.quiet.ps1` へ移して 1,000 行の目安を守る。
- Validation: 自己試験に 2 件。⑴ `-Profile hour -DryRun` の run-meta に `profile = hour`・`env_smoke_exit_ms = 3600000`・`SMOKE_EXIT_MS_HOUR = 3600000`。⑵ 関門の扱い: 静寂の引数なしで `-Profile hour -Build bogus` は 3（引数の誤り＝関門を越えた）、`-Profile short -Build bogus` は 2（関門で止まる）。どちらも子の pwsh で回し、areka は起こさない。
- Risks: `hour` の走りの CPU の判定は静寂を確かめていないので参考に留まる。run-meta の `quiet_mode = not_required` と README で読み手に示す。

### 判定の道具

#### JudgeProfileGate

| Field | Detail |
|-------|--------|
| Intent | `hour` を長時間の走りとして既存の判定式に通し、切れた `hour` を判定不能にする |
| Requirements | 2.2, 2.4, 2.5, 2.6, 2.7, 4.5 |

**Responsibilities & Constraints**
- 定数を足す: `HOUR_RUN_MIN_SPAN_SEC = 3300.0`（定常の時間幅の下限。60 分の走りの定常は約 3,540 秒で、`long` の 1,200 秒と実測 1,438.7 秒の差と同じ約 240 秒の余裕）、`PROFILE_MIN_SPAN_SEC = {"long": LONG_RUN_MIN_SPAN_SEC, "hour": HOUR_RUN_MIN_SPAN_SEC}`、`KNOWN_PROFILES = ("short", "long", "hour")`。
- 水準の門は `KNOWN_PROFILES` に無い値を今と同じく判定不能（2）で拒む（2.6）。案内文に `hour` を足す。
- ⑷b の枝: 名乗った水準の下限 `PROFILE_MIN_SPAN_SEC.get(profile)` があり、時間幅がそれに届かなければ判定不能（理由に水準の名前と定数の名前と値を並べる）。それ以外で時間幅が `LONG_RUN_MIN_SPAN_SEC` 未満なら適用外。どちらでもなければ今のとおり当てる。`long` では今と同じ結果と同じ文言になる（文言は水準の名前と定数の名前を差し込む形にし、`long` の差し込み結果が今の文字列に一致する）。
- private の判定は読まない（judge は `procs.csv` を読まない）。総合判定と終了コードは今の判定式だけで決まる（4.5）。

**Contracts**: Service [x]

##### Service Interface
```python
HOUR_RUN_MIN_SPAN_SEC: float = 3300.0
PROFILE_MIN_SPAN_SEC: dict[str, float]  # {"long": 1200.0, "hour": 3300.0}
KNOWN_PROFILES: tuple[str, ...]          # ("short", "long", "hour")
```
- Preconditions: run-meta の `profile` を読める（無い・空・知らない値は 2 で止まる＝今のまま）。
- Postconditions: `profile=hour` で定常 ≥ 3,300 秒なら ⑷b を `long` と同じ決まりで当てる。3,300 秒未満なら ⑷b は判定不能で、総合の終了コードは 2。
- Invariants: 既存の fixture（`L1`〜`L5`・`M1`・`M2` ほか）の終了コードは変わらない。

**Implementation Notes**
- Integration: 較正値の一覧（`judge.txt` の [較正値] 節）に `HOUR_RUN_MIN_SPAN_SEC` の行を 1 本足す。
- Validation: `generate_more.py` に `case_L6`（`profile = hour`・CPU 89 点＝1,320 秒・平坦 → 2）と `case_L7`（`profile = hour`・CPU 229 点＝3,420 秒・平坦 → 0）を足す。L6 は「`long` なら合格する長さでも `hour` なら判定不能」を固定する。
- Risks: `judge-perf.py` は 3,817 行で目安を大きく超えている。本 spec の変更は定数 3 つと枝の一般化に留め、分割はしない（範囲外）。

### 内訳の道具

#### PrivateHeapReading

| Field | Detail |
|-------|--------|
| Intent | 待機の走りの private を毎分の底で読み、頭打ちか増え続けるかを決める |
| Requirements | 2.5, 2.7, 3.1〜3.8, 4.1〜4.5 |

**Responsibilities & Constraints**
- 置き場は兄弟 `idle_memory.py`。`idle-breakdown.py` の変更は、`RunLog` に `talks: list[tuple[datetime, str]]`（`judge_perf._talk_kind` が拾う発話の印の全部）を足して `scan_log` で集めることと、`breakdown_lines` の**最後**（既存の `marks_cost_pct` の行の後）に `idle_memory.memory_lines(...)` の行を足すことだけ。既存の行の中身と順は変えない（3.8）。
- 読む区間: 定常の始まり `steady_from` は `require_run` のもの（最初の `perf(apply_show)` ＋ `WARMUP_EXCLUDE_SEC`）（3.7）。起動の時刻 `launch` は `run.log` の最初の時刻つきの行。
- **毎分の底**（3.1）: `steady_from` から 60 秒ごとに区切った各区間の areka の `private_bytes` の最小（MB）。区間の名前は起動からの経過分（`floor((区間の始まり − launch) / 60)`）。採取点が `MEM_FLOOR_MIN_SAMPLES = 2` 点未満の区間は `-` と書き、以後の計算に使わない。WorkingSet の底も同じ区間で取る。
- **前半と後半**（3.2）: 使える区間を、定常の始まりと最後の区間の始まりの中点で時間で 2 つに分け、それぞれの private の底と WorkingSet の底の回帰の傾き（MB/分・`regression_slope_per_min`）を出す。
- **トーク**（3.3・3.6）: 1 回のトークは `event="steady_talk"` の印 1 本（待機のトークの再生の始まり）。`steady_talk_replace` は走っているトークの差し替えで、数えると二重になるので数えない。ほかの始まりの印（`boot_talk`・`sstp_*`・`choice_script_started` ほか）は待機の繰り返しでないので数えない。数えた印の名前を `marker=steady_talk` として出す。トークあたりの増えは判定と同じ後半の窓で求める: `per_talk_kb = 後半の窓の傾き × 後半の窓の時間幅（分） × 1024 / 後半の窓の中の steady_talk の数`。`run.log` に発話の印が 1 本も無ければ数えられないとして回数と増えを `-`、`reason=no_talk_events`。後半の窓に 0 回なら回数は 0、増えは `-`、`reason=no_talks_in_latter`。
- **WS − private**（3.4）: 最初と最後の使える区間の、各採取点の `working_set_bytes − private_bytes` の平均（MB）。
- **相手のプロセス**（3.5・相手が居た走りだけ。SSP を付けない走りでは出ない）: `PROCS_OWN` に無いプロセスごとに、同じ区間の private の底の後半の窓の傾きを出し、`reference=yes` を付ける。判定には使わない。
- **判定**（4.1〜4.3）: 量は private の毎分の底。窓は `judge_perf` の `CONVERGENCE_WINDOW_COUNT`（4）で `split_windows`（個数で等分・毎分 1 点なので時間の等分とほぼ一致）。後半の窓（`CONVERGENCE_SLOPE_WINDOW_FROM` 以降）の回帰の傾きと、末尾の窓の平均 − 中間の窓（`CONVERGENCE_MIDDLE_WINDOW_INDEX`）の平均を上限と比べ、ともに以下なら `settled`、どちらか超えれば `rising`。
  - 上限は 1 日あたりの増え `MEM_PLATEAU_BUDGET_MB_PER_DAY = 14.4` から決める。傾きの上限 = 14.4 / 1440 = 0.010 MB/分。差の上限 = 0.010 MB/分 × 中間の窓の中心と末尾の窓の中心の間の分（走りごとに窓の時刻から求める・60 分の走りで約 29 分 → 約 0.29 MB）。
  - 必要な長さ: `required_sec = PROFILE_MIN_SPAN_SEC.get(profile, LONG_RUN_MIN_SPAN_SEC)`。`steady_sec`（定常の areka の採取の最初から最後まで）が `LONG_RUN_MIN_SPAN_SEC` 未満で、水準が `long`・`hour` でなければ適用外（`verdict=-`・`reason=short_run`）。`steady_sec < required_sec` なら `inconclusive`・`reason=steady_below_required`（2.5 の内訳の側）。使える区間が `CONVERGENCE_MIN_SAMPLES_PER_WINDOW × CONVERGENCE_WINDOW_COUNT`（12）未満なら `inconclusive`・`reason=too_few_floors`。傾きが出せなければ `inconclusive`・`reason=slope_undefined`。
- **頭打ちの水準と時刻**（4.4）: `settled` のときだけ。水準 = 末尾の窓の底の平均（MB）。時刻 = それ以後のすべての使える区間の底が「水準 − 差の上限」以上になる最初の区間の名前（起動からの分）。
- 終了コードは判定で変えない（判定が `rising` でも 0）。judge の総合判定にも入らない（4.5）。`procs.csv` が無ければ `mem unavailable=no_procs_csv` の 1 行、定常に areka の行が無ければ `mem unavailable=no_areka_rows_in_steady_window` の 1 行だけを出す。

**Dependencies**
- Inbound: `idle-breakdown.py` の `breakdown_lines` — `RunLog`・run-meta・`procs.csv` の行・`launch`・`steady_from` を渡す（P0）
- Outbound: `judge_perf` — 窓・傾き・長さの定数・発話の印の読み（P0）
- External: なし

**Contracts**: Service [x]

##### Service Interface
```python
from datetime import datetime
from types import ModuleType
from typing import Literal

Verdict = Literal["settled", "rising", "inconclusive", "-"]

MEM_PLATEAU_BUDGET_MB_PER_DAY: float = 14.4
MEM_FLOOR_BIN_SEC: int = 60
MEM_FLOOR_MIN_SAMPLES: int = 2
MEM_TALK_MARKER: str = "steady_talk"

def memory_lines(
    judge_perf: ModuleType,
    talks: list[tuple[datetime, str]],
    meta: dict[str, str],
    procs: list[dict[str, str]] | None,
    launch: datetime,
    steady_from: datetime,
) -> list[str]: ...
```
- Preconditions: `procs` の各行は `idle-breakdown.read_procs` が `_at` を付けたもの。`talks` は `run.log` の発話の印の全部（始まりと終わり）。
- Postconditions: 返す行はどれも `mem ` で始まる ASCII の `key=value` の並び。1 行に同じ欄の名前は 2 度出ない。値の無い所は `NA = "-"`。
- Invariants: 既存の内訳の行に依らない（読みも書きもしない）。同じ入力から同じ行を返す。

**出力の行の形**（この順で、使う物だけを出す）
```text
mem floors basis=private_min_per_min unit=mb values=<分>:<MB>,<分>:<MB>,...
mem halves split=time private_first_mb_per_min=<x> private_second_mb_per_min=<x> ws_first_mb_per_min=<x> ws_second_mb_per_min=<x>
mem talks marker=steady_talk steady_count=<n|-> latter_count=<n|-> per_talk_kb=<x|-> basis=latter_windows reason=<-|no_talk_events|no_talks_in_latter>
mem ws_minus_private start_mb=<x> end_mb=<x>
mem companion=<名前> private_latter_slope_mb_per_min=<x> reference=yes
mem verdict=<settled|rising|inconclusive|-> quantity=private_floor_per_min windows=4 slope_windows=3-4 middle_window=2 latter_slope_mb_per_min=<x> slope_max_mb_per_min=0.010 tail_mean_mb=<x> middle_mean_mb=<x> diff_mb=<x> diff_max_mb=<x> budget_mb_per_day=14.4 steady_sec=<x> required_sec=<x> reason=<-|short_run|steady_below_required|too_few_floors|slope_undefined>
mem plateau level_mb=<x> at_min=<分>
```
- 桁: MB は小数 3 桁、傾きは小数 4 桁（上限 0.010 との比べが読めるように）、KB は小数 1 桁、秒は整数。

**Implementation Notes**
- Integration: `idle-breakdown.py` は 633 行 → 約 645 行。`idle_memory.py` は約 250 行の見込み。docstring の「判定はしない」を「CPU の区分は判定しない。private の頭打ちだけは `mem verdict` で出す（judge の総合判定と終了コードには入らない）」に書き換える。
- Validation: `idle_memory_selftest.py` が合成の走りのフォルダ（`run.log`・`cpu.csv`・`procs.csv`・`run-meta.txt`）を `perf_selftest_common.work_dir` の下に作り、`main(["run", dir])` の `mem` の行を比べる。件: ⑴ `hour` 平坦（±0.05 MB のぶれ）→ `settled` と水準・時刻 ⑵ `hour` で 0.05 MB/分 → `rising` ⑶ `hour` で 40 分 → `inconclusive`・`steady_below_required` ⑷ `long` 25 分で後半 0.064 MB/分 → `rising`（4.2 の例） ⑸ 後半の窓に steady_talk N 回 → `per_talk_kb` の手で検算した値 ⑹ 発話の印なし → `-`・`no_talk_events` ⑺ トーク直後に +1.5 MB・20 秒の段を 60 秒ごとに入れても毎分の底と判定が変わらない（15 秒ごとの採取の 4 点のうち段に乗るのは 2 点まで） ⑻ SSP の private が増えても判定は変わらず `companion=ssp` の行にだけ出る ⑼ 前半と後半を時間で分ける（欠けた区間があっても中点で分ける）。既存の `expected_marks_on.txt`（短い走り → `verdict=-`・`reason=short_run`）と `expected_other_zero.txt`（`mem unavailable=no_procs_csv`）には末尾に行を足すだけ。
- Risks: 25 分の走りでは後半の窓が約 12 点で、底のぶれ（残差の標準偏差 約 0.055 MB）から傾きの 3σ が約 0.014 MB/分になり上限 0.010 に届く。25 分の判定は参考に留め、判定に使う走りは 1 時間（後半約 29 点・3σ 約 0.004 MB/分）とする（5.6）。

### 手順と記録

#### MeasurementProcedure

| Field | Detail |
|-------|--------|
| Intent | 本 spec のすべての待機の走りを同じ条件・同じ置き場・同じ前の確かめで取る |
| Requirements | 1.1〜1.6, 7.5 |

**Responsibilities & Constraints**
- 条件（1.1）: release 版を `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で組む（25 分の走り memlong-1 の実行体と同じ組み方・PDB が出る・`Cargo.toml` に触らない）。同梱の emo2（`nar-sample-path` の検体）。SSP は動かさず `-Companions` を付けない。カーソルの退避は道具が行う。印は既定 OFF（`-RustLogExtra` を付けない）。
- 比べ（1.2）: 比べるのは同じ条件の走り同士だけ。条件が違う走り（25 分と 60 分・静寂の確認の有無・ビルドの違い）を並べるときは、`record.md` の条件の表に違いを書く。
- 机と静寂（1.3）: 排他テストの机を取らない。`-Profile hour` を静寂の引数なしで回す。ほかのセッションと時間を合わせず、伝言も帯も要らない。ほかの作業と並走で回す。測りに使う pid は起こした areka のもので、ほかの areka のプロセスは混ざらない。
- 置き場（1.4）: `-OutDir` は `<worktree>\target\perf\idle-memory-growth\<run>`。ヒープの記録の ETL・記号の控えも同じ下。
- 記録（1.5）: run-meta の既存の欄（`build`・`git_head`・`exe_sha256`・`companions`・`precheck`・`profile`・`env_smoke_exit_ms`・`out_dir`）をそのまま使い、`record.md` の条件の表に写す。
- 前の確かめ（1.6）: 実行体と検体の根が `target\` の下に在る。`-Companions` が無いので run-meta の `precheck` は `ok`。通らなければ始めず、理由と時刻を `record.md` に書く。
- 開発者に渡すコマンドは絶対パスで、どのディレクトリからでも動く形にする。

**Contracts**: Batch [x]（HourProfileRunner の Batch Contract を使う）

**Implementation Notes**
- Integration: README に新しい節「待機の private ヒープの読み方とヒープの記録」を足し、走りのコマンド・前の確かめ・`mem` の行の読み方・判定の基準を書く。§3 の水準の表に `hour` の行を足す。
- Risks: 並走する別の重い作業で areka の走りが遅れうる。private の読みには効かないので走り直しは要らない。

#### RunRecord

| Field | Detail |
|-------|--------|
| Intent | 結論の根拠になる数を spec のフォルダだけで読めるように残し、閉じ方を決める |
| Requirements | 5.1〜5.6, 6.1, 6.6, 6.7, 6.8, 7.5, 7.6 |

**Responsibilities & Constraints**
- 走りのフォルダ（5.1）: `results/<run>/` に `breakdown.txt`（`mem floors` に毎分の底の並びがある）・`judge.txt`・`run-meta.txt`・`procs.csv` を写す。`run.log` は `target\` に置いたまま（大きく、根拠の数は `breakdown.txt` にある）。
- 25 分の数え直し（5.2）: memlong-1 の生の採取（`run.log`・`procs.csv`・`cpu.csv`・`run-meta.txt`）を作業場の `target\perf\idle-memory-growth\memlong-1-recount\` へ写し、新しい読みで `run` を回して `results/memlong-1-recount/` に `breakdown.txt` と `procs.csv` を残す。`record.md` には、⑴ 要件の「いま何が起きているか」の数え直した数（毎分の底・前半と後半の傾き・トークあたり約 22 KB）と、⑵ 新しい読みの 25 分の数と、⑶ 1 時間の数を同じ表に並べる。⑵ と ⑶ は同じ定義、⑴ は窓の取り方が違うことを表に書く。生の採取が消えていたら ⑴ だけを並べ、消えていたことを書く。
- 閉じ方: 頭打ち（5.3）→ 水準・時刻・閉じてよい根拠を書いて直さず閉じる。増え続ける（5.4）→ 上限の無い溜まりを全部直して決定論テストが緑、かつ直しの後の 1 時間の走りが頭打ちか、上限を超える分が上限のある集まりの増えで数として説明がつく。直しの前の走りで、溜まりが上限のある集まりだけと分かったときも同じ説明で閉じる（流れの ClosedBounded）。判定不能（5.5）→ 理由を書き、取り除いて同じ条件で走り直す。
- 説明がつくの判定（5.4・7.5・7.6）: `残りの傾き = 後半の窓の傾き − Σ(集まりのトークあたりの増え[KB] × 後半の窓のトーク数 ÷ 後半の窓の分 ÷ 1024)` が傾きの上限（0.010 MB/分）以下なら「説明がつく」。後半の窓の傾きとトーク数は `mem verdict`／`mem talks` の行から、集まりのトークあたりの増えは `heap-top.txt` の経路ごとの残り・`[mem]` 行の長さ × 1 件の大きさ・決定論テストで測った増えのどれかから取る。`record.md` の分けの表に、集まりごとのトークあたりの増えとその出どころ、残りの傾きの計算を並べる。判定に使う走りは前 1 本・後 1 本（5.6）。
- 分け（6.7）: 見つけた溜まりを表にする。欄: 置き場（crate・ファイル・型）・積む所・捨てる所・上限（件数）・1 件の大きさ・上限に届くまでの時間・上限での大きさ（MB）・トークあたりの増え・分け（上限の無い／上限のある）・根拠（`heap-top.txt` の経路・`[mem]` 行の値・読んだコード）。上限での大きさが利用者の機械に大きすぎる（目安: 上限での大きさが走りの private の底の 10% を超える）なら `/kiro-discovery` で起票する。
- 外の元（6.6）: 増えの元が areka の持つ集まりに現れない（ヒープの記録の残りが OS・ドライバ・合成の基盤の経路にある）と分かれば、数え上げの結果と除いた候補を表に残し、直さずに閉じる。areka の側で手の打てる件が残れば `/kiro-discovery` で起票する。
- 一時的な段（6.8）: 正体が分かれば（例: 合成の控えの 1 項 約 0.8 MB）`record.md` に書く。直さない。
- 直しの後（7.5・7.6）: `hour-after-1` を直しの前の走りと同じ表に並べる。頭打ちにならず説明もつかなければ原因の調べへ戻る。

**Contracts**: State [x]

##### State Management
- State model: `record.md` の節＝条件の表・数の比べの表・原因（分けの表・除いた候補・一時的な段）・直しと確かめ・閉じ方の根拠。
- Persistence & consistency: 数は `results/<run>/` のファイルから写し、写した元のファイル名を並べる。手で数え直した数は「手で数えた」と書く。
- Concurrency strategy: 書くのは本 spec のセッションだけ。

### 原因の調べ

#### HeapTraceProcedure

| Field | Detail |
|-------|--------|
| Intent | 製品のコードを変えずに、確保した経路ごとの残りで溜まる物の当たりをつける |
| Requirements | 6.1, 6.2, 6.8 |

**Responsibilities & Constraints**
- 判定に使わない調べの走り（`heap-1`）。条件は MeasurementProcedure と同じ。ヒープの記録は確保ごとに経路を取るので、CPU と private の数は判定に使わない。
- 手順（README の新しい節に絶対パスで書く）:
  1. `hour` の走りを始め、定常に入って 10 分たったら areka の PID を控える。
  2. 昇格した端末で `xperf -on PROC_THREAD+LOADER -start AreKaHeap -heap -Pids <pid> -stackwalk HeapAlloc+HeapRealloc -BufferSize 1024 -MinBuffers 128 -MaxBuffers 1024 -f <worktree>\target\perf\idle-memory-growth\heap-1\heap.etl`。
  3. 20 分たったら、`steady_talk_done` の約 30 秒後（トーク直後の段が戻った後）に `xperf -stop AreKaHeap -stop -d <…>\heap-1\merged.etl`。
  4. `_NT_SYMBOL_PATH` に実行体の置き場（`areka.pdb`）を入れ、`xperf -i <…>\merged.etl -symbols -o <…>\heap-1\heap-stacks.txt -a heap -pid <pid> -stacks so` で残りの大きい経路順に並べる。
  5. 上位の経路を読み、型・集まり・経路に当てる。経路ごとの残りの大きさと件数を、記録の間のトーク数（同じ走りの `run.log` の `steady_talk`）で割ってトークあたりにする。上位 20 経路を `results/heap-1/heap-top.txt`（ASCII）に写す。
- 昇格が要る操作（2 と 3）は、昇格した端末が無ければ開発者に絶対パスのコマンドで頼む。旗と引数の細部（バッファの大きさ・`-stackwalk` の語）は実装の段に `xperf -help` で確かめて README に書く。
- 当てられないとき: 経路が bevy の内部（`Messages::write`・`Vec` の伸び）で止まり、どの部品の記録かを指せない、または経路が散って 1 つの集まりに当たらないときに MemDiag へ進む。

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger: 直しの前の 1 時間の走りが `rising`。
- Input / validation: PDB の在る release の実行体（`-BinDir`）。`heap-stacks.txt` に `areka.exe!` のフレームが 1 本も無ければ記号が解けていないので、やり直す（黙って続けない）。
- Output / destination: `target\…\heap-1\`（ETL・全体の出力）と `results/heap-1/heap-top.txt`（上位 20 経路・ASCII）。
- Idempotency & recovery: 失敗したら `xperf -stop AreKaHeap` と `xperf -stop` で記録を止めてから同じ手順で取り直す。

**Implementation Notes**
- Integration: 新しい道具の script は作らない（一度きりの調べ。手順とコマンドを README に書く）。
- Risks: ETL が大きくなりうる（`target\` の下に置く）。ヒープの記録は確保の振る舞いを少し変えうるので、ここでの増えの大きさは目安で、決め手は決定論テストと直しの後の 1 時間の走り。

#### MemDiag

| Field | Detail |
|-------|--------|
| Intent | ヒープの記録で指せない ECS の中の記録の長さを、既定 OFF で 60 秒ごとに 1 行出す |
| Requirements | 6.1, 6.2, 6.3, 6.4 |

**Responsibilities & Constraints**
- 作るのは HeapTraceProcedure で当てられないときだけ（6.2）。作ったら本 spec の後も既定 OFF のまま残す（6.3）。
- 置き場は `crates/wintf/src/ecs/world/mem_diag.rs`（新）。`EcsWorld` に欄 `mem_diag: mem_diag::MemDiag` を足し、`try_tick_world` の末尾（`tick_diag` の集計の後）で `if mem_diag::is_enabled() { self.mem_diag.maybe_emit(&self.world, Instant::now()) }` を 1 度呼ぶ。`is_enabled` は `tracing::enabled!(target: MEM_TARGET, Level::DEBUG)`。消えているときは数えず、時刻も取らず、行も組まない（待機の CPU と記録の量を変えない）。
- 区分の名前（target）は `wintf::mem`、点け方は `RUST_LOG` に `wintf::mem=debug` を足す。間隔は `MEM_DIAG_WINDOW_MS = 60_000`（毎分の底と同じ刻み）。最初の行は点いてから 60 秒後。
- 数える物（どれも bevy_ecs 0.19.1 の公開の口で読める）: 実体の数（`World::entities().len()`）・アーキタイプの数（`World::archetypes().len()`）・除去の記録の総数（`World::removed_components().iter()` の各 `Messages::len()` の和）・記録を持つ部品の種類の数・最も長い部品の記録の長さとその部品の名前（`World::components()` から引き、空白と `<>,` は `_` に替える）。
- 既存の行（`[tick]`・`[cost]`・`perf(...)`）の形は変えない（6.4）。1 行に同じ欄の名前は 2 度出さない。windows の型を書かない（後のウェーブの `windows-rs-migration` と重ならない）。
- 触るファイルは wintf の `ecs/world/` の中だけで、同じウェーブのほかの 3 本の触るファイルにも約束 ⑷ の禁じたファイル（本体の `main.rs`・kanade・areka-mcp・areka-session・wintf の `Send`／`Sync` のファイル）にも当たらない。

**Contracts**: Event [x]

##### Event Contract
- Published events: `DEBUG wintf::mem: [mem] kind=window t_ms=<窓の長さ> entities=<n> archetypes=<n> removed_total=<n> removed_kinds=<n> removed_max=<n> removed_max_component=<名前>`
- Subscribed events: なし（tick の末尾で World を読むだけ）。
- Ordering / delivery guarantees: 窓が閉じた tick で 1 本。tick が省かれている間は出ない（次に回った tick で窓を閉じる）。

**Implementation Notes**
- Integration: `mod.rs` は 705 行 → 約 712 行。
- Validation: `mem_diag_tests.rs`（兄弟・`log-capture-kit` で捕まえる）: ⑴ 消えているとき `maybe_emit` を呼ばない形で行が 0 本（対照の行は出る）⑵ 点いていて 60 秒たったとき 1 本・欄がそろう ⑶ 部品を足して外すと `removed_total` が増える。
- Risks: 点いているときだけ 60 秒に 1 度 World を走査する。部品の種類は数十で、待機の CPU には効かない。

#### ReproTest

| Field | Detail |
|-------|--------|
| Intent | 特定した上限の無い溜まりを、トークの繰り返しで決定論的に再現する |
| Requirements | 6.5, 7.2 |

**Responsibilities & Constraints**
- 形: 特定した溜まりを積む経路（トーク 1 回で作り直す実体や記録）を、実時間・実機・SSP に頼らずに N 回繰り返し、溜まる集まりの長さ（容量でなく長さ）が「2 回目の後」と「K 回目の後」で同じ上限の内にあることを assert する。直しが無ければ長さが繰り返しの回数に比例して増えて赤、直しが入れば緑になる。`#[global_allocator]` の差し替えは使わない（プロセス全体を汚すため・既存の前例どおり）。
- 置き場: 特定した集まりを持つ crate の、その集まりのファイルの兄弟（本番のファイルには `#[cfg(test)] #[path = …] mod …;` の宣言だけ）。
- 最有力の候補（bevy の除去の記録）のときの形: `crates/wintf/src/ecs/world/world_removed_messages_tests.rs`。`EcsWorld::new()` の上で、トーク 1 回で文字の行の節を作り直すのと同じく「部品を持つ実体を作る → `try_tick_world` → 消す → `try_tick_world`」を 1 回のトークとして K 回（例 200）繰り返し、`world().removed_components().iter()` の長さの和が 2 回目の後の値の定数倍の内（直しの後は tick 2 回分のバッファの内）であることを assert する。
- 赤の確かめ: 原因の調べの段でテストを書き、直しの無い状態で赤になることを確かめて、その出力（2 回目の後の長さ・K 回目の後の長さ・上限）を `record.md` に写してコミットする。テストのファイルは枝にコミットせず、直しの段で直しと同じコミットに入れて緑にする（枝の上の `cargo test` を常に緑に保つ）。

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger: `cargo test -p <crate>`（全体テストに入る常時のテスト）。
- Input / validation: 繰り返しの回数 K は定数。赤のときは、2 回目の後の長さ・K 回目の後の長さ・上限を assert の文に出す。
- Output / destination: テストの結果。赤の出力は `record.md`。
- Idempotency & recovery: World を毎回作るので並列に走っても互いに触らない。

**Implementation Notes**
- Risks: 原因の調べの段から直しの段まで、テストのファイルは作業場にだけ在る。直しの段の始めに、`main` の取り込みの後でもう一度赤になることを確かめてから直す。

#### RootFix

| Field | Detail |
|-------|--------|
| Intent | 特定した上限の無い溜まりの元を根本の 1 か所で直す |
| Requirements | 5.4, 7.1〜7.4 |

**Responsibilities & Constraints**
- 始める条件（7.1）: `ghost-call`・`windows-rs-boundary-prep`・`mcp-ssp-catch-up` が `main` に着地し、本 spec の枝に `main` を取り込んだ後。待つのは直しのコードの変更からで、直しの形と確かめる点の検討（FixPlan）は待たずに行う。直す所がそのとき並走しているほかの spec の触るファイルに当たるなら、その spec の着地を待つ（7.3）。
- 直しの置き場は調べで決まる。1 フレーム遅らせる直しは取らない。利用者に見える動き（台本の再生・表示・記録の行の形）を変えない（7.4）。
- **最有力の候補（bevy の除去の記録）のときの直しの形**:
  - `EcsWorld::try_tick_world` の末尾（13 本のスケジュールの後）で `self.world.clear_trackers()` を 1 度呼ぶ。除去の記録は 2 tick の 2 重のバッファになり、毎回すべてのスケジュールを回す tick の中で読む系は取りこぼさない。tick の門が省いた回は呼ばれないので、省いている間に積んだ記録も次に回った tick で読める。
  - 直しの前に確かめる点（設計で先に決める）: ⑴ `RemovedComponents` を読む系の全部が毎回の tick で走るか（`run_if(wuc_ready)` の付いた系 `visual_resource_management_system`・`deferred_surface_creation_system` は除去の記録を読まないと設計の検証で確かめた。直しの段では、`main` の取り込みの後に読み手の一覧が増えていないかを grep で確かめ直す）。読み手は wintf の `tree_system.rs`・`clip_sync.rs`・`surface.rs`・`visual_sync.rs`・`visual/systems.rs`・`arrangement_systems.rs`・`taffy_systems.rs`・`window_registry.rs` と、areka-session の `ghost_session_scope_rect.rs`。⑵ `clear_trackers` は World の `last_change_tick` も進める。系の外から World を直に引いて `Changed`／`Added` を読む所が無いことを確かめる（見つけた `window_band.rs` の `Added<WindowHandle>` の問い合わせは排他の系 `apply_window_band` の中で、系ごとの時刻で読まれる。`read_change_tick` を使う 2 か所は自分で控えた時刻と比べる）。⑶ `wintf/src/runtime/mod.rs` の「どこでも呼ばない」と書く doc を直す。
  - bevy_ecs 0.19.1 には除去の記録だけを捨てる公開の口が無い（`removed_components` の欄は `pub(crate)`）ので、`clear_trackers` を使う。外部の crate はフォークも `[patch]` もしない。
- 上限のある集まり（記録の履歴の Script の列・字の幅の控え）は直しの的にしない（6.7）。

**Contracts**: State [x]

##### State Management
- State model: 直しの前後で、特定した集まりの長さが繰り返しの回数に比例する → 定数の内に収まる。
- Persistence & consistency: 直しはコミット 1 つにまとめ、決定論テストの赤 → 緑と、直しの後の 1 時間の走りを `record.md` に並べる。
- Concurrency strategy: 直しの段では wintf の `ecs/world/mod.rs` を触る spec が並走していないことを確かめてから入れる。

## Data Models

### Domain Model
- **走り**（run）: 1 つの `-OutDir`。条件（run-meta）・採取（`procs.csv`・`run.log`・`cpu.csv`）・読み（`breakdown.txt`）・判定（`judge.txt`）を持つ。判定に使う走りは直しの前 1 本・後 1 本。
- **毎分の底**（MinuteFloor）: 区間の名前（起動からの分）・区間の始まり・private の底（MB または無し）・WorkingSet の底・WS − private の平均。
- **頭打ちの判定**（PlateauVerdict）: 3 値と適用外・使った量・窓・上限・理由。`settled` のときだけ水準と時刻。
- **溜まり**（Accumulation）: 置き場・積む所・捨てる所・上限・1 件の大きさ・分け（上限の無い／上限のある）・根拠。

### Logical Data Model
- 不変条件: 毎分の底は定常の区間だけ。判定の窓の数と分け方は `judge-perf.py` の定数と同じ。`mem` の行は既存の行の後にだけ現れる。
- 記録の置き場: `results/<run>/` の 4 ファイルと `record.md`。数の出どころのファイル名を `record.md` に並べる。

## Error Handling

### Error Strategy
- 判定に足りない走りは黙って通さず判定不能にし、理由を行に出す（`steady_below_required`・`too_few_floors`・`slope_undefined`）。数えられないトークは `-` と理由（`no_talk_events`）で、0 や推定で埋めない。
- 必須の記録が無いときの終了コードは内訳の道具・判定の道具とも今のまま（内訳 3／4、judge 2／3）。private の判定は終了コードを変えない。

### Error Categories and Responses
- 引数の誤り: 知らない `-Profile` → 測りの道具 3、judge 2（今のまま）。
- データ不足: `procs.csv` が無い → `mem unavailable=no_procs_csv`。途中で切れた `hour` → judge の ⑷b 判定不能（終了 2）と `mem verdict=inconclusive`。
- 走りの前の確かめの失敗: 根が無いときは手順で止め、`record.md` に理由を書く。
- 調べの失敗: 記号が解けない（`areka.exe!` が 0 本）→ やり直す。昇格が無い → 開発者に頼む。

### Monitoring
- `[mem]` 行（既定 OFF・target `wintf::mem`）。点けるのは原因の調べの走りだけで、判定に使う走りでは点けない（記録の量を変えないため）。

## Testing Strategy

- **単体（Python・自己試験）**
  - `idle_memory_selftest.py`: PrivateHeapReading の ⑴〜⑼（頭打ち・増え続ける・切れた `hour`・25 分の後半 0.064 MB/分が `rising`・トークあたりの検算・印なし・トーク直後の段が底を動かさない・相手のプロセスは参考だけ・時間の中点で分ける）。
  - 既存の `expected_marks_on.txt`・`expected_other_zero.txt` の既存の行が 1 文字も変わらず、末尾に `mem` の行が足されるだけであること（`idle_breakdown_selftest.py` の丸ごとの比べで固定）。
  - judge の `case_L6`（`hour` で 1,320 秒 → 2）・`case_L7`（`hour` で 3,420 秒・平坦 → 0）と、既存の `L1`〜`L5`・`M1`・`M2` の終了コードが変わらないこと。
- **単体（PowerShell・自己試験）**
  - `-Profile hour -DryRun` の run-meta の 3 つの欄。
  - 静寂の引数なしで `hour` は関門を越え（`-Build bogus` で 3）、`short` は関門で止まる（2）。
- **単体（Rust）**
  - `mem_diag_tests.rs`: 消えているとき 0 本・点いて 60 秒で 1 本と欄・除去で `removed_total` が増える（MemDiag を作るときだけ）。
  - ReproTest: トークの繰り返し K 回で溜まりの長さが 2 回目の後の上限の内（直しの無い状態で赤・直しで緑）。
- **実機の走り（判定に使う 2 本と調べ）**
  - 25 分の数え直し: memlong-1 で `mem verdict=rising`（後半の傾き 約 0.05 MB/分 > 0.010）になり、要件の数と並べられる。
  - 直しの前の 1 時間の走り: 判定と数を `record.md` へ。
  - ヒープの記録（増え続けるときだけ）: 上位の経路を溜まりの表へ。
  - 直しの後の 1 時間の走り: 頭打ち、または上限を超える分が上限のある集まりで説明がつく。

## Performance & Scalability

- 判定の目安: 傾きの上限 0.010 MB/分（1 日 14.4 MB）。60 分の走りでは底のぶれ（memlong-1 の後半の残差 約 0.055 MB）による傾きの 3σ は約 0.004 MB/分で、上限はぶれの外にある。差の上限は 60 分の走りで約 0.29 MB に対し、差のぶれは約 0.02 MB。
- `[mem]` 行は既定 OFF で、消えているときは tick ごとに `tracing::enabled!` を 1 度引くだけ。
- 直し（`clear_trackers`）は tick ごとに部品の種類の数だけのバッファを入れ替える。待機の CPU への効きは無視できる大きさで、直しの後の 1 時間の走りの judge の数で確かめる（参考）。

## 実装で設計から変わった所

- `[mem]` 行に `removed_max_id`（最も長い記録の部品の番号）を足した。release では bevy が部品の名前を伏せ字にするので、名前は wintf の機能 `mem-names`（`bevy_ecs/debug` を点ける）を付けて組んだときだけ出る。番号はいつも出る。既定の組み方は変えない。
- ヒープの記録は手で xperf を打つ代わりに `tools/perf/heap-trace.ps1` で 1 コマンドにした（調べの走りの水準 `probe`・36 分）。昇格した端末を用意しなくても取れるように、仲介役（`tools/perf/heap-trace-broker.ps1`・管理者だけが書ける置き場へ写してタスクスケジューラに一度登録する `heap-trace-broker-install.ps1`）を足し、`heap-trace.ps1 -Broker` で使う。仲介役が起こす xperf の引数は決まっていて、依頼（pid が areka か・出力先が作業場の `target\perf\` の下か）を先に検査する。仲介役の経路ではカーネルの記録に `VIRT_ALLOC`（呼出スタックつき）を足し、VirtualAlloc の残りも読めるようにした。spec を閉じるときに `heap-trace-broker-install.ps1 -Uninstall` で外す。
- 直しの検討で、装置を失っている間に外した配置が復帰の後に当たり直さないことを固定するテストを `crates/wintf/src/ecs/graphics/systems/clip_sync_tests.rs` に足し、`world_tick_gate_tests.rs` の「どこでも呼ばない」と書く doc を事実に合わせた（5.2 の確かめる点 ⑶）。
- `results/` には File Structure Plan の 4 つの走りのほかに、調べの走り `memdiag-1`・`heap-2`・`heap-3` と、直しの後の足しの走り `hour-after-2` を置いた。範囲の外の 3 件を `/kiro-discovery` で起票し、brief 3 本（`log-history-byte-cap`・`dwrite-metrics-cache-cap`・`idle-alloc-churn`）と `roadmap.md` の行を足した。
- 直しの後の 1 時間の走りが閉じる条件に届かなかったので、2 周目の調べ（タスク 7.3・7.4）を足した。7.3 は直しの入った実行体で仲介役つきの記録 `heap-3` を取り、残る増えの元を当てる。7.4 は areka の側の上限の無い溜まりが当たったときだけ直す。

## Supporting References

- 設計の段の調べ（bevy_ecs 0.19.1 の除去の記録の口・`clear_trackers` の中身・PDB・xperf のヒープの記録・memlong-1 の毎分の底のぶれ）の根拠は `research.md` の「10. 設計の段の調べ」にある。
