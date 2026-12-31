# Brief: seriko-script-triggers

> 2026-10-10 棚卸㉓で `areka-P0-seriko-trigger-intervals` から切り出した。同 spec が 22〜27 タスクで上限の 20 を超え、しかもこの部分だけが台本の読み手・台本のコンパイル・運び手の名前の表という別の列のファイルを触るため。サーフェスアニメーションのテーマの 2 本目（1 本目は口パクの `seriko-trigger-intervals`）。

## Problem

- **ゴーストの作者**: 台本から呼ぶアニメーションが動かない。
  - `yen-e`（台本の `\e` が来たときに再生する）が動かない。
  - 台本のタグ `\i[ID番号]`（今のスコープの側で、指した番号のアニメーションを表示する）が効かない。
  - `never`（自動では動かず、`\i` などで呼ばれたときだけ再生する）は、呼ぶ手段が無いので一度も動かない。
  - `animation*.name` で付けた名前を、`\i` の ID の代わりに使えない。
- **開発者**: 持ち主の spec が居なかった。網羅台帳で 4 行とも担当なし。

正典の出どころ（ukadoc の文書 MCP で引いた見出し。文は要約）:

- `yen-e`（descript_shell_surfaces・https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#yen-e ）: 台本で `\e` が来たときに実行する。
- `never`（同・https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#never ）: 自動では実行しない。ほかのアニメーションからの `start`・`alternativestart` などの呼び出しか、台本の `\i[*]` などの命令でだけ再生する。
- `\i[ID番号]`（list_sakura_script・https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_i_ID%E7%95%AA%E5%8F%B7_ ）: 今のスコープの側に、その番号のサーフェスアニメーションを表示する。`animation*.name` で定義した文字列を ID の代わりに使える。
- `animation*.name,定義名`（descript_shell_surfaces・https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation*.name%2C%E5%AE%9A%E7%BE%A9%E5%90%8D ・SSP 2.8.24）: アニメーションの名前。番号と同じように、`\i[]`・`\![anim]`・`start`・`stop` などの ID の欄に使える。

## Current State

今の木（main `ee3af616`）で確かめたこと。

- 台本の読み手: `crates/areka-parsers/src/sakura/decode.rs` は `\i` を「subset 外の正準タグ」の腕（`decode_passthrough_tag`）で、「知らないタグ」の印を付けた素通しの `Raw` にする。
- 台本のコンパイル: `crates/areka-sakura/src/compile.rs` は、`\e` の腕（`Instruction::End`）で終わりの理由を決めて走査を打ち切るだけで、cue を出さない。`Raw` は控えめな記録を残して捨てる。
- seriko: 全部の cue を受け取っている。汎用の運び手は、cue の受け口（`crates/areka-seriko/src/actor.rs` の `handle_message`）が名前 `bind` だけを開封し、ほかの名前は読み飛ばす。
- 運び手の名前の表: `crates/areka/src/emo2_boot/consumer_ledger.rs` の `canonical`（ファイルは 943 行＝上限 1,000 の近く）。表と受け手の選別がずれないことを、兄弟のテスト `consumer_ledger_agreement_tests.rs` が確かめる。MCP の `check_script`（`crates/areka/src/mcp/check_script*.rs`）はこの表を引いて「知らない `\!`」を答える。
- シェルの読み手: `crates/areka-parsers/src/shell/decode.rs` の `decode_animations` が値にするのは、接尾辞が `interval` の行と `pattern` で始まる行だけ。`animation*.name` の行は黙って落ちる（記録なし）。型 `Animation`（同じフォルダの `model.rs`）の欄は `id`・`interval`・`patterns` の 3 つで、この型を直書きしているファイルは 23。
- seriko の表: `crates/areka-seriko/src/table.rs` は `yen-e`・`never` を `Interval::Other` の腕で、元の綴りを添えた控えめな記録を残して採らない。
- 網羅台帳: `yen-e`・`never` は `vocabulary-only`・担当なし、`animation*.name` は `absent`・担当なし（`doc/ukadoc-coverage/ledger/assets.toml`）。`\i[ID番号]` は `absent`・担当なし（`sakura-script.toml`）。

## Desired Outcome

- `yen-e` のアニメーションが、台本の `\e` で 1 回再生される。
- `\i[ID番号]` で、今のスコープの今のサーフェスにある、その番号のアニメーションが 1 回再生される。番号の代わりに `animation*.name` の名前でも呼べる。
- `never` のアニメーションは自動では動かず、`\i` で呼ばれたときだけ動く。
- 指した番号・名前が今のサーフェスに無いときは、記録を残して何もしない（黙って捨てる経路を作らない）。

## Approach

- 台本の読み手で `\i` を腕にし、コンパイルが汎用の運び手（`\!` コマンドと同じ 1 本の口）へ載せる。新しい個別の型は作らない（決まり「`\!` コマンドは汎用の運び手 1 本」）。
- `\e` は、コンパイルの終わりの腕が、台本を切り詰める前に「台本の終わり」の知らせを同じ運び手で 1 つ出す。
- seriko は、受け口で自分宛ての名前（今は `bind` だけ）に 2 つを足して開封する。運び手の名前の表に同じ 2 つを登録し、一致のテストと `check_script` の表を揃える。
- シェルの読み手が `animation*.name` を落とさずに運ぶ。型 `Animation` に欄を足すと直書きの 23 ファイルが壊れるので、欄を足す形と、面ごとの別の表で運ぶ形を設計で比べる。
- 再生は、`seriko-trigger-intervals` が入れる「引き金が来たら 1 回流す」の形にそのまま乗せる。時計を増やさない。

## Scope

- **In**:
  - interval の `yen-e`・`never`。
  - 台本のタグ `\i[ID番号]`（番号と、`animation*.name` の名前）。
  - `animation*.name` の読み。
  - 決定論のテスト・運び手の名前の表の登録と一致のテスト・網羅台帳の 4 行・実機の確かめ（`\i` と `yen-e` を持つ検体。`seriko-trigger-intervals` の検体に足せるなら足す）。
- **Out**（別途）:
  - `\i[ID,wait]`・`\__w[animation,ID]`（アニメーションの終わりまで台詞を待たせる＝台本の進行との同期が要る）。
  - `\![anim,…]` 系のタグ。`start`・`stop`・`alternativestart` などの、アニメーションから別のアニメーションを呼ぶメソッド。`animation*.name` の名前はこれらの ID の欄にも使えると正典は書くが、タグとメソッドの側が無いので、この spec は `\i` で使う所までを持つ。
  - `talk`・`runonce`・`periodic`（`seriko-trigger-intervals`）。`+` の組み合わせ（`seriko-interval-combinations`）。

## Boundary Candidates

- 台本の読み手の `\i` の腕と、コンパイルの `\e` の知らせ（`areka-parsers` の `sakura/`・`areka-sakura` の `compile.rs`）。
- 運び手の名前の表（`consumer_ledger.rs` と一致のテスト）。
- シェルの読み手の `animation*.name`（`shell/{model,decode}.rs`）。
- seriko の表と受け口（`table.rs`・`actor.rs`・`looper.rs`）。

## Out of Boundary

- 台本の進行そのもの（kanade・dola の cue）の作り替え。知らせを運び手に載せる以上は変えない。
- 合成と描画（emo-compose・emo-present）。

## Upstream / Downstream

- **Upstream**: `seriko-trigger-intervals`（「引き金が来たら 1 回流す」の形と、seriko の同じファイル）。台本のコンパイルの列では `anchor-tag-canon` の後。
- **Downstream**: `\i[ID,wait]`・`\![anim,…]`・`start` ほかを持つ次の spec（別途）。`seriko-interval-combinations` とは seriko の `table.rs`・`looper.rs` を分け合うので直列。

## Existing Spec Touchpoints

- **Extends**: `seriko-trigger-intervals` の範囲から `yen-e`・`never`・`\i[ID番号]`・`animation*.name` を引き取る。
- **Adjacent**: `anchor-tag-canon`・`choice-ranges-one-function`・`balloon-font-file`・`choice-marker-styling`・`talk-fast-forward`・`balloon-markers`・`text-typesetting`（台本の読み手と `compile.rs`）。`mcp-author-tools`（完了。運び手の名前の表と `check_script` の表を揃えるテストを持つ）。読み手の `shell/{model,decode}.rs` を触る `draw-methods-canon`・`collisionex-regions`・`element-clipping-option`・`animated-image-import`。

## Constraints

- `consumer_ledger.rs` は 943 行。登録の行だけを足し、テストは兄弟のファイルへ置く。1,000 行を超えるなら先に分ける。
- 新しい運び手の名前は、必ず表に登録し、一致のテストに載せる（表に無い名前は `check_script` が「知らない」と答える）。
- 1 フレーム遅らせる解は取らない。`\e` の知らせと再生の始まりを同じフレームで解く。時刻は正確に扱う（待ち時間を丸めない）。
- アニメのエンジンは sakura と seriko の 2 つのまま。3 つ目の時計を作らない。
- テストは兄弟のファイルへ。1 ファイル 1,000 行以下。ログの無い失敗の経路を作らない。

## 2026-10-10 棚卸㉓の測定（main `ee3af616`）

- **触るファイル**:
  - `crates/areka-parsers/src/sakura/decode.rs`（477 行・`\i` の腕。命令の型を足すなら同じフォルダの型のファイルも）
  - `crates/areka-sakura/src/compile.rs`（411 行・`\e` の知らせと `\i` を運び手へ載せる）
  - `crates/areka/src/emo2_boot/consumer_ledger.rs`（943 行）と `consumer_ledger_agreement_tests.rs`、表を引く `crates/areka/src/mcp/check_script*.rs`（揃えるテストが赤になった分だけ）
  - `crates/areka-parsers/src/shell/{model.rs, decode.rs}`（`animation*.name`）
  - `crates/areka-seriko/src/{table,actor,looper}.rs` と兄弟のテスト
  - `doc/ukadoc-coverage/ledger/assets.toml` の 3 行（`yen-e`・`never`・`animation*.name`）と `sakura-script.toml` の 1 行（`\i[ID番号]`）
- **規模**: 8〜10 タスク。
- **先に要るもの**: `seriko-trigger-intervals`（働きと seriko のファイル）。ファイルの順として `anchor-tag-canon`（台本の読み手と `compile.rs`）の後。
- **優先度の区分**: A（開発者 10-05「口パクの `talk` が動かない」→ 優先度を高へ。切り出し元の区分を引き継ぐ）。
- **要件定義のモデル**: Fable（`\e` の知らせと再生を同じフレームで解く時刻の判断・正典が黙っている所の決め）。
- **議題**（答えで作業が変わるものだけ）:
  1. `\i` が指せるアニメーション。`never` だけか、interval が何であっても 1 回流すか。再生の途中でもう一度呼ばれたら頭からやり直すか。正典は「表示する」とだけ書く。
  2. `\e` を書かずに終わった台本と、途中で中断された台本で、`yen-e` を起こすか。正典は「`\e` が来た時」とだけ書く。
  3. `animation*.name` の名前が 2 つのアニメーションで重なったとき・数字だけの名前（番号と見分けが付かない）のとき、どちらを採るか。正典は黙っている。

## 2026-10-10 `areka-P0-seriko-trigger-intervals` の完了時の申し送り

出どころは `completed/areka-P0-seriko-trigger-intervals/tasks.md` の Implementation Notes（7.1・8・9.1・9.2）。前提の `seriko-trigger-intervals` は 2026-10-10 に着地した（「引き金が来たら 1 回流す」の形ができた）。

- **台帳の `yen-e`・`never` の行は触っていない**（`doc/ukadoc-coverage/ledger/assets.toml`）。2 行の備考は今も「`normalize_interval` が名前として認めるのは駆動する 3 つの語（`bind`・`random`・`bind+random`）だけ」「実際にアニメーションを駆動するのは `random` と `bind+random` の 2 語だけ」と書く。今は、名前として認める語が 6 つ（`bind`・`random`・`bind+random`・`runonce`・`periodic`・`talk`）、動く語が 8 つ（`random`・`bind+random`・`sometimes`・`rarely`・`always`・`runonce`・`periodic`・`talk`）。本 spec がこの 2 行を実装済みへ移すときに、備考ごと書き直す。
- **seriko の形**（上の「棚卸㉓の測定」の「触るファイル」に足す）: 引き金の判定は `trigger.rs` の `Armed`（一番上の面でも部品でも同じ型。開始の時刻は判定の時刻でなく、出来事の時刻を返す）、一番上の配線は `looper_trigger.rs`、部品の配線は `parts_trigger.rs`。始まった再生は抽選の再生と同じ表に入り、同じ進み方をする。`\i[ID]` と `yen-e` の「1 回流す」は、この「始めるなら何時に始まったことにするか」を返す形に乗せられる見込み。`looper.rs` は 924 行・`table.rs` は 900 行＝足すなら兄弟のファイルへ。
- **検体と実機の手順を使い回せる**: `crates/areka-seriko/tests/fixtures/trigger-intervals/`（`surfaces.txt` と README）。面 9100〜9104 は、emo2 が既定の着せ替えで出す立ち絵と同じ絵を element定義で重ねてあり、emo2 の `surfaces.txt` の末尾へ書き足して使う（番号は当たらない）。README の「実機の確かめ」に、写しの作り方・記録の絞り・判定の検索語が在る。`never`・`yen-e` の面を足すなら、9105 から先の番号で同じ立ち絵を使える。
- **実機で台本を流す道具がまだ無い**: areka の MCP の `sakurascript` は `NG:not implemented yet` を返す（`mcp-kanade-tools` の持ち物）。`seriko-trigger-intervals` は、写しの `boot.lua` が台本 1 本を返す形で流した（走行 1 回につき台本 1 本・途中で送れない）。`\i[ID]` を台詞の途中で何度も送る確かめは、`mcp-kanade-tools` の後の方が楽。

## 2026-10-30 `seriko-pattern-calls` の要件の議論からの申し送り（議題 2・開発者「承認」）
- interval の `never` のアニメーションを「呼ばれるだけの相手」として seriko の表に載せる所（抽選はしない）は `seriko-pattern-calls`（要件 11）が持つ。この spec は同じ相手へ `\i[*]` の口を足すだけになる（`yen-e`・`animation*.name` はこの spec のまま）。

## 2026-12-09 棚卸54の再測定（main 57d06c26）
- **版**: 版に縛らない列のまま（棚卸54の決め）。`shell-hover-animation`（v0.4.0）とは seriko の同じファイルを分け合うだけで働きの依存は無い＝列の順を入れ替え、`shell-hover-animation` が先でもよい。同じウェーブには置かない。
- **先に要るもの**: 働きの上では無し（先頭）。受け手の表は `crates/areka-runtime/src/consumer_ledger.rs`（419）と見本 `consumer_ledger_{tests,agreement_tests}.rs`・`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`。型 `Animation`（`shell/model.rs:123`）の欄は今も id・interval・patterns＝`animation*.name` は今も読まない。
- **触るファイル**（行数）: `areka-parsers/src/sakura/decode.rs`（490）・`areka-sakura/src/compile.rs`（589）・受け手の表と見本・`areka-parsers/src/shell/{model.rs 638, decode.rs 861}` か新しい転記のファイル・seriko の `table.rs`（646）・`actor.rs`（948）・`looper.rs`（921）・`trigger.rs`（287）・`looper_trigger.rs`（336）・`parts_trigger.rs`（186）・`looper_calls.rs`（343）・`parts_calls.rs`（298）・台帳の 3 行。`actor.rs`・`looper.rs` は 1,000 行の手前＝足すなら兄弟へ。依存の追加は無い。
- **規模**: 7〜10 のまま。**優先度の区分**: A のまま。**要件定義のモデル**: Opus のまま。**分割の案**: なし。
- **同じウェーブに置けない相手**: `shell-hover-animation`・`seriko-interval-combinations`・`seriko-animation-options`（seriko の同じファイル）・受け手の表に行を足す spec・台本の読み手と `compile.rs` を触る spec（`window-timed-directives` ほか）。
- **見つけた穴・古くなった記述**: 台帳 `assets.toml` の `yen-e` の行の備考は今も「駆動する 3 つの語」（7943 行目）と書く。`\e` の知らせと、閉じ忘れたリンクを閉じる cue との前後は設計で決める。

## 申し送り（キーフレームの文法より）

- `animation*.name` は、`keyframe-definition`（キーフレームの書き方の読み取り）と `keyframe-script-control`（台本から名前で指す）も使う。先に着いた方が読み取りを作り、もう一方は使う。同じ番号の行に `animation*.keyframe` も増えるので、名前の運び方は「pattern の外の、番号ごとの事実」をまとめて持てる形が合う。正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md) の 5 章。

## 申し送り（`seriko-interval-combinations` より・2026-12-12 の完了時の棚卸）

- `yen-e`・`never` を含む `+` の組み合わせは、動かさずに `warn!`（面の番号・animation の番号・元の綴り・理由）を 1 行残す。`yen-e` を組み合わせでも動かすかは、この spec が決める。足す場所は `crates/areka-parsers/src/shell/interval.rs` の語の表と、`Interval` の 3 つの見分け（`model.rs`）。`decode.rs` の `normalize_interval` は無い。
- 引き金を足すときは、`LoopAnimation::has_word`（3 語の判定を通るか）と `Armed::next_starts_into`・`commit`（`trigger.rs`）を見直す。`commit` は始めた語を返し、記録の文はそれで選ぶ。
- 着せ替えの集合を `actor_bind.rs` の `on_bind` を通らずに変える道を足すときは、前後で `before_dressing`・`note_dressed`（`looper_bind.rs`）を呼ぶ。呼ばないと、組み合わせの animation の始まりの時刻と始め直しが決まらない。
- 台帳の `yen-e`・`endtalk`・`starttalk` の行の備考は今の動き（8 語と組み合わせ）に合わせてある。状態と持ち主は変えていない。
- 参照先: `completed/seriko-interval-combinations/design.md` の「読む所」「再生の表」「着せ替えの時刻」の節。

## 申し送り（`seriko-animation-options` より・2026-12-20 の実装の検証）

- animation の `exclusive` の門が入った。台本から animation を始める道（`\i[ID]`・`\![anim,start,…]` など）を足すときは、始める前に `crates/areka-seriko/src/looper_exclusive.rs` の `holder_at` を当て、当たれば始めずに `debug!` を残す。排他のアニメーションを始めたら、その時刻に `settle` で相手を止める。今ある開始の道（抽選・`always`・3 語の引き金・pattern定義の呼び出し・shared-index の引き継ぎ）はすべてこの形で、`doc/compat-architecture.md` §8 の節「animation の option」に一覧がある。
- 刻みの開始の順は `crates/areka-seriko/src/looper_start.rs` の `start_top_at`（刻みの時刻より前の引き金 → 刻みの時刻ちょうどの排他のアニメーション → ほかの開始）に変わった。引き金は `plan_top_triggers` と `fire_top_triggers`（`due` の切れ端）に分かれ、`TickWork.due` は `(TimePoint, bool, u32)`（時刻・排他でない・ID）になった。

## 2026-12-22 の申し送り

- 範囲の外に置いた `\i[ID,wait]`・`\__w[animation,ID]`・`\![anim,…]` は、`anim-script-control` が持つ（この spec の着地の後に始める）。

## 申し送り（`config-parse-diagnostics` より・2026-12-24）

- `config-parse-diagnostics` が先に着地していたら、`animation*.name` を読むキーとして `SurfaceKey` に足す。足すまでは「未対応のキー」として記録される。`keyframe-definition` が先に足していれば要らない。
- 出どころ: `config-parse-diagnostics/design.md`「ほかの spec との順」。

## 申し送り（`script-impact-tiers` より）

- `script-impact-tiers` が先に着地していたら、`\i` を知らないタグの例に使うテストを別のタグに替える（`crates/areka/src/mcp/check_script_judge_tests.rs` の `row02_bracketed_unknown_tag_including_i_and_entity`）。`\i[ID]` の段は、段の表の鍵 `i`（低）である。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 申し送り（`keyframe-definition` より・2026-12-31）

- `animation*.name` の読み取りは `main` に在る。設計の「名前の読み取りが無い場合」の作業は要らない。
- 名前は `EmoWorld::keyframes()` の `surface(id)` が返す `SurfaceKeyframes::animations` の、番号ごとの `AnimationKeyframes::name` に在る。無ければ `None`。
- 1 つのサーフェスで名前が重なったアニメーションは、記録せずに全部残して渡す。どれを呼ぶかはこの spec が決める。
- 網羅台帳の `animation*.name` は `vocabulary-only` に変えてある。
- 出どころ: `completed/keyframe-definition/design.md`「動かす側への渡し方」。
