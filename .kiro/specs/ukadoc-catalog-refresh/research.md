# ギャップ分析: ukadoc-catalog-refresh

- 日付: 2026-12-23（main `e501787` の上の spec 初期化 `29e8b96`・Linux）
- 入力: `requirements.md`（要件 1〜12・未決 1〜8）、`brief.md`、steering の `product.md`・`tech.md`・`structure.md`、`crates/ukadoc-survey` のソースとテスト、`doc/ukadoc-coverage/`
- やり方: コードを読んだうえで、**リポジトリの外の写しで試作を動かした**。スナップショット 0.12.9 で写しを作り直し、1,749 行の移し替え・畳み込み・文書の付け替え・数え直しを通し、`check` と `cargo test -p ukadoc-survey` を回した。リポジトリで変えたのはこの文書だけである。
- 要件は未承認である。分析の結果で要件を直す箇所は 8 章に挙げた。

## 1. 分析の要約

- **道具の直しは小さい**。試作で変えたのは 3 ファイル・約 57 行（`model.rs` のページ名の取り方・`assignment.rs` の 1 ページ追加・`evidence/resolve.rs` の旧 URL の読み替え）で、0.12.9 を読めた。`diff` は 3 種とも 0 件を返した。
- **移し替えの後、`check` は所見 0 件になった**。証拠のある旧い 647 行は、1 行も失わずに新しい 618 行へ移り、証拠のファイルの集合も全部一致した。残った失敗は件数の固定値と旧 id の見本だけで、新しく落ちたテストは 17 本である（ほかの 6 本は前から Linux で落ちる）。
- **仕事の大半は、増えた 325 件の判定と、検査が見張る数の数え直しである**。325 件の本文は合計約 23.5 万字ある。順位が動いた束は、増えた行のテーマを空にした試作では 1 つだけだった。
- **「写しと id の付け替え」と「増えた項目の判定」は、ブランチの中のコミットとしては分けられる**。325 件を仮に `not-applicable` で入れた状態でも `check` は 0 件だった。`requirements.md` の「分けられない」は、`unclassified` を使う場合にだけ正しい。
- 規模は L、タスク数の見立ては 14〜17 である。1 本のまま進める案と 2 本に切る案の両方が成り立つ（6 章）。

## 2. 今の姿（要件ごとの資産の地図）

印の意味: **Missing**＝無いので作る、**Constraint**＝今の作りが縛る、**Unknown**＝まだ測っていない。

| 要件 | 今ある資産 | 差 |
|---|---|---|
| 1.1〜1.2 版を選んで測る | `npm`・`AREKA_UKADOC_SNAPSHOT`（`io/snapshot.rs`） | 差なし。0.10.3 は今も `,` で読めないが、使わない |
| 1.3 ページ名 | `EntryId::page()`（`model.rs`）が id の 2 欄目を返す | **Missing**。3.1 に案 |
| 1.4 `spec_saori_ex` | `assignment.rs` の `SHIORI_PAGES` | **Missing**（1 行）。**Constraint**: 割り当て・写し・台帳の `pages` のページ集合が一致することを `non_vacuity.rs` が求めるので、写しと同じコミットでしか足せない |
| 1.5 形の失敗 | `catalog/build.rs` が 4 つとも持つ | 差なし |
| 1.6 OS で同じ写し | 書き出しは `write_lf`・並びは `BTreeMap` | Linux では作れた。**Unknown**: Windows とのバイト比較 |
| 2.1〜2.4 写し | `catalog`・`diff` | 差なし（1.3 と 1.4 が済めば動く） |
| 3.1〜3.6 対応表 | 無い | **Missing**。3.2 に案 |
| 4.1〜4.6 移し替え | 塊の切り分け（`ledger/blocks.rs`）と `priority` だけの差し替え（`ledger/patch.rs`） | **Missing**。id の付け替えも並べ直しも無い |
| 5.1〜5.8 畳み込み | 無い | **Missing**。畳み込み先は 31 件、減る行は 59 行 |
| 6.1 増えた行を入れる | `ledger-init` が欠けた id を並びの正しい場所へ足す（試作で 57 行を確かめた） | **Constraint**: 既にある台帳の `[ledger].pages` は書き換えない。`spec_saori_ex` は手で足す |
| 6.2〜6.7・7 判定 | 手引き `README.md` の決まり | 人の読解。自動化できない |
| 8.1〜8.8 束・順位・数 | `priority-apply` は台帳の `priority` だけを書く | **Missing**: `[tally]`・`machine`・`hand`・`[[rank]]`・`[stage]`・`[[barrier]]`・`[[after]]`・`[priority_blank]`・`owner_count` を書き直す道具は無い |
| 9.1〜9.5 文書 | 3 文書は `documents_checks.rs` が見張る | **Constraint**: 裸の id を探す `is_id_char`（`documents/parse.rs`）が `/` を知らず、新 id を `ukadoc:descript` で切る。テスト 1 本が実際に落ちた |
| 10.1〜10.6 旧 URL の読み替え | `resolve`（`evidence/resolve.rs`）は URL の完全一致 | **Missing**。3.2 と 4 章に案 |
| 11 申し送り | `brief.md` | 要件 11 が名前を挙げた項目は、すべて 0.12.9 の増えた項目にある（`ghost-uuid` の 13 件・`system.*` の 10 件も数が合う） |
| 12.1〜12.4 報告と検査 | `report`・`report-summary`・`check` | 固定値の書き換えだけ（3.4） |

## 3. 試作で分かったこと

### 3.1 新 id からページ名を取れる

新 id の先頭の 2 区切りは、2,015 件すべてでページを 1 つに決める。2 区切りを `_` でつなぎ、`-` を `_` に替えると、39 ページのうち 37 ページがそのままページ名になる。例外は `memo/memo`（`memo`）と `memo/shiori-event`（`memo_shiorievent`）の 2 つである。

`id.page()` は写しを持たない場所からも呼ばれている。

- `report/tally.rs`: `report` は台帳だけを読む決まりで、写しを受け取らない。
- `check/structure.rs`: 台帳の id と担当ページを照らす。
- `tests/consistency/briefing_arms.rs`・`examples.rs`

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| P1 | id の先頭 2 区切りから求める（例外 2 つは表に書く） | 変更が `page()` の中だけで済む。`report` の入力も変わらない | id の綴りの約束に頼る。ukadoc が 3 度目に id を変えると直しが要る |
| P2 | URL のファイル名から求め、写しの `page` 欄を引く | ukadoc の公開しているページ名をそのまま使える | 台帳しか持たない `tally` と `examples.rs` に写しを渡す変更が要る |
| P3 | P1 で求め、写しを組むときに URL のファイル名と一致することを確かめる | 綴りが変わったときに黙って間違えず、項目を示して失敗する | 検査が 1 つ増える |

試作は P1 で通した。要件 1.3 と 1.5 の両方に合うのは P3 である。旧い形の id（4 欄）も読めるまま残すと、旧い形の見本を使う既存の単体テスト 27 ファイルを書き換えずに済む。旧 id が台帳や文書に残っていれば、写しに無いので `LedgerIdNotInCatalog` と 3 文書の検査が捕まえる。

### 3.2 対応表

- **旧 URL は旧 id から計算できる**。1,749 件すべてで `…/manual/<ページ>.html#<アンカー>:<連番>` と一致した。対応表に URL を書かなくてよい。
- 語彙表の先頭に置くページ URL（6 か所）も、ページ名が新旧で同じなので、表が無くても読み替えられる。
- 1,690 行は旧い写しと新しい写しから機械で作れる。人が決めるのは 59 行（1 対 1 の 15 行と、組み直されたページの 44 行）である。
- 大きさは、旧 id と新 id だけなら 1,749 行・約 220 KB、URL も書くと約 420 KB になる。

| 論点 | 案 |
|---|---|
| 置き場 | M1: `doc/ukadoc-coverage/id-map.toml`（写し・台帳と並ぶので見つけやすく、`io/paths.rs` に 1 行足せば読める）／M2: `crates/ukadoc-survey` の中のデータ（読み手は道具だけだと分かるが、文書を読む人の目に入らない） |
| 形 | `[map]` の下に `"旧 id" = "新 id"`、人が決めた 59 行は `[hand]` に分ける。要件 3.4 の「人が決めた行だと分かる」を、行ごとの印を付けずに満たせる |
| 書き手 | 機械で決まる行は一度だけの道具が書き、`[hand]` は人が書く。その後は動かさない |
| 検査 | 旧 id が 1,749 件であること・新 id が写しにあること・旧 id が写しに無いこと。所見の種類を `check` に足すか、`tests/consistency/` のテストだけにするかを選ぶ |

写しをもう一度取り直したときは、対応表の右側も付け替える必要がある。要件 3.6 の検査がこの漏れを捕まえる。

### 3.3 移し替えと畳み込み

試作の決まりは `requirements.md` の要件 4・5 に合わせた。

| 測ったこと | 値 |
|---|---:|
| 移し替えた後の旧い行の数（1,749 → ） | 1,690 |
| 増えた行 | 325 |
| 畳み込み先（`descript_ghost` と `descript_shell` の同じ見出し 22・ほか 9） | 31 |
| そのうち状態が混ざるもの（名前の 4 組・`spec_shiori3` の `request` と `response`） | 6 |
| 束が 2 つに分かれるもの（`sakura.name2`・`request`・`response`） | 3 |
| 別のドメインの台帳へ移る行 | 0 |
| `implemented` の行（480 → ） | 446 |

`implemented` が 34 行減るのは、判定が悪くなったからではない。同じ状態どうしの畳み込みで 16 行、状態の混ざる畳み込みで 18 行が 1 行にまとまるためである。完了の記録（要件 12.8）にこの内訳を書けば、読み手が誤解しない。

`requirements.md` に無かったことが 2 つ見つかった。

1. **畳み込みに関わらない行でも `links` が重複する**。`currentghost.scope(ID).name`・`.x`・`.y` の 3 行は、ゴースト側とシェル側の両方を指していたので、付け替えると同じ関連が 3 件ずつ重なる。台帳の読み手（`ledger/read.rs`）は重複を拒むので、9 件を消さないと台帳を読めない。
2. **`sakura.name2` の束は、要件 5.8 の決まりでは決まらない**。旧い 2 行は「名前の記憶」と「descript の転記」に 1 行ずつで、段階もどちらも A である。順位（3 位と 10 位）まで見れば決まる。

引数が増えた 5 行（要件 4.6）は、状態を変えなくてよい。4 行は `absent` である。`implemented` の `\![execute,install,url,…]` も、新しい本文で増えた種別（`ical`・`ssf`）は未対応だと今の備考がもう書いている。

### 3.4 落ちるテストと直し

試作の後に新しく落ちたテストは、単体テスト 3 本と整合テスト 14 本である。

| 原因 | テスト | 直し |
|---|---|---|
| ページ数の固定値（12・38） | `assignment_tests.rs` 2 本・`structure_tests.rs` 1 本 | 13・39 に替える |
| 件数の固定値 | `non_vacuity.rs` 4 本 | 2,015・39・カテゴリ別（下の表）・822/593/389/211 |
| 旧 id の見本 `OnFirstBoot:1` など | `checks.rs` 6 本・`examples.rs` 1 本 | `perturb.rs` の定数を新 id・新 URL に替える |
| 裸の id の切り方 | `documents_checks.rs` 1 本 | `is_id_char` に `/` を足す |
| 語彙表の目印を新しいページ URL と比べている | `values_md.rs` 2 本 | 読み替えた後のページで比べる。159 件が全部対応することは変わらない |

| カテゴリ | 今 | 新 |
|---|---:|---:|
| descript | 518 | 572 |
| dev_guide | 7 | 7 |
| file_structure | 8 | 8 |
| protocol | 237 | 299 |
| sakurascript | 342 | 389 |
| shiori_event | 637 | 740 |

`linkage.md` の引用 id の下限 1,550 は、増えた項目を束へ入れる前だけ下回る（1,499 件）。手引きが挙げる「版番号を持つ項目」は 406 件から 638 件へ、2 つ以上持つ項目は 23 件から 91 件へ、逆斜線を含む見出しは 316 件から 345 件へ変わる。

`resolve_tests.rs` は 831 行、`parse_tests.rs` は 966 行ある。1 ファイル 1,000 行の目安があるので、読み替えのテストは新しいファイルに分ける。

### 3.5 束と順位

増えた 325 件のうち、id の綴りで説明の節に見える 138 件を `not-applicable`、残りの 187 件を `absent` とし、同じページで綴りの近い項目の束へ機械的に入れて試した。

- 順位が動いた束は「descript の転記」（A の 10 位 → 15 位）だけである。`sakura.name2` が「名前の記憶」へ移り、テーマの「掛け合い」が消えたためである。
- 引用中の機械の束 47 件のうち、`links` 全体から作る束と照合できた 42 件では、9 件で代表の id が入れ替わった（`requirements.md` の試算と同じ）。`linkage.md` では 12 の名前付き束の `machine` 欄が変わった。
- `themes` が変わった束は 1 つ、`domains` が変わった束は 0、「該当なし」の決まりに反した束は 0 である。

この試作では増えた行の `values` を空にした。**実際の判定でテーマを書くと、テーマ数が増えて順位がさらに動く**。動く数は判定が済むまで決まらない（Unknown）。

### 3.6 文書の付け替え

`ukadoc:` で始まる旧 id と旧 URL は、機械の置換でほぼ全部付け替わった。手で直す所は次のとおり。

| 場所 | 内容 |
|---|---|
| `briefing-property.md` 54 行・`briefing-shiori.md` 16 行・台帳 7 行 | `ghostlist.index_28ID_29.…:1` のように、頭の `ukadoc:` を省いた旧い綴り（行数には、記号の説明の文も少し混ざる） |
| 6 種・9 か所 | `ukadoc:list_shiori_event:<名前>:1` などの書き方の型と、`...` で略した id |
| `README.md` の「id は符号化済み」の節 | `_28` は `(`、という説明が新 id では成り立たない。節ごと書き直す |
| `briefing-assets.md` の表 5 行 | 畳み込みで同じ id の行が 2 行並ぶ |
| `linkage.md` 59 行・`roadmap-draft.md` 39 行・`briefing-shiori.md` 18 行・`briefing-assets.md` 9 行・`briefing.md` 8 行 | 畳み込み先の id を引く行。旧い複数の項目を別々に語る文が、同じ id を 2 度引く形になっていないかを読んで確かめる |
| `roadmap-draft.md` の予約群 | `DirectSSTP` の行も「カタログでこの綴りを引いて 0 件」と書く。新しい写しには `spec/sstp/direct` がある。要件 8.8 は SAORI しか挙げていない |
| `briefing-shiori.md` の「群の索引」と `shiori.toml` 冒頭の写し | 「677 項目は 18 の群で尽くされる」が事実でなくなる。検査は見ていない |

### 3.7 コミットの順

`check` と整合テストは写し・台帳・3 文書・報告を同時に照らすので、入れ替えは 1 コミットにまとめるしかない。その前後は分けられる。試作で通ったかどうかも書く。

1. 道具が新旧両方の id を読めるようにする（写しは旧いまま）。この変更（`page()` と `is_id_char`）だけを今の `main` の写しに当てて走らせ、失敗が前から落ちる 6 本だけだと確かめた。
2. 旧 URL の読み替えと単体テスト（対応表のデータはまだ置かない）。この単独のコミットは走らせていない。要件 3.6 の検査は 3 と同時に入れる（対応表の新 id が、旧い写しには無いため）。
3. **入れ替え**: 写し・対応表・割り当て・台帳・文書・報告・固定値。増えた 325 件は、備考に決まった目印（例: `未判定`）を書いた仮の `not-applicable` で入れる。`check` は 0 件、落ちたテストは 3.4 の表に挙げたもの（全部がこのコミットで直す固定値と見本）と、前から Linux で落ちる 6 本だけだった。
4. 判定をドメインごとに入れる。行を `absent` などにするたびに束と数を直すので、3.8 の数え直しを毎回通す。
5. 申し送り・`README.md`・目印が 0 件であることの確認・Windows での全部のテスト。

4 を判定ごとにコミットせず、判定の下書きだけをページごとに作り、最後に 1 度で入れる方法もある。数え直しは 1 回で済むが、途中の状態を検査で確かめられない。

### 3.8 1 度だけの作業の置き場

移し替え（畳み込みを含む）と数え直しは、試作では Python で合わせて約 280 行になった。

| 案 | 良い点 | 悪い点 |
|---|---|---|
| T1: リポジトリに入れない使い捨てのスクリプト | 道具が増えない | 後から同じ結果を作れない。検査で確かめた結果だけが残る |
| T2: `ukadoc-survey` の副手続きにする | 既存の読み手と書き手を使い、テストも書ける | 1 度しか使わない移し替えの仕組みが残る。`SUBCOMMANDS` は 9 つに固定で、使い方の文とテストも増える |
| T3: 移し替えは T1、数え直しだけ T2 | 数え直しは、台帳の行を動かす spec が今も毎回手でしている作業なので、後でも使う | 範囲が少し広がる。3 文書を書き換える仕組みを初めて持つ |

どの案でも、要件 4.5 の突き合わせ（移す前後の比較）は、移し替えとは別のスクリプトにしないと、同じ間違いを両方がする。

## 4. 進め方の案

### 案 A: 対応表を置き、道具が旧 URL を読み替える（既存の部品を広げる）

- 変える所: `model.rs`・`assignment.rs`・`evidence/resolve.rs`・`documents/parse.rs`・`io/paths.rs`・`cli/inspect.rs`・`tests/consistency/mod.rs`。新しいファイルは対応表と、それを読む部品（150 行ほどとテスト）。
- `resolve` は単体テストだけで 33 回呼ばれている。引数を足すより、読み替えを受け取る入口を別に作り、今の `resolve` を「読み替え無し」で残すと、既存のテストを変えずに済む。
- ✅ ほかの spec のソースと衝突しない。進行中のブランチが旧 URL のコメントを足しても検査が通る。
- ❌ 旧 URL と対応表が、書き換えるまで残る。

### 案 B: ソースの旧 URL を全部書き換える

- 試作では機械の置換で 60 ファイル・579 行が替わり、**対応表を空にしても** `check` は 0 件・証拠 618 件だった。労力は小さい。
- 印 `ukadoc:` の付かない言及のうち 8 種は置換できず、手で直す（`script_restriction.rs` の `filewatch` 系など）。
- 替わる行のうち 184 行は、替えた後に 100 文字を超える。
- ✅ `resolve.rs` を変えない。常設の対応表も要らない。
- ❌ 15 クレートに触る。旧 URL のコメントを足す進行中の spec は、後から着地すると `SourceUrlNotInCatalog` で落ち、手で直すことになる。`requirements.md` の要件 12.6（ソースで変えるのはコメントだけ）には反しない。

### 案 C: 案 A で着地し、静かな時期に案 B の置換を流す

- 案 A の対応表をそのまま置換の入力に使える。置換が済んだら、読み替えと対応表を消せる。
- ✅ 衝突を避けたまま、最後に古い綴りを消せる。
- ❌ 後続の spec が 1 つ要る（`ukadoc-source-url-rekey`・2〜4 タスクの見立て）。

`requirements.md` の仮定 1 は案 A か案 C に当たる。衝突の少なさを取るなら案 C、仕組みを残さないことを取るなら案 B が向く。

## 5. 規模と危険

- **規模: L（1〜2 週）**。道具の直しは S だが、325 件の本文を読んでソースと照らす判定が M〜L の分量になる。
- **危険: 中**。機械で確かめられる所は試作で通った。確かめられないのは、判定の正しさ・`briefing-*.md` の文・Windows での結果である。
- 台帳は 4 本ともほぼ全行が動く。試作の差分は 20 ファイル・約 2.8 万行の追加と 2.5 万行の削除だった。レビューは差分を読む形ではできず、突き合わせの結果で見ることになる。

タスク数の見立て（14〜17）:

| まとまり | 数 |
|---|---:|
| id とページ名・`is_id_char`・単体テスト | 1 |
| 対応表の部品と旧 URL の読み替え・単体テスト | 2 |
| 対応表のデータ（人が決める 59 行を含む） | 1 |
| 移し替え・畳み込み・突き合わせ | 2 |
| 文書の付け替え・数え直し・固定値・入れ替えのコミット | 2 |
| 増えた項目の判定（shiori のイベント・外部イベント・`spec_saori_ex` ほかの規格・さくらスクリプト・descript・プロパティ） | 4〜6 |
| 束の割り当て・順位・申し送り | 1〜2 |
| `README.md`・報告・Windows での確認 | 1 |

判定は台帳のファイルが違うドメインどうしなら並べて進められる。束と数の書き換えは 3 文書に集まるので、並べられない。

## 6. 分割するか

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| S1 | 1 本のまま | `main` の台帳に仮の判定が載らない | 台帳を触る spec を止める期間が、判定が終わるまで続く |
| S2 | 「道具・写し・移し替え（8〜9 タスク）」と「増えた項目の判定（6〜8 タスク）」に切る | 台帳の全行が動く時期が短くなる。待っている spec（`ghost-uuid` など）が、自分の行をすぐ直せる | 間の期間、`main` の報告に仮の `not-applicable` が 325 件載る。`requirements.md` の要件 6.1・7・8 を後の spec へ移すことになる |

S2 で「判定が済んだ」と「仮」を区別するには、備考の目印を検査で数えるか、報告に注を付ける必要がある。「説明だけの項目」にも同じ `not-applicable` を使うので、目印が無いと見分けられない。

## 7. 設計で決めること

1. ページ名の求め方（P1・P2・P3）。旧い形の id を `EntryId::parse` で受け付け続けるか。
2. 対応表の置き場（M1・M2）・形・検査の置き場所（`check` の所見を増やすか、テストだけか）。
3. 旧 URL の扱い（案 A・B・C）と、`resolve` の入口の形。
4. 移し替えと数え直しの道具の置き場（T1・T2・T3）。
5. コミットの順（3.7）。仮の `not-applicable` を途中の状態として使うか。
6. 分割するか（S1・S2）。
7. `[ledger].pages` へ `spec_saori_ex` を足す方法（手で足すか、`ledger-init` に任せるか）。
8. `shiori.toml` の冒頭の「群の索引」を、直すか・消すか・`coverage-roadmap-refresh` へ渡すか。
9. 組み直されたページの 44 行の行き先。`spec_update_file` の 9 行は、新しい 6 項目のどれに当てるかが見出しだけでは決まらない（試作の割り当ては仮のもの）。

### 設計の段で調べること（Research Needed）

- Windows で同じスナップショットから作った写しが、Linux の写しと 1 バイトも違わないこと（要件 1.6）。
- `values` を書いた後に順位が動く束の数。
- 実装の時点の最新版が 0.12.9 より新しいときの差（要件 1.2）。

## 8. 要件で直すとよい所

| 要件 | 指摘 | 直しの案 |
|---|---|---|
| 「検査が求めること」の前置き・未決 8 | 「写しと id だけを先に替え、判定は後で、とは分けられない」は、仮の `not-applicable` を使えば成り立たない（3.7 の 3 で確かめた） | 「`unclassified` のままでは分けられない」に直し、未決 8 の別の案に S2 を足す |
| 4.1・4.2 | 畳み込みに関わらない行でも `links` が重複し、台帳が読めなくなる（3 行・9 件）。5.7 の重複の決まりは畳み込んだ行だけが相手 | 4.2 に「付け替えで重複した関連は 1 つにする」を足す |
| 5.8 | `sakura.name2` は行数も段階も同じで、束が決まらない | 「段階も同じなら、段階の中の順位が上の束」を足す |
| 8.8 | `roadmap-draft.md` の予約群の `DirectSSTP` も「カタログに 0 件」と書いている | 対象に足す |
| 9.1 | 「旧 id を含まない」の判定の仕方が無い。頭の `ukadoc:` を省いた綴りが 70 行ほどある | 省いた綴りも相手にするかを書く。検査で確かめるなら、対応表の旧 id を探す形にできる |
| 9.1 と 9.2 | 畳み込みで同じ id の行が 2 行並ぶ表（`briefing-assets.md` の 5 行）は、9.2 の「ほかの文を書き換えない」に従うと残る | 重なった行をまとめてよいかを書く |
| 測った事実「新 id からは、今の読み方ではページ名を取れない」 | 正しいが、読み方を変えれば id だけで取れる（3.1） | 注を足す |

## 9. 動かしたものと、読んだだけのもの

**動かした**（写しの上・Linux）: `catalog`・`diff`（0.10.3・0.12.6・0.12.9）・`ledger-init`・`priority-apply`・`report`・`report-summary`・`check`・`cargo test -p ukadoc-survey`。増えた項目を全部 `not-applicable` にした形と、187 件を `absent` にして束へ入れた形の 2 通り。変更前の `check` とテスト（前から落ちる 6 本を確認）。案 A と、対応表を空にした案 B。

**読んだだけ・まだ確かめていない**: Windows での結果。増えた項目の本文と判定（綴りで分けた 138 件と 187 件は仮の数）。新しい行に `values` を書いたときの順位。3.7 の 2 のコミット単独での結果。進行中の spec のどれがソースの旧 URL に触るか。

## 10. 中身の変わった項目を機械で絞る（追記）

ページと見出しで 1 対 1 に決まる 1,690 件の本文を、0.2.7 と 0.12.9 で比べた。比べる前に、先頭の `[ページ > カテゴリ]`・「対応」「既定値」の行・版番号・空白・記号を除いた。

| 違い | 件数 |
|---|---:|
| 同じ | 1,088 |
| 新しい本文で減った文字だけがある（既定値の値が別の行へ移ったものが多い） | 296 |
| 書き足し・書き換えが 1〜9 文字 | 14 |
| 書き足し・書き換えが 10 文字以上 | 292 |

292 件のうち 123 件は、`descript_shell` の「ゴースト側の descript.txt にも書ける。シェル側が優先」という説明が付いたもの、または `descript_ghost` から移ったものである。残りの 169 件は、抜き出して見た範囲では、別名の UUID での指定・Reference の追加・非推奨の印など、意味の変わったものが混じる。意味が変わったかどうかは全件を読んではいない。

## 11. 要件の話し合いに回す指摘と、8 章の反映

8 章の指摘は、すべて `requirements.md` に反映した。7 章の 3（旧 URL の扱い）と 6（分割）は要件で決まるので、要件の話し合いの議題にする。残りは設計で決める。

## 12. 要件の話し合いの結果（2026-12-23）

7 章の 3 は案 B（ソースを全部書き換える）、6 は S1（1 本のまま）に決まった。このため `resolve` の読み替え・対応表の常設の検査・後続の spec は作らない。対応表は道具が読まない記録として本 spec のフォルダに置く（3.2 の M1・M2 はどちらも採らない）。7 章のほかの項目は設計で決める。

## 13. 設計の段で見つかったこと（2026-12-23）

設計の審査の途中で、要件どうしの食い違いが 1 つ見つかった。`design.md` は書いていない。13.1 を要件で決めてから設計に戻る。13.2 以降は、そのまま設計に使える材料である。

### 13.1 要件 10.1 と 12.6 は両立しない

> **解決済み（2026-12-23・`e3b4303`）**: 要件 10.1 は `get_property.rs` の説明文 1 行を除き、12.6 はコメント・出典を示すだけの文字列・それらを確かめるテストの変更を認めた。以下は見つけた時点の記録。

要件 10.1 は「`crates/ukadoc-survey` を除くソースは旧 URL を 1 つも含まない」、要件 12.6 は「製品の動きを変えず、ソースで変えるのはコメントだけ」と求める。ソースの旧 URL のうち 8 行は、コメントではなく文字列である。

| 場所 | 中身 | 書き換えたとき |
|---|---|---|
| `crates/areka-mcp/src/tools/get_property.rs` の `DEFINITION`（1 行） | MCP の `tools/list` が返す説明文。SSP 2.9.42 の定義（`doc/ssp-mcp/tools-list-ssp-2.9.42.json`）の逐語の写し | **製品の応答が変わり、テストが落ちる** |
| `crates/areka-runtime/src/script_restriction.rs` の `source` 欄（5 行） | 判定の表に添えた出典。crate の中で値を読むのはテストだけ | 動きは変わらない。コメントではない |
| `script_restriction_tests.rs`・`crates/areka-sylphya/src/vocab/dotted_set_ledger_tests.rs`（1 行ずつ） | 旧 URL の頭と照らすテスト | 上の行や `dotted.rs` のコメントと一緒に替えないと落ちる |

1 行目は写しの上で確かめた。機械の置換を当てると `tools::tools_tests::definitions_are_verbatim_copies_of_saved_list` が落ち、`get_property.rs` だけを元に戻すと通る（Linux では `port_tests.rs` が Windows の API を使っていて組み立てられないので、写しではこのファイルを空にした）。照らす相手の JSON は実測の記録なので、要件 10.6 の除外に当たり、書き換えられない。4 章の案 B の「要件 12.6 には反しない」は、この行を見落としていた。

直しの案:

- 10.1 の除く所に「ほかの製品の出力を逐語で写した文字列（`areka-mcp` の `get_property` の説明文 1 行）」を足す。
- 12.6 の「コメントだけ」を「コメントと、出典の URL だけを書いた文字列と、それを照らすテストだけ」に直す。

### 13.2 人が決める 59 行の行き先（本文を読んで確定）

試作の仮の割り当てから 1 行を直した。`spec_update_file` の「行種別」（`charset,`・`file,` の行頭の説明）は `updates.txt` の節にあるので、`updates2dau` ではなく `updatestxt` に当てる。

組み直された 44 行（新 id は頭の `ukadoc:spec/` を省く）:

| 旧い見出し | 新 id |
|---|---|
| `spec_shiori3` の要求側 11: メソッド・Charset（:1）・Sender（:1）・SenderType・SecurityLevel（:1）・SecurityOrigin・Status・ID・BaseID・Reference*・X-SSTP-PassThru-（2.5.05） | `shiori3/request` |
| `spec_shiori3` の応答側 15: ステータスコード・Charset（:2）・Sender（:2）・Value・ValueNotify・SecurityLevel [SSP拡張]・Marker・ErrorLevel・ErrorDescription・BalloonOffset・Reference0・Reference1～・Age・MarkerSend・X-SSTP-PassThru-（2.5.03） | `shiori3/response` |
| `spec_fmo_mutex` の 6: FMO の名前と文字コード・FMO のサイズ・データ本体・データ終端・32 バイトの識別 ID・キー名・値 | `fmo-mutex/fmo` |
| `spec_web` の 3: `type=event`・`type=install`・`type=homeurl` | `web/x-ukagaka-link` |
| `spec_update_file`: 文字コード・行フォーマット | `update-file/updates2dau` |
| `spec_update_file`: 行種別 | `update-file/updatestxt` |
| `spec_update_file`: 必須フィールド・拡張フィールド | `update-file/fields` |
| `spec_update_file`: URL エンコード・セキュリティチェック | `update-file/path-handling` |
| `spec_update_file`: ファイル走査・`ghost\master` へのコピー | `update-file/generation` |

ほかの 15 行:

| 旧 id（`ukadoc:` を省く） | 新 id（`ukadoc:` を省く） |
|---|---|
| `descript_shell_surfaces:bind:1`（インターバル） | `descript/shell-surfaces/surface-brace/h-animationinterval/bind` |
| `descript_shell_surfaces:bind:2`（描画メソッド） | `descript/shell-surfaces/surface-brace/h-drowmethod/bind` |
| `list_propertysystem:name:1`・`path:1`（汎用） | `list/propertysystem/property-system/general-property/name`・`path` |
| `list_propertysystem:name:2`・`path:2`（サウンド） | `list/propertysystem/property-system/sound-property/sound.name`・`sound.path` |
| `dev_bind`・`manual_update` | `dev/bind`・`manual/update` |
| `list_sakura_script` の `\![set,tasktrayicon,…]` | `list/sakura-script/event/bang-set-tasktrayicon-.ico-duration-eq-runcount-eq` |
| 同 `\![execute,dumpsurface,…]` | `list/sakura-script/misc/bang-execute-dumpsurface-ID-prefix-ID-ID` |
| 同 `\![execute,install,url,…]` | `list/sakura-script/misc/bang-execute-install-url-URL` |
| 同 `\![execute,createnar]` | `list/sakura-script/misc/bang-execute-createnar` |
| 同 `\![execute,createupdatedata]` | `list/sakura-script/misc/bang-execute-createupdatedata` |
| `spec_sstp:request:1`・`response:1` | `spec/sstp/req_res`（2 行が 1 行に畳まれる） |

### 13.3 直った数

| 測ったもの | 前 | 今 |
|---|---:|---:|
| 移し替えた後の旧い行 | 1,690 | 1,691 |
| 増えた項目 | 325 | 324 |
| 畳み込みで減る行 | 59 | 58 |
| 畳み込み先 | 31 | 31 |

`requirements.md` の「測った事実」の 1,690・325 と、`spec_sstp` の 2 件を畳み込みに数えていない所が、この数と合わない。人が決める 59 行のうち 1 対 1 は 14 行である。

直した表で、写しの作り直しから報告までを案 B で通した（増えた項目は、綴りで分けた仮の `absent` 186・`not-applicable` 138）。`check` は食い違い 0 件・証拠 618 件、`diff` は 4 種とも 0 件、台帳は 822・593・389・211 行だった。

増えた 324 件のページごとの件数と本文の文字数（合計 234,446 字）:

| ページ | 件数 | 字数 | ページ | 件数 | 字数 |
|---|---:|---:|---|---:|---:|
| `spec_saori_ex` | 57 | 54,052 | `descript_install` | 7 | 5,102 |
| `list_shiori_event` | 55 | 31,981 | `list_shiori_resource` | 4 | 924 |
| `list_sakura_script` | 47 | 65,160 | `spec_fmo_mutex` | 3 | 2,429 |
| `list_shiori_event_ex` | 43 | 7,923 | `spec_shiori3` | 2 | 138 |
| `descript_shell_surfaces` | 23 | 19,484 | `spec_web` | 2 | 143 |
| `list_propertysystem` | 23 | 12,157 | `descript_headline` | 2 | 360 |
| `descript_shell` | 21 | 9,047 | `descript_plugin` | 2 | 326 |
| `descript_balloon` | 13 | 4,199 | `descript_shell_surfacetable` | 1 | 390 |
| `spec_sstp` | 10 | 15,915 | `list_plugin_event` | 1 | 246 |
| `descript_ghost` | 7 | 4,163 | `spec_update_file` | 1 | 307 |

### 13.4 機械で置換できない旧 URL（8 種・8 行）

どれも行き先は 0.12.9 にある。新 URL の頭は `https://ukatech.shillest.net/ukadoc-spec/`。

| 場所 | 今の綴りの末尾 | 新 URL の末尾 |
|---|---|---|
| `script_restriction.rs` | `#_!_execute%2Cfilewatch…` | `list_sakura_script.html#bang-execute-filewatch` |
| 同 | `#_!_execute%2Cschedule-add…` | `list_sakura_script.html#bang-execute-schedule-add` |
| 同 | `#_!_execute%2Cschedule-delete…` | `list_sakura_script.html#bang-execute-schedule-delete-UID` |
| 同 | `#_!_enter%2Cnouserbreakmode_` | `list_sakura_script.html#bang-enter-nouserbreakmode` |
| 同 | `#_m_umsg%2Cwparam%2Clparam_` | `list_sakura_script.html#m-umsg-wparam-lparam` |
| `script_restriction_tests.rs` | `list_sakura_script.html#`（頭の照合） | `list_sakura_script.html#` |
| `dotted_set_ledger_tests.rs` | `list_propertysystem.html#`（頭の照合） | `list_propertysystem.html#` |
| `crates/areka/src/menu/captions.rs`（コメント） | `list_shiori_resource.html#updatebuttoncaption`（連番なし） | `list_shiori_resource.html#updatebuttoncaption` |

`doc/compat-architecture.md` にも、連番の無い綴り（`descript_shell_surfaces.html#base`・`#asis`・`#always`）がある。`list_shiori_event.html` などのページだけの URL は、ページ名が同じなので機械で替わる。

### 13.5 案 P3（id のページと URL のファイル名を照らす）の影響

`catalog/build.rs` に 9 行足して 0.12.9 を読めた。ただし `build_tests.rs` の見本は URL を `…/manual/{id}.html` と組んでいて、照合を足すと 15 本が落ちる。P3 を選ぶなら、見本の URL をページ名から組むように直す。

### 13.6 見本と文書で気付いたこと

`linkage.md` の「ページ単位の id が機能の繋がりでないこと」の ⑴ は「id を `:` で切ると 4 節」と綴りの形で説明していて、新 id では成り立たない。要件 9.2 は id のほかの文の書き換えを認めないので、日付付きの注を 1 行足すかどうかを設計で決める。

## 14. 設計の記録（2026-12-23）

- **調べ方**: 既存の道具の拡張なので、軽い調査（`design-discovery-light`）で足りた。手引きは `kiro-spec-design` の規則と `japanese-writing`。`main` `e501787` のコードを読み、リポジトリの外の写しで試作を広げた。
- **7 章の残りの決め**: ページ名は P3（D1）、旧い形の id は受け付け続ける（D2）、対応表は spec のフォルダの TSV（D3）、スクリプトは spec のフォルダに残す（T1 と T2 の間・D4）、途中は仮の `not-applicable`（D5）、`pages` は移し替えのスクリプトが足す（D6）、群の索引は 1 行を足して数え直しを渡す（D7）、44 行と 15 行は 13.2 のとおり。番号は `design.md` の「設計の判断」。

### 14.1 まとめ方・作るか使うか・減らしたもの
- **まとめ方**: 移し替え・判定の反映・数え直しは、どれも「決まった入力から作業ツリーを作り直す」仕事である。そろえておくと、`main` が進んだときの取り込みも同じ手順で済む。
- **使うもの**: `catalog`・`diff`・`evidence`・`priority-apply`・`report`・`report-summary`・`check` と整合テスト。新しく書くのは、道具に無い移し替え・数え直し・突き合わせだけ。
- **減らしたもの**: 旧 URL の読み替え、対応表を読む部品、`check` の新しい所見、`ukadoc-survey` の新しい副手続き。どれも 1 度しか使わない。

### 14.2 試作で新しく確かめたこと（Linux）

| 確かめたこと | 結果 |
|---|---|
| C1 だけを旧い写しに当てる（`page()`・照合・`is_id_char`・見本の URL の直し） | `check` 0 件。落ちるテストは前からの 6 本だけ |
| C3（増えた 324 件を仮の `not-applicable`・固定値と見本を直した後） | `check` 0 件。前からの 6 本のほかに、引用 id の下限（1,550 に対して 1,500 件）の 1 本だけが落ちる |
| 増えた項目を仮の `absent` 186・`not-applicable` 138 にして束へ入れた形 | 落ちるのは前からの 6 本だけ（整合テスト 105 本は全部通る） |
| 移し替えと別に書いた突き合わせ | 違い 0 件。8 通りに壊すと全部捕まえた。束の比べ方の誤りを 1 つ、壊して見つけて直した |
| 証拠の前後の比較 | 647 項目 → 618 項目。失われたファイルも、余分に付いたファイルも 0 件 |
| `crates/ukadoc-survey` の外の機械の置換 | `areka-mcp` を除いて 59 ファイル・578 行。コメントでない行は 0。`cargo fmt --check` の指摘も 0 |
| 同じ場所に同じ新 URL が並ぶ所 | 16 行（`areka-placement` の `default_pos.rs` 12・`config.rs` 4） |
| 頭を省いた旧い綴り | `briefing-property.md` 約 125 行・`briefing-shiori.md` 約 7 行・`shiori.toml` 4 行（`Charset:2` など） |

照合を「畳まれる」の検査より前に置くと、その検査のテストが別の失敗になる。後ろに置く。

### 14.3 まだ確かめていないこと
- Windows での結果すべて（`design.md` の W1〜W4）。
- 増えた項目の本文に照らした判定と、テーマを書いた後の順位。仮の分け方は id の綴りだけで作った。
- `changed-items.tsv` を畳み込みの行まで広げたときの件数。
- `apply_judgement` と、単独項目が増えたときの数え直し（試作に無い）。

## 15. 設計の検証の反映（2026-12-23）

`design-validation.md` は条件つきの GO。重大 3 件と軽微 6 件を、すべて `design.md` に反映した。

- 作り直しで人の作業が消える: 人の直しを 3 つの入力に集め、入口を `rebuild.py` 1 つにした。
- 仮の行が `main` に入りうる: `verify --final` と、`【未判定】` を見張る常設のテストを足した。
- 連番を省いた旧い綴りを見落とす: `verify` の探す形と `rekey` の置換の相手を広げた。

## 16. 設計の話し合いの結果（2026-12-23）

開発者の指示に基づいて親セッションが 6 件とも推奨案で承認した。

1. ソースの旧 URL は全部書き換え、`areka-mcp` の `get_property` の説明文 1 行だけ残す（SSP の出力の逐語の写し）。
2. 群の索引の数え直しと、テンプレート辞書の語彙が増えた項目に当たるかの照らし直しは、`coverage-roadmap-refresh` へ渡す。同 spec の brief への書き足しは、本 spec の実装の終わりに行う（`design.md` の Handoff）。
3. `linkage.md` の id の形の説明文を新しい形に直す。
4. スクリプトと判定の下書きは spec のフォルダに残す。
5. Windows の PC に Python 3.11 以上があることを前提にする。版はまだ確かめていないので、実装の最初に確かめる。
6. `\![execute,schedule-add]`・`\![execute,schedule-delete]` の持ち主は空で載せる。担当を決めることは次の棚卸の議題になる。

## 17. Linux で作った写しのハッシュ（2026-12-23）

Windows の写しと 1 バイトも違わないこと（要件 1.6）を、Linux の機械が無くても確かめられるように残す。試作の道具で作った。`EntryId::page()` と担当ページの追加の後の道具なら、同じ値になるはずである。

| もの | SHA-256 |
|---|---|
| `ukagaka-doc-mcp-0.12.9.tgz`（`npm pack`） | `a3509ee7c3c43a32bf3950e5bd2664aed3a666d7813a2679ebeb81cbbb4d1d4f` |
| 0.12.9 から作った `catalog.toml`（599,753 バイト・改行は LF） | `753d69b56fb8c361742b47ee4e2de011489e4de1348cbebf29e0c31737d4ac9e` |
| `ukagaka-doc-mcp-0.2.7.tgz`（`npm pack`） | `b1488bd73c9495cc63d79deadf9a1e9cfafa5e86b66b2721394af9b614c9eb10` |

写しの冒頭のコメントか形式を変えたときは値が変わる。そのときは同じ道具で両方の OS の写しを作り直して比べる。
