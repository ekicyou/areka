# Brief: draw-methods-glow

> 2026-11-28 `draw-methods-blend` の要件の討議で `/kiro-discovery` で起票（対話なし・着手中の spec からの切り出し・`draw-methods-blend` の PR で `main` へ入る）。`draw-methods-blend` は原則（D2D の合成の規則は ukadoc に無くても全部載せ、D2D に無い ukadoc 独自の合成は別の spec に分ける）に従い、D2D の規則に当たらない光る 2 種を描かない（同 spec の `requirements.md` の Requirement 5）。この spec がそれを描く。区分 **A**（開発者が起票を頼んだ）。

## Problem

- ゴーストの作者が `blend-add-glow`・`blend-add-glow-fast`・`blend-color-dodge-glow`・`blend-color-dodge-glow-fast` で書いた element定義・pattern定義・着せ替えは、`draw-methods-blend` の着地の後も描かれず、その部品やコマや着せ替えが消える（読み込み 1 回につき 1 行 1 件の `warn!`・網羅台帳は「D2D に無い ukadoc 独自の合成で、この仕様では描かない」）。
- D2D の Blend 効果（`D2D1_BLEND_MODE` の 26 種）にも重ね方（`D2D1_COMPOSITE_MODE` の 13 種）にも、この 2 つに当たる規則が無い。描くには D2D の自前の効果（pixel shader）が要る見込みで、wintf にその前例が無い。

## ukadoc の定め（逐語）

出どころ: <https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#introduction_drawmethod>（2026-11-28 に Web の頁で読んだ。ukadoc の文書 MCP はその日応答しなかった）。

- `blend-add-glow`（SSP 2.8.46）: 「_新規レイヤ_を加算(発光)合成で重ねる。」「CLIP STUDIO PAINTなど画像編集ソフトの加算(発光)（Add Glow）レイヤー合成に相当する。」着せ替え・element でも使える。シェルの descript.txt に `seriko.use_self_alpha,full` を置くことを勧める。
- `blend-color-dodge-glow`（SSP 2.8.46）: 「_新規レイヤ_を覆い焼きカラー(発光)合成で重ねる。」（処理内容は覆い焼きカラー(発光)に準ずる）。着せ替え・element でも使える。
- `blend-add-glow-fast`・`blend-color-dodge-glow-fast`（SSP 2.8.46）: 「_ベースレイヤ_の不透明度に応じて、_新規レイヤ_を加算(発光)合成で重ねる。」（覆い焼きカラー(発光)も同じ形）。`-fast` の項は「挙動はoverlay-fastと同様で外形は変わらないが、上書きの代わりに現在のサーフェスに対して○○合成処理を行う。」「名称中の「fast」は歴史的な経緯によるもので、処理速度が速いわけではない。」と書く。
- 式は載っていない。

## Current State（`draw-methods-blend` の着地の後の見込み）

- 語の表は D2D の重ね方 13 種・ブレンド 26 種の正規の名（`d2d-<D2D の列挙値の名>`）と `-source-atop` の組 25 を持ち、ukadoc の語はその別名。光る 2 種の 4 綴りは描けない語のまま（`warn!`・近い D2D の規則への読み替えはしない）。
- `draw-methods-blend` は、描く計画の重ね方（compose の `Mix`）と描画の木の節（wintf の `MixMode`）を、D2D の組み込みの規則でない合成（自前の効果）の腕を後で足せる形にしておく（同 spec の Requirement 5.4）。この spec はその腕を足す。
- wintf に自前の効果の前例は 0。束縛（`windows` 0.62.2）は自前の効果の口（`ID2D1EffectImpl`・`ID2D1DrawTransform`・`ID2D1EffectContext::LoadPixelShader`・`ID2D1Factory1::RegisterEffectFromString`）を持つ。HLSL を組む口（`Win32_Graphics_Direct3D_Fxc`＝`D3DCompile`）はワークスペースの features に無い。リポジトリに `.hlsl`・`.cso`・shader を組む `build.rs` は 0（`draw-methods-blend` の `research.md` §2.6）。
- CLIP STUDIO PAINT は合成の式を公開しておらず、公式の解説は「加算（発光）は半透明の所でも強く効く」「覆い焼き（発光）は不透明度 100% では覆い焼きと同じで、半透明では覆い焼きより強く効く」とだけ書く（`draw-methods-blend` の `research.md` §4.4）。
- 手元のゴースト（emo2・ぱすた・どっとさくら）・検体の `.nar` 10 個・試験の資材に、光る 2 種を書いたシェルは 0 件。

## Desired Outcome

- 光る 2 種と `-fast` 付きの 4 綴りで書いた部品・コマ・着せ替えが、GPU（D2D の自前の効果）で描かれる。CPU では合成しない。
- 4 綴りは、`draw-methods-blend` と同じ考えで、areka の正規の名（ukadoc 独自の合成なので D2D の列挙値の名は使えない＝名は要件の段の議題）の別名として読む。`-fast` 付きは `draw-methods-blend` の `-source-atop` の形（ベースの外形を変えない）に揃える。
- 見え方の式とその出どころを `doc/COMPAT_ARCHITECTURE.md` §8 に記し、網羅台帳の 4 行を実装済みにする。
- 決定論のテスト（WARP・色の各成分の許容差 1）で画素を固定し、実機で確かめる。

## Approach

- wintf に D2D の自前の効果を 1 つ足し、`draw-methods-blend` が残す腕（`Mix`・`MixMode`）から描く。2 入力（ベースの写し・新規レイヤ）の pixel shader で、発光の 2 種の式を持つ。
- 式は、CLIP STUDIO PAINT が公開していないので、要件の段で SSP の MCP で画素を測る（ukadoc が黙っている所は議題の前に SSP で測る決まり・毎回開発者の許しを取る・SSP に試験用のシェルを置くなら reload の許しも 1 回ごとに取る）。CLIP STUDIO PAINT の書き出した画素を見本にする道も候補。
- shader を組む道（`Win32_Graphics_Direct3D_Fxc` を features に足して起動のときに組むか、組んだバイト列をリポジトリに置くか）は設計の段。外部クレートはフォークも `[patch]` もしない。

## Scope

- **In**: 光る 2 種と `-fast` 付きの 4 綴りの正規の名と別名・wintf の自前の効果 1 つと、その登録と描き方・`-fast` 付きの形・ブレンドを描く口を持たない Windows での落とし先・範囲だけの描き直しの扱い・クリックの透過と当たり判定と `dump_surface` が画面と同じ答えを読むこと・決定論のテスト・網羅台帳の 4 行・§8・実機の確かめ・SSP の測り。
- **Out**: D2D の重ね方とブレンドの語（`draw-methods-blend`）・読み手の語の表の外・外形の求め方（`extent-element-offset`）・合成の精度（`compose-f16-precision`）。

## Boundary Candidates

- 式（SSP の測りから決める 2 種の色と α の式・`-fast` 付きの形）
- wintf の自前の効果（登録・入力の矩形・shader の組み立て・WARP での画素）
- 語の表と描く計画の腕（`draw-methods-blend` が残す余地へ乗せる）

## Out of Boundary

- D2D の組み込みの規則の見え方（`draw-methods-blend` が D2D の定義に決めた）。
- ほかの ukadoc 独自の合成が後で ukadoc に足されたときの扱い（そのときに起票する）。

## Upstream / Downstream

- **Upstream**: 着手中の `draw-methods-blend`（語の表・正規の名と別名・自前の効果の腕の余地・`-source-atop` の形・WARP の画素の檻）・完了 `wintf-d2d-composite-rules`（描画面ごとの入れ物・読み戻し）・完了 `draw-methods-canon`。
- **Downstream**: 無し（同じ自前の効果の型は、後で D2D に無い合成を足す spec が使える）。

## Existing Spec Touchpoints

- **Extends**: なし（`draw-methods-blend` の Out of scope からの切り出し）。
- **Adjacent**: `draw-methods-blend`（`method.rs`・`draw_plan.rs`・`plan_mix.rs`・emo-present の `draw_nodes.rs`・wintf の `draw/`・`draw_content.rs`）・`compose-f16-precision`（同じ wintf の描く中身）・`animated-image-import`（`method.rs`）。

## Constraints

- 描画は GPU（D2D）だけ。CPU の合成は候補にしない。今の絵の形（平行移動だけ）に合わせた仕組みを推さない（element ごとの行列の変換が近く入る）。
- 読めない値は使わずに `warn!`。失敗の道は必ず記録（`error!`＋`Err`）。テストは兄弟のファイル `*_tests.rs`。
- SSP を測るときは毎回開発者の許しを取る。試験の根・検体はワークツリーの `target\` の下だけ。

- **優先度の区分**: A（開発者が起票を頼んだ）。
- **版**: いつか（手元のゴーストと検体に使うものが無い・上流の `draw-methods-blend`〔v0.2.0〕の後の版）。版は棚卸で決め直してよい。
- **要件定義のモデル**: Opus（式は SSP の測りで決まり、語の表は `draw-methods-blend` の型どおり）。**設計の段は Fable の候補**（wintf に前例の無い自前の効果を起こし、効果の登録と shader の組み立ての道を新しく引く＝`kiro-requirements-discussion` Phase 5 の「先例の無い仕組みを起こす」）。
- **規模**: M（9〜14 タスクの見込み・見積もりは要件の段）。
- **分割の案**: なし（2 種は同じ自前の効果の中で式だけが違う）。
- **要件の段の議題**（答えで作業が変わるもの・ukadoc が黙っている点は SSP で測ってから）:
  1. 2 種の色と α の式（SSP の測り・CLIP STUDIO PAINT の画素のどちらを見本にするか。新規レイヤが半透明な所の効き方が普通の加算・覆い焼きとどう違うか）。
  2. 正規の名（ukadoc 独自の合成は D2D の列挙値の名を持たない。`draw-methods-blend` の `d2d-*` と並ぶ areka の名をどう付けるか）。
  3. `-fast` 付きを `draw-methods-blend` の `-source-atop` の形（D2D の `SOURCE_ATOP` で閉じる）で作れるか、自前の効果の中で外形を保つか。
  4. ブレンドを描く口を持たない Windows（自前の効果が使えない装置）での落とし先。
