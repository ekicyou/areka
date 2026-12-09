# 設計: idle-talk-growth

## Overview

**目的**: 待機の areka でゴーストがトークするたびに残り、private の底を伸ばし続ける物を、確保の場所と寿命で持ち主へ帰し、解放か使い回しの仕組みが無い物を作りで取り除く。そのために、起動から判定まで 15 分以内でトーク 1 回あたりに残る量と残る段を出す「測りの仕掛け」を先に作り、檻の届かない 7 つの道に確保を数える檻を足す。

**使う人**: ゴーストを何日も出したままにする利用者（トークを重ねてもメモリが残らない）と、増えの元を直す開発者（直しの効きを 1 回の短い走りで確かめ、直した道を決定論テストで固定する）。

**変えること**: 本番のコードで変えるのは、帰属で「解放か使い回しの仕組みが無い」と分かった物の持ち主だけ。持ち主はまだ分かっていないので、この設計は持ち主を決めない。決めるのは調べ（要件 2）の記録で、設計は「測りの仕掛け」「檻」「調べと直しの手順と時刻」「直しを入れる枠（FixSlot）」までを定める。

> **終了時刻は 2026-12-10 18:30（日本時間）**。この時刻に開発者が結果を確かめて完了を承認する。設計は、この時刻から逆算した打ち切りと最後の判定の起動時刻（「時刻の計画」）を含む。

### Goals

- 起動から判定まで 15 分以内に、温めの後のトーク数・トーク 1 回あたりに残る量・トークによらない 1 分あたりの増え・残る段の数を ASCII の数行で出す測りの仕掛け（`talk-rig.ps1` と `talk_rig.py`）。
- 檻の届かない 7 つの道の残骸 0・高水位・較正を、`crates/areka/src/runtime_tests/` の兄弟のファイルで数として固定する。
- 直す前の既定の窓の 7 段と、トークごとに残る塊を、持ち主・確保の場所・寿命・回収の仕組みで記録に書く。
- 直しの後の実行体で、既定の窓のヒープの記録の `areka_steps=0` と、1 時間の走りの `mem verdict=settled`。届かないときは時刻までに重点改修項目を書いて閉じる。

### Non-Goals

- `mem verdict` の式と上限・`heap-map.py` の帰し方の変更（読みの口を足すだけ）。
- 上限まで伸びてその後は使い回される控えと、定期的に回収される物の直し（例: `bevy_ecs` 0.19.1 の `local_free`・MCP の記録の履歴）。
- 外の crate の改変、クレートの依存の追加、`Cargo.toml`・`Cargo.lock` の変更。
- 待機の CPU の改善。本番の emo2 のトークの間隔の既定の変更。
- 待機の毎フレームの確保 0（上流が固定済み。緑のままを確かめるだけ）。

## Boundary Commitments

### This Spec Owns

- **測りの仕掛け**: 新しい起こし役 `tools/perf/talk-rig.ps1`、新しい読み `tools/perf/talk_rig.py` とその自己較正 `tools/perf/talk_rig_selftest.py`。検体の写し（`target\` の下）の作り方と、トークの間隔の書き換え。
- **既存の道具への口**（既定の振る舞いは変えない）: `invoke-perf-run.ps1` の走りの長さ `rig`、`heap-trace.ps1` の `-Profile`・`-BinDir`・`-NoStack`、`heap-trace-broker.ps1` の依頼の `stack` の欄、`heap-map.py`／`heap_map.py` の `--no-stack`、`tools/perf/README.md` の測りの仕掛けの節。
- **檻**: `crates/areka/src/runtime_tests/` の、トークの檻の支え（`alloc_talk_test_support.rs`）・SHIORI を通る道の檻・そのほかの道の檻（新しい兄弟のファイル）と、それを結ぶ `spine.rs` の `#[path]` の行と起動口。
- **直し**: 帰属で決まった持ち主のファイルの、解放か使い回しの仕組みを持たせる直し（FixSlot）と、その道を固定する試験。
- **調べの記録**: `.kiro/specs/idle-talk-growth/results/`（`record.md` と走りごとのフォルダ）。

### Out of Boundary

- `idle_memory.py`・`judge-perf.py` の判定の式と上限、`heap_map.py` の段と帰し方の規則（`--no-stack` は Stack の要求を外すだけで、帰し方は変えない）。
- `alloc-count-kit` の中身（受け手を包む形で使うだけ）。
- 既存の檻（`alloc_idle_tests.rs` と `alloc_talk_tests.rs` の 4 本）の数と主張。
- 同じウェーブ C39 のほかの spec の触るファイル。とくに `text-reveal-fade` の `crates/areka-emo-text/src/` の `state.rs`・`actor.rs`・`actor_box.rs`・`actor_present.rs`・`actor_frame_whole.rs`・`viewbox_diff.rs`・`viewbox_draw.rs`・`viewbox_draw_nodes.rs`・`viewbox_draw_record.rs`・`lib.rs` と、emo-text の新しいファイル。帰属がここを指したら直さずに申し送る。
- `log_history.rs` の上限（`log-history-byte-cap`）・字の幅の控えの上限（`dwrite-metrics-cache-cap`）。
- 仲介役の入れ直し・有効化・外す操作（管理者の権限。開発者が打つ）。

### Allowed Dependencies

- 外のクレートは足さない。檻が使うのは `areka` の既存の dev 依存（`alloc-count-kit`）と通常の依存（`areka-shiori-client`・`areka-kanade`・`areka-runtime`・`areka-session` ほか）だけ。
- 道具は Python 3.11 の標準ライブラリ・pwsh 7・xperf（Windows Performance Toolkit）だけ。仲介役は Windows PowerShell 5.1 と ASCII のまま。
- 依存の向き: `talk-rig.ps1` → `invoke-perf-run.ps1`・`heap-trace.ps1`・`heap-map.py`・`talk_rig.py`。`talk_rig.py` → `idle_memory.py`・`idle-breakdown.py`・`judge-perf.py` の既存の関数（読むだけ）。既存の道具は `talk-rig.ps1`・`talk_rig.py` を引かない。
- 檻: 新しい兄弟のファイル → `alloc_talk_test_support.rs` → `spine.rs`（`SpineHarness`）。支えは個々の檻のファイルを引かない。
- 測る実行体は、組むときの環境変数 `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` だけで行の情報を持たせる。`Cargo.toml` の `[profile.release]` は変えない。

### Revalidation Triggers

- `heap-trace-broker.ps1` の依頼の形を変えた → 開発者による仲介役の入れ直し（管理者）が要る。入れ直しまで `-NoStack` は断られる。
- `invoke-perf-run.ps1` の `procs.csv` の欄や、`run.log` のトークの印（`steady_talk`）の綴りが変わる → `talk_rig.py` の自己較正を回し直す。
- `SpineHarness` の起動口・`ShioriBackend` の形が変わる → 支えと 3 つの檻のファイルを確かめ直す。
- 直しが `text-reveal-fade` の着地の後に回る → 相手の着地の後に帰属の記録を引き直す。
- xperf の dumper の書き出しの形が変わる → `heap-map` の自己較正（`--no-stack` の見本を含む）を作り直す。

## Architecture

### Existing Architecture Analysis

- **檻**: `alloc_talk_tests.rs`（735 行）の `TalkRig` は、区切りのトーク（`\e`）で `actor` の区間を止める門・受け手を包む `TalkChannels`・温め・`counted` を持つが、全部が非公開で、トークを `DispatcherMsg::Start` で直に送り、区間の中で SHIORI を呼ばないことを主張する。`SpineHarness::boot_scoped_lane` は `ScriptedShioriBackend` の型を直に取り、偽の SHIORI は呼び出しごとに `RecordedCall` を積む（残骸の檻に使えない）。
- **SHIORI の受信ループ** `run_shiori_loop` は本番と偽で同じで、差し替わるのは `ShioriBackend` だけ。`KanadeMsg::Tick { now }` で `OnSecondChange`（トークが無いときは GET）、`KanadeMsg::Choice` で `OnChoiceSelectEx`／`OnChoiceSelect` の道を通る。偽の境界では `Shiori3Client` の符号化と helper との往復（WM_COPYDATA）は通らない。
- **時間切れ**: 足場の席（`GhostSession::for_test(None, …)`）は kanade への送り口を持たないので、`OnBalloonTimeout` は kanade へ届かない。`for_test(Some(kanade))` で据える必要がある。
- **道具**: `heap-trace.ps1` は走りの長さ（probe 36 分）・実行体（`target\release\areka.exe`）・経路の取り方が固定。仲介役は自分の決めた引数（ヒープは `-stackwalk HeapAlloc+HeapRealloc`）でしか xperf を起こさない。`heap-map.py` は `Stack` が 0 だと終了コード 4。`invoke-perf-run.ps1` の長さは 4 つで、`short` と `long` は静寂の確かめを求める。`idle_memory.py` は 20 分未満を `short_run` にする。
- **前例**: 上流の判定の走りでは、1 時間の走りとヒープの記録が同じ areka に付いた（`heap-14c` と `hour-merged`・pid 35368）。ただし `heap-trace.ps1` の頭書きは「記録は確保の振る舞いを変えうる」としている。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Rig
        TalkRigLauncher --> RigRunProfile
        TalkRigLauncher --> HeapTracePorts
        TalkRigLauncher --> HeapMapNoStack
        TalkRigLauncher --> TalkRigReader
        HeapTracePorts --> BrokerStackOption
    end
    subgraph Cages
        ShioriPathCages --> TalkCageSupport
        TalkWayCages --> TalkCageSupport
        AllocTalkTests --> TalkCageSupport
        TalkCageSupport --> SpineHarness
        TalkCageSupport --> CountingShioriBackend
    end
    subgraph Fixes
        FixSlot
    end
    InvestigationProcedure --> Rig
    InvestigationProcedure --> Cages
    InvestigationProcedure --> FixSlot
    RigRunProfile --> ArekaExe
    FixSlot --> ArekaExe
```

**Architecture Integration**:

- 形: 「測る → 帰す → 檻で固定 → 直す → 測る」の繰り返し（上流と同じ）。繰り返しの確かめは測りの仕掛け（15 分以内）と檻（数秒〜数十秒）で行い、1 時間の走りと既定の窓のヒープの記録は最初の基準と最後の判定だけ。
- 境界: 道具（`tools/perf/`）・檻（`runtime_tests/`）・直し（帰属が決める本番のファイル）の 3 つは互いのファイルに触らない。直しを入れる順と記録は手順（InvestigationProcedure）が持つ。
- 守る型: 道具の終わりの 1 行（`<TOOL> RESULT code=…`）・自己較正（`--selftest`／`-SelfTest`）・`target\` の下だけの出力。檻の受け手を包む形・数の 0 の明示・確保を 1 つ足す較正。
- 新しい部品の理由: 15 分以内の測りに合う長さと読みが無い（`RigRunProfile`・`TalkRigReader`）。経路なしの記録の口が無い（`HeapTracePorts`・`BrokerStackOption`・`HeapMapNoStack`）。SHIORI を通る道を記録の残骸なしに通す偽の境界が無い（`CountingShioriBackend`）。
- steering: 1 ファイル 1,000 行以下、試験は兄弟のファイル、共有の支えは `<stem>_test_support.rs`、コメントに spec・要件の番号を書かない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 道具 | pwsh 7・Python 3.11 標準ライブラリ | 起こし役・読み・自己較正 | 新しい依存なし |
| 記録 | xperf（Windows Performance Toolkit）・仲介役（Windows PowerShell 5.1） | ヒープの記録（経路つき・経路なし） | 仲介役の依頼に `stack` の欄を足す（入れ直しが要る） |
| 檻 | Rust（edition は既存のまま）・`alloc-count-kit`（dev 依存・既存） | 7 つの道の確保の数 | `Cargo.toml` は触らない |
| 測る実行体 | `cargo build -p areka --release`＋`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` | 留め具を関数の名で読む | 本番の組み方は変えない |

## File Structure Plan

### Directory Structure

```
tools/perf/
├── talk-rig.ps1              # 新: 測りの仕掛けの起こし役（検体の写し・トークあり／なしの 2 本・経路なしの記録・読みを 1 コマンドで）
├── talk_rig.py               # 新: 走りのフォルダ 2 つと heap-map の書き出しから、1 回あたり・1 分あたり・段の数を出す読み
└── talk_rig_selftest.py      # 新: 合成の走りのフォルダで期待の数をそのまま再現する自己較正

crates/areka/src/runtime_tests/
├── alloc_talk_test_support.rs   # 新: alloc_talk_tests.rs から移した TalkRig・TalkGate・TalkChannels・Talk・rig と、CountingShioriBackend・SHIORI を通す counted
├── alloc_talk_shiori_tests.rs   # 新: SHIORI を通る 3 つの道（emo2 の実の台本・汎用のトーク・毎秒の往復）の残骸 0・高水位・較正と、符号化の往復
└── alloc_talk_ways_tests.rs     # 新: 選択肢・字の装飾・箱の文字・バルーンの時間切れの残骸 0・高水位・較正

.kiro/specs/idle-talk-growth/results/
├── record.md                 # 調べの記録の正本（走りの一覧・帰属・判定・重点改修項目）
└── <run>/                    # 走りごとの小さな書き出し（ETL と走りの根は target\ の下だけ）
```

- 帰属で 7 つの道の外の道が見つかったとき（3.8）は、同じ形の兄弟 `alloc_talk_found_tests.rs` を足す。
- 確保を数える檻に映らない道を直したとき（3.10）の作る回数の数え口は、直したファイルの既存の数の型（例: `DrawLineStore::creations`→`line_layout_creations` の前例）に足し、試験はそのクレートの既存の兄弟の試験のファイルへ置く。emo-text に新しいファイルは足さない。

### Modified Files

- `crates/areka/src/runtime_tests/alloc_talk_tests.rs` — 支えを `alloc_talk_test_support.rs` へ移し、4 本の試験と `residue`・`after_short_and_after_long` だけを残す。数と主張は変えない。
- `crates/areka/src/runtime_tests/spine.rs` — `#[path]` の行を 3 つ足す。`boot_scoped_lane` の中身を、接続の工場（`ShioriWiring::Custom` に渡す `FnOnce`）を取る `boot_scoped_lane_with` へ移し、今の口はそれを呼ぶだけにする。席を kanade の送り口つきで据える選び（時間切れの檻のため）を起動の引数に足す。
- `tools/perf/invoke-perf-run.ps1` — 長さ `rig`（13 分・静寂の確かめを求めない）を足す。ほかの長さは変えない。
- `tools/perf/heap-trace.ps1` — `-Profile probe|rig`（既定 probe）・`-BinDir`（既定は今の `target\release`）・`-NoStack` を足す。窓の検証は選んだ長さで行う。
- `tools/perf/heap-trace-broker.ps1` — 依頼の `stack`（真偽・既定 真）を足し、偽なら `-stackwalk` を付けずに起こす。自己較正の項を足す。
- `tools/perf/heap-map.py`・`tools/perf/heap_map.py` — `--no-stack` を足す（`Stack` を要る種類から外し、帰し方の列は `(no stack)` のまま数える）。自己較正の見本を 1 つ足す。
- `tools/perf/README.md` — 測りの仕掛けの節を 1 つ足す（使い方・時間・出力）。
- FixSlot の直しのファイル — 帰属で決まる（下の FixSlot の候補表）。

## System Flows

### 測りの仕掛けの 1 回（15 分以内）

```mermaid
sequenceDiagram
    participant Dev as Caller
    participant Rig as TalkRigLauncher
    participant On as RunTalkOn
    participant Off as RunTalkOff
    participant HT as HeapTracePorts
    participant Br as Broker
    participant HM as HeapMapNoStack
    participant Rd as TalkRigReader
    Dev->>Rig: talk-rig.ps1 -BinDir -Name
    Rig->>Rig: copy exe sets and emo2 copies, set pasta interval
    Rig->>HT: heap-trace NoStack Profile rig on talk-on copy
    HT->>On: invoke-perf-run Profile rig
    Rig->>Off: invoke-perf-run Profile rig on talk-off copy
    HT->>Br: start without stackwalk
    HT->>Br: stop and merge
    Rig->>HM: heap-map no-stack
    On-->>Rig: run end
    Off-->>Rig: run end
    Rig->>Rd: read both runs and heap-map summary
    Rd-->>Dev: TALK-RIG RESULT line
```

- トークありとトークなしの 2 本は同時に起こす（メモリだけの観測・机なし）。実行体の組（`areka.exe`・`areka.pdb`・`areka-shiori-host.x86.exe`）と検体は走りごとに別の写しを使い、`profile` のフォルダを分ける。
- 経路なしの記録はトークありの走りだけに付ける（仲介役の記録は同時に 1 本）。
- 時間の目安: 起動から定常まで約 1 分、温め 2 分、記録は起動から 3〜9 分、走りの終わりは 13 分、読みは 1 分以内。最初の走り（1.5）で実際の時間を測り、15 分を超えたら窓を詰める。

### 調べと直しの繰り返し

```mermaid
flowchart TB
    Base[Baseline runs] --> Rig1[First rig run and calibration]
    Rig1 --> Match{Matches hour run within 30 percent}
    Match -->|no| FixRig[Find reason and fix rig]
    FixRig --> Rig1
    Match -->|yes| Attr[Attribution by stack trace and cage sites]
    Attr --> Judge{Release or reuse mechanism exists}
    Judge -->|yes| Note[Record as not a leak]
    Judge -->|no| Cage[Pin current behaviour then fix in FixSlot]
    Cage --> RigN[Rig run on fixed exe]
    RigN --> Cut{Before cut-off}
    Note --> Cut
    Cut -->|yes| Attr
    Cut -->|no| Final[Final heap window and hour run]
    Final --> Report[Record and report by 18 30]
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 起動から判定まで 15 分以内 | TalkRigLauncher・RigRunProfile・HeapTracePorts | `talk-rig.ps1` | 測りの仕掛けの 1 回 |
| 1.2 | ASCII の数行と詳しい一覧・経路なしの段の数 | TalkRigReader・HeapMapNoStack・BrokerStackOption | `TALK-RIG RESULT`・`talk-rig-detail.txt` | 同上 |
| 1.3 | 間隔は検体の写しだけ | TalkRigLauncher | 検体の写しの手順 | 同上 |
| 1.4 | 本番と同じ道を主に | TalkRigLauncher | pasta の間隔だけを変える | 同上 |
| 1.5 | 最初の走りで回数の足りを記録 | InvestigationProcedure・TalkRigReader | `record.md` の「測りの仕掛けの較正」 | 調べと直しの繰り返し |
| 1.6 | 足りなければ補いの濃くし方 | InvestigationProcedure | 補いの形の決め（下） | 同上 |
| 1.7 | 1 時間の走りと ±30% で合う | TalkRigReader・InvestigationProcedure | `--hour-per-talk-kb` と `match=` | 同上 |
| 1.8 | 合わなければ理由を突き止めて直す | InvestigationProcedure | 同上 | 同上 |
| 1.9 | 欠けたら失敗で終わる | TalkRigReader・TalkRigLauncher | 終了コード 4・`missing=` | 測りの仕掛けの 1 回 |
| 1.10 | 自己較正 | TalkRigSelfTest・HeapMapNoStack・BrokerStackOption | `--selftest`・`-SelfTest` | — |
| 1.11 | 判定の式と上限を変えない | TalkRigReader | 既存の関数を読むだけ | — |
| 1.12 | トークあり・なしで分ける | TalkRigLauncher・TalkRigReader | `per_talk_kb`・`off_per_min_kb` | 測りの仕掛けの 1 回 |
| 2.1 | トークごとの塊を場所と寿命で | InvestigationProcedure・HeapTracePorts・TalkCageSupport | 経路つきの短い記録・`window_with_sites` | 調べと直しの繰り返し |
| 2.2 | 既定の窓の 7 段の帰属 | InvestigationProcedure | 基準の走り `heap-base` | 同上 |
| 2.3 | 仕組みの有無（外の crate はソースで） | InvestigationProcedure | リークの判定表 | 同上 |
| 2.4 | 控え・回収はリークでない | InvestigationProcedure | 同上 | 同上 |
| 2.5 | 行の情報は測る実行体の組み方だけ | InvestigationProcedure | 測る実行体の写し | — |
| 2.6 | 外のスレッドだけなら外して進む | InvestigationProcedure | 18:30 の報告 | 同上 |
| 2.7 | 記録を `results/` に | InvestigationProcedure | `record.md` の走りの一覧 | — |
| 3.1 | 7 つの道の残骸 0 | ShioriPathCages・TalkWayCages | `counted_via_shiori` | — |
| 3.2 | 高水位 | ShioriPathCages・TalkWayCages | `after_short_and_after_long` の道ごとの形 | — |
| 3.3 | 長いトークは温めの段を越える | ShioriPathCages・TalkWayCages | 長さの決め（下） | — |
| 3.4 | 道ごとの較正 | ShioriPathCages・TalkWayCages | 40 B を持ち越す較正 | — |
| 3.5 | SHIORI の往復を区間に・偽の境界 | CountingShioriBackend・TalkCageSupport | 符号化の往復を含む偽の境界 | — |
| 3.6 | kit を変えない | TalkCageSupport | 受け手を包む `TalkChannels` | — |
| 3.7 | 決定論 | TalkCageSupport | 注入の時刻・門 | — |
| 3.8 | 見つかった道にも檻 | FoundPathCages（条件つき） | `alloc_talk_found_tests.rs` | — |
| 3.9 | 既存の檻を緑のまま | TalkCageSupport・AllocTalkTests | 4 本の数を変えない | — |
| 3.10 | 檻に映らない道は作る回数で | FixSlot・CreationCounters（条件つき） | 既存の数の型に足す | — |
| 4.1 | 仕組みの無い物を作りで取り除く | FixSlot | 候補表 | 調べと直しの繰り返し |
| 4.2 | 写す物を安くする直しを先に | FixSlot | 直しの選び順 | — |
| 4.3 | 1 フレーム遅らせない | FixSlot | 直しの選び順 | — |
| 4.4 | 長いトークの容量を返す直しを残す | FixSlot・AllocTalkTests | 高水位の檻（既存） | — |
| 4.5 | 外の crate はそのまま | FixSlot | Allowed Dependencies | — |
| 4.6 | 外の crate で組めないときは記録して進む | FixSlot・InvestigationProcedure | 重点改修項目 | — |
| 4.7 | 控え・回収は直さない | FixSlot・InvestigationProcedure | リークの判定表 | — |
| 5.1 | 表示の結果と時刻と順を変えない | FixSlot | 直す前の固定の試験 | — |
| 5.2 | 時間切れの時刻と表示を変えない | FixSlot | 同上 | — |
| 5.3 | イベントと再生を変えない | FixSlot・CountingShioriBackend | 同上 | — |
| 5.4 | 既存の試験を緑のまま | InvestigationProcedure | 打ち切りの前の全体テスト | — |
| 5.5 | 固定の試験が無ければ先に足す | FixSlot | 直しの手順 | — |
| 6.1 | `areka_steps=0` | InvestigationProcedure | 最後の判定の走り | 調べと直しの繰り返し |
| 6.2 | `settled` | InvestigationProcedure | 同上 | 同上 |
| 6.3 | 控えの満ちる途中・一時の高水位の扱い | InvestigationProcedure | リークの判定表・報告 | — |
| 6.4 | 1 時間の走りは判定の 1 回だけ | InvestigationProcedure | 時刻の計画 | — |
| 6.5 | `inconclusive` は走り直す | InvestigationProcedure | 走り直しの枠 | — |
| 6.6 | 届かなければ繰り返す | InvestigationProcedure | 同上 | 調べと直しの繰り返し |
| 6.7 | 18:30 までに終える | InvestigationProcedure | 時刻の計画 | — |
| 6.8 | 打ち切りと最後の判定の時刻 | InvestigationProcedure | 時刻の計画 | — |
| 6.9 | 届かないときの重点改修項目 | InvestigationProcedure | `record.md` の節 | — |
| 6.10 | 完了の根拠 | InvestigationProcedure | `record.md` の結び | — |
| 7.1 | 机・伝言・帯なしで並走 | TalkRigLauncher・InvestigationProcedure | 走りの扱い | — |
| 7.2 | 根・検体・ETL は `target\` の下 | TalkRigLauncher・HeapTracePorts | 出力先の検証 | — |
| 7.3 | 記録の前に仲介役の有効を確かめる | InvestigationProcedure | `schtasks /query` | — |
| 7.4 | 完了で外してもらう | InvestigationProcedure | 完了の報告 | — |
| 7.5 | `Cargo.toml`・`Cargo.lock` を触らない | 全部 | Allowed Dependencies | — |
| 7.6 | ① のファイルは申し送り | FixSlot・InvestigationProcedure | 申し送りの手順 | — |
| 7.7 | ほかの spec のファイルに触らない | 全部 | Out of Boundary | — |
| 7.8 | 止まらずに推奨案で進める | InvestigationProcedure | 決めの記録 | — |

## Components and Interfaces

| Component | Domain | Intent | Requirements | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| TalkRigLauncher | 道具 | 測りの仕掛けを 1 コマンドで回す | 1.1–1.4, 1.9, 1.12, 7.1, 7.2 | RigRunProfile (P0)・HeapTracePorts (P0)・TalkRigReader (P0) | Batch |
| TalkRigReader | 道具 | 2 本の走りと段の数から 1 回あたりを出す | 1.2, 1.5, 1.7, 1.9, 1.11, 1.12 | `idle_memory.py`・`idle-breakdown.py` (P1) | Service・Batch |
| TalkRigSelfTest | 道具 | 読みの自己較正 | 1.10 | TalkRigReader (P0) | Batch |
| RigRunProfile | 道具 | 13 分の走りの長さ | 1.1 | `invoke-perf-run.ps1` (P0) | Batch |
| HeapTracePorts | 道具 | 長さ・実行体・経路なしの口 | 1.1, 1.2, 2.1, 7.2 | BrokerStackOption (P0) | Batch |
| BrokerStackOption | 道具 | 経路なしで記録を起こす | 1.2, 1.10 | 仲介役のタスク (P0・管理者) | Batch |
| HeapMapNoStack | 道具 | 経路なしの記録の段と Extents を読む | 1.2, 1.10 | `heap_map.py` (P0) | Batch |
| TalkCageSupport | 檻 | 檻の共有の支え | 3.1, 3.5–3.7, 3.9 | `SpineHarness` (P0)・`alloc-count-kit` (P0) | Service |
| CountingShioriBackend | 檻 | 記録を残さない偽の境界 | 3.5, 5.3 | `ShioriBackend` (P0)・`areka-shiori-client` (P1) | Service |
| ShioriPathCages | 檻 | SHIORI を通る 3 つの道 | 3.1–3.5, 3.7 | TalkCageSupport (P0) | State |
| TalkWayCages | 檻 | 選択肢・装飾・箱・時間切れ | 3.1–3.4, 3.7 | TalkCageSupport (P0) | State |
| FoundPathCages | 檻 | 帰属で見つかった道（条件つき） | 3.8 | TalkCageSupport (P0) | State |
| FixSlot | 直し | 仕組みの無い物を取り除く枠 | 3.10, 4.1–4.7, 5.1–5.5 | 帰属の記録 (P0) | — |
| InvestigationProcedure | 手順 | 走り・記録・時刻・判定・約束 | 1.5–1.8, 2.1–2.7, 5.4, 6.1–6.10, 7.1–7.8 | 全部 | Batch |

### 道具

#### TalkRigLauncher（`tools/perf/talk-rig.ps1`）

| 欄 | 中身 |
|---|---|
| 役 | 実行体の組と検体を写し、トークあり・なしの 2 本を同時に起こし、トークありに経路なしの記録を付け、読みまでを 1 コマンドで回す |
| 要件 | 1.1–1.4, 1.9, 1.12, 7.1, 7.2 |

##### Batch / Job Contract

- **引数**: `-BinDir <測る実行体の組のフォルダ>`（必須・`areka.exe`・`areka.pdb`・`areka-shiori-host.x86.exe`）・`-Name <走りの名>`（必須）・`-SourceGhost`（既定 `<worktree>\target\nar-samples\manual\emo2`）・`-WithStack`（帰属の短い記録のとき。読みは段の数を出さず、経路つきの `heap-map` の出力先だけを示す）・`-TalkOnly`（2 本を同時に起こせないときの退き道）・`-HourPerTalkKb <数>`（1.7 の比べ）・`-SelfTest`。
- **出力先**: `<worktree>\target\perf\idle-talk-growth\<Name>\` の下に `on\`（走り・`heap.etl`・`heap-map-*`）・`off\`・`bin-on\`・`bin-off\`・`ghost-on\`・`ghost-off\`・`talk-rig-detail.txt`。在れば断る（終了コード 3）。`target\` の外は断る。
- **検体の写し**: `-SourceGhost` のフォルダ全体を `ghost-on\`・`ghost-off\` へ写し、`ghost\emo2\ghost\master\pasta.toml` の `[ghost]` の `talk_interval_min`・`talk_interval_max` を、トークありは 10／10、トークなしは 86400／86400 に書き換え、`ghost\master\profile\pasta\save\` を消す。元の検体と配布物は変えない（1.3）。書き換えた後に読み返し、値が違えば終了コード 3。
- **走り**: トークありは `heap-trace.ps1 -Broker -Profile rig -BinDir <bin-on> -GhostRoot <ghost-on…> -DelayMinutes 2 -TraceMinutes 6 -NoStack -OutDir <on>`、トークなしは `invoke-perf-run.ps1 -Profile rig -Build release -BinDir <bin-off> -GhostRoot <ghost-off…> -OutDir <off>` を同時に起こす。両方の終わりを待ち、`heap-map.py <on>\heap.etl --no-stack --out <on>\heap-map` を回す（記録の止めが済んだ時点で先に回してよい）。最後に `talk_rig.py`。
- **終わりの 1 行**: `TALK-RIG RESULT code=<n> name=<Name> elapsed_sec=<n> …`（下の読みの欄をそのまま）。終了コード: 0 成功・1 道具の失敗（走りが早く終わった・xperf の失敗）・3 引数・前提・4 数えるのに要る出来事の欠け（1.9。部分の数は出さない）。
- **自己較正**（`-SelfTest`）: `pasta.toml` の書き換えと読み返し、出力先の検証、`save\` を消す手順を、`target\perf-loop-tmp\` の下の合成の検体で確かめる。

**Implementation Notes**

- 走りはメモリだけの観測で、静寂の確かめ・机・伝言・帯を使わない（7.1）。CPU の数は出さない。
- 時報（正時）を窓に挟むとトークなしの走りにもトークが出るので、読みはトークの数を両方で数えて差で割る（下）。
- 2 本を同時に起こせない事実が最初の走りで分かったら（areka の多重起動・profile の衝突）、`-TalkOnly` で回し、トークなしの走りは基準と、毎秒の往復の道を直した後にだけ回す。そのときの 15 分の内訳を `record.md` に書く。

#### TalkRigReader（`tools/perf/talk_rig.py`）

| 欄 | 中身 |
|---|---|
| 役 | トークあり・なしの走りのフォルダと経路なしの `heap-map` の要約から、トーク 1 回あたりに残る量・トークによらない 1 分あたりの増え・残る段の数を出す |
| 要件 | 1.2, 1.5, 1.7, 1.9, 1.11, 1.12 |

##### Service Interface

```python
@dataclass(frozen=True)
class RigWindow:
    start_sec: float        # 定常の始まり + 温め（120 秒）
    end_sec: float          # 走りの終わり

@dataclass(frozen=True)
class RunGrowth:
    floors_mb: list[float]  # 窓の中の 1 分ごとの private の底（idle_memory._bins と同じ決まり）
    growth_mb: float        # 回帰の傾き x 窓の分
    talks: int              # 窓の中の steady_talk の数

@dataclass(frozen=True)
class RigResult:
    talks_on: int
    talks_off: int
    per_talk_kb: float      # (growth_on - growth_off) * 1024 / (talks_on - talks_off)
    on_per_talk_kb: float   # growth_on * 1024 / talks_on（1 時間の走りの per_talk_kb と同じ作りの数＝比べの相手）
    off_per_min_kb: float   # growth_off * 1024 / 窓の分
    predicted_slope_mb_min: float  # (per_talk_kb * 後半のトーク／分 + off_per_min_kb) / 1024（後半のトーク／分は引数）
    steps: int              # 経路なしの heap-map の steps
    extents_per_talk_kb: float
    lost_buffers: int
    lost_events: int
    missing: tuple[str, ...]

def read_run(run_dir: Path, window: RigWindow) -> RunGrowth: ...
def combine(on: RunGrowth, off: RunGrowth, heap_summary: Path | None) -> RigResult: ...
def match_hour(result: RigResult, hour_per_talk_kb: float) -> tuple[float, bool]: ...  # (on_per_talk_kb / hour_per_talk_kb, ±30% の内か)
```

- 前提: `procs.csv` と `run.log` が在る。窓の中の private の底が 4 点以上。`talks_on - talks_off >= 1`。
- 事後: `missing` が空でなければ数を出さずに終了コード 4（1.9）。欠けの種類は `no_talks`・`few_floors`・`no_procs`・`heap_lost`（`lost_buffers` か `lost_events` が 0 でない）・`heap_missing`。
- `idle_memory.py`・`idle-breakdown.py`・`judge-perf.py` は読むだけで、判定の式と上限を使わない・変えない（1.11）。

##### Batch Contract

- 入口: `python tools/perf/talk_rig.py --on <dir> --off <dir> [--heap-summary <file>] [--hour-per-talk-kb X] [--warm-sec 120] --out <file>`、`--selftest`。
- 端末へ ASCII の 3 行:
  - `TALK-RIG SPLIT talks_on=<n> talks_off=<n> window_min=<x> growth_on_mb=<x> growth_off_mb=<x>`
  - `TALK-RIG HEAP steps=<n> extents_per_talk_kb=<x> lost_buffers=<n> lost_events=<n>`
  - `TALK-RIG RESULT code=<n> per_talk_kb=<x> on_per_talk_kb=<x> off_per_min_kb=<x> predicted_slope=<x> steps=<n> match=<yes|no|-> ratio=<x|-> missing=<…|none> out=<file>`
- 比べ（1.7）は要件の字面どおり `on_per_talk_kb`（トークありの走りの増え÷トークの回数）を 1 時間の走りの `per_talk_kb` と比べる。差し引きの `per_talk_kb` は直しの採否に使い、`predicted_slope` は 1 時間の走りの後半の傾きの見込みとして添える。
- 詳しい一覧（`talk-rig-detail.txt`）: 1 分ごとの底（あり・なし）・窓の中のトークの時刻・`heap-map` の段の一覧の写し。

#### TalkRigSelfTest（`tools/perf/talk_rig_selftest.py`）

- `idle_memory_selftest._write_run` と同じ形の合成の走り（`procs.csv`・`run.log`・`run-meta.txt`）を作り、既知の傾き・トーク数から期待の `per_talk_kb`・`off_per_min_kb`・`match` をそのまま再現する。欠けの 5 種類がそれぞれ終了コード 4 になることも確かめる。終わりの行は `TALK-RIG selftest code=<n> ng=<n>`。`perf-loop.ps1` の自己較正の一覧には足さない（そのファイルは触らない）。

#### RigRunProfile（`tools/perf/invoke-perf-run.ps1`）

- 長さ `rig` を足す: 780,000 ms（13 分）。`hour`・`probe` と同じく静寂の確かめを求めない。`-Profile` の説明文に 1 行足す。ほかの長さ・既定・出力は変えない。今 984 行で上限 1,000 行に近いので、足すのは長さの表・静寂の免除・`ValidateSet` の 3 か所と説明の数行に留める。

#### HeapTracePorts（`tools/perf/heap-trace.ps1`）

- 足す引数: `-Profile probe|rig`（既定 `probe`。窓の検証の上限を選んだ長さで計る）・`-BinDir`（既定は今の `target\release`。`invoke-perf-run.ps1` へそのまま渡し、pid は `<BinDir>\areka.exe` の所在で探す）・`-NoStack`（直に起こすときは `-stackwalk` を付けない。`-Broker` のときは依頼に `"stack": false` を書く）。
- 窓の検証の式は今のまま（起動 60 秒＋遅れ＋窓＋120＋30＋60 が長さを越えない）。`rig` では `-DelayMinutes 2 -TraceMinutes 6` が通る。
- 既定の引数での振る舞いは変えない。自己較正に `rig` の窓の検証と `-NoStack` の引数の組み立てを足し、probe の長さを走り手の字面で照合している項と同じ照合を `rig` の長さにも足す。

#### BrokerStackOption（`tools/perf/heap-trace-broker.ps1`）

- 依頼に `stack`（真偽）を足す。無ければ真（今の引数）。偽なら kernel を `PROC_THREAD+LOADER` だけ、ヒープを `-heap -Pids <pid>`（`-stackwalk` なし）で起こす。そのほかの検証（id・pid・`out_dir`）は変えない。`stack` が真偽でなければ `bad_stack` で断る。
- 入れてある写し（`C:\ProgramData\areka-heap-trace\`）は古いので、`-NoStack` を使う前に開発者に管理者の端末で入れ直してもらう（下の Open Questions 1）。古い写しのままでも記録は取れる（`stack` を読まずに経路つきで起こすので、読みが延びるだけ）。延びた分は `TALK-RIG RESULT` の `elapsed_sec` に出る。

#### HeapMapNoStack（`tools/perf/heap-map.py`・`heap_map.py`）

- `--no-stack` のときだけ `Stack` を要る種類と 0 でない種類から外す。段と Extents と留め具の数は今の規則のまま出す。帰し方は全部 `(no stack)` になるので、`areka_steps` は「段の数」として読み、帰属には使わない（帰属は経路つきの記録で行う）。`HEAP-MAP RESULT` の行に `no_stack_mode=1` を足す。
- 自己較正に、`Stack` の無い見本で `--no-stack` が成功し、無しの指定では今どおり終了コード 4 になる 2 項を足す。

### 檻

#### TalkCageSupport（`alloc_talk_test_support.rs`）

| 欄 | 中身 |
|---|---|
| 役 | 檻の共有の支え。`alloc_talk_tests.rs` から移した `TalkRig`・`TalkGate`・`TalkChannels`・`Talk`・`rig` と、SHIORI を通す区間 `counted_via_shiori` と偽の境界 |
| 要件 | 3.1, 3.5–3.7, 3.9 |

##### Service Interface

```rust
pub(super) struct TalkRig { /* 既存の欄（移すだけ） */ }

pub(super) enum Drive<'a> {
    /// kanade へ入れる口（本番の受け口）
    Kanade(KanadeMsg),
    /// 選択肢の待ちを解く入力
    Choose(ChoiceInput),
    /// 足場の時刻を進めて時間切れを越えさせる
    AdvancePast(Duration),
    /// 今の檻と同じ直の送り
    Start(&'a str),
}

impl TalkRig {
    /// 区切りを外し、drive を入れ、トークの終わりと kanade・dispatcher の両方の関門まで回して区切りへ戻す区間を数える
    pub(super) fn counted_via_shiori(
        &mut self,
        session: &AllocSession,
        drives: &[Drive<'_>],
        keep: Option<&mut Option<Box<[u8; 40]>>>,
    ) -> AllocTally;
}

pub(super) fn rig_with(talk_lane: bool, wiring: CageWiring) -> (AllocSession, TalkRig);

pub(super) struct CageWiring {
    pub table: CountingTable,        // id ごとの決まった応答
    pub seat_with_kanade: bool,      // 時間切れの檻だけ真
    pub boxes: Option<ShellBoxAssets>,
}
```

- 事前: 温め（`warm_up`）の後。区間は入れ子にしない。
- 事後: 区間の中の SHIORI の呼び出しの数は `CountingShioriBackend` の数で確かめる（今の `counted` の「呼ばない」の主張は、直の送りの檻だけに残す）。`talk_thread_changes == 0` は全部の区間で主張する。
- 既存の 4 本は、移した `TalkRig::counted` と `rig` をそのまま使い、数と主張を変えない（3.9）。

#### CountingShioriBackend（`alloc_talk_test_support.rs` の中）

- `ShioriBackend` を実装する偽の境界。起動の間は内側の `ScriptedShioriBackend`（起動の台本）へ渡し、`arm()` の後は `CountingTable`（id → 決まった台本・`OnSecondChange` は応答なし）から答え、呼び出しを数（`AtomicUsize`）だけで残す。表に無い id は panic（黙って通さない）。
- 往復の範囲（3.5 の決め）: 答えるたびに、要求を `areka_shiori_client::shiori3::build_request` で符号化し、答えを SHIORI/3.0 の応答の形に組んで `parse_response` で読み、読んだ値を返す。区間に入るのは kanade の受信ループ・`handle_call`・状態の組み立て・要求の符号化・応答の読み・台本の記録の発行・dispatcher・再生まで。入らないのは helper との WM_COPYDATA の往復と i686 の helper の中で、この残りは測りの仕掛けの数で見る。
- 起動口: `spine.rs` の `boot_scoped_lane_with(connect: Box<dyn FnOnce() -> Result<Box<dyn ShioriBackend>, String> + Send>, handle: ScriptedShioriHandle, …)`。今の `boot_scoped_lane` はこれを呼ぶだけにする。

#### ShioriPathCages（`alloc_talk_shiori_tests.rs`）

| 道 | 入れ方 | 短いトーク／長いトーク |
|---|---|---|
| emo2 の実の台本を SHIORI から流す道 | `Drive::Kanade(RaiseEvent)` で決まった id を送り、表が emo2 の実の台本を返す | 1 時間の走りの台本の記録から写した 1 本（着せ替えの `\![bind,…]` 6 個・`\_w[…]`・`\n[150]`・`\p[1]`・名前の `\s[…]` を含む）／同じ形を温めの容量の段を越える長さまで重ねた 1 本 |
| SHIORI を通るトーク | 同じ入れ方で、今の檻の `SHORT` を返す | `SHORT`／`long_talk` |
| トークの無い毎秒の往復 | `Drive::Kanade(Tick { now })`。表は `OnSecondChange` に応答なし | 往復 1 回（高水位は持たない） |

- 試験は道ごとに残骸 0（2 回目の同じトークで `live_delta() == 0`）・較正（40 B を持ち越すと `live_delta() == 40`）・高水位（長いトークの後の短いトーク ≦ 短いトークの後の短いトーク）。毎秒の往復は残骸 0 と較正だけ。
- 台本の定数はこのファイルの中に置く（emo-text に新しいファイルを足さない）。名前の `\s[…]` と `bind` は足場のシェル（emo2 の検体）にある名と番号から選ぶ。
- 試験の名は道と主張を書く（例: `a_second_emo2_talk_through_shiori_leaves_no_live_bytes`）。spec・要件の番号は名にもコメントにも書かない。

#### TalkWayCages（`alloc_talk_ways_tests.rs`）

| 道 | 入れ方 | 長いトーク |
|---|---|---|
| 選択肢 | `\q[…]` を含む台本を SHIORI から返し、`Drive::Choose`（`KanadeMsg::Choice`・本番の選び方）で解く。選んだ先の `OnChoiceSelectEx` は短い台本を返す | 選択肢を温めの数の 4 倍並べる |
| 字の装飾 | `\f[bold,true]`・`\f[color,…]`・`\f[default]` を含む台本 | 装飾の切り替えを温めの 4 倍 |
| 箱の文字 | `CageWiring::boxes` に試験の中で組んだ箱つきのシェル（`balloon.talk{size,…}` と `surface0{element…}` を `ShellBoxAssets` で渡す前例の形）を据え、箱へ出す台本 | 箱の文字を温めの段を越える長さ |
| バルーンの時間切れ | `seat_with_kanade` で席を据え、`\![set,balloontimeout,N]` の短い値の台本の後に `Drive::AdvancePast` で時間切れを越えさせる。`OnBalloonTimeout` は表で短い台本を返す | 時間切れの後の短いトーク（高水位は「長いトークの後の時間切れ」と「短いトークの後の時間切れ」の比べ） |

- 時間切れ: トークの終わりの時刻は実時計（`BalloonLifecycleSink` の `TalkClock`）で決まり、見え方の相は注入のフレームの時刻で判定するので、`Drive::AdvancePast` は足場の時刻を「実時計の今＋N」より先へ進める。
- 3.3: 長いトークの長さは、温めの `WARM_ROUNDS`（16）の 4 倍を下限にし、各試験の頭で「長いトークの後の容量が温めの後の容量より大きい」を主張して、温めが本番の伸びを隠していないことを示す。

#### FoundPathCages（条件つき・`alloc_talk_found_tests.rs`）

- 帰属で 7 つの道の外の道が見つかったときだけ作る。形は ShioriPathCages と同じ（残骸 0・高水位・較正）。

### 直し

#### FixSlot

| 欄 | 中身 |
|---|---|
| 役 | 帰属で「解放か使い回しの仕組みが無い」と分かった物にだけ、作りの直しを入れる枠 |
| 要件 | 3.10, 4.1–4.7, 5.1–5.5 |

- 入れる条件: `record.md` に「どの塊（持ち主・確保の場所・寿命）を・どの仕組みで取り除くか」を書いてから入れる。確保の回数を割合で減らすだけの直し・傾きを下げるだけの直しは入れない。
- 選び順（4.2・4.3）: ⑴ 読むだけの情報を写さずに共有する（`Arc`・借用・`Copy`）⑵ トークの持ち主にトークの終わりで返させる ⑶ 上限を持たせて使い回す。1 フレーム遅らせる直しは取らない。`idle-alloc-churn` の長いトークの容量を返す直しは残す（4.4）。
- 直す前に、触る道の振る舞い（表示の結果・字の出る時刻と順・時間切れの時刻と表示・SHIORI へのイベントと再生）を固定する試験が無ければ先に足す（5.1–5.3, 5.5）。
- 確保を数える檻に映らない道（D2D・DWrite・ドライバ）を直したら、作る回数を数える決定論テストで固定する（3.10）。数えられない所だけ測りの仕掛けの数で固定し、理由を `record.md` に書く。
- 今の事実から見える候補（どれを入れるかは帰属で決める）:

| 候補 | 効く形 | 触る所 | 約束 |
|---|---|---|---|
| SHIORI の往復の残り | 毎秒の往復・トークの往復の写し | `crates/areka-kanade/src/shiori/real.rs`・`crates/areka-shiori-client/src/process_host.rs` | 重なり無し |
| 着せ替えの `bind` の道 | emo2 の全部のトークが通る | `crates/areka-emo-compose/`・`crates/areka-seriko/` の当たったファイル | 重なり無し |
| 選択肢・字の装飾 | `clear_content` の `choices`・`styles` | `crates/areka-emo-text/src/choice.rs`・`state_decoration.rs` | ① の表に無い（新しいファイルは足さない） |
| バルーンの時間切れ | 隠す印・時間切れの知らせ | `crates/areka-runtime/src/balloon_visibility_held.rs`・`crates/areka-kanade/src/schedule/balloon_events.rs` | 重なり無し（`balloon_visibility_phase.rs` は 940 行＝足すなら兄弟） |
| 行の配置の控え | 鍵 `usize` の控え | `crates/areka-emo-text/src/draw_line_store.rs` | ① の表に無い |
| 字の行の絵（`bake_tile` の `CreateBitmap`）・筆と丸の控え・DWrite の山 | 1,711 B 級のドライバの塊・一時の高水位 | `viewbox_draw_record.rs`・`viewbox_draw.rs` | **① のファイル＝直さず申し送る**（7.6） |

- 外の crate の中に仕組みが無く、公開の型で areka の側に組めないとき（4.6）、また外のスレッドの確保だけの段（2.6）は、根拠と直しの案を `record.md` の重点改修項目に書いて、ほかの持ち主へ進む。

### 手順

#### InvestigationProcedure

| 欄 | 中身 |
|---|---|
| 役 | 測る実行体・走り・帰属・リークの判定・記録・時刻・最後の判定・仲介役・並走の約束を決める |
| 要件 | 1.5–1.8, 2.1–2.7, 5.4, 6.1–6.10, 7.1–7.8 |

##### Batch / Job Contract

- **測る実行体（2.5）**: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` を付けて `cargo build -p areka --release` と i686 の helper を組み（`perf-loop.build.ps1` と同じ手）、`areka.exe`・`areka.pdb`・`areka-shiori-host.x86.exe` を `target\perf\idle-talk-growth\exe-<name>\` へ写し、`git_head.txt` と sha256 を添える。走りはいつも写しから起こす（作業木の `target\release` を組み直しても走りが壊れない）。
- **基準の走り（すぐ・同時に 2 本）**: 今の HEAD の写し `exe-base` で、⑴ `heap-trace.ps1 -Broker -BinDir <写し A> -OutDir …\heap-base`（既定の窓・経路つき・probe 36 分）と、⑵ `invoke-perf-run.ps1 -Profile hour -BinDir <写し B> -OutDir …\hour-base` を同時に起こす。⑴ で既定の窓の段と留め具を名で帰す（2.2）。⑵ の `idle-breakdown` の `mem talks … per_talk_kb` が 1.7 の比べの相手。判定の走りに記録を付けないので、記録が確保を変える心配を判定へ持ち込まない。
- **測りの仕掛けの較正（1.5–1.8）**: `exe-base` で `talk-rig.ps1` を回し、温めの後のトーク数・1 回あたり・15 分の内訳を `record.md` に書く。窓の中のトークありとなしの差が 20 回未満なら回数が足りないとして補い（1.6）を足す。1 回あたりが `hour-base` の 1 回あたりの ±30% に入らなければ（1.7・1.8）、温めの長さ・窓の位置・底の取り方を順に確かめて直し、直した形で回し直す。合うまでは仕掛けの数を直しの採否に使わない。
- **補いの濃くし方（1.6）**: 回数が足りないときは、areka の MCP の `raise_event` で pasta のトークのイベントを走りの中で送る形を足す。この形は SHIORI を通るが、MCP の受け口の確保が混じるので、抜ける道と混じる物を `record.md` に書く。
- **帰属（2.1–2.4, 2.6）**: ⑴ Rust の確保は檻の `window_with_sites` で先に場所を取る（速い）。⑵ 檻に映らない確保は `talk-rig.ps1 -WithStack`（`-DelayMinutes 2 -TraceMinutes 4`・経路つき）と `heap-map.py` の留め具で場所と寿命を取る。⑶ 持ち主ごとに下の「リークの判定表」で決める。外の crate の物は、そのソース（`~/.cargo/registry/src` の版）で仕組みを確かめる。
- **リークの判定表**（2.3, 2.4, 4.7, 6.3）: 持ち主ごとに「確保の場所・寿命・解放の仕組み・使い回しの仕組み（上限と使い回しの点）・定期的な回収（何が・いつ）・その回収が待機の中で実際に起きるか・判定（リーク／リークでない）・根拠」の欄で書く。上限のある控えが窓の中で満ちる途中のもの（例: MCP の記録の履歴は 1 種別 1,000 件・1 時間で約 155 件）と、留め具の無い上限のある一時の高水位は、上限と使い回しの根拠がそろえば「リークでない」とし、直さず、6.3 の報告に載せる。
- **記録の正本** `results/record.md` の節: 1. 走りの一覧（名前・実行体の sha256・`git_head`・窓・失った buffer と event・結果）（2.7）2. 測りの仕掛けの較正（1.5–1.8）3. 段ごと・塊ごとの帰属（2.1・2.2）4. リークの判定表（2.3・2.4）5. 決めの記録（推奨案で決めた事・7.8）6. 直しの一覧と申し送り（4.1・7.6）7. 最後の判定（6.1・6.2・6.3）8. 重点改修項目（届かないとき・6.9）9. 結び（6.10）。走りのフォルダには小さな書き出しだけを置き、ETL・走りの根・検体の写しは `target\` の下だけ（7.2）。
- **判定（6.1–6.6）**: 最後の判定の実行体で、既定の窓のヒープの記録（経路つき）の `areka_steps=0` と、別の写しの 1 時間の走りの `mem verdict=settled`。`inconclusive` はその走りを使わず理由を書いて走り直す（6.5）。完了の根拠は帰属・取り除いた事・2 つの判定（6.10）。
- **仲介役（7.3・7.4）**: 最初の記録の前に `schtasks /query /tn areka-heap-trace` で「準備完了」を確かめる（無効なら開発者に有効にしてもらう）。`-NoStack` を使う前に入れ直しを頼む。完了の報告で、開発者がメインの作業コピーで管理者の端末から `pwsh -NoProfile -File C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1 -Uninstall` を打つよう頼む。
- **並走（7.1, 7.5–7.8）**: 走りは机・伝言・帯なし。走っている間は待たずに檻と直しの実装とレビューを進める。`Cargo.toml`・`Cargo.lock` は触らない。① のファイルを指した直しは、中身を `text-reveal-fade` の spec へ申し送り（`record.md` の 6 と相手の brief への伝言）、着地がこの spec の閉じる時より後なら継続の spec へ渡す。推奨案で決められる判断は決めて `record.md` の 5 に書き、止まらない。

## 時刻の計画（6.7, 6.8）

すべて日本時間。逆算の起点は 2026-12-10 18:30（開発者の確かめと完了の承認）。

| 時刻 | すること | 根拠 |
|---|---|---|
| 12-09 夜（着手からすぐ） | `heap-trace.ps1` の `-BinDir` と測る実行体 `exe-base` を作り、基準の走り 2 本（`heap-base`・`hour-base`）を同時に起こす | 走りの約 60 分と、記録の止めと併合（前例 32 分）と読み（11〜12 分）を、仕掛けと檻の実装に重ねる |
| 12-10 06:00 まで | 測りの仕掛けの初めの走りと較正（1.5–1.8）。仲介役の入れ直し（開発者）が無ければ `-WithStack` で回し、段の数は経路つきの記録で数える | 繰り返しの確かめに使う前に合いを確かめる |
| 12-10 06:00〜15:30 | 帰属 → 檻 → 直し → 測りの仕掛けの繰り返し | 1 回の確かめは 15 分以内 |
| **12-10 15:30** | **直しの打ち切り**（最後の直しのコミット）。この後は新しい案を始めない。始めていた直しは檻とコミットまで | 最後の判定と走り直しの枠を残す |
| 15:30〜15:45 | 打ち切りの時点の実行体 `exe-final` を組んで写す。ワークスペースの既存の試験は打ち切りの前の直しごとに緑を確かめる（5.4） | — |
| **12-10 15:45** | **最後の判定の起動**: `heap-final`（既定の窓・経路つき・probe 36 分）と `hour-final`（1 時間）を別の写しで同時に起こす | 記録の窓は 15:56 頃〜16:16 頃 |
| 16:46〜16:50 | `hour-final` の終わりと `idle-breakdown` の `mem verdict` | — |
| 17:05 まで | `heap-final` の止めと併合と `heap-map` の読み | 前例の併合 32 分と読み 12 分の上限で見積もる |
| **17:15 まで** | 走り直しの起動の締め切り（`inconclusive`・道具の失敗のときだけ。1 時間の走りは 18:16 頃に終わる） | 6.5 |
| 17:05〜18:20 | `record.md` の判定・リークの判定表・結び。届かないときは重点改修項目（6.9）と継続の spec の brief の下書き | 18:30 にそろえる |
| 18:30 | 開発者の確かめと完了の承認。`/kiro-complete` はこの後 | 6.7 |

## Data Models

### Data Contracts & Integration

- **仲介役の依頼**（`request.json`）: `{"id": "<[A-Za-z0-9-]{1,64}>", "action": "start|stop", "pid": <int・start だけ>, "out_dir": "<絶対の道>", "stack": <bool・省けば true>}`。
- **`TALK-RIG RESULT`** の欄: `code`・`name`・`elapsed_sec`・`talks_on`・`talks_off`・`per_talk_kb`・`off_per_min_kb`・`steps`・`extents_per_talk_kb`・`lost_buffers`・`lost_events`・`match`・`ratio`・`missing`・`out`。値は ASCII だけ。
- **`HEAP-MAP RESULT`**: 今の欄に `no_stack_mode=0|1` を足すだけ。

## Error Handling

### Error Strategy

- 道具は早く断る: 出力先が在る・`target\` の外・実行体の組が欠ける・`pasta.toml` の書き換えが読み返しで違う → 終了コード 3。走りが早く終わる・xperf の失敗・仲介役の断り → 1。数えるのに要る出来事の欠け → 4 で、部分の数を出さない（1.9）。
- 途中の失敗や Ctrl+C でも xperf の記録は止める（`heap-trace.ps1` の今の形を使う）。片方の走りが失敗したら、もう片方の終わりを待ってから失敗で終わる（2 本目の areka を残さない）。
- 檻は 30 秒の待ちで panic（今の `TalkGate` の形）。表に無い SHIORI の id は panic。
- CPU の採りの失敗（`invoke-perf-run.ps1` の終了コード 4）は機械の負荷によるもので、その走りは使わずに走り直す（前例）。

### Monitoring

- 走りの事実は `run-meta.txt`（実行体の sha256・`git_head`）・`heap-trace.txt`・`talk-rig-detail.txt` に残し、`record.md` の走りの一覧へ写す。

## Testing Strategy

- **道具の自己較正**（1.10）: `talk_rig_selftest.py`（合成の走りで `per_talk_kb`・`off_per_min_kb`・`match` の期待をそのまま再現・欠けの 5 種で終了コード 4）、`heap-map.py --selftest`（`--no-stack` の 2 項）、`heap-trace.ps1 -SelfTest`（`rig` の窓の検証・`-NoStack` の引数）、`heap-trace-broker.ps1 -SelfTest`（`stack` の省略・真・偽・不正）、`talk-rig.ps1 -SelfTest`（検体の写しと間隔の書き換え）。
- **檻**（3.1–3.9）: 7 つの道ごとに残骸 0・較正（40 B）、長さを持つ 5 つの道に高水位と温めを越える主張。判定の走りが通る 2 つの道（emo2 の実の台本・毎秒の往復）を先に作る。既存の 4 本と待機の檻を緑のまま（移した後に同じ数）。
- **直しの前の固定**（5.1–5.5）: 直す道に、表示の結果・字の出る時刻と順・時間切れの時刻と表示・SHIORI へのイベントと再生を固定する試験が無ければ、直しの前に足して緑を確かめる。
- **作る回数**（3.10）: 檻に映らない道を直したら、温めの後の同じトークで作る回数が 0 を主張する試験。
- **測りの走り**（1.5, 1.7）: 較正の走りの数を `record.md` に書く。直しの採否は測りの仕掛けの `per_talk_kb` と `steps` で見る。
- **最後の判定**（6.1, 6.2）: `areka_steps=0` と `settled`。
- 試験の名とコメントに spec 名・要件の番号・タスクの番号を書かない。

## Performance & Scalability

- 測りの仕掛けの 15 分の内訳（目安・最初の走りで実測）: 起動から定常 1 分・温め 2 分・窓 10 分（記録は 3〜9 分目の 6 分）・読み 1 分以内。トークありは約 4〜6 回／分（pasta の間隔がトークの終わりから数えるなら 1 本 約 6 秒の分だけ少ない）で、窓の中に約 40〜60 回。トーク 1 回あたり 6.8 KB なら窓で約 0.3〜0.4 MB。
- 経路なしの記録の行の数は、経路つき（トーク 1 回あたり約 500 万行の見立て）の数分の 1 の見込み。読みが 1 分を超えたら窓を詰める。
- 檻は 1 本あたり数秒〜数十秒（今の 4 本と同じ形）。

## 持ち場の外との順の合わせ

- `text-reveal-fade`（①）: 帰属が ① のファイルを指したら、直しの中身・持ち主・確保の場所・寿命を `record.md` の 6 に書き、相手の spec の brief へ伝言で申し送る。① の着地がこの spec の閉じる時より後なら、継続の spec（6.9）へ渡す。
- `reactor-foundation`（⑥）: `Cargo.toml`・`Cargo.lock` の席は ⑥。この spec は触らない。
- 仲介役: 入れ直し・有効化・外す操作は開発者が管理者の端末で打つ。AI は打たない。

## Open Questions / 前提（設計の討議で決める）

1. **仲介役の入れ直し**: 経路なしの記録（1.2）には仲介役の依頼の形を変える必要があり、入れてある写しを開発者に管理者の端末で 1 回入れ直してもらう。**前提**: 入れ直しを頼む（打つ道は、この作業木の `tools\perf\heap-trace-broker-install.ps1`）。入れ直すまでは `-WithStack`（経路つき）で段を数え、15 分を超える分を `record.md` に書く。
2. **`invoke-perf-run.ps1` に長さ `rig` を足すこと**: ウェーブの表の触るファイルに無い（ほかの 5 本は触らない＝重なり 0）。**前提**: 足す（起こし役で areka を直に起こす形は、走りの記録・`procs.csv` の採りを写すことになる）。
3. **2 本の areka を同時に起こせるか**: 多重起動を止める仕組みは見当たらない。**前提**: 実行体の組と検体を走りごとに写せば同時に起こせる。できなければ `-TalkOnly` と、トークなしの走りを基準と毎秒の往復の直しの後だけに回す形へ退く。
4. **最後の判定を 2 本の別の走りにすること**: 前例はヒープの記録を 1 時間の走りに付けた（`heap-14c`／`hour-merged`）が、道具の頭書きは記録が確保を変えうるとしている。**前提**: 別の写しで同時に起こす（時間は同じ）。
5. **時刻の計画**: 打ち切り 15:30・最後の判定の起動 15:45・走り直しの締め切り 17:15。**前提**: この表どおり。開発者がもっと早い確かめを望むなら前へずらす。
6. **箱の文字の檻のシェル**: emo2 には箱が無い。**前提**: 試験の中で組んだ箱つきのシェルを `ShellBoxAssets` で足場へ渡す（`frame_shell_box_*` の前例の形）。
7. **SHIORI の往復の檻の範囲**: **前提**: 偽の境界の中で要求の符号化と応答の読み（`shiori3::build_request`・`parse_response`）を通し、helper との WM_COPYDATA の往復と i686 の helper は檻の外（測りの仕掛けで見る）とする。
8. **補いの濃くし方の形**: **前提**: 回数が足りないときは MCP の `raise_event` で pasta のトークのイベントを送る。pasta に今すぐ 1 本出させるイベントがあるかは未確認（emo2 の持ち主に確かめる）。
9. **測りの仕掛けの物差し**: **前提**: 主は private の底（1 時間の走りと同じ量）で、ヒープの Extents の 1 回あたりは添えの数。
