# ギャップ分析: desktop-change-events

- 調べた時点: 2026-12-30・`f0ab330`。
- この環境は Linux で、Windows の組み立て・テスト・実測はしていない。確かめていない事には **未確認** と書く。
- 「前の 2 本」は `os-state-events`（以下 **OSE**）と `system-property-values`（以下 **SPV**）を指す。どちらもタスク分解まで承認済みで、コードは無い（`crates/` に `system_env`・`NoticeDesk`・`os_events`・`seat_broadcast`・`BootHooks` は 0 件）。
- 本書は案と材料を並べる。決めるのは要件の話し合いと設計の段である。

## 1. まとめ

- **送る道と受ける窓は前の 2 本が計画している**。本 spec が一から作るのは、機器の知らせの全部・知らせのまとめ方・3 種の変化の判定・起動の 3 つの知らせである。
- **壁紙の読みは足りない**。SPV の計画の `WallpaperReading` には、きっかけの手がかり・画像の中身が替わった印・モニターを見分ける名前が無い。読み終わりを知らせる口も無い。
- **いちばん大きい不確かさは、Windows 11 の壁紙の知らせである**。設定の画面で壁紙だけを替えても `WM_SETTINGCHANGE` が届かないという報告が在る（5.2 節）。areka の対象は Windows 11 以降なので、当たれば本 spec と SPV の両方の設計が変わる。
- **機器の値は知らせの窓の手続きの中で読めない**。別のスレッドで読み、起動の時点から控えておく仕組みが要る。
- 規模は 22〜25 タスク（L）の見込みで、上限の 30 には収まる。`brief.md` の 10〜14 は超える。機器を切り出すと 16〜18 と 7〜9 に分かれる。

## 2. 今のコードに在るもの

| 物 | 場所 | 本 spec との関わり |
|---|---|---|
| イベントを 1 体へ送る依頼 `KanadeMsg::RaiseEvent`（GET と NOTIFY を選べる） | `crates/areka-kanade/src/msg.rs:305` | OSE の `broadcast` がこれを使う。kanade の受け付けは変えずに済む |
| 送ってよい名前の表 | `crates/areka-kanade/src/schedule/events_allowed.rs`（200 行） | 末尾に 5 語を足す |
| 起きているゴーストの全員へ GET で送る `send_get_to_all` | `crates/areka-session/src/other_ghost_notice.rs` | `OnOSNotification` 用に既に在る。NOTIFY・1 つの変化を束ねた送り・受け取りは無いので、OSE の `seat_broadcast` の代わりにはならない |
| 起動の途中かの読み口 `ghost_swap::is_booting` | `crates/areka-session/src/ghost_swap/mod.rs:107` | 実装済み。OSE が「無ければ先に作る」とした物 |
| モニター 1 枚の読み（矩形・作業領域・主の画面か・色深度） | `crates/areka-session/src/ghost_session_scope_monitor.rs` の `os_monitor_of_rect`・`MonitorReading` | SPV がこの芯を `system_env` へ移す |
| 起動の相 | `crates/areka-kanade/src/schedule/boot.rs`（`BootInit` → `BootPrefetch`） | OSE が `BootBattery` を足す。本 spec はその次に足す |
| `WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE` の腕 | `crates/wintf/src/ecs/window_proc/lifecycle.rs:182`・`:218` | **使わない**。ゴーストの窓の数だけ届き、窓が無い間は届かない。作業領域だけの変化でも同じ印が立つ |

拡大率を替えると `WM_SETTINGCHANGE` と `WM_DISPLAYCHANGE` が届くことは、`tasktray-icon` が実機で確かめている（`tasktray-icon-animation` の `brief.md`・`crates/areka-reactor/src/reactor_thread/receiver.rs:219`）。だから `WM_DISPLAYCHANGE` が届いたことだけでは、要件 3.4 の「拡大率だけなら送らない」を守れない。前の値と比べる必要が在る。

`crates/` に 0 件のもの: `WM_DEVICECHANGE`・`RegisterDeviceNotification`・`IDesktopWallpaper`・`SHAppBarMessage`・本 spec の 5 つのイベントの送信。

## 3. 前の 2 本の計画の部品

### 3.1 OS の知らせの窓の持ち主

**SPV が持つ**。専用のスレッド `system-notify` が、`wintf::executor` の `WindowType::TopLevel` で見えない最上位の窓を 1 つ作る（SPV `design.md`「スレッドの構成」「知らせ」・タスク 5.2・`system_env/os/notify.rs`）。

OSE は窓を作らず、同じ窓に登録を 4 つと出口 `NoticeOutlet` を足す（OSE「向こうの設計に足すこと」）。本 spec も窓を作らない。

### 3.2 そのまま使う物

| 部品 | 予定の場所 | 使い方 | 変わると壊れる所 |
|---|---|---|---|
| `seat_broadcast::broadcast(world, change: &[SeatEvent], receipts)` | `crates/areka-session/src/seat_broadcast.rs`（OSE 2.2） | 1 つの変化を全部の席へ配る。`OnDisplayChange` と `OnDisplayChangeEx` は 1 つの `change` に並べる | 席ごとに順番待ちを 1 回だけ見る決まりが変わると、1.4・3.3 |
| `NoticeOutlet`・`NoticeOutletSlot` | `system_env/notice.rs`（OSE 2.3） | 状態を書いた後に知らせを受け取る | 渡す時点が状態の書き込みより前になると、1.6 |
| `OsEventOutlet` の 1 本の列 `Stamped`・`TickWaker` | `os_events/outlet.rs`・`os_events.rs`（OSE 3.5） | 届いた時刻つきで UI スレッドへ渡す。まとまりの期限で起こす | 時刻が落ちると、まとまりの判定（2.1）が UI スレッドの遅れで変わる |
| `SleepGate` | `os_events/sleep.rs`（OSE 5.1） | 復帰の種類を待つ間、知らせを並べる | 待たせた知らせの順が変わると、2.5・2.6 |
| `app_ending` の後に列を捨てる決まり | `os_events.rs` の系（OSE 3.5） | 7.8・7.9 | 本 spec の待ちも同じ系に置かないと、別に片付けが要る |
| `InstantPort::monitors() -> Vec<MonitorRow>` | `system_env/port.rs`・`os/monitor.rs`（SPV 2.1・3.4） | 矩形・作業領域・主の画面・色深度・並び | 並びか「読めない 1 枚は `None` で席を残す」決まりが変わると、1.7 |
| `QueryLane`・`Slot`・`SlowPort::enter` | `system_env/lane.rs`・`store.rs`（SPV 2.2・2.3） | 壁紙と機器の遅れうる読み | 「重ねない・待たない」が崩れると、7.4 |
| 60 秒ごとの登録の立て直し | `system_env/sampler.rs`（SPV 5.6） | 機器の登録も同じ一覧に入れる | 7.1・7.2 |
| `PrivateText` | `system_env/port.rs`（SPV 2.1） | 壁紙のパス・機器の名前とパス | 7.6 |
| `BootHooks` | `crates/areka-ghost/src/runtime_gate.rs`（SPV 2.8・OSE 4.2） | 起動の値の源を kanade へ渡す | 6.1 |
| `FakeOs` | `system_env/fake_test_support.rs`（SPV 2.1） | 偽の値と失敗 | 9.1〜9.5 |

### 3.3 広げる物

| # | 部品 | 足りないこと | 要件 |
|---|---|---|---|
| E1 | `OsNotice` と `os/notify.rs` の腕 | `WM_DISPLAYCHANGE` は `OsNotice::Wallpaper` に写るだけで、モニターの変化として区別できない。変種を足し、壁紙の測り直しの頼みは残す | 3.1・3.2 |
| E2 | `OsEventOutlet::forward` の通す一覧 | 壁紙の知らせでは tick を起こさない、と決めている。`outlet_tests` にも「壁紙の知らせで起こさない」が在り、**直す必要が在る** | 5.1 |
| E3 | 壁紙の列の仕事 | **読み終わりを UI スレッドへ知らせる口が無い**。`on_notice` が `forward` を呼ぶ時点では、`Slot` の壁紙はまだ古い。「状態を書いてから渡す」決まりは、列で読む壁紙には成り立たない | 1.6・5.1 |
| E4 | `WallpaperReading { position, color, per_monitor }` | きっかけの手がかり（スライドショー・スポットライト・テーマ）、画像が替わった印、モニターの名前が無い | 5.2〜5.7・5.13 |
| E5 | `Slot` | 読みに失敗すると前の値を捨てる。「最後に知った値」と直前のパスは、本 spec が別に控える | 3.9・5.9 |
| E6 | `Registration` | 機器の登録が無い。窓そのものを作り直したことを知らせる種類も無いので、登録の要らないモニターと壁紙は、途切れたことが分からない | 7.1・7.2 |
| E7 | `OsTracker`・`SleepGate` | 待たせた知らせを本 spec の判定へ渡す所が無い。`SleepGate` を通った後の `Passed::Notice` に腕を足す | 2.5・2.6 |
| E8 | `broadcast` | いつも全部の席へ配る。起動に間に合わなかった `init` を **1 体だけ** へ送る口と、まだ `init` を受けていない席を `update` から外す条件が無い | 6.4 |
| E9 | `KanadeConfig::boot_battery`・`BootHooks::boot_battery` | 電池の 4 つの文字列だけを返す型で、イベントの列を運べない | 6.1〜6.3 |
| E10 | `SlowPort`・`LaneKind`・`EnvStore` | 機器の読みと控えが無い | 4.3〜4.6 |

OSE のコードの作り方で気を付けるのは E2・E7・E9 の 3 つである。どれも、OSE の実装の後に本 spec が直せる大きさで、OSE の要件は変わらない。

### 3.4 SPV の読みで Reference を埋められるか

| イベント | Reference | 取れるか |
|---|---|---|
| `OnDisplayChange` | 0 色深度・1 幅・2 高さ | **取れる**。`MonitorReading::{bpp, rect}` の主の画面 |
| `OnDisplayChangeEx` | 左・上・右・下・色深度・主の画面か | **取れる** |
| 同上 | タスクバーの位置・区切りの座標 | **そのままは無い**。`rect` と `work` の差から求めるか、OS に別に聞く（5.3 節） |
| `OnDesktopWallpaperChange` | 2 今のパス・4 表示スタイル・5 背景色・6 以降 | **取れる**。6 以降は矩形の突き合わせが要る |
| 同上 | 1 きっかけ | **無い**（5.2 節） |
| 同上 | 3 直前のパス | **無い**。本 spec が控える |
| `OnDeviceArrival`・`OnDeviceRemove` | 4 項目 | **全部無い** |

## 4. 要件と、足りないもの

「前」は前の 2 本の計画に在る、「足」は前の計画を広げる、「新」は本 spec が作る、「不明」は測らないと決まらない、「制約」は守る決まりを表す。

| 要件 | 使う物 | 差 |
|---|---|---|
| 1.1〜1.5 | `broadcast`・`RaiseEvent` | 前。5 語の許可だけ足す |
| 1.6 | `NoticeOutlet`・`Slot` | モニターは前。壁紙は足（E3） |
| 1.7 | `monitors()` の並び・壁紙の矩形の突き合わせ | 前。読めない 1 枚の扱いは要件に無い（8 節の 3） |
| 2.1〜2.3 | `Stamped` の時刻・`TickWaker` | 新（1 秒・3 秒のまとめ） |
| 2.4 | `OsTracker` の初めの値の扱い | 新。壁紙は起動の時点では読み終えていない |
| 2.5・2.6 | `SleepGate` | 足（E7）。機器の差し引きは新 |
| 3.1〜3.6・3.9・3.10 | `monitors()` | 新（比べる関数と文字の組み立て） |
| 3.7・3.8 | `rect` と `work` | 新・不明（M3） |
| 4.1〜4.8 | なし | 新・不明（M4・M5） |
| 5.1 | 壁紙の列・`WM_SETTINGCHANGE` | 足・**不明**（5.2 節） |
| 5.2 | なし | 足（E4）・不明（M8） |
| 5.3〜5.7 | なし | 足（E4）・不明（M6） |
| 5.8 | — | 該当なし（`self` を作らない） |
| 5.9〜5.12 | `WallpaperReading` | 足・新（組み立て） |
| 5.13・5.14 | `per_monitor` の矩形 | 足（E4 のモニターの名前） |
| 6.1〜6.3・6.5・6.6 | `BootBattery`・`BootHooks` | 足（E9）・新（相） |
| 6.4 | なし | 新（E8） |
| 7.1・7.2 | 登録の立て直し | 足（E6） |
| 7.3 | SPV の `FailureLog` | 前。同じ失敗を 2 か所が警告しないようにする |
| 7.4 | `QueryLane` | 制約。窓の手続きでも UI スレッドでも、遅れうる読みをしない |
| 7.5 | — | 制約。5.2 節の知らせの決めに効く |
| 7.6・7.7 | `PrivateText`・`seat_event_sent` | 前 |
| 7.8・7.9 | `stop`・`app_ending` | 前。機器の登録を取り消しの一覧に足す |
| 8.1〜8.5 | 先進坑の先例 `pilot-other-window-watch` | 新（測る道具） |
| 9.1〜9.6 | `FakeOs`・2 席の支え | 新 |
| 9.7〜9.9 | 網羅台帳・§8 | 新。台帳に在るのは 4 行（`OnDesktopWallpaperChange` は無い） |

## 5. 外の API で分かったこと

「文書」は Microsoft の文書、「報告」は公式でない投稿、「知識」は出どころを確かめていない事を表す。

### 5.1 どの窓に何が届くか

| 知らせ | 見えない最上位の窓（SPV の計画） | message-only の窓 | 根拠 |
|---|---|---|---|
| `WM_SETTINGCHANGE`・`WM_THEMECHANGED`・`WM_SYSCOLORCHANGE` | 届く | 届かない | 文書（Window Features「does not receive broadcast messages」） |
| `WM_DISPLAYCHANGE` | 届く | 文書だけでは決まらない | 文書は「only sent to top-level windows. For all other windows it is posted」と書く。message-only に触れていないので未確認 |
| `WM_DEVICECHANGE` の `DBT_DEVNODES_CHANGED` | 登録なしで届く。どの機器かは分からない | 届かない | 文書（`DBT_DEVNODES_CHANGED`） |
| `WM_DEVICECHANGE` の検出と取り外し（ポート・ボリューム） | 登録なしで届く | 届かない | 文書（`RegisterDeviceNotificationW` の Remarks） |
| `WM_DEVICECHANGE` の検出と取り外し（USB などの機器） | `RegisterDeviceNotificationW` で登録すると届く | 登録は窓の取っ手を受ける。message-only に届くかは文書に無い（未確認） | 同上 |

- **SPV の窓は最上位なので、本 spec の知らせは全部この窓で受けられる**。message-only に替えると壊れる。
- 登録なしで届くボリュームとポートの知らせも同じ窓に来る。USB の機器だけを扱うなら、種類と機器のクラスの GUID で捨てる必要が在る。
- 文書は「機器の知らせはできるだけ速く処理し、待つ仕事は別のスレッドで行う」と求めている。

### 5.2 壁紙

**知らせが来ない疑い（報告）**: [Microsoft Q&A の投稿](https://learn.microsoft.com/answers/a/12585556)（2026-02）は、「Windows 11 の設定の画面で壁紙だけを替えると、最上位の窓にも `WM_SETTINGCHANGE` が届かない」と述べる（テーマごとの切り替えは対象から外して書いている）。回答者は `HKCU\Control Panel\Desktop` を `RegNotifyChangeKeyValue` で見張るよう勧め、公式の文書には無いと断っている。areka では未確認。

- areka の対象は Windows 11 以降である（`tech.md`）。当たれば、要件 5.1 の「10 秒以内」が知らせだけでは守れない。SPV の要件 18.4（10 秒で映す）も同じ理由で守れない。
- SPV の M16 が測るのはスライドショーのときの知らせだけで、設定の画面からの変更は挙げていない。M16 の「外れたら」は 5 秒の刻みで壁紙も頼む案である。
- `RegNotifyChangeKeyValue` は OS が知らせる仕組みなので、7.5 の「決まった間隔の調べを足さない」に反しない。

| 案 | 良い点 | 悪い点 |
|---|---|---|
| W1: `WM_SETTINGCHANGE` ほかの知らせだけ | 前の計画のまま | 報告が当たると動かない |
| W2: W1 に、レジストリの見張りを足す | 知らせで動く。SPV の値も新しくなる | 待つスレッドか待ち合わせの口が 1 つ増える。モニターごとの画像・スライドショーで書き換わるかは未確認 |
| W3: 5 秒の刻みに壁紙を足す | 確実。SPV の M16 の逃げ道と同じ | 要件 7.5 に反するか、解釈が要る。5 秒ごとに COM を呼ぶ |

**きっかけの手がかり**:

| きっかけ | 候補 | 確かさ |
|---|---|---|
| `slideshow` | `IDesktopWallpaper::GetStatus` の `DSS_SLIDESHOW`（設定されている）と `DSS_ENABLED`。リモートの接続では `DSS_DISABLED_BY_REMOTE_SESSION` | 文書に在る。自動送りか手で送ったかは分からない |
| `spotlight` | `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers` の `BackgroundType`、同じ `CurrentVersion` の下の `DesktopSpotlight\Settings` の `EnabledState` | 報告だけ（検索の要約で見た分で、[投稿](https://learn.microsoft.com/en-us/answers/a/1627500)の本文は読んでいない）。公式の値の表は見つからず、値の意味の説明も食い違っていた。壁紙の種類の列挙 `WallpaperKind`（単色 0・画像 1・スライドショー 2・スポットライト 3）は[文書に在る](https://learn.microsoft.com/windows/apps/develop/settings/settings-common#background)が、バックアップされた設定の形で、レジストリの値と同じかは未確認 |
| `theme` | `WM_THEMECHANGED`、または `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes` の `CurrentTheme` の変化 | 前者は文書に在るが、明暗の切り替えだけでも来るかは未確認。後者は知識。壁紙だけを替えても `CurrentTheme` が変わる疑いが在り、当たると `user` を `theme` と取り違える |
| `user` | 残り | ほかのアプリの変更と見分けられない（要件 5.7 が認めている） |

どの手がかりも、値の並び（前・後）で決める純粋な関数にできる。手がかりは壁紙の読みと同じ 1 回で採る。別々に採ると、切り替えの途中の組み合わせで誤る。

**画像の中身が替わった印（5.2）**: 同じパスのまま差し替わった場合は、ファイルの更新時刻と大きさか、中身のハッシュを比べる。更新時刻だけだと、同じ画像を選び直して OS がキャッシュを書き直したときにも送り、5.14 に反する。ハッシュは正しいが、大きい画像で読む時間が掛かる。どちらも `system-wallpaper` の列の中で読める。

**モニターの見分け（5.13）**: `per_monitor` の鍵は矩形で、解像度か並びが変わると、つながり続けているモニターの矩形も変わる。前後を対応づけるには、`GetMonitorDevicePathAt` が返す名前を `WallpaperReading` に足す。

### 5.3 タスクバーの位置

| 案 | 良い点 | 悪い点 |
|---|---|---|
| T1: `rect` と `work` の差から求める純粋な関数 | OS への問い合わせが増えない。全部のモニターで同じ決まり。テストしやすい。自動で隠すときは差が無く、要件 3.8 の `unknown,0` になる | ほかのアプリが作った帯（appbar）をタスクバーと取り違える。2 辺に差が在るときの決めが要る |
| T2: `SHAppBarMessage` | 主の画面の位置（`ABM_GETTASKBARPOS`）と、隠れている帯の辺（`ABM_GETAUTOHIDEBAREX`）が分かる | 主でないモニターの、隠れていないタスクバーは答えない（文書は「system taskbar」だけとする）。エクスプローラーが止まると待つおそれが在る（未確認） |
| T3: タスクバーの窓 `Shell_TrayWnd`・`Shell_SecondaryTrayWnd` の矩形 | モニターごとに分かる | 窓のクラスの名前は公開の約束でない |

**正典の例の食い違い**: 例 `0,0,1600,900,32,1,bottom,1560` は、高さが 900 なのに `bottom` の座標が 1560 である。1560 は幅 1600 から 40 を引いた値なので、下のタスクバーの作業領域の下端（860 のはず）ではない。例の誤りか、SSP の実際の値かは分からない。要件 3.7 は「作業領域の下端」と決めているが、測る項目（M1〜M9）に入っていない。

### 5.4 機器

| 案 | 良い点 | 悪い点 |
|---|---|---|
| D1: `RegisterDeviceNotificationW` で SPV の窓に受ける | 窓・立て直し・取り消しの作りがそのまま使える | 構造体 `DEV_BROADCAST_*` と `DBT_*` がメタデータに無く、手で書く。ポインターを読む `unsafe` が増える |
| D2: `CM_Register_Notification` の呼び戻し | 文書が Windows 8 以降で勧める。窓が要らない。型と定数がメタデータに在る。SPV の IP の知らせと同じ形 | 呼び戻しは OS のスレッドで走る。登録の取り消しと、呼び戻しが使う控えの寿命の保証が要る |

- **メタデータの確かめ**: `Cargo.lock` の版の `windows-default` 0.102.1 を取り寄せ、名前の文字を探した。在ったもの: `RegisterDeviceNotificationW`・`CM_Register_Notification`・`CM_NOTIFY_FILTER`・`CM_NOTIFY_EVENT_DATA`・`CM_Get_Device_Interface_ListW`・`CM_Get_DevNode_PropertyW`・`CM_Locate_DevNodeW`・`GUID_DEVINTERFACE_USB_DEVICE`・`DEVPKEY_Device_{FriendlyName,BusReportedDeviceDesc,Manufacturer,Class,ContainerId,RemovalPolicy}`・`WM_DEVICECHANGE`・`WM_THEMECHANGED`・`IDesktopWallpaper`・`DESKTOP_SLIDESHOW_STATE`・`RegNotifyChangeKeyValue`・`SHAppBarMessage`。**無かったもの: `DBT_*`・`DEV_BROADCAST_*`**。束縛の生成は試していない。
- **1 台を 1 回と数える**: USB の機器のクラス `GUID_DEVINTERFACE_USB_DEVICE` は、複数の機能を持つ機器でも 1 台に 1 つで、ハブは別のクラスになる（知識・M4 と一緒に測る）。当たれば、4.3 の「1 台に 1 つ」は重なりを除くだけで済む。
- **「タイプ」の中身**: 同じクラスで受けると、機器のクラスの名前はほとんどが `USB` になる見込みで、USB メモリかキーボードかを区別できない（知識・未確認）。M5 の仮の答え「機器のクラスの名前」は、作者の役に立たない値になりうる。
- **外れた機器の値（4.6）**: 外れた後に OS から値を読めるかは未確認。読めないと見て、つながっている機器の値を控える。起動の前からつながっていた機器のため、登録の後に一覧を 1 回読む。文書も、先に登録してから一覧を読む順を示し、その間につながった機器は両方に出ると書く。
- **名前が後から付く**: 初めて挿した機器は、ドライバーが入るまで表示用の名前が付かないことが在る（知識・未確認）。1 秒のまとまりの終わりに読んでも空になりうる。
- **復帰での見かけの抜き差し**: スリープで USB の機器が外れてつながり直すことが在る。2.6 が扱うのは復帰の種類を待つ間（最大 2 秒）だけで、その後のつながり直しは送られる。
- **USB でつながった内蔵の機器**: ノート PC のカメラや Bluetooth の受信機は、内蔵でも USB でつながっていることが多い（知識）。クラスだけでは外の機器と区別できない。候補は `DEVPKEY_Device_RemovalPolicy` か `DEVPKEY_Device_ContainerId` である。

## 6. 作り方の案

### 案 A: 前の 2 本の部品だけを広げる

`OsTracker` に 3 種の判定を直に足し、`NoticeDesk`・`WallpaperReading` を広げる。

- 良い点: 新しいファイルが少ない。
- 悪い点: `OsTracker` と `os_events` が、電源とデスクトップの 2 つの役目を持つ。1 つの判定の直しが OSE のテストへ波及する。

### 案 B: 知らせの列と系を別に作る

`desktop_events` が自分の列・自分の tick の系を持ち、`broadcast` だけを使う。

- 良い点: OSE のコードを直さない。
- 悪い点: 復帰の種類を待っているかを `SleepGate` から読む口が要る。列が 2 本になり、電源の知らせとデスクトップの知らせの順（1.1 の「起きた順」）を守れない。終わりの片付けも 2 つになる。

### 案 C: 受け口と列は広げ、判定は新しい区画に置く（すすめる案）

- 広げる: E1〜E10。知らせは OSE の 1 本の列と `SleepGate` を通す。
- 新しい区画（名前は仮）:

```
crates/areka-session/src/desktop_events.rs         # 入口。SleepGate を通った知らせを受け、変化の列を返す
crates/areka-session/src/desktop_events/
├── batch.rs       # 1 秒と 3 秒のまとめ（純粋・時刻は引数）
├── monitor.rs     # 画面の値の比べ・タスクバーの辺・Reference（純粋）
├── wallpaper.rs   # 壁紙の値の比べ・きっかけの決め・Reference（純粋）
├── device.rs      # 機器の控え・差し引き・Reference（純粋）
└── boot.rs        # 起動の値の源・席ごとの init 済みの印
crates/areka-session/src/system_env/os/device.rs   # 機器の登録・一覧・値の読み
```

- 良い点: 判定は偽の値だけで全部試せる。OSE の判定に触らない。順と片付けは 1 か所のまま。
- 悪い点: 前の 2 本のファイルを 10 か所ほど直す。

### 起動の 3 つの知らせの形

| 案 | 中身 | 良い点・悪い点 |
|---|---|---|
| K1 | イベントごとに相を 3 つ足す | `BootBattery` と同じ形。`phase_label`・`is_live_phase`・`dispatch_phase`・`awaits_reply` と、相を並べる 7 つほどのテストに 3 行ずつ増える |
| K2 | 相を 1 つ足し、イベントの列を順に送る | 相の一覧は 1 行ずつ。残りの列を相に持たせる。後の `OnTabletMode`・`OnDarkTheme` なども同じ相に乗る |
| K3 | OSE の `BootBattery` を、イベントの列を送る相に作り替える | 相も関数の欄も 1 つで済む。実装済みになった OSE の型とテストを直す |

起動ごとに SHIORI との往復が 3 回増える（OSE の 1 回と `capability` の 1 回に加えて）。起動の時間への影響は測っていない。

## 7. ほかの spec との重なり

実装のときの重なりである。文書だけのウェーブでは、触るのは自分の spec のフォルダだけなので重ならない。

### 7.1 本 spec が触る見込みのファイル

`crates/areka-kanade/src/`: `schedule/{events_allowed,events_tests,boot,types,mod}.rs`・`msg.rs`・`lib.rs`／`crates/areka-ghost/src/`: `runtime_gate.rs`・`runtime.rs`／`crates/areka-session/src/`: `lib.rs`・`ghost_session.rs`・`runtime_boot.rs`・`seat_broadcast.rs`・`os_events*`・`system_env/*`・新しい区画／`crates/tool-bindings/src/areka-session.system_env.txt` と生成物／`crates/pilot/Cargo.toml`・`pilot.dev.txt`／`doc/ukadoc-coverage/`・`doc/compat-architecture.md` §8

### 7.2 同じ文書だけのウェーブの spec

| spec | 重なるファイル | 度合い |
|---|---|---|
| `now-playing-events`（brief だけ） | `events_allowed.rs`・`events_tests.rs`・`areka-session` の `lib.rs`・`ghost_session.rs`（系の登録）・`tool-bindings` の指示書・`pilot`。`seat_broadcast.rs` は使うだけの見込み | 同じウェーブに置かない。どちらも OSE の後 |
| `sstp-receive`（brief だけ） | `msg.rs`。`OnSSTPBreak` を送るなら `events_allowed.rs`・`events_tests.rs`。`schedule/sstp.rs`・`areka-mcp` は触らない | 同じウェーブに置かない |
| `tasktray-icon-animation`（brief だけ） | ソースの重なりは見つからない（あちらは `areka-reactor`・アイコンの絵の読み）。同じ知らせを別の窓で受けるが、部品は分け合わない。台帳の別々の行だけ | 並べられる見込み。両方の設計で確かめ直す |
| `surface-restore-event`（**このウェーブではない**。タスク分解まで済み） | `events_allowed.rs`・`events_tests.rs`・`msg.rs`・`schedule/{types,mod}.rs`・`lib.rs`・`areka-ghost` の `runtime.rs`・`areka-session` の `ghost_session.rs`・`lib.rs` | 重なりがいちばん多い。同じウェーブに置かない |
| `tasktray-minimize`・`update-check-options` | 送ってよい名前の表（brief の書き方から） | 同じウェーブに置かない |
| `talk-fast-forward`・`sakura-embed-directive` | `msg.rs`・`schedule/mod.rs`・`runtime.rs` | 起動の相の形（6 節）しだい |
| `makoto-reload-directives`・`sakura-time-directives`・`sound-canon-tags` | `areka-ghost` の `runtime.rs`、`sound-canon-tags` は `areka-session` の `runtime_boot.rs` も | 数行。設計の後に確かめる |

残りの同じウェーブの spec は、brief に上のファイルの名前が無い。

### 7.3 ロードマップの次と、直列の列

> 今の形: `crate-tangle-interface` は着地済みで、待つ所は無い。

- C55 の `keyframe-definition`・`choice-marker-styling`・`nicxlive-rs` とは重ならない。
- **走っている `crate-tangle-interface`** は `areka-session`・`areka-ghost` を触り、続く `crate-tangle-tests-home`・`crate-tangle-src-folders` は置き場を動かす。本書のパスは、実装のときに古くなりうる。
- 本 spec は「kanade の進行」の列にあり、`os-state-events` の後である。同じ列で名前の表に行を足すのは、`shiori-capability-notify`・`dressup-change-events`・`minute-hour-events`・`os-state-events`・`tasktray-balloon`・`surface-restore-event`・`overlap-offscreen-events`・`ghost-communicate` である。
- `BootHooks` は `property-catalog-lists`・`dressup-change-events`・`ghost-communicate` の設計にも出てくる。先に作った側の形に欄を足す。
- `ukadoc-catalog-refresh` は台帳の全部の行を書き換えるので、同じウェーブに置かない。

### 7.4 行数

| ファイル | 今 | 見込み |
|---|---|---|
| `areka-ghost/src/runtime.rs` | **940** | 前の 2 本が見たとき（891）より増えている。残りは 60 行で、本 spec のほかに 5 本ほどが数行ずつ足す。着手のときに数え直す |
| `areka-kanade/src/schedule/mod.rs` | 831 | 相 1 つで 5〜10 行 |
| `areka-session/src/ghost_session.rs` | 792 | 数行 |
| `areka-kanade/src/msg.rs` | 770 | 欄と型で 10 行ほど |
| `areka-kanade/src/schedule/events_tests.rs` | 764 | 5 行 |
| `areka-session/src/seat_closing.rs` | 642 | 触らない（OSE が公開する） |
| `schedule/types.rs`・`boot.rs`・`events_allowed.rs` | 486・372・200 | 余裕が在る |
| `areka-session` の `runtime_boot.rs`・`other_ghost_notice.rs`・`lib.rs` | 264・163・184 | 余裕が在る |
| `areka-kanade/src/actor.rs`・`schedule/steady.rs` | 968・954 | **触らない**。触ると分割が先に要る |
| `system_env/port.rs`・`answer.rs` | 計画で約 450 | OSE の分も載る。機器の型は別のファイルが安全 |

`areka-session/src/` の直下はすでに多くのファイルが並ぶので、新しい物はフォルダに入れる。

## 8. 要件の文書で見つかった食い違いと抜け

| # | 場所 | 内容 |
|---|---|---|
| 1 | 用語「まとまり」・2.3 | 用語は「**同じ種類**（…機器の検出・機器の取り外し）の知らせ」と決めている。2.3 の「1 つのまとまりの中で検出の後に取り外しが来た」は、この定義では起きない。「検出のまとまりが終わる前に取り外しが来た」と書けば合う |
| 2 | 5.1・M8・7.5 | 「OS の知らせが来る」を前提にしている。Windows 11 では来ない疑いが在る（5.2 節）。M8 に「設定の画面から壁紙だけを替えたとき」を名指しし、来ないときの扱いと、8.5 の「作る前に報告する」に M8 を入れるかを決める |
| 3 | 3.9・3.10・1.7 | 1 台も読めない場合と色深度だけ読めない場合は在るが、**2 台のうち 1 台だけ矩形を読めない場合**が無い。SPV はその 1 枚を番号を空けて残す。省くと番号がずれ、1.7 に反する |
| 4 | 3.7 | 正典の例の座標と合わない（5.3 節）。測る項目に入っていない |
| 5 | 5.2 と 5.14 | 同じ画像を選び直して OS がキャッシュを書き直すと、「中身が差し替わった」と「値が変わらなかった」のどちらにも読める。何を同じと見るか（ハッシュか更新時刻か）で答えが変わる |
| 6 | 4.1・4.7 | 「USB の機器」を知らせ、「内蔵の機器」を知らせない。USB でつながった内蔵の機器がどちらか決まらない |
| 7 | 6.4 | 壁紙の読みが失敗し続けた場合が無い。書いたとおりだと、そのゴーストへは `init` も `update` も届かないままになる。後で読めたら `init` を送る、と読めるが、明記が無い |
| 8 | 6.4 と 1.4 | 後から `init` を送る時点で、そのゴーストが順番待ち・切り替えの途中だった場合に、送り直すかが無い |
| 9 | 1.4・6.1 | 起動の知らせを送ってから起動が終わるまでの間に値が変わると、`update` は送られず、送り直しもしない。ゴーストは古い値のまま次の変化を待つ。OSE の電池と同じ扱いだが、モニターは変化が少ないので長く残る |
| 10 | 7.1・7.2 | モニターと壁紙には登録が無い。「受けられるようにできなかった」は、窓を作れなかった場合とスレッドが止まった場合を指すことになる。どの状態を指すかを書くと、テストが決まる |
| 11 | 5.13 | 「つながり続けているモニター」を何で見分けるかが、今の SPV の値では決まらない（E4） |
| 12 | M5・4.4 | 「タイプ」を機器のクラスの名前とすると、ほとんどが `USB` になる見込み（5.4 節） |
| 13 | 9.7〜9.9 | `doc/shiori/fragments/` に触れていない（9 節） |

正典の表は 2026-12-30 に引き直した内容と合っていた。Requirement 1〜9 と OSE の要件 1.5・1.6・3.1 の間に矛盾は無い。

## 9. `doc/shiori/fragments/events/27.os_state.toml`

- **役目**: SHIORI のイベントの契約の一覧で、`doc/shiori/README.md` は、このフォルダを契約のただ 1 つの基準と位置づける。
- **使われ方**: 読むコードもテストも無い。生成器と検査の実装は README が範囲外とし、リポジトリにも無い。`crates/log-capture-kit/tests/doc_tree_guard_test.rs` はフォルダの名前だけを見る。`crates/ukadoc-survey/src/evidence/resolve.rs` は、この一覧を「置き換えない」とコメントで触れるだけである。
- **編集してよいか**: 頭の行に「Generated deterministically; do not hand-edit」と在るが、作り直す道具は無い。`other-ghost-talk` は設計で「照合し、違えば直す」とし、`surface-restore-event` も照合だけした。手で直すしかない。
- **正典との差**:

| 項目 | 今 | 正典 |
|---|---|---|
| `OnDisplayChangeEx` | Reference0 だけ | Reference1 以降のモニターごとの値が無い |
| `OnDeviceArrival`・`OnDeviceRemove` | 欄が無い | `Reference*` の 4 項目が無い |
| `OnDesktopWallpaperChange` | 項目が無い | SSP 2.8.86 で増えた |
| `OnDisplayChange` | Reference0〜2 | 合っている |

可変長の欄は `reference_variadic` で書ける（先例 `04.network_update.toml` の `OnUpdateResultEx`）。項目を足すと、README と `_shared.toml` に書かれた数（446 の項目・802 の欄・287 のイベント）と、家族の裁定 `sr_dispatch_os_startup_notify_other_get` の対象の並びも直す必要が在る。

| 案 | 中身 |
|---|---|
| F1 | 本 spec が 4 つの項目を直し、数も直す。登記のタスクに入り、増えるのは半タスクほど |
| F2 | 触らず、`ukadoc-catalog-refresh` へ申し送る。あちらの文書は `doc/shiori` に触れていないので、引き受けるかの確かめが要る |
| F3 | 触らない。読む物が無いので動きは変わらないが、差が残る |

F1 をすすめる。正典を引き直して中身を確かめた spec が、その場で直すのが安い。

## 10. 規模と危うさ

- **規模: L（1〜2 週間）**。前の 2 本の部品を広げる所が 10 か所在り、機器の読みを一から作る。
- **危うさ**:

| 部分 | 度合い | 理由 |
|---|---|---|
| 壁紙の知らせときっかけ | High | 知らせが来ない疑いが在り、スポットライトとテーマの手がかりは公式の文書に無い |
| 機器 | Medium | API は文書に在るが、SSP が送る範囲と「タイプ」の中身が分からない |
| モニター | Low | 値は全部読める。比べるだけで済む |
| 起動の知らせ | Medium | OSE の相の隣に足す。後からの `init` は席ごとの状態が要る |
| 前の 2 本への依存 | Medium | どちらも未実装で、測った結果で形が変わりうる |

**タスクの見込み（案 C）**:

| まとまり | 数 |
|---|---|
| 着手の手順と先進坑・測って直す | 2 |
| 名前の許可 | 1 |
| モニターの知らせと窓の作り直しの知らせ（E1・E6） | 1 |
| 壁紙の読みを広げる（手がかり・モニターの名前・画像の印） | 2 |
| 壁紙の知らせの見張りと、読み終わりの知らせ（E2・E3） | 2 |
| 機器の登録・一覧と値の読み・控え | 3 |
| まとめ方・モニター・壁紙・機器の判定 | 4 |
| 列・`SleepGate`・系へのつなぎ | 1〜2 |
| 起動の相・2 つの起動の道・後からの `init` | 3 |
| 通しのテスト | 1〜2 |
| 実機の確かめ・台帳と §8 と契約の一覧 | 2〜3 |
| **合計** | **22〜25** |

- 上限の 30 には収まる。測った結果で壁紙の見張りが 2 つ以上要ると、27 ほどになる。
- `brief.md` の 10〜14 と違うのは、壁紙を読む所が SPV で足りる前提と、機器を控える仕事が入っていなかったためと見る。
- **切り出すなら機器**（要件 4・2.3・2.6 の一部）である。モニターと壁紙が共に持つ起動の知らせに関わらず、7〜9 タスクで独立する。残りは 16〜18 になる。`roadmap.md` は一度決めた spec を「上限を少しまたぐ理由でさらに削らない」とするので、切り出しは必須でない。

## 11. 話し合いで決めること

1. **Windows 11 で壁紙の知らせが来ないときの見つけ方**: W2（レジストリの見張り）か W3（5 秒の刻み）か。W3 なら 7.5 を直す。すすめるのは W2。SPV の M16 に「設定の画面から替えたとき」を足し、どちらの spec が見張りを作るかも決める。
2. **機器の「タイプ」に入れる物**（M5）: 機器のクラスの名前のままか、SSP を測るまで決めないか。すすめるのは後者で、8.5 の「作る前に報告する」に M5 を入れる。
3. **USB でつながった内蔵の機器**（4.1・4.7）: 知らせるか、取り外せる機器だけにするか。すすめるのは、SSP の範囲を測るまでは区別せず知らせる形。
4. **同じ画像の選び直し**（5.2・5.14）: 更新時刻と大きさで比べるか、中身のハッシュで比べるか。すすめるのは、時刻か大きさが変わったときだけハッシュを取る形。
5. **1 台だけ読めないモニター**（3.9・3.10）: 欄を空にして番号を保つか、`OnDisplayChangeEx` ごと送らないか。すすめるのは送らない形（座標の欄が空の Reference を、辞書が数として読めない）。
6. **タスクバーの位置の求め方**（3.7・3.8）: T1 か T2 か。すすめるのは T1。正典の例の 1560 の意味を M3 と一緒に測る。
7. **起動に間に合わなかった壁紙の `init`**（6.4）: 後から 1 体ずつ送るか、起動の `OnDesktopWallpaperChange` を省くか。送るなら、読めないままのときと順番待ちのときの扱いも決める。省くと席ごとの状態が要らず、1〜2 タスク減る。
8. **起動の相の形**: K1・K2・K3。設計の段で決めてよい。すすめるのは K2。
9. **機器の知らせの受け方**: D1 か D2。設計の段で決めてよい。すすめるのは D2（型がメタデータに在り、IP の知らせに先例が在る）。
10. **機器を別の spec に切り出すか**: すすめるのは切り出さず、タスク分解で 25 を超えたら切り出す形。
11. **契約の一覧 `27.os_state.toml` を直すか**: F1・F2・F3。すすめるのは F1。要件 9 に 1 行足す。
12. **まとまりの用語と 2.3 の書き直し**（8 節の 1）。
13. **7.1・7.2 が指す失敗**（8 節の 10）: 登録の失敗だけか、窓とスレッドの停止も含むか。すすめるのは含む形。
14. **実装の順**: SPV → OSE → 本 spec の順を守るか。すすめるのは守る形。先に作ると、窓・列・配りの口を 2 回作る。

要件の「未決の問い」の 13 件は、本書の材料で答えが変わるものは無かった。問い 1（機器の範囲）と 3（`user` か `unknown` か）は、上の 2・3 と、5.2 節の手がかりの確かさを合わせて見る。

## 12. 設計の段へ持ち越す調べ物

| # | 調べること | どこで |
|---|---|---|
| R1 | 設定の画面・右クリックの「背景に設定」・テーマ・スライドショー・スポットライト・ほかのアプリのそれぞれで、どの窓の知らせとレジストリの書き換えが来るか。表示スタイルと背景色だけの変更も | Windows の実機（Windows 11 の 2 つ以上の版） |
| R2 | スポットライトとテーマを示すレジストリの値 | 実機 |
| R3 | `GUID_DEVINTERFACE_USB_DEVICE` で、USB メモリ・キーボード・複数の機能を持つ機器・ハブの知らせの数。名前が付くまでの時間。外れた後に値を読めるか | 実機 |
| R4 | SSP の `ssp_shiori_log.txt` で、起動の 3 つの知らせの順と、`OnDisplayChangeEx` の座標（下・上・左・右・隠す） | SSP の実機 |
| R5 | 画面の並びと主の画面だけを替えたときに `WM_DISPLAYCHANGE` が届くか（文書は解像度の変化だけを挙げる） | 実機 |
| R6 | 起動の往復が 3 回増えたときの起動の時間 | 実機 |
| R7 | 5.4 節の名前で束縛が実際に作れるか。`CM_NOTIFY_EVENT_DATA` の共用体の形 | Linux で `tool-bindings` を動かす |
| R8 | 前の 2 本が着地した後の部品の名前と置き場 | 実装を始めるときに `origin/main` で見る |

R1 と R2 は、壁紙を作り始める前に結果が要る。外れると骨組みが変わる。

## 13. 設計の段の追記（2026-12-30）

### 調べ方と読んだもの

- 種別は「今ある仕組みの拡張」で、軽い調べ（light discovery）にした。OSE と SPV の `design.md`・`tasks.md`、今の `boot.rs`・`ghost_swap`・`runtime_boot.rs`・`other_ghost_notice.rs` を読んだ。
- 使ったスキル: `kiro-spec-design`（手順と関門）・`japanese-writing`（文章の決まり）。
- Microsoft の文書を引き直した: [`CM_Register_Notification`](https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_register_notification)・[`CM_Unregister_Notification`](https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_unregister_notification)・[`RegNotifyChangeKeyValue`](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regnotifychangekeyvalue)・[`IDesktopWallpaper::GetStatus`](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-idesktopwallpaper-getstatus)・[`GetWallpaper`](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-idesktopwallpaper-getwallpaper)。

### 分かったこと

| 事 | 根拠 | 設計への影響 |
|---|---|---|
| 呼び戻しの中で `CM_Unregister_Notification` を呼ぶと止まり合うことがある。この関数は走っている呼び戻しの終わりを待つ。控えは取り消しの後に落とす | 文書 | 登録と取り消しを専用のスレッドが持つ。呼び戻しは送るだけ |
| 先に登録し、次に一覧を読む。間につながった機器は両方に出る。今ある機器は知らせに出ない | 文書 | 一覧は控えるだけにし、合図の来た機器だけを検出として渡す |
| `RegNotifyChangeKeyValue` は 1 回の変化で 1 回だけ知らせる。登録したスレッドが終わると合図が立つ | 文書 | 専用のスレッドで登録する。合図の後は、登録し直してから読み直しを頼む |
| `GetWallpaper` に NULL を渡すと、モニターごとに画像が違うかスライドショーの間は空が返る | 文書 | モニターごとの読みだけを使う（SPV と同じ） |
| 設計が使う名前から束縛を作れる。`CM_NOTIFY_EVENT_DATA` は共用体 `u.DeviceInterface.SymbolicLink` を持つ形で出る（R7 の答え） | `windows-bindgen` 0.103.1 を作業木の外で動かした。生成だけで、Windows での組み立てはしていない | 手で書く型は無い |
| 席の番号は `boot_runtime` の時点では分からない。門は `gate::bind_pending`（呼び元 2 つ）で席へ結ばれる | `ghost_seats.rs`・`ghost_session_runtime.rs` | 壁紙の `init` の印も同じ形で預けて結ぶ |
| 起動の相は `Debug` も `Clone` も持たない | `schedule/types.rs` | 残りの列を相に持たせられる（K2） |

### まとめて考えたこと

- **1 つの形にまとめた物**: 3 種のまとめは同じ `Batch`。窓の知らせとレジストリの合図は、同じ `Wallpaper` の知らせに合流する。起動の知らせは、イベントの列を返す 1 つの関数にした。
- **有る物を使った所**: 列・置き場・立て直し・配り・復帰の見分けは前の 2 本。ハッシュは標準の `DefaultHasher`。外のクレートは足さない。
- **減らした所**: 壁紙の番人の部品・機器の値を UI と分け合う表・名前が付くまでの読み直し・`SHAppBarMessage`・`WM_THEMECHANGED` の受け口は作らない。どれも、測って要ると分かったら `design.md` の表の「直す所」に足す。

### 設計で気付いた危うい所

- **待たせた壁紙の知らせ**: 復帰の後の時刻でまとまりを開くと、それより前に始めた読みが使えず、待ち続ける。後の見直しで、まとまりの終わりに改めて読む形に替えて解いた（下の「設計の検証を受けた直し」）。
- **機器が名乗る文字**: USB の機器の名前は機器の側が自由に決められる。制御文字を除かないと、Reference の区切りと SHIORI の要求が壊れる。
- **テーマの手がかり**: 壁紙だけを替えても `CurrentTheme` が `Custom.theme` へ替わる疑いが在る（知識）。M6 で確かめる。
- **機器の値の時点**: 検出の直後は、クラスと製造者の名前がまだ無いことが在りうる（知識）。M5 で確かめる。

### 関門の結果

- 機械の確かめ: 要件の 77 個の番号が全部、対応の表に在る。境界の 4 節とファイルの一覧は埋まっている。
- 1 回目の見直しで 2 つ直した: 待たせた壁紙の知らせの扱いと、機器の値の読みが失敗したときの扱い。2 回目で直す所は無かった。
- タスクの見込みは 24（下の直しの後は 25）。

### 設計の検証を受けた直し（2026-12-30）

`design-validation.md` の指摘を、OSE・SPV の設計と今のコードに照らして確かめた。誤りの指摘は無かった。

| 指摘 | 決め |
|---|---|
| 重大 1 壁紙の読みの時点 | まとまりの終わりに時刻を控えて読みを頼み、その時刻以後に始めた読みだけで比べる。失敗した読みは待ちを終わらせる。`settle_held` は消した |
| 重大 2 復帰のつながり直し | 開いている `DeviceBatch` を待たせた知らせの前につないで差し引く。残る 2 つの場合（両方が復帰の知らせより先・待ちの後）は M4 の復帰の行で測り、起きれば機器の段の前に報告する |
| 重大 3 後からの `init` | 席ごとの 4 つの状態にし、OSE の `receipts` で `RaiseOutcome` を見る。`NotSteady` は 1 秒おきに送り直す |
| 小 1〜5・7・8 | 指摘のとおり直した。2 は `Registration::WallpaperSource` で表す |
| 小 6 | 許して §8 に書く |
| 小 9 | 見張る鍵は `Control Panel\Desktop` だけから始める。背景色だけの変化は窓の知らせに頼り、M8 で確かめる |

検証に無かった点を 1 つ足した。眠る直前に挿してまとまりが開いたままの機器は、つなぐだけの差し引きだと検出ごと消えるので、`open` の検出は残す。
