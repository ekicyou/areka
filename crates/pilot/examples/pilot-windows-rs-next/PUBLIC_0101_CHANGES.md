# 公開版 0.101.0 で先進坑の前提から変わった所

`README.md` と `REWRITE_TABLE.md` は windows-rs の master（rev `f37e2f9046cf9710fe00285436c4d22ad6053d72`・公開の前の 0.101）の上で書いた。本書は、公開版 `windows-bindgen` 0.101.0・`windows-core` 0.101（crates.io）で着地した本体（spec `windows-rs-migration`）が、その前提と違った所だけを並べる。ここの置き場（`pilot-windows-rs-next`）のコードと `Cargo.toml` は、本書のために変えていない。

**判定は開発者が下す。** 「判定」の欄は空けてある。

読み方: 表ごとに比べる相手が違う。1 つ目と 2 つ目の表は先進坑の記録（`README.md`・`REWRITE_TABLE.md`）と比べ、左の欄は記録に書いた形、右の欄は公開版 0.101.0 で変わった形。3 つ目の表は 0.62 と比べ、左の欄は 0.62 の形、右の欄は着地した形（先進坑の記録と重なる行もある）。着地した束縛の作り方と受け渡しの形の正本は `.kiro/steering/tech.md` の「Windows の API の束縛」。

## 束縛の作り方（`windows-bindgen`・先進坑の記録と比べる）

| 項目 | 先進坑の前提 | 公開版 0.101.0 | 判定 |
|---|---|---|---|
| 生成の入口 | `build.rs` で `windows_bindgen::builder()` の鎖（`.output(..)`・`.filter_file(..)`・`.sys()`・`.flat()`・`.minimal()`）を呼び、`OUT_DIR` の `bindings.rs` を `include!` する | 入口は CLI の旗（`windows_bindgen::bindgen(["--etc", <指示書>])`）。`build.rs` では作らず、指示書 1 枚から作った `bindings.rs` を crate にコミットする（`crates/tool-bindings`） | |
| 形の指定 | 既定（高水準の包みつき）・`.minimal()`・`.sys()` の 3 形から選ぶ。`.flat()` は別の指定 | `--flat` と `--minimal` は無く、渡すと `invalid option` で止まる。公開版の既定が先進坑の「`.minimal()`」の形で、先進坑の「既定」の形は `--full`。指示書は `--out`・`--dead-code`・`--filter`（と自前で実装するときの `--implement`）だけを書き、`--full`・`--sys`・`--modules` は書かない | |
| 名前空間の段 | `.flat()` を付けない束縛は `Windows::Win32::…` の段のモジュールに分かれる | 指示書の束縛は段のモジュールを持たず、名前が 1 つの module に並ぶ（`use crate::bindings::*;`） | |
| 使っていない名前 | 束縛は `#![allow(dead_code)]` で包んで読む | `--dead-code` で出し、lib の束縛（`mod bindings;`）は `dead_code` を許さずに読む。`cargo check -p <crate> --lib --tests` で使っていない名前の警告 0 にし、`src` の単体の試験だけが使う名前は lib の束縛に残す（lib だけの組み立ての警告は数と名を記録して許す）。試験と例の側の束縛（`tests/support/bindings.rs`・指示書 `<package>.dev.txt`）だけは `dead_code` を許して読み、使わない名が 0 であることを字面で数える | |
| 使う名前の絞り | `filters/*.txt` に短い名前を並べる（共有の束縛 `bind-next` の形も試した） | 束縛は crate ごとに非公開（`src/bindings.rs`）。メソッドを使うインターフェースは `I::{A, B}` で使うメソッドまで絞り、メソッドを使わない型は `I::{}`、列挙は `Type::{Variant}` で使う変種だけを出す | |
| `--filter` で外せない生成物 | 記録に無い | bitfield を持つ構造体の読み書きの関数と、多重定義のメソッド（`IDWriteFontFace4::GetGlyphImageFormats`）は `--filter` で絞れない。別の指示書（`wintf.display_config.txt`・`areka-emo-text.font_face4.txt`）と非公開の `mod bindings_<名>;`（その module だけ理由つきの `dead_code` の allow）へ分ける | |
| `--filter` が引く型 | 記録に無い | 絞らないとメソッドの引数と戻りの型が設計の外の `windows-reference` を引く（WinRT の `DisplayInformation` は `::AdvancedColorInfoChanged` に絞った）。着地した束縛は `windows-future` を 1 つも引かず、`windows-collections` はどの束縛も引かない（`wintf` の試験が `IIterable` へ cast するため、`wintf` の `[dev-dependencies]` にだけ在る） | |
| `--implement` の絞り | `.implements([...])` の名は `Windows.Win32.<名>` の形で、合わない名（短い名・`Windows.Win32.Graphics.DirectWrite.<名>`）は黙って無視され `_Impl` が出ない（`README.md` の 6.2 の学び・`REWRITE_TABLE.md` の「束縛に `_Impl` を出させる」） | 実装するインターフェースとその基に、メソッドを絞った指定 `I::{A, B}` が当たると `write` が panic する。全体か `I::{}` で書く | |
| メタデータに無い名前 | `WINDOW_STYLE`・`WINDOW_EX_STYLE` は型が出ず、`CreateWindowExW` は `DWORD` で受ける（`README.md` の問い 1 の学び・`REWRITE_TABLE.md` の「型つきのフラグの newtype」）。定数 `THREAD_SYNCHRONIZE`・`PROCESS_SYNCHRONIZE`・`WINHTTP_INTERNET_SCHEME_HTTP(S)` は記録に無い | 0.62 が付けた旗の newtype は 21 種がメタデータに無く、整数の別名と定数で出る。定数 `THREAD_SYNCHRONIZE`・`PROCESS_SYNCHRONIZE`・`WINHTTP_INTERNET_SCHEME_HTTP(S)` もメタデータに無く、指示書に書けない。crate の中で同じ値の定数として持つ（`SYNCHRONIZE` の 0x0010_0000・`INTERNET_SCHEME_HTTP(S)` の 1・2） | |
| 生成物の整形 | 道具が `rustfmt` を呼ぶ | `rustfmt --edition 2024`・LF。同じ指示書からは同じバイトが出る。作業木との食い違いは `cargo run -p tool-bindings -- --check` が見張る | |

## minimal の形（先進坑の「既定」の行と比べる）

先進坑の「既定」の行は公開版では `--full` の形にあたり、着地した minimal の形ではそのまま組めない。

| 項目 | 先進坑の前提（「既定」の行） | 公開版 0.101.0（minimal） | 判定 |
|---|---|---|---|
| 工場の自由関数（`DWriteCreateFactory`・`D2D1CreateFactory`） | `DWriteCreateFactory(factorytype, &IDWriteFactory2::IID)?.cast()`（`REWRITE_TABLE.md` の「工場の自由関数」） | 生の `link!`（`iid: *const IID` と出のポインタ `*mut *mut c_void`・戻りは `HRESULT`）。呼ぶ所で `&<型>::IID` と `&mut Option<I>` を `*mut c_void` へ移したポインタを渡して `.ok()?`、出の場所が空なら `E_POINTER`（`crates/wintf/src/bindings.rs` の `DWriteCreateFactory`・`crates/wintf/src/com/dwrite.rs`） | |
| `CoInitializeEx` | `CoInitializeEx(None, COINIT_MULTITHREADED as u32)`（`REWRITE_TABLE.md` の `CoInitializeEx` の既定の行） | 第 1 引数は生のポインタ `LPVOID`（`None` → `core::ptr::null_mut()`）。`as u32` も要る（`COINIT` は `i32`） | |
| `CreateDispatcherQueueController` | `CreateDispatcherQueueController(options)?.cast()`（`REWRITE_TABLE.md` の「相互運用の戻り」） | 生の `link!`（出のポインタと `HRESULT`）で、`(..)?.cast()` の形は使えない。`&mut Option<DispatcherQueueController>` を出のポインタへ移して渡し `.ok()?`（`crates/wintf/src/com/wuc.rs`） | |
| `Option<HWND>`・`Param<PCWSTR>` を取る自由関数 | 既定の形の自由関数は `Option<HWND>`（`IsWindow(Some(h))`）と `Param<PCWSTR>` を取る。`.minimal()` の形の行は `REWRITE_TABLE.md` の「`HWND`（`.minimal()`）」（`q5-hwnd` で組んだ `IsWindow(hwnd)`）だけ | すべての自由関数が生の形で受ける。取っ手は `HWND` をそのまま（`Some(h)` → `h`・`None` → `null_mut()`）、文字列は `windows_core::PCWSTR` の値（`IsWindow(hwnd: HWND)`・`GetModuleHandleW(lpmodulename: PCWSTR)`）。`.minimal()` の行の書き換えを全部の自由関数に当てる | |
| WinRT のクラスのメソッド | フィルターにクラスとメソッドを持つインターフェースを並べる（`Compositor` と `ICompositor`）。クラスを取り込めばメソッドが呼べる（`REWRITE_TABLE.md` の「WinRT のクラス」・既定の形） | クラスはメソッドを持たず、既定のインターフェースへの `Deref` だけを持つ（`SpriteVisual` → `ISpriteVisual`・`Visual` → `IVisual`）。指示書はクラスに ABI の名を添えて絞り（`wintf.txt` の `Windows.UI.Composition.SpriteVisual::{put_Offset, put_Size, put_Brush, …}`）、メソッドは既定のインターフェースの側に Rust の名（`SetOffset`）で出る。派生のクラスの `Deref` は基のクラスの既定のインターフェースへ届かないので、作るときに基のクラス `Visual` へ 1 回 `cast` して持つ（`crates/wintf/src/ecs/graphics/visual_manager.rs` の `CreateSpriteVisual` の後） | |

## 束縛の使い方（0.62 と比べる）

| 項目 | 0.62 | 公開版 0.101.0 | 判定 |
|---|---|---|---|
| WinRT の事件 | `AdvancedColorInfoChanged(handler)` で token を受け、`RemoveAdvancedColorInfoChanged(token)` で外す | 事件の名 1 つで `add_`／`remove_` の両方が出て、戻りは `windows_core::EventRevoker`。`wintf` の `watch_advanced_color` は外すときの失敗を記録に残すため token を持ち、Drop で vtable の `RemoveAdvancedColorInfoChanged` を呼ぶ。`AdvancedColorInfoChanged` は `IDisplayInformation5` にあり、クラスの `Deref` は `IDisplayInformation` までなので `cast` が要る | |
| `QueryUnbiasedInterruptTimePrecise` | `fn() -> u64` | `fn(*mut u64)`（出の引数） | |
| WIC の取り出し | 値の戻り | `HRESULT` と出の引数（`GetPixelFormat`・`GetSize`・`CopyPixels` はポインタと長さ・`HasAlpha`・`SupportsTransparency`） | |
| `CoCreateInstance` | `Result<I>` | `Option<I>` の出の場所と `&I::IID`。成功して出の場所が空のときの誤りは手書きの `E_POINTER` | |
| `COINIT_MULTITHREADED` | 型つきの定数 | `i32`（`COINIT` は `i32` の別名） | |
| `WAIT_OBJECT_0`・Win32 の誤りの番号（`WIN32_ERROR`） | `WAIT_OBJECT_0` は `WAIT_EVENT`、`ERROR_ACCESS_DENIED` ほかは `WIN32_ERROR` の型つきの値 | `WAIT_OBJECT_0` は `windows_core::NTSTATUS(0)` で、`WaitForSingleObject` の戻りと `.0 as u32` で比べる。誤りの番号は `i32` の定数で出て、`WIN32_ERROR` の型は束縛に出ない（共通の `windows_core::WIN32_ERROR` を使う）。誤りへ移すときは `WIN32_ERROR(ERROR_… as u32)` と包み（`Error::from`・`.to_hresult()`）、`io::Error` と比べるときは `raw_os_error() == Some(ERROR_ACCESS_DENIED)` | |
| `Result` を返していた Win32 の関数 | `Result<()>`・`Result<HANDLE>` | 生の `BOOL`／`HANDLE`（`.ok()`・`is_null()` と `Error::from_thread()`・`== -1`）。`DestroyMenu` の戻りは捨てる（`let _ =`）。`MultiByteToWideChar` などの文字列の引数はポインタと長さ | |
| `HRESULT` の組み立て | `HRESULT::from_win32(code)`・`ERROR_….to_hresult()` | `HRESULT::from_win32` は無い。`HRESULT::from_components(1, 7, code)` か `WIN32_ERROR(ERROR_… as u32).to_hresult()` | |
| 無効の取っ手の判定 | `DPI_AWARENESS_CONTEXT` の `is_invalid()` | `is_null()`（`SetThreadDpiAwarenessContext` の失敗は NULL だけなので動きは同じ） | |
| 取っ手の作り直し | `.cast()`／`HWND(..)` | 生の値から取っ手への作り直しは crate ごとに 1 つの `handle_from_raw<T>(raw: *mut c_void) -> *mut T` に通す。`.cast()` は使わない | |
| 依存の crate | アンブレラの `windows` 0.62 と機能フラグ | `windows-core`・`windows-numerics` 0.101 と crate ごとの非公開の束縛。`windows-future` はどの crate も引かず、`windows-collections` 0.101 は `wintf` の `[dev-dependencies]` だけ（試験の `IIterable` の cast） | |
