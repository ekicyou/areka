# Brief: range-choice-tag

> 2026-10-05 `/kiro-discovery` で起票。「バルーンのリンクと OS の連携」の 7 本の 1 本（roadmap の同名の節が分け方の正本）。開発者裁定（同日・議題 4）＝`anchor-tag-canon` に足さず、別の spec にして `anchor-tag-canon` の後に作る。

## Problem

- **利用者**: 文字の 1 行より大きな範囲（複数行・画像のバナー）を 1 つの選択肢にしたいゴースト作者。
- 正典の `\__q[ID,...]…\__q`（ukadoc）＝「\__qがくるまでの範囲を選択肢とする。ID仕様は、Onやscript:で始まるものが特別扱いされる点や、ID引数の扱いまで含めて\qと同じ」「改行、\_l[50,50]カーソル移動も可能で、画像を貼れば画像が選択肢になる」。
  - 例: `\__q[script:\j[https://example.com/]]\_b[banner.png,inline]\__q`＝バナーを押すとサイトが開く。
  - 例: `\__q[OnTest,ref]今日のおすすめ\n（クリックで詳しく）\__q`＝2 行のどこを押しても同じ選択肢。
- areka では `\__q` を読まず、範囲の中身はただの文字として出て、押しても何も起きない。

## Current State

- `\__q[…]` と閉じの `\__q` は `crates/areka-parsers/src/sakura/decode.rs` の素通しの腕で `Raw` になり、`compile.rs` が捨てる。
- 網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の `\__q` の行は「無い」・引受先なし。
- `anchor-tag-canon` の brief に「`\__q` の仕組みは実装済み」とあったが誤り（本 discovery で同 brief を直した）。
- 選択肢の当たりの行は `crates/areka/src/input_events/balloon.rs` の `hit_choice_row`（1 行の選択肢）。範囲の当たりは `anchor-tag-canon` が作る。

## Desired Outcome

- `\__q[ID,…]…\__q` の範囲（複数行・カーソル移動・画像を含む）全体が 1 つの選択肢として押せ、`\q` と同じ選択肢の待ち・タイムアウト・`OnChoiceSelect(Ex)`・`On` で始まる ID・`script:` が動く。普通のバルーンとシェルの中の箱の両方で。
- 自動改行が行われる（ukadoc「\q[]タグと異なり、自動改行も行われる」）。
- 選択中の見た目は既定の 1 種類（選択肢の飾り分けは `choice-marker-styling`）。

## Approach

- `anchor-tag-canon` が作る「範囲を押せるようにする」仕組み（範囲の当たりの行の集合）をそのまま使う。違うのは結論が選択肢（待ちの柵・タイムアウト・選択肢のイベント）であること。
- `script:` は `choice-script-prefix` の道を通す。

## Scope

- **In**: `\__q` の読み込み・コンパイル・範囲の当たり・選択とホバーの見た目・選択肢の待ちとイベント・箱の中・決定論テスト・台帳の行。
- **Out**:
  - 選択肢の飾り分け（`choice-marker-styling`）。
  - 右クリックのコピー・ホバーの説明（`link-context-copy`・`balloon-link-hover`。本 spec の後に作るので範囲の選択肢もそこで拾う）。

## Boundary Candidates

- 読み込みとコンパイル（範囲の開きと閉じ）。
- 範囲の当たりと選択肢の結論（input_events）。

## Out of Boundary

- アンカー `\_a`（`anchor-tag-canon`）。

## Upstream / Downstream

- **Upstream**: `anchor-tag-canon`（範囲の仕組み）・`choice-script-prefix`（`script:`）。
- **Downstream**: `link-context-copy`・`balloon-link-hover`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `anchor-tag-canon`（同じ範囲の仕組み・brief を直した）・`choice-marker-styling`。

## Constraints

- 文字とバルーンの列と台本のコンパイルの列（`anchor-tag-canon` の次）。
- 画像の選択肢は `\_b[…,inline]` の対応の状況に依る（要件の段で確かめる）。
- 段: 優先（バルーン関係）。規模の見込み M（10〜14）。

## 2026-10-10 `areka-P0-anchor-tag-canon` の完了時の申し送り

- **ついでに直す 1 件（選択の送り口の記録が 2 行出る）**: 選択の送り先が消えているとき、送り口の `warn!`（`crates/areka/src/input_events/balloon.rs` の `BalloonWiring::send_selection`）と、呼び手の `error!`（普通のバルーンは `balloon_pressed.rs` の `on_balloon_pointer_pressed`、箱は `shell_box_handler.rs` の `send_selection`）が、同じ名前で 1 行ずつ出る（選択肢は `choice_selection_send_failed`、アンカーは `anchor_selection_send_failed`。名前の表は `balloon.rs` の `selection_events`）。完了 `areka-P0-choice-interact` からある軽い件で、`anchor-tag-canon` でアンカーにも写った。本 spec は `\__q` の範囲の当たりで同じ送り口と `balloon.rs`・`shell_box_handler.rs` を触るので、そのときに 1 回の失敗につき 1 行へ揃える（どちらを残すかは設計で決める）。動きは変えない。

## `balloon-text-bugs` からの申し送り（2026-10-16 着地）

- バルーンの時間切れの判定は、もう `TextLayerRuntime::choice_active` を読まない。選択肢つきのトークは、可視性の線の合図 `ChoiceShown` で覚え、トークの終わりの時刻から測り直す（`crates/areka/src/emo2_boot/balloon_visibility_wait.rs` の `effective_display_end`）。範囲の選択肢でも時間切れを正しく扱うには、`crates/areka/src/emo2_boot/talk_lifecycle.rs` の `BalloonLifecycleSink` が範囲の選択肢の cue でも `ChoiceShown` を 1 回送ればよい。
- `choice_active` の意味は「済んでいない選択肢があるか」に変わった（押した場所の選択肢は済み・選択肢の時間切れと中断ではトークの終わりに全部済む）。範囲の選択肢も済みの境目（`ActorTextState::settled`）に乗る形で作る。押下の選択は dispatcher の受け口を通って kanade へ届く（`DispatcherMsg::Choice`／`Anchor`）。

## audit-parsers-sakura の申し送り（2026-11-06 同 spec のタスク 8.1 の `/kiro-discovery` で追記）

- **追記の件: 旧形の `\q0[ID][タイトル]` を選択肢として出す**（区分 C・ukadoc の「[旧仕様] 選択肢」）。今の areka は旧形を見えない Raw として捨てる（完了した spec の要件 5.3）。`audit-parsers-sakura` の指摘 26 は、旧形の字が吹き出しに漏れるのを止めるところまでにした（同 spec の design.md「設計の討議で確定した 7 件」の 3）。SSP は同じ台本で旧形を**選択肢**として出し、タイトルだけが見え、選択待ちと時間切れのトークまで動いた（同 spec の research.md 11 節・2026-11-05 に SSP の MCP で測った・台本 `\0\b[2]\![set,choicetimeout,20000]A\q0[OnMeasureYes][はい]B\q1[OnMeasureNo][いいえ]C`）。
- **なぜこの spec へ**: 触る場所が同じ＝選択肢の読み（`crates/areka-parsers/src/sakura/lexer.rs` の `legacy_q_title_end`・`legacy_q_star` と `decode.rs` の旧形の見分け）と、選択待ちの区切り（`crates/areka-sakura/src/compile.rs` の `\q` の合図を数える条件・`drive.rs` の選択肢の ID の一覧）。旧形を `\q[タイトル,ID]` と同じ合図へ写せば、下流は区別しなくてよい見込み。
- **規模**: +2〜3 タスク（読みの写し・旧形の通し番号の扱い・テスト）。旧形の通し番号（`\q0`・`\q1`）が並びや ID の扱いに効くかは、要件の段で ukadoc を引き、読めない点は SSP の MCP で測る（打つ前に許し）。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）
- **前提の変化**: `balloon-append-tags`（`\C`・`\*`）が着地し、選択肢の待ちを次のトークへ引き継ぐようになった。範囲の選択肢の開きは次の 3 か所で選択肢として数える必要がある。どれも今は `\q` の形だけを見る: ⑴ `areka-sakura` の `append.rs` の `read_append`（引き継ぐ ID を集める） ⑵ dola の `cue/runtime.rs` の `pending_choices`（ここに無いと区切りで止まらない・`\c` で消えた選択肢もここから外す） ⑶ `compile.rs` の `has_choice`。
- **前提の変化 2**: 追記の始まりは、まだ現れていない字を切り、開いているアンカーを閉じる（emo-text の `state_append.rs` の `start_append`・`trim_spans`）。開いたままの範囲の選択肢を同じ所でどう閉じ、題をどう作り直すかを要件で決める。`\q` は題が先に決まるので、ここで作り直すのはアンカーだけ。
- **触るファイル**: `crates/areka-parsers/src/sakura/{decode.rs 494, model.rs 189, lexer.rs 509}`／`crates/areka-sakura/src/{compile.rs 667, anchor_pair.rs 68, append.rs 35, drive.rs 794}`／`crates/dola/src/cue/{command.rs 366, sink.rs 165, runtime.rs 433}`／`crates/areka-ghost/src/sink.rs`／emo-text の `state.rs`（797）・`state_anchor.rs`・`state_append.rs`・`actor.rs`（888）・`lookahead.rs`（394）／`crates/areka-input/src/{balloon.rs, balloon_pressed.rs, shell_box_handler.rs}`／`crates/areka/src/mcp/check_script_judge.rs` と `doc/ssp-mcp/areka-tools.md`／台帳 `sakura-script.toml` の `\__q` の行（absent・持ち主なし）・`doc/COMPAT_ARCHITECTURE.md` §8。
- **規模**: 13〜18（引き継ぎの分で 1 増えた）。切らない。
- **先に要るもの**: 働きの上では無し。`parallel-visual-script`・`talk-fast-forward`・`talk-flow-tags` とは `compile.rs`・`decode.rs`・dola の `cue/` が重なる。画像の範囲（`\_b[…,inline]`）は `balloon-inline-image` が作るので、無くても進められる。
- **優先度の区分**: A。**要件定義のモデル**: Opus（範囲の仕組みはアンカー、引き継ぎは `balloon-append-tags` が先例）。
- **古くなった記述**: 10-16 の申し送りの「`BalloonLifecycleSink` が範囲の選択肢の cue でも `ChoiceShown` を送ればよい」は要らない見込み。待ちの始まり（`choice_wait_began`）でも `ChoiceShown` を送るようになった（`crates/areka-runtime/src/talk_lifecycle.rs`）。10-10 の「ついでに直す 1 件」（記録が 2 行出る）は済んでいる。本文の `crates/areka/src/input_events/balloon.rs` は `crates/areka-input/src/balloon.rs`、`emo2_boot/` の 2 本は `crates/areka-runtime/src/`。
- **引き継ぐ申し送り**: dola は crates.io に公開している。`CueCommand` に種類を足すなら、公開 API の追加として次のリリースへ 1 項目申し送る。
