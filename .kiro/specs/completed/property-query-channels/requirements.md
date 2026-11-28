# Requirements Document

> 本文の実物の確認は **2026-11-28・本ブランチ**（main `b05e652f`）のもの。コードは「何の定義か」（関数名・型名＋ファイルパス）で指し、行番号では指さない。
> 正典は ukadoc の `list_sakura_script`（`\![set,property,プロパティ名,値]`・`%property[プロパティ名]`）と `list_propertysystem`。2026-11-28 は ukadoc の検索の窓口が応答せず、旧 URL は移転先で 404 だったため、字面は ukadoc の英訳の写し（`https://ukagakadreamteam.github.io/ukadoc/manual/list_sakura_script.html`）で引き直した。正典の本文は「プロパティシステムに値を入れる」「指定したプロパティシステムの値を返す」だけで、値の引数が無いとき・名前が空のとき・展開の時点は書いていない。そこは同じ日に SSP の MCP で測った（末尾の「SSP の実測」）。同じ日の後で ukadoc の窓口が戻り、日本語の原文（`ukadoc:list/sakura-script/property-system-operation/bang-set-property`・`ukadoc:list/sakura-script/environment-variable/pct-property`）でも同じ字面であることを確かめた。
> 下書きで仮に置いた前提は、2026-11-28 の要件討議で全部決めた（末尾の「要件討議の決め」）。

## Project Description (Input)

- **誰が困っているか**: SSP 向けに書かれたゴーストの作者と、そのゴーストを areka で動かす利用者。ぱすた（pasta）の実行時は `act:set_property` で台本に `\![set,property,名前,値]` を書き出し、里々の作例には `%property[…]` がある。
- **今どうなっているか**: areka には照会の道のうち `\![get,property,…]` だけがある（`shell-scale-linkage` が作った）。`\![set,property,名前,値]` は受け手が無く、全部の受け手に届いて黙って捨てられる。`%property[名前]` は字句にならず、台詞に `%property[名前]` の綴りのまま出る。書いたつもりの値はどこにも残らず、台詞に差し込むつもりの値は出ない。
- **何を変えるか**: `\![set,property,名前,値]` の受け手を立て、名前で書く口（MCP の `set_property` と同じ口）で書く。`%property[名前]` を字句として読み、`\![get,property]` と同じ読みの値を台詞へ差し込む。受け取り手の表と網羅台帳を追随させる。値の中身（どの名前にどの値があるか）は値の側の spec が持ち、本 spec は道だけを敷く。詳細は `brief.md`（2026-11-28 棚卸㊺の再測定の節が最新）。

## Introduction

本 spec は、ゴーストの台本からプロパティシステムを読み書きする正典の道のうち、残っている 2 本を areka に通す。

| 道 | 正典の働き（網羅台帳の記録） | areka の今 | 本 spec の後 |
|---|---|---|---|
| `\![set,property,プロパティ名,値]` | プロパティへ値を書く。答えは返らない | 受け手が無く黙って捨てる（台帳 `absent`） | 書いてよい名前なら書き、書けない名前は書かずに記録を残す |
| `%property[プロパティ名]` | 指定したプロパティの値をその場に展開する（読み） | `%property` で字句が切れ、`[名前]` が本文に出る（台帳 `vocabulary-only`） | 名前の値を台詞へ差し込む。値が無ければ空の文字列 |

### 誰が困っているか

- **ぱすたのゴースト**: ぱすたの実行時（`act:set_property`）が台本に出す `\![set,property,名前,値]` が、areka では何も書かない。
- **`%property[…]` を使う里々などのゴースト**: 台詞に `%property[currentghost.name]` の綴りがそのまま出る。
- **適合の検体**: 7 体の検体の辞書と `.nar` には `\![set,property` も `%property[` も無い（2026-11-28 の grep。`\![get,property` は claudia・emily4・konnoyayame・窓際のぱすたさんにある）。emo2 の実走の試験は本 spec の道を使わない＝実走の試験を止めない。

### 今ある土台

- **名前で書く口**: sylphya の `Kvs::set(層, 名前, 値)`（`crates/areka-sylphya/src/kvs.rs`）。結果は「書けた・断った・書けなかった・控えた」の 4 つ（`WriteOutcome`）。書いてよいかは鍵の表（`crates/areka-sylphya/src/keytable.rs` の `rule_of`）が決め、正典の運行の値（SET 有効の 25 項目）・areka だけが書く値・正典の語彙で書けない名前は断る。表に当たらない自由な名前は書ける。ファイルへ書く名前は錠を待つあいだ最大 1 秒ほど返事を待つ。
- **名前で読む口**: `\![get,property]` の受け手（`crates/areka-ghost/src/prop_get_sink.rs`）が使う層を重ねた読み（`SylphyaReader::resolve_dotted_str`）。名前の半角英字の大小は区別しない（`property-name-case-fold`）。値が無ければ空の文字列。
- **同じウェーブの約束（`roadmap.md` C29 の ⑸）**: `mcp-set-property` と本 spec は、名前で書く道を同じ `Kvs::set`・同じ問い手（`ghost_asker`）・既定のゴーストの層にそろえる。約束 ⑸ の「`crates/areka-sylphya/` は直さず呼ぶだけ」は、要件討議（2026-11-28）で本 spec に限って改めた。鍵の表の判定のずれ（`crates/areka-sylphya/src/vocab/dotted.rs` の `SOUND_PROP_NAMES` の説明文が本 spec へ申し送った 2 点）を本 spec が直す（要件 2.10・2.11）。C29 の他の spec は sylphya のファイルに触らない。直した判定は MCP の `set_property` にもそのまま効く。

## Boundary Context

- **In scope**:
  - `\![set,property,プロパティ名,値]` の受け手と、書けた・断った・書けなかった・控えたの扱い。
  - `%property[プロパティ名]` の字句・値の差し込み・値が無いときの扱い。
  - 受け取り手の表（どの `\![名前,第 1 引数]` を誰が拾うか）への `\![set,property]` の登記。
  - sylphya の鍵の表の、名前で書く道の判定のずれの是正（正典のフルキーで突き合わせる・読み返せない名前を書く前に断る）。
  - 網羅台帳の本 spec の行（`\![set,property,…]`・`%property[…]`）の状態の更新と、持ち主がずれている 3 行の持ち主の付け替えと、`property.toml` のサウンドの 18 行の古い注記の直し。互換の文書（`doc/COMPAT_ARCHITECTURE.md` §8）の行。
- **Out of scope**:
  - 値の中身（`currentghost.*` は `currentghost-property-tree`・`currentghost-property-others`、`system.*` とカタログは `property-catalog-lists`、`seriko.zorder` は `zorder-property`）。
  - 運行の値（SET 有効の 25 項目）を書いたときに窓や音が変わること。鍵の表はそれらを断る＝届け先は値の側の spec が足す。本 spec の後もそれらは断られて記録が残るだけで、見た目は変わらない。
  - どの名前をどの住み場所に住ませるか・書いてよい名前の範囲を広げること（鍵の表の行は足さない・変えない。直すのは 2.10・2.11 の判定のずれだけ）。
  - `\![get,property,…]`（済み）・`\![embed,…]`（`sakura-embed-directive`）・`.ext.*` の逆方向のイベント（`property.get`／`property.set`）と非スクリプトの同期読み（どちらも `property-ipc-transport`）。
  - MCP の `set_property`（`mcp-set-property`）・SSTP の受け口・`\![get]`／`\![set]` の `property` 以外の第 1 引数。
- **Adjacent expectations**:
  - `mcp-set-property` と、同じ名前・同じ値・同じ層なら同じ結果（2.10・2.11 の直しの後も）（書けた・断った・書けなかった・控えた）になる。断る理由の区分も同じ。
  - `shiori4-api` は本 spec の着地の後に台本の入口を触る（`roadmap.md` の C31 の条件）。本 spec は `%` の値を台本を組む時点で決める今の流れ（`talk_snapshot` の写し）を保つ。

## Requirements

### Requirement 1: `\![set,property]` でプロパティへ書く

**Objective:** As a ゴーストの作者, I want 台本の `\![set,property,名前,値]` で名前の値を書けること, so that 書いた値を後の台本の `\![get,property]` や `%property[名前]` で読み返せる

#### Acceptance Criteria

1. When 台本の再生が `\![set,property,プロパティ名,値]` に達し、鍵の表がその名前を書いてよい名前と判じたとき, the areka shall その台本を実行したゴーストの値として、名前に値を書く。
2. When 台本の再生が `\![set,property,プロパティ名,値]` に達する前に台本が打ち切られたとき, the areka shall その名前に値を書かない。
3. When `\![set,property,プロパティ名,値]` の書き込みが「書けた」で終わったとき, the areka shall その後に始まる台本の `\![get,property,…]` と `%property[プロパティ名]` で、書いた値を返す。
4. The areka shall プロパティ名の半角英字の大小を区別せずに書く（`\![get,property]` の読みと同じ決まり）。値は書かれたとおりに保つ。
5. The areka shall `\![set,property]` の書き込みを、ゴーストの層へ、名前で書く口（`mcp-set-property` と同じ口・同じ問い手）を通して行う（SSP のプロパティはゴーストごと。`mcp-set-property` の層を省いたときの既定もゴーストの層）。名前がどの住み場所（メモリー・速い住み場所・ファイル）に住み、次の起動へ残るかは鍵の表の決めに従い、本 spec では決めない。
6. When 書き込みが「書けた」で終わったとき, the areka shall 名前と結果を `debug!` の記録に残す（値そのものは記録に載せない）。
7. When 値の引数が空である（`\![set,property,プロパティ名,]`）とき, the areka shall 空の文字列を値として書く（正典の例が「空で書いて元に戻す」に使う形。SSP の実測でも空の値が書かれる）。
8. The areka shall プロパティ名の括弧の中の `.`・`/`・`:` を区切りとして読まない（例 `currentghost.sound(bgm.wav).pause`。正典の要素名は「`\![sound,play,～]` などで指定したファイル名/パス/URLそのもの」）。書き・`\![get,property]`・`%property[…]` のどれでも同じ名前として読む。

### Requirement 2: 書けない名前と書けないとき

**Objective:** As a ゴーストの作者と開発者, I want 書けない名前や書けないときに、何も書かずに理由が記録に残ること, so that 黙って捨てられた書き込みを記録から見つけられる

#### Acceptance Criteria

1. If 鍵の表がプロパティ名を書けない名前と判じた（areka だけが書く値・正典の語彙で書けない名前。運行の値は 2.2）, then the areka shall どの住み場所の値も書き換えず、名前と断った理由の区分が分かる `warn!` の記録を 1 件だけ残す（sylphya が残す記録と重ねない。`mcp-set-property` と同じ）。
2. If プロパティ名が正典の運行の値（SET 有効の 25 項目）に当たる, then the areka shall 書かずに、届け先がまだ無いことが分かる区分の `warn!` の記録を 1 件だけ残す（窓・音・表示は変えない）。
3. If 読み取りだけの走り（`readonly-mode`）で書き込みが控えられた, then the areka shall 値を書かず、控えたことを `info!` の記録に残す。
4. If 書き込みが失敗した（ファイルが書けない・sylphya が止まっている）, then the areka shall 名前と失敗の理由を `error!` の記録に残す。
5. If `\![set,property]` にプロパティ名が無いか、名前が空か空白だけである, then the areka shall 何も書かずに `warn!` の記録に残す。
6. If `\![set,property,プロパティ名]` に値の引数が無い（名前の後にカンマも無い）, then the areka shall 何も書かずに `warn!` の記録に残す（SSP の実測でも前の値が残る）。
7. If `\![set,property,プロパティ名,値,…]` に値の後の余分な引数がある, then the areka shall 3 つ目までを使って書き、余分な引数があったことを `debug!` の記録に残す（SSP の実測でも余分な引数は捨てられる。値に `,` を含めるときは、正典の逃がしの決まりどおり引数を `"…"` で囲む）。
8. When 1〜7・10・11 のどれかで書かなかったとき, the areka shall 台本の残りの再生を止めずに続け、利用者へのダイアログも台詞も出さない。
9. The areka shall 同じ名前・同じ値・同じ層の書き込みについて、`mcp-set-property` の `set_property` と同じ結果（書けた・断った・書けなかった・控えた）と同じ断る理由の区分を返す。
10. The 鍵の表 shall 名前で書く道の判定（正典の運行の値か・正典の語彙で書けない名前か）を、葉の名前だけでなく正典のフルキー（括弧の中の名前を含む）と突き合わせて行う。例えば `currentghost.shelllist(master).menu` と `currentghost.sound(要素名).pause` は、運行の値として 2.2 の区分で断る。
11. If プロパティ名が点つきの名前として読めない（区切りが空・括弧の閉じ忘れなど＝書けても読み返せない名前）, then the 鍵の表 shall 書く前に断り、2.1 と同じく `warn!` の記録を 1 件だけ残す（MCP の `set_property` からの書き込みも同じ結果）。
12. The areka shall 外から来た台本（SSTP など）の `\![set,property]` も、ゴーストの台本と同じに扱う（制限の表に行を足さない。`\![get,property]` と同じ）。

### Requirement 3: 書き込みが再生と画面を止めない

**Objective:** As a 利用者, I want `\![set,property]` を含む台本でも台詞と窓がもたつかないこと, so that ファイルへの書き込みの待ちが見た目に出ない

#### Acceptance Criteria

1. While `\![set,property]` の書き込みの返事を待っているあいだ, the areka shall 台本の続きの再生・窓の描画・マウスとキーの応答を止めない。
2. When 1 つの台本に `\![set,property]` が複数あるとき, the areka shall 台本に書かれた順に書く（同じ名前なら最後の値が残る）。
3. When 台本 A の `\![set,property]` の書き込みが返事を待っているあいだに次の台本 B が組まれるとき, the areka shall 台本 B の `%property[…]` と `\![get,property,…]` に、A の書き込みの後の値を返す（見えないことがある形は許さない）。
4. When 同じ台本の中で `\![set,property,プロパティ名,値]` の後に `\![get,property,…,プロパティ名]` が再生されるとき, the areka shall 書いた後の値（書けなかったなら書く前の値）を返す。その時しだいで古い値と新しい値が入れ替わる形は許さない。

### Requirement 4: `%property[名前]` を台詞へ差し込む

**Objective:** As a ゴーストの作者, I want 台詞の中の `%property[名前]` が名前の値に置き換わること, so that イベントの往復なしに値を台詞へ出せる

#### Acceptance Criteria

1. When 台本に `%property[プロパティ名]` があるとき, the areka shall `%property[` から最初の `]` までを 1 つの差し込みとして読み、その位置に名前の値を文字列として置く。
2. The areka shall `%property[プロパティ名]` の値を、同じ名前を `\![get,property,…]` で聞いたときと同じ値にする（層を重ねた読み・名前の半角英字の大小は区別しない）。
3. If 名前に値が無い（どの層にも無い・正典の語彙だが areka がまだ値を持たない・名前として読めない）, then the areka shall 空の文字列を置き、名前を `debug!` の記録に残す。
4. If `%property[]` のように名前が空である, then the areka shall 差し込みとして読まず、`%property[]` の綴りをそのまま本文として出す（SSP の実測と同じ）。
5. If `%property[` の後に `]` が無いまま台本が終わる, then the areka shall 差し込みとして読まず、書かれた綴りをそのまま本文として出す。
6. The areka shall `%property[…]` の値を台本を組む時点で決め、表示の途中で差し替えない（同じ台本の前の方の `\![set,property]` の書き込みは、その台本の `%property[…]` には映らない。SSP の実測でも、同じ台本の中では書く前の値が出る）。
7. The areka shall 差し込んだ値を本文の文字として出し、値の中の `\` や `%` をさくらスクリプトのタグや別の差し込みとして読み直さない（今ある `%` の差し込みと同じ。SSP の振る舞いは測れていない＝互換の文書に記録する）。
8. Where 今の `%` の差し込み（`%username` など）が展開される所（ゴーストの台本・翻訳の段の展開）, the areka shall `%property[…]` も同じ所で展開する。
9. The areka shall タグの角括弧の引数の中の `%property[…]`（例 `\q[%property[名前],OnX]`）を差し込みとして読まない（中の `]` でタグの引数が閉じる今の字句のまま。SSP の実測でも展開されず、同じ所でタグが閉じる）。

### Requirement 5: 今ある道と字句を壊さない

**Objective:** As a 既存のゴーストの利用者, I want 本 spec の後も今動いている台本の見え方と働きが変わらないこと, so that 既に動くゴーストが壊れない

#### Acceptance Criteria

1. The areka shall `%property` の後に `[` が続かない綴りを、今と同じ扱い（未対応の名前として綴りのまま出す）に保つ。
2. The areka shall `%username`・`%selfname` など今ある `%` の差し込みの字句と値を変えない。
3. The areka shall `\![set,…]` の `property` 以外の第 1 引数（`zorder`・`choicetimeout`・`balloontimeout`・`balloonoffset` など）を拾う受け手と働きを変えない。
4. The areka shall `\![get,property,…]` の働き（返すイベント・Reference・`SenderType: property`）を変えない。
5. The areka shall 本 spec の道を使わない台本（emo2 の実走の試験を含む）の再生の結果を変えない。

### Requirement 6: 受け取り手の表に登記する

**Objective:** As a 開発者, I want 「誰も拾わない `\!`」の判定が `\![set,property]` を拾われるものとして扱うこと, so that 判定と実際の受け手が食い違わない

#### Acceptance Criteria

1. The areka shall 受け取り手の表（`\![名前,第 1 引数]` の組の一覧）に `\![set,property]` の組を、`set` の他の第 1 引数の組と並べて登記する。
2. When `\![set,property,…]` が台本に現れたとき, the areka shall それを「誰も拾わない `\!`」として扱わない。
3. The areka shall 登記した組を、本 spec の受け手が実際に拾い、他のどの受け手も拾わないことを決定論の試験で確かめる。

### Requirement 7: 網羅台帳と互換の文書を追随させる

**Objective:** As a 開発者, I want 網羅台帳と互換の文書が本 spec の後の状態と持ち主を正しく示すこと, so that 残りの穴の持ち主を台帳から引ける

#### Acceptance Criteria

1. When 本 spec が着地したとき, the 網羅台帳 shall `\![set,property,プロパティ名,値]` と `%property[プロパティ名]` の行を実装済みの状態にし、壊れ方とログの記述を本 spec の後の働きに合わせる。
2. The 網羅台帳 shall `shiori.toml` の `property.get`・`property.set` の 2 行の持ち主を `property-ipc-transport` に、`sakura-script.toml` の `\![embed,…]` の行の持ち主を `sakura-embed-directive` に付け替える。`property.toml` のサウンドの 18 行にある「語彙表だけを触る spec: property-query-channels」の注記は、その仕事を済ませた `areka-P0-sylphya-set-ledger` に合わせて直す。
3. The 互換の文書（`doc/COMPAT_ARCHITECTURE.md` §8）shall 正典が黙っている点への本 spec の決め（値が無いときの空の文字列・引数の欠け・書けない名前の扱い・組む時点で決める値・差し込んだ値をタグとして読み直さないこと〔SSP は未測〕）を 1 行で記録する。
4. The areka shall `doc/ssp-mcp/areka-tools.md` には触らない（受け取り手の数の古い記述は既に無い＝2026-11-28 の確認）。

### Requirement 8: 決定論の試験で固定する

**Objective:** As a 開発者, I want 道の振る舞いが決定論の試験で固定されること, so that 実機を待たずに退行を見つけられる

#### Acceptance Criteria

1. The areka shall `\![set,property]` の 4 つの結果（書けた・断った・書けなかった・控えた）と引数の欠け（名前なし・空の名前・値なし）のそれぞれで、書いたかどうかと記録の水準を決定論の試験で確かめる。フルキーの運行の値（2.10）と読めない名前（2.11）の断りも、名前で書く道と MCP の `set_property` の両方の口で同じ結果になることを確かめる。
2. The areka shall `\![set,property]` で書いた値を、後の台本の `\![get,property]` と `%property[…]` で読み返せることを決定論の試験で確かめる。
3. The areka shall `%property[…]` の字句（閉じ括弧あり・なし・空の名前・括弧を含む名前 `currentghost.scope(0).scaling`・前後の本文）と、値が無いときの空の文字列を決定論の試験で確かめる。
4. The areka shall 今ある `%` の差し込みと `\![set,…]` の他の第 1 引数の働きが変わらないことを、既存の試験が緑のまま通ることで確かめる。

## SSP の実測（2026-11-28・SSP の MCP・起きていたゴースト 1 体）

| 台本 | SSP の結果 | 本文 |
|---|---|---|
| `%property[baseware.name]`・`%property[BASEWARE.NAME]` | どちらも `SSP` | 4.2 |
| `%property[no.such.name]` | 空の文字列 | 4.3 |
| `%property[]` | 綴りのまま | 4.4 |
| `%property[baseware.name`（閉じなし） | 綴りのまま | 4.5 |
| 同じ台本で `\![set,property,X,hidden]` の後の `%property[X]` | 書く前の値（再生の前にまとめて展開） | 4.6 |
| `\q[A%property[baseware.name]B,OnX]` | 展開されず、中の `]` でタグが閉じる | 4.9 |
| `\![set,property,X]`（値の引数なし） | 何も書かない（前の値が残る） | 2.6 |
| `\![set,property,X,,extra]` | 3 つ目（空）を書き、残りは捨てる | 1.7・2.7 |

- 測った名前は `currentghost.shelllist(master).menu`（正典の例の名前）。測った後に元の空の値へ戻した。
- 値の中の `\` をタグとして読み直すか（4.7）は、この名前が自由な文字列を持たないので測れなかった。

## 要件討議の決め（2026-11-28・全議題を推奨案で確定）

1. 正典の字面: ukadoc の英訳の写しで引き直し、正典が黙っている点は SSP で測った（「SSP の実測」）。値の引数なし・余分な引数・`%property[]`・同じ台本の中の書きと読みは実測どおり。
2. 書く層: ゴーストの層・`mcp-set-property` と同じ口と問い手（1.5）。
3. sylphya の判定のずれ（`dotted.rs` の申し送り）: 本 spec で直す（2.10）。約束 ⑸ は本 spec に限って改め、`mcp-set-property` へ知らせる。
4. 読み返せない名前: 書く前に断る（2.11）。
5. 書き込みと次の台本の順: 保証する（3.3）。
6. 差し込んだ値の中のタグ: 本文の文字として出す（4.7）。互換の文書に「SSP は未測」と記録する（7.3）。
7. `property.toml` のサウンドの 18 行の古い注記: 本 spec で直す（7.2）。
8. 外から来た台本: 制限しない（2.12）。
