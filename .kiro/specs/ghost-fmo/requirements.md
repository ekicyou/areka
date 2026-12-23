# Requirements Document

## Project Description (Input)
**誰が困っているか**: 2 体以上のゴーストを並べる利用者、YAYA の標準のシステム辞書を使うゴーストの作者、FMO で起動中のゴーストを探す外のアプリの利用者。

**今の状況**: YAYA の標準のシステム辞書は、話しかける相手を FMO（起動中のゴーストの一覧を置く、アプリの間の共有メモリ）から選ぶ。areka は FMO を作らず、ゴーストに自分の窓の番号を知らせる `hwnd` も送らない。このため、クローディアのメニューから「他のゴーストと話す」を選んでも「誰もいませんわね。」で終わる見込みである。外のアプリからも areka のゴーストは見えない。

**何を変えるか**: areka が動いている間、起動中のゴーストの一覧を正典の形で `Sakura` と `SakuraUnicode` の FMO に載せる。各ゴーストには自分の窓の番号を `hwnd` で知らせる。SSP やほかの areka と同時に動いても、互いの行を壊さない。

## Introduction

例: 利用者がクローディアとポストを areka で起こす。クローディアの辞書は FMO を読み、自分の窓の番号の行を除いて、残った「ポスト」に話しかける。会話の往復は `ghost-communicate` が作った仕組みで進む。

FMO の行の例（`␁` はバイト値 1）:

```
areka_fmo_head_00004468_000f0dea.hwnd␁986602
areka_fmo_head_00004468_000f0dea.name␁Claudia
areka_fmo_head_00004468_000f0dea.ghostpath␁D:\areka\ghost\claudia\
```

### この文書で使う語

- **FMO**: 名前つきの共有メモリ。この文書では、正典の決まりで起動中のゴーストの一覧を置くものを指す。
- **1 組**: ゴースト 1 体分の行のまとまり。同じ識別 ID で始まる。
- **自分の組**・**よその組**: この areka のプロセスが書いた組と、それ以外（SSP・ほかの areka・ほかのアプリ）が書いた組。
- **排他の鍵**: FMO を読み書きする前に所有権を取る、正典の「FMO用Mutex」。
- **窓の番号**: ウインドウハンドル（HWND）の値。
- **起きているゴースト**・**隠れているゴースト**・**本体側名**・**ゴースト名**: `.kiro/specs/ghost-communicate/requirements.md` の「この文書で使う語」と同じ。
- **相方側**: スコープ 1（`\1`）。
- **消えている**: 台本の `\s[-1]` などで、そのスコープのサーフェスが出ていないこと。交代モードで隠れているゴーストは、サーフェスを持ったまま窓だけが隠れているので、ここには入らない。
- **`hwnd` を伝え終える**: 今読み込んでいる SHIORI が、通知 `hwnd` を受け取って答えを返すこと。

### 正典（2026-12-23 に ukadoc と SSP ヘルプを引いた）

| 番号 | 項目 | 書かれていること |
|---|---|---|
| 正典 1 | [FMO](https://ukatech.shillest.net/ukadoc-spec/spec_fmo_mutex.html#fmo) の名前と文字コード | `Sakura`＝「OS依存、日本語OS上はShift JIS」、`SakuraUnicode`＝「UTF-8固定」 |
| 正典 2 | 同じ頁の大きさ | 最初の 4 バイトは「FMO自体の確保サイズを示す固定値」。リトルエンディアンで `0x00010000`（64KB） |
| 正典 3 | 同じ頁の本体と終端 | 「(32バイトの識別ID).(キー名)[\1]値[\r\n]」のくり返し。終端はバイト値 0。本体は最大 65531 バイト。「サイズを超えそうな場合は1組分のデータを丸々書き込まないようにするのが望ましく」 |
| 正典 4 | 同じ頁の識別 ID | 「少なくともFMO内では他と重複しない文字列」「互換性のため32バイト固定長とすべき」 |
| 正典 5 | 同じ頁のキー | `path`・`hwnd`・`name`・`keroname`・`sakura.surface`・`kero.surface` と、SSP の拡張の `kerohwnd`・`hwndlist`・`ghostpath`・`fullname`・`modulestate` |
| 正典 6 | [FMO用Mutex](https://ukatech.shillest.net/ukadoc-spec/spec_fmo_mutex.html#fmo-mutex) | 名前は「FMO名+"FMO"」。「読み書きを行う際は、必ず…所有権を取得し、終わったら…開放してください」。「Mutexの取得に失敗してもエラーにはしないでください」。「INFINITEで待機すると永遠に待ち続けてGUIが止まる」。ベースウェアは取っ手を「開放せず持ち続けること」 |
| 正典 7 | [Mutex](https://ukatech.shillest.net/ukadoc-spec/spec_fmo_mutex.html#mutex) | ベースウェアが起動中であることを示すため、SSP は `ssp`、materia と CROW は `sakura` を持つ |
| 正典 8 | [`hwnd`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#hwnd)［NOTIFY］ | Reference0＝「ゴーストのhwnd。バイト値１区切りで各スコープ。」、Reference1＝「バルーンのhwnd。バイト値１区切りで各スコープ。」 |
| 正典 9 | [Direct SSTP](https://ukatech.shillest.net/ukadoc-spec/spec_sstp.html#direct) | 送り先は「通信先ゴーストのHWND FMOから取得」 |
| 正典 10 | [SSP ヘルプ「起動オプション一覧」](https://ukatech.shillest.net/ukadoc-ssp/functions/option/) の `--fmo-name`（旧 `/f`） | 「書き込むFMO名を強制的に指定したものに変更する。」 |
| 正典 11 | [`updatefmobutton.caption`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#updatefmobutton.caption) | SSP のメニューの項目「FMOの整理／更新」の名称 |

正典は、2 つのベースウェアが同じ FMO を分け合うときの書き方・`hwnd` を送る時点・窓が無いスコープの値・隠れているときのサーフェスの番号・`--fmo-name` のときの UTF-8 の側の名前を書いていない。

### SSP の記録（リポジトリに在るもの）

- ゴーストの読み直しでは `uniqueid` の後に `hwnd` が来て、窓を作り直したので値が変わった。SHIORI だけの読み直しでは、同じ値の `hwnd` がもう一度来た。シェル・バルーン・descript の読み直しでは来なかった（`.kiro/specs/completed/areka-P0-mcp-reload/research.md` 10.2）。
- SHIORI/2.x の相手へは、`hwnd` をほかの通知と同じ `GET Sentence SHIORI/2.2` で送った（`.kiro/specs/completed/shiori2-protocol/research.md` 10.2）。areka も通知をこの形で送る。

**SSP の FMO の中身と書き直しの時点は、リポジトリのどこにも記録が無い。**この環境は Linux なので、SSP も areka も動かして確かめていない。

### 検体の辞書を読んで分かったこと

`vendors/sample_ghost/` の `.nar` を展開して読んだ。動かしてはいない。クローディア（`claudia`）と紺野ややめ（`konnoyayame`）は `dic/system/yaya_base/`、えみり（`emily4`）は `system/` に、同じ系統のシステム辞書を持つ。クローディアの辞書の `SHIORI3FW.RefreshFMOTable`（`optional.dic`）と `SHIORI3EV.On_hwnd`（`shiori3.dic`）から、次のことが分かる。

- 相手の一覧は、`hwnd` の値が `SHIORI3FW.HWnd[0]`（通知 `hwnd` の Reference0 の先頭・初期値 0）と同じ組を除いて作る。**`hwnd` の通知が無いと、自分自身を相手に選びうる。**
- **FMO の中身が前に読んだときと同じなら、一覧を作り直さない。**`hwnd` が届く前に読んだ一覧に自分が入ると、FMO の中身が変わるまで残る。
- 識別 ID に `SSTPVIEWER-`・`ssp_fmo_header_dummyentry`・`SSSB` を含む組は、ゴーストでないとみなして捨てる。識別 ID は最初の `.` までと読む。
- 最後の行にも CR+LF が在る前提で行を数える。
- `hwnd` の Reference は、バイト値 1 か `,` で割って整数に直す。0 は「窓が無い」と読む。

### 決めたこと（2026-12-23 の要件の話し合い）

開発者の指示（子の議題は、3 つの条件に当たらなければ普通に承認する）に基づき、親セッションが推奨どおりに承認した。案 2 は、親が開発者に尋ねて承認を得た。

| 番号 | 案 | 理由 | 使う要件 |
|---|---|---|---|
| 案 1 | SSP やほかの areka と同じ名前の FMO を分け合う。書くときは今の中身を読み、自分の組だけを入れ替え、よその組はそのまま残す | 識別 ID の決まり（正典 4）は、複数の書き手を前提にしている。丸ごと書くと相手の一覧を消す | 3.1〜3.5 |
| 案 2 | areka が Direct SSTP を受けられなくても、FMO に載せる。areka の窓は届いたメッセージに答えずすぐ戻るので、送り手は「返事が無い」と扱う。Direct SSTP の受け口と、SSP のゴーストへの送信は、一緒に起票した `direct-sstp` へ渡す | 載せないとこの spec の目的が果たせない。SSTP の読み書きは `sstp-receive` が作るので、その後でないと書けない | 1.1・Out of scope |
| 案 3 | `--fmo-name` に対応する。完了 spec `areka-P0-startup-options-core` の要件 1.6（受けて記録だけ）を、この 1 つについて改める。設定の画面の項目（`doc/settings-map.md` の N63）は足さない。完了 spec の文書は直さず、改めたことを本書と `doc/COMPAT_ARCHITECTURE.md` に書く | 対応しなかったのは FMO が無かったためである。別の名前で動かせると、試しの areka が利用者の一覧に混ざらない | 6 |
| 案 4 | サーフェスの番号は変わるたびに書く。続けて変わったら最新だけを書く | 正典 5 の「現在表示している」に合う。FMO の中身が変わるので、YAYA の辞書の古い一覧も作り直される | 2.4 |
| 案 5 | 正典 7 の `ssp` と `sakura` は作らない | どちらも別のベースウェアの名前で、持つと SSP だと名乗ることになる。SSP の二重起動の確かめに当たるおそれもある。N63 で「見せかけを持たない」と決めた。作らない理由を `doc/COMPAT_ARCHITECTURE.md` に書く | Out of scope |
| 案 6 | `path` と `ghostpath` に、SSP と同じくフルパスを載せる | 読めるのは同じ PC の同じログオンの画面のアプリである。検体の辞書と外のアプリが読む値でもある | 2.2 |
| 案 7 | `hwnd` は、SHIORI を読み込むたびに窓ができた後で 1 度と、窓の番号の組が変わるたびに送る。無い窓は 0 にする | SSP の記録と、検体の辞書の読み方に合う | 5 |
| 案 8 | 正典 5 の 11 のキーを全部書く。相方側の無いゴーストと消えている側の値は、要件 2 の表のとおりにする | 外のアプリがどのキーを読むか分からない | 2 |
| 案 9 | 組は、本体側の窓ができて `hwnd` を伝え終えてから、ゴーストが終わるまで載せる。隠れているゴーストと、起動の台詞の途中のゴーストも載せる。本体側名の無いゴーストは、`otherghostname` と同じく載せない | 先に載せると、検体の辞書が自分入りの一覧を覚える。名前の空いた組を載せると、辞書が空の名前を相手に選びうる | 1.2〜1.6・5.4 |
| 案 10 | 入りきらないゴーストは、組を丸ごと書かない。2 つの FMO は別々に数える | 正典 3 | 4.1・4.2 |
| 案 11 | 今の中身が正典の形として読めないときは、書かずに記録する | 相手の一覧を消すおそれがある | 3.6 |
| 案 12 | 「FMOの整理／更新」のメニュー項目は作らない。残った組の片付けは自動で行う。`updatefmobutton.caption` の台帳には、項目が無い理由を書く | この項目で利用者がすることを、areka が自分で済ませる | 3.5・Out of scope |
| 案 13 | 自分の組をよそに消されたときは、書き戻す。いつ気づくか（次に書く時か、数秒おきの読み直しか）は、測りの 2 で決める | FMO が消されても OS は知らせない。SSP がよその組を残すなら、読み直しは要らない | 3.7 |
| 案 14 | `hwnd` は、起動の台本を求めるイベントの後に届く | 窓は起動の途中か後にできる。SSP は起動の通知の並びの中で送るので、この差を `doc/COMPAT_ARCHITECTURE.md` に書く | 5.1・5.5 |

### 確かめていない事

どれも Windows と SSP が要る。測ることを実装の最初に置く（要件 8.3）。

1. SSP の FMO の全文（キーの順・相方側の無いゴースト・隠れている側・本体側名の無いゴースト・`path` の値・`hwndlist` の中身）。
2. SSP が、よその組を残して書くか。終わるときに、よその組と FMO をどう残すか。
3. SSP が `hwnd` を起動のどこで送り、窓の無いスコープに何を書くか。シェルの切り替えと、スコープが増えたときに送るか。
4. `--fmo-name` のときの、UTF-8 の側と排他の鍵の名前。
5. SSP がサーフェスの番号を書き直す時点。
6. YAYA の `READFMO` が、areka の書いた FMO を helper（32bit）のプロセスから読めるか。
7. SSP を管理者として動かしたとき、ふつうの権限の areka が FMO を開けるか。
8. SSP が FMO の有無を二重起動の判定に使い、areka が動いている間に起動できなくならないか。
9. 後から起きた SSP が、在る FMO の中身を空に戻すか。
10. YAYA が自分の窓へ Direct SSTP を送ったときの待つ長さと、答えない窓だったときの値。

2・8・9 で、SSP と areka が同じ FMO を分け合えないと分かったときは、方法が変わるので、開発者に報告してから進める。

## Boundary Context

- **In scope**:
  - `Sakura` と `SakuraUnicode` の FMO と排他の鍵を持つこと・書くこと・片付けること。
  - 通知 `hwnd`。
  - 起動オプション `--fmo-name`。
  - 決定論のテスト・SSP の測り・クローディアから話しかける実機の確かめ・SSP と同時に動かす実機の確かめ。
  - 網羅台帳の `spec_fmo_mutex` の 6 行・`hwnd`・`updatefmobutton.caption`、`doc/COMPAT_ARCHITECTURE.md`、`dist/README.txt` と `doc/settings-map.md` の `--fmo-name` の行。
- **Out of scope**:
  - Direct SSTP の受け取りと、SSP のゴーストへの話しかけ（案 2。`direct-sstp`）。
  - SSTP の受け口（`sstp-receive`）。
  - `ssp`・`sakura` という名前の Mutex（案 5）。
  - 「FMOの整理／更新」のメニュー項目（案 12）と、FMO の名前を変える設定の項目（N63）。
  - FMO を読んで、ほかのベースウェアのゴーストを areka の働きに使うこと（`activeghostlist` は `property-catalog-lists`）。
  - `modulestate` の MAKOTO の分（`makoto-dll-host`）。
- **Adjacent expectations**:
  - `ghost-communicate`: 会話の往復と、起きているゴーストの顔ぶれの変化の知らせを作る。本 spec はその知らせを使い、FMO と `otherghostname` の顔ぶれを合わせる。SSP のゴーストの名前が宛先になったときは、同 spec の決まりのとおり、相手が居ないと記録される。
  - `currentghost-property-others`: 今のサーフェスの表を作る。本 spec の番号はこれを読む。
  - `makoto-dll-host`: MAKOTO を読み込んだら、`modulestate` に自分の語を足す。
  - `double-boot-guard`: 見張りの名前は同 spec のもので、FMO とは分ける。記憶の置き場が違う areka は同時に動くので、FMO を分け合う相手になる。
  - `direct-sstp`: 受け口ができるまで、SSP のゴーストからの話しかけは届かない。
  - `sstp-receive`・`property-ipc-transport`: `hwnd` を知った SHIORI は、自分の窓へ Direct SSTP を送りうる。受け口ができるまで返事は無い。
  - `ghost-uuid`: 識別 ID は UUID にしない。
  - このウェーブは文書だけを変える。台帳と `doc/`・`dist/` の更新は実装のときに行う。

## 実装を始める条件

- `ghost-communicate` の実装が `main` に入っていること。同 spec が待つ `currentghost-property-others` も含む。
- kanade の進行に触るほかの spec、`crates/areka/src/cli/parse.rs` に触るほかの spec（`double-boot-guard`・`ghost-uuid`）とは同時に実装しない。

## Requirements

### Requirement 1: 起動中のゴーストを一覧に載せる
**Objective:** As a ゴーストの作者, I want areka のゴーストが FMO に載ってほしい, so that YAYA の辞書や外のアプリが、隣に居るゴーストを見つけられる

#### Acceptance Criteria
1. While areka がゴーストを出して動いている, the areka shall 正典の形の FMO を `Sakura` と `SakuraUnicode` の 2 つの名前で持つ。
2. When ゴーストの本体側の窓ができ、`hwnd` を伝え終える, the areka shall そのゴーストの組を 2 つの FMO に足す。
3. While ゴーストが起きていて、`hwnd` を伝え終えている, the areka shall 起動の台詞の途中でも、交代モードや台本で隠れていても、そのゴーストの組を載せておく。
4. When ゴーストが 1 体だけ終わる, the areka shall そのゴーストの組を 2 つの FMO から消し、ほかのゴーストの組を残す。
5. When ゴーストが別のゴーストに切り替わる, the areka shall 前のゴーストの組を消し、新しいゴーストの組を足す。
6. The areka shall FMO に載せるゴーストを、`otherghostname` で知らせる顔ぶれと食い違わせない。本体側名の無いゴーストは、どちらにも載せない。ただし、`hwnd` を伝え終える前のゴーストは、FMO には載せない。
7. When areka がふつうに終わるか、「すべて終了」か、OS のセッションの終了で終わる, the areka shall 自分の組をすべて消す。決めた時間のうちに消せなければ、記録して終わる。
8. When `--option readonly` で起動する, the areka shall ふつうの起動と同じに FMO を書く。`--help` と `--offline-dump` では FMO を作らない。

### Requirement 2: 1 組の中身
**Objective:** As a FMO を読むアプリや辞書の作者, I want SSP と同じキーと書き方で読みたい, so that SSP のために書いた読み方がそのまま使える

#### Acceptance Criteria
1. The areka shall 1 行を「識別 ID・`.`・キー・バイト値 1・値・CR+LF」とし、1 組の行を続けて並べ、最後の行の後をバイト値 0 で終える。
2. The areka shall 1 組に、次の表の 11 のキーを書く。

   | キー | 値 | 値が無いとき |
   |---|---|---|
   | `path` | areka の実行ファイルが在るフォルダのフルパス（末尾は `\`） | — |
   | `hwnd`・`kerohwnd` | 本体側・相方側のキャラクターの窓の番号（10 進） | `kerohwnd` は 0 |
   | `name`・`keroname` | descript の `sakura.name`・`kero.name` | 空 |
   | `sakura.surface`・`kero.surface` | 今出ているサーフェスの番号（10 進） | -1（消えている・まだ出していない・スコープが無い）。交代モードで隠れているゴーストは、持っている番号を書く |
   | `hwndlist` | 今ある全スコープのキャラクターとバルーンの窓の番号（`,` 区切り） | — |
   | `ghostpath` | ゴーストのフォルダのフルパス（末尾は `\`） | — |
   | `fullname` | descript の `name` | 空 |
   | `modulestate` | SHIORI を読み込んでいれば `shiori:running` | 空 |

3. The areka shall 識別 ID を 32 バイトの ASCII の文字列にし、`.` と、検体の辞書がゴーストでないとみなす語を含めず、同じ FMO のほかの組と重ねない。
4. When 載せている値（名前・サーフェスの番号・窓の番号・SHIORI の状態）が変わる, the areka shall 2 つの FMO の自分の組を新しい値に書き直す。続けて変わったときは、途中の値を省いて最新の値だけを書いてよい（案 4）。
5. If 値に CR・LF・NUL・バイト値 1 が入っている, then the areka shall それを取り除いて書く。
6. The areka shall `SakuraUnicode` を UTF-8 で、`Sakura` を OS の既定の文字コードで書き、`Sakura` で表せない文字は代わりの文字に置き換える。

### Requirement 3: よそと分け合う
**Objective:** As a SSP と areka を同時に動かす利用者, I want どちらの一覧も壊れないでほしい, so that 両方のゴーストと、いつもの外のアプリを使い続けられる

#### Acceptance Criteria
1. When areka が FMO を書く, the areka shall 書く前に排他の鍵（FMO の名前に `FMO` を付けた名前）の所有権を取り、書き終えたら放す。
2. When 同じ名前の FMO によその組が在る, the areka shall その組の内容と並びを変えずに残し、自分の組だけを入れ替える。
3. If 排他の鍵を決めた時間のうちに取れない, then the areka shall その回は書かず、記録を残し、後でもう一度書く。持ち主が放さずに終わった鍵は、取れたとみなす。
4. While FMO の書き込みか、排他の鍵の待ちが続いている, the areka shall ゴーストの描画・入力・台詞を止めない。
5. When areka が FMO を書く時に、もう動いていない areka が残した組が在る, the areka shall その組を消す。
6. If 今の中身が正典の形として読めない（大きさの欄が違う・終端が無い）, then the areka shall 中身を変えず、記録を残し、次に書く時にもう一度確かめる（案 11）。まだ何も書かれていない（全部 0 の）FMO は、空の一覧とみなして書く。
7. When SSP を先に、または後に起こし、どちらかを先に終える, the areka shall SSP の組を消さず、自分の組が消えていれば書き戻す（案 13）。

### Requirement 4: 入りきらないとき・使えないとき
**Objective:** As a areka の利用者, I want FMO の都合でゴーストが止まらないでほしい, so that FMO を使わないゴーストの動きが今と変わらない

#### Acceptance Criteria
1. If ある 1 体の組を足すと本体が 65531 バイトを超える, then the areka shall その 1 体の組を丸ごと書かず、入るほかの組は書く。
2. The areka shall 入るかどうかを、`Sakura` と `SakuraUnicode` で別々に決める。
3. If FMO か排他の鍵を作れないか開けない, then the areka shall 理由を記録し、起動とゴーストの動きを続け、画面で知らせない。
4. If 2 つの FMO の片方だけが使えない, then the areka shall 使える方だけを書く。

### Requirement 5: 自分の窓の番号を知らせる（`hwnd`）
**Objective:** As a ゴーストの作者, I want 自分の窓の番号を SHIORI で受けたい, so that 辞書が、一覧の中の自分を見分けられる

#### Acceptance Criteria
1. When SHIORI が読み込まれ、ゴーストの窓ができている, the areka shall [NOTIFY] `hwnd` を 1 度送る。SHIORI だけを読み直したときも、同じ番号をもう一度送る。
2. When スコープの増減（シェルの切り替えで増減する場合を含む）などで、窓の番号の組が変わる, the areka shall 新しい組で `hwnd` を送る。
3. The areka shall Reference0 にキャラクターの窓、Reference1 にバルーンの窓の番号を、スコープ 0 から順に 10 進で、バイト値 1 で区切って書き、窓の無いスコープを 0 とする。
4. When 窓の番号が新しくできるか変わるか、SHIORI が読み直される, the areka shall そのゴーストの組を、`hwnd` を伝え終えてから、前と違う中身で FMO に書く。SHIORI を読み直す間は組を外しておく。
5. While ゴーストが通知を受けられない（起動・切り替え・終了の途中）, the areka shall 最新の番号だけを覚え、受けられるようになったときに 1 度送る。受けられないまま終わるときは送らない（5.9 を除く）。
6. The areka shall `hwnd` への応答の台本を再生しない。
7. The areka shall `hwnd` を、隠れているゴーストと SHIORI/2.x のゴーストにも送る。
8. The areka shall `hwnd` を足すほかは、起動と終了のイベントの順と中身を今と変えない。
9. When OS のセッションの終了で終わる, the areka shall 終了の通知より前に、`hwnd` を伝え終えたゴーストへ、番号をすべて 0 にした `hwnd` を 1 度送る。SHIORI が自分の窓へ送って互いに待ち、ほかのゴーストが記憶を書けなくなることを防ぐ。

### Requirement 6: FMO の名前を変える起動オプション
**Objective:** As a 試しの areka を立てる開発者や作者, I want FMO の名前を変えて起動したい, so that ふだんの一覧に混ぜずに試せる

#### Acceptance Criteria
1. When `--fmo-name <名前>` か短い形 `/f <名前>` を付けて起動する, the areka shall `Sakura` の代わりに指定の名前、`SakuraUnicode` の代わりに指定の名前へ `Unicode` を付けた名前で FMO を持ち、もとの 2 つの名前の FMO には書かない（UTF-8 の側の名前は確かめていない事 4）。
2. When `--fmo-name` が使われる, the areka shall 排他の鍵の名前も指定の名前から作る。
3. If 値が空か、`\` を含むか、長すぎて名前にできない, then the areka shall 指定を無視して記録し、もとの名前で動く。形は正しいが OS が断った名前のときは、もとの名前へ戻さず、要件 4.3 のとおりにする。
4. The areka shall `--fmo-name` を、対応しない起動オプションの記録から外す。

### Requirement 7: 記録
**Objective:** As a 問い合わせを受ける開発者, I want FMO に何が載ったかをログで知りたい, so that 「見つけてもらえない」理由を見分けられる

#### Acceptance Criteria
1. When areka が FMO を使い始める, the areka shall 名前・新しく作ったか在ったものを開いたか・使えなかった理由を、FMO ごとに 1 件残す。
2. When FMO に載る自分のゴーストの顔ぶれか窓の番号が変わる, the areka shall 載せたゴーストの名前と識別 ID を 1 件残す。サーフェスの番号だけの変化は、ふだんの記録に残さない。
3. If ゴーストが入りきらないか、排他の鍵を取れないか、中身を読めない, then the areka shall FMO の名前と理由を残し、同じ理由が続く間はくり返さない。
4. When もう動いていない areka の組を消す, the areka shall 消した組の数を残す。

### Requirement 8: 確かめと文書
**Objective:** As a areka の開発者, I want 測った結果と決定論のテストで動きを確かめたい, so that SSP が無くても壊れたことに気づける

#### Acceptance Criteria
1. The areka shall 組の書き方・よその組を残す入れ替え・大きさの上限・読めない中身・識別 ID・値の掃除を、共有メモリを使わない決定論のテストで確かめる。`Sakura` で表せない文字の置き換えは、OS の変換を使うテストで確かめる。排他の鍵が取れない・片方の FMO だけが使えない・残った組を片付ける場合は、OS の代わりの部品を使って確かめる。
2. The areka shall `hwnd` を送る時点と順（要件 5.1〜5.5・5.9。SHIORI だけの読み直しで、`hwnd` の答えの前に組が載らないことを含む）を、偽の SHIORI の決定論のテストで確かめる。
3. When 実装を始める, the 開発者 shall 「確かめていない事」の 1〜10 を実機で測って `research.md` に書き、仮の答えと違えば要件と設計を先に直す。
4. When 実装が済む, the 開発者 shall クローディアともう 1 体を areka に出し、クローディアのメニューの「他のゴーストと話す」から会話が往復することを実機で確かめる。
5. When 実装が済む, the 開発者 shall SSP と areka を両方の順で起こし、両方の順で終え、どの時点でも残った側の組が在ることを実機で確かめる。
6. When 本物の areka を起こす自動テストか計測の道具（今在るものを含む）が走る, the テスト shall `--fmo-name` で別の名前を使い、利用者の FMO に書かない。
7. When 実装が済む, the 開発者 shall 網羅台帳の `spec_fmo_mutex` の 6 行・`hwnd`・`updatefmobutton.caption` と、`dist/README.txt`・`doc/settings-map.md` を直し、`doc/COMPAT_ARCHITECTURE.md` に、`ssp`・`sakura` の Mutex を作らない理由・`--fmo-name` に対応すると改めたこと・`hwnd` が届く時点の SSP との差を書く。
