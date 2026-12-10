# Requirements Document

## Project Description (Input)
シェルとゴーストの作者は、滑らかな動きを作るのに、コマを 1 枚ずつ並べるか、等速で動かすことしかできない。ukadoc（正典）にはイージング（速さの形）の書き方がどこにも無く、Web のモーションの見本集で通じる「`ease-out` ですっと止まる」「`cubic-bezier(0.2,0,0,1)` で寄せる」といった感触を、areka のシェルと台本で使えない。

今の areka では、値を時間で変える仕組みは dola の連続値の側（ストーリーボードの実行）に在るが、本番に 1 か所も結線されていない。dola の形（`EasingFunction`）は名前つき 31 語と 1 次元のベジェだけで、CSS の `cubic-bezier(x1,y1,x2,y2)`（x から t を解いて y を返す）・`steps()`・`linear()` に当たる形は無く、文字列から形を読む手段も無い。変化を始めるには、文書（`DolaDocument`）に名前で載ったストーリーボードしか使えず、実行時の値から「この変数を、今の値から終わりの値へ、この長さと形で」と始める口・始めた側で選んで終わりの値にする口・変数の名前で止める口・今の値を読む口が無い。wintf の `DolaAnimator` は定義とテストだけで、包んだ後に始める・止める口も、フレームの途中から刻む入口も無い。

この spec は、**dola の側だけ**を作る（2026-12-09 棚卸54の組み直し）。CSS のイージング関数の語彙（名前の 5 語と `cubic-bezier`・`steps`・`linear()` の 3 つの形）と式、文字列から形を得る読み手 1 つ、実行時の値から変化を始める・印で選んで終わりの値にする・止める・値を読むの 4 つの口、wintf の `DolaAnimator` からそれらを呼ぶ口・起床の旗・フレームの途中から呼べる刻み、決定論のテスト、dola の説明書。台本の `--easing`（`window-timed-directives` の件 1）・時間つきの窓の指令そのもの・pattern定義のコマ間をつなぐ書き方・element を名指しして動かすことは、この spec の使い手で、範囲の外。詳細は `brief.md`（特に「2026-12-09 棚卸54の組み直し」の節）。

## Introduction
この spec は v0.4.0「最低限のアニメーション」の先頭で、「値を時間で変える仕組みは dola が持つ」（2026-11-20 の決め）を実際に使える形にする。後に続く `window-timed-directives`（台本の時間つきの窓の指令と `--easing`）・`text-reveal-dance`・`shell-multi-compose`（舞台の転換）は、この spec の形と口だけを使い、areka の中に補間の式や経過時間の計算を別に作らない。ukadoc に在る書き方は 1 つも足さない・変えない（台本と定義ファイルの書き方は使い手の spec が足す）。

この文書で使う語:
- **形**: 進み具合（0〜1）を、変えた進み具合へ写す関数。イージング。CSS ではイージング関数と呼ぶ。
- **CSS の形**: CSS Easing Functions（Level 1・Level 2）が定める形。名前の 5 語（`linear`・`ease`・`ease-in`・`ease-out`・`ease-in-out`）・`step-start`・`step-end`・`cubic-bezier(x1,y1,x2,y2)`・`steps(n, 位置)`・`linear(点の列)`。
- **今ある形**: dola が今持つ形＝名前つき 31 語（`Linear` と Quadratic〜Bounce の In・Out・InOut）と 2 つの 1 次元のベジェ（`QuadraticBezier`・`CubicBezier`）。今ある 1 次元の `CubicBezier` は 4 つの値を t で評価する形で、CSS の `cubic-bezier` とは別物である。
- **進み具合**: 変化の始まりからの経過時間を、変化の長さで割った値（0〜1）。
- **変化**: 1 つ以上の変数を、出発点から終わりの値へ、始まりの時刻から終わりの時刻まで、1 つの形で変えること。この spec が足す口で始めたものを「直接の変化」、文書のストーリーボードから始めたものを「文書の変化」と呼ぶ。
- **出発点**: 変化の始まりの時刻の値。
- **印**: 呼び手が変化に付ける、dola が意味を見ない数。使い手（`window-timed-directives`）は「台本の主の流れが始めたか、並走の流れが始めたか」に使い、早送りで主の流れの変化だけを終わりの値にする。
- **刻む**: 呼び手が時刻を渡し、その時刻の値を dola に出させること。
- **読み手**: CSS の書き方の文字列から形を得る、dola の入口。
- **呼び手**: dola と wintf を使う側（areka の機能・後の spec・crates.io の利用者）。

## Boundary Context
- **In scope**:
  - CSS の形の語彙と式（名前の 5 語・`step-start`・`step-end`・`cubic-bezier`・`steps`・`linear()`）。今ある形はそのまま残す。
  - CSS の書き方の文字列から形を得る読み手 1 つと、形を CSS の書き方へ書き戻すこと。
  - 走らせる仕組みを通さず、形と進み具合から値を直接得ること。
  - 文書を使わずに実行時の値から直接の変化を始める口・印で選んで終わりの値にする口・変数の名前で止める口・変数の値を読む口（4 つの口）と、変化に印を持たせること。
  - wintf の `DolaAnimator` から 4 つの口を呼べること・口を呼んだときの起床の旗・フレームの処理の途中から呼べる刻み・刻みの置き場の説明。
  - 時刻を外から渡す決定論のテストと、dola の説明書（README）。
- **Out of scope**:
  - 台本の `--easing`（名前・値の包み方・読めない値の扱い）と、時間つきの窓の指令（`\![move]` の時間・`\![moveasync]`・`\![set,alpha]`・`\![set,scaling]`）そのもの＝`window-timed-directives`。
  - 窓の値（位置・不透明度・倍率）へ書く係と、早送りのときにどの印の変化をいつ終えるかを決めること＝使い手の spec。
  - pattern定義のコマ間をつなぐ書き方（`animation*.pattern*` の末尾のオプション）と、そこでのカンマの区切りの衝突＝後の使い手。
  - element を名指しして動かすこと・element 単位の変換（`text-reveal-dance` の言う字ごとの変換を含む）・回転。
  - `currentghost.*` の途中の値（`currentghost-property-others`）。
  - スプリング（物理）の専用の語・パスに沿う動き・3 つ以上のキーフレームをつなぐ書き方（CSS の `@keyframes` に当たるもの）。
  - 網羅台帳（`sakura-script.toml`）・`doc/COMPAT_ARCHITECTURE.md` §8 への行（台本と定義ファイルの書き方を足さないため）。
  - SSP の既定の速さの形を測って写すこと・設定画面。
- **Adjacent expectations**:
  - `window-timed-directives` は、この spec の 4 つの口・読み手・形だけを使い、補間の式と経過時間の計算を areka の側に書かない。読み手が誤りを返したとき（読めない `--easing`）に等速へ置き換えるか指令ごと捨てるかは、同 spec が決める。
  - 同じウェーブ（C40）の `idle-talk-growth-followup` は wintf の `ecs/dola/` に触らない。どの spec も `Cargo.toml`・`Cargo.lock` を触らない（ウェーブの約束）。
  - 文書の変化（今のストーリーボードの実行）の振る舞いは、この spec で変えない。
  - `text-reveal-dance`・`shell-multi-compose`・`currentghost-property-others`（途中の値を読む）も、この spec の形と口を使う側で、この spec はそれらの書き方や値の置き場を決めない。

## Requirements

### Requirement 1: CSS の形の式

**Objective:** As a シェルとゴーストの作者（使い手の spec を通して）, I want Web の見本集やカーブの編集の道具で作った CSS のイージングの値が、同じ意味で効くこと, so that 速さの形で動きの感触を作れる

#### Acceptance Criteria

1. The dola shall 形 `linear`（キーワード）を、進み具合をそのまま返す形として評価する。
2. The dola shall 形 `ease`・`ease-in`・`ease-out`・`ease-in-out` を、CSS Easing Functions の定義どおり、それぞれ `cubic-bezier(0.25,0.1,0.25,1)`・`cubic-bezier(0.42,0,1,1)`・`cubic-bezier(0,0,0.58,1)`・`cubic-bezier(0.42,0,0.58,1)` と同じ値で評価する。
3. When 形 `cubic-bezier(x1,y1,x2,y2)` を進み具合 p で評価するとき, the dola shall 始点 (0,0)・制御点 (x1,y1)・(x2,y2)・終点 (1,1) の 3 次ベジェ曲線の x が p になる点を求め、その点の y を返す。
4. The dola shall `cubic-bezier` の評価で、x1・x2 が 0〜1 のどの値でも、返す値と真の値との差を 0.001 以内に収める〔仮定: 誤差の上限＝OPEN QUESTION 4〕。
5. When y1 または y2 が 0〜1 の外にあるとき, the dola shall 返す値を 0〜1 に丸めず、曲線どおりに 0〜1 の外へ出る値（行き過ぎて戻る値）を返す。
6. The dola shall 形 `steps(n, 位置)` を CSS Easing Functions の定義どおり評価し、位置の語として `jump-start`・`jump-end`・`jump-none`・`jump-both`・`start`・`end` を受け、位置を省いたときは `end` として扱う。
7. The dola shall 形 `step-start` を `steps(1, start)` と、形 `step-end` を `steps(1, end)` と同じ値で評価する。
8. The dola shall 形 `linear(点の列)` を CSS Easing Functions Level 2 の定義どおり評価する（各点の出力の値・省ける入力の位置〔百分率〕・省いた入力の位置の均等な割り付け・前の点より小さい入力の位置の補正・同じ入力の位置に並ぶ点での段差・点と点の間の直線の補間）。
9. The dola shall 名前の 5 語と `cubic-bezier` の形で、進み具合 0 に正確に 0 を、進み具合 1 に正確に 1 を返す（変化の終わりの時刻に、終わりの値へ正確に着く）。
10. If 進み具合として 0 未満・1 超・有限でない数が渡されたとき, the dola shall 異常終了せず、0 未満は 0、1 超は 1、非数は 0 として評価する〔仮定: 非数の扱い＝OPEN QUESTION 4〕。

### Requirement 2: 文字列から形を得る読み手

**Objective:** As a 使い手の spec の作り手（台本の `--easing`・後の pattern定義）, I want CSS の書き方の文字列から形を得る道が dola に 1 つだけ在ること, so that 台本と定義ファイルが同じ読み方・同じ誤りの判定を使え、areka の中に別の読み手を作らずに済む

#### Acceptance Criteria

1. When CSS の書き方の文字列を読むよう頼まれたとき, the 読み手 shall 名前の 5 語・`step-start`・`step-end`・`cubic-bezier(…)`・`steps(…)`・`linear(…)` を、Requirement 1 の形として返す。
2. The 読み手 shall CSS の字句の決まりどおり、キーワード・関数の名前・`steps` の位置の語の英字の大小を区別せず、文字列の前後の空白と、括弧の中の区切りのカンマの前後の空白を許す。
3. The 読み手 shall 数を CSS の数の書き方（符号・小数点・指数の表記）で読み、`linear()` の入力の位置を百分率（`%` を付けた数）で読み、`linear()` の 1 点に入力の位置を 0〜2 個付けた形を受ける。
4. If 文字列が知らない語・閉じていない括弧・足りない引数・余分な引数・括弧の後ろの余計な文字・数として読めない字を含むとき, the 読み手 shall 形を返さず、読めなかった所（文字列の中の位置）と理由を添えた誤りを返す。
5. If `cubic-bezier` の x1 または x2 が 0〜1 の外にあるとき, the 読み手 shall CSS で不正な値として誤りを返す。
6. If `steps` の段の数が正の整数でない（`jump-none` のときは 2 以上の整数でない）とき, the 読み手 shall CSS で不正な値として誤りを返す。
7. If `linear()` が CSS Easing Functions Level 2 で不正とされる形（点が 2 つ未満など）であるとき, the 読み手 shall CSS で不正な値として誤りを返す。
8. If 読んだ数が有限でない（非常に大きな指数で無限大になるものを含む）とき, the 読み手 shall 誤りを返す。
9. The 読み手 shall 誤りのときに既定の形（等速など）へ置き換えず、置き換えるか捨てるかを呼び手に任せる。
10. The 読み手 shall どんな文字列（空・制御文字・全角の字・とても長い文字列を含む）を渡されても異常終了しない。
11. The 読み手 shall `linear()` の点の数に独自の上限を設けない。
12. The 読み手 shall CSS の書き方に無い区切り・別名を受けない（受ける語の範囲は OPEN QUESTION 1・2 で決める）〔仮定: CSS の書き方だけを受ける〕。

### Requirement 3: 書き戻しと直接の評価と今ある形との両立

**Objective:** As a dola を使う開発者（crates.io の利用者を含む）, I want 新しい形を足しても今の形と文書がそのまま動き、形を単独でも使えること, so that 今ある利用者を壊さず、後の使い手が同じ式を使い回せる

#### Acceptance Criteria

1. When CSS の形を CSS の書き方の文字列へ書き戻すよう頼まれたとき, the dola shall 読み手で読み直すと同じ形（同じ評価の値）になる文字列を返す。
2. The dola shall 呼び手が、変化を走らせる仕組みを通さずに、形と進み具合から変えた進み具合を直接得られるようにする。
3. The dola shall 今ある形（名前つき 31 語と 2 つの 1 次元のベジェ）の評価の値を、この spec の前と同じにする。
4. The dola shall 今の書き方で書いた文書（形の欄を含む）を、この spec の前と同じ形として読み、同じ書き方で書き出す。
5. Where 文書の形の欄に CSS の形を書いたとき, the dola shall その形を読み書きの往復で失わず、同じ評価の値を保つ〔仮定: 文書でも CSS の形を使える＝OPEN QUESTION 3〕。
6. The dola shall 今ある公開の口（文書の読み込み・名前で始める・一時停止・再開・終える・取り消す・締め切りで終える・刻む・購読）の振る舞いを、この spec の前と同じにする。

### Requirement 4: 実行時の値から直接の変化を始める

**Objective:** As a 使い手の spec の作り手（時間つきの窓の指令・舞台の転換）, I want 文書を組まずに「この変数を、今の値から終わりの値へ、この時刻までに、この形で」を 1 回の頼みで始められること, so that 台本の指令 1 つを、実行時の値からそのまま動かせる

#### Acceptance Criteria

1. When 呼び手が「変数の名前と終わりの値の組（1 つ以上）・各変数の出発点（省ける）・始まりの時刻・終わりの時刻・形（省ける）・値の範囲（省ける）・印」を渡して変化を頼んだとき, the dola shall 文書を読み込んでいなくても、その変化を始める。
2. When 1 回の頼みに変数を 2 つ以上入れたとき, the dola shall それらを同じ始まりと終わりの時刻・同じ形で一緒に動かす（例: 位置の x と y、倍率の横と縦）。
3. Where 出発点を渡したとき, the dola shall その値から始める。
4. Where 出発点を省いたとき, the dola shall 始まりの時刻でのその変数の値から始める（同じ変数に走っている変化が在ればその変化の始まりの時刻での途中の値、無ければ最後に出した値）。
5. If 出発点を省き、その変数の値をまだ一度も持っていないとき, the dola shall 変化を始めず、どの変数の出発点が決まらないかを添えた誤りを返す。
6. When 同じ変数に走っている直接の変化が在る所へ新しい変化（直接の変化でも文書の変化でも）を始めたとき, the dola shall 前の直接の変化を新しい変化の始まりの時刻での途中の値で止め、新しい直接の変化はその値（または渡した出発点）から続ける（前の変化の終わりの値へ飛ばさない）。
7. When 同じ変数に走っている文書の変化が在る所へ新しい直接の変化を始めたとき, the dola shall 文書の変化を、その文書に書いた割り込みの方針どおりに（今と同じく）終え、出発点を省いたときはその後のその変数の値を出発点とする。
8. When 終わりの値が今の値や走っている変化の終わりの値と同じであるとき, the dola shall 頼みを省かずに、頼まれたとおり変化を始める。
9. Where 形を省いたとき, the dola shall 等速（形 `linear` と同じ値）で変える。
10. If 終わりの値・出発点・範囲に有限でない数があるとき、または範囲の下限が上限より大きいとき, the dola shall 変化を始めず、理由を添えた誤りを返す。
11. If 1 回の頼みに同じ変数の名前が 2 度入っているとき, the dola shall 変化を始めず、誤りを返す。
12. The dola shall 印を意味を見ない数として受け、変化が終わるまで変化と一緒に覚える。
13. When 変化を始めたとき, the dola shall 始めた変化を呼び手が後で見分けられる番号と、終わりの時刻を返す。

### Requirement 5: 直接の変化の時刻と値の決まり

**Objective:** As a ゴーストを見ている利用者, I want 動きが更新の遅れや間隔に左右されず、決めた時刻に正確に終わること, so that 動きがもたつかず、台本の時刻とずれない

#### Acceptance Criteria

1. The dola shall 直接の変化の値を、「始まりの時刻・終わりの時刻・出発点・終わりの値・形・刻んだ時刻」だけで決まる値として出す（刻んだ回数や間隔に依らない）。
2. When 刻んだ時刻が始まりの時刻より後で終わりの時刻より前であるとき, the dola shall 進み具合を形で変えた割合で、出発点と終わりの値の間（形が行き過ぎるときはその外）の値を出す。
3. When 刻んだ時刻が終わりの時刻以上になったとき, the dola shall 終わりの値を正確に出し、その変化を終える。
4. If 終わりの時刻が始まりの時刻以下であるとき, the dola shall 誤りにせず、次に刻んだときに終わりの値を出してその変化を終える（すぐ値を替える指令も同じ道で通せる）。
5. When 前の刻みから長い時間が空いて刻んだとき, the dola shall 途中の時刻を飛ばし、刻んだ時刻の値を出す（遅れた分だけ進める）。
6. Where 値の範囲を渡したとき, the dola shall 出す値を範囲の中に収める（行き過ぎる形でも範囲の外の値を出さない。例: 不透明度 0〜100）。
7. Where 値の範囲を渡していないとき, the dola shall 行き過ぎる形の値を丸めずに出す。
8. When 同じ時刻で 2 度続けて刻んだとき, the dola shall 2 度目に値の変化を出さない。
9. When 変数を購読している呼び手が刻んだとき, the dola shall 直接の変化で変わった変数の値を、文書の変化と同じ形の差分で出す。

### Requirement 6: 印で選んで終わりの値にする

**Objective:** As a 使い手の spec の作り手（早送り）, I want 同じ印を持つ変化だけを 1 回の頼みで終わりの値にできること, so that 台本の主の流れが始めた動きだけを飛ばし、並走の流れの動きは続けられる

#### Acceptance Criteria

1. When 呼び手が印を 1 つ渡して終わりの値にするよう頼んだとき, the dola shall 走っている直接の変化のうち印が合う物の全部を終わりの値にして終え、終えた変化の数を返す。
2. The dola shall 印の合わない直接の変化と、文書の変化を、その頼みで終えない。
3. When 印で終えた後に、頼みと同じ時刻で刻んだとき, the dola shall その刻みで終えた変数の終わりの値を出す。
4. When 印が合う変化が 1 つも無いとき, the dola shall 何も変えず、0 を返す。

### Requirement 7: 止める・値を読む

**Objective:** As a 使い手の spec の作り手（`\![moveasync,cancel]`・位置をじかに置く指令・途中の値を見たい読み手）, I want 変数の名前で動きをその場で止め、今の値をいつでも読めること, so that 呼び手が変化の番号を覚えずに済み、途中の値を必要なときに取りに行ける

#### Acceptance Criteria

1. When 呼び手が変数の名前と時刻を渡して止めるよう頼んだとき, the dola shall その変数を動かしている変化を、渡した時刻での値で止める〔仮定: 同じ頼みで一緒に動く変数も一緒に止まり、文書の変化も止める対象に入る＝OPEN QUESTION 5〕。
2. When 止めた後に刻んだとき, the dola shall 止めた変数の値を、次の変化が始まるまで変えない。
3. When 走っている変化の無い変数を止めるよう頼まれたとき, the dola shall 何も変えず、誤りにしない。
4. When 呼び手が変数の名前で値を問うたとき, the dola shall 最後に刻んだ（または止めた・印で終えた）時点のその変数の値を返す（変化の途中なら途中の値）。
5. If 問われた変数の値をまだ一度も持っていないとき, the dola shall 値が無いことを返す（0 や誤りにしない）。

### Requirement 8: wintf の `DolaAnimator` からの結線

**Objective:** As a 使い手の spec の作り手（areka の毎フレームの処理）, I want 窓のエンティティの `DolaAnimator` から 4 つの口を呼び、頼んだのと同じフレームで値を窓へ書けること, so that 動きが 1 フレーム遅れず、動いていないときは待機の CPU を増やさない

#### Acceptance Criteria

1. The wintf shall `DolaAnimator` から、包んだ dola の 4 つの口（始める・印で終える・止める・値を読む）と購読を呼べるようにする。
2. When `DolaAnimator` が始める・印で終える・止めるの頼みを受けたとき, the wintf shall 次のフレームが確かに来るよう、起床の旗を立てる。
3. While どれかの `DolaAnimator` に走っている変化があるとき, the wintf shall 刻むたびに起床の旗を立て、毎フレームを起こし続ける。
4. While どの `DolaAnimator` にも走っている変化が無いとき, the wintf shall `DolaAnimator` のためにフレームを起こさない。
5. The wintf shall 全部の `DolaAnimator` をフレームの時刻で刻む働きを、フレームの処理の途中から呼べる形で出し、呼び手が「口を呼ぶ → 刻む → 値を読んで書く」を同じフレームの中で行えるようにする。
6. When 呼び手が同じフレームの中で変化を始めてから、そのフレームの時刻で刻んだとき, the wintf shall そのフレームの時刻の値（長さ 0 なら終わりの値）を、そのフレームの中で読めるようにする。
7. If `DolaAnimator` への頼みが dola の誤りで失敗したとき, the wintf shall その誤りを呼び手へ返し、黙って捨てない。
8. The wintf shall 刻む働きの置き場の説明を「口を呼ぶ所より後・値を書く所より前」に合わせる（「フレームの処理の先頭に置く」という今の説明を残さない。先頭に置くと、同じフレームで始めた変化が次のフレームまで出ないため）。

### Requirement 9: 決定論のテストと説明書

**Objective:** As a 開発者, I want 形と口の振る舞いが時刻を注入する決定論のテストで固定され、説明書で引けること, so that 後の使い手が同じ値と同じ決まりに頼れる

#### Acceptance Criteria

1. The element-animation-easing の作業 shall Requirement 1〜8 の振る舞いを、時刻を外から渡して途中の値を検査する決定論のテストで固定する（本物の時計と実機の走りに頼らない）。
2. The element-animation-easing の作業 shall 形の式のテストに、少なくとも次の見本の値を入れる: `ease` の進み具合 0.5 で約 0.8024（差 0.001 以内）・`steps(4, end)` の 0.3 で 0.25・`steps(4, start)` の 0.3 で 0.5・`linear(0, 0.25 75%, 1)` の 0.375 で 0.125・`cubic-bezier(0.34,1.56,0.64,1)` の途中で 1 を超える値。
3. The element-animation-easing の作業 shall 読み手のテストに、Requirement 2 の受ける書き方と誤りの全部の種類（知らない語・括弧・引数の数・CSS で不正な値・有限でない数・異常な文字列）と、書き戻しの往復を入れる。
4. The element-animation-easing の作業 shall 口のテストに、出発点の 3 つの決まり・割り込み・同じ終わりの値・長さ 0・遅れた刻み・範囲・同じ時刻の 2 度の刻み・印の選び分け・止める・値を読む・wintf の同じフレームの読み取りと起床の旗の立ち方を入れる。
5. The element-animation-easing の作業 shall dola の説明書（README）に、CSS の形の語彙（書き方・意味・誤りになる値）・今ある 1 次元のベジェと CSS の `cubic-bezier` が別物であること・4 つの口の使い方・直接の変化の時刻と出発点の決まりを書く。

### Requirement 10: 依存と環境

**Objective:** As a 開発者, I want この spec が外部の依存を増やさず、dola の環境に依らない性質を保つこと, so that 同じウェーブのほかの spec と依存の席を取り合わず、crates.io の利用者の環境を狭めない

#### Acceptance Criteria

1. The element-animation-easing の作業 shall 外部の依存を足さず、ワークスペースの依存の定義と依存のロックファイルを変えない。
2. The dola shall 形の式・読み手・4 つの口を、Windows 以外の環境でもコンパイルでき、同じ値を返す形で持つ。
3. The dola shall 4 つの口と読み手の失敗を、異常終了でなく誤りの値で返す。
