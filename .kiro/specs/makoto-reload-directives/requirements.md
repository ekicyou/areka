# Requirements Document

## Project Description (Input)
**誰が困っているか**: MAKOTO の DLL を台本から付け外しするゴーストの作者、シェルごとに違う MAKOTO を使うシェルの作者、その利用者。

**今の状況**: 台本の `\![load,makoto]`・`\![unload,makoto]`・`\![reload,makoto]` はどこにも拾われず、何も起きない。MCP の `reload` の `target: "makoto"` は `NG:Reloading makoto is not supported yet` と答えるだけである。`makoto-dll-host` は MAKOTO の DLL をゴーストの起動時に読み込むが、起動の後に付け外しする命令は作らない。そのため、シェルを切り替えても、起動時のシェルの MAKOTO が効き続ける。

**何を変えるか**: 3 つの命令と MCP の `reload` で、ゴースト側とシェル側の MAKOTO を付け外しできるようにする。シェルを切り替えたら、シェル側の MAKOTO を新しいシェルのものに替える。

## Introduction
この spec は、`makoto-dll-host` が作る鎖の中身を、ゴーストの起動の後に入れ替える操作を作る。`makoto-dll-host` は要件・設計・タスクまで承認済みで、実装はまだ無い。

基にした資料は `brief.md` で、食い違う所は後ろの節を優先し、最後の節（2026-12-23 棚卸60の再測定）に従った。brief だけで決められない点は仮に決め、該当する受け入れ基準に「（仮定 N）」と付けた。一覧は「まだ決まっていないこと」にある。

この文書で使う語（「MAKOTO の DLL」「ゴースト側・シェル側」「鎖」「素通し」「補助のプロセス」は `makoto-dll-host` の要件と同じ意味）:

- **載せる**: `descript.txt` の `makoto,` を読み直し、起動と同じ決まりで DLL を決めて読み込むこと。
- **降ろす**: 鎖から DLL を外し、その DLL の `unload` を呼び、補助のプロセスを終わらせること。
- **付いている・外してある**: ゴーストごとに 1 つ持つ状態。起動の直後は「付いている」。`\![unload,makoto]` で「外してある」に、`\![load,makoto]` か `\![reload,makoto]` で「付いている」に変わる。使う DLL が 0 本のときや、DLL の読み込みに失敗したときも、状態は「付いている」のままとする。
- **付け直し**: シェルが替わったときに、シェル側の DLL を降ろして、新しいシェルの DLL を載せること。

### ukadoc が書いていること

| 命令 | 本文 | 対応 |
|---|---|---|
| [`\![load,makoto]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-load-makoto) | 「unload実行後にmakoto.dllを読み込む。」 | SSP 2.5.58 |
| [`\![unload,makoto]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-unload-makoto) | 「makoto.dllをアンロード（読み込み解除）し、そのままを維持する。」 | SSP 2.5.58 |
| [`\![reload,makoto]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-reload-makoto) | 「makoto.dllをリロードする。」（記述例「`\![reload,makoto]`makotoをリロードする。」） | SSP（版の記載なし） |

[トランスレータ](https://ukatech.shillest.net/ukadoc-spec/manual_translator.html)のページは、DLL をゴースト側とシェル側の両方に置けることと、ゴースト側 → シェル側の順を定める。

次の点は ukadoc に書かれていない。この文書の決まりは areka が決めたものである。

- 命令がゴースト側とシェル側のどちらに効くか。
- 命令が効き始める時点、続けて書いたときの順、`unload` をせずに `load` を書いたときの動き。
- 外してある間にシェルを切り替えたときの動き。シェルの切り替えで MAKOTO を付け直すかどうか。
- 読み込みに失敗したときの動きと、付け外しのときに SHIORI へ送るイベントの有無。

## Boundary Context
- **In scope**:
  - 台本の `\![load,makoto]`・`\![unload,makoto]`・`\![reload,makoto]` と、MCP の `reload` の `target: "makoto"`。
  - 「付いている・外してある」の状態を、ゴーストごとに持つこと。
  - シェルの切り替えと、シェルの読み直しの後の付け直し。
  - 更新の後の読み直しやゴーストの切り替えで、起動と同じ鎖に戻ることの確認。
  - 決定論のテスト、`check_script` と網羅台帳と `doc/compat-architecture.md` の更新、実機の確認。
- **Out of scope**:
  - DLL の決め方、MAKOTO/2.0 の通信、文字コード、補助のプロセスの起こし方と終わらせ方、応答を待つ上限、起動時の鎖（`makoto-dll-host`）。
  - `\![load,shiori]`・`\![unload,shiori]`（今の areka に無く、担当の spec も決まっていない）と、`\![reload,aigraph]`。
  - `\![reload,ghost]`・`\![reload,shiori]`・`\![reload,balloon]` の動きの変更。
  - 片側だけ・DLL 1 本だけを付け外しする命令、MCP から `load`・`unload` だけを行う道具、メニューの項目。ukadoc に無い。
  - DLL のファイルの変更を見張って自動で読み直すこと。
- **Adjacent expectations**:
  - `makoto-dll-host` が先に着地していること。この spec は、差し込み口を作り直さずに次の台詞から新しい中身を使う口（同 要件 5.6）と、ゴーストを起こし直すと鎖を組み直す動き（同 要件 5.7）を使う。
  - 失敗した DLL は、`makoto-dll-host` の決まりではゴーストを起こし直すまで使われない（同 要件 6.3・6.5）。この spec では、`\![reload,makoto]` などで載せ直したときも使えるようになる。
  - 台本からの読み直しの出どころの制限は、今の `\![reload,shiori]` などと同じ（制限しない）とする。

## まだ決まっていないこと

要件の討議で開発者が決める。それまでは「仮の決まり」で書く。

| 番号 | 問い | 仮の決まり | ほかの案 |
|---|---|---|---|
| 仮定 1 | 外してある間にシェルを切り替えたら、新しいシェルの MAKOTO を載せるか | 載せない。ukadoc の「そのままを維持する」に合わせる（要件 4.4） | シェルの切り替えで「付いている」に戻す |
| 仮定 2 | 今のシェルを読み直す `\![reload,shell]`・`\![reloadsurface]`・`\![reload,descript]`（シェルを読み直すもの）でも、シェル側を付け直すか | 付け直す。シェルのフォルダの `makoto.dll` もシェルの一部とみなす。ゴースト側は `\![reload,descript]` でも読み直さない（要件 4.3・4.5） | 付け直さず、`\![reload,makoto]` だけに任せる。DLL が覚えていた内容は残るが、`makoto,` の書き換えが効かない |
| 仮定 3 | `\![reload,makoto]` で、前の DLL を降ろしてから新しい DLL を載せるまでに来た台詞をどうするか | 待たせずに素通しする（要件 3.3） | 載せ終わるまで台詞を待たせる。`makoto-dll-host` の口に待たせる働きを足す必要がある。降ろし終わるのを待たずに入れ替える案は、前の DLL が保存した内容を新しい DLL が読めないおそれがある |
| 仮定 4 | 付いている状態で、一部の DLL が失敗して外れているとき、`\![load,makoto]` は何をするか | 何もしない。直すには `\![reload,makoto]` を使う（要件 2.3） | 外れた DLL だけを載せ直す |
| 仮定 5 | 切り替えや読み直しの途中に来た命令をどうするか | 3 命令とも、今の読み直しと同じ判定で断り、`warn` で記録する。MAKOTO の命令どうしが続いたときだけ、書いた順に全部行う（要件 5.1・5.2） | 途中の操作が終わるまで待たせてから行う。`\![change,shell,…]\![unload,makoto]` のように続けて書いた台本でも命令が失われないが、待ち行列が要る |
| 仮定 6 | 命令は台詞の終わりを待つか | 待たない。再生が命令の位置に来たときに始める。SHIORI へのイベントは送らない（要件 1.4・1.6） | `\![reload,shiori]` と同じく、台詞の切れ目を待つ |
| 仮定 7 | 降ろすのに時間がかかる DLL を、`\![reload,makoto]` や付け直しでどこまで待つか | 上限を置き、過ぎたら補助のプロセスを終わらせて次へ進む。値は設計で決める（要件 6.3） | 上限を置かずに待つ。または、待たずに載せる |
| 仮定 8 | 外してある状態を、`\![reload,shiori]`・`\![reload,ghost]`・更新の後の読み直しをまたいで残すか | 残さない。どれもゴーストの実行系を作り直すので、起動と同じ鎖に戻す（要件 5.6） | `\![reload,shiori]` だけは状態を引き継ぐ。SHIORI の辞書だけを読み直したつもりの作者には、MAKOTO が戻ると意外に見える |

### `makoto-dll-host` の設計に足りないこと

次の 4 点は、上流の設計に取り決めが無い。この spec の設計で、上流に足すか自分で持つかを決める。

1. 載せ直しに要る材料（補助のプロセスの置き場・上限・既定の文字コード）は、起動の後に残らない。どう渡すかは、上流の設計がこの spec に任せている。
2. `--option dontloadmodule` で起動したことを、起動の後に知る口が無い。無いままだと、`\![load,makoto]` が DLL を読み込んでしまう（要件 2.5）。
3. 入れ替えで外した DLL を待つ口は、終わったか期限が来たかを返さず、期限が来たときに補助のプロセスを終わらせるかどうかも書かれていない（要件 6.3）。
4. ゴーストを片付けている間のほかに、台詞を待たせる働きが無い（仮定 3 の別案を採るときだけ要る）。

## Requirements

### Requirement 1: 台本の 3 つの命令を受け取る
**Objective:** As a ゴーストの作者, I want 台本に命令を書いて MAKOTO を付け外しすること, so that 場面に合わせて口調の変換を止めたり、書き換えた辞書を読み直したりできる

#### Acceptance Criteria
1. When 台本の再生が `\![load,makoto]`・`\![unload,makoto]`・`\![reload,makoto]` のどれかに達したとき, the areka shall その台本を再生しているゴーストの MAKOTO に、対応する操作を行う。
2. The areka shall 3 つの命令を、ゴースト側とシェル側の両方の DLL に効かせる。
3. While 2 体以上のゴーストが動いている間, the areka shall 命令の効き目を、その台本を再生しているゴーストだけに限る。
4. When 命令を受け取ったとき, the areka shall 台詞の終わりを待たずに操作を始め、台本の続きの再生を止めない（仮定 6）。
5. The areka shall 命令の効き目を、操作の後に翻訳へ渡る台詞から表し、命令を書いた台本を含む翻訳済みの台詞を変えない。
6. The areka shall 付け外しと付け直しのために、SHIORI へ新しいイベントを送らない（仮定 6）。
7. While 命令の操作を行っている間, the areka shall ゴーストの窓の描画とマウスの操作を止めない。

### Requirement 2: 外す命令と載せる命令
**Objective:** As a ゴーストの作者, I want 外した状態が載せる命令まで続くこと, so that 変換しない会話をいつまで続けるかを台本で決められる

#### Acceptance Criteria
1. When `\![unload,makoto]` を受け取ったとき, the areka shall 鎖のすべての DLL を降ろし、`\![load,makoto]` か `\![reload,makoto]` を受け取るかゴーストを起こし直すまで、台詞を素通しする。
2. When 外してある状態で `\![load,makoto]` を受け取ったとき, the areka shall その時点の `descript.txt` とシェルをもとに、ゴースト側とシェル側の DLL を起動と同じ決まりで載せる。
3. When 付いている状態で `\![load,makoto]` を受け取ったとき, the areka shall 何も変えず、`debug` で記録する。失敗して鎖から外れた DLL があるときも同じとする（仮定 4）。
4. When 外してある状態で `\![unload,makoto]` を受け取ったとき, the areka shall 何も変えず、`debug` で記録する。
5. While `--option dontloadmodule` を付けて起動している間, the areka shall どの命令と付け直しでも MAKOTO の DLL を読み込まず、読み込まなかったことを `info` で記録する。
6. When 使う DLL が 0 本のゴーストで `\![unload,makoto]` の後に `\![load,makoto]` を受け取ったとき, the areka shall DLL を探し直し、見つからなければ、警告もエラーも出さずに素通しを続ける。

### Requirement 3: 読み直す命令
**Objective:** As a MAKOTO の辞書を書く作者, I want ゴーストを起こし直さずに辞書と DLL を読み直すこと, so that 書き換えた結果をすぐ確かめられる

#### Acceptance Criteria
1. When 付いている状態で `\![reload,makoto]` を受け取ったとき, the areka shall 鎖のすべての DLL を降ろし、降ろし終えてから、その時点の `descript.txt` とシェルをもとに起動と同じ決まりで載せる。
2. When 外してある状態で `\![reload,makoto]` を受け取ったとき, the areka shall DLL を載せ、付いている状態に変える。
3. While 前の DLL を降ろしてから新しい DLL を載せ始めるまでの間, the areka shall 来た台詞を待たせずに素通しする（仮定 3）。
4. When 失敗して鎖から外れていた DLL があるときに `\![reload,makoto]` を受け取ったとき, the areka shall その DLL も含めて読み込み直し、読み込めれば次の台詞から使う。

### Requirement 4: シェルが替わったらシェル側を付け直す
**Objective:** As a シェルの作者, I want シェルを切り替えたときに自分のシェルの MAKOTO が働くこと, so that シェルに合った口調がゴーストの再起動なしで効く

#### Acceptance Criteria
1. When 付いている状態でシェルの切り替えが済んだとき, the areka shall 前のシェルの DLL を降ろし、新しいシェルの `descript.txt` とフォルダをもとに、起動と同じ決まりでシェル側の DLL を載せる。
2. When シェルの切り替えが済んで `OnShellChanged` を送るとき, the areka shall その返事の台詞に前のシェルの DLL を使わない。新しいシェルが前と違うフォルダなら、その返事の台詞から新しいシェルの DLL を使う。
3. When シェル側を付け直すとき, the areka shall ゴースト側の DLL を降ろさず、そのまま使い続ける。
4. While 外してある間, when シェルの切り替えが済んだとき, the areka shall 新しいシェルの DLL を載せず、素通しを続ける。その後の `\![load,makoto]` では新しいシェルの DLL を載せる（仮定 1）。
5. When `\![reload,shell]`・`\![reloadsurface]`・`\![reload,descript]`、または MCP の `reload` で今のシェルの読み直しが済んだとき, the areka shall 4.1・4.3・4.4 と同じ決まりでシェル側を付け直す（仮定 2）。
6. If シェルの切り替えか読み直しが、取りやめや失敗で済まなかったとき, the areka shall 今の鎖を変えない。
7. When 新しいシェルに使う DLL が無いとき, the areka shall シェル側を 0 本とし、ゴースト側の翻訳だけを続ける。
8. When 付け直しの前と後のシェルが同じフォルダのとき, the areka shall 前の DLL を降ろし終えてから新しい DLL を載せ、その間に来た台詞にはゴースト側の翻訳だけを行う（仮定 3）。
9. When バルーンだけを切り替えるか読み直したとき, the areka shall 鎖を変えない。

### Requirement 5: ほかの操作と重なったとき
**Objective:** As a ゴーストの利用者, I want 命令がほかの操作と重なっても状態が食い違わないこと, so that 古いシェルの口調が残ったり、補助のプロセスが残ったりしない

#### Acceptance Criteria
1. When MAKOTO の命令が台本から続けて来たとき（`\![unload,makoto]\![load,makoto]` など）, the areka shall 前の命令の途中でも断らず、書かれた順にすべて行う（仮定 5）。
2. If ゴーストの切り替え・シェルかバルーンの切り替え・ほかの読み直しの途中に台本から命令が来たとき, the areka shall 今の読み直しの命令と同じ判定で断り、状態と鎖を変えず、命令と理由を `warn` で 1 件記録する（仮定 5）。
3. When MAKOTO の操作の途中でシェルが切り替わったとき, the areka shall 最後に使うシェル側の DLL を新しいシェルのものにし、前のシェルの DLL を鎖に残さない。
4. When MAKOTO の操作の途中でゴーストが終わるか切り替わるとき, the areka shall 残りの操作を取りやめて `info` で記録し、`makoto-dll-host` の終わり方の決まり（待つ上限と SHIORI の片付けの順）を延ばさず、補助のプロセスを残さない。
5. If 終了の途中に命令が来たとき, the areka shall DLL を載せず、`debug` で記録する。
6. When 更新の後の読み直し・`\![reload,ghost]`・`\![reload,shiori]`・ゴーストの切り替えでゴーストを起こし直したとき, the areka shall 前の状態を引き継がず、付いている状態で始め、起動と同じ決まりで鎖を組む（仮定 8）。

### Requirement 6: 失敗しても会話を続け、記録を残す
**Objective:** As a ゴーストの作者, I want 付け外しの結果と失敗の理由が記録に残ること, so that 変換が効かないときに原因を調べられる

#### Acceptance Criteria
1. If 命令か付け直しで DLL の読み込みに失敗したとき, the areka shall `makoto-dll-host` の決まりどおりその DLL を鎖から外して `error` で記録し、残りの DLL の翻訳と会話を続ける。前の DLL へは戻さない。
2. If DLL の `unload` か補助のプロセスの終了に失敗したとき, the areka shall `warn` で記録し、残りの DLL の片付けと、続く載せる操作を行う。
3. If 降ろし終えるのを待つ時間が上限（値は設計で決める）に達したとき, the areka shall その補助のプロセスを終わらせ、`warn` で記録し、続く操作へ進む（仮定 7）。
4. When 操作を始めたときと終えたとき, the areka shall ゴースト・操作の種類・きっかけ（台本・MCP・シェルの切り替え・シェルの読み直し）を `info` で 1 件ずつ記録する。終えたときは、鎖に入れた DLL の本数も書く。
5. If 付け直しか命令の操作を始められないとき, the areka shall 理由を `error` で 1 件記録し、会話を続ける。

### Requirement 7: MCP の `reload` から読み直す
**Objective:** As a AI エージェントでゴーストを作る作者, I want MCP の `reload` に `target: "makoto"` を渡して読み直すこと, so that 辞書を書き換えた後の確認を自動で進められる

#### Acceptance Criteria
1. When MCP の `reload` が `target: "makoto"` で呼ばれたとき, the areka shall 指定されたゴーストに `\![reload,makoto]` と同じ操作を行う。
2. When 7.1 の操作を受け付けたとき, the areka shall 読み直しの終わりを待たず、ほかの `target` と同じ形の `OK:reload requested…` で答える。
3. If ゴーストの切り替え・シェルかバルーンの切り替え・ほかの読み直し・MAKOTO の操作・更新・インストールの途中に `target: "makoto"` で呼ばれたとき, the areka shall ほかの `target` と同じ `NG:Cannot reload now…` で答え、理由を `warn` で記録し、鎖を変えない。
4. When 7.1 の操作で DLL の読み込みに失敗したとき, the areka shall その失敗を、答えの `since_id` を使った `get_log`（`log_type=error`）で読めるようにする。
5. The areka shall `NG:Reloading makoto is not supported yet` の答えを返さない。

### Requirement 8: 今の動きを変えない
**Objective:** As a MAKOTO を使わないゴーストの利用者, I want 今までどおりに動くこと, so that この変更でシェルの切り替えや会話が遅くならない

#### Acceptance Criteria
1. While 付け直しの前と後の鎖の DLL がどちらも 0 本の間, the areka shall 台詞とシェルの切り替えの動きを変えず、補助のプロセスを起こさない。
2. The areka shall ほかの `\![reload,…]` と MCP のほかの `target` の、受け付ける綴り・断る条件・答え・送るイベントを変えない。
3. The areka shall `\![reload,aigraph]`・`\![load,shiori]`・`\![unload,shiori]` を、今と同じく拾わない。

### Requirement 9: 決定論のテスト
**Objective:** As a areka の開発者, I want 状態の移り変わりを本物の DLL なしで確かめられること, so that 後の変更で壊れたことにすぐ気付ける

#### Acceptance Criteria
1. The areka shall 次の判断を、補助のプロセスを使わない決定論のテストで固定する: ⑴ 2 つの状態と 3 つの命令の組み合わせ 6 通り、⑵ 続けて来た命令の順、⑶ 命令がゴースト側とシェル側の両方に効くこと、⑷ シェルの切り替えと読み直しの後の付け直し（外してある場合・使う DLL が無い場合・取りやめた場合を含む）、⑸ 要件 5 の重なりの各場合、⑹ 読み込みの失敗と、降ろす待ちの上限、⑺ MCP の答えと断り。
2. The 付け直しのテスト shall シェルの切り替えの後に前のシェルの DLL が使われると失敗する。
3. The areka shall 2 体のゴーストの片方だけに命令を送り、もう片方の鎖が変わらないことをテストで固定する。
4. The areka shall 試験用の MAKOTO の DLL を本物の補助のプロセスで動かす通しのテストで、外す・載せる・読み直すの後の台詞と、前の補助のプロセスが残らないことを確かめる。

### Requirement 10: 台帳・文書・実機の確認
**Objective:** As a areka の開発者, I want 対応した命令と決めたことが台帳と文書に載ること, so that `check_script` が正しく答え、互換の根拠を後から調べられる

#### Acceptance Criteria
1. When `check_script` が 3 つの命令を含む台本を調べるとき, the areka shall それらを知らない命令と答えない。
2. When 実装が済んだとき, the 網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` shall 3 つの命令の行を実装済みとし、担当をこの spec に直した説明を持つ。
3. When 実装が済んだとき, the 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` shall 「トランスレータ」のページの行の説明を、付け外しまで実装済みの内容に合わせて持つ。
4. When 実装が済んだとき, the `doc/compat-architecture.md` shall §8 に、ukadoc に書かれていない点の areka の決まり（命令が両側に効くこと、続けて書いたときと重なったときの扱い、外してある状態がシェルの切り替えでは続き、ゴーストを起こし直すと戻ること、シェルの切り替えと読み直しの後の付け直し、読み直しの間の台詞、イベントを送らないこと）を持つ。
5. When 実装が済んだとき, the 開発者 shall Windows の実機で、試験用の DLL か YAYA as MAKOTO を置いたゴーストを使い、⑴ 3 つの命令の後の台詞、⑵ MAKOTO の違う 2 つのシェルの切り替え、⑶ 辞書を書き換えた後の MCP の `reload`、⑷ 更新の後の読み直し、⑸ 操作の後に前の補助のプロセスが残らないことを確かめる。

## 確かめていないこと
この要件は Linux の環境で、コードと文書を読んで書いた。areka のビルドもテストも行っていない。

- SSP での 3 つの命令の動き（片側だけに効くか、続けて書いたときの順、外してある間のシェルの切り替え）。
- SSP が、シェルの切り替えと読み直しで MAKOTO を付け直すかどうか。
- DLL を降ろすのにかかる時間。`makoto-dll-host` の設計は 100 ミリ秒までと見込み、Windows で測ることにしている。
- 更新の後の読み直しが起動時の鎖を組むこと。brief の見込みと `makoto-dll-host` の要件 5.7 をもとに書いた。上流に実装が無いので、動かして確かめられない。
