# 設計の検証: version-info-menu

- 対象: `design.md`（上流 `windows-reactor` 0.101.0 の窓の口で書き直した版）・`requirements.md`・`research.md`・`brief.md`
- 前提にした開発者の裁定: windows-reactor を必ず使う。窓と部品は上流の口（`Component`・`View` の木・`ApplicationView::window`・`show_window`・`window_frame` ほか）で作り、WinUI の窓と部品を自前の束縛で組まない。上流の作法に合わせて書き、保守の手間を下げる。
- 判定: **GO**（設計の議論で下の 3 件を決めてからタスクへ進む）

## 上流のソースで確かめたこと

cargo の registry の `windows-reactor-0.101.0/` を読み、設計が名前を挙げた口がその名前と形で在ることを確かめた。

| 設計の記述 | 上流のソース | 結果 |
|---|---|---|
| `ApplicationView::window::<C>(key, input)`・宣言だけでは開かない・閉じると部品を捨て、次の `show_window` で作り直す | `src/application.rs` の `window` の文書 | 合う |
| `ApplicationContext::show_window(key)` は宣言の後に処理される | `show_window` の文書「applied after the next application declaration is committed」と `native/app/application.rs` の `drain`（`update` → `render` → 命令の処理の順） | 合う。同じ `update` で記述を入れて `show_window` を呼べば、宣言の無い鍵の `assert!` に届かない |
| 開いていれば `restore_and_activate`、無ければ作る、閉じる途中なら閉じた後に開く | `drain` の `pending_show` の処理 | 合う |
| 作る・前へ出す失敗は `unwrap` で panic | `drain` の `open_component_window(..).unwrap()`・`restore_and_activate().unwrap()` | 合う |
| `ComponentContext::close_window()`・`run_window(..)` は `bool` を返す | `src/component/context.rs` | 合う（どちらも `#[must_use]`） |
| `run_window` が開いた窓の取っ手を渡す | `native/app/mod.rs` の `WindowWork::Operation` が `raw_handle()`（`IWindowNative::WindowHandle` の最上位の窓）を渡す。仕事は後で流れるので、`create` で頼んでも窓が開いた後に届く | 合う |
| `ElementRef::request_focus()` | `src/reference.rs`（`ElementRef<T = AnyElement>`・`ElementRef::new()`・`#[must_use]`） | 合う |
| `Border::on_preview_key_down(RoutedCallback<KeyEventInfo>)`・`Border::is_tab_stop`・`VirtualKey::ESCAPE` | `generated_declarations.rs` の `impl Border`・`declaration.rs` | 合う。上流の `KeyAccelerator` の鍵に Esc は無いので、Esc はこの口で受けるほかない |
| `TextBlock::is_text_selection_enabled`・`text_wrapping`、`TextBox::is_read_only`・`accepts_return`、`ScrollViewer::content`、`Grid::rows`・`GridLength::Auto`／`STAR`・`grid_row`、`Expander::header` | `generated_declarations.rs`・`declaration.rs` | すべて在る |
| `ViewContext::window_frame(title, content)` は題を 1 度だけ宣言する | `context.rs`（`window_title` の `assert!`） | 合う |
| `WindowTheme::System` が既定で、上流が題の帯と下地を当てる | `src/window.rs`・`native/winui/window/mod.rs` の `apply_visuals` | 合う |
| `Component::Input` は `Clone + PartialEq` | `src/component/mod.rs` | `Rc<TextWindowDescription>`（`Eq` を持つ）なら `Rc` の比べは指す先が同じかを先に見るので、170KB を毎回比べない |
| 上流の公開の口にクリップボードは無い | `Clipboard` の名前は上流の非公開の束縛の中だけ | 合う。自前の束縛に WinRT の `Clipboard` を足す理由は立つ |

本体の側も読んだ。`FoundationState`・`UnavailableReason`（`RuntimeTooOld { found }` を含む）・`send_if_open`・`app::request_exit` の送り方・`runtime_guide::guide_action`／`add_guide`・`Frame::Readme` の 5 か所・`lib_tests.rs` の `SPELLING_HOME` は、設計の書くとおり在る。

## Design Review Summary

上流の宣言の形（`Application` が窓を宣言して `show_window` を呼ぶ・窓の中身は `Component` 1 つ・題は `window_frame`・色は上流の既定）に素直に乗っており、上流から外れる所は「クリップボード」と「取っ手の控え」の 2 つだけで、どちらにも上流に口が無いという理由が書いてある。名前を挙げた上流の口はすべて 0.101.0 のソースに在り、呼ぶ順（`update` で記述を入れてから `show_window`）も上流の `drain` の順と合う。残るのは、要件 7.2 と上流の panic の食い違いの決着と、`ReactorApp` の判断の分かれ道の試験と、上流を綴れるファイルの決まりの形の 3 つで、どれも設計の議論で決められる。

## Critical Issues

🔴 **Critical Issue 1**: 要件 7.2・7.3 と上流の panic が合っていない
**Concern**: 要件 7.2 は「窓を開けなかったときは記録を残し、ゴーストと areka を動かし続ける」と書く。上流は窓を作る・前へ出す・取っ手を取る失敗を `drain` の中の `unwrap` で panic にし、呼び戻しの中の panic はプロセスごと止まる（`tech.md` の「上流に頼る所」にも在る）。設計はこれを OPEN QUESTION にしたまま、トレースの表で 7.2 を満たす形にしている。
**Impact**: このままタスクを作ると、7.2 を確かめるタスクが書けない（上流の中の失敗は areka の側で受けられない）。7.3 の「もう一度開こうとする」も、上流の中で失敗したときはプロセスが残らないので成り立たない。
**Suggestion**: 開発者の裁定（windows-reactor を必ず使う）に合わせ、要件 7.2 を「areka の側で確かめられる失敗（送り口が無い・土台が使えない）は記録だけで動き続ける。上流の中の失敗は上流の扱いに従う」の形に直す案を議題 1 にする。自前の束縛へ逃げる案は出さない。
**Traceability**: 7.2, 7.3
**Evidence**: design.md「Existing Architecture Analysis」の 5 つ目・「Error Handling」の Error Strategy の 3 つ目・トレースの表の 7.2 の行

🔴 **Critical Issue 2**: `ReactorApp::update` の分かれ道が決定論の試験に入っていない
**Concern**: `ReactorApp::update` の腕は「開いていれば `raised`、無ければ `requested` を記録」と「記述が今と違うときだけ `Rc` を替える」の 2 つの判断を持つが、試験の計画は `copy_status` と `closes_on` しか固定しない。前者の判断は `text_window::open_hwnd()` の控えを見るので、閉じる途中の窓（Esc の直後に選び直したとき）では控えが残っていて `raised` を記録し、上流は実際には閉じた後に開き直す。
**Impact**: 判断の分かれ道に檻が無いので、後の窓の spec が `ReactorApp` を太らせたときに黙って崩れる。7.4 の「前へ出した」の記録が実際の動きと食い違う場面がある。
**Suggestion**: 2 つの判断を純粋な関数（例: 今の記述と新しい記述から次の `Option<Rc<_>>` を返す関数、記録の語を返す関数）に分けて `app.rs` の兄弟の試験で固定する。`raised` の記録は、上流が実際に前へ出す場面と合う形（例: 部品の側で窓が前面に来たことを受けて残す、または `requested` だけにして `opened` との組で読む）を設計で決める。
**Traceability**: 7.4, 8.5, 5.2
**Evidence**: design.md「ReactorAppWindow」の Responsibilities の 1・2・「Testing Strategy」の決定論のテスト

🔴 **Critical Issue 3**: 上流を綴れるファイルを名前で 1 つずつ足す形は、後の窓のたびに番人と steering を直させる
**Concern**: 設計は番人の表を `app.rs`・`text_window.rs` の 2 つの名前の表にし、`reactor_thread/` 全体へは広げない（OPEN QUESTION）。上流の作法は「アプリを部品に分ける」で、後に続く `reactor-settings-window`・`readme-viewer` も窓ごとに `Component` のファイルを 1 つ置く（設計の「影響」の節）。
**Impact**: 窓の spec が来るたびに `lib_tests.rs`・`tech.md`・`structure.md` の 3 か所を一緒に直すことになり、開発者が下げたいと言う保守の手間がそのまま積み上がる。直し忘れは番人の赤で止まるが、そのたびに steering の文の書き換えが要る。
**Suggestion**: 議題として、名前の表（今の案）と、部品の置き場を 1 つの区画に決めて番人をその区画に当てる案（例: `reactor_thread/app.rs` と `reactor_thread/window/` の下のファイル）を並べ、後の窓の spec で直す所の数で比べて決める。どちらでも「`pub(super)` だけを許す」決まりはそのまま当てる。
**Traceability**: 境界（steering `tech.md`・`structure.md` の決まり）・Revalidation Triggers
**Evidence**: design.md「SpellingGuard」・「Revalidation Triggers」の 2 つ目・research.md の OPEN QUESTION（上流を綴れるファイル）

## Design Strengths

1. **上流の作法との対応表がある**: 「windows-reactor の作法との合い方」の表が、作法ごとに上流の手本のファイルとこの設計での使い方を並べ、上流から外れる所を 2 つ（クリップボード・取っ手の控え）に絞って理由を書いている。表の上流の口は 0.101.0 のソースですべて確かめられた。版上げのときに読み直す所が `tech.md` の「上流に頼る所」に列挙されており、保守の手間を下げるという裁定の狙いに合う。
2. **形の決まらない所を実機の早い測りに回している**: 約 167KB の本文を 1 つの `TextBlock` に入れたときの速さ・焦点とキー・色の追い方を、タスクの先頭の測りで決め、候補（`TextBlock`・読むだけの `TextBox`・`Expander` の塊）をどれも上流の部品だけで用意している。要件 6.4・6.5 の段の踏み方と合い、条件つきのタスクを残さない。

## Final Assessment

- **Decision**: GO
- **Rationale**: 上流の宣言の形に乗り、名前を挙げた上流の口と呼ぶ順はソースで確かめられた。3 件はどれも要件の文の直し・試験の足し・番人の形の選択で、設計の骨組みを変えずに議論で決められる。
- **Next Steps**:
  1. 設計の議論（`/kiro-design-discussion version-info-menu`）で、上の 3 件と design.md の残りの OPEN QUESTION（クリップボードの束縛・色・確かめの筋書き `info` が触るファイルと同じウェーブの約束）を決める。
  2. 1 件目の決めに合わせて requirements.md の 7.2・7.3 と design.md のトレースの表を直す。
  3. 直した後に `/kiro-spec-tasks version-info-menu` でタスクを作る。タスクの先頭は「`ReactorApp` の宣言と `TextWindow` の骨組み → 実機の早い測り」の順を守る。
