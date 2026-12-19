# Requirements Document

## Project Description (Input)

- **誰が困っているか**: ゴーストの作者。窓を「すべらせて移す」「ふっと消して現す」「大きくして戻す」を正典（ukadoc）のタグで書いても、areka では動かない。ぱすたの台本「席替え」（遊ぶ人のデスクトップを教室に見立てて、窓ごと席を移る）はこの 3 つを全部使い、SSP 2.9.34 では動く。
- **今の状態**: `\![move]` の `--time`（と旧い位置の形の時間の欄）は、時間をかけずに最終位置へすぐ飛び、警告の記録だけを残す。`\![moveasync]`・`\![moveasync,cancel]`・`\![set,scaling]`・`\![set,alpha]` は受け手が無く、時間つきでも時間なしでも何も起きない。
- **何を変えるか**: この 4 つの指令を、時間なし・`--time`・`--wait` で正典どおりに働かせる。待つ形は、台本の時刻をその長さだけ進める。倍率は「遊ぶ人の倍率 × タグの倍率」で、`currentghost.scope(ID).scaling` と `OnShellScaling` に出す。倍率と透明度はゴーストが終わるまで残す。速さの形は既定で等速とし、`--easing=` で CSS のイージング関数を選べるようにする（brief の件 1）。読めない値は、トークを止めずに既定へ置き換えて記録する。

## Introduction

正典は、窓の位置・大きさ・透明度を時間をかけて変えるタグを 4 つ持つ。`\![move]`（終わるまで台本を待たせる移動）、`\![moveasync]`（台本を待たせない移動と、その `cancel`）、`\![set,scaling]`（絵の倍率）、`\![set,alpha]`（絵の透明度）。どれも「ゴースト終了まで有効」か、窓の位置として残る値を変える。

この spec は、4 つの指令の時間の部分を作る。位置の決まり（基準・参照点・吸い付き）は着地済みの `\![move]` のまま使い、そこへ「時間をかけて向かう」ことと「台本を待たせる・待たせない」ことを足す。

以下の語をこの文書で使う。

- **時間つきの指令**: `--time`（または位置の形の時間の欄）に 1 以上の値を書いた 4 つの指令。
- **変化**: 1 つの時間つきの指令が始めた、値（位置・倍率・透明度のどれか）の移り変わり。始まりの時刻・長さ・始まりの値・終わりの値・速さの形を持つ。
- **待つ形**: 変化が終わるまで台本の続きを再生しない形。時間つきの `\![move]` と、`--wait` を付けた `\![set,scaling]`・`\![set,alpha]`。
- **待たない形**: 変化を始めるだけで台本の続きへ進む形。`\![moveasync]` と、`--wait` を付けない時間つきの `\![set,scaling]`・`\![set,alpha]`。
- **キャラクターの窓**: スコープ（`\0`・`\1`・`\p[N]`）ごとのゴーストの窓。
- **遊ぶ人の倍率**: 遊ぶ人がゴーストごとに選ぶ表示倍率（着地済み `shell-balloon-scale-setting`）。描く倍率は、これに DPI の倍率を掛けた値。
- **タグの倍率**: 台本が `\![set,scaling]` で指定した倍率。

座標と大きさは物理ピクセルで書く。

## Boundary Context

- **In scope**:
  - `\![move]` の時間（名前付きの `--time` と、旧い位置の形の 3 つ目の欄）。
  - `\![moveasync]` と `\![moveasync,cancel]`。
  - `\![set,scaling]` の 3 つの形（`倍率`・`横倍率,縦倍率`・`横倍率,縦倍率,オプション`）と `\![set,alpha]`。どちらも時間なし・`--time`・`--wait`。
  - 待つ形の長さだけ台本の時刻を進めること。待たない形は時刻を進めない。
  - 途中の値（既定は等速）と、途中に次の指令が来たときの続け方。
  - 倍率と透明度をゴーストが終わるまで保つこと。
  - `currentghost.scope(ID).scaling` と `OnShellScaling` への反映。
  - 読めない値の置き換えと記録。
  - 4 つの指令の `--easing=`（brief の件 1）。
  - `check_script` が見る受け手の表への登記、網羅台帳の持ち主と状態の付け替え、`doc/COMPAT_ARCHITECTURE.md` §8 の行。
  - 時刻を差し込んで確かめる決定論の試験。
  - 舞台を開かない演劇（デスクトップに浮いたまま 1 行ずつ進む演劇）が、位置・大きさ・透明度をこの 4 つの正典のタグで出す使い方。タグの働きはふだんの台本と同じ。
- **Out of scope**:
  - 速さの形の語彙・式・文字列の読み手そのもの（`element-animation-easing` が dola の側に持つ）。
  - 遊ぶ人の倍率の設定と、その入口の画面（`shell-balloon-scale-setting`・`reactor-settings-window`）。
  - 窓の位置の決まり（基準・参照点・吸い付き・お座り）。`areka-P0-move-canon`・`window-snap` のまま変えない。
  - 演劇の舞台（ウィンドウモード）の中のアクターの位置・大きさ・透明度（pasta の取り決めの `play` の命令と転換・`shell-multi-compose`）。
  - キーフレームと `\![transition]`（`keyframe-script-control` ほか）。
  - `\![sound,wait]`・`\![wait,syncobject]`（roadmap の覚え書きの C 群）と、SERIKO のコマの間をつなぐ書き方。
  - SSP 2.9.45 で正典に入った `--event=`・`--async=` と `OnMoveComplete`、`--option=force-overlap-events`、移動中の見切れ・重なりの判定（areka は見切れ・重なりのイベントをまだ持たない）。仮の置き方は議題 12。
- **Adjacent expectations**:
  - `element-animation-easing`（着地済み）が、CSS のイージング関数の読み手と、値を時間で変える dola の口を持つ。この spec はそれを呼び、別の読み手や補間の式を作らない。
  - `shell-balloon-scale-setting`（着地済み）の遊ぶ人の倍率と DPI の倍率の掛け算に、タグの倍率を掛ける。大きさが変わったときの窓の位置の決まりも、その道のものを使う。
  - `areka-P0-window-link-directives`（着地済み）の組にした窓は、瞬時の `\![move]` と同じく一緒に動く。
  - `talk-fast-forward`（未着手）が、読み手が台本を先へ進める働きを持つ。この spec は、進めたときに変化をどうするかだけを決める。
  - `parallel-visual-script`（未着手）のパラレルの流れに時間つきの指令を書けるかは、同 spec が決める。この spec の指令は、どの流れから来ても同じに働く。
  - `currentghost-property-others`（未着手）は、この spec が決めた途中の値の返し方に従う。

## Requirements

### Requirement 1: 時間をかけて窓を動かす（`\![move]`）

**Objective:** As a ゴーストの作者, I want `\![move]` に `--time` を書いて窓を時間をかけて移したい, so that 窓が席から席へすべって移る演出を正典のタグで書ける

#### Acceptance Criteria

1. When 台本が名前付きの形の `\![move]` を `--time` に 1 以上の値を付けて再生したとき, the areka shall 現スコープのキャラクターの窓を、今の位置から行き先まで、その値のミリ秒をかけて動かす。
2. When 台本が旧い位置の形の `\![move]` を 3 つ目の欄（移動時間）に 1 以上の値を書いて再生したとき, the areka shall 名前付きの形の `--time` と同じに動かす。
3. When `\![move]` の時間が省略か 0 のとき, the areka shall 今までどおり窓を瞬時に行き先へ置く。
4. The areka shall 行き先を、瞬時の `\![move]` と同じ決まり（基準・参照点・`fix`・お座りの振り分け）で、変化が始まる時刻に 1 回だけ決める（仮定: 基準にした相手の窓が途中で動いても、行き先は追い直さない。議題 16）。
5. When 窓が行き先に着いたとき, the areka shall 窓を行き先の位置にぴったり置き、位置の記憶を瞬時の `\![move]` と同じに扱う。
6. Where 窓が `\![set,sticky-window]` で組になっているとき, the areka shall 組の相方を、同じ時間をかけて同じ量だけ動かし、相方の位置の記憶を、瞬時の `\![move]` のときと同じく書かない。
7. Where `\![move]` に `--option=ignore-sticky-window` を書いたとき, the areka shall 今までどおり窓だけを動かし、組の相方を動かさない。

### Requirement 2: 台本を止めずに動かす・途中で止める（`\![moveasync]`）

**Objective:** As a ゴーストの作者, I want 窓を動かしながら台本を先へ進めたい, so that 移りながら話す演出や、途中で止める演出を書ける

#### Acceptance Criteria

1. When 台本が `\![moveasync]` を再生したとき, the areka shall `\![move]` と同じ引数の読み方・行き先・動かし方（Requirement 1 の 1〜7）で窓を動かし、台本の続きを待たずに再生する。
2. When `\![moveasync]` の時間が省略か 0 のとき, the areka shall 窓を瞬時に行き先へ置く。
3. When 台本が `\![moveasync,cancel]` を再生したとき, the areka shall 現スコープのキャラクターの窓の動き（仮定: `\![move]` が始めた動きも含む。議題 15）を、その時刻の位置で止め、組の相方も同じ時刻で止める。
4. When 動きが `\![moveasync,cancel]` で止まったとき, the areka shall 止まった位置を、瞬時の `\![move]` で着いた位置と同じに位置の記憶へ扱う。
5. If 現スコープの窓が動いていないときに `\![moveasync,cancel]` を再生したとき, then the areka shall 何もしない。

### Requirement 3: 絵の倍率を変える（`\![set,scaling]`）

**Objective:** As a ゴーストの作者, I want `\![set,scaling]` でキャラクターの大きさを変えたい, so that 大きくして戻すなどの演出を正典のタグで書ける

#### Acceptance Criteria

1. When 台本が `\![set,scaling,倍率]` を再生したとき, the areka shall 現スコープのタグの倍率を、横も縦もその値（%）にする。
2. When 台本が `\![set,scaling,横倍率,縦倍率]` か `\![set,scaling,横倍率,縦倍率,オプション]` を再生したとき, the areka shall 現スコープのタグの倍率を、横と縦で別々の値にする（仮定: 横と縦を別々に掛ける。議題 2）。
3. The areka shall キャラクターの絵を「今の描く倍率（DPI の倍率 × 遊ぶ人の倍率）× タグの倍率」の大きさで描く。タグの倍率が 100% のとき、絵は今と同じ大きさになる。
4. When タグの倍率が 100% でない間に遊ぶ人が表示倍率を変えたとき, the areka shall タグの倍率を保ったまま、新しい表示倍率に掛け直す。
5. The areka shall 倍率を変えた絵でも、絵の同じ部分をクリックしたときに倍率を変える前と同じ当たり判定を返す。
6. The areka shall タグの倍率で窓の大きさが変わったときの窓の位置を、遊ぶ人の倍率が変わったときと同じ決まりで決める。
7. If 倍率に負の値を書いたとき, then the areka shall 絵を裏返さず、符号を外した値の倍率で描き、書かれた値を載せた警告の記録を 1 行残す（仮定: 反転は追跡の spec へ分ける。議題 1）。
8. If 倍率に 0 を書いたとき, then the areka shall 1% として描き、書かれた値を載せた警告の記録を 1 行残す（仮定。議題 3）。
9. If DPI の倍率 × 遊ぶ人の倍率 × タグの倍率が上限（400%）を越えるとき, then the areka shall 上限の大きさで描き、指定した値と描いた値を載せた警告の記録を 1 行残す（仮定: タグの倍率も今の合計の上限に含める。議題 3）。

### Requirement 4: 絵の透明度を変える（`\![set,alpha]`）

**Objective:** As a ゴーストの作者, I want `\![set,alpha]` でキャラクターを薄くしたり消したりしたい, so that ふっと消して現す演出を正典のタグで書ける

#### Acceptance Criteria

1. When 台本が `\![set,alpha,数値]` を 0〜100 の値で再生したとき, the areka shall 現スコープのキャラクターの絵の不透明度をその値にする（0 で見えない、100 で不透明）。
2. If 数値が 100 を越えるとき, then the areka shall 100 として扱う（正典のクランプのため、記録は残さない）。
3. If 数値が負のとき, then the areka shall 不透明度を変えない（正典の「値変更なしの再描画のみ」）。
4. The areka shall 透明度を変えた窓の当たり判定を、今の決まり（絵の画素の α）のまま変えない（仮定: 透明度は当たり判定に掛けない。議題 4）。
5. The areka shall 透明度を、キャラクターの窓の絵だけに掛け、バルーンには掛けない（仮定。議題 5）。

### Requirement 5: 時間と待ち方

**Objective:** As a ゴーストの作者, I want 時間と待ち方を正典の書き方で指定したい, so that 台本の進み方を SSP と同じに組める

#### Acceptance Criteria

1. The areka shall `\![set,scaling]` と `\![set,alpha]` の時間を、名前付きの `--time=ミリ秒` と、位置の形の欄（後方互換）の両方で読む（仮定: 位置の欄は `\![set,alpha]` では数値の次、`\![set,scaling]` では縦倍率の次。議題 14）。
2. When `\![set,scaling]` か `\![set,alpha]` の時間が省略・0・負の値のとき, the areka shall 値をすぐに変える。
3. When 時間つきの `\![set,scaling]` か `\![set,alpha]` に `--wait` を付けたとき, the areka shall 変化が終わるまで台本の続きを再生しない。
4. When 時間つきの `\![set,scaling]` か `\![set,alpha]` に `--wait` を付けないとき, the areka shall 変化を始め、台本の続きを待たずに再生する。
5. When 待つ形の指令を再生したとき, the areka shall 台本の続きを、指令の時刻からちょうどその長さの後に再生し、続きにある字と `\w`・`\_w` の時刻も同じ長さだけ後ろへずらす。
6. When 待たない形の指令を再生したとき, the areka shall 台本の続きの時刻を変えない。
7. While 変化が続いている間, the areka shall 値を、変化の始まりの時刻からの経過時間・長さ・始まりの値・終わりの値・速さの形だけで決め、描くたびにその描く時刻の値で描く（前のフレームの値を 1 フレーム遅れて描かない）。
8. When 変化の長さが経ったとき, the areka shall 値を終わりの値にぴったり合わせる。
9. The areka shall 1 つのスコープの位置・倍率・透明度の変化を、互いに独立に進める（一方の指令が他方の変化を止めない）。
10. The areka shall `\0` と `\1` などスコープごとの変化を、互いに独立に進める。

### Requirement 6: 変化の途中に次の指令が来たとき

**Objective:** As a ゴーストの作者, I want 変化の途中に次の指令を書いても窓が飛ばずにつながってほしい, so that 指令を重ねても見た目が途切れない

#### Acceptance Criteria

1. When 同じスコープの同じ値（位置・倍率・透明度のどれか）が変化している途中に、同じ値への時間つきの指令が来たとき, the areka shall その時刻の途中の値から、新しい指令の終わりの値へ、新しい長さと速さの形で向かい直す。
2. When 同じスコープの同じ値が変化している途中に、同じ値への時間なしの指令が来たとき, the areka shall その値へすぐ替え、途中の変化を終える。
3. When 位置が変化している途中に、片方の軸だけを書いた `\![move]`（もう片方は `fix`）が来たとき, the areka shall 書いていない軸の途中の動きを、元の長さと形のまま続ける。

### Requirement 7: 速さの形（`--easing`）

**Objective:** As a ゴーストの作者, I want 時間つきの指令に速さの形を添えたい, so that 「すっと動き出してゆっくり止まる」動きを書ける

#### Acceptance Criteria

1. The areka shall `--easing` を書かない時間つきの指令を、等速で変える。
2. Where 名前付きの形の `\![move]`・`\![moveasync]`・`\![set,alpha]`・`\![set,scaling]` に `--easing=値` を書いたとき, the areka shall 値を CSS のイージング関数（`linear`・`ease`・`ease-in`・`ease-out`・`ease-in-out`・`cubic-bezier(…)`・`steps(…)`・`linear(…)`）と同じ意味で読み、その形で値を変える。
3. The areka shall カンマを含む値を、引数ごと二重引用符で包んだ形（`"--easing=cubic-bezier(0.2,0,0,1)"`）で受ける。
4. The areka shall `--easing` の値の読み方と形の計算を、`element-animation-easing` の読み手と同じにする（同じ値は同じ形になる）。
5. If `--easing` の値が読めないとき, then the areka shall 等速で変え、書かれた値と読めなかった位置を載せた警告の記録を 1 行残し、トークを止めない。
6. When 速さの形が行き先を行き過ぎる値を出すとき（`cubic-bezier` の y が 0〜1 の外）, the areka shall 位置と倍率は行き過ぎた値のまま描き、透明度は 0〜100 に丸める。
7. The areka shall 旧い位置の形の `\![move]` に、速さの形の欄を足さない（仮定: 名前付きの形だけで受ける。議題 13）。
8. Where `\![move]`・`\![moveasync]` に正典の `--ease=` を書いたとき, the areka shall `linear`・`in`・`out`・`inout` を、それぞれ `linear`・`ease-in`・`ease-out`・`ease-in-out` と同じに読む。`--easing` と両方書いたときは `--easing` を使い、警告の記録を 1 行残す（仮定。議題 12）。
9. The areka shall `--easing` を、正典の意味を変えない areka 独自のオプションとして扱う（書いたときだけ働く）。

### Requirement 8: 倍率の知らせ

**Objective:** As a ゴーストの作者, I want タグで変えた倍率をプロパティとイベントで知りたい, so that 大きさに合わせて台本を書き分けられる

#### Acceptance Criteria

1. The areka shall `currentghost.scope(ID).scaling` を、「今返している値（DPI の倍率 × 遊ぶ人の倍率）× タグの倍率」の横と縦の %（`横,縦`）で返す。タグの倍率が 100% のときは今と同じ値を返す。
2. When 倍率の変化の途中に `currentghost.scope(ID).scaling` が読まれたとき, the areka shall 読まれた時刻の途中の値を返す（仮定。議題 6）。
3. When 時間なしの `\![set,scaling]` で表示の倍率が変わったとき, the areka shall `OnShellScaling` を 1 回送る（References は遊ぶ人の倍率が変わったときと同じ形）。
4. When 時間つきの `\![set,scaling]` の変化が終わったとき, the areka shall `OnShellScaling` を 1 回だけ送り、変化の始まりの値を前の値、終わりの値を後の値にする。途中では送らない（仮定。議題 6）。
5. If 前の値と後の値が同じとき, then the areka shall `OnShellScaling` を送らない（今の決まりと同じ）。
6. While 交代モードでゴーストの窓が隠れている間, the areka shall 倍率のイベントを今の決まりどおり送らない。
7. Where 「バルーンも連携する」の設定が入っているとき, the areka shall タグの倍率をそのスコープのバルーンにも掛け、`OnBalloonScaling` を `OnShellScaling` と同じ決まりで送る（仮定。議題 5）。

### Requirement 9: 値を保つ・捨てる

**Objective:** As a ゴーストの作者, I want 変えた倍率と透明度が正典どおりゴーストの終わりまで残ってほしい, so that 一度変えた見た目を台本をまたいで使える

#### Acceptance Criteria

1. The areka shall タグの倍率と透明度を、台本が終わっても、次の台本が始まっても、表情やサーフェスが替わっても、ゴーストが終わるまで保つ。
2. When 台本が終わったとき、または次の台本が始まったとき, the areka shall 待たない形の変化を止めずに続ける。
3. When シェルが切り替わったとき, the areka shall 動いている途中の窓の移動をその時刻の位置で止め、倍率と透明度の変化は終わりの値にして、タグの倍率と透明度を保つ（仮定: 移動は正典の `OnMoveComplete` の「シェルの切り替えで捨てられる」に合わせる。議題 7）。
4. When ゴーストが終わったとき、またはほかのゴーストへ切り替わったとき, the areka shall そのゴーストの変化をすべて止め、タグの倍率と透明度を捨てる。次に起きたゴーストは倍率 100%・不透明から始まる。
5. While 交代モードでゴーストの窓が隠れている間, the areka shall 始まっている変化の時計を止めずに進め、窓が表示されたときはその時刻の値で描く（仮定。議題 9）。

### Requirement 10: 読み手が台本を進めたとき・中断したとき

**Objective:** As a 遊ぶ人, I want 台本を先へ進めたときに窓が終わりの姿へそろってほしい, so that 進めた後の画面が台本どおりになる

#### Acceptance Criteria

1. Where 読み手が台本を先へ進める働き（`talk-fast-forward`）があるとき, when 読み手が台本を先へ進めたとき, the areka shall その台本が始めた変化（待つ形と待たない形の両方）を、終わりの値へすぐ飛ばす。
2. When 遊ぶ人の中断（バルーンのダブルクリックなど）で台本が止まったとき, the areka shall その台本が始めた変化を、終わりの値へすぐ飛ばす（仮定: 先へ進めたときと同じ。議題 8）。
3. When 変化を終わりの値へ飛ばしたとき, the areka shall 窓の位置の記憶と倍率の知らせを、変化が自然に終わったときと同じに扱う。

### Requirement 11: お座りの窓と画面の変化

**Objective:** As a ゴーストの作者, I want お座りの窓でも時間つきの指令で位置がずれないでほしい, so that 座らせた窓を動かしたり大きくしたりできる

#### Acceptance Criteria

1. When お座りの窓が時間つきの `\![move]` か `\![moveasync]` で行き先に着いたとき、または `\![moveasync,cancel]` で止まったとき, the areka shall 瞬時の `\![move]` と同じに、着いた（止まった）位置でお座りの比率と前回の位置を決める。
2. While お座りの窓の倍率が時間をかけて変わる間, the areka shall 窓をお座りの点に合わせたまま大きさを変える（仮定: 途中も座り直す。議題 10）。
3. When 窓の移動の途中に画面の構成（モニタ・作業領域）が変わったとき, the areka shall 動きを始めに決めた行き先へ続け、着いた後に今の沿わせ直しの決まりを当てる（仮定。議題 11）。

### Requirement 12: 読めない値・効かなかった指令の記録

**Objective:** As a ゴーストの作者, I want 書き間違えても台詞が止まらず、どこが違ったか記録で分かってほしい, so that 台本を直しやすい

#### Acceptance Criteria

1. If 4 つの指令の値（座標・時間・倍率・透明度・オプション）が読めないとき, then the areka shall トークを止めず、その値を既定へ置き換え、指令の名前・書かれた値・置き換えた値を載せた警告の記録を 1 行残す（`\![move]` の今の決まりと同じ）。
2. If 知らないオプションを書いたとき, then the areka shall そのオプションだけを無視し、オプション名を載せた警告の記録を 1 行残す。
3. If 指令の相手のキャラクターの窓が無いとき, then the areka shall 何も変えず、指令の名前とスコープを載せた警告の記録を 1 行残す。
4. The areka shall 読めない値や効かなかった指令を、メッセージボックスで知らせない。
5. When 時間つきの `\![move]` を動かしたとき, the areka shall 今残している「時間を無視して最終位置へ置いた」警告（`move_arg_substituted` の `TimedMoveImmediate`）を残さない。

### Requirement 13: 対応表と試験

**Objective:** As a areka の開発者, I want 4 つの指令の対応状況が台帳と `check_script` で正しく分かり、試験で固定されていてほしい, so that 対応の抜けや以前動いていた働きの崩れに気づける

#### Acceptance Criteria

1. The areka shall `check_script` で、`\![moveasync]`・`\![moveasync,cancel]`・`\![set,scaling]`・`\![set,alpha]` を受け手のある指令として扱う。
2. The areka shall `check_script` が見る受け手の表に、4 つの指令が `--time`・`--wait`・`--easing` を読むことを登記する（今の `check_script` はオプションの単位では診ないので、オプションの判定は足さない）。
3. The areka shall 網羅台帳の `\![move]`・`\![moveasync]`・`\![set,scaling]` の 3 つの形・`\![set,alpha]` の行の持ち主を `window-timed-directives` にし、状態をこの spec で働く範囲に合わせて改める。
4. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に、areka 独自の書き方（`--easing`）と、正典が書いていない所を areka が決めた点（負の倍率・0 の倍率・上限・途中の値・中断のときの扱いなど、要件の段で決めたもの）を載せる。
5. The areka shall 時刻を差し込める決定論の試験で、途中の値・台本の続きを再生する時刻・途中に次の指令が来たときの値・終わりの値・進めたときの値を確かめる。

## Open Questions（要件の議論で決める）

各項の「仮定」は、上の要件に書いた仮の置き方。

1. **負の倍率（反転）**: 正典は「-100 でその軸方向に反転」。絵の裏返しと当たり判定の逆算が要る。仮定: この spec では反転せず、符号を外した倍率で描いて記録する。反転は追跡の spec に分ける（brief の再測定の推し）。
2. **横と縦の別々の倍率**: 正典の 2 つ・3 つの引数の形は横と縦を別々に変える。今の倍率は横と縦で 1 つ（拡大の式・当たり判定の逆算・`ScopeScaleCells`）で、brief の Out of Boundary は「拡大の式と逆算は変えない」と書く。仮定: 正典どおり横と縦を別々に掛ける（Out of Boundary の文を改める）。別案は、横と縦が違う値のときに片方へそろえて記録する形。
3. **倍率の上限と下限**: 仮定: タグの倍率も今の合計の上限 400%（DPI × 遊ぶ人の倍率）に含め、越えた分は上限で止めて記録する。0 は 1% として描いて記録する。100% 未満の下限（遊ぶ人の倍率は 25% が下限）をタグの倍率にも置くかも決める。
4. **透明度と当たり判定**: 窓を薄くしたとき、クリックの当たり（絵の α ≥ 0.5）に透明度を掛けるか。仮定: 掛けない（透明度 0 の窓もクリックを受ける）。SSP で測ってから決める。
5. **バルーン**: 仮定: タグの倍率は「バルーンも連携する」の設定に従ってバルーンにも掛け、透明度はバルーンに掛けない。SSP で測ってから決める。
6. **途中の値の見せ方**: 仮定: 変化の途中に `currentghost.scope(ID).scaling` を読むと途中の値を返し、`OnShellScaling` は変化の終わりに 1 回だけ送る。
7. **シェルの切り替え・ゴーストの終了**: 仮定: シェルの切り替えでは、移動はその時刻の位置で止め、倍率と透明度の変化は終わりの値にし、値は保つ。ゴーストの終了・切り替えでは全部捨てる。正典の引数なしの `\![reset]` は areka に無いので扱わない。
8. **中断のとき**: 読み手が先へ進めたときは終わりの値へ飛ばす（決定・`doc/keyframe-grammar.md` の 6 章）。仮定: 遊ぶ人の中断（ダブルクリック）も同じに終わりの値へ飛ばす。別案は、その時刻の値で止める形。
9. **交代モードで隠れている間**: 仮定: 始まっている変化の時計は進め続け、表示されたときはその時刻の値で描く（キーフレームの文法の「相手が見えない間も時計は進む」に合わせる）。
10. **お座りの窓**: 仮定: 時間つきの移動では、着いた時（止まった時）に 1 回だけお座りの比率と位置を決め、時間つきの倍率では途中も座り直す（足元が座る点から離れない）。途中を毎フレーム確定するかは設計で決める（brief の再測定の ⑸⑹）。
11. **移動の途中に画面の構成が変わったとき**: 仮定: 動きを始めに決めた行き先へ続け、着いた後に 4 辺への沿わせ直しを当てる（brief の再測定の ⑺）。
12. **SSP 2.9.45 で正典に入った物**: ukadoc を引き直すと、`\![move]`・`\![moveasync]` に `--ease=linear|in|out|inout`・`--event=ID`（`--async=ID`）と `OnMoveComplete`・`--option=force-overlap-events`・移動中の見切れ・重なりの判定が入っていた（brief を書いた後の追加）。仮定: `--ease=` は 4 つの値を CSS の `linear`・`ease-in`・`ease-out`・`ease-in-out` と同じに読んで受け、`--easing` と両方あれば `--easing` を使う。`--event=` と `OnMoveComplete`・`force-overlap-events`・移動中の判定は範囲外とし、網羅台帳の写しを引き直す spec（`ukadoc-catalog-refresh`）の後に追跡の spec を立てる。`--event=` を書いた台本は、今の決まりで「知らないオプション」として記録する。
13. **旧い位置の形の `--easing`**: 仮定: 名前付きの形だけで受け、旧い位置の形には欄を足さない（欄を足すと正典の欄の数とずれる）。
14. **`\![set,alpha]`・`\![set,scaling]` の位置の形の時間の欄**: 正典は「位置パラメータとしても指定可（後方互換）」とだけ書く。仮定: `\![set,alpha]` は数値の次の欄、`\![set,scaling]` は縦倍率の次の欄（1 つの引数の形には時間の欄が無い）。SSP で測ってから決める。
15. **`\![moveasync,cancel]` の効く範囲**: 仮定: 現スコープの窓の動きを、`\![move]` で始めた物も含めて止める。動いていなければ何もしない。組の相方も同じ時刻で止める。
16. **行き先を決める時刻**: 仮定: 行き先は変化の始まりに 1 回だけ決め、`--base` にした相手の窓が途中で動いても追い直さない。
