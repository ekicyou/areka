# Requirements Document

## Project Description (Input)
**誰が困っているか**: メニューや大事な台詞を最後まで見せたいゴーストの作者と、その台詞を読んでいる利用者。

**今の状況**: 作者は台本に `\t`（タイムクリティカルセクション）を書いて、「この先は台本の終わりまで、なでなでやクリックの反応で話を割り込ませない」と指定する。areka は `\t` を読まずに捨てるので、`\t` を書いたゴーストでも、話の最中にマウスを動かすだけで、なでなでの返事に話が置き換わる。SHIORI へ送る `Status` にも `timecritical` が載らない。

例: 体のダブルクリックで出したメニューが、0.5 秒後のマウスの動きに対する `OnMouseMove` の返事で消える（2026-10-03 に開発者が実機で見た）。`\t` の無い台本なら、これは正典どおりの動きである。`\t` を書いた台本でも同じことが起きるのが、本 spec で直す点である。

**何を変えるか**: `\t` の位置から、台本の終わりかスクリプトブレークまでを区間として扱う。区間の間はマウスのイベントを SHIORI へ送らず、`Status` に `timecritical` を載せる。`\t` の無い台本の動きは変えない。

## Introduction

本 spec は、さくらスクリプトの `\t` を ukadoc の定めどおりに働かせる。`\t` を書いた台本の話は、マウスの操作では置き換わらなくなる。利用者が選択肢を選ぶ操作と、バルーンのダブルクリックで中断する操作は、今までどおり受け付ける。

### 正典の文と、そこから決めたこと

ukadoc に書いてあること（原文のまま）:

| 番号 | 項目 | 原文 |
|---|---|---|
| 正典 1 | [`\t`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#t) | 「スクリプトブレーク(例:選択肢を選ぶ、バルーンダブルクリックによる中断)か\eまでの間、マウス系などのイベント通知を行わない。」「\tを再度記述しても解除されないので注意。」「どうしても途中で解除したい場合は、\![raise,イベント名]を用いて一旦スクリプトを終了させ、別のイベントを発生させる。」 |
| 正典 2 | `\t` の記述例 | 「この文章表示中はマウス反応を受け付ける。\tこれ以降スクリプト再生終了まで受け付けない。」 |
| 正典 3 | [`Status`](https://ukatech.shillest.net/ukadoc-spec/spec_shiori3.html#request) | 「timecritical: タイムクリティカルセクション(\t)中」 |
| 正典 4 | [SSTP の `ID`（Owned SSTP）](https://ukatech.shillest.net/ukadoc-spec/spec_sstp.html#req_res) | 「さらに\tなどの割り込み禁止状態でも強制的に割り込み再生を可能とする。」 |
| 正典 5 | SSTP の状態の番号（正典 4 と同じページ） | 「409 Conflict: \tタグなどの割り込み禁止状態か、他のリクエストの処理中」 |
| 正典 6 | [`OnRaiseOtherFailure`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnRaiseOtherFailure)・[`OnNotifyOtherFailure`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnNotifyOtherFailure) の Reference0 | 「\t中だった場合、timecritical。」 |
| 正典 7 | [さくらスクリプトの寿命](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#notes_lifespan) | 「基本的に、スクリプト終了(\eの実行時)まで。次のスクリプト実行時には解除されている」 |

ukadoc に書いていないこと:

- 「マウス系など」に入るイベントの一覧。マウスの各イベントの項目にも、`\t` の間に止まるという記述は無い。
- 区間の間に止めたイベントを、区間の後で送り直すか。
- アンカー（`\_a`）の選択が、区間の間に受け付けられるか。スクリプトブレークの例に挙がるのは選択肢とバルーンのダブルクリックだけである。
- パラレルの台本（areka と pasta の取り決め）に書いた `\t` の扱い。

これらは areka の決めで補い、本書では【areka の決め】と印を付ける（2026-12-23 の要件の議論で開発者が承認した）。SSP での振る舞いは測っていない。

### この文書で使う語

- **区間**: `\t` で始まるタイムクリティカルセクション。始まりと終わりは要件 1・2 で決める。
- **マウスのイベント**: ukadoc の SHIORI Event の一覧で「マウスイベント」の分類にあるイベント。areka が今送るのは次の 12 語と、左右以外のボタン用の 2 語（`OnMouseUpEx`・`OnMouseClickEx`）である: `OnMouseMove`・`OnMouseDoubleClick`・`OnMouseDragStart`・`OnMouseDragEnd`・`OnMouseUp`・`OnMouseClick`・`OnMouseWheel`・`OnMouseEnter`・`OnMouseLeave`・`OnMouseEnterAll`・`OnMouseLeaveAll`・`OnMouseHover`。
- **主の台本**: ゴーストが今再生している台本。パラレルの台本を含まない。

## Boundary Context

- **In scope**:
  - 台本の `\t` の読み取りと、区間の始まり・終わり。
  - 区間の間、利用者のポインターの操作で起きるマウスのイベントを送らないこと。
  - 区間の間、ほかのゴーストからの `\![raiseother]`・`\![notifyother]` を受けず、送り手へ理由 `timecritical` を返すこと（正典 6）。
  - `Status`（SHIORI へ送る要求と MCP の `get_status`）の `timecritical`。
  - 台本の検査（MCP の `check_script`）で、`\t` を知らないタグとして報告しないこと。
  - 記録の更新（網羅の台帳・SSP との差の表・`doc/compat-architecture.md` §8）。
- **Out of scope**:
  - `\t` の無い台本の動き。話の最中に届いた返事で今の話を置き換える決まり（完了 `areka-P0-input-events`・`areka-P0-choice-select-events`）は変えない。
  - ゴーストの辞書の直し。`Status` を見て黙るかどうかはゴーストの側が決める。
  - `OnSecondChange` の扱い。
  - `\![enter,nouserbreakmode]`（完了 `balloon-break`）と `\![enter,passivemode]`・`\![enter,inductionmode]`。パッシブモードで `OnMouseDragStart`・`OnMouseDragEnd` を抑える決まりも作らない。
  - `\_q`・`\![set,balloonwait]` などの時間の指令（`sakura-time-directives`）。
  - Owned でない SSTP の受け口と、その 409 の返事（正典 5）。areka にはこの受け口がまだ無いので、受け口を作る spec が持つ。
  - areka がまだ送らないイベント（`OnMouseDown`・`OnMouseGesture`・`OnMouseMultipleClick`・`OnChoiceEnter`・`OnAnchorEnter`・`OnKeyPress` など）を送れるようにすること。
- **Adjacent expectations**:
  - `parallel-visual-script`（開発中）: パラレルの台本の `\t` は要件 6 に従う。先に着地した側は、相手の働きが無い前提で作る。後に着地した側が要件 6 を満たす。
  - `other-ghost-talk`（完了）: 要件 3.10 が、失敗の理由 `timecritical` を「その状態を作る spec」へ任せている。本 spec がそれに当たる。Reference の組み方は変えない。
  - `shiori4-host-requests`・`areka-P0-mcp-kanade-tools`（完了）: SHIORI の post と MCP の台本は Owned として扱い、区間の間も割り込める。この申し送りに従う。
  - 後からマウスのイベントを足す spec は、足した語も要件 3.1 に従わせる。
  - `click-wait-tag`（未着手）: areka にはクリック待ちの `\x` がまだ無い。`\x` を足す spec が、クリック待ちの間も区間を続けることを要件に入れる。
  - `balloon-link-hover`・`key-press-event`: `OnChoiceEnter`・`OnChoiceHover`・`OnAnchorEnter`・`OnAnchorHover` は区間の間に止め、`OnKeyPress` は止めない【areka の決め】。それぞれのイベントを足す spec が当てはめる。

## Requirements

### Requirement 1: 区間の始まり
**Objective:** As a ゴーストの作者, I want 台本に書いた `\t` の位置から割り込みを止められること, so that 台本のどこから先を最後まで見せるかを自分で決められる

#### Acceptance Criteria
1. When 主の台本の再生が `\t` の位置に達したとき, the areka shall その台本の区間を始める。
2. While 主の台本の再生が `\t` の位置に達していない間, the areka shall マウスのイベントを今までどおり送る（正典 2）。
3. When `\t` より前に文字も待ちも無い台本の再生が始まるとき, the areka shall 再生の開始と同時に区間を始め、再生の開始から区間の始まりまでの間にマウスのイベントを送らない。【areka の決め】
4. While 交代モードで順番を待つゴーストの台本の再生がまだ始まっていない間, the areka shall その台本の `\t` を区間とみなさず、ほかのゴーストからのイベントを要件 5.1 で断らず、`Status` に `timecritical` を載せない。【areka の決め】
5. When 区間の間に再生がもう 1 つの `\t` に達したとき, the areka shall 区間を続け、解除も入れ子の数え上げもしない。
6. The areka shall `\t` を、文字の表示・待ち時間・表情・話者を変えずに読む。
7. The areka shall 台本の出どころ（ゴースト自身・SHIORI の post・MCP）によらず `\t` を働かせる（ukadoc が通常の SSTP での使用を禁じるのは `\![enter,nouserbreakmode]` で、`\t` にはその記述が無い）。

### Requirement 2: 区間の終わり
**Objective:** As a 利用者, I want 話が終わるか自分で話を止めたら、なでなでやクリックの反応が戻ること, so that `\t` を書いた台本の後でゴーストが反応しなくなることがない

#### Acceptance Criteria
1. When 区間を持つ台本の再生が `\e` か台本の末尾まで終わったとき, the areka shall 区間を終える。
2. While 区間を持つ台本が選択肢の待ちの間, the areka shall 区間を続ける。
3. When 利用者が選択肢を選び、その選択が受理されたとき, the areka shall 区間を終えてから、選択のイベントを送るか `script:` の台本を始める。
4. When 利用者がバルーンのダブルクリックで台本を中断したとき, the areka shall 区間を終え、中断の後のイベント（`OnBalloonBreak` など）を今までどおり送る。
5. While 中断の無効化モード（`\![enter,nouserbreakmode]`）でもある間, when 利用者がバルーンをダブルクリックしたとき, the areka shall 中断を断り、区間も続ける。
6. When 選択肢の待ちが時間切れになったとき, the areka shall `OnChoiceTimeout` を今までどおり送り、その結果で台本が終わるか置き換わった時点で区間を終える。
7. When 区間を持つ台本が、マウスのイベントでない返事や外からの台本で置き換えられたとき, the areka shall 前の台本の区間を終え、新しい台本は `\t` に達するまで区間に入れない。
8. When 区間の間に `\![raise,イベント名]` の返事の台本が届いたとき, the areka shall その台本で今の台本を置き換え、区間を終える（正典 1 の途中解除）。
9. If 区間の間に `\![raise,イベント名]` の返事が台本を持たないとき, then the areka shall 今の台本と区間を続ける。
10. When 区間を持つ台本が、終了・ゴーストの切り替え・読み直しで終わったとき, the areka shall 区間を終え、次に起きたゴーストへ持ち越さない。

### Requirement 3: 区間の間に送らないマウスのイベント
**Objective:** As a ゴーストの作者, I want 区間の間はマウスの操作が SHIORI へ届かないこと, so that なでなでやクリックの返事でメニューや大事な台詞が消えない

#### Acceptance Criteria
1. While 区間の間, when 利用者のポインターの操作でマウスのイベントが起きたとき, the areka shall そのイベントを GET でも NOTIFY でも SHIORI へ送らない。【areka の決め: 「マウス系など」の範囲を「マウスイベント」の分類の全部と読む】
2. While 区間の間, when 利用者がボタンを離したとき, the areka shall 離したことで続けて起きるイベント（`OnMouseUp` の後の `OnMouseClick`、`OnMouseUpEx` の後の `OnMouseClickEx` など）も 1 つも送らない。
3. When 区間が始まる前に送ったマウスのイベントの返事の台本が届いたとき, the areka shall 今までどおり今の台本を置き換える。
4. The areka shall 区間の間に送らなかったイベントを溜めず、区間の後で送り直さない。【areka の決め】
5. When 区間の間にポインターが当たり判定か窓の外へ出たとき, the areka shall `OnMouseLeave`・`OnMouseLeaveAll` を区間の後にも送らない。【areka の決め】
6. When 区間の後にポインターが当たり判定か窓の境目を越えたとき, the areka shall 区間の間の動きを踏まえた今の位置から、`OnMouseEnter`・`OnMouseLeave` などを今までどおり送る。
7. While 区間の間, the areka shall SHIORI を通さない操作と見た目（窓のドラッグ・右クリックのメニュー・シェルに書かれたホバーのアニメーション・マウスカーソルの形・選択肢の強調表示）を今までどおり働かせる。
8. When マウスのイベントを区間のために送らなかったとき, the areka shall イベントの名前と、区間の間であることを理由として記録に残す。

### Requirement 4: 区間の間も届くもの
**Objective:** As a 利用者とゴーストの作者, I want 区間の間も、話を進める操作とマウスによらないイベントが働くこと, so that `\t` のせいで選択・中断・終了ができなくなることがない

#### Acceptance Criteria
1. While 区間の間, when 利用者がアンカー（`\_a`）を選んだとき, the areka shall アンカーのイベント（`OnAnchorSelectEx`・`OnAnchorSelect`・`On` で始まる ID のイベント）を今までどおり送り、返事が台本なら今の台本を置き換えて区間を終え、台本でなければ今の台本と区間を続ける。【areka の決め】
2. While 区間の間, when SHIORI の post か MCP が台本またはイベントを頼んだとき, the areka shall 区間の外と同じように受け付け、台本で今の台本を置き換える（正典 4）。
3. While 区間の間, when `nobreak` 付きの post の台本が届いたとき, the areka shall 今の台本を続け、届いた台本を今の台本の後に再生する。
4. While 区間の間, when 台本の `\![raise]`・`\![notify]`、SHIORI の post、MCP のいずれかが、マウスのイベントと同じ名前のイベントを頼んだとき, the areka shall そのイベントを送る（止めるのは利用者のポインターの操作で起きるイベントだけ）。
5. While 区間の間, the areka shall 時刻・終了・切り替え・ファイルのドロップ・インストール・更新・`OnOtherGhostTalk` のイベントを今までどおり送り、返事の扱いも変えない。【areka の決め】

### Requirement 5: ほかのゴーストからのイベント
**Objective:** As a ゴースト同士の掛け合いを書く作者, I want 相手が区間の間なら話しかけが断られ、その理由が分かること, so that 相手の大事な台詞を邪魔せず、断られたときの台詞も書ける

#### Acceptance Criteria
1. While 受け手のゴーストが区間の間, when ほかのゴーストの `\![raiseother]` か `\![notifyother]` が届いたとき, the areka shall そのイベントを受け手の SHIORI へ送らず、受け手の台本を続ける（正典 6）。
2. When 1 の理由でイベントを送らなかったとき, the areka shall 送り手への `OnRaiseOtherFailure`・`OnNotifyOtherFailure` の Reference0 で、その受け手の理由を `timecritical` とし、Reference1 の名前を受け手の本体側名とする（完了 `other-ghost-talk` 要件 3.3 の、受け手が見つかって失敗した宛先の決まり）。
3. When 宛先が複数で、そのうち一部の受け手だけが区間の間のとき, the areka shall 区間の外の受け手へは送り、区間の間の受け手だけを `timecritical` の失敗に数える。
4. While 受け手のゴーストが区間の間で、かつ終了か切り替えを待っている間, when ほかのゴーストの `\![raiseother]` か `\![notifyother]` が届いたとき, the areka shall 失敗の理由を、終了か切り替えを待つゴーストへ送ったときの今の理由のままとする。
5. The areka shall 区間をゴーストごとに持ち、あるゴーストの区間でほかのゴーストのマウスのイベントを止めない。

### Requirement 6: パラレルの台本に書かれた `\t`
**Objective:** As a ゴーストの作者, I want 見た目だけを横で動かすパラレルの台本が、主の台本の割り込みの可否を変えないこと, so that 区間の始まりと終わりを主の台本だけで判断できる

#### Acceptance Criteria
1. Where パラレルの再生（`\![parallel]` の台本と `\![parallel,1]`〜`\![parallel,0]` の範囲）がある場合, when パラレルの流れが `\t` に達したとき, the areka shall `\t` を読み捨てて記録に残し、主の台本の区間を始めない。【areka の決め】
2. Where パラレルの再生がある場合, while 主の台本が区間の間, when パラレルの流れが始まるか終わったとき, the areka shall 主の台本の区間を続ける。

### Requirement 7: `Status` の `timecritical`
**Objective:** As a SHIORI とゴーストの作者, I want 区間の間であることを `Status` で知れること, so that 時間クリティカル中は黙る、という判断を辞書や SHIORI の側で正しくできる

#### Acceptance Criteria
1. While 区間の間, the areka shall SHIORI へ送る要求の `Status` に `timecritical` を、ukadoc の `Status` の一覧の順（`passive` の後・`nouserbreak` の前）で載せる。
2. While 区間の外にある間, the areka shall `Status` に `timecritical` を載せない。
3. When 選択の受理か中断で区間が終わったとき, the areka shall その後に送る選択のイベントと中断のイベントの `Status` に `timecritical` を載せない。【areka の決め】
4. When 区間を持つ台本の次に `\t` の無い台本が始まったとき, the areka shall 次の台本の最初の要求から `timecritical` を載せない。
5. While 区間の間, when MCP の `get_status` が呼ばれたとき, the areka shall `timecritical` を同じ順で返す。

### Requirement 8: 今までの動きと記録
**Objective:** As a 開発者, I want `\t` の無い台本が今までどおり動き、`\t` の働きをテストと記録で確かめられること, so that ほかのゴーストの動きを壊さずに `\t` を足せる

#### Acceptance Criteria
1. While 再生中の台本に `\t` が無い間, the areka shall マウスのイベント・返事による置き換え・`Status`・ほかのゴーストからのイベントを、本 spec の前と同じに扱う。
2. The areka shall `\t` の無い台本を使う既存のテストを、期待値を変えずに合格させる。
3. The areka shall 区間の始まり・要件 2 の終わり方のそれぞれ・要件 3.1 のイベントのそれぞれ・要件 4 と 5 の扱いを、実際の時間に左右されない決定論テストで確かめる。
4. When 台本の検査（MCP の `check_script`）が `\t` を含む台本を受けたとき, the areka shall `\t` を知らないタグとしても担当の無い命令としても報告しない。
5. The areka shall 網羅の台帳の `\t` と `Status` の行、`doc/ssp-mcp/` の差の表の `timecritical` と `\t` の行を、実装した内容に合わせる。
6. The areka shall 【areka の決め】の印の付いた決めを、ukadoc に書いていないことへの areka の決めとして `doc/compat-architecture.md` §8 に記録し、SSP で測っていないことも書く。
