# Brief: pilot-reactor-popup

> 起票: 2026-12-01（`/kiro-discovery`）。**先進坑**（使い捨て・成果物は知見・判定は開発者が下す。規律の正本は `.kiro/steering/two-tunnel.md`）。区分 A。

## Problem
windows-reactor 0.101.0 には、画面の座標を指定してメニュー・ツールチップ・フライアウトを出す公開の口が無い（`show_menu_at` は公開の前に外された。上流の issue 5367 は 5403 へ移って open。`show_menu(point, Menu)` は並びの後ろのほうで、ツールチップとフライアウトは具体例を待つ段）。areka のメニューやツールチップは、reactor の知らない透過の窓の横に座標で出すので、この口が要る。

開発者の問いは「上流を待つか・windows-rs をフォークするか・フォークせずに組むか」。windows-reactor 待ちの spec 群は、この答えが無いと動けない。

## Current State
2026-12-01 の試し（使い捨てのコードで、残していない）。**フォークも `[patch]` もせず、crates.io の 0.101.0 だけで出せた。**

- 形: `windows-reactor`・`windows-bindgen`・`windows-window`（どれも `=0.101.0`）。`Microsoft.UI.Xaml` の型は、WinUI の winmd から自分用の束縛（`.full().modules()`）を作って呼んだ。reactor の中の束縛は使っていない。
- スレッド: 主スレッドはシステム側の `Windows.UI.Composition`（Compositor と窓の target）と自前の窓。**reactor は 2 本目のスレッドで `App::run_application` を走らせた**（起動まで 65 ms）。窓は出さず、通知アイコンだけを宣言した。
- 入口: `Application::create`（公開のトレイト・reactor の UI スレッドで呼ばれる）の中で `Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread` を取り、以後は主スレッドから `TryEnqueue` で仕事を送った。
- 出し方: 2×2 px の `WS_EX_NOACTIVATE` の layered の窓に `DesktopWindowXamlSource` を載せ、`MenuFlyout.ShowAt` と `Flyout.ShowAtWithOptions`（`ShowMode=Transient`）を呼んだ。上流の `transient_menu.rs`（395 行）と同じ考え方。
- 結果（Windows 11・x64・Windows App Runtime 2.6.4 以降が入った機械・debug）:
  - メニュー: (700,400) に置くと、ポップアップの窓が (680,406)-(912,582) に出た（影の余白を含む）。隠せた。
  - ツールチップの形のフライアウト: (900,600) に置くと (880,606)-(1165,750) に出た。
  - どちらも、開いている間に前面の窓は変わらなかった。
  - フライアウトを出しては隠すのを 20 回: 20 回とも開き、開くまで最長 16 ms。
- 束縛の作りで分かったこと: `.full()` では、排他のインターフェース（`IFlyoutBase` ほか）でなくクラス（`FlyoutBase`）の側にメソッドが出る。`UIElementCollection` は `Append` を使うなら名指しが要る。イベントの受け手は `Send + Sync + 'static` を求める（スレッド固有の値は `thread_local` などで持つ）。

**確かめていないこと**（窓の座標とイベントだけを見ており、画面の絵と操作は見ていない）は、下の問いに挙げる。

## Desired Outcome
開発者が、次のどれで行くかを判定できる材料がそろっている: ⑴ フォークせず自前の土台で組む ⑵ 上流の `show_menu` を待つ ⑶ フォークする。windows-reactor 待ちの spec のうち、判定で動けるものと動けないものが分かる。

## Approach
独立の小さなワークスペース（自分の `[workspace]` と `Cargo.lock`）で掘る。形は `pilot-windows-rs-next` と同じ。本線の `windows` 0.62 と混ざらないので、`windows-rs-migration` を待たずに始められる。上の試しで通った縦の 1 本を掘り直し、次の問いに答える。

### 問い
1. **操作**: メニューの項目を押せるか。外を押す・Esc・別のアプリへ移るで閉じるか。`WS_EX_NOACTIVATE` の土台でキーボード（上下・Enter・Shift+F10）が効くか。効かないなら、前面を取る形でのやり取り（閉じた後に元の窓へ戻るか）。
2. **見た目**: 実の画面で、暗い色・高 DPI・DPI の違う複数の画面・画面の端・タスクバーの上で正しく出るか。角と影と透過。
3. **重なりの順**: 常に手前の窓・透過の窓（`WS_EX_LAYERED` でない WUC の窓）との上下。
4. **ツールチップ**: `Flyout` と `ToolTip` と `Popup` のどれが向くか。フォーカスを取らず、マウスを乗せたまま出し入れできるか。語の矩形を避けて置けるか（`FlyoutShowOptions` の位置と除外の矩形）。カーソルの下に窓が来てマウスの出入りが乱れないか。待ちカーソルが一瞬出る上流の件（issue 5208）の度合い。
5. **入れ子と中身**: サブメニュー・チェック・アイコン・アクセスキー。今の areka のメニュー（`menu/plan.rs`）が使う物を自前の束縛で組めるか。
6. **スレッド**: `wintf` の主スレッド（bevy の ECS・`wintf-winmsg-executor`・システム側の DispatcherQueue）と、reactor のスレッドの同居。主スレッドが塞がった間の動き。起動と終了（reactor のスレッドを止める順・終了経路は正規の形）。通知アイコンも窓も宣言しないときに reactor を生かし続けられるか（上の試しは通知アイコンで生かした）。
7. **重さ**: 起動の時間・常駐のメモリ・最初の 1 回の遅れ・配布物の大きさ。メニューを開くまで reactor を起こさない形が要るか。
8. **ランタイムの配布**: Windows App Runtime（2.6.4 以上）が無い機械での振る舞い（reactor 自身がメッセージボックスを出す）と、それを避けられるか。自己完結の形（`windows-reactor-setup`）・今の zip の配布との折り合い・arm64。
9. **winmd の出どころ**: 束縛を作るための WinUI の winmd は crates.io に無い（試しは上流のリポジトリの `crates/tools/reactor-metadata/winmd` を使った）。NuGet か上流のリポジトリか、生成した束縛をコミットするか。ライセンス。
10. **上流との付き合い**: reactor の非公開の作りに頼る所はどこか（`Application::create` が UI スレッドで呼ばれること・XAML の Application が先に作られていること）。次の版で壊れうる所。reactor を使わずに XAML の土台を自分で立てる形（`Application` の合成が要る）と比べる。
11. **フォークとの比べ**: 同じことをフォークでするときに足す行と、持ち続ける手間（reactor は約 73,000 行のプレビューで、2026 年 11 月だけで 61 コミット）。
12. **上流へ返す事実**: 5403 に書ける、実アプリでの結果（書くのは開発者の承認の後）。

## Scope
- **In**: 上の問いに答える使い捨てのコードと一次記録（`README.md`）。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- 土台（reactor のスレッド・XAML の土台の窓・束縛）。
- メニュー。
- ツールチップとフライアウト。
- ランタイムの配布と重さ。

## Out of Boundary
- 本線の `areka`・`wintf` に reactor を入れること。
- `windows-rs-migration`（本線の 0.101 への移行）。
- 設定画面・入力欄・タスクトレイを作ること（待っている各 spec）。
- windows-rs のフォークを作ること（問い 11 は見積もりだけ）。

## Upstream / Downstream
- **Upstream**: なし（本線のクレートを借りずに始められる。問い 6 で `wintf` を借りるなら、新旧の `windows-core` が同じ木に並ぶ形＝`pilot-windows-rs-next` で通っている）。
- **Downstream**: windows-reactor 待ちの spec 群。本線で使うのは `windows-rs-migration` の後。

## Existing Spec Touchpoints
- **Extends**: なし。
- **Adjacent**: `windows-rs-migration`（束縛の境界の決め＝reactor とは束縛を共有せず、生の `HWND` と `IUnknown` で渡す）。`shell-tooltip`・`balloon-link-hover`・`popup-menu-shell-look`・`tasktray-icon` ほか（判定の後に見直す）。

## Constraints
- 外部クレートはフォークも `[patch]` もせず、そのまま使う（フォークは、この先進坑の判定が「組めない」で、かつ上流が断ったときにだけ考え直す）。
- 画面の操作と窓を出す確かめは、排他テストの机を取って行う。
- 生成物・検体は `target\` の下だけ。
- **優先度**: 区分 A。ほかの spec と触るファイルが重ならない。
