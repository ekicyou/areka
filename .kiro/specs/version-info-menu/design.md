# 設計: version-info-menu

## Overview

**目的**: 右クリックメニューの「説明書」の位置に「情報」サブメニューを置き、その中に「説明書」と「バージョン情報」を並べる。「バージョン情報」を選ぶと、areka の版・CPU の種別・本体のライセンス・リポジトリの URL・第三者のライセンスの全文を 1 つの WinUI3 の窓に出す。

**利用者**: 不具合を報告する人は、窓のボタン 1 つで `areka 0.4.0 (x64)` の 1 行を写す。ライセンスを読みたい人は、配布物のファイルを探さずに全文を読む。ゴーストの作者は `inforootbutton.caption`・`firststaffbutton.caption` で項目名を決める。

**影響**: メニューの最上位の「説明書」（`Frame::Readme`）を「情報」（`Frame::Info`）に置き換える。`areka-reactor` に、上流 `windows-reactor` の宣言の形（`Component`・`View` の木・`ApplicationView::window`・`show_window`）で作る初めての窓「文章の窓」を足す。後の窓の spec（`reactor-settings-window`・`readme-viewer`）は、この窓を開く道（`Foundation::show_text_window` → `ReactorApp` の宣言）と、窓ごとに `Component` のファイルを 1 つ置く形に乗る。

### Goals
- 最上位の項目を 15 のまま保ち、「情報」の中に「説明書」「バージョン情報」を並べる（WinUI3 と Win32 の両方のメニュー・キャラクターと通知領域の両方の右クリック）。
- 文章の窓を、上流の宣言の形と上流の部品（`TabView`・`TabViewItem`・`TextBlock`・`ScrollViewer`・`Button`・`StackPanel`・`Border`・`window_frame`）だけで作る。areka の側で WinUI の窓や部品を自前の束縛で組まない。
- 版とライセンスの全文を exe に埋め込み、版上げで手で直す所を増やさない。

### Non-Goals
- 設定の窓・窓との値の受け渡し（`reactor-settings-window`）。文章の窓は値を返さず、`Notice` に腕を足さない。
- Markdown の整形・ゴーストの説明書を窓で読むこと（`readme-viewer`）。
- 窓の大きさ・位置の記憶、窓のアイコンの指定（上流と OS の既定のまま）。開いたときの大きさだけは決める（下の TextWindow・開発者の裁定 2026-12-18）。
- OS の版・Windows App Runtime の版・ゴーストの情報・組み立ての日時とコミットを窓に出すこと。
- 配布の zip・`tools/` の変更。
- 上流のフォーク・`[patch]`・機能の指定（features）の変更。

## Boundary Commitments

### This Spec Owns
- メニューの枠 `Frame::Info`（「情報」サブメニュー）と、その子 2 つ（「説明書」「バージョン情報」）の供給関数と動作。
- 照会の許可表への `inforootbutton.caption`・`firststaffbutton.caption` の追加。
- 窓に出す文章の組み立て（題・上の部分・報告の情報の 1 行・写すボタンの文言・第三者のライセンスの全文）。純粋な関数として `crates/areka` に置く。
- 「バージョン情報」を選んだときの分かれ道（窓を開く・ランタイムの案内・記録だけ）。選んだ時点の土台の状態で決める。
- `areka-reactor` の公開の口 `Foundation::show_text_window` と型 `TextWindowDescription`・`CopyButton`。
- `ReactorApp`（`reactor_thread/app.rs`）での文章の窓の宣言と `show_window`、文章の窓の `Component`（`reactor_thread/window/text.rs`）、写すボタンのクリップボードへの書き込み。
- メニューの最前面の処理（`reactor_thread/menu.rs`）から文章の窓を外すこと。
- 上流を綴れる場所の決まり（番人のテストと steering の文）を `app.rs` と区画 `reactor_thread/window/` に広げること。
- `dist/README.txt` の 3 か所・網羅台帳の 3 行・実機の確かめの筋書き `info`・測りの記録。

### Out of Boundary
- メニューのほかの整理（置き場・位置初期化のサブメニュー化）。
- 窓の在否・閉じたことの呼び手への知らせ（`Notice` の腕）。要る spec が足す。
- 窓の種類を複数持つための鍵の仕組み。文章の窓の鍵は 1 つの定数で、窓は reactor 全体で 1 つ。
- 上流の中の失敗の扱い（窓を作る・前へ出す・閉じる失敗は上流の `drain` の中の panic）。上流に頼る所として扱い、areka の側で繕わない。
- 生成物 `THIRD-PARTY-NOTICES.md` の作り方の変更（根のファイルは zip のファイルの上位集合で、要件 4.5 はそのまま満たす）。

### Allowed Dependencies
- `crates/areka` → `areka-reactor` の公開の口（`Foundation`・`FoundationState`・`UnavailableReason`・新しい `TextWindowDescription`・`CopyButton`）。
- `crates/areka` → `areka-session::readme`（「説明書」の今の開き方）・`menu/runtime_guide.rs` の案内。
- `areka-reactor` の `reactor_thread/app.rs`・`reactor_thread/window/text.rs` → `windows_reactor` の公開の型（`Application`・`ApplicationView`・`Component`・`ComponentContext`・`ViewContext`・`View` の部品・`RoutedCallback`・`KeyEventInfo`・`VirtualKey`・`WindowHandle`）。
- `areka-reactor` → 自前の束縛（`src/bindings.rs`）は、上流に無いクリップボード（WinRT の `Windows.ApplicationModel.DataTransfer`）と、メニューの今の Win32 の呼び出しだけ。WinUI の窓・XAML の部品の束縛は足さない。
- 新しい外部クレートは足さない。`Cargo.toml`・`Cargo.lock`・`windows-reactor` の機能の指定は変えない。

### Revalidation Triggers
- `TextWindowDescription`・`CopyButton` の形、`Foundation::show_text_window` の振る舞い（1 つだけ・開いていれば前へ出す・結果を返さない）を変えたとき → `reactor-settings-window`・`readme-viewer` が確かめ直す。
- 上流を綴れる場所（`app.rs` と区画 `reactor_thread/window/`）を変えたとき → 番人のテスト・`tech.md`・`structure.md` を一緒に直す。区画の下に窓の部品のファイルを足すだけなら、どれも直さない。
- `windows-reactor` の版を上げたとき → `tech.md` の「上流に頼る所」に足した項（宣言した窓の開閉の失敗が panic・アイコンが在るあいだは窓を全部閉じても終わらない・`window_frame` の題の帯・`WindowTheme::System` の色の追い方・`run_window` が開いた窓の取っ手を渡す）を新しい版のソースで読み直す。
- `Frame` の並び・`group_of` を変えたとき → メニューの並びのテストと `dist/README.txt` の 172 行目。

## Architecture

### Existing Architecture Analysis
- メニューは枠ごとに供給関数を登記する作り（`MenuRegistry`）で、`ItemBody::Submenu`・子の `caption_resource` の照会・WinUI3 と Win32 の描き分けが在る。「情報」はこの作りに乗り、計画・描き分けのコードは変えない。
- `areka-reactor` は主スレッドから `Job` を線で送り、reactor のスレッドの `on_wake` → `run_job` が順に走らせる。結果を待たない仕事（`SetIcon` など）は `send_if_open` を通り、「起動中」に送った仕事は線に溜まって、`ReactorApp::create` が起こしの口を置いた後に走る。帳簿（`ledger.rs`）は変えない。
- `ReactorApp`（`app.rs`）は上流の `Application` の実装で、今は `Message::Exit` だけを持ち、`view` で画面に出さない通知領域のアイコンを毎回宣言する。上流は「窓もアイコンも無ければ終わる」ので、このアイコンが在るかぎり、文章の窓を閉じても reactor のスレッドは終わらない。止めるときは `app::request_exit` → `Message::Exit` → `context.exit()` で、上流が窓・アイコンをすべて閉じる。
- 上流の `ApplicationContext::show_window(key)` は「宣言した窓を、重ねて作らずに開く・最小化から戻す・前へ出す」。閉じると部品の状態を捨て、次の `show_window` で作り直す。要件 5.1・5.2・7.3 の形と同じ。
- 上流の `drain` は、宣言した窓を作る・前へ出す失敗を `unwrap` で panic にする（`native/app/application.rs` の `open_component_window(..).unwrap()`・`restore_and_activate().unwrap()`）。呼び戻しの中の panic はプロセスを止める。areka は窓を上流に渡す前の確かめを自分の側で行い、上流の中の失敗は上流に頼る所として扱う（開発者の裁定 2026-12-18「windows-reactorの利用は絶対」。要件 7.2 はこの形に直した）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph AREKA_MAIN[areka main thread]
        Plan[menu plan and describe]
        InfoFrame[info_frame]
        VersionInfo[version_info]
        Guide[runtime_guide]
        Desk[ReactorDesk]
    end
    subgraph REACTOR[areka-reactor]
        Foundation[Foundation]
        Bridge[Job line]
        RunJob[reactor_thread run_job]
        App[app ReactorApp]
        TextWindow[text_window component]
        MenuPart[menu]
    end
    subgraph UPSTREAM[windows-reactor]
        Drain[application drain]
        Window[WinUI Window]
    end
    Plan --> InfoFrame
    InfoFrame --> VersionInfo
    InfoFrame --> Guide
    InfoFrame --> Desk
    Desk --> Foundation
    Foundation --> Bridge
    Bridge --> RunJob
    RunJob --> App
    App --> Drain
    Drain --> Window
    Window --> TextWindow
    MenuPart --> TextWindow
```

- **選んだ型**: 今の「主スレッド → 線 → reactor のスレッド」の型に、上流の `Application` の宣言（`view` で窓を宣言し、`update` で `show_window`）を足す。窓の中身は上流の `Component` 1 つ。
- **境界**: 文章の中身（版・ライセンス・題・ボタンの文言）は `crates/areka` の `version_info.rs` だけが知る。`areka-reactor` は受けた文字列を上流の部品に渡し、写すボタンの文字列をクリップボードへ置くだけで、版もライセンスも知らない。
- **依存の向き**: `version_info`（純粋・文字列だけ）→ `info_frame`（枠と動作）→ `ReactorDesk`／`runtime_guide` → `areka-reactor` の公開の口 → `run_job` → `app`（宣言）→ 上流 → `text_window`（部品）。`menu.rs` は `text_window` の読み口（開いている窓の取っ手）だけを読む。逆向きの参照は作らない。
- **steering との合い方**: `areka-reactor` は描くことだけを持つ（structure.md）。メッセージボックスを出さず、areka の側の失敗は `error!`／`warn!` で残す。依存を足さない。

### windows-reactor の作法との合い方

上流の作法に合わせて書くと、上流の版上げで読み直す所が上流の公開の口だけになり、保守の手間が減る。文章の窓は次の手本に合わせる（ファイルは cargo の registry の `windows-reactor-0.101.0/` の下）。

| 作法 | 手本 | この設計での使い方 |
|---|---|---|
| `Component` の `create`・`update`・`view` と型つきの `Message`、`context.message(..)` でボタンを結ぶ | `readme.md` の `Counter` | `TextWindow` の `Message`（`Opened`・`Copy`・`Close`）。写すボタンは `Button::new().on_click(context.message(Message::Copy))` |
| 窓の題と題の帯は `ViewContext::window_frame(title, content)` | `readme.md` の `Counter`・`src/component/context.rs` の `window_frame` | `context.window_frame(&input.title, root)`。題は 1 度だけ宣言する |
| 窓は `Application` の `view` で `ApplicationView::window::<C>(key, input)` と宣言し、`update` で `context.show_window(key)` | `src/application.rs` の `ApplicationView::window`・`show_window` の文書と `tests` の `TestApp`・`TestWindow` | `ReactorApp` が記述を状態に持ち、在るときだけ窓を宣言する |
| 自分の窓を閉じるのは `ComponentContext::close_window()` | `src/component/context.rs` | Esc で `Message::Close` → `update` で `close_window()` |
| 窓の生の取っ手は `ComponentContext::run_window` が `WindowHandle::as_raw` で渡す | `src/component/context.rs`・`src/component/window.rs` | 開いた印と取っ手を `Message::Opened` で受ける（メニューの最前面の処理から外すため） |
| 焦点はタブの作法に任せる | WinUI の `TabView` の既定 | 本文を包む `Border`（`is_tab_stop(true)`）を Tab キーの止まる先にし、止まった後のキーを `ScrollViewer` に届ける。`ElementRef::request_focus` は使わない |
| キーは `on_preview_key_down(RoutedCallback<KeyEventInfo>)`・`VirtualKey::ESCAPE` | `src/generated_declarations.rs` の `Border`・`src/declaration.rs` の `VirtualKey` | 根の `Border` と、各タブの中身の根の `Border` で Esc を受ける（上流でキーを受けられるのは `Border` だけ。Esc の `KeyAccelerator` は上流に無い） |
| 色は上流の窓の既定（`WindowTheme::System`・題の帯と下地の `ThemeResource` は上流が当てる） | `src/native/winui/window/mod.rs` の `create_window_with_policy`・`apply_visuals` | areka の側で色を塗らない。合わないと分かったときだけ `ViewContext::window_visuals(WindowVisuals::new().theme(..))` を使う（下の「早い測り」） |
| 重い仕事は `update`・`view` に置かない | `readme.md` の「keep `update` and `view` quick」 | 本文は `Rc` で持ち、描き直しのたびに約 170KB を写さない |

上流に無いので areka の側で足すものは 2 つだけ。
- **クリップボード**: 上流の公開の口に、文字列をクリップボードへ置く道は無い（`DataPackage` は上流の非公開の束縛の中でドラッグとドロップにだけ使われる）。自前の束縛に WinRT の `DataPackage`・`Clipboard` の名前を足し、`TextWindow::update` から呼ぶ。
- **文章の窓の取っ手の控え**: メニューの最前面の処理（`menu.rs` の `EnumThreadWindows`）は areka の既存の Win32 のコードで、上流の窓を見分ける口は無い。上流の `run_window` が渡す取っ手を `window/text.rs` の thread_local に控え、`menu.rs` が読む。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI | `windows-reactor` `=0.101.0`（変えない）の `Application`・`ApplicationView::window`・`Component`・`TabView`・`TabViewItem`・`TextBlock`・`ScrollViewer`・`Button`・`StackPanel`・`Border`・`window_frame` | 文章の窓 | Windows App Runtime 2.6.4 以上。機能の指定は今のまま（上流に features は無い） |
| UI | WinRT の `Windows.ApplicationModel.DataTransfer.DataPackage`・`Clipboard` | 報告の情報を写す | 自前の束縛（`--in default`）。`update` は reactor のスレッド（STA）で走る |
| 埋め込み | `include_str!`・`env!("CARGO_PKG_VERSION")`・`std::env::consts::ARCH` | 版・CPU・ライセンスの文 | 依存の追加なし。exe は約 170KB 増える |

## File Structure Plan

### Directory Structure
```
crates/areka-reactor/src/
├── api.rs                         # TextWindowDescription・CopyButton を足す
├── lib.rs                         # 2 つの型を pub use に足す
├── bridge.rs                      # Job::ShowTextWindow を足す
├── foundation.rs                  # Foundation::show_text_window を足す
├── foundation_tests.rs            # 起動中に溜まる・使えないときは送らない、を固定
├── lib_tests.rs                   # 新しい型の Send・所有の検査、上流を綴れる場所を app.rs と window/ に
├── bindings.rs                    # 生成物（クリップボードの名前を足して作り直す）
└── reactor_thread/
    ├── mod.rs                     # mod window・run_job の腕
    ├── app.rs                     # Message::ShowTextWindow・ReactorApp の状態・窓の宣言・show_window
    ├── window/
    │   ├── mod.rs                 # 新規: 窓の部品の区画（mod text; と再公開だけ）
    │   ├── text.rs                # 新規: 文章の窓の Component・取っ手の控え・写す
    │   └── text_tests.rs          # 新規: 写した結果の文言・Esc・記録の判定を固定
    ├── menu.rs                    # 最前面の処理と前面の控えから文章の窓を外す
    └── menu_tests.rs              # 外す判定を固定

crates/areka/src/menu/
├── mod.rs                         # Frame::Readme → Frame::Info・登記・readme_item を info_frame へ移す
├── info_frame.rs                  # 新規: 「情報」の枠・子 2 つ・「バージョン情報」の動作と分かれ道
├── info_frame_tests.rs            # 新規: 枠の中身・分かれ道を固定
├── version_info.rs                # 新規: 窓に出す文章の組み立て（純粋）
├── version_info_tests.rs          # 新規: 報告の 1 行・上の部分・題・全文の一致を固定
├── captions.rs                    # FRAME_CAPTIONS の行・INFO_CHILD_CAPTIONS を足す
├── plan.rs                        # group_of の腕の名前
└── runtime_guide.rs               # add_guide の借りる枠の名前・open_guide を切り出す
```

### Modified Files（すべて既存のファイル・新しいファイルは上の 7 つだけ）

**areka-reactor**
- `crates/areka-reactor/src/api.rs` — `TextWindowDescription`・`CopyButton` を足す。
- `crates/areka-reactor/src/lib.rs` — 2 つの型を `pub use` に足す。
- `crates/areka-reactor/src/bridge.rs` — `Job::ShowTextWindow(Box<TextWindowDescription>)`。
- `crates/areka-reactor/src/foundation.rs` — `show_text_window`（`send_if_open` に乗る）。
- `crates/areka-reactor/src/foundation_tests.rs` — 起動中・使える・使えない・止まったでの送り方。
- `crates/areka-reactor/src/lib_tests.rs` — `api_types_are_send_and_owned`・`bridge_types_are_send_and_owned` に新しい型。番人を「上流を綴れるのは `reactor_thread/app.rs` と区画 `reactor_thread/window/` の下だけ」に替え、テストの名前と失敗の文を直す（下の SpellingGuard）。
- `crates/areka-reactor/src/reactor_thread/mod.rs` — `mod window;`・`run_job` の `Job::ShowTextWindow(window)` の腕（`menu::yield_foreground_to_text_window()` の後に `app::show_text_window(window)` を呼ぶ）。`Stage`・`close_stage` の畳む順は変えない。
- `crates/areka-reactor/src/reactor_thread/app.rs` — `Message::ShowTextWindow(Box<TextWindowDescription>)`・`ReactorApp { text: Option<Rc<TextWindowDescription>> }`・`view` の窓の宣言・`update` の `show_window` と記録・`pub(super) fn show_text_window`。
- `crates/areka-reactor/src/reactor_thread/menu.rs` — `thread_popups` が文章の窓を数えない・`hold_foreground` と `restore_foreground` が文章の窓を reactor のスレッドの窓と扱わない・選んで閉じたときは前面を戻さず控えに残す（`restores_on_close`）・`yield_foreground_to_text_window`。
- `crates/areka-reactor/src/reactor_thread/menu_tests.rs` — 上の判定。
- `crates/areka-reactor/src/bindings.rs`（生成物）・`crates/tool-bindings/src/areka-reactor.txt` — クリップボードの名前を足す（下の「束縛に足す名前」）。
- `crates/areka-reactor/src/reactor_thread/host.rs` — 早い測りで上流の既定の色が合わないと分かったときだけ、`theme_from_registry` を `pub(super)` にする（中身は変えない）。合えば触らない。

**areka（本体）**
- `crates/areka/src/menu/mod.rs` — `Frame::Readme` を `Frame::Info`（注釈「⑪ 情報」）に替える・`ORDER`・`wire_menu` が `Frame::Info` に `info_frame::info_item` を登記する・`readme_item`／`open_readme` を `info_frame.rs` へ移す・`mod info_frame; mod version_info;`・冒頭の `//!` の「説明書・終了」を「情報・終了」に直す。
- `crates/areka/src/menu/captions.rs` — `FRAME_CAPTIONS` の行を `(Some("inforootbutton.caption"), Frame::Info, "情報")` に替え、子の名前の表 `INFO_CHILD_CAPTIONS` を足す。
- `crates/areka/src/menu/plan.rs` — `group_of` の `Frame::Readme => 2` を `Frame::Info => 2`。
- `crates/areka/src/menu/runtime_guide.rs` — `add_guide` が借りる枠を `Frame::Info`・`guide_action` の閉包の中身を `open_guide(reason)` に移す（働きは変えない）。
- 枠の名前を引くテスト（名前の置き換えだけ）: `crates/areka/src/menu/{captions_tests, ghost_frame_tests, install_frame_tests, mod_registry_tests, mod_wiring_tests, plan_tests, reactor_show_poll_tests, reactor_show_tests, runtime_guide_tests, shell_frame_tests, tray_open_tests, trigger_flow_tests, trigger_origin_tests, trigger_show_tests, update_frame_tests}.rs`・`crates/areka/src/session_tests/{ghost_session_restart_tests, ghost_session_switch_tests}.rs`・`crates/areka/src/reactor/icon_actions_tests.rs`（1 行）。「説明書」が最上位に在ることを確かめるテスト（`mod_wiring_tests` の `the_readme_item_follows_the_file_at_snapshot_time` ほか）は「情報」の子を見る形に直す。
- `crates/areka/src/reactor/env.rs`・`env_tests.rs`・`trial.rs`・`trial_tests.rs` — 確かめの走りの筋書き `info` を足す（新しいファイルは置かない・`reactor/mod.rs` は触らない。同じウェーブの 5 本はこの区画を触らないので触ってよい＝設計の討議 2026-12-18）。
- `crates/areka/tests/reactor_real_run.rs` — 筋書き `info` の実機の試験 2 本。
- `crates/areka/src/menu/call_ghost_frame_tests.rs`・`crates/areka/src/menu/trigger_wired_tests.rs`・`crates/areka/src/runtime_tests/spine_many_scope_tests.rs` — 新しい枠の見出しと問い合わせに合わせる。
- `crates/areka/src/menu/reactor_show.rs` — `settle` が、選んだ項目の動作（`act`）の後に `release_foreground` を送る（下の MenuTopmostFilter）。
- `crates/areka/src/reactor/trial.rs`・`trial_tests.rs` — 確かめの走りの `TrialRun::tick` も、`Selected` を読んだ後に `release_foreground` を送る（`releases_foreground`）。

**そのほか**
- `crates/areka-kanade/src/schedule/resources.rs` — `ALLOWED_RESOURCE_IDS` に 2 名（26 名）・注釈の数と内訳・凍結のテストの数と文。
- `doc/ukadoc-coverage/ledger/shiori.toml` — `inforootbutton.caption`・`firststaffbutton.caption`（持ち主 `version-info-menu`）・`callghostrootbutton.caption`（持ち主 `ghost-call`）の 3 行を `implemented` に。`doc/ukadoc-coverage/report/` は `cargo run -p ukadoc-survey -- report` と `report-summary` で作り直す（手で直さない）。
- `dist/README.txt` — 172 行目（最上位の並び）・193 行目（「説明書」の説明を「情報」の説明に）・559 行目（ライセンスの節）。2026-12-24 より前に着地させる。
- `doc/testing.md` — 土台の実機の試験の節に筋書き `info` の 1 行。
- `.kiro/steering/tech.md` — 上流を綴れる場所を `app.rs` と区画 `reactor_thread/window/` に・「上流に頼る所」に窓の項を足す・筋書き `info`。
- `.kiro/steering/structure.md` — `areka-reactor` の部品の一覧（文章の窓）と境界の文（綴れる場所は `app.rs` と区画 `window/`）・`menu/` の module の一覧。
- `.kiro/specs/version-info-menu/research.md` — 早い測りと実機の測りの記録（要件 8.4）。

### 束縛に足す名前（`areka-reactor.txt`）
- 写す: `Windows.ApplicationModel.DataTransfer.DataPackage`（生成）・`IDataPackage::SetText`・`Windows.ApplicationModel.DataTransfer.Clipboard::{SetContent, Flush}`。
- WinUI の窓と XAML の部品の名前は足さない。正確な綴りは実装で生成器に通して決め、使わない名前の警告 0 を保つ。

## System Flows

### 「バージョン情報」を選んだとき

```mermaid
sequenceDiagram
    participant User
    participant Info as info_frame
    participant F as Foundation
    participant R as run_job
    participant A as ReactorApp
    participant U as upstream drain
    participant W as TextWindow
    User->>Info: choose version info
    Info->>Info: decide state
    alt Usable or Starting
        Info->>F: show_text_window
        F->>R: Job ShowTextWindow
        R->>R: drop the menu's held foreground without restoring
        R->>A: send Message ShowTextWindow
        A->>A: keep description and show_window
        A->>U: render declares window
        alt no window
            U->>W: create component and open window
            W->>W: run_window gives handle then opened log
        else window open
            U->>U: restore and activate
        end
    else RuntimeMissing or RuntimeTooOld
        Info->>Info: runtime guide
    else other unavailable or stopped or no desk
        Info->>Info: warn log only
    end
    Info->>F: release_foreground after the menu action
    F->>R: Job ReleaseForeground finds nothing held
```

- 分かれ道は `info_frame::decide(state)` の純粋な関数が決める（要件 7.1・7.5・7.6・7.7）。どのメニュー（WinUI3／Win32）から選んだかは見ない。
- 「起動中」に送った仕事は線に溜まり、`ReactorApp::create` が起こしの口を置いた後に走る（要件 7.5）。起動が失敗すると溜まった仕事は走らず、起動の失敗は今の `reactor_start_failed` で記録される。選んだことは呼び手が `version_info_requested`（`state`）で残す。
- `ReactorApp::update` は同じ `update` の中で記述を状態に入れてから `show_window` を呼ぶ。上流は `update` の後に描き直して窓を宣言し、その後で `show_window` を処理するので、宣言の無い鍵の `assert!` には届かない。

### 文章の窓の寿命

```mermaid
stateDiagram-v2
    [*] --> NotDeclared
    NotDeclared --> Open: show creates
    Open --> Open: show raises
    Open --> Closed: close button or Alt F4 or Esc or WM_CLOSE
    Closed --> Open: show creates again
    Open --> [*]: areka exit closes
    Closed --> [*]: areka exit
```

- 閉じると上流が `TextWindow` を落とす。`Drop` が取っ手の控えを消し、`reactor_text_window_closed` を残す。宣言は残るので、次の `show_window` で新しい `TextWindow` が作られる（要件 5.1〜5.4・7.3・7.4）。
- areka の終わりでは、今の畳む道（`close_stage` の アイコン → `drop_stage` → `request_exit`）の `context.exit()` で上流が窓を閉じる。窓のために待たない（要件 5.7）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 「説明書」の位置・単独の群に「情報」 | MenuFrames, InfoFrame | `Frame::Info`・`group_of` | — |
| 1.2 | 最上位に「説明書」を出さず 15 のまま | MenuFrames | `Frame::ORDER`（15） | — |
| 1.3 | 中は「説明書」「バージョン情報」の順 | InfoFrame | `info_item` | — |
| 1.4 | 見出しは常に選べる | InfoFrame | `MenuItem.enabled = true` | — |
| 1.5 | どのキャラクターでも同じ | InfoFrame | 供給関数はスコープを見ない | — |
| 1.6 | 通知領域の右クリックでも同じ | InfoFrame | 今の `tray_open` の写し | — |
| 1.7 | Win32 のメニューにも同じ | InfoFrame | 今の `plan`／`win32` | — |
| 2.1 | 移した「説明書」は今と同じに開く | InfoFrame | `open_readme`（移すだけ） | — |
| 2.2 | 説明書が無いときは子だけ灰色 | InfoFrame | 子の `enabled = readme::is_available` | — |
| 2.3 | `readmebutton.caption`・既定名「説明書」 | InfoFrame, Captions | `INFO_CHILD_CAPTIONS` | — |
| 3.1 | `inforootbutton.caption` を見出しに | Captions, KanadeAllowList | `FRAME_CAPTIONS`・許可表 | — |
| 3.2 | `firststaffbutton.caption` を項目名に | Captions, KanadeAllowList | 子の `caption_resource` | — |
| 3.3 | 空・無返事・失敗は既定名と記録 | Captions | 今の `interpret`・`caption_for` | — |
| 3.4 | `&` をアクセスキーとして扱う | Captions | 今の `caption_for`・`describe` | — |
| 3.5 | SHIORI 無しでも既定名で出す | Captions | 今の照会の道 | — |
| 4.1 | 描ける状態で選ぶと窓を 1 つ開く | InfoFrame, ReactorAppWindow, TextWindow | `show_text_window`・`show_window` | 選んだとき |
| 4.2 | 上の部分は版・CPU・本体のライセンス・URL だけ | VersionInfo | `header` | — |
| 4.3 | 下の部分は全文を字のまま・スクロール | VersionInfo, TextWindow | `body`・`ScrollViewer` | — |
| 4.4 | 版は `Cargo.toml` の版だけで決まる | VersionInfo | `env!("CARGO_PKG_VERSION")` | — |
| 4.5 | 全文は根の `THIRD-PARTY-NOTICES.md` と同じ | VersionInfo | `include_str!` | — |
| 4.6 | 隣のファイルを探さない | VersionInfo | `include_str!` | — |
| 4.7 | マウス・Ctrl＋A・Ctrl＋C で写せる | TextWindow | 選べる `TextBlock`（早い測りで形を決める） | — |
| 4.8 | どのゴーストからでも同じ中身 | VersionInfo | 引数にゴーストを取らない | — |
| 4.9 | OS・ランタイム・ゴーストの情報を出さない | VersionInfo | `header` の組み立て | — |
| 4.10 | 題は固定「areka のバージョン情報」 | VersionInfo, TextWindow | `TITLE`・`window_frame` | — |
| 4.11 | 写すボタンで報告の 1 行を写す | VersionInfo, TextWindow | `CopyButton`・`report_line`・`Message::Copy` | — |
| 4.12 | 写したことを窓に出す | TextWindow | `CopyButton.done`・`copy_status` | — |
| 4.13 | 写せないときは記録だけ | TextWindow | `reactor_text_window_copy_failed`・`CopyButton.failed` | — |
| 5.1 | 窓は全体で 1 つ | ReactorAppWindow | 鍵 1 つの宣言・`show_window` | 寿命 |
| 5.2 | 2 度目は戻して前へ出す | ReactorAppWindow | `show_window`（上流の `restore_and_activate`） | 選んだとき |
| 5.3 | 閉じるボタン・Alt＋F4・Esc で窓だけ閉じる | TextWindow | 上流の窓の既定・`on_preview_key_down` → `close_window` | 寿命 |
| 5.4 | 閉鎖要求で窓だけ閉じる | TextWindow | WinUI の `Window` の既定の `WM_CLOSE` | 寿命 |
| 5.5 | 開いていてもゴーストは同じに動く | TextWindow | reactor のスレッド（主スレッドと別） | — |
| 5.6 | 開いたゴーストが終わっても窓は残る | ReactorAppWindow | 窓は席に結ばない | — |
| 5.7 | areka の終わりで窓を閉じる | ReactorAppWindow | 今の `request_exit` → `context.exit()` | 寿命 |
| 5.8 | ゴーストの窓として数えない | TextWindow | wintf の ECS の外・`TrayIcons` に入らない | — |
| 5.9 | タスクバー・Alt＋Tab に出る | TextWindow | 上流の WinUI の `Window` の既定 | — |
| 5.10 | メニューで最前面にしない | MenuTopmostFilter | `thread_popups`・`hold_foreground`・`restore_foreground` | — |
| 6.1 | 1 秒以内に版が読める | TextWindow | `open_ms` の記録・実機の測り | — |
| 6.2 | 窓の間もアニメーションを止めない | TextWindow | reactor のスレッドで描く | — |
| 6.3 | ホイール・バー・キーでスクロール | TextWindow | `ScrollViewer`・本文を包む `Border` が Tab の止まる先（WinUI のタブの作法） | — |
| 6.4 | まず 1 つの文章で出す | TextWindow | 本文の `TextBlock` 1 つ | — |
| 6.5 | 重ければ見出しごとの塊に分けて畳む | VersionInfo, TextWindow | 条件つきの形（下の「塊に分ける形」） | — |
| 7.1 | ランタイムが無いときは今の案内 | InfoFrame | `decide` → `runtime_guide::open_guide` | 選んだとき |
| 7.2 | 開けないときは記録だけ・止めない | ReactorAppWindow, TextWindow | areka の側の確かめと `reactor_text_window_failed`（上流の中の失敗は windows-reactor に従う） | 選んだとき |
| 7.3 | 開けなかった後にもう一度試す | ReactorAppWindow | 印を残さず、選ぶたびに `show_window` | 寿命 |
| 7.4 | 開いた・前へ出した・閉じたを記録 | ReactorAppWindow, TextWindow | `reactor_text_window_{opened,raised,closed}` | — |
| 7.5 | 起動中は準備ができしだい開く | Foundation, InfoFrame | `send_if_open`（起動中は溜める） | 選んだとき |
| 7.6 | 起動失敗・途中で止まったは記録だけ | InfoFrame | `decide` → `version_info_unavailable` | 選んだとき |
| 7.7 | 選んだ時点の土台の状態で決める | InfoFrame | `decide(state)` | 選んだとき |
| 8.1 | 説明書の 3 か所 | Docs | `dist/README.txt` | — |
| 8.2 | 台帳の 3 行 | Docs | `shiori.toml` | — |
| 8.3 | zip は今のまま | （変えない） | `tools/package.ps1` を触らない | — |
| 8.4 | 実機の測りの記録 | RealRunInfo | 筋書き `info`・`research.md` の記録 | — |
| 8.5 | 決定論のテストで固定 | 各テスト | 下の Testing Strategy | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| VersionInfo | areka `menu/version_info.rs` | 窓に出す文章を組む純粋な関数 | 4.2〜4.6, 4.8〜4.11, 6.5 | `areka-reactor` の型 (P0) | Service |
| InfoFrame | areka `menu/info_frame.rs` | 「情報」の枠・子 2 つ・分かれ道 | 1.1, 1.3〜1.7, 2.1, 2.2, 4.1, 7.1, 7.5〜7.7 | VersionInfo (P0)・ReactorDesk (P0)・runtime_guide (P1)・`areka_session::readme` (P0) | Service |
| MenuFrames / Captions | areka `menu/{mod,captions,plan,runtime_guide}.rs` | 枠の置き換えと項目名の表 | 1.1, 1.2, 2.3, 3.1〜3.5 | kanade の許可表 (P0) | State |
| KanadeAllowList | `areka-kanade` `schedule/resources.rs` | 照会してよい名前に 2 名 | 3.1, 3.2 | — | State |
| TextWindowApi | `areka-reactor` `api.rs`・`foundation.rs`・`bridge.rs`・`reactor_thread/mod.rs` | 文章の窓を開く公開の口と線 | 4.1, 5.1, 5.2, 7.5 | reactor のスレッド (P0) | Service |
| ReactorAppWindow | `areka-reactor` `reactor_thread/app.rs` | 記述を持ち、窓を宣言して `show_window` を呼ぶ | 4.1, 5.1, 5.2, 5.6, 5.7, 7.2〜7.4 | 上流の `Application` (P0) | State |
| TextWindow | `areka-reactor` `reactor_thread/window/text.rs` | 上流の `Component` で中身を描き、写し、閉じ、取っ手を控える | 4.3, 4.7, 4.10〜4.13, 5.3〜5.5, 5.8, 5.9, 6.1〜6.4, 7.2, 7.4 | 上流の `Component` (P0)・自前の束縛のクリップボード (P1) | State |
| MenuTopmostFilter | `areka-reactor` `reactor_thread/menu.rs` | メニューの最前面の処理から窓を外す | 5.10 | TextWindow の読み口 (P0) | — |
| SpellingGuard | `areka-reactor` `lib_tests.rs` | 上流を綴れる場所を `app.rs` と区画 `window/` に限る | 境界（steering の決まり） | — | — |
| RealRunInfo | areka `reactor/{env,trial}.rs`・`tests/reactor_real_run.rs` | 実機で窓を開いて測る筋書き | 8.4 | InfoFrame (P0) | Batch |
| Docs | `dist/README.txt`・台帳・steering | 説明と台帳 | 8.1〜8.3 | — | — |

### areka（本体）

#### VersionInfo

| Field | Detail |
|-------|--------|
| Intent | 窓の題・上の部分・報告の 1 行・ボタンの文言・全文を組んで `TextWindowDescription` を返す |
| Requirements | 4.2, 4.3, 4.4, 4.5, 4.6, 4.8, 4.9, 4.10, 4.11, 6.5 |

**Responsibilities & Constraints**
- 入力はコンパイル時の定数だけ（版・CPU・2 つのライセンスの文）。ゴースト・席・OS の状態を引数に取らない（4.8・4.9）。
- 版は `env!("CARGO_PKG_VERSION")`（`crates/areka` は `version.workspace = true`）。CPU は `std::env::consts::ARCH` を `x86_64 → x64`・`aarch64 → ARM64` に写し、ほかの値はそのまま出す。
- 本体のライセンスは `include_str!("../../../../LICENSE-MIT")`、第三者のライセンスは `include_str!("../../../../THIRD-PARTY-NOTICES.md")`（どちらもリポジトリの根・作業木の改行は `eol=lf`）。根のファイルは `--target` なしの `cargo about generate` で作るので、zip のファイル（3 つの target に絞る）に載るクレートをすべて含む（4.5）。

**Contracts**: Service [x]

```rust
pub(crate) const TITLE: &str = "areka のバージョン情報";
pub(crate) const REPOSITORY_URL: &str = "https://github.com/ekicyou/areka";

/// `x86_64` → `x64`、`aarch64` → `ARM64`、ほかはそのまま。
pub(crate) fn arch_label(arch: &str) -> &str;
/// 例: `areka 0.4.0 (x64)`
pub(crate) fn report_line(version: &str, arch: &str) -> String;
/// 報告の 1 行・URL・空行・本体のライセンスの全文。
pub(crate) fn header(version: &str, arch: &str, license: &str) -> String;
/// 本番の値で窓の記述を組む。
pub(crate) fn description() -> areka_reactor::TextWindowDescription;
```
- 上の部分の形:
  ```
  areka 0.4.0 (x64)
  https://github.com/ekicyou/areka

  MIT License
  …（LICENSE-MIT の全文）
  ```
- タブの見出し: 「バージョン情報」（上の部分）・「第三者のライセンス」（本文）。
- 写すボタン: 文言「報告の情報を写す」・写す文字列は `report_line`・写した後の表示「写しました」・写せなかったときの表示「写せませんでした」。

#### InfoFrame

| Field | Detail |
|-------|--------|
| Intent | 「情報」サブメニューを作り、「バージョン情報」の動作を土台の状態で振り分ける |
| Requirements | 1.1, 1.3, 1.4, 1.5, 1.6, 1.7, 2.1, 2.2, 4.1, 7.1, 7.5, 7.6, 7.7 |

**Responsibilities & Constraints**
- `info_item` は `ItemBody::Submenu` を返す。見出しは `enabled: true`・名前は `FRAME_CAPTIONS` の `Frame::Info` の行。子は上から「説明書」（今の `readme_item` を移した物・`enabled = readme::is_available(world, ctx.seat)`）と「バージョン情報」（`enabled: true`）。スコープを見ないので、どのキャラクターでも通知領域でも同じ中身になる（1.5・1.6）。
- 「バージョン情報」の動作は、選んだ時点に `ReactorDesk` の状態を読み、`decide` の答えで動く（7.7）。

**Contracts**: Service [x]

```rust
pub(crate) fn info_item(world: &World, ctx: &MenuContext) -> MenuItem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VersionInfoStep {
    /// 窓を開く（起動中は準備ができしだい）。
    Show,
    /// ランタイムの案内（RuntimeMissing・RuntimeTooOld）。
    Guide(UnavailableReason),
    /// 記録だけ（StartFailed・EndedWhileRunning・Stopped・土台の机が無い）。
    Skip(SkipReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SkipReason {
    Unavailable(UnavailableReason),
    Stopped,
    NoReactorDesk,
}

/// `None` は土台の机が無い。
pub(crate) fn decide(state: Option<&FoundationState>) -> VersionInfoStep;

/// 「バージョン情報」の動作の本体（筋書き `info` からも呼ぶ）。
pub(crate) fn show_version_info(world: &mut World);
```
- `Show` → `ReactorDesk::foundation().show_text_window(version_info::description())`。`info!(event = "version_info_requested", state)`。
- `Guide(reason)` → `runtime_guide::open_guide(reason)`（今の案内の項目と同じダイアログ・7.1）。
- `Skip(reason)` → `warn!(event = "version_info_unavailable", reason)`。メッセージボックスも案内も出さない（7.6）。`Stopped` は終わりの途中なので `debug!`。

**Implementation Notes**
- `runtime_guide::guide_action` の閉包の中身（専用のスレッドを起こして尋ねる）を `open_guide(reason: UnavailableReason)` に移し、`guide_action` はそれを呼ぶだけにする。`show_version_info` は `MenuContext` なしで案内を出せ、筋書き `info` からも同じ関数を呼べる。

#### MenuFrames / Captions

**Contracts**: State [x]
- `Frame::Readme` を `Frame::Info` に名前を替える（中身が「情報」になったため）。`ORDER` の 13 番目・`group_of` の群 2 は変えない（1.1・1.2）。
- `FRAME_CAPTIONS` の行: `(Some("inforootbutton.caption"), Frame::Info, "情報")`。
- 子の名前の表を足す:
  ```rust
  /// 「情報」の子の項目名（リソース名, 既定名）。並びは子の並びと同じ。
  pub(crate) const INFO_CHILD_CAPTIONS: [(&str, &str); 2] = [
      ("readmebutton.caption", "説明書"),
      ("firststaffbutton.caption", "バージョン情報"),
  ];
  ```
  `info_frame` はこの表から子の `label`・`caption_resource` を取る。照会・既定名・`&` の扱い・記録は今の道（`query_ids` が子をたどる・`caption_for`）をそのまま通る（2.3・3.3〜3.5）。
- `runtime_guide::add_guide` が先頭の案内の項目に借りる枠を `Frame::Info` にする（働きは変わらない）。

#### KanadeAllowList

- `ALLOWED_RESOURCE_IDS` に `inforootbutton.caption`・`firststaffbutton.caption` を ukadoc の URL の注釈つきで足す（26 名）。冒頭の注釈の数と内訳、凍結のテストの数と文を直す。

### areka-reactor

#### TextWindowApi

| Field | Detail |
|-------|--------|
| Intent | 呼び手が題と文章を渡し、reactor のスレッドに文章の窓を開かせる |
| Requirements | 4.1, 5.1, 5.2, 7.5 |

**Contracts**: Service [x]

```rust
/// 文章の窓の記述。土台は文字列の意味を知らない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWindowDescription {
    /// 窓の題。
    pub title: String,
    /// 1 つ目のタブの見出し。
    pub header_tab: String,
    /// 1 つ目のタブの文章（選んで写せる）。
    pub header: String,
    /// 1 つ目のタブのボタン。
    pub copy: CopyButton,
    /// 2 つ目のタブの見出し。
    pub body_tab: String,
    /// 2 つ目のタブの文章（スクロールして読む・選んで写せる）。
    pub body: String,
}

/// 押すと決まった文字列をクリップボードへ写すボタン。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyButton {
    pub label: String,
    /// 写す文字列。
    pub text: String,
    /// 写せた後にボタンの隣へ出す文言。
    pub done: String,
    /// 写せなかった後にボタンの隣へ出す文言。
    pub failed: String,
}

impl Foundation {
    /// 文章の窓を開く。開いていれば最小化から戻して前へ出す（中身は替えない）。
    /// 結果は返さない。起動中は溜め、使えない・止まったときは送らない。
    pub fn show_text_window(&mut self, window: TextWindowDescription);
}
```
- 線: `Job::ShowTextWindow(Box<TextWindowDescription>)`（`show_text_window` が `Box::new` で包む）。`send_if_open` を通る（`set_icon` と同じ）。帳簿は変えない。
- `run_job` の腕: `Job::ShowTextWindow(window) => app::show_text_window(window)`。`STAGE` は借りない（窓は土台の窓に依らない）。
- 前提: 主スレッドから呼ぶ。後条件: 「起動中」「使える」なら 1 件の仕事が線に載る。不変条件: 文章の窓は reactor 全体で高々 1 つ。

#### ReactorAppWindow

| Field | Detail |
|-------|--------|
| Intent | `ReactorApp` が記述を持ち、上流の宣言で窓を出す |
| Requirements | 4.1, 5.1, 5.2, 5.6, 5.7, 7.2, 7.3, 7.4 |

**Responsibilities & Constraints**
- `ReactorApp` を単位の構造体から `struct ReactorApp { text: Option<Rc<TextWindowDescription>> }` に替える（`create` は `None`）。
- `Message` に `ShowTextWindow(Box<TextWindowDescription>)` を足す。`update` の腕:
  1. `window::text::show_log(window::text::open_hwnd().is_some())` の答えで、`Raised` なら `info!(event = "reactor_text_window_raised")`、`Requested` なら `debug!(event = "reactor_text_window_requested")`。
  2. `window::text::replaces(self.text.as_deref(), &window)` が真のときだけ `self.text = Some(Rc::new(window))`（同じ記述なら `Rc` を替えず、開いている窓へ入力の更新を送らない）。
  - この 2 つの判断は純粋な関数として `window/text.rs` に置き、`window/text_tests.rs` で固定する（`app.rs` に兄弟テストのファイルを足さない）。
  3. `context.show_window(TEXT_WINDOW_KEY)`。上流が「作る」か「戻して前へ出す」かを決める（5.1・5.2）。
- `view` は今のアイコンの宣言に加え、`self.text` が在るときだけ `.window::<TextWindow>(TEXT_WINDOW_KEY, Rc::clone(text))` を宣言する。一度宣言した窓は areka が終わるまで宣言したまま（閉じても次の `show_window` で開ける・7.3）。
- `pub(super) fn show_text_window(window: Box<TextWindowDescription>)`: `request_exit` と同じく `SLOT` の `LocalSender` で `Message::ShowTextWindow` を送る。送れない（入口の外・止まる途中）ときは `error!(event = "reactor_text_window_failed", step = "send")` を残し、窓は開かない（7.2）。
- 止める道は今のまま（`Message::Exit` → `context.exit()`）。上流が窓を閉じるので、`Stage` に文章の窓を足さない（5.7）。

**Contracts**: State [x]

```rust
const TEXT_WINDOW_KEY: &str = "text";

enum Message {
    Exit,
    ShowTextWindow(Box<TextWindowDescription>),
}

struct ReactorApp {
    text: Option<Rc<TextWindowDescription>>,
}

pub(super) fn show_text_window(window: Box<TextWindowDescription>);
```

#### TextWindow

| Field | Detail |
|-------|--------|
| Intent | 上流の `Component` で文章の窓の中身を描き、写し、閉じ、取っ手を控える |
| Requirements | 4.3, 4.7, 4.10, 4.11, 4.12, 4.13, 5.3, 5.4, 5.5, 5.8, 5.9, 6.1〜6.4, 7.2, 7.4 |

**Responsibilities & Constraints**
- `impl windows_reactor::Component for TextWindow`（`Input = Rc<TextWindowDescription>`）。状態は選んでいるタブの番号（`Option<usize>`・開いたときは `Some(0)`）・写した結果 `CopyState { Idle, Done, Failed }`・作った時刻（`open_ms` の起点）。
- `create`: 作った時刻を控え、`context.run_window(|handle| Message::Opened(handle.as_raw() as usize))` を頼む。断られた（`false`）ときは `error!(event = "reactor_text_window_failed", step = "handle")`。窓は開いたままで、メニューの最前面の処理から外せないだけになる。
- `update`:
  - `Opened(raw)`: 自分の取っ手 `own` に持ち、thread_local `OPEN_HWND` にも控え、`info!(event = "reactor_text_window_opened", open_ms, body_bytes)`。焦点は頼まない（開いたときは 1 つ目のタブが出ている）。
  - `TabSelected(index)`: 選んでいるタブの番号を控える（`selected_index` は宣言のたびに当て直されるので、控えないと描き直しで 1 つ目へ戻る）。
  - `Copy`: `copy_to_clipboard(&input.copy.text)` を呼ぶ。成功で `CopyState::Done` と `debug!(event = "reactor_text_window_copied")`、失敗で `CopyState::Failed` と `error!(event = "reactor_text_window_copy_failed", error)`。メッセージボックスは出さない（4.11〜4.13）。
  - `Close`: 先に `forget(own)` で `OPEN_HWND` を消してから `context.close_window()`（閉じる途中に選び直されたとき、`ReactorApp` が `raised` と記録しないため）。断られたら `warn!(event = "reactor_text_window_failed", step = "close")`（閉じるボタンと Alt＋F4 は使える）。
- `view`（上流の部品だけ・6.4 のまず 1 つの文章の形）:
  - 根: `Border::new().on_preview_key_down(RoutedCallback::new(..))`。Esc（`VirtualKey::ESCAPE`）なら `Message::Close` を送って `true`（扱った）、ほかは `false`。同じ受け手を、各タブの中身の根（`ScrollViewer` の直の中身の `Border`）にも付ける。6.2 の実機で、2 つ目のタブの本文に焦点が在るときの Esc が根の受け手に届かなかった（見出しに焦点が在るときは届いた）。上流は `Border` の `PreviewKeyDown` を購読して、受け手の答えを `Handled` に写すだけで、Esc を扱う所は無い（`src/native/generated.rs`・`src/native/winui/objects.rs`）ので、届かないのは WinUI のタブの中身の側の振る舞い。焦点の在る要素により近い `Border` で受ける。外の受け手が先に扱えば `Handled` になり、内の受け手は呼ばれない（1 回の Esc で `Close` は 1 つ）。
  - 中身: ブラウザーと同じ形のタブ `TabView::new().can_reorder_tabs(false).is_add_tab_button_visible(false).selected_index(self.selected).on_selection_changed(..)` に `TabViewItem` を 2 つ（どちらも `is_closable(false)`・`automation_name` に見出しを渡す）。開発者の裁定 2026-12-18「TabView で進めて」（早い測りで上の部分が窓の高さの 7 割を取り、本文が 273px しか見えなかったため）。
    - 1 つ目（見出し `header_tab`）: `ScrollViewer` の中に、Esc の受け手を付けた `Border` で包んだ縦の `StackPanel`＝横の `StackPanel`（`Button::new().content(label).on_click(context.message(Message::Copy))` と結果の `TextBlock`＝`copy_status` の文言）と、上の部分の `TextBlock`（`is_text_selection_enabled(true)`・`text_wrapping(TextWrapping::Wrap)`）。
    - 2 つ目（見出し `body_tab`）: `ScrollViewer::new().content(Border::new().is_tab_stop(true).on_preview_key_down(..).content(TextBlock::new().text(&input.body).is_text_selection_enabled(true).text_wrapping(TextWrapping::Wrap)))`。
    - 余白は上流の `padding`・`margin` で付ける。開いたときは 1 つ目のタブを選ぶ。焦点は WinUI のタブの作法に任せ、自分では動かさない: 見出しをクリックした後は焦点が見出しに在り（←・→ でタブを替える）、Tab を 1 回押すか本文をクリックすると本文の包みに移り、矢印・Page Up／Page Down・Home／End でスクロールできる（6.3・早い測り 2026-12-18 で、選んだときに `request_focus` を頼んでも焦点が見出しに残ることを確かめたため、頼む道は置かない）。選ばれていないタブの中身は、選ぶまで作られない（早い測りで確かめた）。
  - `context.window_frame(&input.title, root)` で題を 1 度だけ宣言する（4.10）。位置・アイコン・色は宣言しない（上流と OS の既定）。
  - 開いたときの大きさは `context.window_visuals(WindowVisuals::new().client_size(CLIENT_WIDTH, CLIENT_HEIGHT))` で 720×640 DIP にする（開発者の裁定 2026-12-18）。OS の既定の大きさでは、ライセンスの全文が約 80 字で折り返し、右に広い空白が残ったため。DIP なので DPI に合わせて大きさが変わる。上流は `client_size` を初めと値が変わったときだけ当てるので、利用者が変えた大きさは描き直しで戻らない。大きさは覚えない。2 つの数は名前つきの定数にし、`text_tests.rs` で固定する。
- `Drop`: `forget(own)` で `OPEN_HWND` を消し、`info!(event = "reactor_text_window_closed")`（7.4）。閉じるボタン・Alt＋F4・この窓だけへの `WM_CLOSE` は、上流の WinUI の `Window` の既定で窓だけが閉じ、上流が部品を落とす（5.3・5.4）。土台の窓と違い、閉鎖要求を `Notice` に回さない。
- ゴーストの席・wintf の ECS・通知領域のアイコンの表に何も足さないので、ゴーストの窓として数えられない（5.8）。タスクバーのボタンと Alt＋Tab は上流の WinUI の `Window` の既定で出る（5.9）。主スレッドと別のスレッドで描くので、キャラクターの描画を止めない（5.5・6.2）。
- 上流の約束を破る呼び方をしない: `window_frame`（題）は `view` で 1 度だけ・`grid_row` は 0 以上・同じ見張り（`on_window_size` など）を重ねない。破ると上流が panic にする。

**Contracts**: State [x]

```rust
#[derive(Clone)]
pub(in crate::reactor_thread) enum Message { Opened(usize), TabSelected(Option<usize>), Copy, Close }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopyState { Idle, Done, Failed }

/// 結果の表示の文言（純粋・兄弟テストで固定）。
fn copy_status(state: CopyState, button: &CopyButton) -> &str;
/// Esc なら真（純粋・兄弟テストで固定）。
fn closes_on(key: VirtualKey) -> bool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::reactor_thread) enum ShowLog { Raised, Requested }
/// 開いている窓の取っ手が在れば Raised（純粋・兄弟テストで固定）。
pub(in crate::reactor_thread) fn show_log(window_open: bool) -> ShowLog;
/// 今の記述が無いか、新しい記述と違えば真（純粋・兄弟テストで固定）。
pub(in crate::reactor_thread) fn replaces(current: Option<&TextWindowDescription>, new: &TextWindowDescription) -> bool;
/// 自前の束縛の WinRT `Clipboard` に文字列を置いて `Flush` する（areka が終わっても残る）。
fn copy_to_clipboard(text: &str) -> windows_core::Result<()>;

/// 取っ手の控え `OPEN_HWND` は、自分が控えた取っ手と同じときだけ消す（純粋・兄弟テストで固定）。
/// 上流は次の窓を作ってから前の窓を落とすことがあり、後の窓の取っ手を前の窓が消さないため。
fn clears(stored: Option<HWND>, own: Option<HWND>) -> bool;
/// `Close` と `Drop` が呼ぶ。`clears` が真のときだけ `OPEN_HWND` を消す。
fn forget(own: Option<HWND>);

/// メニューが最前面の処理と前面の控えから外す、開いている文章の窓の取っ手。
pub(in crate::reactor_thread) fn open_hwnd() -> Option<HWND>;
```

**記録**（`logging.md` の形・前置きは `[window::text::…]`／`[app::…]`）

| event | レベル | 項目 | 要件 |
|---|---|---|---|
| `reactor_text_window_requested` | debug | — | 7.4 |
| `reactor_text_window_opened` | info | `open_ms`（部品を作ってから取っ手が届くまで＝reactor のスレッドの内訳）・`body_bytes` | 6.1, 7.4 |
| `reactor_text_window_raised` | info | — | 5.2, 7.4 |
| `reactor_text_window_closed` | info | — | 7.4 |
| `reactor_text_window_failed` | error／warn | `step`（`send`・`handle`・`close`・`tab`）・`detail`。`tab` は、タブの切り替えの伝言が閉じかけの窓に届いたとき（warn） | 7.2 |
| `reactor_text_window_copied` | debug | — | 4.12 |
| `reactor_text_window_copy_failed` | error | `error` | 4.13 |

**Implementation Notes**
- 本文は `Rc<TextWindowDescription>` で持ち、描き直しのたびに約 170KB を写さない（上流の「`update` と `view` は軽く」）。
- 危うさ: 約 167KB・4,253 行を 1 つの `TextBlock` に入れたときの開く時間・描かれ方・焦点とキー、上流の既定の色の追い方は実機でしか分からない。下の「早い測り」で決める。

#### 塊に分ける形（要件 6.5・条件つき）
- 早い測りで、選んでから版が読めるまでが 1 秒を超える、またはスクロールが止まる・描かれない範囲が出るときだけ作る（6.5）。
- そのときは `TextWindowDescription.body` を `Vec<TextSection>` に替える。`TextSection { heading: String, text: String }`。`version_info` は全文を `about.hbs` の見出し（行頭の `## `・104 個）で区切り、`TextWindow` は塊ごとに上流の `Expander::new().header(heading).content(TextBlock..)`（初めは畳む）を `StackPanel` に並べる。束縛は足さない。
- 切り替えは同じ spec の中で口と使い手を一緒に直す（外の使い手はまだ居ない）。

#### MenuTopmostFilter

- `thread_popups(host)` は、土台の窓に加えて `window::text::open_hwnd()` の窓を数えない。メニューを開くたびに文章の窓が `HWND_TOPMOST` にされることと、記録の矩形が文章の窓になることを防ぐ（5.10）。
- `hold_foreground` と `restore_foreground` の「reactor のスレッドの窓か」の判定から文章の窓を除く。通知領域のアイコンの右クリックの前に前面だった文章の窓を控え、メニューを閉じた後に前面を戻す（重なりの順を開く前のままにする・5.10）。
- メニューで項目を選んで閉じたときは、閉じたその場で前面を戻さず、開く前の前面の窓を前面の控え（`ForegroundHold::keep`）に残す（`restores_on_close(&PartEnd)` が `Selected` だけ偽）。主スレッドは選んだ項目の動作（`act`）の後に `release_foreground` を送り、控えが残っていれば今までどおり戻す。何も選ばずに閉じた・失敗したときは今までどおりその場で戻す。
  - 理由: 前面を戻すのは `Closed` の受け手の中で、主スレッドが選んだ項目を知るより前になる。戻した後の reactor のスレッドは前面のスレッドでないので、上流の `Activate` で開いた・前へ出した文章の窓が前面にならず、ほかの窓の後ろに出た（6.2 の実機）。
  - 順: 動作が文章の窓を頼むと、線には `Job::ShowTextWindow` → `Job::ReleaseForeground` の順に載る。`run_job` は `ShowTextWindow` の腕で `yield_foreground_to_text_window()` を呼び、控えを戻さずに捨ててから `app::show_text_window` を呼ぶ。前面は reactor のスレッドに残り、上流の `Activate` で文章の窓が前面になる。後の `ReleaseForeground` は控えが無いので何もしない。
  - 動作が文章の窓に触れないときは、`ReleaseForeground` が控えた窓へ戻す。メニューの前に文章の窓が前面だったなら、文章の窓へ戻る（5.2 の後の重なりを保つ）。主スレッドの動作が自分の窓へ前面を移したときは、`restore_foreground` の「今の前面が reactor のスレッドの窓か」の判定で戻さない。
  - 記録: 選んで閉じたときの `reactor_part_closed` の `foreground_restored` は `held_for_action`。
  - `Foundation::open` の使い手は、`Selected` を受けたら必ず `release_foreground` を送る。メニューの道（`settle`）と確かめの走り（`TrialRun::tick`）の 2 つ。送らないと控えが次に開くまで残り、前面が戻らない。
- 判定は純粋な関数（例: `is_menu_window(hwnd, host, text)`・`counts_as_reactor_window(on_reactor_thread, hwnd, text)`・`restores_on_close(end)`）に分け、`menu_tests.rs` で固定する。
- クラス名で見分けない（WinUI の版で変わりうる）。上流に窓を見分ける口は無いので、上流の `run_window` が渡す取っ手を使う。

#### SpellingGuard

- `lib_tests.rs` の番人を「`windows_reactor` を綴れるのは `reactor_thread/app.rs` と、区画 `reactor_thread/window/` の下のファイルだけ」に替える（`SPELLING_HOME` を、ファイル 1 つと区画 1 つを持つ形にする）。区画の外の `_tests.rs` でないファイルに `windows_reactor` が在れば赤、`app.rs` と区画の中の `pub` で始まる項目のうち、`pub(super)` でも `pub(in crate::reactor_thread)` でもないものは赤（区画のファイルは `pub(super)` だけでは `reactor_thread` へ届かないので、区画の下から見せるものは `pub(in crate::reactor_thread)`）。番人のテストの名前は `windows_reactor_is_spelled_only_in_app_and_window_area` に替え、赤を作る試験 2 本も合わせる。
- 区画にする理由: 後の窓（設定の窓・説明書の窓）は区画の下に部品のファイルを足すだけで済み、番人のテスト・`tech.md`・`structure.md` を窓ごとに直さない（保守の手間を下げる・設計の討議 2026-12-18）。`app.rs` は `Application` の宣言だけに保つ（上流の「アプリを部品に分ける」作法）。`reactor_thread/` 全体へは広げない（`menu.rs`・`host.rs` の自前の束縛と混ぜない）。

### 確かめの走り

#### RealRunInfo

**Contracts**: Batch [x]
- 起こし方: `AREKA_REACTOR_TRIAL=info:0,0`（綴りは今の `名前:x,y`・点は使わない）。`env.rs` の `TrialScenario` に `Info` を足す。
- 中身: `trial.rs` が、土台が「使える」になった後に `info_frame::show_version_info` を 1 回呼び、1 秒後にもう 1 回呼ぶ（2 回目は前へ出す道）。メニューの状態機械には入れない。
- `reactor_real_run.rs` に試験を 2 本足す（排他テストの机・`AREKA_REACTOR_REAL_RUN`）:
  1. 開く・前へ出す・閉鎖要求: `reactor_text_window_opened`（`open_ms` を証拠に残す）と `raised` を待つ → 題「areka のバージョン情報」の窓へ `PostMessageW(WM_CLOSE)` → `reactor_text_window_closed` が出て、areka が動き続け、土台の窓が残る。
  2. 開いたまま終わる: 窓が開いた後に `real-run-kit` の `close` で areka を閉じる → 終了コード 0・プロセスが残らない・`STOP_LIMIT` の中で終わる。
- スクロールの様子と 1 秒の上限は、同じ筋書きで開いた窓を目で見て測る（画面の操作で確かめる）。結果は日付つきで `research.md` の測りの記録へ書く（8.4）。

## Error Handling

### Error Strategy
- areka の側で窓を上流に渡す前に確かめられる失敗（土台の状態・机の有無・入口の送り口の有無）は、`decide` と `app::show_text_window` で受けて `warn!`／`error!` を 1 件残し、panic を起こさない（7.2・7.6）。
- 部品の中の areka の側の呼び出し（`run_window`・`close_window`・伝言の送り・クリップボード）は戻り値で受けて記録する。`unwrap`・`expect` を書かない。
- 上流の中の失敗（宣言した窓を作る・前へ出す・閉じる、取っ手を取る）は上流の `drain` の中で panic になり、プロセスが止まる。areka はこれを繕わず、`tech.md` の「上流に頼る所」に足して版上げのたびに読み直す。要件 7.2 はこの形に直した（設計の討議 2026-12-18）。
- メッセージボックスを新しく作らない。

### Error Categories and Responses

| 起きること | 受ける所 | 応じ方 |
|---|---|---|
| ランタイムが無い・古い | `decide` | 今の案内のダイアログ（7.1） |
| 起動に失敗・途中で終わった・机が無い | `decide` | `version_info_unavailable` を `warn!`（7.6） |
| 止まった（areka の終わりの途中） | `decide` | `version_info_unavailable` を `debug!` |
| 起動中に選んだ | `Foundation::send_if_open` | 線に溜めて準備ができしだい開く（7.5） |
| 入口の送り口が無い（入口の外・止まる途中） | `app::show_text_window` | `reactor_text_window_failed`（`step = "send"`）・次に選んだらもう一度（7.2・7.3） |
| 取っ手を頼めない | `TextWindow::create` | `reactor_text_window_failed`（`step = "handle"`）・窓は開いたまま |
| タブの切り替えの伝言が閉じかけの窓に届く | `TextWindow::view` | `warn!`（`step = "tab"`）・窓は閉じる途中なので何もしない |
| Esc で閉じるのを頼めない | `TextWindow::update` | `warn!`（`step = "close"`）・閉じるボタンと Alt＋F4 は使える |
| クリップボードが他のアプリに掴まれている | `TextWindow::update` | `reactor_text_window_copy_failed`・「写せませんでした」（4.13） |
| 上流の中で窓を作る・前へ出す・閉じるのに失敗 | 上流の `drain` | 上流の panic（上流に頼る所・要件 7.2 の後半） |

### Monitoring
- 実機の試験は上の記録の行を字面で読む。要件 6.1 の「選んでから版が読めるまで」は、主スレッドの `version_info_requested` の記録の時刻から `reactor_text_window_opened` の記録の時刻までの差で読む（メニューが閉じた後の主スレッドの時間と線を渡る待ちを含む）。`open_ms` はそのうち reactor のスレッドの分の内訳。最初の絵が出るまでの残りは目で見る確かめで補い、1 秒の判定は両方を合わせて測りの記録へ書く（8.4）。

## Testing Strategy

### 決定論のテスト（要件 8.5）
- `menu/plan_tests.rs`・`captions_tests.rs`: 最上位の並びが 15 で 13 番目が `Frame::Info`・群 2 が単独・最上位に「説明書」が無い（1.1・1.2）。
- `menu/info_frame_tests.rs`: 子の並び「説明書」→「バージョン情報」・見出しは常に選べる・説明書が無いと子だけ灰色・スコープ 0 と 1 で同じ中身（1.3〜1.5・2.2）。`decide` の全ての腕（`Starting`・`Usable` → `Show`、`RuntimeMissing`・`RuntimeTooOld` → `Guide`、`StartFailed`・`EndedWhileRunning`・`Stopped`・`None` → `Skip`）（7.1・7.5〜7.7）。
- `menu/captions_tests.rs`: 「情報」の見出しと子の項目名が値・空・失敗のそれぞれで決まる・`&` が通る・`INFO_CHILD_CAPTIONS` の名前が kanade の許可表に在る（2.3・3.1〜3.5）。
- `menu/version_info_tests.rs`: `arch_label` の写し・`report_line` が `areka {版} ({CPU})`・`header` の並び（1 行目が報告の行・URL・本体のライセンスの全文）と、OS・ランタイムの語を含まない・題が固定・`body` が根の `THIRD-PARTY-NOTICES.md` を読み直した中身と同じ・CR を含まない・`copy` の 4 つの文言（4.2〜4.6・4.9〜4.13）。
- `areka-kanade` の凍結のテスト: 許可表が 26 名。
- `areka-reactor` の `foundation_tests.rs`: `show_text_window` が「起動中」で溜まり「使える」の後に送られる・「使えない」「止まった」で線に載らない（7.5）。
- `reactor_thread/window/text_tests.rs`: `copy_status` の 3 つの答え・`closes_on` が Esc だけ真・`show_log` の 2 つの答え・`replaces` が「無い」「違う」で真・「同じ」で偽・開いたときの大きさが 720×640 DIP（4.12・4.13・5.2・5.3・7.4）。
- 記録の読み方: 閉じるボタン・Alt＋F4 で閉じる途中（上流が部品を落とす前）に選び直すと、`raised` が残った後に `opened` が出ることがある。実機の試験は `opened` の有無を窓が作られた事実として読む。
- `reactor_thread/menu_tests.rs`: 文章の窓をメニューの窓に数えない・前面の控えの相手にする・閉じた後に前面を戻す相手にする（5.10）。選んで閉じたときだけ前面を控えに残す・控えた窓は動作の後の戻しで戻る・開く前の前面が無ければ何も控えない（4.1・5.2）。
- `menu/reactor_show_poll_tests.rs`: 選んだ項目の動作の後に前面の戻しを 1 回送る・窓が消えた後の選択でも送る・何も選ばずに閉じたときは送らない（4.1・5.2）。
- `lib_tests.rs`: 新しい型が `Send + 'static`。上流の綴りが `app.rs` と区画 `window/` の外に無い・外の綴りは赤・`app.rs` と区画の中の、`pub(super)` と `pub(in crate::reactor_thread)` のどちらでもない `pub` は赤。

### 実機の試験（排他テストの机・`AREKA_REACTOR_REAL_RUN`）
- 筋書き `info` の 2 本（上の RealRunInfo）。開く・前へ出す・閉鎖要求で窓だけ閉じる・開いたまま終わる（4.1・5.2・5.4・5.7・7.4）。
- 目で見る確かめ（記録へ残す）: 1 秒以内に版が読める・ホイール／バー／キーでスクロールできる・選んで Ctrl＋A／Ctrl＋C で写せる・写すボタンで 1 行が写り「写しました」が出る・Esc／Alt＋F4 で閉じる・メニューを開いても文章の窓が最前面にならない・タスクバーと Alt＋Tab に出る・areka の動いている途中で Windows のライト／ダークを切り替えてから開いても字と下地と題の帯が読める色になる（4.7・4.11・4.12・5.3・5.9・5.10・6.1・6.3）。

### Performance
- 上限: 選んでから 1 秒以内に上の部分の版が読める（6.1）。記録の時刻の差（上の Monitoring）と目で見た時間の両方を測りの記録へ残す。

### 形を決める早い測り（タスクの順）
- 本文の形と色の扱いは、写すボタン・メニューの最前面の処理・実機の試験を作る前に決める。筋書き `info` で開くには口・`version_info`・分かれ道が要るので、タスクの順は「口と `ReactorApp` の宣言と `TextWindow` の骨組み（本文の部品 1 つ）・`version_info`・分かれ道・筋書き `info` を一通り作る → 実機で本物の約 167KB を入れて測る → 既定と違う形を選んだら、同じタスクで `TextWindow`・`body` の型・`version_info` とその兄弟テストをその場で直す → 残りを作る」とする。
- 本文の形の候補（どれも上流の部品だけ）: ⑴ `ScrollViewer` ＋焦点を置く `Border` ＋選べる `TextBlock`（既定）、⑵ 読むだけの `TextBox`（`is_read_only(true)`・`accepts_return(true)`・`text_wrapping`・`ElementRef<TextBox>` に焦点）、⑶ 「塊に分ける形」（`Expander`）。
- 測る項目: 選んでから版が読めるまでの時間・最後の行まで描かれるか・ホイールとキー（矢印・Page Up／Page Down・Home／End）でスクロールできるか・マウスと Ctrl＋A／Ctrl＋C で選んで写せるか・Windows のライト／ダークを動いている途中で切り替えた後に開いた窓の色。
- 色が合わないときだけ、`view` で `context.window_visuals(WindowVisuals::new().theme(..))` を宣言し、開くときの Windows の色（`host.rs` の `theme_from_registry` を `pub(super)` にして読む）を渡す。上流の口だけで直る。
- 結果は日付つきで `research.md` の測りの記録へ書く。`tasks.md` は測りのタスクの中で形を選んで直す形にし、選んだ形ごとの別のタスクを並べない。

## Integration & Migration Notes
- `dist/README.txt` の 3 か所は 2026-12-24（`user-manual-book` の開始）より前に着地させる。間に合わないときは行を書かず、書く中身を `user-manual-book` の brief へ渡す（同じウェーブの約束）。
- 網羅台帳の 3 行を書き換えた後、`cargo run -p ukadoc-survey -- report`・`report-summary`・`check` を通す。
- `areka-reactor.txt` を直した後、`cargo run -p tool-bindings` で束縛を作り直し、`cargo run -p tool-bindings -- --check` と x64／arm64 の `cargo check` を通す。
- `tech.md` の「上流に頼る所」に足す項: 宣言した窓を作る・前へ出す・閉じる・取っ手を取る失敗は上流の `drain` の中の panic でプロセスが止まる／通知領域のアイコンを宣言しているあいだは窓を全部閉じても上流は終わらない／`show_window` は宣言の後に処理される／`window_frame` は題を 1 度だけ宣言する／`WindowTheme::System` の下地は上流が `ThemeResource` で当てる／`run_window` は開いている窓の取っ手を渡す。
