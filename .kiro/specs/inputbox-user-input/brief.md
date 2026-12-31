# Brief: inputbox-user-input

> 2026-10-10 棚卸㉓で、roadmap の覚え書き「持ち主のいない SHIORI のイベント 2 群」の ⑵（入力欄）から起票した。棚卸㉒で `mcp-user-response` の再測定から登記された件。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

ゴーストが利用者に文字を打ってもらう道が areka に無い。台本の `\![open,inputbox,…]` は黙って消え、入力欄は開かず、入力を知らせるイベント `OnUserInput`・`OnUserInputCancel` も SHIORI に届かない。名前を聞く・言葉を教える・数を入れてもらう、といった多くのゴーストの基本の会話が、areka では始まらない。

## Current State

- 正典（ukadoc「さくらスクリプト」と「SHIORI Event」の一覧を ukadoc MCP で確かめた。以下は要旨）:
  - `\![open,inputbox,ID,表示時間,テキスト,オプション,...]`: 入力欄を開く。決定（OK）で `OnUserInput`。時間切れと閉じるボタンで `OnUserInputCancel`。`OnUserInputCancel` に返事が無く、かつ時間切れだったときは、互換のために入力を `timeout` とした `OnUserInput` が起きる。ID が `On` で始まるときは、ID の名前のイベントが起きる。表示時間はミリ秒で、省略か 0 以下なら無制限。テキストは開いた直後に入れておく文字（省略可）。SSP だけ `--timeout=`・`--text=`・`--option=` の形でも書ける。入力の間もほかの操作は止めない（SSP）。
  - `\![close,inputbox,ID]`: その ID の入力欄を閉じる（日付・時間・スライダー・伏せ字の入力欄も含む）。全部閉じるときは ID に `__SYSTEM_ALL_INPUT__`。
  - `OnUserInput`: Reference0＝入力欄の ID・1＝入力された内容・2＝補足（スライダーだけ）・3 以降＝`--reference=` で指定した追加の情報。
  - `OnUserInputCancel`: Reference0＝ID・1＝時間切れは `timeout`／閉じられたら `close`・2 と 3 以降は上と同じ。
  - 同じ族: `passwordinput`（伏せ字）・`dateinput`（年月日）・`timeinput`（時分秒）・`sliderinput`（つまみ）・`ipinput`（IP アドレス）。どれも「ほかの動作は inputbox と同じ」と書く。
  - 別の系統: `teachbox`（`OnTeachStart`・`OnTeach`・`OnTeachInputCancel`）・`communicatebox`・入力の補完 `inputbox.autocomplete`・入力欄の最初の位置（SHIORI リソースの `inputbox.defaultleft`／`defaulttop`）。
- 網羅台帳: `\![open,inputbox,…]`・`\![close,inputbox,ID]`（`doc/ukadoc-coverage/ledger/sakura-script.toml`）と `OnUserInput`・`OnUserInputCancel`（同 `shiori.toml`）は、どれも `absent`・持ち主なし。同じ族の 5 つ・`teachbox`・`communicatebox`・`inputbox.autocomplete` も `absent`・持ち主なし。
- コード: `inputbox` を扱う所は 0。`\!` の対応表 `ConsumerLedger::canonical`（`crates/areka/src/emo2_boot/consumer_ledger.rs`・943 行）の `open` の行は 6 つ（`readme`・`file`・`browser`・`explorer`・`editor`・`mailer`＝完了 `open-external-tags` の受け口 `ReadmeCueSink`）だけで、`(open, inputbox)` と `close` の行は無い。＝`check_script` は `\![open,inputbox,…]` に `unknown_command` を返す。
- 送ってよいイベントの表 `ALLOWED_EVENT_IDS`（`crates/areka-kanade/src/schedule/events.rs`・793 行）に `OnUserInput`・`OnUserInputCancel` は無い。外からイベントを頼む口は `KanadeMsg::RaiseEvent`（`crates/areka-kanade/src/msg.rs`）で、表にある名前だけを通す。
- 「`On` で始まる ID は、その名前のイベントを起こす」の前例は選択肢にある（`crates/areka-kanade/src/schedule/choice.rs` の `CascadePlan::Named` と、`events.rs` の `is_allowed_choice_event`）。「返事が無ければ次のイベントを送る」の前例も同じ所（`CascadePlan::Canonical`）。
- areka が今使っている OS 標準の部品は、右クリックのメニュー（`crates/areka/src/menu/win32.rs`）・起動できないときの告知と、はい／いいえを尋ねる口（`crates/areka/src/alert.rs`）・ツールチップ（wintf の `ecs/tooltip/`）。文字を打つ部品は wintf にも areka にも無い。メッセージの汲み出し（`crates/wintf/src/com/wuc.rs`）はキーの変換（`TranslateMessage`）を呼んでいるが、ダイアログ用のキーの扱い（Tab・Enter）は入っていない。
- `mcp-user-response` の brief は「入力欄は areka に無い・持ち主の spec が無い」と書き、入力欄を先に別の spec で作るか自分の範囲を絞るかを議題にしている。

## Desired Outcome

- `\![open,inputbox,ID,表示時間,テキスト]` で入力欄が開き、利用者が文字を打って決定すると `OnUserInput`（ID が `On` で始まるときはその名前のイベント）が正典どおりの Reference で届く。
- 閉じる・時間切れで `OnUserInputCancel` が届き、時間切れで返事が無いときは `timeout` の `OnUserInput` が続く。
- `\![close,inputbox,ID]` と `__SYSTEM_ALL_INPUT__` で閉じられる。
- 入力欄が開いている間も、ゴーストは喋り、ほかの操作も止まらない。
- 日本語の入力（IME）がふつうに使える。
- `check_script` が `\![open,inputbox,…]` を「拾う者がいる」と答える。網羅台帳の 4 行が実物と合う。

## Approach

受け口を 1 つ足す（`open,inputbox` と `close,inputbox` を拾う）。入力欄そのものは 1 つの部品にまとめ、開く・閉じる・決定・取り消し・時間切れを「出来事」として kanade へ渡す。kanade は表に 2 つの名前を足し、時間切れの 2 段（`OnUserInputCancel` → `OnUserInput`）と `On` で始まる ID を、選択肢と同じ形で扱う。入力欄の見た目と作り（OS 標準の部品か、バルーンに合わせた箱か）は議題 1 で開発者が決める。

## Scope

- **In**: ふつうの文字の `inputbox`（ID・表示時間・最初のテキスト）・`\![close,inputbox,ID]`（`__SYSTEM_ALL_INPUT__` を含む）・`OnUserInput`・`OnUserInputCancel`・時間切れの 2 段・`On` で始まる ID・同じ ID を 2 回開いたときの扱い・ゴーストの切替と終了のときに閉じること・対応表の行・網羅台帳の 4 行・決定論テスト。
- **Out**（どれも網羅台帳は `absent`・持ち主なしのまま残る。起票は要望が出てから）:
  - 同じ族の 5 つ（`passwordinput`・`dateinput`・`timeinput`・`sliderinput`・`ipinput`）。本 spec の部品に種類を足す形で後から足せるように作るが、足さない。伏せ字は `script-security-level` の後で（外から来た台本が利用者に秘密を打たせる道になる）。
  - `teachbox`・`communicatebox`（別のイベントの組を持つ別の入力欄）。
  - 入力の補完 `inputbox.autocomplete`・最初の位置のリソース・バルーンの descript の入力欄の見た目の指定。
  - SSP だけの `--option=`（`noclose` など）と `--reference=`。`--timeout=`・`--text=` の書き方を受けるかは要件で決める。
  - 答えをエージェントへ返す道（`mcp-user-response`）。

## Boundary Candidates

- 台本の受け口（`crates/areka/src/emo2_boot/` の新しいファイル）と対応表（`consumer_ledger.rs`）。
- 入力欄の部品（`crates/areka/src/` の新しいフォルダ）。
- kanade のイベント（`schedule/events.rs` の表と組み立て・時間切れの 2 段の調停）。
- 表示時間の計り方（areka の「時刻は正確に扱う」の原則に乗せる）。

## Out of Boundary

- 台本を読む段（`\![open,…]` は今も汎用の運び方で最後まで届く。読む段は変えない）。
- 開く系の受け口 `ReadmeCueSink`（同じ `open` でも第 1 引数が違う。触らない）。
- 文字の層（バルーンに合わせた箱にすると決めたときだけ関わる）。

## Upstream / Downstream

- **Upstream**: 働きの上では無い。外から来た台本（MCP・将来の SSTP）が入力欄を開けるかどうかの線は `script-security-level`・`script-impact-tiers` が決める（本 spec は SHIORI の台本から開く道を作る）。
- **Downstream**: `mcp-user-response`（利用者の入力をエージェントへ返す。入力欄があってはじめて意味を持つ）・同じ族の 5 つ・`teachbox`／`communicatebox`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `mcp-user-response`（答えの返り道）・`open-external-tags`（完了。`\![open,…]` の第 1 引数で受け口を分ける形の手本）・`script-security-level`・`script-impact-tiers`（入力欄を開くことの段）・`consumer_ledger.rs` に行を足すすべての spec（`mcp-reload`・`makoto-reload-directives`・`sakura-time-critical` ほか）・kanade の `schedule/events.rs` に触る spec（`mcp-kanade-tools`・`anchor-tag-canon`・`mouse-click-wheel-events` ほか）。

## Constraints

- メッセージボックスは出さない（開発者の方針）。入力欄は利用者の操作を止めない窓にする（正典も、SSP は入力の間ほかの操作を止めないと書く）。
- OS の持つ仕組みを最大限使う（開発者の方針）。メニューは OS 標準。
- 入力された文字は台本として解釈しない。SHIORI へ渡す Reference に入れるだけ（改行や区切りの文字の扱いを要件で決める）。
- 表示時間は丸めない（時刻は正確に扱う）。
- `consumer_ledger.rs` は 943 行で上限（1,000 行）に近い。行を足す前に、ファイルの中のテストの塊を兄弟のファイルへ出す（ほかの brief と同じ段取り）。対応表と受け口の一致のテスト `consumer_ledger_agreement_tests.rs` にも行を足す。
- kanade の `msg.rs` は 926 行。出来事を足すなら新しいファイルへ置く。
- 実機の確かめ（文字を打つ・IME・時間切れ）は開発者の机で。

## 2026-10-10 棚卸㉓の測定（main `ee3af616`）

- **触るファイル**: 新しい受け口 `crates/areka/src/emo2_boot/inputbox_cue.rs`＋兄弟のテスト・入力欄の部品（新しいフォルダ）・`emo2_boot/consumer_ledger.rs`（943）・`consumer_ledger_agreement_tests.rs`（334）・`emo2_boot/mod.rs`（912・受け口の登録）・`crates/areka-kanade/src/schedule/events.rs`（793）・kanade の新しいファイル（入力の出来事と 2 段の調停）・`doc/ukadoc-coverage/ledger/{sakura-script,shiori}.toml` の 4 行・`doc/ssp-mcp/areka-tools.md`（受け取り手の数の 1 行）・`doc/compat-architecture.md` §8。OS 標準の部品にするなら wintf には触らない見込み（キーの扱いを汲み出しに足す必要が出たときだけ `crates/wintf/src/com/wuc.rs`）。バルーンに合わせた箱にするなら `crates/areka-emo-text/` に広く触る。
- **規模**: M〜L（OS 標準の部品なら 12〜16 タスク・バルーンに合わせた箱なら 20 を超える見込み＝要件の段で切る）。
- **先に要るもの**: 働きの上では無い。同じウェーブに置けない相手: `consumer_ledger.rs` に行を足す spec と、kanade の `schedule/events.rs` に触る spec（Adjacent のとおり）。
- **優先度の区分**: C（ukadoc の拾い残し。台帳が「黙って壊れる」と書く穴だが、作っていない機能で、バグではない）。網羅台帳の優先度は `A7`。
- **要件定義のモデル**: Fable（入力欄の作りは開発者の判断・時間切れの 2 段と `On` で始まる ID は正典の読み方が要る）。
- **議題**:
  1. **入力欄の作り（開発者の判断）**。案 A: OS 標準の入力の部品を載せた小さな窓（IME・コピーと貼り付け・読み上げが OS のまま使える・メニューと同じ「OS 標準」の線・規模は小さい・見た目はゴーストに合わない）。案 B: バルーンに合わせた箱を areka が描く（見た目は合う・文字の入力と IME の変換の表示を自前で作ることになり重い）。推しは A（「OS の仕組みを最大限使う」「メニューは OS 標準」の決まりと同じ向き）。
  2. 入力欄を出す場所。正典の最初の位置のリソース（`inputbox.defaultleft`／`defaulttop`）は範囲の外にしたので、areka の決まり（キャラクターの近く・画面の中央など）を 1 つ決める。
  3. 時間切れの 2 段を kanade のどこで扱うか（選択肢の 2 段と同じ調停に乗せるか）。`On` で始まる ID のイベントを通す決まり（選択肢の `is_allowed_choice_event` と同じ「`On` で始まること」だけにするか）。
  4. 話の最中に `OnUserInput` の返事が届いたとき、今の話を置き換えるか（マウスの返事と同じ扱いにするか）。
  5. 外から来た台本（MCP の `sakurascript`）が入力欄を開いてよいか。`script-security-level` が着地するまでの扱い。
- **ukadoc の照合**: ukadoc「さくらスクリプト」の `\![open,inputbox,ID,表示時間,テキスト,オプション,...]`・`\![close,inputbox,ID]`・`\![open,passwordinput,…]`・`\![open,dateinput,…]`・`\![open,timeinput,…]`・`\![open,sliderinput,…]`・`\![open,ipinput,…]`・`\![open,teachbox]`、「SHIORI Event」の `OnUserInput`・`OnUserInputCancel`・`inputbox.autocomplete` を ukadoc MCP で確かめた。`--option=` に書ける語の一覧は確かめていない（例の `noclose` だけ）。

## 2026-10-23 `pasta-in-windows-verification` からの申し送り（タスク 5.3・開発者 「0.1.0までに解決しない場合、独立して起票せよ」「原則として、すべての申し送りが0.1.0に解決するのであれば承認する。申し送り漏れはダメですよ。」）

- `communicatebox`（`\![open,communicatebox]`・`\![close,communicatebox]`・`OnCommunicate`・`OnCommunicateInputCancel`・バルーンの `communicatebox.*`）は v0.1.0 の新しい spec `balloon-communicatebox` が持つ（ぱすたの縦書きのバルーンが鍵を持つ・`verification.md` 10 節）。文字の入力欄の部品は本 spec が作り、同 spec が使う（下の「決め」の節）。

## 2026-11-01 棚卸㉝の後の開発者の決め

2026-11-01 開発者の承認（棚卸㉝の後・ツールチップは「境界領域です。リアクター描画にした方が良い可能性がある。WinUIで描画できる要素ですからね」）＝v0.3.0 から windows-reactor 待ちの段へ移した。入力欄は WinUI3 で描ける部品で、`balloon-communicatebox` と同じ扱い。windows-reactor のアプリ化の仕様が下りてきたら測り直す。

## 2026-12-22 の申し送り

- `\![open,dateinput,…]` を使うゴーストが 2 体見つかった。検体 `claudia` の 10-09 版（`yaya_menu.dic`・期間の始めと終わりの日付を `\![open,dateinput,ID,0,年,月,日]` で聞く）と、手元の SSP の `lnx_countdown_to_the_end`（`dic01_base.txt`）。`dateinput` を範囲に入れるかを、要件の段でもう一度決める。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- 寸法は自分で決めず、`reactor-compact-settings` が `areka-reactor` に作る共通の寸法の表・行の部品・密度の辞書を使う。
- 入力の箱は、入力欄とボタンだけの大きさを基本にする。日付・時刻・スライダーなどの種類も、同じ行の高さと余白にそろえる。
- 押せる所の高さは 24（拡大率 100% の画素）を下回らない。Windows の「テキストのサイズ」を大きくしても、文字が切れない。
- **先に要るもの**に `reactor-compact-settings` を足す。

## 申し送り（`backlog-canon-store` より・2026-12-24）

- 入力欄で確定した文字をバックログに貯めるなら、置き場へ足す口をこの spec が作る。貯めるかどうかは要件で決める。
- 出どころ: `backlog-canon-store/design.md`「引き継ぎの約束」。

## 決め: 文字の入力の部品はこの spec が作る（開発者）

- `areka-reactor` に、文字を打つ欄の部品をこの spec が作る。`balloon-communicatebox` は後から同じ部品を使う。上の本文に「`balloon-communicatebox` が先に作る」とある所は、この決めで読み替える。
- この spec の入力欄は独立した窓なので、題の帯の無い小さい面の試し（`balloon-communicatebox` の再測定）を待たない。部品は、置く面に依らずに使える形にする。
- 並べ方と寸法は、開発者が承認した `.kiro/specs/completed/reactor-compact-settings/layout.md` の 3 節と 8 節（入力の吹き出し）に従う。
- 要件定義のモデルは Opus。

## 申し送り（reactor-compact-settings より）

`reactor-compact-settings` は着地した。使える共通の部品（どれも `crates/areka-reactor/src/reactor_thread/`）:

- `metrics.rs`: 寸法の表。小さい部品の寸法（`COMPACT_SIZES`）はアプリ全体に効くので、窓ごとに当て直さない。足りない寸法はここへ足す。
- `window/rows.rs`: 「題名が左、部品が右」の行・見出し・注。
- `metrics.rs` の `fit_to_work_area`・`minimum_size`: 開いた窓を作業域に収める計算と、最小の大きさ。
- 大きさは「テキストのサイズ」の倍率を掛けて決める（`text_width_scale`）。

参照先: `.kiro/specs/completed/reactor-compact-settings/design.md`・`layout.md`・`tasks.md` の Implementation Notes（選択欄の癖と実機の確かめ方）。

## 申し送り（reactor-window-reopen-growth より）

- **WinUI のタイトルバーを付けた窓は、開いて閉じるたびに約 0.75 MB（ハンドル約 34 個）増える**。上流（WinUI）の問題と確かめ、areka の側では手当てしないと決まっている。この spec の窓で同じ増えを見つけても、起票し直さない。
- **この spec で考えること**: 窓の開け閉めの頻度。1 日に何十回も開け閉めする使い方になるなら、タイトルバーを付けない窓か、閉じずに隠して使い回す形も比べる。
- **閉じた窓の中身**: 文章の窓は、閉じた知らせを受けて `reactor_thread/app.rs` の記述を手放す（`window/held.rs`）。新しい窓が大きな中身を持つなら、同じように手放すかを設計で決める。
- **測り方**: `crates/areka/tests/window_reopen_real_run.rs`（使い方は `doc/testing.md`）。
- 参照先: `.kiro/specs/completed/reactor-window-reopen-growth/research.md` の 24・28 節と、`design.md` の「Revalidation Triggers」。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 本体が出す受け口は、`ScriptCueSinks`（`crates/areka-interface/src/cue_sinks.rs`）に登録する。手本は `crates/areka/src/window_open_cue.rs`。許すイベントの名前の表は `crates/areka-kanade/src/schedule/events_allowed.rs`（200 行）へ分かれた。
- 引き継ぐこと: `On` で始まる ID は、選択肢・アンカーと同じ道（`is_allowed_choice_event`）に乗せられる。入力欄は windows-reactor で描く。議題 1 の答えは `areka-reactor` の部品である。
- 触るファイル: `areka-reactor` の `api.rs`（543 行）と `reactor_thread/`（新しい部品）、`crates/areka/src/` の新しいフォルダ、kanade の `schedule/`（新しいファイル 1 つと、`events_allowed.rs`・`events.rs`・`mod.rs`・`msg.rs` に数行）、`areka-runtime` の `consumer_ledger.rs`（468 行）・`impact_table.rs`・それぞれのテスト、網羅台帳の 4 行。
- 担当の行を足すと、`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` も直す。`crate-tangle-tests-home` がこの木を引っ越すので、実装はその着地の後に始める。
- 規模: 12〜16 タスク。先に要るもの: 無い。優先度の区分: C。要件定義のモデル: Opus。
- 古くなった記述: 本文の `crates/areka/src/emo2_boot/` のパスと行数。
