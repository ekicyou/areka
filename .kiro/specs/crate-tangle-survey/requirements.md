# Requirements Document

## Project Description (Input)
**誰が困っているか**: areka の開発者。クレートの構成を整理する spec を着地させるたびに、どこまでほどけたかを同じ基準で測り直せない。

**今の状況**: 構成の調べは、main `1c55c5bf` で 1 回だけ手作業で作った構成図しかない。ほどいた所が後の spec でまた絡まっても（再公開を足し直す、上向きの口を足す、本体が下の段を直接名指す）、気付く手段がない。

**何を変えるか**: 1 本のコマンドで、依存の段と重複・型の入口・上向きの口・テストの置き場・`src/` の直下のファイルを数え直せる道具のクレートを足す。結果は短い要約と、機械で読めるファイルに出す。前の値との差を出し、許す値の表より悪くなったら失敗にする。

## Introduction
この spec は、ワークスペースのクレートの構成を数え直す開発の道具を 1 つ足す。基にした資料は `brief.md` で、食い違うところは末尾の節「2026-12-20 棚卸59の再測定」を優先した。

brief が「要件の段で決めること」に挙げた 4 点と、起草とギャップ分析で見つかった点は、2026-12-23 の要件の話し合いで決めた。一覧は末尾の「決めたこと」にあり、本文では「（決め 1）」のように番号で示す。

この文書で使う語:

- **道具**: この spec が足すクレートとその実行ファイル。名前は `crate-survey`（決め 1）。
- **通常の依存**: `Cargo.toml` の依存のうち、テスト用（dev）・ビルド用（build）・任意（optional）でないもの。ターゲットの条件が付いた依存は含める。
- **内部依存**: ワークスペースのクレートから、同じワークスペースの別のクレートへの依存。
- **依存の段**: 通常の内部依存をたどったときの、最も長い道のりの本数。内部依存を持たないクレートは 0。
- **重複した依存**: クレート A が B へ通常の依存を直接持ち、A の別の通常の依存を通しても B に届くときの、A から B への依存。
- **再公開**: `use` の道の先頭がワークスペースの別のクレートを指す、制限の付かない `pub use` の項目（型・関数・定数・モジュール・クレート）。文でなく項目で数え、`*` は 1 件とする。`pub(crate) use` などと、ワークスペースの外のクレートの `pub use` は含めない。同じクレートの中の中継（例: `pub use contract::*`）は件数に入れず、道と持ち主をたどるためにだけ使う。（決め 10）
- **持ち主**: その項目を定義しているクレート。再公開が何段か続くときは、最後にたどり着いたクレート。
- **道**: `use` に書いた、クレートの名前から項目の名前の手前までの並び。例: `use areka_sakura::contract::TalkId;` の道は `areka_sakura::contract`。
- **口**: `Resource` の構造体のフィールドのうち、関数（関数ポインタかクロージャの箱）を値として持つもの。口を 1 つ以上持つ構造体を**口の束**と呼ぶ。
- **テストのファイル**: `#[cfg(test)]` のとき、または `test-support` の feature のときだけクレートに組み込まれるファイルと、クレートの直下の `tests/`・`examples/`・`benches/` の下のファイル。ファイルの名前では分けない。それ以外の `.rs` を**本番のファイル**と呼ぶ。本番のファイルの中でも、同じ条件が付いた部分（例: `#[cfg(test)] mod tests { … }`）に書かれた `use`・再公開・口・クレートの名前は、テストに数える。（決め 11）
- **細部のファイル**: 数えた結果の全部を書いた、機械で読めるファイル。
- **許す値の表**: 門が見る数と、その数に許す上限を書いた表。
- **整理の spec**: `crate-tangle-owners`・`crate-tangle-interface`・`crate-tangle-tests-home`・`crate-tangle-src-folders` の 4 本。

## 今の値の確かめ
2026-12-23 に main `42f78cf` の内容を、`cargo metadata --no-deps` と使い捨ての字面の走査で測った。道具の実装が満たすべき値ではなく、定義が実物に当てはまるかを見るための目安である。brief の測定元 `1c55c5bf` は手元の浅い履歴に無く、同じ方法で測り直せていない。

| 数えた物 | brief（`1c55c5bf`） | 今回（`42f78cf`） |
|---|---|---|
| クレート | 43 | 44（`flele` を含む） |
| 依存の段の数（0 段を含む） | 9 | 9（`areka` が 8 段で最も高い） |
| 通常の内部依存 / うち重複 | 122 / 72 | 124 / 73 |
| `areka` の直接の内部依存 / うち重複 | 21 / 16 | 21 / 16 |
| 口 | 27 | `SessionHooks` 12・`BodySystems` 16・`InputHooks` 1 で 29。ほかに `CursorQuery`（wintf）・`GhostSeatForgetters`（areka-placement）・`OutputProbe`（wintf）・`ScopeMonitorReadSeam` と `ScopeRectReadSeam`（areka-session・テスト用の差し替え口）が 1 つずつで、全部で 34 |
| 再公開（項目） | 数なし | 本番 57（21 文）、テスト 7（4 文）。本番とテストは、ファイルの名前で分けた目安 |
| `TalkId` を引く道 | 3 通り | 5 通り（`areka_talk`・`areka_kanade`・`areka_kanade::talk`・`areka_sakura`・`areka_sakura::contract`） |
| 本体の中のテストの木 | 約 29,000 行 | `runtime_tests` 20,535 行・`session_tests` 8,686 行・`placement_tests` 1,491 行 |
| runtime の中の `placement_tests` | 数なし | 10,768 行 |
| `src/` の直下の `.rs`: emo-text / runtime / placement / session | 200 / 205 / 177 / 168 | 209 / 222 / 199 / 190 |

ソースは 3,907 ファイル・約 116 万行で、口を探す走査は Linux のクラウドの環境で 5 秒足らずで終わった。

## 整理の spec が要る数

| spec | 着地の前後で比べる物 | この spec の要件 |
|---|---|---|
| `crate-tangle-owners` | areka-placement から areka-ghost への依存の有無、areka-emo-text から areka-sakura への依存と使っているファイルの数、再公開の数、型を引く道の数 | 2、3 |
| `crate-tangle-interface` | 口の束ごとの口の数、背骨のクレートの直接の依存と重複 | 2、4 |
| `crate-tangle-tests-home` | 持ち主でないクレートにあるテストの木と行数、`test-support` の feature の連鎖、テスト用の依存 | 2、5 |
| `crate-tangle-src-folders` | `src/` の直下のファイルの数、接頭辞の集まり | 6 |

テストの件数は、この道具では数えない。`crate-tangle-tests-home` が、件数を突き合わせる方法を自分の要件の段で決める。

## Boundary Context
- **In scope**:
  - 道具のクレートの新設と、5 種類の数（依存・型の入口・口・テストの置き場・`src/` の直下）の計測。
  - 要約と細部のファイルの出力、前の値との差、許す値の表と門。
  - 小さな手作りのワークスペースを使った決定論テスト。
  - `doc/` の使い方の 1 ページと `doc/README.md` の行、`structure.md` の節。
- **Out of scope**:
  - 構成を直すこと（整理の spec が行う）。
  - 構成図などの絵の出力。
  - `tools/test-all.ps1` に段を足すこと（決め 2）。
  - ワークスペースの外の依存（crates.io のクレートと `vendors/`）の調べ。
  - 今あるクレートのソースの変更。
- **Adjacent expectations**:
  - 整理の spec は、着地の前と後に道具を手で回して差を報告し、ほどいた所の行を許す値の表に足すか、上限を下げる。どの数を門にするかは整理の spec が決める。
  - 実装は `Cargo.lock` に自分のクレートの項目を足す。同じファイルを変える spec とは同じウェーブに置かない。根の `Cargo.toml` の members は `crates/*` なので変えない。

## Requirements

### Requirement 1: 1 本のコマンドで測る
**Objective:** areka の開発者として、構成の数を 1 本のコマンドで測り直したい。整理の spec の前後を同じ基準で比べるためである。

#### Acceptance Criteria
1. When 開発者がワークスペースの中で道具の計測を実行する, the crate-survey shall ワークスペースの全クレート（道具自身を含む）について Requirement 2 から 6 の数を 1 回の実行で全部数える。クレートのフォルダの中に入れ子で置かれた別のワークスペース（例: `crates/pilot/examples/pilot-windows-rs-next/`）は数えない。
2. When 開発者がビルド済みの道具を実行する, the crate-survey shall 開発者の机で 1 分以内に計測を終える。時間は実装のときに手で測って記録し、全体テストの合否には使わない。
3. The crate-survey shall 測る対象のクレートをコンパイルせず、ネットワークを使わずに計測する。
4. The crate-survey shall 細部のファイルのほかに、ワークスペースのファイルを作成・変更・削除しない。
5. When 同じソースを、前の値の指定も同じにして 2 回測る, the crate-survey shall 同じ内容の細部のファイルを出す。時刻と絶対パスは書かない。改行コードとパスの区切り文字の違いは結果に影響させない。
6. If ワークスペースの情報またはソースのファイルを読めない, then the crate-survey shall 読めなかった対象と理由を標準エラーに出し、計測の失敗として終わり、途中までの数を結果として出さない。
7. The crate-survey shall コメントと文字列の中に書かれた字面を、`use`・再公開・口として数えない。

### Requirement 2: 依存の段と重複
**Objective:** areka の開発者として、どのクレートが何段目にあり、どの依存が余分かを知りたい。消せる依存を選ぶためである。

#### Acceptance Criteria
1. The crate-survey shall クレートごとに、依存の段・通常の内部依存の数と相手・重複した依存の数と相手を出す。
2. The crate-survey shall ワークスペース全体について、クレートの数・依存の段の数・通常の内部依存の合計・重複した依存の合計を出す。
3. When 内部依存がテスト用・ビルド用・任意のどれかである, the crate-survey shall それを依存の段と重複の計算に入れず、クレートごとに種類を分けて数と相手を出す。
4. The crate-survey shall 内部依存ごとに、依存する側のクレートで相手のクレートの名前を書いているファイルの数を、本番のファイルとテストのファイルに分けて出す。コメントと文字列の中の名前は数えない。（決め 5）
5. The crate-survey shall クレートの feature のうち、任意の内部依存を有効にするものと別のクレートの feature を有効にするものについて、feature の名前と有効にする相手を出す。内部依存の行が相手の feature を有効にするとき（例: 開発用の依存の `features = ["test-support"]`）も、その名前と相手を出す。（決め 5）

### Requirement 3: 型の入口
**Objective:** areka の開発者として、別のクレートの型を再公開している所と、同じ型を引く道の数を知りたい。型を持ち主から引く形に揃えるためである。

#### Acceptance Criteria
1. The crate-survey shall 再公開ごとに、再公開しているクレート・ファイルと行・項目の名前・持ち主を出す。
2. When 再公開が `*` で書かれている, the crate-survey shall 1 件の再公開として数え、`*` で書かれていることを細部のファイルに示す。
3. The crate-survey shall 再公開されている項目ごとに、別のパッケージの `use` がその項目を引く道と、道ごとのファイルの数を出す。同じパッケージの `tests/` や `examples/` が自分のライブラリを引く `use` は数えない。
4. The crate-survey shall 道の数を、持ち主のクレートから始まる道と、持ち主でないクレートから始まる道に分けて出す。
5. When 1 つの `use` の文が波かっこで複数の項目を引く, the crate-survey shall 項目ごとに 1 つの道として数える。
6. When 項目が `as` で別の名前を付けて引かれるか再公開される, the crate-survey shall 元の名前の項目として数える。
7. If 名前が同じで持ち主の違う項目がある, then the crate-survey shall 別の項目として数える。
8. If 別のクレートからの `use` が `*` で書かれているか、再公開されている項目を引くかどうかを字面の走査で決められない, then the crate-survey shall その `use` を「決められない」として件数を要約に、場所を細部のファイルに出す。
9. The crate-survey shall 再公開と道を、本番のファイルとテストのファイルに分けて数える。
10. The crate-survey shall `use` を使わずに式や型の中へ直接書いた道を数えず、数えないことを使い方の文書に書く。（決め 4）

### Requirement 4: 上向きの口
**Objective:** areka の開発者として、関数ポインタの束とその口の数を知りたい。下の層が上の層を呼び返す所を減らし、また増えたら気付くためである。

#### Acceptance Criteria
1. The crate-survey shall ワークスペースの全クレートの本番のファイルから口の束を探し、束ごとに、クレート・ファイルと行・構造体の名前・口の数・口の名前を出す。（決め 3）
2. The crate-survey shall 口の数の合計を、ワークスペース全体とクレートごとに出す。
3. The crate-survey shall 名前の付いたフィールドの構造体と、名前の無いフィールドの構造体（例: `CursorQuery`）の両方を数える。
4. When フィールドの型が、関数ポインタを `Option` や `Vec` などで包んだもの、または関数ポインタに付けた型の別名（ほかのクレートで付けた別名を含む）である, the crate-survey shall そのフィールドを 1 つの口として数える。
5. When フィールドの型が、クロージャを入れる箱（`Box<dyn Fn…>`・`Arc<dyn Fn…>` など）、それを包んだもの、またはそれに付けた型の別名である, the crate-survey shall そのフィールドを 1 つの口として数える。（決め 3）
6. When フィールドの型が、関数を運ぶ列の端（例: `WintfTaskPool` の `mpsc::Receiver<BoxedCommand>`）である, the crate-survey shall そのフィールドを口として数えない。（決め 3）
7. The crate-survey shall `Resource` でない構造体の関数ポインタのフィールドを、口として数えない。
8. The crate-survey shall 口の束が上の層と下の層のどちらを呼ぶかを判定せず、判定しないことを使い方の文書に書く。

### Requirement 5: テストの置き場
**Objective:** areka の開発者として、試す物の持ち主でないクレートにあるテストの木と行数を知りたい。テストを持ち主のクレートへ戻す進み具合を測るためである。

#### Acceptance Criteria
1. When クレートの `src/` の下に `<名>_tests` という名前のフォルダがあり、`<名>` か `areka-<名>` がワークスペースの別のクレートの名前と一致する, the crate-survey shall そのフォルダを「持ち主でないクレートにあるテストの木」として数える。`_` と `-` は同じ文字として比べる。（決め 6）
2. The crate-survey shall テストの木ごとに、置いてあるクレート・フォルダ・持ち主のクレート・`.rs` のファイルの数・行数を出す。
3. The crate-survey shall テストの木の中のファイルごとに、`use` が名指すワークスペースのクレートの一覧を細部のファイルに出す。
4. The crate-survey shall テストの木の数と行数の合計を、ワークスペース全体で出す。
5. When フォルダの名前が 1 の決まりに合わない, the crate-survey shall そのフォルダを数えない。

### Requirement 6: src の直下のファイル
**Objective:** areka の開発者として、`src/` の直下のファイルの数と接頭辞の集まりを知りたい。フォルダに分けるクレートと、分け方の候補を選ぶためである。

#### Acceptance Criteria
1. The crate-survey shall クレートごとに、`src/` の直下にある `.rs` のファイルの数を、合計・本番のファイル・テストのファイルに分けて出す。下のフォルダの中のファイルは数えない。
2. When 1 つのクレートの `src/` の直下で、2 つ以上のファイルが同じ接頭辞（ファイル名を `_` で区切った先頭からの並び）を共有する, the crate-survey shall その接頭辞とファイルの数を細部のファイルに出す。ファイル名の全体も接頭辞の 1 つとし、`balloon.rs` は `balloon` に数える。例: `balloon` と `balloon_visibility` は別々の集まりとして出す。（決め 7）
3. The crate-survey shall フォルダに分けるべき集まりかどうかを判定しない。

### Requirement 7: 要約と細部のファイル
**Objective:** areka の開発者として、端末では要点だけを読み、細部はファイルで調べたい。報告に貼る数と、直す場所の一覧の両方が要るためである。

#### Acceptance Criteria
1. When 計測が終わる, the crate-survey shall 5 種類の数の全体の値を、20 行以内の要約として標準出力に出す。
2. The crate-survey shall 端末に出す文を ASCII だけで書く。
3. When 計測が終わる, the crate-survey shall Requirement 2 から 6 の数と一覧の全部を細部のファイルに書き、その場所を要約に示す。
4. Where 開発者が細部のファイルの出力先を指定する, the crate-survey shall 指定された場所に書く。指定が無ければ、そのワークツリーの `target/` の下の決まった場所に書く。
5. The crate-survey shall 細部のファイルの一覧を決まった順に並べ、パスはワークスペースの根からの相対パスで書く。
6. If 細部のファイルを書けない, then the crate-survey shall 書けなかった場所と理由を標準エラーに出し、計測の失敗として終わる。

### Requirement 8: 前の値との差
**Objective:** 整理の spec を進める開発者として、着地の前と後の数の差を出したい。何がどれだけほどけたかを報告するためである。

#### Acceptance Criteria
1. When 開発者が前に出した細部のファイルを指定して計測を実行する, the crate-survey shall 要約の数ごとに、前の値・今の値・差を出す。前のファイルと出力先が同じ場所でも、前の値を読んでから書く。（決め 8）
2. When 前の値が指定されている, the crate-survey shall クレートごとの依存・再公開・道・口の束・テストの木・`src/` の直下のファイルの数について、値が変わったものを一覧にして細部のファイルに出す。
3. When クレート・依存・再公開・口の束・テストの木が、前と今の片方だけにある, the crate-survey shall 増えたものか無くなったものとして名前を出す。
4. When 前の値が指定されていない, the crate-survey shall 差を出さずに計測を終える。
5. If 指定された前のファイルを読めないか、形式の版が今の道具と合わない, then the crate-survey shall 理由を標準エラーに出し、計測の失敗として終わる。
6. The crate-survey shall 差の大きさや増減を、成功と失敗の判定に使わない。

### Requirement 9: 許す値の表と門
**Objective:** areka の開発者として、ほどいた所がまた絡まったら失敗として知りたい。後の spec が気付かずに元へ戻すのを止めるためである。

#### Acceptance Criteria
1. When 開発者が門の判定を実行する, the crate-survey shall 今のソースを測り直し、許す値の表の各行について今の値と上限を比べる。このとき細部のファイルは書かない。
2. When 今の値がどの行でも上限以下である, the crate-survey shall 成功として終わる。
3. If 今の値が上限より大きい行がある, then the crate-survey shall その行の全部について、数の名前・対象・上限・今の値を出し、門の失敗として終わる。
4. When 今の値が上限より小さい行がある, the crate-survey shall 上限を下げられることを知らせ、成功と失敗の判定は変えない。
5. The crate-survey shall 許す値の表で、次の数を門の対象にできる。
   - 全体とクレートごとの、通常の内部依存の数と重複した依存の数。クレートごとの依存の段。
   - クレート A から B への依存の有無（通常の依存と、テスト用などほかの種類を分ける。上限 0 は「依存しない」を表す）。
   - 全体とクレートごとの再公開の数。項目ごとの、持ち主でないクレートから始まる道の数。
   - 全体・クレートごと・束ごとの口の数。
   - 全体とテストの木ごとの行数。
   - クレートごとの `src/` の直下のファイルの数。
6. When 表の行が指す項目・束・テストの木・依存が今のソースに無く、行が名指すクレートは在る, the crate-survey shall 今の値を 0 として比べ、その名前が今のソースに無いことを知らせる。成功と失敗の判定は変えない。（決め 12）
7. If 表の行が、ワークスペースに無いクレートか、道具の知らない数を名指す, then the crate-survey shall その行を示し、表の誤りとして終わり、成功にしない。
8. If 許す値の表を読めない, then the crate-survey shall 理由を標準エラーに出し、表の誤りとして終わり、成功にしない。
9. The crate-survey shall 許す値の表の各行に、上限をその値にした理由を書けるようにする。
10. The crate-survey shall 許す値の表を自動で書き換えない。
11. When この spec が着地する, the crate-survey shall 行が 1 つも無い許す値の表をリポジトリに持つ。（決め 9）
12. The crate-survey shall 終了コードで、成功・門の失敗・計測か表の誤り・使い方の誤りを区別する。

### Requirement 10: 確かめと文書
**Objective:** 後から道具を使う開発者として、数え方が確かで、使い方がすぐ分かる状態にしたい。整理の spec が説明なしに回せるようにするためである。

#### Acceptance Criteria
1. The crate-survey shall 重複した依存・再公開と持ち主・道・口・テストの木・接頭辞・門の判定の決まりを、小さな手作りのワークスペースを使い、何度回しても同じ結果になるテストで確かめる。
2. The crate-survey shall 今のワークスペースの実際の数を、テストの期待値にしない。並んで走るほかの spec がファイルを足しただけで全体テストを失敗させないためである。
3. The crate-survey shall areka の実行時のクレートから依存されず、配布物と crates.io への公開に含まれない。
4. The crate-survey shall 使い方の文書として `doc/` に 1 ページを持ち、計測・前の値との差・門の回し方、数の定義と数えない物、許す値の表の行の足し方、整理の spec が着地の前後に行う手順を書く。
5. When この spec が着地する, the crate-survey shall `doc/README.md` の表と `structure.md` に、道具と文書の置き場所を載せる。
6. When 道具のクレートを足した後で全体テストを回す, the crate-survey shall 今あるテストとライセンスの一覧の確かめを失敗させない。

## 決めたこと
2026-12-23 の要件の話し合いで、全部を推奨案で決めた。承認は、開発者の指示（親セッションが条件に従って承認する）による。決め 1 から 4 は brief の「要件の段で決めること」の 1 から 4 に当たる。

| 番号 | 問い | 決め | 根拠 |
|---|---|---|---|
| 決め 1 | 道具のクレートの名前 | `crate-survey` | 「調べる対象 + `survey`」の形が `ukadoc-survey` と揃う。整理が終わった後も構成を測り続けるので、`tangle` を入れない。代案は `crate-tangle-survey` で、`crate-tangle` の 1 語で spec と一緒に引ける |
| 決め 2 | 門を `test-all.ps1` の段にするか | しない。整理の spec が手で回す | 段にすると、並んで走る spec が `src/` にファイルを足しただけで失敗しうる（brief の再測定の節） |
| 決め 3 | 口の見分け方 | 全クレートの `Resource` を数える。クロージャの箱と型の別名も口に入れ、関数を運ぶ列は除く | 背骨に限ると `CursorQuery` と `GhostSeatForgetters` が漏れる。全部数えても束は 8 つ・口は 34 で、門は束ごとに掛けられる。クロージャの箱を持つ `Resource` は今 3 つある（`OutputProbe`・`ScopeMonitorReadSeam`・`ScopeRectReadSeam`。どれも型の別名を通す）。関数ポインタを箱に替えるだけで数が減るのを防ぐためにも入れる |
| 決め 4 | 道を字面の `use` だけで数えるか | 字面だけで数える | コンパイルしないことと 1 分以内を守るため。試作で `TalkId` の 5 通りの道を再現できた。`rustdoc` の JSON はコンパイルと nightly が要る。式の中に直接書いた道（今は 64 か所）と、`use` の `*`（26 件・うち本番 2 件）が引く項目は数えられない |
| 決め 5 | brief の 5 種類に無い、依存を使っているファイルの数と feature の連鎖も出すか | 出す。門の対象にはしない | `crate-tangle-owners` は areka-emo-text から areka-sakura への使い方を、`crate-tangle-tests-home` は `test-support` の連鎖を比べる |
| 決め 6 | テストの持ち主の決め方 | フォルダの名前で決める | 今の対象の 4 つの木をちょうど拾う。`tests_ex` や `tests` という名前の wintf のフォルダは拾わない。フォルダの名前を変えるだけでも数が減るので、ファイルごとの名指すクレートの一覧（5.3）で確かめられるようにした |
| 決め 7 | 接頭辞の切り方 | `_` で区切った全部の長さを出す | `balloon` と `balloon_visibility` のどちらで切るかは `crate-tangle-src-folders` が決める |
| 決め 8 | 前の値の置き場 | 開発者が前の細部のファイルを指定する。リポジトリには入れない | 入れると、クレートを触る spec のたびに書き直しと衝突が起きる |
| 決め 9 | 着地の時点の許す値の表 | 行なし | どの数を門にするかは整理の spec が 1 本ずつ足す（brief の Desired Outcome） |
| 決め 10 | 再公開を文で数えるか項目で数えるか | 項目で数える | 1 つ減らすたびに数が動く。文で数えると、波かっこの中を減らしても数が変わらない |
| 決め 11 | 本番とテストの分け方 | `#[cfg(test)]` などの条件で分ける | 名前で分けると、`emo2_e2e.rs` などテスト専用の十数ファイルを本番に数える |
| 決め 12 | 表の名前が今のソースに無いとき | 知らせるだけで、合否は変えない | 綴り違いに気付けるようにする。整理で消えたのが正しい行もあるので、失敗にはしない |
