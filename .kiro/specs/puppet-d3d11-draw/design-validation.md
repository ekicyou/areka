# 設計の検証: puppet-d3d11-draw

- 検証した日: 2026-12-30。対象は `design.md`（`design-generated`・未承認）と `requirements.md`（承認済み）。
- 調べ方: `crates/wintf/src/ecs/graphics/` のコード、`nicxlive-rs` の設計とタスク、nicxlive の `b406be4` のソース、Microsoft Learn（`CreateDeviceContextState`・`SwapDeviceContextState`）と突き合わせた。
- **D3D11 と D2D の動きは、コードと文書を読んだだけで、動かしていない。** 設計の W1〜W7 は Windows で測るまで決まらない。設計に載っている Linux の実測値も、測り直していない。

## 要約

描き方の式・ブレンドの係数・ステンシルの順・合成の描き先の上下・マスクの補正には、誤りが見つからなかった。wintf を変えずに `VisualDrawContent` へ載せる形も、今のコードと合う。一方、書かれた型とファイルの置き場のままではコンパイルできない所が 3 つある。どれも設計の文を直せば済み、骨組みは変わらない。

判定は **GO（条件つき）** である。タスクを作る前に、下の 3 件を設計に反映する。

## 重大な指摘

### 1. `tests/` のテストが、クレートの非公開の物を使っている

- **問題**: `tests/models/` は別のクレートとしてコンパイルされるので、公開の口（`PuppetView`・`PuppetOptions`・`PuppetError`）しか使えない。ところが、次の 2 つは `pub(crate)` の物を要る。
  - `upstream_mask_test`: 補正した頂点の位置を求めるのに、`convert` と `mask_place` の `find_quads`・`into_composite`・`place` を使う。
  - `lifecycle_test` の「後始末の後に表が空」: `TextureTable::len` を使う。`PuppetView` を捨てた後に表を見る口も無い。
- **影響**: 要件 6.7（上流の直しを赤で知らせる）と 7.7（後始末で 0 枚）を確かめるテストが書けない。実装の途中で、テストのために公開の口を広げることになる。
- **直し方**: `tests/models/` の 5 ファイルを `src/model_tests/` へ移し、`lib.rs` から `#[cfg(test)] mod model_tests;` で読む。`measure_tests` も同じ `support.rs` を使えるので、モデルの置き場と直列の錠が 1 か所になる。表が空かは、`PuppetView` の破棄を通さず、`Renderer::close` が返すホストの `textures.len()` で見る。`tests/midori/`（値と絵）と `tests/support/bindings.rs`（例が使う）は今の場所に残す。
- **要件**: 6.7, 7.7, 11.7, 13.1〜13.6
- **設計の箇所**: 「Directory Structure」・「補正を外す時期の知らせ」・「Integration Tests」

### 2. 即時の文脈の番人を、書かれた型のままでは守れない

- **問題**: 設計は「`TextureTable` の更新と `Painter` の描画は、必ず `enter` の中で即時の文脈に触る」と決めている。書かれた型と手順は、この決まりと 3 か所で合わない。
  - `TextureTable::update` は `Gpu` を受け取らず、`D3dHost` の欄は `textures` だけである。nicxlive の呼び返しの中で `enter` を呼ぶ道が無い。
  - `Painter` の手順 1 は、手順 2 の `enter` より前に 2 本のバッファを上げる。`Map` は即時の文脈の呼び出しなので、`Enter`／`Leave` の外で触ることになる。
  - 手順を入れ替えても、`ContextGuard<'_>` が `Gpu` を借りている間は、バッファを大きく作り直す `&mut Gpu` の処理を呼べない。
- **影響**: 要件 11.2（D2D と奪い合わない）の守りに穴が空くか、実装者が所有の形を作り直す。
- **直し方**:
  1. 装置・即時の文脈・`ID2D1Multithread`・状態の物の 4 つを `GpuContext`（COM の参照の写しを持つ `Clone` の型）にまとめ、`gpu.rs` に置く。`enter` はこの型に移す。
  2. `ContextGuard` は借用でなく参照の写しを持つ。`Gpu` を借りないので、番人を持ったままバッファを作り直せる。
  3. `TextureTable::new` は `GpuContext` の写しを受け取って持ち、`update` の中で `enter` する。
  4. `Painter` の手順を「`enter` → バッファを上げる → メインのステンシルを用意する → 描き先を消す → 描く」に替える。失敗は描き先を消す前に返るので、決めたこと 6 の約束は変わらない。
- **要件**: 11.2, 7.2, 12.5
- **設計の箇所**: 「TextureTable」・「Gpu」の文脈の番人・「Painter」の手順

### 3. `TextureHandle` を作る口が `nicxlive` に無い

- **問題**: `nicxlive-rs/design.md` の `TextureHandle(core::num::NonZeroUsize)` は欄が非公開で、作る関数も `NonZeroUsize` へ戻す関数も、設計とタスクのどちらにも書かれていない。`D3dHost::create` は `TextureHandle` を返す決まりなので、別のクレートでは `TextureHost` を実装できない。設計は未決の事項の 3 番で「在ると仮定した」と書くだけで、無いときに誰が足すかを決めていない。
- **影響**: `host.rs` と `convert.rs` が書けず、モデルを描く作業が全部止まる。
- **直し方**: 足す側を決めて書く。第 1 の案は、未実装の `nicxlive-rs` に `TextureHandle::new(NonZeroUsize) -> Self` と `get(self) -> NonZeroUsize` を足すことである。`nicxlive-rs` の外からのテストのホストにも要る。着地の時点で無ければ、この spec が `crates/nicxlive/src/host.rs` に同じ 2 つを足すと決め、「This Spec Owns」と「Modified Files」に書く。足すだけなので、要件 6.10 には触れない。
- **要件**: 7.1, 7.4
- **設計の箇所**: 「This Spec Owns」・「Modified Files」・「未決の事項」3

## 確かめて問題が無かった点

| 点 | 確かめたこと |
|---|---|
| クリップの y | 合成用のカメラは `scale.y = -1` で、四角形の UV は絵の上端が v=0 である。v=0 が y=-1 に当たり、D3D11 では合成の描き先でだけ `row1` を反転すればよい。裏面を捨てないので、反転しても三角形は消えない |
| ブレンドの係数 | 4 種とも要件 3 の式と同じになる。Multiply の α に `DEST_ALPHA` を使うのも正しい（α の係数に `_COLOR` は使えない） |
| 画素の式 | WebGL の参照のホストと同じ式である |
| ミップ | Midori の絵を 8 枚おきに調べ、半透明の画素 327,245 個のどれも、赤・緑・青が α を（1 の丸めを除いて）超えなかった。α 掛け済みとみなせるので、`GenerateMips` で縁に色がにじまない |
| ステンシル | 画素を捨てると `REPLACE` も書かれない。元が 2 つ以上のときは和になる |
| 補正の式 | `A_n⁻¹ · … · A_1⁻¹ · M` の順と、3 頂点から作る `A_i⁻¹` は正しい。nicxlive の y のまま計算し、反転を最後に 1 回だけ掛けるので、入れ子でも反転が重ならない |
| 状態の入れ替え | 文書は、入れ替えの前の状態が既定の状態の物として返り、後で戻せると書く。`ClearState` → 戻す → `Leave` の順も正しい |
| wintf の前提 | `GraphicsCore` の公開の口・`MULTI_THREADED` の工場・中身の印での版の更新・装置の失いで中身を外す動きは、設計の記述と合う |

## 良い点

1. **上流の動きを、動かして確かめてから決めている。** 合成の描き先の上下、属するかの見分け、入れ子の補正は、固定したコミットを Linux でビルドした結果に基づく。真偽でなく「メインでの行列」を返す読み口にしたので、3 種類の座標の場合分けが描き手から消えた。
2. **測るまで決まらない点に、仮の答えと直す所が付いている。** W1〜W7 は外れたときに変えるファイルまで決まっており、骨組みに関わる W1〜W3 は実装の 2 番目の段で測る。描く部分が nicxlive の型を知らないので、テストはモデル無しで回る。

## 小さい指摘

1. **要件 5.3 の文**: 「クリップの空間の上端」は y=+1 と読めるので、設計と食い違う。要件を「v=0 の行が、描いた絵の上端（クリップの y=-1 の側）に当たる向き」に直す。
2. **テクスチャの作り方**: 形式の表に、ミップを作る絵に要る `D3D11_RESOURCE_MISC_GENERATE_MIPS` と `MipLevels = 0` が無い。「結び方」の列に足す。
3. **状態の物の引数**: `CreateDeviceContextState` は機能の水準の並びを省けず、作った物の水準が装置の上限を上げうる。渡すのは `GetFeatureLevel` の答え 1 つだけにし、まねるインターフェースは `ID3D11Device1` にすると書く。
4. **装置が無い間の答え**: 装置が無いと、1 回目の `advance` は `NoDevice`、2 回目からは `Dead` が先に見られて `NeedsReload` を返す。呼び手は装置ができる前に `load` をくり返す。手順 1 と 2 を入れ替え、装置が無い間はいつも `NoDevice` を返す。
5. **`show` の借用**: `PuppetView` を World の NonSend の資源に置くと、`show(&mut self, world: &mut World, …)` を呼ぶ間は借用が重なる。資源を World から一度取り出して呼び、後で戻すことを、`PuppetView` の文書と例に書く。
6. **節を替えたとき**: `show` に前と違う節を渡すと、前の節の中身が残る。前の節の中身を外すか、呼び手が外すかを書く。
7. **`tech.md` に足す文**: 「合成の答えの画素だけ」と書く箇所は、スレッドの項（146 行）のほかに Testing の項（122 行）にもある。Testing の項の「例外は…だけで」の文も、足す例外と食い違わないように直す。

## 判定

**GO（条件つき）**

- **理由**: 描画の意味と補正の式は正しく、要件の全部に受け持つ部品がある。重大な 3 件は型・置き場・持ち分の書き足しで直り、クレートの分け方・描き方・公開の口は変わらない。残る不確かさは W1〜W7 と `nicxlive-rs` の着地で、設計は両方に手当てを決めている。
- **次の手順**: 設計の討議で重大な 3 件と小さい指摘を反映し、`/kiro-spec-tasks puppet-d3d11-draw` へ進む。実装は `nicxlive-rs` が `main` に入ってから始める。
