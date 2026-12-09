# Brief: mcp-user-response

> 起票: 2026-10-05 `/kiro-discovery`（開発者「エージェント目線でこんなツールがあったらいいな、面白いかも」「デスクトップマスコットのすそ野を広げる」）。

## Problem

エージェントは `sakurascript` で、ゴーストに選択肢（`\q`）や入力欄（`\![open,inputbox]` など）を出させることはできる。けれど、**利用者が何を選び、何を入力したかを知る道が無い**。なでる・クリックした、も同じ。選択の結果は SHIORI の `OnChoiceSelect`／`OnUserInput` へ行き、エージェントには戻らない。さくらスクリプトでは届かない穴で、SSP の MCP にも無い（押し出しも購読も無い）。

よその動向（Codex Pets・OpenPets・Vibe Island）は、「見せるだけ」から「その場で答えを返す」へ進んでいる。端末から離れた開発者が、ゴーストの選択肢でエージェントに答えを返せれば、デスクトップマスコットが「エージェントの体」になる。伺かを知らない Claude Code の利用者を呼び込む入口になる。

## Current State

- choice は kanade が扱う（`crates/areka-kanade/src/schedule/choice.rs`）。選ばれた結果は SHIORI へのイベントになるだけ。
- MCP には `get_log`（5 種別・通し番号 `since_id`）がある。利用者の操作は記録していない。
- MCP の返事を待つのは最長 10 秒（`REPLY_WAIT`）。後から答える仕組み `mcp::later` はある（まだ使う側は無い）。

## Desired Outcome

- エージェントが出した選択肢・入力欄の答えと、ゴーストへの操作（なでる・クリック・ダブルクリック・ドラッグなど）を、ツール 1 本（仮名 `wait_user_response`）で受け取れる。
  - `since_id` で続きから読める。
  - 指定した時間まで待てる（上限は 10 秒の壁の中で設計が決める）。
- エージェントが出した選択肢の答えでゴーストを煩わせるか、areka が先に受け取るかの区別がある（要件で決める）。
- 今ある `sakurascript` と組むと、「ゴーストに問わせて、利用者の答えでエージェントが続きを決める」流れが成り立つ。

## Approach

- 利用者の応答を、種別と通し番号付きで短い履歴に積む（`log_history` と同じ型）。ツールはそれを `since_id` で返す。
- 待つ指定があるときは、`mcp::later` に預けて、届くか期限で答える。
- 選択肢の ID の名前空間で、エージェント由来の選択を見分けるかは要件で決める。`\q[タイトル,ID]` の ID は正典では SHIORI への Reference になる。

## Scope

- **In**:
  - 利用者の応答の履歴。
  - 受け取るツール 1 本。
  - エージェント由来の選択の見分け方。
- **Out**:
  - サーバーからの押し出し（Claude Code の channels は研究プレビュー・MCP の購読は後で検討）。
  - 選択肢を出すツール（`sakurascript` で足りる）。
  - 同意の窓（`script-impact-tiers`）。

## Boundary Candidates

- 応答の履歴（kanade の choice・入力欄・マウスのイベントから積む）。
- ツールと待ち（`mcp::later`）。

## Out of Boundary

- ゴーストの台本の書き方（エージェントのスキル・文書の側）。

## Upstream / Downstream

- **Upstream**:
  - `mcp-author-tools`（独自ツールの登録口）
  - `mcp-kanade-tools`（`sakurascript` が実際に再生される）
  - `mouse-drag-events`（ドラッグの出来事）
- **Downstream**: エージェントの状態や約束ごとを配るスキル・文書（覚え書き）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - kanade の列（`mouse-drag-events`・`mcp-kanade-tools`・`balloon-lifecycle-events`）。choice とマウスのイベントの配線を触るので、同じウェーブに置かない。

## Constraints

- 選択肢の正典: `\q`・`OnChoiceSelect`・`OnChoiceSelectEx`・`\![open,inputbox]`・`OnUserInput`・`OnUserInputCancel`。出典は https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html と https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html 。
- クリック待ちを自動で作らない（開発者裁定「クリック待ちは台本の明示 `\x` だけ」）。このツールは、待つ主体がエージェントの側にあり、ゴーストの再生は止めない。
- 規模の見立て: M〜L（12〜18 タスク）。

## 2026-12-07 棚卸51の再測定（main 92e740f6）

- **前提の変化**: 先に要った `mcp-kanade-tools`・`mcp-author-tools` は着地した（働きの上の先頭）。`mouse-click-wheel-events` が着地し、単押しのクリックとホイールも SHIORI へ送るようになった（送る所は `crates/areka-input/src/{click.rs 207, wheel.rs 81}`）＝履歴に積める出来事が増えた。入力欄は `inputbox-user-input`（未完了）がまだ作っていない＝働きの前提ではない（範囲を絞るか、着地を待って入れるかは要件の議題）。入力の配線は別のクレートへ移った＝選択とアンカーの知らせ `crates/areka-input/src/choice_drain.rs`（500）・ドラッグ `drag.rs`（168）・移動とダブルクリック `lib.rs`（590）。バルーンの 3 つの出来事は `crates/areka-runtime/src/talk_lifecycle.rs`（355）。後から答える仕組み `later` は `crates/areka/src/mcp/mod.rs`（`McpLater` 41 行）にあり `dump_surface`・`dump_balloon` が使う。手本の履歴は `crates/areka-session/src/log_history.rs`（583）へ移り、時刻を `windows` の `GetLocalTime` で取る。待つ上限 `REPLY_WAIT` は `crates/areka-mcp/src/tools/mod.rs` 36 行の 10 秒のまま。
- **触るファイル**: 新規＝`crates/areka-mcp/src/tools/<ツール>.rs`・`crates/areka/src/mcp/<ツール>.rs`・応答の履歴（積む側の `areka-input` の中に置く＝`areka-session` は `areka-input` の上の層で、`areka-runtime` は `lib.rs` が移行の一覧に在る）と各兄弟テスト／追記（`doc/ssp-mcp/areka-tools.md` の ⑹ の表のとおり）＝`crates/areka-mcp/src/tools/{mod.rs 251, tools_own_tests.rs 47, tools_own_socket_tests.rs 436}`・`crates/areka-mcp/src/handler.rs`（180）・`crates/areka/src/mcp/mod.rs`（174）・`doc/ssp-mcp/areka-tools.md`（405）／積む 1 行ずつ＝`crates/areka-input/src/{choice_drain.rs, drag.rs, lib.rs, click.rs, wheel.rs}`（バルーンの 3 つも入れるなら `talk_lifecycle.rs`）。kanade には触らない（履歴は UI 側で積む）。
- **規模**: 12〜18 タスクのまま（クリックとホイールは積む 1 行ずつ）。切らない。
- **先に要るもの**: 無し（先頭）。`log-history-byte-cap`（未完了・版に縛らないバグ）は手本の側の直しで、働きの前提ではない＝型を使い回さずに写し、バイトの上限はこちらの要件で決める（使い回すと `log_history.rs`〔移行の一覧に在る〕に触る）。同じウェーブに置けない相手: 手順の表のファイルを触る `mcp-shiori-query`／`areka-tools.md` を触る `script-impact-tiers`・`check-script-arg-checks`・`range-choice-tag`・`inputbox-user-input`・`sakura-embed-directive`／`areka-input/src/lib.rs` を触る `mouse-hover-event`。ぶら下がるもの: 0 本（下流はエージェント向けのスキル・文書）。
- **優先度の区分**: A（開発者の依頼「エージェント目線でこんなツールがあったらいいな」に応えた案を開発者が残した）。
- **要件定義のモデル**: **Opus に改める**（分かれ目にどれも先例がある＝エージェント由来の選択を SHIORI へ送らない形は `script:` の選択肢・待ちは `later`・履歴は `log_history.rs` の型）。
- **見つけた穴・古くなった記述**: Current State の「`mcp::later` はある（まだ使う側は無い）」と `crates/areka/src/input_events/`・`crates/areka/src/log_history.rs`・`emo2_boot/talk_lifecycle.rs` の位置は古い（上の今の位置）。履歴へ時刻を付けるなら `GetLocalTime` を写さない（`windows` の新しい呼び出しになる）。アンカーには `script:` の約束が無い＝エージェントが出したアンカーの答えでゴーストを煩わせない道は今も無い（履歴に入れるかは要件で決める）。議題は 2 つのまま（入力欄を待つか範囲を絞るか・履歴を UI 側で積むか kanade 側で積むか）。
- **v0.2.0 の間の割り込み**: 可（触るファイルはどれも移行の一覧に無い。ただし履歴を `areka-input` に置き、`log_history.rs` を使い回さず、時刻に `GetLocalTime` を使わないこと。`script-impact-tiers` とは `areka-tools.md` が重なるので同じウェーブに置かない。選択肢を押して答えが返る実機の確かめは画面の操作の机で足り、静かな机は要らない）。

## 申し送り（log-history-byte-cap より）

- 手本の MCP の記録の履歴は、種類ごとに件数 1,000 件とバイトの合計 2 MiB（`label`・`name`・本文の UTF-8 の長さの和）の両方で上限を持つ形で着地した。積んでから両方が上限の内になるまで同じ種類の最古から捨て、捨てる働きはログを出さず番号を進めない。`label`・`name`・本文はどれも 4,096 字で切って ` ...(truncated)` を付け、`shrink_to_fit` で握る大きさを長さに縮める（`fit_text`・冪等・作る側と積む入口の両方で当てる）。
- 写すときに見直す論点: 利用者の操作の履歴でも同じ「件数とバイトの両方の上限・積んでから最古を捨てる・1 件の最大が上限の内にあることのコンパイル時の確かめ」を採るか、上限の値と数える欄をどう決めるか。試験は「積むたびに列から数え直した和と持っている和を比べる」「残る全記録の欄で `capacity() == len()`」「1 回の積みで何件も捨てる場面」が手本にある。
- 参照先: `.kiro/specs/completed/log-history-byte-cap/design.md` の「Components and Interfaces > log_history」・「Testing Strategy」、`crates/areka-session/src/log_history_cap_tests.rs`。
