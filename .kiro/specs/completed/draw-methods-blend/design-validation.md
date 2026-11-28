# 設計の検証: draw-methods-blend

- 対象: `design.md`（2026-11-28 生成）・`requirements.md`（承認済み）・`research.md`
- 突き合わせたコード: wintf の `visual/draw/{emit,diff,command}.rs`・`visual/draw_content.rs`・`graphics/composite.rs`、emo-compose の `plan_mix.rs`、emo-present の `draw_nodes.rs`・`presenter/timing.rs`・`draw_methods_warp_tests.rs`、parsers の `shell/mod.rs`
- 進め方: 対話なし（議題は設計の討議へ渡す）

## 設計の検証の要約

既存の 3 段（語 → `Mix` → `MixMode` → wintf）の形を保ったまま、各段の値の種類を広げ、`-source-atop` だけを wintf の「描き先を読む」描き方 1 つで閉じる設計で、境界・依存の向き・記録の扱いは既存の作りと揃っている。開発者の決めごと（GPU〔D2D〕だけ・1 フレーム遅らせない・平行移動だけの今の形に合わせない・フォークや `[patch]` を足さない・自前の効果の余地）はどれも満たしている。直すべき所は、今の画素を保つことの檻の向き、新しい層の振り分けの道の描き直しの檻、要件とウェーブの約束に書いた触るファイルと設計の食い違いの 3 つで、どれも設計の討議で決めて直せる。

## 分析（決めごととの照合）

| 決めごと | 判定 | 根拠 |
|---|---|---|
| GPU（D2D）だけ・CPU で合成しない | 満たす | `DrawImage`・`BlendImage`・`CopyFromBitmap`・`DrawBitmap`・層だけで描く。CPU はテストの見本の計算だけ |
| 今の平行移動だけの形に合わせない | 満たす | R は世界の外接矩形を物理へ写して外向きに丸めた矩形、S は `world_mat * root * 平行移動(−R)` で描き、閉じる描き方は物理の格子の恒等の変換。回転・拡大の行列が入っても式は変わらない（Revalidation Triggers に範囲の求め方の見直しを書いている） |
| 1 フレーム遅らせない | 満たす | 合成の回の中で同期に描く（8.5）。`CopyFromBitmap` を `BeginDraw` の中で呼ぶことは Microsoft の文書の Remarks（「the current batch may flush if the bitmap is active in the batch」）と合う |
| 推奨の根拠に作業の量を使わない | 満たす | 議題 1〜6 の推奨は答えの正しさ・形の保ち方・余地で語っている。`ComposeMethod` の腕の名を保つ根拠も「書かれた語の意味の層」という形の理由 |
| 外部クレートのフォーク・`[patch]` なし | 満たす | `windows` 0.62.2 のまま・新しい依存なし |
| 自前の効果を後で足す余地 | 満たす | `Mix`・`MixMode` に腕を足すだけで今の腕は変えない。描き先を読む道の「混ぜる」段を差し替えられる 1 段にしている（2 入力の効果がそのまま乗る） |
| 式の正しさ | 満たす | F2（`N = BlendImage(S を D の上に)`・`結果 = N を D の上へ SOURCE_ATOP`）を展開すると `αb·αs·Cs' + αb(1−αs)·Cb`（`Cs'` はブレンドの答え）になり、W3C の source-atop とブレンドの一般式に一致する。S の外では `N = D` なので `SOURCE_ATOP` は D を返す |
| 自動の昇格 | 満たす | `world_visual.rs` は `MixMode::default()` と比べるだけで、`BlendAtop` の件は昇格の候補にならない（コードで確かめた） |

## 重大な指摘

🔴 **重大な指摘 1**: 「今の画素を保つ」の檻が、この仕様の前の画素を固めていない
**懸念**: 2.3・6.6 の檻として挙げた「別名と正規の名が同じ画素」（`overlay`＝`d2d-source-over` ほか）は、どちらも語の表で同じ `Mix` へ写るので必ず一致し、何も確かめない。`replace` も「D2D の `BOUNDED_SOURCE_COPY` を直に描いた答えとの一致」で、比べる相手が新しい描き方そのものになっている。今の `replace` は `SOURCE_COPY`＋範囲の切り抜きで、`BOUNDED_SOURCE_COPY` へ替えたときの縁の画素は、拡大 1 以外の DPI（1.25・1.5）では確かめていない（今の `draw_methods_warp_tests.rs` の `replace` の期待は拡大 1 だけ）。
**影響**: 今描けているシェルの見え方が、黙って変わっても檻が赤にならない（要件 2.3・6.6 の「この仕様の前と同じ画素」が証明されない）。
**提案**: 完了 `draw-methods-canon` の `draw_methods_warp_tests.rs` の期待を変えないことを設計に書き、今の画素を保つことの檻として名指す。あわせて `replace` を拡大 1.0・1.25・1.5 で「今の `SOURCE_COPY`＋切り抜き」と「新しい `BOUNDED_SOURCE_COPY`＋切り抜き」で描き比べ、バイトで一致することを固める（一致しなければ議題 5 で `SOURCE_COPY` のままにする）。
**対応する要件**: 2.3, 6.6, 9.2, 9.6
**設計の該当箇所**: Testing Strategy の Integration Tests（`draw_methods_composite_warp_tests.rs`）・PlanMix の写しの表・討議へ渡す事項 5

🔴 **重大な指摘 2**: 新しい層の振り分けの道が、範囲だけの描き直しのバイト一致の檻に入っていない
**懸念**: `composite_read_damage_tests.rs` が対象にするのは `BlendAtop` の件・`DISSOLVE` の件・範囲の外へ効く重ね方の件だけで、いちばん新しく危うい道（不透明度の層・図形の切り抜きの層・近道のまとめの中の `BlendAtop`、`BlendAtop` で重ねるまとめ）は、範囲だけの描き直しと全部の描き直しのバイト一致の対象に入っていない。また、判定の「層の対の間に（深さを問わない）`BlendAtop` の `Draw` か `PushGroup` が在るか」は、入れ子のまとめの中身（自分の作業用の絵を読むので外の層を読まない）まで数えてしまい、要らない層まで作業用の絵の道へ回す。図形の切り抜きの層は `element-clipping-option`（C31）で areka の計画から出るようになるので、この道は「公開の口の約束のためだけ」ではなくなる。
**影響**: 範囲だけの描き直し（`emit_within` の間引き・軸に沿う切り抜きの中の写し）とこの道の組み合わせで画素がずれても見つからない（8.4）。判定が粗いと、描き先を読む件が無いのと同じ答えになる層の描く手順まで変わる（6.6 の「今のまま」の範囲がぶれる）。
**提案**: `composite_read_damage_tests.rs` の対象に「不透明度の層・図形の切り抜きの層・近道のまとめの中の `BlendAtop`」と「`BlendAtop` で重ねるまとめ」を足す。`reads_destination` は入れ子の `PushGroup` の中身を数えず、まとめ自身の `mix` だけを数えると書く。図形の切り抜きの層を戻すときの `SOURCE_COPY` は層の `contentBounds` の中で範囲の外へも効くので、作業用の絵の矩形を `contentBounds` と同じにすると書く。
**対応する要件**: 8.4, 6.6, 9.3, 6.3
**設計の該当箇所**: System Flows の「層の中で描き先を読む件」・ReadDestination の Contracts（`reads_destination`）・Testing Strategy の `composite_read_damage_tests.rs`

🔴 **重大な指摘 3**: 触るファイルが、要件の境界とウェーブの約束に書いたものと食い違う
**懸念**: 要件の Adjacent expectations は「読み手は語の表 `element_method_words.rs` とその兄弟のテストだけに触る」と書くが、設計は `crates/areka-parsers/src/shell/mod.rs` の 75 行目（再公開）を直す（モジュールが非公開なので、再公開は形の上で要る）。ほかにも、ウェーブの表（roadmap.md の C29 ②）に無いファイルを触る: emo-present の `presenter/timing.rs`・`timing_tests.rs`、emo-compose の `lib.rs`・`plan_issues_tests.rs`、wintf の `draw/builder.rs`・`draw/diff.rs`・`draw/mod.rs`・`graphics/mod.rs`・新しい `composite_read_damage_tests.rs`、`.kiro/steering/tech.md`。
**影響**: 同じウェーブの `ghost-alias-file`（`shell/` の持ち手）・`balloon-text-visual-tree`（wintf の使い手・emo-present の持ち手）と、知らせていないファイルで重なりうる。要件と設計の境界の食い違いは、タスク生成と実装のレビューで「境界の外に触った」と読まれる。
**提案**: 設計の形（本質の案）は変えずに、要件の Adjacent expectations の読み手の行を「語の表・兄弟のテスト・`shell/mod.rs` の再公開の 1 行」に直し、上の一覧を設計の Boundary Commitments に明記する。`ghost-alias-file` と `balloon-text-visual-tree` のセッションへ触るファイルを知らせて、重ならないことを確かめる（回避の形へは逃げない）。
**対応する要件**: Boundary Context（Adjacent expectations）, 1.4, 10.3
**設計の該当箇所**: File Structure Plan・Boundary Commitments・討議へ渡す事項 6

## 設計の強み

1. **描き先を読む描き方（道 B）が、1 項 1 節のまま後の変化に耐える**: 計画はベースの絵の作り方を知らず、R は物理の格子の整数の矩形、閉じる描き方は恒等の変換なので、element ごとの行列の変換が入っても式が変わらない。「写す → 混ぜる → 閉じる」の「混ぜる」を差し替えられる 1 段にしたことで、`draw-methods-glow` の 2 入力の自前の効果が同じ道に乗る。範囲の外の扱い（`unbounded` を真にしない）も、S の外で `SOURCE_ATOP` が D を返す性質から正しく導いている。
2. **語の表と門が 1 か所にまとまり、抜けを型で見つける**: 正規の名・別名・「描けるか」を 1 つの静的な表から出し、`is_implemented_name(w) == from_name(w).is_implemented()` を全部の綴りと揺れで確かめる。`CompositeRule`・`BlendKind` を `#[non_exhaustive]` にせず、emo-present の `mix_mode_of` の網羅 match と「13・26 の D2D の値を 1 回ずつ覆う」テストで、D2D の値との対応の抜けを見つける形にしている。

## 最終判定

- **判定**: GO
- **根拠**: 既存の作りとの食い違いや、開発者の決めごとに反する所は無く、要件の全部に部品と流れが対応している。3 つの指摘は檻と境界の書き方の直しで、設計の討議の中で決めて design.md に反映できる。
- **次の手順**:
  1. 設計の討議（`/kiro-design-discussion draw-methods-blend`）で、指摘 1〜3 と「設計の討議へ渡す事項」1〜6 を合わせて決める。
  2. 決めたことを design.md（と、指摘 3 は requirements.md の Adjacent expectations）に反映する。
  3. `/kiro-spec-tasks draw-methods-blend` でタスクを作る。
