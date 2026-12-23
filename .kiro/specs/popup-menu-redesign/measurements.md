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
