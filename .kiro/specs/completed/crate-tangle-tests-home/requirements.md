# Requirements Document

## Project Description (Input)
areka の開発者にとって、背骨のクレートのテストが読みにくい。テストの一部が、試す物の持ち主のクレートではなく本体（areka）の中にあり、持ち主と本体の 2 か所を見ないといけないためである。テストの支えを開く機能 `test-support` も areka-session → areka-runtime → areka-placement・dola と連なり、どのテストが何に頼っているかを読み取れない。

この spec は、本体と areka-runtime の中にある 4 つのテストの木を、試す物の持ち主のクレートへ移す。あわせて、`test-support` の連なりとテストのときだけ付く依存を、要るものだけにする。テストの中身と数、本番のコードは変えない。詳細は `brief.md`。

## Introduction
この文書は、どのテストをどこへ置くかの**決まり**を書く。テストはほかの spec の着地で増減するので、対象は「着手の時に 4 つの木に在るテストの全部」とする。表の数は main `69fb9a8e7` の参考で、完了の条件には使わない。優先度の区分は A。

この文書で使う語:
- **背骨のクレート**: areka（本体）・areka-session・areka-input・areka-runtime・areka-placement。前のものほど上の層である。areka-interface は areka-placement の上、areka-runtime の下にあり、Requirement 5 では背骨のクレートに含める。
- **4 つの木**: 本体の `src/runtime_tests/`・`src/session_tests/`・`src/placement_tests/` と、areka-runtime の `src/placement_tests/`。
- **試す物**: テストが動きを確かめる、本番の関数・型・ソースのファイル。
- **支え**: テストだけが使う関数・型・マクロ。検体を配る関数や、背骨の足場（`SpineHarness`）が当たる。
- **代わりの親**: 本体の `runtime_tests/` にある、areka-runtime の親のファイルを写したファイル。`use` の行と子のテストの宣言だけを持つ。
- **対応表**: 移すテストごとに、前の場所と名前・後の場所と名前・そこに置く理由を並べた表。

## 調べて分かったこと

| 木 | ファイル | 行 | `#[test]` | 名指す物 |
|---|---|---|---|---|
| 本体の `runtime_tests/` | 79 | 23,079 | 254 | areka-session を名指すファイルが 31、areka-input までが 5、areka-runtime までが 28、areka-placement までが 5、どれも名指さないものが 10。本体の部品を名指すものは 7 |
| 本体の `session_tests/` | 33 | 9,224 | 130 | 33 の全部が areka-session を名指す。本体の部品を直に名指すものは 23。残りの 10 にも、本体のソースを読むものと、支えを通して本体の `cli` を使うものがある |
| 本体の `placement_tests/` | 6 | 1,501 | 13 | areka-placement・areka-runtime・wintf のソースと、本体の実行例のソースを読む |
| areka-runtime の `placement_tests/` | 20 | 10,884 | 191 | areka-runtime の `target_map`・`assets`・`switch_assets` とソースを使う。中心は、4 つのクレートの観測ログを読む遷移の判定器で、同じクレートの `frame_transition_*` のテストもこれを使う |

数は字面で数えた（支えの中の `use` までは追っていない）。ほかに分かったこと:

| 事柄 | 分かったこと |
|---|---|
| 下へ移せないテスト | areka-runtime のテストは、上の層の areka-session を使えない。使うと、同じ areka-runtime が 2 通りに組まれて型が合わなくなる |
| 本体の支え | `session_tests/mod.rs` の支え（`events_named`・`write_descript`・`warn_or_worse` など）を、4 つの木の外の本体のテスト 100 ファイルほどが使う。`runtime_tests/spine.rs` の足場は `session_tests/` も使う |
| 支えを通した本体への依存 | 切替の足場の支え `switch_rig` は、中で本体の系を登録する。テストのファイルが本体の部品を名指さなくても、本体に頼っていることがある |
| 名前の重なり | `runtime_tests/` の 17 ファイル、`session_tests/` の 3 ファイル、本体の `placement_tests/` の 1 ファイルは、持ち主のクレートに同じ名前のファイルがある |
| 実行ファイルごとの前提 | 確保を数えるテストは、テストの実行ファイルが数える確保器を据えていることに頼る。据えているのは本体と areka-runtime で、areka-session と areka-input は据えていない |
| `test-support` | 機能の行が付ける物は、areka-session が 5（任意の依存 3・下の機能 2）、areka-runtime が 6（任意の依存 3・下の機能 3）、areka-input が 1、areka-interface と areka-placement が 0 |
| 場所を名指す物 | `log-capture-kit` の見張り 3 つの例外表と名簿、`tools/test-all.ps1` の確保のテストの一覧、`doc/ukadoc-coverage/ledger/` の「テスト:」の 33 行、`doc/compat-architecture.md` |

## Boundary Context
- **In scope**:
  - 4 つの木のテストと支えの引っ越し。
  - 背骨のクレートの `test-support` の機能と、テストのときだけ付く依存の整理。
  - 移すことで止まるか範囲の変わる、見張り・道具・今も使う文書の直し。
  - `structure.md` のテストの置き場の節と、許す値の表（`crates/crate-survey/limits.toml`）の更新。
- **Out of scope**:
  - テストの中身の変更、テストの追加と削除。
  - 本番のコードの変更。口と型の置き場は `crate-tangle-interface` で済んでいる。
  - 直下のファイルのフォルダ分け（`crate-tangle-src-folders`）。
  - 4 つの木の外にあるテストの引っ越し（`crate_source!` と一緒に areka-runtime へ移る、その 2 本のテストを除く）と、背骨の外のクレートのテストの置き場。
  - 同じ働きの支えが、もともと複数のクレートに別々に在るものの統合。
  - テストの待ち方・並走での不安定さ・メモリの直し（`areka-test-wait-wording`・`areka-test-parallel-flakes`・`alloc-talk-cage-flakes`・`spine-gpu-device-release`）。
- **Adjacent expectations**:
  - `crate-tangle-interface` が降ろした状態と知らせの型（areka-interface）を使えば、areka-session を引かずに組めるテストがある。
  - `crate-tangle-src-folders` は、テストが持ち主に揃った後の形を元に対象の表を作る。
  - 4 つの木の中のファイルを触るほかの spec は、この spec の着地の後に、移った先を直す。
  - `install-package-type`（`install/` のテスト 3 ファイルの支えの `use` の行）・`link-context-copy`（`menu/runtime_guide_tests.rs`）・`makoto-dll-host`（`tools/test-all.ps1` の別の段）とは、同じファイルを触る。後に着地する側が合わせる。
  - `element-keyframe-motion` は 4 つの木に触らないが、areka-runtime の `lib.rs` と `frame.rs` にテストの宣言を足す。後に着地する側が合わせる。

## Requirements

### Requirement 1: テストの置き場の決まり
**Objective:** As a areka の開発者, I want テストの置き場が試す物から決まること, so that あるクレートの動きを確かめるテストを、そのクレートの中だけで探せる

#### Acceptance Criteria
1. When 実装を始める, the 実装の担当者 shall その時点の `main` で 4 つの木のテストと支えを数え直し、全部を載せた対応表を作る。
2. When テストの置き場を決める, the 対応表 shall そのテストが試す物の持ち主のクレートを置き場とする。
3. If 持ち主のクレートでは、テストが使う上の層の物を引けない, the 対応表 shall テストが使う物の持ち主のうち、最も上の層のクレートを置き場とする。支えを通して使う物も数える。
4. The 置き場のクレート shall 移したテストを `src/` の中の単体テストとして持つ。`tests/` の統合テストへは移さない。
5. When 1 つのファイルの中のテストが別々の置き場に当たる, the 実装 shall ファイルをテストの単位で分け、それぞれの置き場へ移す。
6. When 移し終える, the 本体 shall 本体の本番の物・本体のソース・本体の系の登録のどれかを使うテストと、テストの実行ファイルの前提を確かめるテストだけを、元の 4 つの木に在ったテストのうちから持つ。
7. If 上の層の物を引く理由が、テストが確かめる動きに要らない支えだけである, the 対応表 shall そのテストを 1.3 の置き場に置き、理由の欄に頼っている支えの名前を書く。支えを軽いものへ差し替えて下へ移すことはしない。支えの中身を変えずに下のクレートへ移せるときは、先に支えを移してから置き場を決める。
8. If 1.2〜1.7 のどれでも置き場が決まらないテストがある, the 実装の担当者 shall 移さずに、理由と案を開発者へ報告する。

### Requirement 2: 木と名前
**Objective:** As a areka の開発者, I want 別のクレートの名前の付いたテストの木が無いこと, so that フォルダの名前を見て、置いてあるクレートと違うクレートを探さずに済む

#### Acceptance Criteria
1. When 移し終える, the ワークスペース shall 別のクレートの名前の付いたテストの木（`crate-survey` の `test_trees`）を 1 つも持たない。
2. The areka-runtime の `placement_tests/` のテスト shall areka-runtime に残り、試す物を表す名前の場所へ移る。遷移の判定器と実機のログの確認は、1 つのまとまりとして置く。
3. When 本体に残るテストがある, the 本体 shall それを `runtime_tests/`・`session_tests/`・`placement_tests/` ではなく、試す本体の部品の隣か、試す事柄を表す名前の場所に置く。
4. If ある木のフォルダの名前を変えただけで、中のテストが Requirement 1 の置き場に無い, the 確かめ shall その木を「なくした」と数えない。
5. The 移したテストのファイル shall `structure.md` の兄弟のファイルの決まりに従う。置き場のクレートに試す物のファイルが在れば、その隣に `<stem>_<テーマ>_tests.rs` の名前で置く。
6. If 移す先に同じ名前のファイルかモジュールがある, the 実装 shall 上書きも中身の統合もせず、移すほうを決まりに合う別の名前にする。
7. When 代わりの親の子が、本物の親のあるクレートへ移る, the 実装 shall その子を本物の親から宣言し、代わりの親のファイルを消す。
8. When 代わりの親の子が、本物の親の無いクレートへ移る, the 実装 shall その子を、試す事柄を表す名前の場所に置く。代わりの親は、移した先に作らない。
9. The 移したファイルとその宣言 shall 本番のビルドに入らない。

### Requirement 3: テストの中身と数を変えない
**Objective:** As a areka の開発者, I want 引っ越しの前と後で同じテストが同じことを確かめること, so that テストが緑でも確かめる範囲が狭くなっている、という事故を防げる

#### Acceptance Criteria
1. The 実装 shall テストの関数の名前・本体・期待する値・`#[ignore]` などの印を変えない。変えてよいのは、`use` と `mod` の行、名指す道、読むファイルの相対の道、モジュールの説明、整形の折り返しだけとする。例外として、テストのソースも調べる見張りの 2 本（`engage_is_called_only_from_main_and_the_offline_dump`・`only_the_os_port_spells_shell_execute`）は、歩く範囲に移した先のクレートを足してよい。判定と期待する値は変えない。
2. The 実装 shall 本番のコードを変えない。変えてよいのは、テストの宣言の行と、`test-support` かテストの条件の付いた所だけとする。
3. When 移し終える, the 実装の担当者 shall ワークスペースの全部のテストの一覧を、着手の前と後に同じ条件で `cargo test --workspace -- --list` で取り、突き合わせる。`#[ignore]` の付いたテストの一覧も別に取る。
4. The 突き合わせ shall テストの総数と `#[ignore]` の数が前と同じで、前の一覧の全部のテストが対応表を通して後の一覧の 1 本ずつに当たることを示す。余りも不足も 0 件とする。
5. If ほかの spec の着地を取り込んで数が変わった, the 突き合わせ shall 取り込んだ `main` の一覧を前の一覧として取り直す。
6. The 移したテスト shall 前と同じ前提の下で走る。落ちの報告の据え付け・数える確保器・テストを 1 本ずつにする錠・走るときのフォルダが当たる。
7. If 前提の据え付けを足すために、移す先のクレートにテストの条件の付いた宣言が要る, the 実装 shall それを足してよい。足した宣言は対応表に書く。
8. If 知らせを送るテストが、受け手か取り出しの段が無いために移した先で動かない, the 実装の担当者 shall 期待する値を変えて合わせず、受け手の在るクレートを置き場とする。
9. When 移し終える, the 触ったクレートのテスト shall 全部通り、新しい警告を出さない。

### Requirement 4: テストの支え
**Objective:** As a areka の開発者, I want 支えが 1 か所に在り、使うテストから届くこと, so that 同じ支えを探し回らず、写しも増やさずに済む

#### Acceptance Criteria
1. The 移した支え shall それを使うテストの在るクレートのうち、最も下の層のクレートに 1 つだけ在る。ファイルを作る支え（`write_descript`・`tree`・`junction` など）もこの決まりで置く。例外は、4.4 の支えと、`sample-ghost-kit` に置く emo2 の検体の取得だけとする。
2. When 支えを使うのが 1 つのクレートのテストだけである, the 支え shall そのクレートのテストの条件（`#[cfg(test)]`）の下に在り、外へ公開されない。
3. When 支えを 2 つ以上のクレートのテストが使う, the 支え shall 持ち主のクレートの機能 `test-support` の下か、今あるテスト専用のクレートに在る。
4. The 記録を読むだけの支え（`events_named`・`warn_or_worse`・`levels_of` など）のうち 4 つの木に在るもの shall `log-capture-kit` に在り、移す前にその支えを使っていたテストはそこから引く。
5. The 実装 shall 支えを、引っ越しのために 2 つのクレートへ写さない。
6. When 支えの場所が変わる, the 4 つの木の外のテスト shall 新しい場所から支えを引く。前の道を保つための再公開は足さない。
7. When 移し終える, the ワークスペース shall どのテストからも使われない支えを、移したものの中に残さない。
8. The 背骨の足場（`SpineHarness`） shall areka-session の `test-support` の下に 1 つだけ在り、検体のゴーストと記録の読み取りを、呼ぶ側のテストから受け取る。
9. The 背骨のクレートの `[dependencies]` shall `sample-ghost-kit` と `log-capture-kit` を、任意の依存としても持たない。
10. When 足場の受け取り方を変える, the 実装 shall 足場が組む World・登録する系・検体を前と同じに保つ。

### Requirement 5: `test-support` と依存
**Objective:** As a areka の開発者, I want `test-support` の行とテストの依存が、使っている物だけを表すこと, so that `Cargo.toml` を読めば、どのクレートのテストが何に頼るかが分かる

#### Acceptance Criteria
1. The 背骨のクレートの `test-support` の行 shall そのクレートの `test-support` の下のコードが直接使う物だけを付ける。
2. When あるクレートのテストが、下の層のクレートの `test-support` を使う, the そのクレート shall 自分のテストの依存（`[dev-dependencies]`）でその機能を直接付け、間のクレートの `test-support` から連なるのに頼らない。
3. When 移し終える, the 実装の担当者 shall 背骨のクレートの `test-support` が付ける任意の依存と下の機能を、着手の前と後で並べて報告する。増えた物には、増えた理由を添える。合計の上限は決めない。
4. If ある任意の依存か下の機能を残す, the 実装の担当者 shall それを使う `test-support` の下のコードを 1 つ以上示す。
5. When `test-support` の下の物を、ほかのクレートのテストが使わなくなった, the その物 shall `#[cfg(test)]` の下へ戻る。
6. When 背骨のクレートのソースとテストが、テストのときだけ付く依存を使わなくなった, the そのクレートの `Cargo.toml` shall その依存の行を持たない。
7. The 背骨のクレート shall 上の層のクレートに、本番の依存でもテストの依存でも依存しない。
8. The 本番のビルド shall `test-support` のコードと、テストのときだけ付く依存を含まない。
9. The この spec の変更 shall ワークスペースの外のクレートを足さず、版を変えない。
10. When 依存の行を足すか外す, the 変更 shall `Cargo.lock` と `THIRD-PARTY-NOTICES.md` を、今の道具で作り直したものと一致させる。

### Requirement 6: 場所を名指す見張り・道具・文書
**Objective:** As a areka の開発者, I want テストの場所を名指す物が移した先を指すこと, so that 見張りの範囲が狭くならず、文書からテストへたどり着ける

#### Acceptance Criteria
1. When 実装を始める, the 実装の担当者 shall 4 つの木の場所かモジュールの名前を名指す物と、クレートの `src/` を読んで調べるテストを、ワークスペース全体から洗い出して一覧にする。
2. When 移し終える, the 一覧の見張り shall 前に調べていたファイルを、移した先で 1 本も欠かさず調べる。
3. The 見張りの例外表 shall 移したファイルの場所だけを書き換え、例外の件数を増やさない。
4. When 確保を数えるテストの組（`alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`）の実行ファイルか名前が変わる, the 全体テストの道具（`tools/test-all.ps1`） shall 新しい実行ファイルで 3 つの組を全部走らせ、ほかのテストと並べて走らせない扱いを保つ。
5. If 確保を数えるテストの 3 つの組のどれかで、テストが 1 本も走らない, the 全体テストの道具 shall その組の段を赤にする。ほかの段は変えない。
6. The 今も使う文書（`doc/` の台帳・`doc/compat-architecture.md`・steering の説明） shall 移したテストを新しい場所で名指す。過去の記録（`roadmap-history.md`・`doc/ideas/`・`.kiro/specs/completed/`）は書き換えない。
7. The 未完了の spec の文書 shall 書き換えず、前の場所から後の場所を引ける対応表を、この spec の `research.md` に残す。
8. The ソースのコメント shall 消えた木と、変わった置き場の決まりを、今も在るものとして書かない。

### Requirement 7: 前後の数と steering
**Objective:** As a areka の開発者, I want ほどけた量を数で見て、次にテストを足す人が置き場を迷わないこと, so that 本体の中に別のクレートのテストがまた溜まるのを防げる

#### Acceptance Criteria
1. When 移し終える, the 実装の担当者 shall `crate-survey` で着手の前と後の数を測り、差を報告する。
2. The 報告 shall 木ごとの移した先とテストの数、クレートごとのテストの数の増減、`test-support` が付ける物の前後、テストの依存の行の前後を含む。
3. The 許す値の表 shall 別のクレートの名前の付いたテストの木の行数（`test_tree_lines`）に、ワークスペース全体で上限 0 の行を持つ。
4. When 着地の時の `main` で `crate-survey gate` を走らせる, the 門 shall 上限を超えた行を 0 件と答える。
5. The `structure.md` shall 複数のクレートにまたがるテストの置き場の決まりを 1 か所に書き、消えた木の説明を持たない。
6. The `structure.md` の背骨の各クレートの節 shall `test-support` を付ける相手とテストの依存の説明を、着地した形に合わせる。

### Requirement 8: 進め方
**Objective:** As a areka の開発者, I want 途中で止めても `main` が壊れないこと, so that 大量のファイルの移動を安全に着地させられる

#### Acceptance Criteria
1. The 実装 shall 木か支えのまとまりごとに段を分け、どの段の終わりでもワークスペースが組め、触ったクレートのテストが通る。
2. The 実装 shall 移したファイルを、版の履歴が移動としてたどれる形でコミットする。
3. The この spec shall 1 本の spec、1 つの PR で着地する。
4. When 実装を始める, the 実装の担当者 shall 走っているほかの spec と触るファイルが重なるかを数え、重なりがあれば開発者へ報告する。重なりを理由に着手を待たず、後から着地する側が、先に着地した形に合わせる。
5. When 着地の前に `main` を取り込み、4 つの木に新しいテストが足されている, the 実装 shall それも Requirement 1 の決まりで移す。

## 決めたことと、選ばなかった案

| 決めたこと | 項 | 選ばなかった案と、その理由 |
|---|---|---|
| またがるテストは、使う物のうち最も上の層のクレートの `src/` に置く | 1.3・1.4 | `tests/` の統合テストに置く。非公開の物を引けず、テストのために公開を広げることになる |
| 支えだけが上の層に頼るテストは、上の層に置いて支えの名前を記録する | 1.7 | 支えを軽いものへ差し替えて下へ移す。走る系が減り、確かめる範囲が狭くなる |
| areka-runtime の `placement_tests/` は、残して名前を改める | 2.2 | areka-placement へ移す。areka-runtime の部品を使うので、依存の向きが逆になる |
| 置き場の違うテストが混ざるファイルは、テストの単位で分ける | 1.5 | ファイルごとに最も上の層へ置く。持ち主へ移せるテストが本体に残る |
| `SpineHarness` は areka-session の `test-support` に置き、検体と記録の読み取りは呼ぶ側が渡す | 4.8〜4.10 | 本体に残す。移せるテストが本体に残る。新しいテスト用クレートに置く。areka-session の単体テストから使うと型が合わない |
| `test-support` は使っている物だけにし、合計の上限は決めない | 5.1〜5.4 | 合計を必ず減らす。数を合わせるために、足場を本体に残すことになる |
| 記録を読む支えは `log-capture-kit` に置く | 4.4 | areka-session に置く。areka-runtime 以下のテストから引けない |
| emo2 の検体の取得は `sample-ghost-kit` に置く | 4.1 | areka-session と本体に 1 つずつ書く。同じ関数が 2 つになる |
| テストのソースも調べる見張りの 2 本は、歩く範囲に移した先のクレートを足す | 3.1・6.2 | テストの本体を変えない。移したファイルが調べられなくなる |
| テストの一覧を、対応表を通して 1 本ずつ突き合わせる | 3.3・3.4 | 総数だけを比べる。1 本消えて 1 本増えても気付けない |
| 0 本なら赤にする確かめは、確保の 3 組だけに足す | 6.5 | 名前で選ぶ段の全部に足す。引っ越しと関係の無い段まで変えることになる |
| ほかの spec を待たず、後から着地する側が合わせる。未完了の spec の文書は書き換えない | 6.7・8.4 | 待つ相手に足す。どちらかが着地まで止まる。文書を全部直す。60 本を超える spec の文書を、走っているセッションと同時に書き換えることになる |
