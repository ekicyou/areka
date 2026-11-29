# ギャップ分析: balloon-text-visual-tree

- 日付: 2026-11-28（main 7a590832 の上の作業の枝 `claude/kiro-start-balloon-text-visual-tree-480324`）
- 入力: `requirements.md`（下書き・未承認）・`brief.md`（「2026-11-28 棚卸㊺の再測定」の節まで）・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` のウェーブ C29 の行）
- 方法: コードの読み（Grep・Read）だけ。外の資料は引いていない（D2D の振る舞いで決め手の要る所は「調べが要る」に回した）。
- 立場: 決めずに、事実と案と論点を並べる。決めは要件の討議と設計で行う。

---

## 分析の要約

- **置き換える相手は 1 つの型に集まっている**。文字・印・箱の文字の 3 つの面は、どれも `crates/areka-emo-text/src/surface.rs` の `TextSurface`（自前のスワップチェーン＋D3D11 の面 2 枚＋`copy_front_to_back_shifted`＋`flip`＋`present`）を共有する。`create_composition_swap_chain` の本番の使い手もこの型だけ。どれか 1 つでも残すと型が残るので、分けずに移す見立て（仮定 8）はコードの形と合う。
- **wintf の側の受け皿はそろっている**。描画面の持ち主（`OwnSurface`）の下の節（`VisualDrawContent`＝`ID2D1CommandList`）・入れ物（`composite.rs`）・計画（`damage.rs`）・平行移動の写し（作業用の絵を通すので、元と先の範囲が重なってもよい）・記録（target `wintf::damage`）・入れ物の α の当たり（`HitTest::surface_alpha()`）が在り、実 GPU で「範囲だけ＝全部」をバイトで比べるテストの型（`crates/wintf/tests/graphics/composite_systems_test.rs`）もある。足りないのは**待たない読み戻しの口**（`SurfaceReadback` は GPU の終わりを待つ口しか無い）。
- **写しが効くかは文字の側の形で決まる**。wintf は節（実体）ごとの項で比べ、写しは「どの対も同じ整数の差で動いた」ときだけ。だから行ごとに節を分ける要がある。さらに、補間が最近傍でない件にはにじみの余白 `ceil(2×拡大)` が足され、既定の行間は 2 image px なので、**補間を LINEAR にすると隣の行の範囲が必ず重なり、写しは捨てられる**（答えは合うが毎回全部になる）。
- **「今の文字の層と画素で一致」は拡大 1.0 でしか今の作りが定義していない**。今の文字の層は、拡大が整数でないとき、残す画素を丸めた位置で写し、露出した帯を真の位置で描く。今のテストも k≠1 では見本（全部描き直すオラクル）とバイトで比べず、墨の範囲の差 ≤2 物理 px で比べている。移した後の答え（写し＝全部描いた答えのバイト一致）とは、k≠1 のスクロールの後でそもそも同じにならない。
- **調べが要る大きな点は 3 つ**: ⑴ `DrawImage(命令の列)` で描いた字と、今の `DrawTextLayout` の直描きが同じ装置でバイトで一致するか（補間の種類で変わるか）。⑵ 字が足されるたびに変わる行の節が、wintf の自動の上げ下げ（1 秒に 8 回で上げる）で自分の描画面へ上がり、区画の描画面の入れ物から抜けること。⑶ 文字の画素を読むテスト（emo-text の 21 ファイルほか 5 ファイル）が、wintf の描画の係を回さないと画素が出ない形へ移ること。

---

## 1. 今の作り（調べた事実）

### 1.1 文字の面 `TextSurface`（`crates/areka-emo-text/src/surface.rs`・937 行）

- `create`（341〜405 行）: `create_composition_swap_chain`（flip model・α 掛け済み・B8G8R8A8）→ `create_composition_surface_for_swap_chain` → `SpriteVisual` に `SurfaceBrush` を付ける。描き面は D3D11 の DEFAULT の面 2 枚（全 0 で初期化）。
- 装着の 2 つの入口: 差し込み口へ `attach`（`VisualGraphics::new(sprite)`＋物理 px の `Arrangement`（拡大 1・`physical_arrangement`）を insert・`GraphicsCommandList` は入れない）と、窓の直接の子として `attach_window_child`（`surface_window_child.rs`）。
- 描く道: `back_tex()` へ D2D で描き → `flip` → `present`（`CopyResource(backbuffer, front)` → `Present(0)`）。
- 写し: `copy_front_to_back_shifted(blit)`（`CopySubresourceRegion`・元と先が別の面なので重なりの未定義は無い）。
- 読み戻し: 待つ口 `read_back`（`Map(READ)`）と、待たない口 `begin_read_back`／`PendingReadBack::try_finish`（`Map(READ, DO_NOT_WAIT)`・`DXGI_ERROR_WAS_STILL_DRAWING` を「まだ」とする）。
- 固定の層: `FixedOverlaySeam`（大きさ 0 の型・`present` の中の合成点の印だけ）。使い手は `surface.rs` の中だけ（`canvas.rs` の説明の文に名前が出るだけ）。

### 1.2 描きの計画と実行（`viewbox.rs`・`viewbox_diff.rs`・`viewbox_draw*.rs`）

- `ScrollPlanner`（純粋）が `FramePlan::{NoChange, FullClear, Update{blit, dirty, draw_lines}}` を返し、`ViewboxExecutor::render_styled`（`viewbox_draw_render.rs`・809 行）が「写し → 汚れた矩形ごとに `PushAxisAlignedClip`→`Clear`→`SetTransform(scale(k))`→交わる行の `DrawTextLayout` → `flip` → `commit`」で描く。
- スクロールの位置: `resolve_position` は `pos = block_offset × k`・`committed = round(pos)`（`viewbox.rs` 158〜164 行）。**写しは丸めた整数の物理 px で、どの拡大率でも写す**。一方、描く行の原点は真の `block_offset`（`viewbox_draw_render.rs` 171・209〜216 行）。
- 行の範囲: 実測のインクのはみ出し（`GetOverhangMetrics`・`LineOverhang`）＋守りの余白 `DIRTY_GUARD_IMG_PX = 1.0`（`viewbox.rs` 327〜328 行）。説明の文に「行間は 2px しかなく、はみ出しが行と行の隙間に収まるとは限らない」（344 行）。
- 専用の D2D DC（`D2D1_DEVICE_CONTEXT_OPTIONS_NONE`）・描き先は `create_d2d_target_bitmap`（`draw.rs` 750 行・α 掛け済み・`TARGET | CANNOT_DRAW`）・字の描画オプションは `D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT`（`draw.rs` 170 行）。**字の縁の丸め方（`SetTextAntialiasMode`）はどこでも指定していない**。
- 比べの見本: `draw.rs` の `DrawExecutor`（`#[cfg(test)]`・全部描き直し・`TextSurface` の front へ描く）。

### 1.3 印の面（`marker_surface.rs`・354 行）と箱の文字の面（`surface_window_child.rs`・233 行）

- 印の面: 場所ごとに 1 枚、`TextSurface::attach_window_child` で窓の直接の子として**文字の面の直前**（`actor_box.rs` の `marker_child_index`・窓の `Children` の中の差し込み口の位置）に挿す。矢印は専用 DC で `draw_bitmap(…, D2D1_INTERPOLATION_MODE_LINEAR)`。当たりは CPU のマスク `marker_hit_mask`（物理 px の中心を `1/k` で絵の画素へ戻し、元の絵の α を読む＝最近傍の読み）を `AlphaMaskResource`＋`HitTest::alpha_mask()` へ入れる。矢印が無くても面の大きさの空のマスクを入れる（空のままだと wintf は矩形全体の当たりへ縮退する）。押下の振り分け `MarkerSurface::hit` も同じマスクを読む。
- 箱の文字の面: シェルの窓の直接の子 `emo-text-box-surface`。挿す位置は `box_child_index`（シェルの窓の差し込み口の直後から element番号の大きい順）。当たりは字の矩形の集まりを焼いた CPU のマスク（`HitMaskCache`・2 枚の使い回し）。

### 1.4 差し込み口と並び（`crates/areka-emo-present/src/mount.rs`・317 行）

- 窓の `Children` は先頭ほど手前: `[印の面（出ていれば）, emo-text-layer-slot, emo-surface]`。`emo-surface`（`OwnSurface`・`HitTest::surface_alpha()`・拡大 k の `Arrangement`）の唯一の子が原寸のまとめの節 `emo-surface-group`（`VisualGroup{SOURCE_OVER}`）。
- 差し込み口は `Name("emo-text-layer-slot")`＋`Visual`＋`HitTest`（見えるとき `bounds()`・隠すとき `none()`）だけ。`set_visible` は `emo-surface` と差し込み口の両方を切り替える。
- `mount.rs` の説明の文: 「まとめの中は自動で上げられないので、画面の絵は surface entity の入れ物 1 枚にそろう」。

### 1.5 wintf の描画の木（使う側だけ）

- 項と比べ（`visual/draw/diff.rs`）: 件の項の `shape` は実体・版・補間・混ぜ方（位置を含めない）。範囲 `item_bounds` は外向きに丸めた `exact` に、**補間が `NEAREST_NEIGHBOR` でなければ各辺 `ceil(2 × s)`**（`s` は拡大）を足す（249〜262 行）。
- 計画（`damage.rs` `plan`）: 写しの候補は「描画面の全面」と「動かなかった矩形の切り抜き」。`scroll_check`（386〜479 行）は、まとめと図形の切り抜きが鎖に無い・`SOURCE_OVER` でない件が無い・対の取れた項がどれも同じ整数の差（f64 で `fract()==0`）・線形の部分がビットで同じ・消える項は写した後に描画面の外・入る項は写す前に描画面の外、を求める。写しの後の帯は「交わる件の範囲で動かなくなるまで広げる」（213〜232 行）。広げた矩形が全面なら `Full(CoversSurface)`。
- 入れ物（`composite.rs`）: 8 ビット BGRA・α 掛け済み・96 DPI の `ID2D1Bitmap1`。写し `shift` は**作業用の絵を通す**（338〜360 行）ので、元と先が重なってもよい。全部の描きも範囲だけの描きも `SetTransform(scale)`→`emit`（件ごとに `SetTransform(world_mat × root)`→`DrawImage(command_list, …, interpolation, composite)`・`emit.rs` 236〜247・361 行）。
- 読み戻し（`readback.rs`・228 行）: `SurfaceReadback`（`SystemParam`）の `read_pixel`・`read_all` と、`&World` で読む `surface_alpha_at`。**どれも呼び出しの中で GPU の終わりを待つ**（`D2D1_MAP_OPTIONS_READ`）。`SurfaceComposite` は `pub(crate)`。
- 記録: `render.rs` の `log_damage`（target `wintf::damage`・debug）。`render_surface` は `Changed<SurfaceGraphicsDirty>` の描画面だけを回る（225 行）＝**何も変わらない回は行そのものが出ない**。
- 自動の上げ下げ（`promotion.rs`・`PROMOTE_COUNT = 8`・`PROMOTE_WINDOW = 1000ms`）: 手動の持ち主の下の、`GraphicsCommandList` と `OwnSurface` を持たない節が対象。まとめの節の中（`ancestor_layer`）は上げない。止める口は無い（README「使い手は何も付けない（止める口も閾値の設定の口も無い）」）。上げた部分木は親の入れ物に載らない（README「読み戻し」）。

### 1.6 前例

- 計画を節へ写す: `crates/areka-emo-present/src/draw_nodes.rs`（`VisualDrawContent::new_ex(aabb, list, D2D1_INTERPOLATION_MODE_LINEAR, …)`・装置が替われば残す節の葉も差し替える `relink`）。
- 画面の外で描いて読む: `crates/areka-emo-present/src/offscreen.rs`（使い捨ての `World` に節を写し `render_tree_offscreen` で読む・同じ装置なら画面の入れ物とバイトで一致）。全部の描きだけで、写しと範囲だけの描きは通らない。
- 範囲だけ＝全部の実 GPU のテスト: `crates/wintf/tests/graphics/composite_systems_test.rs`（`EcsWorld` の `PreRenderSurface`・`RenderSurface` を HWND の無い `Window` で回し、`log_capture_kit` で `wintf::damage` の行を捕まえる・`integer_shift_copy_at_scale_1_25_matches_full_on_real_gpu` は拡大 1.25 で 4 DIP＝5 px の写し）。emo-text の dev-deps には `log-capture-kit` が既に在る。

### 1.7 文字の画素を読む使い手

- emo-text: `src/` の 20 ファイル（`*_tests.rs`・`actor_test_support.rs`・`viewbox_draw_test_support.rs`・`surface.rs`）と `tests/draw_readback_test.rs`・`tests/support/mod.rs`・`examples/emo-text-layer/drive.rs`。
- 他の crate: `crates/areka/src/mcp/dump_balloon.rs`（本番・待たない口）・`crates/areka/src/mcp/dump_balloon_gpu_tests.rs`・`crates/areka/src/runtime_tests/spine_talk_close_tests.rs`・`crates/areka-runtime/src/same_script_test_support.rs`・`crates/areka-input/src/balloon_pressed_tests.rs`（`marker_surface().window_child()` で印の面の実体を引く）。どれも公開の口 `TextLayerRuntime::surface(&ActorKey) -> Option<&TextSurface>`（`actor.rs` 475 行）・`marker_surface`（`actor_scroll.rs` 53 行）を通る。
- 別のワークスペース: `crates/pilot/examples/pilot-windows-rs-next/q7-vertical/src/old_side.rs`（`rt.surface(&actor)…read_back()`・二坑の先進坑・本線のテストの門の外）。
- 見本の値の形: 保存した画像やハッシュの見本は無い。比べは ⑴ 全部描き直すオラクルとのバイト一致（k=1.0）、⑵ 墨の数・墨の範囲・色の付いた画素の数などの述語、⑶ 数か所の透明の画素 `[0,0,0,0]`。

### 1.8 フレームの順

- `crates/areka-runtime/src/frame.rs` の `frame_system` は `Update` に載り、`run_text_scale_phase` → `run_text_phase`（`present_frame`）の順で、wintf の `PostLayout`・`PreRenderSurface`・`RenderSurface` より前（161〜250 行の説明の文）。**節の中身を `present_frame` の中で替えれば、同じ巡の合成に出る**（Requirement 1.9・4.6 は今の順のままで満たせる見込み）。

---

## 2. 要件と資産の対応

印: **在る**＝今の資産で足りる／**欠ける**＝作る物がある／**不明**＝調べが要る／**制約**＝今の作りが縛る。

| 要件 | 今の資産 | ギャップ |
|---|---|---|
| 1.1 文字を節として描く | `VisualDrawContent`（命令の列）・`draw_nodes.rs` の前例・行の TextLayout の覚え（`LineLayoutStore`） | **欠ける**: 行ごとの命令の列の記録と節の同期（文字の側の新しい部品） |
| 1.2 区画の描画面は文字の項だけ | 差し込み口は中身を持たない | **在る**（置き場の選び方で決まる・§5） |
| 1.3 まとめの外・物理 px の解像度 | 差し込み口はもうまとめの外（`emo-surface` の兄弟） | **在る**（案 A なら今のまま）・案 B は置き場を決める |
| 1.4 自前のスワップチェーンを作らない | `TextSurface` を消す | **欠ける**（消す側） |
| 1.5 位置だけの変化で描き直さない | README「位置だけの変化は…計画が何もしない（`skip`）」 | **在る**。ただし「何もしない」の行が出る形（`skip`）と、行が出ない形の 2 つがある（§7 の論点 9） |
| 1.6 枠より手前・印より奥 | 窓の `Children` の並び | **在る**（案 A）／**制約**（案 B は `marker_child_index`・`box_child_index` が差し込み口の位置を読む） |
| 1.7・1.8 隠す・当たり・押下 | `VisualMount::set_visible`・`HitTest::bounds()`・泡立ち | **在る**（案 A）・案 B は泡立ちの道に `emo-surface` が挟まる（不明） |
| 1.9 同じフレームの合成 | `frame_system` の順（§1.8） | **在る** |
| 2.1 送りは整数の物理 px | `committed = round(pos)` | **在る**。ただし節の位置の置き方で wintf に届く差が整数か決まる（§4.3） |
| 2.2 写し＋露出した帯 | wintf の写し | **不明**: 行ごとの節・補間・行の範囲の重なりで決まる（§4.2） |
| 2.3 整数にならない送り | wintf は写さず範囲だけ | **制約**: 今の文字の層は整数でない拡大でも丸めて写す。2.3 の場面が来るかは節の位置の置き方次第（§4.3） |
| 2.4 変化なし | `Changed<SurfaceGraphicsDirty>` が立たない | **在る**（行は出ない） |
| 2.5 字が足されただけ | 行の節の版が上がる | **不明**: 自動の上げ下げ（§4.4） |
| 2.7 自前の写しと計画を持たない | `ScrollPlanner` の写しの部分・`copy_front_to_back_shifted`・`flip` | **欠ける**（消す側）。`ScrollPlanner` の位置の量子化（`committed`）と選択肢の当たりへの写し（`to_window_physical`）は残す必要がある |
| 3.1 移す前と後の一致 | オラクル `DrawExecutor`（`TextSurface` に描く） | **欠ける**: 今の面を消した後に「移す前」を何で描くか（§7 の論点 1）。**不明**: `DrawImage(命令の列)` と直描きのバイト一致（§4.1） |
| 3.2・3.3 写し・範囲＝全部 | wintf の保証（WARP・実 GPU のテスト） | **在る**（wintf が保証）。文字の形で固めるテストは**欠ける** |
| 3.4 整数でない拡大 | 今の見本は k≠1 で墨の範囲の差 ≤2px | **制約**: 今の文字の層の画素は k≠1 のスクロールの後で履歴に依る（§4.3） |
| 4.1〜4.6 印の面 | `marker_surface.rs`・CPU のマスク | **欠ける**: 窓の子の描画面の持ち主＋矢印の節。当たりの読み先は論点（§3 仮定 6） |
| 5.1〜5.5 箱の文字の面 | `surface_window_child.rs`・`HitMaskCache` | **欠ける**: 窓の子の描画面の持ち主へ。当たりのマスクは絵と別なので今のまま持ち越せる |
| 6.1・6.2 固定の層 | `FixedOverlaySeam`（使い手 0） | **在る**（置き場の決めだけ・§3 仮定 3） |
| 7.1 寸・拡大率の変化 | wintf が描画面の寸を合わせ `Full(Scale)` | **在る** |
| 7.2 上限 | `over_surface_limit`（`actor_present.rs` 47 行） | **在る**（文字の側の前の確かめをそのまま使う） |
| 7.3 装置の作り直し | `drop_renders_after_device_change`（`actor_present.rs` 148 行）・命令の列は装置に結び付く | **在る**（捨てて作り直す今の道を節にも当てる） |
| 7.5・7.6 失敗と記録 | log-first の型（`device_err`）・wintf の `Full` の理由の記録 | **在る** |
| 8.1〜8.4 `dump_balloon` | 待たない口 `begin_read_back`／`try_finish` | **欠ける**: wintf の入れ物を待たずに読む口が無い（§3 仮定 7） |
| 8.5 テストの読み戻し | `read_back`（`TextSurface`） | **欠ける**: wintf の描画の係を回して入れ物から読む足場（§4.5） |
| 8.6 例 | `examples/emo-text-layer/drive.rs`（827 行） | **欠ける**（読み戻しの移し） |
| 9.1〜9.3 決定論のテスト | wintf の `composite_systems_test` の型・`log-capture-kit` | **欠ける**（文字の形のテスト） |
| 9.4 実 GPU で画面に出る | wintf のテストの `read_wuc_surface`（`CopySurface`・テストの中だけ） | **欠ける**（emo-text から使える形が無い・写すか wintf のテストの足場を公開するか） |
| 9.7 emo2 の実機 | `wintf::damage` の行 | **在る**（`RUST_LOG` で `wintf::damage=debug` を開ける） |
| 10.1 1,000 行 | `surface.rs` 937・`viewbox_draw_decoration_tests.rs` 966・`viewbox_draw_render.rs` 809・`actor_present.rs` 866 | **制約** |
| 10.3 結線の入口を変えない | `frame/{attach,wiring,scale_text,drain_resnap}.rs` は `TextSurface` を名指ししない | **在る**（案 A なら `frame/` は触らずに済む見込み） |

---

## 3. 仮定 1〜8 のコードの根拠

### 仮定 1（画素の一致の許容差）— **一部を支え、一部と食い違う**

- 支える根拠: `tech.md` Testing は「合成の答えの画素」を WARP・±1、差分の描き直しを同じ装置でバイト一致と定める。wintf の `composite_systems_test.rs` はこの形で固めている。
- 食い違う根拠: 今の文字の層の見本は **k=1.0 でだけバイト一致**（`viewbox_draw_live_diff_tests.rs` 35・51 行「k=1.0＝byte 一致の受け入れ基準」）。k=1.25 では「確定 content は whole-pixel blit で量子化・ダーティは真位置」で、見本との比べは**墨の範囲の差 ≤2 物理 px**（同 ファイル 325〜330・378〜394 行）。つまり今の文字の層の k≠1 のスクロールの後の画素は、スクロールの経路（何回に分けて送ったか）で変わる。移した後は写し＝全部描いた答え（バイト）が wintf の保証なので、**k≠1 のスクロールの後は「今の文字の層の画素」と一致させる相手が定まらない**。Requirement 3.1 と 3.4 の組み合わせ（1.25・1.5 で移す前と一致）は、そのままでは成り立たない。
- 今のテストは保存した見本の値を持たない（§1.7）。「見本の値を変えずに通す」（8.5）は、述語とオラクルとの比べを変えないことになる。
- 今のテストは実 GPU（`GraphicsCore::new()`）で回っている。移す前の描き方（自前のスワップチェーン）が WARP の装置で作れるかは確かめていない（Requirement 9.1 は WARP と書く）。

### 仮定 2（文字の区画の置き場）— **どちらも成り立つ。今の並びを読む所があるので、差し込み口の位置を変えると波及する**

- 今の差し込み口は窓の直下・`emo-surface` の兄弟・`Children` の先頭寄り（`mount.rs` 180〜211 行）。原寸のまとめの節の外なので、Requirement 1.3 は今の位置のまま満たす。
- 差し込み口は中身の無い `Visual` で、README「中身の無いまとめ役の Visual は、`WorldVisual` が無いと描画面の持ち主になり、子孫を訪れない」。差し込み口に `OwnSurface` を足して子に行の節を置けば、今の位置のまま「自分の描画面を持つ区画」になる（`mount.rs` を触らずに済む見込み・文字の側が `VisualGraphics` を insert している今の作りと同じ置き方）。
- brief の推す形（`emo-surface` の直下）にすると、`marker_child_index`（窓の `Children` の中の差し込み口の位置を探す・`actor_box.rs` 522〜532 行）と `box_child_index`（シェルの窓の差し込み口の直後に挿す・506〜518 行）が差し込み口を窓の子として探すので、並びの決めを作り直すことになる。押下の泡立ちの道に `emo-surface` が挟まる（`emo-surface` が押下を受けるかは調べていない）。
- 今の差し込み口の `Arrangement` は物理 px・拡大 1（`surface.rs` 282〜294 行の `physical_arrangement`）。

### 仮定 3（固定の層の差し込み点）— **支える**

- `FixedOverlaySeam` は大きさ 0 の型で、使い手は `surface.rs` の中だけ（`present` の合成点の印・2 つのテスト `fixed_overlay_seam_is_type_only`・`fixed_overlay_seam_does_not_alter_readback`）。`present` が無くなると「合成点」という置き場の意味が無くなるので、残すなら型の意味（描画の木の中のどこか）を言い直すことになる。消して置き場の決まりを申し送る案も、消すのは型 1 つとテスト 2 本だけ。

### 仮定 4（使い手が 0 になる供給面の口）— **支える**

- `create_composition_swap_chain`（`crates/wintf/src/com/dxgi.rs` 31 行）と `create_composition_surface_for_swap_chain`（`crates/wintf/src/com/wuc.rs` 38・54 行）の本線の使い手は `surface.rs` だけ。消した後も wintf 自身のテスト（`com/wuc.rs` 202〜225 行の往復のテスト）が使う。先進坑（`crates/pilot/examples/pilot-windows-rs-next/q4-wuc/src/wuc.rs`）は自分の写しを持つので影響しない。`instant-to-interrupt-ticks` は `com/wuc.rs` を触る（roadmap・brief）。

### 仮定 5（写しの効きをどこまで固めるか）— **条件つきで支える。補間を LINEAR にすると前提が崩れる**

- 写しの判定は節（実体）ごとの項の対で行う（`damage.rs` `scroll_check`）。区画の中を 1 本の命令の列にすると、スクロールで中身が変わり写しは効かない。**行ごとに節を分けることが前提**。
- にじみの余白は補間で決まる（`diff.rs` 249〜262 行）: `NEAREST_NEIGHBOR` なら 0、それ以外は `ceil(2×s)`（拡大 1 で 2 px・拡大 2 で 4 px）。既定の行間は `line_gap: 2.0` image px（`state.rs` 69 行）。emo-present の節は LINEAR を使う（`draw_nodes.rs` 288・300 行）。文字の行の節を LINEAR にすると、隣り合う行の範囲は余白だけで 2 px 以上重なり、帯を「交わる件で広げる」規則（`damage.rs` 213〜232 行）が行から行へ広がって全面になり、`Full(CoversSurface)` へ倒れる。
- `NEAREST_NEIGHBOR` にしても、行の範囲（節の `local_aabb`）にはインクのはみ出し（今の `LineOverhang`＋守り 1 px）を含める要がある。はみ出しが行間を越える字（今の説明の文が認める）では重なる。
- 写しの候補は「描画面の全面」（区画が自分の描画面を持つ形）。消える行（上へ送り出される行）は写した後に描画面の外に出る要があり（`damage.rs` 457〜466 行）、送り出しの途中の行（端に掛かる行）を節として残すか消すかで判定が変わる。今の文字の層は、見える窓の行と、はみ出し込みで面に掛かる行を描く。
- タイプライターで最後の行が伸びた同じフレームに送りが起きると、その行の対が取れず（`shape` は同じでも範囲が動く）、写しの候補が捨てられうる。

### 仮定 6（印の当たりの読み先）— **どちらも作れる。2 つの道で当たりの縁が違う**

- 今: CPU のマスク（`marker_hit_mask`・物理 px の中心を `1/k` で元の絵へ戻して α を読む＝最近傍）・閾値は `AlphaMask` の 128（`hit_test/mod.rs` 221 行）。押下の振り分け `MarkerSurface::hit` も同じマスクを読む。
- 描画の木の側: `HitTest::surface_alpha()` は印の描画面の入れ物の α を読む（128 未満は当たらない・`surface_alpha_hits`）。入れ物の α は LINEAR で拡大して描いた後の値なので、k≠1 のとき縁の画素で今の最近傍の読みと違いうる（Requirement 4.3「今の当たりの範囲と同じ」に対し、縁の画素が変わる）。押下の振り分けも入れ物を読む形にするなら、`marker_at_point` の答えを `surface_alpha_at` から出すことになる。
- 開発者の方針（記憶「描画・当たり判定の絵は GPU（D2D）が前提・CPU 案を推奨に出さない」）は後者を指す。箱の文字の当たり（字の矩形の集まり）は絵の α でないので、今の `AlphaMaskResource` のまま持ち越せる。

### 仮定 7（`dump_balloon` の待たない読み出し）— **支える（wintf に口が要る）**

- `SurfaceReadback::read_all`／`read_pixel`・`surface_alpha_at` はどれも `D2D1_MAP_OPTIONS_READ` で GPU の終わりを待つ（`composite.rs` 423〜478 行・`readback.rs` 127〜139 行「呼び出しの中で同期して読み、GPU が合成を終えるまで待つ」）。`SurfaceComposite` は `pub(crate)` なので、emo-text や本体からは入れ物の絵に届かない。
- 今の `dump_balloon` は「積み込み（`CopyResource`＋`Flush`）は UI スレッド・読み出しは後のフレームで `DO_NOT_WAIT` で覗く・重ね合わせと PNG は別のスレッド」（`dump_balloon.rs` 1〜9・92〜104 行）。同じ形を保つなら、wintf の `readback.rs` に「積んで札を返す」「待たずに覗く」の 2 つの口が要る。`readback.rs` はウェーブの約束で禁じた `visual/draw/`・`draw_content.rs` の外。
- 自動の上げ下げで行が上がると、区画の描画面の入れ物には載らない（§4.4）。読む口は上がった子孫の入れ物も重ねる要がある（`surface_alpha_at` の重ね方の前例・`readback.rs` 53〜99 行）。

### 仮定 8（分割しない）— **支える**

- 印の面も箱の文字の面も `TextSurface` の上に立つ（`MarkerSurface { surface: TextSurface, … }`・`attach_window_child`）。どちらかを残すと `TextSurface`・`create_composition_swap_chain` の使い手が残り、Requirement 1.4・2.7 が満たせない。
- 規模の見立ては §6。

---

## 4. 決め手になる技術の点

### 4.1 画素の一致の見込み（字の縁・ClearType・α 掛け済み）

- 字の縁の丸め方: 今の道も wintf の道も `SetTextAntialiasMode` を呼ばない（emo-text・wintf を grep して 0）。先進坑の測り（`crates/pilot/examples/pilot-windows-rs-next/README.md` 560・571 行）は、今の道の黒い字の墨が B=G=R＝**グレースケールで ClearType ではない**ことを示す。移した後も描き先は α 掛け済みの 8 ビット BGRA（入れ物）なので、ClearType への変わりは起きない見込み。
- α 掛け済み: 今の描き先（`create_d2d_target_bitmap`）も入れ物（`create_bitmap`）も `DXGI_FORMAT_B8G8R8A8_UNORM`＋`D2D1_ALPHA_MODE_PREMULTIPLIED`＋96 DPI で同じ。
- 描く命令の違い: 今は `SetTransform(scale(k))`→`DrawTextLayout(origin)` を直に描く。移した後は、行の命令の列（記録の中で `DrawTextLayout`）を `SetTransform(world_mat × scale)`→`DrawImage(command_list, None, None, interpolation, SOURCE_OVER)` で再生する。D2D が命令の列を中間の絵を経ずにベクタのまま再生するなら同じ画素になる見込みだが、**補間の種類（LINEAR と最近傍）や切り抜きの範囲で答えが変わるかは測っていない**（wintf は「絵を変形して描く件の答えは描く範囲で 1 段変わりうる（WARP で測った）」と書く・`damage.rs` 209〜211 行）。→ 調べが要る 1。
- 行の中の絵（行の中の印・`marker_bitmap`）と色つきの字（`ENABLE_COLOR_FONT`）も命令の列の中で描くことになる。行の中の印の絵は命令の列の中で変形して描く絵なので、上の「描く範囲で変わる」の当たりうる場所。

### 4.2 写しが効く形

- 行ごとに節を分け、行の節の補間を `NEAREST_NEIGHBOR` にし（にじみの余白 0）、節の範囲を「行の矩形＋インクのはみ出し」にする形で、横書き・縦書きとも区画の描画面の全面の候補が効く見込み（§3 仮定 5）。
- 下線・選択肢の帯（塗り）・選択肢の印は、行の節の命令の列に含めるか、別の節にするかで、範囲の重なり方が変わる。今の `viewbox_draw_decoration.rs`・`viewbox_draw_underline.rs` は行ごとに描く。

### 4.3 節の位置の置き方（拡大率と送りの量）

2 つの形がある。

- **形 1（持ち主に拡大 k・節は image px）**: `emo-surface` と同じく持ち主の `Arrangement` の拡大を k にし、行の節の位置を image px（`dy + block_offset`）で置く。記録は今と同じ image px の原点。wintf が `world_mat × scale(k)` で描くので、送りの差は `Δblock_offset × k`。拡大 1.25 で 15 image px の送りは 18.75 px になり、写さず範囲だけになる（Requirement 2.3 の場面）。行の原点は今の全部描き直すオラクルと同じ式になる。
- **形 2（持ち主は物理 px・拡大 1・節は整数の物理 px）**: 今の差し込み口と同じ物理 px の `Arrangement` のまま、命令の列の記録の中で `scale(k)` と行の原点を掛け、行の節の位置を `−committed`（整数の物理 px）だけずらす。送りの差はどの拡大率でも整数なので、写しが効く。f32 の積の丸めで差が整数から外れる心配が無い（wintf の判定は f64 で `fract()==0`・`damage.rs` 431〜454 行）。ただし行の原点は「記録の中の真の位置 × k ＋ 整数のずれ」になり、今の k≠1 の道（残す画素は丸めて写し、帯は真の位置）とも、今のオラクル（全部を真の位置）とも、k≠1 では一致しない。k=1.0 で行の位置が整数なら、どちらの形も今と同じ式になる。
- 選択肢の当たり（`to_window_physical` が `committed` を読む・`actor_present.rs` 520〜546 行）と箱の字の矩形（`glyph_cells`）は、描いた位置と同じ `committed` を読む要がある。形 2 ならそのまま合う。

### 4.4 自動の上げ下げ

- 字が足されるたびに最後の行の節の中身が替わる。タイプライターが 1 秒に 8 字を越える速さで進むと、その行の節は `PROMOTE_COUNT = 8`・`PROMOTE_WINDOW = 1000ms` で自動の持ち主へ上がりうる。上がると、⑴ 区画の描画面の入れ物から抜ける（`dump_balloon` とテストの読み戻しが欠ける）、⑵ 上げ下げで画素は「境界から離れた画素で ±1」（README 56 行）で、バイトの一致の主張（3.2・3.3）の外に出る、⑶ `wintf::damage` の行が区画と上がった持ち主の 2 本に割れる。
- emo-present はこれをまとめの節で避けている（`mount.rs` の説明の文）。まとめの節に入れると写しが効かなくなる（`scroll_check` は鎖のまとめを拒む）。止める口は wintf に無い。roadmap は「`wintf-surface-auto-promotion` は待たない＝今の wintf のまま通る（棚卸㊳）」と書くが、上がる側の振る舞いは確かめていない。→ 調べが要る 2。

### 4.5 テストの足場

- 今のテストは `World::new()`＋`Compositor`＋`GraphicsCore` だけで、wintf の描画の係を回さない（`tests/support/mod.rs`・`src/actor_test_support.rs`）。移した後は、行の節を置いても wintf の `PreRenderSurface`・`RenderSurface` を回すまで入れ物に画素が出ない。読む足場は 2 つの前例がある: ⑴ `EcsWorld` を HWND の無い `Window` で回す（wintf `composite_systems_test.rs` の `setup`・`frame`）＝写しと範囲だけの描きも通る、⑵ `render_tree_offscreen`（使い捨ての木・全部の描きだけ）。
- 写しが効いたかを固めるテストは、⑴ の形で `wintf::damage` の行を捕まえる（`log-capture-kit` は既に dev-deps）。

### 4.6 文字の層の部品の分かれ目

- 残す: 配置（`layout*`）・選択肢（`choice*`）・装飾の値（`state_decoration*`・`look*`）・`ScrollPlanner` の位置の量子化（`resolve_position`・`committed`）・行の TextLayout の覚え（`LineLayoutStore`）・書体の台帳（`FontCatalog`）・ブラシの覚え（`BrushCache`）。
- 置き換える: `ViewboxExecutor::render_styled` の「写し → 汚れた矩形 → flip → commit」の部分（行ごとの命令の列を記録して節へ置く部品へ）・`viewbox_draw_plan.rs`（縮退の判定）・`ScrollPlanner` の汚れた矩形の導出（`viewbox_diff.rs` の `derive_dirty_with_overhangs`）。
- 消す: `TextSurface` の供給面の部分・`PendingReadBack`（wintf の口へ移すなら）・`DrawExecutor` の描き先（オラクルを残すなら描き先を絵へ替える）。

---

## 5. 実装の道の案

### 案 A: 差し込み口をそのまま文字の区画の描画面の持ち主にする（今の並びを保つ）

- 普通のバルーン: 文字の側が差し込み口に `OwnSurface`（と拡大の決め・§4.3）を足し、子に行の節（`VisualDrawContent`）を置く。片付けは `OwnSurface` と子の節を外す（今の `release` が `VisualGraphics`・`Arrangement` を外す所）。
- 印の面: 窓の直接の子の描画面の持ち主（`emo-text-marker-surface`・`OwnSurface`）＋矢印の節（絵の葉・LINEAR）。挿す位置は今の `marker_child_index`。
- 箱の文字の面: シェルの窓の直接の子の描画面の持ち主（`emo-text-box-surface`）＋行の節。挿す位置は今の `box_child_index`。当たりは今の `AlphaMaskResource` のまま。
- 触る所: emo-text の `surface.rs`・`surface_window_child.rs`・`marker_surface.rs`・`viewbox_draw*.rs`・`actor_present.rs`・`actor.rs`・`actor_scroll.rs`・`lib.rs`（ファイルの一覧の番人）と兄弟のテスト・`tests/support/mod.rs`・例。`mount.rs` と `frame/` は触らずに済む見込み。
- ✅ 並び・当たり・押下の道が今と同じ。✅ 約束（`mount.rs` から宣言・`frame/` の入口を保つ）に最も合う。❌ 差し込み口の部品を文字の側が足し引きする今の作り（emo-present の持ち物に emo-text が部品を挿す）が続く。

### 案 B: 文字の区画の持ち主を `emo-surface` の直下（まとめの節の兄弟）に置く（brief の推す形）

- `mount.rs` が区画の持ち主（`OwnSurface`）を `emo-surface` の子として作り、差し込み口の意味を言い直す。
- ✅ 「描画面の持ち主の直下」という brief の言葉どおり。❌ `marker_child_index`・`box_child_index` の並びの決めが変わる。❌ 押下の泡立ちの道に `emo-surface` が挟まる（確かめが要る）。❌ 箱の文字はシェルの窓の子なので、普通のバルーンと箱で置き場の形が割れる。

### 案 C: 区画の中を 1 本の命令の列にする（行に分けない）

- ✅ 部品が少ない。❌ スクロールのたびに命令の列が替わり、写しが効かない（Requirement 2.2 を満たせない）。採らない見込みの比べの対照として挙げる。

### 案に共通する選び（§7 の論点へ）

- 節の位置の置き方（§4.3 の形 1・形 2）。
- 行の節の補間（LINEAR か最近傍か・§4.2）。
- 下線・選択肢の帯・行の中の印を行の節に含めるか分けるか。
- 「移す前」の見本の描き方（§7 の論点 1）。

---

## 6. 規模と危うさ

- **規模: L〜XL**（brief の見立ては L・16〜20）。本番の部品は案 A で中くらいだが、文字の画素を読むテストのファイルが emo-text だけで 21、他の crate に 5 あり、読む足場を wintf の描画の係を回す形へ替える仕事が大きい。`viewbox_draw_decoration_tests.rs`（966 行）・`surface.rs`（937 行）は上限の近くで、足すより分けるか減らす形になる。
- **危うさ: 高**。⑴ `DrawImage(命令の列)` と直描きのバイト一致が測られていない（§4.1）。⑵ 自動の上げ下げが行の節を上げる（§4.4）。⑶ wintf の待たない読み戻しの口が無い（§3 仮定 7）。⑷ k≠1 の「今と一致」の定義が今の作りに無い（§3 仮定 1）。どれも設計の前に答えを決めないと、タスクの数が動く。

---

## 7. 設計へ持ち越す決め（要件の討議に出す論点）

1. **「移す前」の見本**: 今の面（`TextSurface`）を消した後、Requirement 3.1 の「今の文字の層」を何で描くか。案: ⑴ 今の `DrawExecutor` の描き方（直描き・全部描き直し）を、スワップチェーンでなく D2D の絵へ描くテストの見本として残す、⑵ 移す途中のタスクでだけ新旧を並べて比べ、今の面と一緒に見本も消す、⑶ 見本を持たず、述語（墨の数・範囲）と wintf の写し＝全部の一致だけで固める。
2. **拡大が整数でないときの一致の相手**: 今の文字の層の k≠1 のスクロールの後の画素は経路に依る（§3 仮定 1）。案: ⑴ k≠1 は「移した後の全部描いた答え」と墨の範囲の差 ≤2px（今の見本と同じ物差し）で今と比べる、⑵ k≠1 でもスクロールの前（送っていない状態）だけ今とバイトで比べる、⑶ 新しい答え（形 2 の量子化した位置）を正として、今との差を記録だけする。
3. **節の位置の置き方**: §4.3 の形 1（持ち主に k・image px・送りが整数でない拡大では写さない＝Requirement 2.3 の場面が来る）か形 2（持ち主は物理 px・節は整数の物理 px・どの拡大でも写す＝2.3 の場面が来ない）。形 2 なら Requirement 2.3 は「起きない」と書き換える論点になる。
4. **行の節の補間**: LINEAR（emo-present の節と同じ・にじみの余白で行の範囲が必ず重なり写しが捨てられる）か `NEAREST_NEIGHBOR`（余白 0・命令の列の再生の画素が変わらないかは調べが要る）。
5. **自動の上げ下げへの備え**: 行の節が上がることを受け入れて読む口で子孫を重ねるか、上がらない形にするか（まとめの節は写しを殺す・wintf に止める口は無い・`wintf-surface-auto-promotion` の側へ口を申し送る案もある）。
6. **印の当たりの読み先**（仮定 6）: CPU のマスクのまま（今と画素で同じ当たり）か、入れ物の α（`HitTest::surface_alpha()`・開発者の GPU の方針・k≠1 で縁の画素が変わる）か。押下の振り分け（`marker_at_point`）の読み先も同じ決め。
7. **`dump_balloon` の待たない読み出し**（仮定 7）: wintf の `readback.rs` に「積む・待たずに覗く」の口を足す（上がった子孫を重ねるかも含む）か、別の読み方（待つ口を UI スレッドの外で使えるか・読む回だけ `render_tree_offscreen` で描くか）。
8. **文字の区画の置き場**（仮定 2）: 案 A（差し込み口のまま・並びと押下の道が今と同じ）か案 B（`emo-surface` の直下・並びの決めを作り直す）。
9. **「何もしない」の記録の形**: wintf は変わらない描画面を回らないので、Requirement 2.4 の回は `wintf::damage` の行そのものが出ない。位置だけの変化（1.5）は `skip` の行が出る。要件の文を「行が出ないか `skip`」に分けるか。
10. **固定の層の型**（仮定 3）: `present` の合成点が無くなった後、`FixedOverlaySeam` を描画の木の中の置き場の印として言い直して残すか、消して決まりを申し送るか。
11. **公開の口の形**: `TextLayerRuntime::surface`・`marker_surface` は `&TextSurface` を返し、areka・areka-runtime・areka-input のテストと先進坑が使う。描画面の持ち主の実体（`Entity`）を返す口へ替えるか。

**要件の討議での振り分け**: 開発者に聞く議題＝1・2（画素の物差し）・3〜4 の「どの拡大率でも写しを効かせるか」という見え方の決め・5（上がったときの見え方の決め）・6・7・10 と、供給面の口を消すか。設計フェーズ（`/kiro-design`）で決める＝3（形 1・形 2 の作り）・4（補間の種類）・5 の手段（上げを止めるか読む側で重ねるか）・7 の口の形・8（案 A・案 B）・11、と下線・選択肢の帯・行の中の印を行の節に含めるか分けるか。9 は要件の文を直した（Requirement 1.5・2.4）。

---

## 8. 調べが要る項目（Research Needed）

1. **命令の列の再生と直描きのバイト一致**（実 GPU と WARP）: 同じ `IDWriteTextLayout` を ⑴ `SetTransform(scale(k))`＋`DrawTextLayout` で直に描く、⑵ 命令の列へ記録して `DrawImage`（LINEAR・`NEAREST_NEIGHBOR`）で描く、を k=1.0・1.25・1.5・2.0、横書き・縦書き・色つきの字・行の中の印で比べる。切り抜きの範囲（範囲だけの描き）で答えが動くかも見る。
2. **自動の上げ下げの当たり方**: タイプライターの速さ（emo2 の既定の字の間隔）で最後の行の節が上がるか、上がったとき区画の入れ物・`wintf::damage` の行・写しがどうなるか。上げない形（`later_content_overlap` などの見送りの形に当たるか）も含む。
3. **行の範囲の重なり**: emo2 のバルーンと StayseeBalloon の見本で、実測のインクのはみ出し＋守りの余白を足した行の範囲が隣の行と重なるか（重なれば写しは捨てられる）。今の `LineOverhang` の値を見本で数える。
4. **待たない読み戻しの作り**: 入れ物（`ID2D1Bitmap1`・D2D が作った絵）から `GetSurface` で D3D11 の面を取り `CopyResource`＋`Map(DO_NOT_WAIT)` で覗けるか、D2D の `CPU_READ` の絵だけで待たずに覗けるか。
5. **移す前の描き方が WARP で作れるか**: Requirement 9.1 が WARP で比べるなら、今の自前のスワップチェーンの道（`create_composition_swap_chain`）が WARP の装置で作れるか（作れなければ、比べは見本（論点 1 の ⑴）を通す）。
6. **押下の泡立ち**（案 B を採るときだけ）: 区画の持ち主を `emo-surface` の子にしたとき、送り手から窓への泡立ちの途中で `emo-surface` が押下を受けるか。

---

## 9. 触るファイルの見立てと約束の照合

- **ウェーブの約束の中**: emo-text の `src/{surface, surface_window_child, marker_surface, actor_present, actor_scroll, draw, actor, lib}.rs`・`src/viewbox_draw*.rs`・`tests/{support/mod, attach_wiring_test}.rs`・`examples/emo-text-layer/drive.rs`・本体の `mcp/dump_balloon.rs`・`runtime_tests/frame_attach_carry_tests.rs`。
- **約束の一覧に無いが触る見込み**（同じウェーブのほかの 7 本の触る所とは重ならない）: `crates/areka/src/mcp/dump_balloon_gpu_tests.rs`・`crates/areka/src/runtime_tests/spine_talk_close_tests.rs`・`crates/areka-runtime/src/same_script_test_support.rs`・`crates/areka-input/src/balloon_pressed_tests.rs`（公開の口 `surface`・`marker_surface` の形を替えるとき）・`examples/emo-text-typewriter-demo.rs`・`src/viewbox.rs`・`src/viewbox_diff.rs`・`src/actor_box.rs`（並び）・emo-text の文字の画素を読む `src/*_tests.rs` の約 20 本。
- **wintf**: `readback.rs` に口を足すなら触る（約束で禁じた `visual/draw/`・`draw_content.rs` の外・同じウェーブの `draw-methods-blend` は `draw_content.rs`・`draw/emit.rs` だけ）。`com/dxgi.rs`・`com/wuc.rs` は残す（仮定 4）。
- **触らずに済む見込み**: `crates/areka-emo-present/src/mount.rs`（案 A のとき）・`crates/areka-runtime/src/frame/{attach, wiring, scale_text, drain_resnap}.rs`（どれも `TextSurface` を名指ししない）。brief の触るファイルの一覧より狭くなりうる。
- **先進坑**: `crates/pilot/examples/pilot-windows-rs-next/q7-vertical/src/old_side.rs` は `rt.surface(&actor)…read_back()` を使う。別のワークスペースで本線のテストの門の外だが、公開の口を替えると組み立てが通らなくなる（`two-tunnel.md` の扱いに従う）。
- **番人**: `lib.rs` の `PURE_SOURCES`（92 本）と `SOURCES_OUTSIDE_THE_PURE_SCAN` の 2 つの一覧が全ソースのファイルを数える。ファイルを足す・消すたびに一覧を合わせる（roadmap の「emo-text に新しいソースファイルを足す spec」の席）。

---

## 次の段

- 要件の討議（`/kiro-requirements-discussion balloon-text-visual-tree`）で §7 の論点を決める。特に論点 1〜5 は設計の形とタスクの数を動かす。
- 調べが要る 1〜4 は、設計の前の小さな測り（WARP と実 GPU の使い捨てのテスト）で答えを持ってから `/kiro-design balloon-text-visual-tree` へ進むのがよい。

---

## 設計の段（2026-11-28・`/kiro-design`）

- 発見の種類: 軽い発見（既存の系の広げ・新しい依存 0・外の資料は引かない）。コードの読みは下請けの調べ 3 本（wintf の描画の木の口・emo-text の今の作り・使い手）と、`promotion_shape.rs`・`readback.rs`・`composite.rs`・`mount.rs`・`balloon_pressed.rs` の直の読み。
- 読んだ決め: アーキテクチャ決定の索引のうち「Visual が最小の描画単位」「当たりの絵は GPU・CPU 案を推さない」「当たりは α ≥ 0.5」「時刻は正確に」「DPI 追従」「今の絵の形に合わせすぎない」「あるべき姿で検討」「1 フレーム遅らせない」。

### 調べの記録

#### 写しが効く形（§4.2・§4.3 の決め）
- **事実**: wintf の項の `shape` は実体・版・補間・混ぜ方（位置を含めない）。版は `Visual`・`VisualDrawContent`・`VisualGroup` の変化の印で上がる（`world_visual.rs` 365〜367 行）。写しの条件（`damage.rs` `scroll_check`）は、対の取れた項がどれも同じ f64 の原点の差・差が整数・対の順が崩れない・消える項は写した後に外・入る項は写す前に外。
- **決め**: 形 2。区画の持ち主は物理ピクセル・拡大 1。行の命令の列は `scale(k)` と台詞の座標（送りを含まない）で記録し、行の節の offset は (0,0)。送りは送りの節（行の節の親）の offset＝−`committed`（整数）だけで表す。端数が命令の列の中に閉じるので、行列の積の丸めで差が整数から外れない。行の節を直に動かす形は、送るたびに全部の行が更新として数えられ、自動の上げ下げで全部の行が上がりうるので採らない。
- **補間**: `NEAREST_NEIGHBOR`（にじみの余白 0）。LINEAR は `ceil(2×k)` の余白で隣の行どうしが必ず重なる。
- **範囲**: 守りの余白 `DIRTY_GUARD_IMG_PX`（`ceil(1×k)`）は足さない。拡大 1.25 で 2 px ずつ足すと既定の行間 2.5 px を越える。帯の広げは「交わる件」を鎖でたどるので、一部の行だけが重なっても全面へは届かず写しは残る（全部の隣どうしが重なるときだけ全面）。

#### 自動の上げ下げ（§4.4）
- **事実**: 更新は「見えていて版が上がった」か「`VisualTransform`・`Arrangement` が変わった」で数える（`world_visual.rs` 389〜392 行）。対象は窓の下の `WorldVisual` を持つ節（`OwnSurface`・`GraphicsCommandList` が無い）。見送りの形に `out_of_bounds`（部分木の範囲が親の描画面に収まらない）・`contains_owner` など（`promotion_shape.rs`）。上げた形の部分木は親の入れ物から抜け、`surface_alpha_at` だけが重ねて読む。
- **含み**: タイプライターの最後の行の節は上がりうる（仮定 9 で受け入れ済み）。送りの節も 1 秒に 8 回を越える送りが続けば上がりうる（収まらない行が在る間は `out_of_bounds`）。設計の Open Questions 1 に挙げた。
- 時刻は `FrameTime(TimePoint)` の資源で差し込める（無ければ相は変わらない）。

#### 待たない読み戻し（§8.4 の答え）
- **事実**: wintf に待たない口は無い。`SurfaceComposite` は `pub(crate)`・欄は非公開だが、`pub(crate)` の `copy_to(dst_dc, offset)`（透明に塗って入れ物を NEAREST・SOURCE_OVER で描く）と `create_bitmap` が在り、`readback.rs` から使える。`readback.rs` の公開の物は `graphics/mod.rs` の `pub use readback::*` で外へ出る。
- **決め**: `readback.rs` だけで、D3D11 の面から作った D2D の的へ `copy_to` で描き（上げた子孫は一時の的を経て原点へ重ねる）、STAGING へ `CopyResource`＋`Flush`、後で `Map(READ, DO_NOT_WAIT)`。今の文字の層の `PendingReadBack` と同じ道で、`GetSurface` の振る舞いに頼らない。`composite.rs` に触らない。

#### 区画の置き場（仮定 2）
- **事実**: 差し込み口は `WorldVisual` を持たないので、規則 `wants_own_surface` でもう持ち主の側。mount は差し込み口の `Arrangement` を書かない（`set_layout` は `emo-surface` とまとめの節だけ）。`set_visible` は差し込み口の可視と `HitTest` を切り替える。
- **決め**: 案 A（差し込み口そのものに `OwnSurface`）。当たりと押下の道・重なりの順の決め（`marker_child_index`・`box_child_index`）が今の実体のまま、箱と印と同じ「窓の直接の子の持ち主」の形にそろい、物理ピクセルで描くために 1/k を打ち消す要が無い。案 B は採らない。

#### 印の当たり（仮定 6）
- 押下の受け口（`on_balloon_pointer_pressed`・箱の `shell_box_handler.rs`）は `&mut World` を持つので、`marker_at_point(&World, …)` で入れ物の α（`surface_alpha_at`）を読める。

#### 供給面の口（仮定 4）
- `com/dxgi.rs` は `create_composition_swap_chain` とそのテストだけのファイル（96 行）なので、ファイルごと消し、`com/mod.rs` の `pub mod dxgi;` も消える。`com/wuc.rs` の `CompositorInteropExt` は `create_graphics_device`（`wuc_resource.rs` 97 行が使う）を残し、供給面の口とその往復のテストだけを消す。

#### 使い手と先進坑
- `TextLayerRuntime::surface` の外の使い手は `dump_balloon.rs`・`dump_balloon_gpu_tests.rs`・`spine_talk_close_tests.rs`・`same_script_test_support.rs`。`marker_surface` は `dump_balloon*` と `balloon_pressed_tests.rs`。先進坑 `q7-vertical/src/old_side.rs` は別のワークスペース（本線の門の外）。
- `draw_stats` の使い手は emo-text の中と例だけ。

### 合成の 3 つの見方（design-synthesis）
- **一般化**: 文字の区画と箱の文字の面は同じ「窓の子の持ち主＋送りの節＋行の節」で、違いは付け先（差し込み口か新しい窓の子）と当たり（区画の矩形か字の矩形）だけ。`TextSurface` の 1 つの型と `LineNodes` の 1 つの同期で両方を受ける。印は送りを持たないので別の型。
- **作るか使うか**: 範囲だけの描き直し・写し・自動の上げ下げ・入れ物の α の当たりは wintf のものを使う。作るのは行の記録と節の同期と、wintf に無い待たない読み戻しの口だけ。
- **減らす**: 汚れた矩形の計画・縮退の判定・直描きの見本・CPU の印の当たりのマスク・自前の写しを消す。`DrawStats` は意味を「行の記録の回数」へ替えて残す（送りだけのフレームで記録が 0 であること＝写しの対が取れる前提を直に確かめる）。

### 申し送り（同じウェーブ）
- `ghost-alias-file` と `actor.rs`・`actor_test_support.rs`・`actor_box_tests.rs`・`tests/box_attach_test.rs` を行の単位で共有する。`SurfaceKeyResolver`・`lookahead.rs` と解き手の閉包の行は動かさない。後に着地する側がマージする。

---

## 測りの関門 1: 行の命令の列の再生と行の範囲の重なり（2026-11-28）

### 測り方

- 使い捨ての測り（本線に残していない）。今の行の描きの部品（行の TextLayout・色・行の中の印）で 1 行ずつ命令の列を記録し（`scale(k)`・台詞の座標の原点・送りを含まない）、`VisualDrawContent::new_ex(行の範囲, 列, NEAREST_NEIGHBOR, SOURCE_OVER)` の行の節として、送りの節（offset＝`round(block_offset × k)`）の子に置いた。区画の持ち主は物理ピクセル・拡大 1 で、HWND の無い窓の下の `EcsWorld` の `PreRenderSurface`・`RenderSurface` を回した（設計の形 2）。
- 行の節は差があるときだけ書いた（鍵が変わった行だけ記録し直し、外れた行は消し、入る行は末尾に足す）。毎フレーム、同じ状態の新しい区画（全部の描き）を同じ回に足し、入れ物の画素をバイトで比べた。
- 件: 見本 2 つ（emo2 の `emo2-kakukaku`・StayseeBalloon）× 横書きと縦書き（縦書きは `writing_mode,vertical_rl` を足したモデル）× 拡大 1.0・1.25・1.5・2.0 × 行の中の印（既定の丸・9×7 の絵）× 行の範囲の形（余白なし・行の帯の矩形の切り抜き）× 装置（実 GPU＝Intel(R) Arc(TM) Graphics・WARP＝Microsoft Basic Render Driver）＝128 走行。
- 台本: 14 行（全角の字・色つきの字 😀 と 👨‍👩‍👧・目印の字 U+FFFC を含む）を 1 字ずつ見せる 99 フレーム（タイプライター）と、全部見せた後に字を増やさず送りだけを 6 回動かすフレーム（矢印の送りと同じ）。配置は本番と同じ `DWriteMetrics`・文字単位の折り返し。
- 述語: ⑴ 墨（α≠0）が見えている行の範囲の和の外に無い、⑵ 面に収まる字の枠（字の送り × 行の範囲の丈）のどれにも墨が在る（字の数と行の数の確かめ）、⑶ 色つきの字の画素が在る。
- 自動の上げ下げは起こさない（`FrameTime` を入れない）。上げ下げの相は測りの関門 2（タスク 1.2）で測る。

### 答え

#### 再生の述語とバイトの一致（両方の形・両方の装置・全 128 走行）

| 項目 | 結果 |
|---|---|
| 範囲だけの描き直し（写しの回を含む）と全部の描きのバイトの差 | 0 フレーム（タイプライター 99・送りだけ 6 のどれも） |
| 行の範囲の外の墨 | 0 画素 |
| 墨の無い字の枠 | 0（数えた枠: emo2 横 2267・emo2 縦 941〜944・Stay 横 4443・Stay 縦 4950／走行） |
| 色つきの字 | 全走行で色の画素が在る（印の絵の件は絵の画素も） |
| 字が足されたフレーム | 全部 `mode=partial` で `area < surface_area`（emo2 横 88/88・emo2 縦 9/9・Stay 横 94/94・Stay 縦 98/98） |

- 実 GPU と WARP で合否は同じ（帯で切れる量も数画素の差の範囲で同じ）。行の中の印の絵（`LINEAR` で命令の列の中で変形して描く）も、範囲だけの描きでバイトが崩れなかった。

#### 余白なしの行の範囲の重なり（隣の行どうし・送りの向き）

| 見本 | 重なった対 | 最大の重なり（物理 px・k=1.0/1.25/1.5/2.0） |
|---|---|---|
| emo2 横書き（Yu Gothic UI 28・行送り 30） | 503/503（全部の対） | 7 / 9 / 10 / 13 |
| StayseeBalloon 横書き（ＭＳ ゴシック 12・行送り 14） | 215/503 | 2 / 3 / 3 / 3 |
| 縦書き（両方の見本） | 0 | 0 |

#### 写しが効いたか（`wintf::damage` の区画の行）

| 見本 | 余白なしの形・送りだけ | 帯の切り抜きの形・送りだけ | タイプライターの送りの回（両方の形） |
|---|---|---|---|
| emo2 横書き | 0/6（全部 `mode=full`） | 6/6（`partial`・`shift_area>0`・`exposed_area<surface_area`） | 0/10（`partial`・`shift_area=0`） |
| emo2 縦書き | 6/6 | 6/6 | 0/89（`partial`・`shift_area=0`） |
| StayseeBalloon 横書き | 6/6 | 6/6 | 4/4 |
| StayseeBalloon 縦書き | 6/6 | 6/6 | （送りの回なし） |

- emo2 横書きの送りだけのフレームが全部になるのは、全部の隣どうしが重なり、帯の広げが鎖で全面へ届くため（帯の切り抜きの形では写しが効くので、違いは重なりだけ）。StayseeBalloon は重なる対が一部だけで、全面へ届かない。
- 帯の切り抜きの形は、行の節に `Visual.clip = Some(ClipShape::Rectangle)` と帯の `Arrangement`（offset＝帯の左上の整数の物理 px・大きさ＝帯）を持たせ、記録の原点を帯の左上だけ戻した形で、wintf を変えずに写しが効いた（`scroll_check` は矩形の切り抜きを拒まない）。
- タイプライターの送りの回（新しい行の最初の字が出て送る回）は、どちらの形でも emo2 で写しが効かない。wintf の `scroll_check` は、対の取れない今の項（入る行）の写す前の位置（`bounds.offset(-dx, -dy)`）が描画面にかかると写しを捨てる。emo2 横書きは描画面の丈 122 に行送り 30 の 4 行（120）が入り、入る行の写す前の位置（y=120〜）が描画面の下端 2 px にかかる。StayseeBalloon 横書きはかからず効いた。この回は「送りだけのフレーム」（2.2）ではなく、範囲だけで描く（`area < surface_area`）。
- emo2 に `writing_mode,vertical_rl` を足したモデルは 1 列に 1 字で折り返す（emo2 の折り返しの設定のまま）。縦書きの列の重なりと写しの答えはこの形と StayseeBalloon の縦書きで測った。

#### 帯の切り抜きで切れる墨（全部を置いて全部描いた画素の比べ・帯あり − 帯なし・実 GPU）

帯は「その行の上端から 1 行送り分」（縦書き右から左は行の右端から左へ 1 行送り分）。

| 見本 | k=1.0 | k=1.25 | k=1.5 | k=2.0 |
|---|---|---|---|---|
| emo2 横書き（変わった画素／墨の画素） | 537 / 8213 | 1025 / 12060 | 991 / 16919 | 1753 / 28761 |
| 同・うち α≥128 の墨が 0 になった画素 | 418 | 830 | 824 | 1502 |
| emo2 横書き・色つきの字なし | 399 / 7447 | 764 / 10807 | 654 / 15118 | 1172 / 25473 |
| StayseeBalloon 横書き | 30 / 2873 | 49 / 3580 | 38 / 4873 | 108 / 14809 |
| StayseeBalloon 横書き・色つきの字なし | 0 | 0 | 0 | 0 |
| emo2 縦書き | 0 | 3 | 0 | 0 |
| StayseeBalloon 縦書き | 0 | 28 | 40 | 0 |

- emo2 横書きで切れる墨は、行の字の下の端（次の行の帯の上から 1〜4 行の画素）で、ほとんどが濃い墨（α≥128 → 0）。Yu Gothic UI 28 の和文の字の墨は、行の上端から 30 image px（次の行の上端）を越えて 1〜2 image px 下へ出る。
- 述語 ⑴⑵ は帯の形でも全部満たした（切れた墨は範囲の中に無くなるだけで、字の枠の中の墨も残る）。述語は「字の下の端が切れる」ことを捕まえない。
- 帯の境目を行の上端から下へ b image px ずらした形（横書き）: emo2 は色つきの字なしで b=3 のとき 0（b=2 で k=1.25 だけ 14）、色つきの字ありで b=4 のとき 0/47/0/0。StayseeBalloon は b=1 から切れる量が増える（b=1: 43/7/22/30、b=4: 533〜1977）。1 つの決まった境目で両方の見本の墨を切らずに済む値は無い。色つきの字（StayseeBalloon では字の丈が行送りを越える）はどの境目でも切れる。

### 決め

- **補間**: 行の節は `NEAREST_NEIGHBOR` のまま。再生した画素は全部の件で述語を満たし、範囲だけの描きと全部の描きがバイトで一致した（WARP・実 GPU・4 つの拡大率・両方の書き方・色つきの字・行の中の印の丸と絵）。
- **行の範囲の形**: 決められない。設計へ戻す。
  - 余白なしのまま: emo2（既定のゴースト）の横書きで送りだけのフレームが全部の描き直しになる（2.2 を満たさない・2.3 の欠陥）。
  - 行の帯の矩形の切り抜き（設計の代わりの形）: 写しは効き、wintf を変えずに済むが、emo2 横書きで墨の画素の 6〜9%（k ごとに 537〜1753 画素・色つきの字なしでも 4〜7%）の字の下の端を切る。今の文字の層は切らずに描いているので、利用者の目に見える字の形が変わる（Requirement 3 の目的に反する）。
  - 設計で選ぶ材料: ⑴ 帯の境目を書体ごとに墨の隙間へ置く（測ったはみ出しでなく実の墨で決める・emo2 は +3〜4 image px で 0・色つきの字の丈が行送りを越える書体では残る）、⑵ wintf の帯の広げ（重なる項の鎖で写しを捨てる規則）を変える（`damage.rs` の 2.2 の外の変更）、⑶ 2.2 の「送りだけのフレーム」の判定を見本の書体の重なりでどう扱うかを要件で決め直す。
- **タイプライターの送りの回**: 入る行の写す前の位置が描画面にかかる配置（emo2）では、wintf の今の規則で写しが捨てられる。2.2 の対象外（字が足される回）で範囲だけで描くが、実機の確かめ（9.8）で `shift_area > 0` の回を出すのは矢印の送りの回になる。設計の討議で併せて扱う。

---

## 測りの関門 4: 描く範囲に依らない宣言の根拠（2026-11-28）

### 測り方

- 使い捨ての測り（本線に残していない）。wintf の決まり 1・2（`DrawRangeIndependent`・`DamageEntry.range_free`・依りうる項だけの閉じ方・対の取れない項を写した後に描く範囲へ足す）が入った後の木で、測りの関門 1 と同じ形（行の命令の列を `scale(k)`・台詞の座標の原点・送りを含まない形で記録し、`NEAREST_NEIGHBOR`・`SOURCE_OVER` の行の節として送りの節の子に置く・余白なし・切り抜きなし）の行の節に `DrawRangeIndependent` を付けた。装置は実 GPU（Intel(R) Arc(TM) Graphics）と WARP（Microsoft Basic Render Driver）。
- 行の中身の件（5 つ）: ⑴ 輪郭の字だけ（絵文字と目印の字を和文の字に置き換えた台本）、⑵ 色つきの字（😀・👨‍👩‍👧 を全部の行に・Segoe UI Emoji へ代わる）、⑶ 下線（⑴ の全部の字に下線の書式・今の `collect_underlines` の線を字の後に塗る）、⑷ ホバーの帯（⑴ の行の全部に α 0.8 の塗りを字の前に・`highlight_rect` と同じ式で行の箱の丈）、⑸ 既定の丸の印（⑴ に目印の字 U+FFFC を戻す）。行の範囲は字の箱 ∪ 測ったはみ出し（下線の線を含む）∪ 帯を ×k して外向きに丸めた矩形。
- 見本・書き方・拡大率: emo2（`emo2-kakukaku`）と StayseeBalloon × 横書きと縦書き（`writing_mode,vertical_rl` を足したモデル）× 1.0・1.25・1.5・2.0。
- 測り A（途中で切って描く）: 全部の字を見せた 1 フレームの行を置き、区画の持ち主の子に「何も描かない命令の列」の件（宣言なし）を 1 つ置いて、その範囲を送りの向きに 1 物理 px の帯として、見えている行の範囲の端から端まで 1 px ずつ動かした（横書きは上下の縁・縦書きは左右の縁）。毎回、前の帯と今の帯が描く矩形になり、交わる行は描く矩形の切り抜きで途中で切って描かれる。毎回の画素を、同じ状態の新しい区画（全部の描き）とバイトで比べた。
- 測り B（関門 1 の台本）: 関門 1 の台本（14 行・タイプライター 99 フレーム・送りだけ 6 回）を、宣言を付けた木で流した。行の中の印を絵にした形（9×7 の絵）では、絵を描く行（4 行）に宣言を付けなかった。併せて、⑴〜⑸ の中身でも同じ台本を流した。毎フレーム、同じ状態の新しい区画とバイトで比べ、`wintf::damage` の区画の行を読んだ。
- 自動の上げ下げは起こさない（`FrameTime` を入れない）。

### 答え

#### 測り A: 途中で切って描いた答えと全部描いた答え（5 件 × 2 見本 × 2 書き方 × 4 拡大率 × 2 装置＝160 走行）

| 項目 | 結果 |
|---|---|
| 縁を置いた位置の数（全走行の和・装置ごと） | 21,857 |
| 全部の描きとバイトの違う回 | 0（実 GPU・WARP とも） |
| 区画の行が `partial` でない回 | 0 |
| 描く矩形の面積 | 毎回、帯の 2〜4 本分（帯の位置が飛ぶ所で前と今の帯の間が入る）。行の範囲へ広がった回は 0（宣言が効いて閉じ方が掛からない） |
| 走りの初めの区画と新しい区画 | 全走行で一致 |

- 輪郭の字（Yu Gothic UI 28・ＭＳ ゴシック 12）・色つきの字・下線・ホバーの帯・既定の丸の印のどれも、どの拡大率・どちらの書き方・どちらの装置でも、どの位置で切っても崩れなかった。emo2 横書きでは隣の行の範囲が重なる所でも、1 本の帯が 2 行を同時に切る回を含めて崩れなかった。
- 書体の顔の字形の形（`IDWriteFontFace4::GetGlyphImageFormats`・顔の全体）: Yu Gothic UI と ＭＳ ゴシックは `TRUETYPE`（0x1）、Segoe UI Emoji は `TRUETYPE | COLR | COLR_PAINT_TREE`（0x105）。どれも PNG・JPEG・TIFF・α 掛けの BGRA を持たない（測った色つきの字は層の形）。

#### 測り B: 関門 1 の台本を宣言つきで流した答え（2 見本 × 2 書き方 × 4 拡大率 × 印の丸と絵 × 2 装置＝64 走行・中身 ⑴〜⑸ でも同じ組で 160 走行）

| 見本 | 送りだけのフレーム（`partial`・`shift_area>0`・`exposed_area<surface_area`） | タイプライターの送りの回（同じ 3 つ） | 字が足されたフレーム（`partial`・`area<surface_area`） |
|---|---|---|---|
| emo2 横書き | 6/6（関門 1 は 0/6） | 10/10（関門 1 は 0/10） | 88/88 |
| emo2 縦書き | 6/6 | 89/89（関門 1 は 0/89） | 9/9 |
| StayseeBalloon 横書き | 6/6 | 4/4 | 94/94 |
| StayseeBalloon 縦書き | 6/6 | （送りの回なし） | 98/98 |

- どの走行でも、どの拡大率でも同じ数（実 GPU・WARP とも）。決まり 1 で emo2 横書きの送りだけのフレームが写しを残し、決まり 2 でタイプライターの送りの回も写しを残した。
- バイトの一致: WARP は全走行で全部のフレームが一致。実 GPU は 1 つの組を除いて全部一致した。
  - 崩れた組: 実 GPU・emo2 縦書き・k=2.0・既定の丸の印（台本のまま、と ⑸）。タイプライターの送りの回 v=26 から 29 フレーム、1〜2 画素が α で 1 だけ違う（83 と 82・丸の縁の画素）。同じ組の印を絵にした形と、⑴〜⑷ の中身は 0。
  - 違いは、前のフレームの丸の画素を写した所に出て、その後のフレームで送りと一緒に動いて残る。写す前の位置と写した後の位置で、全部描いた答えどうしの丸の縁が 1 だけ違う（整数の送りでも、丸を描く命令の画素が描く位置で変わる）。丸を描く行の宣言を外しても同じ数だけ崩れた（宣言と閉じ方には依らず、写しそのものの件）。見立て: 送りの量を足した装置の座標が 2 のべきの境を越える所（495→555 は 512、68→128 は 128）で浮動小数の丸めが変わり、丸の縁の被りが 1 段変わる。字（字形の画素の写し）・下線とホバーの帯（矩形の塗り）・印の絵（`LINEAR` の絵）は、同じ写しで崩れなかった。
- 行の節の並び: 送りを戻して上（縦書きは右）から入る行の節を末尾に足すと、ホバーの帯の中身の emo2 横書きで送りだけのフレームが 5/6 崩れた（両方の装置・4 つの拡大率とも）。入った行が後の行の上に描かれ、後の行の帯が前の行の字の下の端を覆う重なりが、全部の描き（行の番号の順）と逆になるため。入る行を行の番号の順の位置へ挿すと 0 になった（上の数はこの形で測った値）。同じ色の字どうしの重なりは順に依らない（関門 1 の台本では出なかった）。

### 決め

- **宣言を付ける行の中身**: 輪郭の字・色つきの字（層の形の書体の顔）・下線・ホバーの帯・既定の丸の印からなる行に `DrawRangeIndependent` を付ける。切って描いて崩れた中身は無い。行の中の印の絵を描く行は、設計どおり測りの答えによらず付けない。絵の形（PNG・JPEG・TIFF・α 掛けの BGRA）の字形を持つ書体の顔の行も設計どおり付けない（測った書体には無い）。
- **設計へ戻す件 1（写しで丸の印が崩れる）**: 実 GPU・emo2 縦書き・k=2.0 で、既定の丸の印の画素が写しの前後で 1 だけ違い、1 回以上の送りの後の画素が全部描いた答えとバイトで一致しない（3.2・3.6）。宣言の範囲の件ではなく、写しを効かせる行の中身の件（送りの量だけずらしても画素が同じであること）。測った中では丸の印だけ。設計で選ぶ材料: ⑴ 丸を、送りの量に依らない画素になる描き方（例えば k ごとに焼いた丸の絵を物理 px の整数の位置へ 1:1 で置く）へ変える、⑵ 丸の中心と半径を、整数を足しても丸めの変わらない値（2 のべきの分数）へ寄せて測り直す、⑶ ほかの塗りの形（下線・帯の端）でも同じことが起きうる前提で、要件 3.2 の確かめ方を決め直す。
- **設計へ戻す件 2（入る行の節の位置）**: LineNodes（設計・タスク 3.2）の「新しい行の節を末尾に足す」は、送りを戻して入る行で重なりの順を崩す。入る行の節は行の番号の順の位置（自分より番号の大きい最初の節の前）へ挿す形に改める。挿しても対の取れた項の順は崩れないので、写しは今どおり効いた（上の数）。

## 測りの関門 4 の続き（丸の印の絵）（2026-11-28）

### 測り方

- 使い捨ての測り（本線に残していない）。測りの関門 4 と同じ木と台本で、既定の丸の印だけを新しい描き方に替えた: 丸の中心を物理 px（台詞の座標 ×k）で求めて整数の部分と端数の位相（ビットそのもの・刻まない）に分け、(k・位相・半径・色) を鍵に、端数を中に含めて丸を焼いた小さな絵（一辺 2(⌈半径⌉+1)+1 px・恒等の変換で `FillEllipse`）を 1 枚作って覚え、行の命令の列の中で変換を恒等に戻して整数の物理 px の矩形へ `NEAREST_NEIGHBOR` で置き、`scale(k)` へ戻す。丸の行には `DrawRangeIndependent` を付けたまま。入る行の節は行の番号の順の位置へ挿した（全部の走行）。装置は実 GPU（Intel(R) Arc(TM) Graphics）と WARP。
- (a) 見た目: ⑴ 位相の掃き＝emo2 と StayseeBalloon の丸の半径（7・3 の画像 px）× 4 つの拡大率で、物理 px の位相を x・y とも 1/16 刻みにした 256 個の丸を、今の描き（`scale(k)` の下の `FillEllipse`）と新しい描きで描き、画素を比べた。今の丸そのものの揺れとして、今の描きを整数の送り (37, 37) だけずらして描いた答えとも比べた。⑵ 実際の行＝⑸ の中身（目印の字の行）を全部見せた区画を、送り 0 と全部の字を出した送りの 2 つの位置で、今の描きと新しい描きで比べた（2 見本 × 2 書き方 × 4 拡大率）。
- (b) 測り A（⑸ の中身・途中で切って描く）と測り B（関門 1 の台本のままと ⑸ の中身）を、関門 4 と同じ組で流した。
- (c) 時間: 排他の机と単独の机を持って、実 GPU で 1 回だけ流した（debug の組み立て）。2 見本 × 2 書き方 × 4 拡大率で、丸の在る最初の行を 1 行だけ記録する時間を 2000 回の中央値で取った。今の描き → 新しい描き（絵を覚えた後）→ 新しい描き（毎回覚えを捨てる＝絵を作る回）→ 今の描きの 2 回目、の順。フレームの時間は、見えている全部の行の中身を入れ直して描き直す 1 フレームを 200 回の中央値で、今 → 新 → 今の 2 回目の順に取った。

### 答え

#### (a) 見た目（今の丸との違い）

| 件 | 実 GPU | WARP |
|---|---|---|
| 位相の掃き（256 個 × 2 半径 × 4 拡大率） | 8 組のうち 7 組で 0。emo2 k=2.0 だけ 256 個のうち 18 個・22 画素・違いの最大 1 | 8 組のうち 7 組で 0。StayseeBalloon k=1.5 だけ 31 個・455 画素・最大 15 |
| 今の丸を整数だけずらした答えと今の丸 | emo2 k=2.0 で 36 画素・最大 1（ほかは 0） | StayseeBalloon k=1.5 で 455 画素・最大 15（ほかは 0） |
| 新しい丸と、整数だけずらした今の丸 | emo2 k=2.0 で 58 画素（ほかは 0） | 全部の組で 0 |
| 実際の行（2 見本 × 2 書き方 × 4 拡大率 × 2 位置） | 32 のうち 31 で 0。emo2 横書き k=1.5 の送り 0 で 2 画素・最大 1 | 全部 0 |

- 違いが出た組は、今の丸そのものが整数の送りだけで同じ大きさに変わる組と同じ。WARP の StayseeBalloon k=1.5 は、新しい丸が、今の丸を 37 px ずらして描いた答えとバイトで一致した（違いは位相 2/16 の列と行に集まる・WARP の丸の描きが装置の座標で変わる件）。新しい丸の見た目は今の丸と同じで、違いは今の丸が描く位置で変わる幅の内に収まる。
- 覚えた絵の数: emo2 横書きは丸の 4 行で 4 枚、縦書きと StayseeBalloon は 1〜2 枚（同じ位相の丸で使い回した）。

#### (b) 写しとバイトの一致

| 項目 | 結果（実 GPU・WARP とも） |
|---|---|
| 測り A（⑸・2 見本 × 2 書き方 × 4 拡大率） | 縁を置いた位置 4,333（装置ごと）で、全部の描きとバイトの違う回 0・`partial` でない回 0・走りの初めの区画と新しい区画は全部一致 |
| 測り B のバイトの一致（台本のままと ⑸ × 16 組 × 2 装置＝64 走行） | 全部のフレームで違い 0（関門 4 で崩れた実 GPU・emo2 縦書き・k=2.0 も 0） |

| 見本 | 送りだけのフレーム | タイプライターの送りの回 | 字が足されたフレーム |
|---|---|---|---|
| emo2 横書き | 6/6 | 10/10 | 88/88 |
| emo2 縦書き | 6/6 | 89/89 | 9/9 |
| StayseeBalloon 横書き | 6/6 | 4/4 | 94/94 |
| StayseeBalloon 縦書き | 6/6 | （送りの回なし） | 98/98 |

- どの拡大率・どちらの中身・どちらの装置でも同じ数。宣言しない行は 0（丸の行も宣言した）。入る行の節は全部の走行で行の番号の順の位置へ挿した。

#### (c) 記録とフレームの時間（実 GPU・16 組・µs・中央値）

| 項目 | 今の描き（1 回目／2 回目） | 新しい描き |
|---|---|---|
| 丸の 1 行の記録（絵を覚えた後） | 6.7〜20.0 ／ 8.8〜23.9 | 9.5〜26.8 |
| 丸の 1 行の記録（絵を作る回） | — | 80.8〜201.2 |
| 全部の行を描き直す 1 フレーム | 400.6〜868.6 ／ 400.7〜993.7 | 400.3〜995.6 |

- 記録: 絵を覚えた後は、今の描きの 2 回目より多くの組で 1〜3 µs 多い（16 組で −7.4〜+6.1 µs）。絵を作る回は 1 枚につき 70〜180 µs ほど足される。覚えの鍵が同じ丸（縦書きと StayseeBalloon はどの行も 1〜2 枚・emo2 横書きは 4 枚）では、作る回は初めの 1 回だけ。
- フレーム: 新しい描きと今の描きの違いは、今の描きの 1 回目と 2 回目の揺れ（最大 380 µs ほど・StayseeBalloon 縦書き k=1.0 で 511 と 890）の内。どちらかに偏った違いは出なかった。

### 決め

- **既定の丸の印**: 焼いた丸の絵を整数の物理 px の位置へ 1:1 で置く形にする。見た目は今の丸と同じ（違いは今の丸を整数だけずらしたときの違いの内）で、写しの後の画素は全部描いた答えとバイトで一致し、丸の行に宣言を付けても途中で切って描いた答えは崩れない。
- **入る行の節**: 行の番号の順の位置へ挿す形で、全部の走行のバイトが一致した。
- 測りの関門 4 の、宣言を付ける行の中身の範囲（輪郭の字・色つきの字・下線・ホバーの帯・既定の丸の印）と、写しが残ることは、この形で満たされた。時間は、丸の行を記録するたびに数 µs、絵を作る回に 1 枚 70〜180 µs 足される。フレームの時間に見える違いは出なかった。

## 行の絵の手間の測り（2026-11-29）

### 測り方

- 使い捨ての測り（本線に残していない）。行の中身を行の絵に焼いて命令の列の中で 1:1 に `NEAREST_NEIGHBOR` で置く今の記録（新）と、字形の走りをそのまま命令の列へ記録する前の記録（旧・行の絵を入れる前の `record_line` の本体をそのまま写した）を同じ実行ファイルに入れ、旗で切り替えた。
- 組み立ては debug、装置は実 GPU。排他の机と単独の机を持って 1 回だけ流した。
- 16 組（emo2 と StayseeBalloon × 横書きと縦書き × 拡大率 1.0・1.25・1.5・2.0）。組ごとに新しい世界で 旧 → 新 → 旧 → 新 → 旧 → 新 の 6 回を交互に流した（初めに捨てる温めの 1 組）。
- 1 回の流し: 測りの関門 4 と同じ台詞（色つきの字を含む 14 行）を 2 周、1 字 50ms のタイプライターで出し、字が足されたフレームごとに 1 フレームの時間（`present_frame` と wintf の `PostLayout`・`PreRenderSurface`・`RenderSurface`）を取った。出し終えた後、矢印の送り（古い方へ 6 回・新しい方へ 6 回）を 5 回繰り返し、送りのフレームの時間を取った。行の記録は 1 回ごとに時間を取った。
- 数（組ごと・旧と新それぞれ）: 行の記録 567 回、字が足されたフレーム 567（どれも行を記録した）、送りのフレーム 180。

### 答え

#### 行の記録の時間（µs・旧／新）

| 組 | 中央値 | p95 |
|---|---|---|
| emo2 横書き k=1.0 | 52／263 | 1525／1693 |
| emo2 横書き k=1.25 | 24／148 | 712／915 |
| emo2 横書き k=1.5 | 45／248 | 1326／1583 |
| emo2 横書き k=2.0 | 32／295 | 1233／1791 |
| emo2 縦書き k=1.0 | 30／161 | 62／290 |
| emo2 縦書き k=1.25 | 43／256 | 110／473 |
| emo2 縦書き k=1.5 | 29／163 | 68／361 |
| emo2 縦書き k=2.0 | 40／218 | 107／357 |
| StayseeBalloon 横書き k=1.0 | 24／161 | 952／1100 |
| StayseeBalloon 横書き k=1.25 | 24／188 | 969／1214 |
| StayseeBalloon 横書き k=1.5 | 25／183 | 980／1157 |
| StayseeBalloon 横書き k=2.0 | 19／181 | 850／1154 |
| StayseeBalloon 縦書き k=1.0 | 37／206 | 961／1206 |
| StayseeBalloon 縦書き k=1.25 | 35／196 | 885／993 |
| StayseeBalloon 縦書き k=1.5 | 35／183 | 768／1094 |
| StayseeBalloon 縦書き k=2.0 | 34／194 | 790／1077 |

- 中央値で 1 行の記録につき 120〜260 µs 足される。p95 は旧でも emo2 縦書きのほかは 0.7〜1.5 ms あり、新はそれに 100〜560 µs 足される。

#### タイプライターのフレームの時間（µs・旧／新）

| 組 | 中央値 | p95 |
|---|---|---|
| emo2 横書き k=1.0 | 1636／1712 | 4692／3468 |
| emo2 横書き k=1.25 | 812／990 | 1640／1909 |
| emo2 横書き k=1.5 | 1556／1593 | 3174／3344 |
| emo2 横書き k=2.0 | 1126／1866 | 2822／3716 |
| emo2 縦書き k=1.0 | 1225／1355 | 2058／2075 |
| emo2 縦書き k=1.25 | 1815／2129 | 2553／3243 |
| emo2 縦書き k=1.5 | 1235／1403 | 2096／2209 |
| emo2 縦書き k=2.0 | 1573／1663 | 2498／2374 |
| StayseeBalloon 横書き k=1.0 | 967／1079 | 2055／2039 |
| StayseeBalloon 横書き k=1.25 | 978／1202 | 2086／2418 |
| StayseeBalloon 横書き k=1.5 | 1090／1165 | 2253／2235 |
| StayseeBalloon 横書き k=2.0 | 924／1134 | 1887／2234 |
| StayseeBalloon 縦書き k=1.0 | 1084／1302 | 2111／2487 |
| StayseeBalloon 縦書き k=1.25 | 1010／1204 | 2016／2120 |
| StayseeBalloon 縦書き k=1.5 | 1036／1184 | 1966／2236 |
| StayseeBalloon 縦書き k=2.0 | 1011／1251 | 1975／2186 |

- 中央値で 40〜320 µs（多くは 100〜220 µs）足され、行の記録で足された分とほぼ同じ。emo2 横書き k=2.0 だけ 740 µs。p95 は −1220〜+900 µs で、どちらにも振れる。

#### 送りのフレームの時間（µs・旧／新）

- 矢印の送りは、旧と新のどちらでも、見えてくる行を記録し直した。送りのフレーム 180 のうち 165（StayseeBalloon 横書きは 150）が行を記録し、記録の回数は旧と新で同じ。

| 組 | 記録なし: 中央値 | 記録なし: p95 | 記録あり: 中央値 |
|---|---|---|---|
| emo2 横書き k=1.0 | 1260／1227 | 2309／1464 | 1584／1615 |
| emo2 横書き k=1.25 | 714／713 | 771／1818 | 838／990 |
| emo2 横書き k=1.5 | 1307／1181 | 2016／1560 | 1642／1690 |
| emo2 横書き k=2.0 | 954／1391 | 1652／1891 | 1102／1914 |
| emo2 縦書き k=1.0 | 894／831 | 1300／898 | 980／1055 |
| emo2 縦書き k=1.25 | 1385／1392 | 1592／1788 | 1430／1747 |
| emo2 縦書き k=1.5 | 1066／1182 | 1352／1337 | 1061／1299 |
| emo2 縦書き k=2.0 | 1312／1401 | 1744／1641 | 1417／1575 |
| StayseeBalloon 横書き k=1.0 | 888／823 | 1354／1278 | 1092／1337 |
| StayseeBalloon 横書き k=1.25 | 1053／878 | 1647／1218 | 1254／1426 |
| StayseeBalloon 横書き k=1.5 | 1019／1109 | 1540／1510 | 1259／1515 |
| StayseeBalloon 横書き k=2.0 | 958／1028 | 1469／1336 | 1335／1401 |
| StayseeBalloon 縦書き k=1.0 | 1176／1383 | 1532／1690 | 1388／1629 |
| StayseeBalloon 縦書き k=1.25 | 1063／1296 | 1639／1867 | 1417／1609 |
| StayseeBalloon 縦書き k=1.5 | 1125／981 | 1564／1636 | 1430／1472 |
| StayseeBalloon 縦書き k=2.0 | 1040／1340 | 1677／1609 | 1206／1711 |

- 記録なしの送りのフレーム（組ごとに 15〜30）は、旧と新の違いがどちらにも振れ、新へ偏らない。記録ありの送りのフレームは、行の記録で足された分だけ新が多い（多くは数百 µs・最大は emo2 横書き k=2.0 の 810 µs）。

### 決め

- **行の絵**: 足される手間は 1 行の記録につき 120〜260 µs、タイプライターのフレームの中央値で 100〜220 µs ほど（フレームは debug で 1〜2 ms ほどのまま）。今は描きを最適化しすぎない方針なので、この形のまま受ける。
- 同じ寸の行の絵を記録ごとに作らずに使い回す形は、後で入る字のフェードと字ごとの動きの仕事で考える。

## 測りの関門 2: 自動の上げ下げ（2026-11-28）

### 測り方

- 使い捨ての測り（本線に残していない）。測りの関門 4 の続きと同じ木（形 2・行の節に `DrawRangeIndependent`・既定の丸の印は焼いた絵・入る行の節は行の番号の順の位置へ挿す）と、関門 1 の台本（14 行・色つきの字と目印の字を含む）を使い、行の節と送りの節に名前を付けて、wintf の `[surface_promotion]` の記録（`promoted`・`activated`・`demoted`・`skipped` と理由）から相を読んだ。毎フレームの前に `FrameTime` を差し込んだ。装置は実 GPU（Intel(R) Arc(TM) Graphics）と WARP（Microsoft Basic Render Driver）。見本 2 つ × 横書きと縦書き × 1.0・1.25・1.5・2.0。
- 相 1（タイプライター）: 1 字ずつ見せる 99 フレームを 50ms ごと（emo2 の既定の字の間隔＝`CHAR_NOMINAL_MS`）に流した。
- 相 2（速い送り）: 全部見せた後、1 行送りずつ前後に動かす送りだけのフレームを 50ms ごとに 24 回（1 秒に 20 回）。
- 相 3（静か）: 変化なしのフレームを 100ms ごとに 45 回（4.5 秒）。
- 相 4（8.2 の相の作り方）: 終わりの状態で、収まる最後の行までを置いた新しい区画 C と D を同じフレームに作り、その行の中身の変化の印（`set_changed`）を 50ms ごとに C と D の両方へ立てて上げ、その後 100ms ごとに 4 秒流して戻した。
- どの相も、毎フレーム同じ状態の新しい区画 B（節のまま）を足し、入れ物を `enqueue_surface_read`＋`finish`（上がった子孫を重ねる）と `SurfaceReadback::read_all`（持ち主の入れ物だけ）で読んでバイトで比べ、区画と上がった持ち主の `wintf::damage` の行を読んだ。
- 置き方は 2 つ: ⑴ そのまま（行の範囲は描画面の行の頭の端＝横書きは x=0・縦書きは y=0 に接する。測りの関門 1・4 と同じ）、⑵ 行の向きに 8 物理 px だけずらした形（台詞の頭を `\_l` で下げた行と同じ形。上がる相を出すために使った）。

### 答え

#### 上がるか（⑴ そのまま・2 装置 × 16 組）

| 節 | 結果 |
|---|---|
| 行の節（emo2 横書き・StayseeBalloon の両方の書き方） | 1 秒に 8 回の更新に届く行（8 字以上の行）は在るが、全部 `skipped`（`out_of_bounds`）。上がった回 0 |
| 行の節（emo2 縦書き） | 1 列 1 字なので、1 つの行の節の更新は 1〜2 回。判断にも入らない |
| 送りの節（速い送り 24 回・全部の組） | 全部 `skipped`（`out_of_bounds`）。上がった回 0 |
| バイトの一致・写し | 全部のフレームで B と違い 0。タイプライターの送りの回と送りだけのフレームは関門 4 の続きと同じ数（emo2 横 10/10・emo2 縦 89/89・Stay 横 4/4・送りだけ 24/24） |

- 理由: wintf は上げる形を見分けるとき、行の中身の補間が分からないので `LINEAR` のにじみの余白（`ceil(2×拡大)`＝2 物理 px）を範囲に足す（`promotion_shape.rs` の `content_px`）。行の範囲は描画面の行の頭の端（0）に接しているので、余白で描画面の外へ出て `out_of_bounds` になる。送りの節は、部分木に描画面の端にかかる行（はみ出した行・最初の行）を必ず含むので同じく `out_of_bounds`。
- つまり、emo2 の既定の置き方では、文字の層の節は上がらない（タイプライターでも速い送りでも）。

#### 上がった相（⑵ 8 px ずらした形・2 装置 × 16 組）

| 項目 | 結果（実 GPU・WARP とも同じ数） |
|---|---|
| タイプライターで上がった行 | emo2 横書きと StayseeBalloon の両方の書き方で、8 字目の更新で `promoted`、2 フレーム後に `activated`。emo2 縦書きは上がらない（1 列 1 字） |
| 上がった行の戻り | 次の行の節が入ると `later_content_overlap`（emo2 横書きは隣どうしが重なる）、送りで端にかかると `out_of_bounds`。上がっていたフレームは 3〜74（組ごと） |
| 上がった間の区画の行 | 上がった回は区画が `partial`（行の前の範囲を描き直す）。その後は区画が `skip` で、上がった持ち主が自分の行を出す（字が増えて範囲が広がる回は `full`・`reason=recreated`、中身だけの変化は `partial`） |
| 上がった間のタイプライターの送りの回（StayseeBalloon 横書き k=2.0） | 3/3 が区画 `partial`・`shift_area>0`・`exposed_area<surface_area`（上がった行は区画の写しの外で、写しは効いたまま） |
| 送りの節（StayseeBalloon 縦書き k=2.0 だけ） | 速い送りの 7 回目で `promoted`、9 回目で `activated`、11 回目で `out_of_bounds` で戻った。上がった 2 フレームは区画の行が `shift_area=0`（上がった回は `partial`・次は `skip`）、上がった持ち主は `skip`（描画面ごと動くだけ）。ほかの組の送りの節は全部 `out_of_bounds` |
| 読み戻し（上がった子孫を重ねる `enqueue_surface_read`） | 上がった全部のフレームで、節のままの B とバイトで違い 0（±1 も出なかった） |
| 読み戻し（持ち主の入れ物だけ `read_all`） | 上がった行・節の画素が欠ける（B と 89〜18,330 画素の違い） |

- 相 4（8.2 の相の作り方）: 全部の組で、新しい区画の作りの回（1 回目の更新）から数えて 8 回目の更新のフレームで `promoted`、10 フレーム目で `activated`。同じ時刻の列で上げた C と D はバイトで違い 0、C と節のままの区画も違い 0。上がった間に中身の印だけを立てた回は、区画が `skip`、上がった持ち主が `partial`（`shift_area=0`）。最後の更新から 3000ms のフレームで `demoted`（`quiet`）、その回の区画は `partial`（行の範囲だけ）で、戻った後も節のままの区画と違い 0。
- 送りを含まないずらしの形（⑵）で、emo2 縦書きのタイプライターに、節のままの A と B の違いが 40 フレーム（1〜201 画素・α の差 255）出た。色つきの字（😀）の列で、行の範囲の上（行の向きの頭）の外に墨が 4〜5 物理 px 出ていた（測りの木の縦書きの範囲が行の向きのはみ出しを足していなかったため）。⑴ では描画面の外なので見えず、関門 1・4 は捕まえていない。上げ下げとは関わらない。

### 決め

- **当たり方**: emo2 の既定の字の間隔（50ms）のタイプライターと 1 秒に 20 回の速い送りでは、emo2 の既定の置き方で行の節も送りの節も上がらない（`out_of_bounds`）。行の頭を下げた行（`\_l` など）と端にかからない送りの位置では上がる。上がっても、上がった子孫を重ねて読む答えは節のままの答えとバイトで一致し、区画の写し（タイプライターの送りの回）は効いたまま。送りの節が上がった間は区画の行に `shift_area` は出ない（design の Open Questions 1 の決めのとおり、2.2・2.3 の送りだけのフレームは送りの節が節の相に在るフレームで判定する）。設計の形は変わらない。
- **8.2 のテストの相の作り方**:
  1. 置き方: 上げる行は、範囲に 2 物理 px（`ceil(2×拡大)`）を足しても区画の描画面に収まり、後に描く行と重ならない最後の行にする。今の置き方では行の範囲が描画面の行の頭の端に接して上がらないので、行の頭を下げた行（`\_l` で 8 px 以上）か、端に接しない台詞を使い、その行より後の行を置かない（送りを動かさない）。
  2. 時刻: 毎フレームの前に `FrameTime` を差し込み、50ms ずつ進める。1 回目は行の節を作るフレーム（更新 1 回に数える）、2〜8 回目はその行の中身を変える（字を足すか `VisualDrawContent` の変化の印を立てる）。8 回目のフレームで用意（`[surface_promotion] promoted`）、10 回目のフレームで上がる（`activated`）。相は記録の行で読む（`AutoPromotion` の相は crate の外から読めない）ので、行の節に `Name` を付ける。
  3. 上がった相の比べ: 答えは `enqueue_surface_read`＋`finish` で読む（`read_all` は上がった行を欠く）。同じ時刻の列で同じ行を上げた新しい区画と比べ、バイトで一致する。節のままの区画とも一致した（要件 3.8 の ±1 の幅は測りでは使わなかった）。区画の行は `skip`、上がった持ち主の行は行の名前で引く。
  4. 戻った相: 最後の更新から 3000ms（`DEMOTE_QUIET`・`HOLD_AFTER_PROMOTE`）を 100ms ずつ進めると `demoted`（`quiet`）。その回の区画は行の範囲だけを描き直し（`partial`）、戻った後の答えも節のままの区画とバイトで一致する。
  5. 送りの節の上がった相は、端にかからない送りの位置を 1 秒に 8 回以上動かしたときだけ出る（StayseeBalloon 縦書き k=2.0 で 2 フレーム）。テストの相に要らない（2.2 の判定から外す）。
- **設計へ申し送る件（上げ下げの外）**: 縦書きの行の範囲は、行の向き（上下）の `GetOverhangMetrics` のはみ出しも足す。足さないと、行の頭が描画面の端から離れた列で色つきの字の墨が範囲の外に出て、範囲だけの描き直しで欠ける（3.3 のテストが赤になる形）。
