# プライバシーポリシー

areka が利用者の情報をどう扱うかを書いたページです。The English version is [below](#privacy-policy).

## 最後に直した日と当てはまる版

最後に直した日: 2027-01-01

このポリシーは、zip・winget・Microsoft Store のどれで入れた areka にも当てはまります。入れ方で違う点は、その場所に書きます。

## Windows の通知

**【0.4.2 から】** areka は、ほかのアプリが出した Windows の通知を読み、動いているゴースト（デスクトップに住むキャラクター）に渡せます。ゴーストが通知に反応して話せるようにするためです。

- 利用者が右クリックメニューの「通知を受け取る」を選ぶまで、通知は読まれません。選んだときに、Windows が許可を求めることがあります。
- 読まれるのは、通知を出したアプリの名前・題・本文です。動いているすべてのゴーストに渡されます。
- areka は、通知の内容をファイルに保存せず、ネットワークへ送りません。
- やめるときは、「通知を受け取る」をもう一度選んで外します。Windows の「設定」の「プライバシーとセキュリティ」で、通知へのアクセスの許可を取り消すこともできます。

受け取った内容をゴーストのプログラムがどう扱うかは、ゴーストの作者が決めます。areka は、次のことを防げません。

- ゴーストのプログラムが、内容を自分で保存したり、外へ送ったりすること。
- 内容が areka の記録のファイルに残ること。ゴーストが通知を受け取ってすぐに返す台詞は、記録では省かれます。それでも、ゴーストが内容を、選択肢の文字・別のきっかけで話す台詞・開く URL・記録に残すように頼む文などに使ったときと、内容を受け取った別のゴーストが話したときは、記録に残ることがあります。環境変数 `RUST_LOG` で記録を詳しくしていると、残る物が増えます。詳しくは「[人に渡す前に](trouble.md#人に渡す前に)」にあります。
- 内容が AI のアプリへ渡ること。利用者が AI のアプリとつないでいると、バルーン（台詞が出る吹き出し）の絵・利用者が選んだ選択肢・記録を通じて渡ることがあります。

## PC に残る情報

areka は、次の情報を利用者の PC のファイルに書きます。

| 情報 | 中身 | 残る期間 |
| --- | --- | --- |
| 記憶 | 次の起動のために覚えておくこと。前回のゴースト、ゴーストの位置と大きさ、設定の値など | 消すまで |
| 記録 | 動いている間に起きたこと。ゴーストの台詞、利用者が選んだ選択肢の文字、フォルダとファイルの場所、開いた URL と通信先の URL、メールのリンクの宛先と文、ゴーストのプログラムが記録に残すように頼んだ文など | 何も設定しなければ、今日を含めて 7 日分。それより古いファイルは、areka を起動したときと、動いている間に日付が変わったときに消される。areka を起動しなければ、消されずに残る。`--option readonly` を付けた起動でも消されない。日数は、右クリックメニューの「設定…」の「記録を残す日数」で変えられる。「設定…」の窓は、Windows App Runtime（Microsoft の部品）が入っている PC で開く |
| スタートメニューのショートカット | **【0.4.5 から】** `areka.exe` の場所。zip か winget で入れた areka で、右クリックメニューの「スタートメニューに登録」を選んだときだけ書かれる | 同じ項目をもう一度選んでチェックを外すまで |
| エラーの知らせ | areka の内部でエラーが起きたときの、areka の版・日時・エラーの文など | 消すまで |
| 取り寄せたファイル | ゴーストの台本（話す内容と動きを書いた指示）に従って URL から取り寄せた、インストール用のファイル | インストールの後に消される。消せなかった物は、7 日を過ぎた後、次に取り寄せるときに消される |

記憶と記録の場所と、areka を外したときの扱いは、入れ方で違います。

| 入れ方 | 場所 | areka を外したとき |
| --- | --- | --- |
| zip | `areka.exe` のあるフォルダ | フォルダを消すと、一緒に消える |
| winget。書き込めないフォルダに zip を展開したときも同じ | `%LOCALAPPDATA%\areka\` | 残る。要らなければ、フォルダを手で消す |
| Microsoft Store | `%LOCALAPPDATA%\Packages\<areka のパッケージの名前>\LocalState\` | 一緒に消える。Windows の「設定」で areka を「リセット」したときも消える |

- areka の記憶は、表の場所の `profile\areka\` に入ります。記録は、その中の `logs\` に入ります。
- ゴースト・シェル（キャラクターの見た目）・バルーンごとの記憶は、それぞれのフォルダの中の `profile\areka\` に入ります。
- メニューの「置き場」で足したフォルダと、環境変数 `AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` で決めたフォルダの中の記憶や記録は、どの入れ方でも、areka を外した後に残ります。
- エラーの知らせは `%TEMP%` の `areka-panic-` で始まるファイル、取り寄せたファイルは `%TEMP%\areka\download\` の中のファイルです。どちらも、areka を外しただけでは消えません。
- AI のアプリとつなぐための中継は、areka の版などの情報とツールの一覧を、控えのファイルに保存します。控えは、areka の記憶の中の `mcp-bridge\` に入ります。中継を `areka.exe` の無いフォルダに置いたときは `%LOCALAPPDATA%\areka\mcp-bridge\` に入り、Microsoft Store 版の Claude Desktop では `%LOCALAPPDATA%\Packages\Claude_…\LocalCache\Local\areka\` に入ることがあります。この 2 つの場所の控えは、areka を外しても残ります。
- winget で 0.0.2 から上げ直して使っていたときは、0.0.2 が書いた記憶が、`%LOCALAPPDATA%\Microsoft\WinGet\Packages\` の中の、`Areka.Areka.Portable` で始まるフォルダに残ります。areka を外しても消えません。

消すときは、先に右クリックメニューの「すべて終了」で areka を終わらせます。

- 記録だけを消すときは、`logs` フォルダを消します。
- 記憶を消すときは、`profile\areka` フォルダを消します。areka の記憶のフォルダを消すと、中の記録も消えます。
- ゴーストのプログラムが自分で書いたファイルは、この手順では消えません。中身と場所は、ゴーストの作者が決めます。
- 起動オプション `--option readonly` を付けて起動すると、記憶と記録は書かれません。

areka は、これらのファイルを暗号化しません。読める人とプログラムは、次のとおりです。

- `%LOCALAPPDATA%`・`%APPDATA%`・`%TEMP%` の中のファイルは、Windows の標準の設定では、同じ Windows アカウントの利用者と、PC の管理者が読めます。
- zip を展開したフォルダと、利用者が決めたフォルダの中のファイルは、そのフォルダを読める人が読めます。場所によっては、同じ PC のほかの利用者も読めます。
- 同じ Windows アカウントで動くプログラムは、ゴーストのプログラムも含めて、これらのファイルを読めます。

詳しい場所は「[記憶の場所](usage-folders.md#記憶の場所)」と「[記録のファイル](trouble.md#記録のファイル)」にあります。

## 外へ出る情報

areka に、記録や利用の統計を開発者へ送る働きはありません。areka の働きで、情報が PC の外やほかのアプリへ渡るのは、次の 5 つの場面です。

| 場面 | 渡る相手と情報 | 利用者が選べること |
| --- | --- | --- |
| **ネットワーク更新** | ゴースト・シェル・バルーンの配布元に、取りに行くファイルの URL、areka の版、接続元の IP アドレスが伝わる | 右クリックメニューの「ネットワーク更新」を選ぶと始まる。ゴーストの台本からも始まり、そのときに確かめる画面は出ない。`--option readonly` を付けて起動すると、どちらも始まらない |
| **台本が指す URL からのインストール** | その URL のサーバーに、URL、areka の版、接続元の IP アドレスが伝わる | 確かめる画面なしに取り寄せが始まる。取り寄せた物に利用条件のファイルが入っているときは、入れる前に「利用条件」の画面が出て、「いいえ」で断れる。`--option readonly` を付けて起動すると始まらない |
| **リンクやファイルを開くことと、プログラムの起動** | Windows の既定のブラウザーやメールのアプリなどに、URL、メールの宛先と文、ファイルの場所が渡る。ブラウザーで開いたサイトにも伝わる。台本は、PC の中のプログラムも起動できる。起動されたプログラムは、利用者の Windows アカウントの権限で動く | 利用者がリンクか、案内の画面の「はい」を押すと開く。台本の指示でも、確かめる画面なしに開き、プログラムも起動される。台本の指示を止める設定は無い |
| **AI のアプリとの接続** | 利用者がつないだ AI のアプリ（Claude Desktop など）に、ゴーストの名前と状態、キャラクターとバルーンの絵、記録、利用者が選んだ選択肢とマウスの操作、設定の値などが渡る | つなぐかどうかを決められる。環境変数 `AREKA_MCP_PORT` を `0` にするか、`--sstp-listen none` を付けて起動すると、接続を受け付けない。`--sstp-listen` に番号を書いて起動すると、`AREKA_MCP_PORT` の値は使われず、その番号で待ち受ける |
| **ゴーストのプログラムが行う通信** | 相手と内容は、ゴーストの作者が決める | 入れるゴーストと、起動するゴーストを選べる。`--option dontloadmodule` を付けて起動すると、ゴーストのプログラムは読み込まれず、ゴーストは話さない |

- ネットワーク更新と URL からのインストールの通信に、areka が利用者の名前や記録を付け足すことはありません。
- つなぐ先の URL と台本の中身は、ゴーストなどの作者が決めます。ゴーストは、受け取った情報を URL に含められます。
- URL が `http://` で始まるとき、通信は暗号化されません。
- areka は、動いている間、同じ PC の中からの接続を待ち受けます。パスワードなどの確かめはありません。AI のアプリをつないでいなくても、同じ PC で動くほかのプログラムは、AI のアプリに渡るのと同じ情報を受け取れます。ほかの PC からはつなげません。
- AI のアプリに渡った情報の扱いは、そのアプリの提供元が決めます。
- ゴーストのプログラムは、利用者の Windows アカウントの権限で動きます。クリック、選択肢の答え、キャラクターの上に落としたファイルの場所などを、areka から受け取ります。
- キャラクターかバルーンの窓がキーボードの入力先になっている間に押したキーは、その窓のゴーストのプログラムに渡ります。渡るのは、キーの名前と番号、押し続けた回数、一緒に押していた Shift・Ctrl・Alt です。日本語入力がオンの間の文字キーは、どれも同じ番号 229 で渡り、打った字は渡りません。ほかのアプリの窓に向けて押したキーは渡りません。

`--` で始まる物は起動オプションです。`areka.exe --option readonly` のように、`areka.exe` の後ろに付けて起動します。winget と Microsoft Store で入れたときは、`areka --option readonly` と打ちます。詳しくは「[起動オプション](options.md)」にあります。

## 問い合わせ先

[GitHub の Issues](https://github.com/ekicyou/areka/issues) に書いてください。書いた内容は公開されます。知られて困る情報は書かないでください。

## Privacy Policy

This section is the English version of this page. It explains how areka handles your information.

### Last updated and covered versions

Last updated: 2027-01-01

This policy applies to areka whether you installed it from the zip file, with winget, or from the Microsoft Store. Where these differ, the difference is stated.

### Windows notifications

**[Since 0.4.2]** areka can read Windows notifications from other apps and pass them to the running ghosts (characters that live on your desktop), so that the ghosts can react to them.

- No notification is read until you choose "通知を受け取る" (Receive notifications) in the right-click menu. Windows may ask for your permission when you choose it.
- areka reads the name of the app that sent the notification, the title, and the body. It passes them to every running ghost.
- areka does not save the content of notifications to files or send it over the network.
- To stop, choose "通知を受け取る" again to turn it off. You can also withdraw the permission to access notifications under "Privacy & security" in Windows Settings.

The author of each ghost decides how its program handles the content it receives. areka cannot prevent the following.

- The ghost's program may store the content or send it elsewhere.
- The content may remain in areka's log files. The line a ghost speaks immediately in response to a notification is left out of the log. Even so, the content may remain in the log if the ghost uses it in places such as the text of a choice, a line spoken for another reason, a URL it opens, or text it asks areka to log, or if another ghost that received the content speaks it. If you make the log more detailed with the environment variable `RUST_LOG`, more may remain. More details are on another page, in Japanese: "[人に渡す前に](trouble.md#人に渡す前に)" (before you share log files).
- The content may reach an AI app. If you have connected an AI app, it may receive the content through pictures of the balloon (the speech bubble that shows a ghost's lines), through the choices you selected, or through the log.

### Information kept on your PC

areka writes the following information to files on your PC.

| Information | Content | How long it is kept |
| --- | --- | --- |
| Saved state | What areka remembers for the next start, such as the last ghost, the position and size of ghosts, and the values of settings | Until you delete it |
| Log | What happened while areka was running, such as the lines ghosts spoke, the text of the choices you selected, locations of folders and files, URLs that were opened or contacted, the addresses and text of mail links, and text that a ghost's program asked areka to log | 7 days including today, unless you change it. Older files are deleted when areka starts, and when the date changes while it is running. If you do not start areka, they are not deleted and remain. A start with `--option readonly` does not delete them either. You can change the number of days with "記録を残す日数" (Days to keep logs) under "設定…" (Settings) in the right-click menu. The "設定…" window opens on a PC that has Windows App Runtime (a component from Microsoft) installed |
| Start menu shortcut | **[Since 0.4.5]** The location of `areka.exe`. Written only when areka was installed from the zip file or with winget and you choose "スタートメニューに登録" (Add to Start menu) in the right-click menu | Until you choose the same item again and clear its check mark |
| Error reports | When an internal error occurs in areka, the version of areka, the date and time, the error message, and similar details | Until you delete them |
| Downloaded files | Installation files downloaded from a URL by following a ghost's script (instructions for what it says and does) | Deleted after installation. A file that could not be deleted is removed at the next such download once it is more than 7 days old |

Where the saved state and the log are kept, and what happens when you remove areka, depend on how you installed it.

| Installed from | Location | When you remove areka |
| --- | --- | --- |
| zip file | The folder that contains `areka.exe` | Deleted together with the folder when you delete it |
| winget, or a zip file extracted to a folder that cannot be written to | `%LOCALAPPDATA%\areka\` | Kept. Delete the folder yourself if you do not need it |
| Microsoft Store | `%LOCALAPPDATA%\Packages\<areka's package name>\LocalState\` | Deleted together with areka. Also deleted when you "Reset" areka in Windows Settings |

- The saved state of areka is in `profile\areka\` under the location in the table. The log is in `logs\` inside that folder.
- The saved state of each ghost, shell (a character's appearance), and balloon is in `profile\areka\` inside its own folder.
- The saved state and logs in folders you added with "置き場" (Folders) in the menu, or in the folder you set with the environment variable `AREKA_USER_ROOT` or `AREKA_PROFILE_DIR`, remain after you remove areka, however you installed it.
- Error reports are files in `%TEMP%` whose names begin with `areka-panic-`. Downloaded files are in `%TEMP%\areka\download\`. Removing areka alone does not delete either of them.
- The relay that connects AI apps saves information such as the version of areka, and the list of tools, to cache files. The cache is in `mcp-bridge\` inside the saved state of areka. If you put the relay in a folder without `areka.exe`, the cache is in `%LOCALAPPDATA%\areka\mcp-bridge\`, and with Claude Desktop from the Microsoft Store it may be in `%LOCALAPPDATA%\Packages\Claude_…\LocalCache\Local\areka\`. The cache in these two locations remains after you remove areka.
- If you upgraded from 0.0.2 with winget, the saved state written by 0.0.2 remains in the folder whose name begins with `Areka.Areka.Portable` under `%LOCALAPPDATA%\Microsoft\WinGet\Packages\`. Removing areka does not delete it.

Before you delete anything, close areka with "すべて終了" (Exit all) in the right-click menu.

- To delete only the log, delete the `logs` folder.
- To delete the saved state, delete the `profile\areka` folder. Deleting the folder of areka's own saved state also deletes the log inside it.
- These steps do not delete files that a ghost's program wrote by itself. The author of the ghost decides their content and location.
- If you start areka with the option `--option readonly`, the saved state and the log are not written.

areka does not encrypt these files. The following people and programs can read them.

- With the standard Windows settings, files in `%LOCALAPPDATA%`, `%APPDATA%` and `%TEMP%` can be read by the user of the same Windows account and by administrators of the PC.
- Files in the folder where you extracted the zip file, and in folders you chose yourself, can be read by anyone who can read that folder. Depending on where it is, other users of the same PC can read them too.
- Programs running under the same Windows account, including the programs of ghosts, can read these files.

More detailed locations are on other pages, in Japanese: "[記憶の場所](usage-folders.md#記憶の場所)" (saved state) and "[記録のファイル](trouble.md#記録のファイル)" (log files).

### Information that leaves your PC

areka has no function that sends logs or usage statistics to the developer. Through areka's own functions, information goes outside your PC or to other apps in the following five cases.

| Case | Who receives what | What you can choose |
| --- | --- | --- |
| **Network update** | The distribution site of the ghost, shell, or balloon receives the URLs of the files requested, the version of areka, and the IP address you connect from | It starts when you choose "ネットワーク更新" (Network update) in the right-click menu. A ghost's script can also start it, without asking you for confirmation. If you start areka with `--option readonly`, neither can start it |
| **Installation from a URL in a script** | The server of that URL receives the URL, the version of areka, and the IP address you connect from | The download starts without asking you for confirmation. If the downloaded file contains terms of use, a "利用条件" (Terms of use) screen appears before installation, and you can refuse with "いいえ" (No). If you start areka with `--option readonly`, it does not start |
| **Opening links and files, and starting programs** | The default browser, mail app, or other app in Windows receives the URL, the address and text of the mail, or the location of the file. A site opened in the browser also receives the information in the URL. A script can also start programs on your PC. A program started this way runs with the permissions of your Windows account | They open when you click a link, or "はい" (Yes) on a screen that offers to open a page. A script can also open links and files, and start programs, without asking you for confirmation. There is no setting that stops scripts from doing so |
| **Connection to an AI app** | The AI app you connect (such as Claude Desktop) receives information such as the names and status of ghosts, pictures of characters and balloons, the log, the choices you selected, your mouse operations on ghosts, and the values of settings | You decide whether to connect one. If you set the environment variable `AREKA_MCP_PORT` to `0`, or start areka with `--sstp-listen none`, areka does not accept connections. If you start areka with a port number in `--sstp-listen`, the value of `AREKA_MCP_PORT` is not used, and areka waits on that port |
| **Communication by a ghost's program** | The author of the ghost decides where it connects and what it sends | You can choose which ghosts to install and start. If you start areka with `--option dontloadmodule`, the programs of ghosts are not loaded, and the ghosts do not speak |

- In network updates and installations from a URL, areka does not add your name or logs to the communication.
- The authors of ghosts and other items decide the URLs to connect to and the content of scripts. A ghost can include information it has received in a URL.
- When a URL begins with `http://`, the communication is not encrypted.
- While it is running, areka waits for connections from inside the same PC. It does not check a password or anything similar. Even if you have not connected an AI app, other programs running on the same PC can receive the same information that an AI app would. Other PCs cannot connect.
- The provider of the AI app decides how it handles the information it receives.
- The programs of ghosts run with the permissions of your Windows account. They receive information from areka such as your clicks, your answers to choices, and the locations of files you drop on a character.
- Keys you press while a character or balloon window has the keyboard focus are passed to the program of the ghost of that window. It receives the name and code of the key, how many times it repeated while held down, and whether Shift, Ctrl, or Alt was pressed with it. While Japanese input is on, every character key is passed as the same code, 229, and the character you typed is not passed. Keys you press in the windows of other apps are not passed.

Items that begin with `--` are startup options. Add them after `areka.exe` when you start areka, for example `areka.exe --option readonly`. If you installed areka with winget or from the Microsoft Store, type `areka --option readonly`. More details are on another page, in Japanese: "[起動オプション](options.md)" (startup options).

### Contact

Please open an issue on [GitHub Issues](https://github.com/ekicyou/areka/issues). What you write there is public, so do not include information you want to keep private.
