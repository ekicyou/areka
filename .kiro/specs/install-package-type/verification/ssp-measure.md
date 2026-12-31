# パッケージの書庫の SSP での測りの記録

要件 8.1 の測りの準備と結果。`<w>` はワークツリーの根、`<m>` は git の外の `<w>\target\ssp-measure` を指す。時刻はすべて日本時間。

## 1. 測りの条件

| 項目 | 値 |
|---|---|
| SSP | `ssp.exe` 2.9.53。普段使いの SSP の写しを `<m>\template\ssp` に作り、1 本測るごとに `<m>\runs\<場面>\ssp` へ写して使う。普段使いの SSP には書き込まず、SSTP も送らない |
| 写した物 | `ssp.exe`・`data`（下の 2 つと `profile` を除く）・バルーン `ssp`・記録用のゴースト。`data\SSPH.exe` は、本体更新の展開と時計の書き換えをさせないために写さない。`data\runonce_config.txt` は、自動更新を有効にする初期設定なので写さない |
| 設定 | `data\profile\app.dat` を測るたびに書く。本体・言語・ゴーストの自動更新と時計合わせは切り、前回のゴーストは記録用のゴーストにする |
| 起動の引数 | `--option bootunlock,standalone --sstp-listen <9911 からの番号> --fmo-name SspMeasure<番号>`。関連付けから開く場合は、これに `--install <書庫>` を足す |
| 書庫の渡し方 | 起動した後に入れる場面は、写しの SSP の SSTP で記録用のゴーストへ `\![execute,install,path,<書庫のフルパス>]` を渡し、ゴーストの台本として再生させる（2 節の `OnMeasureScript`）。起動の途中に入れる場面は、`ssp.exe` の隣に `initial_install.nar` を置くか、`--install` で渡す |
| 関連付けの代わり | `.nar` を SSP に関連付けるとレジストリが書き換わるので、関連付けはしない。起動オプション `--install` を付けて `ssp.exe` を起こす |

## 2. 記録用のゴースト

検体 `vendors/sample_ghost/emo2.nar` の写しから作った（`<m>\template\ssp\ghost\recorder`）。

- フォルダ名は `recorder`、`name` は `記録ゴースト`、`sakura.name` は `記録`、`kero.name` は `相方`。
- 台詞の辞書とスクリプトは外した。SSP のイベントには台本を返さず、`204 No Content` で答える。測りの道具が送る `OnMeasureScript` にだけ、Reference0 の台本をそのまま返す。
- pasta が自分で書く `pasta.log` には、台本を返した要求しか残らない。そこで `ghost\master\scripts\main.lua` を足し、要求を受けるたびにメソッド・ID・全部の Reference を、答えるたびに状態の行と台本を、`ghost\master\profile\pasta\logs\pasta.log` へ書かせる。区切りのバイト値 1 もそのまま残る。
- SSP を起こす前に、32 ビットの PowerShell から `pasta.dll` を読み込み、`OnBoot` とインストール・利用条件のイベントの 10 件を送った。10 件とも、送った順に ID と Reference がファイルに出て、答えは全部 `204 No Content` だった。`OnMeasureScript` には、送った台本が `200 OK` で返った。
- `pasta.log` には、利用者の名前や IP アドレスを載せたイベントもそのまま残る。測りの道具が書き出す `events.txt` では、この 2 件（`OnNotifyUserInfo`・`OnNetworkStatusChange`）の値を写さない。

`bootghost` の書庫に入れた 3 体も、同じ仕掛けを持つ。どのゴーストが起きたかは、起動のイベントがどのゴーストのファイルに出たかで見分ける。

## 3. 書庫と見る事

| 行 | 書庫 | 場面（`run.py` の名前） | 見る事 |
|---|---|---|---|
| 1 順 | `order` | `order` | 入れる順、`OnInstallBegin` と完了の回数、Reference、識別子 `package` が出るか。フォルダ名の順なら A → バルーン B → C、目次の順なら C → バルーン B → A になる |
| 2 断り | `refused-head`・`refused-middle`・`refused-tail` | 書庫と同じ名前の 3 つ | 残りの 2 体が入るか、先に入った中身が残るか、`OnInstallCompleteEx` が出るか。断られるのは、居ないゴースト `いないひと` を `accept` に書いたシェル |
| 3 書き込みの失敗 | `write-fail` | `write-fail` | 2 体目の途中で失敗したとき、1 体目が残るか、3 体目が入るか、2 体目の入れ先が元へ戻るか。入れ先 `ghost\pk_wf_2` に前からゴーストを置き、`ghost\master\locked.txt` を測りの道具が共有なしで開いておく |
| 4 入れ子 | `nested` | `nested` | 内側の `inner_ghost` が入るか、残りの 2 体が入るか |
| 4 `install.txt` の無いフォルダ | `no-install-txt` | `no-install-txt` | `2_plain` と最上位の `top.txt` の扱い、残りの 2 体が入るか、失敗のイベントが出るか |
| 4 同じ置き場 | `same-place` | `same-place` | `ghost\pk_same` にどちらの中身が残るか、`only1.txt` と `only2.txt` のどちらが在るか、完了のイベントに 2 件載るか |
| 5 利用条件 | `terms` | `terms-accept`・`terms-decline-top`・`terms-decline-second` | 画面が出る回数と、どの `terms.txt` か、`OnGhostTermsAccept`・`OnGhostTermsDecline` の回数。順に、全部受諾・最初の画面で拒否・受諾の次に拒否（その後は受諾） |
| 6 束の中への `accept` | `accept-inside` | `accept-inside` | 同じ束で先に入る `束の中A` を `accept` に書いたシェルが入るか |
| 7 `bootghost` | `bootghost-folder`・`bootghost-directory` | 書庫の名前に `-initial`（`initial_install.nar`）か `-option`（`--install`）を付けた 4 つ | どちらの値で `起こすゴースト` が起きるか。`bootghost` の値は、前の書庫が中身のフォルダ名 `2_bootfolder`、後の書庫が `directory` の `pk_boot_dir`。外れれば前回のゴースト `recorder` などが起きる |
| 8 一部だけ入る `initial_install.nar` | `initial-partial` | `initial-partial` | `initial_install.nar` が消えるか、利用条件の画面が最上位と 1 体目で出るか（出たら受諾する） |

どの場面も `python <m>\run.py <場面>` で測る。`row1`〜`row8` で行ごと、`all` で全部をまとめて測れる（同時に 4 本まで）。1 本ごとに `<m>\runs\<場面>\result.txt` へ、次の物が出る。

- 届いたイベント・開いた画面・画面への答えを、時刻の順に並べた表（毎秒のイベントと、起動のときの状態の知らせは省く。省かない物は隣の `events.txt`）
- 入った物の置き場と、できた順
- 消えたファイル、書庫と `initial_install.nar` が残っているか
- SSP の記録（状態・エラー・更新・通信・台本）

上書きを尋ねる画面には「はい」、利用条件の画面には場面ごとの答えを、画面のボタンへの通知で返す。ほかの画面は答えずに残し、`UNKNOWN DIALOG` と書く。

## 4. 書庫の作り

- どれも通常の zip で、`<m>\build.py` が作る。フォルダだけのエントリは入れず、パスの区切りは `/`、`install.txt` は UTF-8、改行は CRLF。
- 中身の直下には `mark.txt` を置き、書庫と中身のフォルダの名前を書いた。入った後の置き場と、中身との対応を見るためのもので、`2_plain` にも置いた。`nested` の `2_nested` では、内側の `inner_ghost` に置いた。
- ゴーストの中身は `install.txt`・`mark.txt`・`ghost/master/descript.txt`・`shell/master/`（単色の絵 2 枚と `descript.txt`）だけの小さな物。`sakura.name` は `accept-inside` の 1 体目が `束の中A` で、ほかも書庫の中で重ならない。
- バルーンの中身は `vendors/sample_ghost/areka-balloon.nar` の写しで、名前と置き場だけを替えた。
- 下の「目次の順」は、最上位のファイルとフォルダが目次に初めて出る順。

### `order.nar`

- 目次の順（最上位）: `install.txt` → `c_ghost/` → `b_balloon/` → `a_ghost/`
- 36 ファイル・16,484 バイト・sha256 `07240a83b5741b945ad446dc9ac44f053fc8cebc25b5c0c9377da051594a76cc`

```text
[install.txt]
charset,UTF-8
type,package
name,順のたば

[c_ghost/install.txt]
charset,UTF-8
type,ghost
name,順ゴーストC
directory,pk_order_c

[b_balloon/install.txt]
charset,UTF-8
type,balloon
name,順バルーンB
directory,pk_order_b

[a_ghost/install.txt]
charset,UTF-8
type,ghost
name,順ゴーストA
directory,pk_order_a
```

### `refused-head.nar`

- 目次の順（最上位）: `install.txt` → `1_refused/` → `2_ghost/` → `3_ghost/`
- 18 ファイル・3,635 バイト・sha256 `fdc71c27e83e221e0036cc0465a75a7fa1b9ef55ec8f0e2068cf1778937453c8`

```text
[install.txt]
charset,UTF-8
type,package
name,断りheadのたば

[1_refused/install.txt]
charset,UTF-8
type,shell
name,断りheadシェル
directory,pk_head_refused
accept,いないひと

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,断りheadゴーストX
directory,pk_head_x

[3_ghost/install.txt]
charset,UTF-8
type,ghost
name,断りheadゴーストY
directory,pk_head_y
```

### `refused-middle.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_refused/` → `3_ghost/`
- 18 ファイル・3,656 バイト・sha256 `bbf9bf8b16b2e9b500136dd275c3b4a0e4d304f7fe48453359170d6eb40320e5`

```text
[install.txt]
charset,UTF-8
type,package
name,断りmiddleのたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,断りmiddleゴーストX
directory,pk_middle_x

[2_refused/install.txt]
charset,UTF-8
type,shell
name,断りmiddleシェル
directory,pk_middle_refused
accept,いないひと

[3_ghost/install.txt]
charset,UTF-8
type,ghost
name,断りmiddleゴーストY
directory,pk_middle_y
```

### `refused-tail.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_ghost/` → `3_refused/`
- 18 ファイル・3,635 バイト・sha256 `2fcc69395e5fec96c0f6165a46a18c1dec32190f4d994d56517827b28b7c2504`

```text
[install.txt]
charset,UTF-8
type,package
name,断りtailのたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,断りtailゴーストX
directory,pk_tail_x

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,断りtailゴーストY
directory,pk_tail_y

[3_refused/install.txt]
charset,UTF-8
type,shell
name,断りtailシェル
directory,pk_tail_refused
accept,いないひと
```

### `write-fail.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_ghost/` → `3_ghost/`
- 22 ファイル・4,311 バイト・sha256 `b55d4842e3d028744aab7642d23128060be0dc185c64aaa0da46c3a0e37fd4cc`

```text
[install.txt]
charset,UTF-8
type,package
name,書けないたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,書けないゴースト1
directory,pk_wf_1

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,書けないゴースト2
directory,pk_wf_2

[3_ghost/install.txt]
charset,UTF-8
type,ghost
name,書けないゴースト3
directory,pk_wf_3
```

### `nested.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_nested/` → `3_ghost/`
- 20 ファイル・4,221 バイト・sha256 `be7f6d73cbac68eb74d8e81ebaa35c97c4e274af39628c458e22b523581d44ab`

```text
[install.txt]
charset,UTF-8
type,package
name,入れ子のたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,入れ子ゴースト1
directory,pk_nest_1

[2_nested/install.txt]
charset,UTF-8
type,package
name,内側のたば

[2_nested/inner_ghost/install.txt]
charset,UTF-8
type,ghost
name,入れ子の中のゴースト
directory,pk_nest_inner

[3_ghost/install.txt]
charset,UTF-8
type,ghost
name,入れ子ゴースト3
directory,pk_nest_3
```

### `no-install-txt.nar`

- 目次の順（最上位）: `install.txt` → `top.txt` → `1_ghost/` → `2_plain/` → `3_ghost/`
- 16 ファイル・3,020 バイト・sha256 `5698378d396434b44b10287d25657c900d57931a5414acc271163a325df4d2bb`

```text
[install.txt]
charset,UTF-8
type,package
name,飛ばすたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,飛ばすゴースト1
directory,pk_skip_1

[3_ghost/install.txt]
charset,UTF-8
type,ghost
name,飛ばすゴースト3
directory,pk_skip_3
```

### `same-place.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_ghost/`
- 15 ファイル・2,848 バイト・sha256 `e00f5ec6f922dadc6b7c458f8d79cd074821e69fd8eea0bb87b68b01be9bdb64`

```text
[install.txt]
charset,UTF-8
type,package
name,同じ置き場のたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,同じ置き場1
directory,pk_same

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,同じ置き場2
directory,pk_same
```

### `terms.nar`

- 目次の順（最上位）: `install.txt` → `terms.txt` → `1_ghost/` → `2_ghost/` → `3_ghost/`
- 22 ファイル・4,370 バイト・sha256 `d6b5d843b1f9c5feb024fb01904aefb24455b3e2fdad38c791111119bf6f97bd`

```text
[install.txt]
charset,UTF-8
type,package
name,利用条件のたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,利用条件ゴースト1
directory,pk_terms_1

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,利用条件ゴースト2
directory,pk_terms_2

[3_ghost/install.txt]
charset,UTF-8
type,ghost
name,利用条件ゴースト3
directory,pk_terms_3
```

### `accept-inside.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_shell/`
- 12 ファイル・2,380 バイト・sha256 `daeae2d472c3ab4fbafa48ac320a9beaff1ed9f1ae5a3d8413004aa2d3627bb5`

```text
[install.txt]
charset,UTF-8
type,package
name,束の中へのたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,束の中のゴースト
directory,pk_accept_a

[2_shell/install.txt]
charset,UTF-8
type,shell
name,束の中へのシェル
directory,pk_accept_shell
accept,束の中A
```

### `bootghost-folder.nar`

- 目次の順（最上位）: `install.txt` → `1_other/` → `2_bootfolder/` → `3_other/`
- 31 ファイル・6,082,065 バイト・sha256 `149f9554b324d2b835583b54d94eb6588282e0151cecbf89c5b887c6b5bb6e20`

```text
[install.txt]
charset,UTF-8
type,package
name,起こすたばfolder
bootghost,2_bootfolder

[1_other/install.txt]
charset,UTF-8
type,ghost
name,起こさない1
directory,pk_boot_1

[2_bootfolder/install.txt]
charset,UTF-8
type,ghost
name,起こすゴースト
directory,pk_boot_dir

[3_other/install.txt]
charset,UTF-8
type,ghost
name,起こさない3
directory,pk_boot_3
```

### `bootghost-directory.nar`

- 目次の順（最上位）: `install.txt` → `1_other/` → `2_bootfolder/` → `3_other/`
- 31 ファイル・6,082,086 バイト・sha256 `beb10065712bc05c9330a8db62390be1e2942cc3cd3ecd3f3f531d107cb33731`

```text
[install.txt]
charset,UTF-8
type,package
name,起こすたばdirectory
bootghost,pk_boot_dir

[1_other/install.txt]
charset,UTF-8
type,ghost
name,起こさない1
directory,pk_boot_1

[2_bootfolder/install.txt]
charset,UTF-8
type,ghost
name,起こすゴースト
directory,pk_boot_dir

[3_other/install.txt]
charset,UTF-8
type,ghost
name,起こさない3
directory,pk_boot_3
```

### `initial-partial.nar`

- 目次の順（最上位）: `install.txt` → `terms.txt` → `1_ghost/` → `2_refused/` → `3_ghost/`
- 20 ファイル・3,968 バイト・sha256 `5a5fa698c27289489457395c4923d8311299b4da4c5c84b2c4f3188ef20e2297`

```text
[install.txt]
charset,UTF-8
type,package
name,一部だけのたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,一部だけゴースト1
directory,pk_ini_1

[2_refused/install.txt]
charset,UTF-8
type,shell
name,一部だけシェル
directory,pk_ini_refused
accept,いないひと

[3_ghost/install.txt]
charset,UTF-8
type,ghost
name,一部だけゴースト3
directory,pk_ini_3
```

## 5. 記録用のゴーストを SSP で起こした結果

2026-12-31 14:16 に、排他テストの机を取り、帯を出して `python <m>\run.py boot` を 1 回走らせた。結果は `boot: ok`。`<m>\runs\boot\result.txt` と `events.txt` に残した。

| 見た事 | 結果 |
|---|---|
| 起動のイベント | SSP を起こして 1 秒以内に、2 件がこの順でファイルに出た（下の引用） |
| ゴーストに届いた SSP の版 | `NOTIFY basewareversion`、Reference0 が `2.9.53`、Reference1 が `SSP`、Reference2 が `2.9.53.3000` |
| SSP の記録 | 写しの番号 9911 の `/api/mcp/v1` へ HTTP で `get_log` を送って読めた。状態の記録は 10 行、エラー・更新・台本は 0 行 |
| 本体とゴーストの更新 | 更新の記録も、更新のイベントも無かった。終わった後の `app.dat` にも `SelfUpdate.Auto,0` が残り、`SelfUpdate.LastExec` は書いた値のまま |
| 関連付け | レジストリのキーの名前（`HKCU\Software` と `Software\Classes` の直下など）と、スタートメニューの SSP のショートカットを前後で比べ、違いは無かった |
| 画面 | 答えの要る画面は出なかった。出たのは、起動中を示す窓・ゴーストの窓・SSP の本体の窓の 3 種類 |

```text
14:16:27.742   0.926s recorder: GET OnFirstBoot | Reference0: 0 | Reference7: 「コンフィズリー」＆「City-Pop'n」 -> SHIORI/3.0 204 No Content
14:16:27.747   0.930s recorder: GET OnBoot | Reference0: 「コンフィズリー」＆「City-Pop'n」 -> SHIORI/3.0 204 No Content
```

終わりに SSTP で送った `\-` では、SSP が 8 秒待っても終わらず、測りの道具が自分で起こしたプロセスを止めた。このときは SSTP の返事を残していなかったので、断られたのか、受け取って無視したのかは分からない。同じ理由で書庫の台本も効かないおそれがあるので、次のように直した。

- 台本は、記録用のゴーストの返事として再生させる。SSTP では `OnMeasureScript` に台本を載せて送り、`uniqueid` で届いた ID を付ける。
- SSTP の返事を `result.txt` に残す。
- `\-` で終わらなければ、ゴーストの窓へ `WM_CLOSE` を送る。それでも終わらないときだけ、プロセスを止める。

直した後は SSP を起こしていない。SSP を使わずに、ゴーストが `OnMeasureScript` に台本を返すことと、送る文の形だけを確かめた。SSP が台本を再生するかは、1.2 の最初の場面で `result.txt` の `SEND` の行と `OnInstallBegin` を見て確かめる。
