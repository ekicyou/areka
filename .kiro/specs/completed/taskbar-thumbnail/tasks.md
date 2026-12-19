# 実装計画

- 約束（ウェーブ C43）: 依存のクレートを足さず、`Cargo.toml`・`Cargo.lock` を変えない。`areka-session` の `ghost_session.rs`・`lib.rs`・`bindings.rs`、`areka-runtime` の `frame.rs`・`lib.rs`・`consumer_ledger.rs`、`areka-placement` のソース、`areka-kanade`、`areka-reactor`、`crates/areka/src/menu`、`crates/areka/src/reactor`、`crates/areka/src/main.rs`、wintf の `ecs/window/mod.rs`・`ecs/mod.rs`、`areka-emo-present` の `lib.rs` は書き換えない（公開の項目を読むのはよい）。
- 触るファイルは設計の「File Structure Plan」の表（Modified Files を含む）に限る。表の外のファイルが要るときは、直さずに報告する。
- 既存のテストは書き換えない（足すのはよい）。例外はタスク 3 の ⑴ でタスクバー用の窓の大きさを直したときの、窓の大きさを確かめる行だけで、理由を記録に残す。新しい試験は本番ファイルの兄弟ファイルに置き、本番ファイルには `#[path]` つきの接続の宣言だけを書く。1 ファイルは 1,000 行以内。

- [x] 1. 土台: OS の知らせの口・束縛・presenter の 2 つの口
- [x] 1.1 (P) wintf に縮小図の要求を受けて関数を呼ぶ部品を足す
  - wintf の束縛の指示書に `WM_DWMSENDICONICTHUMBNAIL` を足し、`cargo run -p tool-bindings -- wintf` で `crates/wintf/src/bindings.rs` を作り直す（手で書かない・全部の `--check` は 5.1 で回す）
  - 窓の部品の並びに `OnIconicThumbnail` を足す（`OnCloseRequest` と同じ型・`SparseSet`・`///` の 1 行つき）
  - 新しい `window_proc/iconic_thumbnail.rs` に上限の読み（HIWORD が幅・LOWORD が高さ）と受け手を置き、`window_proc/mod.rs` の配送の表に腕を足す。部品を持つ窓では World を借りたまま関数を 1 回呼んで `Some(0)`、entity が無い・部品が無い窓では `None`、借用に失敗したら `warn!(event = "iconic_thumbnail_world_busy")` を残して `None`
  - `runtime/wndproc_bridge.rs` で、World の借用中に同じ知らせが来たときも同じ語の `warn!` を残す（`WM_CLOSE` の分と同じ形）。刻みの起床の表は変えない
  - 完了の姿: 兄弟の試験 `iconic_thumbnail_tests.rs` が「上限の読み」「部品を持つ窓 → 関数が上限つきで 1 回呼ばれ `Some(0)`」「部品の無い窓 → `None`」で緑になり、作り直した wintf の `bindings.rs` に名前が在り、wintf の既存の試験が書き換えずに緑のまま
  - _Boundary: wintf（窓の部品・window_proc・wndproc_bridge・wintf の束縛）_
  - _Dispatch: mechanical — 窓に関数を差す既存の部品（OnCloseRequest）を写す形_
  - _Requirements: 1.1, 6.1, 6.3_

- [x] 1.2 (P) 本体の束縛に縮小図と題名の名前を足す
  - `crates/tool-bindings/src/areka.txt` に設計の名前（`DwmSetWindowAttribute`・`DWMWA_FORCE_ICONIC_REPRESENTATION`・`DWMWA_HAS_ICONIC_BITMAP`・`DWMWA_DISALLOW_PEEK`・`DwmSetIconicThumbnail`・`DwmInvalidateIconicBitmaps`・`CreateDIBSection`・`DeleteObject`・`BITMAPINFO`・`BITMAPINFOHEADER`・`BI_RGB`・`DIB_RGB_COLORS`・`SetWindowTextW`）を足し、`cargo run -p tool-bindings -- areka` で `crates/areka/src/bindings.rs` を作り直す（全部の `--check` は 5.1 で回す）
  - 実際の名前と依存の型は生成器の出力で確かめる。使っていない名前の警告は 2.4 で結線した後に数える（この時点の一時の警告は許す）
  - 完了の姿: 作り直した `bindings.rs` に足した名前が在り、本体が x64 で組める
  - _Boundary: Bindings（tool-bindings の areka の指示書・本体の bindings.rs）_
  - _Dispatch: mechanical — 指示書への名前の追加と生成器の実行_
  - _Requirements: 1.4, 5.1_

- [x] 1.3 (P) presenter に、最後に見せた絵を上限の箱に収めて GPU で描く口を足す
  - `fit_within(原寸, 上限)` を整数の比べで足す（原寸が入れば原寸のまま・入らなければ `w × max_h ≥ h × max_w` で幅か高さの側を決めて切り捨て・どちらの辺も 1 以上・どちらかの辺が 0 なら `None`）
  - 画面の外の描き手に `render_plan_at`（大きさを受け、軸ごとの係数の変換の行列を `render_tree_offscreen` へ渡す）を足し、今の `render_plan` は原寸でそれを呼ぶ形にする（今の振る舞いは変えない）
  - `EmoPresenter::compose_last_shown_within(target, max)` を足す。計画は毎回 `last_show` から組み、合成メモにも書き出しの控えにも入れない。未登録・未表示は `None`、上限の辺 0 と描けないときは `Some(Err)`
  - 完了の姿: `snapshot_tests.rs` への追記（`fit_within` の表・WARP の装置で上限より大きい面が `fit_within` の大きさで上限を超えない・上限より小さい面は `compose_last_shown` と同じバイト列・角の透けた画素は α 0 のまま・未表示の的は `None`）が緑で、`areka-emo-present` の既存の試験が書き換えずに緑のまま
  - _Boundary: PresenterThumbnailRender（offscreen.rs・presenter/snapshot.rs・snapshot_tests.rs）_
  - _Dispatch: standard — 設計が形を与えるが、変換の行列の組み込みと描き直しの道を組む_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.6, 3.4, 7.1_

- [x] 1.4 (P) presenter に、表示の絵が替わった知らせを足して 3 か所から出す
  - 新しい `presenter/picture_changed.rs` に `ShownPictureChanged { window }`（`Event`）と、出す関数を置く。`presenter.rs` に mod 宣言と再公開（`areka_emo_present::presenter::ShownPictureChanged`）を足す
  - 出す所は 3 か所に限る: `apply_show` の表示成立点（`last_show` を書いた直後・コマ送りだけの適用を含む）、`apply_show` の全透明・外形の上限越えの縮退、`hub.rs` の `apply_hide`。失敗の腕では出さない。1 適用に高々 1 件
  - 出し方は同期の `World::trigger` で、表示の道の確保を増やさない
  - 完了の姿: 兄弟の試験 `presenter_picture_changed_tests.rs` で、表示成立・コマ送り・`Hide`・全透明の縮退でそれぞれ 1 件が的の窓の entity つきで届き、解決できない ID の失敗では届かないことが緑で、既存の `show_alloc_tests` を含む `areka-emo-present` の試験が書き換えずに緑のまま
  - _Boundary: PictureChangedNotice（presenter.rs・presenter/picture_changed.rs・presenter/show.rs・presenter/hub.rs）_
  - _Dispatch: standard — 3 か所の出す位置を表示の道の確保を増やさずに組む_
  - _Requirements: 3.1, 3.5, 3.6_

- [x] 2. 縮小図の芯（本体）
- [x] 2.1 題名の整えと、描くか空かの判断を純関数で足す
  - 新しい `crates/areka/src/taskbar_button/thumbnail.rs` を作り、`taskbar_button.rs` に `mod thumbnail;` を足す。兄弟の試験 `thumbnail_tests.rs` を `#[path]` で接続する
  - `thumbnail_title(name)`: 制御文字を除いた名前、除いた結果が空なら「areka」、前置きを付けない
  - `PictureFacts`・`WiringFacts`・`PictureDecision`・`EmptyReason`（記録用の `as_str` つき）と `decide_picture` を設計の判断の順（終了中 → ゴーストが無い → 窓が無い → 結線が無い → 装着の前 → 本体側が隠れている → 描く）で足す
  - 完了の姿: `thumbnail_tests.rs` で、題名（名前そのまま・前置きなし・改行とタブを除く・制御文字だけなら「areka」・空なら「areka」）と判断の 7 通り（終了中は他の材料によらず `Exiting`）が緑
  - _Dispatch: mechanical — 設計が関数の形と期待の値を与えている_
  - _Requirements: 2.9, 3.5, 4.1, 4.5, 4.6, 6.6, 7.1_

- [x] 2.2 縮小図のゴーストの選び方を足す
  - `ThumbnailGhost { seat, name, main_window }` と `thumbnail_ghost(world)` を足す。席は `orderless_target_seat`、名前は席の `GhostSeatNames.name`、本体側の窓は `seat_windows(world, seat)?.char_window(0)`
  - 選んだ席の本体側の窓に `WindowHidden` が付いていれば `None`。席が在り窓が無い（ゴーストの居ない間）ときは `main_window: None` で選ぶ
  - 完了の姿: `thumbnail_tests.rs` への追記で、席 1 つ → その席、席 2 つ → 起きた順の先頭、先頭の席の本体側の窓に `WindowHidden` → `None`、席に窓が無い → `main_window: None`、席が無い → `None` が緑
  - _Dispatch: mechanical — 設計が選び方の順と既存の読み口を与えている_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.9, 3.7, 4.2, 4.4, 7.1_

- [x] 2.3 縮小図と題名の Win32 の呼び出しを trait にして本物を書く
  - `ThumbnailCalls`（`set_attribute`・`hand_over`・`invalidate`・`set_title`）、`ThumbnailAttribute`、`ThumbnailPicture`、`HandOverStage`・`HandOverError` を足す
  - 本物の `Win32Thumbnail`: `hand_over` は 32 ビット・`BI_RGB`・高さを負にした `CreateDIBSection` → 画素を写す（並べ替えない）→ `DwmSetIconicThumbnail(hwnd, 絵, 0)` → `DeleteObject`。どの段で失敗しても作った絵を捨て、段を `Bitmap`／`HandOver` で返す。`set_attribute` は `DwmSetWindowAttribute` に `TRUE`、`invalidate` は `DwmInvalidateIconicBitmaps`、`set_title` は `SetWindowTextW`
  - `unsafe` の呼び出しには、それぞれ `// SAFETY:` の注釈を付ける
  - 完了の姿: 本体が x64 で組め、1.2 で足した束縛の名前が全部この trait の本物の中で呼ばれている（警告が 0 になるのは 2.4 で結線した後）
  - _Depends: 1.2_
  - _Dispatch: standard — DIB の確保と後始末を unsafe の呼び出しで組む_
  - _Requirements: 1.4, 5.1, 6.1, 6.2_

- [x] 2.4 属性を立てる系と、縮小図の要求にその場で答える関数を足し、タスクバー用の窓へ結線する
  - `ThumbnailWatch`（`reselect`・`changed_windows`・`requested_since_invalidate`（最初は真）・`title`）を資源として足す
  - `on_thumbnail_window_created::<C>`: タスクバー用の窓に `WindowHandle` が付いた刻みに 3 つの属性を立て、1 つ失敗したら `warn!(event = "taskbar_thumbnail_attribute_failed", attribute, error)` を残して残りも試し、最後に `reselect` を立てる。立てるのはタスクバー用の窓だけ
  - `answer_thumbnail::<C>`: 設計の手順 1〜7 のとおり（窓の取っ手が無い・上限 0 は `stage` つきの `warn!` で渡さない／`requested_since_invalidate` を真にする／`decide_picture` → 描くなら `shell_target(0)` の `compose_last_shown_within`、`None` は `NotShownYet`、`Err` は `stage = "render"` の記録の後に空／空は上限の大きさの全部 0 の絵／渡せたら `debug!(event = "taskbar_thumbnail_handed", seat, ghost, width, height, max_width, max_height, empty, reason)`／描いた絵を渡せなければ空の絵を 1 回だけ渡し直す）。終了中は GPU を使わず空の絵
  - `taskbar_button.rs` の窓の束に `OnIconicThumbnail(thumbnail::answer_thumbnail::<Win32Thumbnail>)` を足し、`install` から `thumbnail::install(world)` を呼ぶ（`Win32Thumbnail` と `ThumbnailWatch` を入れ、属性の系を `FrameFinalize` に足す）
  - 完了の姿: 代役の `ThumbnailCalls` を使う `thumbnail_tests.rs` への追記で、属性（窓ができた刻みに 3 つを 1 回ずつタスクバー用の窓へだけ・1 つ失敗しても残りを試す・`reselect` が立つ）、答え（ゴーストが無い → 上限の大きさの全部透けた絵・描いた絵の受け渡しの失敗 → 空の絵を 1 回だけ渡し直す・上限 0 → 渡さない・`FirstExit` の後 → 描かずに空の絵・答えると `requested_since_invalidate` が真）が緑。`taskbar_button_tests.rs` への追記で、窓の束の `OnIconicThumbnail` が `answer_thumbnail::<Win32Thumbnail>` を指すことが緑。既存の `taskbar_button_tests.rs` の試験が書き換えずに緑のまま。結線の後、本体を x64 で組んで使っていない束縛の名前の警告が 0
  - _Depends: 1.1, 1.3, 2.1, 2.2, 2.3_
  - _Dispatch: standard — 判断・描画・受け渡し・記録を設計の手順どおりに結ぶ結線の仕事_
  - _Requirements: 1.1, 1.5, 3.3, 3.4, 3.5, 5.1, 5.2, 5.4, 5.5, 6.1, 6.3, 6.4, 6.5, 6.6_

- [x] 3. DWM の振る舞いの先の確かめ（排他テストの机）
  - 排他テストの机で本体を動かし（根と一時の置き場はワークツリーの `target\` の下・実機の走りは 1 本ずつ）、ボタンにマウスを重ねて縮小図を出す
  - ⑴ `WM_DWMSENDICONICTHUMBNAIL` の上限の幅と高さが 0 でないことを、`taskbar_thumbnail_handed` の幅・高さと、本体側を `\s[-1]` で隠したときの空の絵の大きさ（＝上限）で読む。0 で届いたら、`taskbar_button.rs` のタスクバー用の窓の大きさをこの spec の中で直す（窓は見えないまま・ボタンは 1 つのまま）。窓の大きさを確かめる既存の試験の行だけは新しい大きさへ直してよい（冒頭の約束の例外）。直した行と理由を記録する
  - ⑵ 乗算済みの絵を渡したときに、半透明の縁が暗くも明るくもならず、キャラクターの後ろに四角い地が無いかを見る。崩れていたら渡す前の形の変え方をその場で決め、2.3 の受け渡しに入れて設計に書き足す
  - ⑶ `DWMWA_DISALLOW_PEEK` で、縮小図に重ねてもゴーストの窓が透けて消えるプレビューが出ないかを見る。出るなら直さずに結果と記録を報告する
  - 完了の姿: ⑴〜⑶ の結果（値・合否・取った手）が spec の実装の検証の記録に残り、取った手があればその試験が緑で、4 以降はこの結果を前提に進める
  - _Depends: 2.4_
  - _Dispatch: standard — 実機の結果に応じて設計の表の手を取る_
  - _Requirements: 1.2, 1.4, 5.1, 5.2_

- [x] 4. 変わった時点からの押し出し（無効化と題名）
- [x] 4.1 変化の印を立てる observer と、刻みの終わりの同期の系を足す
  - `thumbnail::install` に observer を足す（どれも `ThumbnailWatch` に書くだけで OS を呼ばない）: `On<ShownPictureChanged>` → 窓を積む／`On<Insert<(GhostSeatNames, GhostSeatCurrent)>>`・`On<Remove<GhostSeat>>`・`On<Insert<WindowHidden>>`・`On<Remove<WindowHidden>>`・`On<Remove<GhostWindowMarker>>` → `reselect`
  - `sync_thumbnail::<C>` を `FrameFinalize` の排他の系として属性の系の後に足し、設計の手順 1〜6 のとおりにする（印が無ければ戻る／`changed_windows` はどの道で戻るときも空にする／`FirstExit`・タスクバー用の窓の取っ手が無いときは戻る／`thumbnail_ghost` を 1 回／`reselect` か縮小図のゴーストの本体側の窓が積まれていて `requested_since_invalidate` が真なら `invalidate` を 1 回、成功で偽・失敗は `warn!(event = "taskbar_thumbnail_invalidate_failed")` で真のまま／`reselect` で縮小図のゴーストが在り題名が控えと違えば `set_title`、成功は `info!(event = "taskbar_title_set")` と控えの更新、失敗は `warn!(event = "taskbar_title_failed")` で控えを変えない／ゴーストが無ければ題名を書かない）。系は絵を描かない
  - 毎フレームの比べを置かない。印の立たない刻みでは資源を読んで戻るだけ
  - 完了の姿: `thumbnail_tests.rs` への追記で、`ShownPictureChanged` を当てると窓が積まれる・席の名前を入れると `reselect` が立つ・同じ刻みに縮小図のゴーストの本体側の窓の知らせ 3 件で `invalidate` がちょうど 1 回、が緑。残りの場合は 4.2 で固める
  - _Depends: 1.4, 2.4_
  - _Dispatch: standard — observer と刻みの終わりの系を設計の手順どおりに組む_
  - _Requirements: 2.5, 2.6, 2.7, 2.8, 2.9, 3.1, 3.2, 3.3, 4.3, 6.2, 6.3, 6.5, 6.6_

- [x] 4.2 選び直し・無効化のまとめ・題名の結合テスト
  - 代役の `ThumbnailCalls` と World を使い、`thumbnail_tests.rs` へ追記する（1,000 行を越えるときだけ同じ形のテーマ別の兄弟ファイルへ分ける）
  - 選び直し: 先頭の席を外す → 次の席の名前で `set_title`／先頭の席の本体側の窓に `WindowHidden` を付ける → 題名を書かない・無効化 1 回／名前の入れ直し → `set_title` 1 回・同じ名前でもう 1 度 → 書かない
  - 無効化のまとめ: 同じ刻みに縮小図のゴーストの本体側の窓の知らせ 3 件 → `invalidate` 1 回・`hand_over` 0 回／ほかの席の窓の知らせだけ → 0 回／印の無い刻み → 呼び出し 0
  - 求められるまで無効化しない: 無効化の後に `answer_thumbnail` が呼ばれないまま絵が替わる → 0 回／呼ばれた後に替わる → 1 回／`invalidate` の失敗の後は次の変化でもう 1 度呼ぶ
  - 題名の失敗 → 控えを更新せず次の選び直しで書き直す。タスクバー用の窓が無い → 呼び出し 0。`FirstExit` の後 → 呼び出し 0
  - 完了の姿: 上の各場合が緑で、試験の 1 ファイルが 1,000 行以内
  - _Dispatch: mechanical — 設計の Testing Strategy が期待の値を与えている_
  - _Requirements: 2.5, 2.6, 2.7, 2.8, 2.9, 3.1, 3.2, 3.3, 4.3, 6.2, 6.3, 6.6, 7.1_

- [x] 5. 確かめ
- [x] 5.1 束縛と見張りの検査を通す
  - x64 で本体を組み、使っていない束縛の名前の警告が 0 であることを確かめる（`dead_code` の allow や手書きの宣言で逃げない）
  - `cargo run -p tool-bindings -- --check`・束縛の公開の見張り・1 ファイル 1,000 行の番人・`show_alloc_tests` を含め、`wintf`・`areka-emo-present`・`areka` の試験が既存のものを書き換えずに緑
  - ソースファイルを数える層の検査が新しいファイルで赤になったら、直さずに報告する
  - 差分に `Cargo.toml`・`Cargo.lock` と、冒頭の約束で書き換えないと決めたファイルが無いことを確かめ、触ったファイルを記録に残す（roadmap の C43 の行は `/kiro-complete` で直す）
  - 完了の姿: 上の検査が全部緑で、触ったファイルの一覧が記録に在る
  - _Depends: 3, 4.2_
  - _Dispatch: mechanical — 決まった検査を回して数える_
  - _Requirements: 6.5, 7.1_

- [x] 5.2 実機の確かめ ⑴ 縮小図の絵と題名・⑵ サーフェスの替わり
  - 排他テストの机で本体を動かす（根と一時の置き場はワークツリーの `target\` の下・実機の走りは 1 本ずつ）。記録の的を絞って `debug` で読む
  - ⑴ ボタンにマウスを重ねる → 縮小図にメインキャラの絵と、ゴースト名だけの題名が出る。キャラクターの後ろに四角い地が無い
  - ⑵ MCP の `sakurascript` で `\s[番号]` を送る → 縮小図の絵が 0.5 秒以内に替わる。`taskbar_thumbnail_handed` の幅と高さが上限を超えていない
  - 外れたら原因を調べて直し、直した所の試験を足す。設計の範囲を越える外れは直さずに報告する
  - 完了の姿: ⑴ と ⑵ の結果（合否・記録の行・取った手）が spec の実装の検証の記録に残り、取った手があれば 5.1 の検査を回し直して緑
  - _Depends: 5.1_
  - _Dispatch: standard — 実機の走りと記録の照らし合わせ_
  - _Requirements: 1.1, 1.2, 1.4, 1.6, 3.1, 4.1, 7.2_

- [x] 5.3 実機の確かめ ⑶ ゴーストの切り替え・⑷ 縮小図を押す・⑸ Alt+Tab
  - ⑶ ゴーストを切り替える → 縮小図の絵と題名が切り替え先のものになる。別れの台詞の間は前の絵と前の名前
  - ⑷ 縮小図にマウスを重ね、押す → 重ねたときは Windows 11 で Peek が出ることを許す（要件 5.2）。押したときは窓の見え方と前後の並びが変わらない
  - ⑸ Alt+Tab の一覧の areka の項目に出る絵と題名を記録する（縮小図と同じ絵・ゴースト名が出ることを許す）
  - 外れたら原因を調べて直し、直した所の試験を足す。設計の範囲を越える外れは直さずに報告する
  - 完了の姿: ⑶〜⑸ の結果（合否・記録の行・取った手）が spec の実装の検証の記録に残り、取った手があれば 5.1 の検査を回し直して緑
  - _Depends: 5.2_
  - _Dispatch: standard — 実機の走りと記録の照らし合わせ_
  - _Requirements: 2.8, 3.7, 4.3, 4.4, 4.7, 5.2, 5.3, 5.4, 5.5, 7.2_

## Implementation Notes
- 1.1: 橋の借用中の warn の試験は `wndproc_bridge.rs` の中の既存の `mod tests` に置いた（`make_wndproc` と補助が私的で、同種の WM_CLOSE の試験も同じ所にあり、兄弟ファイルは File Structure Plan の表の外になるため）
- 1.2→2.3: 生成された `BI_RGB`・`DIB_RGB_COLORS`・`DWMWA_*` は i32 なので呼び出しでは `as u32`、`DeleteObject` へは `HBITMAP as HGDIOBJ`、`SetWindowTextW` は `PCWSTR`
- 1.3: presenter の書き出しの道に装置を差す口が無いので、縮めて描く試験は既存の snapshot_tests と同じ hardware の装置（`make_world_with_gpu`）で回す
- 2.3: `E_ACCESSDENIED`・`IDC_CROSS` など bin の組み立てで出る未使用の束縛の警告は main からあるもの（試験でだけ使う名前）。5.1 の「警告 0」はこの spec で足した名前について数える
- 2.4: thumbnail.rs の未使用の警告 3 件（`thumbnail_title`・`invalidate`/`set_title`・`changed_windows`/`title`）は 4.1 の `sync_thumbnail` の結線で消す。`answer_thumbnail` は資源が無ければ panic せず `error!(stage = "resource")` で戻る
- 3: 実機で上限 400×237（窓の大きさは直さない）。全部 α 0 の空の絵は DWM が黒い四角で出すので `clear_picture` で先頭 1 画素を乗算済み (0,0,0,1) にした（既存の試験 3 本の期待を合わせて直した）。`DWMWA_DISALLOW_PEEK` を立てても Peek が出た（直さず記録・5.3 ⑷ と要件 5.2）。記録は `real-machine-check.md`
- 5.3: Windows 11 は `DWMWA_DISALLOW_PEEK` を無視する（Microsoft Q&A 935382）。12-18 の裁定で要件 5.2 を「Windows 11 で Peek が出ることは許す」に直した（コードは変えない）
- 最後の検証（12-18）: 全体のテストで、この spec が触っていない areka-session の `seat_closing::stop_tests::near_simultaneous_closes_take_only_the_user_seat_out_of_last` が 1 回赤（`left: (false, Some("B"))`）。その crate だけを回し直すと 1018 件緑。揺れる既存のテストとして範囲外（`/kiro-complete` の棚卸で起票）。roadmap.md の C43 ④ の触るファイルと C45 の待つ理由（`ecs/window/mod.rs` は触っていない）を `/kiro-complete` で直す
- 完了時にその場で解決: areka-session の起動の記録の行（`実 sink 結線で起動しました`）が切り替えの間に前のゴースト名を出していたのを、起こした実行系の名前に直した（`boot_log_ghost_tests.rs`・spec の範囲外）
- 完了時にその場で解決: 開発者の指摘（縮小図の縦横比が崩れるシェルがある）を実機で再現した。上限より小さい絵を渡すと DWM が枠を上限へ広げて絵を引き伸ばすので、描いた絵を上限の大きさの透けた絵の中央に置いて渡すように直した（`centered_picture`・記録は real-machine-check.md の「完了時の直し」）
- 完了時に申し送り: 揺れた `near_simultaneous_closes_take_only_the_user_seat_out_of_last` を `areka-test-parallel-flakes` の brief の件 8 へ。起票は 0 件
