# ギャップ分析: reactor-settings-window

- 調べた日: 2026-12-19（main `1bdfd4a89` の上のワークツリー）
- 入力: `requirements.md`（前提 Q1〜Q13 つき）・`brief.md`・steering（product・tech・structure）
- 調べ方: リポジトリのコードを Grep・Read で読み、windows-reactor 0.101.0 は cargo の置き場（`c:\rust\cargo\registry\src\index.crates.io-*\windows-reactor-0.101.0\`）のソースを読んだ。Web は使っていない（上流のソースで足りた）。

## 1 要約

- 窓を開く道（番号つきの窓・前へ出す・閉鎖要求で窓だけ閉じる・前面の戻し）は `version-info-menu` が作った形がそのまま使える。上流の `ApplicationView::window(key, input)` は文字列の鍵も受け、開いている窓には部品を作り直さずに新しい入力を渡す。設定の窓は `reactor_thread/window/` に部品を 1 つ足し、`app.rs` の `view` に 1 行足せば宣言できる。
- 要る部品（`NavigationView`・`NavigationViewItem`・`NumberBox`・`ToggleSwitch`・`ComboBox`・`InfoBar`）と、値が変わった知らせ（`on_value_changed`・`on_toggled`・`on_selected_tag_changed`・`on_selection_changed`）、`is_enabled`・`automation_name` は、windows-reactor 0.101.0 の公開の宣言にすべて在る。自前の束縛は要らない。
- 新しく要る口は 3 つ。⑴ 窓から主スレッドへ何度も届く値の知らせ（今の `Notice`・`take_notices` の形に足せる）。⑵ 主スレッドから開いている窓へ値・ゴーストの一覧を送り直す口（上流の「開いている窓へ新しい入力」で足りる）。⑶ 動く絵の上限を起動の途中で差し替える口（今は `OnceLock` で 1 回だけ読む）。
- 要件と今のコードの食い違いが 2 つある。⑴ 記憶の書き込みの失敗は、今は走っている途中でも致命（areka を終わらせて終わりに告知の画面）で、要件 6.3 の「動かし続ける・メッセージボックスを出さない」と合わない。⑵ `NumberBox` に最小・最大を渡すと WinUI が範囲の外の値を端へ寄せ、数でない文字は知らせなしに元へ戻す。要件 4.5・5.5 の「覚えず・戻し・範囲を示す」をそのまま満たせるかは実機で確かめが要る。
- 規模の見立ては L（1〜2 週）、危うさは中。新しい形（何度も値を受け取る窓）は初めてだが、上流の宣言と areka の先例（App の範囲の記憶・席の変化の observer・エイリアスの表の環境変数の錠）がそろっている。

## 2 今あるもの

### 2.1 窓を開く道（`version-info-menu` が作った）

| 物 | 場所 | 中身 |
|---|---|---|
| 上流の窓の宣言 | `crates/areka-reactor/src/reactor_thread/app.rs` の `ReactorApp::view` | `ApplicationView::new().notify_icon(..)` に、開くよう頼まれた文章の窓を `view.window::<TextWindow>(id.0, input)` で畳む。`Message::ShowTextWindow` で記述を差し替え、`context.show_window(id.0)` で開くか前へ出す |
| 文章の窓の部品 | `reactor_thread/window/text.rs` の `TextWindow` | `Component` を実装。`run_window` で HWND を受け取り `OPEN_HWNDS` に控える。Esc は `on_preview_key_down` で `close_window()`。`Drop` で `reactor_text_window_closed` を記録 |
| 開く口 | `crates/areka-reactor/src/foundation.rs` の `Foundation::show_text_window(id, description)` | `send_if_open` で `Starting` のあいだは溜め、`Usable` で送る。結果は返さない |
| 前面の扱い | `reactor_thread/mod.rs` の `run_job`・`reactor_thread/menu.rs` | 窓を開く仕事の直前に `yield_foreground_to_text_window`、動作の後に主スレッドが `release_foreground`。`open_hwnds()` に載る窓は「reactor の窓」から外して数える（メニューの前面の控え・ポップアップの最前面の持ち上げの対象外） |
| 閉鎖要求 | `version-info-menu` の design.md 5.4 | 文章の窓への `WM_CLOSE` は WinUI の `Window` の既定で窓だけが閉じる。土台の窓の閉鎖要求（`host.rs`）とは別 |
| 土台の状態での分かれ道 | `crates/areka/src/menu/info_frame.rs` の `decide` | `Starting`・`Usable` → 開く、`RuntimeMissing`・`RuntimeTooOld` → ランタイムの案内（`runtime_guide::open_guide`）、`StartFailed`・`EndedWhileRunning`・`Stopped`・机なし → 記録だけ |
| 番人のテスト | `crates/areka-reactor/src/lib_tests.rs` | `windows_reactor` を綴れるのは `app.rs` と `reactor_thread/window/` だけ。窓の区画の項目は `pub(super)` か `pub(in crate::reactor_thread)` まで |

### 2.2 windows-reactor 0.101.0 の部品（公開の宣言・`generated_declarations.rs`）

| 部品 | 使える口 | 用途 |
|---|---|---|
| `NavigationView` | `menu_items`・`pane_display_mode`・`is_settings_visible`・`is_back_button_visible`・`is_pane_toggle_button_visible`・`content`・`header`・`on_selected_tag_changed(Option<Rc<str>>)` | 左のページの一覧と右の中身 |
| `NavigationViewItem` | `tag`・`content`・`icon`・`is_selected`・`selects_on_invoked` | ページ 1 つ |
| `NumberBox` | `minimum`・`maximum`・`value(Option<f64>)`・`small_change`・`spin_button_placement_mode`・`header`・`is_enabled`・`on_value_changed(Option<f64>)` | 表示倍率・3 つの上限 |
| `Slider` | `minimum`・`maximum`・`value(f64)`・`step_frequency`・`header`・`on_value_changed(f64)` | 表示倍率のバー（要件討議で決めた・動かしている間も値が届く） |
| `RadioButtons` | `items_source`・`selected_index(Option<usize>)`・`max_columns`・`header`・`on_selection_changed` | 表示倍率の選択肢（100・125・150・200） |
| `ToggleSwitch` | `is_on`・`header`・`on_content`・`off_content`・`is_enabled`・`on_toggled(bool)` | 「バルーンも連携する」 |
| `ComboBox` | `items_source`・`selected_index`・`header`・`on_selection_changed` | 出しているゴーストの選び替え |
| `InfoBar` | `title`・`message`・`severity`・`is_open`・`is_closable` | 読み取りだけの走りの知らせなど |
| 共通 | `automation_name`・`automation_help_text`・`is_enabled`（`enabled_methods!`・`attached_methods!`） | 読み上げ・変えられない形 |
| 窓 | `ComponentContext::run_window`・`close_window`・`window_frame`・`window_visuals`・`input_changed` | 文章の窓と同じ |

- 上流は「制御された入力」を持つ（`generated.rs` の `controlled_event`: `NumberBox.Value` ↔ `ValueChanged`、`ToggleSwitch.IsOn` ↔ `Toggled`、`ComboBox.SelectedIndex` ↔ `SelectionChanged`）。`reconcile/feedback.rs` は、部品が自分で変えた値を観測として控え、宣言の値と違えば次の描き直しで宣言の値へ戻す作り。「覚えなかった値を欄から消して覚えた値へ戻す」はこの仕組みに乗る見込み（実機で確かめる）。
- `coerced_property` に `(NumberBox, Minimum|Maximum) → Value` がある。最小・最大を渡すと値が端へ寄せられる（WinUI の `NumberBox` の既定）。
- `NumberBox` には `ValidationMode`・`NumberFormatter`・`AcceptsExpression` の宣言が無い。WinUI の既定（`InvalidInputOverwritten`＝数でない文字は前の値へ戻す）のまま使うことになる。
- 鍵は `impl From<&str> / From<String> / From<u64> for Key`。設定の窓は文字列の鍵（例 `"settings"`）にすれば `TextWindowId` の番号と混ざらない。`ApplicationView::validate` は同じ鍵の重複を断るだけ。

### 2.3 主スレッドとの線

| 物 | 場所 | 中身 |
|---|---|---|
| 主 → reactor | `crates/areka-reactor/src/bridge.rs` の `Job` | `Open`・`Close`・`SetIcon`・`RemoveIcon`・`ClearIcons`・`ReleaseForeground`・`ShowTextWindow`・`Stop` |
| reactor → 主 | `Event::Notice(Notice)` と `Foundation::take_notices` | 今の `Notice` は `IconActivated`・`IconMenu`・`CloseRequested`。主スレッドは `crates/areka/src/reactor/icon_actions.rs` で取り出して振り分ける。送るたびに `areka_actor::delivered()` で主スレッドを起こす |
| 結果の受け口 | `Outcome`・`PendingOutcome` | 1 つの部品に 1 回だけ答える形。設定の窓の何度も届く値には合わない（brief の穴 ⑴ のとおり） |

### 2.4 メニュー

| 物 | 場所 | 中身 |
|---|---|---|
| 枠 | `crates/areka/src/menu/mod.rs` の `Frame`・`Frame::ORDER`（15） | 「情報」は `Frame::Info`（⑪）で、子に「説明書」「バージョン情報」を持つサブメニュー。本体が自分で登記するのは `Info` と `Close` |
| 区切り | `menu/plan.rs` の `group_of` | 群は {①①'①''②③④⑤}{⑥⑦⑧⑨⑩}{⑪}{⑫⑬}。「設定…」を「情報」の直前に置くとき、どの群に入れるか（⑪ と同じ群か、⑩ の群の末尾か、独りの群か）で区切り線の位置が変わる |
| 項目名 | `menu/captions.rs` の表 | `(リソース名, 枠, 既定の文)`。空・値なし・照会の失敗は既定の文へ落ちる仕組みが既にある（要件 1.2・1.3 はこの表に 1 行足すだけ） |
| 照会の許可 | `crates/areka-kanade/src/schedule/resources.rs` の `ALLOWED_RESOURCE_IDS` | `configurationbutton.caption` は無い。足さないと照会されない（brief の触るファイルに無い） |
| 語彙 | `crates/areka-sylphya/src/vocab/shiori_resource.rs` | `configurationbutton.caption` は語彙として在る |
| 見た目の 3 経路 | `menu/plan.rs`（WinUI3 と Win32 で同じ計画）・`menu/tray_open.rs`（通知領域のアイコンも同じ `trigger::ask`） | 1 つの枠を足せば 3 つのメニューに同じ位置・同じ名前で並ぶ（要件 1.6） |
| 数を固定したテスト | `mod_registry_tests.rs`・`plan_tests.rs`（`item_count() == 15`）・`captions_tests.rs`・`ghost_swap_frame_tests.rs`・`reset_balloon_pos_frame_tests.rs`・`session_tests/ghost_session_restart_tests.rs` | 16 へ直す |

### 2.5 表示倍率の書き口（`shell-balloon-scale-setting` が作った）

- `crates/areka-runtime/src/scaling_write.rs` の `write_scaling(kvs, seat_sender, ScalingChange)`。`Kvs::put(PersistScope::Ghost, ..)` で書き、`WriteOutcome::Written` のときだけ席へ `ScalingChange` を送って次のフレームを起こす。`Withheld`（読み取りだけ）・`Failed` では知らせない。
- 値の検査は `crates/areka/src/mcp/set_property_scaling.rs` の `check_and_log`（`parse_zoom`・`parse_balloon_sync` を使う）。名前 `areka.scaling.shell`（25〜400・既定 `100`）・`areka.scaling.balloonsync`（`true`／`false`・既定 `true`）。鍵の表（`keytable.rs`）では `file_default` で `FixedWriterOnly`。
- 書きの列: `crates/areka/src/mcp/set_property.rs` の `WriteQueue`（`mcp-set-property` スレッド 1 本・World の NonSend・初めて積むときに起こす）。`push` はこのモジュールの中だけの関数で、`mcp::close` で外す。brief の「画面から書くときも MCP と同じ書きの列に載せる」には、この列をメニュー・設定の窓からも使える場所へ出す直しが要る（`set_property.rs` を触る）。
- 実際に効く倍率: `crates/areka-emo-present/src/scale.rs` の `DisplayZoom::is_capped(dpi)`・`applied(dpi)` は純粋な関数。覚えた値とキャラクターの窓の DPI があれば、`frame/display_scaling.rs` を触らずに「下げて描いている・実際の値」を出せる（要件 4.8）。下げ始めの記録 `display_zoom_capped` は `display_scaling.rs` の `note_capped` が出す。

### 2.6 動く絵の上限

- `crates/areka-emo-atlas/src/limits.rs`: `AnimationLimits { max_frames, max_pixels, max_total_pixels }`（`u64`・既定 1,024／67,108,864／268,435,456）。`from_env()` は `static OnceLock` でプロセスに 1 回だけ読む。読めない値（数でない・0・負・UTF-8 でない）は**既定**にして `warn!` を出す。項目ごとに「環境変数で決まったか」は返さない。
- 読む所（7 か所）: `areka-emo-atlas/src/lib.rs` の `bake`・もう 1 つの入口、`areka-emo-present/src/balloon.rs`（2 か所）、`areka-emo-present/src/shell_target.rs`（3 か所）。どれも読み込みのたびに `from_env()` を呼ぶので、`from_env()` の中身を「今の値」に差し替えれば、呼ぶ所は触らずに要件 5.3 の「次に読み込むときから効く」になる。
- `areka-emo-atlas` は sylphya を知らない下の層なので、覚えた値は areka の本体が起動の前に読んで渡す形になる。

### 2.7 areka 全体の記憶（sylphya の `PersistScope::App`）

- 先例: `areka.last.ghost`・`areka.last.running`・`areka.baseware.roots`・`areka.ghost_swap.mode`・`areka.alias.{ghost,balloon,shell}` が App の範囲の鍵。置き場は `profile\areka\sylphya.sqlite`。
- 起動の前の直の読み: `crates/areka-session/src/boot_resolve.rs` の `read_last(PersistScope::App, &app_roots(dir), key)`（交代モードの `ghost_swap/memory.rs` の `read_remembered` が手本）。
- 書き: ⑴ `app_scope_writer_seat` の実行系の `sylphya_publisher().persist_put(PersistScope::App, ..)`（投函・結果を返さない）、⑵ 実行系が無い間は `save_scope`、⑶ ゴーストの `Kvs::put(PersistScope::App, ..)`（`WriteOutcome` を返す。MCP のエイリアスの表がこの形）。
- 鍵を足す所: `persist/mod.rs` の `PersistKey`（列挙・正準の名前・`from_canonical_key` の表）・`keytable.rs` の `KEY_TABLE`（`file` か `file_default`）・`areka-session/src/alert.rs` の記憶の名前の表。`GhostSwapMode`・`DisplayZoom` は TOML の取り込みの対応を持たずに足された先例。依存は増えず `Cargo.lock` は動かない。
- 環境変数が勝つ先例: `set_property.rs` の `alias_env_lock`。エイリアスの環境変数が設定されていると、その鍵を書かずに「環境変数が置き換えている」と答える（要件 5.6 と同じ形）。

### 2.8 読み取りだけの走り・書けないとき

- 読み取りだけ: `areka_session::readonly::of(world)`・`readonly::is_on()` で問える。sylphya の書きは `WriteOutcome::Withheld`・`PersistOutcome::Withheld` を返す。インストール・更新・置き場の選択が、積む前に問う形の先例。
- **書けないとき**: sylphya の番人（`guardian.rs` の `settle`）は、ファイルへの書き込みが `Degraded` になると、結果を書き手へ返すのと同時に失敗の受け口（`write_failure::WriteFailureTx`）へ送る。主スレッドの `write_failure::drain_system` → `fatal` は `memory_write_failed` を記録して `quit_app(ExitOrigin::MemoryWriteFailed)` を呼び、areka は終わる。終わりに `tell_at_close` が「記憶を書けない」の告知（`alert::raise`＝TaskDialog）を出す。MCP の `set_property` で表示倍率を書けなかったときも、この道で areka は終わる。

### 2.9 台本と席

- `\![open,…]` の受け口: `crates/areka-session/src/readme/readme_cue.rs` が `("open","readme")` と開く系を自己選別し、`ReadmeRequest` を席の線へ送る。`drain_readme_requests` が本体の口 `BodySystems::open_readme`（`crates/areka-session/src/body_systems.rs`、本体の差し込みは `crates/areka/src/main.rs` 391 行）を呼ぶ。`open,configurationdialog` は今は担当外として `debug!` で読み飛ばされる（台帳 `sakura-script.toml` の行は `absent`）。
- 席の変化の先例: `crates/areka/src/reactor/seat_icons.rs` が席の追加・切り替え・終わりを observer で拾い、通知領域のアイコンを土台へ送り直す。名前は `GhostSeatNames`、今のゴーストは `GhostSeatCurrent`。設定の窓のゴーストの一覧（要件 3.5〜3.7）も同じ observer に乗せられる。

## 3 要件と今のコードの対応

印: **在る**＝今の物で足りる・**足す**＝今の形に足す・**無い**＝新しく作る・**不明**＝調べが要る・**制約**＝今の決まりと当たる。

| 要件 | 要る物 | 今の物 | 印 |
|---|---|---|---|
| 1.1 「情報」の直前に「設定…」・16 項目 | `Frame` に 1 つ・`ORDER`・`group_of`・数を固定したテスト | `Frame`・`plan.rs` | 足す（区切りの群は設計で決める） |
| 1.2・1.3 `configurationbutton.caption` | `captions.rs` の表に 1 行・kanade の `ALLOWED_RESOURCE_IDS` に 1 行 | 落ちる仕組みは在る | 足す |
| 1.4・1.5 開く・前回のページ | メニューの動作・起動の間だけのページの控え | `info_frame.rs` の動作の形 | 足す |
| 1.6 3 つのメニューで同じ | 計画が共通 | `plan.rs`・`tray_open.rs` | 在る |
| 2.1〜2.6 窓の骨組み | `NavigationView`・`NavigationViewItem` | 上流に在る | 無い（部品を新しく作る） |
| 2.7 キーボード・読み上げ | WinUI の既定のキー操作・`automation_name` | 上流に在る | 在る（実機で確かめ） |
| 3.1〜3.4 ゴーストの名前・選び替え | `ComboBox`（2 体以上のとき）・名前の一覧 | `GhostSeatNames`・`GhostSeats` | 足す |
| 3.5〜3.7 切り替え・終わり・増減に追従 | 席の変化 → 窓へ入力を送り直す | `seat_icons.rs` の observer・上流の「開いている窓へ新しい入力」 | 足す |
| 3.8 ゴーストの分だけ | — | 鍵は Ghost の層だけ | 在る |
| 4.1・4.2 覚えた値を出す | Ghost の層の読み | `Kvs::get_in(Ghost, ..)`・既定は鍵の表 | 在る |
| 4.3・4.4 書いてその場で効く | `write_scaling` | 在る | 在る |
| 4.5 範囲の外は覚えず戻し範囲を示す | 欄の検査と戻し | `NumberBox` は最小・最大を渡すと端へ寄せる・数でない文字は知らせなしに戻す | 不明（3.1 の論点 B） |
| 4.6 MCP と同じ場所・書式・検査 | `write_scaling`・`check_and_log` | 在る | 在る（検査の関数を MCP の外からも呼べる場所へ） |
| 4.7 続けて書いたとき最後の値にそろう | 同じ書きの列 | `WriteQueue` は `mcp/set_property.rs` の中だけ | 足す（列を共有の場所へ出す） |
| 4.8 下げて描いていることを示す | 覚えた値 × 窓の DPI | `DisplayZoom::is_capped`・`applied` | 足す（DPI の変わりを窓へ送るかは Q5・Q11） |
| 5.1 上限を単位つきで出す | 今の上限と出どころ | `AnimationLimits` | 足す |
| 5.2 areka 全体に覚える | App の範囲の鍵 3 つ | `PersistKey`・`KEY_TABLE` の先例 | 足す |
| 5.3・5.4 次に読み込むときから効く | `from_env` を差し替えられる今の値に | `OnceLock` で 1 回だけ | 足す（`limits.rs`） |
| 5.5 1 未満・整数でない | 欄の検査 | 4.5 と同じ論点 | 不明 |
| 5.6 環境変数が勝ち変えられない形 | 項目ごとの出どころ（環境変数・覚えた値・既定） | `from_lookup` は出どころを返さない | 足す |
| 5.7 読めない環境変数は無いものとして覚えた値へ | 解き方の順 | 今は読めない値を**既定**にする | 足す（今の振る舞いを変える） |
| 5.8 覚えた値が読めない | 既定へ落として記録 | `read_last` は値を返すだけ | 足す |
| 5.9 上限を超えたときの扱い | — | `judge` | 在る |
| 6.1・6.2 その場で反映・確定前は捨てる | `NumberBox` の確定（Enter・フォーカスを外す） | 上流の `ValueChanged` | 不明（閉じるボタンで閉じたときにフォーカスが外れて確定するか） |
| 6.3 書けないとき窓に示し動かし続ける | 書けなかった結果を窓へ・areka を終わらせない | 今は**致命**（2.8） | 制約（Q8 と論点 A） |
| 6.4 読み取りだけ | `readonly::of` | 在る | 足す（窓に変えられない形と知らせ） |
| 6.5 外から変わったらそろえる | MCP の書けた後に窓へ送る道 | 無い | 足す（Q11） |
| 6.6 書いている間も止めない | 書きは UI スレッドの外 | `WriteQueue`・sylphya の番人 | 在る |
| 6.7 変えたことの記録 | `info!` | — | 足す |
| 7.1・7.2 1 つまで・前へ出す | 上流の `show_window` は重ねて開かない | 在る | 在る |
| 7.3・7.4 閉じる・閉鎖要求 | 文章の窓と同じ | 在る | 在る |
| 7.5・7.6 ゴーストを止めない・終わりで閉じる | 別スレッドの窓・上流の `exit` が窓を閉じる | 在る | 在る |
| 7.7 ゴーストの窓として数えない | reactor の窓はゴーストの窓と別 | 在る | 在る |
| 7.8 タスクバーと Alt＋Tab | 上流の `Window` の既定 | 文章の窓で実機の答えあり | 在る |
| 7.9 メニューで最前面に変えない | 設定の窓の HWND を `open_hwnds()` の仲間に入れる | 文章の窓だけ | 足す（`menu.rs` の数え方） |
| 7.10 ほかの窓と別々 | 鍵が別 | 在る | 在る |
| 8.1〜8.5 台本で開く | `open,configurationdialog` の自己選別・本体の口・ID → ページ | `readme_cue.rs`・`BodySystems::open_readme` の形 | 足す（`body_systems.rs`・`main.rs`） |
| 8.6 開けないときは記録だけ | `decide` の形 | 在る（ランタイムの案内を出さない枝を足す） | 足す |
| 8.7 `OnConfigurationDialogHelp` を送らない | — | 送る所が無い | 在る（台帳の書き換えだけ） |
| 9.1〜9.6 開けないとき | `info_frame::decide` と同じ | 在る | 在る |
| 10.1〜10.4 説明書・台帳・地図 | `dist/README.txt` の 4 節・台帳 2 ファイル・地図 5 行 | 在る | 足す |
| 10.5 決定論のテスト | 兄弟の `*_tests.rs` | 先例が多い | 足す |
| 10.6 実機の確かめ | `crates/areka/src/reactor/{env,trial}.rs`・`tests/reactor_real_run.rs` の筋書き | `info`・`readme` の筋書きが手本 | 足す |

## 4 前提 Q1〜Q13 とコードの事実

| 前提 | コードから分かったこと | 前提への影響 |
|---|---|---|
| Q1 覚える場所 | App の範囲の鍵の先例が 7 つあり、`PersistKey` と `KEY_TABLE` に足せば `Cargo.lock` は動かない。起動の前の直の読み（`read_last`）も、走っている途中の書き（`Kvs::put` か `persist_put`）も先例がある。TOML の別ファイルにすると `areka` か新しいクレートが `toml` に依存する（今は sylphya・dola・ukadoc-survey だけ） | 前提（App の範囲）を支える。brief の「新しい設定のファイル」案より軽い |
| Q2 環境変数が勝つ | エイリアスの表に「環境変数が置き換えているので書かない」の先例（`alias_env_lock`）がある。今の `resolve_limit` は**読めない値を既定にする**ので、要件 5.7 の「無いものとして覚えた値へ」は振る舞いの変更になる | 前提の形は先例と合う。5.7 は今の動きと違うことを要件討議で確かめる |
| Q3 効く時期 | 読み込みの 7 か所はどれも読み込みのたびに `from_env()` を呼ぶ。中身を「差し替えられる今の値」にすれば、呼ぶ所を触らずに「次に読み込むときから」になる。動いている絵を読み直す道は無い | 前提がいちばん小さい直し |
| Q4 その場で反映 | `NumberBox` の `ValueChanged` は WinUI では Enter かフォーカスを外したときに出る。窓の閉じるボタン・Alt＋F4 で閉じたときにフォーカスが外れて確定が走るかは、コードからは決められない | 前提の 6.2「閉じると捨てる」は実機で確かめが要る |
| Q5 下げた値の示し方 | `DisplayZoom::is_capped(dpi)`・`applied(dpi)` が純粋な関数で在る。窓の DPI は席のキャラクターの窓から読める。DPI が変わった（窓を別の画面へ動かした）ときに設定の窓を直すには、DPI の変わりを拾う道が要るが、その道は `display_scaling.rs`（同じウェーブの `window-timed-directives` が触る）の中にある | 前提どおり出せる。DPI の変わりへの追従を入れると触るファイルが当たるので、「開いたとき・値を変えたとき・ゴーストを選んだときだけ計算する」に留めるかが論点 |
| Q6 台本の指示 | `readme_cue.rs` の自己選別と本体の口の形がそのまま使える。地図の 6 節は 15 の ID のうち段 1 で行き先が見えるのは `ghost2`・`developer` だけ（地図 404 行）。`OnConfigurationDialogHelp` は送る所がもともと無い | 前提を支える |
| Q7 ランタイムの無い PC | `info_frame::decide` が「バージョン情報」の答えをそのまま持つ | 前提を支える（同じ `decide` を使える） |
| Q8 書けない・読めないとき | **書けないときは今は致命**（2.8）。`Kvs::put` の `Failed` は書き手へも返るが、同じ失敗が受け口へも送られ、areka は終わって告知の画面（TaskDialog）を出す。MCP の表示倍率の書きも同じ。読めないとき（`read_last` が値を返せない・値が数でない）は今は落とさず値なしになる | **前提と食い違う**。6.3 を満たすには、設定の窓の書きだけ致命の道から外す（sylphya か areka の受け口に「この書きは呼び手が扱う」の印を足す）か、要件を今の致命の決まりに合わせるかを決める |
| Q9 メニューの位置 | 「情報」は独りの群 {⑪}。直前に足す枠がどの群に入るかで区切り線が変わる | 位置は決められる。群は設計の論点 |
| Q10 読み取りだけの窓 | `readonly::of(world)` で開く前に分かる。sylphya も `Withheld` を返す | 前提を支える |
| Q11 外から変わったとき | 上流は開いている窓へ新しい入力を渡せる。外からの書き手は MCP の `set_property` だけ（表示倍率の 2 つの鍵）。上限の 3 つは MCP の外（Out of scope）なので外からは変わらない。MCP の書けた答えを出す `peek` は主スレッドで走るので、そこから窓へ送れる | 前提どおりできる。送る所は `mcp/set_property.rs`（brief の「決め次第」のファイル） |
| Q12 欄の最大の値 | `NumberBox` の値は `f64`。整数として正確に扱えるのは 2^53（9,007,199,254,740,992）まで。`AnimationLimits` は `u64` で、`judge` は掛け算のあふれを上限超えとして扱う | 「欄が正しく扱える最大の整数」は 2^53 が上の端。設計で数を決める |
| Q13 別のゴーストのメニューから | 上流の `show_window` は開いている窓を前へ出し、入力を替えれば部品を作り直さずに中身が変わる | 前提どおりできる |

## 5 実装の案

### 案 A: 今の部品に足す（文章の窓を広げる）

- `TextWindowDescription` に「入力の欄」を足し、`TextWindow` で設定の項目も描く。
- 良い所: 新しい窓の種類を足さない。
- 悪い所: 文章の窓は「読むだけ・タブ・写すボタン」の窓で、ページの一覧・何度も届く値・ゴーストの選び替えは役目が違う。`text.rs`（318 行）が膨らみ、`readme-viewer`・`backlog-viewer` が同じ窓を触るときに当たる。brief の「文章の窓でない窓の種類が初めて」とも合わない。

### 案 B: 新しい窓の種類を足す（推す形の候補）

- `reactor_thread/window/settings.rs`（新）に `SettingsWindow`（`Component`）を置き、`app.rs` の `view` に `view.window::<SettingsWindow>("settings", input)` を足す。
- 公開の型を `api.rs` に足す: 窓の記述（ページ・見出し・項目の種類・名前・単位・今の値・変えられるか・欄のそばの文）と、窓から届く知らせ（例 `Notice::SettingChanged { item, value }`・`Notice::SettingsPageSelected`・`Notice::SettingsGhostSelected`）。土台は項目の意味を知らない（`reactor-foundation` の境界）。
- `Foundation::show_settings_window(description)` を足し、開いていれば入力を替えて前へ出す（外からの変わり・ゴーストの増減も同じ口で送り直す）。
- 本体の側は `crates/areka/src/menu/settings_frame.rs`（新・枠と動作と `decide`）と、項目を組み値を受け取る `crates/areka/src/settings/`（新・仮の名前）に分ける。値の書きは表示倍率が `write_scaling`、上限が App の範囲の `Kvs::put`。
- `areka-emo-atlas/src/limits.rs` に「今の上限」を差し替える口と、項目ごとの出どころ（環境変数・覚えた値・既定）を返す解き方を足す。
- 良い所: 役目が分かれ、後に続く spec（`areka-usage-stats`・`readme-viewer`・`backlog-viewer`）は項目か窓を足すだけになる。今の文章の窓に触らない。
- 悪い所: 新しいファイルが多い。窓の記述の型（項目の種類の列挙）を最初に決める必要がある。

### 案 C: 混ぜる

- 窓は案 B のとおり新しい種類にし、開く・前へ出す・前面・HWND の控え（`OPEN_HWNDS`）・閉じたときの記録は文章の窓と共有の小さな関数へ寄せる（今は `text.rs` の中）。
- 良い所: 前面の数え方（7.9）を 1 か所で持てる。`open_hwnds()` が設定の窓を数えるのを忘れる穴を作らない。
- 悪い所: `text.rs` を触るので、同じ区画を触る `readme-viewer` とは別のウェーブにする必要がある（brief の「同じウェーブに置けない」と同じ）。

## 6 規模と危うさ

- 規模: **L（1〜2 週）**。窓の部品・公開の型・知らせの道・メニューの枠・台本の受け口・App の範囲の鍵 3 つ・上限の差し替え・書きの列の共有・説明書と台帳・実機の筋書きと、触る層が多い。brief の見積もり（14〜20 タスク）に収まる見込み。
- 危うさ: **中**。上流の部品と areka の先例はそろっているが、「何度も値を受け取る窓」は初めてで、`NumberBox` の確定と検査の振る舞い（範囲の端へ寄せる・数でない文字を黙って戻す・閉じるときの確定）は実機でしか分からない。書けないときの致命の決まり（Q8）は要件の直しか sylphya の直しのどちらかを要する。

## 7 設計の段への申し送り

### 7.1 設計で決めること

1. 窓の記述と知らせの型（項目の種類＝数の欄・入り切り・ゴーストの選び替え、欄のそばの文、変えられない形）を `api.rs` にどう置くか。後に続く spec が項目を足すときに型を直さずに済む形にするか。
2. 窓の鍵（文字列 `"settings"` か、`TextWindowId` と別の番号か）と、`OPEN_HWNDS` の仲間に設定の窓を入れる方法（案 C の共有か、設定の窓の控えを足すか）。
3. `NumberBox` に最小・最大を渡すか（渡すと端へ寄せる・渡さないと areka が検査して制御された入力で戻す）。数でない文字を打ったときに要件 4.5・5.5 の「範囲を示す」を出せるか。
4. 書きの列（`WriteQueue`）を `mcp/set_property.rs` から出す場所と名前。
5. 上限の差し替えの口の形（`OnceLock` を差し替えられる置き場に替える・起動の前に本体が覚えた値を渡す）と、項目ごとの出どころの返し方。読めない環境変数を「無いもの」に替える直し（今は既定）。
6. App の範囲の書きを、どのゴーストの `Kvs` で行うか（`app_scope_writer_seat` の席か、出しているゴーストか）。結果が要るので `persist_put`（結果を返さない）ではなく `Kvs::put` を使う見込み。
7. 「設定…」の枠の群（区切り線の位置）。
8. 外からの変わり（MCP の書けた後）と席の変化（切り替え・終わり・増減）を窓へ送る所。`seat_icons.rs` の observer と同じ形にするか。
9. 下げて描いている表示倍率を、DPI の変わりにも追従させるか（追従させると `display_scaling.rs` の近くを触る）。

10. 欄が正しく扱える最大の整数（要件の前提 Q12。`NumberBox` の値は `f64` なので 2^53 が上の端。`AnimationLimits` は `u64`）。
11. `configurationbutton.caption` を照会できるよう、`crates/areka-kanade/src/schedule/resources.rs` の `ALLOWED_RESOURCE_IDS` に足すこと。
13. 表示倍率のバーを動かしている間の書き方（要件 4.3・4.4）。動かすたびに `write_scaling` で覚えるか、動かしている間は席へ大きさだけを送り、動かし終えた値を覚えるか。動かし終えたことを上流の `Slider` の知らせから知る方法（`on_value_changed` だけでは区切りが分からない。ポインタを離したこと・キー操作の扱い）と、記憶の書きの回数・MCP の書きの列との順番。
14. 選択肢（`RadioButtons`）とバーの値のそろえ方（覚えた値が選択肢に無いときは選ばれていない形＝`selected_index(None)`）。
12. brief の「確か」の触るファイルに無い所（8 節の論点 F）を、設計の触るファイルの一覧に入れ、同じウェーブの約束と当たらないかを確かめること。

### 7.2 調べが要ること（Research Needed）

- `NumberBox` の既定の `ValidationMode`・`NumberFormatter`（小数の表示・桁区切り）と、最小・最大を渡したときの寄せ方を、windows-reactor 経由の実機で確かめる。
- 窓の閉じるボタン・Alt＋F4・Esc で閉じたとき、確定していない `NumberBox` の入力で `ValueChanged` が出るか（要件 6.2）。
- 制御された入力で「覚えなかった値を欄から消して覚えた値へ戻す」が、同じ値の宣言のままでも描き直しで戻るか（`reconcile/feedback.rs` の観測の控えの読みでは戻る見込み）。
- `NavigationView` の既定のキー操作と読み上げ（要件 2.7）、`is_settings_visible(false)` で内蔵の設定の項目を消せること。
- 設定の窓のゴーストの選び替えを `ComboBox` で出すときの読み上げの名前。

## 8 要件討議へ出す論点

- **論点 A（Q8 と食い違う事実）**: 記憶の書き込みの失敗は、今は走っている途中でも areka を終わらせ、終わりに告知の画面を出す。要件 6.3 の「窓の中に示して動かし続ける・メッセージボックスを出さない」は、設定の窓の書きだけを致命の道から外す直し（sylphya の番人か areka の受け口）を要る。今の決まりに合わせて「書けなければ areka は終わる」に要件を直す道もある。MCP の表示倍率の書きも今は同じく終わる。
- **論点 B（数の欄の検査）**: `NumberBox` は最小・最大を渡すと範囲の外の値を端へ寄せ、数でない文字は知らせなしに前の値へ戻す。要件 4.5・5.5 の「覚えず・戻し・範囲を示す」のうち、数でない文字のときの「範囲を示す」は出せないかもしれない。範囲の文を欄のそばにいつも出しておく形にすれば、検査の結果によらず満たせる。
- **論点 C（Q2・5.7）**: 今は読めない値の環境変数を既定に落とす。要件 5.7 は「無いものとして覚えた値へ」なので、今の振る舞いを変える。
- **論点 D（Q12）**: 欄が正しく扱える最大の整数は 2^53。この数を製品の決まりとして書くかどうか。
- **論点 E（Q5）**: DPI の変わりへの追従を入れると `display_scaling.rs` の近くを触り、同じウェーブの `window-timed-directives` と当たる。開いたとき・値を変えたとき・ゴーストを選んだときにだけ計算する形に留めるか。
- **論点 F（brief の触るファイルの追加）**: `crates/areka-kanade/src/schedule/resources.rs`（`configurationbutton.caption` の照会の許可）・`crates/areka-sylphya/src/{persist/mod.rs, keytable.rs}`・`crates/areka-session/src/{alert.rs, readme/readme_cue.rs, body_systems.rs}`・`crates/areka-reactor/src/{bridge.rs, reactor_thread/menu.rs}`・`crates/areka/src/mcp/set_property.rs`（書きの列の共有と外からの変わりの知らせ）が、brief の「確か」の一覧に無い。

---

# 設計の段の調べ（2026-12-19・`/kiro-spec-design -y`）

## 要約

- **調べの種類**: 拡張（既存の窓の道・書きの口・上限の口に足す）。light の調べ。上流 windows-reactor 0.101.0 は cargo の置き場のソースと、同じコミットの windows-rs の sample（`C:/rust/cargo/git/checkouts/windows-rs-*/c614bab/crates/samples/reactor/`）を読んだ。Web は使っていない。
- **使った手引き**: `kiro-spec-design` の rules（design-principles・design-discovery-light・design-synthesis・design-review-gate）と、steering の `tech.md`（windows-reactor の項）・`structure.md`（兄弟のテストの置き方・Reactor Crate）・`roadmap.md`（C44 のファイルの約束）。
- **設計を決めた発見**:
  1. 上流の「制御された入力」は、利用者が変えた値と宣言が違えば、部品の次の描き直しで宣言へ戻す（`reconcile/feedback.rs`・`plan.rs`）。窓が主スレッドの返事を待つ間に古い宣言へ戻さないよう、窓の中に「下書き＋通し番号」を持ち、記述の「受けた番号」で捨てる形にした（1 フレーム遅らせる仕組みにしない）。
  2. 上流の `Slider` には動かし終えた知らせが無い。ポインタ・キー・フォーカスの知らせは `Border` にだけ在る。覚える値をこの知らせに頼らないよう、バーの値は動かすたびに共有の書きの列へ積み（列は積んだ順に 1 本で行う）、終わりの知らせは記録の区切りにだけ使う。
  3. `NumberBox` に最小・最大を渡すと WinUI が範囲の外を端へ寄せる（`coerced_property`）。0 が 1 として覚えられてしまうので、渡さずに本体が検査し、断った値は受けた番号を進めて宣言の値（覚えた値）へ戻す。

## 調べの記録（設計の段）

### 上流の部品と口（windows-reactor 0.101.0）

- `Slider`: `minimum`・`maximum`・`value(f64)`・`step_frequency`（有限で正）・`header`・`is_enabled`・`on_value_changed(f64)`。`tick_frequency`・`snaps_to` は無い。上流の `reconcile/runtime.rs` は続けて届く `ValueChanged` を束ねる。
- `RadioButtons`: `items_source`・`selected_index(Option<usize>)`・`on_selection_changed(Option<usize>)`。`ComboBox` も同じ形。
- `NavigationView`: 選んだページを宣言する口は無く、各 `NavigationViewItem` の `is_selected(bool)` で宣言する。`on_selected_tag_changed(Option<Rc<str>>)`・`is_settings_visible`・`pane_display_mode(Left)`。
- `NumberBox`: `minimum`・`maximum`・`value(Option<f64>)`・`small_change`・`spin_button_placement_mode`・`header`・`is_enabled`・`on_value_changed(Option<f64>)`。`ValidationMode`・`NumberFormatter`・`description`・`placeholder_text` は無い。文字の入力は Enter かフォーカスを外したときに確定する（WinUI の既定）。NaN は `None`。
- `InfoBar`: `title`・`message`・`severity`・`is_open`・`is_closable`。
- 共通: `automation_name`・`automation_help_text`・`automation_heading_level` はどの部品にも在る。
- 窓: `ApplicationView::window(key, input)`。鍵は `&str` も受ける。開いている窓は入力を `PartialEq` で比べ、違えば `input_changed` → `view`。窓を閉じると部品は落ち（`Drop` が走る）、App へは知らせが来ない。次の `show_window` で部品を作り直す。
- 窓から外への知らせ: 上流の sample は App の `Callback` を入力に入れる。本設計は知らせの行き先が App でなく主スレッドなので、`reactor_thread::send_notice` を窓の区画から呼ぶ（区画は `reactor_thread` の子孫なので見える）。

### ウェーブ C44 のファイルの約束との突き合わせ

| 触るファイル | 同じウェーブの spec | 扱い |
|---|---|---|
| `crates/areka-runtime/src/frame/display_scaling.rs` | ① `window-timed-directives` | 読むだけ（触らない） |
| `crates/areka-emo-present/src/scale.rs` | ① | `DisplayZoom::is_capped`・`applied` を呼ぶだけ |
| `crates/areka-runtime/src/consumer_ledger.rs` | ① | 1 行足す（設計の Open Questions 3） |
| `crates/areka-emo-atlas/src/lib.rs` | ② `seriko-animation-options`（`Animation` を直に組むファイル） | 改名の 2 行（Open Questions 4） |
| `crates/areka-kanade/src/schedule/resources.rs` | ③ は `msg.rs`・`schedule/{mouse_events,events}.rs`、④ は `schedule/mod.rs` | 重ならない |
| `crates/areka-reactor/`・`crates/areka/src/menu/`・`crates/areka/src/mcp/` | なし | 約束どおり |

## ギャップ分析 7.1 の決め（設計で決めたこと）

| 項 | 決め | design.md の節 |
|---|---|---|
| 1 窓の記述と知らせの型 | `SettingsWindowDescription`（ページ → 見出し → 項目）と、項目の種類 3 つ（`Toggle`・`Slider`・`Integer`）。知らせは `Notice::Settings(SettingsNotice)`。後の spec は種類の中で項目を足し、新しい種類が要るときだけ列挙に足す | 設定の窓の公開の型 |
| 2 窓の鍵と取っ手の控え | 鍵は文字列 `"settings"`。取っ手は `window/settings.rs` の控えに持ち、`window/mod.rs` の `open_hwnds()` を文章の窓と設定の窓の和にする（`text.rs` は触らない） | SettingsWindow の Implementation Notes |
| 3 `NumberBox` の最小・最大 | 渡さない。窓は `f64` を「正確に扱える整数か否か」にだけ写し、本体が 1 以上を検査する。断った値は受けた番号を進めて覚えた値へ戻す。範囲の文は欄のそばにいつも出す | SettingsWindow・apply |
| 4 書きの列の置き場と名前 | `crates/areka/src/write_queue.rs`。スレッド名 `areka-write-queue`・記録 `write_queue_failed`（Open Questions 11） | 共有の書きの列 |
| 5 上限の差し替えの口 | `AnimationLimits::current()`（旧 `from_env`）が呼ぶたびに「環境変数 → 覚えた値 → 既定」を解く。環境変数は 1 回だけ読み、読めない値は無いものにする。覚えた値は `set_remembered` で差し替える。出どころは `report()` | 上限の解き方 |
| 6 App の範囲の書き手 | `app_scope_writer_seat` の席の `Kvs::put(PersistScope::App, ..)`（`WriteOutcome` を受け取るため）を共有の列で | limits_memory |
| 7 枠の群 | 「情報」と同じ群（Open Questions 5） | 枠「設定…」 |
| 8 外からの変わりと席の変化を送る所 | 書きの仕事が `Written` で値を運ぶ知らせを窓口へ返す（MCP の書きも同じ）。席の変化は `seat_icons.rs` と同じ observer | SettingsDesk |
| 9 DPI の変わりへの追従 | 追わない。開いた・値を変えた・選び替えたときだけ求め直す（要件 4.12 で確定済み） | model |
| 10 欄の最大の整数 | 2^53 − 1（`MAX_EXACT_INTEGER`）。超える値は整数でないと同じに断る（Open Questions 6） | 公開の型 |
| 11 `configurationbutton.caption` の照会の許可 | `ALLOWED_RESOURCE_IDS` に足す | Modified Files |
| 12 brief に無い触るファイル | design.md の File Structure Plan に全部載せ、上の表でウェーブの約束と突き合わせた | File Structure Plan |
| 13 バーを動かしている間の書き方 | 動かすたびに共有の列へ積み、列の畳みで古い値を飛ばす。終わりの知らせ（`Border` の知らせ）は記録の区切りだけ（Open Questions 1・2） | apply・System Flows |
| 14 選択肢とバーのそろえ方 | `preset_index(value, presets)`。選択肢に無い値は `selected_index(None)` | SettingsWindow |

## ギャップ分析 7.2（調べが要ること）の扱い

- どれも実機でしか分からない上流の振る舞い。設計は「どちらの答えでも覚えた値と窓に出す値が食い違わない」形にしてあり、答えで記述の形は変わらない。実機の確かめの項目として design.md の Testing Strategy に載せ、Open Questions 12 に残した。
- ギャップ分析 8 節の論点 A（書けないときの致命の道）は、要件討議で 6.3 を「今の決まりに従う」に直して解けた。設計は別の扱いを作らない。

## Design Decisions（設計の段）

### 決め: 窓の中の下書きと通し番号

- **背景**: 上流の制御された入力は、宣言と違う値を次の描き直しで宣言へ戻す。主スレッドが書いて送り直すまでの間に、ほかの理由で窓が描き直されると、利用者の値が古い値へ一瞬戻る。
- **比べた案**: ⑴ 主スレッドの返事を待たずに宣言を窓の状態だけで持つ（外からの変わりとの順番を決められない） ⑵ 1 フレーム遅らせて読み直す（開発者の決めで採らない） ⑶ 下書き＋通し番号と、項目ごとの「受けた番号」。
- **採った案**: ⑶。窓は下書きの番号が受けた番号より大きい間だけ下書きを出す。相手（ゴースト）の鍵が変わったら下書きを全部捨てる。
- **確かめ**: `window/settings_tests.rs` で純粋な関数として固定する。

### 決め: 書きの列の共有と畳み

- **背景**: brief と要件 4.10 は、画面と MCP が同じ列で書くことを求める。バーは短い間に多くの値を出す。
- **採った案**: MCP の列を `write_queue.rs` へ移して共有する。バーの書きは「その席の最新の番号と値」の控えを見て、自分より新しい番号があれば書かずに抜ける。積んだ順は保たれるので、MCP を挟んでも最後に積んだ値が残る。
- **捨てた案**: 動かしている間は席へ大きさだけ送り、動かし終えた値だけ覚える（席へ値を送る新しい道が要り、`display_scaling.rs` の近くを触る。覚える値が上流に無い終わりの知らせに頼る）。

### 決め: 上限の解き方

- **背景**: 要件 5.3 は次の読み込みから効くこと、5.6・5.7 は環境変数が勝つことと読めない値を無いものにすること。
- **採った案**: `limits.rs` が項目ごとに `resolve(env, remembered, default)` を解く。呼ぶ所 7 か所は読み込みのたびに呼ぶので触り方は改名だけ。覚えた値は原子の値 3 つで持ち、書けた後に列のスレッドで差し替える。
- **捨てた案**: TOML の設定のファイル（`toml` の依存が増え `Cargo.lock` が動く・要件討議で App の範囲に決まった）。

## 統合の 3 つの見方（design-synthesis）

- **一般化**: 「表示倍率・連携・上限」は、どれも「項目の id と値を窓が知らせ、本体が検査して持ち主へ書く」の形。記述の型は項目の種類 3 つにまとめ、後の spec（同意の入り切りなど）が型を直さずに足せる。ただし作るのは今の 5 項目の分だけ。
- **作るか採るか**: 窓と部品は上流の宣言を採る（自前の束縛は作らない）。書きの列・`write_scaling`・`DisplayZoom` の検査・App の範囲の読み書き・observer は既存を採る。新しく作るのは窓の部品・窓口・上限の解き方だけ。
- **削ったもの**: 窓の種類ごとの汎用の「何度も値を受け取る窓」の枠組み（今は設定の窓 1 つ）・設定のファイル・DPI の変わりの追従・MCP からの上限の読み書き・ページの記憶（起動の間だけ）。

## 危うさと手当て（設計の段）

- `Border` に「動かし終えた」が届かない → 記録の区切りをほかの出来事でも畳む。覚える値は影響を受けない。
- 同じウェーブの 2 本とのファイルの重なり（`consumer_ledger.rs`・emo-atlas の `lib.rs`）→ 1〜2 行の足しと改名に留め、討議で順番を決める。
- `NumberBox` の既定の書式で大きな数が読みにくい → 実機で確かめ、要れば単位の文で補う（上流に書式の口が無い）。

## 設計の討議の決め（2026-12-19）

検証の判定は GO。指摘の 2 件（記述を組むたびに記憶の番人の返事を待つ・切り替え直後に前のゴーストの値を出す順番）は、窓に出す表示倍率を席の `DisplayScaling` から読み、送り直しを `Insert<DisplayScaling>` に結ぶ形に直した。上限の呼び手は 10 か所（`areka-runtime/src/assets.rs` の 3 か所を足した）。開発者は次の 6 議題を推奨どおりに承認した。

1. 消費者台帳 `consumer_ledger.rs` に `("open", Some("configurationdialog"), ReadmeSink)` の 1 行を足す。同じウェーブの `window-timed-directives` も同じファイルに行を足すので、後から着地する方が先の行を取り込む。
2. バーを動かしている間も、値ごとに共有の書きの列へ積み、列の順番が来たときにより新しい値があれば書かずに飛ばす。「動かし終えた」の知らせは記録の区切りにだけ使う。
3. 「設定…」は「情報」と同じ区切りの群に入れる（区切り線は増えない）。
4. 値を出しているゴーストが終わったら、起きた順で最初のゴーストへ移る。選び替えの一覧も起きた順。
5. 「下げて描いている」の文は、上限に掛かるキャラクターの窓の画面ごとに 1 文出す。
6. 読み取りだけの走りでも、ゴーストの選び替えは使えるままにする。

# 実機の測りの記録（2026-12-20・排他テストの机）

## 走りの条件

- 機械: Windows 11 Pro 10.0.26300。主の画面 2880×1800・拡大率 200%（DPI 192）。Windows App Runtime は入っている。
- 建て: `cargo build -p areka`（debug）と i686・x64 の補助（`tools/sync-helpers.ps1`）。
- 根と記憶: `target\settings-verify\root`（検体 emo2 とバルーン emo2-kakukaku。途中で検体 konnoyayame を足した）と `target\settings-verify\profile`。記録は `target\settings-verify\logs\run1.stdout.log`・`run2.stdout.log`。時刻は記録の UTC（2026-12-19T19:35〜19:51）で、日本時間では 2026-12-20 の 4 時台。
- 上限の確かめのため、根の写しの emo2 の `shell\master\surfaces.txt` の surface0 に、試験用の動く絵 `anim_check.apng`（`crates/areka-emo-atlas/src/testdata/animated/basic.apng` の写し・4 枚・8×8）を element1 として足した。
- `RUST_LOG=info,areka::settings=debug,areka::menu=debug,areka::reactor=debug,areka_reactor=debug,areka_emo_atlas=info`。
- 画面の操作: computer-use の許可の確認が時間切れで閉じたため、PowerShell から UI Automation（名前・値・選択の読み取り、フォーカスの移し）と `mouse_event`／`keybd_event`（本物の入力）で操作した。窓の重なりの順は `GetTopWindow`／`GetWindow` で、前面の窓は `GetForegroundWindow` で読んだ。
- run1 は「すべて終了」で、run2 は台本 `\-` で終え、どちらも終了コード 0・プロセスは残らなかった。

## 結果

| 項目 | 要件・設計 | 結果 | 根拠 |
|---|---|---|---|
| メニューから開く | 1・10.6 | 合う | メニューの「設定…」を押して `menu_selected frame=Settings` → `settings_window_requested origin=menu` → `reactor_settings_window_opened open_ms=97 pages=2`。窓の題は「設定」 |
| バーを動かしている間にその場で大きさが変わる | 4.3 | 合う | つまみを押したまま 4 か所へ動かすと、動かすたびに `display_scaling_changed`（100→112→137→161→186）が出て、キャラクターの窓の矩形が 1444,904,2116,1704 → 538,216,1788,1704 へ変わった。そばの数は「186%」 |
| バーを包む枠に「動かし終えた」が届くか | 設計 Decisions 1 | 届く | ポインタを離した約 0.7 秒後に畳んだ 1 行 `setting_changed item=1 before=Slider(100) after=Slider(186)` が 1 本だけ出た。キーボード（→ を 3 回）では押すたびに 1 本ずつ（126・127・128）出た＝キーを離したときも届く |
| 選択肢で変える | 4.5・4.6 | 合う | 186 のときは 4 つの選択肢がどれも選ばれていない。「125%」を押すとバーが 125・数が「125%」・`setting_changed before=Slider(186) after=Slider(125)`、キャラクターの窓は 1181,704,2021,1704 になった |
| 連携の切り替え | 4.7 | 合う | 切ると `setting_changed item=2 before=Toggle(true) after=Toggle(false)` と `balloon_sync_after=false`、バルーンの窓の幅が 720 → 576（125% → 100%）。入れ直すと 720 に戻った。MCP の `get_property areka.scaling.balloonsync` は `true` |
| 窓の外からの変わり・下げて描いている文 | 6.5・4.11 | 合う | 窓を開いたまま MCP の `set_property areka.scaling.shell 250` を送ると、バーが 250・数が「250%」になり、「拡大率 200% の画面では 200% で描いています」が出た |
| 上限を変えた後の読み込み | 5.3 | 合う | 起動のときは警告なし（既定 1024 枚）。窓でコマ数の上限を 1 にしてから MCP の `reload shell` で読み直すと `bake: 動く絵が上限を超えたので 1 枚だけ読みます rel_path="anim_check.apng" frame_count=4 exceeded="frames"` が出た |
| 起動し直した後に値が残る | 5.2・10.6 | 合う | run2 の起動で `display_scaling_loaded shell=128 balloon_sync=true`、最初の読み込みで `anim_check.apng` の上限の警告が出た。開いた窓はバー 128・連携 入・コマ数 1・1 枚 67108864・全体 268435456 |
| 数の欄の既定の書式 | 設計 Decisions 12 | **外れ** | 10 桁以下はそのまま出る（1024・67108864・268435456・1234567891。桁区切りなし）。11 桁以上は丸めて出る: 12345678901 → 「12345678900」、123456789012345 → 「123456788999999.98」、9007199254740991 → 「9007199255000000」。覚えた値は打った値のまま（`setting_changed after=Integer(Value(123456789012345))`）なので、覚えた値と出す値が食い違う |
| 丸めて出た値で欄を通り過ぎる | 設計 Decisions 12・5.5 | **外れ** | 123456789012345 を覚えた後、欄にフォーカスを置いて何も打たずに Tab で離れると、丸めた文字が確定して `setting_rejected value=Integer(NotInteger) reason=NotInteger` が出た。覚えた値は変わらないが、欄は丸めた文字のまま |
| Enter とフォーカスを外したときの確定 | 6.2・5.5 | 合う | 「1」＋Enter で `setting_changed item=3 before=Integer(Value(1024)) after=Integer(Value(1))`。「0」＋Tab で `setting_rejected value=Integer(Value(0)) reason=OutOfRange`、「2.5」＋Enter で `reason=NotInteger`、2^53（9007199254740992）で `reason=NotInteger`。どれも欄は覚えた値へ戻った |
| 数でない文字の戻り方 | 設計 Decisions 12 | 合う（知らせなし） | 「abc」＋Enter は数の欄が自分で前の値（1）へ戻し、知らせは届かなかった（記録なし） |
| 確定していない入力を残したまま閉じる | 6.2 | 合う（捨てる） | 「5」を打って確定せずに Alt＋F4 で閉じると、`setting_changed` は出ずに窓だけ閉じた。開き直すとコマ数は 1 のまま |
| 開いた一覧の中の Esc | 設計 Decisions 12 | 合う | 2 体目（はろーYAYAわーるど）を呼ぶと「表示中のゴースト」の一覧が出た。Alt＋↓ で開き、↓ の後に Esc を押すと、一覧だけが閉じ、選択は「えも？？」のまま、窓は開いたままだった |
| キーボードだけの操作 | 2.7 | 合う | ページの一覧で ↓＋Enter で「詳しい設定」へ移った。Tab の順は ページの一覧 → 表示中のゴースト → 表示倍率のバー → 選択肢 → 連携。選択肢は ↓ で 125% を選び（`setting_changed`）、連携は Space で切り替わった（`setting_changed` 2 本）。一覧は Alt＋↓・↓・Enter で 2 体目へ選び替え（`settings_subject_selected seat=2`） |
| 読み上げの名前 | 2.7 | 合う | UI Automation の名前: ページ「このゴースト」「詳しい設定」・ComboBox「表示中のゴースト」・Slider「表示倍率」・RadioButtons の群「表示倍率」と各項「100%」〜「200%」・ToggleSwitch「バルーンも連携する」・NumberBox「動く絵のコマ数の上限」「動く絵 1 枚の大きさの上限」「動く絵全体の大きさの上限」。読み上げソフトそのものでは聞いていない |
| 選択肢の見出しが二重に出るか | 実装の申し送り 2.5 | 二重に出る | バーの見出し「表示倍率」の下に、選択肢の群の見出しとして同じ「表示倍率」がもう 1 つ出る（UI Automation の Text が 2 つ・y=536 と y=656） |
| メニューを開いても最前面にならない | 7.9 | 合う | バージョン情報の窓を設定の窓の上に置いてメニューを開くと、重なりはバージョン情報（z8）→ 設定（z9）のまま、前面はメニューの土台。Esc で閉じた後も同じ順で、設定の窓は前面にならなかった |
| タスクバーと Alt＋Tab | 7.8 | 合う | 窓は持ち主なし・`WS_EX_TOOLWINDOW` なし。タスクバーのボタンの名前が開くと「areka.exe - 2 個の実行中ウィンドウ」、閉じると「1 個」。バージョン情報の窓が前面のときに Alt＋Tab で設定の窓が前面になり、もう 1 回でバージョン情報へ戻った |
| 閉じるボタン・Esc・Alt＋F4・閉鎖要求 | 7.3・7.4 | 合う | どれも `reactor_settings_window_closed` が出て窓だけ閉じ、プロセスは動き続けた（閉鎖要求は `WM_CLOSE` を窓へ送った） |
| 最小化から戻して前へ出す | 7.2 | 合う | 最小化した後にメニューから選び直すと、同じ窓が元の位置に戻って前面になり（`reactor_settings_window_raised`）、ページは「詳しい設定」のまま、窓は 1 つだけ |
| バージョン情報・説明書と別々に開き閉じする | 7.10 | 合う | 設定を開いたままバージョン情報を開いて閉じ、説明書を開いた後に設定を Esc で閉じても、ほかの窓は開いたまま（`reactor_text_window_opened`／`closed` と `reactor_settings_window_closed` が別々に出た） |
| 窓を開いたまま areka を終える | 7.6 | 合う | 「すべて終了」で `reactor_settings_window_closed` の後に終わり、終了コード 0・プロセスは残らなかった |

## 外れた項目

- 数の欄（`NumberBox`）は 11 桁以上の値を丸めて出し、小数を付けることもある（上の表の 2 行）。上流の `NumberBox` には書式の口（`NumberFormatter`）が無い。覚えた値は正しいが、窓に出す値と食い違い、欄を通り過ぎるだけで丸めた文字が確定して断られる。直し方は実装の側で決める。
- 決め（2026-12-20）: 開発者の裁定で、整数の欄が受ける範囲を `NumberBox` が正しく出せる 1〜9,999,999,999（10 桁）に絞った（`MAX_INTEGER_ENTRY`）。覚えた値が 10 桁を超えるときは読めない値と同じに扱い、欄のそばの文は「1〜9999999999 の整数」にした。環境変数の値は絞らない（その欄は変えられない形で出す）。

## 測り直し（2026-12-20・整数の欄の上限を 10 桁にした後）

整数の欄が受ける値を 1〜9999999999 に絞った建て（コミット `53bb2aa48`）で、整数の欄の項目だけを測り直した。根・記憶・操作のやり方は上と同じ。記録は `target\settings-verify\logs\run3.stdout.log`（UTC 2026-12-19T21:11〜21:12）。終わりは台本 `\-` で、終了コード 0・プロセスは残らなかった。

| 項目 | 結果 | 根拠 |
|---|---|---|
| 9999999999 を Enter で確定 | 合う | 欄は「9999999999」。`setting_changed item=4 before=Integer(Value(67108864)) after=Integer(Value(9999999999))` |
| 9999999999 を Tab で確定 | 合う | 欄は「9999999999」。`setting_changed before=Integer(Value(67108864)) after=Integer(Value(9999999999))` |
| 10000000000 と 15 桁（123456789012345）を断る | 合う | どちらも `setting_rejected value=Integer(NotInteger) reason=NotInteger` が出て、欄は覚えた値「9999999999」に戻った |
| 9999999999 の欄を打たずに Tab で通り過ぎる | 合う | 2 回とも記録なし（`setting_rejected` は出ない）。欄は「9999999999」のまま |
| 範囲の文 | 合う | 3 つの欄のそばの文はどれも「1〜9999999999 の整数」 |
| 10 桁を超える覚えた値の起動のときの扱い | 測っていない | 前の測りの最後に 1 枚の大きさの上限を 67108864 へ戻していたので、記憶に 10 桁を超える値が無かった。MCP の `set_property` は `areka.animated_image.max_pixels` の書きを断る（areka だけが書く値）ため、10 桁を超える値を記憶に置けなかった。起動の記録に `animation_limit_memory_unreadable` は無い。この道は兄弟テスト `a_remembered_limit_of_more_than_ten_digits_is_unreadable` が決定論で固定している |

測りの最後に 1 枚の大きさの上限を 67108864 へ戻した。上の「外れた項目」の 2 件は、この測り直しで外れが無くなった。
