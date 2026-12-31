# Brief: puppet-d3d11-draw

> 区分 D（夢）。nijilive のパペットを D3D11 で描き、今の D2D の描画の木へ合成する。パペットのシェルの描く本体。

## Problem

- nicxlive は絵を描かず、描画の命令の列と共有バッファを渡すだけ（`nicxlive-rs` の brief）。描くのはホストの仕事。
- areka の描画は D2D だけで、変形したメッシュとステンシルのマスクを描けない。シェーダーも頂点の描画も 1 つも無い。

## Current State

- `wintf/src/ecs/graphics/core.rs` の `GraphicsCore` が D3D11 のデバイス（BGRA 対応）・DXGI・D2D のデバイスと文脈を持つ。D3D11 は D2D の下地にだけ使っている。
- シェルは 1 窓に 1 つの Visual の描画面（`areka-emo-present/src/mount.rs` の `VisualMount`）。要素は Visual ではなく描画の木の節（`VisualDrawContent`・`VisualGroup{mix}`・`VisualTransform`）で、wintf が D2D で 1 枚の合成の面へ描く（`wintf/src/ecs/graphics/systems/render.rs`・`surface.rs`）。
- `VisualGroup`（透明の別描きを親へ混ぜる）が DynamicComposite に近い。
- 合成のスワップチェーンを DComp の Visual に載せる試しは `crates/pilot/examples/pilot-clickthrough-alpha-toggle/` で済んでいる（`doc/click-through.md` の「3D/Live2D」）。この spec はその道を採らない（下の Approach）。

描画の意味（開発者の側で Midori を描いて確かめた・参照のホストは nicxlive の Unity と WebGL）:

- **行列**: `vertex + deform - origin` に `renderMatrix * modelMatrix`（行優先のまま）を掛ければ NDC になる。射影とパペットの拡大・移動は `renderMatrix` に入っているので、ホストで別に掛けない。z は使わない（深度の試験なし）。HLSL へは `row_major` か転置で渡す。
- **画素の式**: テクスチャをバイリニアで読み、`screenColorize(tex.rgb, tex.a) * tint`、出力は `(rgb*opacity, tex.a*opacity)`。
- **ブレンド（固定機能で写せる 4 種・両ホストで一致）**: Normal／Multiply＝`DstColor / OneMinusSrcAlpha`／LinearDodge＝色 `One / OneMinusSrcColor`・α `One / OneMinusSrcAlpha`／ClipToLower＝`DstAlpha / OneMinusSrcAlpha`。
- **マスク**: `BeginMask` でステンシルを消し、`ApplyMask` で Replace で書き、中身は Equal 1 で試す。`maskThreshold` の捨ては D 版の方式（マスクの元を描くときだけ `tex.a <= threshold` を捨てる）。Unity の方式（全パーツで捨てる）は採らない。影の縁が硬くなる。
- **DynamicComposite**: 描き先を切り替えて消し、終わったら普通の DrawPart の四角形（UV 0..1）で合成する。描き先の v は「v=0 がクリップの上端」。目の合成では ClipToLower が描き先の中に積もった α で虹彩を切る。
- **テクスチャ**: 呼び返しの生のバイトは上の行から、UV の v=0 が上端。チャネルの変換とミップは nicxlive の側。
- **UV が [0,1] の外に出る頂点がある**（Midori で u -0.48..1.31・v -0.67..1.50）。参照のホストは外の画素を透明として捨てる。
- **同じパーツを続けて 2 回描くパケットが 7 件ある**（全部 DynamicComposite の中）。参照のホストはそのまま 2 回描く。勝手に除かない。

Midori が使う物（既定の状態）: 命令 220（DrawPart 97・マスク区間 29〔メインの描き先 17・DynamicComposite の中 12〕・DynamicComposite 3）・ブレンドは Normal 74・Multiply 8・LinearDodge 7・ClipToLower 8・DynamicComposite の描き先は 753×714（髪の影）・193×150 と 204×155（両目）。

**見つかったずれ（DynamicComposite の中のマスクの行列）**: 髪の影の合成の中で、影のパーツは「顔のパーツをマスクの元にする区間」で描かれる。マスクの元は合成の外のパーツで、普通の描画の空間（合成用のカメラ × パペットの変換）で出てくる。このカメラは `QueueCommandEmitter::beginDynamicComposite` が置くが、位置がいつも (0,0) なので、合成の子の行列（`childOffscreenMatrix`・`offscreenRenderMatrix`）と合わない。実測でマスクの元は y[-1.32,-0.69]、中身は y[-0.25,0.25] で重ならず、影が全部落ちて顔に平らな帯が出る。マスクの元を四角形の逆写像で描き先の空間へ置き直すと、影が正しく出る（`midori-default-maskfix.png`）。メインの描き先のマスクにはこのずれは無い。

## Desired Outcome

- パペットを D3D11 でテクスチャへ描き、今の D2D の描画の木の 1 つの節として合成できる。バルーン・DPI の倍率・当たり判定の層は今のまま使える。
- Midori の 3 状態（既定・両目を閉じる・表情と姿勢を変える）が、開発者の側のソフトウェアの描画の PNG と見比べて同じに描ける。髪の影が出て、顔の帯が出ない。Aka と Arch-chan でも崩れない。
- 固定機能で写せる 4 種のブレンドとマスクと DynamicComposite を描ける。残りのブレンドは `puppet-blend-full`。

## Approach

- **描く場所**: D3D11 でテクスチャへ描き、DXGI の面から D2D のビットマップにして、描画の木の節として合成する。デバイスは `GraphicsCore` の物を共有する。D2D と D3D11 が同じ文脈を使う間の排他を守る。
- **採らない案**: 別の合成のスワップチェーンの Visual を立てる案。重ね順・当たり判定・クリック透過を作り直すことになる。
- **DynamicComposite の中のマスクのずれ**: areka の側で補正する（マスクの元を四角形の逆写像で描き先の空間へ置き直す）。nicxlive はフォークも差し替えもしない。上流（nicxlive）への issue の文面を下書きし、投稿は開発者の承認を得てから。上流で直ったら補正を外せるよう、補正を 1 か所にまとめる。
- **バッファ**: 頂点・UV・deform は毎フレーム全部を上げるところから始める。変わった所だけを上げるのは、測ってから。インデックスは `DXGI_FORMAT_R16_UINT`。
- emissive・bump の有無は `textureHandles[1..2]` が 0 かで決める（`textureCount` を信じない）。

## Scope

- **In**: シェーダー（頂点・画素）・ブレンドの 4 種・ステンシルのマスク・DynamicComposite・テクスチャの呼び返しで D3D11 のテクスチャと描き先を作ること・D2D の木への合成・DynamicComposite の中のマスクの補正・上流への issue の下書き・デバイスを失ったときの作り直し。
- **Out**: 残りのブレンド 15 種・多段のブレンド・emission と bump（`puppet-blend-full`）・シェルとしての読み込みと `\s`（`puppet-shell`）・当たり判定（`puppet-hit-id`）。

## Boundary Candidates

- D3D11 の描き手（命令の列 → 描画の呼び出し）
- D2D の描画の木への合成の節
- DynamicComposite の中のマスクの補正

## Out of Boundary

- パペットの読み込みと Tick（`nicxlive-rs`）
- どのパペットをいつ描くか（`puppet-shell`）

## Upstream / Downstream

- **Upstream**: `nicxlive-rs`・wintf の `GraphicsCore` と描画の木
- **Downstream**: `puppet-blend-full`・`puppet-shell`・`puppet-hit-id`

## Existing Spec Touchpoints

- **Extends**: なし（wintf に新しい種類の描画の節を足す）
- **Adjacent**: wintf の描画の木と合成のメソッド（`draw-methods-blend`・`draw-methods-glow`）・`crate-tangle-*`（背骨を触る間は同じウェーブに置かない）

## Constraints

- 描画は GPU。CPU で描く案は出さない。
- 1 窓 1 Visual の作りを守る。Visual を増やさない。
- sRGB の扱い（テクスチャのバイトの値をそのまま使うか、線形の描き先を挟むか）は要件の段で決める。
- 時刻は正確に扱う。Tick には実際の経過時間を渡し、丸めない。
- 描画の窓の借用（Emit から Flush まで）を越えて命令とバッファを持たない。

## 申し送り（`nicxlive-rs` より・2027-01-01）

`nicxlive` と `nicxlive-sys` ができた。根拠は `.kiro/specs/completed/nicxlive-rs/tasks.md` の Implementation Notes（括弧の中は項の番号）。実装の前に、要件・設計・タスクを次の点で見直す。

- **2 チャネルのテクスチャが届く**（7.5）: 灰色とアルファの PNG は、`format` が 2 のまま届く。1 つ目のバイトが灰色、2 つ目がアルファである。今の `requirements.md`・`design.md`・`tasks.md` は 1・3・4 チャネルだけを受け、ほかを誤りにするので、このままだと、そのモデルの読み込みが失敗する。
  - 決めること: 上流の参照のホストと同じ絵にするか、灰色とアルファの絵として描くか。参照のホスト（`webgl_backend.js` は `gl.RG`、`unity_backend.cs` は `RG16`）では、赤が灰色、緑がアルファになる。
- **Tick したフレームは全部描く**（9.2）: 1 回でも描かないと、合成の絵が欠けたままになる。要件 5 の 7 と設計の `advance` は、この決まりに合っている。
- **2 体のときの時間を早めに測る**（7.6）: Tick と取り出しだけで、2 体は中央値 13.7 ミリ秒・95% の値 19.8 ミリ秒だった（1 体は 4.1 と 5.1・Midori・x64・1 回の計測）。描く時間は含まない。原因は調べていない。
- **的は x64 と ARM64**（i686 は外した）。
