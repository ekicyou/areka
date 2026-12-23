# Requirements Document

## Project Description (Input)
シェルの作者は、バルーンを左・右・頭上・足元のどこに出すかで違うずらし量を descript.txt に書ける（`balloon.offsetx`・`balloon.offsety` の後ろに方向の 1 文字）。surfaces.txt の surfaceブレスには、サーフェスごとのずらし量も書ける。areka はどちらも読まず、記録も出さない。そのため、これらを書いたシェルでは、バルーンが作者の決めた位置に出ない。

今の areka が読むのは、接尾辞の無い descript のずらしだけである。`\![set,balloonalign]` で向きを変えても、`\![set,balloonoffset]` で `@` の相対の指定をしても、基準はこの 1 組のまま変わらない。網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の 10 行は `status = "absent"`（優先度 A2）である。

方向つきの綴りと surfaces.txt の綴りを読み、ukadoc の探す順と優先で軸ごとに 1 つの値を選び、バルーンをその位置に出すようにする（件 1）。あわせて、頭上・足元に出すときの縦の基準が SSP と違うという記録を調べ直し、基準をどうするかを決める（件 2）。

## Introduction

区分は C（ukadoc の拾い残し）、版は「いつか」である。上流の `balloon-script-offset-align`（台本の 2 つの命令）は着地済みで、この spec はその基準になる値の選び方を置き換える。

この文書は文書だけのウェーブで書いた。SSP の測りは行っていない。ukadoc が黙っている点には**仮の答え**を置き、「SSP で測る点」の表に、測り方と、外れたときに変わる要件を並べた。測りは実装の最初に行う。

用語:
- **ずらし**: `balloon.offsetx`・`balloon.offsety` の族の値。x と y の 2 軸がある。
- **方向**: バルーンを出す所。左・右・頭上・足元の 4 つ。
- **接尾辞**: ずらしの綴りの後ろに付く方向の 1 文字（`l`・`r`・`c`・`b`）。
- **面の値**: surfaces.txt の surfaceブレスに書かれた、そのサーフェスだけのずらし。
- **選んだ値**: 要件 3 の決まりで、スコープ・軸・方向ごとに 1 つに決まったずらし。
- **台本の基準点・台本の向き・利用者のずらし・押し戻しの関門**: 完了 spec `balloon-script-offset-align` の `requirements.md` の用語と同じ。
- **【仮】**: 仮の答えに基づく要件。

ukadoc の逐語の抜き書きは `brief.md` の「ukadoc の定め」にある。以下の要件で使う文だけを再掲する。
- 探す順（descript・surfaces.txt とも）: 「offsetxb が無い時: offsetxc → offsetx の順に探す。」「offsetxc / offsetxl / offsetxr が無い時: offsetx を使う。」「X座標とY座標はそれぞれ独立に決まる。」
- ファイルの優先: 「ここで書いた値は、シェルのdescript.txtに書いた**同名の値**より優先される。」（surfaces.txt）、「シェル側に書かれていればシェル側が優先され、書かれていなければゴースト側の値が使われる。」（descript.txt）
- 縦の 0 の位置（surfaces.txt の `balloon.offsety` の既定値）: 「頭上に出す時：バルーンの下端と、サーフェスの上端が揃う位置」「足元に出す時：バルーンの上端と、サーフェスの下端が揃う位置」（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#balloon.offsety>）

## Boundary Context

- **In scope**:
  - descript.txt（シェルとゴースト）の接尾辞つきの綴りの読み。
  - surfaces.txt の surfaceブレスのずらしの読み（`sakura.`・`kero.`・接頭辞なし・`offset.x`／`offset.y`）。
  - 1 つの値の選び方と、バルーンを置くすべての場面への反映。
  - サーフェスが替わったときの選び直しと、利用者のずらし・位置の記憶との関係。
  - `\![set,balloonoffset]` の `@` の基準と、`\![set,balloonalign]` で向きを変えたときの値。
  - 頭上・足元の縦の基準の決め（件 2）。
  - 記録・決定論のテスト・網羅台帳・`doc/COMPAT_ARCHITECTURE.md` §8・SSP の測り。
- **Out of scope**:
  - 方向の決め方（`balloon.alignment`・`windowposition.x` のキーワード・`\![set,balloonalign]` の受け口・`none` のときの左右の判定）と、右に出すときの符号の決まり。
  - 押し戻しの関門の決まりと、見る画面の選び方。
  - バルーン側の `windowposition` の調整量（今のまま後から足す）。
  - 倍率の値と、拡大率が変わったときの利用者のずらしの換算の不具合（`balloon-offset-rescale-fix`）。
  - surfaces.txt の `point.basepos`（`surfaces-basepos`）。
  - シェルの中に描くバルーン（窓を持たない箱）の位置。
  - ukadoc に無い綴り（surfaces.txt の `char*.balloon.offsetx`、`offset.xl` など）。
- **Adjacent expectations**:
  - スコープ 2 以降の窓は完了 spec `extra-character-windows` が作る。この spec は、窓のあるスコープすべてに同じ選び方を使う。
  - `balloon-window-keyframe` は、バルーンの恒久の位置に途中のずれを足す。この spec の選んだ値は恒久の位置に入る。
  - `balloon-offset-rescale-fix` は台本の値の置き直しと同じ所を直す。先に設計が `main` に入った方の決めに、後の方が従う。
  - `surfaces-basepos` は同じ surfaceブレスの別の行を読む。

## Requirements

### Requirement 1: descript.txt の方向つきの綴りの読み
**Objective:** As a シェルの作者, I want descript.txt に方向ごとのずらしを書けること, so that バルーンを出す所に合わせて位置を決められる

#### Acceptance Criteria
1. The areka shall シェルとゴーストの descript.txt から、`balloon.offsetx`・`balloon.offsety` と、それぞれの後ろに `l`・`r`・`c`・`b` を付けた綴り（合わせて 10）を、スコープごとに読む。
2. The areka shall スコープ 0 の綴りを `sakura.`、スコープ 1 を `kero.`、スコープ 2 以降を `char<番号>.` の接頭辞で読み、`char0.` を `sakura.`、`char1.` を `kero.` の別名として扱う。
3. When 1 つのファイルに同じ綴りが正典の接頭辞（`sakura.`・`kero.`）と別名（`char0.`・`char1.`）の両方で書かれているとき, the areka shall 正典の接頭辞の値を使う（接尾辞の無い綴りの今の決まりと同じ）。
4. If ずらしの値が整数として読めないとき, then the areka shall その綴りを書かれていないものとして扱い、要件 3 の順で次の候補を探し、警告を記録する。【仮】

### Requirement 2: surfaces.txt のずらしの読み
**Objective:** As a シェルの作者, I want サーフェスごとにバルーンのずらしを書けること, so that 立ち姿や大きさの違うサーフェスでもバルーンを合う位置に出せる

#### Acceptance Criteria
1. The areka shall surfaces.txt の surfaceブレスから、`sakura.`・`kero.`・接頭辞なしの 3 通りについて、要件 1.1 と同じ 10 の綴りを読む。
2. The areka shall `offset.x` を接頭辞なしの `balloon.offsetx`、`offset.y` を接頭辞なしの `balloon.offsety` として読む。
3. The areka shall `sakura.` の値をスコープ 0 だけに、`kero.` の値をスコープ 1 だけに、接頭辞なしの値をすべてのスコープに使う（スコープ 2 以降は ukadoc の「本体・相方問わず」を広げて読む）。【仮】
4. When surfaceブレスの見出しが複数の番号や範囲を指すとき, the areka shall そのブレスの面の値を、指されたサーフェスすべてに当てる。
5. When `surface.append` のブレスに面の値があるとき, the areka shall ほかの定義と同じ条件で、既にあるサーフェスへ付け加える。
6. When 同じサーフェスに同じ綴り（要件 2.7 の 2 つの書き方は別の綴りと数える）が 2 回以上書かれているとき（`surface.append` を含む）, the areka shall 後に書かれた値を使う（`point.osuwaripos` の決まりと同じ）。
7. When 同じサーフェスに `balloon.offsetx` と `offset.x` の両方があるとき（y も同じ）, the areka shall 書かれた順にも、別のブレス（後の `surface.append` など）かどうかにもよらず `balloon.offsetx` を使い、使わなかった値を記録する。【仮】
8. If surfaces.txt に `offset.x`・`offset.y` へ接尾辞を付けた綴り（`offset.xl` など）があるとき, then the areka shall その行をずらしとして使わず、警告を記録する。【仮】
9. If 面の値が整数として読めないとき, then the areka shall その行だけを書かれていないものとして扱い、警告を記録する。

### Requirement 3: 1 つの値の選び方
**Objective:** As a シェルの作者, I want どの綴りが使われるかが ukadoc の書くとおりに決まること, so that SSP 向けに書いたシェルが areka でも同じ位置にバルーンを出す

#### Acceptance Criteria
1. The areka shall スコープごと・軸ごとに独立して、今の方向に合う 1 つの値を選ぶ。
2. The areka shall 接尾辞を、左は `l` → なし、右は `r` → なし、頭上は `c` → なし、足元は `b` → `c` → なし、の順に探す。
3. The areka shall 1 つの接尾辞の中で、面の値 → シェルの descript.txt → ゴーストの descript.txt の順に探し、どれにも無いときだけ次の接尾辞へ進む（接尾辞の順をファイルの順より先に見る。ukadoc の「同名の値より優先される」は、綴りごとの上書きと読める）。【仮】
4. When 面の値の中で同じ綴りがスコープの接頭辞つき（`sakura.`・`kero.`）と接頭辞なしの両方にあるとき, the areka shall 接頭辞つきの値を使う。【仮】
5. When ある軸の候補がどこにも無いとき, the areka shall その軸のずらしを 0 とする。
6. The areka shall 選んだ値を、今の接尾辞の無い descript のずらしと同じ座標の決まりで使う（シェルの倍率で換算する。x の正は、左右に出すときは本体に近づく向き、頭上・足元では右向き。y の正は下向き）。

選び方の例（x 軸）:

| 書かれている値 | 方向 | 選ぶ値 |
|---|---|---|
| シェル `offsetx,10`・`offsetxr,20` | 右 | 20 |
| 同上 | 左 | 10 |
| シェル `offsetx,10`・`offsetxc,30` | 足元 | 30 |
| シェル `offsetx,10`、ゴースト `offsetxl,40` | 左 | 40【仮】 |
| 面の値 `offsetx,50`、シェル `offsetxr,20` | 右 | 20【仮】 |
| 面の値 `offsetx,50`、シェル `offsetxr,20` | 左 | 50 |
| 面の値 `sakura.balloon.offsetx,60`・`balloon.offsetxr,70` | 右（スコープ 0） | 70【仮】 |

### Requirement 4: バルーンを置くすべての場面への反映
**Objective:** As a 利用者, I want バルーンがどの場面でも作者の決めた位置に出ること, so that 本体を動かしたり設定を変えたりしても位置が食い違わない

#### Acceptance Criteria
1. The areka shall 起動の配置・スコープを足したときの配置・本体への追従・押し戻しの関門・倍率の変化・シェルの切り替え・バルーンの切り替え・位置の初期化のどれでも、同じ選んだ値を使う。
2. The areka shall 方向を、台本の向き・バルーンの `windowposition.x` のキーワード・`balloon.alignment` から今の決まりで決まった結果（`none` のときは実際に置いた側）で判定する。
3. When バルーンの面の切り替えで `windowposition.x` のキーワードが替わり、方向が変わったとき, the areka shall 新しい方向で値を選び直す。
4. When キャラクターのサーフェスが初めて表示されるとき, the areka shall そのサーフェスの面の値を含めて選んだ位置にバルーンを出し、別の位置で一度見せてから動かさない。
5. When シェルが切り替わったとき（読み直しを含む）, the areka shall 前のシェルの descript のずらしと面の値を捨て、新しいシェルの値で選び直す。
6. While シェルとゴーストが接尾辞つきの綴りと面の値をどちらも書いていない間, the areka shall バルーンをこの spec の前と同じ位置に置く（読めない値の後に読める候補がある場合だけは、要件 1.4 によって 0 からその候補の値に変わる。候補は、同じファイルの別名の接頭辞の値か、ゴーストの値）。
7. The areka shall 面の値だけがあるスコープを台本の値のあるスコープとして扱わず、押し戻しの関門では本体の画面の作業領域を使う。

### Requirement 5: サーフェスが替わったときの選び直し
**Objective:** As a シェルの作者, I want サーフェスが替わったらそのサーフェスのずらしが使われること, so that 表情や姿勢に合わせてバルーンの位置も変わる

#### Acceptance Criteria
1. The areka shall スコープの面の値として、そのスコープが今表示しているサーフェスの値だけを使う（スコープ 0 が表示しているサーフェスの `kero.` の値を、スコープ 1 のバルーンに使わない）。【仮】
2. When スコープの表示するサーフェスが替わり、選んだ値が変わったとき, the areka shall そのスコープのバルーンを、サーフェスの絵が替わるのと同じフレームで新しい位置へ動かす。
3. When サーフェスが替わっても選んだ値が変わらないとき, the areka shall 面の値を理由にバルーンを動かさない。
4. When サーフェスが面の値のあるものから無いものへ替わったとき, the areka shall descript のずらしで選び直した位置へバルーンを戻す。
5. While アニメーションのコマが土台のサーフェスを差し替えている間, the areka shall 表示を命じたサーフェスの面の値を使い続ける（まばたきのたびにバルーンが揺れない。`point.osuwaripos` の決まりと同じ）。【仮】
6. While スコープのキャラクターが隠れている間（`\s[-1]` など）, the areka shall 隠れる直前に選んだ値を使い続ける。【仮】
7. When サーフェスが替わったとき, the areka shall それだけを理由に、バルーンの左右の側を入れ替えない（`balloon.alignment` が `none` のときも、今の側の値を選ぶ）。
8. The areka shall サーフェスの切り替えで、ほかのスコープのバルーンを動かさない。

### Requirement 6: 利用者のずらしと位置の記憶
**Objective:** As a 利用者, I want 自分で動かしたバルーンのずれが、サーフェスが替わっても失われないこと, so that 好みの位置を保てる

#### Acceptance Criteria
1. When 利用者が動かしたバルーンのスコープで選んだ値が変わったとき, the areka shall 利用者のずらしを保ち、新しい選んだ値で決まる位置に足した所へバルーンを動かす（ukadoc の「この値にユーザーがバルーンドラッグ移動で決定した座標が加算され」）。【仮】
2. While 利用者がバルーンをドラッグしている間, the areka shall サーフェスの切り替えを理由にバルーンを動かさない。
3. When 利用者がバルーンを離したとき, the areka shall 離した位置を、その時点の選んだ値に利用者のずらしを足した位置として扱う。
4. When バルーンの位置を記憶へ書くとき, the areka shall 面の値による分（同じ方向・同じ側・同じ窓の大きさで、面の値を含めて選んだ位置と、descript だけで選んだ位置との差）を除いた相対の位置を書き、次の起動では、そのとき表示しているサーフェスの面の値による分を足して戻す（台本の値の分を除く今の決まりと同じ形。記憶の形式は変えない）。【仮】
5. When `\![execute,resetballoonpos]` かメニューの「バルーン位置初期化」が行われたとき, the areka shall 利用者のずらしだけを捨て、今の選んだ値と台本の値で決まる位置へ戻す。

### Requirement 7: 台本の値の基準
**Objective:** As a ゴーストの作者, I want 台本の向きと相対の指定が、方向と面に合うずらしを基準にすること, so that ukadoc の書くとおりにバルーンを動かせる

#### Acceptance Criteria
1. When 台本の向きが変わったとき, the areka shall 新しい方向で値を選び直してバルーンを置く（`left` は `l`、`right` は `r`、`center`・`top` は `c`、`bottom` は `b` から探す）。
2. While 台本の基準点に `@` の相対の指定の軸がある間, the areka shall その軸で、選んだ値に台本の値を足した位置を使う。
3. When 方向・サーフェス・シェルのどれかが替わって選んだ値が変わったとき, the areka shall 相対の指定の軸を、新しい選んだ値からの相対として計算し直す。
4. While 台本の基準点に絶対の指定の軸がある間, the areka shall その軸で、descript のずらしと面の値のどちらも使わず台本の値だけを使う（方向とサーフェスが替わっても同じ値を使う）。【仮】
5. The areka shall 台本の値の寿命・引数の読み・利用者のずらしとの足し方を、`balloon-script-offset-align` の決まりのまま変えない。

### Requirement 8: 頭上・足元の縦の基準（件 2）
**Objective:** As a シェルの作者, I want 頭上・足元に出すときの 0 の位置が決まっていること, so that `offsetyc`・`offsetyb` の値を見通して書ける

`balloon-script-offset-align` の測り（`research.md` 8 節）では、`center` のバルーンの下端が本体の窓の上端より 37 下、`bottom` の上端が窓の下端より 739 上だった。同じ文書の 8.1 節にある左の画面の範囲（物理の座標で上端 260・下端 2393、プロパティの座標はその 3/4）を当てると、画面の上端は 195、下端は約 1795 になる。測った `center` のバルーンの上端は 195、`bottom` の下端は 1795 で、どちらも画面の端と一致する。8.1 節も、元の位置ではバルーンが画面の下端で押し戻されたと書いている。

したがって、この差は「SSP の基準が別にある」のではなく、「SSP が窓の端を基準に置いた後、画面の中へ押し戻した」と読める。これは記録済みの値からの計算で、新しい測りではない。合わない記録もある。横方向では、同じ 8 節の表の `left`＋`100,0` のバルーンが画面の左端を 525 越えたまま押し戻されず、§8 の「バルーンだけが作業領域からはみ出すとき」の行の測りでも押し込まれなかった。縦だけ押し戻すのか、理由は分かっていない。

#### Acceptance Criteria
1. When バルーンを頭上に出すとき, the areka shall ずらしが 0 の位置を、バルーンの下端がキャラクターの窓の上端に接する位置とする（今と同じ）。【仮】
2. When バルーンを足元に出すとき, the areka shall ずらしが 0 の位置を、バルーンの上端がキャラクターの窓の下端に接する位置とする（今と同じ）。【仮】
3. The areka shall 頭上・足元の 0 の位置を、`windowposition.x` のキーワードで決まったときと台本の向きで決まったときとで同じにする。
4. When 画面の端に当たらない位置で SSP の基準を測り終えたとき, the 開発の作業 shall `doc/COMPAT_ARCHITECTURE.md` §8 の「台本の向きが `center`・`top`・`bottom` のときの縦の基準」の行と `windowposition.x` のキーワードの行を、測った結果と決めた基準に合わせて改める。
5. If 測った SSP の基準がキャラクターの窓の端でなかったとき, then the 開発の作業 shall 8.1・8.2 の基準を変えるかを開発者と決め直してから、頭上・足元の置き方を実装する。

### Requirement 9: 記録
**Objective:** As a シェルの作者, I want どの値が使われ、どの値が読めなかったかがログで分かること, so that バルーンの位置が思ったとおりでないときに原因を探せる

#### Acceptance Criteria
1. When 起動・シェルの切り替え・サーフェスの切り替え・向きの変化で選んだ値が変わったとき, the areka shall スコープ・方向・軸ごとの値・その値の出どころ（ファイルと綴り）を 1 行の情報の記録に残す。
2. When 選んだ値が変わらないとき, the areka shall サーフェスの切り替えごとの情報の記録を出さない。
3. If ずらしの値か綴りを使えなかったとき, then the areka shall ファイル・綴り・受け取った字（検証していない字はそのまま）を警告に残し、面の値ではサーフェスを指すブレスの見出しも残す。
4. The areka shall 同じ行についての 9.3 の警告を、シェルを 1 回読み込むごとに 1 回だけ出す（ゴーストの descript.txt の行も、シェルを読み込んだときに数え直す）。置き直しのたびには出さない。
5. If 選んだ値を位置に反映する材料（窓・大きさなど）が無く反映できなかったとき, then the areka shall 理由を警告かエラーに残す。

### Requirement 10: テスト・台帳・文書
**Objective:** As a 開発者, I want 選び方と置き方がテストと文書で固定されていること, so that 後の変更で黙って壊れない

#### Acceptance Criteria
1. The areka shall 要件 3 の選び方を、方向・接尾辞・ファイル・接頭辞の組み合わせの表で固定する決定論のテストを持つ。
2. The areka shall 要件 4〜7 の場面（起動・サーフェスの切り替え・シェルの切り替え・向きの変化・相対と絶対の指定・利用者のずらし・記憶の往復・倍率の変化）ごとに決定論のテストを持つ。動きが変わる要件のテストは直す前に赤になることを確かめ、動きを変えない要件（4.6・4.7・5.3・5.5・5.8・7.4 など）のテストは今の動きの固定とする。
3. The areka shall 接尾辞つきの綴りと面の値を書かないシェルで位置が変わらないこと（要件 4.6）を、決定論のテストで固定する。
4. When 実装が終わったとき, the 開発の作業 shall 網羅台帳 `assets.toml` の 10 行（descript の `sakura.`・`kero.` の x・y の 4 行、surfaces.txt の `sakura.`・`kero.`・接頭辞なしの x・y の 6 行）を実装済みにし、持ち主と根拠の場所を書く。`char*.balloon.offsetx`・`offsety` の行が台帳に在れば、同じく実装済みにする。
5. When 実装が終わったとき, the 開発の作業 shall `doc/COMPAT_ARCHITECTURE.md` §8 に、ukadoc が黙っている点の決め（要件 1〜8 の【仮】の項目の確定した中身）を足す。

### Requirement 11: SSP の測り
**Objective:** As a 開発者, I want 仮の答えを実装の最初に SSP で確かめること, so that 外れた答えの上に実装を積まない

#### Acceptance Criteria
1. When 実装を始めるとき, the 開発の作業 shall 下の表の点を、選び方と置き方の実装より先に SSP で測る。
2. When SSP を測るとき, the 開発の作業 shall 測るたびに開発者の許しを取り、試験の根と検体をワークツリーの `target\` の下に置く。
3. When 測った結果を得たとき, the 開発の作業 shall 検体・台本・矩形・SSP の版を `research.md` に記録する。
4. If 測った結果が仮の答えと違うとき, then the 開発の作業 shall 表の「外れたら変わる要件」を開発者と決め直す（正典は ukadoc で、SSP の癖を写すかは項目ごとに決める）。
5. If ある点を測れなかったとき, then the 開発の作業 shall 測れなかった理由を記録し、仮の答えのまま実装して §8 に「測っていない」と書く。

## SSP で測る点（仮の答えと、外れたときに変わる要件）

測りには、接尾辞つきの綴りと面の値を書いた検体のシェルが要る。どの点も、バルーンが画面の端に当たらない位置で測る。

| # | 点 | 仮の答え | 測り方 | 外れたら変わる要件 |
|---|---|---|---|---|
| 1 | 接尾辞の順とファイルの順のどちらを先に見るか | 接尾辞が先 | 面の値に `offsetx` だけ、シェルに `offsetxr` を書いて右に出す。シェルに `offsetx` だけ、ゴーストに `offsetxl` を書いて左に出す | 3.3・例の表 |
| 2 | 面の値の接頭辞つきと接頭辞なしの優先 | 同じ綴りなら接頭辞つき。接尾辞の順はその前に見る | 同じブレスに両方を書く | 3.4・例の表 |
| 3 | `offset.x` に接尾辞を付けた綴り、`balloon.offsetx` との併記 | 接尾辞つきは使わない。併記は `balloon.offsetx` | `offset.xl` だけを書く。順を替えて併記する | 2.7・2.8 |
| 4 | スコープ 2 以降に接頭辞なしの面の値を使うか | 使う | `\p[2]` に面の値のあるサーフェスを出す | 2.3 |
| 5 | 「そのサーフェス」はどのスコープのものか | バルーンの持ち主が表示しているサーフェス | スコープ 0 のサーフェスに `kero.` の値を書き、スコープ 1 のバルーンが動くかを見る | 5.1 |
| 6 | アニメーションのコマ・隠れている間 | 表示を命じたサーフェス・直前の値 | コマで土台を差し替える。`\s[-1]` の前後を比べる | 5.5・5.6 |
| 7 | 利用者のずらしとサーフェスの切り替え | 利用者のずらしを足し続ける | 手でドラッグした後にサーフェスを替える（前回の測りでは合成のドラッグが SSP に効かなかった） | 6.1・6.4 |
| 8 | 絶対の指定が面の値も無視するか（ukadoc は「descript.txtのデフォルトのoffset値は無視される」とだけ書く） | 無視する | 面の値のあるサーフェスで絶対の指定を打つ | 7.4 |
| 9 | 頭上・足元の縦の基準 | キャラクターの窓の上端・下端 | 上下に余地のある位置で `center`・`bottom` と `windowposition.x` のキーワードを測る。透明な余白の大きいサーフェスでも測る | 8.1・8.2・8.4 |
| 10 | 読めない値の次の候補 | 書かれていないものとして次を探す | シェルに数でない値、ゴーストに数を書く | 1.4・2.9 |
| 11 | 左右に出すときの 0 の位置（ukadoc は「サーフェスの右左端」） | 今と同じキャラクターの窓の左右の端 | 透明な余白の大きいサーフェスで左右に出す | 3.6（基準の追加） |
