# Brief: config-parse-diagnostics

> 2026-10-10 棚卸㉓で、roadmap の覚え書き「設定の読み取りが捨てた行を言えない」（2026-10-05 `mcp-author-tools` の要件ディスカッションで登記）から起票した。調べた中身の正本は `.kiro/specs/completed/areka-P0-mcp-author-tools/research.md` の 2.5 節。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

ゴーストやバルーンの設定ファイル（`descript.txt`・`surfaces.txt`）に読めない行や、areka が読まないキーがあっても、areka は黙って飛ばす。行番号も記録も残らない。作者は「絵が出ない」「余白がおかしい」という見た目から原因を推理するしかない。MCP で `reload` して `get_log` を読んでも、手がかりは出てこない。

## Current State

- `key,value` の読み取り `parse_kv`（`crates/areka-parsers/src/kv/parse.rs`・43 行）は、カンマの無い行とキーが空の行を飛ばし、同じキーは後勝ちで上書きする。飛ばした行・上書きした行・行番号はどこにも残らない。返すのは `BTreeMap` だけ。
- `surfaces.txt` の読み取り `shell::parse`（`crates/areka-parsers/src/shell/parse.rs`・28 行）は字句（`lexer.rs`）と意味（`decode.rs`・576 行）をつなぐだけで、常に `Shell` を返す。孤立した括弧・閉じていないブレス・知らない先頭語の行は `decode` が黙って捨てる（`research.md` 2.5 節の表）。
- バルーンの descript の読み取り `balloon::parse`・`parse_str`（`crates/areka-parsers/src/balloon/parse.rs`・252 行）は、キーを完全一致で引き、無い・数でない・範囲外は `None`。何も報告しない。後ろの文字の層が一部を `warn!` にする（`crates/areka-emo-text/src/balloon_overrides.rs`）。
- 値で返す前例は 1 つだけ: `parse_surfacetable`（`crates/areka-parsers/src/shell/surfacetable.rs`）が、読めない行の行番号を `SurfaceTable::unreadable` に入れて返し、使う側（`crates/areka/src/mcp/get_expression_table.rs`）が記録にする。
- `areka-parsers` は `tracing` に依存していて、読み取りの中から記録を出している所も 2 つある（`charset/decode.rs` の `debug!`・`package/resolve.rs` の着せ替えの不完全な行の `warn!`）。＝「読み取りは記録を出さない」という決まりは、コードの上では徹底されていない。
- 「areka が読むキー」の一覧はコードのどこにも無い。各読み取りが要るキーを完全一致で引くだけで、引かれなかったキーを集める仕組みが無い（`research.md` 2.5 節）。
- 読み取りの層の決まり: `.kiro/steering/structure.md` は「parse は忠実な転記層」と書く（展開や組み立ては下流）。「記録を出してはならない」とまでは書いていない。

## Desired Outcome

- 設定ファイルの読めない行（行番号つき）と、areka が読まなかったキーが、記録に残る。
- 作者が MCP の `reload`（`mcp-reload`）と `get_log` で、読み直しの直後にそれを確かめられる。
- 読み込みと確かめが同じ読み取りを通る（確かめ用の別の読み取りを作らない）。
- 正しい設定ファイルでは記録が 1 行も増えない。

## Approach

`SurfaceTable::unreadable` と同じ考え方で、読み取りに「捨てたものも返す入口」を足し、既存の入口はそれを呼んで捨てたものを落とす（既存の呼び手を書き換えずに済む）。読まなかったキーは「読んだキーを覚える入れ物」で数える。記録を出すのは読み取りを呼ぶ側（ゴーストとバルーンを載せる所）。値で返すか読み取りの中で記録するかは議題 1 で決める。

## Scope

- **In**: `parse_kv`・`shell::parse`・`balloon::parse` が捨てたもの（読めない行・上書きされた行・読まなかったキー）を取り出す口・載せる所での記録・決定論テスト（捨てる行ごとの赤と緑・正しいファイルで 0 行）。
- **Out**: 設定ファイルを検査する MCP のツール（起票時の名前は `validate_ghost`。本 spec の後でまだ要れば別に起票する）・画像など参照先のファイルが在るかの検査・読めない設定を直して読むこと（読み方は変えない）・`install.txt` と `surfacetable.txt`（後者は既に値で返している）。

## Boundary Candidates

- `key,value` の読み取り（`kv/parse.rs`）。
- `surfaces.txt` の読み取り（`shell/{lexer,decode,parse}.rs`）。
- バルーンの descript の読み取り（`balloon/parse.rs`）。
- 記録を出す所（ゴーストとバルーンを載せる側。場所は設計で決める）。

## Out of Boundary

- 読み取りの結果の型の意味（`Shell`・`BalloonModel` の中身は変えない）。
- 文字の層・seriko が後から出している記録（今のまま）。
- MCP のツールの表（ツールは足さない）。

## Upstream / Downstream

- **Upstream**: 働きの上では無い。作者が確かめる道は `mcp-reload`（未完了）が要る（無くても、起動のときの記録で確かめられる）。
- **Downstream**: 設定ファイルを検査する MCP のツール（要るなら）・`emily-ghost-verification` のような「ほかのゴーストを起こして確かめる」作業（原因探しが速くなる）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: シェルの element の列（`shell/decode.rs` に触る `draw-methods-canon`・`element-clipping-option`・`collisionex-regions`・`seriko-trigger-intervals`・`animated-image-import`・`shell-tooltip`）・文字とバルーンの列（`balloon/parse.rs` に触る `balloon-canon-residue`・`balloon-markers`・`anchor-style-canon`・`anchor-tag-canon`・`emo-text-canon-residue`）・`mcp-reload`。

## Constraints

- 読み取りは今までどおり失敗しない（`Result` を返さない・パニックしない）。読める所は今と同じに読む。
- 記録の洪水にしない。実在のゴーストは areka が読まないキーを数百行持つ（「ゴーストの大きさを甘く見ない」）。読まなかったキーは 1 ファイルにつき件数と先頭の何件かにまとめる、などの上限を要件で決める。
- 優先度は低い（覚え書きの登記のまま）。2 つの列と直列になるので、それらの列が空いたウェーブに入れる。

## 2026-10-23 棚卸㉙の追記
- **件を 1 つ足す**（出どころ: `.kiro/specs/completed/areka-P0-offline-surface-dump/tasks.md` の Implementation Notes「完了の棚卸へ」の (4)）: surfaces.txt の `collision-sort` に知らない値を書くと、読み手 `crates/areka-parsers/src/shell/decode.rs` の `decode_sort_key`（518 行目）が 525 行目で原文のまま `SortOrder::Other` に入れて運ぶが、誰も知らせない（2026-10-23 に main aa8da8a7 で確かめた）。
- 同じ形の `animation-sort` は、合成の側の形の誤りを集める `shape_issues`（`crates/areka-emo-compose/src/plan_issues.rs` 45〜52 行目）が `UnknownAnimationSort` として知らせる。`collision-sort` は当たり判定が値を読まない（`crates/areka-emo-compose/src/hit.rs` 57 行目の説明「`collision-sort`・DPI は参照しない」）ので、知らせる所が無い。
- 直し方の候補: この spec が作る読み手の記録で知らせるか、`shape_issues` に 1 行足すか。後者は合成のクレート（`crates/areka-emo-compose/`）を触る＝要件の段で決める。規模は 1 タスク増える見込み（9〜13 → 10〜14）。
- `shell/decode.rs` を触る相手（`seriko-pattern-calls`・`shell-mouse-cursor`・新しく起票した `ghost-alias-file`）とは同じウェーブに置かない。

## 2026-12-08 棚卸52の再測定（main 899249f7）
- **前提の変化**: `surfaces.txt` の半分は済んでいる。`audit-parsers-sakura` で読みの入口 `parse_all`（`crates/areka-parsers/src/shell/parse.rs` 39 行目）が、閉じていないブレス・はぐれた括弧（行番号つき）・読めない数・collisionex と element定義の崩れを `ShellText::issues`（`ShellIssue`）として値で返し、載せる側の `crates/areka-emo-present/src/shell_target.rs` 452 行目が `error!`／`warn!` に出している。バルーンの descript も、鍵が在って数として読めない値を `BalloonModel::key_issues()`（`balloon/model.rs` 286 行目）で返し、`balloon_definitions.rs` が集める。＝議題 ⑴ は「値で返す」で先例が 2 つになった。残るのは、`parse_kv`（`kv/parse.rs` 58 行・35 行目）が飛ばす行と上書きされた行（行番号つき）、areka が読まなかったキー（ゴースト・シェル・バルーンの descript と `surfaces.txt` の知らない語）、`collision-sort` の知らない値（`decode_sort_key` 662 行目・`SortOrder::Other` 669 行目）。
- **触るファイル**: `crates/areka-parsers/src/{kv/parse.rs 58, shell/decode.rs 800, shell/model.rs 514, shell/parse.rs 87, balloon/parse.rs 251, balloon/model.rs 794}` と兄弟のテスト・記録を出す所（`crates/areka-emo-present/src/shell_target.rs` 986＝上限の近く・足すなら兄弟へ、`balloon_definitions.rs` 195、ゴーストの descript は `crates/areka-ghost/src/{catalog.rs 538, runtime.rs 885}`）・`shape_issues` を選べば `crates/areka-emo-compose/src/plan_issues.rs`（93）。どれも `windows` クレートを使わず、`idle-talk-growth` の直しの候補とも重ならない。テストは `windows` を使う `shell_target_test_support.rs` を直さずに使う形にする。
- **規模**: 7〜11（10〜14 から、済んだ `surfaces.txt` の崩れとバルーンの数の誤りの分を引いた）。
- **先に要るもの**: 働きの上では無い（先頭）。同じウェーブに置けない相手: `shell/decode.rs`・`model.rs` を触る `seriko-legacy-pattern-format`・`seriko-script-triggers`・`shell-hover-animation`・`surfaces-basepos`・`shell-surfaces-split-files`・`element-animation-easing`（段 3）・`seriko-interval-combinations`（数値つきの組み合わせを採るとき）、`balloon/parse.rs` を触る `balloon-communicatebox`・`balloon-markers`・`anchor-style-canon`・`emo-text-canon-residue`・`ukadoc-catalog-refresh`。静かな机・人の待ちは要らない。
- **議題**（今も開いている）: ⑵ 読まなかったキーの数え方（入れ物か、読むキーの一覧 1 つか・descript とバルーンの descript は分けて扱う）。⑶ 記録の上限と水準（`get_log` で見える水準・実在のゴーストは読まないキーを数百行持つ）。⑷ 設定を検査する MCP のツールがまだ要るか（本 spec の後で開発者に聞く）。
- **優先度の区分**: C のまま（覚え書きからの起票）。**要件定義のモデル**: Opus のまま。**分割の案**: 切らない。
- **見つけた穴・古くなった記述**: 本文 Current State の「`shell::parse` は常に `Shell` を返し、崩れを黙って捨てる」「バルーンは何も報告しない」は古い（上のとおり）。本文の行数（43・28・576・252）も古い。Upstream の「`mcp-reload`（未完了）」と Adjacent の `seriko-trigger-intervals`・`anchor-tag-canon` は着地済み。`animation*.name` の行は `seriko-script-triggers` が読むまで「読まなかった行」として記録に出る＝記録の期待に入れておく。
- **v0.2.0 の間の割り込み**: 可（`windows` を使うファイル・`Cargo.toml` に触れず、`idle-talk-growth` の候補とも重ならない）。

## 申し送り（`zorder-front-back` より・2026-12-24）

- `seriko.zorder`・`seriko.sticky-window` は、ゴーストの `descript.txt` にも書ける。後に着地した側が、2 つを「ゴースト・シェル」の組に登録し、`shell_or_ghost` の引数の型を合わせる。登録を忘れると、正しいゴーストに警告が出る。
- 設計が写した ukadoc のゴーストのキーの表には、この 2 つが無い。`zorder-front-back` が先に着地していれば、実装を始めるときの /kiro-validate-design で直す。2 本は同じウェーブで実装しない。
- 出どころ: `zorder-front-back/design.md`「次の棚卸へ渡すこと」。

## 申し送り（`shell-descript-default-surface` より・2026-12-24）

- `sakura.`・`kero.`・`char*.seriko.defaultsurface` は、シェルの `descript.txt` でも読むキーになる。後に着地した側が、読むキーの登録をゴーストとシェルの両方に直す。
- 設計の登録の表では、ゴーストの分だけに在る。`shell-descript-default-surface` が先に着地していれば、実装を始めるときの /kiro-validate-design で直す。
- 出どころ: `shell-descript-default-surface/requirements.md`「Boundary Context」。

## 申し送り（`composite-shell` より・2026-12-28）

- 件: `surfaces.txt` のコマの行（`pattern`）の番号に `シェル:番号` と書くと、数字でない書き方と同じく、記録なしで 0 と読む。合成シェルの作者が間違えやすい書き方なので、読めない行として記録に残す。
- `shell::parse` のほかに、借りる書き方も返す `parse_all` が増えた。本番の読み込みはこちらを使う。借りる書き方を断った行は、もう `shell_lender_line_refused` で記録に残る。
- 出どころ: `composite-shell/design.md`「変えるファイル」・「取り込み（`shell_weave*.rs`）」、作者向けの文書 `doc/composite-shell.md`。

## 申し送り（`keyframe-definition` より・2026-12-30）

- `Token::Brace` の `raw` は無くなる。行の原文と番号は、全部のブレスで `lex_with_lines` の `BraceLines` だけが持ち、tooltipブレスの転記もそこから読む。
- 設計の「`raw` はそのまま使う」（`shell-tooltip` との重なりの行）を、実装を始めるときの /kiro-validate-design で直す。`lex_with_lines` と `BraceLines` の形は変わらない。
- 出どころ: `completed/keyframe-definition/design.md`「lexer」。
