# Implementation Plan

> **始める前に**: `/kiro-validate-design ghost-uuid` で今のコードとのずれを確かめる。`design.md` の「重なりの約束」の 5 本のうち先に着地したものが在れば、4.5・4.6・6.3 の仕事が増える。`ghost-material-metadata`・`master-folder-resolve` とは実装の時期を重ねない。網羅の台帳の `owner` と `roadmap-draft.md` の `owner_count` は、足す行が在るときだけ登記する（6.3）。
>
> この計画は文書だけのウェーブで作った。Windows での組み立てとテストは 1 つも回していない。後のタスクで初めて使う関数の未使用の警告は、`allow` で消さず、使うタスクで消えることを確かめる。

- [ ] 1. SSP で 4 点を測り、仮の答えを確かめる
  - SSP（2.9.35 以降）で、設計の「SSP で測る 4 点」を測る。`githubrepo` の形が違うときの `uuid`、同じ UUID が複数入っているときの 4 つのタグの選び方（先頭のゴーストが起きているときの呼び出しを含む）、`uuid_base` だけのときの `uuid`、送り手自身の UUID を宛先に書いたときの働き（同じ UUID のゴーストが別に起きている場合を含む）
  - 使った SSP の版・置いた `descript.txt`・実行したスクリプト・答えを `research.md` に書く。測れなかった項目は、測れなかったと書いて仮の答えのまま進める
  - 仮の答えと違ったものは、要件と設計の「外れたら直す所」を SSP に合わせて直し、開発者に報告する
  - `research.md` に 4 点の答えが並び、要件・設計と食い違う所が無い
  - _Dispatch: standard — 実機の答えを読み、要件と設計へ反映する_
  - _Requirements: 1.4, 1.5, 1.8, 2.4, 5.4_

- [ ] 2. 土台: UUID の形・計算・照合と、一覧への載せ方
- [ ] 2.1 (P) UUID の形を判定し、プロパティの括弧の中の元の綴りを残す
  - 24 バイトで、先頭 22 文字が base64 の文字、末尾が `==` のものだけを UUID の形とする
  - プロパティの名前を読むとき、括弧の中が UUID の形なら、書かれたままの綴りを別の欄に残す。名前で引く値・正準の文字・覚える値の鍵は今のまま小文字とする
  - 「大文字だけが違う入力は同じ結果になる」という今の説明を、UUID の形の場合に合わせて直す
  - 元の綴りが残ること、大小だけが違う 2 つの UUID を区別できること、UUID の形でない名前の結果が変わらないことをテストで確かめ、`areka-sylphya` の今のテストも通る
  - _Boundary: UuidShape_
  - _Dispatch: mechanical — 判定の決まりと欄の形を設計が与える_
  - _Requirements: 2.3, 7.1, 7.2, 9.3_

- [ ] 2.2 (P) OS の機能で MD5 を計算できるようにする
  - 束縛の指示書を足して道具の一覧に登記し、`areka-ghost` の非公開の束縛を道具で作る。依存に足すのは `windows-core` だけとする
  - `areka-update` と同じ 1 回の呼び出しで 16 バイトを返す。失敗は異常終了にせず、呼び手へ返す。`unsafe` はこの 1 か所だけに置き、前提を `// SAFETY:` に書く
  - RFC 1321 の 5 つの値のテストが通り、束縛の作り直しの検査（drift check と api guard）が緑になる。`Cargo.lock` に増えるのは `areka-ghost` の依存の行だけである
  - _Boundary: Md5_
  - _Dispatch: standard — 先例はあるが、束縛の登記と `unsafe` を新しい crate に入れる_
  - _Requirements: 1.1, 8.6_

- [ ] 2.3 `descript.txt` の値の表から UUID を計算する
  - 元の値を `metainfo` → `githubrepo` から作る URL → `homeurl` → `name` の順に選び、`uuid_base` を後ろにそのまま足して、MD5 と自前の base64 で 24 文字にする。元の値が無ければ UUID なしとし、書かれた 3 つの値も一緒に持つ
  - `githubrepo` は、設計の「`githubrepo` の形」のとおりに受ける。MD5 が失敗したら `error!` を残して UUID なしとする
  - ソースの正典の URL は、写しに項目が無い間は `// 正典: <URL>` と書く
  - ukadoc の例の値・元の選び方の優先の順・`uuid_base`・末尾の `/` の有無・`githubrepo` の形の表・`uuid_base` だけの対象・base64 の全部 0 と全部 255 のテストが通る
  - _Boundary: UuidKeys_
  - _Depends: 2.2_
  - _Dispatch: mechanical — 選び方と期待値を設計が与える_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.6, 1.7, 1.8, 1.10, 6.5, 9.1_

- [ ] 2.4 並びから UUID で引く共通の照合と、当たったときの記録を作る
  - 値が UUID の形のときだけ、大文字と小文字まで一致する最初の項目を返す
  - 当たったときの `info!` は、種類・書かれた値・フォルダ名を持つ 1 件とし、形は設計の `uuid_matched` に従う
  - 大小だけが違う値・長さの違う値・GUID が当たらないこと、同じ UUID が 2 つなら先頭が返ることのテストが通る
  - _Boundary: UuidLookup_
  - _Depends: 2.1_
  - _Dispatch: mechanical — 関数の形と記録の欄を設計が与える_
  - _Requirements: 2.3, 2.4, 2.6, 9.3_

- [ ] 2.5 ゴースト・シェル・バルーンの一覧に UUID を載せ、読めない `githubrepo` を 1 回だけ警告する
  - 一覧の素性に 1 欄だけ足し、「7 項目」と書いた説明を直す。バルーンの名前の値にも同じ 1 欄を足す。バルーンの側は、表から `name` と `homeurl` を取り除く前に計算する
  - 起きるゴーストの値を `descript.txt` から 1 回だけ読む口を足す。`ghost/master` のパスは自分で組まず、今ある読み口を通す
  - 読めない `githubrepo` は `warn!` を 1 件出し、同じフォルダと値の組では、プロセスの間は繰り返さない
  - 一覧を丸ごと比べる今のテストの期待値に欄を足す。Shift_JIS の日本語の `name`、3 つの一覧の UUID、2 回読んでも警告は 1 件で値を変えると 2 件目、`name` だけのバルーンで 2 つの読み方の UUID が同じ、の新しいテストと、`areka-ghost` の今のテストが通る
  - _Boundary: Catalog_
  - _Dispatch: standard — 警告の控えと、読む順に気を付ける_
  - _Requirements: 1.5, 1.9, 1.10, 9.1_

- [ ] 3. インストール済みのものを UUID で指す
- [ ] 3.1 シェルとバルーンを UUID で引く
  - 候補に UUID を写し、名前とフォルダ名の今の 2 周が**両方**終わっても当たらないときに、最上位でない候補 → 最上位の候補の順で照合する。特別な名前とフォルダの名指しは変えない
  - 候補を組む所（本番 4 か所と、`areka-runtime`・`areka-session`・`areka` の今のテスト）に欄を足す。`areka` のテストも組み立てが壊れるので、同じタスクで直す
  - 名前の優先（最上位のシェルの名前との一致を含む）・最上位でない候補の優先・同じ UUID の先頭・当たらないときの今の結果・記録 1 件のテストと、`areka-runtime`・`areka-session` の今のテスト、`areka` のバルーンとシェルの切り替えの今のテストが通る
  - _Boundary: SkinLookup_
  - _Depends: 2.4, 2.5_
  - _Dispatch: standard — 今の 2 周の後に置かないと名前の優先が崩れる_
  - _Requirements: 2.1, 2.2, 2.4, 2.5, 2.6, 2.7, 4.1, 4.2, 4.3, 9.2_

- [ ] 3.2 `--ghost` と `--dump-shell` が、`/` で始まる UUID を値として読む
  - この 2 つのオプションの値の位置に限り、`/` で始まる UUID の形を値とする。ほかのオプションと、名前の位置の読み方は変えない
  - `--ghost`・`--ghost=`・`/g`・`--dump-shell` のそれぞれで値として読むこと、`--install` と `--ghost emo2 /o nobootcheck` が今のままなことのテストが通る
  - _Boundary: CliParse_
  - _Depends: 2.1_
  - _Dispatch: mechanical — 置き換える 2 か所とテストの値を設計が与える_
  - _Requirements: 3.4, 9.4_

- [ ] 3.3 ゴーストの切り替えと呼び出しを UUID で受ける
  - 名前で引く枝の、名前 → フォルダ名の後に照合を足す。フォルダの名指しの枝（メニューと、解けた特別な名前）は変えない
  - 切り替え・呼び出し・エクスプローラーで開くタグ（ゴースト・シェル・バルーン）のそれぞれで、名前の優先・一致・不一致・同じ UUID の先頭をテストで確かめる
  - 切り替えと呼び出しで、kanade へ送る中身が名前で指したときと同じになる。`areka-session` の今のテストも通る
  - _Boundary: GhostLookup_
  - _Depends: 2.4, 2.5, 3.1_
  - _Dispatch: standard — 名前で指したときと同じ働きになることを 3 つの入口で確かめる_
  - _Requirements: 2.1, 2.2, 2.4, 2.5, 2.6, 2.7, 3.1, 3.2, 4.6, 9.2_

- [ ] 3.4 ゴーストの `descript.txt` の `balloon` を UUID で受ける
  - 名前 → フォルダ名の後に照合を足す。`default.balloon.path` の引き方と、優先の順は変えない
  - 名前の優先・一致・不一致・同じ UUID の先頭と、`default.balloon.path` に UUID を書いても当たらないことのテストが通る（3.3 と同じテストのファイルを使うので、並べて進めない）
  - _Boundary: BalloonLookup_
  - _Dispatch: mechanical — 3.3 と同じ 1 段を足す_
  - _Requirements: 2.1, 2.2, 2.4, 2.5, 2.6, 2.7, 4.4, 4.5, 9.2_

- [ ] 3.5 起動オプションの UUID を、起動するゴーストと書き出すシェルにつなぐ
  - `--ghost` の値が UUID の形なら、絶対パスかどうかを見ずに名前の道へ進む。外れたときの記録は今のままとする
  - `--ghost` の一致・不一致・名前の優先と、`//` で始まる UUID が絶対パスにならないことをテストで確かめる
  - `--dump-shell` に UUID を渡すと、そのシェルが選ばれるテストが通る（本番のコードは 3.1 と 3.2 だけで足りる）
  - _Boundary: PointGhost_
  - _Depends: 3.1, 3.2, 3.3_
  - _Dispatch: mechanical — 先頭の 1 つの判定とテストの値を設計が与える_
  - _Requirements: 2.1, 2.2, 2.4, 2.5, 2.6, 2.7, 3.3, 3.5, 4.6, 9.2_

- [ ] 4. 起きているゴーストの UUID とプロパティ
- [ ] 4.1 起きているゴーストの UUID を 1 か所に持ち、`currentghost.` の 4 つのプロパティで答える
  - ゴーストのセッションが、UUID と 3 つの元の値を共有の取っ手で持つ。`descript.txt` は実行系を起こす前に読み、起動の関数から戻った直後に 4 つの読み手を登録する。起動が成立しなかった道でも値だけは持つ
  - 席を据える道で、席に同じ取っ手を付ける。2 席のテストの支えは別の道を通るので、そこでも付け、テストが UUID を渡せる口を 1 つ足す
  - 書かれていない値と UUID なしは、値なしで答える。汎用名の表には足さない
  - 4 つの名前の正典の URL は、写しに項目が無い間は `// 正典: <URL>` と書く（`// ukadoc:` にしない）
  - 4 つの名前の値と値なし、`githubrepo` だけのときの `metainfo` が値なし、席とプロパティが同じ値を指すことのテストと、`ukadoc-survey` のテストが通る
  - _Boundary: RunningUuid_
  - _Depends: 2.5_
  - _Dispatch: standard — 起動の 2 つの道と席・読み口をつなぐ_
  - _Requirements: 5.6, 6.1, 6.3, 6.4, 6.5, 9.4_

- [ ] 4.2 読み直しのときに、起きているゴーストの値を差し替える
  - `\![reload,descript]` では、同じ取っ手の中身を差し替える。`\![reload,shiori]` では、新しい実行系が起きた後に差し替え、新しい読み口へ登録し直す。起こせなかったときは今の値を保つ
  - 席の名前は、`\![reload,shiori]` では今までどおり書き直さない
  - 差し替えの後に席とプロパティの両方が新しい値になること、`descript.txt` を読めない読み直しで今の値を保つことのテストが通る
  - _Boundary: RunningUuid_
  - _Dispatch: standard — 失敗した読み直しで値を失わない順にする_
  - _Requirements: 5.6, 6.6_

- [ ] 4.3 ほかのゴーストへのイベントの宛先を UUID で引く
  - 起きているゴーストの名前に当たらず UUID の形のとき、送り手自身の UUID を先に見る。一致すれば、同じ UUID のゴーストがほかに居ても送らず、失敗にも入れず、`debug!` を残す
  - 次に起きている席の UUID を見て、表示中の席、無ければ起きた順の先頭を選ぶ。記録のフォルダ名は、セッションの無い席でも取れる席の決めから取る
  - 選んだ席が受け付けられないとき、失敗のイベントの名前はゴースト名にする。起きていない相手では書かれた値を返す
  - 設計の `other_ghost_uuid_tests` の項目（混在と順・2 体の選び方・送り手自身・受け付けられない席・起きていない相手）のテストと、名前の宛先の今のテストが通る
  - _Boundary: OtherGhostTarget_
  - _Depends: 2.4, 4.1_
  - _Dispatch: standard — 6 段の順と失敗の書き方を守る_
  - _Requirements: 2.1, 2.2, 2.5, 2.6, 2.7, 5.1, 5.2, 5.3, 5.4, 5.5, 9.2_

- [ ] 4.4 `currentghost.balloon.` の 4 つのプロパティで答える
  - バルーンの名前の値に UUID と 3 つの元の値を足し、登録する名前を 6 から 10 にする。足した 4 つは、書かれていなければ値なしで答える。今の 6 つは空の文字のままにする
  - 値を組む今のテストに欄を足す
  - 足した 4 つの正典の URL は、写しに項目が無い間は `// 正典: <URL>` と書く。今の 6 つの `// ukadoc:` を写さない
  - 4 つの名前の値と値なし、`craftman` が空の文字のまま、のテストと、`areka-runtime`・`areka-session`・`ukadoc-survey` の今のテストが通る
  - _Boundary: BalloonUuidProps_
  - _Depends: 2.5_
  - _Dispatch: mechanical — 今の 6 つと同じ道に 4 つ足す_
  - _Requirements: 6.2, 6.3, 6.4, 6.5, 9.4_

- [ ] 4.5 一覧の 3 つの根が先に着地していれば、UUID の照合と 4 つの名前をつなぐ
  - `property-catalog-lists` が着地しているかを見る。着地していれば、ID・パス・名前のどれにも当たらない UUID の形を、括弧の中の元の綴りで照合し、同じ UUID が複数なら並びの先頭を選ぶ
  - 3 つの一覧の 4 つの名前は、`ghostlist`・`balloonlist` では一覧の素性から、`activeghostlist` では起きているゴーストの値から出す
  - 着地していなければコードは変えず、設計の「重なりの約束」の置き場所を `property-catalog-lists` の brief へ書く
  - つないだ一覧のテスト（大小だけが違う UUID が当たらないことを含む）か、brief の申し送りのどちらかが在る
  - _Depends: 2.1, 2.4, 2.5, 4.1_
  - _Dispatch: standard — 着地の有無で仕事が変わり、crate をまたぐ_
  - _Requirements: 7.3_

- [ ] 4.6 SSTP の宛先が先に着地していれば、UUID の照合をつなぐ
  - `sstp-receive` が着地しているかを見る。着地していれば、`ReceiverGhostUUID` と `IfGhost` の UUID を、起きているゴーストの値と照合する
  - 着地していなければコードは変えず、設計の「重なりの約束」の置き場所を `sstp-receive` の brief へ書く
  - つないだ宛先のテストか、brief の申し送りのどちらかが在る
  - _Depends: 2.4, 2.5, 4.1_
  - _Dispatch: standard — 着地の有無で仕事が変わり、crate をまたぐ_
  - _Requirements: 7.4_

- [ ] 5. 本物の起動で通して確かめる
  - 一時フォルダに組んだゴーストとバルーンを起こし、起動・ゴーストの切り替え・バルーンの切り替え・`\![reload,descript]`・`\![reload,shiori]` のそれぞれの後に、8 つのプロパティが新しい値を返すことを確かめる
  - 4 つの名前への書き込みが、`name` への書き込みと同じ仕分けで断られることを確かめる
  - ネットワーク・SSP・画面を使わず、3 回続けて回しても同じ結果で通る
  - _Depends: 3.3, 4.2, 4.4_
  - _Dispatch: standard — 起動・切り替え・読み直しをまたぐ通しのテスト_
  - _Requirements: 5.6, 6.6, 6.7, 9.4, 9.5_

- [ ] 6. 記録と説明
- [ ] 6.1 (P) 網羅の台帳と、さくらスクリプトの一覧の備考を直す
  - 宛先・切り替え・呼び出し・着替え・バルーン・`descript.txt` の `balloon` の 7 行に、UUID を受けることを書く。`raiseother`・`notifyother` の「UUID の宛先は未対応」は、台帳と一覧の両方から消す
  - `currentghost.` と `currentghost.balloon.` の汎用の名前の 2 行に、4 つの名前の答えを書く。どの行も状態と持ち主は変えない
  - 「UUID の宛先は未対応」が `doc/ukadoc-coverage/` に残らず、`ukadoc-survey` のテストが通る
  - _Boundary: 網羅の台帳_
  - _Depends: 5_
  - _Dispatch: mechanical — 直す行と中身を設計が与える_
  - _Requirements: 8.1_

- [ ] 6.2 (P) 互換の記録・利用者向けの説明・steering を直す
  - 互換の記録の「UUID を受けない」2 行を直し、設計の「記録の手順」4 に挙げた areka の決めを書く。1 で SSP に合わせて変えた所は、変えた後の決めを書く
  - `--ghost` の説明に、UUID を書けること・探す順・`/` で始まる UUID を書く（起動オプションの説明がマニュアルへ移っていれば、そちらに書く）。`--dump-shell` の説明にも 1 句足す
  - steering に、`areka-ghost` も自分の束縛で MD5 を計算することと、足した部品を書く
  - `\![call,ghost,…]` の行と UUID の宛先の行の両方が今の働きになり、「UUID での指定は範囲外」や「UUID の形の宛先は `notfound`」という意味の文が残らない。利用者向けの説明から `--ghost` の探す順が読める
  - _Boundary: 互換の記録, 利用者向けの説明, steering_
  - _Depends: 5_
  - _Dispatch: mechanical — 書く中身を設計が与える_
  - _Requirements: 8.4, 8.5_

- [ ] 6.3 正典の写しに項目が在るかを見て、台帳の 13 行を足すか申し送る
  - 正典の写しを `uuid`・`uuid_base`・`metainfo`・`githubrepo` で引く
  - 在れば、13 行を台帳に足し、ソースの `正典:` を `ukadoc:` に替え、`report` と `report-summary` で報告を作り直す。`owner` と `owner_count` もここで登記する
  - 無ければ、足す 13 行・状態・持ち主と、URL の印を替えるファイルを `ukadoc-catalog-refresh` の brief へ書く
  - 台帳の 13 行か、brief の申し送りのどちらかが在り、`ukadoc-survey` のテストが通る
  - _Depends: 6.1_
  - _Dispatch: mechanical — 2 つの道とも手順を設計が与える_
  - _Requirements: 8.2, 8.3_
