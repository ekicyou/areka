# 実機の走りの記録: popup-menu-redesign

## 1. 新しい並びで正しい項目が動くことの確かめ（2026-12-23）

| 項目 | 値 |
|---|---|
| 日時 | 2026-12-23 09:37:43〜09:41 ごろ（日本時間） |
| コミット | `309a6a2069a61b016219ea188ab2b9569c1dbcfc`（`crates` と `tools` に未コミットの変更なし） |
| 試験 | `crates/areka/tests/reactor_menu_real_run.rs` の実機の 3 本（1 本ずつ・`AREKA_REACTOR_REAL_RUN=1`） |
| 検体 | `emo2` とバルーン `emo2-kakukaku`（空の根で起動） |
| 画面 | 2880×1800・200% |
| Win32 のメニューの出し方 | Windows App Runtime の入った PC で、子の areka に `AREKA_REACTOR_RUNTIME=absent` を渡し、無い PC と同じ道を通した |

### 結果

3 本とも 1 回目の走りで緑になった。標準出力と標準エラーに `skip:` の行は無い（3 本とも 0 件）。

| 試験 | 開始 | 秒 | 結果 | `skip:` | `frame=ResetPosition` の記録 |
|---|---|---|---|---|---|
| `winui3_menu_opens_on_right_click_and_a_clicked_item_acts_once` | 09:37:43 | 119 | ok（exit 0） | 0 | 1 |
| `winui3_menu_closes_on_a_character_click_escape_and_alt_tab_without_choosing` | 09:39:43 | 36 | ok（exit 0） | 0 | 0（何も選ばない試験） |
| `win32_fallback_puts_the_guide_first_and_a_chosen_item_acts_once` | 09:40:19 | 44 | ok（exit 0） | 0 | 1 |

### 「シェル位置初期化」が動いた回数

項目を選ぶ 2 本のどちらでも、動作はちょうど 1 回起きた。試験は、`menu_selected` と `reset_pos_menu_outcome` がそれぞれ 1 件であることを、1 件目が出てから 2 秒待って確かめる。記録から抜き出すと次のとおり（時刻は UTC）。

```text
WinUI3
00:39:25.263325Z event="menu_selected" scope=0 frame=ResetPosition id=4
00:39:25.273866Z event="reset_pos_menu_outcome" outcome="no_reply" seat=1
Win32
00:40:50.781962Z event="menu_selected" scope=0 frame=ResetPosition id=4
00:40:50.790916Z event="reset_pos_menu_outcome" outcome="no_reply" seat=1
```

`outcome="no_reply"` は、ゴーストが `OnResetWindowPos` に返事をせず、areka が既定の位置へ並べ直したことを表す。

- WinUI3: 開いた見出しは 4 つ（シェル・バルーン・位置を戻す・情報）で、試験に書き下した数と合った。3 つ目の「位置を戻す」を開き、1 行目を押した。
- Win32: 下の矢印 7 回で「位置を戻す」へ動き、右の矢印で開いた。子は「シェル位置初期化」「バルーン位置初期化」の順で、1 行目を Enter で選んだ。

### 画面の写し

置き場は、ワークツリーの `target\reactor-menu-run\20261223-093743\` である。**`target\` は git の管理の外にあり、ワークツリーを消すと写しも消える。** 写しから読み取ったことは次の節に書く。

| ファイル | 写っているもの |
|---|---|
| `pick-root.png` | WinUI3 のメニューの 1 段目 |
| `pick-alt.png` | Alt を押した後の 1 段目（見た目の違いなし） |
| `pick-sub1.png`〜`pick-sub4.png` | 順に「シェル」「バルーン」「位置を戻す」「情報」を開いたところ |
| `win32-menu.png` | Win32 のメニューの 1 段目 |
| `win32-submenu.png` | Win32 の「位置を戻す」の子のメニュー |

同じ置き場に、記録の行（`pick.txt`・`dismiss.txt`・`win32.txt`）と結果の一覧（`summary.txt`）もある。

### 写しで見た並び

1 段目は、WinUI3 も Win32 も次の 13 行・区切り線 4 本で、設計の「MenuLayout」の表と同じ順だった。Win32 では、この上に「Windows App Runtime のご案内...」と区切り線 1 本が付く。区切り線は先頭と末尾に無く、2 本続く所も無い。

| まとまり | 行（上から） |
|---|---|
| 1 | ゴースト（選べない）・他のゴーストを呼ぶ（選べない）・交代モード |
| 2 | シェル・バルーン・位置を戻す |
| 3 | ネットワーク更新・インストール…・置き場（選べない） |
| 4 | 設定…・情報 |
| 5 | 終了・すべて終了 |

- 薄い字の 3 行は、両方のメニューで同じだった。空の根で起動したので、「ゴースト」「他のゴーストを呼ぶ」の一覧は空である。根を `AREKA_ROOT` で渡したので、「置き場」の子は 3 つとも選べない。
- 子のメニューは、「位置を戻す」が「シェル位置初期化」「バルーン位置初期化」、「情報」が「説明書」「バージョン情報」の順だった。
- 「置き場」は開けないので、子の並びは写しでは確かめていない。
- WinUI3 の 1 段目の行の送りは、写しの上で約 78 画素、区切り線をまたぐ所で約 84 画素だった。行の余白とアイコンを変える前の見た目である。

## 2. 新しい見た目と、行の高さが変わった影響の確かめ（2026-12-23）

| 項目 | 値 |
|---|---|
| 日時 | 2026-12-23 11:46:16〜11:52 ごろ（日本時間） |
| コミット | `a7a087c97b532e25f0d64567b444f7e0a219fa1c`（`crates` と `tools` に未コミットの変更なし） |
| 台本 | `target\reactor-menu-run\run-look.ps1`（1 本ずつ・`AREKA_REACTOR_REAL_RUN=1`・排他テストの机を取って 1 回） |
| 画面 | 2880×1800・200%・明るいテーマ |
| Windows App Runtime | 2.7.2.0（areka の記録の `found=2.7.2.0 required=2.6.4.0`。この PC には 2.6.4.0 も入っているが、2.6.4.0 で動かした見た目は見ていない） |
| 検体 | `look` は `emo2` に PNG の `icon` を足した根と、descript だけのゴースト 4 体（壊れた PNG・`.ico`・`icon` なし・PNG） |

### 結果

7 本とも 1 回目の走りで緑になった。`skip:` の行・`answer=not_met`・`answer=unmeasured` は、どの試験も 0 件だった。走り終えた後に残った areka は無い。

| 台本の名前 | 試験 | 開始 | 秒 | 結果 |
|---|---|---|---|---|
| `look` | `menu_shows_glyphs_ghost_pictures_and_a_check_that_moves_no_label` | 11:46:16 | 64 | ok（exit 0） |
| `pick` | `winui3_menu_opens_on_right_click_and_a_clicked_item_acts_once` | 11:47:20 | 103 | ok（exit 0） |
| `dismiss` | `winui3_menu_closes_on_a_character_click_escape_and_alt_tab_without_choosing` | 11:49:03 | 34 | ok（exit 0） |
| `win32` | `win32_fallback_puts_the_guide_first_and_a_chosen_item_acts_once` | 11:49:37 | 36 | ok（exit 0） |
| `present` | `present_pick_click_inside_the_shown_rect_selects_the_item_and_returns_foreground` | 11:50:12 | 65 | ok（exit 0） |
| `keys` | `probe_keys_stacking_and_submenu_choice` | 11:51:18 | 34 | ok（exit 0） |
| `heading` | `probe_empty_heading_does_not_open_when_hovered` | 11:51:52 | 28 | ok（exit 0） |

`pick` と `win32` の `frame=ResetPosition` は、どちらも 1 件だった。`pick` で開いた見出しは 4 つだった。

### `look` の記録

メニューを 3 回開いた。3 回とも、1 段目は 13 行だった。

| 回 | `rows` | `cached` | `requested` | `.ico` のゴーストの絵 |
|---|---|---|---|---|
| 1 | 8 | 0 | 4 | 赤（控えは空で、この回に読んだ） |
| 2（中身だけを青に替え、大きさと更新時刻は元のまま） | 8 | 6 | 4 | 赤（控えから出した） |
| 3（更新時刻を変えた） | 8 | 6 | 4 | 青（読み直した） |

- `menu_picture_unusable` は 1 件で、壊れたファイルの「Look Broken」だけだった。
- `menu_icon_failed`・`menu_item_status_failed`・`menu_picture_reader_failed` は 0 件だった。
- 交代モードを入れた後、行の状態は空から「オン」に変わった。1 段目の 13 行の項目名の左端は、入れる前と後で 1 画素も動かなかった。
- 行の送りは、UI オートメーションの矩形で 62 画素（拡大率 100% に直して 31）、区切り線をまたぐ所で 80 画素（同じく 40）だった。エクスプローラーとの差は 5.3 の計測で記録する。

### 写しで見たこと

置き場は `target\reactor-menu-run\20261223-114616\`（git の管理の外）である。

| ファイル | 見たこと |
|---|---|
| `look-open1.png` | 1 段目の 13 行に図形が出て、項目名の左端がそろっている。選べない「置き場」は、図形も文字と同じくらい薄い |
| `look-open3.png` | 「交代モード」の図形だけが ✓ に替わり、ほかの 12 行は 1 回目と同じ |
| `look-open1-ghosts.png` | 選択中の `えも？？` は ✓ と絵が並び、重ならない。`.ico` と PNG の行に絵が出る。壊れたファイルと `icon` なしの行は文字だけで、項目名の左端はほかの行とそろう |
| `look-open3-call.png` | 選べない `えも？？` は、✓・絵・文字がそろって薄い。`.ico` の行は青に替わっている |
| `look-open1-info.png` | 「説明書」は開いた本、「バージョン情報」は札の図形 |
| `look-open1-reset.png` | 「シェル位置初期化」はシャツと戻る矢印、「バルーン位置初期化」は吹き出しと戻る矢印の図形 |

### この走りで確かめていないこと

- **開いているメニューに後から絵が届くところ（4.12）**: 1 回目の絵が、開く前に届いたのか後に届いたのかは、記録からは分からない。記録に残る「Look Broken」の返事は、メニューが開いた記録より 36 ミリ秒前だった。後から入れても項目名が動かないことの実機の証は、試作の計測（`research.md` の 17.4）だけである。
- **絵を読んでいる途中で areka を終えるところ**: 読み終わった後に終えている。途中で終える動きは、画面を使わない試験だけで確かめている。
- **選んだ項目が正しく動くこと（3.2）**: 実機で選んだのは「シェル位置初期化」と「交代モード」だけである。
- **絵の形（4.2）**: 検体は正方形の 1 色の絵だけである。縦横の比が違う絵・正方形でない `.ico`・動く絵は、画面では見ていない。
- **「置き場」の子の 3 つの図形（4.1）**: 検体の根では一覧を開けないので、写しでは見ていない。
