# 影響の段

さくらスクリプトのタグと MCP の道具が、どこまで影響するかを 3 つの段に分ける。段は正典（ukadoc）に無い areka の裁量である。

areka が判定に使う表は `crates/areka-runtime/src/impact_table.rs` に在る。下の「タグの段の表」とこの表が、綴りか段で食い違うとテストが赤になる。タグを足すときは両方に行を足す。`set_property` で書けて次の起動まで残る名前を足すときは、下の道具の表の `set_property` の行と `doc/ssp-mcp/areka-tools.md` の ⑻ の名前の並びを直す（名前の並びはテストが見張らない）。

## 段の決まり

段は次の 3 つだけである。

| 段 | 影響の範囲 |
|---|---|
| 高 | ベースウェアの外（OS・他のアプリ・ネットワークの相手・ベースウェアが管理しないフォルダ）に影響する |
| 中 | ベースウェアの中で、演技を超えて残る影響を与える（入れる・消す・更新する・ベースウェアが管理するフォルダへ書く・次の起動まで残る設定や予定を変える） |
| 低 | アクターの演技の範疇（その場の振る舞い・ゴースト同士のやり取り・切替・読み直し・終了・areka 自身の窓を開くこと・値を読むこと） |

- タグの段は、正典の書くとおりに動いたときの影響の範囲で決める。areka での実装の有無・出どころ・引数の値の善し悪しでは変えない。
- 1 つのタグが 2 つ以上の段に当てはまるときは、高い方の段をとる。
- ネットワークを使う目的が、areka の中の素材を入れるか更新することだけであるタグは、中とする。
- 引数の綴りだけで影響の範囲が分かれるタグは、引数の形ごとに段を決める。
- MCP の道具の段も、上の 3 つの段で同じように決める。

## 段ごとの扱い

| 段 | 扱い |
|---|---|
| 低 | 出どころによらず実行する。記録を増やさない |
| 中・高 | 出どころによらず実行する。段を理由に断らない・待たせない・尋ねない。実行したことを、段と出どころを付けて記録する |

- 段の判定と記録は、文字の表示・待ち時間・タグの順を変えない。
- 正典の `SecurityLevel` による制限で止まるタグは、今までどおり警告を残して止める。止まったタグの影響の記録は残らない。
- MCP の `check_script` は、台本の中の中と高のタグを知らせる。
- 表に無い綴りは「段なし」とし、どの段にも読み替えない。

## タグの段の表

2026-12-23 の正典の「さくらスクリプトリスト」の全項目と、areka 独自の `\![text,reveal,…]`・`\![parallel…]`・`\![actor,…]` を載せる。areka が実装していないタグも載せる。引数の形の違いは 1 行にまとめる。

綴りの読み方:

- `…` は、後ろの引数を問わないことを示す。
- `出力先` は、その引数を書いた形を示す。`\![execute,createnar]` のように引数が無い行は、出力先を書かない形である。
- `\![…]` でないタグは、引数を省いて書く。
- `%…` は `%` で始まる変数の全部（`%*`・`%property[…]` を含む）を指す。

<!-- impact-tags:begin -->
| 段 | 綴り | 族 |
|---|---|---|
| 高 | `\j` | 外のアプリやファイルを開く |
| 高 | `\![open,file,…]` | 外のアプリやファイルを開く |
| 高 | `\![open,browser,…]` | 外のアプリやファイルを開く |
| 高 | `\![open,mailer,…]` | 外のアプリやファイルを開く |
| 高 | `\![open,editor,…]` | 外のアプリやファイルを開く |
| 高 | `\![open,explorer,…]` | 外のアプリやファイルを開く |
| 高 | `\![open,help,…]` | 外のアプリやファイルを開く |
| 高 | `\![execute,http-get,…]` | HTTP など |
| 高 | `\![execute,http-post,…]` | HTTP など |
| 高 | `\![execute,http-head,…]` | HTTP など |
| 高 | `\![execute,http-put,…]` | HTTP など |
| 高 | `\![execute,http-delete,…]` | HTTP など |
| 高 | `\![execute,http-patch,…]` | HTTP など |
| 高 | `\![execute,http-options,…]` | HTTP など |
| 高 | `\![execute,rss-get,…]` | HTTP など |
| 高 | `\![execute,rss-post,…]` | HTTP など |
| 高 | `\![execute,ical-get,…]` | HTTP など |
| 高 | `\![execute,ical-post,…]` | HTTP など |
| 高 | `\![execute,whois-get,…]` | HTTP など |
| 高 | `\![execute,rdap-get,…]` | HTTP など |
| 高 | `\![execute,ping,…]` | HTTP など |
| 高 | `\![execute,nslookup,…]` | HTTP など |
| 高 | `\![execute,websocket,…]` | WebSocket |
| 高 | `\![send,websocket,…]` | WebSocket |
| 高 | `\![send,websocket-binary,…]` | WebSocket |
| 高 | `\![close,websocket,…]` | WebSocket |
| 高 | `\![execute,headline,…]` | 外へ取りに行くイベント |
| 高 | `\![execute,calendarplugin,…]` | 外へ取りに行くイベント |
| 高 | `\![biff,…]` | 外へ取りに行くイベント |
| 高 | `\7` | 外へ取りに行くイベント |
| 高 | `\![executesntp,…]` | 外へ取りに行くイベント |
| 高 | `\![execute,network,…]` | 接続と時計 |
| 高 | `\6` | 接続と時計 |
| 高 | `\![execute,emptyrecyclebin,…]` | OS の状態 |
| 高 | `\![set,wallpaper,…]` | OS の状態 |
| 高 | `\![restore,wallpaper,…]` | OS の状態 |
| 高 | `\![create,shortcut,…]` | OS の状態 |
| 高 | `\![execute,filewatch,…]` | 外のファイル |
| 高 | `\![execute,createnar,出力先]` | 外のファイル |
| 高 | `\![execute,createupdatedata,出力先]` | 外のファイル |
| 高 | `\m` | 他のアプリの窓 |
| 中 | `\![execute,install,…]` | 入れる・消す |
| 中 | `\![execute,dropdefault,url,…]` | 入れる・消す |
| 中 | `\![vanishbymyself,…]` | 入れる・消す |
| 中 | `\![updatebymyself,…]` | 更新する |
| 中 | `\![update,…]` | 更新する |
| 中 | `\![updateother,…]` | 更新する |
| 中 | `\![execute,extractarchive,…]` | 管理するフォルダへ書く |
| 中 | `\![execute,compressarchive,…]` | 管理するフォルダへ書く |
| 中 | `\![execute,dumpsurface,…]` | 管理するフォルダへ書く |
| 中 | `\![execute,dumpballoon,…]` | 管理するフォルダへ書く |
| 中 | `\![execute,createnar]` | 管理するフォルダへ書く |
| 中 | `\![execute,createupdatedata]` | 管理するフォルダへ書く |
| 中 | `\![execute,schedule-add,…]` | 共有の予定表 |
| 中 | `\![execute,schedule-delete,…]` | 共有の予定表 |
| 中 | `\![set,shioridebugmode,…]` | 本体の設定と状態 |
| 中 | `\![timemachine,…]` | 本体の設定と状態 |
| 低 | `\0` | 話し手と絵 |
| 低 | `\1` | 話し手と絵 |
| 低 | `\h` | 話し手と絵 |
| 低 | `\u` | 話し手と絵 |
| 低 | `\p` | 話し手と絵 |
| 低 | `\s` | 話し手と絵 |
| 低 | `\i` | 話し手と絵 |
| 低 | `\![anim,…]` | 話し手と絵 |
| 低 | `\![bind,…]` | 話し手と絵 |
| 低 | `\![bind-noevent,…]` | 話し手と絵 |
| 低 | `\![actor,enter,…]` | 話し手と絵 |
| 低 | `\![actor,leave,…]` | 話し手と絵 |
| 低 | `\![effect,…]` | 話し手と絵 |
| 低 | `\![effect2,…]` | 話し手と絵 |
| 低 | `\![filter,…]` | 話し手と絵 |
| 低 | `\![lock,repaint,…]` | 話し手と絵 |
| 低 | `\![unlock,repaint,…]` | 話し手と絵 |
| 低 | `\4` | 窓の位置と見え方 |
| 低 | `\5` | 窓の位置と見え方 |
| 低 | `\![move,…]` | 窓の位置と見え方 |
| 低 | `\![moveasync,…]` | 窓の位置と見え方 |
| 低 | `\![set,position,…]` | 窓の位置と見え方 |
| 低 | `\![reset,position,…]` | 窓の位置と見え方 |
| 低 | `\![set,alignmentondesktop,…]` | 窓の位置と見え方 |
| 低 | `\![set,alignmenttodesktop,…]` | 窓の位置と見え方 |
| 低 | `\![set,scaling,…]` | 窓の位置と見え方 |
| 低 | `\![set,alpha,…]` | 窓の位置と見え方 |
| 低 | `\![set,zorder,…]` | 窓の位置と見え方 |
| 低 | `\![reset,zorder,…]` | 窓の位置と見え方 |
| 低 | `\![set,sticky-window,…]` | 窓の位置と見え方 |
| 低 | `\![reset,sticky-window,…]` | 窓の位置と見え方 |
| 低 | `\![execute,resetwindowpos,…]` | 窓の位置と見え方 |
| 低 | `\![set,windowstate,…]` | 窓の位置と見え方 |
| 低 | `\v` | 窓の位置と見え方 |
| 低 | `\b` | バルーン |
| 低 | `\_b` | バルーン |
| 低 | `\![set,balloonoffset,…]` | バルーン |
| 低 | `\![set,balloonalign,…]` | バルーン |
| 低 | `\![set,balloonmarker,…]` | バルーン |
| 低 | `\![set,balloonnum,…]` | バルーン |
| 低 | `\![set,balloontimeout,…]` | バルーン |
| 低 | `\![set,balloonwait,…]` | バルーン |
| 低 | `\![set,autoscroll,…]` | バルーン |
| 低 | `\![set,serikotalk,…]` | バルーン |
| 低 | `\![execute,resetballoonpos,…]` | バルーン |
| 低 | `\![lock,balloonmove,…]` | バルーン |
| 低 | `\![unlock,balloonmove,…]` | バルーン |
| 低 | `\![lock,balloonrepaint,…]` | バルーン |
| 低 | `\![unlock,balloonrepaint,…]` | バルーン |
| 低 | `\__v` | バルーン |
| 低 | `\_!` | バルーン |
| 低 | `\_?` | バルーン |
| 低 | `地の文` | 文字 |
| 低 | `\n` | 文字 |
| 低 | `\_n` | 文字 |
| 低 | `\c` | 文字 |
| 低 | `\C` | 文字 |
| 低 | `\_l` | 文字 |
| 低 | `\f` | 文字 |
| 低 | `\_u` | 文字 |
| 低 | `\_m` | 文字 |
| 低 | `\&` | 文字 |
| 低 | `\![*,…]` | 文字 |
| 低 | `\![text,reveal,…]` | 文字 |
| 低 | `\w` | 時間と進み方 |
| 低 | `\_w` | 時間と進み方 |
| 低 | `\__w` | 時間と進み方 |
| 低 | `\x` | 時間と進み方 |
| 低 | `\t` | 時間と進み方 |
| 低 | `\_q` | 時間と進み方 |
| 低 | `\_s` | 時間と進み方 |
| 低 | `\![quicksection,…]` | 時間と進み方 |
| 低 | `\![wait,syncobject,…]` | 時間と進み方 |
| 低 | `\![set,syncobject,…]` | 時間と進み方 |
| 低 | `\![reset,syncobject,…]` | 時間と進み方 |
| 低 | `\![parallel,…]` | 時間と進み方 |
| 低 | `\e` | 時間と進み方 |
| 低 | `\a` | 時間と進み方 |
| 低 | `\z` | 時間と進み方 |
| 低 | `\q` | 選択肢 |
| 低 | `\__q` | 選択肢 |
| 低 | `\*` | 選択肢 |
| 低 | `\![set,choicetimeout,…]` | 選択肢 |
| 低 | `\_a` | 選択肢 |
| 低 | `\-` | 終了と切替 |
| 低 | `\+` | 終了と切替 |
| 低 | `\_+` | 終了と切替 |
| 低 | `\![change,ghost,…]` | 終了と切替 |
| 低 | `\![change,shell,…]` | 終了と切替 |
| 低 | `\![change,balloon,…]` | 終了と切替 |
| 低 | `\![change,calendarskin,…]` | 終了と切替 |
| 低 | `\![call,ghost,…]` | 終了と切替 |
| 低 | `\![reload,ghost,…]` | 読み直し |
| 低 | `\![reload,shiori,…]` | 読み直し |
| 低 | `\![reload,shell,…]` | 読み直し |
| 低 | `\![reload,balloon,…]` | 読み直し |
| 低 | `\![reload,descript,…]` | 読み直し |
| 低 | `\![reload,makoto,…]` | 読み直し |
| 低 | `\![reload,aigraph,…]` | 読み直し |
| 低 | `\![reloadsurface,…]` | 読み直し |
| 低 | `\![load,shiori,…]` | 読み直し |
| 低 | `\![load,makoto,…]` | 読み直し |
| 低 | `\![unload,shiori,…]` | 読み直し |
| 低 | `\![unload,makoto,…]` | 読み直し |
| 低 | `\![raise,…]` | イベント |
| 低 | `\![notify,…]` | イベント |
| 低 | `\![embed,…]` | イベント |
| 低 | `\![embedrestart,…]` | イベント |
| 低 | `\![raiseother,…]` | イベント |
| 低 | `\![notifyother,…]` | イベント |
| 低 | `\![raiseplugin,…]` | イベント |
| 低 | `\![notifyplugin,…]` | イベント |
| 低 | `\![timerraise,…]` | イベント |
| 低 | `\![timernotify,…]` | イベント |
| 低 | `\![timerraiseother,…]` | イベント |
| 低 | `\![timernotifyother,…]` | イベント |
| 低 | `\![timerraiseplugin,…]` | イベント |
| 低 | `\![timernotifyplugin,…]` | イベント |
| 低 | `\![set,otherghosttalk,…]` | イベント |
| 低 | `\![set,othersurfacechange,…]` | イベント |
| 低 | `\8` | 音 |
| 低 | `\_v` | 音 |
| 低 | `\_V` | 音 |
| 低 | `\![sound,play,…]` | 音 |
| 低 | `\![sound,load,…]` | 音 |
| 低 | `\![sound,cdplay,…]` | 音 |
| 低 | `\![sound,loop,…]` | 音 |
| 低 | `\![sound,wait,…]` | 音 |
| 低 | `\![sound,pause,…]` | 音 |
| 低 | `\![sound,resume,…]` | 音 |
| 低 | `\![sound,stop,…]` | 音 |
| 低 | `\![sound,option,…]` | 音 |
| 低 | `\__t` | 入力欄と選ぶ窓 |
| 低 | `\__c` | 入力欄と選ぶ窓 |
| 低 | `\![open,teachbox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,communicatebox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,inputbox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,textareabox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,dialog,…]` | 入力欄と選ぶ窓 |
| 低 | `\![close,teachbox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![close,communicatebox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![close,inputbox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![close,textareabox,…]` | 入力欄と選ぶ窓 |
| 低 | `\![close,dialog,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,passwordinput,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,dateinput,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,sliderinput,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,timeinput,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,ipinput,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,addressbar,…]` | 入力欄と選ぶ窓 |
| 低 | `\![open,readme,…]` | areka 自身の窓 |
| 低 | `\![open,configurationdialog,…]` | areka 自身の窓 |
| 低 | `\![open,terms,…]` | areka 自身の窓 |
| 低 | `\![open,calendar,…]` | areka 自身の窓 |
| 低 | `\![open,messenger,…]` | areka 自身の窓 |
| 低 | `\![open,ghostexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,shellexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,balloonexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,headlinesensorexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,pluginexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,calendarskinexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,calendarpluginexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,dressupexplorer,…]` | areka 自身の窓 |
| 低 | `\![open,rateofusegraph,…]` | areka 自身の窓 |
| 低 | `\![open,rateofusegraphballoon,…]` | areka 自身の窓 |
| 低 | `\![open,rateofusegraphtotal,…]` | areka 自身の窓 |
| 低 | `\![open,surfacetest,…]` | areka 自身の窓 |
| 低 | `\![open,aigraph,…]` | areka 自身の窓 |
| 低 | `\![open,developer,…]` | areka 自身の窓 |
| 低 | `\![open,shiorirequest,…]` | areka 自身の窓 |
| 低 | `\![open,errorlog,…]` | areka 自身の窓 |
| 低 | `\![open,pictureviewer,…]` | areka 自身の窓 |
| 低 | `\![open,archiveviewer,…]` | areka 自身の窓 |
| 低 | `\![open,backlogviewer,…]` | areka 自身の窓 |
| 低 | `\![execute,dropdefault,file,…]` | areka 自身の窓 |
| 低 | `\![set,tasktrayicon,…]` | タスクトレイ |
| 低 | `\![set,trayballoon,…]` | タスクトレイ |
| 低 | `\![enter,nouserbreakmode,…]` | モードと入力 |
| 低 | `\![leave,nouserbreakmode,…]` | モードと入力 |
| 低 | `\![enter,onlinemode,…]` | モードと入力 |
| 低 | `\![enter,passivemode,…]` | モードと入力 |
| 低 | `\![enter,inductionmode,…]` | モードと入力 |
| 低 | `\![enter,selectmode,…]` | モードと入力 |
| 低 | `\![enter,collisionmode,…]` | モードと入力 |
| 低 | `\![leave,onlinemode,…]` | モードと入力 |
| 低 | `\![leave,passivemode,…]` | モードと入力 |
| 低 | `\![leave,inductionmode,…]` | モードと入力 |
| 低 | `\![leave,selectmode,…]` | モードと入力 |
| 低 | `\![leave,collisionmode,…]` | モードと入力 |
| 低 | `\![gamepad,keyassign,…]` | モードと入力 |
| 低 | `\![gamepad,keyunassign,…]` | モードと入力 |
| 低 | `\![gamepad,keyclear,…]` | モードと入力 |
| 低 | `%…` | 値を読む・覚えない値を書く |
| 低 | `\![get,property,…]` | 値を読む・覚えない値を書く |
| 低 | `\![set,property,…]` | 値を読む・覚えない値を書く |
| 低 | `\![execute,schedule-get,…]` | 値を読む・覚えない値を書く |
| 低 | `\![save,wallpaper,…]` | 値を読む・覚えない値を書く |
| 低 | `\![cancel,http,…]` | 始めたことをやめる |
| 低 | `\![cancel,websocket,…]` | 始めたことをやめる |
| 低 | `\![cancel,ical,…]` | 始めたことをやめる |
| 低 | `\![cancel,whois-get,…]` | 始めたことをやめる |
| 低 | `\![cancel,rdap-get,…]` | 始めたことをやめる |
| 低 | `\![cancel,filewatch,…]` | 始めたことをやめる |
<!-- impact-tags:end -->

## 境目のタグの理由

段の決まりだけでは迷うタグと、その答え。

| タグ | 段 | 理由 |
|---|---|---|
| `\-`（終了） | 低 | 終わりの挨拶に必ず付く演技の終わりで、もう一度起動すれば戻る。終了の節目は `get_log` の `status` に残る |
| `\![reload,…]`・`\![load,…]`・`\![unload,…]` | 低 | 同じ素材を読み直すだけで、ファイルも設定も変わらない |
| `extractarchive`・`compressarchive`・`dumpsurface`・`dumpballoon` | 中 | 正典が、書く先を「SSP管理下のフォルダ」の中に制限している。areka が実装するときにこの制限を守らないなら、高に直す |
| `createnar`・`createupdatedata` | 出力先を書けば高・書かなければ中 | 正典の 2.8.98 から出力先に絶対パスを書け、同じ名前のファイルを確認せずに上書きする |
| `\![execute,install,url]`・更新の 3 つ | 中 | ネットワークを使うが、目的は areka の中の素材を替えることである |
| `\![set,property]` | 低 | 台本から書ける名前のうち、値が次の起動まで残るものは 0 個である（2026-12-23 に鍵の表で確かめた）。増えるとテストが赤になるので、そのとき段を決め直す |
| `\![execute,filewatch]` | 高 | 読むだけだが、ベースウェアの外のファイルを見続ける |
| `\![set,tasktrayicon]`・`\![set,trayballoon]` | 低 | 出る場所は OS の通知領域だが、areka 自身のアイコンと通知で、ゴーストが喋る場所の 1 つと見る |
| `\![raiseplugin]` などプラグインへのイベント | 低 | ゴースト同士のやり取りと同じである。プラグインが行うことは、プラグインを入れた利用者の選択と見る |
| `\![execute,dropdefault,url]` | 中 | 行うことが `\![execute,install,url]` と同じである |
| `\![close,websocket]` は高・`\![cancel,…]` は低 | 左のとおり | `close` は相手へ切断の知らせを送る。`cancel` は自分の処理をやめるだけである |
| `\_b` の URL の形 | 低 | 正典は画像の URL を許すが、areka は URL の画像を扱わない。扱うようにするときは、その形だけ高にする |
| `\![set,shioridebugmode]`・`\![timemachine,…]` | 中 | 1 体のゴーストでなく、本体の状態を変える |

## MCP の道具の段の表

<!-- impact-tools:begin -->
| 段 | 道具 | 場合 | 理由 |
|---|---|---|---|
| 中 | `set_property` | 残る名前 | 次の起動まで残る設定を変える。2026-12-26 の時点の残る名前は、表示倍率の 2 つ・`areka.window.raiseontalk`・`areka.log.keepdays`・エイリアスの 3 つの 7 つ |
| 低 | `set_property` | 残らない名前 | メモリーの値だけを書く |
| 低 | `reload` | すべて | `\![reload,…]` と同じで、同じ素材を読み直すだけ |
| 台本による | `sakurascript` | すべて | 段は台本の中のタグで決まる |
| 台本による | `raise_event` | すべて | 段は台本の中のタグで決まる |
| 台本による | `query_shiori` | すべて | 段は台本の中のタグで決まる |
| 低 | `get_active_ghost_list` | すべて | 読むだけ |
| 低 | `get_status` | すべて | 読むだけ |
| 低 | `get_property` | すべて | 読むだけ |
| 低 | `get_expression_table` | すべて | 読むだけ |
| 低 | `get_log` | すべて | 読むだけ |
| 低 | `dump_surface` | すべて | 絵を答えで返し、ファイルを書かない |
| 低 | `dump_balloon` | すべて | 絵を答えで返し、ファイルを書かない |
| 低 | `check_script` | すべて | 読むだけ |
| 低 | `wait_user_response` | すべて | 読むだけ |
<!-- impact-tools:end -->

## 影響の記録の読み方

中と高のタグを areka が実行すると、影響の記録が `info` で 1 件残る。MCP の `get_log` では種別 `status` で読む。

残るのは、タグがそれを行う機能へ渡ったときである。低のタグ、areka がまだ実装していないタグ、引数が受け付けられずに何も行われなかったタグ、読み取り専用の起動で断ったタグには残らない。渡した後で処理が失敗しても、記録は取り消さない。

### 記録の種類と欄

記録は 3 種類ある。本文はメッセージの後に、次の表の順で欄が ` 名前=値` の形に並ぶ。値の写し方は [log-convention.md](ssp-mcp/log-convention.md) の 4 章による。

| 記録 | 欄（この順） |
|---|---|
| 中のタグ（インストール・更新） | `event`（`script_impact`）・`impact`・`by`・`security_level`・`ghost`・`tag` |
| 次の起動まで残る値を `set_property` が書いた | `event`（`tool_impact`）・`impact`（`medium`）・`by`（`mcp:set_property`）・`ghost`・`layer`・`property_name`・`value` |
| 開く系のタグ（今の「開いた」記録に 3 つの欄が足される） | `event`（`open_external`）・`impact`・`by`・`security_level`・`kind`・`destination`・`ghost`・`tag`・`verb` |

| 欄 | 中身 |
|---|---|
| `impact` | 段。`medium`（中）か `high`（高） |
| `by` | 出どころ（下の表） |
| `security_level` | 実効のセキュリティレベル。`local` か `external`。台本を通らない道具の記録には無い |
| `ghost` | タグを実行したゴーストの名前。`set_property` の記録では宛先のゴースト |
| `tag` | タグの名前と引数。`script_impact` の記録では、読んだ引数を `,` でつなぎ直した綴りになる |
| `layer`・`property_name`・`value` | `set_property` の呼び手が渡したままの値 |

- 綴りと値は伏せない。本文が 4,096 文字を超えると、超えた分は切られる。
- `tag` には台本の字がそのまま入る。中に `by=…` のような字が在っても、本物の欄は `tag` より前に出る。
- 開く系で、行き先を決められないなど OS へ渡す前に失敗したときは、「開いた」記録が残らず、失敗の記録（種別 `error`）に `impact`・`by`・`security_level` が付く。OS が断ったときは、「開いた」記録が残ったまま、失敗の記録が 3 つの欄なしで足される。

### 出どころの呼び名

| `by` | 出どころ |
|---|---|
| `ghost` | ゴースト自身の台本（SHIORI が自分から送った台本を含む） |
| `mcp:sakurascript` | MCP の `sakurascript` で送られた台本 |
| `mcp:raise_event` | MCP の `raise_event` への応答の台本 |
| `mcp:query_shiori` | MCP の `query_shiori` への応答の台本 |
| `mcp:set_property` | MCP の `set_property`（台本を通らない） |
| `other_ghost:名` | 別のゴースト「名」が起こしたイベントへの応答 |
| `event_reply` | 台本が起こしたイベントへの応答（`\![raise,…]`・`\![get,property,…]` の返しなど） |

- 利用者が選択肢の `script:` を選んだときは、選択肢を出した元の台本の出どころになる。
- 例えば次の 3 つは、台本やタグがきっかけでも `ghost` になる。areka が SHIORI へ自分から送るイベントと同じ扱いだからである。
  - `\![move,…,--event=…]` の終わりの知らせへの応答
  - `\![raiseother]` の失敗の知らせへの応答（`\![notifyother]` の失敗の知らせも同じ）
  - 選択肢を選んだときのイベントへの応答

### `get_log` での例

```
#57 2026/12/23 12:00 [STAT] STAT : [impact] handed the command to its feature event="script_impact" impact="medium" by="mcp:sakurascript" security_level="local" ghost="えも" tag=\![execute,install,url,https://example.com/a.nar]
#58 2026/12/23 12:01 [STAT] STAT : [impact] wrote a value that is kept until the next start event="tool_impact" impact="medium" by="mcp:set_property" ghost="えも" layer="ghost" property_name="areka.scaling.shell" value="150"
#59 2026/12/23 12:02 [STAT] STAT : [readme] handing the destination to the OS event="open_external" impact="high" by="ghost" security_level="local" kind="url" destination=https://example.com/ ghost=えも tag=\![open,browser,https://example.com/] verb="open"
```
