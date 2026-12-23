# Requirements Document

## Project Description (Input)
**誰が困っているか**: シェルにバルーンを添えて配る作者と、そのシェルに着替える利用者。

**今の状況**: シェルの書庫に同梱したバルーンは areka に入るが、そのシェルに着替えても使われない。利用者がメニューから自分で選ぶ必要がある。シェルを替えたときのバルーンの決め方が areka に無い。

**何を変えるか**: シェルに紐づくバルーン（同梱の最初の 1 個と、シェルの `descript.txt` の指定）を、そのシェルに着替えたときと、前回のバルーンの記憶が無いゴーストをそのシェルで起こしたときに使う。決め方は ukadoc の順に合わせる。詳細は `brief.md`（最後の節「棚卸60の再測定」が前の節より新しい）。

## Introduction
この spec は、シェルを替えたときと起動したときのバルーンの決め方に、シェルの側の指定を加える。決める順は ukadoc に合わせる。

`brief.md` は「紐づいた後の振る舞いは ukadoc に書かれていない」としているが、今の ukadoc には書かれている（下の「正典」）。そのため、brief の議題 1〜3 は ukadoc の答えに従い、残りは要件の話し合いで決めた。経緯は末尾の「要件の話し合いで決めたこと」にある。

例: ゴースト「A」が、バルーン「夏」を同梱したシェル「浴衣」を持つ。利用者がメニューで「浴衣」に着替えると、バルーンも「夏」に替わる。利用者がそこでバルーンを「無地」に替えると、次に「浴衣」へ着替えたときは「無地」になる。

この文書で使う語:

- **標準バルーン**: 作者が指定するバルーン。シェルの標準バルーン（要件 1）と、ゴーストの標準バルーンがある。ゴーストの標準バルーンは、今の areka が読む `descript.txt` の `default.balloon.path` → `balloon` → `install.txt` の同梱の最初の 1 個。
- **推奨バルーン**: ゴーストの `descript.txt` の `recommended.balloon.path` → `recommended.balloon` が指すバルーン。
- **同梱の最初の 1 個**: `install.txt` の `balloon.directory`、無ければ `balloon0.directory` の値。空の値も「見つかった」と数え、次の番号へ進まない（ゴーストの同梱と同じ）。
- **シェルの履歴**: あるゴーストがあるシェルを着ている間に、利用者か台本が最後に選んだバルーン。ゴーストとシェルの組ごとに 1 つ。
- **前回のバルーン**: 今の areka がゴーストごとに 1 つ持つ記憶（`areka.last.balloon`）。起動が成功するたびに、使ったバルーンで書かれる。
- **フリーシェル**: 根の最上位の `shell/` にあり、どのゴーストからも使えるシェル。
- **着替え**: メニューか `\![change,shell]` で、今と違うシェルへ替えること。

## 正典（2026-12-23 に ukadoc の MCP で読んだ）

| 項目 | 定め | URL |
|---|---|---|
| 着替えの後のバルーンの順 | 「1. このシェルを使っている間に、ユーザーがバルーンを切り替えた履歴があれば、そのバルーン 2. ゴースト側のrecommended.balloon（推奨バルーン） 3. このシェルの標準バルーン（この項目） 4. ゴースト側のballoon（標準バルーン）」「どれも指定がなければ、シェルを切り替えてもバルーンは変わらない。」「2〜4で決まったバルーンが使用中のバルーンと違うときは、そのバルーンに切り替わる。」 | [シェルの balloon](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#balloon) |
| 履歴 | 「1の履歴はシェルごとに残る。メニューなどでの切り替えのほか、\![change,balloon,...] による切り替えも履歴になる。標準や推奨に従って自動で切り替わっただけでは履歴にならず、バルーンの再読み込みや設定のリセットでも履歴は増えない（設定のリセットは履歴を消す）。」 | 同上 |
| 2 つの書き方の順 | 「複数書いた場合は、見つかった最初のバルーンが使われる(default.balloon.pathの指定が先)。」 | 同上 |
| シェルの `default.balloon.path` | 「このシェルの標準バルーンの相対パス。balloonと同じ扱い」 | [default.balloon.path](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#default.balloon.path) |
| 同梱 | 「ゴーストやシェルに紐づくバルーンとして設定されるのは最初の1個だけである。2個目以降はインストールされるだけで、そのゴーストの標準バルーンにはならない。」 | [同時インストール](https://ukatech.shillest.net/ukadoc-spec/descript_install.html#introduction_install_multi) |
| 標準と推奨を使う場面 | 標準は「初回起動時、または設定リセット時に選択すべきもの。後からユーザーが自由に変えられる。」、推奨は「「標準」と同じ挙動だが、より強い依存関係を示すもの。他のバルーンに切り替えようとすると警告が出たりする。」 | [標準と推奨の使い分け](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#caption_recommended) |
| 知らせ | `OnBalloonChange` は「他のバルーンから切り替わった際に発生。」、`OnShellChanged` は「他のシェルから切り替わった際に発生。」 | [OnBalloonChange](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnBalloonChange)・[OnShellChanged](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnShellChanged) |

ukadoc に書かれていないこと: 2 回目からの起動とゴーストの切り替えでの順、`install.txt` の同梱と `descript.txt` の指定の順、着替えで両方が替わるときの知らせの順、今着ているシェルへの切り替え、指定のバルーンが見つからないときの扱い。

## 今の areka（main `e501787` で読んだ。ビルドとテストは回していない）

1. 起動とゴーストの切り替えでは、引数 → 前回のバルーン → ゴーストの標準バルーン → 唯一 → 既定 → 無作為の順で決まる。シェルは見ない（`crates/areka-session/src/boot_config.rs` の `resolve_balloon_for_ghost`、`boot_resolve.rs` の `resolve_balloon`）。
2. 着替えはバルーンに触れない（`crates/areka-runtime/src/frame/switch.rs` の `finish_shell`）。
3. シェルの書庫の同梱の入れ先は 2 つに分かれる。`accept` でゴーストを名指す書庫の同梱はそのゴーストの中の `balloon/` に、フリーシェルの同梱は根の `balloon/` に入る（`doc/COMPAT_ARCHITECTURE.md` 441 行の②）。`brief.md` は、どちらも根に入ると書いている。
4. シェルごとの記憶の置き場は在るが、ゴーストの中のシェルとエイリアスのシェルではシェルのフォルダの中になり、`refresh,1` の入れ直しで消える。シェルの履歴には使わない（要件 3.9）。フリーシェルの記憶はゴーストの側に分けて置かれるので、2 体が同じシェルを使っても混ざらない（`crates/areka-ghost/src/shell_id.rs` の `shell_memory_root`、`doc/freeshell.md` 4 章）。
5. areka は、シェルの `descript.txt` の `balloon`・`default.balloon.path` を読まない。検体 10 本（`vendors/sample_ghost/*.nar`）でこの 2 つを書いているのは `claudia` と `emily4` で、どちらもゴーストの `descript.txt` である。シェルの側に書いた検体は無いので、テストの材料は自作する。
6. `recommended.balloon`・`recommended.balloon.path` を読む所は無い。台帳では未対応で、持ち主が居ない。
7. 切り替えの途中に来た別の切り替えは、重ねずに捨てて警告を残す（`crates/areka-session/src/shell_balloon_switch.rs` の `skin_switch_busy`）。再生中に届いたイベントの応答は、再生中の台詞を置き換える（`crates/areka-kanade/src/schedule/events.rs` の `value_replaces_active_talk`）。
8. 設定をまとめて初めに戻す機能は無い。

## Boundary Context
- **In scope**:
  - シェルの標準バルーン（シェルの `descript.txt` の 2 つの鍵と、シェルの `install.txt` の同梱の最初の 1 個）。
  - 着替えたときのバルーンの決め方と、シェルの履歴。
  - 起動とゴーストの切り替えで、シェルの標準バルーンを使うこと。
  - 推奨バルーンを、決める順の 1 段として読むこと。
  - 記録、対応表、網羅の台帳、作者と利用者向けの説明、決定論のテスト。
- **Out of scope**:
  - 推奨バルーン以外を選んだときの警告、バルーンの側の `recommended.ghost`。
  - 書庫の読み方と、同梱のバルーンの入れ先。
  - 標準バルーンに指定されたバルーンを消すときの警告、設定をまとめて初めに戻す機能（ukadoc では、これがシェルの履歴も消す。次の棚卸〔`/kiro-next`〕へ渡す）。
  - シェルのフォルダの中のバルーン（`<シェル>/balloon/` を探すこと）、シェルの絵の中の文字の場所（完了 `shell-balloon`）。
  - 1 つの台本に `\![change,shell]` と `\![change,balloon]` を並べたときの扱い（今のまま、後の方が捨てられる）。
- **Adjacent expectations**:
  - `ghost-uuid` は、名前で当たらない UUID の形の値を UUID で引く照合を作る。先に着地した側に後の側が合わせ、シェルの `balloon` と `recommended.balloon` でも UUID を受ける（要件 1.6）。
  - `master-folder-resolve` は、ゴーストの `descript.txt` と記憶の場所を決める。この spec は、その決まりで決まった場所を使う。
  - `composite-shell` の合成シェルでは、合成シェル自身のフォルダの指定だけを使い、借りた相手のシェルの指定は使わない。
  - `currentghost-property-others` の、今のシェルとバルーンについて答えるプロパティは、着替えの後の両方を見る。
  - `ukadoc-catalog-refresh` が正典の写しを更新するまで、シェルの `balloon`・`default.balloon.path` の行を台帳に足せない（要件 7.3）。
  - `balloon-font-file`・`master-folder-resolve`・`ghost-uuid`・`composite-shell` は同じファイルを変えるので、実装の時期を重ねない。

## SSP で測ること（実装の最初のタスク）
このウェーブは文書だけを Linux で作るため、次の 4 点を測れない。設計には要件の答えと「外れたら直す所」を書き、実装の最初のタスクで SSP を測って `research.md` に書く。違っていれば SSP に合わせて要件とコードを直す。

1. 着替えでバルーンも替わるときの、`OnShellChanged` と `OnBalloonChange` の順と、両方が台詞を返したときに残る台詞（要件 5.4）。
2. シェルの `descript.txt` の指定と、シェルの同梱が違うバルーンを指すときに使われるもの（要件 1.1）。
3. 履歴の無いシェルを着たまま終了し、次に起動したときのバルーン（要件 4.1）。
4. 今着ているシェルを `\![change,shell]` で指したときに、バルーンが決め直されるか（要件 6.1）。

## Requirements

### Requirement 1: シェルの標準バルーン
**Objective:** As a シェルの作者, I want シェルに添えたバルーンか `descript.txt` に書いたバルーンが、そのシェルの標準バルーンになること, so that シェルの絵に合わせたバルーンを配れる

#### Acceptance Criteria
1. When シェルの標準バルーンを決めるとき, the areka shall シェルの `descript.txt` の `default.balloon.path`、`balloon`、シェルの `install.txt` の同梱の最初の 1 個の順に見て、見つかった最初のバルーンを使う。
2. The areka shall シェルの `default.balloon.path`・`balloon`・同梱の値を、ゴーストの同じ項目と同じ読み方と突き合わせ方で扱う。
3. The areka shall シェルの標準バルーンを、今のゴーストが使えるバルーン（エイリアス、ゴーストの中の `balloon/`、根の `balloon/` の順）から探す。ゴーストの中と根に同じフォルダ名があれば、ゴーストの中のものを使う。
4. When フリーシェルに標準バルーンがあるとき, the areka shall そのシェルを着るどのゴーストでも、同じ指定を使う。
5. The areka shall この版より前に入れたシェルにも、入れ直しなしで 1〜4 を当てる。
6. Where `ghost-uuid` の照合が使える, the areka shall シェルの `balloon` と推奨バルーンの `recommended.balloon` の値を、ゴーストの `balloon` と同じく UUID でも引く。
7. If シェルの `descript.txt` か `install.txt` が無いか読めないとき, then the areka shall そのファイルの指定は無いものとして続ける。読めないときは、理由をログに残す。

### Requirement 2: 着替えたときのバルーン
**Objective:** As a 利用者, I want 着替えるとシェルに合ったバルーンになり、自分で選んだバルーンはそのシェルに戻ったときも使われること, so that 着替えのたびに選び直さずに済む

#### Acceptance Criteria
1. When 着替えが行われたとき, the areka shall 着替えた先のシェルの履歴 → 推奨バルーン → シェルの標準バルーン → ゴーストの標準バルーンの順に見て、見つかった最初のバルーンを使う。
2. When 1 で決まったバルーンが使用中のバルーンと違うとき, the areka shall そのバルーンに切り替える。
3. When 1 で決まったバルーンが使用中のバルーンと同じとき, the areka shall シェルだけを替え、バルーンを作り直さず、`OnBalloonChange` を送らない。
4. If 1 のどの段にも指定が無いか、指定されたバルーンが 1 つも見つからないとき, then the areka shall 使用中のバルーンを変えない（唯一・既定・無作為の段は、着替えでは使わない）。
5. When 標準バルーンを持たないシェルへ着替えたとき, the areka shall 前のシェルのために替えたバルーンを特別に戻すことはせず、1〜4 だけで決める。
6. The areka shall メニューからの着替えと `\![change,shell]`（`random`・`lastinstalled`・隠しシェル・フリーシェルを含む）に、同じ決め方を当てる。
7. While 起動の引数で渡されたバルーンを使っている間, when 着替えが行われたとき, the areka shall 引数の無いときの着替えと同じ決め方（1〜4）を当てる。

### Requirement 3: シェルの履歴
**Objective:** As a 利用者, I want 自分で選んだバルーンだけがシェルごとに覚えられること, so that 自動で替わったバルーンが、自分の選択として残らない

#### Acceptance Criteria
1. When メニューか `\![change,balloon]`（`random`・`lastinstalled` を含む）によるバルーンの切り替えが済んだとき, the areka shall そのバルーンを、そのとき着ているシェルの履歴として覚える。使用中と同じバルーンを選んだときも覚える。
2. The areka shall シェルの履歴をゴーストとシェルの組ごとに分け、同じフリーシェルを使う 2 体のゴーストの履歴を混ぜない。
3. The areka shall 着替え・起動・ゴーストの切り替えで自動で決まったバルーン、バルーンの読み直し、バルーンのインストールを、シェルの履歴にしない。
4. When 着替えでバルーンが自動で替わったとき, the areka shall 前回のバルーンの記憶だけを、替わった後のバルーンに書き換える。
5. When バルーンの切り替えが済んだとき, the areka shall 前回のバルーンの記憶も、今と同じに書き換える。
6. If シェルの履歴のバルーンが見つからないとき, then the areka shall 履歴を消さずに次の段へ進み、そのバルーンが戻ればまた使う。
7. When この版で初めて起動したとき, the areka shall 今ある前回のバルーンの記憶をそのまま使い、シェルの履歴へは写さない。
8. While 読み取りだけの起動（`--option readonly`）の間, the areka shall シェルの履歴をその起動の間だけ使い、ファイルに書かない。
9. The areka shall シェルの履歴を、ゴーストの中のシェル・エイリアスのシェル・フリーシェルのどれについても、ゴーストの側の記憶に置く。シェルのフォルダには書かず、シェルのフォルダにある記憶を履歴として読まない。
10. When シェルが入れ直されたか（`refresh,1` を含む）更新されたとき, the areka shall そのシェルの履歴を残す。
11. If シェルの履歴を書けないとき, then the areka shall 前回のバルーンの記憶を書けないときと同じに扱う。

### Requirement 4: 起動とゴーストの切り替え
**Objective:** As a 利用者, I want 初めて起こすゴーストはシェルに合ったバルーンで、2 回目からは前回のバルーンで立つこと, so that 起動のたびに見た目が変わらない

#### Acceptance Criteria
1. When ゴーストを起こすとき, the areka shall 引数 → 前回のバルーン → 起こすシェルの履歴 → 推奨バルーン → 起こすシェルの標準バルーン → ゴーストの標準バルーン → 唯一 → 既定 → 無作為の順に見て、見つかった最初のバルーンを使う。
2. The areka shall 1 の順を、最初の起動・ゴーストの切り替え・2 体目からの呼び出し・前回の並びの復元・ゴーストの読み直しに同じに当てる（引数の段は、引数でバルーンを渡した起動だけ）。
3. The areka shall 1 の「起こすシェル」を、実際に立つシェルと同じものにする（前回のシェルが見つからずに既定のシェルで立つときは、既定のシェル）。
4. When 着替えでバルーンが替わった後に終了し、次に起動したとき, the areka shall 前回のシェルと、替わった後のバルーンで立つ。
5. When 起動かゴーストの切り替えで 1 によりバルーンが決まったとき, the areka shall 今と同じく `OnBalloonChange` を送らない。
6. If 1 のどの段でも決まらないとき, then the areka shall 今の最後の手段（切り替えは直前のバルーン、起動は既定のゴーストのバルーン）を使う。最後の手段に入る条件と、そのときに記憶を書かないことは変えない。

### Requirement 5: シェルとバルーンを一度に替える
**Objective:** As a ゴーストの作者, I want 着替えの知らせに返した台詞が、新しいシェルと新しいバルーンで表示されること, so that 着替えの直後の台詞が古いバルーンで出ない

#### Acceptance Criteria
1. When 着替えでバルーンも替わるとき, the areka shall シェルとバルーンを、同じ台詞の切れ目で続けて替え、バルーンのために次の切れ目を待たない。
2. When 着替えでバルーンも替わったとき, the areka shall 両方が替わった後に `OnBalloonChange` と `OnShellChanged` を 1 回ずつ送り、返された台詞を新しいシェルと新しいバルーンで表示する。
3. The areka shall 2 の 2 つのイベントの Reference を、今の切り替えと同じにする。
4. The areka shall 2 の 2 つを `OnBalloonChange`、`OnShellChanged` の順に送り、両方が台詞を返したときは `OnShellChanged` の台詞を残す。
5. When `OnShellChanging` の台詞が利用者の中断で取りやめになったとき, the areka shall シェルもバルーンも替えない。
6. If シェルを替えられなかったとき, then the areka shall バルーンも替えず、今の着替えの失敗と同じに扱う。
7. If シェルは替えられ、バルーンだけを替えられなかったとき, then the areka shall シェルの着替えを成功とし、使用中のバルーンを続け、`OnBalloonChange` を送らず、失敗をログに残す。
8. When 着替えでバルーンも替わったとき, the areka shall バルーンのメニューの印・説明書・ネットワーク更新の対象・バルーンのプロパティを、替わった後のバルーンのものにする。

### Requirement 6: 読み直しと記録
**Objective:** As a シェルの作者と areka の開発者, I want 読み直しでバルーンが勝手に替わらず、指定が当たらなかった理由が分かること, so that 作りかけのシェルを確かめられる

#### Acceptance Criteria
1. When 今着ているシェル自身への切り替えが頼まれたとき（`\![change,shell,random]` などの結果が今のシェルだったときを含む）, the areka shall 今と同じくシェルを作り直し、バルーンは決め直さない。
2. When `\![reload,shell]`・`\![reload,descript]` かネットワーク更新の後の読み直しが行われたとき, the areka shall バルーンを決め直さない。変わった指定は、次の着替えから使う。
3. If ある段の指定のバルーンが見つからないとき, then the areka shall 警告を指定ごとに 1 件残し（段の名前か項目名と、書かれた値を含む。履歴と前回のバルーンの段も同じ）、次の段へ進む。
4. When 着替えのバルーンが決まったとき, the areka shall シェル、決まった段、バルーンのフォルダ、替えたかどうかをログに 1 件残す。
5. If 指定が書かれていないか値が空のとき, then the areka shall 見つからなかったという警告を残さない。

### Requirement 7: 説明と対応表
**Objective:** As a シェルの作者と areka の開発者, I want 決め方と areka が独自に決めた所が文書に書かれていること, so that 書き方を調べられ、後の spec が同じ決まりを使える

#### Acceptance Criteria
1. The areka の対応表（`doc/COMPAT_ARCHITECTURE.md` §8） shall バルーンを決める段の並びとゴーストの `balloon` の読み方の今の行を新しい順に直し、ukadoc に書かれていないこと（要件 1.1・3.1・3.7・3.9・4.1・5.1・5.4・5.7・6.1）を areka がどう決めたかを記録する。
2. The areka の網羅の台帳 shall ゴーストの `balloon`・`default.balloon.path` と `install.txt` の `*.directory` の行の説明を今の働きに直し、`recommended.balloon`・`recommended.balloon.path` の行を、警告が未対応であることを書いて縮退（`degraded`）に替える。
3. If この spec の完了のときに、正典の写し（`doc/ukadoc-coverage/catalog.toml`）にシェルの `balloon`・`default.balloon.path` の項目が無いとき, then the 本 spec の完了の手順 shall 台帳に行を足さず、足す 2 行・状態・持ち主と、ソースに書いた正典の URL を検査の読める印に替えることを `ukadoc-catalog-refresh` の brief へ申し送る。在るときは、2 行を台帳に足す。
4. The areka のシェルの作者向けの説明（`doc/freeshell.md`） shall 同梱の最初の 1 個がシェルの標準バルーンになることと、`descript.txt` での書き方を書く。
5. The areka の利用者向けの説明 shall 着替えるとバルーンも替わりうることと、自分で選んだバルーンがシェルごとに覚えられることを書く（`dist/README.txt`。着地するときに説明がマニュアルへ移っていれば、そちら）。

### Requirement 8: 自動テスト
**Objective:** As a areka の開発者, I want 決め方が実機の状態に左右されないテストで確かめられること, so that 後の変更で順が崩れたときにすぐ分かる

#### Acceptance Criteria
1. The areka のテスト shall 要件 2.1 と 4.1 の各段について、その段が下の段より優先されることと、見つからないときに次の段へ進むことを確かめる。
2. The areka のテスト shall シェルの標準バルーンの 3 つの指定の順、ゴーストの中と根の同じフォルダ名、`accept` のあるシェルとフリーシェルの両方を確かめる。
3. The areka のテスト shall 履歴になる切り替えとならない切り替え、同じフリーシェルを使う 2 体の履歴が混ざらないこと、シェルの入れ直しの後も履歴が残ること、前の版の記憶だけがある状態からの起動を確かめる。
4. The areka のテスト shall 着替えでバルーンが替わるとき・替わらないとき・取りやめ・片方だけの失敗について、イベントの数と順、記憶、使うシェルとバルーンを確かめる。
5. The areka のテスト shall 着替えの後の再起動で、同じシェルとバルーンに決まることを確かめる。
6. The areka のテスト shall SSP とネットワークを使わず、何度回しても同じ結果になる。

## 要件の話し合いで決めたこと
2026-12-23 に開発者が 9 件とも推奨案で承認した。

| # | 決めること | 決めた答え（要件） | 理由と他の案 |
|---|---|---|---|
| 1 | シェルの `descript.txt` の `balloon`・`default.balloon.path` も読むか。同梱との順 | 読む。`default.balloon.path` → `balloon` → 同梱（1.1） | ukadoc では、どちらもシェルの標準バルーンの指定。同梱との順は ukadoc に無いので、ゴーストの側の今の順に揃えた。他の案は、`brief.md` のとおり同梱だけにすること |
| 2 | 推奨バルーンを順に入れるか | 入れる。警告は出さない（2.1・4.1） | `brief.md` は範囲の外としている。しかし入れないと、推奨を持つゴーストで、推奨より下のはずのシェルの標準バルーンが勝つ。読み方は標準と同じで、足すのは 1 段。他の案は、範囲の外のままにし、この食い違いを対応表に書くこと |
| 3 | 今ある前回のバルーンの記憶を、シェルの履歴へ写すか | 写さない（3.7） | 今の記憶は起動のたびに書かれ、利用者が選んだものか見分けられない。写さないと、前の版で選んだバルーンは、次の起動では使われるが、一度着替えて戻ると標準バルーンに替わりうる。他の案は、最初の起動で前回のシェルの履歴として 1 度だけ写すこと（自動で決まったバルーンも、利用者の選択として残る） |
| 4 | 起動とゴーストの切り替えの順 | 前回のバルーンを一番上に残し、シェルの指定はその下に足す（4.1） | ukadoc は標準を「初回起動時」のものとし、2 回目からの起動には触れない。今の利用者のバルーンが、版を上げただけで替わることも無い。ただし、記憶のあるゴーストでは、紐づくシェルを着ていても次に着替えるまで替わらない。他の案は、起動でも着替えと同じ順を使い、前回のバルーンをその下に置くこと |
| 5 | シェルとバルーンを一度に替えるか。知らせの順と、バルーンだけ失敗したとき | 一度に替える。`OnBalloonChange` → `OnShellChanged`。バルーンだけの失敗では着替えを通す（5.1・5.4・5.7） | 別々に替えると、`OnShellChanged` の台詞が古いバルーンで出る。後のイベントの台詞が前の台詞を置き換えるので、利用者が頼んだ着替えの台詞が残る順にした。順は SSP で測る。他の案は、シェルの後に別の切れ目でバルーンを替えること（変更は小さい） |
| 6 | シェルの標準バルーンが、ゴーストの中の `balloon/` の同じ名前を指せるか | 指せる。ゴーストの中が先（1.3） | `accept` のあるシェルの同梱は、今はゴーストの中に入るので、指せないと使えない。フリーシェルの同梱と同じフォルダ名のバルーンがゴーストの中にあれば、そちらが使われる。他の案は、フリーシェルのときだけ根を先に探すこと |
| 7 | 今着ているシェル自身への切り替えで、バルーンを決め直すか | 決め直さない（6.1） | areka は、この切り替えを読み直しの代わりとして扱っている（対応表 378 行）。決め直すと、履歴の無い利用者のバルーンが読み直しだけで替わる。他の案は、ふつうの着替えと同じに決め直すこと。SSP で測る |
| 8 | 履歴の置き場 | ゴーストの側（3.9・3.10） | シェルのフォルダに置くと、`refresh,1` の入れ直しで消え、書庫に混ざった作者の記憶が利用者の履歴として読まれ、エイリアスの先の作業フォルダにファイルができる。他の案は、シェルごとの記憶の今の決まりに従うこと |
| 9 | 使用中と同じバルーンの選び直しを履歴にするか | する（3.1） | 本人が選んだ操作なので、後で作者の指定が変わっても続くようにする。他の案は、残さないこと |

利用者から見た変化: ukadoc の順では、ゴーストに標準バルーン（同梱を含む）があると、シェルに何も指定が無くても、着替えのときにゴーストの標準バルーンへ替わる。今の areka は、着替えてもバルーンを変えない。利用者から見て一番大きい変化はこれである。
