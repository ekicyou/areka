# ギャップ分析: compose-f16-precision

- 分析日: 2026-11-29（ブランチ `claude/kiro-start-compose-f16-precision-c0800a`・基点 main `5abebc96`）
- 入力: `requirements.md`（未承認の下書き）・`brief.md`（「2026-11-29 棚卸㊻の再測定」の節が正本）・steering（product / tech / structure）
- 方法: コードの実物を Grep／Read で読み、windows-rs 0.62.2 の型の有無を登録簿のソースで確かめ、D2D の公式文書を 2 本読んだ。数の見積もりは手元の計算（Python）で出した。

## 1. 分析の要約

- **要件は、ウェーブで触らない約束のファイル（`systems/render.rs`・`mcp/dump_surface.rs`・`mcp/dump_balloon.rs`・`gpu_atlas.rs`・`draw_nodes.rs`・どの `Cargo.toml`）に触らずに実現できる見込み**。`render.rs` は `SurfaceComposite::new(&shared_dc, size)` と `copy_to`／`copy_rect_to` を呼ぶだけで、形式を知らない。要る型（`SetRenderingControls`・`D2D1_RENDERING_CONTROLS`・`D2D1_BUFFER_PRECISION_16BPC_FLOAT`・`DXGI_FORMAT_R16G16B16A16_FLOAT`・`IsDxgiFormatSupported`）は、今の windows 0.62.2 の有効な機能の中に全部ある。
- **見落としやすい所が 3 つある**: (1) `composite.rs` の `create_bitmap` は当たりの ID の描き先（`id_target.rs`）と読み戻し（`readback.rs`）も使っている。中の形式を f16 に替えるだけだと ID の描き先まで f16 になる（要件 5.7・6.2 に反する）。(2) 描き先の画素を読む描き方（`emit_read.rs`）は、描き先を作業用の絵へ `CopyFromBitmap` で写す。この写しは形式が同じでないと断られる（既存のテスト `replay_rgba` がそれを確かめている）。作業用の絵の形式は描き先と揃える必要がある。(3) 画面の外で描く口（`offscreen.rs` の `render_tree_offscreen`）も `SurfaceComposite` を使い、MCP の `dump_surface` と `--offline-dump` はここを通る。
- **要件 4.4（読み戻しと描画面のバイトの一致）は、読み戻しで 8 ビットへ直す場所しだい**。CPU で直す形は装置の丸め方と一致する保証が無い（WARP では確かめられるが実 GPU の丸めは仕様上ゆとりがある・見立て）。GPU で描画面へ写すのと同じ描き方（`copy_to`）で 8 ビットの絵へ描いてから読む形は、作りの上で一致するが、読み戻し用の 8 ビットの絵が増える（要件 6.1 の「写しの入れ物を新しく足さない」の読み方にかかる）。
- **要件 3 の例の数では、8 ビットの見本が「1 段より離れる」場面にならない所がある**（要件 3.4 と食い違う）。手元の計算では、α=10/255 を 8 枚重ねたときの 8 ビットの答えは 71、正確な値（1 回だけ丸め）は 70 で、ずれは 1 段にとどまる。不透明度を変えて 1 回だけ描く場面（要件 3.2）は、8 ビットの的でも丸めが 1 回なので、ずれは 1 段を超えない。題の場面は設計で選び直す必要がある（§4.3）。
- 規模は M、危険度は中。D2D の内部の途中の精度の既定値・層（`PushLayer`）の途中の形式・f16 の的での文字のぼかしの濃さは文書に書かれておらず、設計の最初に WARP で測る必要がある。

## 2. 今の形（コードの実物）

### 2.1 8 ビットで固定している所

| 所 | ファイルと場所 | 今の形 | この spec での扱い |
|---|---|---|---|
| 描画面ごとの合成の入れ物 | `crates/wintf/src/ecs/graphics/composite.rs` `create_bitmap`（61 行〜）・`SurfaceComposite::new`（148 行〜） | `B8G8R8A8_UNORM`・α 掛け済み・`TARGET`。1×1 の写し先（`CPU_READ|CANNOT_DRAW`）も同じ関数 | f16 へ（要件 1.1） |
| 平行移動の写しの作業用の絵 | `composite.rs` `shift`（340 行〜） | `create_bitmap(..., NONE)` を呼び出しの中だけ持つ。`CopyFromBitmap` で往復 | 入れ物と同じ形式でないと写せない＝f16 になる |
| まとめの作業用の絵と DC | `crates/wintf/src/ecs/graphics/visual/draw/emit.rs` `GroupWork::take`（109 行〜） | 自前の `D2D1_BITMAP_PROPERTIES1`（`B8G8R8A8_UNORM`）と、装置から作る別の DC（`CreateDeviceContext`）。用途は `WorkUse::Group`（まとめ）と `WorkUse::Copy`（描き先を読む描き方） | f16 へ（要件 1.2）。別の DC にも途中の精度の設定が要る（要件 1.4） |
| 描き先を読む描き方 | `visual/draw/emit_read.rs` `copy_area`（206 行〜） | 描き先（入れ物）の一部を `WorkUse::Copy` の絵へ `CopyFromBitmap` | 形式が同じでないと断られる。作業用の絵の形式を描き先に揃える必要 |
| 文字を焼く絵 | `crates/areka-emo-text/src/viewbox_draw_record.rs` `target_props`（409 行〜）・`bake_tile`・`dot_bitmap` | `B8G8R8A8_UNORM`・`TARGET`。DC は `viewbox_draw.rs` 172 行で装置から作る自前の DC | f16 へ（要件 1.3）。自前の DC にも途中の精度の設定（要件 1.4） |
| 共有の描く口 | `crates/wintf/src/ecs/graphics/core.rs` `create_on`（158 行〜） | `d2d.create_device_context(NONE)`。`SetRenderingControls` は 0 件 | ここで途中の精度を設定すれば、装置を失って作り直すときも同じ道を通る（要件 1.7） |
| 読み戻し（1 画素・全体） | `composite.rs` `read_pixel`（423 行〜）・`read_all`（454 行〜） | 1×1／全体の写し先へ `CopyFromBitmap` し、`*(bits as *const [u8;4])`・1 行＝幅×4 バイトで読む | 8 ビットへ直して返す（要件 4.1・4.2） |
| 読み戻し（積んで後で受け取る） | `crates/wintf/src/ecs/graphics/readback.rs` `enqueue_in`（333 行〜） | 8 ビットの D3D11 のテクスチャを的にし、入れ物を `copy_to`（GPU の `DrawImage`）で描いてから写す。上げた子孫は `create_bitmap` の一時の絵へ写してから重ねる | 基の入れ物は GPU が 8 ビットへ直す＝今のままで要件 4.3 を満たす見込み。一時の絵の形式は選ぶ（§4.2） |
| 画面の外で描く口 | `crates/wintf/src/ecs/graphics/offscreen.rs` `render`（82 行〜） | 自前の DC で `SurfaceComposite::new`→`compose`→`read_all` | `SurfaceComposite` が f16 になれば一緒に替わる。この DC にも途中の精度の設定が要る |

### 2.2 8 ビットのまま残す所（この spec の外）

- 描画面: `systems/surface.rs` 196 行 `CreateDrawingSurface(..., B8G8R8A8UIntNormalized, Premultiplied)`（要件の範囲外・仮定 3）。
- 当たりの ID の描き先: `id_target.rs`。本体は `A8_UNORM`（228 行〜の自前の性質）だが、**的の絵と写し先は `composite::create_bitmap` を呼んでいる**（264 行・270 行・406 行）。ID のテストの足場 `id_target_tests.rs` 32 行も同じ。
- 画像の頁: emo-present の `gpu_atlas.rs` 307 行（触らない約束）。印の絵 `areka-emo-text/src/marker_surface.rs` 350 行・ビットマップの部品 `wintf/src/ecs/widget/bitmap_source/systems.rs` 184 行も元の絵の入れ物で、精度を上げる相手でない。
- 当たり判定の α: `readback.rs` `surface_alpha_at`／`over`（8 ビット・四捨五入）と、`HitTest::surface_alpha()` の閾値 128（`marker_surface.rs` 225 行ほか）。読み戻しが 8 ビットを返せば今のまま。

### 2.3 読み手（今の形を前提にしているもの）

- `read_pixel` → `pixel_in` → `SurfaceReadback::read_pixel`・`surface_alpha_at`（当たり判定）。
- `read_all` → `image_in` → `SurfaceReadback::read_all`、および `render_tree_offscreen` → emo-present `offscreen.rs` の `OffscreenRenderer` → 表示の写し（`presenter/snapshot.rs`）・MCP の `dump_surface`・`--offline-dump`・WARP の画素の檻（`draw_methods_*_warp_tests.rs`）。
- `enqueue_surface_read` → emo-text `surface.rs` 81・88 行 → MCP の `dump_balloon`。
- どれも `Vec<u8>`／`[u8; 4]` の形で受ける。**wintf の中で 8 ビットへ直して返せば、触らない約束のファイルの読み手は形が変わらない**（brief の見立てどおり）。

### 2.4 形式を確かめているテストの実物

- 途中の入れ物の形式を `GetPixelFormat` などで直接 assert しているテストは **0 件**（Grep で確かめた。`GetPixelFormat` の出現は WIC の読み込みだけ）。brief が挙げた `tests/graphics/surface_pixel_equivalence_test.rs` は無い。
- テストの足場は自前の 8 ビットの的を作って `emit` を描かせ、自前の写し先で読む形が多い（`visual/draw/emit_test_support.rs` 173・266 行・`emit_group_work_tests.rs` 139 行・`emit_read_tests.rs` 84 行、emo-present `display_gpu_tests.rs`、emo-text `viewbox_draw_test_support.rs` 379 行）。これらは製品の入れ物の形式に依らないので、ほとんどはそのまま通る見込み。
- **例外**: `emit_read_tests.rs` の描き先を読む描き方のテストは、8 ビットの的と作業用の絵の形式が同じであることに乗っている（`replay_rgba` は形式が違うと写しが断られることを確かめている）。作業用の絵を固定で f16 にすると、8 ビットの的で描くテストは写しが断られる道へ落ちる（§4.1）。
- 描画面そのものを読む足場はある: `wintf/tests/graphics/composite_systems_test.rs` の `read_wuc_surface`（`CopySurface` で WUC の描画面を読む）。`surface_embedding_test.rs`・emo-text `tests/visual_tree_surface_test.rs` も使う。要件 4.4 の「読み戻し＝描画面のバイト」をこれで確かめられる。
- 画素の檻: emo-present `draw_methods_warp_tests.rs`（`assert_px` は ±1）・`draw_methods_blend_warp_tests.rs`・`draw_methods_composite_warp_tests.rs`、wintf の `emit_*_tests.rs` 群。要件 5.1・5.2 の確かめ直しの相手。
- 文書: `wintf/src/ecs/graphics/visual/draw/README.md` 51 行（作業用の絵が `B8G8R8A8`）・122 行（ID の描き先）・`composite.rs` 24 行の doc（「8 ビット BGRA」）は直しの相手。

## 3. 要件ごとの対応と穴

| 要件 | 今ある物 | 穴の種類 | メモ |
|---|---|---|---|
| 1.1 合成の入れ物を f16 | `create_bitmap`・`SurfaceComposite::new` | Missing / Constraint | `create_bitmap` を ID の描き先と共用している（§2.2）。形式を引数にするか、入れ物用の別の関数を作る |
| 1.2 まとめの作業用の絵を f16 | `GroupWork::take` | Missing / Constraint | `WorkUse::Copy` の写しは描き先と同じ形式が要る（§4.1） |
| 1.3 文字を焼く絵を f16 | `target_props` | Missing | 焼いた絵は命令の列（`ID2D1CommandList`）経由で入れ物へ描かれる。f16 の絵を命令の列に入れる働きは D2D の普通の使い方 |
| 1.4 D2D の内部の途中を f16 | なし（`SetRenderingControls` 0 件） | Missing / Unknown | DC は 1 つでない: 共有の DC（`core.rs`）・まとめの作業用の DC（`emit.rs`）・文字の DC（`viewbox_draw.rs`）・画面の外の DC（`offscreen.rs`）・読み戻しの DC（`readback.rs`・`composite.rs` `read_all`）。途中の精度は DC ごとの設定。どこで設定するか（作る所ごとか、描く直前に入れ物の側で設定するか）は設計で決める。層（`PushLayer`）の途中の形式がこの設定に従うかは文書に無い（Research Needed） |
| 1.5 いつも同じ精度 | — | なし | 条件の分かれ道を作らなければ満たす |
| 1.6 丸めは写す 1 回だけ | `copy_to`／`copy_rect_to`（`DrawImage` `NEAREST_NEIGHBOR` `SOURCE_OVER`・透明に塗った上） | なし | 透明の上の `SOURCE_OVER` は元の値そのまま→8 ビットの的へ書くときに 1 回だけ丸まる。`render.rs` は変えずに済む |
| 1.7 装置の失いの後も f16 | `GraphicsCore::create_on`・入れ物の作り直しの道 | なし | 精度の設定と形式を作る所に置けば、同じ道で作り直される |
| 1.8 f16 を作れないときは今と同じ失敗 | `render.rs` の `STAGE_CREATE` の記録・`GroupWork` の `error!`・文字の `device_err` | なし | 作る関数が `Err` を返せば今の道に乗る。黙って 8 ビットへ替える分かれ道を書かないこと |
| 2.1・2.2 ガンマのまま混ぜる | D2D の `UNORM` の値 | Unknown（低） | D3D の決まりでは、`_SRGB` の付かない形式は読み書きで色の変換をしない（`UNORM` の 200 は 200/255 の数として読まれ、`FLOAT` へはその数のまま入る）。D2D の色の管理の効果（`ColorManagement`）を使わず、絵に `colorContext` を付けない今の形なら、混ぜ方は変わらない見込み。文字のぼかし（下）だけ別に確かめる |
| 2.3・2.4 不透明・丸めが起きない重ね方はバイトで同じ | — | なし（計算で確かめた） | 8 ビットの値 v を f16 に入れたときの誤差は v の 0.124 段以下（f16 の有効桁 11 ビット）。8 ビットへ戻すと必ず v に戻る（装置の丸めのゆとりを入れても 0.5 段に届かない） |
| 2.5 半透明は正確な値から 1 段以内 | — | なし（見立て） | f16 は 0.5 付近で 1/2048 刻み＝0.12 段。32 回重ねても積もる誤差は 1 段より十分小さい見込み |
| 2.6 対応表に行を足さない | — | なし | — |
| 3.1〜3.6 精度の確かめ | 画素の檻の足場（`OffscreenRenderer::warp`・`emit_test_support`） | Constraint | **例の数では 8 ビットの見本が 1 段より離れない場面がある**（§4.3） |
| 4.1・4.2 1 画素・全体を 8 ビットで | `read_pixel`・`read_all` | Missing | f16 の絵を読むには、写し先も f16（`CopyFromBitmap` は形式を変えない）にして CPU で直すか、GPU で 8 ビットの絵へ描いてから読む（§4.2） |
| 4.3 積んで後で受け取る読み | `enqueue_in` | ほぼなし | 基の入れ物は既に GPU で 8 ビットの的へ描いている。上げた子孫の一時の絵の形式だけ選ぶ（§4.2） |
| 4.4 読み戻し＝描画面のバイト | `read_wuc_surface`（確かめの足場） | Unknown | §4.2。実 GPU での一致を確かめられるのは実 GPU のテストだけ（tech.md の Testing の決まり） |
| 4.5 α の閾値と `1-(1-a)(1-b)` は 8 ビット | `readback.rs` `over` | なし | 読み戻しが 8 ビットを返せば今のまま |
| 4.6 控え | `PixelReadState.last` | なし | 控えの値は直した後の `[u8; 4]` のまま持てる |
| 4.7 MCP の画像の形 | `dump_surface` は `read_all`（画面の外の口）、`dump_balloon` は `enqueue_surface_read` | なし | どちらも wintf の中で 8 ビットへ直れば触らない約束のファイルを直さない |
| 5.1〜5.4 今の檻を保つ | 画素の檻・差分の描き直しのバイト一致・上げ下げの一致 | Unknown | 精度が上がると、今の 8 ビットで丸まっていた見本から 1 段ずれる画素が出うる。どの檻が動くかは走らせて初めて分かる（要件 5.2 で見本を計算し直す） |
| 5.5 形式を固定で確かめるテストを直す | — | Constraint | 直接 assert しているテストは 0 件（§2.4）。「直す相手」は実際には描き先を読む描き方のテストの的の形式と、文書の記述。新しく足す形式の確かめ（要件 6.3）が主になる |
| 5.6 WARP と実 GPU の分け方 | tech.md Testing | なし | — |
| 5.7 ID の描き先は完全一致 | `id_target.rs` | Constraint | `create_bitmap` を替えるときに ID の描き先を巻き込まないこと |
| 6.1 入れ物の数を増やさない | — | Constraint | 平行移動の写しの作業用の絵・1×1 の写し先は今もある（形式が替わるだけ）。§4.2 の GPU で直す形は読み戻し用の 8 ビットの絵を足す |
| 6.2 大きくなるのは途中の入れ物だけ | — | Constraint | `create_bitmap` の共用（ID の描き先）と、読み戻しの写し先（f16 にすると 1 画素 8 バイト）の扱い |
| 6.3 形式を読むテスト | — | Missing | `ID2D1Bitmap1::GetPixelFormat` で読める。描画面は WUC の `DirectXPixelFormat` |

## 4. 設計で決める所の材料

### 4.1 作業用の絵の形式の決め方（`GroupWork`）

- **A. いつも f16 に固定**: 製品の描き先はいつも f16 の入れ物か f16 の作業用の絵なので、製品では描き先を読む描き方の写しが通る。8 ビットの的で描く今のテスト（`emit_read_tests.rs` ほか）は写しが断られる道（`ReadStage::Copy` の `error!`）へ落ちるので、テストの的を f16 に直す必要がある。
- **B. 描き先の形式に揃える**（`dc.GetTarget()` の `GetPixelFormat` を読んで同じ形式で作る）: 製品では結果として f16。8 ビットの的で描くテストはそのまま通る。`WorkUse::Group` のまとめは描き先と形式が違っても描けるので、揃える必要があるのは `WorkUse::Copy` だけ。要件 1.5（いつも同じ精度）は「製品の描き先がいつも f16」で満たす読み方になる。控えの作り直しの条件（装置か大きさが違う）に形式を足すことになる。

### 4.2 読み戻しで 8 ビットへ直す場所

- **A. CPU で直す**: 1×1 と全体の写し先を f16 にし（`CopyFromBitmap` は形式を変えないので同じ形式が要る）、`Map` した 8 バイト／画素の f16 を CPU で 0〜1 の数にして 255 倍し、丸めて `u8` にする。新しい GPU の絵は足さない（写し先は今もある・1 画素 8 バイトになる）。弱み: 描画面へ写すときの 8 ビットへの丸めは GPU の出力の段が行う。D3D の数の変換の決まりは浮動小数→`UNORM` に小さなゆとり（見立てでは 0.6 ULP）を許すので、ちょうど中間に近い値で CPU の丸めと 1 段違う装置がありうる（見立て・Research Needed）。WARP では一致を確かめられるが、実 GPU の一致は機種しだい。Rust の f16 の型が今の道具（rustc 1.100.1）で使えるかは確かめていない。使えなくても、f16 のビットを読み解く短い関数で足りる（依存は足さない）。
- **B. GPU で直す**: 入れ物を `copy_to`／`copy_rect_to` と同じ描き方で 8 ビットの絵へ描き、それを 8 ビットの写し先へ写して読む。描画面へ写すのと同じ装置・同じ描き方なので、作りの上でバイトが一致する（`enqueue_in` は既にこの形）。弱み: 1 画素の読みに 1×1 の 8 ビットの的が、全体の読みに全体の大きさの 8 ビットの的が増える（全体の読みは今も呼び出しごとに写し先を作って捨てている）。要件 6.1 の「写しの入れ物を新しく足さない」が読み戻しの絵まで含むなら当たる。1 画素の読みは当たり判定のたびに走りうるので、描く 1 回が増える。
- **C. 混ぜる**: 1 画素（当たり判定）は A、全体（MCP・テスト）は B、など。読み方によって同じ画素の値が 2 通りになりうるので、要件 4.4 の確かめを両方に置く必要がある。
- 積んで後で受け取る読み（`enqueue_in`）の上げた子孫の一時の絵: 8 ビットのままにすると、画面（DWM が 8 ビットの描画面どうしを重ねる）に近い。f16 にすると子孫を重ねる 1 回の丸めが減るが、画面と 1 段違いうる。どちらにしても `create_bitmap` の共用の扱いと一緒に決める。

### 4.3 精度の確かめ（要件 3）の場面の選び方

手元で、同じ α 掛け済みの色 c・α a を n 枚 `SOURCE_OVER` で重ねたときの、毎回 8 ビットへ丸める値と、実数で計算して最後に 1 回だけ丸めた値を比べた（丸めは四捨五入）。

| c・a（/255） | 枚数 | 毎回丸める | 正確な値（実数） | 1 回だけ丸め | ずれ |
|---|---|---|---|---|---|
| 10・10 | 8 | 71 | 69.84 | 70 | 1 |
| 10・10 | 16 | 121 | 120.55 | 121 | 0 |
| 5・5 | 16 | 70 | 69.25 | 69 | 1 |
| 3・3 | 16 | 47 | 43.99 | 44 | **3** |
| 1・1 | 32 | 32 | 30.13 | 30 | **2** |
| 20・20 | 8 | 121 | 122.33 | 122 | 1 |

- 要件 3.1 の例（α=10/255・8 枚）では、8 ビットの見本のずれは 1 段にとどまり、要件 3.4（「1 段より離れる画素を持つ」）を満たさない。α をもっと小さくする（3/255 で 16 枚、1/255 で 32 枚など）と 2〜3 段離れる。
- 要件 3.2（不透明度を 1/255 刻みで変えて同じ部品を 1 回描く）は、8 ビットの的でも丸めは 1 回なので、ずれは 1 段を超えない。途中の絵を通す場面（不透明度の層の中で半透明を重ねる・まとめの作業用の絵を不透明度つきで親へ描く・その上にさらに重ねる）にしないと、8 ビットの見本が離れない。手元の計算では、8 ビットの途中の絵を 1 枚だけ通して不透明度をかける形（内容を丸めてから背景と混ぜる）でも、1/255〜254/255 の全部の段で 1 段を超えるずれは 0 件だった。丸めが 3 回以上つながる場面が要る。
- 要件 3.3（k=1.5）も、補間して 1 回描くだけなら丸めは 1 回。重ねる枚数を足す場面にする必要がある。k=1.5 の補間の重み（0.5・0.25 など）は 2 の累乗の分数なので、正確な値は計算で出せる。
- 要件の数は「例えば」なので、場面の数（α・枚数・途中の絵の段数）は設計で決め直せる。要件の文の例の数を直すかどうかは要件の討議で扱う。

### 4.4 D2D の内部の途中の精度（要件 1.4）

- 公式の文書（`D2D1_RENDERING_CONTROLS`）: `bufferPrecision` は「効果や変換が精度を決めていないときの途中の入れ物の既定の精度」。DC の設定が `UNKNOWN` のときは「変換の出力の精度は入力のうち最も高い精度」になる。
- DC を作ったときの既定値（`UNKNOWN` か `8BPC_UNORM` か）は文書に書かれていない。既定が `UNKNOWN` なら、入れ物と焼いた絵を f16 にするだけで効果の途中も f16 になり、設定は念のためになる。既定が 8 ビットなら設定が要る。`GetRenderingControls` を WARP で呼べば分かる（Research Needed）。
- 層（`PushLayer`：不透明度の層・図形の切り抜き・まとめの平行移動の形）の途中の形式が、的の形式に従うか、この設定に従うかも文書に無い（Research Needed）。8 ビットの見本が離れる場面（§4.3）を層の中で作れば、測りで分かる。
- 画像の頁（8 ビット）を `LINEAR` で拡大して f16 の的へ描くときの補間の重みの細かさは装置しだい（WARP と実 GPU で違いうる）。要件 3.3 の正確な値は WARP での確かめに限る。

### 4.5 文字のぼかし（要件 2.1・5.1）

- 透明の的では D2D の文字はグレースケールのぼかしになる（公式の文書「Supported Pixel Formats and Alpha Modes」）。グレースケールのぼかしの濃さの補正（ガンマ・コントラストの強め）が、f16 の的で 8 ビットの的と同じに効くかは文書に無い（Research Needed）。同じ字を 8 ビットの絵と f16 の絵へ焼き、8 ビットへ直して比べれば測れる。今の文字の檻（emo-text の読み戻しのテスト群）の見本が動くかどうかもここで分かる。

### 4.6 装置の対応

- D2D の DC は Windows 8 から `R16G16B16A16_FLOAT` の的を受ける（公式の文書。`IsDxgiFormatSupported` で確かめられる）。D3D の機能レベル 10_0 以上では f16 の描き先と混ぜる働きは必須。今の装置の作り（`d3d11_create_device` に機能レベルの列を渡さない＝11_0 から下を試す）でも、WARP と今の実 GPU は 11_0 以上になる見込み。機能レベル 9 台の装置だけ f16 の的が作れない恐れがあり、そのときは要件 1.8 の失敗の道に入る。
- `CPU_READ` の f16 の写し先を D2D が作れるかは文書で確かめていない（Research Needed・§4.2 の A を取るときだけ要る）。

### 4.7 メモリ

- f16 は 1 画素 8 バイト（今の倍）。描画面 1 枚につき、今は描画面（4）＋合成の入れ物（4）＝8 バイト／画素、f16 では 4＋8＝12 バイト／画素（1.5 倍）。例: 物理 600×900 のキャラクターの面は 4.3 MB → 6.5 MB。まとめの作業用の絵（使う節だけ・節の範囲の大きさ）と文字の行の絵・丸の印の絵も倍。置き場はどれも GPU の側。
- 平行移動の写しの作業用の絵と全体の読みの写し先は呼び出しの間だけ持つ（形式が替わると一時に倍）。

## 5. 実装の道の選択肢

### 案 A: 今の関数を広げる

- `composite.rs` の `create_bitmap` に形式の引数を足し（または入れ物用の関数を足し）、呼び手（`composite.rs`・`readback.rs`・`id_target.rs`・`id_target_tests.rs`・テストの足場）で形式を明示する。`GroupWork::take`・`target_props` の形式を f16 へ。精度の設定は各 DC を作る所（`core.rs`・`emit.rs`・`viewbox_draw.rs`・`offscreen.rs`）に置く。読み戻しは `read_pixel`／`read_all` の中で 8 ビットへ直す。
- 良い所: 今の層と口の形がそのまま。触らない約束のファイルを触らない。
- 弱い所: 形式と精度の設定が 5〜6 か所に散る。どこか 1 か所の書き漏れが 8 ビットの途中の絵を残す（形式を読むテストで捕まえる必要）。

### 案 B: 途中の形式を 1 か所にまとめる

- wintf の graphics に「途中の入れ物の形式」と「DC に精度を設定する」小さな口を 1 か所置き、wintf の各所と emo-text（`viewbox_draw.rs`・`viewbox_draw_record.rs`）がそれを使う。emo-text は wintf の公開の口を通す。
- 良い所: 形式と精度が 1 か所で決まり、要件 1.5 と 6.3 の確かめが 1 か所を見ればよい。
- 弱い所: wintf の公開の口が 1 つ増える（emo-text が使うため）。

### 案 C: 混ぜる

- wintf の中は案 B の 1 か所の口、emo-text は自分の焼く絵の性質の中で同じ形式を直に書く（公開の口を増やさない）。形式の一致は形式を読むテストで固める。
- 良い所: 公開の口を増やさない。弱い所: 同じ決めが 2 か所に書かれる。

どの案でも、読み戻しの直し方（§4.2）と作業用の絵の形式の決め方（§4.1）は別に選ぶ。

## 6. 規模と危険度

- **規模: M**（3〜7 日）。直す所は brief の見立てどおり 5〜6 ファイル＋テスト。新しい境界は無いが、DC が複数あること・`create_bitmap` の共用・描き先を読む描き方の形式の一致・精度の確かめの場面の作り直しがある。
- **危険度: 中**。D2D の内部の途中の精度の既定値・層の途中の形式・f16 の的での文字のぼかしは文書に無く、測ってから決める必要がある。実 GPU での読み戻しと描画面のバイトの一致（要件 4.4）は、直す場所（§4.2）しだいで機種に依る恐れがある。

## 7. 設計の段へ渡すこと

### 7.1 設計で決めること（候補）

1. `create_bitmap` の共用の解き方（形式を引数にする／入れ物用の関数を足す）。当たりの ID の描き先を 8 ビットのまま守る形。
2. 作業用の絵の形式: いつも f16（テストの的を直す）か、描き先の形式に揃えるか（§4.1）。
3. 読み戻しで 8 ビットへ直す場所: CPU／GPU／混ぜる（§4.2）。要件 4.4 と 6.1 の両方をどう満たすか。
4. 積んで後で受け取る読みの上げた子孫の一時の絵の形式（8 ビットで画面に寄せるか、f16 か）。
5. 途中の精度の設定を置く所（各 DC を作る所／描く直前に入れ物の側で）と、案 A・B・C のどれで形式を 1 か所に集めるか。
6. 精度の確かめの場面（α・枚数・途中の絵の段数・k=1.5 の重ね方）。8 ビットの見本が確かに 1 段より離れる場面を選ぶ（§4.3）。
7. 今の画素の檻の見本が動いたときの計算し直しの手順（要件 5.2）。
8. 描画面へ写す 1 回でガンマの値を scRGB の線形へ直す道（要件 7.2）: D2D の色の管理の効果（Color management effect）・sRGB のガンマの変換の効果・自前の効果のどれか。α 掛け済みのまま直すか、一度 α を外して直すか。
9. SDR の白の明るさの取り方と通知（要件 7.4〜7.7）: 一次情報源（`DisplayInformation` の Advanced Color の情報・`DisplayConfigGetDeviceInfo` の SDR の白の明るさ・`IDXGIOutput6::GetDesc1` など）と、変わった時点の通知（`AdvancedColorInfoChanged`・`WM_DISPLAYCHANGE`・窓の画面の移り）。白の明るさを掛けるのを写しの効果の中で行うか（White level adjustment effect）。
10. 明るさが変わったときの描き直しを、触らない約束の `systems/render.rs` に触れずに起こす道（描き直しの印を立てる所）。満たせないなら、止めずに触る順をそのファイルを触る spec のセッションと相談して進める（要件の境界の節）。
11. 描画面の形式と色の尺度を 1 か所で決める置き場所（要件 7.8）。将来の 3D のスワップチェーンが同じ値を引く形。
12. 混ぜる尺度の鍵の名前（要件 8.1）と、読む所（シェルの descript.txt の鍵は今 emo-atlas の `alpha_params` の側で読まれている）。同じウェーブの `animated-image-import` が触る `areka-parsers` の `shell/{model,decode}.rs`・emo-atlas の `manifest.rs` と重なるかを確かめ、重なるなら触る順をそのセッションと相談する。
13. `linear` のシェルの絵のガンマを外す所（要件 8.4）: 画像の頁は 8 ビットの sRGB のまま持つ（要件 8.9）ので、描くときに外す。D2D の色の管理の効果・sRGB のガンマの変換の効果・`_SRGB` の見方のどれで外すか、α 掛け済みの値をどう扱うか。触らない約束の `gpu_atlas.rs`・`draw_nodes.rs` に触れずに済むか（済まないなら、止めずに触る順をそのファイルを触る spec のセッションと相談して進める）。
14. 混ぜる尺度を描画面の木へ届ける道（要件 8.7・8.8）と、着せ替えのときの描き直しの起こし方。

### 7.2 Research Needed（設計の最初に WARP で測る）

- 新しく作った DC の `GetRenderingControls` の既定の `bufferPrecision`。
- 層（`PushLayer` の不透明度・図形の切り抜き）と効果（`BlendImage` を含む）の途中の形式が、f16 の的と精度の設定でどうなるか（8 ビットで離れる場面を層の中に作って測る）。
- f16 の的でのグレースケールの文字のぼかしが、8 ビットの的と 1 段以内で同じか。
- f16 の `CPU_READ|CANNOT_DRAW` の写し先が作れて `Map` できるか（§4.2 の A を取るとき）。
- GPU の浮動小数→8 ビットの丸めと CPU の四捨五入の一致（WARP で全部の f16 の値を通して比べられる。実 GPU は実 GPU のテストで）。
- Rust の `f16` の型が rustc 1.100.1 の安定版で使えるか（使えなければ自前の短い読み解きでよい）。
- WUC の `CreateDrawingSurface` が `R16G16B16A16Float`・α 掛け済みを受けるか（DirectComposition の `CreateSurface` は `DXGI_FORMAT_R16G16B16A16_FLOAT` を受けると文書にある）と、DWM がそれを scRGB として読むこと（実 GPU で SDR と HDR の画面の両方）。
- 窓が HDR と SDR の画面にまたがるときの見え方（DWM の扱い）。

出どころ（要件の討議で引いたもの）: [high dynamic range（Win32）](https://learn.microsoft.com/windows/win32/direct3darticles/high-dynamic-range)・[IDCompositionDevice2::CreateSurface](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice2-createsurface)・[White level adjustment effect](https://learn.microsoft.com/en-ca/windows/win32/direct2d/white-level-adjustment-effect)・[HDR tone map effect](https://learn.microsoft.com/cs-cz/windows/win32/direct2d/hdr-tone-map-effect)。

## 8. 要件の下書き・ウェーブの約束とぶつかる所

1. **要件 3.1 の例の数と要件 3.4**: α=10/255 を 8 枚では、8 ビットの見本のずれが 1 段にとどまり、3.4 の「1 段より離れる」を満たさない（§4.3 の表）。
2. **要件 3.2 と要件 3.4**: 不透明度を変えて 1 回描く場面は、8 ビットの的でも丸めが 1 回なので、8 ビットの見本が 1 段より離れない。途中の絵を何段も通す場面にしないと 3.4 を満たせない。要件 3.3 も、補間して 1 回描くだけなら同じ。
3. **要件 4.4 と要件 6.1**: 作りの上でバイトの一致を保証する GPU で直す形（§4.2 の B）は読み戻し用の 8 ビットの絵を足す。6.1 の「写しの入れ物を新しく足さない」が読み戻しの絵まで含むかで、取れる形が変わる。CPU で直す形は 6.1 に当たらないが、実 GPU での一致は機種の丸めしだい（見立て）。
4. **要件 5.5 の前提**: 「途中の入れ物の形式を 8 ビットに固定して確かめているテスト」は今 0 件（§2.4）。直す相手は、実際には描き先を読む描き方のテストの的の形式（§4.1 の A を取るとき）と文書の記述になる。
5. **要件 5.7・6.2 と `create_bitmap` の共用**: 入れ物の形式を `create_bitmap` の中で替えるだけだと当たりの ID の描き先の的と写し先まで f16 になる。`id_target.rs`（触らない約束の外・この spec の範囲外の所）の呼び出しを直す必要が出うる。ファイルの約束には当たらない。
6. **ウェーブの約束（ファイルの境界）**: 触らない約束のファイル（`systems/render.rs`・`mcp/dump_surface.rs`・`mcp/dump_balloon.rs`・`gpu_atlas.rs`・`draw_nodes.rs`・どの `Cargo.toml`）を越えないと満たせない要件は見つからなかった。`render.rs` は `SurfaceComposite::new` の引数と `copy_to`／`copy_rect_to` の形を変えなければ触らずに済む。要る windows-rs の型は今の機能（`Win32_Graphics_Direct2D_Common`・`Win32_Graphics_Dxgi_Common`）に含まれ、`Cargo.toml` の機能を足す必要は無い。f16 の読み解きのために依存を足す必要も無い。

## 9. 出どころ

- [D2D1_RENDERING_CONTROLS (d2d1_1.h)](https://learn.microsoft.com/en-us/windows/win32/api/d2d1_1/ns-d2d1_1-d2d1_rendering_controls) — 途中の精度の既定と、`UNKNOWN` のとき入力の最も高い精度になること。
- [Supported Pixel Formats and Alpha Modes](https://learn.microsoft.com/en-us/windows/win32/direct2d/supported-pixel-formats-and-alpha-modes) — DC が `R16G16B16A16_FLOAT` を受けること・`IsDxgiFormatSupported`・透明の的での文字はグレースケール。
- windows 0.62.2 のソース（`C:\rust\cargo\registry\src\index.crates.io-*\windows-0.62.2`）: `ID2D1DeviceContext::SetRenderingControls`（Direct2D/mod.rs 4958 行）・`IsDxgiFormatSupported`（4904 行）・`D2D1_RENDERING_CONTROLS`（1656 行）・`D2D1_BUFFER_PRECISION_16BPC_FLOAT`（403 行）・`DXGI_FORMAT_R16G16B16A16_FLOAT`（Dxgi/Common/mod.rs 100 行）。

## 10. 設計の段の調べと決め（2026-11-29・`/kiro-spec-design -y`）

- 調べの種類: light（今ある口を広げる形）。ただし色の変換と HDR の明るさは外の文書を読んだ。サブエージェント 3 本（wintf の描く道・シェルの descript と描画面の木・Microsoft Learn）。使ったスキルの決まり: `kiro-spec-design` の design-principles・discovery-light・synthesis・review-gate。

### 10.1 コードの実物で分かったこと

- `render.rs` は `SurfaceComposite::new(&shared_dc, size)` の直後に `SurfaceGraphics::note_composite_created()` を呼ぶ。これは wintf の持ち物なので、作りたての入れ物へ尺度と白の倍率を写せる＝`render.rs` に触らず、作った回から正しく描ける（1 フレーム遅らせない）。
- 描き直しの合図は `Changed<SurfaceGraphicsDirty>` だけ。`damage::plan` は `presented` が偽なら写しだけ（PresentOnly）を返す＝白だけが変わったときは `presented` を偽にして写し直せる。尺度が変わったときは入れ物を捨てれば全部描き直す。
- `copy_to` は `enqueue_in` の読み戻しも使っている。写しに色の変換を入れるので、読み戻しには色を変えない別の口（`draw_intermediate`）が要る。
- `GroupWork::take` は `create_bitmap` を使わずに自前で `B8G8R8A8_UNORM` を書いている。形式の書き漏れを防ぐため、形式は `color.rs` の定数だけを引く。
- シェルの `descript.txt` は emo-present の `shell_target.rs`（390〜411 行）が自分で読んで `seriko.use_self_alpha` を取っている。`areka-parsers` の `shell/{model,decode}.rs` は surfaces.txt の読みで、emo-atlas の `manifest.rs` も descript を読まない＝`animated-image-import` の持ち場に触らずに鍵を読める。
- 着せ替えは `emo-surface`（描画面の木の根）を作り直す（`replace.rs`→`show.rs`→`mount.rs`）。根に component を付ければ、新しい根は最初から新しい尺度を持つ。窓の entity には文字の描画面（別の根）もぶら下がるので、窓には付けない。
- `EmoWorld` は `shell_target.rs` で作られ、presenter の target が持ち、画面の外の写し（`snapshot.rs`）もそこから描く＝尺度を `EmoWorld` の欄に載せれば、`author_dpi` のように runtime を通して運ぶ道を作らずに済む。
- windows 0.62.2 の今の機能で、`CLSID_D2D1ColorManagement`・`CLSID_D2D1WhiteLevelAdjustment`・`CreateColorContextFromDxgiColorSpace`・`DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709`・`DirectXPixelFormat::R16G16B16A16Float`・`IDXGIOutput6` は使える。`DisplayConfigGetDeviceInfo`（`Win32_Devices_Display`）と `DisplayInformation`（`Graphics_Display`）は機能が無い。`IDisplayInformationStaticsInterop` は 0.62.2 に無い。
- wintf は `WM_DISPLAYCHANGE` を `App::mark_display_change()` で受けている。`WM_SETTINGCHANGE` の受け手は無い。`MonitorFromWindow` は wintf で使っていない。

### 10.2 外の文書で分かったこと

- DWM は HDR のとき f16 の scRGB（線形・1.0＝80 nit）で重ねる。DWM が SDR の白の明るさを自分で掛けるのは 8 ビットの面だけで、f16 の面の SDR の内容はアプリが SDR の白÷80 を掛ける（[White level adjustment effect](https://learn.microsoft.com/en-us/windows/win32/direct2d/white-level-adjustment-effect)・[high dynamic range](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/high-dynamic-range)）。SDR の画面では f16 の面は [0,1] に切られる。
- `DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709` は sRGB の区分の式（線形の区間＋2.4 乗）で実装する前提（[DXGI_COLOR_SPACE_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/dxgicommon/ne-dxgicommon-dxgi_color_space_type)）。DXGI の色空間の color context は Color management 効果の BEST でだけ使える（[CreateColorContextFromDxgiColorSpace](https://learn.microsoft.com/en-us/windows/win32/api/d2d1_3/nf-d2d1_3-id2d1devicecontext5-createcolorcontextfromdxgicolorspace)）。BEST は機能レベル 10_0 以上と浮動小数の途中が要る（[Color management effect](https://learn.microsoft.com/en-us/windows/win32/direct2d/color-management)）。
- SDR の白の明るさは `DisplayConfigGetDeviceInfo` の `DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL`（`SDRWhiteLevel / 1000 × 80` nit・[DISPLAYCONFIG_SDR_WHITE_LEVEL](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-displayconfig_sdr_white_level)）。
- Win32 には Advanced Color の変化を受ける仕組みが無いと HDR の文書は書く（毎フレーム `IsCurrent` を見る案は採らない）。`DisplayInformation::GetForWindow` の `AdvancedColorInfoChanged` は Windows 11 22621 から（[GetForWindow](https://learn.microsoft.com/en-us/windows/win32/api/windows.graphics.display.interop/nf-windows-graphics-display-interop-idisplayinformationstaticsinterop-getforwindow)）。SDR の白の滑り棒の通知は公式の文書に無い。
- D2D の `_SRGB` の絵を描くときに線形へ直すかは文書に無い（ガンマを外す道に使わない）。`bufferPrecision` が `UNKNOWN` のときの途中は入力の最も高い精度、入力が無いときは的の精度（[Precision and clipping in effect graphs](https://learn.microsoft.com/en-us/windows/win32/direct2d/precision-and-clipping-in-effect-graphs)）。新しい DC の既定値と層の精度は文書に無い。

### 10.3 決め（synthesis）

- **一般化**: 形式・色の尺度・変換を `color.rs` の 1 か所にまとめた。描画面の `SURFACE_FORMAT` は将来の 3D のスワップチェーンが引く値と同じ（要件 7.8）。読み戻しの 3 つの読みは同じ `to_bgra8` を通す（要件 4.4）。
- **作るか使うか**: 色の変換は D2D の組み込みの効果（Color management・White level adjustment・2D affine transform）を使い、自前の shader は作らない（shader の道具と組み込みの手間が要り、公式の HDR の手本も同じ効果の列を使う）。読み戻しの 8 ビットへの直しは CPU の短い関数（読み手が CPU で受ける値で、GPU で 8 ビットの絵へ描く形は読み戻し用の 8 ビットの絵と 2 つ目の丸め方を足す）。f16 の読み解きは依存を足さずに書く。
- **簡単にした所**: 作業用の絵の形式は描き先に合わせず、いつも f16（分かれ道を作らない・テストの的を f16 に直す）。白の効果は SDR でも倍率 1.0 で通す（列を 1 つにする）。HDR かどうかと SDR の白は同じ OS の口（DisplayConfig）から読み、DXGI の出力を使わない。尺度は runtime を通さず `EmoWorld` の欄で運ぶ。
- **採らなかった形**: 読み戻しを GPU で 8 ビットの絵へ描いてから読む形（研究 §4.2 の B・要件 4.4 が「途中の入れ物を 1 回だけ丸めた値」に決まったので CPU で直す A が一次）。窓の entity に尺度を付ける形（窓の下の文字の描画面まで `linear` になる）。`linear` の節の絵を `_SRGB` の見方で読む形（文書に無い・画像の頁を触る）。毎フレーム `IsCurrent` を見る形（プッシュの決まりに反する）。

### 10.4 ウェーブの約束との突き合わせ

- 触らない約束のファイル（`render.rs`・`mcp/dump_surface.rs`・`mcp/dump_balloon.rs`・`gpu_atlas.rs`・`draw_nodes.rs`）は触らずに済む。`animated-image-import` の `shell/{model,decode}.rs`・`manifest.rs` も触らない。
- **越える所は 1 つ**: workspace の `Cargo.toml` に windows の機能 `Win32_Devices_Display` を足す（SDR の白の明るさを読む口が要る）。crate は増えず `Cargo.lock` は変わらない。同じウェーブで workspace の `Cargo.toml` を触る `shiori4-api` のセッションと触る順を相談する（設計の OPEN QUESTION 1）。
- `doc/COMPAT_ARCHITECTURE.md` の §8 は `animated-image-import` も行を足す（約束の外・着地の順の相談・OPEN QUESTION 3）。

### 10.5 残る測り（実装の最初の段）

- R1 新しい DC の既定の精度・`PushLayer` の層の精度（WARP）。R2 単位の変換で頁の画素が 1 対 1 で並ぶか（WARP）。R3 f16 の的での文字のぼかし（WARP）。R4 白の効果の性質の組と倍率（WARP）。R5 f16 の `CPU_READ` の写し先（WARP）。R6 効果を WUC の DC で作って描けるか（実 GPU）。R7 DWM が f16 の描画面を scRGB として読み、SDR の画面で今と 1 段以内か（実 GPU）。R8 SDR の白の滑り棒で届く通知（実機の HDR の画面）。

## 11. 設計の討議で決めたこと

1. **`Cargo.toml` の windows の機能の語**: タスクの最初に、実機の HDR の画面で SDR の白の明るさの滑り棒を動かしたときに届く通知を測り、足す語（`Win32_Devices_Display` だけか、`Graphics_Display` も要るか）を決める。workspace の `Cargo.toml` を触る `shiori4-api` のセッションとは 1 回だけ相談する。Windows 11 22621 より古い Windows では `DisplayInformation` の通知を使わず、`WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE`・画面の移りで読み直す（滑り棒の変化は次の通知で写る・描画は止まらない）。
2. **`linear` のガンマを外す所**: 頁から等倍で記録した `leaf` の手前の 1 回（`gpu_atlas.rs` の `linear_leaf`・`draw_nodes.rs` が `Linear` の木の節に載せる）。節の置き場所・拡大・将来の要素ごとの変換は、その後に線形の値の上で 1 回だけ掛かる。前の案（節を単位の変換で描いてから変換の効果を掛ける）は、命令の列の中身が頁と 1 対 1 で並ぶ今の形に頼るので採らない。`gpu_atlas.rs`・`draw_nodes.rs` はウェーブの約束で触らないとしていたが、約束の相手は次のウェーブ以降の spec で、今のウェーブで走っている兄弟は触らない。roadmap の約束の行は着地のときに直す。
3. **鍵の名前**: `areka.blendspace`（値は `srgb`／`linear`）。後の areka 専用の鍵も `areka.` の頭に揃える。

## 12. 実装の段の測り（R1〜R5・WARP・2026-11-29）

測りのコードは製品に残していない（wintf の中に一時のテストを置いて `cargo test -p wintf --lib <名前> -- --nocapture` で回し、結果を写してから消した）。どの測りも WARP の D2D の装置（`warp_d2d_device`）の新しい DC（`CreateDeviceContext(NONE)`・`SetDpi(96, 96)`）で描き、的の絵は `CreateBitmap(TARGET・α 掛け済み)`、読みは同じ形式の `CPU_READ | CANNOT_DRAW` の絵へ `CopyFromBitmap` して `Map(READ)` した。f16 の値は `color::f16_to_f32` で読んだ。下の「段」は 8 ビットの 1/255。

### 12.1 R1 新しい DC の既定の精度と層の中の精度

- 手順: 新しい DC の `GetRenderingControls` を読み、`prepare_dc` の後にもう一度読む。場面は 4×4 の的を透明で `Clear` し、白（`CreateSolidColorBrush` の色 (1,1,1)・α=1/255）で全体を `FillRectangle` を 32 回重ねる。層は 4 通り: 無し・`PushLayer`（`D2D1_LAYER_PARAMETERS1`・内容の範囲は無限・不透明度 0.5・`LAYER_OPTIONS1_NONE`）・`PushLayer`（4×4 の四角の `geometricMask`・不透明度 1）・`PushAxisAlignedClip`（`ALIASED`）。的の形式（8 ビット／f16）と `prepare_dc` の有無を掛け合わせて、R の値を読む。
- 結果:
  - 新しい DC の既定は `bufferPrecision = UNKNOWN`（0）・タイル 1024×1024。`prepare_dc` の後は `16BPC_FLOAT`（4）・タイルは 1024×1024 のまま。
  - 正確な値は 30.129 段（不透明度 0.5 の層では 15.065 段）。重ねるたびに 8 ビットへ丸めた計算の値は 32 段（1.87 段のずれ）。
  - 8 ビットの的: 層の有無・`prepare_dc` の有無によらず 32.000 段（不透明度の層は 16.000 段）。`prepare_dc` を掛けても層の中は 8 ビットで丸まった。
  - f16 の的: 層の有無・`prepare_dc` の有無によらず 29.976 段（不透明度の層は 14.988 段）。正確な値から 0.153 段（f16 の刻みで 32 回丸めた分）で、1 段以内。
- 分かったこと: 層（不透明度・図形の切り抜き・軸に沿った切り抜き）の中の入れ物は的の形式に従い、`bufferPrecision` には従わない。既定が `UNKNOWN` なので、的を f16 にすれば層の中も f16 になる。
- 選ぶ手段: 設計どおり。的（入れ物・作業用の絵・文字を焼く絵）を f16 にすることが本体で、`prepare_dc` は効果の途中のための念のための設定として各 DC に掛ける。層の扱いに別の手当ては要らない。

### 12.2 R2 ガンマを外した列を変換の下で描いたときの補間

- 手順: 8×8 の 8 ビットの頁（灰色・値は `(x*37 + y*91 + 13) % 256`・不透明）を作り、命令の列へ等倍で `DrawBitmap(頁, 全体, 1.0, LINEAR, 全体)` を記録する（`gpu_atlas` の leaf の形）。その列を Color management 効果（`CLSID_D2D1ColorManagement`・元の色 = `CreateColorContextFromDxgiColorSpace(RGB_FULL_G22_NONE_P709)`・先の色 = `RGB_FULL_G10_NONE_P709`・`QUALITY_BEST`・`ALPHA_MODE_PREMULTIPLIED`）に通し、効果の出力を `DrawImage(LINEAR, SOURCE_OVER)` で 2 つ目の命令の列へ記録する。`prepare_dc` を掛けた DC で、24×24 の f16 の的へ、世界の変換（k=1.5・回転 0.5 ラジアン・平行移動 (9, 2)）を `SetTransform` してその列を `DrawImage(LINEAR, SOURCE_OVER)` で描く。
  - 線形の値で計算した見本: 同じ線形の値（`srgb_to_linear(v/255)`）を f16 の 8×8 の絵に 1 画素ずつ塗り、同じ形の命令の列にして同じ変換・補間で描いたもの。
  - 押し下げが起きたときの形: ガンマを外す前の列を同じ変換で描き、読んだ値を CPU で `srgb_to_linear` に通したもの。
  - 比べは不透明な 112 画素（縁の半透明の画素を除く）で、線形の値と、`linear_to_srgb` で 8 ビットへ戻した段の両方で行う。
- 結果:
  - 等倍（変換なし）で描いた列の値は、`srgb_to_linear` の見本から最大 0.00128（線形の値）で、8 ビットへ戻すと 64 画素すべて元の段とバイトで同じ。
  - k=1.5 と回転の下: 線形の値の見本から最大 0.00098（8 ビットへ戻して 1 段）。押し下げの形からは最大 0.213（40 段）。
- 分かったこと: D2D は変換を Color management 効果の手前へ押し下げず、補間は線形の値の上で起きる。
- 選ぶ手段: 設計どおり。ガンマを外すのは頁から等倍で記録した leaf の手前の 1 回だけで、`linear` の木の節に変換の効果を通す分かれ道は足さない。

### 12.3 R3 透明の的のグレースケールの文字

- 手順: 160×40 の的を透明で `Clear` し、`prepare_dc` を掛けた DC で、DirectWrite の共有の工場の文字の形式（Yu Gothic UI・14・ja-jp）で「あいう漢字 Ag,.」を `DrawText(ENABLE_COLOR_FONT, NATURAL)` で描く。世界の変換は k=1.5・平行移動 (1.3, 0.4)（`viewbox_draw_record` の行の絵と同じ形）。同じ字を 8 ビットの的と f16 の的へ描き、f16 は各成分を `round(clamp(v, 0, 1) × 255)` で 8 ビットへ直して比べる。字の色は 4 通り（茶 (0.2, 0.1, 0.05)・白・黒・灰 0.5）。`SetTextAntialiasMode(GRAYSCALE)` の有無、`CreateCustomRenderingParams` の値（ガンマ 1.0〜2.2・コントラスト 0〜1・グレースケールのコントラスト 0〜1 を 0.1 刻み）も変えた。
- 結果:
  - 1 段以内に収まらない。字のある 841 画素で、焼いた絵の値の最大のずれは茶 56 段・白 68 段・黒 70 段・灰 11 段。
  - 向きが字の色で逆になる: 8 ビットの的の α 99 の画素が f16 の的では 152（茶）、218 が 179（白）、184 が 227（黒）。これは焼いた絵の α の向きで、f16 の的では 8 ビットの的より白い字の α が低く、濃い字の α が高い（混ぜ終えた字の見えの向きではない。混ぜ終えた色は §12.13。D2D が f16 の的を線形の値の的として字の濃さを補正する、と読める）。
  - `SetTextAntialiasMode(GRAYSCALE)` を明示しても同じ（透明の的ではもともとグレースケール）。DC は既定で文字の描画の設定を持たない。
  - f16 の的だけ描画の設定の値を変えて 8 ビットの的の既定の答えへ寄せる組を探したが、4 色すべてで 1 段以内に入る組は無かった（最良はガンマ 2.2・コントラスト 0・グレースケールのコントラスト 0 で、4 色の最大のずれは 54 段）。
- 選ぶ手段: 設計の決め（離れたら要件 5.2 の手順で檻の見本を計算し直す）では、檻は通せるが、焼いた α は変わる（白い字で低く、濃い字で高い）。この f16 の絵をガンマの値のまま混ぜると、α の差がそのまま字の太さに出る（線形の値で混ぜる形の見えは §12.13）。描画の設定で α を戻す道は無い。要件 2.6（宣言の無いバルーンの混ざり方を変えない）との関係を含めて、文字を焼く絵の扱いはタスク 3.5（バルーンの文字を焼く絵を f16 にする）の前に開発者の決めが要る。

### 12.4 R4 白の明るさを掛ける効果の性質の組

- 手順: `prepare_dc` を掛けた DC で、2×2 の f16 の絵を色 (0.5, 0.25, 0.125)・α 1 で塗り、White level adjustment 効果（`CLSID_D2D1WhiteLevelAdjustment`・`INPUT_WHITE_LEVEL` と `OUTPUT_WHITE_LEVEL` を `D2D1_PROPERTY_TYPE_FLOAT` で設定）に通して、2×2 の f16 の的へ `DrawImage(NEAREST_NEIGHBOR, SOURCE_OVER)` で描いて読む。倍率は 1.0・2.5・3.75。
- 結果:
  - 設計の組（入力 80・出力 80×倍率）: 出力は入力の 1.0000・0.3999・0.2666 倍＝倍率の逆数になった。
  - 逆の組（入力 80×倍率・出力 80）: 出力は入力の 1.0000・2.5000・3.7500 倍（値は 1.25・1.875 まで出て、f16 の的で 1 を越えても切られない）。α は 1 のまま。
- 分かったこと: この効果の出力は「入力 × 入力の白 ÷ 出力の白」。
- 選ぶ手段: 性質の組は **入力 = 80 × white_scale・出力 = 80** にする（設計の `color_effects` の節の組は逆向きで、この組に読み替える）。`color_effects_tests` で倍率を確かめる。

### 12.5 R5 f16 の CPU で読む写し先

- 手順: `prepare_dc` を掛けた DC で 3×2 の f16 の的を色 (0.25, 0.5, 0.75)・α 1 で塗り、別の新しい DC で `R16G16B16A16_FLOAT`・α 掛け済み・`CPU_READ | CANNOT_DRAW` の絵を 3×2 と 1×1 で作って `CopyFromBitmap`（1×1 は元の矩形 (2,1)-(3,2)）し、`Map(READ)` する。
- 結果: どちらも作れて `Map` できた。読んだ値は (0.25, 0.5, 0.75, 1.0) で塗った値と同じ。1×1 の `pitch` は 8 バイト。
- 選ぶ手段: 設計どおり、読み戻しは f16 の `CPU_READ | CANNOT_DRAW` の写し先で読む。D3D11 の staging のテクスチャで読む道は使わない（実 GPU で作れない装置が見つかったときの代わりの道として残す）。

### 12.6 Color management 効果の精度（WARP）

- 手順: `color_effects_tests` の帯（256×1 の f16 の絵・画素 x にガンマの値 x/255）を `present_image`（srgb・倍率 1.0 と 3.0）と `degamma_image` に通し、f16 の的へ描いて読む。α 掛け済みの帯（色 0.5×x/255・α 0.5）も `degamma_image` に通す。見本は帯に置いた f16 の値を `srgb_to_linear` に通し、α と倍率を掛けた値。
- 結果:
  - 見本からの絶対差の最大: 倍率 1.0 で 4.79e-4、倍率 3.0 で 1.90e-3（倍率で割って 6.3e-4）、α 0.5 の帯で 2.40e-4。f16 の刻みで数えると暗い段で最大 16.6 ULP。
  - どの列も、α と倍率で割って 8 ビットへ戻すと全 256 段が元の段とバイトで同じ。α 0.5 の帯の α は 0.5 のまま。
  - 白の明るさを掛ける効果だけの列（`linear` の写し）は、見本と f16 の 1 ULP の幅の中で一致する。
- 分かったこと: WARP の Color management 効果は計算ではなく表で近似していて、f16 の 1 ULP の幅には入らない。
- 選ぶ手段: ガンマの値から直す列は、8 ビットへ戻した全段の一致（要件 7.9）と、見本からの絶対差の上限 `1e-3 × white_scale`（α 0.5 の帯は `5e-4`）で確かめる。線形だけの列は f16 の 1 ULP で確かめる。

### 12.7 R6 効果を WUC の `BeginDraw` の DC で作って描けるか（実 GPU・2026-11-29）

- 手順: 実の装置（`GraphicsCore::new`）と `WucGraphicsResource` で、`CreateDrawingSurface(256×2, R16G16B16A16Float, Premultiplied)` の描画面を作る。別の DC（`prepare_dc` 済み）で 256×2 の f16 の帯（行 0 は α 1、行 1 は α 0.5。画素 x のガンマの値は x/255）を作る。描画面の `BeginDraw(None)` で受けた DC に `prepare_dc` を掛け、その DC で `present_image`（srgb・倍率 1.0 と 3.0）を作り、受けた位置のずれへ `DrawImage(NEAREST_NEIGHBOR, SOURCE_OVER)` で描いて `EndDraw` する（案 A）。比べとして、効果を別の DC で f16 の絵へ描いてからその絵を `BeginDraw` の DC へ写す形（案 B）も回した。測りのコードは wintf の中の一時のテストで回し、結果を写してから消した。
- 結果（見たもの）:
  - 案 A: 効果（Color management 効果・White level adjustment 効果）を `BeginDraw` の DC の上で作れ、描けて、`EndDraw` は成功した。倍率 1.0 と 3.0 の両方で通った。
  - `BeginDraw` の DC は `ID2D1DeviceContext5` に cast できる（`CreateColorContextFromDxgiColorSpace` が使える）。
  - `BeginDraw` の DC の `bufferPrecision` は、最初の回が `UNKNOWN`（0）・タイル 1024×1024。2 回目と 3 回目の `BeginDraw` では `prepare_dc` を掛ける前から `16BPC_FLOAT`（4）だった。
  - 位置のずれは (1, 2)・(259, 2)・(517, 2) で、3 つの描画面は同じ atlas に横に並べて置かれていた。
  - 案 B も通り、読んだ値は案 A と同じ数字だった（§12.8 の表）。
- 分かったこと: WUC は `BeginDraw` で同じ DC を使い回し、前の回の `SetRenderingControls` の設定が残る（推し量り: 2 回目以降の値が 4 だったことから）。毎回 `prepare_dc` を掛けても害は無く、掛けなかった回にも前の設定が残りうるので、掛ける回と掛けない回で精度が揺れないよう毎回掛ける。
- 選ぶ手段: 設計どおり、`copy_to`／`copy_rect_to` は `BeginDraw` の DC の上で写すたびに効果の列を作って描き、その DC に `prepare_dc` を掛ける。案 B（f16 の入れ物の側で効果を描いてから写す）は、`BeginDraw` の DC で効果を作れない装置が見つかったときの代わりの道として残す。

### 12.8 R7 f16 の描画面が scRGB として読まれ、SDR の画面で今と 1 段以内か（実 GPU・2026-11-29）

- 手順: §12.7 の描画面を `ICompositionDrawingSurfaceInterop2::CopySurface` で f16 の絵（`TARGET`）へ写し、f16 の `CPU_READ | CANNOT_DRAW` の絵へ `CopyFromBitmap` して `Map(READ)` で読んだ。今の形として、`B8G8R8A8UIntNormalized` の描画面に同じ帯の 8 ビットの版をそのまま描き、8 ビットの絵へ写して読んだ。比べたのは次の 2 つ。
  - 線形の値: 見本 `srgb_to_linear(x/255) × α × 倍率` との絶対差。
  - SDR の画面での見え: 読んだ値を倍率と α で割って `linear_to_srgb` に通し、α を掛けて 8 ビットへ丸めた段。これを 8 ビットの描画面の段と、`round(x × α)` と比べた。
- 結果:

| 手段 | 倍率 | α | 線形の値の見本からの差の最大 | 値の最大 | 8 ビットの描画面との段の差 | `round(x×α)` との段の差 | α のずれ |
|---|---|---|---|---|---|---|---|
| A | 1 | 1 | 1.384e-3 | 1.0000 | 0 | 0 | 0 |
| A | 1 | 0.5 | 6.918e-4 | 0.5000 | 1 | 1 | 0 |
| A | 3 | 1 | 4.639e-3（倍率で割って 1.55e-3） | 3.0000 | 0 | 0 | 0 |
| A | 3 | 0.5 | 2.320e-3 | 1.5000 | 1 | 1 | 0 |
| B | 1 | 1 | 1.384e-3 | 1.0000 | 0 | 0 | 0 |
| B | 1 | 0.5 | 6.918e-4 | 0.5000 | 1 | 1 | 0 |

- 見たもの:
  - 描画面の形式は `R16G16B16A16Float`・`Premultiplied`（`PixelFormat`・`AlphaMode` で読んだ）。8 ビットの描画面は `B8G8R8A8UIntNormalized`。
  - 描画面に入っている値は α 掛け済みの線形の値（scRGB の値の帯）で、倍率 3 では 3.0 まで切られずに入る。α は 1 と 0.5 のまま。
  - 8 ビットへ戻すと、α 1 の帯は全 256 段が 8 ビットの描画面とバイトで同じ。α 0.5 の帯は最大 1 段。8 ビットの描画面自身も `round(x × 0.5)` から 1 段ずれる所があり、同じ幅に収まる。
  - 実 GPU の Color management 効果の線形の値の差（倍率 1 で 1.384e-3）は、WARP（§12.6 の 4.79e-4）より大きく、§12.6 で決めた上限 `1e-3 × white_scale` を越える。それでも 8 ビットへ戻した段は 1 段以内に収まる。
- 推し量ったこと（画面では確かめていない）: DWM が f16 の描画面を scRGB（1.0＝80 nit）として読み、SDR の画面では線形の値を sRGB のガンマへ直して出す、という点は文書による。画面に出た色は測っておらず、上の「SDR の画面での見え」は読み戻した値に `linear_to_srgb` を掛けて求めたもの。
- 選ぶ手段: 設計どおり、描画面は `R16G16B16A16Float`・`Premultiplied` で作り、SDR の画面では白の倍率を 1.0 にする。実 GPU のテスト（`composite_systems_test.rs` の `read_wuc_surface`）は、f16 の描画面を読んで `linear_to_srgb` で 8 ビットへ戻した値を ±1 段で比べる。線形の値の絶対差の上限は WARP のテストにだけ置き、実 GPU のテストには置かない（装置で効果の近似の粗さが違う）。

### 12.9 R8 HDR・明るさ・画面の移りで窓に届く通知（実機・2026-11-29）

- 手順: 窓が受ける通知を記録する一時の測りの道具（ワークツリーの `target\` の下の使い捨ての Cargo プロジェクト・測り終えて消した）で、普通の最上位の窓を 1 枚立てた。`WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE`（wParam と lParam の文字列）・`WM_DPICHANGED`・`WM_THEMECHANGED`・`WM_DWMCOLORIZATIONCOLORCHANGED`・`WM_DWMCOMPOSITIONCHANGED`・`WM_SYSCOLORCHANGE`・`WM_DEVICECHANGE`・`WM_POWERBROADCAST`、`WM_WINDOWPOSCHANGED` で窓の HMONITOR が変わったときを記録した。あわせて `IDisplayInformationStaticsInterop::GetForWindow` で取った `DisplayInformation` の `AdvancedColorInfoChanged` も記録した。各行で、窓のある画面の `QueryDisplayConfig`＋`DisplayConfigGetDeviceInfo`（Advanced Color の状態・SDR の白）を読み直して添えた。開発者が実機（Windows 11 build 26300）で HDR の入り切り・明るさの上げ下げ・窓の画面の移りを行った。
- 結果（見たもの）:

| 操作 | 画面 | 届いた通知 | 届いた時点の DisplayConfig | WinRT の値 |
|---|---|---|---|---|
| HDR を入れる | 内蔵の OLED（`\\.\DISPLAY1`） | `WM_DISPLAYCHANGE`、26 ms 後に `AdvancedColorInfoChanged` | enabled=1・SDR の白 80 nit（どちらの通知の時点でも新しい値） | kind 0→2（HDR）・80 nit |
| 明るさを上げ下げ | 内蔵の OLED（HDR 入り） | `AdvancedColorInfoChanged` だけ（HDR 入りの間に 19 回・HDR を切った後にも 1 回）。`WM_*` は 1 つも届かない | enabled=1・SDR の白 80 nit のまま | kind 2・80 nit のまま |
| 窓を外の画面へ移す | 内蔵 → 17MT70（`\\.\DISPLAY2`） | `WM_DPICHANGED`、`WM_WINDOWPOSCHANGED`（HMONITOR が変わる）、`AdvancedColorInfoChanged` | DISPLAY2: supported=1・enabled=0・80 nit | kind 0 |
| 窓を戻す | 17MT70 → 内蔵 | 同じ 3 つ | DISPLAY1: enabled=1・80 nit | kind 2 |
| HDR を切る | 内蔵の OLED | `AdvancedColorInfoChanged`、177 ms 後に `WM_DISPLAYCHANGE` | enabled=0（どちらの時点でも新しい値） | kind 2→0 |

- `WM_SETTINGCHANGE`・`WM_THEMECHANGED`・`WM_DWMCOLORIZATIONCOLORCHANGED` などはどの操作でも届かなかった。
- `GetForWindow` は Win32 の窓で通った。ただし通知を受けるには、その窓のスレッドに `DispatcherQueue`（`CreateDispatcherQueueController`・`DQTYPE_THREAD_CURRENT`）を置いた。
- windows 0.62.2 には `IDisplayInformationStaticsInterop` の型が無い。測りでは IID `7449121C-382B-4705-8DA7-A795BA482013` で自分で宣言した（IInspectable の 3 つの枠の後に `GetForWindow`・`GetForMonitor`）。

- 分かったこと:
  - 見たこと: HDR の入り切りは `WM_DISPLAYCHANGE` でも `AdvancedColorInfoChanged` でも届き、どちらの時点でも DisplayConfig は新しい値になっていた。届く順は入れたときと切ったときで逆だった。画面の移りは `WM_DPICHANGED`・`WM_WINDOWPOSCHANGED` と `AdvancedColorInfoChanged` で届いた。明るさの変化は `AdvancedColorInfoChanged` でしか届かなかった。
  - 断り 1（内蔵の画面）: 内蔵の OLED には「SDR の内容の明るさ」の滑り棒が別に無く、画面の明るさの調整がその役を兼ねる。明るさを動かしても SDR の白は DisplayConfig・WinRT のどちらでも 80 nit のまま変わらなかった。この画面では明るさが SDR の白の値に表れない。
  - 断り 2（外の画面の滑り棒は測れていない）: 外の 17MT70 は DisplayConfig で supported=1・enabled=0 と出るが、設定画面に HDR の切り替えが出ない。外の画面の「SDR の内容の明るさ」の滑り棒は測れていない。
  - 推し量ったこと（測っていない）: 外の HDR の画面の SDR の白の滑り棒でも、明るさのときと同じく `WM_*` は届かず `AdvancedColorInfoChanged` で届く、と見る。根拠は、同じ種類の設定の変化で `WM_*` が 1 つも届かなかったことと、WinRT の通知が SDR の白の明るさ（`SdrWhiteLevelInNits`）を含む色の情報の変化を知らせる口であること。
- 選ぶ手段: 設計の「通知の源（決め済み）」のうち「どれも届かなければ」の側を採る。明るさの変化が `WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE`・画面の移りのどれでも届かなかったため。`WM_DISPLAYCHANGE`・`WM_DPICHANGED`・画面の移りでの読み直しに加えて、Windows 11 22621 からは `DisplayInformation` の `AdvancedColorInfoChanged` を通知の源に足す。
  - タスク 5.2 への申し送り: windows 0.62.2 に `IDisplayInformationStaticsInterop` の型が無いので、IID `7449121C-382B-4705-8DA7-A795BA482013` で自分で宣言する。窓のスレッドに `DispatcherQueue` が要る。
- 足した語: workspace の `Cargo.toml` の windows の機能の行に `Graphics_Display` と `Win32_Devices_Display` の 2 語を足した。依存の crate は増えず、`Cargo.lock` は変わらない（`git diff --stat Cargo.lock` が空）。`cargo check -p wintf` は通る。
- `shiori4-api` との相談の結果: `shiori4-api` は root の `Cargo.toml` の windows の機能の行を触らない。後で `[workspace.dependencies]` に 3 行と `members` に 1 行を足し、こちらの後に着地する。こちらは語をそのまま足し、後に着地する側が rebase する。

### 12.10 SDR の白と HDR の読み（実機・2026-11-29）

- 手順: `wintf::com::display_config::read` を、`EnumDisplayMonitors` で数えたすべての画面の HMONITOR で呼び、`--nocapture` で値を出した（窓は立てない一時のテスト・測り終えて消した）。
- 結果:

| 画面 | `read` の値 | 前に読んだ値（PowerShell の P/Invoke・§12.9 の測りの DisplayConfig） |
|---|---|---|
| 内蔵の OLED（`\\.\DISPLAY1`） | hdr=true・SDR の白 80 nit | enabled=1（HDR 入りのとき）・80 nit |
| 17MT70（`\\.\DISPLAY2`） | hdr=false・SDR の白 80 nit | supported=1・enabled=0・80 nit |

- 見たこと: 測った時点で内蔵の画面は HDR が入っていた（§12.9 の測りの後に切ったと聞いていたが、この読みでは入りと出た）。そのため HDR 入りの画面と HDR の無い画面の両方を `read` で読めた。どちらの値も §12.9 の DisplayConfig と WinRT の値（HDR 入りで kind 2・80 nit、外の画面で kind 0・80 nit）と合う。
- 断り: 設定画面の表示とは、この読みの時点では見比べていない。設定画面との突き合わせは §12.9 の測り（開発者が設定画面で HDR を入り切りし、そのときの DisplayConfig の値）による。
- 主画面での `read` が `Ok` で白が正の有限の値になること、無効な HMONITOR で `Err` になることは、wintf の常のテストで確かめる。
- 読んだ時点の内蔵の画面の HDR が入りだったのは、開発者が §12.9 の測りの後に設定画面で入れ直していたため（開発者に確かめた）。`read` の値は設定画面の状態と合う。

### 12.11 R3 の追加の測り（D2D の決まりに従って文字を f16 で焼く）

- 手順: §12.3 と同じ場面（160×40 の透明の的・`prepare_dc` を掛けた WARP の DC・DirectWrite の共有の工場の文字の形式 Yu Gothic UI・14・ja-jp・「あいう漢字 Ag,.」を `DrawText(ENABLE_COLOR_FONT, NATURAL)`・世界の変換 k=1.5＋平行移動 (1.3, 0.4)・字の色は茶 (0.2, 0.1, 0.05)・白・黒・灰 0.5）で、次の 4 つを描いて 8 ビットの段で比べた。測りのコードは wintf の中ではなく、ワークツリーの `target\` の下の使い捨ての Cargo プロジェクト（同じ windows 0.62.2・WARP の装置を自分で作る）で回し、結果を写してから消した（wintf はほかのタスクの直しの途中で lib のテストが組めなかったため）。
  - 案 1（見本）: 8 ビットの的・筆の色は sRGB の色のまま（今の道）。8 ビットで読む。
  - §12.3 の形: f16 の的・筆の色は sRGB の色のまま。各成分を `round(clamp(v, 0, 1) × 255)` で 8 ビットへ直す。
  - 案 3 GPU の直し: f16 の的・筆の色は各成分を `srgb_to_linear` に通した色（α 1）。焼いた絵を Color management 効果（元 `RGB_FULL_G10_NONE_P709` → 先 `RGB_FULL_G22_NONE_P709`・`QUALITY_BEST`・`ALPHA_MODE_PREMULTIPLIED`）に通して別の f16 の的へ `DrawImage(NEAREST_NEIGHBOR, SOURCE_OVER)` で描き、`round(clamp(v, 0, 1) × 255)`（`to_bgra8(Srgb)` と同じ丸め）で読む。
  - 案 3 CPU の直し: 案 3 で焼いた f16 の値をそのまま読み、α 掛け済みの線形の値を CPU で `c/α → linear_to_srgb → ×α` と直して 8 ビットへ丸める（`to_bgra8(Linear)` と同じ式）。効果の誤差と字の描き方の違いを分けるため。
  - 比べは、どちらかの α が 0 でない画素（どの場合も 841 画素）で、色（RGB・α 掛け済みの段）の最大の差・色か α のどちらかが 1 段を越える画素の数・α の最大の差を数えた。`SetTextAntialiasMode` は既定のままと `GRAYSCALE` の明示の 2 通り。
  - 案 3 を `linear` の木でそのまま使う場合は、焼いた f16 の線形の値を直さずに使うだけなので、別には測っていない（値は案 3 CPU の直しの前の値と同じ）。
- 結果（既定と `GRAYSCALE` の明示で全く同じ数字だった）:

| 字の色 | 場合 | 色の最大の差（段） | 1 段を越える画素 | α の最大の差（段） |
|---|---|---|---|---|
| 茶 | 案 1（見本） | — | — | — |
| 茶 | §12.3 の f16＋ガンマの色 | 11 | 606 | 56 |
| 茶 | 案 3 GPU の直し | 11 | 606 | 59 |
| 茶 | 案 3 CPU の直し | 11 | 606 | 59 |
| 白 | §12.3 の f16＋ガンマの色 | 68 | 606 | 68 |
| 白 | 案 3 GPU の直し | 68 | 606 | 68 |
| 白 | 案 3 CPU の直し | 68 | 606 | 68 |
| 黒 | §12.3 の f16＋ガンマの色 | 0 | 606 | 70 |
| 黒 | 案 3 GPU の直し | 0 | 606 | 70 |
| 黒 | 案 3 CPU の直し | 0 | 606 | 70 |
| 灰 0.5 | §12.3 の f16＋ガンマの色 | 6 | 586 | 11 |
| 灰 0.5 | 案 3 GPU の直し | 9 | 568 | 18 |
| 灰 0.5 | 案 3 CPU の直し | 9 | 568 | 18 |

  - 案 3 GPU の直しと CPU の直しの差: 茶で色の最大 1 段、ほかの 3 色は 0 段。α はどれも 0 段。
  - 白と黒は `srgb_to_linear` で色が変わらない（1→1・0→0）ので、案 3 の描きは §12.3 の描きと同じ入力になり、数字も同じ。
  - 描画の設定を変えた案 3（`IDWriteFactory1::CreateCustomRenderingParams`・ガンマ 1.0／1.8／2.2 × コントラスト 0／0.5／1 × グレースケールのコントラスト 0／1・`PIXEL_GEOMETRY_FLAT`・`RENDERING_MODE_DEFAULT`・`GRAYSCALE` の明示・CPU の直しで比べた）: 4 色の色と α の最大の差の最大は、最良がガンマ 2.2・グレースケールのコントラスト 0 の 54 段（茶 色 2／α 8・白 54／54・黒 0／13・灰 21／42）。コントラストの 0／0.5／1 は数字を変えなかった（グレースケールの描きでは効かない）。ガンマ 1.0 は 100 段、1.8 は 68〜70 段。
- 分かったこと:
  - 案 3 でも、ずれの本体である α（字の覆いの濃さ）は §12.3 と同じだけずれる。白で 68 段・黒で 70 段の α のずれは筆の色を線形にしても変わらない。f16 の的の字の覆いは筆の色の値の表し方ではなく的の形式で決まり、案 3 は焼いた α の違い（白い字で低く、濃い字で高い）を戻さない。案 3 の絵を線形の値で背景に混ぜ終えた字の見えは §12.13 で、α の向きと一致するとは限らない（字の色と背景で変わる）。
  - 茶と灰では案 3 の方が α のずれが少し大きい（茶 56→59・灰 11→18）。筆の色を線形の値にすると D2D が見る字の明るさが下がり、濃い字としての補正が強まる、と読める（推し量り）。
  - Color management 効果（G10→G22）の誤差は 8 ビットで最大 1 段で、ずれのほとんどは字の描き方の違いから来る。
  - 描画の設定の組で寄せても、§12.3 の最良と同じ 54 段より良くはならなかった。

### 12.12 実機の確かめ（8.17）

- 手順: debug 版の `areka.exe`（走りのたびに、その時点のブランチから組んだもの）で、ゴーストを 1 つずつ `--ghost` で起こした。`RUST_LOG` は `info,wintf::ecs::graphics::systems::surface_tone=debug,wintf::com::display_info=debug,wintf::ecs::graphics::composite=debug,areka_emo_present::compose_mode=debug`。記録は標準出力（`target\f16\<根>\logs\<回>.stdout.log`）。
  - emo2: `target\f16\u8\root`（emo2 そのまま＝宣言なし＝`U8`）と `target\f16\f16\root`（emo2 の写しの `ghost\master\descript.txt` の末尾に `areka.compose,f16` の 1 行を足したもの）。
  - 窓際のぱすたさん: ghost_dev のリリースの写しを `target\f16\pasta-u8`（そのまま＝`U8`）と `target\f16\pasta-f16`（`areka.compose,f16` を足したもの）に置いた。
- 画面: 内蔵の OLED（`\\.\DISPLAY1`・どの走りでも HDR は入り・SDR の白 80 nit・`white_scale` 1.0）・17MT70（`\\.\DISPLAY2`・HDR 無し）。
- すべての走りで、終了コード 0・`ERROR` の行 0・`output white scale changed`（`info!`）の行 0。

| 走り | ゴーストと合成の色空間 | 操作 | `compose mode F16 found on root` の行 | `output white re-read` の行 | 見え |
|---|---|---|---|---|---|
| U8 の 3 回目 | emo2・`U8` | 起動・見比べ | 0 | 起動時に 4（`changed=false`） | 開発者の目視で、いつもと同じ |
| F16 の 1 回目 | emo2・`F16` | 起動・見比べ | 4 | 起動時に読み直しの行が出た | 開発者の目視で `U8` との違いを感じず、問題なし。ただし下の文字の直しの前の走りで、文字の色は誤っていた（黒に近い字では目立たない）。直した後の emo2 の `F16` は未確認 |
| F16 の 1 回目 | emo2・`F16` | 窓を画面の間で移す（4 つの窓を `SetWindowPos` で動かした） | — | 計 12（すべて `changed=false`） | 3 つの窓が 17MT70（hdr=false）を読み、およそ 25 ms 後に areka の作業領域へのはめ込みと拡大の連鎖で内蔵の画面（hdr=true）へ戻った。画面が変わったときの読み直しは記録で確かめた。外の画面に落ち着いたときの見えは未確認 |
| U8 の 1 回目 | ぱすたさん・`U8` | 起動・見比べ | — | — | 開発者の目視 |
| F16 の 1 回目 | ぱすたさん・`F16` | 起動・見比べ | — | — | 文字の色が誤っていた: `font.color` (140, 128, 116) が画面で (67, 55, 45)＝`srgb_to_linear` を 2 回かけた色。下の不具合 |
| F16 の 2 回目・U8 の 2 回目 | ぱすたさん（直した後） | MCP の `sakurascript` で同じ台本（絵文字の行＋■＋漢字かな）を出し、画面を撮って字ごとに位置を合わせて比べた | — | — | ■ の塗りはどちらも (140, 128, 116) で差 0。絵文字 13 字のうち 8 字は差 0、5 字は縁だけが最大 5〜11 段違い、平らな中は差 0。ふつうの字は縁で最大 11 段・平均 3 段未満（線形の値での混ぜ合わせ・§12.13 と合う）。開発者の目視で問題なし |
| — | — | HDR の入り切り・明るさの上げ下げ | — | — | どの走りでも行っていないので未確認（この機械では §12.9・§12.10 のとおり `white_scale` は 1.0 から動かない） |

- 実機で見つけた不具合と直し: 合成の色空間（`ComposeMode`）は emo-surface にしか付いておらず、兄弟の文字の枠・箱の文字・印の描画面は既定の `U8` の扱い（8 ビットの途中の入れ物＋写しでガンマを外す）のまま、文字は線形の値で焼かれていた。さらに印の画像は線形へ直しておらず、それを直すと色つきの絵文字のパレットの色が直さずに f16 へ書かれて明るすぎた（WARP で (75, 49, 57) が (147, 121, 130)）。コミット 2357ebb0f と 2dc25c956 で直した（色つきの字形は 8 ビットの一時の絵へ描いてから sRGB の素材としてガンマを外して取り込む・印の画像は `areka.colorspace` に従う）。実 GPU の絞ったテストは 159 件が通った。
- `white_scale` について: §12.9・§12.10 のとおり、この機械では内蔵の画面の SDR の白は 80 nit、外の画面は HDR が無く、`white_scale` はどの走りでも 1.0 だった。白の倍率が変わったときだけ出す `info!` は出ず、読み直しは `output white re-read` の `debug!` の行（`changed=false`）で確かめた。
- 受け方: 実機の確かめは「一部確認」として受けた。白の倍率が 1 以外のときの写しと `info!`、HDR の入り切り、明るさの上げ下げ、外の画面に落ち着いたときの見え、直した後の emo2 の `F16` は未確認のまま、決定論のテストが覆う。

#### 実装の後に分かった問題点（取り下げの判断の材料）

| # | 種類 | 問題点 | 出所 | 実機 |
|---|---|---|---|---|
| 1 | 測りの外れ | WARP の Color management 効果は表の近似で、f16 の 1 ULP に入らない（見本から最大 4.79e-4・暗い段で 16.6 ULP）。8 ビットへ戻した段は全段一致 | §12.6 | — |
| 2 | 測りの外れ | 実 GPU の Color management 効果の線形の値の差は 1.384e-3（倍率 3 で 4.639e-3）で、WARP の上限 `1e-3 × white_scale` を越える。8 ビットへ戻すと 1 段以内。実 GPU のテストには線形の上限を置いていない | §12.8 | — |
| 3 | 確かめられない所 | 内蔵の OLED は HDR を入れても SDR の白が 80 nit で、明るさも SDR の白に表れない。`white_scale` が 1.0 から動かず、HDR の画面で白を SDR の白の明るさで書く道（倍率 ≠ 1）は実機で通らない。外の画面の「SDR の内容の明るさ」の滑り棒も測れていない | §12.9・§12.10 | どの走りでも `white_scale` 1.0。HDR の入り切りと明るさの上げ下げは未確認 |
| 4 | 記録 | `info!` は白の倍率が変わったときだけ出るので、3 のとおり倍率が動かないこの機械では出ない。7.5・7.6 の読み直しは、読むたびに 1 行出る `debug!`（`output white re-read`・`changed`）で確かめる | `surface_tone.rs` の `update_output_white` | 確かめた（起動時 4 行・画面の移りで 12 行・`changed=false`）。通知のうち HDR の入り切りと明るさは未確認 |
| 5 | 見え方 | `F16` の文字は、D2D の字の覆いの補正（焼いた α で `U8` と最大 70 段の差）と線形の値での混ぜ合わせが合わさって `U8` と見えが違い、向きと大きさは字の色と背景で変わる。WARP・k=1.5 の 21 組で、平均の太さの比は 12 組が ±5% の中、5% を越えて太いのが 4 組（茶・灰 0.5・赤・青の字を黒の背景に置いた組・最大 1.29）、5% を越えて細いのが 5 組（白／灰 128・白／薄黄・赤／白・赤／薄黄・青／白・最小 0.84）。成分の最大の差は組により 8〜92 段で、成分で向きが逆になって色みがずれる組もある。拡張の道の見え方として受け入れた | §12.3・§12.11・§12.13 | ぱすたさん（直した後）で、ふつうの字の縁の差は最大 11 段・平均 3 段未満、開発者の目視で問題なし。直した後の emo2 は未確認 |
| 6 | 見え方 | `F16` では描画メソッドの各語と `blend-*` が線形の値の上で混ざるので、同じシェルでも `U8` と色の混ざり方が違う | 設計（`blend-*` は線形の値の上） | emo2 の目視で `U8` との違いを感じなかった（文字の直しの前の走り）。`blend-*` を使うシェルは未確認 |
| 7 | 性能 | 写しのたびに Color management 効果と White level adjustment 効果の列を作る（コードの `shortcut:` の断り）。写しの時間が目立ったら控える | `composite.rs` | 未測定 |
| 8 | 性能・遅れ | 写しを失った入れ物の写し直し（`retry_lost_present`）は次の回の心拍を待つので、最大でおよそ 0.5 秒遅れて出る | レビュー | — |
| 9 | メモリ | `F16` のゴーストは入れ物・作業用の絵・文字を焼く絵が 1 画素 8 バイト（`U8` の 2 倍）。描画面はどちらの合成の色空間でも f16（今の 8 ビットの描画面の 2 倍） | 要件 6・7.1 | 未測定 |
| 10 | 描けない装置 | `BeginDraw` の DC で効果を作れない装置は見つかっていない（代わりの道は §12.7 の案 B）。f16 の描画面を作れない装置も実機では未見 | §12.7 | この機械ではどの走りも描けた（`ERROR` 0）。ほかの装置は未確認 |
| 11 | 届きの穴 | 配置の世界（placement）の描画面は `U8` のまま（ゴーストの合成の色空間が届かない） | レビュー | — |
| 12 | 重複 | emo-text の行の中の `ComposeMode` の読み替えが別の所と二重にある | レビュー | — |
| 13 | ファイルの大きさ | `composite_damage_tests.rs` が 1,012 行で、約 1,000 行の目安を越える | レビュー | — |
| 14 | 未変換 | wintf の widget の筆は合成の色空間へ直していない（ゴーストの木では使われない） | 実装の申し送り 8.10 | — |
| 15 | 未変換 | emo-present の `gpu_atlas` の黒の下地（`black_fill_with`）は直していない（固定の黒なのでどちらでも黒） | 実装の申し送り 8.10 | — |
| 16 | 実機で見つけた不具合 | 文字の面の合成の色空間の欠け: 文字の枠・箱の文字・印の描画面に合成の色空間が届かず、`F16` で文字の色にガンマを 2 回外していた。印の画像と色つきの絵文字の色も線形へ直していなかった。直した（2357ebb0f・2dc25c956） | 上の走り | 直した後のぱすたさんで ■ の差 0・開発者の目視で問題なし |
| 17 | 確かめられない所 | 色つきの字は 8 ビットの一時の絵へ描いてから素材として取り込む（要件 1.6 に素材の取り込みとして書き足した）。SVG や絵の形の字形と、`IDWriteFactory8` の無い OS は静的な証跡だけ | 2357ebb0f・2dc25c956 | 未確認 |
| 18 | 範囲外 | `underline.rs` の 74〜75 行の、右から左の行の下線の左端が誤っている疑い（`U8` でも同じ・未測定） | 実装の見直し | 未確認 |

### 12.13 字の見えの測り（混ぜ終えた色での比べ）

§12.3 と §12.11 は字の絵の α だけを比べていた。α は `U8` ではガンマの値の上で、`F16` では線形の値の上で背景に混ざるので、α の差はそのまま見えの差ではない。ここでは不透明な背景に混ぜ終えた 8 ビットの sRGB の色で比べた（WARP・2026-11-30）。

- 手順: ワークツリーの `target` の下の使い捨ての Cargo プロジェクト（windows 0.62.2・WARP の D3D11 装置・`D2D1_FACTORY_TYPE_MULTI_THREADED` の工場。`color.rs` は実物の写しで、`bevy_ecs` の `Component` の導出だけを外した）で測り、結果を写してから消した。
  - 字の場面: §12.3 と同じ（160×40・96 DPI・Yu Gothic UI・14・ja-jp・「あいう漢字 Ag,.」・`DrawText(ENABLE_COLOR_FONT, NATURAL)`・矩形は的の全面・世界の変換は k 倍＋平行移動 (1.3, 0.4)・文字の描き方の設定は既定のまま）。k は 1.5 と 1.0。
  - 字の色（sRGB）: 白・黒・茶 (0.2, 0.1, 0.05)・灰 0.5・赤 (1, 0, 0)・青 (0, 0, 1)。背景（不透明・8 ビット）: 白・黒・灰 128・薄黄 (255, 255, 204)（薄い色のバルーンの代わり）。
  - U8: 透明な 8 ビットの的へ sRGB の色の筆で焼き、背景で塗った 8 ビットの的へ `DrawImage(NEAREST_NEIGHBOR, SOURCE_OVER)` で重ね、`rows_to_bgra8(U8)` で読む。
  - F16: 透明な f16 の的へ `brush_color(色, F16)` の筆で焼き、`brush_color(背景, F16)` で塗った f16 の的へ同じく重ね、`rows_to_bgra8(F16)` で読む（`F16` のゴーストの道）。
  - 対照（採らなかった形）: 透明な f16 の的へ sRGB の色のままの筆で焼き、8 ビットの的へガンマの値のまま重ねる（U8 と同じ混ぜ方）。
  - どの描きにも `prepare_dc` を掛けた。
- 比べの決まり:
  - 字のある画素＝U8 か F16 の焼いた絵のどちらかの α（8 ビット）が 0 でない画素（k=1.5 で 841・k=1.0 で 426。うち両方の α が 255 の画素は 235・106）。
  - 成分＝字と背景の 8 ビットの値が違う成分だけ（表の「成分」）。3 成分とも同じ組（白／白・黒／黒・灰 0.5／灰 128）は測る成分が無いので飛ばした。残りは 21 組。
  - 差＝U8 との成分の差の絶対値。「最大」はその最大、「平均」は字のある画素と成分にわたる平均、「>1・>8・>32」は成分の最大の差がその段を越えた画素の数。
  - 太さ＝字のある画素ごとに `(結果 − 背景) ÷ (字の色 − 背景)`（sRGB の 8 ビットの値・符号つき）を成分で平均し、画素で平均した値。0 なら背景のまま・1 なら字の色。比＝F16 の太さ ÷ U8 の太さで、1 より大きければ「太い」、小さければ「細い」と呼ぶ。字と背景の差の小さい成分では丸めの 1 段が大きく効く（茶／黒の B は差が 13、薄黄と白・茶の B などは他の組より粗い）。
- 較正:
  - 白・α 0.5 の塗りを同じ道（透明な的へ塗り、黒の背景へ重ねる）に通した答えは、U8 が 128・F16 が 188（全画素同じ）。待った値 128・188 と一致。
  - 字の絵の α は §12.3 と §12.11 の数字を再現した（k=1.5・841 画素・下の表）。
  - 字の無い画素は U8 と F16 のどちらでも背景の値から 1 段以内。字の α が両方 255 の画素は F16 でも字の色から 1 段以内。

焼いた字の絵の α（U8 との差の最大と、字のある画素の平均）:

| 字の色 | k | 字のある画素 | α の最大の差 F16（線形の色） | α の最大の差 対照（sRGB の色） | α の平均 U8 | α の平均 F16 |
|---|---|---|---|---|---|---|
| 白 | 1.5 | 841 | 68 | 68 | 185.1 | 151.2 |
| 黒 | 1.5 | 841 | 70 | 70 | 156.5 | 190.9 |
| 茶 | 1.5 | 841 | 59 | 56 | 161.8 | 190.6 |
| 灰 0.5 | 1.5 | 841 | 18 | 11 | 181.1 | 187.3 |
| 赤 | 1.5 | 841 | 39 | 39 | 168.6 | 186.8 |
| 青 | 1.5 | 841 | 39 | 39 | 168.6 | 186.8 |
| 白 | 1.0 | 426 | 68 | 68 | 181.6 | 147.1 |
| 黒 | 1.0 | 426 | 70 | 70 | 152.6 | 187.8 |
| 茶 | 1.0 | 426 | 59 | 56 | 157.9 | 187.5 |
| 灰 0.5 | 1.0 | 426 | 18 | 11 | 177.5 | 184.2 |
| 赤 | 1.0 | 426 | 39 | 39 | 164.8 | 183.6 |
| 青 | 1.0 | 426 | 39 | 39 | 164.8 | 183.6 |

混ぜ終えた色（k=1.5・組は 字／背景）:

| 組 | 成分 | F16 最大 | F16 平均 | F16 >1 | F16 >8 | F16 >32 | 太さ U8 | 太さ F16 | 比 | 向き（F16 は U8 より） | 対照 最大 | 対照 平均 | 対照 >1 | 対照 >8 | 対照 >32 | 対照 比 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 白／黒 | RGB | 29 | 5.48 | 264 | 211 | 0 | 0.7260 | 0.7460 | 1.0276 | 太い | 68 | 33.92 | 606 | 606 | 461 | 0.8168 |
| 白／灰 128 | RGB | 21 | 9.93 | 606 | 461 | 0 | 0.7260 | 0.6478 | 0.8923 | 細い | 34 | 16.96 | 606 | 559 | 151 | 0.8160 |
| 白／薄黄 | B | 12 | 5.90 | 559 | 347 | 0 | 0.7250 | 0.6094 | 0.8405 | 細い | 14 | 6.77 | 606 | 365 | 0 | 0.8169 |
| 黒／白 | RGB | 27 | 6.70 | 379 | 219 | 0 | 0.6138 | 0.5886 | 0.9590 | 細い | 70 | 34.43 | 606 | 606 | 488 | 1.2200 |
| 黒／灰 128 | RGB | 8 | 2.17 | 369 | 0 | 0 | 0.6131 | 0.6046 | 0.9861 | 細い | 35 | 17.29 | 606 | 522 | 151 | 1.2203 |
| 黒／薄黄 | RGB | 27 | 6.05 | 496 | 219 | 0 | 0.6135 | 0.5902 | 0.9619 | 細い | 70 | 32.16 | 606 | 606 | 488 | 1.2203 |
| 茶／白 | RGB | 21 | 4.95 | 606 | 324 | 0 | 0.6346 | 0.6190 | 0.9754 | 細い（成分で逆: R太・G細・B細） | 54 | 24.18 | 606 | 606 | 422 | 1.1694 |
| 茶／黒 | RGB | 19 | 5.30 | 606 | 498 | 0 | 0.6304 | 0.7832 | 1.2424 | 太い | 11 | 3.21 | 606 | 309 | 0 | 1.1595 |
| 茶／灰 128 | RGB | 9 | 2.26 | 606 | 80 | 0 | 0.6348 | 0.6533 | 1.0293 | 太い（成分で逆: R太・G太・B細） | 26 | 10.59 | 606 | 522 | 0 | 1.1703 |
| 茶／薄黄 | RGB | 15 | 4.00 | 606 | 183 | 0 | 0.6346 | 0.6210 | 0.9787 | 細い（成分で逆: R太・G細・B細） | 50 | 22.41 | 606 | 606 | 365 | 1.1697 |
| 灰 0.5／白 | RGB | 10 | 3.88 | 423 | 194 | 0 | 0.7102 | 0.6840 | 0.9632 | 細い | 6 | 2.69 | 506 | 0 | 0 | 1.0107 |
| 灰 0.5／黒 | RGB | 32 | 17.11 | 606 | 525 | 0 | 0.7101 | 0.8394 | 1.1821 | 太い | 6 | 2.64 | 553 | 0 | 0 | 1.0050 |
| 灰 0.5／薄黄 | RGB | 10 | 3.21 | 532 | 194 | 0 | 0.7104 | 0.6910 | 0.9726 | 細い | 6 | 2.34 | 506 | 0 | 0 | 1.0114 |
| 赤／白 | GB | 40 | 22.45 | 606 | 606 | 277 | 0.6611 | 0.5731 | 0.8669 | 細い | 39 | 18.17 | 606 | 522 | 192 | 1.1078 |
| 赤／黒 | R | 92 | 48.11 | 606 | 606 | 525 | 0.6611 | 0.8498 | 1.2853 | 太い | 39 | 18.17 | 606 | 522 | 192 | 1.1078 |
| 赤／灰 128 | RGB | 30 | 11.16 | 606 | 606 | 0 | 0.6610 | 0.6533 | 0.9884 | 細い（成分で逆: R太・G細・B細） | 20 | 9.09 | 606 | 449 | 0 | 1.1077 |
| 赤／薄黄 | GB | 40 | 19.74 | 606 | 606 | 277 | 0.6610 | 0.5752 | 0.8702 | 細い | 39 | 16.31 | 606 | 522 | 192 | 1.1075 |
| 青／白 | RG | 40 | 22.45 | 606 | 606 | 277 | 0.6611 | 0.5731 | 0.8669 | 細い | 39 | 18.17 | 606 | 522 | 192 | 1.1078 |
| 青／黒 | B | 92 | 48.11 | 606 | 606 | 525 | 0.6611 | 0.8498 | 1.2853 | 太い | 39 | 18.17 | 606 | 522 | 192 | 1.1078 |
| 青／灰 128 | RGB | 30 | 11.16 | 606 | 606 | 0 | 0.6610 | 0.6533 | 0.9884 | 細い（成分で逆: R細・G細・B太） | 20 | 9.09 | 606 | 449 | 0 | 1.1077 |
| 青／薄黄 | RGB | 40 | 16.43 | 606 | 606 | 277 | 0.6615 | 0.6316 | 0.9548 | 細い（成分で逆: R細・G細・B太） | 39 | 13.35 | 606 | 522 | 192 | 1.1086 |

混ぜ終えた色（k=1.0・組は 字／背景）:

| 組 | 成分 | F16 最大 | F16 平均 | F16 >1 | F16 >8 | F16 >32 | 太さ U8 | 太さ F16 | 比 | 向き（F16 は U8 より） | 対照 最大 | 対照 平均 | 対照 >1 | 対照 >8 | 対照 >32 | 対照 比 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 白／黒 | RGB | 29 | 5.90 | 137 | 106 | 0 | 0.7121 | 0.7339 | 1.0306 | 太い | 68 | 34.48 | 320 | 320 | 238 | 0.8101 |
| 白／灰 128 | RGB | 21 | 10.02 | 320 | 238 | 0 | 0.7121 | 0.6332 | 0.8892 | 細い | 34 | 17.26 | 320 | 306 | 67 | 0.8092 |
| 白／薄黄 | B | 12 | 5.98 | 306 | 158 | 0 | 0.7116 | 0.5943 | 0.8351 | 細い | 14 | 6.94 | 320 | 178 | 0 | 0.8088 |
| 黒／白 | RGB | 27 | 7.51 | 213 | 126 | 0 | 0.5984 | 0.5698 | 0.9523 | 細い | 70 | 35.19 | 320 | 320 | 264 | 1.2306 |
| 黒／灰 128 | RGB | 8 | 2.44 | 193 | 0 | 0 | 0.5981 | 0.5866 | 0.9808 | 細い | 35 | 17.64 | 320 | 276 | 67 | 1.2304 |
| 黒／薄黄 | RGB | 27 | 6.78 | 263 | 126 | 0 | 0.5981 | 0.5715 | 0.9555 | 細い | 70 | 32.88 | 320 | 320 | 264 | 1.2310 |
| 茶／白 | RGB | 21 | 5.31 | 320 | 169 | 0 | 0.6195 | 0.6018 | 0.9715 | 細い（成分で逆: R太・G細・B細） | 54 | 24.81 | 320 | 320 | 222 | 1.1780 |
| 茶／黒 | RGB | 19 | 5.41 | 320 | 268 | 0 | 0.6142 | 0.7717 | 1.2565 | 太い | 11 | 3.31 | 320 | 134 | 0 | 1.1718 |
| 茶／灰 128 | RGB | 9 | 2.36 | 320 | 22 | 0 | 0.6201 | 0.6379 | 1.0287 | 太い（成分で逆: R太・G太・B細） | 26 | 10.86 | 320 | 276 | 0 | 1.1788 |
| 茶／薄黄 | RGB | 15 | 4.30 | 320 | 116 | 0 | 0.6195 | 0.6039 | 0.9748 | 細い（成分で逆: R太・G細・B細） | 50 | 22.98 | 320 | 320 | 178 | 1.1783 |
| 灰 0.5／白 | RGB | 10 | 3.81 | 204 | 90 | 0 | 0.6962 | 0.6701 | 0.9626 | 細い | 6 | 2.98 | 275 | 0 | 0 | 1.0126 |
| 灰 0.5／黒 | RGB | 32 | 17.58 | 320 | 294 | 0 | 0.6962 | 0.8296 | 1.1916 | 太い | 6 | 2.87 | 289 | 0 | 0 | 1.0065 |
| 灰 0.5／薄黄 | RGB | 10 | 3.18 | 280 | 90 | 0 | 0.6962 | 0.6772 | 0.9727 | 細い | 6 | 2.60 | 275 | 0 | 0 | 1.0133 |
| 赤／白 | GB | 40 | 23.62 | 320 | 320 | 155 | 0.6464 | 0.5537 | 0.8567 | 細い | 39 | 18.75 | 320 | 276 | 84 | 1.1137 |
| 赤／黒 | R | 92 | 49.36 | 320 | 320 | 294 | 0.6464 | 0.8400 | 1.2995 | 太い | 39 | 18.75 | 320 | 276 | 84 | 1.1137 |
| 赤／灰 128 | RGB | 30 | 11.63 | 320 | 320 | 0 | 0.6462 | 0.6367 | 0.9853 | 細い（成分で逆: R太・G細・B細） | 20 | 9.39 | 320 | 248 | 0 | 1.1138 |
| 赤／薄黄 | GB | 40 | 20.82 | 320 | 320 | 155 | 0.6462 | 0.5558 | 0.8600 | 細い | 39 | 16.82 | 320 | 276 | 84 | 1.1134 |
| 青／白 | RG | 40 | 23.62 | 320 | 320 | 155 | 0.6464 | 0.5537 | 0.8567 | 細い | 39 | 18.75 | 320 | 276 | 84 | 1.1137 |
| 青／黒 | B | 92 | 49.36 | 320 | 320 | 294 | 0.6464 | 0.8400 | 1.2995 | 太い | 39 | 18.75 | 320 | 276 | 84 | 1.1137 |
| 青／灰 128 | RGB | 30 | 11.63 | 320 | 320 | 0 | 0.6462 | 0.6367 | 0.9853 | 細い（成分で逆: R細・G細・B太） | 20 | 9.39 | 320 | 248 | 0 | 1.1138 |
| 青／薄黄 | RGB | 40 | 17.24 | 320 | 320 | 155 | 0.6467 | 0.6143 | 0.9499 | 細い（成分で逆: R細・G細・B太） | 39 | 13.78 | 320 | 276 | 84 | 1.1147 |

- 分かったこと（測った 21 組と 2 通りの k に限る）:
  - 「混ぜ終えた色なら F16 は U8 に近い」は 21 組の全体では成り立たない。成分の最大の差は組によって 8 段（黒／灰 128）から 92 段（赤／黒・青／黒）まで散らばり、どの組も最大は 1 段を越える。32 段を越える画素があるのは 6 組（赤・青の字 × 白・黒・薄黄）で、灰 0.5／黒の最大はちょうど 32 段。
  - 太さの比が 1 の ±5% に入るのは k=1.5 で 12 組（白／黒、黒／白・灰 128・薄黄、茶／白・灰 128・薄黄、灰 0.5／白・薄黄、赤／灰 128、青／灰 128・薄黄）、k=1.0 で 11 組（青／薄黄が 0.9499 で外れるだけ）。残りは ±5% を越える。平均の太さが近い組でも 1 画素の差は残る（白／黒は比 1.03 だが最大 29 段、黒／白は比 0.96 だが最大 27 段。画素によって太くも細くもなり、平均で打ち消し合う）。
  - 向き（平均の太さ）: F16 が太いのは 6 組（k=1.5 の比。白／黒 1.03・茶／黒 1.24・茶／灰 128 1.03・灰 0.5／黒 1.18・赤／黒 1.29・青／黒 1.29）、細いのは残りの 15 組。±5% を越えて太いのは茶・灰 0.5・赤・青の字を黒の背景に置いた 4 組、±5% を越えて細いのは白／灰 128（0.89）・白／薄黄（0.84）・赤／白（0.87）・赤／薄黄（0.87）・青／白（0.87）。向きは k=1.5 と k=1.0 で 21 組すべて同じ。比の差は最大 0.0142、最大の差の段数はどの組も同じ。
  - 成分ごとに向きが逆になる組が 6 つある（茶／白・茶／灰 128・茶／薄黄・赤／灰 128・青／灰 128・青／薄黄）。これらの平均の太さの比は成分の打ち消し合いを含み、1 に近くても色みがずれる（例: 赤／灰 128 は比 0.99 だが、R は 0.66 → 0.78 に太く、G と B は 0.66 → 0.59 に細い）。茶の組は成分の差の小さい所の丸めも含む。
  - §12.3・§12.11 で測った α の向き（白い字で低く、濃い字で高い）は焼いた絵の α の向きで、混ぜ終えた色の向きではない。黒の字は測った 3 つの背景で平均して細い側（比 0.96〜0.99、k=1.0 で 0.95〜0.98）、白の字は黒の背景では太い側（1.03）・灰 128 と薄黄では細い側だった。字の色だけでは向きは決まらず、背景でも変わる。
  - 対照（採らなかった形）は U8 と同じ混ぜ方なので、α の差がそのまま見えに出る。黒の字は 3 組とも比 1.22、白の字は 3 組とも 0.82 で、α の向きのとおり白い字が細く、黒い字が太い。F16 より U8 に近いとも遠いとも一概に言えない。最大の差は 12 組（茶／黒・灰 0.5 の 3 組・赤の 4 組・青の 4 組）で対照の方が小さく、残りの 9 組で F16 の方が小さい（平均の差も同じ分かれ方）。
- 測っていないこと:
  - 実 GPU（字の覆いの補正と丸めが WARP と同じかは分からない）。画面に出た明るさ・目視の太さ・HDR の画面も測っていない（「太さ」は sRGB の値での割合で、目の感じ方の模型ではない）。
  - ここに挙げた 6 色 × 4 背景のほかの色・背景（茶・赤・青のほかの色のある字、濃い色のある背景、絵柄のある背景、半透明の背景）と、3 成分とも同じ 3 組。
  - ほかの書体・太さ・字の大きさ・k・画素の中の位置、影や縁取りの付いた字、色つきの絵文字、`GRAYSCALE` の明示と描画の設定を変えた場合、実物のバルーンの絵と `blend-*`。

## 13. 合成の色空間をゴーストごとに選ぶ形への組み直し（2026-11-29）

- §12.3・§12.11 の測りから、f16 の的にガンマの値を入れて今の見え方を保つ形は文字で破れ（字の覆いの α が最大 70 段ずれる・描画の設定で戻せない）、D2D の決まり（f16＝scRGB の線形の値）にも反すると分かった。
- 開発者の決め: 合成の色空間をゴーストの `descript.txt` の `areka.compose`（`u8` 既定・`f16`）で選ぶ。`u8` は今の 8 ビットの道そのまま（文字を含めバイトで同じ）、`f16` は線形の値で混ぜる拡張の道（文字も f16・字の太さの違いは受け入れる・文字だけ `u8` で焼く案は後の文字の動きで壊れるので採らない）。シェルとバルーンは `areka.colorspace`（`srgb` 既定・`linear`）で絵の素材の色空間を宣言し、読み込みの一番手前で 1 回だけ合成の色空間へ直す。描画面はどちらでも f16 の scRGB。数で与える色はいつも sRGB として受け、`f16` では筆を作る所で線形へ直す（推奨で仮決め）。
- タスク 1.1〜4.2・6.1 の実装（f16 を無条件にし、`srgb` の木でガンマの値を f16 に入れた形）は、tasks.md の 8 で組み直す。
