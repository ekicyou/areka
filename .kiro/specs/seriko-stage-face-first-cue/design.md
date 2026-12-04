# 設計: seriko-stage-face-first-cue

## Overview

**目的**: 窓の知らせで面 n が見えているスコープへ、台本が最初に `\b[n]`（同じ番号）を書いたとき、バルーンのアニメーションを頭からやり直さないようにする。2 回目以降の同じ番号の指し直しと、窓の知らせの同じ番号は既に「構え直さない」ので、最初の 1 回だけが例外になっている食い違いを消す。

**利用者**: ゴーストの作者。装着でバルーンはどのスコープも面 0 で始まるので、実際に当たるのは「起動後にスコープが最初に受ける `\b[0]`」である。

**変わること**: `ScopeStates::apply_balloon` の「同じ面か」の判定を、`\b` の記録だけでなく、記録が無ければ知らせの面とも比べる形に替える。この場面では `\b[n]` を記録しつつ「変わらない」を返すので、`actor.rs` の `\b` の経路は指し直しと同じ道を通る。製品のコードの変更は `state.rs` の数行と公開の doc コメントだけで、残りは決定論のテストと §8 の 1 行である。

### Goals
- 知らせの面と同じ番号の最初の `\b[n]` を、指し直しと同じ結果にする（構え直さない・止めた記録を出さない・欄を消さない・出る指令も同じ）。
- この場面の外の `\b` の扱い（知らせの前の最初の `\b[n]`・違う番号・`\b[-1]`・指し直し・`\b` の後の知らせ）を今のまま保つ。
- 振る舞いを決定論のテストで固定し、`doc/COMPAT_ARCHITECTURE.md` §8 に 1 行で記録する。

### Non-Goals
- 窓の知らせの形（`StageNote`・`StageFace`）と、表示の層が知らせを送る時機・中身。
- 知らせの面の番号の変化を面の切り替えとして扱う決め（完了 `seriko-trigger-lottery-gaps` の D8）。
- シェルの `\s[番号]`（`ScopeStates::apply`）の扱い。
- SSP の測り（バルーンに SERIKO が無く、同じ場面が無い）。

## Boundary Commitments

### This Spec Owns
- `ScopeStates::apply_balloon` の `SurfaceTarget::Show(id)` の腕の「同じ面か」の判定と、その doc コメント。
- この場面と隣り合う場面の決定論のテスト（`state_stage_tests.rs`・`actor_stage_close_tests.rs` への追加）。
- `doc/COMPAT_ARCHITECTURE.md` §8 の表の 1 行。

### Out of Boundary
- `note_stage`・`StageFace`・`BalloonWindow`・`balloon_face` の中身（読むだけで変えない）。
- `actor.rs` の `\b` の経路・`on_stage`・`on_surface_shown`・`leaving`（振る舞いは変えない。`ApplyOutcome` の値で道が分かれるのをそのまま使う。要件 5.1 のとおりコメントも含めて触らない＝下の「実装の注意」）。
- `LoopRuntime`（`looper*.rs`・`parts*.rs`）の構え直し・後始末・止めた記録の決まり。
- `areka-runtime`・`areka-emo-present`・`areka` ほか、`crates/areka-seriko` の外の crate。完了した spec の文書。

### Allowed Dependencies
- `state.rs` の私有の `balloon_face`（`\b` の記録が在ればそれ、`Hidden` は面なし、無ければ知らせの面）を `apply_balloon` から呼ぶ。新しい型・新しい公開の口は作らない。
- テストは同じ crate の既存の足場（`ActorRig`・`capture_logs`・`counting_rng`・`at_ms`・`table_of`・`on_top_and_part`・`on_face1`・`stop_lines`・`run_ticks`・`run_ticks_top`）だけを使う。
- `Cargo.toml`・`Cargo.lock` の依存は変えない。

### Revalidation Triggers
- `balloon_face` の意味（`\b` の記録と知らせの面の優先）が変わるとき。
- `note_stage` が `self.balloon` を書くようになる、または `StageFace::Explicit` の条件が変わるとき。
- 表示の層が、`\b` を受けていないスコープの面を seriko の指令以外で変えるようになるとき（知らせの面と表示の層の面がずれうるので、この場面で指令を省く前提が崩れる）。
- バルーンの表に SERIKO の語（`runonce`・`periodic`・`talk`・抽選）を持ち込む変更（今は合成の surfaces.txt が element0 を 1 つ置くだけで、この決めの見た目の差は表に語が入って初めて現れる）。

## Architecture

### Existing Architecture Analysis

- `\b[番号]` の経路（`actor.rs` の `CueCommand::BalloonSurface` の腕）は、`catch_up` → `leaving` → `states.apply_balloon` → `on_surface_shown` → （`Changed` のときだけ）`on_surface_changed` と `refresh` の順に進む。
- `apply_balloon` が `Unchanged` を返すと、`on_surface_shown` が `caught`（出来事の時刻まで進めた絵）か、止めた `always` を始め直した絵だけを出す。これが指し直し（要件 1.4）の「構え直さない」の実体である。
- 今の `apply_balloon` は `self.balloon`（`\b` の記録）だけを見るので、記録の無いスコープの最初の `\b[n]` はいつも `Changed` になり、知らせで入った面 n の再生を捨てて構え直す。
- `balloon_face` は既に「`\b` の記録が無ければ知らせの面」を返しており、`surface_of`・`stage_slots`・`leaving` がこれを使う。`apply_balloon` だけがこの「今の面」と違う物差しで比べている。

### Architecture Pattern & Boundary Map

既存の層をそのまま使う。判定を状態の層の 1 か所（`apply_balloon`）へ置き、actor は `ApplyOutcome` の値で道を選ぶだけ、という今の分担を崩さない。

```mermaid
flowchart TD
    Cue[台本の b 番号 n] --> Actor[actor の BalloonSurface の腕]
    Actor --> CatchUp[catch_up で出来事の時刻まで進める]
    CatchUp --> Apply[ScopeStates apply_balloon]
    Apply --> Face{balloon_face は n か}
    Face -->|はい| Record[b の記録を Shown n にして Unchanged]
    Face -->|いいえ| Change[Shown n を記録し欄を消して Changed]
    Record --> Shown[on_surface_shown だけ 指し直しと同じ]
    Change --> Rearm[on_surface_changed と refresh で構え直す]
```

- 採る形: 状態の層の判定を「今の面」の物差しへそろえる（研究の P1-A）。
- 一番上と部品: どちらも同じ `ApplyOutcome` に従うので、食い違いが生じない（要件 2.5）。
- 新しい部品: 無い。

### Technology Stack

| 層 | 選んだもの | この機能での役割 | 備考 |
|---|---|---|---|
| 状態の層 | `areka-seriko` の `ScopeStates`（Rust・既存） | 「同じ面か」の判定 | 新しい依存なし |
| テスト | 同じ crate の単体テスト・注入した時刻（`dola::time::testing`） | 振る舞いの固定 | 実時計を読まない |

## File Structure Plan

### Modified Files
- `crates/areka-seriko/src/state.rs` — `apply_balloon` の `Show(id)` の腕の判定を `self.balloon_face(scope) == Some(id)` に替え、同じなら `self.balloon` へ `Shown(id)` を入れて `Unchanged` を返す（欄 `pattern_states` は消さない）。`apply_balloon` の doc コメントの箇条を新しい判定に合わせる。
- `crates/areka-seriko/src/state_stage_tests.rs` — 状態の層のテストを足す（下の「テストの方針」の S1〜S3）。
- `crates/areka-seriko/src/actor_stage_close_tests.rs` — actor の経路のテストを足す（下の A1〜A3）。足した後も 1,000 行の目安の内（今 474 行・足す見込み 150 行前後）。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の表に 1 行を足す。置き場所は「`\b[番号]` を受けていないスコープで、窓の知らせのバルーンの面の番号が替わったとき」の行の直後（同じウェーブの他の spec が表の末尾へ足す行と同じ位置で重ならないため）。

`actor.rs` は触らない（差分 0 行・要件 5.1）。新しいファイルは作らない。

## System Flows

| 場面 | `self.balloon`（前） | 知らせの面 | `balloon_face` | 答え | 結果 |
|---|---|---|---|---|---|
| 知らせの前の最初の `\b[n]`（1.1） | 無い | 無い | `None` | `Changed` | 今のまま構える |
| 知らせの面 n と違う最初の `\b[m]`（1.2） | 無い | n | `Some(n)` | `Changed` | 今のまま切り替え＋止めた記録 |
| 最初の `\b[-1]`（1.3） | 無い | n | — | `Changed`（`Hide` の腕は変えない） | 今のまま隠す |
| 指し直し `\b[n]`（1.4） | `Shown(n)` | 任意 | `Some(n)` | `Unchanged` | 今のまま |
| `\b[-1]` の後の `\b[n]` | `Hidden` | n | `None` | `Changed` | 今のまま構える |
| **知らせの面 n と同じ最初の `\b[n]`（2.1）** | 無い | n（開いていても閉じていても） | `Some(n)` | **`Unchanged`**（`Shown(n)` は記録する） | **指し直しと同じ** |

場面の後のスコープは `self.balloon` に記録を持つので、続く知らせは `StageFace::Explicit` になり、知らせの面の番号で構え直さない（要件 2.3・1.5）。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ・テスト |
|---|---|---|---|---|
| 1.1 | 知らせの前の最初の `\b[n]` は構える | `apply_balloon` | `balloon_face` が `None` → `Changed` | 表の 1 行目・A2 |
| 1.2 | 違う番号の最初の `\b[m]` は切り替え＋止めた記録 | `apply_balloon`・既存の `leaving` | `Some(n) != Some(m)` → `Changed` | 表の 2 行目・S2・A3 |
| 1.3 | 最初の `\b[-1]` は隠す | `apply_balloon` の `Hide` の腕（変えない） | — | 既存 `balloon_hide_cue_leaves_no_face`・S2 |
| 1.4 | 指し直しは構え直さない | `apply_balloon` | `Shown(n)` → `Unchanged` | 既存 `balloon_cue_to_the_same_face_does_not_rearm` |
| 1.5 | `\b` の後の知らせは構え直さない | 既存 `note_stage` の `Explicit` | — | 既存 `noted_face_change_after_a_balloon_cue_does_not_rearm`・`same_noted_face_and_noted_change_after_a_cue_log_no_stop` |
| 1.6 | 他のスコープを変えない | `ScopeStates`（スコープの鍵で分かれる） | `balloon_face(scope)` はそのスコープだけを読む | S2 |
| 2.1 | 場面は指し直しと同じ結果 | `apply_balloon` | `Unchanged` → `on_surface_shown` だけ | 表の最終行・A1 |
| 2.2 | 止めた記録を出さず欄を消さない | `apply_balloon`（`pattern_states` を消さない） | — | S1・A1 |
| 2.3 | 場面の後の知らせは構え直さない | `apply_balloon` が `Shown(n)` を記録 → `note_stage` が `Explicit` | — | S1・既存 `same_noted_face_and_noted_change_after_a_cue_log_no_stop` の後半 |
| 2.4 | 番号だけで比べる（閉じた知らせでも） | `balloon_face`（開け閉めを見ない） | — | S3・既存 `window_notice_uses_the_time_it_carries` |
| 2.5 | 一番上と部品を同じ決まりで | `ApplyOutcome` 1 つで両方が分かれる | — | A1（`on_top_and_part`） |
| 3.1 | 場面のテスト | — | — | A1 |
| 3.2 | 1.1・1.2 のテスト | — | — | A2・A3 |
| 3.3 | 2.3 のテスト | — | — | S1・既存 `same_noted_face_and_noted_change_after_a_cue_log_no_stop` |
| 3.4 | 注入した時刻 | テストの足場 | `at_ms`・`rig.tick` | 全テスト |
| 3.5 | 他の期待値と乱数を変えない | — | — | `cargo test -p areka-seriko` の既存テストが全部そのまま通る（設計の段で確かめ済み） |
| 3.6 | 変える期待値は場面のテストだけ | — | — | 変わる既存の期待値は 0 件（設計の段で確かめ済み） |
| 4.1 | §8 に 1 行（項目・裁量・根拠・出典 spec） | `doc/COMPAT_ARCHITECTURE.md` | — | 下の「§8 の行」 |
| 4.2 | 根拠にそろえる理由と SSP を測らないこと | 同上 | — | 「§8 の行」の根拠の欄 |
| 4.3 | 根拠に起動後の最初の `\b[0]` の例 | 同上 | — | 「§8 の行」の根拠の欄 |
| 4.4 | 完了した spec の文書を直さない | 同上 | — | 「§8 の行」の末尾・Out of Boundary |
| 5.1 | コードは `crates/areka-seriko` の中だけ | File Structure Plan | — | `state.rs`・2 つのテストのファイルだけ（`actor.rs` は触らない）・「crate の外への影響」 |
| 5.2 | 文書は §8 の 1 行だけ | File Structure Plan | — | `doc/COMPAT_ARCHITECTURE.md` の 1 行 |
| 5.3 | `Cargo.lock`・他の crate・依存に触らない | Allowed Dependencies | — | 新しい依存なし |
| 5.4 | 窓の知らせの形を変えない | Out of Boundary | — | `StageNote`・`StageFace`・`note_stage` は読むだけ |

## Components and Interfaces

| 部品 | 層 | 意図 | 要件 | 依存 |
|---|---|---|---|---|
| `ScopeStates::apply_balloon` | 状態の層（`state.rs`） | `\b[番号]` を記録し、今の面が替わったかを返す | 1.1〜1.4・1.6・2.1〜2.5 | `balloon_face`（私有・既存） |

### 状態の層

#### `ScopeStates::apply_balloon`

| 欄 | 中身 |
|---|---|
| 意図 | 1 つの解決済みバルーン面指令をスコープへ適用し、今の面が替わったときだけ指令を返す |
| 要件 | 1.1〜1.4・1.6・2.1〜2.5 |

**責務と制約**
- 「同じ面か」の物差しは `balloon_face(scope)`（`\b` の記録が在ればそれ・`Hidden` は面なし・無ければ知らせの面）とする。`surface_of`・`stage_slots`・`leaving` と同じ物差しである。
- 同じなら、`self.balloon` に `Shown(id)` を入れて `Unchanged` を返す。入れる理由は 2 つ: 続く知らせを `Explicit` にする（要件 2.3）・抽選の対象の列挙（`shown_slots`）を今と同じ時点から入れる（要件 3.5）。
- 同じでなければ今のまま（`Shown(id)` を入れ、バルーンの欄を消し、空の pattern の `ShowBalloon` を `Changed` で返す）。
- `Hide`・`Unresolved` の腕は変えない。

**契約**: サービスの口 [x]

```rust
pub fn apply_balloon(&mut self, scope: &ActorKey, target: SurfaceTarget) -> ApplyOutcome
```
- 事前条件: なし（今と同じ）。
- 事後条件（`Show(id)`）: いつも `self.balloon[scope] == Shown(id)`。`balloon_face(scope)` が呼ぶ前に `Some(id)` なら `Unchanged` で欄はそのまま、そうでなければ `Changed(ShowBalloon { surface_id: id, pattern: 空 })` で欄は空。
- 不変条件: 他のスコープの記録・欄・知らせの記録 `balloon_windows` に触らない。

**実装の注意**
- doc の前置きの段落の「状態が実際に変化したときだけ発行すべき `DisplayCommand` を `Changed` で返す」を「今の面が替わったときだけ…」に直す（場面では `\b` の記録が「無い」から `Shown(n)` へ変わるのに `Unchanged` を返すため、「状態」のままでは食い違う）。同じ `state.rs` の `ApplyOutcome` の doc の `Changed` の箇条（「状態が実際に変化した」）も「今の面が替わった」に直す（シェルの `apply` では状態と今の面が一致するので、シェルの意味は変わらない）。`actor.rs` の `apply_balloon` を呼ぶ行のコメント（「状態が実際に変化したときだけ…」）は `ApplyOutcome` の定義を指す語として読めるので、要件 5.1 に従い直さない。
- doc コメントの箇条（「現状が既に `Shown(id)` → `Unchanged`」）を、「今の面（`\b` の記録が無ければ窓の知らせの面）が既に `id` → `\b` の記録だけ入れて `Unchanged`」に直す。公開の doc の 1 行目は今のまま。
- 本文のコメントは、`Unchanged` なのに記録を入れる理由が読めないときだけ 1 行（続く知らせを `\b` を受けたスコープとして扱うため）。spec 名・要件の番号はコードにもテストの名前にも書かない。
- `leaving` は `apply_balloon` の前に呼ばれ、場面でも `(n, SurfaceChanged)` を返すが、`Unchanged` の道では使われないので変えない。

## Data Models

新しい型・欄は無い。`ScopeStates` の持ち物の書き手が 1 つ増えるだけである。

| 持ち物 | 今の書き手 | この spec の後 |
|---|---|---|
| `balloon`（`\b` の記録） | `apply_balloon`（`Changed` のときだけ実際に変わる） | `apply_balloon`（場面では `Unchanged` でも `Shown(n)` を入れる） |
| `pattern_states` のバルーンの欄 | `apply_balloon` の `Changed`・`note_stage` の `Changed`・`commit_pattern` ほか | 場面では消さない |
| `balloon_windows` | `note_stage` | 変えない（`apply_balloon` は読むだけ） |

## Error Handling

新しい失敗の経路は無い。名前形・壊れた数値の `\b` は今のまま actor が `debug!`／`error!`＋skip する（`apply_balloon` まで来ない）。止めた記録（`stop_log.rs`）は、場面では `on_surface_changed` を通らないので出ない。これは要件 2.2 の求める振る舞いで、黙った失敗ではない（再生は捨てていない）。

## Testing Strategy

どのテストも刻みと出来事の時刻を `at_ms` などで注入し、実時計を読まない（要件 3.4）。テストの名前・コメントに spec 名・要件の番号を書かない。

### 状態の層（`state_stage_tests.rs`）
- **S1** 知らせの面 3 のスコープへ最初の `Show(3)`: `Unchanged` を返す・前に `commit_pattern` で入れたバルーンの欄が残る・`shown_slots` に `(scope, Balloon, 3)` が入る・続く `note_stage`（面 4）が `StageFace::Explicit` を返し欄を消さない（要件 2.1・2.2・2.3・3.3）。
- **S2** 隣り合う場面: 知らせの面 3 のスコープへ最初の `Show(4)` は `Changed` で欄が空になる／最初の `Hide` は `Changed(HideBalloon)`／`Hide` の後の `Show(3)` は `Changed`／知らせの無い別のスコープへの最初の `Show(3)` は `Changed` で、知らせのあるスコープの記録と欄は変わらない（要件 1.2・1.3・1.6）。
- **S3** 閉じた知らせ（`open: false`・面 3）の後の最初の `Show(3)` も `Unchanged`（要件 2.4）。

### actor の経路（`actor_stage_close_tests.rs`）
- **A1** 場面（一番上と部品）: `on_top_and_part(WORDS)` の表で知らせ（開・面 1・1000）→ 刻み 1050〜1500 → 最初の `\b[1]`（1600）。確かめること: (a) 止めた記録の行（`stop_lines`）が 0 行、(b) `\b[1]` で出る指令は高々 1 件で、その欄は表から求めた 1600 の時点の明示の値（`catch_up` の絵）。その後の刻み（2000・3050・3150 など）の欄は、1600 に `\b[1]` の代わりに刻みを 1 つ入れる双子の回と同じ（`catch_up` は持っている絵を出来事の時刻まで進める＝その時刻の刻みと同じ働きで、`last_seen` も抽選の境も動かさないので、構え直していなければ後の刻みはその時刻に刻んだ回と一致する。1600 に何も流さない回とは、1600 の絵を先に出した分だけ 2000 の刻みが食い違う。要件 2.1 の「出る表示の指令とコマも指し直しと同じ」をこれで固定する）。主な判定は (a)(c)(d) の明示の値に置き、(b) の双子が一致しなければ比べる相手を替えずに原因を調べる、(c) `periodic,2` が起点 1000 から 2 秒の 3000 で鳴る（3050 の欄に `(1, 111)`。1600 で構え直していれば 3600 まで鳴らない）、(d) 1600 より後に `runonce` の頭のコマ 101 が出ない、(e) `run_ticks` が毎刻み一番上と部品の欄の一致を確かめる（要件 2.1・2.2・2.5・3.1）。
- **A2** 知らせの前の最初の `\b[n]`: `FACES` の表で `\b[1]`（1000）の指令の一番上に `runonce` の頭 `(0, 401)` が出て、`periodic,1` が 2000 で鳴る（要件 1.1・3.2）。
- **A3** 知らせと違う番号の最初の `\b[m]`: `on_face1()`（知らせで面 1・刻み 2150）→ 最初の `\b[2]`（2190）。止めた記録が 2 行（animation 1 と 2・`seriko: loop 停止（面の切り替えで捨てた）`・`slot=Balloon`）、指令の一番上は `(0, 501)`、`periodic` の起点が 2190（3190 の後の刻みで鳴る）（要件 1.2・3.2）。既存の `noted_face_change_logs_one_stop_per_playing_animation_and_restarts_at_the_note_time` と同じ足場で、出来事だけを `\b` に替えた形。

### 既存のテストで固定済みのもの（足さない）
- 指し直し（1.4）: `balloon_cue_to_the_same_face_does_not_rearm`。
- `\b` の後の知らせ（1.5・2.3）: `same_noted_face_and_noted_change_after_a_cue_log_no_stop` の後半は `on_face1()` → `\b[1]`（2190）→ 知らせ（面 2）で、この spec の後はちょうど「場面の後の知らせ」を踏む。期待値（指令 0 件・記録 0 行）は変わらない。
- 閉じた知らせの面と同じ `\b[0]`（2.4）: `actor_event_time_tests::window_notice_uses_the_time_it_carries`（閉じた知らせ・面 0 → `\b[0]` → 開いた知らせ）。この spec の判定を入れても期待値（102 が刻み 1128〜1208）は動かない（設計の段で確かめ済み）。

### 回帰
- `cargo test -p areka-seriko` の全部（要件 3.5・3.6）。crate の外のテストは変えず、走らせる必要も無い（下の「crate の外への影響」）。

## crate の外への影響（設計の段で確かめた事実）

- `crates/areka-seriko` の外で `BalloonSurface` を seriko の actor へ流して指令を数えるテストは `areka-runtime` の `film_playback_e2e_tests.rs` の 2 本だけで、どちらも知らせより前に最初の `\b` を送る（要件 1.1 の経路）。`receivers_follow_place_tests.rs` は名前形の `\b`、`crates/areka` の `spine_display_tests`・`spine_text_scale_tests` は `\b[-1]` が先、`strict_judges_tests` は seriko を通らず合図の数だけを数える。よって「装着 → 面 0 の知らせ → 最初の `\b[0]`」を通って指令を数える crate の外のテストは無く、要件 5.1 と衝突しない。
- 本番の表示の層: 場面で出なくなるのは同じ面の空 pattern の `ShowBalloon` 1 件（表示の層ではコマ送り扱い）だけで、今のバルーンの表は SERIKO の語を持たないので見た目は変わらない。`\b` を受けていないスコープの表示の層の面は seriko の指令とバルーンの差し替え（今の面か 0）でしか変わらないので、知らせの面と表示の層の面はずれない（指令を省いても面がずれたまま残る場面は無い）。

## §8 の行

置き場所: §8 の表の「`\b[番号]` を受けていないスコープで、窓の知らせのバルーンの面の番号が替わったとき」の行の直後に 1 行。中身の骨子（文言は実装の段で整える）:

| 項目 | 裁量 | 根拠 | 出典 spec |
|---|---|---|---|
| `\b[番号]` を受けていないスコープで、窓の知らせで見えている面と同じ番号の最初の `\b[番号]` | 同じ番号の指し直しと同じに扱い、構え直さない（`runonce` は鳴り直さず、`periodic` の起点も再生中のコマも今のまま・止めた記録も出さない）。窓が閉じていると知らせていても番号だけで決める | 正典は黙っている・同じ番号の指し直しと窓の知らせの同じ番号は既に構え直さないので、最初の 1 回だけ頭からやり直す理由が無い。装着でバルーンはどのスコープも面 0 で始まるので、実際に当たるのは起動後にスコープが最初に受ける `\b[0]`。SSP は測っていない（ukadoc のバルーンの設定に SERIKO も surfaces.txt も無く、SSP に同じ場面が無い） | seriko-stage-face-first-cue |

要件 4.4 のとおり、完了した spec の文書と §8 の他の行は直さない。

## リスク

| リスク | 見込み | 手当て |
|---|---|---|
| 表示の層の面と知らせの面がずれていて、省いた `ShowBalloon` が面を直す役をしていた | 低（`\b` の無いスコープの表示の層の面は seriko の指令と差し替えでしか変わらない） | Revalidation Triggers に「表示の層が seriko の指令以外で面を変えるようになるとき」を載せる |
| 場面での抽選の乱数の引き方が今と変わる（構え直さないので `\b` の時刻に引き直さない） | 意図どおり（要件 2.1 で指し直しと同じ） | 今の本番の表に抽選の語は無い。場面に関わらない抽選のテスト（`window_notes_do_not_change_the_lottery_draw_*`）は変わらないことを確かめ済み |
