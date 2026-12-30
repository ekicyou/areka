# Design Document: update-check-options

> 2026-12-30・`a62a5a9`（コードの中身は `51b6da6` と同じ）で、requirements.md（議題 16 件は確定）と research.md を入力に書いた。
> Linux でコードと文書を読んで書いた。**組み立て・テスト・実機の確かめはしていない**（要件 7.10）。「足りる」「通る」は、読んだ上での見込みである。
> 前提の spec `network-update-canon-order` は、設計とタスクが承認済みで、コードはまだ無い。この設計はその `design.md` の型と関数の上に書く。〔今〕はリポジトリに在るコード、〔前提〕は前提の spec の設計を指す。

## Overview

**Purpose**: ゴーストの作者が、台本の更新のタグ 3 つに `checkonly`・`testonly`・`recovery` を付けて使えるようにする。シェルとバルーンの更新先を、SHIORI リソース `other_homeurl_override` の答えで差し替えられるようにする。

**Users**: 「新しい版が出ている」とゴーストに言わせたい作者、配布先を試したい作者、シェルやバルーンの配布元を移した作者が使う。

**Impact**: 今は、オプションの付いた要求を受け口が断る。この設計は、オプションを「どこまで進めるか」の値 1 つ（`UpdateMode`）に畳み、受け口から背景スレッドまで運ぶ。`checkonly` は差分が決まった所で、`testonly` は置き換えの直前で、前提の spec が作る「止める口」を使って止める。エンジン `areka-update` は変えない見込みである。

### Goals

- 3 つのオプションを正典の書き方で受け、`OnUpdateCheck*` の 4 語を正しい順と Reference で送る。
- `checkonly`・`testonly` の要求が、分岐の書き忘れが在っても、ファイルの置き換えに届かない。
- シェルとバルーンを更新するすべての入口で、更新先を決める前に `other_homeurl_override` を 1 回問い合わせる。
- オプションの付かない要求の動きは、要件 5 の問い合わせのほかは変えない。

### Non-Goals

- メニューと自動更新にオプションを付けること、`\![execute,install,url,URL,homeurl]`、`\![update,platform]`、`--plugin=` などの対象、`OnUpdateResultExplorer`、`OnUpdatedata*`。
- 取得の途中で通信を打ち切ること。終了のときに作業場所の片付けを待つこと（要件 3.8 のとおり、残りは次に差分の在った更新が消す）。
- SSP の動きの測定。

## Boundary Commitments

### This Spec Owns

- 進め方の値 `UpdateMode` と、オプションの語を読んで畳む決まり。
- 確かめるだけの対象 1 つの一周（`check_run.rs`）と、`testonly` の止め方・締め。
- `OnUpdateCheck*` の 4 語の名前・Reference・許可表の行。
- `other_homeurl_override` の問い合わせ、置き換え、許可表の行。
- 対象を「写さずに見定める」口 `locate_target`（断るか、どのフォルダを比べるか）。
- 上の動きに当たる記録・対応表・台帳・マニュアル・テスト。

### Out of Boundary

- 前提の spec が決める物: 待つ所、総括の 2 段、対象の順、紐づくバルーンの決め方、MD5 の取り直し、読み直し、自動更新を始める条件、止める口そのもの。
- エンジンの取得・差分・置き換え・`delete.txt` の規則。
- 前提の spec の実装が設計と違ったときの、前提の側の動きの作り直し（例外は要件 7.11 の断りの復元だけである）。
- `check-script-arg-checks` の、更新のほかの診断。
- 完了した spec の文書。

### Allowed Dependencies

- クレートの向きは今のままで、`areka` → `areka-session` → `areka-runtime` → 下の層とする。`areka-update` と `areka-kanade` は `areka` を引かない。
- `update/` の中では、前提の設計の 4 層（純粋 → 手続き → 背景スレッド → 窓口）を守る。`check_run.rs` は手続きの層に置き、口 `UpdatePorts` だけを通して外に触れる。
- 外部のクレートと、本番のコードが読む環境変数は足さない（要件 6.9）。

### Revalidation Triggers

- 前提の spec の実装が、下の「前提と違ったとき」の表のどれかに当たるとき。
- `UpdatePorts`・`TargetEnd`・`UpdateOutcome` の形を後続の spec が変えるとき。`UpdateMode` の分岐は網羅の `match` で書くので、変種を足すとビルドが止まる。
- `check-script-arg-checks` が着地するとき（「どちらが先に着地しても合わせる」の表）。
- `user_root.rs` の `plan_copy`・`copy_or_refuse` の決め方が変わるとき（`locate_target` が同じ答えを先に出す約束に立つ）。

## Architecture

### Existing Architecture Analysis

- 〔今〕`parse_update_command`（`update_cue.rs`）が引数を読み、オプションが在れば `Refusal::Option` で断る。通った要求 `RawUpdateRequest` は、席の受け端（`seat_cues.rs`）を通って `submit`（`mod.rs`）へ届く。
- 〔今〕`prepare_target`（`worker.rs`）が、エイリアスとの重なりの判定・書ける置き場への写し・入れ先の判定を続けて行う。写さずに判定だけを得る道は無い。
- 〔今〕Reference つきのリソースの問い合わせ `KanadeMsg::ReferencedResourceQuery` は在る。答えの `None` は「終了・切替の保留中か、会話できる状態でないので送らなかった」を表す（`actor_resources.rs` の `answer_referenced`）。
- 〔今〕差分の計算 `diff::plan` は手元の更新定義を開かない。`recovery` に足す働きは無い。
- 〔前提〕観測者が `Proceed` を返して止められる。止まった走行は `UpdateOutcome::Stopped` で戻り、作業場所は片付いている。

### 前提の spec の何に依るか

| 置き場〔前提〕 | 使う名前 | 使い方 |
|---|---|---|
| `areka-update` の `lib.rs`・`outcome.rs` | `Proceed`・`Progress::DiffDecided`・`Progress::CommitBegin`・`UpdateOutcome::Stopped`・`EarlyFailureLog`・`UpdateRequest::early_failure` | 止める。型は変えない |
| `update/ports.rs` | `UpdatePorts` の `raise`・`wait_gap`・`resources`・`run_engine`・`prepare_target`・`needs_copy`・`linked_balloon`、型 `Raised`・`GapEnd`・`EngineRun`・`GhostResources` | そのまま呼ぶ。メソッドを 2 つ足す |
| `update/procedure.rs` | `run_order`・`OrderEnd`・`SummarySent`・`OrderStop` | 対象ごとの分岐と、総括の名前の選び方を足す |
| `update/target_run.rs` | `run_target`・`TargetCtx`・`TargetOutcome`・締めの表・締めの後の待ち | `testonly` の枝を足し、共有する部分を関数で呼ぶ |
| `update/refs.rs` | `TargetEnd`・`Ref34`・`failure_refs`・`failure_word`・`fetch_word`・`summary_refs`・`readonly_summary_refs` | そのまま呼ぶ。名前 4 つと関数を足す |
| `update/worker.rs`・`worker_ports.rs` | `UpdateJob`・`KanadePorts`・`run_engine` の包み（門と `CommitBegin`） | 欄 `mode` と、2 つ目の守りを足す |
| `update/desk.rs`・`mod.rs`・`readonly_refusal.rs` | `Stage::AutoProbing`・`judge` の取りやめ・`refuse_executing`・`readonly_followups` | 進め方を引数で受ける |

#### 前提と違ったとき

実装の最初に、左の列を実物で確かめる。

| 確かめること | 読む所 | 違ったときに変える所 |
|---|---|---|
| 入れ先の断り（#798）が残っているか。`TargetSpec::in_install_folder`・`UpdateJob::install_side`・`KanadePorts::install_side`・`run_target` の `spec.alias \|\| spec.in_install_folder` の 4 つと、`worker_alias_tests.rs` の 2 テスト | 前提の `design.md` の `TargetSpec`・`UpdateJob` には、この欄が載っていない。自動更新で写した後に、断る印をもう一度見るか（`target_run.rs`）も確かめる。見ていなければ、段 4 で足す | 落ちていれば、`51b6da6` の形へ戻してからほかの作業を始める（要件 7.11） |
| `run_engine` の包みが、手続きの観測者と、門の判定のどちらを先に呼ぶか | `worker_ports.rs` の `run_engine` | 観測者を先に呼ぶ順へ直す（下の「WorkerPorts に足す物」）。逆順だと、`testonly` が自分で止めたことを控えられない |
| `Stopped` の片付けで残った物に、エンジンが `warn!` を出すか（要件 3.8） | `areka-update/src/lib.rs` の `run` | 出さなければ、`Stopped` の道にも `warn_leftover` を掛ける（1 行）。エンジンを変えるのは、この場合だけである |
| `needs_copy` が、ゴーストの対象と更新先の無い対象に偽を答えるか | `worker_ports.rs` | 偽でなければ偽を返すように直す。ゴーストは起こしたフォルダをそのまま書くので、写さない |
| 締めの後の待ちと、その答えを `OrderStop` へ写す部分が関数に分かれているか | `target_run.rs` | 分かれていなければ関数 1 つに切り出し、`check_run.rs` と共有する |
| 自動更新で、写す必要の無い対象に `prepare_target` を呼ぶか | `procedure.rs`・`target_run.rs` | 呼んでも呼ばなくてもよい。`locate_target` の後では同じ答えになる |
| 紐づくバルーンを、写さずに今のバルーンと比べる部分が、理由 `Auto` で分けてあるか | `procedure.rs` | 条件を「写さない進め方（自動更新・`checkonly`・`testonly`）」へ広げる |
| 差分 0 件で `Stop` を返したとき、`Stopped` と `Unchanged` のどちらが戻るか | `lib.rs` の `walk` | 変えない。どちらでも同じ結果になるように、控えた一覧で締めを決める |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Cue[UpdateCueSink] --> Desk[UpdateDesk]
    Desk --> Order[OrderProcedure]
    Order --> Check[CheckRun]
    Order --> Target[TargetRun]
    Check --> Ports[WorkerPorts]
    Target --> Ports
    Ports --> Engine[areka-update engine]
    Ports --> Kanade[Kanade actor]
    Ports --> Roots[Copy plan and refusal]
```

- **選んだ形**: research.md 5 節の案 C。要求の一周（順・紐づくバルーン・総括）は 1 本のままにし、`checkonly` の対象 1 つの一周だけを新しいファイルに分ける。`testonly` は締めの前までが普通の更新と同じなので、`target_run.rs` に枝を足す。
- **保つ形**: 口で外を切った直列の手続き、記録は構造化の欄、テストは偽の口の 1 本の記録で順を判定する。
- **新しい部品**: `check_run.rs`（始まり・置き換え・読み直しを書かないことが、短いファイル 1 つで読める）だけである。

### 置き換えに届かないための守り

| 段 | 守り | 書き忘れが在っても止まる理由 |
|---|---|---|
| 1 | 受け口は、知らない語とタグに合わない書き方を要求ごと断る | 要求が作られない |
| 2 | 進め方は `submit` から `KanadePorts` まで、必ず渡す引数と欄で運ぶ。既定値と `From` を付けない | 渡し忘れるとビルドが通らない |
| 3 | `run_order` は進め方を網羅の `match` で分ける。`checkonly` は `check_run`（`prepare_target` も読み直しも呼ばない）へ進む | 変種の書き落としはビルドが止める |
| 4 | 手続きの観測者が止める。`checkonly` は `ManifestFetched` のほかの全部の進捗で、`testonly` は `CommitBegin` で `Stop` を返す | `DiffDecided` で止まらなくても、次の `DownloadBegin` で止まる |
| 5 | 本物の口 `KanadePorts` が、普通の更新でなければ `CommitBegin` で必ず `Stop` を返し、門の書く段へ入らない | 手続きの答えを見ない。3・4 が両方壊れても置き換えに届かない |

5 が働いた（観測者は「続ける」と答えた）ときは `error!(update_commit_blocked)` を残す。普段は 0 件である。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 手続き・窓口 | Rust 2024・`crates/areka`（既存） | 進め方・確かめる一周・差し替え | 新しい依存は無い |
| エンジン | `crates/areka-update`（既存） | 止める口を使う | 変更なしの見込み。テストを 1 つ足す |
| 会話 | `crates/areka-kanade`（既存） | 許可表に 4 語と 1 語 | 運行は変えない |
| 目録 | `crates/areka-ghost`（既存） | `descript.txt` の作者名を読む | 関数を 1 つ足す |

## File Structure Plan

行数は `wc -l` の今の値と、増える見込みである。前提の spec が増減させる分は「前提の後」と書いた。上限は 1 ファイル 1,000 行である。

### 新しいファイル

```
crates/areka/src/update/
├── check_run.rs                  # 確かめるだけの対象 1 つの一周（約 150）
├── check_run_tests.rs            # 偽の口: 名前・順・Reference・総括・断り（約 380）
├── procedure_testonly_tests.rs   # 偽の口: testonly の締め・読み直し 0 回・断り（約 230）
├── homeurl_override_tests.rs     # 偽の口: 問い合わせの回数と時機・差し替え・飛ばす対象（約 260）
└── worker_dry_run_tests.rs       # 本物の口とエンジンと偽の取得: フォルダが前と同じ・2 つ目の守り・見定め・Reference（約 400）
```

### 変えるファイル

| ファイル | 今（増える見込み） | 変えること |
|---|---|---|
| `crates/areka/src/update/mod.rs` | 270（+35） | `UpdateMode`・`RawOrder`・`UpdateOrder::mode`・`submit`／`judge` の型 |
| `crates/areka/src/update/update_cue.rs` | 240（+40） | オプションの読み取り・記録 1 件・送る型 |
| `crates/areka/src/update/ports.rs` | 前提の後（+25） | `locate_target`・`homeurl_override`・`OverrideReply` |
| `crates/areka/src/update/procedure.rs` | 前提の後（+30） | 進め方の分岐・見定めと写しの選択・総括の名前 |
| `crates/areka/src/update/target_run.rs` | 前提の後 約 450（+75） | 更新先を決める関数・`testonly` の枝 |
| `crates/areka/src/update/refs.rs` | 309（+60） | 名前 4 つ・進め方で名前を選ぶ関数・確かめた結果と問い合わせの Reference |
| `crates/areka/src/update/worker.rs` | 前提の後（+3） | `order.mode` を口へ渡す |
| `crates/areka/src/update/worker_ports.rs` | 前提の後 約 400（+85） | `locate_target`・`homeurl_override`・2 つ目の守り |
| `crates/areka/src/update/desk.rs` | 前提の後 約 600（+10） | 預かりの型・`refuse_executing` の名前 |
| `crates/areka/src/update/readonly_refusal.rs` | 58・前提の後に増える（+8） | 名前の選択 |
| `crates/areka/src/seat_cues.rs`・`seat_cues_test_support.rs` | 125・32（±0） | 運ぶ型を `RawOrder` にする |
| `crates/areka-ghost/src/catalog.rs` | 702（+9） | `descript_author` |
| `crates/areka-kanade/src/schedule/events_allowed.rs` | 200（+9） | 4 語と、表の上の説明 |
| `crates/areka-kanade/src/schedule/resources.rs` | 351（+3） | 1 語と、説明の語数、中のテスト |
| `doc/compat-architecture.md`・`doc/ukadoc-coverage/`・`book/src/authors.md`・`book/src/trouble.md` | — | 「文書」の節 |

既存のテストで直すファイル: `update_cue_tests.rs`（300・+90）・`refs_tests.rs`（540・+70）・`desk_tests.rs`（478・+40）・`readonly_refusal_tests.rs`（192・+50）・`procedure_test_support.rs`（352・+45）・`catalog_balloon_names_tests.rs`（64・+20）・`events_tests.rs`（764・+4）・`events_change_tests.rs`（203・−4）・`script_impact_tests.rs`（629・+10）・`areka-update` の `run_tests.rs`（812・+35）。`worker_tests.rs`（980）には新しいテストを書き足さない（偽の kanade の応えだけを合わせる）。型に合わせるだけの所（`RawOrder` を組む所・`UpdateOrder::mode`・`KanadePorts::mode`）も、このほかのテストに在る。

`check-script-arg-checks` が先に着地していたときに増える変更は、「どちらが先に着地しても合わせる」の節に書く。

### 組み立ての順

どの段も、終えた時点で組み立てと触ったクレートのテストが通る形にする。**受け口がオプションを受け取るのは段 7 である**。それより前の段では、オプションの付いた要求は今のとおり断られるので、作りかけの道から更新が始まることは無い。

| 段 | 中身 | 前提 |
|---|---|---|
| 1 | 前提の実装の確かめ（「前提と違ったとき」の表）。最初に入れ先の断り（要件 7.11）を見る | 前提の spec の着地 |
| 2 | 許可表の 5 語・`refs.rs` の名前と Reference・`descript_author` | 1 |
| 3 | `UpdateMode`・`RawOrder` を通す（受け口はいつも普通の更新を渡す）・`KanadePorts` の 2 つ目の守り | 1 |
| 4 | `locate_target` を取り出し、`other_homeurl_override` を全部の入口でつなぐ | 2・3 |
| 5 | `testonly` の枝 | 4 |
| 6 | `check_run.rs`・総括と 2 つの断りの名前 | 4 |
| 7 | 受け口がオプションを受け取る・記録・`recovery`・影響の記録のテスト | 5・6 |
| 8 | 文書・台帳・マニュアル・台本の検査 | 7 |
| 9 | 触ったクレートのテストの通し・実機の確かめ | 8 |

見込みは 11〜14 タスクである。段 2 は段 3 と並べられる。段 5 と段 6 はどちらも `procedure.rs` を触るので、順に進める。

## System Flows

### 確かめるだけの更新（対象 1 つ）

```mermaid
sequenceDiagram
    participant O as OrderProcedure
    participant C as CheckRun
    participant P as WorkerPorts
    participant E as Engine
    participant K as Kanade
    O->>P: locate_target
    O->>C: check_target
    C->>P: homeurl_override for shell and balloon
    P->>K: other_homeurl_override
    K-->>P: value or none
    C->>P: run_engine
    P->>E: run
    E-->>C: ManifestFetched
    C-->>E: Continue
    E-->>C: DiffDecided
    C-->>E: Stop
    E-->>C: Stopped
    C->>K: OnUpdateCheckComplete or OnUpdateCheckFailure
    C->>P: wait_gap
    C-->>O: TargetEnd
```

全対象の後に、`run_order` が `OnUpdateCheckResultEx` を送り、「返事なし」のときだけ `OnUpdateCheckResult` を送る。

### 対象を見定めてから更新先を決めるまで（3 つの進め方に共通）

1. **見定める・写す**: 手で行う普通の更新は `prepare_target`（今のまま）。`checkonly`・`testonly`・自動更新は `locate_target`（何も書かない）。
2. **断る**: `alias` か `in_install_folder` が真なら断る。問い合わせない（要件 5.12）。
3. **飛ばす**: 本来の更新先が無ければ飛ばす。問い合わせない（要件 5.10）。
4. **`testonly` だけ**: `needs_copy` が真（写しがまだ無い同梱の物）なら `readonly` の失敗にする。問い合わせない。
5. **問い合わせる**: シェルとバルーンだけ、1 回。
6. **始める**: 普通の更新と `testonly` は始まりのイベント、`checkonly` はエンジン。

自動更新は、5 の答えを「確かめの走行」と「写した後の走行」の両方に使う。どちらの走行も 1 つの `run_target` の中に在るので、値を持ち回るだけで済む。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2, 1.3, 1.4 | 3 つのタグのオプションを読む・くり返しは 1 つ | UpdateCue | `parse_update_command`・`Parsed::options` | — |
| 1.5, 1.6 | 優先順 | UpdateMode | `UpdateMode::from_options` | — |
| 1.7, 1.8 | 知らない語・合わない書き方を断る | UpdateCue | `Refusal::Option` | 守りの表 1 |
| 1.9 | 普通の更新を変えない | UpdateMode・OrderProcedure | `UpdateMode::Normal` の腕 | — |
| 2.1 | 差分で止める | CheckRun | 観測者 | 確かめる流れ |
| 2.2, 2.3, 2.4 | `OnUpdateCheckComplete` | CheckRun・Refs | `check_complete_refs` | 同上 |
| 2.5, 2.6 | `OnUpdateCheckFailure` | CheckRun・Refs | `failure_refs(word, None, …)` | 同上 |
| 2.7, 2.8 | 対象で名前を変えない・普通のイベントを送らない | CheckRun | `EventNames` を使わない | 同上 |
| 2.9 | 対象・順・飛ばし方・紐づくバルーンは同じ | OrderProcedure | `run_order` の列を共有 | 見定める流れ |
| 2.10 | 待つ | CheckRun | 締めの後の待ちの関数〔前提〕 | 確かめる流れ |
| 2.11, 2.12 | 総括の 2 段 | OrderProcedure・Refs | `summary_ids`・`summary_refs` | 確かめる流れ |
| 2.13 | 書かない・比べるフォルダ | WorkerPorts・CheckRun | `locate_target` | 守りの表 3〜5 |
| 2.14 | 断る対象は `readonly` | CheckRun | `locate_target` の印 | 見定める流れ 2 |
| 2.15 | `executing` | UpdateDesk・Refs | `failure_id` | — |
| 2.16 | 読み取りだけの起動 | ReadonlyRefusal・Refs | `summary_ids` | — |
| 2.17 | 走っている間の扱い | UpdateDesk | 段 `Running`・`AutoProbing` の取りやめ〔前提〕 | — |
| 3.1, 3.2 | 全部取って照合し、置き換えない | TargetRun | 観測者の `CommitBegin` | 守りの表 4・5 |
| 3.3, 3.4, 3.5, 3.6 | 締め・総括・理由 | TargetRun・Refs | `changed_refs`・`TargetEnd::Changed` | — |
| 3.7 | 元のファイル・読み直し | TargetRun・WorkerPorts | `Stopped` の腕 | 守りの表 5 |
| 3.8 | 片付け | エンジン〔前提〕 | `Stopped` の片付け | — |
| 3.9 | 同梱の物 | TargetRun | `locate_target`・`needs_copy` | 見定める流れ 4 |
| 4.1, 4.2, 4.3 | `recovery` は普通の更新と同じ | UpdateMode・エンジン〔今〕 | `UpdateMode::Normal`・`diff::plan` | — |
| 5.1, 5.2, 5.3 | 全部の入口で、シェルとバルーンを 1 回 | TargetRun・CheckRun | `update_source` | 見定める流れ 5 |
| 5.4, 5.5 | Reference 0〜4・作者名 | Refs・WorkerPorts・DescriptAuthor | `override_refs`・`descript_author` | — |
| 5.6, 5.7, 5.8, 5.9 | 答えの読み方 | TargetRun・WorkerPorts | `OverrideReply` | — |
| 5.10, 5.12 | 飛ばす・断る対象では聞かない | TargetRun・CheckRun | 順の 2〜4 | 見定める流れ |
| 5.11 | 時機と使い回し | TargetRun | `run_target` の 1 つの値 | 見定める流れ |
| 5.13 | 覚えない・書かない | TargetRun | 一周の中の値だけ | — |
| 5.14 | メニューの判定は同じ | UpdateDesk | `can_update` を変えない | — |
| 6.1, 6.2, 6.3 | 記録 | UpdateCue・TargetRun・WorkerPorts | Monitoring の表 | — |
| 6.4, 6.5, 6.7 | 対応表・台帳・マニュアル | Docs | — | — |
| 6.6 | 台本の検査 | Docs・ScriptCheck | 着地の順の表 | — |
| 6.8 | 影響の記録 | UpdateCue | `record_command`（変えない） | — |
| 6.9 | 環境変数・クレート・完了した spec | 全体 | Allowed Dependencies | — |
| 7.1, 7.2 | 確かめるだけのテスト | Testing Strategy | `check_run_tests.rs`・`worker_dry_run_tests.rs` | — |
| 7.3 | 試すだけのテスト | Testing Strategy | `procedure_testonly_tests.rs`・`worker_dry_run_tests.rs` | — |
| 7.4 | `recovery` のテスト | Testing Strategy | `run_tests.rs`（エンジン） | — |
| 7.5 | 読み取りのテスト | Testing Strategy | `update_cue_tests.rs` | — |
| 7.6 | 差し替えのテスト | Testing Strategy | `homeurl_override_tests.rs`・`worker_dry_run_tests.rs` | — |
| 7.7, 7.8 | 既存のテスト・ネットへ出ない | Testing Strategy | 「書き換えるテスト」の表 | — |
| 7.9, 7.10 | 実機・確かめていないと書く | Testing Strategy | `real-machine.md`（実装の時に作る） | — |
| 7.11 | 入れ先の断りを最初に確かめる | WorkerPorts | 「前提と違ったとき」の表の 1 行目 | — |

## Components and Interfaces

| Component | Domain/Layer | 置き場 | Intent | Req Coverage | Contracts |
|-----------|--------------|--------|--------|--------------|-----------|
| UpdateMode | 純粋 | `update/mod.rs` | どこまで進めるかの値と、解く前の依頼 | 1.4〜1.6, 1.9, 4.1〜4.3 | Service |
| UpdateCue | 受け口 | `update/update_cue.rs` | オプションを読む | 1.1〜1.4, 1.7, 1.8, 6.1, 6.8 | Service |
| Refs | 純粋 | `update/refs.rs` | 名前と Reference | 2.2〜2.6, 2.12, 3.3, 5.4 | Event |
| UpdatePorts に足す口 | 手続きの口 | `update/ports.rs` | 見定める・問い合わせる | 2.13, 5.1 | Service |
| OrderProcedure | 手続き | `update/procedure.rs` | 進め方で分け、総括の名前を選ぶ | 2.9, 2.11, 2.12 | Service |
| CheckRun | 手続き | `update/check_run.rs` | 確かめるだけの対象 1 つ | 2.1〜2.8, 2.10, 2.13, 2.14 | Service |
| TargetRun | 手続き | `update/target_run.rs` | 更新先を決める・`testonly` | 3.1〜3.9, 5.1〜5.13, 6.2 | Service |
| WorkerPorts | 背景スレッド | `update/worker_ports.rs`・`worker.rs` | 本物の口 | 2.13, 5.1, 5.4〜5.9, 7.11 | Service |
| UpdateDesk・ReadonlyRefusal | 窓口 | `update/desk.rs`・`readonly_refusal.rs`・`mod.rs`・`seat_cues.rs` | 進め方を運び、断りの名前を選ぶ | 2.15〜2.17, 5.14 | State |
| DescriptAuthor | 目録 | `areka-ghost/src/catalog.rs` | 作者名を読む | 5.5 | Service |
| 許可表 | kanade | `events_allowed.rs`・`resources.rs` | 5 語を許す | 2.2, 2.5, 2.11, 5.1 | — |
| Docs・ScriptCheck | 文書 | `doc/`・`book/`（後の順では `areka-runtime` も） | 動きに合わせる | 6.4〜6.7 | — |

### 純粋な層

#### UpdateMode

```rust
/// 更新をどこまで進めるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpdateMode {
    /// 最後まで進める（`recovery` もこれ）。
    Normal,
    /// 差分の有無が分かった所でやめる（`checkonly`）。
    CheckOnly,
    /// 全部取って照合し、置き換えの前でやめる（`testonly`）。
    TestOnly,
}
impl UpdateMode {
    /// 読んだオプションから決める（`checkonly` ＞ `testonly` ＞ ほか）。
    pub(crate) fn from_options(options: &[&'static str]) -> Self;
    /// ファイルを置き換えてよいか（`Normal` だけ真・網羅の `match`）。
    pub(crate) fn commits(self) -> bool;
}

/// 対象を解く前の依頼（要求と進め方）。受け端・受付・預かり・断りはこれを運ぶ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawOrder {
    pub request: RawUpdateRequest,
    pub mode: UpdateMode,
}
```

- `RawUpdateRequest` の形は変えず、外側に包む。対象を解く関数（`resolve_targets`・`resolve`）は今の型を受けるので、解決のテスト（約 10 か所）を触らずに済む。`check-script-arg-checks` が移す型とも形がぶつからない。
- `Default` と `From<RawUpdateRequest>` は付けない。進め方の書き忘れをビルドで止めるためである。
- `UpdateOrder` に `mode: UpdateMode` を足す。メニューと自動更新は `Normal` を書く。
- `recovery` は値にしない。`from_options(&["recovery"])` は `Normal` である。

#### UpdateCue の読み取り

```rust
pub(crate) struct Parsed {
    pub request: RawUpdateRequest,
    pub mode: UpdateMode,
    /// 読んだオプション（書かれた順・くり返しは 1 つ）。
    pub options: Vec<&'static str>,
    pub ignored: Vec<String>,
}
```

| タグ | オプションとして読む所 | 断る物（`Refusal::Option`） |
|---|---|---|
| `updatebymyself` | 引数の全部 | 3 語以外の全部（`--option=…`・空の語を含む） |
| `update` | 2 つ目より後の引数 | 同上。1 つ目の対象の誤りは、今のとおり先に `UnknownTarget` で断る |
| `updateother` | `--option=` で始まる引数（位置によらない） | 後ろが 3 語以外の `--option=`・`--` で始まらない語 |

- 語は大文字と小文字を区別して、完全に一致した物だけを受ける（今の比べ方と同じ）。
- `Refusal` の型は変えない。知らない語とタグに合わない書き方は、どちらも `Option { found }` で返す。断った語は `found` に載る。
- `updateother` の知らない `--名前=` は、今のとおり読み飛ばして `warn!` を残す。
- オプションが 1 つ以上在れば、受け口が `info!(update_cue_option)` を 1 件残す（欄 `name`・`mode`・`options`）。`mode` と `options` を並べて見れば、働きを変えなかった語が分かる（要件 6.1）。
- 影響の記録 `record_command` は、送れた要求にだけ 1 件残す今の形のままである。段も名前で決まるので変わらない（要件 6.8）。

#### Refs

| 足す物 | 中身 |
|---|---|
| `ON_UPDATE_CHECK_COMPLETE`・`ON_UPDATE_CHECK_FAILURE`・`ON_UPDATE_CHECK_RESULT`・`ON_UPDATE_CHECK_RESULT_EX` | 4 語。正典の URL の行を添える |
| `failure_id(mode) -> &'static str` | `executing` の断りの名前。`CheckOnly` は `OnUpdateCheckFailure`、ほかは `OnUpdateFailure` |
| `summary_ids(mode) -> (&'static str, &'static str)` | 総括の 1 段目と 2 段目の名前。`CheckOnly` は `OnUpdateCheckResultEx`・`OnUpdateCheckResult`、ほかは今の 2 語 |
| `check_complete_refs(files: &[String], tail: Ref34)` | 0 件は `none`・空の一覧、1 件以上は件数（1 を引かない）・カンマ区切りの一覧。`Numbering` を受け取らないので、`useorigin1` が効く余地が無い |
| `changed_refs(files: &[String], tail: Ref34)` | `changed` と一覧。今の `complete_refs` の `Updated` の腕から取り出し、`testonly` と共有する |
| `override_refs(spec: &TargetSpec, author: &str, homeurl: &str)` | 種別・名前・作者名・フォルダの名前（`dir.file_name()`）・本来の更新先の 5 欄 |

進め方で名前を選ぶ関数は、どれも網羅の `match` で書く。`TargetEnd` に変種は足さない。`checkonly` の差分と `testonly` の試したファイルは `Changed(件数)` に載せる。前提の設計では、読み直しは `target_run.rs` の「置き換えた」の腕だけが頼むので、`Changed` を返しても読み直しは起きない。`Changed` の説明は「入れ替えた件数（確かめるだけ・試すだけでは、入れ替わるはずの件数）」に直す。

### 手続き

#### UpdatePorts に足す口

```rust
/// 対象を写さずに見定める: 断る印（`alias`・`in_install_folder`）を付け、書ける置き場に写しが
/// もう在ればフォルダをその写しへ替える。ファイルには何も書かない。
fn locate_target(&self, target: &mut TargetSpec);
/// シェル・バルーンの更新先の差し替えを、依頼したゴーストへ 1 回問い合わせて答えを待つ。
fn homeurl_override(&self, target: &TargetSpec) -> OverrideReply;

pub(crate) enum OverrideReply {
    /// 空でない答え（前後の空白を落とした）。
    Url(String),
    /// 本来の更新先を使う（値なし・空・問い合わせの失敗）。
    Keep,
    /// 終了か切替に入った・ゴーストが居ない。
    Closed,
}
```

- どちらにも既定の実装を付けない。既定が「何もしない」だと、本物の口が実装を忘れても組み立てが通り、断るはずの対象へ通信してしまうからである。
- `homeurl_override` は `descript_homeurl` が在る対象でだけ呼ぶ（呼び手が見る）。

#### OrderProcedure（`run_order`）

- 対象を扱う前の用意を関数 1 つにする。`Normal` で理由が `Auto` でなければ `prepare_target`、それ以外（`checkonly`・`testonly`・自動更新）は `locate_target` を呼ぶ。4 つ目の紐づくバルーンも同じ関数を通す。紐づくバルーンと今のバルーンを比べるときは、前提の自動更新と同じく、両方を写し先のフォルダに直してから比べる（写さない進め方のどれでも同じ）。
- 対象 1 つの一周は、`order.mode` の網羅の `match` で分ける。`CheckOnly` は `check_run::check_target`、`Normal` と `TestOnly` は `target_run::run_target` へ進む。
- 総括は `summary_ids(order.mode)` で名前を選び、Reference・2 段の決まり・送らない場合は前提のままにする。
- 自動更新に `locate_target` を足すのは、要件 5.12（断る対象では問い合わせない）のためである。前提の形では、断る印の一部が「差分が在ると分かった後の `prepare_target`」で付くので、問い合わせの方が先になる。写しがもう在る対象では、確かめの走行が書き換える相手（写し）を見るようにもなる。差分が在ると分かるまで写さない約束（前提の要件 9.22）は変わらない。

#### CheckRun（`check_run.rs`）

```rust
/// 対象 1 つを確かめる（更新先を決める → 定義を取って比べる → 締め 1 件 → 待つ）。
/// 置き換え・写し・読み直しを頼む口は呼ばない。
pub(super) fn check_target(spec: &TargetSpec, ctx: &TargetCtx<'_>, ports: &dyn UpdatePorts) -> TargetOutcome;
```

観測者は `ManifestFetched` で `Continue`、`DiffDecided` で一覧を控えて `Stop`、残りの全部の進捗で `Stop` を返す（網羅の `match`）。エンジンの結果は次のとおりに写す。

| 起きたこと | 送る物 | `TargetEnd` |
|---|---|---|
| 断る印が在る | `OnUpdateCheckFailure`（`readonly`）。エンジンを回さない | `Failed` |
| 本来の更新先が無い | なし | `Skipped` |
| 一覧を控えた・0 件 | `OnUpdateCheckComplete`（`none`） | `Unchanged` |
| 一覧を控えた・1 件以上 | `OnUpdateCheckComplete`（件数・一覧） | `Changed(件数)` |
| エンジンの失敗 | `OnUpdateCheckFailure`（`failure_word`） | `Failed` |
| 取得の部品を作れない | `OnUpdateCheckFailure`（`connect`） | `Failed` |
| 一覧を控える前に `Stopped`・門が閉じた・`OverrideReply::Closed`・送信が「閉じた」 | なし | `Abandoned` |

- 締めを決めるのは控えた一覧である。止めたのが自分か終了かは、この控えの有無で分かる。終了が同時に重なったときは、次の `raise` が「閉じた」を返して `Abandoned` になる。
- 締めを送ったら、前提の「締めの後の待ち」と同じ関数を呼ぶ。要求をやめる理由（`OrderStop`）も同じ写しを使う。
- `EarlyFailureLog::Error`（今と同じ `error!`）を渡す。台本の作者が頼んだ確かめの失敗であり、手で行う更新と水準を変える理由が無い。
- `Ok(Updated)` が戻ったら `error!(update_dry_run_committed)` を残す。守りの 5 が在るので届かない見込みだが、届いたときに黙らないためである。締めと総括は、控えた一覧のとおりに送る（読み直しは頼まない）。

#### TargetRun（`target_run.rs`）

- **更新先を決める**: 本来の更新先を決める部分（〔今〕の `run_target` の `resource.or(descript)`）と、差し替えを問い合わせる部分を関数に分け、`check_run.rs` からも呼ぶ。

```rust
/// 本来の更新先に、シェル・バルーンなら差し替えを当てる。`None` はゴーストが居なくなった。
pub(super) fn update_source(spec: &TargetSpec, base: &str, ports: &dyn UpdatePorts) -> Option<String>;
```

- ゴーストの対象では問い合わせずに `base` を返す。`Url` なら差し替えて `info!` を 1 件残す。`Closed` は、始まりを送れなかったときと同じに扱い、エンジンを回さず `Abandoned` で終える（要件 5.9）。
- 使えない URL は、ここでは見ない。エンジンの入口が `http://`・`https://` を確かめて `InvalidHomeurl` を返し、`failure_word` が `paramerror` に写す（要件 5.8）。大文字の `HTTP://` は今のとおり断る。
- 自動更新で使えない URL が返ったときは、差分が分かる前の失敗なので、前提の要件 9.10 のとおりイベントを送らず `warn!` を残す。

- **自動更新で写した後に、断る印をもう一度見る**（議案 1）: 自動更新は、差分が在ると分かってから `prepare_target` で写し、2 回目の走行へ進む。写しに失敗した MSIX 版では、`prepare_target` が `in_install_folder` を立て、フォルダは入れ先の中を指したままになる。印が立っていれば 2 回目の走行を回さず、`refuse_alias` で締める（始まり → `readonly` の失敗）。前提の設計は、この印をもう一度見ることを書いていない。

`testonly` の枝:

| 所 | 普通の更新と違うこと |
|---|---|
| 断る判定 | 更新先が在り `needs_copy` が真なら、始まり → `readonly` の失敗で締める。〔今〕の `refuse_alias` に理由 `not_copied` を足して使う |
| 観測者 | `DiffDecided` の一覧を控える。`CommitBegin` で、`TargetCtx::mode` の `commits()` が偽なら「自分で止めた」を控えて `Stop` を返す。イベントと待ちは同じ |
| `Stopped` | 「自分で止めた」が真なら、`changed_refs(控えた一覧)` の締めを今のゴーストへ送って待ち、`Changed(件数)` で終える。偽なら前提のとおり `Abandoned`。途中のイベントや待ちで「閉じた」「居なくなった」が先に返っていれば、「自分で止めた」が真でも `Abandoned` にして、締めを送らない |
| `Ok(Updated)`（届かない見込み） | `error!(update_dry_run_committed)` を残し、`Stopped` の「自分で止めた」と同じ締めで終える。「置き換えた」の腕（読み直しを頼む）へは入らない |
| 差分 0 件・失敗 | 普通の更新と同じ腕 |

- `TargetCtx` に `mode: UpdateMode` を足す。
- 締めの一覧は、普通の更新の `placed` と同じ中身と順である（どちらも `need` の順。`DiffDecided` の一覧が `to_place` になる）。
- 読み直し・`shell_changed` は「置き換えた」の腕に在るので、この枝からは呼ばれない。

### 背景スレッド

#### WorkerPorts に足す物

- **`locate_target`**: 〔今〕の `prepare_target` の判定の部分を移す。

| 対象 | すること |
|---|---|
| `alias` が真 | 何もしない |
| ゴースト | `refuses_install_folder` の答えを印にする |
| 更新先の無いシェル・バルーン | 何もしない（後で飛ばす） |
| シェル | エイリアスとの重なりを、元のフォルダと写し先の両方で見て `alias` に書く。重なれば終える |
| `plan_copy` が `Copy` で写し先が在る | フォルダを写し先へ替え、`refuses_install_folder` に掛ける |
| `plan_copy` が `Copy` で写し先が無い | フォルダを替えない。普通の更新なら写せるので、断る印も付けない（写しに失敗したときの印は `prepare_target` が付ける） |
| `plan_copy` が `AsIs` | `refuses_install_folder` に掛ける |

- **`prepare_target`** は `locate_target` を呼び、断る印が無く更新先の在るシェル・バルーンだけを、今のとおり `copy_or_refuse` に通す。判定が 1 か所になり、普通の更新の結果は変わらない（写し先が在れば `copy_or_refuse` は同じフォルダを返す）。写しに失敗して入れ先の元を書くことになる場合の断りも、`copy_or_refuse` に残る。
- **`homeurl_override`**: 門が閉じているか、前提の `cancelled`（自動更新が取りやめになった）が真なら、問い合わせずに `Closed`。`descript_author` で作者名を読み、`override_refs` の 5 欄を付け、`info!(update_homeurl_query)` を 1 行残してから `KanadeMsg::ReferencedResourceQuery` を送る。答えを待つ間に更新が止まって見えても、記録で理由が分かる。

| kanade の答え | `OverrideReply` | 記録 |
|---|---|---|
| `Some(Value)` で、空白を落として空でない | `Url` | 手続きが `info!` |
| `Some(Value)` で空・`Some(NoContent)` | `Keep` | `debug!` |
| `Some(Failed)` | `Keep` | `warn!(update_resource_failed)`（今の照会と同じ形・`id` は `other_homeurl_override`） |
| `None`・送れない・返信端が落ちた | `Closed` | `debug!`。続けて手続きが、依頼をやめた `warn!(update_abandoned)` を残す |

- **2 つ目の守り**: `KanadePorts` に `mode`（`order.mode` の写し）を持たせる。`run_engine` の包みは、⑴ 門と「終了を見た」の判定 ⑵ 手続きの観測者を呼ぶ ⑶ 答えが `Stop` ならそのまま返す ⑷ 進捗が `CommitBegin` なら、`mode.commits()` が偽のとき `error!(update_commit_blocked)` を残して `Stop`、真のとき門の書く段へ入る、の順に行う。

### 窓口

- `submit`・`judge`・`UpdateDesk::held`・`refuse_executing`・`readonly_refusal::refuse` は、`RawUpdateRequest` の代わりに `RawOrder` を受ける。預かった要求も進め方を持ったまま、始めるか断るかになる。
- `refuse_executing` は `failure_id(raw.mode)`、`readonly_refusal` は `summary_ids(raw.mode)` で名前を選ぶ。前提の `readonly_followups` には、2 段目の名前も一緒に置く。`testonly` の断りは普通の更新と同じ名前になる。
- 段の動きは変えない。`checkonly`・`testonly` も `Running` の段で走るので、走っている間の要求・切替・終了の扱いは手で行う更新と同じになる。`AutoProbing` の間に届けば、前提の `judge` が自動更新を取りやめて受ける（要件 2.17）。
- `can_update` は変えない（要件 5.14）。
- `balloon-delete` が足す「バルーンを削除している間は更新を断る」は、進め方によらず同じに掛かる。記録だけを残す断りなので、名前の選択は要らない。

### 目録と kanade

- `areka-ghost` の `catalog.rs` に `pub fn descript_author(descript_dir: &Path) -> Option<String>` を足す。`read_descript` を 1 回呼び、`craftmanw`、無ければ `craftman` を返す（空の値は、読み手が無い鍵として落とす）。シェルとバルーンの両方に使うので、バルーン専用の `balloon_descript_names` は使わない。
- 作者名は `TargetSpec` に載せず、問い合わせるときに読む。使うのがこの 1 か所だけで、欄を足すと `TargetSpec` を組むテストを全部直すことになるからである。
- `ALLOWED_EVENT_IDS` に 4 語、`ALLOWED_RESOURCE_IDS` に `other_homeurl_override` を、正典の URL の行と一緒に足す。表の上の「載せない」という説明を直す。

### 文書

| 文書 | 変えること |
|---|---|
| `doc/compat-architecture.md` §8 | 「更新オプション」の行を新しい動きに書き換える。`other_homeurl_override` の行を足す。議題 2〜16 の決めを、この 2 行と、正典が書いていない点の行に書く。`testonly` の成功の締めが普通の `OnUpdateComplete`（`changed`）であることも書く |
| `doc/ukadoc-coverage/ledger/shiori.toml` | `OnUpdateCheck*` の 4 行と `other_homeurl_override` を `implemented` にし、担当と備考を直す |
| 同 `sakura-script.toml` | 更新のタグ 3 行の備考（「オプションがあれば断る」「照会は α 後」） |
| 同 `briefing-shiori.md` | 「いまも送らない」と書いた 3 か所（164・821・924 行目のあたり）の後に、日付つきの追記を 1 つずつ足す。先例と同じ形で、もとの文は残す |
| 報告書 | `report`・`report-summary` で作り直し、`cargo test -p ukadoc-survey` で確かめる |
| `book/src/authors.md` | 節 2 つを「更新のオプション」「シェルとバルーンの更新先を差し替える」に書き換える。使い方・届くイベント・SSP と違う所（組み合わせの順、`OnUpdateCheckFailure` の Reference3、`testonly` でも「更新した」と話すこと、断る場合）を書く。版の印を付ける |
| `book/src/trouble.md` | 制限の 2 行を消す |

- 書き換える 2 つの見出しへのリンクは、`book/` と `doc/` に無い（`grep` で確かめた）。
- `doc/shiori/fragments/` は生成物なので直さない。
- 版の印に書く版は、着地の時に決まる。

#### どちらが先に着地しても合わせる（`check-script-arg-checks`・要件 6.6）

どちらの順でも、受け口の動きと `Refusal` の型は同じである。知っているオプションは受け、知らない語と合わない書き方は「断り」になる。変わるのは、書く場所と、診断を直す者である。

| 事柄 | この spec が先 | `check-script-arg-checks` が先 |
|---|---|---|
| `UpdateMode`・`Parsed` の欄・読み取り | `areka` の `update/mod.rs`・`update_cue.rs` に書く。後で相手が `update_args.rs` へ、今の型と一緒に移す | `areka-runtime` の `update_args.rs` に `pub` で書き、`update/mod.rs` が再輸出する。`RawOrder` は `areka` に置く |
| 対応の表の 6 行目（`strict_args.rs`） | 相手が実装の時に直す | この spec が直す |
| 直す中身 | 左右で同じ: `Err(Option { .. })` は、語によらず**断り**にする。`UPDATE_OPTIONS` を「未対応」の語の一覧から外す。`OPTION_PREFIX` を `pub(crate)` にする理由が無くなるので、私有のままにする | 同左 |
| `areka-tools.md` ⑶ の 24 行目 | 相手が書く | 「何もしない」の例に `\![updatebymyself,--option=checkonly]`・`\![updateother,--shell=A,checkonly]` を足し、「出ない台本」に `\![updatebymyself,checkonly]` を足す |
| 同 26 行目 | 相手が書く | 「更新オプション」と `\![updatebymyself,checkonly]` を消す。`platform` と `--plugin=` などの行として残す（行数 38 は変わらない） |
| 同 ⑺ の `ArgumentsUnsupported` の行 | 相手が書く | 赤の台本を `\![update,platform]`、緑を `\![update,ghost]` に替える |
| テスト | 相手の「記録を固定する」テストは、`checkonly` でなく `foo` で断りを起こす | `strict_args_tests.rs`・`check_script_judge_arg_tests.rs`・`script_arg_effect_tests.rs`・`strict_judges_tests.rs` の、更新オプションの行を直す |
| 申し送り | この表の右の列を、着地の時に相手の `brief.md` へ書く | 要らない |

この spec が先に着地したときの `check_script` は、更新の引数を診ない今のままなので、受けるオプションに「未対応」と答えることは無い。

## Data Models

記憶・設定・ファイルの形は足さない。差し替えた更新先と進め方は、要求 1 件の間だけ背景スレッドの中に在る。

## Error Handling

| 起きること | 応え |
|---|---|
| 知らないオプション・合わない書き方 | 要求を作らず `warn!(update_cue_refused)` 1 件 |
| `checkonly` の失敗（定義が無い・つながらない・使えない URL） | `OnUpdateCheckFailure` を送り、次の対象へ進む |
| `testonly` の失敗（取れない・MD5 が合わない） | 普通の更新と同じ締め。作業場所はエンジンが片付ける |
| `testonly` が成功したのに作業場所を消せない | エンジンの `warn!`。残りは次に差分の在った更新が消す |
| 問い合わせの時間切れ・SHIORI の異常 | `warn!` 1 件、本来の更新先で続ける |
| 問い合わせの時にゴーストが終了・切替に入っていた | エンジンを回さず、残りの対象と総括をやめる |
| 途中で終了が始まる | 前提のとおり止め、以後のイベントを送らない。`testonly` の作業場所が残ることが在る（普通の更新と同じ） |

### Monitoring

| 記録（`event`） | 水準 | いつ | 欄 |
|---|---|---|---|
| `update_cue_option` | info | オプションの付いた要求を受けた | `name`・`mode`・`options` |
| `update_target_begin`（今の記録） | info | 対象を始める | 欄 `mode` を足す |
| `update_homeurl_query` | info | 問い合わせを送る直前（最長 60 秒の待ちに入る） | `kind`・`name` |
| `update_homeurl_overridden` | info | 更新先を差し替えた | `kind`・`name`・`original`・`homeurl` |
| `update_homeurl_kept` | debug | 答えが無い・空 | `kind`・`name` |
| `update_resource_failed`（今の記録） | warn | 問い合わせの失敗 | `id`・`reason` |
| `update_target_refused_alias`（今の記録） | info | 対象を断る | 理由に `not_copied` を足す |
| `update_test_finished` | info | `testonly` が最後まで試せた | `name`・`files` |
| `update_commit_blocked` | error | 2 つ目の守りが止めた | `mode`・`target` |
| `update_dry_run_committed` | error | 確かめるだけ・試すだけの走行が置き換えて戻った | `target` |

失敗と断りの残りの道（`executing`・読み取りだけ・エンジンの失敗・依頼をやめる）は、今の記録のまま 1 件以上残る（要件 6.3）。

## Testing Strategy

どのテストもネットへ出ない。待ちは偽の口の答えで決める。実行は Windows の PC で、実装の時に行う。

### 偽の口（`crates/areka/src/update/`）

`FakePorts` に、`locate_target`・`homeurl_override` の呼び出しの記録と、差し替えの答えの台本を足す。`run_engine` の偽物は、観測者が `Stop` を返したら残りの進捗を流さずに `Stopped` を返す（前提の実装に在れば足さない）。

- `check_run_tests.rs`（7.1・7.2）:
  - 差分 2 件・0 件・失敗（404・取得の部品なし・使えない URL）で、名前・Reference・`TargetEnd` が要件 2.2〜2.6 のとおりである。`useorigin1` が `1` でも件数が同じである。
  - ゴースト・シェル・バルーンが混ざる要求で、対象ごとの締め → 待ちが順に並び、総括が 1 回届く。総括に台本が返れば 2 段目は 0 件、返らなければ 1 件である。`\![updateother,…]` の形の要求でも総括の名前が同じである。
  - 断る印の在る対象は、エンジンと問い合わせが 0 回で `readonly` の失敗になる。更新先の無い対象は何も送らず、総括にも載らない。
  - 普通の更新のイベント名・`prepare_target`・読み直しが 0 件である。偽のエンジンが `DiffDecided` の後の進捗を流しても、観測者の答えは全部 `Stop` である。
  - 待ちの答えが「居なくなった」「終了」のとき、残りの対象と総括が 0 件である。
- `procedure_testonly_tests.rs`（7.3）: 始まりから締めの前までの並びが普通の更新と同じである。成功の締めが `changed` と控えた一覧になり、総括が `OnUpdateResultEx` で件数を載せる。読み直しと `shell_changed` が 0 回である。差分 0 件・MD5 の失敗は普通の締めになる。写しの無い同梱の物は、エンジン 0 回・問い合わせ 0 回・`readonly` の失敗になる。終了で止まったときと、途中でゴーストが居なくなったときは、締めが 0 件である。偽のエンジンが `Updated` を返しても、読み直しは 0 回である。
- `homeurl_override_tests.rs`（7.6）: 差し替え・値なし・空・使えない URL・失敗・居なくなった、のそれぞれでエンジンへ渡る更新先とイベントを見る。ゴースト・更新先の無い対象・断る対象では 0 回である。メニュー・台本・自動更新・紐づくバルーン・3 つの進め方で、対象 1 つにつき 1 回である。自動更新の 2 回の走行が同じ更新先を使う。使えない URL は、手で行う更新では `paramerror` の失敗になり、自動更新ではイベントが 0 件で `warn!` が残る。自動更新で写しに失敗して断る印が立ったときは、2 回目の走行が 0 回で `readonly` の失敗になる。問い合わせが、その対象の始まりとエンジンより前に並ぶ。
- `refs_tests.rs`: 23 語が互いに違い、kanade の許可表に在る。`override_refs` の 5 欄。進め方ごとの名前。

### 本物の口（`worker_dry_run_tests.rs`・7.2・7.3・7.6）

一時フォルダと偽の取得口で、本物のエンジンを回す。

- `checkonly` の一周の前と後で、フォルダの中身（相対のパスとバイト列）が同じで、差分のファイルの取得が 0 件である。
- `testonly` の一周で全ファイルが取得され、フォルダの中身が同じで、`.update-work` が残らない。`delete.txt` に載った手元のファイルも残る。
- **2 つ目の守り**: 観測者がいつも `Continue` を返す形で `run_engine` を直に呼ぶと、`CheckOnly`・`TestOnly` では `Stopped` が戻り、フォルダが同じで、`update_commit_blocked` が 1 件残り、門の書く段に入らない。`Normal` では置き換わる。
- `locate_target`: 写し先が在れば写し先・無ければ元のまま、入れ先の中の対象とエイリアスに重なるシェルに印が付く。どの場合も置き場に何も作らない。`prepare_target` の答えは、既存の `worker_alias_tests.rs` が変えずに通ることで示す。
- 偽の kanade で、`homeurl_override` が Reference0〜4 を正しく送り、答えを待つ前に `update_homeurl_query` を 1 件残す。作者名は `craftmanw` → `craftman` → 空の順になる。kanade の答えの 5 通りの写しを見る。

### 受け口・窓口・エンジン

- `update_cue_tests.rs`（7.5）: 3 つのタグの書き方、2 つ並べた 3 通りと 3 つ全部、くり返し、位置の違う `--option=`、知らない語（知っている語と並ぶ場合も）、合わない書き方。断った場合は、窓口まで通しても依頼が 0 件である。`recovery` は `Normal` になり、記録に名前が載る。
- `desk_tests.rs`・`readonly_refusal_tests.rs`（7.1 の ⑸）: 走っている間の `checkonly` は `OnUpdateCheckFailure`（`executing`）、`testonly` は `OnUpdateFailure`。答え待ちの間に預かった `checkonly` が、預かりの後も `checkonly` のまま始まる・断られる。読み取りだけの起動では `OnUpdateCheckResultEx` → `OnUpdateCheckResult` になり、背景スレッドが起きない。
- `areka-update` の `run_tests.rs`（7.4）: 手元の `updates2.dau` が配布先と同じ中身で、ファイル 1 つだけが壊れているとき、そのファイルを取り直す。定義に載っていない手元のファイルは残る（要件 4.3）。

### 書き換えるテスト（7.7）

| ファイル | テスト | 新しい判定 |
|---|---|---|
| `update_cue_tests.rs` | `refused_forms_send_nothing_and_warn_once`・`refusal_kinds`・`refused_form_reaches_no_order` | 合わない書き方と知らない語で断る。正しい書き方は、受けるテストへ移す |
| `refs_tests.rs` | `nineteen_names_are_distinct_allowed_by_kanade_and_exclude_unsent_events` | 23 語。送らない物に `OnUpdateResultExplorer` を残す |
| `events_tests.rs`・`events_change_tests.rs` | 許可表の完全一致・`allowed_static_returns_the_table_spelling_and_none_off_the_table` | 4 語を表へ移す |
| `resources.rs` の中のテスト | `allowed_resource_ids_are_exactly_the_listed_names`・`unqueried_menu_names_are_not_allowed` | 1 語を表へ移す |
| `script_impact_tests.rs` | `refused_arguments_keep_their_warning_and_leave_no_impact_record` の `checkonly` の 2 行 | 受けた要求に影響の記録が 1 件残る側へ移す。断りの表には、合わない書き方の 2 行を入れる |
| `shared_shell_tests.rs`・`worker_panic_tests.rs`・`worker_tests.rs`（`areka` の `update/`）・`session_tests/shared_shell_memory_tests.rs` | 偽の kanade が、知らない依頼で止まるか返信端を捨てる物 | `other_homeurl_override` の問い合わせに「値なし」と答える。判定の中身は変えない |

### 実機（7.9）

差分を置いたローカルの配布先で、要件 7.9 の ⑴〜⑷ を見て、spec のフォルダの `real-machine.md` に記録する。見ていない項目は「見ていない」と書く。

## 設計で決めたこと（research.md 7 節の 13 件）

| 件 | 決め |
|---|---|
| 1 `Stopped` の見分け方 | 観測の閉包が控える。`checkonly` は一覧の有無、`testonly` は「自分で止めた」の印。エンジンの型は変えない |
| 2 進め方の運び方 | `RawUpdateRequest` を残し、外側の `RawOrder` で包む。既定値を付けない |
| 3 確かめるフォルダ | 写しが在れば写し、無ければ元 |
| 4 断る判定の取り出し方 | `locate_target`（判定・何も書かない）と `prepare_target`（判定＋写し）に分ける。`needs_copy` は前提のまま使う |
| 5 同梱の物の `testonly` | `needs_copy` が真なら `readonly` で断る |
| 6 問い合わせの時機 | 対象ごと、断る判定と飛ばす判定の後・最初の定義の取得の前。自動更新は 1 つの値を 2 回使う |
| 7 問い合わせが送られなかったとき | ゴーストが居なくなった場合と同じに依頼をやめる |
| 8 自動更新の確かめと重なる `checkonly` | 前提の `judge` のとおり自動更新を取りやめる。足すコードは無い |
| 9 終了のときの片付け | 待たない。残りは次に差分の在った更新が消す |
| 10 作者名と名前 | `descript_author`（`craftmanw` → `craftman` → 空）。Reference1 は `TargetSpec::name` |
| 11 `check-script-arg-checks` との順 | どちらが先でもよい。後の側が表のとおりに直す。合わない書き方は「断り」になる |
| 12 失敗の記録の水準 | `error!`（今のまま） |
| 13 文書の範囲 | `briefing-shiori.md` に追記を足す。`doc/shiori/fragments/` は直さない |

## Risks

- **前提の実装が設計とずれる**。段 1 の確かめで見つけ、「前提と違ったとき」の表の所だけを直す。骨組み（止める口・待ち・2 段の総括）が違えば、この設計を直してから進める。
- **答えない SHIORI では遅くなる**。`other_homeurl_override` に答えないまま止まる SHIORI では、対象ごとに応答の時間切れ（既定 60 秒）まで待つ。始まりのイベントより前に待つので、その間ゴーストには何も出ない（記録には `update_homeurl_query` が残る）。普通の更新にも掛かる。問い合わせている間は途中でやめられないので、自動更新を取りやめて始める `checkonly` も、先の問い合わせが終わるまで待つことが在る。
- **自動更新で `error!` が 1 件残ることが在る**。対象が入れ先の中に在って写せないとき、`refuses_install_folder` が今のとおり `error!` を残す。前提の要件 9.10（確かめる前の失敗は `warn!`）と合わないが、起動の時に写せているはずの物なので、普段は起きない。前提の `prepare_target` にも同じことが在り、この spec では変えない。
- **同時に進められない spec が多い**。`check-script-arg-checks`・`balloon-markers`・`balloon-delete`・`crate-tangle-interface`・`ghost-material-metadata`・`master-folder-resolve` は、同じファイルを触る。順に着地させる。

## 設計の討議で決めたこと（2026-12-30）

5 件とも推奨案に決まった。

1. **自動更新で写しに失敗したとき**: 写した後に断る印をもう一度見て、立っていれば `readonly` の失敗で締める。前提の spec の設計に無い穴だが、同じ関数を書き換えるこの spec で塞ぐ。
2. **自動更新で使えない URL が返ったとき**: 前提の要件 9.10 に従い、イベントを送らず `warn!` だけを残す。要件 5.8 に例外を書き足した。
3. **自動更新にも `locate_target` を掛ける**: 書き換える相手と比べる。前提の要件 9.22 は変わらない。
4. **`briefing-shiori.md`**: 先例の形で、日付つきの追記を足す（実装の時のタスク）。
5. **`check-script-arg-checks` への申し送り**: この spec が先に着地するなら、着地の時に相手の `brief.md` へ書く（実装の時のタスク）。

## 確かめていないこと

1. 組み立てとテスト。型の名前と置き場は、コードと前提の設計を読んだ上での案である。
2. 前提の spec の実装の実物。
3. `Stopped` の片付けで残った物に、エンジンが `warn!` を出すか。
4. SSP の動き（`checkonly` の総括の段数、`testonly` の締め、オプションの組み合わせ、`other_homeurl_override` の Reference2 の中身）。
