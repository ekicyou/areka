# 設計: balloon-text-visual-tree

## Overview

**目的**: バルーンの文字の層（`crates/areka-emo-text`）の描き先を、自前のスワップチェーンから wintf の描画の木へ移す。文字の区画は自分の描画面を持ち、行ごとの節（命令の列）を送りの節の下に置く。スクロールは送りの節を整数の物理ピクセルだけ動かすことで表し、区画の描画面の中の写しと露出した帯の描きは wintf（`wintf-visual-damage-redraw`）が行う。

**使い手**: areka の開発者と、後に来るフェード（`balloon-scroll-fade`・`text-reveal-fade`）・切り抜き（`element-clipping-option`）・行の中の絵（`balloon-inline-image`）の spec。文字が描画の木の節になるので、これらの spec は描画の木の働き（不透明度の層・切り抜き・変形）を文字に掛けられる。

**変わること**: `TextSurface` は自前のスワップチェーンと D3D11 の面 2 枚を持つ型から、描画面の持ち主の実体を指す取っ手に変わる。自前の写し（`copy_front_to_back_shifted`）・役割の入れ替え（`flip`）・提示（`present`）・汚れた矩形の計画（`FramePlan`・`derive_dirty_with_overhangs`・`viewbox_draw_plan.rs`）・直描きの見本（`DrawExecutor`）は消える。読み戻しは wintf の入れ物から行い、そのために wintf の `readback.rs` に「積む」口と「待たずに覗く」口を足す。使い手が 0 になった `create_composition_swap_chain` と WUC の供給面の口も消す。

### Goals
- バルーンの文字・印・箱の文字を、描画面の持ち主＋節の形で、今と同じ位置と重なりの順で描く（1.1〜1.9・4.1〜4.6・5.1〜5.5）。
- 行を送るだけのフレームを、どの拡大率でも、横書きと縦書きで、区画の描画面の中の写し＋露出した帯の描きで済ませる（2.1〜2.7）。
- 見え方の答えを「移した後の描画の木で全部描いた画素」に置き、写し・範囲だけの描き直しとのバイトの一致と、字の置き場所の述語を決定論のテストで固める（3.1〜3.8・9.1〜9.8）。
- `dump_balloon` を UI スレッドで待たない形のまま移す（8.1〜8.6）。

### Non-Goals
- 字の並べ方・折り返し・行の送りの量・選択肢の当たりの決め方（今のまま）。
- 固定の層の絵・フェード・切り抜き・行の中の絵（後続の spec）。
- 自動の上げ下げの決まり（wintf の領分）。写しと範囲だけの描き直しの決まりは、Boundary Commitments の 2 つの変更だけを持つ。
- DirectWrite の下回りの差し替え（`emo-text-windows-text`）。

## Boundary Commitments

### This Spec Owns
- 文字の区画・印の面・箱の文字の面の、描画面の持ち主の実体の付け外し（どの実体にどの部品を付けるか）と、その下の送りの節・行の節・矢印の節の同期。差し込み口の実体は emo-present の持ち物で、`Name`・`Visual`（見せる・隠す）・`HitTest` と実体の寿命は emo-present が持つ。文字の層が持つのは、その実体に足す `OwnSurface`・`Arrangement` と子の部分木だけ（今の `VisualGraphics`・`Arrangement` を足す作りと同じ分け方）。
- 行の命令の列の記録（字形・下線・選択肢の飾り・行の中の印を 1 行で 1 本）と、行の範囲（`local_aabb`）の決め方。
- 送りの位置の量子化（`committed`＝整数の物理ピクセル）を、描く位置・選択肢の当たり・箱の字の矩形の共通の値として持つこと。
- 印の当たりと押下の振り分けを、印の描画面の入れ物の α（GPU）から読むこと。
- 固定の層の差し込み点 `FixedOverlaySeam` の意味（区画の描画面の外の置き場）。
- wintf の `readback.rs` の新しい口（`enqueue_surface_read`・`PendingSurfaceRead`）の形と振る舞い。
- wintf の範囲だけの描き直しと写しの決まりの変更（下の「wintf 写しの決まりと描く範囲に依らない宣言」）: `damage.rs` の閉じ方（描く矩形を交わる項で広げる規則）を「答えが描く範囲に依りうる項」だけに掛けることと、写しの候補の中の対の取れない項を写しを捨てる理由にせず写した後に描く範囲へ足すこと。そのための宣言の道として、節の印の部品 `DrawRangeIndependent`（`draw_content.rs` の末尾に足す）・`visual/draw/builder.rs` の問い合わせ・`visual/draw/command.rs` の `DrawItem` の欄・`visual/draw/diff.rs` の `DamageEntry.range_free` の決め。決定論のテスト（`damage_tests.rs`・`diff_tests.rs`・新しい `composite_damage_range_free_tests.rs`）と `visual/draw/README.md` の「計画」「写し」の節の説明の直し。
- 文字の画素を読むテストの足場（wintf の描画の係を回して入れ物から読む形）と、写し・範囲だけ・何もしないの描き方を `wintf::damage` の行で確かめるテスト。
- wintf の `GraphicsCore::new_warp()`（テストの世界を WARP の装置で作る口・本番の装置の選び方は実 GPU のまま変えない）。

### Out of Boundary
- wintf の `composite.rs`・`promotion*.rs` の中身（使うだけ）。`visual/draw/` と `draw_content.rs` は宣言の道の数行（上の Owns）だけを足し、ほかの比べ・範囲・描きの決まりは変えない。同じウェーブの `draw-methods-blend` は `draw_content.rs`・`visual/draw/` を持ち、`diff.rs` の件の欄に写しから外す `DISSOLVE` の印を足す。この spec の宣言は印の部品を末尾に足し、`DrawItem`・`DamageEntry` に欄を 1 つずつ足すだけで、既存の行と相手の印の意味を変えない（`range_free` は相手の印が立つ件で必ず偽）。行の単位で後に着地する側がマージする（設計の承認の後、相手のセッションへ触る行を伝えて確かめる）。
- emo-present の `presenter_hide_contract_tests.rs` の差し込み口の形の写しは取り下げる（9.6・下の「隠す・見せるの檻の移し」）。
- emo-present の `mount.rs`・`lib.rs`・`draw_nodes.rs`・`presenter/`（触らない。差し込み口の実体は emo-present が作り、文字の層はそこへ部品を足し引きするだけ）。
- areka-runtime の `frame/` の 4 ファイル（`connect_balloon_text`・`text_slot_view` の形を保ち、触らない）。
- 先進坑 `crates/pilot/examples/pilot-windows-rs-next/q7-vertical/src/old_side.rs`（別のワークスペース・本線のテストの門の外。今の口 `read_back()` に依るので組み立ては通らなくなるが、追わない）。
- `SurfaceKeyResolver`（`actor.rs` 204 行付近）・`lookahead.rs` と、その解き手の閉包の行（`ghost-alias-file` の持ち場・下の File Structure Plan の「行の単位で共有するファイル」）。

### Allowed Dependencies
- emo-text → wintf の公開の口: `Visual`・`WorldVisual`・`OwnSurface`・`Arrangement`・`VisualDrawContent::new_ex`・`DrawRangeIndependent`・`HitTest`・`AlphaMaskResource`・`surface_alpha_at`・`enqueue_surface_read`・`PendingSurfaceRead`・`GraphicsCore`・`FrameTime`（テストだけ）・`EcsWorld` とその段（テストだけ）。
- emo-text → emo-present: `TextSlotView`（読むだけ・今のまま）。
- areka（本体）・areka-runtime・areka-input → emo-text の公開の口（`TextLayerRuntime::surface`・`marker_surface`・`marker_at_point`）。
- 依存のクレートは足さない（`windows` の機能も増やさない。wintf はもう D3D11 と D2D の機能を持つ）。
- 依存の向き: wintf ← emo-present ← emo-text ← areka-runtime・areka-input ← areka。逆の向きの import は作らない。

### Revalidation Triggers
- `TextLayerRuntime::surface`・`marker_surface`・`marker_at_point` の形（引数に `&World` が入る）→ areka・areka-runtime・areka-input のテストと `dump_balloon`。
- 区画の描画面の持ち主の実体（差し込み口の実体そのもの）と、その下の木の形（送りの節 1 つ＋行の節）→ フェード・切り抜き・行の中の絵の spec が文字に部品を掛ける場所。
- `readback.rs` の新しい口の形 → `compose-f16-precision`（入れ物の画素の形が変わると読み戻しの写し先の形も変わる）。
- 行の節の補間（`NEAREST_NEIGHBOR`）・行の範囲の決め方・行の節の宣言の決め（絵を変形して描く命令を含む行は宣言しない）→ `balloon-inline-image`（行の中の絵を持つ行は閉じる側に回る）。
- 宣言の根拠（測りの関門 4）は 1:1 で置いた行だけを測っている。行の節か祖先に恒等でない変換が入る（element ごとの行列の変換・行の節の拡大の動き）と、その行は `range_free` が偽になって閉じる側に回る（答えは正しいまま・描き直しが広がる）。変換の下でも閉じずに済ませるなら、変換の下の再生を測り直す。
- `draw-methods-blend` の `DISSOLVE` の印、ほかの写しから外す wintf の印の足し引き → `diff.rs` の `range_free` の決め（印が立つ件は偽）と `diff_tests.rs`。
- wintf の写しの条件・閉じ方・自動の上げ下げの決まりの変更 → この spec の 2.2・2.8・3.2・3.3・3.8・9.7 のテスト。

## Architecture

### Existing Architecture Analysis
- 文字・印・箱の文字の 3 つの面は、どれも `surface.rs` の `TextSurface`（`create_composition_swap_chain`＋WUC の供給面＋D3D11 の面 2 枚）の上に立つ。描きの計画は `ScrollPlanner`（`FramePlan`）と `ViewboxExecutor::render_styled`（写し → 汚れた矩形ごとに描く → `flip` → `present`）。
- バルーンの窓の子の並び（先頭ほど手前）は `[印の面（出ていれば）, emo-text-layer-slot, emo-surface]`。差し込み口は emo-present が作る `Name`＋`Visual`＋`HitTest` だけの実体で、文字の層が `VisualGraphics`（自前の供給面）と物理ピクセルの `Arrangement` を足している。
- 差し込み口は `WorldVisual` を持たないので、wintf の規則（`wants_own_surface`）ではもう描画面の持ち主の側にある。今は文字の層の `VisualGraphics` がその描画面を使わせていない。
- 文字の層は wintf の `World` の中で、`Update` の `frame_system` から `present_frame` として回る。同じ巡の `PostLayout`・`PreRenderSurface`・`RenderSurface` が後に回るので、`present_frame` の中で節を替えれば同じフレームの合成に出る。
- 今のテストは素の `World::new()` で、wintf の描画の係を回さない。

### Architecture Pattern & Boundary Map

採る形: **差し込み口そのものを文字の区画の描画面の持ち主にし、その下に送りの節を 1 つ、送りの節の下に行の節を置く**（research.md の案 A＋形 2）。印の面と箱の文字の面は、窓の直接の子の描画面の持ち主として今の位置に置く。

```mermaid
graph TD
    W[バルーンの窓 Window]
    W --> M[emo-text-marker-surface 印の描画面の持ち主<br/>OwnSurface 物理px HitTest surface_alpha]
    W --> S[emo-text-layer-slot 文字の区画の描画面の持ち主<br/>OwnSurface 物理px HitTest bounds]
    W --> E[emo-surface 枠の描画面の持ち主]
    E --> G[emo-surface-group VisualGroup]
    M --> A1[矢印の節 VisualDrawContent]
    S --> R[送りの節 WorldVisual offset は block_axis_vector committed]
    R --> L1[行の節 0 VisualDrawContent NEAREST]
    R --> L2[行の節 1]
    R --> L3[行の節 n]
    SW[シェルの窓 Window] --> B[emo-text-box-surface 箱の文字の描画面の持ち主<br/>OwnSurface 物理px HitTest alpha_mask]
    B --> BR[送りの節]
    BR --> BL[行の節]
```

**決めたこと**
- **区画の置き場（仮定 2）**: 差し込み口（`emo-surface` の兄弟・窓の直下）を、そのまま区画の描画面の持ち主にする（`OwnSurface` を足す）。理由: ⑴ 当たりと押下の泡立ちの道（区画の矩形で当たり、窓が受ける）が今と同じ実体のまま変わらない（1.8）、⑵ `emo-surface` の `Arrangement` は拡大 k を持つので、その子に置くと物理ピクセルで描くために 1/k の打ち消しが要る（1.3）、⑶ 箱の文字の面（シェルの窓の子）・印の面（窓の子）と同じ「窓の直接の子の描画面の持ち主」の形にそろう、⑷ 重なりの順を決める `marker_child_index`・`box_child_index` がそのまま使える（1.6・5.1）。brief の推す「描画面の持ち主の直下」は採らない。
- **送りの置き方（形 2）**: 区画の持ち主の `Arrangement` は物理ピクセル・拡大 1 のまま。行の命令の列は記録の中で `scale(k)` を掛け、台詞の座標（送りを含まない真の位置）で描く。送りは送りの節の `Arrangement.offset` を整数の物理ピクセルの `block_axis_vector(mode, committed)`（横書き＝(0, committed)・縦書き＝(committed, 0)。`committed` は `block_offset × k` を丸めた値で、横書きで送ると負）に置くことだけで表す。行の節の `offset` は (0, 0) のまま動かさない。これで送りの差はどの拡大率でも整数になり（2.1・2.2）、行の節の版は中身が変わったときだけ上がる（写しの対が取れる）。端数は命令の列の中に閉じるので、行列の積の丸めで差が整数から外れない。
- **行の節の補間**: `D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR`。にじみの余白が 0 になる（LINEAR だと `ceil(2×k)` の余白が足される）。測りの関門 1 で、再生した画素が字・行の矩形の述語を満たし、範囲だけの描き直しと全部の描きがバイトで一致した（WARP・実 GPU・4 つの拡大率・両方の書き方・色つきの字・行の中の印の丸と絵）。行の中の印の絵は、行の絵（下の「行の絵」）の中で今と同じ `LINEAR` で描く。
- **行の範囲**: 行の節の `local_aabb` は「行の字の箱 ∪ 測ったインクのはみ出し（`GetOverhangMetrics`・下線の線・選択肢の帯の広げ）」を `×k` して外向きに整数の物理ピクセルへ丸めた矩形。守りの余白 `DIRTY_GUARD_IMG_PX` は足さず、行の帯の切り抜きも持たせない（余白なし）。字の墨は切らない。範囲は隣の行と重なりうる（emo2 横書きは全部の隣どうしが 7〜13 px 重なる・測りの関門 1）。重なっても写しが効くのは、行の節が「描く範囲に依らない」を宣言し、wintf が宣言した件を閉じ方の鎖に入れないから（下の「wintf 写しの決まりと描く範囲に依らない宣言」）。範囲の外へ墨が出れば wintf の範囲だけの描き直しで欠け、3.3 のバイトの一致のテストが赤になる＝足りなさは黙らない。
- **行の節の宣言**: 行の命令の列は行の絵を 1:1 で置く 1 つの命令だけになる（下の「行の絵」）。宣言の真偽は行の絵に焼く中身で決める: 中身が「字形の走り（輪郭の字と、絵の形を持たない色つきの字）と塗り（ホバーの帯・下線）と既定の丸の印の絵（1:1 の置き）」だけなら、行の節に `DrawRangeIndependent` を付ける。絵を描く命令（行の中の印の絵・`LINEAR` を `scale(k)` の下で描く）を含む行と、行の字形の走りの書体の顔が絵の形の字形（PNG・JPEG・TIFF・α 掛けの BGRA）を持つ行には付けない（絵を変形して描く件の答えは描く範囲で変わりうると wintf が測っている）。付けない行は今どおり丸ごと描く単位になる。既定の丸の印は、端数の位相ごとに焼いた丸の絵を整数の物理ピクセルの位置へ 1:1 で置く（下の「既定の丸の印の絵」）。1:1 の置きは絵を変形して描く件に当たらないので、丸の印の行も宣言を付ける。
- **既定の丸の印の絵**: 丸の中心を物理ピクセル（台詞の座標 ×k・送りを含まない）で求め、整数の部分と端数の位相（x・y の端数そのもの・刻まない）に分ける。拡大率 k と端数の位相（と丸の半径・色）を鍵に、その端数を中に含めて丸を焼いた小さな絵（`FillEllipse`・恒等の変換）を 1 枚作って覚え、同じ鍵では作り直さない。行の命令の列の中では、変換を恒等に戻して絵を整数の物理ピクセルの矩形へ `NEAREST_NEIGHBOR` で置き、`scale(k)` へ戻す。送りは整数なので、どの送りの位置でも丸の画素は同じになり、写した丸と全部描いた丸がバイトで一致する（塗りの形の丸は、送りの量を足した装置の座標で縁の被りが 1 段変わる・測りの関門 4）。
- **行の絵**: 字の行の中身は、丸の印の絵と同じ決まりで行ごとの絵に焼く。絵の寸は行の範囲（整数の物理ピクセル）で、`scale(k)` に範囲の左上の整数の平行移動を足した変換の下で、ホバーの塗り → 字 → 下線 → 印の順に GPU（D2D）で焼く。範囲の左上は整数なので、字の位相は行の原点 ×k の物理ピクセルの端数そのまま（刻まない）で、見た目は絵に焼かずに描いた字と同じ位相になる。行の命令の列の中では、変換を恒等に戻して行の絵を範囲の矩形へ `NEAREST_NEIGHBOR` で 1:1 に置く。D2D の字の描き（既定の `D2D1_DRAW_TEXT_OPTIONS`・基線の寄せ）は整数の平行移動の下でも画素が同じだけずれるとは限らない（StayseeBalloon 縦書き k=1.25 で、送りの位置 105 の答えを 18 写した画素と 123 で描いた画素が 1 列の字で 1 px 違う）ので、送りの位置に依らない画素を絵で作る。行の範囲が装置の絵の最大の寸（`GetMaximumBitmapSize`）をどちらかの辺で越える行は、範囲を最大の寸以下の整数の物理ピクセルの区切りへ重ならずに隙間なく分け、区切りごとに同じ変換（`scale(k)` に区切りの左上の整数の平行移動・同じ位相）で焼いて、どの絵も同じ命令の列の中で区切りの矩形へ 1:1 に置く（区切りの絵を作れなければ `error!` と `Err`）。行の絵は行の記録ごとに焼き、覚えて使い回さない（行の鍵が同じ間は命令の列ごと残る）。範囲の外の墨は絵で切れる（範囲の外の墨は今も wintf の範囲だけの描き直しで欠けるので、3.3 のテストが赤になって見つかることは変わらない）。宣言の決まりは焼く中身で今のまま決める。element ごとの行列の変換などで行の節か祖先に恒等でない変換が入った行は、今どおり閉じる側に回る（字の平行移動だけを特別に扱う道は作らない）。
- **1 行 1 節**: 下線・選択肢の帯・選択肢の印・行の中の印は、その行の節の命令の列に含める。行の版は「行の記録の鍵」（字・書式・下線・飾り・ホバー・行の中の印・k・行の原点）が変わったときだけ上げる。
- **行の節の集まり**: 行の範囲が区画の描画面と交わる行だけに節を置き、交わらなくなった行の節は消す。範囲の判定は `local_aabb` と同じ矩形で行う（wintf の「消える項は写した後に描画面の外・入る項は写す前に描画面の外」の条件と同じ物差しになる）。子の並びは行の番号の順で、入る行の節は自分より番号の大きい最初の節の前へ挿す（送りを戻して上・縦書きは右から入る行も、全部の描きと同じ重なりの順になる。対の取れた項の順は崩れない）。
- **自動の上げ下げ（仮定 9）**: 行の節も送りの節も wintf の普通の節として上がり・戻る。止める仕組みは足さない。読み戻しは上がった子孫を重ねて読む（`enqueue_surface_read`）。
- **書き込みは差があるときだけ**: 送りの節の `Arrangement`・行の節の `VisualDrawContent`・区画の持ち主の `Arrangement` は、値が変わるときだけ書く（bevy の変化の印を立てない）。これで中身が変わらないフレームは wintf がその描画面を回らず（2.4）、位置だけの変化は描画面を汚さない（1.5）。

**Steering の守り**: 描画と当たりの絵は GPU（D2D）のまま（CPU で絵から焼くマスクを印から外す）。1 フレーム遅らせる道を作らない（節の替えは同じ `present_frame` の中）。失敗は `error!`＋`Err`。1 ファイル 1,000 行。依存を足さない。

### Technology Stack

| 層 | 選び / 版 | この spec での役 | 備考 |
|---|---|---|---|
| 描画の木 | wintf（木の中）`VisualDrawContent`・`OwnSurface`・`WorldVisual` | 区画・印・箱の描画面の持ち主と節 | 使うだけ |
| 合成・読み戻し | wintf `readback.rs`（口を足す）・`composite.rs`（使うだけ） | 待たない読み戻し・上がった子孫の重ね | `pub(crate)` の `copy_to`・`create_bitmap` を使う |
| 描く API | Direct2D 命令の列（`ID2D1CommandList`）・DirectWrite | 1 行 1 本の記録 | 文字の層の専用の DC で記録（共有の DC に触らない） |
| GPU の写し | D3D11 の STAGING の面＋`Map(READ, DO_NOT_WAIT)` | 待たずに覗く | 今の `PendingReadBack` と同じ道を wintf へ移す |
| テスト | `log-capture-kit`（既存の dev-deps）・dola `test-support`（既存） | `wintf::damage` の行の捕まえ・時刻の差し込み | 新しい依存は 0 |

## File Structure Plan

### Directory Structure
```
crates/wintf/src/
├── ecs/graphics/readback.rs              # 足す: enqueue_surface_read・PendingSurfaceRead（積む・待たずに覗く・待つ）
├── ecs/graphics/readback_pending_tests.rs  # 新: 上の口の WARP のテスト（readback.rs から #[cfg(test)] #[path] で宣言）
├── ecs/graphics/damage.rs                # 変える: 閉じ方を依りうる項（まとめ・range_free でない件）だけに掛ける・写しの候補の対の取れない項を写した後に描く範囲へ足す
├── ecs/graphics/damage_tests.rs          # 足す: 重なる range_free の件の送りは partial・依りうる件は今どおり閉じる・対の取れない項の範囲の足し・写しを落とす回と full の回
├── ecs/graphics/composite_damage_range_free_tests.rs  # 新: 宣言した字形の件を途中で切って描いた答え＝全部描いた答え（WARP・バイト）。composite_damage_tests.rs（992 行）の兄弟
├── ecs/graphics/visual/draw_content.rs   # 末尾に足す: 印の部品 DrawRangeIndependent（既存の行は変えない・draw-methods-blend と行の単位で分け合う）
├── ecs/graphics/visual/draw/builder.rs   # 変える: 節の問い合わせに Has<DrawRangeIndependent> を足し DrawItem へ渡す
├── ecs/graphics/visual/draw/command.rs   # 変える: DrawItem に range_independent の欄を足す
├── ecs/graphics/visual/draw/diff.rs      # 変える: DamageEntry に range_free の欄を足し、件の項を作る所で決める（draw-methods-blend の DISSOLVE の印と行の単位で分け合う）
├── ecs/graphics/visual/draw/diff_tests.rs  # 足す: range_free の決め（印・1:1・unbounded・縮める HQC・DISSOLVE の印）
├── ecs/graphics/visual/draw/README.md    # 「計画」「写し」の節の説明を直す（draw-methods-blend と行の単位で分け合う・後着がマージ）
├── com/dxgi.rs                           # 消す（create_composition_swap_chain とそのテストだけのファイル）
├── com/mod.rs                            # `pub mod dxgi;` の 1 行を消す（dxgi.rs を消す帰結）
└── com/wuc.rs                            # create_composition_surface_for_swap_chain とそのテストを消す（create_graphics_device は残す）

crates/areka-emo-text/src/
├── surface.rs                  # 書き直す: TextSurface＝区画の描画面の持ち主の取っ手・FixedOverlaySeam・PendingReadBack の包み
├── surface_window_child.rs     # 書き直す: 箱の文字の描画面の持ち主（シェルの窓の子）の付け外し・HitMaskCache（今のまま）
├── viewbox_draw_nodes.rs       # 新: LineNodes＝送りの節と行の節の同期（差があるときだけ書く・宣言の印の付け外し）
├── viewbox_draw_nodes_tests.rs # 新: 同期の決定論のテスト（節の数・版・送りの節の位置・書かない回）
├── viewbox_draw.rs             # 変える: ViewboxExecutor から的の絵（targets）を外し、record_line（1 行を命令の列へ記録）を足す
├── viewbox_draw_render.rs      # 書き直す: render_styled＝行の集まりを決め、変わった行だけ記録し、LineNodes へ渡す
├── viewbox.rs                  # 減らす: ScrollPlanner は位置の量子化（ScrollState・resolve_position・commit）だけ。FramePlan・DirtyRect・守りの余白を消す
├── viewbox_diff.rs             # 減らす: 行の範囲（resident_ink_rect 系）と行の集まりの判定だけ残す。汚れた矩形の導出を消す
├── viewbox_draw_plan.rs        # 消す（縮退の判定）
├── draw.rs                     # 減らす: DrawExecutor・create_d2d_target_bitmap を消す
├── marker_surface.rs           # 書き直す: 印の描画面の持ち主＋矢印の節・当たりは入れ物の α
├── actor.rs                    # 変える: ActorRender の欄・surface() の戻り・DrawStats の意味（行の記録の回数）
├── actor_present.rs            # 変える: 付け・描き・当たりの写しの流れ（present() と flip を外す）
├── actor_scroll.rs             # 変える: marker_at_point(&World, …)・marker_surface の戻りを &MarkerSurface に
├── actor_box.rs                # 変える（要れば）: 子の位置の読み先を新しい取っ手の owner() へ
├── lib.rs                      # 一覧（PURE_SOURCES・SOURCES_OUTSIDE_THE_PURE_SCAN）を足し引きに合わせる
├── actor_test_support.rs       # 変える: wintf の段を回す足場（render_frame）・入れ物からの read_back・damage の行の捕まえ
├── viewbox_draw_test_support.rs# 変える: Rig を同じ足場へ（区画の持ち主を作って行の節を描く）
└── *_tests.rs（画素を読む約 20 本） # 変える: 読み先を入れ物へ。陳腐化は 9.6 の手順で取り下げ。`viewbox_draw_decoration_tests.rs`（966 行）は付け替えで 1,000 行を越えるなら目的ごとに分ける

crates/areka-emo-text/tests/
├── support/mod.rs              # 変える: make_world_with_gpu を EcsWorld の足場へ・read_back を入れ物から
├── visual_tree_scroll_test.rs  # 新: 写し・露出した帯・何もしない・範囲だけ（2.2〜2.6・9.3）を emo2 と StayseeBalloon の見本・4 つの拡大率・両方の書き方で
├── visual_tree_answer_test.rs  # 新: 写し・範囲だけ＝全部描いた答え（3.2・3.3・9.2）と上げ下げの両方の相（3.8・9.7）
├── visual_tree_surface_test.rs # 新: 実 GPU で WUC の木へ出ること（9.4）
└── 画素を読む既存の 7 本        # 変える: 読み先を入れ物へ

crates/areka-emo-text/examples/emo-text-layer/drive.rs  # 変える: 判定の読み戻しを read_back(world) へ
crates/areka-emo-text/Cargo.toml                        # 変える: 28〜29 行の供給面の説明の文だけ（依存は変えない）
```

### Modified Files（emo-text の外）
- `crates/areka/src/mcp/dump_balloon.rs` — 文字と印の読み出しを `begin_read_back(world)`（wintf の積む口）へ。入口の答え・重ね合わせ・PNG・別のスレッドは今のまま。
- `crates/areka/src/mcp/dump_balloon_gpu_tests.rs`・`crates/areka/src/runtime_tests/spine_talk_close_tests.rs`・`crates/areka-runtime/src/same_script_test_support.rs` — `read_back(world)` の形へ（読む前に wintf の段を回す）。
- `crates/areka-input/src/balloon_pressed.rs`・`crates/areka-input/src/shell_box_handler.rs` — `marker_at_point` に `&World` を渡す。
- `crates/areka-input/src/balloon_pressed_tests.rs` — 印の窓の子を `marker_surface(..).owner()` で引く。
- `crates/areka/src/runtime_tests/frame_shell_box_arrow_tests.rs` — `marker_at_point` に `&World` を渡す。
- `crates/areka-emo-present/src/presenter_hide_contract_tests.rs` — 差し込み口へ `VisualGraphics` を挿す形の写しを取り下げる（9.6・理由: 依存の向きで emo-text を使えず形を写していたので、移した後は古い形を緑のまま固める）。同じ主張は emo-text の `visual_tree_surface_test.rs` ではなく決定論の `tests/attach_wiring_test.rs` へ、本物の `TextSurface::attach`＋mount の `set_visible(false)` で「区画の部分木ごと隠れて当たらない」として移す。
- `crates/areka/src/runtime_tests/frame_visibility_integration_tests.rs` — 383 行付近の説明の文を新しい形（`OwnSurface`＋送りの節）に合わせる（振る舞いは変えない）。
- `crates/pilot/examples/pilot-windows-rs-next/q7-vertical/src/old_side.rs` — 追わない。別のワークスペースで本線のテストの門の外にあり、`two-tunnel.md` が実行例の腐りの検出を先送りにしているので、今の口 `read_back()` に依る組み立ては通らなくなったまま残す。

### 行の単位で共有するファイル（`ghost-alias-file` と同じウェーブ）
- `crates/areka-emo-text/src/actor.rs`・`src/actor_test_support.rs`・`src/actor_box_tests.rs`・`tests/box_attach_test.rs` は、`ghost-alias-file` が `SurfaceKeyResolver`（`actor.rs` 204 行付近）とその解き手の閉包の行（`actor_test_support.rs` 384 行付近・`actor_box_tests.rs` 65 行付近・`box_attach_test.rs` 94 行付近）を変える。この spec はそれらの型・行・ファイルを動かさず・名前を替えず・消さず・分けない。描きと付けに関わるほかの行だけを変える。後に着地する側が行の単位でマージする。
- `src/lookahead.rs`・`src/actor_lookahead_shapes_tests.rs`・`src/lookahead_tests.rs`・`tests/shell_balloon_fixture_test.rs` の解き手の閉包の行は触らない。

### 消える・取り下げるテストの見込み（9.6）
- `surface.rs` の中のテスト（写しの往復・`flip`・`present`・`fixed_overlay_seam_does_not_alter_readback` ほか）・`draw_oracle_tests.rs`・`viewbox_dirty_tests.rs`・`viewbox_draw_oracle_regression_tests.rs`・`viewbox_draw_live_diff_tests.rs`・`viewbox_draw_scroll_retain_tests.rs` と、`viewbox_plan_commit_tests.rs` のうち汚れた矩形の導出を固める部分・wintf の `create_composition_swap_chain_from_core`・`create_composition_surface_for_swap_chain_roundtrip`。
- 取り下げはファイルごとに理由（どの作りだけを固めていたか）と、同じ振る舞いを固める新しいテストの名前を、タスクの記録に残す。画素や描き方の量を固めていた所は 9.1〜9.3 の新しいテストへ移し、述語は緩めない。

## System Flows

### 1 フレームの流れ（普通のバルーン）

```mermaid
sequenceDiagram
    participant F as frame_system Update
    participant P as present_frame
    participant X as render_styled
    participant N as LineNodes
    participant WT as wintf PostLayout PreRenderSurface RenderSurface
    F->>P: run_text_phase
    P->>P: 装置の替わりを見る 替わっていれば節を捨てる
    P->>P: 付けていなければ差し込み口に OwnSurface と物理px の Arrangement 送りの節を付ける
    P->>X: 台詞と窓と書式
    X->>X: committed を決める 行の集まりと範囲を決める
    X->>X: 鍵の変わった行だけ命令の列へ記録
    X->>N: 行の鍵と範囲と命令の列 committed
    N->>N: 差があるときだけ送りの節の offset 行の節の中身を書く 節を足す 消す
    P->>P: 当たりの写し 選択肢の行 箱の字の矩形 を同じ committed で作る
    P->>P: 印の節を同期 HitTest を切り替え
    F-->>WT: 同じ巡で回る
    WT->>WT: 比べ 写し 露出した帯だけ描く wintf damage の行
```

- 送りだけのフレームは、行の鍵がどれも変わらず送りの節の `offset` だけが変わる。wintf の計画は区画の描画面の全面を写しの候補にし、対の取れた行がどれも同じ整数の差で動いたので写し、露出した帯だけを描く（2.2）。帯は宣言した行を帯の矩形で切って描くので、行どうしが重なっても帯は隣の行へ広がらない。
- 中身が何も変わらないフレームは、どの部品も書かない。wintf はその描画面を回らず、行が出ない（2.4）。
- 字が足されただけのフレームは、最後の行の鍵だけが変わる。その行の範囲だけが描き直される（2.5）。
- タイプライターの送りの回（新しい行の最初の字が出て送る回）は、送りの節の offset が変わり、入る行の節が足される。足された行は写しを捨てる理由にならず、その今の範囲が写した後に描く範囲へ足される（`mode=partial`・`shift_area > 0`）。
- 送りと同じフレームで既存の行が変わる（文節の折り返しで前の行の語が次の行へ移る・ホイールの送りでホバーが別の選択肢の行へ移る）フレームは、送りの節の offset と変わった行の鍵が同時に変わる。広げた wintf の決まりで、区画の描画面は写した後に露出した帯と変わった行の前と今の範囲だけを描く（2.8・`mode=partial`・`shift_area > 0`）。帯の広げが全面に届くときだけ今どおり `full`（記録に `reason` が残る）。

### 読み戻し（`dump_balloon`）

```mermaid
sequenceDiagram
    participant D as dump_balloon UI スレッド
    participant R as wintf readback
    participant G as GPU
    participant T as mcp-encode スレッド
    D->>R: enqueue_surface_read 区画の持ち主
    R->>G: 入れ物と上がった子孫を 1 枚の的へ描く 的から STAGING へ写す Flush
    R-->>D: PendingSurfaceRead
    D->>R: enqueue_surface_read 印の持ち主
    loop 後のフレームごと
        D->>R: try_finish
        R->>G: Map READ DO_NOT_WAIT
        R-->>D: まだ なら None
    end
    D->>T: 背景 文字 印 の画素
    T->>T: 重ね合わせ PNG base64
```

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 字形・下線・飾りを区画の持ち主の下の項として描く | TextSurface・LineNodes・LineRecorder | `TextSurface::attach`・`LineNodes::sync`・`record_line` | 1 フレーム |
| 1.2 | 区画の描画面は文字の項だけ | TextSurface・LineNodes | 差し込み口に命令の列を置かない・子は送りの節だけ | — |
| 1.3 | まとめの外・物理ピクセル | TextSurface | 物理 px の `Arrangement`（拡大 1）・記録の中の `scale(k)` | — |
| 1.4 | 自前のスワップチェーン・D3D11 の面を作らない | TextSurface・MarkerSurface・BoxSurface | `create` と供給面の口を消す | — |
| 1.5 | 位置だけの変化で描き直さない | TextSurface | `set_offset`（差があるときだけ書く・寸は変えない） | — |
| 1.6 | 枠より手前・印より奥 | TextSurface・MarkerSurface | 差し込み口の位置のまま・`marker_child_index` | — |
| 1.7 | 隠すと見せず当たらない | TextSurface（mount の `set_visible` に従う）・LineNodes | 行と送りの節は `HitTest::none()` | — |
| 1.8 | 区画の矩形で当たり窓が受ける | TextSurface | 差し込み口の `HitTest`（mount が持つ）を変えない | — |
| 1.9 | 同じフレームの合成に出す | ActorPresent・LineNodes | `present_frame` の中で節を替える | 1 フレーム |
| 2.1 | 送りは整数の物理 px | ScrollPlanner | `resolve_position`（`committed`） | — |
| 2.2 | 送りだけは写し＋露出した帯 | LineNodes・LineRecorder・wintf 写しの決まり | 送りの節の整数の `offset`・行の節の NEAREST・範囲の決め・`DrawRangeIndependent`・閉じ方 | 1 フレーム |
| 2.3 | 写しが捨てられたら欠陥・条件の外は記録に残る | LineNodes・テスト | wintf の `mode`・`reason` | — |
| 2.4 | 変化なしは何も描かない | LineNodes・TextSurface | 差があるときだけ書く | 1 フレーム |
| 2.5 | 字が足されただけは範囲だけ | LineRecorder・LineNodes | 行の記録の鍵 | 1 フレーム |
| 2.6 | 縦書きと横書き | ScrollPlanner・LineNodes | 送りの軸（横書き＝縦・縦書き＝横） | — |
| 2.7 | 自前の写し・入れ替え・計画を持たない | ScrollPlanner・ViewboxExecutor | `FramePlan`・`copy_front_to_back_shifted`・`flip`・`viewbox_draw_plan.rs` を消す | — |
| 2.8 | 送りと行の変化が重なっても写し＋変わった行の範囲だけ | wintf 写しの決まり・LineNodes | `damage.rs` の全面の候補の対の取れない項の範囲の足し・行の記録の鍵 | 1 フレーム |
| 3.1 | 答えは移した後の全部描いた画素 | テストの足場 | 新しく付けた区画の最初の合成（`Full(first)`）を答えにする | — |
| 3.2 | スクロールの後＝全部描いた答え | テスト | `visual_tree_answer_test.rs` | — |
| 3.3 | 範囲だけの後＝全部描いた答え | テスト | 同上 | — |
| 3.4 | 墨は字・行の矩形に収まる・数が合う | テスト | 既存の述語を入れ物の読み戻しへ | — |
| 3.5 | 整数と整数でない拡大率 | テスト | 1.0・1.25・1.5・2.0 | — |
| 3.6 | 満たさなければ欠陥 | テスト | 答えと述語を緩めない | — |
| 3.7 | 今の描き方を見本に残さない | draw.rs | `DrawExecutor` を消す | — |
| 3.8 | 上げ下げの相ごとに一致 | テスト・readback | `enqueue_surface_read` が上がった子孫を重ねる・時刻の差し込み | 読み戻し |
| 4.1 | 印を描画の木で文字より手前に同じ位置・補間で | MarkerSurface | 印の持ち主＋矢印の節（記録の中で LINEAR） | — |
| 4.2 | 印を区画の描画面に描かない | MarkerSurface | 別の持ち主 | — |
| 4.3 | 入れ物の α ≥ 0.5 だけ当たり | MarkerSurface | `HitTest::surface_alpha()` | — |
| 4.4 | 矢印が無ければ何も当たらない | MarkerSurface | `HitTest::none()`・矢印の節を外す | — |
| 4.5 | 押下を窓へ・種類は点と入れ物の α から | MarkerSurface・actor_scroll | `marker_at_point(&World, …)`・`surface_alpha_at` | — |
| 4.6 | 矢印の出入りを同じフレームに | MarkerSurface | `present_markers` の中で節を替える | 1 フレーム |
| 5.1 | 箱の文字をシェルの窓の下に今の順で | BoxSurface | `box_child_index` | — |
| 5.2 | 箱の当たりは字の矩形の集まり・装着時は 0 個 | BoxSurface | `HitTest::alpha_mask()`・`HitMaskCache` | — |
| 5.3 | 矩形が変われば同じフレームで合わせる | BoxSurface | `set_hit_cells`（同じなら作り直さない） | — |
| 5.4 | 片付けで箱の節と描画面だけを外す | BoxSurface | `despawn_window_child`（部分木ごと） | — |
| 5.5 | 箱も 2 と 3 を満たす | BoxSurface・LineNodes | 区画と同じ送りの節＋行の節 | — |
| 6.1 | 固定の層は区画の描画面の外 | FixedOverlaySeam | 置き場の決め（窓の子・区画の持ち主の直前） | — |
| 6.2 | 固定の層は絵を描かない | FixedOverlaySeam | 型だけ | — |
| 7.1 | 寸・拡大率の変化は同じフレームで全部 | TextSurface・LineRecorder | 寸の書き換え・鍵に k | — |
| 7.2 | 上限を越えたら error! で作らない | ActorPresent・MarkerSurface | `over_surface_limit`・試みの鍵 | — |
| 7.3 | 装置の作り直しで全部描き直す | ActorPresent | `drop_renders_after_device_change` が節を捨て、同じ回に付け直す | — |
| 7.4 | 片付けで節と描画面を外し付け直しで順を戻す | TextSurface・BoxSurface | `release`・`despawn_window_child` | — |
| 7.5 | 作る段の失敗は error!＋Err・ほかを止めない・次で試す | LineRecorder・LineNodes・ActorPresent | `TextLayerError`・鍵の忘れ | — |
| 7.6 | 記録の無い縮退を作らない | LineNodes | 縮退は wintf の `wintf::damage` の行にだけ在る | — |
| 8.1 | dump_balloon は枠・文字・矢印を 1 枚に・箱は読まない | dump_balloon | 今のまま | 読み戻し |
| 8.2 | 文字と矢印の画素＝入れ物（上がった子孫込み） | readback・TextSurface・MarkerSurface | `enqueue_surface_read` | 読み戻し |
| 8.3 | UI スレッドを待たせない | readback・dump_balloon | `try_finish`（DO_NOT_WAIT） | 読み戻し |
| 8.4 | 入口の答えを保つ | dump_balloon | 今の判定のまま | — |
| 8.5 | テストの読み先を入れ物へ・緩めない | テストの足場 | `read_back(world)`・`render_frame` | — |
| 8.6 | 例を動かす | drive.rs | `read_back(world)` | — |
| 9.1 | 置き場所の述語を両方の書き方・4 つの拡大率で | テスト | 既存の述語を新しい足場で | — |
| 9.2 | バイトの一致を同じ装置で | テスト | `visual_tree_answer_test.rs` | — |
| 9.3 | 描き方を damage の行で | テスト | `visual_tree_scroll_test.rs`・`damage_row` | — |
| 9.4 | WUC の木へ出ることを実 GPU で | テスト | `visual_tree_surface_test.rs` | — |
| 9.5 | 隠す・見せる・当たり・押下を決定論で | テスト | 既存のテストを新しい取っ手へ・`balloon_pressed_tests.rs` | — |
| 9.6 | 陳腐化はファイルごとに理由を記して取り下げ | テスト | 上の「消える・取り下げるテストの見込み」 | — |
| 9.7 | 時刻を差し込んで上げ下げの両方の相で | テスト | `FrameTime` の差し込み | — |
| 9.8 | emo2 の実機で写しの行を残す | 実機の確かめ | `RUST_LOG=wintf::damage=debug` | — |
| 10.1 | 1 ファイル 1,000 行以下 | 全部 | 足すより分ける・新しいテストのファイルは目的ごと | — |
| 10.2 | 依存を足さない | 全部 | — | — |
| 10.3 | 結線の入口と wintf の禁じた所を変えない | 全部 | `frame/` に触らない・`visual/draw/`・`draw_content.rs` は宣言の道の数行だけ | — |
| 10.4 | 供給面の口を消し f16 の brief へ申し送る | wintf com・申し送り | `com/dxgi.rs`・`com/wuc.rs` | — |


## Components and Interfaces

| 部品 | 層 | 役 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| TextSurface | emo-text 描き先 | 区画の描画面の持ち主の取っ手（付け外し・位置・寸・読み戻し） | 1.1〜1.8・6・7.1・7.4・8.2・8.5 | wintf 描画の木（P0） | Service・State |
| LineNodes | emo-text 描き先 | 送りの節と行の節の同期・宣言の印の付け外し | 1.1・1.9・2.2〜2.5・5.5・7.5・7.6 | wintf `VisualDrawContent`・`DrawRangeIndependent`（P0） | Service・State |
| LineRecorder（`ViewboxExecutor::record_line`・`render_styled`） | emo-text 描き | 変わった行だけ命令の列へ記録 | 1.1・2.5・7.1・7.5 | D2D・DirectWrite（P0） | Service |
| ScrollPlanner（減らす） | emo-text 純粋 | 送りの位置の量子化 | 2.1・2.6・2.7 | なし | State |
| MarkerSurface | emo-text 描き先 | 印の持ち主＋矢印の節・α の当たり | 4.1〜4.6・7.2 | wintf `surface_alpha_at`（P0） | Service・State |
| BoxSurface（`surface_window_child.rs`） | emo-text 描き先 | 箱の文字の持ち主（シェルの窓の子）と字の矩形の当たり | 5.1〜5.5 | wintf `AlphaMaskResource`（P1） | Service |
| FixedOverlaySeam | emo-text 型 | 固定の層の置き場の印 | 6.1・6.2 | なし | — |
| wintf 写しの決まり（`damage.rs`・宣言の道） | wintf 計画 | 依りうる項だけ閉じる・対の取れない項の範囲を写した後に描く | 2.2・2.8・3.2・3.3 | なし（純粋）・`diff.rs`（P0） | Service |
| PendingSurfaceRead（wintf） | wintf 読み戻し | 積む・待たずに覗く・待つ | 3.8・8.2・8.3・8.5 | D3D11・D2D（P0） | Service |
| dump_balloon（変える） | areka 本体 | 読み出しの口の付け替え | 8.1〜8.4 | PendingSurfaceRead（P0） | — |
| 描画の係の足場（テスト） | emo-text テスト | wintf の段を回して読む・行を捕まえる | 8.5・9.1〜9.7 | `EcsWorld`・`log-capture-kit`（P0） | — |

### emo-text 描き先

#### TextSurface

| 欄 | 内容 |
|---|---|
| Intent | 文字の区画の描画面の持ち主の実体を指し、部品の付け外しと読み戻しを受け持つ |
| Requirements | 1.1〜1.8, 6.1, 6.2, 7.1, 7.4, 8.2, 8.5 |

**Responsibilities & Constraints**
- 普通のバルーン: 差し込み口の実体（emo-present が作る）に `OwnSurface` と物理ピクセルの `Arrangement`（拡大 1・`physical_arrangement` のまま）を足し、子に送りの節（`Name("emo-text-scroll")`・`Visual`・`WorldVisual`・`Arrangement`・`HitTest::none()`）を 1 つ作る。差し込み口の `Name`・`Visual`・`HitTest` には触らない（見せる・隠すと当たりは mount の `set_visible` のまま）。
- 箱: シェルの窓の子の描画面の持ち主を作る（`surface_window_child.rs`・BoxSurface）。中の形（送りの節＋行の節）は普通のバルーンと同じ。
- 区画の位置だけの変化は、差し込み口の `Arrangement.offset` だけを書く（寸は書かない）。寸か拡大率が変わったら寸を書き、行の鍵の k が変わるので全部の行が記録し直される（7.1）。
- `release`: 送りの節を部分木ごと消し、差し込み口から `OwnSurface` を外し、`Arrangement` を既定（寸 0）へ戻す。差し込み口が先に消えていれば（シェルの差し替えで mount が消した）、何もしない。
- 自前のスワップチェーン・WUC の供給面・D3D11 の面を持たない（1.4）。

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
pub struct TextSurface { /* owner: Entity, lines: LineNodes（送りの節を持つ）, size: (u32, u32), kind: Slot | WindowChild, hit_mask: HitMaskCache, fixed_overlay: FixedOverlaySeam */ }

impl TextSurface {
    pub fn attach(world: &mut World, binding: &TextSlotBinding,
                  physical_size: (u32, u32), physical_offset: (f32, f32)) -> Result<TextSurface, TextLayerError>;
    pub(crate) fn set_offset(&mut self, world: &mut World, physical_offset: (f32, f32));
    pub(crate) fn set_size(&mut self, world: &mut World, physical_size: (u32, u32));
    pub(crate) fn scroll_node(&self) -> Entity;
    pub fn owner(&self) -> Entity;
    pub fn size(&self) -> (u32, u32);
    pub fn begin_read_back(&self, world: &World) -> Result<Option<PendingReadBack>, TextLayerError>;
    pub fn read_back(&self, world: &World) -> Result<Vec<u8>, TextLayerError>; // 待つ口（テストと例だけ）
    pub fn release(self, world: &mut World);
}

pub struct PendingReadBack { /* wintf::ecs::PendingSurfaceRead */ }
impl PendingReadBack {
    pub fn try_finish(&self) -> Result<Option<Vec<u8>>, TextLayerError>; // 待たない
}
```
- 事前条件: `attach` は上限（一辺 16,384・面積 2^25）を呼び手（`present_actor`）が確かめた後に呼ぶ。
- 事後条件: `attach` の後、差し込み口は `OwnSurface` を持ち、子は送りの節だけ。`begin_read_back` が `Ok(None)` を返すのは、まだ一度も合成されていない（装置・描画面が無い・寸を変えて作り直す前を含む）とき。
- 不変条件: 区画の描画面の部分木に、行の節と送りの節のほかの実体を置かない（1.2・6.1）。
- `attach` の引数から `compositor`・`core` が外れる（`present_actor` の中だけの呼び出し）。`connect_balloon_text`・`text_slot_view` の形は変わらない（10.3）。

##### State Management
- 文字の層の `ActorRender` が `TextSurface` を 1 つ持つ。描画面そのもの（寸・入れ物・WUC の描画面）は wintf が持ち、文字の層は複製しない。

**Implementation Notes**
- 差し込み口は `WorldVisual` を持たないので、wintf の規則でも持ち主の側にある。`OwnSurface` を明示して足すのは、規則の偶然に頼らず「区画は自分の描画面を持つ」ことを部品で示すため。
- `begin_read_back`・`read_back` は wintf の `enqueue_surface_read` の包み（失敗の記録は wintf が 1 度だけ残し、文字の層は `TextLayerError` へ写して返す）。

#### FixedOverlaySeam

- 大きさ 0 の型のまま残し、意味を「固定の層（`\_b --option=fixed`）を置くときは、区画の描画面の部分木の外、同じ窓の子として区画の持ち主の直前（印より奥）に置く」と言い直す（6.1）。`TextSurface` の欄として持ち、絵は描かない（6.2）。
- テスト: 大きさ 0 のテストは残す。区画の部分木が送りの節と行の節だけであることのテスト（1.2）が、固定の層が区画の写しに入らないことも固める。`fixed_overlay_seam_does_not_alter_readback` は `present` の合成点の作りだけを固めていたので取り下げる（9.6）。

#### LineNodes

| 欄 | 内容 |
|---|---|
| Intent | 送りの節の位置と行の節の集まり・中身を、差があるときだけ書いて同期する |
| Requirements | 1.1, 1.9, 2.2, 2.3, 2.4, 2.5, 5.5, 7.5, 7.6 |

**Responsibilities & Constraints**
- 入力は「行の集まり」（行の番号・行の記録の鍵・範囲 `PxRect`）と `committed`。鍵が前と同じ行は何も書かない。鍵が違う行と新しい行だけ、呼び手の記録の閉包で命令の列と宣言の真偽（`RecordedLine`）を受け取り、`VisualDrawContent::new_ex(range, list, NEAREST_NEIGHBOR, SOURCE_OVER)` を書き、宣言が真なら `DrawRangeIndependent` を付け、偽なら外す（中身と同じ回に書く）。集まりから外れた行の節は消す。新しい行の節は送りの節の子の、自分より行の番号の大きい最初の節の前へ挿す（無ければ末尾）。
- 送りの節の `Arrangement.offset` は `block_axis_vector(mode, committed)`（横書き＝(0, committed)・縦書き＝(committed, 0)。今の `blit_vector` と同じ符号の取り方・横書きで送ると負）。差があるときだけ書く。
- 行の節は `Visual`・`VisualDrawContent`・`Arrangement`（offset 0）・`HitTest::none()`・`ChildOf(送りの節)`、宣言する行だけ `DrawRangeIndependent`。
- 記録の閉包が失敗したら、その回の残りを書かず、覚えている鍵を全部忘れて `Err` を返す（次のフレームで全部の行を記録し直す・7.5）。

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
pub(crate) struct LineSpec { pub index: usize, pub key: LineKey, pub range: PxRect }

pub(crate) struct LineNodes { /* scroll: Entity, nodes: BTreeMap<usize, (Entity, LineKey)>, offset: (i32, i32) */ }

impl LineNodes {
    pub(crate) fn new(scroll: Entity) -> Self;
    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        scroll_offset: (i32, i32),
        lines: &[LineSpec],
        record: &mut dyn FnMut(usize) -> Result<RecordedLine, TextLayerError>,
    ) -> Result<SyncOutcome, TextLayerError>;
    pub(crate) fn forget(&mut self); // 装置の替わり・失敗の後・既定の書式や InlineMarkerLook の替わり
}

pub(crate) struct SyncOutcome { pub recorded: usize, pub spawned: usize, pub despawned: usize, pub moved: bool }
pub(crate) struct RecordedLine { pub list: ID2D1CommandList, pub range_independent: bool }
```
- 事前条件: `lines` は行の番号の昇順・範囲は区画の描画面と交わる。
- 事後条件: 送りの節の子は `lines` と同じ集まり・同じ順。`SyncOutcome` がどれも 0 で `moved` が偽なら、その回は部品を 1 つも書いていない（2.4）。
- 不変条件: 行の節の `offset` は (0, 0) のまま・行の節の補間は `NEAREST_NEIGHBOR`・`DrawRangeIndependent` の有無は今の中身の記録の宣言と同じ。

**Implementation Notes**
- `ID2D1CommandList` を扱うので純粋な一覧（`PURE_SOURCES`）の外に置く。鍵と範囲を決める部分は純粋な側（`viewbox_diff.rs`）に置く。
- `DrawStats` は `SyncOutcome` を足し合わせた「行の記録の回数・節の足し消し」へ意味を替える（送りだけのフレームで記録が 0 であることを直に確かめる）。今の写し・提示・汚れた矩形の数の欄は消す。

#### LineRecorder（`ViewboxExecutor::record_line`・`render_styled`）

| 欄 | 内容 |
|---|---|
| Intent | 1 行の描き（字形・下線・ホバーの帯・選択肢の印・行の中の印）を命令の列へ記録し、行の鍵と範囲を決める |
| Requirements | 1.1, 2.5, 7.1, 7.5 |

**Responsibilities & Constraints**
- `render_styled` の流れ: 書式を確かめる → 送りの位置を決める（`resolve_position`）→ 行ごとにはみ出しを測り範囲を決める → 区画と交わる行を集める → 行の記録の鍵を作る → `LineNodes::sync` に記録の閉包を渡す。今の「行の描きの部品の組み立て」（原点・色・ホバー・下線・印＝`LineDraw`）は関数に切り出して使い回す。
- `record_line`: 文字の層の専用の DC で、行の範囲の寸の行の絵を的にし、`Clear` → `SetTransform(scale(k)・範囲の左上の整数の平行移動)` → ホバーの塗り → `DrawTextLayout(原点, 字の配置, 色, ENABLE_COLOR_FONT)` → 下線の塗り → 印（既定の丸の印は `SetTransform(範囲の左上の整数の平行移動)` → 丸の絵を整数の物理ピクセルの矩形へ `NEAREST_NEIGHBOR` → 元の変換へ戻す、行の中の印の絵は `LINEAR`）→ `EndDraw` で焼く。次に命令の列を作って的にし、`SetTransform(恒等)` → 行の絵を範囲の矩形へ `NEAREST_NEIGHBOR` → `EndDraw` → `Close`。原点は台詞の座標（送りを含まない）。命令の列には透明の塗り（`Clear`）を記録しない（再生した所の下の画素を消すため）。丸の絵と行の絵は命令の列を的にする前に焼く（同じ DC の的を替えるため）。命令の列は記録に使った DC より先に捨てる決まりを残す（色つきの字の走りは命令の列から行の絵へ移るが、その形での WARP の解放の順は測っていない）。
- 丸の絵の覚え: 鍵は k・丸の中心の物理ピクセルの端数の位相（x・y・ビットそのもの）・半径・色。絵の矩形は「中心の整数の部分 − (⌈半径⌉+1)」を左上に、一辺 2(⌈半径⌉+1)+1 の物理ピクセル。覚えは `ViewboxExecutor` が持ち、装置の替わりで捨てる。
- 宣言の真偽（`RecordedLine.range_independent`）: 行の中の印の絵を描かず（既定の丸の印の絵は 1:1 に置くので妨げない）、行の字形の走りのどの書体の顔も絵の形の字形を持たない（`IDWriteFontFace4::GetGlyphImageFormats` に PNG・JPEG・TIFF・α 掛けの BGRA が無い）ときだけ真。字形の走りは、下線の値を集める受け手（`viewbox_draw_underline.rs` の `DrawGlyphRun`）と同じ道で見る。顔の形が読めなければ偽（閉じる側に倒す）。
- 行の範囲: 行の字の箱 ∪ 測ったはみ出し（`LineOverhang`・下線・帯の広げ）を ×k して外向きに整数の物理ピクセルへ丸め、送りを含まない座標で持つ。行の集まりの判定は、この範囲を `block_axis_vector(mode, committed)` だけずらしたものが区画の描画面の矩形と交わるか。
- 行の記録の鍵 `LineKey`: 行の番号・住人の中身（字・書式の番号・行の中の印・ホバーと帯の塗り）・行の装飾（`TextEffects`）・行の原点（台詞の座標）と k のビット。どれかが違えば記録し直す。住人の外の入力（既定の書式・`InlineMarkerLook`）は鍵に入れず、変わったら `LineNodes::forget` で鍵を全部忘れる。

**Contracts**: Service [x]
```rust
impl ViewboxExecutor {
    pub(crate) fn record_line(&mut self, draw: &LineDraw, range: PxRect, k: f32) -> Result<RecordedLine, TextLayerError>;
    pub fn render_styled(&mut self, canvas: &Canvas, window: &VisibleWindow, font: &FontSpec, mode: WritingMode,
                         contract: &ScaleContract, surface: &mut TextSurface, world: &mut World,
                         styles: &LineStyles) -> Result<bool, TextLayerError>; // 何か書いたら true
}
```
- 引数の型名は今の `render_styled` のものを使う（`world` が増え、`surface` の型の中身が変わる）。戻りの真偽は今の「変わった」と同じく、当たりの写しを作り直すかの合図。

#### ScrollPlanner（減らす）

- 残す: `ScrollState { pos, committed }`・`resolve_position`（`committed = round(block_offset × k)`）・`commit`（覚えた `committed`）・`request_clear`・`forget_prev`。
- 消す: `FramePlan`・`DirtyRect`・`plan`・`plan_with_overhangs`・`blit_vector` の写しの部分・`DIRTY_GUARD_IMG_PX`・`viewbox_diff.rs` の汚れた矩形の導出（`derive_dirty_with_overhangs`・`exposure_band`・`shifted_far_edge_band`・`full_domain_plan`・`expand_guard_clamp`）・`viewbox_draw_plan.rs`（2.7）。
- 選択肢の当たり（`to_window_physical`）と箱の字の矩形（`glyph_cells`）は今のまま `committed` を読む。描く位置も同じ `committed` から出るので、当たりと絵がずれない。

#### MarkerSurface

| 欄 | 内容 |
|---|---|
| Intent | 印（スクロールの矢印）の描画面の持ち主と矢印の節を持ち、当たりと押下の振り分けを入れ物の α から決める |
| Requirements | 4.1〜4.6, 7.2 |

**Responsibilities & Constraints**
- 持ち主: 窓の直接の子 `Name("emo-text-marker-surface")`・`Visual`・`OwnSurface`・物理ピクセルの `Arrangement`・`HitTest`、`marker_child_index`（区画の持ち主の直前）に挿す（4.1・4.2）。
- 矢印の節: 出ている矢印 1 つにつき 1 つ。命令の列の中で、今と同じ物理の矩形（`marker_span(at, len, k)`）へ `DrawBitmap(…, 1.0, LINEAR)`（枠の絵と同じ線形の補間）。節の補間は `NEAREST_NEIGHBOR`。出ている矢印と k が前と同じなら書かない（今の `is_drawn`）。
- 当たり: 矢印が出ているときは持ち主の `HitTest::surface_alpha()`（入れ物の α ≥ 128）。出ていないときは `HitTest::none()`（4.4）。CPU のマスク `marker_hit_mask`・`AlphaMaskResource` は消す（4.3）。
- 押下の振り分け: `hit(world, client_px)` は、点を持ち主の物理ピクセルへ直し、`surface_alpha_at(world, owner, x, y)` が 128 以上のときだけ、点を含む描いた矢印の矩形の種類を返す（重なりは先の矢印・今と同じ）。読めないときは当たらない（4.5）。

**Contracts**: Service [x] / State [x]
```rust
impl MarkerSurface {
    pub fn attach(world: &mut World, window: Entity, child_index: usize,
                  size: (u32, u32), offset: (f32, f32)) -> Result<MarkerSurface, TextLayerError>;
    pub fn draw(&mut self, world: &mut World, dc: &ID2D1DeviceContext,
                shown: &[PlacedMarker], contract: &ScaleContract) -> Result<(), TextLayerError>;
    pub fn hit(&self, world: &World, client_px: (f32, f32)) -> Option<MarkerKind>;
    pub fn owner(&self) -> Entity;
    pub fn size(&self) -> (u32, u32);
    pub fn begin_read_back(&self, world: &World) -> Result<Option<PendingReadBack>, TextLayerError>;
    pub fn read_back(&self, world: &World) -> Result<Vec<u8>, TextLayerError>;
    pub fn despawn(self, world: &mut World);
}
// actor_scroll.rs
impl TextLayerRuntime {
    pub fn marker_at_point(&self, world: &World, place: &PlaceKey, client_px: (f32, f32)) -> Option<MarkerKind>;
    pub fn marker_surface(&self, actor: &ActorKey) -> Option<&MarkerSurface>;
}
```
- `MarkerSurface` は専用の DC を持たず、記録は `ViewboxExecutor` の DC を借りる（1 つの actor の描きは 1 つの DC に集める）。

#### BoxSurface（`surface_window_child.rs`）

- 型は `TextSurface`（`kind = WindowChild`）のまま、付けの入口 `TextSurface::attach_window_child(world, window, index, size, offset)` と片付け `despawn_window_child`・当たり `set_hit_cells` をこのファイルに置く（今の分け方と同じ）。
- シェルの窓の子 `Name("emo-text-box-surface")`・`Visual`・`OwnSurface`・物理ピクセルの `Arrangement`・`HitTest::alpha_mask()`・空の `AlphaMaskResource` を `box_child_index` に挿し、子に送りの節を作る（5.1）。
- 当たりは今の `HitMaskCache`（字の矩形の集まりを焼いたマスク・同じ矩形なら作り直さない・2 枚の使い回し）のまま（5.2・5.3）。字の矩形は絵の α でないので、入れ物の α へは寄せない（仮定 6）。
- `despawn_window_child` は持ち主を部分木ごと消し、シェルの窓とほかの子を残す（5.4）。

### wintf 写しの決まりと描く範囲に依らない宣言（`damage.rs`・宣言の道）

| 欄 | 内容 |
|---|---|
| Intent | 互いに重なる行の送りだけのフレーム・送りと行の変化が重なるフレーム・タイプライターの送りの回で、写しを捨てずに、写した後に要る範囲だけを描く |
| Requirements | 2.2, 2.3, 2.8, 3.2, 3.3 |

**閉じ方が在る理由**
- 範囲だけの描き直しは、描く矩形を透明に塗り、矩形と交わる今の件をその矩形の切り抜きの下で描く。D2D は絵を恒等でない変換で描くと、答えが描く範囲（件の範囲 ∩ 切り抜き）で 1 段変わりうる（WARP で測った・補間の種類によらない・`composite_damage_tests.rs` の `bitmap_items_transformed_and_moved_match_full_bytes`）。それで今は、描く矩形（写しの帯も）を、交わる件とまとめの範囲で動かなくなるまで広げ、交わる件を丸ごと描く。命令の列の中身は wintf から見えないので、全部の件で閉じる。
- 行の範囲が互いに重なる emo2 横書きでは、この鎖が行から行へ全部をたどって全面に届き、送りだけのフレームが `full` になる（測りの関門 1）。鎖が要るのは「描く範囲で答えが変わる件」のためで、重なりのためではない。

**決まり 1: 閉じるのは答えが描く範囲に依りうる項だけ**
- 描く矩形を広げる相手は、まとめ（`Group`）と、`range_free` でない件（`Draw`）だけ。`range_free` の件は、交わっても矩形を広げず、描く矩形の切り抜きで切って描く。鎖は依りうる項の間でだけつながる（宣言した行の間に宣言しない行が 1 つ在れば、矩形はその行の範囲までだけ広がる）。
- `range_free` は件の項を作る所（`diff.rs`）で、次の全部を満たすときだけ真にする。どれかが欠ければ偽＝今と同じく閉じる。
  1. 件の節が `DrawRangeIndependent` を持つ（中身の持ち主の宣言）。
  2. 件を 1:1 で置く（`linear` がビットで (1, 0, 0, 1)・`origin` が整数）。宣言は 1:1 の再生についてだけ言い、wintf の測りでは恒等でない変換で描いた件が描く範囲で変わりうるため。
  3. `unbounded` でない（重ね方が `SOURCE_OVER`）・縮める `HIGH_QUALITY_CUBIC` でない。
  4. 写しや範囲の決まりから外す wintf のほかの印（`draw-methods-blend` の `DISSOLVE` の印ほか）が立たない。
- 宣言の意味（`DrawRangeIndependent` の doc の 1 行目）: 「この中身の命令の列を 1:1 で再生した画素は、どの画素でも描く範囲（軸に沿う整数の矩形の切り抜き）に依らない」。付けるのは中身の持ち主で、根拠（同じ中身を途中で切って描いた答えと全部描いた答えのバイトの一致・WARP と実 GPU）を持つ中身にだけ付ける。絵を変形して描く命令を含む中身には付けない。付けない件の扱いは今のまま。
- `range_free` は `id`・`shape` に入れない（閉じ方は今の項の欄だけを読み、画素は変えない）。印の付け外しは中身の書き込みと同じ回に行う（LineNodes）。

**決まり 2: 写しの候補の中の対の取れない項は、写した後に描く範囲へ足す**
- `scroll_check` で対の取れない項（実体ごと足された項・消えた項・版が上がった項。`shape` が版を含むので、版が上がった項は前と今の両方が対の取れない項になる）を、写しを捨てる理由にしない。前の項は `bounds` を写しの量 (dx, dy) だけずらしたもの、今の項は `bounds` を、それぞれ写しの先 D で切り、空でなければ「写した後に描く範囲」へ足す（`r_out` から D を除いた所は露出した帯として描き直すので、D で切れば足りる。`r_out` で切ると帯と同じ所を重ねて数える）。版が上がった項の前と今が同じ範囲を出すときは 1 つにまとめる。足した範囲はその写しの帯と同じく `exposed_area` に数え、決まり 1 の閉じ方を掛ける。
- 閉じた描く矩形が写しの先を覆えば、今どおり写しを落とし、その帯と足した範囲は普通の描く矩形になる。全面に届けば今どおり `full`。
- 今どおり写さない候補: 対が 1 つも無い・対の順が崩れる・対の差が揃わないか整数でない・部分木の外の項が切り抜きにかかる・親の鎖に図形の切り抜きかまとめ・中に `unbounded` の件かまとめ。
- 正しさ: 写した後の写しの先 D の画素は「前の合成の画素を (dx, dy) ずらしたもの」。対の取れた項はずらした位置が今の位置なので、D の中で答えと違いうるのは、⑴ 消えた項（と版の上がった項の前）の画素がずれて残る所＝前の `bounds` をずらした所、⑵ 新しい項（と版の上がった項の今）が描かれるべき所＝今の `bounds`、だけ。そこを透明に塗って交わる今の項を全部描けば、D の全部が全部描いた答えと同じになる。`composite.rs` は写しを先に、描く矩形を後に行う（今のまま）。
- 今の規則（対の取れない今の項の写す前の位置 `bounds.offset(-dx, -dy)` が `r_out` にかかれば捨てる）は、新しい項が D にかかる回を捨てるので正しいが、上の範囲を足せば済むので捨てる要が無い。emo2 横書きのタイプライターの送りの回は、入る行の今の範囲が D の下端の数 px にかかるだけで捨てられ、`shift_area=0` になっていた（測りの関門 1）。
- この決まりは、版が上がった項だけを足す形を含む（送りと同じフレームで行の中身が変わる 2.8 も同じ道）。

**採らない形**
- 交わる件で 1 段だけ広げ、繰り返さない: 広げた矩形に新しく交わった件は途中で切って描かれる。その件が描く範囲に依る件（変形した絵）なら答えが 1 段ずれる。例: 拡大 1.25 の絵 A (10..30) と B (25..45) が重なり、変化 (12..14) が A だけに交わると、矩形は A の (10..30) まで広がり、B の (25..30) が切り抜き (10..30) の下で描かれて全部の描きと違いうる。
- 行の帯の矩形の切り抜き: 字の墨を切る（emo2 横書きで墨の画素の 6〜9%・測りの関門 1）。行の範囲は余白なし・切り抜きなしに決めた。
- 閉じた範囲を作業用の絵に描いて元の矩形だけ戻す: 描く量は閉じた範囲（emo2 では全面）のままで、写しの意味が無い。
- 中身を wintf が見て決める: 命令の列の中身は wintf から見えない。

**記録**: `wintf::damage` の行の欄は増やさない（`area`・`exposed_area` に足した範囲が入る）。

**テスト**: 下の Testing Strategy の「wintf の決まり」。

### wintf 読み戻し

#### PendingSurfaceRead（`readback.rs`）

| 欄 | 内容 |
|---|---|
| Intent | 描画面の持ち主の入れ物（と上がった子孫）を、UI スレッドを待たせずに読む |
| Requirements | 3.8, 8.2, 8.3, 8.5 |

**Responsibilities & Constraints**
- 積む（`enqueue_surface_read`）: 装置 → 描画面 → 合成済み（世代 1 以上・寸が合う）の順に確かめ、読めなければ `Ok(None)`。読めれば、D3D11 の面（`DEFAULT`・`RENDER_TARGET | SHADER_RESOURCE`・B8G8R8A8）から作った D2D の的（α 掛け済み・96 DPI・`TARGET | CANNOT_DRAW`）に、新しい DC で、持ち主の入れ物を `copy_to`（透明に塗って (0,0) へ）で描き、上げた形の相の自動の持ち主の子孫（`surface_alpha_at` と同じ辿り方・手動の持ち主の下は見ない）の入れ物を、それぞれ一時の的へ `copy_to` した後に原点 `origin_px` へ `SOURCE_OVER`・`NEAREST_NEIGHBOR` で重ねる。`EndDraw` の後、STAGING の面へ `CopyResource` して `Flush` する。待たない。
- 待たずに覗く（`try_finish`）: `Map(READ, DO_NOT_WAIT)`。`DXGI_ERROR_WAS_STILL_DRAWING` なら `Ok(None)`。読めたら行の詰めを外した α 掛け済み BGRA を返し `Unmap`。
- 待つ（`finish`）: `Map(READ)`。テストと例だけが使う。
- 失敗は、装置の失いなら記録せず、そうでなければ `error!`（実体・HRESULT）を 1 行残して `Err`（今の `report` と同じ）。
- 共有の DC に触らない。`composite.rs` には触らず、`pub(crate)` の `copy_to`・`create_bitmap` と `SurfaceGraphics::composite` を使う。

**Contracts**: Service [x]
```rust
pub struct PendingSurfaceRead { /* staging: ID3D11Texture2D, context: ID3D11DeviceContext, size: (u32, u32) */ }

pub fn enqueue_surface_read(world: &World, owner: Entity) -> windows::core::Result<Option<PendingSurfaceRead>>;

impl PendingSurfaceRead {
    pub fn size(&self) -> (u32, u32);
    pub fn try_finish(&self) -> windows::core::Result<Option<Vec<u8>>>;
    pub fn finish(&self) -> windows::core::Result<Vec<u8>>;
}
```
- 不変条件: 答えは積んだ時点で最後に合成し終えた画素（前のフレームの値を使い回さない）。`PendingSurfaceRead` は作った UI スレッドで使う（D3D11 の即時の文脈を持つので `Send` にしない）。
- テスト: `readback_pending_tests.rs`（WARP）で、⑴ `finish` が `read_all` とバイトで一致、⑵ `try_finish` が `None` の後に同じ答えを返す、⑶ 上げた形の子孫を重ねた答えが、全部を節にした形と境界から離れた画素で ±1、⑷ 合成前は `None`。

### areka 本体

#### dump_balloon（変える）

- 文字: `runtime.surface(&actor)?.begin_read_back(world)`。`Ok(None)`（まだ合成していない）は、今の「装着の相がまだ」と同じ `later`（次のフレームで積み直す・`dump_surface` の待ちの決まりに従う）。
- 印: `runtime.marker_surface(&actor).map(|m| m.begin_read_back(world))`。
- 待ち・重ね合わせ・PNG・base64・別のスレッド・入口の答え・断る理由は今のまま（8.1・8.3・8.4）。背景は今と同じく emo-present の `last_shown` の画面の外の描き。

### テストの足場

- 足場: wintf の `EcsWorld` に `GraphicsCore`・`WucGraphicsResource`・HWND の無い `Window` を入れ、`present_frame` の後に `PostLayout`（配置の伝搬）・`PreRenderSurface`・`RenderSurface` を回す `render_frame(world)` を `actor_test_support.rs` と `tests/support/mod.rs` に置く（wintf の `composite_systems_test.rs` の `frame` と同じ形）。段の名と並びは最初のタスクで wintf の `schedule_labels.rs` に合わせて確かめる。
- `wintf::damage` の行は `log-capture-kit` で `render_frame` を包んで捕まえ、持ち主の実体で 1 行を引く `damage_row(events, owner)` と欄の数を読む `field(row, "shift_area")` を置く。
- 時刻: `FrameTime(TimePoint)` を差し込む。上げない回は更新の間を 1 秒に 8 回より疎に置き、上げる回は 1 秒の中で 8 回更新した後に相を進める。
- 全部描いた答え: 同じ世界・同じ装置に、同じ台詞・書式・拡大率・送りの位置で新しく付けた区画を作り、その最初の合成（`mode=full`・`reason=first`）を読む。比べる 2 つは時刻の差し込みで同じ節が同じ相に在るように揃える。

## Data Models

### Domain Model
- **区画の木**: 区画の持ち主（差し込み口か箱の窓の子）1 ― 送りの節 1 ― 行の節 0..n。行の節は「行の範囲が区画の描画面と交わる行」と 1 対 1。
- **行の記録の鍵 `LineKey`**: 値が同じなら命令の列も同じ（決定論）。鍵が同じ行は版を上げない。
- **`committed`**: 送りの位置の整数の物理ピクセル。描く位置（送りの節の offset）・選択肢の当たり・箱の字の矩形の 3 か所が同じ値を読む。

### Logical Data Model
- `LineSpec { index: usize, key: LineKey, range: PxRect }`（範囲は送りを含まない区画の座標・整数の物理ピクセル）。
- `LineKey { index: usize, content: ResidentContent, effects: TextEffects, origin_bits: (u32, u32), k_bits: u32 }`（原点と k はビットで比べる。中身は住人の値の比べ）。

## Error Handling

### Error Strategy
- 作る段（命令の列の記録・節の書き込み・描画面の持ち主の付け）の失敗は、起きた所で `error!` を 1 行残して `TextLayerError` で返し、`present_frame` はその actor だけを見送り、ほかの actor を続ける（7.5）。次のフレームで鍵を忘れた状態から全部を作り直す。
- 上限を越える寸は、今と同じ `SURFACE_LIMIT_MESSAGE`・`MARKER_LIMIT_MESSAGE` の `error!` を 1 行残し、持ち主を作らず、試みの鍵（寸と位置）が変わるまで作り直さない（7.2）。
- 装置の作り直しは今の `drop_renders_after_device_change` が見つけ、全部の区画・印・箱の節を捨てて同じ回のうちに付け直す（7.3）。wintf は描画面を作り直し、最初の合成は `Full`。
- 読み戻しの失敗は wintf が `error!` を残し（装置の失いを除く）、文字の層と `dump_balloon` は `Err` を写して返す（二重に記録しない）。
- 縮退（写さない・範囲だけ・全部）は wintf の `wintf::damage` の行にだけ在り、文字の層は記録の無い縮退の道を持たない（7.6・2.3）。

### Monitoring
- 確かめの記録は target `wintf::damage`（`mode`・`reason`・`shift_area`・`exposed_area`・`area`・`surface_area`）と `[surface_promotion]` の行。emo2 の実機では `RUST_LOG=wintf::damage=debug` を開ける（9.8）。

## Testing Strategy

### 単体（決定論）
- `LineNodes::sync`: 同じ入力で 2 回目は何も書かない（変化の印が立たない）／送りだけは送りの節の offset だけ／字が足されたら最後の行だけ記録／外れた行の節は消え・入る行は行の番号の順の位置に挿される（送りを戻して上・縦書きは右から入る行が、残っている後の行の節より前に来る）／記録の失敗で鍵を忘れて `Err`（1.9・2.4・2.5・7.5）。
- 行の範囲と行の集まり（純粋）: 範囲は守りの余白を足さず外向きに丸める／横書きと縦書き／4 つの拡大率で範囲が字の箱とはみ出しを含む（隣の行との重なりは許す）（2.2・2.6）。
- 既定の丸の印の絵: 同じ鍵（k・端数の位相・半径・色）では絵を作り直さない／置く矩形が整数の物理ピクセル／4 つの拡大率で、丸の行を送りの位置を変えて描いた画素どうしがバイトで一致する（3.2）。
- 行の絵: 字・下線・色つきの字の何行かを、wintf と同じ平行移動の変換で送りの位置（整数の物理ピクセル・1 と 18 を含む）を変えて再生した画素どうしが、4 つの拡大率と両方の書き方でバイトで一致する（3.2）。答えの関門（`visual_tree_answer_test`）の StayseeBalloon 縦書きの 2 件が、写した画素と新しい区画の画素のバイトの一致で確かめる（3.2・3.3）。
- 行の宣言: 字と塗りと既定の丸の印だけの行は宣言が真・行の中の印の絵を持つ行は偽・絵の形の字形を持つ書体の顔の行は偽・`LineNodes` が中身と同じ回に印を付け外す（2.2）。

### wintf の決まり（決定論）
- `damage_tests.rs`（純粋）: ⑴ 互いに重なる `range_free` の件が並ぶ形の送りだけで `Partial`・`shift_area > 0`・`exposed_area < surface_area`、⑵ 同じ形で `range_free` でない件なら今どおり閉じて `Full(CoversSurface)`、⑶ `range_free` の件の間に依りうる件が 1 つ在れば矩形はその件の範囲までだけ広がる、⑷ 送り＋足された件が写しの先にかかる回は写しを残し、その件の範囲が描く矩形に入る、⑸ 送り＋消えた件のずらした位置が写しの先にかかる回も同じ、⑹ 送り＋1 項・2 項の版上げ、⑺ 足した範囲が写しの先を覆えば写しを落とす、⑻ 閉じた範囲が全面に届けば `Full(CoversSurface)`。今の写しのテスト（`clip_case` ほか）の「対の取れない項で写しを捨てる」を固める 2 件は、決まり 2 の答え（写しを残し範囲を足す）へ書き替える（陳腐化ではなく決まりの変更の追随）。
- `diff_tests.rs`: `range_free` は印あり・1:1 の `SOURCE_OVER` の件で真、印なし・`linear` が恒等でない・`origin` が整数でない・`unbounded`・縮める `HIGH_QUALITY_CUBIC`・`DISSOLVE` の印のどれでも偽。
- `composite_damage_range_free_tests.rs`（WARP・バイト）: 宣言した件（DirectWrite の字・色つきの字・塗りを命令の列に記録した件）が互いに重なる木で、⑴ 送りだけ、⑵ 隣の件を動かして件の途中を切る描き直し、⑶ 宣言した件と宣言しない拡大 1.25 の絵の件が混ざる形、の答えが全部描いた答えとバイトで一致し、⑴⑵ が `Partial`。
- `ScrollPlanner::resolve_position`: どの拡大率でも `committed` は整数で、送りの節の offset と当たりの写しが同じ値を読む（2.1）。
- 印の振り分け: α が 128 未満・矢印の矩形の外・矢印が無いときは `None`（4.3〜4.5）。

### 結合（wintf の段を回す・同じ装置）
- `visual_tree_scroll_test.rs`: 送り＋行の変化の重なり（文節の折り返しで語が移る・ホバーが別の行へ移る）で `mode=partial`・`shift_area > 0`（2.8）。emo2 のバルーンの見本と StayseeBalloon の見本で、横書き・縦書き × 1.0・1.25・1.5・2.0 について、送りだけのフレームの区画の行が `mode=partial`・`shift_area > 0`・`exposed_area < surface_area`（2.2・2.6・9.3）、変化なしは行が出ない（2.4）、字が足されたら `area < surface_area`（2.5）、位置だけの変化は行が出ないか `skip`（1.5）。
- `visual_tree_answer_test.rs`: 1 回以上のスクロールの後と、字が足された・選択肢の飾りが変わった後の区画の画素が、新しく付けた区画の最初の合成とバイトで一致（3.2・3.3・3.5・9.2）。時刻を差し込み、行の節が上がった相と戻った相の両方で 2.2・3.2〜3.4・8.2 を確かめる（3.8・9.7）。
- 置き場所の述語（3.4・9.1）: 今の述語のテスト（`draw_readback_test.rs`・`line_pitch_readback_test.rs`・`vertical_fixture_test.rs` ほか）を入れ物の読み戻しへ移し、述語を緩めない（8.5）。
- 隠す・見せる・当たり・押下（1.7・1.8・4.3〜4.5・5.2・5.3・9.5）: 今のテストを新しい取っ手へ移す。`balloon_pressed_tests.rs` は印の持ち主の実体で窓を引く。
- `dump_balloon_gpu_tests.rs`: 答えの文字と矢印の画素が `read_back(world)` と一致（8.2）。

### 実 GPU（WUC の木）
- `visual_tree_surface_test.rs`: 区画・印・箱の持ち主が `VisualGraphics` と有効な描画面を持ち、WUC の描画面の画素（`ICompositionDrawingSurfaceInterop2::CopySurface`）が入れ物の読み戻しと一致する（9.4）。

### 実機
- emo2 を実機で起動し、長い台詞を矢印の押下（ホバーの変わらない送り）とタイプライターの自動の送りでスクロールさせて、文字・矢印・スクロールが出ることと、区画の持ち主の `wintf::damage` の行に `shift_area > 0` の回が矢印の送りとタイプライターの送りの両方で在ることを記録から確かめる（9.8）。

### 測りの関門（タスク 1.1・1.2・2.3）
research.md §8 の測っていない項目のうち、この設計が頼るものを、使い捨ての測り（WARP と実 GPU・本線に残さない）で確かめ、答えをタスクの記録と research.md に残す。
1. **命令の列の再生**（済み・research.md「測りの関門 1」）: 行の命令の列を `NEAREST_NEIGHBOR` で再生した画素は、字・行の矩形の述語を満たし、範囲だけの描き直しと全部の描きがバイトで一致した。補間は `NEAREST_NEIGHBOR` のまま。
2. **行の範囲の重なり**（済み・同上）: 余白なしの範囲は emo2 横書きで全部の隣どうしが重なり、今の閉じ方では送りだけのフレームが `full`。StayseeBalloon 横書きは一部の対だけ・縦書きは重ならない。行の範囲は余白なし・切り抜きなしのまま、wintf の決まり 1・2 で写しを効かせる。
   - 関門 1 は今の閉じ方の下で測ったので、描く矩形はいつも交わる行を丸ごと含み、1 行を途中で切って描いた回は無い。行の中の印の絵（`LINEAR`）も丸ごと描かれていた。宣言の根拠にはならない（下の 4）。
3. **自動の上げ下げの当たり方**: emo2 の既定の字の間隔で最後の行の節が上がるか、速い送りで送りの節が上がるか、上がったときの区画の行（`shift_area`）と読み戻し。決めること: 9.7 のテストの相の作り方（下の OPEN QUESTION 3）。
4. **描く範囲に依らない宣言の根拠**（wintf の決まり 1・2 を入れた後）: 行の命令の列を、描く矩形の縁が行の範囲の中のどの物理ピクセルの位置に来る形（横書きは上下の縁・縦書きは左右の縁を、範囲の端から端まで 1 px ずつ）でも、途中で切って描いた答えが全部描いた答えとバイトで一致するか。件: 輪郭の字（emo2・StayseeBalloon の書体）・色つきの字（😀・👨‍👩‍👧・Segoe UI Emoji）・下線・ホバーの帯・既定の丸の印 × 4 つの拡大率 × 両方の書き方 × WARP と実 GPU。併せて、関門 1 の台本（タイプライター 99 フレームと送りだけ 6 回）を新しい決まりで流し、全部のフレームのバイトの一致と、送りだけとタイプライターの送りの回の `mode=partial`・`shift_area > 0`・`exposed_area < surface_area` を測る。決めること: 宣言を付ける行の中身の範囲（崩れる件の中身は宣言しない側へ回す。どれでも崩れるなら設計へ戻る）。行の中の印の絵は測りの答えによらず宣言しない。既定の丸の印は焼いた丸の絵の形で測る（research.md「測りの関門 4 の続き（丸の印の絵）」）。

## Migration Strategy

```mermaid
flowchart LR
    G[測りの関門] --> R[wintf readback の口]
    R --> T[TextSurface と LineNodes と記録]
    T --> MK[印の面]
    T --> BX[箱の文字の面]
    MK --> TS[テストの足場と読み先の移し]
    BX --> TS
    TS --> D[dump_balloon と他の crate のテスト]
    D --> X[自前の作りと供給面の口を消す]
    X --> V[実 GPU と実機の確かめ]
```

- 一度に入れ替える（自前のスワップチェーンと新しい形を並べて残さない・3.7）。消す段（自前の写し・`flip`・`present`・`DrawExecutor`・`viewbox_draw_plan.rs`・`create_composition_swap_chain`・供給面の口）は、使い手が 0 になったことを grep で確かめてから行う。
- `compose-f16-precision` の brief へ「文字の層の 8 ビットの描き先（自前のスワップチェーン）が無くなり、8 ビットに固定した所が 1 つ減った」を申し送る（10.4）。

## Open Questions / Risks（設計の討議へ）

1. **送りの節そのものの自動の上げ（仮定 9 の広げ）**: 送りの節は位置が変わるたびに更新として数えられるので、1 秒に 8 回を越える送りが続くと、部分木ごと自分の描画面へ上がりうる（収まらない行が在る間は `out_of_bounds` で上がらない）。上がった間は区画の描画面に項が無く、区画の行に `shift_area` は出ない。**決め**: 行の節と同じく wintf の普通の働きとして受け入れ、2.2・2.3 の「送りだけのフレーム」は送りの節が節の相に在るフレームで判定する（上がった部分木は描画面ごと位置を動かすだけで、描き直しは 0）。測りの関門 3 で emo2 の速さで起きるかを測る。
2. **区画の置き場（仮定 2）**: 差し込み口そのものを持ち主にした（brief の「描画面の持ち主の直下」は採らない）。**決め**: 設計の討議で承認（当たりと押下の道が今のまま・拡大 k の打ち消しが要らない・印と箱と同じ窓の子の形・`mount.rs` と結線に触らない）。
3. **9.7 の相の作り方**: 上がった相の答えは、同じ時刻の列で同じ行を上げた新しい区画と比べる。**決め**: 測りの関門 3 の結果で足場の手順だけが変わり、設計の形は変わらない。
4. **wintf の `com/mod.rs` の 1 行**: `com/dxgi.rs` を消すと `pub mod dxgi;` の 1 行が消える（要件の「wintf で触るのは `readback.rs`・`com/dxgi.rs`・`com/wuc.rs` だけ」の外の 1 行）。**決め**: 消すことの帰結として許す（同じウェーブのほかの 7 本は `com/` に触らない・requirements.md の Adjacent expectations にも書いた）。
5. **公開の口の形**: `TextSurface`・`MarkerSurface` の名を残し、読む口に `&World` を足す。先進坑の `old_side.rs` は追わない。**決め**: 追わない（Modified Files の最後の項）。
6. **行の範囲に守りの余白を足さない**: 墨が測ったはみ出しの外へ出る書体が在れば、範囲だけの描き直しで欠ける（3.3 のテストが赤になって見つかる）。**決め**: `GetOverhangMetrics`＋下線・帯の広げで、余白なし・切り抜きなし。隣の行との重なりは wintf の決まり 1（宣言した件を閉じない）で写しを残す。
7. **宣言の道が wintf の `visual/draw/`・`draw_content.rs` に触る**: 要件 10.3 は同じウェーブの約束でこの 2 か所を変えないとしていた。宣言を件の項まで運ぶには、印の部品（`draw_content.rs` の末尾）・`builder.rs` の問い合わせ・`command.rs` の `DrawItem` の欄・`diff.rs` の `DamageEntry` の欄と決めが要る。**決め**: 要件 10.3 を「宣言の道の数行だけ」に改め、`draw-methods-blend` のセッションへ触る行を伝えて確かめてから実装する（2.2）。
8. **色つきの字の扱い**: 色つきの字は、層の形（COLR）なら塗りの重ねで描かれ、絵の形（PNG など）なら書体の中の絵を拡大して描かれる。**決め**: 書体の顔の字形の形で分け、絵の形を持つ顔の字の行は宣言しない（測りの関門 4 は Segoe UI Emoji で測る）。
9. **既定の丸の印の描き方**: 塗りの形の丸（`scale(k)` の下の `FillEllipse`）は、実 GPU で整数の送りの前後で縁の α が 1 段変わり、写した丸が全部描いた丸と合わない（emo2 縦書き k=2.0・測りの関門 4）。**決め**: k と丸の中心の物理ピクセルの端数の位相ごとに端数を含めて焼いた丸の絵を、整数の物理ピクセルの位置へ恒等の変換・`NEAREST_NEIGHBOR` で 1:1 に置く（上の「既定の丸の印の絵」）。見た目は今の丸と同じ（違いは今の丸を整数だけずらして描いたときの違いと同じ大きさの内・測りの関門 4 の続き）。丸の行は宣言を付ける。
10. **入る行の節の位置**: 末尾に足すと、送りを戻して入る行が後の行の上に描かれ、重なる所（ホバーの帯と前の行の字）の順が全部の描きと逆になる（測りの関門 4）。**決め**: 行の番号の順の位置へ挿す（LineNodes）。
11. **字の行の描き方**: D2D の字の描きは整数の平行移動の下で画素が同じだけずれるとは限らず、写した行が全部描いた行と合わない（StayseeBalloon 縦書き k=1.25・答えの関門）。**決め**: 丸の印の絵と同じ決まりで、行の中身を k と行の原点の物理ピクセルの端数の位相そのままで行の絵に焼き、命令の列の中で恒等の変換・`NEAREST_NEIGHBOR` で整数の物理ピクセルの矩形へ 1:1 に置く（上の「行の絵」）。見た目は今の字と同じ位相。宣言の決まり（行の中の印の絵・絵の形の字形を持つ顔の行は付けない）は今のまま。行の記録ごとに絵を 1 枚焼く手間の時間は、research.md の「行の絵の手間の測り」で測った（1 行の記録で 120〜260 µs・タイプライターのフレームの中央値で 100〜220 µs ほど足され、この形のまま受ける）。

## Supporting References
- 調べの記録・案の比べ・測っていない項目は `research.md`（§4.2〜4.4・§5・§8 と末尾の「設計の段」の節）。
