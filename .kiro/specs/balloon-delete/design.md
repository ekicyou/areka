# Design Document: balloon-delete

> 2026-12-23。コードは `main` を取り込んだ `f5fc1ae` を Linux で読んだだけで、組み立て・テスト・Windows と SSP の測定は 1 つもしていない（以下「未確認」はこの意味）。行番号は実装を始めるときに関数の名前で引き直す。
> パスの `ghost`・`runtime`・`session` は `crates/areka-ghost/src`・`crates/areka-runtime/src`・`crates/areka-session/src`、`areka` は `crates/areka/src` を指す。
> `shell-companion-balloon` と `surface-restore-event` は先に着地するが、今はどちらもコードが無い。この文書は両方の `design.md` の名前と形を使う。着手するときに、着地したコードと突き合わせる。

## Overview

**Purpose**: 右クリックメニューからバルーンを 1 つ選び、ごみ箱へ移せるようにする。消す前に必ず尋ね、推奨・標準・同梱で指しているゴーストとシェルがあれば名前を挙げる。

**Users**: 使わないバルーンを片付ける利用者。指定を書いたゴーストとシェルの作者にも、警告が利用者へ届く。

**Impact**: メニューに枠が 1 つ増える。切り替え・読み直し・呼び出し・リセット・インストール・更新の入口に、「削除の間」の断りが加わる。起動の鎖は、候補から外すフォルダを受け取れるようになる。削除をしない起動の動きは変わらない。

### Goals
- 消してよいと確かめられたバルーンだけを消す。確かめられないものは、理由によらず消さない。
- 「削除の間」の印が、背景のスレッドが終わった後に残らない作りにする。
- ごみ箱へ移せないときは、何も消える前に止める。Windows の測定が済むまでメニューに出さない。

### Non-Goals
- ゴーストとシェルの削除、まとめて削除、一覧の窓、取り消しの操作、台本と MCP からの削除。
- 別の areka のプロセスが使っているバルーンの調べ。
- バルーンの側の `recommended.ghost` を警告の対象にすること。

## Boundary Commitments

### This Spec Owns
- 消してよいバルーンの判定（`areka/balloon_delete/judge.rs`）と、実体のパスで比べる型 `RealPath`（`ghost/real_path.rs`）。
- 指しているものの調べ、確認と失敗の文、削除の窓口 `BalloonDeleteDesk`、ごみ箱へ移す口。
- 「削除の間」の印 `BarredBalloon`（`areka-interface/marks.rs`）と、それを見て断る 7 種の作業の入口の判定（「削除の間の断り」の表）。
- 起動の鎖の引数の型 `ChainContext` と、`BalloonRoute::DuringDelete`。
- `UserOperation::DeleteBalloon` と、削除を制限モードの判定につなぐ 2 か所。

### Out of Boundary
- 尋ねる机 `AskDesk`・`ask_caution`・`tell_not_done`、推奨とシェルの標準の読み手、設定のリセットの手順（`shell-companion-balloon`）。
- 制限モードの状態と問いの関数、断った記録の形（`surface-restore-event`）。
- 更新の段と、自動の更新を取りやめる手順（`network-update-canon-order`）。
- バルーンの一覧の控え `GhostLists` の中身（`property-catalog-lists`）。
- バルーンの一覧の並びと隠れ方（`balloons_for`）、名前と UUID の照合、起動の段の順。

### Allowed Dependencies
- 向きは今のまま: `areka-ghost` → `areka-runtime` → `areka-session` → `areka`（右が左を使う）。`session` は `areka` を呼ばない。`areka` が印 `BarredBalloon` を書き、`session` はそれを読む。印の型は、どの層も引ける `areka-interface` に置く。
- `areka/balloon_delete` の中は `judge`・`survey` → `recycle` → `wording` → `desk`（右が左を使う）。`menu/delete_balloon_frame.rs` は `desk` と `judge` だけを引く。
- `unsafe` は `recycle.rs` だけに置く。
- 外部クレートの追加は 0。Windows の API は `areka` の束縛（`tool-bindings/src/areka.txt`）で呼ぶ。

### Revalidation Triggers
- バルーンを選んで席を立てる道が、`accept_switch`・`start_call`・`request_skin_switch_with`・`overlap_or_context`・`fall_back_seat` のどれも通らずに増えたとき。
- 前回のバルーンを書く所が、`LastUsed::record` と利用者の選択のほかに増えたとき。
- 置き場へ書く仕事が、インストールと更新の窓口のほかに増えたとき。
- `AskDesk` が答えを捨てる条件、`AskGround`、`RestrictionState::limits_operation` の意味が変わったとき。
- `RootMark` か、利用者ごとの置き場と `areka.exe` の隣の関係が変わったとき（`msix-app-identity`）。

## Architecture

### Existing Architecture Analysis
- 今の忙しさの問い（更新とインストール）は、本体の窓口が段から計算して `areka-interface` の印 `BusyMarks` に書き、`session` が `is_busy` で読む（語は `BUSY_UPDATE`・`BUSY_INSTALL`）。席の印（`SwitchInFlight`・`SkinSwitchInFlight`・`ReloadInFlight`・`CallInFlight`）は席の表に在る。
- 落ちたゴーストの戻し `fall_back_seat` → `switch_to_default` → `boot_into` は、どの入口も通らない。ほかの起動は、上の 4 つの印のどれかが在る間だけ進む（`research.md` 3 章で、呼び手を全部数えた）。
- **前回のバルーンの記憶を書く所**（コードを追った結果）: 戻しで起きた既定のゴーストは、記憶を**2 回**書く。1 回目は起動が返った直後（`rewire_runtime_consumers` → `boot_seam::on_boot_ok` → `record_last_used_at_boot`。書かないのは `GhostRoute::Switched` だけで、戻しは `Default`）。2 回目は定常に入ったとき（`ghost_switch_notice.rs` の `record_steady_memory`）。その後の `\![reload,shiori]` も `on_boot_ok` を通って書く。3 つとも `LastUsed::record` に入り、席の決め（`GhostSeatCurrent` の `BalloonDecision`）の `route.writes_memory()` で書くかを決める。
- 定常に入る頃には削除が終わっていることがある。よって「今が削除の間か」を書く時に見る形では防げない。**決めた時の経路に印を付け、席の決めと一緒に運ぶ**必要がある。
- `exit_wait::WorkGate` は、`enter_write` した仕事だけを終了のときに待つ。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Frame[delete_balloon_frame] --> Desk[BalloonDeleteDesk]
    Frame --> Judge[judge]
    Desk --> Judge
    Desk --> Survey[survey]
    Desk --> Ask[AskDesk in session]
    Desk --> Recycle[recycle]
    Desk --> Gate[WorkGate in session]
    Judge --> Real[RealPath in ghost]
    Survey --> Real
    Desk -->|writes| Mark[BarredBalloon in interface]
    Entries[switch call reload reset entries] -->|reads| Mark
    Install[install and update desks] -->|reads| Mark
    Chain[ChainContext and boot chain] -->|reads| Mark
    Chain --> Real
```

**形**: 削除の本体を `areka/balloon_delete/` に集め、`session` の入口には印を 1 つ読む数行だけを足す。段の持ち主は窓口 1 つで、印は窓口が段から計算して書く。

### 設計の判断

`research.md` 9 章の 15 件への答えである。「#」はその番号に合わせた。

| # | 判断 | 理由 | 採らなかった案 |
|---|---|---|---|
| 1 | 印 `BarredBalloon` を `areka-interface/marks.rs` に置く。書くのは窓口の書き換えの関数 `with_desk` だけで、毎回、段から計算し直す。段が `Deleting` の間だけ、消している実体のパスが入る | 段を書き換える道が 1 つで、同じ関数の中で印も合うので、片方だけが残ることが無い。インストールと更新の窓口が `BusyMarks` を書く形と同じで、`session` のテストは印を置けば断りを確かめられる | 終わりの道ごとに印を外す。外し忘れの道ができる |
| 2 | `Deleting` は背景のスレッドの答えの受信端を持つ。受信端が「まだ」以外を返せば、必ず `Idle` へ戻す。背景は全体を `catch_unwind` で包む。スレッドを起こせたときだけ `Deleting` にする | 段が残るのは送信端が生きている間、つまりスレッドが動いている間だけになる | 時間の上限で下ろす。OS がまだ動かしている間に断りが解ける |
| 3 | `FOF_WANTNUKEWARNING` と `FOFX_ADDUNDORECORD` は付けない。測定では、前者を付けた形も試す | 前者は `FOF_NOCONFIRMATION` を一部打ち消し、OS の画面を出しうる。同意の後に 2 枚目が出て、そこで「はい」を押すと完全に消えるおそれがある。同じ守りを使う 2 つの実装（Electron・send2trash）も使っていない。後者はごみ箱から戻すのに要らない | 付けて二重の守りにする。測定で「画面が出ず、ただ失敗する」と分かれば、この案に替える |
| 4 | 語 `BUSY_UPDATE_RUNNING` の印（更新が答え待ちか実行中）が立っていれば断り、次に `yield_auto_update` で確認だけの更新を取りやめさせる。`network-update-canon-order` が着地していなければ、語 `BUSY_UPDATE` の印で断る | 要件 5.2 のとおり | 確認の間も断る |
| 5 | 動いている席どうしの表示の入れ替えは通す。`handover::to_running` には断りを足さない | バルーンを選び直さない。断りは `accept_switch` と `start_call` に置けば足りる | 入れ替えも止める。守る物は増えない |
| 6 | 3 つの答えの型に腕 `BalloonDeleting` を足す。更新は `SubmitVerdict::BalloonDeleting` | 全部の腕を並べる `match` は `install/overwrite.rs` の 1 か所だけなので、直しは小さい（`Busy` と同じ「預かって頼み直す」に入れる）。記録の `verdict` で理由が分かる | 今の `Busy` を返す。「切り替えの途中」と読み違える |
| 7 | 問いに種類の欄は足さない。指定の有無は題と本文で分け、どちらも警告のアイコンで出す | 消す操作なので、指定が無くても警告のアイコンで合う。前の spec の型を変えずに済む | `Question` に種類の欄を足す |
| 8 | 使用中のバルーンとは、同じ・上・下のどれでも重なりとみなす。動いているゴースト・置き場・`areka.exe` は、消すバルーンが**中に含む**ときだけ断る | 使用中のバルーンの中に置き場が在ると、その中を消しても使用中のものが欠ける。ゴーストと置き場は、消すバルーンを必ず中に含むので、逆向きまで断ると何も消せない | 等しさだけを見る |
| 9 | `resolve_balloon_for_ghost` の中で、`balloons_for` の直後に `listed` から外す。`balloons_for` の引数は変えない | 名前で指す段も、唯一・既定・無作為も、全部この一覧から選ぶ。メニューとプロパティの一覧には影響しない | `balloons_for` に引数を足す。関係の無い呼び手が全部変わる |
| 10 | 席ごとの 4 つの印は、`ghost_swap/director.rs` の `operation` を `ghost_swap::seat_operation` として開き、全部の席に当てる。呼ばれて起動中の席と止まりかけの席は、忙しいとは数えない | `network-update-canon-order` も同じ名前で開く。どちらの席も席の表に在るので、使っているバルーンは使用中の判定に入る | 同じ 4 つを見る関数を別に書く |
| 11 | 調べが終わったら、席とゴーストを確かめてから尋ねる。調べている間と、ほかの確認が出ている間の選択は、断って知らせる | 要件 3.10 は選んだ時から答えまでを含む。`AskDesk` が確かめるのは答えの時だけである | 灰色にする。メニューを開いた後の変化は拾えないので、断りはどのみち要る |
| 12 | 根・席・ゴーストの実体は、1 回の判定で 1 度だけ引いて使い回す（`Ground`）。UI のスレッドで行う | メニューは今も同じ置き場の `descript.txt` を UI で読む。バルーン 1 つにつき足すのは実体の引き 1 回とエイリアスとの比べである。`elapsed_ms` を記録し、遅ければ測ってから考える | 背景で判定してからメニューを出す。メニューを出す道の作り直しになる |
| 13 | `claim` の中（UI のスレッド）で `begin`・`enter_write` し、下ろすのは背景のスレッドが持つ札の `Drop` | 登記されずに始まる削除が無い。スレッドを起こせないときは、閉包と一緒に札が落ちて下りる | 背景で登記する。終了と削除の始まりが行き違う |
| 14 | 測定は `areka` の中の `#[ignore]` のテストで行う | `areka` は実行ファイルだけの crate なので、`examples` からは非公開のごみ箱の口を呼べない。明示して回す実機のテストの前例は `wintf` の `tooltip/os_tests.rs` に在る | `examples`・開発用のメニュー |
| 15 | `property-catalog-lists` が先なら、削除の背景のスレッドが答えを返す前に `GhostLists::rescan` を呼ぶ。後なら、あちらへ文を渡す（「ほかの spec との順」） | 要件 4.7 と Adjacent expectations のとおり | 窓口を閉じた後に UI で走査する。UI が止まる |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 依存の追加なし |
| OS | `IFileOperation`・`IFileOperationProgressSink`（Windows Shell） | ごみ箱へ移す・消える前に止める | STA だけで使える。受け手は `windows_core` の `#[implement]` で作る（前例 `areka-emo-text`） |
| 束縛 | `tool-bindings/src/areka.txt` → `areka/bindings.rs` | `areka` の非公開の束縛 | `--implement` に `Windows.Win32.IFileOperationProgressSink` を足す |
| 背景の仕事 | `std::thread`・`wintf` の `waking_channel` | 調べと削除 | 答えが届くと次の巡が起きる |

作るか使うか: `SHFileOperationW` には項目ごとに止める口が無い。ごみ箱の外部クレートは、消える前に止める口を持つと確かめられておらず、`windows` クレートを使わない決まりにも触れうる。よって `IFileOperation` を直に呼ぶ。

## File Structure Plan

### 新しいファイル

```
crates/areka-ghost/src/
├── real_path.rs                      # 実体のパスと比べ方 RealPath（約 80 行）
└── real_path_tests.rs                # 接続点・大小・無いフォルダ・含む含まない
crates/areka-session/src/
├── balloon_deletion.rs               # 入口の断りと記録・全部の席の進行中の問い（約 70 行）
├── balloon_deletion_tests.rs         # session の 5 つの入口の断り
├── boot_config_exclude_tests.rs      # 鎖の全部の段で外れること・経路 DuringDelete
└── ghost_switch_balloon_delete_tests.rs  # 落ちたゴーストの戻しと記憶
crates/areka/src/balloon_delete/
├── mod.rs                            # 宣言と register（約 40 行）
├── judge.rs                          # KeepReason・JudgeInputs・Ground・Deletable（約 230 行）
├── judge_tests.rs
├── survey.rs                         # 指しているもの・同じ名前の残り（約 190 行）
├── survey_tests.rs
├── recycle.rs                        # IFileOperation・受け手・純粋な判定（約 320 行・unsafe はここだけ）
├── recycle_tests.rs                  # 純粋な判定・小さいフォルダ 1 つ
├── recycle_measure_tests.rs          # #[ignore] の測定
├── wording.rs                        # 画面の文（約 140 行）
├── wording_tests.rs
├── desk.rs                           # 窓口（選ぶ → 調べる → 尋ねる → claim → 移す）（約 360 行）
└── desk_tests.rs
crates/areka/src/menu/
├── delete_balloon_frame.rs           # 「バルーンを削除」の枠（約 110 行）
└── delete_balloon_frame_tests.rs
crates/areka/src/install/desk_balloon_delete_tests.rs   # 書庫を待たせる
crates/areka/src/update/balloon_delete_tests.rs         # 更新を断る
crates/areka/src/session_tests/
└── reload_balloon_delete_tests.rs    # 削除の間の読み直しで OnDestroy が 0 件
```

テストは満杯に近い今のファイル（`reload_tests.rs` 838 行・`ghost_switch_test_support.rs` 899 行）に足さず、上の兄弟に置く。

### Modified Files

「後」は、先に着地する 2 つの spec の増分の見積もりとこの spec の分を足した見込みである。上限は 1,000 行。

| ファイル | 今 → 後 | 変えること |
|---|---|---|
| `ghost/catalog_roots.rs` | 605 → 606 | `real_dir` を crate の中へ開く |
| `ghost/catalog.rs` | 639 → 660 | `scan_balloons` を公開する（1 語） |
| `ghost/lib.rs` | 85 → 87 | `real_path` の宣言 |
| `runtime/skin_switch.rs` | 171 → 215 | `SkinVerdict::BalloonDeleting` |
| `interface/marks.rs` | 52 → 66 | 印 `BarredBalloon` と、読む関数 `barred_balloon` |
| `session/lib.rs` | 181 → 188 | `balloon_deletion` の宣言 |
| `session/ghost_switch.rs`・`ghost_switch_entry.rs` | 260・367 → 263・376 | `SwitchVerdict::BalloonDeleting`・`accept_switch` の先頭の断り |
| `session/shell_balloon_switch.rs` | 483 → 560 | 入口の先頭の断り |
| `session/ghost_call.rs`・`ghost_swap/handover.rs` | 411・187 → 420・189 | `CallVerdict::BalloonDeleting`・`start_call` の先頭の断り・切り替えの答えへの写し |
| `session/ghost_swap/mod.rs`・`director.rs` | 424・256 → 428・282 | `seat_operation` を開く |
| `session/reload.rs` | 789 → 852 | `RefusedReason::BalloonDeleting` と `overlap_or_context` の判定。増える分は 8 行で、残りは先の spec の 25 行と `network-update-canon-order` の分 |
| `session/ghost_reset.rs` | 新（先の spec） | 始める判定に 1 条件 |
| `session/balloon_choice.rs` | 新（先の spec） | `ChainContext`（約 25 行） |
| `session/boot_config.rs` | 799 → 848 | 引数を `ChainContext` に替え、一覧から外す。外したときの経路の付け替え |
| `interface/seat_current.rs` | 83 → 85 | `BalloonRoute::DuringDelete` と、`writes_memory` が偽を返す腕 |
| `session/boot_resolve.rs` | 646 → 760 | 書かなかったときの記録の文。`find_balloon`・`find_balloon_by_name` を公開する |
| `session/ghost_switch_boot.rs`・`ghost_seat_extra.rs` | 469・153 → 480・158 | `ChainContext` を組んで渡す |
| `session/restriction.rs` | 新（先の spec） | `UserOperation::DeleteBalloon`（`limits_operation` で決める） |
| `session/ask_desk.rs` | 新（先の spec） | 「答えを使ってよいか」の判定を `AskGround::holds(&World)` として公開する |
| `areka/install/desk.rs`・`install/overwrite.rs` | 857・340 → 865・341 | `hand_next_order` が待つ・答えの腕 1 つ |
| `areka/update/mod.rs` | 267 → 276 | `judge` の断りと `SubmitVerdict::BalloonDeleting` |
| `areka/menu/{mod,captions,icons,layout}.rs` | 588・362・80・60 → 630・376・85・64 | 枠 `DeleteBalloon`。登記は `mod.rs` の `wire_runtime_menu` の 1 行（登記だけは最後） |
| `areka/main.rs` | 670 → 671 | `mod balloon_delete` の宣言だけ |
| `areka/body_register.rs` | 33 → 34 | `balloon_delete::desk::register` を呼ぶ |
| `tool-bindings/src/areka.txt`・`areka/bindings.rs` | 110 → 135・生成物 | 束縛（生成物は行数の見張りの外） |

直すテスト: 枠の数を固定するもの（`menu/layout_tests.rs`・`captions_tests.rs`・`mod_registry_tests.rs`）、鎖の引数を渡すもの（`boot_config_balloon_tests.rs`・`boot_config_roots_tests.rs`・`boot_config_last_resort_tests.rs`・`ghost_switch_balloon_tests.rs`・`areka/session_tests/boot_config_input_tests.rs`・先の spec の `boot_config_shell_balloon_tests.rs`）。期待する値は、枠の数のほかは変えない。

文書: `doc/compat-architecture.md` §8・`dist/README.txt`（かマニュアルの章）・`doc/freeshell.md`・`.kiro/steering/tech.md`（「文書」の節）。

## System Flows

### 削除の流れ

```mermaid
sequenceDiagram
    participant Menu as Menu
    participant Desk as BalloonDeleteDesk
    participant Bg as Background thread
    participant Ask as AskDesk
    participant OS as Recycle port
    Menu->>Desk: pick with seat
    Desk->>Desk: readonly restriction busy
    Desk->>Bg: survey
    Bg-->>Desk: designators and same name left
    Desk->>Desk: same seat and ghost
    Desk->>Ask: ask
    Ask-->>Desk: yes
    Desk->>Desk: restriction then claim
    Desk->>Bg: delete with gate ticket
    Bg->>OS: port with recheck
    OS->>OS: recheck then perform
    Bg->>Bg: log then rescan then release gate
    Bg-->>Desk: outcome
    Desk->>Ask: tell_not_done when failed
```

### 窓口の段

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Surveying: pick accepted
    Surveying --> Idle: survey answered or lost or exit
    Idle --> Deleting: yes and claim passed
    Deleting --> Idle: outcome or thread lost
```

- **尋ねている間は窓口の段にしない**。`AskDesk` は、席が降りたときなどに `then` を呼ばずに答えを捨てる。段に「尋ねている」を置くと、そのとき戻す者が居らず、以後の削除を全部断り続ける。尋ねる中身（選んだバルーンと数）は `then` の閉包が持ち、同時に 1 つであることは `ask_desk::is_asking` で見る。
- 印 `BarredBalloon` に値が在るのは `Deleting` の間だけである。`Surveying` の間は何も断らない。

### `claim`（「はい」を受けた UI のスレッドの 1 つの関数）

順は次のとおりで、どれかで断れば何も変えずに戻る。

1. 制限モード: `restriction::refuse(world, 席, UserOperation::DeleteBalloon)`。断れば知らせる（要件 1.8）。
2. 終了が始まっていれば、記録だけ残して捨てる（要件 3.10）。
3. 窓口が `Idle` でない、インストールが忙しい（語 `BUSY_INSTALL` の印）、どれかの席に `seat_operation` が在る → 断って知らせる（要件 5.2・5.7）。
4. `JudgeInputs` を World から集め直し、`judge` を通す（2 回目の判定）。
5. 更新: `is_busy(world, BUSY_UPDATE_RUNNING)` が真なら断る。次に `ghost_switch::yield_auto_update(world, 席)` が偽なら断る。2 つは `network-update-canon-order` が足す物で、着地していなければ、`is_busy(world, BUSY_UPDATE)` が真なら断る。`yield_auto_update` だけを見ると、ゴーストの答えを待つ段（`AwaitingExec`）の更新が削除の間に走り出しうる。`yield_auto_update` は**ほかの断りの全部の後に置く**。先に置くと、断った削除のために自動の更新だけが取りやめになる。
6. 門に `begin(フォルダ)`・`enter_write`。偽なら 2 と同じ。
7. 背景のスレッドを起こす。起こせなければ札が落ちて門が下り、段は `Idle` のまま知らせる。
8. 段を `Deleting` にする。`with_desk` を通すので、同じ関数の中で印も立つ。

UI のスレッドの同じ関数の中なので、1〜8 の間にほかの操作は入らない。

### 制限モードを見る相手
見るのは**メニューを開いた席のゴースト**（`MenuContext::seat`）である。通知領域のアイコンから開いたメニューも、同じ文脈の席を使う。ほかの席が制限モードでも止めない。ほかの席が使っているバルーンは、使用中の判定が守る。灰色は `restriction::refused`（記録なし）、選んだ時と「はい」の時は `restriction::refuse`（記録 1 件）で見る。

### 削除の間の断り

| 作業 | 断る所 | 答え | 補足 |
|---|---|---|---|
| シェルとバルーンの切り替え | `request_skin_switch_with` の先頭 | `SkinVerdict::BalloonDeleting` | 推奨の警告を尋ねる前に断る。「はい」の後の入り直しも同じ所を通る |
| ゴーストの切り替え | `accept_switch` の先頭 | `SwitchVerdict::BalloonDeleting` | 表示の入れ替え（`to_running`）はここへ来ない |
| 呼び出し・眠っている相手を起こす | `start_call` の先頭 | `CallVerdict::BalloonDeleting` | `OnGhostCalling` より前。`to_sleeping` は切り替えの同じ腕へ写す |
| 読み直し | `overlap_or_context` の先頭 | `RefusedReason::BalloonDeleting` | 台本と MCP の両方。`start_shiori` より前なので `OnDestroy` は送られない |
| 設定のリセット | `request_ghost_reset` の判定 | `ResetVerdict::Refused` | 今の道で `tell_not_done` も出る |
| インストール | `hand_next_order` が渡さずに戻る | — | 依頼は列に残る。URL の取得は続く |
| 更新 | `update::judge` の `Idle` の後 | `SubmitVerdict::BalloonDeleting` | 自動の更新は候補を列に残して待つ（「ほかの spec との順」） |

`session` の 3 つの入口は `balloon_deletion::refuse` を呼ぶ。印が在れば `warn!(balloon_deleting)` を操作の名前つきで 1 件残して真を返す。読み直し・リセット・更新は、今ある断りの記録に理由が載る。

### 落ちたゴーストの戻し

```mermaid
sequenceDiagram
    participant Fall as fall_back_seat
    participant Boot as boot_into
    participant Chain as boot chain
    participant Seat as seat current
    participant Mem as LastUsed record
    Fall->>Boot: default ghost
    Boot->>Chain: ChainContext with exclude
    Chain->>Chain: drop same real path from listed
    Chain-->>Boot: route DuringDelete
    Boot->>Seat: keep decision
    Boot->>Mem: at boot return
    Seat->>Mem: at steady even after deletion ended
    Mem->>Mem: writes_memory is false
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 枠と一覧 | DeleteBalloonFrame | `balloons_for` | — |
| 1.2 | 選んだ 1 つを尋ねる | DeleteBalloonFrame・Desk | `desk::pick` | 削除の流れ |
| 1.3 | 灰色で残す | DeleteBalloonFrame・Judge | `Ground::judge` | — |
| 1.4 | ゴーストの中 | Judge | 場所の判定 | — |
| 1.5 | 読み取りだけ | DeleteBalloonFrame・Desk | `readonly::of` | 削除の流れ |
| 1.6 | メニューだけ | DeleteBalloonFrame | 台本と MCP の口を足さない | — |
| 1.7 | 制限モードの灰色 | DeleteBalloonFrame・RestrictionLink | `restriction::refused` | 制限モードを見る相手 |
| 1.8 | 選んだ時と「はい」の時 | Desk・RestrictionLink | `restriction::refuse` | `claim` |
| 2.1–2.3 | 消してよい場所 | Judge・RealPath | `Ground::judge` | — |
| 2.4 | 使用中と、中に含むもの | Judge | `JudgeInputs::of` | — |
| 2.5 | 既定のバルーン | Judge | `KeepReason::DefaultBalloon` | — |
| 2.6 | `areka.exe` の隣 | Judge | `KeepReason::BesideExe` | — |
| 2.7 | 確かめられない | Judge・RealPath | `RealPath::of` が `None` | — |
| 2.8 | 3 回の判定 | DeleteBalloonFrame・Desk・Recycle | 灰色・`claim`・`recheck` | 削除の流れ |
| 2.9 | 理由の記録 | DeleteBalloonFrame | `debug!(balloon_delete_kept)` | — |
| 3.1, 3.2 | 必ず尋ねる・中身 | Wording・Desk | `ask` | 削除の流れ |
| 3.3, 3.5, 3.6 | 指しているもの | Survey・Wording | `designators_of` | 削除の流れ |
| 3.4 | 引いた結果で比べる | Survey・RealPath | `designators_of` | — |
| 3.7 | 止めない | Desk | 背景の調べと `AskDesk` | 削除の流れ |
| 3.8 | 「いいえ」 | Desk | 何も呼ばない | — |
| 3.9 | 出せない・抑止 | Desk | `Answer::NotShown` | — |
| 3.10 | 状況が変わった答え | Desk | `AskGround::holds` | 窓口の段 |
| 3.11 | 尋ねられない | Desk | `is_asking`・`ask` が偽 | — |
| 3.12 | 調べられなかった | Desk・Survey | `survey` が `None`・線の切断 | 窓口の段 |
| 4.1 | ごみ箱へ移す | Desk・Recycle | `move_to_recycle_bin` | 削除の流れ |
| 4.2 | 移せないとき | Recycle | `may_delete`・`settle` | — |
| 4.3 | 中の接続点 | Recycle | 測ること 3 | — |
| 4.4, 4.5 | 失敗の知らせ・残り | Desk・Wording | `DeleteOutcome::left` | 削除の流れ |
| 4.6 | 戻せない形で消えた | Recycle・Wording | `DeleteFailure::Permanent` | — |
| 4.7 | 一覧から外れる | Desk | 一覧は毎回読む・`rescan` | ほかの spec との順 |
| 4.8 | 記憶を書かない | Desk | 記憶の口を引かない | — |
| 4.9, 4.11 | 同じ名前の残り | Survey・Wording | `same_name_left` | — |
| 4.10 | 1 件の記録 | Desk | 背景のスレッドが残す | 記録 |
| 5.1, 5.5 | 始めない・断る | EntryRefusals・InstallUpdateRefusals | 断りの表 | 削除の間の断り |
| 5.2 | 進んでいれば断る | Desk・EntryRefusals | `any_operation`・`BUSY_UPDATE_RUNNING`・`yield_auto_update` | `claim` |
| 5.3 | `OnDestroy` の前 | EntryRefusals | `overlap_or_context` | 削除の間の断り |
| 5.4 | インストールを待たせる | InstallUpdateRefusals | `BarredBalloon`・`hand_next_order` | 削除の間の断り |
| 5.6 | 候補から外す・記憶に書かない | ChainExclude | `ChainContext`・`DuringDelete` | 落ちたゴーストの戻し |
| 5.7 | 同時に 1 つ | Desk | 段 | 窓口の段 |
| 5.8 | 終了の待ち | Desk | `WorkGate`・`GateTicket` | `claim` |
| 5.9 | また受け付ける | Desk | 段から印を計算する | 窓口の段 |
| 6.1 | 測るまで出さない | 作る順 | 枠の登記を最後にする | — |
| 6.2–6.4 | 測定の結果で替える | 測ること | 「外れたら直す所」 | — |
| 7.1–7.4 | 文書 | 文書 | — | — |
| 8.1–8.10 | テスト | Testing Strategy | — | — |

## Components and Interfaces

| Component | 場所 | Intent | Req | Dependencies | Contracts |
|---|---|---|---|---|---|
| RealPath | `ghost/real_path.rs` | 実体のパスと、その比べ | 2.2, 2.4, 2.7, 3.4, 5.6 | `real_dir`（P0） | Service |
| Judge | `areka/balloon_delete/judge.rs` | 消してよいかの判定 | 1.3, 1.4, 2.1–2.8 | RealPath（P0） | Service |
| Survey | `areka/balloon_delete/survey.rs` | 指しているものと、同じ名前の残り | 3.3–3.6, 4.9, 4.11 | 読み手と `find_balloon*`（P0） | Service |
| Recycle | `areka/balloon_delete/recycle.rs` | ごみ箱へ移す・消える前に止める | 4.1–4.3, 4.6, 8.5 | Windows Shell（P0） | Service |
| Wording | `areka/balloon_delete/wording.rs` | 画面の文 | 3.2, 3.3, 4.4–4.6, 4.11 | — | — |
| Desk | `areka/balloon_delete/desk.rs` | 段と全体の進行 | 1.2, 1.5, 1.8, 3.1, 3.7–3.12, 4.1–4.10, 5.2, 5.7–5.9 | 上の全部・AskDesk・WorkGate（P0） | State |
| DeleteBalloonFrame | `areka/menu/delete_balloon_frame.rs` | メニューの枠 | 1.1–1.7, 2.8, 2.9 | Judge・Desk（P0） | — |
| RestrictionLink | `session/restriction.rs` | 削除を制限モードの判定に入れる | 1.7, 1.8, 8.10 | `limits_operation`（P0） | Service |
| EntryRefusals | `interface/marks.rs`・`session/balloon_deletion.rs` と 5 つの入口 | 削除の間の断り | 5.1–5.3, 5.5 | `BarredBalloon`（P0） | Service |
| InstallUpdateRefusals | `areka/install/desk.rs`・`update/mod.rs` | 待たせる・断る | 5.1, 5.4, 5.5 | `BarredBalloon`（P0） | — |
| ChainExclude | `interface/seat_current.rs`・`session/balloon_choice.rs`・`boot_config.rs`・`boot_resolve.rs` | 候補から外し、記憶に書かない | 5.6, 8.7 | RealPath（P0） | Service |

### areka-ghost

#### RealPath

```rust
/// 接続点をたどった先の場所。比べるときは大文字と小文字を区別しない。
#[derive(Clone, Debug)]
pub struct RealPath { path: PathBuf, key: PathBuf }
impl RealPath {
    /// 引けなければ `None`（無い・読めない・実体を答えないドライブ）。
    pub fn of(dir: &Path) -> Option<Self>;
    /// `\\?\` を外した実体のパス（OS へ渡す綴り）。
    pub fn as_path(&self) -> &Path;
    /// 同じか、その下か（名前の区切りごとに比べる）。
    pub fn contains(&self, other: &RealPath) -> bool;
    /// `root` の下の `names` の場所そのものか。途中に接続点が在れば偽になる。
    pub fn is_at(&self, root: &RealPath, names: &[&str]) -> bool;
}
impl PartialEq for RealPath { /* key で比べる */ }
```

- 比べの鍵は、`real_dir` の答えをそのまま `fold_key` に掛けて作る。`root_key` は使わない。`root_key` が通る `std::path::absolute` は、Windows で名前の終わりの点と空白を落とす見込みで（未確認）、`areka-balloon.` という名前のフォルダが `areka-balloon` に化けうる。`is_at` も名前を 1 つずつ `fold_key` で比べる。文字列の頭では比べず、`Path` の区切りごとに比べるので、`夏` と `夏2` は混ざらない。
- 判定・調べ・候補から外す所・印の 4 か所がこの型を使う。綴りの比べ（`same_root`）を誤って混ぜると型が合わない。

### areka: 判定

#### Judge

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeepReason {
    DefaultBalloon, Unresolved, InUse, Alias, TemporaryRoot, OutsideStore, Linked, BesideExe,
}
/// World から写した材料（背景のスレッドへ渡せる）。
#[derive(Clone)]
pub(crate) struct JudgeInputs {
    roots: BasewareRoots, exe_dir: Option<PathBuf>, ghost_dir: PathBuf,
    used_balloons: Vec<PathBuf>, running_ghosts: Vec<PathBuf>,
}
impl JudgeInputs {
    /// `seat` のゴーストの一覧を判定する材料。文脈か、どれかの席の決めが無ければ `None`。
    pub(crate) fn of(world: &World, seat: GhostSeatId) -> Option<Self>;
}
/// 材料の実体を 1 度だけ引いたもの。
pub(crate) struct Ground { /* 根・使用中・ゴースト・exe の RealPath、引けたか */ }
impl Ground {
    pub(crate) fn read(inputs: &JudgeInputs) -> Self;
    pub(crate) fn judge(&self, balloon: &BalloonEntry) -> Result<Deletable, KeepReason>;
}
/// 消してよいと確かめた場所。作れるのは `judge` だけ。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Deletable { real: RealPath }
```

`used_balloons` と `running_ghosts` は、`GhostSeatIndex::in_boot_order` の全部の席の `seat_current` から集める。隠れた席と呼ばれた席も入る。

判定の順（最初に当たった理由を返す）:

| 順 | 見ること | 理由 |
|---|---|---|
| 1 | フォルダ名か、実体の末尾の名前が、`DEFAULT_BALLOON_FOLDER` と `same_folder_name` | `DefaultBalloon` |
| 2 | 消すバルーン・使用中のバルーン・動いているゴースト・見つかる根・`areka.exe` のフォルダのどれかの実体が引けない。`exe_dir` が `None` の場合も含む | `Unresolved` |
| 3 | 使用中のバルーンと、同じ・上・下のどれか。または、動いているゴースト・根・`areka.exe` のフォルダを中に含む | `InUse` |
| 4 | `overlaps_alias` が真（エイリアスの先と同じ・下・上。エイリアスのゴーストの中も入る） | `Alias` |
| 5 | 一時の置き場の下 | `TemporaryRoot` |
| 6 | 一時でない根のどれかで、`balloon\<名>` か `ghost\<今のゴースト>\balloon\<名>` の場所そのもの（`is_at`）でない | 綴りはその場所なのに実体が違えば `Linked`、ほかは `OutsideStore` |
| 7 | 利用者ごとの置き場が並びに在り、6 で当たった根が `areka.exe` のフォルダと同じ | `BesideExe` |

- 6 は「消してよい場所」を挙げて、当たらないものを全部断る。引数で直に渡した置き場の外のゴーストは、どの根にも当たらないので断られる（重大な指摘 1）。根のフォルダ自身が接続点であることは許す。
- 7 は `plan_copy` を使わない。`plan_copy` は綴りで比べ、並びで利用者ごとの置き場が下に在ると「写さない」と答える。要件 2.6 は置き場を使っている間の全部なので、根の実体で比べる。根で見るので、隣のゴーストの中のものも同じ 1 行で当たる。
- 2 で 1 つでも引けなければ全部を断る。実体を答えないドライブに根が在ると何も消せなくなるが、消さない側に倒す。

### areka: 調べ

#### Survey

```rust
pub(crate) enum DesignatedAs { Recommended, Standard, Companion }
pub(crate) enum Owner { Ghost(String), Shell { ghost: String, shell: String }, SharedShell(String) }
/// 指しているゴーストかシェル 1 つ（同じ相手の指定は 1 つにまとめる）。
pub(crate) struct Designator { pub owner: Owner, pub how: Vec<DesignatedAs> }
pub(crate) struct Survey { pub designators: Vec<Designator>, pub same_name_left: Option<PathBuf> }
/// 背景のスレッドで呼ぶ。
pub(crate) fn survey(roots: &BasewareRoots, balloon: &BalloonEntry) -> Option<Survey>;
```

- `list_ghosts` のゴーストごとに `balloons_for` を 1 回引き、次の指定を引いた結果の `RealPath` が消すフォルダと同じなら数える。フォルダ名の指定は `boot_resolve::find_balloon`、名前の指定は `find_balloon_by_name` で引く。
  - ゴースト: `recommended_balloon_keys` の 2 つ・`standard_balloon_keys` の 2 つ・`companion_balloon`。
  - シェル: `shells_for(…, true)` の各シェルに `shell_standard_balloon_keys` の 2 つ・`companion_balloon`。
- 段の先後は見ない。上の段に別の指定が在っても、書かれていれば数える（要件 3.5）。
- `shell_tier` が `Shared` のシェルは、シェルの実体で重なりを除いて 1 回だけ数え、ゴーストの名前を付けない（要件 3.6）。着られるかは `shells_for` の一覧がそのまま答える。
- `same_name_left` は、一時でない根を上から `scan_balloons` で見て、同じフォルダ名で実体の違う最初のもの。メニューの一覧は根を上から見て先のものを載せるので、消した後に現れるものと一致する。
- 消すフォルダの実体が引けなければ `None`。`None`・パニック・スレッドを起こせないときは、警告を正しく出せないので**削除へ進まずに知らせる**（要件 3.12）。

### areka: ごみ箱

#### Recycle

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DeleteFailure {
    /// 直前の確かめ直しで断った。何も渡していない。
    Kept(KeepReason),
    Com { step: &'static str, hr: i32 },
    /// ごみ箱へ入れられないと OS が答えたので、消える前に止めた。`partial` は、その前に一部が移っていたか。
    NotRecyclable { partial: bool },
    Failed { hr: i32, aborted: bool },
    /// フォルダは消えたが、ごみ箱に入ったと確かめられない。
    Permanent,
    /// 背景のスレッドが答えを作れずに終わった。
    Lost,
}
/// 本番のごみ箱の口。呼んだスレッドを STA で初期化し、終わったら戻す。
pub(crate) fn move_to_recycle_bin(
    target: &Deletable, recheck: &dyn Fn() -> Result<(), KeepReason>,
) -> Result<(), DeleteFailure>;

/// 純粋: `PreDeleteItem` に届いた旗で続けてよいか（`TSF_DELETE_RECYCLE_IF_POSSIBLE` が在るときだけ真）。
pub(crate) fn may_delete(flags: u32) -> bool;
pub(crate) struct RecycleFacts { pub refused: bool, pub hr: i32, pub aborted: bool, pub recycled: bool, pub moved_any: bool }
/// 純粋: 終わった後の事実から成否を決める。`gone` は「無い」と OS が答えたときだけ真。
pub(crate) fn settle(facts: &RecycleFacts, gone: bool) -> Result<(), DeleteFailure>;
```

**手順**: STA の初期化 → `CoCreateInstance(FileOperation)` → 旗 → `SHCreateItemFromParsingName(target)` → `Advise(受け手)` → `DeleteItem(項目, 受け手なし)` → **`recheck()`** → `PerformOperations` → `GetAnyOperationsAborted` → `Unadvise` → フォルダが在るかを見る → `settle`。

- **旗**: `FOF_NOCONFIRMATION`・`FOF_SILENT`・`FOF_NOERRORUI`・`FOFX_RECYCLEONDELETE`・`FOFX_EARLYFAILURE`。
- **受け手**: `PreDeleteItem` は `may_delete` が偽なら印を立てて `E_ABORT` を返す。`PostDeleteItem` は、成功してごみ箱の中の項目が届いたときだけ「入った」と控え、項目が無い成功が 1 つでも在れば取り消す。成功が 1 つでも在れば `moved_any` を立てる。ほかの口は成功を返すだけにする。受け手の中では記録もせず、パニックしうる処理を書かない。COM の境をまたぐパニックは、プロセスを止めるためである。
- `E_ABORT` が生成器のメタデータに在るかは未確認。無ければ、同じ値の定数を `recycle.rs` に持つ（`tech.md` の決まり）。

| `settle` の入力 | 答え |
|---|---|
| 無い・入った | 成功 |
| 無い・入ったと確かめられない | `Permanent` |
| 在る・止めた | `NotRecyclable`（`partial` は `moved_any`） |
| 在る・ほか | `Failed`（`hr` が成功の値でも失敗とする） |

**確かめ直しと OS の間の隙間**: `recheck` は、`claim` で写した `JudgeInputs` から `Ground` を作り直し、`judge` の答えが `claim` の `Deletable` と同じかを見る。要件 2 の判定を全部やり直すことになる。これを `PerformOperations` の直前に置くので、隙間は OS を呼ぶまでの一瞬である。取っ手でフォルダを押さえると自分の移動まで妨げるので、隙間を 0 にはしない。その一瞬に別のプロセスがフォルダか途中を接続点へ替えても、受け手がごみ箱へ入る項目だけを通すので、当たったものは戻せる見込みである（未確認。測ること 1・3）。

**OS の働きは文書と 2 つの実装の読みで書いた**（`research.md` 5 章）。このリポジトリでは確かめていない。

### areka: 窓口

#### BalloonDeleteDesk

```rust
pub(crate) type RecyclePort = Arc<
    dyn Fn(&Deletable, &dyn Fn() -> Result<(), KeepReason>) -> Result<(), DeleteFailure> + Send + Sync,
>;
/// プロセスに 1 つ（NonSend）。
pub(crate) struct BalloonDeleteDesk { stage: Stage, gate: Arc<WorkGate>, recycle: RecyclePort }
enum Stage {
    Idle,
    Surveying { pick: Pick, answer: Receiver<Option<Survey>> },
    Deleting { pick: Pick, real: RealPath, answer: Receiver<DeleteOutcome> },
}
/// 選んだバルーンと、選んだ時の席とゴースト。
struct Pick { ground: AskGround, balloon: BalloonEntry }
pub(crate) struct DeleteOutcome { result: Result<(), DeleteFailure>, left: Option<PathBuf> }

/// メニューの動作。
pub(crate) fn pick(world: &mut World, seat: GhostSeatId, balloon: BalloonEntry);
/// 窓口を書き換える唯一の道。戻る前に、印 `BarredBalloon` を段から計算し直して書く。
pub(crate) fn with_desk<R>(world: &mut World, f: impl FnOnce(&mut BalloonDeleteDesk) -> R) -> Option<R>;
/// 窓口を据え、`poll`・門・終了の知らせの受け手を登録する（`register_body` から 1 回）。
pub(crate) fn register(world: &mut World);
/// 答えを取り出す系（`Input` の `InputSlot::BeforeChoiceDrain`・インストールの窓口の `drain` の後）。
pub(crate) fn poll(world: &mut World);
```

**選んだとき**: 読み取りだけなら記録して終わる。次に `restriction::refuse`。窓口が `Idle` でないか `is_asking` なら、`warn!(balloon_delete_refused)` と `tell_not_done`。どれも無ければ調べを始める。

**調べの答え**: `AskGround::holds` が偽なら `info!(balloon_delete_dropped)` で捨てる。真なら `ask` を呼ぶ。`ask` が偽なら、ほかの確認が出ているので知らせる（要件 3.11）。

**答え**: `Yes` は `claim` へ。`No` は何もしない。`NotShown` は `warn!(balloon_delete_refused, reason=not_shown)` を残して終わる。

**背景のスレッド（削除）**:

1. `catch_unwind` の中で口を呼び、失敗なら残ったフォルダの場所を調べる。パニックは `Lost` にする。
2. 成否を 1 件記録する。`property-catalog-lists` が在れば `rescan` を呼ぶ（これも `catch_unwind` の中）。
3. 札を落として門を下ろす。
4. 答えを送る。

- 記録は UI でなく背景で残す。終了で待たれた削除では、UI の巡がもう来ないためである（要件 4.10・5.8）。
- 門を下ろしてから送る。逆にすると、UI が次の削除で入れた印を、前の札が消しうる。
- **OS の操作がまだ動いている間に段は戻らない**。`PerformOperations` は終わるまで戻らないので、スレッドが巻き戻るのは OS を呼ぶ前か、終わった後である。受け手の中のパニックは巻き戻らずにプロセスを止める。同時に 1 つで、答えの線は削除ごとに新しく作るので、前の答えが次の削除に届くことも無い。
- `Lost` でフォルダが無いときは、ごみ箱に入ったかが分からない。`Permanent` と同じ `error!` と、「ごみ箱を確かめてください」の知らせを出す。

**起こす札**: `WakingSender` は送ったときだけ次の巡を起こし、落ちたときは起こさない。調べと削除の両方のスレッドに、`Drop` で `TickWaker::new().wake()` を呼ぶ札を、送信端より後に落ちる順で持たせる。答えを送らずに終わっても、画面が静かな間に断りが残らない。

**`poll`**: 受信端が「まだ」なら戻る。答えが来ても切れても、まず段を `Idle` にし、それから知らせる。切れていたら `Lost` として `error!` を残す（ふつうは起こらない）。最後に `TickWaker` で次の巡を起こし、待っていた書庫を渡させる。

**終了**: 門 `balloon-delete` を `exit_wait::register_gate` で登記する。終了が始まったときの片付けは、知らせ `LayerNotice::ExitStarted` を受けて行う（受け手の登録は `install/mod.rs` の `take_notices` と同じ形）。`Surveying` なら `info!(balloon_delete_dropped, reason=exit)` を残して `Idle` にし、`Deleting` には触らない。移し終わりは今の `ClosingWaits::wait` が残りの時間だけ待ち、超えれば今の `exit_wait_timeout` がフォルダつきで残る。

**テストの口**: `cfg(test)` の既定の `recycle` は、OS を呼ばずに `Failed` を返す。窓口を登記するだけのほかのテストが、本物のごみ箱に触れることは無い。

#### DeleteBalloonFrame
- 見出し「バルーンを削除」。SHIORI のリソース名は当たるものが無いので `None`（写し `catalog.toml` を引いた）。並びは「更新・インストール・置き場」のまとまりで、インストールの次に置く。
- 子は `balloons_for` の `listed` の順で、名前は「バルーン」の枠と同じ。`Ground` を 1 回作り、子ごとに `judge` を通す。断られた子は `enabled: false` にし、`debug!(balloon_delete_kept, dir, reason)` を残す。まとめて `debug!(balloon_delete_judged, count, elapsed_ms)` を 1 件残す。
- 見出しは、読み取りだけ・制限モード・子が 0・`JudgeInputs::of` が `None` のどれかなら選べない。
- 「シェル」「バルーン」の枠が使う `skin_frame` は切り替え専用なので使わない。

### areka-session

#### EntryRefusals

```rust
// areka-interface/marks.rs
/// 使い始めを断るバルーン（消している途中の物の実体のパス）。在る間が「削除の間」。書くのは削除の窓口だけ。
#[derive(Resource, Default, Debug)]
pub struct BarredBalloon(pub Option<RealPath>);
/// 使い始めを断るバルーン（資源が無ければ `None`）。
pub fn barred_balloon(world: &World) -> Option<&RealPath>;

// balloon_deletion.rs
/// 削除の間なら `warn!(balloon_deleting, operation, seat, ghost)` を 1 件残して真。
pub(crate) fn refuse(world: &World, seat: GhostSeatId, operation: &'static str) -> bool;
/// どれかの席で進んでいる操作（切り替え・読み直し・リセット・呼び出し）。
pub fn any_operation(world: &World) -> Option<(GhostSeatId, &'static str)>;
```

リセットは `ReloadInFlight` と `SwitchInFlight` を置いて進むので、`any_operation` に入る。

印を書くのは削除の窓口の `with_desk`、読むのは `refuse`・`overlap_or_context`・リセットの判定・`hand_next_order`・`update::judge`・`boot_into`・`boot_extra_seat_with` である。どれも UI のスレッドで World から直に読むので、`claim` が段を変えた直後から同じ巡の中で断りが働く。

#### ChainExclude

```rust
/// 起動の鎖へ渡す、その場の事情。
#[derive(Clone, Copy, Default)]
pub struct ChainContext<'a> {
    /// 引き継ぐシェル（読み直し）。
    pub running: Option<&'a str>,
    /// 候補の一覧から外すフォルダ（消している途中のバルーン）。
    pub exclude: Option<&'a RealPath>,
}
pub fn resolve_balloon_for_ghost(roots, ghost_dir, chain: ChainContext<'_>, pick) -> Result<…>;
pub(crate) fn resolve_balloon_or_last_resort(roots, ghost_dir, chain: ChainContext<'_>, last, pick) -> Result<…>;
```

- 先の spec が足す引数 `running` を、この型にまとめる。
- `exclude` が在れば、`balloons_for` の `listed` から、`RealPath` が同じものと、実体を引けないものを外す。`hidden` の側は候補に上げない。どの段も `listed` から選ぶので、前回・履歴・推奨・シェルの標準・ゴーストの標準・唯一・既定・無作為の全部に効く。
- 外して空になれば、今の `NoBalloon` と同じに最後の手段へ進む。`LastResort::Kept` は席が使っていたバルーンで、使用中なので消す対象にならない。`LastResort::DefaultGhost` の鎖にも同じ `exclude`（`running` は無し）を渡す。
- `resolve_balloon_or_last_resort` は、`exclude` が在って鎖で決まったとき、経路を `BalloonRoute::DuringDelete` に付け替える。元の経路は `info!(balloon_chosen_during_delete, from)` に残す。`writes_memory` は `DuringDelete` で偽を返す。外したことで答えが変わったかによらず書かない（要件 5.6）。
- 渡す所: `boot_into` と `boot_extra_seat_with` が、印を読む関数 `barred_balloon` の答えを写して使う。後者は削除の間には呼ばれないはずだが、同じ 1 行なので備えとして渡す。最初の起動は `ChainContext::default()`。
- 既定のゴーストに `\![reload,ghost]` をかけると、鎖が決め直して今の決まりで書く。削除が失敗してフォルダが残っていれば、元の記憶のバルーンに戻る。

#### RestrictionLink
`UserOperation` に `DeleteBalloon` を足し、`limits_operation()` で決める。記録は今の `info!(restricted_operation_refused)` の `operation` に載る。`surface-restore-event` の設計の「止める相手が後からできるとき」と同じつなぎ方である。

## Error Handling

### 画面の文

| 場面 | 題 | 本文に載せること |
|---|---|---|
| 指定なし | バルーンを削除します | 名前・フォルダの場所・「ごみ箱へ移します。よろしいですか？」 |
| 指定あり | 使われる予定のバルーンです | 上に加えて、指しているゴーストとシェル（5 つまで・残りは数）と、推奨・標準・同梱のどれか |
| 同じ名前が残る | （上のどちらか） | 上に加えて、同じ名前のバルーンが残ることと、その場所 |
| 断った・失敗 | バルーンを削除できませんでした | 理由。フォルダが残っていれば、その場所と「一部が欠けているかもしれません」（`Failed` と、`partial` の `NotRecyclable`） |
| `Permanent`・`Lost` で無い | バルーンがごみ箱に入りませんでした | 戻せない形で消えたおそれと、フォルダの元の場所 |

### 記録

| 出来事 | 記録 |
|---|---|
| 灰色 | `debug!(balloon_delete_kept, dir, reason)` |
| 選んだ時・`claim` で断った | `warn!(balloon_delete_refused, seat, dir, reason)` |
| 席や終了で捨てた | `info!(balloon_delete_dropped, seat, dir, reason)`（答えの後は `AskDesk` の `ask_answer_dropped`） |
| 済んだ | `info!(balloon_deleted, seat, dir, designators, ms)` |
| 失敗 | `error!(balloon_delete_failed, seat, dir, designators, reason, left, ms)` |
| 削除の間に入口が断った | `warn!(balloon_deleting, operation, seat, ghost)`。読み直し・リセット・更新は今の断りの記録に理由が載る |
| 終了の上限を過ぎた | 今の `warn!(exit_wait_timeout, name=balloon-delete, label=フォルダ)` |

## 測ること（実装の最初のほう）

答えは仮のもので、確かめていない。1〜3 は Windows、4 は SSP で測り、結果を `research.md` に書く。

**測り方（1〜3）**: `recycle_measure_tests.rs` の `#[ignore]` のテストに、環境変数 `AREKA_RECYCLE_MEASURE_DIR` で測るドライブのフォルダを渡す。テストはその下に毎回違う名前の小さいフォルダを作り、`move_to_recycle_bin` の中身（パス・旗・`recheck` を受ける非公開の関数）を呼ぶ。`recycle_tests` の本物を動かす 2 件も同じ関数を呼ぶ。届いた旗の値・呼ばれた回数と項目・`hr`・`aborted`・掛かった時間・残ったファイルを出す。`FOF_WANTNUKEWARNING` の有無は引数で替える。

| # | 測ること | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|---|
| 1 | ごみ箱の無いドライブ・「ごみ箱に入れない」設定・容量を超えるフォルダ。旗の値・回数・OS の画面の有無・時間。移せるかを**事前に見る方法**の候補（ドライブの種別・ごみ箱の設定・小さい試しのフォルダを 1 つ移すこと）が、実際の結果と合うかも同じ回に見る | どれも、最初の `PreDeleteItem` で止まり、何も消えない。移せるドライブでは 3 秒より十分短い | 一部のドライブで頼れなければ、`Ground` に「移せると確かめたドライブか」の 1 条件と `KeepReason` の腕を足し、ほかのドライブを断る（要件 6.2）。条件には、同じ回に結果と合った方法を使う。OS の画面が出るなら旗 | 変わらない |
| 1' | 同上で、**どのドライブでも頼れない**とき | — | 枠を登記せずに止め、開発者へ報告する（要件 6.3） | **成り立たなくなる**。ごみ箱の口から選び直す |
| 2 | 使用中のファイルのあるフォルダ。取りやめた切り替えの資産づくりが画像を読んでいる間と、共有の指定を全部付けた取っ手が中に在る場合も | 1 つも移さずに失敗する | `recycle.rs` の旗と、失敗の文。一部だけ移る場合も、残った場所を知らせる道は在る | 変わらない |
| 3 | 中に接続点の在るフォルダ。フォルダ自身が接続点の場合も | 先を消さずに一緒に移る | 先まで消えるなら、`survey` の中と `recheck` の中で接続点を探し、在れば断る（要件 6.4）。中を全部たどるので、メニューの灰色には使わない | 変わらない |
| 4 | SSP: 指定の無いバルーンでも確認が出るか。シェルの標準と同梱も警告の対象か | areka はどちらでも尋ね、シェルと同梱も挙げる | `survey.rs` の指定の並び。必ず尋ねることは変えない | 変わらない |

1〜3 と一緒に控える: 260 字を超えるパス、名前の終わりが点や空白のフォルダ、管理者の権限が要る場所。どれも、別の場所を消さずに失敗すればよい。

## Testing Strategy

どのテストも一時フォルダと自作の材料を使い、SSP・ネットワーク・本物のダイアログを使わない（8.8・8.9）。Windows でだけ動く。接続点は、管理者の要らない `mklink /J` で作る（前例 `catalog_test_support.rs`）。

| ファイル | 確かめること | 要件 |
|---|---|---|
| `real_path_tests` | 接続点の先と同じになる。大小が違っても同じ。`夏` は `夏2` を含まない。`is_at` は途中が接続点なら偽。終わりが点か空白の名前を、点の無い名前と同じにしない。無いフォルダは `None` | 2.2, 2.7 |
| `judge_tests` | 理由の全部。エイリアスのゴーストの中・引数で渡した置き場の外のゴーストの中・途中（`balloon\` とゴーストのフォルダ）が接続点のもの。別の綴りで使っている席。使用中のバルーンの上と下。根・ゴースト・`areka.exe` を中に含むもの。隣のもの（ゴーストの中・利用者ごとの置き場が並びの下でも）。使用中の 1 つが引けない。`areka.exe` の場所が分からない。消せるもの: 根・ゴーストの中・zip の形の隣・根自身が接続点 | 1.4, 2.1–2.7, 8.1 |
| `survey_tests` | 推奨・標準・同梱、隠しシェル、フリーシェルは 1 回だけ、同じ名前が先に当たるゴーストは数えない、上の段に別の指定が在っても数える。`same_name_left` が次に現れるものと一致する | 3.3–3.6, 4.9, 4.11, 8.4 |
| `recycle_tests` | `may_delete` と `settle` の表の全部。`recheck` が断れば `PerformOperations` へ進まずフォルダが残る。一時フォルダの小さいフォルダを 1 つ移す: 成功して元の場所から消えるか、`NotRecyclable` で残るかのどちらか | 4.1, 4.2, 4.6, 8.5, 8.8 |
| `wording_tests` | 名前・場所・5 つまでと残りの数・同じ名前の残り・失敗の理由 | 3.2, 3.3, 4.4–4.6, 4.11 |
| `desk_tests` | 偽のごみ箱と偽の答えで通す。「いいえ」・出せない・`claim` の断り（4 つの印を**別の席**に置いた場合も）・失敗・一部が残る・`Permanent` で、フォルダと記憶のファイルが要件どおり。選んだ後に席が降りる・ゴーストが替わる・終了が始まる。調べのパニックとスレッドの起動の失敗では、尋ねずに知らせる。**起動のときに `inside_root` で捨てられたエイリアスのフォルダも、確認とごみ箱の口を必ず通る**。**判定の後に接続点へ替わると、直前の確かめ直しで断る**。偽の口のパニックと、送信端が落ちた場合に、次の巡が起きて印が `None` に戻る。調べの答えが来る前も `poll` は待たずに戻る。済んだ後の `balloons_for` に載らない（`GhostLists` が在ればその控えにも載らない）。`AskDesk` が答えを捨てた後に、次の削除を始められる。断った削除では `yield_auto_update` を呼ばない。更新の段が `AwaitingExec` と `Running` のときは断り、`yield_auto_update` を呼ばない（`network-update-canon-order` が先に在るとき。無ければ語 `BUSY_UPDATE` の印で断る）。終了が始まった後も記録が 1 件残り、門が下りる。制限モードの 2 つのそれぞれで、選んだ時と「はい」の時に断る | 1.5, 1.8, 2.8, 3.1, 3.7–3.12, 4.1, 4.4–4.8, 4.10, 5.2, 5.7–5.9, 8.2, 8.3, 8.10 |
| `delete_balloon_frame_tests` | 並び・灰色の子が残る・見出しが選べない 4 つの場合（制限モードは 2 つとも）・ほかの席だけが制限モードなら選べる | 1.1–1.3, 1.5, 1.7, 2.9, 8.10 |
| `balloon_deletion_tests` | 印を直に置き、5 つの入口が断って kanade へ何も送らない。表示の入れ替えは通る。台本・メニュー・MCP の出どころで同じ | 5.1, 5.5, 8.6 |
| `reload_balloon_delete_tests` | 削除の間の `\![reload,shiori]` で `OnDestroy` が 0 件。終わった後は通る | 5.3, 5.9, 8.6 |
| `boot_config_exclude_tests` | 9 つの段のそれぞれで、外したものが選ばれず次へ進む。根の 2 つが同じ実体を指すときも外れる。空になれば最後の手段。経路は `DuringDelete` | 5.6 |
| `ghost_switch_balloon_delete_tests` | 戻しが外して起こす。起動の直後と、**削除が終わった後の定常到達**と、その後の `\![reload,shiori]` のどれでも `areka.last.balloon` が変わらない | 5.6, 8.7 |
| `install/desk_balloon_delete_tests`・`update/balloon_delete_tests` | 書庫が列に残り、終わった次の巡で渡る。更新は断って記録 1 件 | 5.4, 5.5, 8.6 |

「9 つの段」は、前回・履歴・推奨・シェルの descript・シェルの同梱・ゴーストの descript・ゴーストの同梱・唯一・既定か無作為である。

1.6 は、台本と MCP に口を足さないことで満たすので、テストを置かない。

8.8 の「1 つ移す確かめ」は、ふだんの走行で本物のごみ箱を使う唯一のテストである。`#[ignore]` の測定は、環境変数を渡して明示したときだけ走る。

実機では、枠を登記した後に、消す → ごみ箱から戻す → また選べることと、灰色の項目を目で確かめる。

## ほかの spec との順

相手が先に着地していれば、つなぎは全部この spec が行う。まだなら、この spec の最後のタスクで、渡す文を相手の `design.md` へ書き込む（実装の PR の中で行い、文書だけの PR では触らない）。

| 相手 | 先に在るとき（この spec がすること） | 後のとき（相手へ渡す文） |
|---|---|---|
| `network-update-canon-order` | `claim` の 5 で `is_busy(world, BUSY_UPDATE_RUNNING)`・`yield_auto_update` の順に聞く。`update/auto_due.rs` の `AutoFacts` に「削除の間」を足し、`decide` が `Wait` を返す（候補は列に残る。切れ目の答えが削除の間に届いたときも渡さずに待つ）。`request_update_reload` は `overlap_or_context` を通るので足すものは無い | `claim` の語 `BUSY_UPDATE` の判定を「語 `BUSY_UPDATE_RUNNING` の印が立っていれば断る → `yield_auto_update` が偽なら断る」に替え、自動の更新の始める条件に `barred_balloon` が `None` であることを足す。`yield_auto_update` は、削除のほかの断りの後に呼ぶ |
| `property-catalog-lists` | 削除の背景のスレッドが、記録の後・答えを送る前に `GhostLists::rescan` を呼ぶ（成否を問わない）。`GhostLists` の複製は `claim` で取る | 「新しくする点」の表に「バルーンの削除・`run` の戻り（成否を問わない）・`balloon-delete` のスレッド・`rescan`」を足す |
| `master-folder-resolve` | `survey` で、ゴーストの指定の読み手へ `GhostHome` を渡す | `survey.rs` の読み手 3 つの引数を替える |
| `ghost-uuid` | なし | なし。`find_balloon_by_name` を通すので、照合がそのまま効く |
| `msix-app-identity` | 入れ先のフォルダが根に入る形を見て、`BesideExe` に当たるかをテストに足す | 入れ先のバルーンを消せないことを、`judge` の 7 で確かめる |
| `double-boot-guard`・`install-package-type` | `hand_next_order` に足す数行が残っているかを見る | なし |
| `audit-app-leftovers`・`timer-raise-directives`・`ondestroy-on-exit` | 触る行が違う | なし |
| `user-manual-book` | 利用者向けの説明を、その章に書く | なし |

`shell-companion-balloon`・`surface-restore-event` は必ず先に着地する。

## 文書

| ファイル | 書くこと | 要件 |
|---|---|---|
| `doc/compat-architecture.md` §8 | 「バルーンの削除」の行。必ず尋ねること、警告に数える指定、消せない場所、ごみ箱へ移せないとき、削除の間の断り、記憶の扱い、ダイアログを使う範囲、制限モードの間は止めること、置き場の中を指すエイリアスはふつうのバルーンとして扱うこと | 7.1, 7.2 |
| `dist/README.txt`（かマニュアルの章） | 「■ 右クリックメニュー」に項目を足し、項目の数を直す。消し方・消せないバルーン・ごみ箱から戻せること・同じ名前が残る場合 | 7.3 |
| `doc/freeshell.md` | 推奨と標準のどちらでも、削除のときに警告が出ること | 7.4 |
| `.kiro/steering/tech.md` | ごみ箱へ移すのは `areka` の束縛の `IFileOperation` で行うことの 1 行 | — |

## 作る順

正しい順と並べ方は `tasks.md` に在る。ここには理由だけを書く。

1. 束縛・`RealPath`・`recycle.rs` と、測定のテスト。`Deletable` と `KeepReason` の型もここで置く。`main.rs` の `mod balloon_delete` もここで足す。無いとテストが組み立てられない。
2. 測定 1〜3（Windows）と 4（SSP）。1' に当たれば、ここで止めて報告する。旗の直しもここで済ませる。
3. `judge.rs`・`survey.rs`・`wording.rs`。
4. 印 `BarredBalloon` と、`session` の入口の断り。6 で窓口が書き始めるまで、印はいつも `None` である。その後に `ChainContext`・候補から外すこと・`DuringDelete`（印の値を渡すため）。
5. `UserOperation::DeleteBalloon`（窓口が呼ぶので、窓口より前）。
6. 窓口 `desk.rs`。選ぶ〜尋ねる → `claim` → 背景の削除の順に足す。
7. インストールと更新の断りと、メニューの枠。枠はまだ登記しない。
8. **枠の登記**（`menu/mod.rs` の `wire_runtime_menu`）と実機の確かめ。2 の結果で要る直しが済んでいることが条件（要件 6.1）。
9. 文書、ほかの spec へ渡す文。

`main.rs` を触るのは、宣言を足す 1 と、宣言に付けた `expect` を外す 8 で、`main.rs` を触るほかの spec とは時期を重ねない（`roadmap.md` の直列の決まり）。8 までは、まだ呼ばれない関数の警告が出る。`cfg_attr(not(test), expect(dead_code))` を、`balloon_delete` の宣言と `menu/delete_balloon_frame` の宣言の 2 か所に置き、8 で両方外す（形の前例は `areka-emo-text/src/viewbox.rs`）。


## Performance

メニューを出すたびに、根・席・ゴーストの数と、バルーンの数だけ実体を引く。エイリアスが在れば、バルーンの数 × エイリアスの数だけ増える。掛かる時間は測っていない。`balloon_delete_judged` の `elapsed_ms` を実機で見て `research.md` に書く。

## Risks

- **戻せない削除**: 守りは `PreDeleteItem` の旗に掛かっている。測定が済むまで登記しない順で、利用者から離す。破れたときも `Permanent` で気付ける。
- **先の 2 つの spec の形が変わる**: 着手するときに `AskGround`・`tell_not_done`・`ghost_reset`・`UserOperation` の着地した形を見て、この文書を直す。
- **`reload.rs` の行数**: 先の spec の増分しだいで 1,000 行に近づく。この spec が足すのは 8 行までにする。
- **ドライブが遅い**: 落ちかけた NAS に根が在ると、メニューを出すのが今より遅れうる。

## 設計の話し合いで決めたこと（2026-12-23）

開発者の指示を受けた親セッションが、6 件とも推奨どおり承認した。

| # | 決めたこと | 採らなかった案 |
|---|---|---|
| 1 | `network-update-canon-order`・`property-catalog-lists` とのつなぎは、後に着地した側が行う。相手が先に着地していれば、この spec が全部行う。この spec が先なら、最後のタスクで相手の文書へ渡す文を書き込む | 2 つの spec の後に始める（待つ spec が 2 本増える） |
| 2 | 置き場の中を指すエイリアスのフォルダは、ふつうの置き場のバルーンとして扱う。確認とごみ箱を必ず通ることをテストで確かめ、対応表に書く | 起動で捨てた行も判定へ渡して断る |
| 3 | 指しているものを調べられなかったときは、削除へ進まずに知らせる（要件 3.12） | 調べられなかったと書いて尋ねる |
| 4 | 使用中のバルーンの中に在るバルーンも断る（要件 2.4） | 中に含む場合だけを断る |
| 5 | 置き場・動いているゴースト・`areka.exe` の 1 つでも実体を引けなければ、全部のバルーンを消せないものとする（要件 2.7） | その置き場のバルーンだけを断る |
| 6 | 背景のスレッドが答えを作れずに終わり、フォルダも無いときは、戻せない形で消えたおそれとして知らせる（要件 4.6） | ログだけに残す |
