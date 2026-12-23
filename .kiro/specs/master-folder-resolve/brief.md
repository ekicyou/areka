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

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- **前提の変化**: `freeshell-install` と `readme-viewer` が着地した。`ghost/master` を道として組む本番のコードは 13 か所・11 ファイル＝`crates/areka-ghost/src/{catalog.rs:476, shell_id.rs:68}`・`crates/areka-parsers/src/package/resolve_shell.rs:34`（`shiori_dir`）・`crates/areka-session/src/{boot_config.rs:284, boot_resolve.rs:411・606, readme/opener.rs:196, reload.rs:730, write_failure.rs:164}`・`crates/areka/src/{menu/readme_window.rs:154, reactor/icon_image.rs:21, update/desk.rs:536・780}`。在る／無いを見て選ぶ関数は今も無い。
- **増えた 1 か所**: `shell_id.rs:68`（`shell_memory_root`）は、最上位のシェルの記憶の根を `ghost/master` の下に作る。master の解き方を替えると、この記憶の場所も一緒に動く。寄せる呼び手に入れる。
- **最上位の `shell/` との関係**: 根の `shell/` を最上位のシェルの置き場と見るかは `catalog.rs` の `is_ghost_dir` で決まる（`catalog_shells.rs` の `holds_shared_shells`）。`/master` だけを持つゴーストのフォルダを根に足したときも、ゴーストと見分けられる形にする。
- **触るファイル**: 上の 11 本とそのテスト・作者向けの文書・`doc/COMPAT_ARCHITECTURE.md` §8。`shiori_dir` を解く関数に育てれば、それを使う `crates/areka-placement/src/persist.rs`・`crates/areka-runtime/src/assets.rs` は触らずに済む。決めしだいで、`ghost\master\descript.txt` と書いた利用者向けの文言（`crates/areka-session/src/alert.rs:95`・`boot_config.rs:447`）。依存の足し外しは無い。
- **規模**: 8〜12 タスク。分割の案はなし。
- **先に要るもの**: 無い（`play-package` の前の先頭）。
- **同じウェーブに置かない相手**: `ghost-material-metadata`・`ghost-uuid`（`catalog.rs`）。
- **優先度の区分**: A（開発者の play 層の discovery で起票）。**要件定義のモデル**: Opus。
- **古くなった記述**: Current State の「約 50 本」と行の番号は上で読む。
- **要件で比べること**: 第三者のゴーストの根に `master` フォルダが在るかは未確認のまま。「在る」をフォルダの有無でなく `descript.txt` の有無で見る形も比べる。
