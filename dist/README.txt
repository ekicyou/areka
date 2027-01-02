areka（α 版）をお使いになる方へ
================================

areka は、デスクトップにキャラクター（ゴースト）を住まわせる Windows 用のアプリです。
この説明書は 2027-01-01 時点の内容です。α 版なので、書いてあることは今後変わります。

Windows 11 以降の 64 ビット版で動きます。
この説明書にはネットにつながらない所でも要ることだけを書いています。詳しい説明はマニュアルにあります。
　https://ekicyou.github.io/areka/


■ 起動

・zip を展開して使うときは、展開したフォルダの中の areka.exe を開きます。
・winget で入れたときは、新しく開いたターミナルで areka と打ちます。
・zip か winget で入れたときは、キャラクターを右クリックして、メニューの「スタートメニューに登録」を選ぶと、次からスタートメニューの「areka」でも起動できます。登録してあると、項目にチェックが付きます。
・zip を展開したフォルダを動かした後は、動かした先の areka.exe を開いて、「スタートメニューに登録」を選び直します。
・areka を外す前に、「スタートメニューに登録」を選んでチェックを外します。外さずに消すと、スタートメニューに開けない「areka」が残ります。
・Microsoft Store から入れたときは、スタートメニューの「areka」を開きます。ターミナルで areka と打っても起動します。
・areka が動いているときにもう一度起動しても、2 つ目の areka は起動しません。動いているゴーストがほかの窓の手前に出ます。
・動いている areka が答えないときは、「areka を起動できません」という知らせが出ます。動いている areka を終わらせてから、もう一度起動します。終わらせ方は下の「■ 終了」と「反応しなくなったとき」にあります。
・記憶の置き場（下の「■ 記憶の置き場」にあります）が違う areka は、同時に動きます。たとえば、書けるフォルダに zip を展開した areka と、winget で入れた areka です。
・初めての起動では同梱のゴースト「えも？？」が出ます。
・もう 1 体の同梱のゴースト「窓際のぱすたさん」に切り替えるときは、キャラクターを右クリックして、メニューの「ゴースト」から選びます。Microsoft Store の版には入っていません。
・ゴースト・シェル（キャラクターの見た目）・バルーン（せりふを表示する吹き出し）を増やすときは、配布されている .nar ファイル（ゴーストなどを 1 つにまとめたファイル）をキャラクターの上へ落とすか、メニューの「インストール…」で選びます。


■ 終了

・キャラクターを右クリックして、メニューの「終了」を選びます。別れの台詞のあとに終わります。複数のゴーストが動いているときは、そのゴーストだけが終わります。
・メニューの「すべて終了」を選ぶと、全部のゴーストと areka が終わります。
・キャラクターかバルーンをクリックしてから Alt＋F4 を押しても、「終了」と同じです。


■ 困ったとき

反応しなくなったとき:

・キャラクターを、Ctrl と Shift を押しながら左ダブルクリックします。確かめる画面も別れの台詞も出ずに、全部のゴーストと areka がすぐに終わります。
・それでも終わらないときは、Ctrl＋Shift＋Esc でタスク マネージャーを開き、「詳細」の areka.exe を右クリックして「タスクの終了」を選びます。次の起動では前回のゴーストではなく「えも？？」が出ます。areka.exe が 2 行以上あるときは、「プロセス」に移り、列の見出しを右クリックして「コマンド ライン」を出します。areka の行の左端に印があれば押して開き、--mcp-bridge が付いていない areka.exe の行を同じように終わらせます。付いている行は、Claude Desktop とつなぐ中継（頼みを areka へ取り次ぐプログラム）です。

areka.exe を開くと Windows の警告が出るとき:

・areka.exe に署名が無いためです。https://github.com/ekicyou/areka/releases からダウンロードした zip かどうかを確かめてください。ほかの場所で手に入れた物なら、開かないでください。
・配布元を確かめて、開いてよいと判断したら、警告の「詳細情報」を選ぶと出る「実行」で開けます。
・スマート アプリ コントロールに止められたパソコンでは、areka を使えません。パソコンを守る機能は切らないでください。

キャラクターが見つからないとき:

・ほかの窓の後ろにあるときは、通知領域（タスクバーの時計の近く）のアイコンを左クリックすると、手前に出ます。areka をもう一度起動しても出ます。
・画面の外に出ているときは、通知領域のアイコンを右クリックして、「位置を戻す」の「シェル位置初期化」を選びます。左クリックでは戻りません。
・通知領域のアイコンは Windows App Runtime 2.6.4 以降が入っているパソコンにだけ出ます。アイコンが無いときは、タスクバーの areka のボタンを右クリックして「ウィンドウを閉じる」を選び、全部のゴーストを終わらせてから、もう一度起動します。画面の外に出ていたキャラクターは、画面の中に戻ります。

原因を調べるとき:

・areka は動いている間に起きたことを記録のファイルに書きます。ファイルは 1 日に 1 つで、メモ帳などで開けます。置き場は次のとおりです。
　zip を展開して使っているとき: areka.exe の隣の profile\areka\logs\
　winget で入れたときなど: %LOCALAPPDATA%\areka\profile\areka\logs\
　Microsoft Store から入れたとき: %LOCALAPPDATA%\Packages\<areka のパッケージの名前>\LocalState\profile\areka\logs\
　環境変数 AREKA_USER_ROOT を設定しているとき: そのフォルダの中の profile\areka\logs\
・winget で入れたときなどの場所は、エクスプローラーのアドレスバーに貼り付けると開けます。Microsoft Store から入れたときは、アドレスバーに %LOCALAPPDATA%\Packages を貼り付けて開き、名前に areka を含むフォルダの中の LocalState フォルダを開きます。
・記録には、ゴーストの台詞の全文や、Windows のユーザー名が入ったフォルダの場所も残ります。人に渡す前に、中身を確かめてください。

ほかの困ったことは、マニュアルの「困ったとき」にあります。
　https://ekicyou.github.io/areka/trouble.html


■ 起動オプション

起動オプションは、起動するときに areka の動きを変えるための指定です。areka.exe の後ろに空白で区切って書きます。たとえばコマンドプロンプトで次のように打ちます。C:\areka は、areka.exe のあるフォルダに書き換えます。winget か Microsoft Store から入れたときは、1 行目を打たずに、areka.exe の代わりに areka と打ちます。

　cd /d C:\areka
　areka.exe --ghost emo2 --option nobootcheck

・--ghost <ゴーストの名前かフォルダ>: 起こすゴーストを決めます。
・--random: ゴーストを無作為に 1 体選んで起こします。
・--install <.nar のファイル> …: 起動の途中、ゴーストを選ぶ前に .nar を入れます。
・--option nobootcheck: 前回きれいに終わらなかったときも、いつもどおりにゴーストを選びます。
・--option dontloadmodule: ゴーストの SHIORI（台詞を考える部品）を読み込まずに起動します。ゴーストは何も話しません。
・--option readonly: 記憶などを何も書かずに起動します。ほかの areka や SSP（areka と同じようにゴーストを動かすアプリ）が動いていても、確かめずに自分で起動します。
・--option standalone: areka が動いていても、その areka には何も頼まずに、自分で起動します。
・--option bootunlock: areka が動いていても、自分で起動します。ゴーストか --install も書いたときは、動いている areka に頼んで終わり、頼めなければ自分で起動します。
・--option callghost: --install で最後に入ったゴーストを、起動した後に 2 体目として呼びます。--ghost などで起こすゴーストも決めたときは、使いません。
・--option deletesource: --install で入った .nar のファイルを消します。ごみ箱には入りません。
・--sstp-listen <番号>: AI のアプリから待ち受ける番号（MCP のポート）を決めます。none と書くと待ち受けません。
・--offline-dump <ゴーストのフォルダ>: ゴーストを起こさずに、シェルの絵を PNG のファイルに書き出して終わります。
・--mcp-bridge: Claude Desktop とつなぐ中継として動きます。Claude Desktop が使う物なので、打つ必要はありません。
・--help: この説明書を開いて終わります。

次の 7 つは --offline-dump と一緒に書いたときだけ効きます。

・--dump-shell <シェルのフォルダの名前か、シェルの名前>: 書き出すシェルを決めます。
・--dump-scope <キャラクターの番号>: どのキャラクターの着せ替えで書き出すかを決めます。
・--dump-surface-list <面の番号の並び>: 書き出す面（シェルの絵 1 枚）を番号で決めます。省くと、絵は書き出しません。
・--dump-output-dir <フォルダ>: 書き出す先のフォルダを決めます。
・--dump-output-prefix <文字列>: 書き出すファイルの名前の頭を決めます。
・--dump-error-log <ファイル>: 書き出しの間の誤りを書く CSV のファイルを決めます。
・--dump-bind <着せ替えの指定>: 書き出すときの着せ替えを決めます。

名前を付けずに areka.exe <ゴーストのフォルダ> <バルーンのフォルダ> と書いても起動できます。フォルダは全部の起動オプションより前に書きます。

areka が動いているときは、2 つ目の areka は起動せず、書いたことを動いている areka に頼んで終わります。SSP が動いていても、SSP には頼みません。

・--ghost か、名前を付けずに書いたゴーストのフォルダ: そのゴーストがもう出ていれば、手前に出ます。出ていなければ、メニューの「他のゴーストを呼ぶ」と同じように呼ばれ、今のゴーストも残ります。
・--install: 動いている areka が、キャラクターの上へ落としたときと同じように .nar を入れます。ゴーストも書いたときは、入れ終わってから呼びます。
・--option callghost: 最後に入ったゴーストを呼びます。もう出ているときと、ゴーストも書いたときは呼びません。
・--option deletesource: 入った .nar のファイルを消します。
・--random、バルーンのフォルダ、--sstp-listen、--option の nobootcheck と dontloadmodule は使われません。

同じ記憶を使う areka をわざと 2 つ動かすときは、--option bootunlock,standalone と書きます。2 つの areka が同じ記憶に書き、後に書いた方が残ります。

短い形や細かい決まりは、マニュアルの「起動オプション」と「絵の書き出し」にあります。
　https://ekicyou.github.io/areka/options.html
　https://ekicyou.github.io/areka/options-dump.html


■ 記憶の置き場

areka は前回使ったゴーストなどを次の 4 か所に覚えます。<ゴースト>・<シェル>・<バルーン> は、それぞれのフォルダの名前です。

zip を展開して使っているとき（areka.exe のあるフォルダの中）:

・areka の記憶: profile\areka\
・ゴーストの記憶: ghost\<ゴースト>\ghost\master\profile\areka\
・シェルの記憶: ghost\<ゴースト>\shell\<シェル>\profile\areka\
・バルーンの記憶: balloon\<バルーン>\profile\areka\

winget で入れたときと、areka.exe のあるフォルダに書けないとき（%LOCALAPPDATA%\areka\ の中）:

・4 つとも、%LOCALAPPDATA%\areka\ から後ろは上と同じ形です。たとえば areka の記憶は %LOCALAPPDATA%\areka\profile\areka\ です。
・同梱のゴーストは %LOCALAPPDATA%\areka\ghost\ へ写した物が使われます。記憶も写した物の中にあります。
・同梱のバルーンは、入れ直すか更新するまで写されません。それまでの記憶は、areka.exe のあるフォルダの balloon フォルダの中にあります。

Microsoft Store から入れたとき（%LOCALAPPDATA%\Packages\<areka のパッケージの名前>\LocalState\ の中）:

・4 つとも、LocalState\ から後ろは上と同じ形です。たとえば areka の記憶は LocalState\profile\areka\ です。LocalState フォルダの開き方は、上の「原因を調べるとき」にあります。
・同梱のゴーストは LocalState\ghost\ へ写した物が使われます。記憶も写した物の中にあります。
・同梱のバルーンは、入れ直すか更新するまで写されません。それまでは、areka の入っているフォルダの物がそのまま使われます。
・Claude Desktop とつなぐ中継の控え（areka の情報とツールの一覧を保存したファイル）は、LocalState\profile\areka\mcp-bridge\ です。
・zip を展開して使う areka や winget で入れた areka とは記憶を共有せず、引き継ぎません。%LOCALAPPDATA%\areka\ の記憶とゴーストは、読まれず、書き換えられません。
・アンインストールすると、LocalState フォルダの記憶と、入れたゴースト・バルーン・フリーシェル（どのゴーストでも使えるシェル）は一緒に消えます。Windows の「設定」で areka を「リセット」しても同じ物が消え、areka は初めて使うときの状態に戻ります。残したいときは、先に areka を「すべて終了」で終わらせて、LocalState フォルダを別の場所へ写します。

メニューの「置き場」で別のフォルダを足しているときは、そこにあるゴースト・シェル・バルーンの記憶は、そのフォルダの中にあります。どのゴーストでも使えるシェルの記憶は、使ったゴーストの記憶の中の shell フォルダにあります。

変え方:

・zip を展開して使っているときは、areka のフォルダごと、書ける場所へ動かします。areka.exe のあるフォルダの中の記憶とゴーストは、一緒に移ります。今の記憶が %LOCALAPPDATA%\areka\ にあるときは、その記憶と、後から入れたゴーストなどは移りません。動かす前に、メニューの「すべて終了」で areka を終わらせます。Claude Desktop とつないでいるときは、Claude Desktop も通知領域のアイコンから終わらせ、動かした後に、マニュアルの「Claude Desktop とつなぐ」のとおりに設定例を写し直します。
・環境変数 AREKA_USER_ROOT に、書けるフォルダを設定して起動すると、%LOCALAPPDATA%\areka\ の代わりにそのフォルダが使われます。zip を展開して使っているときも同じです。フォルダは D:\ のようなドライブの名前から書きます。たとえばコマンドプロンプトで次のように打ちます。D:\areka-data は使いたいフォルダに、C:\areka\areka.exe は areka.exe を置いた場所に書き換えます。winget で入れたときは、2 行目を areka だけにします。

　set AREKA_USER_ROOT=D:\areka-data
　C:\areka\areka.exe

　areka.exe の場所に空白が入っているときは、2 行目の全体を " で囲みます。
　この設定が効くのは、打った窓から起動したときだけです。いつも使うときは、Windows の環境変数に登録します。
　%LOCALAPPDATA%\areka\ や、前に AREKA_USER_ROOT に設定していたフォルダにある記憶と、そこに入れたゴーストなどは、自動では移りません。元の場所に残ります。
・Microsoft Store から入れたときも、AREKA_USER_ROOT を設定すると、LocalState の代わりにそのフォルダが使われます。Windows の環境変数に登録してください。D:\ のようなドライブの名前から書いていない値は、無いものとして扱われます。AREKA_PROFILE_DIR（areka の記憶の場所だけを変える環境変数）だけを設定しても、LocalState が使えないときは起動しません。2 つとも areka の入っているフォルダとその中は指せません。指すと、知らせが出て起動が止まります。
・ゴーストの記憶はゴーストのフォルダの中にあります。ゴーストの記憶を書けないときは、そのゴーストを置いたフォルダを書けるようにします。できないときは、areka を終わらせてから、ゴーストのフォルダを、書ける ghost フォルダの中へ移します。zip を展開して使っているときは areka.exe の隣の ghost フォルダ、winget で入れたときなどは %LOCALAPPDATA%\areka\ghost\、Microsoft Store から入れたときは LocalState フォルダの中の ghost フォルダです。AREKA_USER_ROOT を設定しているときは、そのフォルダの中の ghost フォルダです。

消すとき:

・areka を終わらせてから profile\areka フォルダを消すと、その記憶だけが、初めて使うときと同じ状態に戻ります。消した記憶は元に戻せません。areka の記憶を消すと、中にある記録のファイルも消えます。
・%LOCALAPPDATA%\areka\ か AREKA_USER_ROOT のフォルダを使っていて、areka.exe の隣にも profile\areka フォルダがあるときは、次の起動でその記憶が写されます。areka の記憶を初めの状態に戻すには、両方を消します。

詳しくは、マニュアルの「置き場と記憶」にあります。
　https://ekicyou.github.io/areka/usage-folders.html


■ 同梱しているバルーンについて

えも？？ に付いてくるバルーン emo2-kakukaku は えも？？ の同梱物で、下の「2 つ」には数えていません（条件は下の「■ 同梱物とライセンス」の中の ◆ バルーン「emo2-kakukaku」の欄にあります）。

areka には、インストールした直後から使えるバルーン（ゴーストのせりふを表示する枠）が 2 つ入っています。
バルーンを持たず、使うバルーンの指定も無いゴーストは、1 つ目の areka バルーンで話します。2 つ目の Balloon for Staysee Syncfield は、メニューの「バルーン」から選べます。前の版の areka で Balloon for Staysee Syncfield を使っていたゴーストは、そのまま Balloon for Staysee Syncfield で話します。

1. areka バルーン（areka の既定のバルーン）

・名前　areka バルーン
・フォルダ名　areka-balloon
・作者　ekicyou
・ライセンス　絵と設定ファイルは CC0 1.0 Universal（パブリックドメイン提供）
　https://creativecommons.org/publicdomain/zero/1.0/deed.ja
・見た目　白い地に灰色の縁のシンプルな吹き出し

areka のために作ったバルーンです。寸法と設定の数値は、作者が以前に作ったバルーン「ボトル（でふぉ改）」から引き継ぎましたが、絵は新しく描いたものです。説明はバルーンのフォルダの中の readme.txt にもあります。

2. Balloon for Staysee Syncfield

・名前　Balloon for Staysee Syncfield
・フォルダ名　StayseeBalloon
・作者　ぽな（ばぐとら研究所/整備班）
・ライセンス　CC0 1.0 Universal（パブリックドメイン提供）
　https://creativecommons.org/publicdomain/zero/1.0/deed.ja
・入手元　https://github.com/ponapalt/StayseeBalloon
・配布サイト　http://ms.shillest.net/balloon/StayseeBalloon/
・同梱した版　v1.00A（2020 年 6 月 27 日）
・取り込んだ時点　コミット fe1b02f30d5e263cf30df800c32b2b525a52e3ad（2021 年 11 月 6 日）／取り込み日 2026 年 9 月 18 日

配布条件は CC0（パブリックドメイン提供）です。CC0 は作者名を書くことを義務づけていませんが、敬意として上に記しました。原作の readme.txt と LICENSE はバルーンのフォルダの中にそのまま入れてあり、条件と連絡先はそちらでも読めます。ファイルの中身は 1 バイトも変えていません。


■ 同梱物とライセンス

この配布物には、areka 本体のほかに、ほかの作者の作品が入っています。
areka 本体の MIT ライセンスは本体だけのもので、同梱の作品には及びません。
同梱の作品は、それぞれの作者の条件に従ってください。

◆ areka 本体（areka.exe・areka-shiori-host.x86.exe・areka-shiori-host.x64.exe・areka-shiori-host.arm64.exe・areka-mcp-bridge.exe）
　作者: ekicyou
　条件: MIT ライセンス（LICENSE-MIT）。同梱のゴースト・シェル・バルーンには及びません。
　本体が使っているライブラリの著作権表示とライセンスは THIRD-PARTY-NOTICES.md にあります。メニューの「情報」の「バージョン情報」でも読めます。
　手の形のカーソル 2 つの絵（system:hand・system:grip に出す絵）は、Ideogram で作りました（fal 経由で生成・Powered by Ideogram）。本体の一部として MIT ライセンスで配ります。

◆ ゴースト「えも？？」（ghost\emo2）の辞書・スクリプト
　作者: えちょ（ekicyou）
　条件: ゴーストの中に利用条件の記載はありません。
　出どころ: ghost\emo2\readme.txt、配布サイト https://ekicyou.github.io/ghost_dev/emo2/

◆ SHIORI「pasta.dll」（ghost\emo2\ghost\master\pasta.dll・32 ビット）
　作者: ekicyou
　条件: MIT ライセンス
　出どころ: pasta の LICENSE（https://github.com/ekicyou/pasta）、ghost\emo2\ghost\master\THIRD_PARTY_LICENSES.txt（pasta.dll に組み込まれている部品の著作権表示とライセンス）
　窓際のぱすたさんの pasta.dll（ghost\pasta-in-windows\ghost\master\pasta.dll）も、作者と条件は同じです。部品の著作権表示とライセンスは、同じフォルダの THIRD_PARTY_LICENSES.txt にあります。

◆ シェル \0 側「コンフィズリー」（ghost\emo2\shell\master）
　作者: ゆゆぴか
　条件: MIT ではありません。シェル作者の条件に従います。
　　areka の最初のゴースト（えも？？）の絵として使うことはできますが、シェルを抜き出して利用することはできません。
　　作者の説明書で禁じられていること: フリーシェルとしての再配布、伺か関連物以外での使用、商用利用、立ち絵の左右反転。
　出どころ: ghost\emo2\shell\master\readme.txt（同じ内容が ghost\emo2\shell\master\confiserie.txt にもあります）、作者のサイト https://yusyuparo.net/

◆ シェル \1 側「City-Pop'n」（ghost\emo2\shell\master）
　作者: 大槻
　条件: MIT ではありません。シェル作者の条件に従います。
　　作者の説明書には「改変や転用、伺かゴースト以外での使用の一切は自由」「使用許可の請求も不要」とあります。
　　ただし、えも？？ のシェルは \0 側と \1 側が 1 つのシェルにまとまっているため、シェルごと抜き出して利用することはできません（\0 側の条件による）。
　出どころ: ghost\emo2\shell\master\CityPop.txt、作者のサイト http://th88.blog.shinobi.jp/

◆ ゴースト「窓際のぱすたさん」（ghost\pasta-in-windows・Microsoft Store の版には入っていません）の辞書・スクリプトと、中に入っている縦書きのバルーン（pasta_tategaki）
　作者: えちょ（ekicyou）
　条件: ゴーストの中に利用条件の記載はありません。
　出どころ: ghost\pasta-in-windows\readme.txt、配布サイト https://ekicyou.github.io/ghost_dev/pasta-in-windows/

◆ シェル「ぱすた」（ghost\pasta-in-windows\shell\master）
　作者: TH（イラストブログ「今日のタンブラー」）
　条件: MIT ではありません。窓際のぱすたさんのために描き下ろされた絵で、ゴーストの作者が改変を含む許諾を受けて使っています。ほかの用途に使うときの条件の記載はありません。
　出どころ: ghost\pasta-in-windows\readme.txt、作者のサイト https://th88.blog.shinobi.jp/

◆ バルーン「emo2-kakukaku」（balloon\emo2-kakukaku）
　作者: ekicyou
　画像素材: フキダシデザイン（https://fukidesign.com/）
　条件: 画像素材はフキダシデザインの利用規約に従います（著作権の表記は不要、アプリへの組み込みは 1 つにつき 20 素材まで無料、データの再配布は禁止）。
　　areka と えも？？ のバルーンとして使うことはできますが、画像を抜き出して利用することはできません。
　出どころ: ghost\emo2\readme.txt（「利用バルーン」の節）、フキダシデザインの利用規約 https://fukidesign.com/terms

◆ バルーン「areka バルーン」（balloon\areka-balloon）
　作者: ekicyou
　条件: 絵と設定ファイルは CC0 1.0（パブリックドメイン）。絵を描く道具のコードは areka 本体と同じ MIT ライセンス。
　出どころ: balloon\areka-balloon\readme.txt、https://github.com/ekicyou/areka

◆ バルーン「Balloon for Staysee Syncfield」（balloon\StayseeBalloon）
　作者: ぽな
　条件: CC0 1.0（パブリックドメイン）
　出どころ: balloon\StayseeBalloon\LICENSE、balloon\StayseeBalloon\readme.txt、https://github.com/ponapalt/StayseeBalloon


■ プライバシーポリシー

areka が利用者の情報をどう扱うかは、次のページにあります。zip・winget・Microsoft Store のどれで入れた areka にも当てはまります。
　https://ekicyou.github.io/areka/privacy.html
