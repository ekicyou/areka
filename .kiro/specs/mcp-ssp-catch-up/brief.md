# Brief: mcp-ssp-catch-up

> 起票: 2026-12-04 `/kiro-discovery`（開発者「SSP の MCP 関係の実装や応答の感じが変わってるようだ。『ぱすた開発』とも相談し、areka の挙動を合わせてほしい」「一番近いところのゴールを目標にせよ」＝v0.2.0）。

## Problem

areka の MCP は「SSP と同じ 10 本のツールを、同じ定義・同じ答えで出す」のが約束（`doc/ssp-mcp/survey.md` が事実の正本・各ツールの定義は `doc/ssp-mcp/tools-list-ssp-2.9.05.json` を逐語で貼る）。その後 SSP の MCP は 2.9.42 まで進み、定義と振る舞いが増えた。SSP 向けに道具を使い慣れたエージェント（ぱすたの開発のセッションなど）が areka に同じ呼び方をすると、答えが違う。

- `get_status` に `scriptbusy` が出ないので、「台本を送った直後」や「積まれた台本の合間」に areka は空（idle）と答える。エージェントは終わったと思って次の台本を送ったり、`dump_balloon` を早く撮ったりする。
- `dump_balloon` に `hide` を渡すと、areka は知らない引数として扱う（SSP は印を除いて描き直した絵を返す）。

## Current State（2026-12-04 の実測・SSP 2.9.42〔`serverInfo.version`〕・ゴースト「窓際のぱすたさんDEBUG」1 体）

`tools/list` を 2.9.05 の保存（`doc/ssp-mcp/tools-list-ssp-2.9.05.json`）と機械で突き合わせた。ツールの数と名前（10 本）は同じ。違いは次の 2 つだけ。

1. **`get_status` の説明文**に旗 `scriptbusy` が増えた（逐語）: `..., balloon(...), scriptbusy (a script is queued or playing; unlike talking it does not drop between queued scripts). Sending SakuraScript while ...`
   - 正典（ukadoc SSTP「EXECUTE」の GetStatus・2026-11-25 追記・SSP 2.9.39）: `scriptbusy`＝再生待ちの台本がある、または再生中。`talking` はキューにある台本の合間や、台本を受け付けてから再生が始まるまでの間は消えるが、`scriptbusy` は残る。SEND の応答は台本をキューへ積んだ後に返るので、その直後に読めば必ず見える。**SHIORI/3.0 の要求の `Status` ヘッダと `currentghost.status` には加わらない**（ゴースト側の判定を変えないため）。
   - ukadoc: https://ssp.shillest.net/ukadoc/manual/spec_sstp.html#method_execute
2. **`dump_balloon` の引数**に `hide`（文字列の配列）が増えた（SSP 2.9.08 から・SSP ヘルプ「その他の機能」）。説明文（逐語）: `Optional: items to leave out; the balloon is then redrawn from its current state without them (the screen is not affected). "balloonmarker" = SSTP marker (sender of a script received via SSTP, or \![set,balloonmarker] text), "balloonnum" = \![set,balloonnum] text`
   - 実測: `hide:["balloonmarker","balloonnum"]` → `OK:balloon of scope 0 redrawn from its current state without the hidden items (before scaling and transparency)`＋PNG。`hide` なしは今までどおり `OK:balloon of scope 0 as last drawn (...)`。
   - 実測: `hide:["bogus"]` → ツールの結果でなく JSON-RPC のエラー `{"code":-32602,"message":"Invalid params","data":"Invalid params"}`。

変わっていないことを確かめたもの（同じ日に areka の文言の定数と一字ずつ照合）: `get_status` の `NG:Cannot find active ghost from specified name`・`get_expression_table` の `NG:Specified ghost is not active`・`get_log` の `NG:Unknown log_type (...)`／`(no log entries)`／行の形 `#id yyyy/mm/dd hh:mm [種別] 名 : 本文`（`\r\n` 区切り）・`dump_surface` の `OK:scope 0, surface N as currently shown (...)`／`... rendered alone in its initial state (not what is on the screen now)`／`NG:No such surface ID. ...`／`NG:No such scope in this ghost`・`dump_balloon` の `NG:No such scope in this ghost`・`reload` の `NG:Unknown target (...)`・`get_property` の `NG:Cannot find such property name.`。輸送（`POST /api/mcp/v1`・`protocolVersion 2025-06-18`・`Content-Type: application/json`・9801 と 9821 の両方で応答）と `resources/list`・`prompts/list`（どちらも空）も同じ。

SSP の側の直った欠陥（areka は元から正しいので何もしない・記録だけ）: `get_log`（script）の JSON の逆斜線が正しく逃がされるようになった（`survey.md` §4 の 2）。`get_expression_table` の文字化けも今回の表では出なかった（§4 の 1）。

areka の今:
- 定義は `crates/areka-mcp/src/tools/{get_status,dump_balloon}.rs` の `DEFINITION`（2.9.05 の逐語）。
- 状態の旗は kanade の `crates/areka-kanade/src/status.rs`（`ExecutionState`・正典の 10 語・SHIORI の `Status` ヘッダと `currentghost.status` と MCP の `get_status` が同じ写像を使う）。`scriptbusy` の語は無い。
- `dump_balloon` は `crates/areka/src/mcp/dump_balloon.rs`。`balloonmarker`（SSTP の印）と `balloonnum` は areka がまだ描かない（`balloon-markers` の持ち物）。

### ぱすたの開発のセッションの実測と要望（2026-12-04・SSP 2.9.42 build 20261204-7）

- `reload(target=shiori)` の答えは `OK:reload requested. It runs asynchronously; ... Wait until get_status answers again, then check get_log tool (log_type=error, since_id=N)`＝areka の今の文（`crates/areka/src/mcp/reload.rs`）と同じ。前の版が同期だったかは未確認。
- **`reload` の直後の `get_status` は即座に `talking,scriptbusy`**（SSP は `\![reload,shiori]` を SSTP の台本としてキューへ積むので、読み込みの間は「台本の再生中」に見える）。
- `reload` の直後の `raise_event` は SSP でも空振り（`OK:the ghost returned no script.`）や時間切れになる。SSP の側の弱さなので、areka は写さない。
- pasta の VSCode 拡張は「SHIORI を読み込み直した後、`get_status` から `talking` と `scriptbusy` が両方消えるまで待ってからシーンを送る」へ直している最中（ぱすたの開発のセッションが実装中）。
- 要望（areka にも同じ意味で答えてほしい）: ⑴ `scriptbusy` を同じ意味で返す。⑵ **`reload` の後、読み込みが終わってゴーストが受け付けられるまでの間は、`get_status` に `talking` か `scriptbusy` が立っている**（立たないと上の待ちが areka で早く抜けて空振りになる）。⑶ `reload` の返り方（すぐ返るか、終わってから返るか）を答えの文で明示する＝今の文が明示している（追加の仕事なし）。
- `hide` は、ぱすたの側では今のところ使わない（SSP と同じ定義にそろえるために入れる）。

## Desired Outcome

- `tools/list` の `get_status` と `dump_balloon` の定義が SSP 2.9.42 と一字違わない。保存した `tools/list` の全文が 2.9.42 のものになり、定義の逐語の出典がそれを指す。
- `get_status`（MCP）が、台本がキューにある間と再生中に `scriptbusy` を返す。`sakurascript` が `OK` を返した直後の `get_status` に必ず出る。キューの台本の合間でも消えない。
- `reload`（MCP・`\![reload,…]`）を受け付けてから、読み込みが終わってゴーストが台本とイベントを受け付けられるようになるまで、`get_status` が `scriptbusy` を返す（`get_status` は NG や無応答にならない）。終わった後に送った `raise_event` は空振りしない。
- SHIORI の要求の `Status` ヘッダと、`get_property` の `currentghost.status` には `scriptbusy` を載せない（正典どおり）。
- `dump_balloon` が `hide` を受ける。`balloonmarker`・`balloonnum` を受けたら SSP と同じ文で「今の状態から、除いて描き直した絵」を返す。知らない値は SSP と同じ JSON-RPC の `-32602 Invalid params` で断る。
- `doc/ssp-mcp/survey.md` に 2.9.42 の実測の節が足され、areka の利用者向けの MCP の説明（`doc/ssp-mcp/areka-tools.md` など）が今の振る舞いに合う。

## Approach

SSP の振る舞いを写す（areka の約束「SSP と同じ 10 本」を守る）。正典（ukadoc の GetStatus の記述）に書いてある所は正典に従い、書いていない所（旗の並び順・`hide` が空の配列のとき・重複・大小文字）は要件の段で SSP の MCP を測って決める（測るときはぱすたの開発のセッションに一声かける＝その SSP でぱすたさんが動いている）。

`scriptbusy` は「SHIORI へ送る `Status` と別」なので、kanade の 10 語の写像に足すのでなく、MCP の答え（と、後で SSTP の EXECUTE GetStatus）だけに足す形が議題になる。キューと再生の状態の持ち主は kanade なので、kanade に「台本がキューにあるか・再生中か」を問う口を足すか、今の状態の問い合わせに 1 欄足すかを設計で決める。

## Scope

- **In**: `get_status` の定義の差し替えと `scriptbusy` の導出（`reload` の読み込みの間を含む）・`dump_balloon` の定義の差し替えと `hide` の受け取り（検査・文言・描き直し）・保存した `tools/list` の取り直し（2.9.42）・`survey.md` への実測の節・利用者向けの MCP の説明の更新・決定論テスト（旗が出る／消える時点・`reload` の受理から読み込みの終わりまで旗が立ち続けること・`currentghost.status` に出ないこと・`hide` の文言と断り）。
- **Out**: SSTP の受信（EXECUTE GetStatus の `scriptbusy`・SSP 2.9.39 の `SetTimeShift`・`Get(Ghost|Balloon|Shell)(UUID|MetaInfo)List`）＝`sstp-receive` の持ち物（受けるときに同じ導出を使う）。`balloonmarker`・`balloonnum` の描画そのもの＝`balloon-markers`。`get_active_ghost_list` の複数体＝`multi-ghost-runtime`。

## Boundary Candidates

- MCP の定義の層（`crates/areka-mcp/src/tools/`・保存の JSON）
- 状態の導出（kanade のキューと再生の状態を、MCP の答えにだけ足す口）
- `dump_balloon` の描き直し（今の状態から描く道・除く項目の受け口）

## Out of Boundary

- SHIORI の `Status` ヘッダの語彙（`status.rs` の 10 語の写像）を変えること。
- SSP の新しい SSTP のコマンド。
- バルーンの印の描画。

## Upstream / Downstream

- **Upstream**: 着地済みの MCP の spec 群（`mcp-kanade-tools`・`mcp-strict-errors`・`mcp-reload`〔読み直しの窓口 `request_reload` と、kanade を作り直す間の扱い〕・dump 系）・kanade の台本のキュー。
- **Downstream**: `sstp-receive`（EXECUTE GetStatus に同じ `scriptbusy` を使う）・`balloon-markers`（印を描くようになったら `hide` で消える経路がここで用意済みになる）・ぱすたの開発のセッション（SSP と areka で同じ待ち方ができる）。

## Existing Spec Touchpoints

- **Extends**: なし（完了した MCP の spec の振る舞いを SSP の新しい版へ合わせる）。
- **Adjacent**: `multi-ghost-runtime`（`crates/areka/src/mcp/resolve.rs` と kanade の `msg.rs` を触る・同じウェーブに置くなら触るファイルを先に挙げ合う）・`balloon-markers`・`sstp-receive`・`mcp-user-response`・`mcp-shiori-query`（areka 独自のツールを足す側・`tools/mod.rs` の表）。

## Constraints

- 定義は SSP の逐語を貼る（areka の言い換えをしない）。
- `scriptbusy` は SHIORI に見せない（正典）。
- 区分 A（開発者が起票を頼んだ）・版は **v0.2.0**（開発者「一番近いところのゴール」）。

## 申し送り（multi-ghost-runtime より）

- MCP の宛先は席で引く: `ActiveGhost` は `seat` を持ち、`active(world)` は席を起きた順に返す。`ghost_name` を省いたときは最も後に起きた席、名前が重なれば `mcp_ghost_name_ambiguous` を記録する（`crates/areka/src/mcp/resolve.rs`）。`check_script`・`dump_surface`・`dump_balloon` は宛先の席の `RuntimeWiring` を読む（`answer(world, seat, &args)`）。
- `get_active_ghost_list` は動いている全部の席を CRLF 区切り（末尾の改行なし）で返す。SSP 2.9.42 の形に合わせるときは、2 体以上の並びと省いたときの宛先の決まりを崩さないこと（試験は `crates/areka/src/mcp/resolve_seats_tests.rs`）。
- 詳しくは `.kiro/specs/completed/multi-ghost-runtime/design.md` の MCP の節。

## 2026-12-06 棚卸㊿の再測定（main a03fe3d2）
- 前提の変化: ✅ `multi-ghost-closing`（PR#555）が着地した＝同じウェーブに置けなかった相手が消え、依存の木の先頭。kanade の `msg.rs` は 650 行（止まりの理由の型が増えた）・`actor.rs` は 890 行（上限の近く＝足す分は兄弟の `actor_*.rs` へ・kanade の `lib.rs` に mod の行が 1 つ増える）。`StatusQuery` は `actor.rs` 151 行・`msg.rs` 313 行のまま。`crates/areka-session/src/reload.rs` は 829 行。✅ `idle-cpu-load` が `areka-mcp` の `tools/bridge.rs` に 1 行（`areka_actor::delivered()`）を足した。この spec は `tools/bridge.rs`・`server.rs` に触らない（前回の約束のまま）。前回からの続き: MCP は席で宛先を引く（上の申し送り）・Existing Spec Touchpoints の `multi-ghost-runtime` の記述は古い。
- 触るファイル: 定義＝`crates/areka-mcp/src/tools/{get_status 34, dump_balloon 40}.rs`。`hide` の値の検査と `-32602 Invalid params` の文＝`crates/areka-mcp/src/check.rs` 97（今は配列の要素の `enum` を見ない）か `handler.rs` 178。答え＝`crates/areka/src/mcp/{get_status 44, dump_balloon 234, dump_balloon_overlay 74}.rs`。`scriptbusy` の導き＝kanade の `crates/areka-kanade/src/{actor 890, msg 650（返事の型）, status 387}.rs` と台本の行列の持ち主（`schedule/` のどれか・設計・`schedule/boot.rs` と `change.rs` は避ける）。読み直しの間の旗は、kanade の中で済むか、本体が `crates/areka-session/src/reload.rs` 829 から席の読み直しの最中を読むか（問う関数を 1 つ足す）を設計で決める。文書＝`doc/ssp-mcp/{survey.md, areka-tools.md, get-status-diff-areka.md}` と 2.9.42 の `tools/list` の保存（新しいファイル）。
- 規模: 7〜10 タスクのまま（定義と保存 1・`scriptbusy` の導き 2・読み直しの間 1〜2・`hide` の検査と断り 1・描き直し 1〜2・文書 1）。
- 先に要るもの: 働きの上では無い。ファイルの重なり: `windows-rs-migration`（全部）だけ。`ghost-call` とは、こちらが kanade の `schedule/boot.rs`・`change.rs` に、あちらが `msg.rs`・`actor.rs`・`lib.rs` に触らなければ 0。`windows-rs-boundary-prep`・`seat-switch-target-race` とは 0。`idle-memory-growth` とは、あちらが kanade・`areka-mcp`・本体の `mcp/` に触らなければ 0。SSP の MCP を測るときは、同じ SSP の emo2 と 1 時間走る `idle-memory-growth` の待機の走りと時間をずらす。依存の席・emo-text の席は使わない。
- 優先度の区分: A（開発者「SSP の MCP 関係の実装や応答の感じが変わってるようだ…areka の挙動を合わせてほしい」）。
- 要件定義のモデル: Opus（定義は SSP の逐語・`scriptbusy` の意味は ukadoc の GetStatus・状態は kanade の今の問い合わせに乗る・読み直しの間は今の読み直しの窓口の印を読むだけで、新しい順の保証を作らない）。
- 分割の案: 切らない。
- 見つけた穴・古くなった記述: `doc/ssp-mcp/areka-tools.md` の 14・27・323 行「`ghost_name` を省くと起動中の 1 体」は、2 体のときは最も後に起きた席（`crates/areka/src/mcp/resolve.rs` 157 行）＝この spec の文書の更新で直す。
