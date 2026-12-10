# Brief: reactor-foundation

> 起票: 2026-12-09（棚卸54・開発者の決め「暫定でGO」）。先進坑 `pilot-reactor-popup`（2026-12-01 起票）を本番の spec へ畳んだ 3 本の 1 本目。区分 A。

## Problem
areka は WinUI3（windows-reactor）で描ける部品＝右クリックメニュー・タスクトレイ・設定画面・ツールチップ・入力欄を、まだ 1 つも WinUI3 で出せない。どれも「reactor のスレッドを起こし、XAML の土台の窓を持ち、WinUI3 の型を呼ぶ」という同じ土台を要るので、土台が無いうちは windows-reactor 待ちの spec が 1 本も始められない。土台は新しいクレート `areka-reactor` に置き、メニュー・トレイ・フライアウト・設定画面をそこへ集める（開発者の決め）。

## Current State
- 本線は windows-rs 0.101 系（`windows-core`・`windows-bindgen`・`windows-numerics`・`windows-collections` の 0.101）へ移り終えた（✅ `windows-rs-migration`・PR#577）。`windows-reactor` は依存の木に無い。束縛は各クレートが `windows-bindgen` で自分用に作る形（例: `crates/areka/src/bindings.rs`）。
- 起動と終了の器は `crates/areka/src/main.rs`（678 行）。UI ランタイム（`WinApp`）を起こし、`app.run()`（主スレッドのメッセージループ）が戻った後に `finish_after_run` で降ろす。スレッドの役割名の宣言は `crates/areka/src/thread_roles.rs`。
- 失敗はメッセージボックスでなく既定のゴースト（emo2）の台詞で伝える決まり。台詞の道の前例は `crates/areka-session/src/write_failure.rs` ほかの告知。
- 書ける根（利用者ごとの置き場）の決め方は `crates/areka-user-data/`。

### 先進坑の試しで分かったこと（2026-12-01・使い捨てのコードで、残していない）
**フォークも `[patch]` もせず、crates.io の 0.101.0 だけで出せた。**
- 形: `windows-reactor`・`windows-bindgen`・`windows-window`（どれも `=0.101.0`）。`Microsoft.UI.Xaml` の型は、WinUI の winmd から自分用の束縛（`.full().modules()`）を作って呼んだ。reactor の中の束縛は使っていない。
- スレッド: 主スレッドはシステム側の `Windows.UI.Composition`（Compositor と窓の target）と自前の窓。**reactor は 2 本目のスレッドで `App::run_application` を走らせた**（起動まで 65 ms）。窓は出さず、通知アイコンだけを宣言した。
- 入口: `Application::create`（公開のトレイト・reactor の UI スレッドで呼ばれる）の中で `Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread` を取り、以後は主スレッドから `TryEnqueue` で仕事を送った。
- 出し方: 2×2 px の `WS_EX_NOACTIVATE` の layered の窓に `DesktopWindowXamlSource` を載せ、`MenuFlyout.ShowAt` と `Flyout.ShowAtWithOptions`（`ShowMode=Transient`）を呼んだ。上流の `transient_menu.rs`（395 行）と同じ考え方。
- 結果（Windows 11・x64・Windows App Runtime 2.6.4 以降が入った機械・debug）: メニューは (700,400) に置くと (680,406)-(912,582) に出て隠せた。ツールチップの形のフライアウトは (900,600) に置くと (880,606)-(1165,750) に出た。どちらも開いている間に前面の窓は変わらなかった。フライアウトを出しては隠すのを 20 回で 20 回とも開き、開くまで最長 16 ms。
- 束縛の作りで分かったこと: `.full()` では、排他のインターフェース（`IFlyoutBase` ほか）でなくクラス（`FlyoutBase`）の側にメソッドが出る。`UIElementCollection` は `Append` を使うなら名指しが要る。イベントの受け手は `Send + Sync + 'static` を求める（スレッド固有の値は `thread_local` などで持つ）。
- 上流: 座標を指定してメニュー・ツールチップ・フライアウトを出す公開の口は 0.101.0 に無い（`show_menu_at` は公開の前に外された。issue 5367 は 5403 へ移って open）。自前の束縛と XAML の土台で、口が無くても出せる。

## Desired Outcome
- areka が起動すると reactor のスレッドが立ち、終了の正規の道で止まる。主スレッドから reactor の UI スレッドへ仕事を送り、結果を主スレッドへ返す橋がある。
- `areka-reactor` は「描くだけ」の境界を持つ: 呼び手は描くものの記述を渡し、選ばれた項目の id などの結果を受け取る。ゴースト・SHIORI・イベント・設定の値は知らない。
- Windows App Runtime が無い機械（今の zip は同梱しない）でも areka は起動し、reactor の部品が使えないことを既定のゴーストの台詞と記録で伝える。メッセージボックスは出ない（reactor 自身が出すものも出さない）。
- 土台が働くことを、中身の小さな消費者 1 つで確かめられる（メニューの移し替えそのものは `reactor-popup-menu`）。

## Approach
- 新しいクレート `crates/areka-reactor/` を作る。`windows-reactor` は crates.io の版をそのまま使う（フォークも `[patch]` も無し）。WinUI3 の束縛は WinUI の winmd から `windows-bindgen` で作る（先進坑と同じ `.full().modules()` の形・置き方は要件で決める）。
- reactor のスレッドで `App::run_application` を走らせ、`Application::create` の中で取った `DispatcherQueue` を橋の入口にする。主スレッドへの戻りは、今の UI スレッドの実行器（`wintf-winmsg-executor`）へ載せる形を第一の候補にする。
- XAML の土台の窓（先進坑の 2×2 px の `WS_EX_NOACTIVATE` の layered の窓＋`DesktopWindowXamlSource`）を土台が 1 つ持ち、メニュー・フライアウトはその上に出す。
- 起動は `main.rs` の UI ランタイムの起動の後、止めるのは `finish_after_run` の降ろす順の中（正規の終了経路・小細工をしない）。
- 起動の前にランタイムの在否を確かめ、無ければ reactor を起こさず「使えない」の状態で続ける。

## Scope
- **In**: `areka-reactor` クレート・reactor のスレッドの起動と停止・橋（主スレッド ⇄ reactor の UI スレッド）・XAML の土台の窓・WinUI3 の束縛の生成・ランタイムの在否の確かめと無いときの道（emo2 の台詞と記録）・境界の形（記述を渡し結果を受ける）・土台を確かめる最小の消費者・依存の追加に伴う `THIRD-PARTY-NOTICES.md` と依存の監査・決定論テストと実機の確かめ。
- **Out**: 右クリックメニューの移し替え（`reactor-popup-menu`）・設定画面（`reactor-settings-window`）・タスクトレイ（`tasktray-icon`）・ツールチップと入力欄（各 spec）・インストーラー版とランタイムの同梱（後で決める）。

## Boundary Candidates
- reactor のスレッドと寿命（起動・停止・主スレッドが塞がった間）。
- 橋（仕事を送る・結果を返す・スレッドをまたぐ値の持ち方）。
- XAML の土台の窓と WinUI3 の束縛。
- ランタイムの在否と、無いときの道。

## Out of Boundary
- メニューに何を並べるか（`crates/areka/src/menu/plan.rs`）と、押した後に何をするか（`menu/*_frame.rs`）。
- SHIORI・イベント・設定の値（sylphya）。
- windows-rs のフォーク（問い 11 は比べの見積もりだけ）。

## Upstream / Downstream
- **Upstream**: ✅ `windows-rs-migration`（着地済み）。働きの上で待つものは無い。
- **Downstream**: `reactor-popup-menu`・`reactor-settings-window`・`tasktray-icon`（トレイは `areka-reactor` に住む）・`shell-tooltip`・`balloon-link-hover`・`inputbox-user-input`・`balloon-communicatebox`（フライアウトは `areka-reactor` に集める）・`readme-viewer`・`backlog-viewer`・`fullscreen-consent` の確認のダイアログ・`script-impact-tiers` の同意の窓。

## Existing Spec Touchpoints
- **Extends**: なし（新しいクレート）。
- **Adjacent**: 完了 `windows-rs-migration`（束縛の境界＝reactor とは束縛を共有せず、生の `HWND` と `IUnknown` で渡す）。先進坑 `pilot-reactor-popup`（この spec と `reactor-popup-menu` へ畳んで取り下げ）。

## Constraints
- 外部クレートはフォークも `[patch]` もせず、そのまま使う。依存を足すのは既定の道（開発者の決め・ためらわない）。`Cargo.lock` を触るのでウェーブの 1 席の順に従う。
- 失敗は黙らない（`error!` と記録）・メッセージボックスは使わない・失敗は emo2 の台詞で伝える。
- 終了経路は正規の形（止める順を決め、待ちに上限を置く）。1 フレーム遅らせる解は取らない。
- 画面の操作と窓を出す確かめは排他テストの机を取って行う。生成物・検体は `target\` の下だけ。
- UI スレッドを塞がない（reactor の起動・ランタイムの確かめが主スレッドの起動を遅らせない形）。

## 2026-12-09 棚卸54の起票の見積もり
- **触るファイル**: 新しい `crates/areka-reactor/`（`Cargo.toml`・`src/lib.rs`・スレッドと寿命・橋・土台の窓・束縛の生成〔`build.rs` か束縛の生成の道具〕・兄弟のテスト）・ルートの `Cargo.toml`（`windows-reactor` ほかを workspace の依存へ）・`Cargo.lock`・`crates/areka/Cargo.toml`・`crates/areka/src/main.rs`（起動と `finish_after_run` の降ろす順）・`crates/areka/src/thread_roles.rs`（reactor のスレッドの役割名）・告知の台詞（`crates/areka-session/src/` の告知の並び）・`THIRD-PARTY-NOTICES.md`・`about.toml`／`deny.toml`（ライセンスの監査）・配布の検査 `tools/package.ps1`（同梱物が変わるときだけ）。
- **規模**: 16〜22 タスク（上限 30 の内）。
- **先に要るもの**: 無し（✅ `windows-rs-migration` 着地済み）。windows-reactor の列の先頭。
- **優先度の区分**: A（開発者の決め「暫定でGO」・メニューから行く設定画面から始める）。
- **要件定義のモデル**: Fable（基準＝クレートをまたぐ新しい境界と、新しいスレッドの約束〔2 本目の UI スレッド・主スレッドとの橋・終了の順〕で、先例が無い）。
- **議題**（先進坑の問い 6〜12 を引き継ぐ）:
  1. **スレッド**: `wintf` の主スレッド（bevy の ECS・`wintf-winmsg-executor`・システム側の DispatcherQueue）と reactor のスレッドの同居。主スレッドが塞がった間の動き。起動と終了（reactor のスレッドを止める順・終了経路は正規の形）。通知アイコンも窓も宣言しないときに reactor を生かし続けられるか（先進坑は通知アイコンで生かした）。
  2. **重さ**: 起動の時間・常駐のメモリ・最初の 1 回の遅れ・配布物の大きさ。最初に使うまで reactor を起こさない形が要るか。
  3. **ランタイムの配布**: zip は Windows App Runtime（2.6.4 以上）を同梱しない＝無い機械は本当にある。reactor 自身が出すメッセージボックスを避ける形・在否の確かめ方・無いときの台詞・arm64。インストーラー版（winget の名乗り `Areka.Areka`）で同梱するか別配布にするかは流れを見て後で決める（winget の登録に掛かる）＝ここでは決めない。
  4. **winmd の出どころ**: WinUI の winmd は crates.io に無い（先進坑は上流のリポジトリの `crates/tools/reactor-metadata/winmd` を使った）。NuGet か上流のリポジトリか・生成した束縛をコミットするか・ライセンス。
  5. **上流との付き合い**: reactor の非公開の作りに頼る所（`Application::create` が UI スレッドで呼ばれること・XAML の Application が先に作られていること）・次の版で壊れうる所。reactor を使わずに XAML の土台を自分で立てる形（`Application` の合成が要る）との比べ。
  6. **フォークとの比べ**: 同じことをフォークでするときに足す行と、持ち続ける手間（reactor は約 73,000 行のプレビューで、2026 年 11 月だけで 61 コミット）。見積もりだけ。
  7. **上流へ返す事実**: issue 5403 に書ける実アプリでの結果（書くのは開発者の承認の後）。
  8. 土台を確かめる最小の消費者を何にするか（例: 項目 1 つのフライアウトを開いて閉じる・本番の画面には出さない）。
