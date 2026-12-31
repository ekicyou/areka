# Brief: shell-surfaces-split-files

> 起票: 2026-11-28（`ghost-alias-file` の要件の討議の議題 5。同 spec はシェルのフォルダの `alias.txt` を読むところまでとし、分けた surfaces のファイルを範囲外にした。持ち主の spec が無い）。
> 版の段は「いつか」・区分 C（ukadoc の拾い残し。実機の症状はまだ見ていない）。

## Problem

- **利用者**: シェルの作者は、`surfaces.txt` の中身を `surfaces2.txt`・`surfaces3.txt` のような分けたファイルに書ける（ukadoc の「シェル」のページが並べる shell/master のファイル一式の「分割された surfaces の追加ファイル」）。areka は `surfaces.txt` の 1 枚しか読まないので、分けたファイルに書いた surface ブレス・`surface.append`・当たり判定・アニメーションは黙って落ちる。SSP は読む。
- **検体**: SSP に入っているゴースト `2024_12_iyago` のシェル `master` が `surfaces.txt`・`surfaces2.txt`・`surfaces3.txt` を持つ。`surfaces2.txt` は `surface.append0-9,11-25` に `collisionex2,頭,polygon,…` を書く＝areka ではこの当たり判定が無い見込み。

## Current State

- **areka**: シェルを読む所 `crates/areka-emo-present/src/shell_target.rs` は定数 `SURFACES_TXT`（45 行目）が指す 1 つだけを開く（353 行目）。分けたファイルを探す所・読む所は crates のどこにも無い。
- **網羅台帳**: `doc/ukadoc-coverage/ledger/assets.toml` 8257 行目（「UKADOC Project シェル」のページ全体を指す行）の注記が「分割された追加ファイル・alias.txt・surfacetable.txt・makoto.dll・メニュー用の画像を読む経路が無い」と書く。このうち `alias.txt` は `ghost-alias-file` が読むようにする。
- **完了 `areka-P0-charset-canon`** の要件の範囲外（46 行目）に「`surfaces.txt` 以外の `surfaces***.txt` を読む経路の新設」とある＝その時から持ち主が無い。
- **正典の字面**（2026-11-28 に MCP で引いた）:
  - 「シェル」（https://ukatech.shillest.net/ukadoc-spec/manual_shell.html）: 「surfaces**.txt: SSP専用。」「**には任意の文字列を与えてよい。」「2.01系以降でsurfaces2.txtの名前に対応し、任意の文字列がつけられるようになったのは2.2.57以降。」「機能はsurfaces.txtと同じ。」「互換性を維持しつつSSP専用の機能を使うためのもの。」「このファイルは省略可能。必要な部分のみを追記する形でも問題ない。」
  - 「charset,文字コード」（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#charset）: 「SSPにおいて複数のsurfaces***.txtを用意した場合はそれぞれのファイルに設定する必要がある（逆に言うとそれぞれのファイルで異なる設定が可能）。」
  - 正典が黙っている点: 読む順（`surfaces.txt` と分けたファイル、分けたファイル同士）と、同じ面の定義が 2 つのファイルにあるときの扱い。要件の段で SSP で測る。

## Desired Outcome

- シェルのフォルダの分けた surfaces のファイルを、ukadoc の決まりどおりの名前と順で探して読み、`surfaces.txt` と 1 つの設定として扱う。
- 同じ面の定義が 2 つのファイルにあるときの扱い・読む順を、ukadoc が黙っていれば SSP で測って決める（検体 `2024_12_iyago`）。
- 決定論のテストで「分けたファイルだけにある面の定義」「`surface.append` が別のファイルにある」「読む順」を固定する。

## Approach

- 最初の段で ukadoc の字面を引き、黙っている点は SSP の MCP で測る（`2024_12_iyago` を呼び出して `\s[…]` と当たり判定を見る）。
- 分けたファイルは `surfaces.txt` と同じ読み手に通す（書き方が同じ）。`ghost-alias-file` が `alias.txt` で作る「シェルのフォルダの別のファイルを読んで混ぜる」所があれば、それに倣う。

## Scope

- **In**: 分けた surfaces のファイルの探し方と読む順・`surfaces.txt` との混ぜ方・網羅台帳の行の注記・決定論のテスト・検体での確かめ。
- **Out**: `alias.txt`（`ghost-alias-file`）・`surfacetable.txt`・`makoto.dll`・メニュー用の画像（8257 行目の注記の残り）。面の絵の読み方・合成の決まり。

## Boundary Candidates

- シェルを読む所（`shell_target.rs` が開くファイル・上限に近いので足す分は兄弟の新しいファイル）
- 読み手（`crates/areka-parsers/src/shell/decode.rs`）で複数のファイルを 1 つの設定へ混ぜる所

## Out of Boundary

- `ghost-alias-file` が受け持つ `alias.txt` と別名の表。
- 設定の読み取りの崩れを言うこと（`config-parse-diagnostics`）。

## Upstream / Downstream

- **Upstream**: `ghost-alias-file`（同じ「シェルのフォルダの別のファイルを読む」所・`shell_target.rs` の兄弟のファイルと `shell/decode.rs`）。
- **Downstream**: 無し。

## Existing Spec Touchpoints

- **Extends**: 完了 `areka-P0-shell-parse`（surfaces.txt の読み手）。
- **Adjacent**: `ghost-alias-file`・`config-parse-diagnostics`・`animated-image-import`・`element-clipping-option`（どれも `shell/decode.rs`）。

## Constraints

- 1 ファイル 1,000 行（`shell_target.rs` は 941 行＝足す分は新しいファイルへ）。
- 決定論のテストは必達。実機の根と一時フォルダはワークツリーの `target\` の下だけ。
- 要件定義のモデル: Opus（今の読み手を複数のファイルへ広げるだけ）。規模の見込み: S〜M（5〜8 タスク）。

## 申し送り（`composite-shell` より・2026-12-28）

- 本番で `surfaces.txt` を開く所は 2 か所になった。合成シェル自身の分は今までの読み込みの入口（`areka-emo-present/src/shell_target.rs`）、借りる相手の分は `shell_weave_read.rs` の `read_shell`。設計の「1 か所」を直し、相手のフォルダの `surfaces***.txt` も同じ決まりで読むかを決める。
- 読み込みの入口は `load_shell_target_from(ShellSource, …)` に変わった。字を読む口は `parse_all` で、借りる書き方（`LentText`）を一緒に返す。その中の行の指し方は、`Shell` の並びの添字である。複数のファイルを 1 つの `Shell` にするとき、添字がずれないかを見る。
- 今の行数: `shell_target.rs` 957、`shell/decode.rs` 954。
- 出どころ: `composite-shell/design.md`「変えるファイル」・「取り込み（`shell_weave*.rs`）」、作者向けの文書 `doc/composite-shell.md`。

## 申し送り（`shell-tooltip` より・2026-12-29・着地）

- `Token::Brace` に、ブレスの中の行をそのまま持つ `raw` が増えた。`.tooltips` で終わる見出しのときだけ中身が入る。
- 論点: 分けたファイルに書かれた tooltipブレスも読むか。定義の番号は書いた順なので、読む順が `currentghost.seriko.tooltip.scope(ID).textlist.index(ID2)` の答えに出る。
- 今の行数: `shell_target.rs` 968。
- 出どころ: `completed/shell-tooltip/design.md` の「TooltipBrace（areka-parsers）」。

## 申し送り（`keyframe-definition` より・2026-12-31）

- キーフレームに関わる行は、書いたシェルと行の番号の組で見分けている。1 つのシェルが 2 つ以上のファイルから読まれると、違うファイルの同じ行の番号を取り違える。`KeyframeRow`（`crates/areka-parsers/src/shell/keyframe_lines.rs`）にファイルの番号を足し、次の所を合わせる。
  - `KeyframeFold::apply`（`crates/areka-emo-compose/src/keyframe/fold.rs`）: 固有名を採った行が自分自身かを、シェルと行の番号で見る。取り違えると、重なりの記録が出ない。
  - `Merged`（同じファイル）: 割り当てた後の記録を 1 行 1 件にする表の鍵。違う行の記録が 1 件になる。
  - `KeyframeReading::finish`（`keyframe/applied.rs`）: 読む段と割り当てた後の記録を合わせる鍵と、記録の並べ替え。
  - `KeyframeText::surfaces`・`appends` の鍵: `Shell.surfaces`・`Shell.appends` の位置。ファイルごとに読んだ物をつなぐなら、`Shell` の位置と同じだけずらす。
  - `log_keyframe_issues`（`crates/areka-emo-present/src/shell_target_issue_log.rs`）: いつも `surfaces.txt` と書く。行のファイルの名前に替える。
- 同じ名前のキーフレームの定義がファイルをまたいで在るときは、読み込んだ順で最後の定義を丸ごと使う。`KeyframeText::braces` を読む順につなげば、そのとおりになる。
- `Token::Brace` の `raw` は無くなった。上の `shell-tooltip` の申し送りの `raw` は古い。行の番号と原文は、`lexer.rs` の `lex_with_lines` が `BraceLines` で返す。
- この spec の `design.md` は、キーフレームの継ぎ目を「後勝ちは `parse_files` が流す順に従う」「新しい転記の列は `ShellText` に足す」とだけ書いている。行を見分けるためのファイルの番号は書かれていないので、実装の前に足す。
- 今の行数: `shell_target.rs` 990。
- 出どころ: `completed/keyframe-definition/design.md`「Revalidation Triggers」・「fold」、`completed/keyframe-definition/requirements.md`「決めたこと」11。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 設計は `composite-shell`・`shell-tooltip`・`keyframe-definition` の着地より前の形で書かれている。要る物は全部 `main` に在るので、待つ相手は無い。実装の前に、設計とタスクを今のコードで書き直す。要件は、下の決めが増える分だけ直す。
- 書き直しで足す物: `KeyframeRow` のファイルの番号と使う 5 か所（上の申し送り）、借りる相手の `surfaces***.txt` を読む道（`shell_weave_read.rs`）、`LentText` の添字の合わせ方、tooltipブレスの読む順。
- 見つけた穴: `animation-sort` の値は `crates/areka-emo-compose/src/lenders.rs` の `LenderFacts::animation_sort` にも在る。`ShapeIssue::UnknownAnimationSort` は `shell_target_issue_log.rs`・`shell_weave_log.rs`・`shell_weave_override_log.rs` も見分けに使うので、外すときに 3 つとも直す。
- 触るファイル: 設計の一覧に、`lenders.rs`・`keyframe/{fold,applied}.rs`・`shell/keyframe_lines.rs`・`shell_target_issue_log.rs`・`shell_weave{,_read,_copy,_log,_override_log,_tables}.rs` が加わる。`shell/decode.rs` は 961 行、`shell_target.rs` は 990 行。移すテストの 4 つの木には触らない。
- 規模: 今の計画は 12 タスク。書き直すと増える。
- 先に要るもの: 無し。最初の SSP の測りの結果しだいで、止めて開発者に報告する。
- 優先度の区分: C。
