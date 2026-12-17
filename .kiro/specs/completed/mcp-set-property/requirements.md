# Requirements Document

## Project Description (Input)
開発者と AI は、areka が覚えている値や property の値を、外から名前で書き換えられない。前は `sylphya.toml` を手で開いて書く道があったが、`sylphya-sqlite-kvs` で置き場が各層の `profile\areka\sylphya.sqlite` に変わり、その道も無くなった。設定画面（windows-reactor 待ち）ができるまでのあいだ、表示倍率（`shell-balloon-scale-setting`）のような設定を試す手が無い。

変えたいこと（開発者の答え「MCP の set で書く」）:
- areka の MCP に、SSP に無い areka 独自のツール `set_property` を足す。鍵の名前・層（アプリ・ゴースト・シェル・バルーン）・値・宛先のゴースト（`get_property` と同じ `ghost_name`）を受け、sylphya の名前で書く口（`SylphyaReader::kvs(問い手)` で得る `Kvs` の `set(層, 鍵, 値)`）で書く。
- 書いてよいかの判断は sylphya の鍵の表が持つ。MCP の側には鍵の判断を持たない。書いてよくない鍵・書けなかったとき・読み取りだけの走りは、理由付きの誤りで返し、記録を残す。
- 書いた値は `get_property` ですぐ読み返せる。鍵の表が覚えると決めた鍵に書いた値は、次の起動でも効く。
- `shell-balloon-scale-setting` の brief の「`sylphya.toml` を手で書く」を「`set_property` で書く」へ改める。

## Introduction

本 spec は、areka の MCP に 2 本目の独自のツール `set_property` を足す。1 本目の `check_script` と同じ形（SSP と同じ 10 本の後ろに並ぶ・同じ引数の検査・同じ宛先の解決・同じ答えの待ちの上限）に乗る。

書く口は sylphya が既に持っている。`Kvs::set` は、鍵の表（`keytable.rs`）で名前ごとの住み場所と「名前で書いてよいか」を引き、結果を次の 4 つのどれかで返す。

| 結果 | 意味 |
|---|---|
| 書けた | 住み場所へ書いた |
| 断った | 名前では書けない鍵だった（運行の命令として予約された名前・areka の決まった書き手だけが書く名前・書けない正準の語彙） |
| 書けなかった | 覚える値のファイル・揮発の値の置き場に書けなかった、または sylphya の番人が止まっていた |
| 控えた | 読み取りだけの走り（`readonly-mode`）なので、覚える値を書かなかった |

本 spec の仕事は、この 4 つを MCP の答えへ写すことと、その間に areka の画面と他の MCP の要求を止めないことである。`Kvs::set` は錠に当たると最大で約 1 秒返事を待つので、areka の画面を動かしている所では待たない。

2026-11-28 の再測定で分かった、今の鍵の表の事実（本 spec はこれを変えない）:
- 名前で書いてよい鍵は、表のどの行にも当たらない「自由な鍵」だけで、住み場所はメモリー（揮発）である。areka を終えると消える。
- 覚える値（ファイル）と速い住み場所に住む鍵（窓の位置・起動の回数・表示の倍率など）は、どれも「areka の決まった書き手だけが書く」で断られる。
- このため今の表のままでは、`set_property` で書けて次の起動でも効く鍵は 1 つも無い。覚える鍵を名前で書けるようにするのは、その鍵を足す spec（たとえば `shell-balloon-scale-setting`）が鍵の表の行を変える仕事である。本 spec が書ける値は、今は areka を終えると消える自由な鍵だけになる。

用語:
- **層**: sylphya の値の 4 つの層。名前は `app`（アプリ）・`ghost`（ゴースト）・`shell`（シェル）・`balloon`（バルーン）。
- **層ごとの寿命と見え方**: `ghost`・`shell`・`balloon` の層の揮発の値は宛先のゴーストの問い手ごとに分かれ、ゴーストの再読み込み（reload）と切り替えで消える。`app` の層の揮発の値は問い手で分かれず、どのゴーストからも見え、areka を終えるまで残る。
- **重ねて読む**: `get_property` は 4 つの層を `balloon` → `shell` → `ghost` → `app` の順に見て、最初に値のある層の値を返す。下の層へ書いても、上の層に同じ名前の値があれば、読み返しは上の層の値になる。
- **鍵の表**: sylphya が持つ、名前ごとの住み場所と「名前で書いてよいか」の表。
- **問い手**: sylphya が値を分けて持つ単位。`get_property` は宛先のゴーストのフォルダから作った問い手で読む。

## Boundary Context

- **In scope**:
  - `set_property` の定義（名前・説明・引数）と、`tools/list`・接続の指示文・登録案内のページへの載せ方。
  - 引数の検査・宛先のゴーストの解決・層の名前の読み取り。
  - sylphya の名前で書く口への配線（宛先のゴーストの問い手として書く）。
  - 書いた結果 4 つ（書けた・断った・書けなかった・控えた）と、宛先の実行系が無いときの答えの文と記録。
  - 書きの待ちのあいだ areka の画面と他の要求を止めないこと。
  - stdio の橋渡し（`areka-mcp-bridge`）が返す道具の一覧に `set_property` が入ること。
  - `doc/ssp-mcp/areka-tools.md` の `set_property` の節と、独自のツールの本数を書いた行。
  - `.kiro/specs/completed/shell-balloon-scale-setting/brief.md` の手書きの記述の改め。
  - 決定論の試験と、実機（実 emo2）での確かめ。
- **Out of scope**:
  - 鍵の表の中身と住み場所の判断（どの鍵を名前で書けるか・どの鍵を覚えるか）。sylphya（`crates/areka-sylphya/`）は呼ぶだけで直さない。
  - 値を消す操作（`Kvs::unset`）。
  - SHIORI の SetProperty の振る舞い・台本の `\![set,property]` の受け口（`property-query-channels`）。
  - 表示倍率の値の意味と使い道（`shell-balloon-scale-setting`）。
  - SSP の MCP に無いほかの道具・設定画面。
- **Adjacent expectations**:
  - sylphya は、名前で書く口が鍵の表で書いてよいかを決め、断った鍵には記録（warn）を 1 件残すことを今のまま保つ。
  - `property-query-channels` の `\![set,property]` は、同じ `Kvs::set` の口と同じ問い手で書き（同じ鍵を同じように断る）、層の指定が無いときは本 spec の既定と同じ `ghost` の層へ書く（本 spec からその spec へ申し送る）。`\![set,property]` は ukadoc で答えを返さないので、MCP の答えの文は本 spec が持つ。
  - SSP が後で `set_property` を出したら、その定義に合わせ直す（本 spec の範囲ではない）。

## Requirements

### Requirement 1: ツールの定義と一覧

**Objective:** As a MCP を使う AI と開発者, I want 接続した時点で `set_property` があり areka 独自の道具だと分かること, so that SSP と同じ 10 本と取り違えずに使い分けられる

#### Acceptance Criteria
1. The areka shall `tools/list` の答えに `set_property` を、SSP と同じ 10 本と `check_script` の後ろ（12 本目）に並べる。
2. The areka shall `set_property` を足しても、SSP と同じ 10 本の定義と並び（SSP 2.9.05 の `tools/list` と同じ）と、`check_script` の定義を変えない。
3. The areka shall `set_property` の名前を、SSP と同じ 10 本のどの名前とも重ねない。
4. The areka shall `set_property` の説明の英文に、SSP に無い areka 独自のツールであること・名前で値を書くこと・書けるかは areka が決め、書けない名前は誤りで返ること・書いた値は `get_property` で読み返せることを書く。
5. The areka shall `set_property` の引数を次の 4 つとする: `property_name`（文字列・必須・`get_property` と同じ名前）、`value`（文字列・必須）、`layer`（文字列・任意・`app`・`ghost`・`shell`・`balloon` のどれか）、`ghost_name`（文字列・任意・`get_property` と同じ意味）。
6. The areka shall 接続の指示文（`initialize` の `instructions`）に、`set_property` が SSP に無い areka 独自のツールで名前で値を書く、という英文を足し、今の `check_script` の案内は保つ。
7. The areka shall 登録案内のページ（`GET /api/mcp/help`）の「areka 独自のツール」の節に、`set_property` の名前と日本語の 1 行を出す。

### Requirement 2: 引数の検査と宛先の解決

**Objective:** As a MCP を使う AI, I want 誤った引数がその場で断られ何も書かれないこと, so that 書き損じに気付いて直せる

#### Acceptance Criteria
1. If `property_name` か `value` が無い、またはどれかの引数の型が文字列でないとき, then the areka shall ほかのツールと同じ JSON-RPC の `-32602` で断り、何も書かない。
2. If `layer` が `app`・`ghost`・`shell`・`balloon` のどれでもないとき, then the areka shall 共通の引数の検査（決まった値のどれかかを見る検査）で、1 と同じ JSON-RPC の `-32602` で断り、何も書かない。SSP と同じ 10 本の答えは、この検査を足しても変わらない。
3. When `layer` が省かれたとき, the areka shall `ghost` の層へ書く（今の返事の無い書き込みの口と同じ書き先）。
4. When `property_name` が空の文字列のとき, the areka shall MCP の側で断らず、ほかの名前と同じく sylphya の名前で書く口へ渡し、その結果で答える（空の名前を書いてよいかも鍵の表が決める）。
5. When `value` が空の文字列のとき, the areka shall 空の文字列を値として書く（値を消す操作にはしない）。
6. When `ghost_name` が省かれたとき, the areka shall 起動中の 1 体を宛先にする。
7. If `ghost_name` を解決できないとき, then the areka shall ほかのツールと同じ `NG:` の文（`NG:Specified ghost is not active`・`NG:Cannot find active ghost from specified name`）と `isError` 真で答え、何も書かない。
8. If 宛先のゴーストに値の実行系が無いとき, then the areka shall `get_property` と同じ `NG:Property system is not available` と `isError` 真で答え、warn の記録を 1 件残し、何も書かない。

### Requirement 3: 名前で書くことと書いた結果の答え

**Objective:** As a MCP を使う AI と開発者, I want 書けたかどうかとその理由が答えで分かること, so that 書けたつもりで先へ進む誤りを避けられる

#### Acceptance Criteria
1. When 引数が検査を通り宛先が解決したとき, the areka shall 宛先のゴーストの問い手として、指定の層・名前・値を sylphya の名前で書く口へ 1 回だけ渡す。名前は手直しせずに渡す。
2. The areka shall 書いてよいかの判断を sylphya の鍵の表の答えにだけ従わせ、MCP の側で名前の許し・断りを決めない。断った後に理由を答えるために、sylphya が公開している鍵の表を引き直すのは判断ではなく説明であり、これに当たらない。
3. When 書く口の結果が「書けた」のとき, the areka shall `isError` 偽で、`OK` で始まり書いた層の名前を含む 1 行で答える（文案: `OK:written to the <layer> layer`）。書いた値が次の起動で残るかどうかは添えない。
4. If 書く口の結果が「断った」のとき, then the areka shall `isError` 真で、名前では書けないことと、その理由（運行の命令として予約された名前・areka の決まった書き手だけが書く名前・書けない正準の語彙のどれか）を含む `NG:` の 1 行で答える（文案: `NG:this property cannot be written by name (<理由>)`）。理由は、断ったと分かった後に sylphya が公開している鍵の表を引き直して 3 つに分ける。
5. If 書く口の結果が「書けなかった」のとき, then the areka shall `isError` 真で、書けなかったことを示す `NG:` の 1 行で答え（文案: `NG:failed to write the property`）。理由を含む記録は sylphya が既に 1 件残すので、MCP の側で同じ失敗を重ねて記録しない。
6. If 書く口の結果が「控えた」（読み取りだけの走り）のとき, then the areka shall `isError` 真で、読み取りだけの走りなので書かなかったことを示す `NG:` の 1 行で答え（文案: `NG:areka is running read-only; nothing was written`）、warn の記録を 1 件残す（sylphya はこのとき debug の記録しか残さない）。
7. If 書く口の結果が「断った」のとき, then the areka shall 断った名前と宛先のゴースト（問い手のフォルダ）が分かる warn の記録を、全体でちょうど 1 件残す（sylphya が既に残す 1 件がそれで、MCP の側で同じ断りを重ねて記録しない）。
8. The areka shall 1 回の呼び出しに、ちょうど 1 回答える。
9. The areka shall 答えの文の正本を `doc/ssp-mcp/areka-tools.md` の `set_property` の節に置き、試験はその文と答えを突き合わせる。

### Requirement 4: 書いた値の読み返しと効き目

**Objective:** As a 開発者, I want 書いた値をすぐ確かめられ、覚える鍵なら次の起動でも効くこと, so that 設定画面が無くても設定を試せる

#### Acceptance Criteria
1. When `set_property` が「書けた」で答えた後に、同じ `ghost_name` と同じ `property_name` で `get_property` を呼んだとき, the areka shall 書いた値を返す。ただし 4 の場合を除く。
2. Where 書いた層が `ghost`・`shell`・`balloon` のどれかのとき, the areka shall 書いた値を宛先のゴーストの問い手の値として書き、別のゴーストを宛先にした `get_property` の答えを、その書き込みで変えない。
3. Where 書いた層が `app` のとき, the areka shall 書いた値をすべてのゴーストから見える値として書く（ゴーストを切り替えた後の `get_property` でも返す）。
4. While 書いた層より上の層（`balloon` → `shell` → `ghost` → `app` の順で前の層）に同じ名前の値があるとき, the areka shall `get_property` で上の層の値を返し、`set_property` の答えは書いた層を示したままにする。
5. Where 鍵の表がその名前を「名前で書いてよく、覚える値のファイルに住む」と定めているとき, the areka shall 書いた値を、areka を起動し直した後の `get_property` でも返す。今の表にこの条件に当たる名前は無く、当たる名前を作るのはその名前を持つ spec が鍵の表を変える仕事である。
6. Where 鍵の表がその名前の住み場所をメモリー（揮発）と定めているとき, the areka shall 書いた値を、`app` の層なら areka を終えるまで、`ghost`・`shell`・`balloon` の層なら宛先のゴーストの再読み込みか切り替えまで保ち、その後の `get_property` では返さない（今の表で名前で書ける鍵は全部これに当たる）。

### Requirement 5: 待ちのあいだの応答

**Objective:** As a 利用者と MCP を使う AI, I want 書きが待たされても areka が固まらないこと, so that ゴーストの動きと他の要求が止まらない

#### Acceptance Criteria
1. While `set_property` の書きが sylphya の返事を待っているとき, the areka shall ゴーストの台本の再生・表示の更新・ほかの MCP の要求への答えを止めない。
2. When 書きの返事が届いたとき, the areka shall その後の最初の機会にその結果で答える。
3. If 10 秒のうちに答えが出ないとき, then the areka shall ほかのツールと同じ `NG:areka did not respond within 10 seconds` と `isError` 真で答える。
4. If 答えの前に areka の終了が始まったとき, then the areka shall ほかのツールと同じ `NG:areka is shutting down` と `isError` 真で答える。
5. When 同じ宛先のゴーストへ続けて `set_property` が届いたとき, the areka shall 届いた順に書く（後に届いた値が残る）。
6. If 宛先を解決した後、書く前に宛先のゴーストが替わっていたとき, then the areka shall 「書けた」と答えず、`NG:Specified ghost is not active` と `isError` 真で答える。

### Requirement 6: stdio の橋渡しの一覧

**Objective:** As a Claude Desktop などから stdio の橋渡しで areka を使う開発者, I want 手で控えを消さずに `set_property` が一覧に出ること, so that 道具が増えたことに追加の手間なく気付ける

#### Acceptance Criteria
1. When 橋渡しが areka から道具の一覧を受け取ったとき, the areka-mcp-bridge shall `set_property` を含むその一覧をそのまま返し、控え（`tools.json`）をその一覧で置き換える。
2. When areka が見つからず控えも無いとき, the areka-mcp-bridge shall 組み込みの一覧に `set_property` を含めて返す（areka と同じ定義から組む）。
3. While areka が見つからず、`set_property` を足す前の控えだけがあるとき, the areka-mcp-bridge shall その控えの一覧を返し、次に areka から一覧を受け取った時点で 1 の置き換えをする（利用者に控えの削除を求めない）。

### Requirement 7: 文書と下流の brief

**Objective:** As a 開発者と下流の spec, I want `set_property` の約束が 1 か所に書かれ、手書きを前提にした記述が残らないこと, so that 後の spec と利用者が古い手順に従わずに済む

#### Acceptance Criteria
1. The areka shall `doc/ssp-mcp/areka-tools.md` に `set_property` の節を足し、引数・層の名前と既定・答えの文（書けた・断った・書けなかった・控えた・引数の誤り・宛先の誤り）・層ごとの寿命と見え方（`app` はすべてのゴーストから見え areka を終えるまで残る・ほかの 3 つは宛先のゴーストの再読み込みか切り替えで消える）・重ねて読むことと読み返しの関係・書ける名前と覚える名前は鍵の表が決めること・SSP との違いを書く。
2. The areka shall 同じ文書の独自のツールの本数を述べた箇所（冒頭の「今は `check_script` の 1 本」・「今は 11 本」・⑴ の「11 本に無い名前も」・⑸ の「11 本目」と「11 本目が増えた」・⑹ の本数）を `set_property` を足した後の数に改め、`property-query-channels` が触る行には触らない。
3. The areka shall `.kiro/specs/completed/shell-balloon-scale-setting/brief.md` の手順の記述（「`sylphya.toml` の値を手で書いて起動すれば効く」）を「`set_property` で書く」に改め（冒頭の出どころの引用の行は改めない）、表示倍率の鍵が `set_property` で書けて次の起動でも効くには、その鍵を鍵の表で「名前で書いてよく、覚える値のファイルに住む」と定める必要があることを添える。
4. The areka shall 同じ brief で覚える場所を `<root>/sylphya.toml` としている記述を、今の置き場（各層の `profile\areka\sylphya.sqlite`）に改める。

### Requirement 8: 試験と実機での確かめ

**Objective:** As a 開発者, I want 振る舞いが決定論の試験で固定され、実機でも通ること, so that 後の変更で黙って壊れない

#### Acceptance Criteria
1. The areka shall 決定論の試験で、道具の一覧（12 本・名前の並び・SSP と同じ 10 本の定義が変わらないこと・名前の重複が 0）を確かめる。
2. The areka shall 決定論の試験で、要件 2 の引数の誤りと宛先の誤りの各場合に何も書かれないことを確かめる。
3. The areka shall 決定論の試験で、書く口の結果 4 つ（書けた・断った〔理由 3 つ〕・書けなかった・控えた）のそれぞれが要件 3 の答えになることを確かめる。今の鍵の表で本番の道から起こせない結果（控えた）は、結果から答えへ写す部分の試験で確かめる。
4. The areka shall 決定論の試験で、書いてから `get_property` で読み返すと書いた値が返ること、上の層に値があるときは上の層の値が返ること、`ghost` の層の値は別のゴーストから見えず `app` の層の値は見えることを確かめる。
5. The areka shall 決定論の試験で、書きの返事を待っている間に届いたほかのツールの要求が、その返事を待たずに答えられることと、要件 5.5・5.6 を確かめる。
6. When 実 emo2 を起動して MCP の `set_property` で自由な鍵を書き、`get_property` で読み返したとき, the areka shall 書いた値を返し、名前で書けない鍵（たとえば `areka.boot.count`）には要件 3.4 の `NG:` を返す。この実機の確かめの記録を残す。
