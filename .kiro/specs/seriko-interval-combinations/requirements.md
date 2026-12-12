# Requirements Document

## Project Description (Input)

- **困っている人**: シェルの作者（interval に `bind+always` のような `+` の組み合わせを書く人）と、網羅台帳で互換の残りを追う開発者。
- **今の状況**: 動く組み合わせは `bind+random,数値` だけで、ほかの組み合わせは何も動かない。残るのは既定の水準では見えない `debug!` の記録だけで、作者からは「書いたのに何も動かず、何も言われない」と見える。網羅台帳の `always` の行も、この穴のために「縮退・黙って壊れる」のままになっている。
- **変えたいこと**: `+` の組み合わせを正典どおりに動かす。動かさない組み合わせは、見える水準の記録を残す。

## Introduction

本書は、シェルの `animation*.interval`（旧書式の `*interval` を含む）に `+` で語をつないで書いたときの、読み方・動き・記録を定める。

### 正典（ukadoc）が決めていること

brief.md は「正典が組み合わせについて書くのは 1 文だけ」と書いているが、要件の段（2026-12-12）に ukadoc の文書 MCP で引き直すと、今の ukadoc には次の 2 つの節が在った。**本書はこの 2 節を正とし、brief.md の該当する記述を上書きする。**

- 「アニメーションインターバル」の節（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#introduction_animationinterval ）
- 「着せ替え（MAYUNA）」の節の「インターバルの組み合わせ指定におけるbind」（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#introduction_mayuna ）

| 正典が決めていること（要約） | 本書で当てる所 |
|---|---|
| 例として `bind+always`・`bind+runonce`・`bind+random,頻度`・`bind+periodic,間隔`・`bind+runonce+random,5` の 5 つを挙げ、それぞれの意味を書く | 要件 1・3・4・5 |
| `bind` につないで使うために作られた仕様で、`bind` を含まない組み合わせは動いているとしても注意が要る | 要件 1・5（想定 A2） |
| 数値は組み合わせでも末尾に書く。`random,5+bind` は誤りで、`bind+random,5` が正しい | 要件 1・2 |
| 数値を取る語どうしは組み合わせられない | 要件 2 |
| `bind` にほかの語をつなぐと、「待ちを無視して静止画として重なる」という着せ替えの性質は無くなり、待ちが効く | 要件 4・7 |
| 全部の pattern を描き終えた絵は、ベースサーフェスか着せ替えの状態が変わるまで残り続ける | 要件 4 |

正典が黙っているのは、語の順・`always` とほかの始める語の組み合わせ・3 語以上の範囲・外形・読めない書き方の扱いである。これらは本書で決め、areka の裁量として `doc/COMPAT_ARCHITECTURE.md` §8 に記録する。

### 今のコードの状態（要件の段で確かめたこと）

| 書き方 | 今の動き | 今の記録 |
|---|---|---|
| `bind` | 有効な間、全部の pattern を静止画として重ねる | なし |
| `bind+random,数値` | 有効な間だけ毎秒抽選して再生する。再生していない間は何も描かない。無効になったら再生を止めて絵を消す | 再生の記録（`info!`） |
| `random,数値`・`sometimes`・`rarely`・`always`・`runonce`・`periodic,数値`・`talk,数値`（単独） | 着せ替えに関係なく動く | 採ったときの記録ほか |
| `never`（単独） | 自分では始まらず、pattern定義の `start` などで呼ばれたときだけ再生する | なし |
| `bind+always`・`always+bind`・`bind+runonce`・`bind+periodic,数値`・`bind+talk,数値`・`bind+sometimes`・`bind+rarely`・`random+bind,数値`・`bind+runonce+random,数値` | 何も動かず、何も描かない | `debug!` 1 行（既定では見えない） |
| `random,5+bind` | 動かない | `warn!` 1 行（頻度が 0 という理由だけで、元の綴りは載らない） |
| `yen-e`・`starttalk`・`endtalk`（単独） | 動かない | `debug!` 1 行 |

リポジトリの検体で、`bind+random` のほかの `+` を使うものは `crates/areka-emo-compose/tests/fixtures/animated-playback/shell/surfaces.txt` の surface11（`bind+always`・動かない組み合わせの検体）の 1 か所だけである。

### 用語

- **着せ替えの語**: `bind`。
- **始める語**: `always`・`runonce`・`random,数値`・`sometimes`・`rarely`・`periodic,数値`・`talk,数値` の 7 つ。
- **数値を取る語**: `random`・`periodic`・`talk` の 3 つ。
- **組み合わせ**: interval の語の欄に `+` を含む書き方。
- **有効・無効**: その animation の番号の着せ替えが、そのスコープで着ている状態か、外した状態か。

### 想定（要件の討議で確かめる）

本文は次の想定で書いた。番号は文末の「未決の問い」と対応する。

- **A1**: `always` を含まない `bind` の組み合わせ（`bind+runonce`・`bind+periodic,数値`・`bind+talk,数値`・`bind+sometimes`・`bind+rarely`・`bind+runonce+random,数値` など）も、この spec で動かす。
- **A2**: `bind` を含まない組み合わせは、`runonce` と、繰り返し始める語 1 つをつないだものだけを、正典の `+` の定めどおりに動かす。
- **A3**: `runonce` でない始める語は、1 つの組み合わせに 1 つまでとする。`always` は `bind` とだけつなげる。
- **A4**: `never`・`yen-e`・`starttalk`・`endtalk` を含む組み合わせは、この spec では動かさず、見える水準の記録を残す。
- **A5**: `bind` を含み `always` を含まない組み合わせの外形は、今の `bind+random` と同じ数え方（番号の最も小さい pattern 1 つ）にする。
- **A6**: `bind` を含む組み合わせの 2 つ目からの pattern の `base` は、今の `bind+random` と同じく `overlay` と読み替える。

## Boundary Context

- **In scope**:
  - `+` の組み合わせの読み方（語の順・数値の位置・組める範囲）。
  - `bind` と始める語の組み合わせの動き（着せ替えの有効・無効の切り替え、サーフェスの切り替え、一番上のサーフェスと部品）。
  - `runonce` と、繰り返し始める語の組み合わせ。
  - 動かさない組み合わせの、見える水準の記録。
  - 組み合わせの animation の、再生していない間の絵と外形。
  - 決定論のテスト・実機の確かめ・網羅台帳の行・`doc/COMPAT_ARCHITECTURE.md` §8。
- **Out of scope**（今までどおり変えない）:
  - 単独の語の動きと記録（`bind`・`random`・`sometimes`・`rarely`・`always`・`runonce`・`periodic`・`talk`・`never`・`yen-e`・`starttalk`・`endtalk`）。
  - 語を足すこと。`yen-e` と台本の `\i[ID]` は `seriko-script-triggers`、マウスが乗ったときの語は `shell-hover-animation` が持つ。
  - 始める語の時刻の決まり（抽選の間隔・周期の数え方・文字の数え方・繰り返しの計算）。
  - 外形の求め方そのもの。この spec は、組み合わせの animation をどの決まりで数えるかだけを決める。
  - `animation*.option` の `+`（`seriko-animation-options`）。
  - 右クリックメニューの着せ替えの項目・`descript.txt` の着せ替えの設定・台本の `\![bind,…]` の受け付け方。
- **Adjacent expectations**:
  - `shell-hover-animation` は、「乗るたびに 1 回だけ」の書き分けに本書の `+` のつなぎ方を使う。本書の読み方（語は `+` でつなぎ、値は組み合わせの末尾に 1 つだけ書く・語の順は問わない）は、後の spec が新しい語を足しても（例: `hover+runonce,当たり判定の名前`）変えずに使える形にする。この spec では、その新しい語は知らない語として扱う（要件 2）。
  - `seriko-script-triggers` が `yen-e` を動かすようになったら、`yen-e` を含む組み合わせを動かすかはその spec が決める。
  - 完了 spec `seriko-trigger-lottery-gaps`・`areka-P0-seriko-trigger-intervals`・`areka-P0-animated-image-playback`・`seriko-pattern-calls` が決めた、後始末・起点・繰り返し・呼び出しの決まりの上に乗る。本書に書いていない細部は、始める語を単独で書いたときの決まりに従う。
  - 同じウェーブの `balloon-switch-missing-face` が seriko の受け口と状態の持ち場（`actor.rs`・`state.rs`・`actor_shell_arm.rs`・場合により `lib.rs`）を触るので、この spec はそこに手を入れない。
  - 元の綴りを記録に載せる（要件 2）には、`surfaces.txt` を読むクレート（`areka-parsers`）が数値の欄を捨てている所を直す必要が在る。ロードマップのウェーブの表には無いが、同じウェーブのほかの spec はどれもこのクレートを触らない。

## Requirements

### 要件 1: 組み合わせの読み方

**Objective:** As a シェルの作者, I want ukadoc に書いてあるとおりの書き方で interval の語を組み合わせられること, so that SSP 向けに書いたシェルが書き直さずに動く。

#### Acceptance Criteria

1. When interval の語の欄に `+` が在るとき, the areka shall その欄を `+` で語に分け、次の表に当たるものを動く組み合わせとして読む。

   | 組み合わせ | 例 |
   |---|---|
   | `bind` ＋ 始める語 1 つ | `bind+always`・`bind+runonce`・`bind+random,5`・`bind+sometimes`・`bind+rarely`・`bind+periodic,10`・`bind+talk,3` |
   | `bind` ＋ `runonce` ＋ 繰り返し始める語（`random`・`sometimes`・`rarely`・`periodic`・`talk`）1 つ | `bind+runonce+random,5`・`bind+runonce+periodic,10` |
   | `runonce` ＋ 繰り返し始める語 1 つ（想定 A2） | `runonce+random,5`・`runonce+talk,3` |

2. The areka shall 語の順を問わない（`always+bind` は `bind+always` と同じ、`random+bind,5` は `bind+random,5` と同じ動きになる）。
3. When 組み合わせに数値を取る語が 1 つ在るとき, the areka shall 組み合わせの直後のカンマの次の欄を、語の並びに関係なくその語の数値として読む。
4. When 組み合わせに数値を取る語が 1 つも無いとき, the areka shall その後ろに書かれた欄を読まず、動きも記録も変えない（単独の `runonce` と同じ）。
5. The areka shall 語を小文字の完全一致で見分ける（単独の語と同じ）。
6. The areka shall `bind+sometimes` を `bind+random,2`、`bind+rarely` を `bind+random,4` と同じ確率で抽選する（単独の `sometimes`・`rarely` の読み替えと同じ）。
7. The areka shall 同じ組み合わせを、`surface*`ブレス・`surface.append*`ブレス・旧書式の `*interval` のどこに書いても同じに読む。

### 要件 2: 動かさない組み合わせを黙って捨てない

**Objective:** As a シェルの作者, I want 動かない組み合わせを書いたときに理由が記録に出ること, so that 書き間違いに自分で気付ける。

#### Acceptance Criteria

1. If 組み合わせが要件 1.1 の表に当たらないなら, then the areka shall その animation を動かさず、サーフェスの番号・animation の番号・元の綴り（数値の欄を含む）・動かさない理由を載せた `warn!` を出す。当たらないのは次の場合である。
   - 数値を取る語が 2 つ以上在る（例: `bind+random+periodic,5`）。
   - `runonce` でない始める語が 2 つ以上在る（例: `bind+sometimes+rarely`・`bind+sometimes+talk,3`）（想定 A3）。
   - `always` に `bind` のほかの語をつないだ（例: `always+runonce`・`bind+always+random,5`）（想定 A3）。
   - `never`・`yen-e`・`starttalk`・`endtalk`、または知らない語を含む（例: `bind+never`・`bind+hoge`・`Bind+always`）（想定 A4）。
   - 空の語を含む（例: `bind+`・`+always`・`bind++always`）。
   - 同じ語を 2 度書いた（例: `bind+bind`・`bind+always+always`）。
2. If 数値を取る語を含む組み合わせの数値が、無い・0・数字でないのどれかなら, then the areka shall その animation を動かさず、2.1 と同じ項目を載せた `warn!` を出す（例: `bind+periodic`・`bind+talk,0`・`bind+random,0`・`bind+random,abc`）。
3. If 数値の欄に `+` と語が続くなら（正典が誤りの例に挙げる `random,5+bind` の形）, then the areka shall その animation を動かさず、2.1 と同じ項目を載せた `warn!` を出す。
4. If 組み合わせの animation に pattern定義が 1 つも無い、または `bind+always` の待ち時間の合計が 0 なら, then the areka shall 単独の語と同じ理由の `warn!` を出し、単独の語と同じ絵にする（合計 0 の `bind+always` は、有効な間だけ 1 周分を評価した絵を出したまま動かさない）。
5. The areka shall 2.1〜2.4 の `warn!` を、シェルの読み込み 1 回につき、サーフェスと animation の組ごとに 1 回だけ出す（再生の間に繰り返し出す記録は 0 件）。
6. The areka shall 2.1〜2.3 で動かさないと決めた animation の絵を、着せ替えの有効・無効に関係なく描かない（外形の数え方も今のまま変えない）。
7. The areka shall `+` を含まない語だけの interval の記録を変えない（`yen-e` などの単独の語は今までどおり `debug!` 1 行）。

### 要件 3: `bind+always` — 有効な間だけ繰り返す

**Objective:** As a シェルの作者, I want 着せ替えが有効な間だけ繰り返すアニメーションを書けること, so that 着せ替えの小物を動かし続けられる。

#### Acceptance Criteria

1. While 着せ替えが有効で、その animation を持つサーフェスが見えている間, the areka shall `bind+always` の animation を、単独の `always` と同じ進み方（コマの順・待ち・途中の `-1`・周の頭への戻り）で繰り返す。
2. While 着せ替えが無効の間, the areka shall その animation の絵を、最初のコマ（待ち 0 で始まる絵）を含めて 1 枚も描かない。
3. When サーフェスが見えている間に着せ替えが無効から有効になったとき, the areka shall 有効になった時刻を開始の時刻として、最初のコマから繰り返しを始める。
4. When 再生の間に着せ替えが無効になったとき, the areka shall その animation の再生を止め、絵を消す。
5. When 着せ替えが有効なままサーフェスが切り替わったとき, the areka shall 単独の `always` と同じに扱う（一番上のサーフェスでは新しいサーフェスの最初のコマから始め、見え続けている部品では巻き戻さない）。
6. When pattern定義の `stop` で止めた `bind+always` の着せ替えを無効にしてからもう一度有効にしたとき, the areka shall 最初のコマから繰り返しを始める。

### 要件 4: `bind` と、`runonce`・`random`・`sometimes`・`rarely`・`periodic`・`talk` の組み合わせ（想定 A1）

**Objective:** As a シェルの作者, I want 着せ替えが有効な間だけ、1 回・抽選・周期・口パクのアニメーションを動かせること, so that 着せ替えに合わせた動きを ukadoc の例のとおりに書ける。

#### Acceptance Criteria

1. When `bind+runonce` の着せ替えが有効な状態でその animation を持つサーフェスに切り替わったとき, またはそのサーフェスが見えている間に着せ替えが無効から有効になったとき, the areka shall その時刻を開始の時刻として 1 回だけ再生する。
2. When 既に有効な着せ替えを、台本がもう一度有効にしたとき, the areka shall 組み合わせの animation を始め直さない（始め直しは 0 回）。
3. While 着せ替えが有効な間, the areka shall `bind+random,数値`・`bind+sometimes`・`bind+rarely` を、単独の抽選の語と同じ間隔と確率で抽選し、再生中は抽選しない。
4. While 着せ替えが有効な間, the areka shall `bind+periodic,数値` を、サーフェスが見え始めた時刻と着せ替えが有効になった時刻の遅い方から数えて、数値の秒ごとに再生する。
5. While 着せ替えが有効な間, the areka shall `bind+talk,数値` を、サーフェスが見え始めた時刻と着せ替えが有効になった時刻の遅い方より後に現れた文字だけを数えて、数値の文字ごとに再生する（部品では、単独の `talk` の部品と同じく、一番上のサーフェスが見え始めた時刻を使う）。
6. While 着せ替えが無効の間, the areka shall `bind` を含む組み合わせの animation を、始める語によっては 1 回も始めず（pattern定義の `start` などで呼ばれたときは要件 7.5）、抽選の乱数を引かず、無効の間に過ぎた周期や文字の分を有効になった後にまとめて再生しない。
7. When 再生の間に着せ替えが無効になったとき, the areka shall その animation の再生を止め、絵を消す。
8. When 最後の pattern が `-1` でない `bind` の組み合わせの再生が終わったとき, the areka shall 最後のコマの絵を、サーフェスの切り替え・その animation 自身の着せ替えの無効・次の再生のどれかまで残す（ほかの番号の着せ替えが変わっても消さない）。
9. The areka shall `bind` を含む組み合わせの pattern定義の待ちを、始める語を単独で書いたときと同じに効かせる（純 `bind` のように全部の pattern を一度に重ねない）。

### 要件 5: `runonce` と繰り返し始める語の組み合わせ

**Objective:** As a シェルの作者, I want 「見えたときに 1 回、その後はときどき」の動きを 1 つの animation で書けること, so that 同じ絵の animation を 2 つ書かずに済む。

#### Acceptance Criteria

1. When `bind+runonce+random,数値` の着せ替えが有効な状態でサーフェスに切り替わったとき, または着せ替えが無効から有効になったとき, the areka shall 1 回再生し、その後は毎秒、数値分の 1 の確率で再生する。
2. When `bind+runonce` に `sometimes`・`rarely`・`periodic,数値`・`talk,数値` のどれかをつないだとき, the areka shall 5.1 と同じく最初に 1 回再生し、その後は要件 4 のそれぞれの決まりで再生する。
3. While 最初の 1 回か、その後の回の再生中, the areka shall 同じ animation のもう一方の語による始まりを見送り、後からまとめて再生しない（単独の語の「再生中は見送る」と同じ）。
4. When `runonce` と繰り返し始める語を持つ部品が見えなくなった後にもう一度見えたとき, the areka shall 単独の `runonce` の部品と同じく、見えた時刻から 1 回再生し、その後はつないだ語の決まりで再生する。
5. When `runonce+random,数値` のように `bind` を含まない組み合わせが在るとき, the areka shall 着せ替えの状態に関係なく、サーフェスに切り替わったときに 1 回、その後はつないだ語の決まりで再生する（想定 A2）。

### 要件 6: 時刻と、一番上のサーフェス・部品の扱い

**Objective:** As a シェルの作者, I want 組み合わせの animation を一番上のサーフェスに書いても部品のサーフェスに書いても同じに動くこと, so that 部品に分けたシェルでも着せ替えの動きを使える。

#### Acceptance Criteria

1. The areka shall 要件 3〜5 の決まりを、一番上のサーフェスの animation にも、部品（element定義の子・pattern定義の先のサーフェス）の animation にも同じに当てる。
2. When 着せ替えが有効になって組み合わせの再生が始まるとき, the areka shall 着せ替えが有効になった時刻を開始の時刻とし、有効になった絵を出すのと同じ表示の更新で最初のコマを出す（更新を 1 回遅らせない。画面の更新が遅れたときは過ぎた時間の分だけ進んだコマを出す）。
3. When 1 つの台本の命令で着せ替えの組が入れ替わり、片方が無効に、もう片方が有効になったとき, the areka shall 同じ表示の更新で、無効になった方の絵を消し、有効になった方の再生を始める。
4. When シェルの既定で有効な着せ替えが在る状態でゴーストが起動したとき, the areka shall 最初に見えた時刻から、組み合わせの animation を有効な着せ替えとして動かす。
5. While スコープごとに着せ替えの状態が違う間, the areka shall 組み合わせの animation をそのスコープの状態だけで動かす（ほかのスコープへの影響は 0）。
6. When 部品が見えていない間、または表示の更新と更新の間に、着せ替えが無効にされてから有効に戻されたとき, the areka shall 一番上のサーフェスと同じく、組み合わせの animation を有効に戻った時刻から始め直す（`bind+random` の部品の今の動きは要件 8.1 のとおり変えない）。
7. If バルーンのサーフェスに `bind` を含む組み合わせが書かれているなら, then the areka shall その animation を動かさず描かず、バルーンのサーフェスは着せ替えを持たないことを理由に載せた `warn!` を、バルーンの読み込み 1 回につき、スコープ・サーフェス・animation の組ごとに 1 回出す（`bind+random,数値` の今の動きと記録は変えない）。

### 要件 7: 再生していない間の絵・外形・着せ替えの仕組みとの関係

**Objective:** As a シェルの作者, I want 組み合わせの animation が余計な絵を残さず、窓の大きさが着せ替えの切り替えで変わらないこと, so that 見た目が崩れない。

#### Acceptance Criteria

1. While `bind` を含み `always` を含まない組み合わせの着せ替えが有効で、まだ 1 度も再生していないか、`-1` で再生が終わった後の間, the areka shall その animation の絵を描かない（pattern0 も静止画として描かない。今の `bind+random` と同じ）。
2. The areka shall 外形と窓の位置を、組み合わせの着せ替えの有効・無効とコマの進みで変えない。
3. The areka shall `bind+always` の外形を、単独の `always` と同じ決まり（全部の pattern を数える）で求める。
4. The areka shall `bind` を含み `always` を含まない組み合わせの外形を、今の `bind+random` と同じ決まり（番号の最も小さい pattern 1 つを数える）で求め、`bind` を含まない組み合わせの外形を、単独の `runonce` と同じ決まり（pattern を 1 つも数えない）で求める（想定 A5）。
5. The areka shall `bind` を含む組み合わせの animation を、pattern定義の呼び出し・`move`・`insert`・`base` と、着せ替えの絵の読み込み時の警告について、今の `bind+random` と同じに扱う（`start` などの呼び出しと `move` は働き、`insert` の差し込み手にも差し込まれる相手にもならず今と同じ記録を残し、無効の間に呼ばれても絵を出さない）。
6. When サーフェスをオフラインで画像に書き出すとき, the areka shall 組み合わせの中の `runonce` の 1 回の再生が終わった時点の絵を、単独の `runonce` と同じに書き出す（`bind` を含むものは、書き出しのときに有効な着せ替えの分だけを待ち時間に数える）。

### 要件 8: 組み合わせを書いていないシェルを変えない

**Objective:** As a 利用者, I want 今動いているシェルの見た目と負荷が変わらないこと, so that 更新しても安心して使える。

#### Acceptance Criteria

1. The areka shall interval に `+` を含まないシェルと、`+` が `bind+random,数値`（数値は 1 以上）だけのシェルについて、絵・外形・記録の件数・抽選の乱数を引く順を変えない（変わるものは 0 件）。
2. While 動く組み合わせの animation の着せ替えが無効の間, the areka shall その animation のために絵を作り直さない（作り直しは 0 回）。
3. The areka shall この spec のために外部の依存を 1 つも足さない。

### 要件 9: 確かめと記録

**Objective:** As a 開発者, I want 組み合わせの決まりがテストと文書で固定されること, so that 後の spec が同じ決まりの上に語を足せる。

#### Acceptance Criteria

1. The 決定論のテスト shall 要件 1.1 の表の各行と要件 2 の各場合の読み分け、着せ替えの有効・無効・切り替えでの再生と絵と外形、一番上のサーフェスと部品、5.1 の「1 回の後に抽選」を固定する。
2. When 「`bind+always` などは動かない」ことを固定している今のテスト（`crates/areka-seriko/src/table_always_tests.rs`・`crates/areka-emo-compose/src/plan_always_tests.rs`・`crates/areka-emo-compose/src/nesting_film_tests.rs`）と検体の説明（`animated-playback` の surface11 と README）が新しい決まりに合わなくなるとき, the 実装 shall それらを新しい決まりに直し、動かさない組み合わせの例を要件 2 のものへ差し替える。
3. The 実機の確かめ shall emo2 に組み合わせのサーフェスを足した検体で、台本の `\![bind,…]` による有効・無効の切り替えに合わせて `bind+always` と `bind+runonce` の絵が始まり、消えることを、絵と記録で示す。
4. The 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` shall `always` の行を「実装済み」へ移し、備考の「組み合わせは areka-P0-seriko-trigger-intervals が引き受ける」を含む古い記述を今の動きへ書き直す。
5. The 網羅台帳 shall `animation*.interval`・`runonce`・`periodic,数値`・`talk,数値` の行の「組み合わせは動かない」の記述と、`random,数値`・`sometimes`・`rarely` の行の認める語の数え方と、`endtalk`・`starttalk`・`yen-e` の行の「動くのは `random` と `bind+random` の 2 語だけ」の記述を今の動きへ直す。`endtalk`・`starttalk`・`yen-e` の状態と持ち主は変えない。
6. The `doc/COMPAT_ARCHITECTURE.md` §8 shall 正典が黙っている所の決め（語の順・組める範囲・動かさない組み合わせの記録・外形・`stop` の後の有効の入れ直し）を、正典の 2 つの節の出どころと一緒に載せ、「`bind+always` は駆動しない」の記述を直す。

## 未決の問い（要件の討議で決める）

1. **`always` を含まない `bind` の組み合わせも入れるか**（想定 A1）: ⓐ 入れる（本文）／ⓑ `bind+always` だけにし、ほかは要件 2 の記録だけにする。ⓑ なら要件 4・5 と 7.1・7.4 が消える。
2. **`bind` を含まない組み合わせを動かすか**（想定 A2）: ⓐ `runonce` ＋ 繰り返し始める語 1 つだけ動かす（本文）／ⓑ どれも動かさず `warn!` にする。ⓑ なら 5.5 と 1.1 の表の 3 行目が消える。
3. **1 つの組み合わせに入れられる始める語の範囲**（想定 A3・A4）: ⓐ 本文の範囲／ⓑ 正典が禁じていないもの（`bind+sometimes+talk,3` など）も全部動かす／ⓒ ⓐ に `bind+never`（有効な間だけ呼び出しに応じる）を足す。変わるのは 1.1 と 2.1。
4. **`bind` を含み `always` を含まない組み合わせの外形**（想定 A5）: ⓐ 今の `bind+random` と同じ、番号の最も小さい pattern 1 つ（本文）／ⓑ 新しく動く組み合わせは全部の pattern を数え、`bind+random` は今のまま／ⓒ `bind+random` も含めて全部の pattern を数える（今のシェルの窓の大きさが変わりうる）。変わるのは 7.4 と、ⓒ なら 8.1。
5. **`bind` を含む組み合わせの、2 つ目からの pattern の `base`**（想定 A6）: ⓐ 今の `bind+random` と同じく `overlay` と読み替える（本文）／ⓑ 通常のアニメーションと同じく、コマごとにベースサーフェスを置き換える。変わるのは 7.5。
