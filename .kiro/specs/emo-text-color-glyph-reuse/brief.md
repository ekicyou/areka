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

## 2026-12-24 棚卸61の再測定（main 00a33be94）

- 要件・設計・タスク（29）が `main` に在る。触るファイルと手順は `design.md`・`tasks.md` が正本。先に要るものは無い。
- 前提の変化: 設計の後に `parallel-visual-script` が着地し、`crates/areka-emo-text/src` の 15 ファイルが変わった。`viewbox_draw*.rs`・`marker_surface.rs`・`region.rs`・`actor_present.rs`・`actor_box.rs` は変わっていないので、描く道・絵の寿命・`ScaleContract` の呼び手（33 ファイル・91 か所）は設計のまま。
- ずれた数: `lib.rs` は 702 → 716 行、`PURE_SOURCES` の母数は 122 → 126。設計の「母数 122 は変えない」は「126 は変えない」と読む。
- 増えた動き: パラレルの流れの `\s` で、まだ現れていない字が別の場所（`PlaceKey`）へ移る（`state_reroute.rs`）。絵の覚えは場所ごとなので、移った先では焼き直しになる。回数の檻の台本には、この形を入れない。
- 設計の一覧に無い直し先: `scroll_marker_tests.rs:256` は `ScaleContract` を欄ごとに組む（タスク 7 の「欄を直に組むテスト」に当たる）。
- emo-text の外で触るのは `crates/tool-bindings/src/areka-emo-text.txt`（測りの答えしだいで `areka-emo-text.font_face4.txt` も）だけ。`Cargo.lock` と `crates/wintf` には触らない。
- 同じウェーブに置かない相手: `surface-overflow-draw`（`actor_box.rs`）と、emo-text に新しいファイルを足す spec。
- 人の手: ヒープの記録（タスク 8.2）の前に、開発者が管理者の端末で `tools/perf/heap-trace-broker-install.ps1` を 1 回走らせる。

## 申し送り（`text-combine-upright` より・2026-12-24）

- 縦中横などの重ねの描きは、色つきの字形の使い回しの対象にしない。後に着地する側が、重ねの描きの呼び出しを新しい引数に合わせ、「使い回さない」で渡す。
- 出どころ: `text-combine-upright/design.md`「着地の順と重なり」。
