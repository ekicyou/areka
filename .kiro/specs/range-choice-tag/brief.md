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

## 申し送り（`text-combine-upright` より・2026-12-24）

- 後に着地する側が、範囲の選択肢の中に `\![text,combine-upright,12]` を置いたテストを足す。1 字分の正方形の全部が押せることと、題と引数に `12` が入ることを見る。コードの変更は要らない。
- 出どころ: `text-combine-upright/design.md`「次の棚卸へ渡すこと」と「着地の順と重なり」。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `talk-flow-tags` が先に着地していたら、空の範囲の判定で、字の相手を `Speakers` から求める。旧形の選択肢の改行は、今のスコープだけに置く。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。

## 申し送り（`script-impact-tiers` より・2026-12-24）

- `script-impact-tiers` が先に着地していたら、増えた命令を `impact_of` に足す（鍵 `__q`）。足さないとコンパイルが止まる。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 申し送り（`choice-marker-styling` より・2026-12-31）

`choice-marker-styling` が実装まで済んだ。`design.md` の「ほかの spec との合わせ方」は、同 spec について「変える所は無い」と書いているが、次の所が要る。

- **`ChoiceSpan.marker`**: 台本の `\f[cursor*]` の上書きを、選択肢ごとに持つ欄である。`\__q` の範囲を開くときに、その場所の今の上書き（`TextLook.marker`）を写す。空の値を入れてもコンパイルは通るが、`\f[cursor*]` が範囲の選択肢に効かない。`\q` の写し方と同じにする。
- **範囲を継ぎ足すとき**: `state_reroute.rs` の `place_span` は、同じ選択肢の切れ端だけを 1 つにつなぐ（`is_rest_of_choice`・表示文が同じで、長さの和が表示文の字の数以下）。`\__q` の範囲は表示文の持ち方が `\q` と違うので、流れの `\s` で移るときにこの条件で足りるかを確かめる。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- **前提の変化**（着地した spec に合わせて、実装の前に設計へ足す）:
  1. 命令の種類を全部並べた `match` は `crates/areka-sakura/src/parallel.rs` の `read_in_flow`・`tag_name` と `break_position.rs` の `glyphs_of` にも在る。`RangeChoice`・`RangeChoiceEnd` の腕を足す。パラレルの流れの中では `\q`・`\_a` と同じく読み捨て、中断位置の字の数は 0 とする。
  2. 対の判定は、読み捨てた命令を除いた列（`compile.rs` と `check_script_judge.rs` の `effective`）に当てる。`append.rs` も `read_all` を通る。
  3. `crates/areka-emo-text/src/state_reroute.rs` は、範囲と `anchor_open` を別の場所へ移す。`OpenSpans` に替えるなら、ここも直し、開いたままの `\__q` を移すテストを足す。
  4. strict の点の数は、設計の 16 から増えている。数え直す。
- **見つけた穴（行数）**: `crates/areka-sakura/src/compile.rs` は 922 行で、設計の増分 93 行を足すと上限の 1,000 行を越える。`talk-flow-tags` の設計が決めた切り出し（選択待ちの時間の読みを `choice_timeout.rs` へ移す）を先に行うか、範囲の腕を子のファイルに置く。
- **触るファイル**: 設計の表に、上の `parallel.rs`・`break_position.rs`・`state_reroute.rs` と `crates/areka-runtime/src/impact_table.rs` を足す。`crates/areka/src/runtime_tests/` にテストを足すので、`crate-tangle-tests-home` の着地の後に、移った先へ置く。
- **規模**: 20 タスク。**先に要るもの**: `choice-marker-styling` の着地だけ。emo-text に新しいソースは足さない。`Cargo.lock` に触れない。
- **開発者の許し**: SSP の測りと実機の確かめで、本物のマウスを動かす。
- **優先度の区分**: A。
- **引き継ぐ申し送り**: dola は crates.io に公開している。`CueCommand` に種類を足すなら、公開 API の追加として次のリリースへ 1 項目申し送る。

## 申し送り（`balloon-link-hover` より・2027-01-01）

- **変わった事実**: 選択肢の上でマウスを止めると、`OnChoiceHover` を送り、続けて `balloon_tooltip` を尋ねて説明か行き先を出すようになった（`crates/areka-input/src/link_hover.rs`）。当たりの行（`ChoiceHitRow`）を引き、`SpanKind::Choice` の行なら `OnChoiceHover` を送る。
- **見直しが要る論点**: 範囲の選択肢が `SpanKind::Choice` の行で届くなら、ホバーの側に直しは要らない。別の種類で渡す設計なら、`link_hover.rs` の種類の分かれ目を直す。
- **足すテスト**: 範囲の選択肢の上で止まると `OnChoiceHover` が 1 回届くことを、1 本で固定する（Reference0 は範囲の文字、Reference1 は ID）。
- **参照先**: `.kiro/specs/completed/balloon-link-hover/design.md` の「Revalidation Triggers」。
