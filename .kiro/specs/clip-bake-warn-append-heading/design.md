# 設計書: clip-bake-warn-append-heading

## Overview

**Purpose**: element定義の `--clipping` の矩形が画像とまったく重ならないとき、焼く段（`areka-emo-atlas`）が使い場所ごとに出す `warn!` の見出しを、その element定義が書かれたブレスの頭（`surface` か `surface.append`）で出す。ゴーストの作者は、`surface.append*`ブレスに書いた誤りを `surface.append5` の見出しから迷わず探し当てられる。

**Users**: シェルを書くゴーストの作者（記録から `surfaces.txt` の直す行を探す）と、ログを読む開発者。

**Impact**: 焼く段に渡す面の組 `SurfaceSet` に「`surface.append*`ブレスから写した面の番号の範囲」を表す公開の項 `appends` を 1 つ足す。焼く段はこの範囲で見出しの頭を選ぶ。焼く一覧を組む `areka-emo-present` の `build_core` が範囲を入れ、ほかの 20 か所の字面は空の範囲を入れる。記録の持ち主・target・文言・件数・黙らせ方・描画は変えない。

### Goals
- `surface.append*`ブレスの行の重ならない矩形の記録が `surface.append` ＋記述子の見出しで出る（1.1・1.3・1.4）。
- `surface*`ブレスの行の記録は今のまま `surface` ＋記述子で出る（1.2）。
- 見出しの値のほかは、記録の段・件数・項目・文言・target・黙らせ方を変えない（2.1〜2.4）。焼く結果を変えない（3.1・3.2）。
- 上の決めを決定論のテストで固める（5.1・5.2）。

### Non-Goals
- 読み込みの段の記録（`areka-parsers` の `ShellIssue::ElementOption`・すでに正しい）。
- 見出しの記述子の綴り（`N`・`N,M`・`N-M`・`!N`・`!N-M`・原文との違い・空白・64 字の切り詰め）。
- `--clipping` の読み・束縛・切り抜き・描画。焼く段のほかの `warn!`。
- `doc/COMPAT_ARCHITECTURE.md` §8 への書き足し（見出しの形は正典に関わらない）。

## Boundary Commitments

### This Spec Owns
- 焼く段の「`--clipping` の矩形が画像と重ならない」記録の見出しの頭の選び方（`clip.rs` の `clip_uses` と `heading`）。
- `SurfaceSet` の新しい公開の項 `appends`（意味・既定の値＝空の範囲・読み手は見出しだけ）。
- 製品の焼く一覧を組む所（`shell_target.rs` の `build_core`）が `appends` に入れる範囲の値。
- `SurfaceSet {` を字面で組む残り 20 か所への空の範囲の書き足し（製品 1・テスト 19）。
- 1.1〜1.4・2.1〜2.3 を固める決定論のテスト。

### Out of Boundary
- `shell_target.rs` の焼く一覧の並び（`surface*` → `surface.append*` → 土台に使う画像の面）と、画像でない element を外す `retain`。本 spec は並びを読むだけで変えない。
- `shell_target.rs` の読み込みの段の記録を 1 件 1 行で出す繰り返し。
- `heading` の記述子の綴り（腕の形・`,` のつなぎ・`#[non_exhaustive]` の `Debug` の腕）。
- `Records`・`LoadRecords`（黙らせ方）と `bake`・`bake_with_limits`・`bake_quiet` の入口の形。`BakeResult` の形。
- `areka-parsers` の `Surface`・`SurfaceAppend`・`AppendTarget`（読み込みの段の型）。

### Allowed Dependencies
- `areka-emo-atlas` は今までどおり `areka-parsers::shell` の型だけを読む。新しい項の型は `std::ops::Range<usize>`（標準ライブラリ）。外のクレートは足さず、`Cargo.lock` に触らない。
- `areka-emo-present` は `areka-emo-atlas` の公開の `SurfaceSet` を組む（今までどおり）。依存の向き（parsers → atlas → compose → present）は変えない。
- テストは各 crate の既存の `[dev-dependencies]`（`log-capture-kit`）と既存の助け手だけを使う。

### Revalidation Triggers
- `build_core` で `surface.append*` の面を足す所を 1 回の `extend` でなくする変更（足す所を分ける・間に別の面を挟む等）は、範囲を取る所を合わせて直す。
- `SurfaceSet` を字面で組む所を新しく足す spec（同じウェーブなら `multi-ghost-runtime` ほか）は `appends` を書く必要がある（コンパイラが知らせる）。
- `SurfaceSet` に別の組（バルーン等）の `surface.append*` を載せる変更は、その組の範囲を自分で入れる。
- `clip.rs` の見出しをほかの記録でも使う変更は、`appends` の読み手が増えるので項の説明を見直す。

## Architecture

### Existing Architecture Analysis
- 焼く一覧は `build_core` が `shell.surfaces`（`[0, n)`）→ `shell.appends` を素の `Surface` に写した面（`[n, n+m)`）→ `base_images.used` の土台の面（`[n+m, …)`）の順に 1 本へつなぎ、`SurfaceSet` 1 つで `bake_with_limits` か `bake_quiet` に渡す。`retain` は面の中の element を外すだけで、面の数と並びは変えない。
- 焼く段は `bake_core` で `clip::clip_uses(sets)` を作り、`clip::append_views` が重ならない使い場所に `records.emits()` のときだけ `warn!(target: "areka_emo_atlas", dir, heading, element, clip, image_w, image_h, …)` を 1 件出す。`heading` は面の `targets` から `surface{記述子}` を組むので、append の面を見分けられない。これが不具合の根である。
- `SurfaceSet` は 3 つの `pub` 項を持ち、呼び手は構造体の字面で組む（`Default`・`..` の補いは無い）。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Parsers[areka-parsers Shell] --> BuildCore[present build_core]
    BuildCore -->|SurfaceSet with appends range| Bake[atlas bake_core]
    Bake --> ClipUses[clip_uses]
    ClipUses -->|heading prefix by range| AppendViews[append_views]
    AppendViews -->|warn target areka_emo_atlas| Log[tracing]
    OtherCallers[other SurfaceSet builders] -->|empty range| Bake
```

**Architecture Integration**:
- **選んだ形（案 A・項の形は A-1）**: 面の組が「どの面が `surface.append*` から来たか」を範囲で運び、記録の持ち主の焼く段が見出しを組む。焼く一覧を知る呼び手が範囲を入れ、焼く段はそれを読むだけ。
- **記録の持ち主は変わらない**: `warn!` を出すのは今までどおり `clip.rs` の `append_views`。target・文言・項目・`Records` による黙らせ方はそのまま。
- **新しい部品は無い**: 型の項 1 つと、既存の関数の分岐 1 つ。
- **Steering compliance**: 新しいテストは既存の兄弟のテストファイルへ足す（`structure.md` の兄弟の決まり）。1 ファイル 1,000 行以下を守る（`shell_target.rs` は 983 行 → 2 行増）。コメントは CLAUDE.md の `## Comments` に従い、公開の項の `///` は日本語の 1 行目を持つ。

### 採った直し方と採らなかった案（4.1）

| 案 | 決め | 理由 |
|---|---|---|
| **A**（面の組に append の範囲を持たせ、焼く段が見出しを組む） | **採る** | 記録を出す所・target・黙らせ方が焼く段の 1 か所のまま残り、焼く段を呼ぶどの呼び手からでも同じ規則で見出しが出る。見出しに要る事実（どの面が append か）は焼く一覧を組む呼び手だけが知っているので、それを入力として渡すのが情報の流れとして素直。 |
| B（焼く段は重ならない使い場所を返すだけ、呼び手が記録を出す） | 採らない | 記録を出すのが呼び手ごとの責めになり、呼び手が増えるたびに出し忘れの余地が生まれる。target が `areka_emo_atlas` から変わる（2.4 と衝突）。見出しの組み方と文言を 2 か所に持つことになる。 |
| C（今の形を受け入れ §8 に書き足す） | 採らない | ゴーストの作者が `surface5` のブレスを探して行が無い困りごとが残る。 |

項の形の決め（A-1 を採る）:

| 形 | 決め | 理由 |
|---|---|---|
| **A-1** `appends: Range<usize>`（append の面の番号の範囲・無ければ空） | **採る** | 今の並び（土台の画像の面が append の後ろ）をそのまま正しく表し、並びについての隠れた約束を作らない。append が 0 本・`surface*` が 0 本の端でも素直。 |
| A-2 `appends_from: Option<usize>`（始まりだけ） | 採らない | 「append の後ろに別の面を置かない」という並びの約束を呼び手に課す。今の並びでは成り立たず、焼く一覧の並べ替え（範囲外の製品の道）を要する。 |
| A-3 append の面を別の切れ `&[Surface]` で渡す | 採らない | append の面は焼き方・採番・束縛で `surface*` の面と何も違わない。見出しのためだけの区別を、面を数える全部の部品（マニフェスト・束縛だけの絵・切り抜きの使い場所ほか）へ広げることになる。 |
| `areka-parsers` の `Surface` に印を足す | 採らない | 読み込みの段の型は `Surface` と `SurfaceAppend` を型で分けており、印は重複になる。読み込みの段は範囲外。 |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 焼く段 | `areka-emo-atlas`（workspace） | 見出しの頭を範囲で選ぶ | 新しい依存なし |
| 焼く一覧 | `areka-emo-present`（workspace） | 範囲を入れる | 新しい依存なし |
| 型 | `std::ops::Range<usize>` | 新しい項の型 | 標準ライブラリ |
| テスト | `log-capture-kit`（既存の dev-dependency） | 記録の行を捕まえる | 足さない |

## File Structure Plan

### Modified Files — 製品

- `crates/areka-emo-atlas/src/manifest.rs` — `SurfaceSet` に `pub appends: std::ops::Range<usize>` を足す。`///` の 1 行目は日本語（例:「`surfaces` のうち `surface.append*`ブレスから写した面の番号の範囲（無ければ空）。」）。焼き方には使わず記録の見出しだけが読むことを 2 行目に書く。
- `crates/areka-emo-atlas/src/clip.rs` — `clip_uses` が面の番号を `set.appends` と比べ、`heading` に頭（`"surface"` か `"surface.append"`）を渡す。`heading` は頭を引数に取り、記述子の綴りの腕は変えない。`append_views` は変えない。
- `crates/areka-emo-present/src/shell_target.rs` — `build_core` で `surface.append*` の面を足す `extend` の前後の `surfaces.len()` から範囲を取り、`SurfaceSet` の字面に `appends` を入れる（約 2 行増・983 → 約 985 行）。
- `crates/areka-emo-present/src/balloon.rs` — 786 行の字面に `appends: 0..0`（バルーンの合成した面は `surface.append*` を持たない）。

### Modified Files — テスト（空の範囲の書き足し・機械的）

`SurfaceSet {` の字面に `appends: 0..0` を 1 行足すだけのファイル。

- areka-emo-atlas: `src/test_support.rs`（`set()` の助け手）・`src/animated_tests.rs`・`src/asis_tests.rs`・`src/unmultiplied_bake_tests.rs`
- areka-emo-compose: `src/atlas_bind_clip_film_tests.rs`・`src/import_tests.rs`・`src/plan_extent_import_tests.rs`・`src/plan_test_support.rs`
- areka-emo-present: `src/clip_warp_tests.rs`・`src/draw_methods_warp_tests.rs`・`src/offscreen_emo2_tests.rs`・`src/presenter_surface_alpha_hit_tests.rs`・`src/presenter_test_support.rs`（2 か所）
- areka-emo-text: `tests/support/mod.rs`（既存のファイル・新しいソースファイルは足さない）
- areka-placement: `src/measure_first_frame_tests.rs`（2 か所）
- areka-runtime: `src/balloon_background_tests.rs`（2 か所）

### Modified Files — テスト（新しい場合）

- `crates/areka-emo-atlas/src/clip_tests.rs`（583 行） — 見出しの頭の場合を足す（「Testing Strategy」の 1〜3）。`set()` の助け手は空の範囲を返すので、append の面を持つ組は字面の `appends` を上書きして組む。
- `crates/areka-emo-present/src/shell_target_append_bake_tests.rs`（183 行） — `parse` から `build_shell_target` を通して記録を捕まえる 1 本（「Testing Strategy」の 4）。

新しいファイルは作らない。

## System Flows

焼く一覧の番号と見出しの頭の対応（製品の道・組 1 つ）:

```mermaid
graph LR
    S0[surface braces 0 to n] -->|outside appends| H1[heading surface]
    S1[surface.append braces n to n plus m] -->|inside appends| H2[heading surface.append]
    S2[base image faces after n plus m] -->|outside appends| H1
```

- 範囲は組ごとに持つ。`sets` が複数の組（シェルとバルーン）を持つとき、`clip_uses` は組 `set` の面の番号をその組の `appends` とだけ比べる。
- 土台の画像の面は範囲の外なので頭は `surface` になるが、`--clipping` を持たないので記録は出ない（今と同じ）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | append の行は `surface.append…` | `clip_uses`・`heading`・`build_core` | `SurfaceSet.appends` | 番号と頭の対応 |
| 1.2 | `surface*` の行は今のまま | `clip_uses`・`heading` | `SurfaceSet.appends`（範囲の外） | 同上 |
| 1.3 | 同じ記述子の両方に 1 件ずつ・別々の見出し | `clip_uses`（面ごとに 1 件） | 同上 | 同上 |
| 1.4 | 1 つの append に複数 → どれも同じ見出し | `clip_uses`（面の頭を element ごとに写す） | 同上 | — |
| 2.1 | `warn!`・1 件 1 行・読み込み 1 回に 1 件 | `append_views`（変えない） | — | — |
| 2.2 | 項目と文言は見出しの値のほか同じ | `append_views`（変えない） | — | — |
| 2.3 | 黙らせた焼き直しで出さない | `Records`（変えない） | `bake_quiet` | — |
| 2.4 | target `areka_emo_atlas` | `append_views`（変えない） | — | — |
| 3.1 | 重ならない矩形は描かず外形に数えない | `append_views`・`view_entry`（変えない） | — | — |
| 3.2 | 焼き方・切り抜き・描画は同じ | `appends` は見出しだけが読む | `SurfaceSet.appends` | — |
| 4.1 | 採った案と採らなかった理由 | 本書「採った直し方と採らなかった案」・`research.md` | — | — |
| 5.1 | 1.1・1.2・1.3・2.1 の決定論のテスト | `clip_tests.rs`・`shell_target_append_bake_tests.rs` | — | — |
| 5.2 | 焼く結果が変わらないことを既存の檻で示す | 既存の `clip_tests.rs`・`shell_target_append_bake_tests.rs`・`emo2_golden.rs` ほか | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| `SurfaceSet.appends` | emo-atlas・入力の型 | append の面の番号の範囲を運ぶ | 1.1〜1.4・3.2 | `build_core`（P0・値を入れる） | State |
| `clip_uses`／`heading` | emo-atlas・切り抜き | 面の頭を範囲で選んで見出しを組む | 1.1〜1.4 | `SurfaceSet.appends`（P0） | Service |
| `build_core` の焼く一覧 | emo-present・シェルの読み込み | 範囲を入れる | 1.1・1.3 | `Shell.surfaces`・`Shell.appends`（P0） | — |
| `append_views` の `warn!` | emo-atlas・切り抜き | 記録を出す（変えない） | 2.1〜2.4・3.1 | `Records`（P0） | — |

### emo-atlas

#### `SurfaceSet.appends`

| Field | Detail |
|-------|--------|
| Intent | 組の `surfaces` のうち `surface.append*`ブレスから写した面の番号の範囲 |
| Requirements | 1.1, 1.2, 1.3, 1.4, 3.2 |

**Responsibilities & Constraints**
- 型は `std::ops::Range<usize>`。`surface.append*` の面が無い組は空の範囲（`0..0`）。
- 読むのは `clip_uses` の見出しの頭の選びだけ。マニフェストの導出・採番・復号・詰め込み・切り抜きの絵の作りは読まない（3.2）。
- 範囲が `surfaces.len()` を越えても壊れない（越えた番号の面は無いので比べに当たらない）。値の正しさは入れる呼び手の責め。

**Contracts**: State [x]

```rust
pub struct SurfaceSet<'a> {
    pub surfaces: &'a [areka_parsers::shell::Surface],
    pub base_dir: &'a std::path::Path,
    pub alpha_params: AlphaParams,
    /// `surfaces` のうち `surface.append*`ブレスから写した面の番号の範囲（無ければ空）。
    pub appends: std::ops::Range<usize>,
}
```

#### `clip_uses`／`heading`

| Field | Detail |
|-------|--------|
| Intent | 使い場所ごとの見出しを、面が書かれたブレスの頭で組む |
| Requirements | 1.1, 1.2, 1.3, 1.4 |

**Contracts**: Service [x]

```rust
pub(crate) fn clip_uses<'a>(sets: &'a [SurfaceSet<'a>]) -> Vec<ClipUse<'a>>;
fn heading(brace: &str, targets: &[AppendTarget]) -> String;
```
- Preconditions: なし（`appends` が空なら全部の面が `surface`）。
- Postconditions: 面の番号 `i` が `set.appends.contains(&i)` なら見出しは `surface.append{記述子}`、そうでなければ `surface{記述子}`。記述子の綴りは今と同じ。使い場所の数・並び（組・面・element の順）・ほかの項は今と同じ。
- Invariants: 1 つの面の element定義はどれも同じ見出しを持つ（1.4）。同じ記述子の `surface*` と `surface.append*` の面は別の番号なので別の見出しを持つ（1.3）。

**Implementation Notes**
- Integration: `ClipUse.heading` の型（`String`）と `append_views` の `warn!` は変えない。
- Validation: 「Testing Strategy」の 1〜3。
- Risks: なし（見出しの文字列だけが変わる）。

### emo-present

#### `build_core` の焼く一覧（要約のみ）

- `let start = surfaces.len(); surfaces.extend(/* append を写した面 */); let appends = start..surfaces.len();` の形で、実際に足した面から範囲を取り、`SurfaceSet` の字面に入れる（並びについての別の足し算に頼らない）。`retain` と土台の画像の面の追加は面の番号を動かさないので、範囲はそのまま正しい。
- `balloon.rs` の字面は空の範囲。

## Error Handling

新しい失敗の道は無い。範囲の値の誤りは見出しの頭の誤りになるだけで、焼く結果と描画には及ばない（3.2）。記録の段・target・黙らせ方は今のまま（2.1〜2.4）。

## Testing Strategy

すべて実 GPU の画面・外のゴーストに頼らない（`MemoryDecoder` と捕まえた記録だけ）。

### Unit Tests（`crates/areka-emo-atlas/src/clip_tests.rs`）
1. **見出しの頭（1.1・1.2・1.4）**: `uses_list_every_nonempty_rectangle_with_its_heading` の形で、組 0 に `surface*` の面と、範囲に入る面（element定義 2 つに空でない `--clipping`）を持たせ、`clip_uses` の見出しが `surface0,1` 等と `surface.append5`（2 件とも同じ）になることを確かめる。範囲の境（範囲の直前・直後の面）が `surface` になることも含める。
2. **組ごとの範囲**: 2 つの組（片方だけ範囲を持つ）で、範囲を持たない組の同じ番号の面が `surface` のままになることを確かめる（範囲が組をまたがない）。
3. **記録（1.1・1.3・2.1・2.2・2.3・2.4）**: `each_use_outside_the_image_warns_once_on_loads_that_record` の形で、`surface5` の面と、範囲に入る同じ記述子 `5` の面の両方に重ならない矩形を置き、`bake` で `level=WARN target=areka_emo_atlas` かつ重ならない矩形の文言の行が 2 件、`surface5` と `surface.append5` で element の番号を変えておき `(heading, element)` の組がそれぞれ `("surface5", 自分の番号)`・`("surface.append5", 自分の番号)`（見出しの入れ替わりも捕まえる）、ほかの項（`dir`・`element`・`clip`・`image_w`・`image_h`）と文言が今と同じこと、`bake_quiet` で 0 件を確かめる。

### Integration Tests（`crates/areka-emo-present/src/shell_target_append_bake_tests.rs`）
4. **読み込みからの通し（1.1・1.2・1.3・2.1）**: `surface5` と `surface.append5` の両方に重ならない `--clipping` を持つ `surfaces.txt` の文字列を `parse` → `build_shell_target` に通し、`log_capture_kit::capture` で焼く段の記録（`target=areka_emo_atlas` と重ならない矩形の文言で絞り、読み込みの段の記録を混ぜない）が 2 件で、element の番号を変えた `(heading, element)` の組が `surface5` と `surface.append5` のそれぞれ自分の行と合うことを確かめる。`build_core` が範囲を正しく入れることを固める唯一の檻（atlas のテストは範囲を自分で組むので、これを固められない）。

### 回帰（5.2・3.1・3.2）
- 既存の `clip_tests.rs`（`no_overlapping_use_leaves_the_table_as_without_clipping`・`clipped_views_follow_…` ほか）・`shell_target_append_bake_tests.rs` の 2 本・`emo2_golden.rs`・`SurfaceSet` を組む各 crate のテストが、空の範囲を足しただけで緑のまま残ること。

## Decisions / Risks

- **決め 1（項の名前と型・2026-12-04 討議）**: `pub appends: std::ops::Range<usize>`。名前は `Shell.appends` と揃え、1 語の検索で一揃いを引ける。
- **決め 2（空の範囲の書き方・同）**: 20 か所の字面に `appends: 0..0` を書く。組み立ての関数は足さない（公開の入口を増やさず、`set()` 等の既存のテストの助け手と役を重ねない）。範囲を変えるテストは `..set(…)` で範囲だけを上書きする。
- **決め 3（テストの置き場・同）**: atlas の `clip_tests.rs` に 3 本、present の `shell_target_append_bake_tests.rs` に通しの 1 本。present の 1 本は `build_core` の範囲の値を固める唯一の檻なので外さない。
- **Risk（同じウェーブ）**: 2026-12-04 の測りで、`multi-ghost-runtime`（ブランチ `claude/kiro-start-multi-ghost-runtime-b18f57` の brief・requirements・research）の触るファイルと、本 spec の「File Structure Plan」の 22 ファイルの重なりは 0（相手の一覧に emo 系の crate・`measure_first_frame_tests.rs`・`balloon_background_tests.rs` は無い）。並走中に相手が placement の `measure_first_frame_tests.rs`・runtime の `balloon_background_tests.rs`・emo 系に広がれば重なりうるので、タスクの段と実装の前に測り直す。
