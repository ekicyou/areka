# 設計の検証: crate-tangle-survey

- 検証日: 2026-12-23（枝の HEAD `8d40a38`）
- 対象: `design.md`（`requirements.md`・`research.md`・整理の spec 4 本の `brief.md` と突き合わせた）
- 方法: 設計の決まりを、`cargo metadata` と `crates/**/*.rs` の字面の検索で実物に当てた。設計が書く試作の数（3,846 ファイル・口 34 など）は再計算していない。

## 要約
**判定: GO（条件付き）**。クレートの置き場・依存の向き・門の表の形に、作り直しが要る問題は無い。ただし、名前を引く決まりは今の実物の再公開を数え漏らす。差の鍵は、ファイルを移す整理の spec の報告を読みにくくする。この 2 件を、タスクを作る前に `design.md` で直す。

## 重大な指摘

### 🔴 指摘 1: 名前を引く決まりが、関数と同じ名前のモジュールで持ち主を取り違える
**問題**: 「名前を 1 段引く」の順は、子のモジュール（2）が名前を付けた `use`（3）より先に当たる。`mod x;` と `pub use x::x;` が並ぶと、`use` した関数でなくモジュールに着く。Rust の `use` は、同じ名前の型・モジュールと関数を両方引くので、1 つ目で止めると関数を落とす。`pub` だけを見る制限も 3 と 4 にしか無く、公開でない `mod` にも当たる。

**証拠**:
- `crates/areka-emo-compose/src/lib.rs:53` が `pub mod pattern_word;`、同 63 行が `pub use pattern_word::{…, pattern_word};`。
- 関数 `pattern_word` を定義しているのは areka-parsers で、`crates/areka-emo-compose/src/pattern_word.rs:6` が再公開している。areka-parsers の側も `mod pattern_word;`（公開でない・`shell/mod.rs:90`）と `pub use`（同 127 行）が並ぶ。
- `areka_emo_compose` からこの関数を引くファイルは 3 つある（areka-seriko の `table_calls.rs:12`・`table_import.rs:9`・`table_calls_dot_sakura_tests.rs:6`）。設計の順では、持ち主が areka-emo-compose のモジュールになり、持ち主でないクレートからの道に数えられない。
- `mod x` と `pub use x::x` の組は、ほかに `areka_sakura::compile`・`areka_nar::crc32`・`areka_parsers::shell::parse`・`log_capture_kit::capture` などにもある。

**同じ節のもう 1 つの穴**: 6 番は、モジュールから `*` が外のクレートへ出ていれば `Undecided` を返す。先頭の名前の 3 番も `*` を含めて引くので、文のとおりに作ると、`use bevy_ecs::prelude::*;` と `use areka_…::…;` が並ぶファイルで、先頭が依存のクレートと決まる前に `Undecided` になる。外のクレート（`bevy_ecs`・`windows`・`std`・`tracing`）の `*` とワークスペースのクレートの `use` の両方を、字下げなしで書くファイルは 205 ある。

**影響**: 3.3・3.4 の道の数と持ち主が違う値になり、9.5 の `non_owner_routes` の行が、残っている道を 0 と判定する。`crate-tangle-src-folders` が親の名前のフォルダを作ると、同じ形はさらに増えうる。

**直し方**:
1. 道の最後の名前は、型・モジュールの側と関数・定数の側を別々に引く。両方に着いたら、モジュールでない方をその `use` の項目とする。道の途中の名前は、モジュールの側だけを引く。
2. 別のパッケージから引くときは、1 と 2 でも `pub` の物だけを見る。
3. 先頭の名前を引く 3 番では、`Undecided` を「見つからない」と扱い、4 番へ進む。4 番でも決まらないときだけ `Undecided` にする。
4. 見本のテストに、`pub mod x; pub use x::x;` を 2 つのクレートで中継する形と、外のクレートの `*` と依存の `use` が並ぶ形を足す。

**要件**: 3.1、3.3、3.4、3.8、9.5
**設計の場所**: 「resolve」の「先頭の名前」と「名前を 1 段引く」

### 🔴 指摘 2: モジュールを移すと、変わっていない物が差に「増えた」「無くなった」と出る
**問題**: 差の鍵 `reexport`・`item`・`route`・`hook_bundle` は、モジュールの道を含む。D-7 は行番号とファイル名を外したが、`skin_switch.rs` を `skin/switch.rs` へ移すとモジュールの道が変わり、同じ項目が `removed` と `added` の 2 件になる。`route` の鍵も `item` を含むので、その項目の道も全部 2 件ずつ出る。`research.md` はこの動きを代償として書いているが、`design.md` には無い。

**証拠**:
- `crate-tangle-src-folders` は、4 つのクレートの `src/` の直下のファイル（今は合わせて 820）をフォルダへ移し、外から見える道は変えない。
- この 4 つのクレートが書いている本番とテストの再公開は 15 項目ある（例: areka-session の `shell_balloon_switch.rs:45` の 5 項目）。ほかのクレートが再公開している、この 4 つのクレートの項目は 11 ある（例: `areka_runtime::skin_switch::SkinKind`）。
- 口の束の `ScopeRectReadSeam` と `ScopeMonitorReadSeam` も、`areka-session/src/` の直下の `ghost_session_scope_*.rs` にある。
- 門の `item` と `bundle` は、同じ理由（モジュールの間で動かしても外れない）で名前だけを使う。差と門で、同じ物の見分け方が違う。

**影響**: 整理の spec は差を報告に貼る。何も変わっていない項目が並ぶと、本当に増えた再公開を見落とす。片方だけに在る物を出す 8.3 と、値が変わった物を出す 8.2 が、移した項目では役に立たない。

**直し方**: 差を取る前に、残った `added` と `removed` を「区分・クレート（`item` は持ち主）・名前・`class`」で突き合わせる。1 対 1 で合えば同じ物とみなし、数を比べて、`moved`（前の鍵と今の鍵）に出す。`route` は、組になった `item` の下で道の文字列どうしを比べる。1 対 1 で合わない同名の物（areka-placement の `code_only` など）は、今の設計のまま `added` と `removed` に出す。`diff` のテストに、モジュールだけを移した見本を足す。

**要件**: 8.2、8.3
**設計の場所**: D-7、「diff」の鍵の表

## 軽い指摘
1. **表の例が本番しか見張らない**: `limits.toml` の例の `TalkId` の行は `class` を省いているので、テストのファイルが古い道を引き直しても成功する。`crate-tangle-owners` は本番とテストの両方の `use` を直す。例に `class = "all"` を書くか、Open Questions 2 の決めと一緒に直す。
2. **口の数を減らさずに門を抜ける形がある**: 関数ポインタを持つ `Component`（wintf の `OnCloseRequest`・`OnKeyDown`・`OnTooltip` など 6 つ）、`insert_non_send` で入れる構造体、独自の trait の `Box<dyn …>` は、要件の定義どおり数えない。`crate-tangle-interface` が `Resource` の口をこれらへ移すと、呼び返しが残ったまま数が減る。文書の「数えない物」に 3 つとも足す。
3. **ファイルの区分の 2 番**: 「どれかの木で」は、`tests/`・`examples/` のターゲットの木も含む。`src/` のテスト専用のファイルを `tests/` から `#[path]` で読むと本番になる。今の実物に当たる例は無い。`crate-tangle-tests-home` が支えの部品を動かす前に、「lib・bin・build の木で」に直す。
4. **持ち主を探すときの宣言の種類**: 先頭の名前の 3 番は、関数や定数の宣言にも当たりうる。先頭になれるのはモジュール・型・クレートだけなので、指摘 1 の直しと一緒に限定する。クレートと同じ名前の宣言は、今は `dola`（wintf）と `shiori`（areka-kanade）のモジュール 2 つだけで、どちらも正しく決まる。
5. **門で見張れない数**: `test-support` の連鎖と「決められない」`use` の件数は表に書けない。前者は要件の決め 5 のとおりで、整理の spec は差と `dep_edge`（`kind = "dev"`）を使う。`*` で引く道は `non_owner_routes` に出ないので、`reexports` の行と組で見張るよう文書に書く。

## 良い点
- **実物に当ててから決めている**: `shiori` と `dola` をクレートと取り違える例、feature で 2 つ宣言される `mod`（`balloon_visibility.rs` の `phase`）、同名の無関係の別名 `Receiver` を設計の決まりに入れてある。実物でも同じ形を確かめた。
- **整理の spec が要る門の行をほぼ書ける**: 依存の有無を種類ごとに分ける `dep_edge`、クレートごとの再公開、束ごとの口、`src/` の直下の数がそろい、項目と束は名前だけで引くのでファイルを移しても行が外れない。

## 最終の判定
**GO（条件付き）**。2 件とも `design.md` の決まりの文と見本のテストを直せば済み、要件・クレートの構成・依存は変わらない。

次の手順:
1. 設計の話し合いで指摘 1 と 2 の直し方を決め、`design.md` に入れる。軽い指摘も同じ場で採否を決める。
2. 直した後に `/kiro-spec-tasks crate-tangle-survey` へ進む。
