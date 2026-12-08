# Brief: windows-rs-migration

> 起票: 2026-12-01（`/kiro-discovery`）。windows-rs の移行の本体。区分 A。版は v0.2.0。決まったことの出どころは `roadmap.md` の「windows-rs の移行」の節、土台の実測は先進坑 `completed/pilot-windows-rs-next` の一次記録 `crates/pilot/examples/pilot-windows-rs-next/README.md`。
>
> 印の意味: **【決まり】**＝開発者が決めた。**【推す】**＝案で、要件の討議で決める。

## Problem
areka は Windows の API をアンブレラの `windows` クレート 0.62 で呼んでいる。上流は 0.101（2026-11-30 に crates.io へ公開）で、アンブレラを避けて `windows-core` と `windows-bindgen` の束縛を使う形へ移った。`windows-text`（縦書き）も `windows-reactor` も `windows-core` 0.101 の上に在るので、0.62 のままではどちらも使えない。

アンブレラをやめると、「どのクレートから見ても `ID2D1Device` は同じ Rust の型」という約束が無くなる。束縛はクレートごとに別の型を作るので、クレートの境界で何を渡すかを areka が決める必要がある。

## Current State
2026-12-01 の調べ（main `5335ed23`・上流はタグ `101`＝`ac9f713f`）。着手のときに測り直すこと。

### 公開版 0.101.0 で先進坑を組み直した結果
先進坑の写しの依存を `=0.101.0` に替えて組んだ（写しは消した）。

- 通ったもの: 共有の束縛（墨の画素 858）・束縛の形（722・どちらも先進坑の記録と同じ）・WinRT の合成の撮りの試験・COM の実装（SHIORI の応答と `IDWriteTextRenderer1`）・`windows-text` の縦書きの試験 15 本のうち 14 本。i686 と aarch64 は `q1-winmsg`・`q3-default`・`q6-com` の `cargo check` まで。
- 通らなかった 1 本は、借りている今の側（`areka-emo-text`・`wintf`）の描画の道が 11-17 の後に変わり、先進坑の呼び方では描画面が合成されないため。**新旧の画素の比べは公開版では取り直していない。**
- 先進坑の記録に無い、公開版で要る直し:
  1. `.flat()` と `.minimal()` が無くなり、既定が flat かつ minimal。先進坑の「既定の形」は `.full()`、名前空間つきは `.modules()`。
  2. COM の実装に `'static + Send + Sync` が必須。`RefCell`・`Rc` を持つ受け手は組めない。本線で当たる物＝`crates/areka-emo-text/src/viewbox_draw_underline.rs` の `UnderlineRecorder`（`Rc<Cell<bool>>`）と試験の `draw_line_store_tests.rs` の `GlyphRecorder`（`RefCell`）。SHIORI の側は `shiori4-com-retire` で消える見込み。
  3. 短い名前 `ICompositionTarget` が 2 つに当たる。`Windows.UI.Composition.ICompositionTarget` と書く。
  4. 合成の束縛に `windows-future` の依存が要る。
  5. `.sys()` が `PCSTR` を出すので、手書きの別名は要らない。

### アンブレラを外せるか
- 本線が使う名前 820 個（字面で拾った・`crates/pilot` を除く）のうち 800 個が 0.101 のメタデータに在る。残り 20 個は、0.62 が独自に付けたフラグの包み型 13・bindgen が作る `_Impl` 3・定数 4（`PROCESS_SYNCHRONIZE`・`THREAD_SYNCHRONIZE`・`WINHTTP_INTERNET_SCHEME_HTTP`・同 `_HTTPS`）。名前だけの照合で、引数の形と定数の値は見ていない。
- 出荷する exe には `areka` → `human-panic` 2.0.8 → `sysinfo` 0.38 → `windows` 0.62 の道が残る。`sysinfo` は最新の 0.40.5 と master も `windows` を `>=0.62, <0.63` に縛る。`human-panic` は 2.0.8 が最新。本体の使い手は `crates/areka/src/main.rs:86` の 1 行、ほかは wintf の例 7 本。
- `crates/pilot`（ワークスペースの一員）も `windows` と `windows-core` を直に引く。
- 残ってよいもの: `windows-sys` 0.61（tokio・bevy ほか）・`windows-link` 0.2。`iana-time-zone` の `windows-core` 0.62 は `Cargo.lock` に載るだけで、x64 の通常の木には入らない。

### 境界を越える型
字面で数えた、公開の口の署名に現れる数（型を追った数ではない）。

- COM: `wintf` 61（受け手は主に `areka-emo-text` 30 ファイル・`areka-emo-present` 9 ファイル）・`areka-emo-text` 10・`shiori-abi` 4（自前の型）。`areka-placement`・`areka-input`・`areka-session`・`areka-update` ほかは 0。
- COM でない型: `wintf` 98（`HWND` 41・`Matrix3x2` 12・`RECT` 11 ほか）・`areka-shiori-host-ipc` 9・`wintf-winmsg-executor` 8。
- 別々の束縛を持つ 2 クレートを組んで試した結果（実 GPU・画面の外）: `as_interface()` は安全で、QueryInterface も AddRef も無く、IID が違えばコンパイルエラー。`.clone()` で所有に移せ、作った束縛と別の束縛で呼べる。そのまま渡すと型エラー。検査は IID だけで、vtable の並びは見ない。両側が同じ版の `windows-core` であることが条件（0.62 と 0.101 の間は型エラー）。
- `as_interface` が効かないもの: `HWND`（束縛ごとに別の `*mut HWND__`。`.cast()` は違う取っ手でも通る）・構造体（`D2D_RECT_F` ほか）・COM を埋めた構造体（`DWRITE_GLYPH_RUN` の `fontFace`）。`Matrix3x2`・`HRESULT`・`Error` は共通クレートの型なので無傷。
- **`Send`／`Sync`**: 0.62 は D2D・DirectWrite・D3D11 の型に `Send` を付けていた（調べた 9 型すべて）。0.101 の束縛は付けない（`ID2D1Device` で断られるのを確かめ、試した束縛で付いていたのは WinRT の型）。自動の `Send` に頼る Component は組めなくなる。少なくとも `crates/wintf/src/ecs/widget/text/typewriter/mod.rs` の、`IDWriteTextLayout` を持つ Component が該当する見込み。全数は未調査。
- `wintf`・`wintf-winmsg-executor`・`dola` は `publish = true`。crates.io で `wintf` に依存するのは `areka`（名前の確保だけ）の 1 つ。

## Desired Outcome
- areka の API 呼び出しが `windows-core` 0.101 と `windows-bindgen` の束縛に移り、動きは変わらない（今の試験がすべて緑）。
- クレートの境界で何を渡すかが決まり、型に現れている。
- `windows-text` と `windows-reactor` を使える状態になる。

## Approach

### 束縛の境界 【決まり】
1. **crate ごとに非公開の束縛を持つ**。描画の一族（`wintf`・`areka-emo-text`・`areka-emo-present`・描画の型に触る `areka-runtime`・本体の少数の箇所）も、それ以外（`dola`・`wintf-winmsg-executor`・`areka-shiori-*`・`areka-update` ほか）も同じ。束縛の module は非公開（`mod bindings;`）で、公開の口の署名に束縛の型を出さない。上流の `windows-canvas`・`windows-text` と同じ作法。
2. **crate をまたいで COM を渡す形は 2 つだけ**。
   - **長く持つ物・共有する物は、COM のインターフェースを包む自前の構造体**（デバイス・書式・レイアウトなど）。`Send`／`Sync` の不変条件はこの構造体に 1 つずつ書く。外への出口は `as_interface<T: Interface>(&self) -> &T`。
   - **その場で借りて渡すだけの物は、`T: Interface` の総称で受ける**（描く間だけ借りるデバイスコンテキストなど）。受け手は `as_interface::<自分の束縛の型>()` で読み替える。上流の `windows-canvas` の `from_borrowed_context<T: Interface>(context: &T)` と同じ形。IID が違えばコンパイルエラーになる。
3. **crate をまたぐ受け渡しのコストは 0**。
   - 渡すのは借用（`&T`）で、読み替えは `as_interface`（QueryInterface も AddRef も無い・先進坑の実測）。`to_interface`／`.cast()`（QueryInterface）を受け渡しに使わない。
   - 包む構造体は `#[repr(transparent)]` で中のインターフェース 1 つだけを持つ。`Arc`・`OnceLock`・`Box` を足さない（上流の `TextFormat` は `Arc<Inner>` と遅延の生成を持つが、areka はその形を取らない）。
   - 総称は単相化のまま使い、`dyn` にしない。
   - 受け手が持ち続けるときの `.clone()`（AddRef）は持つことの費用で、受け渡しの費用ではない。持ち続けない所では `.clone()` しない。
   - `HWND` は `#[repr(transparent)]` の包み型（`wintf` の `WindowHandle`）で渡す。`RECT` のような構造体は自前の `#[repr(C)]` の型か値で渡し、割り当てを伴わない。`Matrix3x2` は共通の crate（`windows-numerics`）の型なのでそのまま。
   - 受け渡しで参照の数が変わらないこと（QueryInterface・AddRef が起きないこと）を試験で固定する（確かめ方は要件で決める・例: `AddRef`／`Release` の戻りで参照の数を見る）。
4. **手を抜いた形は機械で止める**。
   - 全部の束縛に `--dead-code` を付ける（メソッドが `pub(crate)` で出るので、束縛の型が他の crate へ漏れても、受け取った側はメソッドを呼べない）。
   - `pub mod bindings`・`pub use …bindings` が無いことを全体テストで確かめる。
   - workspace の lint で `unnameable_types` を deny にし、非公開の module の型が公開の署名に出たら組めなくする（今の Rust で効くかは要件の段で組んで確かめる）。
   - COM を `*mut c_void` で渡さない。
5. **境界に COM を足さない**。`areka-placement`・`areka-input`・`areka-session` の 0 を保ち、値か自前の型で渡す。`windows-text` と reactor も、この境界の形で繋ぐ（reactor は `IUnknown` と生の `HWND` の口）。

採らなかったもの: 全クレートで 1 つの束縛（アンブレラの自作になり、フィルターの 1 行で全部が組み直しになる）・描画の一族で 1 つの共有の束縛（束縛を `pub` で出すので、素の API の入口が `wintf` と一緒に crates.io の公開 API になり、`--filter` を 1 行直すたびに公開 API が変わる。`--dead-code` も効かない）。

### 要件で縛ること 【決まりから出ること】
コンパイルエラーにならずに壊れるのは次の 2 つなので、要件に入れる。

- `HWND` の `.cast()`: 使う場所を決めて狭くする。
- `unsafe impl Send`／`Sync`: 自前の Component に 1 つずつ不変条件を書いて付ける。**束縛の型にまとめて付けない**（D2D のコンテキストのような、スレッド安全でない物まで通る）。

### ほかの決まり 【決まり】
- 行き先は「`windows` クレートを使わない」。WinRT の側も `windows-bindgen` で作り、`windows-composition` へは乗り換えない。
- 0.62 と 0.101 を本線で混ぜて段階で移すことはしない。全部のクレートを一気に入れ替える。
- `windows-text` の採用は `emo-text-windows-text`（移行の後）。

### 束縛の作り方 【決まり】
上流の `windows-rs` が自分の crate（`windows-canvas`・`windows-text`・`windows-window` ほか）の束縛を作る作法に合わせる。手本は `https://github.com/microsoft/windows-rs/tree/master/crates/tools/bindings`（読んだのは master `446e9e3f6f`・2026-12-07）。

- **作る道具は公開しない crate 1 つ**（名前は要件で決める・仮に「束縛を作る道具」）。依存は `windows-bindgen` だけ。`main.rs` は、束縛 1 つごとに `windows_bindgen::bindgen(["--etc", "<指示書>.txt"])` を 1 行並べる。
- **束縛ごとに指示書の `.txt` を 1 枚**置く。中身は `--out <crate>/src/bindings.rs`（出力先）・`--implement`（自前で実装する COM。例: `IDWriteTextRenderer1`）・`--filter`（使う名前だけ。メソッドまで絞れる＝`ID2D1RenderTarget::{BeginDraw, EndDraw}`・メソッドの要らない型は `IDWriteTextFormat1::{}`）。
- **作った `bindings.rs` は各 crate にコミットする**。`build.rs` では作らない。読み込みは `lib.rs` の `#[expect(non_snake_case, non_upper_case_globals, non_camel_case_types, …)] mod bindings;`。
- **指示書を直したら道具を手で回して作り直す**（`cargo run -p <道具>`）。コミットした束縛が指示書と食い違っていないかは、道具を回して `git diff --exit-code` が空であることで確かめる（上流は CI でこれを回す。areka は全体テストに入れる）。
- **形は既定の minimal**。`.full()`（`--full`）は使わない。列挙は `pub type D2D1_ALPHA_MODE = i32;` と定数の組、`FLOAT`・`BYTE` のような C の型の名前も出る（0.62 の包み型とは違う・先進坑の `REWRITE_TABLE.md` の「列挙の定数」の節で実測済み）。
- **全部の束縛に `--dead-code` を付ける**。生成物は既定で全部 `pub` だが、`--dead-code` を付けるとメソッドなどが `pub(crate)` になり、使っていない名前をコンパイラが警告する（`windows-bindgen` の `item_vis`）。インターフェースの型そのものは `pub` のまま出るので、公開の署名に出さない縛りは「束縛の境界」の 4 で持つ。
- 同じインターフェースを使う crate は、それぞれの指示書に同じ名前を書く（上流の `windows-canvas` の指示書が `IDWriteTextFormat1::{}` を持つのと同じ）。

### 進め方 【決まり】
- **開発の速さを最大にする。サブエージェントをなるべく並行に起こす。並行に起こす数でトークンが増えるのは構わない**。実装係・レビュー係のモデルの選び方（`tasks.md` の `_Dispatch:_` の段・安い方から上げるはしご）は既定のまま。この spec の中だけの決まりなので、要件・設計・タスクに書き、共通の文書（`workflow.md`・スキル）は直さない。
- 工夫（要件・設計で詰める）:
  - タスクは crate の群ごとに、触るファイルが重ならない形に刻み、同じ層のタスクは並行に回す。層は依存の順＝束縛を作る道具と指示書 → 葉の crate（`wintf-winmsg-executor`・`dola` ほか）→ `wintf` → 文字と描画（`areka-emo-*`）→ 本体と残りの crate。`wintf` は書き換えるファイルが多い（253）ので、module ごとにさらに分けて並行にする。
  - 書き換えの主は先進坑の `REWRITE_TABLE.md` の対応表どおりの作業なので、表を渡して並行の実装係に配る。
  - 速さは並行で出す。Claude の高速モード（fast mode）は使わない。
  - 組んで確かめる `cargo check`・`cargo test` は `-p` で crate に絞る。並行の組み立てが `target` の取り合いで詰まらない置き方（`CARGO_TARGET_DIR` の分け方など）を設計で決める。
  - 全体テストと実 GPU の画素の比べは、今までどおり排他テストの机で 1 回ずつ（並行にしない）。その走りの間は待たずに、次の書き換えとレビューを並べる。

## Scope
- **In**: 束縛を作る道具の crate と各 crate の指示書・束縛・COM を包む構造体と `T: Interface` の受け口・全クレートの書き換え（本番と試験）・`windows` 0.62 の依存の撤去・`Send`／`Sync` の手当て・`THIRD-PARTY-NOTICES.md` と `tech.md` の更新・先進坑の記録と `REWRITE_TABLE.md` のうち公開版で変わった所の確かめ。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- 束縛を作る道具と、crate の境界で COM を渡す形（包む構造体・`T: Interface`・最初に決める）。
- `wintf-winmsg-executor`・`dola`。
- `wintf`（書き換えの半分強）。
- 文字と描画（`areka-emo-text`・`areka-emo-present`・`areka-emo-atlas`）。
- SHIORI の helper の側（i686 を含む）。
- 残りのクレートと試験の道具。
- `windows` 0.62 を外す締め。

## Out of Boundary
- `areka-emo-text` の `windows-text` の採用（`emo-text-windows-text`）。
- `windows-reactor` の採用、座標を指定するメニューやツールチップ。
- 描画・文字・窓の動きを変えること。
- 上流のフォークや `[patch]`。

## Upstream / Downstream
- **Upstream**: ✅ `pilot-windows-rs-next`。`shiori4-com-retire`（後に置くと、SHIORI の `#[implement]` の書き換えが要らなくなる）。
- **Downstream**: `emo-text-windows-text`（未起票）・windows-reactor 待ちの spec 群。

## Existing Spec Touchpoints
- **Extends**: なし。
- **Adjacent**: v0.2.0 の残りの spec のほぼ全部（`wintf` だけで `windows` の型に触るファイルが約 250）。**ほかの spec と同じウェーブに置けない。** `Cargo.lock` の席も使う。

## 要件の議題
1. **spec と PR の切り方**。「混ぜない」の決まりの下で 6〜8 本に分けて 1 本ずつ `main` へ入れると、途中は混ざる。【推す】この spec 1 本・PR 1 本で入れ替え、分けた単位はタスクの群にする（`roadmap.md` の「6〜8 本」はこの決めで改める）。
2. **いつ始めるか**。【推す】C32（`shiori4-com-retire` まで）の後に、単独のウェーブで。
3. **完了の条件**。【推す】次の 3 つを全部: A＝`crates/` の `Cargo.toml` と `.rs` に `windows` 0.62 が無い／B＝`cargo tree -p areka -e normal -i windows` が空（`human-panic` を外す）／C＝`Cargo.lock` に `windows` 0.62 が無い（`crates/pilot` の扱いを含む）。
4. **`human-panic` の代わり**（3 の B を採るとき）。異常終了の報告書に何をどこへ書くか。利用者に見える。
5. **束縛の生成**。決まった＝上の「束縛の作り方」（指示書から道具で作り、`bindings.rs` をコミットする）。
6. **束縛の形**。決まった＝既定の minimal ＋ `--filter` でメソッドまで絞る（上の「束縛の作り方」）。
7. **先進坑の「判定」の欄**（開発者が下す）。
8. **`wintf` の公開の口の振り分け**。束縛の型が署名に出ている所（12-01 の字面の数で COM 61・COM でない型 98）を、「束縛の境界」の 2 の包む構造体と `T: Interface` の総称のどちらで渡すかに 1 つずつ振り分ける。`areka-emo-text`・`areka-emo-present` の口も同じ。規模（14〜18 タスク）はこの振り分けの後に見積もり直す。

## Constraints
- 束縛には `WaitForSingleObject` と `THREAD_SYNCHRONIZE` の値を持たせる（スレッド名簿が終わったスレッドを見分ける・`crates/wintf/src/api.rs` の `thread_has_exited` と `duplicate_current_thread_handle`）。`THREAD_SYNCHRONIZE` は 0.101 のメタデータに無い。
- 書き換えの量の見込みは先進坑の記録の「刻み方の案と規模の見立て」（出荷する本番 944 記号・出現 5,496 回、試験まで含めて 1,210 記号・11,828 回）。main は 11-17 から動いている。**先進坑の `REWRITE_TABLE.md` は「既定」（公開版の `.full()` に当たる）・`.minimal()`・`.sys()` の 3 つの形の行を持つ。採る形は minimal なので、`.minimal()` の行を使い、「既定」の行しか無い書き換えは minimal の形で組めるかを要件の段で確かめる（列挙が `i32` の別名と定数になることは 3 つの形とも同じ）。`--filter` でメソッドまで絞る形と `--dead-code` は先進坑では試していない。**
- 実装係のモデルは、対応表があれば安いものでも回る見込み（先進坑の問い 10・指示に `cargo test` が組めることを入れる）。
- 次に `windows-core` の系列を上げるときも、全クレートで一斉になる。
- 画素の比べは実 GPU で行う。
- **優先度**: 区分 A・v0.2.0。

## 2026-12-03 棚卸㊼の分割
上の「分割の案」のとおり 2 本に割った。前を `windows-rs-boundary-prep`（新しい brief）、後をこの spec に残す。この節が上の Scope・Boundary Candidates・要件の議題より優先する（本文は起票のときのまま残す）。

- **順**: `shiori4-com-retire` → `windows-rs-boundary-prep` → この spec。どちらも単独のウェーブ。`windows-rs-boundary-prep` は `windows` 0.62 のまま着地し、版を変えない。この spec は全部の crate の入れ替え（0.62 → 0.101）を PR 1 本で入れる。**main で 0.62 と 0.101 が混ざる時は無い。**
- **`windows-rs-boundary-prep` へ移したもの**（0.62 のままできる下ごしらえ）:
  - 描画の一族の外の crate の公開の口から `windows` の型を外す＝`areka-shiori-host-ipc`（`HWND`・`LPARAM`・`SEND_MESSAGE_TIMEOUT_FLAGS`）・`wintf-winmsg-executor`（`MSG`・`HINSTANCE`・`HWND`・`WPARAM`・`LPARAM`）。`HWND` は自前の取っ手の型か `*mut c_void` で渡す。
  - 自前の Component に `unsafe impl Send`／`Sync` を不変条件つきで付ける（全数を数える）。
  - COM の受け手を `'static + Send + Sync` にする（`UnderlineRecorder`・`ArtRenderer`・試験の `GlyphRecorder`）。
  - `HWND` を作り直す所（`.cast()` と `HWND(…)`）を決めた所へ狭める。
  - `human-panic` の代わり（上の要件の議題 4）と、`areka`・`wintf` の依存からの撤去。これで上の議題 3 の B（`cargo tree -p areka -e normal -i windows` が空）の妨げが先に消える。
- **この spec に残るもの**（In）: crate ごとの束縛とその生成（議題 5・6・「束縛の作り方」）・全部の crate の書き換え（本番と試験・i686 と aarch64 の helper を含む）・`windows` 0.62 の撤去（workspace の `Cargo.toml`・25 の `Cargo.toml`・`Cargo.lock`・`crates/pilot` の扱い）・`THIRD-PARTY-NOTICES.md` と `tech.md`・先進坑の記録と `REWRITE_TABLE.md` の確かめ・実 GPU での新旧の画素の比べ（f16・scRGB の入れ物を相手に取り直す）。`windows-rs-boundary-prep` が付けた `Send`／`Sync` と COM の受け手の形が 0.101 で通るかは、ここで組んで確かめる（足りない分はここで足す）。
  - `windows-rs-boundary-prep` の着地の数え（同 spec の `research.md` の節「着地の数え」・スクリプトはそこから写して回す）から受け取るもの: `areka-session/src/ghost_session_scope_rect.rs:270` の `GetWindowRect(HWND(key.0 as *mut _), …)`（生の値から取っ手を作り直す所・crate の中の 1 か所）・`areka-session` の公開の口に出る `windows::core::Result`／`Error`（`ghost_seats_shutdown.rs`・`ghost_session_handle.rs`・`seat_reaper.rs`・`write_failure.rs` の `pub fn` と欄。共有の型として数えていない＝共有の束縛の crate へ入れ替えるときに合わせる）。公開の口の束縛の型と、COM を持つ型で `Send`／`Sync` が要るものは、`areka-session`・`areka-kanade`・`areka-mcp` の中に 0。
- **Out に足すもの**: `windows-rs-boundary-prep` の中身（上の 5 つ）。
- **規模**: 14〜18 タスク（束縛の crate と生成 2・`wintf-winmsg-executor` と `dola` 1・wintf 5〜6・文字と描画 3・SHIORI の側 2・残りの crate 3〜4・0.62 の撤去と文書 1・実 GPU の画素の比べ 1・`crates/pilot` 1 から、前へ移した `Send`／`Sync` 2・`human-panic` 1 を引き、書き換えの量が減らないので上の端を残した）。PR は 1 本。
- **触るファイル**: 上の再測定の 474 の `.rs`・25 の `Cargo.toml` と workspace の `Cargo.toml`・`Cargo.lock`・文書のまま（前で直した口の型は、ここでは書き換えの対象が自前の型に替わるだけ）。
- **先に要るもの**: `shiori4-com-retire` と `windows-rs-boundary-prep`（どちらも未完了）。v0.2.0 のほかの spec 全部とファイルで重なる＝最後に単独のウェーブ（変わらず）。
- **優先度の区分**: A のまま。**要件定義のモデル**: Opus のまま。
- **要件の議題**（上の 1〜7 のうち残るもの）: 1 は「この spec 1 本・PR 1 本」で決まった形として要件に書く。2 は「`windows-rs-boundary-prep` の後に単独のウェーブ」。3 は A と C（B は前で妨げが消えた後に、ここで確かめる）。4 は前へ移した。5・6 は「束縛の作り方」で決まった。7 と 8 は残る。

## 申し送り（shiori4-com-retire より）

- `crates/shiori-abi/`・`crates/shiori4-testdll/`・`areka-ghost` の `shiori_inproc.rs` は消え、`areka-ghost` は `windows`・`windows-core` に依存しなくなった。COM の数の `shiori-abi` 4 と、「先に要るもの」の `shiori4-com-retire`（未完了）はもう当たらない。`#[implement]`／`#[interface]` と x64 側の `SetThreadErrorMode` の使い手が無くなった前提で数え直す。

## 2026-12-07 棚卸51の再測定（main 92e740f6）
- **前提の変化**: ✅ `windows-rs-boundary-prep`（PR#561）・✅ `ghost-call`（PR#562）・✅ `mcp-ssp-catch-up`（PR#560）・✅ `idle-memory-growth`（PR#563）が着地し、v0.2.0 に残る spec はこの 1 本。`human-panic` と `sysinfo` は `Cargo.toml`・`Cargo.lock` から消え、`main.rs` の `setup_panic!` も無い（上の Current State の `main.rs:86` と「出荷する exe に残る道」は古い）。`Cargo.lock` の `windows` は 0.62.2 の 1 つだけ。`#[implement]` は emo-text の 3 つ（`UnderlineRecorder`・`ArtRenderer`・試験の `GlyphRecorder`）で、どれも `'static + Send + Sync` に直してある。前の spec からの申し送りは上の「この spec に残るもの」の 2 点（`ghost_session_scope_rect.rs:270` の `HWND(…)`・`areka-session` の `windows::core::Result`）のまま。
- **触るファイル**: `windows::`／`windows_core::` を書く `.rs` は 459（`crates/pilot` を除く・試験を含む・`windows::` を含む行は 1,434）。前の回の 481 は `std::os::windows::` だけの 22 ファイル（`areka-nar`・`areka-user-data`・`areka-ghost`・`temp-path-kit`・`sample-ghost-kit`・`areka-mcp`・`areka-impl-watch` ほか）を数えていた＝数え方の誤りで、着地で増えたのは `crates/areka/tests/ghost_call_real_run.rs` の 1 つだけ。crate ごと＝wintf 253・emo-text 41・本体 33・`areka-placement` 33・`areka-session` 19・emo-present 15・`areka-runtime` 13・shiori-client 12・shiori-host 11 ほか（21 crate）。`windows_numerics::` だけを書くファイルがほかに 16（wintf・emo-text・emo-present）。`crates/pilot` の `.rs` は 39。`windows`／`windows-core` を依存に書く `Cargo.toml` は 38（workspace の根 1・crate 21・`crates/pilot` とその例 16）と `Cargo.lock`・`THIRD-PARTY-NOTICES.md`・`tech.md`・新しい共有の束縛の crate。
- **上限の近く（940 行以上・書き換えで行が増えれば分ける）**: emo-text の `viewbox_draw_decoration_tests.rs` 973・`actor_underline_present_tests.rs` 957・`draw_line_store_tests.rs` 943・`draw_format_metrics_tests.rs` 943、`areka-runtime` の `frame_test_support.rs` 953、wintf の `zorder_chain_order_tests.rs` 952・`ecs/graphics/composite_damage_tests.rs` 946・`ecs/window/command.rs` 945。前の回は `composite_damage_tests.rs`・`draw_format_metrics_tests.rs` を落とし、`windows` を使わない `areka-nar` の `install_tests.rs` を入れていた。すぐ下＝emo-text の `viewbox_draw_underline_tests.rs` 938（前の spec で 857 から伸びた）・wintf の `api_owner_chain_probe_tests.rs` 933・`zorder_pair.rs` 932。
- **規模**: 14〜18 タスクのまま（前へ移した `Send`／`Sync` と `human-panic` は引き済み・書き換えの量は 1 ファイルしか増えていない）。PR は 1 本。
- **先に要るもの**: 無い（`shiori4-com-retire`・`windows-rs-boundary-prep` は着地済み＝上の「棚卸㊼の分割」の節と Upstream の「未完了」は古い）。同じウェーブに置けるのは、上の 459 の `.rs`・`windows_numerics::` の 16・`crates/pilot`・すべての `Cargo.toml`・`Cargo.lock` に触らず、`windows`／`windows-core` を新しく使わない spec だけ。`windows` を使わない crate＝`areka-emo-compose`・`areka-ghost`・`areka-impl-watch`・`areka-kanade`・`areka-mcp`・`areka-mcp-bridge`・`areka-nar`・`areka-parsers`・`areka-sakura`・`areka-seriko`・`areka-sylphya`・`areka-talk`・`areka-user-data`・`log-capture-kit`・`sample-ghost-kit`・`surface-compare`・`temp-path-kit`・`ukadoc-survey`（`Cargo.toml` を除く）と `tools/`・`doc/`。`log-history-byte-cap`（`areka-session` の `log_history.rs` が `windows` を使う）・`dwrite-metrics-cache-cap`（emo-text）・`hdr-active-color-mode`（`com/display_config.rs`）・`idle-alloc-churn`（wintf）は重なる。
- **席**: `Cargo.lock` の席を使う。
- **優先度の区分**: A（版の目標を開発者が決めた）。版は v0.2.0（最後の spec）。
- **要件定義のモデル**: Opus＝束縛の境界・`as_interface`・`Send` の扱いは【決まり】と先進坑の実測で決まり、骨組みを決める分かれ道は残っていない。書き換えが主。
- **分割の案**: 済み（「棚卸㊼の分割」）。これ以上は割らない。
- **見つけた穴・古くなった記述**: 「境界を越える型」の数は 12-01 の字面の数で、`shiori4-api` の口は数えていない（`host_inbox.rs` と helper の `window.rs` は `windows` を直に使う）。`crates/pilot` は workspace の一員（`members = ["crates/*"]`）で、完了の条件 C に効く。Current State の「`shiori-abi` 4」・「SHIORI の側は `shiori4-com-retire` で消える見込み」・`main.rs:86`・`human-panic` の道、Upstream の `shiori4-com-retire`、「棚卸㊼の分割」の「先に要るもの」（未完了）は古い。前の spec の `design.md` は着地の数えの置き場を `.kiro/specs/windows-rs-boundary-prep/research.md` と書くが、今は `completed/` の下。

## 申し送り（dwrite-metrics-cache-cap より）

- 字の幅の控えは `crates/areka-emo-text/src/draw_probe_cache.rs` の `ProbeCache` で、場所をまたいで値を共有する。値が「測りの条件と字」だけで決まる前提で、条件は `ProbeCond`（書体の名前・太字・斜体・大きさ・書字の向き）が鍵になる。移行で `try_create_format` の引数・`DirectionRecipe` の欄・`probe` が読む書式の設定を増やすなら、`ProbeCond` に同じ欄を足さないと場所の間で値を取り違える。参照は `.kiro/specs/completed/dwrite-metrics-cache-cap/design.md` の Revalidation Triggers。
- `DWriteMetrics::new_shared` は `pub(crate)` になり、控え `Rc<ProbeCache>` を引数に取る（crate の外の入口 `DWriteMetrics::new` の形は変えていない）。
