# 設計の検証: clip-bake-warn-append-heading

- 対象: `design.md`（2026-12-04 生成）・`requirements.md`（承認済み）・`research.md`
- 照合したコード: `crates/areka-emo-atlas/src/clip.rs`・`manifest.rs`・`lib.rs`・`test_support.rs`・`clip_tests.rs`、`crates/areka-emo-present/src/shell_target.rs`・`balloon.rs`・`shell_target_append_bake_tests.rs`、`SurfaceSet {` を字面で組む全部の所（`git grep`）
- 判定: **GO**

## 設計の検証の要約

設計は不具合の根（`clip.rs` の `heading` が面の `targets` だけから `surface{記述子}` を組み、append から写した面を見分けられない）を正しく押さえ、記録の持ち主・target・文言・黙らせ方を焼く段に残したまま、入力の `SurfaceSet` に範囲 1 つを足す最小の形で直している。主張はコードと合っている（`build_core` の並び＝`surface*` → `surface.append*` → 土台の画像の面・`retain` は面の数を変えない・`SurfaceSet` は `Default` を持たず字面で組まれる・`shell_target.rs` は 983 行・並走の `multi-ghost-runtime` のブランチは文書 3 本だけで重なり 0）。下の 3 点は討議で決めれば足り、設計の作り直しは要らない。

## 照合の結果（コードと設計の主張）

| 設計の主張 | コード | 結果 |
|---|---|---|
| 焼く一覧は `surface*` → append を写した面 → 土台の画像の面の順 | `shell_target.rs` 605〜625 行 | 合う |
| `retain` は element だけを外し面の数・並びを変えない | 同 618〜622 行 | 合う |
| 記録は `append_views` の `warn!(target: "areka_emo_atlas", …)` が `records.emits()` のときだけ出す | `clip.rs` 98〜110 行 | 合う |
| `clip_uses` は使い場所ごとに 1 件（重複をまとめない） | `clip.rs` 21〜40 行（まとめるのは警告の後の `views`） | 合う（1.3・1.4 が成り立つ） |
| `SurfaceSet` は 3 つの `pub` 項・`Default` 無し | `manifest.rs` 18〜25 行 | 合う（`..set(…)` の構造体の更新の書き方でテストは範囲だけ上書きできる） |
| 字面の所の一覧（File Structure Plan） | `git grep "SurfaceSet {"` で 21 か所・18 ファイル | ファイルの一覧は合う。件数の文言は食い違う（Critical Issue 3） |
| `log-capture-kit` は両 crate の既存の dev-dependency | 両 `Cargo.toml` | 合う（`Cargo.lock` に触らない） |
| `shell_target.rs` 983 行 → 約 985 行 | `wc -l` で 983 | 合う（1,000 行の目安の内） |

## Critical Issues

🔴 **Critical Issue 1**: 範囲を並びとは別の足し算で求めている
**Concern**: 「`build_core` の焼く一覧（要約のみ）」は範囲を `shell.surfaces.len()..shell.surfaces.len() + shell.appends.len()` と、`surfaces` を組む前の `shell` から別に計算する。範囲の正しさが「append の面をこの位置に足す」という並びの約束に依っており、その約束を Revalidation Triggers の 1 項と通しのテスト 1 本だけが守っている。
**Impact**: 並びを変える後の変更（土台の画像の面を前へ移す等）で範囲だけが黙ってずれ、見出しの頭が誤る。設計自身が「値の正しさは入れる呼び手の責め」と置いている所なので、責めの果たし方を構成で固めたい。
**Suggestion**: append の面を足す `extend` の前後で `let start = surfaces.len(); surfaces.extend(…appends…); let appends = start..surfaces.len();` の形で取る。範囲が実際に足した面そのものから決まり、Revalidation Triggers の 1 項目（並べ替えで範囲を直す）が要らなくなる。行数は同じ。
**Traceability**: 1.1・1.3
**Evidence**: design.md「`build_core` の焼く一覧（要約のみ）」・「Revalidation Triggers」1 項目・「`SurfaceSet.appends`」の Responsibilities 3 項目

🔴 **Critical Issue 2**: 1.3 の「自分のブレスの見出し」を、見出しと行の組で固めていない
**Concern**: 「Testing Strategy」の 3 と 4 は、記録が 2 件で見出しが `surface5` と `surface.append5` であることを確かめるが、どちらの行（element）にどちらの見出しが付いたかを組で確かめる書き方になっていない。両方のブレスで element の番号と矩形が同じだと、見出しが入れ替わる誤りも通る。通しのテスト 4 では読み込みの段の記録も同じ捕まえた出力に入る。
**Impact**: 1.3 の核（`surface.append5` の行の記録を `surface5` の見出しで出さない）が檻に入らない。
**Suggestion**: `surface5` と `surface.append5` で element の番号を変え（例 `element1` と `element2`）、`(heading, element)` の組で照合する。行は既存の `each_use_outside_the_image_warns_once_on_loads_that_record` と同じく、焼く段の文言（`NO_OVERLAP`）と `level=WARN target=areka_emo_atlas` で絞ってから数える。
**Traceability**: 1.3・5.1
**Evidence**: design.md「Testing Strategy」Unit Tests 3・Integration Tests 4

🔴 **Critical Issue 3**: 字面の所の件数の文言が実際と食い違う
**Concern**: Overview は「ほかの 21 か所」、Boundary Commitments は「残り 21 か所（製品 1・テスト 20）」と書くが、`git grep "SurfaceSet {"` の実数は `build_core` を含めて 21 か所で、`build_core` のほかは 20 か所（製品 1＝`balloon.rs`・テスト 19）。File Structure Plan のファイルの一覧（テスト 16 ファイル・2 か所のもの 3 ファイル）はこの実数と合っている。
**Impact**: タスクの段がこの数を写すと、完了の確かめで手書きの数が合わない。数そのものはコンパイラが漏れを知らせるので実害は小さいが、文書の数は直しておく。
**Suggestion**: 「ほかの 20 か所（製品 1・テスト 19）」に直すか、件数の文言を外してファイルの一覧とコンパイラに任せる。
**Traceability**: 5.2（既存の檻を緑のまま残す範囲）
**Evidence**: design.md「Overview」の Impact・「Boundary Commitments」This Spec Owns 4 項目

## Design Strengths

1. **項の形の比べ方がコードの事実に基づいている**: A-1（範囲）と A-2（始まりだけ）の差を、土台の画像の面が append の後ろに付くという実際の並びで判定しており、A-2 が隠れた並びの約束を課すことを正しく見抜いている。A-3（別の切れ）も、面を数える全部の部品へ区別が広がる点で退けており、見出しだけの事実を焼き方へ持ち込まない本質的な選び方になっている。
2. **記録の持ち主と出し方を 1 か所に残している**: `warn!` の所・target・文言・`Records` の黙らせ方・`ClipUse.heading` の型を変えず、変わるのは見出しの頭の選びだけ。2.1〜2.4・3.1・3.2 が構造上そのまま守られ、読むのが見出しだけであることを `///` に書く方針も、後で項の読み手が増えたときの見直しの手がかりになる。

## Final Assessment

- **Decision**: GO
- **Rationale**: 根の押さえ・依存の向き・境界・要件の網羅がコードと一致し、残る 3 点はいずれも範囲の求め方・テストの照合の形・文書の件数の局所の直しで、設計の形（案 A・A-1）を変えない。
- **Next Steps**:
  1. 設計の討議（`/kiro-design-discussion clip-bake-warn-append-heading`）で上の 3 点と design.md の OQ1〜OQ3 を決め、design.md に写す。
  2. 続けて `/kiro-spec-tasks clip-bake-warn-append-heading` でタスクを作る。
  3. 実装の前に、design.md の Risk のとおり並走の spec の触るファイルを測り直す（2026-12-04 の時点で `multi-ghost-runtime` のブランチの差分は文書 3 本だけ・`SurfaceSet` の出現 0）。
