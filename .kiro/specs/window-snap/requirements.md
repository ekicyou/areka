# Requirements Document

## Project Description (Input)

- **誰が困っているか**: シェルの作者とゴーストの作者。マスコットを「画面のこの点に、体のこの点を合わせて座らせる」と書きたいが、areka は正典（ukadoc）のお座り `\![set,alignmenttodesktop,osuwari,…]` と、descript の `seriko.alignmenttodesktop,osuwari,…` を読まない。
- **今の状態**: areka の吸着は作業領域の 4 辺（`top`・`bottom`・`left`・`right`）と `free` だけ。`osuwari` は読まれず、正典に無い値として扱われる。さらに、作業領域が変わったとき（タスクバーの移動など）に辺へ沿わせ直すのは下端に吸着した窓だけで、`top`／`left`／`right` の窓は沿わせ直さない（網羅台帳 `assets.toml` の 8 行が `degraded`）。
- **何を変えるか**: 正典のお座りのうち「画面の矩形に座る」分を正典どおりに動かす。オプションの読み・原点と位置の計算・画面の矩形（`--area=`・`--side=`）に座る道・ドラッグで動かせる範囲の比率・descript の値 `osuwari` と台本の `default`・座っている間の位置を記憶に残さないこと。あわせて、`top`／`left`／`right` の窓も作業領域の変化で沿わせ直す（brief の件 1）。ほかのアプリの窓に座る分は後に続く `window-snap-other-windows` が持つ。

## Introduction

正典の SSP 2.9.33・2.9.34 で、`\![set,alignmenttodesktop,osuwari,オプション,…]`（お座り）が入った。お座りは「どの矩形の、どの点に、ゴーストの窓のどの点を、何ピクセルずらして合わせるか」でゴーストの窓の左上を決める。座る相手の窓が無いときは、モニタの全体か作業領域から作る「基準の矩形」に座る。

この spec は、お座りのうち基準の矩形に座る分を作る。相手の窓に座る分（前面の窓・題名・窓の番号）は `window-snap-other-windows` が作る。相手の窓が無いときに基準の矩形へ座るのが正典の振る舞いなので、この spec だけでも正典どおりに動く。

以下、「お座り」は `osuwari` の吸着、「座る相手の矩形」は座る先の矩形（この spec では常に基準の矩形）、「キャラクターの窓」はスコープ（`\0`・`\1`）ごとのゴーストの窓を指す。座標と大きさは物理ピクセルで書く。

## Boundary Context

- **In scope**:
  - 台本 `\![set,alignmenttodesktop,osuwari,…]`（別名 `alignmentondesktop`）と、ゴースト・シェルの descript の `seriko.alignmenttodesktop`（`sakura.`・`kero.`・`char*.` つきを含む）の値 `osuwari,…` の受け付け。
  - 正典の 13 個のオプションの読み（全部の名前を読む。`window-snap-other-windows` が働かせる分は、読んで値を持つだけにする）。
  - `--origin=`・`--target-origin=`・`--x=`・`--y=` による位置の計算。
  - 基準の矩形に座る道（`--target=fix` と相手なし・`--area=`・`--side=`）。
  - `--xmove`・`--ymove` のドラッグで動かせる範囲と比率。
  - descript の値 `osuwari` と台本の `default`。座っている間の位置を記憶に残さないこと。
  - brief の件 1（作業領域が変わったときに `top`／`left`／`right` の窓も沿わせ直す・網羅台帳の 8 行を直す）。
  - areka が正典の沈黙を埋めた所の、対応表（`doc/COMPAT_ARCHITECTURE.md` §8）への記録。
- **Out of scope**:
  - ほかのアプリの窓に座ること（`--target=active`・`@文字列`・`#数値` の相手探し・座れない窓の見分け・見た目の枠）、見切れの判定（`--margin=`・`--noclip`）、`--interval=` の間隔での見張り、`--zorder=` の前後の順、surfaces.txt の `point.osuwaripos.x`／`.y` の読み。どれも `window-snap-other-windows` が持つ。
  - surfaces.txt の `point.basepos.x`／`.y` の読み（`surfaces-basepos` が持つ）。
  - 内蔵 SAORI の `osuwari`（互換モジュール）。
  - SSP のウインドウモード（areka に無い）。
  - 時間をかける `\![move]`・`\![moveasync]`（`window-timed-directives`）。
  - 吸着の状態をシェルへ渡すこと・落下としがみつき・積み重なり（roadmap の覚え書き・区分 D）。
  - ほかのアプリの窓を動かす・閉じる・中身を読むこと。
  - 網羅台帳への `osuwari` の新しい行（ukadoc の写しに 2.9.33・2.9.34 の項目がまだ無い。`ukadoc-catalog-refresh` の後に足す）。
- **Adjacent expectations**:
  - `window-snap-other-windows` は、この spec の位置の計算に「相手の窓の矩形」と「座れるか」を渡して、相手の窓に座る分を足す。この spec は、相手の窓が無いときの位置を正典どおりに出し、相手の窓を渡せる入口を残す。
  - `surfaces-basepos` が着地するまで、`--origin=base`・`osuwari` が使う点は正典の既定（足元の中央＝サーフェスの下端の中央）にする。
  - `shell-balloon-scale-setting`（着地済み）の表示倍率と DPI の変化は、どちらも同じ道で窓の大きさを変える。お座りはその道で座り直す。
  - `resident-ghost-rotation`（着地済み）の交代モードで隠れている窓も、配置はふだんと同じ道で書かれる。

## Requirements

### Requirement 1: 台本でお座りを始める・止める

**Objective:** As a ゴーストの作者, I want 台本の `\![set,alignmenttodesktop,osuwari,…]` でキャラクターの窓を座らせたい, so that 座標を計算せずにマスコットを画面の決まった点へ置ける

#### Acceptance Criteria

1. When 台本が `\![set,alignmenttodesktop,osuwari,オプション,…]` を再生したとき, the areka shall 現スコープのキャラクターの窓のお座りを、そのオプションで始める。
2. When 台本が `\![set,alignmentondesktop,osuwari,…]` を再生したとき, the areka shall `alignmenttodesktop` と同じに扱う。
3. **仮定（議題 5）**: When 台本が `osuwari` の後ろにオプションを 1 つも書かずに再生したとき, the areka shall すべてのオプションを既定の値にしてお座りを始める（`window-snap-other-windows` の着地までは、足元が作業領域の中央に来る）。
4. When お座りの間に、台本が `top`・`bottom`・`left`・`right`・`free` のどれかを指定したとき, the areka shall お座りを止め、指定された吸着に替える。
5. When お座りの間に、台本が `\![set,alignmenttodesktop,default]` を再生したとき, the areka shall そのスコープの吸着を descript の設定へ戻す（descript の設定が `osuwari` なら、descript のオプションで座り直す）。
6. When お座りの間に、台本が `osuwari` をもう一度指定したとき, the areka shall 前のオプションを引き継がず、新しく指定したオプション（省略した分は既定の値）で座り直す。
7. When 台本で始めたお座りの間に、シェルが切り替わったとき, the areka shall 台本のお座りを止め、切り替え先のシェルとゴーストの descript の設定に従う（正典はお座りについてだけ「シェルを変更すると止まる」と書く。台本で指定した `top`・`bottom`・`left`・`right`・`free` がシェルの切り替えを越えて残る今の振る舞いは変えない）。
8. The areka shall 台本で始めたお座りを、上の 4〜7 のどれかが起きるかゴーストが終わるまで保つ。
9. The areka shall `\0` と `\1` のお座りを、それぞれ別に始め、別に止める。

### Requirement 2: descript の値でお座りを始める

**Objective:** As a シェルの作者, I want descript の `seriko.alignmenttodesktop` に `osuwari,…` を書きたい, so that 台本に手を入れずに起動のときから座らせられる

#### Acceptance Criteria

1. Where ゴーストかシェルの descript の `seriko.alignmenttodesktop`（`sakura.`・`kero.`・`char*.` つきを含む）の値が `osuwari` で始まるとき, the areka shall 値の 2 つ目以降のカンマ区切りの項目を、台本と同じオプションとして読む。
2. The areka shall descript の `osuwari` を、ほかの値と同じ 4 段の優先（ゴースト全体＜ゴーストのスコープ別＜シェル全体＜シェルのスコープ別）で決める。
3. When ゴーストが起動したとき、またはシェルが切り替わったとき, the areka shall descript の設定が `osuwari` のスコープのキャラクターの窓を、そのオプションで座らせる。
4. If descript の `osuwari` に読めないオプションがあるとき, then the areka shall そのオプションだけを無視し、オプション名と書かれた値を載せた警告の記録を 1 行残し、残りのオプションでお座りを始める。
5. The areka shall descript の `osuwari` を、正典の値（`top`・`bottom`・`left`・`right`・`free`）と同じく警告なしで受け付ける。

### Requirement 3: オプションを読む

**Objective:** As a ゴーストの作者, I want 正典の 13 個のオプションを正典どおりに書きたい, so that SSP 向けに書いた台本と descript がそのまま areka でも通る

#### Acceptance Criteria

1. The areka shall `--target=`・`--origin=`・`--target-origin=`・`--x=`・`--y=`・`--interval=`・`--xmove`・`--ymove`・`--noclip`・`--area=`・`--side=`・`--margin=`・`--zorder=` の 13 個を、`--名前=値`（値を持たない 3 個は `--名前` と `--名前=値` の両方）の形で読む。
2. The areka shall 省略したオプションを、前回の指定の値でなく正典の既定の値にする。既定の値は、`--target=active`・`--origin=osuwari`・`--target-origin=` は省略（`--origin=` と同じ側）・`--x=0`・`--y=0`・`--interval=100`・`--xmove` なし・`--ymove` なし・`--noclip` なし・`--area=workarea`・`--side=center`・`--margin=0_0_0_0`・`--zorder=front` とする（SSP 2.9.34 からのタグと descript の既定）。
3. When `--xmove=false`・`--ymove=false`・`--noclip=false` のように偽の値が書かれたとき, the areka shall そのオプションを指定しなかったものとして扱う。
4. When `--interval=` に 10 未満の値が書かれたとき, the areka shall 間隔を 10 ミリ秒として持つ。
5. When `--margin=` に 4 つの値が空白か `_` で区切って書かれたとき, the areka shall 左・上・右・下の順の余裕として持つ。
6. If 台本のオプションに 13 個のどれでもない名前、または読めない値が書かれたとき, then the areka shall そのオプションだけを無視し、オプション名と書かれた値を載せた警告の記録を 1 行残す。
7. The areka shall `--interval=`・`--noclip`・`--margin=`・`--zorder=` の値を読んで持つが、この spec の範囲ではお座りの位置と前後の順を変えない（相手の窓に座らない間、正典でもこの 4 つは位置と前後の順に効かない）。
8. **仮定（議題 6）**: The areka shall オプション名の大文字と小文字を区別せずに読み、同じオプションが 2 回以上書かれたときは後に書かれた値を採る。

### Requirement 4: 原点の書き方を読む

**Objective:** As a シェルの作者, I want `--origin=` と `--target-origin=` で合わせる点を選びたい, so that 窓の隅・辺の中央・足元のどこでも基準の矩形の点へ合わせられる

#### Acceptance Criteria

1. The areka shall `--origin=` を `左右.上下` の形で読む。X 軸の語は `left`・`right`・`center`・`base`・`osuwari`、Y 軸の語は `top`・`bottom`・`center`・`base`・`osuwari` とし、大文字と小文字を区別しない。
2. The areka shall `tl`・`tr`・`bl`・`br` を、それぞれ `left.top`・`right.top`・`left.bottom`・`right.bottom` として読む。
3. When `--origin=` に `base` か `osuwari` が `.` なしの 1 語で書かれたとき, the areka shall X 軸と Y 軸の両方をその語にする。
4. When `--origin=` にそれ以外の語が `.` なしの 1 語で書かれたとき, the areka shall その語を X 軸の点とし、Y 軸を `top` にする。
5. The areka shall `--target-origin=` を `--origin=` と同じ書式で読み、語は `left`・`right`・`top`・`bottom`・`center` だけを受け付ける。
6. When `--target-origin=` を省略したとき, the areka shall 座る相手の矩形の点を `--origin=` と同じ側にする（`left`・`top` は左端・上端、`right`・`bottom` は右端・下端、`center`・`base`・`osuwari` は中央）。
7. If `--origin=` か `--target-origin=` に読めない書き方（`--target-origin=` の `base`・`osuwari` を含む）が書かれたとき, then the areka shall その書き方を無視して既定の点を使い、警告の記録を 1 行残す。

### Requirement 5: 座る位置を求める

**Objective:** As a シェルの作者, I want 合わせる 2 つの点とずれだけでキャラクターの窓の位置を決めたい, so that サーフェスの大きさが変わっても同じ点が同じ所に来る

#### Acceptance Criteria

1. The areka shall キャラクターの窓の左上を、X 軸と Y 軸それぞれ「座る相手の矩形の点 − キャラクターの窓の点 + ずれ（`--x=`・`--y=`）」で求める。ずれは右と下を正とする。
2. The areka shall キャラクターの窓の点を、今表示しているサーフェスの画像の大きさ（透明な部分を含む窓の全体）で測る。
3. While `surfaces-basepos` が着地していない間, the areka shall `--origin=base` と `--origin=osuwari` の点を、サーフェスの下端の中央（正典の `point.basepos` の既定）にする。
4. While `window-snap-other-windows` が着地していない間, the areka shall `--origin=osuwari` の点を `--origin=base` と同じ点にする（正典の `point.osuwaripos` の既定）。
5. The areka shall 正典の数値の例のうち、相手の窓を使わない行（`--target=fix` の行）と同じ左上を出す。例: 画面 1920×1080・作業領域 1920×1040・窓 200×300 で、お座りの点として (100,250) を計算へ与えたとき（surfaces.txt の `point.osuwaripos` の読みは `window-snap-other-windows` が足す）、`--target=fix --origin=osuwari --target-origin=center.top --side=bottom` は (860,790)、`--target=fix --origin=center.bottom --target-origin=center.top --side=bottom` は (860,740)、`--target=fix --origin=bl` は (0,740)、`--target=fix --origin=br` は (1720,740)、`--target=fix` は (860,270)。

### Requirement 6: 基準の矩形に座る

**Objective:** As a ゴーストの作者, I want 作業領域やモニタの縁に座らせたい, so that タスクバーの直上や画面の端にマスコットを置ける

#### Acceptance Criteria

1. When `--area=workarea` のとき, the areka shall 基準を、キャラクターの窓が居るモニタの作業領域（タスクバーなどを除いた部分）にする。
2. When `--area=desktop` のとき, the areka shall 基準を、キャラクターの窓が居るモニタの全体にする。
3. While キャラクターの窓をドラッグしている間, the areka shall 基準のモニタを、カーソルが居るモニタにする。
4. When `--side=center` のとき, the areka shall 基準そのものを座る相手の矩形にする。
5. When `--side=` が `top`・`left`・`right`・`bottom` のどれかのとき, the areka shall 基準のその辺の外側に、辺と同じ長さ・厚さ 100 ピクセルの仮の矩形を置き、それを座る相手の矩形にする（例: `bottom` なら仮の矩形の上端が基準の下端に重なる）。
6. When `--target=fix` のとき, the areka shall 常に基準の矩形に座る。
7. **仮定（議題 1）**: When `--target=` が `active`・`@文字列`・`#数値` のどれかのとき, the areka shall `window-snap-other-windows` が着地するまで「座る相手の窓が無い」として基準の矩形に座り、相手の窓を探していないことを載せた記録を、お座りを始めるたびに 1 行残す。
8. The areka shall 基準の矩形に座っている間、画面からはみ出しているかの判定をせず、求めた位置へそのまま置く（正典で、相手なしと `--target=fix` のときは判定しない）。
9. The areka shall 基準の矩形に座っている間、キャラクターの窓の前後の順を変えない。

### Requirement 7: ドラッグで動かせる範囲

**Objective:** As a 利用者, I want 座っているマスコットを許された向きにだけドラッグで動かしたい, so that 縁に沿って置き場所を変えても、作者の決めた座り方が崩れない

#### Acceptance Criteria

1. Where `--xmove` が指定されているとき, the areka shall キャラクターの窓を、左端が座る相手の矩形の左端以上・右端が右端以下の範囲で横へドラッグできるようにする。
2. Where `--ymove` が指定されているとき, the areka shall キャラクターの窓を、上端が座る相手の矩形の上端以上・下端が下端以下の範囲で縦へドラッグできるようにする。
3. **仮定（議題 2）**: While お座りの間に、`--xmove`（`--ymove`）が指定されていない向きがあるとき, the areka shall ドラッグの間もその向きの位置を座る位置に留める。
4. When ドラッグか `\![move]` でキャラクターの窓が前回座った位置から動かされたとき, the areka shall 動かせる向きごとに、動かせる範囲の中の比率（左端〔上端〕が相手の左端〔上端〕に重なる位置を 0、右端〔下端〕が右端〔下端〕に重なる位置を 1）を覚える。
5. While 比率を覚えている向きがあるとき, the areka shall その向きの位置を、`--origin=`・`--target-origin=`・ずれで求めた位置の代わりに、座る相手の矩形の中の同じ比率の位置にする。座る相手の矩形やキャラクターの窓の大きさが変わったとき、サーフェスを切り替えたときも同じとする。
6. The areka shall 比率を、キャラクターの窓が動かされたときだけ覚え直し、座る相手の矩形やキャラクターの窓の大きさが変わっただけでは覚え直さない。
7. When `osuwari` がもう一度指定されたとき, the areka shall 覚えた比率を消して既定の位置に戻す。
8. If キャラクターの窓が座る相手の矩形より大きく、動かせる範囲が 0 以下のとき, then the areka shall 比率を覚えず、覚えている比率があればその向きを相手の左端（上端）にそろえ、覚えていなければ既定の位置のままにする。
9. **仮定（議題 3）**: When お座りの間に、`\![move]` が動かせない向きへキャラクターの窓を動かしたとき, the areka shall `\![move]` を当てた同じフレームでその向きを座る位置へ戻す。
10. **仮定（議題 10）**: When お座りの間に、利用者がメニューの「シェル位置初期化」を選んだとき, the areka shall 覚えた比率を消し、既定の位置に座り直す。

### Requirement 8: 座り直す

**Objective:** As a 利用者, I want 画面の構成やサーフェスが変わってもマスコットが座ったままでいてほしい, so that タスクバーを動かしたり倍率を変えたりしてもマスコットがずれない

#### Acceptance Criteria

1. When お座りの間に、サーフェスの切り替えでキャラクターの窓の大きさが変わったとき, the areka shall 新しい大きさで位置を求め直し、同じフレームで座り直す。
2. When お座りの間に、DPI かゴーストごとの表示倍率が変わってキャラクターの窓の大きさが変わったとき, the areka shall 新しい大きさで位置を求め直し、同じフレームで座り直す。
3. When お座りの間に、基準のモニタの作業領域か矩形が変わったとき（タスクバーの移動・モニタの抜き差し・解像度の変更）, the areka shall 新しい基準の矩形で位置を求め直し、同じフレームで座り直す。
4. **仮定（議題 7）**: When キャラクターの窓が別のモニタへドラッグで動かされて離されたとき, the areka shall 離した位置のモニタを新しい基準のモニタにして座り直す。
5. The areka shall 座る相手の矩形・キャラクターの窓の大きさ・合わせる点のどれも変わっていないとき、位置を求め直さず、窓を動かさない。
6. The areka shall お座りのために、一定の間隔で位置を調べ直す処理を走らせない（座り直すのは上の 1〜4 の変化を受けたときだけ）。
7. When キャラクターの窓が座り直したとき, the areka shall そのキャラクターのバルーンを、ふだんの窓の移動と同じ決まりで付いて動かす。

### Requirement 9: 座っている間の位置を記憶に残さない

**Objective:** As a 利用者, I want お座りで決まった位置を立ち位置として覚えさせたくない, so that お座りを止めた後や次の起動で、自分が置いた立ち位置に戻る

#### Acceptance Criteria

1. While キャラクターの窓が座っている間, the areka shall その窓の位置を、次の起動で使う立ち位置として記憶に書かない。
2. **仮定（議題 8）**: The areka shall お座りを始める前に記憶していた立ち位置を、お座りの間も消さずに残す。
3. When 次の起動で descript の設定が `osuwari` のとき, the areka shall 記憶の立ち位置でなく、お座りの位置に座らせる。
4. When 次の起動で descript の設定が `osuwari` でないとき, the areka shall 前の起動で台本が始めたお座りを引き継がず、ふだんの起動と同じ決まりで窓を置く。

### Requirement 10: 窓の組とスコープ

**Objective:** As a ゴーストの作者, I want `sticky-window` の組とお座りを一緒に使いたい, so that 組にした窓がお座りでばらばらにならない

#### Acceptance Criteria

1. If `sticky-window` の組で親でない側（組の子）のキャラクターの窓に `osuwari` が指定されたとき, then the areka shall その指定を当てず、指定を当てなかった理由を載せた記録を 1 行残す。
2. When `sticky-window` の組の親が座ったとき, the areka shall 組の子を、ふだんの組と同じ決まりで一緒に動かす。
3. While 交代モードでキャラクターの窓が隠れている間, the areka shall お座りの位置をふだんと同じ道で求めて書き、窓を出すときに位置を動かさない。

### Requirement 11: 作業領域が変わったときに 4 つの辺で沿わせ直す（brief の件 1）

**Objective:** As a シェルの作者, I want descript の `seriko.alignmenttodesktop` の `top`・`left`・`right` も正典どおりに効いてほしい, so that タスクバーを動かしても上や左右に吸着した窓が辺から離れない

#### Acceptance Criteria

1. When 作業領域が変わったとき, the areka shall `top` に吸着したキャラクターの窓を新しい作業領域の上端へ、`left`・`right` に吸着した窓を新しい作業領域の左端・右端へ沿わせ直す（`bottom` の窓は今までどおり下端へ）。
2. The areka shall `free` のキャラクターの窓を、作業領域が変わっても動かさない。
3. The areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の descript の `seriko.alignmenttodesktop` の 8 行を `implemented` にし、持ち主をこの spec と書き、作業領域が変わったときの説明を新しい振る舞いに改める。

### Requirement 12: 正典の沈黙を埋めた所を記録する

**Objective:** As a areka の開発者, I want areka が正典に無い決めをした所を 1 か所で読みたい, so that SSP と違う振る舞いを後から追える

#### Acceptance Criteria

1. The areka shall 次の決めを対応表 `doc/COMPAT_ARCHITECTURE.md` §8 に記録する: `--target=active`・`@文字列`・`#数値` を相手なしとして扱うこと（`window-snap-other-windows` の着地まで）・`--origin=base`／`osuwari` の点を足元の中央にすること（`surfaces-basepos`・`window-snap-other-windows` の着地まで）・オプション名の大文字と小文字と重複の扱い・ずれと仮の矩形の厚さのピクセルの単位・一定の間隔で見張らずに変化を受けて座り直すこと・読めないオプションを警告の記録つきで無視すること。あわせて、§8 の「読めない吸着の向きは `free` と同じに扱う」行から `osuwari` を外す（お座りを受けるので、`osuwari` はもう読めない語でない）。
2. The areka shall 網羅台帳 `sakura-script.toml` の `\![set,alignmenttodesktop,方向]` と `\![set,alignmentondesktop,方向]` の行の説明を、`osuwari` のうち基準の矩形に座る分を受けることに改める。
3. The areka shall 網羅台帳に `osuwari` の新しい行を足さない（ukadoc の写しを取り直す `ukadoc-catalog-refresh` の後に足す）。

### Requirement 13: 画面を使わずに確かめられること

**Objective:** As a areka の開発者, I want お座りの位置と比率を実の画面なしに決定論で確かめたい, so that 正典の数値の例をテストでそのまま固定できる

#### Acceptance Criteria

1. The areka shall お座りの位置を、モニタの矩形・作業領域・キャラクターの窓の大きさ・合わせる点（基準位置とお座り位置）・オプション・覚えた比率を入力として渡せば、実の画面と窓を使わずに同じ結果を返す形で求める。
2. The areka shall 要件 5 の 5 に挙げた正典の数値の例と、正典の「ドラッグで動かせる範囲」の数値の例（比率 0.5 で、相手の幅が変わったときの左端）を、テストで固定できる形にする。
3. **仮定（議題 4）**: The areka shall `--x=`・`--y=`・仮の矩形の厚さ 100・`--margin=` の値を、DPI と表示倍率を掛けない物理ピクセルとして扱う。

## 未決の議題（要件の討議で決める）

本文で「仮定（議題 N）」と書いた所は、次の仮定で下書きした。

1. `--target=active`・`@文字列`・`#数値` は、`window-snap-other-windows` の着地まで相手なしとして基準の矩形に座り、記録を 1 行残す（brief は `active` だけを書いている。`@`・`#` も同じにした）。
2. `--xmove`／`--ymove` の無い向きは、ドラッグの間も座る位置に留める（今の `top`／`bottom` の吸着がドラッグの向きを縛るのと同じ）。正典は「ドラッグしても座る位置へ戻る」とだけ書き、ドラッグの間に動くかは書いていない。
3. 動かせない向きへの `\![move]` は、同じフレームで座る位置へ戻す（正典は間隔ごとの位置の確認で戻る）。
4. `--x=`・`--y=`・仮の矩形の厚さ 100・`--margin=` は、DPI と表示倍率を掛けない物理ピクセルとする。
5. オプションなしの `osuwari` は正典の既定（`--target=active`・`--origin=osuwari`・`--side=center`）に従うので、`window-snap-other-windows` の着地までは足元が作業領域の中央に来る。正典どおりでよいか。
6. オプション名は大文字と小文字を区別せず、同じオプションが重なったら後の値を採る（正典に書かれていない）。
7. 別のモニタへドラッグして離したら、離した位置のモニタを新しい基準にする（ドラッグの間はカーソルのモニタ＝正典）。
8. お座りの前に記憶していた立ち位置は、お座りの間も残す。
9. （ギャップ分析で確かめたので議題から外した）交代モードで隠れている窓も、ふだんと同じ道で位置を書く。
10. お座りの間に「シェル位置初期化」を選んだら、覚えた比率を消して既定の位置に座り直す。
