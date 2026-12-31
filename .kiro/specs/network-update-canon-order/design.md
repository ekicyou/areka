# Design Document: network-update-canon-order

> 2026-12-23・ブランチ `claude/festive-babbage-yo7thv`（`main` `23fc674` の上）で、requirements.md（10 要件・議題 20 件は確定）と research.md（1〜12 節）を入力に書いた。コードは定義の名前（関数・型＋ファイル）で指す。
> クラウド（Linux）でコードを読んで書いた。組み立てとテストは走らせていない（Windows でしか動かない・要件 8.11）。「足りる」「通る」は、読んだ上での見込みである。確かめていない点は末尾の「確かめていないこと」に挙げた。
> research.md が設計へ持ち越した件の答えは「持ち越し項目への答え」に、設計の討議（2026-12-23）で決めた件は「討議で確定した決め」にまとめた。

## Overview

**Purpose**: ネットワーク更新でゴーストへ届くイベントの順と間合いを、正典 ukadoc の「ネットワーク更新イベントの発生順序」に揃える。ゴーストの作者が書いた「ダウンロードします」「照合します」「更新したで！」が、次の台詞に置き換わらずに最後まで再生される。

**Users**: 更新のイベントに台詞を書くゴーストの作者と、メニュー・台本・起動時の自動更新でゴーストを更新する利用者が使う。

**Impact**: 今の areka は、背景スレッドが全対象のファイルを置き換えてから 1 回だけゴーストを読み直し、成功の締めと総括を UI 側の「後送りの列」で送る。この設計は、後送りの列をやめる。背景スレッドの手続きが、待つ所で台詞の終わりを待ち、対象ごとに UI 側へ読み直しを頼んで終わりを待ち、読み直した後のゴーストへ続きを送る。エンジン `areka-update` には、MD5 の取り直しと、観測者が止められる口を足す。起動時の自動更新（理由 `auto`）と、ゴーストに紐づくバルーン（4 つ目の対象）も同じ手続きに乗せる。

### Goals

- MD5 が合わないファイルを、同じ更新の中で 2 回まで取り直す（要件 1）。
- 正典が挙げる所と、対象の締めの後で、依頼したゴーストが再生中の台詞を持たなくなるまで待つ（要件 2）。
- 対象ごとに一連のイベントを揃え、置き換えた物を読み直してから締めを送る（要件 3・5）。
- 総括を `OnUpdateResultEx` →（台本が返らなければ）`OnUpdateResult` の 2 段で送る（要件 4）。
- 設定で入にすれば、起こしたゴーストが自分で差分を確かめ、差分が在るときだけ更新する（要件 9）。
- ゴーストに紐づくバルーンを、まとめた更新の 4 つ目の対象にする（要件 10）。
- 分かれ目をすべて決定論のテストで固定し、既存のテストを置き換え無しに消さない（要件 8）。

### Non-Goals

- 更新のオプション（`checkonly` ほか）と `OnUpdateCheck*`、`other_homeurl_override`（`update-check-options`）。
- `recommended.balloon`・`recommended.balloon.path` を読むこと、早送りキー、利用者が更新を途中でやめる操作（要件 6.4・6.5・6.7）。
- kanade の運行の変更。台詞の切れ目の口（`KanadeMsg::AwaitTalkGap`）を今の形のまま使う。見張りが 1 つだけである制限は残る（討議 6）。
- 取得の途中で通信を打ち切る口。エンジンは、取得 1 件が戻った後でだけ止まる。
- 台本の `\![reload,…]` と MCP の `reload` の振る舞いの変更、同じシェル・バルーンを使うほかのゴーストの読み直し。

## Boundary Commitments

### This Spec Owns

- 更新の手続きの順: 対象の順、待つ所、対象ごとの締め、読み直しを頼む時機、総括の 2 段、自動更新の枝、4 つ目の対象（`crates/areka/src/update/`）。
- エンジンの 2 つの口: MD5 の取り直しと、観測者の答えで止まる口（`crates/areka-update/`）。確かめる前の失敗の記録の水準を呼び手が選ぶ欄も足す（要件 9.10 のため。討議 7）。
- 更新が頼む読み直しの入口（`crates/areka-session/src/reload/update_entry.rs`）と、その終わりを更新の窓口へ伝える知らせ（`crates/areka-interface/src/layer_notice.rs` の `LayerNotice::UpdateReloadEnded`）。
- `areka-session` と更新の窓口が分け合う印と状態（`BUSY_UPDATE_RUNNING`・`ProbeLatchSlot`）。
- 自動更新の設定 2 項目、始める判断、待ちの列、確かめた日時の記憶（鍵 3 つ）。
- 紐づくバルーンを解く関数（起動の鎖の段 3・4 を切り出して共有する）。
- `doc/compat-architecture.md` §8 の該当行、網羅台帳の備考、`dist/README.txt`、`doc/settings-map.md` の P21・P22。

### Out of Boundary

- kanade（`crates/areka-kanade/`）のコード。1 行も変えない。
- 読み直しの窓口の判定の順、台本と MCP の読み直しの見え方（完了 `areka-P0-mcp-reload`）。足すのは、出どころ `Update` と終わりの知らせだけである。
- 起動と切替のときのバルーンの決め方の結果（完了 `areka-P0-ghost-standard-balloon` ほか）。鎖から関数を切り出すが、既存のテストが通ることで結果が変わらないことを示す。
- 取得・差分・確定・`delete.txt` の規則（完了 `areka-P0-update-engine`）。
- 設定の窓の土台（`areka-reactor`）。記述を足すだけで、部品は足さない。
- 完了した spec の文書。書き換えない（要件 7.7）。

### Allowed Dependencies

- `areka`（本体）→ `areka-session` → `areka-runtime`・`areka-ghost`・`areka-kanade`・`areka-sylphya` の向きを守る。`areka-session` は本体を呼ばない。起きた事は知らせ `LayerNotice` で伝え、本体の事情は `areka-interface` の印と状態を読む。
- 背景スレッド `update` が触れるのは、kanade の送出端、窓口への頼みの送出端、記憶の口 `Kvs`、ファイルだけである。`World` には触れない。
- `areka-update` は `areka` のほかのクレートに依らない（今のまま）。
- 外部のクレートと、本番のコードが読む環境変数を足さない（要件 7.8）。時計は `std::time::SystemTime` を使う。

### Revalidation Triggers

- `areka_update::run` の観測者の型、`Progress`・`UpdateOutcome` の変種が変わるとき: `update-check-options` が `checkonly`（差分で止める）・`testonly`（置き換えの前で止める）に同じ口を使う。
- 知らせ（`LayerNotice::UpdateReloadEnded`・`FreshBootTalkEnded`・`AutoUpdateCancelled`）、印の語 `BUSY_UPDATE_RUNNING`、状態 `ProbeLatchSlot`、関数 `ghost_switch::yield_auto_update` と、`areka-interface` の `ReloadOrigin`・`ReloadStage` が変わるとき: `shell-companion-balloon`・`mcp-reload` の後続。
- kanade の台詞の切れ目の口の約束（見張りは 1 つ・印なしの依頼は切れ目で `Reached`）が変わるとき: 待ちの終わり方の写し（`GapEnd`）を見直す。
- 起動の鎖 `resolve_balloon` の段 3・4 が変わるとき: 紐づくバルーンの決め方が一緒に変わる（`recommended.*` を読む仕様は、切り出した関数の先頭に段を足す）。
- 記憶の鍵 `areka.update.*` の名前と値の形が変わるとき。

## Architecture

### Existing Architecture Analysis

- **3 者の分担**: UI スレッドの窓口 `UpdateDesk`（`update/desk.rs`）が依頼を受けて対象を解き、背景スレッド `update`（`update/worker.rs`）が手続き `run_order`（`update/procedure.rs`）を 1 本の直列の関数として走らせる。外とのやり取りは口 `UpdatePorts` に集めてあり、テストは偽の口で順を判定する。この形を保つ。
- **今の欠け**: ⑴ 手続きはイベントの返事を受けたらすぐ次へ進む。⑵ 背景スレッドは依頼の時点の kanade の送出端しか持たず、読み直した後のゴーストへ送れない。⑶ エンジンの観測者は値を返さず、途中で止められない。⑷ 切替の終わりの知らせ `LayerNotice::SwitchEnded` は席を運ぶが、受け手 `desk_notices.rs` は着いたかどうかだけを窓口へ渡すので、別の席の切替の終わりでも窓口が動く。⑸ 更新の読み直しは切替の道（`request_ghost_switch`）を通り、面の出し直しが働かない。起動の知らせが無いと `OnGhostChanged` を送る。
- **使える既存の部品**: 台詞の切れ目の口 `KanadeMsg::AwaitTalkGap`（印なし）。読み直しの窓口 `reload.rs`（席の今のゴーストから切替先を組む `start_switch`、面を持ち越す `carries_shell_state`、シェル・バルーンだけを読み直す `advance_skins`）。起動の由来 `BootOrigin::Updated`（起動の知らせを 1 件送り、`OnBoot` へ続けない）。
- **大きさの制約**: `update/desk.rs` は 881 行、`areka-session/src/reload.rs` は 789 行である。新しい部分は兄弟のファイルへ置き、`desk.rs` からは対象の解決と読み直しの頼みを外へ出す。

### Architecture Pattern & Boundary Map

採ったのは research.md 5 節の**案 C**（背景スレッドの直列の手続きを土台にし、新しい部分を兄弟のファイルへ分ける）である。手続きを UI 側の状態機械へ移す案 B は、偽の口のテスト一式（`procedure_tests.rs` ほか）を書き直すことになるので採らない。

```mermaid
graph TB
    subgraph UiThread[UI thread]
        Entrances[Menu and script entrances]
        Desk[UpdateDesk]
        AutoQueue[AutoQueue]
        DeskReload[DeskReload]
        ReloadEntry[Reload update entry]
        Settings[Settings window]
    end
    subgraph WorkerThread[Update worker thread]
        Procedure[OrderProcedure]
        TargetRun[TargetRun]
        WorkerPorts[WorkerPorts]
    end
    Engine[areka-update engine]
    Kanade[Kanade actor of the seat]
    Store[Sylphya store]
    Entrances --> Desk
    AutoQueue --> Desk
    Settings --> Store
    Desk --> Procedure
    Procedure --> TargetRun
    TargetRun --> WorkerPorts
    WorkerPorts --> Engine
    WorkerPorts --> Kanade
    WorkerPorts --> DeskReload
    WorkerPorts --> Store
    DeskReload --> ReloadEntry
    ReloadEntry --> DeskReload
    ReloadEntry --> Kanade
```

**Architecture Integration**:
- 選んだ形: 口（ports）で外を切った直列の手続き。待ちも読み直しも「口を呼んで答えを待つ」1 行として手続きに現れる。
- 境界: 手続き（順を決める・純粋に近い）／本物の口（kanade・窓口・エンジン・記憶に触れる）／窓口（UI スレッドの状態）／session の読み直し（窓と実行系を組み直す）の 4 つに分ける。
- 保つ形: 窓口は `World` の NonSend に 1 つ、背景スレッドは 1 本、終了は門 `WorkGate` が待つ、記録は構造化の欄（`event = …`）で残す。
- 新しい部品の理由: 待ちと読み直しの往復は背景スレッドが UI の完了を待つ初めての形なので、返信端つきの頼み（`DeskAsk::ReloadGhost`・`ReloadSkin`）を足す。自動更新は、UI と背景スレッドが同じ瞬間に「取りやめる」「始める」を決めうるので、1 つの原子的な掛け金 `ProbeLatch` で決める。切替の入口が同じ巡の中で答えを得られるよう、掛け金の型と置き場 `ProbeLatchSlot` は `areka-interface` に置く。起動の台詞の終わりは UI 側の候補の列が待ち、背景スレッドを塞がない（討議 3）。
- steering との整合: 1 ファイル 1,000 行の目安、`areka-session` は本体を引かない約束、`unsafe` を足さない、記録の水準は `logging.md` の表に従う。

**依存の向き**（`crates/areka/src/update/` の中。番号の小さい層は、大きい層を引かない）:

1. 純粋な層: `refs.rs`・`auto_due.rs`・`target_spec.rs`・`ports.rs`（口の定義と値の型）。`World` とスレッドに触れない（`target_spec.rs` はファイルを読む）。
2. 手続きの層: `target_run.rs` → `procedure.rs`。口 `UpdatePorts` だけを通して外とやり取りする。
3. 背景スレッドの層: `worker_ports.rs`・`worker.rs`。`World` に触れない。
4. 窓口の層（UI スレッド）: `resolve.rs`・`desk.rs`・`desk_reload.rs`・`readonly_refusal.rs`・`auto.rs`・`seat_gone.rs`・`mod.rs`。窓口の状態 `UpdateDesk` を分け合う 1 つのまとまりで、層の中は互いに引いてよい。

`areka-session` の新しい関数と、`areka-interface` の型 `ProbeLatch` は、どの層からも使える。`areka-session` から本体へは、知らせと、`areka-interface` の印・状態だけを通る。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 手続き・窓口 | Rust 2024・`crates/areka`（既存） | 順・待ち・読み直しの頼み・自動更新の列 | 新しい依存なし |
| エンジン | `crates/areka-update`（既存） | 取り直し・止める口 | 公開面が変わる（下の EngineRetryStop） |
| 読み直し | `crates/areka-session`（既存） | 更新の入口・終わりの知らせ・由来の区分・紐づくバルーン | `reload.rs` は 900 行未満に保つ |
| 台詞の切れ目 | `crates/areka-kanade`（既存・変更なし） | `KanadeMsg::AwaitTalkGap`（印なし） | 見張りは 1 つ |
| 記憶 | `crates/areka-sylphya`（既存） | 設定 2 つ（App の層）・確かめた日時（Ghost の層） | 鍵を 3 つ足す |
| 設定の窓 | `crates/areka-reactor`（既存・変更なし） | ページ「更新」を記述で足す | 部品 `Toggle`・`Integer` を使う |
| 往復 | `areka_actor::reply_channel`（既存） | 背景スレッドが UI と kanade の答えを待つ | 時間切れなし |

## File Structure Plan

### Directory Structure

```
crates/areka-update/src/
├── lib.rs                  # 変更: 取り直しのくり返し・観測者の答えで止まる・記録の水準の欄
├── outcome.rs              # 変更: Proceed・Progress::CommitBegin・UpdateOutcome::Stopped
├── testkit.rs              # 変更: FakeFetch に「呼ばれるたびに次の答え」を返す表
├── retry_tests.rs          # 新規: 取り直しの回数・上限・フォルダが元のまま
└── stop_tests.rs           # 新規: 止める口（各進捗で止める・作業場所の片付け）

crates/areka/src/update/
├── mod.rs                  # 変更: UpdateReason::Auto・TargetSpec／UpdateOrder の欄・受付（自動更新の取りやめ）
├── ports.rs                # 新規: 口 UpdatePorts と値の型（procedure.rs から移す・待ちと読み直しを足す）
├── procedure.rs            # 変更: 要求 1 件の一周（ProcessExec・対象の列・4 つ目の対象・総括の 2 段）
├── target_run.rs           # 新規: 対象 1 つの一周（観測者・待つ所・締め・読み直しの頼み・自動更新の始まり）
├── refs.rs                 # 変更: TargetEnd::Silent・総括の 2 形を両方組む
├── worker.rs               # 変更: スレッドと仕事・DeskAsk（返信端つきの頼み・依頼の番号）
├── worker_ports.rs         # 新規: 本物の口 KanadePorts（worker.rs から移す・待ち・往復・門・記憶）
├── desk.rs                 # 変更: 段（AutoProbing）・頼みの捌き・忙しさの問い。解決と読み直しを外へ出す
├── desk_reload.rs          # 新規: 読み直しの頼みに答える・終わりの知らせを受ける・古い残りを消す
├── target_spec.rs          # 新規: 純粋。対象 1 つを組む・正典の順・3 つを全部含むか・同じ物かの判定
├── resolve.rs              # 新規: 対象の解決（desk.rs から移す・World を読む）
├── auto_due.rs             # 新規: 純粋。間隔の判定・始めるかの判定・日時の読み書きの形・時計の型
├── auto.rs                 # 新規: 自動更新の候補の列・始める条件・起動の台詞の終わりの受け口・台詞の切れ目の待ち
├── readonly_refusal.rs     # 変更: 総括の 2 段（返事を覗いて続きを送る）
├── seat_gone.rs            # 変更: 候補の列・読み直しの返信待ち・断りの続きも捨てる
└── update_cue.rs           # 変更なし（並べ替えは target_spec.rs の 1 か所）

crates/areka/src/settings/
├── auto_update.rs          # 新規: 2 項目の値の持ち主（起動の読み・書く仕事）
├── model.rs                # 変更: ページ「更新」・項目 2 つ・間隔の入力可否
├── apply.rs                # 変更: 検査と書きの振り分け
└── mod.rs                  # 変更: 窓へ渡す値

crates/areka/src/desk_notices.rs  # 変更: UpdateReloadEnded・FreshBootTalkEnded・AutoUpdateCancelled を更新の窓口へ渡す。SwitchEnded の腕を消す

crates/areka-interface/src/
├── probe_latch.rs         # 新規: ProbeLatch（確かめている／始めた／取りやめた）と、その置き場 ProbeLatchSlot
├── layer_notice.rs         # 変更: 知らせ 3 つを足し、SwitchEnded を消す
└── reload_in_flight.rs     # 変更: ReloadOrigin::Update・ReloadStage::Skins の欄 balloon_from・ReloadEnd

crates/areka-session/src/
├── reload.rs               # 変更: start_switch に起動の知らせ・終わりの知らせ 4 か所
├── reload/update_entry.rs  # 新規: 更新が頼む読み直しの入口（ghost／shell／balloon）
├── ghost_switch.rs         # 変更: 印の語 BUSY_UPDATE_RUNNING と、自動更新を取りやめる関数 yield_auto_update
├── ghost_switch_boot.rs    # 変更: 起動の由来の決め方の順（起動の知らせが在れば Updated）
├── ghost_switch_notice.rs  # 変更: SwitchEnded を送る 2 か所を消す・BootTalkEnded で FreshBootTalkEnded を送る
├── ghost_session.rs        # 変更: SeatedSession に起動の区分 BootClass
├── ghost_session_runtime.rs# 変更: shiori の読み直しで区分を Reread にする
├── shell_balloon_switch.rs # 変更: 今の位置で見る語を BUSY_UPDATE_RUNNING へ・受理を決めた所で yield_auto_update
├── ghost_switch_entry.rs   # 変更: 同上（台本からの切替は、受理を決めた所で yield_auto_update だけを呼ぶ）
├── ghost_swap/mod.rs       # 変更: 席で進んでいる操作の問いを公開する
├── ghost_swap/director.rs  # 変更: 番の交代で見る語を BUSY_UPDATE_RUNNING へ・交代を決めた所で yield_auto_update
├── boot_resolve.rs         # 変更: 鎖の段 3・4 を関数 declared_balloon へ切り出す
└── boot_linked_balloon.rs  # 新規: 紐づくバルーンを解く公開の関数

crates/areka-sylphya/src/{keytable.rs, persist/mod.rs}   # 変更: 鍵 3 つ
crates/areka-session/src/alert.rs                        # 変更: 告知の語（鍵 3 つぶん）
crates/areka/src/main.rs                                 # 変更: 設定の起動の読み
doc/compat-architecture.md・doc/settings-map.md・doc/ukadoc-coverage/ledger/shiori.toml・dist/README.txt  # 変更
```

テストのファイルは「Testing Strategy」に挙げる。1,000 行の目安はテストのファイルにも当たる。`update/worker_tests.rs`（今 974 行）と `settings/apply_tests.rs`（今 934 行）には書き足さず、新しい判定は兄弟のファイル（`update/worker_gate_tests.rs`・`settings/apply_auto_update_tests.rs`）に置く。既存の判定の書き換えで行が増えるときも、同じ兄弟のファイルへ出す。行数の見込みは、`desk.rs` 600 行前後（解決 160 行と読み直し 200 行を出し、段と番号を足す）、`target_run.rs` 450 行前後、`worker_ports.rs` 400 行前後、`reload.rs` 830 行前後である。

### Modified Files

- `crates/areka/src/update/procedure.rs` — 後送りの列（`UpdateTail` を積む所）と、読み直しを最後に 1 回頼む枝を消す。口の型は `ports.rs` へ移す。
- `crates/areka/src/update/desk.rs` — `reload`・`send_tail`・`drop_tail`・`on_switch_end`・`abandon_reload`・`reload_folder` と欄 `after_switch` を消す（`desk_reload.rs` が置き換える）。`Here`・`resolve_targets`・`resolve` は `resolve.rs` へ、`target`・`skip` は `target_spec.rs` へ移す。
- `crates/areka/src/update/mod.rs` — `SummaryKind` を `UpdateOrder` から外す（総括は常に 2 形）。`UpdateOrder::ghost_folder` を消す（切替先は読み直しの窓口が席から組む）。`UpdateTail` は `refs::progress_events` の戻り値の型として残す。
- `crates/areka/src/desk_notices.rs` — `take_notices` の `SwitchEnded` の腕を、`UpdateReloadEnded` → `desk_reload::on_reload_ended`、`FreshBootTalkEnded` → `auto::on_boot_talk_ended`、`AutoUpdateCancelled` → `desk::on_auto_cancelled` の 3 つに替える。定常到達の腕は変えない。インストールの窓口が次の切替を頼むより先に更新の窓口が読み直しの終わりを受けるよう、今の 1 つの系の中で、届いた順に渡す。
- `crates/areka-interface/src/layer_notice.rs` — `SwitchEnded` は、受け手が更新の窓口だけなので、変種と、`ghost_switch_notice.rs` の 2 か所の送りを消す。この変種を見ているテスト（`layer_notice_tests.rs`・`boot_switch_notices_tests.rs`・`ghost_switch_notice_tests.rs`）を同じ段で直す。

### 組み立ての順（タスクの段）

どの段も、終えた時点で組み立てと既存のテストが通る形にする。並べて進められるのは、段 1 と段 2、段 1 と段 3 である。段 2 と段 3 はどちらも `crates/areka-session/` を触るので、順に進める（段 2 → 段 3）。段 4 は、段 1 が型を合わせたファイル（`worker.rs`・`procedure.rs`・`refs.rs`）を動かすので、段 1 の後に置く。段 4 は振る舞いを変えない移動だけで、後の段が大きなファイルを触らずに済むようにする。

| 段 | 中身 | 触る境界 | 前提 | 見込み |
|---|---|---|---|---|
| 1 | エンジン: 取り直し・止める口・`CommitBegin`・`Stopped`・記録の水準・偽の取得口。呼び手は型に合わせるだけにする（`worker.rs` の呼び出し、`refs.rs` の `progress_events`・`complete_refs` と `procedure.rs` の `run_target` の網羅の `match`、`areka-update/src/lib.rs` の文書の例） | `crates/areka-update/`・`update/{worker, refs, procedure}.rs` | なし | 4〜5 |
| 2 | 記憶の鍵 3 つ・設定の値の持ち主・ページ「更新」 | `areka-sylphya`・`areka-session/alert.rs`・`areka/src/settings/` | なし | 3〜4 |
| 3 | session: 更新の読み直しの入口・終わりの知らせ・起動の台詞の終わりの知らせ・印の語 `BUSY_UPDATE_RUNNING`・取りやめの関数 `yield_auto_update`（足すだけ。2 つの知らせは、本体の側で段 7・9 まで受け手が無い。語 `BUSY_UPDATE_RUNNING` は、足した時点では `BUSY_UPDATE` と同じ値を書く。`ProbeLatchSlot` は段 9 まで空なので、`yield_auto_update` はいつも「通してよい」を返す。どれも段 9 まで振る舞いを変えない。`SwitchEnded` は段 7 で消す）・起動の区分・紐づくバルーンの関数・操作の問い | `crates/areka-interface/`・`crates/areka-session/`・`update/desk.rs`（印の書き） | 2（`areka-session`） | 5〜6 |
| 4 | 置き場の整理（振る舞いを変えない）: 口の型を `ports.rs` へ、本物の口を `worker_ports.rs` へ、対象の解決を `resolve.rs`・`target_spec.rs` へ移す | `update/{ports, procedure, worker, worker_ports, desk, resolve, target_spec}.rs` | 1 | 2〜3 |
| 5 | 待つ所: 口 `wait_gap`・`OnUpdateReady` の後と照合の結果の後の待ち・その場で送る締めの後の待ち・門の書く段を置き換えの直前へ・終了とゴーストが居なくなる場合（読み直しをまたぐ締めの後の待ちは段 7） | `update/{ports, target_run, procedure, worker_ports}.rs` | 1・4 | 4〜5 |
| 6 | 対象の順（ゴースト → シェル → バルーン）・読み取りだけの断りの 2 段 | `update/{target_spec, resolve, mod, readonly_refusal, desk}.rs` | 4 | 2〜3 |
| 7 | 対象ごとの締めと読み直し・総括の 2 段: 返信端つきの頼み・依頼の番号・`desk_reload.rs`・後送りの列と `LayerNotice::SwitchEnded` を消す | `update/{mod, target_run, procedure, refs, worker, worker_ports, desk, desk_reload, seat_gone}.rs`・`desk_notices.rs`・`areka-interface/src/layer_notice.rs`・`areka-session/src/ghost_switch_notice.rs` | 3・5 | 6〜7 |
| 8 | 紐づくバルーン（4 つ目の対象） | `update/{procedure, worker_ports, target_spec, resolve}.rs` | 3・7 | 2〜3 |
| 9 | 自動更新: `ProbeLatch`・判定・候補の列（台詞の切れ目の待ち）・段 `AutoProbing`・手続きの枝・確かめの走行と写しの時機・日時の書き・印 `BUSY_UPDATE_RUNNING` を段から書くこと・取りやめの知らせの受け | `areka-interface/src/probe_latch.rs`・`update/{auto_due, auto, desk, mod, target_run, procedure, worker_ports}.rs`・`desk_notices.rs` | 2・3・7・8 | 7〜10 |
| 10 | 文書・台帳・説明・設定の地図（部品 Docs の節のとおり） | `doc/`・`dist/` | 5〜9 | 2 |
| 11 | 実機の 1 周（要件 8.10 の 7 項目） | 記録だけ | 10 | 1 |

合わせて 38〜49 タスクになる。research.md の見込み（29〜40）より多いのは、`desk.rs` と `worker.rs` を分ける段 4、段ごとに組み立てを通すための手直し、討議 4 の「確かめの走行」を数えたためである。

## System Flows

### Flow 1: 対象 1 つ（ゴーストが `changed` になる場合）

```mermaid
sequenceDiagram
    participant W as Worker
    participant E as Engine
    participant K1 as Kanade before reload
    participant D as Desk
    participant R as Reload desk
    participant K2 as Kanade after reload
    W->>K1: OnUpdateBegin
    W->>E: run
    E-->>W: DiffDecided
    W->>K1: OnUpdateReady
    W->>K1: AwaitTalkGap
    K1-->>W: Reached
    loop each file and each retry
        E-->>W: DownloadBegin
        W->>K1: OnUpdate.OnDownloadBegin
        E-->>W: Md5Compared
        W->>K1: MD5CompareBegin then Complete or Failure
        W->>K1: AwaitTalkGap
        K1-->>W: Reached
    end
    E-->>W: CommitBegin
    Note over W: enter the write section of the gate
    E-->>W: Updated
    W->>D: ReloadGhost with OnUpdateComplete
    D->>R: request_update_reload
    R->>K2: boot with OnUpdateComplete as boot event
    R-->>D: UpdateReloadEnded Done
    D-->>W: Done with the new sender
    W->>K2: AwaitTalkGap
    K2-->>W: Reached
    W->>K2: next target or summary
```

- **待つ所は 3 種だけ**である: ⑴ `OnUpdateReady` の後 ⑵ 照合の結果の後（最後のファイルでは、これが置き換えの前の待ちを兼ねる） ⑶ 締めの後。ほかの所では待たない（要件 2.8）。
- **待ちは毎回 kanade に尋ねる**。直前のイベントに台本が返ったかは見ない。`OnUpdateBegin` の台詞が再生中のまま `OnUpdateReady` に返事が無い場合も、正典どおり待つためである。再生中の台詞が無ければ、kanade はすぐ `Reached` を返す（決まった長さの待ちは足さない・要件 2.3）。
- **門の「書く段」に入るのは `CommitBegin` の時だけ**である。取得と待ちの間は書く段の外に居るので、終了は待たされない（討議 1）。
- **読み直した後のゴーストへは、定常に入ってから送る**。読み直しの窓口は、切替先が定常に入った時に終わりを知らせる。kanade は定常でないとイベントを捨てるので、これより前には送らない（要件 3.11）。

### Flow 2: 待ちの終わり方と、その後の進み方

| kanade と門の答え | `GapEnd` | その後 |
|---|---|---|
| `TalkGap::Reached` | `Reached` | 先へ進む。置き換わった台詞の終わり・利用者の中断・台詞なしは、どれもこの答えになる（要件 2.3〜2.5） |
| 返信端の脱落で、門は閉じていない | `Unwatched` | 見張りを別の依頼に取られたか、kanade が止まった。先へ進み、この要求の残りでは待たない。kanade が止まっていれば、次に送る時に「閉じた」が返る |
| `TalkGap::Left` の理由が切替（`GapLeft::GhostChange`）か定常でない（`NotSteady`）で、門は閉じていない。または送出端が切れている | `GhostGone` | 以後のイベントを送らない。その対象はファイルの上で最後まで進め、残りの対象・総括・読み直しをしない（要件 2.12） |
| 門が閉じている（アプリか Windows の終了）。または `TalkGap::Left` の理由が終了（`GapLeft::Closing`。メニューの「終了」・席を閉じる操作で、kanade が終了の保留に入った） | `Closing` | 観測者が `Proceed::Stop` を返す。エンジンは作業場所を片付けて `Stopped` で戻る。イベントを送らない（要件 2.11） |

- メニューの「終了」では、門が閉じるより先に kanade が終了の保留に入る（門が閉じるのは、OS のセッションの終了と、メッセージループを抜けた後だけである）。そこで、kanade の答えが終了なら門と同じに扱う。口は「終了を見た」を覚え、以後の観測者の答えを `Stop` にする（討議 1）。
- イベントの送信が「閉じた」で返った場合は、終了か切替かを見分けられない。この場合は今のとおり `GhostGone` の道に入り、次の待つ所か門で終了が分かれば止まる。

### Flow 3: 窓口の段

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> AwaitingExec: manual order
    Idle --> Running: script order
    Idle --> AutoProbing: auto order
    AwaitingExec --> Running: Started
    AwaitingExec --> Idle: OrderDone
    AutoProbing --> Running: Engaged
    AutoProbing --> Idle: OrderDone
    AutoProbing --> Idle: cancelled by an accepted switch or manual order
    Running --> Idle: OrderDone
```

- `AutoProbing` は、自動更新が `OnUpdateProcessExec` を送り、差分を確かめている間である。起動の台詞の終わりは、依頼を背景スレッドへ渡す前に候補の列が待つので、この段に入っていない（討議 3）。
- この間に切替・番の交代・手の更新が受け付けられたら、受け付けた側が `ProbeLatch::cancel` を試みる（切替と番の交代は `yield_auto_update`、手の更新は窓口の受付）。成功すれば、その場で求めを通す（要件 9.20）。取りやめた時から、窓口は忙しくない扱いになる。段を `Idle` に戻して依頼の番号を進めるのは、手の更新ではその場、切替と番の交代では知らせ `AutoUpdateCancelled` を受けた時（同じ巡の中か、巡の外なら入口を呼んだ手続きが戻る前）である。背景スレッドが先に `ProbeLatch::engage` に成功していれば、`Running` と同じに断る（要件 9.21）。
- 取りやめるのは、受け付けると決まった求めだけである。ほかの理由で断られる切替では取りやめない。どの席の切替でも取りやめる（今の「更新中は断る」が全席に掛かるため）。台本からのゴースト切替は、`Running` の間は今のとおり止めないが、`AutoProbing` の間は取りやめる（討議 2）。
- 取りやめた依頼の背景スレッドは、取得 1 件が戻った時に掛け金を見て、何も送らずに終わる。その後に届く `OrderDone` は、依頼の番号が今の依頼と違うので窓口が読み捨てる。取りやめた直後に受けた手の更新は、この取得 1 件が戻るまで始まらない（最長で取得の時間切れ。取得を打ち切る口は足さない）。
- `Idle` へ戻るたびに、預かった手の要求（`held`）→ 自動更新の候補の列、の順に次を始める。

### Flow 4: 自動更新を始めるまで

```mermaid
flowchart TD
    A[BootTalkEnded for a seat] --> B{boot class is Fresh}
    B -- no --> X[do nothing]
    B -- yes --> C{setting on and not readonly}
    C -- no --> X
    C -- yes --> Q[push the seat to the queue]
    Q --> P{desk idle and seat free and homeurl known}
    P -- no --> Q
    P -- yes --> H{any homeurl}
    H -- no --> X2[drop with a record]
    H -- yes --> U{interval elapsed}
    U -- no --> X2
    U -- yes --> G[ask the talk gap and poll the reply]
    G -- reached --> S[start the auto order]
    G -- watcher taken --> Q
    G -- ghost left --> X2
```

- 「seat free」は、その席で台詞の終わりを待つ操作（ゴースト切替・読み直し・シェルとバルーンの切替・呼び出し）が進んでいないことである。台詞の切れ目の見張りを、ほかの操作から奪わないために見る。交代モードが入のときは、表示中の席の候補だけを始める。
- 条件がそろった候補は、候補の列が印なしの `KanadeMsg::AwaitTalkGap` を席の kanade へ頼み、返信の受け手を毎 tick 覗く（先例は `homeurl` の照会の `peek_homeurl`）。`Reached`（要件 9.4 の「再生中の台詞を持たなくなった時」）で依頼を背景スレッドへ渡し、背景スレッドはすぐ `OnUpdateProcessExec`（`auto`）を送る。見張りを取られたら候補を列に残し、条件がそろった時にもう一度頼む。切替・終了で答えが `Left` なら捨てる。
- 台詞を待つ間、窓口の段は `Idle` のままである。手の更新も切替も、取りやめ無しでそのまま受けられる（討議 3）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.3, 1.4, 1.6, 1.8 | 同じファイルを同じ進捗でもう一度流す・回数はファイルごと・間を空けない | EngineRetryStop | `run` の内側のくり返し・`Progress::DownloadBegin`／`Md5Compared` | 1 |
| 1.2 | 上限は 2 回 | EngineRetryStop | `MD5_RETRY_LIMIT` | — |
| 1.5 | 上限を超えたら `md5 miss`・残りを取らない・フォルダは元のまま | EngineRetryStop・TargetRun | `FailReason::Md5Mismatch` → `refs::failure_word` | 1 |
| 1.7 | MD5 のほかの失敗は取り直さない | EngineRetryStop | 取得の失敗の腕は今のまま | — |
| 1.9 | シェル・バルーンは `OnUpdateOther*` | TargetRun | `EventNames::for_kind` | — |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6 | 待つ所・待ちの間は進めない・台詞が無ければ待たない・置き換わりと中断・上限なし | TargetRun・WorkerPorts | `UpdatePorts::wait_gap`・`GapEnd` | 1・2 |
| 2.7 | 締めの後も待つ | TargetRun | 待つ所 ⑶ | 1 |
| 2.8 | ほかの所では待たない | TargetRun | 待つ所の表 | 1 |
| 2.9 | 待ちの間も UI を止めない | WorkerPorts | 背景スレッドで待つ | — |
| 2.10 | 更新中の今の扱いを保つ | UpdateDesk・LayerPorts | `BUSY_UPDATE`・`BUSY_UPDATE_RUNNING` | 3 |
| 2.11 | 待ちの途中の終了（門・kanade の終了の答え） | EngineRetryStop・WorkerPorts | `Proceed::Stop`・`UpdateOutcome::Stopped`・門・`GapLeft::Closing` | 2 |
| 2.12 | 待ちの途中でゴーストが居なくなる | TargetRun | `GapEnd::GhostGone` | 2 |
| 3.1, 3.9, 3.13 | 対象ごとに締める・`none` と失敗はその場で・締めは 1 件 | TargetRun | 締めの表 | 1 |
| 3.2, 3.3 | ゴースト → シェル → バルーン・`updateother` は書かれた順 | TargetResolve | `canonical_kinds` | — |
| 3.4, 3.5, 3.10, 3.11, 3.12 | ゴーストを読み直してから締め・`\![reload,ghost]` と同じ見え方・続きは新しいゴーストへ | TargetRun・DeskReload・ReloadUpdateEntry | `reload_ghost`・`UpdateReload::Ghost`・`UpdateReloadEnded` | 1 |
| 3.6, 3.7 | シェル・バルーンだけを読み直してから締め | TargetRun・DeskReload・ReloadUpdateEntry | `reload_skin`・`UpdateReload::Shell`／`Balloon` | — |
| 3.8 | 今使っていない物は読み直さない | TargetResolve・TargetRun | `TargetSpec::in_use` | — |
| 3.14 | ゴーストを起こせない | DeskReload | `ReloadAnswer::Lost` | — |
| 3.15, 3.16 | 読み直せない・始められない | DeskReload | `ReloadAnswer::Kept` | — |
| 3.17 | 読み直すのは依頼したゴーストだけ | DeskReload | `DeskAsk::ShellChanged`（今のまま） | — |
| 3.18 | 古い残りを読み直しの後で消す | DeskReload | `areka_update::purge_committed` | — |
| 3.19 | リソースの照会は 1 回 | OrderProcedure | `UpdatePorts::resources` | — |
| 3.20 | 引数で起こしたゴーストも読み直す | ReloadUpdateEntry | `start_switch`（席の今のゴーストから組む） | — |
| 4.1, 4.2, 4.3, 4.4, 4.5 | 総括の 2 段 | OrderProcedure | `refs::summary_refs`（2 形） | — |
| 4.6, 4.7 | 総括を送らない場合・代わりの台詞を出さない | OrderProcedure | `OrderEnd::stop` | — |
| 4.8 | 読み取りだけの断りの 2 段 | ReadonlyRefusal | 返信端を覗く | — |
| 5.1, 5.2, 5.3 | 読み直しの後の姿 | ReloadUpdateEntry | `reload::carries_shell_state` | — |
| 5.4, 5.5 | 切替・起動の知らせが紛れ込まない | ReloadUpdateEntry | `switch_to` の由来の決め方 | — |
| 6.1, 6.2 | 入口・Reference・失敗理由・19 語を変えない | 全体 | `refs.rs` の定数は足さない | — |
| 6.3 | 理由は 3 つ | UpdateDesk | `UpdateReason::Auto` | — |
| 6.4 | `recommended.*` を読まない | LinkedBalloon | `declared_balloon` | — |
| 6.5, 6.7 | 早送りキー・`artificial` を持たない | TargetRun | 分岐を足さない | — |
| 6.6 | 更新のオプションは今のとおり断る | —（`update_cue.rs` は変更なし） | — | — |
| 6.8 | 写しは対象の直前・やめた後は写さない | OrderProcedure | `prepare_target` を呼ぶ位置 | — |
| 6.9 | 全部入るか 1 つも入らないか | EngineRetryStop | 止めるのは置き換えの前だけ | — |
| 7.1, 7.2, 7.3 | 待ち・取り直し・読み直し・総括の記録 | TargetRun・EngineRetryStop・DeskReload・OrderProcedure | Monitoring の表 | — |
| 7.4, 7.5, 7.6, 7.10 | 文書・台帳・説明・設定の地図 | Docs | — | — |
| 7.7 | 完了した spec の文書を書き換えない | Docs | — | — |
| 7.8 | 環境変数と外部のクレートを足さない | 全体 | Technology Stack | — |
| 7.9 | 完了時の申し送り | Docs | `update-check-options` の brief・`roadmap.md` の覚え書き | — |
| 7.11 | 自動更新の記録 | AutoQueue・OrderProcedure | Monitoring の表 | 4 |
| 8.1, 8.2, 8.3, 8.4, 8.6, 8.12, 8.13 | 順・待ち・総括・読み直し・写し・自動更新・紐づくバルーンの判定 | Testing Strategy | 偽の口 `FakePorts` | — |
| 8.5 | エンジンの取り直しの判定 | Testing Strategy | `FakeFetch::serve_seq` | — |
| 8.7, 8.8, 8.9 | 既存のテストを消さない・更新の外が変わらない・ネットへ出ない | Testing Strategy | — | — |
| 8.10, 8.11 | 実機の 1 周・確かめていない事を書く | Testing Strategy | `real-machine.md`（実装の時に作る） | — |
| 9.1, 9.3 | 設定の 2 項目・間隔の入力可否 | AutoUpdateSettings・SettingsModel | `SettingId` 2 つ・`PersistKey` 2 つ | — |
| 9.2, 9.4, 9.5 | 始めるかの判断・起動の台詞の後・読み直しでは始めない | BootClass・AutoQueue・AutoDue | `FreshBootTalkEnded`・`is_due` | 4 |
| 9.6, 9.7 | 対象はメニューと同じ・`OnUpdateProcessExec`（`auto`） | AutoQueue・OrderProcedure | `UpdateReason::Auto` | 4 |
| 9.8, 9.9, 9.10, 9.11 | 差分が分かるまで送らない・0 件と確かめる前の失敗は 0 件 | TargetRun・EngineRetryStop | 観測者の中で始まりを送る・`EarlyFailureLog::Warn` | — |
| 9.12, 9.13 | 総括に載せる対象 | OrderProcedure | `TargetEnd::Silent` | — |
| 9.14 | 確かめた日時 | WorkerPorts・AutoDue | `note_checked`・`write_checked` | — |
| 9.15, 9.18 | 重なったら待つ・途中で居なくなる | AutoQueue・UpdateDesk | 候補の列 | 3・4 |
| 9.16, 9.17, 9.19 | 読み取りだけ・画面を出さない・更新先が無い | AutoQueue | 始める条件 | 4 |
| 9.20, 9.21 | 確かめている間は取りやめる・始めた後は断る | ProbeLatch・UpdateDesk・LayerPorts | `engage`・`cancel`・`yield_auto_update` | 3 |
| 9.22 | 差分が在ると分かるまで写さない | TargetRun・EngineRetryStop | 確かめの走行・`UpdatePorts::needs_copy` | — |
| 10.1, 10.10 | 紐づくバルーンの決め方・起動の決め方は変えない | LinkedBalloon | `linked_balloon_for_ghost` | — |
| 10.2, 10.3 | 3 つを全部対象にする要求だけ | TargetResolve | `UpdateOrder::linked` | — |
| 10.4, 10.5, 10.6 | 今のバルーンと同じなら足さない・当たらなければ飛ばす・ゴーストの後で解く | OrderProcedure・WorkerPorts | `UpdatePorts::linked_balloon` | — |
| 10.7, 10.8, 10.9 | 一連のイベントと総括・読み直さない・写し | TargetRun | `TargetSpec::in_use = false` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| EngineRetryStop | `areka-update` | 取り直しと、観測者の答えで止まる口 | 1.1〜1.8・2.11・6.9・9.10 | `Fetch`（P0） | Service |
| UpdatePorts | 手続きの口 | 手続きが外とやり取りする口の定義 | 2・3・9・10 | — | Service |
| OrderProcedure | 手続き | 要求 1 件の一周 | 3.19・4・6.8・9.7・9.12・9.13・10.4〜10.6 | UpdatePorts（P0） | Service |
| TargetRun | 手続き | 対象 1 つの一周 | 1.5・1.9・2・3.1・3.4〜3.13・9.8〜9.11・10.7〜10.9 | UpdatePorts（P0）・`refs`（P0） | Service |
| WorkerPorts | 背景スレッド | 本物の口（kanade・窓口・エンジン・門・記憶） | 2.9・2.11・9.14 | kanade（P0）・UpdateDesk（P0）・`WorkGate`（P0） | Service |
| UpdateDesk | UI | 段・頼みの捌き・忙しさの問い | 2.10・6.3・9.15・9.20・9.21 | WorkerPorts（P0） | State |
| DeskReload | UI | 読み直しの頼みに答える | 3.4〜3.7・3.14〜3.18 | ReloadUpdateEntry（P0） | State |
| TargetResolve | UI・背景 | 対象の解決と順 | 3.2・3.3・3.8・10.2・10.3 | `areka-ghost` の目録（P0） | Service |
| ReadonlyRefusal | UI | 読み取りだけの断りの 2 段 | 4.8 | kanade（P0） | State |
| ProbeLatch | `areka-interface` | 自動更新の「確かめている／始めた／取りやめた」 | 9.20・9.21 | — | State |
| AutoDue | 純粋 | 間隔の判定と日時の形 | 9.4・9.14 | — | Service |
| AutoQueue | UI | 候補の列と始める条件 | 9.2・9.4〜9.6・9.15〜9.19・7.11 | UpdateDesk（P0）・AutoUpdateSettings（P0） | State |
| ReloadUpdateEntry | `areka-session` | 更新が頼む読み直しの入口と終わりの知らせ | 3.5・3.6・3.7・3.20・5.1〜5.5 | `reload.rs`（P0） | Service |
| LayerPorts | `areka-interface`・`areka-session` | 更新の窓口との間の知らせ・印・状態 | 2.10・3.11・9.4・9.20・9.21 | — | State・Event |
| BootClass | `areka-session` | 起動の区分（起こした／読み直した） | 9.5 | `BootOrigin`（P0） | State |
| LinkedBalloon | `areka-session` | 紐づくバルーンを解く | 10.1・10.10・6.4 | `boot_resolve`（P0） | Service |
| AutoUpdateSettings | 設定 | 2 項目の値の持ち主 | 9.1〜9.3 | `Kvs`（P0） | State |
| SettingsModel | 設定 | ページ「更新」の記述 | 9.1・9.3 | `areka-reactor`（P1） | — |
| Docs | 文書 | 対応表・台帳・説明・設定の地図を新しい流れに合わせる | 7.4〜7.10 | — | — |

### エンジン（`crates/areka-update/`）

#### EngineRetryStop

| Field | Detail |
|-------|--------|
| Intent | MD5 が合わないファイルを取り直し、観測者の答えで置き換えの前に止まる |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 2.11, 6.9, 7.2, 9.10 |

**Responsibilities & Constraints**
- ファイルごとのループの内側で、取得 → 照合を最大 3 回くり返す。くり返すのは MD5 の不一致だけで、取得の失敗はその場で失敗にする。回数はファイルごとに 0 から数える。間に待ち時間を置かない。
- 取り直すたびに `warn!` を 1 件残す（更新先・ファイル名・何回目か・定義の MD5・落とした MD5）。
- 観測者の答えが `Proceed::Stop` なら、作業場所を片付け、`info!` を 1 件残して `UpdateOutcome::Stopped` で戻る。`error!` は出さない。止まれるのは、置き換えを始める前の進捗（`ManifestFetched`・`DiffDecided`・`DownloadBegin`・`Md5Compared`・`CommitBegin`）だけである。`Committed`・`Deleted` の答えは読まない。
- 置き換えの直前に `Progress::CommitBegin` を 1 回渡す。呼び手は、ここで門の書く段へ入る。
- `DiffDecided` を渡すまで、対象のフォルダにも作業場所にも何も書かない（今の作りのまま。作業場所を作るのは `DiffDecided` の後である）。自動更新の「確かめの走行」がこれに依るので、テストで固定する（討議 4）。
- `UpdateRequest::early_failure` が `Warn` のとき、差分が決まる前の段（入口・定義ファイル・差分）の失敗を `error!` でなく `warn!` で残す。既定は `Error`（今のまま）。

**Contracts**: Service [x]

##### Service Interface
```rust
/// 観測者の答え。
pub enum Proceed { Continue, Stop }

/// 1 ファイルの取り直しの上限（最初の取得は数えない）。
pub const MD5_RETRY_LIMIT: u32 = 2;

/// 差分が決まる前の失敗の記録の水準。
pub enum EarlyFailureLog { Error, Warn }

pub struct UpdateRequest<'a> {
    pub homeurl: &'a str,
    pub target: &'a Path,
    pub early_failure: EarlyFailureLog,
}

pub fn run(
    request: &UpdateRequest<'_>,
    fetch: &dyn Fetch,
    observe: &mut dyn FnMut(&Progress) -> Proceed,
) -> Result<UpdateOutcome, UpdateError>;

pub enum Progress {
    // 既存の 6 変種はそのまま。
    /// 全ファイルを作業場所へ置き終え、対象のフォルダを置き換える直前。
    CommitBegin { files: usize },
}

pub enum UpdateOutcome {
    // 既存の Unchanged・Updated はそのまま。
    /// 観測者が止めた。対象のフォルダは更新の前のまま。`stage` は止まった段。
    Stopped { stage: Stage },
}
```
- Preconditions: 今のまま（同じ `target` への走行を同時に 2 つ起こさない）。
- Postconditions: `Stopped` と失敗では、対象のフォルダは更新の前のままで、作業場所は片付いている（戻せなかった失敗だけは今のとおり残す）。
- Invariants: 同じファイルの取り直しでは、`DownloadBegin` の `file`・`index`・`total` が前の回と同じである。`Md5Compared` の `actual` は、その回に落としたバイト列の値である。

**Implementation Notes**
- Integration: 呼び手は `worker_ports.rs` の 1 か所とエンジンのテストである。テストの呼び出しは、観測者が `Proceed::Continue` を返す形と、`UpdateRequest` の新しい欄に合わせて書き換える（消さない）。
- Validation: `testkit.rs` の `FakeFetch` に `serve_seq(url, answers)` を足す。同じ URL が呼ばれるたびに次の答えを返し、最後の答えをくり返す。
- Risks: 公開面の変更は、完了 `areka-P0-update-engine` の持ち場に及ぶ。要件の Boundary Context は「取り直しと、待つ所で止まれるようにすることだけ」と書いており、記録の水準の欄はこれを 1 つ超えるので、討議 7 で要件の文に足した。

### 手続き（`crates/areka/src/update/`）

#### UpdatePorts

| Field | Detail |
|-------|--------|
| Intent | 手続きが外とやり取りする口。本番は背景スレッドの口、テストは偽の口 |
| Requirements | 2.1, 2.9, 3.4, 3.6, 3.7, 9.14, 9.20, 10.6 |

**Contracts**: Service [x]

##### Service Interface
```rust
pub(crate) type BootEvent = (&'static str, Vec<String>);

pub(crate) trait UpdatePorts {
    /// イベントを依頼したゴースト（読み直した後は新しいゴースト）へ GET で送り、応えを待つ。
    fn raise(&self, id: &'static str, references: Vec<String>) -> Raised;
    /// 依頼したゴーストが再生中の台詞を持たなくなるまで待つ。`after` は記録に残す直前のイベント名。
    fn wait_gap(&self, after: &'static str) -> GapEnd;
    fn resources(&self) -> Option<GhostResources>;
    /// エンジンを 1 周回す。門の出入りと、終了が始まった時の `Stop` は口が受け持つ。
    fn run_engine(
        &self,
        homeurl: &str,
        target: &Path,
        early_failure: EarlyFailureLog,
        observe: &mut dyn FnMut(&Progress) -> Proceed,
    ) -> EngineRun;
    /// 依頼したゴーストを読み直し、終わりを待つ。`boot_event` は読み直した後の最初の知らせ。
    fn reload_ghost(&self, boot_event: BootEvent) -> ReloadAnswer;
    /// 今使っているシェル・バルーンを読み直し、終わりを待つ。`dir` はエンジンが書いたフォルダ。
    fn reload_skin(&self, kind: TargetKind, dir: &Path) -> ReloadAnswer;
    fn standard_started(&self);
    fn prepare_target(&self, _target: &mut TargetSpec) {}
    /// 書ける置き場へ写す必要が在る対象か（自動更新が、確かめの走行を先に回すかを決める）。
    fn needs_copy(&self, _target: &TargetSpec) -> bool { false }
    fn shell_changed(&self, _dir: &Path) {}
    /// ゴーストに紐づくバルーンを、今のファイルから解く（当たらなければ None）。
    fn linked_balloon(&self, _ghost_dir: &Path) -> Option<TargetSpec> { None }
    /// 自動更新: 確かめる段から始める段へ移る。取りやめられていれば偽。手で行う更新は常に真。
    fn engage(&self) -> bool { true }
    /// 自動更新: 取りやめられたか。
    fn cancelled(&self) -> bool { false }
    /// 自動更新: 確かめた時刻を控える（最初の 1 回だけ効く）。
    fn note_checked(&self) {}
    /// 自動更新: 控えた時刻を記憶へ書く（控えが無ければ何もしない・1 回だけ効く）。
    fn write_checked(&self) {}
}

pub(crate) enum GapEnd { Reached, Unwatched, GhostGone, Closing }

pub(crate) enum ReloadAnswer {
    /// 読み直した。ゴーストの読み直しでは、口は以後のイベントを新しいゴーストへ送る。
    Done,
    /// 読み直さなかったが、依頼したゴーストは前の表示のまま動いている。
    Kept,
    /// 依頼したゴーストが居なくなった（既定へ戻した・席が降りた・別の切替に取られた）。
    Lost,
    /// 終了が始まった。
    Closing,
}
```
- `Raised`・`GhostResources`・`EngineRun` は今の定義を `procedure.rs` から移す。`request_reload(ghost_dir, tail)` は消す。
- Invariants: 口のメソッドはどれも `&self` である（観測者の閉包の中から同じ口を呼ぶ）。`reload_ghost` が `Done` を返した後の `raise`・`wait_gap` は、新しいゴーストへ向かう。

#### OrderProcedure（`procedure.rs`）

| Field | Detail |
|-------|--------|
| Intent | 要求 1 件を、対象の順に扱い、総括を 2 段で送る |
| Requirements | 3.10, 3.19, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 6.8, 7.3, 9.7, 9.12, 9.13, 9.14, 10.4, 10.5, 10.6 |

**Responsibilities & Constraints**
1. 理由が `Script` でなければ `OnUpdateProcessExec`（Reference0＝理由）を送る。台本が返れば標準の手続きへ進まない。自動更新では、このとき確かめた時刻を控えて書く。自動更新の依頼は、候補の列が起動の台詞の終わりを待ってから渡すので、手続きは最初に待たない。
2. `standard_started` → リソースの照会 1 回（今のまま）。
3. 対象の列を順に扱う。手で行う更新は、対象ごとに `prepare_target` → TargetRun。`prepare_target` は、前の対象で依頼をやめた後は呼ばない（今の順を保つ）。
4. 自動更新は、`prepare_target` を TargetRun に任せる。TargetRun は、差分が在ると分かった対象だけを写す（要件 9.22・下の「確かめの走行」）。
5. `order.linked` が真なら、列を回し終えた後に `linked_balloon` で 4 つ目の対象を解く。解いた物を `prepare_target` に通し、フォルダが今のバルーンの対象（`prepare_target` を通した後）と同じなら足さない。自動更新では写さずに比べる（写しの計画が答える写し先のフォルダどうしで比べる）。エイリアス由来なら飛ばす（イベント 0 件）。更新先が無ければ、ほかの対象と同じに飛ばす。
6. 総括: `summary_refs`（`ResultEx` の形）が空なら送らない。空でなければ `OnUpdateResultEx` を送り、応えが「返事なし」のときだけ `OnUpdateResult` を送る。総括の前の待ちは、最後の締めの後の待ち（TargetRun）が兼ねる。
7. 自動更新で、どの対象も始まりを送らず、取りやめられてもいなければ、控えた時刻を最後に書く。

**Contracts**: Service [x]

##### Service Interface
```rust
pub(crate) fn run_order(order: &UpdateOrder, ports: &dyn UpdatePorts) -> OrderEnd;

pub(crate) struct OrderEnd {
    pub ends: Vec<(TargetSpec, TargetEnd)>,
    /// 送った総括（`None`＝送らなかった）。
    pub summary: Option<SummarySent>,
    /// 途中でやめた理由（最後まで進めば `None`）。
    pub stop: Option<OrderStop>,
}
pub(crate) enum SummarySent { ExAnswered, ExThenResult }
pub(crate) enum OrderStop {
    ExecAnswered, NoResources, GhostGone, GhostLost, Closing, ProbeCancelled,
}
```
- Postconditions: `stop` が `Some` なら、総括は送っていない（要件 4.6）。`ends` の `Skipped`・`Silent`・`Abandoned` は総括に載らない。

#### TargetRun（`target_run.rs`）

| Field | Detail |
|-------|--------|
| Intent | 対象 1 つの始まりから締めまでを、待つ所と読み直しを挟んで送る |
| Requirements | 1.5, 1.9, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.12, 3.1, 3.4, 3.6, 3.7, 3.8, 3.9, 3.13, 3.14, 3.15, 3.16, 6.5, 6.7, 7.1, 9.8, 9.9, 9.10, 9.11, 10.7, 10.8 |

**Responsibilities & Constraints**
- **始まり**: 手で行う更新は、今のとおりエンジンの前に始まりを送る。自動更新は始まりを送らずにエンジンを回し、観測者が `DiffDecided`（1 件以上）を受けた時に `engage` → `write_checked` → 始まり → `OnUpdateReady` の順に送る。`engage` が偽なら `Stop` を返す。始まりを送れなかった（「閉じた」が返った）ときも `Stop` を返す。
- **確かめの走行（自動更新で、写す必要が在る対象だけ）**: `needs_copy` が真の対象は、まず元のフォルダでエンジンを回し、`DiffDecided` で必ず `Stop` を返す（エンジンはここまで何も書かない）。差分が 0 件・失敗・取りやめなら、写さずに `Silent` で終える。差分が 1 件以上なら `engage` → `write_checked` → `prepare_target`（写す）の順に進み、写した先でエンジンを最初から回す。始まりと `OnUpdateReady` は、この 2 回目の走行の `DiffDecided` で送る（2 件の間にネットワークの取得を挟まない・要件 9.8）。2 回目の走行で差分が 0 件に変わっていたら、何も送らず `Silent` で終える。定義ファイルの取得は 1 回増える。
- **観測者**: 進捗をイベントへ写して送り（`refs::progress_events`・今のまま）、`OnUpdateReady` の後と照合の結果の後で `wait_gap` を呼ぶ。自動更新は、`TargetCtx::stamps` が真の対象の `ManifestFetched` で `note_checked` を呼ぶ。真にするのは、ゴーストの対象と、ゴーストの対象が定義ファイルを取りに行かない要求（更新先が無い・エイリアス由来・対象に無い）の残りの対象である（要件 9.14）。始まりを送る前の進捗では、`cancelled` が真なら `Stop` を返す。
- **待ちの答え**: Flow 2 の表のとおりに進む。`Unwatched` を受けたら、要求の残りでは `wait_gap` を呼ばない（旗は要求 1 件の間だけ持つ）。`Closing` を受けたら、口が「終了を見た」を覚え、以後の観測者の答えは `Stop` になる。
- **締め**: 下の表で 1 件だけ決める。締めを送ったら `wait_gap` を呼ぶ（要件 2.7）。

| エンジンの結果 | 対象 | すること | `TargetEnd` |
|---|---|---|---|
| 差分 0 件 | 手で行う更新 | 締め（`none`）をその場で送る | `Unchanged` |
| 差分 0 件 | 自動更新（始まりを送っていない） | 何も送らない | `Silent` |
| 置き換えた | 今のゴースト | `reload_ghost`（締め＝`OnUpdateComplete` の `changed` を起動の知らせにする）。`Done`＝送り済み／`Kept`＝今のゴーストへ締めを送る／`Lost`＝要求をやめる（`OrderStop::GhostLost`）／`Closing`＝やめる | `Changed` |
| 置き換えた | 今使っているシェル・バルーン | `reload_skin`。`Done`・`Kept` のどちらでも締め（`changed`）を送る。`Lost`・`Closing` はやめる | `Changed` |
| 置き換えた | 使っていない物（名指しで今の物でない・紐づくバルーン） | 読み直さずに締め（`changed`）を送る | `Changed` |
| 失敗 | 始まりを送った後 | 締め（失敗）を、前に待ちを挟まずに送る（MD5 の失敗は、最後の照合の結果の後の待ちが済んでいる） | `Failed` |
| 失敗・取得の部品を作れない・エイリアス | 自動更新（始まりを送っていない） | 何も送らず `warn!` を 1 件 | `Silent` |
| `Stopped`・門が閉じた | — | 何も送らない | `Abandoned` |

- 途中で「閉じた」になった対象は、今のとおりイベントを落としてエンジンを最後まで回し、読み直さずに `Abandoned` で終える。
- エイリアス由来の対象は、手で行う更新では今のとおり始まり → `readonly` の失敗を送り、その後で待つ。
- 初回の起動の記録が無いゴーストを読み直すと、`reload_ghost` は `Done` を返すが、届くのは `OnFirstBoot` である（要件 5.4・3.13）。手続きの記録は「締めを起動の知らせとして頼んだ」と残し、「`OnUpdateComplete` を送った」とは残さない。

**Contracts**: Service [x]

##### Service Interface
```rust
pub(crate) struct TargetCtx<'a> {
    pub reason: UpdateReason,
    pub resources: &'a GhostResources,
    pub numbering: Numbering,
    /// 見張りを取られた後は真（待たない）。
    pub no_wait: &'a Cell<bool>,
    /// 自動更新: この対象の定義ファイルの取得で、確かめた時刻を控えるか。
    pub stamps: bool,
}
pub(crate) fn run_target(spec: &TargetSpec, ctx: &TargetCtx<'_>, ports: &dyn UpdatePorts) -> TargetOutcome;

pub(crate) struct TargetOutcome { pub end: TargetEnd, pub stop: Option<OrderStop> }
```

**Implementation Notes**
- Integration: 進捗からイベントへの写し（`refs::progress_events`）は変えない。`Progress::CommitBegin` は「送らない」腕に入れる。
- Validation: 偽の口は、送ったイベント・待ち・読み直しを 1 本の記録に並べる。順はこの記録で判定し、実時間を待たない。
- Risks: 交代モードで番でない席の台詞は、門が再生の開始を持つ。待ちが解けない恐れがある（確かめていないこと 3）。

#### WorkerPorts（`worker_ports.rs`・`worker.rs`）

| Field | Detail |
|-------|--------|
| Intent | 本物の口。kanade・窓口・エンジン・門・記憶に触れる |
| Requirements | 2.2, 2.9, 2.11, 3.10, 3.11, 9.14, 10.6, 10.9 |

**Responsibilities & Constraints**
- `wait_gap`: 門が閉じていれば `Closing`。印なしの `KanadeMsg::AwaitTalkGap` を送り、時間切れなしで答えを待つ。答えの写しは Flow 2 の表のとおりである。kanade の答えが終了（`GapLeft::Closing`）なら `Closing` を返し、「終了を見た」を口に覚える。待つ所ごとに記録 `update_wait` を 1 件残す（水準は Monitoring の表）。
- `run_engine`: 門に名前を置き（`WorkGate::begin`）、取得口を作り、エンジンを回す。観測者を包み、⑴ 門が閉じているか、口が「終了を見た」を覚えていれば `Stop` を返す ⑵ `CommitBegin` で `WorkGate::enter_write` を呼び、入れなければ `Stop` を返す。エンジンが戻ったら `leave_write`・`end` を呼ぶ。待ちと取得の間は書く段の外に居る。
- `reload_ghost`・`reload_skin`: 返信端つきの頼みを窓口へ送り、答えを待つ。`DeskReload::Done` に新しい送出端が付いていれば、口の送出端を入れ替える。返信端が落ちたら、門が閉じていれば `Closing`、そうでなければ `Lost`。
- `needs_copy`: 写しの計画（`plan_copy`）が「写す」かを答える（何も書かない）。
- `linked_balloon`: `areka_session::boot_linked_balloon::linked_balloon_for_ghost` と `target_spec::target` で `TargetSpec` を組む（ファイルを読むだけ）。
- `note_checked`・`write_checked`: 仕事に渡された時計で時刻を控え、仕事に渡された `Kvs` で Ghost の層へ書く。書くのは、ゴーストを読み直す前だけである（`engage` の直後か、始まりを 1 件も送らなかった要求の最後）。

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
pub(crate) struct OrderId(pub u64);

pub(crate) struct UpdateJob {
    pub id: OrderId,
    pub order: UpdateOrder,
    pub kanade: Sender<KanadeMsg>,
    pub roots: BasewareRoots,
    pub exe_dir: Option<PathBuf>,
    /// 自動更新だけ: 掛け金・記憶の口・時計。
    pub auto: Option<AutoJob>,
}
pub(crate) struct AutoJob { pub probe: Arc<ProbeLatch>, pub kvs: Kvs, pub clock: Clock }

pub(crate) enum DeskAsk {
    Started { order: OrderId },
    /// 自動更新が最初の始まりを送る（以後は取りやめられない）。
    Engaged { order: OrderId },
    ReloadGhost { order: OrderId, boot_event: BootEvent, reply: ReplySender<DeskReload> },
    ReloadSkin { order: OrderId, kind: TargetKind, dir: PathBuf, reply: ReplySender<DeskReload> },
    ShellChanged { dir: PathBuf },
    OrderDone { order: OrderId },
    WorkerPanicked { order: OrderId },
}
pub(crate) enum DeskReload {
    Done { kanade: Option<Sender<KanadeMsg>> },
    Kept,
    Lost,
}
```
- `DeskAsk` は今 `Clone`・`PartialEq`・`Eq` を持ち、窓口とテストが値で比べている。返信端を載せるとこの 3 つは持てないので、段 7 で外し、比べている所を `matches!` と欄の取り出しに書き換える。
- Invariants: 背景スレッドは `World` に触れない。窓口は、受けた返信端に必ず答えるか、落とす（落ちれば背景スレッドは `Lost` か `Closing` として進む）。窓口は背景スレッドの答えを待たない。

### 窓口（`crates/areka/src/update/`）

#### UpdateDesk（`desk.rs`・`mod.rs`）

| Field | Detail |
|-------|--------|
| Intent | 依頼の受付、段、頼みの捌き、忙しさの問い |
| Requirements | 2.10, 6.3, 9.15, 9.20, 9.21 |

**State Management**
- 段 `Stage { Idle, AwaitingExec, AutoProbing, Running }`（Flow 3）。欄 `order: Option<OrderId>`（今の依頼）・`clock: Clock`（本番は `SystemTime::now`・テストは差し替える）を足す。欄 `after_switch` は消す。掛け金は窓口の欄でなく、`areka-interface` の資源 `ProbeLatchSlot` に置く。段を `AutoProbing` にする時に入れ、段がそこを離れる時に空にする。
- 頼みは番号を見て捌く。今の依頼と違う番号の `Started`・`Engaged`・`OrderDone`・読み直しの頼みは読み捨てる（読み直しの頼みは返信端を落とす）。`WorkerPanicked` だけは番号によらず、送出端を捨てて `Idle` へ戻す。
- 印の書き: 窓口を書き換える唯一の道 `with_desk` が、戻る前に段から 2 つの語を計算し直して `BusyMarks` に書く（今の `mark_busy` に 1 語を足す）。
  - `BUSY_UPDATE`: 段が `Idle` でない。ただし、段が `AutoProbing` で掛け金が取りやめ済みなら立てない。MCP の読み直しが見る（`AutoProbing` の間も、今のとおり断る）。
  - `BUSY_UPDATE_RUNNING`: 段が `AwaitingExec` か `Running`。`AutoProbing` では立てない（確かめている間は断らない）。シェル・バルーンの切替の入口、メニューからのゴースト切替の入口、交代モードの進行役が、今の位置（今の断りの順）で見る。
- `on_auto_cancelled(&mut World)`: 知らせ `AutoUpdateCancelled` を受けた時に呼ぶ。段が `AutoProbing` で、掛け金が取りやめ済みのときだけ、段を `Idle` に戻し、`ProbeLatchSlot` を空にし、依頼の番号を進めて、次（預かった手の要求 → 候補の列）を始める。それ以外（同じ巡の中で受付が先に戻した場合など）は何もしない。取りやめそのものは、切替の入口が `yield_auto_update`（LayerPorts の節）で済ませている。
- 受付 `judge`: 段が `AutoProbing` なら同じく取りやめを試みる。成功したら段を `Idle` に戻し、番号を進めてから手の要求を受ける。失敗したら（始めた後）`executing` で断る。
- `can_update`（メニューの灰色）: 段が `Idle` か `AutoProbing` のときに選べる。確かめている間に選ばれたら、受付が自動更新を取りやめて受ける。ほかの条件（終了の途中でない・更新先が在る）は今のままである。

##### Service Interface
```rust
pub(crate) enum UpdateReason { Manual, Script, Auto }   // 綴りは manual／script／auto

pub(crate) struct TargetSpec {
    pub kind: TargetKind,
    pub dir: PathBuf,
    pub name: String,
    pub descript_homeurl: Option<String>,
    pub alias: bool,
    /// 依頼したゴーストが今使っている物か（真なら、置き換えた後に読み直す）。
    pub in_use: bool,
}

pub(crate) struct UpdateOrder {
    pub targets: Vec<TargetSpec>,
    pub reason: UpdateReason,
    pub ghost_dir: PathBuf,
    pub seat: GhostSeatId,
    /// 今のゴースト・シェル・バルーンの 3 つを全部対象にする要求か（真なら 4 つ目を足す）。
    pub linked: bool,
}
```

#### DeskReload（`desk_reload.rs`）

| Field | Detail |
|-------|--------|
| Intent | 背景スレッドの読み直しの頼みに答える |
| Requirements | 3.4, 3.5, 3.6, 3.7, 3.11, 3.14, 3.15, 3.16, 3.17, 3.18, 7.3 |

**Responsibilities & Constraints**
- 頼みを受けたら、返信端を欄 `pending_reload`（席・種別・フォルダ・返信端）に置いてから、`reload::request_update_reload` を呼ぶ。知らせを受けた時に控えが必ず在るよう、置くのが先である。
- 入口が断ったら（別の読み直し・切替の予約・文脈なし）、控えを取り出して `DeskReload::Kept` を返し、`warn!` を 1 件残す（要件 3.15・3.16）。終了の途中なら返信端を落とす。
- 終わりの知らせ `LayerNotice::UpdateReloadEnded { seat, end }` を `desk_notices.rs` の `take_notices` が受け、`on_reload_ended(world, seat, end)` を呼ぶ。知らせは送られた巡の中で届く。控えの席と合えば答える。`ReloadEnd::Done` で種別がゴーストなら、古い残りを消し（`purge_committed`・今の記録のまま）、席の新しい送出端（`seat_kanade` で引く）を付けて `Done` を返す。`Kept`・`Lost` はそのまま写す。
- 頼みを受けた時点で、席が降りている・席のゴーストが依頼のゴーストと違う場合は `Lost` を返す。
- 席が降りた（`seat_gone.rs`）・終了が始まった（`discard_for_exit`）ときは、控えを落とす。

**Contracts**: State [x]

#### TargetResolve（`target_spec.rs`・`resolve.rs`）

| Field | Detail |
|-------|--------|
| Intent | 生の要求を対象の列へ解く |
| Requirements | 3.2, 3.3, 3.8, 10.2, 10.3 |

- `canonical_kinds(&[TargetKind]) -> Vec<TargetKind>`: 今のゴースト・シェル・バルーンの語を、ゴースト → シェル → バルーンの順に安定に並べ替える。重なった語は今のとおり重ねて残す。`updateother` の列は並べ替えない。
- `wants_linked(&RawUpdateRequest) -> bool`: `Current` の語に 3 種が全部在れば真。更新先が無くて後で飛ぶ対象が在っても真である。
- `in_use` の決め方: `Current` の対象は真。`Other` の対象は、解いたフォルダが席の今のシェル・バルーンのフォルダと同じか、席のフォルダを書ける置き場へ写した先（`plan_copy` の答え）と同じなら真。UI スレッドで、写す前に 1 回判定する。
- `target(roots, kind, dir, first_name) -> Option<TargetSpec>` は、背景スレッドが 4 つ目の対象を組むのにも使う（ファイルを読むだけ）。`canonical_kinds`・`wants_linked`・`target` と、同じ物かの判定は `target_spec.rs` に置き、`World` を読む `resolve_targets` は `resolve.rs` に置く。

#### ReadonlyRefusal（`readonly_refusal.rs`）

| Field | Detail |
|-------|--------|
| Intent | 読み取りだけの起動で断るときの総括を 2 段で送る |
| Requirements | 4.8 |

- `OnUpdateResultEx` を返信端つきで送り、返信の受け手と `OnUpdateResult` の Reference を窓口の欄 `readonly_followups` に置く。窓口の取り出しの系が毎 tick 覗き、応えが「返事なし」のときだけ `OnUpdateResult` を送る（先例は `homeurl` の照会の `peek_homeurl`）。台本が返った・送れなかった・返信端が落ちたときは送らない。
- 段・預かり・背景スレッドには触れない（今のまま）。席が降りたら、その席の続きを捨てる。

#### ProbeLatch（`crates/areka-interface/src/probe_latch.rs`）

| Field | Detail |
|-------|--------|
| Intent | 自動更新を取りやめられるかを、UI と背景スレッドの間で 1 回だけ決める |
| Requirements | 9.20, 9.21 |

```rust
pub struct ProbeLatch(AtomicU8);   // Probing → Engaged か Cancelled（どちらも戻らない）
impl ProbeLatch {
    /// 背景スレッド: 始める。取りやめ済みなら偽。
    pub fn engage(&self) -> bool;
    /// UI: 取りやめる。取りやめられた（今か、すでに）なら真。始めた後なら偽。
    pub fn cancel(&self) -> bool;
    pub fn is_cancelled(&self) -> bool;
}
/// 確かめている自動更新の掛け金（無ければ `None`）。入れて空にするのは更新の窓口だけ。
#[derive(Resource, Default)]
pub struct ProbeLatchSlot(pub Option<Arc<ProbeLatch>>);
```
- Invariants: `Probing` からの遷移は、比較して入れ替える操作 1 回で決まる。`engage` と `cancel` の両方が真を返すことは無い。

#### AutoDue（`auto_due.rs`）と AutoQueue（`auto.rs`）

| Field | Detail |
|-------|--------|
| Intent | 自動更新を始めるかを判定し、重なったときは 1 体ずつ順に始める |
| Requirements | 7.11, 9.2, 9.4, 9.5, 9.6, 9.15, 9.16, 9.17, 9.18, 9.19 |

```rust
pub(crate) type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;
/// 前回の確かめから 24 時間 × 日数が経ったか。前回が無い・前回が今より先なら真。
pub(crate) fn is_due(now: SystemTime, last: Option<SystemTime>, interval_days: u64) -> bool;
pub(crate) fn parse_stamp(text: &str) -> Option<SystemTime>;   // UNIX 秒の 10 進
pub(crate) fn format_stamp(at: SystemTime) -> String;

/// 起動の台詞を終えた席（知らせ `FreshBootTalkEnded` を `desk_notices.rs` が受けて呼ぶ）。
pub(crate) fn on_boot_talk_ended(world: &mut World, seat: GhostSeatId);
/// 候補の列の先頭を、条件がそろえば始める（窓口の取り出しの系 `desk::drain` の直後に走る系）。
pub(crate) fn poll(world: &mut World);

/// 純粋: 集めた事実から、待つ・捨てる・始めるを決める（`auto_due.rs`）。
pub(crate) fn decide(facts: &AutoFacts) -> AutoStep;
pub(crate) enum AutoStep { Wait(&'static str), Drop(&'static str), AskGap, Start }
```
- 候補の列 `AutoQueue` は `World` の NonSend に 1 つ置き、`auto.rs` が持つ。候補（席とゴーストのフォルダ）は、設定が入で、読み取りだけの起動でないときだけ列に積む。同じ席は 1 つだけ持つ。
- `poll` は `World` から事実 `AutoFacts`（段・席の様子・設定・前回の日時・今の時刻）を集め、`decide` の答えに従う。判定の分かれ目は `decide` に集め、時計と記憶を差し替えたテストは `World` を使わずに書ける。
- 先頭を始める条件: 窓口の段が `Idle`／預かった手の要求が無い／席が在り、席のゴーストが候補と同じ／設定が今も入／席で台詞の終わりを待つ操作が進んでいない（`ghost_swap::seat_operation` が `None`）／交代モードが入なら表示中の席である（`ghost_swap::displayed_seat`）／席の `homeurl` の照会の返事が届いている。条件がそろうまで候補は列に残り、再確認の起床を頼む（先例は交代モードの進行役の `BLOCKED_RECHECK`）。
- そろった後の判定: 席の 3 つのどれにも更新先が無ければ捨てる（要件 9.19）。席の記憶から前回の日時を読み、`is_due` が偽なら捨てる。真なら、席の kanade へ台詞の切れ目を頼み、`Reached` を受けてから、メニューと同じ対象・理由 `Auto` の依頼を作って背景スレッドへ渡す（Flow 4）。切れ目を待つ候補は 1 つだけで、返信の受け手は候補の列が持つ。手の要求の受付（`judge`）は通さないので、読み取りだけの断りの総括と `executing` の `OnUpdateFailure` は送られない。
- 捨てる・待つ・始めるのどれでも記録を残す（Monitoring の表）。席が降りた・終了が始まったら、列から外す。

### session（`crates/areka-session/`）

#### ReloadUpdateEntry（`reload/update_entry.rs`・`reload.rs`）

| Field | Detail |
|-------|--------|
| Intent | 更新が頼む読み直しを、読み直しの窓口の道に乗せる |
| Requirements | 3.5, 3.6, 3.7, 3.12, 3.20, 5.1, 5.2, 5.3, 5.4, 5.5 |

**Responsibilities & Constraints**
- 判定は窓口の今の順（終了の途中 → 別の読み直し → ゴースト切替 → シェル／バルーン切替 → 文脈）を使う。出どころは新しい `ReloadOrigin::Update` で、更新中・インストール中の断りは掛からない（今の作りで MCP だけが断られる）。
- **ゴースト**: `start_switch` に起動の知らせを渡す。切替先は、台本の `\![reload,ghost]` と同じく席の今のゴーストから組む（引数で起こしたゴーストも通る）。予約は窓口自身のものなので、`carries_shell_state` が真になり、読み直しの前の面・着せ替え・非表示が出し直される。切替は、再生中の台詞が終わってから始まる（kanade の切替の保留と、シェル・バルーンの切替の切れ目の待ち。今のまま）。
- **起動の由来**: `switch_to` の決め方を「予約に起動の知らせが在れば `BootOrigin::Updated`、無ければ窓口の上書き（`Reloaded`）、それも無ければ `ChangedFrom`」の順に直す。起動の知らせを持つのは更新の読み直しだけで、入口の型が必ず持たせる。起動の知らせの無い更新の読み直しは作れないので、`OnGhostChanged` が紛れ込む枝は無くなる。初回の起動の記録が無いゴーストで `OnFirstBoot` が先に選ばれる kanade の決まりは、そのまま残る。
- **シェル・バルーン**: 印 `ReloadInFlight` を `Skins` の段で置き、今の列（`advance_skins`）を進める。バルーンは、更新が書いたフォルダを切替先のフォルダに使う（`ReloadStage::Skins` に欄 `balloon_from` を足す）。差し替えが済んだら、席の決めのフォルダだけを書いたフォルダへ替える（経路・名前・記憶は替えない）。
- **終わりの知らせ**: 出どころが `Update` の印が下りる所で、知らせ `LayerNotice::UpdateReloadEnded { seat, end }` を `tell` で送る。ゴーストの切替の終わり（`reload::on_switch_end`）は、切替先が定常に入れば `Done`、中止・受理されずは `Kept`、既定へ戻った・起動で終わった・致命・別の予約に取られた・終了は `Lost`。列の終わりは、全部済めば `Done`、途中でやめれば `Kept`。

**Contracts**: Service [x]

##### Service Interface
```rust
pub enum UpdateReload {
    Ghost { boot_event: (&'static str, Vec<String>) },
    Shell,
    Balloon { dir: PathBuf },
}
/// 更新の窓口だけが呼ぶ入口。`Accepted` なら、終わりは知らせ `UpdateReloadEnded` が 1 回告げる。
pub fn request_update_reload(world: &mut World, seat: GhostSeatId, what: UpdateReload) -> ReloadVerdict;

// areka-interface/reload_in_flight.rs（知らせが運ぶので、`ReloadOrigin` と同じファイルに置く）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReloadEnd { Done, Kept, Lost }
```
- Postconditions: `Accepted` を返した要求には、終わりの知らせがちょうど 1 回届く（終了の片付けで印を下ろした場合だけは届かない。窓口は自分の片付けで控えを落とす）。`Refused`・`Closing` には届かない。
- Invariants: 台本と MCP の読み直しの記録・判定・見え方は変わらない。送らないイベント（`OnGhostChanging`・`OnClose`・`OnShellChanging`・`OnShellChanged`・`OnBalloonChange`・`OnBoot`）は、読み直しの窓口の今の作りのまま 0 件である。

**Implementation Notes**
- Integration: `reload.rs` に入る変更は、`start_switch` の引数と戻り値、終わりの知らせを送る 4 か所（`on_switch_end` の 2 つの出口・`advance_skins` の終わり・`end_skins`）である。`ReloadOrigin::Update` と `ReloadStage::Skins` の欄は `areka-interface/src/reload_in_flight.rs` に足す。入口の本体は子モジュール `reload/update_entry.rs` に置き、親の私有の関数を使う。
- Risks: 組めなかったときの記録は、読み直しの窓口が今のとおり `error!` で残す。要件 3.15 の「始められなかったときは `warn!`」は、入口が断った場合（別の読み直しが進んでいる など）に当てた。

#### LayerPorts（`areka-interface` の知らせ・印・状態と、`ghost_switch.rs`）

| Field | Detail |
|-------|--------|
| Intent | `areka-session` と更新の窓口の間の、知らせ・印・状態 |
| Requirements | 2.10, 3.11, 9.4, 9.20, 9.21 |

```rust
// areka-interface/layer_notice.rs（SwitchEnded は消す）
pub enum LayerNotice {
    /// 更新が頼んだ読み直しが終わった。
    UpdateReloadEnded { seat: GhostSeatId, end: ReloadEnd },
    /// 起こした（読み直しでない）ゴーストが起動の台詞を終えた。
    FreshBootTalkEnded { seat: GhostSeatId },
    /// 確かめている途中の自動更新が取りやめになった。席は、取りやめを起こした席。
    AutoUpdateCancelled { seat: GhostSeatId },
}

// areka-session/ghost_switch.rs
/// 更新が答え待ちか実行中の間、`BusyMarks` に立てる語（自動更新が確かめている間は立てない）。
pub const BUSY_UPDATE_RUNNING: &str = "update-running";
/// 切替と番の交代の入口が、受理を決めた所で呼ぶ: 通してよいか。
/// 自動更新が確かめている間なら取りやめて真。始めた後なら偽（入口は `Updating` で断る）。
pub fn yield_auto_update(world: &mut World, seat: GhostSeatId) -> bool;
```

| 何を伝えるか | 形 | 書く所 | 読む所 | 時 |
|---|---|---|---|---|
| 読み直しの終わり | `UpdateReloadEnded` | `reload.rs`（印を下ろす 4 か所） | `desk_notices.rs` → `desk_reload.rs` | 送った巡の中 |
| 起動の台詞の終わり | `FreshBootTalkEnded` | `ghost_switch_notice.rs` の `BootTalkEnded` の腕 | `desk_notices.rs` → `auto.rs` | 送った巡の中 |
| 更新が切替を断るか | `BusyMarks` の語 `BUSY_UPDATE_RUNNING` | `update/desk.rs` の `with_desk` | 切替の入口 2 つ・`ghost_swap/director.rs` の `blocked` | 入口がその場で読む |
| 自動更新を取りやめられるか | `ProbeLatchSlot` の掛け金 | 窓口が置く。入口が `cancel`、背景スレッドが `engage` | `yield_auto_update` | その場で答えが出る |
| 取りやめた | `AutoUpdateCancelled` | `yield_auto_update` | `desk_notices.rs` → `desk.rs` | 送った巡の中。巡の外なら、入口を呼んだ手続きが戻る前 |

- `yield_auto_update` の中身: `ProbeLatchSlot` が空なら真。掛け金が在れば `cancel` を呼び、偽なら偽を返す。真なら、`BUSY_UPDATE` の語を下ろし、`info!(auto_update_cancelled)` を残し、`AutoUpdateCancelled` を送って、真を返す。すでに取りやめ済みの掛け金では、記録と知らせを重ねない。席は記録と知らせに載せるだけで、どの席でも取りやめる。`Running` の間は `ProbeLatchSlot` が空なので真になり、`BUSY_UPDATE_RUNNING` を見ない台本からの切替は今のとおり止まらない。
- 台本からのゴースト切替の入口は、答えによらず通す。背景スレッドが始めた知らせを窓口がまだ受けていないときに限り、答えは偽になる。
- 今の断りの順（更新中の断りは、文脈・候補の判定より前）を保つために、問いを 2 つに分ける。`Running` の間の断りは今の位置のままで、取りやめは受理が決まった求めにだけ掛かる。断りの記録に載せる理由の語は、今の `BUSY_UPDATE`（`update`）のままにする。
- 知らせは、巡の途中で送れば同じ巡の `frame_system` の後に届く。巡の外で知らせを送りうる手続きは、戻る前に `drain_layer_notices`（`areka-runtime`）を呼び、その中で受け手へ渡す。巡の外から切替の入口へ来るのはメニューの選択で、`menu/trigger.rs` の `finish` が今も呼んでいるので、足す所は無い。取りやめ済みの掛け金を窓口は忙しくないと数えるので、知らせが届く前でも断りは出ない。
- 読み直しの終わりは席つきで届くので、別の席の切替の終わりで更新の窓口が動くことは無くなる。

#### BootClass（`ghost_session.rs`・`ghost_session_runtime.rs`・`ghost_switch_notice.rs`）

| Field | Detail |
|-------|--------|
| Intent | 席のゴーストが「起こした物」か「読み直した物」かを覚える |
| Requirements | 9.5 |

- `enum BootClass { Fresh, Reread }` を `SeatedSession` の 1 欄に持つ。値は `BootOrigin` からの網羅の `match` 1 か所で決める: `Plain`・`ChangedFrom`・`Called`・`Halted` は `Fresh`、`Updated`・`Reloaded` は `Reread`。`BootOrigin` に変種が増えると、ここでビルドが止まる。
- 席の運行の通知 `BootTalkEnded` を捌く所で、区分が `Fresh` なら知らせ `FreshBootTalkEnded` を送る。起き終わりの控え（`seat_arrival`）の扱いは変えない。

#### LinkedBalloon（`boot_linked_balloon.rs`・`boot_resolve.rs`）

| Field | Detail |
|-------|--------|
| Intent | ゴーストが自分のバルーンとして示したバルーンを解く |
| Requirements | 6.4, 10.1, 10.10 |

```rust
/// descript.txt の `default.balloon.path` → `balloon` → 同梱の最初の 1 個の順で、最初に当たったバルーン。
pub fn linked_balloon_for_ghost(roots: &BasewareRoots, ghost_dir: &Path) -> Option<LinkedBalloon>;
pub struct LinkedBalloon { pub dir: PathBuf, pub folder: String }
```
- 起動の鎖 `resolve_balloon` の段 3・4 を、私有の関数 `declared_balloon(inputs) -> Option<(BalloonRoute, &BalloonEntry)>` へ切り出し、鎖と新しい関数の両方から呼ぶ。鎖の結果と記録は変えない（既存の鎖のテストで示す）。
- 候補の一覧は鎖と同じ `balloons_for`（エイリアス → ゴーストの中 → 置き場）を使う。利用者の記憶と、後ろの段（唯一・既定・無作為）は見ない。`recommended.*` は読まない。

### 設定（`crates/areka/src/settings/`）

#### AutoUpdateSettings（`auto_update.rs`）と SettingsModel（`model.rs`・`apply.rs`・`mod.rs`）

| Field | Detail |
|-------|--------|
| Intent | 2 項目を窓に出し、値を覚え、更新の窓口へ今の値を渡す |
| Requirements | 9.1, 9.2, 9.3 |

- 値の持ち主は先例 `settings/log_keep.rs` と同じ形にする: 起動のときに App の層から読む（`load_at_boot`）、窓に出す値を静的な値で持つ、書けたら静的な値も替える、書く仕事を作る（`write_job`）。更新の窓口は `current() -> AutoUpdateSetting { enabled: bool, interval_days: u64 }` を読む。
- ページ「更新」（`PageKind::Update`）を「このゴースト」と「詳しい設定」の間に足す。見出し「ゴーストの更新」に、「起動したときにゴーストを自動で更新する」（`Toggle`・既定は切）と「更新を確かめる間隔」（`Integer`・単位は日・1 以上・既定は 7）を置く。間隔の `enabled` は「読み取りだけでなく、かつ自動更新が入」とする。入切を書けた後の記述の送り直し（今の仕組み）で、間隔の入力可否が替わる。
- 間隔の検査は 1 以上・上限は整数の欄の上限（9,999,999,999）である。台本の ID からこのページを開く行は足さない（`doc/settings-map.md` の 6 節に行が無い）。
- 設定を切にした・間隔を変えたときの扱い: 待っている候補は、始める時に今の値で判定し直す。走っている自動更新は止めない。

### 文書（`doc/`・`dist/`）

#### Docs

| Field | Detail |
|-------|--------|
| Intent | 対応表・網羅台帳・利用者向けの説明・設定の地図を、新しい流れに合わせる |
| Requirements | 7.4, 7.5, 7.6, 7.7, 7.9, 7.10 |

- **`doc/compat-architecture.md` §8 で書き換える行（4 行）**: ⑴「更新の後に読み直す時機と、読み直した後の起動の知らせ…」 ⑵「MD5 の照合の始まりと結果の知らせ」 ⑶「`--option readonly` で断ったインストールと更新でゴーストへ送る物」 ⑷「更新の進捗の知らせの返事どうしの台詞の置き換え」。⑷ は今「再生の終わりを待ってから次を送ることはしない」と書いており、新しい流れと逆である。
- **同じ節に足す areka の決め**: 取り直しの上限、待ちの終わり方、対象の間と総括の前の待ち、待ちに上限が無いこと、見張りを取られた後は待たないこと、待ちの間に列へ積まれた外からの台本の扱い、読み直しの後の姿、早送りキーを持たないこと、自動更新を始める時機と確かめた日時の数え方、自動更新の総括に載せる対象、紐づくバルーンの決め方。
- **網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml`**: 流れが変わるイベント（`OnUpdateBegin`・`OnUpdateReady`・`OnUpdateComplete`・`OnUpdateFailure`・`OnUpdate.OnDownloadBegin`・`OnUpdate.OnMD5Compare*`・`OnUpdateOther*`・`OnUpdateResult`・`OnUpdateResultEx`・`OnUpdateProcessExec`）の備考を合わせる。`OnUpdateCheck*` の 4 行の備考「エンジンに途中で止める口が無い」は、段 1 で古くなるので直す。行の状態は動かさない。報告書は生成器で作り直す。
- **`dist/README.txt`**: 「■ 更新のしかた」と、読み取りだけの起動で更新を断ったときの説明を合わせる。自動更新の 2 つの設定と、紐づくバルーンも更新されることを足す。
- **`doc/settings-map.md`**: P21・P22 の扱いを「持つ」に直し、3 節の段・4 節の行・7.2 の行・7.6 の数を合わせる。
- **申し送り**: `update-check-options` の brief へ、止める口の使い方（`checkonly` は `DiffDecided`、`testonly` は `CommitBegin` で止める）と、同じ待ちと 2 段の総括に乗せること。`roadmap.md` の覚え書きへ、`recommended.balloon`・`recommended.balloon.path` を読む仕様が紐づくバルーンの決め方の先頭に段を足すこと。
- 完了した spec の文書は書き換えない。

## Data Models

### 記憶の鍵（3 つ足す）

| 鍵 | 層 | 値 | 既定 | 書き手 |
|---|---|---|---|---|
| `areka.update.auto` | App | `true`／`false` | `false` | 設定の窓 |
| `areka.update.intervaldays` | App | 1〜9999999999 の整数の字 | `7` | 設定の窓 |
| `areka.update.checkedat` | Ghost | UNIX 秒の 10 進の字 | 無し | 背景スレッド `update`（自動更新） |

- 足す所は、鍵の表（`areka-sylphya` の `keytable.rs`）・記憶の鍵（`persist/mod.rs` の `PersistKey`）・告知の語（`areka-session` の `alert.rs`）の 3 か所である（先例 `log-file-retention`）。
- 確かめた日時は Ghost の層に置く（research.md 12.5 の記 a）。置き場は `<ゴースト>\ghost\master\profile\areka\` で、ゴーストを消せば一緒に消える。
- 手で行う更新は、この鍵を書かない（議題 13）。

### 対象の終わり方（`refs::TargetEnd`）

`Changed(usize)`・`Unchanged`・`Failed { word, file }`・`Skipped`・`Abandoned` に、`Silent`（自動更新で、一連のイベントを送らなかった）を足す。総括に載るのは `Changed`・`Unchanged`・`Failed` だけである。

### 総括

`UpdateOrder` から総括の形を外す。`summary_refs(SummaryKind::ResultEx, …)` と `summary_refs(SummaryKind::Result, …)` を同じ材料から組む（今の関数のまま）。紐づくバルーンは種別 `balloon` で載るので、`OnUpdateResult` には `balloon` が 2 つ並ぶ。どちらが紐づくバルーンかは、`OnUpdateResultEx` の名前で見分ける。

## Error Handling

### Error Strategy

- **止める**と**失敗**を分ける。止める（終了・自動更新の取りやめ）は `UpdateOutcome::Stopped` で、イベントも `error!` も出さない。失敗は今のとおり `UpdateError` で、締めの `OnUpdateFailure` と `error!` を 1 件ずつ出す。
- **読み直せない**は更新の失敗にしない。ファイルの置き換えは済んでいるので、締めは `changed` で送り、記録を残す（要件 3.15・3.16）。ゴーストを起こせなかったときだけ、要求をやめる（要件 3.14）。
- **背景スレッドが答えを待つ相手が居なくなる**場合は、返信端の脱落で必ず解ける: kanade が止まる、窓口が控えを落とす（席が降りた・終了）、窓口自身が無くなる。待ちに時間の上限は無い（要件 2.6）。
- **自動更新の確かめる前の失敗**は、エンジンの記録を `warn!` に落とし（`EarlyFailureLog::Warn`）、手続きも `warn!` を 1 件だけ残す。始まりを送った後の失敗は、手で行う更新と同じである。

### Error Categories and Responses

| 起きること | 応え |
|---|---|
| MD5 が合わない（上限まで） | `OnUpdate.OnMD5CompareFailure` を 3 回 → `OnUpdateFailure`（`md5 miss`・ファイル名）。対象のフォルダは元のまま |
| 待ちの途中で終了（アプリ・Windows の終了、メニューの「終了」、席を閉じる） | エンジンを止め、何も送らない。書く段に入っていないので、終了は待たされない |
| 待ちの途中で、別のゴーストへ切り替わる | イベントを落とし、その対象をファイルの上で最後まで進め、残りをやめる |
| 見張りを取られる | `warn!` を 1 件残し、要求の残りでは待たない |
| ゴーストの読み直しを始められない | 今のゴーストへ `OnUpdateComplete`（`changed`）を送って続ける。`warn!` を 1 件 |
| ゴーストを起こせない（既定へ戻した） | 残りと総括をやめる。`warn!` を 1 件。既定のゴーストへは何も送らない |
| シェル・バルーンを組めない | 今の表示を保ち、`OnUpdateOtherComplete`（`changed`）を送る。`error!` は読み直しの窓口が 1 件残す |
| 自動更新の途中で切替・番の交代・手の更新が受け付けられる | 始まりを送る前なら取りやめる。送った後なら断る（台本からのゴースト切替は、送った後も今のとおり通す） |
| 背景スレッドが倒れる | 今のとおり窓口が `Idle` へ戻し、次の依頼で起こし直す。背景スレッドの受け箱に残った依頼は失われる |

### Monitoring

| 記録（`event`） | 水準 | いつ | 主な欄 |
|---|---|---|---|
| `update_wait` | info（台詞を待った所と、答えが `reached` でない所）／debug（台詞が無く、すぐ進んだ所） | 待つ所ごと | `after`（直前のイベント名）・`end`（`reached`／`unwatched`／`ghost_gone`／`closing`）・`scripted`（前の待ちの後に台本が返ったか） |
| `[areka_update] md5 retry` | warn | 取り直すたび | `homeurl`・`file`・`retry`（何回目）・`expected`・`actual` |
| `update_reload_requested`／`update_reload_end` | info（`Kept`・`Lost` は warn） | 対象ごとの読み直しの始まりと結果 | `seat`・`kind`・`dir`・`end`・`reason` |
| `update_summary` | info | 総括 | `sent`・`stage`（`ex_answered`／`ex_then_result`） |
| `auto_update_started`／`auto_update_skipped`／`auto_update_waiting`／`auto_update_cancelled`／`auto_update_silent`／`auto_update_checked` | info | 自動更新の始め・始めなかった理由・待ち・取りやめ・何も送らなかった・日時を書いた | `seat`・`ghost`・`reason`・`for`・`at` |

- 置き換わった・利用者が中断した・最後まで流れた、の区別は、kanade の今の記録（`talk_done_*`・`talk_gap_reached` ほか）に残る。更新の側の記録は、上の 4 つの終わり方までを残す（討議 5・要件 7.1）。台詞が無くすぐ進んだ待ちを `debug!` にするのは、ファイルの多い更新で `info!` が記録の履歴を押し出さないためである。
- 記録の無い分かれ目を作らない: 締めの表の行、Flow 2 の表の行、自動更新の条件のそれぞれに、記録が 1 つ対応する。

## Testing Strategy

どのテストもネットへ出ない（要件 8.9）。待ちは偽の口の答えで決め、実時間を待たない。既存のテストは消さずに書き換える（要件 8.7）。組み立てと実行は Windows でだけできるので、実装の時に走らせる（要件 8.11）。

### エンジン（`crates/areka-update/src/`）
- `retry_tests.rs`（新）: 1 回目が不一致・2 回目が一致で `Updated` になり、進捗に同じ `DownloadBegin`（同じ `index`・`total`）が 2 回並ぶ。3 回とも不一致で `Md5Mismatch` になり、残りのファイルの取得が 0 件で、対象のフォルダが元のままである。回数が次のファイルへ持ち越されない。取得の失敗は取り直さない（要件 8.5・1.1〜1.8）。
- `stop_tests.rs`（新）: 5 つの進捗のそれぞれで `Stop` を返すと `Stopped` が返り、対象のフォルダが元のままで、作業場所が残らない。`DiffDecided` で止めた走行は、対象のフォルダの中に何も作らない。`Committed` で `Stop` を返しても最後まで進む。`early_failure` が `Warn` のとき、定義ファイルの取得の失敗が `error!` を 0 件にする。
- `run_tests.rs`・`run_fail_tests.rs`・`lib_tests.rs`（書き換え）: 観測者の型と `UpdateRequest` の欄に合わせる。

### 手続き（偽の口・`crates/areka/src/update/`）
- `procedure_tests.rs`（書き換え）: 対象 1 つの 4 経路と、取り直しで合う場合の、イベントの名前・順・Reference。3 つをまとめた更新で成功・失敗・`none` が混ざる場合に、対象ごとの一連が混ざらない。`\![update,balloon+ghost]` がゴースト → バルーンの順になる（要件 8.1・3.1・3.2）。
- `procedure_wait_tests.rs`（新）: 台本を返したイベントの後は、待ちの答えが返るまで次のイベントと置き換えが 0 件である。待つ所が 3 種だけである。`Unwatched` の後は待たない。`GhostGone` はエンジンを最後まで回し、残りをやめる。`Closing` は `Stop` を返し、以後のイベントが 0 件である（要件 8.2）。`Closing` は、門が閉じた場合と、kanade が終了を答えた場合の両方で判定する。
- `procedure_reload_tests.rs`（書き換え）: ゴーストは読み直しの後に締めが届き、続きの宛先が新しいゴーストになる。シェル・バルーンは読み直しの後に締めを送る。使っていない物は読み直さない。`Kept`・`Lost` の進み方。写しの時機（やめた後は `prepare_target` が 0 回）（要件 8.4・8.6）。
- `procedure_summary_tests.rs`（新）: `OnUpdateResultEx` に台本が返れば `OnUpdateResult` は 0 件、返らなければ 1 件。入口 4 つの理由と要求の形で判定する（要件 8.3）。
- `procedure_auto_tests.rs`（新）: 写す必要が在る対象は、差分 0 件・確かめる前の失敗・取りやめで `prepare_target` が 0 回で、差分が在れば確かめの走行の後に 1 回呼ばれる。差分 0 件と確かめる前の失敗でイベントが 0 件。差分が在れば始まりが `OnUpdateReady` の直前に届き、理由が `auto` である。総括に載る対象。取りやめた場合に以後が 0 件で、日時を書かない（要件 8.12 の ⑶〜⑹・⑼）。
- `procedure_linked_tests.rs`（新）: 4 つ目として最後に更新される。今のバルーンと同じなら足さない。当たらない・更新先が無い・エイリアスなら飛ばす。3 つを全部対象にしない要求では足さない（要件 8.13）。
- `procedure_alias_tests.rs`（書き換え）: 締めの後の待ちを足す。

### 窓口と本物の口（`World`・偽の SHIORI・`crates/areka/src/update/`）
- `worker_path_tests.rs`・`desk_reload_tests.rs`（書き換え）: 切替の土台 `SwitchRig` の上で、読み直しの前後のゴーストのどちらへ届いたかを判定する。読み直しで `OnBoot`・`OnGhostChanged`・`OnGhostChanging`・`OnClose`・`OnShellChanging`・`OnShellChanged`・`OnBalloonChange` が 0 件で、読み直した後に面が出ている。ゴーストを起こせない場合に、既定のゴーストへ更新のイベントが 0 件である（要件 8.4・5.1〜5.5）。待ちの間に席へ終了の指示を送ると、対象のフォルダに書かず、以後のイベントが 0 件である（要件 2.11）。
- `worker_tests.rs`（型に合わせる）と `worker_gate_tests.rs`（新）: 門の書く段に入るのが `CommitBegin` の時だけである。待ちの間に門を閉じると、対象のフォルダに書かない。
- `desk_tests.rs`・`desk_seat_pair_tests.rs`（書き換え）: 段 `AutoProbing` と掛け金、依頼の番号、席が 2 つのときに別の席の切替の終わりで控えが動かない。
- `readonly_refusal_tests.rs`（書き換え）: 2 段の判定（台本が返る／返らない）。
- `auto_tests.rs`・`auto_due_tests.rs` と、`areka-interface` の `probe_latch_tests.rs`（新）: 設定が切なら 0 回。間隔の内は始めず、経っていれば 1 回始める（時計を差し替える）。ほかの更新が走っている間は待ち、終わったら 1 体ずつ始める。読み取りだけ・更新先なしでは始めない。掛け金は `engage` と `cancel` の片方だけが勝つ（要件 8.12 の ⑴・⑵・⑺・⑻・⑼）。起動の台詞が終わるまで依頼を渡さず、その間は窓口の段が `Idle` である。取りやめは、台本からのゴースト切替・別の席の切替・番の交代でも起き、ほかの理由で断られた切替では起きない。
- `desk_resolve_tests.rs`（`resolve.rs`・`target_spec.rs` と一緒に移す）: 正典の順・`in_use` の判定・`wants_linked`。

### session（`crates/areka-session/src/`）
- `reload_update_tests.rs`（新）: 入口の断り、ゴースト・シェル・バルーンの終わりの知らせが 1 回ずつ届く、バルーンが書いたフォルダから読み直され、席のフォルダが替わる。
- `ghost_switch_boot_event_tests.rs`（書き換え）: 起動の知らせつきの読み直しの由来が `Updated` になり、面を持ち越す。起動の知らせの無い読み直しは `Reloaded` のままである。
- `boot_linked_balloon_tests.rs`（新）と既存の `boot_resolve_balloon_tests.rs`（変えずに通す）: 決め方の 3 段と、起動の鎖の結果が変わらないこと。
- 既存の `kanade`・`mcp-reload`・`ghost-shell-balloon-switch` のテストは変えずに通す（要件 8.8）。`ghost_switch_notice_tests.rs`・`boot_switch_notices_tests.rs`・`areka-interface` の `layer_notice_tests.rs` は、知らせの入れ替えに合わせる。
- `ghost_switch_yield_tests.rs`（新）: `ProbeLatchSlot` に掛け金を直に置き、確かめている間は取りやめて真と知らせ 1 件、始めた後は偽と知らせ 0 件、空なら真と知らせ 0 件になる。同じ巡で 2 回呼んでも知らせは 1 件である（要件 9.20・9.21）。

### 設定（`crates/areka/src/settings/`）
- `auto_update_tests.rs`（新）・`apply_auto_update_tests.rs`（新）・`model_tests.rs`（足す）: 既定の値、書いた値が次の読みで出る、切の間は間隔が入力できない記述になる、0 を断る。

### 実機（要件 8.10・実装の後・Windows）
- emo2 の配布サイトに差分を置いて 1 周し、要件 8.10 の ⑴〜⑺ を見て、spec の `real-machine.md` に記録する。⑸ はローカルの http でよい。

## Risks

- **3 者の順の約束が増える**。背景スレッドが UI の読み直しを待つ形は初めてである。答えの来ない道を作らないよう、窓口が返信端を持つ所を `pending_reload` の 1 欄に絞り、席が降りた・終了・番号違いの 3 つで必ず落とす。
- **見張りは kanade に 1 つしか無い**。更新の待ちが、呼び出し（`OnGhostCalling`）や台本の `\![reload,shiori]` の見張りを奪う場合と、奪われる場合が残る（討議 6）。奪われた `\![reload,shiori]` は、今の作りでは `reload_failed`（理由 `kanade_gone`）の `error!` を残す。理由の語が実際と合わないことを、`doc/compat-architecture.md` §8 の制限に書く。
- **取りやめた自動更新の取得は打ち切れない**。起動の台詞の待ちは候補の列が持つので、背景スレッドを塞ぐのは取得だけである。取りやめた直後に受けた手の更新は、進行中の取得 1 件が戻るまで始まらない（最長で取得の時間切れ。名前の解決 10 秒・接続 15 秒・送信 30 秒・受信 60 秒）。
- **ゴーストの中の紐づくバルーン**を、ゴーストとバルーンの両方の定義ファイルが載せていると、まとめた更新のたびに交互に置き換わる（research.md 12.4 I）。実例は調べていない。手当ては足さない。
- **areka を 2 つ起こす**と、起動の直後に同じフォルダへの自動更新が重なりうる（research.md 12.4 J）。手で行う更新でも起こりうる今の制限で、この設計は手当てを足さない。
- **文書だけのウェーブ**なので、この設計の見込みは実装の最初の段で確かめる。外れた見込みは、タスクの Implementation Notes に書いて設計を直す。

## 持ち越し項目への答え

research.md の 10 節「討議での振り分け」・9 節・12.9 節が設計へ持ち越した件の答えである。根拠と採らなかった案は research.md の 13 節に在る。

| 件 | 答え |
|---|---|
| 10 節 4: エンジンを止める口の形 | 観測者が `Proceed` を返す（止め a）。止めたときは `UpdateOutcome::Stopped`（失敗の変種にしない）。置き換えの直前に `Progress::CommitBegin` を足す |
| 10 節 5: 待ち方 | 待ち b（`RaiseEvent` ＋印なしの `AwaitTalkGap`）。印つきの待ちは、印の台詞の中断を終了へ結ばない kanade の特例が付き、台本の `\-` の効き方が変わるので採らない。要件 7.1 の文は討議 5 で直した |
| 10 節 6: 見張りの追い出し | 待ち直さず、要求の残りでは待たない。自動更新は、席でほかの操作が進んでいる間は始めない |
| 10 節 9: 切替の終わりの口と席 | 更新の窓口は `SwitchEnded` を受けるのをやめ、席と結果を運ぶ知らせ `UpdateReloadEnded` を受ける |
| 10 節 10: 写した直後のバルーン | 更新が書いたフォルダを読み直しへ渡し、済んだら席の決めのフォルダを替える |
| 10 節 12: 偽の取得口 | `FakeFetch::serve_seq` を足す |
| 10 節: 全体の組み立てとファイルの分け方 | 案 C。「File Structure Plan」のとおり |
| 9 節: 印つきの待ちの特例 | 採らないので当たらない |
| 9 節: 追い出しと kanade の停止の見分け | 見分けない。どちらも「先へ進み、待たない」で、kanade が止まっていれば次の送信で分かる |
| 9 節: 再生の待ちの列 | kanade は、切れ目の見張りが在る間、列の先頭を始めない（`crates/areka-kanade/src/schedule/post_settle.rs` の `start_queued`）。更新が待っている間に列へ積まれた外からの台本（SSTP・SHIORI の post）は、切れ目が `Reached` になった後で始まり、更新の次のイベントの台詞に置き換わりうる。要件 2.4 は「再生中の台詞」を待つ約束なので反しないが、`doc/compat-architecture.md` §8 に制限として記す（設計の検証で、下書きの見込みが逆だったと分かった） |
| 9 節: 待ちの間の門 | 書く段に入るのを置き換えの直前だけにする（討議 1） |
| 9 節: 読み直しの後送りの状態の型 | 後送りの列をやめる。窓口が持つのは `pending_reload`（返信端 1 つ）だけ |
| 9 節: 止める口の共用 | `checkonly` は `DiffDecided` で、`testonly` は `CommitBegin` で `Stop` を返せば済む形にした。この spec は使わない |
| 9 節: 書き換えるテストの洗い出し | 「Testing Strategy」に挙げた |
| 12.9: 由来を届ける道と始める時機 | 由 a の変形（`SeatedSession` の区分 `BootClass`）と、`BootTalkEnded` の後に候補の列が切れ目を待つ形（討議 3）。`BootTalkEnded` が届かない起動では始めない |
| 12.9: 日時の置き場・書く道・値の形・時計 | Ghost の層の鍵（記 a）・背景スレッドが `Kvs` で書く・UNIX 秒・24 時間 × 日数・窓口の欄 `clock` で差し替える |
| 12.9: 待ちの列 | 自動更新だけの列（列 a）。手の要求が先。捨てる条件は AutoQueue に挙げた |
| 12.9: 始まりを持つ形 | 手続きで持つ（始 a）。止める口と同じ観測者の答えを使う |
| 12.9: 確かめる前の失敗の記録 | エンジンに記録の水準の欄を足す（討議 7） |
| 12.9: 更新先が無いゴースト | 始める前に、メニューと同じ見極めで捨てる。`homeurl` の照会の返事を待ってから見る |
| 12.9: 紐づくバルーンの解き方と場所 | 鎖の段 3・4 を切り出す（紐 b）。背景スレッドで解く |
| 12.9: エイリアスに当たったとき | 紐づくバルーンは飛ばす。自動更新は、どの対象も何も送らない |
| 12.9: 設定を変えたとき | 待っている候補は始める時に判定し直す。走っている自動更新は止めない |
| 12.9 の調べ物（交代モード・2 つの areka・ゴーストの中のバルーン） | 交代モードは表示中の席だけ始める形にした（確かめていないこと 3）。残りの 2 つは Risks に挙げ、手当てを足さない |

## 討議で確定した決め（2026-12-23）

設計の討議で、開発者が 9 件を推奨案のとおりに承認した。下書きの Open Questions 10 件と、設計の検証（`design-validation.md`）の重大な指摘 3 件は、すべてこの表に入っている。未決の件は無い。

| 討議 | 決めたこと | 出どころ | 書いた所 |
|---|---|---|---|
| 1 終了するときの扱い | kanade が「終了に入った」と答えたら、門が閉じた場合と同じにエンジンを止める。切替で居なくなった場合だけ、今のとおり最後まで進める。門の書く段は置き換えの直前だけにする（取得の間の終了は、最大 3 秒を待たずに終わる） | 検証の指摘 1・Open Questions 3 | Flow 2・WorkerPorts・Error Handling・要件 2.11・2.12 |
| 2 自動更新の取りやめのつなぎ方 | 切替を受けると決めた所で取りやめる。問いを 2 つ（断るかの印 `BUSY_UPDATE_RUNNING`・取りやめの関数 `yield_auto_update`）に分ける。台本からのゴースト切替と交代モードの番の交代でも取りやめる。どの席の切替でも取りやめる。断られた切替では取りやめない | 検証の指摘 2・Open Questions 7 | Flow 3・UpdateDesk・LayerPorts・要件 9.20 |
| 3 起動の台詞の終わりを誰が待つか | UI 側の候補の列が待ち、台詞が終わってから背景スレッドへ渡す。待つ間、窓口の段は `Idle` である | Open Questions 6 | Flow 4・AutoQueue・OrderProcedure |
| 4 自動更新の写しの時機 | 差分が在ると分かった対象だけを写す。写す必要が在る対象は、元のフォルダで確かめの走行を先に回す | 検証の論点 5 | TargetRun・EngineRetryStop・要件 9.22・6.8 |
| 5 待ちの記録 | 終わり方は 4 つ（進んだ・見張りを取られた・居なくなった・終了）と、台本が返ったかを残す。台詞を待った所は `info!`、すぐ進んだ所は `debug!` | Open Questions 1・検証の論点 9 | Monitoring・要件 7.1 |
| 6 見張りが 1 つである制限 | kanade を変えない。制限として `doc/compat-architecture.md` §8 に記し、見張りを複数持てるようにする件を `roadmap.md` の覚え書きへ申し送る。自動更新は、席でほかの操作が進んでいる間は始めない | Open Questions 2 | Risks・Docs・要件 7.9 |
| 7 エンジンの記録の水準の欄 | `UpdateRequest::early_failure` を足す。要件の Boundary Context の文に足した | Open Questions 4 | EngineRetryStop・要件の Boundary Context |
| 8 小さな決め | ⑴ 取りやめた自動更新は確かめた日時を書かない（日時は、取りやめられなくなった時か、取りやめずに終えた時に書く）。⑵ 起動の台詞の途中で切替が中止された起動では、自動更新を始めない。⑶ 鍵は `areka.update.auto`・`areka.update.intervaldays`・`areka.update.checkedat`。重なった語（`\![update,ghost+ghost]`）は今のとおり重ねて扱う | Open Questions 5・8・9 | WorkerPorts・BootClass・Data Models |
| 9 規模と着地の単位 | 1 本の spec・1 本の PR のまま、「組み立ての順」の 11 段で進める。見込みは 38〜49 タスク。自動更新（段 2・9）と紐づくバルーン（段 8）は、段の境目で切り離せる | Open Questions 10 | 組み立ての順 |

## 確かめていないこと

1. 組み立てとテストは走らせていない。型の名前・関数の置き場は、コードを読んだ上での案である。
2. 起動の知らせつきの読み直し（`BootOrigin::Updated`）で、面の持ち越しと起動の知らせの台本が、要件 5.3 の順（出し直した姿の上で台本を再生する）で働くかは、`ghost_switch_boot.rs` の `switch_to` を読んだだけである。
3. 交代モードの門が、更新のイベントの台詞の開始を持つ場合の運行は、`ghost_swap/director.rs` の `blocked`・`drop_held_by_operations` を読んだだけである。
4. `SeatedSession` を組む所が、起動の由来を必ず受け取れるかは、`boot_wired`・倒れ先の起動・`rebuild_runtime_in_place` の 3 か所を読んだだけである。
5. 記憶の口 `Kvs` を背景スレッド `update` から呼べるかは、設定の書く仕事（`write_queue`）の先例を読んだだけである。
6. 設定の窓の土台がページ 3 つを変更なしで描けるかは、実機で見ていない（research.md 12.10）。
8. 交代モードの進行役が、番の交代を決めた所で `yield_auto_update` を呼べる作りかは、`ghost_swap/director.rs` の `blocked` を読んだだけである。
9. 写しの計画（`plan_copy`）を背景スレッドから何も書かずに聞けるかは、`prepare_target` の今の呼び方を読んだだけである。
7. SSP の動きは測っていない。意味は ukadoc と SSP ヘルプの文から取った。
