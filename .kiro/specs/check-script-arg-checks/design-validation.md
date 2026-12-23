# 設計の検証: check-script-arg-checks

- 対象: `design.md`（要件 `requirements.md`・調べ `research.md`）
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 強み → GO/NO-GO）。対話なしで判定した。
- この環境は Linux なので、組み立てもテストも動かしていない。下の判断は、どれもコードを読んだ結果である。
- 判定: **GO**（重大な指摘 3 件を設計に反映してからタスクを作る）

## まとめ

設計は、要件 1〜8 の全部を部品とテストに割り当てている。`areka-runtime` へ判定を下ろし、受け口と検査が同じ関数を呼ぶ形は、今のクレートの依存の向きに合い、受け口の記録も変わらない。重大な指摘は、書いたとおりではコンパイルできない所 1 つ、正しい実装でも赤になるテスト 1 つ、要件 4.2 と食い違う台本 1 つである。どれも骨組みを変えずに直せる。

## 重大な指摘

### 🔴 重大な指摘 1: `strict_args.rs` から `MoveNote` を名前で書けない

- **懸念**: 設計は `\![move,…]` の `notes` を網羅の `match` で写す。ところが `MoveNote` を持つ `args` は非公開のモジュールで（`crates/areka-runtime/src/move_cue.rs:35-36`）、再輸出は `MoveCommand`・`parse_move_command`・`parse_move_directive` の 3 つだけである（同 37 行目）。設計の「変えるファイル」の表に `move_cue.rs` は無い。
- **影響**: 表のとおりに実装するとコンパイルできない。`MoveNote` を避けて `notes` の有無だけを見る形に逃げると、「置き換え」と「一部を読まない」を分けられない。
- **提案**: `move_cue.rs:37` の再輸出に `MoveNote` を足し、「変えるファイル」の表に `move_cue.rs`（724 行・行数はほぼ同じ）を加える。使うのは同じクレートの中だけなので、`pub(crate) use args::MoveNote;` で足りる。
- **つながる要件**: 1.3・1.4・2.1（1 行目）・2.2
- **根拠**: design.md「変えるファイル」、「判定の答えと検出点の対応」の 1 行目と「11 個の `match` は網羅で書き」の項

### 🔴 重大な指摘 2: `\_l` の「働いた」の決め方では、「置き換え」の台本が正しい実装でも赤になる

- **懸念**: 設計は「`\_l` の後ろの字の位置が、`\_l` の無い台本と違う」ことを働いた印とし、「置き換え」の台本でも確かめる。要件の例 `\_l[abc,0]`・`\_l[centery,0]` は、X を動かさず、Y を描画の開始点＋0 にする（`crates/areka-emo-text/src/cursor_tag.rs:158-161`、当てるのは `layout_scan.rs:461-474`）。1 行目に書くと Y はもともと開始点なので、字の位置は `\_l` の無い台本と同じになる。
- **影響**: 要件 7.2 のテストが、動いている実装を「働いていない」と判定する。実装のときに `\_l` だけ確かめを外すと、7.2 を満たさなくなる。
- **提案**: `\_l` の台本は、改行で 2 行目に進めてから書くと決める（例: `あ\nい\_l[abc,0]う`）。`う` の Y が 1 行目へ戻り、X が `い` の直後のままなら、「読めた軸だけが働き、読めない軸は動かない」ことまで確かめられる。比べる相手は `あ\nいう` にする。
- **つながる要件**: 7.2・2.1（5 行目）
- **根拠**: design.md「働きを見る足場」の表の `\_l` の行と、その下の 1 つ目の項

### 🔴 重大な指摘 3: 名前の無い `\![change,…]` の後ろの `\s`・`\b` で、strict と検査が食い違う

- **懸念**: `diagnose` は、名前の有無を見ずに `change` の第 1 引数だけで「切り替えた」とみなし、後ろの `\s`・`\b` を診ない（`crates/areka/src/mcp/check_script_judge.rs:57-64`）。再生では `\![change,ghost]` は断られて切替が起きないので、`\![change,ghost]\s[99999]` の strict の記録は 2 件、診断は 1 件になる。この台本は「中で切り替えない」を含む ⑺ の 5 つの条件を満たすと読める。
- **影響**: 要件 4.2 の「同じ集まり・同じ順」が、本 spec が新しく診る台本で成り立たない。設計は混ざった台本の切替を最後に置いてテストを通すだけで、文書に例外を書いていない。文書を読む AI は、件数の違いを areka の誤りと受け取る。
- **提案**: 要件 1.9（⑶ の 1〜17 行目の診断を変えない）を守るため、コードは変えず、文書の条件を実物に合わせる。⑺ の 1 つ目の条件を「シェル・バルーン・ゴーストを切り替えるタグ（名前が無くて断られるものを含む）を持たない」にし、⑷ の「切替の後ろの `\s`・`\b`」にも同じことを書く。設計の「文書」の節に、この 2 か所を加える。`diagnose` の側で断られた切替を数えない案は、6〜8 行目の診断が増えて要件 1.9 に触れるので採らない。
- **つながる要件**: 4.2・1.9・6.2・6.4
- **根拠**: design.md「Integration Tests」の混ざった台本の項、「文書」の ⑷・⑺

## 設計の強み

1. **strict と検査が別の答えを持つ余地が無い**。点を積む決まりを `command_points` 1 つに、判定を作る所を `canonical()` 1 つに置く。`StrictJudges` の新しい関数に既定の実装を付けないので、書き忘れはコンパイルで見つかる。
2. **記録を変えないことを先に固定する順序**。取り出しの前に記録の水準・出所・文・欄をテストで固定し、移動と診断の追加を別の変更にする。`BindDirective`・`HeightSpec` を公開せず、`Refusal::NoTargets` の型も変えないので、Debug の字面が変わらない。

## コードと照らして確かめたこと

| 設計の主張 | 結果 |
|---|---|
| 受け手の表は 59 行で、31・20・6・2 に分かれる | 合う。`CANONICAL_ROWS`（`consumer_ledger.rs`）は 59 行。⑷ の表は 31 個、診るものは要件 2 の 19 個と `set,choicetimeout` で 20 個、内部用の名前は 6 個、引数を取らないタグは 2 個で、重なりも漏れも無い |
| ⑶ は 17 行から 38 行、文面の表は 11 行から 13 行、検出点は 16 個から 20 個 | 合う。足す行は 18〜38 の 21 行。数を書いたテストは `strict_judges_tests.rs`（17・11）と `strict_tests.rs:105`（16） |
| `StrictJudges` の実装は本番 1 つとテスト 7 つ | 合う。`areka-sakura` に 4 つ、`areka-ghost` に 2 つ、`areka-runtime` に 1 つ |
| 判定の関数の署名 | `parse_move_command`（`&[String]`）・`parse_zorder_tokens`・`parse_cursor_coord`・`resolve_cursor_axis` は `pub` で、設計の呼び方と合う。`parse_window_state` と `ParsedWindowState` は非公開で、設計どおり `pub(crate)` にすれば呼べる |
| 網羅の `match` に挙げた枝 | 合う。`MoveNote` 8 個・`TimedNote` 5 個・`CursorDegrade` 3 個・`Refusal` 3 個・`ScriptRefusal` 5 個・`Rejection` 3 個・`ParsedWindowState` 3 個に漏れは無い。`DuplicateTime` が `\![move]` から出ないことも `timed.rs` の読みと合う |
| `\f[height,…]` を試す 3 つの大きさ | 足りる。相対は今の大きさが大きいほど通りやすいので最大の有限の数で、百分率は小さすぎる・大きすぎるの両側を最大と最小で確かめられる（`look.rs:893-917`）。`0`・負の百分率・`inf` は 3 つとも断られる |
| 記録の出所が変わらない | 合う。記録を書くファイルは動かず、`log_history.rs:125-145` の規則（`areka::update`・`areka::install`・`UNKEPT_TARGETS` の `install_cue`）に当たり続ける |
| `\_l` と `set,choicetimeout` で同じ診断が 2 件にならない | 合う。`decode_cursor` は読みの印を付けず、`choicetimeout` は `command_args` が「誤りなし」を返す |
| strict と検査の並び | 合う。どちらも読みの印 → 命令の腕の順で積む。`Cursor` の腕で合図を積んだ後に控えても、順番は命令の頭で決めた値を使う（`compile.rs` の `Tracer::head`・`find`） |
| 働きを見る足場を今ある物で組める | 組める。`areka` のテストは `areka-session` の `test-support` から `areka-runtime`・`areka-placement` の `test-support` まで連鎖で開く。`run_zorder_drain_phase`・`spawn_first_seat_windows`・`MockSurfaceOutput`・`BindResolver::from_groups`・`current_look`・`LayoutEngine::layout`・`FixedMetrics` はどれも `pub`。13 の受け口を並べて組む見本が `runtime_tests/consumer_ledger_agreement_tests.rs` に在る。直すのは指摘 2 だけ |
| 「未対応」の語の一覧 | `readme` の種類（スペース区切りを含む）・`explorer` の種類・`platform`・`updateother` の 3 つの指定・インストールの種別 4 つ・更新オプションの 3 語を ukadoc で引き直し、合っていた |
| ときどき赤になるテストの直し | 合う。`wait_answer` は届いている答えも `try_answer` で拾い、断りの答えのゴーストの名前は空の文字列である（`areka-mcp` の `bridge.rs:29`） |

## 小さな訂正

タスクを作る前に設計の文へ反映すればよい。

1. **台帳の行が 3 つ足りない**: `doc/ukadoc-coverage/ledger/sakura-script.toml` の 3786・3824・3843 行目は「受け口は `update_cue.rs`、引数の解析は同じファイルの `parse_update_command`」と書いている。関数を移すとこの文が誤りになる。直す行は 7 行ではなく 10 行である。
2. **使われない再輸出の警告**: `update_cue.rs` の `Refusal`・`Parsed` は、移した後はテストだけが名前で使う（受け口は値を `?refusal` で記録するだけ）。`destination.rs` の `OpenKind`・`Rejection` と同じく `#[cfg(test)]` で再輸出する。
3. **使われない `use`**: `dispatch_and_wait` の直しで、`check_script_tests.rs:18` の `try_outcome` を使う所が無くなる。この行も除く。
4. **数を書いた説明**: `strict.rs:60`（16 個すべて）・`strict_tests.rs:8`・`check_script_judge_tests.rs:2` と `602`・`strict_judges_tests.rs:232` の「16」「17 行」も、実物に合わせて直す。

## 最終の判定

**GO**。判定の置き場・依存の向き・strict との一致の作りはコードと合い、実装の道筋もはっきりしている。重大な指摘 3 件は、再輸出 1 行・テストの台本の決め方・文書の 2 か所の文で直せる。

次にすること:

1. 設計ディスカッションで、指摘 1〜3 と小さな訂正を設計に反映する。指摘 3 は、文書を直す案（推奨）でよいかを開発者が決める。
2. 設計の承認の後、`/kiro-spec-tasks check-script-arg-checks` でタスクを作る。
