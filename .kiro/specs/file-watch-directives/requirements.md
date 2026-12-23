# Requirements Document

## Project Description (Input)

- **困っている人**:
  - ほかのアプリが書くファイルの変化に反応したいゴーストの作者。台本に `\![execute,filewatch,…]` を書いても、areka では何も起きない。
  - 「悪役令嬢クローディア」（検体 `claudia`）の利用者。Claude Code の返事待ちや作業の終わりを知らせる機能が、areka では動かない。
- **今の状況**（main `e501787`）:
  - `\![execute,filewatch]` は、出どころで実行を制限するタグの表に「未実装」の行があるだけである。`\![cancel,filewatch]` と 2 つのイベントは、どこにも無い。
  - ファイルの変化を OS から受け取る仕組みが areka に無い。
- **変えたいこと**:
  - 台本で指定したファイルかフォルダが変わると、正典の名前と Reference でイベントが届き、返った台本が再生される。
  - 見張りを始められないときと続けられなくなったときに、理由がイベントで届く。
  - ゴーストの終了と切り替えで、見張りが全部解かれる。
- 詳細は同じフォルダの `brief.md`。

## Introduction

`\![execute,filewatch,パス,…]` は、ファイルかフォルダの見張りを始めるタグである。変わるたびに、ゴーストの SHIORI へイベントが届く。ファイルの中身を読むのは SHIORI で、areka は変わったことだけを知らせる。

例を 2 つ挙げる。

- `\![execute,filewatch,config.json,--async=OnConfigChanged]` を実行すると、`ghost/master/config.json` が書き換わるたびに `OnConfigChanged` が届く。
- クローディアは起動の台本で `C:/Users/<名>/.claude/sessions` のフォルダと、その中のセッションごとのファイルに見張りを立てる。Claude Code が返事待ちになるとセッションのファイルが書き換わり、`OnClaudeCodeFile` の返事でクローディアが声をかける。

### 正典から分かっていること

2026-12-23 に ukadoc を引き直した。4 項目とも読めた（対応: SSP 2.8.91）。

| 項目 | 書いてあること（原文） |
|---|---|
| [`\![execute,filewatch,…]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-execute-filewatch) | 「監視を始められなかった場合や、監視中に監視先のディレクトリが無くなった場合はOnExecuteFileWatchFailureで通知され、その監視は終わる。」「変化が止まなくても、最初の変化から指定時間の3倍が経てば通知する。省略時は500。0を指定すると待たずに通知する。」「同じパスをもう一度指定すると、以前の指定は置き換えられる。監視はゴーストの終了時にすべて解除される。」 |
| [`\![cancel,filewatch,パス]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-cancel-filewatch) | 「パスは監視を始めたときと同じ場所を指すように指定する。該当する監視が無い場合は無視される。」 |
| [`OnExecuteFileWatchChange`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnExecuteFileWatchChange) | Reference0「--asyncで指定した文字列そのもの（無ければ空）」・1「指定したパスの文字列そのもの」・2「変化の種類」・3「監視しているファイルまたはディレクトリのフルパス」 |
| [`OnExecuteFileWatchFailure`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnExecuteFileWatchFailure) | Reference0・1 は同じ・2「失敗の理由」（`notauthorized`・`invalid`・`notfound`・`limit`） |

`brief.md` の要旨と食い違う記述は無い。`brief.md` に無く、要件に関わる記述は次の 3 つである。

- 「存在しないパスはファイルとして監視される」。フォルダとして見張るには、実行のときにフォルダが在る必要がある。
- `notfound` には「監視を始められない」場合も入る。
- 見張っているフォルダが無くなったときは、`OnExecuteFileWatchChange` の `deleted` と `OnExecuteFileWatchFailure` の `notfound` の両方に当てはまる。どちらが届くのか、両方なら順はどうかは書かれていない（下の A3）。

### コードと検体から分かったこと

- **更新の後に `OnBoot` は届かない**。ネットワーク更新で起こし直したゴーストには `OnUpdateComplete` などが起動の知らせとして届き、返事が無くても `OnBoot` へ進まない（`crates/areka-kanade/src/schedule/boot.rs`）。`\![reload,ghost]` の後は、起動の知らせが 1 つも届かない（完了 `areka-P0-mcp-reload` の要件 3.3）。
- **クローディアは `OnBoot`・`OnGhostChanged`・`OnGhostCalled` で見張りを立てる**。`OnUpdateComplete` では立てない。立て直しは、メニューの「見張りを立て直す」でもできる。
- **クローディアは、見張りの返事が台詞の途中に割り込むことを前提にしている**。辞書の説明に「話している最中に割り込むことがある」とあり、話すことが無い返事の先頭に `\C` を付ける。
- **クローディアは、知らせを受けるたびに同じファイルを読む**。読むだけで変化とみなすと、知らせが止まらなくなる。

### 用語

- **見張り**: `\![execute,filewatch,…]` で始めた 1 件の監視。ファイルの見張りとフォルダの見張りがある。
- **置き場**: ファイルの見張りでは、そのファイルを置くフォルダ。フォルダの見張りでは、そのフォルダ自身。
- **変化のイベント**: `OnExecuteFileWatchChange`、または `--async` で名付けたイベント。
- **失敗のイベント**: `OnExecuteFileWatchFailure`、または `--async` の名前の後ろに `Failure` を付けたイベント。
- **待ち時間**: `--debounce` のミリ秒。
- **外部扱いの台本**: 完了 `areka-P0-script-security-level` が決めた語。SHIORI の応答が `SecurityLevel: external` を持つ台本などを指す。MCP から届いた台本は含まない。

### 決めたこと（2026-12-23 の要件の話し合い）

`brief.md` と正典だけでは決まらない点を、開発者の承認で次のように決めた。各要件では【A1】のように印を付ける。「測る」の欄が ○ のものは、SSP で測って確かめる。**この文書を書いた環境（Linux）では SSP も areka も動かせず、どれも確かめていない。**

| # | 決めること | 答え | 理由 | 測る |
|---|---|---|---|---|
| A1 | ネットワーク更新・`\![reload,ghost]`・`\![reload,shiori]` で見張りを引き継ぐか | 解く | `brief.md` の推奨。クローディアの辞書は、辞書を読み直したら立て直すよう書いている（ネットワーク更新には触れていない）。推奨の前提だった「更新の後に `OnBoot` が届く」は成り立たない。クローディアは更新の後、メニューで立て直すか起動し直すまで見張らない。SSP で測り、更新の後も見張りが続くなら、**ネットワーク更新のときだけ**引き継ぐ形へ変える（要件 7.5・7.11） | ○ |
| A2 | 台詞の再生中に変化が届いたとき | 待たずに送り、返った台本で今の台詞を置き換える | クローディアの辞書の前提。`\![raise]` の返事とも同じ | ○ |
| A3 | 置き場が無くなったとき | 変化のイベント（`deleted`）、失敗のイベント（`notfound`）の順に両方を送る。待ち時間は待たない。名前の変更と移動は、その後に中で変化が起きたときに気づいて同じように送る | 正典の 2 つの記述を両方とも満たす。Windows は、見張っているフォルダ自身の名前の変更を知らせない | ○ |
| A4 | 見張れる置き場の数の上限 | areka 全体で 63 | 正典と同じ数なら、SSP で動く台本は areka でも動く | − |
| A5 | ネットワークのフォルダと取り外せるドライブ | 種類では断らない。始められなければ `notfound` | 正典の「監視を始められない」に当たる | − |
| A6 | 見張れる場所を絞るか | 絞らない | `brief.md` の推奨。SHIORI は同じ場所をすでに読める | − |
| A7 | 待つ間に種類の違う変化が続いたときの Reference2 | 前に知らせたときと今とで、ファイルが在るかどうかを比べて決める | 消して作り直す保存の仕方でも、作者が受け取るのは `modified` になる | ○ |
| A8 | 前のイベントの返事を待つ間に変化が続いたとき | 返事が届いた後に 1 回にまとめて送る | 書き込みの多いファイルで、送る順番を待つイベントが増え続けるのを防ぐ。`--debounce=1` でも同じように溜まるので、どの待ち時間にも当てる | ○ |
| A9 | 読めない `--debounce` と知らないオプション | 500 を使う。知らないオプションは読み飛ばす。どちらも警告を記録する | 失敗の理由 `invalid` は「パスが指定されていない」だけなので、イベントにはしない | ○ |
| A10 | 外部扱いの台本の `\![cancel,filewatch,…]` | 実行する | 正典が禁じるのは `\![execute,filewatch]` だけ | − |
| A11 | イベントに付ける `SenderType` と `SecurityLevel` | `internal` と `local`。`notauthorized` だけは `internal` と `external` | areka の中で起きたイベントだから。`notauthorized` は、外部扱いの台本の `\![raise]` と同じく安全度を上げない | ○ |
| A12 | 置き換えたとき・解いたときの、まだ知らせていない変化 | 捨てる | 古い指定のイベントが、解いた後に届くのを防ぐ | − |
| A13 | Reference3 の書き方 | 区切りは `\`。`.` と `..` は残さない。大文字と小文字は台本の綴りのまま | Windows のふつうの書き方 | ○ |
| A14 | 終了や切り替えの途中に起きた変化 | 送らずに記録する。送り直さない | `\![raise]` と同じ扱い | − |
| A15 | 失敗のイベントに返った台本を、いつ再生するか | 今の台詞が終わってから | 完了 `other-ghost-talk` の失敗のイベントと同じ扱い。すぐ置き換えると、見張りを始めるタグを書いた台本そのもの（クローディアなら起動の挨拶）が途中で切れる | ○ |
| A16 | 入れ替えるフォルダを、ほかのゴーストが見張っているとき | 見張りを先に閉じて入れ替えを優先し、見張っていたゴーストには置き場が無くなったときと同じ知らせを送る | 開いた見張りが残ると、上書きインストールが失敗するおそれがある | − |
| A17 | 交代モードで、隠れているゴーストの台本が順番待ちのとき | 変化のイベントは送らずに記録し、後から送らない。失敗のイベントは送る | 今の交代モードの決まりに合わせる。失敗は 1 度しか起きず、逃すと見張れていないことに気づけない | − |

SSP で測るだけの項目がもう 1 つある。

- **B1**: フォルダの見張りで、下のフォルダの中だけが変わったとき。Windows は、中のファイルが増減した下のフォルダを「更新された」と知らせることがある。正典の文のとおり知らせない、と決めておく（要件 2.7）。

## Boundary Context

- **In scope**:
  - `\![execute,filewatch,…]`（`--async`・`--debounce`）と `\![cancel,filewatch,…]`。
  - 変化のイベントと失敗のイベント（理由 4 つ）。返った台本の再生。
  - 外部扱いの台本を断ること（制限の表の行を働かせる）。
  - ゴーストの終了・切り替え・起こし直しでの片付け。
  - 台本の検査（MCP の `check_script`）での扱い、互換の記録、決定論テスト、SSP での測り、クローディアでの実機の確かめ。
- **Out of scope**:
  - 同じ版で増えたほかのタグ（`\![execute,schedule-add]`・`\![execute,schedule-delete]` など）。
  - 見張ったファイルの中身を読むことと、フォルダの中のどのファイルが変わったかを知らせること。
  - 台本の出どころの判定の仕組みを変えること。
  - OS が変化を知らせてこない場所（一部のネットワークのフォルダなど）を、一定の間隔で調べて補うこと。
  - 見張っている取り外せるドライブを、Windows の「安全な取り外し」に応じて手放すこと。見張りの間は「使用中」と断られることがある（未確認）。
  - 見張っている場所より上のフォルダの名前の変更。見張りの間は Windows が断ることがある（未確認）。
  - クローディアの同じ機能が使うほかのタグ（`\![timerraise]`・音・通知領域のアイコン）。
  - 網羅台帳の目録に項目を足すこと（`ukadoc-catalog-refresh`）。
- **Adjacent expectations**:
  - `areka-P0-script-security-level`（完了）: 制限の表は 5 行のまま増やさない。MCP の台本は Owned SSTP と同じ扱いなので、見張りを始められる。
  - `sakura-raise-directive`（完了）: 台本が名付けたイベントの送り方と、送れない場面の決まりに合わせる。
  - `other-ghost-talk`（完了）: 失敗のイベントに返った台本の再生の仕方を合わせる（A15）。
  - `sakura-time-critical`: タイムクリティカルセクション（`\t`）の間に止めるのはマウスのイベントだけなので、見張りのイベントは止めない。
  - `check-script-arg-checks`: 対象のタグの表に `filewatch` は無く、引数を診ない。ファイルやフォルダが無いことも診断しない。`doc/ssp-mcp/areka-tools.md` の「診ていないもの」の一覧を受け手の表と合わせる決まりがあるので、後から着地する側が行を足す。
  - `master-folder-resolve`: 相対パスの基準は、その決まりで選ばれた master フォルダとする。着地の前は `ghost/master` である。
  - `script-impact-tiers`: `\![execute,filewatch]` を影響の段「高」の候補に挙げている。段による扱いは向こうが決め、本 spec では断らない。
  - `timer-raise-directives`: 正典は、時間の予約だけを「ネットワーク更新後も引き継がれる」と書く。見張りの扱い（A1）が予約と違ってもよい。
  - `ukadoc-catalog-refresh`: 網羅台帳の行は、後から着地する側が書く。

## Requirements

### Requirement 1: 見張りを始める

**Objective:** As a ゴーストの作者, I want 台本でファイルかフォルダの見張りを始められること, so that ほかのアプリが書くファイルの変化に、辞書だけで反応できる

#### Acceptance Criteria

1. When 台本の再生が `\![execute,filewatch,パス,…]` に達し、パスが在るフォルダを指している, the areka shall そのフォルダの見張りを始める。
2. When 台本の再生が `\![execute,filewatch,パス,…]` に達し、パスがフォルダでなく、置き場が在る, the areka shall そのパスをファイルとして見張り始める。ファイルがまだ無くてもよい。
3. When パスが相対パスである, the areka shall その台本を再生しているゴーストの master フォルダからの相対パスとして読む。
4. The areka shall 見張れる場所を、ゴーストのフォルダの中に限らず、パスの場所やドライブの種類で断らない。【A5・A6】
5. When 同じゴーストが見張り中の場所をもう一度指定した, the areka shall 前の指定（`--async`・`--debounce`・パスの文字列）を新しい指定に置き換え、1 つの変化を 1 回だけ知らせる。
6. The areka shall 区切りの `/` と `\`・大文字と小文字・末尾の区切り・`.` と `..`・相対パスと絶対パスの書き方だけが違うパスを、同じ場所とみなす。
7. When 2 体のゴーストが同じ場所を見張っている, the areka shall 見張りをゴーストごとに持ち、それぞれの指定でそれぞれのゴーストに知らせる。
8. The areka shall 台本の再生を、見張りの開始や解除を待つために止めない。
9. When 見張りを始めた, the areka shall 始めた時点の状態を変化として知らせない。
10. If `--debounce` の値が 0 以上の整数として読めない, then the areka shall 待ち時間を 500 ミリ秒とし、警告を記録する。【A9】
11. If 知らないオプションが書かれている, then the areka shall そのオプションを読み飛ばして見張りを始め、警告を記録する。【A9】

### Requirement 2: 変化とみなすもの

**Objective:** As a ゴーストの作者, I want どの変化が、どの種類で届くかが決まっていること, so that 届いた種類だけを見て、次にすることを選べる

#### Acceptance Criteria

1. When 見張っているファイルの中身が書き換えられた, the areka shall 種類 `modified` の変化として扱う。
2. When 見張っているパスに、無かったファイルが現れた（名前の変更や移動で現れたときを含む）, the areka shall 種類 `created` の変化として扱う。
3. When 見張っているファイルが無くなった（名前の変更や移動で無くなったときを含む）, the areka shall 種類 `deleted` の変化として扱い、見張りを続ける。
4. When 1 回にまとめて知らせる, the areka shall 前に知らせたとき（まだ知らせていなければ見張りを始めたとき）と今とを比べ、在ったものが在れば `modified`、無かったものが在れば `created`、在ったものが無ければ `deleted` とする。【A7】
5. If 1 回にまとめる間にファイルが現れて消え、前も今も無い, then the areka shall 知らせない。【A7】
6. When 見張っているフォルダの直下で、ファイルの作成・削除・名前の変更・更新か、フォルダの作成・削除・名前の変更が起きた, the areka shall 種類 `changed` の変化として扱う。
7. If 見張っているフォルダの下のフォルダの中だけが変わった, then the areka shall 知らせない。【B1】
8. If 見張っているファイルや、見張っているフォルダの直下のファイルが読まれただけである, then the areka shall 変化として扱わない。
9. If 変化が多すぎて OS が一部を知らせられなかった, then the areka shall 見張りを続け、フォルダなら `changed` を、ファイルなら 2.4 の比べで決めた種類を、まとめて 1 回知らせる。

### Requirement 3: 続く変化を 1 回にまとめる

**Objective:** As a ゴーストの作者, I want 書き込みの途中の細かい変化が 1 回の知らせになること, so that 書きかけのファイルを何度も読まずに済む

#### Acceptance Criteria

1. When 変化が起き、その後の待ち時間の間に次の変化が無い, the areka shall その待ち時間が過ぎた時点で 1 回だけ知らせる。
2. When 待ち時間が過ぎる前に次の変化が起きた, the areka shall 最後の変化から待ち時間を数え直す。
3. If 変化が止まないまま、最初の変化から待ち時間の 3 倍が過ぎた, then the areka shall その時点で 1 回知らせ、その後の変化は新しいまとまりとして数える。
4. When `--debounce` が省かれている, the areka shall 待ち時間を 500 ミリ秒とする。
5. When `--debounce=0` が指定されている, the areka shall 変化を待たずに知らせる。
6. While その見張りの、前に送った変化のイベントの返事が届いていない, the areka shall 続く変化を溜め、返事が届いた後に 1 回にまとめて知らせる。【A8】
7. The areka shall 待ち時間を見張りごとに数え、別の見張りの変化で延ばさない。

### Requirement 4: 変化のイベント

**Objective:** As a ゴーストの作者, I want 正典と同じ名前と Reference で変化が届くこと, so that SSP 向けに書いた辞書を直さずに使える

#### Acceptance Criteria

1. When 変化を知らせる, the areka shall 見張りを始めたゴーストの SHIORI へ、変化のイベントを GET で 1 回送る。
2. When `--async` の文字列が `On` で始まる, the areka shall その文字列を変化のイベントの名前にする（4.14 の場合を除く）。
3. When `--async` が無い、または `On` で始まらない, the areka shall 変化のイベントの名前を `OnExecuteFileWatchChange` にする。
4. The areka shall Reference0 に `--async` の文字列をそのまま入れ（4.14 の場合を除く）、無ければ空にする。
5. The areka shall Reference1 に、台本でパスとして渡された文字列を、相対パスや区切りを書き換えずに入れる。
6. The areka shall Reference2 に要件 2 の種類を入れる。
7. The areka shall Reference3 に、見張っているファイルかフォルダのフルパスを入れる。区切りは `\` とし、`.` と `..` を残さない。【A13】
8. The areka shall 変化のイベントに `SenderType: internal` と `SecurityLevel: local` を付ける。【A11】
9. When SHIORI が台本を返した, the areka shall `\![raise]` の返事と同じ決まりで再生する。台詞の再生中なら今の台詞を置き換える。【A2】
10. If SHIORI が台本を返さなかったか、空の値を返した, then the areka shall 今の台詞・表情・窓の位置を変えない。
11. While タイムクリティカルセクションの間・クリック待ち・選択肢の表示中である, the areka shall 変化のイベントを止めずに送る。
12. While ゴーストの終了か切り替えが進んでいる（今の台詞の終わりを待っている間を含む）, the areka shall 変化のイベントと失敗のイベントを送らず、後から送り直さず、送らなかったことを記録する。【A14】
13. While 起動の挨拶の台本を再生している, the areka shall 変化のイベントと失敗のイベントを断らずに送る。
14. If `--async` の文字列が改行か NUL を含む, then the areka shall 見張りを始め、イベントの名前に `OnExecuteFileWatchChange` と `OnExecuteFileWatchFailure` を使い、警告を記録する。改行や NUL を含む名前は SHIORI の要求の形を壊すので、名前として送れない。Reference0 には、改行と NUL を取り除いた文字列を入れる。

### Requirement 5: 失敗のイベント

**Objective:** As a ゴーストの作者, I want 見張りが始まらなかったことと終わったことが理由付きで届くこと, so that 見張れていると思い込まずに、利用者へ伝えたり立て直したりできる

#### Acceptance Criteria

1. When 見張りを始められない、または続けられなくなった, the areka shall 失敗のイベントを、そのタグを実行したゴーストの SHIORI へ GET で 1 回送る。
2. When `--async` の文字列が `On` で始まる, the areka shall その文字列の後ろに `Failure` を付けた名前で送る（4.14 の場合を除く）。それ以外は `OnExecuteFileWatchFailure` とする。
3. The areka shall 失敗のイベントの Reference0 と Reference1 を変化のイベントと同じ決まりで入れ、Reference2 に理由を入れる。
4. If パスが無いか空である、またはパスの位置に `--async=` か `--debounce=` が書かれている, then the areka shall 見張りを始めず、理由を `invalid` とする。
5. If 置き場が無い、または見張りを始められない（権限が無い・パスとして使えない文字列・OS が断った場合を含む）, then the areka shall 理由を `notfound` とする。
6. If 新しい置き場を足すと、起動中の全ゴーストの見張りの置き場が 63 か所を超える, then the areka shall その見張りを始めず、理由を `limit` とし、ほかの見張りを続ける。【A4】
7. The areka shall 同じ置き場の見張りを、何件あっても、何体のゴーストが見張っていても、1 か所と数える。
8. When 見張りの置き場が無くなった（ドライブの取り外しを含む）ことが分かった, the areka shall 待ち時間を待たずに、変化のイベントを `deleted` で送り、続けて失敗のイベントを `notfound` で送り、その見張りを終える。変化のイベントは、見張っていたファイルが前に知らせたときに無かった場合は送らない。【A3】
9. When 見張りが終わった後に同じ場所のフォルダが作り直された, the areka shall 見張りを自動では始めない。
10. If 見張り中の場所への新しい指定が `notfound` で失敗した, then the areka shall 前の指定の見張りも終える。
11. When 失敗のイベントに SHIORI が台本を返した, the areka shall 今の台詞が終わってからその台本を再生し、台詞の再生中でなければすぐ再生する。【A15】
12. When 名前を変えられたか移された置き場の中で変化が起きた, the areka shall その変化を知らせずに、置き場が無くなったもの（5.8）として扱う。名前の変更や移動だけでは、次に変化が起きるまで知らせなくてよい。【A3】
13. If 見張りの失敗が起きた, then the areka shall メッセージボックスを出さず、台本の残りとほかの見張りを続ける。

### Requirement 6: 外部扱いの台本を断る

**Objective:** As a 利用者, I want 外から送られた台本で見張りが始まらないこと, so that 知らない相手に、手元のファイルの動きを知られない

#### Acceptance Criteria

1. If 外部扱いの台本の再生が `\![execute,filewatch,…]` に達した, then the areka shall 見張りを始めず、失敗のイベントを理由 `notauthorized` で送り、台本の残りを再生する。
2. If 6.1 で断ったパスを、そのゴーストがすでに見張っている, then the areka shall 前の見張りを変えずに続ける。
3. If 外部扱いの台本の指定に `notauthorized` とほかの理由が両方当てはまる, then the areka shall 理由を `notauthorized` とする。
4. The areka shall 理由が `notauthorized` の失敗のイベントに `SecurityLevel: external` を付け、返った台本を外部扱いにする。【A11】
5. When MCP から届いた台本の再生が `\![execute,filewatch,…]` に達し、その台本が外部扱いでない, the areka shall ゴースト自身の台本と同じに見張りを始める。
6. When 外部扱いの台本の再生が `\![cancel,filewatch,…]` に達した, the areka shall ゴースト自身の台本と同じに見張りを解く。【A10】

### Requirement 7: 見張りを解く

**Objective:** As a 利用者, I want 要らなくなった見張りが残らないこと, so that 終わったゴーストへの知らせや、フォルダを消せない原因が残らない

#### Acceptance Criteria

1. When 台本の再生が `\![cancel,filewatch,パス]` に達し、そのゴーストが同じ場所（1.6）を見張っている, the areka shall その見張りを解き、まだ知らせていない変化も送らない。【A12】
2. If `\![cancel,filewatch,パス]` のパスに当たる見張りが無い、またはパスが無い, then the areka shall 何も変えず、イベントも送らない。
3. When 見張りが新しい指定に置き換えられた, the areka shall 前の指定のまだ知らせていない変化を送らない。【A12】
4. When ゴーストが終了した・別のゴーストへ切り替わった・異常で止まった, the areka shall そのゴーストの見張りを全部解き、変化のイベントも失敗のイベントも送らない。
5. When ネットワーク更新・`\![reload,ghost]`・`\![reload,shiori]` で起こし直した, the areka shall 前の見張りを全部解き、引き継がない。ネットワーク更新の場合は、7.11 の結果で変わることがある。【A1】
6. When シェルかバルーンの切り替え・シェルかバルーンか descript の読み直しが済んだ, the areka shall 見張りを続ける。
7. While 見張りを始めた台本が終わった後もゴーストが動いている, the areka shall 解かれるまで見張りを続ける。交代モードで窓が隠れている間も続ける。
8. When 1 体のゴーストの見張りが解かれた, the areka shall 同じ場所を見張るほかのゴーストの見張りを続ける。
9. While 見張りが在る, the areka shall 利用者やほかのアプリが、見張っているファイルとフォルダを書き換える・消す・名前を変えるのを妨げない。
10. While ゴーストが自分のフォルダの中を見張っている, the areka shall そのゴーストのネットワーク更新と上書きインストールを、見張りのせいで失敗させない。
11. If SSP で測った結果、ネットワーク更新の後も見張りが続く, then the areka shall ネットワーク更新で起こし直したときだけ、同じ指定の見張りを始め直して引き継ぐ。`\![reload,ghost]` と `\![reload,shiori]` では引き継がない。【A1】
12. When 上書きインストールで入れ替えるフォルダかその中を、ほかのゴーストが見張っている, the areka shall その見張りを入れ替えの前に閉じ、見張っていたゴーストへ、置き場が無くなったときと同じ知らせ（5.8）を送る。【A16】
13. While 交代モードで、隠れているゴーストの台本が順番を待っている, the areka shall 変化のイベントを送らずに記録し、後から送らない。失敗のイベントは送る。【A17】

### Requirement 8: 今の動きを変えないこと

**Objective:** As a 今の利用者, I want 見張りを使わないゴーストの動きが今と同じであること, so that この機能のために、ほかの使い方が変わらない

#### Acceptance Criteria

1. While 見張りが 1 件も無い, the areka shall 本 spec のためにファイルやフォルダを調べず、イベントも送らない。
2. While 見張っている場所に変化が無い, the areka shall その場所を一定の間隔で調べに行かない。
3. The areka shall `\![execute,install,…]` など `\![execute,…]` のほかの形と、`\![cancel,…]` のほかの形の扱いを変えない。
4. The areka shall 出どころで制限されるほかの 4 つのタグの扱いを変えない。

### Requirement 9: 記録・検査・文書

**Objective:** As a ゴーストの作者と開発者, I want 見張りの動きが記録と文書で追えること, so that イベントが届かない原因を自分で見つけられる

#### Acceptance Criteria

1. When 見張りを始めた・置き換えた・解いた, the areka shall ゴースト・パス・待ち時間（解いたときは理由）を記録する。
2. When 見張りが失敗した, the areka shall ゴースト・パス・理由を警告として記録し、OS がエラーを返していればその内容も残す。
3. When 外部扱いの台本を断った, the areka shall タグの名前・台本の出どころ・実効のセキュリティレベルを警告として記録する。
4. When `check_script` が `\![execute,filewatch,…]` か `\![cancel,filewatch,…]` を含む台本を受けた, the areka shall 担当の無いタグとして報告せず、見張りも始めない。
5. When 実装が終わった, the `doc/COMPAT_ARCHITECTURE.md` §8 shall 正典が黙る点（A1〜A17 と B1）の決めと根拠を持ち、SSP と違う所と測っていない所があれば、それも書く。
6. Where 網羅台帳の目録に 4 項目（タグ 2 つとイベント 2 つ）が在る, the 網羅台帳 shall その行に実装済みの状態と根拠を持つ。

### Requirement 10: テストと確かめ

**Objective:** As a areka の開発者, I want 見張りの決まりがテストと実機で確かめられていること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria

1. The areka の決定論テスト shall 要件 3 の時刻の決まりを、実際の時間を待たずに確かめる。
2. The areka の決定論テスト shall 要件 1・2・4〜7 の分かれ目を確かめる: 同じ場所の見分け・置き換え・種類の決め方・イベントの名前と Reference・理由 4 つ・63 か所と 64 か所・外部扱いの台本・解くきっかけごとの片付け。
3. The areka のテスト shall 本物のフォルダで、ファイルの作成・更新・削除・名前の変更と、フォルダの直下の変化が届くことを確かめる。使うフォルダは `target` の下に作る。
4. When 実装を始める, the 実装の担当者 shall 「測る」の欄が ○ の項目と B1 を SSP で測り、SSP の版・手順・結果を spec のフォルダに記録する。
5. If 測った結果が「決めたこと」の表と違う, then the 実装の担当者 shall 本書の該当する要件と表を直し、正典の記述とも違うときは決める前に開発者へ報告する。
6. If 測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない。
7. When 実装が終わった, the 開発者 shall Windows の実機で areka のクローディアを、2 回目以降の起動で動かし（初めての起動では、辞書が見張りを立てない）、Claude Code のセッションの開始と返事待ちに声をかけることと、ゴーストを切り替えた後に声をかけないことを確かめ、結果を残す。
