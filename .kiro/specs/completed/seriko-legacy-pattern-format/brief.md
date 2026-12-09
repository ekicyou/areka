# Brief: seriko-legacy-pattern-format

> 起票: 2026-10-30（`seriko-pattern-calls` の要件の議論の議題 1・開発者「承認」＝旧 SERIKO 1.x の書式を別の spec に分ける）。根拠は `seriko-pattern-calls` の brief の「2026-10-24 棚卸㉚の再測定」の分割の案と、同 spec の `requirements.md` の Out of scope。
> roadmap.md はこの起票では触らない（版の段と並びは次の棚卸で決める）。

## Problem

シェルを作る人と、そのシェルを使う利用者が困る。旧 SERIKO 1.x の書式（SERIKO/2.0 の `animation*.pattern*` より前の書き方）で書いたシェルのアニメーションが、areka では 1 つも動かない。今の読み手は `animation` で始まらない行を飛ばすので、旧書式の行はどの語も読まれない（記録も出ない）。

## Current State

- 読み手: `crates/areka-parsers/src/shell/decode.rs` の `decode_animations` は `animation` で始まる行だけを読む。旧書式の `*interval`・`*pattern*`・`*option` の行は飛ばす。`model.rs` の注記は旧 SERIKO 1.x の並びと語を挙げている。
- 書式の版の宣言（`surfaces.txt` の `descript` ブレスの `version`）は、シェルの読み手（`crates/areka-parsers/src/shell/` の本番のファイル）では読まれていない（2026-10-30 grep・テストの検体に `version,1` が出るだけ）。アニメーションの行の読み分けにも使われていない（`seriko-pattern-calls` の要件 2.7 は「版の宣言に関わらず `animation*.pattern*` を読む」を保つ）。
- 正典（ukadoc `descript_shell_surfaces`）の旧定義（逐語）:
  - `version,*`: 「0でSERIKO/1.x系書式（旧定義）、1でSERIKO/2.0書式」（https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#version%2C* ）。ukadoc の既定の欄は `0`。
  - `animation*.pattern*`: 「旧定義：*pattern*,サーフェスID,ウェイト,描画メソッド,X座標,Y座標」（https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation*.pattern*%2C%E6%8F%8F%E7%94%BB%E3%83%A1%E3%82%BD%E3%83%83%E3%83%89%2C%E3%82%B5%E3%83%BC%E3%83%95%E3%82%A7%E3%82%B9%E7%95%AA%E5%8F%B7%2C%E3%82%A6%E3%82%A7%E3%82%A4%E3%83%88%2CX%E5%BA%A7%E6%A8%99%2CY%E5%BA%A7%E6%A8%99 ）。新しい書式とは欄の順（描画メソッドとサーフェス番号・ウェイト）が違う。
  - `animation*.interval`: 「旧定義：*interval,インターバル」。
  - `animation*.option,exclusive`: 「旧定義：*option,exclusive」。
  - `alternativestart`: 「旧定義：alternativestart,[ID1,ID2...]」。

## Desired Outcome

旧 SERIKO 1.x の書式で書いたシェルのアニメーションが、新しい書式で書いたときと同じに動く。読めない行は記録なしに捨てない。

## Approach

旧書式の行を読み手（`lexer.rs`・`decode.rs`・`model.rs`）で読み、新しい書式と同じ `Pattern` などの型へ写す。下流（語の見分け・seriko の再生・合成）は新しい書式の行と区別しない。旧書式の行がどの版の宣言で効くか（`version,0` だけか・宣言なしも含むか・両方の書式が混ざったファイル）は、要件の段で ukadoc を引き、読めない点は SSP の MCP で測る。

## Scope

- **In**:
  - 旧書式の `*interval`・`*pattern*`・`*option` の行（と ukadoc が挙げる旧定義の全部の語）の読み取り。
  - 書式の版の宣言（`version`）との関係と、新旧が混ざったときの扱い。
  - 決定論のテスト。旧書式の検体が `vendors/sample_ghost` にあれば実機の 1 回。
- **Out**:
  - 描画メソッドの語の働きそのもの（重ね方＝`draw-methods-canon`・`draw-methods-blend`、アニメーションを呼ぶ 7 語と `move`＝`seriko-pattern-calls`）。旧書式で書かれていても、語の働きはそれぞれの spec の作りに乗る。
  - interval の抽選そのもの。

## Boundary Candidates

- 読み手の行の読み分け（旧書式の見分けと欄の並べ替え）。
- 版の宣言の解釈。

## Out of Boundary

- 語の意味と再生（下流は新旧を区別しない）。

## Upstream / Downstream

- **Upstream**: `seriko-pattern-calls`（読み手の同じファイル `lexer.rs`・`decode.rs`・`model.rs` に触れる＝直列。候補の並び `(ID1,ID2)` の読み方をそちらが決める）。
- **Downstream**: 旧書式のシェル全般。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `seriko-pattern-calls`（読み手のファイルで直列・同じウェーブに置かない）・`shell-mouse-cursor`（`areka-parsers/src/shell/mod.rs` に新しいファイルを足すとき）・`config-parse-diagnostics`。

## Constraints

- 正典は ukadoc。読めない点は SSP の MCP で測る。
- 決定論のテスト必達。
- 優先度の区分は C（ukadoc の拾い残し）の見込み。版の段は次の棚卸で決める。

## audit-parsers-sakura の申し送り（2026-11-06 同 spec のタスク 8.1 の `/kiro-discovery` で追記・同 spec の要件 7.7）

- **追記の件: パターンのウェイト `最小-最大` から毎回ランダムに選ぶ**（区分 C・新しい機能）。ukadoc（`animation*.pattern*`）「SSPのみ「最小ウェイト-最大ウェイト」とマイナス文字で区切った書き方もでき、その場合は最小～最大間でランダムに選択される。」（https://ukatech.shillest.net/ukadoc-spec/descript/shell-surfaces/ の `#animation-star-.pattern-star`・`audit-parsers-sakura` の research.md 5 節・17 行目の表の 5）。
- **今の姿**: 前は黙って 0 になっていた。`audit-parsers-sakura` の指摘 5 の直しで、読み手（`crates/areka-parsers/src/shell/decode.rs` の 288 行目あたり）は**最小値**を待ちにして `ShellIssue::WaitRange`（`model.rs`・`warn!`「ランダムは未対応」）を積む形になった（同 spec の要件 7.6・design.md の 309 行目）。`Pattern` は待ちを 1 つだけ持つ。
- **望む姿**: `Pattern` が最小と最大を持ち、再生のたびに範囲から選ぶ。`WaitRange` の `warn!` は要らなくなる。
- **なぜこの spec へ**: 触る場所が同じ＝`animation*.pattern*` の欄の読み（`shell/decode.rs`・`model.rs`）。旧書式の行もウェイトの欄を持つので、同じ読みに乗る。ただし本文の Scope の Out（下流は区別しない）と違い、この件は再生の側（`crates/areka-seriko/src/` のパターンの待ちを読む所＝`timeline.rs`・`table.rs` など）にも触れる＝In を広げる。乱数は抽選と同じ出どころを使い、決定論のテストでは種を固定する。
- **規模**: +2〜3 タスク（S 5〜8 → 7〜11）。範囲の両端の大小が逆・片方が数でない、の扱いは要件の段で ukadoc を引き、読めない点は SSP の MCP で測る。
- **同じウェーブに置かない相手**: 本文のとおり＋`crates/areka-seriko/src/` のパターンの再生を触る spec（`seriko-trigger-lottery-gaps`・`seriko-talk-clock-fidelity`）。

## 版

- v0.4.0（アニメーションの版）。

## 2026-12-08 棚卸52の再測定（main 899249f7）
- 前提の変化: `idle-alloc-churn` が着地し、seriko の毎フレームの道を作り変えた（`looper.rs` 997→908・`actor.rs` 991→948・`looper_play.rs`・`actor_shell_arm.rs`・コマの状態を内容で引く `pattern_intern.rs` が新しく入った）。読み手の側（`crates/areka-parsers/src/shell/`）は変わっていない（`decode_animations` は `decode.rs:443`・`version` を読むのは `surfacetable.rs:66` だけ・`WaitRange` は `decode.rs:70`・`model.rs:369`）。
- 新しい約束: 待機の毎フレームの確保 0 を `crates/areka-seriko/src/looper_alloc_tests.rs` と `crates/areka-seriko/tests/alloc_count.rs` が数で固定している。ウェイトの範囲から選ぶ所は、待機中の interval のアニメーションでも確保をしない形にする（選んだ待ちを毎回新しい表に積まない）。今の待ちは表を作るとき（`table_calls.rs:61`・`:75`）に 1 つに決まり、`timeline.rs` の `frame_at` が足し合わせて読む。
- 検体（今も当たる）: ぱすたのシェルも `vendors/sample_ghost` の書庫もテストの検体も旧書式の行は 0＝実機の確かめは作った検体か決定論のテストだけ。
- 触るファイル: `crates/areka-parsers/src/shell/{lexer,decode,model}.rs`（210・800・514）と兄弟のテスト（新しいファイル）・ウェイトの範囲で `crates/areka-seriko/src/{table_calls,timeline}.rs`（234・615・乱数は `timeline.rs` の `LoopRng`＝依存は増えない）。`looper.rs`・`actor.rs` は上限まで余裕ができたが、選ぶ所は新しいファイルへ出してよい。網羅台帳 `assets.toml` の別々の行・`doc/COMPAT_ARCHITECTURE.md` §8。どれも `windows` を使うファイルの一覧に無い。
- 規模: 7〜11 タスク（S＋ウェイトの範囲）。
- 先に要るもの: 無し（先頭）。ukadoc で読めない点は SSP の MCP で測る（打つ前に許し）。
- 優先度の区分: C（ukadoc の拾い残し・機能の依頼ではない）。
- 要件定義のモデル: Opus（今の読み手に行の読み分けを足し、新しい書式と同じ型へ写す）。
- 分割の案: なし。
- 同じウェーブに置かない相手: `shell/decode.rs` を触る `config-parse-diagnostics`（`lexer.rs` も）・`seriko-interval-combinations`・`seriko-script-triggers`・`shell-hover-animation`・`surfaces-basepos`・`shell-surfaces-split-files`・`clippy-199-lints`（`decode.rs:245`）、seriko の再生を触る `parallel-visual-script`（`looper.rs`・`actor.rs` に足す場合）・段 3 を選んだ `element-animation-easing`（`shell/decode.rs`）。
- v0.2.0 の間の割り込み: 可（`windows` を使うファイルにも `Cargo.toml` にも触れず、`windows` を新しく使わない・先頭・静かな机も長い走りも要らない）。`idle-talk-growth` の触る見込みの場所（トークの道＝kanade・`areka-sakura`・`areka-emo-text`・`areka-runtime` のバルーン）とも重ならない。
