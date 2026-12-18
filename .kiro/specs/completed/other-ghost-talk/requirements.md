# Requirements Document

## Project Description (Input)
**誰が困っているか**: 2 体以上のゴーストを同時に起こして使う利用者と、ゴースト同士の掛け合いを書くゴーストの作者。

**今の状況**: 複数のゴーストを同時に出せるようになった（`multi-ghost-runtime`・`ghost-call`・`multi-ghost-closing`・`resident-ghost-rotation` は着地済み）が、並んだゴースト同士は互いに黙ったまますれ違う。ゴーストが台本に `\![raiseother,相手の名前,イベント名,…]` や `\![notifyother,…]` を書いても相手にイベントが届かず、利用者から見るとタグが消えたのと同じになる。`\![set,otherghosttalk,true]` で知らせを頼んだゴーストにも、隣のゴーストが喋ったときの `OnOtherGhostTalk` が来ない。送れなかったことを知らせる `OnRaiseOtherFailure`／`OnNotifyOtherFailure` も来ない。台本の検査（MCP の `check_script`）は 3 つのタグを「担当の無い命令」と報告し、網羅の台帳の 6 行はどれも absent のまま。

例: ゴースト A が「焼き芋が焼けたよ」と喋りながら `\![raiseother,Emily/Phase4.5,OnRoastedPotate,sweet potato]` を書く。SSP なら同時に起きている Emily が `OnRoastedPotate`（Reference0＝`sweet potato`）を受けて返事をするが、areka では何も起きない。

**何を変えるか**: ukadoc の定めどおりに、`\![raiseother]`・`\![notifyother]` で名指しした起きているゴーストへイベントを届け、送れなかった相手があれば送った側へ失敗のイベントを返す。`\![set,otherghosttalk,…]` を書いたゴーストへは、ほかのゴーストが喋る前または喋った後に `OnOtherGhostTalk` を届ける。UUID での宛先、待ち時間つきの一族（`\![timerraiseother]` ほか）、プラグイン宛ての一族は外す。

## Introduction

本 spec は、同時に起きているゴースト同士がイベントで話しかけ合えるようにする。足すのは次の 3 つの働きで、どれも ukadoc に定めがある。

1. ゴーストが台本で名指しした、ほかの起きているゴーストへイベントを送る（`\![raiseother]`・`\![notifyother]`）。
2. 送れなかった相手があれば、送った側へ失敗を知らせる（`OnRaiseOtherFailure`・`OnNotifyOtherFailure`）。
3. 知らせを頼んだゴーストへ、ほかのゴーストが喋る前または喋った後に知らせる（`\![set,otherghosttalk]`・`OnOtherGhostTalk`）。

イベントを投げて台本が返ったら再生する、という今の仕組みは壊さない。ベースウェアの側に、ゴースト同士のやり取りを判断して止めたり並べ替えたりする仕組みは足さない。ukadoc に書いていない所（下の「SSP に合わせる所」）は SSP の振る舞いを測って合わせ、測れなかった所は areka の裁量として決めて `doc/COMPAT_ARCHITECTURE.md` §8 に記録する。

この文書で使う語:

- **起きているゴースト**: 今の areka で席を持ち、SHIORI を読み込んでいるゴースト。交代モードで窓を隠しているゴースト（隠れているゴースト）も含む。
- **送り手**: `\![raiseother]`・`\![notifyother]` を台本に書いたゴースト。
- **受け手**: 送り手が名指ししたゴースト、または `OnOtherGhostTalk` の知らせを受けるゴースト。
- **ゴースト名**: ゴーストの `descript.txt` の `name`。
- **本体側名**: ゴーストの `descript.txt` の `sakura.name`。
- **受け付けられない席**: 終了の途中（止まりかけ）・ゴーストの切り替えの途中・「他のゴーストを呼ぶ」で起動の途中のゴーストの席。今の周りへの知らせ（`OnOtherGhostBooted` ほか）が送らない席と同じ。
- **順番待ちの隠れているゴースト**: 交代モードで、台本が待ち行列で順番を待っている隠れているゴースト。今の決まりでは、このゴーストへは時刻のイベントのほかのイベントを送らず、`ghost_swap_event_withheld` を記録する。
- **喋る**: ゴーストが、空でない台本をそのゴーストの窓で再生すること。文字を含まない台本（`\![bind,…]` だけの台本など）も喋ったことにする。204 や空の台本は喋ったことにしない（SSP で測って確かめた。`research.md` §11 の 10）。
- **SSP に合わせる所**: ukadoc に書いていないため、SSP で振る舞いを測って合わせる所。本書では【SSP に合わせる】と印を付け、測るまでの仮の決めを書く。測った結果が仮の決めと違えば、要件の議論でその結果に合わせて直す。

## Boundary Context

- **In scope**:
  - `\![raiseother,ゴースト名,イベント名,r0,r1,…]`・`\![notifyother,…]`（1 体の名前・バイト値 1 区切りの複数の名前・`__SYSTEM_ALL_GHOST__`）。
  - `OnRaiseOtherFailure`・`OnNotifyOtherFailure`（Reference0〜3 以降）。
  - `\![set,otherghosttalk,true|false|before|after]` と、ゴーストごとの値の寿命。
  - `OnOtherGhostTalk`（Reference0〜5）。Reference2 は今の areka に出どころのある種類（`break`・`sstp-send`・`owned`・`notranslate`）を埋める。
  - 交代モード（`resident-ghost-rotation`）の隠れているゴースト・受け付けられない席への宛先の扱い。
  - 台本の検査（MCP の `check_script`）の扱い、網羅の台帳の 6 行、`doc/shiori/fragments/events/` の該当の行の確かめと直し、`doc/COMPAT_ARCHITECTURE.md` §8 の記録。
- **Out of scope**:
  - UUID での宛先（`descript.txt` の値から MD5 で作る UUID）。`\![call,ghost]`・`\![change,*]`・プロパティ・起動オプションと同じ決まりで扱うので、ゴースト名を取るタグ全部をまとめる別の spec が持つ。本 spec では UUID の形の宛先を、名前に一致しない宛先として扱う。
  - `\![timerraiseother]`・`\![timernotifyother]`（待ち時間つきの一族。自分宛ての `\![timerraise]` と一緒に別の spec で扱う）。
  - `\![raiseplugin]`・`\![notifyplugin]` とプラグインの `descript.txt` の `otherghosttalk`（areka にプラグインが無い）。
  - `OnOtherGhostVanished`（予約のまま）・`\![set,othersurfacechange]`（同じ群だが別の知らせ）。
  - `OnOtherGhostTalk` の Reference2 の `communicate`・`remote`・`plugin-script`・`plugin-event`（出どころの spec が着地したときに、その spec が足す）。
  - `OnTranslate` の Reference1（同じ種類の語の並び。今は常に欠番）を `OnOtherGhostTalk` の Reference2 にそろえること。
  - 失敗の理由 `timecritical`・`passivemode`・`inductionmode`・`minimized` の出どころ（その状態を作る spec が持つ。本 spec はそれらの状態が分かるようになったら理由に載る形にしておく）。
  - 置き場（目録）のゴーストを名前で引く決まり（`ghost-call` の持ち物。フォルダ名の後追いを含む）。本 spec は起きているゴーストだけを、要件 1.5 の決まりで引く。
- **Adjacent expectations**:
  - `multi-ghost-runtime`・`multi-ghost-closing`・`ghost-call` が作った「ゴーストごとの独立（SHIORI・台本の再生・記憶・窓）」と「周りへの知らせの受け手の絞り（受け付けられない席を外す・起きた順に送る）」を前提にする。それらの振る舞いは変えない。
  - `resident-ghost-rotation` が作った交代モードの決まり（隠れているゴーストへも画面のイベントのほかは普通に送る・順番待ちの間は時刻のほかのイベントを送らない・待ち行列の順で再生する）を前提にし、変えない。ただし `\![raiseother]`・`\![notifyother]` だけは、要件 4.3〜4.8 の例外（台本が順番待ちのゴーストへも送る・`\![raiseother]` の返事を待ち行列の先頭側へ置く）を足す。`OnOtherGhostTalk` には例外を足さない（要件 6.10）。
  - `sakura-raise-directive` が作った `\![raise]`・`\![notify]`（自分宛て）の振る舞いは変えない。
  - 同じウェーブの spec との約束: 新しいモジュールの宣言は `areka-session` の `lib.rs` で行い、`ghost_session.rs`・`areka-session` の `bindings.rs` に触らない。kanade の `schedule/resources.rs` に触らない。依存のクレートを足さない。
  - 受け手の SHIORI が返した状態の番号（要件 3.6・3.7）を送り手まで運ぶために、`areka-shiori-client` で NOTIFY の応答の状態を読み、kanade がエラー応答を 204 に丸めている所を分ける。今その変更に頼っている振る舞い（自分宛ての `\![raise]`・`\![notify]` ほか）は変えない。

## Requirements

### Requirement 1: ほかのゴーストへイベントを送る（宛先）
**Objective:** As a ゴーストの作者, I want 台本で名指しした、同時に起きているほかのゴーストへイベントを送れること, so that ゴースト同士の掛け合いを台本だけで書ける

#### Acceptance Criteria
1. When 送り手の台本の再生が `\![raiseother,ゴースト名,イベント名,r0,r1,…]` に達したとき, the areka shall ゴースト名が一致する起きているほかのゴーストを受け手とし、イベント名のイベントを、第 4 引数以降を Reference0 から順に付けて送る。
2. When 送り手の台本の再生が `\![notifyother,ゴースト名,イベント名,r0,r1,…]` に達したとき, the areka shall 1 と同じ受け手へ、同じ Reference で、返事を使わない形（要件 2.2）でイベントを送る。
3. When ゴースト名の欄がバイト値 1 で区切られた複数の名前のとき, the areka shall 名前ごとに受け手を引き、書かれた順に送る。測った SSP/2.9.46 はこの形を扱わない（どこにも送らず、失敗のイベントも出さない）が、ukadoc の定めに従う。
4. When ゴースト名の欄が `__SYSTEM_ALL_GHOST__` のとき, the areka shall 送り手を除く起きているゴースト全員を、起きた順に受け手とする（送り手を含まないことは SSP で測って確かめた）。
5. The areka shall ゴースト名を、起きているゴーストのゴースト名（`descript.txt` の `name`）と字面で突き合わせ、フォルダ名や本体側名では引かない。置き場（目録）にあって起きていないゴーストは受け手にせず、起こさない。同じゴースト名のゴーストが 2 体以上起きているときは 1 体だけを受け手とし、交代モードなら表示中のゴースト、そうでなければ起きた順の先頭とする（ukadoc の UUID の宛先の決まりに倣う）。
6. When 名前が送り手自身のゴースト名と一致したとき, the areka shall その名前へは送らず、失敗のイベントにも含めず、送らなかったことを `debug!` で記録する（ukadoc の「起動している他のゴースト」に従う。SSP で測った振る舞いと同じ）。
7. If ゴースト名の欄がどの起きているゴーストとも一致しない（UUID の形の値を含む）とき, then the areka shall その名前へは送らず、要件 3 の失敗として扱い、名前を付けて `warn!` で記録する。
8. If `\![raiseother]`・`\![notifyother]` の引数にイベント名が無いとき, then the areka shall どのゴーストへも送らず、失敗のイベントも送らず、タグの字面を付けて `warn!` で記録する。
9. When 送り手がイベントを送ったとき, the areka shall 受け手の返事を待たずに送り手の台本の再生を続ける。

### Requirement 2: 受け手に届くイベントと返事
**Objective:** As a 受け手のゴーストの作者, I want ほかのゴーストから届いたイベントを普通のイベントと同じように受けて返事ができること, so that 届いたイベントに台本で応えられる

#### Acceptance Criteria
1. When `\![raiseother]` のイベントが受け手に届いたとき, the areka shall そのイベントを GET で受け手の SHIORI へ送り、返った台本を受け手の窓（受け手のバルーン）で再生する。
2. When `\![notifyother]` のイベントが受け手に届いたとき, the areka shall そのイベントを NOTIFY で受け手の SHIORI へ送り、返った値を再生せず捨てる。
3. The areka shall イベント名を ukadoc や areka の許可表に載っているかで絞らず、送り手が書いた名前のまま受け手へ送る。
4. The areka shall 受け手へ送るイベントの `Sender` を送り手の本体側名にし（SSP で測った値）、`SenderType` を `internal,raise` にする。自分宛ての `\![raise]` とは `Sender` で見分けられるようにする。
5. While 送り手の台本が外から来た台本（`SecurityLevel: external`）である間, the areka shall その台本の `\![raiseother]`・`\![notifyother]` で受け手へ送るイベントを `SecurityLevel: external` で送り、安全度を上げない。
6. When 受け手が別の台本を再生している最中に `\![raiseother]` の返事の台本が返ったとき, the areka shall その返事の台本で受け手の今の台本を置き換えて再生する（今、名前の決まっていないイベントの返事が今の台本を置き換えるのと同じ）。
7. When 送り手の台本が `\![raiseother]` に達する前に中断・置き換えで終わったとき, the areka shall 達していないタグのイベントを送らない。
8. When 送り手が `\![raiseother]` を書いた台本の後に新しい台本を始めたとき, the areka shall 既に送ったイベントとその返事を、送り手の台本が変わったことを理由に捨てない。

### Requirement 3: 送れなかったときの知らせ
**Objective:** As a 送り手のゴーストの作者, I want 名指しした相手にイベントが届かなかったことを知らされること, so that 相手が居ないときの台詞を台本で書ける

#### Acceptance Criteria
1. If `\![raiseother]` で送れなかった受け手が 1 体以上あったとき, then the areka shall 送り手へ `OnRaiseOtherFailure` を 1 回 GET で送り、返った台本を送り手の窓で再生する。
2. If `\![notifyother]` で送れなかった受け手が 1 体以上あったとき, then the areka shall 送り手へ `OnNotifyOtherFailure` を 1 回 GET で送り、返った台本を送り手の窓で再生する。
3. The areka shall 失敗のイベントの Reference を ukadoc どおりに組む: Reference0＝失敗の理由、Reference1＝失敗した宛先の名前（受け手が見つからなかった宛先は書かれた名前、受け手が見つかって失敗した宛先は受け手の本体側名。ukadoc の「ゴースト名または `\0` 名」を SSP で測った使い分け）、Reference2＝送ろうとしたイベント名、Reference3 以降＝送ろうとしたイベントの Reference。
4. When 1 つのタグで複数の宛先が失敗したとき（複数の名前・`__SYSTEM_ALL_GHOST__`）, the areka shall 失敗した宛先だけを書いた順（`__SYSTEM_ALL_GHOST__` は起きた順）に並べ、Reference0 の理由と Reference1 の名前をそれぞれバイト値 1 区切りの列にして、1 回の失敗のイベントにまとめる。
5. If 名前に一致する起きているゴーストが居ないとき, then the areka shall その宛先の理由を `notfound` とする。
6. If `\![raiseother]` の受け手の SHIORI が台本を返さなかったとき（204・エラーの状態など、中身のある台本でない返事）, then the areka shall その宛先の理由を受け手が返した状態の番号（例: `204`・`400`・`500`）とし、エラーの状態を 204 に丸めない（204 を失敗に数えることは SSP で測って確かめた）。
7. If `\![notifyother]` の受け手の SHIORI がエラーの状態（400 番台・500 番台）を返したとき, then the areka shall その宛先の理由を受け手が返した状態の番号とする。200 と 204 は送れたものとして扱う（204 を失敗に数えないことは SSP で測って確かめた）。
8. If 受け手の SHIORI が返事をせずに落ちた・返事の前に受け手が終わったとき, then the areka shall その宛先を失敗として扱い、理由を `notfound` とし、どちらだったかを記録に残す。
9. When `__SYSTEM_ALL_GHOST__` で送ったが送り手のほかに起きているゴーストが居なかったとき, the areka shall 失敗のイベントを送らず、受け手が居なかったことを `debug!` で記録する。【SSP に合わせる】
10. The areka shall `timecritical`・`passivemode`・`inductionmode`・`minimized` の理由を、その状態を作る spec が着地したときに、本 spec の要件を変えずに失敗の理由へ載せられる形にしておく。今の areka では、これらの理由を返さない。
11. While 送り手が受け付けられない席になっている間, the areka shall 送り手への失敗のイベントを送らず、送らなかったことを記録する。
12. When 失敗のイベントの返事の台本が返ったとき送り手がまだ別の台本（`\![raiseother]`・`\![notifyother]` を書いた台本など）を再生している最中なら, the areka shall 送り手の今の台本を置き換えず、今の台本が終わってから返事の台本を再生する。

### Requirement 4: 受け付けられない席・交代モードの宛先
**Objective:** As a 複数のゴーストを起こしている利用者, I want 終わりかけや切り替え中のゴーストへの掛け合いがほかの知らせと同じ決まりで扱われ、交代モードでは話しかけられたゴーストが次に答えること, so that ゴースト同士の掛け合いで終了や切り替えが乱れず、交代モードでも掛け合いが続く

#### Acceptance Criteria
1. If 名前に一致するゴーストが受け付けられない席にあるとき, then the areka shall そのゴーストへイベントを送らず、その宛先の理由を `notfound` として要件 3 の失敗に含める。
2. When `__SYSTEM_ALL_GHOST__` で受け手を引くとき, the areka shall 受け付けられない席のゴーストを受け手に入れず、失敗にも数えない。
3. While 交代モードの間, the areka shall 隠れているゴーストへも、台本が待ち行列で待っているゴーストを含めて、`\![raiseother]`・`\![notifyother]` のイベントを送る。台本が順番待ちのゴーストへ時刻のほかのイベントを送らない今の決まりは、この 2 つのタグのイベントには当てはめない。
4. When 隠れているゴーストが `\![raiseother]` のイベントへ中身のある台本を返したとき, the areka shall その返事の台本を待ち行列の先頭側（切り替え・「他のゴーストを呼ぶ」の予約と、先に返った `\![raiseother]` の返事の後、普通の台本の前）に置き、表示中のゴーストの今のトークが終わったら、そのゴーストへ表示を切り替えて再生する。表示中のゴーストの今のトークは切らない。
5. While 交代モードの間, the areka shall 送り手が隠れているゴーストであることを理由に、送り手の `\![raiseother]`・`\![notifyother]` を止めない。
6. When 4 の返事の台本を返したゴーストの台本が既に待ち行列で待っていたとき, the areka shall 待っていた台本を返事の台本と入れ替えて捨て、捨てたことを記録する（1 体のゴーストが待ち行列に持つ台本は 1 本のまま）。
7. If 隠れているゴーストが `\![raiseother]` のイベントへ 204 など中身のある台本でない返事をしたとき, then the areka shall 待ち行列を変えず、そのゴーストの待っている台本を残す（送り手への失敗は要件 3.6）。
8. The areka shall `\![notifyother]` のイベントを隠れているゴーストへ届けるだけにし、待ち行列を変えない。

### Requirement 5: 喋った知らせの設定（`\![set,otherghosttalk]`）
**Objective:** As a ゴーストの作者, I want 自分のゴーストがほかのゴーストの喋りを知らされるかどうかとその時を、台本で決められること, so that 相槌や茶々を入れるゴーストを書ける

#### Acceptance Criteria
1. The areka shall 起きているゴーストごとに `otherghosttalk` の値を持ち、ゴーストが起きた時点の値を `false` とする。
2. When ゴーストの台本の再生が `\![set,otherghosttalk,値]` に達したとき, the areka shall そのゴーストの値を書かれた値に変える。値は `true`・`false`・`before`・`after` の 4 つで、`true` は `after` と同じに扱う。
3. If `\![set,otherghosttalk]` の値が 4 つのどれでもない・値が無いとき, then the areka shall そのゴーストの値を変えず、書かれた字面を付けて `warn!` で記録する。
4. When ゴーストが終了したとき・ほかのゴーストへ切り替わったとき・同じゴーストの SHIORI を読み直したとき, the areka shall そのゴーストの席の値を `false` に戻す。
5. The areka shall あるゴーストの `otherghosttalk` の値を、ほかのゴーストの値と別に持ち、あるゴーストの設定でほかのゴーストの値を変えない。
6. The areka shall `otherghosttalk` の値を記憶に書かず、次の起動へ持ち越さない。

### Requirement 6: ほかのゴーストが喋ったときの知らせ（`OnOtherGhostTalk`）
**Objective:** As a 知らせを頼んだゴーストの作者, I want 同時に起きているほかのゴーストが喋る前または喋った後に、何を喋ったかを受け取れること, so that 隣のゴーストの話に合わせて返事ができる

#### Acceptance Criteria
1. When あるゴーストが喋り終えたとき, the areka shall `otherghosttalk` が `after`（または `true`）のほかの起きているゴーストへ、起きた順に `OnOtherGhostTalk` を GET で送り、返った台本をそれぞれの受け手の窓で再生する。
2. When あるゴーストが喋り始める直前, the areka shall `otherghosttalk` が `before` のほかの起きているゴーストへ、起きた順に `OnOtherGhostTalk` を GET で送り、返った台本をそれぞれの受け手の窓で再生する。`before` の受け手へは、喋り終えたときに知らせを送らない。
3. The areka shall 喋る側のゴーストの台本の再生を、`before` の受け手の返事を待つために遅らせない。受け手の返事は受け手の窓で、喋る側の再生と並んで出る。
4. The areka shall 「喋り始める」「喋り終えた」を、利用者から見て台本が窓に出始めた時・出し終えた時とする。交代モードで隠れているゴーストの台本が順番を待っている間は、喋り始めたことにしない。
5. The areka shall `OnOtherGhostTalk` の Reference を ukadoc どおりに組む: Reference0＝喋ったゴーストのゴースト名、Reference1＝喋ったゴーストの本体側名、Reference2＝喋りの種類、Reference3＝喋った台本を返したイベント名、Reference4＝喋った台本の全文、Reference5＝そのイベントに渡された Reference をバイト値 1 で区切った列。
6. The areka shall `OnOtherGhostTalk` の Reference2 に、今の areka で出どころの分かる種類を、当てはまるものだけカンマ区切りで入れる: 利用者の中断で途中で終わった喋りの `after` の知らせには `break`、MCP の `sakurascript` で送られた台本には `sstp-send,owned`（SSP で測った値）、SHIORI が翻訳しない指定を付けて返した台本には `notranslate`。当てはまる種類が無ければ Reference2 を空にする。
7. When 喋った台本がイベントの返事でないとき（MCP の `sakurascript` で送られた台本など）, the areka shall Reference3 と Reference5 を空にする。
8. The areka shall 喋った台本の出どころを問わず（イベントの返事・起動や終了の台詞・`\![raiseother]` の返事・`OnOtherGhostTalk` の返事・MCP から送られた台本）、要件 6.1・6.2 の知らせを送る（MCP から送られた台本も知らせることは SSP で測って確かめた）。
9. The areka shall 喋ったゴースト自身へは `OnOtherGhostTalk` を送らない。
10. The areka shall 受け付けられない席のゴーストと順番待ちの隠れているゴーストへは `OnOtherGhostTalk` を送らず、順番待ちで送らなかった分は今の交代モードと同じに `ghost_swap_event_withheld` を記録する。
11. The areka shall `OnOtherGhostTalk` の返事で喋った台本も普通の喋りとして扱い、ベースウェアの側で知らせの連鎖を止める仕組みを足さない。連鎖を止めるのは SHIORI の側とする。
12. The areka shall 204 や空の台本を返したイベントについて、`OnOtherGhostTalk` を送らない。
13. When 受け手が自分の台本を再生している最中に `OnOtherGhostTalk` の返事の台本が返ったとき, the areka shall 要件 2.6 と同じ決まりで、受け手の今の台本を置き換えて再生する。
14. When 喋った台本が最後まで再生されずに画面から消えたとき（利用者の中断・別の台本での置き換え・閉じる指示）, the areka shall 終わり方を問わず `after` の知らせを送る。

### Requirement 7: 大きな台本・記録・失敗の伝え方
**Objective:** As a 利用者, I want 長い台本を喋るゴーストが居ても、掛け合いの仕組みで画面が止まったり知らせが欠けたりしないこと, so that 何体ものゴーストを並べても普段どおり使える

#### Acceptance Criteria
1. The areka shall `OnOtherGhostTalk` の Reference4 と、`\![raiseother]`・`\![notifyother]` の Reference を、長さで切らず、長さを理由に送るのを断らない。
2. The areka shall 長い台本（例: 1 MB）を喋るゴーストが居て、知らせを受けるゴーストが何体あっても、喋る側の台本の再生と、ほかのゴーストの窓の動き（ドラッグ・再描画）を、知らせを配ることで目に見えて止めない。
3. The areka shall イベントを送ったこと・送らなかったこと・失敗のイベントを組んだことを、送り手・受け手のゴースト名・イベント名・理由を付けて記録する。送れなかった分は `warn!`（受け手が居ない・壊れている）または `info!`（交代モードの順番待ち）で残し、黙って捨てない。
4. The areka shall 掛け合いの失敗をメッセージボックスで出さない。送り手に伝えるのは失敗のイベント（要件 3）だけとする。
5. The areka shall イベントを投げて台本が返ったら再生する今の仕組みを変えず、`\![raiseother]` も `OnOtherGhostTalk` も、受け手の SHIORI がイベントを受けて返した台本を再生するだけにする。

### Requirement 8: 台本の検査・網羅の台帳・文書
**Objective:** As a ゴーストの作者と areka の開発者, I want 3 つのタグが担当のある命令として検査され、対応の状況と areka の決めが文書に残ること, so that 台本の検査が誤った警告を出さず、どこまで対応したかを台帳で引ける

#### Acceptance Criteria
1. When MCP の `check_script` が `\![raiseother]`・`\![notifyother]`・`\![set,otherghosttalk]` を含む台本を検査したとき, the areka shall それらを担当の無い命令として報告しない。
2. The areka shall `\![raiseother]`・`\![notifyother]`・`\![set,otherghosttalk]` を書いた台本を、ほかの `\![…]` の担当の振る舞いを変えずに再生する（自分宛ての `\![raise]`・`\![notify]` は今と同じに動く）。
3. The areka shall 網羅の台帳（`doc/ukadoc-coverage/ledger/`）の `\![raiseother]`・`\![notifyother]`・`\![set,otherghosttalk]`・`OnOtherGhostTalk`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure` の 6 行を、owner を本 spec にして implemented（実装済み）にする。UUID の宛先と、Reference2 の出どころの無い種類が未対応であることを、該当の行に書く。
4. The areka shall `doc/shiori/fragments/events/` の `OnRaiseOtherFailure`・`OnNotifyOtherFailure`・`OnOtherGhostTalk` の行が ukadoc（説明・`category`・Reference の欄）と一致することを確かめ、違う所を直す。
5. The areka shall ukadoc に定めが無く areka が決めた所（【SSP に合わせる】の各項の結果・UUID の宛先を外したこと・交代モードの順番待ちへの宛先の扱い・SSP/2.9.46 が扱わないバイト値 1 区切りの宛先を ukadoc どおりに扱うこと）を、`doc/COMPAT_ARCHITECTURE.md` §8 に記録する。
6. The areka shall 2 体以上のゴーストを起こした状態での掛け合い（`\![raiseother]` の往復・失敗のイベント・`before`／`after` の `OnOtherGhostTalk`）を、決まった結果になる試験で確かめる。
