# 設計の検証: compose-f16-precision

## 設計の検証のまとめ

設計は、形式と色の尺度を wintf の `color.rs` の 1 か所に集め、`render.rs` が呼ぶ口の形（`SurfaceComposite::new(&dc, size)`・`note_composite_created`・`copy_to(&dc, offset)`・`copy_rect_to(&dc, r, offset)`・`presented`・`mark_presented`）を変えずに f16 の入れ物と scRGB の描画面へ移す筋が通っており、要件 1〜8 の全項に部品と確かめが割り当たっている。コードで確かめた前提（`render.rs` の呼び順・`damage::plan` が `presented` 偽で `PresentOnly` を返すこと・`shell_target.rs` の 390〜411 行で `descript.txt` を読んでいること・`SetRenderingControls` が 0 件・`Win32_Devices_Display` の機能が workspace の `Cargo.toml` に無いこと）はどれも合っていた。ただし、写しの失敗からの戻り方、`linear` の節の絵のガンマの外し方、明るさの通知と `Cargo.toml` の段取りの 3 点を、タスクを作る前に直したほうがよい。

確かめた行数（どれも 1,000 行の内）: `composite.rs` 490・`emit.rs` 552・`readback.rs` 514・`components.rs` 351・`world/mod.rs` 670・`window_pos.rs` 503。`shell_target.rs` は 945 行で上限に近い。足す行は `blend_space.rs` の呼び出しと載せる数行にとどめ、読む中身は `blend_space.rs` に置くこと（設計の形のままで足りる）。

## 大事な指摘（3 件）

### 指摘 1: 写しの効果の列を作れなかったとき、次の回が来ない

- **中身**: 設計は、`copy_to` が効果の列を作れないとき「描画面を透明のまま終え、写しを失った印で `presented()` を偽にし、次の描く回に写し直す」とする（color_effects の実装メモ・Error Handling の表）。けれども `render_surface` は `Changed<SurfaceGraphicsDirty>` の描画面しか回さない（`render.rs` 225 行）。`render.rs` 自身が描き直しを頼むのは `BeginDraw` が失敗したとき（`request_redraw`）だけで、`copy_to` は値を返さないので、`render.rs` はこの失敗を知らない。ほかに変化が無ければ次の回は来ず、ゴーストが透明のまま残る。また `BeginDraw` の後の更新の矩形の中身は決まっていないので、「透明のまま」にするには `Clear` が要る。
- **影響**: 一度の失敗でゴーストが消えたままになりうる（記録は残るが、描き直しが起きない）。
- **直し方**: `copy_to` は失敗のとき更新の矩形を `Clear` し、`Cell` の印を立てる（`&self` のままにするため）。wintf の側で `RenderSurface` の後か次の回の `PreRenderSurface` に、印の立った入れ物の `SurfaceGraphicsDirty` を変える係を置く（`surface_tone.rs` に置ける・`render.rs` は触らない）。印は次に写しが通ったときに下ろす。`surface_tone_tests.rs` に「写しを失った入れ物が次の回に `PresentOnly` で写し直される」を足す。
- **要件**: 1.8・7.2（steering の「ログの無い失敗の道を作らない」）
- **設計の場所**: Components and Interfaces の color_effects の実装メモ「失敗」・Error Handling の表の 3 行目

### 指摘 2: `linear` の節の絵を「変換を単位にして描き、後で拡大する」形は、今の絵の形に合わせすぎている

- **中身**: `linear_leaf` は、節の命令の列を単位の変換で描いてガンマを外し、その後に 2D affine の効果で世界の変換 M をかける（GroupWork と emit の変更・研究の R2）。これは「命令の列の中身が単位の変換で頁の画素に 1 対 1 で並ぶ」ことを前提にしている。element ごとに行列の変換（回転・拡大）が命令の列の中に入ると、列の中で 1 回、affine の効果でもう 1 回補間が起き、`srgb` の木と違う絵になる。命令の列が論理の大きさで先に絵になるので、k>1 では細部が粗くなる場面も出る。開発者の方針「今の絵の形に合わせた特別な仕組みを推さない・element ごとの行列の変換が近く入る」に当たる。
- **影響**: 変換が入ったとき `linear` のシェルだけが崩れ、そのときに作り直しになる（8.4・8.11 の確かめは今の形でしか通らない）。
- **直し方**: ガンマを外す所を「補間の前の、頁の画素を読む所」に置く形を設計で選ぶ。候補は、(a) `linear` の木が引く頁を sRGB として読む形式（`*_UNORM_SRGB` の見方）や color context つきの絵で用意し、補間の前に線形へ直す、(b) 頁ごとに Color management の効果を通した線形の f16 の絵を作り、`linear` の木の命令の列はそれを引く。どちらも `gpu_atlas.rs` か `draw_nodes.rs` にかかりうるので、要件の境界の決まりどおり、触る順をその持ち主と相談して進める。今の形を残すなら、少なくとも「行列の変換が入った節」で落ちる確かめを `emit_linear_tests.rs` に置き、変換の spec が引く再検証の条件に `linear_leaf` を書く。
- **要件**: 8.4・8.9・8.11・3.3
- **設計の場所**: GroupWork と emit の変更・color_effects の `linear_leaf`・Open Questions 5 の R2

### 指摘 3: 明るさの滑り棒の通知の測りを、`Cargo.toml` の相談より先にする

- **中身**: SDR の白の明るさを読むために `Win32_Devices_Display` を足す（Open Questions 1）。滑り棒の通知が Win32 に無かったときの代わりは `DisplayInformation` の `AdvancedColorInfoChanged` で、`Graphics_Display` の機能がもう 1 つ要り、窓からの取り口は Windows 11 22621 から（Open Questions 2）。今の順だと、`shiori4-api` のセッションと `Cargo.toml` の相談を 2 回することになりうる。22621 より前の Windows で 7.5 をどう満たすか（`WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE`・画面の移りだけで読み直す）も書かれていない。
- **影響**: ウェーブの約束 ⑷（`Cargo.toml` を触るのは `shiori4-api` だけ）への例外が 2 回になる。古い Windows で滑り棒を動かしても描き直されない振る舞いが、決めの無いまま残る。
- **直し方**: タスクの最初の段を「実機の HDR の画面で滑り棒を動かしたときに届く通知を測る」にし、その結果で足す機能の語（1 語か 2 語）を決めてから、相談を 1 回で済ませる。22621 より前の振る舞い（通知の届く場面だけで読み直す）を設計に書き、要件 7.5 の範囲として開発者に確かめる。
- **要件**: 7.5・7.6、要件の Boundary Context の「同じウェーブとの約束」
- **設計の場所**: Allowed Dependencies・systems/surface_tone の「イベント」・Open Questions 1 と 2

## 設計のよいところ

- 形式と色の尺度を `color.rs` の定数だけにし、ほかのファイルは定数を引くだけにした（書き漏れを `format_tests.rs` が捕まえる）。f16 を将来の 3D と HDR の出口にするという決めに合った形で、3D の spec は `SURFACE_FORMAT` を引けば同じ色の尺度で並べる。
- `render.rs` の口の形と、読み戻しの返す型（`[u8; 4]`・1 行＝幅×4 バイト）を変えずに済む形を、コードの呼び順に当てて組んでいる。白だけが変わったときは `presented` を偽にして `damage::plan` の `PresentOnly` に乗せ、合成し直さない（実際の `damage.rs` の分かれ道と合っている）。

## 判定

- **判定**: GO
- **理由**: 境界と依存の向き（wintf は emo の crate を知らない）が守られ、要件の全項に部品と決定論の確かめがあり、残る難しさは研究の R1〜R7 として測る順まで書かれている。上の 3 件はどれも設計の中の手段の直しで、要件の働きも、f16 を土台にする決めも変えない。
- **次の手順**:
  1. 設計の討議で指摘 1〜3 を議題にし、design.md に反映する（指摘 2 は `gpu_atlas.rs`・`draw_nodes.rs` の持ち主との相談を含む）。
  2. 反映した後に `/kiro-spec-tasks compose-f16-precision` でタスクを作る。最初の段に、研究の R5・R6 の WARP の確かめと、滑り棒の通知の実機の測りを置く。
