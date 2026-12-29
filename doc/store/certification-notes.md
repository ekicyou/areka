# 認定の担当者へ渡す文

Microsoft Store の申請で、認定（提出したアプリを Microsoft が審査すること）の担当者へ渡す文です。Partner Center（ストアの開発者向けの管理画面）の「Submission options」のページと、「追加のテスト情報」（Additional Testing Info）のページに入れます。このページの文は、ストアの利用者には見えません。

## 使い方

- 英語の `text` の囲みの中を、そのまま欄に写します。日本語の文は、開発者が中身を確かめるための訳で、申請には入れません。
- 提出する版ごとに、手順のとおりに動くことと、WACK（ストアの検査の一部を手元で回す道具）の結果を確かめます。
- パッケージの名前や製品 ID など、ストアが割り当てた値は、この文書に書きません。

欄の上限と、英語の文の字数は次のとおりです（2026-12-28 に確かめました。改行も 1 字と数えます）。

| 欄 | 上限 | 英語の文 |
|---|---|---|
| Restricted capabilities | 500 字（2026-12-29 に、Partner Center の「申請オプション」のページの欄で確かめた。公式の説明に上限の記載はない） | 483 字 |
| Notes for certification | 6,000 字（2026-12-29 に、Partner Center の「追加のテスト情報」のページの欄で確かめた） | 4,563 字 |

写した後に、画面で文の終わりまで入っていることを確かめます。

## Restricted capabilities の欄

`runFullTrust` が要る理由を書きます。通知を読む `userNotificationListener` は、この欄の対象（restricted capability）ではないので、次の「Notes for certification」に書きます。500 字に入らない詳しい説明も、そちらの「RUNFULLTRUST」に書きます。

English:

```text
areka is a Win32 desktop app (Windows.FullTrustApplication). It needs runFullTrust to: 1) start a 32-bit helper process in its package that loads ghost DLLs; 2) show transparent, click-through windows on the desktop; 3) install ghosts from files and open links, files, and programs; 4) accept connections from the same PC (127.0.0.1) for an AI app the user connects. It runs with normal user permissions: no admin rights, drivers, or services. Details are in Notes for certification.
```

日本語:

```text
areka は Win32 のデスクトップアプリです（Windows.FullTrustApplication）。runFullTrust は、次のことに要ります。1) パッケージの中の 32 ビットの補助プログラムを起動し、ゴーストの DLL を読み込む。2) クリックが後ろへ届く透過の窓を、デスクトップに表示する。3) ゴーストをファイルから入れ、リンク・ファイル・プログラムを開く。4) 利用者がつないだ AI のアプリのために、同じ PC の中（127.0.0.1）からの接続を受ける。利用者のふつうの権限で動き、管理者の権限・ドライバー・サービスは使いません。詳しくは「Notes for certification」に書きました。
```

## Notes for certification の欄

手順の 4 で話すのは、初めての起動で出る同梱のゴースト「えも？？」の 2 人です。通知について話す台詞は、sha256 が `b128eb0e…f7c0` の `emo2.nar` で確かめました。リポジトリの `vendors/sample_ghost/emo2.nar` はこれより古く、その台詞がありません。`/release` が公開の最新に入れ替えるので、提出する物は、入れ替えた後の版で作ります。

English:

```text
areka is a display engine specialized in running desktop characters ("ghosts"). The artwork, lines, and reactions belong to each ghost (one is included as a sample), made by its own author, not to areka itself. All text is in Japanese. No account, paid service, or extra file is needed. Windows installs the packages areka needs.

STEPS
1. Open "areka" from Start. Two characters appear on the desktop and talk in speech bubbles. There is no main window. Wait until they stop talking.
2. Double-click a character. In the choices it shows, click "閉じる" (Close, the last). The character answers. If the choices disappear (in about 30 seconds), double-click again.
3. Right-click a character. In the menu, open "情報" (Information, third from the bottom) and choose "バージョン情報" (Version information). A window shows the version. Close it.
4. Right-click a character and choose "通知を受け取る" (Receive notifications). If Windows asks permission, allow it. Let another app show a new notification. The characters talk about it and may name the app, but never show the title or text.
5. In the same menu, choose "すべて終了" (Exit all, the last). The characters say goodbye and areka closes.

RUNFULLTRUST
areka is a Win32 desktop app. It uses runFullTrust to do the following.

1. Start a helper process. The program of a ghost is a DLL, and most of these DLLs, including that of the included ghost, are 32-bit. areka.exe is 64-bit and cannot load them, so it starts areka-shiori-host.x86.exe from its own package, and that process loads the DLL. A 64-bit helper is also included for 64-bit DLLs.
2. Show transparent windows directly on the desktop. Clicks on the transparent parts go to the window behind. For this, areka reads the cursor position and the mouse button state, and changes Win32 window styles.
3. Use files and programs. Users can install ghosts from files and keep them in folders they choose. Ghost scripts can open links and files and start programs.
4. While running, listen for connections from the same PC (127.0.0.1 only), so that an AI app the user connects, such as Claude Desktop, can make a ghost talk. The AI app starts areka.exe with --mcp-bridge as a relay.

areka runs with the user's normal permissions. It does not ask for administrator rights and does not install drivers or Windows services.

NOTIFICATIONS
areka uses userNotificationListener to let ghosts react to notifications. It reads none until the user chooses that item. It passes the app name, title, and body to running ghosts, and does not save or send them itself. A ghost's program could do so, and text a ghost reuses may remain in areka's log or reach an AI app the user connected. Details: https://ekicyou.github.io/areka/privacy.html

WACK
The optional test "Blocked executables" fails. areka.exe starts its helper and opens links, files, and programs. areka.exe and pasta.dll contain process-launch APIs or names such as cmd.exe. "REG" in the ghost scripts is a variable name.

AGE RATING
The rating answers cover areka and the included ghost, "えも？？". The artwork shows no nudity or sexual acts, and no line describes a sexual act. The mild suggestive content is declared in the questionnaire. We answered No to "sexual situations involving persons who appear to be under 18", because we read this item as overtly sexual situations. For your review, the related facts are:
- "Murasaki", one of its two characters, is described as "forever 14 years old". A few jokes mention whether her chest has grown.
- Users can touch any part of a desktop character with the mouse, so a character needs some reaction. Each character has two touch areas: the head, and the body from shoulders to hips. The body area includes the chest, but nothing reacts to the chest separately. If a user touches Murasaki's body, she gets angry or tells the user to stop, or the other character scolds the user.
If you read this item differently, please tell us. We will answer the questionnaire again.

ADDED GHOSTS
areka is a runtime for ghosts, in the same way that Python is a runtime for scripts. Users can add ghosts made by others. These are extensions users obtain elsewhere and choose to install, and may contain programs (DLLs). areka has no ghost catalog or store, and its developer does not host, sell, or check these ghosts, cannot control what users add, and is not responsible for them. Their authors are. The developer of areka also publishes their own ghosts on a separate website; except for "えも？？", they are not in this package. A ghost's script can also start an update or an installation.
```

日本語:

```text
areka は、デスクトップのキャラクター（「ゴースト」）を動かすことに特化した表示エンジンです。キャラクターの絵・台詞・反応は、areka 本体ではなく、それぞれの作者が作ったゴースト（作例として 1 つを同梱）の側にあります。文はすべて日本語です。アカウントも、有料のサービスも、追加のファイルも要りません。areka が依存するパッケージは、Windows が入れます。

手順
1. スタートメニューから「areka」を開きます。デスクトップに 2 人のキャラクターが出て、吹き出しで話します。メインの窓はありません。話し終わるまで待ちます。
2. キャラクターをダブルクリックします。吹き出しに出た選択肢の「閉じる」（最後の項目）をクリックします。キャラクターが答えます。選択肢は約 30 秒で消えます。消えたら、もう一度ダブルクリックします。
3. キャラクターを右クリックします。メニューの「情報」（下から 3 つ目）を開き、「バージョン情報」を選びます。版を示す窓が出ます。窓を閉じます。
4. キャラクターを右クリックし、「通知を受け取る」を選びます。Windows が許可を求めたら、許可します。次に、別のアプリに新しい通知を出させます。2 人のキャラクターが、それについて話します。アプリの名前を言うことはありますが、通知の題と本文は表示しません。
5. 同じメニューで「すべて終了」（一番下の項目）を選びます。キャラクターが別れの挨拶をして、areka が終わります。

RUNFULLTRUST
areka は Win32 のデスクトップアプリです。runFullTrust は、次のことに使います。

1. 補助プログラムの起動。ゴーストのプログラムは DLL で、同梱のゴーストの物を含めて、ほとんどが 32 ビットです。64 ビットの areka.exe には読み込めないので、パッケージの中の areka-shiori-host.x86.exe を起動し、そのプロセスが DLL を読み込みます。64 ビットの DLL 用に、64 ビットの補助プログラムも入っています。
2. デスクトップへの透過の窓の表示。透明な所のクリックは、後ろの窓に届きます。そのために、カーソルの位置とマウスのボタンの状態を読み、Win32 の窓のスタイルを変えます。
3. ファイルとプログラムの利用。利用者は、ゴーストをファイルから入れ、自分で選んだフォルダに置けます。ゴーストの台本は、リンクとファイルを開き、プログラムを起動できます。
4. 動いている間の、同じ PC の中（127.0.0.1 だけ）からの接続の待ち受け。利用者がつないだ AI のアプリ（Claude Desktop など）が、ゴーストに話させるためです。AI のアプリは、areka.exe を --mcp-bridge 付きで起動し、中継として使います。

areka は、利用者のふつうの権限で動きます。管理者の権限を求めず、ドライバーも Windows のサービスも入れません。

通知
areka は、ゴーストが通知に反応できるように userNotificationListener を使います。利用者がその項目を選ぶまで、通知は 1 件も読みません。アプリの名前・題・本文を、動いているゴーストに渡します。areka 自身は、保存も送信もしません。ゴーストのプログラムは、保存や送信ができます。ゴーストが使い回した文は、areka の記録に残ることや、利用者がつないだ AI のアプリに渡ることがあります。詳しくは https://ekicyou.github.io/areka/privacy.html にあります。

WACK
任意の検査「ブロック済みの実行可能ファイル」は不合格になります。areka.exe は、補助プログラムを起動し、リンク・ファイル・プログラムを開きます。areka.exe と pasta.dll には、プロセスを起動する API か、cmd.exe などの名前が入っています。ゴーストの台本にある「REG」は、変数の名前です。

年齢の区分
年齢の区分の答えは、areka 本体と、同梱のゴースト「えも？？」についての物です。絵に裸や性行為はなく、性行為を描写する台詞もありません。軽いほのめかしは、質問票で申告しました。「18 歳未満と思われる人物が関係する性的状況」には、露骨に性的な状況を指すと読んで「いいえ」と答えました。確かめていただくために、関わる事実を書きます。
- 2 人のキャラクターのうち「むらさき」は、「永遠の 14 歳」という設定です。胸が大きくなったかを話す冗談が、いくつかあります。
- 利用者は、デスクトップのキャラクターのどこにでもマウスで触れるので、何かの反応が要ります。触って反応する所は、2 人とも、頭と、肩から腰までの体の 2 つです。体の範囲は胸を含みますが、胸だけに反応する所はありません。「むらさき」の体に触ると、「むらさき」が怒るか、やめるように言うか、もう 1 人が利用者をとがめます。
この項目の読み方が違うときは、お知らせください。質問票に答え直します。

後から入れるゴースト
areka は、ゴーストを動かす実行環境です。Python がスクリプトの実行環境であるのと同じです。利用者は、ほかの人が作ったゴーストを足せます。利用者が別の所で手に入れ、選んで入れる拡張で、中にプログラム（DLL）を含むことがあります。areka にゴーストの一覧や店はありません。areka の開発者は、これらのゴーストを置くことも、売ることも、調べることもせず、利用者が何を足すかを制御できず、責任を負いません。責任は、それぞれの作者にあります。areka の開発者も、自作のゴーストを別のサイトで公開しています。「えも？？」のほかは、このパッケージに入っていません。ゴーストの台本から、更新やインストールが始まることもあります。
```

### WACK について書いたことの根拠

- 結果と中身は、[MSIX 版の作り方と確かめ方](../msix-packaging.md)の「WACK」にあります。手元用の x64 のパッケージ（版 0.4.1）を 2026-12-27 に掛けた結果です。全体は合格で、合格でない項目はこの 1 つだけでした。
- 項目の英語の名前と、任意の検査がストアの審査に使われないことは、[Windows Desktop Bridge app tests](https://learn.microsoft.com/en-us/windows/uwp/debug-test-perf/windows-desktop-bridge-app-tests) にあります。
- 提出する物を WACK に掛けて、ほかの項目も合格でなくなったときは、その項目と理由を英語の文に足します。
