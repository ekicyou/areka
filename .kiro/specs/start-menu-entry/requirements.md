# Requirements Document

## Project Description (Input)
**誰が困っているか**: winget か zip で areka を入れて使う、ふつうの利用者。

**今の状況**: winget の Portable 版と配布 zip は、スタートメニューに何も作らない。起動するには、ターミナルで `areka` と打つか、`areka.exe` のあるフォルダを探して開くしかない。winget の入れ先は深い所にあり、入れた後の起動のしかたが分からない。

**何を変えるか**: 右クリックメニューに「スタートメニューに登録」を足す。選ぶと、利用者のスタートメニューに `areka` が出て、そこから起動できる。登録済みならチェックが付き、もう一度選ぶと外れる。利用者が選ばない限り、areka はスタートメニューに何も書かない。

## Introduction
基にした資料は `brief.md` で、末尾の申し送りを本文より優先した。資料だけでは決まらない点は、推奨の答えを仮定として要件に書き、「要件の議論で決めること」に並べた。

この文書で使う語:

- **項目**: 右クリックメニューの「スタートメニューに登録」。
- **プログラムのフォルダ**: Windows が利用者ごとに持つ、スタートメニューの「プログラム」のフォルダ。ふつうは `%APPDATA%\Microsoft\Windows\Start Menu\Programs\`。
- **ショートカット**: プログラムのフォルダの直下に置く `areka.lnk`。
- **今の `areka.exe`**: 動いている areka の実行ファイルの本当の場所。winget のリンクから起動したときは、リンクの先の `areka.exe` を指す。
- **登録済み**: ショートカットが在り、今の `areka.exe` を指している状態。
- **MSIX 版の起動・zip 版の起動**: 完了した仕様 `msix-app-identity` の定義と同じ。winget の Portable 版は zip 版の起動に含む。

## Boundary Context
- **In scope**:
  - 右クリックメニューの項目 1 つ（登録・解除・チェック・アイコン）。
  - ショートカットを作る・読む・消すこと。
  - ショートカットが今の `areka.exe` 以外を指すときの扱い。
  - 読み取りだけの起動（`--option readonly`）と MSIX 版の起動での扱い。
  - 失敗の記録。
  - 説明の更新（`dist/README.txt`・`README.md`・winget の `InstallationNotes`・マニュアル・`doc/settings-map.md`）。
  - 決定論テストと実機の確かめ。
- **Out of scope**:
  - インストーラー版。
  - デスクトップとスタートアップへのショートカット（`\![create,shortcut]`）。
  - タスクバーとスタートへのピン留め。
  - 全員向けの登録（管理者の権限が要る）。
  - ゴーストを選んで起動するショートカット。
  - `winget uninstall` のときにショートカットを消すこと（外すときに areka は呼ばれない）。
  - メニューの行の高さ・余白・表示のしかたを変えること。
- **Adjacent expectations**:
  - メニューの並び・区切り線・行の寸法・アイコンの画風・チェックの見せ方は、完了した仕様 `popup-menu-redesign` の決まりに従う。
  - 要件 1.4 と 1.5 で、`msix-app-identity` の要件 6.1 と 6.2 を満たす。
  - 二重起動の扱いは `double-boot-guard` が持つ。この仕様は、スタートメニューから 2 つ目を起動したときの動きを決めない。

## Requirements

### Requirement 1: メニューの項目
**Objective:** As a winget か zip で入れた利用者, I want 右クリックメニューで登録のしかたと今の状態が分かること, so that ターミナルやフォルダを開かずに済む起動のしかたを選べる

#### Acceptance Criteria
1. While zip 版の起動である, when 右クリックメニューが開く, the areka shall 「スタートメニューに登録」の項目を、「通知を受け取る」のすぐ下に 1 つ出す。
2. The areka shall 項目を、Windows App Runtime の有無によらず、WinUI3 と Win32 の両方のメニューに同じ名前と同じ位置で出す。
3. The areka shall 項目の名前を、ゴーストによらず「スタートメニューに登録」にする。
4. While MSIX 版の起動である, the areka shall 項目を出さない。
5. While 項目を出さない, the areka shall ほかの項目の並びと区切り線を変えない。
6. When 右クリックメニューが開く, the areka shall その時点のショートカットを読み、登録済みのときだけ項目にチェックを付ける。
7. The areka shall 項目の行の高さと余白を、同じ段のほかの項目とそろえる。
8. Where WinUI3 のメニューを使う, the areka shall 項目に、ほかの固定の項目と同じ画風の専用のアイコンを付け、チェックを「通知を受け取る」と同じ見せ方で出す。

### Requirement 2: 登録
**Objective:** As a winget か zip で入れた利用者, I want メニューから 1 回選ぶだけでスタートメニューに areka を出したい, so that ほかのアプリと同じように起動できる

#### Acceptance Criteria
1. While ショートカットが無い, when 利用者が項目を選ぶ, the areka shall 今の `areka.exe` を指すショートカットを作る。
2. When 登録が済む, the areka shall スタートメニューに `areka` の名前と areka のアイコンで出る状態にし、管理者の権限を求めない。
3. When 利用者がスタートメニューの `areka` を開く, the areka shall 起動オプションを付けずに `areka.exe` を開いたときと同じに起動する。
4. When winget が areka を同じ入れ先で新しい版に上げ直す, the areka shall 登録し直さなくても、同じショートカットから新しい版を起動できる状態を保つ。
5. The areka shall 利用者が項目を選んだとき以外は、起動・終了・更新のときも、ショートカットを作らず、書き替えず、消さない。
6. The areka shall プログラムのフォルダの場所を Windows から得て、利用者が場所を変えているときも、変えた後のフォルダを使う。
7. The areka shall スタートメニューに書く物をショートカット 1 つだけにし、プログラムのフォルダが無いときもフォルダを作らない。書き替えの途中で一時のファイルを使うときは、操作が終わるまでに消す。

### Requirement 3: 解除
**Objective:** As a 登録した利用者, I want 同じ項目で登録を外したい, so that areka を外す前や要らなくなったときに片付けられる

#### Acceptance Criteria
1. While 登録済みである, when 利用者が項目を選ぶ, the areka shall ショートカットを消す。
2. If 解除しようとした時点でショートカットが今の `areka.exe` を指していない, then the areka shall そのファイルを消さない。
3. If チェックの付いた項目を選んだ時点でショートカットが無い, then the areka shall 解除が済んだものとして扱い、ショートカットを作り直さない。
4. When 利用者がエクスプローラーなどでショートカットを消した後に右クリックメニューが開く, the areka shall 項目にチェックを付けない。

### Requirement 4: 別の物を指すショートカット
**Objective:** As a zip のフォルダを動かしたか areka を 2 つ以上使う利用者, I want 登録し直すだけで今の areka を指すようにしたい, so that 壊れたショートカットを自分で直さずに済む

#### Acceptance Criteria
1. While ショートカットが今の `areka.exe` 以外を指している, the areka shall 項目にチェックを付けない。
2. While ショートカットが、今の `areka.exe` とは別の場所の `areka.exe` を指している, when 利用者が項目を選ぶ, the areka shall ショートカットを、今の `areka.exe` を指すように書き替える。指す先のファイルが無くなっているときも同じに扱う。
3. If 利用者が項目を選んだときに、ショートカットが `areka.exe` という名前でないファイルを指しているか、指す先を読めない, then the areka shall そのファイルを書き替えず、消さず、登録の失敗として扱う。

### Requirement 5: 書けないときと失敗
**Objective:** As a 利用者と開発者, I want 登録できないときも areka が動き続け、理由が記録に残ること, so that 原因を後から調べられる

#### Acceptance Criteria
1. While 読み取りだけの起動（`--option readonly`）である, the areka shall 項目を選べない形で出し、ショートカットを作らず、書き替えず、消さない。登録済みならチェックは付ける。
2. While 今の `areka.exe` かプログラムのフォルダの場所が分からない, the areka shall 理由を warn で残し、項目をチェックなしの選べない形で出す。
3. If 登録か解除に失敗する, then the areka shall 何に失敗したかとその理由を error で 1 件残し、ゴーストを動かし続ける。
4. If 書き替えに失敗する, then the areka shall 元のショートカットを、壊れた中身のまま残さない。
5. If メニューを開くときに、在るはずのショートカットの指す先を読めない, then the areka shall 理由を warn で残し、項目にチェックを付けずにメニューを開く。
6. When 登録・解除・書き替えが済む, the areka shall 行った操作とショートカットの場所を info で残す。
7. The areka shall 登録と解除の結果を伝えるために、メッセージボックスもゴーストの台詞も出さない。

### Requirement 6: 利用者向けの説明
**Objective:** As a areka を入れたばかりの利用者, I want 説明書と winget の案内で登録のしかたを知りたい, so that ターミナルを使うのを最初の 1 回だけにできる

#### Acceptance Criteria
1. The `dist/README.txt` shall 「■ 起動」に、項目を選ぶとスタートメニューから起動できることを書く。
2. The `dist/README.txt` shall zip のフォルダを動かした後は項目を選び直すことと、areka を外す前に項目を選んでチェックを外すことを書く。
3. The winget の `InstallationNotes` shall 日本語と英語の両方で、最初はターミナルから起動し、その後は項目を選ぶとスタートメニューから起動できることを書き、「スタートメニューには出ません」に当たる文を残さない。
4. The `README.md` shall winget での起動の説明に登録のしかたを書き、「スタートメニューには出ません」の文を残さない。
5. The マニュアル（`book/src/`） shall メニューの項目の表・入れ方・起動のしかた・外し方・読み取りだけの起動でできなくなること・PC に残る情報の説明を項目に合わせ、`book/AUTHORING.md` の決まりの版の印を付ける。
6. The `doc/settings-map.md` shall 「スタートメニューに登録」を、予定の項目から今の項目へ移し、項目の数と、チェックの付く条件の説明（今の `areka.exe` を指すときだけ）を合わせる。
7. The 説明 shall 項目が Microsoft Store の版に出ないことを、マニュアルのメニューの説明に書く。

### Requirement 7: 確かめ
**Objective:** As a 開発者, I want 本物のスタートメニューを汚さずに動きを確かめたい, so that テストを何度回しても自分の環境が変わらない

#### Acceptance Criteria
1. The 決定論テスト shall ショートカットを作る・読む・書き替える・消すの往復を、`target\` の下のフォルダで確かめ、本物のプログラムのフォルダに書かない。
2. The 決定論テスト shall 項目の有無とチェックと選べるかどうかを、zip 版の起動・MSIX 版の起動・読み取りだけの起動のそれぞれで確かめる。
3. The 決定論テスト shall 要件 4 の、別の場所の `areka.exe`・別の名前のファイル・読めないファイルの 3 通りを確かめる。
4. When 実機で確かめる, the 開発者 shall 自分の端末から起動した areka で、登録・スタートメニューからの起動・チェック・解除を、WinUI3 と Win32 の両方のメニューで確かめ、結果を `.kiro/specs/start-menu-entry/` に記録する。Claude のアプリから起動した areka では、作った物がアプリ専用の場所へ回ることがあるので、確かめに使わない。

## 要件の議論で決めること
要件には「仮定」の列のとおりに書いた。

| 番号 | 決めること | 仮定（推奨） | 要件 |
|---|---|---|---|
| 1 | 入口を右クリックメニューに置くか、設定の窓に置くか | 右クリックメニューだけ。Windows App Runtime の無い PC でも使える。`doc/settings-map.md` の決まりもこの答えになっている | 1.1・1.2 |
| 2 | ショートカットが別の場所の `areka.exe` を指すときの見せ方 | チェックを付けず、選ぶと今の `areka.exe` へ書き替える。起動のときに自動では直さない | 2.5・4.1・4.2 |
| 3 | 初めての起動で、ゴーストの台詞などで登録を勧めるか | 勧めない。説明書・マニュアル・winget の案内で伝える | 2.5・6 |
| 4 | `areka.lnk` が areka でない物を指すか、読めないときに、上書きするか | 上書きしない。利用者の作った物を消さないため。議題 2 の「選ぶと書き替える」を、指す先の名前が `areka.exe` のときに限る | 4.3 |
| 5 | 失敗を利用者に見せるか | 見せずに記録だけ残す。チェックが付かないことで分かる。代わりの案は、ゴーストへ知らせのイベントを送って台詞にすること。正典に当たるイベントが無く、areka 独自のイベントが要る | 5.3・5.7 |
| 6 | 項目の位置 | 「通知を受け取る」のすぐ下（「設定…」の上）。入り切りする項目が並び、区切り線は増えない | 1.1 |
| 7 | 読み取りだけの起動での見せ方 | 薄い色で選べない形。「インストール…」と同じ | 5.1 |
| 8 | マニュアルと `doc/settings-map.md` もこの仕様で直すか | 直す。brief はマニュアルができる前に書かれ、挙げていない。直さないと、マニュアルの「スタートメニューには出ません」が誤りになる | 6.5・6.6・6.7 |

## 確かめていない Windows の動き
この文書は Linux で書いた。次は実機で確かめていない。

- ショートカットを置いてからスタートメニューと検索に出るまでの時間。
- Claude のアプリから起動したプロセスが作る物の回り先（brief に書かれた注意をそのまま採った）。
- winget の上げ直しの後も入れ先のパスが変わらないこと（brief の記述による）。
