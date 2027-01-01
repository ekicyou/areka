# start-menu-entry の実機の確かめ

2027-01-01 に行った。登録・起動・チェック・解除は、開発者が自分の端末から areka を起動して確かめた。

## 環境

| 項目 | 値 |
|---|---|
| areka | 0.4.3・コミット `9175ae2af`・release ビルド（x64） |
| Windows | Windows 11 Pro 26H2（10.0.26300.10253） |
| Windows App Runtime | 2.7.2.0（x64） |
| 起こす areka | `target\start-menu-check\areka.exe`。zip を展開したときと同じ並びで、ゴーストは `emo2` だけ |
| 記憶と記録の置き場 | `target\start-menu-check\profile\areka\`。ログは `logs\` の下に 1 日 1 ファイル |

始める前から、プログラムのフォルダに `areka.lnk` が在った（2026-12-12 18:17 に作られた物）。指す先は `%LOCALAPPDATA%\Microsoft\WinGet\Packages\Areka.Areka.Portable_Microsoft.Winget.Source_8wekyb3d8bbwe\areka.exe` で、このファイルはもう無い。このまま項目を選ぶと書き替えられ、解除で消えるので、手順 2 で退避した。指す先が無いので、開発者の判断で元へは戻していない。

## 時間

### 起動に足される時間

起動のときに呼ばれる `start_menu::install` が戻るまでを、一時のテストで測った。新しいプロセスを 55 回起こし、どれも最初の 1 回の値を取った。デバッグビルドである。一時のテストは消した。

| CPU の使用率 | 最小 | 中央値 | 最大 | 50 ミリ秒を超えた回 |
|---|---|---|---|---|
| 84〜100%（ほかのセッションがビルドとテストをしている間） | 18 ミリ秒 | 39 ミリ秒 | 169 ミリ秒 | 55 回のうち 18 回 |
| 25% 以下 | 未実施 | 未実施 | 未実施 | 未実施 |

- 25% 以下に下がるのを合わせて 37 分待ったが、下がらなかった。空いているときの値は分からない。
- 据え付けは、最初にメニューを開くときまで遅らせない。開発者が起動した release ビルドのログでは、据え付けを含む区間（`initialize_layout_root` から `set_tick_gate` まで）が、5 回の起動で 18〜93 ミリ秒だった。ほかの据え付けも入る区間なので、`install` だけの時間はこれより短い。起動の速さは、手順の項目としては開発者に尋ねていない。
- 値には、Shell の DLL の最初の読み込みが入る。同じプロセスで続けて `programs_dir()` を呼ぶと、中央値は 11 ミリ秒だった。

CPU が空いているときに、次のコマンドで測り直せる。使用率が 2 回続けて 25% 以下のときだけ測り、10 回分を `target\task6\measure2.txt` に書く。12 分で打ち切る。窓は出ず、スタートメニューのファイルには触れない。

```powershell
pwsh -NoProfile -File 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-start-menu-entry-911510\target\task6\calm.ps1'
```

### メニューを開くときに足される時間

`research.md` 12.2 の値を使う。CPU の使用率が 25% 以下のとき、登録済みのショートカットの読みは、1 回目が 6.9〜15.9 ミリ秒、2 回目からは中央値で 1.1〜2.5 ミリ秒だった。登録していないときの在否の確かめは 0.1〜0.4 ミリ秒（1 回だけ 1.0 ミリ秒）である。どれも 50 ミリ秒に収まる。

## 結果

| 手順 | WinUI3 | Win32 |
|---|---|---|
| 1. 選ぶと、スタートメニューに `areka` が areka のアイコンで出る | OK | OK |
| 1. 一覧に出るまでの時間 | すぐ出た | OK（時間の報告は無い） |
| 1. 検索に出るまでの時間 | すぐ出た | OK（時間の報告は無い） |
| 2. スタートメニューから開くと、同じゴーストが出る | OK | OK |
| 3. チェックが付いている | OK | OK |
| 3. 行の高さと左端が隣の行とそろっている | OK | OK |
| 3. 登録の前と後で、メニューが開くまでの時間に目に付く差が無い | OK | OK |
| 4. もう一度選ぶと、スタートメニューから消える | OK | OK |

開発者の報告は、WinUI3 が「登録できた、一覧と検索にもすぐ出た」「emo2 が出た、チェックも付いてる」、2 つの周を終えた後が「全部 OK」である。秒数は測っていない。Win32 の周の項目ごとの報告は無い。登録・起動・チェック・解除は「全部 OK」とログから、アイコン・行のそろい・開く速さ・一覧と検索に出るまでの時間は「全部 OK」だけから OK とした。

ログでは、登録 4 回・解除 4 回がすべて成り、スタートメニューの失敗の記録（`start_menu_failed` など）は 1 件も無い。スタートメニューから開いた 2 回とも、ゴーストのフォルダは直に起動したときと同じだった。最後に、プログラムのフォルダに `areka.lnk` が無いことを見た。

| 実機のテスト | 結果 |
|---|---|
| `menu_look.rs`（登録を外した後） | 1 passed（84 秒）。「スタートメニューに登録」の行は、高さも文字の左端も「通知を受け取る」と同じ |

## 開発者の手順（5 分ほど）

コマンドは全部、自分で開いた PowerShell 7 に貼る。どのフォルダからでも動く。Claude のアプリの中の端末は使わない。

### 準備

1. 読むだけのコマンドで、今の状態を見る。動いている areka の `Id` と `Path` が出て、`Path` に `.claude\worktrees\` が入っていたら、ほかのセッションの試験なので終わるのを待つ。自分で起こした areka なら終了する。

   ```powershell
   Get-Process areka -ErrorAction SilentlyContinue | Select-Object Id, Path | Format-List; $f = Join-Path ([Environment]::GetFolderPath('Programs')) 'areka.lnk'; if (Test-Path -LiteralPath $f) { $t = (New-Object -ComObject WScript.Shell).CreateShortcut($f).TargetPath; "在る: $f -> $t (指す先のファイル: $(Test-Path -LiteralPath $t))" } else { "無い: $f" }
   ```

2. 手順 1 で「在る」と出たときだけ行う。次のコマンドは、今の `areka.lnk` をスタートメニューから退避用のフォルダへ移す。スタートメニューの古い `areka` は消える。戻し方は手順 11 にある。

   ```powershell
   Move-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('Programs')) 'areka.lnk') -Destination 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-start-menu-entry-911510\target\start-menu-backup\areka.lnk'
   ```

   スタートを開き、「すべて」の一覧から `areka` が消えたのを見てから進む。

### WinUI3 のメニュー

3. areka を起こす。`emo2` が画面に出て、記憶とログが `target\start-menu-check\` の中に書かれる。

   ```powershell
   Start-Process -FilePath 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-start-menu-entry-911510\target\start-menu-check\areka.exe'
   ```

4. キャラクターを右クリックする。「スタートメニューに登録」にチェックが無いのを見て、選ぶ。スタートメニューに `areka` が登録される。すぐにスタートを開き、次を見る。
   - 「すべて」の一覧に `areka` が出るまでの秒数
   - `areka` と打ち、検索に出るまでの秒数
   - 名前が `areka` で、アイコンが `areka.exe` と同じか
5. キャラクターのメニューの「終了」で areka を終わらせてから、スタートメニューの `areka` を開く。同じゴースト（`emo2`）が出るのを見る。
6. 出たキャラクターを右クリックし、次を見る。
   - 「スタートメニューに登録」にチェックが付いているか
   - 行の高さと文字の左端が、上の「通知を受け取る」とそろっているか
   - メニューが開くまでの時間が、手順 4 より目に付いて長くないか
7. もう一度「スタートメニューに登録」を選ぶ。登録が外れる。スタートの一覧と検索から `areka` が消えるのを見て、「終了」で areka を終わらせる。

### Win32 のメニュー

8. 次のコマンドは、Windows App Runtime が無いときと同じ動きの areka を起こす。環境変数はこの areka だけに渡り、端末には残らない。通知領域のアイコンは出ない。起きたら、手順 4 と同じことをする。

   ```powershell
   Start-Process -FilePath 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-start-menu-entry-911510\target\start-menu-check\areka.exe' -Environment @{ AREKA_REACTOR_RUNTIME = 'absent' }
   ```

9. 「終了」で終わらせてから、スタートメニューの `areka` を開く。同じゴーストが出るのだけを見て、「終了」で終わらせる。スタートメニューから起こした areka には環境変数が渡らず、メニューが WinUI3 になるので、ここではメニューを調べない。
10. 手順 8 のコマンドをもう一度使い、Win32 のメニューの areka を起こす。手順 6 と 7 と同じことをする。

### 終わり

11. 手順 1 のコマンドをもう一度貼り、「無い」と出るのを見る。退避した `areka.lnk` は、指す先が無くなっているので戻さなくてよい。戻すときは次のコマンドを使う。スタートメニューに古い `areka` がまた出る。退避用のフォルダはこのワークツリーと一緒に消える。

    ```powershell
    Move-Item -LiteralPath 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-start-menu-entry-911510\target\start-menu-backup\areka.lnk' -Destination (Join-Path ([Environment]::GetFolderPath('Programs')) 'areka.lnk')
    ```

### 報告する言葉

次の形で足りる。違った所だけ、何が見えたかを足す。

```text
WinUI3: 一覧 _ 秒・検索 _ 秒・名前とアイコン OK・起動 OK・チェック OK・行 OK・開く速さ OK・消えた OK
Win32:  一覧 _ 秒・検索 _ 秒・名前とアイコン OK・起動 OK・チェック OK・行 OK・開く速さ OK・消えた OK
最後の確かめ: 無い
```

## ログで裏付けること

ログの各行の頭には時刻とプロセス番号が付くので、どの起動の行かを分けられる。次の並びになれば、上の手順が通っている。

| 手順 | 起動 | 出るはずの記録 |
|---|---|---|
| 4 | 1 回目 | `menu_shown`（`via="winui3"`）→ `menu_selected`（`frame=StartMenu`）→ `start_menu_changed`（`change=Registered`） |
| 5〜7 | 2 回目（スタートメニューから） | `ghost_resolved` の `dir` が 1 回目と同じ → `menu_shown`（`via="winui3"`）→ `start_menu_changed`（`change=Removed`） |
| 8 | 3 回目 | `menu_shown`（`via="win32"`）→ `start_menu_changed`（`change=Registered`） |
| 9 | 4 回目（スタートメニューから） | `ghost_resolved` の `dir` が 1 回目と同じ |
| 10 | 5 回目 | `menu_shown`（`via="win32"`）→ `start_menu_changed`（`change=Removed`） |

- `Removed` は、メニューがチェックを付けて見せていたときだけ出る。手順 3 のチェックの裏付けになる。
- `start_menu_failed`・`start_menu_unreadable`・`start_menu_unavailable`・`start_menu_temp_left` は 1 件も出ないはずである。
- 名前・アイコン・出るまでの時間・行のそろい・一覧から消えることは、ログに残らない。
- WinUI3 の回のチェックと解除は、スタートメニューから起こした areka で見る。起こすのはエクスプローラーなので、Claude のアプリの書き込み先の影響を受けない。

## 実機のテスト

登録を外した後に、排他テストの机を借りて 1 回だけ回す。

```powershell
$env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --locked -p areka --test reactor_real_run menu_shows_glyphs_ghost_pictures_and_a_check_that_moves_no_label -- --test-threads=1 --nocapture
```
