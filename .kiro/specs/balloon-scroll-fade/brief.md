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

## 2026-12-09 棚卸54の再測定（main 57d06c26）

- 前提の変化: 上流の `balloon-scroll-arrows` は着地した（手動の送りは `crates/areka-emo-text/src/actor_scroll.rs`・`scroll_marker.rs`）＝待つものは透明度の仕組み（`text-reveal-fade`）だけ。文字の層は wintf の描画の木へ移り（`balloon-text-visual-tree`）、送りは送りの節の位置を動かす写しになった。面から外れた行は `viewbox_diff.rs` の `collect_lines` に入らず、`viewbox_draw_nodes.rs` の同期が行の節を消す＝押し出された行を薄れさせるには、その節を消さずに残して節の不透明度（wintf の `Visual::set_opacity`）を下げる形が近い。押し出しの計画の `viewbox_draw_plan.rs` は消えた。
- 前提の変化（続き）: 待機の門（`idle-cpu-load`）で、文字の層は前と同じフレームを描かず（`actor_frame_whole.rs`）、次のフレームは次に現れる字の時刻にだけ起こす（`crates/areka-runtime/src/frame/scale_text.rs` の `next_reveal`）。字が出切った後の押し出しの薄れには、終わるまで毎フレーム起こす口が要る（`text-reveal-fade` が作る口に乗せる）。見える窓は `layout.rs` の `visible_window_scaled`（寄せつき・申し送りの節のとおり）。
- 触るファイル: `crates/areka-emo-text/src/{viewbox_diff.rs, viewbox_draw.rs, viewbox_draw_nodes.rs, actor_present.rs, actor_frame_whole.rs, actor_scroll.rs（手動の送りとの合わせ）, actor.rs, layout.rs（読むだけで済めば触らない）, lib.rs}`＋検査の新しいファイル（**emo-text にファイルを足す**）・`crates/areka-runtime/src/frame/scale_text.rs`（`text-reveal-fade` の口で足りれば触らない）・`crates/areka-parsers/src/balloon/{model.rs, parse.rs}`・`doc/COMPAT_ARCHITECTURE.md` §8。依存のクレートは足さない。
- 規模: 7〜10 タスク（棚卸㉓は 6〜9・行の節を残す分を足した）。分割の案: 切らない。
- 先に要るもの: `text-reveal-fade`（透明度の仕組みと毎フレーム起こす口・触るファイルも重なる＝同じウェーブに並べず後に取る）。`idle-talk-growth` の直しの候補（`viewbox_draw.rs`）とも重なりうる。
- 優先度の区分: A（roadmap「シェル内バルーン」節・開発者「正典にはない項目ですし、独立 spec かも」）。
- 要件定義のモデル: Opus（仕組みは `text-reveal-fade` に乗る）。
- 決めの持ち越し: キーはバルーン定義ごとの値（`actor.rs` の `ResolvedBalloonText` の側）に載せる＝箱の定義（`balloon.名前`ブレス）にも書ける。本来の使い手はシェル内バルーンの箱（参考ゴーストの 2 列の欄）。
- 議題: 箱の当たりの矩形に薄れていく行を入れるか（`text-reveal-fade` と同じ答え）。押し出された行が薄れている途中に箱の登録が外れたら（`actor_box.rs` の `sync_box_bindings` → `unregister_box`）薄れる層ごと消えてよいか（消えてよい、で足りる見込み）。
- 見つけた穴・古くなった記述: Upstream の `balloon-markers` は `balloon-scroll-arrows`（着地済み）に替わった。Current State の「`viewbox.rs` の整数 px のずらし描き」は古い（送りの節を動かす写し）。

## 申し送り（text-reveal-fade より）

- フレームを起こし続ける口（`gate_time` を `PlaceFrame.fade` に載せ、`wants_next_frame` が同じ値から決まる）と、行の絵に不透明度を掛ける焼き分けは text-reveal-fade で着地済み。押し出される行の薄れもこの口に乗せられる。
- 色つきの字形を含む行を毎フレーム描くと重い（受け手の道で 5〜17% の足し）。軽くするのは `emo-text-color-glyph-reuse` の持ち分。
- 根拠は `.kiro/specs/completed/text-reveal-fade/design.md` の Revalidation Triggers。
