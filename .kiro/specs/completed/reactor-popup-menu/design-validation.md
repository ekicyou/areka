# 設計の検証: reactor-popup-menu

- 対象: `design.md`（686 行）・`requirements.md`（要件 1〜9・仮定 A1〜A6）・`research.md`・`brief.md`
- 突き合わせたコード: `crates/areka-reactor/src/{api.rs, foundation.rs, reactor_thread/{menu.rs, host.rs, mod.rs}}`・`crates/tool-bindings/src/areka-reactor.txt`・`crates/tool-bindings/winmd/winui/Microsoft.UI.Xaml.winmd`・`crates/areka/src/menu/{trigger.rs, mod.rs, plan.rs, shortcut.rs, *_frame.rs}`・`crates/areka/src/reactor/{mod.rs, desk.rs}`・`crates/areka-input/src/lib.rs`・`crates/real-run-kit/src/launch.rs`・上流 `windows-reactor` 0.101.0 の `native/transient_menu.rs`
- 進め方: 対話なし（下請けの走り）。判定は分析 → 重い指摘 → 良い点 → GO／NO-GO。

## 設計の検証のまとめ

境界（`areka-reactor` は描くだけ・`&` の読み解きは本体・Win32 のメニューは手を入れない逃げ道）、土台の約束（送った仕事 1 つに結果 1 回・`PendingOutcome::take`・`areka_actor::delivered()` で主スレッドの刻みが起きる）、表示中の印の寿命の作りは今のコードと合っており、要件 1〜9 は全部が部品と流れに割り当てられている。実機でしか分からない 11 点は P1〜P11 の表で枝つきに先送りされ、決定論テストで固定する分岐（`route`・`outcome_step`・`describe`・`parse_label`・門）も純粋な関数に切り出されている。重い指摘は 2 件で、どちらも設計の形を壊さずに直せる。

## 重い指摘

### 🔴 重い指摘 1: キーボードの確かめ（P1）の外れたときの枝が、土台の窓の作りの違いを見ていない

- **懸念**: 設計は「上流と同じ前面の取り方」（`SetForegroundWindow(host)` → `ShowAt`）を採り、`XamlHost` は「生成の作りは変えない」とする。しかし今の土台の窓は `WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST`（`host.rs` の `HostWindow::create`）で、手本の上流 `transient_menu.rs` の窓は `WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` だけ（`NOACTIVATE`・`TRANSPARENT` が無い）。上流で働く道が、そのまま areka の窓で働く根拠は無い。P1 の外れたときの枝は `FlyoutShowOptions{ShowMode=Standard}` だけで、その次は「開発者に戻す（要件 4.3・4.5）」になっている。
- **影響**: キー（4.3・4.5）・アクセスキー（2.5）・別のアプリへ移ったときの閉じ（4.4、WinUI3 の軽い閉じは窓の非活性化に頼る）が一度に外れうる。その場合、直す手が残っているのに要件の見直しへ進んでしまう。
- **提案**: P1 の表の枝に順に足す: ⑴ メニューを開いている間だけ土台の窓から `WS_EX_NOACTIVATE`（と `WS_EX_TRANSPARENT`）を外し、閉じたら戻す（`SetWindowLongPtrW`・`GWL_EXSTYLE`）か、作りごと上流の形にそろえる（`reactor_real_run.rs` の `cycle`・`pick`・`block` を確かめ直す）、⑵ XAML の島へフォーカスを移す（土台の窓への `SetFocus`、または `DesktopWindowXamlSource::NavigateFocus`）。要るときだけ足す束縛の名前に `SetWindowLongPtrW`・`GetWindowLongPtrW`・`GWL_EXSTYLE`・`SetFocus`・`IDesktopWindowXamlSource::NavigateFocus` を加え、P1 で外れたとき「開発者に戻す」の前にこれらを試す、と書く。
- **追跡**: 要件 2.5・4.3・4.4・4.5、仮定 A4
- **根拠**: design.md「MenuPart」の Responsibilities（開く順）・「XamlHost」（生成の作りは変えない）・「実装の最初の確かめ（P1〜P11）」の P1・P3・P4 の行・「束縛に足す名前」

### 🔴 重い指摘 2: 「起動中」に開く仕事を送った時点で入力の門を閉じると、メニューが見えないままキャラクターが最長 10 秒反応しない

- **懸念**: `begin` は道が `WinUi`（起動中を含む）なら、仕事を送った時点で `hold::engage()` を取る。起動中は画面に何も出ないまま、`START_LIMIT`（10 秒）までキャラクターへの押し・移動・ホイール・近道のキーが全部捨てられる（設計の Risks と OPEN QUESTION 2 が認めている）。要件 4.2 の門は「右クリックメニューが**開いているあいだ**」の約束で、見えない間まで止める根拠は要件に無い。5.1（メニューを開いてもゴーストが止まらない）の趣旨にも反する。
- **影響**: 起動の直後（利用者がいちばん触る時）に、何も出ないうえにキャラクターが反応しなくなる。記録は `trace!` の `mouse_held_by_menu` だけなので、壊れたように見える。
- **提案**: 門を取る時点を「土台が『使える』の状態で仕事を送ったとき」に限る。起動中に送ったときは `OpenMenu` に門を持たせず、`poll_menu_outcome` が毎刻み土台の状態を見て「使える」へ移った刻みで `hold::engage()` を取る（`Unavailable` になったら門を取らずに Win32 へ移る）。この分岐は `OutcomeSource::Fake` と状態の差し替えで決定論テストに入れられる（「起動中は門が開いている・使えるに移った刻みで閉じる」）。OPEN QUESTION 2 の仮定はこの形に置き換える。
- **追跡**: 要件 4.2・5.1・6.2、仮定 A3
- **根拠**: design.md「ReactorShow」の `begin`・Implementation Notes の Risks、「設計討議へ渡す仮定」の 2

## 良い点

1. **非同期の道と同期の道の分け方が今の作りを壊さない**: `finish` を `record_result`（記録）と `act`（動作）に分け、WinUI3 の道は系で結果を汲み、Win32 の道は今の `run_show` のまま使う。記録の語・水準・`InFlightGuard` の `Drop` だけが旗を降ろす作り・テストの差し替え口（`to_screen` と同じ形の `spawn_win32`）がそのまま残る。戻し方も「`route` が `Win32` を返すだけ」と一行で言える。`act` を系の中で呼ぶことになるが、今の動作（切替の要求・終了の要求・書庫／フォルダ選びは別スレッド）はどれも World へ要求を積むだけで、刻みの中で呼んでも塞がないことをコードで確かめた。
2. **実機でしか分からない点の扱いが具体的**: P1〜P11 のそれぞれに「既定の見込み」と「外れたときの枝」と「要件へ戻る点」があり、最初のタスクで語彙・組み立て・筋書き `probe` を先に作って 10 分の内の走りで決める順になっている。子の areka の既定が `AREKA_REACTOR_RUNTIME=absent`（`real-run-kit` の `launch.rs`）なので、今の `ghost_call_real_run.rs` が Win32 のメニューを読んで緑のまま残るという主張もコードと合う。

## 軽い指摘（設計の討議か実装で直せばよいもの）

- **束縛の名前**: winmd に `IMenuFlyoutSubItemFactory` は無い（`IMenuFlyoutSeparatorFactory`・`IToggleMenuFlyoutItemFactory`・`IMenuFlyoutItemFactory` は在る）。`MenuFlyoutSubItem` は既定の作り方だけなので、指示書の `MenuFlyoutSubItem::CreateInstance` はそのままでは通らない見込み。`tool-bindings` の実行で正しい綴りに直す。
- **テーマの外れたときの枝（P7）**: 「当て先をメニューの木の各項目へ」では `MenuFlyoutPresenter` の背景に色が乗らない。外れたら、先に XAML の源の中身の根（`root` の `Grid`）へ当てるか、`MenuFlyoutPresenterStyle` で当てる枝を置く。
- **`menu_shown` の 2 行**: 逃げたときは `via=winui3` と `via=win32` の `menu_shown` が 1 回の右クリックで 2 行出る（OPEN QUESTION 3）。今の記録を読む道具は無い（`menu_shown` を数えるのは `trigger.rs` の試験だけ）ので害は小さいが、要件 7.1「同じ意味の場面で同じ語」との読み合わせを討議で確かめる。
- **8.5 の守り方**: `OpenMenu` と `act` と `poll_menu_outcome` の窓の見張りは `MenuRequest` の `entity`・`hwnd` を必ず読む。型を広げるのは `tasktray-icon` の持ち物（要件の境界のとおり）なので今は使い方の決めで足りるが、`tasktray-icon` が `reactor_show.rs` の中まで直すことになる点を Revalidation Triggers に書き足すとよい。

## 最終の判定

- **判定: GO**
- **理由**: 境界・依存の向き・土台の約束はコードと合い、要件は全部が割り当てられている。重い指摘 2 件はどちらも局所の手直し（P1 の枝の追加・門を取る時点の変更）で済み、設計の形を変えない。
- **次の段**: 設計の討議（`kiro-design-discussion`）で重い指摘 1・2 を議題にして design.md に反映し、軽い指摘は討議か実装の最初のタスクで片付ける。その後 `/kiro-spec-tasks reactor-popup-menu`。
