# Design Document: actor-enter

## Overview

**Purpose**: 着せ替えを「スコープの物」から「そこに居る人の物」として扱えるように、名札の命令 `\![actor,enter,名前,スコープ]`・`\![actor,leave,名前]`・`\![actor,leave]` を areka に足す。
**Users**: SHIORI とゴーストの作者が、1 つのスコープを何人かで交代に使う台本で使う。前の人の服を外す台本を書かなくてよくなる。
**Impact**: `areka-seriko` のスコープごとの着せ替え（`ScopeStates`）に、名札の表としまった着せ替えの表を 1 組足す。`\p`・`\s`・`\![bind,…]` の働きと、命令を使わないゴーストの見え方は変えない。

### Goals

- 登場で、居た人の着せ替えをしまい、登場した人の着せ替えを丸ごと戻す。絵の差し替えは 1 回で済ませる。
- しまった物と名札が残る時と無くなる時を、差し替えと読み直しの今の流れに沿って決める。
- 書き誤りと当てた結果を記録で読めるようにし、`check_script` と影響の段の表に命令を載せる。

### Non-Goals

- アクターごとのシェル・別名・立ち位置・バルーンの設定。
- `\![play,again]` を読んで「しまった物を捨てる働き」を呼ぶこと（`talk-fast-forward`）。
- しまった着せ替えを次の起動へ残すこと（`dressup-state-save` の記録とも結ばない）。
- 着せ替えのイベントを送ること。

### 用語

要件の「名札」「しまう」「初登場」「名札の無い場所」「空いた場所」をそのまま使う。コードには紛らわしい名前が既に 2 つ在る。`dola::cue::ActorKey` は**スコープの番号の綴り**で、`actor.rs`・`actor_*.rs` の actor は**スレッドのアクター**である。新しいファイルと型には `cast` を使い、人の名前の変数は `who` とする。

## 前提: composite-shell の着地

この設計は、着地の前の `composite-shell` のブランチ `claude/kiro-impl-composite-shell-93df38`（先端 `4b9c01d30`）のコードを読んで書いた。`composite-shell` は PR #811 で `main` に着地し、下の形がどれも着地したコードと同じことを確かめた（research.md の 10）。

- 実装は、`origin/main` に `.kiro/specs/completed/composite-shell/` が在ることを確かめ、`main` を取り込んでから始める。
- 取り込んだ後に、次の形を確かめ直す。違えば、先にこの文書とタスクを直す。
  - `ScopeDress { worn: Option<BindSet>, notes: Vec<DressNote> }` と `ScopeStates::worn_binds`・`show_visible`・`recompute_visible`・`publish_worn`
  - `actor_bind.rs` の `redress` の引数と、最後の 1 件だけを出す決まり
  - 差し替えの腕の順（`forget_unkept` → `rebase_shell` か `rebase_balloon`）と、`retain_scopes` の本番の呼び手が `forget_unkept` だけであること
  - `state.rs`（955 行）と `actor.rs`（839 行）の行数、影響の段の表の件数（`(41, 16, 201)`）

この文書に行番号は書かない。関数と型の名前で探す。

## Boundary Commitments

### This Spec Owns

- 命令 `\![actor,enter,…]`・`\![actor,leave…]` の読み方・当て方・記録。
- 名札の表と、しまった着せ替えの表（`Cast`）。中身を書き換えるのは `state_cast.rs` だけとする。
- スコープ 1 つの着せ替えを丸ごと入れ替える口（`replace_dress`）と、しまった物を全員分捨てる働き（`discard_stowed`）。
- 消費者の台帳と影響の段の表の、この命令の行。
- 作者向けの文書 `doc/actor-enter.md` と、マニュアルからの案内 1 行。

### Out of Boundary

- `ScopeDress`・`DressNote`・`Lenders`・`DefaultBinds` の形と、`redress`・`commit_bind`・`apply_bind_directive` の動き。使うだけで変えない。
- パラレルの読み分け（`areka-sakura/src/parallel.rs`）と `check_script` の判定（`check_script_judge.rs`）。どちらも表に従って正しく答えるので、本番のコードは変えない。
- `\![play,again]` の行と結線（`talk-fast-forward`）。
- 着せ替えのイベント（`dressup-change-events`）と起動をまたぐ記録（`dressup-state-save`）。両方が着地したら、後に着地した側が「登場と退場で送らない・記録を変えない」ことをテストで結ぶ。
- pasta のリポジトリ。食い違いを見つけたら知らせるだけで、直さない。

### Allowed Dependencies

- `areka-seriko` の中: `state.rs` とその子（`state_dress.rs`・`state_hover.rs`）、`actor.rs` とその子（`actor_bind.rs`）、`looper` の既存の口（`redress` を通す）。
- `areka-runtime` の台帳は、`areka-seriko` の定数 `ACTOR_COMMAND` を引く。向きは今と同じで、`areka-seriko` は `areka-runtime` に依存しない。
- 新しい外部クレート・新しいスレッド・新しいメッセージは足さない。

### Revalidation Triggers

- `ScopeDress` に欄が増える、または着せ替えの覚え方が変わる（`worn` の番号が別の意味になる時を含む）。
- 差し替えの腕で `forget_unkept` と `rebase_shell` の順が変わる、または `retain_scopes` の呼び手が増える。
- シェルの差し替えで着せ替えを持ち越すようになる（しまった物も同じ決まりで直すかを決め直す）。
- しまった物を捨てる働きの名前か意味が変わる（`talk-fast-forward` が使う）。
- パラレルの流れで着せ替えのほかの命令も当てるようになる。

## Architecture

### Existing Architecture Analysis

- さくらスクリプトの `\![…]` は、名前と引数の列を持つ合図（`TalkCue`）として seriko のスレッドに台本の順で届く。`actor.rs` の `dispatch_message` が `as_command_carrier()` で開き、名前で受け手を選ぶ。
- seriko のスレッドはゴーストごとに 1 本あり、`ScopeStates` を 1 つ持つ。`\![reload,shiori]` では残り、ゴーストが降りるとスレッドごと無くなる。
- 着せ替えの変更は `redress` を通る。発火の時刻まで今の姿で進めてから替え、アニメーションを始め直し、絵の指令を最大 1 件出す。
- 差し替えの腕は、シェルでもバルーンでも、先に `forget_unkept(&keep, …)` で残らないスコープを忘れる。シェルならその後に `rebase_shell` が着せ替えを全部消す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[台本の合図] --> Dispatch[actor.rs dispatch_message]
    Dispatch --> CastArm[actor_cast.rs 読みと当て]
    Dispatch --> BindArm[actor_bind.rs]
    CastArm --> CastState[state_cast.rs Cast と出し入れ]
    CastArm --> Redress[actor_bind.rs redress]
    BindArm --> Redress
    Redress --> States[ScopeStates の着せ替え]
    CastState --> States
    Replace[差し替えの腕] --> Retain[state.rs retain_scopes]
    Replace --> Rebase[state.rs rebase_shell]
    Retain --> CastState
    Rebase --> CastState
    Ledger[consumer_ledger.rs と impact_table.rs] --> Check[check_script と影響の記録]
```

- **形**: 状態は `ScopeStates` の子のファイル、受け口は `actor.rs` の子のファイルに置く。今の `state_dress.rs` と `actor_bind.rs` の分け方と同じである。
- **独立した部品にしない理由**: しまう時に `ScopeStates` の着せ替えを読み、スコープを忘れる時とシェルの差し替えで必ず一緒に動く。別の持ち主にすると、差し替えの腕に同期の順の決まりが増える。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 状態と命令 | Rust 2024・`areka-seriko` | 名札・しまう・戻す | 新しい依存は無い |
| 表 | `areka-runtime` の `consumer_ledger.rs`・`impact_table.rs` | 命令の担当と影響の段 | 行を足すだけ |
| 記録 | `tracing` | 当てた結果と書き誤り | `\![bind,…]` と同じ水準 |

## File Structure Plan

### New Files

```
crates/areka-seriko/src/
├── state_cast.rs          # Cast（名札の表としまった着せ替えの表）と、登場・退場・忘れる・捨てる・入れ替えの口
├── state_cast_tests.rs    # 名札と着せ替えの決まり（合図を通さない）
├── actor_cast.rs          # 引数の読み方と、redress を通した当て方
└── actor_cast_tests.rs    # 合図から絵の指令・記録までと、差し替えの確かめ
doc/actor-enter.md         # 作者向けの文書
```

### Modified Files

| ファイル | 変更 |
|---|---|
| `crates/areka-seriko/src/state.rs` | 子の宣言 `mod cast;`、欄 `cast: Cast`。`retain_scopes` は着せ替えを捨てる前に `vacate_lost(keep)`、`rebase_shell` は `discard_stowed()` を呼ぶ |
| `crates/areka-seriko/src/actor.rs` | 子の宣言（`mod cast_arm`）、定数 `ACTOR_COMMAND`、正準の合図の分岐 1 つ、形の崩れた合図の `warn!` の宛名に `actor` を足す |
| `crates/areka-seriko/src/lib.rs` | `ACTOR_COMMAND` の再公開 |
| `crates/areka-runtime/src/consumer_ledger.rs` | 2 行と、`Seriko` の説明 |
| `crates/areka-runtime/src/consumer_ledger_test_support.rs` | `samples()` に 2 件 |
| `crates/areka-runtime/src/impact_table.rs`・`impact_table_tests.rs` | 「低」に 2 行、件数の期待値を 2 増やす |
| `doc/impact-tiers.md` | 表に 2 行、areka 独自のタグを挙げる文に `\![actor,…]` |
| `crates/areka-session/src/ghost_session_runtime_tests.rs` | SHIORI の読み直しの後も残る確かめ 1 件（テストだけ） |
| `doc/compat-architecture.md` | areka 独自の命令 `\![actor,…]` の節を、パラレルの印の節の後に足す（正典に無いこと・決めと根拠の場所） |
| `crates/areka-sakura/src/parallel_tests.rs` | 流れで捨てる命令の表に `\![actor,…]`（テストだけ） |
| `crates/areka/src/mcp/check_script_judge_tests.rs`・`check_script_parallel_tests.rs` | 診断の行（テストだけ） |
| `doc/README.md`・`book/src/authors.md` | 文書の表に 1 行・案内の項目 1 つ |

`state.rs` は約 965 行、`actor.rs` は約 855 行の見込みで、どちらも 1,000 行の上限に収まる。着地した `composite-shell` で行数が増えていたら、増えた分を数え直す。

## System Flows

### 登場

```mermaid
flowchart TB
    A[enter 名前 スコープ] --> B{その人は既に<br/>そのスコープに居る}
    B -- はい --> Z[何もしない]
    B -- いいえ --> C[その人が居た元のスコープが在れば<br/>着せ替えをしまい 空いた場所にする]
    C --> D[登場する先に居る人が在れば<br/>着せ替えをしまい 空いた場所にする]
    D --> E{その人の<br/>しまった物が在る}
    E -- はい --> F[取り出して戻す]
    E -- いいえ --> G{名札の付いた<br/>ことの在る場所}
    G -- はい --> H[シェルの初期状態にする]
    G -- いいえ --> I[着せ替えは変えない]
    F --> J[名札を付ける]
    H --> J
    I --> J
```

- 「戻す」と「初期状態にする」だけが `redress` を通り、絵の指令を最大 1 件出す。元のスコープには指令を出さない（2.4）。
- 移る人は、いったんしまわれてすぐ戻る。移動だけの特別な道は作らない。
- 着せ替えを替えるのは、命令の第 3 引数のスコープである。合図の話し手（`cue.actor`）は使わず、変えもしない（4.3）。

### 差し替えとスコープの消滅

| 出来事 | 順 | しまった物 | 名札 |
|---|---|---|---|
| シェルの切り替え・読み直し | `retain_scopes`（消えるスコープの人をしまって外す）→ `rebase_shell`（着せ替えを消し、`discard_stowed`） | 全員分が無くなる | 残るスコープの分は残る |
| バルーンの切り替え・読み直し | `retain_scopes`（同上）→ `rebase_balloon` | 残る。外れた人の分が加わる | 残るスコープの分は残る |
| `\![reload,shiori]` | 何も通らない | 残る | 残る |
| ゴーストが降りる・`\![reload,ghost]` | スレッドごと無くなる | 無くなる | 無くなる |

今の順のままで要件 5.7 と 5.8 の両方が成り立つので、差し替えの腕は変えない。

シェルの切り替えでは、新しいシェルが宣言しないスコープ 2 以降と、切り替えを頼んだ時に窓の無かったスコープが消える。バルーンの切り替えで消えるのは、**切り替えを頼んだ時に窓の無かったスコープ**だけである。例は、窓を作っている途中のスコープ、作れなかったスコープ、登場だけして名指しも表示もしていない番号である。窓の在るスコープは全部引き継がれる。

「空いた場所」の印は、スコープが消えても残す。同じ番号のスコープが戻った後の初登場は、シェルの初期状態になる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|-------------|---------|------------|--------------------|
| 1.1, 1.2, 1.3 | しまって戻す | Cast, CastArm | `enter`・登場の図 |
| 1.4, 1.5 | 初登場の扱い | Cast | `seats` に鍵が在るか |
| 1.6 | 既に居るなら何もしない | Cast | `enter` の最初の判定 |
| 1.7, 1.8, 1.9 | しまう中身 | Cast | `stow`（着ている組と名前の控え） |
| 1.10 | 書いた順 | CastArm | seriko の受信箱の順（今のまま。合図のテスト 9 で固定） |
| 2.1, 2.2, 2.3, 2.4 | 移る | Cast | `enter`・登場の図 |
| 2.5 | 名前の比べ方 | CastArm, Cast | `parse` の前後の空白・`String` の一致 |
| 2.6 | ゴーストごと | Cast | `ScopeStates` がゴーストごとに 1 つ |
| 3.1, 3.2, 3.3, 3.4, 3.5 | 退場 | Cast | `leave`・`leave_all` |
| 3.6, 3.7 | 空いた場所 | Cast | `seats` の値が `None`。着せ替えの道は `seats` を見ない |
| 4.1, 4.2 | 面を変えない・隠れたまま | Cast, CastArm | `replace_dress` の `StateOnly` |
| 4.3 | 話し手を変えない | CastArm | 引数のスコープだけを使う |
| 4.4 | イベントを送らない | CastArm | `redress` だけを通る |
| 4.5, 4.6 | 絵とアニメーションの時 | CastArm | `redress`（`cue.fire_time`） |
| 4.7 | 使わなければ同じ | Cast | 空の `Cast` では何も起きない |
| 5.1, 5.2, 5.5 | 残る期間 | Cast | `ScopeStates` の寿命 |
| 5.3, 5.4 | シェルの差し替え | Cast | `rebase_shell` → `discard_stowed` |
| 5.6 | 捨てる働き | Cast | `discard_stowed` |
| 5.7, 5.8 | スコープの消滅 | Cast | `retain_scopes` → `vacate_lost` |
| 6.1, 6.2, 6.5 | 書き誤り・多い引数 | CastArm | `parse` |
| 6.3 | ほかの第 1 引数 | CastArm, CommandTables | `parse` が `None`・台帳に行が無い |
| 6.4, 6.6 | 引用・長い名前 | CastArm | 台本の読み取りは今のまま・`parse` は停止しない |
| 6.7 | 当てた記録 | Cast | 記録の表 |
| 6.8, 6.10 | パラレルの流れ | CommandTables | 今の読み分けのまま（テストで固定） |
| 6.9 | `check_script` | CommandTables | 台帳の 2 行 |
| 6.11 | 影響の段 | CommandTables | 「低」の 2 行 |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7 | 作者向けの文書 | AuthorDocs | `doc/actor-enter.md` |
| 7.8 | マニュアルの案内 | AuthorDocs | `book/src/authors.md` |
| 8.1, 8.2, 8.3 | 決定論のテスト | Testing Strategy | テストの表 |
| 8.4, 8.5 | 実機 | Testing Strategy | 実機の確かめ |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies |
|-----------|--------|--------|--------------|------------------|
| Cast | `state_cast.rs`・`state.rs` | 名札としまった着せ替えを持ち、出し入れする | 1.1–1.9, 2.1–2.6, 3.1–3.7, 4.1, 4.2, 4.7, 5.1–5.8, 6.7 | `ScopeDress`・`ScopeStates`（P0） |
| CastArm | `actor_cast.rs`・`actor.rs` | 引数を読み、`redress` を通して当てる | 1.10, 2.5, 4.1–4.6, 6.1–6.6 | Cast・`redress`（P0） |
| CommandTables | `consumer_ledger.rs`・`impact_table.rs` | 命令の担当と段を示す | 6.3, 6.8–6.11 | `ACTOR_COMMAND`（P0） |
| AuthorDocs | `doc/actor-enter.md`・`book/src/authors.md` | 作者に使い方を伝える | 7.1–7.8 | なし |

### Cast

```rust
/// 名札と、しまった着せ替え。
#[derive(Default)]
pub(super) struct Cast {
    /// 鍵が無い＝名札の無い場所。`Some(名前)`＝居る。`None`＝空いた場所。
    seats: BTreeMap<ActorKey, Option<String>>,
    /// 名前ごとのしまった着せ替え。
    stowed: BTreeMap<String, ScopeDress>,
}

impl ScopeStates {
    /// 名札を付け替え、着せ替えを替えるならその中身を返す（まだ着せない）。
    pub(crate) fn enter(&mut self, who: &str, scope: &ActorKey) -> Option<ScopeDress>;
    /// `who` が居れば、しまって外す。
    pub(crate) fn leave(&mut self, who: &str);
    pub(crate) fn leave_all(&mut self);
    /// `scope` の着せ替えを丸ごと `dress` に替える。
    pub(crate) fn replace_dress(&mut self, scope: &ActorKey, dress: ScopeDress) -> BindApplyOutcome;
    /// しまった着せ替えを全員分捨てる。名札は残す。
    pub(crate) fn discard_stowed(&mut self);
    /// `keep` に無いスコープに居る人を、しまって外す。
    pub(super) fn vacate_lost(&mut self, keep: &BTreeSet<ActorKey>);
}
```

**不変条件**

- 1 つの名前は `seats` の多くても 1 か所に在る。
- 居る人の名前は `stowed` に無い。登場で取り出し、外れる時に入れるため、しまった物が古くなることは無い。
- `seats` の鍵は、増えるだけで減らない。名札が付いたことの在る印を兼ねる。

**しまう**

- 中身は `ScopeDress { worn: Some(worn_binds(scope) の写し), notes: 名前の控えの写し }` とする。スコープの側は書き換えない（2.4・3.5）。
- `worn` を必ず実際の組で埋める。既定は**スコープごと**なので、`None`（既定のまま）で持つと、移った先の既定に化ける（2.2）。
- 見た目の組（`current_binds`）でなく着ている組（`worn_binds`）を読むので、当たり判定に乗っている間のパーツは入らない（1.9）。

**戻す・初期状態にする**

- 戻す時は `stowed` から取り出す。写しを残すと、同じ人の着せ替えが 2 か所に在ることになる。
- 初期状態は `ScopeDress::default()` とする。`worn` が `None` なので、シェルが今のスコープに宣言した初期状態になり、名前の控えも消える。

**`replace_dress`**

- 替える前の着ている組と見た目の組を控え、`dress` を置き換え、`recompute_visible` と `publish_worn` を呼ぶ。
- 着ている組が同じなら `Unchanged` を返す。違えば `show_visible(scope, &before, true)` の答え（表示中なら `Changed`、隠れているか未表示なら `StateOnly`）を返す。`commit_bind` と同じ決まりである。

**記録（6.7）**

記録は `state_cast.rs` の中から `info!` で出す。登場・退場・スコープの消滅のどれでも、名札が動く所を必ず通るためである。

| いつ | `verb` | `dress` |
|---|---|---|
| 登場した | `enter` | `restored`・`initial`・`as_is` のどれか |
| 登場のために外れた（元のスコープの本人と、先に居た人） | `enter` | `stowed` |
| 退場で外れた | `leave` | `stowed` |
| スコープが無くなって外れた | `scope_lost` | `stowed` |
| しまった物を全員分捨てた（1 件以上在る時だけ） | `discard` | `discarded`（`who` と `scope` の代わりに件数 `count` を付ける） |

どの行にも `name = "actor"` を付け、`discard` のほかは `who`・`scope` も付ける。シェルの切り替えでスコープが消えると、`scope_lost` の `stowed` の後に `discard` が続く。`who` は `Debug` の形で書く。名前に改行が在っても、記録は 1 行で済む。何も変わらなければ記録しない（1.6・3.2）。

### CastArm

```rust
/// 読み取った命令。
pub(super) enum CastDirective<'a> {
    Enter { who: &'a str, scope: ActorKey },
    Leave { who: &'a str },
    LeaveAll,
    Malformed,
}

/// 第 1 引数が `enter` でも `leave` でもなければ `None`（この命令の担当外）。
pub(super) fn parse<'a>(tokens: &[&'a str]) -> Option<CastDirective<'a>>;

pub(super) fn on_cast<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    directive: CastDirective<'_>,
);
```

**読み方**

| 引数 | 決まり |
|---|---|
| 第 1 引数 | `enter`・`leave` との完全一致。空白を落とさない（台帳の選び方と同じ） |
| 名前 | 前後の空白を落とす。空なら書き誤り |
| スコープ | 前後の空白を落とし、`u32` として読む。読めなければ書き誤り |
| `leave` の後 | 引数が無ければ全員。空の欄が在れば書き誤り（6.2） |
| 決めた数より多い引数 | 読まない |

スコープの鍵には、読んだ数を文字に戻した綴りを使う。`00` と `+0` は `0` と同じになる。`\p[…]` の読み方と同じで、合図の鍵とずれない。全角の数字・負の数・小数・`u32` を越える数は書き誤りになる。`u32` に収まる大きな番号は、名札と着せ替えの状態だけを持つ。窓が無いので、絵は出ない。

**当て方**

- `Enter`: `states.enter` が中身を返した時だけ、`redress(states, loop_runtime, out, &scope, cue.fire_time, …)` の中で `replace_dress` を呼び、`Changed` の指令を渡す。返さなければ `redress` も呼ばない。
- `Leave`・`LeaveAll`: 状態だけを替える。絵の指令は出さない。
- `Malformed`: `error!` を 1 件残す。`\![bind,…]` の書き誤りと同じ水準で、欄は `name` と `command` とする。

**`dispatch_message` の分岐**: 名前が `ACTOR_COMMAND`（`"actor"`）で `parse` が `Some` の時だけ、`on_cast` を呼んで戻る。`None` なら今の「担当外」の `debug!` へ進む（6.3）。

### CommandTables

- 台帳: `(ACTOR_COMMAND, Some("enter"), Seriko)` と `(ACTOR_COMMAND, Some("leave"), Seriko)` の 2 行を足す。第 1 引数まで書くので、`\![actor,dance]` は知らない命令のままになる。
- 影響の段: `low(bang_arg("actor", "enter"))` と `low(bang_arg("actor", "leave"))` の 2 行を足す。第 1 引数の違う綴りは、ほかの知らない命令と同じく「段なし」になる（6.3）。
- パラレル: 流れで当てる命令の一覧に `actor` を足さないので、今のコードのまま警告 1 件で捨てられ、`check_script` は `ignored` を答える。

### AuthorDocs

`doc/actor-enter.md` に次の順で書く。文体は `doc/composite-shell.md` と `doc/parallel-script.md` に合わせる。

1. 何ができるか。areka 独自の命令で正典に無いこと、`\p`・`\s`・`\![bind,…]` の意味が変わらないこと（7.2）
2. 3 つの命令の書き方と、書き誤りの扱い。スコープに書ける数の範囲も書く（7.1）
3. 登場・移動・退場の決まりと、2 人が交代する台本の例と表（7.1）
4. SHIORI の作者への勧め: 毎回出してよいこと、直後に `\s[…]` を書くこと、元の場所の絵の消し方（7.3）
5. 絵を持たない話者（7.4）
6. しまった着せ替えが無くなる時と、着せ直し（7.5）。`\![reload,ghost]` の後の引き継ぎと避け方（7.7）
7. 行き来するスコープの着せ替えの宣言（7.6）。移った先に名前の無いパーツは、`\![reload,ghost]` の後に残らないことも書く
8. パラレルの流れでは効かないこと（6.8）

`book/src/authors.md` では、「フリーシェルとパラレル」の節の並びに案内の項目を 1 つ足す。項目の頭に、着地する時点で次に出す予定の版の印（例 `**【0.4.2 から】**`）を付ける。`doc/README.md` には表の行を 1 つ足す。

どちらのファイルも同じウェーブの spec が触る。行を足すだけにし、競合したら両方の行を残す。

## Data Models

永続化するデータも、スレッドをまたぐ新しいデータも無い。`publish_worn` が書く写し（着せ替えのメニューや持ち越しが読む）には、今のスコープの着せ替えだけが載る。名札としまった物は載せない。

戻した後は、スコープの組が既定と同じでも `Some` で写しに載る。`\![reload,ghost]` の持ち越しは既定との差だけを運ぶので、この違いは結果に出ない。

しまった物は、名前 1 つにつき 1 件ずつ増える。無くなるのは、本人の登場・シェルの差し替え・ゴーストの終了・出し直しの時である。件数の上限は設けない。台本が毎回違う名前を作り続ける場合だけ増え続けるが、1 件は番号の列と操作した名前の控えだけである。

## Error Handling

| 失敗 | 扱い | 記録 |
|---|---|---|
| 名前かスコープが無い・空・整数でない | その命令だけを飛ばす。名札も着せ替えも変えない | `error!` 1 件 |
| 第 1 引数が違う | 知らない命令として読み飛ばす | 今の「担当外」の `debug!` |
| 合図の引数の形が崩れている（areka の内側の誤り） | 読み飛ばす | `\![bind,…]` と同じ `warn!` |
| 居ない人の退場・既に居る人の登場 | 何も変えない | 残さない |
| パラレルの流れの中 | 当てない | 今の警告 1 件 |

停止する道（`unwrap`・`panic!`）は作らない。名前は長さも文字も調べず、文字列の一致だけに使う。

## Testing Strategy

どれも時刻を手で渡す決定論のテストで、乱数は使わないか、固定の列を渡す。今の道具（`ActorRig`・`carrier_cue`・`groups_of`・`capture_logs_flow`・`spawn_seriko` へ差し替えを送る形）を使い、新しい足場は作らない。

### 状態（`state_cast_tests.rs`）

1. 交代: 居た人をしまい、次の人を戻す。前の人のパーツが 1 つも残らない。`multiple` のカテゴリも含む（1.1・1.2・8.2）。
2. 初登場の 3 通り: 名札の無い場所は今のまま、居る場所と空いた場所は初期状態。しまった物の在る人は、名札の無い場所でも戻る（1.3〜1.5）。
3. しまう中身: 触れていない既定、台本を通さずに `apply_bind` でじかに当てた分（メニューの代わり）、今の面に無い名前の控えが戻る。乗っている間のパーツは入らない（1.7〜1.9・8.2）。
4. 移動: 既定の違う 2 つのスコープの間で、触れていない組が変わらずに移る。先に居た人がしまわれ、元は空いた場所になる（2.1〜2.3）。
5. 名前の区別: 大文字と小文字、全角と半角（2.5）。
6. 退場: 1 人・居ない人・全員。前からしまってある物と、名札の無い場所が残る。空いた場所で替えた着せ替えは、次の登場で消える（3.1〜3.7）。
7. 忘れる・捨てる: `retain_scopes` で外れた人がしまわれ、空いた場所の印が残る。`rebase_shell` の後はしまった物が無く、残るスコープの名札が残る。`discard_stowed` だけを呼ぶと名札が残る（5.3・5.4・5.6〜5.8）。

### 合図（`actor_cast_tests.rs`）

1. `parse` の表: 正しい形、足りない・空・多い引数、`00`・`+0`・全角・負の数・小数・`u32` の境、名前とスコープの前後の空白、第 1 引数の違い（2.5・6.1〜6.3・6.5）。
2. 登場の絵の指令は、先のスコープに 1 件だけで、面の番号は変わらない。元のスコープ・退場・既に居る人・`as_is` では 0 件（1.5・1.6・2.4・3.5・4.1）。
3. 話し手と違うスコープを指しても、指したスコープだけが替わる（4.3）。
4. 隠れたスコープと未表示のスコープでは 0 件で、次の `\s` の指令に新しい組が載る（4.2）。
5. 同じ着せ替えの変化を `\![bind-noevent,…]` でしたときと、指令の数・アニメーションのコマが同じ（4.5・4.6）。
6. 記録: 登場の 3 通りと退場の欄、書き誤りの `error!` 1 件、何も変わらない時の 0 件。改行と `,` を含む長い名前でも止まらない（6.1・6.4・6.6・6.7）。
7. 合成シェル: しまって戻した後、出どころの違うサーフェスに替えても効く。初めの面に無い名前の操作も、その名前を持つ面で効く（1.8・8.3）。
8. 差し替え: `spawn_seriko` へシェルとバルーンの差し替えを送り、次の登場の着せ替えで、しまった物が捨てられたか残ったかを見分ける（5.3・5.7・5.8）。

9. 書いた順: 「A を着せる → 別の人が登場 → B を着せる → 元の人が登場」の合図を続けて送ると、A は元の人だけに、B は別の人だけに残る（1.10）。
10. ゴーストごと: `ActorRig` を 2 つ作り、片方でしまった名前がもう片方では初登場になる（2.6）。しまい先が新しい `ScopeStates` へ渡らないことも、これで確かめる（5.2）。
11. トークをまたぐ: しまってから `TalkEnded` を送っても、次の登場で戻る（5.1）。
12. 送る物: 登場と退場が出す指令の種類は、`\![bind-noevent,…]` と同じ物だけである（4.4）。
13. 使わない時: `\![actor,…]` を送らずにシェルとバルーンを差し替えると、`name = "actor"` の記録が 0 件である（4.7）。絵と指令が変わらないことは、`actor_dress_transcript_tests.rs` を含む今あるテストが、期待値を変えずに通ることで確かめる。
14. 控えの写し: 着ている組が同じで名前の控えだけが違う登場でも、`publish_worn` の写しが新しい控えになる（`\![reload,ghost]` の持ち越しが読む）。

### SHIORI の読み直し（`areka-session` の `ghost_session_runtime_tests.rs`）

- `rebuild_runtime_in_place` の前にしまった着せ替えが、組み直した後の登場で、同じ seriko から戻る（5.5）。今あるテストは seriko が在ることだけを見ているので、1 件足す。

### 表と検査

- 台帳: 見本の 2 件で、既存の総当たりのテストが通る。
- 影響の段: 件数の期待値と `doc/impact-tiers.md` の照合（6.11）。
- `parallel_tests.rs`: `\![actor,enter,さくら,0]` と `\![actor,leave]` が流れで捨てられる（6.8）。
- `check_script`: 流れの外では診断が無い。`\![actor,dance]` は知らない命令になる。流れの中では `ignored` が 1 件になる。引用した名前（`"さくら,姉"`）も診断が無い（6.3・6.4・6.9・6.10）。
- `doc_tree_guard_test`: `doc/actor-enter.md` と案内の表の照合。

### 実機

- 8.4: 検体の emo2 を写しで起こし、2 人が 1 つのスコープを交代する台本を MCP の `sakurascript` で流す。着せ替えは emo2 が宣言する名前を使う。`get_log` の `actor` の行と画面の写しを、要件の冒頭の例の表と見比べる。この確かめは 1 回だけ行い、常設の実機テストは足さない。
- 8.5: `\![actor,…]` を使わない同梱のゴーストを起こし、起動のトークと着せ替えが今までどおりに見えることを確かめる。

## Performance & Scalability

登場 1 回の仕事は、着せ替えの組と名前の控えの写しを最大 2 つ作ることと、`\![bind-noevent,…]` 1 回分の絵の差し替えである。命令を使わないゴーストには、差し替えの時に空の表を見る分だけが加わる。
