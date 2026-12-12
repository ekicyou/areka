# Design Document: balloon-switch-missing-face

> コードの確認は 2026-12-12、`main` `4de88e9f` を土台にしたこのブランチで、読むだけで行った（ビルド・テスト・実機・SSP は動かしていない）。場所は「ファイルと定義の名」で指す。調べの経過と比べた案は `research.md`（設計の段の分は 10 節）。

## Overview

**Purpose**: バルーンを切り替えた後、台本が頼んだ面が新しいバルーンに無くても、在る面の絵を出す。絵・面の定義・プロパティの 3 つを同じ面に揃える。

**Users**: areka の利用者（吹き出しが消えない）、ゴーストの台本の作者（`\b[ID]` をバルーンの違いを気にせず書ける）。

**Impact**: 絵の面の番号を決めている seriko のスレッドに、**バルーンに在る面の集まり**と、**頼んだ面・前の面**を持たせる。seriko は差し替えの合図 `Rebased` を出す前に在る面を選び、今のバルーンに無い面の `\b[ID]` では表示の指令を出さない。表示の層・切り替えの相（`frame/switch.rs`）・プロパティの表は変えない。

### Goals

- 切り替えの後の最初のフレームから、頼んだ面 → 前の面 → 面 0 の順で最初に在る面の絵が出る。
- 選び方がプロパティの表（`BalloonPropsTable`）と同じで、同じ入力を両方へ流すテストがずれを捕まえる。
- 無い面の `\b[ID]` が、出ている絵・動いているアニメーションを変えない。

### Non-Goals

- 切り替えを頼んでから済むまでの間の `\b[ID]` のうち、要件 2.2・2.3 に当たらない並びでの 3 つの一致（絵が出ることだけは守る）。
- バルーンの装着が済む前に出た、無い面を頼む `\b[ID]` の扱い。
- `\b[-1]` の後、次の `\b[ID]` までアニメーションが動かないこと。
- プロパティの値と面を選ぶ決まり、バルーンの出る・隠れるの決まり、`\b[ID1,--fallback=ID2]`、シェルの面の戻り先、面 0 の無いバルーン。

## Boundary Commitments

### This Spec Owns

- seriko が持つ、スコープごとの**在る面の集まり**（`balloon_faces`）と**頼まれ方の控え**（`balloon_asks`＝頼んだ面・前の面・最後が `\b[-1]` だったか）。書くのは `ScopeStates` だけ。
- 面の集まりを seriko のスレッドへ届ける知らせ（`SerikoMsg::BalloonFaces` と、`SerikoMsg::Replace` に添える集まり）。
- 差し替えの合図 `Rebased` に載せるバルーンの面の番号の決め方。
- 今のバルーンに無い面の `\b[ID]` を seriko がどう扱うか。
- 要件 4 の警告 2 種と、`doc/COMPAT_ARCHITECTURE.md` 8 節の該当の 1 行。

### Out of Boundary

- `BalloonPropsTable` と `BalloonFaceCueSink`（`areka-runtime`）。選び方の手本であり、変えない。
- `crates/areka-runtime/src/frame/switch.rs`・`frame/attach.rs`・`frame/scope_add.rs`、`crates/areka-emo-present/src/presenter/replace.rs`。どれも今の呼び出しのままで足りる。
- seriko の `looper.rs`・`looper_play.rs`・`table.rs`・`parts.rs`・`parts_walk.rs`・`origin.rs`（`seriko-interval-combinations` の持ち場）。
- strict の判定（`SerikoSink::emit_with` の `BalloonAbsent`）。今のまま働く。

### Allowed Dependencies

- `crates/areka-seriko` の中だけで完結する。使うのは今ある `decide`（`shell_fallback.rs`）と `SkinFacts`（`skin_facts.rs`）。
- `areka-runtime` は、今と同じ `SerikoSink::set_facts(SkinFacts)` と `SerikoSink::send_replace(SerikoReplace, SkinFacts)` を呼ぶだけ。どちらも引数と戻り値を変えない。
- `Cargo.toml`・`Cargo.lock` を変えない。クレートの間の依存を足さない。

### Revalidation Triggers

- `BalloonPropsTable::install`／`note_requested` の選び方が変わる（seriko の側も同じに直す。テスト C が赤になる）。
- `set_facts`／`send_replace` の呼び手が増える、または事実に入れるスコープの範囲（窓を持つスコープ）が変わる。
- 切り替えを経ずにバルーンの面の集まりが変わる機能が入る。
- `Rebased` の `surface_id` の意味、または `ScopeStates::balloon` を読む側（抽選・進行）の決まりが変わる。

## Architecture

### Existing Architecture Analysis

`\b[ID]` は 2 本の道を通る。プロパティの道は台本のスレッドで `BalloonPropsTable::note_requested` を呼び、頼んだ面を必ず、前の面をその面が在るときだけ書く。絵の道は seriko のスレッドへ合図を送り、`ScopeStates::apply_balloon` が番号をそのまま覚える。seriko は在る面を知らないので、切り替えのとき `rebased` が無い番号を合図に載せ、表示の層の `show` が失敗する。

シェルの切り替えには同じ穴が無い。`ScopeStates::fall_back_shell_surfaces` が、合図の前に `decide` で今の面を戻り先へ替えている。本設計はバルーンにも同じ段を足す。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Script[台本のスレッド]
    Table[BalloonPropsTable]
    Sink[SerikoSink]
    Seriko[seriko のスレッド ScopeStates]
    Bridge[PresentBridge]
    Present[表示の層]
    Frame[装着 スコープの追加 切り替えの相]

    Script -->|頼んだ面をその場で書く| Table
    Script -->|Cue| Sink
    Frame -->|set_facts と send_replace| Sink
    Sink -->|Cue BalloonFaces Replace| Seriko
    Seriko -->|ShowBalloon Rebased| Bridge
    Bridge --> Present
    Frame -->|install| Table
```

- 変えるのは `SerikoSink` から seriko のスレッドまで。矢印の向きは今と同じで、新しい依存は無い。
- **決め 1: 在る面は seriko の受け口の列で届ける。** 合図・面の集まり・差し替えの依頼が同じ列に並ぶので、どの `\b[ID]` も「列の中でその手前にあるバルーン」で判定される。送り手の側の置き場 `SerikoSink::facts` を seriko のスレッドが読む案は採らない。置き場は依頼が列に入る前に新しい事実へ替わり、先に並んでいた `\b[ID]` まで新しいバルーンで判定してしまう。
- **決め 2: 差し替えの時の集まりは、依頼と同じ 1 通に添える。** `SerikoSink::emit` は鍵を取らずに送るので、2 通に分けると間に合図が入りうる。
- **決め 3: 選び方は `decide(頼んだ面, [前の面, 0], 在る面)`。** 新しい選び方の関数は作らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 画面の外のロジック | Rust（ワークスペースの今の版） | seriko の状態と知らせ | 新しいクレート 0・版の変更 0 |

## File Structure Plan

### 新しいファイル

```
crates/areka-seriko/src/
├── state_balloon_face.rs          # 在る面と頼まれ方の控え、面の選び直し（ScopeStates の子モジュール）
├── state_balloon_face_tests.rs    # テスト A: 状態の移り変わり
└── actor_balloon_face_tests.rs    # テスト B: seriko のスレッドを通した指令・アニメーション・記録
crates/areka-runtime/src/
└── balloon_face_agreement_tests.rs # テスト C: 表と seriko へ同じ入力を流して比べる
```

`state_balloon_face.rs` は `state.rs` に `#[path]` で足す子モジュール（`actor_scope.rs`・`looper_stage.rs` と同じ形）。C42 の約束に名指しは無いが、並ぶ 5 本のどれも触らない新しいファイルである。

### Modified Files

行数の上限は 1 ファイル 1,000 行（`log-capture-kit` の `file_length_guard_test.rs`）。「後」は見込み。

| ファイル | 今 → 後 | 変えること |
|---|---|---|
| `crates/areka-seriko/src/actor.rs` | 948 → 約 985 | `SerikoMsg::BalloonFaces` を足す。`SerikoMsg::Replace` に集まりを添える。`set_facts`・`send_replace` が集まりを送る。バルーンの差し替えの腕で面を選び直す。`\b` の腕の頭で無い面を除く |
| `crates/areka-seriko/src/state.rs` | 865 → 約 885 | `ScopeStates` に欄を 2 つ。`apply_balloon` が控えを書く。`retain_scopes` が控えも捨てる |
| `crates/areka-seriko/src/actor_shell_arm.rs` | 133 → 約 160 | 警告 2 種の関数。`rebased` のバルーンの番号を前の面の控えから採る |
| `crates/areka-seriko/src/skin_facts.rs` | 122 → 約 135 | `SkinFacts::balloon_faces` |
| `crates/areka-seriko/src/shell_fallback.rs` | 61 | `decide` の説明文にバルーンでも使うことを足す。働きは変えない |
| `crates/areka-seriko/src/actor_replace_tests.rs` | 612 | `SerikoMsg::Replace` を手で組む 1 か所を新しい形へ |
| `crates/areka-runtime/src/balloon_face_cue.rs` | — | テスト C を `#[cfg(test)] #[path]` で足す宣言だけ |
| `crates/areka-runtime/src/frame/balloon_props_display_tests.rs` | 310 → 約 480 | テスト D（通し） |
| `crates/areka-runtime/src/session_hooks_test_support.rs` | 83 → 約 90 | 呼び手が立てた `SerikoSink` を World へ据える関数 1 つ |
| `doc/COMPAT_ARCHITECTURE.md` | — | 8 節の 1 行 |

`actor.rs` が 1,000 行を越えそうなら、`set_facts` と `send_replace` を、`SerikoSink` の `send_reshow` がすでに在る `actor_scope.rs` へ移す。`SerikoMsg` を組むのは `areka-seriko` の中だけ（ほかのクレートでの使用は 0 件）なので、形を変えても外へ響かない。

## System Flows

### 切り替えの順

```mermaid
sequenceDiagram
    participant S as 台本のスレッド
    participant U as UI スレッド
    participant Q as seriko の受け口の列
    participant K as seriko
    participant P as 表示の層

    U->>Q: BalloonFaces 前のバルーンの面
    S->>Q: Cue b4
    Q->>K: b4 は在る
    K->>P: ShowBalloon 4
    U->>Q: Replace と 新しいバルーンの面
    Q->>K: 面 4 が無いので 面 0 を選び 警告 1 件
    K->>P: Rebased 面 0
    S->>Q: Cue b9
    Q->>K: 無い面なので 番号だけ覚え 警告 1 件
```

差し替えの腕の中の順（`spawn_seriko` の `SerikoReplace::Balloon`）:

1. `forget_unkept`（残らないスコープの控えもここで消える）
2. `stop_slot_kind` と `rebase_balloon`（今のまま。前の面の番号で止めた記録を残すので、選び直しより先）
3. **`rebase_balloon_faces` で面を選び直し、替えたスコープごとに警告 1 件**
4. `replace_balloon_tables`
5. `rebased` が選んだ面で合図を出す（1 通に全スコープの面が載るので、別の面を出すフレームは挟まらない）
6. スコープごとに `on_surface_shown` と `refresh_replaced`（今のまま。`ScopeStates` の面が選んだ面になっているので、アニメーションもその面の定義で動く）

### 状態の移り変わり

控えは 1 スコープにつき「頼んだ面 r・前の面 s・最後が `\b[-1]` か h」。最初の `\b[n]`（n は 0 以上）で作り、それまでは無い。「面」は今ある欄 `ScopeStates::balloon`（無し・`Shown(n)`・`Hidden`）。

| 出来事 | 控え | 面 | 表示の指令 | 警告 |
|---|---|---|---|---|
| `\b[n]`・在る | r=n・s=n・h=偽 | `Shown(n)` | 今と同じ（同じ面なら 0 件） | 0 件 |
| `\b[n]`・無い | r=n・h=偽。s は今のまま（控えが無ければ 0 で作る） | 変えない（無しは無しのまま、`Hidden` は `Hidden` のまま） | 0 件 | 1 件 |
| `\b[-1]` | h=真。r と s は今のまま（控えが無ければ作らない） | `Hidden` | 今と同じ（下の「続けて隠す」） | 0 件 |
| `\b[n]`・在る面をまだ知らない | r=n・s=n・h=偽 | `Shown(n)` | 今と同じ | 0 件 |
| 在る面が届く（装着・スコープの追加） | s=選んだ面。前から知っているスコープでは変わらない | 変えない | 0 件 | 0 件 |
| 窓の知らせ（`note_stage`） | 変えない | 変えない | 今と同じ | 0 件 |
| 切り替え・h=偽 | s=選んだ面。r は今のまま | `Shown(s)` | `Rebased`（面 s） | r と s が違えば 1 件 |
| 切り替え・h=真 | 同上 | `Hidden` のまま | `Rebased`（面 s） | 同上 |
| 切り替え・控えが無い | 無いまま | 変えない | `Rebased`（面 0・今と同じ） | 0 件 |
| スコープが外れる | 在る面と控えを捨てる | 捨てる（今と同じ） | 今と同じ | 0 件 |

読み方の要点:

- **続けて 2 回の切り替え**: r を変えないので、2 回目のバルーンに r が在れば r が出る。警告は 0 件。バルーンの読み直しも同じ道を通る。
- **替えた後に、出ている面と同じ番号の `\b[n]`**: 例えば `\b[4]` が面 0 に替わった後の `\b[0]`。面は変わらないので `ShowBalloon` は 0 件で、r だけ 0 になる。同じ面を指し直したときの今の働き（ずれを戻す・止まった `always` を動かし直す）はそのまま当たる。まだ無い `\b[4]` なら警告 1 件だけ、在る `\b[2]` なら `ShowBalloon`（面 2）1 件。
- **最初の `\b` が無い面だったとき**: 面の欄を作らないので、面の番号は窓の知らせに従い続け、次の `\b[0]` が今までの「最初の `\b`」と同じに働く。
- **続けて隠す**: 今は、面が `Hidden` のままなら 2 度目の `\b[-1]` の指令を出さない。`\b[-1]\b[9]\b[-1]`（面 9 は無い）では、今は間の `\b[9]` が面を替えるので 2 度目も隠す指令が出る。無い面を除くとこれが消えるので、h が偽のときは面が `Hidden` でも指令を出す。`\b[-1]\b[-1]` は今と同じく 2 度目が 0 件。
- **`\b[-1]\b[9]` の後の切り替え**: 最後の `\b` は `\b[-1]` でないので、面は `Shown(s)` になりアニメーションも動く（要件 3.3）。窓を見せる指令は出さない。

### 無い面の `\b[ID]` が乱さないもの

`dispatch_message` の `\b` の腕で、`catch_up` より**前**に除いて戻る。そのため次のどれも呼ばれない: `catch_up`（時計を合図の時刻まで進める）・`on_surface_shown`（ずれを戻し、止まった `always` を動かし直す）・`on_surface_changed`（再生と引き金を捨てる）・`refresh`・`emit_display`。動いているアニメーションは次の刻みで今までどおり進む。合図を数える `observe_cue` は腕より前に在り、今と同じに働く。

### 装着の前と後の境目

`set_facts` は、本番では装着の済んだ時（`frame/attach.rs`）とスコープを足した時（`frame/scope_add.rs`）に呼ばれる。そこで `BalloonFaces` が列に入るので、要件 3.2・4.4 の「装着が済んだスコープ」は「その `\b` より前に面の集まりが届いているスコープ」になる。届く前の `\b` は今と同じ扱い。

届いたとき、前の面 s だけを選び直し、面の欄と表示は触らない。届く前の無い `\b[9]` で面の欄が `Shown(9)` になっていても、表示の層が実際に出している面は seriko には分からない。ここで欄を 0 に書き換えると、後の `\b[0]` が「同じ面」と見なされて指令が出なくなるおそれがある。

スコープを足すのは切り替えの相が「頼んだ段」の間は止まっているので、前のバルーンの集まりが新しい集まりを上書きすることは無い。

## Requirements Traceability

テストの記号は Testing Strategy のもの。

| Requirement | Summary | Components | Interfaces / Flows | テスト |
|---|---|---|---|---|
| 1.1 | 頼んだ面が在ればそれ | 面の選び直し | `rebase_balloon_faces` | A・C・D |
| 1.2 | 無ければ前の面 | 面の選び直し | 同上（`decide` の候補の 1 番目） | A・C・D |
| 1.3 | どちらも無ければ面 0 | 面の選び直し | 同上（候補の 2 番目） | A・C・D |
| 1.4 | 前のバルーンに在ったかに依らない・途中の `\b` でも絵が出る | 面の選び直し・無い面の除き方 | 列の順で判定するので、`Rebased` の面も後の `ShowBalloon` の面も必ず新しいバルーンに在る | B・C |
| 1.5 | スコープごと | 頼まれ方の控え | スコープを鍵にした表 | A・B・D |
| 1.6 | 最初のフレームから | `rebased` | 合図 1 通に選んだ面が載る | B・D |
| 1.7 | 隠れた窓を見せない | `rebased` | 見せる指令を足さない。表示の層の `apply_replace` は窓を見せずに絵だけ替える（今のまま）。隠れたスコープにも選んだ面を渡す | B |
| 2.1 | 3 つが同じ面 | 面の選び直し | `BalloonPropsTable::install` と同じ順 | C・D |
| 2.2 | `\b` が切り替えの前か後 | 無い面の除き方 | 列の順 | C・D |
| 2.3 | `\b` が切り替えの途中 | 無い面の除き方 | 両方に在る面は前でも後でも前の面になる。どちらにも無い面は前でも後でも面を変えない | C・D |
| 2.4 | 続けて 2 回 | 頼まれ方の控え | 頼んだ面を切り替えで変えない | A・C |
| 2.5 | `\b[-1]` の後 | 頼まれ方の控え・`rebased` | `\b[-1]` は頼んだ面・前の面を変えない | A・B・C |
| 2.6 | プロパティは変えない | （変更 0） | `BalloonPropsTable` に触らない | 既存のテスト |
| 3.1 | 替えた後の在る `\b` | `apply_balloon` | 今のまま | A・B・C |
| 3.2 | 無い `\b` は番号だけ覚える | 無い面の除き方 | `refuse_missing_balloon` | A・B・C・D |
| 3.3 | 出ている面の定義で動く | 面の選び直し | 面の欄を `Shown(s)` にしてから `refresh_replaced` | B |
| 3.4 | 在る `\b` と `\b[-1]` の表示は今のまま | `apply_balloon` | 続けて隠す時の指令を控えの h で保つ | A・既存のテスト |
| 3.5 | シェルは今のまま | （変更 0） | シェルの腕は添えた集まりを使わない | 既存のテスト |
| 4.1 | 切り替えの警告 | 記録 | `balloon_switch_face_fell_back` | B・D |
| 4.2 | 在れば 0 件 | 記録 | 選び直しが返した分だけ残す | B |
| 4.3 | 誤りの記録を残さない | 面の選び直し | 無い面が表示の層へ届かない | D |
| 4.4 | 無い `\b` の警告 | 記録 | `balloon_face_missing` | B |
| 5.1 | 場面のテスト | テスト A・B・C | 下の対応 | A・B・C |
| 5.2 | 通しのテスト | テスト D | 本物の seriko・橋渡し・切り替えの相 | D |
| 5.3 | 記録の件数 | テスト B | `log-capture-kit` | B |
| 5.4 | 互換の表 | 文書 | 8 節の 1 行 | 目視 |

## Components and Interfaces

| Component | 場所 | Intent | Req | 使うもの |
|---|---|---|---|---|
| 面の集まりの知らせ | `actor.rs`・`skin_facts.rs` | 在る面を合図と同じ列で届ける | 1.4・2.2・2.3・3.2 | `SkinFacts` |
| 頼まれ方の控えと面の選び直し | `state_balloon_face.rs`・`state.rs` | 頼んだ面・前の面を覚え、在る面を選ぶ | 1.1〜1.5・2.1〜2.5・3.1〜3.4 | `decide` |
| 無い面の除き方 | `actor.rs`（`\b` の腕） | 無い面で表示とアニメーションを動かさない | 3.2・4.4 | 上の控え |
| 合図の面 | `actor_shell_arm.rs`（`rebased`） | 選んだ面を全スコープ分載せる | 1.6・1.7・2.5 | 上の控え |
| 記録 | `actor_shell_arm.rs` | 警告 2 種 | 4.1〜4.4 | `tracing` |

### 面の集まりの知らせ

```rust
// actor.rs
pub enum SerikoMsg {
    /// 定義の差し替えの依頼と、差し替えの後の事実のバルーンの面の集まり。
    Replace {
        replace: Box<SerikoReplace>,
        balloon_faces: BTreeMap<ActorKey, BTreeSet<u32>>,
    },
    /// 今のバルーンに在る面の集まり（装着の時・スコープを足した時）。
    BalloonFaces(BTreeMap<ActorKey, BTreeSet<u32>>),
    // ほかは今のまま
}

// skin_facts.rs
impl SkinFacts {
    /// スコープごとのバルーンの面の集まり（空の集まりは入れない）。
    pub(crate) fn balloon_faces(&self) -> BTreeMap<ActorKey, BTreeSet<u32>>;
}
```

- `set_facts`: 今と同じく書き込みの鍵の中で置き場を替え、同じ鍵の中で `BalloonFaces` を送る。受け口が消えていれば `debug!` を残す（止まる途中に起こりうることなので、ほかの送り口と同じ）。戻り値は変えない。
- `send_replace`: 新しい事実から集まりを作り、依頼と同じ 1 通で送る。戻り値は変えない。
- 空の集まりを入れないのは、プロパティの表が空の束を受け付けないのに合わせるため。本番のバルーンは面 0 を必ず持つので、空になるのはテストの空の資産だけ。
- `handle_message` へ直に届いた `Replace` は、今と同じく `error!` 1 件で捨てる。
- シェルの差し替えは添えた集まりを使わない（バルーンは変わっていない）。

### 頼まれ方の控えと面の選び直し

```rust
// state.rs の ScopeStates に足す欄
balloon_faces: BTreeMap<ActorKey, BTreeSet<u32>>, // 無いスコープは「まだ知らない」
balloon_asks: BTreeMap<ActorKey, BalloonAsk>,

// state_balloon_face.rs
pub(super) struct BalloonAsk { pub(super) requested: u32, pub(super) selected: u32, pub(super) hidden: bool }

/// 切り替えで頼んだ面の代わりを選んだ 1 スコープ分。
pub(crate) struct BalloonFaceFallback { pub(crate) scope: ActorKey, pub(crate) missing: u32, pub(crate) to: u32 }

impl ScopeStates {
    /// 届いた集まりで前の面を選び直し、集まりを丸ごと入れ替える（届かなかったスコープは「まだ知らない」に戻る）。
    pub(crate) fn install_balloon_faces(&mut self, faces: BTreeMap<ActorKey, BTreeSet<u32>>) -> Vec<BalloonFaceFallback>;
    /// 切り替え: 選び直した上で、最後が `\b[-1]` でないスコープの面を選んだ面にする。
    pub(crate) fn rebase_balloon_faces(&mut self, faces: BTreeMap<ActorKey, BTreeSet<u32>>) -> Vec<BalloonFaceFallback>;
    /// 今のバルーンに `id` が無ければ番号だけ覚えて真を返す。在る・まだ知らないなら何もせず偽。
    pub(crate) fn refuse_missing_balloon(&mut self, scope: &ActorKey, id: u32) -> bool;
    /// 合図に載せる面（控えが無ければ 0）。
    pub(crate) fn selected_balloon_face(&self, scope: &ActorKey) -> u32;
}
```

**選び直しの決まり**（`install_balloon_faces`）: 集まりの届いたスコープの控えごとに `decide(requested, &[selected, 0], 集まり)` を引く。

| `decide` の答え | 前の面 | 返す値 |
|---|---|---|
| `Keep` | 頼んだ面 | 無し |
| `FallBack(to)` | `to` | `{ scope, missing: requested, to }` |
| `Hide` | 変えない（面 0 も無い時だけ。読み込みの段で断られるので本番では起きない） | 無し |

- 不変の条件: 集まりを知っているスコープでは、`selected` は必ずその集まりに在る。
- 装着・スコープの追加の腕は戻り値を使わない（切り替えではないので警告を残さない）。
- `rebase_balloon_faces` は面の欄を替えたら `touch_stage` を呼ぶ（進行が読む写しを古いままにしない）。
- 今ある公開の `rebase_balloon`（コマの進みを消す）は変えない。
- `apply_balloon`: `Show(id)` は、面が変わらない道も含めて控えを `{ id, id, 偽 }` にする。`Hide` は「面が `Hidden`、かつ控えが無いか h が真」のときだけ `Unchanged` を返す。ほかの答えは今のまま。
- `rebased` のバルーンは、`surface_id.or(Some(0))` の代わりに `Some(selected_balloon_face(scope))` を載せる。`\b[-1]` で隠れたスコープが 0 に落ちていたのも、これで揃う。

**プロパティの表との対応**

| | 表（`BalloonPropsTable`） | seriko |
|---|---|---|
| 頼んだ面 | `requested` | `BalloonAsk::requested` |
| 前の面 | `ScopeRow::selected` | `BalloonAsk::selected` |
| 在る `\b` | 両方を書く | 両方を書く |
| 無い `\b` | `requested` だけ | `requested` だけ |
| `\b[-1]` | 書かない | h だけ |
| 切り替え・追加 | `[requested, selected, 0]` の最初に在る物 | 同じ |
| 忘れる | `forget`＝窓を外した時・スコープの追加に失敗した時 | `retain_scopes`＝差し替えで残さない時（作成待ちのスコープも含む） |

2 つは別のスレッドに在り、表は合図の瞬間に、seriko は列の順で書く。1 つにまとめると、絵の順が表の時点に引きずられるか、プロパティがフレームを待つことになるので、まとめない。ずれはテスト C が捕まえる。

### 記録

| 事象 | 水準 | 欄 | 出る時 |
|---|---|---|---|
| `balloon_switch_face_fell_back` | `warn!` | `scope`・`missing`（頼んだ面）・`to`（出した面） | 切り替えで替えたスコープごとに 1 件。窓が見えていなくても残す |
| `balloon_face_missing` | `warn!` | `scope`・`face`（頼んだ面） | 装着の済んだスコープの無い `\b[ID]` 1 つにつき 1 件 |

文は日本語で、`log_shell_fallback` と同じ形にする。無い面の指令が表示の層へ行かなくなるので、今そこで出ている誤りの記録は出なくなる。strict で再生した台本では、今ある検出の記録も別に残る。

## Error Handling

- **seriko が止まっている**: `send_replace` は今と同じく偽を返し、切り替えの相が誤りを残す。`set_facts` は `debug!`。
- **選び直した後に表示の側で差し替えが失敗する**（荷物が見つからないなど）: seriko の面は戻さない。シェルの切り替えと同じ扱いで、失敗の記録は今ある物が残る。
- **面の集まりを知らないスコープ**: 今と同じ動き。記録は残さない。

## Testing Strategy

| 記号 | 置き場 | GPU | 確かめること |
|---|---|---|---|
| A | `state_balloon_face_tests.rs` | 不要 | 「状態の移り変わり」の表の各行。控え・面・指令を直に見る |
| B | `actor_balloon_face_tests.rs` | 不要 | 本物の seriko のスレッドを通した指令の列・アニメーション・記録の件数 |
| C | `balloon_face_agreement_tests.rs` | 不要 | 同じ入力での、seriko の `Rebased` の面と表の `num` の一致 |
| D | `frame/balloon_props_display_tests.rs` | 要る（同じファイルの今のテストと同じ） | 通し: 絵の面・面の定義・`num` の一致 |

### 要件 5.1 の場面との対応

| 場面 | テスト |
|---|---|
| 頼んだ面が在る／前の面へ／面 0 へ | A・C |
| 頼んだ面が前のバルーンにだけ在った | A・C・D |
| 複数のスコープで選ぶ面が違う | B・D |
| `\b` が一度も無い（面 0） | B・C |
| `\b[-1]` の後の切り替え | A・B・C |
| 続けて 2 回の切り替え | A・C |
| 切り替えの後の `\b[ID]`（在る面・無い面） | B・C |
| 切り替えの無いときの同じフレームの `\b[在る面]\b[無い面]` | B・D |

### テスト B の主な項目

- 面 4 の在るバルーンで `\b[4]` → 面 4 の無い集まりで `send_replace` → `Rebased` が面 0 を載せ、その後のコマが面 0 の定義のもの。
- 再生中の `runonce` と止まった `always` の面で無い `\b[9]` → 指令の増えは 0 件で、次の刻みのコマが `\b[9]` の無い時と同じ。
- `\b[-1]` の後の切り替え → `Rebased` は前の面を載せ、隠れている間のアニメーションの指令は 0 件（今のまま）。
- `\b[-1]\b[9]\b[-1]` → `HideBalloon` が 2 件。`\b[-1]\b[-1]` → 1 件。
- 差し替えの依頼の前に並んだ `\b[4]` は前のバルーンで、後に並んだ `\b[4]` は新しいバルーンで判定される。
- 記録: 替えたスコープで 1 件、替えないスコープで 0 件、無い `\b` 2 つで 2 件、集まりを知らないスコープで 0 件。seriko のスレッドは起こした側の記録の受け手を引き継ぐので、`log-capture-kit` の `capture` で数えられる。

### テスト C の作り

1 つの seriko（`spawn_seriko`＋`MockSurfaceOutput`）と 1 つの `BalloonPropsTable` を使い、1 つの筋書きに 1 スコープを割り当てる。筋書きは「面の集まり 3 種 `{0}`・`{0,2}`・`{0,2,4}` から 3 つ（最初・1 回目・2 回目の切り替え）」×「装着の後の `\b` を 0〜2 個」×「1 回目の切り替えの後の `\b` を 0〜1 個」。`\b` は 2・4・9・-1 の 4 種で、計 27×21×5＝2,835 通り。同じ `TalkCue` を `BalloonFaceCueSink` と `SerikoSink` の両方へ渡し、切り替えのたびに `install` と `send_replace` を同じ集まりで呼ぶ。seriko を閉じて待ち合わせてから、各 `Rebased` の面と、その時点で控えた `num` を比べる。要件 2.3 の途中の並びは、`send_replace` と `install` の間に `\b` を挟む別のテストで確かめる。窓ができる前に `\b` を 0〜2 個受けてから足されたスコープの並びも、同じ比べ方で別のテストにする（表は `install` が後から届くので最後の番号だけを覚え、seriko も同じになる）。

### テスト D の作り（要件 5.2）

今ある `Rig`・`booted`・`settle`・`assert_agrees` を使い、手で送っていた表示の指令を本物に替える。

1. `spawn_seriko` の出力を `PresentBridge::new(tx).with_swap_slot(slot)` にし、`wiring.rx` と `wiring.swap_slot`（弱い参照）をつなぐ。送り口を World へ据え、`set_facts(skin_facts_copy::copy(..))` を呼ぶ。
2. `\b` を `BalloonFaceCueSink` と `SerikoSink` の両方へ渡す。
3. `SkinSwitchStage::Waiting` の印を、切れ目の返事と、`build_balloon_assets` で作った資産が届いた状態で置き、フレームの時刻 `FrameTime` を入れて本物の `run_switch_phase` を 1 回回す（`commit` → `send_replace`）。
4. seriko を閉じて待ち合わせる。ここで全部の指令が列に並ぶので、待ち時間や時刻に頼らない。
5. `settle` の後、スコープごとに表示の今の面・`balloon_faces`・`num` を比べる（書字方向と書ける範囲も `assert_agrees` が見る）。

場面: ⑴ `\b[2]` → 面 0 だけのバルーン＝面 0・警告 1 件・誤り 0 件、スコープ 1 は面 0 のまま警告 0 件。⑵ `\b[2]\b[9]` → 面 0・2 の別のバルーン＝面 2。⑶ ⑵ の `\b[9]` を手順 3 と 4 の間へ＝面 2。⑷ 切り替え無しで `\b[2]\b[9]`＝面 2。

### 今あるテストへの影響

- `actor_replace_tests.rs` の `SerikoMsg::Replace` を手で組む 1 か所は、形が変わるので直す。
- 空の事実を渡す差し替えのテストは「まだ知らない」になり、答えは変わらない見込み。
- 同じファイルの今のテスト（`request_switch` で手で送る物）は seriko を使わないので残す。

## 文書

`doc/COMPAT_ARCHITECTURE.md` 8 節「バルーンの切り替えで絵・定義・プロパティを同じ面に揃えること」の行:

- 2 列目の最後の文（頼んだ面が新しいバルーンにも無いときに絵が出ない振る舞いは変えない）を、「頼んだ面が新しいバルーンに無いときも、この順で選んだ面の絵が出る。今のバルーンに無い面を頼む `\b[ID]` は出ている面を変えず、頼んだ番号だけを次の切り替えのために覚える」に替える。
- 4 列目に `balloon-switch-missing-face` を足す。

## 設計ディスカッションへ渡す点

仮定を置いて書き進めた。答えで作業が変わるものだけを挙げる。

1. **装着の前に `\b[在る面]\b[無い面]` が続けて出て、その後 `\b` の無いまま切り替えたとき**: 起動のときから在るスコープでは、プロパティの表が装着の前に面を知っている（`prefill_boot_props`）ので前の面は「在る面」、seriko は最後の番号しか覚えないので面 0 になり、切り替えの後も食い違う。仮定: 範囲の外（「装着が済む前に出た、無い面を頼む `\b[ID]` の扱いは今のまま」）。直すなら、起動の結線から seriko へ最初の集まりを先に渡す必要があり、触るファイルが `areka-runtime` へ広がる。
2. **`\b[-1]` の後の無い `\b[9]`**: 隠れたままにする。ただし「最後の `\b` は `\b[-1]` でない」と数えるので、その後の切り替えではアニメーションが動く。仮定: 要件 3.3 の文のとおり。
3. **新しいファイル `state_balloon_face.rs`**: C42 の約束の一覧に無いが、ほかの 5 本と重ならない。仮定: 足してよい。
