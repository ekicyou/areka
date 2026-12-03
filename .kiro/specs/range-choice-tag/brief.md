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

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）
- **前提の変化**（棚卸㉖の後）: 本体の分割で、入力は `crates/areka-input/src/`（`balloon.rs` 451・`balloon_pressed.rs` 195・`shell_box_handler.rs` 384）へ、時間切れの線は `crates/areka-runtime/src/talk_lifecycle.rs`（355・`ChoiceShown`）・`balloon_visibility_wait.rs`（`effective_display_end`）へ移った＝上の申し送りの `crates/areka/src/input_events/`・`emo2_boot/` のパスは古い。`\__q` は今も素通し（`decode.rs` 469 行目）・台帳の行は absent。dola の `pending_choices`（`cue/runtime.rs` 108 行目）・`choice_wait_began`（`sink.rs`）は棚卸㉖のまま。選択の送り口の記録が 2 行出る件も在る（`areka-input/src/balloon.rs` 226 行目・`shell_box_handler.rs` 296 行目）。`\_b[…,inline]` は `balloon-inline-image`（10-23 起票）が持つ。
- **触るファイル**: 台本の読み手 `crates/areka-parsers/src/sakura/{decode.rs 490, model.rs 185, mod.rs 55, lexer.rs 509}`（旧形 `\q0` の分）と `parse_bare_tag_tests.rs`／変換 `crates/areka-sakura/src/{compile.rs 588, anchor_pair.rs 68, lib.rs 51, drive.rs 620}`／dola `crates/dola/src/cue/{command.rs 358, sink.rs 159, runtime.rs 353}`／`crates/areka-ghost/src/sink.rs`（282）／emo-text `state.rs`（719）・`state_anchor.rs`（117）・`actor.rs`（840）・`lookahead.rs`（335）／`crates/areka-runtime/src/talk_lifecycle.rs`／`crates/areka/src/mcp/check_script_judge.rs`（153）と `doc/ssp-mcp/areka-tools.md`／`crates/areka-input/src/{balloon.rs, balloon_pressed.rs, shell_box_handler.rs}`／台帳 `sakura-script.toml` の `\__q` の行・`doc/COMPAT_ARCHITECTURE.md` §8。依存の追加は無い。emo-text の検査を今の `choice_anchor_tests.rs`（360）・`actor_choice_settle_tests.rs`（471）へ足せば emo-text の席を使わない。
- **規模**: 12〜17（10〜14 に旧形 `\q0` の 2〜3）。上限 20 の内。
- **先に要るもの**: 働きの上では無し（列の先頭）。v0.2.0 の未完了と重なる＝`multi-ghost-runtime`（`areka-input/src/balloon.rs`）・`bottom-row-text-clip`（`areka-input/src/balloon.rs`・`shell_box_handler.rs`・`actor.rs`）・`instant-to-interrupt-ticks`（`areka-input`・`areka-runtime` の数ファイル・dola）・`windows-rs-migration`。版の外では `talk-fast-forward`（`decode.rs`・`compile.rs`・dola の `runtime.rs`）・`balloon-font-file`（`actor.rs`）・`font-size-keywords`（`check_script_judge.rs`）。実機で範囲の選択肢を押して確かめる項目が要る見込み。静かな机・前後の全体テストの比べは要らない。
- **優先度の区分**: A のまま（開発者の 10-05 の問いから起票し、開発者が別の spec にすると決めた）。
- **要件定義のモデル**: Opus のまま（範囲の仕組みは `anchor-tag-canon` が先に作った・選択肢の種類を足すだけ）。
- **分割の案**: 切らない。
- **見つけた穴・古くなった記述**:
  - dola は crates.io に公開している。合図の種類（`CueCommand`）を足すと公開 API の追加になり、「種類が増えうる」の印も無い＝次のリリースへの申し送りに 1 項目足す（`anchor-tag-canon` と同じ扱い・棚卸㉔・㉖から持ち越し）。
  - 本文 Current State の `crates/areka/src/input_events/balloon.rs` の `hit_choice_row` は古い（`areka-input/src/balloon.rs`）。
