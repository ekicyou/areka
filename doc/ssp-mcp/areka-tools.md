# areka 独自の MCP ツール（2026-12-27 時点）

SSP の MCP サーバに無く、areka だけが出すツールの約束の正本。今は `check_script`・`set_property`・`wait_user_response`・`query_shiori` の 4 本。ツールの名前・引数・結果の形・診断の種類と文面・SSP との違い・あとからツールを 1 本足す手順を書く。あわせて、SSP と同じツールの `strict` で残る再生中の記録の約束も ⑺ に書く。SSP と同じ 10 本の約束は [survey.md](survey.md)、輸送の差は [transport-diff-areka.md](transport-diff-areka.md) にある。

- **areka の根拠**: ツールの定義・引数・結果の組み立ては `crates/areka-mcp/src/tools/check_script.rs`、独自のツールの表と登録は `crates/areka-mcp/src/tools/mod.rs` の `OWN_TABLE` と `all_entrances`。答えを作る処理は `crates/areka/src/mcp/check_script.rs`（事実を集めて別のスレッドへ渡す）と `crates/areka/src/mcp/check_script_judge.rs`（診断を決める純粋な関数）と `crates/areka/src/mcp/check_script_impact.rs`（段の行を決める純粋な関数）
- **文面の正本**: 下の ⑶ の文面が正本で、文面の定数（`crates/areka-sakura/src/strict.rs` の `MSG_*`。`check_script_judge.rs` はこれを直に使う）はこれを写したもの。文面を変えるときは、この文書と定数を同じ変更で直す。⑶ の 2 つの表と ⑺ の検出点の表は、strict の記録のテスト（`crates/areka-session/src/log_history_strict_judges_tests.rs`）がこの文書から読んで記録と比べる。表は `<!-- …:begin -->`〜`<!-- …:end -->` の印で挟んであるので、印と表の列の並びを崩さない

## SSP と同じツールの使い方（`get_status`・`dump_balloon`）

SSP 2.9.42 で増えた旗と引数に、areka も同じ呼び方で答える。差の一覧は [get-status-diff-areka.md](get-status-diff-areka.md)・[dump-images-diff-areka.md](dump-images-diff-areka.md)。

### `scriptbusy`（`get_status`）

- 意味: 台本が再生待ちか再生中であること。`get_status` の答えでは語の並びの**末尾**に付く（例: `talking,balloon(0=0/1=0),scriptbusy`）。`\x` のクリック待ちは再生中なので付く。選択肢の待ちの間、areka は `talking,choosing` と答える（再生の枠が残るため。SSP は `choosing` だけ）。このとき `scriptbusy` は付かない。ただし別の台本が再生待ちなら `talking,choosing,scriptbusy` になる。
- 読み直しの間は、対象（ゴースト・SHIORI・シェル・バルーン・descript）を問わず、ほかの旗なしで `scriptbusy` だけを返す。この間も `get_status` は `NG:` にならない。
- SHIORI へ送る要求の `Status` には `scriptbusy` を出さない（`scriptbusy` が付くのは `get_status` の答えだけ）。

### 読み直しの後の待ち方

台本を送ってから「`talking` と `scriptbusy` が両方消えるまで」待てばよい。areka は読み直しの間も `scriptbusy` を返すので、読み直しの途中の空の答えで待ちを抜けることがない。SSP はゴーストの読み直しの間 `get_status` に `NG:Cannot find active ghost from specified name` を返す（[get-status-diff-areka.md](get-status-diff-areka.md)）ので、SSP にも使う待ち方は `NG:` の間も続けて問う形にする。

### `dump_balloon` の `hide`

- `hide` は文字列の配列で、`balloonmarker`（SSTP の送り主の印）と `balloonnum`（`\![set,balloonnum]` の文字）を受ける。大小文字は問わず、重複は 1 つにまとめ、空の配列は `hide` 無しと同じ。
- 指定すると、答えの 1 行目が `OK:balloon of scope <N> redrawn from its current state without the hidden items (before scaling and transparency)` になる（指定が無ければ `... as last drawn (...)`）。画面の表示は変えない。
- 今の areka はこの 2 つの印を描かないので、`hide` の有無で絵は変わらない（本文の文だけが変わる）。
- 知らない値・配列でない値・文字列でない要素は、ツールの結果でなく JSON-RPC の `-32602` で断る。

## ⑴ 独自のツールとは

- SSP に無い、areka だけのツール。名前に接頭辞は付けない（`check_script` のまま）。
- `tools/list` では、SSP と同じ 10 本の**後ろ**に並ぶ（今は 14 本で、11 本目が `check_script`・12 本目が `set_property`・13 本目が `wait_user_response`・14 本目が `query_shiori`）。先頭の 10 本の定義と並びは SSP 2.9.42 の `tools/list`（[tools-list-ssp-2.9.42.json](tools-list-ssp-2.9.42.json)）と同じのまま変えない。
- 引数の検査・`ghost_name` の解決・答えの待ちの上限・記録は、SSP と同じ 10 本と同じ規則で動く。
  - 引数が `inputSchema` に合わない（必須が無い・型が違う・決まった値のどれでもない）→ JSON-RPC の `-32602`。14 本に無い名前も `-32602`。
  - `ghost_name` を省くと、起動中のゴーストのうち最も後に起きた席が宛先。解決できないときは `isError: true` で、`ghost_name` を省いて起動中のゴーストが居なければ `NG:Specified ghost is not active`、`ghost_name` を渡してそれに当たるゴーストが居なければ（起動中のゴーストが居ないときも）`NG:Cannot find active ghost from specified name`。
  - 10 秒のうちに答えが出なければ `NG:areka did not respond within 10 seconds`、終了の途中なら `NG:areka is shutting down`（どちらも `isError: true`）。
- 接続の時点で分かるようにしてある: サーバーの指示文（`initialize` の `instructions`）に `check_script` が SSP に無い areka 独自のツールで、ゴーストに何もさせずに台本を確かめるので `sakurascript` の前に使う、と英文で書いてある。続けて `set_property` も SSP に無い areka 独自のツールで、名前で値を書き、書ける名前は areka が決め、`get_property` で読み返す、`wait_user_response` も SSP に無い areka 独自のツールで、利用者の選択・アンカーの答えとゴーストへのマウスの操作を `since_id` の続きから返し、最大 8 秒待てる、`query_shiori` も SSP に無い areka 独自のツールで、データを添えてイベントを送り、応答の `X-MCP-PassThru-*` のヘッダのデータを返す（対応したゴーストだけが答え、返った台本は再生されて今のトークを中断し、時間切れの後でもイベントが届いていて後から喋ることがある）、と書いてある（`crates/areka-mcp/src/handler.rs` の `INSTRUCTIONS`）。登録案内のページ（`GET /api/mcp/help`）にも「areka 独自のツール」の節があり、名前と日本語の 1 行が出る（`crates/areka-mcp/src/help.rs`。名前は登録と同じ定義から読む）。

## ⑵ `check_script` の引数と結果

台本を**再生せずに**読み、宛先のゴーストが今使っているシェルとバルーンに照らして、areka で効かない箇所を位置つきで返す。ゴーストは喋らず、動かず、表情も変わらない（台本の再生・SHIORI への要求・表示の変化・ファイルの書き込み・ネットへの送信のどれもしない）。タグ 1 つだけの台本を渡せば、そのタグが areka で効くかを確かめる用途にも使える。

引数:

| 名前 | 型 | 必須 | 中身 |
|---|---|---|---|
| `script` | string | 必須 | 確かめる台本 |
| `ghost_name` | string | 任意 | 宛先のゴーストの名前か、ゴーストのフォルダのフルパス。省くと最も後に起きた席 |

結果:

| 場合 | `isError` | 本文 |
|---|---|---|
| 診断も段の行も 0 件 | `false` | 1 行だけ: `OK:0 diagnostics` |
| 診断 n 件（n ≥ 1） | `false` | 1 行目 `OK:<n> diagnostics`、続けて診断 1 件につき JSON の 1 行 |
| 窓の無いゴースト（表示の準備に失敗し、記録だけで動いている） | `false` | 1 行目の末尾に ` (surface and balloon IDs were not checked: this ghost has no window)` が付く。無い surface・無いバルーンの診断は出ない |
| `ghost_name` を解決できない・時間切れ・終了の途中 | `true` | ⑴ の `NG:` の文言 |

- 診断の行の後に、段の行（下）が続くことがある。診断 0 件でも、段の行が在れば本文は 2 行以上になる。
- 誤りが在っても、検査そのものは成功なので `isError: false`。`isError: true` は検査ができなかったときだけ。
- 誤りの有無は 1 行目の数で機械的に見分ける（`^OK:(\d+) diagnostics`）。
- 診断の 1 行は JSON のオブジェクトで、欄は次の 5 つ。欄の並びは約束しない。綴りに改行や引用符が在っても、エスケープされて 1 件が 1 行に収まる。

| 欄 | 中身 |
|---|---|
| `kind` | 診断の種類（⑶ の表の名前） |
| `start` | 該当箇所の先頭の位置 |
| `end` | 該当箇所の末尾の位置（この位置の文字は含まない） |
| `text` | 該当箇所の綴りそのまま |
| `message` | 何が起きているか・再生でどうなるかの英文 1 文（⑶ の文面） |

- **位置の単位は文字**。台本の先頭を 0 として数えた文字の数（Unicode の符号位置の数）で、バイトでも UTF-16 の単位でもない。例: `あいう\xえお` の `\x` は `start: 3`・`end: 5`。主な手がかりは `text` で、位置は同じ綴りが 2 度出るときの区別に使う。
- 診断は台本の順に並ぶ。1 つの命令に 2 件付くことがあり、そのときは 2 件が同じ位置になる（例: `\_a[x]あ\_a[y]い` は 2 つ目の開き `\_a[y]` に `unpaired_tag` の 2 件。⑶ の 15 行目・14 行目の順）。印 `\![*]` は診断を出さないので、`\![*]\q[題]` は `\q[題]` だけを指す `unreadable_argument` の 1 件になる。

例（台本 `\x\s[99999]\f[sub,1]\_u[0]`・宛先のシェルに surface 99999 が無い場合）:

```
OK:4 diagnostics
{"end":2,"kind":"unknown_tag","message":"areka does not know this tag; playback drops it","start":0,"text":"\\x"}
{"end":11,"kind":"missing_surface","message":"no such surface in the current shell; playback does not change the surface","start":2,"text":"\\s[99999]"}
{"end":20,"kind":"ignored","message":"areka accepts this but it has no effect yet","start":11,"text":"\\f[sub,1]"}
{"end":26,"kind":"unreadable_argument","message":"areka cannot show this character number; playback drops it","start":20,"text":"\\_u[0]"}
```

段の行: 台本の中に、ゴーストの演技を超える働きをするタグが在れば、診断の行の後に、そのタグ 1 つにつき JSON の 1 行を台本の順で返す。段は、さくらスクリプトの正典の書くとおりにタグが動いたときの影響の範囲で決まる。`high` は areka の外（OS・ファイル・ネットワーク・他のアプリ）へ及ぶもの、`medium` は areka の中で、演技を超えて残るもの。演技の範疇のタグと、段の決まっていない綴りには行を返さない。そういうタグだけの台本の本文には、診断の行しか無い。

| 欄 | 中身 |
|---|---|
| `impact` | `high` か `medium` |
| `start` | 該当箇所の先頭の位置（数え方は診断と同じ） |
| `end` | 該当箇所の末尾の位置（この位置の文字は含まない） |
| `text` | 該当箇所の綴りそのまま |

- 見分け方: 段の行には欄 `impact` が在り、`kind` と `message` が無い。診断の行には `impact` が無い。
- 1 行目の `<n>` は診断の数で、段の行は数えない。
- areka にまだ実装されていないタグや、引数の誤りで効かないタグにも段の行を返す。同じ箇所に診断が在れば、両方が並ぶ。
- パラレルの流れで読み捨てるタグ（例 `\![parallel,1]\![open,file,a.txt]\![parallel,0]`）にも段の行を返す。診断は `ignored` の 1 件。
- `\e`・`\-` の後ろに書いたタグの段も返す。
- 返さない範囲: 選択肢の `script:` の中の台本と、`\![raise,…]` で呼んだ先の台本の段は返さない。閉じていない `[` や `"` から後ろはタグとして読めないので、段の行も無い。

例（台本 `\![execute,ping,localhost]`）:

```
OK:1 diagnostics
{"end":26,"kind":"unknown_command","message":"no part of areka handles this \\! command; playback ignores it","start":0,"text":"\\![execute,ping,localhost]"}
{"end":26,"impact":"high","start":0,"text":"\\![execute,ping,localhost]"}
```

## ⑶ 診断の種類と文面

種類は 7 つ。文面の形は「何が起きているか; 再生でどうなるか」の英文 1 文（小文字で始め、句点なし）。strict の記録（⑺）も同じ種類と文面を使う。

<!-- diagnostic-kinds:begin -->

| `kind` | 場合 | `message` |
|---|---|---|
| `unknown_tag` | — | `areka does not know this tag; playback drops it` |
| `unknown_command` | — | `no part of areka handles this \! command; playback ignores it` |
| `missing_surface` | — | `no such surface in the current shell; playback does not change the surface` |
| `missing_balloon` | — | `no such balloon ID in the current balloon; playback does not change the balloon` |
| `unreadable_argument` | 閉じていない | `the bracket or quote is not closed; playback drops everything from here to the end` |
| `unreadable_argument` | 既定の値へ落とす | `the argument is missing or unreadable; playback uses the default value` |
| `unreadable_argument` | 出せない文字の番号 | `areka cannot show this character number; playback drops it` |
| `unreadable_argument` | 読めないパラレルの印 | `the parallel mark takes 1 or 0; playback drops it` |
| `ignored` | areka がまだ対応していない | `areka accepts this but it has no effect yet` |
| `ignored` | パラレルの流れで効かないタグ | `this tag has no effect in a parallel flow; playback drops it` |
| `ignored` | 効かない位置のパラレルの印 | `the parallel mark has no effect at this position; playback drops it` |
| `unpaired_tag` | 閉じが無い | `the anchor is not closed; playback extends it to the end of the script` |
| `unpaired_tag` | 開いている間の新しい開き | `a new anchor opens before the previous one closes; playback closes the previous one here` |
| `unpaired_tag` | 開いていない所の閉じ | `no anchor is open; playback ignores this close` |
| `unpaired_tag` | パラレルの区間の中の開く印 | `a parallel section is already open; playback ignores this open mark` |
| `unpaired_tag` | パラレルの区間の外の閉じる印 | `no parallel section is open; playback ignores this close mark` |

<!-- diagnostic-kinds:end -->

何を診るか（全数）。どの行も、判定は再生が実際に使う関数の答えをそのまま使う（検査のための別の判定を持たない）ので、検査と再生の扱いは食い違わない。

<!-- diagnostic-rows:begin -->

| # | `kind` | 何を言うか | 出る台本の例 | 出ない台本の例 |
|---|---|---|---|---|
| 1 | `unknown_tag` | 角括弧なしの知らないタグ | `\x` | `\e` |
| 2 | `unknown_tag` | 角括弧つきの知らないタグ（`\i`・`\&` を含む） | `\i[5]`・`\&[amp]` | `\s[0]` |
| 3 | `unknown_tag` | 旧い 2 連の `\q` | `\q[ID][題]` | `\q[題,ID]` |
| 4 | `unknown_command` | 誰も拾わない `\!` の名前 | `\![nosuch]`・`\![areka.prop.set,a,1]` | `\![open,readme]`・`\j[http://a/]` |
| 5 | `unknown_command` | 名前は在るが、その第 1 引数を誰も拾わない | `\![set,nosuch]` | `\![set,zorder,0,1]` |
| 6 | `missing_surface` | 今のシェルに無い数の ID・範囲外の数 | `\s[99999]`・`\s[-2]` | `\s[0]`・`\s[-1]` |
| 7 | `missing_surface` | 今のシェルの別名の表に無い名前 | `\s[無い名前]` | 表に在る名前 |
| 8 | `missing_balloon` | 今のバルーンに無い ID・範囲外の数 | `\b[99]`・`\b[-2]` | `\b[0]`・`\b[-1]`・`\b[名前]` |
| 9 | `unreadable_argument` | 閉じていない `[`／`"`（そこから台本の末尾までが捨てられる） | `\s[0` | `\s[0]` |
| 10 | `unreadable_argument` | 台本を読む段が既定の値へ落とした引数 | `\_w[abc]`・`\n[abc]`・`\p[x]`・`\q[題]` | `\_w[500]`・`\n[half]`・`\p[1]`・`\q[題,ID]` |
| 11 | `unreadable_argument` | `\![set,choicetimeout,…]` の読めない時間 | `\![set,choicetimeout,abc]` | `\![set,choicetimeout,5000]` |
| 12 | `ignored` | 受け取るが表示を変えない `\f` のキー | `\f[sub,1]`・`\f[align,center]` | `\f[bold,1]`・`\f[height,large]` |
| 13 | `unknown_tag` | 知らない `\f` のキー・キーの無い `\f`（値の誤りは診ない） | `\f[colour,red]`・`\f[]` | `\f[color,red]`・`\f[bold,abc]` |
| 14 | `unpaired_tag` | 閉じ `\_a` の無いアンカーの開き（アンカーは台本の終わりまで続く） | `\_a[x]` | `\_a[x]あ\_a` |
| 15 | `unpaired_tag` | アンカーが開いている間の新しい開き（診断は新しい開きに付く） | `\_a[x]あ\_a[y]い\_a` | `\_a[x]あ\_a\_a[y]い\_a` |
| 16 | `unpaired_tag` | アンカーが開いていない所の閉じ | `\_a` | `\_a[x]あ\_a` |
| 17 | `unreadable_argument` | `\_u[…]`・`\_m[…]` の出せない番号（0・制御の文字・片割れのサロゲート・U+10FFFF より上）と読めない番号（再生はその埋め込みを捨てる） | `\_u[0]`・`\_u[0x09]`・`\_u[0xD83D]`・`\_u[0x110000]`・`\_u[abc]`・`\_m[0]` | `\_u[0x3000]`・`\_m[65]`・`\_u[ 0X22ee,1]` |
| 18 | `ignored` | パラレルの流れの中で効かないタグ（続いた字は 1 続きで 1 件） | `\![parallel,1]あ\![parallel,0]`・`\![parallel,1]\n[half]\![parallel,0]`・`\![parallel,1]\-\![parallel,0]` | `\![parallel,1]\s[0]\![parallel,0]` |
| 19 | `ignored` | 台本の先頭でない `\![parallel]` と、`\![parallel]` で始まる台本の中の `\![parallel,1]`・`\![parallel,0]` | `あ\![parallel]` | `\![parallel,1]\s[0]\![parallel,0]` |
| 20 | `unpaired_tag` | パラレルの区間の中の開く印 | `\![parallel,1]\![parallel,1]\![parallel,0]` | `\![parallel,1]\s[0]\![parallel,0]` |
| 21 | `unpaired_tag` | パラレルの区間の外の閉じる印 | `\![parallel,0]` | `\![parallel,1]\s[0]\![parallel,0]` |
| 22 | `unreadable_argument` | 引数が `1` でも `0` でもない `\![parallel,…]` | `\![parallel,2]`・`\![parallel,1,1]` | `\![parallel,1]\s[0]\![parallel,0]` |

<!-- diagnostic-rows:end -->

- 「誰も拾わない `\!`」は、名前と第 1 引数の組で決まる。拾う組の一覧は `crates/areka-runtime/src/consumer_ledger.rs` の `ConsumerLedger::canonical` で、各機能の処理が実際に拾う組と一致することをテスト（`crates/areka/src/body_register_consumer_ledger_tests.rs`）で固定している。
- `\s`・`\b` は、その場の話し手（`\0`・`\1`・`\h`・`\u`・`\p[n]`）のシェルとバルーンで判定する。
- 1〜17 行目の「出る台本」「出ない台本」は `crates/areka/src/mcp/check_script_judge_tests.rs` の `row01`〜`row17` が、18〜22 行目は同じ場所の `check_script_parallel_tests.rs` の `row18`〜`row22` が固定している。strict の再生でも、22 行の「出る台本」で記録が残り「出ない台本」で残らないことを、`log_history_strict_judges_tests.rs` がこの表を読んで確かめる（8 行目の「出ない台本」の `\b[名前]` は、再生では今のサーフェスに在る箱の名前で確かめる。⑺）。
- アンカーの `unpaired_tag`（14〜16 行目）は、再生が使うのと同じ判定（`areka_sakura::pair_anchors`）の答えを開き・閉じの位置に付けたもので、再生の警告と同じ所に同じ内容で出る。重なった開きが閉じられないまま終わる台本（`\_a[x]あ\_a[y]い`）では、2 つ目の開きに 15 行目・14 行目の順で 2 件付く。`\e`・`\-` の後ろの `\_a` には出さない（再生はそこで読むのをやめるので、開きも閉じも数えない）。
- パラレルの行（18〜22 行目）は、再生が使うのと同じ読み分け（`areka_sakura::read_all`）の答えを付けたもの。読み捨てる命令には、その 1 件だけが付く（ほかの種類の診断は重ならない）。読み捨てる `\_a`・`\-` は、アンカーの対応（14〜16 行目）にも数えない。「流れ」は、`\![parallel]` で始まる台本の全体と、`\![parallel,1]` から `\![parallel,0]` までの区間を指す。

**名前だけ予約した種類**（今は出さない）:

| `kind` | 出すようになるとき | 今の扱い |
|---|---|---|
| `missing_animation` | areka が `\i` に対応した後（今のシェルに無いアニメーション） | `\i[…]` は表の 2 行目の `unknown_tag` で返る |
| `unknown_entity` | areka が `\&` に対応した後（知らない実体参照） | `\&[…]` は表の 2 行目の `unknown_tag` で返る |

## ⑷ 診ていないもの

`check_script` は、台本の字面だけで決まることを診る。誤って「無い」と答えることを避けるため、次は診ない（診断が出なくても、効くとは限らない）。

- **各機能の処理が自分で読む引数**。`\!` は「その名前と第 1 引数を誰かが拾うか」までを診て、拾った後の引数の誤りは診ない。
  - `\![move,…]`・`\![set,zorder,…]`／`\![reset,zorder,…]`・`\![bind,…]`
  - `\![change,ghost|shell|balloon,…]`（`\+`・`\_+` を含む）
  - `\![open,readme|file|browser|explorer|editor|mailer,…]` と `\j[…]`（例: `\![open,readme,種類,名前]` の後ろの引数）
  - `\![execute,install,…]`・更新の 3 つ（`\![updatebymyself]`・`\![update,…]`・`\![updateother,…]`）
  - `\_l[x,y]` の座標
- **`\f` の値の誤り**（`\f[bold,abc]` など）。知らないキーとキーの無い `\f` だけを `unknown_tag` で返す（⑶ の 13 行目）。
- **`%` の変数**（`%username` など）。未対応の名前も診ない。SHIORI が置き換える中身も診ない。
- **台本の字面で決まらないもの**
  - `\![change,shell,…]`・`\![change,ghost,…]`（`\+`・`\_+` を含む）の後ろの `\s`、`\![change,balloon,…]`・`\![change,ghost,…]` の後ろの `\b`（切り替えた先のシェルとバルーンは字面で分からない）。ほかの種類は切替の後ろも診る。
  - 名前の形の `\b[名前]`（その時に表示している絵の中の箱に依る）。
  - 絵やバルーンを持たない話し手での `\s`・`\b`（例: 窓の無い `\p[2]`）。
  - `\![raise,…]` で呼んだ先の台本の中身。
  - 文字そのもの。

あわせて知っておくこと:

- **パラレルの台本は、改行を入れずに渡す**。`sakurascript` は再生の前に CR・LF・NUL を取り除くが、`check_script` は渡された台本をそのまま診る（位置をそろえるため）。パラレルの流れの中の改行は `ignored` に、先頭の `\![parallel]` の前の改行は印の置き場の誤りになるが、`sakurascript` で流すとどちらも起きない。
- **`\e`・`\-` の後ろも診る**。再生はそこで止まるので後ろは再生されないが、書いてある誤りは知らせる。アンカーの対応の崩れ（`unpaired_tag`）だけは別で、後ろの `\_a` には出さない（⑶）。
- **答えは、呼んだ時点のシェルとバルーンに対するもの**。areka は呼ばれた時点のシェルとバルーンの事実を写し取ってから診るので、診ている間にシェルが切り替わっても、答えは写し取った時点のシェルに対するものになる。
- **10 秒の上限に当たる場合がある**。起動の直後で表示の準備がまだ済んでいない間は、済むのを待ってから答える。準備がいつまでも済まないときと、診るのに 10 秒を超えるほど長い台本のときは、⑴ の時間切れ（`NG:areka did not respond within 10 seconds`・`isError: true`）になる。台本の長さの上限は別に置いていない（MCP の本文の上限 4 MiB だけ。超えると HTTP の 413）。

## ⑸ SSP との違い

| 項目 | areka | SSP |
|---|---|---|
| `check_script` | 在る（`tools/list` の 11 本目） | 無い |
| `set_property` | 在る（`tools/list` の 12 本目） | 無い |
| `wait_user_response` | 在る（`tools/list` の 13 本目） | 無い |
| `query_shiori` | 在る（`tools/list` の 14 本目） | 無い |
| 診断の基準 | **areka で**効くかどうか。SSP では効くタグでも、areka が対応していなければ診断が出る（例: `\i[…]`・`\&[…]` は `unknown_tag`、`\![timerraiseother,…]` は `unknown_command`） | — |
| 台本の誤りを知る方法 | 再生する前に `check_script` で知る。再生中の誤りは、`sakurascript`・`raise_event` の `strict` でエラーログへ残す（⑺） | `sakurascript` などの `strict` で、再生中の誤りをエラーログへ残す |
| 種類の名前と文面 | ⑶ のとおり。strict の記録（⑺）も同じ名前と文面 | strict の記録は `[GHOST/Script] surface not found (99999) at position 2 : <その位置から台本の終わりまで>` の形で、areka と違う（⑺ の「SSP の strict との違い」） |

- SSP と同じ 10 本の答えは、独自のツールが増えても変わらない（SSP 向けの道具からは、11 本目から 14 本目が増えたことだけが見える）。

## ⑹ あとからツールを 1 本足す手順

独自のツールを足す spec（`mcp-user-response`・`mcp-shiori-query` など）が触るファイルは次のとおり。SSP と同じ 10 本の表と、そのテストには触らない。

| 区分 | ファイル | すること |
|---|---|---|
| 新規 | `crates/areka-mcp/src/tools/<ツール>.rs`（＋兄弟のテスト） | 定義（`DEFINITION`）・型の付いた引数（`Args`）・詰め替え（`parse`）・help に載せる日本語の 1 行（`SUMMARY_JA`。`<`・`>`・`&` を書かない） |
| 新規 | `crates/areka/src/mcp/<ツール>.rs`（＋兄弟のテスト） | 答えを作る処理（`handle`） |
| 追記 | `crates/areka-mcp/src/tools/mod.rs` | `pub mod`・`ToolCall` の変種と `name` の腕・`OWN_TABLE` の 1 行（表の長さの数も 1 増やす） |
| 追記 | `crates/areka/src/mcp/mod.rs` | `mod`・`dispatch` の腕 1 本（`ghost_name` を解決するなら `resolved!` を通す）と、同じ関数の頭で、送らない時に記録する名前を決める `match` の腕（交代モードで隠れていて台本が順番を待っているゴーストへは送らず、この名前を記録する。台本かイベントを届けるツールは `Some(名前)`、読むだけのツールなどは `None` の並びへ足す） |
| 追記 | `crates/areka-mcp/src/handler.rs` | `INSTRUCTIONS` にツールの名前を足す |
| 追記 | `crates/areka-mcp/src/tools/tools_own_tests.rs`・`tools_own_socket_tests.rs` | 本数（今の本数 → 1 つ増やす）と名前の並び |
| 追記 | `crates/areka-mcp/src/help_snapshot_tests.rs` | help のページの全文の控え 2 つに、ツールの名前と日本語の 1 行 |
| 追記 | `doc/impact-tiers.md` | 「MCP の道具の段の表」の 1 行（`tools_impact_doc_tests.rs` が登録と比べる）。台本を再生させるツールなら「出どころの呼び名」の表にも 1 行 |
| 追記 | `doc/ssp-mcp/areka-tools.md`（この文書） | ツールの節 |
| 触らない | `TABLE`・`entrances`・`tools_tests.rs`・`tools_socket_tests.rs`・`registry.rs`・`bridge.rs`・`help.rs`・`dispatch.rs`・`server.rs` | — |

- 登録の順は `TABLE` の 10 行 → `OWN_TABLE` の行で、これがそのまま `tools/list` の並びになる。`all_entrances` も help も `OWN_TABLE` の同じ行を読むので、名前を手で 2 か所に書く所は無い。
- 名前が SSP の 10 本と重なると 10 本の側が置き換わる。`tools_own_tests.rs` の名前の重複 0 の検査が赤で知らせる。
- `ToolCall` に変種を足すと、`dispatch` の 2 つの網羅の `match` がコンパイルで足し忘れを知らせる。

## ⑺ strict の記録

`sakurascript` に `strict: true` を付けて台本を流すか、`raise_event` に `strict: true` を付けてイベントを送りゴーストが台本を返すと、areka はその台本を再生しながら、再生が誤りに当たるたびにエラーログへ記録を 1 件ずつ残す。記録は `get_log`（`log_type=error`）で読む。`check_script` が再生の前に字面で診るのに対し、こちらは実際に再生した所で当たった誤りを残す。

### 答えの文

| ツール | 場合 | 答えの本文（`isError`） |
|---|---|---|
| `sakurascript` | `strict` 真で受け付けた | `OK:strict errors will be recorded to the error log. Check them later with get_log tool (log_type=error, since_id=<n>)`（`false`） |
| `sakurascript` | `strict` 偽・省略で受け付けた | `OK`（`false`） |
| `raise_event` | `strict` 真で、ゴーストが台本を返した | 1 行目 `OK:the ghost returned a script and it is being played. strict errors will be recorded to the error log. Check them later with get_log tool (log_type=error, since_id=<n>)`、続けて `Script: <台本>` の行 |
| `raise_event` | `strict` 偽・省略で台本が返った・台本が返らなかった | `strict` を付けないときと同じ（`OK:the ghost returned a script and it is being played.` と `Script: ` の行、または `OK:the ghost returned no script.`） |
| どちらも | 受け付けない・ゴーストが居ない・答えの前にゴーストが降りた など | 今までの `NG:` のまま（記録も残らない） |

- `<n>` は 10 進の数で、台本を送る前にログで最後に振られた番号（エラーに限らない全種類の通しの番号。何も無ければ 0）。再生が終わった後に `get_log` を `log_type=error`・`since_id=<n>` で呼ぶと、その台本の strict の記録が全部入る（同じ間に出たほかの記録も混じる）。

### 記録すること

- 再生が実際に通った所で当たった誤り 1 件につき 1 件。種類は ⑶ の 7 つで、種類の名前と文面は ⑶ の表と 1 字も違わない。名前だけ予約した 2 つ（`missing_animation`・`unknown_entity`）は出さない。
- 誤りに 1 つも当たらなければ記録は 0 件（答えは上の表のまま）。
- 台本が次の 5 つをすべて満たすとき、残る記録は、同じ台本を受け付けた時点で `check_script` に渡したときの診断と同じ集まりになる（種類・位置・綴り・文面・順が同じ。パラレルの区間を持つ台本では、順だけは違うことがある。下の「記録の順」）。
  - 中でシェル・バルーン・ゴーストを切り替えない。
  - `\e`・`\-` の後ろに誤りを持たない。
  - 翻訳（`OnTranslate`）で書き換わらない。
  - 最後まで再生される。
  - 名前の形の `\b[名前]` で、箱が見つからない箇所を持たない。
- `check_script` が診ない名前の形の `\b[名前]`（⑷）も、再生で今の絵に箱が見つからなければ `missing_balloon` で記録する。
- 翻訳を通った台本は、翻訳の後の台本を strict のまま再生し、位置も翻訳の後の台本に対して数える（書き換わらなかった台本では、渡した台本の位置と同じ）。

### 記録の形

`get_log` の 1 行は次の形。

```
#<番号> <日時> [Error] <ゴースト名> : <kind> <start>-<end> <message>: <text> point="<点>"
```

例（今のシェルに surface 99999 が無いゴーストに `\s[99999]\x` を流した場合）:

```
#41 2026/10/30 12:00 [Error] 窓際のぱすたさん : missing_surface 0-9 no such surface in the current shell; playback does not change the surface: \s[99999] point="SurfaceAbsent"
#42 2026/10/30 12:00 [Error] 窓際のぱすたさん : unknown_tag 9-11 areka does not know this tag; playback drops it: \x point="ReadUnknownTag"
```

- 表示の語は `Error`。名は台本を再生しているゴーストの名前で、`get_active_ghost_list` が返す値と同じ（`get_log` の `ghost_name` で絞り込むと当たる）。記録は tracing の target `areka::log::error` へ書く。
- `<start>`・`<end>` は再生した台本の先頭を 0 とした文字の数（⑵ と同じ数え方）。`<text>` は該当箇所の綴りそのまま。
- 文面はどれも `:` を含まないので、最初の `: ` までが「種類 位置 文面」、その後ろから最後の ` point="` の手前までが綴り。
- `point` の欄は、下の検出点の表の「点」の名前。
- 本文は 4,096 文字で切られ、末尾に ` ...(truncated)` が付く（とても長い綴りのとき。`point` の欄も切られて落ちる）。`<end>` は切られても元の位置を示す。

### 記録しないこと

- `strict` が偽か省略の台本。
- `NG:` で答えたとき（受け付けない・ゴーストが居ない・答えの前にゴーストが降りた）。
- `raise_event` で、ゴーストが台本を返さなかった・空白だけの台本を返した・イベントを受け付けなかった・送れなかったとき。
- 再生されなかった所の誤り: `\e`・`\-` の後ろと、別の台本・利用者の操作・終了などで途中で打ち切られた後ろ。打ち切られる前に残した記録は消えない。
- 止まったパラレルの流れの、まだ進んでいなかった所の誤り（ゴーストを降ろすと、流れは途中でも止まる）。主のトークが開く印に着く前に終わって、始まらなかった区間の誤りも記録しない。
- strict の台本の中から呼ばれて始まった別の台本（`\![raise,…]` に返った台本など）。記録は strict で受け付けたその台本だけ。
- 窓の無いゴースト（表示の準備に失敗し、記録だけで動いている）での、無い surface・無いバルーン。ほかの種類は記録する。
- `strict` の有無で、台本の再生のしかた・`script` の種類の記録・再生の側が今出している警告の記録は変わらない。

### `[SYSTEM]` の記録との見分け

再生の側は、`strict` に関わらず、一部の誤りを警告としてエラーログに残す（名は `[SYSTEM]`）。同じ誤りが strict の記録と `[SYSTEM]` の記録の両方に出ることがある。strict の記録だけを読むには、`get_log` の `ghost_name` にゴーストの名前を渡して絞る。

### `ignored` について

`ignored` の記録は 2 通りある。`FontIgnored` は、areka がまだ対応していないもので、台本の誤りではない。`ParallelTagIgnored` と `ParallelMarkMisplaced` は、パラレルの流れの決まりで効かない所に書いたもので、台本を直す。まだ対応していないものだけを除いて読みたいときは、`point` の欄が `FontIgnored` の記録を外す。

### 切替の後ろの `\s`・`\b`

areka のシェル・バルーンの切替は、台詞の切れ目まで待ってから効く。同じ台本の中で切り替えた後ろの `\s`・`\b` は、再生でも切替が効く前に届けば切替の前のシェル・バルーンで扱われ、記録もそれで確かめる。切替が効いた後に届いたものは、切替の後のシェル・バルーンで確かめる。どちらも、再生が実際に使う定義と同じものに照らす。

### 記録の順

記録は再生が誤りに当たった順（台本の順）に並ぶ。ただし、次の段落のパラレルの区間の誤りのほか、名前の形の `\b[名前]` で箱が見つからない記録（`BalloonBoxMissing`）は、文字の層が表示の時に決めるので、ほかの記録との前後が台本の順と違うことがある。どの記録にも位置が付くので、位置で並べ直せる。

パラレルの区間（`\![parallel,1]` から `\![parallel,0]` まで）の誤りは、その区間の流れが誤りの所まで進んだ時に記録される。区間の中に待ちがあれば、閉じる印より後ろの誤りが先に記録されることがあり、区間の残りは主のトークが終わった後にも記録される。始まらない区間（当てるタグが 1 つも無い区間）の誤りは、主のトークの誤りと一緒に台本の順に記録される。

### SSP の strict との違い

SSP の欄は [survey.md](survey.md) 8 節の実測（2026-10-29）。

| 項目 | areka | SSP |
|---|---|---|
| 本文の形 | `<kind> <start>-<end> <message>: <text> point="<点>"`（⑶ の種類と文面） | `[GHOST/Script] surface not found (99999) at position 2 : <その位置から台本の終わりまで>` |
| 表示の語・名・位置の数え方 | `Error`・ゴースト名・文字の数 | 同じ |
| 知らないタグ（`\y` など） | `unknown_tag` として記録する | 記録しなかった |
| 答えの `since_id=<n>` | 全種類の通しの最後の番号 | エラーログの最後の番号（どちらで読んでも、その台本の記録の読み落としは無い） |
| 呼んだ先の台本（`\![raise,…]` に返った台本など） | 記録しない | 測っていない |
| 同じ台本の中の切替の後ろの `\s`・`\b` | 切替が効く前に届いたものは、切替の前のシェル・バルーンで確かめる | 測っていない |

### 検出点の表

再生の側で strict の記録を書く所の全部。列「点」は記録の `point` の欄と同じ綴り。この表は `log_history_strict_judges_tests.rs` が読み、実装の検出点の一覧と名前の集まり・数が同じこと、各行の赤の台本でその点の記録がちょうど 1 件、緑の台本で 0 件であることを確かめる。

<!-- strict-points:begin -->

| 点 | 種類 | 層と分岐 | 記録する条件 | 赤の台本 | 緑の台本 |
|---|---|---|---|---|---|
| ReadUnknownTag | `unknown_tag` | 台本の解釈: `compile_strict` の命令の頭（読みの印 `UnknownTag`） | 再生がその命令に届いた | `\x` | `\e` |
| ReadUnclosed | `unreadable_argument`（閉じていない） | 同（印 `Unclosed`） | 同 | `\s[0` | `\s[0]` |
| ReadDefaulted | `unreadable_argument`（既定の値へ落とす） | 同（印 `ArgumentDefaulted`） | 同 | `\_w[abc]` | `\_w[500]` |
| CommandUnhandled | `unknown_command` | 台本の解釈: `GenericCommand`・`Move` の腕（`\!` の受け取り手の台帳 `consumer_of` が None）、または命令の頭（読みの印 `ReservedCommand`） | 同 | `\![nosuch]` | `\![open,readme]` |
| ChoiceTimeoutUnreadable | `unreadable_argument`（既定の値へ落とす） | 台本の解釈: `GenericCommand` の腕（`parse_choice_timeout` が `Unreadable`） | 同 | `\![set,choicetimeout,abc]` | `\![set,choicetimeout,5000]` |
| CharCodeDropped | `unreadable_argument`（出せない文字の番号） | 台本の解釈: `CharCodeDropped` の腕（読み手が `\_u[…]`・`\_m[…]` の番号を捨てた） | 同 | `\_u[0]` | `\_u[0x3000]` |
| FontIgnored | `ignored` | 台本の解釈: `Font` の腕（文字の層の `classify_font_tag` が受け取るだけ） | 同 | `\f[sub,1]` | `\f[bold,1]` |
| FontUnknownKey | `unknown_tag` | 同（知らないキー・キーなし） | 同 | `\f[colour,red]` | `\f[color,red]` |
| AnchorReopened | `unpaired_tag`（新しい開き） | 台本の解釈: `Anchor` の腕（`pair_anchors` が `Reopened`） | 同 | `\_a[x]あ\_a[y]い\_a` | `\_a[x]あ\_a\_a[y]い\_a` |
| AnchorUnclosed | `unpaired_tag`（閉じが無い） | 同（`Unclosed`） | 同 | `\_a[x]` | `\_a[x]あ\_a` |
| AnchorStrayClose | `unpaired_tag`（開いていない所の閉じ） | 台本の解釈: `AnchorEnd` の腕（`StrayClose`） | 同 | `\_a` | `\_a[x]あ\_a` |
| SurfaceUnresolved | `missing_surface` | 表情: `SerikoSink::emit_with` の `Emote`（解決器が `Unresolved`） | 合図が配られた・話し手のスコープにシェルが在る | `\s[-2]` | `\s[-1]` |
| SurfaceAbsent | `missing_surface` | 同（数が今のシェルの ID に無い） | 同 | `\s[99999]` | `\s[0]` |
| BalloonInvalid | `missing_balloon` | 表情: `SerikoSink::emit_with` の `BalloonSurface`（`resolve_balloon_key` が `Invalid`） | 合図が配られた・話し手のスコープにバルーンが在る | `\b[-2]` | `\b[-1]` |
| BalloonAbsent | `missing_balloon` | 同（ID が今のバルーンに無い） | 同 | `\b[99]` | `\b[0]` |
| BalloonBoxMissing | `missing_balloon` | 文字の層: `route_select`（名前の形の `\b[名前]` の箱が今のサーフェスに無い・空回しの写しでない） | UI が合図を捌いた | `\b[無い箱]` | 今のサーフェスに在る箱の名前 |
| ParallelTagIgnored | `ignored`（パラレルの流れで効かないタグ） | 台本の解釈: 読み分け（`read_all`）が `Discard(Tag)` | 再生がその命令に届いた | `\![parallel,1]あ\![parallel,0]` | `\![parallel,1]\s[0]\![parallel,0]` |
| ParallelMarkMisplaced | `ignored`（効かない位置の印） | 同（`Discard(MarkMisplaced)`） | 同 | `あ\![parallel]` | `\![parallel,1]\s[0]\![parallel,0]` |
| ParallelNestedOpen | `unpaired_tag`（区間の中の開く印） | 同（`Discard(NestedOpen)`） | 同 | `\![parallel,1]\![parallel,1]\![parallel,0]` | `\![parallel,1]\s[0]\![parallel,0]` |
| ParallelStrayClose | `unpaired_tag`（区間の外の閉じる印） | 同（`Discard(StrayClose)`） | 同 | `\![parallel,0]` | `\![parallel,1]\s[0]\![parallel,0]` |
| ParallelMarkUnreadable | `unreadable_argument`（読めない印） | 同（`Discard(MarkArgument)`） | 同 | `\![parallel,2]` | `\![parallel,1]\s[0]\![parallel,0]` |

<!-- strict-points:end -->

誤りを見つけるが、strict の記録は書かない所（同じ誤りを上の点が先に記録するか、台本の誤りでないもの）:

| 分岐 | 書かない理由 |
|---|---|
| seriko 本体 `handle_message` の `Unresolved`・`BalloonResolve::Invalid` の `error!` | 同じ解決器で `SurfaceUnresolved`・`BalloonInvalid` が記録済み |
| 表示の層 `apply_show` の「合成失敗」（`presenter/show.rs`） | 同じ ID の集まりで `SurfaceAbsent`・`BalloonAbsent` が記録済み |
| 文字の層 `apply_font_args` の `warn!` | 同じ分類で `FontIgnored`・`FontUnknownKey` が記録済み |
| `compile` の除外の腕（`Raw` の `debug!`） | 読みの印で `ReadUnknownTag`・`ReadUnclosed` が記録済み |
| seriko の `log_shell_fallback`（切替で今の面が無い） | 台本の誤りでない（切替の戻り先） |
| seriko の `log_balloon_fallback`（切替で頼んだ面が無い） | 台本の誤りでない（切替の戻り先） |
| seriko の `log_balloon_missing`（`\b[ID]` の面が今のバルーンに無い） | 同じ ID の集まりで `BalloonAbsent` が記録済み |
| seriko の知らないシェル系の合図 | 到来しない守りの枝 |
| 表示の層の装着前の宛先（`presenter/show.rs`） | 台本の誤りでない |
| `\f` の値の誤り（`BadValue`） | `check_script` と同じく診ない |

## ⑻ `set_property` の引数と結果

名前を指定して、宛先のゴーストの値を 1 つ書く。`get_property` の対になる書きの口で、書いた値は `get_property` で読み返せる。書いてよい名前かどうかは areka の値の置き場（sylphya）の鍵の表が決め、MCP の側では名前で許したり断ったりしない。

- **areka の根拠**: 定義・引数・層の名前は `crates/areka-mcp/src/tools/set_property.rs`、答えを作る処理は `crates/areka/src/mcp/set_property.rs`、書いてよいかの判断と断りの理由は `crates/areka-sylphya/src/keytable.rs`（`KEY_TABLE`・`rule_of`）と `crates/areka-sylphya/src/kvs.rs`（`Kvs::set`）。ツールチップの文字だけは、鍵の表より先に `crates/areka-sylphya/src/set_handler.rs` の受け手（`SetHandler`）が受けるか断るかを決め、断りの理由も返す。
- **文面の正本**: 下の答えの表が正本で、`crates/areka/src/mcp/set_property.rs` の文はこれを写したもの。兄弟のテスト（`set_property_tests.rs`）がこの表を読み、写しの答えと突き合わせる。

### 引数

| 名前 | 型 | 必須 | 意味 |
|---|---|---|---|
| `property_name` | 文字列 | 必須 | 書く名前（`get_property` と同じ名前）。手直しせずに値の置き場へ渡す（空の文字列もそのまま渡し、その結果で答える） |
| `value` | 文字列 | 必須 | 書く値。空の文字列は空の値として書く（値を消す操作にはしない） |
| `layer` | 文字列 | 任意 | 書く層。`app`・`ghost`・`shell`・`balloon` のどれか。省くか `null` なら `ghost` |
| `ghost_name` | 文字列 | 任意 | 宛先のゴースト（`get_property` と同じ意味）。省くと最も後に起きた席 |

### 答えの文

列「本文」の `<layer>` は書いた層の名前（`layer` の 4 つのどれか）。「断った」の理由は、値の置き場が断ったと分かった後に、公開の鍵の表（`rule_of`）を引き直して読む（判断ではなく説明）。

<!-- set-property-answers:begin -->

| 場合 | isError | 本文 |
|---|---|---|
| 書けた | false | `OK:written to the <layer> layer` |
| 断った・運行の命令として予約された名前 | true | `NG:this property cannot be written by name (reserved as a runtime command)` |
| 断った・areka の中の決まった書き手だけが書く名前 | true | `NG:this property cannot be written by name (only areka itself writes it)` |
| 断った・書けない正準の語彙 | true | `NG:this property cannot be written by name (a canonical name that cannot be set)` |
| 断った・理由が引けない | true | `NG:this property cannot be written by name` |
| エイリアスの表を書けた | false | `OK:written to the app layer; aliases take effect from the next start` |
| エイリアスの表の行を断った | true | `NG:alias rows refused: <行> (<理由>); …` |
| エイリアスの表は環境変数が置き換えている | true | `NG:the alias table is overridden by <変数名>; nothing was written` |
| 表示倍率の値の誤り | true | `NG:areka.scaling.shell must be an integer from 25 to 400 (digits only, without sign, spaces, leading zeros or %); nothing was written` |
| 連携の値の誤り | true | `NG:areka.scaling.balloonsync must be true or false (lower case); nothing was written` |
| 表示倍率の 2 つの名前をほかの層へ書いた | true | `NG:this property can be written only to the ghost layer; nothing was written` |
| 残す日数の値の誤り | true | `NG:areka.log.keepdays must be an integer from 1 to 9999999999 (digits only, without sign, spaces or leading zeros); nothing was written` |
| 残す日数をほかの層へ書いた | true | `NG:this property can be written only to the app layer; nothing was written` |
| 「話すときに手前に出る」の値の誤り | true | `NG:areka.window.raiseontalk must be true or false (lower case); nothing was written` |
| 「話すときに手前に出る」をほかの層へ書いた | true | `NG:this property can be written only to the ghost layer; nothing was written` |
| ツールチップの文字をほかの層へ書いた | true | `NG:this property can be written only to the ghost layer; nothing was written` |
| ツールチップのスコープが 0 以上の整数でない | true | `NG:the scope must be a non-negative integer; nothing was written` |
| ツールチップの当たり判定名が空 | true | `NG:the region name is empty; nothing was written` |
| ツールチップの番号が定義リストの範囲の外 | true | `NG:no tooltip definition at this index; nothing was written` |
| 書けなかった | true | `NG:failed to write the property` |
| 控えた | true | `NG:areka is running read-only; nothing was written` |
| 実行系が無い | true | `NG:Property system is not available` |
| 引数の誤り | — | JSON-RPC の `-32602`（理由の文の例 `argument layer must be one of app, ghost, shell, balloon`） |
| 宛先の誤り | true | `NG:Specified ghost is not active`・`NG:Cannot find active ghost from specified name`（⑴ と同じ） |
| 時間切れ | true | `NG:areka did not respond within 10 seconds` |
| 終了の途中 | true | `NG:areka is shutting down` |
| ゴーストが替わった | true | `NG:Specified ghost is not active` |

<!-- set-property-answers:end -->

- **書けた**: 値が次の起動で残るかどうかは添えない（それは鍵の表の住み場所が決める）。次の起動まで残る名前（表示倍率の 2 つ・`areka.window.raiseontalk`・`areka.log.keepdays`・エイリアスの 3 つ）へ書けたときは、`get_log` の `status` に影響の記録が 1 件残る（`event="tool_impact"`・`impact="medium"`・`by="mcp:set_property"`・欄 `ghost`・`layer`・`property_name`・`value`）。時間切れやゴーストの切り替えなどで答えが「書けた」にならなくても、書けていれば残る。メモリーにだけ書く名前では残らない。
- **断った**: 何も書かない。断った名前と問い手（宛先のゴーストの `shiori` のフォルダ）の分かる warn の記録が、値の置き場の側に全体でちょうど 1 件残る。MCP の側では重ねて記録しない。理由が引けない（値の置き場は断ったのに、鍵の表を引き直すと書ける名前になっている食い違い）ときだけ、MCP の側が error の記録を 1 件残す（`event = "mcp_set_property_reason_missing"`）。
- **表示倍率の 2 つの名前**（`areka.scaling.shell`・`areka.scaling.balloonsync`）: `ghost` の層へだけ書ける。層と値を書く前に確かめ、合わなければ何も書かずに断り、warn の記録を 1 件残す（`event = "mcp_set_property_scaling_refused"`・欄 `ghost`・`property_name`・`layer`・`value`）。書けた・書けなかった・控えたの答えはほかの名前と同じ。
  - `areka.scaling.shell`: そのゴーストの表示倍率（％）。値は 25〜400 の整数の文字で、半角の数字だけを書く（空白・符号・先頭の 0・`%` は付けない）。覚えていなければ `100`。
  - `areka.scaling.balloonsync`: 「バルーンも連携する」。値は `true` か `false`（小文字だけ）。覚えていなければ `true`。
  - 書けたときは、動いているゴーストの窓の大きさと位置をその場で変える（起動し直しは要らない）。次の起動でも残る。
  - 表示倍率が 100% を超える値は、窓の居る画面の拡大率との掛け算が 400% を超えないように、画面ごとに下げて描く（覚えた値は変えない）。`get_property` は覚えた文字をそのまま返し、覚えていなければ既定を返す。
- **記録を残す日数**（`areka.log.keepdays`）: ログのファイルを何日分残すか。`app` の層へだけ書けるので、`layer` に `app` を指定する（省くと `ghost` になり、断られる）。
  - 値は 1〜9999999999 の整数の文字で、半角の数字だけを書く（空白・符号・先頭の 0 は付けない）。覚えていなければ `get_property` は `7` を返す。
  - 層、値の順に確かめ、合わなければ何も書かずに断り、warn の記録を 1 件残す（`event = "mcp_set_property_log_keep_refused"`・欄 `ghost`・`property_name`・`layer`・`value`）。areka が読み取りだけで走っていても、この 2 つの断りを先に答える。書けた・書けなかった・控えたの答えはほかの名前と同じ。
  - 宛先のゴーストによらず、areka 全体で 1 つの値として覚え、次の起動でも残る。書いたときにはログのファイルは消えず、次の起動か日付が変わったときに、新しい日数で古いファイルが消える。
  - `app` の層の値を覚えるゴーストが 1 体も居なければ（検査用の入口で起動したゴーストだけのとき）「書けなかった」と答え、warn の記録を 1 件残す（`event = "mcp_set_property_log_keep_unavailable"`・欄 `ghost`・`property_name`・`value`）。
- **話すときに手前に出る**（`areka.window.raiseontalk`）: そのゴーストが話し始めたときに窓を手前に出すか。`ghost` の層へだけ書ける。
  - 値は `true` か `false`（小文字だけ）。覚えていなければ `get_property` は `true` を返す。
  - 層、値の順に確かめ、合わなければ何も書かずに断り、warn の記録を 1 件残す（`event = "mcp_set_property_raise_on_talk_refused"`・欄 `ghost`・`property_name`・`layer`・`value`）。書けた・書けなかった・控えたの答えはほかの名前と同じ。
  - 書けたときは次の台詞から効き、開いている設定の窓の表示も替わる。次の起動でも残る。
- **ツールチップの文字**（`currentghost.seriko.tooltip.scope(ID).textlist(当たり判定名).text` と `currentghost.seriko.tooltip.scope(ID).textlist.index(ID2).text`）: 当たり判定の上に出す説明の文字を替える。`ghost` の層へだけ書ける。
  - 空の文字列を書くと、その説明を消す。当たり判定名で書いたときは、説明がまだ無ければ足す。
  - 断ったときの警告は、値の置き場の側に 1 件だけ残る（`event = "property_set_rejected"`・欄 `asker`・`key`・`reason`）。書こうとした文字は記録しない。
  - ファイルには保存しない。シェルを読み込み直すと、`surfaces.txt` の内容に戻る。
  - areka が読み取りだけで走っていても書ける（ファイルに書かないので、控えない）。
- **書けなかった**: 値の置き場の側が理由つきの記録（error か warn）を 1 件残すので、MCP の側では記録しない（残す日数を覚えるゴーストが居ないときだけは、上のとおり MCP の側が残す）。
- **控えた**: areka が読み取りだけで走っているので書かなかった。値の置き場の側は debug の記録しか残さないので、MCP の側が warn の記録を 1 件残す（`event = "mcp_set_property_withheld"`・欄 `ghost`・`property_name`・`layer`）。ファイルには書かないが、その起動の間は `get_property` が控えた値を返す。
- **実行系が無い**: 宛先のゴーストに値の実行系が無い。warn の記録を 1 件残し、何も書かない。
- **引数の誤り**: `property_name`・`value` が無い・型が文字列でない・`layer` が決まった値のどれでもないとき。areka の本体へ届かず、何も書かない。
- **ゴーストが替わった**: 宛先を解いてから書きの結果が届くまでの間に、起動中のゴーストが替わった。「書けた」とは答えない。
- 答えはどの場合も 1 回の呼び出しにちょうど 1 回。

### 層ごとの寿命と見え方

- `app`: すべてのゴーストから見える値。ゴーストを切り替えた後の `get_property` でも返り、areka を終えるまで残る。
- `ghost`・`shell`・`balloon`: 宛先のゴーストの問い手の値。別のゴーストを宛先にした `get_property` の答えは変えない。宛先のゴーストの再読み込みか切り替えで消える。
- 上の寿命は、今の鍵の表で名前で書ける名前（自由な名前・揮発の住み場所）のもの。

### 重ねて読むことと読み返し

`get_property` は層を重ねて読み、上の層（`balloon` → `shell` → `ghost` → `app` の順で前の層）の値が勝つ。書いた層より上の層に同じ名前の値があると、`get_property` は上の層の値を返す。`set_property` の答えは、そのときも書いた層を示したまま。

### 書ける名前と覚える名前

どの名前を名前で書いてよいか、書いた値をどこに住まわせ次の起動まで覚えるかは、値の置き場の鍵の表が決める。今の表で名前で書けるのは揮発の住み場所の自由な名前と、表示倍率の 2 つの名前と、`areka.window.raiseontalk` と、`areka.log.keepdays` と、エイリアスの 3 つの名前だけ。揮発の名前のほかは、どれも覚える値のファイルに住み、次の起動でも残る。そういう名前を作るのは、その名前を持つ側が鍵の表の行を変える仕事になる。ツールチップの文字の 2 つの名前は、鍵の表では書けない名前のままで、表より先に受け手が受ける。

### 途中で起きること

- **時間切れで答えた後も書かれうる**: 10 秒で `NG:areka did not respond within 10 seconds` と答えた後も、areka が受け取った書きはそのまま書く（取り消しの仕組みは無い）。
- **同じゴーストの再読み込みの途中**: 再読み込みの前後で宛先は同じゴーストのままなので、「ゴーストが替わった」とは答えない。古い値の置き場が止まっていれば `NG:failed to write the property`、止まる前に書けば「書けた」と答えた値が再読み込みで消える（`ghost` などの層の寿命のとおり）。
- **切り替えや終了の途中の書き**: 受け付けた書きは、ゴーストを降ろすとき、その値の置き場が閉じる前に済ませる（3 秒まで待つ。超えた分は書かれず、記録に `outside_writes_abandoned` の警告が残る）。そのため `NG:Specified ghost is not active` や `NG:areka is shutting down` と答えても、値は書かれていることがある。

### SSP との違い

| 項目 | areka | SSP |
|---|---|---|
| `set_property` | 在る（areka 独自のツール） | 無い |
| 書いてよい名前 | areka の値の置き場の鍵の表が決める。書けない名前は `NG:` と理由で答える | — |
| 書いた値の読み返し | `get_property` で読み返せる（層を重ねて読む） | — |

## ⑼ `wait_user_response` の引数と結果

利用者がゴーストへ返した応答を、古い順に返す。応答は、`\q`・`\_a` の選択肢とアンカーの答え（`choice`・`anchor`）と、ゴーストへのマウスの操作（`click`・`double_click`・`wheel`・`drag`・`move`）の 7 種別。まだ合う応答が無ければ、指定した時間まで待つ。`sakurascript` でゴーストに問わせ、このツールで利用者の答えを受け取れば、答えで次の手を決められる。マウスの出入り（Hover）は履歴に積まない。

- **areka の根拠**: 定義・引数・検査・待つ時間の上限は `crates/areka-mcp/src/tools/wait_user_response.rs`、答えの書式・待ちの置き場は `crates/areka/src/mcp/wait_user_response.rs`、履歴の置き場と上限は `crates/areka-input/src/user_response.rs`。
- 宛先は **`ghost_name` を省くと全ゴースト**（ほかの独自のツールのように「最も後に起きた席」へは絞らない）。

### 引数

| 名前 | 型 | 必須 | 意味 |
|---|---|---|---|
| `kinds` | 文字列の配列 | 任意 | 読む種別。`choice`・`anchor`・`click`・`double_click`・`wheel`・`drag`・`move` のどれか。省くか空なら全種別。知らない名前は JSON-RPC の `-32602`（`argument kinds items must be one of choice, anchor, click, double_click, wheel, drag, move`） |
| `ghost_name` | 文字列 | 任意 | このゴーストの応答だけを返す（ゴースト名か、ルートのフォルダのフルパス）。省くと全ゴースト。動いていないゴーストの名前は `NG:Cannot find active ghost from specified name`（⑴ と同じ） |
| `since_id` | 整数 | 任意 | この番号より大きい番号の応答だけを返す。省くと 0 |
| `max_count` | 整数 | 任意 | 返す最大の件数。多いときは**新しい側**から数えて残す |
| `wait_ms` | 整数 | 任意 | 合う応答がまだ無いときに待つ時間（ミリ秒）。省くと 8000。8000 を超える値は 8000 に丸める。0 なら待たない |

負の `since_id`・`max_count`・`wait_ms` は JSON-RPC の `-32602`（`argument <名前> must not be negative`）。

### 答えの形

本文は CRLF 区切りの行で、1 行目は `latest_id=N missed=true|false`。

- `latest_id`: 履歴の最新の通し番号（まだ何も積んでいなければ 0）。種別や `ghost_name` で絞る前の、履歴全体の番号。
- `missed`: 選んだ種別のどれかで、`since_id` より後の記録が履歴の上限で捨てられたことがあれば `true`。`true` のとき、読む前に古い記録が消えている。
- 2 行目からは記録 1 件が 1 行で、番号の昇順（古い順）: `#<id> <時刻> [<種別>] <ゴースト名> : <詳細>`。
- 合う記録が無いまま待ちの期限が来たとき（待たない指定の 0 件のときも）の 2 行目は `(no responses)`。`max_count` が 0 で合う記録があるときも、記録 0 件の同じ答え。

時刻は協定世界時の `YYYY-MM-DDTHH:MM:SSZ`（例 `2026-12-08T03:04:05Z`）。**`get_log` の時刻（現地時間・`2026/10/30 12:00` の形）とは形も時間帯も違う**。

詳細は種別ごとに次の欄を、この順で空白区切りに並べる。文字列の値は `"` で囲み、`\`・`"`・CR・LF・TAB を `\\`・`\"`・`\r`・`\n`・`\t` に逃がすので、1 行に収まる。

| 種別 | 詳細 |
|---|---|
| `choice`・`anchor` | `scope=<N> to_ghost=<true\|false> id="…" text="…" refs=["…","…"]`。`to_ghost` は答えを SHIORI へ送ったか（`script:` の選択肢だけが `false`）。`text` は選択肢のラベル、またはアンカーの範囲の文字。引数の数が 32 を超えたときは行の末尾に ` refs_truncated=<捨てた数>` が付く |
| `click` | `scope=<N> x=<X> y=<Y> button=<left\|right\|middle\|x1\|x2> region="…"\|none second_of_double=<true\|false>` |
| `double_click` | `scope=<N> x=<X> y=<Y> button=<left\|right> region="…"\|none` |
| `wheel` | `scope=<N> x=<X> y=<Y> delta=<D> region="…"\|none` |
| `drag` | `scope=<N> x=<X> y=<Y> edge=<start\|end>` |
| `move` | `scope=<N> x=<X> y=<Y> region="…"\|none` |

### 上限

- 履歴は**種別ごと**に、最大 256 件・文字列の項目の UTF-8 の長さの合計で最大 256 KiB（262,144 バイト）。どちらかを超えると、その種別の古い記録から捨てる（その種別の最新の 1 件は残す）。
- 文字列の 1 項目（ゴースト名・`id`・`text`・`refs` の各要素・`region`）は 1,024 字まで。超えると切って ` ...(truncated)` を付ける。`refs` は 32 件まで。
- 待つ時間の上限は 8 秒（返事の待ちの 10 秒より 2 秒以上短くして、待ちの期限が先に来るようにしてある）。

### 取りこぼしの知らせ

`missed=true` は、いま読もうとしている範囲（`since_id` より後・選んだ種別）の記録が、読む前に上限で捨てられたことを示す。全部を取りこぼしなく読みたいときは、`since_id` を進めながら呼び、`missed=true` が返ったら一部が欠けたと扱う。`missed` は `ghost_name` では絞らない。選んだ種別で `since_id` より後の記録が捨てられていれば、どのゴーストの記録であっても `true` になる。

### 例

```
sakurascript: \0\_q選んでね\n\q[はい,script:]\q[いいえ,script:]\_q\e
wait_user_response: {"kinds":["choice"],"since_id":<呼ぶ前の latest_id>,"wait_ms":8000}
```

`sakurascript` で `\q[はい,script:]\q[いいえ,script:]` を出し、続けて `wait_user_response` で利用者の選択を待つ。`script:` の選択肢の答えは areka の履歴にだけ記録し、ゴーストへは送らないので、ゴーストは反応しない。利用者が「はい」を選ぶと、次のような答えが返る。

```
latest_id=12 missed=false
#12 2026-12-08T03:04:05Z [choice] 窓際のぱすたさん : scope=0 to_ghost=false id="…" text="はい" refs=[]
```

`since_id` に渡す番号は、台本を送る前に `wait_ms=0` で呼んで得た `latest_id`。

### 使うときの注意

- **`max_count` が結果を切ると、古い側が落ちる**。返した最後の記録の番号でなく、`latest_id` を次の `since_id` にそのまま渡すと、切って返さなかった古い記録を飛ばす。取りこぼしたくないときは `max_count` を付けないか、返った最後の行の `#<id>` を次の `since_id` にする。
- `latest_id` は絞り込みの前の履歴全体の番号なので、`kinds`・`ghost_name` で絞ったときも、合う記録が無い答えでも進んでいることがある。
- 待っている間に答えが返ったら、待たずにすぐ返す。期限までに合う記録が積まれなければ `(no responses)` で返す（`isError` は `false`）。
- 時刻は協定世界時。`get_log` と突き合わせるときは時間帯を合わせる。

### SSP との違い

| 項目 | areka | SSP |
|---|---|---|
| `wait_user_response` | 在る（areka 独自のツール） | 無い |
| 時刻の形 | 協定世界時 `YYYY-MM-DDTHH:MM:SSZ` | — |

## ⑽ `query_shiori` の引数と結果

ゴーストへ、データを添えて SHIORI のイベントを送り、応答のヘッダに入ったデータを受け取る。渡したデータは `X-MCP-PassThru-<名前>` というヘッダで要求に付き、ゴーストも `X-MCP-PassThru-` で始まるヘッダでデータを返す。このヘッダは正典に無い areka の独自拡張で、答えられるのは対応する辞書を書いたゴーストだけである。対応していないゴーストでは `headers=0` になる。ゴーストが台本も返すと、`raise_event` と同じ規則で再生される。

- **areka の根拠**: 定義・引数・答えの本文は `crates/areka-mcp/src/tools/query_shiori.rs`、断る文と答えの振り分けは `crates/areka/src/mcp/query_shiori.rs`、組の検査は `crates/areka-kanade/src/pass_thru.rs`。

### 引数

| 名前 | 型 | 必須 | 意味 |
|---|---|---|---|
| `event` | 文字列 | 必須 | SHIORI のイベント名（例 `OnAgentQuery`） |
| `references` | 文字列の配列 | 任意 | Reference0 から順の値 |
| `passthru` | 文字列を値に持つオブジェクト | 任意 | ゴーストへ渡すデータ。キーは、ヘッダの名前の `X-MCP-PassThru-` より後ろだけを書く。値はそのままヘッダの値になる。省くか `null` か空なら、ヘッダを付けない |
| `ghost_name` | 文字列 | 任意 | 宛先のゴースト（⑴ と同じ） |

- 要求は、応答を求める `GET` で 1 回だけ送られる。`Sender` などのヘッダと Reference は、同じ引数の `raise_event` と同じになる。
- `passthru` のヘッダが付くのは、頼んだイベントの要求だけである。返った台本の翻訳（`OnTranslate`）や、台本が起こした別のイベントには付かない。
- 名前の綴りは、大文字と小文字も含めてそのまま送られる。ヘッダの並びは約束しない。
- 値に、ゴーストの文字コードで表せない文字があると、Reference と同じく数値文字参照に置き換えて送られ、ログに残る。答えには書かれない。

### 断る条件

次のどれかに当たると、SHIORI を呼ばずに断る。答えに載るのは、最初に見つかった誤りの 1 つだけである。

| 場合 | 答え |
|---|---|
| `event` が無い・型が違う・`passthru` の値に文字列でないものがある | JSON-RPC の `-32602`（`passthru` の文は `argument passthru must be object` か `argument passthru must be object of string`） |
| 宛先が見つからない | ⑴ の `NG:` の文 |
| `event` が空か空白だけ | `NG:event is empty` |
| `event` か `references` に CR・LF・NUL がある | `NG:event or reference contains a control character` |
| 名前が空、または空白・`:`・制御文字・ASCII の外の文字を含む | `NG:passthru name "<名前>" is not usable: use one or more printable ASCII characters without spaces and colons` |
| 名前に `X-MCP-PassThru-` まで書いた（大文字と小文字は区別しない） | `NG:passthru name "<名前>" must not include the prefix X-MCP-PassThru-: pass only the part after it` |
| 大文字と小文字だけが違う名前が 2 つある | `NG:passthru names "<先>" and "<後>" are the same except for letter case` |
| 値に CR・LF・NUL がある | `NG:passthru value of "<名前>" contains CR, LF or NUL` |

- `NG:` の答えは、どれも `isError: true`。
- 値が空でも、前後に空白があっても、CR・LF・NUL のほかの制御文字があっても断らずに送る。

### 答えの文

| 場合 | `isError` | 1 行目 |
|---|---|---|
| ゴーストが台本を返した | `false` | `OK:status=<状態> headers=<n>; the ghost returned a script and it is being played.` |
| ゴーストが台本を返さなかった | `false` | `OK:status=<状態> headers=<n>; the ghost returned no script.` |
| ゴーストがエラー応答を返した | `true` | `NG:status=<状態> headers=<n>; the ghost returned an error.` |
| 応答の状態の番号が読めない | `true` | `NG:the ghost returned an unreadable response.` |
| 起動・終了・切り替えの途中、または交代モードで隠れていて台本が順番を待っている | `true` | `NG:the ghost cannot accept a script now` |
| SHIORI との通信が失敗した | `true` | `NG:Specified ghost is not active`（`ghost_name` を渡したときは `NG:Cannot find active ghost from specified name`） |
| 時間切れ・終了の途中 | `true` | ⑴ の `NG:` の文 |

行は CR LF で区切られ、次の順に並ぶ。

1. 1 行目。`<状態>` は応答の状態の番号そのまま、`<n>` は次のデータの行の数。
2. データの行。`X-MCP-PassThru-` で始まる応答のヘッダ 1 つにつき、JSON の 1 行 `{"name":"<ヘッダの名前の全体>","value":"<値>"}`。応答に現れた順に並び、同じ名前が 2 つあれば 2 行になる。JSON の欄の並びは約束しない。
3. `Script: <台本>` の行。台本が返ったときだけ付く。台本は翻訳の前のもの。

- エラー応答とは、状態が 400 か 500 の応答と、`ErrorLevel` の付いた応答のうち値を使わないもの（`Value` が無い・状態が 204・状態が 200 番台でない）である。データの行は付くが、台本が入っていても再生されず、`Script: ` の行も付かない。`ErrorLevel` と `ErrorDescription` の中身は答えに入らないので、`get_log`（`log_type=error`）で `shiori_error_response` を探す。
- `Value` の在る 200 番台（204 を除く）の応答は、`ErrorLevel` が付いていても `OK:` で答え、台本を再生する（`Value` が空なら `the ghost returned no script.` と答える）。答えには `ErrorLevel` が付いていたことも、`ErrorLevel` と `ErrorDescription` の中身も入らない。`get_log`（`log_type=error`）で `shiori_reply_with_error_level` を探す。イベントの名前・`ErrorLevel`・`ErrorDescription` が全部同じ応答は、SHIORI を読み込み直すまで 2 度目からは DEBUG になり、`get_log` に出ない。覚えるのは 64 種類までで、それを超えた新しい中身は毎回 WARN で出る。
- どちらの記録も名は `[SYSTEM]` なので、`get_log` に `ghost_name` を渡すと出ない。
- SHIORI/2.x のゴーストでは `ErrorLevel` と `ErrorDescription` を読まない。エラー応答かどうかは状態だけで決まり、この 2 つの中身はログにも残らない。
- `ErrorLevel` の付かない 404 や 503 など、ほかの番号は `OK:` で答え、番号で伝える。
- SHIORI4 のゴーストが負の状態を返すと、`NG:status=<負の番号> headers=0; the ghost returned an error.` になる。
- データのヘッダかどうかは、大文字と小文字を区別せずに見分ける。答えの `name` は応答の綴りのままで、`value` は先頭の半角の空白とタブだけが落ちる。長さでは切られない。
- 状態が 204 の応答からも、200 と同じにデータを読む。
- 応答に `X-SSTP-PassThru-` で始まるヘッダがあっても、答えには入らず、名前だけが debug の記録に残る。

### 例

次の答えは、話題 `Topic` を受け取って `Result` を返すように書いたゴーストのもの（辞書は後ろの「ゴーストの作者へ」にある）。

```
query_shiori: {"event":"OnAgentQuery","passthru":{"Topic":"好感度"}}
```

データだけが返ると、ゴーストは喋らない。

```
OK:status=204 headers=1; the ghost returned no script.
{"name":"X-MCP-PassThru-Result","value":"好感度=80"}
```

台本も返ると、ゴーストが喋り、データも届く。

```
OK:status=200 headers=1; the ghost returned a script and it is being played.
{"name":"X-MCP-PassThru-Result","value":"好感度=80"}
Script: \0好感度は 80 だよ。\e
```

### 台本が返ったとき

- 普通の台本は、今のトークを中断して再生される。台本が返らなければ、再生中のトーク・選択肢・表情は変わらない。
- `\![parallel]` で始まる台本は、今のトークを中断せずに、その横で再生される。出ている字と選択肢も残る。答えの 1 行目は普通の台本と同じ `... a script and it is being played.` になる。`\![parallel,1]` から `\![parallel,0]` までの区間を持つだけの台本は、普通の台本として今のトークを中断する（[パラレルの書き方](../parallel-script.md)）。
- `event` に `username` などの SHIORI のリソースの名前を渡しても、返った値は台本として再生される。値だけを読む使い方はできない。

### `raise_event` との使い分け

| したいこと | 使うツール |
|---|---|
| ゴーストの持つ情報を、データとして受け取る | `query_shiori` |
| イベントにデータを添える | `query_shiori` |
| 応答の状態の番号や、エラー応答だったことを知る | `query_shiori`（`raise_event` はエラー応答にも `OK:the ghost returned no script.` と答える） |
| 辞書の反応やランダムトークを試す | `raise_event` |
| 返った台本の誤りを記録に残す | `raise_event` の `strict`（⑺）。`query_shiori` に `strict` は無い |
| SSP でも動く手順を書く | `raise_event`（`query_shiori` は SSP に無い） |

同じイベントを両方のツールで送ると、ゴーストには 2 回届く。ゴーストが `X-MCP-PassThru-*` を返しても、`raise_event` の答えには入らない。

### 時間切れの後の注意

`NG:areka did not respond within 10 seconds` と答えた後も、頼みは取り消されない。

- イベントはゴーストに届いていることがあり、後から返った台本は再生される。
- すぐに送り直すと、同じイベントが 2 回届くことがある。ゴーストの状態を変えるイベントでは、`get_status` や `get_log` で様子を見てから送り直す。
- 時間切れの後に返ったデータを受け取る方法は無い。
- 応答を待つ間は、同じゴーストに聞くツール（`get_status`・`sakurascript`・`raise_event` など）も待たされる。

### ゴーストの作者へ

`query_shiori` に答えるには、イベントの中で要求のヘッダ `X-MCP-PassThru-<名前>` を読み、応答に `X-MCP-PassThru-` で始まるヘッダを足す。台本を返さなければ、ゴーストは喋らずにデータだけを渡せる。イベントの名前とデータの名前は、作者が決めてよい。

pasta で前の例のように答える `scripts\main.lua`:

```lua
local REG = require("pasta.shiori.event.register")
local RES = require("pasta.shiori.res")

REG.OnAgentQuery = function(act)
    local headers = {}
    if act.req.dic["X-MCP-PassThru-Topic"] == "好感度" then
        headers["X-MCP-PassThru-Result"] = "好感度=80"
    end
    return RES.no_content(headers)
end
```

喋らせるときは、最後の行を `return RES.ok("\\0好感度は 80 だよ。\\e", headers)` にする。

#### SHIORI ごとの読み方と返し方

確かさは、次の 3 つに分けて書く。

- **areka で確かめた**: areka でゴーストを動かして見た。
- **文書だけ**: 文書を読んだだけで、動かしていない。
- **不明**: 文書にも書き方が見つからない。

| SHIORI（動かしたゴースト） | 要求のヘッダを読む | 応答にヘッダを足す |
|---|---|---|
| pasta（emo2） | `act.req.dic["X-MCP-PassThru-名前"]`。大文字と小文字は区別される。**areka で確かめた** | `RES.no_content(表)`（204）・`RES.ok(台本, 表)`（200）・`RES.err(理由, 表)`（500）の表に書く。**areka で確かめた**。値の CR と LF が空白になることは**文書だけ** |
| YAYA（claudia） | `ASEARCH` で `var.req.key` から名前の位置を引き、`var.req.rawvalue` の同じ位置を読む。**areka で確かめた** | `SHIORI3FW.PushAdditionalReturn(名前, 値)`。200・204・400 のどれにも付く（400 は、イベントを読み替える関数で要求の種類を書き換えて作った）。**areka で確かめた** |
| 里々（R_POST_and_KOMAINU） | `（X-MCP-PassThru-名前）`。ヘッダが無いと、かっこの付いた名前がそのまま残る。**areka で確かめた** | `＄返信ヘッダ「X-MCP-PassThru-名前」` の後ろに、タブで区切って値を書く。200 と 204 のどちらにも付く。**areka で確かめた** |
| 華和梨 7.4（dot_sakura・SHIORI/2.x） | 読む書き方が見つからない。`${system.Sender}` は読めるが、同じ形の `${system.SecurityLevel}` と `${system.Status}` は、areka が送っていても空になる。**areka で確かめた** | 専用の書き方は見つからない。`system.BalloonOffset` の値に改行を入れ、続きにヘッダの行を書くと、200 と 204 のどちらにも付く。**areka で確かめた** |
| 華和梨 Phase 8（動かしていない） | `System.Request.*`。**文書だけ** | `System.Response.*`。**文書だけ** |
| 蒼空（動かしていない） | `Shiori.Headers` で読める見込み。**文書だけ**で、任意の名前が入るとは書かれていない | **不明**。文書にあるのは Reference を返す `Shiori.ResponseReference` だけ |
| 湊（動かしていない） | **不明**。文書にあるのは `reference` と `status` だけ | **不明** |

動かしたゴーストに足した辞書は [query-shiori-probe](query-shiori-probe/) に置いてある（`main.lua` が pasta、`mcp-probe.dic` が YAYA、`dic-mcp-probe.txt` が里々、`mcp-probe.txt` が華和梨 7.4）。

#### `query_shiori` で問い合わせた結果

上の辞書を足したゴーストへ、`passthru` に `{"Command":"status"}` を付けて送った結果（2026-12-27）。どの答えにも、データの行として `X-MCP-PassThru-Result` が 1 行付いた。表の「値」はその `value` である。辞書は `X-SSTP-PassThru-Hidden` も返すが、答えには入らなかった。

| SHIORI | データだけを返す（`OnMcpProbeData`） | 台本とデータを返す（`OnMcpProbeTalk`） | エラー応答とデータを返す（`OnMcpProbeError`） |
|---|---|---|---|
| pasta | `OK:status=204 headers=1`。喋らない。値は `受け取った値=status` | `OK:status=200 headers=1`。喋る。値は同じ | `NG:status=500 headers=1`。喋らない。値は同じ |
| YAYA | `OK:status=204 headers=1`。喋らない。値は `受け取った値=status` | `OK:status=200 headers=1`。喋る。値は同じ | `NG:status=400 headers=1`。喋らない。値は同じ |
| 里々 | `OK:status=204 headers=1`。喋らない。値は `受け取った値=status` | `OK:status=200 headers=1`。喋る。値は同じ | 対象外（エラー応答を返す書き方が見つからない） |
| 華和梨 7.4 | `OK:status=204 headers=1`。喋らない。値は `受け取った値=(なし)`（要求のヘッダを読めないため） | `OK:status=200 headers=1`。喋る。値は同じ | 対象外（同じ） |

どの SHIORI でも、トークの再生中に `OnMcpProbeData` を送ると、データが返り、トークは最後まで続いた。`OnMcpProbeTalk` を送ると、再生中のトークは中断された。

蒼空・湊・華和梨 Phase 8 は、試すゴーストが手元に無いので確かめていない。

### SSP との違い

| 項目 | areka | SSP |
|---|---|---|
| `query_shiori` | 在る（areka 独自のツール） | 無い |
| `X-MCP-PassThru-*` のヘッダ | 要求に付け、応答から読む（areka の独自拡張） | — |
