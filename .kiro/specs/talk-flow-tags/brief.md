# Brief: talk-flow-tags

> 2026-12-22 `/kiro-discovery` で起票。ukadoc の網羅台帳のうち、持ち主のいない項目を数え直して選んだ 4 本の 3 本目。開発者が 4 本の起票を承認した。

## Problem

- **ゴーストの作者**: 台詞の流れを整える古くからのタグが、areka では黙って捨てられる。
  - `\_s`・`\_s[…]`: 2 人が同時に喋るはずの台詞を、1 人だけが喋る。
  - `\_n`: 改行しないと指定した文が折り返される。
  - `\__w[時間]`: 再生の開始から数えた待ちが効かず、音や動きと台詞の時刻が合わない。
  - `\4`・`\5`: 相方から離れる・近づく動きが起きない。
  - `\![set,autoscroll,disable]`・`enable`: 自動スクロールを止められない。
  - `\_?`・`\_!`: タグをそのまま見せたい文で、中のタグが実行される。
- YAYA の標準テンプレートは `\_s`・`\_n`・`\4`・`\_?`・`\_!` を書いている（`doc/ukadoc-coverage/briefing.md` 5-1）。

## Current State

起票のときの実測（main `779b57e8e`）:

- 網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の 9 行（`\_s[ID1,ID2,ID3...]`・`\_n`・`\__w[時間]`・`\4`・`\5`・`\![set,autoscroll,disable]`・`\![set,autoscroll,enable]`・`\_?`・`\_!`）は `absent`・持ち主なし。`\_s` は `\_s[…]` の別名の行。
- 字句の読み手（`crates/areka-parsers/src/sakura/lexer.rs`）は、`\4`・`\5`・`\_n`・`\_?`・`\_!` をタグの名前として知っている。命令に直す所（`sakura/decode.rs`）に腕が無いので素通しになり、`crates/areka-sakura/src/compile.rs` が捨てる。
- `compile.rs`（606 行）は、台本の先頭からの時刻 `offset` を進めながら合図を並べる。1 つの合図が持つ相手（`actor`）は 1 人。
- 折り返しは `crates/areka-emo-text/src/` の `wrap.rs`・`layout*.rs` が決める。折り返しを止める区間の指定は無い。
- 手動のスクロールは `actor_scroll.rs` に在る（`balloon-scroll-arrows` が着地済み）。自動スクロールを止める指定は無い（`crates/` を `autoscroll` で grep して 0 件）。
- `\!` の命令の受け手の表は `crates/areka-runtime/src/consumer_ledger.rs` の `CANONICAL_ROWS`。窓の移動は同じクレートの `move_cue*.rs` に在る。

正典（ukadoc を 2026-12-22 に引いた・要旨。頁は https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html ）:

- `\_s`: 次の `\_s` か `\e` まで、メッセージを両方のバルーンに表示する。`\_s[ID1,ID2,…]` は並べたスコープで同時に喋る。
- `\_n`: 次の `\_n` まで自動で改行しない。表示領域を超えた分は表示しない。
- `\__w[時間]`: 再生の開始か `\x` から、指定したミリ秒が経つまで待つ。文字の表示にかかった時間も数える。`\__w[clear]` で 0 から数え直す。
- `\4`: 相方から離れる向きへ一定の距離を動く。`\5`: 接する距離まで動き、要らなければ動かない。例文では、どちらも移動が終わってから次の文が出る。
- `\![set,autoscroll,disable]`: 自動スクロールを止める。手動のスクロールはできる。`enable` で戻す。
- `\_?`: 次の `\_?` まで、タグを実行せずそのまま表示する。`\_!` は旧仕様の同じ働き。

## Desired Outcome

- 9 行のタグが正典どおりに働く。
- 閉じるタグの無い `\_s`・`\_n`・`\_?`・`\_!` は、台本の終わりで閉じたものとして扱い、次の台本へ効果を残さない。
- 読めない引数は、記録を残して何もしない。
- MCP の `check_script` が、9 行のタグを「知らないタグ」と答えない。

## Approach

- **`\_s`**: 組み立てのときに、区間の中の文字の合図を、並べたスコープの数だけ同じ時刻に置く。`offset` は 1 人分だけ進める。合図の型は変えない。
- **`\__w[時間]`**: 組み立てのときに、基準の時刻との差を計算して、足りない分だけ `Wait` を置く。`\x` と `\__w[clear]` で基準を置き直す。
- **`\_?`・`\_!`**: 字句の読み手で、閉じるタグまでを文字にする。後の段はふつうの文字として扱う。
- **`\_n`・`autoscroll`**: 汎用の運び手（`\!` の命令と同じ 1 本の口）で文字の層へ届ける。
- **`\4`・`\5`**: 窓の移動の受け手へ届け、行き先を 2 つの窓の位置と幅から計算する。`\![move]` と同じ道を使う。

採らなかった分け方: 組み立てで閉じるタグと、受け手の要るタグの 2 本に分ける。どれも `decode.rs` と `compile.rs` を触るので並べて進められない。規模が 20 タスクを超えたら、`\4`・`\5` を切り出す。

## Scope

- **In**: 網羅台帳の 9 行（と別名の `\_s`）・`check_script` の表・網羅台帳と `doc/compat-architecture.md` §8 の行・決定論のテスト。
- **Out**: `\*` と `\C`（`balloon-append-tags`）。`\_q`・`\![quicksection,…]`・`\![set,balloonwait,…]`（`sakura-time-directives`）。`\t`（`sakura-time-critical`）。`\__w[animation,ID]`（`anim-script-control`）。`\c[char,…]`・`\c[line,…]`（実装しない決まり＝`balloon-append-tags` の brief の Out）。`\![set,syncobject,…]`・`\&[ID]`・`%month` などの置換語。

## Boundary Candidates

- 字句の読み手だけで閉じるもの（`\_?`・`\_!`）。
- 組み立てだけで閉じるもの（`\_s`・`\__w[時間]`）。
- 文字の層が受けるもの（`\_n`・`autoscroll`）。
- 窓の移動が受けるもの（`\4`・`\5`）。

## Out of Boundary

- 合図の型と再生の時計（dola）は変えない。
- 手動のスクロールの操作と印（`balloon-scroll-arrows`）は変えない。
- `\![move]`・`\![moveasync]` の式と時間のオプションは変えない。

## Upstream / Downstream

- **Upstream**: `balloon-append-tags`（C45・`decode.rs`・`compile.rs`・文字の層を先に触る）。
- **Downstream**: `text-typesetting`（折り返しの決まりを広げるときに `\_n` を守る）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `sakura-time-directives`・`sakura-time-critical`・`seriko-script-triggers`・`anim-script-control`・`parallel-visual-script`・`talk-fast-forward`（どれも台本のコンパイルの列＝同じウェーブに置かない）。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M〜L（14〜20 タスク）。要件定義は Opus。
- `\!` の命令は汎用の運び手 1 本で運び、個別の型を足さない。
- 意味は ukadoc から輸入する。

## 要件の段で決めること（議題の候補）

1. `\_s` の区間の中の `\n`・`\f`・`\_l`・`\c`・`\s`・`\b`・`\q` を、全員へ配るか、今のスコープだけに効かせるか。
2. `\_s` の両方とは、スコープ 0 と 1 に限るか。3 人以上が出ているときの扱い。
3. `\4` の「一定距離」の長さ。ukadoc に数が無いので、SSP の MCP で測る。
4. `autoscroll` の指定が、台本の終わりで戻るか、次の台本まで続くか。
5. 選択肢の待ちの後も、`\__w[時間]` の基準を置き直すか（ukadoc は「クリアかクリック待ち」と書く）。

## 申し送り（balloon-append-tags より・2026-12-23）

- `\C` で始まる台本は、前の台本の文字の続きに書き足す。文字の層は、まだ現れていない前の字を消し、残した字と次の字の間の改行と文字の位置の指定は残す（`crates/areka-emo-text/src/state_append.rs`）。
- 論点: `\_n`（折り返さない）と `autoscroll` の指定を、追記の台本へ引き継ぐか。字の装飾・行き先・現れ方は引き継ぐ決まりにした（`doc/compat-architecture.md` §8）。
- 論点: `\__w[時間]` の基準を、追記の台本の始まりで置き直すか。
- 参照: `.kiro/specs/completed/balloon-append-tags/design.md`。

## 申し送り（`balloon-image-layer` より・2026-12-24）

- `balloon-image-layer` が先に着地していたら、座標の画像（`\_b[…,x,y]`）も `\_s` の組の全員のバルーンに置く腕とテストを、この spec が足す。この spec が先なら、向こうが足す。
- 出どころ: `balloon-image-layer/requirements.md` の要件 7.12、同 `tasks.md` の 7.5。

## 申し送り（`script-impact-tiers` より）

- `script-impact-tiers` が先に着地していたら、`crates/areka-runtime/src/impact_table.rs` の `impact_of` の `match` に、`SyncSpeech`（鍵 `_s`）と `WaitFromBase`（鍵 `__w`）の腕を足す。足さないとコンパイルが止まる。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 申し送り（`balloon-break-position` より）

- `balloon-break-position` が先に着地した（2026-12-27）。中断位置の控えは `crates/areka-sakura/src/break_position.rs`（`ReachMark`・`BreakTrail`・`glyphs_of`）と `compile.rs` の `scan` に在る。合わせるのは本 spec の側になる。
- することは、本 spec の `design.md`「中断位置の控え」のとおり。相手の `design.md`・`tasks.md` へ書き足す手順は要らなくなった。`glyphs_of` の `match` は `_` を書いていないので、`SyncSpeech`・`WaitFromBase` の腕を足さないとコンパイルが止まる。
- 位置の答えは UTF-16 のコードユニットで数える（SSP の測りに合わせた）。控えと `glyphs_of` は字（`clusters`）で数え、`BreakTrail::position` の最後の 1 か所だけで UTF-16 に直す。
- 出どころ: `completed/balloon-break-position/design.md` と `doc/compat-architecture.md` §8 の「Reference2（中断位置）の数え方」。

## 申し送り（text-typesetting より）

- `text-typesetting` が先に着地した。タスク 5.2 の「着地済みなら、そのひと続きの集め方と計画にも同じ決まりを入れる」は、行う側になる。
- 直す所は、`crates/areka-emo-text/src/typeset_plan.rs` の `collect_run`（折り返さない字の手前でひと続きを閉じる）と `typeset_plan` の番号の進め方、`layout_scan_typeset.rs` の置き方である。`collect_run` は `TextItem::Glyph { text }` と書いて全部の欄を並べているので、`no_wrap` の欄を足すとコンパイルが止まる。
- `actor_arrange.rs` が、行の並べ方の入口（`arrange_lines`）の置き場になった。
- 参照先: `completed/text-typesetting/design.md` の「後の spec が使う口」。
