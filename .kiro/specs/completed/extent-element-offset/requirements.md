# Requirements Document

## Project Description (Input)

- **困っている人**: シェルの作者と利用者。element定義で、ベースの画像の外へはみ出す位置（X,Y）に画像を置くと、はみ出した部分が描かれない。`surface-element-nesting` で置いた子のサーフェスの中に X,Y のずれた画像の element定義があるときも、同じように欠けうる。切られたことは記録に出ないので、気付けない。
- **今の状況**: 面ごとの外形（合成の絵と窓の大きさの元）は、画像の element定義と動く絵の子について「段の原点＋原寸」を数え、element定義自身の X,Y を足さない。描く命令は X,Y を足した位置に絵を置くので、外形と命令が食い違い、外形の外は D2D の描き先の大きさで黙って切られる。子のサーフェスを置く element定義の X,Y と、pattern定義の X,Y は外形に足している。シェル全体の外形（配置が使う）は画像の element定義の X,Y も足している。完了 spec `areka-P0-emo-compose` の要件 6.5 は外形を「配置オフセット＋原寸」の和集合と書き、実装のほうがずれている。既存の外形のテストは element定義の位置がすべて 0,0 で、このずれを固定していない。
- **変えたいこと**: ukadoc の読みを確かめた上で外形の規則を 1 つに決め、描く命令と外形が食い違わない（描くと決めた絵が黙って切られない）ようにする。切る規則を選ぶなら、切ったことを記録に残す。窓の大きさが変わる検体を測って記録し、決定論テストで固定する。

（出どころ: `.kiro/specs/extent-element-offset/brief.md`。2026-11-28 棚卸㊺の再測定・`draw-methods-canon` からの申し送りを含む。）

## Introduction

本 spec は、サーフェスの外形（合成した絵の大きさ・それを受け取る窓の大きさ）が、element定義の X,Y に置かれた絵を数えないために、ベースの外へはみ出す絵が記録なしに切られる不具合を直す。外形の規則を 1 つに決めて文書に残し、描く命令が置く絵と外形が食い違わないことを、X,Y が 0 でない element定義・入れ子の子の中の element定義・動く絵の子で決定論テストに固定する。

規則は「今の描き方が平行移動だけである」ことに寄りかからない形で書く。element定義ごとの行列の変換が後で入っても、「描く命令が絵を置く範囲を外形が数える」という同じ文で読めるようにする。

> **裁定（2026-11-28・要件の討議）**: brief の案 A（element定義の X,Y を足した「置く位置＋原寸」の和集合に揃える）を取る。ukadoc は合成した絵の大きさを定めておらず、SSP の見え方（開発ゴースト「窓際のぱすたさん」の 2026-10-19 の実機の結果・`research.md` 4.5）は element定義の X,Y を足した和集合だった。案 B（ベースの大きさで切って記録する）は取らない。

## Boundary Context

- **In scope**:
  - 面ごとの外形が、画像の element定義・動く絵の子の element定義について、その element定義の X,Y をどう数えるかの規則（根の面・入れ子の子の中の段の両方）。
  - 決めた規則の文書化（ukadoc の読み・`doc/COMPAT_ARCHITECTURE.md` §8 の行・上流の完了 spec の要件の読みの整理）。
  - 規則の決定論テスト（X,Y が 0 でない element定義・入れ子の子の中の element定義・動く絵の子）と、外形の期待値が動くテストの書き換えとその理由の記録。
  - リポジトリの検体（`vendors/sample_ghost/` の emo2 ほか）で窓の大きさが変わる面の測り直しと記録。
  - 申し送りの後始末: 表示の側の GPU のテストが外形の穴を避けるために敷いている全透明の原寸の絵を外し、敷かずに同じ答えになることを確かめ直す。
- **Out of scope**:
  - 描く命令の位置（今のまま正しい）。描画メソッド（`blend-*` ほか）。element定義のオプション（`--clipping` は `element-clipping-option`）。動く絵の再生。`import` の画像の読み込み（`animated-image-import`）。
  - 外形の原点の決め方と窓の位置の決め方（外形の左上は今までどおり段の原点 (0,0) に固定する）。
  - 当たり判定の領域（外形と独立）。
  - シェル全体の外形（既に element定義の X,Y を数えている）。
  - 着せ替えの最初の pattern の取り方: brief の挙げた「外形は番号が最小、命令は番号が 0」の食い違いは今のコードに無い（命令の側に番号 0 を取る道は無く、純 `bind` は全部のコマ、`bind+random` は今のコマだけを描く）。`bind+random` の番号が最小でないコマを外形に数えないことは、ほかのアニメーションのコマの扱い（議題で裁定）と同じ決まりとして扱う。
- **Adjacent expectations**:
  - 表示（`areka-emo-present`）と配置の採寸（`areka-placement`）は、合成が返す外形をそのまま窓の大きさとして使い、本 spec で自分の側の規則を変えない。外形が広がった面では、窓が広がって見える。
  - 上流の完了 spec `areka-P0-emo-compose`（要件 6.5＝外形の定義）と `areka-P0-surface-element-nesting`（要件 7.1＝入れ子の無いシェルの外形は前と同じ）の読みを、本 spec が整理する（7.1 は、はみ出す画像を持つシェルについて明示的に上書きする）。
  - 同じウェーブ（C29）の約束: 本 spec のテストは外形の兄弟の新しいテストのファイルに置き、記録の検査をまとめた既存のファイル（`log_firing_tests.rs`）と試験の支え（`plan_test_support.rs`）に触らない（本 spec は記録を足さない）。`doc/COMPAT_ARCHITECTURE.md` §8 は本 spec の行だけを足す。
  - 入れ子の子のサーフェスを `asis` で描くときの黒の範囲は子の外形に従うので、子の外形が広がればその範囲も広がる（§8 の行に書き添える）。
  - 下流の `animated-image-import`・`element-clipping-option`・`seriko-interval-combinations` は、本 spec で決めた外形の規則の上に乗る。

## Requirements

### Requirement 1: 外形の規則を 1 つに決めて書き残す

**Objective:** As a シェルの作者, I want element定義の X,Y に置いた絵が窓の大きさにどう数えられるかが 1 つの規則として書かれていること, so that はみ出す絵を描いたときにどう見えるかを前もって知れる

#### Acceptance Criteria

1. The areka shall 面ごとの外形の規則（何を数え、何を数えないか・原点の扱い）を 1 つの文で `doc/COMPAT_ARCHITECTURE.md` §8 の沈黙ルール対応表に書き残す
2. The areka shall その行に、ukadoc の element定義の項が外形（窓の大きさ）を定めていないこと、element0 と `base` の記述をどう読んだかを、ukadoc の出どころとともに書く（ukadoc で読めない点は SSP で測った見え方を、測った版とともに書く）
3. The areka shall 外形の規則を「element定義と、`always`・純 `bind` の pattern定義について、描く命令が絵を置く範囲を外形が数える」という、置き方が平行移動か行列の変換かに依らない形で書く
4. When 本 spec の規則が上流の完了 spec の要件の読み（`areka-P0-emo-compose` の要件 6.5・`areka-P0-surface-element-nesting` の要件 7.1）と違う結果を生む場合, the areka shall どの要件のどの読みを本 spec が上書きしたかを、§8 の行か上流の完了 spec への注記に書き残す
5. The areka shall `always`・純 `bind` 以外のアニメーションのコマ（`random`・`sometimes` ほか、`bind+random` の番号が最小でないコマ）を今までどおり外形に数えず、その外へ出る部分は描かないことを、§8 の行に規則として書き残す
6. The areka shall element定義の X,Y が負のとき、外形の原点より左上へ出る部分を描かないことを、§8 の行に規則として書き残す（記録は足さない）

### Requirement 2: element定義の X,Y に置いた絵を外形に数える

**Objective:** As a シェルの利用者, I want element定義でベースの外へはみ出す位置に置かれた絵が切られずに見えること, so that シェルの作者が描くと決めた絵がそのまま出る

#### Acceptance Criteria

1. When 画像の element定義が X,Y（0 でない値を含む）の位置に絵を置く場合, the areka shall その面の外形の右端と下端を、段の原点に X,Y を足した位置に絵の原寸を足した右下まで含むように数える
2. When 入れ子で置いた子のサーフェスの中に、X,Y のずれた画像の element定義がある場合, the areka shall 子を置いた位置まで累積した原点にその element定義の X,Y を足した位置で、絵の原寸を外形に数える
3. When 動く絵の子の element定義が X,Y の位置に置かれる場合, the areka shall 画像の element定義と同じ規則で、X,Y を足した位置に子の原寸を外形に数える
4. The areka shall 描く命令が置く絵のうち、外形の原点より右下にある部分を、外形の外へ出さない（描く命令の置く範囲の右端・下端は、すべて外形の右端・下端の内に収まる）
5. If element定義の X,Y が負で、絵の一部が外形の原点より左または上に出る場合, the areka shall 外形の原点を (0,0) に保ち、原点より左上の部分を外形に含めない（そのため外形が本 spec の前より小さくなる面がありうる）
6. If ある面のすべての絵が外形の原点より左上に出て外形が空になる場合, the areka shall 今ある空の合成の扱い（記録を出して合成の失敗とする）をする
7. The areka shall 全透明（描く画素が無い）の絵を置く element定義も、原寸が分かっている限り、描く画素のある絵と同じ規則で外形に数える
8. The areka shall 画像の解決に失敗して原寸の分からない element定義を、今までどおり外形に数えない
9. The areka shall 外形が有効な bind の組に依らない（同じ面に違う着せ替えの組を渡しても外形が変わらない）という今の性質を保つ
10. The areka shall 子のサーフェスを置く element定義と pattern定義の X,Y の数え方を、今の数え方から変えない

### Requirement 3: 外形の上限を越える場合の扱いを保つ

**Objective:** As a シェルの利用者, I want 絵を大きくはみ出させたシェルでも areka が壊れず、原因が記録に出ること, so that 異常に大きい外形で動作が重くなったり落ちたりしない

#### Acceptance Criteria

1. If element定義の X,Y を数えた結果、外形が今の上限（一辺と面積の上限）を越える場合, the areka shall 今の上限を越えたときと同じ扱い（合成の失敗として記録する）をする
2. The areka shall 外形の上限の値を本 spec で変えない

### Requirement 4: 窓の側は外形を受け取るだけで変わらない

**Objective:** As a シェルの利用者, I want 外形が変わった面では窓がその外形どおりの大きさで出ること, so that 合成の絵と窓の大きさが食い違わない

#### Acceptance Criteria

1. When ある面の外形が本 spec の規則で変わった場合, the areka shall その面を表示する窓の大きさと配置の採寸を、変わった外形どおりにする
2. The areka shall 外形の原点（窓の左上に当たる点）と窓の位置の決め方を、本 spec で変えない
3. The areka shall 当たり判定の領域（collision定義）を、本 spec で変えない（新しく描かれるようになった画素が窓の α でマウスに当たるようになるのは、描かれた絵に従う今の決まりのままとする）
4. While シェルのどの面にも、段の原点＋原寸の外へ絵を出す element定義が無い場合, the areka shall その面の外形・絵・窓の大きさを本 spec の前と同じにする

### Requirement 5: 検体での窓の大きさの測り直しと期待値の書き換えの記録

**Objective:** As a 開発者, I want 規則を変えて窓の大きさが変わる検体の面が前もって分かり、テストの期待値を書き換えた理由が残ること, so that 期待値を黙って書き換えずに済み、互換の影響を確かめられる

#### Acceptance Criteria

1. The areka shall リポジトリの検体（`vendors/sample_ghost/` の全部のゴーストのシェル）について、本 spec の規則で外形が変わる面を、面の番号と前後の外形の大きさとともに列挙して記録する
2. If 外形が変わる面が 1 つも無い検体がある場合, the areka shall その検体を「変わる面は 0」と明示して記録する
3. When 本 spec の規則のために既存のテストの外形の期待値（golden を含む）を書き換える場合, the areka shall 書き換えた期待値ごとに、どの element定義の X,Y が数えられて変わったかを記録する
4. The areka shall 外形の期待値を、変わる理由の記録なしに書き換えない

### Requirement 6: 決定論テストで規則を固定する

**Objective:** As a 開発者, I want 外形と描く命令の食い違いがテストで捕まること, so that 後の spec（行列の変換・`import`・切り抜き）が外形を壊したときにすぐ分かる

#### Acceptance Criteria

1. The areka shall X,Y が 0 でない画像の element定義を持つ面について、外形が要件 2 の規則どおりになることを、決定論テストで確かめる
2. The areka shall 入れ子で置いた子のサーフェスの中に X,Y のずれた画像の element定義がある面について、外形が規則どおりになることを、決定論テストで確かめる
3. The areka shall X,Y のずれた動く絵の子の element定義を持つ面について、外形が規則どおりになることを、決定論テストで確かめる
4. The areka shall 同じ面から作った描く命令の列の、置く範囲の右端・下端がすべて外形の内に収まることを、決定論テストで確かめる
5. The areka shall X,Y が負の element定義（一部が左上へ出る面と、すべてが左上へ出て外形が空になる面）と、全透明の絵の element定義について、外形と合成の結果が規則どおりになることを決定論テストで確かめる
6. When 表示の側の GPU のテストが外形の穴を避けるために全透明の原寸の絵を最初に敷いている場合, the areka shall その敷き物を外し、敷かずに同じ画素の答えになることを確かめ直す
