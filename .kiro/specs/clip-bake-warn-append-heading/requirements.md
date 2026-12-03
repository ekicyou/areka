# Requirements Document

## Project Description (Input)
ゴーストの作者が、シェルの element定義の `--clipping` の矩形が画像とまったく重ならないときに焼く段が出す `warn!` から、直す行を探せない。焼く段は使い場所ごとに 1 件の記録を出すが、その見出しは `surface.append*`ブレスの行でも `surface5` の形になり、`surface.append5` と出ない（`surface5` のブレスを探しても行が無い）。読み込みの段が同じ行に出す記録は `surface.append5` と正しく出ており、ずれているのは焼く段の記録の見出しだけ。描画は正しい。

`surface.append*`ブレスの行の重ならない矩形の記録が `surface.append5` の形の見出しで出るように直すか、今の形を受け入れることに決めて互換の記録に残す。どちらに決めたかを記録する。直し方の 3 案（A: 焼く段に渡す面の組に append の範囲を持たせて焼く段が見出しを組む／B: 焼く段は重ならない使い場所を返すだけにし、焼く一覧を組む側が記録を出す／C: 今の形を受け入れて `doc/COMPAT_ARCHITECTURE.md` §8 に書き足す）は要件の討議で選ぶ。完了の棚卸の調べは A を推す。詳細は `brief.md`。

## Introduction
element定義の `--clipping`（`element-clipping-option` で入った）の矩形が画像とまったく重ならないとき、areka はその element定義を描かず、シェルを読み込むたびに使い場所ごとに 1 件の `warn!` を出す。この記録の見出しは、ゴーストの作者が `surfaces.txt` の中で直す行を探す手がかりである。本 spec は、`surface.append*`ブレスの行の記録が、その行の書かれたブレスを指す見出しで出るようにする。描画・記録の件数・記録の段は変えない。

> **起草の前提（討議で確かめる）**: 本書は brief の推奨に従い、見出しを直す案（A または B）を採る前提で書いた。案 C（今の形を受け入れる）が選ばれたときは、要件 1 を外し、要件 4.2 だけが効く（未決の問い 1）。

## Boundary Context
- **In scope**: 焼く段が出す「`--clipping` の矩形が画像と重ならない」記録の見出し（`surface.append*`ブレスの行）。選んだ案に要る型・呼び手の直し。決定論のテスト。決めの記録（案 C のときは互換の記録）。
- **Out of scope**: 読み込みの段の記録（同じ行に `surface.append5` と正しく出ている）。`--clipping` の読み・矩形の束縛・切り抜き・描画。焼く段のほかの `warn!`。焼く一覧を組む側が読み込みの段の記録を 1 件 1 行で出す繰り返し。見出しの記述子の組み方そのもの（`N`・`N,M`・`N-M`・`!N`・`!N-M` の綴り。未決の問い 2）。
- **Adjacent expectations**: 焼く一覧は `surface*`ブレスの面の後ろへ `surface.append*`ブレスの面を足したものとして焼く段に届く（`element-clipping-option` で入った取り込み。本 spec はこの取り込みと焼く結果を変えない）。同じウェーブ C32 の約束として、本 spec は `Cargo.lock` に触らず、`areka-emo-text` に新しいソースファイルを足さず、`multi-ghost-runtime`・`shiori4-com-retire` の触るファイルに触らない。`doc/COMPAT_ARCHITECTURE.md` は §8 の別々の行だけを触る。

## Requirements

### Requirement 1: `surface.append*`ブレスの行の記録の見出し
**Objective:** ゴーストの作者として、重ならない矩形の記録の見出しから `surfaces.txt` の直す行のブレスを探し当てたい。そうすれば `surface.append*`ブレスに書いた `--clipping` の誤りを迷わずに直せる。

#### Acceptance Criteria
1. When シェルの読み込みで、`surface.append*`ブレスの element定義の `--clipping` の矩形が画像とまったく重ならないとき, the areka shall その使い場所の記録の見出しを、`surface.append` にそのブレスの見出しの記述子を続けた形（例 `surface.append5`・`surface.append10,2100-2110`）で出す。
2. When シェルの読み込みで、`surface*`ブレスの element定義の `--clipping` の矩形が画像とまったく重ならないとき, the areka shall その使い場所の記録の見出しを、今までどおり `surface` にそのブレスの見出しの記述子を続けた形（例 `surface5`・`surface0,1`）で出す。
3. When 同じシェルで、`surface*`ブレスと、同じ記述子の `surface.append*`ブレス（例 `surface5` と `surface.append5`）の両方に重ならない矩形の element定義があるとき, the areka shall 使い場所ごとに 1 件ずつ記録を出し、それぞれに自分の書かれたブレスの見出しを添える（`surface.append5` の行の記録を `surface5` の見出しで出さない）。
4. When 1 つの `surface.append*`ブレスに重ならない矩形の element定義が複数あるとき, the areka shall どの記録にも同じ `surface.append…` の見出しを添え、element の番号で行を見分けられるようにする。

### Requirement 2: 記録の出し方と中身を変えない
**Objective:** ゴーストの作者と開発者として、見出しのほかは今までと同じ記録を受け取りたい。そうすれば記録を読む手順やログの絞り込みを変えずに済む。

#### Acceptance Criteria
1. The areka shall 重ならない矩形の記録を、今までどおり `warn!` の段で、使い場所ごとに 1 件・1 行、シェルを読み込む 1 回につき 1 件出す。
2. The areka shall 記録に添える項目（シェルのフォルダ・見出し・element の番号・切り抜きの矩形・画像の大きさ）と本文の文言を、見出しの値のほかは変えない。
3. While 記録を出さない読み込み（記録を黙らせた焼き直し）のとき, the areka shall 今までどおり重ならない矩形の記録を出さない。
4. The areka shall 記録の出どころ（ログの target `areka_emo_atlas`）を変えない（起草の前提: 案 A。案 B を採るときは出どころが焼く一覧を組む側へ移るので、討議で改める。未決の問い 3）。

### Requirement 3: 描画を変えない
**Objective:** ゴーストの利用者として、記録の直しで絵が変わらないことを望む。そうすれば記録の直しが表示の回帰を生まない。

#### Acceptance Criteria
1. The areka shall 重ならない矩形の element定義を、今までどおり何も描かず、外形に数えない。
2. The areka shall `surface*`・`surface.append*`ブレスの画像の焼き方・切り抜いた絵・描画の結果を、本 spec の前と同じにする。

### Requirement 4: 決めの記録
**Objective:** 開発者として、どの直し方に決めたかを後から引けるようにしたい。そうすれば同じ問いを繰り返さずに済む。

#### Acceptance Criteria
1. The areka の spec 文書 shall 採った直し方（見出しを直す案 A・B か、今の形を受け入れる案 C か）とその理由を残す。
2. Where 今の形を受け入れる案 C が選ばれたとき, the 互換の記録（`doc/COMPAT_ARCHITECTURE.md` §8 の「element定義の `--clipping`」の節） shall 焼く段の重ならない矩形の記録の見出しが `surface.append*`ブレスの行でも `surface` の形（例 `surface5`）で出ること、読み込みの段の記録は `surface.append…` の見出しで出ることを書き足す。

### Requirement 5: 決定論のテスト
**Objective:** 開発者として、見出しの決めをテストで固めたい。そうすれば後の変更で `surface.append*` の行の見出しが黙って崩れない。

#### Acceptance Criteria
1. Where 見出しを直す案（A または B）が選ばれたとき, the areka shall 次を実 GPU の画面や外のゴーストに頼らない決定論のテストで固める: 1.1 の `surface.append*` の行の見出し、1.2 の `surface*` の行の見出し、1.3 の両方が同じシェルにあるときの 2 件と見出し、2.1 の件数と記録の段。
2. The areka shall 3.2 の焼く結果が変わらないことを、今ある焼く段・焼く一覧の決定論のテストが緑のままであることで示す。
