# 実装計画: draw-methods-blend

- 中身の正本は design.md（型と写しの表・「描き先を読む描き方」「層の中で描き先を読む件」の流れ・File Structure Plan・Testing Strategy・設計の討議で決めたこと 1〜6）。ここでは働きと完了の姿だけを書く。
- 順は「wintf の腕と描き方（1）→ 語彙（2）→ 計画と節の写し（3）→ 檻（4）→ 台帳と文書（5）→ 実機（6）」。1 と 2 は crate が違うので並べて回せる。計画の形を変える 3.2 は 1.1・2.1・2.2 と `replace` の決め（3.1）が要る。
- どのタスクの後もワークスペースがコンパイルでき、触った crate のテストが緑であること（型の名の付け替えで落ちる呼び手・テストは、そのタスクの中で追随させる）。
- ウェーブの約束（design.md「Out of Boundary」・File Structure Plan の補足）: `decode.rs`・`model.rs`・`shell_target.rs`・`mount.rs`・`damage.rs`・`damage_tests.rs`・`plan_bounds.rs`・`plan_extent.rs` は差分 0 行。`damage.rs` に触らずに済まないと分かったら、実装の前に `balloon-text-visual-tree` のセッションと相談する。
- 完了 `draw-methods-canon` の `draw_methods_warp_tests.rs` の期待は変えない（今の重ね方の語の画素の檻）。どのタスクの後も緑のまま。
- 1 ファイル 1,000 行。越えそうなら兄弟のテストのファイルへ分ける。確かめは触った crate のテストに絞り、2 回目からは赤のテストだけ回す。

- [x] 1. wintf: 描き先を読む混ぜ方と、描き方の決め
- [x] 1.1 (P) 混ぜ方に「ブレンドを `SOURCE_ATOP` で閉じる」腕を足し、描き方の決め・落とし先・同一性を広げる
  - 節の混ぜ方に `BlendAtop`（ブレンドの値つき）を、描き方の決めに `BlendAtop` と「ブレンドの口が無いときの落とし先（重ね方つき）」を足す。値が 0〜25 の外なら今のとおり範囲の外の扱いが先
  - ブレンドの口（DC6）が無い装置では、`Blend` は `SOURCE_OVER`・`BlendAtop` は `SOURCE_ATOP` で描き、`error!` は今の 1 つの印を共有してプロセスで 1 度だけ
  - 描く件とまとめの同一性の鍵に種類 2 の腕を足し、同じ数値の重ね方・ブレンドと別の鍵になる。範囲だけの描き直しでは `BlendAtop` を範囲を持つ件（`SOURCE_OVER` と同じ範囲）として扱う
  - この時点の `BlendAtop` の描く件は、落とし先と同じ `SOURCE_ATOP` で描く（1.2 で描き先を読む描き方へ替える）
  - 完了の姿: 描き方の決めの純粋なテスト（`emit_blend_tests.rs`）で、`BlendAtop` の範囲・DC6 の有無・落とし先の値・鍵が重ね方／ブレンドと衝突しないことが緑。`world_visual.rs`・`promotion_shape.rs` の差分 0 行で `cargo test -p wintf` が緑
  - _Boundary: WintfMix_
  - _Dispatch: standard — 腕の追加に描き方の決めと範囲の扱いの新しい枝が伴う_
  - _Requirements: 3.2, 3.3, 3.4, 3.5, 7.4, 7.5, 8.4_

- [x] 1.2 描き先の画素を読んで混ぜ、`SOURCE_ATOP` で閉じる描き方を作る
  - 新しいモジュールで、範囲 R（世界の外接矩形を物理へ写し外向きに丸め、最近傍でなければにじみの余白を足し、描き先の大きさで切る）を求め、作業用の絵へ描き先の R を写し、その上に新規レイヤをブレンドで描き、描き先へ R の左上に `SOURCE_ATOP`・最近傍・整数の位置で閉じる。R が空なら描かない
  - 作業用の絵と DC は今のまとめの控えを使い回し、控えの鍵は「節の実体と用途（まとめの中身・描き先の写し・層の中身）」の組にする
  - 「混ぜる」段を差し替えられる 1 段にする（今はブレンドだけ・自前の効果の腕を後で足す余地）
  - 描き先が絵でない・作業用の絵を作れない・写しに失敗したときは、種類ごとにプロセスで 1 度 `error!`（実体・HRESULT・段）を残し、その件を `SOURCE_ATOP` で描く。合成の回の中で同期に描き、フレームを遅らせない
  - 描く件の `BlendAtop` の腕をこの描き方へつなぐ。混ぜ方が `BlendAtop` のまとめも、まとめの中身の絵を同じ描き方で描き先へ閉じる（R は 1 枚の `local_aabb` を節の変換で写した矩形・控えの鍵は「まとめの中身」と「描き先の写し」の 2 つ）。`unsafe` には `// SAFETY:` を書く
  - 完了の姿: `emit_read_tests.rs`（WARP）で、`BlendAtop` の描く件と `BlendAtop` で重ねるまとめの答えが「同じ下の画素の上に写し・ブレンド・`SOURCE_ATOP` を D2D で直に組んだ答え」と各成分 ±1、R の外の画素がバイトで不変、落とし先の道が緑
  - _Dispatch: standard, effort high — 設計が形を与えるが、描き先の写しと作業用の絵の控えの扱いに前例が無い_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 5.4, 6.3, 7.5, 8.5_

- [x] 1.3 描き先を読む件を中に持つ層を、作業用の絵で描いて同じ答えにする
  - 命令の範囲に描き先を読む件（`BlendAtop` の描く件か、混ぜ方が `BlendAtop` のまとめ）が在るかを答える判定を足す。入れ子のまとめの中身は数えず、まとめは自身の混ぜ方だけを数える
  - 在るとき: `SOURCE_OVER` で整数の平行移動のまとめは層の近道を使わず作業用の絵のまとめで描く。不透明度の層は透明から始まる物理の画素の作業用の絵に中身を描いて不透明度つきで重ねる。図形の切り抜きの層は作業用の絵（矩形は層の `contentBounds`）へ背景を写し、中身を描き、同じ図形の層の中へ `SOURCE_COPY` で戻す。軸に沿う矩形の切り抜きはそのまま
  - 無いとき: 今の描く手順のまま
  - 完了の姿: `emit_read_tests.rs` で、層の中（不透明度・図形の切り抜き・近道のまとめ）の `BlendAtop` の答えが層を使わない同じ並びの答えと ±1、描き先を読む件の無い層の答えが今とバイトで一致、判定が入れ子のまとめの中身を数えないことの純粋なテストが緑
  - _Dispatch: standard, effort high — 層ごとの振り分けの枝を新しく書く_
  - _Requirements: 6.3, 6.6, 8.4_

- [x] 1.4 `DISSOLVE` の件を全面の写しの候補から外し、範囲だけの描き直しの一致を固める
  - `DISSOLVE`（`Blend` と `BlendAtop` のどちらでも）の描く件に、全面の写しの判定が見る件の欄で印を付け、写しの候補から外す（`diff.rs` の側だけで・`damage.rs` は差分 0 行）
  - 新しい `composite_read_damage_tests.rs` を graphics の `mod.rs` から宣言し、`BlendAtop` の件・`DISSOLVE` の件・範囲の外へ効く重ね方（`SOURCE_IN`・`SOURCE_COPY`）・不透明度の層／図形の切り抜きの層／近道のまとめの中の `BlendAtop`・`BlendAtop` で重ねるまとめのそれぞれで、範囲だけの描き直しと全部の描き直しをバイトで比べる。`DISSOLVE` を含む部分木を整数で動かしたとき写しの道を取らないことも見る
  - `DISSOLVE` の模様が描き先の画素の座標で決まらずバイトが合わないときは、`DISSOLVE` の件も描き先を読む描き方（R の上で混ぜて範囲の中を写す）へ回す（設計の討議で決めたこと 4）
  - 完了の姿: 上の各件でバイト一致が緑で、`DISSOLVE` の印を外すと動かした件が赤（較正）
  - _Dispatch: standard — 件の欄の印と、新しいバイト比較の檻_
  - _Requirements: 3.6, 8.4, 9.3_

- [x] 2. 語彙: 合成の規則と、別名を解く語の表
- [x] 2.1 (P) 規則の型と、正規の名・別名を 1 か所で解く語の表を作る
  - 重ね方 13 種・ブレンド 26 種（D2D の列挙の順・D2D の名へ改める＝`Add`→`LinearDodge`・`Divide`→`Division` と 7 種を足す）と、ブレンドと `SOURCE_ATOP` の組の欄 `source_atop`（作り口は `new`・`atop`）を持つ。語の意味に重ね方の正規の名の腕を足す。今の重ね方の語の腕の名は保つ
  - 1 つの静的な表で綴りを 1 回だけ書く: 正規の名 64（`d2d-` ＋ 規則の名 ＋ 要れば `-source-atop`・`d2d-dissolve-source-atop` は作らない）・ukadoc の別名 53・今の重ね方の語 9 と `auto`。pattern定義の比べ方は今の正規化の規則を両側に当て、確保しない
  - 表に無い綴り（`blend-dither-fast`・光る 2 種の 4 綴り・`blend-nonsense`・`d2d-nonsense`）は未知の語。近い規則へ読み替えない
  - 「描けるか」の答えは、語の名からも語の意味からも同じ表と同じ規則から出す（この時点では今の 9 綴りだけが描ける＝答えは今と同じ。3.2 でブレンドと重ね方の正規の名が描けるへ変わる）
  - ファイルの頭と型の説明（「`blend-*` 群と `auto` は口だけ」「19 種」）を今の働きと正規の名に直し、同じファイルのテスト（`seven_meanings_are_implemented`・`blend_kind_is_fully_enumerated`）を 26 種の網羅へ直す。crate の再公開に重ね方の型を足す
  - 名の付け替えの追随: emo-present の `presenter/timing.rs` の鍵の欄を `source_atop` へ、`timing_tests.rs` の作り口を `atop` へ。ほかの呼び手（`fold_method_tests.rs` ほか）は名が変わらないので直さない
  - 完了の姿: `cargo test -p areka-emo-compose -p areka-emo-present -p areka-seriko` が緑で、今の 9 綴りの答えと描く画素が変わらない
  - _Boundary: MethodVocabulary_
  - _Dispatch: standard — 規則の型と、確保しない表引きの新しい語の表_
  - _Requirements: 1.1, 1.2, 1.3, 1.5, 1.6, 1.7, 5.1, 5.2, 5.4, 7.3, 10.3_

- [x] 2.2 (P) element定義の読み手に正規の名の 64 綴りを足す
  - 読み手の語の表に正規の名 64 綴りの表を足し、画像の element にする判定がそれを含む。比べ方は書かれた綴りの完全一致のまま。モジュールの再公開の 1 行（`shell/mod.rs` の 75 行目）に足す
  - ファイルの頭と判定の説明を今の働きに直す
  - 完了の姿: `element_method_words_tests.rs` で、64 綴りがどれも画像の element になり、綴りの数が 64、大文字の綴りと `d2d-dissolve-source-atop` が画像の element にならないことが緑（`cargo test -p areka-parsers`）
  - _Boundary: ReaderWords_
  - _Dispatch: mechanical — 兄弟の `BLEND_ELEMENT_WORDS` と同じ形の表と期待_
  - _Requirements: 1.4, 1.5, 1.7, 9.4, 10.3_

- [x] 2.3 「描けない語の例」に使うブレンドの語を、前後とも描けない光る語へ替える
  - `draw_plan_tests.rs` の `BLEND_ELEMENT_WORDS[0]`・`log_firing_tests.rs` の例（`Unknown("blend-add-glow")` へ）・`plan_issues_tests.rs` の例を光る語へ替え、確かめる中身（記録の数・水準・欄）は変えない
  - `shell_target_element_base_tests.rs` に光る語の行で「描けない描画メソッド」の `warn!` が 1 行 1 件の表明を足す（`blend-multiply` の行の反転は 3.2）
  - 完了の姿: 替えたテストが今のコードで緑（光る語は 3.2 の後も描けないので、3.2 で赤にならない）
  - _Depends: 2.1_
  - _Dispatch: mechanical — 例の綴りを差し替えるだけで期待は変えない_
  - _Requirements: 5.1, 7.2, 9.6, 9.7_

- [x] 3. 計画と節の写し（compose → present の統合）
- [x] 3.1 `replace` を `BOUNDED_SOURCE_COPY` で描けるかを画素で決める
  - 新しい `draw_methods_composite_warp_tests.rs` を `draw_nodes.rs` の末尾から宣言し、節を wintf の混ぜ方の値で直に組んで（計画の形の変更 3.2 を待たない）、拡大 1.0・1.25・1.5 で「今の `SOURCE_COPY`＋範囲の切り抜き」と「`BOUNDED_SOURCE_COPY`＋範囲の切り抜き」を描き比べる
  - 一致しないときは、3.2 で `replace` を今の `SOURCE_COPY`＋切り抜きのまま写し、`d2d-bounded-source-copy` の別名から外す決めとして、実装を止めて開発者に報告する。報告には「`replace` と `d2d-source-copy` が同じ `SOURCE_COPY` の値になり、範囲の切り抜きを付けるかを値で分けられない（設計に無い区別が要る）」を書く（設計の討議で決めたこと 5・要件の決め 2）
  - 完了の姿: 3 つの拡大でバイト一致が緑（または報告が済み、3.2 の `replace` の写し先が決まっている）
  - _Dispatch: standard — 結果で道が分かれる比べの檻_
  - _Requirements: 2.3, 6.6, 9.3_

- [x] 3.2 計画の重ね方を「重ね方 13 とブレンド」の 2 つの腕にし、語 → 計画 → 節の写しを広げる
  - 計画の重ね方を `Composite(規則)` と `Blend(ブレンド)` の 2 つの腕にし、`SOURCE_OVER` の定数と、正規の名を書く表示を持たせる。語 → 重ね方の写しは design.md の表のとおり（`replace` は 3.1 の結果に従い一致なら `BOUNDED_SOURCE_COPY`・`d2d-dissolve` の組は描けない）
  - 項の列は名の追随だけ（最初の項の読み替え・まとめの開閉は変えない）。範囲の切り抜きは `BOUNDED_SOURCE_COPY` のときだけ付け、`d2d-source-copy` には付けない。入れ子の面を「平らに重ねる」の説明を、描けない語（`auto`・未知・光る 2 種）だけに当たる形へ直す
  - emo-present の写しを節の混ぜ方返しにし、重ね方 13 とブレンド 26 を網羅の match で書く（既定の腕なし）。`-source-atop` の組は `BlendAtop`
  - 描けるへ変わることで反転する期待を直す: `draw_plan.rs` の同じファイルのテスト（`blend_spellings_stay_undrawable`・`mix_exists_exactly_when_drawable`＝光る 2 種だけが描けない）・`shell_target_element_base_tests.rs` の `blend-multiply`・`d2d-multiply` の行は warn 0・seriko の `table.rs` の `frames[2]` は描ける・`plan_issues_tests.rs` に描ける語の面を何度組んでも warn 0 を足す
  - 名の追随: `plan_mix_tests.rs`・`draw_plan_tests.rs`・`bind_steps_tests.rs`・`golden_tests_plan_order_tests.rs`・`draw_nodes_tests.rs` の旧い重ね方の名
  - 完了の姿: `cargo test -p areka-emo-compose -p areka-emo-present -p areka-seriko` が緑で、`draw_methods_warp_tests.rs` の期待が差分 0 行のまま緑。`blend-multiply` の行の読み込みで「描けない描画メソッド」の `warn!` が 0 件
  - _Depends: 1.1, 2.1, 2.2, 2.3, 3.1_
  - _Dispatch: standard — crate をまたぐ型の形の変更と写しの網羅（形は設計が与える）_
  - _Requirements: 1.2, 2.1, 2.2, 2.3, 3.1, 3.7, 4.1, 5.4, 6.3, 6.5, 6.6, 7.1, 9.6, 9.7_

- [x] 3.3 写しの網羅とコマの鍵を固める
  - `draw_nodes_tests.rs` で、重ね方 13 の値が 0〜12 を、ブレンド 26 の値が 0〜25 をちょうど 1 回ずつ覆い、規則の並びの添字と D2D の値が一致することを固める
  - `presenter/timing.rs` のコマの鍵に重ね方の腕を足し、`d2d-xor` と `d2d-plus` のコマが同じ鍵に潰れないことを `timing_tests.rs` で固める
  - 完了の姿: 2 つのテストが緑で、鍵の重ね方の腕を外すと `timing_tests.rs` が赤（較正）
  - _Dispatch: mechanical — 期待の値と腕の形を設計が与える_
  - _Requirements: 2.1, 3.1, 5.4_

- [x] 4. 語ごとの画素と綴りの檻
- [x] 4.1 ブレンド 26 種と `-source-atop` の 25 の画素を固める
  - 新しい `draw_methods_blend_warp_tests.rs` を `draw_nodes.rs` の末尾から宣言し、シェル（`surfaces.txt` の element定義）を画面の外の描き手で組む
  - 26 種と 25 のそれぞれで、ベース不透明・半透明・全透明、新規半透明・全透明、新規レイヤの範囲の外の 6 点を固める。見本の色は `emit_blend_tests.rs` と同じ値で、各種の `f(F, B)` はその見本から引き、α の式（D2D の基本の式と F2）はテストの中で計算する。比べ方は乗算済みの各成分 ±1
  - `d2d-dissolve` は同じ入力で 2 回描いた画素の一致と、新規不透明・全透明の所の画素を固める
  - 完了の姿: 51 の語の 6 点と `d2d-dissolve` の表明が緑（`cargo test -p areka-emo-present`）
  - `surfaces.txt` に正規の名を書くので、読み手の表（2.2）と計画の写し（3.2）が要る
  - _Dispatch: standard — 種類ごとの期待値を見本と式から組み立てる_
  - _Requirements: 3.2, 3.3, 3.4, 3.5, 3.6, 4.2, 4.3, 4.4, 4.5, 9.1, 9.3_

- [x] 4.2 重ね方 13 種・別名・入れ子・最初の element・コマと着せ替えの画素を固める
  - 3.1 の `draw_methods_composite_warp_tests.rs` に、重ね方 13 種の 6 点と範囲の外、今の重ね方の語の別名と正規の名が同じ画素（`overlay`＝`d2d-source-over` ほか 6 組）を足す
  - 入れ子の面をブレンドと `-source-atop` の語で指したときの画素、最初の element が `-source-atop` の語・`d2d-source-atop`・`d2d-source-in` のときに写すこと、コマ（pattern定義）と着せ替えで同じ語が同じ規則で描かれることを固める。はみ出しと外形が今のままであることも見る
  - 完了の姿: 足した表明が緑で、`draw_methods_warp_tests.rs` の期待が差分 0 行のまま緑
  - _Dispatch: standard — 入れ子・最初の element・コマの組み立てを伴う画素の檻_
  - _Requirements: 2.1, 2.2, 2.3, 3.7, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 9.2, 9.3, 9.5_

- [x] 4.3 (P) 正規の名と別名の綴りの解きを固める
  - 新しい `method_words_tests.rs` で、正規の名 64 綴りがそれぞれ期待の規則と組へ解け表示が元の綴りに戻る、別名 59 綴りが表のとおりの正規の名と同じ値になる、`blend-dither-fast`・`d2d-dissolve-source-atop`・光る 2 種の 4 綴り・`blend-nonsense`・`d2d-nonsense`・`d2d-` が未知で描けない、表の綴りが正規化して一意、名からの答えと意味からの答えが全部の綴りと揺れ（大小・`-`・`_`・空白）で一致、を固める
  - parsers の 2 つの読み手の表の各綴りが、光る 2 種を除いて描ける語になることを固める
  - 完了の姿: `cargo test -p areka-emo-compose method_words` が緑
  - _Boundary: MethodVocabulary_
  - _Depends: 2.2, 3.2_
  - _Dispatch: mechanical — 期待の対応表を要件の Introduction と設計が与える_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 9.4_

- [x] 5. 台帳と文書
- [x] 5.1 網羅台帳を今の働きと正規の名に合わせる
  - `assets.toml` の `blend-*` 55 行と旧い別名 2 行を、今の描く道（計画 → 描画の木の節 → GPU）と写る正規の名で書き直す。描ける 51 行は `implemented`、旧い別名 2 行は `alias` のまま本文を直す、光る 2 種の 4 行は描かないまま「D2D に無い ukadoc 独自の合成で、この仕様では描かない・描く spec は `draw-methods-glow`」
  - 今の重ね方の語の行（`overlay`・`overlay-fast`・`interpolate`・`replace`・`reduce`）に写る正規の名を足す。外れた CPU の転写の名指しを残さない
  - 生成物（`briefing-assets.md`・`report/assets.md`）は手で直さず `ukadoc-survey -- report` で作り直す
  - 完了の姿: 台帳の検査と生成が通り、`git grep -n "flatten_surface\|blit::execute" -- doc/ukadoc-coverage` が 0 件
  - _Dispatch: mechanical — 行ごとの文言と状態を設計が与える_
  - _Requirements: 5.3, 10.1_

- [x] 5.2 (P) §8 と steering の行を足し、起票済みの spec が PR に入ることを確かめる
  - `doc/COMPAT_ARCHITECTURE.md` §8 に design.md の Docs の 9 つの決めを別々の行で足す（既にある行は変えない）
  - `.kiro/steering/tech.md` の 1903 より前の行に「`-source-atop` の語は `SOURCE_ATOP` で描く」を足す
  - `.kiro/specs/draw-methods-glow/brief.md` と roadmap の行が、このブランチの `main` との差分に在ることを確かめる
  - 完了の姿: §8 に 9 行が在り、3 つのファイルが `git diff --stat origin/main...HEAD` に出る
  - _Boundary: Docs_
  - _Dispatch: mechanical — 行の中身を設計が与える_
  - _Requirements: 2.1, 3.1, 4.1, 5.3, 5.5, 10.2, 10.3_

- [x] 6. 実機で確かめる
  - ワークツリーの `target\` の下に試験用のシェル（ブレンド・`-source-atop`・重ね方の代表と、入れ子・最初の element・着せ替え）を置き、実機の areka で表示する。SSP の環境は変えない
  - MCP の `dump_surface` の画素を WARP の見本と見比べ、`-source-atop` の語でベースの外形に切り抜かれた所・`d2d-dissolve` で載らなかった所でクリックが下の窓へ通り、当たり判定と食い違わないことを確かめる
  - 読み込みの記録で、描ける語についての「描けない描画メソッド」の `warn!` が 0 件、光る語の行が 1 行 1 件であることを確かめる
  - 完了の姿: 見比べの結果と記録の件数を research.md に控える
  - _Dispatch: standard — 実機の操作と見比べ_
  - _Requirements: 8.1, 8.2, 8.3, 10.4_

## Implementation Notes
- `CopyFromBitmap` は WARP で描き先 DC の未処理の描画を流さない。描き先を写す前に `Flush` が要る（層の中の写し・図形の切り抜きの背景の写しも同じ）。
- `DISSOLVE` の全面の写しから外す印は `diff.rs` の `EntryKind::Draw` の欄 `unscrollable: bool` と決めた（`balloon-text-visual-tree` の `range_free` がこの名を見る・11-28 に合意）。
- 層の中で `GetTarget` を写すと、WARP では層の中身が返る（文書の約束は無い）。そのため層の振り分けは今の道と画素で区別できず、檻は「振り分けたときに作業用の絵を作る」数で見る。
- `damage.rs` の外す件の判定（403〜407 行）を `unbounded: true` か `unscrollable: true` の `matches!` に直し、`damage_tests.rs` の 4 か所の字面に `unscrollable: false` を足すのは、この枝で入れる（`balloon-text-visual-tree` が 11-28 に承諾・行の単位で後着がマージ）。ウェーブの約束の `damage.rs`・`damage_tests.rs` 差分 0 行はこの 3 か所だけ例外。
- `DISSOLVE` の模様は描き先の画素の座標で決まる（拡大 1.0・1.25 で範囲だけの描き直しと全部の描き直しがバイト一致）。描き先を読む描き方へ回す落とし先は要らなかった。
- `replace` は `BOUNDED_SOURCE_COPY`＋範囲の切り抜きで、今の `SOURCE_COPY`＋範囲の切り抜きと拡大 1.0・1.25・1.5 でバイト一致（WARP）。3.2 で `replace` を `BOUNDED_SOURCE_COPY` へ写す。
- 範囲の外（`/kiro-complete` の棚卸へ）: 台帳 `ukadoc:descript_shell_surfaces:bind:1` は語彙のみだが `crates/areka-seriko/src/table.rs` では純 `bind` も `never` と同じ CallOnly で表に載る。`doc/ukadoc-coverage/briefing-assets.md` の「未知の記述の扱い」の節（`collisionex` を何も記録せず読み飛ばす・記録 3 つの数）が古いままの見込み。世代別対応表を作るスクリプトはリポジトリに無い。
- 範囲の外（`/kiro-complete` の棚卸へ）: `dump_surface` は色が α を越える画素（`d2d-mask-invert` が作る）で画面と違う値を返す（`crates/areka/src/png_image.rs` の `unpremultiply` が色を α で頭打ちにし α0 で色を捨てる）。PNG の形の限りで応答の形は変えていない。
- 完了時の棚卸: その場で解決 0 件・申し送り 1 件（`coverage-roadmap-refresh` の brief へ、世代別対応表・「未知の記述の扱い」の節・台帳の `bind:1` の 3 点）・起票 0 件。`dump_surface` が色が α を越える画素で画面と違う値を返す件は、乗算していない PNG では表せない形の限界で、`crates/areka/src/png_image.rs` の `unpremultiply` の説明に書いてあるので直さない。
- `main` から取り込んだ `extent-element-offset`（PR#519）で、面の外形がはみ出す element まで広がるようになった。はみ出しの檻の外形の期待を 60×10 から 90×10 へ直した（画素の期待は変わらない）。
