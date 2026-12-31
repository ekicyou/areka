# Design Document: currentghost-property-others

> 実物は **2026-12-23・本ブランチ**のコードで確かめた。コードは定義の名前とファイルで指す。パスの頭の `crates/` は省く。
> 調べた記録と比べた案は `research.md`（10 節が設計の段の追記）に在る。決めと契約は本書だけで読める。
> 設計の環境は Linux なので、Windows のビルド・テスト・実機の測りは行っていない。測りが要る所は「Windows で測る物」に、仮の答えと外れたときに直す所を書いた。
> **2026-12-30 に `main`（コードは `52df554`）へ引き直した。** 替わった所は、末尾の「2026-12-30 の引き直し」にまとめた。コードを読んだ判断で、ビルドとテストはしていない。

## Overview

**Purpose**: 台本・MCP の `get_property`・SHIORI の `GetProperty` が、`currentghost.*` の残り 34 行を、動いているゴーストの今の状態から読めるようにする。ツールチップの 5 行は `shell-tooltip` が着地させたので、答えを変えない。

**Users**: SSP 向けの台本の作者と、MCP でゴーストの状態を確かめる開発者。

**Impact**: 読む道（`SylphyaReader` と `register_pull`）と表示の動きは変えない。足すのは、値の元の層ごとの表と、その表から答える読み手である。`scope(ID).surface(ID2).rect` のために、窓の大きさが変わるときの位置の計算を純粋な関数に取り出し、実際の窓の移動と読み手の両方がそれを呼ぶ。

### Goals

- 34 行の全部に、値か、理由のある値なしで答える。
- 同じ台本の `\s[…]` の直後の `surface.num` と、起動の最初の台本の読みを、待たずに正しく答える。
- `surface(ID2).rect` の答えと実際の窓の位置を、同じ関数で計算する。
- 読み手は、描画・SHIORI・運行のスレッドを待たない。

### Non-Goals

- 書き込みの効果。SET 有効の名前は今と同じく断る（`SetHandler` を登録しない）。
- ツールチップの定義の読み取りと 5 項目の答えの変更、カーソルの表示の変更、着せ替えメニューの実装。
- 着地済みの `rect`・`scaling`・`currentmonitor.*`・`balloon.*` の答えの変更。
- 無いサーフェスを `\s` で指したときの表示の決め（`seriko-missing-surface-default`）。

## Boundary Commitments

### This Spec Owns

- 34 行の値の求め方と文字の形、読み手の登録（形 81 個。`ghost-uuid` が先に着地していれば、`shelllist` の 4 つの名前の 12 個を足して 93 個）。
- **台本の順の今のサーフェス**の表 `ShownSurfaces`（`areka-seriko`）。
- 再生中のアニメーションの番号の表 `PlayingAnims`（`areka-seriko`）。
- ゴーストの値の表 `GhostPropsTable`（`areka-ghost`）と、運行の状態の写し `StatusBoard`（`areka-kanade`）。
- シェルの値の表 `ShellPropsTable`・シェルの一覧の表 `ShellListTable`・窓の置き方の材料の表 `ResizeFactsTable`（`areka-runtime`）。
- 大きさが変わるときの位置の計算 `project_resize`（`areka-placement`）。今ある `resize_window_by` から取り出し、以後は本物の移動と先読みがこの関数だけを使う。
- 網羅台帳の 34 行と `doc/compat-architecture.md` 8 節の該当行（実装のときに書く）。

### Out of Boundary

- 位置を決める規則そのもの（揃え方・引き戻し・お座り・寄せ）。計算を関数へ移すだけで、結果は変えない。
- seriko が持つ面の状態 `ScopeStates` と、別名の解き方 `SurfaceResolver`。
- サーフェスの外形の求め方（`plan_extent.rs`）。本 spec は出来ている表を読む。
- sylphya の鍵の表 `KEY_TABLE` と、書き込みの仕分け。
- 目録の素性 `Identity` の欄（`ghost-material-metadata`・`ghost-uuid`）。
- `currentghost.` の直下の `uuid`・`uuid_base`・`metainfo`・`githubrepo`、`sound.*`・`seriko.zorder`。

### Allowed Dependencies

- 今ある依存の辺だけを使う: `areka-session` → `areka-runtime` → `areka-ghost`・`areka-seriko`・`areka-placement`・`areka-emo-present` → `areka-emo-compose`、`areka-ghost` → `areka-kanade`・`areka-sylphya`。
- `Cargo.toml` と `Cargo.lock` は変えない。新しいクレートも外のクレートも足さない。
- 読み手の中で許すのは、短い鍵の中の写しと、OS への 1 回の `GetWindowRect` だけである。ファイル・チャネルの受け取り・`EmoWorld`・`World` には触らない。
- `areka-seriko` は sylphya も areka-runtime も知らないままにする。`areka-kanade` も同じである。
- `areka-sylphya` のソースに `zorder` と書かない（見張りのテストが落ちる）。

### Revalidation Triggers

- `project_resize` を通らない所で、大きさの変化に合わせて窓を動かす → `surface(ID2).rect` が実際とずれる。
- サーフェスの外形が、着せ替えやコマで変わるようになる → `ShellProps` の外形の写しが古くなる。
- 台本の `\s`・`\p`・シェルの差し替え・面の出し直しのほかに、キャラクターの面を替える道が増える → `ShownSurfaces` に出来事を足す。
- 無いサーフェスを `\s` で指したときの表示が変わる → 合図を表に映す所の「無い面」の 1 行を直す。
- seriko の差し替えの腕の決め方（`ShellSurfaceFallback::settle`・`replace_naming`・残すスコープ）か、面の出し直し（`SerikoMsg::Reshow`）が変わる → `send_replaced`・`send_reshown` を合わせる。
- `ExecutionSnapshot` に欄が増える、または `step` と `execute_batch` の順が変わる → `StatusBoard` の写す所を確かめる。
- `currentghost.` の下に読み手を足す → 形の重なりのテスト（`ghost_session_props_shapes_tests.rs`）に足す。
- `BootContext.roots` を書く所が `areka/src/roots/edit.rs` のほかに増える → シェルの一覧の写し直しを呼ぶ。

## Architecture

### Existing Architecture Analysis

設計で確かめ、ギャップ分析から変わった事実は次のとおり。

| 事実 | 根拠 | 設計への効き方 |
|---|---|---|
| **サーフェスの外形は着せ替えにもコマにも依らず、シェルを読み込むときに全部の面の分が出来ている** | `EmoWorld::bind_atlas` が最後に `SurfaceExtents`（番号 → 外形）を作る。`walk_extent` は有効・無効を問わず全部の着せ替えを辿る。`build_plan` は `world.extent(id)` をそのまま返す | 測り直しも遅延計算も要らない。番号と外形を値で写すだけで足りる。ギャップ分析 2.5 節の 1・2 は当たらない |
| **`surfaces.txt` に定義のある面は、画像だけの面を足す前の面の表と一致する** | `EmoWorld::build_with` は、定義の畳み込み（`surface.append` を画像だけの面に足した分を含む）→ `apply_base_images` の順 | その間で番号を控えれば `defined` になる。`shell_target.rs`（968 行）に手を入れない |
| **合成シェルの借りたサーフェスは、番号を直して 1 つの `Shell` へ写した後に、同じ `EmoWorld` へ畳み込まれる** | `areka-emo-present/src/shell_weave_copy.rs`・`EmoWorld::build_with_keyframes` | 自前のサーフェスと同じ道で、`all` と `defined` の両方に入る。除く処理は足さない |
| シェルの差し替えで、seriko は番号の引き継ぎを含む `ShellSurfaceFallback::settle` で面を替え、名指しの候補と番号の集まりも `replace_naming` で替える | `areka-seriko/src/actor.rs` の `Replace` の腕・`shell_fallback.rs` | 表も同じ関数と同じ材料を使う。`shell_fallback::decide` はバルーン用である |
| 切り替えの後始末は、外して作り直したスコープの面を seriko に出し直させる | `settle_after_switch` → `SerikoSink::send_reshow` | 外したスコープの番号を、出し直しまで覚えておく |
| 作れなかったスコープの面を、seriko は忘れない。`\s` なしで名指し直しても、面を出し直さない | `fail_scope`・`on_scope_named` の `shell_decided` | 「外れた」の印を、名指しでは下ろさない |
| 流れの受け口も `SerikoSink` の複製である | `SerikoSink::for_parallel` | 表の取っ手を複製が分け合い、`deliver` の 1 か所で映す |
| 名前での書きを受ける口 `SylphyaReader::register_set` が在る | `areka-sylphya/src/set_handler.rs` | 使わない。要件 13 が、書き込みを断って読みだけを返すと決めているためである。登録しない形は、鍵の表が今のまま断る |
| `spawn_seriko` は、解決器・面の番号の集まり・名指しの既定の面の候補を全部受け取る | `SurfaceResolver`・`SerikoLoopConfig::{text_routing, naming_defaults}` | `ShownSurfaces` をこの中で作れる。事実 `SkinFacts` が入るのを待たない |
| 普通の台本の合図は `emit` に来て、`emit_with` は strict の台本だけ | `strict_tap.rs` | 今の事実の鍵だけでは、差し替えと合図の順を守れない。表の鍵の中で送る |
| 同じ大きさの面へ替えると、窓は置き直されない | `resnap_from_sizes` は寸が同じなら呼ばない | 先読みも、大きさが同じなら今の位置を答える |
| 面の `move` のずれは `\s` で 0 に戻り、窓が元の位置へ戻る | `on_surface_shown`・`apply_char_shift` | 先読みは今の位置からずれを引いて始める |
| 窓が隠れている間に倍率が変わると、窓だけが新しい倍率の大きさになり、`ScopeScaleCells` は前の値のまま | `EmoPresenter::resize_hidden` | 倍率は「次に出すときの倍率」を表示の層から毎フレーム写す |

守る約束は次のとおり。同じ形への 2 度目の登録は無言で前の読み手を置き換える。`EmoWorld` はスレッドを越えられない。seriko の刻みは確保しない。1 ファイルは 1,000 行までにする。

### Architecture Pattern & Boundary Map

値の元の層ごとに表を 1 つ置き、書き手はその層だけにする。読み手は表の複製を持ち、読まれたスレッドで答える。

```mermaid
graph TB
    subgraph Writers
        Kanade[kanade thread]
        Talk[talk thread SerikoSink]
        Seriko[seriko thread]
        UI[UI thread frame and session]
    end
    subgraph Tables
        Status[StatusBoard]
        Ghost[GhostPropsTable]
        Shown[ShownSurfaces]
        Playing[PlayingAnims]
        Shell[ShellPropsTable]
        ShellList[ShellListTable]
        Resize[ResizeFactsTable]
        Windows[ScopeWindowTable]
    end
    Kanade --> Status
    Kanade --> Ghost
    Talk --> Shown
    Seriko --> Playing
    UI --> Shown
    UI --> Ghost
    UI --> Shell
    UI --> ShellList
    UI --> Resize
    UI --> Windows
    Status --> Readers[Pull readers]
    Ghost --> Readers
    Shown --> Readers
    Playing --> Readers
    Shell --> Readers
    ShellList --> Readers
    Resize --> Readers
    Windows --> Readers
    Readers --> Reader[SylphyaReader]
    Reader --> Channels[script MCP SHIORI]
```

- **選んだ形**: ギャップ分析の案 C（層ごとの表）。1 つの表にまとめる案は、書き手が 4 スレッドになり、`Boot` の前に手に入る値まで上の層を待たせる。
- **今ある形の踏襲**: `BalloonPropsTable`（複製が同じ表を指す・起動のスコープの先入れ）、`WornBinds`（seriko が書き、ほかが読む）、`choice_wake`（kanade の設定の欄で渡す）。
- **依存の向き**: `areka-kanade`・`areka-sylphya` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`。`areka-emo-compose` → `areka-emo-present`・`areka-seriko`・`areka-placement` も同じ向きで `areka-runtime` へ入る。右の層だけが左の層を引く。`areka-ghost` は emo-present・seriko・placement を引かない。`areka-placement` も `areka-ghost` を引かない。

### `scope(ID).surface(ID2).rect` の作り方

**大きさ**。比べた案と決めは次のとおり。

| 案 | 中身 | 判断 |
|---|---|---|
| A. 起動とシェルの切り替えで全部の面を UI で合成して測る | `compose_size` を面の数だけ呼ぶ | 採らない。同じ外形の表が既に在る |
| B. 読まれた面だけ UI に頼んで測る | 1 度目は値なし、次から値 | 採らない。読み手は待てず、1 度目の答えが嘘になる |
| **C. 読み込みで出来た外形の表を値で写す** | 面 1 つにつき番号・幅・高さ・定義の有無 | **採る**。新しい計算が無く、着せ替えで作り直す必要も無い |

写すのは資産を組むスレッド（起動は UI、切り替えは作業スレッド）で、`build_shell_assets_with_limits` の最初のスコープの `EmoWorld` から 1 度だけ行う。全スコープが同じシェルから作られるので、表はシェルに 1 つでよい。大きさは面 1 つにつき 20 バイトほどで、2,000 面でも 100 KB に届かない。表は `Arc` で持ち、切り替えでは丸ごと差し替える。

**位置**。`resize_window_by` の中の「下端中央を留める付け替え」と「揃え方の射影」を `project_resize` へ移す。

```mermaid
graph LR
    Real[resize_window_by] --> Project[project_resize]
    Preview[preview_resize] --> Project
    Project --> Anchor[project_anchor]
    Real --> Guard[visibility guard and grown clamp]
    Guard --> Window[window write]
    Preview --> Answer[property answer]
```

- `resize_window_by` は `project_resize` の結果に、今までどおり引き戻しと寄せを当てて書く。
- `preview_resize` は `project_resize` の結果をそのまま返す。引き戻す前の矩形なので、要件 4.13 の答えになる。
- お座りは相手の窓に依るので `project_resize` が `None` を返し、読みは値なし、本物の移動は今の `place_anchored` を通る。

計算の写しを読み手の側に別に書く案は採らない。規則が変わったときに片方だけが変わる。World を読む関数を UI に頼む案も採らない。読み手が待つことになる。

**読み手の手順**は次のとおり。

1. `surface(ID2)` が数で、`ShellProps` に在ることを確かめる。無ければ値なし。
2. `ShownSurfaces::resolve` で、`\s[ID2]` が実際に出す面へ直す（ID2 が別名の鍵でもあるシェルのため）。
3. `ResizeFactsTable` から、揃え方・ずれ・次に出すときの倍率・作業領域を取る。行が無いか、お座りなら値なし。
4. OS に今の矩形を 1 回聞く。読めなければ値なし。
5. 直した面の外形 × 倍率を新しい大きさにする。外形が描けない（幅か高さが 0・上限越え・面が無い）ときは、`\s` を出しても窓の大きさが変わらないので、今の大きさを使う。
6. `preview_resize` で矩形を求め、`左,上,右,下` にする。

**一致を約束する範囲**（要件 4.6）。お座り・引き戻し・寄せ（`clamp_grown_free_default`。自由な揃え方で既定の位置に居る窓が大きくなり、作業領域から一部でもはみ出すと中へ寄せる）の場面は除く。引き戻しと寄せの場面では、どちらもする前の矩形を返す（要件 4.13）。ほかに、起動の並べ直し（`finalize_chain_once`）が済む前と、後から足したスコープの初めての表示では、`\s` をきっかけに隣との並べ直しが続けて走る。この間は値を返すが、一致は約束しない（要件 4.5）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 言語・実行系 | Rust（ワークスペースの今の版） | 表と読み手 | 依存の追加なし |
| 共有 | `std::sync::{Arc, RwLock}` | 表の持ち方 | `BalloonPropsTable` と同じ |
| 窓 | Win32 `GetWindowRect` | 今の矩形 | 今ある `os_window_rect` を使う |
| プロパティ | `areka-sylphya` の `register_pull` | 答える口 | `char<数>` の形だけ引き方を足す |

## File Structure Plan

### 新しいファイル

```
areka-emo-compose/src/surface_facts.rs        # 全部の面の外形と定義の有無を値で出す口
areka-placement/src/follow/resize_plan.rs     # 大きさの変化の位置の計算（本物と先読みの共用）
areka-seriko/src/shown_surfaces.rs            # 台本の順の今のサーフェスの表
areka-seriko/src/looper_playing.rs            # 再生中の番号の表と、変わったときだけ書く処理
areka-kanade/src/status_board.rs              # 運行の状態の写し
areka-ghost/src/descript_values.rs            # ゴーストとバルーンの descript の値の読み取り
areka-ghost/src/ghost_props.rs                # ゴーストの値の表と 16 個の読み手
areka-runtime/src/prop_tables.rs              # 表の束 PropTables（取っ手の複製）
areka-runtime/src/shell_props.rs              # シェルの値の表とスコープの顔ぶれ
areka-runtime/src/shell_cursor_list.rs        # カーソルの定義の順つきの一覧
areka-runtime/src/shell_list.rs               # シェルの一覧の表と引き方・全部の席の写し直し
areka-runtime/src/resize_facts.rs             # 窓の置き方の材料の表
areka-runtime/src/frame/resize_facts_publish.rs  # その表を毎フレームの終わりに合わせる相
areka-session/src/ghost_session_props.rs      # スコープ・面の一覧・着せ替えメニューの読み手と、起動前に渡す読み手の列
areka-session/src/ghost_session_cursor_props.rs  # seriko.cursor の 20 個の読み手
areka-session/src/ghost_session_shell_list.rs # shelllist の 25 個の読み手
areka-session/src/ghost_session_surface_rect.rs  # surface(ID2).rect の読み手
```

テストは、それぞれの隣に `<stem>_tests.rs` で置く。ほかに次の 3 本を足す。

- `areka-placement/src/follow/resize_plan_agreement_tests.rs`: 先読みと本物の移動の突き合わせ。
- `areka-session/src/ghost_session_props_shapes_tests.rs`: 形の重なり。
- `areka/src/mcp/get_property_currentghost_tests.rs`: MCP と台本の通しと、切り替え・読み直し。

### Modified Files

| ファイル | 変えること |
|---|---|
| `areka-emo-compose/src/world.rs` | `build_with` で、画像だけの面を足す前の番号の集まりを資源に控える |
| `areka-emo-compose/src/plan.rs`・`lib.rs` | 外形が描けるかの判定を 1 つの関数に取り出し、`build_plan` と `surface_facts` で使う。`mod` と公開の行 |
| `areka-emo-present/src/presenter/read.rs` | `next_show_scales` を足す（中身は `PresentTarget::scales`） |
| `areka-placement/src/follow/window_move.rs`（933 行） | 手順 3b と射影を `resize_plan.rs` へ移して呼ぶ（行は減る） |
| `areka-placement/src/follow/osuwari_seat.rs` | `plan_resize_position` の「引き戻しと寄せ」を `guard_resize_position` に分ける |
| `areka-placement/src/follow/move_shift.rs`・`follow.rs` | 当てたずれを読む `applied_shift`。公開の行 |
| `areka-placement/src/descript_window_keys.rs` | シェルの descript の `*.menu` を読む `read_dressup_menus` |
| `areka-seriko/src/{actor_sink,actor_scope,actor,looper,lib}.rs` | 合図の送り口・差し替えと面の出し直しの依頼・メッセージの処理の終わりで表を書く。名指しの面の選び方を関数に取り出す |
| `areka-kanade/src/{actor,msg,lib}.rs` | `KanadeConfig::status_board` の欄。`step` の直後 2 か所で写す（`actor.rs` は 968 行・足すのは 2 行） |
| `areka-ghost/src/{runtime,runtime_gate,sylphya_wiring}.rs` | 表を埋めて `Boot` の前に登録する。`username` の写し。`set_names`・`set_shell_dir` で表も替える。`runtime.rs` は 940 行なので、埋める処理と登録は `ghost_props.rs` に置き、足すのは呼び出しだけにする |
| `areka-ghost/src/catalog_shells.rs`・`catalog.rs` | 並べる処理を取り出し、`shell_rows` を足す。`read_descript` をクレートの中で使えるようにする |
| `areka-sylphya/src/{pull,keytable}.rs` | `char<数>` の区切りを `char*` の形でも引く。`is_char_n` を共用する |
| `areka-runtime/src/assets.rs`・`skin_switch.rs` | `BootAssets`・`ShellAssets`・`SwapFinish::Shell` に `props: Arc<ShellProps>` を足す |
| `areka-runtime/src/balloon_props.rs`・`shell_cursor_table.rs` | バルーンのカーソルの 4 値と鍵。行の読み取り 2 つをクレートの中で使えるようにする |
| `areka-runtime/src/lib.rs`・`frame/wiring.rs` | `CueSinkSources` と `RuntimeWiring` に `PropTables` を持たせ、起動の前に埋める。今ある読み手への束 `PropertyTables` に `props: Option<PropTables>` の欄を足す（倍率・バルーン・ツールチップの 3 つの欄は変えない） |
| `areka-runtime/src/frame.rs`・`frame/{attach,scope_add,switch}.rs` | 毎フレームの相の呼び出し、顔ぶれとシェルの値の差し替え（`switch.rs` は 988 行・足すのは 5 行ほど。置く所は、今ツールチップの表を入れ替えている所の隣）。`set_shell_dir` の終わりで一覧を写し直す |
| `areka-session/src/ghost_session_scope_rect.rs` | `x`・`y`・`surface.x`・`.y` の部分と、くっついている組の写し |
| `areka-session/src/ghost_session_balloon_props.rs`・`ghost_session_scope_monitor.rs`・`ghost_session_scope_scale.rs`・`ghost_session_shell_tooltips.rs` | 形の列を定数に出す。バルーンのカーソルの 4 個 |
| `areka-session/src/{runtime_boot,ghost_session,ghost_session_runtime,ghost_seats}.rs` | 読み手の列を起動へ渡す。`mod` の行。先読みの表を渡す |
| `areka/src/roots/edit.rs`・`areka/src/install/desk.rs` | 根の変更とインストールの記録の後に、全部の席の一覧を写し直す |
| `areka/src/mcp/get_property_tests.rs`・`get_status_reload_tests.rs` | 値なしの期待 3 本を値の期待へ直す |
| `areka-sylphya/src/vocab/dotted.rs`・`doc/ukadoc-coverage/ledger/property.toml`・`doc/compat-architecture.md` | 説明の文・34 行・8 節 |

`shell_target.rs`・`state.rs`・`drain_resnap.rs`・`schedule/events.rs` は触らない。

## System Flows

### 起動の順

```mermaid
sequenceDiagram
    participant W as areka-session boot_wired（prepare_runtime と finish を呼ぶ）
    participant S as boot_runtime
    participant G as areka_ghost boot_wired
    participant K as kanade
    W->>W: assets, ShellProps, spawn_seriko makes ShownSurfaces
    W->>W: prefill ShellPropsTable scopes and shell
    W->>S: CueSinkSources with PropTables
    S->>S: fill ShellListTable, build reader list
    S->>G: boot_with_gate with GhostPropsWiring
    G->>G: fill GhostPropsTable, make StatusBoard
    G->>G: register all readers
    G->>K: spawn, then Boot
    S-->>W: runtime
    W->>W: seat, window table, position readers
```

位置の 5 項目と `sticky-window` だけは、席の表が要るので今の `ghost_session_scope_rect::wire` で登録する。窓が生える前は値なしと決まっているので（要件 12.4）、登録が `Boot` より後でも答えは変わらない。`sticky-window` は、登録までの間は「組が無い」と同じ値なしになる。

### 台本の `\s` と読みの順

```mermaid
sequenceDiagram
    participant P as talk thread
    participant K as SerikoSink
    participant T as ShownSurfaces
    participant A as seriko
    participant R as PropGetCueSink
    P->>K: cue s 10
    K->>T: lock, note, send, unlock
    T-->>A: SerikoMsg Cue
    P->>R: cue get property
    R->>T: read surface
    T-->>R: 10
```

表の鍵の中で送るので、合図と差し替えの依頼（`send_replace`）と面の出し直し（`send_reshow`）は、表と seriko に同じ順で届く。送り口は待たないチャネルで、鍵の中から読み手やほかの部品は呼ばない。鍵の順は、事実の鍵 → 表の鍵に決める。

### 出来事と表

| 出来事 | 表へすること | 所 |
|---|---|---|
| 起動・ゴーストの切り替え・読み直し | 表の束ごと新しく作り、`Boot` の前に埋める | `prepare_runtime`・`boot_runtime`・`boot_wired` |
| SHIORI だけの読み直し | 束は残る。ゴーストの値と一覧を埋め直し、`StatusBoard` は新しくし、全部を登録し直す | `rebuild_runtime_in_place` → `boot_runtime` |
| シェルの切り替え・読み直し | 頼んだ時に `ShownSurfaces` を戻り先へ替える。後始末で `ShellProps` を差し替え、今のシェルのフォルダと一覧を替える | `send_replace`・`finish_shell`・`set_shell_dir` |
| バルーンの切り替え | 今ある `set_names` の束に、カーソルの 4 値も載る | `install_scope_props` |
| ゴーストの descript の読み直し | 名前の 4 欄と、ほかの descript の値を読み直す | `GhostRuntime::set_names` |
| スコープを足した | 顔ぶれに入れる | `finish_scope` |
| 外した・足せなかった・作成待ちの取り消し | 顔ぶれから外し、`ShownSurfaces::forget` で「外れた」の印を立てる | `forget_scope_props`（3 つの場面が全部通る） |
| 切り替えの後始末が、作り直すスコープの面を出し直させる | `ShownSurfaces` の印を下ろす | `SerikoSink::send_reshow` |
| 装着が済んだ | 顔ぶれを、窓の在るスコープに合わせる | `run_attach_phase` |
| 根の変更・インストール・シェルかゴーストの切り替え・どの種類の読み直しでも | 全部の席の一覧を写し直す | `refresh_all_shell_lists` |

ゴーストの切り替えと読み直しでは、実行系と表が組で新しくなるので、前のゴーストの値は残らない。複数のゴーストは束を 1 つずつ持ち、値は混ざらない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 今の状態から答える | 全部の表と読み手 | `PullSource::read` | 出来事と表 |
| 1.2 | 3 つの道で同じ値 | 読み手の登録（1 つの `SylphyaReader`） | `register_pull` | 起動の順 |
| 1.3 | ゴーストを混ぜない | `PropTables`（ゴーストごと） | `CueSinkSources::props` | 出来事と表 |
| 1.4 | 整数の文字 | 読み手の文字の形 | `to_string` | — |
| 1.5 | 名前の大小・値の綴り | `parse_dotted`（今のまま）・`selector_matches` | — | — |
| 1.6 | 値なしと空の文字 | 読み手の `None` と `Some("")` | `PullSource::read` | — |
| 1.7 | ほかの答えを変えない | 形の重なりのテスト | 形の定数 | — |
| 2.1 | スコープの範囲 | `ShellPropsTable` の顔ぶれ | `has_scope` | 出来事と表 |
| 2.2 | 前ゼロ | `scope_selector`（今のまま） | — | — |
| 2.3 | 数でない ID | `scope_selector` の `None` | — | — |
| 2.4 | 無いスコープの答え | スコープの読み手 | `has_scope`・`surface` | — |
| 2.5 | `scope.count` | `ShellPropsTable` | `scope_count` | — |
| 2.6 | 足し引きの反映 | `finish_scope`・`forget_scope_props` | `add_scope`・`drop_scope`・`forget` | 出来事と表 |
| 3.1 | スコープの名前 | `GhostPropsTable` | `scope_name` | — |
| 3.2 | 名前なしは空 | `GhostPropsTable` | `scope_name` | — |
| 3.3 | 実際に出た面 | `ShownSurfaces` | `surface` | `\s` と読みの順 |
| 3.4 | `\s` に渡すと同じ絵 | `ShownSurfaces`（解いた後の番号） | `surface` | — |
| 3.5 | 隠れ・未表示は `-1` | `ShownSurfaces` | `surface` | — |
| 3.6 | 直後の読み | `SerikoSink` | `send_noted` | `\s` と読みの順 |
| 3.7 | 無いサーフェス | `ShownSurfaces::note` | `surface` | — |
| 3.8 | 既定のサーフェス | `ShellPropsTable`（`DefaultSurfaces` の写し） | `default_surface` | — |
| 3.9 | 再生中の番号 | `PlayingAnims` | `text` | — |
| 3.10 | 入れない物 | `LoopRuntime::publish_playing`（`playback` のシェルだけ） | — | — |
| 3.11 | 無ければ空 | `PlayingAnims` | `text` | — |
| 4.1 | 基準点 | `ScopeRectSource` と `CanonDefaultBasepos` | `RectPart::BaseX`・`BaseY` | — |
| 4.2 | 座標の系 | `os_window_rect`（今のまま） | — | — |
| 4.3 | `rect` と食い違わない | 同じ 1 回の読み | `ScopeRectSource::read` | — |
| 4.4 | `surface.x`・`.y` | `ScopeRectSource` | `RectPart::Left`・`Top` | — |
| 4.5 | 先読みの矩形 | `SurfaceRectSource` | `preview_resize` | 大きさと位置 |
| 4.6 | 実際との一致 | `project_resize` | `ResizeProjection` | 大きさと位置 |
| 4.7 | 読みで変えない | 読み手は表を読むだけ | — | — |
| 4.8 | 無い面 | `ShellPropsTable` | `surface` | — |
| 4.9 | 隠れている間 | OS の矩形・`next_show_scales` | — | — |
| 4.10 | 窓が無い | `ScopeWindowTable` | — | 起動の順 |
| 4.11 | くっついている組 | `StickyText` | `sync_scope_window_table` | — |
| 4.12 | 組が無い | `StickyText` の `None` | — | — |
| 4.13 | 引き戻す前 | `preview_resize` | — | 大きさと位置 |
| 4.14 | お座りは値なし | `project_resize` の `None` | — | — |
| 5.1 | 出せる面の全部（借りた面を含む） | `ShellProps` | `surface_list(All)` | — |
| 5.2 | 定義のある面（借りた面を含む） | `EmoWorld::surface_facts` | `surface_list(Defined)` | — |
| 5.3 | 別名を入れない | 面の表は別名を持たない | — | — |
| 5.4 | 無ければ空 | `ShellProps` | `surface_list` | — |
| 6.1 | ゴーストのカーソル | `GhostPropsTable` | `cursor` | — |
| 6.2 | 旧い綴り | `cursor_values` | — | — |
| 6.3 | バルーンのカーソル | `BalloonPropsTable` | `name_text` | — |
| 6.4 | 書かれていない | `CursorValues` の空の文字 | — | — |
| 6.5 | 使えない値もそのまま | `cursor_values`（形もファイルも見ない） | — | — |
| 6.6 | 表示を変えない | `ShellCursorAssets` に触らない | — | — |
| 7.1 | 場面の名前 | カーソルの読み手 | `CursorScene` | — |
| 7.2 | 数 | `CursorList` | `count` | — |
| 7.3 | 並びと後の行 | `CursorList::read` | — | — |
| 7.4 | 位置で引く | `CursorList` | `at` | — |
| 7.5 | 名前で引く | `CursorList` | `find` | — |
| 7.6 | 数字の括弧 | `selector_matches` | — | — |
| 7.7 | 外れ | `at`・`find` の `None` | — | — |
| 7.8 | 無いスコープ | `has_scope` | — | — |
| 7.9 | 正典に無い一覧 | 登録しない | — | — |
| 8.1 | ツールチップの答えを変えない | 着地済みの読み手（`ghost_session_shell_tooltips.rs`） | — | — |
| 8.2 | 読み手を重ねない | 形の重なりのテスト | — | — |
| 8.3 | 台帳の 5 行を変えない | 台帳の 5 行 | — | — |
| 9.1 | 並び | `shell_rows` | — | — |
| 9.2 | 隠しシェルも入れる | `shell_rows` | `ShellRow::menu_hidden` | — |
| 9.3 | 選べないシェル | `shell_rows`（今の並べ方） | — | — |
| 9.4 | 数 | `ShellListTable` | `count` | — |
| 9.5 | 位置 | `ShellListTable` | `at` | — |
| 9.6 | パス・フォルダ名・名前 | `ShellListTable` | `find` | — |
| 9.7 | 数字は名前 | `selector_matches` | — | — |
| 9.8 | 今のシェル | `GhostPropsTable::shell_dir`・`ShellListTable` | `current` | — |
| 9.9 | 値を出す名前（`ghost-uuid` が先なら 4 つ足す） | 一覧の読み手 | `ShellField` | — |
| 9.10 | `path`・`index`・`menu` | 一覧の読み手 | `ShellField` | — |
| 9.11 | 書かれていない値 | `ShellRow` の空の文字 | — | — |
| 9.12 | ほかの名前 | 登録しない | — | — |
| 9.13 | 写し直す時 | `refresh_all_shell_lists` | — | 出来事と表 |
| 10.1 | ゴーストの値 | `GhostPropsTable` | `text` | — |
| 10.2 | 空の文字 | `GhostPropsTable` | `text` | — |
| 10.3 | `path` | `GhostPropsTable` | `text` | — |
| 10.4 | 名前の一致 | 同じ欄を読む | `scope_name` | — |
| 10.5 | `username` | `GhostPropsTable` | `set_username` | — |
| 10.6 | `bind.menu` | `DressupMenus` | `read_dressup_menus` | — |
| 10.7 | 無いスコープ | `has_scope` | — | — |
| 10.8 | 値なしの名前 | 登録しない | — | — |
| 11.1 | `Status` と同じ | `StatusBoard` | `text` | — |
| 11.2 | 空の文字 | `StatusBoard` | `text` | — |
| 11.3 | `scriptbusy` を入れない | `ExecutionStatus` だけから作る | — | — |
| 11.4 | 変わった後の読み | `drive_translating` の `step` の直後 | `publish` | — |
| 11.5 | 応答を待たない | `StatusBoard` | `text` | — |
| 12.1 | シェルの切り替え | `finish_shell`・`send_replace` | `set_shell` | 出来事と表 |
| 12.2 | バルーンの切り替え | `install_scope_props` | `set_names` | 出来事と表 |
| 12.3 | ゴーストの切り替え・読み直し | `PropTables` の作り直し | — | 出来事と表 |
| 12.4 | 起動の最初の台本 | 先入れと `Boot` の前の登録 | `GhostPropsWiring` | 起動の順 |
| 12.5 | 待たない | 読み手の約束 | `PullSource` | — |
| 12.6 | 時間つきの途中 | OS の矩形・毎フレームの `ResizeFactsTable` | — | — |
| 12.7 | `%property[…]` | 今のまま | — | — |
| 13.1 | 書き込みを断る | `KEY_TABLE`（今のまま・`register_set` を呼ばない） | — | — |
| 13.2 | 断った後の読み | 表に書き込みの道が無い | — | — |
| 13.3 | SET の無い項目 | 今のまま | — | — |
| 14.1 | 台帳の 34 行 | 文書のタスク | — | — |
| 14.2 | 互換の文書 | 文書のタスク | — | — |
| 14.3 | 文書だけのウェーブ | 実装の始まりに登記 | — | — |
| 14.4 | 語彙の表の説明 | `dotted.rs` の文 | — | — |
| 15.1 | 値と値なし | 読み手ごとのテスト | — | — |
| 15.2 | 2 スコープと 0・1・5 | `shell_props_tests.rs`・通し | — | — |
| 15.3 | 直後の読みと往復 | `shown_surfaces_tests.rs`・通し | — | — |
| 15.4 | 先読みの一致 | `resize_plan_agreement_tests.rs` | — | — |
| 15.5 | 切り替えの後 | `get_property_currentghost_tests.rs` | — | — |
| 15.6 | MCP と台本 | 同上 | — | — |
| 15.7 | 今のテスト 3 本 | `get_property_tests.rs`・`get_status_reload_tests.rs` | — | — |
| 15.8 | 着地済みのテスト | 変えずに通す | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| surface_facts | emo-compose | 面の外形と定義の有無を値で出す | 4.5, 5.1–5.4 | `SurfaceExtents` (P0) | Service |
| resize_plan | placement | 大きさの変化の位置を計算する | 4.5–4.7, 4.13, 4.14 | `project_anchor` (P0) | Service |
| ShownSurfaces | seriko | 台本の順の今の面を持つ | 3.3–3.7, 2.4 | `SurfaceResolver` (P0) | State |
| PlayingAnims | seriko | 再生中の番号を持つ | 3.9–3.11 | `LoopRuntime` (P0) | State |
| StatusBoard | kanade | 運行の状態を写す | 11.1–11.5 | `ExecutionSnapshot` (P0) | State |
| GhostPropsTable | ghost | ゴーストの値を持ち、答える | 3.1, 3.2, 6.1, 6.2, 6.4–6.6, 9.8, 10.1–10.5 | `descript_values` (P0) | State |
| ShellPropsTable | runtime | シェルの値とスコープの顔ぶれを持つ | 2.1–2.6, 3.8, 5, 7, 10.6, 10.7 | `ShellProps` (P0) | State |
| ShellListTable | runtime | シェルの一覧を持ち、引く | 9.1–9.13 | `shell_rows` (P0) | State |
| ResizeFactsTable | runtime | 先読みの材料を持つ | 4.5, 4.9, 4.14, 12.6 | `EmoPresenter` (P0) | State |
| 読み手と登録 | session・ghost | 表から答える | 1.1–1.7, 4.1–4.12, 12.4, 12.5 | `register_pull` (P0) | Service |

### emo-compose

#### surface_facts

```rust
/// サーフェス 1 つの、表の外へ値で渡せる事実。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceFact {
    /// 倍率を掛ける前の外形。描けない面（幅か高さが 0・上限越え）は `None`。
    pub extent: Option<(u32, u32)>,
    /// `surfaces.txt` に定義が在るか（`surface.append` だけの面を含む）。
    pub defined: bool,
}

impl EmoWorld {
    /// 面の番号の小さい順に、全部の面の事実を出す。
    pub fn surface_facts(&self) -> std::collections::BTreeMap<u32, SurfaceFact>;
}
```

- 前提: `bind_atlas` の後に呼ぶ。前に呼ぶと外形は全部 `None` になる。
- 不変: `extent` は、同じ面を `Composer::plan` で組んだときの `DrawPlan::extent` と等しい。どの着せ替えとコマの組でも変わらない。

### placement

#### resize_plan

```rust
/// 大きさの変化で置く位置（引き戻しと寄せを当てる前）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResizeProjection {
    /// 揃え方の射影へ渡した左上（下端の吸着では、足元の中央を留めた後）。
    pub raw: PointPx,
    pub position: PointPx,
}

/// 今の左上・今の大きさ・新しい大きさから位置を計算する（純粋）。お座りは相手の窓が要るので `None`。
pub fn project_resize(
    anchor: Anchor,
    top_left: PointPx,
    current: Option<SizePx>,
    new_size: SizePx,
    snapshot: Option<&MonitorSnapshot>,
) -> Option<ResizeProjection>;

/// `\s` で大きさが `new_size` の面を出したときの窓の矩形（純粋・引き戻す前）。
/// `shift` は面の `move` で今ずれている分で、面を替えると 0 に戻る。
pub fn preview_resize(
    anchor: Anchor,
    current: RectPx,
    shift: PointPx,
    new_size: SizePx,
    snapshot: Option<&MonitorSnapshot>,
) -> Option<RectPx>;

/// 窓に当てた面の `move` のずれ（記録が無ければ 0）。
pub fn applied_shift(world: &World, window: Entity) -> PointPx;
```

- `preview_resize` は、お座りなら大きさを見る前に `None` を返す。それ以外で大きさが同じでずれが 0 なら `current` をそのまま返す。ほかは、左上からずれを引いて `project_resize` を呼ぶ。
- `resize_window_by` は、タグの倍率で原点を留める道（`KeepOrigin`）を除き、`project_resize` を先に呼ぶ。`Some` なら `guard_resize_position` を当て、`None`（お座り）なら今の `place_anchored` を通る。
- 記録（`warn!`・`debug!`・`info!`）の文と条件は変えない。
- 続けて面を替えても結果は同じになる。足元の中央は、幅の半分の切り捨てを同じ式で足し引きするので動かない。

#### read_dressup_menus

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DressupMenu { Hidden, Auto, #[default] Manual }

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DressupMenus { /* 書かれたスコープだけ */ }

impl DressupMenus {
    pub fn for_scope(&self, scope: usize) -> DressupMenu;
}

/// シェルの descript の `sakura.menu`・`kero.menu`・`char<n>.menu` を読む。
pub fn read_dressup_menus(shell_kv: &BTreeMap<String, String>) -> DressupMenus;
```

スコープの綴りの読み方は、同じファイルの既定の面と揃える。`hidden`・`auto` のほかの値は `Manual`（答えは `none`）にする。`popup-menu-shell-look` は同じ関数を使える。

### seriko

#### ShownSurfaces

```rust
/// 台本の順で決まる、スコープごとの今のサーフェス。複製は同じ表を指す。
#[derive(Clone)]
pub struct ShownSurfaces(/* Arc<RwLock<..>> */);

impl ShownSurfaces {
    pub(crate) fn new(
        resolver: SurfaceResolver,
        surface_ids: BTreeSet<u32>,
        naming: NamingDefaults,
    ) -> Self;
    /// 合図を映してから、同じ鍵の中で `send` を呼ぶ。面に関わらない合図は鍵を取らずに送る。
    pub(crate) fn send_noted(&self, cue: &TalkCue, send: impl FnOnce());
    /// シェルの差し替えを映してから、同じ鍵の中で `send` を呼ぶ。
    pub(crate) fn send_replaced(
        &self,
        resolver: SurfaceResolver,
        naming: NamingDefaults,
        fallback: &ShellSurfaceFallback,
        keep: &BTreeSet<ActorKey>,
        send: impl FnOnce() -> bool,
    ) -> bool;
    /// 残さないスコープの行を消す（バルーンの差し替え）。
    pub(crate) fn retain(&self, keep: &BTreeSet<ActorKey>);
    /// 外した・作れなかった・作成を取り消したスコープの行に「外れた」の印を立てる（番号は残す）。
    pub fn forget(&self, scope: u32);
    /// 面の出し直しの依頼で印を下ろしてから、同じ鍵の中で `send` を呼ぶ。
    pub(crate) fn send_reshown(&self, scope: &ActorKey, send: impl FnOnce() -> bool) -> bool;
    /// 今出ているサーフェス。隠れている・まだ出していない・外れている・行が無いは `None`。
    pub fn surface(&self, scope: u32) -> Option<u32>;
    /// `\s[id]` が実際に出すサーフェス。
    pub fn resolve(&self, scope: u32, id: u32) -> Option<u32>;
}

impl SerikoSink {
    pub fn shown_surfaces(&self) -> ShownSurfaces;
    pub fn playing_anims(&self) -> PlayingAnims;
}
```

行は「頼まれた面」と「出ている面」と「外れた」の印を持つ。seriko は無い番号でも状態を替えるので、次のシェルの差し替えで戻り先を決めるには頼まれた面が要る。

| 出来事 | 頼まれた面 | 出ている面 | 「外れた」の印 |
|---|---|---|---|
| `\s` で在る面（番号で出す `ShowSurface` も同じ・こちらは別名を通さない） | その面 | その面 | 下ろす |
| `\s` で無い面 | その番号 | 変えない | 変えない |
| `\s[-1]` | 隠す | なし | 変えない |
| 解けない `\s` | 変えない | 変えない | 変えない |
| `\p` の名指し（まだ何も頼まれていない・後に `\s` が続かない） | 候補の最初に在る面 | 同じ | 無い（新しい行） |
| `\p` の名指し（もう何か頼まれている） | 変えない | 変えない | 変えない |
| シェルの差し替え（残すスコープ） | 頼まれた面が在れば `ShellSurfaceFallback::settle` で決める | 決めた面（戻り先が無ければなし） | 変えない |
| 差し替えで残さないスコープ | 行を消す | 行を消す | 行を消す |
| 外した・作れなかった・作成を取り消した | 変えない | 変えない | 立てる |
| 面の出し直しの依頼（`send_reshow`） | 変えない | 変えない | 下ろす |

- バルーンの差し替えの依頼では、シェルの面は変えず、残さないスコープの行だけを消す。
- 差し替えでは、`resolver`・名指しの候補（依頼の `naming_defaults`）・番号の集まり（依頼の `fallback.surface_ids`）も新しい物に替える。`fallback.lacks_material()` のときは、seriko と同じく面を替えない。
- 名指しの面の選び方は `naming_surface(defaults, surface_ids, scope) -> Option<u32>` に取り出し、seriko の `on_scope_named` と共に使う。seriko の側の集まりも差し替えの依頼で同じ物に替わるので、差し替えの直後に初めて名指したスコープでも、表と画面は食い違わない。
- 外形が描けない面も「在る面」として番号を返す。`\s` は受け付けられ、何も描かれないだけだからである。
- 「外れた」の印は、行を消さずにこの表の鍵の中で持つ。seriko は、作れなかったスコープと取り消したスコープの面を忘れないからである。行を消すと、次の 2 つの場面で画面と食い違う。
  - 切り替えの後始末が、外したスコープを作り直して前の面を出し直す。依頼の後・取り消しの前に届いた `\s` の番号も、出し直しで画面に出る。印を下ろせば、覚えていた番号を答えられる。
  - 作れなかったスコープを `\s` なしで名指し直す。seriko はもう決まっているとして何も出さない。印を下ろさないので `-1` のままになり、画面と合う。
- 印は `\s` の合図で下りるので、名指し直した直後（`\p[2]\s[10]`）の読みは、窓が出来るのを待たずに `10` になる。
- 作れなかったスコープを `\s` なしで名指し直した後に、動く絵のコマが面を出すと、次の `\s` までは `-1` と画面が食い違いうる。コードを読んだ推測で、確かめていない。起きるなら 8 節に書く。
- 上限を越えるスコープの合図は、手前の `ScopeGate` が落とすので届かない。

#### PlayingAnims

```rust
/// スコープごとの、シェルの面に直に書かれた再生中のアニメーションの番号。
#[derive(Clone, Default)]
pub struct PlayingAnims(/* Arc<RwLock<..>> */);

impl PlayingAnims {
    /// 小さい順のカンマ区切り。再生中が無いスコープは空の文字。
    pub fn text(&self, scope: u32) -> String;
}

impl LoopRuntime {
    /// `playback` のシェルの分を、前に書いた列と比べ、違うときだけ書く。
    pub(crate) fn publish_playing(&mut self);
}
```

- 表の取っ手は `LoopRuntime` が持つ。`handle_message` の引数は変わらず、直に呼ぶ今のテストも変わらない。
- 呼ぶのは、メッセージ 1 件の処理の終わりの 1 か所（`handle_message` と、殻が先に捌く差し替えの腕）である。刻みも `\s` も着せ替えも同じ所を通る。
- 比べるだけの回は確保しない。書く回も、スコープごとの列の容量を使い回す。面が替わって空になった列も残す。
- `parts`（部品の時計）は読まない。着ているだけの着せ替えは `playback` に入らない。
- 読める値は最後に処理した刻みのものなので、最大 1 刻み（16 ミリ秒）遅れる。

### kanade

#### StatusBoard

```rust
/// 運行の状態の写し。複製は同じ写しを指す。
#[derive(Clone)]
pub struct StatusBoard(/* Arc<RwLock<ExecutionSnapshot>> と &'static OnlineCounter */);

impl StatusBoard {
    /// 何もしていない状態から始める。
    pub fn new(online: &'static OnlineCounter) -> Self;
    pub(crate) fn publish(&self, snapshot: ExecutionSnapshot);
    /// SHIORI の `Status` と同じ文字。付けないときは空の文字。
    pub fn text(&self) -> String;
}
```

- `KanadeConfig` に `status_board: Option<StatusBoard>`（既定 `None`）を足す。
- 写すのは `drive_translating` の 2 つの `step` の直後で、`execute_batch` より前にする。`execute_batch` が台本を起こし SHIORI を待つので、後に置くと、台本の最初の読みに `talking` が入らず、SHIORI からの問い合わせにも古い値を返す。
- 写すのは `State::snapshot()` で、`get_status` と同じ元である。切り替えと終了の各段で送る `Status` は `snapshot_without_talk()` から作られるので、その間だけ `talking` の有無が違いうる。8 節に書く。
- `online` は写しの値を使わず、読むときに `OnlineCounter::is_online`（鍵なし）で合わせる。kanade がメッセージを受けるまでの遅れが無くなる。

### ghost

#### GhostPropsTable と読み手

```rust
/// descript に書かれた値（無い鍵は空の文字）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GhostDescriptValues {
    pub craftman: String,
    pub craftmanw: String,
    pub craftmanurl: String,
    pub homeurl: String,
    /// `char<n>.name`（n は 2 以上）。
    pub char_names: BTreeMap<u32, String>,
    pub cursors: CursorValues,
}

/// `mousecursor`（無ければ `cursor`）と `.arrow`・`.hand`・`.grip`・`.text`・`.wait`。書かれた綴りのまま。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CursorValues { pub base: String, pub arrow: String, pub hand: String, pub grip: String, pub text: String, pub wait: String }

/// 読めなければ `None`。
pub fn ghost_descript_values(master_dir: &Path) -> Option<GhostDescriptValues>;
pub fn balloon_cursor_values(balloon_dir: &Path) -> CursorValues;

#[derive(Clone, Default)]
pub struct GhostPropsTable(/* Arc<RwLock<..>> */);

impl GhostPropsTable {
    pub fn fill(&self, ghost_dir: &Path, mount: &MountModel, values: GhostDescriptValues);
    pub fn set_username(&self, value: Option<String>);
    pub fn set_shell_dir(&self, dir: PathBuf);
    pub fn shell_dir(&self) -> Option<PathBuf>;
    /// 0 は `sakura.name`・1 は `kero.name`・2 以上は `char<n>.name`。無ければ空の文字。
    pub fn scope_name(&self, scope: u32) -> Option<String>;
    pub fn text(&self, key: GhostPropKey) -> Option<String>;
}

pub type PullEntry = (PullShape, Arc<dyn PullSource>);

/// 起動へ渡す、ゴーストの値の表と、`Boot` の前に登録する読み手の列。
#[derive(Default)]
pub struct GhostPropsWiring {
    pub table: GhostPropsTable,
    pub sources: Vec<PullEntry>,
}
```

- `boot_with_gate` に引数 `props: GhostPropsWiring` を足す。`GhostBootOptions` には足さない（構造体を直に組むテストが 30 か所を超えるため）。
- `boot_wired` は、マウントの解決の後に表を埋め、`username` を空に戻し、`StatusBoard` を作り、16 個と `sources` を登録してから kanade を起こす。
- `username` は `make_username_resource_sink` が番人へ渡すのと同じ所で表へも写す。答えていなければ `None` のままで、読みは値なしになる。
- `currentghost.keroname` は `kero.name` をそのまま返し、`%keroname` の代わりの値（本体側の名前）を使わない。`scope(1).name` と揃えるためである。
- `path` はゴーストの根（`…\ghost\<フォルダ>`）の絶対パスに `\` を付ける。SSP の測りと同じ場所である。
- LogSink へ倒れた起動（窓なし）では `sources` が空になり、ゴーストの値と `status` だけが答える。

#### shell_rows

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellRow {
    pub folder: String,
    pub dir: PathBuf,
    pub name: String,
    pub craftman: String,
    pub craftmanw: String,
    pub craftmanurl: String,
    pub homeurl: String,
    pub menu_hidden: bool,
}

/// `shells_for(…, true)` と同じ並びの、隠しシェルを含む一覧。
pub fn shell_rows(roots: &BasewareRoots, ghost_dir: &Path) -> Vec<ShellRow>;
/// シェルのフォルダ 1 つの行（一覧に無いシェルを着ているとき用）。
pub fn shell_row(dir: &Path) -> ShellRow;
```

並べる処理を `shells_for` から取り出して共に使う。メニューと一覧の順は同じ関数で決まる。`craftmanurl`・`homeurl` は `Identity` に足さず、シェルごとに descript をもう 1 度読む。

`ghost-uuid` が先に着地していれば、`ShellRow` に、そのシェルの `Identity::uuid_keys` の写しを持たせ、`uuid`・`uuid_base`・`metainfo`・`githubrepo` を答える。4 つだけは、無い値を空の文字でなく値なしにする（`ghost-uuid` の決めと同じ）。着地していなければ、4 つの形を登録しない。

### runtime

#### PropTables と ShellPropsTable

```rust
/// ゴースト 1 体ぶんの表の取っ手（複製は同じ表を指す）。
#[derive(Clone)]
pub struct PropTables {
    pub ghost: GhostPropsTable,
    pub shell: ShellPropsTable,
    pub shell_list: ShellListTable,
    pub shown: ShownSurfaces,
    pub playing: PlayingAnims,
    pub resize: ResizeFactsTable,
}

/// 1 つのシェルの、読み込みで決まる値。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShellProps {
    pub surfaces: BTreeMap<u32, SurfaceFact>,
    pub cursors: CursorList,
    pub menus: DressupMenus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceListKind { All, Defined }

#[derive(Clone, Default)]
pub struct ShellPropsTable(/* Arc<RwLock<..>> */);

impl ShellPropsTable {
    pub fn set_shell(&self, props: Arc<ShellProps>);
    pub fn set_defaults(&self, defaults: DefaultSurfaces);
    pub fn set_scopes(&self, scopes: impl IntoIterator<Item = u32>);
    pub fn add_scope(&self, scope: u32);
    pub fn drop_scope(&self, scope: u32);
    pub fn has_scope(&self, scope: u32) -> bool;
    /// 最大の番号 + 1。
    pub fn scope_count(&self) -> u32;
    pub fn default_surface(&self, scope: u32) -> Option<u32>;
    pub fn surface(&self, id: u32) -> Option<SurfaceFact>;
    pub fn surface_list(&self, kind: SurfaceListKind) -> String;
    pub fn shell(&self) -> Arc<ShellProps>;
}
```

- `surface.num` の答えは次の順で決める。負の番号は `-1`。ほかは `ShownSurfaces::surface`、無ければ `-1`。外したスコープは `ShownSurfaces::forget` が印を立てるので `-1` になる。
- これにより、`\p[2]\s[10]\![get,…]` のように窓を作っている途中のスコープでも、`surface.num` はすぐ答える。ほかの項目は `has_scope` で決めるので、窓が出来るまで値なしになる。
- 顔ぶれは、起動で資産の在るスコープを先に入れ、装着の後で窓の在るスコープに合わせる。

#### CursorList

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorDef { pub scope: u32, pub scene: CursorScene, pub region: String, pub value: String }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CursorList(Vec<CursorDef>);

impl CursorList {
    pub fn read(braces: &[CursorBrace]) -> Self;
    pub fn count(&self, scope: u32, scene: CursorScene) -> usize;
    pub fn at(&self, scope: u32, scene: CursorScene, index: u32) -> Option<&CursorDef>;
    pub fn find(&self, scope: u32, scene: CursorScene, region: &Selector) -> Option<&CursorDef>;
}

/// 括弧の中の選び方が名前に当たるか。英字の大小を区別せず、数字だけの名前は数として比べる。
pub fn selector_matches(selector: &Selector, name: &str) -> bool;
```

行の読み取りは、カーソルの表示が使う `heading_scope`・`read_row` をそのまま使う。読めない行はどちらからも外れるので、数え方が揃う。同じスコープ・場面・綴りの行は前の行を消し、後の行をその位置に足す。値は第 3 欄から後ろをつないだ原文にする。`selector_matches` はシェルの一覧でも使う。`u32` に収まらない数字だけの名前は、`parse_dotted` が先に断るので引けない。`key.rs` は触らず、制限として 8 節に書く。

#### ShellListTable

```rust
#[derive(Clone, Default)]
pub struct ShellListTable(/* Arc<RwLock<..>>（行の列と `worn`） */);

impl ShellListTable {
    /// `worn` は今着ているシェルの行。一覧に無いとき（着たまま根を外したとき）だけ渡す。
    pub fn set(&self, rows: Vec<ShellRow>, worn: Option<ShellRow>);
    pub fn count(&self) -> usize;
    pub fn at(&self, index: u32) -> Option<(usize, ShellRow)>;
    /// 絶対パス → フォルダ名 → `name` の順に一覧を 3 回探す。
    pub fn find(&self, selector: &Selector) -> Option<(usize, ShellRow)>;
    /// 今のシェルのフォルダの行（`same_root`・綴りだけを比べる）。一覧に無ければ `worn` を返し、位置は `None`。
    pub fn current(&self, dir: &Path) -> Option<(Option<usize>, ShellRow)>;
}
```

#### ResizeFactsTable と毎フレームの相

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeFacts {
    pub anchor: Anchor,
    pub shift: PointPx,
    /// 次に面を出すときの倍率と、合計の上限で下げたタグの倍率。
    pub ratio: ScaleRatio,
    pub tag: TagScale,
}

#[derive(Clone, Default)]
pub struct ResizeFactsTable(/* Arc<RwLock<..>> */);

impl ResizeFacts {
    /// 外形に倍率を掛けた窓の大きさ。`i32` に収まらなければ `None`。
    pub fn window_size(&self, native: (u32, u32)) -> Option<SizePx>;
}

impl ResizeFactsTable {
    pub fn get(&self, scope: u32) -> Option<(ResizeFacts, Option<Arc<MonitorSnapshot>>)>;
}

// areka-emo-present
impl EmoPresenter {
    /// 次に面を出すときの（倍率, タグの倍率）。登録の無い対象は `None`。
    pub fn next_show_scales(&self, world: &World, target: TargetId) -> Option<(ScaleRatio, TagScale)>;
}
```

`areka-session` は emo-compose と emo-present を通常の依存に持たないので、倍率を掛ける計算は `window_size` に閉じ込める。

倍率の読みは `resize_facts_publish.rs` の trait `ShowScaleSource`（`next_show_scales` 1 つ・本物は `EmoPresenter`）を通す。形は `move_shift.rs` の `MoveShiftSource` に倣い、テストは偽物を渡す。

`run_seat_phases` の終わりで、窓の在るスコープの値を World と表示の層から読み、表と違うときだけ書く。変わらないフレームは読みの鍵だけで、確保しない。作業領域の写しは、変わったときだけ作り直す。

### session

#### 読み手の登録

| 登録する時 | 所 | 形の数 |
|---|---|---|
| `Boot` の前 | `areka-ghost` の `ghost_props.rs` | 16（ゴーストの値 9・カーソル 6・`status`） |
| `Boot` の前 | `ghost_session_props.rs` | 10（`scope.count`・スコープの 4・面の一覧 2・`bind.menu` 3） |
| `Boot` の前 | `ghost_session_cursor_props.rs` | 20（4 つの一覧 × 5） |
| `Boot` の前 | `ghost_session_shell_list.rs` | 25（`count` と、8 つの名前 × `index(*)`・`(*)`・`current`）。`ghost-uuid` が先に着地していれば 37（名前が 12 になる） |
| `Boot` の前 | `ghost_session_balloon_props.rs` | 4（着地済みの 19 も同じ列で渡す） |
| 席を据える時 | `ghost_session_scope_rect.rs`・`ghost_session_surface_rect.rs` | 6（`x`・`y`・`surface.x`・`.y`・`surface(*).rect`・`sticky-window`） |

合わせて 81 個になる（`ghost-uuid` が先なら 93 個）。バルーンの読み手は今 `rewire_runtime_consumers` が登録しているので、表の束が在る起動ではそちらの登録をやめ、束の無い起動だけに残す。各モジュールは形の文字を定数の配列で出し、登録もテストもその配列を使う。`ghost_session_props_shapes_tests.rs` は、新しい形と着地済みの `currentghost.` の形（ツールチップの 5 個を含む）を全部集め、互いに違うことと数を確かめる。

```rust
/// `Boot` の前に登録する読み手の列。
pub(crate) fn boot_sources(tables: &PropTables, balloon: &BalloonPropsTable) -> Vec<PullEntry>;

/// 動いている全部の席の一覧を写し直す（`areka-runtime` の `shell_list.rs` に置く）。
pub fn refresh_all_shell_lists(world: &World);
```

**`char<数>.bind.menu`**。表の形は完全一致で引かれるので、`currentghost.char*.bind.menu` で登録しても `char2` は当たらない。`PullRegistry::find` で、完全一致が無いときに限り、`char` と数字だけの区切りを `char*` に替えてもう 1 度引く。書き込みの仕分けが使う `is_char_n` を共用する。スコープを足すたびに登録する案は、取り消す口が無く、登録の場所が増えるので採らない。

**位置の読み手**。`RectPart` に `BaseX`・`BaseY` を足し、`CanonDefaultBasepos.basepos(幅, 高さ)` を左上に足す。`\![move]` の `canon_basepos` と同じ関数なので、基準点がずれない。矩形は 1 回の読みで得る。

**くっついている組**。`StickyText`（`Arc<RwLock<Option<String>>>`）を `ScopeRectWiring` に置く。`sync_scope_window_table` の問い合わせに `Option<Ref<StickyGroupLedger>>` を足し、帳簿が変わったときだけ文字を作る。組は帳簿の並び（作られた順）、組の中は `BTreeSet` の順である。

**先読みの表**。`SurfaceRectSource` は `ScopeWindowTable`・`WindowRectFn`・`PropTables` を持つ。`wire` に `Option<PropTables>` を渡し、席を据える所では `GhostSession` が抱えている結線から、作り直しでは `rewire_runtime_consumers` の `tables` から渡す。

**シェルの一覧を写す時**。起動と作り直しは `boot_runtime` が `Boot` の前に行う。シェルの切り替えと読み直しは `areka-runtime` の `frame/switch.rs` の `set_shell_dir` が今のフォルダを替えた後に、ゴーストの切り替えと読み直し（SHIORI だけ・descript を含む）は新しい表か値が入った後に、全部の席を写し直す。`set_shell_dir` のすぐ後に `OnShellChanged` を送るので、写し直しは知らせで上の層へ伝えず、同じクレートの `refresh_all_shell_lists` をその場で呼ぶ。根の変更は `areka/src/roots/edit.rs` の `apply`、インストールは `areka/src/install/desk.rs` の `record_installed` の終わりで、全部の席を写し直す。`record_installed` は背景のスレッドへ答える前に走るので、インストールの完了を知らせる台本は新しい一覧を読む。写し直した一覧に今のシェルの行が無い席では、`shell_row` で読んだ 1 行を `worn` に入れる。`shelllist.current` は `index` だけが値なしになり、ほかの値は返り続ける。

## Data Models

表はどれもメモリの上だけに在り、保存しない。書き手と寿命は次のとおり。

| 表 | 書き手 | 寿命 |
|---|---|---|
| `GhostPropsTable`・`ShellPropsTable`・`ShellListTable`・`ResizeFactsTable` | UI（`username` だけ kanade） | ゴーストの起動ごと |
| `ShownSurfaces` | 台本のスレッドと UI | seriko と同じ |
| `PlayingAnims` | seriko | seriko と同じ |
| `StatusBoard` | kanade | 実行系と同じ |

2 つの表を読む項目は、切り替えの途中に片方だけが新しいことがある。シェルを頼んでから後始末が済むまでの数フレームの間、`surface.num` は新しいシェルの番号、`shelllist.current` と `surfacelist` は前のシェルの値になる。要件 12 は切り替えが終わった後の値を定めるので、これを許す。1 つの鍵にまとめて揃えることはしない。

## Error Handling

- 読み手は失敗しても `None`（値なし）か決まった文字を返し、パニックしない。鍵の毒は中身をそのまま使う。
- 値なしになる場面のうち、作者の誤りでないもの（窓が OS から読めない・大きさが `i32` に収まらない）は `debug!` を 1 件残す。
- ゴーストの descript を読めないときは、今ある `catalog_descript_unreadable` の `warn!` 1 件を出し、値を空の文字にする。`set_names` での読み直しに失敗したときは、前の値を保つ。
- 表の束を持たない起動（LogSink）は、読み手を登録しないことで値なしになる。`debug!` を 1 件残す。
- 登録の形が読めないのは作り手の誤りなので、今の読み手と同じく `expect` で止める。

## Testing Strategy

単体テストは実機・実 GPU・時計を使わない。シェルの切り替えの通し（統合テスト 3）は、装着の相が GPU の資源を待つので、今ある窓と GPU つきの足場（`shell_balloon_switch_session_lap_test_support.rs`）を使う。窓の矩形は `ScopeRectReadSeam` で偽の値を返す。

### Unit Tests

1. **`resize_plan_agreement_tests.rs`**（4.6, 4.13, 4.14, 15.4）: 揃え方 5 つ × 大きさの組（同じ・大きい・小さい・奇数の幅）× ずれの有無 × モニタ 1 枚と 2 枚で、`preview_resize` と、World の上で `resize_window_by` → `apply_char_shift(0)` を通した後の `WindowPos` を比べる。引き戻しの起きる場面と、既定の位置の自由な揃え方の窓が大きくなって寄せが起きる場面では、先読みがどちらもする前の矩形になる。お座りは `None` になる。
2. **`surface_facts_tests.rs`**（4.5, 5.1–5.4）: 検体のシェルの全部の面で、着せ替えなし・全部着たときの `Composer::plan` の外形と一致する。画像だけの面・`surface.append` だけの面・別名だけの番号・幅 0 の面を分けて確かめる。合成シェルの借りた面が一覧に入り、相手に定義が在る面だけが `defined` になることも見る。
3. **`shown_surfaces_tests.rs`**（3.3–3.7, 15.3）: 上の表の全部の行、別名、番号が別名の鍵でもあるシェルの例外、スコープを外した後の `-1` と `\p[2]\s[10]` で名指し直した直後の `10`、返した番号を `\s` に渡すと同じ面になること。同じ合図の列を seriko の `handle_message` にも流し、在る面では両者の今の面が同じになること。差し替えの直後の初めての名指し・番号の引き継ぎ・外した後の出し直し・依頼の後で取り消しの前に届いた `\s`・作れなかったスコープの `\s` なしの名指し直しも通す。合図と差し替えを 2 スレッドから送り、表と受信の順が同じになること。
4. **`looper_playing_tests.rs`**（3.9–3.11）: 再生の始まりと終わり・面の切り替え・部品とバルーンの除外・着ているだけの着せ替えの除外。今ある `looper_alloc_tests.rs` に、表をつないだ刻みが確保しない場面を足す。
5. **`status_board_tests.rs`**（11.1–11.5）: `execute_batch` の先の偽の受け手が、台本の起動を受けた時点で表を読み、`talking` が入っている。偽の SHIORI が応答を止めている間も答える。`online` の数を変えた直後の読み。`scriptbusy` が入らない。
6. **`ghost_props_tests.rs`・`descript_values_tests.rs`**（3.1, 3.2, 6.1–6.5, 10.1–10.5）: 新旧の綴り・読めない形・空の値・`username` の有無・名前の読み直し。
7. **`shell_props_tests.rs`・`shell_cursor_list_tests.rs`・`shell_list_tests.rs`**（2.1–2.6, 5, 7, 9, 10.6, 10.7, 15.2）: スコープ 0・1 と 0・1・5。カーソルの並び・後の行・大小違い・数字の名前・ファイルの無い行。一覧の並びが `shells_for` と同じこと、隠しシェル、`007` と `7`、末尾の `\`。
8. **`pull_tests.rs` への追加**（10.6）: `char2`・`char10` が `char*` に当たり、`char`・`charx` は当たらない。完全一致が先に選ばれる。

### Integration Tests

1. **起動の最初の読み**（12.4）: `Boot` の台本の 1 つ目の合図で読む偽の受け手を使い、位置を除く項目が値を返すことを、窓を作らずに確かめる。
2. **MCP と台本**（1.2, 1.3, 15.6）: ゴースト 2 体で、対象の 39 行（ツールチップは着地済みの答え）を `get_property` と `\![get,property,…]` の両方で読み、同じ答えになり、混ざらない。
3. **切り替えと読み直し**（12.1–12.3, 15.5）: シェル・バルーン・ゴースト・SHIORI だけ・descript の 5 通りで、前後の値が全部替わる。今のサーフェスが新しいシェルに無いときの戻り先も見る。
4. **シェルの一覧の写し直し**（9.8, 9.13）: ゴースト 2 体で、根の変更・インストールの記録・片方の読み直しの後に、両方の `shelllist.count` が替わる。最上位の `shell/` のシェルを着たまま根を外しても `shelllist.current.name` が返り、`index` は値なしになる。
5. **書き込み**（13.1–13.3）: SET 有効の名前へ書くと `warn!` が 1 件残り、読みは変わらない。
6. **先読みと毎フレームの相**（4.5, 4.6, 4.9, 12.6, 15.4）: 今ある大きさの偽の供給源（`PhysicalSizeSource`）と、倍率の偽の供給源（下の `ShowScaleSource`）を使う枠組みで、読んだ値と、次の面の大きさを報告した後の窓を比べる。隠れている間の倍率の変更と、時間つきの `\![move]` の途中も通す。
7. **形の重なり**（1.7, 7.9, 8.2, 9.12, 10.8）: 新しい形の数と重なり、値なしと決めた名前が `NG:` になること。

着地済みのテストは、要件 15.7 の 3 本のほかは期待を変えない。

### Windows で測る物（最初のタスク）

| 測る物 | 仮の答え | 外れたときに直す所 |
|---|---|---|
| `surface_facts` の写しの時間（面の多い検体のシェル） | 読み込みの時間に比べて無視できる（表の写しだけで、合成も画像の読み取りも無い）。目安は 5 ミリ秒以内 | `SurfaceExtents` を `Arc` で持たせ、写さずに共有する。型 `ShellProps` の中だけが変わる |
| `shell_rows` の時間（シェルが多い根・遅い置き場） | UI のスレッドで呼んでよい。メニューの「シェル」が、開くたびに同じ走査をしている。目安は、1 体分の時間に動いているゴーストの数を掛けて 50 ミリ秒以内 | 根の変更とインストールの後の写し直しだけを作業スレッドへ移し、番号で古い結果を捨てる。起動と切り替えは今のまま。`refresh_all_shell_lists` の中だけが変わる |

どちらが外れても、表・読み手・`project_resize` の骨組みは変わらない。

## Performance & Scalability

- 毎フレームに足すのは、窓の在るスコープごとの部品 3 つの読みと比較だけで、確保は無い。
- 台本の合図 1 つに足すのは、面と名指しの合図の書きの鍵 1 回である。
- 読みの費用は、表の写しと、位置の項目だけ OS への 1 回である。

## 並行する spec との調整

| spec | 重なる所 | 約束 |
|---|---|---|
| `shell-tooltip`（着地済み） | ツールチップの 5 行 | 値も書き込みも向こうが持つ。本 spec は 5 つの形を登録せず、形の列を定数に出すだけにする。`rewire_runtime_consumers` の登録の時と所も変えない |
| `composite-shell`（着地済み） | 面の番号・`surfacelist`・外形 | 借りた面は同じ `EmoWorld` に入るので、`surface.num` と `rect` はそのまま使える。割り当てた番号も `\s` で出せるので `all` に入れ、相手に定義が在れば `defined` にも入れる |
| `seriko-missing-surface-default` | 無い面の `\s` の後の `surface.num` | 直すのは `ShownSurfaces` の「無い面」の 1 行だけ。どちらが先でもよい |
| `surfaces-basepos` | 基準点・下端中央の付け替え | `RectPart::BaseX`・`BaseY` と `project_resize` の付け替えを、宣言の基準点に合わせて直す。面ごとの基準点は `SurfaceFact` に足せる |
| `ghost-uuid` | 括弧の中の引き方・`catalog.rs`・`key.rs`・`shelllist` の 4 つの名前 | 引く関数は `ShellListTable::find` の 1 か所。`key.rs` は触らない。向こうが先に着地していれば、本 spec が `shelllist` の `uuid`・`uuid_base`・`metainfo`・`githubrepo` を `Identity::uuid_keys` から出す。`currentghost.` の直下の 4 つは向こうが登録し、本 spec は登録し直さない |
| `shell-descript-default-surface` | 既定のサーフェス・名指しの候補 | 名指しの候補は、差し替えの依頼の `naming_defaults` から写すので、どちらが先でもよい。向こうが先に着地していれば、本 spec が、決め直した既定のサーフェスを `OnShellChanged` より前に `ShellPropsTable::set_defaults` へ入れる |
| `zorder-front-back` | くっついている組の帳簿 | 読む所は変わらない。向こうが先に着地していれば、テストの種まきの引数と、台帳の注記（ゴーストの descript の組も含める）を合わせる |
| `ghost-material-metadata` | `Identity`・`catalog_shells.rs` | `Identity` に欄を足さない。`catalog_shells.rs` は並べる処理の取り出しがぶつかるので、同じウェーブに置かない |
| `popup-menu-shell-look` | `*.menu` の読み取り | `read_dressup_menus` を使う。`bind.menu` の持ち主は本 spec |
| `property-catalog-lists` | 一覧の引き方・`property.toml`・8 節 | `selector_matches` と「パス → フォルダ名 → 名前」の順を手本にする |
| `system-property-values`・`zorder-property` | 台帳・8 節・形の重なりのテスト | 名前は重ならない。`currentghost.` に足す側が形のテストへ足す |
| `surface-restore-event` | 今の面 | `ShownSurfaces::surface` を使える。向こうが先に着地していれば、本 spec が `frame/stage_facts.rs` の読み元を `current_surface_id` から `ShownSurfaces::surface` へ替える（描けない面の答えを `surface.num` と揃えるため） |

## 文書と台帳

実装の始まりに `sticky-window` の担当を本 spec に直し（33 行 → 34 行）、終わりに 34 行を証拠（読み手とテスト）を付けて `implemented` に書き直す。ツールチップの 5 行は、持ち主も状態も `shell-tooltip` が書いたままにする。

`doc/compat-architecture.md` 8 節には、要件 14.2 が挙げた項目のほかに次を足す。

- `surface(ID2).rect` の ID2 が別名の鍵でもあるときの答えと、起動の並べ直しの前は一致を約束しないこと。引き戻しと寄せの場面では、する前の矩形を返すこと。
- 描けない面（幅か高さが 0）の `surface.num` と `surface(ID2).rect`。
- `animation.num` の最大 1 刻みの遅れ。
- 窓を作っている途中のスコープの答え。
- `currentghost.keroname` が `%keroname` の代わりの値を使わないこと。
- 合成シェルの借りたサーフェスを、2 つの一覧に入れること。
- 切り替えと終了の間の `status`、`u32` に収まらない数字だけの名前。

## 設計ディスカッションで決めたこと（2026-12-23・開発者の承認）

| # | 決め | 採らなかった案 |
|---|---|---|
| 1 | 作業領域の中への寄せは引き戻しと同じに扱い、`surface(ID2).rect` は寄せる前の矩形を返す | 寄せた後の矩形を返す（はみ出しが分からない） |
| 2 | `surface(ID2).rect` の ID2 は、その番号の面がシェルに在ることを条件にし、答えは `\s[ID2]` が実際に出す面で計算する | 別名を見ずに、番号の面そのもので計算する（要件 4.6 を守れない） |
| 3 | 起動の並べ直しが済む前と、足したスコープの初めての表示では、値は返すが一致を約束しない | 並べ直しが済むまで値なしにする |
| 4 | 描けない面も `surface.num` は番号を返し、`surfacelist.all` に入れる | 隠れたのと同じに `-1` とし、`all` から除く |
| 5 | 窓を作っている途中のスコープは、`surface.num` だけ答え、ほかは値なしにする | 窓が出来るまで `-1` にする（要件 3.6 を守れない） |
| 6 | シェルの一覧の写し直しは、UI のスレッドで同期に行う | 作業スレッドで行い、少し遅れて反映する |

## 2026-12-30 の引き直し

前の 5 つの決めは、親セッションからの確定の知らせによる。

| # | 替わったこと | 理由 |
|---|---|---|
| 1 | ツールチップの 5 項目は、着地済みの値を変えない。受け持つ行は 39 → 34 | `shell-tooltip` が値も書き込みも着地させた |
| 2 | `ghost-uuid` が先に着地していれば、`shelllist` の `uuid` など 4 つの名前も出す | 向こうの設計が、本 spec の受け持ちと書いている |
| 3 | 合成シェルの借りたサーフェスを `all` に入れ、定義が在れば `defined` にも入れる | 割り当てた番号も `\s` で出せる |
| 4 | `ShownSurfaces` の差し替えを、番号の引き継ぎ（`settle`）と名指しの候補の差し替えに合わせる。行を消す代わりに「外れた」の印を持つ | 今の seriko の動きに合わせる。前の「差し替えの直後に初めて名指したスコープ」の制限は無くなった |
| 5 | シェルの一覧の時間の目安を 50 ミリ秒とする | 測りの後に決めるための数が無かった |
| 6 | 名前での書きの受け手 `SetHandler` は登録しない | 要件 13 が、書き込みを断って読みだけを返すと決めている |
