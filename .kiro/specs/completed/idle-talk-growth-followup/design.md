# 設計: idle-talk-growth-followup

## Overview

**Purpose**: 待機のトークのたびにヒープに物が残る疑いの残り 3 件（上流の記録 8.1 節の重点改修項目）を、直したヒープの記録の読みと 15 分以内の経路つきの記録 1 本で持ち主へ帰し、リークを取り除くか、残る段がリークでないことを根拠つきで示す。

**Users**: 増えの元を直す開発者が、ヒープの記録を読んで直す所と直さない所を根拠で決めるために使う。直しが入れば、ゴーストを何日も常駐させる利用者のメモリが残り続けなくなる。

**Impact**: 測りの道具（`tools/perf/` の `heap_map.py`・`heap-map.py`・`heap-trace.ps1`・`talk-rig.ps1`）に、窓の前の確保の解放の数え・トークの周期ごとの生き残り（新しい範囲か古い範囲かによらない）・そのまとめと増える塊の判定・描画の呼び出しの目印を足す。段の見つけ方と帰し方は変えない。areka の製品のコードは、帰属で仕組みの無い物が見つかったときだけ直す。

### Goals
- ヒープの記録の読みが、窓の前の確保の解放を数え、トークの周期ごとの生き残りを経路つきで書き出し、増える塊を機械で印づける（1.1〜1.9）。
- 今の main の実行体で、rig の走り 1 本（起動から記録の止まりまで 15 分以内）の経路つきの記録を取り、読みを 5 分以内に終える（1.7・2.1〜2.6）。
- 重点改修項目 1 → 2 → 3 を判定表で閉じ、仕組みの無い物を作りで取り除いて檻で固定する（3.x・4.x・5.x）。
- 完了は `areka_steps=0`、または残る段のすべてを根拠つきで「上限のある控えの満ちる途中」か「上限のある一時の高水位」と示すこと（6.1・6.2 を同じ重さで扱う）。

### Non-Goals
- 段の見つけ方・`areka_steps` の数え方・`mem verdict` の式の変更（1.4・6.3）。
- 1 時間の走り・静かな机を前提にした測り・CPU の数と測りの仕掛けの数（`per_talk_kb` ほか）による採否。
- ヒープの写し（WPR の heap snapshot）・仲介役の固定の引数の変更（退き道に入ったときを除く）。
- 上限まで伸びて使い回す控えと、定期的に回収される物の直し（5.5）。
- 本番の emo2 のトークの間隔の既定と配布物の変更（2.4）。

## Boundary Commitments

### This Spec Owns
- ヒープの記録の読みの新しい働き: 窓の前の確保の解放の数え、全部の確保への経路の結び、トークの周期の読みと ETL の時刻との対応、トークごとの生き残りの書き出し、まとめと増える塊の判定、描画の呼び出しの目印、新しい欠けの扱い（`tools/perf/heap_map.py`・新しい `tools/perf/heap_talks.py`・`tools/perf/heap-map.py`）。
- 読みの速さの測りと分かれ道の選び（分かれ道 S に入ったときの記号の解き `tools/perf/heap_symbols.py` を含む）。
- 経路つきの rig の走りの 1 コマンドの口（`talk-rig.ps1 -WithStack`）と、触る道具の見出し・既定の出力先の道の直し（`heap-trace.ps1`・`talk-rig.ps1`）。
- 触る道具の自己較正（`heap_map_selftest.py`・新しい `heap_talks_selftest.py`・`fixtures-heap-map/`）と、その全体テストへの登録（`perf-loop.ps1` の `$SELFTEST_TOOLS` の 2 行）。
- 道具の説明（`tools/perf/README.md` §20〜22 のうち、変えた道具の項）。
- この spec の記録 `results/record.md`（走りの一覧・速さの測り・時刻の対応の確かめ・判定表・完了の判定・開発者へのコマンド）。
- 帰属で見つかった、仕組みの無い物の直しとその檻（場所は帰属で決まる。候補は `crates/wintf/src/ecs/graphics/` と `crates/areka/src/runtime_tests/alloc_*`）。

### Out of Boundary
- 段の式（`HeapMap.steps`・`_step`・`_attribute`・`_at_peak`・`classify` の規則）と、`talk_rig.py`・`judge-perf.py` の判定の式。
- 仲介役 `heap-trace-broker.ps1`・`heap-trace-broker-install.ps1` の中身（描画の呼び出しの目印が足りない退き道に入ったときだけ書き換える。その時は Revalidation Triggers に従う）。
- 同じウェーブの持ち物: `balloon-scroll-fade` の `crates/areka-emo-text/src/` の挙げられたファイル、`reactor-popup-menu` の `crates/areka-reactor/src/` のメニューのファイルほか、`element-animation-easing` の `crates/wintf/src/ecs/dola/` と `crates/dola/src/`、ほかの 3 本の挙げたファイル。帰属がそこを指したら直さず、直しの中身を相手の brief へ申し送る。
- `Cargo.toml`・`Cargo.lock`・依存の足し外し・外の crate のフォークや `[patch]`。
- 経路なしの測りの仕掛けの道（`talk-rig.ps1` の `-TalkOnly`・`-OffRun`・`-HourPerTalkKb` と `talk_rig.py`）の振る舞い。

### Allowed Dependencies
- Python 3.11 以上の標準ライブラリだけ（分かれ道 S のときは `ctypes` で Windows の `dbghelp.dll` を呼ぶ）。新しいパッケージは足さない。
- Windows Performance Toolkit の `xperf.exe`（`-a tracestats`・`-a dumper`。記号の解きは `-symbols` か分かれ道 S の DbgHelp）。
- 既存の道具: `perf-tool-base.ps1`・`invoke-perf-run.ps1`（rig の 13 分の走り）・登録済みの仲介役（タスク `areka-heap-trace`）。
- 依存の向き: `heap-map.py`（入口）→ `heap_talks.py` → `heap_map.py`（核）。`heap_symbols.py` は入口だけが使い、核は使わない。核は入口とトークの読みを知らない。
- 直しの側: 既存の `alloc-count-kit`・`crates/areka/src/runtime_tests/` の足場・`crates/wintf/src/ecs/graphics/composite_reuse_tests.rs` の型。

### Revalidation Triggers
- `HEAP-MAP RESULT` の欄の名前・並びの変更（`talk_rig.py` の `read_heap` が字面で読む）。この spec は末尾に足すだけで、トークの読みを頼まないときは足さない。
- 4 つの既存の書き出し（`heap-map-steps.txt`・`-pins.txt`・`-extents.txt`・`-summary.txt`）の形の変更。
- dumper の起こし方の変更（`-symbols` を外す分かれ道 S）・経路の名前の付け方の変更。
- 仲介役の固定の引数の変更（退き道）＝入れ直しが要り、要件 7.3 の後半の道（この作業木の install）になる。
- 直しが `crates/wintf/src/ecs/graphics/` の外、とくに同じウェーブのほかの spec の挙げたファイルや `render.rs` を分け合う spec（`shell-balloon-scale-setting`・`present-emit-tail-latency`）の持ち物へ及ぶとき。
- 出力先の既定の道の名前（`target\perf\heap-trace\`・`target\perf\talk-rig\`）の変更。

## Architecture

### Existing Architecture Analysis
- 核 `heap_map.py`（361 行）は出来事を時刻順に受ける状態の機械で、`_ranges`（窓の中の `HeapExtend` で足した新しい範囲）・`_live`（窓の中で確保して生きている塊）・`_kept`（新しい範囲に入った塊）を持つ。経路は新しい範囲の塊だけに結び、解放の時に名前と種別へ畳む。`_free` は `_live` に無い番地の解放を黙って捨てる。
- 入口 `heap-map.py`（308 行）は `xperf -a tracestats` と `xperf -symbols -quiet -a dumper` を起こして流し読みし、経路を待つ確保が無ければ `Stack` の行を解かない速い道で速さを得ている。欠けは終了コード 4 でファイルを書かない。
- `heap-trace.ps1` は窓の後の最初の `steady_talk_done` で止めを頼み、`heap-trace.txt` に `trace_start_utc`・`stop_request_utc`・`trace_stop_utc` を書く。`talk-rig.ps1 -WithStack` の窓は 2＋4 分でトークなしの走りも起こす。
- 守る形: 核は純粋（ファイルも端末も触らない）・同じ入力から同じ文字・端末は ASCII の数行・欠けで失敗・自己較正は既知の入力から期待の文字をそのまま再現。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Run
        TalkRig[talk-rig WithStack]
        HeapTrace[heap-trace Broker]
        PerfRun[invoke-perf-run rig]
        Broker[heap-trace broker task]
    end
    subgraph Read
        Entry[heap-map entry]
        Talks[heap_talks]
        Core[heap_map core]
        Symbols[heap_symbols branch S]
        Xperf[xperf tracestats and dumper]
    end
    subgraph Evidence
        Files[heap-map output files]
        Record[results record]
    end
    subgraph Fix
        Wintf[wintf graphics]
        Cages[alloc cages and reuse tests]
    end
    TalkRig --> HeapTrace
    HeapTrace --> PerfRun
    HeapTrace --> Broker
    TalkRig --> Entry
    Entry --> Xperf
    Entry --> Talks
    Talks --> Core
    Entry --> Symbols
    Entry --> Files
    Files --> Record
    Record --> Wintf
    Wintf --> Cages
```

**Architecture Integration**:
- 選んだ形: 今の核を延ばし（状態の持ち主は核 1 つ）、トークの読みを純粋な別の核 `heap_talks.py` に置く。入口は起こし役とファイルの書き出しだけ。
- 境界: 段の式は核の今の関数のまま。新しい書き出しは段と別の道（生き残り＝`_live`）から作るので、段の結果は変わらない。
- 守る形: 流し読み・欠けの終了コード 4・ASCII の端末・自己較正の型・`target\` の下だけの出力。
- 新しい部品の理由: `heap_talks.py`＝トークの周期と時刻の対応とまとめ（核に入れると核が `run.log` と実時計を知る）。`heap_symbols.py`＝分かれ道 S のときだけの記号の解き。
- steering: 道具の端末は ASCII・1 ファイル 1,000 行以下・道具に spec の名前を書かない・走りの根は作業木の `target\` の下。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CLI（読み） | Python 3.11 以上（標準ライブラリ） | 核・トークの読み・入口・自己較正 | 新しいパッケージなし |
| 記録の読み | Windows Performance Toolkit `xperf.exe` | `-a tracestats`（失った数・`Start time (UTC)`）・`-a dumper` | 分かれ道 S は `-symbols` を外す |
| 記号の解き（分かれ道 S だけ） | `dbghelp.dll`（Windows 同梱）を `ctypes` で | 生き残りと目印の経路の番地を名前へ | 検索の道は実行体の組のフォルダだけ（記号のサーバーを使わない） |
| 走り | PowerShell 7（`talk-rig.ps1`・`heap-trace.ps1`）・Windows PowerShell 5.1（仲介役） | rig の 13 分の走りと記録 | 仲介役は変えない |
| 直しの側 | Rust（既存の crate だけ）・`alloc-count-kit` | 仕組みの無い物の直しと檻 | `Cargo.toml` は触らない |

## File Structure Plan

### Directory Structure
```
tools/perf/
├── heap_map.py              # 核: 出来事の状態（範囲・生きている塊・経路の表・窓の前の解放・描画の目印）。段の式は今のまま
├── heap_talks.py            # 新: トークの周期の読み・ETL の時刻との対応と範囲の確かめ・生き残りのまとめと増える塊の印・新しい 3 ファイルの文字
├── heap_symbols.py          # 新（分かれ道 S のときだけ）: dumper の像の読み込みの行から像の基の番地を集め、DbgHelp で番地を名前へ
├── heap-map.py              # 入口: --run-dir・tracestats の Start time・新しい書き出し・RESULT の末尾の欄・SCANNED の cpu_sec
├── heap_map_selftest.py     # 既存の自己較正（変えない）＋ 新しい核の場合と入口の場合の呼び出し
├── heap_talks_selftest.py   # 新: トークの読みの自己較正（時刻の対応・周期・規則・欠け・書き出しの文字）
├── fixtures-heap-map/
│   ├── talks.dump.txt               # 新: 窓の前の解放・古い範囲と新しい範囲の生き残り・5 周期・外のスレッドと目印を持つ dumper の写し
│   ├── tracestats-start.txt         # 新: Start time (UTC) を持つ tracestats の写し
│   ├── tracestats-no-start.txt      # 新: Start time の無い写し（欠けの較正）
│   ├── talks-run/run.log            # 新: steady_talk・steady_talk_done の行
│   ├── talks-run/heap-trace.txt     # 新: trace_start_utc・trace_stop_utc
│   ├── talks-run-bad-time/…         # 新: 範囲の確かめに外れる heap-trace.txt
│   ├── talks-run-shifted/…          # 新: 目印の差が 2 秒ずれる run.log（0 の合わせの較正）
│   └── expected-talks/              # 新: 7 ファイルの期待の文字
```

### 部品とファイルの対応

| 部品 | ファイル |
|---|---|
| HeapMapCore | `tools/perf/heap_map.py` |
| TalkReading | `tools/perf/heap_talks.py` |
| HeapMapEntry | `tools/perf/heap-map.py` |
| HeapSymbols | `tools/perf/heap_symbols.py`（分かれ道 S のときだけ作る） |
| SelfCalibration | `tools/perf/heap_map_selftest.py`・`tools/perf/heap_talks_selftest.py`・`tools/perf/fixtures-heap-map/` |
| StackRigRun | `tools/perf/talk-rig.ps1`（`-WithStack`）・既存の `tools/perf/heap-trace.ps1` |
| ToolHousekeeping | `tools/perf/heap-trace.ps1`・`tools/perf/talk-rig.ps1`・`tools/perf/perf-loop.ps1`・`tools/perf/README.md` |
| ReadSpeedBranch・RunProcedure・AttributionProcedure・CompletionJudgment・InvestigationRecord | `.kiro/specs/idle-talk-growth-followup/results/record.md`（手順の結果と決めを書く。手順のための新しい道具は作らない） |
| FixPolicy・CagePlan | 帰属で決まる直しのファイル（候補は下の「直しの候補」）と、その檻のファイル |

### Modified Files
- `tools/perf/heap_map.py` — 経路の表（同じ経路を 1 つに持つ）・全部の確保への経路の結び・窓の前の解放の数え（`HeapRealloc` の `OldSize` の分は大きさつきで生きている量から引く）・生き残りの取り出し・描画の目印。段の式・`classify` は変えない。
- `tools/perf/heap-map.py` — `--run-dir` の引数と検査、`tracestats` の `Start time (UTC)` の読み、トークの読みの書き出し 3 ファイル、`HEAP-MAP RESULT` の末尾の欄（トークの読みのときだけ）、`SCANNED` の行の `cpu_sec`、新しい欠けの名前。分かれ道 S では dumper から `-symbols` を外し、`heap_symbols.py` を通す。
- `tools/perf/heap_map_selftest.py` — 新しい核の場合（窓の前の解放・古い範囲の生き残り・経路の表・目印）と、`heap_talks_selftest.py` の呼び出しを足す。既存の場合と期待の文字は変えない。
- `tools/perf/heap-trace.ps1` — 見出しの `spec:` の行と spec の名を書いた説明の行を、道具が何をするかの記述へ。既定の出力先を `target\perf\heap-trace\heap-1` へ。使い方の例の `<spec>` を外す。
- `tools/perf/talk-rig.ps1` — 見出しの `spec:` の行を外す。置き場を `target\perf\talk-rig\<Name>\` へ。`-WithStack` を温め 4 分＋窓 2 分・トークありだけ・`heap-map.py --run-dir` の読み・`TALK-RIG RESULT … mode=stack` の形へ。`-WithStack` と経路なしの選びの組み合わせを断る。自己較正を合わせる。
- `tools/perf/perf-loop.ps1` — `$SELFTEST_TOOLS` に `heap-trace.ps1 -SelfTest`・`talk-rig.ps1 -SelfTest` の 2 行（`Task` の欄は `heap-trace`・`talk-rig`）。ほかの行は変えない。
- `tools/perf/README.md` — §20（既定の出力先）・§21（`--run-dir`・新しい 3 ファイル・RESULT の末尾の欄・分かれ道 S を採ったときの記号の解き）・§22（`-WithStack` の新しい形と置き場）。
- `.kiro/specs/idle-talk-growth-followup/results/record.md` — 新しい記録。
- 直しの候補（帰属で決まる・決まったときだけ）: `crates/wintf/src/ecs/graphics/composite.rs`・`systems/render.rs`・`components.rs`・`composite_reuse_tests.rs`、`crates/areka/src/runtime_tests/alloc_*_tests.rs` と `_test_support*.rs`。ほかの場所は FixPolicy の制約の内で、触るファイルを記録に挙げてから。

## System Flows

### 記録から判定まで

```mermaid
sequenceDiagram
    participant Dev as Developer
    participant Rig as talk-rig
    participant Trace as heap-trace
    participant Broker as broker task
    participant Areka as areka
    participant Map as heap-map
    participant Rec as record
    Dev->>Broker: reinstall from main working copy
    Rig->>Trace: WithStack delay 4 trace 5
    Trace->>Areka: start rig run 13 min
    Trace->>Broker: start at launch plus 5 min
    Trace->>Broker: stop right after first talk done past window
    Rig->>Map: read etl with run dir
    Map->>Map: tracestats start time and bounds check
    Map->>Map: scan events and stacks
    Map->>Rec: steps pins survivors talks stacks
    Rec->>Rec: items 1 then 2 then 3
```

- 走りは起動から記録の止まりまで約 9.5 分（定常の始まり 60 秒＋温め 4 分＋窓 2 分＋トークの終わりの待ち 最大 120 秒＋仲介役の止めの遅れ）。読みは別に約 10 分（1.7・開発者の裁定で読み替え）。
- 欠け（失った buffer・event、トークの区切り、時刻の対応、窓の中のトークの数）は読みが終了コード 4 で返し、その走りは判定に使わず走り直す（2.5）。

### 読みの速さの分かれ道（最初の記録で 1 回）

```mermaid
graph TB
    Base[base record taken] --> M1[measure three times]
    M1 --> QR{raw dumper alone within 300}
    QR -->|no| Ruling
    QR -->|yes| Q0{read sec within 300}
    Q0 -->|yes| KeepSym[keep symbols dumper]
    Q0 -->|no| Q1{symbols side dominates}
    Q1 -->|yes| BranchS[branch S raw dumper plus DbgHelp]
    Q1 -->|no| BranchP[branch P lighter stack line parse]
    BranchS --> Re[remeasure]
    BranchP --> Re
    Re --> Q2{read sec within 300}
    Q2 -->|yes| Done[adopt]
    Q2 -->|no| Other[try the other branch once]
    Other --> Q3{read sec within 300}
    Q3 -->|yes| Done
    Q3 -->|no| Ruling[ask developer with numbers]
```

- 3 つの時間: ⑴ `xperf -symbols -quiet -a dumper` を捨て先へ流す時間（記号の控えが冷えた状態で先に測る＝新しい実行体を読む実際の状態）⑵ `xperf -quiet -a dumper`（記号なし）を捨て先へ流す時間 ⑶ 読み全体の `read_sec` と `SCANNED` の行の Python の `cpu_sec`。
- 「記号の側が律速」は ⑴ − ⑵ が ⑶ − 300 秒より大きく、かつ max(⑵, `cpu_sec`) に記号の解きの見込みを足して 300 秒に収まるとき。そうでなく `cpu_sec` が ⑵ に近い（Python が律速）なら分かれ道 P。
- ⑵（記号なしの dumper 単独）だけで 300 秒を超えるなら、分かれ道 S も P も届かないので、どちらも当てずにすぐ裁定を仰ぐ。⑴ と ⑵ は道具の直しに依らないので、最初の記録を取ったら道具の直しより先に測る。
- 測りの数と選んだ道は記録に書く。裁定を仰ぐときは 3 つの数と、当てた道があればその後の数を添える。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 窓の前の確保の解放を数え、大きさの分かるものは引く | HeapMapCore | `HeapMap.prewindow_frees` | 記録から判定 |
| 1.2 | 周期ごとの生き残りを経路つきで書き出す | HeapMapCore・TalkReading・HeapMapEntry | `HeapMap.survivors`・`render_survivors`・`render_stacks` | 記録から判定 |
| 1.3 | 経路と大きさでまとめ、周期の並びと印を書く | HeapMapCore・TalkReading | `group_survivors`・`group_path_live`・`render_talks` | 記録から判定 |
| 1.4 | 段の式を変えない | HeapMapCore・SelfCalibration | 既存の `steps`・既存の自己較正 | — |
| 1.5 | 端末は ASCII の数行・詳しくはファイル | HeapMapEntry | `HEAP-MAP RESULT` の末尾の欄 | — |
| 1.6 | 新しい読みの自己較正・既存の緑 | SelfCalibration | `heap_talks_selftest.main` | — |
| 1.7 | 読み 5 分以内・届かなければ数を添えて裁定 | ReadSpeedBranch・HeapMapEntry・HeapSymbols | `read_sec`・`cpu_sec` | 速さの分かれ道 |
| 1.8 | 欠けで失敗し、部分の結果を出さない | HeapMapEntry・TalkReading | 終了コード 4・`missing=` | 記録から判定 |
| 1.9 | トークの区切りは `run.log`、対応の取り方と誤差を書く | TalkReading | `read_talk_marks`・`TimeBase`・`check_alignment` | 記録から判定 |
| 2.1 | 今の main で組み直す・行の情報は組み方だけ | RunProcedure | 組みのコマンド | 記録から判定 |
| 2.2 | rig の走り 1 本・温めを窓の前に | StackRigRun・RunProcedure | `talk-rig.ps1 -WithStack` | 記録から判定 |
| 2.3 | 止めは窓の後の最初のトークの終わりの直後 | StackRigRun（既存の `heap-trace.ps1`） | `Test-NewTalkDone` | 記録から判定 |
| 2.4 | 間隔は検体の写しだけ | StackRigRun（既存の `New-GhostCopy`） | — | — |
| 2.5 | 欠けた走りを使わず走り直す | RunProcedure・HeapMapEntry | 終了コード 4 | 記録から判定 |
| 2.6 | 走りごとに名前・実行体・窓・トーク・失った数・結果の行 | InvestigationRecord・RunProcedure | 記録の走りの一覧 | — |
| 3.1 | 項目 1 → 2 → 3 の順 | AttributionProcedure | — | 記録から判定 |
| 3.2 | 段と 2 周期以上の生き残りの持ち主・場所・寿命 | AttributionProcedure・TalkReading | `present=` の欄・経路の書き出し | 記録から判定 |
| 3.3 | 仕組みの有無と待機で起きるか・外の crate はソースで | AttributionProcedure | 判定表の欄 | — |
| 3.4 | 上限のある控え・一時の高水位はリークでない | AttributionProcedure | 判定表 | — |
| 3.5 | 479 B が増えていないことの確かめ | AttributionProcedure・TalkReading | 生き残りと経路の書き出し | — |
| 3.6 | 増えていれば使い回しを通らない道を特定 | AttributionProcedure・FixPolicy | — | — |
| 3.7 | 上流の判定の引き継ぎ | AttributionProcedure・InvestigationRecord | 判定表の「引き継ぎ」の印 | — |
| 3.8 | reactor・通知領域の残りも同じく判定 | AttributionProcedure | 判定表 | — |
| 4.1 | 外のスレッドの生き残りの増え | TalkReading | `class=external-thread` のまとめ | — |
| 4.2 | 外のスレッドの確保と描画の呼び出しの突き合わせ | HeapMapCore・TalkReading | `DrawMark`・`prev_draw` の欄 | — |
| 4.3 | きっかけを減らせるなら直す | FixPolicy | — | — |
| 4.4 | 増えなければ根拠つきで外す | AttributionProcedure | 判定表 | — |
| 4.5 | 詰められなければ書いて進む | AttributionProcedure・InvestigationRecord | 最後の報告 | — |
| 4.6 | ドライバの中は観測の事実だけ | AttributionProcedure | 判定表の根拠の欄 | — |
| 5.1 | 仕組みの無い物を作りで取り除く | FixPolicy | — | — |
| 5.2 | 写す物を安くする直しを先に | FixPolicy | — | — |
| 5.3 | 1 フレーム遅らせる直しを取らない | FixPolicy | — | — |
| 5.4 | 外の crate はそのまま | FixPolicy | — | — |
| 5.5 | 上限のある控え・定期的に回収される物は直さない | FixPolicy | — | — |
| 5.6 | 直した道を数で固定し較正を持たせる | CagePlan | 檻の形 2 つ | — |
| 5.7 | 既存の檻を変えず緑 | CagePlan | — | — |
| 5.8 | 見える振る舞いを変えない | FixPolicy・CagePlan | 既存の試験 | — |
| 5.9 | 固定する試験が無ければ先に足す | CagePlan | — | — |
| 5.10 | ワークスペースの既存の試験を緑 | CagePlan | — | — |
| 6.1 | 直しの後の記録で `areka_steps=0` | CompletionJudgment | `HEAP-MAP RESULT` | 記録から判定 |
| 6.2 | 残る段を根拠つきで示す道（同じ重さ） | CompletionJudgment・AttributionProcedure | 判定表 | — |
| 6.3 | 式を変えず、1 時間の走り・CPU・仕掛けの数を使わない | CompletionJudgment・HeapMapCore | — | — |
| 6.4 | 増える areka の側の塊が無いことを書く | CompletionJudgment・TalkReading | `growing_areka_groups` | — |
| 6.5 | 外のスレッドの段の扱いを書く | CompletionJudgment | — | — |
| 6.6 | 檻の緑を確かめて書く | CompletionJudgment・CagePlan | — | — |
| 6.7 | 届かなければ重点改修項目を書いて開発者へ | CompletionJudgment・InvestigationRecord | — | — |
| 7.1 | 机・伝言・帯を使わず並んで走らせる | RunProcedure | — | — |
| 7.2 | 根・検体・ETL・実行体の写しは `target\` の下だけ | RunProcedure・StackRigRun・HeapMapEntry | 既存の `target\` の外を断る検査 | — |
| 7.3 | 記録の前に仲介役の入れ直しを絶対パスで頼む | RunProcedure | 開発者へのコマンド | 記録から判定 |
| 7.4 | 完了で外すコマンドを渡す | RunProcedure・CompletionJudgment | 開発者へのコマンド | — |
| 7.5 | `Cargo.toml`・`Cargo.lock` を触らない | FixPolicy・Allowed Dependencies | — | — |
| 7.6 | 同じウェーブの持ち物は直さず申し送る | FixPolicy | — | — |
| 7.7 | `wintf/src/ecs/dola/` とほかの spec のファイルに触らない | FixPolicy・File Structure Plan | — | — |
| 7.8 | 道具の spec の名・出力先の道を直す・端末の文の読み手を確かめる | ToolHousekeeping | 見出し・既定の道 | — |
| 7.9 | 止まらず進め、推奨案で決めて記録に書く | AttributionProcedure・InvestigationRecord | 記録の決めの節 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| HeapMapCore | 道具・核 | 出来事の状態に経路の表・窓の前の解放・生き残り・目印を足す | 1.1, 1.2, 1.4, 4.2, 6.3 | なし（純粋） | Service, State |
| TalkReading | 道具・核 | トークの周期・時刻の対応・まとめと印・新しい書き出しの文字 | 1.2, 1.3, 1.8, 1.9, 3.2, 3.5, 4.1, 4.2, 6.4 | HeapMapCore (P0) | Service |
| HeapMapEntry | 道具・入口 | xperf の起こし・引数・欠け・ファイルと端末 | 1.5, 1.7, 1.8, 2.5, 7.2 | xperf (P0)・TalkReading (P0)・HeapSymbols (P1) | Batch |
| HeapSymbols | 道具・入口の下（分かれ道 S だけ） | 要る番地だけを名前へ | 1.7 | dbghelp.dll (P1) | Service |
| ReadSpeedBranch | 調べの手順 | 最初の記録で遅い側を測り道を選ぶ | 1.7 | HeapMapEntry (P0) | — |
| SelfCalibration | 道具・自己較正 | 新しい読みの既知の入力と期待の文字・既存の緑 | 1.4, 1.6 | HeapMapEntry (P0) | Batch |
| StackRigRun | 道具・走り | 経路つきの rig の走り 1 本を 1 コマンドで | 2.2, 2.3, 2.4, 7.2 | heap-trace.ps1 (P0)・invoke-perf-run.ps1 (P0) | Batch |
| ToolHousekeeping | 道具・文 | 見出し・既定の道・全体テストへの登録・README | 7.8, 1.6 | perf-loop.ps1 (P1) | — |
| RunProcedure | 調べの手順 | 組み・仲介役・走り・走り直し・片付け | 2.1, 2.5, 2.6, 7.1〜7.4 | 開発者（管理者の操作）(P0) | — |
| AttributionProcedure | 調べの手順 | 項目 1 → 2 → 3 の判定表 | 3.1〜3.8, 4.1〜4.6, 7.9 | TalkReading の書き出し (P0) | — |
| FixPolicy | 直し | 直しの選び方と制約 | 3.6, 4.3, 5.1〜5.5, 5.8, 7.5〜7.7 | AttributionProcedure (P0) | — |
| CagePlan | 直し・檻 | 直した道を数で固定 | 5.6, 5.7, 5.9, 5.10, 6.6 | alloc-count-kit (P0) | — |
| InvestigationRecord | 記録 | 走り・測り・判定表・完了・コマンド | 2.6, 3.7, 4.5, 6.7, 7.9 | — | — |
| CompletionJudgment | 調べの手順 | 変えない式と判定表で完了を決める | 6.1〜6.7, 7.4 | AttributionProcedure (P0)・CagePlan (P0) | — |

### 道具・核

#### HeapMapCore（`tools/perf/heap_map.py`）

| Field | Detail |
|-------|--------|
| Intent | 窓の中の全部の確保に経路を結び、窓の前の解放・生き残り・描画の目印を状態として持つ |
| Requirements | 1.1, 1.2, 1.3, 1.4, 4.2, 6.3, 6.4 |

**Responsibilities & Constraints**
- 段の式（`steps`・`_step`・`_attribute`・`_at_peak`）と `classify` の規則は変えない。`render_steps`・`render_pins`・`render_extents` の文字の形も変えない。
- 経路は全部の確保に結ぶ（今の「新しい範囲の塊だけ」をやめる）。確保の経路は解放の時に捨て、新しい範囲の塊（`_kept`）と描画の目印だけは経路の表の番号に替えて持つ。窓の中の数百万件の経路を個別に持ち続けない。
- 窓の前の解放: `_free` が `_live` に無い番地を受けたら数える。`HeapRealloc` の古い番地なら `OldSize` を大きさとして数え、生きている量から引く。生きている量（`live_kb`）は「窓の始めからの差」になる。
- 生き残り＝読み終えた時の `_live` の全部（窓の中で確保し、記録の終わりまで生きている塊）。新しい範囲に入ったか（`range_idx is not None`）を持つ。
- 描画の目印: 確保の経路に描画の API の像（`d2d1.dll`・`d3d11.dll`・`dxgi.dll`・`dcomp.dll`）があり、その外側に areka.exe のフレームがあるものを、時刻・スレッド・経路の表の番号で持つ。
- 名前は読み終えてから付ける（経路の表の `name`）。分かれ道 S では入口が名前の解き手を渡す。
- 経路ごとの生きている量の控え: 入口が渡した控えの時刻（`snapshot_ms`）を出来事が越えたとき、その時の `_live` を経路の表の番号ごとに数と量へまとめて持つ。再確保や表の作り替え（新しく確保して古いのを解放）で 1 つの入れ物が育つ場合は、生き残りが最後の 1 塊になり大きさも変わるので、生き残りのまとめでは映らない。量の並びで映す。核は控えの時刻の意味（トークの始まり）を知らない。

**Dependencies**
- Inbound: HeapMapEntry・TalkReading — 出来事を渡し、結果を読む (P0)
- Outbound: なし
- External: なし

**Contracts**: Service [x] / State [x]

##### Service Interface
```python
GRAPHICS_IMAGES: frozenset[str]  # {"d2d1.dll", "d3d11.dll", "dxgi.dll", "dcomp.dll"}

@dataclasses.dataclass(frozen=True)
class PrewindowFrees:
    count: int          # 窓の前に確保された塊の解放の数（大きさの分からないものを含む）
    known_count: int    # そのうち大きさの分かった数（HeapRealloc の OldSize）
    known_bytes: int    # その大きさの合計（生きている量から引いた分）

@dataclasses.dataclass(frozen=True)
class Survivor:
    address: int
    size: int
    thread_id: int
    alloc_ms: float
    stack_id: int | None      # 経路の行が来なかった確保は None
    path: str                 # classify の名前（経路なしは "(no stack)"）
    path_class: PathClass
    in_new_range: bool

@dataclasses.dataclass(frozen=True)
class DrawMark:
    t_ms: float
    thread_id: int
    stack_id: int

class StackTable:
    def intern(self, frames: Sequence[str]) -> int: ...           # 同じ並びは同じ番号
    def frames(self, stack_id: int) -> tuple[str, ...]: ...        # 解き手を通した後の並び
    def name(self, stack_id: int) -> tuple[str, PathClass]: ...    # classify(frames)
    def set_resolver(self, resolve: Callable[[Sequence[str]], dict[str, str]]) -> None: ...

@dataclasses.dataclass(frozen=True)
class LiveSnapshot:
    t_ms: float
    by_stack: Mapping[int, tuple[int, int]]   # 経路の表の番号 → (数, バイト)。経路なしは -1

class HeapMap:
    def __init__(self, *, snapshot_ms: Sequence[float] = ()) -> None: ...   # 渡さなければ控えを取らない（今の振る舞い）
    stacks: StackTable
    def live_snapshots(self) -> list[LiveSnapshot]: ...   # 時刻の順
    def prewindow_frees(self) -> PrewindowFrees: ...
    def survivors(self) -> list[Survivor]: ...       # 確保の時刻・番地の順
    def draw_marks(self) -> list[DrawMark]: ...      # 時刻の順
    def last_event_ms(self) -> float: ...
```
- Preconditions: 出来事は記録の時刻順に `apply`／`add_stack` へ渡す。`survivors`・`draw_marks`・`stacks.name` は読み終えた後（解き手を渡す道では渡した後）に呼ぶ。
- Postconditions: `steps()` の結果は、経路を全部の確保に結ぶ前と同じ入力で同じ（既存の自己較正の期待の文字が変わらない）。
- Invariants: 種別は像の名だけで決まり、名前の解き手の有無で変わらない。生き残りは `_live` と一致し、新しい範囲の留め具（pins）はすべて生き残りに含まれる。

**Implementation Notes**
- Integration: `stack_targets()` はほぼ常に空でなくなり、入口の「解かずに数える」速い道は効かなくなる。速さは ReadSpeedBranch で扱う。
- Validation: 新しい場合（窓の前の解放 2 種・古い範囲の生き残り・経路の表の共有・目印）を自己較正に足す。
- Risks: 1 ファイル 1,000 行の目安（今 361 行）に収める。

#### TalkReading（`tools/perf/heap_talks.py`）

| Field | Detail |
|-------|--------|
| Intent | `run.log` のトークの区切りと ETL の時刻を合わせ、生き残りを周期へ分けてまとめ、印を付けて書き出しの文字を返す |
| Requirements | 1.2, 1.3, 1.8, 1.9, 3.2, 3.5, 4.1, 4.2, 6.4 |

**Responsibilities & Constraints**
- 純粋（ファイルも端末も触らない）。同じ入力から同じ文字。
- 時刻の対応の源は `xperf -a tracestats` の `Start time (UTC)`（`YYYY/MM/DD:hh:mm:ss.fffffff`）。dumper の `TimeStamp` は記録の始めからの µs として、`ETL の ms = (UTC − Start time) × 1000`。
- 範囲の確かめ: `Start time ≤ trace_start_utc ≤ Start time + 600 秒`（仲介役の始めの待ちの上限）、かつ `Start time + 最後の出来事 ≤ trace_stop_utc`。外れたら欠け `time_alignment`。
- 0 の一致の確かめ（目印）: トークごとに、台本の受け取りの経路（SHIORI の返りを受けて台本を持つ areka.exe の関数。最初の記録の `heap-map-stacks.txt` で名前を決め、`heap_talks.py` の定数に置く）を持つ確保の最初の 1 つを目印とし、`steady_talk` の時刻との差を取る。差の中央値の絶対値が 1 秒以内（境の近くの生き残りを数える幅と同じ）なら `source=tracestats` のまま、超えれば中央値だけ時刻をずらして `source=tracestats+marker` とする。窓の中のトークの半分より多くで目印が見つからなければ、確かめをせず `zero_checked=0` と書く（欠けにはしない。範囲の確かめは別に効いている）。
- トークの区切り: `event="steady_talk"` の行（`talk_id` と時刻）と `event="steady_talk_done"` の行。`steady_talk_replace`・`steady_talk_done_close` は周期の区切りに使わない。
- 周期: c0＝窓の頭から最初のトークの始まりまで（「最初の周期の前」）、c1..cN＝窓の中のトーク k の始まりから次のトークの始まり（最後は記録の終わり）まで。窓の中のトークの始まりが 3 回に満たなければ欠け `talks_in_window`。
- まとめの鍵は（種別・大きさ・経路の名前）。周期ごとの数の並び・在る周期の数（`present`）・印（`growing`／`high-water`／`once`）・その鍵に入った経路の表の番号を出す。
- 印の規則: 周期の並び c0..cN のうち最後の 2 つを除いた周期（c0..cN-2）で数が 0 でない周期が 2 つ以上なら `growing`。それが 0 で最後の 2 周期に在れば `high-water`。それ以外は `once`。
- 量の並び: 控えの時刻は、窓の中のトークの始まりそれぞれの 5 秒前（トークの後の待機の中。0 の合わせのずれが数秒あっても待機の中に収まる）。入口は `tracestats` の時刻と `run.log` から読む前に控えの時刻を決めて核へ渡す。控えを（種別・経路の名前）でまとめ（大きさを鍵に入れない）、量の並びが最後の 2 周期の控えを除いて 2 回以上増え、一度も減らないものに `growing-live` の印を付ける。`growing_areka_groups` は `growing` と `growing-live` の areka の側のまとめを合わせて数える。
- 生き残りの行ごとに、同じ周期の中で直前の描画の目印の名前と差（ms）を書く（無ければ `-`）。目印の名前は「描画の API の像のすぐ外の areka.exe のフレーム」と「その外の `::bindings::` を含まない最初の areka.exe のフレーム」を `<` でつなぐ。
- 書き出しの頭に、対応の源・`Start time (UTC)`・範囲の確かめの数・見込みの誤差（dumper 1 µs・`Start time` 100 ns・`run.log` 1 µs の桁と、0 の一致を記録で確かめたかの印）を書く（1.9）。周期の境の ±1 秒に確保された生き残りの数も書く（誤差が帰属を変えうる数）。

**Dependencies**
- Inbound: HeapMapEntry (P0)
- Outbound: HeapMapCore — 生き残り・目印・経路の表 (P0)

**Contracts**: Service [x]

##### Service Interface
```python
@dataclasses.dataclass(frozen=True)
class TalkMark:
    talk_id: int | None
    utc: datetime

@dataclasses.dataclass(frozen=True)
class TraceMeta:
    trace_start_utc: datetime
    trace_stop_utc: datetime

@dataclasses.dataclass(frozen=True)
class TimeBase:
    etl_start_utc: datetime
    source: Literal["tracestats", "tracestats+marker"]
    offset_ms: float           # 目印の中央値で合わせた量（合わせなければ 0）
    def to_ms(self, utc: datetime) -> float: ...
    def to_utc(self, t_ms: float) -> datetime: ...

@dataclasses.dataclass(frozen=True)
class Cycle:
    index: int                 # 0 は最初の周期の前
    talk_id: int | None
    start_ms: float
    done_ms: float | None

Label = Literal["growing", "high-water", "once"]

@dataclasses.dataclass(frozen=True)
class SurvivorGroup:
    path_class: PathClass
    size: int
    path: str
    per_cycle: tuple[int, ...]
    present: int
    label: Label
    stack_ids: tuple[int, ...]

def read_etl_start(tracestats_text: str) -> datetime | None: ...
def read_talk_marks(run_log_text: str) -> tuple[list[TalkMark], list[datetime]]: ...   # (始まり, 終わり)
def read_trace_meta(heap_trace_text: str) -> TraceMeta | None: ...
def check_alignment(base: TimeBase, meta: TraceMeta, last_event_ms: float) -> list[str]: ...  # 欠けの名前
@dataclasses.dataclass(frozen=True)
class ZeroCheck:
    checked: bool
    marker_count: int
    median_ms: float | None
    spread_ms: float | None    # 差の最大 − 最小

def check_zero(base: TimeBase, starts: Sequence[TalkMark], marker_ms: Sequence[float]) -> tuple[TimeBase, ZeroCheck]: ...
def cycles_in_window(base: TimeBase, starts: Sequence[TalkMark], dones: Sequence[datetime],
                     last_event_ms: float) -> list[Cycle]: ...
def cycle_of(cycles: Sequence[Cycle], t_ms: float) -> int: ...
def label_of(per_cycle: Sequence[int]) -> Label: ...

@dataclasses.dataclass(frozen=True)
class PathLiveGroup:
    path_class: PathClass
    path: str
    bytes_per_snapshot: tuple[int, ...]
    growing_live: bool
    stack_ids: tuple[int, ...]

def snapshot_times(base: TimeBase, starts: Sequence[TalkMark], window_start_ms: float) -> list[float]: ...
def group_path_live(hm: HeapMap) -> list[PathLiveGroup]: ...
def growing_live_of(bytes_per_snapshot: Sequence[int]) -> bool: ...
def group_survivors(survivors: Sequence[Survivor], cycles: Sequence[Cycle]) -> list[SurvivorGroup]: ...
def render_survivors(hm: HeapMap, base: TimeBase, cycles: Sequence[Cycle], alignment: Sequence[str]) -> str: ...
def render_talks(groups: Sequence[SurvivorGroup], cycles: Sequence[Cycle], frees: PrewindowFrees) -> str: ...
def render_stacks(hm: HeapMap, stack_ids: Iterable[int]) -> str: ...
```
- Preconditions: `check_alignment` が空を返し、`cycles_in_window` の周期が 4 つ以上（c0 と窓の中のトーク 3 回以上）。
- Postconditions: どの生き残りもちょうど 1 つの周期に入る。まとめの数の合計は生き残りの数と一致する。

#### HeapMapEntry（`tools/perf/heap-map.py`）

| Field | Detail |
|-------|--------|
| Intent | 記録を読む 1 コマンド。xperf を起こし、核とトークの読みを通し、ファイルと ASCII の数行を出す |
| Requirements | 1.5, 1.7, 1.8, 2.5, 7.2 |

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger:
  - `python tools/perf/heap-map.py <heap.etl> --out <dir> [--symbol-path <dir>] [--run-dir <dir>] [--step-gap-sec 5] [--bins …]`
  - `python tools/perf/heap-map.py --dump <dumper.txt> --tracestats <file> --out <dir> [--run-dir <dir>] […]`
  - `python tools/perf/heap-map.py --selftest`
- Input / validation:
  - 今の検査に加え、`--run-dir` は `run.log` と `heap-trace.txt` を持つフォルダであること（無ければ終了コード 3）。`--run-dir` と `--no-stack` は一緒に使えない（終了コード 3）。
  - `--run-dir` を渡したとき、`tracestats` の `Start time (UTC)` が無ければ欠け `etl_start_time`、`run.log` にトークの始まりが読めなければ `talk_marks`、`heap-trace.txt` の時刻が読めないか範囲に外れれば `time_alignment`、窓の中のトークが 3 回に満たなければ `talks_in_window`。どれも終了コード 4 でファイルを書かない（1.8）。
- Output / destination:
  - `--run-dir` が無いとき: 今の 4 ファイルを今と 1 字も違わない文字で書く。
  - `--run-dir` があるとき: 4 ファイル＋`heap-map-survivors.txt`・`heap-map-talks.txt`・`heap-map-stacks.txt`。`heap-map-summary.txt` の 1 行目と端末の最後の行の `HEAP-MAP RESULT` の末尾（`no_stack_mode=` の後・`out=` の前）に `talks=<n> survivors=<n> growing_groups=<n> growing_live_groups=<n> growing_areka_groups=<n> high_water_groups=<n> prewindow_frees=<n> prewindow_frees_unknown=<n> read_sec=<n>` を足す。
  - 進みの行: `HEAP-MAP READ …` と `HEAP-MAP SCANNED lines=… sec=… lines_per_sec=… cpu_sec=…`（`cpu_sec` は Python の CPU 秒）。分かれ道 S では `HEAP-MAP SYMBOLS addresses=<n> sec=<n>` を 1 行足す。どれも ASCII。
- Idempotency & recovery: `--out` が在れば断る（今のまま）。失敗はファイルを書かず、`HEAP-MAP RESULT code=<n> … missing=<名前,…>` を出す。

**Implementation Notes**
- Integration: `talk_rig.py` が読む欄（`code`・`steps`・`lost_buffers`・`lost_events`・`missing`）の名前と並びは変えない。
- Validation: 入口の自己較正（`case_entry`・`case_fixtures`）を新しい見本で足す。
- Risks: 経路を全部の確保に結ぶので、ReadSpeedBranch の結果しだいで dumper の起こし方が変わる。

#### HeapSymbols（`tools/perf/heap_symbols.py`・分かれ道 S を採ったときだけ）

| Field | Detail |
|-------|--------|
| Intent | 記号なしの dumper の経路の番地のうち、要る物（生き残り・新しい範囲の塊・目印の経路）だけを名前へ解く |
| Requirements | 1.7 |

**Responsibilities & Constraints**
- dumper の `I-DCStart`／`I-Start` の行（`BaseAddr`・`EndAddr`・`FileName`）から、測る pid の像の基の番地を集める。
- `ctypes` で `dbghelp.dll` の `SymInitializeW`（検索の道は `--symbol-path` だけ・記号のサーバーを使わない）・`SymLoadModuleExW`（像を観測した基の番地へ）・`SymFromAddrW` を呼び、`像!名前` の文字を返す。PDB の無い像は DbgHelp の書き出しの表（export）の名前か、今の xperf と同じ `像!0x…` の形。
- 核の経路の表に解き手として渡す（`StackTable.set_resolver`）。解いた番地の数と秒を `HEAP-MAP SYMBOLS` の行に出す。

**Contracts**: Service [x]
```python
@dataclasses.dataclass(frozen=True)
class ImageSpan:
    base: int
    end: int
    path: str

def read_image_spans(lines: Iterable[str], headers: Mapping[str, Sequence[str]], pid: int) -> list[ImageSpan]: ...
def make_resolver(spans: Sequence[ImageSpan], search_path: Path) -> Callable[[Sequence[str]], dict[str, str]]: ...
```
- 前提の確かめ（ReadSpeedBranch の中）: 記号なしの dumper の `Stack` の行の `Image!Function` の形（像の名と番地が出るか）を最初の記録で見て、ここでの読み方を決める。

### 道具・走り

#### StackRigRun（`tools/perf/talk-rig.ps1 -WithStack`）

| Field | Detail |
|-------|--------|
| Intent | 経路つきの rig の走り 1 本を、温め 4 分・窓 2 分・トークの間隔 10 秒・トークありだけで起こし、トークの読みつきで読む |
| Requirements | 2.2, 2.3, 2.4, 7.2 |

**Contracts**: Batch [x]
- Trigger: `pwsh -NoProfile -File <worktree>\tools\perf\talk-rig.ps1 -BinDir <dir> -Name <名> -WithStack`
- Input / validation: 今の検査（`-BinDir` の組・検体・名前・出力先が `target\` の下で無いこと）。`-WithStack` と `-TalkOnly`・`-OffRun`・`-HourPerTalkKb`（0 より大）の組み合わせは `with_stack_single_run` で断る（終了コード 3）。
- 振る舞い: 実行体の組を `bin-on\`、検体を `ghost-on\`（間隔 10 秒・保存を消す）へ写し、`heap-trace.ps1 -Broker -Profile rig -BinDir … -DelayMinutes 4 -TraceMinutes 2 -OutDir <out>\on` を起こす（トークなしの走りは起こさない）。終わったら `heap-map.py <on>\heap.etl --out <on>\heap-map --symbol-path <out>\bin-on --run-dir <on>` で読む。`talk_rig.py` は起こさない。
- Output: 置き場 `<worktree>\target\perf\talk-rig\<Name>\`。最後の行 `TALK-RIG RESULT code=<n> name=<名> mode=stack heap_map_code=<n> heap_map=<dir>`（heap-map の `HEAP-MAP RESULT` の行はその前にそのまま出す）。終了コード 0（読めた）／4（heap-map の欠け）／1（走りか読みの失敗）／3（引数）。
- 止め（2.3）は既存の `heap-trace.ps1` の「窓の後の最初の `steady_talk_done` を見たらすぐ止めを頼む」をそのまま使う。窓 4＋2 分は rig の上限（`Get-WindowArgsReason` の 780 秒）に収まる。

#### ToolHousekeeping

| Field | Detail |
|-------|--------|
| Intent | 触る道具の古い記述と既定の道を直し、自己較正を全体テストに載せ、説明を合わせる |
| Requirements | 7.8, 1.6 |

- `heap-trace.ps1`: 見出しの 2 行目（`spec: idle-memory-growth（…）`）を外し、1 行目の記述で足りる形に。既定の出力先 `target\perf\heap-trace\heap-1`。使い方の例の `\target\perf\<spec>\<run>` を `\target\perf\heap-trace\<run>` に。
- `talk-rig.ps1`: 見出しの `spec: idle-talk-growth（TalkRigLauncher）` を外す。置き場 `target\perf\talk-rig\<Name>\`（見出しの置き場の説明も）。`-WithStack` の説明を新しい形に。
- 端末の文の確かめ: 変える文は `TALK-RIG STACK`（廃止し `TALK-RIG RESULT … mode=stack` へ）と `HEAP-MAP SCANNED`（欄を足す）だけ。どちらも読む相手が無いこと（`u{XXXX}` を解いた grep を含め）を変える前に確かめ、記録に書く。
- `perf-loop.ps1` の `$SELFTEST_TOOLS` に 2 行を足す: `[pscustomobject]@{ Task = 'heap-trace'; Kind = 'ps'; File = 'heap-trace.ps1'; Arguments = @('-SelfTest') }` と `talk-rig` の同じ形。
- `README.md` §20〜22 を新しい既定の道・選び・書き出しに合わせる。

### 調べの手順

#### ReadSpeedBranch（読み 5 分の当て方）

- 最初の記録（今の main の実行体・`heap-base`）で、System Flows の 3 つの時間を測り、分かれ道を選ぶ。⑴ と ⑵ は記録を取ったらすぐ測り、⑵ ≥ 300 秒ならその場で裁定を仰ぐ。⑶ は TalkReading と HeapMapCore の正しさの直しを入れた後に測る（速さの分かれ道は正しさに触らない）。
- 分かれ道 S: dumper から `-symbols` を外し、HeapSymbols で要る番地だけを解く。経路の表の名前の規則は変わらないので、段・生き残りの書き出しは同じ記録で記号ありの読みと同じ文字になることを 1 回確かめる。
- 分かれ道 P: 入口の `Stack` の行の解きを軽くする（区切りで割らずに、dumper の決まった桁で時刻・スレッド・番号を切り出す。経路の文字はそのまま渡す）。核の受け口（`add_stack`）は変えない。
- 裁定（2026-12-11）: ⑵ が 1467 秒で床が 300 秒を超えたため S・P は当てず、窓 2 分の記録と読み約 10 分の目標へ変えた（Performance & Scalability）。トークの間隔は 10 秒（pasta の `virtual_dispatcher.lua` の `resolve` が `talk_interval_min`／`max` を 10 秒未満なら 10 へ上げるので、それより短くできない）。
- どちらを当てても 300 秒に届かないとき: 3 つの時間・当てた後の時間を記録に書き、開発者の裁定を仰ぐ（1.7）。仰いでいる間も、帰属（AttributionProcedure）はその読みの書き出しで進める。

#### RunProcedure（組み・仲介役・走り・片付け）

- 組み（2.1）: 作業木の根で `$env:CARGO_PROFILE_RELEASE_DEBUG = 'line-tables-only'` を置いて `cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc` を走らせ、`target\perf\talk-rig\exe-<印>\` に `areka.exe`・`areka.pdb`・`areka-shiori-host.x86.exe`（i686 の `areka-shiori-host.exe` を改名）と `sha256.txt`（3 つの sha256）・組んだ commit を置く。`Cargo.toml` と本番の組み方は変えない。
- 仲介役（7.3）: 最初の記録の前に、開発者に管理者の操作として次を頼み、`%LOCALAPPDATA%\areka-heap-trace\install.txt` の最後の行が `HEAP-TRACE-BROKER INSTALL RESULT code=0` で、`schtasks /query /tn areka-heap-trace` が在ることを確かめてから記録を取る。
  - `Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1'`
  - 退き道（仲介役の書き換え）に入ったときだけ、パスをこの作業木の `C:\home\maz\git\areka\.claude\worktrees\kiro-start-idle-talk-growth-followup-c8d64a\tools\perf\heap-trace-broker-install.ps1` にして頼む。
- 走り（2.2・7.1）: `pwsh -NoProfile -File C:\home\maz\git\areka\.claude\worktrees\kiro-start-idle-talk-growth-followup-c8d64a\tools\perf\talk-rig.ps1 -BinDir <exe の組> -Name heap-<印> -WithStack`。排他テストの机・伝言・画面の帯は使わない。走っている間は待たずに次の直しの実装やレビューを並べる。
- 走り直し（2.5）: 終了コード 4（失った buffer・event・トークの区切り・時刻の対応・窓の中のトークの数）は判定に使わず、欠けを記録に書いて同じ組で走り直す。
- 片付け（7.4）: 完了の時に、開発者に `Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1','-Uninstall'`（入れたのが作業木の install なら同じパスで）を渡す。

#### AttributionProcedure（項目 1 → 2 → 3）

- 入力: 直した読みの書き出し 7 ファイルと、必要に応じて `xperf -range` の 1 ms の書き出し（分かれ道 S でも記号つきで読める）。
- 項目 1（3.2）: すべての段と、`present` が 2 以上のまとめのそれぞれを、持ち主（どの部品のどの物か）・確保の場所（`heap-map-stacks.txt` の関数の名の分かる経路）・寿命（周期の並び・確保の時刻・解放の有無）で判定表に書く。`growing` のまとめが無い、または全部を持ち主へ帰したことで閉じる。上流の 1 時間の走りの数とは合わせない。
- 仕組みの確かめ（3.3・3.4）: 持ち主ごとに解放・使い回し・定期的な回収の仕組みと、それが待機の中で起きるかを確かめる。外の crate は cargo の registry の写しのソースで確かめる。上限と仕組みの根拠が揃えば「リークでない」。
- 上流の判定の引き継ぎ（3.7）: 上流の 4 節の持ち主（字の幅の控え・`ComposeCache`・bevy の entity の番号の表・通り道の塊ほか）は、新しい読みで上限を超えて増えるか回収が待機の中で起きない根拠が出たときだけ判定し直し、そうでなければ「引き継ぎ」と書く。
- reactor・通知領域（3.8）: 同じ表に書き、同じ基準で判定する。
- 項目 2（4.1〜4.6）: `class=external-thread` のまとめの印と周期の並びで増えるかを書く。生き残りの行の `prev_draw` で直前の描画の呼び出しを書く。増えなければ根拠つきで直す対象から外し、増えてきっかけの呼び出しを見た目を変えずに減らせるなら FixPolicy へ、減らせなければ根拠と詰められない理由を書いて次へ進む（開発者の判断は 6.7）。ドライバの中は観測の数・大きさ・寿命・時刻だけで書く。
- 目印の退き道: 外のスレッドの `growing` のまとめがあり、その生き残りの多くに同じ周期の中の `prev_draw` が無いときだけ、仲介役に DXGI の提供元を足して提示の時刻を記録に入れる道へ進む（仲介役の書き換え・この作業木の install の入れ直し・自己較正の追加）。
- 項目 3（3.5・3.6）: 生き残りの 479 B で経路に `SurfaceComposite::storage` を持つ物の周期の並びを確かめる。増えていれば、大きさが変わる描画面が控え（`spare`）を通らない道（`render_surface` の `take_composite().filter(made_by)` が外れる道など）を特定し、FixPolicy へ渡す。
- 判断は止まらずに推奨案で決め、記録の決めの節に書く。聞くのは答えで作業が変わる裁定と管理者の操作だけ（7.9）。

#### CompletionJudgment

- 直しが入ったら（入らなければ最初の記録をそのまま）直しの後の実行体で同じ組み方の記録 `heap-final` を取り、同じ読みで読む。
- `areka_steps=0`（6.1）か、残る段のすべてを判定表で上限と仕組みの根拠つきで示す（6.2）のどちらかで閉じる。最後の 1〜2 トークの塊と通り道の今の塊が留め具に残るのは今の式の作りなので、6.2 の道を普通の道として扱う。
- 完了の判定に、`growing_areka_groups=0`（または `growing` の areka の側のまとめがどれも仕組みを持つ根拠）（6.4）、外のスレッドの段の扱い（6.5）、檻の緑（6.6）を書く。式・1 時間の走り・CPU・仕掛けの数は使わない（6.3）。
- 示せない段の直しと `heap-final` の取り直しは 2 周まで（`heap-final` と取り直し 1 本）。2 周目でも示せない段が残れば、それ以上回さず 6.7 へ進む。
- どれにも届かない段が残れば、持ち主・確保の場所・寿命・根拠・直しの案を重点改修項目として記録に書き、開発者に完了かどうかと続きの spec を委ねる（6.7）。
- 仲介役を外すコマンドを渡す（7.4）。

### 直し

#### FixPolicy

- 直す対象: 判定表で「解放・使い回し・定期的な回収のどの仕組みも無い」と決まった、areka 自身の確保か areka が呼ぶ外の部品の中の確保（5.1）と、外のスレッドの増える塊のきっかけの呼び出しで、見た目を変えずに減らせるもの（4.3）。
- 選び順: ⑴ 写す物を安くする（読むだけの情報を写さず共有・`Copy`・借用）⑵ 作り直しを止めて使い回す（上限つき）⑶ 解放の仕組みを持たせる（5.2）。1 フレーム遅らせる直しは取らない（5.3）。外の crate は公開の型で areka の側に組む（5.4）。上限のある控え・定期的に回収される物は直さない（5.5）。
- 見える振る舞い（5.8）: トークの文字・選択肢・字の装飾・箱の文字・字の現れ方、文字の出る時刻と順、バルーンの時間切れとその後、SHIORI へ送るイベントと返った台本の再生を変えない。触る道を固定する試験が無ければ、直しの前の振る舞いを固定する試験を先に足す（5.9）。
- 制約（7.5〜7.7）: `Cargo.toml`・`Cargo.lock` を触らない。直す所が同じウェーブのほかの spec の持ち物なら直さず、直しの中身（持ち主・場所・案・檻の形）を相手の brief へ申し送り、相手の着地の後に直す。`crates/wintf/src/ecs/dola/` に触らない。
- 見込みの候補: 479 B が増えていれば `crates/wintf/src/ecs/graphics/systems/render.rs` の作り直しの道と `composite.rs` の `reuse`／`spare`。

#### CagePlan

- 形 1（Rust の確保に映る道）: `alloc-count-kit` と `crates/areka/src/runtime_tests/` の足場で、温めの後の同じトークで残る量 0 を数として明示に書き、確保を 1 つ足すと赤になる較正を持たせる（5.6）。
- 形 2（D2D・DWrite・ドライバの中の確保やそのきっかけの呼び出し）: 温めの後の同じトークで作る回数・呼ぶ回数を数として明示に書いて固定し、1 つ足すと赤になる較正を持たせる。数え方は直しの場所で選ぶ: `composite_reuse_tests.rs` と同じ絵の同一性の数えで足りればそれを使い、足りなければ `wintf` の中に `cfg(test)` の数え口を 1 つだけ置く（今は置かない）。
- 既存の檻（待機の毎フレームの確保 0・トークの残骸 0・高水位・上流の 3.2・3.3・3.4 の檻）は変えず緑のまま（5.7）。直しのたびにワークスペースの既存の試験を緑のまま保ち（5.10）、完了の前に全体テストで確かめる（6.6）。

#### InvestigationRecord（`.kiro/specs/idle-talk-growth-followup/results/record.md`）

- 節: 1 走りの一覧（名前・実行体の sha256 と組んだ commit・窓・窓の中のトークの回数・失った buffer と event・`HEAP-MAP RESULT` の行・`TALK-RIG RESULT` の行）／2 読みの速さの測りと選んだ道／3 時刻の対応の確かめ（0 の一致・目印の差・境の近くの生き残りの数）／4 項目 1・2・3 の帰属／5 判定表（上流の 4 節と同じ欄: 持ち主・確保の場所・寿命・解放の仕組み・使い回しの仕組み・定期的な回収・待機の中で起きるか・判定・根拠、と「引き継ぎ」の印）／6 直しの一覧と申し送り／7 完了の判定／8 重点改修項目（届かなかったとき）／9 決めの記録（推奨案で決めた判断）／10 開発者へのコマンド（仲介役の入れ直しと外し）。
- 大きな物（ETL・dumper の文字・走りの根）は置かない。書き出しは要る行の抜き出しだけ（7.2）。

## Data Models

### 書き出しの形（`--run-dir` を渡したときに足す 3 ファイル）

**`heap-map-survivors.txt`**（UTF-8・行は `\n`）
```
alignment source=<tracestats|tracestats+marker> etl_start_utc=<ISO> trace_start_utc=<ISO> trace_stop_utc=<ISO> start_lead_sec=<n> stop_margin_sec=<n> zero_checked=<0|1> markers=<n> marker_median_ms=<n|-> marker_spread_ms=<n|-> offset_ms=<n>
alignment error dumper_us=1 start_100ns=1 run_log_us=1 near_boundary_survivors=<n>
cycle <k> talk_id=<id|-> start_ms=<ms> start_utc=<ISO> done_ms=<ms|-> survivors=<n> bytes=<n>
survivor cycle=<k> talk_id=<id|-> alloc_ms=<ms> alloc_utc=<ISO> size=<n> thread=<tid> class=<class> range=<new|old> stack=<id|-> prev_draw=<名前|-> prev_draw_ms=<差|-> path=<名前>
```
- 並び: `cycle` の行は周期の順、`survivor` の行は確保の時刻・番地の順。

**`heap-map-talks.txt`**
```
prewindow_frees count=<n> known=<n> known_bytes=<n> unknown=<n>
rule growing=present_in_2plus_of_cycles_except_last_2 high_water=only_last_2 cycles=<N+1> growing_live=rises_2plus_never_falls_except_last_2 snapshot_lead_sec=5 pathlive_min_bytes=1024
group label=<growing|high-water|once> class=<class> size=<n> present=<n> count=<n> bytes=<n> cycles=<c0>,<c1>,…,<cN> stacks=<id>,<id>,… path=<名前>
pathlive label=<growing-live|-> class=<class> bytes=<b1>,<b2>,…,<bN> stacks=<id>,<id>,… path=<名前>
```
- 並び: `group` は印（growing → high-water → once）・種別・大きさの降順・経路の名前。`pathlive` は印（growing-live が先）・種別・最後の量の降順・経路の名前。`pathlive` の行は量が一度でも 1 KB を超えたまとめだけ（`rule` の行に閾値を書く）。

**`heap-map-stacks.txt`**
```
stack <id> class=<class> name=<名前>
  <内側から 1 フレームずつ・像!関数>
```
- 生き残りと目印が指す番号だけ。番号の順。

### `HEAP-MAP RESULT` の行
- 今の欄（変えない）: `code steps areka_steps external_steps unpinned_steps no_stack_steps lost_buffers lost_events missing no_stack_mode`。
- 末尾に足す欄（`--run-dir` のときだけ）: `talks survivors growing_groups growing_live_groups growing_areka_groups high_water_groups prewindow_frees prewindow_frees_unknown read_sec`。`growing_areka_groups` は種別が `areka`・`areka-called`・`unknown` の `growing` のまとめと `growing-live` のまとめの数。
- `missing=` に足す名前: `etl_start_time`・`talk_marks`・`time_alignment`・`talks_in_window`。

### `heap-map-extents.txt` の `live_kb`
- 「窓の中で確保されて生きている量 − 窓の前の確保のうち大きさの分かった解放」の窓の始めからの差。大きさの分からない解放は引かず、数は `heap-map-talks.txt` と RESULT の欄に出す。今の見本は窓の前の再確保を含まないので文字は変わらない。

## Error Handling

### Error Strategy
- 読み: 欠けは止めて名前を挙げる（終了コード 4・ファイルを書かない）。引数と前提の誤りは 3、xperf と記録の読めない失敗は 1（今のまま）。部分の結果を判定に使える形で出さない（1.8）。
- 走り: `heap-trace.ps1` の今の扱い（途中の失敗でも記録を必ず止める）を変えない。`talk-rig.ps1 -WithStack` は heap-map の 4 を 4 で返し、走り直しの印にする。
- 分かれ道 S の記号の解き: `dbghelp.dll` が読めない・像が見つからないときは、その番地を今の xperf と同じ `像!0x…` の形のまま残し、解けなかった番地の数を `HEAP-MAP SYMBOLS` の行に出す（areka.exe の番地が 1 つでも解けなければ終了コード 1。名前の無い経路で帰属を書かない）。

### Monitoring
- 端末: `HEAP-MAP READ`・`HEAP-MAP SCANNED … cpu_sec=…`・（S）`HEAP-MAP SYMBOLS …`・`HEAP-MAP RESULT …`・`TALK-RIG RESULT …`。どれも ASCII。
- 記録: 走りごとの結果の行と測りの数を記録の 1・2 節に写す。

## Testing Strategy

- 核の単体（`heap_map_selftest.py` に足す）:
  - 窓の前の解放: `HeapFree` の知らない番地は `count` に入り生きている量を変えない。`HeapRealloc` の知らない古い番地は `known_bytes` に `OldSize` が入り生きている量から引かれる（1.1）。
  - 古い範囲と新しい範囲の生き残り: 新しい範囲の外の確保も経路つきで生き残りに出て `in_new_range=False`、範囲の中の留め具はすべて生き残りに含まれる（1.2）。
  - 経路の表: 同じ並びは同じ番号・解放した塊の経路は番号で持たれ、`steps()` の文字は経路を全部に結ぶ前の期待の文字と同じ（1.4）。
  - 目印: 経路に `d2d1.dll` と外側の areka.exe を持つ確保が目印になり、外のスレッドの確保は目印にならない（4.2）。
- トークの読みの単体（`heap_talks_selftest.py`）:
  - `read_etl_start` が `Start time (UTC)` を 100 ns の桁で読み、無ければ None（1.9）。`read_talk_marks` が `steady_talk` だけを始まりに数え、`_replace`・`_done_close` を数えない。
  - `check_alignment` が `trace_start_utc` の前後と止めの外れで `time_alignment` を返す（1.8）。
  - `check_zero`: 目印の差の中央値が 1 秒以内なら `source=tracestats`・`offset_ms=0`、2 秒ずれた見本では `source=tracestats+marker` で周期の境が 2 秒ずれて正しい周期に入る、目印が半分以下なら `zero_checked=0`（1.9）。
  - `cycles_in_window` と `cycle_of`: 窓の頭の確保は c0、境ちょうどの確保は新しい周期（1.2）。トーク 2 回の窓は `talks_in_window` の欠け。
  - `label_of`: `[1,1,0,0,0]`→`growing`・`[0,0,0,1,1]`→`high-water`・`[0,1,0,0,1]`→`once`・`[1,0,1,0,0]`→`growing`（1.3）。
  - 入れ物の育ち: 周期ごとに `HeapRealloc` で 16→32→64 KB と育つ塊と、新しく確保して古いのを解放する作り替えで育つ塊の見本で、生き残りのまとめは `once` のまま、`pathlive` が `growing-live` になり `growing_areka_groups` に数えられる。量が上がって下がる並び・最後の 2 控えだけで増える並びは `growing-live` にならない（`growing_live_of`）（1.3・6.4）。
  - 控え: `snapshot_ms` を渡さない `HeapMap` は控えを取らず、既存の自己較正の文字が変わらない（1.4）。
  - `render_*` の文字が期待の文字と 1 字違わない（1.6）。
- 入口（`case_entry`・`case_fixtures` に足す）:
  - 見本 `talks.dump.txt`＋`tracestats-start.txt`＋`talks-run/` で 7 ファイルが `expected-talks/` と同じ・RESULT の末尾の欄の値（1.3・1.5）。
  - `tracestats-no-start.txt` で `missing=etl_start_time`、`talks-run-bad-time/` で `missing=time_alignment`、どちらも終了コード 4 でファイルなし（1.8）。
  - `--run-dir` なしの既存の見本の 4 ファイルが今の期待の文字と同じ（1.4・1.6）。`--run-dir` と `--no-stack` の同時は終了コード 3。
- 走りの道具（各 `-SelfTest`・全体テストの `perf loop selftest` に載る）:
  - `talk-rig.ps1`: `-WithStack` の引数が `-DelayMinutes 4 -TraceMinutes 2`（`-NoStack` なし）、置き場が `target\perf\talk-rig\<Name>`、`-WithStack -TalkOnly` などが `with_stack_single_run` で断られる、heap-map の引数に `--run-dir` が付く（2.2）。
  - `heap-trace.ps1`: 既定の出力先が `target\perf\heap-trace\heap-1`、`Get-WindowArgsReason 4 5 'rig'` が空（2.2）。
- 速さ（ReadSpeedBranch・記録に書く）: 最初の記録で 3 つの時間、選んだ道の後の `read_sec ≤ 300`（1.7）。分かれ道 S を採ったら、同じ記録の記号ありの読みと段・生き残りの書き出しが同じ文字であること。
- 直しの檻（CagePlan）: 直しごとに形 1 か形 2 の数の試験と較正の赤（5.6）、既存の `alloc_*` と `composite_reuse_tests.rs` の緑（5.7）、ワークスペースの試験の緑（5.10）。

## Performance & Scalability
- 目標: もとは窓 5 分前後・トーク 5 回前後の記録の読みを 300 秒以内（`read_sec`）とした。基準の記録で dumper の流しだけで 1467 秒かかり届かなかったため、開発者の裁定（2026-12-11）で経路つきの記録を窓 2 分に縮め（トークの間隔は pasta の下限の 10 秒）、目標を読み約 10 分に読み替えた。分かれ道 S・P は当てない。走りは起動から記録の止まりまで 15 分以内。
- 量の見込み: dumper の行は約 3.4 億行、その大半が `Stack` の行。生き残りは数百〜数千、経路の表の番号は数万の見込みで、持つ量はこの規模に収まる。
- 測り方と分かれ道は ReadSpeedBranch。
