# Brief: master-folder-resolve

> 決まりの正本: `doc/ideas/play-layer-folders-2026-11-28.md` の 2.4。

## Problem

- **劇の作者**: 劇（play）は、設計の上でゴーストと同じ入れ物で、自分の master を `play/<名>/master/` に置く。いまの areka は master を `ghost/master` 決め打ちで探すので、劇を読めない。
- **areka を作る人**: master の道筋（`<入れ物>/ghost/master`）が本番のコードに散らばっていて、master をどこに置くかの決まりを 1 か所で変えられない。

## Current State

- `ghost/master` を名指す本番のファイルは約 50 本（`crates/` の `*.rs`、テストを除く）。内訳は `areka-session` 12・`areka` 8・`areka-ghost` 6・`areka-runtime` 5・`areka-placement` 4・`pilot` 4・`areka-parsers` 3・`sample-ghost-kit` 3・`shiori-abi` 2、ほかに 1 本ずつの crate が 4 つ。
- master を解く関数は 1 つにまとまっていない。
- 記憶の根は `profile_areka_root(<ゴースト>/ghost/master)`（`crates/areka-ghost/src/sylphya_wiring.rs:102`・`crates/areka-session/src/boot_resolve.rs:381`・`:400`）。
- SSP のゴーストは `ghost/master` だけを持つ（ukadoc の Ghost の `type`: 「SSPではghost/masterにあるdescript.txtならghostと識別される」）。

## Desired Outcome

- master フォルダを、`<入れ物>/master` → `<入れ物>/ghost/master` の順に解く関数が 1 つある。ゴーストにも劇にも同じに当たる。
- 移るのは SHIORI だけでなく、master フォルダの中身全部（SHIORI の DLL・ゴーストの `descript.txt`・辞書・`profile/`）である。
- master を名指していた本番の箇所が、すべてこの関数を通る。記憶の根も、この関数で解いた master の上に作る。
- 両方あるときは `<入れ物>/master` を採り、記録に残す（黙って片方を捨てない）。
- SSP のゴーストは `/master` を持たないので、今までどおり `ghost/master` が引かれる。1 体だけのいまの使い方は、今と同じに動く。
- `/master` を使うゴーストは SSP では動かない、と作者向けの文書に書いてある。

## Approach

境目は「入れ物の根 → master フォルダ」を引く関数 1 つ。先にこの関数を作り、呼び手を寄せる。新しい置き場の規則はこの関数の中だけで決まり、呼び手は規則を知らない。

## Scope

- **In**: master を解く関数・本番の呼び手の寄せ・記憶の根の作り方・両方あるときの記録・作者向けの文書の 1 節・決定論テスト。
- **Out**: 劇の入れ物（`play-package`）・`type,play` の書庫・素材の探す順と識別子（`ghost-material-metadata`）・配下のゴースト。

## Boundary Candidates

- 解く関数（純粋な判断：在る／無いの組から master を選ぶ）とファイルシステムの読み。
- 呼び手の寄せ（起動の解決・読み直し・切り替え・インストールの宛先・記憶の根・テストの道具）。

## Out of Boundary

- `play/` の目録と劇の起動。
- 配下の `ghost/` を配下のゴーストとして読むこと（劇の入れ物の持ち物）。

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: `play-package`（劇の master を解く）・`ghost-material-metadata`（入れ物の中を探す）・`multi-ghost-runtime`（ゴーストごとの master）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `multi-ghost-runtime`（同じ起動・切り替えのファイルを触る）・`dev-folder-alias`（探す順の先頭のエイリアス）・完了 `areka-P0-baseware-root-list`（根の並び）。

## Constraints

- 既定の動作を変えない（SSP のゴーストは今と同じ）。
- 触るファイルが多いので、同じファイルを触る spec とは同じウェーブに置かない。
- 確かめていない: 第三者のゴーストで、根に `master` という名前のフォルダを偶然持つもの。要件の段で検体を開いて確かめる。
- 区分 A。

## 2026-12-07 棚卸51の再測定（main 92e740f6）

- **前提の変化**: `ghost/master` を名指す本番の .rs は説明・文言を含めて 37 本、道として組むコードは約 15 か所＝`crates/areka-ghost/src/catalog.rs:376`・`config.rs:158`・`crates/areka-parsers/src/package/resolve_shell.rs:33`（`shiori_dir`＝結ぶだけの共通の関数で、`crates/areka-placement/src/persist.rs:298`・`crates/areka-runtime/src/assets.rs:479` が使う）・`crates/areka-seriko/src/resolve.rs:352`・`crates/areka-session/src/{boot_config.rs:280,boot_resolve.rs:396・551,readme/opener.rs:200,reload.rs:717,write_failure.rs:164}`・`crates/areka/src/update/desk.rs:532・765`・`sample-ghost-kit`・`pilot` の例。在る／無いを見て選ぶ関数は無い。
- **触るファイル**: 上の各ファイル（`write_failure.rs` 247 行・`boot_resolve.rs` 674 行・`reload.rs` 834 行・`update/desk.rs` 819 行・`boot_config.rs` 807 行）とそのテスト・作者向けの文書。`shiori_dir` を解く関数に育てれば、それを使う 2 か所は触らずに済む。
- **規模**: 8〜12 タスク。
- **先に要るもの**: 無い（`play-package` の前の先頭）。`ghost-material-metadata` と `catalog.rs` を分け合う＝同じウェーブに置かない。
- **優先度の区分**: A（開発者の play 層の discovery で起票）。
- **要件定義のモデル**: Opus。
- **分割の案**: なし。
- **見つけた穴・古くなった記述**: Current State の「約 50 本」（上の数）・「解く関数は 1 つにまとまっていない」（結ぶだけの `shiori_dir` は在る）・行番号 `sylphya_wiring.rs:102`（今は 103）・`boot_resolve.rs:381`・`:400`（今は 374・393〜396）。第三者のゴーストの根に `master` フォルダが在るかは未確認のまま。
- **v0.2.0 の間の割り込み**: 不可（`crates/areka-session/src/write_failure.rs` は `windows::core::Error` を使う＝移行が書き換えるファイルで、164 行で記憶の根を `ghost/master` から作っている）。
