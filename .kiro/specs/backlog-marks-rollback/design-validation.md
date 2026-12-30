# 設計の検証: backlog-marks-rollback

2026-12-30 に、`design.md`・`requirements.md`・`research.md` を、今のコードと、`main` に在る `backlog-canon-store`・`timer-raise-directives`・`click-wait-tag` の設計と突き合わせた。確かめ方は読むことだけである。

## 設計レビューの要約

設計の骨組みは、今のコードとも 3 本の設計とも合っている。要件 1.1〜7.9 には、どれも担当の部品とテスト（7.9 は文書の節）が割り当てられている。ただし、直すファイルの一覧に漏れがあり、このまま実装すると、`areka-kanade` が組み立てられず、`areka-runtime` のテストが赤になる。どちらも設計への書き足しで直り、骨組みは変わらない。

## 重大な指摘（2 件）

### 🔴 重大な指摘 1: 影響の段の表に 4 つの命令の行が無い

- **問題**: 受け取り手の表に行を足した命令は、影響の段の表 `IMPACT_ROWS` にも行が要る。文書 `doc/impact-tiers.md` の表も同じ中身でなければならない。設計の「Modified Files」・「直す既存のテスト」・「実装の順番」のどれにも、この 2 つのファイルが無い。`research.md` にも出てこない。
- **影響**: 設計どおりに受け取り手の表へ 4 行を足すと、`every_command_with_a_consumer_has_a_row` が赤になる。段の表だけに足すと、`the_document_table_matches_the_rows` と、行の数 `(41, 16, 203)` を固定した `each_tier_has_the_expected_number_of_rows` が赤になる。段を中か高にすると、`medium_and_high_commands_go_only_to_sinks_that_record` も赤になる。`check_script` の段の行にも関わるので、段を設計で決めておく必要がある。
- **直し方**: 4 つとも**低**にする。再生とメモリの中のバックログだけに効き、次の起動まで残る物も、ベースウェアの外へ出る物も無いからである。「Modified Files」に次の 3 つを足し、受け取り手の表の行と同じ変更に入れると書く。
  1. `crates/areka-runtime/src/impact_table.rs`: `low(bang_arg("play", "mark"))` など 4 行。
  2. `doc/impact-tiers.md`: 表に 4 行。表の前の、areka 独自の命令を挙げた文にも足す。
  3. `crates/areka-runtime/src/impact_table_tests.rs`: 低の行の数に 4 を足す。
- **要件**: 7.5（行を足す理由）、7.1（既存のテストを保つ）
- **設計の箇所**: 「Modified Files」、「直す既存のテスト」、「ConsumerLedger の行」、「実装の順番」の 2
- **根拠**: `crates/areka-runtime/src/impact_table_tests.rs:73`・`:235`・`:293`、`doc/impact-tiers.md:5`・`:37`

### 🔴 重大な指摘 2: `actor_mark_select.rs` から `drop_reason` を呼べない

- **問題**: 設計は、クレートの根に置く `actor_mark_select.rs` で `drop_reason` を呼び、警告に理由と相を載せる。しかし `drop_reason` は `pub(super)`、相の名前を返す `phase_label` は公開の指定が無い関数で、どちらも `schedule` の外から見えない。設計は `schedule/change.rs` も `schedule/mod.rs` も「Modified Files」に載せていない。`research.md` は `schedule/mod.rs` を「触らずに済む物」に挙げている。
- **影響**: 書かれたとおりのファイル構成では組み立てが通らない。実装の時にその場で公開の範囲を広げるか、判定を書き写すことになる。書き写すと、`\![raise]` と判定が 2 つに分かれ、「捨てた後に断られることは無い」（要件 2.5）という設計の前提が崩れうる。
- **直し方**: 判定は `schedule/script_raise.rs` に置く。`on_script_raise` の隣に `pub(crate) fn take_mark(state: &State, take: TakeMark) -> Option<ScriptRaise>` を作り、`drop_reason`・警告・`take(…)` の呼び出しをここへ入れる。`actor.rs` の腕がこれを直に呼べば、`actor_mark_select.rs` は要らない。`drop_reason` と `phase_label` の公開の範囲も変えずに済む。受信箱を通すテストは `actor_mark_select_tests.rs` のまま置ける。
- **要件**: 2.5、2.6、3.1
- **設計の箇所**: 「MarkSelect」、「New Files」、「Modified Files」
- **根拠**: `crates/areka-kanade/src/schedule/change.rs:108`、`crates/areka-kanade/src/schedule/mod.rs:477`。クレートの根の `actor_*.rs` が呼ぶのは `pub(crate)` の関数だけである（例: `schedule/sstp.rs:132` の `accepts`）。

## 良い点

- **「送れないなら捨てない」を、順番の工夫でなく処理の置き場所で守っている。** kanade は伝言を 1 通ずつ最後まで処理するので（`actor.rs` の `drive_translating`）、`drop_reason` を見てから捨て、GET を送るまでの間に終了や切り替えは入らない。名前の検査も、目印を付ける時と送る時で同じ `validate_notify` を使うので、捨てた後に断られる道が無い。
- **「先頭」の判断と警告が、組み立ての 1 か所で済む。** `drive.rs` は台本 1 本につき組み立てを 1 回だけ呼ぶので、警告が 1 つの印につき 1 行になるという主張はコードと合う。`Instruction` の `match` に `_` を置かない決まりで、`click-wait-tag` が足す `ClickWait` も見落とさない。

## 軽微な指摘

1. **受信箱に残った選択の記録**: 「仮定と未解決の点」の 1 は「記録しない」とするが、要件 2.5 は「止まった後」も含めて警告を求め、7.4 の例外にも入っていない。要件に例外を足すか、呼ばれずに落ちた時に警告を出すかを、設計の討議で決める。項目は残るので、例外を足す方を勧める。
2. **門が持っている開始**: ゴーストの交代の門（`crates/areka-session/src/ghost_swap/gate.rs:47`）は、番号を振った後の開始を長く持つことがある。その間に選ばれ、SHIORI が台本を返さなければ、後で初めて再生される 1 本が丸ごと貯まらない。決定 5 の「まだ字を出していなかった 1 本も同じ」に当たるが、要件 2.7 の「新しい 1 本」とも読める。この扱いを「番号の境」に書き足す。
3. **`tests/ghost.rs`**: `crates/areka-ghost/tests/ghost.rs` は、通しのテストを `#[path]` の `mod` で束ねている。`backlog_marks_e2e_test.rs` の宣言を足すファイルとして「Modified Files」に載せる。載せないと、テストは走らないまま緑に見える。
4. **`script_raise.rs` の組み立て**: `click-wait-tag` の設計（187 行）は、`script_raise.rs` の要求の組み立ても共有の関数に出す。「共有する部品」の表に 1 行足す。
5. **`alternate` の区間の途中の `clearlog`**: `\__v[alternate,X]漢\![play,clearlog]字` では、X は `漢` の時に取り出し済みなので、`clearlog` の後に何も貯まらない。要件 5.2 をそのまま読むと貯まる。今の決まりのままでよいが、`\__v` の区間が続くと書いた所に、この結果も書く。
6. **目印を送った記録のレベル**: 要件 7.3 の記録が `debug!` なので、既定の絞り込みでは見えない（「仮定と未解決の点」の 5）。選択は遊ぶ人の操作で回数が少なく、行も消えるので、`Mark` の時だけ `info!` にすることを勧める。
7. **`BacklogRevision` の比べ方**: `unmark(as_of)` は印の前後を比べるが、`backlog-canon-store` の型は `PartialEq`・`Eq` だけを持つ。同じファイルの中で数を比べれば足りる。外へ順序を公開しないなら、そう書く。

## 確かめていないこと

- この環境は Linux なので、Windows での組み立て、テスト、実機の確かめはしていない。指摘の「赤になる」「組み立てられない」は、コードを読んで判断した。
- 目印を含む置き場の確保量（約 900 KiB・上限 1 MiB）は、設計の足し算が合うことだけを見た。実測は無い。
- `backlog-canon-store`・`timer-raise-directives`・`click-wait-tag` は設計だけを見た。着地した形との違いは、実装を始める時に確かめる必要がある。
- pasta の取り決めの原文は読み直していない。`requirements.md` の引用が正しいものとして扱った。

## 最終判定

**判定: GO（条件付き）**

**理由**: 骨組み、依存の向き、3 本の設計との合わせ方に、作り直しが要る食い違いは無い。重大な 2 件は、どちらも直すファイルと関数の置き場所の漏れで、直し方が決まっている。

**次にすること**: 設計の討議で重大な指摘 1・2 を `design.md` に反映し、軽微な指摘 1・2・6 を決める。その後に `/kiro-spec-tasks backlog-marks-rollback` へ進む。
