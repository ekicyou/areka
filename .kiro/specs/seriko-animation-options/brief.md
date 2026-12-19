# Brief: seriko-animation-options

> 起票の出どころ: `seriko-legacy-pattern-format` の要件の議題 4（option の行は新旧どちらも「働かせていない」警告にとどめ、働きは持ち主の spec を別に立てる）。
> roadmap.md はこの起票では触らない（版の段と並びは次の棚卸で決める）。

## Problem

シェルの作者と、そのシェルを使う利用者が困る。`animationN.option,exclusive`（旧書式 `Noption,exclusive`）・`background`・`shared-index` を書いても、areka ではどれも効かない。排他のつもりのアニメーションに他のアニメーションが重なる、背面に置くつもりの絵がベースサーフェスの手前に出る、`\s` の切り替えをまたいで続くはずのアニメーションが最初からやり直す。

## Current State

- 読み手（`crates/areka-parsers/src/shell/decode.rs` の `decode_animations`）は `interval` と `pattern*` の接尾辞の行だけを値にし、option の行は捨てる。`seriko-legacy-pattern-format` の着地の後は、新旧どちらの option の行も 1 行 1 件の「働かせていない」警告になる（同 spec の要件 4）。`Animation` 型（`model.rs`）は option を持たない。
- 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の option の 4 行（`animation*.option,オプション`・`exclusive`・`background`・`shared-index`）は `absent`・持ち主なし。
- 正典（ukadoc `descript_shell_surfaces`）:
  - `animation*.option,exclusive`（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#animation-star-.option ）: 実行された時点で他のすべてのアニメーションが停止し、終了まで他のアニメーションは新たに開始されない。`bind` のアニメーションには未定義。SSP のみ `exclusive,(1,3,5)` で指定 ID だけに限って排他できる。旧定義 `*option,exclusive`。
  - `animation*.option,background`（同 `#animation-star-.option-2`）: ベースサーフェスの後ろ（画面奥側）で実行する。
  - `animation*.option,shared-index`（同 `#animation-star-.option-3`・SSP 2.6.02）: `\s` の切り替えをまたいで同じ ID のアニメーションを途中の pattern から続ける。切り替え元・先の両方に指定が要り、片方だけ、または切り替え先に同じ pattern ID が無ければやり直す。
  - `animation*.option,オプション`（同 `#animation-star-.option-4`）: 3 つは `+` 区切りで同時に指定できる（例 `exclusive+background`）。`exclusive+background,(1,3,5)` のとき ID の並びは `exclusive` だけに効く。

## Desired Outcome

3 つの option が ukadoc の定めどおりに働く。働かせられない書き方（未知の option の語・崩れた ID の並び）は記録に残す。`seriko-legacy-pattern-format` が出す「働かせていない」警告は、働くようになった option については出なくなる。

## Approach

読み手で option の行を `Animation` へ写し（新旧の書式の見分けは `seriko-legacy-pattern-format` の読みに乗る）、働きはそれぞれの持ち場で作る: `exclusive` は seriko の再生の開始と停止の門、`shared-index` は `\s` の切り替えでの再生の引き継ぎ、`background` は合成の重ね順。ukadoc で読めない点（`exclusive` の終了の定義・`always` との組み合わせ・`background` と描画メソッドの組み合わせ・`shared-index` の待ちの途中の扱い）は要件の段で ukadoc を引き、読めない点は SSP の MCP で測る。

## Scope

- **In**:
  - option の行の読み取り（`+` の組み合わせ・`exclusive` の ID の並び）と `Animation` への写し。
  - `exclusive`・`background`・`shared-index` の働き。
  - 未知の option の語・崩れた並びの記録。`seriko-legacy-pattern-format` の「働かせていない」警告の後始末。
  - 決定論のテスト。網羅台帳の option の 4 行と `doc/COMPAT_ARCHITECTURE.md` §8。
- **Out**:
  - 旧書式の行の見分け（`seriko-legacy-pattern-format`）。
  - 描画メソッドの語の働きそのもの・呼び出しの 7 語（`draw-methods-canon`・`draw-methods-blend`・`seriko-pattern-calls`）。
  - interval の抽選（`seriko-interval-combinations`・`seriko-trigger-lottery-gaps`）。

## Boundary Candidates

- 読み手の option の写し（`areka-parsers`）。
- 再生の門（`exclusive`）と切り替えの引き継ぎ（`shared-index`）＝`areka-seriko`。
- 重ね順（`background`）＝`areka-emo-compose` の合成の計画。

## Out of Boundary

- 新旧の書式の見分けと版の宣言（`seriko-legacy-pattern-format`）。

## Upstream / Downstream

- **Upstream**: `seriko-legacy-pattern-format`（option の行の新旧の見分けと警告を置く。同じ `decode.rs`・`model.rs` を触る＝直列）。
- **Downstream**: option を使うシェル全般。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `seriko-legacy-pattern-format`（読み手の同じファイル）・`seriko-interval-combinations`・`seriko-script-triggers`（seriko の再生の門と `looper.rs`）・`dressup-change-events`（着せ替えの受け手 `actor.rs`・`state.rs`）・`parallel-visual-script`（`looper.rs`・`actor.rs`）。

## Constraints

- 正典は ukadoc。読めない点は SSP の MCP で測る（SSP は参考の 1 つ）。
- SERIKO の再生とキーフレームの動きは、型も台帳も別に持つ（コマが替われば合成の計画を作り直し、キーフレームの値は計画を作り直さずに毎フレーム節に当てるため）。揃えるのは 3 つ: 時刻は同じ 1 つのフレームの時刻から決める・値を時間で変える式は dola に置く（SERIKO のコマの待ちは移さない）・`\s` をまたいで続く物（SERIKO の `shared-index` とキーフレームの `option,shared`）はスコープごとに持ち、シェルかゴーストが替わったら消す。
- 決定論のテスト必達。待機の毎フレームの確保 0（`crates/areka-seriko/src/looper_alloc_tests.rs`・`tests/alloc_count.rs`）を赤にしない。
- 優先度の区分は C（ukadoc の拾い残し）の見込み。規模は M の見込み（3 つの働きが読み手・seriko・合成に分かれる）。版の段は次の棚卸で決める。

## 申し送り（`seriko-interval-combinations` より・2026-12-12 の完了時の棚卸）

- interval の読み方は `crates/areka-parsers/src/shell/interval.rs` へ移り、seriko の部品の門と捨てる処理は `parts.rs` から `parts_drop.rs` へ、着せ替えの時刻は `looper_bind.rs` へ分かれた。`looper.rs` は 928 行なので、足す前に行数を確かめる。
- `exclusive` の抑止を足すときは、`bind` の組み合わせの門と重なる: 無効の間は始めない・有効になった時刻から始める・先の 1 回（`once_first`）の後につないだ語、の 3 つが既に在る。抑止が解けた時に「有効になった時刻」と同じ扱いをするか、ためずに飛ばすかが論点になる。
- 合成の `bind_random_ids` は `gated_bind_ids`（`nesting.rs`）に替わり、着せ替えが有効な間だけ成り立つ番号の全部を持つ。問い合わせは `NestTable::is_gated_bind`。
- 参照先: `completed/seriko-interval-combinations/design.md` の「読む所」「再生の表」「着せ替えの時刻」の節。

## 申し送り（`shell-hover-animation` より・2026-12-19 の完了時の棚卸）

- seriko の再生の門は `SlotGates`（`may_start`／`may_continue`・`hover_open`）になり、hover の語の表と始め直しは兄弟のファイル（`table_hover.rs`・`state_hover.rs`・`looper_hover.rs`・`actor_hover.rs`・`actor_sink.rs`）へ分かれた。option を足すときは門の材料をこの形に合わせる。
- `looper.rs` は 966 行（1,000 行の手前）。`actor.rs` は 791 行に減った。足す分は兄弟のファイルへ。
- `animationN.interval` の語に `hover`（`hover,名前`・`hover+runonce,名前`）が加わった。読み手は `crates/areka-parsers/src/shell/interval.rs`、決めごとの正本は `doc/COMPAT_ARCHITECTURE.md` §8。

## 2026-12-19 棚卸58の再測定（main f4274d0dd）

- **前提の変化**: `shell-hover-animation`（PR#653）が着地した（上の申し送り）。`Interval` に `Hover` が加わり（`model.rs`）、seriko の `table.rs`・`looper.rs`・`looper_play.rs`・`parts.rs`・`parts_drop.rs`・`actor.rs`・`state.rs` が動いた。option の行は今も新旧どちらも `crates/areka-parsers/src/shell/decode.rs` の 484 行目（新しい書式）・537 行目（旧書式）で `ShellIssue::OptionIgnored` の警告になって捨てられ、`Animation`（`model.rs` 123 行目）は `id`・`interval`・`patterns` だけ。網羅台帳 `assets.toml` の option の 4 項目（6118・6131・6144・6157 行目）は持ち主が空＝この spec の名を書く。`model.rs` の `Interval` の古い説明は直っていた。
- **触るファイル（行数は今）**: 読み手＝`crates/areka-parsers/src/shell/{decode.rs(828), model.rs(781), legacy.rs(141)}`＋兄弟のテスト。`Animation { … }` を直に組むファイルは 35 本（emo-atlas 9・emo-compose 10・emo-present 1〔`presenter_test_support.rs`〕・parsers 8・seriko 7）＝欄を足せば全部が書き換わる。seriko＝`table.rs`(706)・`looper.rs`(966)・`looper_stage.rs`(221・`shared-index` の引き継ぎ)・`looper_play.rs`(214)・`looper_bind.rs`(165)・`looper_hover.rs`(74)・`parts_drop.rs`(324)・`parts.rs`(792)・`actor.rs`(791)・`state.rs`(919)。重ね順＝`crates/areka-emo-compose/src/{plan.rs(888), plan_base.rs(89)}`。網羅台帳 `assets.toml` の 4 項目・`doc/COMPAT_ARCHITECTURE.md` §8。`looper.rs`・`state.rs`・`plan.rs` は 1,000 行の手前＝足す分は兄弟のファイルへ。
- **規模**: M（15〜19 タスク＝棚卸57の 14〜18 に、hover の語との組み合わせを 1 足した）。30 の内。**分割の案**: 無し。**まとめ**: 無し。
- **先に要るもの**: 無し（先頭）。ukadoc で読めない点は SSP の MCP で測る（SSP は測りの直前に起こす）。クレートの依存は増えない。emo-text にファイルを足さない。
- **重なり**（同じウェーブに置けない）: `seriko-script-triggers`（seriko の同じファイル）・`dressup-change-events`（`actor.rs`・`state.rs`）・`parallel-visual-script`（`looper.rs`・`actor.rs`）・`window-snap-other-windows`・`shell-tooltip`（`shell/{decode,model}.rs`）。`window-timed-directives`・`mouse-hover-event`・`end-task-helper-tree` とは 0（同じウェーブの約束: emo-present で触るのは `presenter_test_support.rs` の `Animation` の組み立てだけ）。
- **静かな机・全体テストの比べ・長い走り**: 要らない（待機の毎フレームの確保 0 の檻を赤にしないことだけ）。
- **優先度の区分**: C（ukadoc の拾い残し）。**要件定義のモデル**: Opus（今の `SlotGates` と合成の計画の上に足す・新しい境界も並行の保証も作らない）。
- **見つけた穴**: ⑴ `exclusive` が走っている間に、カーソルが乗って `hover` のアニメーションの門が開いたら始めるか、`exclusive` が終わった時にカーソルがまだ乗っていたら始めるか（ukadoc は `hover` を知らない＝areka 独自の語との組み合わせ・§8 に書く）。⑵ `shared-index` を `hover` のアニメーションに書いたとき、`\s` をまたいで乗っている間の続きを引き継ぐか。
- **古くなった記述**: Current State の「`seriko-legacy-pattern-format` の着地の後は」は着地済みの事実として読む。`crates/areka-seriko/src/table.rs` の記録の文に要件の番号が 8 か所（236・255・379・390・403・423・464・540 行目）、`crates/areka-seriko/src/bind_tests.rs` の 323・328 行目にも残る＝コードから外す直しの候補。
