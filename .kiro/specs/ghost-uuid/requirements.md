# Requirements Document

## Project Description (Input)
**誰が困っているか**: SSP 2.9.35 から使えるようになった UUID で、ゴースト・シェル・バルーンを指す台本や辞書を書く作者と、`--ghost` に UUID を渡す利用者。

**今の状況**: areka は UUID を計算せず、どこでも受けない。`\![call,ghost,R5dVNluBvKjtQqjP0dAuoA==]` は SSP では相手に届くが、areka では「見つからない」になる。プロパティ `uuid`・`uuid_base`・`metainfo`・`githubrepo` にも値が無い。

**何を変えるか**: ukadoc の手順どおりに `descript.txt` の値から UUID を計算する。名前を受け取る所で、名前にもフォルダ名にも一致しない UUID の形の値を、UUID で照合する。4 つのプロパティを読めるようにし、プロパティの括弧の中の UUID が小文字に変わらないようにする。詳細は `brief.md`（最後の節「棚卸60の再測定」が前の節より新しい）。

## Introduction
UUID は `descript.txt` の値から計算する 24 文字の文字列で、名前を変えても、同じ名前のゴーストが別にあっても、指す相手が変わらない（`descript.txt` に `metainfo`・`githubrepo`・`homeurl` のどれかがある場合）。この spec は、UUID の計算と、名前を受け取る所での照合を足す。名前で一致する値の働きは変えない。

この文書で使う語:

- **UUID の形**: base64 の文字（`A`〜`Z`・`a`〜`z`・`0`〜`9`・`+`・`/`）22 個の後ろに `==` が付いた 24 文字。ハイフン区切りの GUID は含まない。
- **UUID の元**: UUID を計算する文字列のうち、`uuid_base` を足す前のもの。
- **対象**: UUID を計算するゴースト・シェル・バルーン。
- **UUID の照合**: UUID の形の値を、対象の UUID と、大文字と小文字を区別して比べること。
- **値なし**: プロパティの「その名前は無い」という今の答え。空の文字列とは別。
- **【議題 n】**: ukadoc だけでは決まらず、開発者が決めた所。番号は末尾の「要件の話し合いで決めたこと」に対応する。

## 正典（2026-12-23 に ukadoc の MCP で読んだ）

| 項目 | 定め | URL |
|---|---|---|
| UUID の元 | `metainfo` の値 → `githubrepo` から作った URL → `homeurl`（URL の変換はかけない。var.txt や SHIORI の値は使わない）→ `name` の順。`uuid_base` があれば後ろに足す。UTF-8（末尾に改行を足さない）の MD5 を base64 にする | [uuid](https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#uuid) |
| 計算できない場合 | 「uuidvalue が空になる(名前もない)ときは、取得に失敗する」 | 同上 |
| 名前の代わりに書ける所 | 「名前などと一致しないときに、UUIDの形(base64の22文字と==)のものだけを照合する」 | 同上 |
| `githubrepo` | 「既定ブランチを master とみなし、`https://raw.githubusercontent.com/<owner>/<repo>/master/.ukagaka/`」を使う。`metainfo` と両方あれば `metainfo` を優先する。ゴースト・シェル・バルーンのどれにもある | [ゴースト](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#githubrepo)・[シェル](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#githubrepo)・[バルーン](https://ukatech.shillest.net/ukadoc-spec/descript_balloon.html#githubrepo) |
| `metainfo` | 「末尾の / の有無を含め、URL を書き換えると UUID が変わる」。プロパティは、`githubrepo` だけが書かれているときも取得に失敗する | [descript](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#metainfo)・[プロパティ](https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#metainfo) |
| raiseother の宛先 | 「起動しているゴーストのUUIDも指定できる。同じUUIDのゴーストが複数起動している場合は、表示中のゴースト、なければ起動中のゴーストの並びの先頭のもの」 | [raiseother](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-raiseother-r0-r1-r2) |
| 一覧の括弧の中 | 「ID・パス・名前のどれにも一致しなかったときに照合する。同じUUIDのゴーストが複数あれば、並びの先頭」（`ghostlist`・`activeghostlist`・`balloonlist`） | [ghostlist](https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#ghostlist) |
| `--ghost` | 「フォルダ名/ゴースト名の代わりに、ゴーストのUUID…も指定できる」 | [起動オプション](https://ukatech.shillest.net/ukadoc-ssp/functions/option/) |

インストール済みの中に同じ UUID が複数あるときの `\![call,ghost]`・`\![change,*]`・`--ghost` の選び方は、ukadoc に書かれていない。

## 今の areka（main `23fc674` で読んだ。ビルドとテストは回していない）

1. ゴーストの名前は、名前（大文字と小文字を区別）→ フォルダ名の順で引く。`\![change,ghost]`・`\![call,ghost]`・`--ghost`・`\![open,explorer,ghost,名前]` が同じ引き方を使う（`crates/areka-session/src/ghost_switch_entry.rs` の `resolve_switch_target`）。
2. シェルとバルーンも名前 → フォルダ名の順で引く。最上位の `shell\` のシェルは、ほかの候補が一致しないときだけ見る。`\![change,shell]`・`\![change,balloon]`・`\![open,explorer,shell|balloon,名前]`・`--dump-shell` が同じ引き方を使う（`crates/areka-runtime/src/shell_balloon_resolve.rs` の `find_by_name_or_folder`）。
3. ゴーストの `descript.txt` の `balloon` は、名前 → フォルダ名の順で引く（`crates/areka-session/src/boot_resolve.rs` の `find_balloon_by_name`）。
4. `recommended.balloon`・`recommended.ghost` を読む所は無い。台帳の 2 行も `absent`（未対応）で、持ち主が決まっていない。
5. `\![raiseother]`・`\![notifyother]` の宛先は、起きているゴーストの名前だけで引く（`crates/areka-session/src/other_ghost_target.rs`）。
6. `currentghost.balloon.` の `name`・`path`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl` は値がある。`currentghost.name` など `currentghost.` 直下の汎用の名前にはまだ値が無く、`currentghost-property-others` の持ち物になっている。
7. プロパティの名前は、括弧の中も含めて半角の英字を小文字にしてから引く（`crates/areka-sylphya/src/key.rs` の `parse_seg`）。
8. `--ghost` の次の引数が `/` で始まると、別の起動オプションの名前として読まれる（`crates/areka/src/cli/parse.rs` の `is_option`）。UUID の 64 個に 1 個は `/` で始まるので、そのままでは `--ghost /MKek7qU23UcjV3XmKpPGQ==` を受けられない（`--ghost=/MKek…` は値として読まれる）。

## Boundary Context
- **In scope**:
  - ゴースト・シェル・バルーンの UUID の計算と、`descript.txt` の `metainfo`・`githubrepo`・`uuid_base` の読み取り。
  - `\![change,ghost]`・`\![call,ghost]`・`\![change,shell]`・`\![change,balloon]`・`--ghost`・ゴーストの `descript.txt` の `balloon`・`\![raiseother]`・`\![notifyother]` での UUID の照合。
  - `uuid`・`uuid_base`・`metainfo`・`githubrepo` を、`currentghost.` と `currentghost.balloon.` の下で読めるようにすること。
  - プロパティの括弧の中の UUID を、書かれた綴りのまま扱うこと。
  - 網羅の台帳・`doc/COMPAT_ARCHITECTURE.md`・利用者向けの説明の更新、決定論のテスト。
- **Out of scope**:
  - `recommended.balloon`・`recommended.ghost` での照合（今の areka はこの 2 つを読まない）。【議題 1】
  - 一覧の根そのもの（`ghostlist`・`activeghostlist`・`balloonlist`）と `currentghost.shelllist`。
  - `history.*`・`rateofuselist`・`pluginlist` と、プラグイン宛てのタグ（areka に元になるものが無い）。
  - `\![timerraiseother]`・`\![timernotifyother]`（タグがまだ無い）。
  - SSTP の受け口（`ReceiverGhostUUID`・`IfGhost`・EXECUTE の `Get…UUIDList`・`Get…MetaInfoList`）。
  - metainfo フォルダを読みに行くこと、過去の UUID を受けること（ukadoc も SSP は読みに行かないと書く）。
  - MCP の `ghost_name` で UUID を受けること。
  - 名前とフォルダ名の引き方、特別な名前（`random`・`sequential`・`lastinstalled`・`__SYSTEM_ALL_GHOST__`）の働き、素材 ID（`種別:id`）。
- **Adjacent expectations**:
  - `property-catalog-lists` は、一覧の根の括弧の中の UUID を、この spec の計算と照合で引く。`sstp-receive` は、SSTP の宛先と一覧の答えに同じ計算を使う。どちらも、この spec と後に着地した方がつなぐ。
  - `currentghost-property-others` は、`currentghost.` 直下の残りの汎用の名前と `currentghost.shelllist` を持つ。`currentghost.shelllist` の 4 つの名前は、あちらがこの spec の計算を使って出す。
  - `recommended.*` を読む働きを作る spec は、この spec の照合を使って UUID を受ける。
  - `ukadoc-catalog-refresh` が正典の写しを更新するまで、台帳に新しい行は足せない（要件 8.2）。
  - `ghost-material-metadata`・`master-folder-resolve` は同じファイル（`crates/areka-ghost/src/catalog.rs`）を変えるので、実装の時期を重ねない。

## Constraints
- MD5 は OS の機能（CNG の `BCryptHash`）で計算し、`md-5` などの外部クレートを足さない（`tech.md` の決めに合わせる）。【議題 10】
- 一覧の素性（`crates/areka-ghost/src/catalog.rs` の `Identity`）に、UUID のための欄を 1 つだけ足す。完了した `areka-P0-baseware-root-layout` の要件 2.9「7 項目だけ」は、この 1 欄に限って改める。【議題 11】

## SSP で測ること（実装の最初のタスク）
ukadoc に書かれていない次の 4 点は、このウェーブでは測れない（文書だけを Linux で作るため）。設計には要件の答えと「外れたら直す所」を書き、実装の最初のタスクで SSP（2.9.35 以降）を測って `research.md` に書く。測った結果が要件と違えば、SSP に合わせて要件とコードを直す。どれも選び方の数行で、骨組みは変わらない。

1. `githubrepo` が `https://github.com/<owner>/<repo>` ちょうどでないとき（末尾の `/`・`.git`・`http://`・`/tree/main` 付き・GitHub でない URL）の `uuid`（要件 1.4・1.5）。
2. インストール済みの中に同じ UUID が複数あるときに、`\![call,ghost]`・`\![change,ghost]`・`\![change,shell]`・`\![change,balloon]` が選ぶもの（要件 2.4）。
3. `name`・`homeurl`・`metainfo`・`githubrepo` が無く、`uuid_base` だけがあるときの `uuid`（要件 1.8）。
4. 送り手自身の UUID を `\![raiseother]` に書いたときの働き。送り手と同じ UUID のゴーストが別に起きている場合も測る（要件 5.4）。

## Requirements

### Requirement 1: UUID を計算する
**Objective:** As a ゴーストの作者, I want areka が SSP と同じ UUID を計算すること, so that SSP 向けに書いた UUID が areka でも同じ相手を指す

#### Acceptance Criteria
1. The areka shall ゴースト・シェル・バルーンの UUID を、UUID の元に `uuid_base` を足した文字列の、UTF-8（末尾に改行を足さない）の MD5 の 16 バイトを base64 にした 24 文字とする。
2. When UUID の元が `https://raw.githubusercontent.com/Taromati2/Taromati2/master/.ukagaka/` で `uuid_base` が無いとき, the areka shall UUID を `R5dVNluBvKjtQqjP0dAuoA==` とする。
3. When 対象の `descript.txt` に `metainfo` があるとき, the areka shall その値を UUID の元とし、`githubrepo`・`homeurl`・`name` を使わない。
4. When `metainfo` が無く、`githubrepo` が `https://github.com/<owner>/<repo>` の形（末尾の `/` はあってもよい）のとき, the areka shall `https://raw.githubusercontent.com/<owner>/<repo>/master/.ukagaka/` を UUID の元とする。【議題 2】
5. If `metainfo` が無く、`githubrepo` が 4 の形でないとき, then the areka shall `githubrepo` が書かれていないものとして UUID の元を決め、読めなかった値をログに残す（一覧を読み直すたびに同じ警告を繰り返さない）。【議題 2】
6. When `metainfo` も UUID の元に使える `githubrepo` も無いとき, the areka shall `descript.txt` の `homeurl` の値を UUID の元とし、`homeurl` も無ければ `name` の値を UUID の元とする。
7. When `descript.txt` に `uuid_base` があるとき, the areka shall その値を、間に何も挟まずに UUID の元の後ろへ足す。
8. If `metainfo`・UUID の元に使える `githubrepo`・`homeurl`・`name` のどれも無いとき, then the areka shall `uuid_base` の有無にかかわらず、その対象を UUID を持たないものとする。【議題 3】
9. The areka shall `descript.txt` の値を、名前などの今の項目と同じ読み方（文字コードの判定・項目名の大文字と小文字を区別しない・値の前後の空白を落とす・空の値は書かれていないものとする）で読み、読んだ値の途中の文字と末尾の `/` を変えない。
10. The areka shall UUID の計算に、対象の `descript.txt` に書かれた値だけを使い、ネットワーク・SHIORI の答え・ネットワーク更新で変わった更新先・ゴーストの中の `.ukagaka` フォルダを使わない。

### Requirement 2: UUID で照合する共通の決まり
**Objective:** As a 今のゴーストを使っている利用者, I want 名前で書かれた指定が今までどおりに働くこと, so that UUID が使えるようになっても動いている台本が変わらない

#### Acceptance Criteria
1. When 要件 3〜5 の指定の値が、特別な名前でもなく、名前とフォルダ名（その指定が今受けるもの）のどれにも一致せず、UUID の形であるとき, the areka shall その値を UUID の照合で引く。
2. When 要件 3〜5 の指定の値が UUID の形で、名前かフォルダ名にも一致するとき, the areka shall UUID の照合をせず、今と同じものを選ぶ。
3. If 値が UUID の形でないとき, then the areka shall UUID の照合をしない（長さの違う値、`==` で終わらない値、ハイフン区切りの GUID を含む）。
4. When インストール済みのものに同じ UUID の候補が 2 つ以上あるとき, the areka shall 候補の並びの先頭を選ぶ（並びは、今の名前の照合が使うものと同じ）。【議題 4】
5. If UUID の照合でも一致するものが無いとき, then the areka shall 名前が見つからないときと同じ結果にし、同じログを残す。
6. When UUID の照合で相手が決まったとき, the areka shall 書かれた値と、決まったゴースト・シェル・バルーンのフォルダ名をログに 1 件残す。
7. When UUID の照合で相手が決まったとき, the areka shall その後の働き（イベントとその Reference、断る条件、覚える値）を、同じ相手を名前で指したときと同じにする。

### Requirement 3: ゴーストを UUID で指す
**Objective:** As a ゴーストの作者と areka の利用者, I want 切り替え・呼び出し・起動でゴーストを UUID で指せること, so that 相手の名前が変わったり、同じ名前のゴーストがあったりしても、目当てのゴーストが出る

#### Acceptance Criteria
1. When `\![change,ghost,値]` の値が要件 2.1 に当たるとき, the areka shall UUID が一致するインストール済みのゴーストへ切り替える。
2. When `\![call,ghost,値]` の値が要件 2.1 に当たるとき, the areka shall UUID が一致するインストール済みのゴーストを呼び出す。
3. When 起動オプション `--ghost` の値が要件 2.1 に当たるとき, the areka shall UUID が一致するインストール済みのゴーストで起動する。
4. When `--ghost` か `--dump-shell` の値を書く位置（空白で区切った次の引数）に `/` で始まる UUID の形の引数があるとき, the areka shall それを別の起動オプションの名前とせず、そのオプションの値として読む。【議題 5】
5. When `--ghost` の値が UUID の形のとき, the areka shall それをフォルダの絶対パスとして扱わない（`//` で始まる値を含む）。

### Requirement 4: シェルとバルーンを UUID で指す
**Objective:** As a ゴーストの作者, I want シェルとバルーンを UUID で指せること, so that 配布元が名前を変えても、着替えと標準のバルーンの指定が効き続ける

#### Acceptance Criteria
1. When `\![change,shell,値]` の値が要件 2.1 に当たるとき, the areka shall 今のゴーストが切り替えられるシェルのうち、UUID が一致するものへ切り替える。
2. When 最上位の `shell\` のシェルとほかのシェルの UUID が同じとき, the areka shall ほかのシェルを選ぶ。
3. When `\![change,balloon,値]` の値が要件 2.1 に当たるとき, the areka shall 今のゴーストが使えるバルーンのうち、UUID が一致するものへ切り替える。
4. When ゴーストの `descript.txt` の `balloon` の値が要件 2.1 に当たるとき, the areka shall 起動とゴーストの切り替えで、UUID が一致するバルーンをその指定のバルーンとする（`default.balloon.path` や前回のバルーンの記憶との優先の順は変えない）。
5. The areka shall ゴーストの `descript.txt` の `default.balloon.path` を UUID で照合しない。
6. When `\![open,explorer,種類,名前]` の名前か `--dump-shell` の値が要件 2.1 に当たるとき, the areka shall 切り替えのタグと同じく UUID の照合で引く。【議題 6】

### Requirement 5: 起きているほかのゴーストへ UUID でイベントを送る
**Objective:** As a ゴーストの作者, I want `\![raiseother]`・`\![notifyother]` の宛先に UUID を書けること, so that 同じ名前の別のゴーストへ間違えて話しかけずに済む

#### Acceptance Criteria
1. When `\![raiseother]`・`\![notifyother]` の名前の欄の 1 つの名前が、起きているどのゴーストの名前とも一致せず、UUID の形であるとき, the areka shall UUID が一致する起きているほかのゴーストへイベントを送る。
2. When 値が送り手自身の UUID と一致せず（一致するときは 4）、同じ UUID のゴーストが 2 体以上起きているとき, the areka shall 交代モードなら表示中のゴースト、表示中のゴーストがその中に無いか交代モードでなければ、起きた順の先頭の 1 体だけへ送る。
3. When 名前の欄がバイト値 1 で区切られた複数の名前のとき, the areka shall UUID と名前を混ぜて書けるようにし、書かれた順に送る。
4. When 値が UUID の照合で送り手自身の UUID と一致したとき, the areka shall 同じ UUID のゴーストがほかに起きていても、その値の分は送らず、失敗のイベントにも含めず、送らなかったことをログに残す（送り手自身の名前を書いたときと同じ）。【議題 7】
5. If UUID が一致するゴーストが起きていないとき, then the areka shall 名前が見つからないときと同じ失敗のイベントを送り手へ返し、インストール済みで起きていないゴーストを起こさない。
6. While ゴーストが起きている間, the areka shall そのゴーストの UUID として、そのゴーストを起こしたとき（`\![reload,…]` で `descript.txt` を読み直したときはそのとき）の `descript.txt` から計算した値を使う。

### Requirement 6: 4 つのプロパティを読む
**Objective:** As a 辞書を書く作者, I want 今のゴーストとバルーンの UUID とその元の値をプロパティで読めること, so that 自分の UUID を相手に伝えたり、宛先に使ったりできる

#### Acceptance Criteria
1. When `currentghost.uuid`・`currentghost.uuid_base`・`currentghost.metainfo`・`currentghost.githubrepo` が読まれたとき, the areka shall 今のゴーストの UUID と、`descript.txt` に書かれた 3 つの値を返す。【議題 8】
2. When `currentghost.balloon.uuid`・`currentghost.balloon.uuid_base`・`currentghost.balloon.metainfo`・`currentghost.balloon.githubrepo` が読まれたとき, the areka shall 今のゴーストが使っているバルーンについて、1 と同じ 4 つの値を返す。
3. If `uuid_base`・`metainfo`・`githubrepo` が対象の `descript.txt` に書かれていないとき, then the areka shall その名前に値なしで答える（空の文字列を返さない）。
4. If 対象が UUID を持たないとき（要件 1.8）, then the areka shall `uuid` に値なしで答える。
5. When `metainfo` が無く `githubrepo` だけが書かれているとき, the areka shall `metainfo` に値なしで答え、`githubrepo` から作った URL を返さない。
6. When ゴーストかバルーンが切り替わった、または `\![reload,…]` でその `descript.txt` が読み直されたとき, the areka shall その後の読み取りに、新しいゴーストかバルーンの値を返す。
7. If 4 つの名前への書き込みが求められたとき, then the areka shall 値を変えず、書き込めないほかの汎用の名前（`name` など）と同じ扱いにする。

### Requirement 7: プロパティの括弧の中の UUID
**Objective:** As a 辞書を書く作者, I want `ghostlist(UUID).name` のように書いた UUID が書いたとおりに扱われること, so that 大文字と小文字だけが違う別の UUID と取り違えられない

#### Acceptance Criteria
1. When プロパティの名前の括弧の中が UUID の形のとき, the areka shall 書かれた大文字と小文字のままの値を名前の読み取りの結果に残し、UUID の照合にその値を使えるようにする（一覧の値がまだ無い間は、読み取りの結果で確かめる）。
2. The areka shall 括弧の中の名前で引く今の働き（名前は半角の英字の大文字と小文字を区別しない・UUID の形の名前を含む）と、括弧の外の名前の読み方を変えない。
3. Where `ghostlist`・`activeghostlist`・`balloonlist` の値が読める（`property-catalog-lists` が先に着地している）, the areka shall 括弧の中の値が ID・パス・名前のどれにも一致せず UUID の形のときに UUID で照合し、同じ UUID が複数あれば一覧の並びの先頭を選び、この 3 つの一覧の `uuid`・`uuid_base`・`metainfo`・`githubrepo` も要件 6 と同じ決まりで返す。
4. Where SSTP の宛先指定が使える（`sstp-receive` が先に着地している）, the areka shall `ReceiverGhostUUID` と `IfGhost` の UUID を、この spec の計算で照合する。

### Requirement 8: 記録と説明
**Objective:** As a areka の開発者と利用者, I want UUID を使える所と、areka が独自に決めた所が文書に書かれていること, so that 後の spec が同じ計算を使え、利用者が書き方を調べられる

#### Acceptance Criteria
1. The areka の網羅の台帳 shall 今ある `\![raiseother]`・`\![notifyother]` の行から「UUID の宛先は未対応」を消し、この 2 行と `\![change,ghost]`・`\![call,ghost]`・`\![change,shell]`・`\![change,balloon]`・ゴーストの `descript.txt` の `balloon` の行の備考に、UUID を受けることを書く（この 7 行の持ち主は変えない）。`currentghost.` と `currentghost.balloon.` の汎用の名前の 2 行の備考には、要件 6 の 4 つの名前の答えを書き、`doc/ukadoc-coverage/briefing-sakura-script.md` の `\![raiseother]`・`\![notifyother]` の 2 行からも「UUID の宛先は未対応」を消す。
2. Where 正典の写し（`doc/ukadoc-coverage/catalog.toml`）に `uuid`・`uuid_base`・`metainfo`・`githubrepo` の項目がある, the areka の網羅の台帳 shall プロパティの 4 行と、ゴースト・シェル・バルーンの `descript.txt` の `metainfo`・`githubrepo`・`uuid_base` の 9 行を、持ち主を本 spec、状態を実装の範囲に合わせて書く。
3. If この spec の完了のときに正典の写しに 2 の項目が無いとき, then the 本 spec の完了の手順 shall 台帳に行を足さず、足す 13 行・状態・持ち主と、ソースに書いた正典の URL を検査の読める印に替えることを `ukadoc-catalog-refresh` の brief へ申し送る。【議題 9】
4. The areka の互換の記録（`doc/COMPAT_ARCHITECTURE.md` §8） shall 「UUID を受けない」と書いた今の 2 行（`\![call,ghost,…]` の `sequential` と UUID での指定・UUID の宛先）を今の働きに直し、ukadoc に書かれていない所を areka がどう決めたか（要件 1.4・1.5・1.8・2.4・3.4・4.6・5.4 の結果と、6.3 の値なしの答えが `currentghost.balloon.craftman` などの空の文字列と違うこと）を記録する。
5. The areka の利用者向けの説明 shall `--ghost` の値に UUID を書けることと、名前・フォルダ名・UUID の順で探すことを書く（`dist/README.txt`。着地するときに起動オプションの説明がマニュアルへ移っていれば、そちら）。
6. When 外部のライブラリを足したとき, the areka の `THIRD-PARTY-NOTICES.md` shall その表記を含み、ライセンスの検査に通る。

### Requirement 9: 自動テスト
**Objective:** As a areka の開発者, I want UUID の計算と照合がネットワークや実機の状態に左右されないテストで確かめられること, so that 後の変更で SSP と違う UUID になったときにすぐ分かる

#### Acceptance Criteria
1. The areka のテスト shall 要件 1.2 の例の値、UUID の元の選び方（`metainfo`・`githubrepo`・`homeurl`・`name` の優先の順）、`uuid_base` の足し方、日本語の `name` を Shift_JIS で書いた `descript.txt`、UUID を持たない対象を確かめる。
2. The areka のテスト shall 要件 3〜5 の指定ごとに、名前が UUID より優先されること、UUID で一致すること、一致するものが無いときの結果、同じ UUID が複数あるときの選び方を確かめる。
3. The areka のテスト shall 大文字と小文字だけが違う UUID が一致しないことを、照合とプロパティの括弧の中の両方で確かめる。
4. The areka のテスト shall `/` で始まる UUID を `--ghost` が受けることと、4 つのプロパティの値と値なしの答えを確かめる。
5. The areka のテスト shall ネットワーク・SSP・画面を使わず、何度回しても同じ結果になる。

## 要件の話し合いで決めたこと
2026-12-23 に開発者が 11 件とも推奨案で承認した。2・3・4・7 は、実装の最初に SSP で測り、違えば SSP に合わせる。

| # | 議題 | 決定（要件） | 理由と採らなかった案 |
|---|---|---|---|
| 1 | `recommended.balloon`・`recommended.ghost` を範囲に入れるか | 外す（Boundary Context） | `brief.md` の Scope は範囲に入れているが、areka はこの 2 つを読まず、薦めと違うバルーンを選んだときの警告も無いので、照合しても見える変化が無い。入れるなら警告の働きから作ることになり、別の spec の大きさになる |
| 2 | `githubrepo` が決まった形でないときの扱い | 末尾の `/` だけ許し、ほかは書かれていないものとする（1.4・1.5） | ukadoc は `https://github.com/<owner>/<repo>` の形しか書いていない。SSP で測って合わせる |
| 3 | `uuid_base` だけがある対象 | UUID を持たない（1.8） | ukadoc の「名前もない」を UUID の元が空の場合と読んだ。`uuid_base` だけで計算する読み方もできる。SSP で測って合わせる |
| 4 | インストール済みの中に同じ UUID が複数あるときの選び方 | 並びの先頭（2.4） | ukadoc は `ghostlist(UUID)` を並びの先頭としている。今の名前の照合も同じ。SSP で測って合わせる |
| 5 | `/` で始まる UUID を `--ghost`・`--dump-shell` の次の引数で受けるか | 受ける（3.4） | 受けないと UUID の 64 個に 1 個が `--ghost=…` の形でしか使えない。`/` で始まる起動オプションは 2 文字だけなので、24 文字の UUID と紛れない。他の案は `--ghost=…` を使うよう説明に書くこと |
| 6 | ukadoc が UUID を書けるとしていない `\![open,explorer,…]` と `--dump-shell` | 受ける（4.6） | 今は切り替えのタグと同じ引き方を使う。ここだけ受けないようにすると引き方が 2 つに分かれる。他の案は、ukadoc にある所だけに絞ること |
| 7 | 送り手自身の UUID を宛先に書いたとき | 同じ UUID のゴーストがほかに起きていても送らず、失敗にもしない（5.4） | 送り手自身の名前を書いたときと同じ（今も、同じ名前のゴーストがほかに起きていても送らない）。同じ UUID のゴーストが別に起きているときにそちらへ送る案もある。SSP で測って合わせる |
| 8 | `currentghost.uuid` など 4 つを、この spec で出すか | 出す（6.1） | `brief.md` の Desired Outcome に従う。`currentghost.` 直下の汎用の名前は `currentghost-property-others` の持ち物なので、この 4 つだけ先に出すことになる。他の案は、`currentghost.balloon.` の 4 つだけを出し、残りをあちらへ申し送ること |
| 9 | 台帳の新しい行を、`ukadoc-catalog-refresh` の着地まで待つか | 待たずに完了し、足す行を申し送る（8.3） | 写しに無い id を台帳に書くと検査が失敗し、写しは手で直せない。今の道具は新しい写しを読めず、id の綴りも変わる見込みなので、先に書いておくこともできない |
| 10 | MD5 を何で計算するか | OS の機能（CNG）を使い、`md-5` を足さない（Constraints） | `tech.md` は、ネットワーク更新の MD5 を OS の機能で賄い「`md-5` も足さない」と決めている。CNG なら外部のパッケージは増えないが、同じ呼び出しが 2 か所になる。他の案は `md-5` を足して `tech.md` を直すこと |
| 11 | 一覧の素性（`Identity`）に欄を足してよいか | 1 欄だけ足す（Constraints） | 完了した `areka-P0-baseware-root-layout` の要件 2.9 は、素性を 7 項目に限っている。足さない案では、名前で当たらないたびに候補の `descript.txt` を全部読み直す |
