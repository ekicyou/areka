# Requirements Document

## Project Description (Input)
areka の開発者は、Windows の API の呼び方を `windows` クレート 0.62 から `windows-core` 0.101 と `windows-bindgen` の束縛へ一気に入れ替える（`windows-rs-migration`）。入れ替えの中には、版を変えなくてもできて、しかもコンパイルエラーにならずに壊れうる仕事が混ざっている。描画の一族の外の crate が公開の口に `windows` の型を出している（0.101 では束縛が crate ごとに別の型を作るので境界で型が合わない）。0.62 が D2D・DirectWrite・D3D11 の型に付けていた `Send` を 0.101 の束縛は付けない。0.101 の COM の実装は `'static + Send + Sync` が必須で、`Rc`・`RefCell` を持つ受け手は組めない。`HWND` の `.cast()` は違う束縛の取っ手でも通ってしまう。出荷する exe に `human-panic` → `sysinfo` → `windows` 0.62 の道が残る。これらを入れ替えの PR に混ぜると PR が大きくなり、壊れた所を見つけにくい。

この spec は `windows` 0.62 のまま、公開の口から `windows` の型を外し、自前の Component と Resource の `Send`／`Sync` を不変条件つきの明示の `unsafe impl` にし、COM の受け手を `'static + Send + Sync` にし、`HWND` を作り直す所を決めた所に集め、`human-panic` を外す。動きは変えず、今の試験はすべて緑のまま着地する。詳細は `brief.md`（特に「2026-12-06 棚卸㊿の再測定」の節）。

## Introduction
この spec は windows-rs の移行の 2 本の直列の 1 本目（① この spec → ② `windows-rs-migration`）で、② の入れ替えの PR を「版と束縛を替えるだけ」に近づけるための下ごしらえである。利用者に見える動き（描画・文字・窓・SHIORI の受け渡し）は変えない。利用者に見える変化は、areka が落ちたときの知らせの残り方だけである。

この文書で使う語:
- **描画の一族**: `wintf`・`areka-emo-text`・`areka-emo-present`・`areka-runtime`・areka 本体（`crates/areka`）。② で 1 つの共有の束縛を持つ crate の集まり（`windows-rs-migration` の brief の【決まり】「束縛の境界」の 1）。
- **一族の外の crate**: 描画の一族に入らない workspace の crate（`areka-shiori-host-ipc`・`wintf-winmsg-executor`・`areka-shiori-client`・`areka-shiori-host`・`dola`・`areka-update`・`areka-placement`・`areka-input` ほか）。② でそれぞれ自分だけの束縛を持つ。
- **windows の束縛の型**: ② で束縛が crate ごとに別々に作ることになる型。Win32 の構造体・取っ手（`HWND`・`HINSTANCE` ほか）・メッセージの引数の型（`WPARAM`・`LPARAM`・`MSG` ほか）・旗の型（`SEND_MESSAGE_TIMEOUT_FLAGS` ほか）・COM のインターフェース。`windows::core` に在る `Result`・`Error`・`HRESULT`・`GUID` などは 0.101 では crate の間で共有の `windows-core` の型なので含めない。
- **取っ手**: 窓の取っ手（`HWND`）。
- **COM の受け手**: areka が自分で実装して DirectWrite へ渡す COM のオブジェクト（下線の記録 `UnderlineRecorder`・字の描き手 `ArtRenderer`・試験の字の記録 `GlyphRecorder`）。

## Boundary Context
- **In scope**:
  - `areka-shiori-host-ipc` と `wintf-winmsg-executor` の公開の口から windows の束縛の型を外すことと、その使い手（本番・試験・例）の書き換え。
  - ほかの一族の外の crate の公開の口の数え直しと、見つかった分の書き換え。
  - 自前の Component と Resource のうち、② で `Send` でなくなる型を持つものの全数の数えと、不変条件つきの明示の `unsafe impl Send`／`Sync`。
  - `areka-emo-text` の COM の受け手 3 つを `'static + Send + Sync` を満たす形にすること。
  - `HWND` を生の値から作り直す所を決めた所に集めること。
  - `human-panic` の代わりの知らせと、`human-panic` の撤去（`crates/areka/Cargo.toml`・`crates/wintf/Cargo.toml`・workspace の `Cargo.toml`・`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・`.kiro/steering/tech.md`）。
- **Out of scope**:
  - `windows` の版を変えること・共有の束縛の crate・`windows-bindgen` の生成（② `windows-rs-migration`）。
  - 描画の一族の中の crate の公開の口の型を替えること（② で一族の共有の束縛へまとめて入れ替える）。
  - SHIORI の COM（着地済みの `shiori4-com-retire` で消えた）。
  - 描画・文字・窓・SHIORI の受け渡しの動きを変えること。
  - 上流のクレートのフォークや `[patch]`。
- **Adjacent expectations**:
  - ② `windows-rs-migration` はこの spec の着地を待ち、この spec が付けた `Send`／`Sync` と COM の受け手の形が 0.101 で組めるかを入れ替えのコンパイルで確かめる。数え漏れが見つかったときは ② で足す（`windows-rs-migration` の brief「この spec に残るもの」）。
  - 同じウェーブ C35 の `ghost-call`・`mcp-ssp-catch-up`・`idle-memory-growth` とは、ウェーブの約束 ⑶ により触るファイルが重ならない。この spec は `areka-session`・`areka-kanade`・`areka-mcp`・`tools/perf`・本体の `menu/` に触らず、本体の `main.rs` は `human_panic::setup_panic!()` の 1 行の置き換えと、知らせの受け手の `mod` の宣言 1 行だけを触る（C35 でほかに `main.rs` を触る spec は無い）。
  - `Cargo.lock` に触るのは C35 ではこの spec だけ（ウェーブの約束 ⑸）。

## Requirements

### Requirement 1: `areka-shiori-host-ipc` の公開の口
**Objective:** As an areka の開発者, I want SHIORI の helper との受け渡しの口が windows の束縛の型を出さないこと, so that ② で client と helper と ipc がそれぞれ自分の束縛を持っても境界で型が合う

#### Acceptance Criteria
1. The areka-shiori-host-ipc shall 公開の関数・型・定数の引数と戻り値と公開の欄に、windows の束縛の型を出さない。
2. The areka-shiori-host-ipc shall 窓の取っ手を生のポインタ（`*mut c_void`）で受け渡す（`wintf` の取っ手の型は、i686 の helper も使う ipc からは使えない）。
3. The areka-shiori-host-ipc shall 窓のメッセージの引数（`WM_COPYDATA` の `lparam`）と送りの旗を、整数で受けるか公開の口から外す。
4. The areka-shiori-host-ipc shall 取っ手を運ぶ 4 バイトの札（下 32 ビットの little-endian）のバイト列を今と同じに保つ。
5. When 使い手（`areka-shiori-client`・`areka-shiori-host`・`areka-kanade` の試験）が新しい口で送り・受けをしたとき, the areka-shiori-host-ipc shall 届く中身・応答の待ち・期限切れ・相手の窓が無いときの失敗を今と同じ結果で返す。
6. Where 公開の口が呼び手の渡した生の取っ手や引数を読む `unsafe` の関数である, the areka-shiori-host-ipc shall 呼び手が守る前提を doc の `# Safety` に書く。
7. The areka-shiori-host-ipc shall 公開の関数の名前と引数の並びを今と同じに保ち、取っ手の型の名を書かない使い手（`areka-kanade` の試験 `idle_pump_test.rs` ほか）を手を入れずに組めるようにする。

### Requirement 2: `wintf-winmsg-executor` の公開の口
**Objective:** As an areka の開発者, I want メッセージループと窓の口が windows の束縛の型を出さないこと, so that ② で executor が自分だけの束縛を持っても `areka-actor`・`wintf`・SHIORI の側の使い手と型が合う

#### Acceptance Criteria
1. The wintf-winmsg-executor shall 公開の関数・型・定数の引数と戻り値と公開の欄（メッセージループの振り分けの受け手に渡すメッセージ・インスタンスの取っ手・窓のメッセージの中身・窓の取っ手・窓の手続きの閉包が返す戻り値・窓の拡張の様式の引数を含む）に、windows の束縛の型を出さない。
2. The wintf-winmsg-executor shall 今の使い手が読んでいるメッセージの値を、windows の束縛の型を使わずに今と同じ値で渡す。窓の取っ手とインスタンスの取っ手は生のポインタ（`*mut c_void`）、メッセージの番号・`wparam`・`lparam`・窓の手続きの戻り値・窓の拡張の様式は整数で渡す。
3. When 使い手が新しい口でメッセージループ・振り分け・終了の頼み・UI スレッドの非同期の実行を使ったとき, the wintf-winmsg-executor shall 今と同じ順と結果で動く。
4. The wintf-winmsg-executor shall 版の番号を変えず、crates.io へ公開しない（版は workspace で 1 つで、公開は ② の後の v0.2.0 のリリースで行う）。
5. The areka ワークスペース shall `wintf-winmsg-executor` のすべての使い手（`areka-actor`・`wintf`・`areka-emo-text`・`areka-shiori-client`・`areka-shiori-host`・`pilot` の例・executor 自身の例）を新しい口で組めるようにする。

### Requirement 3: ほかの一族の外の crate の公開の口
**Objective:** As an areka の開発者, I want 一族の外のすべての crate について公開の口に出ている windows の束縛の型を数え直すこと, so that ② の入れ替えで境界の型の食い違いが新しく見つからない

#### Acceptance Criteria
1. The areka ワークスペース shall 一族の外のすべての crate について、公開の口に出ている windows の束縛の型の一覧を、再現できる数え方とともに記録に残す。0 件の crate は 0 件と明記する。
2. When 数え直しで `areka-shiori-host-ipc`・`wintf-winmsg-executor` のほかに windows の束縛の型を公開の口に出す crate が見つかったとき, the areka ワークスペース shall その口を Requirement 1 と同じ形（windows の束縛の型でない自前の型か整数か生のポインタ）に替える。
3. If 見つかった crate がウェーブの約束で触らない crate（`areka-session`・`areka-kanade`・`areka-mcp`）である, then the areka ワークスペース shall その口を替えずに一覧へ載せ、② へ申し送る。
4. The areka ワークスペース shall この spec の着地のとき、一族の外の crate が公開の口に出す windows の束縛の型を、3 の申し送りのほかは 0 件にする。

### Requirement 4: 自前の Component と Resource の `Send`／`Sync`
**Objective:** As an areka の開発者, I want ② で `Send` でなくなる型を持つ自前の Component と Resource に、不変条件を書いた明示の `Send`／`Sync` が付いていること, so that ② の入れ替えで自動の `Send` が消えても、スレッド安全でない物を通さずに組める

#### Acceptance Criteria
1. The areka ワークスペース shall Win32 の COM のインターフェース（D2D・DirectWrite・D3D11・WIC ほか、② の束縛が `Send` を付けない型）を欄に持つ自前の型のうち、`Send` か `Sync` を要する所（ECS の Component・Resource とその欄の自前の型・`static` に置く値・COM の受け手が持つ自前の型）で使われるものを全部数え、一覧を再現できる数え方（字面の数え方の手順）とともに記録に残す。字面の数え方で拾えない型（マクロ・ジェネリクス・閉包を通るもの）は ② の入れ替えのコンパイルで見つけて ② で足す。
2. The areka ワークスペース shall 一覧のすべての型に、明示の `unsafe impl Send`／`Sync` を型ごとに付ける。
3. The areka ワークスペース shall 各 `unsafe impl` の直前の `// SAFETY:` に、その型をどのスレッドから触るか（作る・使う・捨てるスレッド）と、それで健全である理由を書く。
4. The areka ワークスペース shall windows の束縛の型そのものと、任意の型をまとめて包む汎用の包み型に `Send`／`Sync` を付けない。
5. The areka ワークスペース shall 今ある明示の `unsafe impl Send`／`Sync`（本番と試験のもの。`areka-session` の試験専用の 1 つと、`pilot` の先進坑の記録の中のものを除く）のすべてが、3 と同じ中身の `// SAFETY:` を持つ状態にする。
6. If 数えた型が `areka-session`・`areka-kanade`・`areka-mcp` の中にある, then the areka ワークスペース shall 手を入れずに一覧へ載せ、② へ申し送る。
7. The areka ワークスペース shall 明示の `unsafe impl` を付けたことで、Component と Resource を触るスレッドを今から変えない。

### Requirement 5: COM の受け手
**Objective:** As an areka の開発者, I want DirectWrite へ渡す自前の COM の受け手が `'static + Send + Sync` を満たすこと, so that ② の束縛の COM の実装の要件で組めなくならない

#### Acceptance Criteria
1. The areka-emo-text shall 下線の記録・字の描き手・試験の字の記録の 3 つの COM の受け手を、`'static` かつ `Send` かつ `Sync` を満たす形で組む。
2. When 受け手が 1 回の描画の中で DirectWrite から呼ばれたとき, the areka-emo-text shall 今と同じ下線・字の位置・描いた画素を作る。
3. If 受け手の中の状態を読み書きできない, then the areka-emo-text shall error の記録を残し、その描画の失敗を呼び手へ返す（黙って捨てない）。
4. The areka-emo-text shall 3 つのほかに、areka が実装する COM の受け手が残っていないことを数えて記録に残す。

### Requirement 6: 取っ手の作り直しの集約
**Objective:** As an areka の開発者, I want 生の値から取っ手を作り直す所が決めた所だけにあること, so that ② で違う束縛の取っ手が黙ってつながる所を狭く見張れる

#### Acceptance Criteria
1. The wintf shall 生の値から取っ手を作り直す本番のコードを、窓の手続き（`ecs/window_proc/`）と取っ手の型（`ecs/window/window_handle.rs`）の中だけに置き、ほかの本番のコードは取っ手の型を通して取っ手を得る。
2. The areka ワークスペース shall 一族の外の crate で、自前の取っ手の形から windows の束縛の取っ手へ戻す本番のコードを、crate ごとに 1 か所に集める。
3. The areka ワークスペース shall 違う型の取っ手を `.cast()` でつなぐ所を 0 件に保つ。
4. The areka ワークスペース shall 1〜3 が満たされていることを、着地のときに再現できる数えで示す。試験のコード（試験のファイル・本番のファイルの中の `#[cfg(test)]` の mod・試験用の DLL `areka-shiori-testdll`）は数えず、常設の見張りの試験は置かない。

### Requirement 7: `human-panic` の代わりの知らせと撤去
**Objective:** As an areka の利用者と開発者, I want areka が落ちたとき、落ちた場所と中身が今と同じかそれ以上に残ること, so that `human-panic` を外して出荷する exe から `windows` 0.62 への道を消しても、落ちた原因を追える

#### Acceptance Criteria
1. The areka 本体 and the wintf shall `human-panic` を依存に持たない（本番の依存・開発専用の依存とも）。
2. The areka ワークスペース shall `Cargo.lock` から `human-panic` と、それだけが引いていたクレート（`sysinfo` ほか）を除き、`THIRD-PARTY-NOTICES.md` と `.kiro/steering/tech.md` の記述をそれに合わせる。
3. When areka 本体のいずれかのスレッドで panic が起きたとき, the areka 本体 shall 落ちた場所（ファイルと行）・中身（panic の文）・スレッドの名前を、error の記録としてログの記録（`get_log` の error 種別と標準出力）へ書く。
4. When areka 本体で panic が起きたとき, the areka 本体 shall 3 と同じ中身を、OS の一時フォルダ（`%TEMP%`）に panic 1 つにつき 1 つのテキストのファイルとして残す。捕まえられる panic（`catch_unwind` の中）でも残す。
5. The areka 本体 shall 落ちたときにメッセージボックスや新しい窓を出さない。
6. While コンソールのある開発の走り（デバッグのビルド）である, the areka 本体 shall 今と同じ標準の panic の文を標準エラーへ出す。
7. If 3・4 の知らせを書く途中で失敗した, then the areka 本体 shall 二重の panic を起こさず、書けた分の知らせを残したまま今と同じ終わり方を続ける。
8. The areka 本体 shall panic の後の終わり方（巻き戻し・終了コード）を今から変えない。
9. Where wintf の例（`clip_demo`・`graphics_reinit_test`・`postmessage_click_demo`・`tooltip_demo`・`typewriter_demo`・`visual_tree_demo`・`taffy_flex_demo`）である, the wintf shall `human-panic` の呼び出しの行を除くだけにし（代わりの受け手は置かない）、例が組めて走る状態を保つ。
10. The areka 本体 shall 3・4 の知らせが書かれることを、決定論の試験で確かめられる形にする。

### Requirement 8: 動きを変えないことと、触る範囲
**Objective:** As an areka の開発者, I want この spec が `windows` 0.62 のまま動きを変えずに着地すること, so that ② の入れ替えの PR で壊れた所を、この spec の変更と切り分けて見つけられる

#### Acceptance Criteria
1. The areka ワークスペース shall `windows` の依存を 0.62 のまま保ち、`windows-core` 0.101・`windows-bindgen` の束縛を足さない。
2. The areka ワークスペース shall 依存のクレートを足さない（`human-panic` とその下のクレートを除くことだけを依存の変更とする）。
3. When この spec の変更を入れたとき, the areka ワークスペース shall 今の試験（i686 と aarch64 の helper・`pilot` の例・wintf の例の組み立てを含む全体の試験）をすべて緑に保つ。
4. The areka ワークスペース shall 描画・文字・窓・SHIORI の受け渡しの利用者に見える動きを変えない。
5. The areka ワークスペース shall `areka-session`・`areka-kanade`・`areka-mcp`・`tools/perf`・本体の `menu/` に触らず、本体の `main.rs` は `human_panic::setup_panic!()` の 1 行の置き換えと、知らせの受け手を置く新しいファイルの `mod` の宣言 1 行のほかを変えない。
6. The areka ワークスペース shall 触るファイルを 1 ファイル 1,000 行以下に保ち、`crates/wintf/src/ecs/window/command.rs`（945 行）と `crates/areka-emo-text/src/draw_line_store_tests.rs`（943 行）の行数を今より増やさない。
7. The areka ワークスペース shall 上流のクレートをフォークせず、`[patch]` を使わない。
8. The areka ワークスペース shall 失敗をログ無しで捨てる道を新しく作らない。
