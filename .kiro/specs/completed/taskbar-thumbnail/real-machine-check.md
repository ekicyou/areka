# 実機の確かめの記録（taskbar-thumbnail）

## タスク 3 DWM の振る舞いの先の確かめ（2026-12-18・run1）

### 走らせ方

- 排他テストの机を借りて 1 回だけ回した。debug 版の x64 の本体で、ゴーストは emo2（名前「えも？？」）を `--ghost` で直に起こした。
- 根・記憶の置き場・記録・撮った絵はワークツリーの `target\taskbar-thumbnail-verify\` の下に置いた。記録は `RUST_LOG=info,areka::taskbar_button=debug`。
- マウスは `tools\mouse-input.ps1` の `move` でタスクバーのボタン（UI Automation で位置を求めた）に 2.5 秒重ねた。撮った絵は同じ道具の `shot` で撮った。
- 順番: 表示の絵のまま重ねる → MCP の `sakurascript` で `\0\s[-1]\e` を送って重ねる → `\0\s[0]\e` で戻し、ボタンに重ねてから縮小図の上に 3.5 秒重ね、全画面を撮る → 本体を pid で止める。

### 結果

| 項目 | 値 | 合否 | 取った手 |
|---|---|---|---|
| ⑴ 上限の幅と高さ | 幅 400・高さ 237（隠したときの空の絵の大きさ）。描いた絵は 165×237 | 合格（0 でない・上限を超えない） | なし（タスクバー用の窓の大きさは直していない） |
| ⑵ 描いた絵の見え方 | キャラクターの後ろに四角い地は無い。半透明の縁は暗くも明るくもならない | 合格 | なし（乗算済みのまま渡す） |
| ⑵ 空の絵の見え方 | バイトが全部 0 の空の絵は、透けずに黒い四角で出た | 不合格 | 空の絵の先頭の 1 画素を乗算済みの (B,G,R,A)=(0,0,0,1) にした（下に書く） |
| ⑶ Peek | 縮小図に重ねると、ほかの窓とゴーストの窓が消えてデスクトップが見えた。`DWMWA_DISALLOW_PEEK` を立てても Peek が出た | 不合格 | 直していない。実機の確かめ ⑷（タスク 5.3）と要件 5.2 に関わる |

### 記録の行（`target\taskbar-thumbnail-verify\logs\run1.stdout.log`）

```text
2026-12-18T06:36:38.037971Z  INFO areka::taskbar_button::thumbnail: [taskbar_thumbnail] タスクバーの題名を書いた event="taskbar_title_set" seat=1 title="えも？？"
2026-12-18T06:37:04.850034Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="えも？？" width=165 height=237 empty=false
2026-12-18T06:37:32.800596Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="えも？？" width=400 height=237 empty=true reason="hidden"
```

- `taskbar_thumbnail_handed` は全部で 7 行。`taskbar_thumbnail_failed`・`taskbar_thumbnail_attribute_failed`・ERROR の行は 0 だった。
- 縮小図の題名は「えも？？」と出た。UI Automation で読んだボタンの名前は「areka.exe - 1 個の実行中ウィンドウ」だった（まとめたボタンの名前）。

### 撮った絵（`target\taskbar-thumbnail-verify\shots\run1\`）

- `thumb-shown.png`: 表示の絵の縮小図
- `thumb-shown-zoom.png`: 上の縁を 4 倍に拡大した絵
- `thumb-hidden.png`: `\s[-1]` で隠したときの縮小図（黒い四角）
- `peek-peek.png`・`peek-peek-small.png`: 縮小図に重ねたときの全画面（デスクトップが見える）

### 空の絵の直し

- 原因: DWM は α が全部 0 の 32 ビットの絵を、α の無い絵として読む。そのため絵が透けず、黒で塗られた。
- 直し: `thumbnail.rs` に `clear_picture(幅, 高さ)` を足した。空の絵のバイトは全部 0 にしたまま、先頭の 1 画素の α だけを 1 にする（乗算済みなので色は 0 のまま）。α 1 は 1/255 の濃さで、目では見えない。
- 試験: `thumbnail_tests.rs` に「先頭の 1 画素だけが (0,0,0,1) で、残りは 0」「大きさ 0 なら空」の 2 本を足した。
- 試験の書き換え: 空の絵を全部 0 と確かめていた既存の試験の 3 行（`no_ghost_hands_a_clear_picture_of_the_limit`・`after_first_exit_a_clear_picture_is_handed`・`a_drawn_picture_that_fails_is_replaced_by_a_clear_one_once` の期待）を、`clear_picture` の値に直した。空の絵の形を、この直しに合わせて変えたため。
- 直した空の絵の実機での見え方は、まだ見ていない。実機の確かめ（タスク 5）で見る。

## タスク 5.1 束縛と見張りの検査（2026-12-18）

### 結果

| 検査 | 結果 |
|---|---|
| `cargo build -p areka -j 4`（x64） | 通った。この spec で足した束縛の名前（`DwmSetWindowAttribute`・`DwmSetIconicThumbnail`・`DwmInvalidateIconicBitmaps`・`CreateDIBSection`・`DeleteObject`・`BITMAPINFO`・`BITMAPINFOHEADER`・`BI_RGB`・`DIB_RGB_COLORS`・`DWMWA_*`・`SetWindowTextW`・`WM_DWMSENDICONICTHUMBNAIL`）の未使用の警告は 0。`crates\areka\src\bindings.rs` に残る警告 18 行は main からあるもの（`E_ACCESSDENIED`・`IDC_CROSS`・`IDC_HELP`・WIC 系・`MF_BYPOSITION`・`WS_*` など） |
| `cargo run -p tool-bindings -- --check` | 食い違いなし（32 件） |
| `tools/bindings-api-guard.ps1` | 緑（20 クレート） |
| `tools/encoding-check.ps1` | 緑 |
| `cargo test -p log-capture-kit`（1 ファイル 1,000 行の番人 `file_length_guard_test`・`workspace_scan_test`・束縛の公開の見張りを含む） | 緑。新しいファイルで赤になった層は無い |
| `cargo test -p areka-emo-present`（`show_alloc_tests` を含む） | 593 件緑 |
| `cargo test -p wintf` | 緑（lib 1,907 件ほか）。ほかの `cargo test` と重ねて走らせた 1 回目は GPU 装置を使う 7 本が赤になったが、単独で回し直すと全部緑 |
| `cargo test -p areka` | lib 1,709 件ほか緑。`smoke_boot_loop_exit` の `fault_direction_shiori_connect_failure_exits_nonzero_with_one_alert` だけが赤（2 回とも）。原因は `real_run_kit::launch::Staged::ensure_i686` で、i686 の helper が組まれていない机の問題（`tools/test-all.ps1` が先に組む）。この spec の差分ではない |
| `cargo fmt --all -- --check` | 緑 |
| `cargo clippy -p wintf -p areka-emo-present -p areka --all-targets` | この spec の差分のファイルから出る警告は 0 |

### 差分の確かめ

- `Cargo.toml`・`Cargo.lock` は差分に無い。
- 書き換えないと決めたファイル（`areka-session`・`areka-runtime`・`areka-placement`・`areka-kanade`・`areka-reactor`・`crates/areka/src/menu`・`reactor`・`main.rs`・wintf の `ecs/window/mod.rs`・`ecs/mod.rs`・`areka-emo-present` の `lib.rs`）も差分に無い。

### 触ったファイル（`git diff --name-only origin/main...HEAD` から spec 文書を除く）

- `crates/areka-emo-present/src/offscreen.rs`
- `crates/areka-emo-present/src/presenter.rs`
- `crates/areka-emo-present/src/presenter/hub.rs`
- `crates/areka-emo-present/src/presenter/picture_changed.rs`
- `crates/areka-emo-present/src/presenter/show.rs`
- `crates/areka-emo-present/src/presenter/snapshot.rs`
- `crates/areka-emo-present/src/presenter/snapshot_tests.rs`
- `crates/areka-emo-present/src/presenter_picture_changed_tests.rs`
- `crates/areka/src/bindings.rs`
- `crates/areka/src/taskbar_button.rs`
- `crates/areka/src/taskbar_button/thumbnail.rs`
- `crates/areka/src/taskbar_button/thumbnail_tests.rs`
- `crates/areka/src/taskbar_button_tests.rs`
- `crates/tool-bindings/src/areka.txt`
- `crates/tool-bindings/src/wintf.txt`
- `crates/wintf/src/bindings.rs`
- `crates/wintf/src/ecs/window/components.rs`
- `crates/wintf/src/ecs/window_proc/iconic_thumbnail.rs`
- `crates/wintf/src/ecs/window_proc/iconic_thumbnail_tests.rs`
- `crates/wintf/src/ecs/window_proc/mod.rs`
- `crates/wintf/src/runtime/wndproc_bridge.rs`

## タスク 5.2 実機の確かめ ⑴ 縮小図の絵と題名・⑵ サーフェスの替わり（2026-12-18・run2）

### 走らせ方

- 排他テストの机を借りて 1 回だけ回した。debug 版の x64 の本体で、ゴーストは emo2 を `--ghost` で直に起こした。根・記録・撮った絵の置き場はワークツリーの `target\taskbar-thumbnail-verify\` の下にした。記録は `RUST_LOG=info,areka::taskbar_button=debug`。
- ⑴: マウスをタスクバーのボタンに 2.5 秒重ね、縮小図を撮った。
- ⑵: ボタンにマウスを重ねたまま、縮小図をおよそ 2 秒ごとに 14 枚撮った。その間に MCP の `sakurascript` で `\0\s[1]\e`・`\0\s[-1]\e`・`\0\s[0]\e`・`\0\s[1]\e` を順に送った。送り先は `get_active_ghost_list` で確かめた。この本体の記録に MCP の受け付けの行が出ている。
- 終わったら本体を pid で止めた。
- 遅れは、記録の `apply(ShowSurface)`（または台本の行）の時刻から `taskbar_thumbnail_handed` の時刻までで測った。撮った絵の時刻は撮る道具を起こすのに 1〜2 秒かかって粗いので、遅れの判定には使っていない。

### 結果

| 項目 | 値 | 合否 | 取った手 |
|---|---|---|---|
| ⑴ 縮小図の絵 | メインキャラの絵が出た。キャラクターの後ろに四角い地は無い | 合格 | なし |
| ⑴ 題名 | 「えも？？」。emo2 の descript の `name,えも？？` と同じで、ゴースト名だけが出ている（タスク 3 で見た題名も同じ） | 合格 | なし |
| ⑵ `\s[0]` への替わり | `ShowSurface` 08:39:47.193 → `handed` 08:39:47.245（52 ms） | 合格（0.5 秒以内） | なし |
| ⑵ ゴーストのトークによる surface 1000 への替わり | `ShowSurface` 08:40:01.553 → `handed` 08:40:01.586（33 ms） | 合格 | なし |
| ⑵ `\s[-1]` で隠す | 台本の行 08:39:35.960 → `handed`（empty）08:39:36.010（50 ms） | 合格 | なし |
| ⑵ 幅と高さ | `handed` は 8 行で、149×237・165×237・400×237（空）。どれも上限 400×237 以内 | 合格 | なし |
| 空の絵の見え方（タスク 3 の直しの確かめ） | 黒い四角は出ず、縮小図の枠の暗い地だけが見えた | 合格 | なし（`clear_picture` の直しが実機で効いた） |

- 縮小図に吹き出しが映ったが、これは emo2 の `shell\master\surface0.png` に描かれている吹き出しだった。バルーンの窓は縮小図に入っていない。
- `\s[1]` は emo2 に surface 1 が無いので `SurfaceNotFound` の ERROR が 2 行出て、表示は前のままだった。ゴーストのデータによるもので、この spec の外れではない。
- `taskbar_thumbnail_failed`・`taskbar_thumbnail_attribute_failed`・`taskbar_thumbnail_invalidate_failed` の行は 0。
- 今回は縮小図の上にマウスを重ねていないので、Peek は見ていない（5.3 ⑷ で見る）。
- コードは直していないので、5.1 の検査は回し直していない。

### 記録の行（`target\taskbar-thumbnail-verify\logs\run2.stdout.log`）

```text
2026-12-18T08:38:37.218535Z  INFO areka::taskbar_button::thumbnail: [taskbar_thumbnail] タスクバーの題名を書いた event="taskbar_title_set" seat=1 title="えも？？"
2026-12-18T08:39:35.959730Z  INFO actor{actor=kanade}: areka::log::script: \0\s[-1]\e ghost=えも？？ label=SSTP(Local,Auth)
2026-12-18T08:39:36.009890Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="えも？？" width=400 height=237 empty=true reason="hidden"
2026-12-18T08:39:47.193694Z  INFO areka_emo_present::presenter::show: apply(ShowSurface): 表示・マスクを更新 target_id=TargetId(0) surface_id=0 cache_hit=false
2026-12-18T08:39:47.245450Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="えも？？" width=149 height=237 empty=false
2026-12-18T08:40:01.553624Z  INFO areka_emo_present::presenter::show: apply(ShowSurface): 表示・マスクを更新 target_id=TargetId(0) surface_id=1000 cache_hit=false
2026-12-18T08:40:01.586157Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="えも？？" width=165 height=237 empty=false
```

### 撮った絵（`target\taskbar-thumbnail-verify\shots\run2\`）

- `thumb-shown.png`: ⑴ の表示の絵の縮小図
- `hold-0-*.png`: ⑵ で絵を替える前
- `hold-1-*.png`〜`hold-5-*.png`: `\s[-1]` で隠した後の空の絵（黒い四角でない）
- `hold-6-*.png`〜`hold-11-*.png`: `\s[0]` の後
- `hold-12-*.png`・`hold-13-*.png`: surface 1000 の後

## タスク 5.3 実機の確かめ ⑶ ゴーストの切り替え・⑷ 縮小図を押す・⑸ Alt+Tab（2026-12-18・run3）

### 走らせ方

- 排他テストの机を借りて、areka の 1 回の起動（pid 17388）で ⑷ → ⑶ → ⑸ の順に回し、最後に本体を pid で止めた。debug 版の x64 の本体で、ゴーストは emo2 を `--ghost` で直に起こした。
- 根には emo2 と窓際のぱすたさん（`ghost\pasta-in-windows`・descript の name は「窓際のぱすたさん」）を置いた。根・記録・撮った絵の置き場はワークツリーの `target\taskbar-thumbnail-verify\` の下にした。記録は `RUST_LOG=info,areka::taskbar_button=debug`。
- MCP の送り先は `get_active_ghost_list` で確かめた。この本体の記録に、送った台本の行（`label=SSTP(Local,Auth)`）が出ている。
- ⑷: 縮小図に重ねる前、重ねている間、押した後、離した後で、areka の見える窓を全体の前後の順で読み（EnumWindows）、全画面を撮った。縮小図には 3.5 秒重ね、そのまま押した。
- ⑶: 1 回目は `\![change,ghost,窓際のぱすたさん]` を送った。これは `raise_event=false` の切り替えで、別れの台詞が出ない。連写の始まりも切り替えに間に合わなかった。そこで、縮小図を出したままにしてから `\![change,ghost,えも？？,--option=raise-event]` をもう 1 回送り、別れの台詞の間を見た。
- ⑸: Alt を押したまま Tab を押し、一覧を撮ってから Esc を押して Alt を離した（窓は切り替えていない）。

### 結果

| 項目 | 値 | 合否 | 取った手 |
|---|---|---|---|
| ⑶ 切り替え先の題名と絵（えも？？→窓際のぱすたさん） | 新しいゴーストが起きた 08:48:38.167 の 6 ms 後に題名を「窓際のぱすたさん」に書いた。絵は `ghost="窓際のぱすたさん"` の 191×237 を渡した。縮小図の写しでは、題名「窓際のぱすたさん」と本体側の surface 1000 の絵が出た | 合格 | なし |
| ⑶ 別れの台詞の間（窓際のぱすたさん→えも？？・raise-event） | OnGhostChanging は 204 で、別れの台詞は OnClose の `\_w[300]\-` だけ（08:50:19.93〜20.38）。切り替えの要求（19.914）から窓を閉じる（20.41）までに渡した絵は 7 行（19.951〜20.369）で、どれも `ghost="窓際のぱすたさん"`。題名も「窓際のぱすたさん」のまま | 合格 | なし |
| ⑶ ゴーストの居ない間と、切り替え先が起きた後 | 窓を閉じた 08:50:20.41 から 22.95 までは絵を渡していない（DWM は最後の絵を持ったまま）。新しいゴーストが起きた後の 22.954 に題名を「えも？？」へ書き直し、23.022 に空の絵（`ghost="えも？？" empty=true reason="no_window"`）を 1 回渡し、24.18 に `ghost="えも？？"` の 165×237 を渡した | 合格 | なし |
| ⑷ 縮小図を押す | ゴーストとバルーンの窓は前と同じ位置に見え、互いの前後の並びも変わらない。押すと 0×0 のタスクバー用の窓が前に来て前面の窓になり、そのぶんゴーストの窓の z の番号が 4〜7 から 5〜8 へずれた。見え方は変わらない。`taskbar-button` が決めたボタンの左クリックと同じ扱いで、キャラクターを前に出す動きは無い | 合格 | なし |
| ⑷ 縮小図に重ねる（Peek） | ほかのアプリの窓もゴーストの窓も消え、デスクトップだけが見えた（タスク 3 と同じ）。重ねている間も、窓の前後の並びと位置は変わっていない（OS が見え方だけを替えている） | 合格（改訂後の要件 5.2 が Windows 11 で許す形。印はタスクバー用の窓にだけ立っている） | 直していない。12-18 の裁定で要件 5.2 を直した。下に書く |
| ⑸ Alt+Tab の areka の項目 | 題名は「えも？？」。絵は縮小図と同じ emo2 の本体側の絵 | 合格（要件 5.4・4.7 で許している形） | なし |

- `taskbar_thumbnail_failed`・`taskbar_thumbnail_attribute_failed`・`taskbar_thumbnail_invalidate_failed`・`taskbar_title_failed`・`iconic_thumbnail_world_busy` と ERROR の行は 0 件だった。
- 窓際のぱすたさんは絵が替わり続けるので、縮小図を出している間はおよそ 70 ms ごとに `taskbar_thumbnail_handed` が出る。出るのは絵が替わったときだけで、設計で決めた無効化の頻度のとおり。

### Peek が止まらない原因（設計の範囲の外）

- Windows 11 は、窓に立てた `DWMWA_DISALLOW_PEEK` を無視する。Microsoft Q&A の質問 935382「Failed to disable Peek Preview in Windows 11」で、Microsoft の担当者が Windows 11（22000）で再現し、Windows 7・10 では効くと確かめている。直したという報告は無い。この机の OS は 10.0.26300 で、属性を立てる呼び出しは失敗していない（`taskbar_thumbnail_attribute_failed` は 0 件）。
- 縮小図に重ねると、OS はタスクバー用の窓（0×0）を Peek で見せ、ほかの窓を全部透かす。そのためデスクトップが見える。
- 設計の範囲（タスクバー用の窓に立てる属性）では止められない。
  - `DWMWA_EXCLUDED_FROM_PEEK` は「ほかの窓の Peek の間も、立てた窓は消えない」ための印。効かせるにはゴーストとバルーンの窓（areka-placement 側の窓で、この spec では書き換えない）に立てることになる。さらに、ほかのアプリの Peek のときのゴーストの窓の見え方まで変わり、要件 5.2 の後半とぶつかる。
  - `WM_DWMSENDICONICLIVEPREVIEWBITMAP` に答えて絵を渡しても、ほかの窓は消える。設計でも Non-Goal にしている。
- コードは直していない。開発者の裁定（12-18）で、要件 5.2 を「Windows 11 で印が無視されてプレビューが出ることは許す」に直した。印をタスクバー用の窓にだけ立てる形は今のまま。

### 確かめていないこと

- 別れの台詞の間（0.45 秒）の縮小図の写しは撮れていない。撮る道具は 1 枚に 3〜5 秒かかる。この間の判定は記録の行（渡した絵のゴースト名と、題名を書いた時刻）だけでしている。
- 1 回目の切り替え（`raise_event=false`）の途中の縮小図は撮れていない（連写の始まりが切り替えに間に合わなかった）。
- コードは直していないので、5.1 の検査は回し直していない。

### 記録の行（`target\taskbar-thumbnail-verify\logs\run3.stdout.log`）

```text
2026-12-18T08:48:38.173105Z  INFO areka::taskbar_button::thumbnail: [taskbar_thumbnail] タスクバーの題名を書いた event="taskbar_title_set" seat=1 title="窓際のぱすたさん"
2026-12-18T08:50:19.914041Z  INFO areka_session::ghost_switch::entry: 切替の要求を kanade へ送った event="ghost_switch_requested" seat=1 ghost="窓際のぱすたさん" from=Some("窓際のぱすたさん") to=えも？？ raise_event=true origin="automatic" boot_event=None
2026-12-18T08:50:19.922638Z  INFO actor{actor=kanade}: kanade: OnGhostChanging は応答なし（204）——続けて OnClose を送る event="change_close_begin"
2026-12-18T08:50:19.931605Z  INFO actor{actor=kanade}: areka::log::script: \_w[300]\-\e ghost=窓際のぱすたさん label=Ghost:OnClose
2026-12-18T08:50:20.369274Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="窓際のぱすたさん" width=191 height=237 empty=false
2026-12-18T08:50:20.409849Z  INFO areka_session::app_exit: [close_windows_for_restart] 起こし直しのために席の窓を閉じた（終了は指示しない） event="windows_closed_for_restart" seat=1 closed=4
2026-12-18T08:50:22.953740Z  INFO areka::taskbar_button::thumbnail: [taskbar_thumbnail] タスクバーの題名を書いた event="taskbar_title_set" seat=1 title="えも？？"
2026-12-18T08:50:23.022503Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="えも？？" width=400 height=237 empty=true reason="no_window"
2026-12-18T08:50:24.181700Z DEBUG areka::taskbar_button::thumbnail: [taskbar_thumbnail] 縮小図の絵を渡した event="taskbar_thumbnail_handed" seat=1 ghost="えも？？" width=165 height=237 empty=false
```

### 窓の前後の並び（⑷・EnumWindows の順で、areka の見える窓だけ）

```text
[before]       z=2 areka-reactor-host / z=4 0xcb0fee / z=5 0xda0c70 / z=6 0x4860e62 / z=7 0x30024a / z=8 0x10360eb6(0×0)
[during-hover] （before と同じ）
[after-click]  fg=0x10360eb6  z=2 areka-reactor-host / z=4 0x10360eb6(0×0) / z=5 0xcb0fee / z=6 0xda0c70 / z=7 0x4860e62 / z=8 0x30024a
```

### 撮った絵（`target\taskbar-thumbnail-verify\shots\run3\`）

- `thumb-emo2.png`: 切り替えの前の縮小図
- `full-before.png`・`full-peek.png`・`full-after-click.png`・`full-after-leave.png`: ⑷ の全画面（`full-peek.png` がデスクトップだけの Peek）
- `hold-*-0848*.png`〜`hold-*-0849*.png`: 1 回目の切り替えの後の縮小図（窓際のぱすたさん）
- `hold-*-0850*.png`・`hold-*-0851*.png`: 2 回目の切り替えの前後の縮小図（`hold-0-085017` は窓際のぱすたさん、`hold-1-085023` からはえも？？）
- `alttab.png`: ⑸ の Alt+Tab の一覧

## 完了時の直し: 縮小図の比が崩れる（2026-12-18・run4〜run7）

開発者から「YAYA のサンプルゴースト（konnoyayame）の縮小図の比が保たれないことがある」と届いた。emo2 と同時に動かしたときや、全体テストで複数のゴーストを立てたとき、窓際のぱすたさんの球だけが出ているときに起きたという。いつも起きるわけではない。

### 調べたこと

- クレートのテスト（実 GPU）: konnoyayame の surface 0（260×390・パレット PNG・抜き色）に瞬きの overlay を重ねて上限 400×237 で描くと、158×237 で、不透明な画素の箱は原寸の箱を 237/390 倍した位置と ±2 画素で合った。絵を書き出して目でも見て、比も抜き色も正しかった。描く側に原因は無い。
- run4（konnoyayame だけ）: 渡した絵は 158×237。縮小図も正常。
- run5（emo2 を起こし、MCP の `\![call,ghost,はろーYAYAわーるど]` で 2 席目を起こす）: 縮小図は先に起きた emo2 の席の 165×237。面を替えても正常。
- run5＋run6（konnoyayame の areka をもう 1 つ、別の根とプロファイルで起動）: ボタンが 1 つにまとまり、縮小図が 2 枚並んだ。158×237 と 165×237 で、どちらも正常。
- run7（窓際のぱすたさん・球の面 1000〜1002）: 起動の約 8 秒後は正常（縦長の箱）。さらに約 15 秒後、縮小図の箱が横に広がり（題名が全部出る幅）、球が横長の楕円に引き伸ばされた。記録では、渡した絵は最後まで 191×237、上限は 400×237 で、60 秒に 300 回渡していた。

### 原因

上限より小さい絵を渡すと、DWM が描き直しの続くうちに縮小図の箱を上限の大きさへ広げ、渡した絵をその箱へ引き伸ばす。areka が渡した大きさは正しかった。絶えず動く面（球）では描き直しの回数が多く、起きやすい。

### 直し

描いた絵を上限の大きさの透けた絵の中央に置いて渡す（`centered_picture`）。渡す絵がいつも上限と同じ大きさになるので、DWM が箱を広げても引き伸ばされない。全部透けた絵になったときは、空の絵と同じく先頭の 1 画素の α を 1 にする。記録の `taskbar_thumbnail_handed` に上限（`max_width`・`max_height`）を足した。

### 撮った絵

- `target\taskbar-thumbnail-verify\shots\run4\thumb-a.png`: konnoyayame だけ（正常）
- `target\taskbar-thumbnail-verify\shots\run5\thumb-a-emo2-only.png`〜`thumb-g-grouped-again.png`: 2 席・2 プロセス（正常）
- `target\taskbar-thumbnail-verify\shots\run7\thumb-h-pasta-early.png`（正常）・`thumb-i-pasta-later.png`（横に引き伸ばされた）

### 直した後の確かめ（run8・run9）

- run8（窓際のぱすたさん・run7 と同じ場面）: `taskbar_thumbnail_handed` は 326 回で、全部 `width=400 height=237 max_width=400 max_height=237 empty=false`。起動の約 8 秒後（a）・約 20 秒後に 6 秒重ねたまま（b）・約 35 秒後に 8 秒重ねたまま（c）の 3 枚とも、縮小図の箱は 400×237 で、球は丸いまま、引き伸ばしは出なかった（`target\taskbar-thumbnail-verify\shots\run8\thumb-a-pasta-early.png`・`thumb-b-pasta-20s.png`・`thumb-c-pasta-35s.png`）。
- run9（emo2）: `taskbar_thumbnail_handed` は 8 回で、全部 `width=400 height=237 max_width=400 max_height=237 empty=false`。ただしマウスの移動が 2 回はねられ（`input refused or point off screen`）、撮った絵（`target\taskbar-thumbnail-verify\shots\run9\thumb-d-emo2.png`）は開発者の SSP のボタンの縮小図だった。emo2 の見た目は絵では確かめていない。
- もとの崩れは間欠的なので、1 回の走りで出なかったことは直った証拠として強くない。
