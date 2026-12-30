# Requirements Document

> 本文の実物の確認は **2026-12-23・本ブランチ**（`23fc674`）のもの。コードは「何の定義か」（関数名・型名＋ファイルパス）で指し、行番号では指さない。
> 正典はライブの ukadoc（`https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html`）を、2026-12-23 に ukadoc の MCP で引いた。`system.*` の 35 項目を全部読んだ。SSP のヘルプに `system.` の語は無く、関わる記述は起動オプションの頁の時刻のずらし（`--time-shift`）だけだった。
> 要件ディスカッション（2026-12-23）で、開発者が議題 1 を「全部持つ」、議題 2 を「分けない」と決め、残りを推奨案で承認した。決めは末尾の「決めの記録」に在る。増えた項目の細部（前提 17〜25）は、同じ日の設計の話し合いで承認された。
> SSP の実測は、この環境（Linux）ではできない。Windows の組み立てとテストも動かしていない。

## Project Description (Input)

- **誰が困っているか**: ゴーストの台本の作者。台本はプロパティ `system.*` で時刻・モニター・カーソルの位置・OS・メモリ・CPU・電源・ディスク・テーマなどを聞き、環境に合わせた台詞を出す。「窓際のぱすたさん」などが使う pasta も、時計のずれを測るために `system.year`〜`system.second` を聞く。
- **今どうなっているか**: areka のプロパティの値の置き場（sylphya）は `system` の名前を知っているが、値を 1 つも持たない。台本には空の文字列が返り、MCP の `get_property` は `NG:Cannot find such property name.` と答える。
- **何を変えるか**: `system.*` を実際の OS の値で読めるようにする。値を取れない名前は値なしのままにする（捏造しない）。OS から値を取る所には偽の値を差せるようにし、決定論のテストで固定する。詳細は `brief.md`（最後の節「2026-12-23 棚卸60の再測定」が最新）。

## Introduction

### 正典の 35 項目（2026-12-23）

「台帳」は網羅台帳 `doc/ukadoc-coverage/ledger/property.toml` に行が在るか。「扱い」は本 spec の下書き。

| 名前 | 正典の意味（要約） | 入った版 | 台帳 | 扱い |
|---|---|---|---|---|
| `system.year`・`.month`・`.day`・`.hour`・`.minute`・`.second` | 「現在年。」「現在月。」…（それだけ） | — | 在 | 値を返す |
| `system.millisecond`・`system.dayofweek` | 「現在ミリ秒。」「現在曜日。」（それだけ） | — | 在 | 値を返す |
| `system.cursor.pos` | マウスカーソルの位置。「カンマ区切りで X,Y。単位ピクセル。」 | 2.5.43 | 在 | 値を返す |
| `system.os.(キー)` | OS の情報。16 のキー（下の表） | 2.6.26／27 | 在 | 値を返す |
| `system.cpu.(キー)` | CPU の情報。15 のキーと拡張命令名（下の表） | 2.6.26 | 在 | 値を返す |
| `system.memory.(キー)` | 物理メモリの情報。4 つのキー（下の表） | 2.6.26 | 在 | 値を返す |
| `system.power.(キー)` | 電源とバッテリーの状態。4 つのキー（下の表） | 2.8.17 | 在 | 値を返す |
| `system.disk.count` | OS が認識している論理ドライブの数 | 2.8.17 | 在 | 値を返す |
| `system.disk.index(ID).(キー)` | ID 番目（0 始まり）のドライブ。4 つのキー（下の表） | 2.8.17 | 在 | 値を返す |
| `system.monitor.count` | 接続されているモニターの数 | 2.8.16 | 在 | 値を返す |
| `system.monitor.index(ID).rect`・`.work` | 矩形・作業領域（左,上,右,下） | 2.8.16 | 在 | 値を返す |
| `system.monitor.index(ID).primary` | プライマリなら 1、それ以外は 0 | 2.8.16 | 在 | 値を返す |
| `system.monitor.index(ID).bpp`・`.dpi` | 色深度（bits per pixel）・DPI | 2.8.16 | 在 | 値を返す |
| `system.theme.os.mode` | 「OSのテーマモード。」`dark`／`light` | 2.8.17 | 在 | 値を返す |
| `system.theme.app.mode` | 「SSPのアプリUIのテーマモード。」`dark`／`light` | 2.8.17 | 在 | 値を返す |
| `system.dnd.mode` | 「システムのDo Not Disturb（邪魔しない）モードの状態。」`quiet`（有効）／`normal`（無効） | 2.8.17 | 在 | 公開の API で読めれば値を返す（Windows で確かめる） |
| `system.network.(キー)` | ネットワーク接続の状態。10 のキー（下の表） | 2.8.17 | 在 | 値を返す |
| `system.platform` | 「ベースウェアの実行形態を表す識別子。SSPでは常にssp.exe。」 | 記載なし | 無 | 値を返す |
| `system.monitor.power` | モニタの電源。`on`（減光中を含む）／`off`。起動の後に検知した変化を映し、「起動した時点では常にon」 | 記載なし | 無 | 値を返す |
| `system.session.state` | `active`／`locked`／`disconnected`。起動の後に検知した変化を映す | 記載なし | 無 | 値を返す |
| `system.screensaver.state` | `running`／`stopped`。起動の後に検知した変化を映す | 記載なし | 無 | 値を返す |
| `system.tablet.mode` | `tablet`／`normal`。切り替わりで `OnTabletMode` が起きる | 2.9.51 | 無 | 値を返す |
| `system.holiday.(キー)` | 今日の祝日。`name`・`country`。SSP の言語フォルダの祝日表から取る | 2.9.51 | 無 | 値を返す |
| `system.wallpaper.(キー)` | ゴーストから見た壁紙。`path`・`fit`・`color` | 2.9.51 | 無 | 値を返す |
| `system.monitor.index(ID).wallpaper.(キー)` | そのモニターの OS 側の壁紙。`path`・`fit` | 2.9.51 | 無 | 値を返す |
| `system.recyclebin.(キー)` | ごみ箱。`count`（ファイルの数）・`size`（バイト）。変化の通知で控えた値を返す | 記載なし | 無 | 値を返す |
| `system.network.adapter.(キー)` | アダプタと接続プロファイルの一覧。`count`・`index(ID).(キー)`・`(名前).(キー)`、キーは `name`・`type`・`status`・`ipaddress`・`downlink`・`uplink`・`controllable`・`default` | 2.9.53 | 無 | 値を返す |

台帳に在る行は 25、無い行は 10（`platform` から下）。brief の 12-23 の節が挙げた「増えた項目」は祝日・壁紙 2 つ・モニタの電源の 4 つで、残りの 6 つ（`platform`・`session.state`・`screensaver.state`・`tablet.mode`・`recyclebin`・`network.adapter`）は今回の引き直しで見つけた。

### 正典のキー

| 枝 | キーと正典の意味（要約） |
|---|---|
| `system.os.` | `type`＝`Windows` など（「値はTitleCase」）／`arch`＝`x86`・`x64`・`arm`・`arm64` など、確定できなければ `unknown`／`name`＝例「Windows 11 22H2」／`version`＝カーネルの版、例「10.0」（Windows 10 も 11 も 10.0）／`build`＝例「22621」／`parenttype`＝互換レイヤーの種類（「今のところ Wine か ReactOS」）、無ければ空／`parentname`＝互換レイヤーのホスト側の OS の名前、無ければ空／`locale`＝UI のロケール名、例「ja-JP」／`locale.language`＝例「ja」／`locale.country`＝例「JP」／`timezone.offset`＝UTC からのずれ（分）、日本標準時は `-540`／`dst`＝夏時間なら 1、それ以外は 0／`uptime`＝OS の起動からの秒数／`unixtime`＝UNIX 時間（秒）／`timeshift`＝SSP の「現在時刻の仮想的変更」のずれ（秒）、「ずらしていなければ0」（2.9.39 から）／`idletime`＝最後のキーボード・マウスの操作からの秒数 |
| `system.cpu.` | `load`＝負荷率（％・整数・「適宜分単位程度で移動平均を計算して均されているもの」）／`usage`＝「均さない直近の測定値」（％・整数）／`num`＝`cores` と同じ値／`cores`＝物理コア数／`logicalprocessors`＝論理プロセッサ数／`vendor`＝例「GenuineIntel」／`name`＝例「11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz」／`clock`＝基本クロック（MHz）／`clockboost`＝最大クロック（MHz）、取れなければ `clock` と同じ値／`cache`＝L1 データ・L1 命令・L2・L3 の容量（KB）を半角空白で区切る、取れない階層は 0、例「192 128 5120 8192」（L1・L2 は合計と 1 コアあたりのどちらもあり得る）／`family`・`model`・`stepping`＝x86/x64 の CPUID の値、それ以外では取れない場合がある／`vmbrand`＝仮想マシンのハイパーバイザのベンダー名、「仮想マシンでない場合は取得に失敗する」／`features`＝拡張命令の一覧（半角空白区切り）、例「MMX SSE SSE2 SSE3」／（拡張命令名）＝`features` に載る名前（大小を問わない）を使えるなら 1、使えないなら 0、「SSPが知らない名前は取得に失敗する」 |
| `system.memory.` | `load`＝使用率（％・整数・分単位程度の移動平均）／`os`＝「OSが報告する直近の値で、均さない」（％・整数）／`phyt`＝全物理メモリ（MB）／`phya`＝空き物理メモリ（MB） |
| `system.power.` | `source`＝`battery`・`ac`・`ups`、取得不能時は `unknown`／`battery.percent`＝残量（％・整数）、取得不能・不明は -1／`battery.lifetime`＝残り時間（秒）、取得不能・不明は -1／`battery.flag`＝`high`・`low`・`critical`・`charging`・`no_battery`・`power_saving` のうち当たるものをカンマ区切り、取得不能時は空 |
| `system.disk.index(ID).` | `mountpoint`＝末尾の `\` を除いたドライブレター、例「C:」／`type`＝`fixed`・`removable`・`network`・`optical`・`ram`・`unknown`／`total`・`free`＝総容量・空き容量（MB）、取れない場合（メディア未挿入など）は -1 |
| `system.network.` | `status`＝`online`／`offline`／`ipaddress`＝ローカル IP アドレス／`type`＝`bluetooth`・`cellular`・`ethernet`・`none`・`wifi`・`wimax`・`other`・`unknown`／`cost`＝`unknown`・`unrestricted`・`fixed`・`variable`／`downlink`＝下りの最大リンク速度（Mbps）／`downlink.estimate`＝下りの推定リンク速度（Mbps）／`rx`・`tx`＝起動してからの受信量・送信量の累計（バイト）／`rx.rate`・`tx.rate`＝直近 5 秒の平均の速度（バイト/秒）。後の 4 つは 2.9.51 から（「より前のSSPでは、これらのキーを読むと空文字列になる」） |
| `system.holiday.` | `name`＝今日の祝日名（振替休日は「振替休日」など）、祝日でない日や名前の載っていない祝日表なら空／`country`＝読み込んだ祝日表の国コード（ISO 3166）、国別でない既定の表なら空 |
| `system.wallpaper.` | `path`＝壁紙のフルパス、単色の背景や取れなかった場合は空（OS のキャッシュのパスになることがある）／`fit`＝`center`・`tile`・`stretch`・`fit`・`fill`・`span`／`color`＝背景色 `R,G,B`。ウインドウモードの決まりは、areka にその機能が無いので当たらない |
| `system.monitor.index(ID).wallpaper.` | `path`・`fit`（上と同じ・「現状はすべてのモニターで同じ値」）。ID のモニターが無ければ「取得に失敗する」 |
| `system.recyclebin.` | `count`＝ファイルの数／`size`＝バイト。「読むたびにゴミ箱を調べ直すのではなく、SSPが控えている最新の値を返す」 |
| `system.network.adapter.` | `count`／`index(ID).(キー)`＝並びは接続プロファイルが先、後にアダプタ／`(名前).(キー)`＝大小を区別しない・同じ名前なら先頭・名前に括弧を含んでよい。キー: `name`／`type`＝`ethernet`・`wifi`・`vpn`・`ppp`・`cellular`・`bluetooth`・`other`／`status`＝`connected`・`connecting`・`disconnected`・`disconnecting`・`unknown`（Windows では `disconnecting` にならない）／`ipaddress`＝バイト値 1 区切り、接続していなければ空／`downlink`・`uplink`＝Mbps、不明は -1／`controllable`＝`\![execute,network,connect]`・`disconnect` で操作できるなら 1／`default`＝外へ出る既定の経路を持つなら 1。ループバックと OS 内部の仮想アダプタは載せない。無い名前・ID・綴り違いは取得に失敗する。値は「直近約1秒以内に調べたもの」 |

### 正典が黙っている点

- 時計: 前ゼロの有無・12 時間か 24 時間か・`dayofweek` の綴り（数か語か・どの曜日が始まりか）・時間帯。
- モニター: 番号の並び順・座標の原点。`dpi`・`bpp` の値の例も無い。
- `load` の窓の正確な長さ・測り始めの値・測る間隔。
- `system.disk.index` の並び順・MB の割り方（1,000,000 か 1,048,576 か）・端数の扱い。
- `system.network.ipaddress` にアドレスが 2 つ以上あるときの並べ方・`offline` のときの値。隣のイベント `OnNetworkStatusChange` の Reference1 は「バイト値1区切りリスト」で、「現在の値はsystem.network.(キー)でも読める」と書く。
- 電源: バッテリーの無い PC の `source` と `battery.flag`。前書きは「バッテリーが存在しない場合を含む」環境で「取得不能時」の値にすると書くのに、`battery.flag` には `no_battery` が在り、2 つが食い違う。
- 拡張命令名の綴り（例に在るのは `MMX`・`SSE`・`SSE2`・`SSE3`・`AVX2` だけ）。
- 書き込み: 35 項目のどれにも SET の定めは無い。

### 今ある土台

- **聞かれた時に答える口**: `SylphyaReader::register_pull`（`crates/areka-sylphya/src/pull.rs`）。読み手の約束は「窓を持つスレッドやほかのスレッドの返事を待たず、遅れもしない読み取りだけを行う」。値を返さなければ値なしになる。
- **読む道**: MCP の `get_property`・台本の `\![get,property,…]` と `%property[…]`・SHIORI からの読み。値なしは、MCP では `NG:Cannot find such property name.`、台本では空の文字列になる。空の文字列の値は、MCP では値として返る。
- **モニターの読み**: 窓が居るモニターの矩形・作業領域・主の画面か・色の深さを `crates/areka-session/src/ghost_session_scope_monitor.rs` が読んでいる（完了 spec `scope-currentmonitor-property`）。brief の初めの節の「`bpp` だけ源が無い」は古い。
- **テーマ**: 入力の窓などを出す `areka-reactor` は、Windows の「アプリのモード」の設定に合わせて明暗を変える（`crates/areka-reactor/src/reactor_thread/host.rs`）。正典の `OnDarkTheme` は「アプリ設定」と「システム設定」を分けて知らせる。
- **時刻のずらし**: areka に SSP の「現在時刻の仮想的変更」（`\![timemachine,…]`・`--time-shift`）は無い。

## Boundary Context

- **In scope**:
  - 正典の `system.*` の 35 項目すべての値を、今あるプロパティの読む道で返すこと。
  - 均した値（`system.cpu.load`・`system.memory.load`）と通信量のために、間隔を置いて測ること。OS の変化の知らせ（モニターの電源・セッション・壁紙・ごみ箱・ネットワーク）を受けて、控えた値を直すこと。
  - 値を取れない場面の答え（正典が決めた値か、値なしか）。
  - 日本の祝日の計算。
  - 決定論のテスト・実機の短い確かめ・網羅台帳の行・`doc/compat-architecture.md` §8 の行（台帳と §8 に書くのは実装の段）。
- **Out of scope**:
  - 日本のほかの国の祝日表・利用者が祝日表を足す仕組み・ウインドウモードの壁紙。
  - OS の状態のイベント（`OnBatteryNotify`・`OnDisplayPowerStatus`・`OnSessionLock`・`OnTabletMode`・`OnRecycleBinStatusUpdate`・`OnDesktopWallpaperChange`・`OnNotifyHolidayInfo`・`OnNetworkStatusChange`・`OnNetworkAdapterChange`・`OnDarkTheme`・`OnCPULoadHigh` など）と、接続・ごみ箱・壁紙を操作する命令。
  - `currentghost.*`（`currentghost-property-others`・完了 spec）・一覧の枝（`property-catalog-lists`）・プロパティを読む道と名前の解き方。
  - 時刻のずらし（タイムマシン）・さくらスクリプトの `%month`〜`%second`。
  - DPI の追従とモニターの列挙の仕組み・壁紙を替える機能。
- **Adjacent expectations**:
  - `currentghost.scope(ID).currentmonitor.*` と `currentghost.scope(ID).rect` の答え方を変えない。本 spec の座標は、これらと同じ座標の系にする。
  - `os-state-events` は電源・モニターの電源・セッション・スクリーンセーバーの知らせからイベントを作る。`desktop-change-events` は壁紙とモニターの変化からイベントを作る。`minute-hour-events` は壁時計の時刻と放置の秒数を読む。どれも未着手なので、本 spec が先に着地すれば、知らせを受ける所と値を読む所は本 spec の物を使ってもらう（`os-state-events` の brief の「先に着地した側の関数を使う」）。相手が先なら、本 spec が相手の物を使う。
  - モニターの並び順は、`system.monitor.index(ID)` と `OnDisplayChangeEx`・`OnDesktopWallpaperChange` でそろうことを期待する。
  - 台帳に無い 10 項目の行は、`ukadoc-catalog-refresh` が目録を取り直してから足す。

## Requirements

### Requirement 1: 読める名前と値の形

**Objective:** As a ゴーストの作者, I want `system.*` の値をどの読む道でも同じ形で読めること, so that SSP 向けに書いた台本を areka でそのまま使える

#### Acceptance Criteria

1. When ゴーストの台本または外の道具が、本 spec が値を持つ `system.*` の名前を読んだとき, the areka shall areka が動いている PC の実際の値を返す。
2. The areka shall 同じ名前に、MCP の `get_property`・`\![get,property,…]`・`%property[…]`・SHIORI からの読みのどれでも、同じ値の元から同じ形で答える。
3. The areka shall 起きているゴーストの違いによって `system.*` の答えを変えない（どのゴーストが聞いても同じ PC の値を返す）。
4. The areka shall 数の値を、前ゼロ・空白・符号の `+`・桁区切りの無い 10 進の整数で返す（負の数には `-` を付ける）。
5. The areka shall 語の値（`online`・`dark`・`fixed` など）を、正典に書かれた綴りで返す。
6. The areka shall 名前の半角英字の大小を区別しない（今あるプロパティの名前の規則）。
7. If `system.*` の名前への書き込みが試みられた, then the areka shall 値を変えず、今の「書き込めない正典の名前」の扱い（受け取って警告を記録する）を保つ。
8. The areka shall `system.*` のほかの名前の今の答えを変えない。
9. When ゴーストが起動の最初の SHIORI のやりとりや最初の台本（`OnBoot` など）で `system.*` を読んだとき, the areka shall 起動の後の読みと同じ決まりで答える（値の口がまだつながっていないことを理由に値なしにしない）。
10. While 通常の結線に失敗して簡易の起動に倒れている, the areka shall `system.*` に通常の起動と同じ決まりで答える。

### Requirement 2: 値を取れない場面

**Objective:** As a ゴーストの作者, I want 値を取れないときの答えが決まっていること, so that 作り物の値を本当の値と取り違えない

#### Acceptance Criteria

1. If 正典が取れないときの値を決めている項目（`system.power.*` の `unknown`・`-1`・空、`system.disk.index(ID).total`・`.free` の `-1`、`system.cpu.cache` の階層の `0`、`system.cpu.clockboost` の `clock` と同じ値、`system.os.arch` と `system.network.type`・`.cost` の `unknown`、`system.wallpaper.path` の空、`system.network.adapter` の項目の `downlink`・`uplink` の `-1` と `status` の `unknown`）の値を OS から取れない, then the areka shall 正典が決めた値を返す。
2. If 1 のほかの項目の値を OS から取れない, then the areka shall 値なしで答え、`0`・空の文字列・前に取れた値で代えない。
3. If `system.monitor.index(ID)`・`system.disk.index(ID)`・`system.network.adapter.index(ID)` の ID が、`count - 1` を超える・負の数である・数でない, then the areka shall 値なしで答える。
4. When `index(ID)` の ID に前ゼロが付いているとき（例 `index(00)`）, the areka shall 前ゼロを外した番号と同じ値を返す。
5. If 正典に無いキー（例 `system.memory.xyz`）が読まれた, then the areka shall 値なしで答える。
6. The areka shall 値なしを、今あるプロパティの「値なし」と同じ形（MCP は `NG:Cannot find such property name.`、台本は空の文字列）で返す。
7. When 項目の値を初めて OS から取れなかったとき, the areka shall 項目の名前と理由が分かる警告を 1 件記録し、同じ項目の 2 回目からは警告より下の段で記録する。

### Requirement 3: 時計

**Objective:** As a ゴーストの作者, I want 今の日付と時刻を部品ごとに読めること, so that 時刻に合わせた台詞を選べる

#### Acceptance Criteria

1. When `system.year`・`.month`・`.day`・`.hour`・`.minute`・`.second`・`.millisecond` が読まれたとき, the areka shall 読まれた時点の、OS の時間帯設定での現地の日時の部品を返す（年は西暦 4 桁・月は 1〜12・時は 0〜23・ミリ秒は 0〜999・前ゼロ無し）。
2. When `system.dayofweek` が読まれたとき, the areka shall 今日の曜日を、日曜を 0・土曜を 6 とする数で返す。
3. When OS の時計または時間帯が変わったとき, the areka shall その後の読みで、変わった後の日時を返す。
4. The areka shall 1 つの名前の答えを、同じ 1 つの時点の時計から作る。1 つの `\![get,property,…]` に時計の名前が 2 つ以上並ぶときに、それらが同じ時点になることは約束しない。

### Requirement 4: カーソルの位置

**Objective:** As a ゴーストの作者, I want マウスカーソルの位置を読めること, so that 窓とカーソルの位置を比べて振る舞いを変えられる

#### Acceptance Criteria

1. When `system.cursor.pos` が読まれたとき, the areka shall 読まれた時点のカーソルの位置を `X,Y`（空白なし）で返す。
2. The areka shall 位置を、`currentghost.scope(ID).rect` と同じ座標の系（主の画面の左上を原点とする仮想画面の座標・物理の画素）で表す。
3. If OS がカーソルの位置を教えない（画面のロック中など）, then the areka shall 値なしで答える。

### Requirement 5: モニター

**Objective:** As a ゴーストの作者, I want つながっているモニターを全部数えて寸法を読めること, so that 窓の置き場所を画面の構成に合わせられる

#### Acceptance Criteria

1. When `system.monitor.count` が読まれたとき, the areka shall 読まれた時点で OS がデスクトップの表示に使っているモニターの数を返す（OS が列挙する、画面に出ない擬似モニターは数えず、番号も付けない）。
2. When `system.monitor.index(ID).rect`・`.work` が読まれたとき, the areka shall ID 番目（0 始まり）のモニターの矩形・作業領域を `左,上,右,下` で、`currentghost.scope(ID).currentmonitor.rect`・`.work` と同じ座標の系・同じ形で返す。
3. When `system.monitor.index(ID).primary` が読まれたとき, the areka shall 主の画面なら `1`、それ以外なら `0` を返す。
4. When `system.monitor.index(ID).bpp` が読まれたとき, the areka shall そのモニターの今の表示の 1 画素のビット数を、`currentghost.scope(ID).currentmonitor.bpp` と同じ意味で返す。
5. When `system.monitor.index(ID).dpi` が読まれたとき, the areka shall そのモニターの今の表示倍率に当たる DPI（100% なら `96`）を返す。
6. The areka shall モニターの番号に OS が列挙する順を使い、画面の構成が変わらない間は同じ ID で同じモニターを指す。
7. When モニターの抜き差し・解像度・並び・主の画面・タスクバー・表示倍率が変わったとき, the areka shall その後の読みで、変わった後の値を返す。

### Requirement 6: OS

**Objective:** As a ゴーストの作者, I want OS の種類・版・言語・時間帯・稼働時間・放置の時間を読めること, so that 利用者の環境と様子に合わせて話せる

#### Acceptance Criteria

1. When `system.os.type`・`.version`・`.build` が読まれたとき, the areka shall `Windows`・`主版.副版`（Windows 10 と 11 は `10.0`）・ビルド番号を、互換設定で偽られない OS の本当の値で返す。
2. When `system.os.name` が読まれたとき, the areka shall `Windows 11 22H2` の形（製品名と機能更新の版・エディション名は付けない）で返す。Windows Server では `Windows Server 2022` の形で返す。
3. When `system.os.arch` が読まれたとき, the areka shall areka の実行ファイルの種類でなく、OS のアーキテクチャを返す（arm64 の Windows で x64 版の areka が動いていても `arm64`）。
4. When `system.os.locale`・`.locale.language`・`.locale.country` が読まれたとき, the areka shall 利用者の OS の表示言語の名前（例 `ja-JP`）・言語の部分（`ja`）・国や地域の部分（`JP`）を返す。
5. When `system.os.timezone.offset` が読まれたとき, the areka shall 読まれた時点の UTC からのずれを分で返す（進んでいる地域は負・日本標準時は `-540`・夏時間の間はその分を含める）。
6. When `system.os.dst` が読まれたとき, the areka shall 夏時間の適用中なら `1`、それ以外なら `0` を返す。
7. When `system.os.uptime`・`.unixtime`・`.idletime` が読まれたとき, the areka shall 読まれた時点の、OS の起動からの秒数・UNIX 時間の秒数・最後のキーボードかマウスの操作からの秒数を返す（秒未満は切り捨てる）。
8. The areka shall `system.os.timeshift` に `0` を返す（areka は時刻をずらす機能を持たないので、正典の「ずらしていなければ0」に当たる）。
9. If areka が互換レイヤーの上で動いていない, then the areka shall `system.os.parenttype`・`.parentname` に空の文字列を返す。
10. While areka が Wine の上で動いている, the areka shall `system.os.parenttype` に `Wine`、`system.os.parentname` に Wine が教えるホスト側の OS の名前を返す。

### Requirement 7: CPU の諸元

**Objective:** As a ゴーストの作者, I want CPU の名前・コア数・クロック・使える命令を読めること, so that PC の性能に触れた台詞を出せる

#### Acceptance Criteria

1. When `system.cpu.cores`・`.num` が読まれたとき, the areka shall どちらにも PC の物理コア数を返す。
2. When `system.cpu.logicalprocessors` が読まれたとき, the areka shall PC の論理プロセッサ数を返す（64 を超える PC でも全部を数える）。
3. When `system.cpu.vendor`・`.name` が読まれたとき, the areka shall CPU が名乗るベンダー名と名前を、前後の空白を除いて返す。
4. When `system.cpu.clock`・`.clockboost` が読まれたとき, the areka shall 基本クロックと最大クロックを MHz で返し、最大クロックを取れなければ `clock` と同じ値を返す。
5. When `system.cpu.cache` が読まれたとき, the areka shall L1 データ・L1 命令・L2・L3 の容量（KB）を、この順に半角空白で区切って返す（取れない階層は `0`・全コアの合計で数える）。
6. When `system.cpu.family`・`.model`・`.stepping` が x86/x64 の CPU で読まれたとき, the areka shall CPUID の値を 10 進で返す（ほかの CPU では値なし）。
7. While areka が仮想マシンの中で動いている, when `system.cpu.vmbrand` が読まれた, the areka shall ハイパーバイザのベンダー名（例 `Microsoft Hv`）を返す。
8. If PC が仮想マシンでない、または仮想マシンかどうかを決められない（仮想化の機能を有効にした実機の Windows を含む）, then the areka shall `system.cpu.vmbrand` に値なしで答える。
9. When `system.cpu.features` が x86/x64 の CPU で読まれたとき, the areka shall areka が知っている拡張命令のうち、今の PC で使えるものの名前を半角空白で区切って返す（ほかの CPU では値なし）。
10. When `system.cpu.(拡張命令名)` が読まれたとき, the areka shall areka が知っている名前なら、使えるときに `1`、使えないときに `0` を返し、知らない名前には値なしで答える。
11. The areka shall `features` に載せた名前のすべてを、その綴りのまま `system.cpu.(拡張命令名)` で読めるようにする（綴りに `.` を含む名前を載せるときも同じ）。

### Requirement 8: 負荷とメモリ

**Objective:** As a ゴーストの作者, I want CPU とメモリの混み具合を、均した値と直近の値の両方で読めること, so that 一瞬の山に反応せずに「重い」と言える

#### Acceptance Criteria

1. When `system.cpu.usage` が読まれたとき, the areka shall PC 全体の CPU の負荷率を、10 秒前から今までに終わった最も新しい測定から 0〜100 の整数で返す。
2. When `system.cpu.load`・`system.memory.load` が読まれたとき, the areka shall 直近 60 秒に測った負荷率・使用率の平均を、0〜100 の整数で返す。
3. While areka の起動から 60 秒が経っていない, the areka shall `system.cpu.load`・`system.memory.load` に、起動から後に測れた分だけの平均を返す。
4. If まだ 1 回も測り終えていない, then the areka shall `system.cpu.usage`・`.load`・`system.memory.load` に値なしで答える（`0` を返さない）。
5. When PC がスリープから復帰したとき, the areka shall 眠っていた時間を負荷の平均に含めない。
6. When `system.memory.os` が読まれたとき, the areka shall 読まれた時点に OS が報告する物理メモリの使用率（％）を返す。
7. When `system.memory.phyt`・`.phya` が読まれたとき, the areka shall 全物理メモリ量・空き物理メモリ量を MB（1 MB＝1,048,576 バイト・端数は切り捨て）で返す。
8. The areka shall 負荷と通信量の測定を合わせて、PC を 5 秒に 1 回より多く起こさない（ディスク・変化の知らせを受けた測り直しは含めない）。
9. If PC の論理プロセッサが 64 を超え、PC 全体の負荷を取れない, then the areka shall `system.cpu.usage`・`.load` に値なしで答える（一部のプロセッサだけの値を返さない）。

### Requirement 9: 電源

**Objective:** As a ゴーストの作者, I want 電源の供給元とバッテリーの残りを読めること, so that 残りが少ないときに利用者へ知らせられる

#### Acceptance Criteria

1. When `system.power.source` が読まれたとき, the areka shall 読まれた時点の供給元を `battery`・`ac` のどちらかで返し、分からなければ `unknown` を返す。UPS は見分けず、OS が報告するままに答える（`ups` は返さない）。
2. When `system.power.battery.percent`・`.battery.lifetime` が読まれたとき, the areka shall 残量（％）・残り時間（秒）を返し、バッテリーが無い・分からないときは `-1` を返す。
3. When `system.power.battery.flag` が読まれたとき, the areka shall 当たる状態を `high`・`low`・`critical`・`charging`・`no_battery`・`power_saving` の順に、空白なしのカンマ区切りで返し、どれにも当たらない・取れないときは空の文字列を返す。
4. While PC にバッテリーが無く、OS が供給元を AC と報告している, the areka shall `source` に `ac`、`battery.flag` に `no_battery`、`battery.percent` と `battery.lifetime` に `-1` を返す。

### Requirement 10: ディスク

**Objective:** As a ゴーストの作者, I want ドライブごとの種類と空き容量を読めること, so that 空きが少ないことを利用者に伝えられる

#### Acceptance Criteria

1. When `system.disk.count` が読まれたとき, the areka shall 読まれた時点で OS が認識している論理ドライブの数を返す。
2. The areka shall `system.disk.index(ID)` の番号を、ドライブレターのアルファベット順に 0 から付ける。
3. When `system.disk.index(ID).mountpoint`・`.type` が読まれたとき, the areka shall 末尾の `\` を除いたドライブレター（例 `C:`）と、種類を表す正典の 6 つの語のどれかを返す。
4. When `system.disk.index(ID).total`・`.free` が読まれたとき, the areka shall 総容量・空き容量を MB（Requirement 8.7 と同じ割り方・`free` は利用者が使える空き）で返し、容量を取れなければ `-1` を返す。
5. If ドライブが応答しない（切れたネットワークドライブなど）, then the areka shall そのドライブの容量に `-1` を返し、台本の再生・ほかのドライブの容量・ほかの名前の読み・窓の動きを止めない。
6. When ドライブが増えた、または減ったとき, the areka shall その後の読みで、変わった後の数と並びを返す（容量は次に測り終えるまで `-1`）。
7. The areka shall 容量を起動の時と 60 秒ごとに測り、測ってから 2 分以内の値だけを返す。測り終える前と、2 分より古い値しか無いときは `-1` を返す。

### Requirement 11: ネットワーク

**Objective:** As a ゴーストの作者, I want ネットワークにつながっているかと、そのつなぎ方を読めること, so that オフラインのときや従量制の回線のときに振る舞いを変えられる

#### Acceptance Criteria

1. When `system.network.status` が読まれたとき, the areka shall OS がインターネットへ出られると判断していれば `online`、それ以外なら `offline` を返す（ルーターまでしか届かないとき・ログイン画面を通る前の公衆の Wi-Fi は `offline`）。
2. When `system.network.type`・`.cost` が読まれたとき, the areka shall 外へ出る回線（OS が外への通信に選ぶ回線。VPN が選ばれていればその回線）の種類とコスト区分を正典の語で返す（`offline` のとき `type` は `none`・`cost` は `unknown`）。
3. When `system.network.downlink` が読まれたとき, the areka shall 外へ出る回線の下りの最大リンク速度を Mbps で返す（`offline` のときは `0`）。
4. When `system.network.downlink.estimate` が読まれたとき, the areka shall `system.network.downlink` と同じ値を返す（実測から推定した速度を返す OS の API が見つからないため・Requirement 16.4 で登記する）。
5. When `system.network.ipaddress` が読まれたとき, the areka shall 外へ出る回線のアドレスを返し、2 つ以上ならバイト値 1 で区切る（ループバックとリンクローカルを除く・`offline` のときは空の文字列）。
6. When 接続の状態が変わったとき, the areka shall 変わってから 10 秒が経った後の読みで、変わった後の値を返す。
7. When `system.network.rx`・`.tx` が読まれたとき, the areka shall areka の起動から今までに外へ出る回線を通った受信量・送信量の累計（バイト・ほかのアプリの通信も含む）を返す。回線が切り替わっても戻さずに足し続け、`offline` の間は増やさない。
8. The areka shall `system.network.*` の値を取るために、外のサーバーへ通信しない。
9. The areka shall IP アドレス・回線とアダプタの名前を記録（ログ）に書かない。
10. When `system.network.rx.rate`・`.tx.rate` が読まれたとき, the areka shall 最も新しい 5 秒の測定での受信・送信の平均の速度（バイト/秒）を返し、`offline` の間は `0` を返す。
11. If 起動の後に通信量をまだ 1 回も測り終えていない, then the areka shall `rx`・`tx` に `0` を、`rx.rate`・`tx.rate` に値なしを返す。
12. If OS の数えた量が前の測定より小さくなった（アダプタの作り直しなど）, then the areka shall その区間を 0 として扱い、累計を減らさない。

### Requirement 12: テーマ・邪魔しないモード・実行形態

**Objective:** As a ゴーストの作者, I want OS の明暗・通知を控える設定・ベースウェアの実行形態を読めること, so that 暗い画面や静かにしたい場面に合わせられる

#### Acceptance Criteria

1. When `system.theme.os.mode` が読まれたとき, the areka shall OS の「システム」の明暗の設定を `dark`／`light` で返し、設定が保存されていなければ値なしで答える。
2. When `system.theme.app.mode` が読まれたとき, the areka shall areka の入力の窓などが実際に使う明暗（OS の「アプリ」の明暗の設定に従い、設定が保存されていなければ窓の既定の明暗）を `dark`／`light` で返す。
3. When 利用者が OS の明暗の設定を変えたとき, the areka shall その後の読みで、変わった後の値を返す。
4. Where OS が「邪魔しない」モードの状態を公開の方法で教える, the areka shall `system.dnd.mode` に、通知に制限が無ければ `normal`、優先の通知だけ・アラームだけなら `quiet` を返す。
5. If 「邪魔しない」モードの状態を公開の方法で取れない, then the areka shall `system.dnd.mode` に値なしで答え、`normal` で代えない。
6. When `system.platform` が読まれたとき, the areka shall `areka.exe` を返す（実行ファイルの名前が変えられていても同じ値）。

### Requirement 13: 画面・セッション・スクリーンセーバー・タブレットモードの状態

**Objective:** As a ゴーストの作者, I want 画面が消えているか・ロックされているか・スクリーンセーバーが動いているかを読めること, so that 利用者が見ていない間の振る舞いを変えられる

#### Acceptance Criteria

1. When `system.monitor.power` が読まれたとき, the areka shall areka の起動の後に OS が知らせた最も新しいモニターの電源の状態を、点灯と減光なら `on`、消灯なら `off` で返す。
2. When `system.session.state` が読まれたとき, the areka shall areka の起動の後に OS が知らせた変化から、切断中なら `disconnected`、切断中でなくロック中なら `locked`、どちらでもなければ `active` を返す。
3. While 起動の後に OS からまだ知らせが無い, the areka shall `system.monitor.power` に `on`、`system.session.state` に `active` を返す（正典の「起動した時点では常に」）。
4. If 状態の知らせを OS に登録できなかった, then the areka shall その項目に値なしで答え、`on`・`active` で代えない。
5. When `system.screensaver.state` が読まれたとき, the areka shall スクリーンセーバーが動いていれば `running`、いなければ `stopped` を返す。
6. When `system.tablet.mode` が読まれたとき, the areka shall OS がタブレットの操作に合わせた状態なら `tablet`、それ以外なら `normal` を返す。If その状態を OS の公開の方法で決められない, then the areka shall 値なしで答える。

### Requirement 14: 読みと測定の負担

**Objective:** As a 利用者, I want `system.*` を読む台本が在ってもゴーストの動きが重くならないこと, so that 台詞・描画・操作がもたつかない

#### Acceptance Criteria

1. The areka shall `system.*` の値を作る所で、窓を持つスレッドやほかのスレッドの処理の終わりを待たない。名前によらず今の読む道が持つ待ち（値の置き場への問い合わせと、`\![get,property,…]` が先に出した書き込みの済むのを待つ所）を変えることは求めない。
2. If OS への問い合わせが終わらない、または遅れている, then the areka shall 台本の再生・窓の描画・マウスとキーの応答を止めない。
3. The areka shall 測っておいた値から答える項目の値を、Requirement 8・10・11・18〜20 が決めた古さの中に収める。それより古い値しか無ければ、値なし（ディスクの容量は `-1`）で答える。
4. The areka shall `system.*` の値を保存のファイルに書かない。
5. When areka が終わるとき, the areka shall 測る仕事を止め、測る仕事の途中であることを理由に終了を遅らせない。
6. The areka shall 通常の読みと測定のたびに、情報以上の段の記録を残さない。

### Requirement 15: 決定論のテストと実機の確かめ

**Objective:** As a 開発者, I want 値の作り方を PC の状態に左右されずに確かめられること, so that どの机でも同じ結果でデグレを見つけられる

#### Acceptance Criteria

1. The areka shall Requirement 3〜13 と 17〜20 の各項目について、値を返す場面と、値を取れない場面を、偽の OS の値を差した決定論のテストで確かめる（本物の時計・画面・電源・通信に頼らない）。
2. The areka shall 均した値（Requirement 8）を、偽の時計と偽の測定値で、起動の直後・60 秒より前・60 秒より後・復帰の後のそれぞれについて確かめる。
3. The areka shall 応答しないドライブと遅れる問い合わせ（Requirement 10.5・14.2）を、返事をしない偽の OS で確かめる。
4. The areka shall MCP の `get_property` と台本の道が、同じ偽の値から同じ答えを返すことを確かめる。
5. The areka shall 状態の知らせ（Requirement 13・18〜20）を、偽の知らせを順に流して、起動の直後・変化の後・切断とロックが重なったとき・登録に失敗したときのそれぞれについて確かめる。
6. The areka shall 本物の OS の読み取りを、読めた値が正典の形に合うことを見る `#[ignore]` の実機テストで確かめる。
7. The areka shall 日本の祝日の計算を、内閣府が公表した年の一覧と全部の日で比べて確かめる。
8. When 実機の確かめを行うとき, the 開発の手順 shall MCP の `get_property` で各項目を読み、OS の設定の画面やタスクマネージャーの値と見比べる。

### Requirement 16: 網羅台帳と互換の文書

**Objective:** As a 開発者, I want 台帳と互換の文書が実装と合っていること, so that 残りの穴と areka の決めを後から引ける

#### Acceptance Criteria

1. When 本 spec の実装を始めるとき, the 開発の手順 shall 網羅台帳 `property.toml` の `system.*` の 25 行の持ち主を `property-catalog-lists` から本 spec へ直す（文書だけの段では台帳に触らない）。
2. When 本 spec の実装が終わったとき, the 開発の手順 shall 値を返す行を `implemented` にし、値を返せなかった項目が在ればその行を `vocabulary-only` か `degraded` にして理由を書く。
3. While 台帳に Introduction の 10 項目の行が無い, the 開発の手順 shall 行を手で足さず、`ukadoc-catalog-refresh` へ項目の名前と本 spec の扱いを申し送る。
4. When 本 spec の実装が終わったとき, the 開発の手順 shall 「正典が黙っている点」への決めと、正典と違う答え（`ups` を返さない・`downlink.estimate` は `downlink` と同じ・64 を超える論理プロセッサでは負荷が値なし・祝日は日本だけ・`controllable` はいつも `0`）を `doc/compat-architecture.md` §8 に登記する。

### Requirement 17: 祝日

**Objective:** As a ゴーストの作者, I want 今日が祝日かとその名前を読めること, so that 祝日に合わせた台詞を出せる

#### Acceptance Criteria

1. While OS の地域の設定が日本である, when `system.holiday.name` が読まれた, the areka shall 読まれた時点の現地の日付（Requirement 3 と同じ時計）の日本の祝日名を返し、祝日でなければ空の文字列を返す。
2. The areka shall 振替休日を「振替休日」、祝日に挟まれた休日を「休日」の名前で祝日に含める。
3. While OS の地域の設定が日本である, the areka shall `system.holiday.country` に `JP` を返す（祝日でない日も同じ）。
4. While OS の地域の設定が日本でない, the areka shall `system.holiday.name`・`.country` に空の文字列を返す（祝日表を持たない国。正典の「名前の載っていない祝日表の場合は空」に当てる）。
5. The areka shall 祝日を、2022 年からの祝日法の決まりで計算し、外のサーバーへ通信しない。今日が 2022 年より前なら `name` は空にする。
6. When 日付または地域の設定が変わったとき, the areka shall その後の読みで、変わった後の値を返す。

### Requirement 18: 壁紙

**Objective:** As a ゴーストの作者, I want 今の壁紙と背景色を読めること, so that 壁紙に触れた台詞を出せる

#### Acceptance Criteria

1. When `system.wallpaper.path`・`.fit`・`.color` が読まれたとき, the areka shall OS のデスクトップの壁紙のフルパス・表示スタイル（正典の 6 つの語）・背景色（`R,G,B`・空白なし）を返す。モニターごとに違う画像のときの `path` は、主の画面のものにする。
2. When `system.monitor.index(ID).wallpaper.path`・`.fit` が読まれたとき, the areka shall `system.monitor.index(ID).rect` と同じ番号のモニターの壁紙のフルパスと表示スタイルを返す。
3. If 背景が単色である、または画像のパスを取れない, then the areka shall `path` に空の文字列を返す。
4. When 壁紙・表示スタイル・背景色・モニターの構成が変わったとき, the areka shall 変わってから 10 秒が経った後の読みで、変わった後の値を返す（スライドショーなど自動の差し替えを含む）。
5. If 起動の後にまだ 1 回も読み終えていない, then the areka shall 壁紙の各名前に値なしで答える。
6. The areka shall 壁紙のパスを記録（ログ）に書かない。

### Requirement 19: ごみ箱

**Objective:** As a ゴーストの作者, I want ごみ箱の中身の数と大きさを読めること, so that たまっていることを利用者に伝えられる

#### Acceptance Criteria

1. When `system.recyclebin.count`・`.size` が読まれたとき, the areka shall 全ドライブのごみ箱に入っている項目の数と合計のバイト数の、控えている最も新しい値を返す（読むたびに調べ直さない）。
2. The areka shall ごみ箱を、起動の時と、OS から変化の知らせを受けたときに調べ直す。
3. While 短い間に変化の知らせが続いている, the areka shall 調べ直しをまとめ、調べ直しが重ならないようにする。
4. If まだ 1 回も調べ終えていない、または調べられなかった, then the areka shall 値なしで答える（`0` を返さない）。

### Requirement 20: ネットワークアダプタの一覧

**Objective:** As a ゴーストの作者, I want アダプタと VPN などの接続プロファイルの状態を名前で読めること, so that 特定の接続の状態に合わせて話せる

#### Acceptance Criteria

1. When `system.network.adapter.count` が読まれたとき, the areka shall 接続プロファイルとアダプタを合わせた件数（つながっていないものも含む）を返す。
2. The areka shall `system.network.adapter.index(ID)` の並びを、接続プロファイルを先、アダプタを後にする。
3. When `system.network.adapter(名前).(キー)` が読まれたとき, the areka shall 半角英字の大小を区別せずに名前の合う項目の値を返し、同じ名前が 2 つ以上なら並びの先頭の項目を使う。名前が括弧や `.` を含むとき・数字だけのときも引けるようにする。ただし、閉じていない `(` を含む名前（例 `a(b`）は `(名前)` では引けない（`index(ID)` では引ける）。
4. The areka shall 各項目の `name`・`type`・`status`・`ipaddress`・`downlink`・`uplink`・`default` を、「正典のキー」の表の語と形で返す。
5. The areka shall `controllable` に `0` を返す（areka は `\![execute,network,connect]`・`disconnect` をまだ持たず、正典の「接続・切断できる」に当たる項目が無い）。
6. The areka shall `default` を、`system.network.*` が値を示している回線の項目だけ `1`、ほかは `0` にする（`offline` のときは全部 `0`）。
7. The areka shall ループバックと、OS 内部の仮想アダプタ（トンネル・Wi-Fi Direct）を一覧に載せない。
8. If 無い名前・無い ID・正典に無いキーが読まれた, then the areka shall 値なしで答える。
9. When 項目の状態・アドレス・増減が変わったとき, the areka shall 変わってから 2 秒が経った後の読みで、変わった後の値を返す。OS が知らせない変化（リンク速度など）は 10 秒の後までに映す。
10. If 起動の後にまだ 1 回も調べ終えていない, then the areka shall 一覧の各名前に値なしで答える（`count` に `0` を返さない）。

## 決めの記録

前提 1〜16 は 2026-12-23 の要件ディスカッションで開発者が決めた。17〜25 は、議題 1 の「全部持つ」を受けて足し、同じ日の設計の話し合いで承認された。

| 前提 | 決め | 根拠と、外れたときに変わる所 | 関わる要件 |
|---|---|---|---|
| 1 | 時計は前ゼロ無し・24 時間・現地時刻。`dayofweek` は日曜 0〜土曜 6 の数 | 正典は「現在曜日。」としか書かない。数の並びは蒼空の `GetNowDayOfWeek` と同じというだけで、SSP の答えは測っていない | 3.1・3.2 |
| 2 | 1 つの `\![get,property,…]` に並ぶ時計の名前を、同じ時点にそろえない | そろえるには読む道の側の変更が要る。pasta は 6 つを 1 度に読んで時計のずれを測るので、秒や分の変わり目に当たると、ずれを誤る | 3.4 |
| 3 | モニターは OS の列挙順、ドライブはレター順 | 正典は並び順を書かない | 5.6・10.2 |
| 4 | `timezone.offset` に夏時間の分を含める | 正典は「現在のタイムゾーンのUTCからのオフセット」と書き、夏時間を `dst` で別に返す。含めるかは書かない | 6.5 |
| 5 | `cache` は全コアの合計 | 正典は合計と 1 コアあたりの両方を認める。例の `192 128 5120` は 4 コアの合計に当たる | 7.5 |
| 6 | 拡張命令の綴りは areka が決め、`features` に載る綴りで必ず引ける | `SSE4.1` のように `.` を含む名前の SSP での綴りが分からない | 7.11 |
| 7 | 負荷と通信量を測るのは 5 秒に 1 回・答える値の古さは 10 秒まで・均す窓は 60 秒・起動の時から測り続ける。ディスクの容量は起動の時と 60 秒ごと・古さは 2 分まで | 正典は「分単位程度」。読まれてから測り始める形にすると、最初の読みが値なしになる。眠っているディスクを 60 秒ごとの測りが起こさないかは Windows で測る | 8・10.7・11・14.3 |
| 8 | 1 MB＝1,048,576 バイト・切り捨て | 正典は MB としか書かない | 8.7・10.4 |
| 9 | バッテリーの無い PC では、OS が教える `ac` と `no_battery` を返す。UPS は見分けない。論理プロセッサが 64 を超える PC の負荷は値なし | 正典の前書きを字義どおりに読むと `unknown` と空になるが、それでは `no_battery` を返す場面が無くなる。UPS と 64 超えは追加の API が要る | 8.9・9.1・9.4 |
| 10 | 応答しないドライブと、測り終える前の容量は `-1` | 正典の「容量を取得できない場合（メディア未挿入等）は-1」に含めて読んだ | 10.4・10.5・10.7 |
| 11 | `online` は OS がインターネットへ出られると判断したときだけ。`ipaddress` はバイト値 1 区切り・`offline` なら空。推定速度は `downlink` と同じ値 | `OnNetworkStatusChange` の Reference1 と `system.network.adapter` の `ipaddress` の決まりを当てた。推定速度の API は見つからなかった | 11.1〜11.5 |
| 12 | `rx`・`tx`・`rx.rate`・`tx.rate` も値を返す（開発者「全部持つ」） | 正典は起動からの累計と直近 5 秒の平均と決めている | 11.7・11.10〜11.12 |
| 13 | `theme.os` は「システム」の設定、`theme.app` は「アプリ」の設定 | `OnDarkTheme` の Reference0（アプリ設定）と 1（システム設定）の分け方を当てた | 12.1・12.2 |
| 14 | `dnd.mode` は、公開の方法で取れるときだけ値を返す | 公開の API は在る（WinRT の `ToastNotificationManagerForUser.NotificationMode`・Microsoft の文書で確認）。パッケージに入っていない areka から読めるかは Windows で確かめる | 12.4・12.5 |
| 15 | `platform` は固定の `areka.exe` | 正典は「SSPでは常にssp.exe」としか書かない。`ssp.exe` と比べる台本は、areka を SSP とみなさなくなる | 12.6 |
| 16 | 正典の 35 項目を全部、この 1 本で持つ（開発者「全部持つ」「スペックを分けるべきではない」） | 開発者の決め | 13・17〜20 |
| 17 | 祝日は areka が日本の分だけを計算で持つ。ほかの国は空。`country` は `JP` | 正典の値の元は SSP の言語フォルダの祝日表で、areka はそれを持たず、書式も公開されていない。利用者が表を足す仕組みは作らない | 17 |
| 18 | 祝日の決まりは 2022 年から。春分・秋分は計算式で求め、公表と違えば直す | 2019〜2021 年は年ごとの特例が在る。今日の祝日しか聞かれないので、過去の年は要らない | 17.5 |
| 19 | 通信量は 5 秒ごとの測定から足す。回線の切り替わりと `offline` の境目の、5 秒に満たない分の誤差を許す | 通信のたびの知らせは OS に無い | 11.7・11.10 |
| 20 | モニターの電源とセッションは、知らせの登録に失敗したら値なし。知らせの前は `on`・`active` | 正典の「起動した時点では常に」に従う。登録の失敗を既定の値で隠すと誤りになる | 13.1〜13.4 |
| 21 | スクリーンセーバーは読まれた時点の状態を OS に聞く | 正典は「起動前から動いていた場合はわからない」と書くが、聞けば分かるので、正しい値を返す | 13.5 |
| 22 | タブレットモードは、公開の方法で決められなければ値なし | 判定の方法を Windows 11 で確かめる。対応する OS は Windows 11 以降（`tech.md`）なので、Windows 10 の分は持たず値なしにする | 13.6 |
| 23 | 壁紙がモニターごとに違うとき、`system.wallpaper.path` は主の画面のもの | 正典は決めていない | 18.1 |
| 24 | `controllable` はいつも `0` | 正典の意味は「命令で接続・切断できる」。命令を足す spec が `1` に直す | 20.5 |
| 25 | アダプタの変化は 2 秒で映す | 正典は「直近約1秒以内に調べたもの」。5 秒ごとの測りでは足りないので、OS の知らせで調べ直す | 20.9 |
