# Implementation Plan

## 進め方の決まり（この spec の中だけ）
- `Cargo.toml` と `Cargo.lock` を直すのは 1.1 だけ。ほかのタスクは依存を足さない。足さないと組めないと分かったら止めて知らせる。
- 5 は設計の「先に確かめる前提」の 4 件を実機で確かめる段。どれかが崩れたら、そこで止めて設計へ戻す（6 以降へ進まない）。
- 実機の走りは排他テストの机を取って行い、生成物・検体・一時のフォルダ（子の `TEMP`／`TMP` を含む）を作業木の `target\` の下にだけ置く。
- 本物の入口（`App::run_application`）を呼ぶのは 5 の実機の確かめの在る机の走りだけ。常時のテストからは呼ばない。

- [x] 1. 土台: crate・依存・WinUI3 の束縛
- [x] 1.1 `areka-reactor` の crate を置き、依存を足す
  - `crates/areka-reactor/` を作り、`publish = false` を理由と同じ行に書く。依存は設計の「Allowed Dependencies」のとおり（`windows-reactor` は `=0.101.0`・根の `[workspace.dependencies]` には足さない）。本体の `Cargo.toml` に `areka-reactor` を 1 行足す
  - `lib.rs` に設計の File Structure Plan の全部のモジュール（`api`・`bridge`・`ledger`・`foundation`・`runtime_check`・`reactor_thread` とその子・`bindings`）を宣言し、中身の無いファイルを置く（後のタスクが `lib.rs` を書き合わない）
  - `cargo tree -d` で `windows-core` が 0.101 の 1 つに解決すること、`areka-shiori-host` と `areka-mcp-bridge` の通常の木に `windows-reactor` が無いことを確かめる
  - `cargo deny check` と `cargo about generate` を通し、`THIRD-PARTY-NOTICES.md` を作り直す。許可の一覧に無いライセンスが出たら、一覧を広げずに止め、ライセンスの名と持ち主のクレートを示して開発者の承認を待つ
  - `cargo check -p areka-reactor` と `cargo check -p areka` が x64 で通り、`Cargo.lock` に足した 6 クレートが入っている
  - _Dispatch: standard — 依存の監査とライセンスの判定を伴う crate の新設_
  - _Requirements: 1.1, 1.2, 1.5, 1.6, 1.7, 1.8, 1.9_

- [x] 1.2 (P) 上流の WinUI の winmd を写し、出どころを記録する
  - 上流 `microsoft/windows-rs` のコミット `ac9f713f12ba61f08ad93636c7b5d602988b8320` の `crates/tools/reactor-metadata/winmd` の 27 ファイルを `crates/tool-bindings/winmd/winui/` へそのまま写す（フォルダに他のファイルを置かない）。`crates/tool-bindings/winmd/.gitattributes` に `*.winmd -text`
  - `crates/tool-bindings/winmd/README.md` に、リポジトリ・コミット・フォルダ・木のハッシュ・元の Windows App SDK の版（2.6.4）・ライセンス（`MIT OR Apache-2.0`）・対応する `windows-reactor` の版・版を上げるときの写し直しの手順を書く
  - `git add` の後の `git ls-tree` で `winui` の木のハッシュが `6e34c79412d7c464dae7e911e87fc1ce68b4bea1` と同じで、合計が 2,511,016 バイト
  - _Boundary: tool-bindings の winmd_
  - _Dispatch: mechanical — 写す物と記録の中身を設計が決めている_
  - _Requirements: 7.4, 7.8, 7.9_

- [x] 1.3 WinUI3 の束縛の指示書を書き、束縛を作る
  - `crates/tool-bindings/src/areka-reactor.txt` を設計の形（`--in` に winmd の置き場と `default`・出力先 `crates/areka-reactor/src/bindings.rs`・`--dead-code`・`--filter`）で書く。WinUI の名前は名前空間つき、Win32 の名前は短い名。`--full`・`--sys`・`--modules`・`--compose`・`--implement` は書かない
  - 名前は設計の部品（`runtime_check`・`notify_icon`・`XamlHost`・`MenuPart`・`ReactorApp`・`Foundation`）が使うものを並べる。使わなかった名前は 3.7 で絞る
  - `crates/tool-bindings/src/main.rs` の `INSTRUCTIONS` に `"areka-reactor"` を足す
  - `cargo run -p tool-bindings -- areka-reactor` で束縛が出来、段 `bindings drift check` が緑。`cargo check -p areka-reactor` が x64 と `--target aarch64-pc-windows-msvc` の両方で通る
  - _Depends: 1.1, 1.2_
  - _Dispatch: standard — 2 つのメタデータをまたぐ名前の表を組む_
  - _Requirements: 6.5, 7.1, 7.2, 7.3, 7.5, 7.7_

- [x] 2. 純粋な部品と準備の確かめ
- [x] 2.1 公開の型と線を渡る型を置く
  - `api.rs` に設計の公開の型（土台の状態・使えない理由・起こせなかった理由・ランタイムの版と要る版・画面の座標・項目の id・記述・結果・起こすときの指定）を、`bridge.rs` に線を渡る型（番号・仕事・知らせ・部品の終わり・終わりの理由）を置き、`lib.rs` から公開の型を出し直す
  - どの型も `Send + 'static` の所有の値で、束縛の型も `windows-reactor` の型も含まない。記述は項目の id と名だけ（メニューの記述の語彙を足さない）
  - 型が `Send` であることを確かめる試験が緑で、`cargo doc -p areka-reactor` の公開の項目に束縛の型が出ない
  - _Dispatch: mechanical — 型の形を設計がそのまま決めている_
  - _Requirements: 2.5, 4.12, 6.1, 6.2, 6.4, 6.7, 6.8, 8.6_

- [x] 2.2 (P) 橋の帳簿を作り、状態の表を試験で固定する
  - 帳簿は状態と、まだ結果を返していない受け口の表を持ち、求め・知らせ・時刻から「送る仕事」と「置く結果」を決める。スレッド・線・時計・束縛に触れず、記録も出さない
  - 設計の State Management の表の全部の行を試験にする: 「起動中」の預かりと `Ready`・準備の失敗で預かった全部に同じ理由・同じ番号の知らせの 2 回目を捨てる・起動の上限の前後・「使える」の後の終わりで全部に「失敗」・止めた後の知らせを捨てる・「使えない」「止まった」のときの開くはその場で答える
  - `cargo test -p areka-reactor ledger` が緑で、表の各行に対応する試験がある
  - _Boundary: Ledger_
  - _Depends: 2.1_
  - _Dispatch: standard — 設計の表どおりの状態機械と試験_
  - _Requirements: 2.3, 2.4, 2.5, 3.3, 3.7, 4.4, 4.8, 4.9, 4.10, 11.1_

- [x] 2.3 (P) Windows App Runtime の在否の確かめを作る
  - 門は上流と同じ 2 つの呼び出し（同じ引数・今のプロセスの CPU の種別）。「解決できない」の答えのときだけ族の正式名を並べ、純粋な読み分けで「無い／版が足りない」を見分ける。門が通ったら正式名から見つけた版を読む。それ以外の失敗は「確かめの失敗」
  - 族の名と要る版は上流の非公開の定数と同じ値を自分の定数で持つ。差し替えの指定のときは OS を呼ばずに「無い」を答える
  - 試験: 正式名の読み（版・CPU の種別・崩れた名）／読み分け（族が空・別の CPU の種別だけ・古い版だけ〔最大の版〕・要る版以上が在る）／差し替えは OS を呼ばない
  - 束縛の指示書と `bindings.rs` は触らない。足りない名前が在れば止めて知らせる（1.3 の指示書へ直列に足してから続ける）
  - `cargo test -p areka-reactor runtime_check` が緑で、どの道もメッセージボックスを出す呼び出しを含まない
  - _Boundary: runtime_check_
  - _Depends: 1.3, 2.1_
  - _Dispatch: standard — OS の呼び出しと純粋な読み分けを設計の形で組む_
  - _Requirements: 8.1, 8.2, 8.3, 8.4, 8.8, 11.1, 11.7_

- [x] 2.4 (P) 通知領域のアイコンの準備を作る
  - 通知領域の在りか（`Shell_TrayWnd`）を確かめ、在れば自分の見えない窓を持ち主にした見えない状態の登録を試してすぐ取り消す。断られたら間を置いて試し直し、あきらめの合図（起動の上限・止める旗）でやめて「通知領域が無い」を返す
  - 絵のバイトを同じフォルダの一時の名で書いてから改名し、上流と同じ読み方で読めることを確かめて手放す。書けない・読めないときは「絵を用意できない」と `error!`。後始末の口は一時ファイルを消し、消せなくても記録だけ
  - 試験（置き場は `target\` の下）: 書き出しの先が作れない道・中身の違う古いファイルが置き換わる・登録の試しの進め方（偽の登録の口で、断られ続けて上限でやめる・何回目かで通る・止める旗でやめる）
  - 束縛の指示書と `bindings.rs` は触らない。足りない名前が在れば止めて知らせる（1.3 の指示書へ直列に足してから続ける）
  - `cargo test -p areka-reactor notify_icon` が緑
  - _Boundary: notify_icon_
  - _Depends: 1.3, 2.1_
  - _Dispatch: standard — 試し直しの進め方と OS の呼び出しを組む_
  - _Requirements: 2.13, 2.14, 8.10, 11.1_

- [x] 3. reactor のスレッドと主スレッドの取っ手
- [x] 3.1 主スレッドの側の取っ手 `Foundation` を作り、偽のスレッドの本体で回す
  - 起こす・状態を返す・開く・閉じる・汲む・止める・結果の受け口の口を設計の署名で置く。スレッドは `spawn_actor("reactor", …)` で起こし、本番の起こしはプロセスで 1 回だけ（2 回目は「起こせなかった（2 回目）」と `error!`）
  - 「使える」の後の送りは控えた起こしの口で reactor のスレッドを起こす。起動の上限で帳簿が「使えない」と答えたら、止める旗を立てて止める仕事を送る。受け口を落とした結果は捨てて `info!` を 1 件
  - スレッドの本体を包む守りが、どの出口（巻き戻りを含む）でも終わりの知らせをちょうど 1 回送って配送の知らせを呼ぶ。止めるは知らせの線を残りの上限で待ち、終わったスレッドだけを `join` し、上限を越えたら手放す
  - 試験は crate の中の口（偽の本体を渡す起こし）で WinUI3 を使わずに回す: 送った順に仕事が届く・受け口を落とした結果の捨てと記録・本体が知らせずに巻き戻る・本体が止める旗を見ない（上限で打ち切りが返り、上限の 2 倍までに戻る）・終わったスレッドへの止めるは「止める相手が無い」・止めるの 2 回目は待たない・本番の起こしの 2 回目を断る（本番の起こしを呼ぶ試験は在否の差し替え「無い」を渡し、本物の入口に届かない。偽の本体の起こしは本番の 1 回の守りを使わず、試験どうしが競らない）
  - `cargo test -p areka-reactor foundation` が緑
  - _Depends: 2.2_
  - _Dispatch: standard, effort high — 設計が形を決めた停止の待ち・巻き戻りの守り・起こしの口を組む_
  - _Requirements: 2.1, 2.2, 2.6, 2.7, 3.4, 3.5, 3.6, 4.1, 4.2, 4.3, 4.4, 4.5, 4.11, 11.1_

- [x] 3.2 XAML の土台の窓を作る
  - 2×2 px の見えない窓（設計の旗の組・持ち主も親も無し）の上に XAML の源と根と基準の要素を置き、基準の要素が読み込まれたら「仕事を受けられる」として `Ready` を送る
  - 部品を開くたびに窓を前面を取らない動かし方で座標へ動かすだけで、作り直さない。前面を取る呼び出しを使わない。落とす順は XAML の源 → 窓
  - `cargo check -p areka-reactor` が x64 と arm64 で通る（実機の働きは 5 で確かめる。`Ready` の送り先は 3.5 がつなぐ）
  - _Dispatch: standard, effort high — WinUI3 の土台の窓を束縛の上に組む_
  - _Requirements: 2.8, 5.1, 5.2, 5.3, 5.8_

- [x] 3.3 メニューの形の部品を作る
  - 記述から項目ごとのメニューを組み、基準の要素に出す。押された項目の id を控え、閉じたときに 1 回だけ「選ばれた id」か「何も選ばれなかった」を決める。閉じる仕事は隠すだけで、結果は同じ閉じる道を通る
  - 開いている部品が在るときに次の開く仕事が来たら、先の部品を「何も選ばれなかった」で確定して閉じてから開く。呼び出しの失敗と項目 0 個は「失敗」と `error!`（状態は変えない）
  - 記録 `reactor_part_opened`（指定の座標・出た矩形・開くまでの時間・前面の窓が同じか）と `reactor_part_closed`（結果・閉じた後の前面の窓が同じか）を `debug!` で出す
  - `cargo check -p areka-reactor` が x64 と arm64 で通る（実機の働きは 5 で確かめる）
  - _Dispatch: standard, effort high — 結果をちょうど 1 回決める部品の組み立て_
  - _Requirements: 4.10, 5.3, 5.4, 5.5, 5.6, 5.7, 6.2_

- [x] 3.4 `windows-reactor` の入口を実装する
  - `windows_reactor` を綴る唯一のファイルに、上流の `Application` の実装を置く。作るときに起こしの口を控えへ置き、送り手をスレッド固有の置き場へ置き、土台の窓を作る仕事を予約する（作るときの中では作らない）
  - メッセージは「終了」だけで、受けたら入口を戻す。宣言はいつも同じ通知領域のアイコン 1 つ（鍵・絵の道・固定の文言「areka」）で、クリックの受け口もメニューも付けない。窓は宣言しない
  - 公開の項目は `pub(super)` だけで、`cargo check -p areka-reactor` が通る
  - _Dispatch: standard — 上流の公開の口に合わせた実装_
  - _Requirements: 2.10, 2.11, 2.12_

- [x] 3.5 reactor のスレッドの本体を作る
  - 並び: 在否の確かめ → 通知領域と絵の準備 → 上流の入口 → 持ち物（絵の一時ファイルを含む）を落とす → 終わりの知らせ。準備が通らなければ入口を呼ばない。止める旗を在否の確かめの前・後・準備の後の 3 か所で見る
  - 仕事は土台の窓が出来た後に線の順に取り出して実行し、止める旗が立っていれば残りを実行せずに停止へ進む。知らせを送るたびに配送の知らせを呼び、主スレッドの答えを待たない
  - WinUI3 の物と送り手はスレッド固有の置き場に持ち、線へ載せない。起こしの受け手の閉包は何も抱えない
  - 記録 `reactor_runtime_check`・`reactor_notify_icon_unavailable`・`reactor_ready`（起動の時間と内訳）・`reactor_start_failed`・`reactor_ended_unexpectedly`・`reactor_job_failed` を設計の重さで出す
  - 本番の `Foundation::start` をこの本体へつなぐ。crate の試験のどれも本物の入口に届かないこと（本番の起こしを呼ぶ試験は在否の差し替え「無い」を渡す）を grep と試験の記録で示し、`cargo test -p areka-reactor` が緑のまま通知領域にアイコンが出ない
  - _Depends: 2.3, 2.4_
  - _Dispatch: standard, effort high — 準備と入口の並びと止める旗の見方を設計の形で組む_
  - _Requirements: 2.2, 2.3, 2.4, 3.3, 3.7, 4.1, 4.3, 4.6, 4.7, 8.2, 8.4_

- [x] 3.6 境界を字面で固定する常設の検査を置く
  - 設計の 4 つの検査（`windows_reactor` の綴りの在りか・依存の在りか・WinUI の winmd を入力に取る指示書の在りか・上流の定数）を試験にする。上流の定数は `cargo metadata` で引いたソースを読み、通信しない（見つからなければ赤）
  - わざと崩した入力（綴りを別のファイルに置く・`=` の無い版・余計な依存）で各検査が赤になることを試験の中で見せる
  - `cargo test -p areka-reactor lib_tests` が今の作業木で緑
  - _Dispatch: standard — 字面の検査を設計の表どおりに組む_
  - _Requirements: 1.2, 1.7, 6.3, 6.4, 6.6, 10.3_

- [x] 3.7 束縛の指示書を使う名前だけに絞る
  - `dead_code` の警告に出た名前を指示書から外して作り直す
  - `cargo check -p areka-reactor` の使っていない名前の警告が 0、段 `bindings drift check` と `tools/bindings-api-guard.ps1 -Package areka-reactor` が緑、arm64 の `cargo check` が通る
  - _Dispatch: mechanical — 警告の名前を外して作り直すだけ_
  - _Requirements: 6.5, 7.2, 7.3, 7.5, 7.7_

- [x] 4. 本体のつなぎと最小の消費者
- [x] 4.1 確かめの走りの環境変数を読む
  - `crates/areka/src/reactor/` を置き（子の宣言を含む）、`main.rs` に `mod reactor;` を足す（宣言だけで、何も起こさない）。`AREKA_REACTOR_RUNTIME`（`absent`）と `AREKA_REACTOR_TRIAL`（`<筋書き>:<x>,<y>`・筋書きは `cycle`・`block`・`pick`）を環境に触れない純粋な関数で読む。未設定・空は指定なし、読めない値は `warn!` 1 件で指定なし、効いた値は `info!` 1 件
  - `cargo test -p areka reactor::env` が緑（未設定・空・読めない値・3 つの筋書き）
  - _Dispatch: mechanical — 既存の環境変数の読みの作法に倣う_
  - _Requirements: 9.3, 11.7_

- [x] 4.2 主スレッドの窓口を作る
  - World の `NonSend` の資源として `Foundation` を持つ窓口を置き、起こす口（絵は `tray.ico` のバイト・書き出す先は OS の一時フォルダの下の `areka\notify-icon-<プロセスの番号>.ico`・文言 `areka`・在否の指定は環境変数の読み）・汲む系・止める口を作る
  - 汲む系は系の組 `ReactorPumped` に入れ、「起動中」のあいだ起動の上限までの残りで `TickWaker::wake_after` を預け直す
  - 止める口は答えごとに記録する（止まった＝`info!`・打ち切り＝`error!`・止める相手が無い＝`debug!`）。終了コードにも起動中の印にも触れない。使えないことは記録だけに残す
  - `cargo test -p areka reactor::desk` が緑（資源が無いときの止めるは何もしない・答えごとの記録の重さ）
  - _Depends: 3.1_
  - _Dispatch: standard — 主スレッドの刻みと起床の預けへつなぐ_
  - _Requirements: 2.1, 2.6, 2.11, 3.1, 4.2, 4.3, 8.7_

- [x] 4.3 最小の消費者を作る
  - 筋書きの進め方を純粋な状態機械にし（入力: 土台の状態・受けた結果・時刻／出力: 開く・閉じる・主スレッドを塞ぐ・次に起きる時刻）、系がそれを実行する。系は `ReactorPumped` の後に並び、待ちは `TickWaker::wake_after` で預ける
  - 筋書きは設計の 3 つ（`cycle` 20 回・`block` の塞ぎの順・`pick` 30 秒で閉じる）。記述は項目 1 つ（固定の id と名）。受けた結果は `reactor_trial_outcome` で 1 件ずつ残し、「使えない」「止まった」で終える。塞ぎの前後に始まりと終わりの記録
  - 環境変数が無ければ資源も系も足さない口にする（足すのは 4.5 の配線）
  - `cargo test -p areka reactor::trial` が緑（`cycle` が 20 回で終わる・「使えない」で 1 回で終わる・`block` の塞ぎの順）
  - _Dispatch: standard — 筋書きの状態機械と系を組む_
  - _Requirements: 9.1, 9.2, 9.3, 9.4, 9.5, 9.6_

- [x] 4.4 子として起こす areka を既定で「使えない」の土台で走らせる
  - `real-run-kit` の子の起こし方が、子の既定の環境に `AREKA_REACTOR_RUNTIME=absent` と、回の置き場（`target\` の下）へ向けた `TEMP`／`TMP` を足す。既定を外す口を 1 つ持つ
  - `real-run-kit` を通さずに `areka.exe` を子として起こしている試験（`smoke_boot_loop_exit.rs`・`embedded_icon_test.rs` ほか）に同じ値を渡すか、`real-run-kit` を通す形へ直す
  - `cargo test -p real-run-kit` が緑で、`areka.exe` を子として起こす試験の全部が既定を受けることを grep で示せる
  - _Dispatch: standard — 子の起こし方の既定を全部の呼び手へ揃える_
  - _Requirements: 11.2, 11.4, 11.9_

- [x] 4.5 起動の道へ配線する
  - `main.rs` の `app.run()` の直前（最初のゴーストと追加の席の起動の後）で窓口の起こす口を呼ぶ。窓を作らない走り（`--offline-dump`・`--help`）では呼ばない
  - `BODY_SYSTEMS` の入力の後の登録から汲む系と最小の消費者の系を足す
  - `thread_roles_tests.rs` に `reactor` が `actor:reactor` になる試験を 1 件足す
  - `cargo test -p areka` が緑で、`AREKA_REACTOR_RUNTIME=absent` の子の走りで `reactor_runtime_check` が「無い」と出て終了コード 0
  - _Depends: 4.2, 4.3, 4.4_
  - _Dispatch: standard — 本体の起動の並びへ差し込む統合_
  - _Requirements: 2.1, 2.2, 2.7, 2.9, 8.5, 9.2, 9.7_

- [x] 4.6 終了の 2 本の道へ止める位置を置く
  - `areka-session` の `BodySystems` に `stop_reactor` を足し（何もしない既定を含む）、`session_end` の背景の書き込みの待ちの直後に同じ予算で 1 回呼ぶ。本体の `BODY_SYSTEMS` は窓口の止める口を据える
  - `fn main` の後始末の閉包で、背景の書き込みの待ちの直後・告知の前に、閉包の前に取り出した窓口に対して止める（上限 3 秒）。止める答えを終了コードの判定に混ぜない。OS のセッションの終了の道で先に止めてあれば何もしない
  - `main.rs` と `session_end.rs` の頭書きの終了の並びに、止める位置と上限を書く
  - 試験: `stop_reactor` が背景の書き込みの待ちの後に同じ予算で 1 回呼ばれ、予算を使い切った後でも呼ばれて後始末の全体が上限を越えない（偽の `BodySystems`）／止める答えが終了コードを変えない
  - `cargo test -p areka-session` と `cargo test -p areka` が緑
  - _Depends: 4.2_
  - _Dispatch: standard — 2 本の終了の道と予算の分け合いへ差し込む統合_
  - _Requirements: 3.1, 3.2, 3.4, 3.5, 3.6, 3.8_

- [x] 5. 実機で前提を確かめる
- [x] 5.1 実機の確かめの試験を書く
  - `crates/areka/tests/reactor_real_run.rs` を置き、`AREKA_REACTOR_REAL_RUN` が無ければ飛ばす。子は `real-run-kit` で立て、有界の自動終了で終える。在る机の走りだけが既定の「使えない」を外す
  - 走りは設計の 4 つ: 在る机の `cycle`（在否・`Ready`・通知領域の受け口の窓が 1 つ・開くが 20 件で出た矩形が座標の近く・前面の窓が同じ・結果 20 件・上限の内に止まる・止めた後に受け口の窓が 0・終了コード 0）／`pick`（出た矩形の中を SendInput で押し、選ばれた id と前面の窓が同じ）／`block`（開く・閉じるが塞ぎの記録のあいだ・結果が塞ぎの後）／無い道（`absent`＋`cycle`: 在否が「無い」・`Ready` 無し・ダイアログの窓も受け口の窓も無い・「使えない」と理由が 1 件・終了コード 0）
  - 入口を開けないときは全部が飛ばされ、`cargo test -p areka --test reactor_real_run` が緑
  - _Dispatch: standard, effort high — 実機の記録と窓の列挙を読む試験を組む_
  - _Requirements: 11.3, 11.4, 11.5, 11.6, 11.7_

- [x] 5.2 先に確かめる前提を実機で確かめて記録する
  - 排他テストの机を取り、入口を開けて 5.1 の 4 つの走りを回す。設計の「先に確かめる前提」の 4 件（前面を取らない窓の上でクリックが届く・門と上流が依存の追加を 1 回ずつ呼んでよい・`tray.ico` が読める・今のマニフェストで XAML の源が動く）と、見えない状態の登録で通知領域に何も見えないことの答えを `.kiro/specs/completed/reactor-foundation/measurements.md` に記録の抜粋つきで書く
  - どれかが崩れたら、そこで止めて設計へ戻す答え（崩れた前提・記録・設計の「戻る先」）を返す（直しに進まない）
  - 4 件と見えない登録の答えが全部「通った」で記録され、4 つの走りが緑
  - _Depends: 4.5, 4.6, 5.1_
  - _Dispatch: standard — 実機の走りを回して前提の答えを読む_
  - _Requirements: 2.3, 2.8, 2.10, 2.12, 2.14, 3.3, 4.7, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 8.3, 11.5, 11.6, 11.7_

- [x] 6. 文書と測り
- [x] 6.1 (P) steering の文書を直す
  - `tech.md`: `windows-reactor` の項（版の固定・用途・版を上げるときの確かめ＝上流に頼る所の一覧と実機の確かめ）・足したクレートの名と版と用途・`windows-future`／`windows-collections` の文の直し・「Windows の API の束縛」の `areka-reactor` の例外（winmd の入力と名前空間つきの書き方・理由）・束縛を作る `windows-bindgen` の版の関係・対応する OS（Windows 11 以降）・環境変数 2 つ
  - `structure.md`: `areka-reactor` の節（置き場・目的・依存・使う側・境界・終了の位置と上限）・本体の `reactor/`・`tool-bindings` の `winmd/`
  - 2 つの文書に上の項が全部在る
  - _Boundary: steering_
  - _Depends: 5.2_
  - _Dispatch: mechanical — 文の中身を設計が決めている_
  - _Requirements: 1.3, 1.4, 1.10, 3.8, 7.5, 7.6, 8.12_

- [x] 6.2 (P) 利用者向けの説明書とテストの手引きを直す
  - `README.md` と `dist/README.txt` の対応する OS を Windows 11 以降にし、Windows App Runtime（要る版以上）が入っていれば通知領域に areka のアイコンが出ること、入っていなくても今の機能が動くことを書く。確かめの走りの環境変数は載せない
  - `doc/testing.md` に実機の確かめ（`AREKA_REACTOR_REAL_RUN`・排他テストの机・`target\` の下）の回し方を書く
  - 3 つの文書に上の文が在り、`dist/README.txt` の文字コードと改行が今のまま
  - _Boundary: 説明書_
  - _Depends: 5.2_
  - _Dispatch: mechanical — 書く中身を要件と設計が決めている_
  - _Requirements: 8.12, 8.13_

- [x] 6.3 重さを測り、手順と数値を残す
  - この spec の前（`main` との分岐点のコミット）を `target\` の下の一時の作業木で `tools/package.ps1` に通し、areka.exe と配布 zip の大きさと zip のファイルの一覧を `measurements.md` に控える
  - 排他テストの机で、設計の Performance の表の 6 つ（起動の時間・最初の起動の台詞までの差・待機の常駐のメモリの差・待機の reactor のスレッドの CPU 時間・部品が開くまでの時間〔1 回目と 2 回目以降〕・areka.exe と配布 zip の大きさの差）を土台あり／なし（`absent`）で測る
  - `tools/package.ps1 -Arch arm64` が通ることを確かめる
  - `measurements.md` に手順（机・ビルドの種別・回数・値の読み方）と数値を書き、arm64 の実機の動きと Windows App Runtime の入っていない機械での走りを確かめていないことを明記する
  - _Depends: 5.2_
  - _Dispatch: standard — 実機の測りを回して記録を読む_
  - _Requirements: 10.1, 10.2, 11.8_

- [x] 6.4 (P) 上流との付き合いを記録する
  - `.kiro/specs/completed/reactor-foundation/upstream.md` に、設計の「上流に頼る所の一覧」の項ごとの確かめの結果（落ちる確かめの名と、5.2 で通ったか）・XAML の土台を自前で立てる形とフォークの形の足す行と持ち続ける手間の見積もり・上流の issue（座標を指定して出す公開の口）に書ける事実と、通知領域の登録と出し直しの `unwrap` の 2 か所を書く。上流へは書き込まない
  - 一覧の全部の項に確かめの名と結果が在る
  - _Boundary: spec の記録_
  - _Depends: 5.2_
  - _Dispatch: standard — 上流のソースを読んで見積もりと事実をまとめる_
  - _Requirements: 10.3, 10.4, 10.5_

- [x] 7. 全体テストで締める
  - `tools/test-all.ps1 -License` を回し、全部の段（新しい crate・`bindings drift check`・`bindings api guard`・ライセンス）が緑。Windows App Runtime の在る机でも、全体テストの間に WinUI3 の窓・部品・通知領域のアイコンが出ない（子は既定で「使えない」）
  - `tools/package.ps1` の配布 zip のファイルの一覧が 6.3 で `measurements.md` に控えたこの spec の前の一覧と同じ（winmd もランタイムも入らない）で、`crates/areka/src/menu/` に変更が無い
  - _Depends: 6.1, 6.2, 6.3, 6.4_
  - _Dispatch: standard — 全体の確かめを回して赤を読む_
  - _Requirements: 1.8, 8.5, 8.9, 8.10, 8.11, 9.7, 11.2, 11.9_

## Implementation Notes
- clippy は `--no-deps` を付けて回す（付けないと既存の `wintf-winmsg-executor` の未使用の定数で `-D warnings` が落ちる）。子の試験のファイル（`*_tests.rs`）の宣言は、試験を持つタスクが親のモジュールに 1 行足す。
- 3.7 で束縛の名前を絞るまで areka-reactor の clippy は `-A dead_code` を付けて見る（未使用の束縛の警告が出るため。全体テストに clippy の段は無い）。
- `reactor_notify_icon_unavailable`（`error!`）と通知領域の拒否の `error!` は `notify_icon` の中で 1 回出している。3.5 の本体は準備の失敗（`NotifyIconUnavailable`／`NotificationAreaMissing`）について同じ記録を出し直さない。
- 本番の `Foundation::start` はプロセスで 1 回の静的な旗を持つ。crate の試験で本番の起こしを呼ぶのは 1 件だけに保つ（2 件目は旗を取り合って揺れる）。ほかは `start_with` に本体を渡す。
- 3.1 が置いた継ぎ目: 本番の `start` は `reactor_thread::run(config, link) -> EndCause` を呼ぶ。本体は `Ended` を自分で送らない（包む守りが送る）。`reactor_ended_unexpectedly`（巻き戻り）と起動の上限の `reactor_start_failed` は Foundation の側が出す。
- 3.2 の `XamlHost::create(on_ready: fn())`: `Ready` を送る口は何も抱えない `fn()` で、3.5 がスレッド固有の置き場から送り手と起動の時刻を引いて `Event::Ready { startup }` を送る。`anchor()`／`hwnd()` は 3.3 が使う。
- 3.3 の `MenuPart::new(report: fn(Ticket, PartEnd))`: 3.5 はスレッド固有の置き場の `EventSender` で `Event::PartOutcome` を送る `fn` を渡す。`MenuPart` は `XamlHost` より先に落とす。部品の仕事の失敗の `reactor_job_failed`（`error!`）は menu.rs が 1 回出すので、3.5 は `PartEnd::Failed` について出し直さない。
- 3.4 の `app.rs`: `Entry { icon_path, tooltip, waker, build_host: fn(), on_wake: fn() }`・`run(entry) -> windows_core::Result<()>`・`request_exit()`（すべて `pub(super)`）。文言は設定の `NotifyIconSource.tooltip` から取る（呼び手が `areka` を渡す）。`create` の失敗で app.rs が `error!` を出したうえで `run` が同じ Err を返すので、3.5 が入口の Err で `reactor_start_failed` を出すときは app.rs の行を外して 1 本に寄せる。
- 3.5: 本体は `drive(Ports, …)`（偽の口で試験）。予期しない終わり（入口が自分から戻った）では `XamlHost` を落とすのが入口の戻った後になる（実機の 5 で見る）。起動の上限の `reactor_start_failed` の後に入口が Err で戻ると `reactor_start_failed` がもう 1 件出うる（5.1 の記録の数え方で念頭に置く）。
- 3.7: 3.6 までの実装で束縛の名前は全部使われており、指示書を絞る名前は無かった（`cargo check -p areka-reactor` の未使用の警告 0）。以後 areka-reactor の clippy は `-A dead_code` なしで見る。
- `cargo clippy -p areka -- -D warnings` はこの spec の前から赤（各 crate の `bindings.rs` と既存の試験）。areka の確かめは `crates/areka/src/reactor/` を指す警告が無いことで見る。
- 4.2 の `reactor::desk`: `install(world, runtime_check)`・`register(world)`・`stop(world, WaitBudget)`（`BodySystems::stop_reactor` の型）・`ReactorDesk::stop(budget)`・`foundation()`。4.5 は `reactor::env::read()` を 1 回だけ呼び、`runtime_check` を `install` へ、`trial` を最小の消費者へ渡す（`RuntimeCheck::Os` を決め打ちしない）。4.6 の `fn main` の後始末は `world.remove_non_send_resource::<ReactorDesk>()` で取り出して止める。
- 4.3 の `reactor::trial`: `install(world, trial: Option<TrialSpec>)` は筋書きが無ければ何も足さない。記録は `reactor_trial_outcome`（`info!`・`outcome`）・`reactor_trial_block_begin`／`_end`。全部の筋書きが「起動中」を待ってから開く。
- 4.4: 子の既定（`AREKA_REACTOR_RUNTIME=absent`・`<回>\temp` の `TEMP`／`TMP`）は `real-run-kit` の `child_command` が積む。外す口は `RealRun::real_reactor_runtime()` だけ（受け継いだ値も外す）。`tools/package.ps1 -Check` と `tools/perf` の計測は試験でない道として既定を渡さない。
- 4.6: 終了の 2 本の道は `ReactorDesk::stop`（戻りは `()`）で止める。OS のセッションの終了で先に止めてあれば `fn main` の 2 回目は `NothingToStop` で待たず `debug!(reactor_stop)` を 1 行出す（5.1 の記録の数え方で念頭に置く）。bevy の取り出しは `remove_non_send`。`areka-session` の `ghost_quit_switch_tests::stop_with_handoff_under_reservation_switches_without_exit` は単独で回すと HEAD でも決まって赤（試験の順に左右される既存の作り・この spec と無関係）。
- 5.1: 実機の確かめは `crates/areka/tests/reactor_real_run.rs`（門 `AREKA_REACTOR_REAL_RUN`）。点は主モニタの作業域の 3 分の 1・「近く」は矩形を 64 px 広げて点を含み、かつ矩形の幅と高さが作業域の半分以下。安全の終了 60 秒・待ちの上限 120 秒で 1 本およそ 1 分。止めは `waited_ms` つきの `reactor_stop` だけを数える。受け口の窓は題 `windows-notifyicon` で見る（クラス名でない）。
- 5.2: 実機の前提は 4 件と見えない登録の答えが全部「通った」（measurements.md）。走りの中で見つけた 2 件: 土台の窓が外からの `WM_CLOSE`（`taskkill` の /F なし）で島ごと壊れていた → 自前の窓手続きで `WM_CLOSE` を捨てる（`0ff11124a`）／見えない登録の確かめは `Shell_NotifyIconGetRect` が見えない登録に `S_FALSE` と 0 の矩形を返す（`is_err()` では判じられない・`S_OK` かつ空でない矩形を「場所が在る」とする）。`pick` は前面の窓の在る画面でしか回せない（無い時刻は子を立てる前に落ちる）。上流の通知領域の受け口の窓も外からの `WM_CLOSE` で壊れうる（ソースの読みだけ・upstream.md）。
- 6.3: 測りの道具は measurements.md の付録 A（`target\` の下に写して回す）。`perf(process)` はメモリを出さないので待機のメモリは OS の WorkingSet64／PrivateMemorySize64 で読む。土台ありの待機のメモリは WS 約 +63 MB・private 約 +40 MB（伸びはしない）。配布 zip の名の一覧は spec の前（6281e3bc1）と同じ。
- 7: 全体テストの初回は log-capture-kit の見張り（一時フォルダの入口・生成した束縛の数）で赤。製品の一時の置き場は temp_path_guard_test の例外表へ ProcessUnique で載せる（temp-path-kit は dev 専用）。束縛を足したら workspace_scan の GENERATED_BINDINGS_COUNT も足す。dump_balloon_gpu_tests の矢印の試験は負荷の下で 1 回だけ赤（この spec の外・走り直しで緑）。
