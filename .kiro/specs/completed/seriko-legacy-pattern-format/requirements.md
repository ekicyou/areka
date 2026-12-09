# Requirements Document

## Project Description (Input)

- **だれが困っているか**: シェルを作る人と、そのシェルを使う利用者。旧 SERIKO 1.x の書式（SERIKO/2.0 の `animation*.pattern*` より前の書き方）で書いたシェルのアニメーションが、areka では 1 つも動かない。
- **今の状況**:
  - 読み手（`areka-parsers` のシェルの読み）は `animation` で始まる行だけをアニメーションとして読む。旧書式の `*interval`・`*pattern*`・`*option` の行は飛ばし、記録も出さない。
  - 書式の版の宣言（`surfaces.txt` の descriptブレスの `version`）は、アニメーションの行の読み分けに使われていない（`seriko-pattern-calls` の要件 2.7 は「版の宣言に関わらず `animation*.pattern*` の形の行を読む」を保つ）。
  - pattern定義のウェイトの `最小-最大` は、最小を待ちにして「ランダムは未対応」の警告を出す（`audit-parsers-sakura` の要件 7.6）。範囲から選ぶ働きは無い。
- **何を変えるか**: 旧書式の行を読み、新しい書式で書いたときと同じ値へ写す。下流（語の見分け・SERIKO の再生・合成）は新旧を区別しない。読めない行は記録なしに捨てない。あわせて、ウェイトの `最小-最大` を再生のたびに範囲から選ぶ。

出どころは `brief.md`（2026-10-30 起票・2026-11-06 の `audit-parsers-sakura` の申し送り・2026-12-08 の棚卸52の再測定を含む。後の節が前の節を上書きする）。区分は **C**（ukadoc の拾い残し）。版は v0.4.0（C37 の割り込み）。

## Introduction

正典は ukadoc の `descript_shell_surfaces`（Shell設定 - surfaces.txt）である。旧定義に関わる記述は次のとおり（URL と短い引用。ほかは要約）。

| 項目 | 正典の記述（要約） | 出どころ |
| ---- | ---- | ---- |
| 新旧定義の違い | 新定義の変更点は 4 つ。⑴ SERIKO の定義行を全て `animation` の語から始める ⑵ pattern定義の欄の順が変わり、描画メソッドが先頭へ移った ⑶ ウェイトの単位が「10ミリ秒から1ミリ秒に変更された」 ⑷ `alternativestart` の括弧が `[]` から `()` へ。加えて descriptブレスに `version,1` が要る。SSP は「新旧定義を混在させるとエラーとなる」（2026-12-08 の測りでは、今の SSP は止めずに両方を動かし警告を 1 件出す＝`research.md` §8） | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#caption_seriko-redefine |
| `version,*` | 「0でSERIKO/1.x系書式（旧定義）、1でSERIKO/2.0書式」。既定値は 0 | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#version （旧 URL https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#version%2C* ） |
| `animation*.interval` | 旧定義は `*interval,インターバル` | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#animation-star-.interval |
| `animation*.pattern*` | 旧定義は `*pattern*,サーフェスID,ウェイト,描画メソッド,X座標,Y座標`。ウェイトは SSP のみ「最小ウェイト-最大ウェイト」とも書け、「最小～最大間でランダムに選択される」 | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#animation-star-.pattern-star |
| `animation*.option,exclusive` | 旧定義は `*option,exclusive` | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#animation-star-.option |
| `alternativestart` | 旧定義は `alternativestart,[ID1,ID2...]` | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#alternativestart |

正典の新旧の例（同じ中身）: 旧 `1pattern0,101,70,overlay,200,100` ＝ 新 `animation1.pattern0,overlay,101,700,200,100`、旧 `0pattern0,0,0,alternativestart,[1,2]` ＝ 新 `animation0.pattern0,alternativestart,(1,2)`。旧書式の呼び出しの語は、相手の欄を描画メソッドの次の欄（X座標の位置）に書く。

正典が書いていない点のうち、この spec が areka の読みとして決める点（`doc/COMPAT_ARCHITECTURE.md` §8 に残す）:

- 旧書式の行か新しい書式の行かは、行の形（キーが数字で始まり `interval`・`pattern`・`option` が続くか、`animation` で始まるか）で見分け、版の宣言では読み分けない。
- 新旧の行が混ざったシェルも、エラーにせず両方を読み、記録を残す（今の SSP も同じ振る舞い）。
- ウェイトの `最小-最大` の両端の大小が逆の書き方・片側が数でない書き方の扱い（要件 6）。

正典で読めない点は、設計の前に SSP の MCP で測って決める（要件 8）。

## Boundary Context

- **In scope**:
  - surfaceブレス・`surface.append*`ブレスの中の旧書式の行（`*interval`・`*pattern*`・`*option`）の見分けと、欄の並べ替え・ウェイトの単位の換算。旧書式の `alternativestart,[ID1,ID2...]` を含む呼び出しの語の相手の欄。
  - 書式の版の宣言（`version`）との関係と、新旧が混ざったときの扱い。
  - ウェイトの `最小-最大` を再生のたびに範囲から選ぶこと（新旧どちらの書式でも）。今の「最小を待ちにする・ランダムは未対応」の警告を無くすこと。
  - 決定論のテスト。網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の該当行と `doc/COMPAT_ARCHITECTURE.md` §8 の更新。
- **Out of scope**:
  - 描画メソッドの語の働きそのもの（重ね方＝`draw-methods-canon`・`draw-methods-blend`、アニメーションを呼ぶ 7 語と `move`＝`seriko-pattern-calls`）。旧書式で書かれていても、語の働きはそれぞれの spec の作りに乗る。
  - interval の抽選そのもの（`seriko-interval-combinations`・`seriko-trigger-lottery-gaps`）。
  - `exclusive` の働き（他のアニメーションを止める・始めさせない）。新しい書式の `animation*.option` も今の areka は働かせていない（`seriko-pattern-calls` の Out of scope と同じ）。この spec は旧書式の `*option` の行を新しい書式の行と同じ扱いにし、新旧どちらの option の行も働かせていないことを記録に残すところまで（要件 4）。option の働き（`exclusive`・`background`・`shared-index`）は持ち主の spec が無いので、`seriko-animation-options` として起票した（この spec の着地の後に、働くようになった option の警告を外すのは同 spec の仕事）。
  - 新しい書式で `animation` の後ろの語が知らない語の行（例 `animation0.foo`）の扱い。今のまま変えない。
  - pattern定義のオプション（`--alpha` など）。新しい書式だけの書き方なので、旧書式の行では読まない。
  - 本物の旧書式のシェルをリポジトリに置くこと。開発者の SSP のフォルダの `alto_test`（旧書式の行 1049 行・宣言なし）は出どころと許諾を確かめていないので写さず、実機の確かめ（要件 9.5）では worktree の `target\` の下に写して使うだけにする。決定論のテストは手で作った検体で行う。
- **Adjacent expectations**:
  - 呼び出しの 7 語の相手の欄の読み（`(…)`・`[…]`・`,`・`.`）は `seriko-pattern-calls` が着地させた読みをそのまま使う。この spec は旧書式の行で相手の欄がどこにあるかを決めるだけで、読み方は変えない。
  - 同じウェーブの `windows-rs-migration` とは、触るクレートが重ならない約束がある（ロードマップの C37）。この spec は依存を足さず、`windows` 系の型を新しく使わない。
  - 待機の毎フレームの確保 0 の約束（`areka-seriko` の確保の数の試験）を赤にしない。
  - 範囲を運ぶために `Pattern` の形を変えると、`windows` に直に依存する `areka-emo-atlas`・`areka-emo-present` の中で `Pattern` を直に組む所にも触れる（C37 の約束 ⑴ に当たる）。そのため実装は順を分け、旧書式の読み（要件 1〜5・7）を先に進め、ウェイトの範囲（要件 6）はその後に続けて実装する（同じ spec・同じ PR の中の順）。`windows-rs-migration` のセッションとの調整で、移行の着地を待たずにこの spec を先に main へ着地させ、移行の側が main を取り込んで合わせる。

## Requirements

### Requirement 1: 旧書式の行の見分けと読み取り

**Objective:** As a シェルの作者, I want 旧 SERIKO 1.x の書式で書いたアニメーションの行が読まれること, so that 古いシェルを書き直さずに areka で動かせる

#### Acceptance Criteria

1. When surfaceブレスまたは `surface.append*`ブレスに `Ninterval,インターバル[,K]`（N は 0 以上の 10 進の数）の行があるとき, the areka shall その行を `animationN.interval,インターバル[,K]` と同じ値として読む。
2. When surfaceブレスまたは `surface.append*`ブレスに `NpatternM,サーフェスID,ウェイト,描画メソッド,X座標,Y座標` の行があるとき, the areka shall その行を `animationN.patternM,描画メソッド,サーフェスID,ウェイト,X座標,Y座標` と同じ値として読む（ウェイトの単位の換算は要件 2）。
3. When 旧書式の pattern定義のサーフェスIDが `-1` または `-2` のとき, the areka shall 新しい書式の同じ値と同じく、その負の値を失わずに運ぶ。
4. When 同じブレスの中に同じアニメーションの番号 N の旧書式の行が複数あるとき, the areka shall それらを新しい書式と同じく 1 つのアニメーションへ束ね、interval の行が pattern の行より後に書かれていても同じアニメーションとして読む。
5. If surfaceブレスまたは `surface.append*`ブレスの中で数字で始まるキーの行が、旧書式の 3 つの形（`Ninterval`・`NpatternM`・`Noption`）のどれとしても読めない（後ろの語が知らない語 `0foo`・`pattern` の後に番号が無い `0pattern`・番号の後に字が続く `0pattern0x`・桁あふれ など）とき, then the areka shall その行を飛ばし、飛ばした行の原文を名指す警告の記録を 1 行につき 1 件残す。
6. The areka shall 旧書式の行の見分けを surfaceブレスと `surface.append*`ブレスの中だけで行い、descriptブレス・別名のブレスなど他のブレスの行を旧書式の行として読まない。
7. The areka shall 旧書式の行から読んだアニメーションを、新しい書式で書いた同じ中身のアニメーションと区別せずに、語の見分け・SERIKO の再生・合成へ渡す。
8. When 旧書式の pattern定義の欄が足りない・多いとき, the areka shall 新しい書式の pattern定義で欄が足りない・多いときと同じ扱い（足りない欄は 0・余る欄は読まない）にする。

### Requirement 2: 旧書式のウェイトの単位

**Objective:** As a シェルの利用者, I want 旧書式で書いたアニメーションが作者の意図した速さで動くこと, so that 新しい書式のシェルと同じ見え方になる

#### Acceptance Criteria

1. When 旧書式の pattern定義のウェイトが数のとき, the areka shall その値を 10 ミリ秒単位として読み、10 倍したミリ秒を待ちにする。
2. When 旧書式の pattern定義のウェイトが `最小-最大` のとき, the areka shall 両端をそれぞれ 10 倍したミリ秒の範囲として読む（範囲から選ぶ働きは要件 6）。
3. If 10 倍した待ちが新しい書式の待ちの取れる最大値（符号なし 32 ビットのミリ秒）を越えるとき, then the areka shall その最大値に留めた待ちを使い、その行を名指す警告の記録を 1 件残す（範囲の両端はそれぞれに留める）。
4. The areka shall 新しい書式の pattern定義のウェイトをこれまでどおりミリ秒単位で読み、換算しない。

### Requirement 3: 旧書式の呼び出しの語の相手の欄

**Objective:** As a シェルの作者, I want 旧書式で書いた `alternativestart,[ID1,ID2...]` などの呼び出しが働くこと, so that 旧書式のシェルのアニメーションどうしの呼び出しも動く

#### Acceptance Criteria

1. When 旧書式の pattern定義の描画メソッドがアニメーションを呼ぶ 7 語（`start`・`stop`・`alternativestart`・`alternativestop`・`parallelstart`・`parallelstop`・`insert`）のどれかのとき, the areka shall 描画メソッドの次の欄（X座標の位置）を相手の欄として読み、新しい書式の相手の欄と同じ読み方で番号の列にする。
2. When 旧書式の `alternativestart` の相手の欄が `[ID1,ID2...]` のとき, the areka shall 括弧の中のカンマで欄を割らずに 1 つの相手の欄として読み、`alternativestart,(ID1,ID2...)` と同じ候補の並びにする。
3. When 旧書式の pattern定義の描画メソッドが `move` のとき, the areka shall X座標・Y座標・ウェイトを新しい書式の `move` と同じ意味で使う。
4. If 旧書式の呼び出しの語の相手の欄が番号として読めないとき, then the areka shall 新しい書式で同じ欄が読めないときと同じ扱い（何もしない・記録を 1 度だけ残す）にする。

### Requirement 4: 旧書式の option の行

**Objective:** As a シェルの作者, I want 旧書式の `*option` の行が黙って捨てられないこと, so that 書いた指定が効いていないことに気付ける

#### Acceptance Criteria

1. When surfaceブレスまたは `surface.append*`ブレスに `Noption,…` の行があるとき, the areka shall その行を `animationN.option,…` の行と同じ扱いにする。
2. While areka が `animation*.option` の指定を働かせていない間, when 旧書式または新しい書式の option の行を読んだとき, the areka shall その指定を働かせていないことを、行の原文を名指す警告の記録で 1 行につき 1 件残す（新しい書式の今のシェルにも新しく出る）。

### Requirement 5: 書式の版の宣言と新旧の混在

**Objective:** As a シェルの作者, I want 版の宣言の有無や書き損じにかかわらず書いたアニメーションが読まれること, so that 宣言を忘れた・混ぜたシェルでも動く

#### Acceptance Criteria

1. The areka shall 旧書式の行と新しい書式の行を行の形で見分け、descriptブレスの `version` の宣言の有無や値によって読む・読まないを変えない（`seriko-pattern-calls` の要件 2.7 を保つ）。
2. When 1 つのシェルの中に旧書式の行と新しい書式の行の両方があるとき, the areka shall 両方を読み、新旧の混在を名指す警告の記録をシェルにつき 1 件残す。
3. If descriptブレスに `version,1` と明示したシェルに旧書式の行があるとき、または `version,0` と明示したシェルに新しい書式の行があるとき, then the areka shall その行を読んだうえで、宣言と行の書式の食い違いを名指す警告の記録をシェルにつき 1 件残す（旧書式と新しい書式の行が混ざったシェルでは、この記録を 5.2 の混在の記録 1 件にまとめ、宣言の値をそこに含める）。
4. If descriptブレスに `version` の宣言が無いシェルに新しい書式の行があるとき, then the areka shall 宣言の無いシェルを ukadoc の既定値どおり `version,0` として扱い、宣言と行の書式の食い違いを名指す警告の記録をシェルにつき 1 件残す（宣言が無く旧書式の行だけのシェルには記録を残さない）。
5. When 旧書式の行と新しい書式の行が同じアニメーションの番号を使うとき, the areka shall それらを 1 つのアニメーションへ束ねる。

### Requirement 6: ウェイトの範囲から再生のたびに選ぶ

**Objective:** As a シェルの作者, I want `最小-最大` と書いたウェイトが再生のたびに範囲の中から選ばれること, so that まばたきなどの間隔が毎回少しずつ変わる

#### Acceptance Criteria

1. When pattern定義のウェイトが `最小-最大`（両側が 0 以上の数）のとき, the areka shall 最小と最大の両方を保ち、再生の中でそのコマへ来るたびに（`always` では 1 周ごとに）、最小以上・最大以下の待ちを選び直す。
2. The areka shall 範囲の中の待ちを偏りなく選ぶ。
3. When ウェイトの範囲を読んだとき, the areka shall 今の「最小を待ちにした・ランダムは未対応」の警告の記録を残さない。
4. If ウェイトの範囲の両端の大小が逆（例 `200-100`）のとき, then the areka shall 小さい方を最小・大きい方を最大とした範囲として扱い、記録を残さない。
5. If ウェイトの欄が `-` を含み、その両側のどちらかが数として読めない（例 `100-abc`・`100-`）とき, then the areka shall 待ちを 0 にし、欄の原文を名指す警告の記録を 1 件残す。
6. When 最小と最大が同じ範囲のとき, the areka shall いつもその値を待ちにする。
7. Where 試験で乱数の種を固定したとき, the areka shall 同じ種から同じ待ちの並びを再現する。
8. While ゴーストが待機していて interval で繰り返し動くアニメーションがウェイトの範囲を持つ間, the areka shall 待ちを選ぶことで待機の毎フレームの確保を増やさない（確保の数の試験を赤にしない）。
9. While 着せ替え（interval が `bind`）のアニメーションの間, the areka shall これまでどおりウェイトを使わず、範囲から選ぶこともしない。
10. When pattern定義の描画メソッドがアニメーションを呼ぶ 7 語のどれかのとき, the areka shall これまでどおりそのコマの待ちを使わず、範囲から選ぶこともしない（範囲が効くのは絵を描くコマと `move`）。
11. When `runonce` のアニメーションの長さ（書き出しの終わり）を決めるとき, the areka shall その再生で選んだ待ちの合計を使う。
12. When 時刻 0 の見え方（止まっているときに出すコマ・`import` の最初の絵）を決めるために待ちが 0 かを見るとき, the areka shall 範囲の最小の値で判定する。
13. While シェルのどの pattern定義もウェイトの範囲を持たない間, the areka shall 待ちを選ぶための乱数を引かず、interval の抽選・呼び出しの選びの乱数の並びを今と同じに保つ。
14. If 新旧どちらかの書式の pattern定義のウェイトが範囲でなく、数として読めない（例 `abc`）とき, then the areka shall 待ちを 0 にし、欄の原文を名指す警告の記録を 1 件残す（今の黙って 0 にする扱いを改める）。

### Requirement 7: 記録なしに捨てない

**Objective:** As a シェルの作者, I want areka が読めなかったアニメーションの行が記録に残ること, so that シェルの直し所が分かる

#### Acceptance Criteria

1. The areka shall surfaceブレス・`surface.append*`ブレスの中の数字で始まるキーの行を、値にするか警告の記録を残すかのどちらかにし、記録なしに捨てない。
2. The areka shall この spec で足す警告の記録を、シェルの読み込みにつき 1 度だけ残し、再生のたび・刻みのたびには残さない。
3. The areka shall 警告の記録に、崩れのあったブレスの見出しと行の原文を含める。

### Requirement 8: SSP で測って決める点

**Objective:** As a 開発者, I want 正典で読めない点を SSP で測ってから設計に入ること, so that 互換の判断が推測でなく事実に基づく

#### Acceptance Criteria

1. When 設計に入る前, the 開発の進め方 shall 次の点を SSP の MCP で測り（2026-12-08 の要件の討議の承認で許しを得た・試しのシェルは `target\` の下に作り、終わったら外して SSP を落とす）、結果を `research.md` に記録する（測れない点は「測れなかった」と記録する）: ⑴ `version` の宣言が無い・`version,0`・`version,1` のそれぞれで旧書式の行と新しい書式の行が動くか ⑵ 新旧が混ざったときに SSP がどちらを動かし、何を出すか ⑶ 旧書式の `start`・`stop`・`insert` の相手の欄の位置 ⑷ 旧書式の `最小-最大` のウェイトが読まれるか、読まれるならその単位 ⑸ ウェイトの範囲の両端の大小が逆・片側が数でないときの振る舞い。
2. If 測った結果がこの要件の前提と食い違うとき, then the 開発の進め方 shall 正典（ukadoc）に反しない範囲で要件を改め、SSP と違う所は `doc/COMPAT_ARCHITECTURE.md` §8 に理由とともに残す。

### Requirement 9: 確かめと文書

**Objective:** As a 開発者, I want 旧書式の読みとウェイトの範囲が決定論の試験で固定され、文書が実装に合っていること, so that 後の変更で黙って壊れない

#### Acceptance Criteria

1. The areka shall 正典の新旧の例（`caption_seriko-redefine` の `surface1` の 2 つの書き方）を読んだ結果が、ウェイトの換算を含めて同じアニメーションの値になることを決定論の試験で確かめる。
2. The areka shall 要件 1〜7 の各受け入れ基準を、実時間・実乱数・実ファイルに依らない決定論の試験で確かめる。
3. When この spec が着地するとき, the 開発の進め方 shall 網羅台帳の該当行（`version,*`・`animation*.interval`・`animation*.pattern*`・`animation*.option,オプション`・`animation*.option,exclusive`・`animation*.option,background`・`animation*.option,shared-index`・`alternativestart` の旧定義に関わる記述）の状態と注記を実装に合わせて直す。
4. When この spec が着地するとき, the 開発の進め方 shall 要件の Introduction に挙げた areka の読みとして決めた点を `doc/COMPAT_ARCHITECTURE.md` §8 に行を足して残す。
5. When ウェイトの範囲（要件 6）の実装が終わったとき, the 開発の進め方 shall 開発者の SSP のフォルダの旧書式のシェル `alto_test` を worktree の `target\` の下に写し、areka で 1 回だけ短く実機で走らせ（排他テストの机を取り、走りの間だけ画面上端に帯を出す）、旧書式のアニメーションが動くことと、この spec の警告の記録が意図どおりの数だけ出ることを記録で確かめる。
