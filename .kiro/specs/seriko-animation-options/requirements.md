# Requirements Document

## Project Description (Input)

- **困っている人**: SERIKO の `animation*.option` を書いたシェルの作者と、そのシェルを使う利用者。
- **今の状況**: `animationN.option,exclusive`（旧書式 `Noption,exclusive`）・`background`・`shared-index` を書いても、areka ではどれも効かない。読み手は option の行を 1 行につき 1 件の「働かせていない」警告にして捨てる。そのため、排他のつもりのアニメーションに他のアニメーションが重なり、背面に置くつもりの絵がベースサーフェスの手前に出て、`\s` の切り替えをまたいで続くはずのアニメーションが最初からやり直す。
- **変えたいこと**: 3 つの option を ukadoc の定めどおりに働かせる。働かせられない書き方（知らない option の語・崩れた ID の並び）は記録に残す。働くようになった option には「働かせていない」警告を出さない。

## Introduction

本書は、SERIKO のアニメーションの option（`exclusive`・`background`・`shared-index`）について、読み方・働き・記録・文書を定める。正典は ukadoc の `descript_shell_surfaces` の 4 項目である。

- `animation*.option,exclusive`（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#animation-star-.option ）
- `animation*.option,background`（同 `#animation-star-.option-2`）
- `animation*.option,shared-index`（同 `#animation-star-.option-3`・SSP 2.6.02）
- `animation*.option,オプション`（同 `#animation-star-.option-4`・`+` の組み合わせと ID の並び）

ukadoc が書いていない点（`exclusive` の「終了」の中身・止めた絵の扱い・`background` と描画メソッドの組み合わせ・`shared-index` のコマの途中の扱い・areka 独自の `hover` の語との組み合わせ）は、要件の討議（2026-12-19）で決めた。`exclusive` の終わり・止めた絵・止めていた間の開始の 3 点は、SSP の中のシェル（emily4 の surface20）で見え方を測って決めた（`research.md` §8.5 の M1〜M3）。`background` と `shared-index` の残りの点は SSP で測らず、ukadoc の字面から決めた（SSP は参考の 1 つで、正典ではない）。

### 例

```
surface0
{
animation10.interval,random,4
animation10.option,exclusive
animation10.pattern0,overlay,110,100,0,0
animation10.pattern1,overlay,111,100,0,0

animation20.interval,always
animation20.option,background
animation20.pattern0,overlay,120,200,0,0

animation30.interval,always
animation30.option,shared-index
animation30.pattern0,overlay,130,100,0,0
animation30.pattern1,overlay,131,100,0,0
}
```

- animation10 が始まると、surface0 のほかのアニメーション（20・30）は止まり、animation10 が終わるまで始まらない。`animation10.option,exclusive,(30)` と書けば、止めて始めさせないのは animation30 だけになる。
- animation20 の絵は、ベースサーフェス（surface0 の画像）の後ろに描かれる。ベースサーフェスの透明な所から見える。
- surface0 から、同じく `animation30.option,shared-index` を書いた surface1 へ `\s[1]` で切り替えたとき、surface0 で animation30 が pattern1 まで進んでいれば、surface1 の animation30 は pattern1 から続く。

### 用語

- **option の行**: 新しい書式の `animationN.option,…` と旧書式の `Noption,…` の行。
- **option の語**: option の行の 2 つ目の欄を `+` で区切った 1 つ 1 つ（`exclusive`・`background`・`shared-index`）。
- **ID の並び**: `exclusive` の後ろの欄に書く `(1,3,5)` の形の animation ID の並び。
- **排他のアニメーション**: `exclusive` を書いた animation。
- **排他の相手**: 排他のアニメーションが止めて始めさせない animation。ID の並びが無ければ同じ面のほかのすべての animation（要件 3.6・3.7 の例外を除く）、ID の並びがあればその ID の animation。
- **再生している**: animation が始まってから、最後のコマを過ぎるか、`-1` のコマに着くか、止められるまでの間。最後のコマを過ぎた後に絵だけが残っている間は含めない。
- **絵が残っている**: 再生を終えた animation の最後のコマの絵が、まだ出ている間。
- **着せ替えの animation**: interval に `bind` を含む animation（`bind` 単独と `bind` の組み合わせ）。
- **部品**: 入れ子のサーフェス（子のサーフェス）・element の子・film の子として描かれる animation。
- **面の切り替え**: `\s` によるベースサーフェスの切り替え。

## Boundary Context

- **In scope**:
  - option の行の読み取り（新旧の書式・`+` の組み合わせ・`exclusive` の ID の並び）。
  - `exclusive`・`background`・`shared-index` の働き。
  - 知らない option の語・崩れた ID の並びなどの記録と、`seriko-legacy-pattern-format` が置いた「働かせていない」警告の後始末。
  - 決定論のテスト。網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の option の 4 行と、`doc/COMPAT_ARCHITECTURE.md` §8。
- **Out of scope**:
  - 旧書式の行の見分けと `version` の宣言（`seriko-legacy-pattern-format` が着地済み。本書はその見分けの答えをそのまま使う）。
  - 描画メソッドの語の働きそのものと、pattern定義の呼び出しの 7 語（`draw-methods-canon`・`draw-methods-blend`・`seriko-pattern-calls`）。本書は呼び出しで始まる animation に `exclusive` の門を当てるだけで、呼び出しの決まりは変えない。
  - interval の抽選と組み合わせの決まり（`seriko-interval-combinations`・`seriko-trigger-lottery-gaps`）。
  - 台本の `\i[ID]`（`seriko-script-triggers`）と `\![anim,…]`（後の spec）。どちらも今の areka には無い。
  - `animation*.name`（SSP 2.8.24 の定義名）。ID の並びに名前を書いた場合の扱いは要件 2.6 だけを定める。
  - descript.txt の bindoption の `exclusive`（着せ替えの組の排他）。本書の `exclusive` とは別の働きで、変えない。
  - キーフレームの `option,shared`（`keyframe-definition`）。
  - バルーンのサーフェスの animation。本書の働きは、シェルの面の animation だけに当てる。バルーンの絵は、ベースウェアが element だけの surfaces.txt を組み立てて読むので、option の行が読み手に届く道が無い（要件 2.10）。
- **Adjacent expectations**:
  - 再生の門（着せ替えの状態・`hover` の当たり判定）と、着せ替えの時刻の決まり（無効の間は始めない・有効になった時刻から始める・先の 1 回の後につないだ語）は、`seriko-interval-combinations` と `shell-hover-animation` が着地させた形をそのまま使い、`exclusive` の門はその上に重ねる。
  - 後の spec が台本からの開始（`\i[ID]`・`\![anim,…]`）を作るときは、本書の `exclusive` の門を通す。
  - ロードマップのウェーブ C44 の表で、この spec が触ってよいのは、シェルの読み手（`crates/areka-parsers/src/shell/{decode,model,legacy}.rs`）・`Animation` を直に組む試験のファイル（emo-atlas・emo-compose・`crates/areka-emo-present/src/presenter_test_support.rs`・parsers・seriko）・seriko の表と再生のファイル群・合成の計画（`crates/areka-emo-compose/src/{plan,plan_base}.rs`）・網羅台帳の別々の行・`doc/COMPAT_ARCHITECTURE.md` §8 である。emo-present で直すのは `presenter_test_support.rs` の `Animation` の組み立てだけ。一覧の外に手が届くときは、設計の段でロードマップのウェーブの表の欄も直す。
  - 待機の毎フレームの確保 0 の約束（`areka-seriko` の確保の数の試験）を赤にしない。

## Requirements

### 要件 1: option の行の読み取り

**Objective:** As a シェルの作者, I want ukadoc の書き方どおりに option を書けること, so that 書いた option が新旧どちらの書式でも同じに読まれる。

#### Acceptance Criteria

1. When `animationN.option` の行の 2 つ目の欄が `exclusive`・`background`・`shared-index` のどれかのとき, the areka shall animation N にその option を付けて読む。
2. When 2 つ目の欄が option の語を `+` でつないだものとき（例: `exclusive+background`）, the areka shall つないだ語をすべて animation N に付け、語の順を問わない。
3. When `exclusive` を含む行の 3 つ目の欄から ID の並びが書かれているとき（例: `animation10.option,exclusive,(1,3,5)`）, the areka shall その並びを animation N の排他の相手として読む。並びの区切りと括弧は、pattern定義の呼び出しの相手の欄と同じ読み方（`(…)`・`[…]`・`,`・`.`）で読む。
4. When `exclusive` とほかの語をつないだ行に ID の並びがあるとき（例: `exclusive+background,(1,3,5)`）, the areka shall 並びを `exclusive` にだけ当て、ほかの語の働きには並びを使わない。
5. The areka shall 旧書式の `Noption` の行を、同じ中身の新しい書式の `animationN.option` の行と区別できない値に読む（`+` の組み合わせと ID の並びを含む）。
6. The areka shall option の語を、大文字・小文字を含めて綴りどおりに見比べる（interval の語と同じ）。
7. When 同じ面の同じ animation N に option の行が 2 行以上あるとき, the areka shall 後の行だけを使う（interval の行と同じ）。
8. The areka shall option の行の読み取りを、`surface*`ブレス・`surface.append*`ブレスのどちらに書いても同じにする。
9. The areka shall option の行を書いていない animation の読み方・動き・記録を変えない。
10. When `surface.append*`ブレスに、追記先の面に既にある animation N の option の行だけを書いたとき, the areka shall 今の animation 単位の先勝ちの決まりのまま、追記の animation N を二重定義として記録して捨てる（option だけを足す例外を作らない）。

### 要件 2: 働かせられない書き方の記録

**Objective:** As a シェルの作者, I want 働かない書き方をしたときに理由が記録に残ること, so that 書き間違いに気づいて直せる。

#### Acceptance Criteria

1. If option の語に知らない語があるなら（例: `exclusiv`・`Background`）, then the areka shall その語を使わず、同じ行の知っている語は働かせ、記録を残す。
2. If option の語の欄が空、または `+` の前後の語が空なら（例: `animation10.option,`・`exclusive+`）, then the areka shall 空の語を使わず、同じ行の知っている語は働かせ、記録を残す。
3. If ID の並びが崩れているなら（閉じ括弧が無い・並びの中身が空）, then the areka shall その行の `exclusive` を働かせず、同じ行のほかの語は働かせ、記録を残す。
4. If ID の並びが `exclusive` を含まない行に書かれているなら（例: `background,(1,3)`）, then the areka shall 並びを使わず、記録を残す。
5. If 着せ替えの animation に `exclusive` が書かれているなら, then the areka shall その animation の `exclusive` を働かせず、ukadoc で未定義であることを添えた記録を残す。
6. If ID の並びの中に animation ID として読めない要素があるなら（例: `(1,まばたき,3)`）, then the areka shall その要素を使わず、読めた ID は使い、記録を残す（`animation*.name` の名前は読まない）。
7. The areka shall この要件の記録を、シェルを読み込んだときに `warn!` として、option の行 1 行につき 1 件だけ出し、ファイル名・ブレスの見出し・行の原文・理由を添える。
8. When option の行のすべての語と ID の並びが働くとき, the areka shall その行について記録を残さない（`seriko-legacy-pattern-format` が置いた「働かせていない」警告を出さない）。
9. The areka shall 同じ option の語が 1 行に 2 回以上書かれたとき（例: `exclusive+exclusive`）、1 回書いたのと同じに働かせ、記録を残さない。
10. The areka shall バルーンの絵を、option の行を含まない surfaces.txt（element だけを並べたもの）から組み立てるまま変えない。バルーンの絵に option の行が届く道は無いので、バルーンについての記録は要らない（`COMPAT_ARCHITECTURE.md` §8 にこの事実を書く）。
11. If 部品として描かれる animation に `exclusive` が書かれているなら, then the areka shall その animation の `exclusive` を働かせず、部品の中では働かないことを添えた記録を残す（`background`・`shared-index` の扱いは要件 5・6 による）。

### 要件 3: exclusive の開始と相手の停止

**Objective:** As a シェルの作者, I want 排他のアニメーションの間はほかの動きを止められること, so that 大きな動きの最中に瞬きなどの絵が重ならない。

#### Acceptance Criteria

1. When 排他のアニメーションが始まったとき, the areka shall 同じ面で再生している排他の相手をすべてその時刻に止め、止めた animation の絵を消す（`always` の相手も、頭のコマの絵を残さずに消す）。同じ面で絵が残っている排他の相手の絵も、その時刻に消す（SSP の測り M3。同じ位置に絵を出す排他のアニメーションを `\i` で出し替える使い方が、この働きに頼る）。
2. While 排他のアニメーションが再生している間, the areka shall 排他の相手を新しく始めない（interval による開始・pattern定義の呼び出しによる開始・`hover` の語の開始・面の切り替えによる開始のどれも）。
3. While 排他のアニメーションが再生している間, the areka shall 排他の相手でない animation（ID の並びに無い animation と、要件 3.6・3.7 で外した animation）を、今までどおり始めて進める。
4. While 排他のアニメーションが再生している間, the areka shall ほかの排他のアニメーションも新しく始めない（ほかの排他のアニメーションが排他の相手に当たるとき）。
5. While 排他のアニメーションが再生している間, the areka shall 排他のアニメーション自身の pattern定義の呼び出しで始める相手にも、要件 3.2 を当てる（ukadoc の「他のいかなるアニメーションも新たに開始されない」と、SSP の測り M2 による）。
6. The areka shall 着せ替えの animation を、ID の並びの無い `exclusive` の排他の相手に含めない（止めない・始めるのを止めない）。ID の並びに着せ替えの animation の ID が書かれたときは、再生を持つ着せ替えの animation（`bind` と `always` などの組み合わせ）だけを排他の相手に含める。再生を持たない `bind` 単独の animation は、着ている服として描かれるので、並びに書かれても止めない。
7. The areka shall 部品の animation を排他の相手に含めず、排他のアニメーションと同じ面の、部品でない animation だけを排他の相手にする。
8. The areka shall `exclusive` の働きを、同じキャラクターのシェルの窓の中だけに当て、ほかのキャラクター（`\0`・`\1` など別のスコープ）の animation には当てない。
9. When 排他のアニメーションが始まり相手を止めたとき, the areka shall 排他のアニメーションの ID と止めた animation の ID を記録に残す（今の再生の停止の記録と同じ水準）。
10. When 排他のアニメーションと、その排他の相手が同じ時刻に始まる時機を迎えたとき, the areka shall 抽選や評価の順と、開始の種類（抽選・`always`・3 語の引き金・呼び出し・面に入った作り直し）に関係なく排他のアニメーションを始め、相手は始めない（相手の開始の記録も、頭のコマの呼び出しの働きも出さない）。排他のアニメーションどうしが同じ時刻に互いを相手にするときは、今の抽選の決まった順（スコープ・animation ID の小さい順）で先のものだけを始める。

### 要件 4: exclusive の終わりとその後

**Objective:** As a シェルの作者, I want 排他のアニメーションが終わった後に、ほかの動きが自然に戻ること, so that 排他の後に絵が止まったままにならない。

#### Acceptance Criteria

1. The areka shall 排他のアニメーションが再生をやめた時刻を「終了」とする（最後のコマを過ぎた・`-1` のコマに着いた・pattern定義の `stop` の呼び出しで止められた・着せ替えや `hover` の門が閉じて止められた・面が切り替わった、のどれか。最後のコマの絵が残っていても、最後のコマを過ぎた時刻で終了する＝SSP の測り M1）。
2. While `always`（`hover` の乗っている間ループを含む）の排他のアニメーションが再生している間, the areka shall 排他の相手を始めない（面が切り替わるか、門が閉じて止められるまで続く）。
3. When 排他のアニメーションが終了したとき, the areka shall 止めていた `always` の animation を、終了の時刻から最初のコマで始め直す（刻みの時刻に丸めない）。
4. When 排他のアニメーションが終了したとき, the areka shall `random`・`sometimes`・`rarely` の animation を次の抽選から今までどおり扱い、止めていた間の抽選の当たりをためて後から始めない（SSP の測り M2）。
5. When 排他のアニメーションが終了したとき, the areka shall `periodic`・`talk` の animation を次の時機から始め、止めていた間に来た時機をためて後から始めない。
6. When 排他のアニメーションが終了したとき, the areka shall 止めていた間に始まる時機を迎えた `runonce` の animation を後から始めない。止められた `runonce` の animation も始め直さない。
7. When 排他のアニメーションが終了したとき、カーソルが `hover` の乗っている間ループの当たり判定にまだ乗っているなら, the areka shall その animation を最初のコマから始める。
8. When 排他のアニメーションが終了したとき, the areka shall 止めていた間に乗った `hover+runonce` の animation を後から始めない。
9. When 排他のアニメーションが終了したとき, the areka shall 終了を記録に残す（排他のアニメーションの ID を添える）。

### 要件 5: background の重ね順

**Objective:** As a シェルの作者, I want アニメーションの絵をベースサーフェスの後ろに描けること, so that 体の後ろで揺れる髪や背景の動きを書ける。

#### Acceptance Criteria

1. While `background` を付けた animation の絵が出ている間, the areka shall その絵をベースサーフェスと、ベースサーフェスに重ねた element の絵より後ろ（画面の奥）に描く。
2. The areka shall `background` を付けた animation の絵を、ベースサーフェスの透明な所と、ベースサーフェスの外の所でだけ見えるように描く（ベースサーフェスの不透明な所では隠れる。ベースサーフェスの最初の element の描画メソッドが `overlay` 以外のときも同じ）。
3. When `background` を付けた animation が同じ面に 2 つ以上あるとき, the areka shall その間の前後を、`background` の無い animation と同じ `animation-sort` の決まりで決める。
4. The areka shall `background` の無い animation の重ね順と見え方を変えない。
5. The areka shall `background` を、interval の種類（着せ替えの animation・`hover` の語・`always` など）に関係なく同じに働かせる。
6. The areka shall `background` を付けた animation の描画メソッドの働きを、後ろの層の中で、`background` の無いときと同じ意味で当てる。`base` の描画メソッドは、`background` があってもベースサーフェスを置き換える今の働きのままにする。
7. The areka shall `background` を付けた animation の絵を、窓の大きさ（外形）とクリックの当たり（描いた絵の不透明な所）について、`background` の無い animation の絵と同じに数える。
8. Where `background` を付けた animation が部品の面（入れ子のサーフェスなど）の中にあるとき, the areka shall その絵を、その部品の面のベースサーフェスの後ろに、要件 5.1〜5.7 と同じ決まりで描く。

### 要件 6: shared-index の引き継ぎ

**Objective:** As a シェルの作者, I want 表情を切り替えても続きの動きをつなげられること, so that `\s` の切り替えのたびに動きが最初に戻って見えない。

#### Acceptance Criteria

1. When 面を切り替えたとき、切り替え前の面で animation N が再生していて、切り替え前と切り替え後の両方の animation N に `shared-index` があり、切り替え後の animation N に、切り替え前に出していたコマと同じ pattern ID（`animationN.patternM` の M＝コマの番号。ukadoc の例「pattern4 から再スタート」による）があるとき, the areka shall 切り替え後の animation N をその pattern ID のコマから続ける。
2. When 要件 6.1 の条件のどれかが欠けるとき（片方だけに `shared-index` がある・切り替え後に同じ pattern ID が無い・切り替え前に再生していない）, the areka shall 切り替え後の animation N を、今の面の切り替えと同じに最初から扱う。
3. The areka shall 引き継いだコマの待ちを、切り替えた時刻から数え始める（切り替え前にそのコマで過ぎた時間を持ち越さない）。
4. When 引き継いだ後, the areka shall 切り替え後の animation N の pattern定義・待ち・interval に従って進める（最後のコマの後の扱いも切り替え後の interval に従う）。
5. If 切り替え後の animation N の再生の門が閉じているなら（着せ替えを着ていない・`hover` の当たり判定に乗っていない）, then the areka shall 引き継がず、切り替え後の animation N を今の決まりどおりに扱う。
6. When 切り替え後の animation N が `runonce` で引き継いだとき, the areka shall 引き継いだ再生をその面の `runonce` の 1 回として数え、面を見せた時刻にもう一度始めない。
7. When 切り替え前の animation N が排他のアニメーションで、引き継いだとき, the areka shall 切り替え後の animation N に `exclusive` があれば排他を続け、無ければ切り替えの時刻に排他を終了する。
8. The areka shall 引き継ぎを同じキャラクター（同じスコープ）の中だけで行い、シェルかゴーストが替わったら引き継ぐ物を捨てる。
9. The areka shall 部品の animation の今の時計の持ち越しを変えない（`shared-index` は部品でない animation にだけ当てる）。
10. When 引き継いだとき, the areka shall 引き継いだ animation の ID と pattern ID を記録に残す。

### 要件 7: 今のシェルとの互換と、待機の負荷

**Objective:** As a ゴーストの利用者, I want option を書いていないシェルの見え方と待機の負荷が変わらないこと, so that 今のシェルがそのまま動く。

#### Acceptance Criteria

1. The areka shall option の行を書いていないシェルの再生・重ね順・面の切り替えの見え方と記録を変えない。
2. The areka shall 待機の毎フレームの確保 0 の約束（暖機の後の毎フレームで確保も再確保もしない）を、option を書いていないシェルについて守る。
3. While 排他のアニメーションが再生している間と、`background`・`shared-index` を書いたシェルを待機させている間, the areka shall 暖機の後の毎フレームで確保も再確保もしない（面の切り替えの瞬間は数えない）。

### 要件 8: 決定論のテスト

**Objective:** As a areka の開発者, I want option の読み方と働きが試験で固定されること, so that 後の変更で option の働きが黙って壊れない。

#### Acceptance Criteria

1. The areka shall 要件 1・2 の読み方と記録（新旧の書式・`+` の組み合わせ・ID の並び・崩れた書き方）を、手で作った検体のシェルで決定論の試験として固定する。
2. The areka shall 要件 3・4 の `exclusive` の働き（相手の停止・相手を始めないこと・ID の並び・終了の後の戻り方・`hover` との組み合わせ）を、注入した時刻で進める決定論の試験として固定する。
3. The areka shall 要件 5 の `background` の重ね順を、合成の計画の並びを見る決定論の試験として固定する。
4. The areka shall 要件 6 の `shared-index` の引き継ぎ（引き継ぐ場合と最初から扱う場合）を、注入した時刻で進める決定論の試験として固定する。
5. The areka shall 要件 7.3 を、確保の数の試験として固定する。

### 要件 9: 文書と網羅台帳

**Objective:** As a シェルの作者と areka の開発者, I want areka での option の読み方と ukadoc に無い決めが文書に残ること, so that 作者は SSP との違いを知れて、開発者は決めの理由を追える。

#### Acceptance Criteria

1. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に option の節を足し、ukadoc の要約・ukadoc が書いていない点の areka の決め（要件 2〜6 で討議して決めた内容・`hover` との組み合わせ・SSP の測り M1〜M3 を含む）・判定する試験のファイル・出典 spec を書く。
2. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 の「旧書式（SERIKO/1.x）の pattern定義」の節にある、option の行を働かせないという行を、本書の働きに合わせて直す。
3. The areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の option の 4 項目（`animation*.option,オプション`・`exclusive`・`background`・`shared-index`）の状態・持ち主（`seriko-animation-options`）・注記を、本書の働きに合わせて直し、生成物のレポートを作り直す。
4. The areka shall 本書で触る seriko のファイルのコメントに残る spec の要件番号（`crates/areka-seriko/src/table.rs`・`crates/areka-seriko/src/bind_tests.rs`）を外す（CLAUDE.md の `## Comments` の決まりによる）。
