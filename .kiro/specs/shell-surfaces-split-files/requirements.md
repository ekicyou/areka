# Requirements Document

## Project Description (Input)

- **困っている人**: シェルの定義を `surfaces.txt` と `surfaces2.txt`・`surfaces3.txt` のようなファイルに分けて書いたシェルの作者と、そのシェルを使うゴーストの利用者。
- **今の状態**: areka はシェルのフォルダの `surfaces.txt` の 1 つだけを読む。分けたファイルに書いた面の定義・`surface.append`・当たり判定・アニメーションは、記録も無く落ちる。SSP は読む。SSP に入っているゴースト `2024_12_iyago` のシェル `master` は、`surfaces2.txt` の `surface.append0-9,11-25` に頭の当たり判定（`collisionex2,頭,polygon,…`）を書いている＝areka ではこの当たり判定が無い見込み。
- **変えたいこと**: 分けた surfaces のファイルを、ukadoc が定める名前と順で探して読み、`surfaces.txt` と合わせて 1 つのシェルの設定として扱う。読む順・同じ面の定義の重なり・別のファイルの `surface.append` を、決定論のテストで固定する。

## Introduction

本 spec は、シェルのフォルダの分けた surfaces のファイル（ukadoc の `surfaces**.txt`・`surfaces***.txt`。以下「分けたファイル」）を探して読み、`surfaces.txt` と 1 つの設定にまとめるための要件を定める。

### 正典の字面（2026-12-23 に ukadoc の MCP で引いた）

- 「surfaces.txt」の「基本の書式」（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#introduction_surfaces.txt）:
  - 「SSPのみ「surfaces***.txt（***は任意の文字列）」という名前のテキストファイルは全て読み込まれ、surfaces.txtと同様に扱われる。読み込み対象となるファイルが複数ある場合、読み込まれる順序はファイル名順となる。」
  - 「なお、複数のsurfaces***.txtを用意した場合、descriptブレスの設定（およびcharset）はそれぞれのファイルに設定する必要がある（逆に言うとそれぞれのファイルで異なる設定が可能）。」
- 「シェル」（https://ukatech.shillest.net/ukadoc-spec/manual_shell.html）: 「surfaces**.txt: SSP専用。」「**には任意の文字列を与えてよい。」「2.01系以降でsurfaces2.txtの名前に対応し、任意の文字列がつけられるようになったのは2.2.57以降。」「機能はsurfaces.txtと同じ。」「互換性を維持しつつSSP専用の機能を使うためのもの。」「このファイルは省略可能。必要な部分のみを追記する形でも問題ない。」
- 「charset,文字コード」（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#charset）: 「SSPにおいて複数のsurfaces***.txtを用意した場合はそれぞれのファイルに設定する必要がある（逆に言うとそれぞれのファイルで異なる設定が可能）。」
- 「descriptブレス記述例」（同 `#introduction_descriptbrace`）: 「SSPで複数のsurfaces***.txtを用意した場合はそれぞれのファイルに設定する必要がある（逆に言うとそれぞれのファイルで異なる設定が可能）。」
- 「version,*」（同 `#version`）: 「既定値: 0」。「animation-sort,ソート順序」（同 `#animation-sort`）: 「既定値: descend」。
- 「surface*ブレスとsurface.append*ブレス」（同 `#caption_surface.append`）: 「surface.appendによる定義は、「既に（surfaceブレス、またはsuface*.pngの存在によって）ある定義」に対してのみ付け加えられる。」「surfaceブレスは定義ファイル（surfaces.txtなど）内でsurface.appendブレスより先に書く必要がある事に注意。」
- 「alias.txt」（同 `#caption_aliastxt`）: 「現在では記述はsurfaces.txtに統合されているが、CROW・SSP共に互換性が保たれているため、別途alias.txtを用意する事も可能である。」

SSP のヘルプで `surfaces`・`二重定義`・`ファイル名順` を引いても、分けたファイルの読む順や足し方の説明は見つからなかった。ただし「起動オプション一覧」（https://ukatech.shillest.net/ukadoc-ssp/functions/option/）の `--dump-error-log` に、測りに使える記述がある: 「SERIKO関連のログには [SERIKO] shell\master\surfaces.txt:Line=12:Surface=10 ... のように定義元のファイル（ゴーストフォルダからの相対パス）と行番号が付く。二重定義のログには、先に定義された位置も (ファイル名:Line=n) として併記される。」

### brief から変わった事実（2026-12-23・`main` の `23fc674` で測り直した）

- **読む順は正典に書いてある**。brief は「正典が黙っている点: 読む順」とするが、上の「ファイル名順」がある。黙っているのは、ファイル名の比べ方の細部と、同じ面の定義が 2 つのファイルにあるときの扱いである。
- **descript ブレスもファイルごとの設定である**。brief は `charset` だけを挙げる。
- 同じ面の番号が 2 つ以上のブレスに出たときの足し方は、1 つのファイルの中について決まっている（`doc/compat-architecture.md` 299 行目。element 定義と当たり判定は両方残す・animation は先に書いた番号が勝つ。SSP 2.9.29 で測った）。
- `ghost-alias-file` は着地した（`crates/areka-emo-present/src/shell_target_alias_file.rs` 51 行・`crates/areka-parsers/src/shell/alias_file.rs` 63 行）。シェルのフォルダの別のファイルを読んで混ぜる前例である。
- （2026-12-23 の時点。今の形は下の「実装の前の突き合わせ」）`crates/areka-emo-present/src/shell_target.rs` は 941 行から 992 行に増えた。`SURFACES_TXT` は 45 行目のまま、開く所は 353 行目から 375 行目に動いた。`crates/areka-parsers/src/shell/decode.rs` は 885 行。
- 網羅台帳の行は `doc/ukadoc-coverage/ledger/assets.toml` の 8215 行目（`ukadoc:manual_shell`）で、注記は 8257 行目から 8227 行目に動いた。`alias.txt` は「読む」に書き換わり、「分割された追加ファイル・surfacetable.txt・makoto.dll・メニュー用の画像を読む経路が無い」が残る。
- **`surfaces.txt` を本番で読む所は、2026-12-23 の時点でも 1 か所**（`load_shell_target_with`・375 行目）。起動と切り替え（`crates/areka-runtime/src/assets.rs`・`scope_build.rs`）、採寸（`crates/areka-placement/src/measure.rs`）、オフラインの書き出し（`crates/areka/src/offline_dump/mod.rs`）は、どれもこの入口を通る。ほかに直に開くのはテストだけで、`tools/` には読む所が無い。
- リポジトリの検体（`vendors/sample_ghost/*.nar`）には、分けたファイルを持つシェルが無い。`2024_12_iyago` は開発者の PC の SSP にだけある。

### 測れていない点と仮の答え

クラウドでは SSP を動かせないので、次の 5 点は**未測定**の仮の答えで書く。実装を始めるときに、開発者の PC で最初に測る。

| # | 正典に書いていない点 | 仮の答え（未測定） | 根拠 | 外れたら直す要件 |
|---|---|---|---|---|
| 1 | ファイル名の比べ方（大文字と小文字・数字・拡張子） | 拡張子を含むファイル名の英字を大文字にそろえ、文字コードの小さい順。`surfaces.txt` を特別扱いしない | 正典の「ファイル名順」。Windows の NTFS がフォルダの一覧を返す並びに近い見込み | 1.4・1.5・5.1 |
| 2 | 同じ面の定義が 2 つのファイルにあるときの足し方 | 1 つのファイルに順に書いたときと同じ | 正典の「surfaces.txtと同様に扱われる」。同じファイルの中は SSP 2.9.29 で測ってある | 2.2〜2.5・5.1 |
| 3 | `animation-sort` をファイルごとに変えたとき、2 つのファイルにまたがる面がどちらに従うか | その面を最初に定義したファイルの設定に従う | 正典の「それぞれのファイルで異なる設定が可能」。追記の側が元の面の重なりを変えると、`surfaces.txt` だけで見たときと絵が変わる | 3.3・3.4 |
| 4 | 前のファイルの `surface.append` が、後のファイルで初めて定義される面に効くか | 効かない | 正典の「既に…ある定義」「先に書く必要がある」をファイルの並びにも当てはめた | 2.4 |
| 5 | 分けたファイルが開けないとき | 警告を残し、読めたファイルで続ける | 正典の「このファイルは省略可能」。`alias.txt` が開けないときと同じ扱い（§8） | なし（測りの結果によらず続ける。SSP と違えば §8 に書く） |

### 話し合いの決め（2026-12-23 開発者・7 件とも推奨案で承認）

1. ファイル名の順は仮の答え 1 のとおり。`surfaces.txt` を特別扱いしない（1.4・1.5）。
2. 同じ面の重なりは、1 つのファイルに続けて書いたときと同じ（仮の答え 2・4。2.2〜2.4）。
3. `animation-sort` は、面を最初に定義したファイルの設定に従う（仮の答え 3。3.3・3.4）。測りで「シェルに 1 つ」と分かったときの小さい形も設計に書く。「アニメーション 1 つずつが、書いたファイルの設定に従う」と分かったときは、設計の骨組みが変わるので、実装を止めて開発者に報告する。
4. 分けたファイルが開けないときは、警告して続ける（仮の答え 5。4.2）。
5. 控えのファイルも除かずに読む（1.1）。
6. ファイルの名前を載せる記録は、今の文言に `surfaces.txt` の名前が入る崩れと、`animation-sort` の記録に限る（3.6・3.7・4.4）。
7. 効かなかった `animation-sort` は、足す先の面の設定と違うときだけ記録する（3.7）。

### 実装の前の突き合わせの決め（2026-12-31 開発者・4 件とも推奨案で承認）

設計の後に `composite-shell`・`shell-tooltip`・`keyframe-definition` が着地したので、`main` の `69fb9a8e7` と突き合わせた。`surfaces.txt` を本番で開く所は、シェル自身の読み（`shell_target.rs`）と、借りる相手の読み（`shell_weave_read.rs`）の 2 か所になった。

8. 借りる相手のシェルの分けたファイルも、同じ決まりで読む。相手の読みの記録は `debug!` にする（2.10・4.10）。
9. 借りたサーフェスの重なりの順は、相手のシェルを単体で使うときの順のままにする（3.3）。
10. 効かなかった `animation-sort` の記録は、自前のサーフェスに限る（3.7）。
11. 上書きの見出しの記録の `file` 欄と、キーフレームの行の記録にも、書かれていたファイルの名前を入れる（4.4）。

## Boundary Context

- **In scope**:
  - シェルのフォルダ直下の `surfaces***.txt` の探し方・読む順・まとめ方。
  - ファイルごとの `charset` と descript ブレス（`version`・`animation-sort`）の扱い。
  - 分けたファイルの読みの記録（どのファイルを読んだか・開けなかったか・どのファイルの崩れか）。
  - 決定論のテスト、`2024_12_iyago` での実機の確かめ、網羅台帳と `doc/compat-architecture.md` §8 の本 spec の行。
- **Out of scope**:
  - `surfacetable.txt`・`makoto.dll`・メニュー用の画像（網羅台帳の同じ注記の残り）。
  - 1 つのファイルの中の書き方の意味を変えること（同じ番号の足し方・描画メソッド・当たり判定の重なり）。
  - `collision-sort` を当たり判定の順に使うことと、その値のファイルごとの扱い（今の areka は値を運ぶだけで、使う所が無い。`doc/compat-architecture.md` 319 行目の決めを変えない）。
  - 読めない行・知らないキーの新しい記録を足すこと（`config-parse-diagnostics` の持ち場）。
  - フォルダの中のフォルダや、ゴースト・バルーンのフォルダの同じ名前のファイルを読むこと。
- **Adjacent expectations**:
  - `alias.txt` の読みと別名の表は、完了 `ghost-alias-file` の決めのまま使う。
  - `keyframe-definition` は着地済み。ファイルにまたがる同じ名前のキーフレームは、本 spec の読む順（Requirement 1）で最後の定義が勝つ。
  - `composite-shell` は同じ読み込みの入口を使う。着地済み。借りた相手のシェルの分けたファイルは 2.10・4.10 のとおり読む。
  - `shell_target.rs` は 990 行で、1 ファイル 1,000 行の上限に近い。足す分を別のファイルに置く制約として設計へ渡す。
  - 本 spec は文書だけのウェーブで進める。網羅台帳の `owner` の登記と文書の直し（Requirement 6）は、実装を始めた後に行う。

## Requirements

### Requirement 1: 分けたファイルを探して、ファイル名の順に読む

**Objective:** As a シェルの作者, I want シェルのフォルダの `surfaces***.txt` が全部、決まった順で読まれること, so that SSP 向けに分けて書いた定義が areka でも効く

#### Acceptance Criteria

1. When シェルを読み込む, the areka shall そのシェルのフォルダ直下にある、名前が `surfaces` で始まり `.txt` で終わる全部のファイルを読む（`surfaces.txt` も、間の文字列が空のものとして含む）。`surfaces_old.txt`・`surfaces - コピー.txt` のような控えらしい名前も除かない。
2. The areka shall 1.1 の名前の判定で英字の大文字と小文字を区別しない。
3. The areka shall 名前が `surfaces` で始まらないファイル（`surfacetable.txt`・`surface0.txt` など）、`.txt` で終わらないファイル（`surfaces2.txt.bak` など）、名前が当てはまるフォルダとシンボリックリンクを、分けたファイルとして読まない。名前がちょうど `surfaces.txt` のフォルダは、今と同じく「在るのに開けない」ものとして 4.3 に従う。
4. When 読むファイルが 2 つ以上ある, the areka shall 拡張子を含むファイル名の英字（ASCII の a〜z）を大文字にそろえて比べ、文字コードの小さい順に読む。そろえた名前が等しいときは、元の綴りの文字コードの小さい順にする（仮の答え 1。例: `surfaces.txt` → `surfaces10.txt` → `surfaces2.txt` → `surfaces_ssp.txt`。数字を数として比べない）。
5. The areka shall `surfaces.txt` の位置も 1.4 の順だけで決める（`surfaces-ssp.txt` は `-` が `.` より前なので `surfaces.txt` より先に読む。仮の答え 1）。
6. The areka shall フォルダの一覧が返る並びに関わらず、同じファイルの組に対して毎回同じ順で読む。
7. When シェルのフォルダに `surfaces.txt` が無く、分けたファイルだけがある, the areka shall 分けたファイルの定義でシェルを組む。

### Requirement 2: 読んだファイルを 1 つのシェルの設定にまとめる

**Objective:** As a シェルの利用者, I want 分けたファイルの定義が `surfaces.txt` の定義と合わさって効くこと, so that 当たり判定・着せ替え・アニメーションが欠けずに動く

#### Acceptance Criteria

1. When 分けたファイルだけに面の定義がある, the areka shall その面を `surfaces.txt` に書いた面と同じに表示できる。
2. When 2 つ以上のファイルが面・別名・カーソル・箱（`balloon.*` ブレス）・お座り位置・ツールチップ・キーフレーム・ほかのシェルから借りる書き方を定義する, the areka shall 読む順に 1 つのファイルへ続けて書いたときと同じ結果にする（仮の答え 2。ファイルごとに分けて扱う設定は Requirement 3 で、崩れの記録と閉じていないブレスの扱いは 4.4・4.5 で定める）。
3. When 同じ番号の面の `surface` ブレスが 2 つのファイルにある, the areka shall 前のファイルの定義へ後のファイルの行を足す。同じ element 番号と collision 番号の行は両方残し、同じ animation 番号は前のファイルの定義を使う（仮の答え 2・1 つのファイルの中の今の決めと同じ）。
4. When `surface.append` が、それより前に読んだファイルの面（同じ番号の画像だけで在る面を含む）を指す, the areka shall その面へ追記する。If その番号の面がまだ無い, then the areka shall 追記せずに今と同じ記録を残し、後のファイルがその面を定義しても追記し直さない（仮の答え 4）。
5. When 同じキャラクターの同じ別名の名前が 2 つのファイルにある, the areka shall 後に読んだファイルの定義を使う。
6. When 同じ名前の別名が `alias.txt` と分けたファイルの両方にある, the areka shall 分けたファイルの定義を使う（`surfaces.txt` と同じ扱い）。
7. The areka shall 数字だけの element の欄がサーフェスと画像のどちらを指すかを、全部のファイルの面の定義を合わせて決める。
8. The areka shall 起動・シェルの切り替え・読み直し・配置の採寸・オフラインの書き出しで、同じシェルのフォルダから同じ面の定義を得る。
9. Where シェルのフォルダに分けたファイルが無い, the areka shall 面・当たり判定・別名・記録を今と同じにする。ただし、知らない `animation-sort` の値の記録は 3.6 の形に変わり、合成のたびに出していた debug の記録は無くす。
10. When 合成シェルが借りる相手のシェルに分けたファイルがある, the areka shall 相手のフォルダの分けたファイルも Requirement 1〜3 のとおり読み、相手を単体で使うときと同じ面の定義から借りる。If 相手の `surfaces.txt` が在るのに開けない, then the areka shall 今と同じく、読めない相手として扱う。

### Requirement 3: `charset` と descript ブレスをファイルごとに扱う

**Objective:** As a シェルの作者, I want 文字コードと descript ブレスの設定が、書いたファイルにだけ効くこと, so that 古い `surfaces.txt` に手を入れずに、新しい書き方のファイルを足せる

#### Acceptance Criteria

1. The areka shall 各ファイルを、そのファイル自身の `charset` の宣言の文字コードで読む。Where 宣言が無い, the areka shall 今の `surfaces.txt` と同じ既定の文字コードで読み、ほかのファイルの宣言を引き継がない。
2. When Shift_JIS の `surfaces.txt` と `charset,UTF-8` の `surfaces2.txt` に日本語の当たり判定の名前がある, the areka shall どちらの名前も文字化けさせずに読む。
3. When ファイルが `animation-sort` を書く, the areka shall その設定を、そのファイルが最初に定義した面にだけ使う。Where ファイルが `animation-sort` を書いていない, the areka shall そのファイルが最初に定義した面に既定の順（`descend`）を使う（仮の答え 3）。部品として置かれた面の中の並びには、表示中の面の設定ではなく、部品の面自身の設定を使う。Where 面がほかのシェルから借りたものである, the areka shall 相手のシェルでのその面の順を使い、合成シェルが行を足しても、面を置き換えても変えない（今と同じ）。
4. When 画像だけで在る面へ `surface.append` が追記する, the areka shall 最初に追記したファイルを、その面を最初に定義したファイルとして 3.3 に当てはめる（仮の答え 3）。
5. The areka shall `version` の宣言と新旧の書式の食い違い・混在の記録を、ファイルごとに判定する（宣言の無いファイルは正典の既定の 0 とする）。旧書式のファイルと新しい書式のファイルが 1 つずつあるだけでは、混在として記録しない。
6. When ファイルが `animation-sort` に知らない値を書く, the areka shall そのファイルの設定を既定の順として扱い、ファイルの名前と値を warn の水準で記録する。
7. When `animation-sort` を書いたファイルが、`surface.append` か同じ番号の `surface` ブレスで、違う順の設定に従う面へ行を足す, the areka shall そのファイルの設定がその面に効かないことを、ファイルの名前とともに、1 回の読み込みにつきファイルごとに 1 行、warn の水準で記録する。Where 2 つの設定が同じ順である、または足す先がほかのシェルから借りた面である, the areka shall この記録を出さない。

### Requirement 4: 読んだファイルと読めなかったファイルを記録する

**Objective:** As a シェルの作者, I want どのファイルがどの順で読まれ、どこが崩れているかを記録から読めること, so that 分けたファイルが効かない原因を記録だけで突き止められる

#### Acceptance Criteria

1. When 分けたファイルを 1 つ以上読んだ, the areka shall 読んだファイルの名前を読んだ順に、1 回の読み込みにつき 1 行、info の水準で記録する。
2. If 分けたファイルが開けない, then the areka shall ファイルのパスと理由を warn の水準で記録し、読めたファイルだけでシェルの読み込みを続ける（仮の答え 5）。
3. If `surfaces.txt` が在るのに開けない, then the areka shall 分けたファイルの有無に関わらず、今と同じく error の水準で記録してシェルの読み込みを失敗にする。
4. When 読んだファイルの中に崩れ（閉じていないブレス・読めない番号など、今の `surfaces.txt` で記録しているもの）がある, the areka shall その崩れがあったファイルの名前を記録に載せ、行の番号はそのファイルの中の番号にする。対象は、今の文言か `file` 欄に `surfaces.txt` の名前が入る記録とする（崩れ・キーフレームの行・ほかのシェルを指す見出し）。違うファイルの同じ行の番号は、別の行として扱う。二重定義・無い面への追記・箱・描けない行・カーソル・文字コードの警告は、今の文言のままとする（ファイルの名前を求めない）。
5. If 前のファイルの最後のブレスが閉じていない, then the areka shall 崩れをそのファイルの中だけに留め、後のファイルの定義を今の書き方どおりに読む。
6. If どのファイルも面を定義せず、面の画像も無い, then the areka shall 今と同じく「面が 1 つも無い」失敗にする。
7. The areka shall 見出しの番号の範囲の幅の合計の上限を、ファイルごとではなくシェル全体で今と同じ 1 つにする。
8. While 採寸のために記録を出さない読み込みをしている, the areka shall 3.6・3.7・4.1・4.2・4.4 の記録を出さない。
9. When 分けたファイルがあるシェルで、面を画像だけで組む、または 4.6 の失敗にする, the areka shall 「`surfaces.txt` が無い」「`surfaces.txt` が面を定義しない」だけを理由に挙げず、読んだファイルのどれも面を定義していないことが分かる記録にする。
10. While 借りる相手のシェルを読んでいる, the areka shall 3.6・4.1・4.2・4.4 に当たる記録を、相手のフォルダとともに debug の水準で残し、相手の中の 3.7 の記録は出さない。

### Requirement 5: 決定論のテストと実機の確かめ

**Objective:** As a 開発者, I want 分けたファイルの読みがテストで固定され、仮の答えが SSP の測りで確かめられること, so that 後の変更で分けたファイルが黙って落ちても気付け、SSP との違いを残さない

#### Acceptance Criteria

1. The areka shall 次の場合を決定論のテストで固定する: 分けたファイルだけにある面・別のファイルの面への `surface.append`・後のファイルで初めて定義される面への `surface.append`・同じ面の定義が 2 つのファイルにある・読む順（1.4 と 1.5 の例の名前・一覧の並びを変えても同じ結果）・ファイルごとの `charset`・ファイルごとの `animation-sort`（部品の面と、効かない設定の記録を含む）・`surfaces.txt` が無い・分けたファイルが開けない・崩れの記録のファイル名・`alias.txt` との重なり・借りる相手の分けたファイル・違うファイルの同じ行の番号に在るキーフレームの行・ツールチップの読む順。
2. The areka shall 各テストを、分けたファイルを読まなかったら落ちる形にする。
3. When 実装を始める, the 開発者 shall 仮の答え 1〜5 を、名前と重なりを選んで作った測り用のシェルを SSP のオフラインの書き出し（`--offline-dump`・`--dump-error-log`）で読ませて測り、外れた点は表の「外れたら直す要件」とテストの期待を直してから実装する。
4. When `2024_12_iyago` のシェル `master` を areka で読み込む, the areka shall `surfaces2.txt` の `頭` の当たり判定が、`surface.append` の指す面で返ることを示す証跡（areka の MCP の答えかログ）を、`surfaces.txt` の当たり判定と重ならない点で残す（重なる所で返る名前は SSP と逆になる。`doc/compat-architecture.md` 319 行目）。
5. The 測りと実機の確かめ shall 検体の写し・実機の根・一時フォルダをワークツリーの `target\` の下だけに置き、`2024_12_iyago` をリポジトリに入れない。

### Requirement 6: 正典の網羅の記録

**Objective:** As a 開発者, I want 網羅台帳と互換の方針の文書が本 spec の着地後の状態を示すこと, so that 分けたファイルの何が満たされ、SSP と何が違うかを文書だけで読める

#### Acceptance Criteria

1. When 本 spec の実装が着地する, the 網羅台帳 shall シェルのページの行（`ukadoc:manual_shell`）の注記から「分割された追加ファイルを読む経路が無い」を外し、`surfacetable.txt`・`makoto.dll`・メニュー用の画像の分は残す（ページ全体を指す行なので状態は変えない）。
2. When 本 spec の実装が着地する, the 網羅台帳 shall `charset,文字コード`・`version,*`・`animation-sort,ソート順序` の行の注記を、ファイルごとの扱いに合わせて直す。
3. When 本 spec の実装が着地する, the 互換の方針の文書（`doc/compat-architecture.md` §8） shall 仮の答え 1〜5 の点の決めを、SSP で測った結果か、測れなかった理由とともに記す。
4. The 網羅台帳と §8 の直し shall 本 spec の行だけに留める。
