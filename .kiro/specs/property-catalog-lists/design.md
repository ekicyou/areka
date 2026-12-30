# Design Document

> 実物の確認は 2026-12-23・`261ec32`（ソースは main `4a5ba9dd` と同じ）。コードは関数名・型名とファイルパスで指す。
> 文書だけのウェーブで書いた。`cargo` は走らせておらず、SSP の新しい実測も無い。確かめていない点は「未確認」と書く。
> 比べた案と、設計のための読み取りの記録は `research.md` の 9 節から後ろに置く。

## Overview

**Purpose**: ゴーストの作者が、台本と辞書から `ghostlist`・`activeghostlist`・`balloonlist` を読み、入っているゴースト・起きているゴースト・入っているバルーンの名前や場所を得られるようにする。値の元が無い正典の名前は、何を待っているかをコードの表から引けるようにする。

**Users**: SSP 向けのゴーストの作者（`\![get,property,…]`・`%property[…]`・SHIORI の `GetProperty`）、MCP の `get_property` を使う自動試験、ukadoc の対応状況を追う開発者。

**Impact**: 3 つの一覧の写しを 1 つ持つ部品 `GhostLists` を `areka-runtime` に足す。読み手は写しだけを読む。ゴーストを起こす手順に「読み口ができた直後、SHIORI と台本を起こす前に読み手を登録する」段を足す。

### Goals

- 82 の名前の形（`ghostlist` 34・`activeghostlist` 31・`balloonlist` 17）に値を出し、どの道で読んでも同じ答えにする。
- 起動の最初の台本と、読み込みの途中の SHIORI にも、自分自身を含む一覧を返す。
- 値の元が無い 49 の名前を、待っている機能と一緒に 1 つの表へ登記する。

### Non-Goals

- UUID の計算・照合と、`uuid`・`uuid_base`・`metainfo`・`githubrepo` の値（`ghost-uuid`）。
- `username`・`update_result`・`update_time`・`menu` の群・`shiori.変数名` の値。
- `system.*`・`currentghost.*` の値、`.ext` のイベントを送ること。
- 目録のほかの読み手（メニュー・切り替え・インストール）を写しへ載せ替えること。

## Boundary Commitments

### This Spec Owns

- 一覧の写し `GhostLists`（入っているゴースト・入っているバルーン・起きているゴースト）と、それを新しくする手順。
- 一覧の項目の照合の決まり（パス → 名前 → 本体側名）と、項目の値の文字への直し方。
- 3 つの一覧の読み手と、その登録。
- 起こす前に読み手を登録する口（`BootHooks::on_reader`）。
- 起きているゴーストの選び方 `running_sessions`（MCP の `get_active_ghost_list` も使う）。
- 一覧用に descript を読む `catalog_listed`（型 `ListedItem`・`ListedValues`）。
- 3 つの一覧の括弧の中の、数字だけの文字の読み方（`key.rs`）。
- 待っている名前の表 `PENDING_PROPS`。
- 網羅台帳の本 spec の行、`doc/compat-architecture.md` 8 節の該当の行。

### Out of Boundary

- 目録の素性 `Identity`・`GhostEntry`・`BalloonEntry` の欄。1 つも足さない（広げるのは `ghost-material-metadata`）。
- 括弧の中の英字を小文字にする扱い（`ghost-uuid` が直す）。
- 根とエイリアスの決め方、同じフォルダ名の隠れの決まり（`catalog_roots` の今の決まりを使うだけ）。
- 席を振る・降ろす手順、MCP の `ghost_name` の照合の決まり。
- 今ある `currentghost.*` の読み手の登録の時期。

### Allowed Dependencies

- 依存の向きは今のまま: `areka-sylphya`・`areka-sakura`・`areka-parsers` → {`areka-ghost`, `areka-placement`} → `areka-runtime` → `areka-session` → `areka`。`areka-placement` は `areka-ghost` に依存しない。右のクレートが左を使う。逆は使わない。
- `Cargo.toml` と `Cargo.lock` は変えない。
- 読み手（`PullSource`）の中で行ってよいのは、短い読み取りの鍵と文字の比べだけ。ファイル・World・ほかのアクターに触れない。
- `areka-sylphya` は一覧の中身を知らない。知るのは「3 つの根の括弧は名前で引く」ことだけ。

### Revalidation Triggers

- `ListedValues` の欄か `find_item` の順が変わる（`ghost-uuid` は両方に足す）。
- `parse_dotted` の数字だけの括弧の扱いか、小文字化が変わる。
- `running_sessions` の条件（実行系を持つ席）が変わる。
- ゴーストのフォルダへ書く新しい経路が増える（`rescan` を呼ぶ点を足す）。
- ゴーストの起動の入口が増える（`begin_boot` と `on_reader` を渡す）。
- `catalog_roots` の和の決まりか、descript の置き場の決まり（`master-folder-resolve`）が変わる。

## Architecture

### Existing Architecture Analysis

- **読む道**: MCP・`\![get,property]`・`%property[]`・SHIORI の 4 つは、どれも `SylphyaReader` を通る。3 つの一覧の根は鍵の表の `Root` の行に当たり、番人に値が無ければ登録された読み手へ届く。登録の表は読み口の複製どうしで共有されるので、1 回の登録が 4 つの道に効く。書き込みは今も `NotSettable` で断られる。
- **読み手の約束**: ほかのスレッドの返事を待たず、遅れもしない（`areka-sylphya/src/pull.rs`）。読むたびにフォルダを走査する形は取れない。
- **起動の順の不足**: `areka-ghost` の `boot_wired` は、sylphya の読み口を作り、SHIORI・kanade・台本の順にスレッドを起こして `KanadeMsg::Boot` を送る。`areka-session` が読み手を登録するのは、そこから戻った後である。席が据わるのはさらに後になる。
- **目録の和**: `catalog_roots` の `union` は項目の型を選ばない。フォルダ 1 つの読み方と、項目からフォルダ名を取る関数を渡せば、同じ隠れと並びの決まりで別の型の一覧を作れる。
- **根の遅さへの備え**: 根の並びを変えたときの記録は、落ちた NAS で UI を止めないようスレッド `roots-log` で走査している（`areka/src/roots/edit.rs`）。

### Architecture Pattern & Boundary Map

**選んだ形**: 写しを 1 つ持ち、出来事が起きた所が新しくする。読み手は写しの `Arc` を 1 回だけ取って答える。

```mermaid
graph LR
    subgraph sylphya
        Key[key 数字だけの括弧]
        Pull[PullRegistry]
        Pending[PENDING_PROPS]
    end
    subgraph ghost
        Listed[catalog_listed]
        Icon[ghost_icon]
        Boot[runtime boot_wired]
    end
    subgraph runtime
        Lists[GhostLists 写し]
        Switch[frame switch]
    end
    subgraph session
        Reader[ListReader]
        Glue[ghost_lists boot]
        Seats[ghost_seats running_sessions]
    end
    subgraph app
        Workers[install と update のスレッド]
        Roots[roots edit]
        Mcp[mcp resolve]
    end
    Lists --> Listed
    Listed --> Icon
    Glue --> Lists
    Glue --> Seats
    Glue --> Boot
    Boot --> Pull
    Reader --> Lists
    Reader --> Pull
    Workers --> Lists
    Roots --> Lists
    Switch --> Lists
    Mcp --> Seats
```

**決めたこと**

| # | 決め | 理由 |
|---|---|---|
| D1 | 3 つの一覧を 1 つの写し `ListsSnapshot` にまとめ、`Arc` ごと差し替える | 1 回の読みが必ず 1 つの時点になる（5.6） |
| D2 | 一覧用の descript の値は、`Identity` に足さず、新しい型 `ListedValues` が持つ。フォルダ 1 つにつき descript を 1 回だけ読む | `ghost-material-metadata`・`ghost-uuid` と型を取り合わない。`GhostEntry` を組む 13 か所のテストを触らない |
| D3 | 数字だけの括弧は、`parse_seg` で先頭の区切りが 3 つの根のときだけ `ByName` にする | ほかの名前の読み方が変わらない。`ghost-uuid` が直すのは小文字化の行だけになり、重ならない |
| D4 | 走査は、起動・切り替えでは UI のスレッドで `Boot` の前に行う。インストール・更新・写しではその背景のスレッドで行い、根の並びの変更では `roots-log` で行う | 起動は台本より前に終わっている必要がある。ほかは、書いたスレッドが次の知らせを送る前に終えられる |
| D5 | 自分を指す印は、席の番号でなくゴーストのフォルダ | 起こす途中は席の番号が無い。同じゴーストは 2 つの席で起きない（`seat_running` が断る） |
| D6 | 読み手の登録は、起動の入口に渡す `on_reader` で行う | SHIORI のスレッドより前に済む（5.4）。`GhostBootOptions` の欄を増やすと、組み立てる約 40 か所を触る |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 本体 | Rust（今の版） | 全部 | 新しい依存は無い |
| 状態 | `std::sync::{Arc, RwLock, Mutex}` | 写しの共有 | 毒された鍵は中身で続ける（`pull.rs` と同じ） |

## File Structure Plan

### Directory Structure

```
crates/areka-sylphya/src/
├── key_list_digits_tests.rs      # 3 つの一覧の数字だけの括弧
└── vocab/
    ├── pending.rs                # 値の元を待つ 49 の名前と、待っている機能
    └── pending_tests.rs
crates/areka-ghost/src/
├── catalog_listed.rs             # 一覧用の descript の読みと、和の一覧
├── catalog_listed_tests.rs
├── ghost_icon.rs                 # icon をファイルに解く（areka から移す）
└── ghost_icon_tests.rs           # icon_image_tests.rs の解く部分を移す
crates/areka-runtime/src/
├── ghost_lists.rs                # 写し GhostLists・ListsSnapshot と、新しくする口・folder_key
└── ghost_lists_tests.rs
crates/areka-session/src/
├── ghost_lists.rs                # 下の 3 つのモジュールの宣言
└── ghost_lists/
    ├── find.rs                   # 照合と、項目の値の文字（純粋）
    ├── find_tests.rs
    ├── reader.rs                 # 82 の形の表・ListReader・登録
    ├── reader_tests.rs
    ├── boot.rs                   # World との結線（begin_boot・settle・on_reader）
    └── boot_tests.rs             # 起動・切り替え・失敗・最初の台本
crates/areka/src/mcp/
└── property_lists_tests.rs       # 2 体・get_active_ghost_list との比べ・道どうしの一致
```

### Modified Files

- `crates/areka-sylphya/src/key.rs`（429 行） — `parse_seg` の数字だけの枝。冒頭の表に 1 行。
- `crates/areka-sylphya/src/vocab/mod.rs` — `pub mod pending`。
- `crates/areka-sylphya/src/vocab/dotted.rs`（459 行） — `EXT_EVENT_GET`・`EXT_EVENT_SET` の説明文に Reference を書く。URL の行は足さない。
- `crates/areka-ghost/src/catalog.rs`（636 行） — `balloon_at` から descript を読む部分を切り出し、`descript_of`・`master_descript`・`THUMBNAIL_FILE` を `pub(crate)` にする。
- `crates/areka-ghost/src/catalog_roots.rs`（605 行） — `union`・`alias_entries` を `pub(crate)` にする。
- `crates/areka-ghost/src/runtime_gate.rs`・`runtime.rs`（891 行） — 引数 `gate` を `BootHooks` に替え、`spawn_ghost_sylphya` の直後に `on_reader` を呼ぶ。`runtime.rs` は 5 行前後の増。
- `crates/areka-ghost/src/lib.rs` — モジュールと再公開。
- `crates/areka-ghost/src/runtime_gate_tests.rs`・`runtime_layer_root_tests.rs` — `BootHooks` へ書き換える（3 か所）。`runtime_gate_tests.rs` には登録の順のテストも足す。
- `crates/areka-runtime/src/skin_switch.rs`・`assets.rs` — `balloon_names` の中の `path` の組み立てを公開の関数 `folder_prop_path` へ出し、両方で使う。
- `crates/areka-session/src/ghost_session.rs`（763 行） — `boot_wired` と、倒れ先の `boot_ghost` で `begin_boot`・失敗のときの `settle`。
- `crates/areka-session/src/ghost_session_runtime.rs` — `rebuild_runtime_in_place` で同じ 2 つ。
- `crates/areka-session/src/runtime_boot.rs` — `boot_runtime` が `BootHooks` に `on_reader` を渡す。
- `crates/areka-session/src/ghost_seats.rs`（318 行） — `running_sessions` を足し、`same_folder` は `areka-runtime` の `folder_key` で比べる。`put_session`・`unseat`・`forget_session` の終わりで `settle`。
- `crates/areka-session/src/seat_closing.rs` — `take_down_seat` が知らせを送る直前に `drop_active`。
- `crates/areka-session/src/ghost_switch_boot.rs` — `take_down` の終わりで `settle`。
- `crates/areka-session/src/reload.rs`（847 行） — `reload_names` で `refresh_ghost`。
- `crates/areka-runtime/src/frame/switch.rs`（988 行） — `set_current_balloon` が書き換えた後と、`reload_skin_applied` がバルーンで真を返す前に、`refresh_balloon` をその場で呼ぶ。どちらも `raise_changed` より前になる。World から資源を引く部分は `ghost_lists.rs` の `balloon_changed` に置き、ここに足すのは呼び出しと `use` の 3 行だけにする。
- `crates/areka-session/src/switch_copy.rs`・`ghost_switch_entry.rs`・`ghost_call.rs` — 写しのスレッドへ `GhostLists` を渡し、写し終えたら `rescan`。
- `crates/areka-runtime/src/lib.rs`・`crates/areka-session/src/lib.rs` — どちらにも `pub mod ghost_lists`。使う側は `GhostLists` を `areka_runtime::ghost_lists` から直に引く。
- `crates/areka/src/install/{worker,desk}.rs` — `spawn_worker` に `GhostLists` を渡し、`install_into` の後で `rescan`。
- `crates/areka/src/update/{worker,mod}.rs` — `UpdateJob`・`KanadePorts` に `GhostLists`。`worker_tests.rs` は今 974 行で、欄の 2 行だけを足す。新しいテストは別のファイルに置く。
- `crates/areka/src/roots/edit.rs` — `apply` で `set_roots`、`roots-log` の `work` の閉包に `GhostLists` を持たせて `rescan`。
- `crates/areka/src/mcp/resolve.rs` — `active` が `running_sessions` を使う。
- `crates/areka/src/reactor/{icon_image,seat_icons}.rs` — `resolve`・`IconUnusable` を `areka-ghost` のものへ替える。絵の読み（`decode`）は残す。
- `crates/areka-placement/src/zorder_property_deferral_tests.rs` — 走査する表に `PENDING_PROPS` を足す（6 本 → 7 本、公開の定数 9 本 → 10 本）。
- `doc/ukadoc-coverage/{ledger/property.toml,roadmap-draft.md,briefing-property.md,report/}`・`doc/compat-architecture.md` — 下の「台帳と文書」。

## System Flows

### 起動・切り替え

```mermaid
sequenceDiagram
    participant S as areka-session UI
    participant L as GhostLists
    participant G as areka-ghost boot_wired
    participant H as SHIORI と台本
    S->>L: begin_boot 席 フォルダ
    L->>L: 根を写して走査し 起こす途中のゴーストを載せる
    S->>G: boot_with_gate BootHooks
    G->>G: sylphya の読み口を作る
    G->>L: on_reader 読み手を登録
    G->>H: スレッドを起こし Boot を送る
    H->>L: 最初の読み 自分を含む一覧
    alt 起きた
        S->>L: 席を据えて settle
    else 起きない
        S->>L: settle 途中のゴーストを外す
    end
```

- `begin_boot` は起動の入口 3 つ（`ghost_session.rs` の `boot_wired`・倒れ先・`rebuild_runtime_in_place`）が、実行系を起こす直前に呼ぶ。引数の席が分かっていれば（切り替え・読み直し）その席の位置に、無ければ（1 体目・2 体目以降・呼び出し）並びの末尾に載せる。
- `settle` は World の席だけから起きている並びを組み直す。起こす途中の項目は引き継がない。このため、失敗のときに外す専用の処理は要らない。切り替え先が失敗して既定へ戻るときも、既定の起動が `begin_boot` からやり直す。
- 起こす途中は UI のスレッドが塞がっていて MCP は答えない。`get_active_ghost_list` との食い違いは外から見えない。起動に失敗したときだけ、すでに起きているゴーストの台本が、失敗するまでの間に途中のゴーストを一覧で見ることがある。
- SHIORI の読み込み中の読み（`GhostHostSink`）は `on_reader` の後に作る受け口を通るので、必ず登録の後になる。SHIORI がいつ聞くかの測りは要らない。

### 一覧を新しくする点

| 出来事 | 呼ぶ所 | スレッド | 行うこと |
|---|---|---|---|
| 起動・2 体目以降・呼び出し・切り替え・SHIORI の読み直し | 起動の入口 3 つ | UI | `begin_boot`（走査を含む・5.3） |
| 席を据えた・降ろした・忘れた | `put_session`・`unseat`・`forget_session`・`take_down`・`rebuild_runtime_in_place` の戻り | UI | `settle`（走査なし） |
| 1 体の終了を周りへ知らせる直前 | `take_down_seat`（`seat_closing.rs`） | UI | `drop_active`（走査なし） |
| ゴーストの descript の読み直し | `reload_names` が名前を替えられたとき | UI | `refresh_ghost`（1 フォルダ） |
| バルーンの切り替え・読み直し | `areka-runtime` の `frame/switch.rs` の 2 つ | UI | `refresh_balloon`（1 フォルダ） |
| インストール | `install_into` の戻り（成否を問わない）。起動中のゴーストへの上書きでは `gate.end()` の後、`Extracted` を頼む前 | `install` | `rescan` |
| 更新 | `prepare_target` が写したとき・`run_engine` の戻り | `update` | `rescan` |
| 書ける置き場への写し（切り替え・呼び出し） | 写しのスレッドが答えを送った後 | 写し | `rescan`（続く起動は `begin_boot` が走査するので待たせない。予約が下りたときのための走査） |
| 根の並びの変更 | `apply` → `roots-log` | UI で `set_roots`、`roots-log` で記録より先に `rescan` | 走査は UI を止めない |
| エイリアスの変更 | 起動のときに読む | − | 次の areka の起動で効くので、実行中の点は無い |

- インストールと更新の知らせの台本は、同じ背景のスレッドが `rescan` の後に頼む。よって知らせの台本は新しい一覧を読む。窓口の `DeskAsk::OrderDone` を待つ形にすると、知らせの台本に間に合わない。
- `take_down_seat` は `OnOtherGhostClosed` を送ってから `unseat` を呼び、その順は今のテストが固定している。知らせを受けた台本が終わったゴーストを一覧に見ないよう、送る直前に `drop_active` で外す。`unseat` の `settle` は残す。
- プロセスの終了で全部の席を取り出す `take_seats_for_exit` では `settle` しない。その後に始まる台本が無い。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.5 | 入っているものの数と並び | catalog_listed, GhostLists | `listed_ghosts`, `listed_balloons` | 新しくする点 |
| 1.3, 1.6 | 起きている数・順・MCP との一致 | ghost_seats, ghost_lists/boot, mcp/resolve | `running_sessions` | 起動・切り替え |
| 1.4, 1.9 | 番号で引く・範囲の外 | find, reader | `Lookup::Index` | − |
| 1.7, 1.8, 1.10 | `current` | find, reader | `Lookup::Current`（自分のフォルダ） | − |
| 1.11, 1.12 | 項目名の無い名前・`balloonlist.current` | reader | 登録しない形は値なし | − |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.9, 2.10 | 名前・本体側名・パスの照合 | find | `find_item` | − |
| 2.6, 2.7, 2.8 | 数字だけの括弧 | key | `parse_dotted` | − |
| 2.11 | UUID の照合をつなぐ所 | find | `find_item` の最後の段（後に着地した方が足す） | − |
| 3.1, 3.2, 3.3, 3.4 | descript の値・無い値は空 | catalog_listed, find | `ListedValues`, `item_text` | − |
| 3.5, 3.6 | `path`・`index` | find | `folder_prop_path`, `item_text` | − |
| 3.7, 3.8, 3.9 | `thumbnail`・`icon` | catalog_listed, ghost_icon, reader | `ListedItem::{thumbnail,icon}` | − |
| 3.10, 3.11 | 値の元が無い項目 | reader | 登録しない形は値なし | − |
| 3.12 | `currentghost.balloon` との一致 | catalog_listed, GhostLists, frame/switch | `refresh_balloon`, `folder_prop_path` | 新しくする点 |
| 4.1, 4.3 | どの道・どのゴーストでも同じ | GhostLists, reader | `register_lists` | − |
| 4.2, 4.4, 4.5 | 値なしの形・書き込み・ほかの名前 | 変えない（今の読み口と鍵の表） | − | − |
| 5.1 | 顔ぶれの新しさ | ghost_lists/boot | `begin_boot`, `settle`, `drop_active` | 起動・切り替え |
| 5.2, 5.3 | 一覧の新しさ | GhostLists と各出来事 | `rescan`, `set_roots` | 新しくする点 |
| 5.4 | 最初の台本と読み込み中の SHIORI | BootHooks, ghost_lists/boot | `on_reader`, `begin_boot` | 起動・切り替え |
| 5.5, 5.6 | 待たない・1 つの時点 | GhostLists, reader | `snapshot` | − |
| 5.7 | 起きているゴーストの値の時点 | ghost_lists/boot | `settle`, `refresh_ghost` | 新しくする点 |
| 5.8 | 読めない descript | catalog_listed | 今の `read_descript` の扱い | − |
| 6.1, 6.2, 6.5, 6.7 | 49 の名前の登記 | pending | `PENDING_PROPS`, `Awaits` | − |
| 6.3, 6.6 | 登記した名前は値なし・`.ext` は送らない | 変えない（登録が無ければ値なし） | − | − |
| 6.4 | サウンドの 18 葉 | 変えない（`SOUND_PROP_NAMES`） | − | − |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6 | 台帳と互換の文書 | 台帳と文書 | − | − |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8 | 決定論のテスト | Testing Strategy | − | − |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| key | areka-sylphya | 3 つの根の数字だけの括弧を名前と読む | 2.6, 2.7, 2.8 | − | Service |
| pending | areka-sylphya | 値の元を待つ名前の表 | 6.1, 6.2, 6.5, 6.7 | dotted (P2) | State |
| catalog_listed | areka-ghost | フォルダ 1 つを一覧の項目として読む | 1.1, 1.2, 1.5, 3.1–3.4, 3.7–3.9, 5.8 | catalog_roots (P0), ghost_icon (P1) | Service |
| ghost_icon | areka-ghost | `icon` をファイルに解く | 3.8, 3.9 | areka-sakura (P0) | Service |
| BootHooks | areka-ghost | 起こす前に読み口を渡す | 5.4 | runtime (P0) | Service |
| GhostLists | areka-runtime | 写しと、新しくする口 | 4.1, 4.3, 5.2, 5.3, 5.5, 5.6 | catalog_listed (P0) | State |
| find | areka-session | 照合と値の文字 | 1.4, 1.7–1.10, 2.1–2.5, 2.9–2.11, 3.1–3.9 | GhostLists の型 (P0) | Service |
| reader | areka-session | 形の表と読み手 | 1.3, 1.11, 1.12, 3.10, 3.11, 4.1 | find (P0), areka-sylphya (P0) | Service |
| ghost_lists/boot | areka-session | World との結線 | 1.6, 5.1, 5.4, 5.7 | ghost_seats (P0), BootHooks (P0) | Service |

### areka-sylphya

#### key（数字だけの括弧）

- `parse_seg(seg, at)` の数字だけの枝で、`at == 0` かつ名前が `ghostlist`・`activeghostlist`・`balloonlist` のどれかなら `Selector::ByName(括弧の中の文字)` を返す。3 つの名前は `key.rs` の中の非公開の定数に置く。
- 後の区切り（`ghostlist.index(0)`）と、ほかの根（`scope(0)`・`headlinelist(0)`）は今のまま。
- 正準の文字は `ghostlist(007)` のままになり、読み直しても同じ形になる。`resolve_dotted_str` の中で 2 回解釈されても答えは変わらない。
- **`ghost-uuid` との分担**: 本 spec は数字の枝だけを直す。`to_ascii_lowercase` は触らない。照合の側（`find_item`）は半角英字の大小を区別しないので、`ghost-uuid` が小文字化を止めても、本 spec の照合は直さなくてよい。

#### pending（待っている名前の表）

```rust
/// 値の元を待っている正典の名前（選択子は `(*)`・葉の族は正典の見出しの語）。
pub struct PendingProp { pub name: &'static str, pub awaits: Awaits }

pub enum Awaits { HeadlineHost, PluginHost, UseHistory, UsageStats, SoundPlayback, GhostExtEvent, PluginExtEvent }

impl Awaits { pub fn describe(self) -> &'static str; }

pub const PENDING_PROPS: &[PendingProp];
```

- 行の数は 49: `headlinelist` 3・`pluginlist` 3・`history` 12・`rateofuselist` 24・`currentghost.sound` 3・`activeghostlist` の `.ext` 2・`pluginlist` の `.ext` 2。
- 名前の綴りの例: `headlinelist(*).汎用プロパティ名`・`rateofuselist.index(*).percentweekly`・`currentghost.sound(*).サウンドプロパティ名`・`activeghostlist.index(*).ext.拡張プロパティ名`。
- `GhostExtEvent`・`PluginExtEvent` の `describe` は、発火の条件を書く（読みは `property.get`・Reference0＝名前、設定は `property.set`・Reference0＝名前・Reference1＝値、送り先は SHIORI かプラグイン）。
- 表は記録で、読みの道は引かない。値の元ができた側は `register_pull` で値を足し、表からその行を消す。名前を登記し直すことは無い。
- 表には正典の URL の行を置かない。置くと、実装していない名前の証拠として拾われる（`doc/ukadoc-coverage/README.md` 3 章「未実装の項目には、ソース側に何も書かない」）。

### areka-ghost

#### catalog_listed

```rust
/// 一覧のプロパティが読む、ゴーストまたはバルーンのフォルダ 1 つ分。
pub struct ListedItem {
    pub folder: String,
    pub dir: PathBuf,
    pub values: ListedValues,
    /// 在るときだけ。絶対パス。
    pub thumbnail: Option<PathBuf>,
    /// ゴーストだけ。書かれていてファイルが在るときだけ。絶対パス。
    pub icon: Option<PathBuf>,
}

/// descript.txt の値。無い鍵と空の値は `None`。
#[derive(Default)]
pub struct ListedValues {
    pub name: Option<String>, pub craftman: Option<String>, pub craftmanw: Option<String>,
    pub craftmanurl: Option<String>, pub homeurl: Option<String>,
    pub sakura_name: Option<String>, pub kero_name: Option<String>,
}

pub fn listed_ghosts(roots: &BasewareRoots) -> Vec<ListedItem>;
pub fn listed_balloons(roots: &BasewareRoots) -> Vec<ListedItem>;
pub fn listed_ghost_at(dir: &Path) -> Option<ListedItem>;
pub fn listed_balloon_at(dir: &Path) -> Option<ListedItem>;
```

- 一覧は `catalog_roots::union` に自分の「フォルダ 1 つの読み」を渡して作る。隠れ・エイリアス・並びは `list_ghosts`・`list_balloons` と同じ決まりになる。バルーンの `type` の判定は `balloon_at` と同じ関数を使う。
- descript は 1 フォルダにつき 1 回だけ読む。説明書は探さない。
- `dir`・`thumbnail`・`icon` は `std::path::absolute` を通す。
- 後の spec との合わせ方: `ghost-uuid` は `ListedValues` と同じ表から計算した UUID を欄として足す。`ghost-material-metadata` は `Identity` を広げるだけで、この型に触れない。

#### ghost_icon

- `areka/src/reactor/icon_image.rs` の `resolve` と `IconUnusable` を、中身を変えずに移して公開する。`areka-ghost` は `areka-sakura` にすでに依存している。
- `catalog_listed` は使えない理由を捨てて `None` にする。記録は今までどおりタスクトレイの側（`seat_icons.rs`）だけが残す。

#### BootHooks（起こす前の口）

```rust
/// 起こす途中の差し込み（どれも無ければ今と同じ）。
#[derive(Default)]
pub struct BootHooks {
    pub gate: Option<Box<dyn TalkGate>>,
    /// 読み口ができた直後、SHIORI・kanade・台本のスレッドを起こす前に、呼んだスレッドで 1 回だけ呼ぶ。
    pub on_reader: Option<Box<dyn FnOnce(&SylphyaReader)>>,
}
```

- `boot_with_gate` の最後の引数 `gate` を `hooks: BootHooks` に替える。引数の数は 7 のまま。
- マウントの解決に失敗したときは呼ばれない。

### areka-runtime

#### GhostLists（写し）

```rust
/// 3 つの一覧の写し（複製どうしで共有する・World の資源でもある）。
#[derive(Resource, Clone, Default)]
pub struct GhostLists { /* Arc: 写しの RwLock<Arc<ListsSnapshot>>・根の Mutex・走査の番号と控え */ }

pub struct ListsSnapshot {
    pub ghosts: Vec<Arc<ListEntry>>,
    pub balloons: Vec<Arc<ListEntry>>,
    pub active: Vec<ActiveEntry>,
}
/// 項目と、比べと答えのために先に作った文字。
pub struct ListEntry { pub item: ListedItem, pub key: String, pub path: String }
impl ListEntry { pub fn new(item: ListedItem) -> Self; }
pub struct ActiveEntry { pub seat: Option<GhostSeatId>, pub entry: Arc<ListEntry> }

impl GhostLists {
    /// 今の根の並びを替える（走査しない）。
    pub fn set_roots(&self, roots: &BasewareRoots);
    /// 今の根を走査し、入っているものの 2 つの一覧を差し替える。どのスレッドから呼んでもよい。
    pub fn rescan(&self);
    /// 一覧に在るフォルダ 1 つを読み直す（無ければ何もしない）。ゴーストは起きている並びの項目も替える。
    pub fn refresh_ghost(&self, dir: &Path);
    pub fn refresh_balloon(&self, dir: &Path);
    /// 起きている並びを差し替える（`begin_boot` と `settle` が組んだもの・UI のスレッドだけ）。
    pub fn set_active(&self, active: Vec<ActiveEntry>);
    /// 起きている並びから席を 1 つ外す（終了を周りへ知らせる直前）。
    pub fn drop_active(&self, seat: GhostSeatId);
    pub fn snapshot(&self) -> Arc<ListsSnapshot>;
}
/// ゴーストのフォルダの比べの鍵（小文字・`\`・末尾の区切りなし）。
pub fn folder_key(path: &str) -> String;
/// バルーンが替わったか読み直された。World の `GhostLists` で `refresh_balloon` を呼ぶ（資源が無ければ何もしない）。
pub(crate) fn balloon_changed(world: &World, dir: &Path);
```

- **置き場所**: バルーンの切り替えと読み直しは `areka-runtime` の中で終わり、その直後に `OnBalloonChange` を送る。SHIORI が読む値はその前に書くので、写しは同じクレートに置いて直に呼ぶ。`find`・`reader`・`boot` は `areka-session` に置き、上から使う。
- **差し替えの決まり**: 書く側は、ファイルの読みを済ませてから書き込みの鍵を取り、鍵の中で今の写しを読み直し、自分の持ち分だけを替えた新しい写しを入れる。持ち分は、走査が `ghosts`・`balloons`、`settle`・`drop_active` と `begin_boot` の並びの部分が `active`（`settle` と `begin_boot` は `set_active` で入れる）、`refresh_*` が該当の項目だけ。`active` を書くのは UI のスレッドだけである。
- **走査の順**: 走査どうしを鍵で待たせず、通し番号で決める。走査は根を写し取る前に番号を取る。入れるときに、自分より新しい番号の走査が済んでいれば結果を捨てる（新しい走査は、捨てる側が見たものを全部見ている）。`refresh_*` も番号を取り、番号と項目を控える。それより前に始まった走査が後から入るときは、控えた項目を重ねる。済んだ走査より古い控えは消す。
- この決まりにより、UI のスレッドはほかのスレッドの走査を待たない。`roots-log` の走査が落ちた NAS で止まっていても、バルーンの切り替えは進む。根の鍵は写し取る間だけ持つ。
- `rescan` は所要と件数を `debug!(ghost_lists_scanned, ghosts, balloons, ms)` で残す。
- 走査が終わるまで、読み手は前の写しを読む（5.3）。
- `key` は `folder_key`（小文字・`\`・末尾の区切りなし）。`areka-session` の `ghost_seats.rs` の `same_folder` の中の `norm` を `areka-runtime` の `ghost_lists.rs` へ出し、`same_folder` もそれを使う。`me`・`begin_boot`・`settle`・`refresh_*` のフォルダも、鍵にする前に `std::path::absolute` を通す。
- `refresh_*` は、フォルダが読めなければ何も替えない（`reload_names` が今の名前を保つのと同じ）。
- `path` は `skin_switch.rs` の `folder_prop_path` で作る。`currentghost.balloon.path` と同じ関数なので 3.12 の値がそろう。

### areka-session

#### find（照合と値）

```rust
pub(crate) enum Lookup<'a> { Text(&'a str), Index(u32), Current }
pub(crate) enum ListProp { Name, Craftman, Craftmanw, Craftmanurl, Homeurl, Sakuraname, Keroname, Path, Index, Thumbnail, Icon }

/// 一致した項目の位置。`me` は読んだゴーストのフォルダの鍵。
pub(crate) fn find_item<'e>(entries: impl Iterator<Item = &'e ListEntry> + Clone, lookup: &Lookup, me: &str) -> Option<usize>;
pub(crate) fn item_text(entry: &ListEntry, index: usize, prop: ListProp) -> Option<String>;
```

- `Text` は、パス（`folder_key` を通した文字と `key`）→ `name` → `sakura_name` の順に、種類ごとに並び全部を見る。名前の比べは半角英字の大小だけを同じとみなす。前後の空白は削らない。空の文字は何にも当たらない。バルーンでは `sakura_name`・`kero_name` を読まずに `None` にするので、同じ関数でよい。
- フォルダ名・`kero.name`・`id` は比べない。
- UUID の照合は、`Text` の最後の段として後に着地した方が足す。
- `item_text` は descript の値が無ければ空の文字列、`Thumbnail`・`Icon` が無ければ `None` を返す。

#### reader（形の表と登録）

```rust
/// 82 の形すべてに同じ読み手を登録する。`me` は読み口の持ち主のゴーストのフォルダ。
pub(crate) fn register_lists(reader: &SylphyaReader, lists: &GhostLists, me: &Path);
```

- 引き方の表と項目の表を持ち、掛け合わせて形を作る。`index` の引き方は `index(0)` と綴る（`index(*)` は `BadIndex` になる。登録の側が `(*)` に寄せる）。項目は、`ghostlist` 11（`icon` を含む）・`activeghostlist` 10・`balloonlist` 8（`sakuraname`・`keroname`・`icon` を除く）。引き方は 3・3・2（`balloonlist` に `current` は無い）。それに `count` が 1 つずつ加わる。
- 読み手 `ListReader` は 1 つで、受け取った `PropPath` を根・引き方・項目に分け、`snapshot()` を 1 回だけ取って `find_item`・`item_text` へ渡す。
- 正典の URL の行は、引き方の表に 10 行、項目の表に 10 行（汎用 9 と `icon`）置く。`craftman` は台帳に項目が無いので置かない。
- 登録しない形（`username`・`menu`・`balloonlist.current.name` など）は、今の値なしのまま残る。

#### ghost_lists/boot（World との結線）

```rust
/// 起こす直前: 根を写して走査し、起こす途中のゴーストを載せた並びにする。
pub(crate) fn begin_boot(world: &mut World, seat: Option<GhostSeatId>, ghost_dir: &Path);
/// 起きている並びを、今の席だけから組み直す。
pub(crate) fn settle(world: &mut World);
/// 起動の入口へ渡す登録の口。
pub(crate) fn on_reader(world: &mut World, ghost_dir: &Path) -> Box<dyn FnOnce(&SylphyaReader)>;
```

- `begin_boot` は起動の文脈（`BootContext`）が無ければ、根を替えずに今の根で走査する。
- 起こす途中の項目は、走査した一覧に同じフォルダが在ればそれを使い、無ければ（引数で渡した置き場の外のゴースト・隠れた項目）そのフォルダを直に読む。それも読めなければ、フォルダだけを持つ項目にする。
- `settle` は `running_sessions` の順に並べ、項目は前の並びの同じフォルダのものを引き継ぐ。無いときだけ直に読む。**`activeghostlist` の値は、そのゴーストを起こした時か descript を読み直した時のもの**になり、MCP の `get_active_ghost_list` の名前と同じ時点にそろう。更新した後で読み直すまでの間は、`ghostlist` だけが新しい値になる。
- `running_sessions(index, seats)` は `ghost_seats.rs` に置く。起きた順の席のうち、実行系を持つセッションだけを返す。`mcp/resolve.rs` の `active` の選び方を移したもので、答えは変えない。

**Implementation Notes**

- Risks: 走査の間 UI のスレッドが止まる。起動と切り替えは今も同じスレッドで根を読んでいる（`resolve_boot_with` の `survey`・`list_ghosts`、`boot_into` のバルーンの解決）ので、新しい種類の待ちではないが、1 回分増える。前回の並びを N 体起こすときは N 回になる。「測ること」の 1 で確かめる。
- 根が落ちた NAS を含むときは、起動の走査が遅れうる。今の起動の解決と同じ弱さで、本 spec は直さない。

### 台帳と文書

実装を始めるときに行う（7.6）。件数は今の台帳のもので、始めるときに数え直す。

| 行 | 数 | 状態 | 持ち主 |
|---|---:|---|---|
| `ghostlist` 5・`activeghostlist` 3・`balloonlist` 3 | 11 | `implemented` | 本 spec |
| 汎用プロパティ名のうち値を出す 9 | 9 | `degraded`（値の出る根と出ない根を `note` に書く） | 本 spec |
| `username`・`update_result`・`update_time`・`shiori.変数名`・`headlinelist` 3・`pluginlist` 3・`history` 12・`rateofuselist` 24 | 46 | `vocabulary-only`（待っている機能を `note` に書く） | 本 spec のまま |
| サウンド | 21 | `vocabulary-only` | `sound-canon-tags` |
| `.ext` | 4 | `vocabulary-only` | `property-ipc-transport` |
| `menu` の群 | 4 | `vocabulary-only` | `currentghost-property-others` |
| `system.*` | 25 | `vocabulary-only` | `system-property-values` |

- **複数の根にまたがる行の決め**: 正典の根のどれかで値が出ず、どれかで出るなら `degraded` とする。残りの根に値が出た spec が `implemented` へ上げる。先例の `name:1` は、`currentghost.balloon.name` に値が出た後も `vocabulary-only` のまま残っていて、読む人に値の有無が伝わらない。
- 名前で引く 3 行の `note` には、2.9.35 の UUID の照合がまだ無いことを書く。台帳の比べる相手（`catalog.toml`）は 2.9.35 の前の写しなので、状態は `implemented` にする。
- `roadmap-draft.md`: 本 spec の `owner_count` は 120 → 66、`property-ipc-transport` は 2 → 6、`currentghost-property-others` は 38 → 42。`sound-canon-tags`（21・束「サウンド」）と `system-property-values`（25・束「環境の照会」）の行を足し、`[briefs].count` を 2 増やす。
- 本 spec の行は、完了した後も `[[spec]]` の表に残す。`[[owner_completed]]` へ移すと、`vocabulary-only` の 46 行があるために腕 e が赤になる。完了した spec の名前が `[[spec]]` に在ってもよいことは、腕 b が `completed/` も見ることと、`areka-P0-sylphya-set-ledger` の先例から分かる。
- `briefing-property.md` の、メニューの 4 行の持ち主を本 spec のままでよいとする文を直す。
- 最後に `report` と `report-summary` で報告を作り直す。
- `doc/compat-architecture.md` 8 節へ、7.4 の 11 の点を登記する。`activeghostlist` の値の時点（上の `settle`）も「一覧の新しさ」の行に書く。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| descript が読めない | その項目だけを一覧から除く | 今の `warn!(catalog_descript_unreadable)`。走査のたびに 1 件 |
| 根が見つからない | その根の分が 0 件 | 今のまま（`present`） |
| 起動に失敗 | `settle` が途中の項目を外す | 失敗の記録は今の起動の側が残す |
| 起きているゴーストのフォルダが消えた | `ghostlist` から消え、`activeghostlist` は起こした時の値で残る | 無し |
| 読んだ名前に値が無い | 値なし | 今の `debug!`（reader.rs） |
| 背景のスレッドが走査の途中で倒れた | 前の写しが残る。鍵は中身で続ける | 今の各スレッドの記録 |

## Testing Strategy

### Unit Tests

- `key_list_digits_tests.rs`: `ghostlist(0)`・`ghostlist(007)`・`balloonlist(99999999999999)` が綴りのままの `ByName` になり、正準の文字を読み直しても変わらない。`scope(0)`・`ghostlist.index(0)`・`headlinelist(0)` は `ByIndex` のまま。`scope(99999999999999)` は `BadIndex` のまま（8.3）。
- `catalog_listed_tests.rs`: 2 つの根とエイリアスと隠れを持つ置き場で、フォルダの並びが `list_ghosts`・`list_balloons` と一致する。descript の 7 つの値、サムネイルと `icon` の在る無し、読めない descript が 1 件だけ除かれる。フォルダの外を指す `icon` は値なし（1.1・1.2・1.5・3.1〜3.3・3.7〜3.9・5.8）。
- `find_tests.rs`: パス → 名前 → 本体側名の順、同じ名前の 2 体は先頭、別のゴーストの本体側名と同じ名前（8.2）。大小・区切り・末尾の違い、全角英字の違い、空・`kero.name`・フォルダ名だけ・`id` が当たらないこと（2.1〜2.5・2.9・2.10）。
- `pending_tests.rs`: 49 の名前が、テストに書いた一覧と過不足なく一致し、待っている機能を持つ。形ごとに具体の名前へ直して読み、全部が値なしになる。`.ext` への書き込みは断られ、値が変わらない（8.6・6.3・6.6）。
- `ghost_lists_tests.rs`（`areka-runtime`）: 走査の途中に読んだ写しが前の一覧のままで、件数と項目が食い違わない（5.6）。`refresh_ghost` が 2 つの一覧の値を替え、`rescan` だけでは `active` の値が変わらない（5.7）。途中で止めた `rescan` に `set_active`・`refresh_balloon`・新しい `rescan` を割り込ませ、どの結果も失われず、割り込んだ側が待たない（5.1・5.2・3.12）。

### Integration Tests

- `reader_tests.rs`: 本物の `SylphyaReader` に `register_lists` し、引き方と項目の全部を、値を返す場面と値なしの場面で読む（8.1）。書き込みが断られ、`username` が値なし（3.10・4.4）。
- `runtime_gate_tests.rs`: `on_reader` で登録した読み手を、SHIORI の接続の関数の中から読んで値が返る（5.4・8.8 の SHIORI の側）。
- `boot_tests.rs`（`areka-session` の偽の SHIORI の足場）:
  - 1 体目・2 体目・切り替えのそれぞれで、起動の最初の台本の `%property[activeghostlist.count]` と `activeghostlist.current.name` が自分を含む値になる（8.8）。
  - 切り替えで席の位置が保たれ、起動に失敗したら途中のゴーストが残らない。
  - 切り替えの前に外でフォルダを足すと、切り替えの後の `ghostlist.count` が増える（5.3・8.5）。
- `property_lists_tests.rs`（MCP）:
  - 2 体が起きているときの `activeghostlist` の順と `current` の違いを `get_active_ghost_list` と比べる。1 体が終わった後も比べる（8.4）。
  - 残ったゴーストの偽の SHIORI が `OnOtherGhostClosed` を受けた時に `activeghostlist.count` を読み、終わったゴーストを含まない数が返る（5.1）。
  - `get_property` と `\![get,property,…]` の答えが一致する（8.7）。
- インストールと更新の背景のスレッドのテスト: `install_into` の後、知らせの頼みが窓口へ届いた時点で、写しに新しいゴーストが在る（5.2・8.5）。更新も同じ。
- バルーンの読み直しの後、`balloonlist(名前)` の 6 つの値が `currentghost.balloon` と一致する（3.12）。

### 触れると赤くなる今のテスト

| テスト | この設計での扱い |
|---|---|
| `zorder_property_deferral_tests.rs` | `PENDING_PROPS` を走査する表に足し、本数の文を直す |
| `dotted_set_ledger_tests.rs`（URL の行が 19） | `dotted.rs` に URL の行を足さないので、変わらない |
| `dotted.rs` の根 10・汎用 17 | 変えない |
| `ukadoc-survey` の腕 b〜f と報告の新しさ | 台帳・`roadmap-draft.md`・報告を同じコミットで直す |
| `icon_image_tests.rs` | 解く部分のテストを `ghost_icon_tests.rs` へ移す |
| `switch_copy_tests.rs`（6 か所）・`install/worker_tests.rs`（3）・`install/desk_overwrite_tests.rs`（1）・`update/worker_panic_tests.rs`（1）・`update/shared_shell_tests.rs`（2） | 引数か欄が増えて組めなくなるので、`GhostLists` を足す |
| `edit_log_order_tests.rs`（4 か所） | `queue_change_log` の型は変えない。`GhostLists` は `work` の閉包に持たせる（同じ写しを共有するので、スレッドを起こす時の 1 回だけでよい） |

## Performance & Scalability

- 読み 1 回は、読み取りの鍵を 1 回取って `Arc` を写し、最大で項目の数 × 3 回の文字の比べで終わる。番人との往復は今の読みと同じだけある。
- 走査 1 回で開くファイルは、項目ごとに descript 1 つ。ほかは在る無しの確かめだけになる。

## 測ること（実装の最初のタスク）

Windows か SSP でしか測れない値。**どれが外れても、設計の骨組みは変わらない。** 1〜7 とも未測定である。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | ゴースト 31 体・バルーン 10 個ほどでの `rescan` の所要（`ghost_lists_scanned` の `ms`。冷えた時と温まった時） | 温まった時に 50 ms 以下。UI のスレッドで行う | `begin_boot` の中だけ。前回の並びを続けて起こすときは最初の 1 体だけ走査し、それでも長ければ、走査を背景へ出して自分だけを先に直に読む。後者では、外での変化が映るのが起動の少し後になるので、5.3 を開発者に確かめる |
| 2 | SSP の `activeghostlist(0)`・`balloonlist(0)` | どちらも名前と読む | `key.rs` の 3 つの名前の定数 |
| 3 | SSP の `ghostlist` の並び | フォルダ名のバイト順 | 直さない（決めの 8）。違いを 8 節の行に書く |
| 4 | SSP で同じ名前が 2 つあるとき・ある名前が別のゴーストの本体側名と同じときの選び方、括弧の中の前後の空白 | パス → 名前 → 本体側名・先頭・空白は削らない | `find_item` |
| 5 | SSP で descript に無い `name`・`sakuraname`・`keroname`・`craftmanw`・`craftmanurl` | 空の文字列 | `item_text` |
| 6 | SSP の `thumbnail`・`icon` の値の形（絶対パスか）と、ファイルが無いときの答え | 絶対パス・値なし | `item_text`。サムネイルを探す場所は変えない（決めの 5） |
| 7 | SSP の `balloonlist.count` に、ゴーストの中のバルーンが入るか | 入らない | 直さない（決めの 3）。違いを 8 節の行に書く |

## 実装の順

1. 測ること。1 は、今の `list_ghosts` と `list_balloons` の所要で先に見積もる（説明書も探す分だけ `rescan` より重いので、上限の目安になる）。`GhostLists` ができたら `ms` の記録で測り直す。
2. `key.rs`、`pending.rs`、`catalog_listed`＋`ghost_icon`、`BootHooks`。4 つは互いに触るファイルが重ならず、並べて進められる（`areka-ghost/src/lib.rs` のモジュールの行だけが重なる）。
3. `GhostLists`・`find`・`reader`。
4. `ghost_lists/boot` と起動の入口、`running_sessions` と MCP。
5. インストール・更新・写し・根の並び・バルーンの読み直し。
6. 通しのテスト、台帳と文書。

`key.rs`・`catalog.rs` を触る `ghost-uuid`・`ghost-material-metadata`・`master-folder-resolve` とは同時に実装しない。

## 設計ディスカッションの決め（2026-12-23・開発者が一括で承認）

1. **根の並びを変えた直後**: 走査は `roots-log` で行い、終わるまで前の一覧を返す。UI のスレッドで走査すると、応答しない NAS を足したときに窓が止まる。要件 5.2 に条件を足した。
2. **`activeghostlist` の値の時点**: 起こした時か descript を読み直した時の値。動いている中身と、MCP の `get_active_ghost_list` の名前に揃う。要件 5.7 に足した。
3. **引き受け手の無い 46 行の持ち主**: 完了の後も本 spec の名前を残す。`property.toml` に持ち主の空の行は無い。機能の spec ができたらそちらへ移す。
4. **起動の走査**: UI のスレッドで `Boot` の前に行い、所要は最初のタスクで測る。遅ければ「測ること」の 1 の順に直し、背景へ移すときは開発者に確かめる。
5. **フォルダの外を指す `icon`**: 値なし。タスクトレイの扱いと揃う。要件 3.9 に足し、`compat-architecture.md` 8 節の `icon` の行に書く。
