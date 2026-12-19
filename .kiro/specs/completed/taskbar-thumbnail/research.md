# ギャップ分析: taskbar-thumbnail

- 調べた日: 2026-12-18（作業木の頭 `6634425da`＝main `0bc5cd0c5` の上）
- 入力: `requirements.md`（未承認の下書き）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`）
- 結論の扱い: 案と判断の材料を並べる。決めるのは要件ディスカッションと設計の段。

## 1. 分析の要約

- **在る物で足りる所が多い**。タスクバー用の窓（`crates/areka/src/taskbar_button.rs`）、「窓に関数を差す部品」の型（wintf の `OnCloseRequest`・`OnSessionEnd`）、縮小図のゴーストの選び方（`orderless_target_seat`＝交代モードの表示中の席、無ければ起きた順の先頭）、題名の名前（`GhostSeatNames.name`＝通知領域の文言と同じ決め方）、席の変化の observer（`reactor/seat_icons.rs`）、絵を取り出す口（`EmoPresenter::last_shown`／`compose_last_shown`）が全部在る。
- **無い物**は 4 つ。⑴ wintf の配送表に `WM_DWMSENDICONICTHUMBNAIL` の腕と、それを受ける部品が無い。⑵ DWM と GDI の関数（`DwmSetWindowAttribute`・`DwmSetIconicThumbnail`・`DwmInvalidateIconicBitmaps`・`CreateDIBSection` ほか）がどの束縛にも無い。⑶ 窓を作った後に題名を変える口が無い（`Window.title` は作るときに 1 度だけ読む）。⑷ 「表示の絵が変わった」ことを presenter の外へ押し出す口が無い。
- **決める所**は、絵を縮める場所（GPU で縮めて描くか、原寸の写しを CPU で縮めるか）、絵が変わった知らせを押し出す場所、縮小図の要求をその場で答えるか次の刻みで答えるか、プレビューを止める方法（`DWMWA_DISALLOW_PEEK` か）、空の縮小図の作り方。
- **実機でしか分からない事**が残る。DWM が絵の透明度（α）をどう読むか（乗算済みか）、見えない 0×0 の窓に `DWMWA_FORCE_ICONIC_REPRESENTATION` を立てたときの Windows 11 の Alt+Tab の見え方、`DWMWA_DISALLOW_PEEK` でプレビューの「ほかの窓が透ける」表示が本当に起きなくなるか。
- 規模は **M**（7〜10 タスク）、危険度は **中**（DWM の振る舞いに文書に無い所がある）。

## 2. 今のコードの調べ

### 2.1 タスクバー用の窓（`crates/areka/src/taskbar_button.rs`・227 行）

- 窓は wintf の宣言の窓で、`TaskbarButtonWindow` の印を持つ 1 枚。型 `WS_POPUP|WS_SYSMENU`、拡張 `WS_EX_APPWINDOW`、0×0、題「areka」、`ShowWithoutActivation`、`OnCloseRequest`・`OnSessionEnd` を差している（`window_bundle`・124〜149 行）。
- 作れた・作れなかったは `FrameFinalize` の系 `on_taskbar_window_events` が記録する（`taskbar_button_created`・`taskbar_button_create_failed`）。要件 6.3 の「窓を作れなかった記録は `taskbar-button` が残す」は今のコードと合う。
- アイコンは `Added<WindowHandle>` か `Changed<DPI>` で `WM_SETICON` を積む。呼び出しを trait `IconCalls` にして試験で差し替える形が在る。縮小図の Win32 の呼び出しも同じ形で差し替えられる。
- wintf は窓を作るとき拡張スタイルに `WS_EX_NOREDIRECTIONBITMAP` を立てる（`crates/wintf/src/runtime/window_factory.rs` の `creation_ex_style`→`compute_ex_style`）。この窓には描く面が無いので、今の縮小図とプレビューは空になる。`DWMWA_FORCE_ICONIC_REPRESENTATION` を立てれば、DWM は窓の面でなくアプリが渡す絵を使う（4.1 の出典）。
- `crates/areka/src/main.rs` は `taskbar_button::install` を 200 行で呼ぶだけ。縮小図の登録を `install` の中から呼べば `main.rs` は触らずに済む。

### 2.2 窓の知らせの道（wintf `ecs/window_proc/mod.rs`・393 行）

- `dispatch_window_message` が `match` の表で知らせを腕へ配る。表に無い知らせは `None` を返し、ライブラリが `DefWindowProcW` へ渡す。`WM_DWMSENDICONICTHUMBNAIL`（0x0323）と `WM_DWMSENDICONICLIVEPREVIEWBITMAP`（0x0326）の腕は無い。
- 知らせは executor のライブラリの窓の手続きから全部この関数へ来る（`runtime/wndproc_bridge.rs` の `make_wndproc`）。知らせを選り分ける所は無いので、腕を足せば DWM の知らせを受けられる。
- World を借りている最中（刻みの最中）に知らせが来ると、`try_borrow` が失敗して `DefWindowProcW` へ渡る（`wndproc_bridge.rs` 63〜84 行）。UI スレッドは刻みの中で知らせを汲まないので起きにくいが、起きたらその回の縮小図は DWM の既定の絵になる。記録を残すかは設計の段で決める。
- 「窓に関数を差す部品」は `ecs/window/components.rs`（383 行）に 4 つ在る（`OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`・`OnKeyDown`）。どれも `fn(world: &mut World, entity: Entity, …)` の形で、World を借りたまま呼ばれる（`window_proc/lifecycle.rs` の `WM_CLOSE`・`WM_ENDSESSION`）。`taskbar-button` の設計（`.kiro/specs/completed/taskbar-button/design.md` 51 行）は、後続がこの型で `WM_DWMSENDICONICTHUMBNAIL` 用の部品を 1 つ足すことを見込んでいる。
- 起床の表（`ecs/world/tick_wake.rs` の `wake_bits_for_message`）に無い知らせは `FORCE`（刻みを 1 回起こす）になる。縮小図の知らせで刻みを起こす要るかは設計で決める（表に足すかどうか）。

### 2.3 題名（wintf `Window.title`）

- `Window.title` を読むのは `EcsWindowFactory::create_window` の 1 か所だけで、作った直後に `SetWindowTextW` で付ける（`runtime/window_factory.rs` 128・264〜269 行）。後から `Window` を書き換えても窓の題名は変わらない。`Changed<Window>` を見る系は wintf に無い。
- `SetWindowTextW` は wintf の束縛に在る（`crates/tool-bindings/src/wintf.txt` 453 行）が、本体（`areka.txt`）の束縛には無い。束縛は crate ごとに非公開なので（`tech.md`「Windows の API の束縛」）、本体から呼ぶなら `areka.txt` に足すか、wintf に題名を変える口を作る。

### 2.4 束縛（`crates/tool-bindings/src/*.txt`）

- DWM の名前で在るのは wintf の `DwmFlush` と、試験の束縛（`pilot.dev.txt`）の `DwmGetWindowAttribute`・`DWMWA_CLOAKED` だけ。
- 足す見込みの名前（どの指示書に置くかは設計で決める）:
  - 本体（`areka.txt`）: `DwmSetWindowAttribute`・`DWMWA_FORCE_ICONIC_REPRESENTATION`・`DWMWA_HAS_ICONIC_BITMAP`・（決め次第）`DWMWA_DISALLOW_PEEK`・`DwmSetIconicThumbnail`・`DwmInvalidateIconicBitmaps`・`CreateDIBSection`・`DeleteObject`・`BITMAPINFO`・`BITMAPINFOHEADER`・`BI_RGB`・`DIB_RGB_COLORS`・`HBITMAP`、（題名を本体で書くなら）`SetWindowTextW`
  - wintf（`wintf.txt`）: `WM_DWMSENDICONICTHUMBNAIL`、（受けるなら）`WM_DWMSENDICONICLIVEPREVIEWBITMAP`
- 足した名前は「使っていない名前の警告 0」の決まりに掛かる（`tech.md` 79 行）。足す名前は全部コードで使う形にする。

### 2.5 絵の取り出し（`areka-emo-present` の `presenter/snapshot.rs`・171 行）

- `last_shown(target)` は、最後に表示が成り立った面・着せ替え・コマ（`last_show`）の合成メモの項から、原寸・乗算済み BGRA の写しを返す。写しは初めて読まれたときに画面の外で GPU で描いて読み戻し、項に控える（`snapshot`）。項がメモから落ちていれば `Some((id, None))`。
- `compose_last_shown(target)` は同じ入力を新しく描き直す（メモに入れない）。
- 描く道は `OffscreenRenderer::render_plan`（`offscreen.rs` 66〜99 行）で、`render_tree_offscreen(装置, world, root, (w, h), Matrix3x2::identity())` を呼ぶ。大きさと変換の行列を受ける口なので、縮めた大きさで GPU に直に描く形に広げられる（案は 4.3）。
- `ComposedSurface` は `bytes.len() == width*4*height`、画素はいつも乗算済み BGRA（`areka-emo-compose/src/composed.rs` 9〜19 行）。メモリ上の並び B,G,R,A は 32 ビットの DIB（`BI_RGB`）の並びと同じなので、並べ替えは要らない。
- **注意**: `last_show` は `Hide`（`\s[-1]`）で消えない。`last_shown` は隠した後も絵を返す（`snapshot.rs` 113〜118 行）。要件 3.5「本体側を隠したときは空」は `last_shown` だけでは判断できず、`EmoPresenter::target_visible(target)`（`presenter/read.rs`）を合わせて読む要る。

### 2.6 MCP の `dump_surface`（`crates/areka/src/mcp/dump_surface.rs`・490 行）

- 席の `RuntimeWiring` を `in_seat_map::<RuntimeWiring>(world, seat)` で引き、無ければ「窓が無い」、装着の前（`!wiring.attached()`）なら待つ。今の見た目は `last_shown(shell_target(scope))` を読み、`Some((_, None))` のときだけ `compose_last_shown` で描き直す（302〜320 行）。判断と写しは UI スレッド、乗算の戻しと PNG は別のスレッド。
- 縮小図は乗算の戻しも PNG も要らないので、別のスレッドへ渡す部分は流用しない。流用するのは「席 → 結線 → 装着済みか → `last_shown`／`compose_last_shown`」の引き方だけ。

### 2.7 表示の絵が変わる時点（`presenter/show.rs`・505 行）

- 面の切り替え・着せ替え・アニメーションのコマ（まばたき）は、どれも `EmoPresenter::apply_show` の表示成立点を通る。成立点で `target.last_show = Some(…)` を書く（383 行）。コマだけの適用は `frame_step` として同じ道を通る。
- 隠す時点は 3 か所に分かれる: `hub.rs` の `apply_hide`（287 行）、`show.rs` の全透明の縮退（152 行）、`show_target`。
- presenter の外へ「変わった」を押し出す口は無い。先例は倍率の記録で、成立点で `scale_changes` に積み（`show.rs` 367 行）、毎フレームの相 `areka-runtime/src/frame/scale_notice.rs` が `take_scale_changes` で取り出す。
- `apply_show` は `world: &mut World` を受け取る（wintf の `DPI` を読むため）。この World は本体の World で、presenter はこの間 World の外（席の表から取り出した `RuntimeWiring` の中）に在る。成立点から World へ知らせ（bevy の observer の event）を出すことはできる。
- OnSurfaceChange（SHIORI へのイベント）は areka に無い。流用できる「面が変わった」の知らせは無い。

### 2.8 席・名前・交代モード

- **縮小図のゴーストの選び方**: `areka_session::ghost_session::ghost_seats::orderless_target_seat(world)`（`areka-session/src/ghost_seats.rs` 108〜115 行）が「交代モードの表示中の席 → 起きた順の先頭の席」を返す。要件 2.2〜2.4 の決まりと同じで、本体の `install/order_seat.rs`・`update/desk.rs` が既に使っている。
- **名前**: `GhostSeatNames.name` は descript の `name`、空ならゴーストのフォルダの名前（`ghost_seats.rs` の `seat_names` 152〜168 行）。通知領域の文言 `areka/{name}` も同じ値を使う（`reactor/seat_icons.rs` 107 行）。要件 4.2 は今のコードと合う。
- **書き換えの時点**: 席は切り替えでも同じ entity のまま残る。切り替え先が起きたとき `reseat_session` が `(GhostSeatNames, GhostSeatCurrent)` を入れ直し（`ghost_seats.rs` 205〜225 行・`ghost_switch_boot.rs` 420 行）、読み直しは `rewrite_seat_names` が `GhostSeatNames` を入れ直す（`reload.rs` 737 行）。異常の後の代わりの起動も `reseat_session` を通る。`seat_icons.rs` の `On<Insert<(GhostSeatNames, GhostSeatCurrent)>>` と `On<Remove<GhostSeat>>` の observer が、そのまま題名の書き換えの先例になる。切り替えの最中は席の名前が前のまま残るので、要件 4.4 は書き足し無しで満たせる。
- **交代モード**: 表示を替えると `ghost_swap::windows::sync_seat` が席の窓へ wintf の `WindowHidden` を付け外しする（`areka-session/src/ghost_swap/windows.rs`）。本体の側で `On<Insert<WindowHidden>>`・`On<Remove<WindowHidden>>` を受ければ、`areka-session` を触らずに「表示中の席が替わった」を拾える。
- **注意（交代モードの隙間）**: `displayed_seat` は、板の表示中の席が席の表に無いとき `None` を返す（`ghost_swap/mod.rs` 58〜61 行）。このとき `orderless_target_seat` は起きた順の先頭へ落ち、その席が隠れている場合がある。要件 2.4「隠しているゴーストの絵と名前を出さない」を守るには、選んだ席の本体側の窓に `WindowHidden` が付いているかも見る要る。`ghost_swap::is_hidden` は `pub(crate)` で本体から呼べない。席の窓は `areka_placement::seat_windows::seat_windows` で引ける。
- **注意（隠した窓と presenter の見え方は別）**: 交代モードで隠した窓でも、presenter の `target_visible` は真のまま（窓の水準で隠すだけ）。「絵が在るか」は `target_visible` と `WindowHidden` の両方で判断する。

## 3. 要件と今のコードの対応

| 要件 | 使える物 | 差 |
| --- | --- | --- |
| 1.1 縮小図に本体側の今の絵 | `last_shown`／`compose_last_shown`（`shell_target(0)`） | **無い**: 知らせの腕・受ける部品・DWM の属性と `DwmSetIconicThumbnail`・DIB を作る所 |
| 1.2 比を保って収める・倍率と DPI によらない | 絵は原寸（倍率 k を含まない） | **無い**: 大きさの計算（純関数で試験できる）・縮める処理（4.3） |
| 1.3 小さい絵は拡大しない | — | 大きさの計算に含める |
| 1.4 透けた所は透けたまま | 乗算済み BGRA | **要調査**: DWM が α を乗算済みとして読むか（文書に無い） |
| 1.5 ほかの絵を入れない | target は scope 0 のシェルだけ | 差なし |
| 1.6 画面と同じ見た目 | `last_show` は面・着せ替え・コマを持つ | 差なし |
| 2.1〜2.4 選び方 | `orderless_target_seat` | **制約**: 交代モードの隙間で隠れた席に落ちうる（2.8 の注意） |
| 2.5〜2.8 選び直し | `seat_icons.rs` の observer の型・`WindowHidden` | **無い**: 選び直しで題名と絵の無効化を出す結線 |
| 3.1 絵が替わったら 0.5 秒以内 | 成立点 `apply_show` | **無い**: 成立点から外へ押し出す口（4.2） |
| 3.2 コマを全部は写さない | — | 無効化をまとめる決め（例: 1 刻みに 1 回） |
| 3.3 出していない間は作らない | DWM は要るときだけ要求する（4.1 の出典） | 要求のときだけ描けば満たす |
| 3.4 後で重ねたら今の絵 | 要求のときに `last_show` を読む | 差なし（要求のたびに読む限り） |
| 3.5 絵が無いときは空 | `in_seat_map`・`attached`・`target_visible` | **決め**: 空の作り方（透明な絵を渡すか、答えずに DWM の既定に任せるか） |
| 3.6 次に出したら出す | 成立点の知らせ | 3.1 と同じ口で足りる |
| 3.7 別れの台詞の間は前の絵 | 席の結線は台詞の間も残る | 差なし |
| 4.1〜4.4 題名 | `GhostSeatNames.name`・席の observer | **無い**: 題名を後から変える口（2.3） |
| 4.5 起動の直後は「areka」 | 今の `Window.title` | 差なし |
| 4.6 制御文字を除く | — | 純関数を足す |
| 4.7 Alt+Tab と同じ題名 | 窓の題名は 1 つ | 差なし |
| 5.1 プレビューの絵を渡さない | — | `WM_DWMSENDICONICLIVEPREVIEWBITMAP` を受けない |
| 5.2 重ねても透ける表示を起こさない | — | **決め＋要調査**: `DWMWA_DISALLOW_PEEK`（4.4） |
| 5.3 押したらボタンの左クリックと同じ | `taskbar-button` の実機の結果 | **要確認（実機）**: 縮小図を押したときも同じか |
| 5.4 Alt+Tab に同じ絵を許す | — | **要調査（実機）**: Windows 11 の Alt+Tab が縮小図の絵を使うか・別の大きさで要求するか |
| 5.5 窓を動かさない・SHIORI へ送らない | 読むだけの口 | 差なし |
| 6.1〜6.2 失敗の記録 | `taskbar_button_icon_failed` の形 | 記録の語を決める（`logging.md`） |
| 6.3 窓が無いときは何もしない | `WindowHandle` の有無 | 差なし |
| 6.4 渡したときの記録 | — | 記録を足す。頻度（まばたきのたびに出るか）で水準を決める |
| 6.5 メッセージボックスを出さない | — | 差なし |
| 6.6 終了を遅らせない | 同期の呼び出しだけ | `FirstExit` の後は無効化を出さない、を決める |
| 7.1 決定論テスト | `IconCalls` の差し替えの形・`FakeTray` の形 | 純関数（大きさ・名前の整え・選び方）と Win32 の差し替え |
| 7.2 実機の確かめ | 排他テストの机 | 手順を tasks に書く |

## 4. 実装の案

### 4.1 OS の振る舞い（Microsoft Learn より）

- `DwmSetIconicThumbnail` を呼ぶ前に `DWMWA_FORCE_ICONIC_REPRESENTATION` と `DWMWA_HAS_ICONIC_BITMAP` を `DwmSetWindowAttribute` で立てる。絵は 32 ビットの色深度で、`WM_DWMSENDICONICTHUMBNAIL` の求めた大きさを超えてはいけない。旗 `0` で枠なし、`DWM_SIT_DISPLAYFRAME` で枠つき。DWM は絵の写しを持ち、渡した側の絵は呼んだ後に捨ててよい。出典: https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmseticonicthumbnail
- `WM_DWMSENDICONICTHUMBNAIL` の `lParam` は、HIWORD が幅の上限、LOWORD が高さの上限。上限を超えた絵は DWM が受け取らない。DWM が送るのは、縮小図を絵で出している・`DWMWA_HAS_ICONIC_BITMAP` が立っている・控えの絵が無い・控えに空きがある、の 4 つが揃うとき。決まった時間のうちに絵が来なければ、DWM は自分の既定の絵を使う。処理したら 0 を返す。出典: https://learn.microsoft.com/en-us/windows/win32/dwm/wm-dwmsendiconicthumbnail
- `DwmInvalidateIconicBitmaps` は、縮小図とプレビューの控えの絵を捨てさせ、**次に要るときに**新しい絵を求めさせる。頻繁に呼ぶと性能が落ちる、と書かれている。DWM の控えがいっぱいのときは求め直さない。出典: https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwminvalidateiconicbitmaps ・上の `DwmSetIconicThumbnail` の Remarks
  - → 縮小図を出していない間に無効化しても、絵を作る仕事は起きない（要件 3.3 は「要求のときだけ描く」で満たせる）。
  - → まばたきのたびに無効化するのは文書の注意に当たる。まとめ方を決める（4.2）。
- `WM_DWMSENDICONICLIVEPREVIEWBITMAP` は、プレビューが起きた・`DWMWA_HAS_ICONIC_BITMAP` が立っている・絵の表現しか無い、が揃うとき送られる。プレビューはタスクバーの縮小図に重ねたときと、Alt+Tab で項目に焦点が当たったときに出る。答えなければ DWM は既定の絵を使う。出典: https://learn.microsoft.com/en-us/windows/win32/dwm/wm-dwmsendiconiclivepreviewbitmap
- `DWMWA_DISALLOW_PEEK`: その窓のプレビューを出さない。立てた窓の縮小図に重ねると、ほかの窓のプレビューも閉じる。`DWMWA_EXCLUDED_FROM_PEEK`: ほかの窓のプレビューのときに、その窓をガラスの板へ薄めない。`DWMWA_FORCE_ICONIC_REPRESENTATION` と `DWMWA_HAS_ICONIC_BITMAP` は普通は窓を作るときに立て、窓の寿命の間変えない。出典: https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
- 文書に無い事: ⑴ 絵の α を乗算済みとして読むか（DWM は乗算済みで合成するが、`DwmSetIconicThumbnail` の頁は書いていない）。⑵ 見えない 0×0 の窓（`WS_EX_NOREDIRECTIONBITMAP`）で属性を立てたときの Windows 11 の Alt+Tab の絵。⑶ プレビューに答えないときの「既定の絵」が、ほかの窓を薄める表示を伴うか。どれも実機で確かめる。

### 4.2 絵が変わった知らせを押し出す場所

| 案 | 中身 | 良い点 | 気になる点 |
| --- | --- | --- | --- |
| **E1 成立点から World へ event** | `apply_show` の成立点（と隠す 3 か所）で、`areka-emo-present` に定義した汎用の event（例: 窓の entity つき「表示が変わった」）を `world` へ出す。本体の observer が縮小図の席の本体側の窓か見て、印を立てる | 変わった時点そのものから押し出す。触るのは `show.rs`（と `hub.rs`）と本体だけで、brief の触るファイルの見込み（`show.rs`）と合う | presenter に「外へ知らせる」責務が 1 つ増える。隠す時点が 3 か所に散っている |
| E2 倍率の記録と同じ「積んで取り出す」 | 成立点で presenter の列に積み、`areka-runtime/src/frame.rs` に相を 1 つ足して取り出し、World へ渡す | 先例（`scale_changes`・`scale_notice.rs`）と同じ形 | `areka-runtime` の `frame.rs`（22 の相の順の持ち主）を触る。brief の触るファイルに無く、ウェーブ C43 の約束の外に出る |
| E3 wintf の ECS の変化を見る | キャラクターの窓の Visual の中身が変わったことを wintf の部品の `Changed` で拾う | presenter を触らない | どの部品が変わるかを調べていない（**要調査**）。コマ送りで部品が変わる保証が無い |
| E4 時刻で見る（プル） | 縮小図の要求の後しばらく、一定の間隔で無効化する | 押し出す口が要らない | 縮小図を閉じた知らせが無いので、間隔の決めが当て推量になる。「変わった時点が分かるならプッシュ」の開発の決まりに合わない |

- どの案でも、無効化（`DwmInvalidateIconicBitmaps`）は「印を立て、`FrameFinalize` の系で 1 刻みに 1 回だけ呼ぶ」形にすれば、コマの続く間のまとめ（要件 3.2）と遅れ 0.5 秒以内（要件 3.1）を両方満たせる見込み。さらに間引く（例: 0.5 秒に 1 回）かは設計で決める。
- 席の選び直し（席の増減・表示中の席の替わり・名前の替わり・結線の着脱）も同じ印を立てる。

### 4.3 絵を縮める場所

| 案 | 中身 | 良い点 | 気になる点 |
| --- | --- | --- | --- |
| **S1 GPU で縮めて描く** | `snapshot.rs` に「最後に見せた絵を、上限の箱に収まる大きさで描く」口を足す。`render_plan` に大きさと縮めの行列を渡し、`render_tree_offscreen` の変換で縮めて描いて読み戻す | 描画は GPU（D2D）が前提、の決まりに合う。読み戻す画素が縮めた大きさだけで済む | `offscreen.rs` の `render_plan`（行列が今は `identity` 固定）と `snapshot.rs` を触る。要求のたびに描き直す（要求は縮小図を出すときだけなので回数は少ない） |
| S2 原寸の写しを CPU で縮める | `last_shown` の控え（無ければ `compose_last_shown`）を、面積の平均で縮める純関数 | presenter を触らない。brief の「`dump_surface` と同じ順」のとおり。縮めの関数は決定論テストにしやすい | 絵を CPU で扱う。開発の決まり「描画の絵は GPU が前提・CPU 案を推奨に出さない」と当たる |
| S3 WIC の `IWICBitmapScaler` | 原寸の写しを WIC で縮める（本体の束縛に WIC は在る） | OS の部品で縮める | 中身は CPU。S2 と同じ当たり方。乗算済みの画素のまま縮めてよいかを確かめる要る |

- 補足: 原寸は倍率 k を含まないので、要件 1.2「表示倍率と DPI によらず同じ決まり」はどの案でも同じ計算（比を保って上限の箱に収め、拡大はしない）で満たせる。大きさの計算は純関数にして試験で固定する。

### 4.4 縮小図の要求に答える時点・空の縮小図・プレビュー

- **答える時点**:
  - H1 その場で答える: wintf に部品（例: `OnIconicThumbnail(fn(&mut World, Entity, max_w, max_h))`）を足し、窓の手続きの中で選ぶ・描く・DIB に写す・`DwmSetIconicThumbnail` を呼ぶ。`taskbar-button` の設計が見込んだ形。DWM の「決まった時間」の内に確実に答えられる。描く仕事（GPU の描画と読み戻し）が窓の手続きの中で走る。
  - H2 次の刻みで答える: 部品は要求（上限の大きさ）を記録して刻みを起こすだけ。`FrameFinalize` の系で描いて渡す。窓の手続きを軽く保てる。DWM が待つ時間に間に合うかは文書に無い（**要調査**）。
- **空の縮小図**（要件 3.5）: ⑴ 全部透明の小さな絵（例 1×1）を渡す、⑵ 答えずに DWM の既定の絵に任せる。⑵ は DWM が何を出すか（アプリのアイコンか、空か）が文書に無い。「空」を確実にするのは ⑴。
- **プレビュー**（要件 5.1・5.2）: `DWMWA_HAS_ICONIC_BITMAP` を立てると、プレビューの絵も求められる。⑴ タスクバー用の窓に `DWMWA_DISALLOW_PEEK` を立てる（文書の上ではプレビュー自体が出ない）、⑵ ゴーストの窓に `DWMWA_EXCLUDED_FROM_PEEK` を立てる（ほかの窓のプレビューの間もゴーストが薄まらない＝別のアプリのプレビューの見え方も変わる・ゴーストの窓を作る `areka-placement` を触る）、⑶ 何もしない（DWM の既定の絵のプレビュー）。⑴ が要件 5.2 に近い。どれも実機で確かめる。
- **縮小図の枠**: `DwmSetIconicThumbnail` の旗を `0`（枠なし）にするか `DWM_SIT_DISPLAYFRAME` にするか。要件 1.4「キャラクターの後ろに四角い地を描かない」とは、枠なしが合う。

### 4.5 題名を書き換える口

| 案 | 中身 | 良い点 | 気になる点 |
| --- | --- | --- | --- |
| T1 本体から `SetWindowTextW` | `areka.txt` に `SetWindowTextW` を足し、本体の observer から呼ぶ | 触るのが本体だけ | wintf の `Window.title` と OS の題名が食い違う（`Window.title` は作るときにしか読まれないので害は無い）。`Window.title` も一緒に書けば食い違わない |
| T2 wintf で `Window.title` を生きた値にする | wintf に「作った後の `Window` の `title` の変化を `SetWindowTextW` で当てる」系を足す。本体は `Window.title` を書くだけ | 宣言の窓の作法（部品を書けば窓が変わる）に合う。wintf の束縛に `SetWindowTextW` が既に在る | wintf に系が 1 つ増える。`Window.parent` の変化は当てないので、「`Window` を書けば当たる」が題名だけになる |

- どちらでも、`SetWindowTextW` は自分の窓へ `WM_SETTEXT` を同期で送る。刻みの最中は World を借りているので、窓の手続きは `DefWindowProcW` へ渡し、題名はそのまま付く（2.2）。

### 4.6 全体の組み方

- **案 A（今の部品を広げる）**: `taskbar_button.rs` に縮小図と題名の系を足す。227 行の小さいファイルなので入るが、アイコンと縮小図と題名が 1 つに混ざる。
- **案 B（新しいファイル）**: 本体に縮小図のファイル（選び方・名前の整え・大きさの計算の純関数＋observer と系＋Win32 の呼び出しの trait）を作り、`taskbar_button::install` から登録する。wintf は配送の腕と部品を足すだけ。`seat_icons.rs` と同じ「observer は印を立てる／仕事を積むだけ」の形。
- **案 C（混ぜる）**: wintf に部品と題名の口、presenter に縮めて描く口と成立点の event、本体に新しいファイル。brief の触るファイルの見込み（`taskbar_button.rs`＋新しいファイル・束縛 2 組・wintf の `window_proc/mod.rs`＋新しい受け手・`components.rs`・`window/mod.rs`・`ecs/mod.rs`・決め次第 `show.rs` か `snapshot.rs`）はこの形に当たる。
- 案 C を選ぶ場合、S1 は `offscreen.rs` も触る。brief の触るファイルの列に `offscreen.rs` は無い。ウェーブ C43 の約束（触るファイルは roadmap の C43 ④ の行に限る）と照らす要る。

## 5. 規模と危険度

- **規模: M**（7〜10 タスク）。束縛 2 組・wintf の腕と部品・題名の口・presenter の口（縮める／知らせ）・本体の選び方と結線・試験・実機の確かめ。どれも先例が在る。
- **危険度: 中**。コードの組み方は先例どおりだが、DWM の振る舞い（α・Alt+Tab・プレビューの止め方・答える時間）が文書に無く、実機でしか決まらない。

## 6. 要件ディスカッションへ渡す議題

1. **縮小図のゴーストが交代モードで隠れた席に落ちる隙間**（要件 2.4）: `orderless_target_seat` は表示中の席が無い瞬間に起きた順の先頭へ落ち、その席が隠れている場合がある。「選んだ席の窓が隠れていれば空の縮小図・題名は前のまま」とするか、別の決まりにするか。
2. **空の縮小図の作り方**（要件 3.5・未決事項 4）: 透明な絵を渡すか、答えずに DWM の既定に任せるか。既定の中身は文書に無い。
3. **プレビューの止め方**（要件 5.2・未決事項 3）: タスクバー用の窓に `DWMWA_DISALLOW_PEEK` を立てるか、ゴーストの窓に `DWMWA_EXCLUDED_FROM_PEEK` を立てるか、何もしないか。後の 2 つはほかのアプリのプレビューの見え方も変えうる。
4. **絵を縮める場所**（brief「D2D か CPU か」）: S1（GPU で縮めて描く・`offscreen.rs` と `snapshot.rs` を触る）か、S2／S3（原寸の写しを CPU で縮める）か。開発の決まりは GPU 前提。
5. **絵が変わった知らせを押し出す場所**（要件 3.1）: E1（presenter の成立点から World へ event・`show.rs`／`hub.rs`）か、E2（`areka-runtime` の毎フレームの相・触るファイルの約束の外）か。
6. **無効化の間引き**（要件 3.1・3.2・未決事項 6）: 1 刻みに 1 回で足りるか、0.5 秒に 1 回などに間引くか。文書は「頻繁に呼ばない」と注意している。
7. **要求に答える時点**: その場で答える（H1）か、次の刻みで答える（H2）か。
8. **題名を書き換える口**: 本体から `SetWindowTextW`（T1）か、wintf の `Window.title` を生きた値にする（T2）か。
9. **縮小図の枠**: `DwmSetIconicThumbnail` を枠なし（`0`）で呼ぶか、枠つきにするか。
10. **渡したときの記録の水準**（要件 6.4）: まばたきのたびに縮小図が求め直されると記録が増える。info で毎回出すか、debug にするか。
11. **触るファイルの約束との照合**: S1 を取れば `offscreen.rs`、E1 を取れば `hub.rs`、席の窓の隠れを見るなら `areka_placement::seat_windows` の読みが加わる。roadmap の C43 ④ の行に足すか。

## 7. 要件の前提と今のコードの食い違い

- **「今の絵」の定義と隠したときの扱い**: 要件の語「今の絵」は「MCP の `dump_surface` が本体側について返す絵と同じ絵」と定義している。`dump_surface` は本体側を隠した後も最後に見せた絵を返す（`last_show` は `Hide` で消えない）。要件 3.5 は「本体側を隠したときは空」としているので、実装は `dump_surface` と同じ引き方に `target_visible` の判定を足す要る。定義の「同じ絵」は「見えている間は同じ絵」と読む必要がある。
- **交代モードの「表示中のゴースト」がいつも在るとは限らない**: 要件 2.4 は交代モードの間はいつも表示中のゴーストが在る前提で書かれているが、`displayed_seat` は表示中の席が降りた直後などに `None` を返す（議題 1）。
- **プレビューを渡さない＝今の動き、ではない**: 要件 5.1・5.2 は「渡さない」で済むように読めるが、`DWMWA_HAS_ICONIC_BITMAP` を立てた後は DWM がプレビューの絵も求め、答えなければ DWM の既定の絵になる。「透ける表示を起こさない」には属性（`DWMWA_DISALLOW_PEEK` など）を足す要る（議題 3）。
- ほかの前提（名前の決め方・題名を変える時点・席が切り替えで残ること・窓を作れなかった記録・`compose_last_shown` の在り処）は、今のコードと合っている。

## 7.5 要件ディスカッションでの仕分け（設計の段で決める判断）

6 節の議題のうち、次は what でなく how なので設計の段（`/kiro-design`）で決める。要件ディスカッションでは議論しない。

- 絵を縮める場所（6 節の 4）: 描画の絵は GPU（D2D）が前提で、CPU で縮める案（S2・S3）は推奨に出さない決まり。S1 を軸に設計する。
- 絵が変わった知らせを押し出す場所（6 節の 5）: E1 を軸に。E2 は `areka-runtime` の `frame.rs` を触り、C43 の ③ `window-snap` と重なるので取らない。
- 無効化のまとめ方（6 節の 6）: 要件 3.1 の遅れの上限を満たす範囲で、まとめ方は設計で決める。
- 要求に答える時点（6 節の 7）・題名を書き換える口（6 節の 8）・縮小図の枠（6 節の 9）・渡したときの記録の水準（6 節の 10）。
- 触るファイルの照合（6 節の 11）: C43 の ④ の行に無い `areka-emo-present` の `presenter/{show,snapshot,offscreen,hub}.rs` は、C43 のほかの 5 本のどれも触らない（roadmap のウェーブ編成の表で確かめた）。設計で要るなら足してよく、roadmap の行は `/kiro-complete` の時に実際に触ったファイルで直す。交代モードの隠れは本体の側で wintf の `WindowHidden` を読み、`areka-session` の `ghost_swap` の公開範囲は変えない（② ⑤ が `areka-session` を触る）。
- 6 節の 1（交代モードの隙間）は要件 2.9 に足した。6 節の 2・3 は要件ディスカッションの議題にした。

## 8. 設計の段へ持ち越す調べ

- DWM が縮小図の絵の α を乗算済みとして読むか（実機で、半透明の縁の見え方を確かめる）。
- 見えない 0×0・`WS_EX_NOREDIRECTIONBITMAP` の窓に属性を立てたとき、Windows 11 のタスクバーの縮小図と Alt+Tab（大きさ・プレビュー）がどう出るか。
- `DWMWA_DISALLOW_PEEK` で、縮小図に重ねたときのほかの窓の薄まりが起きなくなるか。
- 要求に次の刻みで答えたとき（H2）、DWM の待つ時間に間に合うか。
- 縮小図を押したとき、`taskbar-button` が確かめたボタンの左クリックと同じ動き（前面が見えない窓へ移るだけ）になるか。
- E3 を検討するなら、コマ送りで変わる wintf の部品があるか。

## 9. 設計の段の調べと決め（2026-12-18・`/kiro-design`）

- 調べの型: 軽い調べ（既存の仕組みの拡張）。外の文書は 4.1 の Microsoft Learn の出典で足り、新しい依存は無い。下請けの調べは出さず、コードを直に読んだ。
- 使ったスキル: `kiro-spec-design`（規則 5 本）・`japanese-writing`（文の書き方）。

### 9.1 コードで確かめた事

- `render_tree_offscreen(装置, world, root, 大きさ, 変換の行列)` の行列は DIP → 物理の変換で、画面の倍率 k もこの口で掛かる（`wintf/src/ecs/graphics/offscreen.rs`）。大きさと行列を変えれば、同じ道で縮めて描ける。
- presenter の表示成立点（`show.rs` の `target.last_show = Some(…)`）の前で、シェルの的（指令で見える的）は `visible = true` になる。`show_target` は必ず `apply_show` を通る。知らせは成立点と隠す 2 か所（`hub.rs` の `apply_hide`・`show.rs` の全透明と外形の上限越えの縮退）で足りる。
- bevy_ecs 0.20.1 に `World::trigger`（`observer/mod.rs`）が在る。リポジトリにはまだ自前の `Event` を出す所が無いので、この spec が最初の使い手になる。
- wintf の `ecs/window/mod.rs` は `pub use components::*` で部品を全部外へ出している。新しい部品を足しても `window/mod.rs`・`ecs/mod.rs` は触らずに済む（brief の見込みより 2 つ減る）。
- `crates/areka/src/main.rs` は `mod taskbar_button;` を宣言している。縮小図のモジュールを `taskbar_button.rs` の子（`taskbar_button/thumbnail.rs`）にすれば `main.rs` を触らずに済む。
- 窓を despawn すると、窓の部品 `GhostWindowMarker`（`areka_placement::spawn`）の `Remove` の observer が走る。席の窓が閉じた（ゴーストの居ない間に入った）時点を、`areka-placement` を触らずに拾える。
- World の借用中に来た知らせは、窓の手続きの入口（`runtime/wndproc_bridge.rs`）で既定の手続きへ渡る。`WM_CLOSE` と `WM_ENDSESSION` だけ `warn!` を残している。

### 9.2 決め

| 議題（6 節） | 決め | 理由 |
| --- | --- | --- |
| 4 絵を縮める場所 | S1。presenter に `compose_last_shown_within(target, 上限)` を足し、`render_plan_at` で変換の行列を軸ごとの係数にして描く | 描画は GPU が前提。読み戻す画素が縮めた大きさだけで済む |
| 5 知らせを押し出す場所 | E1。`ShownPictureChanged { window }` を成立点と隠す 2 か所から `World::trigger` で出す | 変わった時点からのプッシュ。E2 は `areka-runtime` の `frame.rs` を触り C43 の ③ と重なる |
| 6 無効化のまとめ | observer は印を立てるだけ。`FrameFinalize` の系が 1 刻みに高々 1 回呼ぶ。時間での間引きは足さない（議題に残す） | 遅れは 1 刻み＋DWM の往復で 0.5 秒に収まる。毎フレームの比べを置かない |
| 7 答える時点 | H1（その場で答える）。wintf の部品 `OnIconicThumbnail` から呼ぶ | 1 刻み遅らせない。H2 は DWM の待つ時間に間に合うかが文書に無い |
| 8 題名の口 | T1（本体から `SetWindowTextW`）。wintf の `Window.title` は作るときの値として残す | `Window.title` を読むのは窓を作る 1 か所だけ。wintf に系を足すと「`Window` を書けば当たる」が題名だけの半端な約束になる |
| 9 縮小図の枠 | 旗 0（枠なし） | 要件 1.4（後ろに四角い地を描かない） |
| 10 渡した記録の水準 | `debug!`（`taskbar_thumbnail_handed`）。題名を書いた記録は `info!` | 縮小図を出している間はコマごとに出うる |
| 11 触るファイル | `areka-emo-present` の `offscreen.rs`・`presenter.rs`・`presenter/{show,hub,snapshot,picture_changed}.rs`、wintf の `runtime/wndproc_bridge.rs`・`window_proc/iconic_thumbnail.rs` を足し、wintf の `ecs/window/mod.rs`・`ecs/mod.rs` を外す | C43 のほかの 5 本はどれも触らない。roadmap の行は `/kiro-complete` で直す |

- 交代モードの隙間（要件 2.9）: `orderless_target_seat` の結果の席の本体側の窓に `WindowHidden` が付いていれば選ばない。`ghost_swap::is_hidden`（`pub(crate)`）は使わず、`areka-session` の公開範囲を変えない。
- 空の縮小図（要件 3.5）: 1×1 の全部透けた絵を渡す。
- プレビュー（要件 5.1・5.2）: タスクバー用の窓にだけ `DWMWA_DISALLOW_PEEK` を立てる。`WM_DWMSENDICONICLIVEPREVIEWBITMAP` の腕は足さない。
- 大きさの計算は整数の比べで制限の側を決め、切り捨てる（浮動小数の誤差で上限を 1 画素超えない）。

### 9.3 組み立ての見直し（一般化・作るか使うか・削る）

- **一般化**: presenter の 2 つの口は縮小図に限らない形にした（「最後に見せた絵を上限の箱に収めて描く」「表示の絵が替わった」）。中身は今の要件の分だけで、別の受け手のための設定は持たない。
- **作るか使うか**: 縮めは D2D の変換の行列（今の描き手の口）を使い、WIC の縮め（`IWICBitmapScaler`）や自前の CPU の縮めは使わない。DWM の縮小図の仕組みはそのまま使う。新しい crate は無い。
- **削ったもの**: 絵の控え（DWM が写しを持つ・要求ごとに描く）、wintf の `Window.title` を生きた値にする系、刻みの起床の表への追加（要求は少なく、刻みが 1 回増えるだけ）、プレビューの腕、本体側の窓の entity の控え（要るときに求める）、時間での間引き。

### 9.4 危険と手当て

- DWM が α を乗算済みとして読むか（文書に無い）→ 乗算済みのまま渡し、実機の確かめ 1 で縁を見る。崩れたら受け渡しの形を議論する。
- 大きく縮めたときの画質 → 葉の補間は画面で k を掛けるときと同じ。実機の確かめ 1 で見る。
- World の借用中の要求 → `iconic_thumbnail_world_busy` を残す。その回は DWM の既定の絵で、次の無効化で求め直される。
- アニメーションの続く間の無効化の頻度 → 1 刻みに 1 回。文書の「頻繁に呼ばない」に当たるかは議題に残す。
- 表示の道の確保 → `World::trigger` は observer が無いと何もしない。既存の `show_alloc_tests` を緑のまま保つことで見張る。

## 10. 設計の議論で決めたこと（2026-12-18・全議題を推奨案で確定）

1. 無効化は「前の無効化の後に DWM が絵を求めてきた」ときだけ出す（`ThumbnailWatch.requested_since_invalidate`）。見ていない間は 1 回で止まり、見ている間は遅れなく替わる。時刻で間引く案はタイマーと遅れが要るので取らない。
2. DWM の振る舞い（上限の値・α の読み方・プレビュー止めの効き目）は、タスクの先頭で記録を読むだけの小さな確かめで先に確かめる。上限が 0 なら、この spec の中で `taskbar_button.rs` の窓の大きさを直す。
3. 空の縮小図は、求められた上限の大きさの全部透けた絵にする（1×1 だと DWM が箱の形を変えるおそれがある）。
4. 記録の水準: `taskbar_thumbnail_handed` は `debug`、`taskbar_title_set` は `info`。
5. World の借用中の要求は `iconic_thumbnail_world_busy` を `warn` で残し、その回は DWM の既定の絵に任せる。絵を受け取っていない DWM は次に縮小図を出すとき求め直す。
6. C43 の ④ の行と違う触るファイル（presenter の 6 本・wintf の `runtime/wndproc_bridge.rs` と `window_proc/iconic_thumbnail.rs` が増え、wintf の `ecs/window/mod.rs`・`ecs/mod.rs` が減る）はこのまま進め、roadmap の行は `/kiro-complete` のときに実際に触ったファイルで直す。
