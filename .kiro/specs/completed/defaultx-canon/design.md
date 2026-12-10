# Design Document — defaultx-canon

## Overview

**Purpose**: 既定位置のキー（`defaultx`・`defaultleft`・`defaulty`・`defaulttop`。接頭辞 `sakura.`・`kero.`・`char*.`）の読みを ukadoc（SSP 2.9.13 の版）に合わせる。値は画面の座標（主モニタの左上が原点・物理ピクセル）で、`-N` は主モニタの作業領域の右端（下端）からの距離、`--N` は負の座標そのもの。`defaultx`／`defaulty` は基準点（幅÷2・下端）を、`defaultleft`／`defaulttop` は窓の端を置く。SHIORI リソースの同じ語を最上位の層に加える。

**Users**: ゴーストの作者は ukadoc のとおりに書いた値で窓を出せる。利用者は覚えた位置と隣り合いを失わない。開発者は鎖の決まり ⑵ を「隙間はいつも 0・X の既定位置が効くスコープは位置で置く」に決め直した 1 つの規則で、既定の並び・起動の確定・印の保存・詰め直し・追随の寄せを読む。

**Impact**: 今の「`defaultx`＝鎖の前の窓から左へ空ける量」の読みと、その上に立つ `chain_gap`・`PairDecision::JoinLeftOffset`・`judge_chain_adjacency` の `offset`・`adjacency_decision` の `gap`・`ChainTerms::default_x` を消す。今の Free の x あり（`Keep(FreePosition)`・18.10 の T4）を、X の既定位置が効く全スコープへ一般化する。置き換える完了 spec の要件と裁定は、`areka-P0-window-placement` 要件 2.10・`areka-P0-scope-chain-gap` 要件 2.8・`audit-placement-core` の裁定 485・494 ⑵⑶・513・514（12.3。要件の討議で承認済み＝決め C）。

### Goals

- 4 つのキーの値の書式（`N`・`-N`・`-0`・`--N`・読めない値）と優先の順（SHIORI リソース＞シェル＞ゴースト・同じ層では `defaultx`＞`defaultleft`・`sakura.`／`kero.`＞`char0.`／`char1.`）を ukadoc のとおりに読む（1・2）。
- 基準点／窓の端・原点・辺に沿う設定での無効・指定の無いスコープの左隣と同じ高さ・作業領域へ収める先を ukadoc と決め B のとおりに解く（3・4・5）。
- 鎖の隙間を 0 に決め直し、4 つの道と追随の寄せを同じ規則で動かす。記憶の印の語と保存の形は変えない（6・7）。
- SHIORI リソースの値を起動の先読みで聞き、最初に見せる前の既定位置に効かせる。表示位置の初期化はその時点の値で解き直す（8）。
- 3 つの場面（初回の起動・表示位置の初期化・会話の途中で初めて出るスコープ）が同じ読みを通る（9）。
- 決定論のテストで読みの変化を 1 つずつ固め、全体テストを緑にする（13）。

### Non-Goals

- 宣言された `point.basepos` の読み（`surfaces-basepos`）。基準点は正典の既定（幅÷2・下端）だけ。
- 記憶の印の語の追加・保存の形の変更（`sylphya-sqlite-kvs`）。
- バルーンの位置・`windowposition.limit`・窓の吸着・拡大率の設定。
- SSP の「デスクトップ下端オフセット」に当たる設定の新設。
- プロパティ `currentghost.scope(ID).x` の値（`currentghost-property-tree`）。
- 辺のスコープの扱い・鎖の前の窓の選び方・520 の ⑷・18.10「残す限り」（6.7）。

## Boundary Commitments

### This Spec Owns

- 既定位置の値の型と読み（純粋）: `default_pos` モジュールの `DefaultPos`・`DefaultCoord`・`parse_default_coord`・層をまたぐ候補の選び（読めない値は `warn!` して次の候補）。
- 既定位置の解き: resolver の X／Y の式（基準点・窓の端・右端／下端からの距離・原点＝画面の座標）と、収める先の作業領域の選び（`DesktopAreas`）。
- 鎖の決まり ⑵⑶ の決め直しと、それを読む道の直し（`chain_rule.rs`・`chain_finalize.rs`・`persist_save.rs`・`chain_realign.rs`・`persist.rs`・`follow/work_area_clamp.rs`）。
- SHIORI リソースの既定位置の値を配置へ運ぶ道: kanade の起動の先読みでの照会・`KanadeNotice::DefaultPositions`・席の材料 `DefaultPlacementBasis.shiori_kv`・最初に見せる前の置き直し・表示位置の初期化の前の照会。
- `chain_rule.rs` の頭の説明・`doc/COMPAT_ARCHITECTURE.md` §8 の自分の行・ukadoc の網羅台帳の既定位置の行。

### Out of Boundary

- 鎖に入るかの判定（`joins_chain`・`ChainView`）・鎖の前の窓の選び（`ChainRule::prev`）・辺のスコープの縦の積み（P1'）・`edge_partner`（⑷）。そのまま呼ぶ。
- 記憶の保存の形と印の語（`AdjacencyMark` の `left`／`right`／`none`）。
- バルーンの式（P5）。窓の位置が変わった結果としてだけ動く。
- `crates/areka-session/src/ghost_session.rs`・`crates/areka-session/src/lib.rs`・`ghost_session_runtime.rs`・`ghost_session_scope_rect.rs`・`shell_balloon_switch.rs`・`crates/areka/src/main.rs`・`thread_roles.rs`・`crates/areka-sylphya/src/vocab/dotted.rs`・`Cargo.toml`・`Cargo.lock`（C39 の兄弟の持ち物・13.5）。
- emo2 のシェルの descript の 2 行の削除（「emo2開発」セッションの持ち物。この spec は頼むだけ＝10.4）。

### Allowed Dependencies

- `areka-placement` → `wintf`（`Monitor`）・`areka-sylphya`（記憶）。新しい crate の依存は足さない。
- `areka-runtime` → `areka-placement`・`areka-kanade`（`KanadeMsg::ResourceQuery`・`ResourceId`）。
- `areka-session` → `areka-placement`（通知を席の状態へ預ける関数を呼ぶ）。
- `areka-kanade` は配置を知らない（値は文字列の組で通知に載せるだけ）。
- `areka-placement` は `areka-kanade` に依存しない（照会は `areka-runtime`・`areka` が送る）。

### Revalidation Triggers

- `ScopeConfig.default_x`／`default_y` の型（`Option<DefaultPos>`）・`ChainTerms` の欄・`PairDecision`／`KeepReason` の変種と記録の語（`default-position`）が変わる＝`balloon-directional-offset-keys`・`balloon-canon-residue`・`window-snap`・`shell-balloon-scale-setting`・`clippy-199-lints` は着地の後に読み直す。
- 起動の先読みの GET の列（`username` の後に 16 件）が変わる＝起動の順の檻を持つ spec（kanade・spine の e2e）は読み直す。
- `resolve_placement_in` の入口（`DesktopAreas`）が増える＝resolver を呼ぶ後の spec は全モニタを渡す入口を使う。
- `KanadeNotice` に変種が増える＝通知を網羅して受ける所。

## Architecture

### Existing Architecture Analysis

- 値の読みは `config.rs::resolve_scope`（`cascade2`＋`parse_i32`）の 1 か所。文字列を 1 つ選んでから数にするので、`-0` と `0` を区別できず、読めない値は下の層へ落ちない。表記（基準点か窓の端か）は捨てられる。
- 位置の解きは `resolver.rs::resolve_placement_from`（P1〜P5）の 1 か所で、作業領域は主モニタの 1 枚だけ。初回の起動（`lib.rs`）・表示位置の初期化（`reset_pos.rs`）・会話の途中のスコープ（`scope_add.rs`）は同じ resolver を呼ぶ。
- 隙間は `chain_gap` の 1 関数で、鎖の 4 つの道と追随の寄せは `ChainTerms::gap`／`JoinLeftOffset` を通して読む。Free の x ありは `Keep(FreePosition)` で位置のまま鎖に残り、次のスコープの基準になる。
- 起動の順: 配置の準備（resolve）→ 窓を作る（中身は空）→ kanade の `Boot`（OnInitialize → 先読み `username` → OnBoot）→ OnBoot の台本の最初の `\s` で初めて絵が出る。先読みの答えは OnBoot を送る前に揃う（kanade の中で順が決まる）。
- 鎖の確定・詰め直し・表示位置の初期化・会話の途中のスコープは、毎回 `DefaultPlacementBasis`（席の材料）から設定を組み直す。材料に SHIORI の値を持たせれば全部の道が同じ値を見る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph kanade
        BootStep[boot step]
        Shell[actor shell]
    end
    subgraph session
        OnNotice[on notice]
    end
    subgraph runtime
        ShioriPhase[shiori defaults phase]
        ResetQuery[default pos query]
        MoveHold[move hold]
    end
    subgraph placement
        DefaultPos[default pos]
        Config[config]
        Resolver[resolver]
        ShioriDefaults[shiori defaults]
        Basis[default placement basis]
        ChainRule[chain rule]
        ChainPaths[finalize persist realign clamp]
    end
    BootStep --> Shell
    Shell --> OnNotice
    OnNotice --> ShioriDefaults
    ShioriPhase --> ShioriDefaults
    ResetQuery --> Shell
    ResetQuery --> ShioriDefaults
    MoveHold --> ResetQuery
    ShioriDefaults --> Basis
    ShioriDefaults --> Resolver
    Basis --> Config
    Config --> DefaultPos
    Resolver --> DefaultPos
    ChainRule --> Basis
    ChainPaths --> ChainRule
```

**Architecture Integration**:
- Selected pattern: 今の部品を広げる形（research の案 A）に、読みと解きの純粋な部分だけを新しいモジュール `default_pos` へ切り出す（案 B）。SHIORI の段は今ある 2 つの道（起動の先読み・任意の時点の照会）と今ある通知の線（`KanadeNotice`）に乗せる。
- Domain/feature boundaries: kanade は語と値の組を運ぶだけで配置を知らない。配置の crate は文字列の写像を層として読むだけで kanade を知らない。照会を送るのは `areka-runtime` と `areka` のメニュー。
- Existing patterns preserved: `Keep(FreePosition)` の位置で置いて鎖に残す扱い（名前だけ `DefaultPosition` へ）・クランプ後の位置で連ねる P4・`release_ready` の預かり（並べ直しの後の指令は追い越さない）・メニューの `PendingResetRaise` と同じ「送って毎 tick 覗く」形・`KanadeNotice::BootTalkEnded` と同じ値つきの通知。
- New components rationale: `default_pos`（読みと解きを 1 か所の純粋な関数にして決定論のテストを集める）・`shiori_defaults`（SHIORI の値の預かりと最初に見せる前の置き直し）・`default_pos_query`（初期化の前の照会と預かり）。
- Steering compliance: log-first（読めない値は `warn!`）・1 ファイル 1,000 行・兄弟のテストファイル・GPU やスレッドの新設なし・UI スレッドで待たない（照会は送って覗く）。

### Dependency Direction

`default_pos`（型・純粋）→ `config`（層の選び）→ `resolver`（位置の解き）→ `shiori_defaults`／`reset_pos`／`scope_add`／`chain_rule`（World の道）→ `areka-runtime`（相・照会）→ `areka-session`（通知の受け口）。kanade は配置の型を import しない。逆向きの import は誤りとして扱う。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Placement | `areka-placement`（Rust 2024） | 値の読み・位置の解き・鎖の規則 | 新しい依存なし |
| Runtime | `areka-runtime`・`bevy_ecs` 0.20 | 最初に見せる前の置き直しの相・初期化の前の照会 | 相の時間の記録（`phase_cost`）の区切りは増やさない |
| Script host | `areka-kanade` | 起動の先読みの GET・通知 | 許可表 16 → 24 名・`ResourceId::Numbered` の新しい作り手 |
| Monitors | `wintf::ecs::Monitor` | 全モニタの作業領域と主の印 | `follow::work_area_for_window` を使い回す |

## File Structure Plan

### New Files

```
crates/areka-placement/src/
├── default_pos.rs              # 既定位置の値の型・書式の読み・層の候補の選び・軸の解き・収める先の選び（純粋）
├── default_pos_tests.rs        # 上の決定論のテスト（書式・優先・基準点／窓の端・-0・--・原点・収める先）
├── shiori_defaults.rs          # SHIORI の値の預かり（席の状態）・材料への合流・最初に見せる前の置き直し・照会の語の一覧
└── shiori_defaults_tests.rs    # 預かり・合流・見せた窓を動かさない・記憶の窓を動かさない
crates/areka-runtime/src/frame/
├── default_pos_query.rs        # 初期化の前の SHIORI の照会（送る・覗く・材料へ入れる）と、預かりの判定の口
└── (frame_default_pos_query_tests.rs は crates/areka-runtime/src/ 直下の兄弟の試験の並びに置く)
```

### Modified Files

- `crates/areka-placement/src/config.rs` — `ScopeConfig.default_x`／`default_y` を `Option<DefaultPos>` へ。`resolve_scope` が `default_pos::cascade` で 3 層（SHIORI・シェル・ゴースト）から選ぶ。`build_placement_config_layered(ghost_kv, shell_kv, shiori_kv)` を足し、`build_placement_config` は空の SHIORI 層で呼ぶ。`parse_i32` は既定位置に使わなくなる（バルーンのずらしは今のまま）。中の両表記のテストを新しい型へ直す。
- `crates/areka-placement/src/resolver.rs` — `DesktopAreas` を受ける `resolve_placement_in` を本体にし、`resolve_placement`／`resolve_placement_from` は 1 枚の作業領域の薄い入口として残す。P2 から隙間を外し、X／Y の既定位置を `default_pos` で解く。P4 の収める先を `DesktopAreas::area_for` で選ぶ。`ChainSeed` に `prev_bottom` を足し、`ChainSeed::before` の要素に窓の大きさを足す。`chain_gap` を消す。
- `crates/areka-placement/src/chain_finalize.rs` — `PairDecision::JoinLeftOffset`・`join_left`・`judge_chain_adjacency`・`adjacency_decision` の `gap` を消す。`KeepReason::FreePosition`（`free-position`）を `DefaultPosition`（`default-position`）へ改名。`boot_default_decision(anchor, positioned: bool)`。
- `crates/areka-placement/src/chain_rule.rs` — 頭の説明の ⑵⑶ と道の表を書き直す（12.1）。`ChainTerms.default_x` を `positioned: bool` へ。`ChainTerms::gap`・`ChainRule::gap` を消す。`ChainRule::of` は `DefaultPlacementBasis::placement_config` から組む。`boot_chain_decision` の覚えた `left` は `JoinLeft`。
- `crates/areka-placement/src/persist_save.rs` — 印の判定を `judge_adjacency(prev, cur)` へ（隙間 0 だけ）。
- `crates/areka-placement/src/chain_realign.rs` — `rule.gap` を外し、`adjacency_decision(adjacency)`。説明の `left-offset` の行を消す。
- `crates/areka-placement/src/persist.rs` — `ChainRule::from_terms` の `default_x: None` を `positioned: false` へ。
- `crates/areka-placement/src/follow/work_area_clamp.rs` — `JoinLeftOffset` の腕と説明を消す。
- `crates/areka-placement/src/reset_pos.rs` — `DefaultPlacementBasis` に `shiori_kv` を足し、`placement_config()` を持たせる。`reset_window_positions` は `DesktopAreas` で解く。
- `crates/areka-placement/src/scope_add.rs` — 材料から `placement_config()`・`DesktopAreas` で解く。`ChainSeed::before` に窓の大きさを渡す。
- `crates/areka-placement/src/lib.rs` — 準備の resolve へ全モニタ（`DesktopAreas::from_monitors`）を渡す。`DefaultPlacementBasis` の構築に `shiori_kv: BTreeMap::new()`。`pub mod default_pos; pub mod shiori_defaults;`。
- `crates/areka-runtime/src/frame.rs` — 取り出しの相の直前（今の区切りの中）で `shiori_defaults::apply_pending` と `default_pos_query::poll` を呼ぶ 2 行。`default_pos_query::request_reset` をメニューから呼べるよう `areka_runtime` から公開する。
- `crates/areka-runtime/src/frame/move_hold.rs` — `release_ready` に `&mut ResetGate` を足し、並べ直しの預かりの理由に「SHIORI の照会の答え待ち」を足す（判定は `ResetGate::ready` を呼ぶだけ）。
- `crates/areka-runtime/src/frame/switch.rs` — シェルを切り替えた材料へ前の材料の `shiori_kv` を引き継ぐ。
- `crates/areka-kanade/src/schedule/boot.rs` — 先読みの答えの後の行動に `Action::BootDefaultPositions` を足す（OnBoot／根の要求より前・`Reloaded` も同じ）。
- `crates/areka-kanade/src/schedule/types.rs` — `Action::BootDefaultPositions`。
- `crates/areka-kanade/src/actor.rs`・`actor_resources.rs` — 行動の実行（16 件を 1 件ずつ往復して通知を送る）。1 件の往復は `actor_resources` の 1 件ぶんの本体を関数に切り出して共有する。
- `crates/areka-kanade/src/schedule/resources.rs` — 許可表に `sakura.`／`kero.` × 4 語の 8 名（16 → 24・檻のテストの名も直す）。`// ukadoc:` の行。
- `crates/areka-kanade/src/schedule/resource_id.rs` — `ResourceId::char_default_position(scope, word)`。記録の由来の語を作り手ごとに持つ。
- `crates/areka-kanade/src/change.rs` — `KanadeNotice::DefaultPositions { values: Vec<(String, String)> }`。
- `crates/areka-session/src/ghost_switch_notice.rs`・`ghost_session_handle.rs` — 通知の腕（`shiori_defaults::stash` を呼ぶ・記録の語 `DefaultPositions`）。
- `crates/areka/src/menu/reset_pos_frame.rs`・`menu/shortcut.rs` — 並べ直しを決めた後は `default_pos_query::request_reset` を呼ぶ（直に `reset_window_positions` を呼ばない）。
- 起動の順の檻（kanade の `boot_test_support.rs`・`translate_test_support.rs`・`log_capture.rs`・`actor_tests.rs`・`tests/kanade/{prefetch,full_run,translate}_test.rs`・`areka-ghost/tests/ghost/spine_e2e_test.rs`・`emo2_greeting_e2e_test.rs`・`crates/areka/src/runtime_tests/spine_boot_smoke_tests.rs`・`spine_conformance_script.rs`）— 期待の列に既定位置の 16 件を足す（共有の定数 `BOOT_DEFAULT_POSITION_IDS` から組む）。
- 偽 SHIORI の 2 つ（`crates/areka-runtime/src/spine.rs` の `ScriptedShioriBackend`・`crates/areka-ghost/tests/ghost/spine_e2e_test.rs` の偽 SHIORI）— 台本に無い GET で panic するので、`build()` で既定位置の 16 件を `username` と同じく `NoContent` で補う。これを組む 33 か所（`areka-session` の試験・`idle-talk-growth` の持ち物の `crates/areka/src/runtime_tests/spine.rs` を含む）には手を伸ばさない。
- 配置の試験（`chain_rule_tests.rs`・`chain_finalize_adjacency_tests.rs`・`chain_finalize_resolve_tests.rs`・`persist_finalize_save_tests.rs`・`persist_adjacency_tests.rs`・`resolver_resolve_tests.rs`・`resolver_resolve_free_tests.rs`・`resolver_chain_seed_tests.rs`・`follow_work_area_clamp_chain_tests.rs`・`crates/areka-runtime/src/frame_chain_rule_tests.rs`・`frame_chain_finalize_align_tests.rs`・`frame_test_support.rs`・`script_balloon_test_support.rs` ほか `default_x` を書く試験）— 新しい型と新しい読みへ（Testing Strategy）。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の 174・434・435 行（12.2）。
- `doc/ukadoc-coverage/ledger/assets.toml`（24 件）・`ledger/shiori.toml`（12 件）・`briefing-assets.md`・`briefing-shiori.md`・`linkage.md`・`report/`（再生成）— 12.4。

- `crates/areka-runtime/src/frame/drain_resnap.rs`（890 行）— 鎖の決めの変化は `chain_rule.rs` の中で閉じるので、ここは `release_and_apply` の 3 行だけ（`release_ready` の前に `default_pos_query::gate` を引き、`release_ready` へ渡し、後で `default_pos_query::after_release` を呼ぶ）。中身は兄弟の `default_pos_query.rs` に置き、900 行を越えない。
- `crates/areka-runtime/src/frame/drain_resnap_first_show.rs` — `shown_size` を `pub(super)` にする（置き直しの相が同じ「絵が出たか」の判定を使う）。

## System Flows

### 起動: 先読みから最初の表示まで

```mermaid
sequenceDiagram
    participant Prep as placement prepare
    participant Kanade as kanade
    participant Shiori as SHIORI
    participant Session as on notice
    participant Phase as shiori defaults phase
    participant Drain as drain phase
    Prep->>Prep: resolve with descript only
    Kanade->>Shiori: GET username
    Kanade->>Shiori: GET 16 default position ids
    Kanade->>Session: notice DefaultPositions
    Session->>Phase: stash values on seat
    Kanade->>Shiori: GET OnBoot
    Phase->>Phase: merge into basis and replace unshown default windows
    Drain->>Drain: first ShowSurface
```

- 先読みの答えは kanade の中で OnBoot を送る前に通知される（行動は順に実行される）。最初の `\s` は OnBoot の答えの後にしか来ない。
- 置き直しは「絵がまだ出ていない」かつ「既定の位置のまま（`default_char_pos` が `Some`）」の窓だけを動かす。通知を受ける系（`ghost_quit_system`）は毎フレーム `frame_system` の前に走るので、同じフレームの取り出しより先に預かりが入る。理屈の上では、通知を取り出した直後から同じフレームの取り出しまでの間に OnBoot の往復と台本の最初の `\s` が全部済むと、窓は descript の位置で先に出る。そのときも窓は動かさず、値は次に既定位置を使う場面から効く（8.3 と同じ帰結＝跳ばない）。
- 窓が作られる前に通知が来たときは、席の状態に預かり、窓と材料が揃ったフレームで合流する。
- 読み直しの起動（`Reloaded`）も同じ段を通る。窓はもう出ているので、材料へ入れるだけで動かさない。

### 表示位置の初期化

```mermaid
sequenceDiagram
    participant Cue as script or menu
    participant Hold as move hold
    participant Query as default pos query
    participant Kanade as kanade
    participant Reset as reset window positions
    Cue->>Hold: ResetWindowPos
    Hold->>Query: answered for this reset
    Query->>Kanade: ResourceQuery ids of window scopes
    Hold->>Hold: hold reset and later cues
    Kanade-->>Query: answers
    Query->>Query: replace basis shiori kv
    Hold->>Reset: release reset
```

- 台本の `\![execute,resetwindowpos]` は、預かりの列（`release_ready`）で答えを待つ。並べ直しは全部の窓に関わるので、その後の指令は追い越さない（今の預かりの決まりのまま）。
- メニューとショートカットは、`OnResetWindowPos` の答えが「並べ直す」と決めた後に `request_reset` を呼ぶ。照会を送り、答えの後で並べ直す。
- 送れない（kanade の送り口が無い）・受け手が切れたときは `warn!` を 1 行残し、材料に今ある値で並べ直す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 符号なし＝画面の座標 | DefaultPos | `parse_default_coord` → `Screen` | — |
| 1.2 | X の `-N`・`-0` は右端から | DefaultPos | `FromFarEdge`・`resolve_axis` | — |
| 1.3 | Y の `-N`・`-0` は下端から | DefaultPos | 同上（Y） | — |
| 1.4 | `--N` は負の座標 | DefaultPos | `Screen(-N)` | — |
| 1.5 | 読めない値は `warn!` して次の候補 | DefaultPos, Config | `cascade` | — |
| 1.6 | DPI で換算しない | DefaultPos, Resolver | `resolve_axis` は DPI を受けない | — |
| 2.1 | SHIORI＞シェル＞ゴースト | Config, ShioriDefaults, Basis | `build_placement_config_layered`・`placement_config` | 起動 |
| 2.2 | 同じ層で `defaultx`＞`defaultleft` | DefaultPos | `cascade` の候補の順 | — |
| 2.3 | 層が表記より先 | DefaultPos | `cascade` の候補の順 | — |
| 2.4 | `sakura.`／`kero.`＞`char0.`／`char1.` | DefaultPos | `scope_prefixes` の順 | — |
| 2.5 | 2 以上は `char{n}.` だけ | DefaultPos | `scope_prefixes` | — |
| 3.1 | `defaultx` は基準点（幅÷2） | DefaultPos, Resolver | `Mark::BasePoint` | — |
| 3.2 | `defaultleft` は左端 | DefaultPos, Resolver | `Mark::Edge` | — |
| 3.3 | `defaultx` の負は右端−距離に基準点 | DefaultPos | `resolve_axis` | — |
| 3.4 | `defaultleft` の負は右端−距離に窓の右端 | DefaultPos | `resolve_axis` | — |
| 3.5 | 左右の辺では X のキーを使わない | Resolver | `x_effective(anchor)` | — |
| 3.6 | スコープ 0 に X が無ければ右端 | Resolver | P2 の頭 | — |
| 3.7 | 1 以上に X が無ければ左隣・隙間 0 | Resolver, ChainRule | P2・`chain_gap` 削除 | — |
| 3.8 | 原点は主モニタの左上（Free も） | Resolver | P3 の書き直し | — |
| 4.1 | 下端・上端では Y のキーを使わない | Resolver | `y_effective(anchor)` | — |
| 4.2 | `defaulty` は基準点（下端） | DefaultPos | `Mark::BasePoint` | — |
| 4.3 | `defaulttop` は上端・負は下の余白 | DefaultPos | `Mark::Edge` | — |
| 4.4 | スコープ 0 に Y が無ければ下端 | Resolver | P1 | — |
| 4.5 | 1 以上に Y が無ければ前と同じ高さ | Resolver | `ChainSeed.prev_bottom` | — |
| 4.6 | 左右の辺で `defaulty` を使う | Resolver | `y_effective(Left/Right)` | — |
| 5.1 | 作業領域へ収める | Resolver | P4 | — |
| 5.2 | 主以外のモニタへ収める | DefaultPos, Resolver | `DesktopAreas::area_for` | — |
| 5.3 | どこにも無ければいちばん近いモニタ | DefaultPos | `work_area_for_window` の最近傍 | — |
| 5.4 | 収めた位置を次の基準に | Resolver | `ChainSeed::advance` | — |
| 6.1 | 隙間はいつも 0 | ChainRule, ChainFinalize | `chain_gap`・`JoinLeftOffset` 削除 | — |
| 6.2 | X の既定位置が効けば位置で置く | ChainFinalize, Resolver | `boot_default_decision(_, positioned)` → `Keep(DefaultPosition)` | — |
| 6.3 | 起動の確定は既定の並びと同じ位置 | ChainRule, ShioriDefaults | `boot_chain_decision`・`placement_config` | 起動 |
| 6.4 | 隣り合いは隙間 0（±2）だけ | ChainFinalize, PersistSave, ChainRealign | `judge_adjacency` | — |
| 6.5 | 追随の寄せは隙間 0 | WorkAreaClamp | `JoinLeftOffset` の腕の削除 | — |
| 6.6 | 裁定 485・494⑵⑶・513・514 の置き換え | ChainRule（説明）, Testing | テストの引き直し | — |
| 6.7 | キーに関わらない所は変えない | ChainRule | `joins`・`prev`・`edge_partner` 据え置き | — |
| 6.8 | 既定のままの鎖の頭を出ている幅で右端へ解き直す | ChainRule | `boot_chain`（`resolve_default_positions`・`untouched_head`） | 起動 |
| 7.1 | 記憶があれば記憶 | Persist, ShioriDefaults | `default_char_pos == None` の窓は動かさない | 起動 |
| 7.2 | 印の語と保存の形は不変 | PersistSave | `AdjacencyMark` 据え置き | — |
| 7.3 | 隙間 0 の組だけ `left`／`right` | PersistSave | `judge_adjacency` | — |
| 7.4 | 今までの `left` は隙間 0 で付け直す | ChainRule | `boot_chain_decision` → `JoinLeft` | — |
| 7.5 | 読めない記憶は `warn!` して記憶の位置 | Persist | 今の戻しの `warn!`（据え置き・檻で確かめる） | — |
| 8.1 | SHIORI の語を最上位の層に | ShioriDefaults, Kanade, Config | `KanadeNotice::DefaultPositions`・`shiori_kv` | 起動・初期化 |
| 8.2 | 最初に見せる前に効かせ、跳ばせない | ShioriDefaults, runtime phase | `apply_before_first_show` | 起動 |
| 8.3 | 間に合わなければ次の場面から | ShioriDefaults | 見せた窓は動かさず材料へ入れるだけ | 起動 |
| 8.4 | 答えなし・空・読めないは descript へ | Kanade, ShioriDefaults, DefaultPos | 空と答えなしは写像に入れない・読めない値は `cascade` の `warn!` | — |
| 8.5 | 初期化はその時点の値で | DefaultPosQuery, MoveHold | `ResourceQuery`・`request_reset` | 初期化 |
| 9.1 | 3 つの場面で同じ読み | Basis, Resolver | `placement_config`・`resolve_placement_in` | — |
| 9.2 | シェルの切り替えは解き直さず値を持つ | Switch | `shiori_kv` の引き継ぎ・材料の入れ替え（今のまま） | — |
| 10.1 | 同梱ゴーストの位置の表 | 文書 | 下の「同梱ゴーストの見え方」 | — |
| 10.2 | 変わるなら承認まで入れない | 文書 | 決め A で承認済み・実装は emo2 の 2 行の削除と組で着地 | — |
| 10.3 | emo2 の実走と記録 | 手順 | 排他テストの机を短く取る | — |
| 10.4 | 「emo2開発」へ依頼 | 手順 | 依頼の文と確かめの順 | — |
| 11.1 | 根拠の表を残す | 文書 | requirements.md の K1〜K7・H1〜H3（維持） | — |
| 11.2 | SSP の測りは断ってから・参考 | 手順 | 測るなら S2 と emo2 | — |
| 12.1 | `chain_rule.rs` の説明 | ChainRule | 頭の説明の書き直し | — |
| 12.2 | `COMPAT_ARCHITECTURE.md` 174・434・435 | 文書 | 行の書き直し | — |
| 12.3 | 置き換えた要件と裁定を名指す | 文書 | Overview と research.md | — |
| 12.4 | ukadoc の網羅台帳 | 台帳 | 36 件の状態・`// ukadoc:` の行・再生成 | — |
| 13.1 | 振る舞いごとの決定論のテスト | Testing | 下の Testing Strategy | — |
| 13.2 | T4・T9〜T13・T15・T41 の引き直し | Testing | 引き直しの表 | — |
| 13.3 | 全体テスト緑 | 手順 | `tools/test-all.ps1` | — |
| 13.4 | 1,000 行 | File Structure Plan | 新しい兄弟のファイル・`drain_resnap.rs` 不可触 | — |
| 13.5 | 兄弟のファイルに触らない | Boundary | Out of Boundary の列 | — |
| 13.6 | 実機の根は `target` の下 | 手順 | emo2 の実走 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| DefaultPos | placement（純粋） | 値の型・書式・候補の選び・軸の解き・収める先 | 1, 2, 3.1–3.4, 4.2–4.3, 5.2–5.3 | `follow::work_area_for_window`（P0） | Service |
| Config | placement | 3 層の設定を組む | 2.1, 8.1 | DefaultPos（P0） | Service |
| Resolver | placement（純粋） | 既定位置の解き（P1〜P4） | 3, 4, 5, 9.1 | DefaultPos（P0） | Service |
| ChainRule / ChainFinalize | placement | 鎖の決まり ⑵⑶ と決め | 6, 7.3–7.4 | Basis（P0） | Service |
| ChainPaths | placement | 保存・詰め直し・追随の寄せ・記憶の戻しの直し | 6.4–6.5, 7 | ChainRule（P0） | — |
| Basis | placement | 席の材料に SHIORI の層を持つ | 2.1, 8.1, 9 | Config（P0） | State |
| ShioriDefaults | placement | 値の預かり・合流・最初に見せる前の置き直し | 8.1–8.4, 7.1 | Resolver, Basis（P0） | Service, State |
| ShioriDefaultsPhase | runtime | 毎フレーム預かりを合流する | 8.2–8.3 | ShioriDefaults（P0） | — |
| DefaultPosQuery | runtime | 初期化の前の照会と預かりの口 | 8.5 | kanade `ResourceQuery`（P0）, move hold（P0） | Service, State |
| KanadeBootDefaults | kanade | 先読みで 16 件を聞いて通知する | 8.1–8.2, 8.4 | SHIORI（P0） | Event |
| NoticeArm | session | 通知を席の預かりへ | 8.1 | ShioriDefaults（P0） | Event |

### placement（純粋）

#### DefaultPos

| Field | Detail |
|-------|--------|
| Intent | 既定位置の値を ukadoc の書式で読み、層をまたいで 1 つ選び、窓の左上（X か Y の 1 軸）と収める先の作業領域を出す |
| Requirements | 1.1–1.6, 2.2–2.5, 3.1–3.4, 4.2–4.3, 5.2, 5.3 |

**Responsibilities & Constraints**
- 書式の読みは 1 か所（`parse_default_coord`）。`--N` → `Screen(-N)`、`-N`（`-0` を含む）→ `FromFarEdge(N)`、`N`（先頭の `+` は今の `str::parse` と同じく受ける）→ `Screen(N)`。数字以外・`---N`・空・`i32` に収まらない値は読めない。
- 候補の順は「層（SHIORI → シェル → ゴースト）が外・接頭辞（正典 → 別名）が中・表記（基準点 → 窓の端）が内」。読めない候補ごとに `warn!` を 1 行（`scope`・`key`・`value`・`layer`）出し、次の候補へ進む（1.5・決め H）。
- 軸の解きは DPI を受けない（1.6）。整数は飽和演算。幅÷2 は 0 方向の切り捨て。
- 収める先は `follow::work_area_for_window` の決まり（窓の中心を含む作業領域、無ければいちばん近い作業領域）を、解いた直後の窓（収める前）に当てる。当てるのは X か Y の既定位置で置いた窓と、その後ろに続く鎖の窓だけ。鎖の頭から既定位置のキーが 1 つも無い並びは、今のとおり主の作業領域へ収める（キーの無いゴーストの見え方を変えない・設計の討議の議題 1）。軸が `FromFarEdge` のときは、その軸の中心を主の作業領域の内側（`[left, right − 1]`／`[top, bottom − 1]`）へ寄せてから引く（`-0` の基準点がちょうど主の右端の境に乗り、右隣のモニタへ取られるのを防ぐ）。

**Contracts**: Service [x]

##### Service Interface
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultCoord {
    Screen(i32),
    FromFarEdge(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    BasePoint,
    Edge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultPos {
    pub mark: Mark,
    pub coord: DefaultCoord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

pub fn parse_default_coord(raw: &str) -> Option<DefaultCoord>;

pub struct Layers<'a> {
    pub shiori: &'a BTreeMap<String, String>,
    pub shell: &'a BTreeMap<String, String>,
    pub ghost: &'a BTreeMap<String, String>,
}

pub fn cascade(layers: &Layers<'_>, scope: usize, axis: Axis) -> Option<DefaultPos>;

pub fn resolve_axis(axis: Axis, pos: DefaultPos, size: i32, far_edge: i32) -> i32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopAreas {
    pub primary: RectPx,
    pub monitors: MonitorSnapshot,
}

impl DesktopAreas {
    pub fn single(work_area: RectPx) -> Self;
    pub fn from_monitors(monitors: &[Monitor]) -> Option<Self>;
    pub fn area_for(&self, window: RectPx, far_edge_axes: (bool, bool)) -> RectPx;
}
```
- `resolve_axis` の式（`far` は主の作業領域の右端か下端、`s` は窓の幅か高さ）:

| mark | `Screen(v)` | `FromFarEdge(d)` |
|---|---|---|
| X・`BasePoint`（`defaultx`） | `v − s/2` | `far − d − s/2` |
| X・`Edge`（`defaultleft`） | `v` | `far − d − s` |
| Y・`BasePoint`（`defaulty`） | `v − s` | `far − d − s` |
| Y・`Edge`（`defaulttop`） | `v` | `far − d − s` |

- Preconditions: `size ≥ 0`。`DesktopAreas::from_monitors` は主の印のあるモニタ（無ければ `lib::primary_monitor` と同じく先頭）から `primary` を取り、モニタが 0 枚なら `None`。
- Postconditions: `area_for` は空でない `monitors` から必ず 1 枚を返す（空なら `primary`）。
- Invariants: `cascade` は SHIORI 層の空の値を「書いていない」と読み、`warn!` を出さない（空の答えは 8.4 の落ち先）。descript の空の値は読めない値として `warn!` する（1.5）。

**Implementation Notes**
- Integration: `config.rs` の `scope_prefixes` と `scoped_value` の順をそのまま使う（`pub(super)` を `default_pos` から呼べるようにする）。`MonitorSnapshot` は `follow::work_area` の型を使い回す。
- Validation: `default_pos_tests.rs` に書式の表・候補の順の表・式の表・収める先の表（主の左・右・上・どこにも無い・`-0` の境）。
- `area_for` の決まりは「窓の中心」で、要件 5.2 の字面（基準点・窓の端）と違うのは窓が 2 枚のモニタにまたがるときだけ（設計の討議の議題 1 で承認）。

#### Config

| Field | Detail |
|-------|--------|
| Intent | 3 層から `ScopeConfig` を組む |
| Requirements | 2.1, 8.1 |

- `ScopeConfig.default_x: Option<DefaultPos>`・`default_y: Option<DefaultPos>`。`resolve_scope(scope, &Layers)` が `default_pos::cascade` を呼ぶ。揃え方・バルーンの欄は今のまま（SHIORI 層を見ない）。
- `pub fn build_placement_config_layered(ghost_kv, shell_kv, shiori_kv) -> PlacementConfig`。スコープの集合（`declared_scopes`）は descript の 2 層だけから決める（SHIORI の写像の `char{n}.` の語でスコープを増やさない）。
- `build_placement_config(ghost_kv, shell_kv)` は空の SHIORI 層で上を呼ぶ（本番の準備・シェルの切り替え・例・試験の呼び手は変えない）。

#### Resolver

| Field | Detail |
|-------|--------|
| Intent | 既定位置の解き（P1〜P4）。純粋・パニックしない・入力順・出力長＝入力長 |
| Requirements | 3, 4, 5, 6.2, 9.1 |

**Contracts**: Service [x]

##### Service Interface
```rust
pub fn resolve_placement_in(
    cfg: &PlacementConfig,
    areas: &DesktopAreas,
    scopes: &[ScopeInput],
    measure_dpi: DPI,
    seed: ChainSeed,
) -> Vec<ScopePlacement>;

pub fn resolve_placement(cfg: &PlacementConfig, work_area: RectPx, scopes: &[ScopeInput], measure_dpi: DPI) -> Vec<ScopePlacement>;
pub fn resolve_placement_from(cfg: &PlacementConfig, work_area: RectPx, scopes: &[ScopeInput], measure_dpi: DPI, seed: ChainSeed) -> Vec<ScopePlacement>;

pub struct ChainSeed {
    pub prev_x: Option<i32>,
    pub prev_bottom: Option<i32>,
    pub prev_left_y: Option<i32>,
    pub prev_right_y: Option<i32>,
    pub prev_area: Option<RectPx>,
    pub prev_positioned: bool,
}

impl ChainSeed {
    pub fn before(scope: usize, windows: impl IntoIterator<Item = (usize, Anchor, PointPx, SizePx)>, areas: &DesktopAreas) -> Self;
}

impl ScopeConfig {
    pub fn x_effective(anchor: Anchor) -> bool;
    pub fn y_effective(anchor: Anchor) -> bool;
    pub fn positioned(&self, anchor: Anchor) -> bool;
}
```
- `resolve_placement`／`resolve_placement_from` は `DesktopAreas::single(work_area)` で `resolve_placement_in` を呼ぶ薄い入口（試験の 57 か所の呼び手は変えない）。
- 1 スコープの解き（`P` は主の作業領域）:
  1. X の候補: `x_effective`（下端・上端・Free・知らない Seam）かつ `default_x` があれば `resolve_axis(Axis::X, default_x, w, P.right)`。無ければ、左右の辺は今の P1'（辺の X）、ほかは鎖（`prev_x − w`、鎖の頭は `P.right − w`）。隙間は無い（3.6・3.7・6.1）。
  2. Y の候補: `y_effective`（Free・左右の辺）かつ `default_y` があれば `resolve_axis(Axis::Y, default_y, h, P.bottom)`（4.2・4.3・4.6）。無ければ、下端は `P.bottom − h`、上端は `P.top`、左右の辺は今の辺ごとの縦の積み（6.7）、Free はスコープ 0 なら `P.bottom − h`（4.4）・1 以上は `prev_bottom − h`（前に置いたキャラクターの下端にそろえる・4.5）。
  3. 収める先: このスコープか鎖の前の窓が既定位置で置かれていれば `areas.area_for(候補の矩形, (X が FromFarEdge, Y が FromFarEdge))`、そうでなければ主の作業領域（鎖の前の窓が主以外へ収まっていれば、その作業領域）。`ChainSeed` は前の窓の収める先を持つ。収める先が主でなく、Y が辺（下端・上端）で決まるなら、Y をその作業領域の下端／上端で取り直す。
  4. P4: 収める先の中へクランプ（5.1）。`seed.advance` はクランプ後の位置と窓の高さで進める（5.4）。左右の辺は横の連なりを進めない（今のまま）。`prev_bottom` はどの揃え方の窓でも進める。
- `ScopeConfig::positioned(anchor)` ＝ `x_effective(anchor) && default_x.is_some()`。鎖の決まり（6.2）と resolver が同じ判定を使う。
- 主モニタだけの画面では、収める先はいつも主の作業領域で、キーの無いゴーストの位置は今と同じ（Free の原点の読み直しで変わるのはキーを書いたスコープだけ）。

**Implementation Notes**
- Integration: 本番の呼び手は `lib.rs`（準備）・`reset_pos.rs`・`scope_add.rs`・`shiori_defaults.rs` の 4 か所が `resolve_placement_in`。`reseed.rs` はキャラ窓の位置を捨てるので今の入口のまま。
- キーの無い並びは主の作業領域へ収めるので、主の幅を越える長い鎖は今のとおり主の左端に重なる（設計の討議の議題 1）。

### placement（鎖の決まり）

#### ChainRule / ChainFinalize

| Field | Detail |
|-------|--------|
| Intent | 鎖の決まり ⑵⑶ を「隙間はいつも 0・X の既定位置が効くスコープは位置で置く」に決め直す |
| Requirements | 6.1–6.7, 7.3, 7.4, 12.1 |

**Contracts**: Service [x]

##### Service Interface
```rust
pub(crate) struct ChainTerms {
    pub descript: Anchor,
    pub positioned: bool,
    pub live: Anchor,
}

pub enum PairDecision {
    JoinLeft,
    JoinRight,
    Keep(KeepReason),
}

pub enum KeepReason {
    DefaultPosition,
}

pub fn boot_default_decision(anchor: Anchor, positioned: bool) -> PairDecision;
pub fn adjacency_decision(adjacency: Adjacency) -> PairDecision;
```
- `PairDecision` と `KeepReason` は上に書いた変種の増減だけを示す（`KeepReason` のほかの変種は今のまま）。
- `boot_default_decision`: 左右の辺 → `Keep(DesktopEdge)`、`positioned` → `Keep(DefaultPosition)`（記録の語 `default-position`）、ほか → `JoinLeft`。
- `boot_chain_decision`: 既定のまま（`state.default_x.is_some()`）→ `boot_default_decision(terms.descript, terms.positioned)`。覚えた `left` → `JoinLeft`（隙間 0 で付け直す・7.4）。
- `adjacency_decision`: `Left` → `JoinLeft`・`Right` → `JoinRight`・`Apart`／`Overlapped` → `Keep`。
- 消すもの: `chain_gap`・`join_left`・`PairDecision::JoinLeftOffset`（記録の語 `left-offset`）・`judge_chain_adjacency`（呼び手は `judge_adjacency`）・`ChainTerms::gap`・`ChainRule::gap`。
- `ChainRule::of` は材料の `placement_config()` から `positioned` を組む（SHIORI の層を含む＝起動の確定が既定の並びと同じ位置を出す・6.3）。
- 起動の確定で、既定位置で置いた窓（`Keep(DefaultPosition)`）の実表示の大きさが採寸と違うときは、実表示の大きさで `default_pos::resolve_axis` から解き直して収め直す（基準点・右端／下端からの距離を保つ・設計の討議の議題 5）。今の Free の x あり（左上を保つ）もこの形に揃える。
- 起動の確定で、記憶に位置の無い既定のままの鎖の頭（決めが `JoinLeft`・`default_x == current_x`・台本の印が無い・X の既定位置が無い・descript の鎖でも前の窓が無い）は、既定の並びの鎖の頭と同じ式で出ている幅から解き直す: `x = clamp(R − w, L, R − w)`（`R`・`L` は主の作業領域＝既定の並びが鎖の頭を収める先・Y は今のまま）。解いた x を次のスコープの基準にする。動かされた頭（`current_x != default_x`）・記憶から戻した頭は動かさず、既定位置で置いた頭は上の行のとおり。初めての表示の詰め直しは今のとおり `first` より前を解き直さない（6.8・`areka-P0-scope-chain-gap` 7.2 の「先頭スコープは動かさない」をこの場合について置き換える）。

**頭の説明の新しい ⑵⑶（12.1・要旨）**
- ⑵ 隙間と隣り合い: 組（鎖の前の窓, n）の隙間はいつも 0。n に X の既定位置が効く（`defaultx` か `defaultleft` があり、左右の辺でない）なら、n は位置で置き、組の隙間として扱わない（鎖には残り、次の指定の無いスコープの基準になる）。組が隣り合うのは向かい合う端の隙間が 0（±2px）のときだけ。
- ⑶ 印: 印は ⑵ の結果（`left`・`right`・`none`）。覚えた `left` は隙間 0 で付け直す。
- 道の表: 既定の並びは「X の既定位置か、鎖の前の窓の左隣」、起動の確定は「既定のままの窓は resolver と同じ決め（`DefaultPosition` か `JoinLeft`）」、詰め直しは「隙間 0 で隣り合っていた組を付け直す」。

#### ChainPaths（保存・詰め直し・追随の寄せ・記憶の戻し）

- `persist_save.rs`: `judge_chain_adjacency(prev, cur, chain.gap(n))` → `judge_adjacency(prev, cur)`（7.3）。
- `chain_realign.rs`: `rule.gap(scope)` を外し `adjacency_decision(adjacency)`。
- `follow/work_area_clamp.rs`: `JoinLeftOffset` の腕と説明を消す（6.5）。
- `persist.rs`: `ChainTerms { positioned: false, .. }`（記憶の戻しは隙間を読まない・今のまま）。読めない記憶の `warn!` は今の戻しが持つ（7.5・檻で確かめる）。

### placement（SHIORI の層）

#### Basis

| Field | Detail |
|-------|--------|
| Intent | 席の材料が SHIORI の層を持ち、全部の道が同じ設定を組む |
| Requirements | 2.1, 8.1, 9.1, 9.2 |

**Contracts**: State [x]

##### State Management
```rust
pub struct DefaultPlacementBasis {
    pub source: DescriptSource,
    pub balloon: BalloonPlacementInputs,
    pub shiori_kv: BTreeMap<String, String>,
}

impl DefaultPlacementBasis {
    pub fn placement_config(&self) -> PlacementConfig;
}
```
- `shiori_kv` の鍵は descript と同じ綴り（`sakura.defaultx`・`char2.defaulttop` など）。空の値は入れない。
- 作る所: 準備（`lib.rs`・空）・シェルの切り替え（`switch.rs`・前の材料の `shiori_kv` を引き継ぐ＝9.2）・試験の支え 2 か所（空）。
- 書く所: `shiori_defaults` だけ（起動の通知の合流と、初期化の前の照会の答え）。

#### ShioriDefaults

| Field | Detail |
|-------|--------|
| Intent | SHIORI の既定位置の値を席に預かり、材料へ合流し、まだ絵の出ていない既定のままの窓を置き直す |
| Requirements | 8.1–8.4, 7.1, 9.1 |

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
#[derive(Component)]
pub struct PendingShioriDefaults(pub BTreeMap<String, String>);

pub const DEFAULT_POSITION_WORDS: [&str; 4] = ["defaultx", "defaulty", "defaultleft", "defaulttop"];

pub fn stash(world: &mut World, seat: GhostSeatId, values: Vec<(String, String)>);

pub fn apply_pending(world: &mut World, seat: GhostSeatId, shown: &dyn Fn(usize) -> bool) -> bool;

pub fn replace(world: &mut World, seat: GhostSeatId, values: BTreeMap<String, String>);

pub enum QueryKey { Fixed(&'static str), Numbered(usize, &'static str) }
pub fn query_keys(scopes: impl IntoIterator<Item = usize>) -> Vec<QueryKey>;
```
- `stash`: 空の値を除いて席の状態へ置く（窓や材料が無くてもよい）。
- `apply_pending`: 預かりと材料と窓の一式が揃っていれば、預かりを外して `shiori_kv` に入れる。材料が変わらなければ何もしない。変わったら、どの窓もまだ絵を出していない（`shown` が全部偽）ときだけ、準備と同じく全スコープを `resolve_placement_in` で解き、`default_char_pos` が `Some` の窓だけを新しい位置へ動かして `default_char_pos` を書き直す（記憶の窓は動かさない＝7.1）。1 つでも絵が出ていれば動かさない（8.2・8.3）。記録は `info!(event = "shiori_default_positions", applied, moved)` を 1 行。
- `replace`: 照会の答え（その時点の全部）で `shiori_kv` を置き換える（8.5）。
- `query_keys`: スコープ 0 は `sakura.`・`char0.`、1 は `kero.`・`char1.`、2 以上は `char{n}.` の 4 語ずつ。

**Implementation Notes**
- Integration: 入力の組み立て（窓寸の読み）は `reset_pos.rs` の形を使い回す。`ScriptPlaced`・`note_script_moved`・記憶の書き込みは触らない（起動の確定が後で書く）。
- Risks: 「絵が出たか」は runtime の `PhysicalSizeSource` で決まるので、述語を引数で受ける。

### runtime

#### ShioriDefaultsPhase

- `run_seat_phases` の取り出しの相（`run_drain_phase`）の直前、今の `laps.lap()` の区切りの中で `shiori_defaults::apply_pending(world, seat, &|scope| shown_size(scope).is_some())` を呼ぶ（相の時間の記録の列を増やさない）。
- 毎フレームの費用は、預かりが無ければ席の状態を 1 回引くだけ。

#### DefaultPosQuery

| Field | Detail |
|-------|--------|
| Intent | 表示位置の初期化の前に、その時点の SHIORI の値を聞いて材料へ入れる |
| Requirements | 8.5 |

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
#[derive(Component)]
pub struct DefaultPosQuery {
    rx: ReplyReceiver<Vec<(ResourceId, ResourceOutcome)>>,
    reset_after: bool,
}

pub struct ResetGate {
    answered: bool,
    wanted: bool,
}

impl ResetGate {
    pub fn ready(&mut self) -> bool;
}

pub fn gate(world: &mut World, seat: GhostSeatId) -> ResetGate;

pub fn after_release(world: &mut World, seat: GhostSeatId, gate: ResetGate);

pub fn request_reset(world: &mut World, seat: GhostSeatId);

pub fn poll(world: &mut World, seat: GhostSeatId);
```
- `gate`／`ResetGate::ready`／`after_release`（預かりの判定の口）: `gate` はその席の答えが材料へ入った印を取り出す。`release_ready` は並べ直しに当たったとき `ready()` を呼び、印があれば真（印を消費する）、無ければ `wanted` を立てて偽（並べ直しとその後の指令を預かる）。`after_release` は `wanted` で照会が飛んでいなければ送る。送れない・受け手が切れたら `warn!(event = "default_pos_query_failed")` を 1 行出し、答えが入ったのと同じ印を立てる（次の巡で材料の今の値で並べ直す）。
- `request_reset`（メニューとショートカット）: 照会を送り `reset_after = true`。送れなければ `warn!` して直ちに `reset_window_positions`。
- `poll`（毎フレーム・席ごと・`ShioriDefaultsPhase` と同じ所から呼ぶ）: 答えが来たら `ResourceOutcome::Value` の空でない値だけを `shiori_defaults::replace` へ渡し、`reset_after` なら並べ直す。答えが全部 `NoContent` のときは置き換えず、材料に今ある値で並べ直す（kanade が `Steady` でない間＝OnBoot の台本の中など＝は SHIORI へ聞かずに全部 `NoContent` を返すので、起動の先読みの値を消さないため・設計の討議の議題 2）。
- 照会の語は `shiori_defaults::query_keys(窓のある全スコープ)` から、`sakura.`／`kero.` は `ResourceId::Fixed`、`char{n}.` は `ResourceId::char_default_position(n, word)` で作る。
- 送り口は `SessionHooks.kanade`。答えを UI スレッドで待たない（送って毎フレーム覗く）。期限は置かない（kanade は受け取った照会に必ず答えるか、受け手を落とす）。

### kanade

#### KanadeBootDefaults

| Field | Detail |
|-------|--------|
| Intent | 起動の先読みで既定位置の 16 語を聞き、値を通知する |
| Requirements | 8.1, 8.2, 8.4 |

**Contracts**: Event [x]

##### Event Contract
- 行動: 先読みの答え（`on_prefetch_reply`）が返す列を `[ResourceOutcome(username), BootDefaultPositions, 根か OnBoot の要求 …]` にする（`Reloaded` も同じ位置）。純粋な段は行動を 1 つ足すだけで、往復は殻が持つ。
- 殻: `BOOT_DEFAULT_POSITION_IDS`（`sakura.`・`kero.` の 4 語＝固定 8 件と、`char0.`・`char1.` の 4 語＝番号つき 8 件）を順に 1 件ずつ往復する（任意の時点の照会と同じ 1 件ぶんの関数・許可の門を通る）。
- Published event: `KanadeNotice::DefaultPositions { values: Vec<(String, String)> }`。`Value` で空でない値だけを入れる（`NoContent`・`Failed`・空は入れない＝8.4）。値が 0 件でも送る。
- Ordering: 通知は OnBoot（根）の要求を送る前に停止通知の線へ出る。
- 記録: `info!(event = "boot_default_positions", asked = 16, answered)` を 1 行。`Failed` は今の照会と同じ記録を残す。

### session

#### NoticeArm

- `ghost_switch_notice::on_notice` に `KanadeNotice::DefaultPositions { values } => shiori_defaults::stash(world, seat, values)` の腕。`ghost_session_handle::notice_kind` に `"DefaultPositions"`。

## Data Models

### Domain Model

- 既定位置（スコープ × 軸）＝表記（`BasePoint`／`Edge`）× 値の形（`Screen`／`FromFarEdge`）。値の出どころは層（SHIORI・シェル・ゴースト）で、層の写像は文字列のまま持つ（解くたびに読む＝読めない値の `warn!` は解く道ごとに出る。今の `parse_i32` と同じ頻度）。
- 席の材料 `DefaultPlacementBasis` が 3 層の写像の持ち主。SHIORI の層は起動の通知と初期化の照会でだけ書き換わる。
- 記憶の形（`[window-adjacent]` の `left`／`right`／`none`・位置）は変えない。

## 同梱ゴーストの見え方（10.1）

記憶の無い初回の起動。主モニタ 1 枚・作業領域 `[L, R)×[T, B)`・窓の幅 `w0`・`w1`。

| ゴースト | 値 | 今の読み | 新しい読み（2 行あり） | 新しい読み（emo2 が 2 行を外した後） |
|---|---|---|---|---|
| emo2 | `bottom`・`sakura.defaultx,0`・`kero.defaultx,0` | 本体 `x = R − w0`・相方 `x = R − w0 − w1`（隙間 0） | 本体も相方も基準点を X=0 → `x = −w/2` → `L` へ収める＝2 体が左端に重なる | 本体 `x = R − w0`（右端に隙間 0）・相方 `x = R − w0 − w1`（本体と隙間 0） |
| 窓際のぱすたさん | `free`・`sakura.defaultx,0` | `x = L`・`y = B − h` | `x = −w/2` → `L` へ収める・`y = B − h`＝今と同じ（主のタスクバーが左でも同じ） | — |
| claudia・konnoyayame・emily4 | キーなし | — | 今と同じ | — |

- `w0`・`w1` は出ている絵の幅。採寸の幅と違うときは、起動の確定が鎖の頭（本体）を出ている幅で右端へ解き直し、相方をその左に付け直す（6.8）。emo2 の拡大率 200%・作業領域 `0..2880` では、採寸の幅 868 で 2012 に置いた本体が出ている幅 764 で `2116..2880`、相方（幅 672）が `1444..2116` になる。

- emo2 の側は 2 行を外して Pages に公開済み（2026-12-09・`ghost_dev` の `42c3fd0`・`a321175`・https://ekicyou.github.io/ghost_dev/emo2/emo2.nar の sha256 `88677737966722f6198650d4de8459236c00042225d3657ff03c359c6619298e`・`seriko.alignmenttodesktop,bottom` は残る）。実装で `vendors/sample_ghost/emo2.nar` をこの版へ差し替え、sha256 を確かめる。
- 実装は emo2 の 2 行の削除と組で着地させる（決め A）。`main` へ入れる前に「emo2開発」セッションへ依頼し、外した emo2 で実走して上の右端の列と同じことを確かめて記録する（10.3・10.4・排他テストの机を短く取る・実機の根は `target` の下）。

## Error Handling

### Error Strategy

- 読めない値（descript・SHIORI）: `warn!(scope, key, value, layer, "既定位置の値を読めない（次の候補へ）")` を候補ごとに 1 行。パニックしない。
- SHIORI の GET の失敗: kanade の今の照会の記録。値は入れない（descript へ落ちる）。
- 照会を送れない・受け手が切れた: `warn!(event = "default_pos_query_failed", seat, reason)` を 1 行、材料の今の値で並べ直す（並べ直しを落とさない）。
- 預かりの合流で材料や窓が無い: 預かりを残して次のフレームで合流する（記録しない＝起動の途中の普通の状態）。席が外れたら席の状態ごと消える。
- モニタが 0 枚: 今と同じく準備は `PlacementError::Monitor`、初期化は `reset_window_pos_skipped`。

### Monitoring

- 新しい記録の語: `boot_default_positions`（kanade）・`shiori_default_positions`（置き直し）・`shiori_default_positions_skipped`（解く材料が無く窓を動かさない・warn）・`default_pos_query_failed`（照会）。判断の語 `free-position` → `default-position`、`left-offset` は消える（ログを字面で読む道具は無い＝`tools/` を検索済み）。

## Testing Strategy

### 単体（`default_pos_tests.rs`・`config.rs`）
- 書式の表: `120`・`+5`・`-36`・`-0`・`--100`・`--0`・`abc`・`---1`・空・`99999999999` → 期待の `Option<DefaultCoord>`（1.1〜1.5）。
- 候補の順の表: SHIORI＞シェル＞ゴースト（2.1）・同じ層の `defaultx`＞`defaultleft`（2.2）・上の層の `defaultleft` が下の層の `defaultx` に勝つ（2.3）・`sakura.`＞`char0.`（2.4）・2 以上は `char{n}.` だけ（2.5）・シェルの読めない `defaultx` は同じ層の `defaultleft`、無ければゴーストの値へ落ちて `warn!` が 1 行（1.5）・SHIORI の空は `warn!` なしで落ちる（8.4）。
- 式の表（3.1〜3.4・4.2・4.3）: 4 表記 × `Screen`／`FromFarEdge`・`-0` が端にぴったり・DPI を受けない（1.6）。
- 収める先の表（5.1〜5.3）: 主だけ・左のモニタへ `--N`・どこにも無い点は最近傍・`defaultx,-0` で右隣のモニタがあっても主・主のタスクバーが左。

### 単体（resolver・`resolver_resolve_tests.rs`・`resolver_resolve_free_tests.rs`・`resolver_chain_seed_tests.rs`）
- 下端の `defaultx,120` は基準点 120（`x = 120 − w/2`）で位置で置かれ、次の指定の無いスコープはその左隣・隙間 0（3.1・3.7・5.4・旧 T41・T9 の行の引き直し）。
- 左右の辺は X のキーを無視し、`defaulty` を使う。下端・上端は Y のキーを無視する（3.5・4.1・4.6）。
- Free の原点は画面の座標（主のタスクバーが左の作業領域で `defaultleft,0` が `L` へ収まり、`defaultleft,300` が `300`）（3.8）。
- Free のスコープ 1 で Y が無ければ前の窓の下端にそろう・スコープ 0 は下端（4.4・4.5）。
- 収めた後の位置が次の基準（5.4）。

### 単体（鎖の決まり・`chain_rule_tests.rs`・`chain_finalize_adjacency_tests.rs`・`chain_finalize_resolve_tests.rs`）
- `boot_default_decision`: 下端・上端・Free の `positioned` → `Keep(DefaultPosition)`、無ければ `JoinLeft`、辺 → `DesktopEdge`（6.2・旧 T4 の一般化）。
- `boot_chain_decision`: 覚えた `left` は `JoinLeft`（7.4・旧 494⑶ の行の置き換え）。
- 隣り合い: 隙間 ±2 だけ `Left`、`defaultx` の量だけ離れた組は `Apart`（6.4・旧 494⑵・513・514 の行の置き換え）。
- 記録の語 `default-position` の表（`chain_finalize_resolve_tests.rs` の語の表）。
- 消す試験: `the_gap_is_the_descript_defaultx_of_bottom_and_top`・`chain_adjacency_accepts_the_defaultx_gap_on_the_left_only`・`a_negative_defaultx_gap_past_the_centre_is_still_left`・`a_small_defaultx_gap_is_kept_not_rounded_to_zero`（新しい読みで意味が無い）。

### 結合（`crates/areka-runtime/src/` の兄弟の試験）
- `frame_chain_finalize_align_tests.rs`: `boot_finalize_keeps_the_defaultx_gap` → 「`defaultx` のスコープは起動の確定で位置のまま・次は隙間 0」へ（6.3）。`boot_finalize_leaves_a_free_scope_with_x_in_place` は「実表示の幅が採寸と違っても基準点（`defaultx`）・右端からの距離（`defaultleft,-N`）を保つ」へ直し、下端の `defaultx` にも広げる。`boot_finalize_corrects_a_real_width_change_with_the_gap` → 隙間 0 の付け直しへ。
- `frame_chain_rule_tests.rs`: 3 本（494⑵⑶）→ 「隙間 0 の組だけ `left` で保存され 100→200 で付け直る」「`defaultx` で離れた組は `none`」「今までの `left` は隙間 0 で付け直す」（7.3・7.4）。
- `frame_default_pos_query_tests.rs`（新）: 台本の並べ直しが照会の答えまで預かられ、後の `\![move]` が追い越さない・答えの値で並べ直す・送れないと `warn!` して今の値で並べ直す（8.5）。
- `shiori_defaults_tests.rs`（新）: 窓の前に来た預かりは窓ができたフレームで合流・絵の出ていない既定の窓だけ動く・記憶の窓は動かない・1 つでも絵が出ていれば動かさず材料だけ変わる・シェルの切り替えで `shiori_kv` が残る（8.2・8.3・7.1・9.2）。
- 3 つの場面の一致: 同じ材料で、準備・`reset_window_positions`・`scope_add` が同じ位置を出す（9.1）。

### kanade の起動の順
- 先読みの答えの行動の列に `BootDefaultPositions` が OnBoot の要求の前に入る（純粋な段）。
- 殻: GET の列が `username`・16 件・OnBoot の順・通知が OnBoot の前・`NoContent`／空／`Failed` は値に入らない・`Reloaded` も同じ（8.1・8.2・8.4）。
- 許可表の 24 名の檻・`char_default_position` の許可。
- 既存の檻の期待の列は `BOOT_DEFAULT_POSITION_IDS` から組む（数を手で書かない）。

### 実機
- emo2（2 行を外した版）の実走: 本体が主の作業領域の右端・相方がその左隣（10.3）。机を短く取り、根は `target` の下（13.6）。
- 全体テスト `pwsh -NoProfile -File tools/test-all.ps1` を完了の判定の 1 回（13.3）。

## Migration Strategy

- 記憶の形は変えないので移し替えは無い。今までの `left` は起動の確定で隙間 0 で付け直る（`defaultx` が 0 以外だったゴーストの、利用者が触っていない組だけ、隙間の分だけ詰まる＝決め D で承認済み）。
- 網羅台帳（12.4）: `assets.toml` の 24 件と `shiori.toml` の 12 件を `implemented`・`owner = "defaultx-canon"` へ、`note` を新しい読みへ。各 id の目録の URL を `// ukadoc:` の行で実装の隣に置く（assets は `default_pos.rs`、SHIORI は `resources.rs` と `resource_id.rs`）。`cargo run -p ukadoc-survey -- report`・`report-summary` で報告を作り直し、`briefing-assets.md`（238・639〜641・836〜840 行）・`briefing-shiori.md`（902〜905 行）の文と数、`linkage.md` の束「窓の配置と重なり」の壊れ方の文を、整合のテストが緑になる形に直す。

## 設計の討議で決めたこと（2026-12-10・全議題を推奨案で承認）

1. **収める先**: `work_area_for_window` の決まり（窓の中心を含む作業領域、無ければ最近傍）を、既定位置で置いた窓とその後ろに続く鎖の窓だけに当てる。`FromFarEdge` の軸は中心を主の内側へ寄せてから引く。キーの無い並びは今のとおり主の作業領域へ収める。
2. **初期化の照会の答えが全部 `NoContent`**: `shiori_kv` を置き換えず、今ある値で並べ直す。
3. **`char{n}`（n≥2）の SHIORI の値**: 起動の先読みは `sakura.`・`kero.`・`char0.`・`char1.` の 16 語だけ。`char{n}`（n≥2）は表示位置の初期化の照会から効く。
4. **「前のキャラクターと同じ高さ」（4.5）**: 前に置いた窓（揃え方を問わない）の下端にそろえる。左右の辺のスコープで `defaulty` が無いときは今の辺ごとの縦の積み。
5. **実表示の幅が採寸と違う**: 既定位置で置いた窓は、起動の確定で実表示の大きさから解き直す（基準点・右端／下端からの距離を保つ）。
6. **判断の語**: `KeepReason::FreePosition`／`free-position` を `DefaultPosition`／`default-position` へ改める。
7. **初期化の照会の待ち方**: 台本の並べ直しとその後の指令を答えまで預かり、期限は置かない（kanade は必ず答えるか受け手を落とす。落ちたら `warn!` して今ある値で並べ直す）。

- Risk: 起動の順の檻（12 ファイルほど）の期待の列が変わる。共有の定数から組んで数の手書きを避ける。`crates/areka/src/runtime_tests/` の 2 ファイル（`spine_boot_smoke_tests.rs`・`spine_conformance_script.rs`）は `idle-talk-growth` の `spine.rs` と別のファイルだが同じ並びにある＝触るのは期待の列だけにする。
- Risk: emo2 の 2 行が残ったまま着地すると、2 体が左端に重なる。着地の前に「emo2開発」の版を確かめる。
