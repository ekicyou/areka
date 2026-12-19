# Implementation Plan

- [x] 1. 土台: 文章の窓を開く道と窓の骨組み（areka-reactor）
- [x] 1.1 文章の窓を開く公開の口と線を足す
  - 文章の窓の記述（題・上の部分・写すボタン・本文）と写すボタン（文言・写す文字列・写せた文言・写せなかった文言）の 2 つの型を公開の口に足し、crate の根から見せる
  - 線に「文章の窓を開く」仕事を足し、土台の口が `send_if_open` の道（アイコンの設定と同じ）で載せる。`run_job` には記録だけの仮の腕を必ず足し（全ての `Job` を並べる `match` のため）、1.4 が窓の宣言の口を呼ぶ腕に置き換える
  - 兄弟のテストで、「起動中」に呼ぶと溜まって「使える」の後に送られること、「使えない」「止まった」では線に載らないこと、新しい型が `Send + 'static` で所有の型であることを固定する
  - 完了の状態: `cargo check -p areka-reactor` が通り、土台のテストと型の検査が緑で、帳簿のコードは変わっていない
  - _Dispatch: standard — 口の形は設計が決めるが、線と土台の状態ごとの送り方の配線が要る_
  - _Requirements: 4.1, 5.1, 5.2, 7.5, 8.5_

- [x] 1.2 上流を綴れる場所の番人を、宣言のファイルと窓の区画に広げる
  - 番人のテストを「`windows_reactor` を綴れるのは reactor のスレッドの宣言のファイル（`app.rs`）と、窓の区画（`reactor_thread/window/`）の下のファイルだけ」に替え、テストの名前と失敗の文を直す
  - 宣言のファイルと区画の中で `pub(super)` でない `pub` を赤にする検査と、赤を作る試験 2 本を新しい決まりに合わせる
  - 完了の状態: 区画の外に綴りを置いた試験と、区画の中の `pub` の試験が赤になり、今のコードでは番人が緑
  - _Dispatch: standard — 決まりの形は設計が決めるが、区画をたどる検査の作り直しが要る_
  - _Requirements: 4.1, 8.5_

- [x] 1.3 文章の窓の部品の骨組みを上流の作法で作る
  - 窓の区画を新しく置き、文章の窓を上流の `Component` 1 つで作る（入力は記述の共有の参照・型つきの `Message`）
  - 中身は上流の部品だけ: 上の部分の選べる文章、下の部分は `ScrollViewer` の中に焦点を置ける包みと選べる文章 1 つ（まず 1 つの文章の形）。題は `window_frame` で 1 度だけ宣言し、大きさ・位置・アイコン・色は宣言しない
  - 作ったときに `run_window` で取っ手を頼み、届いたら控えに置いて開いた記録（`open_ms`・`body_bytes`）を残し、本文の包みへ焦点を頼む。断られたら記録だけ残し、`unwrap`／`expect` を書かない
  - Esc で自分の窓を閉じる（先に控えを消してから `close_window`）。部品が落ちるときに控えを消して閉じた記録を残す。閉鎖要求は上流の窓の既定のまま窓だけが閉じ、`Notice` に回さない
  - 「前へ出したか」「記述を替えるか」「Esc か」の判断を純粋な関数に分け、区画の兄弟テストで固定する
  - 完了の状態: 区画の兄弟テストと番人のテストが緑で、部品は areka の側で WinUI の束縛を使っていない
  - _Dispatch: standard, effort high — 設計が形を決めるが、上流の部品で組む初めての窓で上流の約束（題は 1 度・見張りを重ねない）を守る細かさが要る_
  - _Requirements: 4.3, 4.7, 4.10, 5.3, 5.4, 5.5, 5.8, 5.9, 6.2, 6.3, 6.4, 7.4, 8.5_

- [x] 1.4 reactor のアプリに文章の窓を宣言し、開く・前へ出す
  - アプリの状態に記述を持たせ、在るときだけ文章の窓を固定の鍵 1 つで宣言する。一度宣言したら areka が終わるまで宣言したままにする
  - 「文章の窓を開く」メッセージで、前へ出したか／頼まれたかを記録し、記述が違うときだけ差し替えてから `show_window` を呼ぶ
  - 入口の外から送る口を足し、送れないときは送れなかった記録だけを残して窓を開かない。止める道は今の `Exit` のままにし、畳む順に窓を足さない
  - reactor のスレッドの仕事の腕（`run_job`）の、1.1 が置いた仮の腕を、この口を呼ぶ腕に置き換える（`STAGE` を借りない）
  - 完了の状態: `areka-reactor` のテストが全部緑で、x64 と ARM64 の `cargo check` と `clippy` が通る
  - _Dispatch: standard — 宣言と `show_window` の形は設計が決めるが、アプリの状態の持ち方と配線が要る_
  - _Requirements: 4.1, 5.1, 5.2, 5.6, 5.7, 7.2, 7.3, 7.4_

- [x] 2. areka の側: 窓の文章と「バージョン情報」の分かれ道
- [x] 2.1 (P) 窓に出す文章を組む純粋な関数を作る
  - 題（固定）・リポジトリの URL・CPU の名の写し（x86_64→x64・aarch64→ARM64・ほかはそのまま）・報告の 1 行（`areka {版} ({CPU})`）・上の部分（報告の行・URL・空行・本体のライセンスの全文）・写すボタンの 4 つの文言・本文（根の第三者のライセンスの全文）を組み、文章の窓の記述を返す
  - 版はコンパイル時の crate の版、2 つのライセンスは根のファイルの埋め込みにし、ゴースト・席・OS の状態を引数に取らない
  - 兄弟テストで、写しの表・報告の行・上の部分の並び・OS とランタイムの語を含まないこと・題・本文が根のファイルを読み直した中身と同じで CR を含まないこと・ボタンの文言を固定する
  - 完了の状態: 兄弟テストが緑で、exe の隣のファイルを読む道が無い
  - _Boundary: VersionInfo_
  - _Depends: 1.1_
  - _Dispatch: mechanical — 関数の形と期待の値を設計が与え、1 つのファイルに収まる_
  - _Requirements: 4.2, 4.3, 4.4, 4.5, 4.6, 4.8, 4.9, 4.10, 4.11, 8.5_

- [x] 2.2 「バージョン情報」の分かれ道と動作を作る
  - 土台の状態（机が無いことを含む）から「開く」「ランタイムの案内」「記録だけ（理由つき）」を決める純粋な関数を作る。どのメニューから選んだかは見ない
  - 案内の項目の閉包の中身を「理由を受けて案内を出す」関数へ切り出し、今の案内の項目はそれを呼ぶだけにする（働きは変えない）
  - 動作の本体は、選んだ記録（状態つき）を残し、「開く」なら土台の口へ 2.1 の記述を渡し、「案内」なら切り出した関数を呼び、「記録だけ」なら理由を `warn!`（止まる途中は `debug!`）で残す。メッセージボックスを出さない
  - 兄弟テストで、分かれ道の全ての腕（起動中・使える→開く、ランタイムが無い・古い→案内、起動の失敗・途中で終わった・止まった・机が無い→記録だけ）を固定する
  - 完了の状態: 兄弟テストと案内のテストが緑で、動作の本体を筋書きから呼べる
  - _Depends: 1.1, 2.1_
  - _Dispatch: standard — 分かれ道の形は設計が決めるが、案内の切り出しと土台の机への配線が要る_
  - _Requirements: 4.1, 7.1, 7.5, 7.6, 7.7, 8.5_

- [x] 2.3 確かめの走りに筋書き `info` を足す
  - 起こし方の綴り（`info:0,0`）を読み、筋書きの種類に「情報」を足す
  - 筋書きは、土台が「使える」になった後に 2.2 の動作の本体を 1 回呼び、1 秒後にもう 1 回呼ぶ（2 回目は前へ出す道）。メニューの状態機械には入れない
  - 兄弟テストで綴りの読み方と呼ぶ順を固定する。新しいファイルは置かず、reactor の確かめの区画の `mod.rs` は触らない
  - 完了の状態: 筋書きの兄弟テストが緑で、`AREKA_REACTOR_TRIAL=info:0,0` で起こすと窓を開く道を通る
  - _Depends: 1.4_
  - _Dispatch: mechanical — 今の筋書きの並びに 1 つ足す形が在る_
  - _Requirements: 8.4_

- [x] 3. 早い測りで本文の形と色の扱いを決める
  - 窓の並べ方は、ブラウザーと同じ形のタブ（上流の `TabView`）に組み替える。1 つ目「バージョン情報」（写すボタン・報告の行・URL・本体のライセンス）、2 つ目「第三者のライセンス」（全文）。開いたときは 1 つ目を選び、タブは閉じる・足す・並べ替えるを出さない。記述にタブの見出し 2 つを足し、2.1 の組み立てと兄弟テストも合わせる（開発者の裁定 2026-12-18）
  - 1〜2 で窓を開く道を一通り作った後に測る（筋書き `info` で開くには 2.1〜2.3 が要るため）
  - 筋書き `info` で実機に本物の第三者のライセンスの全文（約 167KB・4,253 行）を入れて窓を開き、選んでから版が読めるまでの時間（記録の時刻の差と目で見た時間）・最後の行まで描かれるか・ホイールとキー（矢印・Page Up／Page Down・Home／End）のスクロール・マウスと Ctrl＋A／Ctrl＋C の選択と写し・動いている途中で Windows のライト／ダークを切り替えた後に開いた窓の色を測る
  - 結果から本文の形を 1 つ選ぶ: 既定（`ScrollViewer`＋焦点の包み＋選べる文章）・読むだけの文字欄・見出しごとの塊（`Expander`）
  - 既定でない形を選んだときは、同じタスクで文章の窓の部品と（塊のときは）記述の本文の型・2.1 の組み立てと兄弟テストを選んだ形に直す。色が合わないときだけ、`view` で開くときの Windows の色を `window_visuals` に渡す（土台の色を読む関数の見え方を広げるだけ）
  - 完了の状態: 測った数と選んだ形と理由を、日付つきで `research.md` の測りの記録に書き、選んだ形で `areka-reactor` と `areka` の兄弟テストが緑
  - _Depends: 2.3_
  - _Dispatch: judgment — 本文の形と色の扱いは設計が測りに預けた構造の決め_
  - _Requirements: 4.7, 6.1, 6.3, 6.4, 6.5, 8.4_

- [x] 4. メニューの「情報」サブメニュー
- [x] 4.1 kanade の照会の許可表に 2 名を足す
  - `inforootbutton.caption`・`firststaffbutton.caption` を ukadoc の URL の注釈つきで足し（26 名）、冒頭の注釈の数と内訳、凍結のテストの数と文を直す
  - 完了の状態: `areka-kanade` のテストが緑で、許可表が 26 名
  - _Dispatch: mechanical — 今の表に行を足し数を直すだけ_
  - _Requirements: 3.1, 3.2_

- [x] 4.2 最上位の枠「説明書」を「情報」に替える
  - 枠の名前を中身に合わせて「情報」に替え、並びの 13 番目と群 2（単独）は変えない
  - 項目名の表の行を `inforootbutton.caption`・既定名「情報」にし、群の決め方と、案内の項目が借りる枠の名前を直す。モジュールの冒頭の説明の「説明書・終了」を「情報・終了」に直す
  - 枠の名前を引くテスト（メニューの各テスト・セッションのテスト 2 本・アイコンの動作のテスト 1 行）を名前の置き換えで直す
  - 完了の状態: `cargo test -p areka` のメニュー・セッション・アイコンのテストが緑で、最上位の並びが 15 のまま
  - _Depends: 4.1_
  - _Dispatch: mechanical — 名前の置き換えで、触るファイルを設計が挙げる_
  - _Requirements: 1.1, 1.2, 3.1_

- [x] 4.3 「情報」サブメニューの中身を作る
  - 「情報」の供給関数を作り、見出しは常に選べる形、子は上から「説明書」（今の説明書の項目と開き方を移した物・説明書が無ければ子だけ灰色）と「バージョン情報」（常に選べる・2.2 の動作の本体を呼ぶ）にする。スコープを見ない
  - 子の項目名の表（`readmebutton.caption`→「説明書」・`firststaffbutton.caption`→「バージョン情報」）を足し、子の名前と照会の名前はこの表から取る。照会・既定名・`&`・記録は今の道を通す
  - 登記で「情報」の枠にこの供給関数を結ぶ
  - 兄弟テストで、子の並び・見出しが常に選べる・説明書が無いと子だけ灰色・スコープ 0 と 1 で同じ中身・項目名が値・空・失敗で決まり `&` が通る・子の表の名前が許可表に在ることを固定し、最上位の「説明書」を見ていたテストを「情報」の子を見る形に直す
  - 完了の状態: `cargo test -p areka` のメニューのテストが緑で、Win32 のメニューの写しにも「情報」とその子が同じ並びで出る
  - _Depends: 2.2, 4.1_
  - _Dispatch: standard — 枠と子の形は設計が決めるが、説明書の項目の移し替えと登記の配線が要る_
  - _Requirements: 1.1, 1.3, 1.4, 1.5, 1.6, 1.7, 2.1, 2.2, 2.3, 3.1, 3.2, 3.3, 3.4, 3.5, 8.5_

- [x] 5. 文章の窓の残り（areka-reactor）
- [x] 5.1 (P) 写すボタンで報告の 1 行をクリップボードへ写す
  - 自前の束縛の名前の表に、WinRT の `DataPackage`（生成）・`SetText`・`Clipboard` の `SetContent`／`Flush` を足し、生成器で束縛を作り直す。WinUI の窓と XAML の部品の名前は足さない（束縛と使う側を同じタスクで入れ、使わない名前の警告を 0 に保つ）
  - 上の部分に上流のボタンと結果の文言を並べ、押すと記述の写す文字列を自前の束縛のクリップボードに置いて `Flush` する
  - 写せたら「写せた」の文言と `debug!`、写せなかったら「写せなかった」の文言と理由つきの `error!` を残し、メッセージボックスを出さない
  - 写した結果の文言を決める純粋な関数を区画の兄弟テストで固定する（3 つの状態）
  - 完了の状態: 区画の兄弟テストが緑で、生成器の `--check` が通り、使わない名前の警告が 0 で、x64 と ARM64 の `cargo check` と `clippy` が通る
  - _Boundary: TextWindow_
  - _Depends: 3_
  - _Dispatch: standard — ボタンと状態は設計が決めるが、WinRT のクリップボードの呼び出しを組む_
  - _Requirements: 4.11, 4.12, 4.13, 8.5_

- [x] 5.2 (P) メニューの最前面の処理から文章の窓を外す
  - メニューの窓を数える処理が、土台の窓に加えて開いている文章の窓（控えの取っ手）を数えないようにする
  - 前面の控えと戻しの「reactor のスレッドの窓か」の判定から文章の窓を除き、メニューの前に前面だった文章の窓を控えて、閉じた後に戻す
  - 判定を純粋な関数に分け、兄弟テストで「メニューの窓に数えない」「前面の控えの相手にする」「閉じた後に前面を戻す相手にする」を固定する。クラス名で見分けない
  - 完了の状態: メニューの兄弟テストが緑で、文章の窓が開いていないときの振る舞いは今と同じ
  - _Boundary: MenuTopmostFilter_
  - _Depends: 1.3, 3_
  - _Dispatch: standard — 判定の形は設計が決めるが、今の Win32 のコードへの配線が要る_
  - _Requirements: 5.10, 8.5_

- [x] 6. 実機の試験と目で見る確かめ
- [x] 6.1 筋書き `info` の実機の試験 2 本を足す
  - 開く・前へ出す・閉鎖要求: 開いた記録（`open_ms` を証拠に残す）と前へ出した記録を待ち、題「areka のバージョン情報」の窓だけへ `WM_CLOSE` を送り、閉じた記録が出て areka と土台の窓が動き続けることを確かめる
  - 開いたまま終わる: 窓が開いた後に areka を閉じ、終了コード 0・プロセスが残らない・止まるまでの上限の中で終わることを確かめる
  - 排他テストの机で `AREKA_REACTOR_REAL_RUN` を立てて走らせる
  - 完了の状態: 2 本が実機で緑で、記録の行の証拠が残る
  - _Depends: 2.3, 5.2_
  - _Dispatch: standard — 今の実機の試験の型に乗るが、窓を探して閉鎖要求を送る手順を組む_
  - _Requirements: 4.1, 5.2, 5.4, 5.7, 7.4, 8.4_

- [x] 6.2 目で見る確かめと測りの記録を残す
  - メニューから「情報」→「バージョン情報」で開き、1 秒以内に版が読める・ホイール／バー／キーでスクロールできる・選んで Ctrl＋A／Ctrl＋C で写せる・写すボタンで 1 行が写り写せた文言が出る・Esc／Alt＋F4 で窓だけ閉じる・メニューを開いても文章の窓が最前面にならない・タスクバーと Alt＋Tab に出る・ライト／ダークを切り替えた後でも読める色、を確かめる
  - キャラクターの右クリックと通知領域の右クリックの両方で「情報」とその子が同じに出ることを確かめる
  - 完了の状態: 結果を日付つきで `research.md` の測りの記録に書き、外れた項目が無い
  - _Depends: 4.3, 5.1, 6.1_
  - _Dispatch: standard — 確かめる項目は設計が挙げるが、実機の画面の操作で測る_
  - _Requirements: 1.5, 1.6, 4.7, 4.11, 4.12, 5.3, 5.9, 5.10, 6.1, 6.3, 8.4_

- [x] 7. 説明書・台帳・steering
- [x] 7.1 (P) 利用者向けの説明書の 3 か所を直す
  - 「右クリックメニュー」の節の最上位の並びの「説明書」を「情報」に替え、「情報」の中の「説明書」「バージョン情報」の働きと、WinUI3 で描けないときにランタイムの案内が出ることを書き、ライセンスの節の `THIRD-PARTY-NOTICES.md` の文に、メニューの「バージョン情報」でも読めることを書き足す
  - 同じウェーブのほかの spec の行に触らない。配布の zip の組み立て（`tools/`）は触らず、zip に `THIRD-PARTY-NOTICES.md` が今のまま入ることを確かめる
  - 完了の状態: 説明書の 3 か所が直り、`tools/` に差分が無い
  - _Boundary: Docs_
  - _Dispatch: mechanical — 直す場所と中身を要件と設計が与える_
  - _Requirements: 8.1, 8.3_

- [x] 7.2 (P) 網羅台帳の 3 行を書き換えて報告を作り直す
  - `inforootbutton.caption`・`firststaffbutton.caption`（持ち主 `version-info-menu`）と `callghostrootbutton.caption`（持ち主 `ghost-call`）の 3 行を引いている状態へ書き換える
  - 報告は生成の道具の `report`・`report-summary` で作り直し、手で直さない。`check` を通す
  - 完了の状態: 道具の `check` が通り、生成した報告に 3 行の新しい状態が出る
  - _Boundary: Docs_
  - _Dispatch: mechanical — 書き換える行と道具の手順を設計が与える_
  - _Requirements: 8.2_

- [x] 7.3 steering と試験の文書を新しい決まりに合わせる
  - `tech.md`: 上流を綴れる場所を宣言のファイルと窓の区画に替え、「上流に頼る所」に窓の項（宣言した窓の開閉と取っ手の失敗は上流の panic・アイコンを宣言しているあいだは窓を全部閉じても終わらない・`show_window` は宣言の後に処理される・題は 1 度だけ・下地の色は上流が当てる・`run_window` は開いた窓の取っ手を渡す）と筋書き `info` を足す
  - `structure.md`: `areka-reactor` の部品の一覧に文章の窓、境界の文に綴れる場所、`menu/` のモジュールの一覧に新しい 2 つを足す。`doc/testing.md` の土台の実機の試験の節に筋書き `info` の 1 行を足す
  - 完了の状態: 3 つの文書が 1.2 の番人と 2.3 の筋書きと同じ決まりを書いている
  - _Depends: 1.2, 2.3_
  - _Dispatch: mechanical — 足す中身を設計が挙げる_
  - _Requirements: 7.2, 8.4_

- [x] 8. 説明書の窓
- [x] 8.1 文章の窓の記述をタブの並びにし、鍵を呼び手が決める番号にする（公開の口）
  - `TextWindowId(pub u32)` と `TextTab { heading, text, copy: Option<CopyButton> }` を足し、`TextWindowDescription` を `{ title, tabs }` にして crate の根から見せる
  - `Foundation::show_text_window(id, window)` と `Job::ShowTextWindow(TextWindowId, Box<..>)` にし、`run_job` の腕と `app::show_text_window` に鍵を通す（この段では鍵ごとの宣言はまだ作らず、`app.rs` は受けた鍵を記録に載せて今の 1 つの窓へ渡す）
  - `version_info::description()` をタブ 2 つ（1 つ目に写すボタン）で組み、`info_frame` は `VERSION_INFO_WINDOW` で頼む。窓の番号の定数 2 つを `menu/mod.rs` に置く
  - 兄弟テスト（`foundation_tests.rs`・`lib_tests.rs`・`version_info_tests.rs`）を新しい型で直し、鍵つきの送り方とタブの並びを固定する
  - 完了の状態: `areka-reactor` と `areka` の兄弟テストが緑で、x64 と ARM64 の `cargo check` が通り、バージョン情報の窓の中身が変わっていない
  - _Boundary: TextWindowApi, VersionInfo_
  - _Dispatch: standard — 型の形は設計が決めるが、線・土台・呼び手の 3 か所を同時に直す_
  - _Requirements: 9.2, 9.11, 9.19_

- [x] 8.2 文章の窓を鍵ごとに宣言し、取っ手を鍵ごとに控える（reactor のスレッド）
  - `ReactorApp` を `texts: BTreeMap<TextWindowId, Rc<..>>` にし、`view` で全部の鍵を `u32` の鍵で宣言し、`update` で空の記述を断る・`replaces` のときだけ差し替える・`show_window(id.0)` を呼ぶ
  - `TextWindow` の入力を `TextWindowInput { id, text }` にし、タブを `Vec<View>` で数だけ作り、写すボタンは `copy` が在るタブだけに出す。どのタブの中身も Esc の受け手と `is_tab_stop(true)` を持つ `Border` で包む
  - 取っ手の控えを鍵ごとの表にし、`open_hwnd(id)`・`open_hwnds()` を見せる。`menu.rs` の `is_menu_window`・`counts_as_reactor_window`・`thread_popups` を取っ手の並びで判定する形にする
  - 純粋な関数 `selected_after`・`showable` を足し、記録の行に `window` を足す
  - 兄弟テストで、鍵ごとの控え（片方を消しても他方が残る）・`selected_after`・`showable`・2 つの取っ手をメニューの窓に数えないことを固定する
  - 完了の状態: `areka-reactor` のテストが全部緑で、番人のテストが緑、x64 と ARM64 の `cargo check` と `clippy` が通る
  - _Boundary: ReactorAppWindow, TextWindow, MenuTopmostFilter_
  - _Depends: 8.1_
  - _Dispatch: standard, effort high — 形は設計が決めるが、上流の宣言で 2 つの窓を同時に持つのは初めてで、控えの消し方を鍵ごとに守る細かさが要る_
  - _Requirements: 9.2, 9.11, 9.12, 9.14, 9.17, 9.19_

- [x] 8.3 (P) 説明書の名前の候補と文字コードの読み解きを作る（areka-parsers）
  - `package/readme_names.rs` に `README_NAMES`（`readme.txt`・`readme.md`）と `readme_candidates(key)` を置く
  - `charset/readme.rs` に `decode_readme(bytes, charset) -> DecodedReadme` を置く。順は BOM → `readme.charset`（`for_label`・`replacement` と引けない名前は知らない名前）→ UTF-8 として正しければ UTF-8 → Shift_JIS。改行を `\n` にそろえ、記録は残さない
  - 兄弟テストで、BOM（UTF-8・UTF-16LE）・宣言（`Shift_JIS`・`UTF-8`・`EUC-JP`）・宣言なしの UTF-8 と Shift_JIS・知らない名前・`replacement`・代わりの文字・改行のそろえ方・キーの有無の候補を固定する
  - 完了の状態: `areka-parsers` の兄弟テストが緑で、依存の追加が無い
  - _Boundary: ReadmeDecode, ReadmeNames_
  - _Dispatch: mechanical — 関数の形と期待の値を設計が与え、1 つの crate に収まる_
  - _Requirements: 9.5, 9.6, 9.7, 9.9, 9.19_

- [x] 8.4 シェル・バルーンの説明書の決め方とゴーストの在りかを候補の関数へ寄せる
  - `areka-ghost` の `catalog` の `DEFAULT_README` を `readme_candidates` へ寄せ、`ReadmeFile`・`readme_file(top, descript)`・`readme_charset(descript)` を足す（素性の 7 項目は変えない）
  - `areka-session` の `readme.rs` の `DEFAULT_README` を候補の関数へ寄せ、`ReadmeWiring` の在りかを「候補のうち最初に実在するもの」にする（`is_available`・`open_from_world` が同じ決め方を通る）。窓の側の読み口 `existing_path(world, seat)` を足す
  - `body_systems.rs` に `open_readme: fn(&mut World, GhostSeatId, &str)` を足し、`NO_BODY` は `open_from_world`、`drain_readme_requests` の `Readme` の腕はこの口を呼ぶ。本体の `BODY_SYSTEMS` には、この段では `open_from_world` を包む関数を置く（8.6 で窓の道へ替える）
  - 兄弟テストで、`readme_file`（キーあり・txt だけ・md だけ・両方は txt・直下でない名前・無い）・`readme_charset`・md への落とし先・`existing_path`・drain が本体の口を呼ぶこと・`NO_BODY` の道を固定し、既定名を固定している今のテスト（`readme_script_e2e_tests.rs`・`catalog_tests.rs`・`body_systems_tests.rs`）を直す
  - 完了の状態: `areka-ghost`・`areka-session` のテストと `cargo test -p areka --bin areka body_systems` が緑で、`readme.txt` の在るゴーストの振る舞いが今と同じ
  - _Boundary: CatalogReadme, SessionReadme_
  - _Depends: 8.3_
  - _Dispatch: standard — 決め方は設計が決めるが、2 つの crate の既定名の寄せと本体の口の配線が要る_
  - _Requirements: 2.2, 9.4, 9.5, 9.6, 9.16, 9.19_

- [x] 8.5 読み込みのスレッドで説明書を読み、窓の記述を組む（areka）
  - `menu/readme_load.rs` に、純粋な組み立て `describe(title, tabs)`（ゴースト・シェル・バルーンの順・在るものだけ・見出し「ゴースト」「シェル」「バルーン」・写すボタンなし・読めないタブの文）と、ファイルを読む `load(&sources)` を置く
  - `load` はゴーストの在りかを読み `readme.charset` を `ghost/master/descript.txt` から取り、シェルとバルーンは `catalog::readme_file` で決めて読み、`decode_readme` で読み解く。読めない・代わりの文字・知らない名前・読み終わりの記録を設計の表のとおりに残す
  - `spawn(sources, tx)` で名前つきのスレッド `areka-readme-load` を起こし、結果を送って `TickWaker` で起こす。送れないときは `debug!` だけ残す
  - 兄弟テストで `describe` の並び・見出し・在るものだけ・読めないタブの文と、`target\` の下に作った検体での `load`（Shift_JIS・UTF-8・BOM・md だけ・知らない名前・読めないファイル）を固定する
  - 完了の状態: `cargo test -p areka --bin areka readme_load` が緑で、検体の置き場が作業木の `target\` の下だけ
  - _Boundary: ReadmeLoad_
  - _Depends: 8.1, 8.3, 8.4_
  - _Dispatch: standard — 組み立てと記録は設計が決めるが、スレッドと線と検体のテストを組む_
  - _Requirements: 9.3, 9.5, 9.6, 9.7, 9.8, 9.9, 9.10, 9.17, 9.19_

- [x] 8.6 「説明書」と `\![open,readme]` を説明書の窓へつなぐ
  - `menu/readme_window.rs` に `README_WINDOW`・`ReadmeStep`・`decide(state)`・`show_readme(world, seat, tag)`・取り出しの系 `drain_readme_loads` を置く。在りかの集め方は `update/desk.rs` の `here` と同じ読み口を使い、題は「{名前} の説明書」（空ならフォルダ名）
  - 取り出しの系は、届いた記述ごとに土台の状態で `decide` をやり直し、窓・OS・記録だけに振り分ける。スレッドを起こせないときは `error!` を残して OS の道で開く
  - `info_frame` の「説明書」の動作を `show_readme(world, ctx.seat, MENU_TAG)` にし、本体の `BODY_SYSTEMS.open_readme` を `show_readme` に替え、取り出しの系を `register_body_after_input` から登録する
  - 兄弟テストで `decide` の全部の腕（起動中・使える→窓、ランタイムが無い・古い・起動の失敗・途中で終わった・机が無い→OS、止まった→記録だけ）・題（名前あり・空）・取り出しで状態を見直すことを固定し、`info_frame_tests.rs` の「説明書」の動作のテストを直す
  - 完了の状態: `cargo test -p areka --bin areka menu::` と `body_systems` が緑で、土台の机が無いテストの道では今と同じく OS の関連付けへ渡る
  - _Boundary: ReadmeWindow, InfoFrame_
  - _Depends: 8.2, 8.4, 8.5_
  - _Dispatch: standard — 分かれ道の形は設計が決めるが、メニュー・台本・取り出しの系の 3 つの道の配線が要る_
  - _Requirements: 2.1, 9.1, 9.4, 9.12, 9.13, 9.15, 9.16, 9.17, 9.19_

- [x] 8.7 筋書き `readme` と実機の試験 2 本を足す
  - 起こし方の綴り `readme:0,0` を読み、筋書きの種類に足す。筋書きは土台が「使える」になった後に `show_version_info` と `show_readme(最初の席, "trial:readme")` を呼び、1 秒後に `show_readme` をもう 1 回呼ぶ
  - 試験 1: `reactor_text_window_opened` が `window=0` と `window=1` で出て `window=1` の `raised` が出た後、題「{名前} の説明書」の窓へ `WM_CLOSE` を送り、`window=1` の `closed` だけが出て、バージョン情報の窓と areka が残ることを確かめる
  - 試験 2: 根を作業木の `target\` の下に作り、約 1MB の `readme.txt` を置いたゴーストで開き、`readme_window_loaded`（`elapsed_ms`）と `opened`（`open_ms`）を証拠に残し、その間もキャラクターの描画の記録が続くことを確かめる
  - 兄弟テストで綴りの読み方と呼ぶ順を固定する。排他テストの机で `AREKA_REACTOR_REAL_RUN` を立てて走らせる
  - 完了の状態: 2 本が実機で緑で、記録の行の証拠が残り、筋書き `info` の 2 本も緑のまま
  - _Depends: 8.6_
  - _Dispatch: standard — 今の筋書き `info` と実機の試験の型に乗るが、2 つの窓を見分ける手順と大きな検体を組む_
  - _Requirements: 9.10, 9.11, 9.12, 9.14, 9.20_

- [x] 8.8 目で見る確かめと測りの記録を残す（机が要る）
  - メニューの「情報」→「説明書」で開き、2 つの窓を並べて開ける・タブの切り替え・Shift_JIS と UTF-8 の説明書が化けない・md だけのゴーストで字のまま出る・Esc／Alt＋F4 で説明書の窓だけ閉じる・メニューを開いても 2 つの窓が最前面にならない・タスクバーと Alt＋Tab に 2 つとも出る、を確かめる
  - 別のゴーストのメニューから選び直すと中身がそのゴーストの説明書に替わって前へ出ること、台本の `\![open,readme]` でも同じ窓が開くことを確かめる
  - ランタイムが無いふりの起動（`RuntimeCheck::PretendAbsent`）で、「説明書」が関連付けのアプリで開き、案内が出ないことを確かめる
  - バージョン情報の窓の 1 つ目のタブで、Tab キーが本文の包みに止まり、写すボタンが今どおり働くことを確かめる
  - 約 1MB の説明書で開くまでの時間と、スクロールが止まらないかを測る。固まるときは、同じタスクの中で段落ごとの `TextBlock` に分けて縦に並べる形へ直す（大きさで断らない）
  - 完了の状態: 結果を日付つきで `research.md` の測りの記録に書き、外れた項目が無い
  - _Depends: 8.7_
  - _Dispatch: standard — 確かめる項目は設計が挙げるが、実機の画面の操作で測る_
  - _Requirements: 9.2, 9.3, 9.10, 9.11, 9.12, 9.14, 9.15, 9.16, 9.20_

- [x] 8.9 (P) 利用者向けの説明書と網羅台帳を直す
  - `dist/README.txt` の 194 行目の「説明書」の行と 103 行目の「メニューの「説明書」で開いたファイルは…」の文を、設計の「説明書・台帳・steering」の節のとおりに直す。2026-12-24 より前に着地させ、間に合わないときは行を書かずに中身を `user-manual-book` の brief へ渡す
  - `assets.toml` の `readme.charset` の 3 行（ゴースト・シェル・バルーン）を `implemented`・持ち主 `version-info-menu` へ書き換え、シェル・バルーン・ゴーストの `readme` の行と `sakura-script.toml` の `\![open,readme]` の行の文を説明書の窓に合わせて直す
  - 報告は `cargo run -p ukadoc-survey -- report`・`report-summary` で作り直し、`check` を通す（手で直さない）
  - 完了の状態: 道具の `check` が通り、生成した報告に新しい状態が出て、同じウェーブのほかの spec の行に差分が無い
  - _Boundary: Docs_
  - _Depends: 8.6_
  - _Dispatch: mechanical — 直す行と中身を設計が与える_
  - _Requirements: 9.18_

- [x] 8.10 (P) steering と試験の文書を説明書の窓に合わせる
  - `tech.md`: 文章の窓は鍵ごとに 1 つで同時に複数を開けること、筋書きの並びに `readme` と中身の 1 文を足す
  - `structure.md`: `areka-reactor` の文章の窓の文を「記述が渡すタブの並び（写すボタンはタブごとの任意）・鍵ごとに窓は 1 つ」に直し、`menu/` のモジュールの一覧に `readme_window`・`readme_load` を足す
  - `doc/testing.md`: 土台の実機の試験の節に筋書き `readme` の 1 行を足す
  - 完了の状態: 3 つの文書が 8.2 の鍵ごとの窓と 8.7 の筋書きと同じ決まりを書いている
  - _Boundary: Docs_
  - _Depends: 8.7_
  - _Dispatch: mechanical — 足す中身を設計が挙げる_
  - _Requirements: 9.11, 9.20_

## Implementation Notes
- `cargo clippy -p <crate> --all-targets` は `--no-deps` なしだと、前からある `crates/wintf-winmsg-executor/src/bindings.rs` の dead_code（`WM_CREATE`・`WM_DESTROY`）で落ちる。この spec の範囲外で、完了の棚卸で扱う。
- 1.1 の `run_job` の仮の腕は `reactor_text_window_failed`（`step = "unwired"`）を残すだけ。1.4 で置き換える。
- 窓の区画の項目は `pub(super)` で再公開できない（入れ子の非公開の module から E0364・E0446）。`text.rs` の項目は `pub(in crate::reactor_thread)`、`window/mod.rs` は `pub(super) use` で見せ、番人もこの形を許す。`app.rs` は `window::show_log` のように再公開を通して呼ぶ。
- 焦点は WinUI のタブの作法に任せ、`request_focus` は頼まない（3 の裁定）。見出しのクリック後は Tab か本文のクリックでキーのスクロールが効くことを 6.2 で確かめる。
- `cargo test -p areka` は `crates/areka/tests` の実機の試験まで走らせる（机が要る）。タスクの確かめは `cargo test -p areka --bin areka <絞り>` を使う（`--bin areka` 全体は約 20 分）。
- `cargo clippy -p areka --no-deps --all-targets -- -D warnings` は main で前から赤（テストのコードの lint とほかのクレートの束縛）。触ったファイルに出ないことだけを確かめる。
- `info_frame::show_version_info` の一時の `#[allow(dead_code)]`（`shortcut:`）は、最初に呼ぶ 2.3 で消す。
- メニューで選んだ項目の前面の戻しは、`Closed` の中でなく、主スレッドが動作の後に送る `release_foreground` で行う（`Closed` の中で戻すと、その後に開く窓が前面にならない）。`Foundation::open` の使い手（メニューの `settle`・確かめの走りの `TrialRun::tick`）は、`Selected` を受けたら必ず送る。メニューの項目から開く窓を後で足すときは、`run_job` の腕で控えを戻さずに捨ててから開く（`menu::yield_foreground_to_text_window` と同じ形）。
- 範囲外（完了の棚卸で起票）: 実機の試験 `present_cycle_opens_twenty_times_near_the_point_and_stops_cleanly` が 12-18 に 2 回続けて 19/20 で赤。起動直後の 1 回目のメニューは、開くまでに 200 ms より長くかかる。筋書き `cycle` は開くを頼んでから 200 ms 後に閉じる（`CYCLE_CLOSE_AFTER`）ので、`Opened` より先に閉じが着いて `reactor_part_opened` が出ない。2 回目以降の 19 回は正常。この spec の差分は開く道に触れていない（レビューで確認）。tasktray-icon の完了時には緑だった。主スレッドへ「開いた」を知らせる口が無いので、閉じの起点を開いた時点へ移すには reactor の API を足す必要がある
- 説明書の文字コード：`decode_readme(…, Some(""))` は知らない名前として扱われる。descript の `readme.charset,` が空の値のときは、呼び手（8.4・8.5 の `readme_charset`）で「宣言なし」に寄せる。
- メニューの「説明書」で読み込みのスレッドを起こせたときは、選んだ項目の前面の戻しを `settle` で送らず、取り出しの系 `drain_readme_loads` が窓を頼んだ後に 1 回送る（`readme_window::deferred_releases` を `settle` が動作の前後で比べる）。スレッドを起こせなかったときと台本の `\![open,readme]` は預からない。
- 1MB の説明書の実機の試験で、最初の tick の窓（起動・バージョン情報の窓・説明書の頼みが重なる 1 秒）に 0.48 秒の tick が 1 つあった。主スレッドは説明書を読まないので、8.8 で筋書き `info` の最初の tick と比べて記録する。
- 完了時にその場で解決: 説明書の読み込みのスレッドが panic すると、メニューから頼んだ前面の戻しが送られないままになっていた。`readme_load::load_or_empty` で panic を受けて空の記述を送り（土台は空の記述で窓を開かない）、`readme_window_load_panicked` を error で残す。テスト `a_panicking_load_still_sends_an_empty_description_and_logs_it`。
- 完了の棚卸: その場で解決 1（読み込みの panic で前面の戻しが送られない件）・申し送り 1（`reactor-settings-window` の brief へ番号つきの窓と開く口）・起票 1（`reactor-cycle-first-open`＝実機の試験 `present_cycle` の 1 回目の赤。確かめに実機の試験を何度も回す必要があるため）。
