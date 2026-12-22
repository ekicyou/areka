# Design Document: freeshell-install

## Overview

**Purpose**: `install.txt` でフリーシェルと名乗る書庫を、根の最上位の `shell/<名>/` に入れ、どのゴーストからも名前で使えて、ネットワーク更新も届くようにする。

**立場**: フリーシェルは areka が定める仕様で、ukadoc にも SSP にも同じ仕組みは無い。書式の基準は、この spec で書く `doc/freeshell.md`。コードと文書が食い違ったら、文書のほうに合わせる。

**Users**: 利用者は書庫を投げ込んで使う。ゴーストの作者はシェルの写しを持たずに済む。シェルの作者はシェルだけを公開して更新を届けられる。

**Impact**: ゴーストのシェルの一覧が「エイリアス → ゴーストの中」の 2 段から、最上位を足した 3 段になる。最上位のシェルを使う間だけ、シェルの層の記憶の置き場がシェルのフォルダからゴーストの側へ移る。最上位の `shell/` が空のときの動きは変わらない。

### Goals
- 2 種類のフリーシェルの書庫を、今あるすべての入口から受け入れる。
- シェルを探す決まりを 1 か所に置き、起動・切り替え・読み直し・更新・フォルダを開く・メニューの全部で使う。
- 上書き・`refresh,1`・更新のどれでも、ゴーストの記憶とエイリアスのフォルダを壊さない。

### Non-Goals
- `requirements.md` の Boundary Context の「Out of scope」のとおり。特に、`install.txt` の無い書庫の見分け、`--dump-shell` での最上位の検索、フリーシェルの削除の画面は作らない。
- 更新のエンジン（`crates/areka-update`）と記憶の保存の仕組み（`crates/areka-sylphya`）は変えない。

## Boundary Commitments

### This Spec Owns
- フリーシェルの書式（`doc/freeshell.md`）。
- 根の最上位の `shell/`: 目録、根をまたぐ隠れ、入れる根、書ける根への写し。
- シェルを探す 3 段の決まり（`catalog_shells.rs` の `shells_for`・`find_shell`・`shell_tier`）。
- シェルの識別子と、最上位のシェルの記憶の置き場（`shell_id.rs`）。
- 書庫の種別 `InstallKind::FreeShell` と、その入れ先・断り・記録。
- 最上位のシェルが変わったときに、使っているゴーストの名前を残す記録。

### Out of Boundary
- `accept` の値がある `type,shell` と `type,supplement` の照合と入れ先。
- バルーンとゴーストの探し方・入れ方・更新の仕方。
- ゴースト・バルーン・劇の識別子（`ghost-material-metadata`）。
- 最上位のシェルからサーフェスを借りること（`composite-shell`）。
- 更新のイベントの順（`network-update-canon-order`）。

### Allowed Dependencies
- 依存の向きは今のまま: `areka-parsers` → `areka-ghost`・`areka-nar` → `areka-runtime` → `areka-session` → `areka`。`areka-nar` と `areka-ghost` は互いを知らない。
- クレートを足さない・外さない。`Cargo.toml` と `Cargo.lock` は変えない。
- 触らないファイル: `crates/areka-ghost/src/catalog_tests.rs`、`dist/README.txt`、同じウェーブのほかの spec が受け持つファイル（`requirements.md` の「同じウェーブ（C45）の約束」）。`catalog_tests.rs` が `ShellEntry` を全部の欄で組み立てているので、**`ShellEntry` に欄を足さない**。

### Revalidation Triggers
- `shells_for` の並び（ゴーストのシェルが先、最上位が後）か、隠し方が変わるとき。
- 識別子の決め方か、記憶のフォルダ名の作り方が変わるとき。後から変えると、利用者の記憶が読めなくなる。
- `InstallRoots` か `InstallKind` に口や種別が増えるとき（`install-package-type`）。
- エイリアスの検査（`vet_aliases`）の範囲が変わるとき。

## Architecture

### Existing Architecture Analysis
- 根の並び `BasewareRoots` は、エイリアスの層と根を持つ。シェルの一覧は `shells_for`、名前からエイリアスの先を引く口は `shell_alias_dir`。
- シェルを開く `resolve_with_shell` は絶対パスを受けるので、採寸・資産の組み立て・マウントは最上位のシェルでもそのまま動く。
- インストールは「読む → 照合 → 利用条件 → 根を尋ねる（`InstallRoots`）→ 配置の計画 → 組み立てて `rename`」の順で、失敗したら元へ戻す。
- シェルの層の記憶は、`boot_wired` と `GhostRuntime::set_shell_dir` の 2 か所が `<シェル>/profile/areka/` に決めている。
- 記憶の保存に失敗すると、areka は知らせて終了する（`write_failure.rs`）。そのため、記憶の置き場には必ず作れるフォルダ名を使う。

### Architecture Pattern & Boundary Map

今の部品を広げる。新しいファイルに分けるのは、シェルを探す決まりと識別子の 2 つと、それぞれを World へつなぐ小さな部品だけ。

```mermaid
graph TB
    subgraph nar [areka-nar]
        Manifest[manifest FreeShell]
        Plan[plan shell root]
    end
    subgraph ghost [areka-ghost]
        Shells[catalog_shells three tiers]
        Roots[catalog_roots stores and aliases]
        ShellId[shell_id identity and memory root]
        Runtime[runtime shell layer]
    end
    subgraph runtime [areka-runtime]
        Resolve[shell_balloon_resolve by name]
    end
    subgraph session [areka-session]
        Boot[boot_resolve]
        Switch[shell_balloon_switch and reload]
        Opener[readme opener]
        Memory[shell_memory]
        UserRoot[user_root copy]
    end
    subgraph app [areka]
        Install[install]
        Update[update]
        Menu[menu shell_frame]
        Users[shared_shell_users]
    end
    Manifest --> Plan
    Shells --> Roots
    ShellId --> Shells
    Resolve --> Shells
    Boot --> Shells
    Switch --> Resolve
    Opener --> Resolve
    Memory --> ShellId
    Memory --> Runtime
    Install --> Plan
    Install --> Shells
    Install --> UserRoot
    Update --> Shells
    Update --> UserRoot
    Menu --> Shells
    Install --> Users
    Update --> Users
```

**決めたこと**:

| 事柄 | 決めたこと | 理由 |
|---|---|---|
| 探す決まりの置き場 | `shells_for` の 1 つ。フォルダ名で引く `find_shell` も、同じ段の組み立てを使う | 段の順と隠し方が、呼ぶ場所によって食い違わない |
| 段の見分け | フォルダのパスから `shell_tier` で決める。「ゴーストの中」でも「そのゴーストのエイリアス」でもないものは、すべて最上位として扱う | 使っている途中で根を並びから外されても、シェルのフォルダには書かない |
| 書庫の種別 | `InstallKind::FreeShell { declared }`。`accept` の無い `type,shell` も読み取りの段でこれに寄せる | 後ろの段は 1 つの種別を見ればよい。直し漏れはビルドで見つかる |
| 記憶の置き場 | 根の並びを持つ `areka-session` が決めて、`areka-ghost` の実行系へ渡す | 実行系は根の並びを知らない |
| 切り替えの記憶 | 今のまま、フォルダ名を `areka.last.shell` に書く | 新しい鍵が要らない |

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| アプリ | Rust（今のワークスペース） | 全部 | 新しい依存は無い |
| 保存 | `sylphya.sqlite`（今のまま） | 最上位のシェルの記憶 | 置き場のフォルダだけが変わる |

## File Structure Plan

### New Files
```
crates/areka-ghost/src/
├── catalog_shells.rs              # シェルを探す 3 段・段の見分け・根をまたぐ最上位の一覧
├── catalog_shells_tests.rs        # 探す順・隠し方・根の順・エイリアスの検査
├── shell_id.rs                    # 識別子・記憶のフォルダ名・記憶の置き場・かぶり
└── shell_id_tests.rs
crates/areka-nar/src/
└── freeshell_tests.rs             # 種別・計画・同梱のバルーン・上書きと巻き戻し
crates/areka-runtime/src/
└── shared_shell_resolve_tests.rs  # 段ごとの名前の照合・random・lastinstalled
crates/areka-session/src/
├── shell_memory.rs                # World から記憶の置き場を決め、使い始めを記録する
├── shell_memory_tests.rs
└── shared_shell_boot_tests.rs     # 起動・読み直し・フォルダを開く
crates/areka/src/
├── shared_shell_users.rs          # 変わった最上位のシェルを使っている席の記録
├── shared_shell_users_tests.rs
├── install/freeshell_tests.rs     # 判断・入れ先・写し・隠れの記録・控え
├── update/shared_shell_tests.rs   # 対象・写し・席の記録
└── session_tests/shared_shell_memory_tests.rs  # 起動と切り替えの記憶・入れ直しと更新の後
doc/freeshell.md                   # 作者向けの文書
```

### Modified Files

| ファイル | 変えること |
|---|---|
| `crates/areka-nar/src/manifest.rs` | `InstallKind::FreeShell`・`parse_kind`・使わない `accept` の警告・同梱を読む種別に足す |
| `crates/areka-nar/src/{plan,install,error}.rs` | 最上位の `shell/` への配置・`InstallRoots::shell_root`・警告の変種・断りの変種 `ReservedDirectory`・`MissingShellDescript` |
| `crates/areka-ghost/src/catalog.rs` | `BasewareRoot::shell_store`。1 つのシェルを読む中身を「項目と `menu,hidden` か」を返す形に分ける |
| `crates/areka-ghost/src/catalog_roots.rs` | `StoreKind::Shell`・`install_root`・`survey`・`vet_aliases`・`overlaps_alias`。シェルの一覧を `catalog_shells.rs` へ移し、同じ名前で出し直す |
| `crates/areka-ghost/src/{runtime,runtime_gate,lib}.rs` | 記憶の置き場を外から受ける |
| `crates/areka-runtime/src/shell_balloon_resolve.rs` | `SkinCandidate::shared`・段ごとの照合・`random`・`lastinstalled` |
| `crates/areka-session/src/boot_resolve.rs` | `decide_boot_shell` を `find_shell` に替える。`running_shell_field` は探し直さず、今のシェルのフォルダから作る |
| `crates/areka-session/src/{shell_balloon_switch,reload,ghost_session_runtime}.rs` | 組み立ての依頼と読み直しの先 |
| `crates/areka-session/src/{hooks,ghost_session,ghost_session_handle,runtime_boot}.rs` | 記憶の置き場を渡す |
| `crates/areka-session/src/readme/opener.rs` | 自前の照合 `skin_by_name` を消し、`find_by_name_or_folder` を呼ぶ |
| `crates/areka-session/src/boot_config.rs`・`roots/{user_root,report}.rs` | `StoreKind::Shell` の腕・識別子のかぶりの記録。ゴーストを引数で直に渡した起動でも、最上位のシェルの隠れとかぶりは記録する |
| `crates/areka-session/src/{ghost_switch_boot,ghost_switch_between}.rs` | 今のシェルをフォルダで持ち回る（5.5） |
| `crates/areka-session/src/readme.rs` | テストから使う名前の出し直し |
| `crates/areka/src/install/{judge,destination,procedure,worker,desk}.rs` | 断り（`failure_word` に `ReservedDirectory` → `unsupported`、`MissingShellDescript` → `invalid type`）・入れる根・隠れの記録・控え |
| `crates/areka/src/update/{desk,worker,procedure}.rs` | エイリアスとの重なり・写し・変わったシェルの知らせ |
| `crates/areka/src/install/startup.rs`・`crates/areka/src/update/mod.rs` | 入れた最上位のシェルのフォルダを持つ欄・印の説明文 |
| `crates/sample-ghost-kit/examples/fold-samples.rs` | 新しい種別の置き場の写像 |
| `crates/areka/src/roots/edit.rs` | 空の置き場の判断・変更のときのかぶりの記録 |
| `doc/COMPAT_ARCHITECTURE.md`・`doc/ukadoc-coverage/ledger/{assets,shiori,sakura-script}.toml` | 要件 11.4・11.6 と、シェルの探し方・失敗の知らせを書いた既存の項目 |
| `.kiro/specs/user-manual-book/brief.md` | 利用者向けの説明の中身を渡す節 |

- `crates/areka/src/file_drop.rs`・`crates/areka/src/install/terms.rs` は変えない。
- `crates/areka/src/menu/shell_frame.rs` は `shells_for` の並びをそのまま出すので、最上位のシェルが後ろに並ぶ。印は、フォルダ名と、最上位かどうかの両方が今のシェルと合う項目にだけ付ける。`shell_balloon_switch.rs` の `random` と `OnShellChanging` の Reference1 も、同じ 2 つで今のシェルを見分ける。
- 今のテストのうち、`accept` の無い `type,shell` をゴーストへ入れる `areka-nar` の材料 7 か所には `accept` の行を足す（`install_commit`・`lib_skip`・`lib_vocabulary`・`manifest_companion`・`plan_roots`・`plan`・`manifest` の各 `*_tests.rs`）。`SkinCandidate` を組み立てるテストには `shared: false` を足す。`plan_roots_tests.rs` の偽の `InstallRoots` には `shell_root` を足す。
- 1,000 行の上限: `runtime.rs`（880 行）へ足すのは数行に抑える。`worker_tests.rs`（974 行）などの長いテストのファイルには足さず、上の新しいファイルに書く。

## System Flows

### シェルを探す

```mermaid
flowchart TD
    A[ghost folder and roots] --> B[alias tier]
    B --> C[ghost tier]
    C --> D[sort alias and ghost by folder name]
    D --> E[shared tier in root order]
    E --> F{same folder name already taken}
    F -- yes --> G[record as hidden]
    F -- no --> H[append to list]
    H --> I{menu hidden and caller excludes it}
    I -- yes --> J[keep the name but drop the entry]
    I -- no --> K[listed]
```

- 名前で指されたときは、一覧を「エイリアスとゴーストの中」と「最上位」に分け、前から順に `name`、フォルダ名で照合する。
- フォルダ名で指されたとき（起動の記憶・メニュー）は、一覧に同じフォルダ名は 1 つしか無いので、そのまま引く。

### 書庫を入れる

```mermaid
sequenceDiagram
    participant P as procedure
    participant J as judge
    participant D as destination
    participant N as areka-nar
    participant W as World side
    P->>N: open
    N-->>P: FreeShell manifest
    P->>J: judge_accept
    J-->>P: accepted without target ghost
    P->>J: alias_target_refused
    J-->>P: overlaps an alias or not
    P->>P: terms
    P->>N: install
    N->>D: shell_root
    D->>D: copy bundled shell to the user root
    D-->>N: root
    N-->>P: shell and companion balloons
    P->>W: record last installed and current users
    P->>P: OnInstallCompleteEx
```

- 照合は今のゴーストを見ない。そのため、ゴーストがエイリアスから動いていても、起動の前でも通る。
- 入れ先がエイリアスのフォルダと重なるときは、書く前に `OnInstallFailure`（`unsupported`）で断る。今の「宛先がエイリアス」の断りと同じ道を通る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1, 1.2 | 2 種類の受け入れ | Manifest, Plan | `InstallKind::FreeShell`・書庫を入れる |
| 1.3 | `type,freeshell` の `accept` を使わない | Manifest | `ManifestWarning::AcceptIgnoredForFreeShell` |
| 1.4, 1.5 | `accept` のあるシェル・サプリメントは今のまま | Judge | `judge_accept`（変えない） |
| 1.6 | 今のゴーストに関わらず入る | Judge | `alias_target_refused` |
| 1.7 | `directory,master` を断る | Manifest, Judge | `RefuseReason::ReservedDirectory` |
| 1.8 | `descript.txt` が無ければ断る | Manifest, Judge | `RefuseReason::MissingShellDescript` |
| 2.1, 2.2 | `install.txt` の無い書庫は今のまま | 変えない | テストで固定する |
| 3.1 | 入れる根 | SharedStore, Destination | `install_root(StoreKind::Shell)` |
| 3.2, 3.4 | 上書き・`refresh`・巻き戻し・名前の違いの警告 | Plan, InstallWorker | 今の組み立てと確定・`shared_shell_name_changed` |
| 3.3 | 書ける根への写し | UserRootCopy, Destination | `copy_for_write(StoreKind::Shell)` |
| 3.5, 3.6 | イベントと利用条件 | Procedure | `ElementKind::Shell`・今の手続き |
| 3.7 | 同梱のバルーン | Plan, Destination | `shared_companion_overlap` |
| 3.8 | `lastinstalled` | SkinResolve, InstallDesk | `InstalledSkin` |
| 3.9 | 隠れの記録 | InstallWorker | `installed_shell_hidden` |
| 4.1, 4.3 | 探す順・根の順 | ShellTiers | `shells_for` |
| 4.2 | 段ごとの照合 | SkinResolve | `find_by_name_or_folder` |
| 4.4 | 切り替えの手順 | SkinSwitch | 今の切り替え |
| 4.5 | メニュー | ShellTiers | `shells_for(.., false)` |
| 4.6 | `random` | SkinResolve | `pick_random` |
| 4.7 | フォルダを開く | Opener | `find_by_name_or_folder` |
| 4.8 | 一時の置き場を除く | ShellTiers | `shells_for` |
| 4.9 | 空なら今までどおり | ShellTiers, BootShell | 今のテストを残す |
| 4.10 | 空の置き場の警告 | RootsEdit | `decide_add` |
| 4.11 | ゴーストの中の同じ名前のフォルダが隠す | ShellTiers | `shells_for`・`find_shell` |
| 5.1, 5.2, 5.3 | 起動のシェル | BootShell | `decide_boot_shell` |
| 5.4 | 外を指す名前 | ShellTiers | `find_shell` は一覧の項目だけを返す |
| 5.5 | 読み直し | BootShell, SkinReload | `running_shell_dir` |
| 6.1, 6.2, 6.4, 6.7 | 更新の対象と手順 | UpdateDesk | `resolve`・今の手続き |
| 6.3 | 更新の前の写し | UpdateWorker | `prepare_target` |
| 6.5 | 頼んだゴーストの読み直し | UpdateDesk | 今の読み直し |
| 6.6 | ほかのゴーストの記録 | SharedShellUsers, SkinReload | `log_shared_shell_users` |
| 7.1, 7.2, 7.3, 7.4, 7.5 | 記憶の置き場 | ShellIdentity, ShellMemory, GhostRuntime | `shell_memory_root`・`BootShell` |
| 7.6 | 記憶のフォルダ名 | ShellIdentity | `memory_folder` |
| 8.1 | 識別子の決め方 | ShellIdentity | `shell_id` |
| 8.2 | 使い始めの記録 | ShellMemory | `shared_shell_in_use` |
| 8.3 | かぶり | ShellIdentity, RootsReport | `shell_id_clashes` |
| 8.4 | 指す名前 | SkinResolve, BootShell | 識別子で引く口を作らない |
| 8.5 | 識別子の変化 | GhostRuntime | 置き場が変われば付け替え、前の物は残す |
| 9.1 | エイリアスの検査 | SharedStore | `vet_aliases` |
| 9.2 | エイリアスへ書かない | Judge, UpdateDesk | `overlaps_alias` |
| 10.1, 10.2, 10.3 | 記録 | 各部品 | Monitoring の表 |
| 11.1, 11.2, 11.3, 11.5 | 作者向けの文書 | Documents | `doc/freeshell.md` |
| 11.4, 11.6 | 対応表と台帳 | Documents | 3 行の直しと 1 行の追加・4 項目 |
| 12.1〜12.6 | 確かめ | Testing Strategy | 下の節 |

12.1・12.2・12.3・12.4・12.5 は決定論のテスト、12.6 は実機の確かめで満たす。

## Components and Interfaces

| Component | Layer / File | Intent | Req Coverage |
|---|---|---|---|
| Manifest・Plan | `areka-nar` `manifest.rs`・`plan.rs` | 書庫を見分け、配置を組む | 1.1〜1.3, 1.7, 1.8, 3.2, 3.4, 3.7 |
| SharedStore | `areka-ghost` `catalog_roots.rs`・`catalog.rs` | 最上位の `shell/` の置き場・入れる根・エイリアスとの重なり | 3.1, 9.1, 9.2 |
| ShellTiers | `areka-ghost` `catalog_shells.rs` | シェルを探す決まり | 4.1, 4.3, 4.5, 4.8, 4.9, 4.11, 5.4 |
| ShellIdentity | `areka-ghost` `shell_id.rs` | 識別子と記憶の置き場 | 7.1〜7.6, 8.1, 8.3 |
| GhostRuntime | `areka-ghost` `runtime.rs`・`runtime_gate.rs` | 渡された置き場へ層を向ける | 7.1, 7.2, 8.5 |
| SkinResolve | `areka-runtime` `shell_balloon_resolve.rs` | 名前の照合 | 3.8, 4.2, 4.6, 4.7 |
| BootShell | `areka-session` `boot_resolve.rs` | 起動と読み直しのシェル | 5.1〜5.5 |
| SkinSwitch・SkinReload | `areka-session` `shell_balloon_switch.rs`・`reload.rs` | 切り替えと読み直し | 4.4, 5.5, 6.6 |
| Opener | `areka-session` `readme/opener.rs` | フォルダを開く | 4.7 |
| ShellMemory | `areka-session` `shell_memory.rs` | 置き場の決定と使い始めの記録 | 7.2, 8.2, 10.2 |
| UserRootCopy・RootsReport | `areka-session` `roots/user_root.rs`・`roots/report.rs`・`boot_config.rs` | 写し・かぶりの記録 | 3.3, 6.3, 8.3 |
| Judge・Destination・Procedure・InstallWorker・InstallDesk | `areka` `install/` の同名のファイル | 入れる手続き | 1.4〜1.6, 3.1, 3.3, 3.5〜3.9, 9.2, 10.1 |
| UpdateDesk・UpdateWorker | `areka` `update/desk.rs`・`worker.rs`・`procedure.rs` | 更新 | 6.1〜6.7, 9.2 |
| SharedShellUsers | `areka` `shared_shell_users.rs` | 使っているゴーストの記録 | 6.6 |
| RootsEdit | `areka` `roots/edit.rs` | 置き場を足す判断 | 4.10, 8.3 |
| Documents | `doc/` | 文書・対応表・台帳 | 11.1〜11.6 |

### areka-nar

#### Manifest・Plan

```rust
pub enum InstallKind {
    Ghost,
    Shell,
    Supplement,
    Balloon,
    /// どのゴーストにも属さないシェル。`declared` は `type,freeshell` と書かれていたか
    /// （偽なら `accept` の無い `type,shell`）。
    FreeShell { declared: bool },
}

pub trait InstallRoots {
    fn ghost_root(&self, folder: &str) -> PathBuf;
    fn balloon_root(&self, folder: &str) -> PathBuf;
    /// フリーシェルの本体の `directory` に対して。
    fn shell_root(&self, folder: &str) -> PathBuf;
}
```

- `type,shell` で `accept` が無いか空なら `FreeShell { declared: false }`、`type,freeshell` なら `FreeShell { declared: true }`。これで `InstallKind::Shell` は必ず `accept` を持つ。
- `type,freeshell` に `accept` の値があるときは、`InstallManifest::accept` を `None` にし、警告 `AcceptIgnoredForFreeShell { value }` を 1 件足す。警告は今の `install` が記録する。
- `FreeShell` の `directory` が `master`（ASCII の大文字と小文字は区別しない）なら、`parse_manifest` が `RefuseReason::ReservedDirectory { value }` で断る。読み取りの段なので、どの入口でも 1 バイトも書かない。`failure_word` は `unsupported` に写す。
- `FreeShell` で、書庫の最上位に `descript.txt`（ASCII の大文字と小文字は区別しない）が無ければ、書庫を開く段で `RefuseReason::MissingShellDescript` で断る。`failure_word` は、最上位に `install.txt` が無いときと同じ `invalid type`。`accept` のある `type,shell` は調べず、今のまま入れる。
- 本体の宛先は `shell_root(directory)/shell/<directory>/`。`ElementKind` は `Shell` のまま、`target_ghost` は `None`。こうすると、イベントの識別子は今の変換のままで `shell` になる。
- 同梱のバルーンの宛先は `<本体の根>/balloon/<名>/`。本体と同じ根なので、作業フォルダと巻き戻しは今の 1 つで足りる。本体の宛先の外に在るので、入れ子の扱い（`within_body`・`carve_out`）は使わない。
- 最上位の `install.txt` は今のシェルと同じく一緒に置く。識別子の 2 段目が読む。

### areka-ghost

#### ShellTiers

```rust
/// シェルの見つかった段。
pub enum ShellTier { Alias, Ghost, Shared }

/// 最上位のシェル 1 つと、それを持つ根。
pub struct SharedShell { pub entry: ShellEntry, pub root: PathBuf }

/// 並びは、エイリアスとゴーストの中（フォルダ名の順）→ 最上位（根の順・根の中はフォルダ名の順）。
pub fn shells_for(roots: &BasewareRoots, ghost_dir: &Path, include_hidden: bool) -> GhostShells;

/// フォルダ名（`same_folder_name`）で 1 つ引く。`menu,hidden` も引ける。
pub fn find_shell(roots: &BasewareRoots, ghost_dir: &Path, folder: &str) -> Option<ShellEntry>;

/// ゴーストの中でも、このゴーストのエイリアスでもないフォルダは `Shared`。
pub fn shell_tier(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> ShellTier;

/// 最上位のシェルをフォルダ名で 1 つ引く（見えている物だけ）。
pub fn find_shared_shell(roots: &BasewareRoots, folder: &str) -> Option<SharedShell>;
```

- `shells_for` は、呼び手が `menu,hidden` を除くときも、隠しシェルのフォルダ名を先に取る。除くのは最後。
- 最上位の走査から、一時の置き場と、`catalog::is_ghost_dir` が真の根を除く。後ろは、ゴーストのフォルダそのものが根として足された場合で、その `shell/` は最上位の `shell/` ではない。この除き方は `shells_for`・`find_shared_shell`・`install_root(Shell)`・`survey` で同じ関数を使う。
- ゴーストの中の `shell/` の直下のフォルダは、`descript.txt` が無くても名前を先に取り、同じ名前の最上位のシェルを隠す。一覧には出さない。`find_shell` も、そこで止まって `None` を返す。起動の初回と、記憶した名前で引く 2 回目以降が同じ答えになる。
- 根をまたぐ隠れは `Survey::hidden`（`StoreKind::Shell`）に、前の段が隠した最上位のシェルは `GhostShells::hidden` に入れる。`survey` の `shell_hidden` は、今の記録の意味を保つため、エイリアスが隠したものに限る。
- `find_shell` は `shells_for` と同じ段の組み立てを前の段から順に使い、見つかった段で止める。ゴーストの中で見つかれば、最上位のシェルの `descript.txt` は読まない。記憶の値をパスとしてつながないので、`..`・区切り・絶対パスはどれにも当たらない。
- `shell_alias_dir` は消し、呼び手を `find_shell` へ移す。
- シェルが数百あると、一覧を作るたびに同じ数の `descript.txt` を読む。メニューのバルーンの一覧と同じ作りなので、控えは持たない。実機の確かめで遅ければ見直す。

#### SharedStore

```rust
impl BasewareRoot {
    /// `<根>/shell`
    pub fn shell_store(&self) -> PathBuf;
}
pub enum StoreKind { Ghost, Balloon, Shell }

/// `dir` が、どれかのエイリアスのフォルダと同じ・その下・その上か（実体のパスの比べ）。
pub fn overlaps_alias(roots: &BasewareRoots, dir: &Path) -> bool;
```

- `install_root(Shell)` は、見えている最上位のシェルの根、無ければ見つかるいちばん上の根を答える。ゴーストのフォルダそのものの根は選ばない。選ぶと、`directory` が `master` の書庫がそのゴーストの `shell/master` を上書きする。
- `vet_aliases` の調べる相手に、一時の置き場を除く根の `shell/` そのものと、その直下のフォルダを、今と同じく実体のパス（`real_dir`）で足す。直下も調べるのは、`<根>/shell/<名>` がエイリアスのフォルダを指すジャンクションのとき、更新のエンジンが実体をたどって書くため。理由は今と同じ `inside_root` になる。
- `overlaps_alias` も両方を `real_dir` で比べる。まだ無いフォルダは、在る所までの実体のパスに残りの名前を継いで比べる。
- `vet_aliases` は起動のときに 1 回だけ働く。走っている途中で足された根がエイリアスのフォルダを含むことがあるので、書く直前の `overlaps_alias` を別に持つ。

#### ShellIdentity

```rust
pub enum ShellIdSource { Descript, Install, Folder }
pub struct ShellId { pub value: String, pub source: ShellIdSource }

/// `descript.txt` の `id` → `install.txt` の `directory` → フォルダ名。空の値は無いのと同じ。
pub fn shell_id(shell_dir: &Path) -> ShellId;

/// シェルの層の記憶の置き場。
pub fn shell_memory_root(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> PathBuf;

/// 同じ識別子を持つ、見えている最上位のシェルの組（識別子と 2 つのフォルダ）。
pub fn shell_id_clashes(roots: &BasewareRoots) -> Vec<ShellIdClash>;
```

- 置き場は、段が `Shared` なら `<ゴースト>/ghost/master/profile/areka/shell/<記憶のフォルダ名>/`、ほかは今の `<シェル>/profile/areka/`。
- **記憶のフォルダ名**（`memory_folder`・非公開）: 識別子を `fold_key` で大文字にそろえ、英数字・`-`・`_` と、制御文字でない ASCII 以外の字は残し、ほかの字を UTF-8 のバイトごとに `%XX` に替え、頭に `id-` を付ける。
  - 区切り・`..`・`:`・末尾の `.` と空白は、すべて `%XX` になる。`CON` などの予約の名前は、頭の `id-` で避ける。
  - 替えた後が 64 字（UTF-16）を超えるときだけ、先頭 40 字・`~`・そろえた識別子全体の FNV-1a 64 bit（16 進 16 桁）にする。`~` は替えた後の名前に現れないので、短い識別子とはぶつからない。長い識別子どうしがハッシュで偶然ぶつかる余地は残る。
- かぶりは `fold_key` で比べる。書ける根の写しに隠れた元のシェルは、見えていないので数えない。

#### GhostRuntime

```rust
/// 起こすシェルと、その層の記憶の置き場。
#[derive(Default)]
pub struct BootShell<'a> {
    pub name: Option<&'a str>,
    /// `None` なら `<シェル>/profile/areka/`。
    pub memory_root: Option<PathBuf>,
}
// boot_with_gate の `shell: Option<&str>` を `shell: BootShell<'_>` に替える。boot_with_balloon の形は変えない。

pub fn set_shell_dir(&mut self, dir: PathBuf, memory_root: PathBuf);
```

- `set_shell_dir` は、**置き場**が今と違うときだけ層を付け替える。今はフォルダどうしを比べているが、更新で識別子だけが変わる場合を拾えない。実行系に今の置き場の欄を 1 つ足す。
- 付け替えは今と同じで、前の置き場のファイルには触らない。
- 起こす前に置き場を渡す。起こした後で付け替えると、その前にシェルのフォルダの古い記憶（`sylphya.toml`）を読んで `sylphya.sqlite` を作ってしまう。

### areka-runtime

#### SkinResolve

```rust
pub struct SkinCandidate {
    pub dir: PathBuf,
    pub folder: String,
    pub name: Option<String>,
    pub hidden: bool,
    /// 最上位のシェルか（バルーンは常に偽）。
    pub shared: bool,
}

/// 最後に入れたもの。`shared` は最上位へ入れたシェルか。
pub struct InstalledSkin { pub folder: String, pub shared: bool }

pub fn installed_for(world: &World, kind: SkinKind, ghost_dir: &Path)
    -> Result<InstalledSkin, NotFoundReason>;
```

- `find_by_name_or_folder` は、`shared` が偽の候補の `name` → フォルダ名、次に真の候補の `name` → フォルダ名の順に照合する。`opener.rs` もこれを呼ぶ。
- `random` は `shared` の候補を除く。今のシェルが最上位のシェルで、ほかに候補が無ければ、今のシェルを返す（今の決まりのまま）。
- 控え `LastInstalledShell` の `ghost_folder: None` を「最上位へ入れた」の意味に使う。`accept` のあるシェルは必ず宛先のゴーストを持つので、ぶつからない。このとき `installed_for` は今のゴーストを見ずに答える。
- `lastinstalled` は、フォルダ名と `shared` の両方が合う候補だけを相手にする。フォルダ名だけが合うときは `NotFoundReason::LastInstalledHidden` を返し、今の記録 `skin_switch_unknown` の `reason` に出す。

### areka-session

#### BootShell・SkinReload

```rust
pub(crate) fn decide_boot_shell(roots: Option<&BasewareRoots>, ghost_dir: &Path) -> Option<String>;
/// 今のシェルが最上位のときだけ、最上位の中で同じフォルダ名を探し直した先。ほかは `running` のまま。
pub(crate) fn running_shell_dir(roots: Option<&BasewareRoots>, ghost_dir: &Path, running: &Path) -> PathBuf;
pub(crate) fn running_shell_field(roots: Option<&BasewareRoots>, ghost_dir: &Path, running: Option<PathBuf>) -> Option<String>;
```

- `decide_boot_shell`: 記憶の名前を `find_shell` で引く。ゴーストの中のシェルは今と同じくフォルダ名、ほかは絶対パスを返す。見つからなければ今の警告 `boot_shell_missing` を残し、既定へ進む。
- 既定のシェルの名前も同じに引く。ゴーストの中に `descript.txt` の無い同じ名前のフォルダが在れば `find_shell` は `None` を返すので、今までどおり既定のシェルの道を通る。
- `\![reload,shiori]` は窓を残して実行系だけを組み直すので、探し直さず、今のシェルのフォルダをそのまま渡す。探し直すと、見えているシェルと、記憶・更新の対象が食い違う。
- ほかの読み直しは `running_shell_dir` を通す。最上位のシェルは `find_shared_shell` だけで探し直すので、ゴーストの中の同じ名前のシェルには替わらない。配布物のフォルダのシェルが書ける根へ写された後は、`\![reload,shell]` でも写しのほうを読む。
- 次の起動は `decide_boot_shell` を通るので、要件 4.1 の順に探し直す。
- 切り替えの組み立ての依頼は、候補の `dir` から作る。ゴーストの中のシェルはフォルダ名、ほかは絶対パス。

#### ShellMemory

```rust
/// 記憶の置き場を決める。最上位のシェルなら `shared_shell_in_use` を 1 件残す。
pub(crate) fn layer_root(world: &World, ghost_dir: &Path, shell_dir: &Path) -> PathBuf;
/// 起動の入口へ渡す組。名前が絶対パスのときだけ置き場を決める。
pub(crate) fn boot_shell<'a>(world: &World, ghost_root: &Path, shell: Option<&'a str>) -> BootShell<'a>;
```

- `BootContext` が無いときは、空の根の並びとして扱う。ゴーストの中のシェルは今の置き場、ほかはゴーストの側になる。
- 呼ぶ所は 3 つ: `runtime_boot.rs` の `boot_runtime`（起動と実行系の組み直し）、`ghost_session.rs` の倒れ先の起動、`hooks.rs` の `set_shell_dir`（切り替えと読み直し）。倒れ先は `boot_with_gate` を門なしで呼ぶ形に替える。

#### UserRootCopy・RootsReport

- `store_of` と `kind_name` に `Shell` の腕を足す。ゴーストの中のシェルは親のフォルダが `<根>/shell` でないので、今の判断のままで写らない。
- 写しに失敗したときの動きはバルーンと同じで、`user_data_copy_failed` を残して元のフォルダを使う。
- 識別子のかぶりは、起動の目録の記録、置き場の変更の記録、フリーシェルを入れた後の 3 つの時点で調べ、組ごとに警告を 1 件残す。

### areka

#### Judge・Destination・InstallWorker・InstallDesk

- `alias_target_refused`: `FreeShell` では、`install_root(Shell)` が答える根（書ける根へ写すときは写し先も）の `shell/<directory>` か、同梱の `balloon/<名>` が `overlaps_alias` に当たるときだけ真。入れ先でない根は見ない。今のゴーストがエイリアスかは見ない。
- `CatalogDestinations::shell_root` は `answer(StoreKind::Shell, …)`。写しの決まりはバルーンと同じ。
- `install_into` は、フリーシェルの同梱のバルーンが、ほかの根の同じフォルダ名のバルーンを隠すか隠されるとき、`shared_companion_overlap` を残す。
- 入れた後の隠れ: `FreeShell` は、`shells_for` の `hidden` に入れたフォルダが在れば `installed_shell_hidden`（隠した側のフォルダ付き）を残す。`Shell` は、ゴーストの中の物がエイリアスに隠れるときだけ今の記録を残す。最上位のシェルの隠れを、今の記録に混ぜない。
- 上書きで `descript.txt` の `name` が入れる前と違えば、`shared_shell_name_changed` を残す。入れる前の名前は、手続きの前の目録から取る。
- 控えは `record_installed_shell(world, None, folder)`。`%lastghostname` は、バルーンだけの書庫と同じく前の値のまま。
- 入れた後に `log_shared_shell_users` を呼ぶ。読み直しは頼まない。

#### UpdateDesk・UpdateWorker

- `updateother` は `shells_for` の一覧を前から見るので、ゴーストの中、最上位の順に当たる。
- `homeurl` のあるシェルの対象は、裏のスレッドがその対象を扱う直前に、元のフォルダと写し先を `overlaps_alias` で調べ、重なれば `alias` の印を付ける。今の「エイリアス由来なら更新しない」道で断る。
- `prepare_target` は、対象ごとにその直前に 1 回呼び、`homeurl` があり `alias` でないバルーンとシェルを `copy_for_write` へ通す。まとめて先に調べると、前の対象を更新する間にできたジャンクションを見落とす。
- 手続きの口 `UpdatePorts` に `shell_changed(&self, dir: &Path)`（既定は何もしない）を足し、シェルの対象でエンジンが `Updated` を返した直後と、失敗して元へ戻せなかったとき（`rolled_back=false`）に呼ぶ。対象の終わり方で決めると、書いた後に席が閉じて `Abandoned` になった分が漏れる。本番の口は `DeskAsk::ShellChanged { dir }` を窓口へ送り、窓口が更新を頼んだ席を除いて `log_shared_shell_users` を呼ぶ。途中でやめた依頼でも、変わったシェルの記録は残る。

#### SharedShellUsers

```rust
/// `shell_dir`（最上位のシェル）と同じフォルダ名の最上位のシェルを使っている席ごとに 1 件残す。
pub(crate) fn log_shared_shell_users(
    world: &World, shell_dir: &Path, cause: &'static str, except: Option<GhostSeatId>);
```

- `shell_dir` の親がどの根の `shell/` でもなければ、何もしない。ゴーストの中のシェルの更新を、同じ名前の最上位のシェルの更新と取り違えない。
- 席の側は、フォルダ名（`same_folder_name`）と `shell_tier` が `Shared` であることで比べる。書ける根へ写した直後は、席の持つパスと変わったパスが違うため。

### doc

#### Documents
- `doc/freeshell.md` は、フリーシェルの書式の基準。`doc/keyframe-grammar.md` と同じ立て方で、決まった中身だけを書き、変えるときはこの文書を先に直す。章は「考え方・書庫の作り方・入れ先と探す順・記憶・上書きと更新・断られる書き方」。キーの表は次の中身にする。

| ファイル | キー | 必須 | 意味 | 書かないとき |
|---|---|---|---|---|
| `install.txt` | `type,freeshell` | ○ | フリーシェルであること（areka が定めた種別） | `accept` の無い `type,shell` も同じに扱う |
| `install.txt` | `name` | ○ | 入れたときに知らせる名前 | 断る |
| `install.txt` | `directory` | ○ | 最上位の `shell/` の下のフォルダ名。配布物ごとに違う名前にする。`master` は使えない | 断る |
| `install.txt` | `accept` | − | `type,freeshell` では使わない | − |
| `install.txt` | `refresh`・`refreshundeletemask`・`balloon.directory` など | − | ukadoc の意味のまま。同梱のバルーンは最上位の `balloon/` に入る | ukadoc の既定 |
| `descript.txt` | `name`・`type,shell` | ○ | シェルの `descript.txt` として ukadoc の意味のまま。`\![change,shell,名前]` は `name` で引く | `descript.txt` が無い書庫は断る |
| `descript.txt` | `id` | 推奨 | 記憶を見分ける識別子。公開した後に変えない | `directory`、フォルダ名の順に使う |
| `descript.txt` | `homeurl` | − | ネットワーク更新の取得元 | 更新しない |

- `doc/COMPAT_ARCHITECTURE.md`: 「`accept` の無い `shell`／`supplement` の書庫」「シェル名の `lastinstalled` が指すもの」「ゴーストのフォルダの中のバルーン」の 3 行を直し、「【areka 独自】最上位のシェル（フリーシェル）」を 1 行足して `doc/freeshell.md` を指す。テストの名前と定義点も合わせる。
- 台帳 `assets.toml`: `descript_install` の `type`・`accept`、`descript_shell` の `homeurl`・`id` の 4 項目。直した後に `cargo run -p ukadoc-survey --` の `report` と `report-summary` で報告を作り直し、`check` で食い違いを調べる。

## Data Models

### 置き場

| 物 | 置き場 |
|---|---|
| 最上位のシェル | `<根>/shell/<directory>/` |
| その記憶 | `<ゴースト>/ghost/master/profile/areka/shell/<記憶のフォルダ名>/sylphya.sqlite` |
| 選んだシェルの記憶 | 今の `areka.last.shell`（フォルダ名） |

- 記憶は、ゴーストと識別子の組ごとに 1 つ。移行は要らない。今、最上位のシェルを使っているゴーストは無い。
- ゴーストの本体の記憶と同じ `profile/areka/` の下に在るので、ゴーストの入れ直しや更新のときの残り方も、ゴーストの本体の記憶と同じになる。

### 利用者のデータを壊さないための条件
1. 最上位のシェルのフォルダへ書くのは、インストールと更新だけ。
2. 段を見分けられないシェルは最上位として扱い、記憶をゴーストの側に置く。
3. エイリアスと重なるフォルダへは、インストールも更新も書く前に断る。
4. 識別子が変わっても、前の置き場を消さない。

## Error Handling

### Error Strategy

| 起きること | 動き | 利用者への知らせ |
|---|---|---|
| `directory` が `master` のフリーシェル | 1 バイトも書かずに断る | `OnInstallFailure`（`unsupported`） |
| `descript.txt` の無いフリーシェル | 1 バイトも書かずに断る | `OnInstallFailure`（`invalid type`） |
| 入れ先がエイリアスと重なる | 1 バイトも書かずに断る | `OnInstallFailure`（`unsupported`） |
| 見えている根が、どれもゴーストのフォルダそのもの | 1 バイトも書かずに断る（記録は `install_failed` の `NoShellRoot`） | `OnInstallFailure`（`unsupported`） |
| 組み立て・確定の失敗 | 今の巻き戻し | 今の `OnInstallFailure` |
| 書ける根への写しの失敗 | 元のフォルダを使う（バルーンと同じ） | 記録だけ |
| 記憶したシェルが無い | 既定のシェルで起こす | 記録だけ |
| ゴーストの読み直しで、使っていたシェルの `descript.txt` が無くなっていた | 記憶・既定の順に決め直す | 記録だけ |
| `lastinstalled` の相手が隠れている | 切り替えない | 記録だけ |
| `descript.txt`・`install.txt` を読めない | 一覧から除くか、識別子の次の段へ進む | 記録だけ |
| 記憶を保存できない | 今の手順（知らせて終了） | 今の告知 |

### Monitoring

| 記録 | 段 | 欄 |
|---|---|---|
| `install_done`・`install_placed`（今ある記録） | info | `kind`（`FreeShell { declared }`）・入れたフォルダ |
| `installed_shell_hidden` | info | `folder`・`installed`・`by` |
| `shared_shell_name_changed` | warn | `dir`・`before`・`after` |
| `shared_companion_overlap` | info | `folder`・`hidden`・`by` |
| `install_alias_target_refused`（今ある記録） | warn | `kind`・`dir` |
| `skin_switch_requested`（今ある記録）に足す欄 | info | `dir`・`shared` |
| `running_shell_missing` | warn | `expected` |
| `shared_shell_in_use` | info | `ghost_dir`・`dir`・`root`・`tier`・`id`・`id_source`・`memory` |
| `shared_shell_id_clash` | warn | `id`・`a`・`b`・`occasion` |
| `shared_shell_changed` | info | `cause`（`install`・`update`）・`dir`・`seat`・`ghost` |
| `root_hidden_item`（今ある記録） | info | `kind` に `shell` が増える |

## Testing Strategy

材料はすべてテストの中で作り、一時のフォルダは `target\` の下に置く（12.5）。実物のフリーシェルは置かない。

### Unit Tests
- `areka-nar` `freeshell_tests.rs`（12.1）: `accept` なし・`accept` が空・`type,freeshell`・`type,freeshell` と `accept` の 4 つの読み取り。`directory` が `master`・`Master` のフリーシェルを断り、`accept` のある `type,shell` の `master` は断らない。`descript.txt` の無いフリーシェルを断る。本体が `<根>/shell/<名>/`、同梱が `<根>/balloon/<名>/` に入る。`refresh,1` と `refreshundeletemask` の残し方。同梱の確定に失敗すると本体も元へ戻る。
- `catalog_shells_tests.rs`（12.2）: 3 段の順。根の順と根の中の順。`menu,hidden` が後の段の同じ名前を隠す。ゴーストの中の `descript.txt` の無いフォルダが、同じ名前の最上位のシェルを隠す。一時の置き場と、ゴースト自身を指す根を除く。`find_shell` が `..`・区切り・絶対パスに当たらない。最上位が空のとき、一覧が今と同じ。`shell/` と同じ・下・上のエイリアスと、`shell/<名>` のジャンクションが指すエイリアスが `inside_root` になる。ゴーストのフォルダそのものの根を、一覧にも入れ先にも使わない。
- `shell_id_tests.rs`（12.3）: 識別子の 3 段。`..`・区切り・`:`・`CON`・末尾の `.` と空白・長い値が置き場の外へ出ず、違う名前になる。大文字と小文字だけの違いが同じ名前になる。写しに隠れた元のシェルを、かぶりに数えない。根を並びから外した後も、置き場がゴーストの側になる。
- `shared_shell_resolve_tests.rs`（12.2）: `name` が `master` の最上位のシェルより、ゴーストの中の `master` が先に当たる。`random` が最上位を選ばない。`lastinstalled` が、どのゴーストでも当たり、隠れているときは当たらない。
- `install/freeshell_tests.rs`（12.1・12.2）: 今のゴーストがエイリアスでも受け入れる。`accept` の無いサプリメントは失敗のまま。入れ先がエイリアスと重なれば書かずに断る。実行ファイルの隣のシェルへの上書きは、写しへ書き、元を変えない。隠れの記録が出る。上書きで `name` が変わると警告が出る。

### Integration Tests
- `session_tests/shared_shell_memory_tests.rs`（12.3）: 起動と切り替えの両方で、シェルの層へ書いた値がゴーストの側に入り、シェルのフォルダの木が前後で変わらない。シェルのフォルダに `profile/areka/sylphya.toml` が在っても読まず、`sylphya.sqlite` も作らない。`refresh,1` の入れ直しと偽の取得口での更新の後も、値が残る。2 つのゴーストの値が混ざらない。ゴーストの中のシェルとエイリアスのシェルは、今の置き場のまま。
- `shared_shell_boot_tests.rs`（12.2）: 記憶したフォルダ名・既定の名前・無いシェルの起動。ゴーストの中に `descript.txt` の無い `master` が在れば、1 回目も、記憶ができた 2 回目の起動も、最上位の `master` を使わない。最上位のシェルを使っている間に同じ名前のシェルがゴーストの中へ入っても、読み直しでは替わらず、次の起動で替わる。`\![reload,ghost]` と `\![reload,shell]` の後も同じシェルで、写した後は写しを読む。`\![reload,shiori]` は今のフォルダのまま。`\![open,explorer,shell,名前]` の順。
- `update/shared_shell_tests.rs`（12.4）: 今のシェルと `updateother`。書ける根への写し。`homeurl` の無い対象を飛ばす。エイリアスと重なる対象（ジャンクションの先も）を書かずに断る。頼んだ席だけを読み直し、ほかの席は記録だけ。途中でやめた依頼でも、書いた後に席が閉じたときも、変わったシェルの記録が残る。
- `install.txt` の無いシェルの書庫は、`file_drop` の振り分けでファイルのまま、手続きへ直に渡すと `invalid type` になり、根の中が変わらない（2.1・2.2・12.1）。

### 実機の確かめ
1. 自作のフリーシェルの書庫を 2 本作る（`type,freeshell` と、`accept` の無い `type,shell`）。`homeurl` は手元の HTTP サーバーを指す。（12.6）
2. 投げ込み → メニューで切り替え → 終了 → 再起動で同じ姿 → 更新で中身が変わる、を通し、上の記録を突き合わせる。（12.6）
3. 最上位にシェルを数百置いて、起動とメニューが遅くならないかを見る。

## Security Considerations
- 書庫の中のパスと `directory` の検査、リンクをたどらない決まりは今のまま使う。宛先は検査済みの 1 段の名前をつないで作る。
- 識別子は書庫の作者が決める文字列なので、パスとしてつなぐ前に必ず `memory_folder` を通す。ほかに、識別子からパスを作る所を置かない。

## 決めたこと

設計の討議で、次のとおり決めた。

| 議題 | 決めたこと |
|---|---|
| 仕様の立場 | areka が定める仕様。`doc/freeshell.md` を書式の基準にし、SSP の挙動は測らない |
| `directory,master` のフリーシェル | `unsupported` で断る |
| `descript.txt` の無いフリーシェル | `invalid type` で断る |
| ゴーストの中の `descript.txt` の無い同じ名前のフォルダ | 最上位のシェルを隠す。起動の 2 回目以降も同じ |
| 読み直しのシェル | 同じ最上位のシェルのまま。次の起動で探し直す |
| 同じ `directory` の別のシェル | 今の上書きの決まりで入れ、`name` が違えば警告する |
| 64 字を超える識別子 | 先頭 40 字とハッシュの名前にする。公開した後は変えない |
| 入れ先がエイリアスと重なる書庫 | `unsupported` で断る |
| 識別子のかぶりの警告 | 起動・置き場の変更・フリーシェルを入れた後に出す。更新で変わった分は次の起動で出る |
