# Requirements Document

## Project Description (Input)
areka は、WinUI3（windows-reactor）で描ける部品＝右クリックメニュー・タスクトレイ・設定画面・ツールチップ・入力欄を、まだ 1 つも WinUI3 で出せない。どの部品も「reactor のスレッドを起こし、XAML の土台の窓を持ち、WinUI3 の型を呼ぶ」という同じ土台を要るので、土台が無いうちは windows-reactor の列の spec（`reactor-popup-menu`・`reactor-settings-window`・`tasktray-icon` ほか）が 1 本も始められない。本線は windows-rs 0.101 系へ移り終えており（`windows-rs-migration`）、`windows-reactor` は依存の木にまだ無い。

この spec は、新しいクレート `areka-reactor` に土台を置く: areka の起動に合わせて reactor のスレッドを起こし、終了の正規の道で止め、主スレッドと reactor のスレッドの間に橋を掛け、XAML の土台の窓と WinUI3 の束縛を持つ。`areka-reactor` は描くことだけを持ち、呼び手から描くものの記述を受けて結果（選ばれた項目の id など）を返す。Windows App Runtime が無い機械でも areka は起動し、使えないことを既定のゴースト（emo2）の台詞と記録で伝える（メッセージボックスは出さない）。土台が働くことは最小の消費者 1 つで確かめる。右クリックメニューの移し替えは `reactor-popup-menu` が行う。詳細は `brief.md`。

## Introduction
この spec は windows-reactor の列の先頭で、後に続く spec が共通に使う土台だけを作る。この spec が着地して利用者に見える変化は、Windows App Runtime の在る機械で通知領域に areka のアイコンが 1 つ出ることと、対応する OS が Windows 11 以降になることの 2 つである（右クリックメニューは今の Win32 の出し方のまま）。そのほかに変わるのは、areka の中に WinUI3 の部品を出せる道が 1 本通り、それが実機で確かめられていることである。

この文書で使う語:
- **土台**: `areka-reactor` が持つ、reactor のスレッド・橋・XAML の土台の窓・WinUI3 の束縛の全体。
- **主スレッド**: areka の UI スレッド。`WinApp` のメッセージループと ECS の刻みが回り、Windows.UI.Composition の描画を持つ。
- **reactor のスレッド**: `windows-reactor` のアプリケーションが走る、主スレッドとは別の UI スレッド。WinUI3 の物はこのスレッドでだけ触る。「reactor のスレッドを起こす」は、このスレッドで `windows-reactor` のアプリケーションを走らせることを指す。Windows App Runtime の在否の確かめと通知領域のアイコンの用意は、同じスレッドの上で、その前に行う。
- **橋**: 主スレッドから reactor のスレッドへ仕事を送り、結果を主スレッドへ返す道。
- **XAML の土台の窓**: 土台が 1 つだけ持つ、WinUI3 の部品を載せるための利用者に見えない窓。
- **部品**: WinUI3 で描く、メニューの形・フライアウトの形の表示物。
- **記述**: 呼び手が渡す、描くものの中身（項目の名と id など）。
- **結果**: 記述 1 つに対して土台が返す答え。「選ばれた項目の id」「何も選ばれなかった」「失敗」「使えない」「止まった」のどれか。「使えない」は理由（Windows App Runtime が無い・版が足りない／reactor のスレッドを起こせなかった／走っている途中で終わった）を持つ。
- **土台の状態**: 「起動中」「使える」「使えない」「止まった」のどれか 1 つ。
- **Windows App Runtime**: WinUI3 が動くのに要る、機械に入れるランタイム。配布 zip には同梱しない。
- **束縛**・**指示書**・**束縛を作る道具**: `.kiro/steering/tech.md` の「Windows の API の束縛」の語のまま。
- **最小の消費者**: 土台を端から端まで通して確かめるための、中身の小さな呼び手 1 つ。
- **確かめの走り**: 実機の確かめのために、環境変数で入口を開けて起こす areka の走り。
- **通知領域のアイコン**: reactor のスレッドを生かし続けるために土台が 1 つだけ出す、通知領域（タスクトレイ）の areka のアイコン。`windows-reactor` のアプリケーションは、開いた窓か通知領域のアイコンが 1 つも無いと自分から終わる。

## Boundary Context
- **In scope**:
  - 新しいクレート `areka-reactor` と、`windows-reactor` ほかの依存の追加（`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・依存の監査・`tech.md`・`structure.md`）。
  - reactor のスレッドの起動と停止（areka の起動と終了の正規の道の中）。
  - 橋（主スレッド ⇄ reactor のスレッド）と、スレッドをまたぐ値の持ち方。
  - XAML の土台の窓と、座標を指定して部品を開く・閉じる出し方。
  - WinUI3 の束縛の生成と、その置き方。
  - Windows App Runtime の在否の確かめと、無いときの道（記録と、理由を持つ「使えない」の結果）。
  - reactor のスレッドを生かし続けるための通知領域のアイコン 1 つ（絵と固定の文言だけ）。
  - 対応する OS を Windows 11 以降へ上げることと、利用者向けの説明書（`README.md`・`dist/README.txt`）のその分の書き換え。
  - 境界の形（記述を渡し、結果を受ける）。
  - 土台を確かめる最小の消費者。
  - 重さ（起動の時間・常駐のメモリほか）の測りと、上流との付き合いの記録。
  - 決定論テストと実機の確かめ。
- **Out of scope**:
  - 右クリックメニューの移し替えと、メニューの記述の語彙（サブメニュー・区切り線・チェック・使えない印・アクセスキー）（`reactor-popup-menu`）。
  - 設定画面（`reactor-settings-window`）・通知領域のアイコンの働き＝文言の差し替え・右クリックのメニュー・クリックの受け口・ゴーストが決めるアイコン（`tasktray-icon` ほか）・ツールチップ（`shell-tooltip`・`balloon-link-hover`）・入力欄（`inputbox-user-input`・`balloon-communicatebox`）。
  - 使えないことをゴーストの台詞で伝えること（伝えるかどうかと伝え方は `reactor-popup-menu` が決める）。
  - Windows 10 で areka を起動できるように保つこと。
  - メニューに何を並べるか（`crates/areka/src/menu/plan.rs`）と、押した後に何をするか（`menu/*_frame.rs`）。
  - SHIORI・イベント・設定の値（sylphya）を変えること。
  - インストーラー版と、Windows App Runtime の同梱（後で決める）。
  - `windows-reactor`・windows-rs のフォークと `[patch]`（比べの見積もりだけを行う）。
  - 上流の issue への書き込み（書ける事実をまとめるだけ。書き込みは開発者の承認の後）。
- **Adjacent expectations**:
  - 着地済みの `windows-rs-migration` の境界の形に従う: `areka-reactor` は他のクレートと束縛を共有せず、窓と COM は生の取っ手の値と `IUnknown` で渡す。
  - `reactor-popup-menu` は、この spec の橋・XAML の土台の窓・境界の形の上に、メニューの記述の語彙・出す位置（モニタをまたぐ場合を含む）・キーボードの操作・重なりの順・土台が「使えない」ときの右クリックメニューの扱いを決める。
  - `tasktray-icon` は、この spec が出す通知領域のアイコンの上に、文言の差し替え・右クリックのメニュー・クリックの受け口を足す。
  - 依存を足す spec は 1 ウェーブに 1 本だけの席を使う。この spec はウェーブ C39 でその席を持つ。
  - `reactor-popup-menu` は、土台が返す「使えない」の理由を受けて、Win32 のメニューのまま出すか・ゴーストの台詞で伝えるかを決める。今のコードで、ベースウェアが今のゴーストに話させる口は MCP の中にしか無い。

## Requirements

### Requirement 1: `areka-reactor` クレートと依存の追加
**Objective:** As an areka の開発者, I want WinUI3 の部品の土台が 1 つの新しいクレートに在り、外部のクレートをそのまま使っていること, so that windows-reactor の列の spec が同じ土台の上で始められ、上流の更新をそのまま受け取り続けられる

#### Acceptance Criteria
1. The areka ワークスペース shall 新しいクレート `areka-reactor`（`crates/areka-reactor/`）を持ち、reactor のスレッド・橋・XAML の土台の窓・WinUI3 の束縛をそこに置く。
2. The areka ワークスペース shall `windows-reactor` を crates.io の公開版のまま使い、フォークも `[patch]` も使わない。
3. The areka ワークスペース shall `windows-reactor` と一緒に足す外部のクレートを土台に要るものだけに限り、足したクレートの名・版・用途を `.kiro/steering/tech.md` に書く。
4. The areka ワークスペース shall `windows-reactor` の版を `=` で固定し、版を上げるときに通す確かめ（Requirement 10 の 3 の一覧と Requirement 11 の実機の確かめ）を `tech.md` に書く。
5. The areka ワークスペース shall `windows-reactor` が引く `windows-core` を、本線と同じ 0.101 の 1 つの版に解決させる。
6. The `areka-reactor` shall crates.io へ出さず、`publish = false` と理由を同じ行に持つ。
7. The areka ワークスペース shall 補助の exe（`areka-shiori-host`）と中継（`areka-mcp-bridge`）の通常の依存の木に `windows-reactor` を含めない。
8. When 依存を足したとき, the areka ワークスペース shall `cargo deny check` と `cargo about generate` を通し、`THIRD-PARTY-NOTICES.md` を作り直す。
9. If 足した依存のライセンスが `deny.toml` の許可の一覧に無いとき, the areka ワークスペース shall 一覧を黙って広げず、ライセンスの名と持ち主のクレートを示して開発者の承認を得てから足す。
10. The areka ワークスペース shall `.kiro/steering/structure.md` に `areka-reactor` の節（置き場・目的・依存・使う側・境界）を足す。

### Requirement 2: reactor のスレッドの起動
**Objective:** As an areka の利用者, I want areka の起動が WinUI3 の土台の用意で遅くならないこと, so that 今までどおりにゴーストが現れ、WinUI3 の部品が要るときには使える

#### Acceptance Criteria
1. When areka が起動し、主スレッドの UI ランタイムが起きた後, the areka 本体 shall reactor のスレッドを主スレッドとは別のスレッドとして起こす。
2. The areka 本体 shall reactor のスレッドの起動と Windows App Runtime の在否の確かめの完了を主スレッドで待たず、最初のゴーストの起動（起動の台詞が出るまで）をそれらの完了に依らせない。
3. When reactor のスレッドが仕事を受けられるようになったとき, the `areka-reactor` shall 土台の状態を「使える」にし、起動に掛かった時間を含む記録（`info!`）を 1 件残す。
4. If reactor のスレッドの起動が失敗したとき、または上限の時間内に仕事を受けられるようにならなかったとき, the `areka-reactor` shall 土台の状態を「使えない」にし、理由を含む記録（`error!`）を残す。
5. The `areka-reactor` shall 土台の状態を「起動中」「使える」「使えない」「止まった」のどれか 1 つとして呼び手に示す。
6. The areka 本体 shall reactor のスレッドをプロセスに 1 本だけ持ち、ゴーストの切替・読み直し・席の増減で起こし直さない。
7. The reactor のスレッド shall wintf のスレッド名簿に固有の役割名で載り、スレッドごとの CPU 時間の報告に 1 行として出る。
8. While 部品が 1 つも求められていないあいだ, the 土台 shall 通知領域のアイコン 1 つのほかに、利用者に見えるもの（窓・タスクバーのボタン・Alt+Tab の項目）を 1 つも出さない。
9. While areka が窓を作らない走り（`--offline-dump`・`--help`）のとき, the areka 本体 shall reactor のスレッドを起こさない。
10. While reactor のスレッドが走っているあいだ, the 土台 shall 通知領域に areka のアイコンを 1 つ出し続け、ゴーストの切替・読み直し・席の増減で出し直さない。
11. The 通知領域のアイコン shall `areka.exe` に埋めてある通知領域用の絵と同じ絵と、固定の文言「areka」を持ち、クリック・右クリック・ダブルクリックに対して何もしない。
12. When reactor のスレッドが止まるとき, the 土台 shall 通知領域のアイコンを消す。
13. If 通知領域のアイコンの絵を用意できないとき, the areka 本体 shall reactor のスレッドを起こさず、土台の状態を「使えない」にして、理由を含む記録（`error!`）を残す。
14. If 通知領域が無いとき、または通知領域がアイコンの登録を起動の上限まで受け付けないとき, the areka 本体 shall reactor のスレッドを起こさず、土台の状態を「使えない」にして、理由を含む記録（`error!`）を残す。

### Requirement 3: reactor のスレッドの停止と終了経路
**Objective:** As an areka の利用者, I want areka を終えるときに WinUI3 の土台が決まった順で止まり、終了が引っ掛からないこと, so that 終了が今までどおりに終わり、次の起動が「きれいに終わらなかった」扱いにならない

#### Acceptance Criteria
1. When アプリの終了の指示で主スレッドのメッセージループが戻ったとき, the areka 本体 shall 終了の後始末（`finish_after_run` の降ろす順）の中の決まった 1 つの位置で reactor のスレッドを止める。
2. The areka 本体 shall 終了の出どころ（メニューの終了・台本・Windows の終了・有界の自動終了・失敗の経路）に依らず、席を降ろす順に対して同じ位置で reactor のスレッドを止める（通常の終了の後始末と、Windows の終了のときに窓の手続きの中で走る同期の後始末の、2 本の道の両方で）。
3. When reactor のスレッドを止めるとき, the `areka-reactor` shall 開いている部品を閉じ、まだ結果を返していない仕事の全部に「止まった」の結果を返し、土台の状態を「止まった」にする。
4. The areka 本体 shall reactor のスレッドの停止の待ちに上限を置く。Windows の終了の道では、SHIORI の待ちと同じ予算（後始末に入った時点から 3 秒）を分け合い、後始末の全体で 3 秒を越えない。
5. If reactor のスレッドが上限までに止まらなかったとき, the areka 本体 shall 理由を含む記録（`error!`）を残して終了を続け、それだけを理由に終了コードを変えず、起動中の印の始末も変えない。
6. While 土台の状態が「使えない」または「起動中」のまま終了に入ったとき, the areka 本体 shall 同じ終了の順を通り、止める相手が無ければ待たずに次へ進む。
7. If reactor のスレッドが終了の指示なしに終わったこと（`windows-reactor` の入口が失敗を返して戻った・何も返さずに戻った）を土台が検知したとき, the `areka-reactor` shall 土台の状態を「使えない」にし、理由を含む記録（`error!`）を残し、まだ結果を返していない仕事の全部に「失敗」の結果を返す。`windows-reactor` の中の panic が OS からの呼び戻しの中で起きた場合はプロセスごと止まるので、この検知の対象に含めない（落ちの報告に残り、Requirement 10 の 3 の一覧に載せる）。
8. The areka 本体 shall reactor のスレッドを止める位置と上限を、終了の順を説明する文書に書く。

### Requirement 4: 橋（主スレッド ⇄ reactor のスレッド）
**Objective:** As an areka の開発者, I want 主スレッドから reactor のスレッドへ仕事を送り、結果を主スレッドで受け取る道が 1 つに決まっていること, so that 後に続く部品の spec がスレッドの約束を作り直さずに済み、どちらのスレッドも相手を待って固まらない

#### Acceptance Criteria
1. When 主スレッドの呼び手が仕事を送ったとき, the 橋 shall その仕事を reactor のスレッドで、送られた順に実行する。
2. When reactor のスレッドで仕事の結果が出たとき, the 橋 shall 結果を主スレッドへ届け、主スレッドの上で呼び手に渡す。
3. The 橋 shall 結果が出た時点で主スレッドを起こし、起きた主スレッドが最初に処理する機会で呼び手に届ける。結果が無いあいだの毎フレームの見回りに依らず、届いた結果を次のフレームへ持ち越さない。
4. The 橋 shall 送った仕事 1 つにつき、結果をちょうど 1 回返す。
5. The 主スレッド shall 仕事の結果を同期に待たず、仕事を送った後もメッセージループと ECS の刻みを回し続ける（例外は Requirement 3 の停止の待ちだけ）。
6. The reactor のスレッド shall 主スレッドの応答を同期に待たない。
7. While 主スレッドが塞がっているあいだ（OS のメニューやドラッグの中の待ちなど）, the 土台 shall 開いている部品の描画と操作を reactor のスレッドで続け、その間に出た結果を主スレッドが空いたときに出た順で届ける。
8. While 土台の状態が「起動中」のあいだ, the 橋 shall 送られた仕事を順に預かり、「使える」になったら預かった順に実行し、「使えない」になったら預かった全部に「使えない」の結果を返す。
9. If 土台の状態が「使えない」または「止まった」のときに仕事が送られたとき, the 橋 shall 呼び手を待たせずに、その状態を表す結果を主スレッドの上で返す。
10. If 仕事の実行が reactor のスレッドで失敗したとき, the 橋 shall 失敗の内容を持つ「失敗」の結果を返し、記録（`error!`）を残し、土台の状態を「使える」のまま保つ。
11. If 結果が届いたときに呼び手が受け取りをやめていたとき, the 橋 shall 結果を捨て、捨てたことを記録に残す。
12. The 橋 shall スレッドをまたいで渡す値を、どちらのスレッドから触れてもよい値だけに限り、WinUI3 の物と主スレッドの World の物をスレッドの外へ出さない。

### Requirement 5: XAML の土台の窓と出し方
**Objective:** As an areka の利用者, I want WinUI3 の部品が、マスコットの下の窓や別のアプリの操作を妨げずに出ること, so that 部品が出ている間も、今使っているアプリの前面と入力が奪われない

#### Acceptance Criteria
1. The `areka-reactor` shall XAML の土台の窓をプロセスに 1 つだけ持ち、部品をその上に出す（この spec が確かめるのはメニューの形で、フライアウトの形は最初のフライアウトの spec が確かめる）。
2. The XAML の土台の窓 shall 利用者に見えず、タスクバーと Alt+Tab に現れず、マウスの入力を受け取らない（その位置へのクリックは下の窓・別のアプリへ届く）。
3. When 部品が開くとき・開いているあいだ・閉じるとき, the 土台 shall 前面の窓を変えない。
4. When 呼び手が画面の座標を指定して部品を開く仕事を送ったとき, the 土台 shall その座標を基準に部品を出し、出た矩形（画面の座標）を記録に残す。
5. When 利用者が開いている部品の項目を選んだとき, the 土台 shall 部品を閉じ、その仕事の結果として選ばれた項目の id を返す。
6. When 開いている部品が項目を選ばれずに閉じたとき, the 土台 shall その仕事の結果として「何も選ばれなかった」を返す。
7. When 呼び手が開いている部品を閉じる仕事を送ったとき, the 土台 shall その部品を閉じ、開いた仕事の結果として「何も選ばれなかった」を返す。
8. When 部品を開いて閉じることを繰り返したとき, the 土台 shall XAML の土台の窓と reactor のスレッドを作り直さずに、毎回部品を開く。

### Requirement 6: 境界——`areka-reactor` は描くことだけを持つ
**Objective:** As an areka の開発者, I want `areka-reactor` が「記述を受けて描き、結果を返す」だけの境界を持つこと, so that メニューの中身・押した後の動き・SHIORI・設定の値が今の場所に残り、描き方だけを差し替えられる

#### Acceptance Criteria
1. The `areka-reactor` shall 呼び手から記述を受け取り、結果（選ばれた項目の id・何も選ばれなかった・失敗・使えない・止まった）だけを返す。
2. The `areka-reactor` shall 記述の中の id を呼び手が決めた値としてそのまま返し、id の意味を解釈しない。
3. The `areka-reactor` shall ゴースト・SHIORI・イベント・台本・設定の値・メニューの並べ方・押した後の動きを知らず、それらを持つクレート（areka 本体・`areka-session`・`areka-runtime`・`areka-input`・`areka-ghost`・`areka-kanade`・`areka-sylphya`・`areka-sakura`・`areka-seriko`・`areka-shiori-*`）に依存しない。
4. The `areka-reactor` shall 公開の口に束縛の型と `windows-reactor` の型を出さず、窓と COM を受け渡す所は生の取っ手の値と `IUnknown` で渡す。
5. The 全体テストの段 `bindings api guard` shall `areka-reactor` の公開の口を見張りの対象に含める。
6. The areka ワークスペース shall WinUI3 の型を呼ぶコードを `areka-reactor` の中だけに置く。
7. The `areka-reactor` shall 失敗を結果として呼び手へ返し、自分ではメッセージボックスも利用者への告知も出さない。
8. The `areka-reactor` shall 記述の形を、最小の消費者に要る分だけ定め、メニューの記述の語彙（サブメニュー・区切り線・チェック・使えない印・アクセスキー）を定めない。

### Requirement 7: WinUI3 の束縛
**Objective:** As an areka の開発者, I want WinUI3 の束縛が、出どころの分かる winmd から決まった手順で作られていること, so that 使う型を足すときの手順が 1 つに決まり、束縛が手で崩れず、ライセンスの扱いが明らかである

#### Acceptance Criteria
1. The `areka-reactor` shall WinUI3 の型の束縛を、WinUI の winmd から `windows-bindgen` で作り、自分だけの非公開の束縛として持つ（`windows-reactor` の中の束縛に依らず、他のクレートと束縛を共有しない）。
2. The areka ワークスペース shall WinUI3 の束縛を、束縛を作る道具（`tool-bindings`）と指示書の 1 つの手順で作り直せるようにし、作った束縛をコミットする（ビルドの中で作らない）。
3. When 全体テストが回るとき, the 全体テスト shall 段 `bindings drift check` で WinUI3 の束縛が指示書どおりかを確かめ、食い違えば赤にする。
4. The areka ワークスペース shall 束縛の元になる WinUI の winmd を、固定した `windows-reactor` の版に対応する上流のリポジトリ（`microsoft/windows-rs`・`MIT OR Apache-2.0`）のコミットから写してリポジトリに置き、出どころ（リポジトリ・コミット・元の Windows App SDK の版）とライセンスを winmd の隣に記録する。
5. The areka ワークスペース shall WinUI3 の束縛の指示書が今の束縛の決まりから外れる点を「生成器が引く既定のメタデータに加えて、リポジトリに置いた WinUI の winmd を入力に取る」ことと、そこから出る「WinUI の名前を名前空間つきで書く」（既定のメタデータに同じ短い名の型が在るため）ことに限り（`--full`・`--sys`・`--modules` を書かず、使う名前だけに絞り、使っていない名前の警告 0 を保つ）、その点と理由を `tech.md` の「Windows の API の束縛」に `areka-reactor` の例外として書く。
6. The areka ワークスペース shall WinUI3 の束縛を作る `windows-bindgen` の版と、本線の束縛を作る版との関係（同じ版で作るか、別の版を要るか）を `tech.md` に書く。
7. The WinUI3 の束縛 shall x64 と arm64 の両方で組める。
8. The areka ワークスペース shall winmd を束縛を作る道具だけに読ませ、ビルド・テスト・束縛の確かめの段のどれにも通信と取り寄せの段を足さず、配布 zip に winmd を含めない。
9. When `windows-reactor` の版を上げるとき, the areka ワークスペース shall その版に対応する上流のコミットから winmd を写し直し、束縛を作り直す。

### Requirement 8: Windows App Runtime の在否と、無いときの道
**Objective:** As a Windows App Runtime を入れていない利用者, I want areka が今までどおりに起動し、起動を妨げる窓に出会わないこと, so that WinUI3 の部品が無くても今の機能を使い続けられ、使えない理由と要る版が記録と説明書から分かる

#### Acceptance Criteria
1. When areka が起動するとき, the areka 本体 shall reactor のスレッドを起こす前に、`windows-reactor` が要る版（0.101.0 では 2.6.4）以上の Windows App Runtime が使えるかを確かめる。
2. If Windows App Runtime が無いとき、または版が足りないとき, the areka 本体 shall reactor のスレッドを起こさず、土台の状態を「使えない」にして起動を続ける。
3. The areka shall Windows App Runtime が無い機械で、メッセージボックス・タスクダイアログ・OS の DLL の読み込みの失敗の窓を 1 つも出さずに起動する（areka が出すものも、`windows-reactor` と Windows App Runtime の起動の仕組みが出すものも）。
4. When 在否の確かめの結果が出たとき, the areka 本体 shall 結果を 1 件の記録に残す（在るときは見つけた版を `info!` で、使えないときは理由＝無い・版が足りない〔見つけた版と要る版〕・確かめの失敗を `warn!` で）。
5. While 土台の状態が「使えない」のあいだ（理由が Windows App Runtime の無さでも、reactor のスレッドの起動の失敗や異常な終わりでも）, the areka shall WinUI3 の部品に依らない今の機能（ゴーストの起動・会話・右クリックメニュー・切替・インストール・更新・終了）を今までどおりに動かす。
6. When 部品を開く仕事に「使えない」の結果を返すとき, the 土台 shall 結果に理由（Windows App Runtime が無い・版が足りない／reactor のスレッドを起こせなかった／走っている途中で終わった）を含め、呼び手が理由ごとに伝え方を選べるようにする。
7. The areka 本体 shall この spec では、土台が使えないことを記録だけで残し、ゴーストの台詞でもメッセージボックスでも伝えない。
8. The 在否の確かめ shall areka 本体と同じ CPU の種別（x64 の areka では x64、arm64 の areka では arm64）の Windows App Runtime を確かめる。
9. The 配布 zip shall Windows App Runtime を同梱しない。
10. The 配布 zip shall この spec で同梱するファイルを増やさない。
11. If 土台のために配布 zip へ足すファイルが要ると分かったとき, the areka ワークスペース shall 足すファイルの名・出どころ・ライセンスを示して開発者の承認を得てから足し、配布の検査（`tools/package.ps1`）の判定に含める。
12. The areka shall 対応する OS を Windows 11 以降とし、`README.md`・`dist/README.txt`・`.kiro/steering/tech.md` の対応する OS の文をそれに合わせる。
13. The `README.md` と `dist/README.txt` shall Windows App Runtime（要る版以上）が入っている機械では通知領域に areka のアイコンが出ることと、入っていない機械でも今の機能が動くことを書く。

### Requirement 9: 土台を確かめる最小の消費者
**Objective:** As an areka の開発者, I want 土台が本番の areka の中で端から端まで働くことを、中身の小さな呼び手 1 つで確かめられること, so that メニューの移し替えを待たずに、スレッド・橋・XAML の土台の窓・終了の順が実機で通ることが分かる

#### Acceptance Criteria
1. The areka 本体 shall 最小の消費者を 1 つ持つ: 主スレッドから橋を通して、項目 1 つのメニューの形の部品を画面の座標を指定して開き、閉じ、結果を主スレッドで受け取る。
2. The 最小の消費者 shall 本番の areka.exe の中（主スレッドでメッセージループ・ECS の刻み・Windows.UI.Composition の窓が動いている状態）で動く。
3. The 最小の消費者 shall 確かめの走りでだけ起き、利用者のふだんの操作（右クリックメニュー・台本・説明書に載る起動オプション）からは起きない。
4. When 最小の消費者の部品の項目が選ばれたとき, the 最小の消費者 shall 主スレッドで受けた id を記録に残す。
5. When 最小の消費者の部品が項目を選ばれずに閉じたとき, the 最小の消費者 shall 主スレッドで受けた「何も選ばれなかった」を記録に残す。
6. When 土台の状態が「使えない」のときに最小の消費者が部品を開く仕事を送ったとき, the 最小の消費者 shall 主スレッドで受けた「使えない」と理由を記録に残す。
7. The areka 本体 shall 右クリックメニューを今の Win32 の出し方のまま出す（この spec では移さない）。

### Requirement 10: 重さの測りと、上流との付き合いの記録
**Objective:** As an areka の開発者, I want 土台を常駐させる重さと、上流の作りに頼っている所が数と一覧で残っていること, so that reactor を起こす時機と、版を上げるときに見る所を根拠を持って決められる

#### Acceptance Criteria
1. The areka ワークスペース shall 土台の重さを実機で測り、spec の記録に数値で残す: reactor のスレッドの起動に掛かる時間・最初のゴーストの起動の台詞が出るまでの時間の差（土台あり／なし）・待機中の常駐のメモリの差（土台あり／なし）・待機中の reactor のスレッドの CPU 時間・部品が開くまでの時間（最初の 1 回と 2 回目以降）・areka.exe と配布 zip の大きさの差。
2. The areka ワークスペース shall 測りの手順（机・ビルドの種別・回数・値の読み方）を spec の記録に残し、後で同じ手順で測り直して比べられるようにする。
3. The areka ワークスペース shall `windows-reactor` の公開の約束に無い作りに頼る所（アプリケーションの入口が reactor のスレッドで呼ばれること・XAML のアプリケーションが先に作られていること・areka が同じ値で持つ Windows App Runtime の要る版とパッケージの族の名・起動のときに行うプロセス全体の操作・呼び戻しの中の panic でプロセスが止まること（通知領域のアイコンの登録と出し直しの失敗を含む）・ほか）を一覧にし、項目ごとに、それが崩れたときに落ちる確かめ（テストまたは実機の確かめ）を名指す。
4. The areka ワークスペース shall `windows-reactor` を使わずに XAML の土台を自前で立てる形と、フォークで同じことをする形について、足す行と持ち続ける手間の見積もりを spec の記録に残す（どちらも実装しない）。
5. The areka ワークスペース shall 上流の issue（座標を指定して出す公開の口の件）に書ける実アプリでの事実を spec の記録にまとめ、上流への書き込みを開発者の承認の後に限る。

### Requirement 11: 決定論テストと実機の確かめ
**Objective:** As an areka の開発者, I want 土台の判断の分岐が決定論テストで固定され、スレッドと窓の働きが実機の記録で示されていること, so that Windows App Runtime の無い机でも全体テストが緑のまま回り、実機でしか分からない所も証拠が残る

#### Acceptance Criteria
1. The `areka-reactor` shall 判断の分岐（土台の状態の移り変わり・「起動中」に預かった仕事の扱い・結果がちょうど 1 回返ること・在否の確かめの結果ごとの道・停止の待ちの打ち切り・reactor のスレッドの異常な終わり）を、WinUI3 も Windows App Runtime も使わない決定論テストで固定する。
2. The 全体テスト（`tools/test-all.ps1`） shall Windows App Runtime が入っていない機械でも緑になり、WinUI3 の窓も部品も画面に出さない。
3. The 実機の確かめ shall 環境変数で入口を開けたときだけ走り、無ければ飛ばす。
4. The 実機の確かめ shall 排他テストの机を取って行い、生成物・検体・一時のフォルダを作業木の `target\` の下にだけ置く。
5. The 実機の確かめ shall Windows App Runtime の在る机で、次を記録で示す: 起動して土台が「使える」になる・通知領域にアイコンが 1 つ出る・最小の消費者の部品が指定の座標を基準に開く（出た矩形）・開いているあいだ前面の窓が変わらない・閉じて結果が主スレッドに届く・開いて閉じることを 20 回繰り返して 20 回とも開く・終了の正規の道で reactor のスレッドが上限の内に止まる・通知領域のアイコンが消える・終了コード 0。
6. The 実機の確かめ shall 主スレッドを塞いだ状態で部品が開いて閉じられることと、塞ぎが解けた後に結果が主スレッドへ届くことを記録で示す。
7. The 実機の確かめ shall Windows App Runtime の無い道を、Windows App Runtime の入った開発者の机でも再現して、次を記録で示す: 起動する・窓が 1 つも出ない・在否の記録が残る・部品を開く仕事に「使えない」と理由が返る・通知領域にアイコンが出ない・終了コード 0。
8. The areka ワークスペース shall arm64 の areka が組めること（`tools/package.ps1 -Arch arm64`）を確かめ、arm64 の実機での土台の動きを確かめていない場合は、確かめていないことを spec の記録に明記する。
9. The areka ワークスペース shall この spec の変更の後も、今までの全体テストを緑に保つ。

## 要件討議で確定した決め
1. **reactor を生かし続ける手段と起こす時機**: 土台が通知領域のアイコンを 1 つ出して生かす（`windows-reactor` 0.101.0 のアプリケーションは、開いた窓か通知領域のアイコンが 1 つも無いと起動の直後に自分から終わる）。reactor のスレッドは areka の起動のときに起こし、最初に部品が求められるまで起こさない形は取らない。XAML の土台を自前で立てる形も取らない（後に続く設定画面が `windows-reactor` の窓を同じプロセスで使えなくなる）。
2. **対応する OS**: Windows 11 以降。`windows-reactor` が Windows App Runtime を見つける OS の API は Windows 11 からで、`areka.exe` に結ぶと Windows 10 では起動できない恐れがある。Windows 10 で起動できるように保つ手当ては行わない。
3. **使えないことの伝え方**: この spec は記録と、理由を持つ「使えない」の結果だけを持つ。ゴーストの台詞で伝えるかどうかと伝え方は `reactor-popup-menu` が決める。
4. **「起動中」に送られた仕事**: 預かって、「使える」になったら順に実行する。「使えない」になったら全部に「使えない」を返す。
5. **停止の待ち**: 上限を置く。Windows の終了の道では SHIORI の待ちと同じ 3 秒の予算を分け合う。打ち切っても終了コードと起動中の印は変えない（記録だけ）。止める位置は設計で決める。
6. **Windows App Runtime の要る版と同梱**: 要る版は `windows-reactor` の版が決める（0.101.0 では 2.6.4）。areka は同じ値を持ち、`windows-reactor` の版を上げるときに突き合わせる。ランタイムを見つけるために exe の隣へ置くファイルは無い。
7. **最小の消費者**: 項目 1 つのメニューの形の部品を開いて閉じる 1 つ。確かめの走りでだけ起きる。
8. **`windows-reactor` の版**: `=` で固定する。
9. **arm64**: 組めることまでを確かめ、実機の動きを確かめていないことを記録する。
10. **重さ**: 測って記録する。合否の線は置かない。
11. **利用者向けの説明書**: 対応する OS と、Windows App Runtime が入っていると通知領域にアイコンが出ることを書く。
12. **WinUI の winmd**: 上流（`microsoft/windows-rs`）と同じ形を取る。上流は winmd をリポジトリに置き、そこから作った束縛をクレートに入れている。areka も、固定した `windows-reactor` の版に対応する上流のコミットから winmd を写してリポジトリに置き、今の束縛を作る道具でそのまま読む。取り寄せの段・ハッシュの照合・通信は足さない。
