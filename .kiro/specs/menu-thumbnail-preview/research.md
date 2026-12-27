# ギャップ分析: menu-thumbnail-preview

要件と今のコードの差を調べ、実装の案を比べた文書である。決定はしない。設計で決めることは 6 節、要件の見直しが要りそうな所は 7 節に並べる。

- 調べ方: コード・文書・Microsoft Learn・検体を読んだ。ビルド、試験、実機での計測はしていない。SSP も動かしていない。
- 要件はまだ承認されていない（`spec.json`）。要件が変われば、この分析も見直しが要る。
- 「見立て」と書いた所は、コードや文書から推した事で、動かして確かめていない。

## 1. 分析の要約

- 足りないのは 4 つである。①項目を指したことを本体のスレッドへ返す道、②サムネイルを探す関数、③絵を読んで透け方を当て、コマを選ぶ部品、④絵だけの窓。どれも今のコードに近い手本が在る。
- 窓は wintf で作る案が、今の部品に最も合う。最前面、フォーカスを取らない表示、画素ごとの透明、DPI、クリックの素通しが wintf に在る。WinUI の側には、背景を透かす窓も、APNG と WebP のコマ送りも無い。ただし、承認済みの `reactor-compact-settings/layout.md:23` は、この窓を `areka-reactor` が作ると書いている。
- 指した知らせは `areka-reactor` の `IUIElement` の出来事で取れる。束縛の指示書に名前を足し、生成し直す。依存は増えない。
- 透け方は、検体の範囲なら `Normalizer` の `Full`（`.pnr` 以外）と `On`（`.pnr`）で足りる。`brief.md` が挙げる `Off` は、透明度を持つ `.pnr` で半透明の縁を不透明にするので合わない。
- ウェーブの約束（`main.rs`・依存・`areka-ghost` の `lib.rs`・`events_allowed.rs` に触れない）は守れる見込みである。

## 2. 今の状態

### 2.1 メニューとスレッド

| 場所 | 今あるもの |
|---|---|
| `crates/areka/src/menu/plan.rs:17-25`・`:38` | 項目は `PlanEntry::Item{id,label,enabled,checked,icon}`。番号から動作を引く表 `actions` を計画が持つ |
| `crates/areka/src/menu/mod.rs:150-163` | `MenuItem`。フォルダもサムネイルも持たない |
| 同 `:246-259`・`:366-384` | `MenuDesk` と、毎回の刻みで回る `register_menu_poll`。ここに系を足せば `main.rs` に触れずに済む |
| `crates/areka/src/menu/reactor_show.rs` | 開いているメニュー `OpenMenu` と、結果を受ける `poll_menu_outcome`。閉じた時点はここで分かる |
| `crates/areka-reactor/src/reactor_thread/menu.rs:332-357` | 計画から行を作る `append_entries`。行を作る時点で番号が分かる |
| `crates/areka-reactor/src/reactor_thread/menu_row.rs:60-102` | 行を作り `Click` をつなぐ `item()`。`dress`（`:144`）は行を `IUIElement` として扱っている |

メニューは reactor のスレッドに在り、キャラクターの窓と本体の処理は別のスレッド（本体のスレッド）に在る。行き来は `Job` と `Event` の列で行い、知らせが届くと本体の刻みが起きる（`reactor_thread/mod.rs:57`）。

### 2.2 一覧とフォルダ

- `crates/areka-ghost/src/catalog.rs:580` は `thumbnail.png` が在るかだけを見て、`Identity.has_thumbnail`（`:139-140`）へ入れる。
- `has_thumbnail` を読む本番のコードは無い。使うのは `catalog.rs`、`catalog_test_support.rs:104`、`catalog_tests.rs`（6 か所）だけである。探す名前を増やしても、今の画面と動作は変わらない。
- `catalog` は公開のモジュールである（`crates/areka-ghost/src/lib.rs:38`）。`catalog.rs` に公開の関数を足せば、`lib.rs` を変えずに `areka_ghost::catalog::…` で呼べる。
- ゴーストの一覧（`ghost_frame.rs:29-43`）は `entry.dir` を手元に持つ。シェル（`shell_frame.rs:66`）とバルーン（`balloon_frame.rs:38-42`）は、途中で `Identity` だけにして `dir` を捨てる。受け渡しの形を変える必要がある。
- 「他のゴーストを呼ぶ」では、既に居るゴーストの行が選べない（`call_ghost_frame.rs:45-76`）。「ゴースト」の一覧の行はいつも選べる。

### 2.3 絵を読む部品（`areka-emo-atlas`）

- `WicDecoderArm` は PNG・JPEG・BMP・GIF・APNG・WebP を中身で見分ける。使うスレッドで COM の初期化が要る。`probe_animation`・`decode_frames`・`decode_first_frame` は公開されている。
- `AnimationLimits` は公開。上限で判定して 1 枚目に縮める `animated::load`（`animated.rs:33`）と `limits::judge`（`limits.rs:239`）は、crate の中だけで見える。
- `Normalizer::normalize` は 1 枚の絵に使える。抜く色を 1 枚目から決め、残りのコマへ当てる `plan`・`apply_to`（`normalize.rs`）は、crate の中だけで見える。
- 1 枚の絵に `Normalizer` を使う手本は `crates/areka-emo-present/src/balloon_marker.rs`、本体から WIC で読む手本は `crates/areka/src/reactor/icon_image.rs` に在る。
- コマ送りは `areka-emo-compose/src/film.rs` に在るが、シェルの面の表に結び付いている。待ち時間の合計が 0 の絵を動かさない判定も、ここに在る（`FilmSkipReason::ZeroTotalDelay`）。絵 1 枚だけを渡して使う口は無い。

**透け方の対応**（`normalize.rs:67-82`）

| 値 | 透明度の情報が在る絵 | 無い絵 | 要件との対応 |
|---|---|---|---|
| `Full` | そのまま | 全体を不透明 | 3.1・3.2 と同じ |
| `On` | そのまま。左上の色は抜かない | 左上と同じ色を抜く | 透明度の無い `.pnr` は 3.3 と同じ |
| `Off` | 透明度を捨て、左上と同じ色を抜く | 左上と同じ色を抜く | 透明度の在る `.pnr` では 3.3 と違う |

透明度を持ち、しかも左上が透明でない `.pnr` は、どの値でも 3.3 のとおりにならない。

**検体で確かめた事**（Pillow で読んだ値）

| 検体 | 左上の 1 点（R,G,B,α） | `On` の結果 |
|---|---|---|
| `konnoyayame` 最上位 | 255,0,0,255（パレット・透明度なし） | 赤が抜ける |
| `konnoyayame` シェル・`StayseeBalloon` | 0,255,0,255（同上） | 緑が抜ける |
| `claudia` のバルーン 2 つ | 0,0,0,0（透明度あり） | そのまま。左上が既に透明なので、抜く処理をしても結果は同じ |

**ゴーストの面の読み込みと `.pnr`**: 本番のコードに `.pnr` を拡張子で見分ける所は無い。透明度の指定は `descript.txt` の `use_self_alpha` で決まり、拡張子では決まらない。サムネイルの `.pnr` の扱いは、この仕様で初めて作る。

### 2.4 wintf の窓

| 要る働き | 今の状態 |
|---|---|
| 最前面 | 印 `StayOnTop`（`window_band.rs:40`）。作る時点で最前面になる（`window_factory.rs:54`） |
| フォーカスを取らない表示 | 印 `ShowWithoutActivation`（`window_factory.rs:64-70`）。本番の手本は `taskbar_button.rs:127-153` |
| 隠す・出す | 印 `WindowHidden`（`window_hidden.rs`）。隠した状態で作れて、出すときも前面を取らない |
| タスクバーと Alt+Tab に出さない | `WindowStyle.ex_style` に `WS_EX_TOOLWINDOW`・`WS_EX_NOACTIVATE` を渡せる |
| 画素ごとの透明 | キャラクターの窓と同じ描き方で出る |
| クリックの素通し | 作るときに `WS_EX_LAYERED` は必ず外れる（`window_factory.rs:46-50`）。素通しには `WS_EX_LAYERED` と `WS_EX_TRANSPARENT` の両方が要る（`win_style.rs` の `apply_layered_companion`）。公開の口 `ClickThroughRegistryHandle::register`（`clickthrough/controller.rs:305`）へ登録し、当たり判定を `HitTest::none()` にすれば、最初の評価の後は素通しになる。評価の前は素通しではない |
| 絵を描く | `BitmapSource` はファイルの道を渡す部品で、抜く色とコマ送りを扱わない。`BitmapSourceResource` は公開で、差し替えると描き直す（`bitmap_source/systems.rs` の `draw_bitmap_sources`）。メモリの画素を WIC の絵に包んで渡せば、描く部品を新しく作らずに済む見立て |
| 画面の情報 | `Monitor` の部品が `work_area` と `dpi` を持つ（`window/monitor.rs:68`） |
| コマの切り替えで起きる | `TickWaker::wake_at`・`wake_after`（`tick_waker.rs:39-46`）。覚えるのは最も早い 1 つだけで、起きたら消えるので、毎回頼み直す（`reactor/desk.rs:75` の注記） |

### 2.5 WinUI の側の窓

- 土台の窓は 2×2 px で不透明度 0 である（`host.rs`）。最前面でフォーカスを取らない窓を reactor のスレッドで作る手本にはなるが、絵を透かして出す窓は無い。
- `menu_picture.rs`（511 行）は、行の絵を別のスレッドで読み、メニューの番号で古い結果を捨てる。流れは手本になる。正方形の止まった絵だけを作るので、部品はそのまま使えない。
- `areka-reactor` は `areka-emo-atlas` にも `dola` にも依存しない。絵を読む処理は `PictureSource`（`api.rs:223-230`）のように関数で渡す必要がある。
- `brief.md` によると、WinUI の `Image` が動かすのは GIF だけである。APNG と WebP は、コマを 1 枚ずつ渡す仕組みが要る。

### 2.6 項目を指した知らせ

- 指示書 `crates/tool-bindings/src/areka-reactor.txt` に `PointerEntered`・`PointerExited`・`GotFocus`・`LostFocus` の名前は無い。生成物の `IUIElement`（`bindings.rs:2115`）にも、これらを呼ぶ関数は無い。`IUIElement` の下に名前を足して `cargo run -p tool-bindings -- areka-reactor` で作り直す。winmd はリポジトリに在るので、依存は増えない。
- つなぐ場所は `menu_row.rs` の `item()` が自然である。解除の物は `Click` と同じ一覧へ入れる。
- 見出しと対象でない行へ移ったときは、前の行の `PointerExited` で消せる。
- **選べない行**: Microsoft Learn によると、部品が当たり判定を受けるには `IsEnabled` が真でなければならない（[Hit testing and input events](https://learn.microsoft.com/windows/apps/develop/platform/xaml/events-and-routed-events-overview#hit-testing-and-input-events)）。選べない行では `PointerEntered` が起きない見込みで、要件 1.7 と合う。
- **測らないと分からない事**: カーソルを乗せただけでフォーカスも動くか。サブメニューを開いたとき最初の行に `GotFocus` が起きるか。行から行へ移るときの出入りの順。

### 2.7 メニューの矩形

- `thread_popups`（`menu.rs:512-550`）は、reactor のスレッドで見えている窓を数え上げ、`GetWindowRect` で矩形を返す。指したときに呼べば、開いている段の全部が取れる。
- 開いた瞬間の矩形は使えない。`reactor-popup-menu/measurements.md:62` に、その矩形が写しに見える位置と合わなかった記録が在る。
- 窓の矩形は影の余白を含む。同 `:125` の記録（拡大率 200%）では、窓の右端が 2900、見える右端が 2878 で、差は 22 px だった。窓の矩形を避けて置けば重ならないが、見た目には 100% 換算で 11 px ほどの隙間が空く。
- 指している行の高さの位置は、今は取れない。行の座標を取る名前（`TransformToVisual` と `ActualHeight` など）を束縛に足すか、カーソルの位置を使う。キーボードで動かしたときは、カーソルの位置を使えない。

### 2.8 重なりの順

- メニューの窓は、開いた時に 1 回だけ最前面を言い直す（`menu.rs:363-390`・`:490-509`）。後から開いたサブメニューは言い直さない（`reactor-popup-menu-followup` 件 3）。
- 開いた後にキャラクターの窓を最前面で出し直すと、キャラクターがメニューより手前に来る（同 件 2・`measurements.md:80`）。サムネイルの窓でも同じ事が起きる。
- 要件 5 でメニューと重ねないので、メニューとサムネイルの上下は見た目に影響しない。後からサブメニューが開いて重なるときは、矩形を取り直して置き直す必要がある。

## 3. 要件と今ある部品の対応

印は、**無**＝作る必要がある、**調**＝測るか調べる必要がある、**制**＝今の作りの制約が在る、**有**＝今の部品で足りる。

| 要件 | 使える部品 | 差 |
|---|---|---|
| 1.1〜1.6・1.8 | `menu_row.rs`・`Event` | **無** 指した知らせ。**調** フォーカスとカーソルの出来事の順 |
| 1.7・1.9 | `enabled`・`checked` | **有** 選べない行では知らせが起きない見込み。**調** 実機での確認 |
| 1.10 | 同じ `MenuPart` を使う | **有** |
| 2.1〜2.4・2.6 | `catalog.rs`・各 `*Entry.dir` | **無** 探す関数。大文字と小文字は Windows のファイルの仕組みで区別されない |
| 2.5 | `WicDecoderArm` | **有** |
| 2.7 | `catalog.rs:580` | **無** 同じ関数を呼ぶ形へ直す。**制** `Identity` の説明は項目を増やさないと書いている |
| 2.8 | — | **無** メニューが閉じたら読んだ絵を捨てれば満たす |
| 3.1・3.2 | `Normalizer`＋`Full` | **有** |
| 3.3 | `Normalizer`＋`On` | **有** 左上が不透明で透明度を持つ `.pnr` だけ **無** |
| 3.4 | `plan`・`apply_to` | **制** crate の外から呼べない |
| 3.5・3.6 | — | **有** `.pna` と `descript.txt` を読まなければよい |
| 3.7 | wintf の窓 | **有** |
| 4.1〜4.5 | `decode_frames`・`LoopCount`・`TickWaker` | **無** 経過した時間からコマを選ぶ関数 |
| 4.6 | `film.rs` の判定 | **無** サムネイル用の判定と記録 |
| 4.7 | `AnimationLimits` | **制** 判定する関数が crate の外から呼べない |
| 4.8 | `icon_image.rs` の `decode` | **有** 動く GIF は `probe_animation` の対象外 |
| 5.1〜5.3・5.5〜5.7 | `thread_popups`・`Monitor` | **無** 置く位置と大きさの計算。**制** 行の位置が取れない |
| 5.4・5.8 | `Monitor.dpi` | **無** 計算だけ |
| 5.9 | `StayOnTop` | **制** 2.8 の上げ直し |
| 6.1 | `ShowWithoutActivation` | **調** 窓の出し入れでメニューが閉じないか |
| 6.2 | `ClickThroughRegistryHandle` | **制** 最初の評価の前は素通しでない |
| 6.3 | `WindowStyle` | **有** |
| 6.4〜6.6 | `menu_picture.rs` の流れ | **無** 読むスレッドと、古い結果を捨てる番号 |
| 6.7 | `poll_menu_outcome` | **無** 閉じたときの片付け |
| 6.8・6.9 | — | **有** Win32 の道に手を入れなければよい |
| 7.1〜7.7 | `tracing` | **無** 記録と、1 回の表示で 1 度だけ残す控え |
| 8.1 | 純粋な関数に分ける | **無** 試験 |
| 8.2・8.3 | `crates/areka/tests/reactor_menu_real_run.rs` ほか | **無** 項目を指して写しを取る手順 |
| 8.4〜8.6 | `book/src/usage-menu.md`・`book/src/authors.md`・`doc/settings-map.md:266`・`:527` | **無** 文書の追記 |

## 4. 実装の案

### 案 A: `areka-reactor` の中で窓まで作る

reactor のスレッドで行の出来事を受け、同じスレッドでサムネイルの窓も出す。

- ✅ 承認済みの `layout.md:23` の割り当てと合う。
- ✅ 行の位置と段の矩形を、スレッドをまたがずに使える。
- ❌ 背景を透かす窓が無い。Popup や Flyout を使うと、開いているメニューを閉じさせるおそれが在る（調）。
- ❌ APNG と WebP のコマ送りを、`WriteableBitmap` とタイマーで作る必要がある。
- ❌ 絵を読む関数を外から渡す口が要る。依存は約束により足せない。
- ❌ サムネイルの窓が `thread_popups` に入る。最前面の言い直しと段の矩形から、除く処理が要る。

### 案 B: 本体のスレッドだけで行う

`areka-reactor` を変えず、本体がカーソルの位置とメニューの窓を見て項目を当てる。

- ✅ 束縛と `areka-reactor` に触れない。
- ❌ 窓の矩形からは、どの行を指しているか分からない。キーボードの選択も分からない。要件 1.2・1.7・1.8 を満たせない。

### 案 C: 指した知らせは `areka-reactor`、窓は wintf

`areka-reactor` は、番号・行の位置・段の矩形だけを返す。ファイルを探す、読む、置く、描く処理は `crates/areka/src/menu/` の新しいファイルに置く。

- ✅ 2.4 の部品が使える。`crates/areka` は `wintf`・`areka-emo-atlas`・`dola`・`areka-ghost` に既に依存している。
- ✅ サムネイルの窓はメニューと別のスレッドに在り、`thread_popups` に入らない。
- ✅ 位置・コマ・出し入れの判断を、窓を出さない関数として試験できる（要件 8.1）。
- ❌ 知らせがスレッドをまたぐので、届いた時点で既に別の行へ移っている場合が在る。番号で古い知らせを捨てる必要がある。
- ❌ クリックの素通しは、登録してから効くまでに間が在る。
- ❌ `layout.md:23` の割り当てを変えることになる。

### 比べた結果

要件 1 の全部を満たせるのは案 A と案 C である。画素ごとの透明（3.1）、APNG と WebP のコマ送り（4）、クリックの素通し（6.2）の部品が既に在るのは案 C の側なので、設計では案 C を第一の候補にするのがよい。

## 5. 触るファイルと約束

### 5.1 行数（目安は 1 ファイル 1,000 行以下・`structure.md:189`）

| ファイル | 今の行数 |
|---|---|
| `crates/areka/src/menu/mod.rs` | 500 |
| `crates/areka/src/menu/plan.rs` | 179 |
| `crates/areka/src/menu/reactor_show.rs` | 333 |
| `crates/areka/src/menu/{ghost,call_ghost,shell}_frame.rs` | 102・82・124 |
| `crates/areka-reactor/src/api.rs` | 515 |
| `crates/areka-reactor/src/foundation.rs` | 385 |
| `crates/areka-reactor/src/reactor_thread/{mod,menu,menu_row}.rs` | 617・575・246 |
| `crates/areka-ghost/src/catalog.rs` | 639 |
| `crates/areka-ghost/src/catalog_tests.rs` | 817 |

どれも余裕が在る。`catalog_tests.rs` へ探し方の試験を足すと目安に近づくので、別の試験のファイルに分けるとよい。`menu_picture_tests.rs`（925）、`tray_tests.rs`（918）、`trigger_flow_tests.rs`（937）には足さない方がよい。`crates/areka-reactor/src/bindings.rs`（3,621）は生成物で、既に目安を超えている。

### 5.2 約束との関係

| 触らない約束 | 結果 |
|---|---|
| `crates/areka/src/main.rs` | 触れずに済む。系は `register_menu_poll` で足す |
| `Cargo.lock` と依存 | 触れずに済む。案 C では要る依存が既に在る |
| `areka-ghost` の `lib.rs` | 触れずに済む。`catalog` は公開のモジュールである |
| `areka-kanade` の `events_allowed.rs` | 関係しない |

ウェーブの表（`roadmap.md:104`）が挙げる範囲の外で、触る可能性が在るもの:

- `crates/tool-bindings/src/areka-reactor.txt` と生成物の `bindings.rs`（必ず要る）。
- `crates/areka-reactor/src/{bridge,foundation}.rs`（知らせを返す道による）。`api.rs` に公開の型を足すなら `areka-reactor` の `lib.rs` の公開の一覧も要る。
- `crates/areka/src/reactor/icon_actions.rs`（`Notice` に種類を足す場合。`dispatch` の場合分けが漏れなしで書かれている）。
- `crates/areka-emo-atlas`（上限の判定と抜く色を公開する場合）。
- `crates/tool-bindings/src/areka.txt` と生成物（WIC の `CreateBitmapFromMemory` を使う場合。今の束縛では使えない枠になっている）。

C52 の表で、ほかの仕様がこれらを挙げている所は見つからなかった。

## 6. 設計で決めること

1. **窓を作る側**: wintf（案 C）か `areka-reactor`（案 A）か。案 C なら `layout.md:23` の割り当てを変えるので、開発者の承認が要る。
2. **知らせを返す道**: `Notice` に種類を足すか、`Event` を足してメニューの札（ticket）の置き場に最新の 1 件を入れるか。後者は閉じたメニューの知らせを捨てやすく、`icon_actions.rs` に触れない。前者は `bridge.rs`・`foundation.rs` の変更が少ない。
3. **知らせの中身**: 番号だけか、行の矩形と段の矩形も一緒に送るか。`thread_popups` は reactor の側に在るので、一緒に送ると本体の側に同じ数え上げを作らずに済む。
4. **行の高さの位置**: 行の座標を取る束縛を足すか、カーソルの位置で代えるか。キーボードの選択（1.2）を考えると前者が合う。
5. **サブメニューが後から開いたとき**: 矩形をいつ取り直すか。指した時だけか、段が増えた時にも取り直すか。
6. **サムネイルの場所の持ち方**: `MenuItem` と `PlanEntry` に欄を足すか、番号から場所を引く表を `actions` の隣に置くか。`MenuItem` に足すと、作っている所と試験の全部を直す。
7. **探す時**: 一覧を作る時に全部を探すか、指した時に探すか。要件 2.7 があるので、探す関数は 1 つにして両方から呼ぶ。全部を探すと、1 項目につき最大 8 回（ゴーストは 16 回）ファイルを確かめる。フォルダの中身を 1 回読む形でも代えられる。
8. **上限の判定と、全部のコマへの抜く色**: 次の 3 つから選ぶ。
   - `areka-emo-atlas` の関数を公開する。決まりが 1 か所に残る。
   - 公開の `bake` へ 1 枚だけ渡す。余白を切って頁に詰めるので、頁の大きさの上限が加わり、記録に全体の道が残らない。
   - `crates/areka` に小さな判定を作る。シェルの絵と決まりが 2 つに分かれる。
9. **左上が不透明で透明度を持つ `.pnr`**: `Normalizer` に扱いを 1 つ足すか、`On` で済ませるか（7 節の 1 と合わせて決める）。
10. **絵の描き方**: `BitmapSourceResource` を差し替えるか、wintf に画素を直に渡す部品を足すか。コマごとに作り直すか、全部のコマを先に作るかも決める。
11. **読むスレッド**: 本体に専用のスレッドを 1 本置くか、`WintfTaskPool` を使うか。続けて指したときは、最後の 1 件だけを読む形が要る。
12. **窓の寿命と素通し**: 1 枚を隠して使い回すか、出すたびに作るか。素通しが効く前に見せない手順が要る。
13. **キャラクターの上げ直し**（5.9）: サムネイルの窓も上げ直すか、メニューと同じ制約として残すか。

### 調べが要る事（Research Needed）

最初の 2 つは、実装の最初のタスクとして実機で測るのがよい。結果しだいで窓の作り方が変わる。

- 別のスレッドで最前面の窓を出し、隠し、大きさを変えたとき、メニューが閉じないか。
- 行の出入りの出来事の順と、カーソルを乗せたときにフォーカスも動くか。選べない行と見出しでどうなるか。
- 後から開いた段の矩形が落ち着く時点。
- `ClickThroughRegistryHandle` の評価が、メニューが開いている間も回るか。`HitTest::none()` の窓で素通しになるか。
- `BitmapSourceResource` にメモリの画素から作った絵を渡す手順と、別の crate の束縛の型を渡せるか。
- サムネイルの窓を足したとき、「最後の窓が閉じたら終わる」類いの判定に影響しないか。
- `TickWaker` でコマごとに起こしたときの CPU の使用量。
- 段が影の余白の分だけ重なって並ぶとき、横の隙間がどう見えるか。

## 7. 要件の見直しが要りそうな所

1. **3.3「完全に同じ色」**: 透明度まで同じ画素だけを抜くのか、RGB だけで比べるのかが読めない。`Normalizer` は、透明度を掛けた後の B・G・R・α の 4 バイトで比べる。半透明の画素では、元の色が違っても同じ 4 バイトになる場合が在る。検体の `.pnr` では、どちらでも結果は変わらない。
2. **`brief.md` の `Off` の記述と 3.3・A3**: `Off` は透明度を捨てるので、`claudia` の絵で要件と違う結果になる。要件の側が正しく、設計で `brief.md` のこの記述を使わないようにする。
3. **5.9 と今のメニューの制約**: キャラクターの上げ直しで、今はメニュー自身も隠れる。文面どおりに満たすには、メニューが開いている間の上げ直しにも手を入れる必要がある。
4. **1.6 と、サムネイルや段の隙間へのカーソルの移動**: カーソルがメニューの外へ出ても選択の印が残るかは、測っていない。印が残るなら 1.3 により出し続け、残らないなら消す。
5. **1.2・1.8 と `GotFocus`**: カーソルを乗せたときにフォーカスも動くなら、2 つの出来事が同じ行で起きる。「後から指した方」の決まりで結果は変わらないが、カーソルが離れた時に何を「指している」とみなすかを決める必要がある。
6. **1.9 と選べない行**: 「他のゴーストを呼ぶ」では、既に居るゴーストの行が選べない。1.7 により、ここでは今のゴーストのサムネイルが出ない。文面は「選べる項目であれば」と書いていて矛盾はしないが、利用者には一覧によって出方が違って見える。
7. **5.1「同じ高さの辺り」**: 試験（8.1）で確かめるには、行の上端に絵の上端を合わせる、などの決まりが要る。
8. **5.1・5.2 の「重ならない」**: 影の余白を含む窓の矩形と、見える範囲のどちらで測るかが書かれていない。窓の矩形なら重ならないが、隙間が空く。
9. **5.2・5.5・5.6 の順**: 右に元の大きさで入らず左に入るときは左、両方に入らないときは縮める、とは読める。高さだけが超えるときに、どちらの側を選ぶかは「広く出せる側」だけでは決まらない場合が在る。左右が同じ広さのときの決まりも無い。
10. **6.2 と素通しが効くまでの間**: 文面は例外を認めていない。窓を見せる前に素通しを効かせる作りが要る。
11. **2.2 の優先順（A1）**: ukadoc は、`manual/directory` では最上位に、`manual/ghost` では `ghost/master/` に `thumbnail.png` を載せていて、優先順は書いていない。検体の `emily4` では、最上位が 300×400、`ghost/master/` が 200×40 である。
12. **2.7 の効果**: `has_thumbnail` を読む本番のコードは無い。この要件を満たしても利用者に見える変化は無く、後の仕様のための土台になる。
13. **4.6・4.7 と 7.2・7.3 の記録の段**: 7 は「警告として」と書き、4.6・4.7 は「記録する」とだけ書いている。7.5 の「1 回だけ」が 4.6・4.7 にも掛かるかが読めない。
14. **窓を作る側**: 要件はどちらが窓を作るかを書いていない。`layout.md:23` と食い違う案を選ぶときの承認を、要件の討議か設計の討議のどちらで取るかを決めておくとよい。

## 8. 規模と危険

| 項目 | 見立て | 理由 |
|---|---|---|
| 規模 | **M** | 手本の在る部品をつなぐ作業が多いが、知らせ・読み込み・位置・コマ・窓の 5 つに手を入れる |
| 危険 | **中** | 窓の出し入れがメニューを閉じないかと、フォーカスの出来事の順が、実機でしか分からない |

危険を下げるには、最初のタスクで仮の窓を出し、6 節の「調べが要る事」の先頭 2 つを測るとよい。

## 9. 設計へ渡すこと

- 第一の候補は案 C である。`layout.md:23` との食い違いは、設計を始める前に開発者の判断が要る。
- 位置と大きさ、コマの選び方、透け方の選び方、出し入れの判断は、窓も時計も使わない関数に分ける。
- 透け方は `.pnr` 以外を `Full`、`.pnr` を `On` で始め、3.3 の残りの 1 つの場合を 7 節の 1 の答えに合わせて足す。
- 探す関数は `areka-ghost` の `catalog.rs` に 1 つだけ置く。

## 10. 分析の後に分かったこと

- **SSP の実測（2026-12-27・プロパティ `ghostlist(ゴースト名).thumbnail`）**: 最上位の `thumbnail.png` が `ghost/master/` より先に使われる（`emily4`）。`thumbnail2.png`〜`thumbnail9.png` を持つゴースト（`dekai_pink_maid`）では、読むたびに違うファイルが返る。7 節の 11 は、これで答えが出た。
- **要件の直しで済んだもの**: 7 節の 1・4・5・7・8・9・13。要件 5 は番号が変わり、旧 5.5 は 5.5 と 5.6、旧 5.6〜5.9 は 5.7〜5.10 になった。1〜6 節の番号は旧番号のままである。
- **設計で決めること 14**: 要件 6.2 には例外が無いので、クリックの素通しが効いた後で窓を見せる手順を、6 節の 12 と合わせて決める。
- **開発者の決め（2026-12-27）**: 窓は wintf で作る（6 節の 1 は案 C で決着）。番号付きの絵も候補に入れ、指すたびに無作為に選ぶ。キャラクターの出し直しでは、メニューと同じ制約を認める（6 節の 13 と 7 節の 3 は決着）。選べない項目では出さない。透明度を持つ `.pnr` は、透明度を残して左上と同じ色も抜く（6 節の 9 は、`Normalizer` の `On` だけでは足りない）。
- **無作為の選び方と試験**: 選ぶ関数は乱数の値を引数で受け、試験で結果を固定できるようにする。依存は足さない。

## 11. 設計の段で調べたこと（2026-12-27）

- **使ったスキル**: `kiro-spec-design`（調べ方は、今の仕組みへの足しなので軽い方）、`japanese-writing`。
- **調べ方**: ソースを読むことと検索だけ。組み立て・試験・実機の確かめはしていない。

### 確かめた口

| 口 | 場所 | 分かったこと |
|---|---|---|
| `ClickThroughRegistryHandle::register` | `wintf/src/ecs/clickthrough/controller.rs` | 登録だけをする。`WS_EX_LAYERED`・`WS_EX_TRANSPARENT` は後の非同期の判定で付き、付いたかを知る公開の口は無い |
| 窓の生成 | `wintf/src/runtime/window_factory.rs:46`・`:112` | 拡張スタイルの `WS_EX_LAYERED` は生成時に必ず落とす。スタイルを当ててから `ShowWindow` を呼ぶ。失敗は `WindowCreationFailed` と `error!` |
| `apply_layered_companion`・`apply_click_through` | `wintf/src/win_style.rs:79`・`:105` | crate の中だけの関数。続けて呼べば素通しになる |
| `BitmapSourceResource`・`draw_bitmap_sources` | `wintf/src/ecs/widget/bitmap_source/resource.rs:12`・`systems.rs:77` | 乗算済み BGRA を `Arrangement.size` の大きさに描く。`BitmapSource` の部品は要らない |
| `BitmapSource` の hook | 同 `bitmap_source.rs:50` | 付けるとパスから 1 枚を読む仕事が走る。この機能では付けない |
| `CreateBitmapFromMemory` | `wintf/src/bindings.rs:5818` | 使えない穴埋めの欄。`tool-bindings` の一覧に足す必要がある |
| `WintfTaskPool`・`WicCore` | 同 `task_pool.rs`・`wic_core.rs` | 結果を送ると刻みが起き、`Input` 段で World に入る。`WicCore` は MTA をプロセスの終わりまで保つ |
| `WindowHidden` | `wintf/src/ecs/window/window_hidden.rs` | 付け外しは刻みの後に前面を取らずに反映される。設計では使わない（悪い結果のときの代わり） |
| `Monitor` | `wintf/src/ecs/window/monitor.rs:68` | 作業領域と DPI を持つ部品 |
| `TickWaker::wake_at` | `wintf/src/ecs/world/tick_waker.rs:53` | 預かるのは全体で最も早い 1 つ |
| `thread_popups` | `areka-reactor/src/reactor_thread/menu.rs:512` | 見えている最上位の窓の矩形（影を含む）。土台の窓・文章の窓・設定の窓は除く |
| `animated::load`・`judge` | `areka-emo-atlas/src/animated.rs:35`・`limits.rs:239` | crate の中だけ。縮めた理由は中で記録し、呼び手へ返さない |
| `Normalizer::plan`・`apply_to` | `areka-emo-atlas/src/normalize.rs:67`・`:94` | crate の中だけ。`AlphaRule` の 2 つの欄で、要件 3.1〜3.4 の 2 通りを表せる |
| `pick_index` | `areka-session/src/boot_resolve.rs:351` | 公開の関数。標準ライブラリだけで動き、`areka` は `areka-session` に依存済み |
| `MenuItem` を組む所 | `crates/areka/src` を検索 | 79 行。欄を足すとその全部を直すことになる |

### まとめた・使い回した・減らした物

- **まとめた**: 探し方を 1 つの関数にし、一覧の `has_thumbnail` とメニューの両方で使う。上限の判定と縮める段は `animated.rs` の 1 か所のままにし、焼きの段と共用する。
- **使い回した**: 裏の仕事・描画・手前の帯・前面を取らない窓・起床の予約・無作為の番号は、今在る物を使う。
- **減らした**: 読んだ絵の控え、窓の使い回し、出すまでの待ち時間、素通しの付け外しは作らない。

### 設計での決め

| 決め | 選ばなかった案 | 理由 |
|---|---|---|
| 知らせは受け口に最新の 1 つだけ置く | `Notice` で順に流す | 途中の行の知らせが溜まらず、閉じたメニューの知らせは受け口と一緒に消える |
| 絵ごとに窓を作り直す | 1 枚の窓を隠して使い回す | 大きさの変更・画面をまたぐ移動・前の絵の残りの状態が要らない |
| 素通しは窓の生成の中で当てる | 登録して後の判定に任せる | 見えてから素通しになるまでの間が無い。フレームを遅らせる手順も要らない |
| 窓と絵の大きさは物理 px で持つ | `BoxStyle`（DIP）で持つ | DIP へ割って掛け直すと、切り上げで 1 px 増えることがある |
| `.pnr` は透明度を掛ける前の値で比べる | 掛けた後の値で比べる | 半透明の別の色が同じ値になり、誤って抜ける |
| `ItemBody` に枝を足す | `MenuItem` に欄を足す | サムネイルに関わらない所を直さずに済む |

### 残る心配

- 実機で決まる 4 つの仮定と、悪い結果のときに変えることは、`design.md` の「最初のタスク」と「Open Questions」に書いた。
- `completed/reactor-compact-settings/layout.md` は、完了した spec の記録なので直さない。割り当ての変更は要件の A11 に在る。
- ほかの 5 本（`msix-single-application`・`composite-shell`・`text-typesetting`・`mcp-shiori-query`・`balloon-break-position`）の文書を、`areka-emo-atlas`・`wintf`・`tool-bindings`・`areka-reactor`・`catalog.rs` で検索した。変更する対象としての記載は無い。`composite-shell` は `areka-emo-atlas` を「変更しない」と書いている。

## 12. 設計の討議で決めたこと（2026-12-27 承認）

- **読み込みは同時に 1 枚だけ**: 行を素早くなぞったときに、捨てるだけの読み込みが並んで走るのを防ぐ。`WintfTaskPool` は論理 CPU の数だけスレッドを持ち、ゴーストの窓を作る処理も使う。重い絵の直後に指した絵は、読み終わりを待つ。
- **`Identity::has_thumbnail` は消す**: 本番のコードに読み手が無く、残すとメニューを開くたびに全部のゴーストのフォルダを読む。要件の旧 2.7 を外したので、旧 2.8・2.9 は 2.7・2.8 になった。この節より前の番号は旧番号のままである。
- **影の幅の隙間は許す**: 影の幅を決め打ちして詰めると、Windows の更新で重なるおそれがある。
