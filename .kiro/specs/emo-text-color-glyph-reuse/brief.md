# Brief: emo-text-color-glyph-reuse

## Problem
バルーンの字で色つきの字形（カラー絵文字）を描くと重い。設計の段の測りでは 1 つにつき約 3ms、絵文字 6 つの行で約 19ms かかり、1 コマの予算（16ms）を 1 行だけで超えうる。さらに `text-reveal-fade` が足した行の字の受け手の道（`TranslateColorGlyphRun` → `DrawPaintGlyphRun`）で描くと、今の道（`DrawTextLayout` が自分で描く）より 5〜17% 重い（温まった字形で +60〜150µs、初めての字形で +220〜500µs、拡大率で伸びる、U8 の面）。`text-reveal-fade` はこの足しを受け入れた限界 (e) として記録し、判定から外した。

## Current State
- 色つきの字形は、行を記録し直すたびに DirectWrite と D2D が字形の色の層を解いて描き直す。同じ絵文字を何度描いても、前に描いた結果を使い回さない。
- 根拠の数は `.kiro/specs/completed/text-reveal-fade/research.md` §9.2（予算の測り）と design.md の残る点 (e)。測ったのは Segoe UI Emoji だけ。F16 の面では受け手の道と今の道に差は見えていない。

## Desired Outcome
- 1 回描いた色つきの字形を GPU の絵として覚えておき、次からはその絵を置くだけで描ける。
- 受け手の道の足し（5〜17%）と、今の道の色つきの字形の重さの両方が減る。
- 画素は今の道とバイトで一致する（既存の画素の檻、`text-reveal-fade` の実 GPU の檻を含めて緑のまま）。

## Approach
色つきの字形を、字形（フォントの面・字形の番号・大きさ・拡大率・色の指定）を鍵にして GPU の絵（D2D）として覚え、行の記録ではその絵を置く。描くのは GPU（D2D）のまま。覚えた絵の解放か使い回しの仕組み（上限や世代での回収）を必ず持つ。鍵の取り方、覚える単位（字形ごとか字形の並びごとか）、サブピクセルの位置のずれの扱いは設計の段で測って決める。

## Scope
- **In**: 色つきの字形の絵を覚えて使い回す仕組み、その解放と使い回しの決まり、今の道と受け手の道の両方での使用、画素の一致の檻、前後の時間の測り（`text-reveal-fade` §9.2 と同じ見本で比べる）。
- **Out**: 単色の字の描き方の変更。字の現れ方（フェード）の決まりの変更。CPU で描く案。

## Boundary Candidates
- 覚える場所（鍵・寿命・解放）
- 行の記録の中で覚えた絵を置く所（今の道と受け手の道）

## Out of Boundary
- `text-reveal-fade` の透明度の決まりとフレームの起こし方。
- 字形の配置（DirectWrite の layout・折り返し）。

## Upstream / Downstream
- **Upstream**: `text-reveal-fade`（行の字の受け手・焼き分け・`viewbox_draw_glyphs.rs`／`viewbox_draw_fade.rs`）。その着地の後。
- **Downstream**: `balloon-scroll-fade`・`text-reveal-dance`（色つきの字形を含む行を毎フレーム描く道が軽くなる）。

## Existing Spec Touchpoints
- **Extends**: なし（`text-reveal-fade` の残る点 (e) を引き受ける新しい spec）。
- **Adjacent**: `balloon-scroll-fade`（emo-text の同じ描画のファイルを触るので同じウェーブに置かない）、`emo-text-canon-residue`。

## Constraints
- 描画は GPU（D2D）が前提。CPU で描く案は推奨に出さない。
- 画素は今の道とバイトで一致させる。実 GPU の檻は WARP を使わない。
- 外部クレートはそのまま使う。1 ファイル 1,000 行以下。
- 区分 A（開発者が `text-reveal-fade` の 8.1 の裁定で起票を頼んだ）。段は v0.3.0 を妨げない割り込みの候補（版は次の棚卸で決める）。

## 申し送り（balloon-scroll-fade より）

- 件 1（`idle-talk-growth-followup` から `balloon-scroll-fade` へ申し送られ、`balloon-scroll-fade` では行の記録を範囲の外に置いたので直していない）: トークを重ねると、行の記録の閉包の下の `CreateBitmap` から確保される GPU ドライバの 87 B の対と D2D の 224 B が解放されずに増える。場所は `viewbox_draw_record.rs` の `bake_tile`・`dot_bitmap`、`viewbox_draw_fade.rs` の `bake_fade_tile`、`viewbox_draw_glyphs.rs` の `to_art`、それに `marker_surface.rs` の `MarkerSurface::draw` が呼ぶ `marker_bitmap`。この spec の「絵を覚えて使い回す」と同じファイル・同じ形なので、ここで一緒に見る論点として渡す。
- 見直しが要る論点: 記録し直しの回数そのものを減らせるか。減らせなければ、捨てた行の絵・フェードの絵を寸ごとの上限つきの控えへ戻して使い回すか。矢印は同じ `Arc<MarkerImage>` の絵を持ち続けるか（行の側の `marker_bitmap_for` と同じ形）。
- 檻の形の案: 温めの後の同じトークで `CreateBitmap` を呼ぶ回数を明示の数で固定し、1 つ足すと赤になる較正を持たせる。効きは経路つきのヒープの記録（`tools/perf/talk-rig.ps1 -WithStack`）で 87 B と 224 B の生き残りの数を比べて決める。
- 根拠: `.kiro/specs/completed/balloon-scroll-fade/brief.md` の「申し送り（idle-talk-growth-followup より）」、`.kiro/specs/completed/idle-talk-growth-followup/results/record.md` の 4 節の項目 1・5 節の判定表の 87 B と 224 B の行・6 節の直す相手の一覧の 1。
- `balloon-scroll-fade` で変わった事実: 押し出された行は行の節ごと「薄れの台帳」へ移り、命令の列を凍らせたまま節の不透明度だけで薄れる（記録し直さない）。押し出された行の絵の寿命は台帳の期限まで延びる（`viewbox_draw_scroll_fade.rs`）。

## 申し送り（shell-balloon-scale-setting より）

- 件 2: `crates/areka-emo-text/src/region.rs` の `ScaleContract` の欄 `author_dpi` と、`ScaleContract::new(scale, author_dpi: Option<u32>)` の第 2 引数は、本番で読む所が無い（倍率はもう `scale` に掛かって届く）。消すか、残す訳を書くかを要件の段で決める。
- 呼び手は emo-text の中だけ（本番の `actor.rs`・`actor_box.rs`・`actor_present.rs`・`layout.rs` と、25 ほどの試験。全部 `None` を渡している）。完了 `audit-emo-text-layout-draw` の要件 7.6 との食い違いは同 spec の `research.md` の 12.5 節にある。
- `shell-balloon-scale-setting` で消さなかった訳: 同じウェーブの `text-reveal-dance` とファイルが重なるため。

## 申し送り（text-reveal-dance より）

- 字の絵の分け方（`FadeRow`）が変わった。薄れているだけの字の組の絵に加えて、動いている字の絵が在る。1 枚に、枠の重ならない複数の字が入る（`viewbox_draw_pose.rs` の `glyph_pictures`・`share_pictures`）。落ち着くだけの回は残りの絵だけを焼き直し、字の絵は使い回す（`GlyphBitmaps::reuse`）。絵を控えへ戻す時期は、この 3 種類の絵で考え直す。
- 測り（release・`research.md` §10.7）: 色つきの 100 字が同時に現れる最初のフレームは、動きもフェードも無くて中央値 39ms。落ち着いたフレームの焼き直しは 27〜29ms で、動きかフェードを使うときだけ出る。単色の 100 字では、絵を作る時間は 1.0〜1.7ms。
- `viewbox_draw_record.rs`・`viewbox_draw_fade.rs`（742 行）・`viewbox_draw_nodes.rs` は場所も形も変わったので読み直す。`viewbox_draw_glyphs.rs` は変えていない。`viewbox_draw_underline_tests.rs` は 999 行なので、足すときはファイルを分ける。
- 縦書きで隣り合う絵文字どうしは、ふつうの字間でもインクの画素を少し共有し、`F16` では分けて焼くとその数画素が変わる（`doc/COMPAT_ARCHITECTURE.md` §8 の限界 (2)）。画素の檻はこの画素だけを除いている。
- 根拠は `.kiro/specs/completed/text-reveal-dance/design.md` の Revalidation Triggers と `tasks.md` の Implementation Notes。

## 2026-12-18 棚卸57の再測定（main 94a0b0fa3）
- 前提の変化: `text-reveal-dance` が着地した（上の申し送り）。字の絵を持つ新しい `viewbox_draw_pose.rs`（356 行・`GlyphBitmaps`・`reuse`）が、絵を控えへ戻す所の候補に加わった。`bake_fade_tile` は `viewbox_draw_fade.rs` に残り、残りの絵と字の絵を `CreateBitmap` で作る。`viewbox_draw_glyphs.rs`（`to_art`）と `marker_surface.rs`（`marker_bitmap`）は変わっていない。描く所は 2 つのまま（受け手の道＝`viewbox_draw_glyphs.rs` の `translate`・`color_part`、今の道＝`viewbox_draw_record.rs` の `bake_tile` の `DrawTextLayout`）。
- 触るファイル（確か）: `crates/areka-emo-text/src/{viewbox_draw_record.rs(496), viewbox_draw_fade.rs(749), viewbox_draw_glyphs.rs(941), marker_surface.rs(428), viewbox_draw.rs(430), viewbox_draw_nodes.rs(310), viewbox_draw_pose.rs(356)}`・覚える場所の新しいファイルと試験の兄弟・`lib.rs`(683) の 2 つの一覧（emo-text に新しいファイルを足す席）。決め次第: `viewbox_draw_scroll_fade.rs`(195)・`viewbox_draw_render.rs`(756)・`crates/tool-bindings/src/areka-emo-text.txt` と `bindings.rs`・件 2 で `author_dpi` を消すなら `region.rs`(468) と `actor.rs`・`actor_box.rs`・`actor_present.rs`・`layout.rs` と約 25 の試験。依存のクレートは足さない（`Cargo.lock` は使わない）。`viewbox_draw_glyphs.rs` は残り 59 行＝足す分は新しいファイルへ。
- 規模: 件 1・件 2 を入れて 18〜24 タスク＝30 の内。分割の案: なし。畳む候補: なし（同じ描く所を触る未完了の spec はバグでなく、版も違う）。
- 先に要るもの: 働きの上では無し（先頭）。メモリの増えを直す件 1 を持つので `/release` の直前のウェーブに置く。同じウェーブに置かない相手: `talk-fast-forward`（`marker_surface.rs`・`lib.rs`）と emo-text の描く所を触る spec。v0.4.0 の候補とは重なり 0（`parallel-visual-script` は emo-text の `sink.rs` を決めしだいで触るだけ）。
- 直す順と確かめ: 直しと檻は記録なしで作れる。檻は、温めの後の同じトークで `CreateBitmap` を呼ぶ回数を数で固定する形（先例 `dots_baked`・`fade_bakes`）と、控えの上限・回収の檻。87 B と 224 B が減ったかだけは経路つきの記録 1 本（`tools/perf/talk-rig.ps1 -WithStack`・約 13 分・机は要らない）で見る。**記録の前に、開発者に管理者の端末で `tools/perf/heap-trace-broker-install.ps1` を 1 回走らせてもらう**。比べる相手は `heap-final2` の 1 トークあたり 87 B 3.1 個・224 B 0.87 個。
- 効きは推定のまま（`CreateBitmap` 56 回に 87 B の対は 3 つしか出ず、224 B は D2D の中の物）。減らなかったときの扱い（開発者の判断に渡す）を要件に書く。
- 見つけた穴: 命令の列は焼いた絵を参照で持つ。前の列が描かれうる間に同じ絵へ描くと、前の行の画素まで変わる＝「その列を持つ節が無くなってから戻す」を要件と檻に置く。戻す時期は、字の絵・残りの絵・動いている字の絵の 3 種類で決める。
- 速さの測りは `text-reveal-fade` の research.md §9.2 と同じ見本で、1 つの実行体の中で入れ替えて比べる短い形（長い負荷の走りと静かな机は使わない）。
- 優先度の区分: A（`text-reveal-fade` の 8.1 の裁定で開発者が起票を頼んだ・件 1 はメモリの増え）。メモリリークの調べの席に置ける。要件定義のモデル: Opus（控えの上限と回収は wintf の `SurfaceCompositePool` が先例）。
