# プライバシーポリシー

areka が利用者の情報をどう扱うかを書いたページです。The English version is [below](#privacy-policy).

## 最後に直した日と当てはまる版

最後に直した日: 2026-12-28

このポリシーは、zip・winget・Microsoft Store のどれで入れた areka にも当てはまります。入れ方で違う点は、その場所に書きます。

## Windows の通知

**【0.4.2 から】** areka は、ほかのアプリが出した Windows の通知を読み、動いているゴーストに渡せます。ゴーストが通知に反応して話せるようにするためです。

- 利用者が右クリックメニューの「通知を受け取る」を選ぶまで、通知は読まれません。
- 読まれるのは、通知を出したアプリの名前・題・本文です。動いているすべてのゴーストに渡されます。
- areka は、通知の内容を保存せず、外へ送りません。
- やめるときは、「通知を受け取る」をもう一度選んで外します。Windows の設定で許可を取り消すこともできます。

受け取った内容をゴーストのプログラムがどう扱うかは、ゴーストの作者が決めます。ゴーストが自分で保存したり、外へ送ったりすることを、areka は防げません。

## PC に残る情報

areka は、設定などの記憶と、動いている間に起きたことの記録を、利用者の PC のファイルに書きます。

- 記録にはゴーストの台詞が入ります。何も設定しなければ、今日を含めて 7 日分が残ります。
- 置き場は入れ方で違います。記憶の置き場と消し方は「[記憶の場所](usage-folders.md#記憶の場所)」に、記録の置き場と残す日数の変え方は「[記録のファイル](trouble.md#記録のファイル)」にあります。

## 外へ出る情報

areka が記録のファイルを開発者へ送ることはありません。情報が areka の外へ出るのは、次の場面です。

- **ネットワーク更新**: ゴースト・シェル・バルーンの配布元につなぎます。
- **台本が指す URL からのインストール**: ゴーストの台本に書かれた URL につなぎます。
- **AI のアプリとの接続**: 利用者がつないだ AI のアプリに、ゴーストの様子や記録などが渡ります。つながなければ渡りません。
- **ゴーストのプログラムが行う通信**: ゴーストは作者が作ったプログラムを含み、そのプログラムが自分で通信することがあります。相手と内容は、ゴーストの作者が決めます。

## 問い合わせ先

[GitHub の Issues](https://github.com/ekicyou/areka/issues) に書いてください。書いた内容は公開されます。知られて困る情報は書かないでください。

## Privacy Policy

This section is the English version of this page. It explains how areka handles your information.

### Last updated and covered versions

Last updated: 2026-12-28

This policy applies to areka whether you installed it from the zip file, with winget, or from the Microsoft Store. Where these differ, the difference is stated.

### Windows notifications

**[Since 0.4.2]** areka can read Windows notifications from other apps and pass them to the running ghosts (desktop characters), so that the ghosts can react to them.

- No notification is read until you choose "通知を受け取る" (Receive notifications) in the right-click menu.
- areka reads the name of the app that sent the notification, the title, and the body. It passes them to every running ghost.
- areka does not store the content of notifications or send it anywhere outside your PC.
- To stop, choose "通知を受け取る" again to turn it off. You can also withdraw the permission in Windows Settings.

The author of each ghost decides how its program handles the content it receives. areka cannot prevent a ghost from storing the content or sending it elsewhere.

### Information kept on your PC

areka writes its saved state, such as settings, and a log of what happened while it was running to files on your PC.

- The log includes the lines that ghosts speak. By default, logs are kept for 7 days, including today.
- The location depends on how you installed areka. These pages are in Japanese: "[記憶の場所](usage-folders.md#記憶の場所)" gives the location of the saved state and how to delete it, and "[記録のファイル](trouble.md#記録のファイル)" gives the location of the logs and how to change the number of days.

### Information that leaves your PC

areka never sends its log files to the developer. Information leaves areka in the following cases.

- **Network update**: areka connects to the distribution site of the ghost, shell, or balloon.
- **Installation from a URL in a script**: areka connects to the URL written in the ghost's script.
- **Connection to an AI app**: the AI app you connect receives information such as the state of the ghosts and the logs. Nothing is passed if you do not connect one.
- **Communication by a ghost's own program**: a ghost includes a program made by its author, and that program may communicate on its own. The author decides where it connects and what it sends.

### Contact

Please open an issue on [GitHub Issues](https://github.com/ekicyou/areka/issues). What you write there is public, so do not include information you want to keep private.
