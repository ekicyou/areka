# ギャップ分析: draw-methods-blend

- 対象: `.kiro/specs/completed/draw-methods-blend/requirements.md`（未承認の下書き）
- 測った木: worktree `claude/kiro-start-draw-methods-blend-0d840e`（main `b05e652f` の上・要件の下書きのコミット `89736f9c`）
- 方針: 決めは出さず、事実・候補・研究の項目を並べる。推奨の根拠に作業の量を使わない。描画は GPU（D2D）だけを候補にする（CPU の合成は候補にしない）。今の絵の形（平行移動だけ）に合わせた仕組みを推さない（element ごとの行列の変換が近く入る）。外部クレートはフォークも `[patch]` もしない。

## 1. 分析の要約

- **語の表と門は小さく足りる**: `BlendKind` は 19 種で 9 種が無い（`method.rs`）。「描けるか」の 1 か所（`is_implemented_name`）は確保しない比べ方で、読み手の `BLEND_ELEMENT_WORDS`（57 綴り・`blend-dither-fast` を含まない）と `same_canonical` を使えば、ブレンドの語を足しても確保せずに答えられ、`blend-dither-fast` も自然に外れる。穴は 1 つ: `parse_blend` に `dither` を足すと、pattern定義の正規化で `blendditherfast` が `Blend{Dither, fast}` に解けてしまう（`is_known_name` が真になり未知の語の記録の数え方が変わる）。弾く行が要る。
- **計画と節の写しは「腕を 1 本足す」形で通る**: 計画の `Mix` に重ね方の 5 つしか無く、emo-present の `mix_mode_of` は `D2D1_COMPOSITE_MODE` を返し、絵の葉は `VisualDrawContent::new_ex`（重ね方だけ）で作る。wintf には `MixMode::Blend`・`new_blend`・`VisualGroup{mix: MixMode}`・まとめの作業用の絵の上の `BlendImage`・範囲だけの描き直しの扱い（ハッシュ・`unbounded`）が既に在る。`-fast` でない 25 種は、`Mix` にブレンドの腕を足して `mix_mode_of` を `MixMode` 返しにすれば、element定義・pattern定義・入れ子の面（まとめの節）・最初の element の読み替えまで今の道に乗る。
- **欠けている芯は `-fast` の形**: D2D の `BlendImage`（Blend 効果と同じ式）の合成の後の α は `FA·(1−BA)+BA` で、ベースの外形を保たない。wintf にもベースの α を保つブレンドの口は無い。D2D の組み込みの重ね方・効果を組み合わせて GPU で作る道が 2 つ（まとめの節の `SOURCE_ATOP` で閉じる形・wintf の中でベースを写して効果で組む形）と、自前の効果（pixel shader）の道がある。どの道も正典が式を書かない所の式を 1 つ選ぶことになる（§4.3）。
- **「D2D に無い 3 種」は 2 種の見込み**: D2D の 26 種目 `D2D1_BLEND_MODE_DISSOLVE` は、Photoshop の Dissolve（日本語の UI 名は「ディザ合成」と言われる・公式の日本語名は未確認）にあたり、Microsoft の文書は「画素の場面の座標 XY を種にした決定論の擬似乱数」と書く。`blend-dither`＝`DISSOLVE` なら、自前の効果が要るのは光る 2 種だけになる。光る 2 種は CLIP STUDIO PAINT の公開の説明に式が無く（「半透明の所でも強く効く」とだけ）、SSP の MCP で測る候補。
- **研究の印**: ukadoc の文書 MCP は今回も応答しなかった（逐語の引き直しは未了＝要件の議題 9 のまま）。検体（`vendors/sample_ghost/` の 10 個の `.nar`）に `blend-*`・旧い別名を書いたシェルは 0（実機の確かめは試験用のシェルが要る＝議題 10）。

## 2. 今の作り（調べた事実）

### 2.1 語の表（`crates/areka-emo-compose/src/method.rs`・442 行）

- `ComposeMethod::Blend(BlendMode)`・`BlendMode { kind: BlendKind, fast: bool }`。`BlendKind` は 19 種（`#[non_exhaustive]`）。無いのは `add-glow`・`color-dodge-glow`・`dither`・`linear-burn`・`linear-light`・`pin-light`・`soft-light`・`subtract`・`vivid-light`。
- `parse_blend(canon)`: 旧い別名 2 つを `fast` 付きへ写し、`blend` を剥がして末尾の `fast` を剥がし、残りを種類へ写す。`dither` を足すと `blendditherfast` が `Some(BlendMode{Dither, fast:true})` になる＝要件 1.4 に反する（§4.5）。
- 連結の綴りで衝突は無い（`addglow`・`colordodgeglow`・`linearburn`・`linearlight` などは互いに別の文字列。`-fast` を剥がした後に別の種類の綴りと重なる語も無い）。
- `is_implemented()` は 7 つの意味だけ真。`is_implemented_name(name)` は `DRAWABLE_WORDS`（9 綴り）を `same_canonical` で比べる（確保しない・合成のたびに引かれる）。`is_known_name` は `known_method(&canonical_method_name(name))`。
- テスト: `blend_kind_is_fully_enumerated`（19 種の網羅 match）・`seven_meanings_are_implemented`（`Blend(Multiply)` が描けないことを確かめる）・`is_implemented_name_matches_from_name`（`blend-add` を含む）・`from_name_absorbs_unknown`（`blend-nonsense`）。
- 古い説明: ファイル頭の「`blend-*` 群と `auto` は口だけを保ち」・`BlendKind` の「19 種」の doc（要件 9.3）。`crates/areka-emo-compose/src/scale.rs` の頭は消えた `blit.rs` を挙げない（brief の「scale.rs の 4 行目」は今の木では当たらない＝今の 4 行目は浮動小数の規約の文）。

### 2.2 読み手の語の表（`crates/areka-parsers/src/shell/element_method_words.rs`・触らない）

- `BLEND_ELEMENT_WORDS`: 27 種 ×（そのまま・`-fast`）＋`blend-dither`＋旧い別名 2＝57 綴り（テストが `27 * 2 + 3` を確かめる）。`blend-dither-fast` は含まない。element定義は綴りの完全一致でこの表を引く（`is_image_element_method`）＝`blend-dither-fast` の element定義の行は画像の element にならず、描けない行の転記に入る。
- pattern定義の比べ方は `canonical_method_name`（空白を落とし小文字・`-`・`_` を除く）と、確保しない `same_canonical`。

### 2.3 「描けるか」の門の呼び手（どれも `method.rs` の答えに従う＝門を広げれば自然に広がる）

| 呼び手 | 使う口 | ブレンドの語が描けるようになったときの動き |
|---|---|---|
| `bind_steps.rs:66` | `is_implemented_name`・`NestWord::of` | 入れ子の面を指す語として段に入る |
| `nesting.rs:196・308` | `is_implemented_name`・`is_implemented` | 入れ子の段を辿る |
| `plan.rs:640・664` | `is_implemented`・`NestWord::of` | コマを命令に積む |
| `plan_always.rs:79` | `is_implemented_name` | `always` の写しに入る |
| `plan_bounds.rs:154` | `is_implemented_name` | 外形の求め方に入る（外形の式は `extent-element-offset` の持ち分・要件 5.5） |
| `plan_cap.rs:86` | `is_implemented` | 画素の上限の数えに入る |
| `plan_issues.rs:75–77` | `is_implemented_name`・`is_known_name` | 描けない pattern の記録から外れる |
| `fold.rs:541` | `from_name` | element定義の行を `ComposeMethod` へ |
| emo-present `shell_target.rs:468` | `is_implemented_name` | 読み込みの入口の 1 行 1 件の `warn!` から外れる（触らない約束のまま自然に減る） |

### 2.4 計画と節の写し

- `draw_plan.rs`: `Mix` は `SourceOver`・`SourceAtop`・`DestinationOver`・`Copy`・`DestinationIn` の 5 つ（`Copy`・`Eq`）。`mix_of` は `Blend` を `None` へ（`_ => None`）。テスト `blend_spellings_stay_undrawable`（`BLEND_ELEMENT_WORDS` 全部が描けない）・`mix_exists_exactly_when_drawable`（`blend-add`）。
- `plan_mix.rs`: 層の最初の描く項は `mix = SourceOver` に読み替える（要件 5.4 の形が既に在る）。入れ子の面は `NestWord::of` が「描けない語は `SourceOver` で平らに」（要件 5.3 が替える所）。`Mix` が `SourceOver` でない語で指された入れ子は `GroupBegin{mix}` のまとめになり、中は透明から始まる 1 枚（`not_over` の判定は `mix != SourceOver`）＝ブレンドの腕を足せば「入れ子の面を 1 枚の絵としてブレンド」になる。
- emo-present `draw_nodes.rs`（343 行）: `mix_mode_of(Mix) -> D2D1_COMPOSITE_MODE` の 1 か所。絵の葉は `VisualDrawContent::new_ex(…, mix_mode_of(mix))`、まとめは `VisualGroup { mix: MixMode::Composite(mix_mode_of(mix)) }`。ブレンドには `new_blend` と `MixMode::Blend` へ写す分けが要る。`shape()`・`update()` は `mix` の値の違いを中身の差し替えで扱う（形は変わらない）。
- 画素の檻: `crates/areka-emo-present/src/draw_methods_warp_tests.rs`（`offscreen.rs` から宣言・WARP の画面の外の描き手・乗算済み ±1）。ウェーブの約束で、この spec の新しい WARP のテストのファイルは `draw_nodes.rs` から宣言する。

### 2.5 wintf の口（`crates/wintf/src/ecs/graphics/visual/`）

- `MixMode { Composite(D2D1_COMPOSITE_MODE), Blend(D2D1_BLEND_MODE) }`（`draw_content.rs`）。「重ね方とブレンドを同時には持てない」。`VisualGroup { mix: MixMode }`（`group.rs`）。
- `draw/emit.rs`: `draw_method` が範囲（重ね方 0〜12・ブレンド 0〜25）と `ID2D1DeviceContext6` の有無で描き方を決め、`BlendImage(image, mode, None, None, interpolation)` で描く。DC6 が無いときと範囲の外は種類ごとにプロセスで 1 度 `error!` を残して `SOURCE_OVER`（要件 6.4 の今の形・`-fast` を知らない）。
- まとめ（`draw_group`）: `SOURCE_OVER` で整数の平行移動なら層（`PushLayer`）、ほかは作業用の絵（`group_bitmap`・同じ装置の別の DC・透明から）に描いて `draw_image(…, group.mix, …)`＝**まとめの mix に `Blend` を置けば作業用の絵を `BlendImage` で重ねる**。中の DC も DC6 へ cast してブレンドを描ける。
- テスト: `emit_blend_tests.rs` の `all_26_blends_match_the_formulas_and_keep_outside`（26 種を Blend 効果の文書の式で手計算した見本と ±1・絵の外を変えない）。`composite_damage_tests.rs` に `MixMode::Blend(MULTIPLY)` の件の範囲だけの描き直し。`diff.rs` の `hash_mix` と `unbounded(mix)`・`group_entry` がまとめも範囲だけの描き直しに乗せる。
- `MixMode` を見る所（腕を足すなら全部が対象）: `draw/{builder,command,diff,emit}.rs`・`promotion_shape.rs`・`world_visual.rs`（既定の mix かで上げ下げを決める）・emo-present の `mount.rs`（既定だけを使う・`balloon-text-visual-tree` の持ち分なので触らない）。

### 2.6 束縛（`windows` 0.62.2・ワークスペースの features）

- 使える: `D2D1_BLEND_MODE` の 26 定数（`MULTIPLY`=0 … `DIVISION`=25・`DISSOLVE`=4 を含む）、`CLSID_D2D1Blend`（`D2D1_BLEND_PROP_MODE`）・`CLSID_D2D1Composite`・`CLSID_D2D1ArithmeticComposite`・`CLSID_D2D1AlphaMask`・`CLSID_D2D1Opacity`、自前の効果の口（`ID2D1EffectImpl`・`ID2D1DrawTransform`・`ID2D1EffectContext::LoadPixelShader`・`ID2D1Factory1::RegisterEffectFromString`）。どれも `Win32_Graphics_Direct2D`（`Direct2D_Common` から入る）の中。
- 無い: HLSL を組む口（`Win32_Graphics_Direct3D_Fxc`＝`D3DCompile`）は features に無い（crate の中には在る）。リポジトリに `.hlsl`・`.cso`・`build.rs` の shader の組み立ては 0。wintf に自前の効果の前例は 0。
- Blend 効果（`CLSID_D2D1Blend`）の最小の OS は Windows 8（Platform Update）。`BlendImage`（DC6）は Windows 10 1903。steering `tech.md` の対象は 1903 以降。

### 2.7 ブレンドの語を「描けない語の例」に使っている今のテスト（要件 8.5）

| ファイル | 所 | 今の確かめ |
|---|---|---|
| `areka-emo-compose/src/method.rs` | `seven_meanings_are_implemented`・`blend_kind_is_fully_enumerated` | `Blend` は描けない・19 種 |
| `areka-emo-compose/src/draw_plan.rs` | `blend_spellings_stay_undrawable`・`mix_exists_exactly_when_drawable` | 57 綴りが `None` |
| `areka-emo-compose/src/draw_plan_tests.rs:140–` | `BLEND_ELEMENT_WORDS[0]` の element は計画の項にしない | 描けない語の例 |
| `areka-emo-compose/src/log_firing_tests.rs:197–221` | `Blend(Multiply)` の命令は DEBUG を出して計画に入れない | 描けない語の例（`extent-element-offset` は触らない約束） |
| `areka-emo-compose/src/plan_issues_tests.rs:250–` | `blend-multiply` の面を何度組んでも warn が出ない | 描けない語の例 |
| `areka-emo-compose/src/fold_method_tests.rs:68` | `blend-multiply` → `Blend(Multiply)` | 写しだけ（描けるかに依らない・直さなくてよい見込み） |
| `areka-emo-present/src/shell_target_element_base_tests.rs:380–404` | `blend-multiply` の行は 1 行 1 件の `warn!` | 期待が「warn 0」へ反転する |
| `areka-seriko/src/table.rs:853` 付近 | `frames[2]`（`blend-multiply`）は `!is_implemented()` | 期待 1 か所 |
| `areka-parsers/src/shell/{element_method_words,decode_element_method}_tests.rs` | 読み手の表 | 触らない（描けるかを確かめていない） |

### 2.8 検体・試験のシェル

- `vendors/sample_ghost/` の `.nar` 10 個（claudia・dot_sakura・emily4・emo2 ほか）の `shell` の `surfaces*.txt`・`descript.txt` を zip のまま引いた: `blend-*`・`overlaymultiply`・`overlayscreen` は **0 件**。
- リポジトリの試験の資材（`.txt`）にも 0 件（当たるのは spec の文書・網羅台帳・`assets/windows-ui-kit/*.svg` の CSS の `mix-blend-mode` だけ）。

### 2.9 台帳・文書

- `doc/ukadoc-coverage/ledger/assets.toml`: `blend-*` 55 行は `status = "vocabulary-only"`、旧い別名 2 行は `alias_of`。文中に外れた `plan::flatten_surface`・`blit::execute`・「`overlay` だけを実装済み」の名指しが残る（要件 9.1）。`briefing-assets.md`・`report/assets.md` は生成物の見込み（生成器があるなら手で直さない）。
- `doc/COMPAT_ARCHITECTURE.md` §8「沈黙ルール対応表」（項目・裁量・根拠・出典 spec の 4 欄）。ウェーブの約束で C29 の 4 本が別々の行だけを足す。

## 3. 要件 → 今の資産の対応（印: Missing／Unknown／Constraint）

| 要件 | 今の資産 | ギャップ |
|---|---|---|
| 1.1 種類 28 | `BlendKind` 19 | **Missing**: 9 種と網羅 match の更新 |
| 1.2・1.3 57 綴りを解く | `parse_blend`・旧い別名 | **Missing**: 9 種の綴り。別名は在る |
| 1.4 `blend-dither-fast` を読まない | element定義は読み手の表が既に外す | **Missing**: pattern定義の側（`parse_blend` で `Dither`+`fast` を弾く）。**Constraint**: `is_known_name` の答えを変えない |
| 1.5 種類の無い `blend*` | `parse_blend` が `None` | 在る（テストを足すだけ） |
| 1.6 比べ方を保つ | `canonical_method_name`・`same_canonical` | 在る |
| 2.1–2.6 `-fast` でない 25 種 | wintf `MixMode::Blend`・`BlendImage`・26 種の見本 | **Missing**: 計画の `Mix` のブレンドの腕・`mix_mode_of` の `MixMode` 返し・`new_blend` の分け。式（W3C と同じ形）は D2D が持つ |
| 2.2・2.4・2.5 透明・半透明のベース | D2D の式 `O=f·FA·BA+F·FA(1−BA)+B·BA(1−FA)`・`OA=FA(1−BA)+BA` | 仮定 3 と一致。**Unknown**: SSP の画素が同じか（§9） |
| 3.1–3.5 `-fast` の 27 | `Mix::SourceAtop`（`overlay-fast`）・まとめの節 | **Missing**: ベースの α を保つブレンドの口（§4.3・§5）。**Unknown**: 半透明のベースの式 |
| 4.1–4.5 D2D に無い種類 | `DISSOLVE`（組み込み） | **Unknown**: `blend-dither`＝`DISSOLVE` か。**Missing**: 光る 2 種の式と描き方（組み込みの重ね方で足りるか・自前の効果か） |
| 4.4 描かない代案 | 今の門と `warn!` | 在る（門の表から外すだけ） |
| 5.1・5.2 element定義・コマ・着せ替え | 計画の 1 本の道 | 腕を足せば乗る |
| 5.3 入れ子の面 | `NestWord::of`・`GroupBegin{mix}`・wintf のまとめの `Blend` | **Missing**: `mix_of` が `Blend` を返すこと（`NestWord::of` の「描けない語は平らに」の枝は `auto`・未知の語だけになる） |
| 5.4 最初の element | `push_items` の `first` で `SourceOver` | 在る（`-fast` の口を新しく足すなら、その口にも同じ読み替えが要る） |
| 5.5 外形 | `plan_bounds.rs`・`plan_extent.rs` | **Constraint**: 外形の式に触らない（`extent-element-offset`） |
| 5.6 今のシェルの画素 | 既存の WARP の檻 | 在る |
| 6.1–6.3 記録 | `shell_target.rs` の `warn!`・`plan_issues` | 門を広げれば自然に減る。**Constraint**: `shell_target.rs` に触らない |
| 6.4 1903 より前 | wintf の `BlendUnavailable` → `SOURCE_OVER` | **Missing**: `-fast` を `overlay-fast` 相当へ落とす所（どこに置くかは道で変わる・§4.6） |
| 6.5 出し直さない | `report_once`・計画の `debug!` | 在る |
| 7.1–7.3 透過・当たり・`dump_surface` | 画面と同じ合成の答えを読む（完了 `draw-methods-canon`） | 在る（新しい口も同じ描画の木に乗れば自然に従う） |
| 7.4 範囲だけの描き直し | wintf `diff.rs`（`hash_mix`・`unbounded`・`group_entry`） | `Blend` は在る。**Missing**: 新しい腕を足すならその扱い。**Unknown**: `DISSOLVE` の擬似乱数が範囲だけの描き直しで同じ画素か |
| 7.5 0 フレーム | 同じ描画の木 | 在る |
| 8.1–8.6 テスト | WARP の檻・26 種の見本 | **Missing**: 語ごとの見本（28＋27）・`-fast` の見本・入れ子・最初の element |
| 9.1–9.3 台帳・§8・説明 | 57 行・§8 の表 | **Missing**: 書き直し |
| 9.4 実機 | 検体に 0 件 | **Missing**: 試験用のシェル（`target\` の下） |

## 4. 発見（要件の仮定に効くもの）

### 4.1 ukadoc の種類と D2D の対応（25＋1）

| ukadoc | D2D | ukadoc | D2D |
|---|---|---|---|
| `add` | `LINEAR_DODGE`(10) | `hue` | `HUE`(20) |
| `color` | `COLOR`(22) | `lighten` | `LIGHTEN`(3) |
| `color-burn` | `COLOR_BURN`(5) | `lighter-color` | `LIGHTER_COLOR`(8) |
| `color-dodge` | `COLOR_DODGE`(9) | `linear-burn` | `LINEAR_BURN`(6) |
| `darken` | `DARKEN`(2) | `linear-light` | `LINEAR_LIGHT`(15) |
| `darker-color` | `DARKER_COLOR`(7) | `luminosity` | `LUMINOSITY`(23) |
| `difference` | `DIFFERENCE`(18) | `multiply` | `MULTIPLY`(0) |
| `divide` | `DIVISION`(25) | `overlay` | `OVERLAY`(11) |
| `exclusion` | `EXCLUSION`(19) | `pin-light` | `PIN_LIGHT`(16) |
| `hard-light` | `HARD_LIGHT`(13) | `saturation` | `SATURATION`(21) |
| `hard-mix` | `HARD_MIX`(17) | `screen` | `SCREEN`(1) |
| `soft-light` | `SOFT_LIGHT`(12)（W3C の D(B) の形） | `subtract` | `SUBTRACT`(24)（B−F） |
| `vivid-light` | `VIVID_LIGHT`(14) | **`dither`** | **`DISSOLVE`(4)？**（§4.2） |
| `add-glow` | 無し | `color-dodge-glow` | 無し |

- D2D の式は W3C Compositing and Blending の形で、Photoshop と同じ名の合成の式（`subtract`＝ベース−新規・`divide`＝ベース÷新規）に当たる。wintf の 26 種の見本はこの式で手計算してある＝要件の仮定 2 の「D2D の定義を出どころにする」は、今の wintf の檻と同じ出どころになる。
- `soft-light` は Photoshop と W3C で式が違う（W3C は Pegtop 系の D(B)）。仮定 2 の出どころを D2D にするなら W3C の形を採ることになる。SSP の画素と目に見えて違うかは測る候補。

### 4.2 `blend-dither` と `DISSOLVE`

- Photoshop の Dissolve は、日本語の UI で「ディザ合成」と呼ばれる（非公式の資料で確認・Adobe の公式の日本語名は未確認）。ukadoc の「ディザ合成で重ねる」が「Photoshop の Dissolve にあたる」なら、D2D の `DISSOLVE` が当たる。brief の「D2D の Dissolve とは別物の見込み」は根拠が書かれていない。
- Microsoft の Blend 効果の文書は `DISSOLVE` を「今の画素の場面の座標 XY を種にした決定論の擬似乱数 rand(XY)」で書く＝同じ入力・同じ座標なら毎回同じ画素（要件 4.3 の「フレームごとに揺れない」に合う）。
- 研究の印: ⑴ 「場面の座標」が描き先の物理の画素か、作業用の絵（まとめ）の局所か＝入れ子の面かどうかで模様がずれる。⑵ 範囲だけの描き直し（クリップした再描画）で全部の描き直しとバイトで一致するか（要件 7.4）。⑶ WARP と実 GPU で擬似乱数が同じか（檻は WARP で固めるので、実機は見え方の確かめになる）。⑷ 拡大（DPI の k）や element ごとの行列の変換の後で、模様が絵に付くか画面に付くか。⑸ SSP の `blend-dither` の画素が Dissolve の形（不透明度で 2 値に振り分けて重ねる）か。
- `DISSOLVE` が当たれば、仮定 4 の「D2D に無い 3 種」は光る 2 種だけになる（議題）。

### 4.3 `-fast` の式の候補（正典は「`overlay-fast` と同じで外形は変わらず、上書きの代わりにその合成」）

記号: ベース D（乗算済みの色 Cd・α αd・straight の色 cd）、新規 S（Cs・αs・cs）、種類の式 B＝f(cs, cd)。`overlay-fast`＝`SOURCE_ATOP`: Co＝Cs·αd＋Cd·(1−αs)、αo＝αd。

- **候補 F1（上書きを種類の合成へ置き換える）**: Co＝αs·αd·B＋(1−αs)·Cd、αo＝αd。`overlay-fast` の式の「Cs（上書きの色）」を「αs·B」に替えた形。
- **候補 F2（W3C の source-atop ＋ブレンド）**: W3C Compositing の一般式（Cs' ＝(1−αb)·cs＋αb·B を Porter-Duff の source-atop で重ねる）。Co＝αs·αd·(1−αd)·cs＋αs·αd²·B＋(1−αs)·Cd、αo＝αd。
- 2 つはベースが不透明（αd＝1）と全透明（αd＝0）で一致し、要件 3.1〜3.5 のどれも満たす。違いはベースが半透明の所だけ（F2 は新規レイヤの色が αd·(1−αd) の分だけ混ざる）。どちらを採るかは正典が黙る所＝SSP の MCP で測る候補（§9）。
- **GPU での作り方（どちらも組み込みの D2D で作れる）**:
  - F2 は「透明から始まるまとめの中に、ベースと同じ絵を描き、その上に S を `BlendImage` で描き、まとめを `SOURCE_ATOP` で閉じる」とちょうど同じ式になる（まとめの中＝ふつうのブレンド N、N を D の上へ atop すると F2）。wintf を触らずに今の `VisualGroup` の組み合わせで描ける。代わりに「ベースと同じ絵」をまとめの中に置き直す必要がある（§5 道 A）。
  - F1 は N − (S out D)（Porter-Duff の source-out の分を引く）と書け、`CLSID_D2D1Blend`・`CLSID_D2D1Composite`（`SOURCE_OUT`）・`CLSID_D2D1ArithmeticComposite`（係数 0,1,−1,0）の組で作れる。ただしベースを効果の入力の絵として持つ必要がある（描き先の画素の写し）（§5 道 B）。
  - 自前の効果（pixel shader）ならどちらの式も 1 回で描ける（§5 道 B'）。

### 4.4 光る 2 種（CLIP STUDIO PAINT の「加算（発光）」「覆い焼き（発光）」）

- CLIP STUDIO PAINT の公式の解説（tips の合成モードの記事）は式を載せず、「加算（発光）は半透明の所でも強く効く」「覆い焼き（発光）は不透明度 100% では覆い焼きと同じで、半透明では覆い焼きより強く効く」とだけ書く。同じ所は Photoshop の「覆い焼き（リニア）- 加算」を CLIP STUDIO PAINT の「加算（発光）」に当てている。
- 仮説（未検証）: 発光の 2 種は、新規レイヤの色を不透明度で薄めてから合成する（乗算済みの色のまま足す）形。加算（発光）なら Co＝Cd＋Cs（乗算済みの和・α は `SOURCE_OVER` と同じか和を 1 で切る）で、D2D の重ね方 `D2D1_COMPOSITE_MODE_PLUS`（組み込み・wintf の `MixMode::Composite` で既に描ける）が当たりうる。覆い焼き（発光）には組み込みの当たりが無く、自前の効果が要る見込み。
- どちらも出どころの式が公開されていない＝SSP の MCP で測るか、CLIP STUDIO PAINT の画素を見本にする（どちらも要件の段では未了）。`-fast` 付きの形（§4.3）とも組み合わせが要る。

### 4.5 `blend-dither-fast` と `is_known_name`

- element定義: 読み手の表に無いので、画像の element にならず描けない行として記録される（今のまま）。
- pattern定義: `parse_blend` に `dither` を足すと `blendditherfast` が解けてしまう。`kind == Dither && fast` を `None` にする 1 行が要る（要件 1.4・テスト 8.3）。`is_implemented_name` を `BLEND_ELEMENT_WORDS` と `same_canonical` で答えるなら、門の側は自然に外れる（ただし描けない 2 種を残す決めなら、門の表はその 2 種を除いた綴りになる）。
- `plan_issues.rs:75–77` は「描けない語」と「8 語でも登録簿にも無い語」を数える。`is_known_name` が `blend-dither-fast` を偽のまま保てば、記録の答えは今と同じ。

### 4.6 1903 より前の Windows（要件 6.4）

- 今の wintf は `Blend` を `SOURCE_OVER` へ落とす（`-fast` を知らない）。
- 道 A（F2 のまとめの形）では、まとめの中の `BlendImage` が `SOURCE_OVER` に落ち、まとめを `SOURCE_ATOP` で閉じるので、答えは `overlay-fast` とちょうど同じになる（要件 6.4 の形が自然に出る）。
- 道 B（wintf に口を足す）では、新しい口の落とし先を wintf の中で `SOURCE_ATOP` にする（`error!` は今と同じく種類ごとに 1 度）。Blend 効果（`CLSID_D2D1Blend`）は Windows 8 から在るので、効果の組で描く道なら 1903 より前でもブレンドを描ける（落とす必要が無くなる）。steering の対象は 1903 以降なので、どちらでも要件の答えは変わらない。

### 4.7 入れ子の面・最初の element（仮定 7・8）

- 入れ子: `mix_of` が `Blend` を返せば、`plan_mix.rs` の `NestWord::Mix(mix)` が `SourceOver` でないのでまとめになり、wintf の `draw_group` が作業用の絵を `BlendImage` で重ねる＝「入れ子の面の合成の答えを 1 枚の絵としてブレンド」（要件 5.3）が既存の道で出る。`-fast` の入れ子は §5 の道に従う（道 A なら入れ子のまとめをさらに atop のまとめで包む）。
- 最初の element: `push_items` の `first` の読み替えが `mix` を `SourceOver` にする＝要件 5.4 の形が既に在る。`-fast` の口を別の項の種類で足す道では、その項にも同じ読み替えが要る。

### 4.8 ukadoc の引き直し

- ukadoc の文書 MCP（`search_docs`）は今回も 3 回とも応答しなかった。網羅台帳の `catalog.toml` は見出し・版・URL だけで本文を持たない。逐語の引き直し（`-fast` の項・`blend-dither` の項・光る 2 種の項・pattern定義で使えるかの記述）は要件の討議の前に再び試す（要件の議題 9）。

## 5. 実装の道（候補）

### 道 A: 今の部品を広げる（wintf に触らない）

- 語の表: `BlendKind` を 28 種へ・`parse_blend` に `dither`+`fast` を弾く行・`is_implemented_name` を `DRAWABLE_WORDS` ＋ `BLEND_ELEMENT_WORDS` の `same_canonical` で。
- 計画: `Mix` に `Blend(BlendKind)` の腕（`-fast` でない 25 種）。`mix_mode_of` を `MixMode` 返しにして、絵の葉は `new_blend`、まとめは `MixMode::Blend`。
- `-fast`: 計画が「`SOURCE_ATOP` で閉じるまとめ」を開き、中に同じ層のそれまでの項を描き直してから S を `Blend` で置く（式は F2）。
- 光る 2 種: 加算（発光）を `PLUS` で描けるかを測ってから。覆い焼き（発光）は描けない語に残すか、道 B' が要る。`dither` は `DISSOLVE`。
- ✅ wintf に触らない（C29 の約束の範囲が狭い）。1903 より前の落とし先が自然に `overlay-fast` になる。項は各々の変換で描き直すので、element ごとの行列の変換が入っても式は崩れない。
- ❌ `-fast` の項ごとに、それまでの層の項を描画の木に写し直す（節の数が層の項の数に比例して増え、`-fast` が続けば積み重なる）。計画の項の列が「その時点のベース」を複写する形になり、計画の段がベースの作り方を知る。F1 は選べない（式が F2 に縛られる）。範囲だけの描き直しの範囲が、まとめの外接矩形まで広がる。

### 道 B: wintf に「ベースの α を保つブレンド」の口を足す（組み込みの効果）

- `MixMode` に腕を 1 本足す（例: ブレンドの種類と「ベースの α を保つ」の印）。`emit.rs` の中で、描き先の S の外接矩形の画素を作業用の絵へ写し（`CopyFromBitmap`・GPU の写し）、`CLSID_D2D1Blend` ほかの組み込みの効果で F1 か F2 を組み、描き先へ `SOURCE_COPY`（S の範囲で切り抜く）で戻す。
- 計画は `Mix::Blend { kind, keep_base_alpha }` の腕を足すだけで、項の数は増えない。光る 2 種と `dither` も同じ口の中で振り分けられる（`PLUS`・`DISSOLVE`）。
- ✅ 1 項 1 節のまま。式を F1 と F2 から選べる。項ごとの変換に依らない（描き先は物理の画素で写し、S は今の変換のまま効果へ入れる）。Blend 効果は Windows 8 から在る。
- ❌ wintf の `MixMode` を見る全部（`builder`・`command`・`diff` の `hash_mix`・`unbounded`・`emit`・`promotion_shape`・`world_visual`）と wintf の檻を広げる。描き先の画素を写す所の制約が研究の項目になる: ⑴ `BeginDraw` の中で描き先の絵から写せるか（溜まった命令の flush）、⑵ `PushLayer` の中（`SOURCE_OVER` の整数の平行移動のまとめ・不透明度の層）では層の中身が描き先の絵にまだ無い＝その形のときは作業用の絵へ落とす規則が要る、⑶ 描き先が常に wintf の持つ絵（描画面ごとの入れ物・まとめの作業用の絵・ID の描き先）か。

### 道 B': wintf に自前の効果（pixel shader）を足す

- 道 B の口の中身を、2 入力（ベースの写し・新規レイヤ）の自前の効果 1 つにする。28 種の式（D2D の式に合わせるか、F1/F2 の `-fast`・光る 2 種・`dither` を含めて自前の式）を shader で持つ。
- ✅ D2D に無い種類も同じ口で GPU で描ける。式の出どころを 1 か所で §8 に書ける。
- ❌ wintf に前例が無い（効果の登録・XML の性質の記述・`ID2D1DrawTransform`・入力の矩形の写し）。HLSL を組む道が要る: `Win32_Graphics_Direct3D_Fxc` を features に足して `D3DCompile`（`d3dcompiler_47.dll` は Windows 10 に在る）か、組んだバイト列をリポジトリに置くか（SDK の `d2d1effecthelpers.hlsli` を使わない書き方も要る）。WARP で自前の shader が同じ画素を出すかの確かめが要る。brief のとおり設計の段は Fable の候補。

### 道 C: 混ぜる

- `-fast` でない 25 種と `dither`（＝`DISSOLVE` なら）は道 A の「腕を 1 本足す」だけで既存の `BlendImage` に乗せる。
- `-fast` の 27 と光る 2 種だけを、道 B（組み込みの効果の組）か道 B'（自前の効果）の新しい口で描く。
- ✅ D2D の `BlendImage` の式（wintf の 26 種の見本）をそのまま使い、新しい口は「ベースの α を保つ」と「D2D に無い種類」の 2 つの役目に絞れる。
- ❌ ブレンドの描き方が 2 か所（`BlendImage` と新しい口）に分かれ、`-fast` と `-fast` でない語で式の出どころが別の実装になる（同じ式を保つテストが要る）。

### 比べ（設計の必然の観点）

| 観点 | 道 A | 道 B | 道 B' | 道 C |
|---|---|---|---|---|
| 1 項 1 節 | いいえ（ベースを写し直す） | はい | はい | はい |
| `-fast` の式 | F2 だけ | F1/F2 | F1/F2 | F1/F2 |
| 光る 2 種 | `PLUS` が当たれば加算だけ | `PLUS` が当たれば加算だけ・覆い焼きは無理 | どちらも描ける | 口次第 |
| element ごとの行列の変換 | 崩れない | 崩れない（物理の画素で写す） | 崩れない | 崩れない |
| wintf を触る | いいえ | はい（`MixMode` の全部） | はい（＋効果の登録・shader） | はい |
| 研究の項目 | 範囲の広がり・節の数 | 描き先の写し・層の中 | ＋shader の組み立て・WARP | B/B' と同じ |

## 6. 設計の判断の材料（要件の討議へ渡す議題）

1. **`blend-dither` を D2D の `DISSOLVE` で描くか**（仮定 4 の改め）: 「ディザ合成」＝Photoshop の Dissolve で、`DISSOLVE` は場面の座標を種にした決定論の擬似乱数。採れば「D2D に無い種類」は光る 2 種だけになる。採るなら、場面の座標の取り方（入れ子・拡大・範囲だけの描き直し）を研究の項目にし、SSP の画素と見比べるか。
2. **`-fast` の式（F1 か F2 か）**: 半透明のベースの所だけ違う。正典は黙る＝SSP の MCP で測ってから決めるか、出どころ（F1＝「上書きを置き換える」の字面・F2＝W3C の一般式）で決めるか。§8 に採った式と出どころを書く。
3. **`-fast` をどの段で作るか**: 道 A（計画がベースを写し直してまとめを atop で閉じる・wintf に触らない・式は F2 に縛られる）か、道 B／B'／C（wintf に「ベースの α を保つブレンド」の口を足す・1 項 1 節）か。後者なら `MixMode` の腕の形（ブレンドに「ベースの α を保つ」の印を持たせるか、別の腕か）。
4. **光る 2 種の式と描き方**: 加算（発光）を `PLUS`（乗算済みの和）で描くか、覆い焼き（発光）は自前の効果か、描かずに未対応で残すか（要件 4.4 の代案）。どちらも出どころの式が公開されていない＝SSP の MCP で測るか、CLIP STUDIO PAINT の画素を見本にするか。自前の効果を作るなら設計の段は Fable。
5. **自前の効果を作るときの shader の組み立て**: `Win32_Graphics_Direct3D_Fxc` を足して起動のときに組むか、組んだバイト列を置くか（どちらも外部クレートのフォーク・`[patch]` は要らない）。議題 4 で自前の効果を採らなければ不要。
6. **`-fast` でない語の透明・半透明のベース（仮定 3）**: D2D の式は仮定 3 とちょうど一致する（ベース透明＝`overlay` と同じ・α は `overlay` と同じ）。SSP の画素が違うか（たとえばベースの透明な所に何も載らない）を測るか。
7. **式の出どころ（仮定 2）**: 25 種を D2D の Blend 効果の文書（W3C の形）とする場合、`soft-light` は Photoshop と W3C で式が違う。D2D のまま採るか、SSP で測って違えば §8 に書くか。
8. **1903 より前の `-fast`（仮定 6）**: 道 A なら自然に `overlay-fast` になる。道 B なら wintf の落とし先を `SOURCE_ATOP` にする（効果の組なら落とす必要がそもそも無い）。要件 6.4 の文を道に合わせて直すか。
9. **ukadoc の逐語の引き直し（議題 9）**: 文書 MCP が応答しない。討議の前に再び試すか、Web の頁（移転先）を探すか、要約のまま進めるか。
10. **実機の確かめのシェル（議題 10）**: 検体に `blend-*` は 0 件と確かめた。試験用のシェルを `target\` の下に作る形で足りるか、SSP の MCP で同じシェルを撮って見比べるか。

### 6.1 設計の段へ回す事項（要件の討議では決めない）

§6 の議題 3・5・8 と §8 の研究の項目は「どう作るか」なので、要件の討議の議題にせず `/kiro-design` で決める。

2026-11-28 の討議で開発者が原則を足した: ⑴ D2D の合成の規則（重ね方 13 種・ブレンド 26 種）は ukadoc に無くても全部載せる、D2D に無い ukadoc 独自の合成（光る 2 種）は別の spec に分ける、⑵ 自前の効果は今回は作らないが、後で足せる余地を残す（道 B' は今回は採らないが、その腕を後で足せる形にする）、⑶ 正規の名は `d2d-<D2D の列挙値の名>`、ukadoc の語は別名。これを受けて:

- B1 `-atop`（`-fast`）の語をどの段で作るか（道 A＝計画でまとめを `SOURCE_ATOP` で閉じる／道 B・C＝wintf に「D2D のブレンドを `SOURCE_ATOP` で閉じる」口を足す）と、`MixMode` に足す腕の形。式は F2（D2D のブレンド＋`SOURCE_ATOP`）。要件は「wintf に口を足すことを含む」を範囲に保つ（約束で wintf を直すのは C29 でこの仕様だけ）。
- B2 正規の名を型（`BlendKind` の名・`ComposeMethod` の表示）と記録にどう出すか、別名から正規の名へ写す表を 1 か所に置く所。計画の `Mix` を D2D の重ね方 13 種まで広げる形（今は 5 つ。wintf の `MixMode::Composite` は 0〜12 を既に描く＝`emit.rs` の `draw_method`）と、`replace` の「`SOURCE_COPY` を範囲で切る」（`plan_mix.rs` の `range`）を `BOUNDED_SOURCE_COPY` と同じ答えとして扱う形。
- B5 自前の効果の腕を後で足せる余地の形（`Mix` と `MixMode` に、組み込みの規則でない合成を足すときに今の腕と別名の表を作り直さずに済む形）。
- B3 ブレンドを描く口を持たない Windows での落とし先を置く所（要件 6.4 の振る舞いは道に依らず同じ）。
- B4 研究の項目 R1・R2・R5・R7（`DISSOLVE` の座標・描き先の画素の写し・道 A の範囲・`MixMode` を見る所の全部）。R3（F1 の効果の組）・R4（自前の効果）・R6（光る 2 種の式）は原則で外れた。

## 7. 規模と危うさ

- **規模: L**（1〜2 週）。語の表・門・計画の腕・節の写しは今の型の上で小さく済むが、`-fast` の口（どの道でも新しい形）・光る 2 種・語ごとの WARP の見本（28＋27＋入れ子＋最初の element）・台帳の 57 行・§8 が重なる。道 B' を採れば wintf に前例の無い自前の効果が入る分が増える。
- **危うさ: 中〜高**。`-fast` でない 25 種は既存の `BlendImage` と 26 種の見本に乗るので低い。`-fast` は描き先の画素の写し（層の中・flush）か節の写し直しかのどちらかで新しい形になる（中）。光る 2 種は出どころの式が無く、自前の shader を作るなら wintf に前例が無い（高）。`DISSOLVE` の擬似乱数の座標の取り方は範囲だけの描き直しのバイトの一致に響きうる（中）。

## 8. 設計へ持ち越す研究の項目

- R1 `DISSOLVE` の「場面の座標」: 物理の画素か局所か、まとめの作業用の絵の中で模様がずれるか、範囲だけの描き直しでバイトが一致するか、WARP と実 GPU で同じか。
- R2 描き先の画素の写し（道 B）: `BeginDraw` の中で描き先の絵から `CopyFromBitmap` できるか（flush の要否）、`PushLayer`（不透明度の層・整数の平行移動のまとめ）の中での扱い、描き先が常に wintf の持つ絵か。
- R3 組み込みの効果の組（F1＝Blend＋Composite(SOURCE_OUT)＋ArithmeticComposite）が WARP で ±1 に入るか（中間の値の切り詰め＝`ArithmeticComposite` の clamp の性質）。
- R4 自前の効果（採るなら）: 効果の登録（`RegisterEffectFromString`）・2 入力の `ID2D1DrawTransform`・入力の矩形の写し・HLSL の組み立ての道・WARP での画素。
- R5 道 A を採るなら: ベースを写し直すまとめの範囲・節の数・範囲だけの描き直しの範囲の広がり。
- R6 光る 2 種の式（CLIP STUDIO PAINT の画素か SSP の測り）。
- R7 `MixMode` の腕を足すときの wintf の見る所の全部（`builder`・`command`・`diff`・`emit`・`promotion_shape`・`world_visual`）と、emo-present の `mount.rs`（触らない約束）が既定の値しか使わないことの確かめ。

## 9. SSP の MCP で測る候補（ukadoc で読めない所）

- `-fast` の半透明のベース（§4.3 の F1 と F2 の分かれ目）: ベース α 128 の上に `blend-multiply-fast`・`blend-screen-fast` を置いた画素。
- `-fast` でない語の透明・半透明のベース（仮定 3）: ベース透明・α 128 の上の `blend-multiply`。
- `blend-dither` の形: 新規レイヤ α 128 の所が 2 値（全く載らない／不透明に載る）に振り分けられるか、模様が位置で決まり再描画で揺れないか。
- 光る 2 種: 新規レイヤ α 128 の所の `blend-add-glow` と `blend-add`、`blend-color-dodge-glow` と `blend-color-dodge` の差。
- `blend-soft-light` の式（Photoshop と W3C の違いが出る色）。
- 最初の element が `blend-*-fast` のとき（仮定 8）。
- 測る前に、SSP の reload を打つ・画面を握る許可を毎回取る（記憶の決まり）。測りの答えは正典の沈黙の決めとして §8 に「どちらを採ったか」を書く材料で、SSP の癖を写すかは別に決める（完了 `draw-methods-canon` の `interpolate` の例）。

## 10. 次の段

- 要件の討議（`/kiro-requirements-discussion draw-methods-blend`）で §6 の議題を決める。特に議題 1（`dither`＝`DISSOLVE`）・議題 3（`-fast` を作る段）・議題 4（光る 2 種）は、設計のモデル（Fable か）と wintf を触る範囲を決める。
- 討議の後に `/kiro-design draw-methods-blend`。

### 出典（Web）

- Microsoft Learn「Blend effect」（式・`DISSOLVE` の決定論の擬似乱数・最小の OS）: https://learn.microsoft.com/en-us/windows/win32/direct2d/blend
- CLIP STUDIO TIPS「Complete Guide to CLIP STUDIO PAINT Blending Modes [Introduction ~ Add (Glow)]」: https://tips.clip-studio.com/en-us/articles/4162
- Adobe「Blending mode descriptions」（Dissolve）: https://helpx.adobe.com/photoshop/using/blending-modes.html
- 「ディザ合成」の名の非公式の資料: https://img.atwiki.jp/tianlang/attach/118/62/BrendMode001.pdf

## 11. 設計の段（2026-11-28・`/kiro-spec-design -y`）

### 11.1 調べの範囲

- 分け: 既存の描く道の拡張（Extension）＝軽い調べ。D2D の口の事実だけを Microsoft Learn で確かめた（新しい依存は無い）。
- 読んだもの: 要件・本書 §1〜§10・brief・steering（product・tech・structure・roadmap の C29 の行）・完了 `draw-methods-canon` と `wintf-d2d-composite-rules` の設計・コード（emo-compose の `method.rs`・`draw_plan.rs`・`plan_mix.rs`、emo-present の `draw_nodes.rs`・`presenter/timing.rs`、parsers の `element_method_words.rs`、wintf の `draw_content.rs`・`draw/{emit,builder,diff,command}.rs`・`group.rs`・`world_visual.rs`・`promotion_shape.rs`・`composite.rs`）。
- 使った規則: スキル `kiro-spec-design` の `design-principles`・`design-discovery-light`・`design-synthesis`・`design-review-gate`。

### 11.2 確かめた事実

- **`CopyFromBitmap` は描き先から写せる**（R2）: Microsoft Learn「ID2D1Bitmap::CopyFromBitmap」の Remarks は、写す元の絵が今の命令の束に在れば束を先に流すと書く（"Calling this method may cause the current batch to flush if the bitmap is active in the batch."）。形式の変換はしない（同じ形式が要る）。wintf の入れ物・まとめの作業用の絵はどれも B8G8R8A8・α 掛け済みの TARGET の絵で、読み戻しで既に `CopyFromBitmap` を使っている（`composite.rs`）。
- **層の中では描き先の絵に層の中身が無い**（R2）: `PushLayer` の中身は D2D の中の別の面に描かれ、降ろすまで描き先の絵に出ない。wintf が層を積むのは、不透明度の層・図形の切り抜きの層（背景の写しから）・`SOURCE_OVER` で整数の平行移動のまとめの近道の 3 つ。軸に沿う矩形の切り抜き（`PushAxisAlignedClip`）は層ではない（範囲だけの描き直しの切り抜きもこれ）。
- **F2 は「描き先の写しの上で `BlendImage`、それを描き先へ `SOURCE_ATOP`」と式が一致する**: 写しの上の答え N の色 ＝ αs·αd·B＋αs·(1−αd)·cs＋αd·(1−αs)·cd、α ＝ αs＋αd−αs·αd。N を D の上へ source-atop すると、色 ＝ αs·αd²·B＋αs·αd·(1−αd)·cs＋(1−αs)·Cd、α ＝ αd（§4.3 の F2 と同じ）。
- **Blend 効果の文書**: 出力は乗算済みで [0,1] に切る。`DISSOLVE` は「今の画素の場面の座標 XY を種にした決定論の擬似乱数 rand(XY)・[0,1] に偏り無く散る」で定め、式は図。場面の座標が描き先の画素の座標か、効果の区画の座標かは文書に無い（R1 は WARP のテストで確かめる・§11.4）。
- **`MixMode` を見る所**（R7）: `draw/builder.rs` の `hash_draw`（種類と値）・`draw/diff.rs` の `hash_mix` と `unbounded`（`draw_method` 経由）・`draw/emit.rs` の `draw_method`・`draw_image`・`draw_group`。`world_visual.rs`・`promotion_shape.rs`・emo-present の `mount.rs` は `MixMode::default()` と比べるか既定を使うだけ＝腕を足しても直さない。
- **型の使い手**: `ComposeMethod::Overlay` ほかの今の重ね方の語の腕は、本番で `base_image.rs`・`pattern.rs`・`fold.rs`・runtime の `adapter.rs`・seriko の `table.rs`（11 か所）が使う。`BlendMode` の欄 `fast` は emo-present の `presenter/timing.rs` の `hash_frame` が読む。`BlendKind::Add`・`Divide` を名指す所はほかに無い（テストは `Multiply`・`Screen` だけ）。
- 新しい依存・features は要らない（`D2D1_BLEND_MODE` の 26 定数・`D2D1_COMPOSITE_MODE` の 13 定数・`CopyFromBitmap`・`DrawBitmap` は今の `Win32_Graphics_Direct2D` の中）。

### 11.3 道の決め（B1・B3・B5）

- **道 B（wintf に「描き先を読む」描き方を足す）を採る**。比べ（§5 の表に足す）:
  - 道 A（計画がベースの項を写し直してまとめを `SOURCE_ATOP` で閉じる）は、`-source-atop` の項ごとに同じ層のそれまでの項を描画の木に写し直す（節の数が層の項の数に比例し、続けば積み重なる）。計画の段がベースの作り方を知り、1 項 1 節の形が崩れる。自前の効果（光る 2 種）も 2 入力（描き先と新規レイヤ）が要るので、道 A では同じ写し直しをもう一度要る。
  - 道 B は 1 項 1 節のまま、計画は値を 1 つ持つだけ。描き先の写しは物理の画素の格子で取り、新規レイヤは今の世界の行列で描くので、element ごとの行列の変換が入っても式が崩れない。自前の効果は「写す → 混ぜる → 閉じる」の「混ぜる」の段に腕を 1 本足すだけで乗る（5.4 の余地）。
  - 作業の量は比べの根拠にしない。
- **腕の形（B1）**: wintf は `MixMode::BlendAtop(D2D1_BLEND_MODE)`。閉じる重ね方を値に持つ一般の形（`BlendClosed { blend, close }`）は、要件が `SOURCE_ATOP` しか求めないので採らない（設計の討議の議題 2）。計画は `Mix::Blend(BlendMode { kind, source_atop })`。
- **層の中（B1 の付け足り）**: 描き先を読む件を中に持つ層は層を使わず作業用の絵で描く。近道のまとめは今の作業用の絵の道（答えは同じ＝完了 `wintf-d2d-composite-rules` の決め）。不透明度の層と図形の切り抜きの層は、物理の画素の作業用の絵（不透明度は透明から・図形は背景の写しから）に描いてから `DrawBitmap`（不透明度）か同じ図形の層の中の `SOURCE_COPY` で戻す。areka の計画が作るのは近道のまとめだけ（設計の討議の議題 3）。
- **1903 より前（B3）**: wintf の `draw_method` が `BlendAtop` を `BlendUnavailable(SOURCE_ATOP)` にする（`Blend` は `SOURCE_OVER`）。`error!` は今の印を共有してプロセスで 1 度。
- **描き先を読めないとき**: 種類ごとに 1 度 `error!` を残して `SOURCE_ATOP` で描く（1903 より前と同じ見え方）。

### 11.4 研究の項目の答え（B4）

- **R1（`DISSOLVE` の座標）**: 文書は座標の空間を書かない。設計の仮定＝描き先の画素の座標（入れ物の根では入れ物の画素・まとめの中ではまとめの作業用の絵の画素＝入れ子の面の模様は面に付いて動く）。範囲だけの描き直しは同じ描き先の座標で描くので、仮定が正しければバイトで一致する。`composite_read_damage_tests.rs` で確かめ、崩れたら `DISSOLVE` の件も描き先を読む描き方（件の範囲 R の作業用の絵の上で混ぜる＝座標が描く矩形に依らない）へ回す（設計の討議の議題 4）。WARP と実 GPU の擬似乱数の違いは檻の外（実機は見え方の確かめ）。
- **R2（描き先の写し）**: §11.2。`BeginDraw` の中で写してよい（束を流す）。層の中は §11.3 の振り分け。描き先は常に wintf の持つ絵（入れ物・作業用の絵・画面の外の描き手の絵）。
- **R5（道 A の範囲）**: 道 A を採らないので測らない。
- **R7（`MixMode` を見る所）**: §11.2。

### 11.5 語彙と名前の決め（B2）

- 規則の型は D2D の列挙の順と名: `CompositeRule`（13）・`BlendKind`（26・`Add`→`LinearDodge`・`Divide`→`Division` に改め、`Dissolve` ほか 7 種を足す・光る 2 種は入れない）・`BlendMode { kind, source_atop }`。`#[non_exhaustive]` は付けない（D2D の列挙は閉じていて、emo-present の網羅 match が抜けを見つける）。
- 計画の `Mix` は `Composite(CompositeRule)` と `Blend(BlendMode)` の 2 つの腕（5 つの平らな腕から改める）。`Mix::SOURCE_OVER` の定数で今の読み替えの書き方を保つ。`Display` が正規の名を書く。
- 語の意味の `ComposeMethod` は、今の重ね方の語の腕（`Overlay` ほか）の名を保ち、重ね方の正規の名の腕 `Composite(CompositeRule)` を足す。今の腕を正規の名へ付け替えると、描く答えに関わらない seriko・runtime・compose の 6 ファイルに手が届く（ウェーブの約束の外）。要件 1.2 の「型で合成を指すとき」は規則の型と計画の `Mix` で満たす読み（設計の討議の議題 6）。
- 別名の表は `method.rs` の 1 つの静的な表で、綴りを 1 回だけ書き、`from_name`・`is_known_name`・`is_implemented_name` がどれもこの表を引く。`is_implemented` は `mix_of(self).is_some()`（答えの出どころを 1 つに）。
- `replace`: 計画の値を `Composite(BoundedSourceCopy)` とし、節は D2D の `BOUNDED_SOURCE_COPY` で描き、範囲の切り抜きの節も残す（切り抜きの中では `SOURCE_COPY` と同じ答えで、今の画素を変えない・行列の変換が入っても範囲は切り抜きが守る）。WARP で D2D の値を直に描いた答えとの一致を確かめる（設計の討議の議題 5）。

### 11.6 まとめの 3 つの見方（design-synthesis）

- **一般化**: `-source-atop` の組と、後で足す自前の効果は、どちらも「描き先と新規レイヤの 2 入力で混ぜて閉じる」形。wintf の描き先を読む描き方を 1 つ作り、その中の「混ぜる」段だけを差し替えられる形にする（実装は `BlendImage` だけ）。
- **作るか使うか**: 式は D2D の組み込み（Blend の式・Porter-Duff の重ね方）を使う。自前の効果・CPU の合成・新しい依存は作らない／足さない。
- **削ったもの**: 閉じる重ね方の一般の値（`BlendClosed`）・`VisualDrawContent` の新しい作り口（欄が公開なのでそのまま入れる）・`ComposeMethod` の今の腕の付け替え・道 A の測り（R5）。

## 12. 実機の確かめ（2026-11-29・タスク 6・要件 8.1・8.2・8.3・10.4）

### 12.1 走らせ方

- **道具**: `real-machine-run.ps1`（根づくり・起動・撮り・クリック）と `real_machine.py`（試験のシェルを書く・見本と照らす）。どちらもこの spec のフォルダに置く。照らし直しは `real-machine-run.ps1 -Check` で、机は要らない。
- **実行体**: `target\debug\areka.exe`（HEAD `38c69719a` で建てた）と、i686 の `shiori-host32-helper.exe`（PE の Machine が 0x14C）。
- **根**: `target\dmb6\root`。検体 emo2 の写しで、作りは次のとおり。
  - 辞書から `dispatch.pasta`・`hour.pasta` を外した。
  - `boot.lua` は `\0\s[0]\1\s[-1]\e` だけを返し、ほかのイベントには黙る。
  - シェルの写しの `surfaces.txt` に、試験の面 165 個を書き足した。
  - `descript.txt` に `seriko.dpi,192` と、着せ替え `sakura.bindgroup40〜45` の既定を足した。
  - SSP の環境には触れていない。
- **倍率**: 主の画面は 192 dpi。`seriko.dpi,192` で k＝1 にした（記録 `k_shell_ratio=ScaleRatio { num: 1, den: 1 }`）。画面と `dump_surface` を画素どうしで比べられ、`d2d-dissolve` の模様も同じ座標で出るようにするため。
- **環境変数**:
  - `AREKA_ROOT`・`AREKA_PROFILE_DIR` は根の下（記憶は空）。
  - `AREKA_MCP_PORT=47393`、`AREKA_NO_ALERT=1`、`NO_COLOR=1`、`AREKA_APP_SMOKE_EXIT_MS=600000`。`PASTA_DEBUG` は外した。
  - `RUST_LOG=info,areka_emo_present=debug,areka_emo_compose=debug,areka_seriko=debug,wintf::ecs::clickthrough=trace,wintf::ecs::layout::hit_test=trace,wintf::ecs::pointer::nchittest_cache=trace`。
  - 走らせる前に、9276 と 47393 を待ち受ける者は無かった。
- **走らせた回**: 4 回。どれも exit=0。
  - 全部の撮り（`-Run`）が 1 回。撮りと画面と読み込みの記録（12.3・12.4・12.6）はこの回のもの。
    - この回は撮りと画面を撮り終えた後、クリックの 1 点目の後で止まった（カーソルを置き場 (-1208,1825) へ戻せず、`steps.txt` に `driver done ok=False`）。
    - `dumps\`・`screen\`・`current\` の `13000.png` だけは、後の `-Clicks` の回（表の回）が書いたもの。
  - クリックの面だけを出して 4 点を押す回（`-Clicks`）が 2 回。12.5 の表は、下の窓が前面に来ない形で押した回のもの。もう 1 回は下の窓が前面に来る形で、道具の側の取り違えが出た（12.5 の「下の窓の作り」）。
  - OS の当たりの地図を撮る回（`-Probe`）が 1 回。

### 12.2 試験の面

- **ベースと新規レイヤ**: WARP の檻（`draw_methods_blend_warp_tests.rs`・`draw_methods_composite_warp_tests.rs`）と同じ入力。
  - ベースは 60×10 で、10 幅の列が B1・B2（α128）・透明・B1・B1・B1。
  - 新規レイヤは 50×10 で、F・F・F・α130 の F・透明。
  - B2 の絵の値は、乗算の丸めが四捨五入でも切り捨てでも、乗算済み (51,115,39) になる straight の値 (102,230,78) にした。
- **面の一覧**:
  - ブレンド 26 種: 正規の名 `d2d-*` と ukadoc の別名 `blend-*` の両方。
  - `-source-atop` の 25: `d2d-*-source-atop` と `blend-*-fast` の両方。
  - 重ね方 13 種と、別名と正規の名の 9 組。
  - 入れ子の面を `d2d-multiply`・`d2d-multiply-source-atop` で指す面。
  - 最初の element の 4 語。
  - コマと着せ替えの 6 語（element で書いた面と組にする）。
  - はみ出しの 4 語。
  - 光る語の行 2 つ: element定義 `blend-add-glow`（surface12800）と、pattern定義 `blend-color-dodge-glow-fast`（surface12801）。
- **クリックの面 surface13000**（120×60・`collision0,0,0,120,60,Dmb`）:
  - 左の 40 幅: 不透明のベース。
  - x 40〜79: `d2d-multiply-source-atop` でベースの外形に切り抜かれる所。
  - x 80〜119: 透明のベースの上に `d2d-dissolve`（α130 の F）を重ねた所。

### 12.3 `dump_surface` と WARP の見本（要件 10.4）

- **比べ方**: 面ごとに `dump_surface`（`surface` を指定）を撮り、y=5 の 6 点（x=5・15・25・35・45・55）を乗算済みに戻して、見本と各成分 ±1 で比べた。
  - 見本は WARP の檻と同じ式で求めた（D2D の基本の式・F2・D2D の重ね方の式）。
  - 別名と正規の名は、絵の全部の画素の一致で比べた。
  - コマと着せ替えは、画面に出した後の今の絵（`surface` を指定しない撮り）を、element で書いた面と比べた。
- **結果**:
  - 578 の比べのうち 578 が一致した。最大の差は 1。
  - `d2d-dissolve` は、2 回撮った絵がバイトで一致した。
  - `blend-*` と `d2d-*`、`blend-*-fast` と `d2d-*-source-atop`、別名 9 組は、どれも全部の画素が一致した。
- **`d2d-mask-invert` の 2 点**（x=15・25）: この 2 点だけは、`dump_surface` の絵が持てる形に直した見本で比べた。
  - D2D の MASK_INVERT は、定義（色＝(1−D)·S＋(1−SA)·D、α＝DA）のとおり、色が α を越える画素を作る（x=15 の B が 163 で α が 128、x=25 は色 (204,102,51) で α が 0）。
  - `dump_surface` の PNG は乗算を戻した RGBA で、`crates/areka/src/png_image.rs` の `unpremultiply` が色を `min(255, round(色×255÷α))` で頭打ちにし、α0 では色を捨てる。
  - そのため撮りは、色を α で頭打ちにした値（x=15 は B が 128）と、全部 0（x=25）になる。見本をこの形に直すと一致した。
  - 画面には WARP の見本どおりの値が出ている（12.4）。これは描き方の食い違いではなく、撮りの形の限り。
- **はみ出し**: 4 語とも外形は 60×10 のままで、x=35 と x=45 は見本どおりだった。

### 12.4 画面と `dump_surface`（要件 10.4）

- **比べ方**:
  - 面を `\0\s[番号]` で出し、本体の窓のすぐ下の z 順に、自分で起こしたマゼンタ一色の窓を同じ矩形で置いた。
  - client の矩形を `tools\mouse-input.ps1 shot` で撮り、続けて今の絵を `dump_surface` で撮った。
  - 今の絵をマゼンタの上に重ねた値と、撮った画面の画素を、各成分 ±1 で比べた。
- **面**: 22 個を比べた。
  - ブレンド・`-source-atop`・`d2d-dissolve`。
  - `d2d-source-in`・`d2d-xor`。
  - 入れ子の 2 つ、最初の element の 2 つ。
  - コマ 6・着せ替え 6・クリックの面。
- **結果**:
  - 22 面とも、全部の画素が差 0 で一致した。
  - `d2d-dissolve` の模様も、画面と撮りで同じだった（k＝1）。
- **`d2d-mask-invert` のコマと着せ替え**（surface12502・12602）: x 10〜29 の列は、撮りの頭打ち（12.3）のため、今の絵では比べられない。
  - そこで、WARP の見本（乗算済み）を DWM の重ね方（乗算済みの色＋マゼンタ×(1−α)）で重ねた値と比べた。
  - 例: x=15 は (170,56,255)、x=25 は (255,102,255)。どちらも画面と一致した。
  - ほかの列は今の絵と一致した。

### 12.5 クリックの透過と当たり判定（要件 8.1・8.2）

点は surface13000 の中の位置。画面の位置は client の左上 (2603,1644) からの位置で、押したのは `tools\mouse-input.ps1` の SendInput。「OS の宛先」は、押す直前にその点で `WindowFromPoint` が返した最上位の窓。

| 点 | 位置 | 撮りの画素 | 動かした後の ex-style | OS の宛先 | 下の窓の押下 | 期待 | 答え |
|---|---|---|---|---|---|---|---|
| 不透明のベース | (20,30) | 不透明 | `0x280090`（透過なし） | 本体の窓 | 0 | 窓が受ける | 一致 |
| `-source-atop` で切り抜かれた所 | (60,30) | α0（マゼンタ） | `0x2800B0`（`WS_EX_TRANSPARENT`） | 下の窓 | 1 | 下へ通る | 一致 |
| `d2d-dissolve` で載らなかった所 | (82,5) | α0（マゼンタ） | `0x2800B0`（`WS_EX_TRANSPARENT`） | 下の窓 | 1 | 下へ通る | 一致 |
| `d2d-dissolve` で載った所 | (84,5) | α255（F の色） | `0x280090`（透過なし） | 本体の窓 | 0 | 窓が受ける | 一致 |

- **結果**: 4 点とも、areka の判定・OS の宛先・押下の届き先が一致した。
- **不透明のベース**:
  - `NCHITTEST cache miss … x=2623 y=1674 lresult=1 hit_entity=Some(52v0)` が出た。
  - 当たりの名前は `[hit_region_client] … surface_x=20 surface_y=30 region=Some("Dmb")`。
- **透けた 2 点**: 窓は `WS_EX_TRANSPARENT` になり（`clickthrough: ex-style トグル適用 … desired=Transparent`）、OS が直に下の窓へ渡した。下の窓の記録は `mousedown client=60,30` と `mousedown client=82,5` の 2 件だけ。
- **`d2d-dissolve` で載った所**（4 点目）:
  - この画素は 1 画素だけの載った点で、上下左右の 4 つの隣はどれも α0。
  - カーソルが着いた時点で `desired=Opaque` に切り替わり、その 1ms 後に `NCHITTEST cache miss … x=2687 y=1649 lresult=1 hit_entity=Some(52v0)` が出た。
  - 当たりの名前は `[hit_region_client] … surface_x=84 surface_y=5 region=Some("Dmb")`。
- **2 つの判定の一致**（要件 8.2）:
  - クリックの透過の機構（`wintf::ecs::clickthrough::controller` の `evaluate_targets`）と、`WM_NCHITTEST` の答え（`nchittest_cache.rs` の `cached_nchittest`）は、どちらも同じ `hit_test_in_window` を引く。
  - 4 点とも、ex-style の切り替えと `NCHITTEST` の答えは同じ向きだった。
- **OS の当たりの地図**（`-Probe` の回）: client の 120×60＝7,200 画素の全部で `WindowFromPoint` を引いた。
  - 窓が透過なし（`0x280090`）の間は、7,200 画素の全部が本体の窓だった。α0 の画素も含む。カーソルが不透明のベースの上でも、孤立した 1 画素 (84,5) の上でも同じ。
  - 窓が `WS_EX_TRANSPARENT`（`0x2800B0`）の間は、本体の窓は 0 画素で、全部が下の窓だった。
  - OS の当たりは、窓の矩形と `WS_EX_TRANSPARENT` の有無だけで決まる。画素ごとの α を見て決めているのは、areka の切り替えだけ。
- **孤立した 1 画素の押下**（`-Probe` の回）: 次の 4 つは、どれも本体の窓が受けた（下の窓の押下 0）。
  - 孤立した 1 画素 (84,5) へ、不透明のベースから直に移って押した。
  - 同じ画素へ、画面の隅の置き場から移って押した。
  - 3×3 が全部載った所の真ん中 (86,7) を、置き場から移って押した。
  - 不透明のベース (20,30) を、置き場から移って押した。
- **下の窓の作り**: 道具が起こすマゼンタの窓は、押されても前面に来ない窓（`WS_EX_NOACTIVATE`、`WM_MOUSEACTIVATE` に `MA_NOACTIVATE`）にしてある。
  - 前面に来る窓だと、2 点目の押下で下の窓が前面になり、最前面でない本体の窓より上の z 順へ上がる。その後の押下は、OS が areka に尋ねないまま下の窓へ渡す。
  - その形で押した回では、4 点目（ex-style は透過なし）が下の窓に届き、押す前後の約 4 秒に本体の窓への `NCHITTEST` は 1 行も無かった。これは道具の窓の取り違えで、areka の判定の食い違いではない。
  - その回は、押す前の OS の宛先も z 順も控えていない。下の窓が上がったことは直に記録したものではなく、本体の窓の ex-style に `WS_EX_TOPMOST` が無いことと、前面に来ない形で押した 1 回が 4 点とも一致したことからの推定。areka の判定が食い違っていないことは、上の記録（ex-style の切り替えと `NCHITTEST` の答え）のとおり。
  - 道具は、押す前に OS の宛先を期待と比べ、違えば押さずに NG と控える。
  - 道具が下の窓を置いた後の「本体のすぐ次の z 順か」の確かめ（`behind_next`）は、どの回も `False` だった。これは参考の値。下にあることは、画面の撮りがマゼンタに重ねた値と一致したこと（12.4）と、置き場にカーソルがある時の OS の当たりの地図（全部が下の窓）で分かる。
- **`dissolve` の模様の数**: 載った所の 3×3 が全部 α255 の点は、x 81〜118・y 1〜58 の中に 3 か所しか無い。

### 12.6 読み込みの記録（要件 8.3・7.1・7.2）

- 1 回目の走行の記録（1,330 行）にある「描けない描画メソッド」の `warn!` は **2 件**で、光る語の行 1 行につき 1 件だった。
  - `shell: areka が描けない描画メソッドの element定義を描かない heading="surface12800" element="1" method="blend-add-glow"`
  - `shell: areka が描けない描画メソッドの pattern を描かない surface_id=12801 animation_id=50 pattern=0 method="blend-color-dodge-glow-fast"`
- 描ける語の行（正規の名 64 綴りのうち試した語と、`blend-*` の別名）についての件数は **0 件**。
- シェルは 1 回の読み込みで、光る語の行も 1 行 1 件だった。

### 12.7 残す記録

- 記録と画像は作業木の `target\dmb6\run\` に置いた。
  - 記録: `run.log`・`run-clicks.log`・`steps.txt`・`steps-clicks.txt`・`clicks.txt`。
  - 画像: `dumps\`（指定の撮り）・`current\`（今の絵）・`screen\`（画面の撮り）。
  - 下の窓が前面に来る形で押した回の記録: `before-fix-clicks.txt`・`before-fix-run-clicks.log`・`before-fix-steps-clicks.txt`。
- `-Probe` の回は `target\dmb6\run-probe\` に置いた。
  - OS の当たりの地図: `osmap-on-base.txt`・`osmap-on-iso.txt`・`osmap-parked.txt`。
  - 記録: `clicks.txt`・`run-clicks.log`・`steps-clicks.txt`。
- これらは消えることがあるので、上の数が正本になる。