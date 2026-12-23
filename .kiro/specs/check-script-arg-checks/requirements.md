# Requirements Document

## Project Description (Input)

**誰の何が困っているか**: AI エージェントとゴーストを作る作者は、台本を再生する前に MCP のツール `check_script` で確かめる。`check_script` は `\!` について「その名前と第 1 引数を誰かが拾うか」までしか診ない。`\![change,ghost]`（名前なし）・`\![execute,install,path,a.nar]`（相対パス）・`\f[bold,abc]`（値の誤り）などは、再生すると警告が 1 行残るだけで何も起きないのに、`check_script` は診断を返さない。作者は「診断が出ない＝効く」と受け取り、再生してはじめて動かないことに気付く。

**今の状態**: 引数の誤りの判定は各機能の受け口の側にあり、`check_script` も strict の再生もその答えを使っていない。`check_script` と strict の再生は同じ見分けの点を通り、同じ台本に同じ答えを返すことをテストが固定している（`mcp-strict-errors`）。診ていないタグは `doc/ssp-mcp/areka-tools.md` の「⑷ 診ていないもの」に書いてある。

**何を変えるか**: brief の表の 10 のタグと `\![set,windowstate,…]` について、字面だけで決まる引数の誤りを `check_script` が返すようにする。判定は再生と同じものを使い、再生のときに受け口が残す記録は変えない。文書を実物に合わせる。あわせて、同じテストのファイルにある、ときどき赤になるテスト 1 本を直す（brief.md の件 2）。

## Introduction

`check_script` は、台本を再生せずに「areka で効かない箇所」を返す道具である。今は `\!` の名前と第 1 引数までしか診ず、後ろの引数の誤りは再生するまで分からない。本 spec は、字面だけで決まる引数の誤りを診断に足す。

例:

| 台本 | 再生で起きること | 今の `check_script` | 本 spec の後 |
|---|---|---|---|
| `\![change,ghost]` | 切替先の名前が無いので切り替わらない | 0 件 | `unreadable_argument` 1 件 |
| `\![move,abc,0]` | X を「動かさない」に置き換えて動く | 0 件 | `unreadable_argument` 1 件 |
| `\![set,windowstate,minimize]` | areka が未対応なので何も起きない | 0 件 | `ignored` 1 件 |

`check_script` と strict の再生は、同じ台本に同じ種類・文面で答える約束である（`mcp-strict-errors` の要件 2.7。テストが `areka-tools.md` の表を読んで両方を確かめている）。そのため、診断を足すと strict の記録も同じだけ増やすかどうかを決める必要がある（下の決定 A4）。

用語:

- **対象のタグ**: 要件 2 の表のタグ。
- **受け口**: 再生のときにタグを受け取って働く、各機能の処理。
- **引数の判定**: 受け口が再生で使う、引数を読んで受けるか断るかを決める処理。
- **診断**: `check_script` が返す 1 件（種類・位置・綴り・文面）。
- **strict の記録**: `strict` 真の台本の再生で、エラーログに残る 1 件。
- **⑶・⑷・⑺**: `doc/ssp-mcp/areka-tools.md` の同じ番号の節（診断の種類と文面・診ていないもの・strict の記録）。

### 決定（2026-12-23 の要件ディスカッション）

brief.md が決めていない点を、開発者が推奨案どおりに承認した。番号は `A<n>`。

| # | 議題 | 決めたこと | 理由 | 関わる要件 |
|---|---|---|---|---|
| A1 | spec を分けるか | 分けない。対象のタグを全部この 1 本で扱う | 棚卸60 の「分割なし」に従う。開く系の判定は、`\![open,readme,…]` の引数を除いて既に受け口の外にある（`crates/areka-session/src/readme/destination.rs` の `classify`）。受け口から取り出すのは `\![change,…]` の 2 つ・`\![open,readme,…]` の引数・`\![execute,install,…]` の余りの 4 か所 | 2 |
| A2 | 受け口の記録を保つ方法と、先にテストで固定するか | 判定を取り出す前に、`\![change,…]`・`\![open,readme,…]` の受け口と、`\![execute,install,…]` の余りの引数の、今の記録（水準・文・欄）をテストで固定する | 4 つの受け口の今のテストは、事象の名前・件数・水準を固定しているが、記録の文は固定していない | 5.2 |
| A3 | 置き換えて受けた引数・読み飛ばした引数・未対応の引数の種類 | 書き間違いは `unreadable_argument`、正典に在って areka が未対応のものは `ignored`。種類は増やさず、`unreadable_argument` の文面を 2 つ足す | ⑺ は `ignored` を「areka がまだ対応していないもので、台本の誤りではない」と定め、外して読んでよいと案内している。書き間違いを `ignored` にすると見落とされる。今の `unreadable_argument` の文面は「既定の値を使う」なので、何も起きないタグに使うと誤りになる | 1.2〜1.5 |
| A4 | strict の再生でも記録するか | 記録する。種類・位置・綴り・文面・順を `check_script` と同じにする | 記録しないと、`mcp-strict-errors` の要件 2.7 の約束と、⑶ の表を両方に当てるテストに例外が要る | 4 |
| A5 | 1 つのタグに誤りが 2 つ以上あるときの件数 | 種類と文面が同じ誤りは 1 件にまとめ、並びを固定する | 位置と綴りはタグ全体なので、分けても同じ診断が並ぶだけになる | 1.6 |
| A6 | brief の表より後に増えた `\!`（`\![call,ghost]`・`\![set,scaling]`・`\![set,alpha]`・`\![set,balloonoffset]` ほか） | 診ない。⑷ に名前を書く。判定を共有する `\![moveasync,…]` と `\![bind-noevent,…]` だけは対象に含める | brief の範囲を広げない。共有する 2 つは、同じ判定の答えをそのまま使える | 2.1・6.3 |
| A7 | `\![set,windowstate,…]` の第 3 引数以降の余り | 「一部を読まない」として診断する | brief は設計で決めるとしている。受け口の判定が余りを答えとして返しており、ほかのタグの余りと同じに扱える | 2.1 |
| A8 | 「未対応」と呼ぶ範囲 | ukadoc に在る語だけを「未対応」とし、知らない語は書き間違いとする | 広く未対応にすると、打ち間違いを見落とす | 1.5・2.1・2.4 |
| A9 | 実機での確かめ | 置かない | 答えは文字だけで画面は変わらず、決定論テストで確かめられる | 7 |

## Boundary Context

- **In scope**:
  - 対象のタグの、字面だけで決まる引数の誤りの診断。
  - 同じ誤りを strict の再生でも記録すること。
  - 受け口の記録を変えずに、再生と検査が同じ引数の判定を使うこと。
  - ⑶・⑷・⑺ の更新と、決定論テスト。
  - ときどき赤になるテスト `omitted_or_matching_name_answers_with_the_running_ghost` の直し（brief.md の件 2）。
- **Out of scope**:
  - 台本の再生のしかたを変えること。引数の読み方・置き換える値・断る条件は今のままにする。
  - 画面の状態・シェルの中身・ファイルの有無・動いているゴーストで決まる誤り（要件 3）。
  - 受け手の表（`ConsumerLedger`）に行を足すこと。
  - 影響の段（`script-impact-tiers`）・`%` の変数・切替の後ろの `\s`／`\b`・`\![raise]` で呼んだ先の台本・設定ファイルの検査（`config-parse-diagnostics`）。
  - 未対応の引数（`minimize`・更新オプションなど）を実装すること。
- **Adjacent expectations**:
  - `mcp-author-tools`（完了）の、検査と再生の扱いを一致させる約束・再生しないと決まらないことは診ない約束と、`mcp-strict-errors`（完了）の、`check_script` と strict の記録を同じ集まりにする約束を、本 spec の後も保つ。
  - `stay-on-top-directives`（完了）は `\![set,windowstate,…]` の第 2 引数の診断を本 spec へ申し送った。`tasktray-minimize` が `minimize` に対応するときは、同 spec が `minimize` の診断を外す。
  - `script-impact-tiers`・`range-choice-tag`・`font-size-keywords`・`mcp-shiori-query` は同じファイルを触るので、同じウェーブに置かない。

## Requirements

### Requirement 1: 引数の誤りの診断

**Objective:** As a AI エージェントとゴーストを作る作者, I want 拾われた後の引数の誤りも `check_script` が返すこと, so that 台本を再生する前に、動かない引数を直せる

#### Acceptance Criteria

1. When 台本が対象のタグを含み、その引数に字面だけで決まる誤りがある, the areka shall `check_script` の答えに、そのタグの位置と綴りを持つ診断を返す。
2. If 引数の誤りのせいで再生がそのタグの働きを何も行わない, then the areka shall 種類 `unreadable_argument`・文面 `the argument is missing or unreadable; playback ignores this tag` の診断を返す（以下「断り」）。
3. If 再生が、読めない引数を既定の値に置き換えてタグを働かせる, then the areka shall 種類 `unreadable_argument`・今ある文面 `the argument is missing or unreadable; playback uses the default value` の診断を返す（以下「置き換え」）。
4. If 再生が、引数の一部を使わずにタグを働かせる, then the areka shall 種類 `unreadable_argument`・文面 `part of the arguments is unknown or unused; playback ignores that part` の診断を返す（以下「一部を読まない」）。
5. If 引数が正典（ukadoc）に在る書き方で、areka が未対応のためタグの全部か一部が働かない, then the areka shall 1.2・1.4 の代わりに、種類 `ignored`・今ある文面 `areka accepts this but it has no effect yet` の診断を返す（以下「未対応」）。
6. When 1 つのタグに誤りが 2 つ以上ある, the areka shall 種類と文面の組ごとに診断を 1 件だけ返し、組が 2 つ以上あるときは「断り」「置き換え」「一部を読まない」「未対応」の順に並べる。
7. When 対象のタグの引数に誤りが無い, the areka shall そのタグに引数の診断を返さない。
8. If `\!` の名前と第 1 引数の組を誰も拾わない, then the areka shall 今と同じ `unknown_command` だけを返し、引数の診断を足さない。
9. The areka shall 診断の種類を今の 7 つのまま増やさず、対象のタグの引数の誤りのほかの診断（⑶ の 1〜17 行目。13 行目の `\f` の値の誤りを除く）を変えない。
10. While `check_script` を処理している, the areka shall ゴーストに何もさせず、10 秒の上限の中で答える（足す計算の量は台本の長さに比例する）。

### Requirement 2: 対象のタグと誤り

**Objective:** As a AI エージェントとゴーストを作る作者, I want どのタグのどの誤りが診断されるかが決まっていること, so that 診断が出ないときに、どこまで確かめられたのかが分かる

#### Acceptance Criteria

1. The areka shall 次の表の「誤り」の欄のとおりに診断を返し、「出ない台本」には引数の診断を返さない。

   | # | タグ | 誤り（要件 1 の呼び名: 場合と例） | 出ない台本の例 |
   |---|---|---|---|
   | 1 | `\![move,…]`・`\![moveasync,…]` | 置き換え: 読めない座標・時間・動き方、知らない参照点の語（`\![move,abc,0]`・`\![move,0,0,abc]`）<br>一部を読まない: 知らないキー・知らない `--option`・`--` の無い引数・重なったキー・`--easing` と一緒に書いて使われない `--ease`（`\![move,--X=1,--foo=2]`） | `\![move,10,20]`・`\![move,--X=10]`・`\![moveasync,cancel]` |
   | 2 | `\![set,zorder,…]` | 断り: 読めない要素・数だけの要素と `s`／`b` 付きの要素の混在・同じ窓の重なり・要素が 2 個未満（`\![set,zorder,0]`・`\![set,zorder,0,x]`） | `\![set,zorder,0,1]` |
   | 3 | `\![bind,…]`・`\![bind-noevent,…]` | 断り: カテゴリが無い・パーツを書いたのに値が `1`・`0`・空のどれでもない（`\![bind]`・`\![bind,服,帽子,2]`） | `\![bind,服,帽子,1]`・`\![bind,服,帽子]`・`\![bind,服]` |
   | 4 | `\f[…]` | 断り: キーは知っているが値が受け付けられない（`\f[bold,abc]`・`\f[bold]`・`\f[color,notacolor]`・`\f[height,0]`） | `\f[bold,1]`・`\f[color,red]`・`\f[height,-5]` |
   | 5 | `\_l[x,y]` | 置き換え（その軸を省いたのと同じ＝動かさない）: 読めない座標・寄せの語の軸違い（`\_l[abc,0]`・`\_l[centery,0]`） | `\_l[10,20]`・`\_l[,@1em]`・`\_l[centerx,centery]` |
   | 6 | `\![updatebymyself]`・`\![update,…]`・`\![updateother,…]` | 断り: 知らない対象・対象なし・読めない引数・知らない `--option=`（`\![update,foo]`・`\![update]`・`\![updateother]`・`\![update,ghost,--option=zzz]`）<br>一部を読まない: 知らない `--名前=`（`\![updateother,--shell=A,--foo=B]`）<br>未対応: 更新オプション・`platform`・`--plugin=`・`--headline=`・`--language=`（`\![updatebymyself,checkonly]`・`\![update,ghost+platform]`・`\![updateother,--plugin=P]`） | `\![updatebymyself]`・`\![update,ghost+shell]`・`\![updateother,--shell=A]` |
   | 7 | `\![execute,install,…]` | 断り: `path` でも `url` でもない・パスが空か相対・URL が空か `http(s)://` で始まらない・知らない種別（`\![execute,install]`・`\![execute,install,path,a.nar]`）<br>一部を読まない: パスか種別より後ろの引数（`\![execute,install,path,C:/a.nar,x]`）<br>未対応: 種別 `feed`・`homeurl`・`ical`・`ssf` | `\![execute,install,path,C:/a.nar]`・`\![execute,install,url,https://h/a.nar]` |
   | 8 | `\![change,ghost,…]` | 断り: 名前が無い・空（`\![change,ghost]`）<br>一部を読まない: 知らない option（`\![change,ghost,B,--option=foo]`） | `\![change,ghost,B]`・`\![change,ghost,B,--option=raise-event]`・`\+`・`\_+` |
   | 9 | `\![change,shell,…]`・`\![change,balloon,…]` | 断り: 名前が無い・空（`\![change,shell]`）<br>一部を読まない: 知らない option。バルーンでは `--option=raise-event` も含む（`\![change,balloon,Y,--option=raise-event]`） | `\![change,shell,B,--option=raise-event]`・`\![change,balloon,Y]` |
   | 10 | `\![open,file\|browser\|explorer\|editor\|mailer,…]`・`\![open,readme,…]`・`\j[…]` | 断り: 引数が無い・空、`\j` の知らない形の ID、`explorer` と `readme` の知らない種類（`\![open,file]`・`\j[nope]`・`\![open,explorer,foo,x]`・`\![open,readme,foo]`）<br>未対応: ukadoc に在る種類を書いた `\![open,readme,種類,名前]`、`explorer` の種類 `headline`・`plugin`（`\![open,readme,ghost,X]`） | `\![open,readme]`・`\j[http://a/]`・`\![open,explorer,ghost,X]` |
   | 11 | `\![set,windowstate,…]` | 断り: 第 2 引数が無い・空・知らない語・大文字の混じった綴り（`\![set,windowstate]`・`\![set,windowstate,StayOnTop]`）<br>一部を読まない: 第 3 引数以降の余り（`\![set,windowstate,stayontop,1]`）<br>未対応: `minimize` | `\![set,windowstate,stayontop]`・`\![set,windowstate,!stayontop]` |

2. The areka shall 引数に誤りがあるかどうかを、再生でそのタグを受け取る受け口が使う引数の判定の答えで決める。検査だけが断る・検査だけが通す、のどちらも 0 件にする。ただし、再生のときの状態によって答えが変わる引数は、要件 3 に従って診断しない。
3. The areka shall 再生が記録も残さずに受け入れる引数（例: `\![move]` の 7 欄目以降、`\![open,editor]` の表示行、`\![bind,服,,x]` の値）に、診断を返さない。ただし表の 11 行目の余りは、受け口が記録を残すので診断する。
4. If 受け口の引数の判定がタグの全部を断る, then the areka shall 「断り」と「未対応」のどちらか 1 件だけを返し、判定が断る理由にした語が ukadoc に在って areka が未対応なら「未対応」、それ以外なら「断り」とする。`\![updateother,…]` に使える対象が 1 つも無いときは、引数が 1 つ以上在り、その全部が ukadoc に在る未対応の指定なら「未対応」、それ以外（例: `\![updateother,--plugin=P,--foo=B]`）なら「断り」とする。

### Requirement 3: 字面で決まらないことを診ない

**Objective:** As a AI エージェントとゴーストを作る作者, I want 確かめられない引数に「誤り」と答えないこと, so that 正しい台本を、誤った診断のために書き直さずに済む

#### Acceptance Criteria

1. The areka shall 次の誤りに診断を返さない。
   - 切替先・着せ替え・開く先の名前が実在しない。
   - `\![set,zorder,…]` の窓が今は無い、または先に指定した別の組と窓が重なる。
   - `\![move,…]` の基準にしたゴーストが動いていない。
   - ファイル・フォルダ・URL の先が無い。
   - 読み取り専用で動いているために断られる。
2. If `\f[height,…]` の相対の大きさ（`+N`・`-N`）が、その時の文字の大きさによって 0 以下にも正にもなる（例: `\f[height,-20]` は、文字の大きさが 12 なら効かず、30 なら効く）, then the areka shall 診断を返さない。どの大きさでも受け付けられない値（`0`・数として読めない語）には診断を返す。
3. If `\_l[x,y]` の数は読めるが、その時の文字の大きさや位置によって結果が有限の数でなくなる, then the areka shall 診断を返さない。

### Requirement 4: strict の再生との一致

**Objective:** As a strict で台本を流す AI, I want strict の記録も同じ引数の誤りを同じ言葉で知らせること, so that `check_script` で確かめても、再生してから確かめても、同じ答えを得られる

#### Acceptance Criteria

1. When strict の台本の再生が、引数に誤りのある対象のタグに届いた, the areka shall `check_script` の診断と同じ種類・位置・綴り・文面・件数の strict の記録を残す。
2. When 台本が ⑺ の 5 つの条件（切替が無い・`\e` の後ろに誤りが無い ほか。名前が無くて断られる切替も切替に数える）を満たす, the areka shall 引数の誤りを含めて、strict の記録と `check_script` の診断を同じ集まり・同じ順にする。
3. While `strict` が偽か省略, the areka shall 引数の誤りの strict の記録を残さない。
4. The areka shall strict の再生でも、要件 3 の誤りを引数の誤りとして記録しない。
5. While 宛先のゴーストが窓を持たない, the areka shall `check_script` と strict の再生のどちらでも、引数の誤りを同じように返し、記録する。

### Requirement 5: 再生と受け口の記録を変えない

**Objective:** As a ログを読む作者と開発者, I want 診断が増えても再生の結果と今の警告が変わらないこと, so that ログで動きを追う今のやり方がそのまま使える

#### Acceptance Criteria

1. The areka shall 対象のタグを再生したときの働き（送る要求・置き換える値・断る条件）と、受け口が残す記録（件数・水準・文・欄）を、本 spec の前と同じにする。
2. The areka の決定論テスト shall 判定を受け口から取り出す前に、`\![change,ghost,…]`・`\![change,shell|balloon,…]`・`\![open,readme,…]` の受け口が引数の誤りで残す記録と、`\![execute,install,…]` の受け口が余りの引数で残す記録の水準・文・欄を固定し、取り出した後も書き換えずに緑のままとする。
3. The 受け口の記録を固定している今のテスト shall 書き換えずに緑のままとする。

### Requirement 6: 文書を実物に合わせる

**Objective:** As a MCP を使う AI エージェントと作者, I want 文書が今診ていることと診ていないことを正しく書いていること, so that 診断 0 件の意味を取り違えない

#### Acceptance Criteria

1. The `doc/ssp-mcp/areka-tools.md` shall ⑶ の文面の表に要件 1.2・1.4 の文面を足し、診ることの表に、要件 2 の表の誤りを「出る台本」「出ない台本」付きの行で足す。13 行目の「値の誤りは診ない」と、「出ない台本」の `\f[bold,abc]` を除く。
2. The `doc/ssp-mcp/areka-tools.md` shall ⑷ から、本 spec で診るようになった引数を除き、要件 3 の「診ない」場合と、名前が無くて断られる切替の後ろの `\s`・`\b` も診ないことを書く。
3. The `doc/ssp-mcp/areka-tools.md` shall ⑷ に、受け手はあるが引数を診ない `\!` を、受け手の表と過不足なく並べる。台本に `\!` で書けない内部用の名前と、引数を取らないタグは除く（例: `\![call,ghost]`・`\![set,scaling]`・`\![set,alpha]`・`\![reset,zorder]` など）。
4. The `doc/ssp-mcp/areka-tools.md` shall ⑺ の検出点の表に引数の誤りの行を足し、「strict の記録は書かない所」の表から `\f` の値の誤りの行を除く。5 つの条件には、名前が無くて断られる切替も切替に数えることを書く。`ignored` の説明は、引数の「未対応」にも当てはまる文にする。

### Requirement 7: 決定論テスト

**Objective:** As a 開発者, I want 診断と再生の一致がテストで固定されていること, so that 受け口の引数の読み方を変えたときに、診断とのずれに赤で気付ける

#### Acceptance Criteria

1. The areka の決定論テスト shall 要件 2 の表の誤りの場合ごとに、診断が出る台本と出ない台本を 1 つ以上確かめる。
2. The areka の決定論テスト shall 要件 2 の表のタグごとに、同じ台本を再生し、「断り」の台本ではそのタグの働きが起きず、「出ない台本」では起きることを確かめる（例: 切替の要求が送られない・送られる、文字の見た目が変わらない・変わる）。
3. The areka の決定論テスト shall ⑶ の表の足した行について、今の行と同じく、種類と文面を文書の表と突き合わせ、strict の再生で「出る台本」に記録が残り「出ない台本」に残らないことを確かめる。
4. The areka の決定論テスト shall ⑺ の検出点の表と実装の一致を、足した行を含めて確かめる。
5. The areka の決定論テスト shall 引数の誤りとほかの誤りを混ぜた台本で、要件 4.2 の一致を確かめる。
6. The areka の決定論テスト shall 要件 3 の各場合で診断が 0 件であることを確かめる。
7. The 今のテスト shall 本 spec が答えを変えるもの（`\f` の値の誤りを診ないと確かめている箇所と、⑶・⑺ の行の数）のほかは、期待を変えずに緑のままとする。

### Requirement 8: ときどき赤になるテストを直す（件 2）

**Objective:** As a 開発者, I want `check_script` の宛先のテストが負荷によらず同じ結果になること, so that 赤を見たときに、回し直さずに本物の誤りとして調べられる

#### Acceptance Criteria

1. When 別のスレッドの答えが、テストがその場の答えを読む前に届いた, the テスト `omitted_or_matching_name_answers_with_the_running_ghost` shall 後から届いたときと同じく緑になる。
2. The 同じテスト shall 名前を省いたときと当たる名前を渡したときに、起動中の 1 体へ解決され、そのゴーストの名前を添えた答えが届くことを、今と同じく確かめる。
3. If 名前を省いた呼び出しか当たる名前の呼び出しが `NG:` で断られる、または答えが届かない, then the 同じテスト shall 赤になる。
4. The 同じ補助を使うほかのテスト（ゴーストが居ない・違う名前） shall `NG:` の文言と、その答えがゴーストの名前を伴わないことを確かめ続ける。
5. The 直し shall 待つ時間を延ばさず、失敗したテストを回し直さず、`check_script` の本番の振る舞いを変えない。
