# ギャップ分析: anchor-style-canon

- 作成日: 2026-12-30（`requirements.md` は未承認の案）
- 比べる相手: 「今のコード（`a491a58`）＋ `choice-marker-styling` の `design.md`」。同 spec は要件・設計・タスクが `main` にあるが、実装は着地していない。以下、同 spec を「先行 spec」と呼ぶ。
- 調べ方: ソースと `vendors/sample_ghost/*.nar` の中の定義ファイルを読んだ。Linux の環境なので、ビルド・テスト・画素は確かめていない。見込みの行数も読みによる。

## 1. 要約

> 今の形: `wire_runtime` は無い。`TextLayerRuntime` を作る本番の所は `areka-runtime/src/lib.rs` の `prepare_runtime` の 1 か所で、呼ぶのは `areka-session`（`ghost_session.rs` の `boot_wired`）である。`crate-tangle-interface` は着地済みで、着地を待つ所は無い。

- 印の描き方（矩形・枠・下線・文字の色）、描画方法の 17 個の名前、値の読み方は、先行 spec の型でほぼ足りる。本 spec が足すのは、定義 31 項目の読み取り、3 状態の定義の値の決め方、19 個のキーの振り分け、訪問済みの記録である。
- 先行 spec の `ChoicePaint` では「下線を字ごとの色で引く」を表せない。今のアンカーの下線は字ごとの色で出るので、型を広げないと要件 2.9（1 画素も変えない）を満たせない（4.2 節）。
- `requirements.md` に、要件どうしが食い違う所が 1 つある。アンカーの指定が無いバルーンでは、今はマウスが乗っている間も下線が残る。「選択中は選択肢の印の定義の値」とすると下線が消え、要件 2.9 に反する（7 節の 1）。
- 訪問済みの記録は、`TextLayerRuntime` に置けば要件 3.7・3.8 の寿命と一致する。結線は `areka-input` の 1 ファイルで済むが、実行中の `crate-tangle-interface` と同じクレートに触れる。
- 規模は 14〜17 タスク、工数 L、リスクは中。20 を超えないので、分割は要らない見込みである。

## 2. 今のコードの状態

### 2.1 アンカーの字が画面に出るまで

| 段 | 場所 | 今の動き |
|---|---|---|
| 範囲を開く | `state_anchor.rs` の `anchor_begin` | `ChoiceSpan`（種類 `Anchor`）を列へ足す。ID と引数を持つ |
| 字を足す | `state_decoration.rs` の `look_to_push` → `intern_current_look` | 今の見た目の写しに下線を立て、番号を引く |
| 流れの `\s` で字を移す | `state_reroute.rs`（150 行） | `look_to_push` の答えと比べて、字の番号を付け直す |
| 配置と装飾 | `actor_present.rs` の `present_actor` → `choice.rs` の `decorate_canvas` | マウスが乗った範囲へ、選択肢と同じ塗りと文字の色を付ける |
| 下線 | `viewbox_draw_decoration.rs` の `line_styles_into` → `viewbox_draw_render.rs` | 見た目の下線が真の区間へ、字に差した筆の色で線を引く |

下線は、マウスが乗っているかどうかを見ない（`viewbox_draw_render.rs` の `line.underlines`）。乗っている間は、矩形の上に、選択中の文字の色で下線が残る。

### 2.2 先行 spec の設計が書かれた後の変化

先行 spec の設計は 2026-12-23 の版で書かれ、2026-12-25 に `emo-text-color-glyph-reuse`（#780）が着地した。本 spec に関わるずれは次のとおり。先行 spec の実装の前の見直しで直るはずだが、直った形を本 spec の設計の前に確かめる。

- 下線を立てる所は `push_current_style` の中でなく、`Decoration::look_to_push` に分かれた。使う所は `push_current_style`（`intern_current_look`）と `state_reroute.rs` の 2 つである。先行 spec の設計は前者しか挙げていない。番号を引く前に `marker` を空にする処理は、`look_to_push` に置かないと `state_reroute.rs` の比べが外れる。
- 行数が変わった: `state_decoration.rs` 751→771、`viewbox_draw_render.rs` 756→780、`viewbox_draw_fade.rs` 749→767、`actor_present.rs` 962→932。

## 3. 要件ごとの不足

印は、**済**＝先行 spec の実装でそろう、**足す**＝本 spec が作る、**制約**＝今の作りが縛る、**要調査**＝設計で確かめる。

| 要件 | 先行 spec でそろうもの | 本 spec が作るもの | 印 |
|---|---|---|---|
| 1.1〜1.4, 1.8 | `MarkerOverride::set`・`MarkerItem::of_suffix` | 3 状態の上書きの型と、`anchornotselect`・`anchorvisited`・`anchor` の順の振り分け | 足す（小） |
| 1.5〜1.7 | 無し | `\f[anchor.font.color]` の色 1 つと、それを使った定義の値の決め直し（4.1 節） | 足す |
| 1.9, 1.10, 1.12 | `TextLook` に欄を置けば、戻す操作・`\c`・スコープ・箱への写しに乗る | 欄を 1 つ足す | 済に近い |
| 1.11, 1.14 | 上書きだけを `ChoiceSpan` に写し、定義の値は描くときに重ねる形 | `anchor_begin` でアンカーの上書きを写す（先行 spec は空を入れる） | 足す（小） |
| 1.13 | 上書きの欄が別なので混ざらない | テストだけ | 済 |
| 2.1〜2.5 | `MarkerDef` | 31 項目の読み取りと、アンカーの既定の決め方 | 足す |
| 2.6, 2.9 | 選択肢の選択中の定義の値 | 字ごとの色の下線と、選択中に残る下線（4.2 節・7 節の 1） | 足す・制約 |
| 2.7 | `parse` が 2 層をまとめてから引く | 無し | 済 |
| 2.8, 5.4, 5.6 | `cursor_fallbacks`・`warn_cursor_fallback` の形 | アンカーのキーを足す。関数の名前は `cursor` のままでは合わない | 足す（小） |
| 3.1〜3.3, 3.10 | `choice_paints` の状態の選び分け | アンカーの腕を 3 状態にする | 足す（小） |
| 3.4〜3.9 | 無し | 訪問済みの記録と結線（4.3 節） | 足す |
| 4.1, 4.4, 4.5, 4.7〜4.10, 4.12 | `marker_ranges`・`without_marked`・`frame_rects`・途中の字の道 | アンカーの 3 状態でのテスト | 済に近い |
| 4.2 | `MarkerRanges.text` | 無し | 済 |
| 4.3 | 無し（`MarkerFont::Original` は塗りの色を見ない） | 補色の決め（4.1 節） | 足す |
| 4.6, 4.11 | 無し | 字へ下線を焼くのをやめれば満たす | 足す（小） |
| 4.13 | 無し | 同上（4.4 節） | 足す（小） |
| 5.1, 5.2, 5.3, 5.5 | `MarkerMethod`・`Note::MarkerMethodFallback` | 3 状態へ同じ定義の値を入れる | 済に近い |
| 6.1, 6.5, 6.6 | `MarkerOverride::set`・`classify_font_tag` | キーの一覧（`UNOWNED_KEYS`）から 19 個を外す | 足す（小） |
| 6.2〜6.4 | `ColorWords`・`ColorSpec::resolve` | アンカーの 3 色を足し、代用の警告を消す（4.5 節） | 足す |
| 7.1, 7.2 | 箱も同じ `resolve_with_background` を通る。`boxes.rs` の `split_brace` は `anchor.*` を落とさない | テストだけ | 済 |
| 8.1〜8.8 | 画素を前後で比べる道具（先行 spec のタスク 1.2） | 場面・テスト・台帳 47 行・互換の記録 | 足す |

## 4. 詳しく読んだ所

### 4.1 `MarkerDef`・`MarkerOverride` で足りるか

| 本 spec が要ること | そのまま表せるか | 理由と足し方 |
|---|---|---|
| 線の色の既定を別の状態や `cursor.pen.color.*` から取る | 表せる | `MarkerDef.pen` は成分ごとの `Option` である。本 spec の値は解決の時点で決まるものが多いので、`Some` に決めて入れればよい |
| 訪問済みの文字の色の式 | 表せる | 計算した色を `MarkerFont::Fixed` に入れる。似た式の `mix_disabled` は「背景＋文字×2」で、引数の順を合わせれば `(anchor×2＋普通の色)÷3` の切り捨てと同じになる |
| 文字の色が無いときに元の色のまま | 表せる | `MarkerFont::Original` |
| 塗りと文字が同じ色なら補色（要件 4.3） | 表せない | `paint` の 6 は、`Original` を塗りの色によらず `None` にする。アンカーの側で `paint` の答えを見て補う形なら、共有の型は変わらない。`MarkerFont` に値を足す形でもよい |
| `\f[anchor.font.color]` から線と訪問済みの色を決め直す（要件 1.5） | 1 つの `MarkerDef` と上書きでは表せない | 範囲ごとに色が違いうるので、定義の値を「アンカーの文字の色」を引数に取る関数で作る。解いた結果には、書かれた値（`Option`）も残す |
| 指定の無いバルーンの下線を字と同じ色で引く | 表せない | 4.2 節 |

定義の値を作る関数は、「書かれた値・選択肢の選択中の定義・普通の文字の色・台本のアンカーの文字の色（無ければ `None`）→ 3 つの `MarkerDef`」の形にすると、バルーンの解決のときも、範囲ごとの決め直しも、同じ 1 本で済む。値は小さい写しなので、配置を作り直すときに範囲ごとに呼んでも重くない。

### 4.2 指定の無いバルーンの下線

今の下線は字に差した筆の色で引く。したがって、`\_a[x]あ\f[color,red]い\_a` では「あ」の下が黒、「い」の下が赤になる。先行 spec の `choice_paints` は、範囲の先頭の字の色を線の色にするので、このままアンカーへ使うと「い」の下も黒になる。アンカーが選択肢を包み、中の選択肢にマウスが乗ったときの下線の色も変わる。

直し方の案は次の 2 つ。

- **案 1**: `ChoicePaint.underline` を「決まった色」と「字の色」の 2 通りにする。先行 spec の `LineStroke` は `pen` が無ければ字の筆で塗るので、描く側に足す道は少ない。
- **案 2**: 指定の無いバルーンだけ、今の「見た目の写しに下線を立てる」形を残す。型は変わらないが、要件 4.13 の窓が残り、字を足すときに定義の有無を知る必要も出る。バルーンが替わった後の表示も合わない。

案 1 が要件に合う。どちらでも、下線を「作者の下線」から「印の下線」へ移すと、行の扱いが次のように変わる。画素が同じになるかは Windows で確かめる（**要調査**）。

- 飾りの無いアンカーの行は「既定だけの行」になり、行の箱の寸が `block_extent(run.size)` から `font.height` へ替わる（`line_styles_into`）。ソースの注記は、2 つが厳密に一致しない可能性を書いている。
- はみ出しの測り方が、行の覚えから、先行 spec の `measure_marker_strokes` へ替わる。

### 4.3 訪問済みの記録

**寿命**: `TextLayerRuntime` を作る本番の所は `areka-runtime/src/lib.rs` の `wire_runtime` の 1 か所だけである。これはゴーストを起こすとき（`ghost_session.rs` の `boot_wired`）にだけ呼ばれる。

| 出来事 | `TextLayerRuntime` | 記録をここに置いたとき |
|---|---|---|
| `\c`・台詞の替わり・追記 | 残る（`TextLayerState` の中身だけが変わる） | 残る（要件 3.7） |
| バルーン・シェルの切り替え | 残る（登録と箱の表だけを差し替える） | 残る（要件 3.7） |
| スコープの窓を消す（`forget_actor`） | 残る | 残る。`forget_actor` では消さない |
| ゴーストの切り替え・ゴーストの読み直し | 作り直す | 消える（要件 3.8） |
| SHIORI だけの読み直し（`rebuild_runtime_in_place`） | 残る | 残る。要件に書かれていない（7 節の 8） |
| 2 体目のゴースト・交代で隠れている間 | 席ごとに 1 つ・隠れても残る | ゴーストごとに別々に覚える |

**押したときの道**: 普通のバルーン（`balloon_pressed.rs`）も箱（`shell_box_handler.rs` の `send_selection`）も、`areka-input/src/balloon.rs` の `dispatch_selection` を通る。送れたときだけ `settle_after_selection` が呼ばれるが、種類がアンカーなら何もせずに戻る。ここでアンカーの ID と引数を文字の層へ渡せば、左ボタンだけ（要件 3.9）、送れたときだけ（要件 3.4）、両方の種類のバルーン（要件 3.6）がそろう。変えるのは、`dispatch_selection` が引数の写しを取ることと、`settle_after_selection` の引数である。文字の層が見つからない腕と借りられない腕でも、訪問済みを覚えられなかったことを記録する。

置き場所の案:

| 案 | 良い点 | 悪い点 |
|---|---|---|
| A. `TextLayerRuntime` の欄 | 寿命が要件と一致する。全部のスコープと箱から引ける。`areka-input` は 1 ファイルで済む | `actor.rs` が 952 行（足せるのは 48 行。中身は別のファイルに置く） |
| B. `TextLayerState` の欄 | GPU の要らないテストで全部確かめられる | 先渡しの空回しのたびに集合ごと写す（`rehearsal_copy`）。状態の比べにも入る |
| C. 席の表に置き、文字の層へ注入する | `areka-input` の持ち物として独立する | 席の消し方・注入の口・バルーンの替わりの後の再注入が増える。`crate-tangle-interface` と重なる所も増える |

A を推す。集合の中身（足す・含むかを見る・数）は `windows` に依存しない小さい型に分けると、B のテストのしやすさも得られる。集合は、利用者が押した数より増えないので、上限は要らない見込みである。

**表示中のアンカーへの反映**: 訪問済みになっても、項目の数・範囲の数・ホバーは変わらないので、今の `FrameKey` では描き直されない。`FrameKey` に「覚えた飛び先の数」を足す。集合は増えるだけなので、数の比べで足りる。`FrameKey` はフレーム全体の門（`actor_frame_whole.rs`）と配置の覚えの両方が使うので、足す所は 1 つである。行の記録の鍵（`LineKey`）は `ChoiceRowSegment` の描く結果ごと比べるので、変わった行だけが描き直される。足し忘れると古い見た目が残るので、鍵の欄ごとのテスト（`actor_frame_memo_tests.rs`）に 1 件を足す。

### 4.4 装着より先に届いた字（要件 4.13）

原因は、アンカーの字の番号が「装着前の既定＋下線」の写しを指すことにある。`look_to_push` で下線を立てるのをやめると、`\f` の無いアンカーの字は番号 0（既定）になり、装着の後の既定で描かれる。別の仕組みは要らない。

残る限界が 2 つある。どちらも、アンカーの外の字と選択肢に前からある性質である。

- 作者が `\f` で飾った字は、装着前の既定の写しのまま残る（テスト `attaching_after_an_explicit_look_still_lands_the_balloon_defaults` の窓）。
- 装着より先に `\f[anchorfontcolor,default.anchor]` のような語を書いたアンカーは、装着前の既定の色を写してしまう。

### 4.5 `\f[color,default.anchor*]`

先行 spec の後は、`ColorSpec::resolve` が `ColorWords` から色を引く。本 spec は `ColorWords` と `LookLayers` にアンカーの 3 色を足し、`draw.rs` の `resolve_with_background` で定義から入れる。語は台本を読んだ時点で色になり、バルーンが替わった後に足す字では `Decoration::rebase` が引き直す。ほかの語と同じ動きである。

代用が無くなるので、`Note::AnchorColorAsDefault`・`MarkerSet::AnchorColorAsDefault` と、それを受ける `state_decoration.rs` の腕、`resolve` が返す真偽値を消せる。`LookLayers::from_balloon` は引数が 7 つあり、テストを含めて 13 か所が呼ぶ。引数を足さず、選択肢とアンカーの色を 1 つの型にまとめると、呼び出しの直しは型の替わりだけになる。

### 4.6 定義の読み取り

- `anchor.*` は 1 件も読んでいない。先行 spec が `cursor.notselect.*` を `BalloonCursor` で持つので、同じ型を 3 つ使える。`blendmethod` は選択中の 1 つにだけ入れる。
- `get_scalar` のキーは `&'static str` なので、接頭辞を渡して文字列を組む形にはできない。27 個の色のキーを並べるか、静的な配列を渡す小さい関数を作る。
- `parse_tests.rs`（919 行）の 2 本は「`anchor.*` が普通の文字の設定へ混ざらない」ことを見ている。読み取りを足しても期待値は変わらず、そのまま通る見込みである。直すのは「非モデル化」という説明と、`parse.rs` 243 行の例である。新しいテストは、`typesetting_tests.rs` のように別のファイルへ置く。

### 4.7 実物のバルーンの見え方

`vendors/sample_ghost/*.nar` の中を読んだ。`anchor.blendmethod` と `anchor.*.brush.color.*` を書くバルーンは無い。`tests/fixtures` の定義にも `anchor.*` は無い。

| バルーン | 書いているもの | 非選択中（今→後） | 選択中（今→後） | 訪問済み（後） |
|---|---|---|---|---|
| `emo2`（`emo2.nar`・`emo2-kakukaku-*.nar` 2 本） | 選択中の文字と線の色（180,40,40） | 黒の文字と下線 → 180,40,40 の文字・下線なし | 矩形の強調と下線 → 180,40,40 の文字と下線 | 120,26,26 の文字・下線なし |
| `StayseeBalloon` | 選択中の文字の色（0,80,180） | 0,40,100 の文字と下線 → 0,80,180 の文字・下線なし | 矩形の強調と下線 → 0,80,180 の文字と下線 | 0,66,153 の文字・下線なし |
| `claudia`（横書き・縦書き。面ごとの上書きあり） | 3 状態とも形・文字・線の色（と影） | 58,36,25 の文字と下線 → 140,59,31 の文字・231,211,168 の下線 | 矩形の強調と下線 → 同じ文字・185,141,74 の下線 | 107,78,61 の文字・227,210,179 の下線 |
| `areka-balloon`・`bottle`（`dot_sakura.nar`） | 無し | 変わらない | 要件 2.6 のままだと下線が消える（7 節の 1） | 非選択中と同じ |

- `StayseeBalloon` の訪問済みは、非選択中との差が小さい（0,80,180 と 0,66,153）。正典の式のとおりだが、見分けにくい。
- `claudia` の影は `text-align-shadow-canon` まで出ない。

### 4.8 ファイルの行数の上限（1,000 行）

| ファイル | 今 | 先行 spec の後 | 本 spec の後（見込み） |
|---|---:|---:|---:|
| `look.rs` | 983 | 990 以下 | 980 前後（19 個のキーと `Note` の 1 つが減り、欄と振り分けが増える） |
| `actor.rs` | 952 | 952 | 960 前後（欄だけ。中身は別のファイル） |
| `actor_present.rs` | 932 | 936 前後 | 942 前後 |
| `balloon/model.rs` | 862 | 890 前後 | 935 前後 |
| `choice.rs` | 794 | 790 前後 | 定義の値の決め方まで置くと 930 前後 |
| `color.rs` | 372 | 620 前後 | 3 状態の上書きまで置くと 690 前後 |

どのファイルも計算上は収まる。`look.rs` は `font-size-keywords`・`text-align-shadow-canon` も触るので、先に着地した分だけ余りが減る。

## 5. 進め方の案

### 案 A: 今あるファイルだけに足す

上書きの型を `color.rs`、定義の値の決め方を `choice.rs`、訪問済みの口を `actor_choice_wait.rs` に置く。

- 良い点: `lib.rs` の一覧を触らず、1 ウェーブに 1 本の「新しいファイル」の席を使わない。`font-size-keywords` などと並べる余地が残る。
- 悪い点: `choice.rs` が 930 行前後になり、次に触る spec（`range-choice-tag`・`text-ruby`）の余りが無くなる。`actor_choice_wait.rs` は選択肢の待ちのファイルで、訪問済みとは役目が違う。

### 案 B: アンカーの見た目を新しい 1 ファイルにまとめる

`anchor_look.rs`（純粋層）に、3 状態の上書き・定義の値の決め方・補色・飛び先の集合を置く。`choice.rs`・`look.rs`・`actor.rs` には呼び出しだけを足す。

- 良い点: アンカーの決めが 1 か所に集まる。表のテストが書きやすい。どの既存のファイルにも余りが残る。
- 悪い点: 席を使う。`lib.rs`（763 行）に、本体とテストの行が要る。

### 案 C: 案 B に加えて、`look.rs` の `\f` の解釈も分ける

先行 spec の設計が、次に `look.rs` を触る spec へ勧めている形である。

- 良い点: `look.rs` が上限から離れる。
- 悪い点: `font-size-keywords` の設計も `look_height.rs` を作って `look.rs` から分けるので、同じ所を 2 度分けることになりうる。見た目の変更と整理が混ざる。

**推す案は B**。`roadmap.md` は本 spec を「席を使う spec」に数えており、予定と合う。`look.rs` は本 spec で行が減る見込みなので、C の分割は要らない。

## 6. ほかの spec との重なり

| spec | 重なる所 | 見立て |
|---|---|---|
| `choice-marker-styling` | `color.rs`・`look.rs`・`choice.rs`・`state*.rs`・`viewbox_draw_*.rs`・`balloon/{model,parse}.rs` | 必ず先。型を変えるので、着地した形を読んでから設計を見直す |
| `text-align-shadow-canon`（brief だけ） | `look.rs`・`state_decoration.rs`・`draw.rs`・`viewbox_draw_*.rs`・`balloon_overrides.rs` | 並べない。列では本 spec より前だが、本 spec の要件はこれを前提にしていない。影の 12 行を渡す先なので、同 spec の `brief.md` への申し送りが要る（まだ書かれていない） |
| `font-size-keywords` | `look.rs`・`state_decoration.rs`・`lib.rs`（新しい `look_height.rs`） | 並べない |
| `balloon-font-file` | `lib.rs`（席）・`actor.rs`・`draw.rs`・`actor_decoration.rs`・`actor_present.rs` | 並べない |
| `range-choice-tag` | `state_anchor.rs`・`state.rs`・`choice.rs`・`areka-input/src/balloon.rs` | 並べない。同 spec は下線の条件 `anchor_is_open` を「変えない」と書いている。本 spec が先なら、その行が消える |
| `text-ruby`（brief だけ） | `choice.rs`・`state.rs`・`actor_box.rs`・`balloon/model.rs` | 並べない |
| `link-context-copy`・`balloon-link-hover`（brief だけ） | `areka-input` の押下とホバー・`actor.rs` | 並べないほうがよい。右クリックは訪問済みにしない（要件 3.9）ので、中身は食い違わない |
| `crate-tangle-interface`（実行中） | `areka-input/src/balloon.rs` とそのテスト | 並べない。今の文書だけの段階では重ならない。実装は同 spec の着地の後にする |
| `crate-tangle-tests-home` | 要件 8.3 のゴーストの切り替えのテストを本体や `areka-session` に置く場合 | テストを `areka-emo-text` と `areka-input` に閉じれば重ならない |

`brief.md` の「触るファイル」には `areka-input` が無い。訪問済みの記録に要るので、設計で足す。

## 7. 要件で決めるか直す所

1. **選択中の下線（要件どうしの食い違い）**: アンカーの指定が無いバルーンでは、今は選択中も、選択中の文字の色で下線が残る（2.1 節）。「値の決まり方」の「選択中: 選択肢の選択中の印の定義の値」だけでは、形状が `square` か `none` のバルーンで下線が消え、要件 2.9 に反する。案は 2 つ。(a) 「選択肢の印に下線が無ければ、文字と同じ色の下線を足す」と書き直す。(b) 下線が消えることを認め、要件 2.9 の例外にする。要件 2.9 を優先するなら (a) になる。
2. **指定の無いバルーンでの `default.anchor`（要件 6.3）**: 定義の値が選択肢の選択中の文字の色になるので、`\f[color,default.anchor]` を書いた普通の文字が、`areka-balloon` では 201,255,255 に、`cursor.*` も無いバルーンでは補色になり、矩形の無い背景の上で読めないおそれがある。今は普通の文字の色で出ている。指定の無いバルーンでは 3 つとも普通の文字の既定の色にする案がある。
3. **訪問済みの補色（要件 4.3）**: 訪問済みの文字の色は、書かれていなくても式で決まる。普通の文字が黒で `anchor.visited.style,square` だけを書くと、塗りも文字も黒になる。「定義で決まっていない」に、この式の値を含めるかが書かれていない。含める案を推す。
4. **`\f[anchor.font.color]` と非選択中の線の色（要件 1.5）**: 線は「非選択中の文字の色」に従う。`anchor.notselect.font.color.*` が定義に在るとき、線が台本の色に付いて変わるかが読み取れない。また、状態ごとのキー `anchornotselectfontcolor` で文字だけを変えたとき、線は変えない（先行 spec と同じ）と書くほうがよい。
5. **指定の無いバルーンでの `\f[anchor.font.color]`**: 非選択中と訪問済みは「文字と線もその色」と書かれている。選択中の線（枠）が変わるかは書かれていない。
6. **色の一部だけが書かれたときの式（要件 2.5）**: `anchor.font.color.r` だけが在るとき、訪問済みの式の G と B に、普通の文字の色を使うか 0 を使うかが決まらない。`anchor.visited.font.color.*` が一部だけのとき、要件 1.7 の「書かれている」に当たるかも同じである。
7. **`anchor.blendmethod,none` だけを書いたバルーン**: 31 項目の 1 つなので「指定あり」になり、下線が消える。形・色を 1 つも書いていないバルーンの見た目が、`none` の 1 行で変わる。手元の検体には無い。
8. **読み直し（要件 3.8）**: SHIORI だけの読み直しでは文字の層が残るので、訪問済みも残る。ゴーストの読み直しでは消える。要件に書かれていない。
9. **要件 4.13 の範囲**: 「ほかの文字と同じ書体と大きさ」は、`\f` で飾っていない字では満たせる。装着より先に `\f` で飾った字は、アンカーの外でも同じ窓が残る（4.4 節）。本 spec の範囲に入れるなら、作業が増える。

実現できない要件は見つからなかった。

## 8. 設計で決めること

1. 3 状態の上書きの持ち方。`ChoiceSpan` と `TextLook` に欄を別に足すか、選択肢とアンカーのどちらかを持つ型にするか。
2. 「字の色で引く下線」の表し方（4.2 節の案 1 か案 2）。先行 spec の `ChoicePaint` を変えるので、同 spec の実装の前に伝えると直しが 1 回で済む。
3. 補色を `MarkerFont` の値にするか、アンカーの側で後から補うか。
4. 書かれた値と解いた値の両方を `ResolvedBalloonText` に持たせるか、書かれた値だけを持って毎回解くか。
5. 訪問済みの記録の置き場所（4.3 節の A〜C）と、文字の層を借りられないときの記録。
6. 新しいファイルを足すか（5 節の A〜C）。
7. 選択肢とアンカーの色の語を 1 つの型にまとめる形（4.5 節）。

### Windows で確かめること

| 確かめること | 仮の答え | 外れたときに直す所 |
|---|---|---|
| 下線を印の道へ移しても、指定の無いバルーンの画素が変わらないか（横書き・縦書き・拡大率 1.0 と 1.25・字ごとに色の違う範囲・途中の字・面の下端の行） | 変わらない | 行の箱の寸（`line_styles_into`）か、寄せの計算 |
| 押した直後に、同じ飛び先のほかのアンカーが描き直されるか | `FrameKey` の 1 欄で足りる | `actor_frame_whole.rs` |

変更の前の画素は、先行 spec の道具（`tests/choice_marker_pixels_test.rs`）に場面を足して書き出す。先行 spec が着地した後、本 spec のソースを変える前に行う。

## 9. 規模とリスク

- **工数: L**（1〜2 週間）。新しい描き方は少ないが、定義・台本・押下・描画の 4 つの層を通す。
- **リスク: 中**。先行 spec が着地していないので型が動きうる。画素が変わらないことは Windows でしか確かめられない。
- **タスクの数: 14〜17**。内訳の見込みは次のとおり。

| まとまり | 数 |
|---|---:|
| 変更の前の画素を残す | 1 |
| 読み取り・上書き・定義の値・補色と字の色の下線 | 4 |
| `\f` の振り分けと色の語・範囲への写しと下線を焼く所の置き換え | 2 |
| 訪問済みの記録と描き直しの鍵・押下の結線 | 2 |
| 状態の選び分けの結線・途中の字・定義の警告 | 2〜3 |
| 通しのテスト（箱・バルーンの替わり・切り替え）・画素・実機 | 2〜3 |
| 台帳 47 行と互換の記録 | 1〜2 |

20 を超えないので、分割は勧めない。分けるなら「見た目（要件 1・2・4・5・6）」と「訪問済みの記録（要件 3）」になる。ただし、同じ型を 2 度開くことになり、前半だけでは訪問済みの指定が画面に出ない。

## 10. 次の段階

1. 要件の話し合いで 7 節の 1〜4 を先に決める。型の形と、指定の無いバルーンの見た目が変わるためである。
2. 設計（`/kiro-design anchor-style-canon`）で 8 節の 1〜7 を決める。
3. 実装の前に、先行 spec の着地した形と 2.2 節のずれを、`/kiro-validate-design` で照合し直す。

## 11. 設計のときに確かめたこと（2026-12-30）

- 種類: 今ある作りへの拡張。`design-discovery-light.md` の手順で、つなぐ所と既存の形だけを調べた。新しい外部の依存は無い。
- 使った指針: `kiro-spec-design` の設計の原則・まとめ方・見直しの関門、`japanese-writing`。構成と細かさは先行 spec の `design.md` に合わせた。
- 調べ方: `8dff93f` のソースを読み、`anchor.*` と `cursor.*` の既定を ukadoc で引き直した。ビルド・テスト・画素は確かめていない。

### 11.1 前の節の提案の確かめ

| 提案 | コードでの確かめ | 設計での扱い |
|---|---|---|
| 訪問済みを `TextLayerRuntime` に置く（4.3 節の A） | 作る本番の所は `areka-runtime/src/lib.rs` の `wire_runtime` だけ。`forget_actor` は欄を 1 つずつ挙げて消すので、足した欄は消えない | そのまま採る |
| `dispatch_selection` から渡す | 普通のバルーンと箱の両方が通り、どちらも `left_down` のときだけ。文字の層が無いときのアンカーは何も記録しないことを、テストが固定している | 採る。そのテストの期待値を直す |
| `FrameKey` に数を足す | `actor_frame_whole.rs` の門も `FrameKey` を丸ごと比べる。数を返すだけなら、変わらないフレームで確保は起きない | そのまま採る |
| 字の色の下線（4.2 節の案 1） | 作者の下線とアンカーの下線は、今は 1 回の `collect_underlines` で集まる。別々に集めると、隣の作者の下線との間に継ぎ目ができる | 採る。字の色の区間は作者の区間と合わせて 1 回で集める |
| `look_to_push` で下線を立てない | 呼び出しは `intern_current_look` と `take_rest` の 2 つ | 採る。流れの `\s` がアンカーの途中で字を箱へ移すときだけ、アンカーの前の字の書体が今と変わる（`design.md` の仮の決め 5） |
| 新しいファイル `anchor_look.rs` | `color.rs` と `areka-parsers` だけに依存すれば、輪は生まれない | そのまま採る |
| 選択肢とアンカーの色を 1 つの型にまとめる（4.5 節） | `LookLayers::from_balloon` を呼ぶのは 13 か所、`LookLayers` を直に組むテストは 3 か所 | 採らない。欄を足すほうが直す所が少ない |

### 11.2 まとめ直した所

- **一般化**: 選択肢とアンカーの上書きは、同じ寿命で同じ所を通る。`MarkerOverrides` に並べると、`look.rs` の振り分け・番号を引く前に空にする処理・範囲への写しが、種類を知らずに済む。
- **作るか使うか**: 値の読み方・重ね・矩形と枠と下線・縮退の記録は先行 spec の物を使う。新しく作るのは、アンカーの既定の決め方・飛び先の記録・字の色の下線だけである。
- **減らした物**: 解いた 3 つの定義の値を持つ型、飛び先の集合のハッシュの索引、選択肢と共通の色の語の型は作らない。飛び先は押した数しか増えないので、列を線形に探す。

### 11.3 ukadoc の `cursor.*` の既定の変化

先行 spec が引いた既定と違う項目を、`design.md` の「先行 spec とのずれ」に表で書いた。引いた id は `ukadoc:descript/balloon/descript-txt/cursor.blendmethod`・`cursor.brush.color.r`・`cursor.font.color.r`・`cursor.pen.color.r`・`cursor.notselect.*`。先行 spec の要件と設計の見直しが要るが、本 spec の範囲ではないので直していない。

### 11.4 危険と手当て

| 危険 | 手当て |
|---|---|
| 先行 spec の着地した形が設計と違う | 最初のタスクで照合する。よりかかる所は `design.md` の表に限った |
| 下線の道の移し替えで画素が変わる | ソースを変える前に `before` を書く。外れたときに直す所を 3 つ用意した |
| `areka-input` のファイルが `crate-tangle-interface` で動く | 同 spec の後に着手し、関数の名前で引き直す |

## 12. 先行 spec の実装との照合（2026-12-31）

先行 spec（`choice-marker-styling`）の枝の `e2b5f3ccd` を読み、設計を照合した。`main` は `69fb9a8e7` で、先行 spec はまだ着地していない。ビルドとテストはしていない。結果は `design.md` の「先行 spec の実装との照合」の表に書いた。

- 骨組みが変わるずれは無い。
- 設計の `MarkerDef::pen_or` は作らない。`MarkerDef.pen` が埋めた後の色なので、そのまま使えばよく、要件の表の書き方とも合う。
- 印の下線の色の型は `Option<Rgb>` で実装されたので、本 spec が替える。
- 流れの `\s` で移るアンカーは、移った先の今の上書きに合わせる（2026-12-31 承認）。採らなかった案は、移る前の上書きを保つ形である。リンクの色は途中で変わらないが、本文に `\s` を書いた台本と結果が違い、書体は箱、色は元のバルーンになる。
- `take_spans` の比べを型の替わりに合わせて機械的に直すと、`\f[anchor*]` が選択肢の印を変える。種類ごとの欄で比べる。
- 網羅台帳の `owner`（59 行）と `roadmap-draft.md` の `owner_count` は登記済みである。

## 13. 着地した先行 spec との照合（2026-12-31）

先行 spec は `d20c0058b`（#936）で `main` に着地した。`crates/` と `tools/` は、`e2b5f3ccd`・`d20c0058b`・照合したときの HEAD（`c0f0a6511`）のどれも同じである（`git diff` が空）。ビルドとテストはしていない。

- `design.md` が今のコードか先行 spec のものとして名指す型・関数・ファイルを機械で引き、全部在ることを確かめた。無い名前は、本 spec が足すものだけである。
- 「先行の後」と「今の行」の行数は、全部のファイルで一致する。
- 「先行 spec の実装との照合」の表の 9 行は、どれも今のコードと一致する。
- `dispatch_selection` と `settle_after_selection` は、`crates/areka-input/src/balloon.rs` に在る。前者を呼ぶ本番の所は、`balloon_pressed.rs` と `shell_box_handler.rs` の 2 つである。
- 骨組みが変わるずれは無い。

`design.md` で直した所:

- 先行 spec の着地を待つと書いた文を、着地した後の文へ替えた。
- `ChoiceSpan` を直に組むテストは、約 12 か所でなく 16 か所である。
- テストの表に 6 ファイルを足した。`state_append_tests.rs` は、アンカーの字の番号に下線が入ることを期待している。残りの 5 つは、型と関数の名前の替わりが及ぶ。`color_tests.rs` は 934 行なので、新しい表のテストは `anchor_look_tests.rs` に置く。

## 14. 印の下線を 2 通りの色にした直後の計測（2026-12-31）

`design.md` の「Windows で測る値」の 1 と 2 を、実 GPU で測った。どちらも仮の答えのとおりで、「外れたら直す所」の直しは入れていない。アンカーの線はまだ作者の下線の道を通るので、ここで測ったのは、字の色の下線だけを持つ描く結果をテストから直に渡した行である。台本から描いた形での 1〜3 の比べは、アンカーの結線の後に残る。

| # | 測り方 | 結果 |
|---|---|---|
| 1 | 字の大きさ 8〜64（57 通り）× 書字方向 3 つ × 6 行の 1,026 行で、`block_extent(run.size)` と `font.height` を比べた | ビットまで同じ（違い 0 行） |
| 2 | 4 字の行（字の大きさが 8 通り、途中で大きさが変わる行と変わらない行、書字方向 3 つ、拡大率 1・1.25・1.5）で、接する 2 つか 3 つの区間に分けて集めた線と、1 つの区間で集めた線を比べた（432 組） | 本数・位置・長さ・太さとも同じ（違い 0 組） |
| 1・2 | 字の色の印の下線の行と、作者の下線の同じ行の画素を比べた（書字方向 3 つ、拡大率 1・1.25、面の端の行、途中の字）。作者の下線に接する・重なる、範囲の中で色か大きさが変わる、中の選択肢が文字か線の色を持つ、の形を含む | 違い 0 画素 |

- 1 と 2 の数は一時のテストで測り、テストは残していない。画素の比べは `viewbox_draw_choice_hover_tests.rs` に残した。
- `before` と比べた 408 枚は、どれも違いが 0 画素だった。今ある選択肢とアンカーの見た目は変わっていない。
- 大きさの違う字に続けて引く線は、分けて集めると、つないで集めたときと太さと位置が違う。はみ出しは今も印と作者の下線を分けて測る。3 を測るときは、この形を見る。

## 15. 字へ下線を書き込むのをやめた直後の計測（2026-12-31）

`design.md` の「Windows で測る値」の 1〜3 を、台本から通して実 GPU で測った。3 つとも仮の答えのとおりで、「外れたら直す所」の直しは入れていない。その下に書いた別の案（字の色の印の区間を `LineStyles.underlines` へ足す）も使っていない。

| # | 測り方 | 結果 |
|---|---|---|
| 1〜3 | 変更の前に書いた `before` の 408 枚と比べた | 違い 0 枚 |
| 1〜3 | どのアンカーの飛び先も覚えさせてから描き、同じ 408 枚と比べた（マウスの無い場面では訪問済みになる） | 違い 0 枚 |
| 3 | 大きさの違う字が作者の下線とアンカーにまたがる行（9 通り）を、横書きと縦書き、拡大率 1・1.25・1.5、書体 2 つ、面の端までのすき間 3 つで描き、直す前の描き方と比べた。324 組のうち 185 組は、面の端の 2 画素に線か字がかかっている | 違い 0 組 |
| 3 | 上の形の線を、作者の下線と印に分けて集めたときと、まとめて集めたときの、行送りの軸の範囲を比べた（7,938 組・書字方向 3 つ・書体 3 つ・拡大率 3 つ） | まとめた線は、分けた線の範囲から 1 度も出ない |

- 3 の「直す前の描き方」は、今のコードで作った。アンカーの字にも作者の下線を書き、字の色の印の区間を測らないようにした。前のコードを組み立てたものではない。
- 描くときは、字の色の印の下線を作者の下線とまとめて集める。はみ出しは、2 つに分けて測る。分けた線の範囲がまとめた線の範囲を含むので、描いた線は切れず、面の端の寄せも見落とさない。`viewbox_draw_render.rs` の注記をこの形に直した。
- アンカーの行を、アンカーの無い同じ行と比べると、拡大率 1.5 の 1 つの形で、線の縁の 1 行（241 画素）が 1 段だけ違った。直す前の描き方のアンカーの行も同じ画素になるので、この変更で生じた違いではない。
- 3 の計測は一時のテストで行い、テストは残していない。訪問済みとマウスの無い見た目と作者の下線が同じ画素になることは、`actor_anchor_marker_tests.rs` に残した。

## 16. 仕上がったコードでの計測（2027-01-01）

コミット `416ef8787` の製品コードで測った。「外れたら直す所」の直しは入れていない。

| 測ること | 測り方 | 結果 |
|---|---|---|
| 変更の前と後の画素（要件 2.9・8.5） | `after` の 408 枚を書き、変更の前に書いた `before` と比べた | 違い 0 枚。ファイルのバイト列も全部同じ |
| 「Windows で測る値」の 4（押した直後に、同じ飛び先のほかのアンカーが替わるか） | 窓を出さないテスト `a_left_press_repaints_the_same_destination_in_every_scope_on_the_next_present`（`balloon_gpu_hit_tests.rs`）を回した | 次の描画で替わる。仮の答えのとおり |
| 同じ 4 を、画面で | 17 節の自動の走り | まだ測っていない |
| 「Windows で測る値」の 5（`StayseeBalloon` の訪問済みを見分けられるか） | 17 節の自動の走りで撮る絵を見る | まだ測っていない |

`after` は比べた後に消した。`before` は書き換えていない。

## 17. 実機で見る手順

アンカーの 3 つの状態を、開発者が実際の画面で見て確かめる手順である。自動の走りはまだ済んでいない。下の「見えるはずの物」は、バルーンの定義と 4.7 節から求めた見込みで、画面で確かめた結果ではない。

### 17.1 見る場面

どの場面でも、話さないように辞書を替えた `emo2` が、次の 4 行を表示する。1 つめと 2 つめの「おなじ行き先」は、同じ飛び先を持つ。

```text
ふつうの文字
おなじ行き先（１）
べつの行き先
おなじ行き先（２）
```

アンカーは「おなじ行き先」と「べつの行き先」で、「（１）」と「（２）」は普通の文字である。

場面は 6 つある。`claudia` に同梱の `claudia_vertical` は、名前から縦書きのバルーンと考えていたが、横書きだった。readme に「クローディア（頭上）」とあり、キャラクターの頭の上に出すバルーンで、`descript.txt` に `writing_mode` が無い。4.7 節と `design.md`・`tasks.md` の「`claudia`（横書きと縦書き）」は、この思い違いで書いた。検体に縦書きのバルーンは無いので、`claudia` の写しに `writing_mode,vertical_rl` と `wordwrappoint.y,-26` を書いた場面 `claudia-tategaki` を足し、縦書きはこれで見る。

### 17.2 準備

次のコマンドは、ワークツリーの `target\` の下の `areka.exe`・32bit の仲介・検体の写し（`target\nar-samples\manual`）を作り直す。インストール済みの areka とその記憶には触れない。

```powershell
Set-Location 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0'
cargo build -p areka --bin areka
cargo build -p areka-shiori-host --target i686-pc-windows-msvc
foreach ($n in 'emo2', 'StayseeBalloon', 'claudia', 'areka-balloon') { cargo run -q -p sample-ghost-kit --bin nar-sample-path -- $n }
```

### 17.3 見方

17.4 の表の後のコマンドを、場面ごとに 1 つずつ実行する。どのディレクトリからでも動く。

コマンドを実行すると、次のことが起きる。

- `target\acs62\<場面の名前>` を消して作り直し、そこから areka を 1 つ起こす。前の走りで撮った絵が要るなら、先に別の所へ写す
- キャラクターとバルーンの窓が画面に出る。前に出ている窓から入力が移ることがある
- マウスとキーボードは動かされない
- 起こした areka は、30 分たつと自分で終わる

操作は次の順にする。

1. 見る: マウスをバルーンの外に置き、2 行目から 4 行目を見る
2. 乗せる: 1 つめの「おなじ行き先」へマウスを乗せる。乗せたアンカーだけが選択中の見た目になる
3. 押す: そのまま左ボタンを 1 回押す。マウスを動かす前に、2 つめの「おなじ行き先」が訪問済みの見た目になる
4. 離す: マウスをバルーンの外へ出す。「おなじ行き先」は 2 つとも訪問済みの見た目になり、「べつの行き先」は変わらない。選択中のときの塗りや下線が残っていないことも見る
5. もう 1 度出す: コマンドを実行した端末で Enter を押す。同じ 4 行が出直し、「おなじ行き先」は 2 つとも初めから訪問済みの見た目で出る

終えるときは、端末で `q` を打って Enter を押す。起こした areka が閉じる。

### 17.4 見えるはずの物

色は R,G,B で書く。

| 場面 | 見る（非選択中） | 乗せる（選択中） | 押した後（訪問済み） |
|---|---|---|---|
| `emo2` | 180,40,40 の文字。下線なし | 文字の色は同じで、下線が付く | 120,26,26 の暗い文字。下線なし |
| `StayseeBalloon` | 0,80,180 の文字。下線なし | 文字の色は同じで、下線が付く | 0,66,153 の文字。下線なし。非選択中との差が小さい |
| `claudia` | 140,59,31 の文字と、231,211,168 の薄い下線 | 文字の色は同じで、下線が 185,141,74 に濃くなる | 107,78,61 の文字と、227,210,179 の薄い下線 |
| `claudia_vertical` | `claudia` と同じ | `claudia` と同じ | `claudia` と同じ |
| `claudia-tategaki` | `claudia` と同じ色。行は右から左へ並び、線は字の横に付く | `claudia` と同じ色 | `claudia` と同じ色 |
| `areka-balloon` | 普通の文字と同じ黒の文字と下線 | 選択肢と同じ矩形の強調と、文字の色の下線 | 非選択中と同じ |

- `areka-balloon` は `anchor.*` を書いていないので、押しても見た目が変わらないのが正しい（要件 2.6）。
- `claudia` の 3 つの場面で、定義に在る影は出ない。影は `text-align-shadow-canon` で描く。

`emo2`:

```powershell
pwsh -NoProfile -File 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0\.kiro\specs\anchor-style-canon\verification\real-machine-run.ps1' -Manual -Only emo2
```

`StayseeBalloon`:

```powershell
pwsh -NoProfile -File 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0\.kiro\specs\anchor-style-canon\verification\real-machine-run.ps1' -Manual -Only StayseeBalloon
```

`claudia`（横書き）:

```powershell
pwsh -NoProfile -File 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0\.kiro\specs\anchor-style-canon\verification\real-machine-run.ps1' -Manual -Only claudia
```

`claudia_vertical`（頭上・横書き）:

```powershell
pwsh -NoProfile -File 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0\.kiro\specs\anchor-style-canon\verification\real-machine-run.ps1' -Manual -Only claudia_vertical
```

`claudia-tategaki`（縦書き）:

```powershell
pwsh -NoProfile -File 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0\.kiro\specs\anchor-style-canon\verification\real-machine-run.ps1' -Manual -Only claudia-tategaki
```

`areka-balloon`:

```powershell
pwsh -NoProfile -File 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0\.kiro\specs\anchor-style-canon\verification\real-machine-run.ps1' -Manual -Only areka-balloon
```

### 17.5 自動の走り

開発者が見る前に、同じ操作を道具に行わせ、状態ごとの絵を残す。まだ済んでいない。排他テストの机を取ってから回す。

次のコマンドは、20 秒の予告の後にマウスを動かして押す。終わるまで約 5 分の間、マウスとキーボードに触れない。`target\acs62` の下の 6 つの場面を作り直す。

```powershell
Set-Location 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-anchor-style-canon-8a72a0'
pwsh -NoProfile -File tools\real-run.ps1 -- pwsh -NoProfile -File .kiro\specs\anchor-style-canon\verification\real-machine-run.ps1
```

- 絵は `target\acs62\<場面の名前>\out` に、`1-look.png`・`2-hover.png`・`3-press.png`・`4-away.png`・`5-again.png` の名で残る。
- 替わるはずのアンカーが替わり、ほかのアンカーが替わらないことを、画素の違いで調べる。1 つでも違えば終了コードが 1 になる。
