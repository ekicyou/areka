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

正典も `brief.md` も決めていない所は、要件の話し合いで決めた（2026-12-30 に確定。開発者が判断を `/kiro-wave` の親セッションに任せた）。**（決め N）** の番号は、末尾の「決めたこと」の表を指す。

この文書で使う語:

- **今の面**: そのスコープが今表示しているシェルのサーフェス。中に置いた部品の面は含まない（`seriko-script-triggers` と同じ）。
- **8 つの指令**: `\i[ID,wait]`・`\__w[animation,ID]`・`\![anim,…]` の `clear`・`stop`・`pause`・`resume`・`offset`・`add`（`text` を除く）。
- **面を出す**: `\s[ID]` が実行されること。同じ番号の面の出し直しと、`\s[-1]` で隠すことを含む。（決め 1）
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
  - 話を先へ進める機能（`talk-fast-forward`）は未実装である。待つ指令の飛ばし方は同 spec が決める。同 spec が先に着地していれば、アニメーションの待ちを飛ばせるようにする 2 つ（待ちの見分けと、飛ばした待ちの遅れた解きを次に当てないこと）をこの spec が足す。未着地なら同 spec が足す。

## Requirements

### Requirement 1: 相手の選び方
**Objective:** As a ゴーストの作者, I want 8 つの指令で `\i` と同じように相手を指せること, so that 指令ごとに書き方を覚え直さずに済む

#### Acceptance Criteria
1. When `\![anim,clear|stop|pause|resume|offset,ID,…]` か待つ指令が実行されたとき, the areka shall 今のスコープの今の面から、ID の指すアニメーションを相手に選ぶ。（決め 2）
2. When ID の欄にアニメーションの名前が書かれているとき, the areka shall `\i[名前]` と同じ決まりで相手を 1 つ選ぶ。`\__w[animation,名前]` にも同じに当てる。（決め 3）
3. When `\s[面]` のすぐ後に 8 つの指令が書かれているとき, the areka shall 切り替えた後の面に当てる。
4. If 指した番号か名前のアニメーションが今の面に無いとき（待ちの合計が 0 の `always` のように、絵は出ていて再生の時計だけが無い物は「無い」に数えず、`clear`・`stop`・`offset` の相手にする。決め 17）, then the areka shall 何もせず、スコープ・面の番号・書かれた ID を添えて警告し、待たずに台本を続ける。
5. If 今のスコープが面を表示していないとき, then the areka shall 何もせず、スコープと書かれた引数を添えて警告し、待たずに台本を続ける。
6. If ID が書かれていないとき, then the areka shall 何もせずに警告し、待たずに台本を続ける。
7. If `\![anim]` の第 1 引数が `clear`・`stop`・`pause`・`resume`・`offset`・`add` のどれでもないとき, then the areka shall 何もせず、書かれた引数を添えて警告し、台本を続ける。

### Requirement 2: 終える（`clear`・`stop`）
**Objective:** As a ゴーストの作者, I want 長いアニメーションを台詞の途中で終わらせられること, so that 場面が変わった後に前の仕草が残らない

#### Acceptance Criteria
1. When `\![anim,clear,ID]` が実行されたとき, the areka shall 相手の再生をその時刻に終え、相手の絵を消す。先頭の待ちが 0 の `always` の、先頭の絵も消す。（決め 4）
2. When 再生を終えて最後の絵だけが残っている相手に `\![anim,clear,ID]` が実行されたとき, the areka shall その絵を消す。（決め 4）
3. The areka shall `\![anim,stop,ID]` を `\![anim,clear,ID]` と同じに働かせる。
4. When 自動で始まるアニメーション（`random`・`periodic` など）が `clear` で終えられたとき, the areka shall 次に始まる時機が来たら、今までの決まりで再び始める。（決め 5）
5. When `always` のアニメーションが `clear` で終えられたとき, the areka shall pattern定義の `stop` で止めたときと同じに、面を出すまで止めたままにする。`bind+always` は、着せ替えを無効にしてからもう一度有効にしたときも、当たり判定に乗っている間だけ動く物は、乗り直したときも始める。（決め 5）
6. When 有効な着せ替え（interval が `bind` だけ）が `clear` で指されたとき, the areka shall 絵を消さず、着せ替えの有効・無効を変えない。（決め 4）
7. When 排他のアニメーションが `clear` で終えられたとき, the areka shall 今の「終了」の決まりをその時刻に当てる。
8. When 再生しておらず絵も残っていない相手に `clear` が実行されたとき, the areka shall 何もせず、警告しない。
9. When 相手の pattern定義の `move` がキャラクターをずらした後に `clear` が実行されたとき, the areka shall ずれを戻さない。pattern定義の `stop` で止めたときと同じである。（決め 4）
10. If 先頭の待ちが 0 の `always` をpattern定義の `stop` で止めた後に先頭の絵が残ることを、直す前のテストで確かめられたとき, then the areka shall `stop` でも先頭の絵を消す。確かめられなければ、`stop` の働きを変えない。（決め 18）

### Requirement 3: 一時停止と再開（`pause`・`resume`）
**Objective:** As a ゴーストの作者, I want 動きを途中で止めて後で続けられること, so that 大事な台詞の間だけ静かにさせられる

#### Acceptance Criteria
1. When `\![anim,pause,ID]` が実行されたとき, the areka shall 再生中の相手を、その時刻に出ている絵のまま止める。
2. When 一時停止中の相手に `\![anim,resume,ID]` が実行されたとき, the areka shall 止めたコマの残りの待ち時間から再生を続ける。
3. While 相手が一時停止しているとき, the areka shall 台本・ほかのアニメーション・ほかのスコープの進み方を変えない。止めた絵の中で自分で動く部品も止めない。（決め 6）
4. When 相手のスコープが面を出したとき, the areka shall 一時停止を捨てる。同じ番号の面の出し直しで再生が残るときは、止めたコマの続きから動かす。（決め 1）
5. When 一時停止を書いた台本が終わったとき, the areka shall 一時停止を続ける。次の台本が始まったときも同じとする。
6. While 相手が一時停止しているとき, the areka shall 相手を再生中と数え、自動で始まる時機が来ても始め直さない。排他のアニメーションなら、排他も続ける。（決め 6）
7. When 一時停止中の相手が `\i` かほかのアニメーションの呼び出しで始められたとき, the areka shall 一時停止を捨て、最初の pattern から再生する。（決め 6）
8. When 再生していない相手に `pause` が、または一時停止していない相手に `resume` が実行されたとき, the areka shall 何もせず、後の再生にも影響を残さない。（決め 6）

### Requirement 4: ずらす（`offset`）
**Objective:** As a ゴーストの作者, I want アニメーションと着せ替えの位置をずらせること, so that 1 つの絵を台詞に合わせて別の場所に出せる

#### Acceptance Criteria
1. When `\![anim,offset,ID,x座標,y座標]` が実行されたとき, the areka shall 相手の絵を、定義の位置から右へ x・下へ y ずらして表示する。負の値は左と上へずらす。
2. When 着せ替えのアニメーションが `offset` で指されたとき, the areka shall 着せ替えの絵を同じにずらす。
3. When x座標か y座標が省かれているとき, the areka shall 省かれた値を 0 とする。
4. When 同じ相手に `offset` が 2 回以上実行されたとき, the areka shall 前のずれに足さず、最後の値に置き換える。（決め 7）
5. The areka shall ずれの値に、相手の絵と同じ倍率を掛ける。利用者の表示倍率のほか、`\![set,scaling]` の倍率と裏返しを含む。（決め 8）
6. While 相手が再生していないとき, when `offset` が実行されたとき, the areka shall ずれを覚え、面を出すまでの間に始まった再生に当てる。（決め 7）
7. When 相手の再生が終わったか始め直されたとき, the areka shall ずれを保つ。
8. When 相手のスコープが面を出したとき, the areka shall ずれを 0 に戻す。
9. When ずれを書いた台本が終わったとき, the areka shall ずれを保つ。次の台本が始まったときも同じとする。
10. The areka shall `offset` で、キャラクターの窓の位置と、ほかのアニメーションの絵の位置を変えない。
11. If x座標か y座標が整数として読めないとき, then the areka shall 何もせず、書かれた引数を添えて警告する。
12. The areka shall ずらした絵のうち、シェルの描く範囲の外へ出た分を描かない。（決め 19）

### Requirement 5: アニメーションの終わりを待つ（`\i[ID,wait]`・`\__w[animation,ID]`）
**Objective:** As a ゴーストの作者, I want 仕草が終わってから次の台詞を出せること, so that 動きと言葉の間合いをそろえられる

#### Acceptance Criteria
1. When `\i[ID,wait]` が実行されたとき, the areka shall `\i[ID番号]` と同じ決まりで相手を始め、その再生の終わりまで、後ろの字と命令を進めない。
2. When 再生中の相手に `\__w[animation,ID]` が実行されたとき, the areka shall 何が始めた再生かを問わず、その再生の終わりまで後ろの字と命令を進めない。
3. When 再生していない相手（コマの進まない着せ替えと、止めた `always` を含む）に `\__w[animation,ID]` が実行されたとき, the areka shall 待たずに台本を続け、警告しない。
4. When 再生の終わりで待ちが解けたとき, the areka shall 後ろの字と命令の時刻を再生の終わりの時刻から数え、更新の遅れを積み上げない。
5. If `\i[ID,wait]` の相手が排他の決まりで始められなかったとき, then the areka shall 待たずに台本を続け、理由を記録する。
6. If `\i` の第 2 引数が `wait` でないか（`\i[ID,]` を含む）、引数が 3 つ以上あるとき, then the areka shall `seriko-script-triggers` の決めのとおり、タグの全体を使わずに警告する。（決め 9）
7. The areka shall 待つ指令で止まっていた時間を、`\__w[時間]` の経過に数えない。（決め 10）
8. When 待つ指令が台本の最後の命令のとき, the areka shall 待ちが解けてから台本を終える。

### Requirement 6: 待ちで台本を止めたままにしない
**Objective:** As a ゴーストの利用者, I want どのシェルでも台詞が最後まで進むこと, so that 作者の書き損じやシェルの違いで会話が固まらない

#### Acceptance Criteria
1. If 待つ指令の相手が、終わりの無い再生（`always`・`bind+always`・当たり判定に乗っている間だけ動く物）をしているとき, then the areka shall 待たずに台本を続け、相手と理由を添えて警告する。`\i[ID,wait]` なら、始めることだけを行う。着せ替えを `\i[ID,wait]` で指したときの再生には終わりがあるので、5.1 のとおりに待つ。（決め 11）
2. If 一時停止中の相手に `\__w[animation,ID]` が実行されたとき, then the areka shall 待たずに台本を続け、警告する。（決め 11）
3. While 台本が待っているとき, when 相手が `clear`・`stop`・排他の決まり・着せ替えの無効化のどれかで終わったとき, the areka shall その時刻に待ちを解く。（決め 12）
4. While 台本が待っているとき, when 面かシェルが替わったか、面が隠れたか、シェルが読み直されて、相手の再生が消えたとき, the areka shall その時刻に待ちを解く。シェルの差し替えと読み直しでは、「その時刻」を seriko が最後に処理した時刻とする（差はふつう 16 ミリ秒まで）。同じ番号の `\s` のように再生が続くときは、待ちも続ける。（決め 12）
5. While 台本が待っているとき, when 相手が最初の pattern から始め直されたか、一時停止されたとき, the areka shall その時刻に待ちを解く。（決め 12）
6. While 台本が待っているとき, when 利用者が話を中断したか、次の台本が今の台本を置き換えたとき, the areka shall 文字の表示中と同じ決まりで台本を終え、相手の再生は続ける。（決め 12）
7. When ゴーストが待ちの間に終了するか切り替わるとき, the areka shall 待ちのせいで終了や切り替えを遅らせない。
8. When パラレルの流れの中で待つ指令が実行されたとき, the areka shall その流れだけを待たせ、主のトークとほかの流れを待たせない。（決め 13）

### Requirement 7: その場で絵を足す（`add`）
**Objective:** As a ゴーストの作者, I want シェルに定義の無い重ね方を台本で書けること, so that シェルを書き換えずに小物や表情を足せる

#### Acceptance Criteria
1. When `\![anim,add,overlay,ID]` が実行されたとき, the areka shall ID番号のサーフェスを、今のスコープの今の面の絵の一番手前に、描画メソッド `overlay` で重ねる。（決め 14）
2. When `\![anim,add,overlayfast,ID]` が実行されたとき, the areka shall 7.1 と同じ絵を、描画メソッド `overlayfast` で重ねる。
3. When `\![anim,add,base,ID]` が実行されたとき, the areka shall 今の面のベースサーフェスを ID番号のサーフェスに置き換え、今の面のアニメーションの再生は続ける。
4. When `\![anim,add,move,x,y]` が実行されたとき, the areka shall pattern定義の `move` のコマと同じ決まりで、今の面を元の位置から x・y ずらして表示する。（決め 14）
5. When `overlay` の ID の後ろに x と y が書かれているとき, the areka shall 重ねる絵を、その座標へ移して重ねる。座標には pattern定義の座標と同じに表示倍率を掛ける。
6. When `overlay` に「ID,x,y,表示時間」の組が並んでいるとき, the areka shall 組を書いた順に、それぞれ表示時間（ミリ秒）だけ見せる。
7. When 組の並びの末尾が `runonce` か、アニメーションタイミングが省かれているとき, the areka shall 並びを 1 回だけ見せ、最後の組の表示時間が過ぎたら足した絵を消す。（決め 15）
8. When 組の並びの末尾が `always` のとき, the areka shall 面を出すまで並びを繰り返す。
9. If 組の並びの末尾が `always` で、表示時間の合計が 0 のとき, then the areka shall 繰り返さず、最後の組の絵を見せたままにして警告する。
10. When 今の面に `add` が 2 回以上実行されたとき, the areka shall `overlay`・`overlayfast` の絵は書いた順に手前へ重ね、`base` と `move` は最後の指定に置き換える。（決め 14）
11. When 相手のスコープが面を出したとき, the areka shall `add` が足した絵・ベースサーフェスの置き換え・ずれをすべて捨てる。台本の終わりでは捨てない。（決め 15）
12. The areka shall 足した絵を、`\i` と `\![anim,clear|stop|pause|resume|offset,…]` と待つ指令の相手にしない。（決め 14）
13. If 指した番号のサーフェスが今のシェルに無いとき, then the areka shall タグの全体を使わず、書かれた ID を添えて警告する。
14. If 引数の数か値が 7 つの形のどれにも当たらないとき, then the areka shall タグの全体を使わず、書かれた引数を添えて警告する。（決め 16）
15. When `\![anim,add,text,…]` が実行されたとき, the areka shall 何も表示せず、対応していないことを警告する。
16. The areka shall 足した絵のうち、シェルの描く範囲の外へ出た分を描かない。（決め 19）

### Requirement 8: 記録と台本を調べる道具
**Objective:** As a ゴーストの作者, I want 正しい指令は報告されず、書き損じは位置つきで分かること, so that 道具の答えを見て台本を直せる

#### Acceptance Criteria
1. When 正しく書いた 8 つの指令を持つ台本を `check_script` で調べるか、厳しい検査を付けて再生したとき, the areka shall それを知らないタグとしても、受け手の無い命令としても報告しない。
2. When 台本の中で面が決まっているスコープに向いた指令の相手が、その面に無いとき, the areka shall `\i[ID]` と同じ条件と文面で `missing_animation` を返す。
3. When 指令の引数が 1.6・4.11・7.14 に当たるとき, the areka shall 今ある種類 `unreadable_argument` の診断を、1.7 に当たるときは今ある種類 `unknown_command` の診断を、5.6 に当たるときは今ある種類 `unknown_tag` の診断を、タグの位置を添えて返す。`\i[]` は `seriko-script-triggers` の決めのとおり `unknown_tag` のままとする。（決め 20）
4. When `\![anim,add,…]` の指すサーフェスが今のシェルに無いとき, the areka shall 今ある種類 `missing_surface` の診断を返す。
5. When `check_script` に `\![anim,add,text,…]` が渡されたとき, the areka shall 今ある種類 `ignored` の診断を返す。
6. When 厳しい検査を付けた再生が 8.2〜8.5 の指令に届いたとき, the areka shall `check_script` と同じ種類と文面で検査の記録に残す。
7. When 指令が相手を操作したか、待ちが始まったか解けたとき, the areka shall スコープ・アニメーションの番号・時刻・指令か解けた理由を、調べるときの水準の記録に残す。
8. The areka shall 8 つの指令を使わないゴーストとシェルで、絵・再生の時刻・記録を変えない。2.10 で `stop` を直したときの、先頭の待ちが 0 の `always` の絵は除く。

### Requirement 9: 確かめと文書
**Objective:** As a 開発者, I want 決めた働きをテストと文書で追えること, so that `keyframe-script-control` などの後の spec が同じ決まりの上に作れる

#### Acceptance Criteria
1. The areka shall 要件 1〜8 の働きを、実際の時計に頼らず時刻を渡すテストで判定できるようにする。
2. The テスト shall 正典の記述例（`\i[2,wait]`・`\__w[animation,400]`・`clear`・`pause`・`resume`・`offset`）が、書かれた結果のとおりになることを確かめる。
3. The テスト shall 要件 6 の待ちが解ける条件を 1 つずつ起こし、台本が最後まで進むことを確かめる。
4. When 実装を終えるとき, the 開発者 shall Windows の実機で、検体を使って 8 つの指令の見え方を確かめる。
5. When 実装を終えるとき, the 開発者 shall 網羅台帳の 8 行を、着地したときの動きに合わせて直す。
6. When 実装を終えるとき, the 開発者 shall 正典が書いていない所の決めを `doc/compat-architecture.md` §8 に書き、パラレルの節の、`\![anim,…]` が何も起こさないと書いた記述を直す。
7. When 実装を終えるとき, the 開発者 shall `doc/ssp-mcp/areka-tools.md` の診断の表と例を、要件 8 の答えに合わせて直す。`seriko-script-triggers` のテストのうち直すのは、`\i[ID,wait]` を知らないタグとする例だけとし、ほかのテストの意味は変えない。

## 決めたこと

正典も `brief.md` も決めていない所の決めである。どれも SSP では測っていない。「議題」の列は `brief.md` の「要件の段で決めること」の番号である。

| 決め | 問い | 決めた内容 | 理由 | 採らなかった案 | 議題 | 要件 |
|---|---|---|---|---|---|---|
| 1 | 同じ番号の `\s[ID]` と `\s[-1]` も、`pause`・`offset` を消すか | 消す。同じ番号なら、止めた所の続きから動かす | 正典は「サーフェス変更(\s[ID]実行)まで」と、実行を条件に書く。今の `always` の停止と `move` のずれも、同じ面の出し直しで戻る | 番号が変わったときだけ消す | − | 3.4・4.8・7.11 |
| 2 | `\![anim,…]` と `\__w[animation,ID]` はどのスコープに効くか | 今のスコープだけ | `\i` の項の「現スコープ側に」とそろえる | 表示中の全部のスコープ | − | 1.1 |
| 3 | `\__w[animation,ID]` に名前を書けるか | 書ける | `animation*.name` の項の並びに `\__w` は無いが「など」がある。`\i` とそろえる | 番号だけを受け、名前は警告する | − | 1.2 |
| 4 | `clear` の後に絵を残すか | 消して、始まる前の見た目へ戻す。最後の絵だけが残っている相手にも当てる。着せ替えの絵と `move` のずれは変えない | pattern定義の `stop` と同じ考え方にそろえ、正典の「終了する」を片付けと読む | その時のコマを残す。再生中でなければ何もしない | 3 | 2.1・2.2・2.6・2.9 |
| 5 | 自動で動くアニメーションは `clear` の後に再び動くか | 次の時機に再び始める。`always` は面を出すまで止める | pattern定義の `stop` と同じ決まりになる | 面を出すまで、どれも止めたままにする | 4 | 2.4・2.5 |
| 6 | 一時停止中の自動の開始・`\i`・中の部品・効く相手が無い `pause` をどう扱うか | 自動では始め直さず、`\i` と呼び出しは一時停止を捨てて頭から始める。部品は止めない。再生していない相手への `pause` は何もしない | 指した 1 本だけに効かせる。`\i` は再生中の相手を頭からやり直す決まりである | `\i` で始めても止めたままにする。`pause` を覚えて、次の再生に当てる | − | 3.3・3.6〜3.8 |
| 7 | `offset` を重ねて書いたとき足すか。再生前に書いたずれを覚えるか | 足さずに置き換え、覚えて後の再生に当てる | 「まで有効」を、位置の設定が続くことと読む | 前のずれに足す。再生中の相手だけに当てる | − | 4.4・4.6 |
| 8 | `offset` に表示倍率を掛けるか | 絵と同じ倍率を掛ける（`\![set,scaling]` と裏返しを含む） | 絵の中での位置がそろう。SSP と違う見え方になりうるので、設計に「外れたら直す所」を書き、測ることをタスクの先頭に置く | 掛けず、画面の画素とする | 5 | 4.5 |
| 9 | `\i[2,foo]` のように `wait` でない語があるとき | タグの全体を使わずに警告する。この spec が広げるのは `wait` だけにする | 先に設計が `main` に入った `seriko-script-triggers` の決め A6 に従う（`roadmap.md`「文書だけのウェーブの約束」⑷） | 警告し、待たずに再生する | − | 5.6 |
| 10 | 待った時間を `\__w[時間]` の経過に数えるか | 数えない | `talk-flow-tags` の決定 13 が、`--event=ID` の待ちを数えないと決めた。正典の「再生開始、または\xから指定ミリ秒数が経つまで待機」は、字面では数える方に近い | 数える | − | 5.7 |
| 11 | 終わらない相手を待つ指令をどう扱うか | 待たずに進み、警告する。一時停止中の相手も同じ | 上限の時間を置くと、台詞が理由なく遅れて見える | 上限の時間だけ待つ | 1 | 6.1・6.2 |
| 12 | 待っている間に相手や話が変わったときの解き方 | 再生が終わったか消えたか、始め直されたか、一時停止されたら、その時刻に解く。同じ番号の `\s` で再生が続くなら、待ちも続ける。利用者の中断は今の決まりのまま台本を終える。クリックで先へ進める機能は `talk-fast-forward` が決める | 「再生の終わりまで待つ」と一致し、続く再生の終わりの時刻は決まっているので止まらない。始め直しで解くのは、自分を呼び続けるアニメーションで固まらないため | 始め直された再生の終わりまで待つ。同じ番号の `\s` でも解く | 2 | 6.3〜6.6 |
| 13 | パラレルの流れの中で待つ指令を使えるか | 使え、その流れだけを待たせる | `--event=ID` つきの `\![move]` が同じ形で動いている | 読み捨てて警告する | − | 6.8 |
| 14 | `add` をこの spec に入れるか。重ね順・位置・後からの操作はどうか | 7 つの形を全部入れる。書いた順に一番手前へ重ね、`base` と `move` は最後の指定に置き換える。後から操作する口は作らない | 大きさを理由に spec を分けない（開発者の指示）。正典に、足した絵の番号の付け方が無い | `add` を別の spec に分ける | − | 7 の全部 |
| 15 | 足した絵はいつ消えるか | 時間の無い形は面を出すまで残る。時間の並びは、タイミングを省けば `runonce` と同じで、最後の表示時間が過ぎたら消える | 正典は寿命も省略時の値も書かない。「表示時間」を、その絵を見せる長さと読む | 台本の終わりで消す。並びの最後の絵を残す | − | 7.7・7.11 |
| 16 | 正典が書かない `add` の形（`overlayfast` に座標や時間の並びを付けた形など）を受けるか | 受けず、警告する | 意味は正典から輸入する | `overlay` と同じに受ける | − | 7.14 |
| 17 | 待ちの合計が 0 の `always` を相手にできるか | `clear`・`stop`・`offset` ではできる | 見えている絵を「無い」と答えるのは誤りである | 「無い」と警告する | − | 1.4 |
| 18 | pattern定義の `stop` で先頭の絵が残る見込みを直すか | 直す前のテストで再現したときだけ直す | コードを読んだだけの見込みである。SSP では絵が出ないと測ってある（`doc/compat-architecture.md` §8 の `stop` の節） | 確かめずに直す。直さない | − | 2.10 |
| 19 | 描く範囲の外へ出た絵をどうするか | 描かない。`doc/compat-architecture.md` §8 に書く | 描く範囲は読み込みのときに決まる。余白をいつ広げるかは `element-keyframe-motion` が決め、見えている間に広げると絵が 1 コマずれることが測ってある | この spec で余白を広げる | − | 4.12・7.16 |
| 20 | ID の無い書き方の診断 | `\i[,wait]` は `unreadable_argument`、`\i[]` は `unknown_tag` と分かれたままにする | `\i[]` は `seriko-script-triggers` の決めである。どちらも位置つきで報告される | どちらかにそろえる | − | 8.3 |
