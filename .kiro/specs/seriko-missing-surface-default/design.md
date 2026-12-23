# Design Document: seriko-missing-surface-default

> 2026-12-23・`main` 23fc674 のソースを読んで書いた。Linux のセッションなので、ビルドもテストも回していない。確かめていない事は「Windows で確かめる事」に集めた。

## Overview

**Purpose**: 台本の `\s` が今のシェルに無い面を指したとき、ゴーストの作者に、ukadoc のとおり既定の面を出す。

**Users**: 面の番号を書き違えたゴーストの作者と、そのゴーストを使う利用者。

**Impact**: 今は seriko が無い番号を「今の面」として覚え、動く絵を止め、表示の層が合成に失敗する。この設計の後は、seriko が番号を解いた直後に代わりの面を選び、その番号だけを状態・表示・字の行き先へ流す。どの既定の面もシェルに無ければ、何も変えずに記録だけを残す。

### Goals

- 無い面の `\s` に対して、descript の既定の面、組み込みの既定の面の順で、シェルに在る最初の面を出す（要件 1）。
- 並びのどれも無いときは、今の面・動く絵・字の行き先を変えない（要件 2）。
- 警告は `\s` ごとに 1 件にする。strict と `check_script` は、条件と種類を変えずに文面だけを替える（要件 4）。

### Non-Goals

- `\s[-1]`、別名と面の名前を引く順、`\b`、アニメーションの定義の中の無い面。
- 起動の窓の大きさの測りと、読み直し・シェルの切り替えの戻り先。
- シェルの descript の `*.seriko.defaultsurface`（`shell-descript-default-surface` が扱う）。
- プロパティ `surface.num`・`seriko.defaultsurface`。

## Boundary Commitments

### This Spec Owns

- 無い面の `\s` に対する答え（そのまま・代わりの面・どれも無い）と、それを選ぶ関数 `SurfaceResolver::substitute`。
- 選ぶための材料を、起動・シェルの切り替え・文字の層の 3 か所へ配る道。
- 警告 2 種と、`SurfaceAbsent` の文面 `MSG_SURFACE_ABSENT`。

### Out of Boundary

- 既定の面の値と並びの定義（`areka-placement` の `DefaultSurfaces`）。読むだけで変えない。
- シェルを切り替えたときに、今の面の戻り先を選ぶ処理（`fall_back_shell_surfaces`・`fall_back_text_surfaces`・`rebase_talk_boxes`・文字の層の `fall_back_surfaces`）。
- strict を知らせる条件（`surface_missing`・`judge`）。まだ組み立てていないスコープを診ないことも変えない。
- `Replace` から `TextRoutingApplied` までの間の、字の行き先の食い違い（「切り替えの途中」に書く）。

### Allowed Dependencies

- `areka-runtime` → `areka-seriko`・`areka-placement`・`areka-emo-text`。今と同じ向きで、クレートも依存も増やさない。
- `areka-seriko` は `areka-placement` に依存しない。並びは `areka-runtime` が `u32` の列に直して渡す。
- `areka-emo-text` は seriko の型を名指ししない。今と同じく閉包で受ける。
- `areka-seriko` の中では、`resolve.rs` が `shell_fallback.rs` の `decide` を呼ぶ。逆向きには呼ばない。

### Revalidation Triggers

- `ShellSurfaceFallback` に欄 `others` が増え、`NamingDefaults` と `SerikoLoopConfig::naming_defaults` が無くなる。`SerikoLoopConfig` を欄ごとに組む spec（`seriko-script-triggers` など）は、欄を 1 行消す。
- `ShellBoxAssets` に欄 `other_candidates` が増える。
- `shell-descript-default-surface` は、`ShellBoxAssets` を組む所で並びの元を替えれば、`\s`・名指し・切り替えの戻り先の全部に効く。
- `composite-shell` がスコープごとに違う面の集合を作るなら、`ShellSurfaceFallback::surface_ids` をスコープ単位にする。
- `currentghost-property-others` は、`surface.num` に代わりの面の番号を返す。書き込みは `CueCommand::ShowSurface` を送れば `\s` と同じ扱いになる。

## Architecture

### Existing Architecture Analysis

- seriko（専用のスレッド）と文字の層（UI のスレッド）は、同じ合図を別々に受け、それぞれ `SurfaceResolver` で番号を解く。
- 面の番号の集合と戻り先の並びは、`ShellBoxAssets` が起動でもシェルの切り替えでも 1 つに持つ。文字の層へは両方が届くが、seriko へは、起動のときに並びが届かない。
- 選び方 `decide`（在れば `Keep`、無ければ候補の最初、どれも無ければ `Hide`）は `shell_fallback.rs` に在る。
- 名指しの既定の面は、別の材料 `NamingDefaults` を使う。これはスコープ 0 が書かれていないとき `others`（10）を返すので、`\s` にそのまま使うと本体側に 10 が出る。

### Architecture Pattern & Boundary Map

選んだ形は、research.md 5 章の案 B である。ソースを読み直し、次の 3 点を確かめた。

- `SurfaceResolver` は `handle_message`・`observe_cue`・文字の層の閉包へもう渡っている。`handle_message` の引数は増えない。
- `SerikoReplace::Shell` の `resolver` は、`Replace` を受けた時点で入れ替わる。材料も一緒に替わるので、要件 1.7 を満たす。
- 材料の型は、新しく作らずに `ShellSurfaceFallback` を使える。足りないのは、載っていないスコープの並びだけである。

```mermaid
graph TB
    DS[DefaultSurfaces areka-placement] --> SBA[ShellBoxAssets areka-runtime]
    World[EmoWorld surface_ids alias_snapshot] --> SBA
    SBA -->|surface_resolver| Boot[spawn_seriko]
    SBA -->|surface_resolver| Rep[SerikoReplace Shell]
    SBA -->|hand_to| Txt[text layer closure]
    Boot --> Sub[SurfaceResolver substitute]
    Rep --> Sub
    Txt --> Sub
    Sub --> Dec[shell_fallback decide]
```

**選ぶ所は `substitute` の 1 つだけにする。** 使うのは、seriko の面の腕、seriko の字の列（`observe_talk_cue`）、文字の層の閉包（`resolve_for_text`）の 3 か所である。答えは「スコープ・解いた番号・シェルの材料」だけで決まり、今の面にも届いた順にも依らないので、2 つのスレッドの間で知らせ合わない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 表情 | `areka-seriko` | 代わりの面を選び、記録する | 新しい依存なし |
| 結線 | `areka-runtime` | 材料を組んで配る | 同上 |
| 文面 | `areka-sakura` の `strict` | `SurfaceAbsent` の文面 | 同上 |

### 設計の決定

research.md 8 章の 10 件に、番号の順で答える。

| # | 決めた事 | 理由 |
|---|---|---|
| 1 選ぶ所 | 案 B。`SurfaceResolver::substitute` の 1 つ | 引数も設定の欄も増えず、材料が解決器と一緒に入れ替わる。案 A は選ぶ所が 4 つに分かれ、案 C は 40 ファイルを越えて直す |
| 2 別名 | 代わりの面に通さない。`substitute` は並びの番号をそのまま返す | 要件の裁定 7。読み直し・切り替え・名指しの既定の面と同じ絵になる |
| 3 空の集合 | 「材料なし」と読み、今と同じに番号をそのまま出す | `fall_back_shell_surfaces`・`fallback_outcome` と同じ読み方。空を「どの面も無い」と読むと、材料を渡さない既存のテストが一斉に壊れる。面を 1 つも持たないシェルもここに入るが、出せる面が無いので表示は変わらない（記録は今と同じ合成の失敗になる） |
| 4 並びの渡し方 | スコープごとの並びと、載っていないスコープの並びを `ShellSurfaceFallback` 1 つにまとめ、`NamingDefaults` をなくす | 同じ値を 2 つの型で持つと食い違う。スコープ 0 と 1 は、組む側（`candidates_by_scope`）が必ず載せる。だから本体側に `others` の 10 は出ない |
| 5 判定の集合 | 解決器が持つ集合。`Replace` で替わる。名指しの既定の面も同じ物を使う | 今の `text_routing()` の集合は `TextRoutingApplied` まで古い。その間は新しい別名と古い集合を混ぜて使うことになる |
| 6 切り替えの途中の字 | 直さない。字の側は今と同じく `text_routing().surface_ids` で絞る | 「切り替えの途中」に書く |
| 7 `ShowSurface{id}` | `\s` と同じく `substitute` を通す | 今の送り手（読み直しの出し直し）は在る面しか送らないので動きは変わらない。`surface.num` の書き込みが同じ扱いを要る |
| 8 警告の形 | 事象 `surface_missing_fell_back`（`scope`・`missing`・`to`）と `surface_missing_kept`（`scope`・`missing`・`tried`）。書かれた鍵は載せない | 欄の名前は `shell_switch_surface_fell_back`・`shell_switch_surface_hidden` と同じにし、事象の名前で切り替えと見分ける。鍵の綴りは strict の記録が持ち、`ShowSurface` には鍵が無い |
| 9 文面 | `no such surface in the current shell; playback shows the default surface if the shell has it` | 「何が起きているか; 再生でどうなるか」の形を守り、`:` を含まない。並びのどれも無いときにも正しい |
| 10 表の割り方 | 範囲外の数 `\s[-2]` を 6 行目から 7 行目へ移し、17 行を保つ | 文面が分かれる境と行の境が合う。後ろの番号が変わらないので、`case_of` は 6 と 7 を足すだけで済む |

### 切り替えの途中

`Replace` を受けてから `TextRoutingApplied` が届くまでの数フレーム、seriko の解決器は新しいシェル、文字の層の閉包は古いシェルの材料を持つ。この間に `\s` が届いたときの扱いは次のとおり。

| 書かれた番号 | seriko が出す面 | seriko の字の列 | 文字の層 | 知らせが届いた後 |
|---|---|---|---|---|
| 両方に在る | その面 | その面 | その面 | 合う |
| 古いシェルにだけ在る | 新しいシェルの代わりの面 | 同左（古い集合に在れば） | その面 | 文字の層が同じ代わりの面へ替える。その面が古い集合にも在れば合い、無ければ次の `\s` まで合わないことがある |
| 新しいシェルにだけ在る | その面 | 変えない | 古いシェルの代わりの面 | 次の `\s` まで合わないことがある |
| どちらにも無い | 新しいシェルの代わりの面 | 同左（古い集合に在れば） | 古いシェルの代わりの面 | descript の面が片方にだけ在ると、次の `\s` まで合わないことがある |

- **面**: いつも新しいシェルで決まる。要件 1.7 の「切り替えた後」は、seriko が `Replace` を受けた時点とする。
- **字**: 食い違いは前からあり、箱を持つシェルだけで起きる。ただし 3 行目は形が変わる。今は字の列も文字の層も「変えない」でそろうが、この設計の後は文字の層だけが古いシェルの代わりの面を採る。影響は、次の `\s` までの字の箱と口の動き（`talk`）に限られる。
- **直さない理由**: 切り替えは台詞の切れ目を待ってから始まるので、この間に `\s` が届くことは少ない。直すには字の側の解決器を別に持ち、`handle_message` の引数を増やすことになり、効果に対して差分が大きい。

## File Structure Plan

### 新しいファイル

```
crates/areka-seriko/src/
├── resolve_substitute_tests.rs     # substitute の純粋なテスト
└── actor_missing_surface_tests.rs  # \s の腕のテスト（ActorRig と spawn_seriko）
```

### 直すファイル（本番のコード）

かっこの数は今の行数。どのファイルも 1,000 行を越えない。

- `crates/areka-seriko/src/shell_fallback.rs`（63）: `ShellSurfaceFallback` に欄 `others` とメソッド `candidates_of` を足す。モジュールの説明に `\s` と名指しの使い道を足す。
- `crates/areka-seriko/src/resolve.rs`（433）: `SurfaceAnswer`・`with_fallback`・`fallback`・`substitute` を足す。モジュールの説明に、面の有無で代わりを選ぶことを足す。
- `crates/areka-seriko/src/actor.rs`（791）: 面の腕に `substitute` を入れる。名指しの腕へ `resolver` を渡す。`NamingDefaults` の再公開を消す。新しいテストのモジュールを足す。
- `crates/areka-seriko/src/actor_shell_arm.rs`（156）: 警告 2 種の関数を足す。
- `crates/areka-seriko/src/actor_scope.rs`（177）: `NamingDefaults` を消し、`on_scope_named` が解決器の材料を読む。
- `crates/areka-seriko/src/looper_trigger.rs`（387）: `observe_talk_cue` の `Emote`・`ShowSurface` の腕に `substitute` を挟む。
- `crates/areka-seriko/src/looper.rs`（933）・`looper_stage.rs`（243）・`settle.rs`・`lib.rs`: `naming_defaults` の欄・読み口・再公開を消す。`lib.rs` は `SurfaceAnswer` を公開する。`looper.rs` は行が減る。
- `crates/areka-runtime/src/shell_box_assets.rs`（149）: 欄 `other_candidates`、`surface_fallback`、`surface_resolver`、`candidates_by_scope` を足す。`hand_to` と `resolve_for_text` を直す。
- `crates/areka-runtime/src/assets.rs`（702）: `ShellBoxAssets` を新しい関数で組み、解決器を `boxes.surface_resolver()` から作る。
- `crates/areka-runtime/src/lib.rs`（787）: 関数 `naming_defaults` と欄の代入、import を消す。
- `crates/areka-runtime/src/frame/switch.rs`（937）: `fallback` を `assets.boxes.surface_fallback()` で作る。行は減る。
- `crates/areka-emo-text/src/actor.rs`（888）: `SurfaceKeyResolver` の doc コメントだけを直す（無い番号は、代わりの面が在ればその番号を返す）。
- `crates/areka-sakura/src/strict.rs`（250）: 定数 `MSG_SURFACE_ABSENT` を足し、`message()` の腕を分ける。

### 直すファイル（文書）

- `doc/ssp-mcp/areka-tools.md`・`doc/COMPAT_ARCHITECTURE.md`・`doc/ukadoc-coverage/ledger/assets.toml`・`doc/ukadoc-coverage/ledger/sakura-script.toml`。中身は「文書」の節に書く。

### 触らないファイル

- `crates/areka-seriko/src/state.rs`・`actor_sink.rs`・`skin_facts.rs`、`crates/areka-emo-text/src/lookahead.rs`・`state_route.rs`、`crates/areka/src/mcp/check_script_judge.rs`。

## System Flows

seriko が `\s` を受けたときの順:

```mermaid
flowchart TD
    A[observe_cue] --> B[resolver resolve]
    B -->|Unresolved| E[error log and return]
    B -->|Show or Hide| C[resolver substitute]
    C -->|Absent| W[warn surface_missing_kept and return]
    C -->|FellBack| F[warn surface_missing_fell_back]
    C -->|AsIs| N[note_text_surface]
    F --> N
    N --> S[show_shell]
```

- **`Absent` の戻りは、`note_text_surface`・`catch_up`・`leaving`・`apply`・`on_surface_shown`・`on_surface_changed`・`refresh` のどれよりも前に置く。** これより後で戻ると、動く絵が進んだ指令を捨てたり、字の控えが替わったりする。`\b` の `refuse_missing_balloon` も `catch_up` の前で戻っている。
- 先頭の `observe_cue` だけは、この戻りより前に走る。`Absent` は字の側で `Unresolved` になり、`follow_surface` は行き先を変えずに戻る。今の無い面と同じ道なので、`talk` の引き金の数えも動かない。
- `FellBack` の後は、台本が `to` の面に決めた `\s` と同じ関数を同じ順で通る。すでに `to` が出ていれば、`apply` は `Unchanged` を返し、同じ面を書いた `\s` と同じになる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 代わりの面を出す | seriko の面の腕・`SurfaceResolver` | `substitute` → `FellBack` | `\s` の順 |
| 1.2 | スコープごとの並びから選ぶ | `ShellSurfaceFallback`・`ShellBoxAssets` | `candidates_of`・`candidates_by_scope` | — |
| 1.3 | descript の面が無ければ組み込みの面 | `decide` | 並びの前から試す | — |
| 1.4 | 動く絵・着せ替え・字を同じに扱う。別名は通さない | 面の腕・`observe_talk_cue`・`resolve_for_text` | `SurfaceAnswer::target` | `FellBack` の後 |
| 1.5 | 切り替えと読み直しは代わりの面を使う | `ScopeStates::apply`（変えない） | `apply(Show(to))` が `to` を覚える。読み直しは表示の層が出している番号を採る（`capture_for_reload`）ので、無い番号の `Show` を出さないこと（4.4 のテスト）と今の `shell_carry_tests.rs` で足りる | — |
| 1.6 | 隠れた・未表示のスコープにも出す | 面の腕 | `apply` は隠れた・未知のスコープで `Changed` | `FellBack` の後 |
| 1.7 | 切り替えの後は新しいシェルで決める | `SerikoReplace::Shell::resolver` | `surface_resolver` | 「切り替えの途中」 |
| 2.1 | どれも無ければ今の面と動く絵を保つ | 面の腕 | `Absent` で戻る | `Absent` の戻り |
| 2.2 | 隠れた・未表示なら出さない | 同上 | 同上 | 同上 |
| 2.3 | 字の行き先と続きの再生 | 面の腕・`observe_talk_cue`・`resolve_for_text` | `target()` が `Unresolved`・`ControlFlow::Continue` | 同上 |
| 3.1 | 在る面は今と同じ | `substitute` | `AsIs(Show)` | — |
| 3.2 | 解けない名前・範囲外は今と同じ | 面の腕 | `resolve` の `Unresolved` を先に除く | `error` の戻り |
| 3.3 | 別名から決まった無い番号 | 面の腕 | `resolve` の後に `substitute` | `\s` の順 |
| 3.4 | `\s[-1]` は隠す | `substitute` | `AsIs(Hide)` | — |
| 4.1 | 代わりの面の警告 | `log_surface_fell_back` | `surface_missing_fell_back` | — |
| 4.2 | どれも無い警告 | `log_surface_absent` | `surface_missing_kept` | — |
| 4.3 | `\s` ごとに 1 件 | 面の腕 | `apply` の答えに依らず、選んだ直後に記録する | — |
| 4.4 | 合成の失敗を重ねない | 面の腕 | 無い番号の `Show` を出さない | — |
| 4.5 | strict と `check_script` の条件と種類 | `judge`・`surface_missing`（変えない） | `kind()` は `missing_surface` のまま | — |
| 4.6 | 文面 | `strict.rs` | `MSG_SURFACE_ABSENT`・`MSG_MISSING_SURFACE` | — |
| 5.1 | 決定論のテスト | 「Testing Strategy」 | `ActorRig`・純関数 | — |
| 5.2 | 対応表 §8 | `COMPAT_ARCHITECTURE.md` | 1 行 | — |
| 5.3 | 網羅台帳 | `ledger/*.toml` の 4 行 | `note` | — |
| 5.4 | MCP の道具の説明 | `areka-tools.md` | 例 2 つ・表 4 つ | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| `ShellSurfaceFallback` | seriko | 面の集合とスコープごとの並び | 1.2, 1.3 | — | State |
| `SurfaceResolver::substitute` | seriko | 代わりの面を選ぶ唯一の関数 | 1.1–1.4, 2.1–2.3, 3.1–3.4 | `decide` (P0) | Service |
| 面の腕と字の列 | seriko | 答えを状態・表示・字・記録へ当てる | 1.1, 1.4–1.7, 2, 4.1–4.4 | `substitute` (P0) | — |
| 名指しの腕 | seriko | 名指しの既定の面の材料を寄せる | 1.2 | `ShellSurfaceFallback` (P0) | — |
| `ShellBoxAssets` | runtime | 材料を組んで 3 か所へ配る | 1.2, 1.4, 1.7 | `DefaultSurfaces` (P0) | Service |
| `DetectionPoint::message` | sakura | 文面 | 4.5, 4.6 | — | — |

### 表情の層（`areka-seriko`）

#### ShellSurfaceFallback（`shell_fallback.rs`）

```rust
#[derive(Debug, Clone, Default)]
pub struct ShellSurfaceFallback {
    pub surface_ids: BTreeSet<u32>,
    pub candidates: BTreeMap<ActorKey, Vec<u32>>,
    /// `candidates` に載っていないスコープの並び（`\s` と名指しだけが使う）。
    pub others: Vec<u32>,
}

impl ShellSurfaceFallback {
    /// `scope` の既定の面の並び（載っていなければ `others`）。
    pub fn candidates_of(&self, scope: &ActorKey) -> &[u32];
}
```

- 不変条件: 本番で組んだ値は、`candidates` にスコープ 0 と 1 を必ず持つ。`others` が当たるのはスコープ 2 以降だけになる。
- `state.rs` と `rebase_talk_boxes` は今のまま `candidates` を引く。切り替えで残すスコープは必ず `candidates` に載るので、`others` は要らない。

#### SurfaceResolver（`resolve.rs`）

```rust
#[derive(Clone)]
pub struct SurfaceResolver {
    keys: SurfaceKeys,
    fallback: ShellSurfaceFallback, // new・from_keys では既定値（材料なし）
}

/// 解いた面を今のシェルに照らした答え。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceAnswer {
    /// 解いた答えのまま（在る面・非表示・解けない・材料なし）。
    AsIs(SurfaceTarget),
    /// 面 `missing` が無く、既定の面 `to` を代わりに出す。
    FellBack { missing: u32, to: u32 },
    /// 面 `missing` も、試した既定の面 `tried` も無い。
    Absent { missing: u32, tried: Vec<u32> },
}

impl SurfaceAnswer {
    /// 実際に出す面（`FellBack` は `Show(to)`・`Absent` は `Unresolved`）。
    pub fn target(&self) -> SurfaceTarget;
}

impl SurfaceResolver {
    pub fn with_fallback(self, fallback: ShellSurfaceFallback) -> Self;
    pub fn fallback(&self) -> &ShellSurfaceFallback;
    pub fn substitute(&self, actor: &ActorKey, target: SurfaceTarget) -> SurfaceAnswer;
}
```

- `substitute` の順: `Show` 以外は `AsIs`。集合が空なら `AsIs`。残りは `decide(番号, candidates_of(actor), &surface_ids)` の `Keep` を `AsIs`、`FallBack(to)` を `FellBack`、`Hide` を `Absent` へ写す。
- `resolve` と `for_text` の意味は変えない。strict の判定（`SkinFacts`）は、材料なしの解決器で `resolve` だけを呼び続ける。
- 記録は出さない。同じ `\s` で 3 回呼ばれるので、ここで出すと件数が増える。

#### 面の腕（`actor.rs` の `dispatch_message`）

`Emote`・`ShowSurface` から番号を決める `match` の後に、次を入れる。

```rust
let target = match resolver.substitute(&cue.actor, target) {
    SurfaceAnswer::AsIs(target) => target,
    SurfaceAnswer::FellBack { missing, to } => {
        log_surface_fell_back(&cue.actor, missing, to);
        SurfaceTarget::Show(to)
    }
    SurfaceAnswer::Absent { missing, tried } => {
        log_surface_absent(&cue.actor, missing, &tried);
        return ControlFlow::Continue(());
    }
};
```

後ろの `note_text_surface`（`text_routing().surface_ids` で絞る）と `show_shell` は変えない。`spawn_seriko` の中の `Replace` の処理も変えない。

#### 字の列（`looper_trigger.rs` の `observe_talk_cue`）

2 つの腕を、どちらも `resolver.substitute(scope, 解いた答え).target().for_text(&routing.surface_ids)` にする。引数は変えない。

#### 記録（`actor_shell_arm.rs`）

```rust
pub(super) fn log_surface_fell_back(scope: &ActorKey, missing: u32, to: u32);
pub(super) fn log_surface_absent(scope: &ActorKey, missing: u32, tried: &[u32]);
```

| 関数 | 水準 | `event` | 欄 | 文 |
|---|---|---|---|---|
| `log_surface_fell_back` | `warn!` | `surface_missing_fell_back` | `scope`・`missing`・`to` | `` 今のシェルに無い面を `\s` で頼まれた——既定の面を代わりに出す `` |
| `log_surface_absent` | `warn!` | `surface_missing_kept` | `scope`・`missing`・`tried` | `` 今のシェルに無い面を `\s` で頼まれ、既定の面も無い——今の面のままにする `` |

#### 名指しの腕（`actor_scope.rs`）

```rust
pub(super) fn on_scope_named<O: SurfaceOutput>(
    resolver: &SurfaceResolver, // 足す
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    tokens: &[&str],
);
```

並びは `resolver.fallback().candidates_of(scope)`、集合は `resolver.fallback().surface_ids` から読む。出す面と記録は変わらない。変わるのは「切り替えの途中」だけで、そこでは古いシェルではなく新しいシェルの集合で選ぶ。呼び出し元は `dispatch_message` の 1 か所である。

### 結線（`areka-runtime`）

#### ShellBoxAssets（`shell_box_assets.rs`）

```rust
pub struct ShellBoxAssets {
    // 今の 6 つの欄に足す
    /// `fallback_candidates` に載っていないスコープの並び。
    pub other_candidates: Vec<u32>,
}

impl ShellBoxAssets {
    /// `\s`・名指し・シェルの切り替えで使う既定の面の材料。
    pub fn surface_fallback(&self) -> ShellSurfaceFallback;
    /// 別名の写しと既定の面の材料から解決器を組む。
    pub fn surface_resolver(&self) -> SurfaceResolver;
}

/// スコープ 0・1、`scopes`、descript に書かれたスコープの既定の面の並び。
pub(crate) fn candidates_by_scope(
    defaults: &DefaultSurfaces,
    scopes: &[u32],
) -> BTreeMap<ActorKey, Vec<u32>>;

pub(crate) fn resolve_for_text(
    resolver: &SurfaceResolver,
    actor: &ActorKey,
    surface: SurfaceRef<'_>,
) -> SurfaceKeyOutcome;
```

- `candidates_by_scope` は、どのスコープも `DefaultSurfaces::candidates` を呼ぶ。`other_candidates` は `DefaultSurfaces::unwritten_candidates(2)` を入れる。
- 今の `fallback_candidates` は組み立てたスコープだけを載せる。descript に書かれたスコープを足すのは、名指しが `NamingDefaults::written` から読んでいた値を失わないためである。切り替えの戻り先は、残すスコープでは変わらない。
- `resolve_for_text` は引数 `surface_ids` をなくし、解決器の集合を使う。中身は `substitute(...).target().for_text(&resolver.fallback().surface_ids)`。
- `hand_to` は、欄へ分ける前に `self.surface_resolver()` を呼ぶ。`SurfaceFallback`（文字の層の戻り先）の組み方は変えない。

#### 呼び出し元

| 場所 | 今 | この後 |
|---|---|---|
| `assets.rs` の `build_shell_assets_with_limits` | `SurfaceResolver::from_keys(aliases)`・`fallback_candidates` をその場で組む | `boxes.surface_resolver()`・`candidates_by_scope(default_surfaces, scopes)`・`other_candidates` |
| `lib.rs` の `wire_runtime` | `naming_defaults: naming_defaults(default_surfaces)` | 消す（`BootAssets::resolver` が材料を持つ） |
| `frame/switch.rs` の `split` | `ShellSurfaceFallback { .. }` をその場で組む | `assets.boxes.surface_fallback()`。`assets.resolver` は今のまま渡す。`Replace` は同じ材料を `resolver` と `fallback` の 2 つに載せるが、どちらも同じ `boxes` から作るので食い違わない |
| `shell_box_assets.rs` の `hand_to` | `from_keys(aliases)` と集合を閉包へ渡す | `surface_resolver()` だけを閉包へ渡す |

`lib.rs` の結線の後に残す `SurfaceResolver::new(BTreeMap::new())` は、誰も読まない置き物なので変えない。

### 文面（`areka-sakura` の `strict.rs`）

```rust
pub const MSG_SURFACE_ABSENT: &str =
    "no such surface in the current shell; playback shows the default surface if the shell has it";
```

`message()` は `SurfaceUnresolved => MSG_MISSING_SURFACE`、`SurfaceAbsent => MSG_SURFACE_ABSENT` に分ける。`MSG_MISSING_SURFACE` の文は変えない。`check_script` は `message()` を引くので、判定のコードは変えない。

## 文書

### `doc/ssp-mcp/areka-tools.md`

`strict_judges_tests.rs` が、印の間の表 3 つ（`diagnostic-kinds`・`diagnostic-rows`・`strict-points`）を読む。

| 場所（今の行） | 直し方 |
|---|---|
| 結果の例の JSON（80）・`get_log` の例（242） | `\s[99999]` の文面を `MSG_SURFACE_ABSENT` にする |
| `diagnostic-kinds`（95） | `missing_surface` を 2 行に分ける。場合「今のシェルに無い番号」は新しい文面、場合「解けない名前・範囲外の数」は今の文面。表は 12 行になる |
| `diagnostic-rows` の 6 行目（118） | 何を言うか「今のシェルに無い数の ID」、出る台本 `` `\s[99999]` ``、出ない台本は今のまま |
| 同 7 行目 | 何を言うか「今のシェルの別名の表に無い名前・範囲外の数」、出る台本 `` `\s[無い名前]`・`\s[-2]` ``、出ない台本「表に在る名前」は綴りを変えない（テストが字面で見分ける） |
| `strict-points` の `SurfaceUnresolved`・`SurfaceAbsent`（310・311） | 種類の欄に場合をかっこで足す。赤と緑の台本は変えない |
| 記録を書かない所の表（323 の近く） | seriko の `log_surface_fell_back`・`log_surface_absent` の行を足す。理由は「同じ ID の集まりで `SurfaceAbsent` が記録済み（まだ組み立てていないスコープは診ない）」。「合成失敗」の行に、面の無い `\s` は seriko が先に除くことを足す |

### `doc/COMPAT_ARCHITECTURE.md` §8

`descript-window-keys` の既定の面の行（459）の次に 1 行を足す。

- 項目: 台本の `\s` が今のシェルに無い面を指したとき（ukadoc と SSP 2.9 の動きが違う）。
- 裁量: 既定の面の並びでシェルに在る最初の面を、別名を通さずに出す。どれも無ければ今の面のままにする。名前が解けないとき・範囲外の数は変えない。`surface_missing_fell_back`・`surface_missing_kept` を残す。定義点は `SurfaceResolver::substitute`。
- 根拠: ukadoc「エラーメッセージの解消」の文の引用と、2026-10-23 の SSP 2.9 の測り（面は出ず、`surface.num` は `-1`）。違いはわざとである。

### 網羅台帳

`note` に「無い面の代わりに既定の面を出す」ことと `SurfaceResolver::substitute` を書き足す。`status` は変えない。

- `ledger/sakura-script.toml` の `ukadoc:list_sakura_script:_5cs_5bID_756a_53f7_5d:1`。「ログ: 出る（綴りが解けなかったときだけ消費側の記録）」は合わなくなるので、無い面の警告も出ると書き直す
- `ledger/assets.toml` の `ukadoc:descript_ghost:` の `sakura.`・`kero.`・`char_2a.seriko.defaultsurface_2c_6570_5024:1`

この文書だけのウェーブでは、`owner` の登記も含めて台帳を変えない。実装を始めるときに行う。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| 無い面・代わりが在る | 代わりの面を出す | `warn!` 1 件 |
| 無い面・並びのどれも無い | 何も変えずに続ける | `warn!` 1 件 |
| 解けない名前・範囲外の数 | 今と同じ | 今の `error!` 1 件 |
| 材料なし（面の集合が空） | 今と同じ | 今と同じ |

strict で送った台本では、これに strict の記録が 1 件加わる（条件は今と同じ）。どの場面でも panic せず、受信ループを続ける。

## Testing Strategy

どれも画面と実際の時刻を使わない。`ActorRig` には、解決器を差し替える `with_resolver(self, SurfaceResolver) -> Self` を足す（`actor_test_support.rs`）。

### 単体テスト

`crates/areka-seriko/src/resolve_substitute_tests.rs`（新規）:
- スコープ 0・1・2 のそれぞれで、descript の面が在る・無い（組み込みの面へ落ちる）・どれも無い（1.1–1.3, 2.1）。
- 並びに載っていないスコープ 2 は `others` を使う（1.2）。
- 在る面・`Hide`・`Unresolved` は `AsIs`（3.1, 3.2, 3.4）。集合が空なら無い番号も `AsIs`。
- 別名 `10,[2110]` を持つ相方の代わりの面は 10（1.4）。別名が無い番号に決まれば `FellBack`（3.3）。

`crates/areka-runtime/src/shell_box_assets_tests.rs`（足す）:
- 何も書かれていない `DefaultSurfaces` とスコープ `[]` で組んでも、スコープ 0 の並びは `[0]`、1 は `[10]`、名指しの 2 は `[10]`（1.2）。
- `char2.seriko.defaultsurface,30` で、組み立てていないスコープ 2 も `[30, 10]`（`wire_tests.rs` の今のテストをここへ移す）。
- `resolve_for_text` が、鍵でも `SurfaceRef::Id` でも代わりの面を返す。どれも無ければ `Unresolved`（1.4, 2.3）。

### 腕のテスト

`crates/areka-seriko/src/actor_missing_surface_tests.rs`（新規）:
- スコープ 0・1・2 の無い面の `\s` が代わりの面の `Show` を 1 件出し、ほかのスコープの面を変えない（1.1, 1.2）。隠れたスコープと、`\p[2]` の直後でまだ出ていないスコープでも出す（1.6）。
- 動く絵の表を持つ統括器 2 つに、片方へは無い番号、もう片方へは `ShowSurface{代わりの番号}` を送る。その後の刻みも含めて指令の列が同じになる。代わりの面がすでに出ている場合も比べる。`ActorRig::configured` で組み、先に着せ替え（`\![bind]`）を替えておき、`Show` の着せ替えの列も同じことを比べる（1.4）。
- 並びのどれも無いとき、無い番号を受けた統括器と受けない統括器で、その後の刻みの指令・今の面・字の控えが同じになる。次の `\s` は効く（2.1, 2.3）。隠れた・未表示のスコープは何も出さない（2.2）。
- 記録の件数と欄。同じ無い番号を 2 回送ると警告が 2 件残る。解けない名前と範囲外の数では今の `error!` だけが残る（3.2, 4.1–4.3）。
- 無い番号の `Show` を 1 件も出さない（4.4）。
- `spawn_seriko` で `Replace` の直後に、古いシェルにだけ在る番号の `\s` を送ると、新しいシェルの代わりの面が出る（1.7）。代わりの面を出した後の `Replace` は、`Rebased` に代わりの面を載せる（1.5）。

`crates/areka-seriko/src/looper_talk_route_tests.rs`（足す）:
- 無い番号の `\s` の後の字が、代わりの面の箱の数えに入る（1.4）。

### 検体と文書のテスト

- `crates/areka-runtime/src/assets_alias_tests.rs`: 解決器・文字の層・strict の 3 つの道の表に、代わりの面を足す。`dot_sakura` の相方の 9 は面 10 になる。strict は `SurfaceAbsent` のまま（1.4, 4.5）。seriko の道は、起動で組んだ解決器そのものの `assets.resolver.substitute(..)` を呼び、`FellBack { missing: 9, to: 10 }` を確かめる。文字の層の道は `assets.boxes.surface_resolver()` を使う。材料を渡し忘れると「空の集合＝今と同じ」になり、記録も出ずに機能が効かなくなるので、ここで捕まえる。
- `crates/areka/src/runtime_tests/frame/switch_tests.rs`: シェルの切り替えの材料を分けるテストに、`others` と、`Replace` に載る解決器の材料が `boxes` と同じことを足す（1.7）。
- `crates/areka/src/runtime_tests/frame/switch_finish_box_tests.rs`: 切り替えの後始末が済んでから無い番号の `\s` を送ると、字が新しいシェルの既定の面の箱へ行く（1.4, 1.7）。
- `crates/areka/src/runtime_tests/strict_judges_tests.rs`: 文書の表と再生・検査の答えが合う（4.5, 4.6, 5.4）。

### 変わる既存のテスト

| 場所 | 変わり方 |
|---|---|
| `areka-runtime/src/assets_alias_tests.rs` | `Answer::Absent` に代わりの番号を持たせる。`resolve_for_text` の引数が 1 つ減る |
| `areka-runtime/src/shell_box_assets_tests.rs` | `resolver_and_ids` が材料つきの解決器を返す。9999 と別名 `nai` の期待は変わらない（シェルに 10 が無い）。`SurfaceRef::Id(30)` は、相方の並びを渡すと 10 になる |
| `areka-runtime/src/wire_tests.rs` | 名指しの材料のテストを `shell_box_assets_tests.rs` へ移す |
| `areka-seriko/src/actor_scope_tests.rs` | 材料を `NamingDefaults` から `with_resolver` へ移す。期待は変わらない |
| `areka-seriko/src/{actor_replace,shell_fallback,state_stage_view,state_text_surface}_tests.rs` | `ShellSurfaceFallback` を欄ごとに組む 5 か所に `others` を足す。期待は変わらない |
| `areka-seriko/src/looper_talk_route_tests.rs` | 面 7 のテストは材料なしの解決器なので期待は変わらない |
| `areka-sakura/src/strict_tests.rs` | 80〜85 行目の定数、文面の一覧に 1 行、その説明の「文面の定数 11 個」を 12 個へ、222 行目の本文 |
| `areka-sakura/src/drive_strict_tests.rs` | 259・302 行目の定数 |
| `areka/src/mcp/check_script_judge_tests.rs` | 167・427 行目の定数。168・175 行目（`\s[-2]`・名前）は変わらない |
| `areka/src/mcp/check_script_tests.rs` | 267・294 行目の定数 |
| `areka/src/runtime_tests/strict_judges_tests.rs` | 種類の表の行数を 11 から 12 へ。`case_of` に 6・7 行目を足す。17 行は変わらない |
| `areka/src/runtime_tests/` の `frame/switch_finish_box_tests.rs`・`frame_shell_box_integration_tests.rs`・`spine_text_scale_tests.rs` | `ShellBoxAssets` を欄ごとに組むので `other_candidates` を足す |

`naming_defaults` の 1 行を消すだけのテストは次のとおり。期待は変わらない。
- `areka-seriko/src/`: `actor_calls`・`actor_event_time`・`actor_stage_close`・`actor_stage`・`actor_stop_log`・`looper_always`・`looper_balloon`・`looper_calls`・`looper_order`・`looper_replace`・`looper_stage`・`looper_talk_part`・`looper_talk`・`looper`・`looper_trigger`・`table_calls_check` の各 `_tests.rs`
- `areka-seriko/tests/`: `alloc_count.rs`・`loop_integration.rs`・`sleep.rs`
- `areka-runtime/`: `src/film_playback_e2e_tests.rs`・`src/receivers_follow_place_tests.rs`・`src/same_script_test_support.rs`・`tests/alloc_count.rs`
- `areka/src/runtime_tests/spine.rs`

`areka-seriko/src/actor_strict_tests.rs` の「無い 99999 の `Show` も届く」は、材料なしの解決器なので変わらない。

### 回すコマンド

`cargo test -p areka-seriko -p areka-sakura -p areka-emo-text -p areka-runtime -p areka-input -p areka-session -p areka -p ukadoc-survey` と `cargo check --workspace --all-targets`。

## Windows で確かめる事

この節の 3 件は確かめていない。測ることをタスクの先頭に置く。1 は変更の前に基準の結果を採り、変更の後にもう一度比べる。

| # | 確かめる事 | 仮の答え | 外れたら直す所 | 骨組みへの影響 |
|---|---|---|---|---|
| 1 | 上の「変わる既存のテスト」の外に、無い面の `\s` に頼るテストが無いか | 無い | そのテストの期待。要件 3 に当たる動きなら `substitute` の `AsIs` の条件 | 無い |
| 2 | 登記済みの検体（`emo2`・`dot_sakura` ほか）の台本に、今は無視されている無い面の `\s` が在るか | 在っても既定の面へ替わるだけで、直す物は無い | 期待を画像や記録で固定したテスト。見た目が変わる検体は §8 の行に書く | 無い |
| 3 | 起動した areka で `\0\s[9998]\e` を送ると既定の面が出て、合成の失敗の記録が残らないか。その後にゴーストを読み直しても既定の面か | 出る。記録は `surface_missing_fell_back` の 1 件（strict なら `SurfaceAbsent` も 1 件）。続けてゴーストを読み直しても、既定の面のまま | 起動の材料の渡し方（`assets.rs` の `ShellBoxAssets` の組み立て） | 無い |
