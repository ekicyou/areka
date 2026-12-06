# Requirements Document

## Project Description (Input)
**誰が困っているか**: SSP から乗り換えて、2 体以上のゴーストを並べて使いたい利用者と、台本で相方のゴーストを呼ぶゴーストの作者（ukadoc の記述例は `\![call,ghost,Emily/Phase4.5]`）。

**今の状況**: 完了 `multi-ghost-runtime`（席の集まり・2 体目を起こす口）と完了 `multi-ghost-closing`（席ごとの終わり・席ごとの切り替え・並びの記憶と復元）で、2 体以上のゴーストが同じプロセスで動けるようになった。しかし利用者が 2 体目を起こす手段が無い（右クリックのメニューに「他のゴーストを呼ぶ」が無く、2 体目は検査用の入口と前回の並びの復元からしか起きない）。台本の `\![call,ghost,…]` は知らない命令として扱われ、`check_script` も知らない命令と答える。呼ぶ・呼ばれる・周りへの知らせのイベント（`OnGhostCalling`・`OnGhostCalled`・`OnGhostCallComplete`・`OnOtherGhostBooted`・`OnOtherGhostClosed`・`OnOtherGhostChanged`）はどれも送られない。さらに、2 体以上が動いているとき、ある席の切り替えを受け付けてから切り替え先を起こすまでの間にほかの席が同じゴーストへの切り替えを受け付けると、同じゴーストが 2 つの席で起きうる（細い競合・実機では未観測）。

**何を変えるか**: 右クリックのメニューの「他のゴーストを呼ぶ」と台本の `\![call,ghost,ゴースト名(,--option=raise-event)]`（`lastinstalled`・`random` を含む）で、今のゴーストを残したまま別のゴーストを隣に起こせるようにする。6 つのイベントを ukadoc の Reference の並びで送り、`OnGhostCalled` が 204 なら `OnBoot` に落とす。呼べなかったときはメッセージボックスを出さずにゴーストの台詞で伝わるようにする。`check_script` が `\![call,ghost]` を知っている命令として答える。同じゴーストが 2 つの席で同時に起きることを、受け付け・既定への戻し・2 体目を起こす口（呼ぶ入口を含む）が共有する 1 つの規則で防ぐ。1 体だけで使う今の使い方は今と同じに動く。

## Introduction

本 spec は、areka（ベースウェア）で利用者と台本が他のゴーストを「呼ぶ」働きと、呼ぶ・呼ばれる・周りへの知らせのイベントを定める。土台の `multi-ghost-runtime` が作った「席を 1 つ足して起こす」口と、`multi-ghost-closing` が作った席ごとの終わり・切り替え・並びの記憶の上に、メニューと台本の入口・名前の解決・6 つのイベント・失敗の伝え方を載せる。あわせて、席の行き先の判定の競合（同じゴーストが 2 つの席で起きうる件）を直す。

意味論は ukadoc を正典とする。ukadoc（`\![call,ghost,ゴースト名(,--option=raise-event)]`）: ゴースト名で指定されたゴーストを呼び出す。`lastinstalled` で最後にインストールしたゴースト、`random` でランダム。`--option=raise-event` を付けるとメニューから操作した場合と同じく `OnGhostCalling` が通知され、付けなければ通知されない（SSP 2.4.74 以降）。ukadoc（`OnGhostCalled`）: SSP では、スクリプトが返されなかった（204）場合、続けて `OnBoot` が発生する。ukadoc（`OnOtherGhostBooted`）: 呼び出したゴーストに `OnGhostCallComplete` が発生するタイミングで、無関係なゴーストに発生する。

ukadoc で読めない点（知らせの順・失敗の伝え方・もう動いているゴーストを呼んだとき・周りへの知らせを送らない場面など）は areka が決め、`doc/COMPAT_ARCHITECTURE.md` §8 に行として残す。本 spec の下書きの段では SSP を測っていない。SSP で手で再現できる点は要件討議の前に SSP/2.9.42 の MCP で測り、結果で要件を直す（「未決の点」を参照）。

**下書きの前提**: brief の「議題」と、brief から決まらない点は、各受け入れ基準に「（仮定: …）」と書いた形で下書きした。末尾の「未決の点」に議題として並べる。

## Boundary Context

- **In scope**:
  - 右クリックのメニューの「他のゴーストを呼ぶ」（ゴーストの一覧・もう動いているゴーストの見せ方・項目名の SHIORI リソース `callghostrootbutton.caption`）。
  - 台本の `\![call,ghost,ゴースト名(,--option=raise-event)]` の受け取りと、ゴースト名の解決（descript の `name`・フォルダ名・`lastinstalled`・`random`）。
  - 6 つのイベント（`OnGhostCalling`・`OnGhostCalled`・`OnGhostCallComplete`・`OnOtherGhostBooted`・`OnOtherGhostClosed`・`OnOtherGhostChanged`）の場面・Reference・届け先・順。`OnGhostCalled` の 204 から `OnBoot` への落ち。
  - 呼べなかったとき（名前が無い・解決できない・もう動いている・読めない・SHIORI が起きない）の記録とゴーストの台詞での伝え方。
  - 呼ばれたゴーストを起動中の印と「最後に使ったゴースト」の並びへ入れること（次の起動で並びが戻る）。
  - 起動オプション `--option callghost` を「2 体目として呼ぶ」形へ移すかどうか（仮定: 移す）。
  - 件 1: 同じゴーストが 2 つの席で同時に起きないこと（受け付け・既定への戻し・2 体目を起こす口の判定を 1 つの規則にそろえる）と、その競合を再現する決定論のテスト。
  - `check_script` の命令の表と見本・網羅台帳（`sakura-script.toml` の `\![call,ghost]` の行・`shiori.toml` の 6 つのイベントの行）・`doc/COMPAT_ARCHITECTURE.md` §8 の行・説明書 `dist/README.txt` の該当の行。
- **Out of scope**:
  - 席の集まり・識別子・窓とバルーンの作りと置き場所・結線・知らせの送り主・`get_active_ghost_list` の作り（完了 `multi-ghost-runtime`）。
  - 1 体だけの終了・「すべて終了」・`OnCloseAll`・OS のシャットダウン・並びの記憶と復元の仕組みそのもの（完了 `multi-ghost-closing`）。本 spec はその上に周りへの知らせを足すだけで、止まり方を変えない。
  - 他のゴーストの台詞を聞く・他のゴーストへイベントを投げる働き（`OnOtherGhostTalk`・`\![set,otherghosttalk]`・`\![raiseother]`＝0.3.0 の覚え書き「ゴースト同士の掛け合い」）。
  - 消滅の知らせ `OnOtherGhostVanished`（消滅は予約）。
  - 呼んだ履歴のメニュー（`callghosthistorybutton.caption`）（仮定: 範囲外・未決の点 3）。
  - `activeghostlist` のプロパティ（`property-catalog-lists`）。
  - ゴーストの UUID での指定（ukadoc の SSP 2.9.35 の追記）（仮定: 範囲外・`\![change,ghost]` も UUID を受けない・未決の点 6）。
  - 1 体だけのときの切り替え・起動の振る舞い（件 1 の範囲外＝今と同じ）。
- **Adjacent expectations**:
  - `multi-ghost-runtime` の「席を 1 つ足して起こす」口と、2 体目の窓とバルーンの置き場所の決めを前提にし、作り直さない。呼ばれたゴーストはその口で起きる。
  - `multi-ghost-closing` の席ごとの終わり・切り替え・既定への戻し・並びの記憶の決まり（その要件 1・6・7・8）を保つ。`OnOtherGhostClosed`・`OnOtherGhostChanged` はその流れの上で周りへ送るだけにする。
  - 完了 `ghost-change-name-resolution` のゴースト名の解決（descript の `name` → フォルダ名・`lastinstalled`・`random`）を使い回し、`\![change,ghost]` と `\![call,ghost]` で同じ名前が同じゴーストを指す。
  - 同じウェーブ C35 との約束（roadmap「ウェーブ編成」C35）: 本 spec は本体の `main.rs` に触らない（メニューの枠は `ghost_frame::register` の中か `menu/mod.rs` から登録する）。kanade は `change.rs`・`schedule/boot.rs` だけを触り、`msg.rs`・`actor.rs`・`lib.rs` に触らない。areka-session の `reload.rs`・areka-mcp に触らない。`Cargo.lock` に触らず、emo-text に新しいソースファイルを足さない。`dist/README.txt`・網羅台帳は兄弟と別々の行、`doc/COMPAT_ARCHITECTURE.md` は §8 に行を足すだけにする。（注: 6 つのイベントの許可の表と組み立て、項目名のリソースの許可の表は kanade の `schedule/events.rs`・`schedule/resources.rs` に在り、約束の一覧に無い＝未決の点 9）

## Requirements

### Requirement 1: メニューの「他のゴーストを呼ぶ」
**Objective:** As a 2 体以上のゴーストを並べたい利用者, I want 右クリックのメニューから別のゴーストを選んで今のゴーストの隣に起こせること, so that SSP と同じ操作でゴーストを並べられる

#### Acceptance Criteria
1. The areka shall 各ゴーストの右クリックのメニューに「他のゴーストを呼ぶ」の項目を出し、その下に、メニューの「ゴースト」（切り替え）と同じゴーストの一覧を同じ名前（descript の `name`、無ければフォルダ名）と同じ順で並べる。
2. When 「他のゴーストを呼ぶ」の一覧でどの席でも動いていないゴーストが選ばれたとき, the areka shall メニューを出したゴーストを残したまま、選ばれたゴーストを新しい席で起こす（要件 4〜6 のイベントの流れで）。
3. While あるゴーストがいずれかの席で動いている間（切り替えや呼び出しの途中の行き先を含む・要件 10）, the areka shall 「他のゴーストを呼ぶ」の一覧でそのゴーストに印（チェック）を付け、選べない形で出す（仮定: 議題 1 は「印を付けて選べない形」・未決の点 1）。
4. The areka shall 「他のゴーストを呼ぶ」の項目名を、メニューを出したゴーストの SHIORI リソース `callghostrootbutton.caption` が返せばその文字列、返さなければ既定の名前「他のゴーストを呼ぶ」で出す（ほかの項目名のリソースと同じ決まり）。
5. When メニューの「他のゴーストを呼ぶ」からゴーストを呼ぶとき, the areka shall メニューを出したゴーストへ `OnGhostCalling`（Reference1＝`manual`）を送る（ukadoc の「メニューから切り替え操作をした場合と同じく `OnGhostCalling` が通知される」）。

### Requirement 2: 台本の `\![call,ghost,…]`
**Objective:** As a ゴーストの作者, I want 台本の `\![call,ghost,ゴースト名]` で相方のゴーストを呼べること, so that SSP 向けに書いた掛け合いの起動がそのまま動く

#### Acceptance Criteria
1. When 再生中の台本に `\![call,ghost,ゴースト名]` が現れたとき, the areka shall その台本を再生しているゴーストを残したまま、ゴースト名が指すゴーストを新しい席で起こす。
2. When `\![call,ghost,ゴースト名,--option=raise-event]` が現れたとき, the areka shall 呼ぶゴーストへ `OnGhostCalling`（Reference1＝`automatic`）を送ってから呼ぶ（仮定: 台本からの呼び出しは、今の `\![change,ghost,…,--option=raise-event]` が `OnGhostChanging` の Reference1 を `automatic` にするのと同じ）。
3. When `--option=raise-event` を付けない `\![call,ghost,ゴースト名]` が現れたとき, the areka shall `OnGhostCalling` を送らずに呼ぶ（ukadoc の「指定しない場合は通知されない」）。
4. If `\![call,ghost]` のゴースト名が空のとき, the areka shall 何も呼ばず、空であることを記録し、台本の残りを今の再生のとおり続ける。
5. If `\![call,ghost,…]` に知らないオプションが付いているとき, the areka shall 知らないオプションを記録して無視し、残りの指定で呼ぶ（今の `\![change,ghost]` と同じ）。
6. When `\![call,ghost,…]` を受け取ったとき, the areka shall 次の刻みを待たずに呼び出しを始める（呼び出しの始まりを刻みの省略で遅らせない）。
7. The areka shall `\![call,ghost,…]` を、台本の出どころ（ゴースト自身・SSTP ほか）で断らない（ukadoc に出どころの制限が無い）。

### Requirement 3: 呼ぶゴーストの名前の解決
**Objective:** As a ゴーストの作者, I want `\![call,ghost]` のゴースト名が `\![change,ghost]` と同じ決まりで解決されること, so that 同じ名前で同じゴーストを指せる

#### Acceptance Criteria
1. The areka shall `\![call,ghost,ゴースト名]` のゴースト名を、`\![change,ghost,…]` と同じ決まり（descript の `name` が合うゴースト → フォルダ名が合うゴースト）で解決する。
2. When ゴースト名が `lastinstalled` のとき, the areka shall 最後にインストールしたゴーストを呼ぶ相手とする（`\![change,ghost,lastinstalled]` と同じ控えを使う）。
3. When ゴースト名が `random` のとき, the areka shall いずれかの席で動いているゴースト（切り替えや呼び出しの途中の行き先を含む）を候補から外し、残りから 1 体を選ぶ。
4. If `random` の候補が 1 体も残らないとき, the areka shall 何も呼ばず、要件 9 の「呼べなかった」として扱う（仮定: `\![change,ghost,random]` のように今のゴーストへ落とさない＝今のゴーストはもう動いている）。
5. Where ゴースト名が `sequential` のとき, the areka shall それを特別な名前として扱わず、ふつうのゴースト名として解決する（仮定: ukadoc の `\![call,ghost]` は `lastinstalled`・`random` だけを挙げる・未決の点 7）。

### Requirement 4: 呼ぶゴーストへの `OnGhostCalling` と呼び出しの進み方
**Objective:** As a ゴーストの作者, I want 呼ぶ指示のときに ukadoc どおり `OnGhostCalling` が届くこと, so that 相方を呼ぶ前の台詞を言わせられる

#### Acceptance Criteria
1. When メニューからの呼び出し、または `--option=raise-event` 付きの `\![call,ghost]` で呼び出しが指示されたとき, the areka shall 呼ぶゴーストへ `OnGhostCalling` を、Reference0＝呼ばれるゴーストの本体側の名前、Reference1＝`manual`（メニュー）／`automatic`（台本）、Reference2＝呼ばれるゴーストの名前、Reference3＝呼ばれるゴーストのフォルダの絶対パスで送る（仮定: ukadoc の「呼び出すゴースト」は呼ばれる側を指すと読む＝`OnGhostChanging` の Reference0・2・3 が切り替え先を指すのと同じ・未決の点 8）。
2. When 呼ぶゴーストが `OnGhostCalling` にスクリプトを返したとき, the areka shall それを今の `OnGhostChanging` の台詞と同じ決まりで再生し、再生が終わって（完了か中断）から呼ばれるゴーストを起こす（仮定: 切り替えと同じく台詞の後に起こす・未決の点 8）。
3. If `OnGhostCalling` の台詞の再生中に利用者が中断したとき、または呼ぶゴーストへ終了が指示されたとき, the areka shall 今の切り替えの取りやめと同じ決まりで呼び出しを取りやめ、取りやめたことを理由つきで記録する（仮定: 切り替えの前例に合わせる）。
4. When 呼ぶゴーストが `OnGhostCalling` にスクリプトを返さなかったとき（204）, または `OnGhostCalling` を送らない呼び出しのとき, the areka shall 待たずに呼ばれるゴーストを起こす。
5. If 呼ぶゴーストが止まりかけ（終わりの握手の途中）か、自分の席の切り替えの途中のとき, the areka shall 呼び出しを受け付けず、断ったことを理由つきで記録する。

### Requirement 5: 呼ばれたゴーストの起動と `OnGhostCalled`
**Objective:** As a ゴーストの作者, I want 呼ばれたゴーストに ukadoc どおり `OnGhostCalled` が届き、204 なら `OnBoot` に落ちること, so that 呼ばれたときだけの挨拶と、ふつうの起動の挨拶を使い分けられる

#### Acceptance Criteria
1. When 呼ばれたゴーストが起きるとき, the areka shall そのゴーストへ、ふつうの起動の `OnBoot` の代わりに `OnGhostCalled` を、Reference0＝呼んだゴーストの本体側の名前、Reference1＝呼んだゴーストの `OnGhostCalling` の台本（送らなかった・204 のときは空）、Reference2＝呼んだゴーストの名前、Reference3＝呼んだゴーストのフォルダの絶対パス、Reference4〜6＝空、Reference7＝呼ばれたゴーストのシェル名（今の `OnGhostChanged` の Reference7 と同じ形）で送る。
2. When 呼ばれたゴーストが `OnGhostCalled` にスクリプトを返さなかったとき（204）, the areka shall 続けてそのゴーストへ `OnBoot` を送る（Reference6・7 は前回きれいに終わった扱いの値）。
3. When 呼ばれたゴーストが `OnGhostCalled` にスクリプトを返したとき, the areka shall それを起動の台詞として再生し、`OnBoot` を送らない。
4. Where 呼ばれたゴーストに起動の記録が無いとき（初めての起動）, the areka shall `OnGhostCalled` を送らず、今の起動の根の決まりどおり `OnFirstBoot`（204 なら `OnBoot`）を送る（`doc/COMPAT_ARCHITECTURE.md` §8 の「起動の根は常に 1 つ・初回起動を最優先」の行）。
5. The areka shall 呼ばれたゴーストへ、起動の根（`OnGhostCalled`・`OnFirstBoot`・`OnBoot`）のほかは、1 体目の起動と同じ起動のイベントを同じ順で送る。
6. The areka shall 呼ばれたゴーストの窓とバルーンを、2 体目を起こす口の今の置き場所の決めで出し、呼んだゴーストの窓・台本の再生・アニメーションを止めず、作り直さない。

### Requirement 6: 呼んだゴーストへの `OnGhostCallComplete` と周りへの `OnOtherGhostBooted`
**Objective:** As a ゴーストの作者, I want 呼んだ相手が起き終わったことを呼んだゴーストも無関係なゴーストも知れること, so that 相方が起きた後の掛け合いの続きや、周りの反応を書ける

#### Acceptance Criteria
1. When 呼ばれたゴーストが起動の台詞を終えたとき（台詞の再生の完了か中断・起動の根がどれもスクリプトを返さなかったときは起動のイベントを送り終えたとき）, the areka shall 呼んだゴーストへ `OnGhostCallComplete` を、Reference0＝呼ばれたゴーストの本体側の名前、Reference1＝呼ばれたゴーストの起動の台本（無ければ空）、Reference2＝呼ばれたゴーストの名前、Reference7＝呼ばれたゴーストのシェル名で送る。
2. When `OnGhostCallComplete` を送るとき, the areka shall 呼んだゴーストでも呼ばれたゴーストでもない、動いている全部のゴーストへ `OnOtherGhostBooted` を、`OnGhostCallComplete` と同じ Reference0・1・2・7 で送る。
3. The areka shall `OnGhostCallComplete` を呼んだゴーストへ先に送り、続けて `OnOtherGhostBooted` をほかのゴーストへ席が起きた順に送る（仮定: 議題 2・未決の点 2）。
4. If 呼ばれたゴーストが起動の台詞を終える前に止まったとき, the areka shall `OnGhostCallComplete`・`OnOtherGhostBooted` を送らず、要件 9 の「呼べなかった」として扱う。
5. If `OnGhostCallComplete` を送る時点で呼んだゴーストがもう動いていないとき（止まった・別のゴーストへ切り替わった）, the areka shall `OnGhostCallComplete` を送らず、そのことを記録し、`OnOtherGhostBooted` は要件 6.2 のとおり送る（仮定: 切り替わった後の席の新しいゴーストにも送らない）。
6. Where 呼び出しでなく起きたゴーストのとき（起動の席・前回の並びの復元・検査用の入口・切り替え先）, the areka shall `OnGhostCallComplete`・`OnOtherGhostBooted` を送らない（仮定: ukadoc の `OnOtherGhostBooted` は呼び出しの `OnGhostCallComplete` と同じときだけ・未決の点 10）。

### Requirement 7: 周りへの `OnOtherGhostClosed`
**Objective:** As a ゴーストの作者, I want 並んでいたゴーストが 1 体で終わったことを残りのゴーストが知れること, so that 相方が帰ったときの台詞を書ける

#### Acceptance Criteria
1. When 2 体以上が動いている間に、あるゴーストの席が 1 体だけの終了で降ろされたとき（「終了」の握手・台本の `\-`）, the areka shall 残って動いている全部のゴーストへ `OnOtherGhostClosed` を、Reference0＝終わったゴーストの本体側の名前、Reference1＝終わったゴーストが最後に再生した台本（別れの台詞・`\-` を含む台本・無ければ空）、Reference2＝終わったゴーストの名前、Reference7＝終わったゴーストのシェル名で、席が起きた順に送る。
2. When SHIORI の失敗などで、既定のゴーストへ戻さずに席が降ろされたとき（既定のゴーストがほかの席で動いている・既定のゴーストも起きない）, the areka shall 残って動いている全部のゴーストへ `OnOtherGhostClosed`（Reference1＝空）を送る（仮定: 未決の点 11）。
3. While 「すべて終了」・最後の 1 体の「終了」・OS のシャットダウンで全部のゴーストが止まる間, the areka shall `OnOtherGhostClosed` を送らない（仮定: 全員が止まる場面では「他が終わった」の知らせを受けて話すゴーストが残らない）。
4. The areka shall 止まりかけ（終わりの握手の途中）のゴーストへ `OnOtherGhostClosed` を送らない。

### Requirement 8: 周りへの `OnOtherGhostChanged`
**Objective:** As a ゴーストの作者, I want 並んでいたゴーストが別のゴーストへ切り替わったことを残りのゴーストが知れること, so that 相方の入れ替わりに反応できる

#### Acceptance Criteria
1. When 2 体以上が動いている間に、ある席のゴーストが切り替わり、切り替え先のゴーストが起動の台詞を終えたとき, the areka shall その席でない動いている全部のゴーストへ `OnOtherGhostChanged` を、Reference0＝直前のゴーストの本体側の名前、Reference1＝切り替わったゴーストの本体側の名前、Reference2＝直前のゴーストの `OnGhostChanging` の台本（無ければ空）、Reference3＝切り替わったゴーストの起動の台本（無ければ空）、Reference4＝直前のゴーストの名前、Reference5＝切り替わったゴーストの名前、Reference6〜13＝空、Reference14＝直前のゴーストのシェル名、Reference15＝切り替わったゴーストのシェル名で、席が起きた順に送る。
2. When SHIORI の失敗でその席が既定のゴーストへ戻され、既定のゴーストが起動の台詞を終えたとき, the areka shall ほかの動いているゴーストへ `OnOtherGhostChanged`（Reference0・4・14＝落ちたゴースト、Reference2＝空）を送る（仮定: 既定への戻しも席の中の切り替えとして扱う・未決の点 11）。
3. While 1 体だけが動いている間, the areka shall `OnOtherGhostChanged` を送らない（受け取るゴーストが居ない）。
4. The areka shall 止まりかけのゴーストと、自分の席の切り替えの途中のゴーストへ `OnOtherGhostChanged` を送らない。

### Requirement 9: 呼べなかったときの伝え方
**Objective:** As a 利用者, I want 呼べなかったことがメッセージボックスでなくゴーストの台詞で分かること, so that 何が起きたか分かり、並べていたゴーストはそのまま使える

#### Acceptance Criteria
1. If 呼ぶ相手を決められなかったとき（ゴースト名に合うゴーストが無い・`lastinstalled` の控えが無いか指す先が無い・`random` の候補が無い）, the areka shall 何も起こさず、呼んだゴーストを動かし続け、理由と求められた名前を記録する。
2. If 呼ぶ相手がいずれかの席ですでに動いているとき（切り替えや呼び出しの途中の行き先を含む・呼んだゴースト自身を含む）, the areka shall 新しい席を起こさず、呼んだゴーストを動かし続け、断ったことを理由つきで記録する。
3. If 呼ばれたゴーストのフォルダ・バルーン・設定が読めない、または SHIORI が起きない・起動の途中で止まったとき, the areka shall 呼ばれたゴーストの席を残さず（窓・バルーン・SHIORI・中継のプロセスを残さない）、呼んだゴーストとほかの席を止めず、理由を記録し、その席を既定のゴーストへ戻さない（仮定: 呼び出しの失敗で利用者が求めていない既定のゴーストを足さない）。
4. The areka shall 呼べなかったことをメッセージボックスやダイアログで知らせない。
5. When 要件 9.1〜9.3 のどれかで呼べなかったとき, the areka shall 呼んだゴーストへ、呼べなかったことと理由と求められた名前を Reference に載せた知らせのイベントを送り、呼んだゴーストがスクリプトを返せばそれを再生する（仮定: ukadoc に呼び出しの失敗のイベントは無い＝areka が名前と Reference を決めて §8 に登記する areka の拡張のイベントとする・スクリプトを返さないゴーストでは記録だけが残る・未決の点 5）。
6. The areka shall 呼べなかった道のどれでも、記録を 1 件以上残す（記録の無い失敗の道を作らない）。

### Requirement 10: 同じゴーストを 2 つの席で起こさない（件 1）
**Objective:** As a 2 体以上のゴーストを並べる利用者, I want 切り替えと呼び出しがほぼ同時に重なっても同じゴーストが 2 体起きないこと, so that 1 つのゴーストの記憶や窓が 2 つに割れない

#### Acceptance Criteria
1. The areka shall どの時点でも、同じゴースト（同じフォルダ）を 2 つの席で同時に動かさない。
2. The areka shall 「行き先のゴーストがほかの席に居るか」の判定を 1 つの規則にまとめ、席の切り替えの受け付け（`random`・`lastinstalled` の候補の絞りを含む）・既定のゴーストへ戻す処理・2 体目を起こす口（メニューと台本の呼び出し・前回の並びの復元・検査用の入口）のすべてがその規則で判定する。
3. The areka shall ほかの席で切り替えや呼び出しの途中にある行き先のゴーストも「居る」と数える（仮定: 議題 4 は (i)・未決の点 4）。
4. When ある席の切り替えを受け付けた後、切り替え先が起きる前に、ほかの席が同じゴーストへの切り替え・既定への戻し・呼び出しを求めたとき, the areka shall 後から求めた方を「行き先がほかの席で動いている」として断り、理由つきで記録する。
5. If 要件 10.3 の数え方のために、切り替え先が起きなかった席を既定のゴーストへ戻せないとき（既定のゴーストがほかの席の途中の行き先に居る）, the areka shall `multi-ghost-closing` の要件 6.4 の「既定のゴーストがほかの席で動いている」と同じく、その席を降ろして記録する（仮定: (i) の帰結）。
6. The areka shall 判定のために出来事を 1 フレーム遅らせず、状態の持ち方で同じ刻みの中で決める。
7. The areka shall 二重起動の競合（2 つの席がほぼ同時に同じゴーストへの切り替え・既定への戻し・呼び出しを求める組み合わせ）と判定の分かれ目を、決定論のテストで再現して固める。
8. While 1 体だけが動いている間, the areka shall 切り替えと既定への戻しを今と同じ振る舞いで行う。

### Requirement 11: 呼ばれたゴーストの記憶と `--option callghost`
**Objective:** As a 2 体以上のゴーストを並べる利用者, I want 呼んで並べたゴーストが次の起動でも並んで戻ること, so that 毎回呼び直さずに済む

#### Acceptance Criteria
1. When 呼ばれたゴーストを起こすとき, the areka shall そのゴーストを起動中の印と「最後に使ったゴースト」の並びの末尾（起きた順）に、`multi-ghost-closing` の要件 7 の決まりで入れる（仮定: 呼ばれた席は前回の並びの復元と同じく App の範囲の記憶を書く）。
2. If 呼ばれたゴーストが起きなかったとき, the areka shall そのゴーストを起動中の印と並びから外し、並びのほかの項目を変えない。
3. Where 起動の引数でゴーストを指定して始まったプロセスか、読み取りだけの起動のとき, the areka shall 呼ばれたゴーストでも起動中の印と並びに触れない（`multi-ghost-closing` の要件 7.8 を保つ）。
4. When `--install` と `--option callghost` で起動し、入れたゴーストが 1 つ以上あるとき, the areka shall ふだんの選び方（前回の並びの復元を含む）で起動した後に、最後に入ったゴーストがどの席でも動いていなければ、起動の席のゴーストからそのゴーストを呼ぶ（`OnGhostCalling` は送らない・`OnGhostCalled` の Reference1＝空）（仮定: brief の申し送りどおり「2 体目として呼ぶ」形へ移す・未決の点 12）。
5. Where 最後に入ったゴーストが起動の席のゴーストとして起きたとき（置き場にそのゴーストだけ・前回の並びに居た）, the areka shall それを重ねて呼ばない。

### Requirement 12: `check_script`・網羅台帳・互換の文書・説明書
**Objective:** As a ゴーストの作者と areka の開発者, I want `\![call,ghost]` と 6 つのイベントの対応が道具と文書に正しく出ること, so that 台本の検査と互換の確かめがずれない

#### Acceptance Criteria
1. When `check_script` に `\![call,ghost,…]` を含む台本が渡されたとき, the areka shall `\![call,ghost]` を知らない命令として答えず、知っている命令として扱う（ゴーストは何もしない）。
2. The areka shall 網羅台帳の `\![call,ghost,…(,--option=raise-event)]` の行と、6 つのイベントの行を、実装した状態に直す。
3. The areka shall ukadoc で読めない点として areka が決めたこと（知らせの順・呼べなかったときの伝え方と知らせのイベント・もう動いているゴーストを呼んだとき・周りへの知らせを送らない場面・`OnGhostCalling` の Reference の読み・`sequential` と UUID の扱い・件 1 の判定）を `doc/COMPAT_ARCHITECTURE.md` §8 に行として足す。
4. The areka shall 説明書 `dist/README.txt` に、右クリックのメニューの「他のゴーストを呼ぶ」の説明を足し、`--option callghost` の行を要件 11.4 の振る舞いに直す（仮定: `multi-ghost-closing` が申し送ると書いた複数のゴーストのときの「終了」「すべて終了」と並びの復元の説明も、利用者が 2 体目を起こせるようになる本 spec で足す・未決の点 13）。

### Requirement 13: 1 体のときの振る舞い・記録・検証
**Objective:** As a 1 体だけで使う利用者と areka の開発者, I want 呼び出しを使わない限り今と同じに動き、どの判断も記録とテストで確かめられること, so that 新しい働きが今の使い方を壊さない

#### Acceptance Criteria
1. While 呼び出しを使わず 1 体だけが動いている間, the areka shall 起動・切り替え・終了のイベントと振る舞いを今と同じに保ち、6 つのイベントのどれも送らない。
2. The areka shall 呼び出しの受け付け・断り・取りやめ・失敗・完了と、周りへの知らせを送ったこと・送らなかった理由を、席の識別子とゴーストの名前つきで記録する。
3. The areka shall 6 つのイベントの Reference の並び・送る場面と送らない場面・送る順・`OnGhostCalled` の 204 から `OnBoot` への落ち・名前の解決の分かれ目を、決定論のテストで固める。
4. The areka shall 呼ばれたゴーストを MCP の `get_active_ghost_list` と宛先の解決に、ほかの席のゴーストと同じく含める（`multi-ghost-runtime` の作りを使う）。

## 未決の点（要件討議の議題）

下書きでは各項の「仮定」で書いた。答えで要件が変わるものだけを挙げる。★は SSP/2.9.42 の MCP で手で測れる点（要件討議の前に測る）。

1. ★もう動いているゴーストをメニューでどう見せるか（brief 議題 1）。仮定: 印を付けて選べない形（要件 1.3）。ほかの案＝一覧に出さない・印だけ付けて選べる（選べば要件 9.2 で断る）。
2. ★`OnGhostCallComplete` と `OnOtherGhostBooted` の順（brief 議題 2）。仮定: 呼んだゴーストが先、無関係なゴーストは席が起きた順（要件 6.3）。
3. 呼んだ履歴のメニュー（`callghosthistorybutton`）を本 spec に入れるか（brief 議題 3）。仮定: 入れない（範囲外）。
4. 件 1 の直し方（brief 議題 4）。仮定: (i) 途中の行き先も「居る」と数える（要件 10.3・10.5）。(ii) は `boot_into` の時点で確かめ直す形で、受け付け済みの切り替えの結果が後から変わる。
5. ★呼べなかったときの伝え方。ukadoc に失敗のイベントが無く、今の areka にも「呼んだゴーストの台詞で伝える」仕組みは無い（`\![change,ghost]` の名前の誤りは記録だけ）。仮定: areka の拡張の知らせのイベントを呼んだゴーストへ送る（要件 9.5）。ほかの案＝記録だけにする（SSP の振る舞いを測って決める）・既定のゴースト（emo2）の台詞で伝える。
6. ゴーストの UUID での指定（ukadoc の SSP 2.9.35 の追記）。仮定: 範囲外（`\![change,ghost]` も UUID を受けず、areka は descript の UUID を読まない）。
7. ★`\![call,ghost,sequential]` の扱い。仮定: 特別な名前にしない（要件 3.5）。
8. ★`OnGhostCalling` の Reference0・2・3 が指すもの（ukadoc の「呼び出すゴースト」）と、`OnGhostCalling` の台詞を待ってから起こすか。仮定: 呼ばれる側を指し、台詞の後に起こす（要件 4.1・4.2）。
9. 同じウェーブの約束と触るファイル: 6 つのイベントの許可の表と組み立ては kanade の `schedule/events.rs`、項目名のリソースの許可の表は `schedule/resources.rs` に在り、約束の「kanade は `change.rs`・`schedule/boot.rs` だけ」の外になる。`mcp-ssp-catch-up` のセッションと触る行を合わせるか、約束を広げるかを決める（要件の振る舞いは変わらない）。
10. ★`OnOtherGhostBooted` を呼び出し以外の起動（前回の並びの復元・検査用の入口）でも送るか。仮定: 送らない（要件 6.6）。
11. ★SHIORI の失敗で席が既定のゴーストへ戻る・降ろされるときの周りへの知らせ。仮定: 既定へ戻すときは `OnOtherGhostChanged`、降ろすときは `OnOtherGhostClosed`（要件 7.2・8.2）。
12. `--option callghost` を「2 体目として呼ぶ」形へ移すか（brief の申し送りと棚卸㊿の再測定）。仮定: 移す（要件 11.4・11.5）。移さないなら今の「起動するゴーストを選ぶ」のまま、説明書の行も今のまま。
13. 説明書へ複数のゴーストのときの「終了」「すべて終了」と並びの復元の説明を本 spec で足すか（`multi-ghost-closing` の要件の Boundary に「`ghost-call` の brief へ申し送る」とあるが、brief に申し送りの節が無い）。仮定: 足す（要件 12.4）。
