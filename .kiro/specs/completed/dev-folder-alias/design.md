# 設計書: dev-folder-alias

## Overview

**目的**: ゴースト・シェル・バルーンの作者が、git のリポジトリとして好きな場所に置いた作業フォルダを、今のフォルダ名と同じ名前でそのまま areka に見せる（エイリアス）。置き場へ写す手間と、写しと作業ツリーのずれを無くす。

**利用者**: 開発中の作品を持つ作者（開発者）。MCP の `set_property` か環境変数で表を登録し、次の起動から `LastGhost`・メニュー・`\![change,…]`・`\![call,ghost,…]` がそのまま開発版に効く。

**影響**: 根の並び（`BasewareRoots`）に、並びとは別の欄として「エイリアスの層」を持たせる。和の列挙と名前の引き当ては、その層を置き場より先に探す。インストール・ネットワーク更新・書き込みのための写しは、エイリアス由来の項目へ書き込まない。areka 自身の記憶（`profile/areka/`）の書き方は変えない。

### Goals
- 3 種類（ゴースト・バルーン・シェル）のエイリアスの表を App の記憶と環境変数から読み、起動のときに 1 回だけ決める。
- 探す順の先頭の段として、同じ名前の置き場の項目（シェルならゴーストのフォルダの下の項目）を隠す。
- インストール・ネットワーク更新・写しがエイリアス由来の項目へ書き込まないことを、構造（並びから落とす）と明示の断り（判断の腕）の両方で守る。
- 隠す・断る・飛ばすを決定論テストで固定する。

### Non-Goals
- 名前を作業フォルダの末尾と違える（自由な名前）。
- メニュー・設定画面からの登録、走行中の表の差し替え、作業ツリーの見張り。
- areka 自身の記憶をフォルダの外へ逃がすこと・SHIORI の自前の書き込みを止めること。
- 置き場の並びの決め方（`baseware-root-list`）とネットワーク更新そのものの手順の変更。
- `--offline-dump` でのシェルのエイリアス（`offline_dump/mod.rs` は `windows` を使うので触らない・エイリアス無しの今の振る舞いのまま）。

## Boundary Commitments

### This Spec Owns
- エイリアスの表の形（3 つの記憶の鍵・3 つの環境変数・行の書式）と、その読み・検査・重複の扱い。
- `BasewareRoots` のエイリアスの層（型 `Aliases`）と、和の列挙・引き当て・バルーンの 3 段・シェルの列挙での探す順。
- 「エイリアス由来か」の判断（`is_alias_origin`）と、それを使うインストール・ネットワーク更新の断りの腕。
- シェルのエイリアスを起動・切替・読み直しのマウントへ運ぶ道（シェルの欄に絶対パスを入れる約束）。
- MCP の `set_property` の受け口でのエイリアスの鍵の受け付け（検査・断りの答え）。
- エイリアスに関する記録（info／warn）の語彙と、`dist/README.txt` のエイリアスの節。

### Out of Boundary
- 根の並びの解決（`resolve_roots_from`・`decode_memory`・`encode_memory`）と、メニューの置き場の項目。エイリアスは並びに混ぜない。
- 鍵の表の方針「ファイルに住む鍵はすべて `FixedWriterOnly`」。エイリアスの 3 行もこの方針に従う（名前で書ける行は作らない）。
- `PersistKey` の列挙（腕を足さない）。型を付けない読み口で読む。
- ネットワーク更新のエンジン（`areka-update`）・更新の段取り（`network-update-canon-order`・`update-check-options`）・読み取りだけの走りの断り方（`readonly_refusal.rs`）。
- `windows` クレートを使うファイル（`ghost_session_handle.rs`・`alert.rs`・`switch_assets.rs`・`offline_dump/mod.rs`・`main.rs`・`install/pick.rs` ほか）。これらは呼ぶだけで中身を変えない。
- `areka-nar`（入れる段取り）と `areka-placement`（配置）。シェルの欄の値は素通しで届く。

### Allowed Dependencies
- `areka-ghost` → `areka-parsers`（既存の向き。`default_shell_folder` を 1 本足して読む）。
- `areka-session` → `areka-ghost`・`areka-sylphya`（既存の向き）。
- `areka`（本体） → `areka-session`・`areka-ghost`・`areka-sylphya`（既存の向き）。
- `areka-runtime` → `areka-ghost`（既存の向き）。
- 環境変数は `std::env`、パスは `std::path`、時刻は使わない。`Cargo.toml`・`Cargo.lock`・`crates/pilot` は触らない。`windows`・`windows-core`・`windows-numerics` を新しく使わない。
- `areka-runtime` と `areka-ghost` に新しいファイルを足さない（テストも既存の兄弟ファイルへ足す）。

### Revalidation Triggers
- `BasewareRoots` を作り直す所が増えたとき（`BasewareRoots::new` で作り直すとエイリアスが落ちる。並びの編集で持ち越すなら `with_roots`）。インストールの入れ先（`install_root`・`CatalogDestinations::new`）は必ず `without_aliases()` で作り、`with_roots` に揃えない（エイリアスの `GhostEntry.root` は作業フォルダそのものなので、入れ先が作業フォルダを答えてしまう）。
- `resolve_with_shell` のシェルの欄の約束（名前か絶対パスか）を変えるとき。
- `union`・`balloons_for` の探す順を変えるとき（`NoBalloon` の条件＝`boot_config_last_resort_tests.rs`・`ghost_switch_last_resort_tests.rs`）。
- 鍵の表に名前で書ける覚える値の行を足すとき（エイリアスの受け口の特別扱いが方針の例外として残っていることの見直し）。
- 更新の一周（`run_target`）の段の順を変えるとき（エイリアスの断りは `OnUpdate(Other)Begin` → `OnUpdate(Other)Failure` の 2 件）。

## Architecture

### Existing Architecture Analysis
- 根の並び `BasewareRoots`（`areka-ghost/src/catalog_roots.rs`）は値型で、起動のときに 1 回 `resolve_roots`（`areka-session/src/roots/mod.rs`）が決め、`BootContext.roots` として全部の呼び手（約 25 か所）が `&BasewareRoots` を渡して和の部品を呼ぶ。和・隠れ・引き当ては `union` 1 本に集まる。
- 本番で `BasewareRoots::new` を呼ぶ所は 7 か所（出どころの `roots/resolve.rs:188` を含む）で、並びを作り直す所はそのうち 6 か所。`ctx.roots` へ代入し直すのは `roots/edit.rs:289` だけで、ほかは写し。持ち越しが要るのは `boot_config.rs:235`（`--ghost` の一時の置き場）と `crates/areka/src/roots/edit.rs` の 3 か所。`install_root` と `CatalogDestinations::new` の作り直しは、意図を名前に出す口 `without_aliases()` に替えて、入れ先からエイリアスを落とす。
- シェルはゴーストのフォルダの下だけで探し、マウントは名前で運ぶ（`resolve_with_shell(ghost_root, enc, shell: Option<&str>)`）。シェルの名前を運ぶ所のうち `switch_assets.rs`（`windows` を使う）と `ghost_session_handle.rs::current_shell_folder`（同）は触れない。
- 覚える値の行は鍵の表（`keytable.rs`）の `file(...)` の行で、どれも `FixedWriterOnly`。決まった書き手（`Kvs::put`）は表の住み場所に従ってファイルへ書き、名前の書き手（`Kvs::set`）は断られる。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Sources
        EnvVars[AREKA ALIAS env]
        AppMemory[App memory alias keys]
        McpSet[MCP set_property]
    end
    subgraph Session
        RootsMod[roots mod thin read]
        AliasDecode[roots alias decode]
        Report[roots report]
    end
    subgraph Ghost
        Roots[BasewareRoots with Aliases]
        Union[union and finders]
        Shells[shells_for and shell_alias_dir]
        Origin[is_alias_origin]
    end
    subgraph Consumers
        Boot[boot and switch and reload]
        Install[install judge and destination]
        Update[update desk and procedure]
        Menu[menu frames]
    end
    Parsers[resolve_with_shell]
    Sylphya[sylphya key table and raw read]

    McpSet --> Sylphya
    McpSet --> AliasDecode
    EnvVars --> RootsMod
    AppMemory --> Sylphya
    Sylphya --> RootsMod
    RootsMod --> AliasDecode
    AliasDecode --> Roots
    RootsMod --> Report
    Roots --> Union
    Roots --> Shells
    Roots --> Origin
    Union --> Boot
    Union --> Menu
    Shells --> Boot
    Shells --> Menu
    Shells --> Update
    Boot --> Parsers
    Origin --> Install
    Origin --> Update
```

**Architecture Integration**:
- 選んだ形: `BasewareRoots` に並びとは別の欄 `aliases` を持たせる（研究の案 A）。`roots()` を読む所（置き場の記憶 `encode_memory`・メニューの置き場の項目・`user_root()`・写しの判断・`log_roots`）は何も変えずにエイリアスを見ない＝3.7 が構造で満たされる。`RootMark` に腕を足す案 B は、`roots()` を読む全部の所に除外が要り、1 つ漏れるとエイリアスが置き場として記憶に書かれるので採らない。
- 境界: 表の読みと書式は `areka-session/src/roots`、探す順と「エイリアス由来か」は `areka-ghost/src/catalog_roots.rs`、断りの腕は本体の `install/`・`update/`、受け口は本体の `mcp/set_property.rs`。どの層も下の層の型だけを使う。
- 守る今の型: 値で受けて判断する（`resolve_roots_from` と同じく、環境変数と記憶を読むのは `roots/mod.rs` の薄い口だけ）・失敗は縮退（warn＋除外）・隠れは `Hidden` で返し記録は `roots/report.rs`。
- 新しい部品の理由: `roots/alias.rs`（表の書式の読みは純粋な関数で、決定論テストの的）だけが新しいファイル。ほかは既存のファイルへの足し算。
- steering: 1 ファイル 1,000 行以下・テストは兄弟ファイル・ログは `event` の構造化欄（`logging.md`）。

### Dependency Direction
`areka-parsers`（シェルの欄の約束）→ `areka-sylphya`（鍵の表・型を付けない読み）→ `areka-ghost`（`Aliases`・探す順・`is_alias_origin`）→ `areka-runtime`（シェルの候補）→ `areka-session`（表の読み・起動・切替・読み直し）→ `areka`（MCP・インストール・更新・メニュー）。左の層は右の層を読まない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 言語 | Rust 2024（既存） | 全部 | 新しい依存なし |
| データ | areka-sylphya（sqlite の記憶・既存） | App の層に 3 つの鍵を持つ | 鍵の表に 3 行・型を付けない読み口を 1 本 |
| 環境 | `std::env::var_os` | 3 つの環境変数 | `AREKA_ROOT` の読み口と同じ薄い口 |
| 記録 | tracing（既存） | info／warn の `event` | `logging.md` の構造化欄 |

## File Structure Plan

すべて既存の crate の中。下の各ファイルは `windows`・`windows-core`・`windows-numerics` を使わないことを、正規表現 `(^|[^_:A-Za-z0-9])windows(_core|_numerics)?::` の grep で確かめた（`roots/resolve.rs` の `std::os::windows` は標準ライブラリで、この設計では触らない）。行数は 2026-12-07 の作業ブランチの値。

### New Files
| ファイル | 責務 |
|---|---|
| `crates/areka-session/src/roots/alias.rs` | エイリアスの表の書式の読み（純粋）: 種類ごとの鍵・環境変数の名前、行の分け方、名前の作り方、重複、書く時点の検査 `check_for_write` |
| `crates/areka-session/src/roots/alias_tests.rs` | 上の決定論テスト（書式・重複・環境変数の置き換え・書く時点の検査） |
| `crates/areka/src/mcp/set_property_alias_tests.rs` | 受け口の決定論テスト（受け付け・断りの答え・環境変数のときの断り・名前の書き手の断り） |
| `crates/areka/src/install/procedure_alias_tests.rs` | インストールの断り・置き場へ入れる・隠れの info の決定論テスト |
| `crates/areka/src/update/procedure_alias_tests.rs` | 更新の断り（Begin → Failure(readonly)・総括の NG）の決定論テスト |

### Modified Files
| ファイル（今の行数） | 変えること | windows |
|---|---|---|
| `crates/areka-ghost/src/catalog_roots.rs`（301） | `Aliases`・`ShellAlias`・`AliasKind`・`AliasUnusable`・`ShellHidden`・`GhostShells` の型、`BasewareRoots::{with_aliases, aliases, with_roots, without_aliases}`（`install_root` は `without_aliases()` で引く）、`union` の先頭の層、`survey` のシェルの隠れ、`balloons_for` の 3 段、`shells_for`・`shell_alias_dir`・`is_alias_origin`・`vet_aliases`。見込み 550 行 | 使わない |
| `crates/areka-ghost/src/catalog.rs`（499） | 1 フォルダを直に見る `ghost_at`・`balloon_at`・`shell_at`（crate の中）。`scan_*` の本体をそれで書き直す | 使わない |
| `crates/areka-ghost/src/catalog_roots_tests.rs`（270） | 和の先頭の層・隠れ・`vet_aliases`・`is_alias_origin`・`install_root` がエイリアスを見ないこと・`with_roots` の持ち越し | 使わない |
| `crates/areka-ghost/src/catalog_roots_ghost_balloon_tests.rs`（169） | バルーンの 3 段・`shells_for`・`shell_alias_dir` | 使わない |
| `crates/areka-parsers/src/package/resolve_shell.rs`（211） | シェルの欄が絶対パスならそのフォルダを使う・`default_shell_folder` を公開 | 使わない |
| `crates/areka-parsers/src/package/resolve_shell_tests.rs`（417） | 絶対パスの欄・既定のシェル名の読み | 使わない |
| `crates/areka-parsers/src/package/mod.rs` | `default_shell_folder` の re-export 1 行 | 使わない |
| `crates/areka-sylphya/src/keytable.rs`（254） | `file("areka.alias.ghost")`・`balloon`・`shell` の 3 行 | 使わない |
| `crates/areka-sylphya/src/keytable_tests.rs`（273） | ファイルの行の数 12 → 15（OPEN QUESTION 1）・3 行が `FixedWriterOnly` | 使わない |
| `crates/areka-sylphya/src/persist/mod.rs`（324） | 型を付けない読み口 `load_scope_raw` | 使わない |
| `crates/areka-sylphya/src/persist/persist_tests.rs`（405） | `load_scope_raw` の縮退（根が無ければ空） | 使わない |
| `crates/areka-session/src/roots/mod.rs`（49） | 環境変数 3 本と記憶の 3 つの鍵の薄い読み、`resolve_roots` でエイリアスを付ける、`alias_env_set` | 使わない |
| `crates/areka-session/src/roots/report.rs`（155） | `log_aliases`（出どころの info・飛ばした行の warn・使えない先の warn）・`log_shell_hidden` | 使わない |
| `crates/areka-session/src/boot_config.rs`（807） | 一時の置き場を足す所を `with_roots` に、起動の隠れの記録にシェルの隠れを足す、`ghost_balloon_hides_root` の文を上の段一般に | 使わない |
| `crates/areka-session/src/boot_resolve.rs`（674） | `decide_boot_shell(roots, ghost_dir)`: エイリアスを先に引く | 使わない |
| `crates/areka-session/src/boot_resolve_tests.rs`（559） | 前回のシェル・既定のシェルがエイリアスに当たること | 使わない |
| `crates/areka-session/src/ghost_session.rs`（705） | `decide_boot_shell` の 2 か所に `BootContext.roots` を渡す | 使わない |
| `crates/areka-session/src/ghost_session_runtime.rs`（207） | SHIORI の組み直しのシェルの欄を `shell_alias_dir` で引き直す | 使わない |
| `crates/areka-session/src/reload.rs`（834） | `reload_names` のシェルの欄を `shell_alias_dir` で引き直す | 使わない |
| `crates/areka-session/src/shell_balloon_switch.rs`（450） | 候補を `shell_candidates_in(&ctx.roots, …)` に、組み立ての依頼のシェルの欄を `shell_alias_dir` で引き直す | 使わない |
| `crates/areka-session/src/shell_balloon_switch_tests.rs` | エイリアスのシェルへの切替の依頼に絶対パスが載ること | 使わない |
| `crates/areka-session/src/readme/opener.rs`（422） | シェルの名指しを `shell_candidates_in` に | 使わない |
| `crates/areka-runtime/src/shell_balloon_resolve.rs`（233） | `shell_candidates_in(roots, ghost_dir)` を足す（`shell_candidates(ghost_dir)` は `offline_dump` のために残す） | 使わない |
| `crates/areka/src/roots/edit.rs`（427） | 3 つの `BasewareRoots::new(list)` を `roots.with_roots(list)` に | 使わない |
| `crates/areka/src/menu/shell_frame.rs`（106） | シェル枠の列挙を `shells_for(&ctx.roots, …, false)` に | 使わない |
| `crates/areka/src/mcp/set_property.rs`（232） | エイリアスの鍵の受け口（App の層だけ）・検査・答え。見込み 300 行 | 使わない |
| `crates/areka/src/install/judge.rs`（269） | `alias_target_refused`・`destination_of` のエイリアスの腕 | 使わない |
| `crates/areka/src/install/procedure.rs`（547） | 照合の直後の断りの腕（warn＋`OnInstallFailure`＝`unsupported`） | 使わない |
| `crates/areka/src/install/destination.rs`（216） | 入れ先の並びを `without_aliases()` で作る・元の並びを持ち、起動中のゴーストがエイリアス由来なら宛先に使わない | 使わない |
| `crates/areka/src/install/destination_tests.rs` | エイリアス付きの並びでもエイリアスの下を答えないこと | 使わない |
| `crates/areka/src/install/worker.rs`（459） | 入れた物がエイリアスに隠れるときの info | 使わない |
| `crates/areka/src/update/mod.rs`（264） | `TargetSpec.alias: bool` | 使わない |
| `crates/areka/src/update/desk.rs`（819） | `alias` の印を付ける・`updateother` のシェルを `shells_for` から引く | 使わない |
| `crates/areka/src/update/procedure.rs`（380） | `run_target` の頭の断りの腕 | 使わない |
| `crates/areka/src/update/{desk_resolve_tests.rs, procedure_reload_tests.rs, procedure_test_support.rs, refs_tests.rs, worker_panic_tests.rs, worker_tests.rs}` | `TargetSpec` の字面に `alias: false` を 1 行ずつ（`worker_tests.rs` は 968 → 970 行） | 使わない |
| `dist/README.txt` | 「■ 開発中のフォルダをそのまま使う（エイリアス）」の節を置き場の節の後に 1 つ足す | — |
| `doc/ssp-mcp/areka-tools.md` | ⑻ の答えの表にエイリアスの鍵の答え 3 行（OPEN QUESTION 8） | — |

触らない（呼ぶだけ）: `ghost_session_handle.rs`・`switch_assets.rs`・`offline_dump/mod.rs`・`alert.rs`・`main.rs`・`install/pick.rs`・`install/desk.rs`（`GhostFacts.roots` はすでにエイリアスを含む `ctx.roots` の写し）・`areka-ghost/src/runtime.rs`（シェルの欄を素通しし、`shell_folder` はシェルのフォルダの末尾＝エイリアスの名前になる）。

## System Flows

### 起動のときの表の決め

```mermaid
sequenceDiagram
    participant Main as startup
    participant RootsMod as roots mod
    participant Sylphya as sylphya
    participant Alias as roots alias
    participant Ghost as catalog_roots
    participant Report as roots report
    Main->>RootsMod: resolve_roots
    RootsMod->>RootsMod: resolve_roots_from roots only
    RootsMod->>RootsMod: read 3 env vars
    RootsMod->>Sylphya: load_scope_raw App
    RootsMod->>Alias: decode_aliases env and memory
    Alias-->>RootsMod: aliases and skipped rows
    RootsMod->>Ghost: vet_aliases roots and aliases
    Ghost-->>RootsMod: usable aliases and unusable
    RootsMod->>Report: log_aliases
    RootsMod-->>Main: ResolvedRoots with aliases
```

- 根の並びが決まらない（`RootError`）ときはエイリアスを読まない（起動は根の告知へ進み、エイリアスの出番が無い）。
- 種類ごとに、環境変数が在れば（空の値も「在る」）その値だけを使い、記憶の値は見ない（2.1）。
- 決めた表は `BootContext.roots` に入り、走行中は変わらない（1.9）。

### 名前で探す（ゴースト・バルーン）

```mermaid
graph TB
    Start[find or list] --> AliasLayer[alias layer in table order]
    AliasLayer --> Seen[mark names as seen]
    Seen --> RootLayer[present roots top down]
    RootLayer --> Check{same name seen}
    Check -->|yes| Hidden[record Hidden by alias or upper root]
    Check -->|no| Keep[keep entry]
    Keep --> Sort[sort by folder name]
```

- バルーンの候補（`balloons_for`）は「エイリアス → ゴーストの中 → 置き場」。ゴーストの中の項目は同じ名前のエイリアスに隠れ、置き場の項目は同じ名前のエイリアスかゴーストの中の項目に隠れる（4.1）。並べ方は今の形（ゴーストの中が先・和が後）を保ち、エイリアスは和の中にフォルダ名の順で入る。

### ネットワーク更新の断り（対象 1 つ）

```mermaid
sequenceDiagram
    participant Proc as run_target
    participant Ghost as ghost SHIORI
    Proc->>Proc: spec alias is true
    Proc->>Proc: info update_target_refused_alias
    Proc->>Ghost: OnUpdateBegin or OnUpdateOtherBegin
    Proc->>Ghost: OnUpdateFailure or OnUpdateOtherFailure readonly
    Proc-->>Proc: TargetEnd Failed readonly
    Note over Proc: summary OnUpdateResultEx then OnUpdateResult carries NG readonly
```

- ukadoc「ネットワーク更新イベントの発生順序」は、メニューと台本からの更新で `OnUpdateBegin` を更新ファイルの確かめの前に送り、「途中で失敗（中断を含む）した場合は、その時点で OnUpdateFailure が発生して終了する」とする（自動更新の「確認前の失敗は何も送らない」の決まりは areka に自動更新の理由が無いので当たらない）。だから断りも `Begin` → `Failure` の 2 件にする。`OnUpdateReady` 以降は送らない。通信（`run_engine`）と写し（`copy_for_write`）は呼ばない。
- 断りの判断は `homeurl` の確かめより前（OPEN QUESTION 4）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 3 種類の表・名前は末尾 | AliasFormat・AliasLayer | `decode_aliases`・`Aliases` | 表の決め |
| 1.2 | `set_property`（App）で書けて再起動の後も保つ | AliasKeys・AliasIntake | `file("areka.alias.*")`・`Kvs::put` | — |
| 1.3 | `get_property` で読める | AliasKeys | `resolve_dotted_str`（既存） | — |
| 1.4 | 名前の照合は大小を区別しない | AliasLayer | `fold_key`・`same_folder_name` | 名前で探す |
| 1.5 | メニュー・設定画面を持たない | （作らない） | — | — |
| 1.6 | 名前を作れない行を飛ばす | AliasFormat・AliasReport | `AliasSkip::Unreadable{no_name}` | 表の決め |
| 1.7 | 絶対パスでない行を飛ばす | AliasFormat | `AliasSkip::Unreadable{relative}` | 表の決め |
| 1.8 | 同じ名前は先の行 | AliasFormat | `AliasSkip::Duplicate` | 表の決め |
| 1.9 | 次の起動から | AliasRead | `resolve_roots` の 1 回 | 表の決め |
| 1.10 | 書く時点の検査と理由 | AliasIntake・AliasFormat | `check_for_write` | — |
| 1.11 | 台本・SHIORI は書けない | AliasKeys | `ByName::Refused(FixedWriterOnly)` | — |
| 2.1 | 種類ごとに環境変数が置き換える | AliasRead・AliasFormat | `ALIAS_SPECS`・`decode_aliases` | 表の決め |
| 2.2 | 環境変数のあいだは記憶を書かない | AliasIntake | `alias_env_set` | — |
| 2.3 | 環境変数から採った info | AliasReport | `alias_table` | 表の決め |
| 2.4 | 読めない行だけ飛ばす | AliasFormat | `AliasSkip` | 表の決め |
| 3.1 | 置き場より先に探す | AliasLayer | `union` | 名前で探す |
| 3.2 | 置き場の項目を隠す | AliasLayer | `union` | 名前で探す |
| 3.3 | 隠れの info | AliasLayer・AliasReport | `Hidden`・`log_hidden` | 名前で探す |
| 3.4 | 一覧に含め隠れを除く | AliasLayer | `list_ghosts`・`list_balloons`・`survey` | 名前で探す |
| 3.5 | 名前の指し先がエイリアス | AliasLayer | `find_ghost`・`find_balloon` | 名前で探す |
| 3.6 | `--ghost <絶対パス>` が勝つ | RootsCarry | `with_roots`（`Pointed::Path` は今のまま） | — |
| 3.7 | 置き場の一覧に載せない | AliasLayer | `roots()` は並びだけ | — |
| 3.8 | 印を付けない | （メニューの印の作りは変えない） | — | — |
| 4.1 | バルーンの 3 段 | AliasLayer | `balloons_for` | 名前で探す |
| 4.2 | 上の段が隠した info | AliasLayer・AliasReport | `GhostBalloons.hidden` | — |
| 4.3 | 候補が無いときは最後の段 | （変えない） | `NoBalloon`（既存） | — |
| 5.1 | シェルのエイリアスを先に | ShellAlias | `shells_for`・`shell_alias_dir` | — |
| 5.2 | ゴーストの下のシェルを隠し info | ShellAlias・AliasReport | `ShellHidden`・`log_shell_hidden` | — |
| 5.3 | メニュー・`\![change,shell]`・`LastShell`・切替 | ShellAlias・ShellMountSlot | `shells_for`・`shell_candidates_in`・`decide_boot_shell` | — |
| 5.4 | `menu,hidden` の扱い | ShellAlias | `shell_at(dir, include_hidden)` | — |
| 5.5 | 別のゴーストのシェルを含めない | ShellAlias | ゴーストのフォルダ名で絞る | — |
| 5.6 | ゴースト自身がどちらでも効く | ShellAlias | `ghost_dir` の末尾で引く | — |
| 6.1 | ゴーストの先の検査 | AliasLayer | `vet_aliases`（`missing`・`no_descript`） | 表の決め |
| 6.2 | バルーンの先の検査 | AliasLayer | `vet_aliases`（`not_balloon` も） | 表の決め |
| 6.3 | シェルの先の検査 | AliasLayer | `vet_aliases` | 表の決め |
| 6.4 | 飛ばしたら置き場の同じ名前 | AliasLayer | 使えない行は層に入らない | 名前で探す |
| 6.5 | 記憶の名前が見つからないとき | （変えない） | 既存の段 | — |
| 6.6 | 起動を止めない・箱を出さない | AliasRead・AliasReport | warn だけ | — |
| 6.7 | 置き場の項目と実体が重なるエイリアスを飛ばす | AliasLayer | `vet_aliases`（`inside_root`・`canonicalize`） | 表の決め |
| 7.1 | エイリアスとその親を宛先にしない | InstallGuard | `without_aliases()`・`CatalogDestinations::new`・`with_running` | — |
| 7.2 | 置き場の決め方で入れる | InstallGuard | エイリアスを落とした並び | — |
| 7.3 | 入れた物が隠れる info・切替はエイリアス | InstallGuard | `note_hidden_by_alias` | — |
| 7.4 | 動いているエイリアスのゴーストの同名 | InstallGuard | `destination_of`・`with_running` | — |
| 7.5 | シェル・追加ファイルの断り | InstallGuard | `alias_target_refused`・`OnInstallFailure(unsupported)` | — |
| 7.6 | 普通のゴーストへのシェルが隠れる info | InstallGuard | `note_hidden_by_alias` | — |
| 8.1 | 通信も書き込みもしない | UpdateGuard | `run_target` の頭の腕 | 更新の断り |
| 8.2 | ゴーストは `OnUpdateFailure(readonly)` | UpdateGuard | `EventNames::for_kind`・`failure_refs` | 更新の断り |
| 8.3 | シェル・バルーンは `OnUpdateOtherFailure(readonly)` | UpdateGuard | 同上 | 更新の断り |
| 8.4 | 総括に NG と readonly | UpdateGuard | `TargetEnd::Failed`・`summary_refs`（既存） | 更新の断り |
| 8.5 | 行わなかった info | UpdateGuard | `update_target_refused_alias` | 更新の断り |
| 8.6 | ほかの対象は今どおり | UpdateGuard | 対象ごとの腕 | — |
| 8.7 | readonly の走りを優先 | （変えない） | `readonly_refusal.rs` が背景の前で断る | — |
| 8.8 | メニューの更新は選べる | （変えない） | `can_update` を変えない | — |
| 9.1 | 記憶は今どおり中に書く | （変えない） | `profile_areka_root` | — |
| 9.2 | 写しの対象にしない | InstallGuard・UpdateGuard・AliasLayer | 落とした並び・断りの腕・`inside_root` | — |
| 9.3 | ほかの自分からの書き込みをしない | InstallGuard・UpdateGuard | 同上 | — |
| 9.4 | 前回の記憶は名前 | （変えない） | フォルダの末尾＝名前 | — |
| 10.1 | 目的・書き方・探す順 | ReadmeSection | `dist/README.txt` | — |
| 10.2 | 書き込まない・更新は失敗で知らせる | ReadmeSection | `dist/README.txt` | — |
| 10.3 | `profile/` の `.gitignore` | ReadmeSection | `dist/README.txt` | — |
| 10.4 | `alias.txt` と混同しない | ReadmeSection | `dist/README.txt` | — |
| 10.5 | ほかの行を変えない | ReadmeSection | `dist/README.txt` | — |
| 11.1 | 隠すことのテスト | AliasLayer・ShellAlias | Testing Strategy | — |
| 11.2 | 書き込まない・知らせるテスト | InstallGuard・UpdateGuard | Testing Strategy | — |
| 11.3 | 飛ばすテスト | AliasLayer | Testing Strategy | — |
| 11.4 | 環境変数の置き換えのテスト | AliasFormat | Testing Strategy | — |
| 11.5 | 一時のフォルダは `target\` の下 | Testing Strategy | `temp_path_kit` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|---|---|---|---|---|---|
| AliasKeys | areka-sylphya | 3 つの覚える値の鍵と型を付けない読み口 | 1.2, 1.3, 1.11 | keytable（P0） | State |
| AliasFormat | areka-session `roots/alias.rs` | 表の書式の読みと検査（純粋） | 1.1, 1.6–1.8, 1.10, 2.1, 2.4 | AliasLayer の型（P0） | Service |
| AliasRead | areka-session `roots/mod.rs` | 環境変数と記憶の薄い読み・並びに付ける | 1.9, 2.1, 2.2, 6.6 | sylphya（P0）・AliasFormat（P0） | Service |
| AliasReport | areka-session `roots/report.rs` | エイリアスの記録 | 1.6–1.8, 2.3, 2.4, 3.3, 5.2, 6.1–6.3 | tracing（P2） | — |
| AliasLayer | areka-ghost `catalog_roots.rs`・`catalog.rs` | 層の型・探す順・使えるかの検査 | 3.1–3.7, 4.1, 4.2, 6.1–6.4 | catalog（P0） | Service, State |
| RootsCarry | `boot_config.rs`・`roots/edit.rs` | 作り直しでの層の持ち越し | 3.6, 3.7 | AliasLayer（P0） | — |
| ShellAlias | areka-ghost `catalog_roots.rs`・areka-runtime | ゴーストごとのシェルの列挙と引き当て | 5.1–5.6 | AliasLayer（P0）・parsers（P1） | Service |
| ShellMountSlot | areka-parsers `resolve_shell.rs` と 4 つの呼び手 | シェルの欄に絶対パスを運ぶ | 5.1, 5.3 | ShellAlias（P0） | Service |
| AliasIntake | 本体 `mcp/set_property.rs` | エイリアスの鍵の受け口 | 1.2, 1.10, 2.2 | AliasKeys（P0）・AliasFormat（P0） | API |
| InstallGuard | 本体 `install/` | 書き込みの宛先からの除外と断り | 7.1–7.6, 9.2, 9.3 | AliasLayer（P0） | Service, Event |
| UpdateGuard | 本体 `update/` | 更新の断り | 8.1–8.8, 9.2, 9.3 | AliasLayer（P0） | Event |
| ReadmeSection | `dist/README.txt` | 説明書の節 | 10.1–10.5 | — | — |

### areka-sylphya

#### AliasKeys

| Field | Detail |
|---|---|
| Intent | エイリアスの表を App の層のファイルに住まわせ、名前の書き手からは断る |
| Requirements | 1.2, 1.3, 1.11 |

**Responsibilities & Constraints**
- `KEY_TABLE` に `file("areka.alias.ghost")`・`file("areka.alias.balloon")`・`file("areka.alias.shell")` の 3 行を足す。`file()` は `Home::File`＋`ByName::Refused(FixedWriterOnly)` なので、方針「ファイルに住む鍵はすべて `FixedWriterOnly`」は変わらない。台本・SHIORI・MCP の名前の書き（`Kvs::set`）は今の断りの道で断られる（1.11）。
- 決まった書き手（`Kvs::put`）は住み場所の表に従って App の層のファイルへ書く。`get_property` は今の層を重ねた読み（`resolve_dotted_str`）で読み返せる（1.3）。
- `PersistKey` に腕を足さない（`alert.rs` の網羅の `match` に当たるため）。起動の前の読みは型を付けない読み口で行う。

**Contracts**: State [x]

```rust
/// 型を付けない読み: その層の名前と値の全部（名前は書いたときの綴り）。根が無ければ空。
pub fn load_scope_raw(
    scope: PersistScope,
    roots: &ScopeRoots,
    backend: &Arc<dyn StoreBackend>,
) -> Vec<(String, String)>;
```
- 事前条件: なし（`load_scope` と同じく、根が無い・開けないときは空を返す縮退）。
- 事後条件: `load_scope` と同じ層を、`PersistKey` へ戻さずに返す。

**Implementation Notes**
- `keytable_tests.rs` の `production_table_has_12_file_rows_and_4_fast_rows` の数を 15 に改め、3 行が `FixedWriterOnly` であることを足す。方針のテスト `every_persist_key_canonical_name_hits_a_file_row` は変えない（OPEN QUESTION 1）。
- `import.rs`（`sylphya.toml` の取り込み）は触らない。新しい鍵は取り込みの元に無い。

### areka-session `roots`

#### AliasFormat

| Field | Detail |
|---|---|
| Intent | 種類ごとの 1 本の文字列を、使える行と飛ばした行に分ける（純粋） |
| Requirements | 1.1, 1.6, 1.7, 1.8, 1.10, 2.1, 2.4 |

**Responsibilities & Constraints**
- 書式（記憶も環境変数も同じ）: 行の区切りは `|`（`areka.baseware.roots` と同じ。`|` はパスに使えない字）。空の値は 0 行。
  - ゴースト・バルーン: 行＝作業フォルダの絶対パス。例 `D:\repos\emo2|D:\repos\mybal`。
  - シェル: 行＝`<ゴーストのフォルダ名>><シェルの作業フォルダの絶対パス>`。区切りの `>` はフォルダ名にもパスにも使えない字。例 `emo2>D:\repos\emo2-shell\master`。
- 名前は作業フォルダの末尾（`Path::file_name`・末尾の区切りは無視）。作れない（`D:\` 等）なら飛ばす。
- 行を飛ばす理由（`reason` の語）: `empty`（空の行）・`relative`（絶対パスでない）・`invalid`（制御文字・`<>"?*` を含む・シェルの行の `>` が無い／ゴーストのフォルダ名が空か区切りを含む・環境変数の行が UTF-8 でない）・`no_name`（末尾が無い）。
- 重複: 同じ種類で `same_folder_name` が同じ名前（シェルはゴーストのフォルダ名も同じ）なら、先の行を採り後の行を `Duplicate` で飛ばす（1.8）。
- 環境変数の値（`OsString`）は UTF-16 の `|` で行に分けてから、各行を UTF-8 へ直す（読めない行だけを `invalid` で飛ばす＝2.4）。

**Contracts**: Service [x]

```rust
pub struct AliasSpec { pub kind: AliasKind, pub key: &'static str, pub env: &'static str }
/// 3 本: (Ghost, "areka.alias.ghost", "AREKA_ALIAS_GHOST")・(Balloon, "areka.alias.balloon",
/// "AREKA_ALIAS_BALLOON")・(Shell, "areka.alias.shell", "AREKA_ALIAS_SHELL")。
pub const ALIAS_SPECS: [AliasSpec; 3];

pub enum AliasSkip {
    Unreadable { kind: AliasKind, row: String, reason: &'static str },
    Duplicate { kind: AliasKind, name: String, row: String, kept: PathBuf },
}

/// 種類ごとの出どころ（`from_env` が真なら記憶は見ていない）。
pub struct AliasOrigin { pub kind: AliasKind, pub from_env: bool, pub rows: usize }

pub struct DecodedAliases {
    pub aliases: Aliases,
    pub origins: [AliasOrigin; 3],
    pub skipped: Vec<AliasSkip>,
}

/// 種類ごとに env が Some なら env だけ、None なら memory を読む。I/O なし。
pub fn decode_aliases(env: [Option<OsString>; 3], memory: [Option<String>; 3]) -> DecodedAliases;

/// 書く前の検査（MCP の受け口用）。decode で飛ぶ行と、今フォルダが無い行（`missing`）を返す。
pub fn check_for_write(kind: AliasKind, value: &str) -> Result<(), Vec<RowRefusal>>;
pub struct RowRefusal { pub row: String, pub reason: &'static str }
```
- 事後条件: `aliases` の各種類は表の順（先の行が先）。`skipped` は表の順。
- 不変: 名前と先のフォルダの末尾はいつも同じ（自由な名前を持たない）。

#### AliasRead

| Field | Detail |
|---|---|
| Intent | 環境変数と記憶を読み、決めた並びにエイリアスを付ける唯一の口 |
| Requirements | 1.9, 2.1, 2.2, 6.6 |

**Contracts**: Service [x]

```rust
// roots/mod.rs（プロセスの環境変数と起動前の記憶を読むのはここだけ）
pub fn resolve_roots(app_profile_dir: &Path) -> Result<ResolvedRoots, RootError>;
// 変わる中身: Ok のとき read_alias_env・read_alias_memory → decode_aliases → vet_aliases →
// log_aliases → resolved.roots = resolved.roots.with_aliases(usable)
fn read_alias_env() -> [Option<OsString>; 3];
fn read_alias_memory(app_profile_dir: &Path) -> [Option<String>; 3]; // load_scope_raw(App) から 3 つの鍵
/// その種類の環境変数が在るか（MCP の受け口が 2.2 の判断に使う）。
pub fn alias_env_set(kind: AliasKind) -> bool;
```
- 呼び手は今どおり `install/startup.rs` の 1 か所。走行中に読み直さない（1.9）。

#### AliasReport

| `event` | level | 欄 | 要件 |
|---|---|---|---|
| `alias_table` | info | `kind`・`origin`（`env`／`memory`）・`var`・`rows` | 2.3 |
| `alias_row_skipped` | warn | `kind`・`row`・`reason`（`empty`／`relative`／`invalid`／`no_name`／`duplicate`）・`kept` | 1.6–1.8, 2.4 |
| `alias_unusable` | warn | `kind`・`name`・`dir`・`ghost`（シェル）・`reason`（`missing`／`no_descript`／`not_balloon`／`inside_root`） | 6.1–6.3 |
| `root_hidden_item`（既存） | info | `by` がエイリアスのフォルダ | 3.3 |
| `shell_alias_hides_shell` | info | `ghost`・`folder`・`hidden`・`by` | 5.2 |

- 記録の場面は起動の 1 回（`resolve_roots` と、`boot_config.rs` の起動の隠れの記録）。メニューを開くたびには出さない。

### areka-ghost

#### AliasLayer

| Field | Detail |
|---|---|
| Intent | 並びと別の欄にエイリアスを持ち、和・引き当て・バルーンの 3 段で先頭の段として探す |
| Requirements | 3.1–3.7, 4.1, 4.2, 6.1–6.4 |

**Responsibilities & Constraints**
- `BasewareRoots { roots, aliases }`。`new` はエイリアス無し。`with_roots` は並びだけを替えて層を持ち越す。`roots()`・`present()`・`ghost_stores()`・`balloon_stores()`・`user_root()` は並びだけを見る（3.7）。
- `union` は層の項目（表の順）を先に「見た」に入れてから根を走査し、同じ名前の根の項目を `Hidden { by: エイリアスのフォルダ }` で控える（3.2, 3.3）。層の項目は毎回 `catalog::ghost_at`／`balloon_at` で今のフォルダから読み直す（走行中に消えたら debug で飛ばす）。
- 層の項目の `GhostEntry.root`／`BalloonEntry.root` はエイリアスのフォルダそのもの。入れ先の答え（`install_root`・`CatalogDestinations`）は `without_aliases()` で作った並びで引くので、この値は入れ先に使われない。
- `vet_aliases` は起動の 1 回だけ、先が使えるかを見る（6.1–6.3）。加えて、先の実体（`std::fs::canonicalize`。Windows の `\\?\` の頭は自前で外す・新しい依存は足さない）と置き場の各項目（ゴースト・バルーンのフォルダ）の実体を比べ、同じ実体・その下（直下に限らない）・その上のどれかに当たるエイリアスを `inside_root` で飛ばす（6.7）。ジャンクションで置き場の項目を作業フォルダへ向けている場合も、置き場のゴーストの中を指すシェルのエイリアスも、ここで外れる。残ったエイリアスは実体のパスで持つので、`is_alias_origin` は綴りの比べのままで正しい。
- `balloons_for` は「ゴーストの中（同じ名前のエイリアスに隠れる）→ 和（エイリアスを含む・ゴーストの中の同じ名前は隠れる）」。`hidden` はエイリアスに隠れたゴーストの中の項目と、ゴーストの中に隠れた置き場の項目（4.1, 4.2）。

**Contracts**: Service [x] / State [x]

```rust
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Aliases {
    pub ghosts: Vec<PathBuf>,
    pub balloons: Vec<PathBuf>,
    pub shells: Vec<ShellAlias>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellAlias { pub ghost: String, pub dir: PathBuf }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasKind { Ghost, Balloon, Shell }

impl BasewareRoots {
    pub fn with_aliases(self, aliases: Aliases) -> Self;
    pub fn aliases(&self) -> &Aliases;
    /// 並びだけを替え、エイリアスの層を持ち越す。
    pub fn with_roots(&self, roots: Vec<BasewareRoot>) -> Self;
    /// インストールの入れ先を答える並び。エイリアスの層を落とす。
    pub fn without_aliases(&self) -> Self;
}

pub struct AliasUnusable { pub kind: AliasKind, pub name: String, pub ghost: Option<String>, pub dir: PathBuf, pub reason: &'static str }
/// 起動の 1 回だけ。使える行だけを残す（表の順のまま）。
pub fn vet_aliases(roots: &BasewareRoots, aliases: Aliases) -> (Aliases, Vec<AliasUnusable>);

/// エイリアス由来か: エイリアスのフォルダそのもの、またはエイリアスのゴーストのフォルダの下。
/// 綴りの比べ（`same_root` と同じ鍵・実体は見ない）。
pub fn is_alias_origin(roots: &BasewareRoots, dir: &Path) -> bool;

pub struct ShellHidden { pub ghost: String, pub folder: String, pub hidden: PathBuf, pub by: PathBuf }
pub struct Survey { pub ghosts: Vec<GhostEntry>, pub balloons: Vec<BalloonEntry>, pub hidden: Vec<Hidden>, pub shell_hidden: Vec<ShellHidden> }
```
- `catalog.rs` に crate の中の 1 フォルダ口 `ghost_at(dir) -> Result<GhostEntry, &'static str>`・`balloon_at(dir) -> Result<BalloonEntry, &'static str>`・`shell_at(dir, include_hidden) -> Result<ShellEntry, &'static str>`（理由は `missing`／`no_descript`／`not_balloon`／`hidden`）を置き、`scan_ghosts`・`scan_balloon_store`・`scan_shells` の本体をそれで書く（判定を 1 か所に保つ）。

#### ShellAlias

| Field | Detail |
|---|---|
| Intent | あるゴーストのシェルを「そのゴーストに結び付いたエイリアス → ゴーストの下の `shell\`」で並べ、名前から先を引く |
| Requirements | 5.1–5.6 |

**Contracts**: Service [x]

```rust
pub struct GhostShells { pub listed: Vec<ShellEntry>, pub hidden: Vec<ShellHidden> }
/// ゴーストのフォルダ名（`ghost_dir` の末尾）に結び付いたシェルのエイリアスが先。同じ名前の
/// `<ghost_dir>\shell\<名>` は隠れる。`include_hidden` が偽なら `menu,hidden` を除く。フォルダ名の順。
pub fn shells_for(roots: &BasewareRoots, ghost_dir: &Path, include_hidden: bool) -> GhostShells;

/// シェルの名前（None は既定のシェル名＝`default_shell_folder`）に当たる、このゴーストの
/// シェルのエイリアスのフォルダ。無ければ None。
pub fn shell_alias_dir(roots: &BasewareRoots, ghost_dir: &Path, name: Option<&str>) -> Option<PathBuf>;
```
- 結び付きはゴーストのフォルダの末尾と `ShellAlias.ghost` の `same_folder_name`（5.5, 5.6）。
- areka-runtime: `shell_candidates_in(roots, ghost_dir)` を足す（`shells_for(…, true)` と `shells_for(…, false)` の差で隠しの印＝今の `shell_candidates` と同じ作り）。`shell_candidates(ghost_dir)` はエイリアス無しのまま `offline_dump` のために残す。
- 呼び手の移し替え: メニュー（`menu/shell_frame.rs`）・切替の候補（`shell_balloon_switch.rs`）・readme の名指し（`readme/opener.rs`）・`updateother`（`update/desk.rs`）（5.3）。

#### ShellMountSlot

| Field | Detail |
|---|---|
| Intent | シェルの名前を運ぶ欄（`Option<&str>`）に、エイリアスのときは先の絶対パスを入れて、マウントの全部の道へ届ける |
| Requirements | 5.1, 5.3 |

**Responsibilities & Constraints**
- `resolve_with_shell(ghost_root, enc, Some(v))`: `v` が絶対パスならそのフォルダをシェルのフォルダにする。相対なら今どおり `ghost_root\shell\<v>`。`areka-placement`・`areka-runtime/assets.rs`・`areka-ghost/runtime.rs`・`switch_assets.rs` は欄を素通しするので変えない。kanade へ渡すシェル名（`runtime.rs` の `shell_folder`）と `LastShell`（`boot_seam.rs`）はシェルのフォルダの末尾＝エイリアスの名前になる（9.4）。
- `pub fn default_shell_folder(ghost_root: &Path, default_encoding: DefaultEncoding) -> Option<String>` を公開する（今の `default_shell_name` の規則そのまま・descript が読めなければ None）。`shell_alias_dir` が既定のシェルのエイリアスを引くのに使う。
- 欄を作る 4 か所（名前からエイリアスを引き、当たれば絶対パスの文字列にする）:
  1. `boot_resolve::decide_boot_shell(roots: Option<&BasewareRoots>, ghost_dir)` — 前回のシェルの名前がエイリアスに当たればその先、当たらなければ今の検査。前回が無ければ既定のシェル名のエイリアス。`ghost_session.rs` の 2 か所が `BootContext.roots` を渡す。
  2. `ghost_session_runtime.rs` の SHIORI の組み直し — `current_shell_folder()` の名前を引き直す。
  3. `reload.rs::reload_names` — 同上。
  4. `shell_balloon_switch.rs` の組み立ての依頼 `SwitchBuildRequest::Shell { folder }` — 候補のフォルダ名を引き直す。
- エイリアスの先は UTF-8 の文字列から来るので、欄の文字列へ戻すときに字は失われない。

### 本体 `crates/areka`

#### AliasIntake

| Field | Detail |
|---|---|
| Intent | MCP の `set_property` の受け口で、App の層のエイリアスの鍵だけを検査して決まった書き手で書く |
| Requirements | 1.2, 1.10, 2.2 |

**Responsibilities & Constraints**
- 当てる条件: `layer == app` かつ `rule_of(KEY_TABLE, 名前).matches` がエイリアスの 3 行のどれか（名前の大小の畳み方は鍵の表に任せる）。ほかの層のエイリアスの鍵は今の道（`Kvs::set`）で `FixedWriterOnly` として断られる。ほかの名前の道は変えない。
- 順: (1) その種類の環境変数が在れば書かずに断る（2.2）。(2) 書きの列の背景のスレッドで `check_for_write`（フォルダの在否を見るので UI スレッドで行わない）。断る行があれば書かずに理由を返す（1.10）。(3) 通れば `Kvs::put(App, [(正規の鍵, 値)])`。結果は今の `answer` の写しと同じ扱い（読み取りだけの走りは `Withheld`）。

**Contracts**: API [x]

| 場合 | 答え（`outcome`） | 記録 |
|---|---|---|
| 書けた | ok `written to the app layer; aliases take effect from the next start` | info `mcp_set_property_alias_written`（`kind`・`rows`） |
| 行を断った | ng `alias rows refused: <行> (<理由>); …` | info `mcp_set_property_alias_refused`（`kind`・`rows`） |
| 環境変数のあいだ | ng `the alias table is overridden by <変数名>; nothing was written` | info `mcp_set_property_alias_env_locked` |
| 控えた・失敗 | 今の `WITHHELD`・`FAILED` | 今のまま |

- 答えの文の正本は `doc/ssp-mcp/areka-tools.md` ⑻ の答えの表（3 行を足す）。

#### InstallGuard

| Field | Detail |
|---|---|
| Intent | エイリアス由来の項目を入れ先・上書きの先にしない |
| Requirements | 7.1–7.6, 9.2, 9.3 |

**Responsibilities & Constraints**
- 入れ先（7.1, 7.2）: `CatalogDestinations::new` は `without_aliases()` で作った並びから一時の置き場を除いて作り直す＝エイリアスが落ち、すでにある物の引き当ても新しい物の根も置き場だけで決まる。元の並び（エイリアス付き）を欄に持ち、`with_running` は起動中のゴーストがエイリアス由来なら宛先に使わない（`<作業フォルダ>` の 2 つ上を根とみなさない）。
- 判断（`judge.rs`・fs を読まない）:
  - `destination_of`: 今のゴーストがエイリアス由来（`is_alias_origin(&facts.roots, &facts.dir)`）なら `Elsewhere`（降ろして上書きする一周へ入らない＝7.4）。
  - `alias_target_refused(manifest, facts) -> bool`: `Shell`・`Supplement` で、今のゴーストがエイリアス由来なら真（7.5）。
- 手続き（`procedure.rs`）: 照合が `Accepted` の直後・利用条件の前に `alias_target_refused` を見る。真なら warn `install_alias_target_refused`（`archive`・`kind`・`ghost`・`dir`）を残し、`OnInstallFailure` を Reference0＝`unsupported` で送り、`ArchiveEnd::Failed(FailureWord::Unsupported)` で終える（`fail()` の `error!` は使わない＝意図した断りなので warn）。
- 入れた後（`worker.rs`）: 入れたゴースト・バルーンが同じ名前のエイリアスに隠れる、または入れたシェルが今のゴーストのシェルのエイリアスに隠れるとき、info `installed_hidden_by_alias`（`kind`・`folder`・`installed`・`by`）（7.3, 7.6）。入れた直後の切替と `lastinstalled` は今どおり和から引く＝エイリアスを指す（7.3）。

**Contracts**: Service [x] / Event [x]
- 送るイベント: `OnInstallFailure`（Reference0＝`unsupported`）。`OnInstallBegin` は今どおり書庫の手続きの最初に送られている。

#### UpdateGuard

| Field | Detail |
|---|---|
| Intent | エイリアス由来の対象の更新を、通信も書き込みもせずに失敗として知らせる |
| Requirements | 8.1–8.8, 9.2, 9.3 |

**Responsibilities & Constraints**
- `TargetSpec` に `alias: bool` を足す。`desk.rs` の `target()` が `is_alias_origin(&here.roots, &dir)` で付ける。`updateother` のシェルは `shells_for(&here.roots, &here.ghost_dir, false).listed` から引く。
- `run_target` の頭（`homeurl` の確かめの前）: `alias` なら info `update_target_refused_alias`（`kind`・`name`・`dir`・`reason="alias"`）→ `names.begin`（`begin_refs`）→ `names.failure`（`failure_refs("readonly", None, tail)`）→ `done(spec, failed("readonly", None))`。`Begin` が閉じた答えなら今どおり `Abandoned`。
- 総括（8.4）は今の `summary_refs` が `TargetEnd::Failed` から `NG`＋`readonly` を作る。ほかの対象は同じ一回の中で今どおり回る（8.6）。読み取りだけの走りは受付で先に断るので、この腕へは届かない（8.7）。メニューの「ネットワーク更新」の可否（`can_update`）は変えない（8.8）。

**Contracts**: Event [x]
- 送るイベント（対象ごと）: ゴースト＝`OnUpdateBegin` → `OnUpdateFailure`、シェル・バルーン＝`OnUpdateOtherBegin` → `OnUpdateOtherFailure`。Reference0＝`readonly`、Reference3＝種別、Reference4＝理由（`failure_refs` の今の形）。
- 一回の終わり: `OnUpdateResultEx` を 1 回、スクリプトが無ければ `OnUpdateResult`（今の仕組み）。

#### ReadmeSection
- `dist/README.txt` の「■ 置き場（ゴーストとバルーンを置くフォルダ）」の節の後に「■ 開発中のフォルダをそのまま使う（エイリアス）」を足す。中身: 目的・3 つの鍵と `set_property`（App の層）での書き方・3 つの環境変数と書式（`|` 区切り・シェルは `ゴーストのフォルダ名>フォルダ`）・作業フォルダの名前がそのまま名前・絶対パスだけ・次の起動から・同じ名前の入っているものを隠す・バルーンの 3 段・インストールと更新は書き込まない（更新は失敗として知らされる）・`profile/` を `.gitignore` に入れる（SSP の `profile/` と同じ）・シェルの `alias.txt`（面の別名）とは別物（10.1–10.4）。ほかの節は変えない（10.5）。

## Data Models

### Domain Model
- **エイリアスの表**: 種類ごとに 1 本の文字列（App の層）。行の順が優先の順（重複は先が勝つ）。
- **エイリアスの層**（`Aliases`）: 起動のときに決まる値。`BasewareRoots` が持ち、`with_roots` で持ち越し、`new` で落ちる。
- **不変**: (1) エイリアスの名前＝先のフォルダの末尾。(2) 層は並び（`roots()`）に現れない。(3) 入れ先を答える並びに層は無い。(4) 走行中に層は変わらない。

### Physical Data Model（App の層の記憶）

| 鍵 | 値の例 | 住み場所 | 名前で書けるか |
|---|---|---|---|
| `areka.alias.ghost` | `D:\repos\emo2\|D:\repos\foo` | ファイル（App） | 断る（`FixedWriterOnly`・MCP の受け口だけが決まった書き手で書く） |
| `areka.alias.balloon` | `D:\repos\mybal` | 同上 | 同上 |
| `areka.alias.shell` | `emo2>D:\repos\emo2-shell\master` | 同上 | 同上 |

（表の `\|` は Markdown の表のための逃がしで、値の字は `|`。）

| 環境変数 | 置き換える鍵 |
|---|---|
| `AREKA_ALIAS_GHOST` | `areka.alias.ghost` |
| `AREKA_ALIAS_BALLOON` | `areka.alias.balloon` |
| `AREKA_ALIAS_SHELL` | `areka.alias.shell` |

## Error Handling

### Error Strategy
- 読み（起動）: 行・先の不備はすべて縮退（warn＋その行を飛ばす）。起動を止めず、箱も出さない（6.6）。根が決まらない失敗は今の告知の道のまま。
- 書き（MCP）: 信頼の境で検査し、断りは理由つきで答える。書けない失敗は今の `FAILED`・控えは `WITHHELD`。
- 断り（インストール・更新）: 意図した断りなので warn／info で残し、ゴーストへ正典のイベントで知らせる。

### Monitoring
- 起動の記録で、表の出どころ（`alias_table`）・飛ばした行・使えない先・隠れ（`root_hidden_item`・`shell_alias_hides_shell`・`ghost_balloon_hides_root`）が 1 回ずつ出る。

## Testing Strategy

すべて実 GPU・実機の要らない決定論テスト。一時のフォルダは `temp_path_kit`（ワークツリーの `target\` の下）を使う（11.5）。

- **Unit（areka-session `roots/alias_tests.rs`）**
  - 3 種類の書式: 末尾が名前・`D:\` は `no_name`・相対は `relative`・`<>"?*` は `invalid`・シェルの `>` 無しは `invalid`・空の値は 0 行（1.1, 1.6, 1.7）。
  - 同じ名前（大小違い・シェルはゴーストも同じ）の 2 行は先が勝ち `Duplicate`（1.4, 1.8）。
  - 環境変数が在る種類は記憶を見ない・無い種類は記憶・空の環境変数は 0 行で記憶を見ない（2.1, 11.4）。UTF-8 でない行だけ飛ぶ（2.4）。
  - `check_for_write` は相対・無いフォルダを理由つきで返す（1.10）。
- **Unit（areka-ghost `catalog_roots_tests.rs`・`catalog_roots_ghost_balloon_tests.rs`）**
  - ゴースト・バルーンのエイリアスが同じ名前の置き場の項目を隠し、`list_*`・`find_*`・`survey` がエイリアスを返し、`Hidden.by` がエイリアスのフォルダ（3.1–3.4, 11.1）。
  - `roots()` にエイリアスが出ない・`with_roots` が層を持ち越す・`new` は落とす・`install_root` はエイリアスに隠れた置き場の根を答える（3.7, 7.2）。
  - `vet_aliases`: 無いフォルダ・descript 無し・`type` が balloon 以外は飛ばされ、同じ名前の置き場の項目が見える（6.1–6.4, 11.3）。置き場の項目と実体が同じ・その下（置き場のゴーストの中のシェル）・その上のエイリアスは `inside_root` で飛ぶ。ジャンクションの場合も 1 本（ジャンクションは `cmd /c mklink /J` で作る・管理者の権限は要らない）（6.7）。
  - `without_aliases()` がエイリアスの層を落とし、`install_root` がエイリアスに隠れた置き場の根を答える（7.1, 7.2）。
  - `balloons_for` の 3 段: エイリアスがゴーストの中を隠し、ゴーストの中が置き場を隠す（4.1, 4.2）。
  - `shells_for`: 結び付いたゴーストだけ・同じ名前のゴーストの下のシェルを隠す・`menu,hidden` を除く・ゴーストがエイリアスでも置き場でも効く（5.1, 5.2, 5.4–5.6）。`shell_alias_dir` は名前と既定のシェル名の両方で引ける。
  - `is_alias_origin`: エイリアスのフォルダ・その下・無関係なフォルダ・大小違いの綴り。
- **Unit（areka-parsers `resolve_shell_tests.rs`・areka-sylphya）**
  - シェルの欄の絶対パスがそのフォルダを選ぶ・相対は今どおり・`default_shell_folder` の既定の規則。
  - 鍵の表: 3 行が `Home::File`＋`FixedWriterOnly`。`load_scope_raw` が根の無いときに空・書いた名前と値を返す（1.2, 1.11）。
- **Integration（本体）**
  - `set_property_alias_tests.rs`: App の層で書けて App の記憶に残り `get_property` で読める・不正な行は理由つきで断り何も書かない・環境変数のあいだは断る・ghost の層の同じ鍵は `FixedWriterOnly` で断る（1.2, 1.3, 1.10, 1.11, 2.2）。
  - `install/procedure_alias_tests.rs`（偽の `InstallPorts`）: エイリアスのゴーストが動いているときのシェル・追加ファイルは `OnInstallFailure`＝`unsupported` で何も書かない・同じ名前のゴーストの `.nar` は置き場の根へ入る（`overwrite_running` を呼ばない）・入れた物が隠れる info（7.1–7.6, 11.2）。`destination_tests.rs` 相当の判断は `judge` の単体で見る。`destination_tests.rs` に 1 本足す: エイリアス付きの並びで作った `CatalogDestinations` は、起動中のゴーストがエイリアスでもエイリアスの下を答えない。
  - `update/procedure_alias_tests.rs`（`procedure_test_support.rs` の偽の口）: エイリアスの対象は `run_engine` を呼ばず `Begin` → `Failure(readonly)`・総括 Ex の欄が `NG`＋`readonly`・同じ一回のほかの対象は今どおり（8.1–8.6, 11.2）。`desk_resolve_tests.rs` で `alias` の印と `updateother` のシェルのエイリアス。
  - `boot_resolve_tests.rs`: 前回のシェルの名前・既定のシェル名がエイリアスに当たれば絶対パスを返す（5.3）。
  - `shell_balloon_switch_tests.rs`: エイリアスのシェルへの切替の依頼の欄が絶対パス（5.3）。
- **回帰の見直し**: `boot_config_last_resort_tests.rs`・`ghost_switch_last_resort_tests.rs`（エイリアス無しのままなので変わらない見込み・4.3）、`set_property_tests.rs` の答えの表の読み（表に足す 3 行が今のテストの読み方を壊さないこと）。

## Security Considerations
- MCP の `set_property` は信頼の境。エイリアスの鍵は App の層・検査を通った値だけを決まった書き手で書く。ゴーストの台本・SHIORI からは鍵の表の方針で書けない（1.11）＝ゴーストが利用者のフォルダを areka に読ませる道を作らない。
- 作業ツリーへの書き込みは areka 自身の記憶（`profile/areka/`）だけ（9.1）。インストール・更新・写しは構造と断りの 2 重で止める。

## Open Questions / Risks

設計の議論で確定した事項（2026-12-07・全議題を推奨案で確定）:

1. **作業フォルダの守りの比べ方**: 起動の `vet_aliases` で先の実体（`canonicalize`）と置き場の各項目の実体を比べ、同じ・その下・その上に当たるエイリアスを `inside_root` で飛ばす（要件 6.7）。ジャンクションと、置き場のゴーストの中を指すシェルのエイリアスもここで外れる。残ったエイリアスは実体のパスで持つので、`is_alias_origin` は綴りの比べのまま。
2. **入れ先からエイリアスを落とす口**: `install_root`・`CatalogDestinations::new` は `without_aliases()` で作る（暗黙に `BasewareRoots::new` が落とす働きに頼らない）。`destination_tests.rs` に、エイリアス付きの並びでもエイリアスの下を答えないテストを 1 本足す。
3. **鍵の表の数のテスト**: 方針（ファイルの行は全部 `FixedWriterOnly`）と方針のテストは変えず、`production_table_has_12_file_rows_and_4_fast_rows` の数だけ 12 → 15 に改める。
4. **環境変数の行の区切り**: 記憶と同じ `|`（書式を 1 つにし、読む関数も 1 本）。`cmd.exe` の引用符の要ることを説明書に書く。
5. **シェルの行の書式**: `<ゴーストのフォルダ名>><作業フォルダ>`。
6. **更新の断りの順**: `homeurl` の確かめより前に断り、ukadoc に合わせて `OnUpdate(Other)Begin` → `OnUpdate(Other)Failure`（`readonly`）。
7. **書く時点の検査の範囲**: 空・相対・使えない字・名前が作れない・今フォルダが無い行を理由つきで断る。重複と descript の形は書く時点では見ない（起動で先が勝つ・warn）。
8. **環境変数のあいだの `set_property`**: その種類の環境変数が在れば書かずに断り、効いている変数名を答える。
9. **`doc/ssp-mcp/areka-tools.md` の答えの表**: ⑻ の答えの表に 3 行だけ足す。同じウェーブの `mcp-user-response` も同じ文書に新しいツールの節を足すので、触るのは ⑻ の表の行だけにし、マージで重なりを確かめる。
10. **一覧の並べ方**: シェルの一覧はエイリアスとゴーストの下を合わせてフォルダ名の順、バルーンの候補は今の並べ方（ゴーストの中が先・エイリアスを含む和が後）。印は付けない。

Risks:
- `switch_assets.rs`（`windows` を使う）がシェルの欄を素通しするだけであることは読んで確かめたが、実装の最初のタスクで切替の決定論テストで固める。
- 並びを作り直す所が今後増えて `BasewareRoots::new` を使うと、エイリアスが黙って落ちる。`with_roots` の存在と Revalidation Triggers で見張る。
- `--ghost <絶対パス>` で起こしたゴーストと同じ名前のエイリアスがあると、メニューのゴースト枠はエイリアスを出す（起動中のゴーストは直に指したフォルダのまま＝3.6）。
