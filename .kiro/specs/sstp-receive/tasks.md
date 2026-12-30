# Implementation Plan

> **始める前に**: `/kiro-validate-design sstp-receive` で、今のコードとのずれを確かめる。実装は Windows の PC で行う。`crate-tangle-interface`・`sakura-embed-directive` とは実装の時期を重ねない（後者とは kanade・`areka-talk`・`areka-ghost` の同じファイルが重なる。一覧は両方の設計の、変えるファイルの表に在る）。
>
> **段**: 1（受け口と `SEND`・`NOTIFY`）＝1〜11、2（ほかのメソッド）＝12〜17、3（SSTP over HTTP と仕上げ）＝18〜19。PR は 1 本で出す。段は作業の順と確かめの区切りで、11.5・11.6 と 17.3・17.4 が緑になるまで次の段を始めない。
>
> **どのタスクでも守ること**: テストの名前とコードのコメントに、spec の名前・要件の番号・タスクの番号を書かない。テストは `127.0.0.1` の空いた番号だけを使い、待ち時間は短い値を外から渡す。後のタスクで初めて使う関数の未使用の警告は `allow` で消さず、使うタスクで消えることを確かめる。1 ファイルは 1,000 行までとする。「赤を先に見る」と書いたテストは、直す前の作り方で赤になることを見てから直す（設計の「直す前の動きを赤にするテスト」）。
>
> **文書だけで作った計画である**。Windows での組み立て・テスト・SSP での測りは 1 つもしていない。M の番号は、設計の「測る事と、違ったときに直す所」の番号を指す。

- [ ] 1. 送る道具を作り、Windows と SSP で測る
- [ ] 1.1 要求のバイト列をそのまま送り、応答のバイト列をそのまま見せる道具を作る
  - 要求のファイルを、改行も文字コードも変えずに指定した番号へ送る。Socket の SSTP と、HTTP の要求の両方を同じ道で送れるようにする
  - 1 本の接続で 2 つ以上の要求を続けて送ること、1 バイトずつ送ること、送りの途中で止めること、送った後に閉じないこと、送る側から先に閉じることを選べる。応答は、受けたバイト列と、切断されたか・何秒後かを出す
  - 手元に立てた受け手で、UTF-8 と Shift_JIS の要求が 1 バイトも変わらずに届くことを確かめる。今の MCP の番号へ送った HTTP の応答も読め、リポジトリの文字コードの検査（`tools/encoding-check.ps1`）が通る
  - _Boundary: 送る道具_
  - _Dispatch: standard — 送り方の種類が多く、バイト列を変えない注意が要る_
  - _Requirements: 18.5, 18.8_

- [ ] 1.2 測りに使うゴースト 2 体を作り、SSP の測りの土台をそろえる
  - 受けた SHIORI の要求をヘッダごと自分の記録に書き、決まった台本・`X-SSTP-PassThru-*`・`Marker` を返すゴーストを 2 体用意する。`sstp.*` の値と名前を替えられ、一方は UUID を持つ
  - SSP（2.9.54 以降）で 2 体が同時に起動し、`SEND` 1 件の要求がゴーストの記録に残る。ゴーストの作りと置き場所を `research.md` に書く
  - 1.5〜1.13 で共通に書く物を決める。SSP の版・送った要求・返ったバイト列・画面の様子・ゴーストに届いた要求の全文である。要求の見本は、使うタスクで作る。`research.md` にタスクごとの節を先に置き、並べて進めても同じ節を触らないようにする
  - Windows か SSP が使えない環境では、1.5〜1.13 を測らずに「未測」と `research.md` に書き、設計の「今の答え」で先へ進む
  - _Boundary: 測りの見本_
  - _Depends: 1.1_
  - _Dispatch: standard — SHIORI の中身を書き、SSP の設定も合わせる_
  - _Requirements: 18.8_

- [ ] 1.3 (P) Windows で、読み残しのある切断と、標準の文字コードの番号を測る（M21・M22）
  - 4 MiB を超えて送り続ける相手に応答を書き、読まずに閉じたときと、読み捨ててから閉じたときの両方で、応答が相手に届くかを見る。読み捨てる長さと時間の決め（16 MiB・2 秒）で足りるかも見る
  - 標準の文字コードの番号を、日本語の Windows で確かめる。UTF-8 の設定を入れた PC が使えれば、そちらも確かめる
  - 2 つの結果が `research.md` の自分の節に在る。今の答えと違えば、直す所を添えて書く
  - _Boundary: Windows の測り_
  - _Depends: 1.2_
  - _Dispatch: standard — 切断の順を変えて比べる_
  - _Requirements: 3.9, 2.4, 18.8_

- [ ] 1.4 (P) 読んだ分を先頭に継ぎ足した流れで、今の MCP のテストが全部通るかを試す（M23）
  - 受けた接続から先頭の数バイトを読み、継ぎ足した流れを HTTP の受け手へ渡す試しを作る。試しのコードは残さない
  - `areka-mcp` の今のテストを、期待値を変えずに全部回す
  - 通れば設計の組み方のまま進む。通らなければ、読みと書きをまとめた小さな型を自分で書く形に替えると `research.md` に書く。設計の文は 1.14 で直し、4.5 はその後に始める
  - `research.md` に、通ったか・落ちたテストの名前・選んだ形が在る
  - _Boundary: 継ぎ足しの試し_
  - _Depends: 1.2_
  - _Dispatch: standard — 型の組み合わせを試して選ぶ_
  - _Requirements: 1.2, 18.2, 18.8_

- [ ] 1.5 SSP で、宛先の決まり方を測る（M1・M2・M3・M14）
  - 2 体を起動し、名指しの無い要求・`IfGhost` だけの要求（一致する・しない）・`Sender: First` の要求が、どのゴーストに届くかと、返る番号を見る
  - `sstp.allowunspecifiedsend` を 0 にしたゴーストへ、名指しの無い `SEND`・`COMMUNICATE`・`GIVE`・`EXECUTE` を送り、断られる物を見る
  - 4 つの番号の答えが、送った要求・返った応答・SSP の版とともに `research.md` に在る
  - _Boundary: SSP の測り_
  - _Depends: 1.2_
  - _Dispatch: mechanical — 見本を送って結果を写す_
  - _Requirements: 5.1, 5.7, 5.8, 6.6, 10.2, 18.8_

- [ ] 1.6 SSP で、応答の `Script`・番号の分け方・返るヘッダを測る（M5・M6）
  - `OnTranslate` で台本を替えるゴーストへ送り、応答の `Script` が翻訳の前か後かを見る。`nobreak` で待つときも見る
  - 台本だけ・ヘッダだけ・どちらも無い応答で、200 と 204 のどちらになるかを見る。`X-SSTP-PassThru-*` のほかの見出しが応答に出るかも見る
  - 2 つの番号の答えが、送った要求と返ったバイト列とともに `research.md` に在る
  - _Boundary: SSP の測り_
  - _Dispatch: mechanical — 見本を送って結果を写す_
  - _Requirements: 3.3, 3.4, 9.6, 18.8_

- [ ] 1.7 SSP で、`Entry` の値の形と 210 を返す条件を調べる（M4）
  - 選択肢のある台本に `Entry` を付けて送り、値の書き方を替えて、選んだ選択肢が応答のどこに出るか、210 がいつ返るかを見る。手に入る古い資料も当たる
  - 形が分かったら、実装へ進まずに開発者へ報告する。要件の Q7 に戻る議題であり、応答の寿命が台詞の終わりまで延びて骨組みが変わるためである
  - 分かった形か、試した値と「分からなかった」のどちらかが `research.md` に在る
  - _Boundary: SSP の測り_
  - _Dispatch: standard — 形の分からない物を試しながら絞る_
  - _Requirements: 3.5, 7.7, 18.8_

- [ ] 1.8 SSP で、SHIORI に届く出どころの見出しを測る（M7・M13）
  - `SecurityLevel` を省いた要求・`local`・`external` の要求で、`Event` の要求と `OnTranslate` の `SecurityLevel`・`SenderType`・Reference1 の `remote` を見る
  - `COMMUNICATE` を `Sender: User`・`Sender: user`・ほかの名前で送り、`OnCommunicate` の Reference0 を見る
  - ゴーストの記録から写した見出しが、2 つの番号の答えとして `research.md` に在る
  - _Boundary: SSP の測り_
  - _Dispatch: mechanical — ゴーストの記録を写す_
  - _Requirements: 9.2, 9.4, 13.2, 18.8_

- [ ] 1.9 SSP で、中断のイベントと、台詞の印の字を測る（M8・M9）
  - MCP の台本と SSTP の台本を途中で止め、`OnBalloonBreak` と `OnSSTPBreak` のどちらが届くかを見る
  - 要求の `Marker`・応答の `Marker`・両方・どちらも無しで、画面の字の順と、送り主の名に ` (local)` が付くかを見る。`nodescript` の台詞の応答に `Marker` が在るときも見る
  - 2 つの番号の答えと、印の画面の写しの説明が `research.md` に在る
  - _Boundary: SSP の測り_
  - _Dispatch: mechanical — 画面とゴーストの記録を写す_
  - _Requirements: 11.1, 11.2, 12.2, 12.3, 18.8_

- [ ] 1.10 SSP で、`EXECUTE` の答えと追加データの終わり方を測る（M15・M18・M19）
  - 無いプロパティの読み・空の値と書けない名前の書き・`external` でのリモート不可の命令・`GetVersion` の形を見る
  - 一覧の命令と `GetNames` の応答のバイト列で、終わりの改行の数を、接続を保つときと保たないときの両方で見る
  - `MoveAsync` が動かすスコープを見る
  - 3 つの番号の答えが、返ったバイト列とともに `research.md` に在る
  - _Boundary: SSP の測り_
  - _Dispatch: mechanical — 見本を送って結果を写す_
  - _Requirements: 15.4, 15.5, 15.6, 15.7, 15.12, 4.8, 18.8_

- [ ] 1.11 SSP で、`DumpSurface` の書き出しの範囲と絵を測る（M17）
  - 相対の道の元になるフォルダ、範囲の外の出力先と `prefix` の `..` で返る番号を見る
  - 負の座標に部品のあるサーフェスを、`ゼロ位置切り出し` の 0 と 1 と省略で書き出し、絵を比べる
  - 答えが `research.md` に在る。負の座標の絵が違っていても直さず、差として書く
  - _Boundary: SSP の測り_
  - _Dispatch: mechanical — 見本を送って結果を写す_
  - _Requirements: 15.10, 18.8_

- [ ] 1.12 SSP で、`uniqueid` と Owned の要求を測る（M10・M11）
  - `uniqueid` が届く時点（起動・読み直し）と値の形を、前後のイベントの並びとともに見る
  - 知らされた ID を付けた名指しの無い要求が、どのゴーストに届くかを 2 体で見る
  - 2 つの番号の答えが `research.md` に在る
  - _Boundary: SSP の測り_
  - _Dispatch: mechanical — ゴーストの記録を写す_
  - _Requirements: 17.1, 17.5, 18.8_

- [ ] 1.13 SSP で、SSTP over HTTP の扱いを測る（M12・M16・M20）
  - 正しい ID を付けた HTTP の要求が Owned になるかを見る
  - この PC の外の `Origin` を付けた要求で、5 つのメソッドと、決めた 4 つのタグ（`\![execute,install,…]`・`\![set,property,…]`・`\![raise,…]`・`\![enter,nouserbreakmode]`）を送り、使えない物を見る。試したのがこの 4 つだけであることも書く。`Content-Type` に `charset` を付けた要求を受けるかと、応答の `Content-Type` も見る
  - M12 と M16 は、違っていても直さない。正典や SSP との差、受ける設計を起こすときの材料として書く
  - 3 つの番号の答えが `research.md` に在る
  - _Boundary: SSP の測り_
  - _Dispatch: mechanical — 見本を送って結果を写す_
  - _Requirements: 16.3, 16.4, 16.5, 17.2, 18.8_

- [ ] 1.14 測った結果を設計と要件へ写し、骨組みが変わる物は止めて報告する
  - M1〜M23 の「今の答え」と結果を 1 行ずつ突き合わせる。違った行は、表の「違ったときに直す所」のとおりに要件と設計の文を直し、開発者に報告する
  - 値の差し替えで済まない違い（応答を返す時が変わる・依頼の種類が増える・受ける相手が広がるなど）は、直さずに止めて開発者に報告し、決めを待つ
  - M1〜M23 の全部の行に「同じ・直した・未測・報告した」のどれかが付き、直した行では要件・設計・この計画の文が合っている
  - _Boundary: 測りの反映_
  - _Depends: 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 1.10, 1.11, 1.12, 1.13_
  - _Dispatch: standard — 骨組みに響くかを見分ける_
  - _Requirements: 18.8_

- [ ] 2. 隣の spec の着地を控え、網羅台帳の持ち主を登記する
  - 設計の「隣の spec との約束」の 12 行・13 本について、着地したか・設計だけかを調べ、この spec がつなぐ物とつながない物の表を `research.md` に書く。隣の spec へ渡す申し送りの一覧も、空の形で同じ所に作る。条件つきのタスク（5.3・10.1〜10.4・12.7・13.4・13.6・13.8・16.1〜16.4）はこの表で決める
  - `sakura-embed-directive` が実装の最中でないことを確かめる。`\![embed]` の続きと選択肢の `script:` の続きへ、種類の語と印の値を写すかの決めが付いたかも見る。付いていなければ、5.3 と 10.1 を始める前に開発者に聞く。写す仕事は、決めに従って 5.3（種類の語）と 10.1（印の値）で行い、相手の spec が後なら申し送りに入れる
  - `crate-tangle-interface` が着地していれば設計の名前のまま、着地していなければ設計の「今の名前との対応」の名前で書くと決める
  - 網羅台帳の、要件が挙げる行の `owner` と、`roadmap-draft.md` の `owner_count` を登記する。実装を始めるときに行う決まりなので、後へ送らない
  - 表が `research.md` に在り、`ukadoc-survey` のテストが通る
  - _Boundary: 着手の準備_
  - _Dispatch: mechanical — 着地を調べて表と台帳に写す_
  - _Requirements: 18.6_

- [ ] 3. SSTP の読み書きのクレート `areka-sstp` を作る
- [ ] 3.1 クレートを足し、要求・応答・断りの型と、ファイルの枠を置く
  - 依存は `encoding_rs` だけとする。文字コードの型はこのクレートが公開し直し、ほかのクレートが直に引かずに済むようにする
  - 設計の「線の層」の公開の型（要求・喋らせる要求・語・宛先の書き方・レベル・届き方・断り・応答・番号・ゴーストの事実）を置き、読み・選び・書きの各ファイルの宣言まで済ませる。後のタスクが同じファイルの宣言を取り合わないためである。`EXECUTE` の命令の型は、14.1 で足す
  - 番号ごとの応答の語が、正典の並びと同じ値になる
  - ワークスペースの組み立てが通り、依存の一覧に `encoding_rs` のほかが無いことと、クレートの測りの検査が通ることを確かめる
  - _Boundary: areka-sstp_
  - _Dispatch: mechanical — 型の形を設計が全部与える_
  - _Requirements: 3.1_

- [ ] 3.2 (P) 最初の行の見分けと、要求の区切りを作る
  - 最初の空白の次が `SSTP/` かで、SSTP・HTTP・まだ足りない、の 3 つに分ける。空白の前が 64 バイトを超えるか、改行が先に来たら HTTP とする
  - 要求の終わりは、前に見終えた位置から探す。1 バイトずつ届いても、手間が長さに比例する
  - 次の要求の前の NUL と空行の長さを数える
  - 1 バイトずつ渡した要求・`POST` の行・空の行・区切りが 2 つの読みにまたがる場合・NUL と空行が混ざる場合のテストが通る
  - _Boundary: Framer_
  - _Depends: 3.1_
  - _Dispatch: standard — 途中まで届いた状態の扱いが要る_
  - _Requirements: 1.1, 1.2, 2.13_

- [ ] 3.3 (P) 要求の文字コードを決めて、全体を読む
  - 復号の前に `Charset` の行をバイトのまま探す。何行目に在っても同じ結果にする
  - `Charset` が無ければ、渡された標準の文字コードで読む。コードページの番号から文字コードを引く表を持ち、表に無い番号は Shift_JIS とする（M22）
  - 知らない名前・書き出しに使えない文字コード（UTF-16 など）・復号で置き換えが起きた要求は 400 とし、断りの応答に使う文字コードを必ず添える。決められなければ UTF-8 とする
  - 同じ中身の UTF-8 と Shift_JIS が同じ文字になること、`Charset` が先頭でも最後でも同じこと、壊れたバイトが 400 になることのテストが通る
  - _Boundary: CodePage_
  - _Depends: 3.1_
  - _Dispatch: standard — 復号の前後の順に気を付ける_
  - _Requirements: 2.3, 2.4, 2.5, 3.2_

- [ ] 3.4 版・メソッド・見出しの行を読み、断りに読めた分を残す
  - 版は 1.0 以上 3.0 未満だけを受け、外か、数として読めなければ 505 とする。版で読み方は変えない。知らないメソッド（`INSTALL` を含む）は 501 とする。`COMMUNICATE`・`GIVE`・`EXECUTE` も、作るタスクまでは同じ 501 とする。文字コードの断り（400）を返す前に、版とメソッドを見る
  - 見出しの名前は大小を区別せず、値は頭の空白とタブだけを削る。`:` の無い行は 400 とする。同じ見出しが 2 つ在れば後の方を使う（`Script`・`IfGhost`・運ぶヘッダを除く）
  - 断るときも、読めた分の送り主・メソッドの名前・接続の希望・使わなかった見出しの名前を断りに入れる
  - 505・501・400 の分かれ方と、断りに残る送り主とメソッドの名前のテストが通る
  - _Boundary: RequestReader_
  - _Depends: 3.3_
  - _Dispatch: standard — 断りの途中までの値を運ぶ_
  - _Requirements: 2.1, 2.2, 2.9, 10.1_

- [ ] 3.5 共通の見出しを値にし、使わない見出しの名前を残す
  - 送り主は `Sender`、無ければ `User-Agent` とし、両方とも無いか空なら 400 とする。接続の希望・`SecurityOrigin`・`Marker`・`ReceiverGhost*`・`Ghost` を読む。`ReceiverGhostHWnd` は符号なしの 10 進の整数として読み、読めない値はどのゴーストにも当たらない値とする
  - 送り主・`Marker`・`SecurityOrigin` に CR・LF・NUL が在れば 400 とする
  - 知らない見出しと使わない見出し（`Entry` を含む）は、断らずに名前だけを残す。名前は 64 字、件数は 32 件までで切る。`ID` は、段 1 では使わない見出しとして扱う
  - 送り主の 3 通り・値の中の単独の CR・`Entry` の控え・33 件目が切れることのテストが通る
  - _Boundary: RequestReader_
  - _Dispatch: standard — 見出しごとに決まりが違う_
  - _Requirements: 2.6, 2.11, 5.2, 7.6, 7.7_

- [ ] 3.6 出どころのレベルを、届き方と要求の値から決める
  - Socket では、無いか `local` なら `local`、`external` かほかの値なら `external` とする。HTTP では、`Origin` がこの PC の中で、かつ `local` と書かれたときだけ `local` とする
  - `local` と `external` のほかの値は、値も控えに残す
  - 設計の「出どころと Owned」の表のうち、読みの段で決まる行の全部がテストで通る（M7）
  - _Boundary: RequestReader_
  - _Dispatch: mechanical — 答えの表を設計が与える_
  - _Requirements: 9.2, 16.5_

- [ ] 3.7 (P) `Option` の語を読む
  - カンマで分け、前後の空白と大小の違いを無視する。`nodescript`・`notranslate`・`nobreak`・`strict`・`notify` を印にする
  - 知らない語は、その語だけを無視して控えに残す。`substitute` も知らない語とする
  - 各語・語の重なり・空の語・知らない語が混ざる並びのテストが通る
  - _Boundary: OptionReader_
  - _Depends: 3.1_
  - _Dispatch: mechanical — 語と扱いを設計が与える_
  - _Requirements: 8.1, 13.9_

- [ ] 3.8 `SEND` と `NOTIFY` を、喋らせる要求の値に直す
  - 2 つのメソッドは同じ値になる。`IfGhost` とその次の `Script` を 1 組とし、ほかの `Script` を既定の台本とする。既定の台本が 2 つ在れば先の方を使う
  - `Reference*` は番号の順に並べ、抜けた番号は空の値で埋める。番号が 1024 以上なら 400 とする。この読みは、後の `COMMUNICATE`・`EXECUTE` でも使う
  - イベントの名前が空なら 400 とする。全角の空白だけの名前も空とみなす。イベントの名前と Reference に CR・LF・NUL が在れば 400 とする
  - 台本も `Event` も `IfGhost` も無ければ 400 とする
  - 上の全部のテストが通る。全角の空白だけの名前のテストは、半角だけを削る読み方で赤になることを、Reference の単独の CR・LF・NUL のテストは、検査の前に赤になることを先に見る
  - _Boundary: MethodReader_
  - _Depends: 3.4, 3.5, 3.7_
  - _Dispatch: standard — 組の決まりと検査が重なる_
  - _Requirements: 2.9, 6.1, 6.6, 7.1, 7.5, 7.6_

- [ ] 3.9 運ぶヘッダ `X-SSTP-PassThru-*` を読み、書けない行だけを捨てる
  - 頭を除いた名前と値を、書かれた順に持つ。頭の大小は区別しない
  - 名前が空・図形文字でない字か `:` を含む・頭をもう 1 度含む・同じ名前の 2 つ目・値に CR・LF・NUL、の行だけを捨て、名前を控えに残す。要求は断らない
  - 名前の制御文字と、頭の重なりのテスト・値の中の単独の CR・LF・NUL のテストは、行を捨てる前に赤になることを先に見る
  - 残る行と捨てる行の表のテストが通る。残した組を kanade が受けることは、両方のクレートが見える 8.3 で確かめる
  - _Boundary: MethodReader_
  - _Dispatch: standard — kanade の側の検査と過不足なくそろえる_
  - _Requirements: 9.5, 9.10_

- [ ] 3.10 誤りの順と、壊れた入力に強いことをテストで固定する
  - 版・メソッド・`Charset` の誤りと壊れたバイト・形と必須の見出しの誤りを 2 つ以上組み合わせ、順の最初の番号だけが返ることを確かめる
  - 見本の要求を 1 バイトずつ切った物と、1 バイトずつ替えた物の全部で、異常終了せずに値か断りが返ることを確かめる
  - 見つかった穴はこのタスクで直し、`areka-sstp` の全部のテストが、Windows の無い PC でも通る
  - _Boundary: RequestReader, MethodReader_
  - _Depends: 3.6, 3.8, 3.9_
  - _Dispatch: mechanical — 確かめる入力と期待を設計が与える_
  - _Requirements: 2.12, 10.7, 18.4_

- [ ] 3.11 (P) 宛先のゴーストを選ぶ
  - 窓の番号・UUID・本体側の名前・`Ghost`・`IfGhost`・`Sender: First`（`SEND` と `NOTIFY` だけ）・ID の持ち主・表示中か最後に起動したゴースト、の順に見る。`ReceiverGhost*` か `Ghost` が在って当たらなければ、次へ進まずに 404 とする
  - 名前は前後の空白を除き、半角の英字の大小を区別せずに比べる。UUID は大小まで一致したときだけ当て、UUID の分からないゴーストには当てない
  - 同じ名前が 2 体以上なら、表示中、無ければ先に起動した方を選び、残りの数を返す。名指しが無く 1 体も居なければ 503 とする。`ReceiverGhost*` か `Ghost` が在れば、1 体も居なくても 404 とする。途中の席も選ぶ相手に含める
  - 選んだ結果に、名指しで決まったかを付ける
  - 2 体と 3 体の事実の表で、順・404・503・読めない窓の番号・同じ名前・表示中・途中の席・持ち主のテストが通る（M1・M2・M3・M10）
  - _Boundary: TargetPicker_
  - _Depends: 3.1_
  - _Dispatch: standard — 8 つの段と、止まる条件が在る_
  - _Requirements: 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.11, 5.12, 17.5_

- [ ] 3.12 決まった宛先に合う台本を選ぶ
  - `IfGhost` が名前 2 つなら両方、1 つなら本体側だけを比べ、先に書かれた組を使う
  - 合う組が無ければ既定の台本、それも無ければ「さくら」「エミリ」「えみりぃ」の組の台本を使う。既定の台本を許さない設定では、どちらも使わない
  - 使う台本も `Event` も無いとき、`IfGhost` が在れば 404、設定で使わなかったなら 420 とする
  - 名前 1 つと 2 つ・3 つの特別な名前・許す設定と許さない設定・`Event` が在るときに断らないことのテストが通る
  - _Boundary: TargetPicker_
  - _Dispatch: standard — 番号の分かれ方が 3 つ在る_
  - _Requirements: 6.2, 6.3, 6.4, 6.5, 6.6_

- [ ] 3.13 (P) 応答の番号の行・見出し・台本をバイト列にする
  - `SSTP/1.4` の行、`Charset`、`Script`、運ぶヘッダ、空行の順に、要求と同じ文字コードで書く。空行の後ろには何も付けない
  - 見出しの値から CR・LF・NUL を取り除いてから書き、ゴーストの返した値で行が増えないようにする
  - 表せない字は 1 字ごとに `?` に替え、替えた数を返す
  - 台本だけ・見出しだけ・UTF-8 と Shift_JIS・値の中の改行・表せない字のそれぞれで、バイト列が期待と同じになる
  - _Boundary: ReplyWriter_
  - _Depends: 3.1_
  - _Dispatch: mechanical — 並びと決まりを設計が与える_
  - _Requirements: 3.1, 3.2, 3.6, 3.7, 9.6_

- [ ] 3.14 応答の接続の見出しと、追加データの終わり方を書く
  - 保つなら `Connection: keep-alive` と `Keep-Alive: timeout=5`、保たないと答えるなら `Connection: close`、希望が無ければどちらも書かない
  - 追加データは、保つなら `Content-Length` に長さを書いて後ろに空行を付けず、保たないなら改行で終わらせてから空行を 1 つ付ける。空の追加データは、無いのと同じに書く
  - 一覧の終わりの空行は、保つときは追加データの中に入れ、保たないときは応答の最後の空行と兼ねる（M18）
  - 3 つの接続の希望と、追加データの有る・無しを掛け合わせたバイト列のテストが通る
  - _Boundary: ReplyWriter_
  - _Dispatch: mechanical — 並びと決まりを設計が与える_
  - _Requirements: 4.1, 4.2, 4.3, 4.8_

- [ ] 4. MCP と同じ番号で、Socket の SSTP を受ける（`areka-mcp`）
- [ ] 4.1 (P) MCP の返事の橋を、返事の型によらない形にする
  - 返事の送り手・受け手・1 件の型に引数を足し、既定を今の道具の返事とする。今の呼び手は書き換えない
  - 送って待つ所を 1 つの関数に取り出し、道具の呼び出しもそれを使う。UI スレッドを起こす知らせを呼ぶ所は、今と同じ 1 か所のままにする
  - `areka-mcp` の今のテストと、起こす側の名簿のテストが、期待値を変えずに通る
  - _Boundary: Bridge_
  - _Depends: 1.14_
  - _Dispatch: standard — 待つ側の参照を持ち越さない今の決まりを守る_
  - _Requirements: 18.2_

- [ ] 4.2 SSTP の要求を UI スレッドへ送り、返事を待つ口を作る
  - 要求・届き方・返事の宛てを 1 件にして送る口と、受け取る口の対を作る。口は、`Charset` の無い要求の文字コードと、待つ上限を持つ
  - 上限（本番は 10 秒）を過ぎたら 408、答えずに手放されたか受け口が無いなら 503 とする
  - 答え・時間切れ・手放し・受け口なしの 4 つのテストが通る。`areka-mcp` の依存に `areka-sstp` を足し、公開の型に tokio と hyper を出さない
  - _Boundary: SstpPort_
  - _Depends: 3.1_
  - _Dispatch: mechanical — 4.1 の待ちを使う形を設計が与える_
  - _Requirements: 10.6_

- [ ] 4.3 1 本の接続で、要求を 1 つ読んで応答を返す
  - 要求の終わりまで読み、読みの段の断りか、4.2 の口の返事を応答にして書き、接続を閉じる。応答は 1 つの要求に 1 つだけ返す。文字コードが決まる前の断りは UTF-8 で書く
  - 空行までが 4 MiB を超えたら、残りを要求として読まずに 413 を返す。要求が終わる前に相手が閉じたら、口へ何も送らない
  - 1 バイトずつ届く要求・ちょうど 4 MiB と 1 バイト超え・途中の切断・読みの段の断りのテストが、流れの差し替えで通る
  - _Boundary: SstpConn_
  - _Depends: 3.2, 3.10, 3.13_
  - _Dispatch: standard — 読みの終わり方が 4 通り在る_
  - _Requirements: 2.7, 2.10, 3.1, 3.2, 3.8_

- [ ] 4.4 切る前に残りを読み捨て、応答を相手に届ける
  - 応答を書いた後、書きの側を閉じ、相手が閉じるか決めた長さと時間に達するまで読み捨ててから閉じる。応答の後に切る全部の道で使う（M21）
  - 空行の後ろにゼロ終端などが残っていても、応答が失われないようにする
  - 読み捨てる前の作りで応答が失われるテストの赤を Windows で見てから直す。4 MiB を超えて送り続ける相手が 413 を最後まで受け取り、送り続ける相手でも上限の時間で閉じるテストが通る
  - _Boundary: SstpConn_
  - _Dispatch: standard — 切断の順は Windows でしか確かめられない_
  - _Requirements: 2.13, 3.9_

- [ ] 4.5 受けた接続を最初の行で分け、SSTP と HTTP のどちらも同じ番号で答える
  - 判断に要る分だけ読み、HTTP なら読んだ分を継ぎ足して今の道へ渡す（1.4 で選んだ形）。SSTP なら 4.3 の道へ渡す。tokio の `io-util` の機能を `areka-mcp` に足す。HTTP の番号の型を使うのは、今までどおり振り分けのファイルだけとする
  - 番号の決まりと 127.0.0.1 だけの待ち受けは変えない。SSTP の口を渡さない今の始め方も残す。接続の始まりから 30 秒の内に見分けが付かなければ、何も返さずに閉じる
  - 終了では、開いている SSTP の接続を待たずに閉じる
  - 同じ番号で SSTP と MCP の両方に答えること、`SEND` でも `POST` でもない行が今までどおり HTTP になること、1 バイトずつ届く HTTP の要求にも答えること、見分けの付かない接続が短い待ち時間で何も返さずに閉じること、途中で止まった接続と、応答を待つ接続が在っても、MCP とほかの SSTP に答えること、終了が待たされないことのテストと、`areka-mcp` の今のテストが期待値を変えずに通る
  - _Boundary: Listener_
  - _Depends: 1.4_
  - _Dispatch: standard — 今の HTTP の動きを変えずに前に 1 段入れる_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 2.8, 18.2_

- [ ] 4.6 SSTP と分かった後、30 秒で要求がそろわない接続に 408 を返す
  - 時間は接続の始まりから数え、最初の行の見分けに使った分も含める。見分けが付かないまま 30 秒を過ぎた接続は、4.5 の無言の切断のままにする。文字コードが決まる前なら UTF-8 で書く
  - 短い待ち時間を渡したテストで、途中の要求の時間切れが 408 になり、見分けに使った時間が引かれ、間に合った要求には影響しないことを確かめる
  - _Boundary: SstpConn_
  - _Dispatch: mechanical — 時間と番号を設計が与える_
  - _Requirements: 2.8, 3.2, 4.7_

- [ ] 4.7 接続を保ち、続けて届く要求に答える
  - `SSTP/1.x` の要求に `Connection: keep-alive` が在れば、応答の後も次の要求を待つ。5 秒の内にそろわなければ、何も返さずに切る。`SSTP/1.x` でない要求の `Connection` は無視して切る
  - 次の要求の前の NUL と空行だけを読み飛ばす。最後まで読めた要求は、断ったときも `Connection` に従う。最後まで読めずに断った要求の後は保たない
  - 続けて 2 つの要求・間の NUL と空行・5 秒の切断・`SSTP/2.x`・413 と 408 の後に切ることのテストが通る
  - _Boundary: SstpConn_
  - _Depends: 3.14, 4.6_
  - _Dispatch: standard — 時間・余分なバイト・断りが重なる_
  - _Requirements: 2.13, 4.1, 4.2, 4.3, 4.5, 4.6, 4.7_

- [ ] 4.8 保つ接続を 16 本までにする
  - 16 本を保っている間に届いた接続では、要求は処理し、`Connection: close` を付けて切る
  - 数は、接続がどの終わり方をしても必ず戻す
  - 17 本目が処理されて切られること、1 本を閉じた後の接続が保てること、断り・時間切れ・相手の切断の後に数が戻ることのテストが通る
  - _Boundary: SstpConn_
  - _Dispatch: mechanical — 数え方と戻し方を設計が与える_
  - _Requirements: 4.4_

- [ ] 4.9 要求 1 つにつき 1 件の記録を残す
  - 送り主・メソッド・命令・宛先・届き方・番号・理由・使わなかった見出しの名前を 1 件に書く。読みの段で断った要求も同じ記録にする
  - 捨てた運ぶヘッダ・替えた字の数・返せなかった応答・要求の途中の切断は、設計の名前で別に残す
  - 要求の生のバイト列・台本・Reference・`ID` の値を書かない
  - 200・400・408・501・503 のそれぞれで 1 件だけ残ること、値が全文に無いことを、記録を捕まえるテストで確かめる
  - _Boundary: SstpPort, SstpConn_
  - _Dispatch: mechanical — 記録の名前と欄を設計が与える_
  - _Requirements: 2.10, 2.11, 3.7, 3.10, 9.10, 10.1, 18.1_

- [ ] 5. SSTP の出どころを、台詞とイベントが運べるようにする
- [ ] 5.1 (P) SHIORI の要求に、SSTP の送り主と `SecurityOrigin` を書けるようにする
  - 送り主の種類に、名前と `SecurityOrigin` を持つ SSTP を足す。`SecurityOrigin` は無ければ `null` とし、ほかの送り主は今と同じ `null` のままにする
  - 出どころの値に、設計の「OriginWords」の表が使う SSTP の 3 つを足す。レベルと Owned かどうかで替えられる形にする
  - 表のうち `Event` の要求と、要求の台本の `OnTranslate` の 2 行で、`Sender`・`SenderType`・`SecurityLevel`・`SecurityOrigin` の 4 つの見出しが期待と同じになる。今の送り主の見出しのテストは期待値を変えずに通る
  - _Boundary: OriginWords_
  - _Depends: 1.14_
  - _Dispatch: mechanical — 値の表を設計が与える_
  - _Requirements: 9.1, 9.3_

- [ ] 5.2 送り手の種類に SSTP を足し、影響の記録で MCP と区別する
  - 台詞の送り手に、送り主の名前を持つ SSTP を足す。種類で分ける所を全部見る。組み立てで止まらない 2 か所（喋りの控えと、交代モードの盤）は目で確かめる
  - 影響の記録の呼び名を `sstp:<送り主>` とする。台詞からでなく命令から直に記録する作り口も、同じ呼び名で足す
  - SSTP・MCP・ゴースト・ほかのゴーストの台詞が影響の大きいタグを実行したとき、呼び名が 4 つに分かれるテストが通る
  - _Boundary: ImpactName_
  - _Dispatch: mechanical — 今の並びに 1 種類足す_
  - _Requirements: 9.9_

- [ ] 5.3 種類の語を、頼みが持つ値から作る
  - 1 つにまとまっている `sstp-send,owned` の印を、`sstp-send`・`owned`・`remote` に分ける。`communicate` の欄は `ghost-communicate` と同じ名前とし、同 spec が先に着地していればそれを使う
  - 送り手の名前との比べをやめ、頼みが持つ値から書く。`OnTranslate` の Reference1 と、ほかのゴーストへの喋りの知らせを、同じ値から作る。並びは設計のとおりにする。post の見分けも、送り主の名前でなく送り手の種類で行う形に直す。SSTP の台本の出どころが `areka` を名乗るためである
  - 選択肢の `script:` で続いた MCP の `sakurascript` の台詞が、今と同じ `sstp-send,owned` で知らせられるテストを、比べをやめる前に書いて緑を見る。やめた後も緑に保つ。どう写すかは、2 で確かめた決めに従う
  - 種類の語の全部の組み合わせのテストが通り、MCP の台本と SHIORI の post の語と、post の今のテストは同じままである
  - _Boundary: OriginWords_
  - _Dispatch: standard — 名前での見分けをやめ、使う所を 1 つの値に寄せる_
  - _Requirements: 9.4, 18.2, 18.3_

- [ ] 6. kanade に、SSTP の依頼を 1 種類足す
- [ ] 6.1 SSTP の依頼を 1 種類足し、空の依頼に答える
  - 先に、今の SSTP の 3 つの依頼の腕を `actor.rs` から SSTP の殻のファイルへ移して行を空ける。動きは変えない
  - 依頼の中身と結果の種類は設計の「ReceiveArm」のとおりとする。`areka-sstp` には依存せず、`areka` が値を写す。結果は状態に 1 つ置き、依頼の始めに空にし、殻が処理の後に 1 度だけ読んで答える
  - 台本とイベントの在る依頼は、6.3 と 6.5 までは「失敗」と答え、状態を変えない
  - 台本もイベントも無い依頼が空の結果を答える。`actor.rs` が 25 行ほど減ってから腕が 1 つ増え、`areka-kanade` の今のテストが期待値を変えずに通る
  - _Boundary: ReceiveArm_
  - _Depends: 5.3_
  - _Dispatch: mechanical — 移す腕と、足す型の形を設計が与える_
  - _Requirements: 18.2_

- [ ] 6.2 依頼を受け付けるかを、値とゴーストの状態で決める
  - 先にイベントの値を検査し、落ちれば何も送らずに「値が誤り」と答える
  - 起動の挨拶・終了・切り替えの途中なら「受け付けない」と答える。`nobreak` の台本だけなら post と同じ決まりで見る。ただし先頭が `\![parallel]` なら待つ列に入らないので、普段の状態かを見る
  - 起動の途中の `nobreak`＋`\![parallel]` が受け付けられる赤を先に見る
  - 相ごと・依頼の形ごとの答えの表と、検査に落ちる値の答えのテストが通る
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 受け付けの判断が 3 通りに分かれる_
  - _Requirements: 7.6, 10.3, 10.7_

- [ ] 6.3 要求の台本を新しい台詞として始め、翻訳を済ませた台本を答える
  - 今の台詞を置き換えて始め、`strict`・`notranslate`・送り手・出どころ・種類の語を頼みから付ける。結果を置くのは、頼みの送り手が SSTP のときだけとする（M5）
  - `OnTranslate` の `Sender` と `SenderType` は `areka`・`internal` のままにする。`\![parallel]` で始まる台本は、今の台詞を替えずに始める
  - 種類の語は `sstp-send` とし、`external` なら `remote`、Owned なら `owned` を足す。`strict` で見つけた誤りはエラーログに残し、答えは変えない
  - 始めた台本・翻訳で替わった台本・`notranslate`・`strict`・`\![parallel]` の答え、`OnTranslate` の Reference1 と喋りの知らせの語、Owned でない台本で通常の SSTP に禁じるタグが動かないこと、Owned なら MCP と同じに動くことのテストが通る。MCP と post の今のテストは期待値を変えない
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 共有の腕を MCP と post を変えずに広げる_
  - _Requirements: 3.3, 7.2, 7.8, 7.9, 8.2, 8.4, 9.4, 9.8, 18.2, 18.3_

- [ ] 6.4 `nobreak` の台本を待たせ、待つ台本をそのまま答える
  - 待つ台本の最後に入れ、応答には待つ台本を載せる。同じ処理の中で始まったなら、始まった台本を載せる
  - 始まるときの出どころ・送り手・種類の語は、その要求の値とする
  - ゴーストの終了か切り替えで捨てられたとき、今の捨てた記録が SSTP の台本でも残る
  - 今の台詞の後に順に始まること・待つ間の答え・すぐ始まったときの答え・捨てた記録のテストが通る
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 待つ間に始まる場合の答えが違う_
  - _Requirements: 3.3, 3.5, 8.3, 8.7_

- [ ] 6.5 イベントを GET で送り、応答の台本を台詞にする
  - `Reference*` を番号も値も変えずに送り、応答の台本を新しい台詞として始める。要求の台本は使わない。`nobreak` ならイベントはすぐ送り、応答の台本だけを待たせる
  - 応答の台本のレベルは、要求と応答の低い方とする。要求が `external` なら、応答が `local` でも `external` のままにする。その台本の `OnTranslate` では、`Sender` は `areka`、`SenderType` は元のイベントの値のまま、レベルは下げた値とする
  - `strict` と `notranslate` は、応答の台本にも効かせる。`OnCommunicate` でないイベントへの応答の台本には、種類の語を付けない
  - 2 つの赤を先に見る。6.1〜6.3 で入れた守りを手元で外して赤にし、戻して緑にする。⑴ 値の検査を外すと、全角の空白だけの名前と Reference の単独の CR でゴーストが終わる。⑵ 結果の置き場を空にする所と、置くのを SSTP の頼みに限る所を外すと、MCP の台本の後に台本を返さないイベントを送ったとき、前の台本が応答に載る
  - 応答の台本・エラーの応答・SHIORI との通信の失敗・`nobreak`・`strict`・`notranslate`・種類の語・レベル・応答の台本の `OnTranslate` の見出しと、検査に落ちた後もゴーストが続くことのテストが通る
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 応答の種類ごとに結果が違う_
  - _Requirements: 3.4, 7.3, 7.5, 8.2, 8.3, 8.4, 9.1, 9.4, 9.7, 10.5, 10.7_

- [ ] 6.6 応答に台本が無いとき、要求の台本へ切り替える
  - 応答が台本なしかエラーなら、要求の台本を 6.3・6.4 の道で始める。その台本も無ければ、今の台詞を続ける
  - 切り替えた台本には、要求の台本用の出どころを使う。元のイベントの名前と Reference を、出どころ・喋りの知らせ・記録に付けない
  - 切り替えた台本も翻訳に通る。`strict` と `notranslate` も効かせる
  - 台本なし・エラー・`nobreak`・台本もイベントの答えも無い場合で、始まる台本・翻訳・出どころ・種類の語のテストが通る
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 応答の元のイベントが付くのを外す印が要る_
  - _Requirements: 7.3, 7.4, 7.8, 8.2, 8.4, 9.4_

- [ ] 6.7 運ぶヘッダを、イベントの要求と応答の間で往復させる
  - 要求の組を、頭を `X-SSTP-PassThru-` にしてイベントの要求に付ける。応答の同じ頭の見出しだけを、名前と値を変えずに結果へ入れる（M6）
  - イベントが無い要求では使わない。前の問い合わせの組を次の結果に残さない
  - 台本が無くヘッダだけが在る結果・MCP の頭の見出しが混ざらないこと・続けて 2 件のテストが通る
  - _Boundary: ReceiveArm_
  - _Dispatch: mechanical — MCP の問い合わせと同じ仕組みを頭を替えて使う_
  - _Requirements: 3.4, 9.5, 9.6_

- [ ] 6.8 `notify` のイベントを、応答の要らない形で送る
  - 任意の名前のイベントを NOTIFY で組んで送り、台詞に触らずに空の結果を答える。要求の台本はここでは始めない
  - 運ぶヘッダと出どころは GET と同じに付ける
  - NOTIFY で 1 度だけ届くこと、今の台詞・選択肢・待つ台本が変わらないこと、普段でない相では送らないことのテストが通る
  - _Boundary: ReceiveArm_
  - _Dispatch: mechanical — GET の組み方を NOTIFY に写す_
  - _Requirements: 8.6_

- [ ] 6.9 SSTP の台詞の中断を `OnSSTPBreak` で知らせる
  - 止まった台詞の送り手が SSTP なら `OnSSTPBreak`、ほかは今の `OnBalloonBreak` を送る。Reference・送る時・送らない時は同じ関数のままにする（M8）
  - 印の値の有無では決めない。選択肢の `script:` で続いた台本は、元の送り手を引き継ぐ
  - 許可の表と、台本を載せるので中身を記録に出さないイベントの表に `OnSSTPBreak` を足す。`OnSSTPBlacklisting` は送らない
  - SSTP・Owned の SSTP・MCP・ゴーストの台詞で名前が分かれること、応答の台本が再生されること、置き換えでは送らないこと、読み終えて閉じたら `OnBalloonClose` のままのこと、終了の途中では送らないこと、台本が記録に出ないことのテストが通る
  - _Boundary: BreakEvent_
  - _Depends: 6.3_
  - _Dispatch: mechanical — 名前の選び分けと表の 2 行_
  - _Requirements: 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7_

- [ ] 7. ゴーストの `sstp.*` の設定と、OS の標準の文字コードを読む
- [ ] 7.1 (P) descript の `sstp.allowunspecifiedsend` と `sstp.alwaystranslate` を読む
  - 前後の空白を除き、前者は `0` だけを偽、後者は `1` だけを真とする。無いかほかの値なら既定（真・偽）とする
  - 書かれた値・無い・ほかの値・空白つきのテストと、`areka-parsers` の今のテストが通る
  - _Boundary: MountModel_
  - _Depends: 1.14_
  - _Dispatch: mechanical — 今の descript の欄と同じ形に 2 つ足す_
  - _Requirements: 8.2, 10.2_

- [ ] 7.2 2 つの値を、席の部品として持つ
  - 席を据えるとき・据え直すとき・descript を読み直したときの 3 か所で写す
  - 3 つの場面のそれぞれで、descript の値を替えた後に部品が新しい値になるテストが通る
  - _Boundary: SstpSettings_
  - _Dispatch: mechanical — 写す 3 か所を設計が与える_
  - _Requirements: 8.2, 10.2_

- [ ] 7.3 (P) OS の標準の文字コードの番号を、本体から引けるようにする
  - 束縛の指示書に 1 行足し、道具で作り直す。起動のときに 1 度だけ引き、3.3 の表で文字コードにする
  - 束縛の作り直しの検査が緑になり、日本語の Windows で Shift_JIS が選ばれる（M22）
  - _Boundary: 束縛_
  - _Depends: 3.3_
  - _Dispatch: mechanical — 指示書の 1 行と、引く 1 か所_
  - _Requirements: 2.4_

- [ ] 8. UI スレッドの入口を作り、`SEND` と `NOTIFY` を端から端まで通す
- [ ] 8.1 後から答える置き場を、返事の型によらない形にする
  - MCP の道具と SSTP の返事を、同じ置き場で預かれるようにする。待つ側が居なくなっても最後まで続ける預け方を、もう 1 つ足す
  - 2 つの預け方の違い・2 つの型が混ざった並び・閉じたときに全部が手放されることのテストと、MCP の今のテストが期待値を変えずに通る
  - _Boundary: SstpDesk_
  - _Depends: 4.1_
  - _Dispatch: standard — 今の置き場の順と捨て方を保つ_
  - _Requirements: 10.6, 18.2_

- [ ] 8.2 起動中のゴーストの事実を、席から集める
  - 起動した順に、名前・本体側と相方側の名・窓の番号・表示中かを集める。窓の番号は下 32 ビットを使う
  - 実行系が無く、読み直しか切り替えの印だけが在る席は「途中」とする。相方側の名は、フォルダの descript から読む。実行系も印も在る席は途中とせず、kanade の答えに任せる
  - 席は要求 1 件ごとに読み直す。UUID は、10.3 でつながるまで「分からない」とする
  - 1 体・2 体・交代モード・読み直しの途中・切り替えの途中のテストが通る
  - _Boundary: SeatFacts_
  - _Depends: 3.1_
  - _Dispatch: standard — 途中の席の値を別の所から集める_
  - _Requirements: 5.1, 5.2, 5.3, 5.6, 5.12_

- [ ] 8.3 受け口を据え、喋らせる要求を宛先の kanade への依頼に直す
  - 受け口を World に据え、入力の段の MCP の汲みの後に回す。終了を始めた所で外し、預かった要求を手放す
  - 宛先と台本を選び、`Option` の語・レベル・送り主の名前・`SecurityOrigin`・`Reference*` を依頼に写す。同じ名前のゴーストが 2 体以上当たれば警告を残す。`notify` の要求は、9.5 までは 501 とする。受け付けた要求には、8.4 で結果を写すまで 500 を返す
  - 運ぶヘッダの組を作れなければ、送らずに 400 とする。読みの段で残した組は、kanade の組の作りが 1 つも断らないことを確かめる
  - 決まった宛先の名前と、断りの理由を返事に添え、4.9 の記録に出す
  - 偽の kanade に届いた依頼の中身・2 体の宛先・404・503（1 体も居ない）・宛先の名前と理由が載った記録・終了の後の 503 のテストが通る
  - _Boundary: SstpDesk, SpeakDesk_
  - _Depends: 3.11, 3.12, 4.9, 6.7_
  - _Dispatch: standard — 選びと依頼をつなぐ_
  - _Requirements: 5.9, 5.11, 7.2, 7.3, 8.3, 8.4, 9.3, 9.5, 18.1_

- [ ] 8.4 kanade の結果を、UI スレッドを待たせずに応答へ写す
  - 結果は、設計の「SpeakDesk」の表のとおりに 200・204・400・409・500・503 へ写す。返信端が落ちたときと送れないときは 500 とする
  - kanade の返事は、後から答える置き場で毎フレーム覗く
  - 偽の kanade で、表の全部の行と、返事を待つ間もほかの要求に答えることのテストが通る
  - _Boundary: SpeakDesk_
  - _Dispatch: mechanical — 写しの表を設計が与える_
  - _Requirements: 1.5, 3.3, 3.4, 3.5, 10.5_

- [ ] 8.5 本物の接続から SHIORI までを通すテストの足場を作る
  - 待ち受け・World・本物の kanade・台本どおりに答える SHIORI を 1 つに組み、短い待ち時間を渡せるようにする。1 体と 2 体の両方で組める。要求の送り手も部品として置く
  - 窓を作らずに、いつもの `cargo test` で回せるかを最初に確かめる。回せなければ、受け口から UI の入口までと、UI の入口から SHIORI までの 2 つの足場に分け、理由を `research.md` に書く。分けたときは、後のタスクの通しのテストも 2 つに分けて行い、つなぎ目は実機（11.6・17.4・19.7）で見る
  - 今の MCP の道具 1 つを足場の接続から呼び、SHIORI まで届いて答えが返るテストが、続けて 3 回通る（分けたときは、2 つの足場のそれぞれで通す）
  - _Boundary: 通しの足場_
  - _Dispatch: standard — 別々に在るテストの部品を組み合わせる_
  - _Requirements: 18.4_

- [ ] 8.6 本体の起動に結線し、道具からの `SEND` で台詞を出す
  - 待ち受けを始める所で SSTP の口を渡す。番号を指定しない起動・`--sstp-listen`・環境変数・待ち受けない指定で、MCP の動きが変わらない
  - 8.5 の足場で、`SEND` と `Event` つきの `NOTIFY` を送ると、台詞が始まり、`200` と再生した台本が返る。長い台本でも、台詞の途中で応答が返る。同じ番号で MCP も答える
  - 2 体の起動で、名指ししたゴーストだけが喋る。記録に、送り主・メソッド・宛先・番号が 1 件で残る
  - 上の全部のテストが通る
  - _Boundary: Listener, SstpDesk_
  - _Depends: 4.5, 7.3_
  - _Dispatch: standard — 受け口から SHIORI までを通す_
  - _Requirements: 1.1, 1.3, 1.6, 3.5, 7.1, 7.2, 7.3, 18.1, 18.4_

- [ ] 8.7 宛先のゴーストの `sstp.*` の設定に従う
  - `sstp.allowunspecifiedsend` が 0 で名指しが無ければ 420 とし、ほかのゴーストへ回さない。`IfGhost` が合わないときに既定の台本を使わせない（M14）
  - `sstp.alwaystranslate` が 1 なら、`notranslate` を無視して渡す
  - 2 体のうち宛先だけが 0 のとき・名指しの 4 通り・`IfGhost` が合わないとき・`notranslate` の有る無しのテストが通る
  - _Boundary: SpeakDesk_
  - _Depends: 7.2_
  - _Dispatch: mechanical — 1 つの部品の値で 2 つの判断を足す_
  - _Requirements: 6.5, 8.2, 10.2_

- [ ] 8.8 隠れたゴーストと、途中のゴーストへの要求を断る
  - 交代モードで隠れ、台本が既に待っている席なら 409 とする。待っていなければ、MCP の台本と同じに受けて待たせる
  - 読み直しか切り替えの途中の席なら 503 とする。ほかの席へは回さない。断りの理由を記録に出す
  - 断る順は設計の「調べる順」のとおりとし、どの断りでもゴーストへ何も送らない
  - 隠れて待っていない・隠れて待っている・途中・設定の断りとの重なりと、断られた後もゴーストが動き続けることのテストが通る
  - _Boundary: SpeakDesk_
  - _Dispatch: standard — 交代モードと途中の席の組み合わせ_
  - _Requirements: 5.10, 5.12, 10.3_

- [ ] 8.9 時間切れと、途中で止まったゴーストに答える
  - ゴーストが 10 秒で答えなければ 408（記録の理由は `no_reply`）を返す。渡した依頼は取り消さず、後から届いた応答の台本は再生する
  - 処理の途中でゴーストが止まったら 500、アプリの終了の途中なら 503（理由は `shutting_down`）とする。どの場合も areka を終わらせない
  - 応答の前に送り手が切断しても、始めた台詞を取り消さない
  - 答えない SHIORI・途中で止まる SHIORI・終了の途中・先に切る送り手の 4 つのテストが、短い待ち時間で通る
  - _Boundary: SpeakDesk_
  - _Dispatch: standard — 遅れて届く答えの扱いを確かめる_
  - _Requirements: 3.10, 10.5, 10.6, 10.7_

- [ ] 9. `Option: notify` の台本から、許すタグだけを実行する
- [ ] 9.1 台詞の外から頼まれた `\![raise]` と `\![notify]` を、kanade が受けられるようにする
  - 頼みの台詞の番号を省けるようにし、省いた頼みは今の台詞の番号と照らさない。番号の在る頼みは今のままにする。台本の受け口（`areka-ghost`）の側は、今までどおり番号を付けて送る
  - 番号の無い頼みが、台詞の無いときも、別の台詞の間も届くことと、今の `\![raise]` のテストが期待値を変えずに通ることを確かめる
  - _Boundary: ScriptRaise_
  - _Dispatch: mechanical — 欄を省ける形にして照らしを 1 つ外す_
  - _Requirements: 8.6, 18.3_

- [ ] 9.2 (P) `\![get,property]` の値の読みと依頼の組み立てを、台詞の外からも呼べるようにする
  - 引数から値を読んで依頼を組む所を関数に出し、今の受け口もそれを使う
  - `areka-ghost` の今のテストが期待値を変えずに通り、関数を直に呼ぶテストが同じ依頼を返す
  - _Boundary: PropGetSink_
  - _Depends: 1.14_
  - _Dispatch: mechanical — 関数への取り出しだけ_
  - _Requirements: 8.6, 18.3_

- [ ] 9.3 イベントを起こす 4 つのタグを実行する
  - 要求の台本を読み、`\![raise]`・`\![notify]`・`\![raiseother]`・`\![notifyother]` を書かれた順に実行する。今の台詞は替えない。後の 2 つは、`areka-session` の今の送りの関数を公開して呼び、同じクレートの今のテストは変えない
  - ほかの字とタグと `\![parallel]` の印は読み飛ばし、数を 1 件の記録に残す
  - `\![raise]` への応答の台本は、台本の `\![raise]` と同じに扱い、今の台詞を替えてよい
  - 4 つのタグの行き先・順・読み飛ばした数・`\![raise]` の応答のテストが通る
  - _Boundary: NotifyTags_
  - _Depends: 5.1, 9.1_
  - _Dispatch: standard — 行き先が 2 種類あり、順を守る_
  - _Requirements: 8.6_

- [ ] 9.4 プロパティの 2 つのタグを、書かれた順に実行する
  - 書きも読みも、外のスレッドの同じ書きの列に積む。同じ要求の先の書きが済んだ値を読む
  - 台本の書きの列の送り口は使わない。実行系の外に複製を持つと、終了が終わらなくなる
  - 書いてから読んだ値・書けない名前・読み取り専用の起動のテストと、要求の直後にゴーストを終えても終了が終わるテストが通る
  - _Boundary: NotifyTags_
  - _Depends: 9.2_
  - _Dispatch: standard — 書きと終了の順に気を付ける_
  - _Requirements: 8.6_

- [ ] 9.5 `notify` の要求で、イベントの後にタグを実行する
  - 8.3 が置いた 501 を外す。kanade に受け付けるかを聞き、受け付けられたらイベントの NOTIFY → タグの順に行う。`Event` が無くても聞く。受け付けられなければ、タグも実行しない
  - 408 を返した後でも、受け付けられたらタグを実行する。待つ側の居ない組を捨てる預け方では、イベントだけが届いてタグが消える。その赤を先に見る
  - 応答は、実行した台本を載せずに 204 とする
  - 受け付け・断り・`Event` なし・408 の後のテストが通る
  - _Boundary: SpeakDesk, NotifyTags_
  - _Depends: 6.8, 8.1, 8.9_
  - _Dispatch: standard — 応答の後まで続く処理を預ける_
  - _Requirements: 3.4, 8.6, 10.6_

- [ ] 10. 先に着地している隣の spec に、段 1 の値をつなぐ
- [ ] 10.1 `balloon-markers` が着地していれば、印の値を渡す
  - 送り主・要求の `Marker`・出すかどうかを、台詞の付帯情報に入れる。`nodescript` が在ってレベルが `local` のときだけ出さない。送り主の名に何も足さない（M9）
  - 待つ台本にも、その要求の値を持たせる。続きの台詞の印は、2 で確かめた決めに従う
  - 着地していなければ、値の欄を作らずに台詞だけを再生し、同 spec への申し送りを 2 で作った一覧に入れる
  - つないだ値（要求の台本・イベントの応答・待った台本・`nodescript` の `local` と `external`）のテストか、`Marker` と `nodescript` の在る要求が、無い要求と同じに再生されるテストのどちらかが通る
  - _Boundary: SpeakDesk, ReceiveArm_
  - _Depends: 2, 8.4_
  - _Dispatch: standard — 着地の有無で仕事が変わる_
  - _Requirements: 8.5, 12.1, 12.2, 12.4, 12.5_

- [ ] 10.2 `ghost-communicate` が着地していれば、応答の `Marker` を SSTP の決まりで使う
  - `balloon-markers` と両方が着地していれば、応答に `Marker` が在るときにマーカーの文字だけを替える。送り主と出すかどうかは替えない。出さない台詞では何も替えない。待つ列へ入れる道でも同じにする
  - 組のヘッダの在る応答も、同 spec の応答の読みを通ることを確かめる
  - `balloon-markers` だけなら、応答の `Marker` を読まずに要求の `Marker` だけを使う。どちらも無ければコードは変えない。つながない場合は、申し送りを 2 で作った一覧に入れる
  - 両方なら応答だけ・要求だけ・両方・出さない台詞のテスト、`balloon-markers` だけなら要求の `Marker` を使うテストが通る。どちらも無ければ、申し送りの文が一覧に在る
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 着地の有無で仕事が変わる_
  - _Requirements: 12.3_

- [ ] 10.3 `ghost-uuid` が着地していれば、宛先を UUID で決める
  - 起動中のゴーストの UUID を席の事実に入れる。`ReceiverGhostUUID`・`ReceiverGhostName`・`IfGhost` のどれに書かれても照らす
  - 着地していなければ「分からない」のままにし、申し送りを 2 で作った一覧に入れる
  - つないだ 3 つの見出しのテストか、書かれた UUID が 404 になるテストのどちらかが通る
  - _Boundary: SeatFacts_
  - _Dispatch: mechanical — 値を 1 つ事実に入れる_
  - _Requirements: 5.4_

- [ ] 10.4 `sakura-time-critical` が着地していれば、`\t` の区間を 409 で断る
  - 区間の間は、Owned でも `nobreak` でもない要求を、イベントも送らずに「割り込めない」と答える。MCP と post の受け付けの判断には足さない
  - 着地していなければ判断を置かず、申し送りを 2 で作った一覧に入れる
  - つないだ場合は、区間の中と外・Owned・`nobreak`・MCP が今のままのテストが通る。つながない場合は、申し送りの文が一覧に在る
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 着地の有無で仕事が変わる_
  - _Requirements: 10.4_

- [ ] 11. 段 1 の文書と実機
- [ ] 11.1 (P) `doc/compat-architecture.md` に、段 1 の決めを書く
  - 設計の「`doc/compat-architecture.md` に書く項目」の 1・4〜13・16・17 を書く。15 のうち、返事の途中の `SEND` が 408 になることと、408 の後も台本とタグが続くことも書く。`Entry` を使わず 210 を返さないことは、正典と違う動きとして理由と、見直す条件（資料か SSP の測りが得られたとき）を添える
  - 今の行「要求の `SecurityOrigin` の値」「`OnTranslate` の Reference1」「SSTP との関係」を直す。測った結果と、測れなかった物も書く
  - 上の項目が全部在り、段 2 と段 3 の働きを「在る」と書いた文が無い
  - _Boundary: compat 文書_
  - _Depends: 9.5, 10.4_
  - _Dispatch: mechanical — 書く項目を設計が与える_
  - _Requirements: 18.7, 18.8_

- [ ] 11.2 (P) 起動の引数の説明と、影響の呼び名の表に SSTP を足す
  - 起動の引数・Claude Desktop・プライバシーの頁と配布の説明に、同じ番号で SSTP も受けることと、この PC の中だけであることを書く
  - 影響の記録の呼び名の表に `sstp:<送り主>` を足す
  - 書いた頁が実際の動きと合い、呼び名の表に `sstp:<送り主>` の行が在る。影響の表と説明を照らす今のテストが通る
  - _Boundary: 利用者の説明_
  - _Depends: 8.6_
  - _Dispatch: mechanical — 書く所と文を設計が与える_
  - _Requirements: 18.7_

- [ ] 11.3 (P) 網羅台帳の、段 1 で対応した行を直す
  - SSTP の要求と応答・`X-SSTP-PassThru-*` の 2 行・`SecurityOrigin`・`OnSSTPBreak`・`sstp.allowunspecifiedsend`・`sstp.alwaystranslate` を実際の対応に合わせる。使わない見出しと、まだ無いメソッドを `note` に書く
  - `OnSSTPBlacklisting` は、送らない理由を `note` に書く
  - `ukadoc-survey` のテストが通る
  - _Boundary: 網羅台帳_
  - _Depends: 9.5, 10.4_
  - _Dispatch: mechanical — 行と値の写し_
  - _Requirements: 11.7, 18.6_

- [ ] 11.4 (P) steering と、配布の通知の文書に新しいクレートを足す
  - `structure.md` と `tech.md` に `areka-sstp`・`areka-mcp` の依存（中継の道具も間接に引く）・tokio の機能を書く
  - `THIRD-PARTY-NOTICES.md` を道具で作り直し、`Cargo.lock` に外部クレートが増えていないことを見る
  - 依存とライセンスの検査が通る
  - _Boundary: steering, 通知の文書_
  - _Depends: 8.6_
  - _Dispatch: mechanical — 書く所を設計が与え、通知は道具が作る_
  - _Requirements: 18.7_

- [ ] 11.5 段 1 だけで、今の働きが壊れていないことを確かめる
  - 触ったクレートのテストを全部通し、MCP と post の今のテストの期待値が 1 つも変わっていないことを差分で見る
  - まだ無い物への答えをテストで固定する。`COMMUNICATE`・`GIVE`・`EXECUTE` は 501、`/api/sstp/v1` は 404、`ID` は名前だけが記録に残り、`uniqueid` は送られない
  - 設計の「直す前の動きを赤にするテスト」の 4 つが全部在り、緑である
  - 上の 3 つの結果が `research.md` に在り、この段だけで `main` に入れても壊れる働きが無い
  - _Boundary: 段の区切り_
  - _Dispatch: standard — 差分とテストから壊れを見つける_
  - _Requirements: 18.2, 18.3, 18.4_

- [ ] 11.6 段 1 の実機を、1 体と 2 体の起動で確かめる
  - 1.1 の道具で `SEND` と `NOTIFY` を送り、台詞・応答・同じ番号の MCP の答えを見る。2 体では、名指しの有る無しで届くゴーストを見る
  - `Option` の各語・途中で止めた台詞の `OnSSTPBreak`・4 MiB を超える要求の 413・続けて送る接続を見る
  - 送った要求・返ったバイト列・見えた台詞の記録が `research.md` に在り、食い違いは直してから次の段へ進む
  - _Boundary: 実機_
  - _Dispatch: standard — 食い違いを見分けて直す所を決める_
  - _Requirements: 18.5_

- [ ] 12. ゴースト自身の部品が送る Owned SSTP を受ける
- [ ] 12.1 (P) 推測できない ID を作り、値を記録に出さない型にする
  - OS の乱数から 16 バイトを直に取り、32 桁の 16 進にする（M11）。`rand` への依存を `areka-kanade` に 1 行足す。外部クレートは増やさない
  - `Debug` は中身を出さず、`Display` は持たない。乱数を取れなければ `error!` を残して値なしとする
  - 作るたびに違う値になること・形・`Debug` に値が出ないこと・乱数を取れないときに値なしになることのテストが通る
  - _Boundary: OwnedId_
  - _Depends: 11.6_
  - _Dispatch: standard, effort high — 制限を越える印なので、漏れの道を全部見る_
  - _Requirements: 17.1, 17.7_

- [ ] 12.2 起動の並びの中で、`uniqueid` を 1 度だけ知らせる
  - `OnInitialize` の答えの後の一括の先頭に、ID を Reference0 に入れた NOTIFY を足す。起動の相は増やさない。値が無い設定では送らない
  - 許可の表に `uniqueid` を足し、中身を記録に出さないイベントに加える
  - 値の在る起動で 1 度だけ、起動の台本より前に届くことと、値の無い起動の並びを固定する今のテストが期待値を変えずに通ることを確かめる。SHIORI/2.x の相手には、今の線の決まりのとおり `GET Sentence` として届く
  - _Boundary: BootNotice_
  - _Dispatch: standard, effort high — 起動の並びを変えずに 1 件足す_
  - _Requirements: 17.1, 17.7_

- [ ] 12.3 SHIORI を読み込むたびに新しい ID を渡し、席から読めるようにする
  - 実行系を起こすたびに作り、kanade の設定と実行系の両方に持たせる。ファイルに書かない。`crates/areka-ghost/src/runtime.rs` に足すのは 10 行までとする
  - 起動と SHIORI の読み直しで値が替わり、`uniqueid` がそれぞれ 1 度ずつ届き、席から読む値と同じである
  - 起動の通しのテストの期待値を、増えた 1 件に合わせて直し、`areka-ghost` と `areka-session` のテストが通る
  - _Boundary: OwnedId, BootNotice_
  - _Dispatch: standard, effort high — 3 つのクレートに秘密の値を渡す_
  - _Requirements: 17.1_

- [ ] 12.4 (P) 要求の `ID` を、値の漏れない形で読む
  - `ID` を使わない見出しの控えから外し、比べることだけができる値にする。`Debug` は中身を出さない
  - `ID` を持つ要求の全体を `Debug` で書いても、値が出ないテストが通る
  - _Boundary: RequestReader_
  - _Depends: 11.6_
  - _Dispatch: standard, effort high — 値の漏れない型にする_
  - _Requirements: 17.7_

- [ ] 12.5 `ID` の持ち主のゴーストを引く
  - Socket の要求だけ、起動中のゴーストに最後に知らせた ID と比べる。読み直しの途中の席は持ち主にならない。HTTP の要求では、届き方だけを見て照らさない
  - 一致しないとき・HTTP で無視したときの記録を、値を載せずに残す。要求は断らない
  - Socket の一致・不一致・読み直しの前の古い値・HTTP で正しい値（`Origin` がこの PC の中で `local` の要求を含む）・ID を作れなかったゴーストのテストが通る
  - _Boundary: OwnerLookup_
  - _Depends: 12.3, 12.4_
  - _Dispatch: standard, effort high — 制限を越える判定なので、抜け道を全部見る_
  - _Requirements: 17.2, 17.6_

- [ ] 12.6 Owned の要求を、ゴースト内部と同じ強さで扱う
  - レベルは、書かれた値によらず `local` とする。名指しが無ければ ID の持ち主を宛先にする（M10）。`sstp.allowunspecifiedsend` で断らず、`IfGhost` が合わないときの既定の台本も使う。`\t` の区間を理由に断らない（`sakura-time-critical` が着地しているとき）
  - 台本は MCP の `sakurascript` と同じ強さで再生し、種類の語に `owned` を足す
  - `external` と書かれた Owned・名指しが無い Owned（2 体）・設定が 0 のゴースト・通常の SSTP に禁じるタグ・種類の語・止めたときの `OnSSTPBreak`・着地していれば区間の中の要求が通ることのテストが通る
  - _Boundary: SpeakDesk_
  - _Dispatch: standard, effort high — 制限を越える扱いで、外す断りを過不足なく選ぶ_
  - _Requirements: 9.2, 17.4, 17.5_

- [ ] 12.7 `ghost-fmo` が着地していれば、FMO の識別 ID も持ち主とみなす
  - Socket の要求だけ、起動中のゴーストの FMO の識別 ID とも比べる。HTTP では比べない
  - 着地していなければコードは変えず、設計の申し送りの文を 2 で作った一覧に入れる
  - つないだ Socket と HTTP のテストか、FMO の形の ID が普通の SSTP として扱われるテストのどちらかが通る
  - _Boundary: OwnerLookup_
  - _Dispatch: standard, effort high — 制限を越える判定に値を足す_
  - _Requirements: 17.3_

- [ ] 12.8 ID が記録のどこにも出ないことを固定する
  - `uniqueid` を送る起動・読み直し・一致する要求・一致しない要求・HTTP の要求を続けて行い、いちばん細かい段まで記録を捕まえる
  - 記録の全文と、MCP の `get_log` の答えに、作った ID も送った `ID` も無い。32bit の補助へ送る道でも同じことを確かめる
  - 設計の「ID を記録に出さない守り」の表の全部の行を見る。`panic!` と `expect` の文に ID を入れていないことも確かめる
  - 上のテストが通り、表の全部の行に守りが在る
  - _Boundary: OwnedId, OwnerLookup_
  - _Dispatch: standard, effort high — 漏れの道を全部見る_
  - _Requirements: 17.7_

- [ ] 13. `COMMUNICATE` と `GIVE` を受ける
- [ ] 13.1 (P) `COMMUNICATE` の要求を `OnCommunicate` に直す
  - Reference0 は送り主（大小を問わず `user` なら `user`）、1 は `Sentence`、2 以降は要求の Reference0 以降とする（M13）
  - `Surface` を値のまま持つ。`Sentence` が無いか空なら 400、`Sentence` か `Surface` に CR・LF・NUL が在れば 400 とする
  - 501 だった `COMMUNICATE` が読めるようになり、Reference の全部（抜けた番号と 1024 以上を含む）・`user` の大小・400 のテストが通る
  - _Boundary: MethodReader_
  - _Depends: 12.4_
  - _Dispatch: mechanical — 対応を設計が与える_
  - _Requirements: 7.6, 13.1, 13.2, 13.4_

- [ ] 13.2 `GIVE` の要求を `OnCommunicate` か `OnMusicPlay` に直す
  - `Document` は Reference0 を `user`、1 を値とした `OnCommunicate`、`Song` は Reference0 を値とした `OnMusicPlay` とする
  - 両方在れば `Document` を使い、`Song` を使わなかったことを控えに残す。どちらも無ければ 400 とする
  - 4 つの組み合わせのテストが通る
  - _Boundary: MethodReader_
  - _Dispatch: mechanical — 対応を設計が与える_
  - _Requirements: 14.1, 14.2, 14.3_

- [ ] 13.3 (P) `OnCommunicate` の要求に `Surface` の見出しを書く
  - 運ぶヘッダと並べて、見出しの先頭に書く。`Surface` が無ければ何も書かない。イベントの種類は増やさない
  - `Surface` だけ・運ぶヘッダだけ・両方の要求のバイト列のテストが通る
  - _Boundary: ReceiveArm_
  - _Depends: 6.7, 11.6_
  - _Dispatch: mechanical — 運ぶヘッダの並びに 1 つ足す_
  - _Requirements: 13.3_

- [ ] 13.4 descript の `sstp.allowcommunicate` を、席の部品として持つ
  - `ghost-communicate` が着地していれば同 spec の値と部品を使い、コードは足さない。無ければ同じ名前と同じ場所に作り、7.2 と同じ 3 か所で写す。`0` だけを偽とする
  - 席を据えるとき・据え直すとき・descript を読み直したときに、部品が新しい値になるテストが通る
  - _Boundary: MountModel, SstpSettings_
  - _Dispatch: mechanical — 7.1 と 7.2 と同じ形で 1 つ足す_
  - _Requirements: 13.5_

- [ ] 13.5 話しかけを受けないゴーストへの `COMMUNICATE` を断る
  - `sstp.allowcommunicate` が 0 の宛先への `COMMUNICATE` は 420 とし、何も送らない。`GIVE` と Owned の要求は、これを理由に断らない
  - `sstp.allowunspecifiedsend` が 0 なら、名指しの無い `COMMUNICATE` と `GIVE` も 420 とする（M14）
  - `COMMUNICATE`・`GIVE`・`SEND`・Owned と、2 つの設定を掛け合わせた表のテストが通る
  - _Boundary: SpeakDesk_
  - _Depends: 12.6, 13.1, 13.2_
  - _Dispatch: mechanical — 断りの表を設計が与える_
  - _Requirements: 10.2, 13.5, 14.4, 17.4_

- [ ] 13.6 `OnCommunicate` の出どころの語に `communicate` を入れる
  - 要求の `SenderType` を `external,sstp,communicate` とする。応答の台本の種類の語には `communicate` を入れ、`external` なら `remote`、Owned なら `owned` も足す
  - `OnCommunicate` かどうかはイベントの名前で決め、`SEND` で `Event: OnCommunicate` を送ったときも同じにする。`OnMusicPlay` の応答には語を付けない。`ghost-communicate` が着地していれば、同 spec の語の作りに `owned` と `remote` を足して使う
  - 3 つの送り方とレベル・Owned の組み合わせで、`SenderType`・`OnTranslate` の Reference1・喋りの知らせのテストが通る
  - _Boundary: OriginWords_
  - _Depends: 5.3, 6.5_
  - _Dispatch: standard — 2 つの spec の語の作りを 1 つにする_
  - _Requirements: 9.1, 13.6_

- [ ] 13.7 `COMMUNICATE` と `GIVE` を、SHIORI/3.0 と 2.x のゴーストで通す
  - 8.5 の足場に SHIORI/2.x の相手を足す。接続から 2 つのメソッドを送り、届いたイベントの名前・Reference・`Surface` と、応答の台本が台詞になって `Script` で返ることを確かめる。応答の台本は `Event` と同じ決まりで扱う（`nobreak`・`notranslate`・`strict`・応答が無いとき）
  - SHIORI/2.x の相手にも、`COMMUNICATE` と `GIVE` の `OnCommunicate` が届く
  - 3.0 と 2.x の通しのテストが通る
  - _Boundary: SpeakDesk, ReceiveArm_
  - _Depends: 8.6, 13.3, 13.5, 13.6_
  - _Dispatch: standard — 受け口から 2 種類の SHIORI までを通す_
  - _Requirements: 13.1, 13.8, 14.5, 18.4_

- [ ] 13.8 `ghost-communicate` が着地していれば、応答の宛先を同じ決まりで扱う
  - `OnCommunicate` への応答に起動中の areka のゴーストへの宛先が在れば、同 spec の会話の道へ渡す。areka の外のゴーストへの送り返しは `direct-sstp` の持ち物なので行わない
  - 着地していなければ宛先を読まずに台本だけを再生し、申し送りを 2 で作った一覧に入れる
  - つないだ 2 体の会話のテストか、宛先が在っても台本だけが再生されるテストのどちらかが通る
  - _Boundary: ReceiveArm_
  - _Dispatch: standard — 着地の有無で仕事が変わる_
  - _Requirements: 13.7_

- [ ] 14. `EXECUTE` に答える
- [ ] 14.1 (P) 命令の表と、パラメータの読みを作る
  - 命令の名前を `Command` から読み、パラメータは大かっこの中か `Reference0` 以降から読む。両方在れば大かっこの中を使う。引用符は見ない。無いか空なら 400 とする
  - 正典の 33 個と、答えが決まっている命令（501・420）・0 件の一覧・表に無い命令を、設計の表のとおりに分ける。「待つ」の 9 個はつなぐまで 501 とする。Reference の番号の決まりは 3.8 の読みを使う。リモート不可の 9 個に印を付ける
  - 命令の型と、メソッドの種類 `EXECUTE` を足す。本体の振り分けには 501 を返す腕を 1 つ置き、14.2 が置き換える
  - 33 個の全部の答えとリモート不可の印・大かっこと Reference の両方・表に無い名前のテストが通り、ワークスペースの組み立てが通る
  - _Boundary: CommandTable, SstpDesk_
  - _Depends: 13.2_
  - _Dispatch: mechanical — 33 行の答えを設計と要件が与える_
  - _Requirements: 15.1, 15.8, 15.9_

- [ ] 14.2 `EXECUTE` の入口を作り、決まった断りを順に返す
  - 持ち主とレベルを決めた後、宛先を選ぶ前に、リモート不可の命令が `external` なら 420、答えの決まっている命令ならその番号を返す。Owned の要求は `local` として扱う
  - `sstp.allowunspecifiedsend` は見ない（M14）。途中の席では、実行系の要る命令を 503 とする
  - `SetTimeShift` はエラーログに警告を残す。0 件の一覧は 200 で返す。答えの決まっている命令は、名前が 4.9 の記録に残る
  - 「在る」の命令は、14.3〜14.8 と 15.4 でつなぐまで 501 とし、つないだタスクがその答えを外す
  - 今の台詞・待つ台本・印に触らない。断りの理由と宛先を、喋らせる要求と同じに記録へ出す
  - 断りの順・一致した ID と `external` を持つ `SetProperty` が 420 にならず、一致しない ID では 420 になること・居ないゴーストを名指したリモート不可の命令と答えの決まっている命令が、404 でなく 420 か 501 になること・まだつながない命令の 501・途中の席・2 体の宛先・話の途中に送っても台詞が続くことのテストが通る
  - _Boundary: ExecuteDesk_
  - _Depends: 12.6, 14.1_
  - _Dispatch: standard — 断りの順が喋らせる要求と違う_
  - _Requirements: 2.12, 15.3, 15.7, 15.8, 18.1_

- [ ] 14.3 名前と版の命令に答える
  - ゴーストの名（`\0名,\1名`）・ゴーストとシェルとバルーンの `name`・版の 2 つを、追加データとして返す。`name` が無ければフォルダの名前とする。版は `areka/<版>` と `<版>` とする（M15）
  - フォルダを読むシェルの名は、名前つきの外のスレッドで読み、そこから答える。この答え方は 14.6 と 15.4 でも使う
  - 6 つの命令の中身・`name` の無い物・途中の席のテストが通る
  - _Boundary: ExecuteDesk_
  - _Dispatch: standard — 外のスレッドから答える形をここで作る_
  - _Requirements: 15.2, 15.4_

- [ ] 14.4 `GetStatus` に答える
  - MCP の `get_status` と同じ判断で、当てはまる状態を返す。`scriptbusy` を含む。無くても 200 とする。途中の席は `scriptbusy` とする
  - 話の途中・何も無い・途中の席のテストが通り、MCP の答えは変わらない
  - _Boundary: ExecuteDesk_
  - _Dispatch: mechanical — MCP の道具と同じ問い合わせを写す_
  - _Requirements: 15.2_

- [ ] 14.5 `GetProperty` に答える
  - 宛先のゴーストから見えるプロパティの値を返す。値が無ければ 204 とする（M15）
  - SHIORI が返事を作る途中の要求にも、kanade を待たずに答える
  - 在る値・無い名前・2 体で違う値・答えない SHIORI のテストが通る
  - _Boundary: ExecuteDesk_
  - _Dispatch: mechanical — MCP の道具と同じ読み口を使う_
  - _Requirements: 15.5_

- [ ] 14.6 インストール済みの名前の一覧を返す
  - ゴースト・宛先のシェル・バルーンの `name` の一覧と、本体側の名の一覧（名の無いゴーストは除く）を返す。1 件ごとに改行し、本体側の名の一覧は空行で終える（M18）
  - 頼まれるたびに外のスレッドでフォルダを読む。並びはフォルダの名の順で、入っている物が変わらなければ毎回同じになる
  - 4 つの一覧の中身・`name` の無い物・2 回の並び・接続を保つときと保たないときの終わり方・読む間も画面の処理が進むことのテストが通る
  - _Boundary: ExecuteLists_
  - _Dispatch: standard — 走査を外で行い、終わり方を応答の形に合わせる_
  - _Requirements: 1.5, 15.2, 15.4_

- [ ] 14.7 `SetProperty` で書き、書き終えてから答える
  - 台本の `\![set,property]` と同じ決まりで、今の書きの列に積んで書く。書けたら 204、空の値・書けない名前は 400、読み取り専用の起動は 420、書きの失敗は 500 とする（M15）
  - 次の起動まで残る値は、台本で行ったときと同じ段で、`sstp:<送り主>` の名で影響の記録に残す
  - 結果の 5 通り・書いた値を `GetProperty` で読めること・影響の記録・時間切れの後も書き終えること・要求の直後でもゴーストの終了が終わることのテストが通る
  - _Boundary: ExecuteDesk_
  - _Depends: 5.2_
  - _Dispatch: standard — 書きの結果を番号に分け、記録も残す_
  - _Requirements: 9.9, 10.6, 15.6, 15.13_

- [ ] 14.8 `MoveAsync` で窓を動かし始める
  - パラメータを先に読み、1 つも無いか読めない物が在れば 400 とする。読めたら台本の `\![moveasync]` と同じ受け口へ合図を渡し、終わりを待たずに 204 とする。動かすのはスコープ 0 とする（M19）
  - 合図の中身・400 の場合・動く前に答えが返ることのテストが通る
  - _Boundary: ExecuteDesk_
  - _Dispatch: mechanical — 今の受け口に合図を 1 つ渡す_
  - _Requirements: 15.12_

- [ ] 15. `DumpSurface` で、サーフェスの絵を書き出す
- [ ] 15.1 (P) `DumpSurface` のパラメータを 2 つの形で読む
  - 正典の並び順と、`--dir=` などの形の両方を同じ値にする。`アニメーションID` が在れば 501 とし、`ゼロ位置切り出し` は読むだけとする
  - 2 つの形・正典の例の混ざった形・省いた値・`アニメーションID` のテストが通る
  - _Boundary: CommandTable_
  - _Depends: 14.1_
  - _Dispatch: standard — 2 つの書き方を同じ値にそろえる_
  - _Requirements: 15.10, 15.11_

- [ ] 15.2 書き出すサーフェスの番号を決める
  - 番号の並びの今の読み手を使う。`__system_surface_all__` は在る番号の全部、`__system_surface_defined__` はシェルの `surfaces*.txt` に書かれた番号とする
  - 書かれた番号を、今の公開の読み手から集められるかを最初に確かめる。集められなければ、`areka-parsers` に読み口を 1 つ足し、`research.md` に書く
  - 無い番号は飛ばして記録に残す。並びが無ければ空とする
  - 範囲・除外・2 つの名前・無い番号・並びなしのテストが通る
  - _Boundary: SurfaceDump, 書かれた番号の読み口_
  - _Dispatch: standard — 今の読み口で足りるかが分かっていない_
  - _Requirements: 15.11_

- [ ] 15.3 書き出す道が、決めたフォルダの下に在ることを確かめる
  - 1 枚目を書く前に、全部の書き出す道を調べる。相対の道は宛先の `ghost/master` を元にし、`..` と、在る所までのリンクを解いた道が、ゴースト・シェル・バルーンの置き場の下に在ることを求める。`prefix` に `:` が在れば断る（M17）
  - 1 枚でも外れれば、1 枚も書かずに 400 とエラーログにする
  - `prefix` の `..\`・絶対の道・`:`・リンクの先が外・1 枚だけ外れる並び・正しい 3 つの置き場のテストが通る
  - _Boundary: SurfaceDump_
  - _Dispatch: standard — 書く先の守りで、抜けの形が多い_
  - _Requirements: 15.10_

- [ ] 15.4 絵を合成して PNG で書き、書き終えてから答える
  - 1 フレームに 1 枚だけ合成し、PNG にすることと書き出しは外のスレッドで行う。408 を返した後も最後まで書く
  - 全部書けたら 204、並びが空なら書かずに 204、書けなければ 500 とする。読み取り専用の起動では 420 とする
  - 影響の記録を、台本で行ったときと同じ段で `sstp:<送り主>` の名で残す
  - 2 枚の書き出し・空の並び・読み取り専用・時間切れの後の書き終え・影響の記録のテストが通る。書いた PNG は MCP の `dump_surface` と同じ絵になる
  - _Boundary: SurfaceDump_
  - _Depends: 14.2, 15.1, 15.2, 15.3_
  - _Dispatch: standard — 合成と書き出しを 2 つのスレッドに分ける_
  - _Requirements: 9.9, 10.6, 15.3, 15.10, 15.11, 15.13_

- [ ] 16. 「待つ」の命令のうち、働きが着地している物をつなぐ
- [ ] 16.1 `ghost-fmo` が着地していれば、`GetFMO` に答える
  - areka のゴーストの分だけの FMO の中身を返す。`external` の要求には、パスを除き、窓の番号を 0 にして答える
  - 着地していなければ 501 のままにし、設計の申し送りの文を 2 で作った一覧に入れる
  - つないだ `local` と `external` のテストか、501 のテストのどちらかが通る
  - _Boundary: ExecuteDesk_
  - _Depends: 2, 14.2_
  - _Dispatch: standard — 着地の有無で仕事が変わる_
  - _Requirements: 15.7, 15.9_

- [ ] 16.2 `ghost-uuid` が着地していれば、UUID と metainfo の 6 つの一覧に答える
  - 14.6 と同じ走査の項目から作り、名前の一覧と並びをそろえる。値の無い物は空行とする
  - 着地していなければ 501 のままにし、申し送りを 2 で作った一覧に入れる
  - つないだ 6 つの一覧と並びのテストか、501 のテストのどちらかが通る
  - _Boundary: ExecuteLists_
  - _Depends: 14.6_
  - _Dispatch: standard — 着地の有無で仕事が変わる_
  - _Requirements: 15.4, 15.9_

- [ ] 16.3 `tasktray-ghost-icon` が着地していれば、`SetTrayIcon` を実行する
  - `\![set,tasktrayicon]` と同じ読み取りと受け口を使う。読めない引数は 400、`external` は 420 とする
  - 着地していなければ 501 のままにし、設計の申し送りの文を 2 で作った一覧に入れる
  - つないだ合図・400・420 のテストか、501 のテストのどちらかが通る
  - _Boundary: ExecuteDesk_
  - _Depends: 14.8_
  - _Dispatch: mechanical — 14.8 と同じ形で合図を 1 つ渡す_
  - _Requirements: 15.7, 15.9_

- [ ] 16.4 `tasktray-balloon` が着地していれば、`SetTrayBalloon` を実行する
  - `\![set,trayballoon]` と同じ読み取りと受け口を使う。本文が無ければ 400、`external` は 420 とする。知らせの記録の送り手は `sstp` と送り主の名にする
  - 着地していなければ 501 のままにし、設計の申し送りの文を 2 で作った一覧に入れる
  - つないだ合図・400・420・記録のテストか、501 のテストのどちらかが通る
  - _Boundary: ExecuteDesk_
  - _Dispatch: mechanical — 14.8 と同じ形で合図を 1 つ渡す_
  - _Requirements: 15.7, 15.9_

- [ ] 16.5 `EXECUTE` の 33 個の答えを、本物の接続で通して固定する
  - 「EXECUTE の命令」の表の全部の行を 1 つずつ送り、番号と中身が表と合うことを確かめる。つないだ命令は、つないだ後の答えとする
  - どの命令の後も、今の台詞・待つ台本・印が変わらない
  - 33 行と、表に無い命令 1 つのテストが通る。「待つ」の 9 個について、今の答えと理由の表が `research.md` に在る
  - _Boundary: ExecuteDesk, ExecuteLists, SurfaceDump_
  - _Depends: 14.3, 14.4, 14.5, 14.7, 15.4, 16.1, 16.2, 16.3, 16.4_
  - _Dispatch: mechanical — 期待の表を要件が与える_
  - _Requirements: 15.2, 15.3, 15.8, 15.9, 18.4_

- [ ] 17. 段 2 の文書と実機
- [ ] 17.1 (P) `doc/compat-architecture.md` に、段 2 の決めを書く
  - 設計の書く項目の 14（`EXECUTE` の番号と理由・版の形・`MoveAsync`・`DumpSurface` の範囲と負の座標）と 15 の `uniqueid` の時点と形、6 の Owned の宛先、16 の `communicate` と `owned` の語を書く
  - 段 1 で「無い」と書いた文のうち、段 2 で在るようになった物を直す
  - 上の項目が全部在り、SSP で測れなかった物に「未測」と在る
  - _Boundary: compat 文書_
  - _Depends: 13.8, 16.5_
  - _Dispatch: mechanical — 書く項目を設計が与える_
  - _Requirements: 18.7, 18.8_

- [ ] 17.2 (P) 網羅台帳の、段 2 で対応した行を直す
  - `uniqueid`・`OnCommunicate`・`sstp.allowcommunicate`・SSTP の要求の行を実際の対応に合わせ、501 と 420 を返す命令を `note` に書く
  - `ukadoc-survey` のテストが通る
  - _Boundary: 網羅台帳_
  - _Depends: 13.8, 16.5_
  - _Dispatch: mechanical — 行と値の写し_
  - _Requirements: 18.6_

- [ ] 17.3 段 2 までで、今の働きが壊れていないことを確かめる
  - 触ったクレートのテストを全部通し、MCP と post の今のテストの期待値が変わっていないことと、段 1 の `SEND`・`NOTIFY` の答えが同じことを見る
  - `/api/sstp/v1` が 404 のままであることを確かめる
  - 結果が `research.md` に在り、この段までで `main` に入れても壊れる働きが無い
  - _Boundary: 段の区切り_
  - _Dispatch: standard — 差分とテストから壊れを見つける_
  - _Requirements: 18.2, 18.3, 18.4_

- [ ] 17.4 段 2 の実機を、1 体と 2 体の起動で確かめる
  - `SEND`・`NOTIFY`・`COMMUNICATE`・`GIVE` と、`EXECUTE` の「在る」の命令を送り、台詞・応答・同じ番号の MCP の答えを見る。`COMMUNICATE` への返事を途中で止め、`OnSSTPBreak` が届くのを見る。`DumpSurface` の絵を開いて見る。`MoveAsync` で窓が動くのを見る
  - ゴーストが `uniqueid` で受けた ID を付けた `SEND` が Owned として扱われるのを、2 体で見る。読み直しの後は古い ID が効かないことと、記録に ID が無いことも見る
  - 送った要求・返ったバイト列・見えた物の記録が `research.md` に在り、食い違いは直してから次の段へ進む
  - _Boundary: 実機_
  - _Dispatch: standard — 食い違いを見分けて直す所を決める_
  - _Requirements: 17.7, 18.5_

- [ ] 18. SSTP over HTTP を受ける
- [ ] 18.1 `/api/sstp/v1` の入口を足し、HTTP としての誤りを断る
  - `Origin` と `Host` の検査は、今の MCP の口の 1 つの関数のまま使い、写しを作らない。HTTP の番号の型を使うのは、振り分けのファイルだけのままにする。調べる順は 403 → 405（`Allow: POST`）→ 415 → 411 とする
  - `Content-Type` は、`;` より前が `text/plain` なら受ける（M20）。`OPTIONS` は 405 のままとする
  - 4 つの番号と順・403 が MCP のパスと同じ答えになること・断ったときに口へ何も送らないことのテストが通る。ほかのパスの今のテストは期待値を変えない
  - _Boundary: HttpArm_
  - _Depends: 17.4_
  - _Dispatch: mechanical — 順と番号を設計が与える_
  - _Requirements: 16.3, 16.4_

- [ ] 18.2 本文を SSTP の要求として処理し、SSTP の応答を HTTP の 200 に載せて返す
  - 本文の終わりは `Content-Length` で決め、最後の空行が無くても読む。空行の後ろは使わない。SSTP の番号が誤りでも HTTP は 200 とする
  - `SecurityOrigin` は HTTP の `Origin` の値に置き換え、本文に在った値は名前だけを控えに残す。`Origin` が無ければ、本文に値が在っても `null` とする。レベルは 3.6 の表で決まる
  - 本文の `Connection` は見ず、応答にも書かない。応答の `Content-Type` には文字コードを付ける
  - 200 と 404 の応答・Shift_JIS の応答・`Origin` の有る無しと `SecurityLevel` の組み合わせ・本文の `SecurityOrigin`・接続の扱いのテストが通る。SSTP の断りも含め、要求 1 つに記録が 1 件、届き方つきで残る
  - _Boundary: HttpArm_
  - _Dispatch: standard — 本文の要求を Socket と同じ道へ載せる_
  - _Requirements: 16.1, 16.2, 16.5, 16.6, 16.8, 18.1_

- [ ] 18.3 4 MiB を超える本文に、HTTP の 200 で SSTP の 413 を返す
  - 4.4 と同じ長さと時間の中で残りの本文を読み捨ててから答える
  - ちょうど 4 MiB・1 バイト超え・送り続ける相手のテストが通り、記録も 1 件残る。MCP のパスの上限の答えは今のままである
  - _Boundary: HttpArm_
  - _Dispatch: mechanical — 読み捨ての決まりを写す_
  - _Requirements: 3.9, 16.2_

- [ ] 18.4 この PC の中のページが、応答を読めるようにする
  - `Origin` が在れば、このパスの全部の応答に、その `Origin` への許可と `Vary: Origin` を付ける。無ければ付けない
  - 200・405・415・411 の応答に付くこと、403 の答えと MCP のパスの見出しが今のままのことのテストが通る
  - _Boundary: HttpArm_
  - _Dispatch: mechanical — 付ける見出しを設計が与える_
  - _Requirements: 16.7_

- [ ] 18.5 HTTP から 5 つのメソッドを通し、Owned にならないことを固定する
  - 8.5 の足場で、5 つのメソッドが Socket と同じ応答を返すことを確かめる
  - 正しい `uniqueid` の ID を付けた要求（`Origin` がこの PC の中・`local`）が、Owned にならず、断られもせず、一致したかを応答に出さないことを確かめる
  - `external` の要求でリモート不可の命令が 420、`GetProperty` と一覧が 200 になることを確かめる
  - 上の全部のテストが通る
  - _Boundary: HttpArm, SstpDesk_
  - _Depends: 18.2_
  - _Dispatch: mechanical — 期待の表を設計が与える_
  - _Requirements: 15.7, 16.1, 16.5, 17.2, 17.6, 18.4_

- [ ] 19. 仕上げ
- [ ] 19.1 (P) `doc/compat-architecture.md` に、HTTP の決めを書く
  - この PC の中でない `Origin` を 403 で拒むことを、正典と違う動きとして理由を添えて書く。HTTP ではどの ID でも Owned にしないことも書く
  - 設計の「書く項目」の 1〜17 が全部在り、今の動きと違う文が無い
  - _Boundary: compat 文書_
  - _Depends: 18.5_
  - _Dispatch: mechanical — 書く項目を設計が与える_
  - _Requirements: 18.7_

- [ ] 19.2 (P) 利用者の説明に、この PC の中のページからできることを書く
  - 手元の開発用のサーバーのページなど、この PC の中から配ったページも HTTP で台本を送れ、インストールのタグまで動くことを、設計が挙げる頁に書く
  - 起動の引数・Claude Desktop・プライバシーの頁と配布の説明で、書いた中身が食い違わない
  - _Boundary: 利用者の説明_
  - _Depends: 18.5_
  - _Dispatch: mechanical — 書く所と文を設計が与える_
  - _Requirements: 18.7_

- [ ] 19.3 (P) 網羅台帳の、SSTP over HTTP の対応を書く
  - SSTP の行に HTTP の口と、403 で拒む差を書き、要件が挙げる全部の行が今の対応と合うことを見直す。台帳から作る生成物も直す
  - `ukadoc-survey` のテストが通る
  - _Boundary: 網羅台帳_
  - _Depends: 18.5_
  - _Dispatch: mechanical — 行と値の写し_
  - _Requirements: 18.6_

- [ ] 19.4 測りの表を、着地するコードと突き合わせる
  - M1〜M23 の行ごとに、1.14 で決めた答えとコードの答えが同じことを確かめる。違えばコードを直す
  - 測れなかった行は「未測」と、違ったときに直す所を `doc/compat-architecture.md` に残す
  - 23 行の全部に、確かめたテストの名前か「未測」が付く
  - _Boundary: 測りの反映_
  - _Depends: 1.14, 19.1_
  - _Dispatch: standard — 決めとコードの食い違いを探す_
  - _Requirements: 18.8_

- [ ] 19.5 直す所の無い隣の spec 4 本が、書いたとおりに動くことを確かめる
  - 着地している物だけを見る。`overlap-offscreen-events` では、受け付けの判断が今と同じである。`file-watch-directives` では、Owned でない SSTP の台本の監視のタグが断られる
  - `makoto-dll-host` では、`notranslate` の在る台本は変換を通らず、`sstp.alwaystranslate` が 1 なら通る。`property-catalog-lists` は、一覧の答えに使っていない
  - 4 本の行のそれぞれに、テストの名前か「未着地」か「使っていない」が在る表が `research.md` に在る
  - _Boundary: 隣の spec の確かめ_
  - _Depends: 2, 18.5_
  - _Dispatch: standard — 着地の有無で仕事が変わる_
  - _Requirements: 8.2, 9.8_

- [ ] 19.6 要件の全部の項目に、確かめが在ることを示す
  - 要件の 150 項目について、固定しているテストか、実機で見る場面を表にする。要件 18.4 が挙げる物は、全部テストで固定する。抜けが在ればテストを足す
  - 設計の「記録と文書」の表の全部の行が済んでいることを見る
  - `areka-sstp`・`areka-mcp`・`areka-talk`・`areka-kanade`・`areka-runtime`・`areka-parsers`・`areka-session`・`areka-ghost`・`areka` のテストが通る。MCP と post の今のテストの期待値を変えた所が無い
  - 150 行の表が `research.md` に在り、空の行が無い
  - _Boundary: 段の区切り_
  - _Depends: 18.4, 19.4, 19.5_
  - _Dispatch: standard — 抜けを見つけてテストを足す_
  - _Requirements: 18.2, 18.3, 18.4_

- [ ] 19.7 実機で、5 つのメソッドを Socket で、`SEND` を HTTP でも通す
  - 1 体と 2 体の起動で送り、台詞・応答・同じ番号の MCP の答えを見る
  - 手元のサーバーのページから HTTP で送り、台詞が出てページが応答を読めることを見る。この PC の外の `Origin` を付けた要求が 403 になることも見る
  - 19.6 の表で「実機」とした場面を全部見る
  - 送った要求・返ったバイト列・見えた物の記録が `research.md` に在り、食い違いが残っていない
  - _Boundary: 実機_
  - _Dispatch: standard — 食い違いを見分けて直す所を決める_
  - _Requirements: 16.4, 16.7, 18.5_

- [ ] 19.8 隣の spec へ渡す申し送りの一覧を仕上げる
  - つながなかった物（10.1〜10.4・12.7・13.4・13.6・13.8・16.1〜16.4）と、設計の「ほかの spec の文書へ足す文」（`ghost-fmo`・`tasktray-ghost-icon`・`tasktray-balloon`・`direct-sstp`・`ghost-communicate`・`sakura-time-critical`）を、着地したコードの名前に直し、2 で作った一覧に並べる。`balloon-markers`・`ghost-uuid` の分と、2 で確かめた決めで要るなら `sakura-embed-directive` の分も足す
  - 設計の「隣の spec との約束」の全部の行に、つないだか、つながない理由かを書く
  - ほかの spec の文書は触らない。まだ相手の文書に無い文を、完了の手順の棚卸で書く物として開発者に報告する
  - 相手の spec ごとに、足す文と、つなぐ所のファイルが在る。既につないだ物は載っていない
  - _Boundary: 申し送り_
  - _Depends: 2, 19.7_
  - _Dispatch: mechanical — 文を設計が与え、名前だけを直す_
  - _Requirements: 15.9, 18.7_
