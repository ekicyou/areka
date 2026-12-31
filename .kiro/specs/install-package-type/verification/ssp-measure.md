# パッケージの書庫の SSP での測りの記録

要件 8.1 の測りの準備と結果。`<w>` はワークツリーの根、`<m>` は git の外の `<w>\target\ssp-measure` を指す。時刻はすべて日本時間。

## 1. 測りの条件

| 項目 | 値 |
|---|---|
| SSP | `ssp.exe` 2.9.53。普段使いの SSP の写しを `<m>\template\ssp` に作り、1 本測るごとに `<m>\runs\<場面>\ssp` へ写して使う。普段使いの SSP には書き込まず、SSTP も送らない |
| 写した物 | `ssp.exe`・`data`（下の 2 つと `profile` を除く）・バルーン `ssp`・記録用のゴースト。`data\SSPH.exe` は、本体更新の展開と時計の書き換えをさせないために写さない。`data\runonce_config.txt` は、自動更新を有効にする初期設定なので写さない |
| 設定 | `data\profile\app.dat` を測るたびに書く。本体・言語・ゴーストの自動更新と時計合わせは切り、前回のゴーストは記録用のゴーストにする。行 12 だけは、名前とフォルダを替えた写し `recorder2` も足し、前回 2 体が動いていたことにする |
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
| 5 利用条件 | `terms` | `terms-accept`・`terms-decline-top`・`terms-decline-second` | 画面が出る回数と、どの `terms.txt` か、`OnGhostTermsAccept`・`OnGhostTermsDecline` の回数。道具が返す答えは、順に、全部受諾・最初の画面で拒否・1 枚目は受諾で 2 枚目は拒否。画面は 1 枚しか出なかったので、3 つ目は 1 つ目と同じ結果になった |
| 6 束の中への `accept` | `accept-inside` | `accept-inside` | 同じ束で先に入る `束の中A` を `accept` に書いたシェルが入るか |
| 7 `bootghost` | `bootghost-folder`・`bootghost-directory` | 書庫の名前に `-initial`（`initial_install.nar`）か `-option`（`--install`）を付けた 4 つ | どちらの値で `起こすゴースト` が起きるか。`bootghost` の値は、前の書庫が中身のフォルダ名 `2_bootfolder`、後の書庫が `directory` の `pk_boot_dir`。外れたときは、代わりにどのゴーストが起きるかも見る |
| 8 一部だけ入る `initial_install.nar` | `initial-partial` | `initial-partial` | `initial_install.nar` が消えるか、利用条件の画面が最上位と 1 体目で出るか（出たら受諾する） |
| 9 比べる物 | `terms-inside`・`all-refused`・`empty-package`・`single-ghost`・`single-refused`・`single-terms` | 書庫と同じ名前の 6 つと、`single-terms` を拒否する `single-terms-decline` | 中身だけに利用条件があるとき、1 つも入らないとき、中身が 0 のとき、単体の書庫のときのイベントと画面 |
| 10 比べる物 | `none-refused-first`・`none-unknown-first`・`none-two-accepts`・`terms-two-inside` | 書庫と同じ名前の 4 つ | 1 つも入らないときに、どの中身の理由がイベントに載るか。中身の 2 つに利用条件があるとき、画面が何回出るか |
| 11 `bootghost` のあるパッケージ 2 本 | `bootghost-two-a`・`bootghost-two-b` | `bootghost-two-options`（`--install` に a・b の順で 2 本）・`bootghost-initial-and-option`（a を `initial_install.nar`、b を `--install`） | 起きるのが a の `pk_two_a1` か、b の `pk_two_b1` か。どちらの `bootghost` も使われなければ、最後に入った `pk_two_b2` が起きる |
| 12 前回の並び | `bootghost-directory` | `restore-two`（書庫なし）・`restore-two-bootghost`（`initial_install.nar`） | 前回 2 体が動いていたことにして起こす。`restore-two` で `recorder` と `recorder2` が 2 体とも起きるかを確かめ、`restore-two-bootghost` で `pk_boot_dir` のほかに前回の 2 体も起きるかを見る |
| 13 失敗だけ | `fail-` で始まる 10 本 | 書庫と同じ名前の 10 | `accept` の違いが無く、1 つも入らないときに、`OnInstallFailure` が何件届き、どの理由が載るか。同じ種類の失敗 2 つで種類ごとの理由を見てから、扱わない種別とほかの 3 種類を両方の順に並べた書庫と比べる |

どの場面も `python <m>\run.py <場面>` で測る。`row1`〜`row13` で行ごと、`all` で全部をまとめて測れる（同時に 4 本まで）。1 本ごとに `<m>\runs\<場面>\result.txt` へ、次の物が出る。

- 届いたイベント・開いた画面・画面への答えを、時刻の順に並べた表（毎秒のイベントと、起動のときの状態の知らせは省く。省かない物は隣の `events.txt`）
- 入った物の置き場と、できた順
- 消えたファイル、書庫と `initial_install.nar` が残っているか
- SSP の記録（状態・エラー・更新・通信・台本）

上書きを尋ねる画面には「はい」、利用条件の画面には場面ごとの答えを、画面のボタンへの通知で返す。ほかの画面は答えずに残し、`UNKNOWN DIALOG` と書く。

## 4. 書庫の作り

- どれも通常の zip で、行 1〜8 の書庫は `<m>\build.py`、行 9〜11 と行 13 の書庫は `<m>\extra.py` が作る。フォルダだけのエントリは入れず、パスの区切りは `/`、`install.txt` は UTF-8、改行は CRLF。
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

### 比べるための書庫（行 9・10）

`type` が `nosuchtype` の中身は `install.txt` と `mark.txt` だけ、`empty-package` の `1_plain` は `mark.txt` と `note.txt` だけを持つ。`single-` で始まる 3 本は、パッケージでない単体の書庫。

### `terms-inside.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_ghost/`
- 14 ファイル・2,748 バイト・sha256 `d212205528f40e357e37b2744476740e8efb5f0c432027a735596eff58ea5cfe`
- 利用条件: `1_ghost/terms.txt`（`TERMS-1 中身1の利用条件`）

```text
[install.txt]
charset,UTF-8
type,package
name,中身だけ条件のたば

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,中条1
directory,pk_ti_1

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,中条2
directory,pk_ti_2
```

### `all-refused.nar`

- 目次の順（最上位）: `install.txt` → `1_refused/` → `2_refused/`
- 11 ファイル・2,082 バイト・sha256 `8a45569bc074f86edd384dff1b8a69a427e3d38e53228a0b93df921a7cc8c49e`

```text
[install.txt]
charset,UTF-8
type,package
name,全部断りのたば

[1_refused/install.txt]
charset,UTF-8
type,shell
name,全断1
directory,pk_ar_1
accept,いないひと

[2_refused/install.txt]
charset,UTF-8
type,shell
name,全断2
directory,pk_ar_2
accept,いないひと
```

### `empty-package.nar`

- 目次の順（最上位）: `install.txt` → `1_plain/`
- 3 ファイル・417 バイト・sha256 `2c0590e00fa11226544d21b196ca935a15c1d91b189e8c72a14633975b738486`

```text
[install.txt]
charset,UTF-8
type,package
name,空のたば
```

### `single-ghost.nar`

- 目次の順（最上位）: `install.txt` → `mark.txt` → `ghost/` → `shell/`
- 6 ファイル・1,143 バイト・sha256 `91f72c0de00d248b9b0d20ed1ae4e6631879d2b4cad060f85ab6b594d7c7bdf2`

```text
[install.txt]
charset,UTF-8
type,ghost
name,単体ゴースト
directory,pk_sg
```

### `single-refused.nar`

- 目次の順（最上位）: `install.txt` → `mark.txt` → `descript.txt` → `surface0.png` → `surface10.png`
- 5 ファイル・889 バイト・sha256 `bf85840a850fab92f2b24e0a85a8bb040ba646c22df9fba9f2693a0e1b7d6239`

```text
[install.txt]
charset,UTF-8
type,shell
name,単体シェル
directory,pk_sr
accept,いないひと
```

### `single-terms.nar`

- 目次の順（最上位）: `install.txt` → `terms.txt` → `mark.txt` → `ghost/` → `shell/`
- 7 ファイル・1,275 バイト・sha256 `d82b0dec57c9c368e84d5a2083141a4087d3b5e89aee504ff38d1ff4a612da0b`
- 利用条件: `terms.txt`（`TERMS-S 単体の利用条件`）

```text
[install.txt]
charset,UTF-8
type,ghost
name,単体条件
directory,pk_st
```

### `none-refused-first.nar`

- 目次の順（最上位）: `install.txt` → `1_refused/` → `2_unknown/`
- 8 ファイル・1,446 バイト・sha256 `226cff5330a5d7efc14442d0120b7ea5862051bfc02f0af21ba6c9cc1d07bd3b`

```text
[install.txt]
charset,UTF-8
type,package
name,混ざり甲

[1_refused/install.txt]
charset,UTF-8
type,shell
name,混甲
directory,pk_n1
accept,いないひと

[2_unknown/install.txt]
charset,UTF-8
type,nosuchtype
name,2_unknown
directory,2_unknown
```

### `none-unknown-first.nar`

- 目次の順（最上位）: `install.txt` → `1_unknown/` → `2_refused/`
- 8 ファイル・1,446 バイト・sha256 `c00330684156d30d57543d29c0d21069ed704714ff33ac65b8a124f4944e299d`

```text
[install.txt]
charset,UTF-8
type,package
name,混ざり乙

[1_unknown/install.txt]
charset,UTF-8
type,nosuchtype
name,1_unknown
directory,1_unknown

[2_refused/install.txt]
charset,UTF-8
type,shell
name,混乙
directory,pk_n2
accept,いないひと
```

### `none-two-accepts.nar`

- 目次の順（最上位）: `install.txt` → `1_refused/` → `2_refused/`
- 11 ファイル・2,087 バイト・sha256 `b0d4464b32c0c1a0deb0d6e7f1b742595dd7b83a3fb4bf8e886980c25b855b34`

```text
[install.txt]
charset,UTF-8
type,package
name,混ざり丙

[1_refused/install.txt]
charset,UTF-8
type,shell
name,混丙1
directory,pk_n3
accept,だれか1

[2_refused/install.txt]
charset,UTF-8
type,shell
name,混丙2
directory,pk_n4
accept,だれか2
```

### `terms-two-inside.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_ghost/`
- 15 ファイル・2,909 バイト・sha256 `55de1d14b4e9c35a5aef4191fb8d03e30de445ac87605b360c4f3d4770ccd64c`
- 利用条件: `1_ghost/terms.txt`（`TERMS-1 中身1の利用条件`）・`2_ghost/terms.txt`（`TERMS-2 中身2の利用条件`）

```text
[install.txt]
charset,UTF-8
type,package
name,中身二つ条件

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,二条1
directory,pk_tt_1

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,二条2
directory,pk_tt_2
```

### `bootghost` を比べる 2 本（行 11）

中身のゴーストは 4 体とも、記録用のゴーストと同じ仕掛けを持つ。

### `bootghost-two-a.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_ghost/`
- 21 ファイル・4,054,752 バイト・sha256 `bfc06f98d565b912e1645e9f5db5c7e3d9a435435382bfa075e3bf9ef53c6d98`

```text
[install.txt]
charset,UTF-8
type,package
name,二束a
bootghost,pk_two_a1

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,二束aの起こすゴースト
directory,pk_two_a1

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,二束aの最後のゴースト
directory,pk_two_a2
```

### `bootghost-two-b.nar`

- 目次の順（最上位）: `install.txt` → `1_ghost/` → `2_ghost/`
- 21 ファイル・4,054,752 バイト・sha256 `dbbae88cdff3d19c7512d91bf0e742e235e193a195d71098fa57a64382798de4`

```text
[install.txt]
charset,UTF-8
type,package
name,二束b
bootghost,pk_two_b1

[1_ghost/install.txt]
charset,UTF-8
type,ghost
name,二束bの起こすゴースト
directory,pk_two_b1

[2_ghost/install.txt]
charset,UTF-8
type,ghost
name,二束bの最後のゴースト
directory,pk_two_b2
```

### 失敗だけのパッケージ（行 13）

どの書庫も、最上位の `install.txt` の後に、中身を 2 つ持つ。名前は `fail-<1 つ目>-<2 つ目>` で、最上位の `name` は `失敗のたば <1 つ目> <2 つ目>`。目次の順も同じ。`accept` は書かない。

| 書庫 | ファイル数 | バイト | sha256 |
|---|---|---|---|
| `fail-unknown-unknown.nar` | 5 | 804 | `f987182b2feb99b235e7535ebdd69c9b5805aa531498ae8570455c618e902347` |
| `fail-nested-nested.nar` | 15 | 3,241 | `b896fc89d47becaef4f84943305779725aff613c6b0ba4b65568813ad6220272` |
| `fail-notype-notype.nar` | 13 | 2,581 | `60e0676e3a75d256b3d3c681a37a2450b6c8858294d1c3ddae4ba2d032e33ce4` |
| `fail-nodir-nodir.nar` | 13 | 2,546 | `c542fddaa636fb4a0699035c8eb8e5176f212839c0e5d8e7a345956298d0776e` |
| `fail-unknown-nested.nar` | 10 | 2,040 | `7e751dfef1c27aff2bd6f4769d82c87a2eee0d38fe6dd5727d64569a33959232` |
| `fail-nested-unknown.nar` | 10 | 2,040 | `0358e4393efb9cbc6cdf5e37a57c754243a0bdca9f5cf381d799261d849a624f` |
| `fail-unknown-notype.nar` | 9 | 1,709 | `6c354ef812f4d65d4793307376c0cee40c6fe43e0b0b2c7a7a0069523a170d43` |
| `fail-notype-unknown.nar` | 9 | 1,709 | `395bb7e2d65becd328fcb643d3e33cdc0c931eb0c6ec4184e53c3e5c36cb9bbb` |
| `fail-unknown-nodir.nar` | 9 | 1,690 | `87482242cbf8315e0d8f90c538c53ed6f60d9fd67b402992353afa909f8c7f6f` |
| `fail-nodir-unknown.nar` | 9 | 1,690 | `3db5c0b2c13f992f859ab41e93ee4c7b9f8e475b6c0ebb7e06f60bb2cc0bff0f` |

中身の `install.txt` は次の 4 種類。2 つ目に置くときは、番号の `1` が `2` になる。`unknown` は扱わない種別、`nested` は入れ子のパッケージ、`notype` は `type` の行が無いゴースト、`nodir` は `directory` の行が無いゴースト。

```text
[1_unknown/install.txt]
charset,UTF-8
type,nosuchtype
name,1_unknown
directory,1_unknown

[1_nested/install.txt]
charset,UTF-8
type,package
name,内側1

[1_nested/inner_ghost/install.txt]
charset,UTF-8
type,ghost
name,失内1
directory,pk_f_inner1

[1_notype/install.txt]
charset,UTF-8
name,失notype1
directory,pk_f_notype1

[1_nodir/install.txt]
charset,UTF-8
type,ghost
name,失nodir1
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

2026-12-31 14:21 からの測りは、全部この直した道具で行った。台本は記録用のゴーストの返事として再生され、書庫が入った。`\-` で SSP が自分で終わらなかったのは `initial-partial` と `restore-two` の 2 つで、道具がプロセスを止めた。`initial-partial` で起きたゴーストは測り用の仕掛けを持たない。`restore-two` ではゴーストが 2 体起きていた。

## 6. 測った結果

2026-12-31 の 14:21〜14:29 に、SSP 2.9.53 で `boot` のほかの 28 の場面を測り、同じ日の 15:05 に行 11 と行 12 の 4 つの場面を、15:13〜15:14 に行 13 の 10 の場面を測った。証拠は `<m>\runs\<場面>\result.txt` にあり、起動の途中の知らせまで含む全部のイベントは、隣の `events.txt` にある。表の「証拠」にはフォルダ名を書く。SSP のエラーの記録は、どの場面でも 0 行だった。

イベントの欄の `<1>` は、区切りのバイト値 1 を表す。「完了の 3 件」は、`OnInstallCompleteEx` → `OnInstallComplete` → `OnInstallCompleteAll` がこの順で 1 回ずつ届いたことを表す。3 件が続けて届いたのは、記録用のゴーストが `OnInstallCompleteEx` に `204 No Content` を返したときの結果で、台本を返したときは測っていない。

### 6.1 起動した後に入れたパッケージのイベント

中身が 1 つ以上入った場面では、どれも `OnInstallBegin` が 1 回、続いて完了の 3 件が届いた。Reference の形も全部で同じだった。`order` の例は次のとおり。

| イベント | Reference0 | Reference1 | Reference2 |
|---|---|---|---|
| `OnInstallBegin` | 無し | 無し | 無し |
| `OnInstallCompleteEx`・`OnInstallCompleteAll` | `package<1>ghost<1>balloon<1>ghost` | `順のたば<1>順ゴーストA<1>順バルーンB<1>順ゴーストC` | `<m>/runs/order/order.nar<1>…\ghost\pk_order_a\<1>…\balloon\pk_order_b\<1>…\ghost\pk_order_c\`。Reference0・1 と件数も順も同じで、先頭の `package` には書庫のフルパスが当たる（`…` は `<m>\runs\order\ssp`） |
| `OnInstallComplete` | `package` | `順のたば` | `順ゴーストA`（最初に入った中身の名前） |

### 6.2 場面ごとの結果

| 行 | 見えた事 | 証拠 |
|---|---|---|
| 1 順 | A → バルーン B → C の順にイベントへ載った。書庫の目次の順（C → B → A）ではなく、フォルダ名の順になる。`OnInstallCompleteEx` の Reference0〜2 が、どれもこの順に並んでいた。ファイルの作成時刻は書庫の時刻に書き換わるので、順の証拠には使えない | `order` |
| 2 断り・先頭 | 断られたシェルは入らず、後の 2 体が入った。断りのイベントも画面も無く、完了の 3 件には入った 2 体だけが載った | `refused-head` |
| 2 断り・中ほど | 前後の 2 体が入り、先に入った 1 体目も残った。知らせは先頭のときと同じ | `refused-middle` |
| 2 断り・末尾 | 先の 2 体が残った。知らせは先頭のときと同じ | `refused-tail` |
| 3 書き込みの失敗 | 2 体目の前に、上書きを尋ねる画面が出た（はい・いいえ・キャンセル、「同じ処理を次以降の項目にも適用」のチェックつき）。「はい」の後、開いたままの `locked.txt` だけが前の中身で残り、同じフォルダの `aaa.txt`・`zzz.txt`・`mark.txt` は新しくなった。1 体目と 3 体目も入った。失敗のイベントも画面も無く、完了の 3 件には 3 体とも載った | `write-fail`（画面は `dialog4.png`） |
| 4 入れ子 | 前後の 2 体が入った。内側のパッケージの中のゴーストは入らず、知らせも無かった | `nested` |
| 4 `install.txt` の無いフォルダ | 前後の 2 体が入った。`2_plain` と最上位の `top.txt` はどこにも書かれず、知らせも無かった | `no-install-txt` |
| 4 同じ置き場 | 2 体目の前に、上書きを尋ねる画面が出た。「はい」の後、2 体の中身が 1 つのフォルダに重なった。`mark.txt` は 2 体目の物になり、1 体目だけが持つ `only1.txt` も残った。完了の 3 件には 2 体とも載り、`OnInstallCompleteEx` と `OnInstallCompleteAll` の Reference2 には同じ置き場が 2 回並んだ | `same-place` |
| 5 受諾 | 画面は 1 回だけで、最上位の `terms.txt` が出た。受諾の後に `OnInstallBegin` が届き、3 体とも入った。1 体目と 2 体目の `terms.txt` は、画面に 1 度も出なかった | `terms-accept` |
| 5 拒否 | 同じ画面で拒否すると、何も入らず、`OnInstallBegin` を含めてインストールのイベントは 1 件も届かなかった | `terms-decline-top` |
| 5 2 枚目を拒否する答え | 2 枚目の画面が出ないので、`terms-accept` と同じ結果になった | `terms-decline-second` |
| 6 束の中への `accept` | 同じパッケージで先に入ったゴーストを指すシェルは入らず、知らせも無かった。ゴーストだけが完了の 3 件に載った | `accept-inside` |
| 7 フォルダ名を書いた `bootghost` | `initial_install.nar` でも `--install` でも、`起こすゴースト` は起きず、最後に入った `起こさない3` が起きた。前回のゴースト `recorder` も起きなかった | `bootghost-folder-initial`・`bootghost-folder-option` |
| 7 `directory` を書いた `bootghost` | `initial_install.nar` でも `--install` でも、`起こすゴースト`（入れた後のフォルダ名 `pk_boot_dir`）が起きた | `bootghost-directory-initial`・`bootghost-directory-option` |
| 8 一部だけ入る `initial_install.nar` | 利用条件の画面は 1 回だけで、最上位の物が出た。断られるシェルのほかの 2 体が入り、`bootghost` が無いので、最後に入った `一部だけゴースト3` が起きた。このゴーストはイベントを記録しないので、窓の題名と SSP の状態の記録で見分けた | `initial-partial` |
| 11 `--install` に 2 本 | a、b の順に 4 体とも入り、b の `bootghost` が指す `pk_two_b1` だけが起きた。最後に入った `pk_two_b2` も、a の `pk_two_a1` も起きなかった | `bootghost-two-options` |
| 11 `initial_install.nar` と `--install` | `initial_install.nar` の a が先、`--install` の b が後に入り、上と同じく `pk_two_b1` だけが起きた | `bootghost-initial-and-option` |
| 12 書庫なし（比べる元） | `recorder`、`recorder2` の順に 2 体とも起き、どちらにも `OnBoot` が届いた。測りの道具が書いた前回の並びを、SSP が復元している | `restore-two` |
| 12 `bootghost` つきの `initial_install.nar` | 同じ前回の並びから起こすと、`pk_boot_dir` だけが起き、前回の 2 体は起きなかった。終わった後の `app.dat` のゴーストは `pk_boot_dir` の 1 体だけ | `restore-two-bootghost` |

### 6.3 起動の途中に入れたときに共通する事

- `initial_install.nar` は消されず、`initial_install_complete.nar` へ名前が変わった。全部入ったときも、一部だけ入ったときも同じ。`--install` で渡した書庫は、そのまま残った。
- 入れるのはゴーストを起こす前で、インストールのイベントは、起きたゴーストにも `recorder` にも届かなかった。`initial-partial` で起きたゴーストはイベントを記録しないので、この場面だけは確かめられない。
- 起きたゴーストの置き場が、終わった後の `app.dat` に、次の起動のゴーストとして書かれた。

### 6.4 比べるための書庫の結果

| 場面 | 見えた事 |
|---|---|
| `terms-inside` | 最上位に `terms.txt` が無いと、1 体目の `terms.txt` が画面に出た。画面は 1 回で、`OnInstallBegin` より前 |
| `terms-two-inside` | 最上位に無く、2 体とも持つと、1 体目の物だけが 1 回出た。2 体目の `terms.txt` は出ないまま、2 体とも入った |
| `all-refused` | `OnInstallBegin` の後に、`OnInstallRefuse` が 1 件だけ届いた。Reference0 は `いないひと`、Reference1 は `package`、Reference2 はパッケージの名前 |
| `none-two-accepts` | 上と同じ形で 1 件だけ届いた。Reference0 は、後の中身が指した `だれか2` |
| `none-refused-first`・`none-unknown-first` | `accept` で断られる中身と知らない種別の中身を、どちらの順に並べても、`all-refused` と同じ形の `OnInstallRefuse` が 1 件だけ届いた。`OnInstallFailure` は無い |
| `empty-package` | `OnInstallBegin` の後に、`OnInstallFailure` が 1 件だけ届いた。Reference0 は `unsupported` |
| `fail-unknown-unknown`・`fail-nested-nested`・`fail-notype-notype`・`fail-nodir-nodir` | 同じ種類の失敗が 2 つのとき、4 種類とも、`OnInstallBegin` の後に `OnInstallFailure` が 1 件だけ届いた。Reference は 0 番だけで、`unsupported`。何も入らず、画面も出なかった |
| `fail-unknown-nested`・`fail-nested-unknown`・`fail-unknown-notype`・`fail-notype-unknown`・`fail-unknown-nodir`・`fail-nodir-unknown` | 違う種類の失敗を、どちらの順に並べても、上と同じ 1 件だけが届いた。種類ごとの理由がどれも `unsupported` なので、どの中身の理由が載ったのかは見分けられない |
| `single-ghost` | 単体の書庫 1 本でも完了の 3 件が届いた。`OnInstallCompleteAll` も含む。Reference0 は `ghost`、Reference1 は中身の名前。Reference2 は入った置き場の 1 件だけで、書庫のパスは載らない。`OnInstallComplete` に Reference2 は無い |
| `single-refused` | `OnInstallBegin` の後に、`OnInstallRefuse` が 1 件届いた。Reference1 は `shell`、Reference2 はシェルの名前 |
| `single-terms` | 画面が 1 回出て、受諾の後に `OnInstallBegin` と完了の 3 件が届いた。`OnGhostTermsAccept` は無い |
| `single-terms-decline` | 拒否すると、`OnGhostTermsDecline` も含めて 1 件も届かなかった |

`OnGhostTermsAccept` と `OnGhostTermsDecline` は、どの場面の `events.txt` にも無い。

### 6.5 証拠を読むときの注意

- `same-place` の `dialog4.png` に写っているのは、並べて走らせた `write-fail` の画面。`same-place` で画面が出たことは、`result.txt` に残る窓とボタンの行だけで示せる。画面の文は記録に無い。入れる前に `pk_same` は無かったので、2 体目の前に出たと読んだ。
- 上書きを尋ねる画面では「はい」だけを選んだ。「いいえ」と「キャンセル」の結果は測っていない。
- 画面が出なかったことは、SSP のプロセスが出した窓の一覧で見た。

## 7. 仮の答えとの比べ

測る前に置いた仮の答えの全部の行を、上の結果と比べた。決めた後の動きは、design.md「仮の答えと、外れたら直す所」の表にある。

| 要件 | 仮の答え | 判定 | SSP 2.9.53 の動き | 扱い |
|---|---|---|---|---|
| 2.2 | フォルダ名の順 | 同じ | 目次が逆の順でも、フォルダ名の順（`order`） | — |
| 2.3・2.4 | 最上位で 1 回と、中身ごとに 1 回 | 違う | 書庫 1 本につき 1 回だけ。最上位の物、無ければ最初に見つかった中身の物を出す（`terms-accept`・`terms-inside`・`terms-two-inside`） | 要件のまま残す。最上位で 1 回と、中身ごとに 1 回出す。違いは対応表に書く（2026-12-31 決定） |
| 2.6 | 起動中のゴーストとだけ照合 | 同じ | 同じパッケージのゴーストを指すシェルは入らない（`accept-inside`） | — |
| 2.10 | 後の中身で上書き | 同じ | 後の中身で上書きし、2 件とも載る。その前に尋ねる画面が出る所は、下の表に書く（`same-place`） | — |
| 3.1 | 残りを続ける | 同じ | 断られた位置によらず、残りが入る（`refused-head`・`refused-middle`・`refused-tail`） | — |
| 3.2 | 戻さない | 同じ | 先に入った中身は残る（`refused-middle`・`refused-tail`・`write-fail`） | — |
| 3.4 | 飛ばして続ける | 同じ | 飛ばして残りが入る（`no-install-txt`） | — |
| 3.5 | 入れ子は断る | 同じ | 内側の中身は入らず、残りが入る（`nested`） | — |
| 4.1・4.2・4.5・4.14 | 始まりと締めは 1 回・断りは中身ごと・受諾は受諾ごと | 違う | 始まりと `OnInstallCompleteEx` が 1 回なのは同じ。断りは、1 つでも入れば知らせず、1 つも入らないときに 1 件だけ送る。`accept` の違いが無く失敗だけのときも、`OnInstallFailure` の 1 件だけ（`fail-` で始まる 10 の場面）。受諾のイベントは送らない（`refused-head`・`all-refused`・`terms-accept`） | 断りと失敗は SSP に合わせ、1 つも入らないときだけ 1 件送る。受諾と拒否のイベントは ukadoc のとおり送り、違いを対応表に書く（2026-12-31 決定） |
| 4.3 | 識別子 `package` を載せない | 違う | 先頭の 1 件として、識別子 `package`・パッケージの名前・書庫のフルパスが載る（`order`） | SSP に合わせ、先頭に同じ 1 件を載せる（2026-12-31 決定） |
| 4.10 | 一部だけなら画面を出す | 違う | 画面もイベントも出ない（`refused-head`・`no-install-txt`） | 要件のまま残し、画面を出す。違いは対応表に書く（2026-12-31 決定） |
| 5.2 | `initial_install.nar` と `--install` の両方 | 同じ | 両方で効く（`bootghost-directory-initial`・`bootghost-directory-option`） | — |
| 5.4（引く名前） | 入れた後のフォルダ名 | 同じ | `directory` の値で引ける。書庫の中のフォルダ名では引けない（`bootghost-directory-initial`・`bootghost-folder-initial` ほか 2 つ） | — |
| 5.6 | 最後のパッケージ | 同じ | 後に入ったパッケージの `bootghost` が指すゴーストだけが起きる（`bootghost-two-options`・`bootghost-initial-and-option`） | — |
| 5.7 | 前回の並びを復元しない | 同じ | 前回の 2 体は起きず、起きたゴーストだけが次の起動用に書かれる（`restore-two-bootghost`）。書庫が無ければ、同じ並びの 2 体とも起きる（`restore-two`） | — |
| 6.1 | 1 つでも入れば消す | 違う | 一部だけでも、`initial_install_complete.nar` へ名前を変えて残す（`initial-partial`） | 要件のまま残し、消す。違いは対応表に書く（2026-12-31 決定） |

表に無い所でも、測ったときの要件と違う動きが見えた。「要件の文」は、測ったときの文を書く。

| 要件 | 要件の文 | SSP 2.9.53 の動き | 扱い |
|---|---|---|---|
| 1.5 | 中身が 0 のときの理由は `invalid type` | `unsupported`（`empty-package`） | SSP に合わせ、`unsupported` にする（2026-12-31 決定） |
| 2.10 | 上書きの前に尋ねるとは書いていない | 同じパッケージの中の重なりでも、尋ねる画面が出る（`same-place`） | 要件のまま残し、尋ねない。単体の書庫と同じ決まりで、この spec では変えない。違いは対応表に書く（2026-12-31 決定） |
| 3.3 | 書き込みに失敗した中身の入れ先を、入れる前へ戻す | 戻さない。書けなかったファイルだけが古いまま残り、入った物として知らせる（`write-fail`） | 要件のまま残し、元へ戻して失敗に数える。違いは対応表に書く（2026-12-31 決定） |
| 4.2 | 入った物の場所を入れた順に載せる | 場所は、入れた順に全部載る。違うのは、先頭に `package` の分として書庫のフルパスが 1 件多い所だけ（`order`） | SSP に合わせ、先頭に書庫のフルパスを載せる（2026-12-31 決定） |
| 4.4 | `OnInstallComplete` に、入った物の先頭の 2 件を載せる | パッケージと、最初に入った中身の名前が載る（`order`） | SSP に合わせる（2026-12-31 決定） |
| 4.6 | 最上位の利用条件を拒まれたら、`OnInstallBegin` の後に `OnGhostTermsDecline` を送る | どちらも送らない。画面が `OnInstallBegin` より先に出る（`terms-decline-top`） | 要件のまま残し、ukadoc のとおり送る。違いは対応表に書く（2026-12-31 決定） |
| 4.8・4.9 | 一部だけ入ったときと、パッケージ 1 本だけのときは、`OnInstallCompleteAll` を送らない | どちらでも送る（`refused-head`・`order`）。単体の書庫 1 本でも送る（`single-ghost`） | 要件のまま残し、書庫が 2 本以上で全部入ったときだけ送る。単体の書庫と一緒に変えるかは、この spec の外で決める（2026-12-31 決定） |
| 4.16 | 失敗だけで 1 つも入らないとき、`OnInstallFailure` に最後に失敗した中身の理由を載せる。`type` か `directory` の行が無い中身の理由は `invalid type` | 違う。どちらの中身でも `unsupported`（`fail-notype-notype`・`fail-nodir-nodir`・`fail-unknown-notype`・`fail-unknown-nodir`）。扱わない種別と入れ子は、areka も `unsupported` で同じ（`fail-unknown-unknown`・`fail-nested-nested`） | SSP に合わせ、この 1 件に載せる理由が `invalid type` のときは `unsupported` に替える。`fileio` などはそのまま載せる（「SSP に合わせる」決めの中で、設計で選んだ） |
| 5.5 | `bootghost` のゴーストが見つからなければ、いつもの選び方で起動する | 前回のゴーストではなく、最後に入ったゴーストが起きる（`bootghost-folder-initial`・`bootghost-folder-option`） | 要件のまま残し、いつもの選び方で起動する。違いは対応表に書く（2026-12-31 決定） |

## 8. 測っていない事

- `10` と `2` のように数字の桁が違うフォルダ名と、大文字と小文字が混ざるフォルダ名の順
- `--install` に 2 本を b、a の順で渡したとき。行 11 では渡した順と書庫の名前の順が同じなので、SSP がどちらの順で扱うかは分けられない
- 後のパッケージの `bootghost` が見つからないか、後のパッケージに `bootghost` が無いとき、前のパッケージの値が使われるか
- 前回 2 体が動いていて、`bootghost` つきの書庫を `--install` で渡したとき。行 12 は `initial_install.nar` だけで測った
- 1 つも入らないときに、`OnInstallFailure` に `unsupported` 以外の理由が載る場合があるか。測った 4 種類の失敗（扱わない種別・入れ子・`type` 無し・`directory` 無し）は全部 `unsupported` だったので、どの中身の理由が載るのかも、中身によらない決まった語なのかも分からない
- `type` か `directory` の行が無い単体の書庫で、`OnInstallFailure` に載る理由
- 中身のゴーストがバルーンを同梱しているときの、完了のイベントの並び
- 起動するゴーストを `--ghost` で指定したときの `bootghost`
- パッケージの `install.txt` に `name` が無いとき
- `.nar` の関連付けから開いたとき。代わりに `--install` で測った
- 中身のバルーンが、起動中のゴーストのバルーンを替えるか
