# Requirements Document

> 本文の実物の確認は **2026-12-09・本ブランチ**（main `b0c2b6df6`）のもの。コードは「何の定義か」（関数名・型名＋ファイルパス）で指し、行番号では指さない。
> 正典はライブの ukadoc（`https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html`・2026-12-09 に引き直した・2.8.83 の改訂の後の意味）。ukadoc-mcp の写しのプロパティ節は 2.8.80 の意味（`validwidth` と `validheight` が逆）なので裏取りに使わない。
> 正典が黙っている所と、brief が決めていない所は要件ディスカッション（2026-12-09）で決めた。決めは末尾の「要件ディスカッションの決め」に集めた。

## Project Description (Input)

- **誰が困っているか**: ゴーストの台本（とその作者）。台本は自分のバルーンの状態——文字を書ける幅と高さ・収まる行数・書き始めの点・縦書きかどうか・今の面の番号・窓の位置——をプロパティ `currentghost.balloon.*` で聞き、字数の計算や台本の組み方を変える。MCP の `get_property` で状態を確かめる開発者と自動試験の道具も同じ名前を読む。
- **今どうなっているか**: areka のプロパティの値の置き場（sylphya）には `currentghost.balloon.scope(ID).*` のうち `rect`・`scaling`（と areka 独自の `currentmonitor.dpi`）しか値が無く、残りを聞くと「値なし」になる。`balloon-vertical-canon` が `.vertical` の導出規則と 2.8.83 の `validwidth`／`validheight`／`lines` の意味を語彙として登記し、値を出すのを本 spec に送っている。値を出す口（聞かれた時に読み手を呼ぶ口と、速い住み場所）は main に着地済み。
- **何を変えるか**: `currentghost.balloon.scope(ID).*` の 15 項目と `currentghost.balloon.count`・`currentghost.balloon.汎用プロパティ名` の計 17 項目を、実際のゴーストとバルーンの状態から導いて、プロパティを読む既存の道で読めるようにする。値の無い所は値なしのまま（捏造しない）。詳細は `brief.md`。

## Introduction

### 正典（ukadoc・2026-12-09 に引き直した）

| 名前 | 正典の意味（要約） | 入った版 |
|---|---|---|
| `currentghost.balloon.汎用プロパティ名` | 今のゴーストのバルーンの情報を汎用プロパティ名で取る | — |
| `currentghost.balloon.count` | 「現在のゴーストのバルーンの数。」 | — |
| `currentghost.balloon.scope(ID).count` | 「現在のバルーンのバルーン画像数。」 | — |
| `currentghost.balloon.scope(ID).num` | 「現在のバルーンのID。」 | — |
| `currentghost.balloon.scope(ID).x`／`.y` | 今のバルーンの X／Y 座標 | 2.8.39 |
| `currentghost.balloon.scope(ID).validwidth` | 文字を書ける幅（basepos に関係なく書ける範囲の全体・スクロールの後と同じ）。縦書きでは列が並ぶ方向（右から左）の幅 | — |
| `currentghost.balloon.scope(ID).validwidth.initial` | 同じ幅を文字の書き始めの点（`basepos.x`）から測ったもの。縦書きでは 1 列目の書き始めから | 2.3.72 |
| `currentghost.balloon.scope(ID).validheight` | 文字を書ける高さ（basepos に関係なく・スクロールの後と同じ）。縦書きでは 1 列の長さ（スクロールしても変わらない） | — |
| `currentghost.balloon.scope(ID).validheight.initial` | 同じ高さを `basepos.y` から測ったもの（スクロールの前と同じ）。縦書きでは字送りの書き始めから測った列の長さ | 2.3.72 |
| `currentghost.balloon.scope(ID).lines` | 収まる最大の行数（basepos に関係なく・スクロールの後に見える行数）。縦書きでは列の数 | — |
| `currentghost.balloon.scope(ID).lines.initial` | 書き始めの点を考えた行数（スクロールの前に見える行数）。縦書きでは列の数 | 2.3.72 |
| `currentghost.balloon.scope(ID).basepos.x`／`.y` | 文字を書き始める点。バルーンの画像の左上が原点。書ける範囲の端とは限らない。縦書きでは `x` が 1 列目の右端、`y` が字送りの書き始め | 2.3.72 |
| `currentghost.balloon.scope(ID).char_width` | バルーンの標準のフォントで半角 1 字の幅。等幅なら字の高さの半分、プロポーショナルなら半角の `A`〜`Z` の幅の平均 | — |
| `currentghost.balloon.scope(ID).background.color` | バルーンの背景の色を `R,G,B` で。最も多い色か平均の色で、SSP 2.7.81 は最も多い色 | 2.7.81 |
| `currentghost.balloon.scope(ID).vertical` | 縦書きなら `1`、横書きなら `0`。1 行に入る字数は縦書きなら `validheight`、横書きなら `validwidth` で求める | 2.8.80（2.8.83 で改訂） |

- 正典は、スコープが無いとき・バルーンが出ていないときに何を返すかを書いていない。値の単位（画像の画素か、画面の拡大率をかけた画素か）も書いていない。
- `validwidth`／`validheight`／`lines` は **2.8.83 の改訂の後の意味（画面の上の向きが基準）** を採る（`balloon-vertical-canon` の要件 8・疑義 SC3／SC4／SC13・`doc/COMPAT_ARCHITECTURE.md` 8 節の該当行が正本）。

### 実物で確かめた点（2026-12-09）

1. **値を出す口は在る。** 聞かれた時に登録された読み手を呼ぶ口（`SylphyaReader::register_pull`・`crates/areka-sylphya/src/pull.rs`）と、番人を通らずに読める速い住み場所（`SylphyaReader::register_fast`・`crates/areka-sylphya/src/fast.rs`）。前例は `currentghost.balloon.scope(ID).rect`（`crates/areka-session/src/ghost_session_scope_rect.rs`・聞かれた時に OS へ聞く）と `scaling`（`crates/areka-session/src/ghost_session_scope_scale.rs`・毎フレームの最後に表を書く）。読み手が値を返さなければ「値なし」で答える。
2. **値の元は散っている。** 書き始めの点と書ける範囲は emo-text の文字の領域（`TextRegion`）、今の面の番号は実行時の結線（`RuntimeWiring` の面の表）、背景の色はバルーンの素材（`BalloonScopeAssets` の背景色＝今は面 0 の画像の原点の画素）、書字方向は emo-text の決定（`WritingDirectionDecision::vertical_property_value` が唯一の記述点・まだどこからも呼ばれていない）、バルーンの名前と作者はゴーストの席の今のバルーン（`GhostSeatCurrent`）と descript の読み（`areka_ghost::catalog::Identity`）。収まる行数と半角 1 字の幅は今どこでも数えていない。
3. **会話中にバルーンの大きさは変わらない。** 書ける範囲が変わるのは面の切り替え（`\b[ID]`）・バルーンの切り替え・ゴーストの切り替えと読み直しだけ。画面の拡大率が変わっても画像の画素の値は変わらない。
4. **書字方向**: `balloon-vertical-canon` は「起動時に 1 回決まる」（要件 9・裁定 5「会話中の書字方向の切り替えは実装しない」）を前提にしたが、今のコードは面の切り替え（`\b[ID]`）でその面の設定ファイルを重ねた定義へ差し替え、文字の層がその定義から書字方向を解き直す＝面ごとに違う `vertical` を書いたバルーンでは表示の向きが会話中に変わる道がある（`research.md` 4 節の食い違い 1・決定論のテストは無い）。
5. **シェルの絵の中の箱**（`balloon.名前` ブレス・`\b[名前]`）はシェルの窓の子として描かれ、バルーンの窓を持たない＝`balloon.scope(ID)` の scope ではない。
6. **網羅台帳**（`doc/ukadoc-coverage/ledger/property.toml`）で持ち主が本 spec の行は 59。本 spec の 17 項目の行は 17、`currentghost.balloon.mousecursor.*` が 4、残り 38 は他の spec の分（`currentghost-property-others` の 34・`scope-currentmonitor-property` の 4）で持ち主が古い。
7. **SSP の答え**（2026-12-09・SSP の MCP・縦書きのバルーン・拡大率 150%）は `research.md` 11 節。長さは画像の画素で拡大率をかけない・無いスコープは値なし・`scope(00)` は `scope(0)` と同じ・`balloon.count` は値なし（SSP は実装していない）。

## Boundary Context

- **In scope**:
  - 次の 17 項目の値を導いて読めるようにすること——`currentghost.balloon.scope(ID).` の `background.color`・`basepos.x`・`basepos.y`・`char_width`・`count`・`lines`・`lines.initial`・`num`・`validheight`・`validheight.initial`・`validwidth`・`validwidth.initial`・`vertical`・`x`・`y`（15）、`currentghost.balloon.count`、`currentghost.balloon.汎用プロパティ名`。
  - スコープの数え方と、値の無い場面の答え方（捏造しない）。
  - 網羅台帳の本 spec の行の状態と、持ち主が古い行の付け替え・`doc/COMPAT_ARCHITECTURE.md` 8 節の該当行の書き直し。
- **Out of scope**:
  - `currentghost.balloon.scope(ID).rect`（`mcp-scope-rect-property` が着地済み）・`.scaling` と areka 独自の `.currentmonitor.dpi`（`shell-scale-linkage` が着地済み）。
  - `currentghost.balloon.mousecursor.*` の 4 項目（`currentghost-property-others` へ渡す・Requirement 9.3）。
  - `currentghost.scope(ID).*`・`currentghost.mousecursor.*`・`currentghost.seriko.*`・`currentghost.shelllist.*`・`currentghost.status`・`currentghost.汎用プロパティ名`（`currentghost-property-others`）、`currentghost.scope(ID).currentmonitor` の残り（`scope-currentmonitor-property`）、`currentghost.seriko.zorder`（`zorder-property`）。
  - プロパティを読む道そのもの（MCP の `get_property`・ゴーストの `\![get,property,…]`・SHIORI の `GetProperty` ほか。完了 spec `property-query-channels` ほかが持つ）。
  - プロパティへの書き込みの効果（本 spec の 17 項目は正典に書き込みの定めが無い）。
  - 書字方向の決め方そのもの・バルーン定義の読み（`balloon-vertical-canon` ほか完了 spec）・窓の配置（placement 系）。
  - シェルの絵の中の箱（`balloon.名前` ブレス・`\b[名前]`）の寸法や状態。
- **Adjacent expectations**:
  - 書字方向の確定結果は `balloon-vertical-canon` の決めに従う（`vertical_lr` も縦書き・起動時に 1 回決まる）。書き始めの点は `areka-P0-balloon-origin-outside-validrect` の決め（宣言が書ける範囲の外なら書き始めの角へ落とす）に従う。
  - C39 の並走の約束を設計の制約として引き継ぐ: emo-text の actor（`actor_box.rs`・`actor_present.rs`）のファイルを直に書き換えない・`areka-session` にクレートの依存を足さない（文字の側の値は今ある `areka-runtime` の道を通す）。

## Requirements

### Requirement 1: 読める名前と読む道

**Objective:** ゴーストの台本の作者として、自分のバルーンの状態を正典の名前で聞いたときに今の状態の値が返ることを求める。SSP 向けに書いた台本の字数の計算や組み方を areka でもそのまま使えるようにするため。

#### Acceptance Criteria

1. When ゴーストの台本または外の道具が本 spec の 17 項目のいずれかを読んだとき, the areka shall そのゴーストの今の状態から導いた値を返す（導けない場面は Requirement 2 に従う）。
2. The areka shall 同じ名前を、プロパティを読む既存のすべての道（MCP の `get_property`・ゴーストの `\![get,property,…]`・SHIORI の `GetProperty`）で同じ時点に読んだとき同じ値を返す。
3. The areka shall 名前の大文字と小文字の違いを、プロパティの既存の名前の読みと同じく区別しない。
4. If ゴーストの台本が本 spec の 17 項目へ書き込もうとしたとき, the areka shall 現行の「書き込めない正典の名前」の扱い（受け取って記録に警告を残し、値を変えない）を変えない。
5. The areka shall 数の値を前ゼロも空白も無い 10 進の整数の文字で返す（負の数はそのまま `-` を付ける）。
6. The areka shall 本 spec の 17 項目の外の名前（`rect`・`scaling`・`currentmonitor.dpi` ほか）の今の答えを 1 つも変えない。

### Requirement 2: スコープの数え方と値の無い場面

**Objective:** ゴーストの台本の作者として、どのスコープが値を持ち、値が無いときにどう答えるかが決まっていることを求める。無いスコープに作り物の値が返って字数の計算を誤らないようにするため。

#### Acceptance Criteria

1. The areka shall `scope(ID)` の ID を、そのゴーストの中でバルーンの窓を持つスコープ（本体 0・相方 1・3 人目以降 2〜・台本で後から足したスコープを含む）の番号として読む。
2. If 聞かれた ID のスコープがバルーンの窓を持たないとき, the areka shall `currentghost.balloon.scope(ID).*` の 15 項目すべてを値なしで答える（`currentghost.balloon.scope(ID).rect` の今の答え方と揃える）。
3. If ID が負の数・数でない・空のとき, the areka shall 値なしで答える。
4. When ID に前ゼロが付いているとき（例 `scope(00)`）, the areka shall 前ゼロを外した番号と同じ値を返す。
5. While スコープのバルーンの窓は在るが画面に出ていないとき（`\b[-1]` で隠した・相方がまだ話していない）, the areka shall 出ているときと同じ値を返す（`rect` の前例と SSP の答え＝出ていない相方のバルーンにも `count`・`vertical` を答えた、に揃える）。
6. If 項目の値の元がまだ決まっていないとき（例: バルーンの定義がまだそのスコープへ当たっていない・書字方向が決まっていない）, the areka shall その項目を値なしで答え、値を推し量って作らない。
7. The areka shall 値なしの答えを、プロパティの既存の「値なし」と同じ形で返す（MCP は `NG:Cannot find such property name.`・ゴーストの道は既存のプロパティが無いときの失敗）。

### Requirement 3: バルーンの窓の位置 `x`・`y`

**Objective:** ゴーストの台本の作者と自動試験の道具として、バルーンの窓が画面のどこに在るかを 1 つずつの数で読めることを求める。

#### Acceptance Criteria

1. When `currentghost.balloon.scope(ID).x`／`.y` が読まれたとき, the areka shall そのスコープのバルーンの窓の今の左端／上端を返す。
2. The areka shall `x`・`y` の座標の系を `currentghost.balloon.scope(ID).rect` と同じ（主の画面の左上を原点とする、物理の画素の仮想画面の座標）にする。
3. The areka shall 同じ時点に読んだ `x`・`y` を、`rect` の 1 つ目と 2 つ目の数と一致させる。
4. If OS から窓の位置が読めなかったとき, the areka shall `x`・`y` を値なしで答える（`rect` の今の答え方と揃える）。

### Requirement 4: 文字を書ける範囲と書き始めの点

**Objective:** ゴーストの台本の作者として、バルーンの中で文字を書ける幅・高さと書き始めの点を、2.8.83 の正典の意味で読めることを求める。縦書きと横書きで字数の計算を切り替えられるようにするため。

#### Acceptance Criteria

1. The areka shall `validwidth`・`validheight`・`lines` とその `.initial` を **画面の上の向き** を基準に答える（2.8.83 の意味・横書きでも縦書きでも `validwidth` は画面の横の長さ、`validheight` は画面の縦の長さ）。
2. When `validwidth`／`validheight` が読まれたとき, the areka shall そのスコープの今の面のバルーン定義が決める文字を書ける範囲の、書き始めの点に関係のない全体の幅／高さを返す。ここで文字を書ける範囲とは、実際に折り返す範囲（`validrect` を `wordwrappoint` で切った範囲）をいう（例: `validrect` 0,0,436,450・`wordwrappoint.y` 404 の縦書きなら `validheight`＝404）。
3. When 横書きのスコープの `validwidth.initial`／`validheight.initial` が読まれたとき, the areka shall 書き始めの点（`basepos.x`／`basepos.y`）から書ける範囲の右端／下端までの長さを返す。
4. When 縦書きのスコープの `validwidth.initial`／`validheight.initial` が読まれたとき, the areka shall 1 列目の書き始め（`basepos.x`＝1 列目の右端）から書ける範囲の左端までの幅／字送りの書き始め（`basepos.y`）から書ける範囲の下端までの長さを返す。
5. When `basepos.x`／`basepos.y` が読まれたとき, the areka shall そのスコープで実際に使っている文字の書き始めの点（`origin` の宣言が書ける範囲の外にあるときは書き始めの角へ落とした後の点）を、バルーンの画像の左上を原点として返す。
6. The areka shall 本要件と Requirement 5 の長さと点を、バルーンの画像の画素（作者がバルーン定義に書いた数の単位）で、画面の拡大率をかけずに返す（SSP の答えと同じ＝拡大率 150% でも `validwidth` は画像の幅 436）。
7. The areka shall `validwidth.initial` が `validwidth` を、`validheight.initial` が `validheight` を超えない値を返す（全体と `.initial` に同じ書ける範囲を使い、書き始めの点がその範囲の中に在るので）。
8. The areka shall 長さと点の小数を四捨五入して整数で返す。
9. The areka shall SSP の答え（`validheight` は折り返しの位置まで、`validheight.initial` は `validrect` の下端までを測り、`.initial` が全体を超える）を写さず、その違いを `doc/COMPAT_ARCHITECTURE.md` 8 節に登記する。

### Requirement 5: 収まる行数と半角 1 字の幅

**Objective:** ゴーストの台本の作者として、バルーンに収まる行数（縦書きでは列の数）と、標準のフォントでの半角 1 字の幅を読めることを求める。1 行の字数と行数を見積もって台本を組めるようにするため。

#### Acceptance Criteria

1. When 横書きのスコープの `lines` が読まれたとき, the areka shall 書き始めの点から測った長さ（`validheight.initial`）に収まる行の数（そのスコープの今の文字の大きさと行の間隔で丸ごと入る行の数）を返す。areka の表示はスクロールの後も 1 行目を書き始めの点に合わせるので、これが正典の「スクロールの後に見える行数」に当たる。
2. When 縦書きのスコープの `lines` が読まれたとき, the areka shall 書き始めの点から測った幅（`validwidth.initial`）に収まる列の数（今の文字の大きさと列の間隔で丸ごと入る列の数）を返す。
3. When `lines.initial` が読まれたとき, the areka shall `lines` と同じ数を返す（areka の表示ではスクロールの前と後で見える行の数が同じ）。
4. The areka shall 収まる数を、実際の表示が改行（縦書きでは改列）する位置と食い違わない数え方で求める（表示では 3 行入るのに `lines` が 2 を返す、またはその逆を起こさない）。
5. When `char_width` が読まれたとき, the areka shall そのスコープの今の面の標準のフォントで、等幅のフォントなら字の高さの半分、プロポーショナルのフォントなら半角の `A`〜`Z` の幅の平均を、四捨五入した整数で返す。等幅かどうかは `A`〜`Z` の 26 字の幅が全部同じかで決める。
6. The areka shall `lines` が正典の「basepos に関係なく」から離れること（書き始めの点から数える）と、字のインクのはみ出しで表示が 1 行先へ送る分を `lines` に入れないことを、`doc/COMPAT_ARCHITECTURE.md` 8 節に登記する。

### Requirement 6: 書字方向 `vertical`

**Objective:** ゴーストの台本の作者として、自分のバルーンが縦書きかどうかを読めることを求める。`balloon-vertical-canon` の「ゴーストが縦書きを判定して字数の計算を変える」使い方を成り立たせるため。

#### Acceptance Criteria

1. When `currentghost.balloon.scope(ID).vertical` が読まれたとき, the areka shall そのスコープに実際に適用されている書字方向が縦書きなら `1`、横書きなら `0` を返す。
2. The areka shall areka 拡張の `vertical_lr`（縦書き・列送りが左向き）を縦書きとして `1` で返す。
3. The areka shall `vertical` の値を `balloon-vertical-canon` が確定した導出規則（唯一の記述点）と一致させ、別の規則を新しく作らない。
4. If そのスコープの書字方向が決まっていないとき, the areka shall `vertical` を値なしで答える。
5. When 面の切り替え（`\b[ID]`）で、そのスコープの表示に効く書字方向が変わったとき, the areka shall その後に読まれた `vertical` を新しい向きで返す（`vertical` は今の表示に実際に効いている向きといつも一致し、起動時の向きに留めない）。
6. The areka ワークスペース shall `doc/COMPAT_ARCHITECTURE.md` 8 節の「会話中の書字方向切替」の行を、面の切り替えで面の定義から書字方向を解き直す今の事実に書き直す（表示の向きが会話中に変わること自体の良し悪しは本 spec の範囲の外）。

### Requirement 7: 面とバルーンの情報

**Objective:** ゴーストの台本の作者として、今の面の番号・面の数・背景の色・バルーンの名前を読めることを求める。台本からバルーンに合わせた文字の色や語りを選べるようにするため。

#### Acceptance Criteria

1. When `currentghost.balloon.scope(ID).num` が読まれたとき, the areka shall そのスコープについて areka が今持っている面の ID（台本の `\b[ID]` で選ぶ番号と同じ数え方）を返す。起動のときに面 0 を当てるので、`\b` が一度も出ていなければ `0` を返す。`\b[-1]` で隠しても面の ID は変えない。
2. The areka shall まだ出ていないバルーンの `num` に SSP の答え（-1 を符号なしで出した `4294967295`）を写さず、その違いを `doc/COMPAT_ARCHITECTURE.md` 8 節に登記する。
3. When `currentghost.balloon.scope(ID).count` が読まれたとき, the areka shall 今のバルーンがそのスコープで `\b[ID]` によって選べる面の画像の数を返す。
4. When `currentghost.balloon.scope(ID).background.color` が読まれたとき, the areka shall そのスコープの今の面の画像で、透けていない画素（α が 255）のうち最も多い色を `R,G,B`（各 0〜255 の 10 進・`,` でつなぎ空白なし）で返す。α が 255 の画素が 1 つも無い面（全体が半透明のバルーン）では、透明でない画素（α が 0 より大きい）を元の色に戻して数える。同数のときは `(R,G,B)` の小さい方を採る（正典の「最も多い色」と SSP 2.7.81 の書き方に沿う・面の画像を読み込むときに 1 回数える）。
5. When `currentghost.balloon.count` が読まれたとき, the areka shall 今のゴーストでバルーンの窓を持つスコープの数を返す（スコープの番号が飛んでいるとき——例 `\p[5]` だけを足した 0・1・5——は 3 を返し、番号の最大ではない）。SSP は値なしで答える（実装していない）ので、この決めを `doc/COMPAT_ARCHITECTURE.md` 8 節に登記する。
6. When `currentghost.balloon.` の後に `name`・`path`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl` のいずれかが付いた名前が読まれたとき, the areka shall 今のゴーストが使っているバルーンについて、その値を今のバルーンの descript などの一次情報源から返す。
7. The areka shall `currentghost.balloon.path` を、バルーンのフォルダの絶対パスに末尾の `\` を付けた形で返す（SSP の答えと同じ・台本が後ろにファイル名を続けて使える）。
8. If 6 の名前の値が今のバルーンの descript に書かれていないとき, the areka shall 空の文字列を返す（値なしにしない・SSP は descript に無い `homeurl` に空の文字列を答えた）。
9. If 汎用プロパティ名が 6 の名前の外のとき（`sakuraname`・`keroname`・`menu`・`*.bind.menu`・`shiori.変数名` など、バルーンに当てはまらない名前）, the areka shall 値なしで答える。

### Requirement 8: 値の新しさと読みの速さ

**Objective:** ゴーストの台本の作者として、面やバルーンやゴーストが変わった後に読んだ値が新しい状態を表すことを求める。また台本の読みが描画を待って詰まらないことを求める。

#### Acceptance Criteria

1. When 台本の `\b[ID]` で面が切り替わったとき, the areka shall その後に読まれた `num` と、面ごとに決まる項目（`validwidth`・`validheight`・`lines`・各 `.initial`・`basepos.*`・`char_width`・`background.color`・`vertical`）を新しい面の値で返す。
2. When 同じ台本の中で `\b[ID]` の直後にこれらの項目が読まれたとき（例 `\b[2]\![get,property,…,currentghost.balloon.scope(0).validwidth]`）, the areka shall 表示のフレームを待たずに新しい面の値を返す（作者に「`\b` の後は待ってから読む」回り道をさせない）。
3. When バルーンが切り替わったとき（バルーンの切り替えの指示・ゴーストの切り替え・読み直し）, the areka shall その後に読まれた本 spec の 17 項目を新しいバルーンの値で返し、前のバルーンの値を残さない。
4. When ゴーストが切り替わったか読み直されたとき, the areka shall 前のゴーストのスコープの値を新しいゴーストの答えに混ぜない。
5. When スコープが台本で後から足された、または外されたとき, the areka shall その後の読みでそのスコープの有無を反映する。
6. The areka shall 本 spec の 17 項目の読みを、描画のスレッドの処理の終わりを待たずに答える（プロパティの値の置き場の今の約束＝読みの道でほかのスレッドへ問い合わせて待たない、を守る）。
7. When 画面の拡大率だけが変わったとき, the areka shall `x`・`y` を除く本 spec の項目の値を変えない（Requirement 4.6 の単位のため）。
8. When 起動の最初の台本（`OnBoot` ほか）が、起動のときから在るスコープの本 spec の項目を読んだとき, the areka shall 値を返す（バルーンを窓に着ける処理を待って値なしにしない）。
9. When バルーンが切り替わったとき, the areka shall 絵・文字の範囲の定義・本 spec の項目を同じ面（台本が最後に頼んだ面が新しいバルーンに在ればその面、無ければ前の面、それも無ければ面 0）に揃える。

### Requirement 9: 記録と網羅台帳

**Objective:** 開発者として、どの項目が実装され、どこが正典から離れ、誰が持ち主かが文書と台帳から読めることを求める。

#### Acceptance Criteria

1. The areka ワークスペース shall 網羅台帳の本 spec の 17 項目の行を、実装した状態と読み手の在り処・テストの在り処・正典の URL の証拠つきで更新し、行の `転記元` の 8 節の行の位置を今の位置へ直す。
2. The areka ワークスペース shall 網羅台帳で持ち主が本 spec のまま古くなっている行を正しい持ち主へ付け替える（`currentghost.scope.*`・`mousecursor.*`・`seriko.*`・`shelllist.*`・`status`・`currentghost.汎用プロパティ名` の 34 行は `currentghost-property-others`、`currentmonitor` の `rect`・`work`・`primary`・`bpp` の 4 行は `scope-currentmonitor-property`）。付け替えは本 spec で行い、各 spec の着地を待たない。`currentghost-property-others` の brief の「`balloon` 以外の 41 行」の古い書き方も今の数に直す。
3. The areka ワークスペース shall `currentghost.balloon.mousecursor.*` の 4 行の持ち主を `currentghost-property-others` に付け替える（同 spec の brief の範囲「`balloon.scope(ID).*`・`balloon.汎用`・`balloon.count` 以外」に入り、`currentghost.mousecursor.*` と同じ書き込みの性質を持つため）。
4. The areka ワークスペース shall `doc/COMPAT_ARCHITECTURE.md` 8 節の `.vertical` の行と `validwidth`／`validheight`／`lines` の行を「未実装（語彙記録）」から実装の状態へ書き直し、本 spec で決めた正典の沈黙の補い（値の単位と丸め・書ける範囲に折り返しの位置を入れることと SSP の `.initial` の逆転を写さないこと・値の無い場面・背景の色の決め方・`balloon.count` の数え方〔SSP は値なし〕・まだ出ていないバルーンの `num`・`balloon.path` の形と descript に無い名前の空の文字列・同じ台本の中での新しさ）を同じ節に登記する。
5. The areka ワークスペース shall 「実導出は `baseware.*` だけ」と書いたままの説明（例 `crates/areka-sylphya/src/vocab/dotted.rs` の `DOTTED_ROOTS` の文書のコメント）を今の状態に直し、`WritingDirectionDecision::vertical_property_value` の「照会できるようにする」の TODO のコメントを外す。
6. The areka ワークスペース shall `vertical` などの葉の名前を汎用プロパティ名の表（`GENERIC_PROP_NAMES`）へ足さない（正典の汎用プロパティ名ではなく `balloon.scope(ID)` の下の葉であり、語彙は網羅台帳の行と読み手で第一級に持つ——`balloon-vertical-canon` の research 6 節の項目 9 の裁定）。
7. The areka ワークスペース shall シェルの絵の中の箱（`balloon.名前` ブレス・`\b[名前]`）が `balloon.scope(ID)` の scope ではなく本 spec の 17 項目の対象でないことを、同じ 8 節に登記する。

### Requirement 10: 決定論の確かめ

**Objective:** 開発者として、本 spec の値が実機を待たずに決定論のテストで確かめられることを求める。

#### Acceptance Criteria

1. The areka ワークスペース shall 本 spec の 17 項目それぞれについて、値を返す場面と値なしの場面を決定論のテストで確かめる。
2. The areka ワークスペース shall スコープ 2 つ（本体と相方）のゴーストで、縦書きのスコープと横書きのスコープの両方について `vertical` が書字方向の確定結果と一致することを確かめる。
3. The areka ワークスペース shall 縦書きと横書きの両方で、`validwidth`・`validheight`・`lines` とその `.initial`・`basepos.*` が 2.8.83 の画面の上の向きの意味に従うことを、数を決めたバルーン定義で確かめる。
4. The areka ワークスペース shall MCP の `get_property` とゴーストの読みの道が同じ値を返すことを確かめる（前例 `crates/areka/src/mcp/get_property_tests.rs`）。
5. The areka ワークスペース shall 面の切り替え・バルーンの切り替え・ゴーストの切り替え（または読み直し）の後に、前の値が残らず新しい値が返ることを確かめる。
6. The areka ワークスペース shall `lines` が表示の改行（縦書きでは改列）の位置と食い違わないことを、同じ文字の大きさと範囲で表示の側の数と比べて確かめる。
7. The areka ワークスペース shall 面ごとに違う書字方向を書いたバルーンで、面の切り替えの後の `vertical` が表示に効いている向きと一致することを確かめる。
8. The areka ワークスペース shall 同じ台本の中で `\b[ID]` の直後に読んだ値が新しい面の値であることを確かめる。
9. The areka ワークスペース shall `background.color` が透けていない画素のうち最も多い色であることと、`balloon.path` の形・descript に無い名前の空の文字列を、数を決めた素材で確かめる。
10. The areka ワークスペース shall 起動の最初の台本の読みが値を返すこと（8.8）と、バルーンの切り替えの後に絵・定義・本 spec の項目が同じ面に揃うこと（8.9）を確かめる。
11. The areka ワークスペース shall 書き始めの点が範囲の端から 1 行ぶん以上離れたバルーン定義で、`lines` が表示に実際に見える行の数と一致することを確かめる。

## 要件ディスカッションの決め（2026-12-09・推奨案で一括承認）

議題の前に SSP の MCP で測った（`research.md` 11 節）。

1. 長さと点はバルーンの画像の画素・拡大率をかけない・整数は四捨五入（4.6・4.8・5.5）。
2. 書ける範囲は実際に折り返す範囲（`validrect` を `wordwrappoint` で切る）で全体と `.initial` に同じ範囲を使う・SSP の `.initial` の逆転は写さず 8 節に登記（4.2・4.7・4.9）。
3. `background.color` は今の面の画像の透けていない画素で最も多い色・読み込みで 1 回数える（7.4）。
4. `balloon.count` はバルーンの窓を持つスコープの数・SSP は値なしなので 8 節に登記（7.5）。
5. `num` は areka が持つ面の ID（起動で 0・`\b[-1]` で変えない）・SSP の `4294967295` は写さない・`count` は選べる面の画像の数・出ていないバルーンも同じ値（2.5・7.1〜7.3）。
6. 汎用プロパティ名は `name`・`path`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl`・`path` は絶対パスに末尾 `\`・descript に無ければ空の文字列・ほかの名前は値なし（7.6〜7.9）。
7. `vertical` は今の表示に効いている向きにいつも合わせる・8 節の「会話中の書字方向切替」の行を今の事実へ（6.5・6.6・10.7）。
8. 同じ台本の中で `\b[ID]` の直後に読んでも新しい面の値（8.2・10.8）。
9. 台帳の古い持ち主 38 行と `balloon.mousecursor.*` の 4 行は本 spec で今付け替える・相手の brief の数も直す（9.2・9.3）。
10. `GENERIC_PROP_NAMES` に足さない（9.6）。

## 設計ディスカッションで要件へ戻した決め（2026-12-10・推奨案で一括承認）

1. `lines` は書き始めの点から数え、`lines.initial` と同じ数（5.1〜5.3・5.6・10.11）。
2. 起動の最初の台本から値が返る（8.8・10.10）。
3. バルーンの切り替えで絵・定義・プロパティを同じ面に揃える（8.9・10.10）。
4. `background.color` は α 255 の画素が無い面だけ透明でない画素で数える・同数は小さい方（7.4）。
5. `balloon.count` は飛び番でも窓を持つスコープの数（7.5）。
6. `char_width` の等幅は `A`〜`Z` の幅が全部同じかで決める（5.5）。

設計に回したこと（`research.md` 8 節）: 面ごとの値の表の持ち主と置き場と口の形・値を定義から解き直すか文字の層から読むか・`lines` の式・`char_width` の測り場所・面の数の取り方・同じ台本の中での新しさの作り方・C39 の触るファイルの一覧に `areka-runtime` の面の書き手のファイルを足すことの照らし直し。

