# Research & Gap Analysis: version-info-menu

> 調べた日: 2026-12-18（作業木 `claude/kiro-start-version-info-menu-ec8f78`・main `f97e66763` の上）。
> 対象: `requirements.md`（未承認）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`）と、今のコード。
> この文書は判断の材料と選択肢を並べる。どれを採るかは要件の討議と設計で決める。

## 1. 要点

- メニューの側は、今の作りの延長で足りる。`Frame::Readme` を「情報」の枠（サブメニュー）に置き換えれば最上位の数は 15 のまま保たれ、`ItemBody::Submenu`・子の `caption_resource` の照会・Win32 と WinUI3 の両方の描き方はもう在る。触るファイルは多い（`Frame::Readme` を名指すファイルが 22 個・うちテストが 18 個）。
- 窓の側は、areka-reactor にまだ何も無い。窓を開く口・閉じる口・前へ出す口・文章の部品を新しく作る。作り方は「上流の `ApplicationView::window`＋`show_window`」と「メニューと同じ自前の束縛」の 2 案で、どちらにも要件と食い違う所がある（3 章）。
- **第三者のライセンスの全文は、今のままでは配布物と一致しない（実測）**。リポジトリの根のファイル（`--target` なしで作る）は 4,253 行・267 個の MIT のクレートを載せ、`tools/package.ps1` が zip に入れるファイル（3 つの `--target` で作る）は 4,066 行・250 個で、wasm・linux・wasi などの 17 クレートが違う。改行も違う（生成物は CR を 67 個含み、コミット済みの根のファイルは `eol=lf` で 0 個）。要件 4.5 を満たすには、作り方をそろえる手当てと改行を無視した比べ方が要る（4 章）。
- 今の reactor のスレッドのメニューは「このスレッドの見えている最上位の窓」を全部メニューの窓とみなして最前面に上げる（`menu.rs` の `thread_popups`・`raise_topmost`）。同じスレッドにバージョン情報の窓が開いていると、メニューを開くたびにその窓が常に最前面の窓になる。どちらの作り方でも直す所になる。
- ukadoc と SSP のヘルプを引き直すと、要件の仮定 A1（並び）と A2（相方側にも出す）は SSP と逆になる。SSP の「情報」はさくら側のメニューにだけ出て、並びは「SSPについて」（`firststaffbutton.caption`）が「キャラクタについて」（`readmebutton.caption`）より上にある。

## 2. 今のコードの在りか

### 2.1 メニュー（`crates/areka/src/menu/`）

| 物 | 在りか | 今の形 |
|---|---|---|
| 枠と並び | `mod.rs` の `Frame`（15 種）と `Frame::ORDER` | `Frame::Readme` は 13 番目（⑪）。注釈「①・①'・①''・②〜⑬」は直してある（brief の「見つけた穴」は解消済み） |
| 登記 | `mod.rs` の `wire_menu` | 本体が `Frame::Readme`（`readme_item`）と `Frame::Close` を自分で登記する |
| 区切り線の群 | `plan.rs` の `group_of` | `Frame::Readme => 2` で単独の群 |
| 項目名 | `captions.rs` の `FRAME_CAPTIONS` | 枠ごとに 1 行（リソース名・枠・既定名）。子の項目の名前は表に無く、子の `MenuItem.caption_resource` に直に書く形が使える（`collect_caption_resources` が子もたどる） |
| `&` の扱い | `plan.rs` の `caption_for`・`describe.rs` | リソースの値は `&` をアクセスキーとしてそのまま通し、既定名は `&&` に逃がす。要件 3.4 は今の道に乗れば満たされる |
| サブメニュー | `ItemBody::Submenu` → `PlanEntry::Submenu` → WinUI3 の `MenuFlyoutSubItem`／Win32 | 見出しの `enabled` と子の `enabled` は別々に持てる（要件 1.4・2.2 は今の型で書ける） |
| 案内の項目 | `runtime_guide.rs` の `add_guide`・`guide_action(reason)` | `guide_action` は `MenuAction` を返すので、「バージョン情報」の動作からそのまま呼べる。`add_guide` は先頭の項目の枠に `Frame::Readme` を借りているので、枠を消すと直す所になる |
| 分かれ道 | `reactor_show.rs` の `route`・`fall_back` | 案内を足すのは `RuntimeMissing`・`RuntimeTooOld` のときだけ（`guide_wanted`） |
| 通知領域から開く | `tray_open.rs` → `trigger::ask` | キャラクターの右クリックと同じ登記の写しを使うので、「情報」は手を入れずに出る（要件 1.6） |

### 2.2 土台（`crates/areka-reactor/`）

- 公開の口（`api.rs`）: 部品は `PartDescription::Menu` だけ。開く口 `Foundation::open(at, part) -> PendingOutcome` は「結果をちょうど 1 回返す」帳簿（`ledger.rs`）に乗る形で、開きっぱなしの窓は想定していない。結果を待たない知らせは `Notice`（`IconActivated`・`IconMenu`・`CloseRequested { window: HiddenWindow }`）が在り、呼び手は `crates/areka/src/reactor/icon_actions.rs` の `dispatch` が振り分ける。
- 線（`bridge.rs`）: `Job` は `Open`・`Close`・`SetIcon`・`RemoveIcon`・`ClearIcons`・`ReleaseForeground`・`Stop`。`SetIcon` のような「結果を待たない仕事」の形が窓を開く口の先例になる。
- reactor のスレッド（`reactor_thread/mod.rs`）: `Stage { menu, host }` を thread_local に持ち、`shut_down` → `close_stage` が `drop_stage` → `app::request_exit` の順に畳む。窓を足すなら `Stage` に持たせ、畳む順に入れる。
- 上流を綴れる所: `reactor_thread/app.rs` だけ（`lib_tests.rs` の `windows_reactor_is_spelled_only_in_app_rs`。`_tests.rs` は除外・`app.rs` の中は `pub(super)` だけ許す）。steering の `tech.md`・`structure.md` にも同じ決まりが書いてある。
- 土台の窓の閉鎖要求: `host.rs` の `host_window_proc` は `WM_CLOSE` を受け流して `notify_close_requested(HiddenWindow::Host)` を送り、呼び手は `on_taskbar_close` で areka を終わらせる。brief の `close_target` は消えていて、brief の追記（12-18）のとおり。
- 束縛: `crates/tool-bindings/src/areka-reactor.txt` に WinUI の名前は menu と土台の窓の分だけ在る（`TextBlock`・`ScrollViewer`・`Window`・キーの受け口は無い）。

### 2.3 版・ライセンス・資源

- 版: `crates/areka` は `version.workspace = true`、根の `Cargo.toml` は `version = "0.3.0"`。前例は `panic_report.rs` の `env!("CARGO_PKG_VERSION")`。要件 4.4 は追加の手作業なしで満たせる。
- CPU の種別: `std::env::consts::ARCH`（`x86_64`／`aarch64`）を `x64`／`ARM64` に写す純粋な関数で足りる。
- 埋め込み: `crates/areka` は `publish = false` なので、根の `LICENSE-MIT`・`THIRD-PARTY-NOTICES.md` を `include_str!("../../../…")` で読める（`include_bytes!("../../icon/tray.ico")` と、テストの `include_str!("../../../../dist/README.txt")` が前例）。exe は約 168KB 増える。
- 照会の許可表: `crates/areka-kanade/src/schedule/resources.rs` の `ALLOWED_RESOURCE_IDS`（24 名）に 2 名を足す。注釈「24 名」の数え・内訳の文も直す。`captions_tests.rs` の `unqueried_resources_are_absent_from_the_real_allow_table` は `FRAME_CAPTIONS` の名前が許可表に在ることを確かめているので、子の名前（`firststaffbutton.caption`）を表の外に持つなら、同じ確かめを子にも足す。
- 台帳: `doc/ukadoc-coverage/ledger/shiori.toml` の 2 行は `status = "vocabulary-only"`・`owner = ""`。実装済みの書き方の手本は `readmebutton.caption` の行（`status = "implemented"`・`owner`・note に「壊れ方: 無い」）。

### 2.4 ukadoc と SSP

- `inforootbutton.caption`: 「情報の名称」（対応: SSP）。
- `firststaffbutton.caption`: 「バージョン情報の名称」（対応: Materia／SSP／CROW）。
- `readmebutton.caption`: 「キャラクタについての名称」（対応: Materia／SSP）。areka はこの名前を「説明書」（ゴーストの説明書）に使っていて、意味は合っている。
- SSP のヘルプ「情報メニュー」（`ssphelp:about/information`）:
  - 「情報メニューはさくら側（メインキャラクター）の右クリックメニューにだけ」出て、うにゅう側には出ない。通知領域のアイコンの右クリックでも同じメニューが開く。
  - 並びは「SSPについて」→「キャラクタについて」→「キャラクタの利用条件」→「説明書」（SSP のヘルプ）→…。
  - 「SSPについて」は版・動作環境などを「文字だけのウインドウ」に出し、左下に URL がある。
  - 「すでに開いている時は、新しく開かず、そのウインドウが前面に出ます」（AI グラフの項）。要件 5.2 と同じ振る舞い。
  - 情報メニューの項目は、ゴーストの状態にかかわらず選べる（要件 1.4 と合う）。

## 3. 窓の作り方の比較（要件 4・5・7）

### 3.1 上流（`windows-reactor` 0.101.0）が持つ口

ソース（`c:\rust\cargo\registry\src\…\windows-reactor-0.101.0\src\application.rs`・`native/app/application.rs`）で確かめた。

- `ApplicationView::window::<C: Component>(key, input)` で窓を宣言し、`ApplicationContext::show_window(key)` で開く。宣言だけでは開かない。「Opens, restores, or activates the declared window without creating duplicate instances」——開いていれば最小化から戻して前へ出す（`restore_and_activate`）。要件 5.1・5.2 がそのまま当たる。
- 窓を閉じると部品の状態は捨てられ、次の `show_window` で作り直される。開いている窓には `input` の更新が届く。
- `context.exit()` は窓・メニュー・アイコンを全部閉じる。areka の `ReactorApp` は止めるときに `Message::Exit` → `context.exit()` を呼ぶので、要件 5.7 の「areka の終わりで閉じる」は今の畳む道に乗る。
- アプリは「窓もアイコンも無くなったとき」に自分から終わる。areka は上流のアイコンを毎回宣言している（`view` の `notify_icon(ICON_KEY, …)`・画面からは隠す）ので、窓を閉じても土台は終わらない。
- 窓の題・大きさ・最小の大きさは `WindowPolicy`、部品は `TextBlock`（`is_text_selection_enabled`・`font_family`・`text_wrapping`）・`RichTextBlock`・`TextBox`（`is_read_only`・`accepts_return`）・`ScrollViewer`・`ItemsRepeater`・`ListView`・`Expander` が在る。キーは `Border::on_key_up` が在り、`ComponentContext::close_window()` で自分の窓を閉じられる（Esc で閉じる形を組める見込み）。
- 失敗の扱い: `drain` の中の `open_component_window(…).unwrap()` のように、上流は窓を作る失敗を `unwrap` で panic にする。tech.md の「上流に頼る所」のとおり、呼び戻しの中の panic はプロセスごと止まる。**要件 7.2（開けなくても記録だけ残して areka を動かし続ける）と食い違う**。

### 3.2 選択肢

**案 A: 上流の口（`ApplicationView::window`）**

- 作る物: `app.rs` の `Message` に「窓を出す」を足し、`ReactorApp` が題と文章を状態に持って `view` で窓を宣言し、`update` で `show_window` を呼ぶ。窓の中身（`Component` の実装と `View` の木）も `windows_reactor` を綴るので、`app.rs` に置くか、番人の決まりを広げて別のファイル（例 `reactor_thread/text_window.rs`）を許す。
- 良い所: 重ねて開かない・戻して前へ出す・終わりで閉じる・題・テーマ・DPI・タスクバーのボタン・Alt＋Tab が上流の WinUI の `Window` で揃う。コードが少ない。後の `reactor-settings-window` も同じ宣言の形に乗れる。
- 悪い所: 失敗が panic でプロセスが止まる（要件 7.2）。番人のテストと steering の文（「`app.rs` の 1 ファイルだけ」）を変えるか、`app.rs` が大きくなる。上流はプレビューで、版を上げるたびに窓の口も「上流に頼る所」の確かめに足すことになる。窓が閉じたことを呼び手へ返す口は上流に無く、要るなら部品の `Drop` などで自分で作る。

**案 B: 自前の束縛（メニューと同じ）**

- 作る物: `host.rs` と同じ形で Win32 の窓（`WS_OVERLAPPEDWINDOW`・`WS_EX_APPWINDOW`）＋`DesktopWindowXamlSource` を作り、`ScrollViewer`・`TextBlock`（または読むだけの `TextBox`）を自分の束縛で組む。`areka-reactor.txt` に名前を足して `cargo run -p tool-bindings` で作り直す。窓の手続きは自分の `WM_CLOSE` で自分だけを壊し、Esc・最小化から戻す・前へ出す・DPI の変化・テーマを自分で書く。
- 良い所: 失敗を `Result` で受けて記録に残せる（要件 7.2・7.3）。番人の決まりを変えない。窓の閉じた知らせを `Notice` に腕を足して返す形が書きやすい。
- 悪い所: 作る量が多い（窓の型・題・大きさ・DPI・テーマ・キー・前へ出す）。後の設定の窓も同じ物を作り直すか共有する形を先に決めることになる。

**案 C: 混ぜる**

- 窓の管理（宣言・`show_window`・終わり）は上流、中身の部品だけ自前の束縛で入れる、のような分け方。上流の `run_window`（窓の生の取っ手を借りる口）や `WindowHandle::as_raw` で取っ手を得て、自前の物を載せる道がある。panic の問題は残るので、上流が失敗しうる所（窓を作る段）を前もって確かめる手当ての範囲を設計で調べる。

### 3.3 どちらの案でも要る手当て

- **メニューの「最前面へ上げる」の巻き込み**: `menu.rs` の `on_opened` は `thread_popups(host)`（reactor のスレッドの見えている最上位の窓で、土台の窓でない物を全部）を `raise_topmost` で `HWND_TOPMOST` にし、`largest` で一番大きい矩形を記録する。バージョン情報の窓が開いていると、その窓が最前面の窓になり、記録の矩形もその窓になる。メニューの窓の見分け方を変える（窓の型・クラス名で絞る、窓の取っ手を除く）必要がある。
- **前面の控え**: `is_reactor_window` は「reactor のスレッドの窓なら控えない」。バージョン情報の窓が前面にある時に通知領域からメニューを開くと控えが取られず、閉じた後に前面を戻さない。困るかどうかは実機で見る。
- **前面へ出せるか**: 「バージョン情報」を選ぶのは主スレッドのメニューの結果で、窓を出すのは reactor のスレッド。Windows の前面の制限で `SetForegroundWindow`（上流の `restore_and_activate` も含む）が断られ、タスクバーが点滅するだけになる場合がある。要件 5.2 の「最前面へ出す」を実機で確かめる（Research Needed）。
- **閉鎖要求**: 新しい窓が自分の `WM_CLOSE` で自分だけを閉じる形はどちらの案でも作れる（案 A は WinUI の `Window` の既定、案 B は自前の窓の手続き）。ただし `/F` なしの `taskkill` はプロセスの最上位の窓全部に `WM_CLOSE` を送るので、土台の窓・受ける窓・タスクバーのボタンの窓からも areka の終わりが始まる。要件 5.4 を「この窓だけに届いた閉鎖要求」と読むか、「`taskkill` で areka が終わるときも窓は止めない」と読むかで試し方が変わる（6 章の議題 6）。
- **窓が閉じたことを呼び手へ返すか**: 要件 7.4 の記録は areka-reactor の中で残せる。呼び手が窓の在否を知る必要は今の要件に無い（重ねて開かないのは reactor の側で決められる）。`Notice` に腕を足すかどうかは、後の `reactor-settings-window`（値を返す窓）の要るものと合わせて決める。
- **土台が「起動中」のとき**: 帳簿は `Starting` でも仕事を受け付ける。起動の 10 秒の間に「バージョン情報」を選んだときに窓を待たせて出すのか、案内を出すのかは要件に無い。
- **土台が使えない理由がランタイム以外のとき**: `StartFailed`・`EndedWhileRunning` では `guide_wanted` が偽になり、案内は出ない。要件 7.1 は「WinUI3 で描けない状態」をランタイムの在否で定めているので、この 2 つのときに選んだら何が起きるか（記録だけか、案内か）が決まっていない。
- **WinUI3 のメニューが出せず Win32 に逃げたとき**（`DisplayFailed`）: 土台は「使える」のまま Win32 のメニューが出る。このときの「バージョン情報」は窓を開く（要件 4.1 の条件は満たす）。動作はメニューの道でなく、選んだ時の土台の状態で分ける必要がある。

## 4. 第三者のライセンスの全文と配布物の一致（要件 4.5）

### 4.1 測った結果（2026-12-18・cargo-about 0.9.3・作業木の `Cargo.lock`）

| ファイル | 作り方 | 行 | バイト | MIT のクレート | CR |
|---|---|---|---|---|---|
| 根のコミット済み `THIRD-PARTY-NOTICES.md` | `tools/test-all.ps1 -License`（`cargo about generate --workspace about.hbs`） | 4,253 | 166,743 | 267 | 0 |
| 同じ作り方で今作り直した物 | 同上 | 4,253 | 166,810 | 267 | 67 |
| zip に入る物（`tools/package.ps1` と同じ引数） | `--locked --workspace --target x86_64-pc-windows-msvc --target aarch64-pc-windows-msvc --target i686-pc-windows-msvc` | 4,066 | 160,857 | 250 | 67 |

- 根のファイルは作り直しても CR のほかは同じで、今は古くない。
- 根にだけ在る 17 クレート: `byteorder`・`hash32`・`heapless`・`hermit-abi`・`js-sys`・`libc`・`linux-raw-sys`・`portable-atomic`・`portable-atomic-util`・`r-efi`・`stable_deref_trait`・`wasi`・`wasm-bindgen`（と `-macro`・`-macro-support`・`-shared`）・`web-task`。`--target` なしの cargo-about はすべての target の依存を数える。
- CR 67 個は `vcpkg 0.2.15` のライセンスの文（元のファイルが CRLF）。根のファイルは `.gitattributes` の `* text=auto eol=lf` で LF にそろえて登録されるので、作業木と exe に埋め込む物は CR 0 になる。zip の物は CR を持つ。

### 4.2 選択肢

- **案 1: 全体テストの作り方を梱包とそろえる**: `tools/test-all.ps1` の `cargo about generate` に `package.ps1` と同じ `--target` の列を渡す（列は 1 か所に置いて両方が読むのが望ましい）。根のファイルは 17 クレート減る。zip の中身は変わらない（境界の「zip のファイルを変えない」に触れない）。
- **案 2: 梱包の段で比べて止める**: `package.ps1` の 'generate third-party notices' の後に、作った物と根のファイルを改行（CRLF→LF）をそろえて比べ、違えば止める段を足す。`-SelfTest`（`tools/package.selftest.ps1`）の判定の関数にも足す。案 1 なしでは今すぐ赤になる。
- **案 3: 梱包が根のファイルを写す**: zip に入れる物を作り直さず根のファイルを写す。zip の中身が変わる（今より 17 クレート多い、または案 1 と合わせれば CR が消える）ので、境界の「zip のファイルを変えない」との関係を討議で決める。
- **案 4: 窓で出す前に正規化する**: どの案でも、exe に入る物（LF）と zip の物（CR あり）はバイトで同じにならない。要件 4.5 の「同じ中身」を「改行をそろえて同じ」と定めるか、生成物の改行を LF に直してから zip に入れるか（zip の中身が変わる）を決める。
- 組み立ての時点（`build.rs`）で cargo-about を回す案は、依存を足さない決まりと、cargo-about が組み立ての道具でない点で取りにくい。
- 決定論テストでできる確かめ: exe に埋め込む文字列が根のファイルと同じであること（`include_str!` なので自明）・根のファイルが「`package.ps1` と同じ引数で作った物」と同じであること（後者は cargo-about が要り、全体テストの `-License` の段に置くのが自然）。

## 5. 要件と今のコードの対応（Requirement-to-Asset Map）

印: **Missing**＝無い・作る、**Constraint**＝今の決まりが縛る、**Unknown**＝調べが要る、**Reuse**＝今の物で足りる。

| 要件 | 今の物 | 差 |
|---|---|---|
| 1.1〜1.3 情報の枠・並び・15 のまま | `Frame`・`ORDER`・`group_of`・`ItemBody::Submenu` | **Reuse**＋`Frame::Readme` を情報の枠へ置き換える。名指すファイル 22 個（うちテスト 18 個：`captions_tests`・`plan_tests`・`mod_registry_tests`・`mod_wiring_tests`・`trigger_*_tests`・`reactor_show_*_tests`・`runtime_guide_tests`・`tray_open_tests`・`icon_actions_tests`・`session_tests/ghost_session_{restart,switch}_tests` ほか）を直す |
| 1.4 見出しを灰色にしない | `PlanEntry::Submenu.enabled` | **Reuse** |
| 1.5 どのキャラクターにも出す | 登記は席ごとでスコープを見ない | **Reuse**（ただし SSP はさくら側だけ。6 章の議題 4） |
| 1.6 通知領域 | `tray_open.rs` | **Reuse** |
| 1.7 Win32 にも出す | `win32.rs` のサブメニュー | **Reuse** |
| 2.1〜2.3 説明書の移し替え | `readme_item`・`open_readme`・`readme::is_available` | **Reuse**。子の項目にそのまま移す |
| 3.1〜3.5 2 つのリソース | `FRAME_CAPTIONS`・`ALLOWED_RESOURCE_IDS`・`caption_for` | **Missing**: 許可表に 2 名・表に情報の行・子の `caption_resource`。`&` と既定名と記録は今の道で済む |
| 4.1 窓を開く | 無い | **Missing**: 窓の口・窓・部品（3 章） |
| 4.2 版・CPU・本体のライセンス・URL | `env!("CARGO_PKG_VERSION")`・`consts::ARCH`・`LICENSE-MIT` | **Missing**（組み立ての純粋な関数）。部品は少ない |
| 4.3 全文を字のまま | 無い | **Missing**＋**Unknown**（大きな文章の描き方・6.4） |
| 4.4 版は手で直さない | `version.workspace = true` | **Reuse** |
| 4.5 zip と同じ中身 | 根と zip の作り方が違う | **Constraint**（4 章・今は一致しない） |
| 4.6 隣のファイルを探さない | `include_str!` の前例 | **Reuse** |
| 4.7 選んで写せる | 無い | **Unknown**: `TextBlock` の選択はマウスと Ctrl+A／Ctrl+C。Shift＋矢印の選択は読むだけの `TextBox` でないと効かない見込み |
| 4.8〜4.10 中身と題 | 無い | **Missing**（呼び手が渡す固定の文言） |
| 5.1〜5.2 1 つ・前へ出す | 上流の `show_window` | 案 A なら **Reuse**、案 B なら **Missing**。前面の制限は **Unknown** |
| 5.3 閉じるボタン・Alt＋F4・Esc | 無い | **Missing**（Esc のキーの受け口） |
| 5.4 閉鎖要求 | `host_window_proc` は土台の窓だけ | **Missing**＋解釈の **Unknown**（3.3） |
| 5.5〜5.6 ゴーストに影響しない | reactor は別スレッド | **Reuse**（主スレッドで重い仕事をしない限り） |
| 5.7 終わりで閉じる | `close_stage`・`context.exit()` | **Reuse**＋窓を `Stage` の畳む順に入れる |
| 5.8 ゴーストの窓として数えない | wintf の ECS の外 | **Reuse**。ただし `menu.rs` の `thread_popups` が巻き込む（**Constraint**） |
| 5.9 タスクバー・Alt＋Tab | 上流の `Window` は既定で出る | 案 A は **Reuse**、案 B は `WS_EX_APPWINDOW` で作る |
| 6.1 1 秒以内 | 無い | **Unknown**（XAML の窓の初回の作り・4,000 行の配置の時間） |
| 6.2 アニメーションを止めない | 別スレッド | **Reuse** |
| 6.3 キーボードでスクロール | `ScrollViewer` | **Unknown**: 選べる `TextBlock` に焦点があると矢印・PageUp が `ScrollViewer` に届くか |
| 6.4 塊に分けて畳む | 上流に `Expander`・`ItemsRepeater` | **Unknown**（測りで決める）。分けるなら `about.hbs` の `## {{name}}` を区切りに使える（104 個の見出し） |
| 7.1 案内 | `runtime_guide::guide_action` | **Reuse**。`StartFailed` 等の扱いは決まっていない（3.3） |
| 7.2〜7.4 記録 | `error!`／`warn!` の慣習・`logging.md` | **Missing**（記録の行）。案 A は失敗が panic になる |
| 8.1 説明書 | `dist/README.txt` 172 行・193 行 | **Missing**（2026-12-24 より前に着地させる約束） |
| 8.2 台帳 | `shiori.toml` 12806 行・13110 行 | **Missing** |
| 8.3 zip に今のまま入れる | `package.ps1` | **Reuse**（4 章の案 3 を採らない限り） |
| 8.4 測りの記録 | 置き場は設計で決める | **Missing** |
| 8.5 決定論のテスト | 既存の枠・計画・照会のテストの形 | **Missing**（足す）＋直す（22 ファイル） |

## 6. 要件の討議へ出す決めごと

1. **窓の作り方**: 案 A（上流の `ApplicationView::window`）・案 B（自前の束縛）・案 C（混ぜる）。案 A は要件 7.2 と食い違う（失敗が panic）うえ、番人のテストと steering の「`app.rs` だけ」を変えるか `app.rs` を大きくすることになる。案 B は要件どおりに書けるが作る量が多い。brief は「上流を先に試す・設計で決める」。要件の段では「失敗したときに panic でプロセスが止まることを許すか」を先に決めると、設計の選択肢が絞れる。
2. **全文と配布物の一致の決め方**（仮定 A4）: 4 章の案 1〜4。「全体テストの作り方を梱包とそろえ、梱包の段で改行をそろえて比べて止める」が今の境界（zip を変えない）に収まる組み合わせ。CR の違いを「同じ中身」に含めるかも決める。
3. **版と一緒に出す物**（仮定 A3）: 版・CPU の種別・本体のライセンス・URL。SSP の「SSPについて」は版・動作環境・開発環境と readme を出す。areka の窓に組み立てた日時やコミット（`BUILD-INFO.txt` が zip に在る）を足すかどうか。
4. **相方側のメニューに出すか**（仮定 A2）: SSP は「情報」をさくら側にだけ出す。areka は今「説明書」をどのスコープにも出している。SSP に合わせると、相方側のメニューから「説明書」が消える。
5. **「情報」の中の並び**（仮定 A1）: SSP は「SSPについて」（`firststaffbutton.caption`）が「キャラクタについて」（`readmebutton.caption`）より上。要件は「説明書」→「バージョン情報」。
6. **閉鎖要求の読み方**（要件 5.4）: `taskkill`（`/F` なし）はプロセスの全部の最上位の窓へ届き、areka はほかの窓から終わる。「この窓だけに届いた `WM_CLOSE` では窓だけを閉じる」に絞るか。試し方（`PostMessage` で窓だけに送る）もここで決まる。
7. **Esc・タスクバー・Alt＋Tab**（仮定 A6・A7）: 上流の `Window` は既定でタスクバーと Alt＋Tab に出る。Esc で閉じるにはキーの受け口が要る。
8. **速さの上限と塊に分ける判断**（仮定 A8・A9）: 1 秒の上限を開発機の実機で測る形でよいか。分けるときの単位（`about.hbs` の `##` 見出しの 104 個）。
9. **窓の題**（仮定 A5）: 固定の「areka のバージョン情報」でよいか。`firststaffbutton.caption` の値を題にも使う案もある。
10. **選んで写す範囲**（要件 4.7）: マウスと Ctrl+A／Ctrl+C で足りるか、Shift＋矢印の選択まで要るか。後者なら読むだけの `TextBox` が候補になり、大きな文章の速さの測りの対象が変わる。
11. **土台が「起動中」・ランタイム以外の理由で使えないとき**の「バージョン情報」の動き（3.3）。
12. **窓が閉じた知らせを呼び手へ返すか**: 今の要件では要らない。`Notice` に腕を足すかは `reactor-settings-window` の要るものと合わせて決める（brief は「先回りして作らない」）。

## 7. 規模と危うさ

- **規模: M（3〜7 日）**。メニューと照会と文章の組み立ては今の形の延長で小さいが、窓の口と部品は areka-reactor で初めての形で、`Frame::Readme` を名指すファイルも 22 個（うちテスト 18 個）ある。案 B を採ると M の上の方になる。brief の見積もり 8〜12 タスクと合う。
- **危うさ: 中**。上流はプレビューで窓の口の失敗の扱いが要件と合わない。大きな文章の描き方と前面の制限は実機で測らないと分からない。メニューの最前面の処理の巻き込みは今見つかっていて直し方も分かる。

## 8. 設計へ持ち越す調べ（Research Needed）

- 約 167KB・4,253 行を 1 つの `TextBlock`（選べる形）または読むだけの `TextBox` に入れたときの、開くまでの時間・スクロールの引っかかり・描かれない範囲が出ないか（WinUI3 の大きな文章の扱い）。
- WinUI の `Window`（案 A）と、土台の `DesktopWindowXamlSource`（今の土台の窓）を同じスレッドに並べたときの振る舞い。
- 主スレッドのメニューの選択から reactor のスレッドの窓を前へ出せるか（`SetForegroundWindow` の制限・`AllowSetForegroundWindow` の要否）。
- 選べる `TextBlock` を `ScrollViewer` に入れたときに、矢印・Page Up／Page Down・Home／End が `ScrollViewer` に届くか。
- 上流の窓の失敗の道（`open_component_window` の `unwrap`）で、前もって確かめれば panic を避けられる範囲。
- `menu.rs` の `thread_popups` でメニューの窓だけを選ぶ見分け方（クラス名など）。
- 実機の確かめの入口: `reactor/trial.rs` の筋書き（`cycle`・`block`・`pick`・`probe`）に窓の筋書きを足すか、`crates/areka/tests/reactor_real_run.rs` に足すか。

## 9. そのほか気づいたこと

- 台帳の `callghostrootbutton.caption` は、`captions.rs` と許可表で引いているのに `status = "vocabulary-only"` のまま。この spec の範囲の外。
- `runtime_guide.rs` の `add_guide` は先頭の案内の項目に `Frame::Readme` を借りている。枠の名前を変えると直す。
- `dist/README.txt` の 559 行（「ライブラリの著作権表示とライセンスは THIRD-PARTY-NOTICES.md にあります」）に、「メニューのバージョン情報でも読める」を足すかは 8.1 の書き方と一緒に決める。

## 10. 要件の討議から設計へ申し送る事

- **窓の作り方（6 章の 1）は設計で決める**。ただし要件 7.2（開けなくても記録を残して areka を動かし続ける）は変えない。areka の決まり（panic は致命のときだけ・失敗は `error!` と `Err`）により、情報の窓を開けないだけでプロセスを止めることは許されない。案 A を採るなら、上流の `unwrap` に届く前に失敗を確かめて `Err` で返す手当てを設計で示す。示せなければ案 B か案 C にする。（2026-12-18 の開発者の裁定で、窓は上流の口で作ると決まった。11.1 を見る）
- **メニューの最前面の巻き込み**（3.3）は要件 5.10 にした。メニューの窓の見分け方は設計で決める。
- **窓が閉じた知らせを呼び手へ返すか**（6 章の 12）は今の要件に無い。`Notice` に腕を足すかは、`reactor-settings-window` の要るものと合わせて設計で決める（先回りして作らない）。
- 8 章の調べ（大きな文章の速さ・前面の制限・`ScrollViewer` へのキー・二つの XAML の窓の同居・実機の確かめの入口）は設計の段で測る。

## 11. 設計の段の調べと決め（2026-12-18・作り直し）

> 調べの型: light（既存の仕組みの延長）。新しい外部クレートは無く、上流 `windows-reactor` 0.101.0 のソース（cargo の registry の `windows-reactor-0.101.0/`）と今のコードを読んだ。使ったスキル: `kiro-spec-design`（手順と規則）・`japanese-writing`（文の書き方）。記憶の索引 `areka-architecture-decisions-index` と `windows-reactor-upstream-api-mandatory` を読んだ。

### 11.1 開発者の裁定
- 2026-12-18、開発者は前の設計（上流の窓の口が窓を作る失敗を `unwrap` で panic にする点を理由に、自前の束縛で `Microsoft.UI.Xaml.Window` を組む案）を退けた（「設計からやり直せ。windows-reactorの利用は絶対」）。
- 同じ日に足された裁定: 設定の窓などの画面は `windows-reactor` が在るから作ると決めた。理由なく `windows-reactor` を外さない。保守の手間を下げるため、`windows-reactor` の作法に合わせて書く。
- この設計は、窓・中身・開く・前へ出す・閉じるをすべて上流の宣言の形で作る。上流の失敗の扱いが要件と合わない所は、自前の束縛へ逃げず、上流に頼る所として扱い、要件の文を直す案を議題にする（15 章で決めた）。

### 11.2 上流の口で読んだこと
- `src/application.rs`: `ApplicationView::window::<C>(key, input)` は開き直せる窓の宣言で、宣言だけでは開かない。開いている窓には入力の更新が届き、閉じると部品の状態は捨てられる。`ApplicationContext::show_window(key)` は「重ねて作らずに開く・戻す・前へ出す」。`exit()` は窓・メニュー・アイコンを閉じる。
- `src/native/app/application.rs` の `drain`: `update` の後に `render`（`view` を呼んで宣言を合わせる）、その後で `show_window` を処理する。宣言の無い鍵は `assert!`。窓が無ければ `open_component_window(..).unwrap()`、開いていれば `restore_and_activate().unwrap()`。アイコンも窓も無く仕事も無いときに終わる。
- `src/native/app/mod.rs`: XAML の `Application` に `DispatcherShutdownMode::OnExplicitShutdown` を立てる。`close_component_window` は窓を落とす。`drain_window_requests` は `Close`・`Operation`（`run_window`）などを処理し、失敗は `unwrap`。窓の仕事の受け口は `LiveApplication::new` で有効になり、部品の `create` から `run_window` を頼める。
- `src/component/context.rs`: `ComponentContext::{close_window, activate_window, run_window}`・`ViewContext::{window_frame, window_title, window_visuals, on_color_scheme}`。`window_frame` は題を 1 度だけ宣言し、WinUI の `TitleBar` と `Border` を `Grid` に並べる。
- `src/native/winui/window/mod.rs`: 窓の下地は `Border` に `ThemeResource SystemControlBackgroundAltHighBrush` の `Style` を当て、`WindowTheme` を題の帯（`PreferredTheme`）と下地の `RequestedTheme` に写す。既定は `WindowTheme::System`。注釈「The opaque XAML island follows the app theme, not the requested window theme」。
- `src/generated_declarations.rs`・`src/declaration.rs`: `TextBlock`（`is_text_selection_enabled`・`text_wrapping`）・`TextBox`（`is_read_only`・`accepts_return`）・`ScrollViewer`・`Button`（`on_click`）・`Border`（`is_tab_stop`・`on_preview_key_down`・`element_ref`）・`Grid`・`StackPanel`・`Expander`・`VirtualKey::ESCAPE`。`TextBlock` と `ScrollViewer` は `element_ref` を持たないので、焦点は `Border` か `TextBox` に置く。
- クリップボードの口は上流の公開の型に無い（`DataPackage` は非公開の束縛の中でドラッグとドロップにだけ使う）。窓を見分ける口も無く、生の取っ手は `run_window` → `WindowHandle::as_raw` だけで取れる。
- `Cargo.toml` に features の指定は無い（変えるものが無い）。

### 11.3 決めたこと
- **窓の作り方**: `ReactorApp` が記述を `Option<Rc<TextWindowDescription>>` で持ち、在るときだけ `view` で窓を宣言し、`update` で `show_window` を呼ぶ。中身は `reactor_thread/window/text.rs` の `Component`（`TextWindow`）。
- **上流を綴れる場所**: `app.rs` と区画 `reactor_thread/window/` の下（文章の窓は `window/text.rs`）。後の窓は区画にファイルを足すだけで、番人のテスト・`tech.md`・`structure.md` を直さない（15 章の 2）。
- **口の形**: `Foundation::show_text_window(TextWindowDescription)`。結果を返さない・`send_if_open` に乗る（起動中は溜まる＝要件 7.5）・帳簿は変えない。`run_job` は `app::show_text_window` を呼び、`LocalSender` で `Message::ShowTextWindow` を送る。
- **閉じる**: 閉じるボタン・Alt＋F4・この窓だけへの `WM_CLOSE` は上流の WinUI の `Window` の既定。Esc は根の `Border` の `on_preview_key_down` → `Message::Close` → `close_window()`。areka の終わりは今の `context.exit()`。`Stage` に窓を足さない。
- **記録**: 開いた（`run_window` の取っ手が届いた時）・前へ出した（`ReactorApp::update` で窓が開いているとき）・閉じた（`TextWindow` の `Drop`）。
- **メニューの最前面の巻き込み**（要件 5.10）: `run_window` で受けた取っ手を thread_local に控え、`thread_popups` と前面の控えの判定から外す。クラス名は使わない。
- **クリップボード**: 自前の束縛に WinRT の `DataPackage`・`Clipboard` を足す（WinUI の部品ではない）。`OpenClipboard` などの `unsafe` は書かない（15 章で決めた）。
- **色**: 上流の既定（`WindowTheme::System`）のまま。動いている途中で Windows の色を切り替えた後の窓の色は早い測りで見て、合わなければ上流の `window_visuals(WindowVisuals::new().theme(..))` を使う（15 章で決めた）。
- **`Notice` の腕は足さない**: 今の要件に呼び手が窓の在否を知る必要は無い。
- **分かれ道**（要件 7.1・7.5〜7.7）: 選んだ時点の `FoundationState` を純粋な関数 `decide` で `Show`・`Guide`・`Skip` に写す。`runtime_guide::guide_action` の中身を `open_guide` に切り出して呼ぶ。
- **枠の名前**: `Frame::Readme` を `Frame::Info` に替える。テスト 19 個の名前を置き換える（うち 1 つは `crates/areka/src/reactor/icon_actions_tests.rs` の 1 行）。
- **子の項目名**: `INFO_CHILD_CAPTIONS` に置き、許可表に在ることを兄弟テストで確かめる。
- **全文**: 根の `THIRD-PARTY-NOTICES.md` を `include_str!` で埋め込む。`tools/` は変えない。
- **実機の確かめの入口**: 今の `AREKA_REACTOR_TRIAL` に筋書き `info` を足す（`reactor/env.rs`・`trial.rs` の既存のファイルだけを直す）。

## 12. 合成（synthesis）

- **一般化**: 「バージョン情報の窓」ではなく「題・上の文章・写すボタン・下の文章」を描く文章の窓として口を作る。`readme-viewer`・`backlog-viewer` も文章を見せる窓なので、この口か、その延長に乗れる。窓ごとに `Component` のファイルを 1 つ置き、`ReactorApp` が宣言する形は、設定の窓も同じに使える。窓の鍵の仕組み・値を返す道は作らない（今の要件に無い）。
- **作るか採るか**: 窓・部品・開く・前へ出す・閉じる・題の帯・色は上流を採る（裁定）。上流に無いクリップボードと窓の見分けだけを areka の側で足し、どちらも最小にした。
- **簡素化**:
  - `Stage` と畳む順は変えない（窓は上流が閉じる）。帳簿も変えない。
  - 本文は `String` 1 つ。見出しごとの塊（要件 6.5）は早い測りで要ると分かったときだけ、`Vec<TextSection>` と上流の `Expander` を足す。
  - 写すボタンは `Option` にしない（使い手は 1 つ）。
  - 窓の大きさ・位置・アイコン・色は上流と OS の既定のまま。覚えない。
  - `version_info.rs` は文字列だけを組む純粋な関数にし、窓の口と分けた。

## 13. 危うさと手当て

- **上流の中の失敗はプロセスを止める**: 宣言した窓を作る・前へ出す・閉じる・取っ手を取る失敗は、上流の `drain` の中の `unwrap` で panic になる。areka の側で確かめられる失敗（土台の状態・送り口）は渡す前に受け、上流の中の失敗は `tech.md` の「上流に頼る所」に足して版上げのたびに読み直す。要件 7.2 の文の直しを議題にする。
- **上流の約束を破る呼び方**（`window_frame` を 2 度・負の `grid_row`・宣言の無い鍵の `show_window`）も panic になる。`update` の中で記述を入れてから `show_window` を呼び、`view` で題を 1 度だけ宣言する。
- 約 167KB・4,253 行を 1 つの `TextBlock` に入れたときの開く時間・描かれ方・スクロール → 早い測りで決め、超えれば塊に分ける形へ切り替える（要件 6.5）。
- 焦点とキー: 上流は開いたとき最初に焦点を取れる部品（写すボタン）に焦点を置く。矢印・Page Up／Page Down・Home／End を `ScrollViewer` に届けるため、本文を包む `Border` に `request_focus` を頼む。届かなければ読むだけの `TextBox` を候補にする（速さの測り直しが要る）。
- 色: 上流の既定の下地は `ThemeResource` で、注釈によれば XAML の下地はアプリの色に従う。動いている途中で Windows の色を切り替えた後に開いた窓を早い測りで見る。
- 主スレッドのメニューの結果から reactor のスレッドの窓を前へ出せるか（前面の制限） → 実機で確かめる。上流の `restore_and_activate` の結果は areka に返らないので、目で見て記録する。
- `run_window` の取っ手は窓が開いている間だけ正しい → `TextWindow` の `Drop` で控えを消す。

## 15. 設計の討議の決め（2026-12-18・推奨どおり一括で承認）

1. 要件 7.2・7.3 を上流の振る舞いに合わせて直した。areka が窓を windows-reactor へ渡す前の確かめで開けないときは記録を残して動き続け、windows-reactor の中の失敗は windows-reactor に従う。上流の中の失敗は `tech.md` の「上流に頼る所」に足す。
2. 上流を綴れる場所は、`app.rs` と区画 `reactor_thread/window/`（名前の表にしない）。保守の手間を下げるため。
3. クリップボードは、上流に口が無いので自前の束縛に WinRT の `DataPackage`・`Clipboard` の名前だけを足す。上流に口ができたら移す。
4. Ctrl＋A は焦点のある方の文章だけを選ぶ。開いたときは本文に焦点を置く。
5. 写せなかったときは、記録に加えて「写せませんでした」を「写しました」と同じ場所に出す（`CopyButton.failed`）。
6. 窓の大きさ・位置・アイコン・色は上流と OS の既定のまま。色は早い測りで合わないと分かったときだけ `window_visuals` で指定する。
7. `crates/areka/src/reactor/` の `icon_actions_tests.rs`（1 行）と筋書き `info`（`env.rs`・`trial.rs` とそのテスト）を触る。同じウェーブの 5 本はこの区画を触らない。新しいファイルは置かず、`reactor/mod.rs` は触らない。

## 14. 実機の測りの記録（要件 8.4）

> 早い測りと実装の段で、測った日付つきで書く。後の窓の spec（`reactor-settings-window`・`readme-viewer`）はここを読む。

| 日付 | 機械 | 項目 | 結果 |
|---|---|---|---|
| （未測定） | 開発機 | 本文の形（`ScrollViewer`＋`TextBlock`・読むだけの `TextBox`・`Expander` の塊）の比べ | — |
| （未測定） | 開発機 | 選んでから版が読めるまで（記録の時刻の差・`open_ms`・目で見た時間） | — |
| （未測定） | 開発機 | スクロール（ホイール・バー・キー）の引っかかり・描かれない範囲 | — |
| （未測定） | 開発機 | マウス・Ctrl＋A・Ctrl＋C で選んで写せるか・写すボタン | — |
| （未測定） | 開発機 | 動いている途中で Windows のライト／ダークを切り替えた後に開いた窓の色 | — |
| （未測定） | 開発機 | 閉鎖要求（この窓だけへの `WM_CLOSE`）で窓だけ閉じるか | — |
| （未測定） | 開発機 | 窓を開いたまま areka を終えたときの閉じ方と終了コード | — |
