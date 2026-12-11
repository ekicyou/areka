# Brief: balloon-scroll-fade

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。**正典に無い areka 独自の演出**（開発者「正典にはない項目ですし、独立 spec かも」）。普通のバルーンにも効く。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- シェル内バルーンの小さな箱（参考ゴーストの右の台詞欄は 2 列）では、あふれた列が自動スクロールでいきなり押し出されて消える。参考資料は「古い列のフェード」を挙げている。

## Current State

- あふれは正典どおりの自動スクロールだけ。行（縦書きなら列）単位で即時に動き、最新の行が常に見える（`crates/areka-emo-text/src/layout.rs` の visible window・`viewbox.rs` の整数 px のずらし描き）。

## Desired Outcome（2026-10-01 開発者確定）

- **あふれの基本は正典の自動スクロールのまま**（書き手が区切りたいところは `\x` と `\c`）。
- そのうえで、バルーンのキー（areka 独自・名前は要件で決める。CSS に当たる語が無いので areka の語で付ける）で有効にすると、**押し出される行（列）が消える前に薄れていく**演出を足す。既定は無効＝今と同じ。
- **自動の改ページ（クリックで次へ）は作らない**（開発者裁定: クリック待ちは台本に明示した `\x` だけ）。

## Approach

- 押し出しの瞬間に、消える行を別の層として残し、決めた時間で透明度を下げて消す（台詞の時計の上で決定論的に）。スクロールそのものの規則は変えない。

## Scope

- **In**: フェードのキー（有効・時間）、縦書きと横書き、シェル内バルーンと普通のバルーン、手動スクロール（`balloon-markers`）との合わせ、決定論テスト、`doc/COMPAT_ARCHITECTURE.md` §8 への登記。
- **Out**: 自動の改ページ・スクロールの規則の変更・押し出し以外の消え方（`\c` で全部消すときのフェードなど＝要るなら要件で検討）。

## Boundary Candidates

- 押し出しの検出（layout の visible window の変化）と、薄れる層の描画。

## Out of Boundary

- 矢印と手動スクロール（`balloon-markers`）。

## Upstream / Downstream

- **Upstream**: `balloon-markers`（同じスクロールの部分を触る＝直列）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `balloon-markers`・`text-align-shadow-canon`（あふれの判定が最新の行の遠辺だけを見る件）。

## Constraints

- 既定で今の出力と同じ（既存テストが無改変で緑）。1 ファイル 1,000 行。決定論テスト網羅は必達。1 フレーム遅らせる解は取らない。

---

> **📌 2026-10-01 `/kiro-discovery`（文字の現れ方）からの注記**——新 spec `text-reveal-fade`（字が透明から不透明へ変わる現れ方）が、本 spec と同じ「字の透明度を時間で変える仕組み」と「薄れている途中の字だけを毎コマ描き直す口」を要る。**2 本は同時に走らせず、先に着地した方が作り、後の方が使う**（roadmap「文字の現れ方」節）。

## 2026-10-23 `pasta-in-windows-verification` からの申し送り（タスク 5.3・開発者 「0.1.0までに解決しない場合、独立して起票せよ」「原則として、すべての申し送りが0.1.0に解決するのであれば承認する。申し送り漏れはダメですよ。」）

- 矢印と手動スクロールは v0.1.0 の新しい spec `balloon-scroll-arrows` へ切り出した（`balloon-markers` の前半）。本 spec の上流は同 spec になった（`balloon-markers` の後半は待たない）。

## 2026-12-03 `bottom-row-text-clip` からの申し送り

- 見える窓（`crates/areka-emo-text/src/layout.rs` の `visible_window_scaled` と `slide_ink_inside`）は、横書きの最下行の字のインクが文字の領域の下端を越えた分だけ、見えている行をまとめて上へ寄せる。寄せた位置は描く拡大率の装置の画素の境へ切り上げる。寄せると最上行のインクが上端より上に出るときだけ 1 行送る。手動の送り（矢印）の位置には寄せを足さず、最後の位置（自動の窓へ戻る所）だけが寄せた窓になる。
- `scroll_marker::window_for` は末尾に拡大率（`&ScaleContract`）を受ける。
- `PositionedLine` に `ink_overhang`（インクの下端が行の矩形の下端より外にある量）と `ink_top_inset`（行の矩形の上端から字のインクの上端までの量）が増えた。どちらも横書きだけで、縦書きは 0。
- 参照: `.kiro/specs/completed/bottom-row-text-clip/design.md` の「設計の討議で決めたこと」8 と「純粋層 > LineInkCount」。
- 見直しが要る論点: 送りの動きを寄せた窓へ向けて補間するときの終点（寄せた位置）。また、寄せない窓でも拡大率が半端なとき送りの位置の端数が描く段の `round` で最大 0.5 装置の画素だけ下へ戻る。最下行のインクが境界のすぐ内側（0.5 装置の画素未満）にあるときに薄い縁が欠けうる（直しの前からの普通の送りの丸め）。直すなら要件の段で扱う。

## 2026-12-11 棚卸55の再測定（main cf24ffd7）

- 前提の変化: `text-reveal-fade` が着地した＝待つものは無い。起こしの口は `crates/areka-emo-text/src/actor_fade.rs` の `gate_time`（`actor_frame_whole.rs` が `PlaceFrame.fade` に載せ、`wants_next_frame` が同じ値から決まる）。押し出される行の薄れは `gate_time` に「薄れている途中の行がある」を足せば起こし続けられる＝`crates/areka-runtime/src/frame/scale_text.rs` は触らない見込み。面から外れた行の節は今も `viewbox_draw_nodes.rs` の `sync` がその場で消す。節の不透明度 `Visual::set_opacity`（wintf）は在る＝wintf は触らない。字ごとの焼き分け（`viewbox_draw_fade.rs`・`viewbox_draw_glyphs.rs`）は使わない見込み。
- 触るファイル: `crates/areka-emo-text/src/` の `viewbox_draw_nodes.rs`（175 行）・`viewbox_diff.rs`（130）・`viewbox_draw.rs`（410）・`actor_fade.rs`（88）・`actor_frame_whole.rs`（212）・`actor_scroll.rs`（217・手動の送りとの合わせ）・`actor.rs`（886・`ResolvedBalloonText` のキー）・`actor_present.rs`（938＝上限に近い・足すなら兄弟のファイル）・`lib.rs`＋新しいファイル（試験の兄弟を含む＝**emo-text の席**）・`layout.rs`（読むだけ）・`crates/areka-parsers/src/balloon/{model.rs, parse.rs}`・`doc/COMPAT_ARCHITECTURE.md` §8。依存のクレートは足さない。
- 規模: 7〜10 タスク。分割の案: 切らない。畳む候補: なし。
- 先に要るもの: 無し。重なり: v0.3.0 の `panic-report-log-reentry`・`taskbar-button` とは 0。`emo-text-color-glyph-reuse` とは `lib.rs` と emo-text の新しいファイルの席を分け合う（同じウェーブに置かない）。`idle-talk-growth-followup` とは、帰属が emo-text を指したときだけ重なりうる。
- 優先度の区分: A（roadmap「シェル内バルーン」節・開発者「正典にはない項目ですし、独立 spec かも」）。
- 要件定義のモデル: Opus（仕組みは `text-reveal-fade` の口に乗る）。
- 決めの持ち越し: キーはバルーン定義ごとの値（`ResolvedBalloonText` の側）に載せる＝箱の定義（`balloon.名前`ブレス）にも書ける。本来の使い手はシェル内バルーンの箱（参考ゴーストの 2 列の欄）。
- 議題: 箱の当たりの矩形に薄れていく行を入れるか（`text-reveal-fade` と同じ答え）。薄れている途中に箱の登録が外れたら（`actor_box.rs` の `sync_box_bindings` → `unregister_box`）薄れる層ごと消えてよいか（消えてよい、で足りる見込み）。節の不透明度で薄れさせるなら、色つきの字形の行も毎フレーム描き直さない見込み（申し送りの「重い」は字ごとの焼き分けの道の話）。
- 見つけた穴・古くなった記述: Upstream の `balloon-markers` は `balloon-scroll-arrows`（着地済み）に替わった。Current State の「`viewbox.rs` の整数 px のずらし描き」は古い（送りの節を動かす写し）。

## 申し送り（text-reveal-fade より）

- フレームを起こし続ける口（`gate_time` を `PlaceFrame.fade` に載せ、`wants_next_frame` が同じ値から決まる）と、行の絵に不透明度を掛ける焼き分けは text-reveal-fade で着地済み。押し出される行の薄れもこの口に乗せられる。
- 色つきの字形を含む行を毎フレーム描くと重い（受け手の道で 5〜17% の足し）。軽くするのは `emo-text-color-glyph-reuse` の持ち分。
- 根拠は `.kiro/specs/completed/text-reveal-fade/design.md` の Revalidation Triggers。

## 申し送り（idle-talk-growth-followup より）

- 持ち主: この spec（`crates/areka-emo-text/src/` の行の絵を触る）。`idle-talk-growth-followup` は同じウェーブで重なるので直していない。
- 残る物: トークを重ねると、GPU ドライバの中の 87 B の対（1 トーク 約 0.9 対）と D2D の中の 224 B（約 0.5 個）が解放されずに増える。どちらも行の記録 `viewbox_draw_record.rs` の `sync_lines` の閉包の下の `CreateBitmap` から確保される。ドライバと D2D の中の仕組みは確かめられないので、areka の側の絵の作りの回数を減らすのが直し。
- 場所（4 か所。インライン化で経路からどれかは分けられない）: `viewbox_draw_record.rs` の `bake_tile`（行の絵）、`viewbox_draw_fade.rs` の `bake_fade_tile`（残りの絵・字の絵）、`viewbox_draw_glyphs.rs` の `to_art`（色つきの字形の続きの絵）、`viewbox_draw_record.rs` の `dot_bitmap`（丸の印の絵。`record_line_with` と `viewbox_draw_fade.rs` の `bake_split` から呼ぶ）。前の 3 つは行やフェードの区切りを記録し直すたびに新しい絵を作る。`dot_bitmap` だけは既に台詞の寿命の控え（`viewbox_draw.rs` の `dots`）があり、`request_clear` と `set_compose_mode` で空にした後、鍵ごとに最初の 1 回だけ作る。
- 案: 記録し直しの回数そのものを減らせる道があれば先に取る。無ければ、捨てた行の絵・フェードの絵を寸ごとの上限つきの控えへ戻し、同じ寸の次の記録で取り出して `clear` してから焼く（wintf の合成の入れ物の控え `spare` と共有の控え `SurfaceCompositePool` と同じ形）。1 フレーム遅らせる直しは取らない。見た目（字・字の現れ方・フェードの時刻）は変えない。
- 先に足す試験: 行の絵・フェードの絵の見え方（字・字の現れ方・フェードの時刻）を固定する試験が無い道には、直しの前の振る舞いを固定する試験を先に足す。
- 檻の形: 温めの後の同じトークで `CreateBitmap` を呼ぶ回数を数として明示に書いて固定し、1 つ足すと赤になる較正を持たせる（emo-text の中に試験だけの数え口を 1 つ置くか、同じ絵の同一性を数える）。
- 効きの確かめ: 87 B の対は `CreateBitmap` のたびには現れず（0.9 秒の書き出しで大きな塊 56 個に対して 3 対）、224 B は D2D の中の控えである余地が残る。直しの後に経路つきのヒープの記録（`tools/perf/talk-rig.ps1 -WithStack`）で 87 B と 224 B の生き残りの数を比べて決める。
- 根拠: `.kiro/specs/completed/idle-talk-growth-followup/results/record.md` の 4 節の項目 1（「87 B と 224 B の確かめ」）・5 節の判定表の 87 B と 224 B の行・6 節の直す相手の一覧の 1。
- 同じ形の場所をもう 1 つ（スクロールの矢印の絵）: `crates/areka-emo-text/src/marker_surface.rs` の `MarkerSurface::draw` が、矢印の並びが変わって記録し直すたびに、出ている矢印 1 つにつき `marker_bitmap`（記号の名 `areka_emo_text::actor::marker::marker_bitmap`）で `CreateBitmap` を呼び、新しい絵を作る。直しの後の経路つきの記録 `heap-final` に、この道の 87 B の対が 1 対残った（`heap-map-stacks.txt` の stack 900・901、周期 2・talk_id 31、どれも `range=old`、`present_actor` → `run_text_phase` の下）。案と檻の形は上の 4 か所と同じ。案: 同じ矢印の絵（同じ `Arc<MarkerImage>`）の D2D の絵を記録し直しの間で持ち続ける（行の側の `viewbox_draw_render.rs` の `marker_bitmap_for` が同じ `Arc` なら覚えた絵を返す形）。檻: 温めの後の同じトークで `CreateBitmap` の回数を明示の数で固定し、1 つ足すと赤になる較正を持たせる。根拠: `.kiro/specs/completed/idle-talk-growth-followup/results/record.md` の 6 節の「直したもの（2 周目）」。
