# Requirements Document

## Project Description (Input)

- **だれが困っているか**: areka の利用者と、ゴースト・シェル・バルーンの作者。
- **今の状況**:
  - バルーンの絵は、偶数の面が左向き、奇数の面が右向きの 2 枚で 1 組になっている。areka は組を見ず、台本が書いた番号の絵をそのまま出す（書かなければ面 0）。右に出したバルーンも左向きの絵になり、しっぽがキャラクターと反対を向く。どっとさくらのメニューは台本が `\b[1]` を書くので、左に出したバルーンが右向きの絵になる。
  - descript.txt の `balloon.defaultsurface` で最初の面を決めても、areka は読まない。
- **何を変えるか**: 組のうち、バルーンを出した側に合う方の絵を選ぶ。`balloon.defaultsurface` の 4 つの鍵を読む。面を何枚も持つ実物のバルーンでテストする。

出どころは `brief.md`。最後の節「2026-12-23 棚卸60の再測定」が、前の節を上書きする。残っている項目は 2（左右の面の選び）・3（`balloon.defaultsurface`）・5（`balloonc*` の相方側）・6（多面の検体）の 4 つ。優先度の区分は項目 2 が B（実機で見える崩れ）、ほかは C。

## Introduction

### 正典（ukadoc）が書くこと

| 所 | 原文 |
|---|---|
| [バルーンのファイル構成](https://ukatech.shillest.net/ukadoc-spec/manual_balloon.html) | 「偶数番のIDは左向きのバルーン、奇数番のIDは右向きのバルーンとして、二つセットになる。」 |
| 同上（`balloonk*.png`） | 「このファイルは省略可。省略時は本体側の対応するIDのものが使われる。」 |
| [`\b[ID番号]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#b-ID) | 「奇数はキャラクターの右側に表示するためのバルーンのために予約されているため、使えるIDは0または偶数のみ。」 |
| [`\![set,balloonalign,ID]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-set-balloonalign-ID) | 「none: 座標によってleftとrightが入れ替わる。シェルのドラッグ移動後、バルーンが見切れる場合、スイッチする。」 |
| [`balloon.defaultsurface`](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#balloon.defaultsurface) | 「バルーンのデフォルトのサーフェス番号。全てのキャラクターに共通で使われる。」「sakura.balloon.defaultsurface・kero.balloon.defaultsurface・char*.balloon.defaultsurfaceでキャラクターごとに指定した場合は、そちらが優先される(ゴースト側・シェル側のどちらで指定したものでも同じ)。」「ゴースト側のdescript.txtにも書ける。シェル側に書かれていればシェル側が優先され、書かれていなければゴースト側の値が使われる。」「既定値: 0」 |

正典は次の 4 つに黙っている。台本が奇数を書いたときの扱い、組の片方の絵が無いときの扱い、頭上・足元に出すときの面、`balloon.defaultsurface` が無い面を指したときの扱い。

### SSP で測ったこと（2026-11-01）

どっとさくらをダブルクリックすると、台本 `\b[1]\0\s[0]ん、どうする？…` が返る。SSP はバルーンをさくらの左に置き、偶数の面の絵（しっぽがさくらの方を向く）で描いた。ほかの場面は測っていない。

### 用語

- **面**: バルーンの絵の 1 枚。`balloons0.png` なら本体側の面 0。
- **組**: 偶数の面と、それより 1 大きい奇数の面の 2 枚（0 と 1、2 と 3）。
- **出す側**: 配置の設定で決まる、バルーンを出す所。左・右・頭上・足元のどれか。`balloon.alignment`・`windowposition.x`・`\![set,balloonalign]` で決まり、`none` のときは areka が左右を選ぶ。利用者がバルーンの窓を引いて動かしても、出す側は変わらない。バルーンの定義の `windowposition.x` が頭上・足元を指すかどうかは、組の偶数の面の設定で決め、組の 2 枚に同じ側を使う（偶数の面が無いときだけ、奇数の面の設定で決める）。
- **頼んだ面**: そのスコープで台本が最後に `\b[ID]`（0 以上の数）で書いた番号。その組が今のバルーンに 2 枚とも無いとき（要件 4.2）は、組を選ぶときに、出している面の番号を代わりに使う。
- **既定の面**: 台本がまだ面を頼んでいないスコープに使う番号。`balloon.defaultsurface` の値で、無ければ 0。

## Boundary Context

- **In scope**:
  - 全スコープの普通のバルーンで、組の中から出す側に合う面を選ぶこと。台本が奇数を書いたときも含む。
  - 出す側が変わったときの選び直し。
  - `balloon.defaultsurface`・`sakura.balloon.defaultsurface`・`kero.balloon.defaultsurface`・`char*.balloon.defaultsurface` の読み取り。ゴーストとシェルの両方の descript.txt から読む。
  - 面を何枚も持つ実物のバルーンでのテスト、`doc/COMPAT_ARCHITECTURE.md` §8 と網羅台帳の該当行の更新。
- **Out of scope**:
  - バルーンをどこに出すかの決まり。`none` でドラッグの後に左右を入れ替える動きも含む（areka は今、入れ替えない）。
  - `\b[名前]` で選ぶシェルの中の箱（面が無い）。
  - `balloonc*`（入力欄の絵）の相方側。使う機能が無く、正典にも相方側の名前が無い。
  - 多面の検体を新しい書庫として足すこと。既存の実物を使う。
  - `\f[disable]` の文字色を混ぜる背景色を、選んだ面に合わせること。今と同じく面 0 の色を使う。
  - 新しい台詞の頭で既定の面へ戻すこと。今は前の台詞の面が残り、この仕様では変えない。
  - `\b[ID1,--fallback=ID2]` の扱い。
  - ほかの仕様へ移した項目: 印の絵（`balloon-markers`）、`\x`（`talk-fast-forward`）、縦書きの字形・行末の禁則など（`emo-text-canon-residue`）。
- **Adjacent expectations**:
  - 配置の側は、スコープごとの出す側を答える。この仕様はその答えに従い、自分では位置から左右を判定しない。
  - 1 つの面をどのファイルから取るか（`balloonk1.png` が無ければ `balloons1.png` など）は、今の決まりのまま使う。
  - 絵・文字を書ける範囲などの定義・プロパティを同じ面にそろえる決まり（完了 `balloon-switch-missing-face`）を保つ。
  - 文書だけのウェーブなので、今回触るのは `.kiro/specs/balloon-canon-residue/` の中だけ。網羅台帳の `owner` と `owner_count` の登記は、実装を始めるときに行う。

## Requirements

### Requirement 1: 出す側に合う向きの面を選ぶ

**Objective:** As a areka の利用者, I want バルーンのしっぽがいつもキャラクターの方を向くこと, so that だれが話しているかを絵で見分けられる

#### Acceptance Criteria

1. While 出す側が左である, the areka shall 頼んだ面（無ければ既定の面）が属する組の偶数の面を、そのスコープのバルーンに出す。
2. While 出す側が右である, the areka shall 頼んだ面（無ければ既定の面）が属する組の奇数の面を、そのスコープのバルーンに出す。
3. While 出す側が頭上か足元である, the areka shall 頼んだ面（無ければ既定の面）が属する組の偶数の面を出す。
4. The areka shall 出す側と面の選びをスコープごとに別々に決め、あるスコープの側や `\b[ID]` でほかのスコープの面を変えない。
5. When スコープのバルーンが起動の後に初めて現れるとき, the areka shall 最初から出す側に合う面で見せ、反対の向きの面を一度も見せない。
6. When 起動の後から足したスコープ・ゴーストの切り替え・バルーンの切り替えでバルーンが用意されたとき, the areka shall 起動のときと同じ決まりで面を選ぶ。

### Requirement 2: 台本の `\b[ID]` の読み方

**Objective:** As a ゴーストの作者, I want 台本に組のどちらの番号を書いても、出す側に合う絵が出ること, so that 奇数を書いた古い台本も SSP と同じに見える

#### Acceptance Criteria

1. When 台本が 0 以上の数の `\b[ID]` か `\bID` を実行したとき, the areka shall その番号を組の指定として扱い、偶数でも奇数でも要件 1 で面を選ぶ。
2. When 出す側が左のスコープで台本が `\b[1]` を実行したとき, the areka shall 面 0 の絵を出す（どっとさくらのメニューが SSP と同じ向きになる）。
3. When 台本が、今出している面と同じ組の番号を `\b[ID]` で書いたとき, the areka shall 面を切り替えたものとして扱わず、面のアニメーションを初めからやり直さない。
4. When 台本が `\b[-1]` を実行したとき, the areka shall 今までと同じくバルーンを隠す。
5. When 台本が `\b[名前]` を実行したとき, the areka shall 今までと同じく文字の行き先だけを切り替え、普通のバルーンの面を変えない。
6. When MCP の `dump_balloon` がバルーンの絵を書き出すとき, the areka shall 台本が書いた番号の面ではなく、選んで出した面の絵を返す。

### Requirement 3: 出す側が変わったときの選び直し

**Objective:** As a ゴーストの作者, I want 台本やシェルでバルーンを反対の側へ移したら絵の向きも変わること, so that 移すたびに `\b[ID]` を書き直さなくてよい

#### Acceptance Criteria

1. When 出す側が変わったとき, the areka shall 頼んだ面（無ければ既定の面）の組から、新しい側に合う面を選び直して出す。
2. When 台本が `\![set,balloonalign,ID]` で出す側を変えたとき, the areka shall 要件 3.1 で選び直す。台詞の途中でも行い、表示済みの文字と台詞の進みを保つ。
3. When シェルの切り替えか読み直しで出す側が変わったとき, the areka shall 要件 3.1 で選び直す。
4. When 利用者がキャラクターかバルーンの窓をドラッグし、出す側が変わらないとき, the areka shall 面を変えない。
5. When 記憶した位置からバルーンを戻したとき, the areka shall 窓の実際の位置ではなく出す側で面を選ぶ。
6. While バルーンが隠れている, when 出す側が変わったとき, the areka shall バルーンを隠したままにし、次に現れるときに新しい側に合う面で見せる。
7. If 組の 2 枚で `windowposition.x` の頭上・足元の指定が違う場合, the areka shall 偶数の面の指定で出す側を決め（偶数の面が無ければ奇数の面の指定）、その側に合う面を選ぶ。選んだ面の指定で側を決め直さず、2 枚の間を行き来させない。

### Requirement 4: 組の片方か両方の絵が無いとき

**Objective:** As a 面を 1 枚しか持たないバルーンの利用者, I want 今までどおりバルーンが出ること, so that この変更で手持ちのバルーンが使えなくならない

#### Acceptance Criteria

1. If 出す側に合う面がそのスコープに無く、組のもう片方が在る場合, the areka shall もう片方の面を出す（面 0 だけの emo2 のバルーンは、右に出しても面 0 で出る）。
2. If 組の面が 2 枚とも無い `\b[ID]` を台本が実行した場合, the areka shall 今までと同じく出ている面を変えず、警告を残し、番号をバルーンの切り替えのために覚える。
3. When バルーンを切り替えたとき, the areka shall 頼んだ面の組、前に出していた面の組、既定の面の組、面 0 の順に調べ、最初に見つかった組から要件 1 と 4.1 で面を選ぶ。台本がまだ面を頼んでいないスコープでは、既定の面の組から調べる。
4. The areka shall 面の在る・無しを、そのスコープで使える面で判定する（`balloonk1.png` が無くても `balloons1.png` が在れば、相方側の面 1 は在る）。
5. When 台本の検査（MCP の `check_script` と実行時の検出）が `\b[ID]` を調べるとき, the areka shall 組の面が 2 枚とも無いときだけ「バルーンに無い面」と知らせる。

### Requirement 5: `balloon.defaultsurface` で最初の面を決める

**Objective:** As a ゴーストとシェルの作者, I want 台本に `\b[ID]` を書かなくても決めた大きさのバルーンが出ること, so that すべての台本の頭に同じ指定を書かなくてよい

#### Acceptance Criteria

1. The areka shall 既定の面を、次の順で最初に見つかった読める値にする: シェルのキャラクターごとの鍵、ゴーストのキャラクターごとの鍵、シェルの `balloon.defaultsurface`、ゴーストの `balloon.defaultsurface`、0。
2. The areka shall キャラクターごとの鍵を、本体側は `sakura.`（別名 `char0.`）、相方側は `kero.`（別名 `char1.`）、3 人目からは `char2.` 以降の番号で読み、別名と両方書かれていれば別名でない方を使う。
3. While 台本がそのスコープの面をまだ頼んでいない, the areka shall 既定の面の組から要件 1 と 4.1 で面を選ぶ（既定が 2 で右に出すなら面 3）。
4. When 台本が 0 以上の数の `\b[ID]` で面を頼んだとき, the areka shall 以後は既定の面より頼んだ面を優先する。
5. If 値が 0 以上の整数として読めない場合, the areka shall その鍵を書かれていないものとして扱い、鍵と値を入れた警告を、書かれたファイルごとに 1 件残す。
6. If 既定の面の組が 2 枚ともバルーンに無い場合, the areka shall 0 の組から面を選び、スコープと番号を入れた警告を 1 件残す。
7. When シェルを切り替えたか読み直したとき, the areka shall 既定の面を新しいシェルの値で決め直し、台本がまだ面を頼んでいないスコープの面を選び直す。

### Requirement 6: 選んだ面に、文字の範囲・位置・プロパティをそろえる

**Objective:** As a バルーンの作者, I want 右向きの絵のときは右向きの絵のための設定が効くこと, so that 文字がしっぽや枠に重ならない

#### Acceptance Criteria

1. When 面が選ばれたとき, the areka shall その面の設定ファイル（面 1 なら `balloons1s.txt`）を重ねた定義で、文字の範囲・書き始めの点・折り返しの位置・フォント・矢印の絵を決める。面に自分の設定ファイルが無ければ、面 0 の設定ファイルを借りず、descript.txt だけの定義を使う。
2. When 面が選ばれたとき, the areka shall 選んだ面の大きさと `windowposition` でバルーンの標準の位置を決める。組の 2 枚で大きさが違っても、バルーンの端は出す側の決まりどおりの位置に付く。台本が `\b[2]` などで別の組へ替えて大きさが変わったときも、台本が位置を決めていないスコープを含めて同じにする。
3. While 利用者がバルーンを標準の位置から動かしてある, when 組の中で面が変わったとき, the areka shall 今の面の切り替えと同じ決まりで、動かした位置を保つ。
4. The areka shall `currentghost.balloon.scope(ID)` の `num` と SHIORI の Status ヘッダの `balloon(…)` で、台本が書いた番号ではなく実際に選んだ面の番号を答え、ほかの値も同じ面から答える。

### Requirement 7: 選びの記録

**Objective:** As a areka の開発者とゴーストの作者, I want 台本と違う番号の絵が出た理由を記録で追えること, so that 作者の書き間違いと areka の不具合を見分けられる

#### Acceptance Criteria

1. When 出す面が、頼んだ面か既定の面と違う番号になったとき, the areka shall スコープ・元の番号・出す側・選んだ面を入れた記録を 1 件残す。
2. When 出す側が変わって出す面の番号が変わったとき, the areka shall スコープ・前の面・新しい面・新しい側を入れた記録を 1 件残す。要件 7.1 にも当たるときは、両方の内容を 1 件にまとめる。
3. The areka shall 組のもう片方で代えたこと（要件 4.1）を警告にせず、要件 7.1 の記録に理由として残す。
4. While 出す側・頼んだ面・既定の面のどれも変わらない, the areka shall 面の選びの記録を繰り返さない。

### Requirement 8: 実物のバルーンでのテストと文書

**Objective:** As a areka の開発者, I want 面を何枚も持つ実物のバルーンで決まりを固定すること, so that 面 0 しか無い検体では見つからない崩れを防げる

#### Acceptance Criteria

1. The areka の決定論のテスト shall 面 0〜3 と相方側の面 0・1 を持つ `areka-balloon` と `dot_sakura` の `bottle` を検体に使い、左・右の両方で、絵・定義・プロパティが同じ面になることを確かめる。（既存の検体を使い、新しい書庫は足さない）
2. The areka の決定論のテスト shall どっとさくらのメニューの台本の頭 `\b[1]\0\s[0]` を左に出すスコープで再生し、面 0 になることを確かめる。
3. The areka の決定論のテスト shall 偶数の面しか無いバルーンで、右に出しても絵が出ることを確かめる。検体は `emo2-kakukaku` と `claudia_vertical` にする。`claudia_vertical` は descript.txt が頭上を指定するので、台本の `\![set,balloonalign,right]` で右に出す。
4. The areka の決定論のテスト shall 組の 2 枚で大きさか `windowposition` が違う場合と、`balloon.defaultsurface` の優先順を、テストの中で作った小さな検体で確かめる。
5. When 実装が済んだとき, the 開発者 shall Windows の実機でどっとさくらのメニューを出し、しっぽがさくらの方を向くことを確かめる。
6. When 実装が済んだとき, the 開発者 shall `doc/COMPAT_ARCHITECTURE.md` §8 の `balloon.defaultsurface` の行（今は「非追従（未実装）」）を書き直し、正典が黙る点の決めと SSP で測ったことを足す。
7. When 実装を始めるとき, the 開発者 shall 頭上・足元に出すときの面（要件 1.3）と、右に出したときに `num` と Status の `balloon(…)` が答える番号（要件 6.4）を SSP で測り、決めと違えばその受入基準を直してから進む。
8. When 実装が済んだとき, the 開発者 shall 網羅台帳の `balloon.defaultsurface` の 4 行の状態を、実装した結果に合わせて直す。

## 決めたこと（2026-12-23 の要件の話し合い・開発者「推奨どおり承認」）

| # | 問い | 決め | 理由 | 該当 |
|---|---|---|---|---|
| 1 | ドラッグの後に面を選び直すか | 選び直さない。出す側が変わったときだけ選び直す | 出す側はドラッグで変わらない。面だけを変えると位置の決まりと食い違う。手で反対の側へ置くと、しっぽは外を向く | 3.1〜3.5 |
| 2 | 頭上・足元に出すときの面 | 偶数の面 | 台本に書ける番号は「0または偶数のみ」。頭上用の `claudia_vertical` は偶数の面しか持たない。SSP は測っていないので、実装の最初に測る | 1.3・8.7 |
| 3 | `num` と Status が答える番号 | 実際に出ている面 | ukadoc の `num` は「現在のバルーンのID。」。右に出すと `\b[0]` の後の `num` が 1 になり、0 や 2 と比べる台本に影響する。SSP は測っていないので、実装の最初に測る | 6.4・8.7 |
| 4 | 新しい台詞の頭で既定の面へ戻すか | 戻さない（今のまま） | 正典に書かれておらず、SSP も測っていない | Out of scope |
| 5 | 自分の設定ファイルが無い面の定義 | descript.txt だけを使う（今は面 0 の定義を借りている） | ukadoc は面ごとのファイルを descript.txt への上書きとし、1 つの面に 1 つと書く | 6.1 |
| 6 | 組の 2 枚で頭上・足元の指定が違うとき | 偶数の面の指定で決める | 側と絵が必ず合い、堂々巡りが起きない。奇数の面だけに書いた指定は効かない | 用語・3.7 |
| 7 | 大きさの違う面に替えたときの位置のずれ | `\b[2]` で今も起きる分を含めて直す | `balloon.defaultsurface,2` を読むと起動の直後から同じ崩れが出る | 6.2 |
| 8 | 範囲から外すもの | `balloonc*` の相方側・新しい検体・`\f[disable]` の背景色 | 使う機能が無い・既存の実物で足りる・地の色が左右で違うバルーンでしか差が出ない | Out of scope・8.1 |
