# フリーシェルの書式

どのゴーストにも属さず、どのゴーストからも使えるシェル（フリーシェル）の、書庫の作り方と areka での動きの基準。決まった中身だけを書く。変えるときはこの文書を先に直す。

フリーシェルは areka が定めた仕様で、ukadoc には無い。ほかのベースウェアでの動きは、ここでは決めない。

言葉の約束:

- **置き場**: `ghost\`・`balloon\`・`shell\` を直下に持つフォルダ。areka は置き場を複数持て、上から順に探す。
- **最上位のシェル**: 置き場の直下の `shell\<フォルダ名>\` にあるシェル。フリーシェルはここに入る。
- フォルダ名とファイル名の比べ方は、大文字と小文字を区別しない。`descript.txt` の `name` は区別する。

## 1. 考え方

- **1 つのシェルを、すべてのゴーストが同じフォルダのまま使う。** ゴーストごとの写しは作らない。
- フリーシェルかどうかは、書庫の `install.txt` だけで決まる。`install.txt` の無いシェルのデータは、ゴーストに合わせて編集してから使う素材と見なし、インストールしない。
- ゴーストの側が優先する。フリーシェルを入れても、ゴーストが元から持つ同じ名前のシェルとは置き換わらない。
- シェルのフォルダへ書くのは、インストールと更新だけ。記憶はゴーストの側に置く（4 章）。
- キーの意味は、この文書に書いたことのほかは ukadoc のとおり。

## 2. 書庫の作り方

### 並べ方

zip 形式で固め、拡張子を `.nar` にする。`install.txt` と `descript.txt` は、書庫の最上位に置く。フォルダごと固めて `dress\install.txt` のように 1 段下がると、`install.txt` の無い書庫になる。

```
example-dress.nar
├── install.txt
├── descript.txt
├── surfaces.txt
├── surface0.png
└── surface10.png
```

### そのまま使える例

`install.txt`:

```
charset,UTF-8
type,freeshell
name,見本のドレス
directory,example-dress
```

`descript.txt`:

```
charset,UTF-8
type,shell
name,見本のドレス
id,example-dress
homeurl,https://example.com/example-dress/
```

`name`・`directory`・`id`・`homeurl` の値は、自分のシェルの物に替える。更新を配らないなら `homeurl` の行を消す。`charset` の行が無いファイルは Shift_JIS として読む。

### キー

| ファイル | キー | 必須 | 意味 | 書かないとき |
|---|---|---|---|---|
| `install.txt` | `type,freeshell` | ○ | フリーシェルであること（areka が定めた種別）。値は小文字で書く | `accept` の無い `type,shell` も同じに扱う |
| `install.txt` | `name` | ○ | 入れたときにゴーストへ知らせる名前 | 断る |
| `install.txt` | `directory` | ○ | 最上位の `shell\` の下のフォルダ名。配布物ごとに違う名前にする。`master` は使えない | 断る |
| `install.txt` | `accept` | − | `type,freeshell` では使わない。書いてあれば、使わなかったことを記録に残す | − |
| `install.txt` | `refresh`・`refreshundeletemask`・`balloon.directory` など | − | ukadoc の意味のまま。同梱のバルーンは最上位の `balloon\` に入る | ukadoc の既定 |
| `descript.txt` | `name`・`type,shell` | ○ | シェルの `descript.txt` として ukadoc の意味のまま。`\![change,shell,名前]` は `name` で引く | `descript.txt` が無い書庫は断る |
| `descript.txt` | `id` | 推奨 | 記憶を見分ける識別子（4 章）。公開した後に変えない | `directory`、フォルダ名の順に使う |
| `descript.txt` | `homeurl` | − | ネットワーク更新の取得元（5 章） | 更新しない |

- **`accept` の無い `type,shell`** もフリーシェルになる。`accept` に値を書いた `type,shell` はフリーシェルではなく、名指したゴーストの中に入る追加シェルになる。
- **`directory`** が同じ別のシェルを入れると、前のシェルに上書きされる。`dress` のような短い名前を避け、作者名などを付ける。
- **`descript.txt` の中身は、入れるときには確かめない。** `name` を書き忘れても入るが、`\![change,shell,…]` ではフォルダ名でしか指せない。
- 書庫の最上位に `terms.txt` か `terms.md` を置くと、書く前に利用条件が表示され、利用者が「はい」を選んだときだけ入る。

### バルーンを同梱する

```
charset,UTF-8
type,freeshell
name,見本のドレス
directory,example-dress
balloon.directory,example-dress-balloon
balloon.source.directory,balloon
```

書庫の `balloon\` フォルダの中身が、シェルと同じ置き場の `balloon\example-dress-balloon\` に入り、どのゴーストからも使える。シェルのフォルダの中には残らない。

## 3. 入れ先と探す順

### 入れ先

- 今のゴーストの名前に関わらず、`<置き場>\shell\<directory>\` に入る。`shell\` が無ければ作られる。
- 同じフォルダ名の最上位のシェルがすでにあれば、その置き場に入る。無ければ、見つかる置き場のうちいちばん上に入る（下の「探す順」で最上位のシェルを探さない置き場は除く）。
- areka が利用者ごとの置き場を使っているとき、`areka.exe` の隣にあるシェルへは直接書かない。先に利用者ごとの置き場へ写し、写しのほうへ書く。更新も同じ。
- 入れ終えた知らせ（`OnInstallCompleteEx` など）の識別子は `shell`、場所は入れたフォルダのパスになる。

### 探す順

ゴーストが使えるシェルは、次の順に探す。

1. 開発中のフォルダ（エイリアス）で、そのゴーストに結び付けたシェル
2. ゴーストの中の `shell\`
3. 最上位の `shell\`（置き場の並びの順）

- 同じフォルダ名のシェルは、先に見つかった物だけが使える。後の物は隠れ、一覧にも出ない。
- ゴーストの中に同じ名前のフォルダがあれば、`descript.txt` が無くても最上位のシェルを隠す。`menu,hidden` のシェルも、同じ名前の後のシェルを隠す。
- `--ghost` の絶対パスでその起動だけ足された置き場と、ゴーストのフォルダそのものを足した置き場では、最上位のシェルを探さない。

### 使い方ごとの動き

| 使い方 | 動き |
|---|---|
| メニューの「シェル」 | 1・2 のシェルの後ろに、最上位のシェルが並ぶ。`menu,hidden` のシェルは出ない |
| `\![change,shell,名前]` | 1・2 のシェルを `name`、フォルダ名の順に照合し、どちらも合わなければ最上位のシェルを同じ順に照合する。イベントは、ゴーストの中のシェルへの切り替えと同じ |
| `\![change,shell,random]` | 最上位のシェルは候補に入らない。ほかに候補が無ければ、今のシェルのまま |
| `\![change,shell,lastinstalled]` | areka を起動してから最後に入れたシェルがフリーシェルなら、どのゴーストからでも切り替わる。そのゴーストで隠れているときは切り替わらず、理由が記録に残る |
| `\![open,explorer,shell,名前]` | `\![change,shell,名前]` と同じ順に探す |
| 次の起動 | 前回のシェルのフォルダ名を、上の順に探す。無くなっていれば既定のシェルで起きる |
| 既定のシェル | ゴーストの `seriko.defaultsurfacedirectoryname`（無ければ `master`）も、上の順に探す |
| 読み直し（`\![reload,ghost]`・`\![reload,shell]`・更新の後） | 今使っている最上位のシェルのまま。同じ名前のシェルが後からゴーストの中に入っていても、替わるのは次の起動から |

`id` では探さない。切り替えに使う名前は `name` とフォルダ名だけ。

## 4. 記憶

最上位のシェルを使う間、シェルの記憶は、シェルのフォルダではなくゴーストの側に置く。

```
<ゴースト>\ghost\master\profile\areka\shell\<記憶のフォルダ名>\
```

- 記憶は、ゴーストと識別子の組ごとに分かれる。2 つのゴーストが同じシェルを使っても混ざらない。
- シェルを入れ直しても（`refresh,1` でも）更新しても、記憶は消えない。
- 最上位のシェルのフォルダに `profile\areka\` があっても読まない。書庫に入れない。
- ゴーストの中のシェルとエイリアスのシェルの記憶は、そのシェルのフォルダの `profile\areka\` のまま。

### 識別子

次の順に、最初に見つかった空でない値を使う。

1. `descript.txt` の `id`
2. シェルのフォルダにある `install.txt` の `directory`
3. フォルダ名

- **`id` は、シェルごとに違う値にする。** 同じ識別子の最上位のシェルが 2 つあると、警告が記録に残り、2 つは記憶を共有する。どちらのシェルもそのまま使える。大文字と小文字だけが違う識別子は、同じ物と見なす。
- **公開した後に `id` を足したり変えたりしない。** 識別子が変わると、利用者の手元の記憶は引き継がれない。前の記憶は消えずに残り、`id` を元の値に戻せばまた使われる。
- `id` を書かずに公開したシェルは、`directory` が識別子になっている。後から `id` を足すなら、`directory` と同じ値にする。`id` が無いまま `directory` を変えても、記憶は引き継がれない。

### 記憶のフォルダ名

記憶のファイルを自分で見るときのための決まり。この決まりは変えない。

- 識別子を大文字にそろえ、頭に `id-` を付ける。`example-dress` なら `id-EXAMPLE-DRESS`。
- ASCII の英数字・`-`・`_` と、日本語などの ASCII でない字は残る。ほかの字は `%` と大文字の 16 進 2 桁になる。`example.dress` なら `id-EXAMPLE%2EDRESS`。
- `id-` を含めて 64 字を超えるときは、`id-` を含めた先頭 40 字に、`~` と大文字の 16 進 16 桁を付けた名前になる。字数は UTF-16 の単位で数える（絵文字の多くは 2 字）。

## 5. 上書きと更新

### 上書き（入れ直し）

同じ `directory` の書庫を入れると、`install.txt` の指定に従って上書きされる。

| `install.txt` | 前からあるファイル |
|---|---|
| `refresh` なし | 残る。書庫と同じ名前のファイルだけが新しくなる |
| `refresh,1` | すべて消えてから、書庫の中身が入る |
| `refresh,1` と `refreshundeletemask,名前:名前` | 挙げたファイル名の物だけが残る。どの階層にあっても効く |

- 同梱のバルーンは、`balloon.refresh`・`balloon.refreshundeletemask` に従う。シェルの `refresh` は効かない。
- 途中で失敗したら、シェルも同梱のバルーンも入れる前の状態に戻る。
- 上書きで `descript.txt` の `name` が変わると、前と後の名前が警告として記録に残る。
- 動いているゴーストは読み直されない。新しい中身は、次の起動・切り替え・読み直しから見える。

### ネットワーク更新

`descript.txt` の `homeurl` に、`updates2.dau`（無ければ `updates.txt`）を置いたフォルダの URL を書く。URL は `http://` か `https://` で始め、`/` で終える。

```
homeurl,https://example.com/example-dress/
```

- メニューの「ネットワーク更新」と `\![update,shell]` は、今使っているシェルを更新する。
- `\![updateother,--shell=名前]` は、使っていないシェルも更新できる。名前は `descript.txt` の `name` で、フォルダ名では指せない。ゴーストの中のシェルを先に探す。`menu,hidden` のシェルは指せない。
- 更新すると、取得した一覧（`updates2.dau` か `updates.txt`）もシェルのフォルダに保存される。
- 中身が変わったら、更新を頼んだゴーストだけが読み直される。同じシェルを使うほかのゴーストには、次の起動・切り替え・読み直しから新しい中身が見える。

### 注意

- **更新や上書きをすると、そのシェルを使うすべてのゴーストの見た目が変わる。** 更新を頼んだのが 1 体だけでも、フォルダは 1 つなので全員に効く。サーフェスの番号を減らしたり意味を変えたりすると、ほかのゴーストの表情が崩れる。
- **ゴーストに同梱したシェルに、シェル自身の `homeurl` を持たせない。** ゴーストの更新とシェルの更新が、ゴーストの中の同じファイルを書き合う。2 つの配布元の中身が違うと、更新のたびに書き換わる。同梱するなら、そのシェルの `descript.txt` から `homeurl` を消す。
- **公開した後に `id` を変えると、記憶が引き継がれない**（4 章）。更新で配る `descript.txt` でも `id` を変えない。

## 6. 断られる書き方

次の書庫は、1 バイトも書かれずに断られる。

| 書き方 | ゴーストへの知らせ |
|---|---|
| 最上位に `install.txt` が無い | 窓へ落としたときは、ただのファイルとして `OnFileDrop2`。ほかの入れ方では `OnInstallFailure`（`invalid type`） |
| `type` が無い | `OnInstallFailure`（`invalid type`） |
| `type` が知らない値（`FreeShell` のような大文字まじりも） | `OnInstallFailure`（`unsupported`） |
| `name` か `directory` が無い、または空 | `OnInstallFailure`（`invalid type`） |
| `directory` がフォルダ名に使えない（`\`・`/`・`:` などを含む、`.` か空白で終わる、`CON` などの予約の名前、200 字を超える） | `OnInstallFailure`（`invalid type`） |
| `balloon.directory` か `balloon.source.directory` がフォルダ名に使えない（`balloon.source.directory` は `\` と `/` で区切ってよい）、または同梱のバルーンどうしで `balloon.directory` が同じ | `OnInstallFailure`（`invalid type`） |
| `directory` が `master`（`Master` なども） | `OnInstallFailure`（`unsupported`） |
| 最上位に `descript.txt` が無い | `OnInstallFailure`（`invalid type`） |

`master` を断るのは、ゴーストの標準のシェルの名前なので、入れてもほとんどのゴーストで隠れるため。

書庫が正しくても、利用者の環境によって断られることがある。

| 環境 | ゴーストへの知らせ |
|---|---|
| シェルか同梱のバルーンの入れ先が、開発中のフォルダ（エイリアス）と同じ・その下・その上にある | `OnInstallFailure`（`unsupported`） |
| 使える置き場が、どれもゴーストのフォルダそのものである | `OnInstallFailure`（`unsupported`） |

- エイリアスと重なるシェルは、`homeurl` があっても更新されず、更新の失敗（`readonly`）として知らされる。
- 逆に、最上位の `shell\` やその中のシェルと重なるフォルダを指すエイリアスは使われず、警告が記録に残る。開発中のフォルダは、置き場の外に置く。
- ゴーストが起きる前のインストール（起動オプション `--install` など）では、知らせる相手が居ないので、断った理由は記録にだけ残る。
