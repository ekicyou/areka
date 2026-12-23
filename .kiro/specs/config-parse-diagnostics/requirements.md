# Requirements Document

## Project Description (Input)
ゴースト・シェル・バルーンの作者は、設定ファイル（`descript.txt`・`surfaces.txt`・バルーンの面の設定ファイル）を手で書く。書き間違えたときは、どの行が効かなかったのかを知りたい。

今の areka は、`descript.txt` のカンマの無い行、キーが空の行、同じキーで上書きされた行を黙って飛ばす。areka が読まないキーも、`surfaces.txt` のブレスの中の知らない行も、`collision-sort` の知らない値も知らせない。作者は「絵が出ない」「余白がおかしい」という見た目から原因を推理するしかない。`surfaces.txt` の括弧の崩れや読めない数、バルーンの読めない数は、既に行や値を名指して記録している。

残りの崩れも行の番号つきで記録に残し、作者が MCP の `reload` と `get_log` で、直した直後に確かめられるようにする。読み方は変えない。正しい設定ファイルでは、警告を 1 件も増やさない。areka が未対応のキーは、ファイルごとに 1 行の情報の記録で、いくつ在ったかを知らせる。

## Introduction

区分は C（覚え書きからの起票）である。この文書は文書だけのウェーブで書いた。Windows での組み立て・テスト・実機の確かめは行っていない。要件の議題は 2026-12-23 に開発者が決めた。結論と理由は末尾の「議題の結論」に在る。

用語:
- **対象のファイル**: ゴーストの `descript.txt`、シェルの `descript.txt`、バルーンの `descript.txt`、バルーンの面の設定ファイル（`balloons0s.txt` など。入力欄の `balloonc*s.txt` は除く）、シェルの `surfaces.txt`（分けたファイルを読むようになった後は、そのファイルも含む）。
- **`key,value` のファイル**: 対象のファイルのうち `surfaces.txt` 以外の 4 種。
- **コメント行**: 前後の空白を除いて `//` で始まる行。
- **読むキー**: areka のどれか 1 つの読み手が、その種類のファイルから値を取り出すキー。areka 独自のキー（`writing_mode`・`areka.colorspace` など）を含む。
- **未対応のキー**: 読むキーではないが、ukadoc がその種類のファイルのキーとして載せているもの。書き間違いではない。
- **誰も定めていないキー**: 読むキーでも未対応のキーでもないもの。書き間違いと、昔のベースウェアの綴りが入る。
- **綴りの形**: キーの中の数字の並びを `*` に置き換えたもの。`animation0.pattern1` の形は `animation*.pattern*` になる。

## 調べて分かったこと（2026-12-23・main e501787）

### 今の読み手
- `key,value` の読みの本体は `crates/areka-parsers/src/kv/parse.rs:16` の `parse_kv_with_line` で、行の番号は残った行にだけ付く。飛ばした行と上書きされた行は返らない。
- `parse_kv_with_line` はコメント行を見分けない。`//sakura.menu,auto` のようにカンマを含むコメント行は、`//sakura.menu` というキーとして表に入る。
- `surfaces.txt` の字句の段は、コメント行と空の行を捨てる（`shell/lexer.rs:71`）。ブレスの中の行の番号は、ブレスを閉じるときに捨てられる（同 `:147`）。
- `charset` の行はデコードの段がファイル全体から探して読む（`charset/decode.rs:26`）。`key,value` の表にも `charset` というキーで残る。
- **1 つの `descript.txt` を複数の読み手が別々に開く**。1 つの読み手だけでは「areka が読まないキー」を決められない。

| ファイル | 読み手 | 読むキーの例 |
|---|---|---|
| ゴースト | `areka-parsers` `package/resolve_shell.rs:163` | `name`・`shiori`・`readme` |
| ゴースト | `areka-ghost` `catalog.rs:379・397・424・448・570` | `balloon`・`icon`・`install.accept`・`homeurl`・`id` |
| ゴースト | `areka-placement` `source.rs:150`・`display_scaling.rs:114` | `sakura.defaultx`・`char2.name`・`seriko.alignmenttodesktop` |
| ゴースト | `areka-runtime` `assets.rs:450`（カーソル）・`:485`（合成の色空間） | `mousecursor`・`areka.compose` |
| シェル | `areka-parsers` `package/resolve_bind.rs:82` | `sakura.bindgroup0.name` |
| シェル | `areka-placement` `source.rs:154`、`areka-emo-present` `shell_target.rs`（`self_alpha`・`asset_space`）、`areka-ghost` `catalog.rs`・`config.rs:99`・`shell_id.rs` | `seriko.dpi`・`seriko.use_self_alpha`・`craftmanw` |
| バルーン | `areka-parsers` `balloon/parse.rs`・`marker.rs`、`areka-placement` `source.rs:208`、`areka-emo-present` `balloon.rs:659`・`balloon_definitions.rs:96`、`areka-ghost` `catalog.rs:351` | `origin.x`・`arrow0.x`・`dpi`・`use_self_alpha`・`homeurl` |
| 3 種の `descript.txt` | `areka` `menu/readme_load.rs` | `readme.charset` |

- キーによって読む時機が違う。`readme.charset` は説明書を開くとき、`homeurl` は更新のとき、`install.accept` はインストールのときに読む。起動の間に引かれたキーを数えるだけでは、これらが「読まなかったキー」に入ってしまう。
- キーの大文字と小文字の扱いも読み手で違う。`areka-ghost` と `resolve_shell.rs` は区別しない。`areka-placement`・`resolve_bind.rs`・`balloon/parse.rs`・`areka-emo-present`（`self_alpha`・`asset_space`・`compose_mode`）・`areka-runtime` のカーソルの読み手は区別する。
- 同じファイルは 1 回の起動で何度も読まれる。採寸の読みは記録を出さない（`load_records.rs` の `Quiet`）。バルーンの面の定義はスコープごとに読む（`areka-runtime/src/assets.rs:617`）。目録は、起動しないゴーストやバルーンの `descript.txt` も全部読む。

### 記録の水準と `get_log`
- 標準出力とログのファイルは、既定で info 以上を出す（`areka-session/src/log_history.rs:749`）。
- `get_log` は debug を残さない。warn 以上はすべて `error` の種別に入る。info が残るのは、決めた出所のものだけで、読み手のクレートは入っていない（同 `:151` の `classify`・`:124` の `RULES`）。
- `get_log` は種別を省くと `error` を返す（`areka/src/mcp/get_log.rs:31`）。`reload` の返事も `log_type=error` を見るように案内する（`areka/src/mcp/reload.rs`）。**`get_log` で見えるようにするには warn が要る**。
- 種別ごとに残るのは 1000 件までで、古いものから消える（`log_history.rs:294`）。
- `--offline-dump` は、読み込みに warn が 1 件でもあれば終了コードを 1 にする（`areka/src/offline_dump/report.rs:10`）。

### ukadoc の定め
- `surfaces.txt`: 「ブレス名、{}、各設定として認識されない行はすべてコメント行として扱われる。慣例的には行頭を「//」から始める。」
- `descript.txt`（ゴースト・シェル・バルーン）の概要には、コメント行の決まりが無い。
- `collision-sort` の既定値は `none` で、書ける値として説明されているのは `ascend` と `descend` である。今の読み手は `none` を知らない値と同じに運ぶ（`shell/decode.rs:749`）。
- ゴーストの `descript.txt` には、シェルの `descript.txt` と共通の項目（`shiori.logo.*` など）も書ける。

### 検体の数
`vendors/sample_ghost/*.nar` の 10 個を開いて数えた。読むキーは上のコードから手で写した表で判定したので、実装の後の数とは少し違いうる。

| 数えたもの | `key,value` のファイル 48 個（キー 1461 個） | `surfaces.txt` 8 個 |
|---|---|---|
| カンマの無い行・キーが空の行 | 0 | −（数えていない） |
| 同じファイルの中の同じキー | 0 | −（数えていない） |
| カンマを含むコメント行 | 3 | − |
| 読まないキー（行） | 743 | 217 行 |
| うち未対応 | 718 | 205 行 |
| うち誰も定めていない | 25（11 ファイル） | 12 行（1 ファイル） |

- 未対応のキーが多いファイルは、`claudia` のバルーンの `descript.txt`（74 個）と `emily4` の `surfaces.txt`（126 行・綴りの形は 4 つ）である。
- 誰も定めていないキーは、多いファイルでも 8 個（`dot_sakura` のゴースト）だった。中身は `windowpos.x`・`updateurl`・`shiori.logo.filename`・`mode` などの古い綴りである。
- `dot_sakura` のシェル `sakura50` の `surfaces.txt` には、`animation0.patturn0` のような書き間違いが 12 行ある。この spec が知らせたい相手の実例である。
- 網羅台帳の `doc/ukadoc-coverage/catalog.toml` は、今の ukadoc にあるキーのうち、`metainfo`・`offsetxc`・`githubrepo`・`uuid_base`・`icon.interval`、シェルの `char*.balloon.offsetx` などを載せていない。`shiori.logo.*` と `mousecursor*` は、写しではゴーストにだけ在り、今の ukadoc ではシェルに在る。`offsetxc` は今の ukadoc でも項目でなく説明文の中に在るので、写しを新しくしても入らない（`research.md` 4.2 節）。この写しだけで分けると、正しいキーを書き間違いと知らせてしまう。上の表は、今の ukadoc を引いて直した数である。

## Boundary Context

- **In scope**:
  - `key,value` のファイルの、読めない行と上書きされた行の記録。
  - 対象のファイルの、誰も定めていないキー（`surfaces.txt` ではブレスの中の行とブレスの見出し）と、未対応のキーの記録。
  - `collision-sort` の知らない値の記録。
  - 記録の水準・まとめ方・件数の上限・出す時機と回数。
  - 時刻や画面に頼らないテスト。
- **Out of scope**:
  - 設定ファイルを検査する MCP のツール。要るかどうかは、この spec の後で開発者に聞く。
  - 画像など、参照先のファイルが在るかの検査。
  - 読めない行を直して読むこと。読み方と読んだ結果は変えない。
  - `install.txt`・`surfacetable.txt`・`alias.txt`。
  - 入力欄の面の設定ファイル（`balloonc*s.txt`）。areka はまだ読まない。読むようにする `balloon-communicatebox` が、対象のファイルに足す。
  - 値の誤りの記録（読めない数・知らない語）。今ある記録のまま変えない。`collision-sort` だけを足す。
  - `collision-sort` を当たり判定の順に効かせること。
- **Adjacent expectations**:
  - `shell-surfaces-split-files`: 設計が先に `main` へ入った。`surfaces.txt` の新しい崩れは、同 spec の決めた崩れの列に種類を足して運ぶ。`collision-sort` の知らない値は、同 spec の要件 3.6 と同じ所で見つける。読むファイルが増えたら、記録に実際のファイル名が入る。
  - 新しいキーを読む spec（`balloon-directional-offset-keys`・`balloon-markers`・`choice-marker-styling`・`ghost-uuid`・`makoto-dll-host`・`currentghost-property-others`・`keyframe-definition` など）: 着地した分だけ読むキーが増える。それらの spec が自分で出す記録（`offset.xl` など）は、その spec のものとする。
  - `balloon-communicatebox`: `balloonc*s.txt` を読むようにするとき、この spec の記録の対象にそのファイルを足し、そこで読むキーを判定に反映する。申し送りの宛先は同 spec とする。
  - `seriko-script-triggers`: 着地するまで、`animation*.name` の行は読まない行に数える。
  - `master-folder-resolve`: ゴーストの `descript.txt` の置き場が変われば、記録に出すパスも、実際に読んだファイルのものになる。
  - MCP の `reload`・`get_log`: 今の働きをそのまま使う。

## Requirements

### Requirement 1: `key,value` のファイルの読めない行と上書きされた行
**Objective:** As a ゴースト・シェル・バルーンの作者, I want 効かなかった行を番号で知ること, so that 見た目から推理せずに書き間違いを直せる

#### Acceptance Criteria
1. If `key,value` のファイルに、カンマの無い行かキーが空の行が在る, then the areka shall その行を、行の番号と原文つきで warn の水準で記録する。
2. If 1 つの `key,value` のファイルの中に同じキーが 2 回以上書かれている, then the areka shall キー・使わなかった行の番号・使った行の番号を warn の水準で記録する。値が同じときも記録する。
3. When 大文字と小文字だけが違うキーが 1 つのファイルに書かれていて、どれかの読み手が両者を同じキーとして読む, the areka shall 1.2 の同じキーとして記録する。
4. The areka shall 空の行とコメント行を、1.1・1.2 と要件 2 のどの記録にも数えない。カンマを含むコメント行も数えない。
5. The areka shall 別のファイルの同じキーによる上書き（バルーンの面の設定ファイルが `descript.txt` に勝つとき、シェルの `descript.txt` がゴーストの `descript.txt` に勝つとき）を記録しない。
6. The areka shall 行の番号を、空の行とコメント行も数えた 1 始まりの番号で示す。

### Requirement 2: `key,value` のファイルの読まなかったキー
**Objective:** As a 作者, I want 綴りを間違えたキーを知ること, so that 書いた設定が効かない理由が分かる

#### Acceptance Criteria
1. If `key,value` のファイルに誰も定めていないキーが在る, then the areka shall そのキーを行の番号つきで warn の水準で記録する。
2. If `key,value` のファイルに未対応のキーが在る, then the areka shall そのファイルに在る未対応のキーを合わせて、数を入れた info の水準の記録を 1 行だけ残す。warn 以上では記録しない。
3. The areka shall キーを読むかどうかを、ファイルの種類（ゴースト・シェル・バルーンの `descript.txt`・バルーンの面の設定ファイル）ごとに、areka のすべての読み手を合わせて決める。
4. When 起動の間には使わず、説明書を開くとき・更新するとき・インストールするときに初めて使うキーが書かれている, the areka shall そのキーを読むキーとして扱い、記録しない。
5. The areka shall 番号や接頭辞を含むキー（`sakura.bindgroup12.name`・`char2.defaultx` など）を、読み手が受け付ける形かどうかで判定する。
6. If 大文字と小文字を区別する読み手だけが読むキーが、違う大小の綴りで書かれている, then the areka shall そのキーを、読まなかった、大小だけが違う綴りとして warn の水準で記録する。
7. The areka shall 未対応のキーかどうかを、ukadoc のその種類のファイルの項目で決める。ゴーストの `descript.txt` では、シェルの `descript.txt` の項目も未対応のキーに含める。ukadoc が `char*` のように番号を `*` で書くキーは、`char0.name`・`char1.name` も含める。面の設定ファイルでは、ukadoc が「設定不可（無意味）」とする項目を、誰も定めていないキーとして扱う。
8. The areka shall `charset` の行を、読むキーとして扱う。
9. If キーの番号の形が崩れていて、今の専用の警告がそのキーと行の番号を名指している（着せ替えの `sakura.bindgroup01.name`・`char0.bindgroup3.default` など）, then the areka shall そのキーを 2.1・2.2 の記録で重ねて数えない。
10. If キーの番号の形が崩れていて、2.9 の専用の警告が出ない（`char02.defaultx`・番号が上限を越える `char99999999999.name`・`arrow5.x` など）, then the areka shall そのキーを 2.1 の warn の記録に数える。

### Requirement 3: `surfaces.txt` の読まなかった行と知らない値
**Objective:** As a シェルの作者, I want `surfaces.txt` で無視された行を知ること, so that `patturn` のような書き間違いをすぐに見つけられる

#### Acceptance Criteria
1. If 閉じたブレスの中に、カンマを含み、areka が読まず、ukadoc もそのブレスの設定として載せていない行が在る, then the areka shall ブレスの見出し・行の番号・原文を warn の水準で記録する。
2. If 閉じたブレスの見出しが、areka が読まず、ukadoc も載せていないものである, then the areka shall 見出しと行の番号を warn の水準で記録し、そのブレスの中の行は 3.1 で記録しない。
3. If ブレスの中の行かブレスの見出しが、areka は読まないが ukadoc の載せているものである, then the areka shall 2.2 と同じく、そのファイルの分を合わせて、数を入れた info の水準の記録を 1 行だけ残す。warn 以上では記録しない。
4. The areka shall コメント行・ブレスの外の行・見出しと `{` の間の行・ブレスの中のカンマの無い行を記録しない。ukadoc がコメント行と定めているためである。
5. If `collision-sort` の値が `ascend`・`descend`・`none` のどれでもなく、空でもない, then the areka shall 値の原文を warn の水準で記録する。
6. The areka shall 今ある `surfaces.txt` の崩れの記録（閉じていないブレス・読めない数など）の内容と水準を変えず、それらが既に名指した行を 3.1〜3.3 で重ねて記録しない。
7. While 分けた `surfaces*.txt` を読む版である, the areka shall 3.1〜3.5 の記録に、その行が書かれたファイルの名前を入れる。
8. The areka shall シェル内バルーンの `balloon.名前` ブレスの行も 3.1・3.3 で判定する。そのとき、ukadoc のバルーンの `descript.txt` の項目を、そのブレスの設定として載せているものとみなす。今の記録が名指すキー（`windowposition.*`・`use_self_alpha`・`use_input_alpha`）は重ねて数えない。

### Requirement 4: 記録のまとめ方と上限
**Objective:** As a 作者, I want 記録が読める量に収まること, so that 大きなゴーストでも大事な行が埋もれない

#### Acceptance Criteria
1. The areka shall 記録を、ファイル 1 つと種類 1 つ（読めない行・上書きされた行・誰も定めていないキー・未対応のキー）につき 1 件にまとめる。3.2 の見出しと 2.6 の大小違いは、誰も定めていないキーの件に含める。`collision-sort` の値は別の 1 件とする。
2. The areka shall まとめた 1 件に、ファイルのパスと、当てはまった行の総数を入れる。
3. The areka shall 誰も定めていないキーと未対応のキーを綴りの形でまとめ、形ごとに行の数と最初の行の番号を示す。
4. The areka shall 1 件に名指す行か形を、ファイルに現れた順に 10 個までとし、それを超えるときは残りの数を示す。
5. The areka shall 名指す行の原文を 1 つにつき 64 字までとし、超えた分を省いたことが分かる印を付ける。
6. The areka shall この spec の warn の記録を、`key,value` のファイル 1 つにつき 3 件まで、`surfaces.txt` 1 つにつき 2 件までに収める。

### Requirement 5: 記録を出す時機
**Objective:** As a 作者, I want 直した直後に、直したファイルの記録だけを見ること, so that 直ったかどうかを迷わず確かめられる

#### Acceptance Criteria
1. When ゴーストを起動するか、別のゴーストへ切り替えるか、別のゴーストを呼び出す, the areka shall そのゴーストと、使うシェルとバルーンの対象のファイルについて記録する。
2. When シェルかバルーンを切り替えるか読み直す, the areka shall 読み込んだシェルかバルーンの対象のファイルについて記録する。
3. When ゴーストの `descript.txt` を読み直す, the areka shall そのファイルについて記録する。
4. The areka shall 1 回の読み込みで同じファイルを何度読んでも、スコープがいくつあっても、同じ記録を 1 回だけ出す。
5. The areka shall ゴースト・シェル・バルーンの一覧を作るために読んだだけのファイルについて、この spec の記録を出さない。
6. When MCP の `reload` でシェル・バルーン・`descript` を読み直した後に、`get_log` を種別の指定なしで呼ぶ, the areka shall この spec の warn の記録を返す。
7. When 作者が書き間違いを直してから読み直す, the areka shall 直した行の記録を新しく出さない。

8. When スコープが後から増え、そのためにバルーンのファイルを読み直す, the areka shall この spec の記録を出さない。
9. Where シェルだけの切り替えや読み直しでもゴーストの `descript.txt` を読み直す作りである, the areka shall ゴーストの `descript.txt` の記録を、その読み直しにつき 1 回まで出してよい。
10. When `--offline-dump` でシェルを書き出す, the areka shall そのシェルの `descript.txt` と `surfaces.txt` だけについて記録する。

### Requirement 6: 読み方を変えない
**Objective:** As a 利用者, I want 記録が増えてもゴーストの見え方が変わらないこと, so that 今動いているゴーストがそのまま動く

#### Acceptance Criteria
1. The areka shall 対象のファイルから読み取る値を、この spec の前と同じに保つ。上書きは今と同じく後の行が勝つ。
2. The areka shall 崩れた対象のファイルでも、この spec の前と同じ所まで読み込みを続け、記録のために読み込みを失敗にしない。
3. The areka shall 記録の判定を、読み込みで使うのと同じ読み取りの処理で行う。確かめのためだけの別の読み取りの処理を持たない。
4. If 対象のファイルが、読めない行・上書きされた行・誰も定めていないキー・`collision-sort` の知らない値をどれも持たない, then the areka shall warn 以上の記録を、この spec の前より 1 行も増やさない。増える info の記録は、未対応のキーが在るファイル 1 つにつき 1 行だけとする。未対応のキーも無ければ、info の記録も増やさない。
5. The areka shall 上の 4 の結果として、そのようなファイルだけを読む `--offline-dump` の終了コードを変えない。

### Requirement 7: 確かめ
**Objective:** As a 開発者, I want 記録の有無を自動で確かめられること, so that 後の spec がキーを足しても嘘の記録が出ない

#### Acceptance Criteria
1. The areka のテスト shall 要件 1〜3 の種類ごとに、記録が出るファイルと、1 か所だけを直して記録が出ないファイルの対を持つ。
2. The areka のテスト shall ファイルの種類ごとに、areka が読むキーを 1 つずつ書いた内容で、読まなかったキーの記録が 0 件になることを確かめる。
3. If 読み手が読むキーを足したのに、読むキーの判定に反映されていない, then the areka のテスト shall 失敗する。
4. The areka のテスト shall 検体の全部の `key,value` のファイル（areka がまだ読み込まない `balloonc5s.txt` の 2 個を含む。読み取りの処理に直に渡して確かめる）で読めない行と上書きされた行が 0 件であること、検体の `emo2` のシェルとバルーンでこの spec の warn が 0 件であることを確かめる。
5. The areka のテスト shall `dot_sakura` のシェル `sakura50` で、`patturn` の行が 1 件にまとまって記録されることを確かめる。
6. When 実装が着地する, the 開発者 shall 実機で、書き間違いを入れる → `reload` → `get_log` で見える → 直す → `reload` → 新しい記録が出ない、の順に確かめた結果を残す。

## 議題の結論

2026-12-23 に開発者が決めた。2.7 の番号と面のファイルの扱い、2.9・2.10、3.8 は、設計の議題で決めた。議題 1・5・8 は、出した推奨案を開発者が直した。

| # | 議題 | 結論 | 理由 | 要件 |
|---|---|---|---|---|
| 1 | 未対応のキーを見せるか | **ファイルごとに 1 行、「未対応 n 個」を info で残す**。推奨した「記録しない」は採らない | 正しく書いたのに効かないとき、理由が areka の未対応だと分かる。1 行なので、大きなゴースト（1 ファイル 126 行）でも埋もれない。info なので `get_log` の既定では見えず、標準出力とログのファイルで見える | 2.2・3.3・6.4 |
| 2 | `surfaces.txt` の知らない行 | ブレスの中のカンマを含む行と、知らない見出しを warn にする。`collision-sort,none` は知っている値とする | ukadoc は知らない行をコメントと定めるが、検体で当たったのは本物の書き間違い 12 行だけだった。`none` は ukadoc の既定値である | 3.1・3.2・3.4・3.5 |
| 3 | `descript.txt` の `//` | コメントと見て記録しない。読み方は変えない | 検体の 5 ファイルが使っている。SSP の扱いは測っていない | 1.4 |
| 4 | 古い綴り | 書き間違いと同じ warn にする | 効いていないことは同じで、見分ける資料が無い | 2.1 |
| 5 | 読み手がキーを足したときの守り | **テストを弱めない**。どの引き方で足しても、判定への反映漏れでテストが落ちる | 「未対応 n 個」を数えるには、読むキーを正しく知る必要がある。漏れると、読んでいるキーを未対応と数える。規模の見込み（7〜11 タスク）を超えてもよい | 2.3〜2.6・7.2・7.3 |
| 6 | 同じ記録が再び出る場面 | シェルの読み直しではゴーストの分が再び出てよい。スコープが増えただけのときは出さない | 前者は `balloon-directional-offset-keys` の設計と同じ扱い。後者では作者は何も読み直していない | 5.8・5.9 |
| 7 | `--offline-dump` の終了コード | 書き間違いのあるシェルで 0 が 1 に変わりうることを受け入れる。対象はシェルの 2 ファイルだけ | 今も読み込みの warn は 1 にする決まりである | 5.10・6.5 |
| 8 | 上限と、入力欄の面のファイル | 名指すのは 10 個まで。`balloonc*s.txt` は **`balloon-communicatebox` へ申し送る** | 検体の最多は 8 個。areka はまだ `balloonc*s.txt` を読まない | 4.4・対象のファイル |

読むキーの判定の置き場、ukadoc のキーの表の作り方、記録を出す所は設計で決める（`research.md` 9 節）。設定を検査する MCP のツールが要るかどうかは、この spec の実装の後で開発者に聞く。
