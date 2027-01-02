# Brief: check-script-arg-checks

> 2026-10-10 棚卸㉓で、roadmap の覚え書き「`check_script` が診ない引数の誤り」（2026-10-05 `mcp-author-tools` の要件ディスカッションで登記）から起票した。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

MCP のツール `check_script` は、台本を再生せずに「areka で効くかどうか」を確かめる道具。けれど `\!` については「その名前と第 1 引数を誰かが拾うか」までしか診ない。拾った後の引数の誤り（`\![move]` の読めない座標・`\![change,ghost]` の名前なし・`\![execute,install,…]` の相対パス・`\f[bold,abc]` の値の誤りなど）は、再生すると警告を 1 行残して何も起きないのに、`check_script` は診断を 1 件も返さない。作者は「診断が出ない＝効く」と受け取りやすく、再生してはじめて動かないことに気付く。

## Current State

- 判定の本体は `diagnose`（`crates/areka/src/mcp/check_script_judge.rs`・196 行）。判定を自分では持たず、再生が実際に使う関数の答えを診断の種類へ写すだけの作り。`\!` は対応表 `ConsumerLedger::consumer_of` を名前と第 1 引数で引き、誰も拾わなければ `unknown_command`。拾う者がいれば、`set,choicetimeout` を除いて引数は見ない。`\![move]` も表を引くだけ。
- `\f` は同じファイルの `judge_font` が `apply_font_tag`（`crates/areka-emo-text/src/look.rs`）を使い捨ての見た目に当てる。値の誤り（`FontTagFailure::BadValue`）は答えとして返ってきているのに、`judge_font` が捨てている（「値の誤りは診ない」と決めた腕）。
- 診ていないタグの一覧は `doc/ssp-mcp/areka-tools.md` の「⑷ 診ていないもの」（`mcp-author-tools` が書いた）。
- **覚え書きの「判定が受け口のファイルに散らばりログ出力と一体」は、半分だけ当たっている**。受け口ごとに今の姿を確かめた:

| タグ | 引数を読む所 | 今の形 |
|---|---|---|
| `\![move,…]` | `parse_move_directive`（`crates/areka/src/emo2_boot/move_cue.rs`） | 純粋な関数が既にある（読めなければ `MoveDegradation`・縮退して受ける分は `m1_degradations`）。受け口 `MoveCueSink` は答えを `warn!` にするだけ |
| `\![execute,install,…]` | `script_request`（`crates/areka/src/install/judge.rs`） | 純粋な関数が既にある（断りは `ScriptRefusal` の 5 通り）。受け口 `InstallCueSink` が腕ごとに `warn!` |
| 更新の 3 つ | `parse_update_command`（`crates/areka/src/emo2_boot/update_cue.rs`） | 純粋な関数が既にある（断り `Refusal` と、読み飛ばした指定の列を返す） |
| `\![set,zorder,…]` | `parse_zorder_tokens`（`crates/areka/src/placement/zorder_group_ledger.rs`） | 純粋な関数が既にある（断り `ZOrderReject`）。受け口 `ZOrderCueSink` は中身を読まずに運ぶだけ。「その窓が今あるか」は画面の状態が要る |
| `\![bind,…]` | `parse_bind_directive`（`crates/areka-seriko/src/bind.rs`） | 純粋な関数が既にある（形の誤りは `BindDirective::Malformed`）。名前が今のシェルに在るかは事実が要る |
| `\f[…]` の値 | `apply_font_tag`（`crates/areka-emo-text/src/look.rs`） | 純粋。`check_script` の側が答えを捨てている |
| `\_l[x,y]` | 軸ごとの読み `CursorCoord`（`crates/areka-emo-text/src/state.rs`）と `resolve_cursor_axis`（同 `cursor_tag.rs`） | 数として読めない・寄せの語の軸違いは値で返る（`CursorDegrade`）。字面だけで呼べる形かは着手時に確かめる |
| `\![change,ghost,…]` | `ChangeCueSink` の `emit`（`crates/areka/src/emo2_boot/change_cue.rs`） | 判定（名前なし・知らない option）が受け口の中にあり、`warn!` と一体 |
| `\![change,shell\|balloon,…]` | `SwitchCueSink` の `emit`（同 `switch_cue.rs`） | 同じく受け口の中 |
| `\![open,…]`・`\j[…]` | `ReadmeCueSink` の `emit`（同 `readme_cue.rs`） | 同じく受け口の中 |

＝取り出しが要るのは下の 3 つだけで、上の 7 つは「既にある関数を `diagnose` から呼ぶ」だけで足せる見込み。

- 診断の種類は 6 つ（`crates/areka-mcp/src/tools/check_script.rs` の `Kind`）。引数の誤りに使えるのは `unreadable_argument`（今は「閉じていない括弧」「既定の値へ落とした引数」の 2 つの文面）と `ignored`。
- 表と受け口が合っていることを固定するテストは `crates/areka/src/emo2_boot/consumer_ledger_agreement_tests.rs`（受け口を本物で組んで回す形）。

## Desired Outcome

- 上の表のタグについて、字面だけで決まる引数の誤りを `check_script` が返す。
- 再生と検査が同じ関数を通る（検査だけの別の判定を作らない）。
- 受け口が再生のときに出す記録（文・水準・欄）は変わらない。
- `doc/ssp-mcp/areka-tools.md` の ⑶（種類と文面）と ⑷（診ていないもの）が実物と合う。

## Approach

2 段で進める。⑴ 既に純粋な関数がある 7 つを `diagnose` から呼び、答えを診断へ写す。⑵ 受け口の中に判定が埋まっている 3 つ（ゴーストの切替・シェルとバルーンの切替・開く系）は、判定を「理由を値で返す関数」へ取り出し、受け口はその値を今と同じ文で記録する。字面で決まらないこと（窓が在るか・名前がシェルに在るか・ファイルが在るか）は診ないまま、⑷ に残す。

## Scope

- **In**: 上の表の 10 のタグの引数の診断・3 つの受け口からの判定の取り出し・`areka-tools.md` の ⑶ ⑷ の更新・決定論テスト（誤りごとの赤と緑、再生と同じ関数を通ることの固定）。
- **Out**: 再生中の誤りの記録（`mcp-strict-errors`）・影響の段を答えに足すこと（`script-impact-tiers`）・`%` の変数・切替の後ろの `\s`／`\b`・`\![raise]` の先の台本・設定ファイルの検査（`config-parse-diagnostics`）。

## Boundary Candidates

- 診断へ写す所（`crates/areka/src/mcp/check_script_judge.rs` と兄弟のテスト）。
- 判定の取り出し（`crates/areka/src/emo2_boot/{change_cue,switch_cue,readme_cue}.rs` と各兄弟のテスト）。
- 文書（`doc/ssp-mcp/areka-tools.md`）。

## Out of Boundary

- 対応表 `consumer_ledger.rs`（行は足さない）。
- 既に純粋な関数の中身（`parse_move_directive` ほか。呼ぶだけで変えない）。
- kanade・台本を読む段（`areka-parsers` の `sakura/`）。

## Upstream / Downstream

- **Upstream**: なし（`mcp-author-tools` は完了済み）。
- **Downstream**: `mcp-strict-errors`（再生中の記録を同じ種類と文面に揃える。種類や文面を足すなら正本が変わる）・`script-impact-tiers`（`check_script` の答えに段を足す）。

## Existing Spec Touchpoints

- **Extends**: なし（`mcp-author-tools` は完了済みで消化できない＝新しい spec）。
- **Adjacent**: `mcp-strict-errors`・`script-impact-tiers`（どちらも `check_script_judge.rs` と `areka-tools.md` に触る）・`mcp-reload`（`change_cue.rs` を挙げている）・`popup-menu-residue`（`readme_cue.rs` を挙げている）。

## Constraints

- 検査だけの判定を持たない（`mcp-author-tools` の要件「再生と一致」を守る）。
- 受け口の記録を変えない。記録を固定している既存のテスト（`move_cue_move_severity_log_tests.rs` など）は書き換えずに緑のまま。
- 誤って「無い」と答えない。字面で決まらないものは診ない。
- `check_script` は 10 秒の上限の中で答える（今の作りのまま・台本の長さに比例する計算だけを足す）。

## 2026-10-10 棚卸㉓の測定（main `ee3af616`）

- **触るファイル**: `crates/areka/src/mcp/check_script_judge.rs`（196）・`check_script_judge_tests.rs`（313）・`check_script_tests.rs`（281）・`crates/areka/src/emo2_boot/change_cue.rs`（119）・`switch_cue.rs`（123）・`readme_cue.rs`（140）と各兄弟のテスト・`doc/ssp-mcp/areka-tools.md`（160）。種類を足すと決めたときだけ `crates/areka-mcp/src/tools/check_script.rs`。`move_cue.rs`（683）・`update_cue.rs`・`install/judge.rs`・`zorder_group_ledger.rs`・`areka-seriko`・`areka-emo-text` は呼ぶだけで触らない見込み（`\_l` の読みを字面だけで呼べないと分かったときは `areka-emo-text` の `cursor_tag.rs` に触る）。
- **規模**: M（8〜12 タスク）。既にある関数を呼ぶだけの 7 つは軽く、取り出しの 3 つと文書と一致のテストが残り。
- **先に要るもの**: なし（今すぐ着手できる）。同じウェーブに置けない相手: `mcp-strict-errors`・`script-impact-tiers`・`anchor-tag-canon`・`anchor-style-canon`・`text-align-shadow-canon`・`sakura-time-directives`・`talk-fast-forward`（どれも brief が `check_script_judge.rs` を挙げている）・`mcp-reload`（`change_cue.rs`）・`popup-menu-residue`（`readme_cue.rs`）。
- **優先度の区分**: C（持ち越し。動かないものを「動く」と誤って答えるのではなく、診断が出ないだけで、文書が「診ない」と明記している＝バグではない）。
- **要件定義のモデル**: Opus（判断の分かれ目は下の議題 2 つで、手本は `mcp-author-tools` にある）。
- **議題**:
  1. どの受け口から足すか。推しは「既に関数がある 7 つを先に、取り出しの 3 つを同じ spec の後半に」。3 つを別の spec に切る案もある（`mcp-reload`・`popup-menu-residue` と重なるのは後半だけ）。
  2. 受け口の記録を同じに保つ方法。推しは「取り出した関数が理由を値で返し、受け口は今の文のまま記録する」。記録の文を固定するテストが無い受け口（`change_cue`・`switch_cue`・`readme_cue`）は、取り出す前に今の記録を固定するテストを足すかどうか。
  3. 縮退して受けるもの（`\![move]` の時間つき・`install` の読まない後ろの引数・更新の読み飛ばした指定）を `unreadable_argument` と `ignored` のどちらで返すか、文面を足すか。足すと `mcp-strict-errors` が揃える正本（`areka-tools.md` の ⑶）が変わる。
- **覚え書きとの違い**: 覚え書きは「判定を純粋な関数へ取り出せば足せる」と書くが、10 のうち 7 つは既に純粋な関数になっている。ukadoc の照合は不要（areka の道具の話で、正典の主張を含まない）。

## 申し送り（2026-10-17・`areka-P0-move-canon` の要件ディスカッションから）

- `move-canon` の後、`parse_move_directive` は名前付きの形（`--X=` ほか）も読む。使えない組み合わせと読めない値は断らず、SSP 2.9.18 と同じに置き換えて記録する（`MoveDegradation::NamedForm`・`UnsupportedBase` は無くなる見込み）。`\![move]` の診断は「何を何に置き換えたか」を作者へ知らせる形になる。

## 2026-10-19 追記: 件 2（揺れるテスト・`areka-P0-mcp-kanade-tools` の完了時の棚卸）

> 本文の引数の診断を件 1 と読み、この節を件 2 とする。触る場所（`crates/areka/src/mcp/check_script_tests.rs`）が本文の触るファイルと同じなので、新しい spec にせずここへまとめた（小さいバグの起票は触る場所が同じものを 1 本にまとめる決まり）。

**件 2: `mcp::check_script::check_script_tests::omitted_or_matching_name_answers_with_the_running_ghost` が 1 回だけ赤になった。**

- 見たもの: `areka-P0-mcp-kanade-tools` のタスク 5.2 のレビューで `cargo test -p areka --bin areka mcp::` を回したとき 1 回だけ落ち、回し直すと緑だった。同 spec の 6.2 の回帰では 1 回目から緑（`completed/areka-P0-mcp-kanade-tools/tasks.md` の Implementation Notes の 5.2）。同 spec はこのテストのファイルに触っていない。
- 見立て（未確定）: 補助の `dispatch_and_wait` は、`crate::mcp::dispatch` の直後に `pending.try_answer()` で「その場の答え」を読み、無ければ `wait_answer()` で別のスレッドの答えを待つ。テストは「その場の答えは無く、待った答えにゴーストの名前が付く」（`(None, Some(..))`）を期待する。別のスレッドが `try_answer` より先に答えると、同じ答えが「その場の答え」の側に入り、`(Some(..), None)` になって赤になる。時刻の競り合いで、負荷が高いと起きやすい。
- 直す所: テストの補助（`dispatch_and_wait`）か期待の形。その場で断る答え（`NG:`）と別のスレッドの答えを、届いた時刻でなく中身で分ける形を推す（例: その場で返る `NG:` は名前が付かない、別のスレッドの答えは名前が付く、で判定する）。本番の `check_script` の振る舞いは変えない。
- 守る決まり: テストの本質（省略と当たる名前が起動中の 1 体へ解決され、そのゴーストの名前を添えて答える）を外さない。待ちを長くする・回し直すで逃げない。
- 規模: +1 タスク（本文の M〔8〜12〕に足す）。

## 追記（2026-10-30 `stay-on-top-directives` の要件ディスカッション・議題 5）

- **件: `\![set,windowstate,…]` の第 2 引数の誤り**。`stay-on-top-directives` が受け手の表に `(set, windowstate)` の行を足すと、`check_script` と strict の記録は第 1 引数までしか見ないので、`\![set,windowstate,minimize]`（`tasktray-minimize` の着地まで受け手が無い）・`\![set,windowstate,StayOnTop]`（大文字の混じった綴り＝受け付けない）・`\![set,windowstate]`（第 2 引数なし）にも何も言わなくなる。受け手は状態を変えずに記録を残す（`stay-on-top-directives` 要件 1.5・1.7）が、作者には見えない。
- 開発者の決め（2026-10-30「全部推奨で承認」）: この診断は `stay-on-top-directives` では作らず、引数の診断の仕組みを受け持つこの spec へ申し送る（同 spec の要件の段の裁定 14）。
- やること: 上の表のタグに `\![set,windowstate,…]` を足し、第 2 引数が `stayontop`・`!stayontop` 以外のもの（`minimize` は `tasktray-minimize` の着地の後は外す）を、受け手が使う判定と同じ関数の答えで `unreadable_argument` か `ignored` として返す。第 3 引数以降の余り（同要件 1.6・状態は第 2 引数で決まる）も同じ形で診るかは設計で決める。
- 先に要るもの: `stay-on-top-directives` の着地（受け手と判定の関数が要る）。
- 規模: +1 タスク。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化: `mcp-strict-errors` が着地し、`check_script` の判定は strict の再生と同じ見分けの点（`crates/areka-sakura/src/strict.rs` の `DetectionPoint`・16 個）と判定の口（`StrictJudges`）を通る形になった（`check_script_judge.rs` は 155 行）。`doc/ssp-mcp/areka-tools.md` の ⑶ の表は、`check_script` と strict の両方が同じ行で同じに答えることをテストが確かめている＝**引数の診断を足すと、strict の再生の記録も同じに増やすかを決めないと進めない**。
- 前提の変化: 受け口の置き場が散った。`move_cue_args.rs` の `parse_move_directive`・`change_cue.rs`（125）・`switch_cue.rs`（124）・`window_state_cue.rs` の `parse_window_state` は `crates/areka-runtime/src/`、`readme_cue.rs`（176）は `crates/areka-session/src/readme/`、`script_request`・`parse_update_command` は本体の `crates/areka/src/{install,update}/`、`parse_zorder_tokens` は `areka-placement`、`parse_bind_directive`（`pub(crate)`）は `areka-seriko`。strict の判定の本番の実装 `ArekaStrictJudges` は `areka-runtime` に在り、本体のクレートの 2 つの関数を呼べない＝判定を下のクレートへ移すか、判定を上から渡す形かを設計で決める。
- 前提の変化: `stay-on-top-directives` は着地した＝10-30 の追記の `\![set,windowstate,…]` は今すぐ足せる。件 2 の揺れるテストの作り（`dispatch_and_wait` が先に「その場の答え」を読む）は今も同じ。
- 触るファイル: 上の受け口と `check_script_judge.rs`・`check_script_judge_tests.rs`（608）・`check_script_tests.rs`・`strict.rs`・`crates/areka-runtime/src/strict_judges.rs`・`doc/ssp-mcp/areka-tools.md`（507・⑶ は 17 行まで在る）。
- 規模: 11〜15 タスク（本文の 8〜12 に、件 2・`windowstate`・strict との一致で 3）。分割なし。
- 先に要るもの: 無し。`check_script_judge.rs`・`areka-tools.md` を触る `script-impact-tiers`・`range-choice-tag`・`font-size-keywords`・`mcp-shiori-query` とは同じウェーブに置かない。
- 優先度の区分: C。
- 要件定義のモデル: Opus。
- 議題（10-10 の節の 1〜3 に足す）: strict の再生でも引数の誤りを記録するか。
- 古くなった記述: 本文の表の `crates/areka/src/emo2_boot/` のパス・診断の種類「6 つ」（今は 7 つ）・Downstream の `mcp-strict-errors`（着地済み）・Out of Boundary の「既にある関数は変えない」（公開の範囲か置き場は変わりうる）。

## 申し送り（`zorder-front-back` より・2026-12-24）

- `zorder-front-back` が先に着地していたら、`\![set,zorder,…]` の断る例に `front`・`front,s0`・`1,0,front,2` を、受ける例に `front,1` を足す。前後の形が働いたかは `setting()` を見る。
- `parse_zorder_tokens` の名前と、`Err` が断りである意味は変わらない。この spec が先なら、向こうが例を足す。2 本は同じウェーブで実装しない。
- 出どころ: `zorder-front-back/design.md`「次の棚卸へ渡すこと」。

## 申し送り（`text-combine-upright` より・2026-12-24）

- `text-combine-upright` が先に着地していたら、同 spec が `strict.rs` に足した `ArgumentsRefused`・`ArgumentsPartlyIgnored` と、読み手の答えから点を作る所を、この spec の `command_args` に移す。この spec が先なら、向こうが `command_faults` に腕を 1 つと、文書の表に 2 行を足す。
- 出どころ: `text-combine-upright/design.md`「着地の順と重なり」。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `talk-flow-tags` が先に着地していたら、足す検出点は残りの 2 つだけにする。「引数を診ない `\!`」の表に `set`・`autoscroll` を、内部用の名前に `\_s` を、引数を取らないタグに `\_n`・`\4`・`\5` を入れる。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。

## 申し送り（`script-impact-tiers` より）

- `script-impact-tiers` が先に着地していたら、次のとおりにする。`decode` で落ちた内部の運び名は `command_points` を通らないので、二重の診断は出ない。`areka-mcp` の `check_script.rs` の `render` が受ける段の行の引数 `impacts` は残す。
- 引数の無い `\![open,file]` に診断が付くので、`crates/areka/src/mcp/check_script_impact_tests.rs` の `open_file_without_an_argument_is_listed` の期待に `unreadable_argument` の診断の 1 行を足し、テストの上のコメントを消す。`impact_lines` は変えなくてよい。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 申し送り（font-size-keywords より・2027-01-01）

- `\f[height,…]` の 9 語（`xx-small`〜`xx-large`・`larger`・`smaller`）は、文字の大きさを変えるようになった。`Note::StylesheetKeyword` は無くなり、`check_script` と strict は 9 語に `ignored` を返さない。
- 語は `crates/areka-emo-text/src/look.rs` の `STYLESHEET_SIZES` が持つ。`HeightSpec` に、既定の大きさを基準にする `OfDefault` と、今の大きさを基準にする `OfCurrent` が増えた。
- 論点: 設計の Revalidation Triggers のとおり、`look_class.rs` へ移す分類を今の `look.rs`（968 行）から引き直す。3 つの大きさに当てて断りを見る案が、9 語でも成り立つかを確かめる。
- 参照先: `.kiro/specs/completed/font-size-keywords/design.md`。
