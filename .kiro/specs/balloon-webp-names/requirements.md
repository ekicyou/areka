# Requirements Document

## Project Description (Input)
バルーンの作者（とくに areka 自前の既定バルーンを作る開発者）は、バルーンの面の絵を WebP で持ちたい。今の areka は、バルーンの面として名前が `{接頭辞}{数字}.png` の絵しか拾わないので、WebP の絵を置くには中身が WebP なのに名前を `.png` にするしかない（中身は署名で見分けるので動くが、名前が嘘になる）。そのうえ動かない WebP は Windows の読み手に任せているので、Windows に WebP の拡張機能が入っていない機械では読めず、「どの機械でも必ず出る」ことが要る絵には使えない。

これを、バルーンの面の絵を `balloons0.webp`・`balloonk0.webp` のような `.webp` の名前でも拾い、動かない WebP を Windows の拡張機能に頼らずに読むように変える。同じ面に `.png` と `.webp` の両方が在るときの勝ち負けを決めてテストで固定し、名前から絵のファイルを探す決まりを 1 か所にまとめて、印の絵（`balloon-markers` が広げる）も同じ決まりで `.webp` を拾えるようにする。区分 A（開発者「画像ファイルなどは現代的なフォーマットにする」）。

## Introduction

この spec は、バルーンの面の絵の名前に `.webp` を受け付け、動かない WebP を Windows の WebP の拡張機能の有無に関わらず読めるようにする、エンジンの側の小さな前提である。絵の中身の見分け（署名）・動く絵の再生・バルーンの設定の読み方は今のまま変えない。`.png` の名前だけのバルーン（今のリポジトリ内の検体の全部）の見え方は 1 画素も変えない。

用語:
- **面の系列の連鎖**: スコープの番号から決まる、面の絵を探す接頭辞の順（スコープ 0 は `balloonp0def` → `balloons`、スコープ 1 は `balloonp1def` → `balloonk` → `balloonp0def` → `balloons`、スコープ n（n≧2）は `balloonp{n}def` → `balloonk` → `balloonp0def` → `balloons`）。今の決まりのまま変えない。
- **動かない WebP**: 中身が WebP で、動く WebP の見分け（`VP8X` の動きの旗が立ち、コマが 2 枚以上）に当たらないもの。
- **印の族**: スクロールの矢印（`arrow*`）・クリック待ち（`clickwait*`）・行の中の印（`marker*`）。今の areka が絵を読んでいるのは矢印（バルーンのフォルダとシェルのフォルダの箱の 2 か所）と行の中の印だけで、クリック待ちは名前の表を持つが絵はまだ読んでいない。オンライン（`online*`）・SSTP（`sstp*`）の印は今は読んでいない。

## Boundary Context

- **In scope**:
  - バルーンの面の絵の名前に `.webp` を受け付けること（面の系列の連鎖・面ごとの設定ファイルの決まりは今のまま）。
  - 同じ接頭辞・同じ面の番号に `.png` と `.webp` が在るときの勝ち負けの決まりと、そのテスト。
  - 名前から絵のファイルを探す決まりを 1 か所にまとめ、受け付ける拡張子を呼び手（バルーンの面・印・シェルの面）ごとに分けること。
  - 印の族（矢印・行の中の印。名前の表だけを持つクリック待ちも同じ決まり）の名前に `.webp` を受け付けること【仮定・未決 6】。
  - 動かない WebP を、Windows の WebP の拡張機能の有無に関わらず読むこと（バルーン・印・シェルのどの絵にも同じに効く）。
  - `.webp` の名前の面（動かない・動く）の検体とテスト。
  - 利用者向けの説明書（`dist/README.txt`）・互換の記録（`doc/COMPAT_ARCHITECTURE.md` §8）・網羅台帳の備考への短い追記。
- **Out of scope**:
  - オンライン・SSTP の印の絵を読むこと・出すこと、印を動かすこと（`balloon-markers` が持つ）。
  - シェルの面の絵の名前 `surface{数字}.webp` を面として拾うこと【仮定・未決 4】。
  - 動く GIF・AVIF・JPEG XL・`.apng` の拡張子・`.pna` の受け付け【仮定・未決 2】。
  - バルーンの descript の鍵を足すこと（descript の読み手は触らない）。
  - 既定バルーンの絵そのもの（`default-balloon-selfmade` で着地済み）。
  - 合成と文字の層・動く絵の上限（コマ数・画素数）の変更。
- **Adjacent expectations**:
  - `balloon-markers` は、この spec がまとめた「名前から絵のファイルを探す」決まりを通るだけで、オンラインの印（既定バルーンの `online0.webp` を含む）の `.webp` の名前を拾えることを期待する。この spec はオンラインの印を読まない。
  - `balloon-canon-residue`（面の偶奇・`balloon.defaultsurface`）は、この spec の後に同じ面の系列の解決の上へ乗る。この spec は面の偶奇の選び方を変えない。
  - 新しい依存のクレートは足さない（WebP の読み手はすでに依存に在る）。
  - 並走の約束（ウェーブ C31）: 拡張子の決まりは呼び手ごとに受け付ける拡張子を渡す形で直す。`element-clipping-option` が持つ描画とアトラスの表のファイル（emo-present の `draw_nodes.rs`・`gpu_atlas.rs`、emo-atlas の `lib.rs`・`table.rs`）には触らない。`doc/COMPAT_ARCHITECTURE.md` §8 と網羅台帳は、他の spec と別々の行だけを足す。

## Requirements

### Requirement 1: バルーンの面の絵を `.webp` の名前で拾う
**Objective:** As a バルーンの作者, I want 面の絵を `balloons0.webp` のような `.webp` の名前で置いて `.png` の名前の絵と同じに出したい, so that 中身と名前の合った WebP の絵でバルーンを作れる

#### Acceptance Criteria
1. When バルーンのフォルダに、面の系列の連鎖に載る接頭辞の `{接頭辞}{数字}.webp` の名前の絵が在る, the areka shall その絵を、同じ接頭辞・同じ数字の `.png` の名前の絵と同じ面の番号・同じ連鎖の順で面の絵として採る。
2. The areka shall 拡張子 `.webp` を `.png` と同じく英字の大小を区別せずに判定する（`BALLOONS0.WEBP` は面 0 の絵）。
3. The areka shall `.webp` の名前にも、`.png` の名前と同じ名前の決まり（接頭辞の完全一致・英字の大小を区別しない・数字の部分が空でなく全部 ASCII の数字・32 ビットの符号なし整数に収まらない数字は面と認めない）を当てる。
4. When `.webp` の名前の絵を面として採った, the areka shall その面の設定ファイルを、`.png` の名前の面と同じ `{採った接頭辞}{面の番号}s.txt` から読む。
5. When 面 0 の絵が連鎖のどの接頭辞でも `.webp` の名前でしか無い, the areka shall 面 0 が在るものとしてバルーンを読み込む（面 0 が見つからないときの失敗にしない）。
6. When `.webp` の名前の面の絵の中身が動く WebP, the areka shall その面を `.png` の名前の動く絵と同じに動かす（コマ・待ち時間・繰り返し回数・動く絵の上限の決まりは今のまま）。
7. If バルーンの面の絵の名前の拡張子が `.png`・`.webp` のどちらでもない（`.apng`・`.gif`・`.avif`・`.jxl`・`.pna` など）, then the areka shall その名前の絵を面の絵として採らない【仮定・未決 2】。
8. The areka shall 絵の形式を今までどおり中身の署名で見分け、拡張子で読み手を選ばない（`.webp` の名前で中身が PNG の絵も、`.png` の名前で中身が WebP の絵も、中身のとおりに読む）。

### Requirement 2: 同じ面に `.png` と `.webp` が在るときの決まり
**Objective:** As a SSP と areka の両方で使うバルーンの作者, I want 同じ面に `.png` と `.webp` を両方置いたときに、どちらが出るかが決まっていてほしい, so that SSP と同じ絵が areka でも出ることを当てにできる

#### Acceptance Criteria
1. When 同じ接頭辞・同じ面の番号に `.png` の名前の絵と `.webp` の名前の絵の両方が在る, the areka shall `.png` の名前の絵を採る【仮定・未決 1】。
2. The areka shall 1 の答えを、ファイル名の英字の大小とフォルダの走査の順に関わらず同じにする（`BALLOONS0.WEBP` と `balloons0.png` が並べば `balloons0.png` を採る）。
3. When 連鎖の前の接頭辞に `.webp` の名前の絵だけが在り、連鎖の後の接頭辞に同じ面の番号の `.png` の名前の絵が在る, the areka shall 拡張子より連鎖の順を先に見て、前の接頭辞の `.webp` の名前の絵を採る（スコープ 1 で `balloonk0.webp` と `balloons0.png` が在れば `balloonk0.webp`）。
4. When 同じ接頭辞・同じ面の番号・同じ拡張子に英字の大小だけが違う名前が並ぶ, the areka shall 今までどおりファイル名の辞書順で最小の名前を採る。
5. The areka shall 1〜4 の決まりを、ファイルの読み書きに依らない決定論のテストで固定する。

### Requirement 3: 名前から絵のファイルを探す決まりの一本化と、呼び手ごとの拡張子
**Objective:** As a areka の開発者, I want 名前から絵のファイルを探す決まりを 1 か所にまとめ、受け付ける拡張子を呼び手ごとに分けたい, so that バルーンの面と印だけが `.webp` を拾い、シェルの面の名前は変わらず、後の `balloon-markers` も同じ 1 か所を通るだけで `.webp` を拾える

#### Acceptance Criteria
1. The areka shall バルーンの面・印の族・シェルの面の名前の判定に、同じ 1 つの名前の決まり（接頭辞の完全一致・英字の大小を区別しない・数字の部分の検査）を使い、受け付ける拡張子の並びだけを呼び手ごとに分ける。
2. While シェルのフォルダに `surface{数字}.webp` の名前の絵が在る, the areka shall その絵をシェルの面の絵（`surfaces.txt` に element定義が無い面の絵）として採らず、今までどおり `surface{数字}.png` の名前の絵だけを採る【仮定・未決 4】。
3. Where 印の族（矢印・行の中の印。名前の表だけを持つクリック待ちも同じ決まりを使う）の絵を探す, the areka shall `.png` に加えて `.webp` の名前の絵も拾い、バルーンの面と同じく、同じ候補の名前・同じ番号に両方在れば `.png` を採る【仮定・未決 6】。
4. Where 印の族の絵を descript の名前の鍵（`arrow.filename`・`marker.filename` など）で書かれた名前で探す, the areka shall 書かれた名前にも 3 と同じ拡張子の決まりを当てる【仮定・未決 6】。
5. When 印の族の絵の中身が動く WebP, the areka shall その印を今の印の読みと同じく 1 枚の動かない絵（動きの 1 枚目のコマ）として出す（印を動かすのは `balloon-markers`）【仮定・未決 6】。
6. The areka shall オンライン（`online*`）・SSTP（`sstp*`）の印の絵を、この spec では読まない。

### Requirement 4: 動かない WebP を Windows の WebP の拡張機能に頼らず読む
**Objective:** As a 既定バルーンを作る開発者, I want 動かない WebP の絵が、Windows に WebP の拡張機能が入っていない機械でも出てほしい, so that 「どの機械でも必ず出る」ことが要る絵に WebP を使える

#### Acceptance Criteria
1. When 絵の中身が動かない WebP, the areka shall Windows の WebP の拡張機能の有無に関わらずその絵を読む。
2. The areka shall 1 を、バルーンの面・印の族・シェルの絵（element定義が名指す絵と、`.png` の名前で中身が WebP の絵を含む）のどれにも同じに当てる【仮定・未決 3】。
3. When 透明度を持つ可逆圧縮の動かない WebP を読んだ, the areka shall 同じ画素を持つ α 付きの PNG を読んだときと同じ色と α にする（乗算済みの読みと、色に α を掛けない読みのどちらでも）。
4. When 透明度の旗を持たない動かない WebP を読んだ, the areka shall その絵を透明度を持たない PNG と同じ決まり（`use_self_alpha` と、左上の色を抜く抜き色の決まり）で扱う【仮定・未決 3】。
5. If 動かない WebP の中身が壊れていて読めない, then the areka shall 絵の場所と理由を記録に残し、今の読めない PNG と同じ扱い（バルーンの面ならバルーンの読み込みの失敗、シェルの絵ならその絵だけ、印ならその印だけ）にし、ゴーストを止めない。Windows の WebP の読み手へは回さない【仮定・未決 7】。
6. When シェルの element定義が `.webp` の名前の絵を名指す, the areka shall その絵を読んで描く（今の element定義の名前の扱いのまま）【仮定・未決 4】。

### Requirement 5: 今の見え方を変えない
**Objective:** As a 今のバルーンとシェルの利用者, I want この変更で今の絵の出方が変わらないでほしい, so that `.png` で作られた既存のバルーンとシェルが前の版と同じに出る

#### Acceptance Criteria
1. While バルーンが `.png` の名前の面の絵だけを持つ, the areka shall 採る面・面ごとの設定・見え方を前の版と 1 画素も変えない（リポジトリ内のバルーンの検体の全部で確かめる。中身が透明度の旗を持たない動かない WebP の絵だけは要件 4.4 に従う）。
2. While 印の族の絵が `.png` の名前だけで在る, the areka shall 採る印の絵と見え方を前の版と変えない。
3. While 絵の中身が PNG・APNG・GIF のどれか, the areka shall その絵の読み方と見え方を前の版のまま変えない。
4. The areka shall 動く GIF を動かさない決まり・`.pna` を表示に使わない決まり・動く絵の上限（コマの枚数・画素の数）を変えない。

### Requirement 6: 検体とテスト
**Objective:** As a areka の開発者, I want `.webp` の名前の面と動かない WebP の読みを、本物の読み手で通すテストで確かめたい, so that 既定バルーンや後続の spec が `.webp` の名前を当てにできる

#### Acceptance Criteria
1. The areka shall `.webp` の名前の動かない面（透明度あり）と `.webp` の名前の動く面を持つバルーンの検体を持ち、本物の読み手で読み込んで面として出ることを、Windows の WebP の拡張機能の有無に依らずに通るテストで確かめる。
2. The areka shall 同じ面に `.png` と `.webp` の両方を持つ名前の並びで、`.png` が採られることをテストで固定する。
3. The areka shall シェルのフォルダの `surface{数字}.webp` の名前の絵が、シェルの面の絵として採られないことをテストで固定する。
4. The areka shall 印の族の `.webp` の名前の絵が拾われ、`.png` と両方在れば `.png` が採られることをテストで固定する【仮定・未決 6】。
5. The areka shall 透明度を持つ可逆の動かない WebP と、同じ画素の α 付き PNG を読んだ答えが一致することをテストで固定する。
6. The areka shall 透明度の旗を持たない動かない WebP の抜き色の扱いをテストで固定する【仮定・未決 3】。

### Requirement 7: 利用者への説明と互換の記録
**Objective:** As a バルーンの作者と areka の保守者, I want `.webp` の名前の受け付けと SSP との違いが書かれていてほしい, so that SSP で出ないバルーンを作ってしまうことに作る前に気づける

#### Acceptance Criteria
1. The areka shall 利用者向けの説明書（`dist/README.txt`）に、バルーンの面の絵を `.webp` の名前でも置けること・同じ面に `.png` と両方在れば `.png` を採ること・`.webp` の名前の絵だけのバルーンは SSP では出ないことを短く（1 行を目安に）書く【仮定・未決 5】。
2. The areka shall 互換の記録（`doc/COMPAT_ARCHITECTURE.md` §8 の沈黙ルール対応表）に、`.webp` の名前の受け付けと `.png` が先の決まりを areka の拡張として、他の spec の行を書き換えない新しい 1 行で書く【仮定・未決 5】。
3. The areka shall 網羅台帳のバルーンの面の絵にあたる項の備考に、`.webp` の名前の受け付けが areka の拡張であることを、他の spec の行を書き換えずに書く。
4. Where 透明度の旗を持たない動かない WebP の見え方が前の版から変わる, the areka shall その変化を説明書の「前の版から変わる所」と互換の記録に書く【仮定・未決 3】。

## 要件討議へ渡す仮定（未決）

各項は brief の推奨案（または brief から最も筋の通る案）で下書きした。要件討議で決める。

1. **`.png` と `.webp` の勝ち負け**（議題 1）: `.png` を先に採る（SSP と両方で使えるバルーンが SSP と同じ絵で出る）。連鎖の順は拡張子より先。→ 要件 2.1〜2.3。
2. **拡張子は `.png`・`.webp` の 2 つで止める**（議題 2）: `.apng`・AVIF・JPEG XL・`.gif` は足さない（動く絵は APNG と WebP の 2 形式だけ、の裁定の範囲）。→ 要件 1.7。
3. **動かない WebP を新しい読み手で読む範囲と透明度の扱い**（議題 3）: バルーンだけでなくシェル・印を含む全部の動かない WebP に効かせる。透明度の有無は動く WebP と同じく WebP の透明度の旗で決め、旗の無い動かない WebP は透明度を持たない PNG と同じく抜き色の決まりに乗る（今の Windows の読み手は旗の無い WebP も「透明度あり」として返すので、旗の無い動かない WebP を使うシェルは見え方が変わり得る＝動く WebP の時と同じ変化）。→ 要件 4.2・4.4・6.6・7.4。
4. **シェルの絵の名前は範囲外**（議題 4）: `surface{数字}.webp` は拾わない。element定義は名前を拡張子つきでそのまま使うので、今でも `.webp` を名指せる（パーサーは名前を加工しない＝確かめ済み）。描けることをテストで固定し、足りない所が見つかれば記録して要望が出てから起票する。→ 要件 3.2・4.6・6.3。
5. **SSP で出ないことの伝え方**（議題 5）: 説明書と互換の記録に 1 行ずつ。→ 要件 7.1・7.2。
6. **印の族の `.webp` をこの spec で受けるか**: 今の areka が読む印の族（矢印・クリック待ち・行の中の印）は、名前の決まりを共有するので、この spec で `.webp` も受ける（`.png` が先・動く WebP は 1 枚目のコマの動かない絵）。オンライン・SSTP の印（既定バルーンの `online0.webp` を含む）と印を動かすことは `balloon-markers` に残す。別案: 印は `.png` のまま据え置き、`balloon-markers` が拡張子を足す（この spec は呼び手ごとに拡張子を渡す形だけを作る）。→ 要件 3.3〜3.5・6.4。
7. **読めない動かない WebP の扱い**: Windows の読み手へ落とさず（brief「WIC に回さない」）、場所と理由を記録してその絵だけを読めない絵にする。別案: 動く絵の「残る場合」と同じく Windows の読み手へ落とす。→ 要件 4.5。
