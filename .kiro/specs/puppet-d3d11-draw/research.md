# ギャップ分析: puppet-d3d11-draw

- 調べた日: 2026-12-30。`requirements.md` は草案（未承認）を読んだ。
- 調べ方: リポジトリは `main` の `51b6da6` の後の作業木を読んだ。上流の nicxlive は `b406be421253b13792c6d5b8e4af2347d5fc9931`（この日の既定のブランチの先頭と同じ）を取り寄せ、コードだけを読んだ。D3D11 と D2D の決まりは Microsoft Learn で確かめた。
- **Linux のコンテナで書いた。GPU も Windows も使っていない。** 「未検証」と書いた項目は、コードか文書から読んだだけで、動かしていない。
- 行番号の前の `G/` は `crates/wintf/src/ecs/graphics/`、`nicx/` は上流の nicxlive の根を指す。
- この文書は材料と選択肢を並べる。決めるのは要件の討議と設計の段である。

## 1. 要約

- **wintf の描画の木は、外で描いた絵を今のままで受けられる見込みである。** 節の中身 `VisualDrawContent` は閉じた D2D の命令の列を持つ。D3D11 のテクスチャから作ったビットマップを描く命令を 1 つ記録すれば、節になる。命令の列は絵を参照で持つので、テクスチャを描き直しても列は作り直さずに済む。木の新しい種類の節は、無くても成り立つ。
- **マスクのずれの補正（Requirement 6）に要る「マスクの元が合成に属するか」を、`nicxlive-rs` の API は渡さない。** 行列の比べだけでは、合成の節の種類によって見分けられない。`nicxlive-rs` は承認済みだが未実装なので、今なら足せる。
- **小さい命令の列のテスト（Requirement 3 の 6・13 の 7）は、`nicxlive` の `Frame` では書けない。** 外から `Frame` を組み立てる口が無い。描き手の中心に自前の入力の型を置けば書ける。描き手を別のクレートに分ければ、C++ をビルドしないテストにもなる。
- **装置を失った後に要るのは、モデルの読み直しではなく Renderer の作り直しである。** ホストが失敗を返した Renderer は後始末のほかを受けず、読み直しではフレームの描き先 2 枚が古い装置のまま残る。
- D3D11 の描画の呼び出しは、リポジトリに 1 つも無い（あるのは読み戻し用のテクスチャの作成と写しだけ）。シェーダー・ブレンド・ステンシル・頂点の流し込みは全部が新規になる。HLSL をどう組むかの前例も無い。

## 2. 今のコードにある物

### 2.1 描画の木が外の絵を受ける道

| 確かめたこと | 場所 |
|---|---|
| 節の中身は `VisualDrawContent`（局所の外接矩形・閉じた命令の列・補間・混ぜ方）で、公開の型である | `G/visual/draw_content.rs:37` |
| 木の命令 `DrawCommand` は、描く 1 件・切り抜き・不透明度の層・まとめの種類だけを持つ。描く 1 件は命令の列の参照を持つ | `G/visual/draw/command.rs:18`・`:48` |
| 描く係は、1 件を `DrawImage` で再生する | `G/visual/draw/emit.rs:501` |
| 中身の変化は bevy の変化の印で拾い、節の版（`VisualVersion`）を上げる。命令の列が同じ物でも、印が立てば版は上がる | `G/visual/world_visual.rs:375-380`・`:451-453` |
| 版は件の `hash` と差分の鍵に入るので、版が上がればその件の範囲を描き直す | `G/visual/draw/builder.rs:484-501`・`G/visual/draw/diff.rs:284-308` |
| 変化が無い回は木を巡らずに抜ける | `G/visual/systems.rs:334-337` |
| 中身を作る前例: アトラスの頁の絵を命令の列に記録して節に載せる。`DrawBitmap` を使う所も在る | `crates/areka-emo-present/src/gpu_atlas.rs:455-518` |
| `GraphicsCore` は D3D11 の装置・D2D の装置と工場を公開の口で出す | `G/core.rs:252-277` |

D2D の文書は、命令の列はビットマップを参照で持つこと、Direct3D の絵は Direct3D の面を元にしたビットマップの `DrawBitmap` で載せられることを書いている（参照 1）。したがって次の 3 手で Requirement 1 の 1〜4 と 6 を満たせる見込みである（未検証）。

1. 描き先のテクスチャから `CreateBitmapFromDxgiSurface` でビットマップを作り、`DrawBitmap` 1 つの命令の列を記録して閉じる。作り直すのは、大きさか装置か合成の色空間が変わったときだけになる。
2. フレームごとに D3D11 で同じテクスチャへ描く。
3. `VisualDrawContent` の変化の印を立てる（`set_changed`）。

要件の Adjacent expectations に「この spec は、描画の木に載る中身の種類を 1 つ増やす」とあり、brief の Touchpoints も「新しい種類の描画の節を足す」と書く。**どちらも、必ず要る変更ではない。**

同じ列の使い回しで「前の絵が残る」ことが無いかは、WARP の普通のテストと、`degamma_image` の効果を通した列（2.5）の両方で確かめる必要がある。D2D が効果の答えを控えるかは文書に見つからなかった。

### 2.2 1 フレームの中で描く時点

- スケジュールは 13 本で、全部を UI スレッドで回す（`crates/wintf/src/ecs/world/mod.rs:48-64`）。順は Input → Update → PreLayout → Layout → PostLayout → UISetup → GraphicsSetup → Draw → PreRenderSurface → RenderSurface → Composition → CommitComposition → FrameFinalize（`:635-659`）。
- D2D の描画（`BeginDraw`〜`EndDraw`）は RenderSurface の `render_surface` に集まる（`G/systems/render.rs:249`）。PreRenderSurface の `update_draw_trees` が中身の変化を拾うので、**パペットを描くのは PreRenderSurface より前**である。
- 装置の失いの確かめと作り直しは GraphicsSetup の先頭にある（`mod.rs:306-316`）。

| 描く時点 | 良い点 | 悪い点 |
|---|---|---|
| Update（呼び手が自分の係で描く） | wintf のスケジュールに触らない。今の `areka` の表示も World を直接書く形なので揃う | 装置が失われた回は、確かめより前に描くので失敗する。次の回に回す |
| Draw（GraphicsSetup の後） | 作り直した装置をその回に使える | 係を登録する口を呼び手に求める。Tick と描画の時点が分かれる |

nicxlive は 1 つのスレッドに縛られ、型は `!Send` である（`nicxlive-rs/design.md:726`）。描き手も bevy の NonSend の資源として UI スレッドに置く形になる。

画面の更新は、旗が立った回だけ回る（`crates/wintf/src/ecs/world/tick_wake.rs`）。毎フレーム動かす呼び手は、公開の `TickWaker` で次の回を起こす必要がある（`tick_waker.rs:21-46`）。

### 2.3 装置の共有と排他

- 装置は `D3D11_CREATE_DEVICE_BGRA_SUPPORT` で作る。debug のビルドは `D3D11_CREATE_DEVICE_DEBUG` も付ける（`G/core.rs:311-327`）。`SINGLETHREADED` は付けない。
- 機能の水準は指定せず、作れた水準も見ない（`:317-326` の `None` 3 つ）。このとき OS は 11_0 → 10_1 → 10_0 → 9_3 → 9_2 → 9_1 の順に試す（参照 2）。**11_1 にはならず、9_x の装置もできうる。** シェーダーモデル 4.0 は 10_0 以上が要る。
- D2D の工場は `MULTI_THREADED` である（`G/core.rs:295-307`）。D2D の文書は、このとき自分で D3D11 か DXGI を呼ぶ所を `ID2D1Multithread` の `Enter`／`Leave` で囲むように求める（参照 3）。今のコードは、即時の文脈を使う読み戻しで `Enter`／`Leave` を呼んでいない（`G/readback.rs:420-423`）。UI スレッドだけで使うので、今は衝突しない。
- D3D11 の装置はスレッド安全だが、即時の文脈は「同時に 1 つのスレッドから使う」決まりである（参照 4）。上の 2 つを合わせると、Requirement 11 の 2 は「UI スレッドだけで描く」と「`Enter`／`Leave` で囲む」で守れる。後ろは保険になる。
- D2D と D3D11 は同じ即時の文脈の状態を触る。D2D が使った状態を元へ戻すかは、文書にはっきり書かれていない。`SwapDeviceContextState` の説明は、D2D のような部品がアプリの状態を保存して戻すのに使えると書くだけである（参照 5）。

| 状態の守り方 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| S1 | 描き始めに使う状態を全部置き、描き終わりに `ClearState` で空にする | 口が D3D11.0 だけで足りる | D2D が前の状態を当てにしていると壊れる（未検証） |
| S2 | `ID3D11DeviceContext1::SwapDeviceContextState` で、描き手だけの状態へ入れ替えて戻す | 互いの状態が混ざらない | D3D11.1 の口が要る。状態の物を装置ごとに 1 つ作る |

どちらでも、描き終わりに描き先を外さないと、D2D が同じテクスチャを読めない（描き先と読み元の同時の束縛は D3D11 が外す）。

### 2.4 テクスチャの形式

| 用途 | 候補 | 確かめること |
|---|---|---|
| メインの描き先 | `B8G8R8A8_UNORM`・α 掛け済み。D2D のビットマップの表に載る組で、入れ物の形式とも同じ（`G/color.rs:26`・参照 6） | 読み元と描き先の両方の印を付けること |
| 合成の描き先 | 4 チャネル。D2D へは渡さないので `R8G8B8A8_UNORM` でもよい | 作成の印は `render_target: true`（`nicx/core/unity_native.cpp:513`） |
| ステンシル | `D24_UNORM_S8_UINT`。D3D11 の装置にそのまま作れる見込み（未検証） | 作成は `channels: 1`・`stencil: true`（`:522`）。**作成の直後に、0 で埋めた 1 チャネルのバイト列で更新が来る**（`:276-288`） |
| 1 チャネル | `R8_UNORM`。D3D11 は無い成分を (0, 0, 1) で補うので、Requirement 7 の 3 の読み方と合う | — |
| 3 チャネル | DXGI に 24 ビットの形式が無いので、α=255 を足して 4 チャネルへ広げる | — |

メインの描き先にはステンシルが付いてこない。nicxlive がフレームごとに用意する 2 枚は、どちらもステンシル無しで作られる（`nicx/core/unity_native.cpp:1012-1025`）。メインのステンシルは描き手が自分で作る。

nicxlive は、使っても使わなくても viewport の大きさの描き先を 2 枚作らせる。この 2 枚をメインの描き先と予備（Requirement 12 の 5 の「前に描けた絵を残す」）に使うか、別に作って 2 枚を遊ばせるかは、設計で選べる。

### 2.5 合成の色空間

- `u8` と `f16` は、中身の側が直して載せる作りである。`f16` のとき、sRGB の絵は `degamma_image` を通した列にする（`crates/areka-emo-present/src/gpu_atlas.rs:396-431`・`G/color_effects.rs:82`・公開の口）。パペットも同じ効果を通せば、Requirement 8 の 4 の「画像の節と同じ色」になる見込みである。
- 描き手は、載せる先の合成の色空間（`ComposeMode`）を知る必要がある。呼び手が渡す値が 1 つ増える。要件には書かれていない。

### 2.6 自動の上げ下げ

- 上げる条件は「直近 1 秒に 8 回以上の更新」と形の見分けである（`G/visual/promotion.rs:14-22`・`:111-122`）。毎フレーム動くパペットの節は、回数の条件を必ず満たす。
- 形の見分けは、次のどれかに当たると上げない（`G/visual/promotion_shape.rs:79-110`）: 後に描く中身と重なる・まとめ（`VisualGroup`）や不透明度の層の中・`SOURCE_OVER` でない・親の描画面に収まらない。
- 範囲にはいつも 2 画素以上の余白が足される（`promotion_shape.rs:172-180`・`G/visual/draw/diff.rs:264-277`）。**窓いっぱいに描くパペットは「収まらない」に当たり、上がらない。** バルーンに当たる節を手前に重ねた窓（Requirement 13 の 9）でも上がらない。
- 上がった場合、当たり判定（`surface_alpha_at`・`G/readback.rs:64`）と `enqueue_surface_read`（`:268`）は、上げた節を重ねて答える。**`SurfaceReadback::read_pixel` と `read_all` は、持ち主の入れ物だけを読む**（`:169-192`）。仮定 1 の「読み戻しも合う」は、口によって成り立たない。

### 2.7 大きさと DPI

- 中身の外接矩形は 96 DPI の論理の単位で渡す決まりで、DPI に依った値を入れないよう注記がある（`G/visual/draw_content.rs:58-66`）。根の倍率は再生のときに掛かる（`G/systems/render.rs:37-56`）。Requirement 10 の 1（1 画素を 1 物理ピクセル）を満たすには、描く矩形か節の変形に倍率の逆数を掛ける。倍率が 1.25 などのとき、掛けて戻した行列が恒等からずれる分で画素が変わらないかを確かめる（未検証）。
- 節の位置が物理ピクセルの整数に乗らないと、線形の補間でぼける。位置は呼び手が決めるので、描き手の側だけでは守れない。
- 今のシェルの窓は、計画の節を「原寸のまとめの節」の下に置き、原寸で合成してから k 倍に広げる（`crates/areka-emo-present/src/mount.rs:16-19`）。**パペットの節をこのまとめの下に置くと、描いた後に伸び縮みし、Requirement 10 の 1 と合わない。** `puppet-shell` は、まとめの外（描画面の持ち主のすぐ下）に置く必要がある。申し送りの対象になる。
- nicxlive の viewport は射影行列と描き先の大きさを決める（`nicx/core/math/camera.cpp:77-95`・`nicx/core/unity_native.cpp:997`）。「呼び手が渡す描く大きさ」と `begin_frame` の viewport は同じ値でなければならない。`begin_frame` は 0 を誤りで断る（`nicxlive-rs/design.md:755`）ので、大きさが 0 のフレームは nicxlive の側にも存在しない。

### 2.8 装置の失い

- 装置が無効になると、wintf は**すべての節の `VisualDrawContent` を外す**（`G/systems/window_pos.rs:127-172`）。パペットの節は空になり、作り直した後に描き手が入れ直す。使い手への合図は `Res<GraphicsCore>` の変化である（`G/core.rs:134-139`）。
- 描画の失敗から装置の失いを記録する `note_draw_failure` は `pub(crate)` で、外のクレートからは呼べない（`G/core.rs:218`）。失いは次の回の `check_device_removed` が見つけるので、呼べなくても立ち直る。
- D3D11 の描画の呼び出しは結果を返さない。Requirement 12 の 5 の「失いでない失敗」が実際に起きるのは、テクスチャかバッファの作成と `Map` だけになる。
- nicxlive の側の決まり（`nicxlive-rs/design.md:351`・`nicx/core/unity_native.cpp:1002-1028`）:
  - ホストが失敗を返すと Renderer は `Poisoned` になり、`drop` と `close` のほかを断る。
  - フレームの描き先 2 枚は、viewport の大きさが変わらない限り作り直されない。`unload` → `load_*` では古い装置の 2 枚が残る。

### 2.9 テストの足場

| 確かめたこと | 場所 |
|---|---|
| WARP の装置で `GraphicsCore` を作る公開の口。D3D11 と D2D の両方の装置が取れる | `G/core.rs:163` |
| 木を画面の外へ描いて BGRA で読み戻す公開の口。D2D の装置を引数で受けるので、パペットの節とほかの節を同じ装置で描ける | `G/offscreen.rs:77` |
| `warp_d2d_device` は D2D の装置だけを返す。D3D11 の描画には使えない | `G/offscreen.rs:52` |
| WARP を許すのは「合成の答えの画素」と「ID の描き先の答え」だけで、許容差は ±1 | `.kiro/steering/tech.md:122`・`:146` |
| PNG を画素で比べる道具が在る。違いの数と最大の差は返すが、「差が 8 以下の割合」は返さない | `crates/surface-compare/src/lib.rs` |

Requirement 13 の 7 の画素のテストを WARP で回すには、`tech.md` に例外を足す必要がある（Requirement 15 の 7 が受け持つ）。シェーダーと三角形の塗りは、今の例外の言葉に入らない。

### 2.10 束縛・クレート・見張り

- areka は `windows` クレートを使わない。**クレートごとに `crates/tool-bindings/src/<package>.txt` の指示書から非公開の `src/bindings.rs` を作る**（`tech.md` の「Windows の API の束縛」）。足すのは「feature」ではなく、新しい指示書 1 枚である。
- 生成器のメタデータ（`windows-default` 0.102.1）を取り寄せて名前を探し、`D3DCompile`・`ID3D11Multithread`・`ID2D1Multithread`・`ID3DDeviceContextState`・`ID3D11RasterizerState`・`D3D11_BLEND_DESC` が在ることを確かめた。
- クレートをまたぐ COM は `wintf::com::shared` の包む型で渡す。`D3D11Device`・`D3D11DeviceContext`・`D2D1Bitmap1`・`D2D1CommandList` は在るが、テクスチャの型は無い（`crates/wintf/src/com/shared.rs:57-104`）。`puppet-hit-id` がテクスチャを受け取る形にするなら足す。
- 公開の口に束縛の型を出すと、`tools/bindings-api-guard.ps1` が赤にする。
- crates.io へ出すのは `dola`・`wintf`・`wintf-winmsg-executor` の 3 つで（`tools/crates-io.ps1:68`）、`nicxlive-rs` が 2 つ足す。新しいクレートは `publish = false # 理由` の行が要る（`:107`）。
- `crates/crate-survey/limits.toml` の 5 行は、新しいクレートを妨げない。`gate` は全体テストに入っていない（`doc/crate-survey.md`）。wintf から `nicxlive` への依存を禁じる行を足すことはできる。
- 1 ファイル 1,000 行の見張りは `crates/**/*.rs` の全部を見る（`crates/log-capture-kit/tests/file_length_guard_test.rs`）。指示書から作った束縛は測らない。触りうる wintf のファイルは最大 806 行（`G/composite.rs`）で、余りがある。

## 3. 要件と今のコードの対応

印は、**不足**＝新しく作る・**不明**＝動かして確かめる・**制約**＝今の作りか上流が形を決める・**在り**＝今の物で足りる、を表す。

| 要件 | 今ある物 | 印 |
|---|---|---|
| 1 節として出す | `VisualDrawContent`・変化の印・差分の描き直し（2.1） | 在り（同じ列の使い回しは不明） |
| 1 の 5 Visual を増やさない | 自動の上げ下げ（2.6） | 制約（討議 1） |
| 1 の 7 資源を解放する | 節が外れたことを知る口は bevy の仕組みに在る | 制約（nicxlive のテクスチャは Renderer の後始末まで消えない。5.2） |
| 2 頂点と画素 | なし | 不足 |
| 3 ブレンド | なし。4 種とも D3D11 の固定の混ぜ方で書ける。Multiply の α は `DEST_COLOR` を使えないので `DEST_ALPHA` にする（式は同じ） | 不足 |
| 4 マスク | なし | 不足 |
| 5 DynamicComposite | nicxlive がテクスチャを保つ | 不足 |
| 6 補正 | なし。API に属するかの情報が無い（4.1） | **制約** |
| 7 テクスチャ | `TextureHost` の形は決まっている | 不足 |
| 8 色と α | `degamma_image`・`ComposeMode`（2.5） | 在り（値の受け渡しは不足） |
| 9 代わりの描き方 | なし。`BlendMode` の番号 0・1・7・17 は上流の値と合う（`nicx/core/nodes/common.hpp:39-61`） | 不足 |
| 10 大きさ・当たり | 当たりは合成の後の α を読む（`crates/wintf/src/ecs/layout/hit_test/mod.rs:268`） | 在り（倍率の逆数は不明） |
| 11 共存 | 工場は `MULTI_THREADED`・UI スレッドに固定（2.3） | 不明（状態の守り方） |
| 11 の 7 GPU の時間 | なし。タイムスタンプの問い合わせの前例は無い | 不足 |
| 12 装置の失い | 確かめと作り直しの道（2.8） | 制約（Renderer の作り直し） |
| 13 照合 | `surface-compare`・取り寄せの道具（`nicxlive-rs`） | 不足。**参照の絵とパラメータの値がリポジトリに無い** |
| 14 issue の下書き | 原因の場所を 4.1 で確かめた | 在り |
| 15 影響を出さない | wintf の依存を変えない形が取れる（6 節の案 B） | 在り |

## 4. 骨組みを変えうる点

### 4.1 マスクの元が合成に属するか

上流のコードで確かめたこと:

- 合成を描く間のカメラの位置は、原点に拡大と回転だけを掛けて求めるので、いつも (0,0) になる（`nicx/core/render/command_emitter.cpp:216-231`）。issue の下書きの原因の場所として使える。この不具合は、上流の今の先頭にも残っている。
- 合成の節には 2 種類ある。どちらも `BeginDynamicComposite` を出す。
  - **`Composite`**: 子に専用の `modelMatrix` と `renderMatrix` を置く（`nicx/core/nodes/composite.cpp:559-569`）。`DynamicPass::auto_scaled()` が真になる（`:498-502`）。
  - **それ以外の `Projectable`**: 子に専用の `modelMatrix` だけを置く（`nicx/core/nodes/projectable.cpp:695-718`）。`renderMatrix` は、外のパーツと同じ「合成用のカメラ × パペットの変換」のままになる（`nicx/core/nodes/part.cpp:733-742`）。`auto_scaled()` は偽である。
- `ApplyMask` が渡すのは、マスクの元の `DrawPart`（番号・行列・頂点など）だけである。どの合成の子かは渡さない（`nicxlive-rs/design.md:871-896`）。

つまり、`Composite` の中では `renderMatrix` を同じ合成の `DrawPart` と比べて見分けられる見込みだが、`Projectable` の中では行列で見分けられない。Requirement 6 の 2（属する元は置き直さない）を外すと、合成の中どうしのマスク（両目の虹彩など）が崩れる。

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| M1 命令の列から推し量る | `auto_scaled()` が真なら行列を比べる。偽なら、同じ合成の区間に同じ番号の `DrawPart` が在るかを見る | `nicxlive-rs` を変えない | 自分は描かれずにマスクの元だけになる子を、外のパーツと取り違える。`Composite` でも、パペットの変換が恒等に近いと行列の差が奥行きの成分だけになる |
| M2 `nicxlive-rs` に足す | shim がノードの親をたどり、「今の合成に属するか」を `ApplyMask` に入れる | 取り違えが無い | 承認済みの設計を直す。実装の前なので手戻りは要件・設計・タスクの文だけ |
| M3 `Composite` だけを補正する | `auto_scaled()` が真の合成だけを M1 の行列の比べで扱い、偽なら置き直さない | 小さい。Midori の髪の影は brief の書き方（`childOffscreenMatrix`）から `Composite` と読める | ほかのモデルの `Projectable` でずれが残る。Aka と Arch-chan がどちらを使うかは未検証 |

補正の行列に要る値は次のとおりである。

- 合成の四角形は、EndDynamicComposite の直後に、同じ処理の中で必ず出る（`nicx/core/nodes/projectable.cpp:767-794`）。間に入りうるのは、四角形自身のマスクの命令だけである。仮定 3 の「四角形が同じフレームに無い」場合は、コードを読む限り起きない。中身のマスクは四角形より先に来るので、命令の列を先に 1 回見ておく必要がある。
- `Composite` の四角形の `renderMatrix` は、パペットの拡大と回転を打ち消した行列である（`nicx/core/nodes/composite.cpp:604-628`）。マスクの元をメインの絵に置く行列には使えない。メインのほかの `DrawPart` の `renderMatrix` を借りるか、マスクの元の `renderMatrix` から合成用のカメラを外し、メインのカメラを掛ける。
- 合成が入れ子のとき、四角形は親の合成の描き先に置かれる。Requirement 6 の 1 の「メインの絵の中で」は、入れ子を 1 段ずつたどる計算になる。

### 4.2 命令の列を組み立てるテスト

`Frame`・`DrawPart`・`DynamicPass` は欄を公開せず、作る口も無い（`nicxlive-rs/design.md:838-900`）。`OwnedFrame` は `Frame` の写しからしか作れない。Requirement 3 の 6 と 13 の 7 は、決めた命令の列を描き手へ渡せることを前提にしている。

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| F1 描き手に自前の入力の型を置く | 描く部分は借用の構造体の列を受ける。`Frame` からの写し替えは 1 か所に置く | テストが nicxlive の実行時に依らない（クレートも分ければ C++ のビルドも要らない。6 節）。`nicxlive-rs` の API が変わっても直す所が 1 つ | 型が二重になる |
| F2 `nicxlive` にテスト用の組み立ての口を足す | 機能 `test-support` で `Frame` を作れるようにする | 型が 1 つで済む | 承認済みの設計を直す。crates.io に出すクレートの口が増える |
| F3 小さい `.inx` を自作する | モデルを読ませて命令を作らせる | 口が増えない | 値を直接は選べない。どの不具合かが nicxlive と描き手で分かれない |

### 4.3 HLSL の組み方

| 案 | 良い点 | 悪い点 |
|---|---|---|
| H1 実行時に `D3DCompile` | 作り直しの道具が要らない。`d3dcompiler_47.dll` は Windows 10 に入っている（参照 7） | 起動の後の最初の表示が遅れる。exe の取り込み表に DLL が 1 つ増える。シェーダーの誤りが実行時まで分からない |
| H2 `build.rs` で組む | ソースと中身がいつも合う | Windows でしか組めない。リポジトリは生成物を `build.rs` で作らない決まりを束縛で採っている（`tech.md`） |
| H3 組んだバイト列をコミットする | 実行時も `build.rs` も要らない。束縛と同じ「生成物をコミットし、食い違いを `--check` で見る」形に揃う | 道具が 1 つ増える。OS の `d3dcompiler_47.dll` の版でバイトが変わると、確かめが赤になりうる（未検証） |

描き手のクレートを `publish = false` にするなら、crates.io への公開と docs.rs の制約はどの案にも掛からない。シェーダーは頂点 1 つと画素 2 つ（普通・マスクの元）で足りる見込みである。`puppet-blend-full` が後で増やす。

UV の範囲の外（Requirement 2 の 4）は、サンプラーの境界色ではなくシェーダーの判定で書く。境界色は、範囲の内側の縁の画素にも透明を混ぜる。参照のホストはシェーダーで判定している（`nicx/webgl_backend/webgl_backend.js:254-261`）。

### 4.4 縮小したときの画質

- 作成の呼び返しの `mip_levels` はいつも 1 である（`nicxlive-rs/design.md:953`）。brief の「ミップは nicxlive の側」に当たる処理は、固定したコミットの呼び返しには無い。Unity と WebGL の参照のホストもミップを使わず、双線形で読む（`nicx/unity_backend/unity_backend.cs:641-658`・`nicx/webgl_backend/webgl_backend.js:1606-1613`）。
- モデルの絵を半分より小さく描くと、双線形だけでは元の画素を飛ばして読む。デスクトップのシェルは小さく出すことが多いので、線の途切れや、動いたときのちらつきが見えうる（見え方は未検証）。
- 要件はミップに触れていない。双線形だけにすると参照の絵と合わせやすく、ミップを足すと縮小の見た目がよくなる代わりに参照の絵との差が増える。

### 4.5 対の合わない命令

上流は、マスクの元の 1 つ目が作れないとき、`BeginMask` を出さずに `BeginMaskContent` と `EndMask` を出すことがある（`nicx/core/render/command_emitter.cpp:118-147`）。壊れたモデルでなくても、インデックスが 0 個のパーツをマスクの元にすれば起きうる。Requirement 9 の 6 の決まり（合わない命令だけを飛ばす）なら、中身はマスク無しで描かれる。前の区間のステンシルが残ったまま中身を試さないよう、テストの 1 件に入れる。

## 5. 直すか補う必要がある要件

### 5.1 今のコードか上流と合わない

| 要件 | 合わない点 | 直す向きの案 |
|---|---|---|
| 5 の 8・12 の 2・12 の 3 | 「モデルの読み直し」では戻らない。Renderer の作り直しが要る（2.8） | 「Renderer を作り直してモデルを読む」に変える |
| 6 の 1・6 の 2 | 属するかを見分ける情報が、上流の API に無い（4.1） | M1〜M3 のどれかを選ぶ。M2 なら `nicxlive-rs` の要件 9 か 10 に 1 項を足す |
| 7 の 2 | ステンシル用のテクスチャにも、0 のバイト列で更新が来る（2.4）。書く先が無い | 「ステンシル用は、更新を受けても何もせずに成功を返す」を足す |
| 3 の 6・13 の 7 | `nicxlive` の型では、決めた命令の列を作れない（4.2） | 要件の文はそのままでよい。設計で F1〜F3 を選ぶ |
| Adjacent expectations の wintf の行 | 「中身の種類を 1 つ増やす」は必ずしも要らない（2.1） | 「wintf に足す物は無いか、最小にする」に変える |

### 5.2 互いに読みが割れる

- **1 の 7 と 5 の 6・7 の 4**: 節が木から外れても、nicxlive が作らせたテクスチャは Renderer の後始末まで消せない。1 の 7 の「その節のために作った GPU の資源」がメインの描き先だけを指すのか、Renderer ごと手放すことまで求めるのかを書く。
- **5 の 7 と 12 の 4**: 装置が無い間は「1 フレームも飛ばさずに描く」を守れない。装置を失った時点で作り直しになるので実害は無いが、5 の 7 に「装置が在る間」を足すと割れない。
- **5 の 7 と 10 の 3**: 大きさが 0 のときに「描かずに空の絵とする」と、合成の描き先の中身が古くなる。`begin_frame` が 0 を断るので（2.7）、大きさ 0 のフレームは作れない。10 の 3 は「nicxlive を進めない」の意味だと書く。
- **7 の 5**: 失敗を返すと Renderer 全体が使えなくなる。1 枚の作成に失敗しただけでモデルが丸ごと出ない。これでよいかを確かめる。
- **10 の 5**: `SurfaceReadback` は上がった節を含まない（2.6）。どの読み戻しの口を指すかを書く。

### 5.3 書かれていないこと

- 装置の機能の水準が 10_0 より低いときの扱い（2.3）。「描けない」として 12 の 6 と同じ道に乗せる案がある。
- 合成の色空間を呼び手が渡すこと（2.5）。
- 縮小したときの画質（4.4）。

## 6. 進め方の案

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **A** wintf を広げる | D3D11 の描き手と、テクスチャの節（`DrawCommand` の新しい種類）を wintf に入れる | COM の扱いと排他が 1 か所に集まる | `DrawCommand` を分ける所（`build`・`emit`・差分・上げ下げの見分け・テスト）に全部手が入る。crates.io に出すクレートへパペット専用の描画が入る |
| **B** 新しいクレートだけで作る | wintf は変えない。描き手のクレートが `GraphicsCore` の装置で描き、`VisualDrawContent` に `DrawBitmap` の列を入れる | wintf の画素が変わる心配が無く、15 の 1 と 3 が自然に守れる。`crate-tangle-*` や wintf を触る spec と同じウェーブに置ける可能性が出る | 同じ列の使い回しが D2D の動きに頼る（文書の裏づけは在る・未検証） |
| **C** 新しいクレート＋ wintf に小さい口 | B に加えて、wintf に「テクスチャから中身を作る」関数か、テクスチャの包む型を足す | `puppet-hit-id` など 2 つ目の使い手が同じ口を使える | 使い手が 1 つの間は要らない口になる |

クレートの分け方は、B と C のどちらでも次の 2 通りがある。

- **1 つ**: nicxlive のホスト・写し替え・D3D11 の描き手を 1 つのクレートに置く。4.2 の F1 を採れば、描く部分のテストは nicxlive の実行時を起こさずに書ける。ただし、クレートのビルドには C++ が要る。
- **2 つ**: D3D11 の描き手（nicxlive に依らない）と、nicxlive とつなぐクレートに分ける。描き手のテストに C++ が要らなくなる。`puppet-blend-full` は前者だけ、`puppet-shell` は後者だけを見る。クレートが 1 つ増える。

確かめ用のプログラムは、新しいクレートの `examples/` に置く形が `areka` のほかのクレートと揃う。窓を出す走りは `tools/real-run.ps1` で包む（`tech.md`）。

**手間とリスク**

- 手間: **XL（2 週間より長い）**。D3D11 の描画の一式・補正・ホスト・照合の材料・確かめ用のプログラムがすべて新規で、上流の `nicxlive-rs` の着地も待つ。
- リスク: **中〜高**。描画の式と順は brief と参照のホストで決まっているが、D2D と D3D11 の状態の分け方・補正の見分け・縮小の画質は動かすまで分からない。参照の絵が届かないと、Requirement 13 を始められない。

**設計へ持ち越す推し**（決定ではない）: 案 B を軸にし、足りない口が見つかったら C へ寄せる。4.1 は M2、4.2 は F1、4.3 は H3 か H1、2.3 は S2 を先に試す。最初のタスクに「WARP で、三角形 1 つを描いたテクスチャを節に載せ、同じ列のまま描き直して木の答えが変わる」試しを置くと、案 B が成り立つかを早く確かめられる。

## 7. 決めること

### 7.1 要件の討議で開発者に決めてもらう

1. **マスクの元が合成に属するかの見分け方**（4.1）。`nicxlive-rs` に 1 項を足すか（M2）、命令の列から推し量るか（M1）、`Composite` だけを補正するか（M3）。`nicxlive-rs` の実装が始まる前に決めると手戻りが小さい。
2. **装置を失った後の戻し方**（仮定 8・5.1）。呼び手に Renderer の作り直しまで求める形でよいか。
3. **参照の絵 3 枚・パラメータの値・大きさ・Tick の回数**（仮定 9）。リポジトリに無いので、開発者に出してもらう。合否の数字も仮の値である。
4. **画素のテストに WARP を許すか**（仮定 9・2.9）。`tech.md` の例外を広げる。
5. **縮小したときの画質**（4.4）。双線形だけにするか、ミップを作るか、後の spec に回すか。
6. **パペットの節の自動の上げ下げ**（仮定 1・2.6）。窓いっぱいのパペットは今の決まりで上がらないので、「外さない」のままでも Visual はほとんど増えない。これで brief の「Visual を増やさない」を満たすとみなすか。
7. **テクスチャを 1 枚作れないときに、モデルを丸ごと諦めてよいか**（7 の 5・5.2）。
8. **5.1 と 5.2 の文の直し**。上の決定と独立に直せる物は、一括で認めてもらえば済む。

仮定 2（平滑化なし）・4（sRGB の値のまま）・5（`f16` は最後に直す）・6（代わりの描き方）・7（速さは測るだけ）・10（issue は英語）・11（別のクレート）は、今のコードと上流のコードのどちらとも矛盾しない。仮定 3 の場面は起きない見込みである（4.1）。

### 7.2 設計で決められる

1. 案 A・B・C とクレートの分け方・名前（6 節）
2. 描き手の入力の型（4.2 の F1〜F3）
3. HLSL の組み方（4.3 の H1〜H3）
4. 即時の文脈の状態の守り方（2.3 の S1・S2）と `Enter`／`Leave` の囲い方
5. パペットを描く時点（2.2）
6. メインの描き先に nicxlive の 2 枚を使うか、別に作るか。前の絵を残す予備の持ち方（2.4・2.8）
7. 頂点の流し込み方。共有バッファは x の列と y の列に分かれている（`nicxlive-rs/design.md:902`）ので、入力スロットを分けて `f32` 1 つずつ読むか、詰め直すか。共有バッファはプロセスの全部のパペットの合計なので、2 体のときは 1 体ぶんの描画でも全部を上げることになる
8. 倍率の逆数の掛け方（2.7）
9. 機能の水準が低い装置の扱い（5.3）
10. 照合の道具を `surface-compare` に足すか、別に書くか（2.9）
11. 上流の直しを赤で知らせるテスト（6 の 7）の作り。固定したコミットの Midori の実際の命令で、マスクの元と中身のずれを数で確かめる形が候補になる。モデルの取り寄せが要る

### 7.3 動かして確かめること（Research Needed）

1. 同じ命令の列のまま、テクスチャの描き直しが画面に出るか。`degamma_image` を通した列でも出るか（WARP と実の GPU）
2. D3D11 の描画の前後で、D2D の文字と画像の画素が 1 つも変わらないか
3. BGRA の描き先と `D24_UNORM_S8_UINT` の組が、WARP と実の GPU で動くか
4. 倍率 1.25・1.5・1.75 で、1 画素が 1 物理ピクセルに乗るか
5. Aka と Arch-chan の合成が `Composite` か、それ以外の `Projectable` か
6. Arch-chan の DrawPart 39 件のうち 36 件に入る emissive か bump のハンドルを無視して、絵が崩れないか（討議 6 の食い違い）
7. H3 を採る場合、`d3dcompiler_47.dll` の版でバイト列が変わるか

### 7.4 ほかの spec への申し送りの候補

- `nicxlive-rs`: 7.1 の 1 で M2 を選んだとき、`ApplyMask` に「今の合成に属するか」を足す。
- `puppet-shell`: パペットの節を原寸のまとめの外に置く（2.7）。装置を失ったら Renderer を作り直し、パラメータの値を入れ直す。
- `puppet-hit-id`: 補正した後の頂点の位置を受け取る口が要る。今の `IdTarget` は D2D の形とマスクだけを塗る（`G/id_target.rs:64-90`）。

## 8. 参照

1. ID2D1CommandList の説明（命令の列とビットマップの参照・Direct3D との組み合わせ）: https://learn.microsoft.com/windows/win32/api/d2d1_1/nn-d2d1_1-id2d1commandlist
2. D3D11CreateDevice の `pFeatureLevels` が NULL のときの順: https://learn.microsoft.com/windows/win32/api/d3d11/nf-d3d11-d3d11createdevice
3. Multithreaded Direct2D Apps: https://learn.microsoft.com/windows/win32/direct2d/multi-threaded-direct2d-apps
4. Introduction to a Device in Direct3D 11: https://learn.microsoft.com/windows/win32/direct3d11/overviews-direct3d-11-devices-intro
5. ID3D11DeviceContext1::SwapDeviceContextState: https://learn.microsoft.com/windows/win32/api/d3d11_1/nf-d3d11_1-id3d11devicecontext1-swapdevicecontextstate
6. Supported Pixel Formats and Alpha Modes: https://learn.microsoft.com/windows/win32/direct2d/supported-pixel-formats-and-alpha-modes
7. Framework package dependencies（`D3DCompiler_47.dll` と Windows 10）: https://learn.microsoft.com/gaming/gdk/docs/features/common/packaging/packaging-framework-packages
8. nicxlive: https://github.com/nijigenerate/nicxlive （`b406be421253b13792c6d5b8e4af2347d5fc9931`）
