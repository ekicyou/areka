# 設計: ghost-switch-balloon-fallback

## Overview

**目的**: ゴーストを起こすときにバルーンの候補が 1 つも無い場面へ「最後の段」を足し、切り替えが落ちず、起動も止まりにくくする。切り替えでは切り替えの直前まで使っていたバルーンのまま切替先を起こし、起動では既定のゴースト（`emo2`）に決まるバルーンで起こす。

**利用者**: areka を使う人（バルーンを同梱しないゴーストへ切り替える人・前回そのゴーストのまま終えた人）と、実機のログから決まった理由を追う開発者。

**変えること**: 今は候補が空だと鎖 `boot_resolve::resolve_balloon` が `NoBalloon` を返し、切り替えは段 `balloon` で落ち、起動は「バルーンが見つかりません」で止まる。本設計は、鎖とその入力を変えずに、`boot_config.rs` に「鎖で決まらなければ最後の段を見る」口を 1 つ足し、切り替え（`ghost_switch.rs` の `boot_into`）と起動（`boot_config.rs` の `resolve_boot_with`）の呼び出しをその口へ替える。最後の段で決まったバルーンは新しい経路（`BalloonRoute::Kept`・`BalloonRoute::DefaultGhost`）で表し、記憶の書き手 `LastUsed::record` はこの 2 つの経路では「前回のバルーン」を書かない。

### Goals
- 切り替え（切替先を起こすとき・既定のゴーストへ戻すとき）で候補が 0 なら、切り替えの直前まで使っていたバルーンで起こして成功させる（1.1・1.5）。
- 起動で候補が 0 なら、既定のゴーストを今の段の並びで解いたバルーンで起こす（2.1）。
- 最後の段で決まったときは「前回のバルーン」の記憶を書き換えず、警告 1 件・決まった記録の経路で分かるようにする（3.1・4.1・4.2）。
- 決まらなかったときは理由つきのエラーを 1 回の決めにつき 1 件残す（4.4）。
- 候補が 1 つ以上あるときの段の並びと、それを固定する今のテストに触らない（1.2・5.5）。

### Non-Goals
- 候補が 1 つ以上あるときの段の並びと中身（記憶・descript・同梱・唯一・既定・無作為）。
- 既定のバルーンの中身・配布物の作り方・シェルに紐づくバルーン・推奨バルーン・UUID でのバルーンの指定。
- 既定のゴーストへ戻す道そのもの（`switch_to_default`・`fatal`）と、起動を止める告知の文面と出し方（`alert.rs` の `alert_text`・`raise`）。
- 実行中に利用者がバルーンを選び直す道（メニュー・`\![change,balloon,…]`）。最後の段で起こしたゴーストのメニューのバルーン一覧の見え方も扱わない。

## Boundary Commitments

### This Spec Owns
- 候補が 0 のときの最後の段の判断と、その入力の集め方（今のバルーンのフォルダに `descript.txt` が在るか・既定のゴーストの引き当てと、そのゴーストの鎖の呼び出し）。
- 最後の段の経路の語彙（`BalloonRoute::Kept`・`BalloonRoute::DefaultGhost`）と、決まらなかった理由の語彙（`LastResortMiss`）。
- 最後の段で決まったときの記憶の扱い（`LastUsed::record` の「前回のバルーン」を書かない分岐）。
- 最後の段の記録: 警告 `last_resort_balloon_used`（1 件）・起動で決まらなかった理由を告知の場面 `AlertScene::BalloonMissing` の欄 `reason` に載せること（告知の `error!(event="alert")` の 1 件に出る）・切り替えの `ghost_switch_boot_failed stage="balloon"` の `detail` に載せる理由。
- 上の振る舞いを固定する決定論のテストと、実機の試験 `startup_install_real_run.rs` の回避の撤去。
- `doc/COMPAT_ARCHITECTURE.md` §8 の「起動時にバルーンを決める段の並び」の行への書き足し。

### Out of Boundary
- 鎖 `boot_resolve::resolve_balloon` の段と入力 `BalloonInputs`、口 `resolve_balloon_for_ghost` の署名と中身（変えない）。
- 告知の文面（`alert_text`）と `alert::raise` の出し方・記録の数（変えない）。`AlertScene::BalloonMissing` には理由の欄 `reason` だけを足す。
- `switch_to_default`・`fatal`・`take_down`・窓を開く段（`windows`）の失敗の道と記録（変えない）。フォルダは在るが読めないバルーンは今の段 `windows` の失敗のまま（1.8）。
- 実行中のバルーンの差し替え（`hooks::set_current_balloon` は経路 `Memory` のまま）。
- `areka-ghost` の目録（`find_ghost`・`balloons_for`・`scan_balloon_store`）の中身。

### Allowed Dependencies
- `crate::boot_resolve`（鎖・`BalloonDecision`・`GhostDecision`・`NoBalloon`・`DEFAULT_GHOST_FOLDER`・`LastUsed`）。
- `crate::boot_config::resolve_balloon_for_ghost`（最後の段の中で既定のゴーストの鎖として再び呼ぶ）。
- `areka_ghost::catalog_roots::{find_ghost, same_root}`・`areka_ghost::same_folder_name`。
- 依存の向き: `ghost_switch` → `boot_config` → `boot_resolve` → `areka_ghost`。逆向き（`boot_resolve` が `boot_config` を引く・`boot_config` が `ghost_switch` を引く新しい参照）は作らない。新しい外部 crate は使わない。
- 触ってよいファイル: `crates/areka-session/src/{ghost_switch,boot_config,boot_resolve}.rs` と兄弟のテストのファイル（新しい兄弟・テストの土台 `ghost_switch_test_support.rs` を含む）・`crates/areka-session/src/alert.rs`（`AlertScene::BalloonMissing` の欄 1 つと文面を組む腕の `..` だけ）と `alert_tests.rs`（場面を組む 2 か所）・`crates/areka/tests/startup_install_real_run.rs`・`doc/COMPAT_ARCHITECTURE.md` §8 の自分の行。

### Revalidation Triggers
- `BalloonRoute` の腕の名前・数が変わる（記録 `balloon_resolved`・`switch_balloon_resolved` の `route=` の綴りが変わる・読み手は `tools/package.ps1`〔`route=Companion` だけを読む〕と実機の試験）。
- `resolve_balloon_for_ghost` の署名や候補の集め方が変わる（後の `shell-companion-balloon`・`dev-folder-alias`）。最後の段はこの口の `Err(NoBalloon)` だけを入口にするので、口が `NoBalloon` を返す条件が変わったら最後の段のテストを見直す。
- 起動の文脈 `BootContext.current.balloon` を書き換える場所が増える・減る（最後の段の「今のバルーン」の意味が変わる）。
- `ghost_switch.rs` の `boot_into` の段の並び（後の `instant-to-interrupt-ticks` が同じファイルを触る）。

## Architecture

### Existing Architecture Analysis
- バルーンを決める鎖は二層: 純粋な鎖 `boot_resolve::resolve_balloon`（入力の事実だけから決める・乱数は注入）と、I/O で入力を集める口 `boot_config::resolve_balloon_for_ghost`（記憶・descript の 2 鍵・同梱・候補の一覧）。呼び手は起動（`resolve_boot_with`・341 行目）と切り替え（`boot_into`・850 行目）の 2 か所。
- 「今のバルーン」は起動の文脈 `BootContext.current.balloon`。書き換えるのは `boot_into` の成功（882〜888 行目）と `hooks::set_current_balloon` だけなので、切替先を起こすときも既定のゴーストへ戻すときも、切り替えを始める前のバルーンが残っている。
- 記憶を書く入口は `LastUsed::record` の 1 か所（起動の直後は `boot_seam::record_last_used_at_boot`、切り替えは定常に入ったときの `record_steady_memory` → `boot_seam::record_last_used`）。
- 上限 1,000 行: `ghost_switch.rs` は 968 行。足す処理は `boot_config.rs` に置き、`ghost_switch.rs` は呼び出しの差し替えとテストの接続宣言だけにする。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    BootInto[ghost_switch boot_into]
    BootWith[boot_config resolve_boot_with]
    LastResortFn[boot_config resolve_balloon_or_last_resort]
    ForGhost[boot_config resolve_balloon_for_ghost]
    Chain[boot_resolve resolve_balloon]
    Catalog[areka_ghost find_ghost]
    Record[boot_resolve LastUsed record]
    BootInto -->|Kept current balloon| LastResortFn
    BootWith -->|DefaultGhost booting ghost| LastResortFn
    LastResortFn --> ForGhost
    ForGhost --> Chain
    LastResortFn -->|only on NoBalloon| Catalog
    LastResortFn -->|default ghost chain| ForGhost
    BootInto -.-> Record
    BootWith -.-> Record
```

**Architecture Integration**:
- 採る形: 鎖の外側の包み（研究の案 A）。最後の段は「候補の一覧から選ぶ」鎖の段ではなく、「候補が 0 のときに一覧の外から 1 つを持ってくる」別の決めであり、その入力（今のバルーンのフォルダが在るか・既定のゴーストの鎖の答え）はどれも I/O で、しかも候補が 0 のときにだけ要る。したがって I/O を持つ層（`boot_config.rs`）に置き、`NoBalloon` のときだけ読む。
- 純粋な鎖へ段 8 を足す案（案 B）は採らない: 起動の側の材料（既定のゴーストの鎖の答え）を毎回先に作ると、候補があるときにも既定のゴーストの鎖の記録（`last_balloon_not_found` など）が出て 4.1 の「今のまま」に反し、遅らせるには閉包を渡すことになり鎖の純粋さが崩れる。決めたこと 1 の「候補の一覧には混ぜない」も、鎖の外に置けば構造で守られる。
- 判断を純粋な関数に切り出す案（案 C）は採らない: 判断は I/O の答えの 2 通りの場合分けだけで、純粋な関数は同じ場合分けを書き直すだけになる。最後の段は実ファイルの根で固定する（`boot_config_balloon_tests.rs` と同じ層の型）。
- 今の型を保つもの: `resolve_balloon_for_ghost` の署名（テスト 7 か所の呼び出しを動かさない）・`NoBalloon`・`BalloonInputs`。`AlertScene::BalloonMissing` は欄を 1 つ足すだけで、告知の文面は変えない。
- steering との整合: 失敗の道は必ず記録（`warn!`／`error!`）・告知の窓を増やさない・テストは兄弟の `*_tests.rs`・実機の根は `target\` の下。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 本体 | Rust（workspace 既定の edition）・crate `areka-session` | 最後の段の判断・経路・記憶の分岐 | 新しい依存は無い |
| 目録 | crate `areka-ghost`（`catalog_roots::find_ghost`・`same_root`・`same_folder_name`） | 既定のゴーストの引き当てと「自身か」の比べ | 既存の公開関数をそのまま使う |
| 記録 | `tracing`（既存） | 警告 1 件・エラー 1 件・決まった記録の経路 | 読み手のテストは `log_capture_kit::capture` |
| テスト | `temp_path_kit::TempPath::under_target`・`sample-ghost-kit`（`SampleRoot`）・`SwitchRig` | 実ファイルの根・本物の切り替えの経路 | 根はワークツリーの `target\` の下 |

## File Structure Plan

### Directory Structure
```
crates/areka-session/src/
├── boot_resolve.rs                         # BalloonRoute に Kept・DefaultGhost を足す／LastUsed::record の分岐
├── boot_resolve_last_used_tests.rs         # Kept・DefaultGhost で前回のバルーンを書かないこと
├── boot_config.rs                          # 最後の段の口と語彙／resolve_boot_with の呼び出しの差し替え
├── boot_config_last_resort_tests.rs        # 新規: 最後の段の口と起動の最後の段を実ファイルの根で踏む
├── ghost_switch.rs                         # boot_into の呼び出しの差し替え＋新しい兄弟テストの接続宣言
├── ghost_switch_test_support.rs            # バルーンの無い根を組む口（消さずに場面を作る）
├── alert.rs                                # AlertScene::BalloonMissing に理由の欄
├── alert_tests.rs                          # 場面を組む 2 か所に欄を足す
└── ghost_switch_last_resort_tests.rs       # 新規: 本物の切り替えの経路で最後の段を踏む
crates/areka/tests/
└── startup_install_real_run.rs             # 1 本目の根への写しを外し、確かめを最後の段へ置き換える
doc/
└── COMPAT_ARCHITECTURE.md                  # §8 の段の並びの行に最後の段を書き足す
```

### Modified Files
- `crates/areka-session/src/boot_resolve.rs` — `BalloonRoute` に 2 つの腕（`Kept`・`DefaultGhost`）と「前回のバルーンを書く経路か」の問い（`BalloonRoute::writes_memory`）を足す。`LastUsed::record` は `Argv` のときの今の分岐（`last_used_skipped_argv`）を保ったまま、`Kept`・`DefaultGhost` のときも `LastBalloon` を書かず info `last_used_skipped_last_resort` を 1 件残す。`last_used_recorded` の文面の「- は argv なので」を最後の段も含む言い方にする。モジュールの冒頭の「8 分岐」の説明に、2 つの腕は鎖でなく `boot_config` の最後の段が作ることを書く。鎖 `resolve_balloon` は変えない。
- `crates/areka-session/src/boot_config.rs` — 最後の段の口 `resolve_balloon_or_last_resort` と、入力 `LastResort`・失敗 `BalloonUnresolved`・理由 `LastResortMiss` を足す。`resolve_boot_with` の位置の引数のバルーンが無い腕を新しい口（`LastResort::DefaultGhost`）へ替え、決まらなければ `AlertScene::BalloonMissing { balloon_stores, reason }`（`reason` は `LastResortMiss::as_str` の綴り）を返す。別の `error!` は足さない（告知の `error!(event="alert")` が場面ごと理由を載せる 1 件になる）。新しい兄弟テストの接続宣言を足す。
- `crates/areka-session/src/ghost_switch.rs` — `boot_into` が文脈から `roots` と一緒に `current.balloon` の複製を取り、`resolve_balloon_for_ghost` の呼び出しを `resolve_balloon_or_last_resort(.., LastResort::Kept(&kept), pick_index)` へ替える。決まらなければ `failed("balloon", unresolved.to_string())`。置き場の列を組む今の数行は `BalloonUnresolved` の表示へ移る。新しい兄弟テストの接続宣言を足す。差分は呼び出しの周りと宣言だけで、行数は 968 行の前後に収まる。
- `crates/areka-session/src/boot_resolve_last_used_tests.rs` — 2 つの腕で `LastBalloon` を書かず `LastShell`・`LastGhost` は書くことを足す。
- `crates/areka/tests/startup_install_real_run.rs` — 1 本目の `SampleRoot::acquire(BALLOON)`・根への `copy_dir`・その注記を外し、確かめを「`balloon_resolved` に `route=DefaultGhost` と `emo2-kakukaku`」「`last_resort_balloon_used` に `route=DefaultGhost`・`emo2-kakukaku`・入れたゴーストのフォルダ名」へ置き換える。2 本目は写しを残し、写す理由（既定のゴーストが居ない空の根には最後の段が無い）を注記に書く。定数 `BALLOON` は 2 本目のために残す。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の「【上書き】起動時にバルーンを決める段の並びと、同梱の最初の 1 個」の行の振る舞い・根拠・判定のテスト・要件の欄に、本仕様の最後の段を書き足す（他の行に触らない）。

- `crates/areka-session/src/alert.rs` — `AlertScene::BalloonMissing` に `reason: &'static str`（最後の段でも決まらなかった理由の綴り）を足す。`alert_text` の腕は `BalloonMissing { balloon_stores, .. }` にして文面を変えない。`raise` は変えない（記録の `scene = ?scene` に理由が載る）。
- `crates/areka-session/src/alert_tests.rs` — 場面を組む 2 か所（163・213 行目）に `reason` を足す。文面の期待は変えない。
- `crates/areka-session/src/ghost_switch_test_support.rs` — バルーンの無い根を組む口を足す: ワークツリーの `target\` の下に新しい根を作り、根の `balloon\` を置かず、既定のゴースト `emo2` を中のバルーン抜きで写す（A・B と同じ `copy_ghost` の除外）。バルーンの複製の口（`add_balloon_copy`・`add_ghost_balloon_copy`）の写しの元は、根の `balloon\` でなく検体の同梱バルーン（`RigSample::bundled_balloon`）にする。土台の注記どおり、写した直後の木を移す・消す操作は使わない。今の口（`SwitchRig::new`・`with`）の組み方と、それを使う今のテストの場面は変えない。

## System Flows

```mermaid
flowchart TD
    Start[候補の鎖を回す] --> Found{決まった}
    Found -->|はい| Done[今の経路で返す 記録は増えない]
    Found -->|NoBalloon| Kind{最後の段の入力}
    Kind -->|Kept 切り替え| HasDescript{今のバルーンに descript.txt}
    HasDescript -->|在る| UseKept[経路 Kept で返す 警告1件]
    HasDescript -->|無い| MissKept[KeptMissing]
    Kind -->|DefaultGhost 起動| FindDefault{既定のゴーストが目録に在る}
    FindDefault -->|無い| MissNoDefault[NoDefaultGhost]
    FindDefault -->|在る| IsSelf{起動するゴースト自身}
    IsSelf -->|はい| MissSelf[BootingIsDefault]
    IsSelf -->|いいえ| DefaultChain{既定のゴーストの鎖}
    DefaultChain -->|決まった| UseDefault[経路 DefaultGhost で返す 警告1件]
    DefaultChain -->|NoBalloon| MissDefault[DefaultGhostUnresolved]
```

- 最後の段は鎖が `NoBalloon` を返したときにだけ入る。候補が 1 つ以上なら今のまま（1.2・2.3）。
- 切り替えの失敗（`KeptMissing`）は今の `failed("balloon", …)` の 1 件になり、`boot_into` が `false` を返す。切替先なら `switch_to_default` へ、既定のゴーストなら `fatal` へ（1.6・今の道のまま）。
- 起動の失敗（3 つの理由）は理由を載せた告知の場面 `AlertScene::BalloonMissing` で起動を止める。告知の `error!` の 1 件に理由が載る（2.2・4.4）。
- 起動の行でバルーンを渡したときは最後の段の口を通らない（2.4）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 切り替えで候補 0 → 直前のバルーン | LastResortResolver・SwitchCallSite | `resolve_balloon_or_last_resort`・`LastResort::Kept` | Kept の枝 |
| 1.2 | 候補 1 つ以上は今の並び・今のバルーンを混ぜない | LastResortResolver | `NoBalloon` のときだけ最後の段 | 決まったの枝 |
| 1.3 | 起動の行で渡したバルーンも今のバルーン | SwitchCallSite | `current.balloon`（経路 `Argv`・`folder = None` をそのまま写す） | Kept の枝 |
| 1.4 | 前のゴーストの中のバルーンは最後の段だけ | LastResortResolver | 鎖の外で `current.balloon.dir` を使う | Kept の枝 |
| 1.5 | 既定のゴーストへ戻すときも直前のバルーン | SwitchCallSite | `boot_into` を両方が通る・`current` は成功時だけ更新 | Kept の枝 |
| 1.6 | `descript.txt` が無ければ段 `balloon` の失敗 | LastResortResolver・SwitchCallSite | `LastResortMiss::KeptMissing`・`failed("balloon", …)` | MissKept |
| 1.7 | 窓・イベント・台本は同じ手順 | SwitchCallSite | `boot_into` の後半は変えない | — |
| 1.8 | 読めないバルーンは段 `windows` のまま | SwitchCallSite | 確かめは `descript.txt` の有無だけ | — |
| 2.1 | 起動で候補 0 → 既定のゴーストのバルーン | LastResortResolver・BootCallSite | `LastResort::DefaultGhost` | DefaultGhost の枝 |
| 2.2 | 既定が無い・自身・決まらない → 今の告知 | LastResortResolver・BootCallSite | `NoDefaultGhost`・`BootingIsDefault`・`DefaultGhostUnresolved` → `AlertScene::BalloonMissing` | 3 つの Miss |
| 2.3 | 候補 1 つ以上は今の並び | LastResortResolver | 同 1.2 | 決まったの枝 |
| 2.4 | 起動の行のバルーンは最後の段を見ない | BootCallSite | 引数の腕は今の `resolve_balloon` のまま | — |
| 2.5 | 起動の手順は同じ | BootCallSite | 返す `BootResolved` の形は変えない | — |
| 3.1 | 前回のバルーンを書き換えない | RouteVocabulary | `BalloonRoute::writes_memory`・`LastUsed::record` | — |
| 3.2 | 最後のゴースト・シェル・印は同じに書く | RouteVocabulary | `LastUsed::record`（`LastShell`・`LastGhost` は変えない）・`record_steady_memory` | — |
| 3.3 | 次は今の並びで決め直す | RouteVocabulary | 記憶を書かないので次の鎖は記憶に引かれない | — |
| 4.1 | 警告 1 件（ゴースト・場所・代わり・置き場） | LastResortResolver | `warn!(last_resort_balloon_used)` | UseKept・UseDefault |
| 4.2 | 決まった記録に経路 | RouteVocabulary | `route=Kept`／`route=DefaultGhost` | — |
| 4.3 | 起動の「バルーンを決めました」は 1 件 | BootCallSite | `balloon_resolved` の 1 か所は変えない | — |
| 4.4 | 決まらなければエラー 1 件・理由つき | LastResortResolver・SwitchCallSite・BootCallSite | `BalloonUnresolved`（表示）・`ghost_switch_boot_failed stage="balloon"`・`AlertScene::BalloonMissing` の `reason`（告知の `error!`） | 4 つの Miss |
| 4.5 | 新しい窓を出さない | BootCallSite・SwitchCallSite | 告知は今の `AlertScene::BalloonMissing` だけ | — |
| 5.1 | 赤から始める切り替えのテスト | SwitchLastResortTests | `ghost_switch_last_resort_tests.rs` | — |
| 5.2 | 1.3・1.4・1.5・1.6 をそれぞれ固定 | SwitchLastResortTests・LastResortTests | 同上・`boot_config_last_resort_tests.rs` | — |
| 5.3 | 2.1・2.2 を固定 | LastResortTests | `boot_config_last_resort_tests.rs` | — |
| 5.4 | 3.1 と 4.1・4.3・4.4 の件数を固定 | LastUsedTests・LastResortTests・SwitchLastResortTests | 各テスト | — |
| 5.5 | 今のテストを書き換えず緑 | 全体 | 鎖・口の署名を変えない | — |
| 5.6 | 無作為は注入 | LastResortResolver | `pick: fn(usize) -> usize` を既定のゴーストの鎖へ渡す | — |
| 5.7 | 兄弟のファイル・根は `target\` の下 | 全テスト | `TempPath::under_target`・`SampleRoot` | — |
| 5.8 | 非空虚性の注記 | 全テスト | 各テストの `# 非空虚性` | — |
| 6.1 | 1 本目は写さず emo2 のバルーンで決まる | RealRunTest | `balloon_resolved`・`last_resort_balloon_used` の行 | — |
| 6.2 | 1 本目の写しと注記を外す | RealRunTest | — | — |
| 6.3 | 2 本目は写しを残し理由を書く | RealRunTest | — | — |
| 6.4 | 根と写しは `target\` の下 | RealRunTest | 今の `RealRun`・`TempPath::under_target` | — |
| 7.1 | §8 の行に最後の段を書き足す | CompatDocRow | — | — |
| 7.2 | ukadoc の沈黙とシェルの切り替えの当てはめを根拠に | CompatDocRow | — | — |
| 7.3 | 自分の行だけ | CompatDocRow | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| RouteVocabulary（`boot_resolve.rs`） | 判断の語彙 | 最後の段の経路と、記憶を書くかの問い | 3.1, 3.2, 3.3, 4.2 | `LastUsed::record`（P0） | State |
| LastResortResolver（`boot_config.rs`） | I/O の口 | 鎖で決まらなければ最後の段を見る | 1.1, 1.2, 1.4, 1.6, 2.1, 2.2, 2.3, 4.1, 4.4, 5.6 | `resolve_balloon_for_ghost`（P0）・`find_ghost`（P0） | Service |
| BootCallSite（`boot_config.rs` の `resolve_boot_with`） | 起動の解決 | 起動の最後の段を呼び、失敗を 1 件残して今の告知へ | 2.1, 2.2, 2.4, 2.5, 4.3, 4.4, 4.5 | LastResortResolver（P0） | Service |
| SwitchCallSite（`ghost_switch.rs` の `boot_into`） | 切り替え | 今のバルーンを渡して最後の段を呼ぶ | 1.1, 1.3, 1.5, 1.6, 1.7, 1.8, 4.4, 4.5 | LastResortResolver（P0）・`BootContext`（P0） | Service |
| LastResortTests・SwitchLastResortTests・LastUsedTests | テスト | 決定論で固定 | 5.1〜5.8 | `SwitchRig`・`TempPath`・`capture` | — |
| RealRunTest（`startup_install_real_run.rs`） | 実機の試験 | 回避を外す | 6.1〜6.4 | `RealRun`・`SampleRoot` | — |
| CompatDocRow（`doc/COMPAT_ARCHITECTURE.md` §8） | 文書 | 段の並びの行に最後の段 | 7.1, 7.2, 7.3 | — | — |

### 判断の語彙

#### RouteVocabulary

| Field | Detail |
|-------|--------|
| Intent | 最後の段で決まったことを経路で表し、その経路では前回のバルーンを書かない |
| Requirements | 3.1, 3.2, 3.3, 4.2 |

**Responsibilities & Constraints**
- `BalloonRoute` に 2 つの腕を足す。どちらも鎖 `resolve_balloon` は返さず、`boot_config` の最後の段だけが作る。
- 「前回のバルーンを書く経路か」は `BalloonRoute` の 1 か所で答え、`LastUsed::record` はそれだけを見る。
- `LastShell`・`LastGhost`・起動中の印の書き方は変えない（3.2）。

**Contracts**: State [x]

```rust
pub enum BalloonRoute {
    Argv,
    Memory,
    Descript,
    Companion,
    Only,
    Default,
    Random,
    /// 切替先の候補が 0 なので、切り替えの直前まで使っていたバルーンのまま起こした。
    Kept,
    /// 起動するゴーストの候補が 0 なので、既定のゴーストに決まるバルーンで起こした。
    DefaultGhost,
}

impl BalloonRoute {
    /// 前回のバルーンの記憶へ書く経路か（`Argv`・`Kept`・`DefaultGhost` は書かない）。
    pub fn writes_memory(self) -> bool;
}
```
- `LastUsed::record` の振る舞い:
  - `Argv`: 今のとおり `LastBalloon` を書かず info `last_used_skipped_argv` を 1 件（今のテストの件数を変えない）。
  - `Kept`・`DefaultGhost`: `LastBalloon` を書かず info `last_used_skipped_last_resort`（`route`・`dir`）を 1 件。`folder` の有無は見ない（`Kept` は今のバルーンが起動の行で渡したものなら `folder = None` のまま来るため、`last_used_folder_missing` の警告を出さない）。
  - ほかの経路: 今のまま。
  - `LastShell` はどの経路でも書き、`LastGhost` はゴーストの経路だけで決まる（今のまま）。
- 不変条件: `writes_memory` が偽の経路で `LastBalloon` の投函は 0 件。

**Implementation Notes**
- `crates/areka/src/session_tests/boot_resolve_mark_text_tests.rs` 83 行目は `last_used_recorded` の文面に「書きました」「書き換えました」が無いことを確かめている。書き直す文面と新しい `last_used_skipped_last_resort` の文面もこの 2 語を使わない。
- `BalloonRoute` を網羅する `match` は本番に無い（`==` と Debug 表示だけ）ので、腕を足して壊れる場所は無い。`hooks.rs`・`areka-runtime/src/frame/switch.rs` の「`BalloonRoute` に腕を足さない」の注記は実行中の差し替えを `Memory` で表す話で、本仕様の後も正しいまま（触らない）。

### I/O の口

#### LastResortResolver

| Field | Detail |
|-------|--------|
| Intent | 鎖で決まらなかったときだけ最後の段を見て、決まれば警告 1 件・決まらなければ理由を返す |
| Requirements | 1.1, 1.2, 1.4, 1.6, 2.1, 2.2, 2.3, 4.1, 4.4, 5.6 |

**Responsibilities & Constraints**
- まず `resolve_balloon_for_ghost(roots, ghost_dir, pick)` を呼ぶ。`Ok` ならそのまま返し、記録を足さない（1.2・2.3）。
- `Err(NoBalloon { balloon_stores })` のときだけ最後の段を見る。今のバルーンや既定のゴーストのバルーンを候補の一覧へ足すことはしない（決めたこと 1・1.4）。
- `Kept(current)`: `current.dir` に `descript.txt` がファイルとして在れば、`BalloonDecision { route: Kept, dir: current.dir, folder: current.folder }` を返す。無ければ `KeptMissing { dir }`。読めるかどうか（面が組めるか）はここで確かめない（1.8・決めたこと 4）。
- `DefaultGhost { booting }`: `find_ghost(roots, DEFAULT_GHOST_FOLDER)` が無ければ `NoDefaultGhost`。起動するゴーストが既定のゴースト自身なら `BootingIsDefault`。そうでなければ `resolve_balloon_for_ghost(roots, <既定のゴーストの場所>, pick)` を回し、`Ok(d)` なら `BalloonDecision { route: DefaultGhost, dir: d.dir, folder: d.folder }`、`Err` なら `DefaultGhostUnresolved`。既定のゴーストの鎖が出す記録（`last_balloon_not_found`・`ghost_balloon_hides_root` など）は今のまま出し、最後の段の 1 件に数えない（4.1）。
- 「自身か」の比べ（決めたこと 3）: `booting.folder` が在れば `same_folder_name(folder, DEFAULT_GHOST_FOLDER)`、無い（起動の行の位置の引数でゴーストを渡した）ときは `same_root(&booting.dir, &<既定のゴーストの場所>)`。
- 最後の段で決まったときは、返す前に警告を 1 件だけ残す（4.1）。決まらなかったときは記録を残さず呼び手へ返す（呼び手がエラーの 1 件を持つ・4.4）。
- 既定のゴーストのフォルダは読むだけで写さない（起こすのは起動するゴーストで、既定のゴーストではない）。

**Dependencies**
- Inbound: SwitchCallSite・BootCallSite — 最後の段つきの解決（P0）
- Outbound: `resolve_balloon_for_ghost` — 鎖（起こすゴースト・既定のゴーストの 2 回まで）（P0）
- External: `areka_ghost::catalog_roots::find_ghost`・`same_root`・`areka_ghost::same_folder_name` — 既定のゴーストの引き当てと比べ（P0）

**Contracts**: Service [x]

```rust
/// 鎖で決まらなかったときの最後の段の入力。
pub(crate) enum LastResort<'a> {
    /// 切り替え: 切り替えの直前まで使っていたバルーン（`BootContext.current.balloon`）。
    Kept(&'a BalloonDecision),
    /// 起動: 起動するゴースト（既定のゴースト自身かを見るため）。
    DefaultGhost { booting: &'a GhostDecision },
}

/// 最後の段でも決まらなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LastResortMiss {
    /// 今のバルーンのフォルダに descript.txt が無い。
    KeptMissing { dir: PathBuf },
    /// 置き場に既定のゴーストが無い。
    NoDefaultGhost,
    /// 起動するゴーストが既定のゴースト自身。
    BootingIsDefault,
    /// 既定のゴーストのバルーンも決まらない。
    DefaultGhostUnresolved,
}

impl LastResortMiss {
    /// 記録に載せる綴り（`kept_balloon_missing`・`no_default_ghost`・`booting_default_ghost`・`default_ghost_unresolved`）。
    pub(crate) fn as_str(&self) -> &'static str;
}

/// 最後の段でも決まらなかった（起こすゴーストの置き場の列と理由）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BalloonUnresolved {
    pub balloon_stores: Vec<PathBuf>,
    pub miss: LastResortMiss,
}

/// 表示は理由の綴り・KeptMissing ならそのフォルダ・置き場の列（`; ` でつなぐ）を含む 1 行。
impl std::fmt::Display for BalloonUnresolved { /* … */ }

/// 1 ゴースト分のバルーンを解き、候補が 0 なら最後の段を見る。
pub(crate) fn resolve_balloon_or_last_resort(
    roots: &areka_ghost::BasewareRoots,
    ghost_dir: &Path,
    last: LastResort<'_>,
    pick: fn(usize) -> usize,
) -> Result<BalloonDecision, BalloonUnresolved>;
```
- Preconditions: `roots` は起こすゴーストを解いたのと同じ並び。`pick` は本番では `pick_index`、テストでは注入。
- Postconditions: `Ok` の経路は鎖の 7 経路か `Kept`／`DefaultGhost`。`Kept`／`DefaultGhost` のときだけ警告 `last_resort_balloon_used` がちょうど 1 件出ている。`Err` のとき、この口は `warn!`／`error!` を出していない。起こすゴーストと既定のゴーストの鎖が `NoBalloon` の前に今出している警告（`last_balloon_not_found`・`descript_balloon_not_found`・`companion_balloon_not_found` など）は今のまま出し、最後の段の 1 件に数えない（4.1）。
- Invariants: 今のバルーンも既定のゴーストのバルーンも、鎖の候補の一覧 `listed` には入らない。

**記録の契約**

| event | level | 出す所 | 欄 | 件数 |
|-------|-------|--------|----|------|
| `last_resort_balloon_used` | warn | LastResortResolver | `ghost`（起こすゴーストの場所）・`route`（`Kept`／`DefaultGhost`）・`dir`（使うバルーンの場所）・`balloon_store`（起こすゴーストの置き場の列・`; ` でつなぐ） | 最後の段で決まった 1 回の決めにつき 1 |
| `alert`（今の行） | error | `alert::raise`（BootCallSite が渡す場面） | 今の欄。`scene = BalloonMissing { balloon_stores, reason }` | 起動で決まらなかった 1 回につき 1（新しい `error!` は足さない） |
| `ghost_switch_boot_failed`（今の行） | error | SwitchCallSite | 今の欄。`stage="balloon"`・`detail` は `BalloonUnresolved` の表示（理由と置き場の列） | 切り替えで決まらなかった 1 回の起こしにつき 1 |
| `last_used_skipped_last_resort` | info | `LastUsed::record` | `route`・`dir` | 記憶を書く 1 回につき 1 |

**Implementation Notes**
- Integration: 新しい口は `resolve_balloon_for_ghost` の隣に置き、doc コメントに鎖の段の並びと最後の段を続けて書く（段の並びを読む所を 1 か所に保つ）。
- Validation: 実ファイルの根の上で、最後の段の 2 つの入力と 4 つの理由を踏む（Testing Strategy）。
- Risks: 既定のゴーストの鎖は既定のゴーストの記憶を読む。記憶が指すバルーンが消えていれば `last_balloon_not_found` が出る（4.1 のとおり数えない）。

#### BootCallSite

| Field | Detail |
|-------|--------|
| Intent | 起動の最後の段を呼び、決まらなければエラー 1 件を残して今の告知で止める |
| Requirements | 2.1, 2.2, 2.4, 2.5, 4.3, 4.4, 4.5 |

**Responsibilities & Constraints**
- `resolve_boot_with` の、位置の引数のバルーンが無い腕だけを `resolve_balloon_or_last_resort(&resolved.roots, &ghost.dir, LastResort::DefaultGhost { booting: &ghost }, pick)` に替える。位置の引数のバルーンが在る腕は今の `resolve_balloon`（段 1）のまま（2.4）。
- 位置の引数でゴーストだけを渡した起動も同じ口を通る（2.1）。目録を読むのは最後の段に入ったときの `find_ghost` だけ（今「目録を読まない」とした隠れの記録 `log_hidden` は変えない）。
- `Err(BalloonUnresolved)` なら `AlertScene::BalloonMissing { balloon_stores, reason }`（起動するゴーストの置き場の列と理由の綴り）を返す。告知の文面と出し方は今のまま（2.2・4.5）。決まらなかったことの `error!` は、告知の側が今どおり出す `alert` の 1 件だけ（決めたこと 1）。
- `balloon_resolved`「バルーンを決めました」は今の 1 か所のまま、決めた後に 1 件（4.3）。経路は `route=DefaultGhost` で載る（4.2）。
- 返す `BootResolved` の形は変えず、起動の手順（窓・SHIORI へのイベント・台本の再生・記憶の書き込み）は今のまま（2.5）。

**Contracts**: Service [x]（`resolve_boot_with` の署名は変えない）

#### SwitchCallSite

| Field | Detail |
|-------|--------|
| Intent | 切り替えの `boot_into` で今のバルーンを渡して最後の段を呼ぶ |
| Requirements | 1.1, 1.3, 1.5, 1.6, 1.7, 1.8, 4.4, 4.5 |

**Responsibilities & Constraints**
- `boot_into` は起動の文脈から `roots` と `current.balloon` の複製を一緒に取り、`resolve_balloon_or_last_resort(&roots, &ghost.dir, LastResort::Kept(&kept), pick_index)` を呼ぶ。
- `boot_into` は切替先を起こすとき（`switch_to` → `between`）と既定のゴーストへ戻すとき（`switch_to_default`）の両方で通り、`current` は成功したときだけ書き換わるので、どちらでも「切り替えを始める前のバルーン」が渡る（1.5）。起動の行で渡したバルーン（経路 `Argv`）を使っていたなら、それが渡る（1.3）。
- `Err(unresolved)` は `failed("balloon", unresolved.to_string())`＝今の `ghost_switch_boot_failed stage="balloon"` の 1 件（4.4）。その後の道（既定のゴーストへ戻す・致命）は今のまま（1.6）。
- 決まった後の `switch_balloon_resolved`・窓の準備・厳格な起動・置き場への収め・文脈の更新は今のまま（1.7）。読めないバルーンは窓の準備で今の段 `windows` の失敗になる（1.8）。
- 新しい告知は出さない（4.5）。

**Implementation Notes**
- `ghost_switch.rs` の差分は、文脈の取り出し（1〜3 行）・呼び出しと失敗の腕（置き場の列を組む今の数行が 1 行になる）・`use` の差し替え・新しい兄弟テストの接続宣言（3 行）だけ。1,000 行の内に収まる。

## Data Models

### Domain Model
- 値 `BalloonDecision { route, dir, folder }` は変えない。最後の段の決定は、`Kept` なら今のバルーンの `dir`・`folder` をそのまま写し（起動の行で渡したものなら `folder = None`）、`DefaultGhost` なら既定のゴーストの鎖の答えの `dir`・`folder` を写して経路だけを替える。
- 起動の文脈 `BootContext.current.balloon` は、最後の段で起こした後は経路 `Kept`／`DefaultGhost` の決定を持つ。次の切り替えで候補が 0 なら、それがまた「今のバルーン」になる。利用者がバルーンを選び直せば今のとおり経路 `Memory` に替わる。
- 記憶（Ghost スコープ `areka.last.balloon`）は、経路 `Kept`／`DefaultGhost` では書かない。前に書いた値はそのまま残り、次に起こすときは今の鎖が決め直す（3.3）。

## Error Handling

### Error Strategy
- 最後の段で決まった: 警告 1 件で続ける（劣化しても動く）。
- 切り替えで決まらない: 今の段 `balloon` の失敗の 1 件（`detail` に理由）→ 既定のゴーストへ戻す（切替先）・致命（既定のゴースト）。
- 起動で決まらない: 理由を載せた告知の `error!` の 1 件 → 今の告知で起動を止める（ゴーストが居ないので台詞では告げられない・告知は今のまま）。
- フォルダは在るが読めないバルーン: 今の段 `windows` の失敗と記録のまま（本仕様の件数の約束に入れない）。
- 黙って落ちる道は作らない: 最後の段の 4 つの理由はどれも呼び手の `error!` に載る。

### Monitoring
- 実機のログで `last_resort_balloon_used`（どの代わりか）・`balloon_resolved`／`switch_balloon_resolved` の `route=Kept`／`route=DefaultGhost`・`alert` の `scene` の `reason`・`ghost_switch_boot_failed stage="balloon"` の `detail` を grep すれば、決まった理由と決まらなかった理由を追える。

## Testing Strategy

すべて兄弟のファイル（`*_tests.rs`）に置き、根はワークツリーの `target\` の下（`TempPath::under_target`・`SampleRoot`）。各テストに「最後の段が無かったら／今のバルーンを候補に混ぜたら赤になる」を書いた `# 非空虚性` の注記を付ける（5.7・5.8）。テスト名に spec や要件の番号を入れない。

### 最後の段の口（`boot_config_last_resort_tests.rs`・新規・実ファイルの根）
1. 根の `balloon\` が空でゴーストの中にも無い・今のバルーンのフォルダに `descript.txt` が在る → 経路 `Kept`・場所と `folder` は今のバルーンのまま・`last_resort_balloon_used` 1 件（欄 `route=Kept`・`dir`・`balloon_store`）（1.1・4.1）。
2. 今のバルーンが起動の行で渡したもの（経路 `Argv`・`folder = None`）→ 経路 `Kept`・`folder = None`（1.3）。
3. 候補が 1 つ在る・今のバルーンが別の場所に在る → 鎖の経路（`Only`）で、今のバルーンは使われず警告 0 件（1.2・2.3・1.4 の「候補に入れない」）。
4. 今のバルーンのフォルダに `descript.txt` が無い → `Err`・理由 `KeptMissing`・表示に理由とフォルダと置き場の列・この口の `warn!`／`error!` は 0 件（1.6・4.4）。
5. 起動: 起動するゴーストの候補が 0・根に既定のゴーストが在り同梱のバルーンを中に持つ → 経路 `DefaultGhost`・既定のゴーストの中のバルーン・警告 1 件（`route=DefaultGhost`）（2.1・4.1）。既定のゴーストに候補が 2 つ以上ある場面では注入した `pick` の答えに決まる（5.6）。
6. 起動の 3 つの理由: 既定のゴーストが無い（`NoDefaultGhost`）・起動するゴーストが既定のゴースト（`BootingIsDefault`・フォルダ名の比べと、`folder = None` での場所の比べの 2 本）・既定のゴーストも候補 0（`DefaultGhostUnresolved`）（2.2）。
6a. 起こすゴーストの記憶が消えた根のバルーンを指し、候補が 0（`plant_last_balloon` と同じ形で記憶を置く）→ `last_balloon_not_found` 1 件と `last_resort_balloon_used` 1 件が別々に出る（鎖の警告は今のまま・最後の段の 1 件に数えない・4.1）。
7. `resolve_boot_with`: 位置の引数でゴーストだけを渡した起動で候補 0 → 既定のゴーストのバルーンで決まり `balloon_resolved` がちょうど 1 件で `route=DefaultGhost`（2.1・4.2・4.3）。決まらない場面では `Err(AlertScene::BalloonMissing { balloon_stores, reason })` が起動するゴーストの置き場の列と理由の綴りを持ち、`resolve_boot_with` の中では `error!` が 0 件（告知の `error!` は呼び手の `alert::raise` の 1 件だけになる）（2.2・4.4）。位置の引数でバルーンを渡した起動は、候補 0 でも渡したバルーンの経路 `Argv` で最後の段の警告 0 件（2.4）。

### 記憶（`boot_resolve_last_used_tests.rs`）
8. 経路 `Kept`（`folder` 在り・無しの 2 通り）と `DefaultGhost` で `LastUsed::record` → Ghost スコープに `LastBalloon` が無く `LastShell` は在る・App スコープに `LastGhost` は在る・`last_used_skipped_last_resort` 1 件・`last_used_folder_missing` 0 件・`last_used_skipped_argv` 0 件（3.1・3.2）。

### 本物の切り替えの経路（`ghost_switch_last_resort_tests.rs`・新規・`SwitchRig`）
9. **赤から始めるテスト**: A をその中のバルーン（`add_ghost_balloon_copy` で足したもの）で起こして定常に着かせ、根の `balloon\` を空にする → B へ切り替えると B が起き、文脈の今のバルーンは経路 `Kept` で A の中のバルーンの場所、`switch_balloon_resolved` が `route=Kept` で 1 件、`last_resort_balloon_used` が 1 件、B の定常の後も B の `read_last_balloon` は `None`（5.1・1.4・1.7・3.1・4.1）。直す前は段 `balloon` で落ちて既定のゴーストへ戻るので赤。
10. A を起動の行で渡したバルーン（根の置き場の外に写したもの・経路 `Argv`）で起こし、根の `balloon\` を空にして B へ → 経路 `Kept`・その場所（1.3）。
11. 既定のゴーストへ戻すとき: B を `FakeShiori::WiringFail`（段 `boot` で落ちる）にし、根の `balloon\` と `ghost\emo2\balloon\` を空にする → emo2 が経路 `Kept`（切り替えを始める前の A のバルーン）で起き、致命にならない（1.5）。
12. 今のバルーンのフォルダが無い: A が定常に着いた後で、起動の文脈の今のバルーンの場所を `descript.txt` の無い場所へ差し替え（動いている A の窓が握るファイルを消さないため）、根の `balloon\` を空にして B へ → `ghost_switch_boot_failed stage="balloon"` が 1 件で `detail` に `kept_balloon_missing`、続いて emo2 が中の同梱のバルーン（経路 `Companion`）で起きる（1.6・4.4）。

9〜12 の場面づくり: 土台の「バルーンの無い根」の口で組む（根の `balloon\` が無く、`emo2` は中のバルーンを持たない）。A の中のバルーン・置き場の外のバルーンは検体の同梱バルーンから写す。どのテストも、写した直後の木を消して場面を作らない。9・10・12 は根に `emo2` の同梱バルーンを持たせたい場面ではないので同じ口でよい。12 の続き（既定のゴーストが経路 `Companion` で起きる）だけは `emo2` に中のバルーンが要るので、`add_ghost_balloon_copy("emo2", …)` で足してから切り替える。

### 今のテストを保つ（5.5）
- `ghost_switch_balloon_tests.rs`（特に `switching_does_not_see_the_balloon_inside_the_previous_ghost`）・`boot_config_balloon_tests.rs`・`boot_config_roots_tests.rs`・`boot_resolve_balloon_tests.rs`・`boot_resolve_tests.rs`・`boot_resolve_last_used_tests.rs` の今のテストは書き換えずに緑のまま。最後の段を「今のバルーンを候補に混ぜる」形で入れると `switching_does_not_see_the_balloon_inside_the_previous_ghost` が赤になる。

### 実機の試験（`crates/areka/tests/startup_install_real_run.rs`）
13. 1 本目: 根へ写さずに走らせ、入れたゴーストが起動中になり、記録に `balloon_resolved`（`route=DefaultGhost`・`emo2-kakukaku`）と `last_resort_balloon_used`（`route=DefaultGhost`・`emo2-kakukaku`・`konnoyayame`）が在る（6.1・6.2）。
14. 2 本目: 写しを残し、注記を「既定のゴーストが居ない空の根では最後の段が無いので写す」に替える（6.3）。根と写しは今どおり `target\` の下（6.4）。実機で 1 回ずつ回す（1 本目は 40 秒前後）。

## Supporting References
- 研究と判断の記録: `.kiro/specs/ghost-switch-balloon-fallback/research.md`（ギャップ分析と、設計の段の判断）。

## 決めたこと（設計の討議で確定）
1. 起動で決まらないときの「エラー 1 件」は告知の `error!(event="alert")` とし、理由は告知の場面 `AlertScene::BalloonMissing` の欄 `reason` に載せる。新しい `error!` は足さない。告知の文面は変えない。同じウェーブで `alert.rs` を触る spec は無い。
2. 経路の腕は 2 つ（`Kept`・`DefaultGhost`）。どちらの代わりかが決まった記録の行だけで読める。
3. 起動の「既定のゴースト自身か」は、フォルダ名を持つゴーストではフォルダ名で、位置の引数のゴースト（フォルダ名なし）では場所で比べる。目録のゴーストは書ける写しへ場所が移りうるので場所では比べられず、位置の引数のゴーストは根の外に在りうるので場所でしか見分けられない。
4. 切り替えのテストの場面は、テストの土台に足す「バルーンの無い根」の口で組み、写した直後の木を消す操作に頼らない（土台の注記の決まりを守る）。
