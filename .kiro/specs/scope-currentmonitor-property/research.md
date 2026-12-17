# ギャップ分析: scope-currentmonitor-property

> 2026-12-18・本ブランチ（main `0bc5cd0c5` の上）のコードを読んで書いた。コードは定義の名前とファイルで指す。
> 対象は `requirements.md`（未承認）と `brief.md` の 2026-12-11 の再測定。C43 の約束（`areka-session` の `lib.rs` に触らない・`bpp` を wintf の `ecs/window/` に足さない）を前提に置く。

## 1. 要点

- **読み手の型はそのまま使える。** `ghost_session_scope_rect.rs` の `wire_reader` が、スコープ → 窓の印の表（`ScopeWindowTable`）と OS の読み取りの差し替え口（`ScopeRectReadSeam`）を作り、名前の形ごとに `PullSource` を登録している。4 つの名前は、同じ表を共有する新しい `PullSource` を 4 つの形で登録すれば足りる。
- **足りないのは OS の読みだけ。** `areka-session` の束縛には `MonitorFromWindow`・`MONITOR_DEFAULTTONEAREST` だけが在り、`MonitorFromRect`・`GetMonitorInfoW`・`MONITORINFOEXW`（または `MONITORINFO`）・`EnumDisplaySettingsW`・`DEVMODEW`・`ENUM_CURRENT_SETTINGS` が無い。wintf の `Monitor` は `from_hmonitor` が `pub(crate)` で、色の深さも持たないので、そのままは使えない。
- **結線の置き場に制約がある。** 今の読み手の `wire` は `ghost_seats.rs` と `ghost_session_runtime.rs` から呼ばれる。`ghost_seats.rs` は C43 の `other-ghost-talk` が触るので、新しい読み手の登録は `ghost_session_scope_rect::wire_reader` の中から呼ぶのが重ならない道になる（`ghost_session_scope_rect.rs` は C43 の触るファイルの一覧に無いが、ほかの C43 の spec も触らない）。
- **書き込みの答えが要件 7.8 と食い違う。** 今の 4 つの名前は鍵の表の「根」の行に当たり、書くと「書けない正準の語彙」で断る。`currentmonitor.dpi` は鍵の表に「速い住み場所」の行を持ち、「areka だけが書く」で断る。ゴーストの道の結果（値を変えず、呼び出しは成功）は同じだが、警告の文と MCP の `set_property` の NG の理由の文が違う。
- **調べが要る点**: `EnumDisplaySettingsW` を読み取りのたびに呼ぶ費用、HDR の画面での `dmBitsPerPel` の値、壊れた窓の印に `MonitorFromWindow` が何を返すか。

## 2. 今の実装（調べた結果）

### 2.1 隣の読み手 `currentghost.scope(ID).rect`

| 項目 | 実物 |
|---|---|
| 登録 | `ghost_session_scope_rect::wire_reader` が `(RectTarget, RectPart, 名前の形)` の表を回して `ScopeRectSource` を `reader.register_pull` する。`currentghost.balloon.count` も同じ関数で登録する。最後に `ScopeRectWiring { table }` を席の entity に置く |
| 表 | `ScopeWindowTable`（スコープ番号 → キャラクターとバルーンの窓の印）。`FrameFinalize` の `sync_scope_window_table` が、窓の一式の入れ替えと `WindowHandle` の付け外しのときだけ組み直す（プッシュ）。窓が動いても表は触らない |
| OS の読み | `os_window_rect`: 呼ぶ間だけスレッドの DPI の扱いを PMv2 にして `GetWindowRect` を 1 回呼び、前の扱いへ戻す。物理の画素・仮想画面の座標・右と下は外の最初の画素（`ScreenRect`） |
| 差し替え口 | `ScopeRectReadSeam(WindowRectFn)` を World の資源に入れると、本物の `os_window_rect` の代わりに使う（`test_support` の `LEFT_SCREEN` と起動の試験が使う） |
| 選択子 | `scope_selector`: `Index(n)`・`Negative`・`None`（書式の誤り）。`ghost_session_scope_scale.rs` と `ghost_session_balloon_props.rs` も同じ関数を使う |
| 窓が無いとき | `ScopeRectSource::no_window`: キャラクターの `Whole` だけ `0,0,0,0`、ほかは `None` |
| 呼び出し元 | `ghost_session_runtime.rs`（`rewire_runtime_consumers` の中・席が分かるとき）と `ghost_seats.rs`（席を据えるとき） |

### 2.2 `currentmonitor.dpi`

- `ghost_session_scope_scale::wire` が `register_fast(shape, PersistScope::Ghost, …)` で登録する（`register_pull` ではない）。値は `ScopeScaleCells`（`areka-runtime`）にあり、毎フレームの最後の相（`run_scale_notice_phase`）が倍率と一緒に書く。読み手は表を読むだけで OS に聞かない。
- 鍵の表 `KEY_TABLE`（`crates/areka-sylphya/src/keytable.rs`）に `fast("currentghost.scope(*).currentmonitor.dpi")` と `fast("currentghost.balloon.scope(*).currentmonitor.dpi")` の 2 行が在る。`fast` の行は `by_name = Refused(FixedWriterOnly)`。
- areka 独自の `currentghost.balloon.scope(*).currentmonitor.dpi` は、同じ `wire` の 4 つの形の表の 4 行目（`TargetWindow::Balloon`・`ScaleQuantity::Dpi`）として登録される。鍵の表にも行が在る。正典に無い名前なので網羅台帳に行は無く、`doc/COMPAT_ARCHITECTURE.md` 8 節の 1 行が元の記述。

### 2.3 読みの道（`SylphyaReader::lookup`）

1. `rule_of(KEY_TABLE, 鍵)` で行を引く。4 つの名前は鍵の表に行が無いので、根 `currentghost` が `DOTTED_ROOTS` に在ることから「根」の行（`memory(KeyMatch::Root, Refused(NotSettable))`）に当たる。
2. 住み場所が `Memory` なので番人（sylphya の actor）へ聞く。名前では書けないので値は無い。
3. 値が無ければ `PullRegistry` の読み手、無ければ行の既定値（無い）。

MCP の `get_property`（`DottedResolution::NotFound` → `NG:Cannot find such property name.`）・台本の `\![get,property,…]`・SHIORI からの読みは、どれもこの `SylphyaReader` を通る。`scope.rect` もこの道（番人に 1 回聞いた後に読み手）で答えている。

### 2.4 書き込みの道

- ゴーストの道（`SylphyaMsg::Set`）: `rule_of(...).by_name` が `Refused` なら `warn_refused` が警告を 1 件残し、`Effect::NotSettable`（書かない・呼び出しは成功）。理由ごとに警告の文が違う:
  - `NotSettable`（今の 4 つの名前・`scope.rect`）: `"SET on non-settable canonical vocab: warn and drop (call still Ok, no write)"`
  - `FixedWriterOnly`（`currentmonitor.dpi`）: `"SET on a name only fixed writers may write: warn and drop (call still Ok, no write)"`
- MCP の `set_property`（`crates/areka/src/mcp/set_property.rs` の `answer`）: 断りの理由で NG の文を分ける。`NotSettable` は `(a canonical name that cannot be set)`、`FixedWriterOnly` は `(only areka itself writes it)`。
- 網羅台帳の `currentmonitor.dpi` の行の「ログ」は `NotSettable` の警告の文を書いているが、鍵の表では `FixedWriterOnly` なので、実際に出る文は違う（台帳の記述が古い）。

### 2.5 モニターの情報（wintf）

- `wintf::ecs::window::monitor::Monitor` は `handle`・`bounds`・`work_area`・`dpi`・`is_primary` を持つ。色の深さは無い。`Monitor::from_hmonitor` は `pub(crate)`。公開の口は全部を列挙する `enumerate_monitors` だけ。
- `Monitor` の entity は wintf の World に在り、`WM_DISPLAYCHANGE` で列挙し直される。プロパティの読み手は World の外のスレッドからも呼ばれる（ゴーストの道）ので、World の entity は直に読めない。
- `wintf/src/com/display_config.rs` は `MONITORINFOEXW` の `szDevice` で `QueryDisplayConfig` の出口と突き合わせ、HDR かどうかと SDR の白の明るさを読む。モニターの GDI の装置名を使う前例になる（これは `ecs/window/` の外）。

### 2.6 束縛

- `crates/tool-bindings/src/areka-session.txt` に在るモニター関係の名前: `MonitorFromWindow`・`MONITOR_DEFAULTTONEAREST`・`GetDpiForMonitor`・`MDT_EFFECTIVE_DPI`。`MonitorFromWindow` は本番のコードでは使われておらず、`alert_dpi_tests.rs` の実機の試験だけが使う。
- 無い名前: `MonitorFromRect`・`GetMonitorInfoW`・`MONITORINFOEXW`／`MONITORINFO`・`MONITORINFOF_PRIMARY`・`EnumDisplaySettingsW`（または `EnumDisplaySettingsExW`）・`DEVMODEW`・`ENUM_CURRENT_SETTINGS`。どれも Win32 の既定のメタデータに在る名前で、ほかの指示書（`wintf.txt`・`areka-reactor.txt`）が `GetMonitorInfoW`・`MONITORINFOEXW` を既に引いている。`DEVMODEW`・`EnumDisplaySettingsW` を引く指示書はまだ無い。
- 束縛を作り直すのは `cargo run -p tool-bindings -- areka-session`、確かめは `-- --check`。クレートの依存は増えない。

### 2.7 試験の前例

- 単体: `ghost_session_scope_rect_tests.rs`（偽の読み取り・選択子の 4 つの場合・1 回の読みで OS に 1 回だけ聞く・窓が動いた後・表の組み直しの数・読みが警告を出さない）。実機の `#[ignore]` 試験 `os_window_rect_real_window_answers_physical_pixels_from_unaware_thread` も同じファイルに在る。
- 起動の結合: `crates/areka/src/session_tests/ghost_session_scope_rect_boot_tests.rs`（`ScopeRectReadSeam` を入れて本物の起動を通し、ゴーストを替えた後と起こし直した後に前の窓の値を答えないことを見る）。
- 道の一致: `crates/areka/src/mcp/get_property_tests.rs` の `mod scope_rect`（MCP とゴーストの道が同じ値を答える・`reload` の後）。

## 3. 調べを頼まれた 5 点の答え

**(a) 窓の無いスコープの今の答え。**
`scope.rect` は `ScopeRectSource::no_window` がキャラクターの矩形だけ `0,0,0,0` を返す（負の番号・表に無い番号・印の無い番号・`GetWindowRect` が失敗した窓）。書式の誤りは `scope_selector` が `None` を返すので値なし。`currentmonitor.dpi` は `ScopeScaleSource::read_text` が、負の番号・書式の誤り・`ScopeScaleCells` に値の無い番号をすべて `None` にする。どちらも `None` は `lookup` の最後まで落ちて `NotFound` になり、MCP では `NG:Cannot find such property name.` になる。

**(b) `currentmonitor.dpi` のバルーン版。**
在る。`currentghost.balloon.scope(*).currentmonitor.dpi` を `ghost_session_scope_scale::wire` が `register_fast` で登録し、鍵の表にも `fast` の行が在る。正典に無いので、決めは `doc/COMPAT_ARCHITECTURE.md` 8 節の行だけに書かれている。

**(c) 読み手で答える名前（`currentmonitor.dpi` など）への今の書き込み。**
`currentmonitor.dpi` は `register_pull` でなく `register_fast` で、鍵の表の `fast` の行（`FixedWriterOnly`）が名前での書きを先に断る。`FastHome::write_text` は届かない（`Err` を返すだけの実装）。ゴーストの道は警告 1 件＋書かない＋呼び出しは成功、MCP は `NG:…(only areka itself writes it)`。今の 4 つの名前（と `scope.rect`）は「根」の行の `NotSettable` で、ゴーストの道の結果は同じ、警告の文と MCP の NG の理由の文が違う（2.4）。

**(d) 今の矩形の読み手の座標の系とモニターの選び方。**
`os_window_rect` は PMv2 に切り替えて `GetWindowRect` を読むので、物理の画素・仮想画面の座標（主の画面の左上が原点・左や上のモニターは負）・右と下は外の最初の画素。モニターは選んでいない。`MonitorFromWindow(…, MONITOR_DEFAULTTONEAREST)` の使い方は本番のコードに無く、`alert_dpi_tests.rs` の実機の試験だけが使う。wintf の `surface_tone.rs`、`areka-reactor` の `receiver.rs`（`GetMonitorInfoW` と組み）と `tray_picture.rs`（`MONITOR_DEFAULTTOPRIMARY`）には前例が在る。Win32 の決まりでは、`MonitorFromWindow` と `MonitorFromRect` は重なりの面積が最も大きいモニターを返し、重ならなければ `MONITOR_DEFAULTTONEAREST` で最も近いモニターを返す。これは要件 5.1・5.2 の前提と同じで、SSP の測り（窓がモニターから少しはみ出していても大半が載るモニター）とも合う。

**(e) `bpp` の読み方と足りない束縛。**
候補は 3 つ。
1. `GetMonitorInfoW(MONITORINFOEXW)` で装置名 `szDevice` を取り、`EnumDisplaySettingsW(szDevice, ENUM_CURRENT_SETTINGS, &mut DEVMODEW)` の `dmBitsPerPel` を読む。装置の文脈（DC）を作らない。足す束縛は `GetMonitorInfoW`・`MONITORINFOEXW`・`EnumDisplaySettingsW`・`DEVMODEW`・`ENUM_CURRENT_SETTINGS`。
2. `CreateDCW(L"DISPLAY", szDevice, …)` → `GetDeviceCaps(hdc, BITSPIXEL)` → `DeleteDC`。DC を作って消すので 1 より重く、`DeleteDC` を忘れると GDI の資源が漏れる。足す束縛は `CreateDCW`・`GetDeviceCaps`・`BITSPIXEL`・`DeleteDC`。
3. `QueryDisplayConfig` の `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO` の `bitsPerColorChannel`（wintf の `display_config.rs` が使う構造）。色の 1 成分のビット数であって 1 画素のビット数ではないので、正典の「bits per pixel」とは合わない。wintf の束縛（`wintf.display_config.txt`）か wintf のコードに触ることになる。

1 と 2 は、多くの環境で `32` を返す（HDR の画面でも 32 になる見込みだが未確認。調べが要る）。

## 4. 要件と実物の対応

| 要件 | 使える物 | 足りない物・制約 |
|---|---|---|
| 1 矩形 | `ScreenRect`・`rect_text`（同じ数の形）・`scope_selector`・`ScopeWindowTable` | **Missing**: 窓の印 → モニターの矩形を読む OS の呼び出し（`MonitorFromRect`／`MonitorFromWindow`＋`GetMonitorInfoW`）。PMv2 で呼ぶ必要がある（`os_window_rect` と同じ手順） |
| 2 作業領域 | 同上（`rcWork`） | **Missing**: 同じ `GetMonitorInfoW` の 1 回から `rcMonitor` と `rcWork` を取れば 2.3 の「同じ時点」は満たせる |
| 3 主の画面 | `MONITORINFO.dwFlags` の `MONITORINFOF_PRIMARY`（wintf は `& 1` で読む） | **Missing**: 束縛（定数は crate の中に持ってもよい） |
| 4 色の深さ | なし | **Missing**: 3(e) の 1 か 2 の束縛。**Unknown**: HDR・10 ビットの画面の値、呼ぶ費用。4.2 の記録の段（7.7 と関係する） |
| 5 モニターの決め方 | Win32 の `MonitorFrom*` の決まりが 5.1・5.2 と同じ | **Constraint**: 5.3（4 つの名前が同じモニター）は、名前ごとに別の読みになるので、読みの間に窓が動けば別のモニターを指しうる。1 回の読みの中は 1 つのモニター。**Unknown**: 壊れた窓の印に `MonitorFromWindow` が `NEAREST` で何かを返すか（返すなら 6.3 に反する）。`GetWindowRect` → `MonitorFromRect` の順なら、窓が読めないときに値なしで止められる |
| 6 窓の無いスコープ | `scope_selector`・表に印が無い場合は `ScopeRectSource` と同じ分かれ方 | 答えは `None` に揃えるだけ（`no_window` の `0,0,0,0` は使わない）。起動の途中は表に印が無いので自然に値なし |
| 7 読みの道・性質 | `register_pull` で 3 つの道すべてに出る。`reload`・切り替え・起こし直しは `wire_reader` が実行系ごとに表を作り直すので、同じ関数で登録すれば 7.3 を満たす。表はプッシュで、読みは毎回 OS に聞くので 7.6 を満たす | **Constraint**: 7.8 は 2.4 の食い違い（議題 1）。7.5 は `GetWindowRect`・`MonitorFrom*`・`GetMonitorInfoW` が窓のスレッドへメッセージを送らないので満たせる。`EnumDisplaySettingsW` はドライバーへ問い合わせるので、時間の上限は調べが要る |
| 8 試験 | 差し替え口の型（`ScopeRectReadSeam`）・起動の試験・道の一致の試験の前例 | **Missing**: モニターの読みの差し替え口（新しい資源）。**Constraint**: 5.1・5.2 のモニターの選び方を OS に任せると、決定論の試験で確かめられるのは配線だけになる（議題 4） |
| 9 台帳と文書 | 台帳の `currentmonitor.dpi` の行の書き方 | 4 行の書き直しと 8 節の 1 行。`dpi` の行の「ログ」の古い記述（2.4）も直すかは議題 1 と一緒に決める |

## 5. 作り方の案

### 案 A: `ghost_session_scope_rect.rs` の表を広げる

`ScopeRectSource` に「モニターの部分」（`MonitorRect`・`MonitorWork`・`Primary`・`Bpp`）を足し、`wire_reader` の表に 4 行を足す。読み取りの関数の型を、窓の矩形の関数とモニターの関数の 2 つにする。

- 良い点: 新しいファイルが無い。表・差し替え口・選択子を同じ所で持てる。
- 悪い点: 356 行のファイルが 500 行近くになり、`no_window` の分かれ方（キャラクターの矩形だけ `0,0,0,0`）とモニターの「いつも値なし」が 1 つの型に混ざる。差し替え口の資源が 2 つになり、既存の試験の組み立て（`source_with` ほか）も引数が増える。

### 案 B: 新しいファイル `ghost_session_scope_monitor.rs` を置き、`wire_reader` から 1 行で呼ぶ（推す候補）

- 新しいファイルに `ScopeMonitorSource`（`PullSource`）・`MonitorPart`（`Rect`・`Work`・`Primary`・`Bpp`）・読みの結果の型（例: 矩形・作業領域・主の画面かどうか・色の深さ `Option<u32>`）・本物の OS の読み（`os_window_monitor`）・差し替え口の資源（例 `ScopeMonitorReadSeam`）・登録の関数を置く。
- 登録は `ghost_session_scope_rect::wire_reader` の最後で、作った `table` を渡して呼ぶ（`ScopeRectWiring` の表をそのまま分け合う）。`ghost_seats.rs`・`ghost_session_runtime.rs` に触らない。
- モジュールの宣言は `ghost_session.rs` に `#[path]` つきの 1 行（`areka-session` の `lib.rs` に触らない）。
- 単体の試験は兄弟の `ghost_session_scope_monitor_tests.rs`。起動の試験と道の一致の試験は C43 の一覧どおり `ghost_session_scope_rect_boot_tests.rs` と `get_property_tests.rs` に足す。
- 良い点: 責任が分かれ、既存の読み手の振る舞いと試験を変えない。C43 の触るファイルの一覧（新しいファイル・`ghost_session.rs` の 1 行）とほぼ同じで、足すのは `ghost_session_scope_rect.rs` の呼び出し 1 行だけ。
- 悪い点: `ghost_session_scope_rect.rs` を触ることが C43 の一覧に書かれていない（ほかの C43 の spec はこのファイルを触らないので重なりは無い）。

### 案 C: wintf のモニターの情報を使う

wintf の `Monitor` の entity を `FrameFinalize` で読み、窓ごとのモニターの値を表にして読み手に渡す（`currentmonitor.dpi` と同じ形のプッシュ）。

- 良い点: OS へ聞く回数が減る。
- 悪い点: 窓が動くたびに「どのモニターか」を出し直す必要があり、要件 7.6（毎フレーム作り直さない）に反する。`work_area` は `WM_SETTINGCHANGE` で読み直されるとは限らない（要件 5.5 の「タスクバーの位置や大きさ」）。`bpp` は C43 の約束で wintf の `ecs/window/` に足せないので、別に OS へ聞く道が結局要る。`from_hmonitor` は `pub(crate)` で、窓 1 つのモニターを引く公開の口も無い。

### 作り方の中の分かれ道（どの案でも決める）

| 点 | 道 1 | 道 2 |
|---|---|---|
| モニターの選び方 | `GetWindowRect`（`os_window_rect` と同じ）→ `MonitorFromRect(…, NEAREST)`。窓が読めなければ値なしで止まる。`scope.rect` と同じ矩形からモニターを決めるので 2 つを比べたときに食い違わない | `MonitorFromWindow(hwnd, NEAREST)`。1 回少ないが、壊れた窓の印の扱いは OS 次第（調べが要る） |
| 選ぶ決まりの持ち主 | OS に任せる（試験は配線だけ・実機の試験で確かめる） | `EnumDisplayMonitors` の列と窓の矩形から重なりと距離を計算する純粋な関数を持ち、決定論の試験で 5.1・5.2 を確かめる（同点や距離の測り方が OS とずれる危険がある） |
| `bpp` | `EnumDisplaySettingsW`＋`DEVMODEW.dmBitsPerPel` | `CreateDCW`＋`GetDeviceCaps(BITSPIXEL)` |
| 1 回の読みの範囲 | 名前ごとに必要な分だけ聞く（`rect`・`work`・`primary` は `GetMonitorInfoW` まで、`bpp` だけ `EnumDisplaySettingsW` も呼ぶ） | どの名前でも全部を読み、要る部分だけ答える（単純だが `rect` の読みにも色の深さの費用がかかる） |

## 6. 規模と危うさ

- **規模: S（1〜3 日）**。読み手・登録・差し替え口・試験の型が全部そろっていて、足すのは OS の読み 1 つと束縛の数個。brief の見立て（5〜8 タスク）のまま。
- **危うさ: 低**。既存の型をなぞり、クレートの依存は増えない。残る不確かさは `bpp` の値の意味と費用、壊れた窓の印の扱いで、どれも設計の段の小さな調べで片づく。

## 7. 要件ディスカッションへ渡す議題

1. **書き込みの答え（要件 7.8）**。今の 4 つの名前は `NotSettable`（`scope.rect` と同じ）、`currentmonitor.dpi` は `FixedWriterOnly`。ゴーストの道の結果は同じで、警告の文と MCP の NG の理由の文だけが違う。選べる形: (イ) 7.8 を「`scope.rect` と同じ（今のまま・コードの変更なし）」に直す。(ロ) 鍵の表に 4 行を足して `dpi` と同じ `FixedWriterOnly` にする（`crates/areka-sylphya/src/keytable.rs` と `keytable_tests.rs` に触る。C43 のほかの spec は sylphya に触らないが、触るファイルの一覧に無い。住み場所を持たない行の形も新しく要る）。推す形は (イ)：値の源が OS で「areka が書く」値ではないため。台帳の `currentmonitor.dpi` の行の古い「ログ」の記述を直すかも一緒に決める。
2. **窓の無いスコープの答え（未決 1）**。`scope.rect` は `0,0,0,0`、`dpi` は値なし。`requirements.md` の前提（値なし）はコードの上ではどちらでも同じ手間で作れる。
3. **バルーンの窓のモニターの名前（未決 2）**。`dpi` には areka 独自のバルーン版が在る（鍵の表の行・8 節の行つき）。足すなら、案 B の表の窓の種類を 2 つにするだけで手間は小さい。足さないなら、`dpi` とだけ形が揃わないことを 8 節に書くか。
4. **モニターの選び方の持ち主（未決 4・要件 8.1）**。OS の `MonitorFromRect`／`MonitorFromWindow` に任せるか、純粋な関数を持って決定論の試験で確かめるか。OS に任せる場合、要件 8.1 の「またがる窓・画面の外の窓」の決定論の試験は配線（偽の読みが返したモニターをそのまま答える）しか確かめられないので、要件の文を直すか実機の試験へ移すか。
5. **`bpp` の値の意味と読み方（未決 3）**。`dmBitsPerPel`（GDI の今の表示の形の 1 画素のビット数）を推す。HDR の画面で何を返すかは調べが要る。`bitsPerColorChannel` は 1 画素の数ではないので外す。
6. **`bpp` を読めないときの記録の段（要件 4.2 と 7.7）**。失敗ごとに `warn!` を出すと、台本が繰り返し読むときに記録が増える。初回だけ `warn!`・以降は `debug!` にするか、毎回 `debug!` にするか。
7. **4 つの名前の一致（要件 5.3）**。名前ごとに別の読みになるので、読みの間に窓が動けば別のモニターを指しうる。「1 回の読みの中は 1 つのモニターから組む」に読み替えるか。
8. **触るファイル**。案 B は `ghost_session_scope_rect.rs` の `wire_reader` に呼び出し 1 行を足す。C43 の一覧に無いファイルなので、ウェーブの約束として承認を取るか、`ghost_session_runtime.rs`（これも一覧に無い）から呼ぶか。`ghost_seats.rs` は `other-ghost-talk` が触るので使えない。

### 要件ディスカッションでの振り分け

- 1・7 は要件の文の直しで済ませた（7.8＝`scope.rect` と同じ答え・コードの変更なし・台帳の `dpi` の行の古い記述も直す。5.3＝1 回の読みの中は 1 つのモニター）。
- 2・3・5 と、4 の「どのモニターを選ぶか」は開発者に聞く議題にした。
- 設計の段で決める: 4 の「選ぶ決まりの持ち主」（OS に任せるなら、要件 8.1 のまたがる窓・画面の外の窓は決定論の試験では配線だけを確かめ、選び方そのものは実機の試験で確かめる）・6 の記録の段（要件 7.7 は通常の読み取りだけを縛る）・8 の触るファイル（`ghost_session_scope_rect.rs` は C43 のほかの spec が触らない）・上の「作り方の中の分かれ道」の表。

## 8. 設計の段へ持ち越す調べ

- `EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS)` の 1 回の費用（UI のスレッドから MCP の読みで呼ばれるので、フレームを止めない長さかを測る）。
- HDR・10 ビットの画面での `dmBitsPerPel` と `GetDeviceCaps(BITSPIXEL)` の値。
- 壊れた窓の印・最小化された窓に `MonitorFromWindow(NEAREST)` が返す値（道 1 を選べば不要）。
- `GetMonitorInfoW` の座標がスレッドの DPI の扱いで変わること（`os_window_rect` と同じく PMv2 の間に呼ぶ）を実機の `#[ignore]` 試験で確かめる形。
- SSP 2.9.34 での `work`・`primary`・`bpp`・窓の無いスコープの答え（今は SSP が起きていない）。
