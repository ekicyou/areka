# 設計の検証: tasktray-icon

- 対象: `design.md`（685 行）・`requirements.md`（要件 1〜11）・`research.md`・`brief.md`・`roadmap.md` の C42 の行
- 突き合わせたコード: `crates/areka-reactor/src/`（`api.rs`・`bridge.rs`・`foundation.rs`・`ledger.rs`・`reactor_thread/{mod,host,app,menu,notify_icon}.rs`・`lib_tests.rs`）／`crates/areka/src/`（`menu/{trigger,reactor_show,captions,win32,mod,runtime_guide}.rs`・`reactor/{mod,desk}.rs`・`taskbar_button.rs`・`main.rs`）／`crates/areka-session/src/`（`app_exit.rs`・`seat_closing.rs`・`ghost_seats.rs`・`reload.rs`・`hooks.rs`）／`crates/areka-placement/src/{seat,seat_windows}.rs`／`crates/wintf/src/ecs/window/window_band.rs`／`crates/areka-sakura/src/talk_path.rs`／`crates/areka-emo-atlas/src/`／`crates/areka-ghost/src/catalog.rs`／`crates/tool-bindings/src/*.txt`／上流 `windows-reactor` 0.101.0 の `native/notifyicon/mod.rs`・`native/app/application.rs`
- 進め方: 対話なし。ソースを読んだだけで、ビルド・テスト・実機の走りはしていない。

## まとめ

設計が頼る今の関数は、どれも書かれたとおりの形・公開の範囲・スレッドで在った。境界（`areka-reactor` は席もゴーストも知らない）・依存の向き・同じウェーブとの約束（`main.rs`・`taskbar_button.rs`・`mcp/resolve.rs`・`Cargo.*` に触らない）も守られていて、要件 1〜11 の全部に担当の部品が在る。重い指摘は 3 件で、どれも構造を変えずに直せる。

**判定: GO**（重い指摘 3 件を設計の話し合いで `design.md` に入れてから、タスクの生成へ進む）

## 重い指摘

### 重い指摘 1: 右クリックのメニューの要（前面の権利と開く位置）が測られておらず、外れたときの受け方が書かれていない

- **懸念**: アイコンの右クリックから実際に開くまでに、reactor のスレッド → 主スレッド → SHIORI への項目名の問い合わせ（上限 1 秒・`captions.rs` の `QUERY_TIMEOUT`）→ reactor のスレッド、と渡る。前面を取るのは最後の `MenuPart::open` の `SetForegroundWindow(host)` だけで、断られても `debug` を残して開く。アイコンを押したアプリに渡される「前面へ出てよい」権利は、次の利用者の入力などで無くなると Windows の文書に在るので、問い合わせを待つ間に無くなりうる。キャラクターの窓は areka 自身が押されるので、今の実測はこの場合の裏付けにならない。設計は「まだ測っていないこと」に権利を挙げながら「どれも設計の形は変えず」と書き、外れたときの手を持たない。開く位置も同じで、今の測り（`reactor-popup-menu` の P5）は作業域の内側の角だけ。アイコンの座標はタスクバーの上＝作業域の**外**で、この場合は測っておらず、「まだ測っていないこと」にも E2E にも無い。
- **影響**: 権利が無いと、外を押してもメニューが閉じず、キーも効かない（3.5・3.8）。位置が外れると 3.4 に反する。どちらもこの spec の中心の働きで、終わりの実機の走りで分かると `receiver` と `menu.rs` の受け渡しを作り直すことになる。
- **提案**: ⑴ 実装の初めのほうのタスクに短い確かめを置く（本物のアイコンを右クリック・問い合わせの答えをわざと遅らせて、その間マウスを動かす・外を押して閉じるか・開いた矩形）。⑵ 外れたときの枝を先に書く。権利: `WM_CONTEXTMENU` を受けたその場で、今の前面の窓を控えてから土台の窓を前面にし、`MenuPart` は控えた窓を戻し先に使う。メニューを開かずに終わったとき（席が無い・結線が無い・途中など）も前面を戻す。位置: 点を作業域の端へ寄せてから渡す。⑶ E2E の 3 に「アイコンの近くに開き、画面とタスクバーからはみ出さない」を足す。
- **追跡**: 要件 3.4・3.5・3.8
- **根拠**: design.md「menu の開き元と tray_open」の Risks・「まだ測っていないこと」・E2E の 3／`crates/areka-reactor/src/reactor_thread/menu.rs` の `MenuPart::open`・`restore_foreground`

### 重い指摘 2: 通知領域の呼び出しが「すぐ断る」前提で、待たされて断られる場合と、断られた理由を返す口が無い

- **懸念**: `Shell_NotifyIconW` はエクスプローラーへ知らせを送って返事を待つ呼び出しで（設計も「入れ子の安全」でそう書いている）、エクスプローラーが詰まっていると数秒待ってから断られる、というのが見立て（Windows の作りの知識。この机では測っていない）。設計では、登録・出し直し・2 秒ごとの試し直しの全部が、WinUI3 のメニューを出すのと同じ reactor のスレッドで、断られたアイコンを続けて全部試す。席が 3 体なら 1 回の試し直しで 3 回続けて待ち、2 秒後にまた始まる。停止のときも `shut_down` の先頭で全部を消すので、待ちの和が停止の上限 3 秒（`desk.rs` の `STOP_LIMIT`）を越えうる。もう 1 つ、`TrayPort::shell` の戻りは真偽だけで、「断られた」の理由も「待たされたか」も表に届かない。Monitoring の `tray_icon_refused` の `error` の欄と、要件 6.2・6.4 の「理由を含む記録」は、この口のままでは書けない。
- **影響**: 断られ続けている間、キャラクターからのメニューも遅れるか出ない（6.3 に反する）。終了のときに `reactor_stop_timeout` が出る。
- **提案**: ⑴ `TrayPort::shell` を `Result<(), ShellRefusal>` の形にし、理由の文と「待たされた（時間切れ）か」を持たせる。⑵ 時間切れで断られたら、その回の残りのアイコンは試さずに次の時計へ回し、次の回は続きのアイコンから始める（すぐ断られた場合は今の設計どおり全部を試す）。時計は呼び出しが戻ってから置き直す。⑶ 停止のときの片付けも、時間切れが 1 回出たらそこでやめて窓を壊す。やめたことは記録に残す。⑷ 代役のテストに「時間切れで断られる」を足す。
- **追跡**: 要件 6.2・6.3・6.4・1.8
- **根拠**: design.md「tray」の `TrayPort`・「当てる手順」・停止の行・Monitoring の表・決めの 12／`crates/areka/src/reactor/desk.rs` の `STOP_LIMIT`

### 重い指摘 3: 知らせを `pump` の中で行うと、メニューが閉じた直後の右クリックを取りこぼす

- **懸念**: 設計は `desk::pump` が `foundation.pump` の直後に `take_notices` を取り、その場で `icon_actions` へ渡す。ところが、開いていたメニューの結果を読んで「表示中」の旗を降ろすのは `reactor_show::poll_menu_outcome` で、今の並びは `pump`（`ReactorPumped`）の**後**（`menu/mod.rs` の `register_menu_poll`）。「メニューが閉じた」と「アイコンの右クリック」がこの順で同じ刻みに届くと、先に閉じたことが分かっているのに旗がまだ立っていて、右クリックは `menu_in_flight` で捨てられる。
- **影響**: メニューを開いたまま別のアイコンを右クリックすると、時々何も起きない。要件 3.7 が捨ててよいのは「閉じたことを areka が受け取る**前**に届いた」知らせだけなので、この場合は 3.1 に反する。主スレッドの刻みが詰まったときほど起きやすく、再現しにくい。
- **提案**: `pump` は知らせを受け取るところまでにし、`icon_actions` の振り分けを `poll_menu_outcome` の後に並べた別の系にする（`reactor::register` か `register_menu_poll` に `.after(...)` を 1 つ）。`tray_open_tests.rs` に「閉じた結果と右クリックが同じ刻みに届いたら、新しいメニューが開く」を足す。手前へ出す働きと閉鎖要求は、この並びでも同じ刻みのうちに済む。
- **追跡**: 要件 3.1・3.7
- **根拠**: design.md「icon_actions」の 1 つめの行・図の `Events --> Desk --> Actions`／`crates/areka/src/menu/mod.rs` の `register_menu_poll`・`crates/areka/src/menu/reactor_show.rs` の `poll_menu_outcome`

## 軽い指摘（重い指摘とは別・直し方は決まっている）

1. **土台が途中で終わったときのアイコンの残り**（「tray」の停止の行）: 巻き戻りや入口の思わぬ戻りのとき、上流は入口から戻る前に受ける窓を壊し、`teardown` はその後に走る。持ち主の窓が無くなった後の `NIM_DELETE` は効かない見込みで、アイコンがしばらく残る。差し替えた窓の処理が `WM_DESTROY` を受けたとき（窓がまだ在る時点）に、登録済みのものを消してから上流へ渡す、と書く（6.5・1.8）。
2. **実機の走りの関数の表が変更の一覧に無い**（Modified Files）: E2E の 1 は `Shell_NotifyIconGetRect` を使うが、`crates/tool-bindings/src/areka.dev.txt` には無い（在るのは `areka-reactor.dev.txt` だけ）。`areka.dev.txt` → `crates/areka/tests/support/bindings.rs` を足す。
3. **同じ名前の trait**（「tray」）: `reactor_thread/notify_icon.rs` に、中身の違う `trait TrayPort` が既に在る。新しい方を別の名前（例: `IconShell`）にする。
4. **`resolve` の返すパス**（「icon_image」）: `canonicalize` した場所は `\\?\` で始まる。`LoadImageW` が読めるかは確かめていないので、`canonicalize` は囲いの判定にだけ使い、返すのは解いたままのパス、と書く。
5. **画素の行の幅**（「icon_image」の `decode`）: `DecodedImage` は `stride` を持ち、`IconPixels` は持たない。行の余りを詰めて渡すことを 1 行書く。
6. **関数の表の「外す」の書き方**（Modified Files）: 「使い手の消える `EnumWindows` ほか」の「ほか」を名指しにする。受ける窓を探すのに要る `EnumThreadWindows`・`GetCurrentThreadId` と、`menu.rs` が使う `IsWindowVisible`・`GetWindowThreadProcessId` は残す。
7. **ANI の絵**（E2E の 2・「まだ測っていないこと」）: ANI の取っ手が通知領域で 1 コマ目として出るかは測っていない。出なかったときの手（1 コマ目を `DrawIconEx` などで画素へ起こして普通のアイコンにする）を 1 行書き、検体の `.ani` を自前で作ることも書く。
8. **同じ絵の失敗の繰り返し**（「tray」・Error Strategy）: 使えない絵のアイコンが同時に登録も断られていると、試し直しのたびに絵を読み直して `tray_icon_image_unusable` を繰り返しうる。試し直しでは読めている取っ手を使い回し、読み直すのは中身の変化・寸法の変化・立ち上げ直しのときだけ、と書く。

## 確かめて問題の無かったこと

- `on_taskbar_close` は公開で、第 2 引数は使われず、席の無い場合と重なりも受ける。`quit_app` は窓を消した直後に `FirstExit` を 1 度だけ挿し、その後の `main` の待ちの間も reactor のスレッドは生きている（1.4 の最後の 1 体が成り立つ）。
- 席の名前と今のゴーストの書き込みは、`allocate`・`seat_session`・`reseat_session`・`rewrite_seat_names` のどれも部品の入れ直し。中身だけを書き換えるのは `hooks.rs` のバルーンの決めだけで、アイコンには関わらない。ネットワーク更新も読み直しの名前の段を通る。
- `seat_windows_epoch` が進むのは席の窓を閉じるときだけで、見え方の変化では進まない。`unseat` は窓を閉じて席の entity を壊すまでを 1 つの呼び出しで行う。
- `interpret` は、問うていない `popupmenu.visible` を「出す」と扱うので、アイコンの問い合わせから外しても崩れない。
- 標準のメニューの持ち主 `TaskbarButtonWindow` は同じクレートの中で公開されていて、`taskbar_button.rs` を触らずに引ける。主スレッドの窓なので `TrackPopupMenuEx` の持ち主になれる。
- `BandOp::Raise` は、裏のプロセスからでも手前へ出せる手順になっている。
- 上流は reactor のスレッドを COM の STA で初期化する（`decode` の前提）。上流が `TaskbarCreated` を受けると出し直しの失敗で落ちるので、渡さない決めは正しい。
- 上流の綴りの見張り（`lib_tests.rs`）は `windows_reactor` の綴りだけを見るので、受ける窓の題名を新しいファイルに書いても赤にならない。

## 良い点

1. **差を小さく閉じている**: メニューの違いを開き元の 1 つの型（生き死に・持ち主の窓・記録の欄）に閉じ、閉鎖要求は窓の列挙ごと消して今の「すべて終了」の関数へ渡す。7.2 が作りから成り立ち、キャラクターの側の動き（3.13）も変わらない。
2. **当てる手順が 1 つ**: 書き直し → だめなら登録 → 版の指定、の 1 本に、はじめの登録・書き直し・立ち上げ直し・試し直し・拡大率の変化をまとめている。「断られたと返ったが実は登録されていた」場合も、次の書き直しで正しい状態へ戻る。いちばん不確かだった上流の窓の差し替えと停止は、先に走らせて確かめてある。

## 最終の判定

**GO**。今の仕組みとの継ぎ目に間違いは無く、規模の見立て（24・上限 30）も守られている。重い指摘 3 件は、確かめの順と外れたときの枝（1）・口の戻りの型と試し直しの打ち切り（2）・系の並び（3）で、どれも部品の分け方を変えずに `design.md` の書き足しで済む。

次の手順:

1. 設計の話し合いで、重い指摘 3 件・軽い指摘 8 件・`design.md` の「未決の項」5 件を決め、`design.md` に入れる。未決の 5 件の仮の答えを覆す材料は、この検証では見つからなかった。
2. `/kiro-spec-tasks tasktray-icon` でタスクを作る。重い指摘 1 の確かめは、メニューの結線より前のタスクに置く。
