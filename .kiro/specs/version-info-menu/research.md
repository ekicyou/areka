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
6. 窓の大きさ・位置・アイコン・色は上流と OS の既定のまま。色は早い測りで合わないと分かったときだけ `window_visuals` で指定する。開いたときの大きさは、開発者の裁定（2026-12-18）で 720×640 DIP に改めた（OS の既定ではライセンスが約 80 字で折り返し、右に広い空白が残ったため）。大きさを覚えないのは変えない。
7. `crates/areka/src/reactor/` の `icon_actions_tests.rs`（1 行）と筋書き `info`（`env.rs`・`trial.rs` とそのテスト）を触る。同じウェーブの 5 本はこの区画を触らない。新しいファイルは置かず、`reactor/mod.rs` は触らない。

## 14. 実機の測りの記録（要件 8.4）

> 早い測りと実装の段で、測った日付つきで書く。後の窓の spec（`reactor-settings-window`・`readme-viewer`）はここを読む。

| 日付 | 機械 | 項目 | 結果 |
|---|---|---|---|
| （未測定） | 開発機 | 閉鎖要求（この窓だけへの `WM_CLOSE`）で窓だけ閉じるか | — |

### 14.1 早い測りの 1 回目（2026-12-18・開発機・debug のビルド・DPI 192・既定の形）

起こし方: `real-run-kit` で emo2 を立て、筋書き `AREKA_REACTOR_TRIAL=info:0,0` で起動の直後（土台が「使える」になった時）に窓を開いた。本文は本物の `THIRD-PARTY-NOTICES.md`（166,743 バイト・CR を除いて 166,130 字）。形は既定（`ScrollViewer`＋焦点を置く `Border`＋選べる `TextBlock`）。入力は `SendInput`、スクロールの位置は UI Automation の `ScrollPattern` の値、時刻は画面の写しと記録の行で読んだ。

| 項目 | 結果 |
|---|---|
| 選んでから版が読めるまで | **1 秒を超えた**。記録の時刻の差（`version_info_requested` → `reactor_text_window_opened`）は 1,429ms、`open_ms=1423`。画面では、窓の枠が出たのが選んでから 1,348ms 後（中身は白）、2,402ms 後の写しもまだ白、文字が出たのは 2,913ms 後の写し（2.4〜2.9 秒の間）。記録の `opened` は文字が描かれる前に出る |
| 最後の行 | 描かれた。End の後、スクロールの位置が 100% で、全文の最後の `---` まで写った。25／50／75／100% のどこも、位置を変えて 400ms 後の写しに文字が出た（描かれない範囲は無い） |
| キー | 開いた後にクリックせずに効いた。↓ 5 回で 0→0.13%、Page Down で 0.31%、End で 100%、↑ 3 回で 99.92%、Page Up で 99.74%、Home で 0%。Ctrl＋Home／Ctrl＋End は動かない（求めていない）。記録に `step = "focus"` の警告は 0 件。本文をクリックした後（焦点が選べる文章に移った後）も Page Down・↓・End・Home が効いた |
| ホイール | 本文の上で効いた。5 目盛で 0→0.13%、60 目盛を続けて送って 1.68%（止まらない）。カーソルが上の部分に在るときは本文は動かない |
| マウスの選択と写し | ドラッグで選べ、Ctrl＋C で選んだ 92 字が写った（全文の一部と一致） |
| Ctrl＋A・Ctrl＋C | 本文に焦点が在るとき、166,130 字が写り、根の `THIRD-PARTY-NOTICES.md`（CR を除く）と完全に一致した。上の部分に焦点が在るときは、上の部分の 1,116 字だけが写った |
| ライト／ダーク | 開いている窓は切り替えに追った。`AppsUseLightTheme` を 1→0 に書き換えて 3 秒後、下地が黒・字が白・題の帯も黒で読めた。戻すと元の色に戻った。値を書き換えるだけで追い、`WM_SETTINGCHANGE` を送る必要は無い。「切り替えた後に開いた窓」は、筋書きが起動の直後にしか開かないので測っていない（6.2 でメニューから測る） |
| 前面 | 開いた直後は文章の窓が前面だった（起動の直後・筋書きの 2 回目の呼び出しの後）。 |
| 開いたまま終わる | 窓を開いたまま閉じる知らせで終わり、終了コード 0・`reactor_text_window_closed` あり・プロセスは残らなかった |

測りで分かった、項目の外の事:

- 上の部分（版・URL・本体のライセンスの全文で 1,116 字）が、窓の高さ 1,230px のうち 890px を取り、本文の見える高さが 273px（全文の 0.18%）しか残らなかった。文字は窓の左の端に付き、余白が無かった。→ 並べ方を直した（下の 14.3）。
- 色を切り替える確かめで `WM_SETTINGCHANGE`（`ImmersiveColorSet`）を全体へ送ったところ、ほかのアプリ（ScanSnap の `PfuSshimgProc`・`PfuSshimgMonitor_OCR`）の最小化された窓が 10 個ほど画面の下に並んだ。窓は値の書き換えだけで追うので、この後の測りと実機の試験では全体への知らせを送らない。
- 1,429ms はこの 1 回の値で、debug のビルド・起動の直後に開く最初の XAML の窓という条件が重なっている。本文の量の分と窓を作る分の内訳は、この 1 回では分けられない。出荷の形（release）で測り直してから形を決める（下の 14.2）。

### 14.2 早い測りの 2 回目（2026-12-18・開発機・release のビルド・DPI 192・既定の形）と形の決め

要件 6.1 は出荷する exe の話なので、release の `areka.exe` で測り直した。筋書きと本文は 14.1 と同じ。並べ方は、上の部分を高さ 160 の `ScrollViewer` に入れて余白を付けた形（タブにする前の途中の形）。「版の行が描かれるまで」は、窓そのものの絵（`PrintWindow`）を約 35ms おきに取り、版の行の帯に字が出た最初の時刻で読んだ（ほかの窓が上に在っても読める）。

| 走り | 記録の時刻の差（`version_info_requested` → `reactor_text_window_opened`） | `open_ms` | 選んでから版の行が描かれるまで |
|---|---|---|---|
| 既定の形・1 回目（組んだ直後の最初の起動） | 307ms | 305 | 読めなかった（下の注） |
| 既定の形・2 回目 | 150ms | — | 415ms |
| 本文を空にした形（底の値） | 175ms | — | 325ms |
| 既定の形・通しの回 | 138ms | — | 394ms |
| 既定の形・焦点の確かめの回 | 118ms | 112 | 364ms |

- 既定の形は 1 秒に収まった（364〜415ms）。本文の約 167KB の分は、空の形との差でおよそ 40〜90ms。14.1 の 1.4〜2.9 秒は debug のビルドの値で、出荷の形の値ではない。
- 読むだけの文字欄（`TextBox`）と見出しごとの塊（`Expander`）は、既定が収まったので測っていない。
- 注: 1 回目は、開発者がほかのアプリで文字を打っている最中で、文章の窓がその後ろに開いた（前面にならなかったのは 5 回のうちこの 1 回）。画面の写しでは読めないので、以後は窓そのものの絵で読む形に替えた。
- 通しの回（既定の形）: ホイールは 5 目盛で 0→0.38%、60 目盛の連続で 4.8%。25／50／75／100% のどこも 400ms 後に字が出た。ドラッグの選択＋Ctrl＋C は 92 字（全文の一部と一致）。本文の Ctrl＋A＋Ctrl＋C は 166,130 字で根の `THIRD-PARTY-NOTICES.md` と完全に一致。色は値の書き換えだけで 3 秒後に暗い色になり、戻すと元へ戻った。`step = "focus"` の警告は 0 件。起こした 5 回とも終了コード 0。

**決め**

- 本文の形は既定のまま（`ScrollViewer`＋焦点を置く `Border`＋選べる `TextBlock`）。1 秒に収まり、最後の行まで描かれ、スクロールと選択が効くため。記述の本文の型（`String`）と 2.1 の組み立ては替えない。
- 色は上流の既定のまま。`window_visuals` は足さない。開いている窓が値の書き換えだけで追うため。「切り替えた後に開いた窓」は 6.2 でメニューから測る。

**キーの焦点について分かった事**

- 開いた直後（前面のまま・クリックなし）は、Page Down で 0→0.51%、End で 100% と効いた。
- ほかの窓へ前面が移った後、題の帯をクリックして戻すと、↓・Page Down・End・Home のどれも効かなかった。Tab を 1 回押すか、本文をクリックすると効く。14.1 で効いて見えたのは、戻し方が題の帯のクリックでなかったため。
- 上流（`windows-reactor` 0.101.0）に、窓が前面に戻ったことを部品へ知らせる口は無い（在るのは窓の大きさと置き場所の知らせ `on_window_size`・`on_window_placement` と、通知領域のアイコンの `on_activate` だけ）。前面に戻った時に焦点を置き直す直しは作らない。Tab か本文のクリックで戻る（14.5 の項目）。

### 14.3 並べ方（2026-12-18・開発者の裁定でタブにした）

- 14.1 で上の部分が窓の高さの 7 割を取っていたため、窓をブラウザーと同じ形のタブ（上流の `TabView`・`TabViewItem`）に組み替えた。1 つ目「バージョン情報」（報告の行・URL・本体のライセンス。写すボタンは 5.1 で足す）、2 つ目「第三者のライセンス」（全文）。開いたときは 1 つ目を選び、閉じる・足す・並べ替えるは出さない。
- 記述に見出し 2 つ（`header_tab`・`body_tab`）を足し、`version_info` が埋める。記述が 200 バイトを超えたので、線に載せる仕事と入口の伝言では `Box` に入れた（clippy の `large_enum_variant`）。
- 選んだタブは部品の状態で持つ（`selected_index` は宣言のたびに当て直されるため）。
- 余白は上流の `margin`・`padding`（12）。14.2 の途中の形に在った上の部分の高さの上限は、タブにしたので外した。

### 14.4 タブの形の測り（2026-12-18・開発機・release のビルド・DPI 192）

測った時の作りは、2 つ目のタブを選んだ時に本文の包みへ `request_focus` を頼む形（この測りの後に外した。下の「焦点の決め」）。

| 項目 | 結果 |
|---|---|
| 選んでから版が読めるまで | 記録の時刻の差（`version_info_requested` → `reactor_text_window_opened`）130ms、`open_ms=125`。1 つ目のタブの版の行が描かれるまで 267ms（その時の絵で版・URL・本体のライセンスが読めた）。タブにする前（364〜415ms）より速い。2 つ目のタブの本文は選ぶまで作られない |
| タブ | 見出しは「バージョン情報」「第三者のライセンス」。開いたときは 1 つ目が選ばれ、閉じる・足すのボタンは出ない |
| 1 つ目のタブの写し | 文章をクリック → Ctrl＋A → Ctrl＋C で 1,116 字（版・URL・本体のライセンスを含む） |
| 2 つ目のタブへの切り替え | 見出しをクリックしてから窓の絵が変わるまで約 270〜350ms |
| ホイール | 本文の上で 5 目盛 0→0.53%、60 目盛の連続で 6.9% |
| 最後の行 | 50%・100% のどちらも、位置を変えて 400ms 後の絵に字が出た |
| マウスの選択と写し | ドラッグ＋Ctrl＋C で 92 字（全文の一部と一致） |
| Ctrl＋A・Ctrl＋C | 本文で 166,130 字。根の `THIRD-PARTY-NOTICES.md`（CR を除く）と完全に一致 |
| タブの行き来 | 30% の位置で 1 つ目へ行って戻ると、30% のまま残る |
| ライト／ダーク | `AppsUseLightTheme` の書き換えだけで 3 秒後に暗い色、戻すと元の色（全体への知らせは送っていない） |
| キー | 見出しのクリックで 2 つ目のタブを選んだ直後は、↓・Page Down・End・↑・Page Up・Home のどれも効かなかった（0% のまま）。焦点は見出しのタブの項目に在った。`request_focus` は断られず（警告 0 件）、それでも焦点は見出しに残った |
| 終わり方 | 終了コード 0・閉じる知らせで終わり・プロセスは残らない。失敗の記録（`reactor_text_window_failed`）は 0 件 |

**焦点の決め（2026-12-18）**

- WinUI のタブの作法に合わせ、焦点を自分で動かさない。見出しをクリックした後は焦点が見出しに在り、←・→ でタブを替えられる。Tab を 1 回押すか本文をクリックすると本文に移り、矢印・Page Up／Page Down・Home／End でスクロールできる（14.2 の走りで、Tab の後と本文のクリックの後にキーが効くことを確かめてある）。要件 6.3 はこの形で満たす。
- 選んだ時に `request_focus` を頼む道と、開いた時に頼む道は外した。上流の回り道は探さない。

**UI Automation の名前**

- 測った時、1 つ目のタブの項目の名前が、見出しでなく中身の文章の全文（1,116 字）になっていた（画面の見出しは正しい。2 つ目は、選ばれていない時は見出しだけ）。読み上げのソフトが全文を名前として読む恐れがある。
- 上流の `automation_name` を両方の `TabViewItem` に見出しで渡した。コンパイルは通るが、名前が見出しになるかは実機でまだ確かめていない。

**測りの手順で起きた事（後の実機の試験へ）**

- 色の確かめで全体へ `WM_SETTINGCHANGE` を送ると、ほかのアプリ（ScanSnap）の最小化された窓が並ぶ。値の書き換えだけで足りるので送らない。
- 開発者がほかの窓で文字を打っている最中は、文章の窓が後ろに開くことがある。画面の写しでなく窓そのものの絵（`PrintWindow`）で読み、キーとクリックは文章の窓が前面・カーソルの下に在る時だけ送る。
- 筋書き `info` は起動の直後にしか開かないので、「切り替えた後に開いた窓の色」は測れていない。

### 14.5 6.2 の目で見る確かめへ足す項目

- 2 つ目のタブを見出しのクリックで選んだ後、Tab を 1 回押す、または本文をクリックすると、矢印・Page Up／Page Down・Home／End でスクロールできる。見出しに焦点が在る間は ←・→ で見出しの間を焦点が移り、Enter か Space でそのタブを選ぶ（WinUI のタブの作法。6.2 の測りで確かめた）。
- ほかの窓へ移ってから題の帯のクリックで戻した後は、本文をクリックするとキーが効く。この時の Tab は焦点を見出しへ移すので、Tab だけではキーは効かない（上流に窓が前面に戻った知らせが無いので、焦点の置き直しは作っていない。WinUI の作法として受け入れた）。
- UI Automation の 2 つのタブの項目の名前が、見出し「バージョン情報」「第三者のライセンス」になっている（選んでいる時も）。
- areka の動いている途中でライト／ダークを切り替え、その後にメニューから開いた窓の色が読める。

### 14.6 6.2 の目で見る確かめ（2026-12-18・開発機・release のビルド・DPI 192）

起こし方: `real-run-kit` で emo2 を本物の土台つきで立て、筋書きは使わずに、キャラクターの右クリックと通知領域のアイコンの右クリックで出した本物のメニューから「情報」→「バージョン情報」で開いた。入力は `SendInput`（窓が前面でカーソルの下に在る時だけ送る）、タブの名前・焦点・スクロールの位置は UI Automation、版の行が描かれた時刻は窓そのものの絵（`PrintWindow`）で読んだ。クリップボードの文字と `AppsUseLightTheme` は終わりに元へ戻した。areka は閉じる知らせで終わり、終了コード 0。記録に `reactor_text_window_failed` は 0 件。

**外れた項目（(a)・(b) は直して 14.7 で確かめた。(c) は 14.7 を見る）**

| 項目 | 結果 |
|---|---|
| (a) Esc で窓だけ閉じる | **外れ**。2 つ目のタブの本文に焦点が在る時（本文のクリックの後）、Esc で閉じなかった（2 回とも）。見出しに焦点が在る時は Esc で窓だけ閉じた（areka・土台の窓・ゴーストの窓 5 つは残った）。→ 直した。14.7 で確かめた |
| (b) 開いた窓が前面に出る | **外れ**。3 回の開き（キャラクターのメニュー・通知領域のメニュー・ダークでキャラクターのメニュー）のどれも、開いた窓が前面にならず、ほかの窓の後ろに開いた。メニューの前面の戻し（`foreground_restored="restored"`）が、項目で窓を開いた後に走るため。版の行は窓そのものの絵では 1 秒の内に描かれた。→ 直した。14.7 で確かめた |
| (c) メニューの後に窓が前面へ戻る | **外れ**（(b) と同じ原因）。窓を開いたままキャラクターを右クリックすると、右クリックでキャラクターが前面になり、メニューを閉じた後の前面はキャラクター。通知領域のアイコンは隠れているインジケーターの中に在り、開くためのクリックで前面がインジケーターへ移るので、戻った先もインジケーター。文章の窓へ前面が戻る場合は測れなかった。→ 14.7 でもこの機械のメニューからは測れず、決定論のテストに任せた |

**満たした項目**

| 項目 | 結果 |
|---|---|
| 選んでから版が読めるまで | キャラクターのメニュー: 記録の時刻の差（`version_info_requested` → `reactor_text_window_opened`）359ms・`open_ms=355`・項目のクリックから版の行が描かれるまで 805ms。通知領域のメニュー: 61ms・`open_ms=60`・154ms。ダークでキャラクターのメニュー: 183ms・`open_ms=181`・324ms。どれも 1 秒の内 |
| 2 つのメニューの「情報」 | どちらのメニューも並びは同じ（「ゴースト」…「置き場を外す」「情報」「終了」「すべて終了」の 15 項目）。「情報」の子は「説明書」「バージョン情報」の順 |
| タブの名前（UI Automation） | 「バージョン情報」「第三者のライセンス」。選んでいる時も選んでいない時も見出しの名前（14.4 で 1 つ目が全文になっていた件は直った） |
| 写すボタン | 押すとクリップボードに `areka 0.3.0 (x64)`（画面の報告の行と同じ）が入り、「写しました」が出た。4 秒後も「写しました」のまま |
| 見出しのクリックの後の焦点 | 焦点は見出しのタブの項目。↓・Page Down は効かない（0% のまま）。←・→ で見出しの間を焦点が移り、Enter・Space でそのタブを選ぶ。Tab を 1 回押すと本文へ移り、↓ 5 回 0→0.53%、Page Down 1.24%、End 100%、↑ 3 回 99.68%、Page Up 98.97%、Home 0% |
| ホイール | 本文の上で 5 目盛 0→0.53%、60 目盛の連続で 6.92% |
| スクロールバー | バーの溝の、つまみより下をクリックして 6.92→7.63%。つまみは UI Automation で見つからず、つまみのドラッグは測っていない |
| 本文のクリックの後のキー | Page Down 7.63→8.34%、↓ 3 回 8.66%、End 100%、Home 0% |
| マウスの選択と写し | ドラッグ＋Ctrl＋C で 92 字（全文の一部と一致） |
| Ctrl＋A・Ctrl＋C | 本文で 166,130 字。根の `THIRD-PARTY-NOTICES.md`（CR を除く）と完全に一致 |
| 題の帯で戻した後のキー | 前面をほかの窓へ移し、題の帯のクリックで戻すと、Page Down・↓ は効かない。Tab を押すと焦点が見出しへ移り、まだ効かない。本文をクリックすると効く（Page Down 0.71→1.42%）。WinUI の作法として受け入れた（14.5 を書き直した） |
| Alt＋F4 | 窓だけ閉じた（ライト・ダークとも）。areka・土台の窓・ゴーストの窓 5 つは残り、`app_exit` は無い |
| メニューを開いても最前面にならない | キャラクターのメニュー・通知領域のメニューのどちらを開いている間も、閉じた後も、文章の窓の `WS_EX_TOPMOST` は付かなかった。最前面はメニューの窓だけ |
| タスクバー | 窓の拡張スタイルは `0x100`（`WS_EX_TOOLWINDOW` なし・持ち主なし）。タスクバーでは areka のボタンにまとまり、名前は「areka.exe - 2 個の実行中ウィンドウ」 |
| Alt＋Tab | 切り替えの一覧に「areka のバージョン情報」が出た。Esc で取り消した後の前面は文章の窓 |
| ダークの後に開いた窓 | `AppsUseLightTheme` を 1→0 に書き換え（全体への知らせは送らない）、3 秒後にキャラクターのメニューから開いた窓は、下地が黒・字が白・題の帯も黒で読めた（暗い画素 95.6%）。通知領域のメニューからダークで開く測りは、前の段の Esc の外れで走らなかった |

**測りの手順で分かった事**

- areka のキャラクターの窓は、カーソルが上に在る時だけ当たりを取る。押す点を探す時は、点ごとにカーソルを動かしてから `WindowFromPoint` で読む。
- 通知領域のアイコンが隠れているインジケーターに在ると、`Shell_NotifyIconGetRect` は `^` の矩形を返す。先に左クリックでインジケーターを開いてから右クリックする。
- メニューを閉じる Esc は、前面が土台のスレッドの窓の時だけ送る（文章の窓が前面の時に送ると窓を閉じる）。

### 14.7 直しの後の測り直し（2026-12-18・開発機・release のビルド・DPI 192）

14.6 の (a)・(b)・(c) の直しを入れた release の `areka.exe` で、14.6 と同じ起こし方・同じ道具で測り直した。areka は閉じる知らせで終わり、終了コード 0。記録に `reactor_text_window_failed` は 0 件。クリップボードの文字と `AppsUseLightTheme` は終わりに元へ戻した。

| 項目 | 結果 |
|---|---|
| (a) 1 つ目のタブの文章の中で Esc | 満たした。文章をクリックして焦点が文章に在る時、Esc で窓だけ閉じた（areka は残った） |
| (a) 2 つ目のタブの本文の中で Esc | 満たした。本文のクリックの後（Page Down で 0→0.71% と動く状態）、Esc で窓だけ閉じた（areka・土台の窓は残った） |
| (b) キャラクターのメニューから開くと前面 | 満たした。2 回とも開いた窓が前面。記録の時刻の差 147ms・206ms（`open_ms=144`・`205`）、項目のクリックから版の行が描かれるまで 393ms・425ms |
| (b) 通知領域のメニューから開くと前面 | 満たした。前面。記録の時刻の差 125ms（`open_ms=124`）、版の行まで 322ms。記録は `foreground_restored="held_for_action"` の後に、控えた前面を文章の窓へ譲った |
| ダークでキャラクターのメニューから開く | 満たした。前面で、下地が黒・字が白・題の帯も黒で読めた（暗い画素 95.6%、2 つ目のタブも読めた）。記録の時刻の差 188ms・版の行まで 387ms。Esc で閉じた |
| ダークで通知領域のメニューから開く | 満たした。前面で読めた（暗い画素 95.6%）。記録の時刻の差 131ms・版の行まで 271ms。Alt＋F4 で窓だけ閉じた |
| メニューを開いても最前面にならない | 満たした。キャラクターのメニュー・通知領域のメニューのどちらの間も後も、文章の窓に `WS_EX_TOPMOST` は付かない |
| (c) 何もしないメニューの後に前面が文章の窓へ戻る | **この機械のメニューからは測れない**。キャラクターの右クリックは、押した時にキャラクターが前面になるので、メニューを開く直前の前面はキャラクター。閉じた後の前面もキャラクター（`foreground_restored="restored"`）。通知領域のアイコンは隠れているインジケーターに在り、開くためのクリックで前面がインジケーターへ移るので、閉じた後の前面もインジケーター（同じく `restored`）。どちらも、控えた前面へ正しく戻しているが、控えた相手が文章の窓にならない。「説明書」は外のビューアーを開くので選んでいない。この場合は決定論のテストと、今ある実機の試験（pick）の前面の戻しに任せる（開発者の裁定） |
| スクロールバーのつまみのドラッグ | **測れない**。UI Automation で本文の中に `ScrollBar`・`Thumb` の要素が見つからず、つまみの位置を取れなかった。バーの溝のクリックでスクロールすることは 14.6 で確かめた |

### 14.8 説明書の窓の測り（2026-12-19・開発機・release のビルド）

起こし方: `real-run-kit` で emo2 を本物の土台つきで立て、6 本の走りを 1 回ずつ順に回した。測った項目は次のとおり。

- 筋書き `info` と `readme` の tick の行（`wintf::tick=debug`）
- 台本 `\![open,readme]`（MCP の `sakurascript` で送った）で開く窓
- ランタイムが無いふりの起動（`AREKA_REACTOR_RUNTIME=absent`）での説明書の行き先

6 本とも閉じる知らせで終わり、終了コードは 0。根と記録はワークツリーの `target\v88-measure\` の下に置いた。

**筋書き `info` と 1MB の説明書（筋書き `readme`）の最初の tick**

1MB の説明書は、約 80 字の行を 1,048,576 バイトを超えるまで並べた `readme.txt` で作った。読んだ大きさは、シェルの説明書を含めて 1,051,488 バイト。tick の窓は 1 秒ごとの行で、`max_us` はその窓の中でいちばん長かった 1 回の tick。

| 走り | 最初の tick の窓（`t_ms`／`ticks`／`max_us`） | バージョン情報の窓の `open_ms` | 説明書の読み込み（`elapsed_ms`） | 説明書の窓の `open_ms` |
|---|---|---|---|---|
| `info`・1 回目 | 1004／63／489,895 | 715 | — | — |
| `info`・2 回目 | 1000／66／803,750 | 784 | — | — |
| `readme`（1MB）・1 回目 | 1029／3／982,251 | 1013 | 255（2 回目の頼みは 8） | 593（`body_bytes=1,037,690`） |
| `readme`（1MB）・2 回目 | 1007／70／1,078,278 | 1092 | 61（2 回目の頼みは 12） | 564 |

- 2 つ目以降の tick の窓は、4 本とも `t_ms` が 1000〜1051、`max_us` が 1.0〜41ms で、途切れは無かった。説明書の窓が開いた後も同じだった。
- 最初の tick の窓に長い tick が 1 つあるのは、説明書を開かない `info` でも同じだった（490ms・804ms）。起動とバージョン情報の窓を作る分が主で、説明書の分ではない。1MB の説明書を重ねた走りでは、その 1 回が約 0.98〜1.08 秒になった。1 回目の走りでは、その窓で描いた tick が 3 回だけだった。
- 説明書の窓の `open_ms`（593・564）は、同じ走りのバージョン情報の窓の `open_ms`（1013・1092）より短い。開いた後の tick も途切れないので、固まりではないと判断した。段落ごとの `TextBlock` に分ける形には直さない。
- 筋書き `readme` の走りでは、「えも？？ の説明書」と「areka のバージョン情報」の 2 つの窓が同時に見えていた。

**台本 `\![open,readme]` と文字コード**

根に emo2 の写しを 3 体置き、説明書を次のように替えた。emo2 から `\![call,ghost]` で emo2b と emo2c を起こし、3 体の順に `\![open,readme]` を送った。Shift_JIS の本文には、2 バイト目が 0x5C の字（表・ソ・十・能・予）と cp932 の字（①②③・～）を入れた。

| ゴースト | 説明書 | 記録 | 窓 |
|---|---|---|---|
| emo2 | `readme.txt`（Shift_JIS・`readme.charset,Shift_JIS` を宣言） | `opened` window=1・`open_ms=499`・読み込み 44ms | 説明書の窓は 1 つ・題「emo2 の説明書」 |
| emo2b | `readme.txt`（Shift_JIS・宣言なし） | `raised` window=1・読み込み 39ms | 同じ窓が 1 つのまま、題が「emo2b の説明書」に替わった |
| emo2c | `readme.md` だけ（UTF-8・宣言なし） | `raised` window=1・読み込み 54ms | 同じ窓が 1 つのまま、題が「emo2c の説明書」に替わった |

- 3 体とも、読み解きの警告（`readme_window_decode_lossy`・`readme_window_charset_unknown`）と、読めない・失敗の記録（`readme_window_unreadable`・`readme_window_failed`）は 0 件だった。字が化けていないかの目での確かめは下の表に回した。
- 前面: 3 回とも説明書の窓は前面にならず、走りを起こした時に前面だったほかのアプリの窓が前面のまま残った。ほかのアプリが前面のとき、前面でないプロセスから窓を前へ出そうとしても OS が断る（前面の切り替えの制限）。この走りは MCP から台本を送ったので、areka は前面のプロセスではなかった。ふだんの `\![open,readme]` は、利用者がゴーストを操作した後に流れる。要件 9.12 の「前へ出す」はメニューから選び直したときの決まりで、9.16 は台本にも同じ開き方と OS の関連付けへの渡し方を求めている（前面を取ることは求めていない）。コードは変えない。メニューの道の前面は、下の表の 5 で確かめる。

**ランタイムが無いふりの起動（`RuntimeCheck::PretendAbsent`）**

| 項目 | 結果 |
|---|---|
| 土台の在否 | `reactor_runtime_check` は `outcome="missing"`・`pretended=true` |
| `\![open,readme]` の行き先 | `readme_window_os_fallback`（`state=Some(Unavailable(RuntimeMissing))`）の後に `open_external`（`kind="file"`・写しの emo2 の `readme.txt`・`verb="open"`）が出て、関連付けのアプリへ渡った |
| 案内 | ダイアログ（`#32770`）は 0 個。説明書の窓も開かない |

メニューの「説明書」も、台本と同じ `readme_window::show_readme` を通る。ランタイムの案内は、この関数からは出ない。

**開発者の目の確かめ待ち**

次の 10 項目は、画面を見て操作する確かめなので、開発者の確かめを待っている。起動に使う根は `target\v88-manual\root` に用意した。中身は emo2（Shift_JIS を宣言）・emo2b（約 1MB の UTF-8）・emo2c（`readme.md` だけ）で、emo2b と emo2c はメニューの「他のゴーストを呼ぶ」で起こす。

| # | 項目 | 結果 |
|---|---|---|
| 1 | 「情報」→「説明書」と「情報」→「バージョン情報」で、2 つの窓を並べて開ける | 開発者の目の確かめ待ち |
| 2 | 説明書の窓のタブ（ゴースト・シェル・バルーン）の切り替えの見た目 | 開発者の目の確かめ待ち |
| 3 | emo2 の Shift_JIS の本文（表・ソ・十・能・予・①②③・～）が化けない。emo2c の md が字のまま出る | 開発者の目の確かめ待ち |
| 4 | emo2b の約 1MB の説明書で、開くまでの時間と、ホイール・Page Down・End のスクロールが止まらない | 開発者の目の確かめ待ち |
| 5 | emo2 の説明書を開いたまま emo2b のメニューから「説明書」を選び直すと、中身が替わって前へ出る | 開発者の目の確かめ待ち |
| 6 | Esc と Alt＋F4 で説明書の窓だけが閉じる（バージョン情報の窓と areka は残る） | 開発者の目の確かめ待ち |
| 7 | メニューを開いても 2 つの窓が最前面にならない | 開発者の目の確かめ待ち |
| 8 | タスクバーと Alt＋Tab に 2 つの窓が両方出る | 開発者の目の確かめ待ち |
| 9 | バージョン情報の窓の 1 つ目のタブで、Tab キーが本文の包みに止まり、写すボタンが今どおり働く | 開発者の目の確かめ待ち |
| 10 | ランタイムが無いふりの起動で、メニューの「説明書」が関連付けのアプリで開き、ランタイムの案内が出ない | 開発者の目の確かめ待ち |

## 16. 説明書の窓の調べと決め（2026-12-18・追加の範囲）

開発者が承認した追加の範囲（説明書を字のまま出す窓・9 項目）について、設計の前に読んだことと決めたこと。決めたことの全部は `design.md` の「説明書の窓」の章に在る。

### 16.1 descript の欄と今の読み手

- ukadoc の descript の `readme`（ファイル名）と `readme.charset`（文字コード）は、ゴースト・シェル・バルーン・プラグイン・ヘッドラインのそれぞれのページに在る。`readme.charset` の既定値は「OS の標準設定か SSP の国際化の設定」で、areka は「UTF-8 として正しければ UTF-8、正しくなければ Shift_JIS」にした（開発者の承認）。
- ゴーストの `readme`: `areka-parsers` の `package::resolve`（`resolve_shell.rs`）が読み、ゴーストのフォルダの外を指す値は捨てる。`areka-session` の `readme.rs` が `resolve_path` でゴーストのフォルダに継ぎ足し、無ければ `readme.txt`。メニューの「説明書」と `\![open,readme]` はどちらも `open_from_world` から開く処理の 1 か所（`readme/opener.rs`）を通って OS の関連付けへ渡る。
- シェルとバルーンの `readme`: `areka-ghost` の `catalog::identity` が読み、フォルダの直下の名前だけを受けて実在するときだけ `Identity.readme` に持つ。開く道は無い。
- 既定名 `readme.txt` は `areka-session::readme::DEFAULT_README` と `areka-ghost::catalog::DEFAULT_README` の 2 か所に在る。
- `readme.charset` は、どの読み手も読んでいない。台帳（`assets.toml`）の 3 行（ゴースト・シェル・バルーン）は `absent`・持ち主なし。
- 今のシェルとバルーンのフォルダは、`GhostSeats` の `runtime().mount().shell.dir` と `seat_current(..).balloon.dir` で引ける（`crates/areka/src/update/desk.rs` の `here` が先例）。

### 16.2 文字コードの道具

- `encoding_rs` は `areka-parsers`・`areka-nar`・`areka-shiori-client`・`areka-update` が使っている。新しい依存は要らない。
- `areka-parsers::charset::decode(bytes, DefaultEncoding)` は、中身の中の `charset,<名前>` の行を先読みしてから読み解く作りで、descript などの設定ファイル向け。説明書の文に当てると、本文の中に `charset,` で始まる行があれば誤るので、説明書には別の関数 `decode_readme` を足す。
- `charset::decode` は `output_encoding` が自分でない名前（UTF-16LE・UTF-16BE・replacement）を断る。宣言の行を ASCII として読める前提があるからだ。説明書の宣言は descript.txt の `readme.charset` に在り、説明書の本文を ASCII として読む必要がない。そこで `decode_readme` は UTF-16LE・UTF-16BE の宣言を受け入れ、BOM の無い UTF-16 の説明書もその宣言で読む。断るのは `replacement` と引けない名前だけで、どちらも知らない名前として扱う。

### 16.3 窓の土台

- 上流の `ApplicationView::window(key, input)` の鍵は `impl Into<Key>` で、`Key` は `&str`・`String`・`u32`・`u64`・`usize` から作れる（`declaration.rs`）。呼び手が決める番号 `TextWindowId(u32)` をそのまま鍵にできる。
- 上流の `TabView::tab_items` は `impl IntoViews` を受け、`Vec<View>` に `IntoViews` が在る。タブの数を記述で決められる。
- 今の文章の窓は、取っ手の控え（`OPEN_HWND`）が 1 つで、メニューの最前面の処理（`thread_popups`・`is_reactor_window`）もこの 1 つだけを外している。2 つの窓を同時に開くには、控えを鍵ごとにし、メニューの処理が全部の控えを外す形にする。
- `areka-session` は `areka-reactor` に依らない。台本の `\![open,readme]` を窓へつなぐ道は、本体の口の束 `BodySystems` に関数を 1 つ足す形にした（`menu_poll` などと同じ形）。

### 16.4 決めたことの要点

- 部品は 1 つで、記述を「タブの並び（写すボタンはタブごとの任意）」に広げる。鍵は呼び手が決める番号。
- 読み込みと読み解きは、頼むたびに起こす名前つきのスレッド `areka-readme-load` で行い、主スレッドへ線で返す。大きさの上限は置かない。約 1MB の説明書で開くまでの時間と固まりを実機で測り、固まるときは段落ごとの `TextBlock` に分ける。
- 「説明書」を選べるかはゴーストの説明書だけで決める（シェルとバルーンの説明書はタブを足すだけ）。
- 名前の候補（`readme.txt` → `readme.md`）は `areka-parsers` の 1 か所に置き、ゴースト・シェル・バルーンが同じ関数を使う。md を先にする順は `readme-viewer` が替える。
- WinUI3 で描けないとき（ランタイムが無い・古い・起動の失敗・途中で終わった・土台の机が無い）は OS の関連付けへ渡す。止める途中は記録だけ。ランタイムの案内は出さない。
