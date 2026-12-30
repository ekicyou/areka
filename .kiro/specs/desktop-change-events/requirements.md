# Requirements Document

## Project Description (Input)

- **困っている人**:
  - モニターの構成・機器の抜き差し・壁紙に触れる台詞を書いたゴーストの作者。areka ではその台詞が 1 度も呼ばれない。
  - そのゴーストの利用者。USB の機器を挿しても、壁紙を替えても、ゴーストが何も言わない。
- **今の状況**（2026-12-30・`51b6da6`）:
  - 下の 5 つのイベントを送る所は `crates/` に無い。
  - 網羅台帳の `OnDisplayChange`・`OnDisplayChangeEx`・`OnDeviceArrival`・`OnDeviceRemove` は `absent`・持ち主なし。`OnDesktopWallpaperChange` は台帳に行が無い。
  - 配る道を作る `os-state-events` と、OS の知らせを受ける所と値を読む所を作る `system-property-values` は、タスク分解まで済み、未実装。
- **変えたいこと**:
  - 5 つのイベントが、起きたときに、起きているゴーストの SHIORI へ正典の Reference で 1 回ずつ届く。OS の知らせが重なっても、同じ内容は 1 回にまとまる。
  - 返った台本が、ふつうの返事と同じに再生される。
  - 値を取れない項目は正典の決まり（空・`unknown`）で埋まり、記録が残る。
- 詳細は同じフォルダの `brief.md`。

## Introduction

正典（ukadoc）は、モニターの構成・機器の抜き差し・デスクトップの壁紙の変化を知らせるイベントを決めている。areka はこれを送り、何を話すかは SHIORI の返事に任せる。

例を 3 つ挙げる。

- 利用者が USB メモリを挿すと、検体 `claudia` が機器に触れた台詞を話す。今は何も起きない。
- 利用者が設定の画面で壁紙を替えると、`claudia` が壁紙に触れた台詞を話す。スライドショーが 1 分ごとに画像を替えても、話しかけ続けない。
- 利用者がノート PC に外のモニターをつなぐと、ゴーストは全部のモニターの範囲とタスクバーの位置を受け取り、立ち位置を選び直せる。

### 正典

2026-12-30 に 5 つのイベントを引き直した。どのイベントも[正典の一覧](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html)に在る。

| イベント | 送り方 | 正典の記述（Reference と条件） |
| --- | --- | --- |
| `OnDisplayChange` | 「起動時NOTIFY/他GET」 | 「デスクトップ（プライマリスクリーン）の解像度／色深度が変更された際に発生」。Reference0＝変化後の色深度（bpp）・1＝幅・2＝高さ |
| `OnDisplayChangeEx` | 「起動時NOTIFY/他GET」 | 「スクリーンの解像度／色深度が変更された際に発生。マルチモニタ対応」。Reference0＝`init`／`update`・1 以降＝モニターごとに「左,上,右,下,ビット深度,プライマリモニタかどうか(0/1),タスクバーの位置(left,top,right,bottom,unknown),タスクバーと作業領域の区切り座標」。例は `0,0,1600,900,32,1,bottom,1560` |
| `OnDeviceArrival` | GET（印が無いことから読んだ） | 「デバイスを検出された際に発生」。Reference*＝「タイプ、名前、製造者名、デバイスファイル名がバイト値1区切りで返る」 |
| `OnDeviceRemove` | GET（同上） | 「デバイスを削除された際に発生」。Reference* は `OnDeviceArrival` と同じ |
| `OnDesktopWallpaperChange` | 「起動時NOTIFY/他GET」。スライドショーとスポットライトがきっかけなら、起動の後も NOTIFY | OS の壁紙が変わった。Reference0＝`init`／`update`・1＝きっかけ（下の表）・2＝今の画像のフルパス（単色か取れないときは空）・3＝直前のフルパス（`init` なら空）・4＝表示スタイル（`center`・`tile`・`stretch`・`fit`・`fill`・`span`）・5＝背景色 `R,G,B`・6 以降＝モニターごとの「モニタ番号[\1]壁紙画像のフルパス[\1]表示スタイル」 |

`OnDesktopWallpaperChange` のきっかけと、ほかの細目は次のとおり。

| 項目 | 正典の記述 |
| --- | --- |
| Reference1 | `user`＝利用者が変更した・`slideshow`＝スライドショーの自動送り・`spotlight`＝Windows スポットライトの自動更新・`theme`＝テーマの切り替えに伴うもの・`self`＝SSP 自身が変更した・`unknown`＝「変更されたことは確かだが、きっかけが判別できない」 |
| パス | 「利用者が選んだ元の画像ファイルではなく、OSが作成したキャッシュ（中略）のパスになることがある」 |
| モニター番号 | 「OnDisplayChangeExのReference1～の並び順と対応する(Reference1がモニタ番号0)」 |
| 表示スタイル | モニターごとの値は「現状はすべて同じ値(Reference4と同一)」 |
| ウインドウモード | `OnDisplayChangeEx` にも、コンテナを 1 枚の画面とする決まりがある。areka にはこの機能が無いので当たらない |

### 正典のほかから分かっていること

この文書を書いた環境（Linux）では、SSP も Windows も測っていない。検体の辞書も手元に無いので、辞書の中身は `brief.md` の記述による。

| 手がかり | 出どころ |
| --- | --- |
| `claudia` は、壁紙のきっかけが `user` と `theme` のときだけ話す | `brief.md` |
| SSP の起動の順の記録は `OnInitialize` → … → `OnBatteryNotify` → `OnScheduleTodayNotify` → `OnGhostCalled` で、本書の 3 つの起動の知らせは書かれていない。送られなかったのか、記録が省いたのかは分からない | `.kiro/specs/completed/ghost-call/research.md` 9.1 |
| SSP の `OnDisplayChange` の寸法が OS の設定と合わないことがある。作者は、SSP が拡大率に対応しておらず、OS が拡大率で割った寸法を返すためと説明した | `.kiro/specs/completed/areka-P0-ssp-bts-salvage/bts-ledger.md`（BTS 0000540） |
| DisplayPort のモニターは、電源を切ると構成から外れることがある | 同上（BTS 0000723） |
| 機器の知らせのうち、ポートとボリュームは登録しなくても窓へ届き、ほかの機器は登録が要る | Microsoft の文書（`RegisterDeviceNotificationW` の Remarks） |
| OS はスライドショーが設定されているかを答える。壁紙が変わった理由を答える口は見当たらない | Microsoft の文書（`IDesktopWallpaper`） |
| タスクバーを自動で隠しただけでも、areka の今の「モニターの構成が変わった」の印は立つ | `brief.md` の申し送り（`raise-on-talk`）・`crates/wintf/src/ecs/window_proc/lifecycle.rs` |

### 用語

- **起きているゴースト・隠れているゴースト・順番待ち**: `os-state-events` の要件の用語と同じ。
- **起動の知らせ**: 起動のときに NOTIFY で送る `OnDisplayChange`・`OnDisplayChangeEx`・`OnDesktopWallpaperChange`。
- **画面の値**: モニターの数と、モニターごとの矩形・色深度・主の画面か。タスクバーの位置と区切りの座標は含めない。
- **壁紙の値**: 主の画面の画像・モニターごとの画像・表示スタイル・背景色。
- **まとまり**: 同じ種類（モニター・壁紙・機器の検出・機器の取り外し）の OS の知らせが 1 秒より短い間隔で続いたもの。最初の知らせから 3 秒で区切る。

### 仮の答え（測って確かめる）

次の値は**どれも確かめていない**。各要件では【仮 M1】のように印を付ける。番号は本書だけのもので、`os-state-events` の M1〜M10 とは別である。

| 番号 | 測ること | 仮の答え | 根拠 |
| --- | --- | --- | --- |
| M1 | SSP が 3 つの起動の知らせを送る順と、ほかの起動のイベントとの前後 | `OnBatteryNotify` の後、起動の台詞を求めるイベントの前に、`OnDisplayChange`・`OnDisplayChangeEx`・`OnDesktopWallpaperChange` の順 | 正典の「起動時NOTIFY」。前後は根拠が弱い |
| M2 | SSP が起動の後に `OnDisplayChange`・`OnDisplayChangeEx` を送るきっかけ（主でない画面だけの変化・タスクバーだけの変化・拡大率だけの変化）と、2 つの順 | `OnDisplayChange` は主の画面の解像度か色深度が変わったとき、`OnDisplayChangeEx` は画面の値が変わったとき。タスクバーか拡大率だけでは送らない。順は `OnDisplayChange` が先 | 正典の「解像度／色深度が変更された際」 |
| M3 | タスクバーが上・下・左・右に在るときの区切りの座標と、自動で隠すとき・タスクバーの無いモニターでの位置と座標 | 在るときは 3.7 のとおり。隠すときと無いときは `unknown`・`0` | 在るときは正典の文「タスクバーと作業領域の区切り座標」。正典の例 `0,0,1600,900,32,1,bottom,1560` は高さが 900 なのに 1560 で、この読みと合わない。例の誤りか SSP の実際の値かは分からない。無いときは、正典がウインドウモードの例で `unknown,0` を使う |
| M4 | SSP がどの種類の機器を知らせるか。USB メモリ・キーボード・複数の機能を持つ機器・ハブを 1 回挿したときのイベントの数と Reference の数。機器を挿したままスリープから復帰したときの、つながり直しの知らせの時機 | USB の機器だけを、1 台につき 1 つの Reference で送る。つながり直しは 2.5 の待つ間に終わる | `brief.md` の「USB の機器を挿しても」。根拠は弱い |
| M5 | 機器の「タイプ」「名前」「製造者名」「デバイスファイル名」に入る文字 | OS が持つ機器のクラスの名前・表示用の名前・製造者の名前・機器を開くときのパス | 正典は形を書いていない |
| M6 | SSP が付ける壁紙のきっかけ（設定の画面・テーマ・スライドショーの自動送りと手動の「次の背景」・スポットライト・ほかのアプリ） | Requirement 5 の決まりのとおり | OS は理由を知らせない |
| M7 | 表示スタイルだけ・背景色だけを変えたときに、SSP が `OnDesktopWallpaperChange` を送るか | 送る | Reference4・5 が値を持つ |
| M8 | 壁紙を替えたときに OS の知らせが来るか（Windows 11 の設定の画面で壁紙だけを替えた場合・右クリックの「背景に設定」・テーマ・スライドショー・スポットライト・ほかのアプリ）。画像が替わってもパスの文字が同じことがあるか | 来る。パスが同じことがある | 正典の「キャッシュのパスになることがある」。Windows 11 の設定の画面からの変更では窓への知らせが来ないという、公式でない報告が在る（`research.md` 5.2） |
| M9 | 1 回の操作で来る OS の知らせの数と間隔 | 1 秒の間隔と 3 秒の上限で 1 つにまとまる | 根拠は弱い |

### 要件の話し合いで決めたこと（2026-12-30）

| 番号 | 決め | 理由 | 要件 |
| --- | --- | --- | --- |
| 1 | 壁紙の変化は、窓に来る OS の知らせと、レジストリの書き換えの知らせの両方をきっかけに見つける | Windows 11 の設定の画面からの変更で窓への知らせが来ない疑いが在る。両方を持てば、測った結果で骨組みが変わらない | 5.1・7.5・8.6 |
| 2 | 知らせる機器は USB だけ。USB でつながる内蔵の機器は区別しない | `brief.md` の範囲。内蔵かどうかは確かに見分けられない | 4.1・4.7 |
| 3 | 機器の「タイプ」は OS のクラスの名前を仮の答えとし、SSP の値を測って違えば作る前に報告する | 正典が形を書いていない | 4.4・8.5 |
| 4 | 同時につながった 2 台以上の機器は 1 回のイベントに並べる | 1 台ずつ送ると、後の台詞が前の台詞を置き換える | 4.3 |
| 5 | きっかけの手がかりに当たらない壁紙の変化は `user`。手がかりを読めないときだけ `unknown` | `unknown` にすると、`claudia` は利用者が壁紙を替えても話さない | 5.6・5.7 |
| 6 | スライドショーの「次の背景」も `slideshow` | 自動送りと見分ける手がかりが無い | 5.3 |
| 7 | 壁紙のパスと機器のデバイスファイル名は正典どおり SHIORI へ渡し、areka が足す記録には書かない | SHIORI は同じ値を自分でも読める。記録は人に渡すことが在る | 4.4・5.9・7.6 |
| 8 | 拡大率かタスクバーだけの変化では送らない | 正典の条件は解像度と色深度 | 3.4 |
| 9 | `OnDisplayChange` が先、`OnDisplayChangeEx` が後。寸法は実際の画素。区切りの座標は作業領域の端 | 後のほうが情報が多い。ほかの座標の値と単位がそろう | 3.3・3.5・3.7 |
| 10 | 1 台でも矩形を読めないモニターが在る間は `OnDisplayChangeEx` を送らない | 省くと番号がずれ、空の座標は辞書が数として読めない | 3.10 |
| 11 | 表示スタイルか背景色だけの変化でも送る。画像が同じかは中身で決める | 正典はスタイルと色も値に持つ。OS は同じ名前のファイルを書き直すことが在る | 5.1・5.2・5.14 |
| 12 | 起動のきっかけは `slideshow`・`spotlight`、ほかは `unknown` | 起動の時点で確かに分かるのはこの 2 つだけ | 6.3 |
| 13 | 起動に壁紙の読みが間に合わなければ、後から `init` を送る | 起動を遅らせず、正典の「起動時NOTIFY」を守る | 6.4 |
| 14 | 起動の知らせの後、起動が終わるまでの変化は送り直さない | `os-state-events` の電池の知らせと同じ扱い | 1.4 |
| 15 | 復帰の種類を待つ間は待たせ、その間につながり直した機器は送らない | 復帰のたびに機器の台詞を話すのを防ぐ | 2.5・2.6 |
| 16 | まとめる間隔は 1 秒、上限は 3 秒 | 1 回の操作で同じ台詞をくり返さない。反応は 1 秒以上遅れる | 2.1・2.3 |

## Boundary Context

- **In scope**:
  - 5 つのイベントを、起きているゴースト全部へ送ることと、返った台本の再生。
  - 起動の知らせ 3 つ。
  - OS の知らせを受けられないときの記録と、終わるときの片付け。
  - 仮の答え（M1〜M9）の測りと直し。
  - 決定論のテスト・網羅台帳の 5 行・`doc/compat-architecture.md` §8 の行（台帳と §8 に書くのは実装の段）。
- **Out of scope**:
  - `OnDisplayHandover`・`OnDarkTheme`・`OnWindowModeChange` と、ウインドウモードの決まり。
  - `OnWallpaperChange` と `\![set,wallpaper]`・`\![restore,wallpaper]`（areka が壁紙を替える機能）。
  - モニターと壁紙を読むプロパティ（`system-property-values`）。
  - モニターの構成が変わったときのキャラクターの置き直し。今のまま変えない。
  - 起動の時点でつながっている機器の一覧を知らせること。
- **Adjacent expectations**:
  - `os-state-events`（タスク分解まで済み・未実装）: 起きているゴースト全部へ配る道を持つ。本 spec はイベントの種類を足し、**向こうの実装が先に要る**。届ける相手・GET と NOTIFY の扱い・順番待ち・記録の決まりは、向こうの Requirement 1 と 8 に従う。向こうの設計は、復帰を待つ間に本 spec のイベントを待たせるかを本 spec に任せている（2.5 で決める）。
  - `system-property-values`（タスク分解まで済み・未実装）: OS の知らせを受ける所と、モニター・壁紙の値を読む所を持つ。`brief.md` の Upstream には無いが、`os-state-events` がこれを使うので、**こちらも先に要る**。モニターの並び順・座標の系・壁紙の読み方は向こうの決めに従う。機器の知らせは向こうに無いので、本 spec が足す。
  - `key-press-event`（完了）: 送ってよいイベント名の表は `events_allowed.rs` へ移り終えた。本 spec は表の末尾に 5 つの名前を足す。`brief.md` が `minute-hour-events` を先に要るとした理由（`events.rs` の行数）は無くなった。
  - `surface-restore-event`・`now-playing-events`・`shiori-capability-notify` など、同じ表に行を足す spec とは、実装のウェーブを分ける。
  - `shiori-capability-notify`（タスク分解まで済み・未実装）: 起動の `capability` を送る。本 spec の起動の知らせはその後に置く。
  - `ukadoc-catalog-refresh`（タスク分解まで済み・未実装）: `OnDesktopWallpaperChange` の台帳の行を足し、持ち主を本 spec にする。台帳の全部の行を書き換えるので、実装のウェーブを分ける。

## Requirements

### Requirement 1: 起きているゴースト全部へ知らせる

**Objective:** As a ゴーストの作者, I want デスクトップの変化が PC の様子のほかの変化と同じ決まりで届くこと, so that 同じ書き方で返事を用意できる

#### Acceptance Criteria

1. When Requirement 3〜5 の変化が起きた, the areka shall そのイベントを、起きているゴーストの全部（交代モードで隠れているゴーストを含む）へ、起きた順に 1 体につき 1 回ずつ送る
2. When SHIORI が GET のイベントに台本を返した, the areka shall マウスのイベントの返事と同じ決まりで再生する（台詞の最中なら今の台詞を置き換える）
3. When NOTIFY のイベントに SHIORI が台本を返した, the areka shall その台本を再生しない
4. While 隠れているゴーストの台本が順番待ちである、またはゴーストが起動・終了・切り替えの途中である, the areka shall `os-state-events` の要件 1.5・1.6 と同じ決まりで、そのゴーストへ起動の知らせのほかのイベントを送らず、送らなかったことを記録し、後から送り直さない（起動の知らせの後、起動が終わるまでに起きた変化も同じ）
5. If 1 体のゴーストへ送れなかった, then the areka shall 残りのゴーストへの送りを続ける
6. When 本書のイベントを受けたゴーストが `system.monitor.*` か `system.wallpaper.*` の値を読んだ, the areka shall その変化より前の値を返さない
7. The areka shall `OnDisplayChangeEx` の Reference1 以降、`OnDesktopWallpaperChange` のモニター番号、`system.monitor.index(ID)` の番号を、同じ並びにする

### Requirement 2: 重なった知らせを 1 回にまとめる

**Objective:** As a 利用者, I want 1 回の操作でゴーストが 1 回だけ反応すること, so that 同じ台詞をくり返し聞かずに済む

#### Acceptance Criteria

1. When モニターか壁紙についての OS の知らせが来た, the areka shall まとまりが終わってから値を読み、最後に知った値と違うときだけイベントを送る【仮 M9】
2. When まとまりの途中で値が変わり、終わりには最後に知った値へ戻っていた, the areka shall イベントを送らない
3. When 機器の検出のまとまりが終わる前に取り外しの知らせが来た、またはその逆が来た, the areka shall 前の種類のまとまりをそこで終わらせ、起きた順に両方のイベントを送る（2.6 の場合を除く）
4. When 起動した時点のモニターと壁紙の値を読んだ, the areka shall それを初めの値とし、起動の後に変化が無ければ起動の知らせのほかに本書のイベントを送らない
5. While `os-state-events` が復帰の種類（`normal` か `auto` か）を待っている, the areka shall 本書のイベントを待たせ、`OnSysResume` の後に、待った後の値で送る
6. When 同じ機器の取り外しと検出が 2.5 の待つ間に両方起き、待った後もその機器がつながっている, the areka shall その機器の `OnDeviceRemove` と `OnDeviceArrival` を送らない

### Requirement 3: モニターの構成

**Objective:** As a ゴーストの作者, I want モニターの解像度と並びが変わったことと変化後の値が届くこと, so that 立ち位置と台詞を新しい画面に合わせられる

#### Acceptance Criteria

1. When 主の画面の幅・高さ・色深度のどれかが変わった（主の画面が別のモニターへ移って値が変わった場合を含む）, the areka shall `OnDisplayChange` を GET で送る【仮 M2】
2. When 画面の値（モニターの数・矩形・色深度・主の画面か）のどれかが変わった, the areka shall `OnDisplayChangeEx` を GET・Reference0＝`update` で送る【仮 M2】
3. When 1 つの変化で両方のイベントが起きる, the areka shall 返事を待たずに `OnDisplayChange`、`OnDisplayChangeEx` の順に送り、両方が台本を返したら、後の台本で前の台本を置き換える【仮 M2】
4. When タスクバーの位置・大きさ・自動で隠す設定、作業領域、拡大率だけが変わり、画面の値が変わらなかった, the areka shall どちらのイベントも送らない【仮 M2】
5. The areka shall `OnDisplayChange` の Reference0 に主の画面の色深度、Reference1 に幅、Reference2 に高さを整数で入れる。幅と高さは拡大率で割らない実際の画素の数とする
6. The areka shall `OnDisplayChangeEx` の Reference1 以降に、モニター 1 台につき 1 つ、`左,上,右,下,色深度,主の画面か(0/1),タスクバーの位置,区切りの座標` を空白なしで入れる。座標は `system.monitor.index(ID).rect` と同じ系にする
7. The areka shall 区切りの座標に、タスクバーが下に在れば作業領域の下端、上なら上端、左なら左端、右なら右端の座標を入れる【仮 M3】
8. If モニターにタスクバーが無い、自動で隠れる、または位置が分からない, then the areka shall タスクバーの位置に `unknown`、区切りの座標に `0` を入れる【仮 M3】
9. If モニターを 1 台も読めない, then the areka shall イベントを送らず、最後に知った値を残し、次に読めた値と比べる
10. If 2 台以上のモニターのうち矩形を読めないものが 1 台でも在る, then the areka shall `OnDisplayChangeEx` を送らず、次に全部を読めたときに、最後に知った値と比べる。主の画面を読めていれば、`OnDisplayChange` は 3.1 のとおり送る
11. If 1 台のモニターの色深度だけを読めない, then the areka shall その欄を空にして、ほかの欄の数と順を変えずに送る

### Requirement 4: 機器の抜き差し

**Objective:** As a 利用者, I want USB の機器を挿したことと抜いたことにゴーストが反応すること, so that 機器の出来事をゴーストと分け合える

#### Acceptance Criteria

1. When USB の機器がつながったことを OS が知らせた, the areka shall まとまりが終わった後に `OnDeviceArrival` を GET で 1 回送る【仮 M4】
2. When USB の機器が外れたことを OS が知らせた（安全な取り外しと、そのまま抜いた場合の両方）, the areka shall まとまりが終わった後に `OnDeviceRemove` を GET で 1 回送る【仮 M4】
3. When 1 つのまとまりで 2 台以上の機器がつながった、または外れた, the areka shall 1 回のイベントの Reference0 から順に、1 台につき 1 つの Reference を入れる。1 台の機器の知らせが何回来ても、Reference は 1 つにする【仮 M4】
4. The areka shall 各 Reference に、タイプ・名前・製造者名・デバイスファイル名を、この順にバイト値 1 で区切って入れる【仮 M5】
5. If 4 つのうち取れない項目がある, then the areka shall その項目を空にして、区切りの数を変えずに送る
6. When 機器が外れた, the areka shall 同じ機器の `OnDeviceArrival` と同じ値を `OnDeviceRemove` に入れる。areka の起動の前からつながっていた機器も、起動の後に挿した機器と同じ項目を入れる
7. The areka shall USB でない機器（Bluetooth でつながる機器・ネットワークのドライブなど）と、つながったままの機器へのメモリカードやディスクの出し入れについて、本書のイベントを送らない。USB でつながる内蔵の機器は、外の機器と区別しない【仮 M4】
8. When areka が起動した, the areka shall すでにつながっている機器について `OnDeviceArrival` を送らない

### Requirement 5: 壁紙

**Objective:** As a ゴーストの作者, I want 壁紙が変わったこととそのきっかけが届くこと, so that 利用者が選んだ壁紙には感想を言い、自動の差し替えには黙っていられる

#### Acceptance Criteria

1. When 壁紙の値（主の画面かほかのモニターの画像・表示スタイル・背景色）のどれかが変わった, the areka shall 変わってから 10 秒以内に `OnDesktopWallpaperChange` を Reference0＝`update` で送る（2.5 で待たせる場合を除く）。変化は、窓に来る OS の知らせと、レジストリの書き換えの知らせのどちらからでも見つける【仮 M7】【仮 M8】
2. When 画像のパスの文字が同じまま、画像の中身が差し替わった, the areka shall 壁紙が変わったとして扱う。パスが同じでファイルの更新時刻か大きさが違うときは、中身を比べて決める【仮 M8】
3. When 変化の前も後もスライドショーが働いている, the areka shall Reference1 に `slideshow` を入れて NOTIFY で送る（利用者が「次のデスクトップの背景」を選んだ場合を含む）【仮 M6】
4. When 変化の前も後も Windows スポットライトの壁紙である, the areka shall Reference1 に `spotlight` を入れて NOTIFY で送る【仮 M6】
5. When テーマの切り替えと同じまとまりの中で壁紙が変わった, the areka shall 5.3・5.4 より先に当て、Reference1 に `theme` を入れて GET で送る【仮 M6】
6. If スライドショー・スポットライト・テーマのどれかの手がかりを読めず、読めた手がかりだけではきっかけが決まらない, then the areka shall Reference1 に `unknown` を入れて GET で送る【仮 M6】
7. When 5.3〜5.6 のどれにも当たらない, the areka shall Reference1 に `user` を入れて GET で送る（ほかのアプリが壁紙を替えた場合も見分けられず `user` になる）【仮 M6】
8. The areka shall Reference1 に `self` を入れない（areka に壁紙を替える機能が無いため）
9. The areka shall Reference2 に主の画面の今の画像のフルパス、Reference3 に直前のフルパス、Reference4 に表示スタイル、Reference5 に背景色を `R,G,B`（空白なし）で入れる。Reference2・4・5 は、同じ時点の `system.wallpaper.path`・`.fit`・`.color` と同じ値にする
10. The areka shall Reference6 以降に、モニター 1 台につき 1 つ、0 から始まるモニター番号・画像のフルパス・表示スタイルをバイト値 1 で区切って入れる。表示スタイルは全部 Reference4 と同じ値にする
11. If 背景が単色である、または画像のパスを取れない, then the areka shall その画像のパスを空にする
12. If モニターごとの画像を 1 台も読めない, then the areka shall Reference6 以降を付けずに送る
13. When モニターの数か並びだけが変わり、つながり続けているモニターの画像・表示スタイル・背景色が変わらなかった, the areka shall `OnDesktopWallpaperChange` を送らない。主の画面が移って Reference2 の値だけが変わった場合も同じ扱いとする
14. When 同じ壁紙を選び直しただけで、壁紙の値と画像の中身が変わらなかった（OS が同じ中身のファイルを書き直した場合を含む）, the areka shall `OnDesktopWallpaperChange` を送らない

### Requirement 6: 起動の知らせ

**Objective:** As a ゴーストの作者, I want 起動のときに今のモニターと壁紙の値が届くこと, so that 変化が起きる前から値を台詞に使える

#### Acceptance Criteria

1. When ゴーストの SHIORI が読み込まれた（`os-state-events` の要件 3.1 と同じ場面）, the areka shall 起動の `OnBatteryNotify` より後、起動の台詞を求めるイベントより前に、`OnDisplayChange`・`OnDisplayChangeEx`・`OnDesktopWallpaperChange` をこの順に NOTIFY でそのゴーストへ 1 回ずつ送る。SHIORI/2.x のゴーストへも送る【仮 M1】
2. The areka shall 起動の `OnDisplayChangeEx` と `OnDesktopWallpaperChange` の Reference0 に `init` を入れ、ほかの Reference を Requirement 3・5 と同じ形で入れる
3. The areka shall 起動の `OnDesktopWallpaperChange` の Reference1 に、スライドショーが働いていれば `slideshow`、スポットライトなら `spotlight`、ほかは `unknown` を入れ、Reference3 を空にする【仮 M6】
4. If 起動の途中に壁紙の値をまだ読み終えていない, then the areka shall 起動を待たせず、起動の手順が終わって値を読めた後に、`init` の `OnDesktopWallpaperChange` を NOTIFY でそのゴーストへ 1 回送る。そのゴーストが順番待ちか切り替えの途中なら、終わってから送る。値を読めない間は、`init` も `update` もそのゴーストへ送らない
5. If モニターの値を起動のときに読めない, then the areka shall 起動の `OnDisplayChange` と `OnDisplayChangeEx` を送らずに起動を続ける
6. When 起動の知らせを足した, the areka shall ほかの起動のイベントどうしの順と中身を変えない

### Requirement 7: 失敗したときと、負担

**Objective:** As a 利用者, I want 知らせや値を受け取れない PC でもゴーストがいつもどおり動くこと, so that この機能のために areka が止まったり重くなったりしない

#### Acceptance Criteria

1. If モニター・機器・壁紙のどれかの知らせを受けられない（登録の失敗、または知らせを受ける窓かスレッドの喪失）, then the areka shall どの種類がなぜ失敗したかを警告の記録に残し、メッセージボックスを出さず、残りの種類のイベントを送り続ける
2. When 失敗した種類の知らせを後から受けられるようになった, the areka shall その時点の値を初めの値とし、以後の変化から送る
3. If モニター・機器・壁紙の値を OS から取れない, then the areka shall 種類ごとに最初の 1 回だけ警告の記録を残す
4. The areka shall 本書のイベントを送ること・値を読むこと・返事を待つことを理由に、窓の描画・マウスとキーの応答・ほかのゴーストの台本の再生を止めない
5. The areka shall モニター・機器・壁紙の変化を OS の知らせをきっかけに見つけ、本書のイベントのために決まった間隔の調べを新しく足さない。レジストリの書き換えの知らせは、OS の知らせに数える
6. The areka shall 本書のために足す記録に、壁紙のパスと、機器の名前・デバイスファイル名を書かない（利用者のフォルダの名前と機器の製造番号を含みうるため）。全部のイベントに共通の、既定では出ない SHIORI の通信の記録は変えない
7. When 本書のイベントを送った, the areka shall 送ったことを詳しい記録（debug）にだけ残す
8. When areka が終わるとき, the areka shall OS に頼んだ知らせを全部取り消し、取り消しの途中であることを理由に終了を遅らせない。まとまりの終わりや復帰の種類を待っていたイベントは送らない
9. While Windows の終了・再起動・ログオフが決まった後である, the areka shall 本書のイベントを送らない

### Requirement 8: 仮の答えの測りと直し

**Objective:** As a areka の開発者, I want 仮の答えを SSP と実機で確かめてから値を決めること, so that 推測のままの値を正典の振る舞いとして公開しない

#### Acceptance Criteria

1. When 実装を始める, the 実装の担当者 shall 送る値と送る場面を作る前に M1〜M9 を測り、SSP と Windows の版・機器の種類・手順・結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す
3. If 測った値が正典の記述と違う, then the 実装の担当者 shall 値を決める前に開発者へ報告する
4. If 機材が無いなどの理由で測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わずに実装を進める
5. If SSP が知らせる機器の範囲（M4）・機器の「タイプ」の値（M5）・壁紙のきっかけの付け方（M6）・区切りの座標（M3）のどれかが仮の答えと違う, then the 実装の担当者 shall その部分を作る前に開発者へ報告し、進め方の決めを待つ
6. If 壁紙を替えても窓への知らせとレジストリの書き換えの知らせのどちらも来ない操作が在る（M8）, then the 実装の担当者 shall `OnDesktopWallpaperChange` を作る前に開発者へ報告し、残りの 4 つのイベントは進める

### Requirement 9: テストと台帳

**Objective:** As a areka の開発者, I want 送り方がテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria

1. The areka のテスト shall 本物のモニター・機器・壁紙・時計に頼らず、偽の知らせと偽の値と偽の時計で、Requirement 1〜7 の送る場面・送らない場面・順・Reference の値を確かめる
2. The areka のテスト shall モニターについて、主の画面だけの変化・ほかの画面だけの変化・数の増減・主の画面の入れ替え・タスクバーだけの変化・拡大率だけの変化・1 台も読めない間・1 台だけ読めない間を確かめる
3. The areka のテスト shall 機器について、1 台の知らせの重なり・2 台の同時・検出と取り外しの続き・起動の前からつながっていた機器の取り外し・取れない項目を確かめる
4. The areka のテスト shall 壁紙について、6 つのきっかけのうち `self` を除く 5 つと GET・NOTIFY の別・パスが同じ差し替え・単色・モニターごとに違う画像・選び直し・起動のときに読み終えていない場合を確かめる
5. The areka のテスト shall 起動の知らせを足した後も、ほかの起動のイベントどうしの順と中身が変わらないことを確かめる
6. When 実機の確かめを行う, the 開発者 shall 解像度の変更・モニターの抜き差し・タスクバーの自動で隠す設定・USB の機器の抜き差し・壁紙とテーマとスライドショーの切り替えを行い、検体の台詞と記録で届いたイベントを見る
7. When 実装を始めるとき, the 実装の担当者 shall 網羅台帳に在る本書のイベントの行の持ち主を本 spec にする（文書だけの段では台帳に触らない）
8. When 実装が終わった, the 網羅台帳 shall 本書のイベントの行に実装済みの状態と根拠を持つ。`OnDesktopWallpaperChange` の行がまだ無ければ、`ukadoc-catalog-refresh` への申し送りを残す
9. When 実装が終わった, the `doc/compat-architecture.md` §8 shall 正典が黙る点の決め（M1〜M9・まとめ方・寸法の単位・`self` を使わないこと）と根拠を持ち、SSP と違う所があれば違いも持つ
10. When 実装が終わった, the イベントの契約の一覧（`doc/shiori/fragments/events/27.os_state.toml`） shall 5 つのイベントの Reference を正典どおりに持ち、一覧の数を書いた所と食い違わない
