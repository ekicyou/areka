# Requirements Document

## Project Description (Input)
**誰が困っているか**: 台詞の口調やタグを MAKOTO の DLL で書き換えるゴーストとシェルの利用者と、その作者。

**今の状況**: ukadoc の「トランスレータ」は、SHIORI の返した台詞を表示の直前に `makoto.dll` へ通すと定める。DLL はゴースト側（`ghost/master/`）とシェル側（`shell/<名>/`）の両方に置け、ゴースト側 → シェル側の順に通る。areka には差し込み口（`TranslateSeams.makoto`）だけがあり、中身は台詞をそのまま返す。`descript.txt` の `makoto,` も読まない。そのため、口調を変えるシェルを入れても何も変わらず、記録も残らない。

**何を変えるか**: ゴーストの起動時に、ゴースト側とシェル側の MAKOTO の DLL を見つけて読み込み、MAKOTO/2.0 の書き方で台詞を渡し、返ってきた台詞を表示する。DLL は 1 本につき 1 つの補助のプロセスで動かす。読み込みや応答に失敗しても、元の台詞で会話を続け、失敗を記録に残す。

## Introduction
この spec は、伺かの翻訳の後半にあたる MAKOTO/2.0 の DLL を areka で動かす。前半の `areka-P0-translate-pipeline`（完了）は「環境変数の展開 → `OnTranslate` → MAKOTO の口 → 再生」の順序と差し込み口を作り、口の中身を素通しのまま残した。この spec がその中身を作る。

基にした資料は `brief.md` で、末尾の 3 つの節（棚卸㉑・`shiori4-com-retire` の申し送り・棚卸60）を前の節より優先した。brief だけでは決められなかった点は、2026-12-23 の要件討議で開発者が決めた。該当する受け入れ基準に「（決定 N）」と付け、一覧を「要件討議で決めたこと」に置いた。

この文書で使う語:

- **MAKOTO の DLL**: MAKOTO/2.0 の要求を受けて台詞を書き換える DLL。
- **ゴースト側・シェル側**: DLL の置き場所。ゴースト側は `ghost/master/`、シェル側は起動するシェルのフォルダ。
- **鎖**: 1 体のゴーストが使う MAKOTO の DLL を、通す順に並べたもの。0 本のこともある。
- **素通し**: 渡された台詞を 1 文字も変えずに次へ渡すこと。
- **補助のプロセス**: DLL を読み込んで動かす、areka 本体とは別のプロセス。SHIORI の DLL で使っている `areka-shiori-host` と同じもの。
- **元の台詞**: その DLL へ渡そうとした台詞。鎖の 2 本目以降では、前の DLL が返した台詞を指す。

根拠にした資料:

- ukadoc [トランスレータ](https://ssp.shillest.net/ukadoc/manual/manual_translator.html): 置き場所、ゴースト側 → シェル側の順、SHIORI → MAKOTO の順、表示の直前という時点。
- ukadoc [descript の `makoto,ファイル名`](https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#makoto_2c_30d5_30a1_30a4_30eb_540d:1): 値は 1 つ、既定値は `makoto.dll`。ゴーストの descript の項目で、シェルの descript の側に同じ項目は無い。
- ukadoc [DLL 共通仕様](https://ssp.shillest.net/ukadoc/manual/spec_dll.html): 関数の形、渡したメモリを誰が解放するか、`loadu`・`load`。
- MAKOTO/2.0 の書き方: materia の原典。サイトは無くなっており、`brief.md` の「原典の追記」に写した内容を使った。この要件を書いた環境からは Wayback Machine に届かず、原典を読み直していない。

## Boundary Context
- **In scope**:
  - ゴーストとシェルの `descript.txt` の `makoto,` を読むことと、使う DLL を決めること。
  - MAKOTO/2.0 の要求の組み立てと応答の読み取り、文字コードの取り決め。
  - DLL 1 本につき 1 つの補助のプロセスを起こし、待つ時間に上限を置き、終わるときに降ろすこと。
  - 起動時に鎖を組んで翻訳の差し込み口へつなぐこと。
  - 試験用の MAKOTO の DLL、決定論のテスト、実機の確認、`doc/COMPAT_ARCHITECTURE.md` と網羅台帳の説明の更新。
- **Out of scope**:
  - `\![load,makoto]`・`\![unload,makoto]`・`\![reload,makoto]`、MCP の `reload` の `target: "makoto"`、シェルを切り替えた後の付け直し（`makoto-reload-directives`）。
  - `OnTranslate`・環境変数の展開・どの台詞を翻訳へ通すか（`areka-P0-translate-pipeline` で完了）。
  - `sstp.alwaystranslate` と SSTP の「翻訳しない」の指定（SSTP の通信の受け口がまだ無い）。MCP から流した台本は、今の差し込み口をそのまま通るので、「翻訳しない」の印が無ければ MAKOTO も通る。
  - SHIORI の通信の文字コード（`areka-P0-charset-canon` で完了）と、`loadu`・`load` の選び方（`areka-P0-shiori-loadu` で完了）。
  - MAKOTO/1.0（`execute` を呼ぶ古い形）、SHIORI4 の C ABI に合わせた MAKOTO、SAORI・PLUGIN・HEADLINE の DLL、応答の文字コードの自動判別。
- **Adjacent expectations**:
  - `makoto-reload-directives` は、この spec の鎖の中身を後から入れ替える。この spec は、入れ替えられる形で鎖を作るところまでを受け持つ（要件 5.6）。
  - この spec が着地してから `makoto-reload-directives` が着地するまでは、シェルを切り替えても、起動時のシェルの MAKOTO が効き続ける。ゴーストの切り替えや更新の後の読み直しのように、ゴーストを起こし直す操作では、起動と同じく鎖を組み直す。
  - 翻訳の差し込み口は、台詞と元のイベントの ID を渡し、返るまで会話の進行を止める。待つ時間に上限を置いて返す責任は、この spec が負う。
  - この spec は新しいクレートを足し、`Cargo.lock` が動く。依存を足す別の spec と同じウェーブに入れない。

## 要件討議で決めたこと

2026-12-23 に開発者が 9 件を一括で承認した。

| 番号 | 決めたこと | 理由 |
|---|---|---|
| 決定 1 | `makoto,` が書かれていないときは、そのフォルダに `makoto.dll` があれば使う。無ければその側は 0 本（要件 1.3・1.4） | ukadoc が既定値を `makoto.dll` と定め、配置の説明も `makoto.dll` を置くだけで効く書き方。brief の「未指定なら翻訳なし」では、`makoto,` を書かないシェルが動かない |
| 決定 2 | `makoto,[a.dll,b.dll]` は受け、左から順に鎖へ入れる。`ghost/master/alias.txt` の `makoto,別名.dll` は読まない（要件 1.6・1.7） | どちらも原典だけにある。後者は使う例が見つからず、必要になってから足せる |
| 決定 3 | 応答の種類によらず、DLL へ渡したメモリを areka の側では解放しない（要件 4.8） | ukadoc の決まりのとおり。YAYA のソースは渡されたメモリをそのまま応答として返すことがあり、204 のときだけ解放する案（brief の推奨）では二重解放になる。原典どおりに解放しない DLL では、204 のたびに要求 1 件分のメモリが補助のプロセスに残りうる |
| 決定 4 | 今の文字コードで表せない文字がある台詞は、その DLL に渡さず、元の台詞で進む（要件 3.5） | SHIORI の通信と同じ `&#12354;` の形に置き換えると、その綴りが利用者に見える |
| 決定 5 | 最初の要求の文字コードは `shiori.forceencoding` → `shiori.encoding` → DLL を置いた側の `descript.txt` の `charset` → 既定値の順で決める（要件 3.1） | MAKOTO では最初の要求に台詞が入る。`shiori.encoding` を書かない UTF-8 のゴーストで既定の Shift_JIS を使うと、要求の `Charset` を見ない YAYA では起動の挨拶が化ける見込みが高い |
| 決定 6 | 従来の口（`load`・`unload`・`request`）を持つ 32 ビットの DLL だけを対象にする。64 ビット用の接尾辞つきの名前は探さない（要件 4.2・6.1） | x64 と arm64 の補助のプロセスは従来の口の DLL を断る。許すと SHIORI の動きが変わる |
| 決定 7 | 読み込みの失敗の `error` には DLL のパスと失敗した段階を書き、詳しい理由は補助のプロセスの記録に任せる。MAKOTO/1.0 だけの DLL も同じ扱い（要件 6.1） | 補助のプロセスが親へ返す読み込みの返事に理由が無い。足すと通信の書き方が変わる |
| 決定 8 | 待つ上限は SHIORI の要求と同じ。上限に達した DLL と要求を送れなかった DLL は、補助のプロセスを終わらせ、ゴーストを起こし直すまで使わない（要件 6.4・6.5） | 待つ間は会話が止まる。使い続けると台詞のたびに止まりうる |
| 決定 9 | 終わりに入った後は、どの終わり方でも、短い猶予（約 1 秒。値は設計で決める）の後に MAKOTO の待ちだけを切る（要件 6.6・7.3・7.5） | 今の見張りは、MAKOTO を待っている間でも SHIORI の補助のプロセスを終わらせる。上限の無い終わり方では窓が最長 60 秒止まる |

## Requirements

### Requirement 1: 使う DLL を決める
**Objective:** As a ゴーストとシェルの作者, I want DLL を置いて `descript.txt` に名前を書くだけで areka に見つけてもらうこと, so that SSP 向けに作った物を直さずに使える

#### Acceptance Criteria
1. When ゴーストを起動するとき, the areka shall ゴーストの `descript.txt` の `makoto,ファイル名` を読み、ゴースト側の DLL の名前とする。
2. When ゴーストを起動するとき, the areka shall 起動するシェルの `descript.txt` の `makoto,ファイル名` を読み、シェル側の DLL の名前とする。
3. If `makoto,` が無いか値が空で、そのフォルダに `makoto.dll` があるとき, the areka shall `makoto.dll` をその側の DLL とする（決定 1）。
4. If `makoto,` が無いか値が空で、そのフォルダに `makoto.dll` も無いとき, the areka shall その側の DLL を 0 本とし、警告もエラーも記録しない（決定 1）。
5. The areka shall DLL の名前を、その側のフォルダからの相対パスとして扱う。値がフォルダの外を指すときは、`shiori,` と同じく `warn` で記録してそのまま使う。
6. When `makoto,` の値が `[a.dll,b.dll]` の形のとき, the areka shall 書かれた DLL を左から順にその側の鎖へ入れる（決定 2）。
7. The areka shall `ghost/master/alias.txt` の `makoto,` を、DLL の名前を決めるために使わない（決定 2）。
8. If シェルの `descript.txt` が無いか読めないとき, the areka shall シェル側に `makoto,` が書かれていないものとして扱い、ゴーストの起動を続ける。
9. The areka shall 鍵 `makoto` の大文字と小文字を区別せず、ファイルの文字コードをほかの項目と同じ決まりで読む。

### Requirement 2: MAKOTO/2.0 で台詞を渡し、返った台詞を使う
**Objective:** As a ゴーストの利用者, I want DLL が書き換えた台詞が表示されること, so that シェルや DLL に合った口調の会話を見られる

#### Acceptance Criteria
1. When 台詞を DLL へ渡すとき, the areka shall 1 行目を `EXECUTE MAKOTO/2.0`、続けて `Sender: areka`・`String: <台詞>`・`Charset: <文字コードの名前>`、最後に空行という並びの要求を送り、行の区切りを CR+LF にする。
2. When 応答の 1 行目が `MAKOTO/` で始まり、状態の番号が 200 で、`String` の見出しがあるとき, the areka shall `String` の値をその DLL の翻訳の結果とする。値が空の場合も同じとする。見出しの `:` の直後の空白は 1 つだけ除き、それより後ろの空白は台詞の一部として残す。
3. When 応答の状態の番号が 204 のとき, the areka shall 元の台詞をその DLL の結果とし、`debug` で記録する。
4. If 応答の状態の番号が 200 でも 204 でもないとき、200 でも `String` の見出しが無いとき、または応答を読み取れないとき, the areka shall 元の台詞をその DLL の結果とし、DLL の名前・ゴースト側かシェル側か・元のイベントの ID・理由を `warn` で記録する。元のイベントが無い台本（MCP から流した台本など）では、ID が無いことを書く。
5. If 渡す台詞に CR・LF・NUL の文字があるとき, the areka shall それを除いた台詞を送り、除いたことを `debug` で記録する。その DLL が元の台詞へ戻す結果になったときは、除く前の台詞を使う。
6. The areka shall MAKOTO の DLL へ、SHIORI の版の問い合わせ（`GET Version`）を送らない。
7. The areka shall 応答の見出しの名前の大文字と小文字を区別せず、見出しの並び順にも、知らない見出しにも左右されずに読む。

### Requirement 3: 文字コードを取り決める
**Objective:** As a Shift_JIS の MAKOTO の DLL を使う利用者, I want 台詞が文字化けしないこと, so that 古い DLL もそのまま使える

#### Acceptance Criteria
1. When 鎖の DLL へ最初の要求を送るとき, the areka shall 文字コードを、ゴーストの descript の `shiori.forceencoding`、`shiori.encoding`、その DLL を置いた側の `descript.txt` の `charset`、既定値の順で決める。`shiori.` で始まる 2 つはシェル側の DLL にも使う。既定値と、読めない値の扱いは、SHIORI の通信と同じにする（決定 5）。
2. When 応答に `Charset` があり、その名前を解決できるとき, the areka shall その文字コードで応答を読み、その DLL への次の要求からも使う。
3. If 応答に `Charset` が無いとき、または名前を解決できないとき, the areka shall 要求に使った文字コードで応答を読む。名前を解決できないときは、DLL ごとに同じ綴りの初回を `warn`、2 回目からを `debug` で記録する。
4. While `shiori.forceencoding` が効いている間, the areka shall 応答の `Charset` に従わず、その文字コードで要求を送り応答を読む。
5. If 台詞に、その DLL へ送る文字コードで表せない文字があるとき, the areka shall その DLL を呼ばずに元の台詞をその DLL の結果とし、`warn` で記録する（決定 4）。
6. If 応答に、その文字コードとして正しくないバイトの並びがあるとき, the areka shall SHIORI の通信と同じく、その箇所を代わりの文字に置き換えて読む。記録は DLL ごとに、初回を `warn`、2 回目からを `debug` とする。
7. The areka shall 文字コードの状態を DLL ごとに分けて持ち、SHIORI の通信ともほかの DLL とも共有しない。
8. The areka shall SHIORI の通信で扱える文字コードをすべて MAKOTO の通信でも扱う。

### Requirement 4: DLL を補助のプロセスで動かす
**Objective:** As a ゴーストの利用者, I want MAKOTO の DLL が壊れても areka と SHIORI が動き続けること, so that シェルを替えただけで会話が止まらない

#### Acceptance Criteria
1. The areka shall MAKOTO の DLL を、1 本につき 1 つの専用の補助のプロセスで動かし、areka 本体のプロセスにも SHIORI の補助のプロセスにも読み込まない。
2. When DLL を読み込むとき, the areka shall 決めた名前のファイルをそのまま、32 ビットの補助のプロセスで読む。64 ビット用の接尾辞つきの名前（`makoto.x64.dll` など）は探さない（決定 6）。
3. When DLL を初期化するとき, the areka shall その側のフォルダ（ゴースト側は `ghost/master/`、シェル側はシェルのフォルダ）のパスを、SHIORI の DLL と同じ形で渡す。
4. While 鎖の DLL が 0 本の間, the areka shall MAKOTO のための補助のプロセスを 1 つも起こさず、台詞を素通しする。
5. While 2 体以上のゴーストが動いている間, the areka shall 鎖と補助のプロセスをゴーストごとに分け、1 体の終了や失敗をほかのゴーストの翻訳へ及ぼさない。
6. When `--option dontloadmodule` を付けて起動したとき, the areka shall MAKOTO の DLL を読み込まず、台詞を素通しする。
7. When DLL を読み込めたとき, the areka shall DLL の名前・ゴースト側かシェル側か・鎖の中の順番を `info` で 1 件記録する。
8. The areka shall DLL へ渡したメモリの解放を応答の種類によらず DLL に任せ、DLL から返ったメモリは areka の側で 1 回だけ解放する（決定 3）。

### Requirement 5: 鎖の順序と、差し込み口へのつなぎ方
**Objective:** As a シェルの作者, I want ゴースト側の翻訳の後にシェル側の翻訳が働くこと, so that ukadoc の順序を前提に書いた辞書が期待どおりに動く

#### Acceptance Criteria
1. When 台詞が翻訳の差し込み口へ来たとき, the areka shall ゴースト側の DLL、シェル側の DLL の順に台詞を通し、最後の結果を表示する台詞とする。
2. When 鎖に 2 本以上の DLL があるとき, the areka shall 前の DLL の結果を次の DLL へ渡す。
3. If 鎖の途中の DLL が翻訳できなかったとき, the areka shall 元の台詞を次の DLL へ渡し、残りの DLL の翻訳を続ける。
4. When 鎖の途中で台詞が空になったとき, the areka shall 残りの DLL を呼ばず、空の台詞を結果とする。
5. When ゴーストを起動するとき, the areka shall 最初の台詞を表示する前に鎖の組み立てを終え、起動の挨拶から翻訳を効かせる。
6. When 鎖の中身を起動の後に入れ替えたとき, the areka shall 差し込み口を作り直さずに、次の台詞から新しい中身を使う。この spec では入れ替える命令や操作を作らず、テストで確かめる。
7. When ゴーストの切り替えや更新の後の読み直しでゴーストを起こし直すとき, the areka shall 前の鎖を降ろし、起動と同じ決まりで鎖を組み直す。

### Requirement 6: 失敗しても会話を続ける
**Objective:** As a ゴーストの利用者, I want MAKOTO の DLL が使えないときも会話が続くこと, so that DLL の不具合でゴーストが起動しなくなったり黙ったりしない

#### Acceptance Criteria
1. If DLL のファイルが無い、読めない、32 ビットでない、従来の口（`load`・`unload`・`request`）の DLL として読み込めない、初期化に失敗した、または補助のプロセスを起こせないとき, the areka shall その DLL を鎖から外してゴーストの起動を続け、DLL のパスと失敗した段階を `error` で 1 件記録する。MAKOTO/1.0 だけに対応した DLL と、SHIORI/3 や SHIORI4 の新しい口で応じた DLL も同じ扱いにする（決定 6・決定 7）。
2. If 1 本の DLL の読み込みに失敗したとき, the areka shall 鎖のほかの DLL を読み込んで使う。
3. If 会話の途中で補助のプロセスが終わったとき, the areka shall 元の台詞をその DLL の結果とし、`error` で 1 件記録し、ゴーストを起こし直すまでその DLL を呼ばない。
4. The areka shall 1 本の DLL の応答を待つ時間に、SHIORI の要求と同じ上限を置く（既定は 60 秒。`AREKA_SHIORI_REQUEST_TIMEOUT_MS` の指定にも同じく従う）（決定 8）。
5. If 応答を待つ時間が上限に達したとき、または補助のプロセスが動いているのに要求を送れないか応答を受け取れないとき, the areka shall 元の台詞をその DLL の結果とし、`error` で 1 件記録し、その補助のプロセスを `unload` を待たずに終わらせ、ゴーストを起こし直すまでその DLL を呼ばない（決定 8）。
6. While DLL の応答を待っている間, the areka shall ゴーストの窓の描画とマウスの操作を止めない。ゴーストを片付けている間は除く。その間に MAKOTO のために止まる時間は、要件 7.5 の猶予（約 1 秒）と、`unload` を待つ 1 秒までの合計に収める（決定 9・設計討議の 2）。
7. If MAKOTO の DLL が失敗したとき, the areka shall SHIORI の故障としては扱わず、SHIORI の失敗を知らせる画面を出さず、終了コードも変えない。

### Requirement 7: 終わるときに降ろす
**Objective:** As a ゴーストの利用者, I want 終了や切り替えのたびに MAKOTO の DLL も片付くこと, so that 補助のプロセスが残らず、DLL が自分の記録を保存できる

#### Acceptance Criteria
1. When ゴーストが終わるとき, the areka shall 最後の台詞の翻訳が済んでから、鎖のすべての DLL の `unload` を呼び、補助のプロセスを終わらせる。
2. If DLL の `unload` か補助のプロセスの終了に失敗したとき, the areka shall `warn` で記録し、残りの DLL の片付けとゴーストの終了を続ける。
3. While 終了を待つ時間に上限のある終わり方（Windows の終了など）をしている間, the areka shall MAKOTO の応答や片付けを待つ時間をその上限の中に含め、MAKOTO のために上限を延ばさない。上限に達したら、残っている MAKOTO の補助のプロセスを終わらせる。MAKOTO を待っていたことを理由に、SHIORI の補助のプロセスを終わらせず、次の起動で前回の異常終了として扱わない（決定 9）。
4. If areka 本体が異常終了したとき, the areka shall MAKOTO の補助のプロセスを、SHIORI の補助のプロセスと同じ仕組みで残さない。
5. If ゴーストの片付けに入ってから猶予（約 1 秒。値は設計で決める）が過ぎても DLL の応答を待っているとき, the areka shall 終わり方（アプリの終了・ゴーストの切り替え・読み直し・Windows の終了）によらず、その待ちを切って元の台詞を結果とし、`warn` で記録し、鎖の残りの DLL を呼ばない（決定 9）。

### Requirement 8: 今の動きを変えない
**Objective:** As a MAKOTO を使わないゴーストの利用者, I want 今までどおりに動くこと, so that この変更で表示や起動の時間が変わらない

#### Acceptance Criteria
1. While 鎖の DLL が 0 本の間, the areka shall 表示する台詞を、この spec の前と 1 文字も違わないものにする。
2. The areka shall SHIORI の読み込み・要求・終了の動きと、補助のプロセスとの通信の書き方を変えない。
3. The areka shall 手元の検体のゴースト（`vendors/sample_ghost/`。どれも `makoto,` も `makoto.dll` も持たない）で、MAKOTO のための補助のプロセスを起こさない。

### Requirement 9: 決定論のテスト
**Objective:** As a areka の開発者, I want 本物の MAKOTO の DLL が無くても判断の分かれ目を確かめられること, so that 後の変更で壊れたことにすぐ気付ける

#### Acceptance Criteria
1. The areka shall 次の判断を、補助のプロセスを使わない決定論のテストで固定する: ⑴ 使う DLL の決め方（要件 1 の各場合）、⑵ 要求のバイト列と応答の読み方（要件 2 の各場合）、⑶ 文字コードの取り決め（要件 3 の各場合）、⑷ 鎖の順序と、途中の失敗・空の台詞・中身の入れ替え（要件 5）、⑸ 失敗した DLL をその後は呼ばないこと（要件 6.3・6.5）。
2. The 鎖の順序のテスト shall ゴースト側とシェル側を入れ替えると失敗する。
3. The areka shall 試験用の MAKOTO の DLL を持ち、決まった語を足す変換、Shift_JIS での応答、204 と 200 以外の応答、読み込みの失敗、応答を返さないこと、応答の途中でプロセスが終わることを、テストから選べるようにする。
4. The areka shall 試験用の MAKOTO の DLL を本物の補助のプロセスで動かす通しのテストを持ち、読み込みから台詞の変換、終了まで（ゴースト側とシェル側に 1 本ずつ置いた場合を含む）を確かめる。
5. The areka shall 試験用の DLL を配布物に入れない。
6. The `tools/test-all.ps1` shall 試験用の MAKOTO の DLL の 32 ビット版を、通しのテストの前に建てる。

### Requirement 10: 実機の確認と記録
**Objective:** As a areka の開発者, I want 本物の MAKOTO の DLL で動くことを確かめ、決めたことを残すこと, so that 互換の根拠を後から調べられる

#### Acceptance Criteria
1. When 実装が済んだとき, the 開発者 shall Windows の実機で、検体のゴーストの写しに YAYA as MAKOTO の UTF-8 改良版と語尾を変える小さな辞書を置き、⑴ ゴースト側に置いて台詞が変わること、⑵ シェル側に置いて台詞が変わること、⑶ 両方に置いてゴースト側 → シェル側の順に変わることを確かめる。
2. When 実装が済んだとき, the 開発者 shall Windows の実機で、Shift_JIS で応答する試験用の DLL を使い、台詞が文字化けしないことを確かめる。
3. The areka のリポジトリ shall YAYA as MAKOTO の配布物を含めず、確認に使った版と置き方だけを記録する。
4. The `doc/COMPAT_ARCHITECTURE.md` shall §5 に MAKOTO の動かし方を、§8 に ukadoc が定めていない点の areka の決まりを持つ。§8 に書くのは、失敗と 204 の扱い、文字コードの決め方、表せない文字の扱い、`[a.dll,b.dll]` を受けて `alias.txt` を読まないこと、32 ビットの DLL だけを対象にすること、シェルの descript の `makoto,`、待つ上限と外した DLL の扱い、片付けのときに待ちを切ること、メモリの解放、空の台詞の扱いとする。
5. When 実装が済んだとき, the 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` shall ゴーストの descript の `makoto,` の行と「トランスレータ」のページの行の状態と説明を、実装に合わせて持つ。`makoto.dll` を読めないと書いたほかの行（`assets.toml` の「全体の構成」「ゴースト」「シェル」、`shiori.toml` の「DLL共通仕様」）の説明も合わせる。`\![load|unload|reload,makoto]` の 3 行は `makoto-reload-directives` が直す。

## Windows でしか確かめられず、まだ確かめていないこと
この要件は Linux の環境で、コードと資料を読んで書いた。次の点は動かして確かめていない。

- 補助のプロセスを 1 体のゴーストで 3 つ以上動かしたときの、起動の時間とメモリの増え方。
- YAYA as MAKOTO の UTF-8 改良版が、この要求の並びと文字コードの取り決めで動くこと。辞書の側で呼ばれる関数の名前も未確認で、配布物の説明書を開発者が見る必要がある。
- 204 を返す本物の DLL が、渡されたメモリを解放するかどうか（決定 3）。
- SSP が最初の要求に使う文字コード（決定 5）。宣言と違う文字コードで動く DLL では、最初の台詞が化けることがある。
- SSP で、`makoto,` を書かずに `makoto.dll` を置いたとき、シェルの descript に `makoto,` を書いたとき、応答が 200 でも 204 でもないときの動き。
