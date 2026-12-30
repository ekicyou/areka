# Requirements Document

## Project Description (Input)

- **だれが困っているか**: ゴーストの作者。シェルのアニメーションを、始めた後に台本から操れない。
- **今の状況**（2026-12-30 に `main` の `51b6da6` で確かめた）:
  - `\![anim,…]` は、受け手の表に行が無く、記録のほかに何も起こさない。
  - `\i[ID,wait]` と `\__w[animation,ID]` は知らないタグとして捨てられる。アニメーションは出ず、台詞も待たない。
  - アニメーションを始める `\i[ID番号]` もまだ動かない。`seriko-script-triggers` はタスク分解まで済み、実装はこれからである。
- **何を変えるか**: 網羅台帳の 8 行の指令を働かせる。アニメーションを終える・一時停止する・再開する・ずらす・重ねる、終わるまで台詞を待たせる、の 6 つができるようになる。

出どころは `brief.md`（後の節が前の節を上書きする）。

## Introduction

正典（ukadoc）が書くことは次のとおり。引用は 2026-12-30 に引いた文である。`\i[ID番号]` から `\![anim,add,…]` までの頁は https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html 、`animation*.name` の頁は https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html である。

| 項目 | 正典の文 | 対応 |
|---|---|---|
| `\i[ID,wait]` | 「ID番号のサーフェスアニメーションを待ちながら表示する。surfaces.txtのanimation*.nameで定義された文字列をIDの代わりに使用できる。waitの省略時は\i[ID番号]と同じで、待たずに次へ進む。」 | SSP |
| `\__w[animation,ID]` | 「ID番号のアニメーションが完了するまで待機。」 | SSP |
| `\![anim,clear,ID]` | 「ID番号のサーフェスアニメーションの再生を終了する。」記述例「ここで、まだ再生中でも強制終了させる。」 | SSP |
| `\![anim,stop,ID]` | 「ID番号のサーフェスアニメーションの再生を終了する(clearと同じ)。」 | CROW / SSP |
| `\![anim,pause,ID]` | 「ID番号のサーフェスアニメーションを一時停止する。サーフェス変更(\s[ID]実行)まで有効。」 | SSP |
| `\![anim,resume,ID]` | 「上記の一時停止を解除する。」 | SSP |
| `\![anim,offset,ID,x座標,y座標]` | 「ID番号のサーフェスアニメーションの位置を指定した座標分ずらす。着せ替えもずらすことが出来る。サーフェス変更(\s[ID]実行)まで有効。」x座標「右へずらすピクセル数。左は負の値。省略時は0。」y座標「下へずらすピクセル数。上は負の値。省略時は0。」 | SSP |
| `\![anim,add,overlay,ID]` | 「ID番号のサーフェスを現サーフェスに重ねる。」（ほかの形は次の表） | CROW |
| `animation*.name` | 「アニメーションの名前。animationIDと同様に、\i[]タグ・\![anim]タグ・start,stop・exclusivemodeなどのID欄に使用できる。」 | SSP 2.8.24 |
| さくらスクリプトの寿命 | 「基本的に、スクリプト終了(\eの実行時)まで。次のスクリプト実行時には解除されている」「例外となるものは、各さくらスクリプトの説明に付記」 | − |

`\![anim,add,overlay,ID]` の項目には、次の 7 つの形が書いてある。`\![anim,add,text,…]` は別の項目（対応は CROW）で、この spec の範囲の外である。

| 形 | 正典の文 |
|---|---|
| `\![anim,add,overlay,ID]` | 「ID番号のサーフェスを現サーフェスに重ねる。」 |
| `\![anim,add,overlayfast,ID]` | 「ID番号のサーフェスを現サーフェスにoverlayfastで重ねる。」 |
| `\![anim,add,base,ID]` | 「現ベースサーフェスをID番号のサーフェスに変更する。」 |
| `\![anim,add,move,x,y]` | 「現サーフェスをXY座標に移動して表示。」 |
| `\![anim,add,overlay,ID,x,y]` | 「ID番号のサーフェスを現サーフェスにXY座標に移動して重ねる。」 |
| `\![anim,add,overlay,ID,x,y,表示時間,ID,x,y,表示時間,…]` | 「重ねたサーフェスをアニメーションする。(時間はms)」 |
| 上の形の末尾に`,アニメーションタイミング`を足した形 | 「アニメーションタイミングにはrunonce、alwaysが指定できる。」 |

正典も `brief.md` も決めていない所は、仮の決めで書いた。**【仮定 N】** の番号は、末尾の「未決の問い」の表を指す。仮定は開発者の承認をまだ受けていない。

この文書で使う語:

- **今の面**: そのスコープが今表示しているシェルのサーフェス。中に置いた部品の面は含まない（`seriko-script-triggers` と同じ）。
- **8 つの指令**: `\i[ID,wait]`・`\__w[animation,ID]`・`\![anim,…]` の `clear`・`stop`・`pause`・`resume`・`offset`・`add`（`text` を除く）。
- **面を出す**: `\s[ID]` が実行されること。同じ番号の面の出し直しと、`\s[-1]` で隠すことを含む。【仮定 1】
- **再生の終わり**: 最後のコマの番が来た時刻。最後の絵が残っていても、そこで終わったと数える（`exclusive` の「終了」と同じ）。
- **待つ指令**: `\i[ID,wait]` と `\__w[animation,ID]`。
- **足した絵**: `\![anim,add,…]` が作った、シェルの定義に無い絵。
- **警告**: 既定の記録の水準で見える記録。

## Boundary Context

- **In scope**: 8 つの指令の働き、相手の選び方と選べないときの扱い、待ちの解け方、MCP の `check_script` と厳しい検査の答え、決定論のテスト、検体での実機の確かめ、網羅台帳の 8 行と `doc/compat-architecture.md` §8。
- **Out of scope**:
  - `\i[ID番号]`、`animation*.name` の読み取り、`yen-e`、`never`（`seriko-script-triggers`）。
  - `\__w[時間]`・`\__w[clear]`（`talk-flow-tags`）。
  - `\![anim,add,text,…]`、`\![effect,…]`・`\![effect2,…]`・`\![filter,…]`。
  - キーフレームの動きを始める・止める指令（`keyframe-script-control`）。
  - `OnSurfaceChange`・`OnSurfaceRestore`、アニメーションの終わりを SHIORI へ知らせるイベント。
  - surfaces.txt の書式、自動の再生の決まり（間隔・抽選・排他）、バルーンの面のアニメーション。
- **Adjacent expectations**:
  - `seriko-script-triggers` の実装が先に `main` に入っている（2026-12-30 の時点では未実装）。番号と名前から相手を選ぶ決まり、アニメーションを始める決まり、診断の種類 `missing_animation` は、同 spec の物を使う。
  - `talk-flow-tags` とはどちらが先に入ってもよい。同 spec は、`\__w` の第 1 引数が `animation` の形をこの spec に残している。
  - `check-script-arg-checks`（タスク分解まで済み・未実装）とはどちらが先に入ってもよい。「何もしない」「一部を読まない」「未対応」の診断の文面は同 spec の決めを使い、この spec が先なら必要な分を作る。
  - `parallel-visual-script`（着地済み）は、パラレルの流れに書いた `\![anim,…]` を今も受け手へ届ける。この spec は受け手を作る。`\i` と `\__w[animation,ID]` をパラレルの流れで当てる登録は、`seriko-script-triggers` に無ければこの spec が足す。
  - pattern定義の `stop` と `move`（`seriko-pattern-calls`）・`exclusive`（`seriko-animation-options`）の決まりは変えず、台本からの指令に同じ決まりを当てる。
  - 話を先へ進める機能（`talk-fast-forward`）は未実装である。待つ指令の飛ばし方は、同 spec がこの spec の待ちに合わせて決める。

## Requirements

### Requirement 1: 相手の選び方
**Objective:** As a ゴーストの作者, I want 8 つの指令で `\i` と同じように相手を指せること, so that 指令ごとに書き方を覚え直さずに済む

#### Acceptance Criteria
1. When `\![anim,clear|stop|pause|resume|offset,ID,…]` か待つ指令が実行されたとき, the areka shall 今のスコープの今の面から、ID の指すアニメーションを相手に選ぶ。【仮定 2】
2. When ID の欄にアニメーションの名前が書かれているとき, the areka shall `\i[名前]` と同じ決まりで相手を 1 つ選ぶ。`\__w[animation,名前]` にも同じに当てる。【仮定 3】
3. When `\s[面]` のすぐ後に 8 つの指令が書かれているとき, the areka shall 切り替えた後の面に当てる。
4. If 指した番号か名前のアニメーションが今の面に無いとき, then the areka shall 何もせず、スコープ・面の番号・書かれた ID を添えて警告し、待たずに台本を続ける。
5. If 今のスコープが面を表示していないとき, then the areka shall 何もせず、スコープと書かれた引数を添えて警告し、待たずに台本を続ける。
6. If ID が書かれていないとき, then the areka shall 何もせずに警告し、待たずに台本を続ける。
7. If `\![anim]` の第 1 引数が `clear`・`stop`・`pause`・`resume`・`offset`・`add` のどれでもないとき, then the areka shall 何もせず、書かれた引数を添えて警告し、台本を続ける。

### Requirement 2: 終える（`clear`・`stop`）
**Objective:** As a ゴーストの作者, I want 長いアニメーションを台詞の途中で終わらせられること, so that 場面が変わった後に前の仕草が残らない

#### Acceptance Criteria
1. When `\![anim,clear,ID]` が実行されたとき, the areka shall 相手の再生をその時刻に終え、相手の絵を消す。【仮定 4】
2. When 再生を終えて最後の絵だけが残っている相手に `\![anim,clear,ID]` が実行されたとき, the areka shall その絵を消す。【仮定 4】
3. The areka shall `\![anim,stop,ID]` を `\![anim,clear,ID]` と同じに働かせる。
4. When 自動で始まるアニメーション（`random`・`periodic` など）が `clear` で終えられたとき, the areka shall 次に始まる時機が来たら、今までの決まりで再び始める。【仮定 5】
5. When `always` のアニメーションが `clear` で終えられたとき, the areka shall pattern定義の `stop` で止めたときと同じに、面を出すまで止めたままにする。`bind+always` は、着せ替えを無効にしてからもう一度有効にしたときも、当たり判定に乗っている間だけ動く物は、乗り直したときも始める。【仮定 5】
6. When 有効な着せ替え（interval が `bind` だけ）が `clear` で指されたとき, the areka shall 絵を消さず、着せ替えの有効・無効を変えない。【仮定 4】
7. When 排他のアニメーションが `clear` で終えられたとき, the areka shall 今の「終了」の決まりをその時刻に当てる。
8. When 再生しておらず絵も残っていない相手に `clear` が実行されたとき, the areka shall 何もせず、警告しない。
9. When 相手の pattern定義の `move` がキャラクターをずらした後に `clear` が実行されたとき, the areka shall ずれを戻さない。pattern定義の `stop` で止めたときと同じである。【仮定 4】

### Requirement 3: 一時停止と再開（`pause`・`resume`）
**Objective:** As a ゴーストの作者, I want 動きを途中で止めて後で続けられること, so that 大事な台詞の間だけ静かにさせられる

#### Acceptance Criteria
1. When `\![anim,pause,ID]` が実行されたとき, the areka shall 再生中の相手を、その時刻に出ている絵のまま止める。
2. When 一時停止中の相手に `\![anim,resume,ID]` が実行されたとき, the areka shall 止めたコマの残りの待ち時間から再生を続ける。
3. While 相手が一時停止しているとき, the areka shall 台本・ほかのアニメーション・ほかのスコープの進み方を変えない。
4. When 相手のスコープが面を出したとき, the areka shall 一時停止を捨てる。
5. When 一時停止を書いた台本が終わったとき, the areka shall 一時停止を続ける。次の台本が始まったときも同じとする。
6. While 相手が一時停止しているとき, the areka shall 相手を再生中と数え、自動で始まる時機が来ても始め直さない。排他のアニメーションなら、排他も続ける。【仮定 6】
7. When 一時停止中の相手が `\i` かほかのアニメーションの呼び出しで始められたとき, the areka shall 一時停止を捨て、最初の pattern から再生する。【仮定 6】
8. When 再生していない相手に `pause` が、または一時停止していない相手に `resume` が実行されたとき, the areka shall 何もせず、後の再生にも影響を残さない。【仮定 6】

### Requirement 4: ずらす（`offset`）
**Objective:** As a ゴーストの作者, I want アニメーションと着せ替えの位置をずらせること, so that 1 つの絵を台詞に合わせて別の場所に出せる

#### Acceptance Criteria
1. When `\![anim,offset,ID,x座標,y座標]` が実行されたとき, the areka shall 相手の絵を、定義の位置から右へ x・下へ y ずらして表示する。負の値は左と上へずらす。
2. When 着せ替えのアニメーションが `offset` で指されたとき, the areka shall 着せ替えの絵を同じにずらす。
3. When x座標か y座標が省かれているとき, the areka shall 省かれた値を 0 とする。
4. When 同じ相手に `offset` が 2 回以上実行されたとき, the areka shall 前のずれに足さず、最後の値に置き換える。【仮定 7】
5. The areka shall ずれの値に、サーフェスの表示倍率を掛ける。【仮定 8】
6. While 相手が再生していないとき, when `offset` が実行されたとき, the areka shall ずれを覚え、面を出すまでの間に始まった再生に当てる。【仮定 7】
7. When 相手の再生が終わったか始め直されたとき, the areka shall ずれを保つ。
8. When 相手のスコープが面を出したとき, the areka shall ずれを 0 に戻す。
9. When ずれを書いた台本が終わったとき, the areka shall ずれを保つ。次の台本が始まったときも同じとする。
10. The areka shall `offset` で、キャラクターの窓の位置と、ほかのアニメーションの絵の位置を変えない。
11. If x座標か y座標が整数として読めないとき, then the areka shall 何もせず、書かれた引数を添えて警告する。

### Requirement 5: アニメーションの終わりを待つ（`\i[ID,wait]`・`\__w[animation,ID]`）
**Objective:** As a ゴーストの作者, I want 仕草が終わってから次の台詞を出せること, so that 動きと言葉の間合いをそろえられる

#### Acceptance Criteria
1. When `\i[ID,wait]` が実行されたとき, the areka shall `\i[ID番号]` と同じ決まりで相手を始め、その再生の終わりまで、後ろの字と命令を進めない。
2. When 再生中の相手に `\__w[animation,ID]` が実行されたとき, the areka shall 何が始めた再生かを問わず、その再生の終わりまで後ろの字と命令を進めない。
3. When 再生していない相手（コマの進まない着せ替えと、止めた `always` を含む）に `\__w[animation,ID]` が実行されたとき, the areka shall 待たずに台本を続け、警告しない。
4. When 再生の終わりで待ちが解けたとき, the areka shall 後ろの字と命令の時刻を再生の終わりの時刻から数え、更新の遅れを積み上げない。
5. If `\i[ID,wait]` の相手が排他の決まりで始められなかったとき, then the areka shall 待たずに台本を続け、理由を記録する。
6. When `wait` の欄が空のとき（`\i[ID,]`）, the areka shall `\i[ID番号]` と同じに扱う。
7. If `\i` の第 2 引数が空でも `wait` でもないか、引数が 3 つ以上あるとき, then the areka shall 読めない引数だけを使わずに警告し、読めた引数で働かせる。【仮定 9】
8. The areka shall 待つ指令で止まっていた時間を、`\__w[時間]` の経過に数えない。【仮定 10】
9. When 待つ指令が台本の最後の命令のとき, the areka shall 待ちが解けてから台本を終える。

### Requirement 6: 待ちで台本を止めたままにしない
**Objective:** As a ゴーストの利用者, I want どのシェルでも台詞が最後まで進むこと, so that 作者の書き損じやシェルの違いで会話が固まらない

#### Acceptance Criteria
1. If 待つ指令の相手が、終わりの無い再生（`always`・`bind+always`・当たり判定に乗っている間だけ動く物）をしているとき, then the areka shall 待たずに台本を続け、相手と理由を添えて警告する。`\i[ID,wait]` なら、始めることだけを行う。着せ替えを `\i[ID,wait]` で指したときの再生には終わりがあるので、5.1 のとおりに待つ。【仮定 11】
2. If 一時停止中の相手に `\__w[animation,ID]` が実行されたとき, then the areka shall 待たずに台本を続け、警告する。【仮定 11】
3. While 台本が待っているとき, when 相手が `clear`・`stop`・排他の決まり・着せ替えの無効化のどれかで終わったとき, the areka shall その時刻に待ちを解く。【仮定 12】
4. While 台本が待っているとき, when 相手のスコープが面を出したか、シェルが切り替わったか読み直されたとき, the areka shall その時刻に待ちを解く。【仮定 12】
5. While 台本が待っているとき, when 相手が最初の pattern から始め直されたか、一時停止されたとき, the areka shall その時刻に待ちを解く。【仮定 12】
6. While 台本が待っているとき, when 利用者が話を中断したか、次の台本が今の台本を置き換えたとき, the areka shall 文字の表示中と同じ決まりで台本を終え、相手の再生は続ける。【仮定 12】
7. When ゴーストが待ちの間に終了するか切り替わるとき, the areka shall 待ちのせいで終了や切り替えを遅らせない。
8. When パラレルの流れの中で待つ指令が実行されたとき, the areka shall その流れだけを待たせ、主のトークとほかの流れを待たせない。【仮定 13】

### Requirement 7: その場で絵を足す（`add`）
**Objective:** As a ゴーストの作者, I want シェルに定義の無い重ね方を台本で書けること, so that シェルを書き換えずに小物や表情を足せる

#### Acceptance Criteria
1. When `\![anim,add,overlay,ID]` が実行されたとき, the areka shall ID番号のサーフェスを、今のスコープの今の面の絵の一番手前に、描画メソッド `overlay` で重ねる。【仮定 14】
2. When `\![anim,add,overlayfast,ID]` が実行されたとき, the areka shall 7.1 と同じ絵を、描画メソッド `overlayfast` で重ねる。
3. When `\![anim,add,base,ID]` が実行されたとき, the areka shall 今の面のベースサーフェスを ID番号のサーフェスに置き換え、今の面のアニメーションの再生は続ける。
4. When `\![anim,add,move,x,y]` が実行されたとき, the areka shall pattern定義の `move` のコマと同じ決まりで、今の面を元の位置から x・y ずらして表示する。【仮定 14】
5. When `overlay` の ID の後ろに x と y が書かれているとき, the areka shall 重ねる絵を、その座標へ移して重ねる。座標には pattern定義の座標と同じに表示倍率を掛ける。
6. When `overlay` に「ID,x,y,表示時間」の組が並んでいるとき, the areka shall 組を書いた順に、それぞれ表示時間（ミリ秒）だけ見せる。
7. When 組の並びの末尾が `runonce` か、アニメーションタイミングが省かれているとき, the areka shall 並びを 1 回だけ見せ、最後の組の表示時間が過ぎたら足した絵を消す。【仮定 15】
8. When 組の並びの末尾が `always` のとき, the areka shall 面を出すまで並びを繰り返す。
9. If 組の並びの末尾が `always` で、表示時間の合計が 0 のとき, then the areka shall 繰り返さず、最後の組の絵を見せたままにして警告する。
10. When 今の面に `add` が 2 回以上実行されたとき, the areka shall `overlay`・`overlayfast` の絵は書いた順に手前へ重ね、`base` と `move` は最後の指定に置き換える。【仮定 14】
11. When 相手のスコープが面を出したとき, the areka shall `add` が足した絵・ベースサーフェスの置き換え・ずれをすべて捨てる。台本の終わりでは捨てない。【仮定 15】
12. The areka shall 足した絵を、`\i` と `\![anim,clear|stop|pause|resume|offset,…]` と待つ指令の相手にしない。【仮定 14】
13. If 指した番号のサーフェスが今のシェルに無いとき, then the areka shall タグの全体を使わず、書かれた ID を添えて警告する。
14. If 引数の数か値が 7 つの形のどれにも当たらないとき, then the areka shall タグの全体を使わず、書かれた引数を添えて警告する。【仮定 16】
15. When `\![anim,add,text,…]` が実行されたとき, the areka shall 何も表示せず、対応していないことを警告する。

### Requirement 8: 記録と台本を調べる道具
**Objective:** As a ゴーストの作者, I want 正しい指令は報告されず、書き損じは位置つきで分かること, so that 道具の答えを見て台本を直せる

#### Acceptance Criteria
1. When 正しく書いた 8 つの指令を持つ台本を `check_script` で調べるか、厳しい検査を付けて再生したとき, the areka shall それを知らないタグとしても、受け手の無い命令としても報告しない。
2. When 台本の中で面が決まっているスコープに向いた指令の相手が、その面に無いとき, the areka shall `\i[ID]` と同じ条件と文面で `missing_animation` を返す。
3. When 指令の引数が 1.6・4.11・5.7・7.14 に当たるとき, the areka shall 今ある種類 `unreadable_argument` の診断を、1.7 に当たるときは今ある種類 `unknown_command` の診断を、タグの位置を添えて返す。
4. When `\![anim,add,…]` の指すサーフェスが今のシェルに無いとき, the areka shall 今ある種類 `missing_surface` の診断を返す。
5. When `check_script` に `\![anim,add,text,…]` が渡されたとき, the areka shall 今ある種類 `ignored` の診断を返す。
6. When 厳しい検査を付けた再生が 8.2〜8.5 の指令に届いたとき, the areka shall `check_script` と同じ種類と文面で検査の記録に残す。
7. When 指令が相手を操作したか、待ちが始まったか解けたとき, the areka shall スコープ・アニメーションの番号・時刻・指令か解けた理由を、調べるときの水準の記録に残す。
8. The areka shall 8 つの指令を使わないゴーストとシェルで、絵・再生の時刻・記録を変えない。

### Requirement 9: 確かめと文書
**Objective:** As a 開発者, I want 決めた働きをテストと文書で追えること, so that `keyframe-script-control` などの後の spec が同じ決まりの上に作れる

#### Acceptance Criteria
1. The areka shall 要件 1〜8 の働きを、実際の時計に頼らず時刻を渡すテストで判定できるようにする。
2. The テスト shall 正典の記述例（`\i[2,wait]`・`\__w[animation,400]`・`clear`・`pause`・`resume`・`offset`）が、書かれた結果のとおりになることを確かめる。
3. The テスト shall 要件 6 の待ちが解ける条件を 1 つずつ起こし、台本が最後まで進むことを確かめる。
4. When 実装を終えるとき, the 開発者 shall Windows の実機で、検体を使って 8 つの指令の見え方を確かめる。
5. When 実装を終えるとき, the 開発者 shall 網羅台帳の 8 行を、着地したときの動きに合わせて直す。
6. When 実装を終えるとき, the 開発者 shall 正典が書いていない所の決めを `doc/compat-architecture.md` §8 に書き、パラレルの節の、`\![anim,…]` が何も起こさないと書いた記述を直す。
7. When 実装を終えるとき, the 開発者 shall `doc/ssp-mcp/areka-tools.md` の診断の表と例を、要件 8 の答えに合わせて直す。欄が 2 つ以上の `\i` を知らないタグとする `seriko-script-triggers` のテストも、5.7 に合わせて直す。

## 未決の問い

正典も `brief.md` も決めていない所と、その仮の決めである。要件の話し合いで開発者が決める。どれも SSP では測っていない。「議題」の列は `brief.md` の「要件の段で決めること」の番号である。

| 仮定 | 問い | 仮の決め | 理由 | ほかの案 | 議題 | 要件 |
|---|---|---|---|---|---|---|
| 1 | 同じ番号の `\s[ID]` と `\s[-1]` も、`pause`・`offset` を消すか | 消す | 正典は「サーフェス変更(\s[ID]実行)まで」と、実行を条件に書く。今の `always` の停止と `move` のずれも、同じ面の出し直しで戻る | 番号が変わったときだけ消す | − | 3.4・4.8・7.11 |
| 2 | `\![anim,…]` と `\__w[animation,ID]` はどのスコープに効くか | 今のスコープだけ | 正典はスコープを書かない。`\i` の項は「現スコープ側に」と書き、記述例も同じスコープで続けて書く | 表示中の全部のスコープ | − | 1.1 |
| 3 | `\__w[animation,ID]` に名前を書けるか | 書ける | `animation*.name` の項は「\i[]タグ・\![anim]タグ・start,stop・exclusivemodeなどのID欄」と書く。`\__w` は並びに無いが「など」がある。`\__w` の項は名前に触れない | 番号だけを受け、名前は警告する | − | 1.2 |
| 4 | `clear` の後に絵を残すか | 消して、始まる前の見た目へ戻す。最後の絵だけが残っている相手にも当てる。着せ替えの絵は消さない | pattern定義の `stop` が、再生中の相手の絵を消し、有効な着せ替えの絵は消さない。最後の絵を消すのは、正典の「終了する」を片付けと読んだため | その時のコマを残す。または、再生中でなければ何もしない | 3 | 2.1・2.2・2.6・2.9 |
| 5 | 自動で動くアニメーションは `clear` の後に再び動くか | 次の時機に再び始める。`always` は面を出すまで止める | pattern定義の `stop` と同じ決まりになる | 面を出すまで、どれも止めたままにする | 4 | 2.4・2.5 |
| 6 | 一時停止中の自動の開始・`\i`・効く相手が無い `pause` をどう扱うか | 自動では始め直さず、`\i` と呼び出しは一時停止を捨てて頭から始める。再生していない相手への `pause` は何もしない | 正典は再生中の例だけを書く。`\i` は再生中の相手を頭からやり直す決まりである | `\i` で始めても止めたままにする。`pause` を覚えて、次の再生に当てる | − | 3.6〜3.8 |
| 7 | `offset` を重ねて書いたとき足すか。再生前に書いたずれを覚えるか | 足さずに置き換え、覚えて後の再生に当てる | 「まで有効」を、位置の設定が続くことと読む。pattern定義の `move` も前のずれを置き換える | 前のずれに足す。再生中の相手だけに当てる | − | 4.4・4.6 |
| 8 | `offset` に表示倍率を掛けるか | 掛ける | pattern定義の座標と `move` のずれに掛けているので、絵の中での位置がそろう。正典は「ピクセル数」とだけ書く。`move` では SSP が倍率を掛けないと測ってあり、`offset` も SSP と違う見え方になりうる | 掛けず、画面の画素とする | 5 | 4.5 |
| 9 | `\i[2,foo]` のように `wait` でない語があるとき | 警告し、待たずに再生する | 正典は省略と `wait` だけを書く。仕草が出ないより、出る方が作者の意図に近い | タグの全体を使わない（`seriko-script-triggers` の今の決め A6 と同じ） | − | 5.7 |
| 10 | 待った時間を `\__w[時間]` の経過に数えるか | 数えない | `talk-flow-tags` の決定 13 が、長さの先に決まらない `--event=ID` の待ちを数えないと決めた。正典は「再生開始、または\xから指定ミリ秒数が経つまで待機」と書くので、字面では数える方が近い | 数える | − | 5.8 |
| 11 | 終わらない相手を待つ指令をどう扱うか | 待たずに進み、警告する。一時停止中の相手も同じ | 上限の時間を置くと、台詞が理由なく遅れて見える。`brief.md` は「止まったままにならない」ことを求める | 上限の時間（例: 1 周の長さ）だけ待つ | 1 | 6.1・6.2 |
| 12 | 待っている間に相手や話が変わったときの解き方 | 再生が終わったか、始め直されたか、一時停止されたら、その時刻に解く。利用者の中断は今の決まりのまま台本を終える。クリックで先へ進める機能は未実装なので、`talk-fast-forward` に任せる | 始め直しでも解くと、自分を呼び続けるアニメーションで固まらない | 始め直された再生の終わりまで待つ。一時停止の間は待ち続ける | 2 | 6.3〜6.6 |
| 13 | パラレルの流れの中で待つ指令を使えるか | 使え、その流れだけを待たせる | `--event=ID` つきの `\![move]` が同じ形で動いている。ただし `talk-flow-tags` の設計は、区間の中の `\__w` を「区間に書けない物」に足すと書いており、`animation` の形をどうするかは書いていない | `\__w[animation,ID]` だけは読み捨てて警告する | − | 6.8 |
| 14 | `add` をこの spec に入れるか。重ね順・位置・後からの操作はどうか | 7 つの形を全部入れる。書いた順に一番手前へ重ね、`move` は pattern定義の `move` と同じ。後から操作する口は作らない | `brief.md` の範囲に入っている。ただし `add,overlay` の対応は CROW だけで、`brief.md` が `add,text` を外した理由（対応が CROW だけ）は `overlay` にも当てはまる。`brief.md` は、タスクが 20 を超えたら `add` を切り出すとも書く | `add` を別の spec に分ける。または SSP に無いので作らない | − | 7 の全部 |
| 15 | 足した絵はいつ消えるか | 時間の無い形は面を出すまで残る。時間の並びは、タイミングを省けば `runonce` と同じで、最後の表示時間が過ぎたら消える | 正典は寿命も省略時の値も書かない。「表示時間」を、その絵を見せる長さと読む。「さくらスクリプトの寿命」の「スクリプト終了まで」に従う読み方もできる | 台本の終わりで消す。並びの最後の絵を残す | − | 7.7・7.11 |
| 16 | 正典が書かない `add` の形（`overlayfast` に座標や時間の並びを付けた形など）を受けるか | 受けず、警告する | 正典は座標と並びを `overlay` にだけ書く | `overlay` と同じに受ける | − | 7.14 |
