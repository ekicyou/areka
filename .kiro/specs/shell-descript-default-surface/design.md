# Design Document: shell-descript-default-surface

> 2026-12-23・`8bd9f9a` のソースを読んで書いた。Linux のセッションなので、触るクレートのビルドとテスト、SSP の測りは行っていない。確かめていない事は「Windows で確かめる事」に集めた。

## Overview

**Purpose**: シェルの作者に、シェルの `descript.txt` に書いた既定の面（`sakura.`・`kero.`・`char*.seriko.defaultsurface`）を、ゴーストの値より先に使う動きを届ける。

**Users**: シェルの作者と、シェルを着せ替える利用者。

**Impact**: 今はゴーストの値だけを読み、起動で決めた値を最後まで使い続ける所が 2 つある（窓を足す材料と、seriko の名指しの候補）。この設計の後は、起動でもシェルの切り替えでもシェルの値を先に見て決め、2 つとも切り替えのたびに新しい値へ替わる。シェルに書いていなければ、今と同じに動く。

### Goals

- 読み手 1 つで、シェル → ゴースト → 組み込みの順に、スコープごとの既定の面を決める（要件 1）。
- 要件 2.1 の場面の全部が、同じ `DefaultSurfaces` を使う（要件 2）。
- シェルを切り替えたら、窓を足す材料と名指しの候補も替わる。途中の数フレームも新しいシェルで決める（要件 3）。

### Non-Goals

- `*.balloon.defaultsurface`、プロパティ `seriko.defaultsurface` を読む口、無い面の `\s` の扱いそのもの、既定の面に別名を当てること。
- 差し替えを頼んだ後の失敗から、元のシェルへ戻す道を作ること（名指しされた窓の後始末だけは行う）。
- 既定の面の並びを 3 つ以上にすること。

## Boundary Commitments

### This Spec Owns

- `*.seriko.defaultsurface` を読む鍵の順と、読めない値の記録の形（`read_default_surfaces`）。
- `DefaultSurfaces` を、起動と切り替えで窓の側（`ShellWorldSource`）と seriko の側（`SerikoReplace::Shell`）へ運ぶ道。
- 名指しの既定の面を選ぶときに使う、面の番号の集合をどこから取るか。
- 対応表 §8 の 3 行（383・459・463）と、網羅台帳の 3 行の直し。

### Out of Boundary

- `DefaultSurfaces` の口（`surface`・`candidates`・`written_candidates`・`initial_surface`）の意味と、並びの形（既定の面 → 組み込みの面）。変えない。
- `SurfaceResolver::substitute` と `ShellBoxAssets` の材料（`seriko-missing-surface-default` の持ち物）。使うだけにする。
- `TextRouting` を入れ替える時機。字の行き先は今のまま `TextRoutingApplied` で替える。

### Allowed Dependencies

- `areka-runtime` → `areka-placement`・`areka-seriko`。今と同じ向きで、クレートも依存も増やさない。
- `areka-seriko` は `areka-placement` に依存しない。候補は `areka-runtime` が `NamingDefaults` に直して渡す。
- **前提**: `seriko-missing-surface-default` が先に着地していること。`SurfaceResolver::fallback()` と、テストの `ActorRig::with_resolver` を使う。着地していないときの形は「ほかの spec との合わせ方」に書く。

### Revalidation Triggers

- `read_default_surfaces` の引数が 2 つになる。`ShellWorldSource` に欄 `default_surfaces` が増え、`ScopeSources` と `ScopeBuildRequest` の同名の欄はなくなる。
- `SerikoReplace::Shell` に欄 `naming_defaults` が増える。
- `NamingDefaults` は、ゴーストが動いている間も変わるようになる。変わらない前提で写しを持つ設計（`currentghost-property-others` の `ShownSurfaces`）は、写しも替える。
- `descript_value_unreadable` の記録のうち既定の面の分は、欄 `to` がなくなり `source` が増える。

## Architecture

### Existing Architecture Analysis

- `read_default_surfaces` の本番の呼び手は、起動の準備（`areka-placement/src/lib.rs:444`）と切り替えの資産づくり（`areka-runtime/src/switch_assets.rs:265`）の 2 つ。どちらもシェルの値をもう読み込んでいる。測り・最初の面・戻り先は、ここから引数で受ける。
- 起動の値を持ち続けるのは 2 か所。`ScopeSources.default_surfaces`（`frame/scope_add.rs:43`）は、`swap_shell_sources` が `..sources` で引き継ぐ。`SerikoLoopConfig.naming_defaults` には、入れ替える口が無い。
- `on_scope_named` は、番号の集合を `text_routing().surface_ids` から引く。この集合は `TextRoutingApplied` まで古い。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    ShellKv[shell descript] --> Read[read_default_surfaces]
    GhostKv[ghost descript] --> Read
    Read --> DS[DefaultSurfaces]
    DS --> Prep[boot measure]
    DS --> Assets[build_shell_assets]
    Assets --> SWS[ShellWorldSource]
    Assets --> Box[ShellBoxAssets]
    SWS --> Win[ScopeSources scope add]
    SWS --> Nam[NamingDefaults]
    Nam --> Rep[SerikoReplace Shell]
    Box --> Res[SurfaceResolver fallback]
    Res --> Rep
    Rep --> Named[on_scope_named]
```

窓の側と名指しの候補は、どちらも `ShellWorldSource` の 1 つの値から作る。`\s` と戻り先の材料（`ShellBoxAssets`）も、同じ `build_shell_assets` の引数から作られる。片方だけが古い値になる道は残らない。

### 設計の決定

research.md 9 節の番号に対応する。

| # | 決めた事 | 理由 |
|---|---|---|
| 2 窓の側 | `ShellWorldSource` に `default_surfaces` を持たせる（R2） | 面の表と既定の面が必ず一緒に替わる。`swap_shell_sources` も後始末も変えずに済む。欄を `SwapFinish` に足す案（R1）は、テスト 14 か所と `switch.rs`（937 行）が増える |
| 3 seriko の側 | `SerikoReplace::Shell` に `naming_defaults` を足す（S1） | `composite-shell` の設計（172・597 行）と同じ形で、後から来る同 spec は中身の作り方を替えるだけで済む |
| 4 途中の名指し | 候補は `Replace` で替え、番号の集合は `resolver.fallback().surface_ids` から引く（T3） | 解決器は `Replace` で替わるので、候補と集合がそろう。集合の写しも、集合を入れ替える口も足さない。要件 3.7 の「別名・着せ替えと同じシェルの値」も、同じ解決器を見ることで満たす |
| 5 `NamingDefaults` | 残す | `candidates_of` だけで名指しの候補も出せるが、`NamingDefaults` をなくすとテスト 27 ファイルの直しになる。`seriko-missing-surface-default` の決め 4・`composite-shell`・`currentghost-property-others` も、残る前提で書いてある。同 spec の決め 4 の理由「ゴーストが動く間は変わらない」は合わなくなるが、同じ値から作って一緒に替えるので食い違わない |
| 7・8 読み手 | 下の「read_default_surfaces」のとおり。欄 `to` はなくし、`source` を足す | 決まる番号は残りの鍵を全部見るまで分からず、1 件ごとの `to` は正しく書けない。`balloon-canon-residue` の `key`・`value`・`source` にそろえる。要件 1.6 が求める `scope` と、今ある `error` は残す |
| 9 記録を出さない入口 | 作らない | 使うのは `ghost-material-metadata` だけ。要るかは後に着地する方が決める |
| 10 `// ukadoc:` | `ukadoc-catalog-refresh` の前なら今の 3 行を残す | 写しに無い URL は検査が知らせ、消すと台帳の証拠がなくなる |

### Technology Stack

新しい依存もクレートも無い。触るのは `areka-placement`（読み手）・`areka-runtime`（結線）・`areka-seriko`（名指し）の 3 つである。

## File Structure Plan

かっこの数は今の行数。1 ファイル 1,000 行を越えない。

### 直すファイル（本番のコード）

- `crates/areka-placement/src/descript_window_keys.rs`（281）: `read_default_surfaces` の引数と読む順、読めない値の記録、冒頭の説明。新しいテストのモジュールの宣言。
- `crates/areka-placement/src/lib.rs`（662）: `prepare_stages_for_shell` が `&src.shell_kv` も渡す。
- `crates/areka-runtime/src/switch_assets.rs`（354）: `build_shell` が `&source.shell_kv` も渡す。合わなくなるコメント（264 行）を消す。新しいテストのモジュールの宣言。
- `crates/areka-runtime/src/scope_build.rs`（202）: `ShellWorldSource` に欄を足し、`ScopeBuildRequest` の欄をなくす。`build_scope_inner` は `request.shell.default_surfaces` を使う。
- `crates/areka-runtime/src/assets.rs`（702）: `ShellWorldSource::new` に `default_surfaces.clone()` を渡す（478 行）。
- `crates/areka-runtime/src/frame/scope_add.rs`（633）: `ScopeSources` の欄と、依頼へ写す 1 行をなくす。
- `crates/areka-runtime/src/lib.rs`（787）: `ScopeSources` を組む所から 1 行をなくす。`naming_defaults()` は変えない。
- `crates/areka-runtime/src/frame/switch.rs`（937）: `step_committed` の失敗の腕が `settle_after_switch` を呼ぶ（1 行）。`split` が `naming_defaults` を組む（増えるのは数行）。`split` を `run_switch_phase` と同じく、機能 `test-support` の無いビルドでも `frame` の中から見えるようにする。
- `crates/areka-seriko/src/actor.rs`（791）: `SerikoReplace::Shell` の欄、`Replace` の腕の 1 行、`on_scope_named` へ渡す `resolver`。新しいテストのモジュールの宣言。
- `crates/areka-seriko/src/actor_scope.rs`（177）: `on_scope_named` が `resolver` を受け、集合をそこから引く。
- `crates/areka-seriko/src/looper_stage.rs`（243）: `replace_naming_defaults` を足す。`looper.rs`（933）は触らない。

`areka-placement/src/descript_window_keys.rs` の値を使う `measure.rs`・`frame/attach.rs`・`shell_carry.rs`・`areka-session` は触らない。

### 新しいファイル（テストだけ）

- `crates/areka-placement/src/descript_window_keys_default_surface_tests.rs`: 鍵の順と記録の表。
- `crates/areka-runtime/src/switch_assets_default_surface_tests.rs`: 2 つのシェルの往復と、書き換えた後の読み直し。
- `crates/areka-runtime/src/frame/scope_default_surface_tests.rs`: 窓の側と seriko の側が一緒に替わること。`scope_delta_tests.rs`（534）の子にして、その足場を使う。
- `crates/areka-seriko/src/actor_scope_replace_tests.rs`: `Replace` の前後の名指し。

### 直すファイル（今のテスト）

| 場所 | 直し方（期待は変えない） |
|---|---|
| `descript_window_keys_tests.rs`（467）9 か所・`measure_default_surface_tests.rs`（95）1 か所・`areka-runtime/src/wire_tests.rs`（248）1 か所・`areka/src/runtime_tests/assets_tests.rs`（118）1 か所 | 空のシェルの値を足す |
| `areka-runtime/src/switch_assets_tests.rs`（524）1 か所 | `&source.shell_kv` を足す |
| `areka-runtime/src/scope_build_tests.rs`（204）・`frame/scope_add_tests.rs`（818） | なくなった欄を消す |
| `areka-seriko/src/` の `actor_replace_tests.rs`（615）5 か所・`actor_scope_tests.rs`（362）・`actor_calls_tests.rs`（136）・`actor_balloon_face_tests.rs`（668）・`actor_strict_tests.rs`（282）各 1 か所 | `SerikoReplace::Shell` に `naming_defaults: Default::default()` を足す |
| `areka-seriko/src/actor_scope_tests.rs` の `rig()` | 面 0・10・214 の集合を `with_resolver` で渡す |

### 直すファイル（文書）

- `doc/compat-architecture.md` §8 の 383・459・463 行、`doc/ukadoc-coverage/ledger/assets.toml` の 3 行。中身は「文書」に書く。

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| `read_default_surfaces` | placement | 2 つの `descript.txt` から既定の面を決める | 1.1–1.8, 2.2, 2.3 | `scope_prefixes`・`char_key_scope` (P0) | Service |
| `ShellWorldSource` | runtime | シェルの面の表と既定の面を 1 組で運ぶ | 2.1, 2.5, 3.1, 3.2, 3.6 | `DefaultSurfaces` (P0) | State |
| `split` | runtime | 切り替えの資産から seriko への依頼を組む | 3.1–3.3 | `naming_defaults` (P0) | — |
| `step_committed` の失敗の腕 | runtime | 途中に名指しされた窓の後始末をする | 3.3, 3.7 | `settle_after_switch` (P0) | — |
| `on_scope_named` | seriko | 名指しで出す面を選ぶ | 2.1, 2.4, 3.2–3.4, 3.7 | `SurfaceResolver::fallback` (P0) | State |

### areka-placement

#### read_default_surfaces（`descript_window_keys.rs`）

```rust
pub fn read_default_surfaces(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
) -> DefaultSurfaces;

/// 値を `u32` として読む。読めなければ記録を 1 件残して `None`。
fn read_default_surface(source: &'static str, scope: usize, key: &str, raw: &str) -> Option<u32>;
```

引数の順は、同じファイルの `read_balloon_dontmove`・`read_balloon_syncscale` にそろえる。

- **見る順**: シェルの KV、ゴーストの KV の順に回る。1 つの KV の中では、スコープ 0・1 は `scope_prefixes` の正典の綴り、別名の順に見る。スコープ 2 以上は `numbered_scope` が受ける鍵だけを見る。
- **決め方**: スコープごとに、最初に読めた値を入れる。後の鍵では上書きしない。どれも読めなければ入れないので、`surface()` は組み込みの面を返す。
- **読む回数**: 書かれた鍵は、もう決まったスコープの物も 1 回ずつ読む。読めなければ、使わなかった鍵でも記録を残す。呼び手は起動の準備と資産づくりで 1 回ずつなので、同じ鍵の記録は 1 回の起動・切り替えで 1 件になる。
- **値**: 前後の空白を除き、`u32` として読む（今と同じ）。
- `scoped_entry` は最初に書かれた綴りしか返さないので使わない。`read_balloon_dontmove` と `read_balloon_syncscale` は変えない。

記録は `warn!(event = "descript_value_unreadable")` とし、欄は次のとおり。

| 欄 | 値 |
|---|---|
| `source` | `shell` か `ghost` |
| `scope` | スコープの番号 |
| `key` | 書かれていた綴り（`char0.seriko.defaultsurface` など） |
| `value` | 書かれていた値のまま |
| `error` | 読めなかった理由（今と同じ） |

文は「既定の面が 0 以上の整数として読めない——次の鍵で決める」にする。

### areka-runtime

#### ShellWorldSource（`scope_build.rs`）

```rust
#[derive(Clone)]
pub struct ShellWorldSource {
    pub target: Arc<Mutex<ShellTarget>>,
    pub shell_dir: PathBuf,
    /// このシェルで決めた既定の面。
    pub default_surfaces: DefaultSurfaces,
}

impl ShellWorldSource {
    pub fn new(target: ShellTarget, shell_dir: PathBuf, default_surfaces: DefaultSurfaces) -> Self;
}
```

- 組むのは `build_shell_assets_with_limits` の 1 か所だけで、受けた `default_surfaces` をそのまま入れる。起動と切り替えのどちらもここを通る。
- `swap_shell_sources` は今のまま `shell` を丸ごと入れ替える。

#### split（`frame/switch.rs`）

`SerikoReplace::Shell` に次の欄を足す。

```rust
naming_defaults: assets
    .shell_source
    .as_ref()
    .map(|shell| crate::naming_defaults(&shell.default_surfaces))
    .unwrap_or_default(),
```

`shell_source` が `None` なのは手で組んだ資産のテストだけで、そのときは窓も足せない。本番の資産は必ず `Some` である。

### areka-seriko

#### SerikoReplace::Shell と名指しの腕（`actor.rs`・`actor_scope.rs`・`looper_stage.rs`）

```rust
// SerikoReplace::Shell に足す欄
/// 新しいシェルの、名指しで出す既定の面の候補。
naming_defaults: NamingDefaults,

// looper_stage.rs
impl LoopRuntime {
    pub(crate) fn replace_naming_defaults(&mut self, defaults: crate::NamingDefaults);
}

// actor_scope.rs
pub(super) fn on_scope_named<O: SurfaceOutput>(
    resolver: &SurfaceResolver,
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    tokens: &[&str],
);
```

- `Replace` の腕は、`resolver = new_resolver` と同じ所で `replace_naming_defaults` を呼ぶ。以後の名指しは、候補も集合も新しいシェルの物になる。
- `on_scope_named` は `resolver.fallback().surface_ids` に在る最初の候補を出す。起動の後は `text_routing().surface_ids` と同じ集合なので、答えは今と変わらない。
- すでに面の決まったスコープ（`shell_decided`）は選び直さない。要件 3.4 は、今の `fall_back_shell_surfaces` が在る面を残すことで満たす。
- 候補がどれも無いときの扱い（面を出さず `warn!`）は変えない。

## System Flows

### 切り替えの途中の名指し

```mermaid
sequenceDiagram
    participant UI as switch phase
    participant S as seriko
    participant W as scope add
    UI->>S: Replace resolver and naming_defaults
    S->>S: swap both at once
    Note over S: named scope 2 uses new candidates and new ids
    S->>W: Show scope 2 held until finish
    UI->>UI: replies complete then finish_shell
    UI->>S: TextRoutingApplied
    UI->>W: swap_shell_sources with new defaults
    UI->>W: settle_after_switch adds scope 2
    W->>W: measure with new defaults and replay held Show
```

窓の側の材料が替わるのは後始末だが、その間の名指しは線と `committed_held` が預かり、後始末が新しい材料で窓を作る（今の作りのまま）。途中で古い材料の窓ができることは無い。

### 差し替えを頼んだ後の失敗

`commit` が依頼を送った後に、返信のどれかが失敗か送り手の脱落なら、`step_committed` は `error!(skin_switch_failed, stage=attach)` を残して戻る（`frame/switch.rs:548-561`）。今は後始末が 1 つも走らない。

この設計は、失敗の腕で戻る前に、後始末の最後の段 `scope_add::settle_after_switch(wiring, seat, world, None)` だけを呼ぶ（2026-12-23 の設計の話し合いで承認）。途中に名指しされた 3 人目以降の窓を元のシェルの材料で頼み、預かった面の指令をその作成待ちへ移し、seriko に面を出し直させる。`declared` を渡さないので、新しいシェルの `char<n>.` の窓は足さない。シェルとバルーンのどちらの切り替えでも同じに呼ぶ。元のシェルへ戻す道ではない。呼ばないと、窓だけができて面の指令が当たらず、違う番号の `\s` が来るまで空のままになる（要件 3.3 に合わない）。

残る値は次のとおりで、対応表 383 行の直しの材料にする。

| 物 | 失敗の後 | 根拠 |
|---|---|---|
| 解決器（別名）・着せ替えの名前表・静的な着せ替え | 新しい。着ていた着せ替えは消える | `areka-seriko/src/actor.rs:281-283` |
| 今の面の番号 | 新しいシェルに在ればそのまま、無ければ戻り先に替わる | 同 285-288 |
| シェルの動く絵の表 | 新しい | 同 289 |
| **名指しの候補と番号の集合・`\s` の代わりの面** | **新しい（この設計）** | 同じ `Replace` の腕。集合と `\s` の並びは解決器が持つ |
| 荷物に無いスコープの、seriko の面の覚え | 忘れている。窓は残り、前の絵が出たまま | 同 265・`frame/switch.rs:579` を通らない |
| strict の判定の事実（`SkinFacts`） | 新しい | `actor_scope.rs:126-129` |
| 結線の静的な着せ替えの写し（読み直しの引き継ぎの基準） | 新しい | `frame/switch.rs:489-491` |
| 作成待ちだった窓 | 取り消されたまま。走っている台本が次に名指しすると作り直される | `frame/switch.rs:88-90`・`scope_add.rs:529-549` |
| 今出ている窓の絵 | スコープごとに違う。置き換えが届いた窓は新しいシェルの面の表と絵、届かなかった窓は前のまま。失敗を返したスコープは、もともと表示対象の登録が無い | `adapter.rs:192-235`・`areka-emo-present/src/presenter/replace.rs:102-158` |
| 今出ている窓の大きさ | 置き換わった絵に合わせて、同じフレームで変わる | `frame.rs:291` |
| seriko が控えた `\s` の答え（字の列） | 新しいシェルの戻り先へ替わる | `actor.rs:288` |
| seriko の字の行き先の表・文字の層の箱と `\s` の引き方 | 元のまま。預かった材料は、次のシェルの切り替えが上書きする | `actor.rs:238-250,292`・`frame/switch.rs:696-703` を通らない |
| カーソル | 元のまま | 同 719 |
| 時間つきの移動 | 止まらずに続く | 同 573-577 を通らない |
| **窓を足す材料（面の表・既定の面・作者の DPI）** | **元のまま** | 同 597-599 |
| 標準の位置の材料・置き方・重なり順・窓の組・動かせない指定・バルーンの連動 | 元のまま | 同 724-780・595 |
| 窓の顔ぶれ | 元のまま（外しも足しもしない） | 同 579・600 |
| 今のシェルのフォルダ（更新の対象・メニューの印）・記憶 `LastShell`・`OnShellChanged` | 元のまま。イベントは送らない | 同 781-803 |
| 途中に届いた、窓の無いスコープ宛ての指令（`committed_held`） | 作成待ちへ移り、窓ができたときに当たる（この設計。今は当てられずに残り、次の切り替えの確定で捨てられる） | `scope_add.rs:120-133,603` |

- **失敗の後に 3 人目以降を名指しすると**: 窓は元のシェルの面の表と既定の面の大きさで作られ、面の番号は新しいシェルで選ばれる。元のシェルにもその番号が在れば、元のシェルの絵が出る。無ければ絵は出ず、`error!` が 1 件残る（`areka-emo-present/src/presenter/show.rs:163`）。元のシェルに在る番号の `\s` が来れば、その絵が出る。
- **途中に名指しされていた 3 人目以降**: 上と同じになる。窓は元のシェルで作られ、預かった指令と出し直しが当たる。
- **送り手の脱落で失敗したとき**: 荷物が置き場に無ければ、窓の絵は全部元のまま、seriko だけが新しくなる。seriko が止まったのなら、その後の `\s` も名指しも効かない。世代の違う荷物は置き場に残り、送り手も生きているので、それだけでは失敗にならない（`adapter.rs:192-197`）。
- **直り方**: 次のシェルの切り替えか読み直しが成功すれば、上の全部がそのシェルの値にそろう。
- **起きる条件**: 荷物のスコープの表示対象が登録されていない（`apply_replace` が失敗を返すのはこのときだけ）・荷物が置き場に無い・seriko が止まった、のどれかで、どれも結線の誤りか異常終了である。絵が読めないなどの失敗は、頼む前の資産づくりで決まる。
- **バルーンの切り替えで起きたとき**: seriko のバルーンの表と選んだ面、届いた窓の絵が新しくなり、面の定義・文字の設定・プロパティの値・窓を足す材料・記憶・`OnBalloonChange` は元のままになる（`actor.rs:295-314`・`frame/switch.rs:602-618` を通らない）。

資産づくりの失敗と取りやめは `commit` の前に終わるので、何も替わらない（要件 3.6）。`commit` が依頼を送れずに終わったときも、既定の面は 2 つとも元のままである。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | シェル → ゴースト → 組み込み | `read_default_surfaces` | 見る順 | — |
| 1.2 | スコープごとに決める | 同上 | 決め方 | — |
| 1.3 | ファイルの優先が先、綴りの優先が後 | 同上 | `scope_prefixes` | — |
| 1.4 | スコープ 2 以上の綴り | 同上 | `numbered_scope` | — |
| 1.5 | 読めない鍵は次へ進む | 同上・`read_default_surface` | `None` | — |
| 1.6 | 鍵ごとに記録 1 件 | `read_default_surface` | `descript_value_unreadable` | — |
| 1.7 | 着ているゴーストの値 | `load_descript_source_for_shell`（変えない） | `ghost_root` の `descript.txt` を読む | — |
| 1.8 | シェルに無ければ今と同じ | `read_default_surfaces` | 空のシェルの値 | — |
| 2.1 | どの場面も同じ値 | `prepare_stages_for_shell`・`build_shell_assets`・`ShellWorldSource`・`on_scope_named` | `DefaultSurfaces` | 地図 |
| 2.2 | 最初から正しい大きさで置く | `prepare_stages_for_shell` | 測りの前に 1 回読む | — |
| 2.3 | 無ければ組み込みの面 | `fallback_candidates`（変えない） | 並びは 2 つまで | — |
| 2.4 | 組み込みも無いときは今の扱い | 測り・戻り先・名指し（変えない） | — | — |
| 2.5 | ゴーストごとに決める | 席ごとの `RuntimeWiring` と seriko | 共有の値を持たない | — |
| 3.1 | 切り替えで決め直す | `build_shell` | `&source.shell_kv` | — |
| 3.2 | 足す窓も新しい値 | `ShellWorldSource`・`SerikoReplace::Shell` | `swap_shell_sources`・`replace_naming_defaults` | 途中の名指し |
| 3.3 | 途中の名指しも新しい値 | `on_scope_named`・`step_committed` の失敗の腕 | `resolver.fallback()`・`settle_after_switch` | 途中の名指し・失敗の節 |
| 3.4 | 在る面は替えない | `fall_back_shell_surfaces`（変えない） | `decide` の `Keep` | — |
| 3.5 | 読み直しで決め直す | `build_shell`・`prepare_stages_for_shell` | 読み直しも同じ関数を通る | — |
| 3.6 | 頼む前の失敗では替えない | `step_waiting`・`commit`（変えない） | — | 失敗の節 |
| 3.7 | 頼んだ後の失敗では別名・着せ替えと同じシェル | `Replace` の腕 | 解決器と同時に替える | 失敗の表 |
| 3.8 | プロパティも決め直した値 | 後に着地する方 | `ShellPropsTable::set_defaults` | 合わせ方の表 |
| 4.1, 4.2, 4.3 | 決定論のテスト | 「Testing Strategy」 | — | — |
| 4.4, 4.6, 4.7 | 対応表 §8 | 「文書」 | 383・459・463 行 | 失敗の表 |
| 4.5 | 網羅台帳 | 「文書」 | 3 行 | — |

## ほかの spec との合わせ方

相手はどれも設計とタスクまで `main` に在り、実装はまだである。どちらが後でも、行う側を次の表で 1 つに決める。

| spec | この spec が後のとき（この spec が行う） | この spec が先のとき（相手が行う） |
|---|---|---|
| `seriko-missing-surface-default` | この設計のとおり。`\s` の並びは `build_shell_assets` の引数から届くので直さない | 前提が崩れるので、実装の順を入れ替えるのを第一とする。それでも先に実装するなら、`LoopRuntime` に名指し用の集合を 1 つ持たせ、起動は `text_routing.surface_ids`、`Replace` は `fallback.surface_ids` の写しを入れる。同 spec は着地のときにそれを消し、`resolver.fallback()` に替える。決め 4 の理由の文と、決め 5 の「名指しの既定の面は今の `text_routing()` の集合のまま」も直す |
| `composite-shell` | 同 spec の `SerikoReplace` の欄と `NamingDefaults` の作り直しを使う。読み手の引数と `ShellWorldSource` の欄、集合の引き方だけを足す | `naming_defaults()` と `split` の式を `candidates_in` に替え、`char*.surface.alias` のスコープを `written` に足す。欄と入れ替えの口は足さない |
| `currentghost-property-others` | ⑴ `step_committed` が `finish_shell` を呼ぶ前に、`shell_source.default_surfaces` を `ShellPropsTable::set_defaults` へ渡す。`finish_shell` は最後に `OnShellChanged` を送るので、後で渡すと、SHIORI がそのイベントの中で前の値を読むことがある。⑵ `ShownSurfaces::send_replaced` に `naming: NamingDefaults` を足し、`SerikoReplace::Shell` の欄を写す。`naming_surface` の集合は、`send_replaced` が受ける新しい集合にする。⑶ 切り替えと読み直しの後のプロパティの値と、`OnShellChanged` を送った時点で新しい値であることをテストする（3.8）。8 節へ書く制限「差し替えの直後に初めて名指したスコープの `surface.num`」を外す | ⑴⑵⑶ と制限を書かないことを同 spec が行う。`on_scope_named` から取り出す `naming_surface` には `resolver.fallback().surface_ids` を渡す |
| `ghost-material-metadata`（`crate-tangle-owners` が `shell_facts.rs` を `areka-runtime` へ移し、作り手を `pub` にすると決めた） | `swap_default_surfaces` の中身を `read_default_surfaces(持ち主のゴーストの値か空, シェルの値)` に替え、`DefaultSurfaces` に足された作り手を消す。置き場はその時の場所のままにする。着ていないシェルの記録も出てよいかをここで決める | 同じ包みを作り、作り手は足さない |
| `config-parse-diagnostics` | 登録 `%.seriko.defaultsurface` を `(Ghost, Shell)` へ広げ、引数を `&Descript<Ghost>`・`&Descript<Shell>` にする | 最初から `(Ghost, Shell)` で登録する |
| `balloon-canon-residue` | 決め方は重ならないが、同じファイルを触る。`areka-placement/src/lib.rs`・`areka-runtime/src/lib.rs`・`frame/switch.rs`・`areka-seriko/src/actor.rs` の行数を確かめる。§8 の 171 行は同 spec の持ち物なので触らない | 同左を同 spec が確かめる |
| `shell-companion-balloon` | 後始末が `frame/switch_finish.rs` へ移っている。`split` は `switch.rs` に残るので、直す所は変わらない。対応表 383 行の定義点と、上の表の行番号を合わせる | 動かすだけの移しをする。383 行には、同 spec が足す段の失敗を書き足す |
| `ukadoc-catalog-refresh` | シェルの項目へ移った台帳の行を直し、ソースの `// ukadoc:` もその行の id に合う URL にする | 移し替えの表が、ソースの URL と台帳の行を一緒に移す。この spec は `// ukadoc:` の 3 行（16〜18 行目）に触らない |

`crate-tangle-src-folders` が先に着地していれば、この文書のファイルの道は、同 spec の対応表 `moved-files.tsv` で読み替える。着地した順は、実装の前の `/kiro-validate-design shell-descript-default-surface` で確かめる。

## 文書

### `doc/compat-architecture.md` §8

| 行 | 直す中身 |
|---|---|
| 459（既定の面が指す面がシェルに無いとき） | 既定の面は、シェルの `descript.txt` → ゴーストの `descript.txt` → 組み込みの順に決まると書く。ukadoc の「シェル側に書かれていればシェル側が優先され、書かれていなければゴースト側の値が使われる。」を、`https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#sakura.seriko.defaultsurface` を付けて引く。シェルの値が指す面が無いときも、ゴーストの値は試さず組み込みの面へ落とす。完了 `descript-window-keys` の要件 1.6・1.7 を、ukadoc の書き方が変わったので改めたと書く。シェルに値を書いたゴーストでは、起動の位置が前の版と変わりうることも書く。定義点に `read_default_surfaces` を足し、出どころに `shell-descript-default-surface` を足す |
| 463（読めない値） | 既定の面の側を「その鍵を書かれていないものとして次の鍵へ進む（シェルの正典の綴り → シェルの別名 → ゴーストの正典の綴り → ゴーストの別名 → 組み込み）」に替える。記録は読めない鍵ごとに 1 件で、欄 `source` がファイルを示す。定義点の `insert_readable` を `read_default_surface` に替える。動かせない指定の側は変えない |
| 383（切替の途中で失敗したとき） | 失敗を 2 つに分ける。差し替えを頼む前（`stage=build`・取りやめ）は、元のまま続ける。頼んだ後（`stage=attach`）は戻す道が無いと書き、「差し替えを頼んだ後の失敗」の表を要約する。新しくなる物は、別名・着せ替え・動く絵の表・名指しと `\s` の既定の面・置き換えの届いた窓の絵。元のまま残る物は、文字の層の箱・カーソル・位置の材料・窓を足す材料・今のシェルの記録。イベントと記憶が 0 件であることは残す。失敗の後に名指しした 3 人目以降の絵が出ない場合について、起きる条件（結線の誤りか異常終了で、選んだ番号が元のシェルに無いとき）・見え方（窓は在るが空で、`error!` が 1 件残る）・元に戻る方法（元のシェルに在る面の `\s`、または次の切り替えか読み直しの成功）を書く。バルーンの分も 1 文で書く |

`seriko-missing-surface-default` が 459 行の次に足す行は、「既定の面の並び」を引くだけなので直さない。完了した `descript-window-keys` の文書は書き換えない（要件 4.7）。

### 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml`

`ukadoc:descript_ghost:` の `sakura.`（3464 行）・`kero.`（3075 行）・`char_2a.`（2724 行）の `seriko.defaultsurface_2c_6570_5024:1` の `note` を直す。`status` は変えない。

- 「シェルの descript からは読まない」（`sakura.` と `kero.`）を消し、シェル・ゴーストの順に読むと書く。`char_2a.` にも同じ文を足す。
- 読めないときの説明（3 行とも）を、次の鍵へ進み、どれも読めなければ組み込みの面を使うと直す。
- 起動・切り替えのほかに、シェルの切り替えの後に足す窓と名指しも同じ値を使うと書く。
- 先に着地した spec が書き足した文は残す。

`owner` と `roadmap-draft.md` の `owner_count` の登記は、文書だけのウェーブの約束のとおり、実装を始めるときに行う。台帳を直したら `cargo test -p ukadoc-survey` を回す。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| 値が読めない | 次の鍵へ進む | `warn!(descript_value_unreadable)`。鍵ごとに 1 件 |
| 既定の面がシェルに無い | 組み込みの面へ落とす（今と同じ） | `default_surface_missing`・`shell_switch_surface_fell_back`（今と同じ） |
| 名指しの候補がどれも無い | 面を出さない（今と同じ） | 今の `warn!` |
| 頼んだ後の失敗 | 「差し替えを頼んだ後の失敗」の表のとおり。途中に名指しされた窓の後始末だけを行う | 今の `error!(skin_switch_failed, stage=attach)`。選んだ面が元のシェルに無ければ、表示の層の `error!` が 1 件 |

## Testing Strategy

どれも実際の時刻を使わない。4.1 は画面も使わない。`scope_default_surface_tests.rs` は、今の `scope_delta_tests.rs` と同じ GPU つきの足場で動くが、画面の絵を読まない。

### `descript_window_keys_default_surface_tests.rs`（純関数と記録の捕捉）

- `each_source_combination_decides_every_scope`: シェルだけ・ゴーストだけ・両方・どちらも無いの 4 通りを、スコープ 0・1・2 で表にして確かめる（1.1, 1.4, 1.8, 4.1）。
- `each_scope_is_decided_alone`: シェルに `sakura.` だけを書くと、相方とスコープ 2 はゴーストの値（1.2）。
- `a_shell_alias_beats_both_ghost_spellings`: シェルの `char0.`・`char1.` が、ゴーストの `sakura.`・`kero.` に勝つ（1.3）。
- `an_unreadable_key_falls_to_the_next_key`: 4 つの鍵を前から 1 つずつ読めない値（`abc`・空・`-1`・桁あふれ）に替え、次の鍵の値になること。全部読めなければ組み込みの面（1.5）。
- `every_unreadable_key_is_recorded_once`: 同じ綴りが両方のファイルで読めなければ 2 件で、`source` が違う。別の鍵の値が使われるときも残る。`scope`・`key`・`value` も見る（1.6, 4.1）。
- `a_shell_default_missing_from_the_shell_skips_the_ghost_value`: `initial_surface` と `candidates` に、ゴーストの番号が現れない（2.3）。

### 起動の準備（`placement_prepare_descript_keys_tests.rs`・58 行に足す）

- `prepare_measures_with_the_shell_default_surface`: ゴーストの相方が 10、シェルの相方が 0 のとき、準備の結果の相方の窓が面 0 の大きさで、面 0 の大きさで解いた位置に在る（2.1, 2.2）。

### 最上位の `shell\` のシェル（`areka-session/src/shared_shell_boot_tests.rs`・495 行に足す）

- `a_top_shell_without_defaults_uses_the_worn_ghosts_values`: 最上位のシェルで準備した `default_surfaces` が、着ているゴーストの値になる（1.7）。

### `switch_assets_default_surface_tests.rs`（検体の写しと `build_swap`）

- `switching_back_and_forth_decides_from_each_shell`: `emo2` に既定の面の違うシェルを 1 つ足し、A → B → A と作る。戻り先の候補・最初の面・`natives` の大きさ・`shell_source.default_surfaces` が、毎回そのシェルの値になる（3.1, 4.2）。
- `rebuilding_after_a_rewrite_uses_the_new_value`: シェルとゴーストの `descript.txt` をそれぞれ書き換えて作り直すと、新しい値になる（3.5）。

### `actor_scope_replace_tests.rs`（`spawn_seriko` と記録する出力）

- `naming_right_after_a_replace_uses_the_new_candidates_and_ids`: `TextRoutingApplied` を送らずに名指しする。新しいシェルにだけ在る候補が出る。古い候補か古い集合を使うと別の番号になる値で組む（3.3）。
- `without_the_finish_notice_naming_and_missing_surfaces_agree`: 知らせが届かないまま、名指しと無い面の `\s` が同じ新しい既定の面になる（3.7）。
- `replacing_back_restores_the_first_candidates`: 元のシェルの材料でもう 1 度差し替えると、元の番号に戻る（4.2）。
- `a_shown_surface_present_in_the_new_shell_is_kept`: 既定の面が変わっても、出ている面は変わらず、名指しでも選び直さない（3.4）。

### `scope_default_surface_tests.rs`（窓の側と seriko の側を 1 本で）

- `the_added_window_and_the_named_surface_change_together`: `emo2` の写しに、`char2.seriko.defaultsurface` の違うシェル A・B を作る。`build_swap` → `split` の答えのうち、依頼は席の seriko へ、後始末の残りは差し替えの相へ渡す。スコープ 2 の名指しで出た番号と、組み立ての依頼が運ぶ `shell.default_surfaces.surface(2)` が、B へ替えた後はどちらも B の値、A へ戻した後はどちらも A の値になる（2.1, 3.2, 4.2）。1 回ごとに、荷物にスコープ 2 を入れずに忘れさせ、選び直させる。
- `a_cancelled_switch_keeps_both`: 待ちの段で資産づくりの失敗と利用者の中断を起こし、続く名指しの番号と依頼の材料が前のシェルのままになる（3.6）。
- `a_failed_replacement_moves_only_the_seriko_side`: 頼んだ後の返信を失敗させる。名指しの番号は新しいシェル、依頼の材料は元のシェルになる（3.7 と対応表 383 行の根拠）。

- `a_scope_named_while_committed_gets_the_new_surface_on_its_new_window`: `Committed` の間にスコープ 2 を名指しし、後始末の後の作成待ちが、新しい番号の指令を持つ（3.3）。
- `a_failed_replacement_still_finishes_the_scope_named_meanwhile`: `Committed` の間に名指しし、返信を失敗させる。窓が元の材料で頼まれ、預かった指令が作成待ちに在る。選んだ番号が元のシェルに在れば出て、無ければ `error!` が 1 件残ることを、`Rig::deliver_real` で届けて見る（3.3, 3.7, 4.6 の根拠）。
- `the_added_window_is_measured_with_the_new_default`: 今の `Rig::deliver_real` で組み立ての結果を届け、足した窓の大きさが新しいシェルの既定の面の大きさになる（3.2, 4.2）。

往復のテストは、1 回ごとに作成待ちを届けるか取り消す。残したまま次へ進むと、`ensure_scope` が早く戻り、2 回目の依頼が出ない。

### ゴーストの読み直し（`areka/src/runtime_tests/frame_attach_carry_tests.rs` に足す）

- `a_reload_falls_back_to_the_shell_default`: シェルにだけ値を書いた資産を装着の相に通す。前の面が無いときの戻り先が、シェルの値の番号になる（2.1）。

要件 2.4 は動きを変えないので、今のテストが通ることで確かめる。要件 2.5 は、値を席ごとの結線と seriko だけが持ち、共有の置き場が無いことで満たす。専用のテストは足さない。要件 4.3 は、「直すファイル（今のテスト）」の期待を変えずに通ることで確かめる。

### 回すコマンド（Windows）

`cargo test -p areka-placement -p areka-seriko -p areka-runtime -p areka-session -p areka -p ukadoc-survey` と `cargo check --workspace --all-targets`。

## Windows で確かめる事

タスクの先頭に置く。4 を先に行い、1〜3 は開発者の許しを取ってから測る。許しが出なければ仮の答えで進める。

| # | 確かめる事 | 仮の答え | 外れたら直す所 | 骨組みへの影響 |
|---|---|---|---|---|
| 1 | シェルの値が読めない（`abc`・空・`-1`）とき、SSP はどの値を使うか | 次の鍵の値（ゴーストに書いてあればその値） | `read_default_surfaces` の決め方。要件 1.5 とその節のテスト、§8 の 463 行 | 無い |
| 2 | シェルの `char0.` とゴーストの `sakura.` が両方在るとき、どちらが勝つか | シェルの `char0.` | `read_default_surfaces` の見る順。要件 1.3 とそのテスト | 無い |
| 3 | シェルの値が無い面を指すとき、読み直しの後に出るのはゴーストの値の面か、面 0 か | 面 0。違っても直すとは限らない。違ったら、実装を先へ進める前に開発者に示して決める | 直すなら、`DefaultSurfaces` が 1 つの番号でなく並びを持つ形にする。`fallback_candidates` と、番号 1 つから並びを組み直す `frame/attach.rs:298` も直す。`ScopeAssets.initial_surface_id` では足りなくなる | 窓と seriko へ運ぶ道は変わらない。値の型と、並びを受けるテストが変わる |
| 4 | 変える前の、上のコマンドの結果 | 全部通る | 赤が在れば名前を控え、この spec の赤と分ける | 無い |

測り方は要件の「まだ確かめていない事」のとおり。SSP の環境に置いた写しの `descript.txt` を書き換え、1 と 2 は `currentghost.scope(0).seriko.defaultsurface` を、3 は読み直しの後の `currentghost.scope(0).surface.num` も読む。

## Open Questions / Risks

- **着地の順**: `seriko-missing-surface-default` の前に実装すると、名指しの集合の持ち方が仮の形になる。`seriko-missing-surface-default` を先に実装すると決めた（2026-12-23 の設計の話し合い）。
- **頼んだ後の失敗の後の名指し**: 窓は元のシェル、番号は新しいシェルになり、絵が出ないことがある。要件 3.7 が決めた範囲の結果で、対応表に書いて閉じる。戻す道を作るには、`commit` の前の定義を seriko と UI の両方で控える必要があり、起きる条件のまれさに合わない（2026-12-23 の設計の話し合いで承認）。
- **頼む直前の名指し**: seriko が `Replace` の前に選んだ面の指令が、`commit` の後に UI へ届くと、前のシェルの番号のまま新しい窓へ当たる。頼む前の名指しなので要件 3.3 の外で、今も同じ作りである。1 フレームの中の短い間だけなので、制限として残す。
- **窓が増える**: シェルに `char2.seriko.defaultsurface` だけを書いても 3 人目の窓が作られる。`declared_scopes` の今の決まりで、この spec は変えない。
