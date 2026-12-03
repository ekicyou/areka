# 設計の検証: element-clipping-option

- 検証日: 2026-12-03
- 対象: `design.md`（2026-12-03 生成）・`requirements.md`（承認済み）・`research.md` §8（SSP の測り）・§9（設計の段の決め）
- 手順: `kiro-validate-design`（rules/design-review.md: 分析 → 重大な指摘 → 良い点 → GO/NO-GO）。非対話で実施した。

## 設計の要約

案 A（切り抜いた絵を、親の頁の画素を共有したアトラスのエントリとして表の末尾に足し、`--clipping` の element定義をそのエントリへ束縛する）は、SSP の測り（面 13 の `reduce`・面 16 の `replace`）が示す「切り抜いた絵＝1 枚の元画像」の答えに素直に合います。計画・外形・`replace` の範囲・画素の数えは `ElementId` と `original` だけを見るので、形を変えずに流れます。コードで確かめた継ぎ目は設計の前提どおりでした。重大な指摘は 2 件で、どちらも設計の討議で決められる大きさです。

## コードで確かめたこと

- `AtlasTable`（`crates/areka-emo-atlas/src/table.rs`）: `AtlasEntry { original, placement }`・`Placement { page, uv_rect, trim_offset }`・`with_frames` の末尾のコマ（同じ `AtlasKey`・`resolve` は小さい番号を返す）・`with_animated_gifs`／`is_animated_gif` の前例・`resolve_asis` は在り、設計の前提どおり。欄は全部 `Arc` で、`clipped`／`views` の追加も同じ形にできる。
- `plan_mix.rs:136`（`replace` の範囲＝`atlas.entry(op.element).original`）・`plan_extent.rs:160`・`plan_bounds.rs:139`（外形＝`original`）: 束縛を切り抜いた絵のエントリへ向ければ、計画の形を変えずに 3.4・5.1 を満たす。
- `gpu_atlas.rs` の `leaf_with`（246〜292 行）: `ElementId` ごとに 1 度、`DrawBitmap(LINEAR, src=uv_rect, dest=trim_offset)` で葉を記録する。`leaves`・`toned` は `atlas.len()` の長さなので、末尾にエントリが増えても受けられる。effect の作り方の前例は `wintf` の `color_effects.rs`（`CreateEffect`）に在る。
- `nesting::element_kind`（`nesting.rs:113`）は `fold.rs:22` が既に import している。読むだけで `nesting.rs` には触らない（並走の約束 ⑶ を守る）。
- `ShellIssue::` の `match` は `areka-parsers` の外に無い（variant を足しても外のコードは壊れない）。`NormalizedElement {` の字面は compose に 5 か所。
- 行数: `decode.rs` 771・`fold.rs` 602・`gpu_atlas.rs` 459・`draw_nodes.rs` 414・`table.rs` 412・`lib.rs` 377。どれも 1,000 行から遠い。`plan.rs`（883）・`shell_target.rs`（973）・`nesting.rs`・`plan_issues.rs`・seriko の `table.rs` には触らない。
- 並走（C31）との重なり: 設計が brief の一覧より多く触る `areka-parsers` の `model.rs`・`decode.rs`・`mod.rs`、`areka-emo-atlas` の `animated.rs`、compose の `normalized.rs`・`fold.rs`・`base_image.rs` は、C31 のほかの 5 本の触るファイルに入っていない（`balloon-webp-names` は atlas の `decode.rs`・`decode/image_arm.rs`・`decode/sniff.rs` で、`animated.rs` は触らない）。
- 焼く一覧: `shell_target.rs` の `build_core`（608〜625 行）は `shell.surfaces`（`surface*` の行）と土台の絵だけを `SurfaceSet` に渡し、`shell.appends`（`surface.append*`）は渡さない。

## 重大な指摘

🔴 **重大な指摘 1**: 拡大の下で矩形の外の画素が出ないことを Crop 効果に頼っているが、その前提を確かめておらず、外れたときの代わりの案も無い
**懸念**: 葉は 96 DPI の恒等で command list に記録され、拡大（1.25・1.5）は後で wintf の Visual の描画でかかります。D2D は効果の木を描くとき、世界の変換を入力の絵の側（頁の絵を拡大して標本を取る段）にかけることがあります。そうなると、頁の絵が先に LINEAR で拡大され（このとき矩形の外の隣の画素が内側の縁に混ざる）、その後で Crop が切るので、`BORDER_MODE_SOFT` でも内側の 1 画素の輪に外の色が残る見込みがあります。設計の ClipLeaf の「理由」はこれを確かめた事実として書いていますが、Risks の節に載っているのは等倍のバイト一致と F16 の 2 点だけです。
**影響**: 3.1（矩形の外の画素を合成の答えに出さない）が 125%・150% の画面で破れます。檻（緑の画素 0）は赤になるので見落とされはしませんが、赤になった時点で表示の形を作り直すことになります。
**提案**: Risks に「Crop 効果の縁は変換の順しだい」を足し、実装の最初のタスクで WARP の 1.25・1.5 の檻を先に立てて確かめる、と書きます。外れたときの代わりを今決めておきます（どれも GPU だけで済み、CPU で切り出さない）: ⑴ 切り抜いた絵ごとに、頁から `CopyFromBitmap` で透明の余白つきの専用の `ID2D1Bitmap1` を GPU の上で写し、それを `DrawBitmap` で描く（切り抜いた大きさの画像ファイルと同じ縁になる）。⑵ `DrawSpriteBatch` の `D2D1_SPRITE_OPTIONS_CLAMP_TO_SOURCE_RECTANGLE`（外の色は出ないが、縁は透明でなく端の画素で埋まるので、3.3 の「同じ大きさの画像ファイル」とのバイト一致は拡大の下では保てない）。推奨は ⑴ です。
**追跡**: 要件 3.1・3.3・7.3
**根拠**: design.md「ClipLeaf」の Responsibilities の 2 つ目（理由）・「Risks」・「画素の檻」の 3.1（拡大）

🔴 **重大な指摘 2**: `surface.append*` の行の `--clipping` は、今は描ける element を黙って消す（`debug!` だけ）
**懸念**: 焼く一覧は `surface*` の行だけから作られるので（`shell_target.rs` 608〜625 行・この spec では触らない）、`clip_uses` は `surface.append*` の行の `--clipping` を数えず、切り抜いた絵のエントリができません。一方 ClipShift は append の行の element にも `clip` を入れるので、ClipBinder の `atlas.clipped(..)` は `None` を返し、その element定義は描かれず、記録は `debug!`（「読み込みで記録済み」）だけです。けれども読み込みの段では、この場合の記録はどこにも出ていません。同じ画像を `surface*` の行が使っていれば、今はその append の element定義は画像の全体で描かれる（`resolve` で親が引ける）ので、この spec が描かれていたものを黙って消す後退になります。OPEN QUESTION 3 は「既存の穴」としていますが、親が焼けている場合は既存の穴ではありません。
**影響**: プロジェクトの「ログの無い失敗の経路の禁止」に反し、シェルの作者は append の行の部品が消えた理由を知る手段がありません。3.1・6.3 の趣旨（記録して描画を続ける）からも外れます。
**提案**: 読み手が append の行を知っているので、`ElementOptionIssue` に append の行の `--clipping` の崩れ（例: `ElementOptionFault::ClipOnAppend`）を足し、読み込みにつき 1 件の `warn!` を出します。そのうえで扱いを討議で決めます: (a) 切り抜かずに親で描く（今の見え方を保つ。ClipShift は append の行で `clip` を入れない）か、(b) 描かない（SSP の見え方に近い）か。推奨は (a) です（後退を作らず、焼く一覧を直す別の起票が着地すれば正しく切り抜ける）。どちらでも、焼く一覧に `surface.append*` を足す直しは OPEN QUESTION 3 のとおり `/kiro-discovery` で起票します。
**追跡**: 要件 3.1・6.3・2.x（記録の決まり）・7.4
**根拠**: design.md「ClipBinder」の Responsibilities の 1 つ目・「Error Handling」の表の「束縛で切り抜いた絵が無い」の行・「Open Questions」の 3

## 設計の良い点

- **形の必然で案 A を選び、下流を変えていない**: 切り抜いた絵に自分の `ElementId` と `original` を持たせたので、`replace` の範囲・外形・画素の数え・`asis`・差分の描き直し・近く入る `--scaling` の「（clipping 後の）元画像」が、どれも「別の 1 枚の画像」と同じ道を通ります。SSP の面 13・16 の答えにも合っています。末尾に並ぶコマの前例（同じ `AtlasKey`・`resolve` は親）を写したので、鍵の形と `emo2_golden` が変わらず、7.1（オプションの無いシェルはバイトで同じ）を構造の上で保てます。
- **記録の置き場が前例に乗っている**: 綴りの崩れは読み手の `ShellIssue`（`collisionex` の前例）で返し、入口の今の繰り返しが読み込みにつき 1 件ずつ出します。画像の大きさが要る 3.6 と 4.6 だけを、読み込みにつき 1 回走る焼く段の `Records::Emit` で出します。並走の持ち物（`shell_target.rs`・`nesting.rs`・`plan_issues.rs`・`plan.rs`）に触らずに済んでいます。7.4 の対照の記録（同じ捕捉で既存の `bake:` の `warn!` を 1 件確かめる）も設計に入っています。

## 判定

**判定: GO（条件つき）**

**理由**: 層の境界・依存の向き・並走の約束・GPU だけで描く決まり・`emo2` のバイト一致は守られており、要件 1〜8 は全部どこかの部品に対応しています。指摘の 2 件は形を作り直すものではなく、Risks と代わりの案の追記（指摘 1）と、崩れの variant 1 つと扱いの決め（指摘 2）で閉じます。

**次の段取り**:
1. 設計の討議（`kiro-design-discussion`）で、指摘 1・2 と OPEN QUESTION 1〜4 を議題にする。
2. 決めを design.md に映す（指摘 1 は Risks と ClipLeaf の代わりの案、指摘 2 は `ElementOptionFault` と ClipShift／ClipBinder と Error Handling の表）。
3. `/kiro-spec-tasks element-clipping-option` に進む。tasks.md では、WARP の拡大の檻（指摘 1）を表示の最初のタスクに置く。
