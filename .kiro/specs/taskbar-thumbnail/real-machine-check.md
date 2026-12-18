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
