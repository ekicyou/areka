# Requirements Document

## Project Description (Input)
areka の開発者は、Windows の API をアンブレラの `windows` クレート 0.62 で呼んでいる。上流は 0.101（2026-11-30 に crates.io へ公開）で、アンブレラを避けて `windows-core` と `windows-bindgen` の束縛を使う形へ移った。`windows-text`（縦書き）も `windows-reactor` も `windows-core` 0.101 の上に在るので、0.62 のままではどちらも使えない。アンブレラをやめると「どのクレートから見ても `ID2D1Device` は同じ Rust の型」という約束が無くなり、束縛は crate ごとに別の型を作るので、crate の境界で何を渡すかを areka が決める必要がある。

この spec は、全部の crate を `windows` 0.62 から `windows-core` 0.101 と crate ごとの非公開の束縛へ PR 1 本で一気に移す（動きは変えない）。下ごしらえ（一族の外の公開の口・`Send`／`Sync`・COM の受け手・取っ手の作り直し・`human-panic` の撤去）は着地済みの `windows-rs-boundary-prep` が済ませた。詳細は `brief.md`（特に「束縛の境界」「束縛の作り方」「進め方」の【決まり】と「2026-12-08 棚卸52の再測定」の節）。

## Introduction
この spec は windows-rs の移行の 2 本の直列の 2 本目（① `windows-rs-boundary-prep`〔着地済み〕→ ② この spec）で、v0.2.0 の最後の 1 本である。利用者に見える動き（描画・文字・窓・SHIORI の受け渡し・入力・配置）は変えない。着地すると、areka のどの crate も `windows` クレートを使わず、crate の境界で COM を渡す形が型に現れ、後の `emo-text-windows-text` と `windows-reactor` 待ちの spec が始められる。

この文書で使う語:
- **束縛**: `windows-bindgen` が指示書から作る、1 つの crate のための Windows の API の宣言のファイル。crate ごとに 1 つ持ち、その crate の外へは出さない（非公開）。
- **指示書**: 束縛 1 つごとに置く、束縛の出力先・使う名前（`--filter`）・自前で実装する COM（`--implement`）・形の指定を並べたテキストのファイル。
- **束縛を作る道具**: 指示書から束縛を作り直す、公開しない crate（名前は仮。OPEN QUESTION 1）。
- **束縛の型**: 束縛が crate ごとに別々に作る型。Win32 の構造体・取っ手（`HWND` ほか）・列挙と旗・COM のインターフェース・WinRT の型。
- **共通の crate の型**: crate をまたいで同じ型である、上流の共通の crate（`windows-core`・`windows-numerics` ほか）の型。`windows_core::Result`・`Error`・`HRESULT`・`GUID`・`Interface`・`Matrix3x2` など。束縛の型に含めない。
- **描画の一族**: `wintf`・`areka-emo-text`・`areka-emo-present`・`areka-emo-atlas`・`areka-runtime`・areka 本体（`crates/areka`）。束縛は一族の中でも crate ごとに別。
- **包む構造体**: crate をまたいで長く持つ・共有する COM のインターフェース 1 つを包む、自前の公開の構造体。
- **借りの受け口**: crate をまたいでその場で借りて渡すだけの COM を、`T: Interface` の総称で受ける公開の関数の引数。
- **完了の条件 A・B・C**: brief の要件の議題 3。A＝`crates/` の `Cargo.toml` と `.rs` に `windows` 0.62 が無い／B＝出荷する exe の通常の依存の木に `windows` が無い／C＝`Cargo.lock` に `windows` 0.62 が無い。

## Boundary Context
- **In scope**:
  - 束縛を作る道具の crate、各 crate の指示書と束縛（コミットする）、全部の束縛の作り直しの確かめ。
  - 全部の crate（本番・試験・例・i686 と aarch64 の helper・`crates/pilot`）の書き換え。
  - 包む構造体と借りの受け口による、crate をまたぐ COM の受け渡しの形と、それを機械で止める仕組み。
  - 0.101 で `Send`／`Sync` が付かなくなる型と COM の実装の要件への手当て（前の spec の分の確かめと、足りない分の追加）。
  - `windows` 0.62 の撤去（workspace の `Cargo.toml`・各 crate の `Cargo.toml`・`Cargo.lock`）。
  - `THIRD-PARTY-NOTICES.md`・`.kiro/steering/tech.md`・`.kiro/steering/structure.md` の更新、先進坑の記録と `REWRITE_TABLE.md` のうち公開版で変わった所の確かめ。
  - 実 GPU での新旧の画素の比べ。
- **Out of scope**:
  - `areka-emo-text` の `windows-text` の採用（`emo-text-windows-text`）。
  - `windows-reactor` の採用、座標を指定するメニューやツールチップ。
  - 描画・文字・窓・入力・配置・SHIORI の受け渡しの動きを変えること。
  - `windows-composition` への乗り換え（WinRT の側も `windows-bindgen` で作る）。
  - 上流のクレートのフォークや `[patch]`。
  - `windows-rs-boundary-prep` が済ませた下ごしらえの作り直し（0.101 で組めない分の追加だけを行う）。
  - crates.io への公開（v0.2.0 のリリースで行う）。
  - 共通の文書（`.kiro/steering/workflow.md`・スキル）の書き換え。
- **Adjacent expectations**:
  - 着地済みの `windows-rs-boundary-prep` から受け取る前提: 一族の外の crate の公開の口の束縛の型は 0、生の値から取っ手を作り直す本番の所は `wintf` 1（`ecs/window/window_handle.rs`）・`areka-shiori-host-ipc` 1・`areka-shiori-client` 1・`areka-shiori-host` 1・`areka-session` 1（申し送り）、取っ手の `.cast()` は 0、`#[implement]` は `areka-emo-text` の 3、COM を持つ自前の型で `Send`／`Sync` が要るもの 11 に明示の impl（`.kiro/specs/completed/windows-rs-boundary-prep/research.md` の節「着地の数え」）。
  - 同じウェーブ C37 の割り込み `seriko-legacy-pattern-format` とは、ウェーブの約束（`roadmap.md`「ウェーブ編成」の C37 の行）で触るファイルが重ならない。この spec は `areka-parsers`・`areka-seriko` のファイルも `Cargo.toml` も書き換えず、`Cargo.lock` に触るのは C37 でこの spec だけ（Requirement 10）。
  - `idle-talk-growth` は v0.2.0 から外れ（2026-12-08）、この spec の先に要るものではない。
  - 後に続く `emo-text-windows-text` と `windows-reactor` 待ちの spec は、この spec の境界の形（包む構造体・借りの受け口・取っ手の包み型）で繋ぐ。

## Requirements

### Requirement 1: `windows` 0.62 の撤去と完了の条件
**Objective:** As an areka の開発者, I want 全部の crate が `windows` クレートを使わず `windows-core` 0.101 と束縛の上に在ること, so that `windows-text` と `windows-reactor` を使える状態になる

#### Acceptance Criteria
1. The areka ワークスペース shall `crates/` の下のどの `Cargo.toml` にも `windows` クレートの依存を書かず、どの `.rs` にも `windows::` の道（`std::os::windows::` と自前の名前 `seat_windows::` ほかを除く）を書かない（完了の条件 A）。【仮定】先進坑の独立のワークスペース `crates/pilot/examples/pilot-windows-rs-next/`（本線の workspace の外・自分の `Cargo.lock` を持つ記録）は数えに入れず手を入れない（OPEN QUESTION 2）。
2. The areka ワークスペース shall 出荷する exe（areka 本体と `areka-shiori-host`）の通常の依存の木に `windows` クレートを含めない（完了の条件 B）。
3. The areka ワークスペース shall `Cargo.lock` に `windows` クレート 0.62 を含めない（完了の条件 C）。他のクレートが引く `windows-sys` 0.61・`windows-link` 0.2・`iana-time-zone` が引く `windows-core` 0.62 は残ってよい。
4. The areka ワークスペース shall Windows の API を呼ぶ全部の crate で、`windows-core` と共通の crate（`windows-numerics` ほか、束縛が名指すもの）を 0.101 の 1 つの系列にそろえる（同じ系列でないと crate の境界で型が合わない）。
5. The areka ワークスペース shall `windows` 0.62 と 0.101 を `main` で混ぜず、全部の crate の入れ替えを 1 本の PR で入れる。
6. The areka ワークスペース shall WinRT の型も束縛で作り、`windows-composition` へ乗り換えない。
7. The areka ワークスペース shall 上流のクレートをフォークせず、`[patch]` を使わない。
8. The areka ワークスペース shall 完了の条件 A・B・C を、着地のときに再現できる数え（手順とその結果）で示す。

### Requirement 2: 束縛の生成
**Objective:** As an areka の開発者, I want 束縛が指示書から道具で作られ、コミットした束縛と指示書が食い違わないこと, so that 使う名前を足すときの手順が 1 つに決まり、束縛が手で崩れない

#### Acceptance Criteria
1. The 束縛を作る道具 shall 公開しない crate であり、`windows-bindgen` のほかに依存を持たない。
2. The 束縛を作る道具 shall 束縛 1 つにつき指示書 1 枚を読み、指示書が名指す出力先（各 crate の `src/bindings.rs`）へ束縛を書く。
3. The areka ワークスペース shall 束縛をビルドの中（`build.rs`）で作らず、作った束縛を各 crate にコミットする。
4. The 束縛を作る道具 shall 全部の束縛を上流の既定の形（minimal）で作り、`--full` の形を使わない。
5. The 束縛を作る道具 shall 全部の束縛に `--dead-code` を付ける。
6. The 束縛を作る道具 shall 指示書の `--filter` に crate が使う名前だけを書き、メソッドを使うインターフェースは使うメソッドまで絞る。ただし `--implement` で名指すインターフェースとその基は、上流の制約（メソッドを絞った指定に当たると生成が止まる）により、メソッドを絞らない指定（`I::{}` か全体）で書く。
7. Where crate が自前で COM を実装する, the 束縛を作る道具 shall その crate の指示書に実装するインターフェースを `--implement` で名指す。
8. When 全体テストが回るとき, the 全体テスト shall 束縛を作る道具を回し、コミットした束縛との差が無いことを確かめ、差があれば赤にする。
9. When 開発者が指示書を直したとき, the 束縛を作る道具 shall 1 つのコマンドで全部の束縛を作り直す。
10. The areka ワークスペース shall 着地のとき、束縛の中の使っていない名前の警告を 0 件にする（指示書に使わない名前を残さない）。【仮定】警告を全体テストで赤にする仕組みは足さず、着地の数えで 0 件を示す（OPEN QUESTION 9）。

### Requirement 3: 束縛を crate の外へ出さない
**Objective:** As an areka の開発者, I want 束縛の型が crate の公開の口に出ないことが機械で保証されること, so that `--filter` を 1 行直しても公開の API が変わらず、手を抜いた受け渡しが入らない

#### Acceptance Criteria
1. The areka ワークスペース shall 束縛を各 crate の非公開の module に置き、公開の module として出さず、束縛の中の名前を公開の道で出し直さない。
2. The areka ワークスペース shall 公開の関数・型・定数・trait の署名と公開の欄に、束縛の型を出さない。共通の crate の型は出してよい。【仮定】`areka-session` ほかの公開の口に出る `windows_core::Result`／`Error` は共通の crate の型としてそのまま使う（OPEN QUESTION 7）。
3. If 非公開の module の型が公開の署名から届くようになったとき, then the areka ワークスペース shall コンパイルを失敗させる（workspace の全部の crate で `unnameable_types` を deny にする。rustc 1.100.1 で、非公開の module の `pub` の型を公開の関数が返すと `unnameable_types` の deny でコンパイルが止まり、返さなければ通ることを 2026-12-08 に確かめた）。
4. When 全体テストが回るとき, the 全体テスト shall 束縛を公開する module の宣言と、束縛の名前の公開の出し直しが 0 件であることを確かめ、1 件でもあれば赤にする。
5. The areka ワークスペース shall COM のインターフェースを型の無いポインタ（`*mut c_void` ほか）で crate の境界を越えて渡さない。

### Requirement 4: crate をまたぐ COM の受け渡し
**Objective:** As an areka の開発者, I want crate をまたいで COM を渡す形が 2 つだけに決まり、受け渡しに費用が無いこと, so that 束縛が crate ごとに別でも、今と同じ速さと確保の数で描ける

#### Acceptance Criteria
1. The areka ワークスペース shall crate をまたぐ COM の受け渡しを、包む構造体か借りの受け口のどちらかだけで行う。
2. The areka ワークスペース shall 長く持つ・共有する COM（デバイス・書式・レイアウトなど）を包む構造体で渡し、包む構造体は中のインターフェース 1 つだけを持ち、その中身と同じ表現（`#[repr(transparent)]`）にする。
3. The areka ワークスペース shall 包む構造体に参照の数の共有・遅延の生成・ヒープの箱（`Arc`・`OnceLock`・`Box` ほか）を足さない。
4. The areka ワークスペース shall 包む構造体から中のインターフェースを、受け手の束縛の型として借りて読み替える口（`as_interface`）だけで外へ出す。
5. The areka ワークスペース shall その場で借りて渡すだけの COM（描く間だけ借りるデバイスコンテキストなど）を借りの受け口で受け、受け手は自分の束縛の型へ借りたまま読み替える。
6. The areka ワークスペース shall 受け渡しの中で QueryInterface と AddRef を起こさず（`to_interface`・`.cast()` を受け渡しに使わない）、総称を動的な呼び出し（`dyn`）にしない。受け手が持ち続ける所だけが複製（AddRef）をする。
7. When crate をまたいで COM を渡したとき, the areka ワークスペース shall 渡す前と後で COM のオブジェクトの参照の数が変わらないことを、決定論の試験で確かめる。【仮定】確かめは実の COM のオブジェクト（D2D のデバイスなど）について、渡す前と後の参照の数を、そのオブジェクトの参照の数の返り値で読む（OPEN QUESTION 3）。
8. The areka ワークスペース shall 窓の取っ手を `wintf` の取っ手の包み型で渡し、Win32 の構造体（`RECT` ほか）を自前の型か値で渡し、受け渡しに確保を伴わせない。
9. The areka ワークスペース shall `areka-placement`・`areka-input`・`areka-session` の公開の口に COM を出さず（今の 0 を保ち）、値か自前の型で渡す。
10. The areka ワークスペース shall `wintf`・`areka-emo-text`・`areka-emo-present` の公開の口で束縛の型が署名に出ている所のすべてを、包む構造体・借りの受け口・取っ手の包み型・自前の型か値のどれで渡すかに 1 つずつ振り分け、一覧を記録に残す。【仮定】振り分けの規則（長く持つ・共有する物は包む構造体、その場で借りるだけの物は借りの受け口）は要件のここで決め、1 つずつの一覧は設計の段で作る。規模（14〜18 タスク）は一覧の後に見積もり直す（OPEN QUESTION 5）。
11. While 描画と待機の確保の数を固定した試験（`idle-alloc-churn` の檻）が在る, the areka ワークスペース shall 受け渡しと包む構造体で確保を足さず、それらの試験を緑に保つ。

### Requirement 5: `Send`／`Sync` と COM の実装
**Objective:** As an areka の開発者, I want 0.101 の束縛が `Send` を付けない型を持つ自前の型と、自前の COM の実装が 0.101 で組めること, so that スレッド安全でない物を通さずに、今と同じスレッドの使い方を保てる

#### Acceptance Criteria
1. The areka ワークスペース shall 0.101 の束縛の COM のインターフェースを欄に持ち、`Send` か `Sync` を要する所（ECS の Component・Resource・`static`・COM の実装の欄）で使う自前の型のすべてに、型ごとに明示の `unsafe impl Send`／`Sync` を付ける。
2. The areka ワークスペース shall 各 `unsafe impl` の直前の `// SAFETY:` に、その型をどのスレッドから作り・使い・捨てるかと、それで健全である理由を書く。
3. The areka ワークスペース shall 束縛の型そのものと、任意の型をまとめて包む汎用の包み型に `Send`／`Sync` を付けない。
4. When 0.101 の束縛で組んだとき, the areka ワークスペース shall `windows-rs-boundary-prep` が付けた 11 の型の明示の impl がそのまま通ることを確かめ、コンパイルで新しく見つかった型には 1・2 と同じ形で足し、足した型の一覧を記録に残す。
5. The areka-emo-text shall 自前の COM の実装（下線の記録・字の描き手・試験の字の記録）を 0.101 の COM の実装の要件（`'static + Send + Sync`）の下で組み、今と同じ下線・字の位置・描いた画素を作る。
6. The areka ワークスペース shall 明示の `unsafe impl` を付けたことで、Component・Resource・COM のオブジェクトを触るスレッドを今から変えない。

### Requirement 6: 取っ手の作り直しと `.cast()` を狭く保つ
**Objective:** As an areka の開発者, I want 違う束縛の取っ手がコンパイルエラーにならずにつながる所が決めた所だけにあること, so that 黙って型を取り違える所を狭く見張れる

#### Acceptance Criteria
1. The wintf shall 生の値から取っ手を作り直す本番のコードを、取っ手の型（`ecs/window/window_handle.rs`）と窓の手続き（`ecs/window_proc/`）の中だけに置く。
2. The areka ワークスペース shall 描画の一族の外の crate で、生の値から取っ手を作り直す本番のコードを crate ごとに 1 か所に保つ（`areka-session` の `ghost_session_scope_rect.rs` の申し送りの 1 か所を含む）。
3. The areka ワークスペース shall 違う束縛の取っ手を `.cast()` でつなぐ本番のコードを 0 件に保つ。
4. The areka ワークスペース shall 1〜3 が満たされていることを、着地のときに再現できる数えで示す（試験のコードは数えない）。

### Requirement 7: 0.101 のメタデータに無い名前
**Objective:** As an areka の開発者, I want 0.62 が独自に持っていて 0.101 のメタデータに無い名前を、同じ値と同じ動きで持ち続けること, so that 書き換えでスレッドの見分けや通信の設定が黙って変わらない

#### Acceptance Criteria
1. The areka ワークスペース shall 0.101 のメタデータに無い定数（`THREAD_SYNCHRONIZE`・`PROCESS_SYNCHRONIZE`・`WINHTTP_INTERNET_SCHEME_HTTP`・`WINHTTP_INTERNET_SCHEME_HTTPS`）を使う所で、0.62 と同じ値を使う。
2. When スレッド名簿が終わったスレッドを見分けるとき, the wintf shall 今と同じ権限（`THREAD_SYNCHRONIZE` を含む）で複製したスレッドの取っ手を待たずに調べ、今と同じ結果を返す。
3. The areka ワークスペース shall 0.62 が独自に付けていた旗の包み型（21・`research.md` 2.5 の数え。brief の 13 とは数え方が違う）と bindgen の作る実装の型（3）を使っていた所を、束縛の形（列挙は整数の別名と定数の組）で書き換え、旗の組み合わせの値を今と同じに保つ。【仮定】包み型は作り直さず、束縛の整数の別名と定数で書く。公開の口に旗が出る所だけ、自前の型で渡す（OPEN QUESTION 8）。
4. The areka ワークスペース shall 0.62 から 0.101 で名前・引数の形・定数の値が変わった所を、書き換えのときに確かめた一覧として記録に残す。

### Requirement 8: 動きを変えないことと試験
**Objective:** As an areka の利用者と開発者, I want 入れ替えの後も areka が今と同じに動き、今の試験がすべて緑であること, so that 移行で壊れた所が無いと示せる

#### Acceptance Criteria
1. When この spec の変更を入れたとき, the areka ワークスペース shall 全体テスト（i686 の helper・aarch64 の組み立て・`crates/pilot` の例・`wintf` の例・段 `dola non-windows check`・crates.io の公開前の確認を含む）をすべて緑に保つ。
2. The areka ワークスペース shall 描画・文字・窓・入力・配置・SHIORI の受け渡しの、利用者に見える動きを変えない。
3. When 実 GPU で入れ替えの前と後の描画を比べたとき, the areka ワークスペース shall 決めた場面の画素が前と後で一致することを示す。比べは f16・scRGB の入れ物を相手に取る。【仮定】場面は、ゴーストのサーフェス・横書きと縦書きのバルーンの文字（下線と色の絵文字を含む）・合成の重なりの代表を選び、同じ機械と同じ GPU の上で入れ替えの前（`main`）と後の画素がビットで一致することを基準にする（OPEN QUESTION 4）。
4. The areka ワークスペース shall ログの記録の文言を書き換えの都合で変えず、失敗をログ無しで捨てる道を新しく作らない。
5. The areka ワークスペース shall 試験を消したり無効にしたりして緑にしない。0.101 で書けなくなった試験は、同じことを確かめる形に書き換える。
6. The areka ワークスペース shall 触るファイルを 1 ファイル 1,000 行以下に保ち、書き換えで 1,000 行を超えるファイルは分ける。
7. The areka ワークスペース shall `wintf`・`dola`・`wintf-winmsg-executor` の版の番号を変えず、crates.io へ公開しない。公開する crate は、束縛を作る道具に頼らずに自分の包みだけで組める状態を保つ。
8. If 書き換えで字の幅の控えの測りの条件に関わる引数・欄（書式を作る関数の引数・向きの欄・測りが読む書式の設定）を足した, then the areka-emo-text shall 控えの鍵（`ProbeCond`）に同じ欄を足し、場所の間で控えの値を取り違えない（`dwrite-metrics-cache-cap` の申し送り）。

### Requirement 9: 文書と記録
**Objective:** As an areka の開発者, I want 依存の一覧・技術の文書・先進坑の記録が入れ替えの後の形と合っていること, so that 次の系列の上げや後の spec が正しい前提から始められる

#### Acceptance Criteria
1. The areka ワークスペース shall `THIRD-PARTY-NOTICES.md` を入れ替えの後の依存に合わせて作り直す。
2. The areka ワークスペース shall `.kiro/steering/tech.md` の Windows の API の依存の記述（版・crate ごとの束縛・束縛の作り方・境界の受け渡しの形・`windows_core::Result` の使い方）と、`.kiro/steering/structure.md` の crate の一覧（束縛を作る道具の crate を足す）と COM の持ち方の記述を、入れ替えの後の形に合わせる。
3. The areka ワークスペース shall 先進坑の記録（`crates/pilot/examples/pilot-windows-rs-next/README.md`）と `REWRITE_TABLE.md` のうち、公開版 0.101.0・minimal の形・`--filter` でメソッドまで絞る形・`--dead-code` で変わった所を確かめ、変わった所を記録に残す。【仮定】この spec は「判定」の欄を埋めない（判定は開発者が下す）。公開版で変わった所を節として足すだけにする（OPEN QUESTION 6）。
4. The areka ワークスペース shall Requirement 1.8・4.10・5.4・6.4・7.4 の数えと一覧を、手順と結果とともに 1 か所の記録に残す。

### Requirement 10: 同じウェーブの約束と触る範囲
**Objective:** As an areka の開発者, I want この spec が同じウェーブの割り込みと持ち場を分けたまま進むこと, so that 並走する `seriko-legacy-pattern-format` と取り込み直しや試験のやり直しが起きない

#### Acceptance Criteria
1. The areka ワークスペース shall `areka-parsers` と `areka-seriko` のファイルも `Cargo.toml` も書き換えない。
2. The areka ワークスペース shall 動きを変えない書き換えだけを行い、`seriko-legacy-pattern-format` が挙げたファイル（`areka-parsers` の `shell/{lexer,decode,model}.rs` と兄弟の試験、`areka-seriko` の `table_calls.rs`・`timeline.rs`）に触らない。
3. Where 網羅台帳 `assets.toml` や `doc/COMPAT_ARCHITECTURE.md` に記すことがある, the areka ワークスペース shall 網羅台帳は別の行、`doc/COMPAT_ARCHITECTURE.md` は §8 に行を足すだけにする。
4. The areka ワークスペース shall C37 で `Cargo.lock` に触る spec をこの spec だけにする。
5. If 書き換えが `areka-parsers` か `areka-seriko` に触らないと組めないと分かった, then the areka ワークスペース shall 触る前に作業を止め、相手のセッションと開発者に知らせる。

### Requirement 11: 開発の進め方
**Objective:** As an areka の開発者, I want 書き換えの量（462 の `.rs`・38 の `Cargo.toml`）を最大の速さで終えること, so that v0.2.0 のリリースを遅らせない

#### Acceptance Criteria
1. The windows-rs-migration の進行 shall 書き換えのタスクを crate の群ごとに触るファイルが重ならない形に刻み、依存の順の層（束縛を作る道具と指示書 → 葉の crate → `wintf` → 文字と描画 → 本体と残りの crate）のうち同じ層のタスクを並行のサブエージェントで回す。
2. The windows-rs-migration の進行 shall `wintf` の書き換え（255 ファイル）を module ごとにさらに分けて並行に回す。
3. The windows-rs-migration の進行 shall 並行に起こすサブエージェントの数を、トークンの増加を理由に減らさない。実装係・レビュー係のモデルの選び方は `tasks.md` の `_Dispatch:_` の段の既定のはしごに従う。
4. The windows-rs-migration の進行 shall Claude の高速モード（fast mode）を使わない。
5. The windows-rs-migration の進行 shall 並行の組み立てと試験を crate に絞って回し、並行の組み立てが互いの出力の置き場の取り合いで詰まらないようにする。
6. The windows-rs-migration の進行 shall 全体テストと実 GPU の画素の比べを排他テストの机で 1 回ずつ回し（並行にしない）、その走りの間は待たずに次の書き換えとレビューを並べる。
7. The windows-rs-migration の進行 shall この進め方の決まりをこの spec の要件・設計・タスクの中だけに置き、共通の文書（`workflow.md`・スキル）を直さない。

## 要件の討議へ持ち越す問い（OPEN QUESTIONS）
上の本文の【仮定】は、ここに並べた問いへの仮の答えである。要件の討議で決める。

1. **束縛を作る道具の crate の名前**。【仮定】`areka-bindgen`（`areka-impl-watch` と同じ「`areka-` ＋働き」の形・1 語の検索で道具の一揃いを引ける）。上流の手本は `crates/tools/bindings`。
2. **`crates/pilot` の扱い（完了の条件 A・C に効く）**。本線の workspace の一員の `crates/pilot`（`windows`・`windows-core` を直に引く・`windows::`／`windows_core::` を書く `.rs` は `pilot-windows-rs-next` を除いて 16・2026-12-08 の字面の数）と、本線の外の独立のワークスペース `pilot-windows-rs-next`（自分の `Cargo.lock` に `windows` 0.62.2 が載る・`windows_core` は 0.101 の git の rev を使う・`wintf` と `areka-emo-text` を path で借りる）。【仮定】`crates/pilot` は他の crate と同じく自分の束縛へ書き換え、例の試験を緑に保つ。`pilot-windows-rs-next` は凍った記録として手を入れず、完了の条件の数えに入れない（借りた本線の crate が変わって組めなくなってもよい）。代わりの案は、着地済みの先進坑の例を退役させて書き換えを減らすこと。
3. **受け渡しで参照の数が変わらないことの確かめ方**。【仮定】実の COM のオブジェクトについて、渡す前と後の参照の数を `AddRef`／`Release` の返り値で読む決定論の試験を、包む構造体と借りの受け口のそれぞれに 1 つ置く。
4. **実 GPU の画素の比べの場面と一致の基準**。【仮定】ゴーストのサーフェス・横書きと縦書きのバルーンの文字（下線・色の絵文字を含む）・合成の重なりの代表で、同じ機械と GPU の上の入れ替えの前（`main`）と後の画素がビットで一致すること。排他テストの机で 1 回。
5. **`wintf` ほかの公開の口の振り分け（brief の議題 8）**。【仮定】振り分けの規則は要件（Requirement 4.2・4.5・4.8）で決め、1 つずつの一覧（12-01 の字面の数で `wintf` の COM 61・COM でない型 98、`areka-emo-text`・`areka-emo-present` の口）は設計の段で作る。タスクの数（14〜18）は一覧の後に見積もり直す。
6. **先進坑の記録の「判定」の欄（brief の議題 7）**。【仮定】この spec は欄を埋めず、公開版 0.101.0・minimal の形・`--filter` のメソッドの絞り・`--dead-code` で変わった所を記録に節として足すだけにする。開発者が判定を下すなら討議で受けて記録に写す。
7. **`windows_core::Result`／`Error` を公開の口に出すこと**。brief の「棚卸㊼の分割」は「共有の束縛の crate へ入れ替える」と書くが、共有の束縛は採らない決まりと合わない（brief の再測定の節が指摘）。【仮定】共通の crate の型として `areka-session` ほかの公開の口でそのまま使う。
8. **0.62 が独自に付けていた旗の包み型（21）の行き先**。【仮定】包み型を自前で作り直さず、束縛の整数の別名と定数で書く。公開の口に旗が出る所だけ自前の型で渡す。
9. **束縛の使っていない名前の警告の扱い**。【仮定】着地のときに 0 件にする（指示書に使わない名前を残さない）が、全体テストで警告を赤にする仕組みは足さない。赤にするなら、束縛だけを対象にする形を設計で決める。
