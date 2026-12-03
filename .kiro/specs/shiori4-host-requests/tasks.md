# Implementation Plan

> 正本は `design.md`（末尾の「確定事項（設計討議 2026-12-03）」が本文より優先）。どのタスクも次を守る。
> - コード・テスト名・コメントに `.kiro` の spec・要件番号・タスク番号を書かない（`CLAUDE.md` の `## Comments`）。
> - テストは決定論（実際の時間の経過に頼らない）で、本番ファイルと同じディレクトリの兄弟ファイル `<stem>_*tests.rs` に置く。1 ファイル 1,000 行以下。ログの捕捉は `log-capture-kit` を通す。
> - `Cargo.toml`・`Cargo.lock` に触らない（新しい依存は 0）。
> - 台本の本文・プロパティの値・`Tag` の値を info 以上の記録に載せない。

- [x] 1. 共有の組み立てと語の土台
- [x] 1.1 要求の線に「追加のヘッダ」の席を足す
  - 要求の 4 つのヘッダの組に、`ID` の直後へ名前と値を解釈せずに順に書く行の並び（`extra`）を足し、共有の組み立てが `ID` の行の後・`Reference*` の前にそれを書く
  - 席が空のときは、SHIORI/3.0 と今の v4 の要求が今と 1 バイトも変わらない
  - 既存の組み立て箇所（3.0・v4・試験）は空の席を詰めて今のまま通る。`areka-shiori-client` の外の組み立て箇所も同じタスクで直す
  - 完了の形: 兄弟の試験で、追加の行が `ID` の直後に並ぶこと・空なら今のバイト列と一致することが緑になり、`areka-shiori-client`・`areka-kanade`・`areka-ghost` がビルドでき既存の試験が全部緑
  - _Boundary: 追加のヘッダの席（areka-shiori-client の `request_headers.rs`（内部の const fn を含む）・`request_headers_tests.rs`（3 か所）・`shiori3.rs`）と、外の組み立て箇所（`areka-kanade/src/shiori/real.rs`・`areka-kanade/src/shiori/real_headers_tests.rs`・`areka-ghost/src/shiori_inproc_headers_tests.rs`）_
  - _Dispatch: mechanical — 設計が席の形と書く位置を与えている_
  - _Requirements: 9.2, 11.4, 13.3_

- [x] 1.2 (P) SHIORI からの依頼の語と log の写しを公開する
  - 上流の v4 の語（ヘッダの解析・定数・問い合わせの答えの組み立て）を `areka-shiori-client` から `host_protocol` の名で公開し直す
  - 受け側の既定の log の段階の写し（error・warn・info・debug）を関数に出して公開し、既定の受け側はそれを呼ぶ（動きは今のまま）
  - SHIORI の応答の値から受け側の答えの値へ写す変換を足す
  - 完了の形: 既定の受け側の log の試験が今のまま緑で、外のクレートから `host_protocol` と log の写しの関数を名前で引ける
  - _Boundary: areka-shiori-client（host_sink・lib）_
  - _Dispatch: mechanical — 公開し直しと既存の写しの切り出しだけ_
  - _Requirements: 12.1_

- [x] 1.3 kanade に post の入口の型と完了の語の定数を置く
  - post の効く 3 つの `Option`（`nobreak`・`notranslate`・`strict`）・読み終えた post（`Send`・`Notify`・`Tag` 付きの不正）・`Tag` 付きの post の控え（`Command` の値と `Tag`）を、設計の形どおりに kanade の公開モジュールとして置く
  - 完了の語の定数（イベント名 `OnHostComplete`・`Tag`・`Status` のヘッダ名・`completed`・`interrupted`）を kanade が自分で持つ（運行表は `areka-shiori-client` を引かない）
  - 定数の綴りが上流の定数と同じことを、`shiori/real.rs` の兄弟の試験で `areka_shiori_client::host_protocol` の定数と照らして固定する
  - 完了の形: 照らしの試験が緑で、運行表（`schedule/`）と新しいモジュールに `areka_shiori_client` の参照が 0 件
  - _Boundary: 入口の型（areka-kanade host_post）_
  - _Depends: 1.2_
  - _Dispatch: mechanical — 設計が型と定数の形を与えている_
  - _Requirements: 4.1, 4.3, 9.2, 9.8_

- [x] 2. 出どころと入口の頼み手（kanade）
- [x] 2.1 post から起きた要求の出どころと `OnHostComplete` の要求の種類を足す
  - `areka-talk` に post の入口を言う台本の出どころ（`internal`・Owned・`local`。中身は MCP の SEND と同じで名前だけ別）を足す
  - 外からのイベントの要求の種類が頼んだ者の出どころを持ち、出どころの導出はその値を使う。`OnHostComplete` の要求の種類（追加のヘッダの値を運ぶ）を足し、導出は areka＋ゴーストの出どころ（`internal`・`local`・`null`）を返す
  - 要求の種類から追加のヘッダを取り出す口を足し（`OnHostComplete` だけが空でない）、kanade の SHIORI の実行が要求の組み立ての席へ詰める
  - 外からのイベントを組む 1 か所（`events::sstp_notify`）が出どころを引数で受け、呼び手の `schedule/sstp.rs` の NOTIFY の腕（`on_notify`）は今の MCP の出どころを渡す（2.3 で頼んだ者の出どころに替わる）
  - 殻の往復の名札と送出の檻の網羅の分岐に `OnHostComplete` の腕を足し、檻は名前が固定なので常に通す（イベント名の許可表は今のまま通さない）
  - 既存の試験の組み立ては MCP の値で引数を埋めて今のまま緑
  - 完了の形: 兄弟の試験で、post の出どころのイベントが `Sender: areka`・`SenderType: internal`・`SecurityLevel: local`、`OnHostComplete` が `internal`・`local`・`null` で線に出、MCP の `raise_event` の 4 つのヘッダが今と同じことが緑
  - _Boundary: 出どころ（areka-talk の origin）・areka-kanade の msg・request_origin・events・schedule/sstp・shiori/real・actor_
  - _Dispatch: standard — 設計が形を与えた複数ファイルにまたがる出どころの付け替え_
  - _Requirements: 4.6, 5.4, 9.10, 11.1, 11.2, 11.4, 13.2_

- [x] 2.2 翻訳の出どころを頼んだ者から取る
  - 外からの台本の翻訳の出どころが頼んだ者の出どころを持ち、翻訳の要求（`OnTranslate`）の 4 つのヘッダがそこから決まる。殻の翻訳の口（`actor_translate`）が出どころを渡す
  - 翻訳の出口の規則の後半（最後の往復の控えの書き直し）を別の関数に切り出し、`step` の中での呼ぶ位置は今のまま（並べ替えは 5.1）
  - post の入口はまだ無いので、試験は翻訳の層で post の出どころ（2.1 の定数）を持つ外からの台本の翻訳の出どころを直に組んで確かめる
  - 完了の形: post の出どころの SEND の翻訳の要求が `SenderType` の先頭の語 `internal`・`SecurityLevel: local` を持ち、MCP の `sakurascript` の翻訳の要求が今と同じヘッダであることが兄弟の試験で緑。既存の翻訳の試験が全部緑
  - _Dispatch: standard — 翻訳の出口の規則の切り出しは既存の順を崩さない注意が要る_
  - _Requirements: 11.3, 13.2_

- [x] 2.3 外からの台本・イベントの入力に「頼んだ者」を持たせる
  - 頼んだ者の値（出どころ・送り手の名札・strict・`nobreak`・`notranslate`・完了の控え）と、MCP の 2 つの入口と post 用の作り方を足す
  - 外からの台本・イベントの入力が頼んだ者を持つ。NOTIFY の応答待ちの控えが頼んだ者を持つ（`Tag` 付きの不正な post の入力は、振り分けが入力を網羅で受けるので腕と一緒に 4.1 で足す）
  - SEND・NOTIFY・NOTIFY の応答の腕は、出どころ・送り手・strict をこれまでの固定値でなく頼んだ者から読む（この段階では `nobreak`・`notranslate`・控えの枝はまだ作らない）
  - 殻の MCP の 2 つの腕が MCP の頼み手を詰める。既存の試験の組み立ては MCP の作り方で吸う
  - 完了の形: MCP の頼みで行動の列・出どころ・記録が今と同じことを既存の試験が示して全部緑
  - _Dispatch: mechanical — 設計が値の形と MCP の既定値を与えた引数の付け替え_
  - _Requirements: 5.4, 13.2_

- [x] 3. 待ちの列と完了の帳簿
- [x] 3.1 完了の帳簿と `OnHostComplete` の要求の組み立てを作る
  - 結果の 6 つ（最後まで・切られた・答えた・捨てた・不正・往復の失敗）と、決まって未送の完了の並び・再生中の控え・応答待ちの控え・翻訳しない印を持つ帳簿を、運行表の状態に足す（ゴーストの実行系ごとに新品・保存しない）
  - 完了 1 つから `OnHostComplete` の GET を組む: 追加のヘッダは `Tag`（一字も変えない）と結果の `Status`、`Reference0` は post の `Command` の値（無ければ空）、`Reference1` は `completed`・`interrupted` のときだけ。ベースウェアの状態の `Status` 行は出さない
  - 完了の形: 兄弟の試験で、6 つの結果それぞれの `Status`（200・200・200・204・400・500）と `Reference*` が設計の表どおり、状態の `Status` が無いこと、`Tag` が空・空白・全角を含んでも一字も変わらないことが緑
  - _Boundary: CompleteState_
  - _Dispatch: mechanical — 期待値を設計の表が与えている_
  - _Requirements: 9.2, 9.10, 9.11, 10.1, 12.4_

- [x] 3.2 待ちの列を作る
  - 待つ台本 1 つ（台本・記録用の綴り・下げた後の出どころ・送り手・strict・翻訳の出どころか「通さない」・控え）と、上限の無い入れた順の列（最後へ入れる・全部捨てて控えを返す・空か）を運行表の状態に足す
  - 先頭を 1 つ取り出して新しいトークとして始める関数: トークを始め、strict と送り手の印を付け、控えが在れば再生中の控えへ置き、翻訳に通す台本で空でなければ翻訳へ預ける（翻訳は取り出した時に 1 回だけ）。取り出した台本は戻さない
  - 置いた（列の長さ）・始めた（トークの番号・残り）・捨てた（理由・件数）を `kanade` の記録に info で残し、本文を載せない
  - 完了の形: 兄弟の試験で、入れた順に取り出されること・空の列では状態が変わらないこと・控えつきの台本を始めると再生中の控えが置かれること・捨てると控えが全部返ること・3 種の記録が出ることが緑
  - _Boundary: WaitQueue_
  - _Dispatch: standard — 新しい状態と始め方の分岐を書く_
  - _Requirements: 7.2, 7.3, 7.6, 7.10, 7.11, 12.2, 12.4_

- [x] 3.3 `OnHostComplete` の応答を受ける腕を作る
  - 応答待ちの控えが在るときの SHIORI の応答を、振り分けがほかの応答の腕より先に受け、控えを必ず取り出す
  - 空でない台本・生きている相: 応答のレベルで下げたゴーストの出どころ・送り手は Runner・翻訳は元のイベントの出どころで、控え無しの待つ台本として列の最後へ入れる（今のトークを置き換えない）
  - 空でない台本・生きていない相: 再生せずに捨てて記録。空・204: 何もしない。輸送路の失敗: 送れなかった 1 件を warn に残し、今どおり故障の遷移へ
  - 完了の形: 兄弟の試験で 4 つの応答それぞれの状態と行動の列が設計の表どおりで、空でない台本が今のトークを置き換えずに列に入ることが緑
  - _Boundary: CompleteState_
  - _Dispatch: standard — 振り分けの先頭に新しい応答の腕を足す_
  - _Requirements: 9.9, 10.4, 10.6, 12.3_

- [x] 4. sstp の腕の post の枝
- [x] 4.1 SEND の腕に待つ・捨てる・控えの枝を足す
  - `nobreak` で生きている相: 台本の CR・LF・NUL を除いて列の最後へ入れる（受け付けの判定が偽でも入れる＝起動の挨拶の途中・終了や切り替えの要求を控えている間）
  - `nobreak` で生きていない相: 捨てて記録し、控えが在れば 204 を完了の控えへ
  - `nobreak` でなく受け付ける: 今どおり割り込んで始める（Owned SSTP と同じ強さ）。`notranslate` なら翻訳へ預けない。控えが在れば再生中の控えへ置く
  - `nobreak` でなく受け付けない: 今どおり何もせず、post なら捨てたことを info で記録し、控えが在れば 204
  - `Tag` 付きの不正な post の入力（控えだけを運ぶ `Input::PostInvalid`）を足し、振り分け（`schedule/mod.rs` の `route` の網羅の分岐）にその腕を置く。腕は 400 を完了の控えへ入れるだけ
  - 完了の形: 兄弟の試験（`sstp_post_tests`）で 4 つの分かれと不正の腕それぞれの行動の列・列の中身・完了の控えが設計の表どおりで、`strict` の台本が MCP の strict と同じ印を持つことが緑。MCP の頼みの既存の試験が全部緑
  - _Boundary: sstp の腕_
  - _Dispatch: standard — 受け付けの判定の前に列の枝を足す分岐の追加_
  - _Requirements: 5.1, 5.2, 5.3, 5.5, 5.6, 5.7, 5.8, 7.9, 9.5, 9.8, 12.2_

- [x] 4.2 NOTIFY の腕と応答の腕に post の枝を足す
  - 受け付けない: 送らずに捨てて記録し、控えが在れば 204。イベント名か Reference が MCP の `raise_event` と同じ検査を破る: 送らずに warn、控えが在れば 400。それ以外: 頼んだ者を持つ応答待ちの控えを置いて GET を 1 つ返す（`nobreak` でもイベントの送出は待たせない）
  - 応答の腕: 空でない台本で `nobreak` でない → 今どおり割り込んで始め（出どころと送り手は頼んだ者から）、`notranslate` なら翻訳しない印を置く。空でない台本で `nobreak` → 出どころを応答のレベルで下げ（今の下げの式と記録のまま）列の最後へ。空・204 → 何もしない。輸送路の失敗 → 今どおり故障の遷移
  - 控えが在れば、答えたとき（台本の有無・エラー応答の 204 に依らない）は 200、輸送路の失敗は 500 を完了の控えへ
  - 翻訳の出口の規則の預け（`capture`）は、翻訳しない印のトークを預けない（印は 1 回だけ読む）
  - 完了の形: 兄弟の試験で、応答あり・なし・`nobreak`・`notranslate`・検査を破る名前・受け付けない状態それぞれの、割り込む／列へ入る／何もしないの分かれと完了の 200・204・400・500 が緑。MCP の `raise_event` の既存の試験が全部緑
  - _Boundary: sstp の腕・translate_
  - _Dispatch: standard — 応答の扱いと翻訳の預けに新しい枝を足す_
  - _Requirements: 4.4, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 9.6, 9.7, 12.2_

- [x] 5. 出口の規則（post_settle）
- [x] 5.1 入口の控えと規則 ⑴ を作り、`step` の並びに組み込む
  - `route` の前に控えを取る: 再生中の控えを状態から取り出す・入口で生きている相だったか・入力がトークの終わり（最後まで・Quit）ならその番号
  - 規則 ⑴: 控えが在り、入力がそのトークの終わりなら `completed`。そうでなく今の枠のトークがその番号でなければ `interrupted`。どちらでもなければ控えを戻す。決まった結果を `host_complete_decided` で記録
  - `step` の並びを設計の順にする: 入口の控えは翻訳の控えの後、出口の規則は翻訳の出口の規則の後、その後に最後の往復の控えの書き直し（2.2 で切り出したもの）と送り手の名札の打刻を動かす
  - 列・完了の控え・再生中の控え・応答待ちの控えがどれも空なら、控えも出口も状態と一括を変えない
  - 完了の形: 兄弟の試験（`post_settle_idle_tests`）で、列も控えも空の状態の既存の筋書き（起動・定常・選択肢・終了）の `step` の結果が出口の規則の有無で同じことが緑。`Tag` 付きのトークが最後まで流れたら `completed`、別の台本・通常のイベントの応答・利用者の中断で切られたら `interrupted`、控えの無いトークが切られても何も知らせないことが緑。schedule の既存の試験が全部緑
  - _Boundary: post_settle_
  - _Dispatch: standard, effort high — 純粋な step の並びを動かし既存の順を崩さない注意が要る_
  - _Requirements: 8.2, 8.3, 9.3, 9.4, 13.1, 13.5_

- [x] 5.2 規則 ⑵ と ⑵′（終了・切り替えと送れない相）を作る
  - 規則 ⑵: 入口で生きている相・出口でそうでないとき、列を全部捨て（控えつきは 204 を完了の控えへ）、出口が SHIORI へ送れる相なら完了の控えを全部、一括の最初の往復の行動の直前へ GET として並べる（答えは殻が捨てる）
  - 規則 ⑵′: 出口がこの先も送れない相（原因が故障の降ろし・停止）で完了の控え・再生中の控え・列のどれかが残っていれば、毎回の `step` で全部捨てて送れなかった `Tag` の件数を warn に 1 件残す
  - 生きていない相に入った後に届いた待つ台本は、4.1・3.3 の枝で捨てられることを筋書きで確かめる
  - 完了の形: 兄弟の試験（`post_settle_shutdown_tests`）で、終了（`OnClose`）・切り替え（`OnGhostChanging`）・強制終了・台本の `\-`（降ろす往復）・黙って切り替える道のそれぞれで一括が `[OnHostComplete…, 終了のイベント]` の並びになり、列が空になり、その後の待つ台本が 204 になり、終了の要求を控えている間の利用者の中断で `OnBalloonBreak` 無しに `OnHostComplete` が `OnClose` の前に出ることが緑。故障の降ろしでは送らずに件数の warn が 1 件出ることが緑
  - _Boundary: post_settle_
  - _Dispatch: standard, effort high — 相の出入りと往復の並べ替えを多数の終了の道で正しく扱う_
  - _Requirements: 7.8, 8.5, 9.5, 10.3, 10.4, 10.6, 12.3_

- [x] 5.3 規則 ⑶ と ⑷（列の先頭の再生と完了の送出）を作る
  - 規則 ⑶: 一括に往復が無く、相が `Steady{talk: None}` で、終了や切り替えの要求を控えておらず、台詞の切れ目を待つ操作が無く、列が空でなければ、先頭を 1 つ始める（翻訳に通す台本は一括が翻訳の依頼 1 つになる）
  - **実装で確かめる**: 規則 ⑶ が台詞の切れ目を待つ操作（`AwaitTalkGap` の見張り `State::talk_gap`）をどの値で「待っている」と読むか。見張りが在る間（結果が決まって殻が取り出す前を含むか）を `talk_gap.rs` の `begin`・`observe`・`take_outcome` で確かめ、待つ操作が先に切れ目を使い、待ちが消えた後の `step` で列が続く形にする。読み方を試験で固定する
  - 規則 ⑷: ⑶ の後も一括に往復が無く、完了の控えが在り、SHIORI へ送れる相なら、先頭の 1 つを GET として一括の末尾へ足し、応答待ちの控えを置く（`host_complete_sent` を debug で記録）。起動の途中は持ち越す
  - 規則 ⑶ が始めたトークの表示の語の素を `step` の記録（`script_log`）へ渡す
  - 完了の形: 兄弟の試験（`post_settle_order_tests`）で、筋書き 1（`Tag` 付きのトークへ SEND → `[Translate]` → `[StartTalk, OnHostComplete(interrupted)]` → 応答の台本は列へ入り割り込んだトークは切られない）、筋書き 2（`OnBalloonBreak` が先・`OnHostComplete` が後・2 つの応答の台本がどちらも流れる）、`nobreak` の SEND 3 つが入れた順に 1 つずつ始まり、割り込む SEND・通常のイベントの応答が来ても列の中身と順が変わらず後で先頭から続くこと、空の列なら入れた同じ `step` で始まること、待つ操作が在る間は列が始まらず待ちが消えた後に続くこと、起動の挨拶の途中の `nobreak` の SEND が挨拶の後に始まることが緑。終了の待ちの相（`CloseTalkWait`・`ChangeTalkWait`）の間に届いた `Tag` 付きの post の 204 を規則 ⑷ で送る往復が失敗したとき、残りの控えの件数が warn に残ることが緑（`post_settle_shutdown_tests` に置く）
  - _Boundary: post_settle・script_log_
  - _Dispatch: standard, effort high — 往復の無い一括だけに足す順の条件と切れ目の待ちとの折り合い_
  - _Requirements: 7.1, 7.4, 7.5, 7.7, 7.9, 8.1, 8.4, 10.1, 10.2, 10.4, 12.3, 13.5_

- [x] 6. 殻の入口と本体の受け側
- [x] 6.1 殻に post のメッセージを足す
  - 返事の無いメッセージ `KanadeMsg::HostPost` を足し、殻の腕は写しの関数で入力へ写すだけ（返事の控えを作らない）
  - 写し: SEND・NOTIFY は post 用の頼み手を詰めた外からの台本・イベントの入力へ、`Tag` 付きの不正は不正な post の入力へ
  - 完了の形: 兄弟の試験で 3 つの post がそれぞれ設計どおりの入力（出どころ・送り手 Runner・`nobreak`・`notranslate`・strict・控え）へ写ることが緑。`actor.rs` に足すのは数行
  - _Boundary: actor_host_post_
  - _Depends: 2.3_
  - _Dispatch: mechanical — 設計が写しの形を与えている_
  - _Requirements: 4.8, 9.8_

- [x] 6.2 post の原文を読む関数を作る
  - `Command` が `SEND`・`NOTIFY` に一字一句一致するものだけを受ける。`Tag` はヘッダが在れば値が空でも `Tag` 付き。`Option` はカンマで区切り前後の空白を落として 3 語だけを拾い、ほか（`nodescript`・`notify` を含む）は無視
  - SEND は `Script` だけを読み（無い・空は不正）、NOTIFY は `Event` と `Reference*` だけを読む（`Event` が無い・`validate_notify` を破るなら不正）。宛先・`Sender`・`Charset` は読まない
  - `Reference*` は名前を大文字小文字を区別せずに読み番号の位置へ置き、欠番は空文字列、同じ番号は最初のもの、0〜999 の外の行は読まずに warn
  - 不正で `Tag` 付きは不正の post（`Command` の値・無ければ空）、不正で `Tag` 無し・`Tag` の値に CR が残るものは「知らせられない」として返す
  - 完了の形: 兄弟の試験で、`Command` の分け・`Option` の 3 語と無視する語・空の `Tag`・併せて在るヘッダを読まない・`Reference*` の欠番と範囲外・不正の各形・CR の残る `Tag` が緑
  - _Boundary: host_post_parse（areka-ghost）_
  - _Depends: 1.3, 6.1_
  - _Dispatch: standard — 新しい読みの決まりを書く_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.9, 5.7, 9.11_

- [x] 6.3 受け側の問い合わせの答えを作る
  - 受け側は読み口・問い手・書き口（読み口から問い手で作る）・kanade への送り口を持ち、錠や借りをメソッドの外へ持ち越さない
  - 問い合わせの答えは受け側の固有のメソッドとして作り、試験はそれを直に呼ぶ（受け側の口 `HostRequestSink` の実装は既定のメソッドが無く 3 つ揃えて要るので 6.4 で足す）
  - `getproperty`: 名前を問い手のゴーストで読み、在れば 200＋`Value`（CR・LF を除く）、無い・書式が読めない名前は 204（警告は読み口が出す）、`Reference0` 無しは 400
  - `setproperty`: ゴーストの層へ名前で書き、書けたら 204、書けない鍵・控えたは 400＋`Reason: forbidden`、中の失敗は 500、`Reference0`・`Reference1` のどちらかが無ければ 400（空の値は書く）
  - ほかの `ID`（`property` を含む）・`ID` 無しは 400。答える間は sylphya だけを呼び、kanade・shiori アクターに触れない
  - 断り・失敗を `shiori4-host` の記録（`host_request_invalid`・`host_request_refused`・`host_request_withheld`・`host_request_failed`）に `ID` と名前で残し、値は載せない
  - **実装で確かめる**: 書式の読めない名前を書き口（`Kvs::set`）へ渡すと `WriteOutcome::Refused` が返ること（`kvs.rs` の書きの道）を受け側の試験で固定し、400＋`Reason: forbidden` になることを確かめる
  - 完了の形: 兄弟の試験で設計の答えの表の全行と 4 つの書きの結果の写しが緑、204 の後に同じ名前が読み口から書いた値で読めることが緑、断り・失敗の記録に値が載らないことが緑
  - _Boundary: GhostHostSink_
  - _Depends: 1.2_
  - _Dispatch: standard — 新しい受け側の答えの分岐を書く_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 3.1, 3.2, 3.3, 3.4, 3.5, 12.4_

- [x] 6.4 受け側の口を実装し、post・log・送り口を閉じる口を作る
  - 受け側の口 `HostRequestSink` の 3 つ（`request`・`post`・`log`）を実装する。`request` は 6.3 の固有のメソッドへ渡す
  - `post`: 受け取りを `host_post_received`（debug）で記録し、原文を読み、渡せるものは `KanadeMsg::HostPost` を線へ送ってすぐ戻る。知らせられない不正は `host_post_invalid` を warn で 1 件残して終わる
  - 送り口を閉じる口を足し、閉じた後・線が閉じた後の post は `host_post_undeliverable` を warn に残して捨てる
  - `log`: 1.2 で公開した段階の写しを呼ぶ
  - 完了の形: 兄弟の試験で、口を通した `request` が 6.3 と同じ答えを返すこと、post が待たずに戻り出した順に線へ届くこと、閉じた後の post が warn を残して捨てられること、不正な post が記録なしに消えないこと、log の段階が今どおり写ることが緑
  - _Boundary: GhostHostSink_
  - _Depends: 6.1, 6.2_
  - _Dispatch: standard — 線への受け渡しと閉じる口の新しい分岐_
  - _Requirements: 4.7, 4.8, 12.1, 12.2, 12.3_

- [x] 7. 結線と結合の試験
- [x] 7.1 本体の受け側を helper の結線につなぐ
  - `runtime.rs` の `ShioriWiring::Helper` の腕で既定の断りの受け側を本体の受け側に替える（kanade より先に在る線 `down_tx` の複製・読み口・ゴーストの問い手を渡す）。同じプロセスで読む試験用の道の腕には触らない
  - 受け側の `Arc` を手元にも持ち、SHIORI を止める手順の `down-relay` の join より前に送り口を閉じる
  - **実装で確かめる**: SHIORI の読み直し・ゴーストの切り替えで kanade アクターが作り直され、運行表の `State`（列と完了の帳簿）が新品になること（前の SHIORI の結果が新しい SHIORI へ送られないこと）を、kanade の起動の道（`spawn_kanade*` と読み直しの起動の元）で確かめ、試験で固定する。作り直されないと分かったら実装を止めて報告する
  - 完了の形: `runtime.rs` の差分が数行で、`areka-ghost` の既存の試験が全部緑。普通の終了で `down-relay` が終わる試験が緑
  - _Depends: 5.3, 6.4_
  - _Dispatch: standard — 結線と終了の順の付け替え_
  - _Requirements: 4.2, 4.8, 10.5, 13.3, 13.4_

- [x] 7.2 試験用の v4 DLL に問い合わせ・post の原文の組み立てと完了の写しを足す
  - `OnTestQuery`（今は Reference0 だけを渡す）と `OnTestPost` が、Reference0 以降を行の間にだけ CRLF を挟んでつないだ原文を渡す（末尾に CRLF を付けない。Reference が 1 つなら今と 1 バイトも変わらない）
  - `OnHostComplete` を受けたら、そのヘッダを log へ写す
  - 7.1 が回す `areka-ghost` の試験がこの DLL を読むので、7.1 と並べて走らせない（(P) にしない）
  - 完了の形: 試験用 DLL の兄弟の試験が緑で、ほかの `OnTest*` の動きが変わらない。この DLL を使う既存の試験 — `areka-shiori-client/tests/v4_inproc.rs`・`areka-shiori-host` の `window_v4_tests.rs` と `engine_tests.rs`・`areka-ghost` の `shiori4_helper_e2e_test.rs`（「GET 問い合わせ」「ぽすと」の確かめを含む）— が今のまま緑
  - _Boundary: areka-shiori-testdll-v4_
  - _Dispatch: mechanical — 既存の試験用イベントの並びに数行を足す_
  - _Requirements: 9.2, 9.3_

- [x] 7.3 殻の結合の試験で並びと終了の上限を固定する
  - 一括の実行で、規則が並べた順（`OnHostComplete` の往復と終了のイベント）に SHIORI へ出ることを殻の結合の試験で固定する
  - 依頼の処理の始まりで完了の控えが空であり、殻が返事の材料にする最初の一括の往復の写し（MCP の `raise_event`・汎用の通知の入口）に `OnHostComplete` の答えが紛れないことを固定する
  - 完了の控え N 本と応えない SHIORI で、終了が今ある終了の見張りの上限の内に終わることを固定する
  - 完了の形: 3 つの殻の結合の試験が緑で、MCP の `raise_event` の返事の既存の試験が今のまま緑
  - _Depends: 6.1, 5.3_
  - _Dispatch: standard — 殻と運行表をまたぐ結合の試験_
  - _Requirements: 10.2, 10.3, 10.4, 13.2, 13.5_

- [x] 7.4 本物の helper と試験用 v4 DLL を通す E2E 試験を作る
  - `crates/areka-ghost/tests/ghost/` に新しい試験ファイルを置き、`tests/ghost.rs` に登録する
  - 試験用 DLL の問い合わせで `getproperty`／`setproperty` を読み書きし、書いた値が本体の読み口から読める
  - `Tag` 付きの SEND を post → 再生の開始が出る → DLL が受けた `OnHostComplete` のヘッダ（log へ写したもの）に `Tag`・`Status: 200`・`Reference1: completed` と `SenderType: internal` が在る
  - 列に `Tag` 付きの `nobreak` の SEND を残して終了 → `OnHostComplete`（204）が `OnClose` より前に SHIORI へ届く
  - 完了の形: 新しい E2E 試験が緑で、`shiori4_helper_e2e_test` など既存の E2E 試験が今のまま緑
  - _Depends: 7.1, 7.2_
  - _Dispatch: standard — 本物の helper を通す新しい E2E の筋書き_
  - _Requirements: 1.1, 2.1, 2.7, 3.4, 5.1, 9.2, 9.3, 10.3, 11.2_

- [x] 8. 全体の検証
- [x] 8.1 筋書きを横断する約束を確かめる
  - 4〜5 の筋書きの全部で、`Tag` ごとの `OnHostComplete` の数がちょうど 1 で、`Tag` の無い post には出ないことを横断の試験で確かめる
  - post の NOTIFY・`OnHostComplete`・SEND の翻訳・NOTIFY の応答の翻訳の 4 つのヘッダを横断で確かめる
  - post の各行方（受け付けた・不正・捨てた・始めた・結果）の記録が `Command` と `tagged` を載せ、本文・値・`Tag` の値が info 以上に出ないことを `log-capture-kit` の捕捉で確かめる。post の SEND の割り込みで `OnBalloonBreak` が出ないことも確かめる
  - 新しいファイルが `log-capture-kit` の見張り（同期の送信の許可表・1,000 行の番人）と、コードに `.kiro`・要件番号・タスク番号を書かない決まりに通る
  - 完了の形: 横断の試験と見張りが緑
  - _Depends: 5.3, 6.4_
  - _Dispatch: standard — 筋書きをまたぐ不変条件の試験_
  - _Requirements: 8.1, 9.1, 11.1, 11.2, 11.3, 12.2, 12.3, 12.4_

- [x] 8.2 触ったクレートの回帰を通す
  - `areka-talk`・`areka-shiori-client`・`areka-kanade`・`areka-ghost`・`areka-shiori-testdll-v4` の試験・clippy・整形を通す（重い `emo2_mcp_real_run` は変えずに完了の全体テストで 1 回）
  - 完了の形: 5 つのクレートの試験・clippy・整形が緑で、`Cargo.toml`・`Cargo.lock` の差分が 0
  - _Dispatch: mechanical — 既定のコマンドを回して確かめるだけ_
  - _Requirements: 13.1, 13.2, 13.3_

## Implementation Notes
- 作業木に i686 の helper が建っていないと、`areka-shiori-client` の e2e と `process_host::stderr_tests`、`areka-ghost` の `--test ghost` の `shiori4_helper_e2e_test` が赤になる（`cargo build -p areka-shiori-host --target i686-pc-windows-msvc` が先）。crate の試験は `--lib` と該当の試験ターゲットで確かめる。
- `cargo clippy -p areka-kanade --all-targets` は触っていない `tests/kanade/common/mod.rs:13` の `doc_nested_refdefs` で赤（この spec の前から在る）。clippy は `--lib --tests` で確かめる。完了の棚卸で扱う。
- `mark_sender` の doc（「送り手（道具）」）と `Input::SstpSend`・`SstpNotify` の doc の頭は MCP だけを名指ししている。post の腕が入る 4.x で直す。
- 待つ台本 `Waiting` は設計の `translate: Option<ScriptSource>` でなく `source: ScriptSource`＋`translate: bool` を持つ（`start_next` が設計どおり `ScriptSource` を返し、列から始めたトークの記録の語がすぐ始める道と揃うため）。入れる側は SEND＝`SstpSend(ask.origin)`、NOTIFY の応答＝`Event(元のイベント)`、`OnHostComplete` の応答＝`Event(控えた元のイベント)`・`translate=true`、ほかは `translate = !notranslate`。完了時に design.md へ 1 行足す。
- 生きていない相で捨てた `OnHostComplete` の応答の台本の記録 `host_complete_reply_dropped`（info）は design の Monitoring の表に無い。完了時に表へ 1 行足す。
- 結果を決める補助は `CompleteState::decide(ticket, result)`（`host_complete_decided` を info で残して `pending` へ入れる）。規則 ⑴ もこれを使う。5.1 の試験で、`Tag` 付きのトークを別の `Tag` 付きのトークが置き換えたとき古い控えが `interrupted` になることを固定する。
- NOTIFY の応答待ちの控え `NotifyStage` は設計の `{ ask }` に加えて送った GET の `source: SourceEvent` を持つ（`translate::before` が `route` の前に応答の出どころを取り出すので、`nobreak` の列の出どころは控えに持つ）。debug の `translate_skipped_notranslate` は Monitoring の表に無い。完了時に design.md へ足す。
- `step` は私的な `step_with(state, input, config, settle)` へ委ね、`post_settle_idle_tests` が規則を素通しにした版と見比べる。5.3 で `settle` の返り値を `(Vec<Action>, Option<ScriptSource>)` に変えるとき、関数ポインタの型と試験の `without_rules` も直す。`Before::live` の allow は 5.2 で外す。
- 規則 ⑵ は故障の降ろしと `Stopped` を除く生きていない出口の相（`Unloading{Forced|Quit|CloseSilent}` を含む）で控えた完了を最初の往復の直前へ並べる（`never_sends`）。降ろしの途中で決まった完了は送らず、`Stopped` で ⑵′ が件数の warn を残す。規則 ⑷ は `Unloading` で送らない。完了の GET を送る記録は `send_completion`（`host_complete_sent`・debug）を使う。往復の無い一括で ⑵ が末尾へ足すと完了の答えが相の腕へ入れ直される罠がある（今の遷移には無い）。
- `on_complete_reply` の輸送路の失敗の腕は `on_shiori_reply` を通さず `shiori_failed`（error）を残して `to_unloading_fault` へ直に進む（`CloseTalkWait`・`ChangeTalkWait` では `on_shiori_reply` が `unexpected_reply` に落ちて故障の遷移にならないため）。完了時に design.md の Monitoring へ足す。規則 ⑶ は `State::talk_gap` が在る間（結果が決まって殻が取り出す前を含む）列を始めない。試験の補助 `decided_completions`・`other_than_completions` は `translate_test_support.rs`。
- post の `Reference*` が 0〜999 の外のときの warn は `shiori4-host` の `host_post_reference_out_of_range`（ヘッダの名前だけを載せる）。design の Monitoring の表に無いので完了時に足す。`ParsedPost`・`parse_post`・`GhostHostSink` の allow は 7.1 で `new` を結線したときに外す。
- 受け側は `crates/areka-ghost/src/host_request_sink.rs` の `GhostHostSink`（`SylphyaReader`・`AskerContext`・`Kvs`・`Mutex<Option<Sender<KanadeMsg>>>`）。本番の鍵の表では名前での書きがファイルへ届かないので `Withheld`・`Failed(Persist)` は写しの関数 `write_answer` で確かめる。`host_request_*` の 4 つは design の Monitoring の表に無いので完了時に足す。
- `areka-ghost` の `--test ghost` の shiori4 の e2e は、i686 の helper・x64 の helper（`--target x86_64-pc-windows-msvc`）・i686 の試験用 v4 DLL を先に建てる。SHIORI の読み直しとゴーストの切り替えは GhostRuntime を降ろして起こし直し、`spawn_kanade_translating` が `State::initial()` を作る（`areka-session` の `ghost_switch_reload_tests` で固定）。
- 試験用 v4 DLL は `OnHostComplete` を受けると全ヘッダを `Name: value` を ` | ` でつないだ info の 1 行（`shiori_v4: host complete ...`）で log へ写す。x64 の `areka-shiori-host` の試験は旧の試験用 DLL（`cargo build -p areka-shiori-testdll`）を先に建てる。
- 試験用 v4 DLL は NOTIFY を `notify` で受けて `shiori_v4: notify <ID> dir=<dir>` を log へ残す（終了の `OnClose` NOTIFY の到着を E2E が見るため）。`areka-shiori-client` の `helper_env_e2e` は i686 の旧の試験用 DLL（`cargo build -p areka-shiori-testdll --target i686-pc-windows-msvc`）が先に要る。
- 横断の試験で、`sstp_send_started`・`sstp_notify_sent`・`sstp_notify_talk`・`sstp_notify_invalid`・`wait_queue_pushed`・`wait_queue_started` に `command`・`tagged` を足した（`Waiting` に記録だけの欄 `command`・`tagged`）。`wait_queue_purged` は設計どおり理由と件数だけ。本文の確かめは既存の台本の履歴（`areka::log::script`、全トークの本文を info で残す）を除く。完了時に design.md の Monitoring へ「purged は件数だけ・post ごとの追跡は pushed と decided で」と、台本の履歴が範囲外であることを足す。
- 最終検証の全体テスト（12-03）は x64 workspace の `areka-runtime` の `film_playback_e2e_tests::{shell,balloon}_films_play_from_the_real_reader_to_the_composer` の 2 本だけが赤（`alpha.webp` の 2 番のコマが `BLUE_254`・`GREEN_254` でなく 255 で出る）。この枝は `areka-runtime` にも合成にも触れておらず、枝の根は main の先頭（85f5cd9c8・compose-f16-precision の着地の後）と同じ。赤のクレートだけを 1 回回し直して同じ赤。この spec の外の不具合として完了の棚卸で `/kiro-discovery` に起票する。ほかの 23 段は緑。
- 完了時の棚卸（12-03）: その場で解決 2 件＝`areka-kanade` の統合試験の共通部の clippy `doc_nested_refdefs`（この spec の外・既存）、`GhostRuntime::into_parts` でも受け側の送り口を閉じる。申し送り 2 件＝`sakura-time-critical`・`sstp-receive` の brief。起票 0 件＝`areka-runtime` の `film_playback_e2e_tests` の赤 2 本は `film-e2e-overlay-rounding` として起票済み（main でも赤）。design.md の追随（上の Notes の「完了時に足す」）は完了の文書更新で行う。
