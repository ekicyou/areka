# Requirements Document

> コードの事実は 2026-12-23 に作業ブランチ（`23fc674`・元の main は `4a5ba9dd`）で読んで確かめた。この版は Linux 上で書いたので、Windows でのビルド・テスト・実機の動きは確かめていない。
> 正典は同じ日に ukadoc の MCP で全文を引いた。正典が黙っている点と brief が決めていない点は、本文で【仮定 n】と書き、末尾の「OPEN QUESTIONS」に理由と一緒に並べた。要件ディスカッションで決める。

## Project Description (Input)

- **誰が困っているか**: 窓の重なり順をプロパティ `currentghost.seriko.zorder` で読み書きするゴーストの作者。
- **今どうなっているか**: areka はタグ `\![set,zorder,…]`・`\![reset,zorder]` とシェルの descript の `seriko.zorder` で重なり順を決められる。プロパティは持たず、読むと値なし、書くと警告を残して捨てる。
- **何を変えるか**: 今の設定を ukadoc の書式で読めるようにし、書いた値で設定を丸ごと置き換えられるようにする。詳細は `brief.md`（最後の節「2026-12-23 棚卸60の再測定」が現在の前提）。

## Introduction

### 用語

- **組**: 前後の順を決めた窓の並び 1 本。正典の「グループ」。
- **台本の組**: タグ `\![set,zorder,…]` で作った組。
- **descript の組**: シェルの descript の `seriko.zorder` で作った組。多くても 1 つ。
- **数字の形**: `0,1` のようにスコープ ID だけを並べる書き方。1 つの数字が、そのスコープのバルーンの窓とキャラクターの窓の両方を指す。
- **明示の形**: `s0,b0` のように窓を 1 枚ずつ並べる書き方。`s` がキャラクターの窓、`b` がバルーンの窓を指す。
- **前後の形**: `front,0,1;back,3` のように最前面側と最背面側を書く書き方（SSP 2.9.35 から）。
- **今の設定**: areka が受け付けた指定を全部当てた後の組の並び。窓がまだ無くて、画面の窓へはまだ当てていない指定も含む。「効いている組」は、今の設定に入っている組を指す。
- **補った窓**: 明示の形でスコープの片方の窓だけが書かれたとき、areka が組に加えたもう片方の窓。

### 正典（ukadoc）

`currentghost.seriko.zorder`（id `ukadoc:list/propertysystem/property-system/currentghost.seriko.zorder`・SSP 2.8.78／2.9.35）の定めは次のとおり。

| 点 | 正典の定め |
|---|---|
| 読む書式 | 組の中はカンマ区切り、組どうしはセミコロン区切り。手前にあるものから並べる |
| 数字の形 | `0,1;2,3` のように数値だけが返る |
| 明示の形 | `s0,b0,s1;s2,b2` のように短縮形で返る |
| 前後の形 | `front,0,1;back,3` のように返る。片方だけならその分だけが返る |
| 設定が無いとき | 値なし |
| 書き込み | 「同じ書式で現在の設定を完全に置き換える」 |
| 空文字列 | 「空文字列を書き込むとすべてのZオーダー設定が解除される」 |
| 書き戻し | 「読み取った値をそのまま書き戻せば元の状態を再現できる」 |
| 要素が足りない組 | 「要素が2つ未満のグループは無視される(front・backは1つでもよい)」 |
| 形の混在 | 明示の形と数字の形は混ぜられない。前後の形をほかの形と混ぜると「後に書いたほうの指定になる」 |

関係するほかの項目の定めは次のとおり。

- `\![reset,zorder]`（id `ukadoc:list/sakura-script/surface/bang-reset-zorder`）は「descriptであらかじめ指定された分にリセットする」。
- `\![set,zorder,…]`（id `ukadoc:list/sakura-script/surface/bang-set-zorder-ID-ID`）の指定は「ゴースト終了まで有効」。前後の形には、末尾への追加・位置の移動・ほかの形からの切り替えという、今の組とは別の決まりがある。
- descript の `seriko.zorder`（id `ukadoc:descript/shell/descript-txt/seriko.zorder`）は、シェルに無ければゴーストの descript.txt の値を使う。
- 兄弟の `currentghost.seriko.sticky-window` は、使用済みのスコープ ID を含む組も無視すると書く。`zorder` の項はこの場合に黙っている。

### 今の areka で確かめた点

1. **プロパティは無い。** 読むと値なし、書くと「書けない正準の語彙」として断る。この状態を `crates/areka-placement/src/zorder_property_deferral_tests.rs` が固定している。
2. **`\![reset,zorder]` は descript の組を残す。** 台本の組だけを落とす（`crates/areka-placement/src/zorder_group_ledger.rs` の `reset_to_descript`）。台本から descript の組まで消す手段は今どこにも無い。
3. **シェルの切り替えは台本の組を残し、descript の組だけを取り替える**（同じファイルの `rebase_descript`）。台本の組とスコープが重なる descript の組は作らずに覚えておき、`\![reset,zorder]` で作る。
4. **書かれた形を覚えていない。** 数字の形は読んだ時点で窓 2 枚に広げられ、明示の形で補った窓も書かれた窓と区別されない（同じファイルの `parse_zorder_tokens`）。`0,1` と `b0,s0,b1,s1` は同じ中身になるので、正典の書式で返すには書かれた形を覚える必要がある。
5. **形の違う組が並ぶことがある。** 組を足すときに調べるのはスコープの重なりだけなので、descript が `1,0`、タグが `b2,s2,b3,s3` という状態になれる（同じファイルの `try_add_tag_group`）。
6. **指定は窓が出るまで預かる。** 窓がまだ無い間に届いたタグは捨てず、窓が出た時に届いた順で当てる（`crates/areka-runtime/src/frame/zorder_drain.rs` の `run_zorder_drain_phase`）。
7. **タグと descript は前後の形を受けない。** `front`・`back` は読めない語として指定全体を断る。引き受ける spec も無い。
8. **ゴーストの descript.txt の `seriko.zorder` は読まない**（`crates/areka-placement/src/config.rs` の `build_placement_config`）。

## Boundary Context

- **In scope**:
  - `currentghost.seriko.zorder` の読み（数字の形・明示の形）。
  - `currentghost.seriko.zorder` への書き込み（丸ごとの置き換え・空文字列での解除・採れない値の扱い）。
  - 書いた後のタグ・`\![reset,zorder]`・シェルの切り替えとの関係。
  - 先送りを固定しているテストと、互換の記録・調査台帳の書き換え。`zorder-chain-residue` の B-4 のうち、完了 spec `areka-P0-scope-zorder-pinning` の要件 13.3・13.4 の分を含む。
- **Out of scope**:
  - 前後の形（`front`・`back`）。タグ・descript・プロパティのどれでも扱わない【仮定 1】。
  - ゴーストの descript.txt の `seriko.zorder` を読むこと【仮定 9】。
  - タグと descript の今の読み方・断り方・補い方・組どうしの前後の決め方。
  - 窓を実際に並べて保つ仕組み。
  - ほかの `currentghost.*` のプロパティ（`currentghost.seriko.sticky-window` を含む）。
- **Adjacent expectations**:
  - プロパティを読む道（`\![get,property,…]`・`%property[…]`・SHIORI の `GetProperty`・MCP の `get_property`）と書く道（`\![set,property,…]`・SHIORI の `SetProperty`・MCP の `set_property`）は、今ある決まりのまま使う。値を台本のどの時点で読むか、値を `"…"` で囲まないとカンマで切れることも、この決まりに含む。
  - 重なり順の設定が変われば、窓の並べ直しは今の仕組みがタグのときと同じに行う。

## Requirements

### Requirement 1: 今の設定を読む

**Objective:** As a ゴーストの作者, I want 今の重なり順の設定を正典の書式で読みたい, so that 設定を確かめたり、覚えておいて後で戻したりできる

#### Acceptance Criteria

1. When `currentghost.seriko.zorder` が読まれたとき, the areka shall 今効いている組の全部を、組の中はカンマ区切り、組どうしはセミコロン区切りにした 1 つの文字列で返す。
2. The areka shall 組の中の要素を手前から順に、組どうしも手前から順に並べて返す（descript の組があれば先頭、続いて台本の組を作られた順に並べる）。
3. While 効いている組がどれも数字の形で書かれているとき, the areka shall スコープ ID の数値だけを並べて返す（例 `0,1;2,3`）。
4. While 効いている組がどれも明示の形で書かれているとき, the areka shall `s`・`b` とスコープ ID の短縮形で返す（例 `s0,b0;b1,s1`）。`surface0`・`balloon0` と書かれた要素も短縮形で返す。
5. The areka shall 明示の形の組では書かれた窓だけを返し、補った窓を載せない【仮定 3】（例 `s0,b0,s1` と書かれた組は `s0,b0,s1` を返す）。
6. While 数字の形の組と明示の形の組が両方効いているとき, the areka shall 数字の形の要素 `N` を `bN,sN` に直し、全部の組を明示の形で返す【仮定 4】。
7. If 効いている組が 1 つも無いとき, then the areka shall 値なしで答える。
8. The areka shall 画面にまだ窓が無いスコープも、組に書かれていれば省かずに返す。
9. The areka shall スコープの重なりのために作られなかった descript の組を、返す値に載せない。

### Requirement 2: 値を書いて設定を置き換える

**Objective:** As a ゴーストの作者, I want 値を 1 つ書くだけで重なり順の設定を丸ごと入れ替えたい, so that 前に何が設定されていても、決まった並びにできる

#### Acceptance Criteria

1. When `currentghost.seriko.zorder` に Requirement 3 で断られない値が書かれたとき, the areka shall descript の組と台本の組を全部外し、書かれた組だけを効かせる。
2. The areka shall 書かれた組の要素をタグ `\![set,zorder,…]` と同じ決まりで読む（語の大小文字を区別しない・前後の空白を落とす・片方の窓だけが書かれたスコープには残りの窓を補う）。
3. The areka shall 先に書かれた組ほど手前に置く。
4. When 空文字列が書かれたとき, the areka shall descript の組も含めて全部の組を外す【仮定 2】。
5. When 読んだ値がそのまま書き戻されたとき, the areka shall 窓の前後の順を読んだ時と同じにし、もう一度読まれたら同じ文字列を返す。
6. If 書かれた値が今の設定と同じ並びになるとき, then the areka shall 窓を並べ直さない。
7. While 画面にまだゴーストの窓が無いとき（ゴーストの起動の直後を含む）, the areka shall 書き込みを捨てずに受け付け、窓が出た時に窓の並びへ当てる。
8. The areka shall 書き込みの効き目を、書いた先のゴーストの窓だけに限る。

### Requirement 3: 採れない値の扱い

**Objective:** As a ゴーストの作者, I want 書き間違えた値で今の並びが壊れず、理由が記録に残ってほしい, so that 何を直せばよいか分かる

#### Acceptance Criteria

1. If 要素が 2 つ未満の組（空の組を含む）が値に含まれるとき, then the areka shall その組だけを無視し、残りの組を採る。
2. If 前に書かれた組で使われたスコープ ID を含む組が値に含まれるとき, then the areka shall その組だけを無視し、残りの組を採る【仮定 5】。
3. If 数字の形の要素と明示の形の要素が 1 つの値に混ざっているとき, then the areka shall 値の全体を断る。
4. If 読めない要素、または 1 つの組の中に同じ窓を指す要素が 2 つあるとき, then the areka shall 値の全体を断る【仮定 6】。
5. If `front` または `back` が値に含まれるとき, then the areka shall 読めない要素と同じく値の全体を断る【仮定 1】。
6. If 空文字列でない値から採れる組が 1 つも残らないとき, then the areka shall 値の全体を断る【仮定 7】。
7. When 値の全体が断られたとき, the areka shall 今の設定と窓の重なりを変えない。
8. When 組が無視された、または値の全体が断られたとき, the areka shall 書かれた値と理由を、タグの指定を断ったときと同じ水準で記録に残す。
9. When 値の全体が断られたとき, the areka shall 答えを返す道（SHIORI の `SetProperty`・MCP の `set_property`）へ、書けなかったことが分かる答えを返す。
10. When 値の全体が断られたとき, the areka shall 台本の残りの再生を続け、利用者への知らせを出さない。
11. The areka shall 3〜5 の判定を、1・2 で無視する組も含めた値の全体に対して先に行う（例 `s0,b0;2` は形の混在として全体を断る）。

### Requirement 4: 書いた後のタグ・解除・シェルの切り替え

**Objective:** As a ゴーストの作者, I want プロパティとタグを混ぜて使っても結果が決まっていてほしい, so that 台本の書いた順のとおりに窓が並ぶ

#### Acceptance Criteria

1. The areka shall プロパティで書かれた組を台本の組として扱い、ゴーストが終わるまで効かせる。次の起動へは持ち越さない。
2. When プロパティの書き込みの後にタグ `\![set,zorder,…]` が実行されたとき, the areka shall 書かれた組を残したまま、タグの組を今の決まりで足す（使用済みのスコープを含むタグは断る）。
3. When 空文字列が書かれた後に、descript の組にあったスコープがタグで指定されたとき, the areka shall そのスコープを空いているものとして受け付ける。
4. When プロパティの書き込み（空文字列を含む）の後に `\![reset,zorder]` が実行されたとき, the areka shall 書かれた組を外し、今のシェルの descript の組を効かせる。
5. When プロパティの書き込み（空文字列を含む）の後にシェルが切り替えられたとき, the areka shall 書かれた組を残し、新しいシェルの descript の組を今の決まりで効かせる（スコープが重なるなら作らず、`\![reset,zorder]` で作る）【仮定 8】。
6. When 1 つの台本にプロパティの書き込みと重なり順のタグが両方あるとき, the areka shall 台本に書かれた順に当てる。

### Requirement 5: 読む道・書く道との約束

**Objective:** As a ゴーストの作者と外の道具の開発者, I want どの道から読み書きしても同じ結果になってほしい, so that 道ごとの違いを覚えずに済む

#### Acceptance Criteria

1. The areka shall `\![get,property,…]`・`%property[…]`・SHIORI の `GetProperty`・MCP の `get_property` のどれで読まれても、同じ設定に対して同じ値を返す。
2. The areka shall `\![set,property,…]`・SHIORI の `SetProperty`・MCP の `set_property`（層を省いたとき）のどれで書かれても、同じ値を同じに扱う。
3. The areka shall プロパティ名の半角英字の大小を区別しない。
4. When 同じ台本でプロパティの書き込みの後に `\![get,property,…]` が再生されたとき, the areka shall 書いた後の値を返す（断られたなら書く前の値を返す）。
5. When タグ・`\![reset,zorder]`・シェルの切り替えで設定が変わったとき, the areka shall その指定を受け付けた時点より後の読みに、変わった後の設定を返す。
6. While 読み取りだけの走り（`readonly-mode`）のとき, the areka shall 書き込みを効かせる。この値はファイルに残らないためである。
7. The areka shall 読み書きの返事を待つ間も、窓の描画と入力への応答を止めない。
8. The areka shall ほかのプロパティの読み書きの答えを変えない。

### Requirement 6: 記録とテストの書き換え

**Objective:** As a 互換ベースウェアの保守者, I want 「提供しない」と書いた記録とテストを実際の動きに合わせたい, so that 後の作業者が古い前提で判断しない

#### Acceptance Criteria

1. When 本機能の実装が着地するとき, the 互換の記録（`doc/COMPAT_ARCHITECTURE.md` 8 節）shall 「本リリースでは提供しない」とした行と所有の相互参照の行を、読み書きを提供する内容へ改める。
2. When 本機能の実装が着地するとき, the 互換の記録 shall 正典が黙っている点について要件ディスカッションで決めた扱いを、理由と一緒に載せる。
3. When 本機能の実装が着地するとき, the 調査台帳（`doc/ukadoc-coverage/ledger/property.toml`）shall `currentghost.seriko.zorder` の行の状態と注記を実際の動きに合わせ、前後の形を扱わないならそのことを書く。
4. When 本機能の実装が着地するとき, the テスト shall この名前を提供しないことを固定する検査をやめ、読み書きの結果を固定する検査に替える。
5. When 本機能の実装が着地するとき, the MCP の道具の説明（`doc/ssp-mcp/areka-tools.md`）shall 名前で書ける値の一覧と `set_property` の答えの表を、実際の動きに合わせる。
6. The テスト shall 数字の形・明示の形・両方が並ぶ状態のそれぞれで、読んだ値を書き戻しても並びと読める値が変わらないことを、実際の画面を使わずに確かめる。
7. The 実機での確かめ shall Windows で、書き込みの後に窓が書かれた順に並ぶこと、空文字列で並びの固定が外れること、`\![reset,zorder]` で descript の並びへ戻ることを見る（この版では未実施）。

## OPEN QUESTIONS

番号は本文の【仮定 n】と同じである。

1. **前後の形（`front`・`back`）を本 spec が持つか。**
   - 仮定: 持たない。書かれたら値の全体を断る。タグ・descript・プロパティをまとめて扱う別の spec を起票する。
   - 理由: 正典は前後の形に、末尾への追加・位置の移動・ほかの形からの切り替え・書かれていないスコープの並べ方を定めており、今の「組を足す・重なりは断る」とは別の決まりが要る。プロパティだけが受けても、タグと descript で作れない状態を作るだけになる。brief の見積もりは、持たなければ 8〜11、持てば 12〜15。
   - 注意: 持たない間は正典の 2.9.35 の分が欠ける。今、引き受ける spec は無い。
2. **空文字列で descript の組も外すか。**
   - 仮定: 外す。その後の `\![reset,zorder]` で descript の組へ戻る。
   - 理由: 正典は「すべてのZオーダー設定が解除される」と書き、`\![reset,zorder]` の「descriptであらかじめ指定された分にリセットする」と書き分けている。今の areka には台本から descript の組まで外す手段が無いので、新しく足すことになる。SSP の実際の動きは確かめていない。
3. **補った窓を読んだ値に載せるか。**
   - 仮定: 載せない。
   - 理由: 正典の例 `s0,b0,s1;s2,b2` は、スコープ 1 の `s1` だけを載せている。代わりに載せる案なら、書かれた窓を別に覚えずに済む。どちらでも書き戻せば同じ並びになる。
4. **数字の形と明示の形の組が並んでいるときの返し方。**
   - 仮定: 全部を明示の形にそろえて返す。
   - 理由: 正典は 2 つの形を混ぜられないと書くが、今の areka のタグは形の違う組を受ける。混ざったまま返すと、書き戻しが断られて「書き戻せば元の状態を再現できる」に反する。タグの側で形の違う組を断る案もあるが、今動いている台本の結果が変わる。
5. **使用済みのスコープ ID を含む組の扱い。**
   - 仮定: その組だけを無視する。
   - 理由: `zorder` の項は黙っているが、兄弟の `currentghost.seriko.sticky-window` の項は無視すると書く。タグも、そのタグだけを断って前の組を残す。
6. **読めない要素や同じ窓の重複があるときの扱い。**
   - 仮定: 値の全体を断り、今の設定を残す。
   - 理由: 正典は黙っている。タグは指定の全体を断る。その組だけを無視する案では、1 文字の書き間違いで残りの組だけに置き換わり、書いた並びと違う結果になる。
7. **`0` のように、採れる組が 1 つも残らない値の扱い。**
   - 仮定: 断って今の設定を残す。
   - 理由: 正典の「無視される」と「完全に置き換える」を続けて読むと、全部外れるとも読める。全部外す書き方は空文字列として別にあるので、書き間違いで設定が消えない方を採った。
8. **空文字列で外した後にシェルを切り替えたとき。**
   - 仮定: 新しいシェルの descript の組を効かせる。
   - 理由: 今のシェルの切り替えは、台本の組を残して descript の組だけを取り替える。外した状態を保つ案では、「外した」ことを別に覚える決まりが要る。
9. **ゴーストの descript.txt の `seriko.zorder` を読むか。**
   - 仮定: 本 spec では読まない。前後の形と同じ別の spec へ渡す。
   - 理由: 正典はシェルに無ければゴーストの値を使うと書くが、areka はシェルの値だけを読む。プロパティの読み書きとは別の欠けである。今回の調査で見つけた。
10. **MCP の `set_property` で `ghost` 以外の層を指定されたとき。**
    - 仮定: 要件では決めず、層を省いたとき（`ghost`）だけを Requirement 5.2 で定めた。
    - 理由: 重なり順の設定はゴーストに 1 つで、層ごとに分けて持つ値ではない。断るか、層を無視して書くかを決める必要がある。
