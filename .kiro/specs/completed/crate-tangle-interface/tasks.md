# Implementation Plan

> どのタスクも、終わった時点で次の 2 つが通る。各タスクの説明では繰り返さない。
>
> - 根のワークスペースの `cargo check --workspace --all-targets`（`test-support` を付けた形も）が、新しい警告なしで通る。
> - 触ったクレートのテストが通る。期待する値は変えない。変えてよいのは、型の道・口の組み立て方・design.md の「Testing Strategy」が挙げる順と時点だけである。
>
> タスクは上から順に行う。`(P)` は、隣の `(P)` と触るファイルが重ならないことを表す。消したテストは、そのタスクの中で名前と理由を research.md の実装の記録に書き足す。

- [x] 1. 着手の前の測りと確かめ
- [x] 1.1 前の値を測り、置き換えの表と文書の一覧を作り直す
  - `crate-survey measure --out target/crate-survey/before.json` で前の値を取り、束ごとの口の数・依存の行の数・依存の段を research.md に控える
  - 今の `main` で対象の口を数え直し、口ごとに置き換えの形と移し先を 1 つの表にする。4 つの束のほかの束も探す。どの形にも当てはまらない口が在れば、残さずに理由と案を開発者へ報告して止まる
  - 口の束か口の名前を名指す未完了の spec（設計・タスク・brief・research.md）を検索して一覧にする
  - 走っているほかの spec と触るファイルの重なりを数え、重なりがあれば開発者に報告する
  - 文書コメントの解けないリンクの数（`cargo doc`）と、何もしない束を名指す所の数を控える
  - 完了の形: research.md に、置き換えの表・未完了の spec の表・重なりの数・解けないリンクの数が在る
  - _Dispatch: standard — 検索で当たった所を、設計の決まりで分ける判断が要る_
  - _Requirements: 2.1, 2.10, 2.11, 7.1, 8.1, 9.5, 10.3_

- [x] 1.2 設計の危うい所のうち、コードを読んで決まる 3 つを確かめる
  - Risks 1: `Input` で席を据える道の後ろで走る系のうち、席のメニューの結線を読むものが在るかを調べる
  - Risks 2: 毎フレームの相で、差し替えの相が終わった後に読み直しの印を読む相が在るかを調べる
  - Risks 7: ツールチップの窓の関数が刻みの外から呼ばれるかを調べ、刻みの外で World を借りて呼ばれる関数の型を数え直す
  - 完了の形: research.md に 3 つの答えと、答えで変わるタスク（5.1・7.2・8.2）のすることが書いてある
  - _Dispatch: standard — 呼び出しの順をたどって結論を出す_
  - _Requirements: 3.3, 3.5, 5.2_

- [x] 1.3 `Input` の系が今走る順を測る（Risks 8）
  - 口を消す前のコードで、本体の系と入力の系の前後に記録の系を置いて `Input` を 1 回回し、走る順を取る
  - 測りのためのコードは残さない
  - 完了の形: research.md に測った順と、系の組 `BeforeChoiceDrain`・`AfterBalloonLeave` をその順に合わせてどこに置くかが書いてある
  - _Dispatch: standard — 一時的な測りの仕掛けを組む_
  - _Requirements: 5.2, 2.5_

- [x] 2. インターフェースのクレートを作り、状態の型を降ろす
- [x] 2.1 クレート `areka-interface` を作り、シェルとバルーンの型を降ろす
  - `publish = false` の新しいクレートを足す。内部の依存は降ろす型が名指す持ち主だけにし、外のクレートは bevy_ecs（今の版）だけにする。areka-talk は取り込まず依存する
  - `lib.rs` の `//!` に、置くもの（層の間の状態・印・知らせ・受け口の列の型と、読み書きする関数）と置かないもの（系の登録・ファイルの読み書き・窓の操作・スレッドの起動・再公開）を書く
  - `SkinKind`・`SkinCandidate`・`ReloadTarget`・`DescriptParts` を移し、使う側は `areka_interface` から直接引く
  - 許す値の表に、`areka-interface` の口 0・再公開 0・背骨の 4 クレートへの依存 0（本番とテスト）の行を足す
  - 完了の形: 新しいクレートを含めてワークスペースが組め、`crate-survey gate` で `areka-interface` の行が超えていない
  - _Dispatch: standard — 新しいクレートの組み立てと、依存の向きの確かめが要る_
  - _Requirements: 1.1, 1.3, 1.4, 1.5, 1.6, 1.7, 1.9, 9.4, 7.5_

- [x] 2.2 席の決めと起動の文脈の型を降ろす
  - `GhostSeatCurrent`・`CurrentGhost`・`ConfigInputs`・ゴーストとバルーンの決めと経路の型・`BootContext`・`RootsOrigin` を、型ごと移す。1 つの型を 2 つに分けない
  - 型が持つメソッドは一緒に移し、areka-session に残す判定は自由な関数にする
  - 作る所と消す所は今の関数のまま変えない。移して出所が変わる記録が在れば、今の出所を `target:` で保つ
  - 完了の形: 型の定義が `areka-interface` だけに在り、今あるテストが型の道の直しだけで通る
  - _Dispatch: mechanical — 型の引っ越しと `use` の直し_
  - _Requirements: 1.1, 1.6, 4.2, 4.11, 5.4_

- [x] 2.3 切替・止まりかけ・読み直し・終了の出所の型を降ろす
  - `SwitchInFlight` と名指す 5 つの型、`SeatClosing` と名指す型、`ReloadInFlight`・`ReloadStage`・`SkinStep`・`ReloadOrigin`、`ExitOrigin`・`FirstExit` と 2 つの判定の関数を移す。答えの受信端を持つ型は、受信端と一緒に移す
  - `SeatClosing` の欄は非公開のまま、今の読み書きをメソッドにする。「席を降ろすか、アプリを終えるか」の判定は areka-session に残す
  - 読み直しの差し替えかの判定と、済んだ印を付ける関数を、型の値を読み書きする関数として `areka-interface` に置く
  - 型のモジュールの道から出所を求めている記録のテスト 2 行は、出所の文字列に替える
  - 完了の形: 型の定義が `areka-interface` だけに在り、今あるテストが通る
  - _Dispatch: standard — 非公開の欄を持つ型を、メソッドに分けて移す_
  - _Requirements: 1.1, 1.2, 4.2, 4.11, 5.4_

- [x] 3. 知らせの仕組みと、印・受け口の型を足す（使う所はまだ無い）
- [x] 3.1 起動の鍵と、鍵を受け口へ渡すメソッドを areka-ghost に足す
  - 型 `BootKey` と、`BootCueSink` の `bind_boot`（既定は何もしない）を足す。今あるメソッドと配送は変えない
  - 完了の形: 今の受け口を 1 つも直さずに組め、areka-ghost のテストが通る
  - _Dispatch: mechanical — 設計が形を示している追加_
  - _Requirements: 2.5_

- [x] 3.2 知らせの型と送り口の列を `areka-interface` に足す
  - `LayerNotice`（8 変種・所有の値だけ）、`LayerNoticeSubscribers`、`tell`・`subscribe`・`unsettled`・`settle`・`tick_running`・`note_tick_finished`、取り出しの段と順の名前を足す
  - `tell` は刻みが走っていないときだけ次の刻みを起こす。受け手が 0 件なら何もせず記録もしない
  - テスト: 0 件の `tell` は何も起こさない。2 件の受け手に同じ順で届く。落ちた受信端は列から外れる
  - 完了の形: 上のテストが通る
  - _Dispatch: standard — 刻みの中と外の見分けを含む新しい処理_
  - _Requirements: 3.1, 3.2, 3.7, 3.8, 3.9, 2.9_

- [x] 3.3 印・置換語の値・受け口の列の型を `areka-interface` に足す
  - `BusyMarks`・`is_busy`・`BootHold`・`LastNameWords`・`ScriptCueSinks` を足す。型と欄の名前に、上の層の機能の名前を使わない
  - テスト: `BusyMarks` の立て下ろし。`ScriptCueSinks` は登録の順に複製して鍵を渡し、0 件でも空の列を返す
  - 完了の形: 上のテストが通る
  - _Dispatch: mechanical — 設計が型と関数の形を示している_
  - _Requirements: 1.2, 1.8, 2.5_

- [x] 3.4 取り出しの段を回す仕組みを areka-runtime に足す
  - `drain_layer_notices` と、`Input` の頭・毎フレームの相の前・後の 3 つの系と、`FrameFinalize` の控えの系を足し、`register_frame_system` から登録する
  - 残った知らせの `layer_notice_left_undrained`、8 回で止める `layer_notice_drain_not_settled`、刻みの中と取り出しの最中は何もしない守りを入れる
  - テスト: design.md の「新しく足すテスト」の areka-runtime（取り出し）の 5 項目
  - 完了の形: 上のテストが通り、今あるテスト（刻みの数を固定するものを含む）が通る
  - _Dispatch: standard, effort high — フレームの中の順と時点を保証する処理_
  - _Requirements: 1.2, 3.3, 3.5, 3.6, 5.2_

- [x] 4. 席のゴーストと盤を降ろし、下へ移す処理を移す（束は残り、中身は降ろした関数を呼ぶだけになる）
- [x] 4.1 席の表への出し入れを、2 つの関数にまとめる
  - `store_session`・`take_session` を置き、`GhostSeats` の `take`・`put` をモジュールの私有にする。結線の移しは今の順で先に済ませる
  - 機能 `test-support` の下に 2 つを呼ぶ公開の関数を置き、`take`・`put` を直接呼ぶテスト（areka-session と本体）を替える
  - 完了の形: このモジュールの外から `GhostSeats` を出し入れする書き方が組めない
  - _Dispatch: mechanical — 呼び出しの置き換え_
  - _Requirements: 4.2_

- [x] 4.2 席のゴーストの 4 つの値を型 `SeatGhost` にまとめる
  - 実行系（起動の鍵つき）・kanade の送り手・seriko の送り手・ゴーストの根を、`areka-interface` の 1 つの型にする。テスト用の記憶の書き手の差し替えの欄も移す
  - `GhostSession` はこの型を欄に持ち、今の読み口は中の値へ渡すだけにする（置き場はまだ移さない）
  - 実行系を起こすたびに `BootKey` を振り、実行系と一緒に返す
  - テスト: `ref_name` の 3 つの場合（名前が在る・無い・空の文字）
  - 完了の形: 4 つの値の定義と読み書きが `SeatGhost` に在り、今あるテストが通る
  - _Dispatch: standard — 欄の持ち主を移し、起こす道へ鍵を通す_
  - _Requirements: 4.4, 4.10_

- [x] 4.3 `SeatGhost` を席の表へ移し、セッションの読み口を消す
  - セッションを `GhostSession`（席に無い間の全体）と `SeatedSession`（席に在る間の残り）に分ける。席に居る値は席の表 `GhostSeatMap<SeatGhost>` の 1 か所だけに置く
  - `GhostSession` の読み口と書き口を消し、呼び出し元を `seat_ghost`・`seat_ghost_mut`・`seat_kanade`・`seat_seriko`・`seat_ref_name` に替える。テストが状態を組む `SeatGhost::for_test` を `test-support` に置く
  - 作る時点と落とす時点は今と同じにする。降ろす手順の ① は `into_parts` で分け、seriko の送り手を今と同じ行で落とす
  - 完了の形: 消した読み口を呼ぶ所が無く、今あるテストが期待する値を変えずに通る
  - _Depends: 4.1, 4.2_
  - _Dispatch: standard, effort high — 読み口の置き換えが広く、送り手を落とす時点を変えられない。途中では組めないので 1 つにする_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 2.2_

- [x] 4.4 送り手が落ちる道ごとのテストを足す
  - design.md の「送り手の落ちる道」の表の道ごとに、通した後で seriko の受信端が切れていることを確かめる。実行系だけを外す道は、kanade が落ちて seriko が残ることを確かめる
  - 席へ入れた後は 2 つの置き場の両方に値が在り、取り出した後は両方に無いことを確かめる
  - 完了の形: 表の道を 1 つずつ通すテストが通る
  - _Dispatch: standard — 道ごとに場面を組む_
  - _Requirements: 4.2, 4.3_

- [x] 4.5 交代モードの盤を降ろす
  - `Board` と名指す型を `areka-interface` へ移し、資源 `SwapBoard` と `is_hidden`・`is_gated`・`withholds_events` を足す。盤のテスト 6 本とテストの支えも移し、盤を「隠れて台本を待たせている」状態にする関数を `test-support` に置く
  - `GhostSwap` は盤の欄を消し、時計と預かりの鍵だけを持つ。配送のスレッドは `Arc` の複製で盤を書く
  - 完了の形: 盤のテストが移した先で通り、交代の今あるテストが通る
  - _Dispatch: standard — 資源を 2 つに分ける_
  - _Requirements: 4.5, 1.1, 1.2_

- [x] 4.6 席の窓へ隠す印を付け外しする部分を areka-runtime へ移す
  - `seat_hidden` に `plan`・`apply`・`sync_seat_windows` を置く。記録 `ghost_swap_seat_kept_shown` は今の出所を保つ
  - areka-session の `sync_seat` は、マウスの知らせの開け閉めとバルーンを畳むことを残し、今の順で呼ぶ
  - 完了の形: 交代の今あるテストが通り、門の無い席を隠さないテストが通る
  - _Dispatch: standard — 関数を 2 つの層に分け、順を保つ_
  - _Requirements: 4.5, 2.6, 5.4_

- [x] 4.7 入力の門を areka-runtime へ移す
  - `hold.rs` を移し、areka-input・areka-session・本体は `areka_runtime` の `hold` を直接引く。束の `menu_open` は移した関数を指す
  - 完了の形: areka-input に `hold.rs` が無く、今あるテストが通る
  - _Dispatch: mechanical — ファイルの移動と `use` の直し_
  - _Requirements: 2.6_

- [x] 4.8 終了の統合操作を areka-runtime へ移す
  - `quit_app`・`close_windows_for_restart`・`WindowsClosed`・窓を消す 3 つの私有の関数を移す。記録は `target: "areka_session::app_exit"` を付けて出所と文を変えない
  - areka-session の `app_exit` には、窓への閉鎖要求の受け手を残す
  - 完了の形: 終了と起こし直しの今あるテストが通り、実機の走りの道具が使う出所の名前が同じである
  - _Dispatch: mechanical — 関数の移動と出所の定数_
  - _Requirements: 2.6, 5.4_

- [x] 4.9 シェルとバルーンの付け替えの補助を areka-runtime へ移す
  - `layer_root`・`record_last_shell`・`record_last_balloon`・今のバルーンを書き換える中身を移し、記録の出所を `target:` で保つ
  - 束の `set_shell_dir`・`set_current_balloon`・`record_last_skin` は、移した関数と席の表を呼ぶだけにする
  - 完了の形: 層の付け替え → 読み直しかの判定 → 記憶の投函 → `OnShellChanged` の順が今と同じで、差し替えと記憶の今あるテストが通る
  - _Dispatch: standard — 順と出所を保って関数を分ける_
  - _Requirements: 2.2, 2.6, 5.3, 5.4_

- [x] 4.10 テストだけの差し替え口 2 つを `test-support` の下へ移す
  - 画面の範囲と画面の写しを読む差し替え口と、それを読む枝を `#[cfg(any(test, feature = "test-support"))]` の下に置く。本体のテストの書き方は変えない
  - 完了の形: `crate-survey measure` の `hook_bundles` に、この 2 つが出ない
  - _Dispatch: mechanical — 条件の付いた区画へ移すだけ_
  - _Requirements: 2.12_

- [x] 5. `SessionHooks` を消す
- [x] 5.1 差し替えの相の終わりと、席の窓の増減を知らせにする
  - areka-input と areka-session に、知らせの受け手の系と登録の関数を置く。areka-session の `register_systems` が areka-input の分も登録し、終わる相の系を毎フレームの相の前の取り出しより前に置く
  - 毎フレームの相の差し替えの終わりは `SkinPhaseEnded` を送る。スコープの窓を足す 3 か所は、その場で隠す印を付けてから `SeatWindowsChanged` を送る。外した所も同じ知らせを送る
  - areka-input の受け手は差し込みと入力の覚えの消去を、areka-session の受け手は `sync_seat` を行う。本体の 2 つの口（キャラ窓・バルーン窓の後）は、7.2 まで areka-session の受け手が呼ぶ。窓を作る閉包は今のまま直接呼ぶ
  - 読み直しの印はその場で書かない（1.2 の Risks 2: 読む相は無い）。`reload::skin_phase_ended` の全部を areka-session の `SkinPhaseEnded` の受け手で行う。差し替えの相の中の `reload_skin_applied` はこの知らせに含めない（5.2 で直接の読み書きにする）
  - テスト: 登録の関数を呼んだ World で `tell` → 取り出しを行い、受け手が 1 回走る。隠れた席へスコープの窓を足すと同じ相の中で印が付き、「話すときに手前に出る」の相が選ばない。差し込みの今あるテスト 3 本は知らせを回す形にする
  - 完了の形: 上のテストが通り、束の 2 つの欄（差し替えの終わり・窓の増減）が無い
  - _Depends: 3.4, 4.6_
  - _Dispatch: standard, effort high — 同じフレームの中の順を保つ結線_
  - _Requirements: 2.4, 3.1, 3.2, 3.3, 3.4, 3.6, 3.10, 5.2, 5.7, 5.14_

- [x] 5.2 areka-runtime の残りの呼び出しを、状態の直接の読み書きに替える
  - kanade・seriko の送り手、ゴーストの名前とフォルダ名、シェルとバルーンの付け替え、記憶の投函、切替の予約、読み直しの済んだ印、盤、席の終わりを、World から直接読み書きする。状態が無いときの答えは、何もしない束と同じにする
  - areka-runtime のテストの支え 4 つを `SeatGhost` を席の表へ置く形にし、束の口を差し替えていたテストは状態か知らせで組み直す。上の層のテストで期待どおりに動かなくなるものも直す
  - 完了の形: areka-runtime に束の欄を呼ぶ所が無く、areka-runtime のテストが areka-session に依存せずに通る
  - _Dispatch: standard — 呼び出しが広く、テストの組み方を替える_
  - _Requirements: 2.2, 4.1, 4.10, 5.3, 5.10, 6.1, 6.6_

- [x] 5.3 areka-input の呼び出しを、状態の直接の読み書きに替える
  - 見張りとツールチップの番が読む seriko の送り手・切替の予約・席の終わりなどを直接読む
  - 束を差し替えていた areka-input のテストは、状態を置く形にする
  - 完了の形: areka-input が束の型を名指さず、areka-input のテストが areka-session に依存せずに通る
  - _Dispatch: standard — 読み口の置き換えとテストの組み直し_
  - _Requirements: 2.2, 5.10, 6.6_

- [x] 5.4 `SessionHooks` と何もしない束を消す
  - 型・束の定数・据え付け・据え忘れの記録 `session_hooks_missing`・areka-session の `hooks.rs` を消す
  - `hooks::install` を呼ぶテスト（本体の `runtime_tests/` を含む）から呼び出しを消す。何もしない束の答えだけを確かめるテストは消し、名前と理由を記録する
  - 完了の形: ワークスペースに `SessionHooks` が無く、触ったクレートのテストが通る
  - _Dispatch: mechanical — 使われなくなった定義と呼び出しを消す_
  - _Requirements: 2.8, 5.5, 5.10, 5.11_

- [x] 6. 強制退避を直接の呼び出しにして、`InputHooks` を消す
  - areka-input が `quit_app(world, ExitOrigin::Escape)` を直接呼び、束・据え付け・据え忘れの記録 `input_hooks_missing` を消す
  - 据え忘れのテストは消し、据わることだけの確かめは外す。押した処理の中で全部の窓が閉じる確かめは残す
  - 完了の形: ワークスペースに `InputHooks` が無く、強制退避のテストが通る
  - _Dispatch: mechanical — 呼び出し 1 つの置き換えと削除_
  - _Requirements: 2.6, 2.8, 5.5, 5.8, 5.11_

- [x] 7. `BodySystems` を消す（口を組ごとに外し、束は 7.10 で消す）
- [x] 7.1 系の 2 つの口を、系の組への登録に替える
  - areka-input に系の組 `InputSlot` と順を決める関数を置き、順は 1.3 で測った今の順に合わせる（design.md の input_slot の節）
  - 本体の登録の入口 `register_body` を作り、`register_systems` の直後に呼ぶ。インストール・更新・MCP・汲む系・説明書の読み込み・設定の取り込みの系は `BeforeChoiceDrain` へ、今と同じ並びで登録する。メニューの 4 つの系（`poll_menu_query`・`poll_menu_outcome`・`icon_actions::run`・`thumbnail::follow`）は `AfterBalloonLeave` へ入れる。`startup_call::run` と `poll_reset_raise` には組も順も付けない
  - `os_notification::handle_deliveries` に `.before(InputSlot::BeforeChoiceDrain)`、areka-session の 6 つの取り出しの系に `.after(InputSlot::AfterBalloonLeave)` を付ける。この 2 つは試していないので、下のテストで確かめる
  - テスト: design.md の「形を直すテスト」の 1 項目め（areka-input の記録の系と、本体の「輪なしで組める・入れた組の位置で走る・`handle_deliveries` と areka-session の 6 つの系の前後」）
  - 完了の形: 束に `menu_poll`・`after_input` が無く、上のテストが通る
  - _Depends: 1.3_
  - _Dispatch: standard — 系の順を名前で決め直す_
  - _Requirements: 2.5, 3.10, 5.2, 5.7_

- [x] 7.2 窓の増減・結線・席の据え付けを知らせにし、本体の受け手を置く
  - 窓を作る閉包は `SeatWindowsChanged` を、結線の位置は `RuntimeWired` を、席を据える所（組み直しを含む）は `SeatBound` を送る。areka-session の受け手から 5.1 の仮の呼び出しを消す
  - メニュー・投げ込み・近道の各機能が、自分の受信端・系・登録の関数を持つ。`register_body` はそれを順に呼ぶ。メニューの席の消し方も本体が登録する
  - 束の `bind_seat`・`forget_seat` は、台本の要求の受け端（`seat_cues`）の分だけを呼ぶ形にして 7.6 まで残す。受け端の預かりは 1 件だけなので、知らせの受け手へは移さない
  - 置換語は、本体が `LastNameWords` を書き、areka-session が結線の位置で載せる。記録 `install_names_reseeded` の文と出所は保つ。載せ直しのテストは areka-session へ移す
  - 刻みの外で知らせを送りうる手続き（design.md の表・1.2 で足した分を含む）は、戻る前に `drain_layer_notices` を呼ぶ。起動は 4 つの起こし方の後に 1 回呼ぶ
  - メニューの受信端から知らせを取り出して処理する関数を 1 つ作り、取り出しの段の系と `open_from_tray` の先頭（`refusal` より前）の両方から呼ぶ。`handle_release` と `poll_menu_query` は直さない
  - Win32 のメニューの `finish` は、`act` の後に `drain_layer_notices` を呼ぶ
  - テスト: 各機能の登録で受け手が 1 回走る。起動と切替で届く知らせの列と回数を確かめる。OS の終了の受け手を除く、刻みの外の道の今あるテストが通る。席を据え直した後、取り出しの前に `open_from_tray` を呼ぶと新しい結線で聞く。`finish` から席が起きたら、戻る前に受け手が済んでいる
  - 完了の形: 束に窓の後の 2 つと結線の口が無く、`bind_seat`・`forget_seat` は `seat_cues` だけを呼び、インストールと更新の今あるテストが通る
  - _Dispatch: standard, effort high — 3 つの知らせと刻みの外の取り出しをまとめて結線する。送る側と受ける側を分けると機能が止まる_
  - _Requirements: 1.8, 2.2, 2.4, 2.5, 3.2, 3.4, 3.5, 3.10, 5.3, 5.4, 5.7_

- [x] 7.3 切替の終わりと定常到達を知らせにする
  - `SwitchEnded`・`SeatSteady` を送り、インストールと更新の窓口がそれぞれ受け手を持つ。`SeatSteady` はインストールが先になるように名前で順を決める
  - OS のセッションの終了では、終わる相の直後に `drain_layer_notices` を呼ぶ。終わる相で送った `SeatSteady` が、ゴーストを降ろす前に窓口へ届くテストを足す
  - Risks 3 のテスト: 2 つの窓口を据えた World で、今の順と置き換え後の順の両方を流し、窓口の段・印・送る依頼が同じになることを確かめる。違えば 2 つの受け手を 1 つの系にまとめる
  - 完了の形: 束に切替の終わりと定常の口が無く、上のテストが通る
  - _Dispatch: standard — 順が変わりうるので両方の順を確かめる_
  - _Requirements: 2.4, 3.2, 3.5, 3.6, 3.10, 5.2, 5.7_

- [x] 7.4 忙しさを印にする
  - インストールと更新の窓口の書き換えを全部 `with_desk` に通し、末尾の 1 か所で `BusyMarks` を書く。据える所と終了で外す所も印を合わせる
  - 切替・読み直し・シェルとバルーンの切替の入口と交代の進行は、今と同じ順で印を読み、今と同じ理由の語で断る
  - テスト: 窓口の操作を 1 つ進めるたびに「印 == 忙しいかの式」を確かめる。断りの語の優先（更新 → インストール）は印を立てて確かめる
  - 完了の形: 束に忙しさの 2 つの口が無く、窓口を直接借りて書き換える所が無い
  - _Dispatch: standard — 書き換える所を漏れなく 1 か所に通す_
  - _Requirements: 2.3, 4.6, 4.7, 4.8_

- [x] 7.5 起こすのを待たせる条件を印と知らせにする
  - インストールの窓口は、預かりの段が「切替を頼んだ」の間だけ `BootHold` を書く
  - 降ろして窓を閉じた直後に、切り替える席の切替先と印の席で決める。待たせるときは起こす材料を預けて `SwitchBootHeld` を送り、窓口は「降ろした」を返す。返せないときは再開を頼む
  - テスト: 頼んだ席でない席が先に降ろし終えても待たせず知らせも送らない。頼んだ席は待たせる。切替先が違う切替は待たせない。返せないときに再開する
  - 完了の形: 束に待たせる口が無く、上のテストが通る
  - _Dispatch: standard — 条件を変えるただ 1 つの振る舞いの直し_
  - _Requirements: 2.3, 4.9, 5.13, 5.1_

- [x] 7.6 台本の要求の受け口を、機能が登録する列にする
  - `seat_cues` を起動の鍵と席の対応と、全部の席に 1 つの受け端 `BootInbox`・送り口にする。席を据える前の要求は待たせ、捨てる条件と警告は design.md のとおりにする。メニューの送り口も席の鍵を持つ
  - インストールと更新の受け口は鍵を持って要求に添え、元になる受け口を `ScriptCueSinks` へ登録する。areka-session は起こすたびに列を複製して自分の受け口の後ろに並べる
  - テスト: design.md の「台本の要求」の項目（窓を開く要求の分は 7.7）と、`seat_cues` の今あるテスト 4 本を鍵つきの形にする。期待は変えない
  - 席の消し方 `seat_cues::forget` を `register_body` で登録する
  - 完了の形: 束に受け口の列の口・`bind_seat`・`forget_seat` が無く、席ごとの受け端の預かりが無い
  - _Depends: 3.1, 3.3, 7.2_
  - _Dispatch: standard, effort high — 届く順と、席が決まる前の要求の扱いを保つ_
  - _Requirements: 2.5, 2.9, 5.1, 5.4, 6.1_

- [x] 7.7 説明書と設定の窓を開く要求を、本体の受け口で受ける
  - 本体の `WindowOpenCueSink` と取り出しの系（`drain_change_requests` の後・`drain_readme_requests` の前）を足し、areka-session の受け口はこの 2 つの綴りを記録なしで読み飛ばす。綴りの読み分けは areka-session の関数を分け合う
  - 警告 `readme_cue_unsupported`・`readme_cue_send_failed` は今の出所で出す
  - テスト: 2 つの綴りが本体の受け口から 1 回だけ届く。引数つきの警告が 1 回だけ出る。受け口の複製が鍵を引き継ぐ。何もしない束の中身を確かめるテスト 2 本は消し、記録する
  - 完了の形: 束に説明書と設定の窓の口が無く、記録 `settings_open_skipped` がコードに無い
  - _Dispatch: standard — 受け口を 2 つの層に分ける_
  - _Requirements: 2.5, 5.1, 5.4, 5.5, 5.11_

- [x] 7.8 OS のセッションの終了の順を本体で組む
  - `end_session_from` は予算を受けて終わりの記録の取っ手を返す（終わる相の直後の取り出しは 7.3 のまま）。`on_os_session_end` と `end_session_within` は消し、土台を止める呼び出しを外す
  - 本体の受け手が、後始末 → 知らせの取り出し → 土台の停止 → 終わりの記録を同じ予算で行う。ゴーストの窓とタスクバーの窓の両方に同じ受け手を差す
  - テスト: 呼ぶ順と予算。2 種の窓に同じ関数が付く。字面で関数名を探すテストは新しい名前にする
  - 完了の形: 束に土台を止める口が無く、上のテストが通る
  - _Depends: 7.3_
  - _Dispatch: standard — 順を上の層で組み直す_
  - _Requirements: 2.7, 3.5, 5.7, 5.9_

- [x] 7.9 起動入力の作り口を、クロージャの箱から値にする
  - `GhostBootInputsSource` を、本体が据える値にする。helper のパス・記憶の置き場・モジュールの指定は `BootContext` だけに置き、写しを持たない（要件 4.1）。指定の型 `ModulePolicy`（今は areka-session）は `areka-interface` へ移す。areka-session は切替と組み直しで起動入力を自分で組む
  - テストが偽の SHIORI を返す差し替えは `test-support` の下に置き、この作り口を据えているテストを直す
  - 完了の形: 本番の構成に起動入力のクロージャの箱が無く、切替と組み直しの今あるテストが通る
  - _Dispatch: standard — 据える側と組む側の両方を替える_
  - _Requirements: 2.12, 6.1, 5.1_

- [x] 7.10 `BodySystems` を消す
  - 型・束の定数・据え忘れの記録 `body_systems_missing`・`body_systems.rs`・本体の `BODY_SYSTEMS` を消し、`register_systems` の引数を無くす
  - 束を渡していたテストは引数を消す。束が在ることと口を呼ぶ順だけのテストは消して記録する。席の消し方の数は、areka-session の分と本体の分をそれぞれのテストで確かめる
  - 完了の形: ワークスペースに `BodySystems` が無く、触ったクレートのテストが通る
  - _Dispatch: mechanical — 使われなくなった定義と引数を消す_
  - _Requirements: 2.8, 5.5, 5.10, 5.11, 6.1_

- [x] 7.11 終了の門の片付けを、知らせと直接の呼び出しに替える
  - `register_gate` と `GateEntry` から `on_close` を消す。`begin_close` は、門を閉じた後に areka-session の片付け 3 つを直接呼び、`ExitStarted` を送り、`drain_layer_notices` を呼んでから戻る。門が残っていない 2 回目は、どれも行わずに戻る
  - インストール・更新・OS の通知の各機能が `ExitStarted` の受け手を持ち、今の片付けを行う。`install-fetch` の空の片付けは消える。門の登記は残す
  - `begin_close` を使う本体のテストは、各機能の登録の関数で受け手を据える。期待は変えない。`begin_close_runs_registered_cleanup` は「`ExitStarted` が届く」テストに替えて記録する
  - 完了の形: `exit_wait` が関数を値に持たず、終了の今あるテストが通る
  - _Depends: 3.4, 7.3_
  - _Dispatch: standard — 片付けの呼び方を替え、受け手の無いテストの World を直す_
  - _Requirements: 2.4, 3.2, 3.5, 3.10, 5.1, 5.11, 6.1_

- [x] 7.12 `wire_runtime` を起こす前と後に分け、引数 `boot_runtime` を消す
  - design.md の「prepare_runtime」のとおりに `prepare_runtime` と `PreparedRuntime::finish` を置き、`wire_runtime`・`BootRuntimeFn`・`RuntimeOutcome` の `ghost` と `wired` を消す
  - areka-session の `boot_wired` が、間で `boot_runtime` を呼ぶ。起こせなかったときは `PreparedRuntime` を落とし、seriko のスレッドが終わる
  - `wire_tests.rs` の 3 本を分けた形に直し、`zorder_wiring_tests.rs` の結線の行を探す字面を `finish` の呼び出しに替える。期待は変えない
  - 完了の形: areka-runtime が起動の関数を引数に取らず、起動と起動の失敗の今あるテストが通る
  - _Depends: 4.2_
  - _Dispatch: standard — 1 つの関数を 2 つに分け、起こせなかったときに送り手を落とす所を保つ_
  - _Requirements: 2.7, 4.3, 5.1, 6.1_

- [x] 8. `TooltipPort` を消す
- [x] 8.1 ツールチップの注文・報告・使えるかの印の型を足す
  - `areka-interface` に `TooltipRect`・`TooltipRequest`・`TooltipId`・`TooltipProgress`・`TooltipOrder`・`TooltipReport`・`TooltipAvailability`・`TooltipLines` を足す
  - 完了の形: 型が組め、口の型はまだ残っている
  - _Dispatch: mechanical — 設計が型の形を示している_
  - _Requirements: 1.1_

- [x] 8.2 ツールチップを印と注文と報告に替え、`TooltipPort` を消す
  - areka-input の番は印を読み、使えなければ今と同じ理由の語で記録して SHIORI へ聞かない。番号を振って注文を送り、番号の違う報告は読み捨てる。2 本の線は areka-input の登録の関数が作る
  - 本体は、土台を据えた所・汲む系の末尾・止めた所の 3 つで 1 つの関数を通して印を書き、注文を取り出して報告を送る。`Declined` で `tooltip_unavailable` を理由ごとに 1 回出す。刻みの外の取り出しは足さない（1.2 の Risks 7）。注文と報告は `Input` の系の間だけでやり取りする
  - テスト: 印が起動の途中・使えないときに聞かない。失敗の報告で `shell_tooltip_show_failed` を出す。番号の違う報告を読み捨てる。今あるテストは口の代わりに印を置き、期待する記録を変えない
  - 完了の形: ワークスペースに `TooltipPort` が無く、areka-input が areka-reactor に依存していない
  - _Dispatch: standard, effort high — 2 つの層の段の進み方を同時に替える_
  - _Requirements: 2.3, 2.4, 2.8, 5.3, 5.6, 6.3_

- [x] 9. 依存・許す値の表・コメント・文書を着地した形に合わせる
- [x] 9.1 依存の行を整え、`Cargo.lock` と通知の文書を作り直す
  - 本番のソースが使わなくなった通常の依存の行を外す（テストだけが使うものはテストの依存へ移す）。直接使う行は重複でも残す。背骨の向きと、輪が無いことを確かめる
  - `tools/test-all.ps1 -License` で `THIRD-PARTY-NOTICES.md` を作り直す
  - 完了の形: `Cargo.lock` と通知の文書が作り直した結果と一致し、外のクレートと版が増えても変わってもいない
  - _Dispatch: standard — 行ごとに使う所の有無を確かめる_
  - _Requirements: 1.9, 6.2, 6.3, 6.4, 6.5, 6.7_

- [x] 9.2 (P) 許す値の表に残りの行を足す
  - 背骨の 4 クレートの口 0 の 4 行と、areka-input・areka-session から areka-reactor への依存 0 の 4 行を足す。`doc/crate-survey.md` の例の束の名前を、消えていない名前に替える
  - 完了の形: `crate-survey gate` が超えた行を 0 件と答える
  - _Boundary: crate-survey の表と説明_
  - _Dispatch: mechanical — 設計が行を示している_
  - _Requirements: 7.4, 7.5_

- [x] 9.3 (P) ソースのコメントと説明を着地した形に直す
  - 消えた束・口・記録の名前を、今も在るものとして書く所を直す。インターフェースのクレートの `//!` を着地した中身に合わせる
  - `cargo doc` の解けないリンクを 1.1 の数と比べ、増えた分を直す
  - 完了の形: 消えた名前の検索がコメントに当たらず、解けないリンクが前より増えていない
  - _Boundary: crates のソースのコメント_
  - _Dispatch: standard — 文ごとに今の形を確かめて書き直す_
  - _Requirements: 9.1, 9.4, 9.5_

- [x] 9.4 (P) steering を直す
  - `structure.md` に `areka-interface` の節を足し、背骨の各クレートの節の呼び出しと依存の説明を着地した形にする。層の間のやり取りの決まりを 1 か所に書く（design.md の「steering の直し」の 5 項目）
  - `tech.md` の dola を引くクレートの一覧に `areka-interface` を足す
  - 完了の形: steering に消えた束の名前が、今も在るものとして書かれていない
  - _Boundary: .kiro/steering_
  - _Dispatch: mechanical — 設計が書く中身を示している_
  - _Requirements: 9.2, 9.3, 9.4_

- [x] 9.5 (P) 新しい口を足す設計の spec の文書を直す
  - `balloon-delete`・`network-update-canon-order`・`surface-restore-event`・`dressup-state-save` と、1.1 の一覧で新しい口を足すと分かった spec の設計とタスクを、状態・印・知らせ・自分での登録のどれかへ書き直す
  - 直すと要件か利用者に見える動きが変わる spec は直さず、開発者へ報告する（`update_yield` の当てはめを含む）
  - 完了の形: これらの文書が、消えた束へ口を足す形になっていない。直さなかったものは理由つきで報告に在る
  - _Boundary: 未完了の spec の文書（新しい口を足すもの）_
  - _Dispatch: standard — 口ごとに置き換えの形を決める_
  - _Requirements: 8.2, 8.3, 8.4, 8.5_

- [x] 9.6 (P) 残りの未完了の spec の文書の名前を直す
  - 1.1 の一覧のうち 9.5 で扱わない spec の、消えた束と口の名前、席の消し方の数、ファイルの数を、着地した形に直す。設計が無い spec は brief を直す
  - 完了した spec の文書と `roadmap-history.md` は触らない
  - 完了の形: 一覧の全部の spec が、直した・直す所が無い・報告した、のどれかになっている
  - _Boundary: 未完了の spec の文書（名前だけの直し）_
  - _Dispatch: mechanical — 名前と数の置き換え_
  - _Requirements: 8.2, 8.4, 8.5_

- [x] 10. 着地の後の数を測り、確かめて報告する
  - `crate-survey measure --baseline target/crate-survey/before.json` と `gate` を回し、束ごとの口の数・口ごとの置き換えた形と移し先・直接と重複の依存の数・依存の段の前後を research.md に書く。段か行が増えた分は、インターフェースのクレートのためかを示す
  - 束が 1 つも残っていないことと、口を関数を値に持つ別の形へ移しただけの所が無いことを検索で確かめる（自分で登録する列は、知らせの送り口の列・受け口の列・席の消し方の列だけ）
  - 本番・テスト・例が、機能を付けた形も含めて警告なしで組めること、記録の文・名前・出所と SHIORI へのイベントの順を固定するテストが通ること、消したテストの名前と理由がそろっていることを確かめる
  - 完了の形: research.md に前後の表と確かめの結果が在り、`gate` が超えた行 0 件と答える
  - _Depends: 9.1, 9.2, 9.3, 9.4, 9.5, 9.6_
  - _Dispatch: standard — 数の読み取りと、残りが無いことの確かめ_
  - _Requirements: 2.8, 2.9, 5.1, 5.11, 5.12, 7.1, 7.2, 7.3, 7.6, 10.1, 10.2_

## Implementation Notes

- 1.1: 上向きの呼び出しが 2 つ漏れていた（`ExitGates` の `on_close`・`wire_runtime` の `boot_runtime`）。詳しくは research.md 16.3。
- 1.3: `Input` で順を名前で決めていない系の順は、登録の順では決まらず、順の指定の組み方で変わる（7.1 で測って分かった）。順を保ちたい所は名前で決め、`Input` の系を足すか動かしたら順を測り直す。
- 3.1: `areka-runtime` の `ScopeGate`（`scope_cue.rs`）は `bind_boot` を内側の受け口へ渡さない。7.6 で鍵を使い始めるときに、渡すか要らないかを決める。
- 3.2: 終えた刻みの番号は、送り口の列が在るときだけ控えられる。3.4 の `register_frame_system` で、最初の刻みより前に `LayerNoticeSubscribers` を据える（据えないと、後から `subscribe` した直後の `tick_running` が真のままになる）。
- 3.3: `LastNameWords::flat` は空のときの守りを持たない。7.2 で載せる 2 か所（areka-session の結線の位置と、本体の `update`）の両方に、「空なら載せない」守りを残す。
- 3.4: 系の数を固定するテスト `the_registration_lands_the_frame_system_in_update_only` の数を直した（`Update` 1→3、`FrameFinalize` 6→7。`register_frame_system` が系を足すため）。
- 3.4: `close_tick` は `FrameFinalize` の中で順を持たない。`FrameFinalize` の系から知らせを送らず、`drain_layer_notices` も呼ばない。
- 3.4: 受け手を `subscribe` して `tell` する World は、`register_frame_system` か受け手の系の登録で `LayerNoticeDrain` の段を持たせる（段が無いと取り出しが panic する）。
- 4.1: テストの `seat_like_production`（`alloc_idle_tests.rs`・`alloc_talk_test_support.rs`）は、席のセッションを `mem::replace` で丸ごと置き換える。4.3 で、取り出して入れ直す形か、席の `SeatGhost` へ送り手を据える形に直す。
- 4.2: 起動の鍵は起動が成功した後に作られる。7.6 で `ScriptCueSinks::for_boot` へ渡すため、受け口を組むより前（`boot_runtime` の先頭）へ移す。分けずに据えたときの `error!` は `GhostSession::attach_runtime` に在るので、4.3 で据え方を変えるときに落とさない。
- 4.3: `cargo check --all-targets` は dev 依存で test-support が入るため、製品の組み方でだけ出る警告を見落とす。`cargo check -p areka` も回す。`doc/compat-architecture.md` の `GhostSession::logsink_fallback` は `SeatedSession::logsink_fallback` に変わった（9.x の文書のタスクで直す）。
- 4.5: `swap_board::is_hidden` は、隠す設定でも門の無い席には偽を返す。4.6 の `plan` が「隠すはずなのに見せたまま」を知るには、`swap_board::lock` で盤を直接読む。`.kiro/steering/structure.md` の `ghost_swap/board.rs` の行は 9.x で直す。
- 4.6: 画面の更新を起こす行を持つファイルを別のクレートへ移したら、本体の `tick_gate_config_producers_tests.rs` の名簿 `AREKA_PRODUCERS` も直す（名前の辞書順）。
- 4.7: `.kiro/steering/structure.md` の areka-input の並びに `hold.rs` が残っている（9.x で直す）。
- 4.8: 実機の走りの道具が頼るログの行を別のファイルへ移したら、`crates/real-run-kit/src/launch_tests.rs` の `RELIED_LINES` に行を足す（`cargo test -p real-run-kit --lib` が確かめる）。`structure.md` の `app_exit.rs` の行は 9.x で直す。
- 4.9: areka-session の `seat_current_mut` は、使う側がテストだけになった。5.2 で束を消すときに `test-support` の下へ移す。
- 5.1: **利用者から見て変わる点（開発者が承認し、要件 5.14 に書いた）。** シェルとバルーンの両方を含む読み直し（`\![reload,descript]` と MCP の `reload`）は、前の `main` ではシェルの後で失敗して終わっていた。知らせにした結果、バルーンまで読み直すようになる。PR の本文にも書く（詳しくは research.md 16.7 の Risks 2）。
- 5.2: 使われなくなった束の欄 9 つと `session_hooks_missing` は、5.4 を待たずにここで消した。残る欄は `seriko_sink`・`ghost_switch_in_flight`・`seat_leaving`（areka-input が使う）だけ。口と一緒にテストを消すときは、実際の読み先まで守っていたテストかを確かめ、守っていたなら新しいコードを通すテストに替える。
- 5.3: areka-input が `areka_seriko` を名指すのは、テストの支えだけになった。9.1 で、依存を dev-dependencies へ移せるかを見る（`balloon_test_support.rs` が `test-support` 機能でも組まれるかを先に確かめる）。
- 5.4: 範囲外の揺れ: `mcp::check_script::check_script_tests::omitted_or_matching_name_answers_with_the_running_ghost` は、CPU が混むと稀に赤くなる。`dispatch` の直後に「まだ答えが無い」ことを求めるが、裏のスレッドが先に答えうる。merge-base にも在る（コードを読んで判断・再現はしていない）。直すならテスト側で `at_once` が空であることを求めない。
- 7.1: 組だけを付けると `Input` の順が変わったので、本体の 6 つの系と、areka-session の 6 つの取り出しの順を全部名前で決めた。取り出しの順は、同じ刻みに届いた 2 つの要求のどちらが通るかを決める。
- 7.2: 窓を作る閉包がその場で `sync_seat` を呼び、受け手がもう 1 回呼ぶので、門の無い席を隠す設定で起こしたときだけ、デバッグの記録 `ghost_swap_seat_kept_shown` が 2 行出る。7.3 の始めに、閉包の側を記録しない `seat_hidden::sync_seat_windows` に替えて 1 行に戻す。
- 7.3: 2 つの窓口の受け手を分けると `OnUpdateResult` が失われる場面が在ったので、`desk_notices.rs` の 1 つにまとめた。kanade の通知を何件も続けて処理する所では、1 件ごとに取り出さないと、ほかのゴーストへ送る要求の順が変わる（research.md 16.10）。`session_end.rs` の取り出しを固定するテストは無い。固定するなら 7.8 の順のテストで行う。
- 7.4: 窓口の書き換えが `with_desk` を通ることは型では縛れない。窓口に触るときは `with_desk` を使い、`non_send_mut` で直接借りない。
- 7.5: `doc/compat-architecture.md` の 357 行付近は、`run_overwrite_between` を `switch_to` が呼ぶと書いている。今は知らせの受け手が呼ぶ（9.x の文書のタスクで直す）。
- 7.6: `ScopeGate` は `bind_boot` を内側へ渡さないままでよい（包むのは鍵を使わない面と文字の受け口だけで、登録した受け口は包まない）。最初の起動に失敗して、記録だけの受け口で起き直したときは、失敗した起動の要求を記録なしで捨てる（前は席へ渡った。design.md の決めのとおり）。
- 7.8: 9.x の文書で直す: `.kiro/steering/structure.md` の 503 行付近（areka-session が `BodySystems.stop_reactor` で土台を止めると書いている）と、`doc/compat-architecture.md` の 344 行付近（`session_end_drops_switch_reservation`・`session_end_after_fault_exit_keeps_mark` は `areka-session/src/session_end_tests.rs` に在る）。範囲外: `FrameFinalize` の `tooltip_frame` と重なりの順の系の間に名前で決めた順が無い。同じフレームで後から最前面の窓が上がると、ツールチップが次の確かめまで隠れうる（コードを読んで判断・`main` にも在る）。
- 7.9: 9.4 で直す: `.kiro/steering/structure.md` の 312 行付近は、`ModulePolicy` が `boot_request.rs` に在ると書いている（今は `areka-interface` の `boot_context.rs`）。
- 7.10: 9.4 で直す: `.kiro/steering/structure.md` の 305・364・503 行付近は、束が今も在ると書いている。
- 7.12: 範囲外の揺れ（`alloc-talk-cage-flakes` の brief へ申し送る）: ほかのテストと並べた走りで 1 回だけ赤。`a_second_silent_second_change_round_trip_leaves_no_live_bytes` は −1,132（確保 55 回・解放 72 回）、`a_long_talk_through_shiori_leaves_nothing_beyond_a_short_one` は長い → 短いに +260・短い → 短いに −260（回数の差は 5）。直後の 25 本まとめての走りは、単独で 3 回・ほかと並べて 2 回とも緑。このテストは今回分けた起動の関数を通らない。9.3 の検索の名前に `wire_runtime` を足す（コメントに約 25 か所・`frame/wiring.rs` のリンク 2 つを含む）。9.4 は `.kiro/steering/structure.md` の 343 行付近。
- 8.2: 8.2: 注文の取り出しは、設計の「汲む系の後」でなく `InputSlot::AfterCharWatch`（汲む系の前）に置いた。土台を止めた後の報告を 1 回足した。どちらも前と同じ時点と記録を保つため（design.md を合わせた）。9.4 で `structure.md` の 318 行・354 行付近の `TooltipPort`・`tooltip_port.rs` を直す。
- 9.1: 9.1: 通知の文書は `tools/test-all.ps1 -ChecksOnly -License` で作り直した（`-License` だけだと全体テストまで走る）。full suite: left to /kiro-complete。
- 並走の約束（12-30 に `keyframe-definition`・`choice-marker-styling`・`nicxlive-rs` と確かめた）: コードの重なりは 0。`Cargo.lock` と `THIRD-PARTY-NOTICES.md` は、後から着地する方が `main` を取り込んで作り直す。`tech.md` の「dola を引く crate」の 1 行は、`keyframe-definition` も `areka-emo-compose` を足すので、後から着地する方が両方の名前を残す。9.4 は `structure.md` の `areka-emo-compose` の節と、`tech.md` の「crates.io への公開」「Testing」「Required Tools」を触らない。9.5・9.6 は、クラウドで走っている spec の文書（`sound-canon-tags` など）を直さず、ずれを報告に載せる。
- 9.4: 範囲の外の古い記述（この spec より前から。直していない）: `doc/compat-architecture.md` の、名前とファイルの組が合わないかもしれない約 30 組（130・186・213・214・250・447 行など。確かめていない）。
- 9.5: 9.5: 直した spec 6 本の新しい形は research.md 16.15 に在る。新しい関数の形と依存は、組んで確かめていない。`dressup-state-save` の `DressReporter`（`areka-runtime` から `areka-seriko` へ渡す関数）は、背骨の 4 クレートの外なので残した。残すかは開発者に聞く。
- 9.6: 9.6: 直した spec と新しい形は research.md 16.16 に在る。`double-boot-guard` は、起動の途中で記憶を書けずに終わるときも入口を閉じる（`write_failure::fatal`）。ほかのセッションで走る `makoto-reload-directives` の brief.md 77 行は、`ReloadInFlight` などの置き場が古い（`areka-interface` の `reload_in_flight.rs` が正しい）。直していない。
- 10: 11 クレートのテストを並べて回したとき、`alloc_talk_shiori_tests` の 2 本が赤（単独では緑）。`a_second_emo2_talk_through_shiori_leaves_no_live_bytes` は −32（期待 0・確保 3,811・解放 3,811）、`one_allocation_carried_out_of_the_second_talk_through_shiori_turns_its_cage_red` は −124（期待 40・確保 891・解放 895）。32 バイトのずれは `alloc-talk-cage-flakes` の brief にまだ無い大きさ。7.12 の値と一緒に brief へ申し送った。
- 全体テスト: `/kiro-complete` で 1 回だけ回す。
- 最終の検証（2026-12-31）: GO。要件 82 項目・統合・設計・機械の確かめと、本物の areka を起こす確かめに合格。起こしたのは、起動と終了の 5 本（`smoke_boot_loop_exit`）、起動時のインストールの 2 本（`startup_install_real_run`）、本物のツールチップの 3 本（`gui_tooltip_hover_`。`AREKA_REACTOR_REAL_RUN=1` が無いと、測らずに ok と出る）。全体テストは `/kiro-complete` で 1 回だけ回す。動かしていないもの: ゴーストの切替・ネットワーク更新・本物の OS 終了。
- 完了時にその場で解決（1 件）: `doc/compat-architecture.md` の名前とファイルの組を、スクリプトで全部照らした。古かった 9 か所を直し、残りは合っていた（9.4 の約 30 組の件は、これで終わり）。
- 完了時に取り下げ（1 件）: 7.8 のツールチップと重なりの順の件は、直さない。`wintf` の `tooltip/mod.rs` に、覆われるのは長くても 100 ミリ秒という決めが在る。
- 完了時に起票済みと確かめたもの: 5.4 の揺れは `check-script-arg-checks` の要件と `areka-test-parallel-flakes` の件 3 に在る。`alloc_talk` の揺れは `alloc-talk-cage-flakes` に在る。`frame/switch.rs` が 988 行である件は `makoto-reload-directives` の research.md に在る。
- 完了時の申し送り（1 件）: `crate-tangle-tests-home` の brief.md。新しい起票は 0 件。
