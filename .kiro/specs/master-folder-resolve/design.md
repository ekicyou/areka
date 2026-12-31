# Design Document: master-folder-resolve

## Overview

**Purpose**: master フォルダを `<入れ物>\master` → `<入れ物>\ghost\master` の順に選ぶ決まりを 1 つ作り、ゴーストにも劇にも同じに当てる。

**Users**: 劇とゴーストの作者は、master を入れ物の直下に置ける。今あるゴーストを使う人には、何も変わらない。

**Impact**: 今は、入れ物のパスだけを持ち回り、使うたびに `ghost\master` を足している（13 か所・11 ファイル）。この設計では、選んだ結果を型 `GhostHome` に入れ、起動の前に 1 回だけ作って、起動の終わりと席まで同じ値を渡す。master から入れ物へ段数を数えて上がる 2 か所は無くなる。

### Goals
- 選び方を `areka-parsers` の 1 つの型に置く。ほかの所は選ばず、選んだ値を受け取る。
- 起動の前に記憶を読む場所・書けるかを確かめる場所・起動の後の記憶を、同じ値から作る。
- 新しい置き場だけを持つゴーストを、今ある入口の全部で受け取る。
- 今までの置き場だけのゴーストの動きと、テストの期待する値を変えない。

### Non-Goals
- `requirements.md` の「Out of scope」のとおり。特に `play/` の目録・`type,play`・配下のゴーストの読みは作らない。
- 選び方の拡張の口（種別の一覧を引数で渡すなど）は作らない。劇に別の種別を認めるかは `play-package` が決める。

## Boundary Commitments

### This Spec Owns
- 2 つの置き場から master を選ぶ決まりと、それを表す型 `GhostHome`（`crates/areka-parsers/src/package/ghost_home.rs`）。
- 起動 1 回につき `GhostHome` を 1 回だけ作り、選んだ理由を記録する入口（`crates/areka-session/src/boot_home.rs`）。
- 名前が `ghost`・`shell` のフォルダでは新しい置き場を見ない決まり（入れ物の中の `ghost\`・`shell\` を断るため）。
- 作者向けの文書 `doc/ghost-master-folder.md` と、対応表の 2 行。
- 上の決まりを通らない箇所を見つける見張り（`crates/log-capture-kit/tests/master_dir_guard_test.rs`）。

### Out of Boundary
- 劇の置き場・種別・起動（`play-package`）。
- 記憶のファイルの書式と保存の仕組み（`areka-sylphya`）、書庫の入れ方（`areka-nar`）、更新のエンジン（`areka-update`）、SHIORI の helper。どれも置き場を決めないので触らない。
- シェルの `shell\master` の扱いと、シェルを探す順。
- 開発の道具（`tools/`・`crates/pilot/examples/`）。今までの置き場の検体を指すので、そのまま動く。`areka-placement` と `areka-runtime` の `examples/` は、引数の型が変わる所だけを直す（下の「変えるファイル」）。

### Allowed Dependencies
- 依存の向きは今のまま: `areka-parsers` → {`areka-ghost`, `areka-placement`} → `areka-runtime` → `areka-session` → `areka`。`areka-placement` は `areka-ghost` に依存しない。左の crate は右の crate を使わない。
- `Cargo.toml` と `Cargo.lock` は変えない。
- `GhostHome` を作れるのは、`GhostHome::locate` と、それを呼ぶ `boot_home` だけ。呼んでよいファイルは見張りの表で数える。

### Revalidation Triggers
- 新しい置き場の条件（`type` が `ghost`）が変わるとき。`play-package` が劇の種別を足すなら `ghost_home.rs` の判定を変える。
- 配下のゴーストを `<劇>\ghost\master\` に置けるようにするとき。今の決まりでは「両方ある」と記録される。
- `GhostHome` の欄か、`ConfigInputs`・`RuntimeInputs` の欄が変わるとき（`ghost-uuid`・`ghost-material-metadata` が同じ所を触る）。
- 記憶の根の作り方（`profile_areka_root`・`shell_memory_root`）が変わるとき。

## Architecture

### Existing Architecture Analysis
- 起動の材料は `ConfigInputs`（`areka-interface/src/seat_current.rs`）→ `RuntimeInputs`（`areka-runtime/src/lib.rs:347`）→ `GhostBootOptions` の順に渡る。`ConfigInputs` を組む本番の箇所は 3 つ（`boot_config.rs:377`・`ghost_switch_boot.rs:412`・`ghost_seat_extra.rs:86`）で、起動・切り替えと読み直し・2 体目以降の 3 つの入口に 1 つずつ当たる。
- `ConfigInputs` は席の決め `CurrentGhost.cfg` に残る。実行系の起動に失敗した席にもある。
- `\![reload,shiori]` は席の `cfg` から実行系だけを組み直す（`ghost_session_runtime.rs` の `rebuild_runtime_in_place`）。`\![reload,ghost]` と更新の後の読み直しは `boot_into` を通り、`cfg` を組み直す。
- `GhostBootOptions` には欄を足さない決まりがある（`runtime.rs` の `boot_with_kanade_stop` の doc）。追加の値は `BootShell` のような引数で渡している。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Locate[GhostHome locate in areka-parsers]
    Catalog[catalog in areka-ghost]
    BootHome[boot_home in areka-session]
    Cfg[ConfigInputs home]
    PreBoot[memory read and write check and placement]
    Runtime[RuntimeInputs and BootShell]
    Seat[SeatGhost home]
    SeatUse[menu and icon and update and reload and shell switch]
    Offline[offline dump]
    Locate --> Catalog
    Locate --> BootHome
    BootHome --> Cfg
    Cfg --> PreBoot
    Cfg --> Runtime
    Runtime --> Seat
    Seat --> SeatUse
    Locate --> Offline
```

**Architecture Integration**:
- 採る形は `research.md` の案 C（選ぶ所は 1 つ、動いている席は起動のときの値を使う）。起動の前の段にも同じ値を渡すので、要件 4.3 も満たす。
- 案 C から 1 点変える。「`ghost_root` を受けて選んでから呼ぶ薄い入口」を残さず、`&Path` の引数を `&GhostHome` に替える。薄い入口を 10 個ほど残すと、席から呼んでもコンパイルが通り、そのたびに選び直す。型を替えれば、選び直しは `locate` の呼び出しにしか現れない。
- 例外として、実行系の入口 `GhostBootOptions.ghost_root` は残す（上の決まりと、テストに 36 か所ほどある組み立てのため）。選んだ値は `BootShell.home` で渡す。
- 新しい部品は、選ぶ型・起動の記録・見張りの 3 つだけ。

### 決めたこと

| 番号 | 論点 | 決めたこと | 理由 |
|---|---|---|---|
| D1 | 純粋な選びと読みの分け方 | `descript.txt` を読んだ結果（`io::Result<Vec<u8>>`）から状態を決める関数を純粋にし、読みは `locate` が持つ | 条件が `type` の値なので、選ぶには必ず読む。読めないときの分岐は、結果を渡して確かめられる |
| D2 | 「無い」と「読めない」 | `NotFound` と `NotADirectory` は「無い」。ほかのエラーはすべて「あるのに読めない」とし、新しい置き場のまま進めて失敗させる | 権限のエラーを「無い」に数えると、黙って今までの置き場へ移る |
| D3 | 文字コード | 今の読み手と同じ `decode(…, Ansi)` と `parse_kv_lowercased`。`type` は前後の空白を落とし、ASCII の大小を無視して `ghost` と比べる | `decode` は失敗を返さない。化けて `type` が読めなければ「`type` が無い」になり、今までの置き場へ移って 5.2 の記録が残る |
| D4 | 目録での 2 度読み | 今までのゴーストでは読みが増えない（失敗する open が 1 回と、フォルダの有無の確かめが 1 回）。新しい置き場のゴーストだけ、選ぶときと素性を読むときの 2 回読む | 避けるには読んだ表を型に持たせることになり、起動の間じゅう古い中身を持ち回る。1 体につき小さいファイル 1 つなので割に合わない |
| D5 | 入れ物の中の `ghost\`・`shell\` | フォルダの名前が `ghost` か `shell` なら、どの入口でも新しい置き場を見ない（下の「名前で除くフォルダ」） | 失敗のしかたも、エラーに出るパスも今と同じになる。`--offline-dump` にも同じ関数で効く。置き場の直下だけを例外にする案は、書庫を `<根>\ghost\` へ直に展開したときに、壊れたゴーストを目録に載せるので採らない |
| D6 | 値を持つ所 | 起動の材料は `ConfigInputs.home`、席は `SeatGhost.home` | 実行系の無い席にも値がある。`mount()` を見て、無ければ選び直す、という分岐が要らない |
| D7 | 記録の所 | `boot_home`。`ConfigInputs` を組む 3 か所が 1 回ずつ呼ぶ | 倒れ先の再試行は `ConfigInputs` を組み直さないので 1 件で済む。窓やバルーンの準備で失敗しても残る |
| D8 | 入れ物へ上がる 2 か所 | `ShioriMount` に入れ物のパス `ghost_root` を足す | `config.rs` は `mount.shiori` を、`real_connect` は `ShioriMount` を受け取るので、欄 1 つで両方が済む。`real_connect` の引数は変わらない |

### Technology Stack

新しい外部の依存は無い。Rust の標準ライブラリと、既にある `tracing`・`areka_parsers::{charset, kv}` を使う。

## File Structure Plan

### 新しいファイル
```
crates/areka-parsers/src/package/
├── ghost_home.rs              # 選ぶ型 GhostHome と、状態の判定・名前で除くフォルダ
└── ghost_home_tests.rs        # 12 通りの表・読めないとき・名前で除くフォルダ
crates/areka-session/src/
├── boot_home.rs               # 起動 1 回につき 1 回選び、記録を 1 件まで残す
├── boot_home_tests.rs         # 記録の種類・件数・ダイアログを出さないこと
└── boot_home_memory_tests.rs  # 起動の前後の記憶が同じ master の下にあること
crates/areka-ghost/src/
└── catalog_master_tests.rs    # 新しい置き場のゴーストの目録・根・シェルの作業フォルダ
crates/log-capture-kit/tests/
└── master_dir_guard_test.rs   # 置き場を直に組む箇所・段数を上がる箇所・選び直す箇所の見張り
doc/ghost-master-folder.md     # 作者向けの文書
```

### 変えるファイル

`areka-parsers`
- `package/model.rs` — `ShioriMount` に `ghost_root: PathBuf`。`dir` と `MountError` の説明を直す。
- `package/resolve_shell.rs` — `shiori_dir` を消す。`resolve_with_shell`・`read_ghost_names`・`default_shell_folder` の `ghost_root: &Path` を `home: &GhostHome` にする。`shiori` の記録の文を改める。
- `package/mod.rs` — `ghost_home` の宣言と再輸出。

`areka-ghost`
- `catalog.rs` — `scan_ghosts`・`ghost_at`・`is_ghost_dir` を `GhostHome` に通す。`sakura_name`・`standard_balloon_keys`・`tray_icon_keys`・`master_install_keys` は `&GhostHome` を受ける。`master_descript` を消す。
- `shell_id.rs` — `shell_memory_root` は `&GhostHome` を受ける。
- `config.rs` — `ghost_root()` を消し、`mount.shiori.ghost_root` を使う。
- `shiori_wiring.rs` — `ghost_label` は `ShioriMount.ghost_root` の末尾の名前を返す。名前が取れないときに master のパスを出す今の倒し方は残す。
- `runtime_gate.rs`・`runtime.rs` — `BootShell` に `home`。`boot_wired` がそれでマウントする。`home` があるときは、その入れ物が `GhostBootOptions.ghost_root` と同じフォルダであることを `debug_assert!` で確かめる。

`areka-placement`・`areka-runtime`（引数を `&GhostHome` に替えるだけ）
- `areka-placement/src/persist.rs`（`load_restored_state`）、`source.rs`（`load_descript_source_for_shell`）、`lib.rs`（`prepare_ghost_windows_for_shell`・`prepare_stages_for_shell`）。シェル名なしの入口 `prepare_ghost_windows`・`prepare_ghost_windows_with_work_area`・`load_descript_source` も同じ型にそろえる（本番の呼び手は無い。例の `areka-runtime/examples/overflow-probe/setup.rs` は呼び手なので一緒に直す）。
- `areka-runtime/src/assets.rs`（`build_boot_assets`・`build_boot_assets_with_shell`・`build_shell_assets`・`build_shell_assets_with_limits`・`read_ghost_compose_mode`）、`lib.rs`（`RuntimeInputs`・`build_boot_assets_for`）、`switch_assets.rs`（`SwitchBuildRequest::Shell`）、`scope_build.rs`（`ScopeBuildRequest`）、`frame/scope_add.rs`（`ScopeSources`）。
- 呼び手の例 `areka-placement/examples/window-placement.rs`・`areka-runtime/examples/collision-probe/setup.rs` — `GhostHome::locate` で作って渡す。

`areka-seriko`（テストだけ）
- `tests/common/mod.rs`・`src/bind_tests.rs` — `resolve_with_shell` へ渡す引数を替える。

`areka-session`
- `areka-interface/src/seat_current.rs` — `ConfigInputs`。`boot_config.rs` — `resolve_boot_with`・`resolve_balloon_for_ghost`・`resolve_balloon_or_last_resort`・`point_ghost`。前回きれいに終わらなかったゴーストの名前は、目録の項目が持つ `identity.name` を使う（読み直さない）。
- `boot_resolve.rs` — `read_last_balloon`・`read_last_shell`・`ghost_roots`・`decide_boot_shell` は `&GhostHome`、`running_name` は `&CurrentGhost` を受ける。
- `areka-interface/src/seat_ghost.rs`・`ghost_session.rs`・`ghost_session_handle.rs`・`ghost_session_runtime.rs` — `SeatGhost` の `ghost_dir` を `home` に替える。`ghost_dir()` は残し、`home()` を足す。
- `runtime_boot.rs`・`boot_seam.rs`・`shell_memory.rs`・`areka-runtime` の `frame/switch.rs` と `shell_memory.rs`・`write_failure.rs`・`reload.rs`・`shell_balloon_switch.rs`・`readme/opener.rs`・`same_folder_pin.rs` — 席か起動の `home` を渡す。`reload.rs` の `start_switch` は `CurrentGhost` から `ghost` だけを写しているので、`running_name` を呼べるように全体を借りる。
- `ghost_switch_boot.rs`・`ghost_seat_extra.rs` — `boot_home` を呼ぶ。`ghost_switch_entry.rs`・`ghost_call.rs` — 相手の `sakura.name` を読むときに `GhostHome::locate` を呼ぶ。
- `alert.rs` — 置くフォルダの条件の文。
- `lib.rs` — `boot_home` の宣言。

`areka`
- `main.rs` — SHIORI の失敗の告知に載せるフォルダを `cfg.home.root()` から取る。
- `offline_dump/mod.rs` — 入口で `GhostHome::locate` を 1 回呼び、後ろへ渡す。
- `menu/readme_window.rs`・`reactor/seat_icons.rs`・`reactor/icon_image.rs`・`update/desk.rs` — 席の `home` を使う。
- `install/desk.rs`・`install/worker.rs` — `DeskAsk::Facts` の返事を `(GhostFacts, GhostHome)` にし、`accept` の照合に席の `home` を使う。

文書と見張りの土台
- `doc/README.md`（表に 1 行）・`doc/compat-architecture.md`（8 章に 2 行）・`doc/freeshell.md`（131 行）・`dist/README.txt`（41・115・146・221・317・417 行）。
- `crates/log-capture-kit/tests/workspace_scan/mod.rs` — `sync_send_guard_test.rs` にある `is_production_source` と `inline_test_mod_lines` を移し、2 つの見張りで使う。832 行なので上限には届かない。

1000 行の上限に近いファイル（`runtime.rs` 891・`reload.rs` 847・`update/desk.rs` 839・`boot_config.rs` 811）は、どれも引数の置き換えが主で、足す行は 20 行以内に収める。新しいテストは上の新しいファイルへ書く。

テストの直し: 引数の型が変わるので、およそ 230 行を機械的に書き換える（`&root` を `&GhostHome::locate(&root)` にするなど）。期待する値は変えない。例外は 2 つ。`alert_tests.rs:131`・`:151` は、要件 7.1 が文を変える。`shiori_wiring_version_tests.rs:89`・`:131` は、`ghost_label` が「2 つ上」を見ることと呼び出しのつづりを固定しているので、入れ物を受け取る形に書き直す（返る名前 `dot_sakura` と、名前が取れないときの表示は変えない）。

## System Flows

### 選び方

```mermaid
graph TB
    Start[container folder]
    Inner{is the folder name ghost or shell}
    Read{read master descript}
    Folder{does master folder exist}
    Type{is type ghost}
    OldPlain[old place without record]
    OldSkip[old place with reason]
    NewPlace[new place]
    Start --> Inner
    Inner -->|yes| OldPlain
    Inner -->|no| Read
    Read -->|not found| Folder
    Folder -->|no| OldPlain
    Folder -->|yes| OldSkip
    Read -->|other error| NewPlace
    Read -->|read| Type
    Type -->|no| OldSkip
    Type -->|yes| NewPlace
```

- `master` がフォルダでなくファイルのときは、「フォルダが無い」に数える。
- 今までの置き場を選ぶときは、そこに `descript.txt` があるかを見ない。無ければ、この後の読みが今と同じ `StartPointMissing` を返す。
- 新しい置き場を使えるときだけ、今までの置き場の `descript.txt` の有無を見て「両方ある」を決める。

### 名前で除くフォルダ

渡されたフォルダの末尾の名前が `ghost` か `shell`（ASCII の大小は無視する）なら、新しい置き場を見ずに `Old` を返す。親のフォルダも、根の並びも調べない。目録の走査・起動の引数・`--ghost`・2 体目・切り替え・エイリアス・`--offline-dump` のどれにも、同じ `locate` で効く。

- 新しい置き場だけを持つゴーストには、この 2 つの名前を付けられない。作者向けの文書に書く。
- 今までの置き場を持つゴーストは、この名前でも今までどおり動く。
- `play-package` が `play\` の直下と `play\<名>\ghost\` の直下を走査するときも、同じ関数を使う。

### 起動 1 回の流れ

```mermaid
sequenceDiagram
    participant Entry as Boot entry
    participant Home as boot_home
    participant Pre as Pre boot steps
    participant Run as Runtime
    participant Seat as Seat
    Entry->>Home: ghost folder
    Home->>Home: choose once and record once
    Home-->>Entry: GhostHome
    Entry->>Pre: balloon memory and write check and placement
    Entry->>Run: ConfigInputs home
    Run-->>Seat: SeatGhost with same home
    Note over Run,Seat: fallback retry uses the same home
```

- 起動の入口では、書ける場所への写し（`prepare_ghost`）が済んだフォルダで選ぶ。
- `\![reload,shiori]` は席の `cfg` をそのまま使うので、選び直さず、記録も残さない。
- 起動するゴーストでない「既定のゴースト」のバルーンの記憶を読むとき（`resolve_balloon_or_last_resort`）は、記録を残さない `GhostHome::locate` を使う。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 使えれば新しい置き場 | GhostHome | `locate` | 選び方 |
| 1.2 | `descript.txt` か `type` が合わなければ今までの置き場 | GhostHome | `locate`・`SkipReason` | 選び方 |
| 1.3 | どちらも無ければ今と同じ失敗 | GhostHome・マウント | `MountError::StartPointMissing` | 選び方 |
| 1.4 | あるのに読めなければ移らない | GhostHome・マウント | `MountError::StartPointUnreadable` | 選び方 |
| 1.5 | ゴーストと劇に同じ選び方 | GhostHome | `locate` | 選び方 |
| 1.6 | 1 つの master を丸ごと使う | GhostHome | `master()` だけを渡す | — |
| 2.1 | 目録に載せる | 目録 | `scan_ghosts` | 名前で除くフォルダ |
| 2.2 | どの入口でも受け取る | 目録・boot_home・オフライン | `locate`・`has_descript` | 名前で除くフォルダ |
| 2.3 | 根がゴースト自身のとき | 目録 | `is_ghost_dir`（`holds_shared_shells` が使う） | — |
| 2.4 | 中の `ghost\`・`shell\` を断る | GhostHome | `locate` | 名前で除くフォルダ |
| 2.5 | シェルやバルーンだけのフォルダを載せない | GhostHome | `SkipReason::NotGhost`・`NoType` | 選び方 |
| 2.6 | 名前が `ghost`・`shell` なら新しい置き場を見ない | GhostHome | `locate` | 名前で除くフォルダ |
| 3.1 | SHIORI の読み込みと渡すフォルダ | マウント | `ShioriMount.dir` | 起動 1 回 |
| 3.2 | ファイルの探し方と `readme`・`readme.charset` | 席の利用者 | `SeatGhost::home` | — |
| 3.3 | 「ゴーストのフォルダ」は入れ物 | マウント・席の利用者 | `ShioriMount.ghost_root`・`root()` | — |
| 3.4 | 名前とフォルダの記録は入れ物から | マウント | `listed_ghost_name`・`ghost_label` | — |
| 3.5 | `descript.txt` の読み直し | 席の利用者（`reload.rs`） | `resolve_with_shell(home)` | — |
| 3.6 | 更新の対象 | 席の利用者（`update/desk.rs`） | `home.master()` | — |
| 3.7 | インストールと `accept` | 席の利用者（`install/`） | `master_install_keys(home)` | — |
| 3.8 | 動いている間は同じ master | ConfigInputs・SeatGhost | `home` | 起動 1 回 |
| 4.1 | 記憶は master の下 | マウント・記憶の根 | `profile_areka_root(home.master())` | — |
| 4.2 | 最上位のシェルの記憶 | 記憶の根 | `shell_memory_root(home)` | — |
| 4.3 | 起動の前後で同じ場所 | ConfigInputs | `home` | 起動 1 回 |
| 4.4 | 前の置き場の記憶に触れない | GhostHome | 移す処理を作らない | — |
| 5.1 | 両方あるときの警告 | boot_home | `MasterChoice::NewOverOld` | 起動 1 回 |
| 5.2 | 使わなかった理由の記録 | boot_home | `MasterChoice::OldSkippedNew` | 起動 1 回 |
| 5.3 | 起動 1 回に 1 件まで | boot_home | `boot_home` | 起動 1 回 |
| 5.4 | ダイアログを出さない | boot_home | `tracing` だけを使う | — |
| 6.1 | `master` が無ければ今と同じ | GhostHome | `MasterChoice::Old` | 選び方 |
| 6.2 | 今ある記憶の場所を変えない | 記憶の根 | `home.master()` | — |
| 6.3 | 偶然の `master` を採らない | GhostHome | `SkipReason` | 選び方 |
| 7.1 | 起動できないときの告知 | 文言 | `GHOST_SHAPE` | — |
| 7.2 | `--ghost` の記録 | 文言 | `ghost_option_not_ghost_dir` | — |
| 7.3 | 読もうとしたパスを示す | 文言 | `home.descript()` | — |
| 7.4 | `shiori` の値の記録 | 文言 | `resolve_with_shell` | — |
| 8.1 | 決まりを書いた独立した 1 枚 | 文書 | `doc/ghost-master-folder.md` | — |
| 8.2 | SSP との違い | 文書 | 同上 | — |
| 8.3 | 公開した後に移すとき | 文書 | 同上 | — |
| 8.4 | 追加ファイルの書庫 | 文書 | 同上 | — |
| 8.5 | 対応表 | 文書 | `compat-architecture.md` 8 章 | — |
| 8.6 | 利用者向けの行 | 文書 | `dist/README.txt`・`doc/freeshell.md` | — |
| 8.7 | 相対パスのずれと作者の道具 | 文書 | `doc/ghost-master-folder.md` | — |
| 9.1 | 12 通りの表 | テスト | `ghost_home_tests.rs` | — |
| 9.2 | 新しい置き場の席の動き | テスト | 下の Testing Strategy | — |
| 9.3 | 記憶の場所の一致 | テスト | `boot_home_memory_tests.rs` | — |
| 9.4 | 見分けの固定 | テスト | `ghost_home_tests.rs`・`catalog_master_tests.rs` | — |
| 9.5 | 今あるテストが通る | テスト | 期待する値を変えない | — |
| 9.6 | 残りが無いこと | 見張り | `master_dir_guard_test.rs` | — |
| 9.7 | 読めないときの固定 | テスト | `ghost_home_tests.rs` | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| GhostHome | areka-parsers | 入れ物・master・選んだ理由を 1 つの値にする | 1.1〜1.6, 2.4〜2.6, 6.1, 6.3 | `charset`・`kv` (P0) | Service |
| マウント | areka-parsers・areka-ghost | 選んだ master でゴーストを開き、入れ物のパスも渡す | 1.3, 1.4, 3.1, 3.3, 3.4, 7.4 | GhostHome (P0) | Service |
| 目録 | areka-ghost | 走査と、渡されたフォルダの見分け | 2.1〜2.3 | GhostHome (P0) | Service |
| boot_home | areka-session | 起動 1 回に 1 回選んで記録する | 5.1〜5.4 | GhostHome (P0) | Service |
| ConfigInputs・SeatGhost | areka-interface | 選んだ値を起動の始めから席まで運ぶ | 3.8, 4.3 | boot_home (P0) | State |
| 記憶の根 | areka-ghost・areka-session・areka-placement | 記憶の場所を master から作る | 4.1, 4.2, 4.4, 6.2 | GhostHome (P0) | Service |
| 席の利用者 | areka-session・areka | 説明書・アイコン・更新・読み直し・照合 | 3.2, 3.5〜3.7 | SeatGhost (P0) | — |
| 文言と文書 | areka-session・doc・dist | 受け取れるフォルダの形を伝える | 7.1〜7.4, 8.1〜8.7 | — | — |
| 見張り | log-capture-kit | 決まりを通らない箇所を見つける | 9.6 | `workspace_scan` (P0) | — |

### areka-parsers

#### GhostHome

| Field | Detail |
|---|---|
| Intent | 入れ物 1 つにつき、使う master を 1 つに決めた結果を表す |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 2.4, 2.5, 2.6, 6.1, 6.3 |

**Responsibilities & Constraints**
- 置き場の綴り `master`・`ghost\master` を書く本番の箇所は、このファイルだけにする。
- `root()` は、渡されたパスの末尾の区切り（`C:\emo2\`）を落として持つ。今の `config.rs` も上がるときに落とすので、`GhostPlace.root` のつづりが変わらない。
- 作った後は変わらない。欄は非公開で、中身を変える口は無い。
- 記録を出さない（目録からも呼ばれるため）。ただし `decode` は、化けた字の警告を今までどおり出す。

##### Service Interface
```rust
/// 入れ物と、そこで使うと決めた master の組。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostHome { /* root, master, choice */ }

impl GhostHome {
    /// 入れ物のフォルダから master を選ぶ。名前が `ghost`・`shell` のフォルダでは新しい置き場を見ない。
    pub fn locate(root: &Path) -> Self;

    pub fn root(&self) -> &Path;
    pub fn master(&self) -> &Path;
    /// `<master>/descript.txt`
    pub fn descript(&self) -> PathBuf;
    /// `descript()` がファイルとしてあるか（ゴーストかどうかの見分け）。
    pub fn has_descript(&self) -> bool;
    pub fn choice(&self) -> &MasterChoice;
    /// 使わなかったほうの置き場（記録用）。
    pub fn other_master(&self) -> PathBuf;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MasterChoice {
    /// 新しい置き場のフォルダが無い、または名前が `ghost`・`shell` なので見ない。
    Old,
    /// 新しい置き場のフォルダはあるが使えない。
    OldSkippedNew(SkipReason),
    New,
    /// 両方が使え、新しい置き場を採った。
    NewOverOld,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    NoDescript,
    NoType,
    /// `type` の値（記録に載せる綴りのまま）。
    NotGhost(String),
}
```
- Preconditions: 無い。フォルダが無くても `Old` を返す。
- Postconditions: `master()` は必ず `root()` の下の 2 つの置き場のどちらか。
- Invariants: 新しい置き場の `descript.txt` があるのに読めないときは `New` になる。`NewOverOld` にはしない（使えるとは言えないため）。失敗の記録には読もうとしたパスが出る。

判定の純粋な部分（非公開）:
```rust
enum NewPlace { NoFolder, NoDescript, NoType, NotGhost(String), Usable, Unreadable }
/// `folder_exists` は「無い」のときだけ呼ばれる。
fn judge_new_place(read: std::io::Result<Vec<u8>>, folder_exists: impl FnOnce() -> bool) -> NewPlace;
```

**Implementation Notes**
- `has_descript` は、どちらの置き場でも `is_file()` を使う。今の `is_ghost_dir` と同じ確かめ方なので、`descript.txt` という名前のフォルダや、調べられないファイルの扱いは今と変わらない。

#### マウント

- `resolve_with_shell(home: &GhostHome, default_encoding, shell) -> Result<MountModel, MountError>`、`read_ghost_names(home, default_encoding)`、`default_shell_folder(home, default_encoding)`。失敗の種類は変えず、パスは `home.descript()` になる。
- `ShioriMount.ghost_root: PathBuf` に入れ物のパスを入れる。`resolve_kanade_config`・`listed_ghost_name`・`resolve_ghost_place`・`ghost_label` がこれを使う。
- 問い合わせ元の印 `AskerId` は今までどおり `shiori.dir` の綴りから作る。

### areka-ghost

#### 目録

```rust
// catalog.rs（引数の型だけを替える）
pub fn is_ghost_dir(dir: &Path) -> bool;            // GhostHome::locate(dir).has_descript()
pub fn sakura_name(home: &GhostHome) -> Option<String>;
pub fn standard_balloon_keys(home: &GhostHome) -> StandardBalloonKeys;
pub fn tray_icon_keys(home: &GhostHome) -> TrayIconKeys;
pub fn master_install_keys(home: &GhostHome) -> MasterInstallKeys;
```
- `is_ghost_dir` の呼び手は今のまま 4 か所で、名前もシグネチャも変えない。
- `GhostEntry` に欄は足さない。目録の項目から起動するときは、起動の入口で選ぶ。

#### 起動への受け渡し

```rust
pub struct BootShell<'a> {
    pub name: Option<&'a str>,
    pub memory_root: Option<PathBuf>,
    /// 起動の前に決めた入れ物と master。`None` なら `GhostBootOptions.ghost_root` から選ぶ。
    pub home: Option<GhostHome>,
}
```
- 本番の 2 つの呼び手（`runtime_boot::boot_runtime` と `boot_ghost` の倒れ先）は、どちらも `shell_memory::boot_shell(world, home, shell)` で `BootShell` を作るので、`home` は必ず `Some` になる。`None` は、実行系だけを起こすテストのための道。

### areka-session

#### boot_home

| Field | Detail |
|---|---|
| Intent | 起動 1 回につき 1 回だけ選び、選んだ理由を 1 件まで記録する |
| Requirements | 5.1, 5.2, 5.3, 5.4 |

```rust
/// 起こすゴーストの入れ物と master を決め、記録が要れば 1 件残す。呼び手は `ConfigInputs` を組む 3 か所だけ。
pub(crate) fn boot_home(ghost_dir: &Path) -> GhostHome;
```

記録（`logging.md` の書式。欄にパスを分けて載せ、文に補間しない）:

| 選んだ結果 | レベル | `event` | 欄 |
|---|---|---|---|
| `NewOverOld` | `warn!` | `master_both_places` | `ghost_dir`・`used`・`unused` |
| `OldSkippedNew` | `info!` | `master_new_place_unused` | `ghost_dir`・`used`・`unused`・`reason`（`no_descript`／`no_type`／`not_ghost`）・`type`（`not_ghost` のときの値） |
| `Old`・`New` | — | — | 残さない |

呼ぶ位置:

| 入口 | 位置 |
|---|---|
| `resolve_boot_with` | 書ける場所への写しの後、バルーンを解く前 |
| `boot_into`（切り替え・`\![reload,ghost]`・更新の後・既定への戻し） | ほかの席で動いていないと分かった後、バルーンを解く前 |
| `boot_extra_seat_with`（2 体目・前回の並びの復元） | ゴーストのフォルダと分かった後、バルーンを解く前 |

- 切り替えに失敗して既定のゴーストを起こすのは、別のゴーストの起動なので、別に数える。
- ゴーストのフォルダと認められず、起動に進まないときは残さない。要件 7.2 の記録が代わりになる。

#### ConfigInputs・SeatGhost

```rust
// areka-interface
pub struct ConfigInputs { pub home: GhostHome, pub balloon_root: PathBuf }
// areka-runtime
pub struct RuntimeInputs { pub home: GhostHome, /* ほかの欄は今のまま */ }

// areka-interface
impl SeatGhost {
    pub fn home(&self) -> &GhostHome;
    pub fn ghost_dir(&self) -> &Path; // home().root()
}
```
- State model: 値は `boot_home` の 1 回で決まり、`ConfigInputs` → `RuntimeInputs` → `SeatGhost` の順に写しが渡る。席の `CurrentGhost.cfg` にも同じ値が残る。
- 実行系の起動に失敗した席も `SeatGhost.home` を持つので、説明書・アイコン・更新は選び直さずに動く。
- `GhostSession::for_test` は引数を変えず、中で `GhostHome::locate` を呼ぶ。

### 席の利用者

| 箇所 | 変えること |
|---|---|
| `readme/opener.rs` `runner_of` | `GhostPlace.master` を `home().master()` の絶対パスにする |
| `menu/readme_window.rs` `sources` | `ghost_descript` を `home().descript()` にする。説明書のファイルを探す所は変えない |
| `reactor/seat_icons.rs`・`icon_image.rs` | `icon_image::resolve` は `&GhostHome` を受け取り、`GhostPlace { master, root }` を作る。通知領域は席の `cfg.home` を渡す。探す順は変えない |
| `reactor/desk.rs`（メニューの一覧のアイコン・`popup-menu-redesign` が追加） | 起動していないゴーストも並ぶので、席の値は使えない。一覧の絵を解く所で `GhostHome::locate(dir)` を呼ぶ。`icon` の値も目録の走査で選んだ master から来るので、同じ選び方になる。見張りの許可表に 1 行足す |
| `update/desk.rs` | `Here` に `home` を持たせる。`target` は `descript.txt` のあるフォルダを引数で受ける |
| `reload.rs` `reload_names` | 席の `SeatGhost::home()` で読み、失敗の記録に `home.descript()` を出す |
| `shell_balloon_switch.rs` → `SwitchBuildRequest::Shell` | `ghost_root` の代わりに `home` を渡す |
| `areka-runtime` の `frame/switch.rs`（`set_shell_dir`） → `areka-runtime` の `shell_memory::layer_root` | `home` を渡す |
| `install/worker.rs` `ghost_facts` | 窓口の返事に付いた `home` で `master_install_keys` を呼ぶ |

### 文言と文書

| 要件 | 新しい文（案） |
|---|---|
| 7.1 | `置くもの: ghost\master\descript.txt か、type,ghost と書いた master\descript.txt を持つゴーストのフォルダ` |
| 7.2 | `--ghost のフォルダは、ghost\master にも master にも使える descript.txt を持たないので、いつもの選び方で起こします` |
| 7.4 | `shiori の値が master の外を指す: そのまま使う`（欄に `master` のパスを足す） |

`doc/ghost-master-folder.md` の章立て:
1. 2 つの置き場と探す順（条件の `type,ghost`、両方あるときに使われるほう、記録の見方）
2. master に置くもの（SHIORI の DLL・`descript.txt`・辞書・`profile\`）と記憶の場所
3. SSP でも動かすゴーストは `ghost\master` を使う・フォルダ名に `ghost`・`shell` を使わない
4. 公開した後に置き場を移すとき（古い置き場が残ること・`delete.txt`・引き継がれないもの・1 段ずれる相対パス）
5. 追加ファイルの書庫の作り方
6. 作者の道具（pasta の VS Code 拡張・`pasta_check`）が挙げている置き場

`doc/README.md` には「`ghost-master-folder.md` | ゴーストと劇の master フォルダの置き場の基準（探す順・条件・記憶・移すときの注意） | 今も効く」を、`freeshell.md` の行の下に足す。対応表の 2 行は「master フォルダの置き場（areka の拡張・ukadoc と SSP に無い）」と「両方の置き場があるとき・新しい置き場を使わなかったときの記録」とする。`dist/README.txt` の 6 行は今の行の中で書き足し、節は足さない。実装のときに説明の元がマニュアルへ移っていれば、そちらの同じ行を直す。

### 見張り

`master_dir_guard_test.rs` は、`areka-parsers`・`areka-ghost`・`areka-placement`・`areka-runtime`・`areka-session`・`areka` の本番のソースから、コメントとファイルの中のテストモジュールを除いて語を数え、許可表（ファイル・語・回数・理由）と比べる。表より多くても少なくても赤にする（`sync_send_guard_test.rs` と同じ形）。

| 見るもの | 語 | 許可表に載る見込みの箇所 |
|---|---|---|
| 置き場を直に組む | `join("ghost")`・`join("ghost/`・`join("master")` | `ghost_home.rs`、`catalog.rs` の 1 か所（根の `ghost\`） |
| 段数を数えて上がる | `.nth(2)`・`and_then(Path::parent)`・`parent()?.parent()` | `user_root.rs`・`cli/help.rs`（実行ファイルのフォルダ）、`install/destination.rs` の 3 か所・`install/procedure.rs`（入れ物から根へ） |
| 選び直す | `GhostHome::locate`・`boot_home(` | `boot_home(` は `ConfigInputs` を組む 3 か所。ほかは `ghost_home.rs`・`catalog.rs`・`runtime.rs`・`offline_dump/mod.rs`・`boot_home.rs`・相手の `sakura.name` を読む 2 か所・既定のゴーストの記憶を読む所・テスト用の入口 |

- 今の `is_production_source` は `test_support.rs` と `session_tests/mod.rs` を本番と数える（`areka-ghost/src/test_support.rs:113`・`areka-placement/src/test_support.rs:219`・`areka/src/session_tests/mod.rs:43`）。`sync_send_guard_test.rs` の数え方を変えないように、この 3 行は許可表に「テストの足場」として載せる。
- 行をまたぐ連鎖でも当たるように、`ghost` と `master` を別々の語にする。
- 走査語は `concat!` で割って書き、見張りのファイル自身に逐語で現れないようにする（今の見張りの決まり）。
- 「0 件だから緑」を避けるため、見本の文字列で当たりを確かめるテストと、許可表の各行に今も当たりがあることの確かめを置く。

## Error Handling

| 起きること | 扱い |
|---|---|
| 両方の置き場に `descript.txt` が無い | 今と同じ。目録に出さない・`StartPointMissing`（パスは今までの置き場） |
| 新しい置き場の `descript.txt` があるのに読めない | 今までの置き場が読めないときと同じ。目録は `catalog_descript_unreadable` の警告を出して除き、起動は `StartPointUnreadable`（パスは新しい置き場）で失敗する |
| 選んだ後、起動の途中で `descript.txt` が消えた | 選び直さず `StartPointMissing`。パスは選んだ置き場 |
| 入れ物の中の `ghost\`・`shell\` を渡された | 今と同じ断り方。`--ghost` は記録を残していつもの選び方へ、起動の引数は告知、`--offline-dump` は `offline_dump_ghost_unreadable` |
| `descript.txt` の字が化けた | `decode` の警告が出る。`type` を読めなければ `NoType` として今までの置き場へ移る |

## Testing Strategy

新しい置き場の足場は、入れ物の名前を `ghost`・`shell` 以外にする（今の `icon_image_tests.rs`・`seat_icons_tests.rs` は `tmp/ghost` を入れ物にしているので、そのままでは `master` を見ない）。どれも一時フォルダに足場を作る決定論のテストで、Linux でも Windows でも同じ結果になるようにする。

### Unit Tests
- `ghost_home_tests.rs`: 新しい置き場 4 状態 × 今までの置き場 3 状態の 12 通りを表で回し、`master()` と `choice()` を固定する（9.1）。`type` の値の大小・前後の空白・空の値も見る。
- `ghost_home_tests.rs`: `judge_new_place` に `PermissionDenied` を渡して `Unreadable` を確かめる。`master\descript.txt` をフォルダとして作り、今までの置き場に正しい `descript.txt` があっても `resolve_with_shell` が `StartPointUnreadable`（新しい置き場のパス）を返すことを確かめる（9.7。今の `resolve_tests.rs` と同じ手）。
- `ghost_home_tests.rs`: 両方の置き場の入れ物について、中の `ghost\` と `shell\` で `has_descript()` が偽になること。名前が `ghost`・`shell` でも、今までの置き場を持つゴーストは `Old` で使えること（9.4・要件 2.4・6.1）。
- `resolve_shell_tests.rs`: `ShioriMount.ghost_root` が両方の置き場で入れ物を指すこと。`config.rs` と `shiori_wiring.rs` のテストで、名前の無いゴーストの記録の名前と SHIORI の記録の `ghost` 欄が入れ物から決まること（要件 3.3・3.4）。

### Integration Tests
- `catalog_master_tests.rs`: 新しい置き場だけのゴーストが目録に載る。そのフォルダ自身を根にしても `shell\` を最上位の置き場にしない。`emo2-shell\master\` の形のフォルダを `--ghost` の隣に置いても載らない。書庫を `<根>\ghost\` へ直に展開した形の `<根>\ghost\ghost\` は載らない（9.4・要件 2.1・2.3・2.5）。
- `boot_home_memory_tests.rs`: 新しい置き場だけのゴーストで、`read_last_balloon`・`check_boot_dirs`・`load_restored_state`・実行系の Ghost の範囲・最上位のシェルの記憶のパスが、すべて同じ `master()` の下にある（9.3）。
- `boot_home_tests.rs`: `log-capture-kit` で記録を捕らえ、`NewOverOld` は warn 1 件、`OldSkippedNew` は warn 0 件・info 1 件を確かめる。倒れ先へ進む起動とバルーンで失敗する起動でも 1 件、目録を 2 回読んでも 0 件（要件 5.1〜5.3）。
- 席の動き: 新しい置き場だけのゴーストで、読み直しの名前・更新の `homeurl`・説明書の `charset`・アイコン・`accept` の照合が master から、説明書のファイルと書き先が入れ物から決まること。もう 1 つ、今までの置き場で起こした後に、値の違う `master\descript.txt`（`type,ghost`）を書き足し、どれも起動のときの値のままであること。後のほうは、席から選び直すと必ず赤になる。テストは今ある `reload_test_support.rs`・`update/desk_resolve_tests.rs`・`reactor/icon_image_tests.rs`・`menu/readme_window_tests.rs`・`install/worker_tests.rs` に足す（9.2・要件 3.8）。
- 切り替え: `ghost_switch_test_support.rs` の足場で、新しい置き場のゴーストへ切り替え、読み直し（`\![reload,ghost]`）で選び直すこと（9.2）。
- オフライン: `offline_dump_tests.rs` に、新しい置き場のゴーストを書き出せることと、中の `ghost\` を断ることを足す（要件 2.2・2.4）。

### 今までの動きの確かめ
- 触った 8 crate（`areka-parsers`・`areka-ghost`・`areka-placement`・`areka-runtime`・`areka-seriko`・`areka-session`・`areka`・`log-capture-kit`）の今あるテストを、期待する値を変えずに通す（9.5）。2 つの例は `cargo check --examples` で組めることを見る。
- `cargo test -p log-capture-kit` で見張りと文書の照合を通す（9.6・要件 8.1）。

## Windows で確かめること

この設計は Linux で書いたので、次は実装の最初のタスクで測る。どれも外れても部品の分け方は変わらない。

| 番号 | 確かめること | 仮の答え | 外れたときに直す所 |
|---|---|---|---|
| W1 | ほかのプロセスが独占で開いた `descript.txt`・読む権限の無い `descript.txt` を読んだときのエラーの種類 | `NotFound` でも `NotADirectory` でもない（共有違反と `PermissionDenied`） | `judge_new_place` の分岐 |
| W2 | `master` がファイルのとき `master\descript.txt` を読んだエラー | `NotFound`（パスが見つからない） | 同上 |
| W3 | 新しい置き場から SHIORI の DLL を読み込めるか | 読み込める。helper には絶対パスを 1 つ渡すだけで、`ghost\master` の綴りは見ない。`tests/ghost/shiori4_helper_e2e_test.rs` の足場を新しい置き場で組んで確かめる | `shiori_wiring.rs` の `helper_load_dir` の周り。DLL の側が置き場を決め打ちしていれば、作者向けの文書に書く |
| W4 | `Master`・`Ghost` など大小の違うフォルダ | 同じフォルダとして当たる | 直さず、文書に書く |

## Performance & Scalability

目録の走査で、`master` を持たないゴースト 1 体につき、失敗する open が 1 回とフォルダの有無の確かめが 1 回増える。今も 1 体ごとに `descript.txt` の読みと説明書・サムネイルの確かめをしているので、目標の値は置かない。メニューを開くたびに読む箇所（更新を選べるか）は、席の値を使うので増えない。

## 討議で決めたことと残る危険

2026-12-23 の設計の討議で、開発者が 4 件とも推奨案で承認した（1・2・3・5）。4 は、その後に `main` を取り込んで分かったこと。

1. **`ghost`・`shell` という名前**: 例外を設けず、どの入口でも新しい置き場を見ない。要件 2.1〜2.3 に除く条件を足した。
2. **引数の型**: 薄い入口を残さず `&GhostHome` に替える。テストのおよそ 230 行（見積もり）を機械的に直す。残せば 100 行ほどで済む見込みだが、動いている席から選び直す誤りをコンパイルで止められない。
3. **劇の配下の `master`（`play-package` への申し送り）**: 新しい置き場を持つ劇が、配下のゴーストを `master` という名前で置くと、起動のたびに `master_both_places` の警告が出る。使う master は正しい。`play-package` が、劇で警告を止めるかを決める。
4. **`ghost-uuid` との重なり**: 先に `main` に入った `ghost-uuid` の設計は、`catalog.rs` の `master_descript_keys` に入れ物のパスを渡す。こちらが後なら `ghost_uuid_keys` も `&GhostHome` を受ける形に直し、あちらが後ならその形に合わせる。
5. **調べる権限が無いとき**: 「あるのに読めない」に数え、起動を失敗させる。最上位に読めない `master` フォルダを持つ今までのゴーストは起動しなくなるが、読もうとしたパスが記録に出る。
