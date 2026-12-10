# Requirements Document

## Project Description (Input)
areka の利用者は、キャラクターを右クリックして出るメニューから、ゴースト・シェル・バルーンの切り替え、位置の初期化、更新、インストール、置き場、説明書、終了などを選ぶ。このメニューは今、Win32 の標準のメニュー（`TrackPopupMenuEx`）で出している。メニュー・ツールチップ・入力欄は WinUI3 で描ける部品なので、`windows-reactor`（WinUI3）の描画で作り直すと決まっている（生きている決まり 6）。土台の `reactor-foundation` は着地し、`areka-reactor` には項目だけの平らなメニューを WinUI3 の `MenuFlyout` で開いて選ばれた id を返す部品がもう在るが、右クリックメニューはまだ Win32 のままで、メニューを待つ spec（`menu-thumbnail-preview`・`popup-menu-shell-look`・`reactor-settings-window`・`tasktray-icon`）が動けない。

この spec は、右クリックメニューを `areka-reactor` を通して WinUI3 の標準のメニューで出す。並べるもの（`menu/plan.rs`）と押した後の動き（`menu/*_frame.rs`）は変えず、メニューの記述の語彙（サブメニュー・区切り線・チェック・使えない印・アクセスキー）を `areka-reactor` に足し、表示の関数の差し替え口に差す。結果は閉じるまで戻らない今の形から、結果を待つ形へ変わる。

## Introduction
この spec が着地して利用者に見える変化は、Windows App Runtime の在る機械で、キャラクターを右クリックして出るメニューが WinUI3 の標準のメニュー（丸い角・影・Windows の色の設定に従う見た目）になることである。並ぶ項目・その順・項目名・押した後の動きは今と同じ。Windows App Runtime の無い機械では、今の Win32 のメニューがそのまま出る（下の「仮定」）。

この文書で使う語:
- **右クリックメニュー**: キャラクターの窓を右クリックして離したときに出る、areka のメニュー。タスクトレイのメニューは含まない。
- **計画**: 今の `menu/plan.rs` が作る、表示する構造（項目・サブメニュー・区切り線・チェック・使えない印・1 回の表示で一意な id・アクセスキー）。
- **記述**: 計画から写して `areka-reactor` へ渡す、描くものの中身。
- **WinUI3 のメニュー**: `areka-reactor` が WinUI3 の標準のメニューで出す右クリックメニュー。
- **Win32 のメニュー**: 今の `menu/win32.rs` が出す右クリックメニュー。
- **土台**・**土台の状態**（起動中・使える・使えない・止まった）・**結果**（選ばれた項目の id・何も選ばれなかった・失敗・使えない〔理由つき〕・止まった）: 完了 `reactor-foundation` の要件の語のまま。
- **表示中の印**: 右クリックを離してからメニューの結果を受けて押した後の動きを終えるまで立つ、メニューを 1 つに限るための印（今の `InFlightGuard`）。
- **排他テストの机**: 画面の操作と窓を出す確かめのために取る机（`doc/impl-watch.md`）。

## Boundary Context
- **In scope**:
  - 右クリックメニューを WinUI3 のメニューで出すこと（項目・サブメニュー・区切り線・チェック・使えない項目・アクセスキー）。
  - メニューの記述の語彙を `areka-reactor` の公開の形に足すことと、計画から記述への写し。
  - 出す位置（クリックした点・画面の端・モニタをまたぐ場合・DPI の違う画面）・閉じ方・キーボードの操作・重なりの順・前面の窓の扱い。
  - 結果を待つ形への切り替えと、表示中の印の寿命。
  - 土台が「使えない」ときの右クリックメニューの扱い（Win32 のメニューの扱い）。
  - 記録の語の保ちと、どちらの出し方で出したかの記録。
  - 決定論テストと、排他テストの机での実機の確かめ。
  - 利用者向けの説明書（`README.md`・`dist/README.txt`）のメニューの見た目の分の書き足し。
- **Out of scope**:
  - メニューに並べるものと順を変えること（`menu/plan.rs`）・押した後の動き（`menu/*_frame.rs`）・項目名（`menu/captions.rs`）。「設定…」の項目は `reactor-settings-window` が足す。
  - サムネイル（`menu-thumbnail-preview`）・シェルの `menu.*` の見た目と着せ替えのメニュー（`popup-menu-shell-look`）・オーナードロー（生きている決まり 6 で行わない）。
  - タスクトレイのメニュー（`tasktray-icon`）・ツールチップ（`shell-tooltip`・`balloon-link-hover`）。
  - reactor のスレッド・橋・XAML の土台の窓・Windows App Runtime の在否の確かめ（`reactor-foundation` の持ち物）。
  - キーボードでメニューを開くこと（今も無い）・アイコンつきの項目・ラジオの項目（今の計画に無い）。
  - Win32 のメニューの描画（`menu/win32.rs`）と、その束縛（`TrackPopupMenuEx` ほか）を外すこと（ウェーブ C40 の約束により、この spec では外さない）。
  - 土台が使えないことをゴーストの台詞で伝えること（下の仮定 A1 のとおり、Win32 のメニューが出る間は伝えない）。
- **Adjacent expectations**:
  - `reactor-foundation` の橋は、送った仕事 1 つにつき結果をちょうど 1 回、主スレッドの上で返し、主スレッドを塞がない。この spec はその約束の上に立ち、作り直さない。
  - `areka-reactor` は描くことだけを持つ（id の意味・押した後の動き・SHIORI を知らない）。この spec が足す記述の語彙もその境界の内に置く。
  - `tasktray-icon` は、この spec が足すメニューの記述の語彙でトレイのメニューを出す見込み。
  - `popup-menu-shell-look` の件 11（黒い四角）・件 12（見えずに閉じる）が WinUI3 のメニューで起きるかを、この spec の実機の確かめで見て、結果をあちらの brief へ返す。
  - ウェーブ C40 の約束: この spec は `Cargo.toml`・`Cargo.lock`・`crates/tool-bindings/src/areka.txt`・`crates/areka/src/bindings.rs`・`main.rs`・`thread_roles.rs` に触らない。記述の型を変えると、その型を組む `crates/areka/src/reactor/trial.rs` と `areka-reactor` の試験も追随して直す（約束の一覧の外・同じウェーブのほかの spec とは重ならない）。

## 仮定（要件討議で確かめる）
- **A1（Win32 のメニューを逃げ道として残す）**: 土台が「使えない」とき（Windows App Runtime が無い・版が足りない・reactor のスレッドを起こせなかった・走っている途中で終わった）は、右クリックメニューを今の Win32 のメニューで出す。根拠: ウェーブ C40 の約束で `menu/win32.rs` と areka の束縛を外せない・この spec の着地は v0.3.0 のリリースに入る見込みで、reactor 前提は v0.4.0 から・今の zip は Windows App Runtime を同梱しない。Win32 のメニューをいつ外すか（外したときにゴーストの台詞で伝えるか）は後の spec で決める。
- **A2（「失敗」の結果は Win32 へ逃げない）**: 土台が「使える」のに部品を開く仕事が「失敗」を返したときは、今の `Err` の道と同じく記録だけを残し、Win32 のメニューで出し直さない。
- **A3（起動中の右クリック）**: 土台が「起動中」のあいだの右クリックは、土台が「使える」になってから WinUI3 のメニューで出し、「使えない」になったら Win32 のメニューで出す（土台の起動の待ちの上限は `reactor-foundation` のまま）。
- **A4（前面の窓）**: メニューを開いても閉じても、利用者が使っていた前面の窓を変えない（今の Win32 のメニューはキャラクターの窓を前面にしている）。
- **A5（閉じるための外の押し）**: メニューの外を押して閉じたとき、その押しはキャラクターのマウスのイベントとして届けない（今の Win32 のメニューと同じ）。
- **A6（色の設定）**: WinUI3 のメニューは Windows の「アプリの色」（ライト／ダーク）に従う。

## Requirements

### Requirement 1: WinUI3 のメニューでの表示
**Objective:** As a Windows App Runtime の入った機械の利用者, I want キャラクターを右クリックしたときのメニューが WinUI3 の標準のメニューで出ること, so that 今の Windows の見た目のメニューで、今と同じ項目を選べる

#### Acceptance Criteria
1. When 土台が「使える」状態でキャラクターの窓の右ボタンが離され、メニューを出すと決まったとき, the areka shall 右クリックメニューを WinUI3 のメニューで出す。
2. The 右クリックメニュー shall 今の計画と同じ項目を、同じ順・同じ項目名で並べる（並べるもの・順・項目名・`popupmenu.visible` での出し入れを、出し方によって変えない）。
3. The WinUI3 のメニュー shall WinUI3 の標準のメニューの見た目（角・影・文字）で描き、オーナードローとシェルの `menu.*` による着せ替えを行わない。
4. Where 仮定 A6 を採るとき, the WinUI3 のメニュー shall Windows の「アプリの色」の設定（ライト／ダーク）に従った色で出る。
5. The WinUI3 のメニュー shall 出た画面の DPI に合わせた大きさで、にじみの無い文字で描く。

### Requirement 2: メニューの中身（記述の語彙）
**Objective:** As a 右クリックメニューを使う利用者, I want サブメニュー・区切り線・チェック・使えない項目・アクセスキーが今の Win32 のメニューと同じに働くこと, so that ゴースト・シェル・バルーンの選び分けや今の状態の確かめを今までどおりに行える

#### Acceptance Criteria
1. Where 計画がサブメニューを持つとき, the WinUI3 のメニュー shall その見出しを、子の項目を開く項目として出し、見出しにマウスを乗せるか選んだときに子の項目を同じ順で出す。
2. Where 計画が区切り線を持つとき, the WinUI3 のメニュー shall 同じ位置に区切り線を出す。
3. Where 計画の項目にチェックが付いているとき, the WinUI3 のメニュー shall その項目にチェックの印を付けて出し、付いていない項目には付けない。
4. Where 計画の項目または見出しが使えない印を持つとき（今の計画が作る、子の項目を 1 つも持たない使えない見出しを含む）, the WinUI3 のメニュー shall それを薄く出し、押しても選ばれず、見出しなら子の項目を開かない。
5. Where 項目名にアクセスキーの印（`&` の後の 1 文字）があるとき, the WinUI3 のメニュー shall `&` を文字として出さず、メニューが開いている間にその文字のキーを押すとその項目を選ぶ（見出しなら子の項目を開く）。
6. Where 項目名に `&&` があるとき, the WinUI3 のメニュー shall それを 1 つの `&` の文字として出し、アクセスキーとして扱わない。
7. When 利用者が項目を押したとき, the areka shall その項目の id に対応する押した後の動きを、今の Win32 のメニューで同じ項目を押したときと同じに 1 回だけ行う。
8. The 記述 shall 1 回の表示の中で一意な今の計画の id をそのまま運び、id の意味（どの枠のどの動きか）を `areka-reactor` へ渡さない。

### Requirement 3: 位置と重なりの順
**Objective:** As a 複数の画面や画面の端でキャラクターを置く利用者, I want メニューがクリックした所に、全体が見える形で、どの窓よりも手前に出ること, so that 画面の端やタスクバーの近くでもメニューの全部を選べる

#### Acceptance Criteria
1. When 右クリックメニューを出すとき, the WinUI3 のメニュー shall 右ボタンを離した点（画面の座標）の近くに、左上の角をその点に合わせて出す。
2. If 左上をその点に合わせるとメニューの一部が、その点を含む画面の外かタスクバーの下に隠れるとき, the WinUI3 のメニュー shall 向きを変えるか位置をずらして、メニューの全体（開いたサブメニューを含む）をその画面の中に、タスクバーに隠れずに出す。
3. While DPI の違う複数の画面がつながっているあいだ, the WinUI3 のメニュー shall どの画面のキャラクターを右クリックしても、その点を含む画面に、その画面の DPI で出る。
4. The WinUI3 のメニュー shall 常に手前の窓（常に手前に表示したキャラクターの窓を含む）とキャラクター・バルーンの透過の窓よりも手前に出る。

### Requirement 4: 閉じ方とキーボードの操作
**Objective:** As a 右クリックメニューを使う利用者, I want 外を押す・Esc・別のアプリへ移る・キーボードの上下と Enter が今の Win32 のメニューと同じに働くこと, so that マウスでもキーボードでもメニューを迷わずに使え、開いたままに残らない

#### Acceptance Criteria
1. When メニューが開いているあいだに利用者がメニューの外を押したとき, the WinUI3 のメニュー shall 何も選ばずに閉じる。
2. Where 仮定 A5 を採るとき, the areka shall メニューを閉じるためにキャラクターの窓の上で押した操作を、キャラクターのマウスのイベントとして届けない。
3. When メニューが開いているあいだに利用者が Esc を押したとき, the WinUI3 のメニュー shall サブメニューが開いていればそのサブメニューだけを閉じ、開いていなければメニューを何も選ばずに閉じる。
4. When メニューが開いているあいだに利用者が別のアプリへ移ったとき（別の窓を押す・Alt+Tab・Windows キー）, the WinUI3 のメニュー shall 何も選ばずに閉じる。
5. When メニューが開いたとき, the WinUI3 のメニュー shall 利用者が先にメニューを押さなくても、上下の矢印キーで項目を移り、右の矢印キーでサブメニューを開き、左の矢印キーでサブメニューを閉じ、Enter で項目を選べる状態にする。
6. Where 仮定 A4 を採るとき, the areka shall メニューを開く前の前面の窓を、メニューが閉じた後（何も選ばれなかったとき）も前面の窓のまま保つ。
7. The WinUI3 のメニュー shall 閉じた後に画面へ何も残さない（見えない窓が押しやキーボードの入力を奪い続けない）。

### Requirement 5: 結果を待つ形と表示中の印
**Objective:** As a ゴーストと話しながらメニューを開く利用者, I want メニューが開いている間もゴーストが止まらず、メニューが一度に 1 つだけ出ること, so that メニューを開いてもアニメーションやトークが固まらず、重なったメニューに惑わない

#### Acceptance Criteria
1. While WinUI3 のメニューが開いているあいだ, the areka shall 主スレッドのメッセージループと ECS の刻みを回し続け、キャラクターのアニメーション・バルーンのトーク・SHIORI のイベントを止めない。
2. The areka shall 表示中の印を、右ボタンを離したときから、メニューの結果が届いて押した後の動きを終える（または何もしないと決める）まで立て続ける。
3. While 表示中の印が立っているあいだ, the areka shall 次の右ボタンの離しで新しいメニューを出さず、今の記録の語（`menu_release_ignored`）で無視したことを残す。
4. The areka shall 右ダブルクリックの預かりの扱い（メニューを出すときに捨てる・メニューを出さないときに `OnMouseDoubleClick` として送る）を、出し方によって変えない。
5. If 結果が届いたときにメニューを開いたキャラクターの窓が無くなっていたとき, the areka shall 押した後の動きを行わず、今の記録の語（`menu_window_gone`）で残す。
6. If メニューが開いているあいだにメニューを開いたキャラクターの窓が閉じられたとき, the areka shall メニューを閉じ、押した後の動きを行わない。
7. When メニューが開いているあいだに areka が終了するとき, the areka shall メニューを閉じ、メニューの結果を待って終了を遅らせない。

### Requirement 6: 土台が使えないときの右クリックメニュー
**Objective:** As a Windows App Runtime を入れていない利用者, I want 右クリックメニューが今までどおりに出ること, so that WinUI3 の部品が無い機械でもゴーストの切り替えや終了をメニューから行える

#### Acceptance Criteria
1. Where 仮定 A1 を採るとき, if 土台が「使えない」の結果を返したとき, the areka shall 同じ計画を今の Win32 のメニューで同じ点に出し、その結果を今と同じに扱う。
2. Where 仮定 A3 を採るとき, while 土台が「起動中」のあいだ, when 右ボタンが離されてメニューを出すと決まったとき, the areka shall 土台が「使える」になってから WinUI3 のメニューで出し、「使えない」になったら Win32 のメニューで出す。
3. Where 仮定 A2 を採るとき, if 土台が「使える」のに部品を開く仕事が「失敗」を返したとき, the areka shall 押した後の動きを行わず、Win32 のメニューで出し直さず、失敗を Requirement 7.4 の記録に残す。
4. If 土台が「止まった」の結果を返したとき（終了の途中）, the areka shall メニューを出さず、押した後の動きを行わない。
5. The areka shall 土台が使えないことを、メッセージボックス・タスクダイアログ・ゴーストの台詞のどれでも伝えない（記録だけを残す）。
6. The areka shall 土台が使えない機械で、右クリックメニューの並び・順・項目名・押した後の動きを、Windows App Runtime の在る機械と同じにする。

### Requirement 7: 記録
**Objective:** As an areka の開発者, I want メニューの表示・選択・失敗の記録の語が今のまま残り、どちらの出し方で出したかが分かること, so that 今の記録の読み方と道具で不具合を追え、実機の確かめで出し方を見分けられる

#### Acceptance Criteria
1. The areka shall 今の記録の語（`menu_shown`・`menu_selected`・`menu_dismissed`・`menu_selected_unknown_id`・`menu_build_failed`・`menu_display_failed`・`menu_world_unavailable`・`menu_window_gone`・`menu_release_ignored`）を、同じ意味の場面で同じ語と同じ水準のまま残す。
2. The areka shall `menu_shown` の記録に、WinUI3 のメニューで出したか Win32 のメニューで出したかを持たせる。
3. When Win32 のメニューへ逃げたとき, the areka shall 逃げた理由（土台の「使えない」の理由）を記録に残す。
4. If WinUI3 のメニューを出せなかったとき, the areka shall 黙らずに失敗の内容を `error!` の記録に残す（`menu_display_failed` の語を使う）。
5. When WinUI3 のメニューが閉じたとき, the areka shall 何も選ばれなかったのか、どの id が選ばれたのかを、今の `menu_dismissed`・`menu_selected` の語で残す。

### Requirement 8: 境界
**Objective:** As an areka の開発者, I want `areka-reactor` が描くことだけを持ち、メニューの中身と押した後の動きが今の場所に残ること, so that 後の `tasktray-icon`・`reactor-settings-window`・`menu-thumbnail-preview` が同じ記述の語彙の上に積め、メニューの中身の変更が描画の側に漏れない

#### Acceptance Criteria
1. The `areka-reactor` shall メニューの記述の語彙（項目・サブメニュー・区切り線・チェック・使えない印・アクセスキー）を、右クリックメニューのほかの消費者（タスクトレイのメニュー）も使える公開の形で持つ。
2. The `areka-reactor` shall ゴースト・SHIORI・枠・押した後の動き・項目名の出どころを知らず、記述を描いて結果を返すだけを行う。
3. The areka shall この spec で、メニューに並べるもの・順・項目名・押した後の動きを変えない。
4. The areka shall この spec で、Win32 のメニューの出し方とその束縛を外さない。

### Requirement 9: 決定論テスト・実機の確かめ・説明書
**Objective:** As an areka の開発者, I want 判断の分岐が決定論テストで固定され、画面の絵と操作が実機の記録で示されていること, so that Windows App Runtime の無い机でも全体テストが緑のまま、移し替えが働くことを確かめられる

#### Acceptance Criteria
1. The areka ワークスペース shall 判断の分岐を決定論テストで固定する: 計画から記述への写し（項目・サブメニュー・区切り線・チェック・使えない印・アクセスキーの `&` と `&&`）・結果ごとの道（選ばれた・何も選ばれなかった・失敗・使えない〔理由ごと〕・止まった）・Win32 のメニューへ逃げる条件・表示中の印の寿命（結果が届くまで立ち、届いたら倒れる）・表示中の右ボタンの離しの無視。
2. The 全体テスト（`tools/test-all.ps1`） shall Windows App Runtime が入っていない機械でも緑になり、WinUI3 のメニューも Win32 のメニューも画面に出さない。
3. The 実機の確かめ shall 排他テストの机を短く取り、Windows App Runtime の在る机で次を記録と画面で示す: 右クリックで WinUI3 のメニューが出る・項目を押すと押した後の動きが 1 回行われる・サブメニュー・区切り線・チェック・使えない項目・アクセスキーが働く・外を押す／Esc／別のアプリへ移るで閉じる・キーボードの上下と Enter が働く・画面の端と DPI の違う画面で全体が見える・常に手前のキャラクターの窓より手前に出る・閉じた後の前面の窓。
4. The 実機の確かめ shall Windows App Runtime の無い道を開発者の机で再現して、右クリックで Win32 のメニューが出て押した後の動きが行われることを記録で示す（Win32 のメニューの中身を読む今の実機の試験は、子の areka を Windows App Runtime の無い道で走らせて緑を保つ）。
5. When 実機の確かめを終えたとき, the areka ワークスペース shall `popup-menu-shell-look` の件 11（黒い四角）・件 12（見えずに閉じる）が WinUI3 のメニューで起きたかどうかを、`popup-menu-shell-look` の brief へ書き返す。
6. The `README.md` と `dist/README.txt` shall Windows App Runtime の入っている機械では右クリックメニューが WinUI3 の見た目で出ることと、入っていない機械でも今のメニューが出ることを、それぞれ別々の行で書く。
