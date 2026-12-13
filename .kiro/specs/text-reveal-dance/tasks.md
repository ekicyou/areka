# Implementation Plan

## 進め方の決まり（この spec の中だけ）
- 順は 1 土台 → 2 純粋な層 → 3 結線（姿と門） → 4 描き → 5 動きの画素のテスト → 6 余白 → 7 余白の画素のテスト → 8 予算の測り → 9 登記と締め。`U1`・`W3`・`G1` などの番号は設計の Testing Strategy の番号である。
- 新しい `src/` のファイルは 1.1 が骨と層の検査の一覧（`PURE_SOURCES`・`SOURCES_OUTSIDE_THE_PURE_SCAN`・数の行）へまとめて載せる。後のタスクは `lib.rs` に触らない。ただし、1,000 行に近づいてファイルを分けたタスクは、自分で一覧と数を直す。
- どのテストも模擬時刻を与え、設計の「較正」の 1 か所を壊して赤になることを確かめてから緑にする。壊し方と赤になったテストの名前を Implementation Notes に書く。
- 既存のテストの答えは変えない。許す直しは、型の形の変更に合わせる機械的な直しと、一覧と数の行だけ。
- 触らない: `Cargo.toml`・`Cargo.lock`・`crates/wintf`・`crates/areka-parsers`・`crates/areka-emo-present`・`crates/areka-runtime`・`crates/areka-seriko`・`crates/areka-placement`。`crates/areka` は設計が挙げた 2 ファイルとそのテストだけ。触らないと組めないと分かったら止めて知らせる。
- `actor_present.rs`（961 行）は、この spec 全体で差し引き 15 行以内。`look.rs`・`viewbox_draw_glyphs.rs` には触らない。
- 実 GPU の画素のテストと予算の測りは WARP を使わず、回す間だけ排他テストの机を取る。
- まだ製品から呼ばれない部品には `cfg_attr(not(test), expect(dead_code))` を付け、最初に呼ぶタスクが外す。
- 同じクレートの中の `(P)` を同じワークツリーで同時に回すと、片方の途中の型の替えで他方のテストが組めない。2.5 は 2.2 のコミットの前か後に回す。
- コードとテストの名前に、spec の名前・要件の番号・タスクの番号・上の `U1` などの番号を書かない。

- [x] 1. 土台
- [x] 1.1 新しいファイルの骨を置き、層の検査の一覧に載せる
  - 設計の File Structure Plan の `src/` の新しい 7 ファイル（ソース 3・テスト 4）を見出し 1 行だけの骨として置き、親のファイルに宣言を足す。行数の余裕の無い親には要る宣言だけを足す
  - 描画の面に触るファイルは走査の外の一覧へ、残りは純粋な一覧へ載せ、数の行を合わせる
  - `cargo test -p areka-emo-text` が緑で、層の検査が 7 ファイルを数えている
  - _Dispatch: mechanical — 設計が置き場と一覧の載せ方を決めている_
  - _Requirements: 1.3, 15.8_

- [x] 1.2 (P) 字のインクの範囲を測る Direct2D の口を束に足す
  - 束の一覧に `ID2D1DeviceContext::GetGlyphRunWorldBounds` を 1 つ足し、決まった道具で束を作り直す（手で書き足さない）
  - 作り直した束の差が、このメソッドとその引数の型に限られ、`cargo check -p areka-emo-text` と束の一致の検査が緑。`Cargo.toml`・`Cargo.lock` に差が無い
  - _Boundary: tool-bindings の areka-emo-text の一覧と bindings.rs_
  - _Dispatch: mechanical — 一覧に 1 行足して作り直す_
  - _Requirements: 12.4, 15.7_

- [x] 2. 純粋な層（姿の関数・値の読み・区間・行の鍵・余白の幅）
- [x] 2.1 経過から字の姿を返す関数を作る
  - 動きの種類（跳ねる・揺れる・テストだけの `Probe`）と長さの型、姿の型（横と縦のずれは字の大きさに対する割合・傾きは度で時計回りが正）、種類と経過から姿を返す 1 つの関数を、設計の式のとおり置く
  - 端を 0 にする判断は種類を見ずに 1 か所で行い、後から足す種類にも同じに効く
  - U2（両端 0・真ん中で 3 割・前半は増え後半は減る・最初の山が 12〜15 度で右・4 つの山が順に小さい・同じ入力で同じ値）と、`Probe` の両端 0 が、較正を赤にしてから緑
  - _Boundary: Motion と pose_
  - _Depends: 1.1_
  - _Dispatch: mechanical — 式と期待の値を設計が決めている_
  - _Requirements: 4.1, 4.4, 4.5, 4.6, 4.10, 4.11, 4.13_

- [x] 2.2 現れ方の値をフェードと動きの組にし、綴りの読みを 2 つに分ける
  - 現れ方の型を「フェードの長さ」と「動き」の組（どちらも無ければ いきなり・長さ 0 は無し）に替え、`text_reveal` と台本用の「フェード → 動き」の読みと、`text_scroll_out` 用の「フェードだけ」の読みを置く
  - 押し出しの薄れ方の値の型を長さだけ（または無し）に狭め、呼び口と既存のテストの書き方を新しい型に合わせる。この時点では、動きの在る字も今のフェードの道だけを通る
  - 読めない値は、値を含む警告を 1 行残して今と同じ扱いにする。`text_reveal` と台本の警告の文にだけ `hop`・`swing` を足す
  - U1 と W2 が較正を赤にしてから緑。既存のテストが、書き方のほかは変えずに緑
  - _Dispatch: standard — 型の替えが状態と結線の呼び口に及ぶ_
  - _Requirements: 1.3, 2.1, 2.2, 2.3, 2.6, 2.7, 2.8, 2.9, 3.5, 5.1, 5.4, 8.1, 8.2_

- [x] 2.3 途中の字を 2 つの長さだけから選び、動きと経過つきで返す
  - 途中の字の判定を「経過がフェードの長さか動きの長さより短い」だけにし、番号・不透明度・動き・経過を番号順に返す。期限と探す範囲は 2 つの長さの長い方から求める
  - 区間に動きが在るかを答える読み口を足す。即座に落ち着かせた後の字と、フェードさせない区間の字は、動き無しと答える
  - 台本の指示は現れ方を丸ごと置き換え、すでに足された字は変えない
  - U3 と U4 が較正を赤にしてから緑（2 つの口は、口を直に呼んで確かめる）
  - _Dispatch: standard — 判定と期限の組み直し_
  - _Requirements: 1.2, 3.1, 3.2, 3.4, 4.2, 4.7, 4.12, 5.2, 5.3, 9.1, 9.2, 9.3, 9.4, 13.3_

- [x] 2.4 行の途中の字に「動いている字の並び」を、行の鍵に切り抜きの欄を足す
  - 1 行の途中の字を、薄れているだけの字の組（今のまま）と、1 字ずつ姿（image px のずれ・度・中心）を持つ動いている字に分ける
  - 絵を使い回せるかは、行の中身と、組の分け方と、動いている字の番号の並びだけで決め、姿と濃さの値を見ない。切り抜きの欄は鍵の比べに入れ、絵の使い回しの比べには入れない
  - 姿だけが違えば「鍵は違うが同じ絵」、番号の並びが違えば「違う絵」、切り抜きだけが違えば「鍵は違うが同じ絵」、どちらも無ければ今の鍵と等しいことのテストが緑
  - _Dispatch: standard — 鍵の比べと使い回しの条件を足す_
  - _Requirements: 4.11, 7.3, 13.4, 14.2_

- [x] 2.5 (P) 余白の幅と、箱の字の矩形の切りとずらしを計算する
  - 文字の領域・画像の範囲・拡大率・余白が要るかから、文字の領域の大きさと位置と 4 辺の余白を返す。余白 0 のときは今の大きさと位置の式と同じ値になる
  - 余白込みの大きさが上限を越えれば余白 0 を返し、越えたことを呼び手に伝える
  - 箱の字の矩形を、文字の領域で切ってから余白の分だけずらす関数を置く
  - U5 が較正を赤にしてから緑
  - _Boundary: Margin_
  - _Depends: 1.1_
  - _Dispatch: mechanical — 式を設計が決めている_
  - _Requirements: 1.1, 7.1, 7.2, 10.3_

- [x] 3. 結線（姿と門）
- [x] 3.1 途中の字ごとに姿を求め、行ごとの字へ渡す
  - 途中の字ごとに姿の関数を 1 か所で呼び、行の配置から字の大きさと中心を引いて、image px のずれ・度・中心へ直す。中心は、縦書きでは行の真ん中、横書きでは行の下端から字の大きさの半分だけ上
  - W1（バルーンと箱の別々の値・台本の指示が全部の場所に効く・次の台本で既定へ戻る）と W3（現れる時刻のフレームで字が在る・次のフレームの姿が経過どおり・字ごとに違う姿）が較正を赤にしてから緑
  - 動いている字を描くのは 4.2 から。ここでは行ごとの字の並びまでを確かめる
  - _Depends: 2.1, 2.3, 2.4_
  - _Dispatch: standard — 配置から中心と大きさを引く_
  - _Requirements: 2.4, 2.5, 3.1, 3.3, 4.1, 4.3, 4.8, 4.9, 6.2_

- [x] 3.2 動いている間だけ毎フレーム起きることを固定する
  - 門の時刻と起こしの口が、不透明な動きの字でも、姿が 0 を通るフレームでも開き、全部が落ち着いたら 1 回描いて閉じることを W4 で固定する（`Probe` も通す）
  - W6（消す・隠す・文字の領域の潰れ・次の台詞・起点の置き直しの後に起きない・起点がずれたら姿もずれる・進める働きの口の次のフレームで定位置）を固定する
  - フェード・動き・押し出しの薄れが同時に在るとき、最後の 1 つが終わるまで起き続けるテストを足す
  - どれも較正を赤にしてから緑
  - _Dispatch: standard — 門の開け閉めの場面を模擬時刻で組む_
  - _Requirements: 4.12, 4.13, 9.1, 11.1, 11.2, 11.4, 11.5, 13.1, 13.2, 13.3, 13.5_

- [x] 4. 描き（枠分け・焼き分け・姿つきの置き方・中身の範囲）
- [x] 4.1 字の枠を測り、重ならない字を同じ絵へ割り当てる
  - 動いている字の枠を、行の中の向きは「送りの幅と測ったインクの和に 1 物理ピクセル」（色つきの字は両側へさらに字の大きさの半分）、直交する向きは行の範囲の全部で作る。インクは、今の受け手の追加の 1 回の走査の中で、描くときと同じ縦書きの回転と寄せを掛けて測る。測れないときは記録を残して失敗を返す。字ごとの見分けの筆は引数で受け取り、ここのテストは自分で差す
  - 番号の順に、枠が重ならない最初の絵へ入れ、無ければ 1 枚足す。枠だけから決まり、姿を見ない
  - 枠分けの表のテスト（重ならない・隣だけ重なる・3 枚要る）と、実 GPU で斜体・はみ出す書体・縦書き・絵文字の、描いたインクが全部枠に入るテストが緑。枠を送りの幅だけにすると赤
  - _Depends: 1.2, 2.4_
  - _Dispatch: standard, effort high — 縦書きの回転と寄せを描きと一致させる_
  - _Requirements: 6.1, 6.3, 12.4, 14.3_

- [x] 4.2 動いている字を焼き分けに通し、定位置に置く
  - 動いている字に 1 字ずつ見分けの筆を差し、筆から枠分けの絵を引けるようにする
  - 行を焼くとき、動いている字を枠分けの絵へ、残りを今の残りの絵と薄れの組の絵へ焼く。絵の大きさと変形は残りの絵と同じにする。下線・打ち消し線・印は、その字の絵へ入れる。ホバーの帯は残りの絵に残す
  - 置く働きを新しいファイルへ移し、動いている字を、字の枠を元の矩形にして 1 字ずつ濃さつきで置く（このタスクでは姿を 0 として扱う）
  - 姿か濃さだけが変わったフレームは焼かずに置き直し、字が足されたか落ち着いたときだけ焼く
  - 動きだけの字の現れる時刻のフレームが動きなしとバイトで一致し、姿だけが変わるフレームで焼いた回数が増えないことのテストが緑。既存のフェードの画素のテストが緑
  - _Depends: 3.1, 4.1_
  - _Dispatch: standard, effort high — 今の焼き分けと絵の覚えに 3 つ目の組を通す_
  - _Requirements: 6.1, 6.4, 6.5, 12.3, 13.4, 14.2_

- [x] 4.3 姿のずれと傾きを掛けて字を置く
  - ずれだけの字は整数の物理ピクセルへ丸めて最近傍で、傾きのある字は中心のまわりの回転と線形の補間で置き、置いた後に変形を戻す。姿 0 は変形なし・最近傍のまま
  - 置く順は、残りの絵 → 薄れているだけの字 → 動いている字（番号順）。行の絵が区切りに分かれているときは、字の枠と交わる区切りごとに同じ姿で置く。傾きのある字が 1 つでもあれば、描く範囲に依らない宣言を外す
  - C1（`Probe` のずれと傾きが、独立に組んだ期待の画素と合う）と、C3 の同じ行の分（落ち着いた字の手前・2 枚目と 3 枚目の絵の字が欠けない）と、区切りをまたぐ字が欠けないテストが、較正を赤にしてから緑。C1 は記録した命令の列を別の的へ描き直して比べる（行の節を通した確かめは 4.4）
  - _Dispatch: standard, effort high — 変形と丸めと区切りの組み合わせ_
  - _Requirements: 4.9, 4.11, 4.13, 5.2, 6.2, 6.3, 7.4, 7.5, 12.2_

- [x] 4.4 行の範囲の外へ出た分が切れないように、中身の範囲を姿から求める
  - 記録に、行の範囲と、姿を掛けた字の枠の外接矩形（外向きに丸めて 1 物理ピクセル足す）の和を持たせ、行の節の描く範囲に使う。振れの大きさの数を描く側に書かない
  - 行の節が覚える範囲は定位置の行の範囲のままにし、押し出しの判定がこれまでと同じ値を読む
  - 大きい文字の領域の中で、`hop` より大きい振れの `Probe` が行の範囲の外で切れないテストと、C3 の前後の行との順のテストが、較正を赤にしてから緑
  - _Dispatch: standard — 記録と節の間で 2 つの範囲を分ける_
  - _Requirements: 4.13, 7.1, 7.5, 7.6, 8.3_

- [x] 5. 動きの画素のテスト（実 GPU）
- [x] 5.1 落ち着いた後と、動いている途中の周りの字の画素を固定する
  - 今のフェードの画素のテストの部品を使い、横書き・縦書き × 普通のバルーン・箱 × 拡大率 1.0・半端 × 色つきの字の組を回す土台を作る。面の比べは「文字の領域だけを取り出す」1 か所を必ず通す（面が広がった後もそこだけを直せば済む）
  - G1（落ち着いた後が、動きなしの状態と全部描いた答えの両方にバイトで一致・途中に送りと置き直しを挟み、姿が台詞の時計どおりに続く）と G2（現れる時刻のフレームの一致・途中で重ならない所の一致・フェードと組んだときも）が較正を赤にしてから緑
  - 登記済みの限界に当たる所は、今のフェードのテストと同じ見本と同じ除き方を使い、除く所を増やさない
  - _Dispatch: standard — 今の画素のテストの形で組を回す_
  - _Requirements: 5.2, 6.2, 11.3, 12.1, 12.2, 12.3, 12.4, 12.5_

- [x] 5.2 跳ねの高さと、字に付くもの・ホバーの帯を固定する
  - G3（`hop` の真ん中で期待の整数だけ上に在る・拡大率が変わっても割合が同じ・下線と打ち消し線・ZWJ の絵文字・選択肢とアンカーの字・印も同じに動く・縦書きでも画面の上へ）と G4（帯と、その上の落ち着いた字が動かない）が較正を赤にしてから緑
  - _Dispatch: mechanical — 5.1 の土台と設計の期待の値を使う_
  - _Requirements: 4.5, 4.9, 6.1, 6.2, 6.3, 6.4, 6.5, 12.5_

- [x] 6. 余白（文字の領域の外）
- [x] 6.1 余白が要るかを、場所の既定と台詞の全文から決める
  - 先渡しの全文の写しに「今の区間の全文に動きが在るか」の読み口を 1 つ足す。全文の流し方は変えない
  - 場所の既定・今の区間の全文・（全文が無いか届いた字と食い違うときは）届いた字の 3 つから、余白が要るかを答える判断を置く
  - 3 つの条件のそれぞれと、動きの無い台詞・前の区間だけに動きが在る台詞で要らないと答えるテストが緑。全文の条件を外すと赤
  - _Depends: 2.3, 2.5_
  - _Dispatch: standard — 先渡しの写しと届いた字の食い違いを扱う_
  - _Requirements: 1.1, 1.2, 7.1, 7.8_

- [x] 6.2 文字の面を余白つきで作れるようにする
  - 普通のバルーンでは、差し込み口の位置・大きさ・当たりを今のまま残し、ポインタを受けない子に面と合成の色空間を持たせ、送りの節をその下に作る。箱では持ち主をそのまま広げる。余白の有無は作るときに決め、後から変えない
  - 文字の領域の大きさ・面の本当の大きさ・余白を別々の読み口で返し、差し込み口を返す口は今と同じ実体を返す。余白の読み口は、クレートの外（`dump_balloon` と画素のテスト）から読める公開の口にする。片付けると、差し込み口が今と同じ形へ戻る。送りの節の位置に余白の左と上を足す
  - 余白 0 で作った面の木と値が今と同じこと、余白つきの面で差し込み口の矩形と当たりが変わらないこと、片付けの後に子が残らないことのテストが緑。差し込み口を広げると赤
  - _Depends: 2.5_
  - _Dispatch: standard, effort high — 面の持ち主が 2 通りになり、片付けと色空間に及ぶ_
  - _Requirements: 1.1, 7.1, 7.2, 10.3_

- [x] 6.3 行の描きに文字の領域と余白を渡し、落ち着いた字を領域の縁で切る
  - 行の集め・最下行の線の寄せは文字の領域の大きさで決め、面の大きさを見ない
  - 余白つきの面では、行の範囲が文字の領域からはみ出す行だけに切り抜きを入れ、行の絵・残りの絵・薄れているだけの字・姿 0 の字に整数の元の矩形として掛ける。姿が 0 でない字には掛けない。中身の範囲にも同じ切り抜きを映す
  - 送りで記録し直すのが、文字の領域の縁をまたぐ行だけであること、余白 0 では切り抜きの欄がいつも空であることのテストが緑
  - _Depends: 4.4, 6.2_
  - _Dispatch: standard, effort high — 置き方の種類ごとに切り抜きを分ける_
  - _Requirements: 1.2, 7.3, 7.4, 7.6, 7.7_

- [x] 6.4 当たり・押し出し・位置の見張りを文字の領域の基準に揃える
  - 箱の当たりのマスクに渡す字の矩形を、切ってからずらす関数に通す。押し出しの判定に渡す大きさを文字の領域の大きさにする
  - 外からの位置の書き換えを見張る相手を、普通のバルーンは差し込み口、箱は持ち主に固定する
  - 1 回のコマに送りが 2 段以上入り、後の段で押し出された行は、台帳に置く位置と、最後に描いたときの切り抜きの位置が食い違う。余白つきの面で切り抜きが変わるときだけ、その行を、描いたときの姿のまま台帳の位置の切り抜きで 1 回だけ記録し直す（較正つき）
  - 余白つきの面を直に作ったテストで、箱のマスクの受ける画素が余白なしと同じ・差し込み口を動かすと置き直しが起きる・押し出しの判定が同じ。既存のテストが緑
  - _Depends: 6.2_
  - _Dispatch: standard — 面の大きさを読んでいる呼び口を選び分ける_
  - _Requirements: 8.3, 10.2, 10.3_

- [x] 6.5 提示で余白を付け、要るのに無い面を同じ回に作り直す
  - 提示のたびに余白が要るか（または今の面がすでに余白つきか）から幅を計算して面に合わせる。幅が 0 でないのに面が余白なしのときだけ、今ある「描き手を捨てて同じ回に作り直す」枝を通す。余白つきの面は戻さない
  - 上限を越えた場所は余白 0 で描き続け、警告を判断が変わった回に 1 度だけ残す。毎フレーム作り直さない
  - 余白の幅か文字の領域が変わった回に、行の鍵を忘れ、箱の当たりのマスクを作り直す
  - W7 と W9 と、上限越えの警告が 1 度だけのテストが較正を赤にしてから緑。5.1 の「文字の領域だけを取り出す」所を余白に合わせ、5.1・5.2 の画素のテストがそのまま緑
  - _Depends: 5.2, 6.1, 6.3, 6.4_
  - _Dispatch: standard, effort high — 作り直しの条件を今の枝に足し、繰り返さないことを保つ_
  - _Requirements: 1.1, 1.2, 7.1, 7.8, 13.2, 13.4_

- [x] 6.6 動きの有無で、配置・押し出し・当たり・数が変わらないことを固定する
  - W5（配置・見える行・送りの位置・押し出しの時刻と行・見えている字の数の 3 か所・トークの終わり・定位置で見えない行は描かない）と W8（差し込み口の矩形と当たり・箱のマスク・選択肢とアンカーの矩形）を、同じ台本の動きありと動きなしで比べ、較正を赤にしてから緑
  - _Dispatch: mechanical — 設計が比べる値を挙げている_
  - _Requirements: 7.6, 7.7, 8.3, 10.1, 10.2, 10.3, 10.4_

- [x] 6.7 (P) バルーンの書き出しで、文字の位置から余白を引く
  - `dump_balloon` が文字の面を重ねる位置を、差し込み口の位置から余白の左と上を引いた所にする
  - M5（余白が在るときと無いときで文字の位置が同じ）が較正を赤にしてから緑
  - _Boundary: areka の mcp/dump_balloon_
  - _Depends: 6.5_
  - _Dispatch: mechanical — 引き算 1 か所とそのテスト_
  - _Requirements: 7.8, 10.3_

- [x] 7. 余白の画素のテスト（実 GPU）
- [x] 7.1 文字の領域の外へ出た字と、領域で切れる字を固定する
  - M1（`origin` の無い 1 行目の字が領域の上へ描かれ、画像の外へは描かれない）、M2（縁をまたぐ落ち着いた字・薄れているだけの字・姿 0 の字・ホバーの帯が今と同じ所で切れる）、C2（`Probe` の大きい振れが領域の外でも切れず、画像の外で切れ、落ち着いた字は領域の中だけ）が較正を赤にしてから緑
  - 普通のバルーンと箱、横書きと縦書きの代表の組で回す
  - _Depends: 6.5_
  - _Dispatch: standard — 領域の縁に掛かる見本を組む_
  - _Requirements: 4.13, 7.1, 7.2, 7.3, 7.4, 12.5_

- [x] 7.2 途中で動きが付いた回と、動いている途中の押し出しの画素を固定する
  - M3（先渡しの無い台本の途中で動きを付けた回と、最後の動きの後の回で、落ち着いた字の画素が変わらず、描かれない回も無い）が較正を赤にしてから緑
  - M4（動いている途中に押し出された行が、最後の姿のまま領域の外の分も含めて薄れる・薄れている間に進める働きの口が呼ばれても切れない・薄れが無効なら押し出しの回に消える）が較正を赤にしてから緑
  - _Dispatch: standard — 作り直しと押し出しの回を模擬時刻で組む_
  - _Requirements: 7.8, 8.4, 8.5, 12.5_

- [x] 8. 完成した形の 1 フレームの時間を release で測り、予算に収める
  - 設計の P2 の測り（実 GPU・release・1 回 10 分以内・時間の数え方は今のフェードの測りと同じ）で、字を順に現す場面（300ms・50ms）、姿と濃さだけが変わる場面（色つきの字を含む行も）、100 字が同時に現れる場面（跳ねる・揺れる）を、同じ走りの動きなしと並べて採る。測りの間だけ排他テストの机と単独の机を持ち、測りの道具はリポジトリに残さない
  - `[surface_promotion]` の記録の数も採る
  - どれかの最大が約 16ms を超えたら、設計の「完成した形が越えるとき」（絵の使い回し）から直して測り直し、直した後に 5 と 7 の画素のテストをもう一度緑にする。超えたまま閉じない
  - 機械・測り方・中央値・p95・最大と判定が `research.md` に在る
  - _Depends: 7.2_
  - _Dispatch: standard — 設計の測り方で採って判定する_
  - _Requirements: 14.1, 14.2, 14.3, 14.4, 14.5_

- [x] 9. 登記と締め
- [x] 9.1 (P) 互換の登記に動きの値と描く範囲の例外を書く
  - `doc/COMPAT_ARCHITECTURE.md` §8 の `text_reveal` の行に、綴り・既定の長さ・フェードとの組（同時に始まる）・動き方・文字の領域の外へ描く範囲・正典に無い独自の演出・名前と並べ方は後で変わりうることを書く
  - `text_scroll_out` の行を、動きの名前を受け付けないことが分かる形に直し、最下行の字の下の部分の行と、折返し基準と描画範囲の行に、動いている途中の字だけの例外を書く
  - 4 つの行が要件 15.1〜15.3 の中身を全部含み、ほかの行に差が無い
  - _Boundary: doc/COMPAT_ARCHITECTURE.md_
  - _Depends: 7.2_
  - _Dispatch: mechanical — 書く中身を要件が決めている_
  - _Requirements: 15.1, 15.2, 15.3_

- [x] 9.2 (P) 台本の検査の見本に動きの指示を足す
  - `hop`・`swing,300`・`fade,150,hop,300` の付いた `\![text,reveal,…]` を見本に足し、「知らない命令」と答えないテストが緑
  - _Boundary: areka の mcp/check_script の見本_
  - _Depends: 2.2_
  - _Dispatch: mechanical — 今の見本に行を足す_
  - _Requirements: 3.6, 15.4_

- [x] 9.3 全体の締めの確かめ
  - `areka-emo-text` と `areka` のテスト（実 GPU の組を含む）が緑。既存のテストの差が、型の書き方と一覧と数の行だけ
  - `Cargo.toml`・`Cargo.lock` と触らない約束のクレートに差が無く、どのソースも 1,000 行以下（生成した束を除く）
  - 設計の Testing Strategy の較正が全部、赤になった記録つきで Implementation Notes に揃っている。外れがあれば直してから閉じる
  - _Depends: 8, 9.1, 9.2_
  - _Dispatch: mechanical — 決まった確かめを並べて回す_
  - _Requirements: 1.3, 15.5, 15.6, 15.7, 15.8_

## Implementation Notes

- 1.1: `actor_present.rs` は 966 行（この spec の差し引き +5・残り 10 行）。足りなくなったら `reveal_motion_tests` の宣言 3 行を `actor_fade_tests.rs` へ移せる（`actor_scroll_fade_tests.rs` と同じ形）。`margin` は `actor::present` の中の非公開のモジュールなので、`surface.rs` などから `Margin` を使うタスクは `pub(super) mod margin;` と `actor.rs` からの再公開に変える（行は増えない・`lib.rs` に触らない）。
- 2.1 の較正: 端を 0 にする 1 行を外す → `ends_are_zero_for_every_kind`・`zero_length_is_zero_pose` が赤。`swing` の符号を逆にする → `swing_first_peak_is_clockwise_and_four_peaks_shrink` が赤。
- 2.2 の較正: `text_scroll_out` に `parse_reveal` を呼ばせる → `motions_are_unreadable_and_warn_once_without_being_offered` が赤。キー・押し出し・台本の警告 3 つを外す → `resolve_warns_once_about_an_unreadable_motion_and_names_the_motions`・`resolve_warns_once_with_the_value_and_falls_back_to_instant`・`invalid_values_warn_once_with_key_and_value`・`motions_are_unreadable_and_warn_once_without_being_offered`・`bad_arguments_keep_the_directive_and_warn_once`・`unreadable_motions_keep_the_directive_and_warn_once_with_the_arguments` が赤。
- 2.3 の較正: 途中の判定を「不透明度 < 1」に戻す → `a_glyph_is_in_progress_until_the_longer_length_ends`・`finish_fades_stops_motions_of_arrived_glyphs_only`・`moving_glyphs_come_in_order_with_their_own_elapsed_time` が赤。期限に 300ms を足す → `modes_without_a_motion_keep_the_search_range_and_the_glyphs_of_the_fade_alone` が赤。
- 2.3 の申し送り: `line_fades` は 3.1 まで、不透明度 1 の字を除いている（3.1 が外す）。`FadingGlyph::motion` は動きが終わると `None` になるので、動いている字と薄れているだけの字は `motion.is_some()` で分ける。`has_motion` の `expect(dead_code)` は 6.1 が外す。
- 2.4 の較正: 使い回しの比べに姿を入れる → `only_the_pose_or_opacity_of_moving_glyphs_differs_so_the_pictures_are_shared`、番号の並びを見ない → `different_moving_glyph_numbers_need_other_pictures`、切り抜きを使い回しの比べに入れる／鍵に入れない → `only_the_clip_differs_so_the_key_differs_but_the_pictures_are_shared`、途中の字が無くても欄を作る → `a_line_without_fading_glyphs_keeps_todays_key`、並べ替えを外す → `moving_glyphs_are_kept_one_by_one_in_glyph_order_beside_the_groups` が赤。
- 2.4 の申し送り: 姿は f32 で比べるので NaN を渡すと毎フレーム記録し直す（3.1 は有限の値だけ渡す）。`LineFade::moving()` の `expect(dead_code)` は 4.2、`LineKey::set_clip()` のは 6.3 が外す（切り抜きの読み口も 6.3 が足す）。
- 2.5 の較正: 左の余白を切り上げにする → `left_and_top_margin_floor_so_the_fraction_stays_in_the_offset`、切らずにずらす → `cell_is_clipped_to_the_region_then_shifted_by_the_margin`・`cell_outside_the_region_disappears` が赤。
- 2.5 の申し送り（6.2・6.4・6.5）: `TextArea` の `offset`・`region_size` は余白を含まない。面の位置は `offset - (左, 上)`、面の大きさは `region_size` ＋余白。文字の領域だけですでに上限を越える場所でも `over_limit` が立つので、今の `SURFACE_LIMIT_MESSAGE` の道を先に通し、余白の警告を重ねない。
- 3.1 の較正: 箱の値をバルーンから引く → `places_follow_their_own_definition_and_a_directive_rules_all_of_them_for_one_talk`・`each_place_follows_its_own_definition`、次の台本で指示を消さない → 前者、経過を 16ms 前から求める → `each_glyph_is_there_at_its_reveal_time_and_posed_by_its_own_elapsed_time` ほか 4 本、横書きの中心を行の真ん中にする → `horizontal_center_hangs_from_the_line_bottom_by_half_of_each_glyph_size`、有限かの確かめを外す → `a_glyph_without_a_finite_center_stays_at_home` が赤。
- 3.1 の申し送り: 4.2 まで、動いている字は定位置に不透明で描かれる（薄れも掛からない）。
- 3.2 の較正: 姿がほぼ 0 の字を途中でないとする → `an_opaque_motion_wakes_every_frame_even_where_its_pose_is_zero`、`gate_time` の隠れた場所の条件を外す → `a_hidden_balloon_wakes_nothing_for_its_moving_glyphs`・`a_box_taken_off_the_screen_wakes_nothing_for_its_moving_glyphs`、描き手が在るかの条件を外す → `a_collapsed_region_wakes_nothing_for_its_moving_glyphs`、消しても区間を残す → `clearing_moving_glyphs_removes_them_at_once_and_wakes_nothing`・`the_next_talk_wakes_nothing_for_the_motions_of_the_previous_one`、起点の知らせを当てない → `a_moved_talk_origin_moves_the_pose_and_the_wake`、`finish_fades` を空にする → `finishing_puts_every_arrived_glyph_at_home_on_the_next_frame`、探す範囲を片方の長さだけにする／押し出しの行を数えない → `fading_moving_and_scrolled_out_text_wakes_until_the_last_of_the_three_ends` が赤。
- 3.2 の申し送り: 落ち着いた回の `line_records` は +1 で固定した。4.2 の焼き分けも 1 回と数える。
- 4.1 の較正（実 GPU・机を取って走った）: 枠を送りの幅だけにする／測りに縦書きの回転を掛けない／寄せを掛けない → `the_drawn_ink_of_every_glyph_stays_inside_its_cell` が赤（枠を送りの幅だけにすると `a_cell_covers_the_advance_and_the_ink_across_the_whole_line` も赤）。色つきの字の半字分の広げは、外しても画素のテストは緑のままで、表のテストだけが赤になる。
- 4.1 の申し送り（4.2）: `MarkedGlyph::advance` は `LineDraw::origin` を含める。寄せの在る行では、DirectWrite の位置（線が従う）と `PositionedGlyph::inline_pos`（印が従う）の和を渡す。`glyph_pictures` は色つきの字の有無も返すので、`bake_split` の `draws_bitmap_glyphs` の呼び出しと入れ替えて走査を 1 回に保つ。
- `viewbox_draw_underline_tests.rs` は 999 行。足すときはファイルを分ける。
- 4.2 の較正: 使い回しの比べに姿を入れる → `frames_that_only_pose_glyphs_place_the_line_without_baking_it`・`moving_glyphs_are_baked_only_when_their_set_changes` ほか、落ち着いた回に使い回さない → `pictures_are_baked_only_when_the_line_or_its_groups_change` ほか、筆を全部の字で 1 本にする／薄れの組だけ筆を抜く → `every_moving_glyph_has_its_own_marker_brush_until_recorded` ほかが赤。実 GPU では、絵の全部を置く・線／印を残りの絵へ入れる・帯を字の絵へ入れる・1px ずらす・濃さを掛けない の 6 つとも `moving_glyphs_at_home_match_the_same_line_without_motion` が赤。
- 4.2 で見つけた限界（5.1・9.1 へ）: 縦書きで隣り合う絵文字どうしは、ふつうの字間でもインクの画素を少し共有する。F16 では、分けて焼くとその数画素（1〜8 画素）の重ねが sRGB でなく線形の光になり、動きなしと違う（U8 は 0・全部が落ち着けば 0）。`text-reveal-fade` の残る点 (b)「インクどうしが画素で重なる所」＝§8 の限界 (2) と同じ仕組みと裁いた。5.1 は「2 字のインクが実際に重なる画素」だけを除き、ほかは一致を確かめる。9.1 は限界 (2) の文が字間を詰めたときだけに読めるのを直す。
- 4.2 の申し送り: 動きが終わってフェードが続く字は薄れの組へ移るので、その行を 1 回焼き直す。
- 4.3 の較正（実 GPU）: 横のずれを無視 → `viewbox_draw_pose_place_tests` の 4 本とも、置く順を逆 → `moving_glyphs_are_in_front_of_the_rest_of_their_line_in_glyph_order`、枠を送りの幅だけ → `glyphs_of_every_shared_picture_move_with_all_of_their_ink`、継ぎ目の縁を滑らかなまま／最初の区切りだけ置く／縁の設定を戻さない → `a_glyph_across_two_tiles_moves_without_a_seam` が赤。中心から文字の領域の左上を引かない → `the_center_is_in_the_space_of_the_recorded_line_when_the_text_region_is_inset` が赤。
- 4.3 で直した欠陥: 3.1 の傾きの中心は画像の座標、行の記録は文字の領域の左上からの座標で、領域が (0,0) から始まらないバルーンで軸がずれていた。見本の領域がどれも (0,0) だったので隠れていた。4.4 と 5.1 の見本には、領域が (0,0) でない所と 2 行目を入れる。
- 4.3 の決め: 束に `SetAntialiasMode` も足した（区切りをまたぐ傾いた字の継ぎ目に線が出ないように、区切りに分かれた行だけ縁を滑らかにせずに置く）。設計の文も直した。
- 4.3 の申し送り（5.1・5.2）: 傾いた縦書きの下線つきの字は、行の範囲の端に接する画素が、単純な補間の期待と最大 18 階調ほど違う（縁の塗り方の違いで、欠けではない）。許すのはその端の画素だけにする。
- テストを回すときの注意: `--include-ignored` と広い絞り込みを組み合わせると、机なしで実 GPU のテストが走る。4.3 の実装中に 1 本（約 20 秒を 3〜4 回）走らせてしまった。
- 4.4 の較正: 中身の範囲を行の範囲だけにする／3 割の決め打ちにする → `the_drawn_range_of_a_record_grows_and_shrinks_with_its_poses` と実 GPU の `glyphs_swinging_far_beyond_their_lines_are_whole_and_leave_nothing_behind`、置く順を逆 → 後者、節が中身の範囲を覚える → `a_line_drawn_beyond_its_range_is_pushed_at_the_same_step`、節が行の範囲で描く → `the_drawn_range_follows_every_record_not_the_line_range` が赤。
- 4.4 の申し送り（6.3）: 姿 0 の動いている字も中身の範囲を 1px 広げる（何も描かれない）。切り抜きを中身の範囲に映すときに気を付ける。
- 5.1 の較正（実 GPU）: 落ち着いた回の焼き直しを飛ばす → `relocated_glyphs_keep_the_clock_and_settle_like_a_fresh_composite`、字の絵を 1px ずらした変形で焼く／字を定位置にも残す → `moving_glyphs_leave_every_other_pixel_alone`、濃さを掛けない → `a_fade_and_a_motion_each_follow_their_own_length` が赤。
- 5.1 の測り: 4.2 の裁きを画素で確かめた。動きなしと違ったのは、縦書きの絵文字・F16・3 字が同じ時刻に現れる所だけで、8 画素（最大 19 階調）。どれも 2 字のインクが実際に重なる画素（24・28 画素）の中。U8 と、ほかの見本は 0。
- 5.1 の申し送り（6.5）: 面から文字の領域を取り出すのは `text_regions()`（と `region_width`）の 1 か所。
- 5.2 の較正（実 GPU）: ずれの丸めをやめる → `a_hopping_glyph_is_exactly_the_rounded_height_above_home_at_the_middle`（1 画素・最大 4〜7 階調、縦書きの線は 51〜102 階調）、帯を字の絵にも入れる → `the_hover_band_and_the_settled_glyphs_on_it_stay_home_while_glyphs_hop`、下線と打ち消し線を残りの絵に残す → 前者（見本の「重ならない」の前提が先に赤）が赤。
- 6.1 の較正: 全文の条件を外す → `a_motion_later_in_the_segment_needs_the_margin_with_the_first_glyph`・`a_full_text_that_disagrees_with_the_arrived_glyphs_is_not_asked`、既定の条件を外す → `a_default_motion_needs_the_margin_before_any_glyph`、届いた字の条件を外す → `without_the_full_text_the_arrived_glyphs_decide` ほか、食い違いの確かめを外す → `a_full_text_that_disagrees_with_the_arrived_glyphs_is_not_asked`、今の区間でなくどの区間でも聞く → `only_the_segment_with_a_motion_needs_the_margin` が赤。
- 6.1 の決め: 届いた字は全文が在っても聞く（食い違いの確かめは現れ方を比べないので、全文が知らない動きの字が切れるのを防ぐ）。
- 6.1 の申し送り（6.5）: `margin::needs_margin(resolved.reveal, &runtime.lookahead, &runtime.state, place)` を呼び、`expect(dead_code)` を外す。面がすでに余白つきなら聞かない。箱の場所でも聞くテストを足す（`balloons_and_box()`）。
- 6.2 の較正: 差し込み口を広げる（作るとき）／子がポインタを受ける → `a_margin_never_takes_the_pointer_outside_the_region`・`a_margin_puts_the_surface_on_an_untouchable_child_and_leaves_the_slot_at_the_region`、差し込み口を広げる（合わせるとき）→ `a_margined_surface_follows_its_region_and_margin`、送りの節だけ片付ける → `releasing_a_margined_surface_leaves_the_slot_as_a_flat_one_does`、送りの節に余白を足さない → 2 本、余白 0 でも子を作る → 12 本が赤。
- 6.2 の申し送り: 位置と大きさは `set_area(&TextArea)` で合わせる。6.3 は `viewbox_draw_render.rs` の `size()` を `region_size()` に替え、その `expect(dead_code)` を外す。6.4 は `actor_scroll_fade.rs` の `size()` と `actor_frame_whole.rs` の `owner()`。6.5 は、余白なしの面に余白を渡すと毎回 `error!` になるので、作り直しの枝を `set_area` より先に通す。公開の読み口は `TextSurface::margin()`（型は `areka_emo_text::actor::Margin`）。`actor_present.rs` は 963 行（この spec で +2）。
- 6.3 の較正: 切り抜きを入れない／面の大きさで決める／送りを見ない → `a_margined_region_records_again_only_the_lines_crossing_its_edge`・`only_a_posed_glyph_widens_the_drawn_range_of_a_cut_line`、余白 0 でも入れる → `scroll_only_frame_records_no_line_and_moves_the_scroll_node` ほか、送りの符号を逆 → `a_line_is_cut_only_where_its_scrolled_range_leaves_the_region` ほかが赤。実 GPU では、行の絵／残りの絵／薄れの組／姿 0 の字を切らない、姿の在る字も切る、線を面の縁へ寄せる の 6 つとも `a_margined_region_matches_a_flat_one_and_shows_nothing_outside_it` が赤。
- 6.3 で見つけた欠陥（6.4 が直す）: 1 回のコマに送りが 2 段以上入ると、後の段で押し出された行は台帳の位置 `steps[i-1].committed` に置かれるが、切り抜きは最後に描いた送りの位置のもの。余白つきの面で、落ち着いた字が領域の外に見えうる。6.4 の行と設計の LineNodes に直し方を書き足した。
- 6.4 の較正: 箱の字の矩形を切らずずらさない → `a_margined_box_receives_the_same_pixels_as_a_flat_one`、面の持ち主を見張る → `a_slot_moved_from_outside_is_placed_again_under_a_margined_surface`、押し出しの判定に面の大きさを渡す → `the_push_is_judged_by_the_text_region_whatever_the_margin`、切り抜きを直さない → `lines_pushed_at_a_later_step_are_cut_again_once_where_they_stay` ほか 2 本が赤。実 GPU では、切り抜きを直さない／直すときに線の寄せを捨てる／今の本文から焼く → `lines_pushed_at_a_later_step_match_a_flat_region_and_stay_inside_it` が赤（後の 2 つはこの実 GPU のテストだけが守る）。
- 6.4 の受け入れた限界: 行の鍵を忘れた直後（余白や領域が変わった・記録に失敗した）の次の回に、複数段の送りで押し出された行は、最後に描いた切り抜きのまま薄れる。
- 6.5 の較正: 余白をいつも付ける → `a_talk_without_motion_keeps_the_flat_surface_and_its_records` ほか 12 本、全文の条件を外す → `a_motion_in_the_full_text_rebuilds_the_surface_once_no_later_than_the_first_glyph` ほか 4 本、警告を覚えない／幅でなく条件で作り直す → `a_margin_over_the_limit_is_dropped_with_one_warning_and_no_rebuild`、動きの後に余白を戻す → `a_motion_in_the_full_text_...`、余白だけが変わった回に鍵を残す → `a_kept_surface_follows_the_image_and_a_new_scale_makes_it_once` ほか 2 本、作り直しを次の回へ延ばす → 5 本が赤。実 GPU では、線を残りの絵に残す → `a_hopping_glyph_is_exactly_the_rounded_height_above_home_at_the_middle` が赤。
- 6.5 の受け入れた限界: 余白つきに作り直した回に押し出された行は、薄れずにその回に消える（新しい描き手は前の回を覚えていない）。要件 8.4 の例外「作り直しの回に薄れている途中の行は消える」と同じ種類。7.2 の見本は、その行が薄れることを当てにしない。
- `actor_present.rs` は 962 行（この spec の差し引き +1）。
- 6.6 の較正: 節が中身の範囲を覚える → `motions_change_neither_placement_pushes_hits_nor_counts`（`swing` の 68 番目のフレーム。`hop` は押し出しの縁の反対へ延びるので赤にならない）、差し込み口を面の大きさにする → 同じテスト（0 番目のフレーム）が赤。
- 6.7 の較正: 余白を引かない（`answer` が `Margin::default()` を渡す）→ `balloon_text_stays_in_place_when_the_text_surface_has_a_margin`（2,826 画素）、計算で引かない → `margined_text_surface_lands_where_the_unmargined_one_does`・`margin_beyond_the_balloon_edge_is_clipped_not_a_panic` が赤。
- 7.1 の較正（実 GPU）: 余白を 0 にする → `a_first_line_glyph_hops_out_of_the_text_region_and_is_cut_only_by_the_image`・`everything_but_a_hopping_glyph_is_cut_at_the_region_edge_like_a_talk_without_motion`、切り抜きを全部外す／薄れの組だけ外す／姿 0 の字だけ外す → 後者と `glyphs_swinging_beyond_the_text_region_are_cut_only_by_the_image`、姿の在る字も切る → 最後のもの、中身の範囲に 3 割の決め打ちを使う → 最後のものと `glyphs_swinging_far_beyond_their_lines_are_whole_and_leave_nothing_behind` が赤。
- 7.1 で画素にしていない所: 箱の `Probe`（crate の中だけの動きなので、箱は `hop` の 2 本で見る）、区切りに分かれた行と切り抜きの組（1 行が 16,384px を越える時だけ）。
- 7.2 の較正（実 GPU）: 作り直した回の描きを飛ばす → `settled_glyphs_keep_every_pixel_when_a_motion_joins_and_when_the_last_one_ends`、中身の範囲を行の範囲にする／動きが終わったら余白を外す → `a_line_pushed_while_moving_fades_whole_in_its_last_pose` が赤。
- 7.2 で画素にしていない所: 新しい行と薄れている行が重なる画素（F16 の重ねが 8bit の式に乗らない）、動いている字のインクの下に在る落ち着いた字の画素。
- 9.2 の較正: 見本の命令の名前を `reveel` に変える → `text_reveal_is_owned_by_the_text_layer_and_known` が赤。
- 8 の測り（`research.md` §10.7）: 3 回目（両方の机）で、CPU 時間の最大は 14.1＝2.5ms・14.2＝5.4ms・14.3＝8.8ms。実時間の最大は 23.4・24.4・43.4ms で、優先度を高くした回だけなら 2.5・3.8・8.0ms（ほかのプロセスの横取りが原因で、描き方の直しでは縮まない）。絵の使い回しは入れていない。CPU 時間の最大で判定することは開発者が認めた（2026-12-13）。要件 14.4 と設計の Performance の節を、この数え方と 2 つの机に合わせて直した。
- 9.3・最終検証: 実 GPU 11 本 42 テストが緑。全体テスト（`tools/test-all.ps1`）は 28 段のうち 27 段が緑で、18,733 本が緑・`wintf` の lib の 34 本だけが赤。赤は、見えた分がどれも `0x8899000C`（描画の装置が失われた）で、この spec は `crates/wintf` を変えていない。`cargo test -p wintf` を 1 回だけ回し直して全部緑（lib 1,892 本）だったので、この 1 回を揺れとして申し送る。横断の検証は GO（動作を壊す不具合 0）。
- 実機の窓での見た目は、emo2 のバルーンで開発者が見て確かめる。
- 完了時の棚卸: その場で解決 0 件（軽い 2 件は 9.3 で直した）・申し送り 5 件（`wintf-gpu-test-load-flakes`・`emo-text-color-glyph-reuse`・`talk-fast-forward`・`sakura-time-directives`・`text-ruby`）・起票 0 件。
