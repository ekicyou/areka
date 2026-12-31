# ギャップ分析: tasktray-balloon

調べた日: 2026-12-23。対象は `requirements.md`（未承認）と、その時点の作業木のコード。

## 0. 確かめた範囲と、確かめていないこと

この分析は Linux のコンテナで行った。Windows のビルドも実機の走りもしていない。

| 印 | 意味 |
| --- | --- |
| 【コード】 | 作業木のコードを読んで確かめた |
| 【検索】 | Web 検索の要約で見た。`learn.microsoft.com` はこのセッションから開けず、原文は読んでいない |
| 【知識】 | 検索にも出ず、書き手の知識だけで書いた。未確認 |
| 【実機】 | Windows の実機で測らないと決まらない |

設計の前に、Microsoft の次の 3 ページを原文で読み直す: `Shell_NotifyIconW`・`NOTIFYICONDATAW`・`SHQueryUserNotificationState`。

## 1. 要約

- 通知を出す道は、今のアイコンの道（主スレッド → `Job` → `TrayInput` → `Shell_NotifyIconW`）に腕を足せば作れる。新しい依存は要らない。`NOTIFYICONDATAW` の束縛には `szInfo`・`szInfoTitle` がもう在る。
- 難しいのは戻りの道である。Windows の知らせには、どの通知のものかを示す値が無い。`Shell_NotifyIconW` の成功も、画面に出たことを示さない。要件 3.1・3.3・4.2・5.3 は、実機の答えで満たせるかが決まる。
- Windows 10/11 では、閉じるボタンの知らせが `NIN_BALLOONHIDE` で届くという報告がある。`NIN_BALLOONTIMEOUT` だけをイベントに写すと、閉じるボタンの `OnTrayBalloonTimeout` を落とす。
- `events.rs` は 1,000 行ちょうどで、上限を越えると番人のテストが赤になる。許可表に 2 行を足すには、先に表か説明を別のファイルへ移す。
- 要件が触れていない場面が 2 つある。土台が起動中のときと、交代モードで台本が順番待ちのゴーストへイベントを送るときである。

## 2. 今のコード

### 2.1 通知領域のアイコン（`crates/areka-reactor`）

- **版**: アイコンは `NOTIFYICON_VERSION_4` で登録される（`reactor_thread/tray.rs:349-353`・`:723`）。知らせの種類は `lParam` の下 16 ビット、アイコンの番号は上 16 ビットで届く（`reactor_thread/receiver.rs:109-120`・`:190-197`、実機の記録は `completed/tasktray-icon/measurements.md` 3.5）。
- **見分け方**: 番号（uID）は 2 から配られ（`tray.rs:21-22`・`:520-524`）、知らせの番号（`uCallbackMessage`）はアイコンの登録ごとに別の値が順に配られる（`:526-539`）。終わったゴーストの遅れた知らせは、別のゴーストの知らせに化けない。同じゴーストの前後の通知は見分けられない。
- **席との対応**: `IconId` は席の番号である（`crates/areka/src/reactor/seat_icons.rs:114`）。
- **知らせの仕分け**: `read_click` は `NIN_SELECT`・`NIN_KEYSELECT`・`WM_CONTEXTMENU` だけを拾い、ほかは `tray_callback_dropped` の記録を残して捨てる（`receiver.rs:109-120`・`:183-200`）。バルーンの 4 つの知らせは今ここで捨てられる。最初の測りは、この記録（`debug`）の `code` を読めばよい。
- **出し直し**: エクスプローラーの立ち上げ直しは `TaskbarCreated` → `TrayInput::ShellRestarted` → `reapply` で全部のアイコンを当て直す（`tray.rs:181-186`・`:211-219`）。渡すフラグに `NIF_INFO` は無いので（`:716-722`）、当て直しで前の通知は出ない。要件 1.6 は今の形で満たせる。ただし、エクスプローラーが落ちたときに出ていた通知の知らせは、もう届かない見込みである【知識】。
- **断られたとき**: アイコンの登録は 2 秒ごとに試し直される（`:626`・`:222-231`）。通知をこの試し直しに乗せると要件 5.1 の「後からも出さない」に反するので、通知は 1 回だけ試す。
- **登録の有無**: `Slot::registered` は「在る見込み」で、時間切れで断られたときも真になる（`:127-128`・`:336-341`）。要件 5.1 の判定に使うなら、`registered && !pending` のような条件を設計で決める。
- **知らせの戻り**: `TrayIcons::handle` → `Notice` → `Event::Notice` → `Foundation::pump` → `take_notices` → `icon_actions::run` → `dispatch` の順に、届いた順のまま主スレッドへ渡る（`foundation.rs:232-243`、`crates/areka/src/reactor/icon_actions.rs:21-79`）。
- **土台の状態**: `send_if_open` は、起動中（`Starting`）の仕事を溜め、使えない・止まったときの仕事は記録を残さずに捨てる（`foundation.rs:324-331`）。通知では、主スレッドの側が `state()` を見て理由を記録する必要がある。
- **文字の切り詰め**: `tip_units` が、制御文字の除去・「…」・サロゲートの組の保護を 128 単位の形で持つ（`tray.rs:608-622`）。長さを引数にすれば題と本文に使える。ただし改行も除かれるので、複数行の本文にはそのまま使えない。

### 2.2 束縛（`crates/tool-bindings/src/areka-reactor.txt`）

| 足す名前 | 要否 |
| --- | --- |
| `NIF_INFO`・`NIN_BALLOONSHOW`・`NIN_BALLOONHIDE`・`NIN_BALLOONTIMEOUT`・`NIN_BALLOONUSERCLICK` | 必須 |
| `NIIF_NONE`・`NIIF_INFO`・`NIIF_WARNING`・`NIIF_ERROR` | 必須（`--icon`） |
| `NIIF_RESPECT_QUIET_TIME` | 任意 |
| `SHQueryUserNotificationState` と `QUNS_*` | 5.3 で問い合わせるときだけ |
| `NIF_REALTIME` | 足さない（要件 1.7） |

`NOTIFYICONDATAW` は `szInfo: [WCHAR; 256]`・`szInfoTitle: [WCHAR; 64]`・`dwInfoFlags` を持つ（`crates/areka-reactor/src/bindings.rs:2094-2110`）。4 つの `NIN_BALLOON*` が bindgen のメタデータに在ることは確かめていない（`--in default` の中身はこの機械に無い）。`NIN_SELECT` は同じ指示で生成できている。

### 2.3 タグが受け口に届くまで

- 台本の `\!` は `dola` の合図になり、受け口の全部へ配られる。各受け口が「名前＋第 1 引数」で自分宛だけを拾う（`crates/areka-runtime/src/call_cue.rs:49-75`）。受け口は `crates/areka-session/src/runtime_boot.rs:91-109` に並ぶ。
- **席の知り方**: 受け口は席を知らない。受け端を席ごとに持つことで分かる。先例は 2 つある。

  | 先例 | 形 |
  | --- | --- |
  | `OtherGhostCueSink` | 送り口を `runtime_boot.rs` で作り、受け端を `RuntimeLines` で席に据える |
  | `InstallCueSink`・`UpdateCueSink` | 本体の `seat_cues.rs` が受け端を預かり、`bind_pending` で席の表へ移す（`:42-83`） |

- **台帳**: `consumer_ledger.rs` の `CANONICAL_ROWS`（`:351-431`）に `("set", Some("trayballoon"), …)` を 1 行、`CommandConsumer` に変種を 1 つ足す。`set` は選別子つきの行だけなので衝突しない。`check_script` は同じ表を引くので（`strict_judges.rs:31`）、要件 6.4 はこの 1 行で満たせる。見本の表 `consumer_ledger_test_support.rs` と、受け口を配って確かめる `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` も直す。
- **引用符**: 字句解析は、引数の頭に在る `"` だけを引用符と見る（`crates/areka-parsers/src/sakura/lexer.rs:410`）。カンマを含む本文は `"--text=a,b"` と書く必要がある。`--text="a,b"` は 2 つの引数に割れ、要件 2.9 の「知らないオプション」に落ちる。

### 2.4 外から来た台本の見分け

`ScriptOrigin::is_external_treated()` では MCP の台本を見分けられない。`MCP_SEND` も `MCP_NOTIFY` も実効のレベルは `local`・Owned なので、答えは偽になる（`crates/areka-talk/src/origin.rs:138-161`・`:192-194`）。`MCP_SEND` は SHIORI の post（`HOST_POST`）と同じ値でもある（`:150`）。

見分けに使えるのは `TalkMeta.sender` である。MCP の `sakurascript` と `raise_event` は `TalkSender::Tool(名)`、SHIORI の post は `TalkSender::Runner` になる（`crates/areka-kanade/src/schedule/sstp.rs:48`・`:60`・`:75`）。受け口は `BootCueSink::begin_talk` で `meta` を受け取れる（`crates/areka-ghost/src/sink.rs:40-43`）。他のゴーストから届いたイベントの返事は `TalkSender::Ghost(名)` である。

### 2.5 イベントの送出（`crates/areka-kanade`）

- **汎用の入口**: `KanadeMsg::RaiseEvent` に名前・Reference・GET を渡せば送れる（`schedule/change.rs:88-104`）。`OnShellScaling`・`OnResetWindowPos`・`OnGhostCalling` などがこの道を使う。名前が許可表 `ALLOWED_EVENT_IDS` に無いと捨てられる。
- **行数**: `schedule/events.rs` は 1,000 行ちょうどで、越えると `crates/log-capture-kit/tests/file_length_guard_test.rs` が赤になる。許可表の 2 行は `// ukadoc:` の行を含めて 4 行で、モジュールの説明の表にも 2 行が要る。roadmap の「新しいファイルに置く」という決まりは組み立ての関数には当てはまるが、許可表は 1 つの `const` なので、そのままでは分けられない。
- **新しいファイルに置いた先例**: `events_close_all.rs`・`other_ghost.rs`・`move_complete.rs`。後の 2 つは `EventId` の専用の変種を使い、許可表を通らない。
- **話の最中の返事**: `value_replaces_active_talk`（`events.rs:333-342`）が偽の名前だけが、今の話を置き換えない。新しい 2 つの名前は、何もしなければ置き換える側になり、要件 4.9 と合う。時間切れの返事を捨てるなら、この関数と `steady.rs:825-828` の腕の両方に名前を足す。
- **切り替えと終了の途中**: `drop_reason`（`change.rs:108-118`）により、定常以外と、終了・切り替えの保留中は捨てられ、記録が残る。溜めて後で送ることはしない。
- **Reference**: CR・LF・NUL は送出の口が取り除き、警告を残す（`actor.rs:833-860`）。要件 2.12 と二重にはなるが、受け口で先に除けば警告は出ない。バイト値 1 は通る（`crates/areka-kanade/src/sstp.rs:43-52`）。複数の値をバイト値 1 で連ねる先例は `OnFileDrop2`・`OnInstallCompleteEx`・`OnTranslate` で、要件 4.6 は先例どおりである。

### 2.6 切り替え・読み直し・終了

- 切り替えでは席もアイコンも残り、`GhostSeatCurrent` と名前だけが替わる（`crates/areka-session/src/ghost_seats.rs:205-225`）。`IconId` だけを見ると、前のゴーストの通知の知らせを次のゴーストへ送ってしまう。
- 替わったかどうかは、出したときの `GhostSeatCurrent.0.ghost.dir` を控え、知らせが来たときに比べれば分かる。同じゴーストの読み直しなら同じ値になる見込みで、要件 4.7 と 4.8 を分けられる。A → B → A と戻ったときは「同じ」と出る。
- 読み直しの途中は kanade が居ないか定常でないので、その間に届いた知らせはイベントにならない。
- 切り替えのとき、出ている通知は画面に残る。消すかどうかを要件は決めていない。
- 終わったゴーストは席が無くなり、アイコンは `NIM_DELETE` される（`tray.rs:465-503`）。消したアイコンの知らせは表に無い番号なので捨てられる（`:505-512`）。このとき残る記録は `tray_icon_click_ignored` で、名前がクリック用である。

### 2.7 交代モード

窓を隠していて台本が順番待ちのゴーストには、時刻のほかのイベントを送らない決まりがある（`withholds_events`、`crates/areka-session/src/ghost_swap/mod.rs:79-88`）。倍率・移動の終わり・他のゴーストの知らせ・MCP がこの決まりに従う（`frame/scale_notice.rs:83`・`frame/move_complete.rs:45`・`other_ghost_notice.rs:83`・`crates/areka/src/mcp/mod.rs:114`）。要件 1.4 は隠れている間も通知を出すと言うが、その通知が押されたときの扱いは書かれていない。

## 3. Windows の側の事実

### 3.1 `Shell_NotifyIcon` の通知

| 点 | 分かったこと | 確度 |
| --- | --- | --- |
| 出し方 | `NIF_INFO` を立て、`szInfo` に本文を入れる。空の `szInfo` を渡すと、出ている通知が消える | 【検索】 |
| 長さ | `szInfo` 256・`szInfoTitle` 64（UTF-16 の単位）。終端の NUL を含むので、使えるのは 255 と 63 | 配列の長さは【コード】、NUL を含む点は【知識】 |
| 題が空のとき | `NIIF_*` のアイコンも出ない | 【検索】 |
| `NIF_REALTIME` | すぐに出せなければ捨てる指定。BTS 0000331 の「使わない指定」に当たる | 【検索】 |
| `uTimeout` | Vista から無視され、長さは利用者の設定で決まる。要件 2.6 と合う | 【検索】 |
| `NIN_BALLOONSHOW` | 出たときに届く。原文に「balloons are queued」とある＝Windows は通知を順番に出す | 【検索】 |
| `NIN_BALLOONHIDE` | アイコンを消したときなどに届く。時間切れとクリックでは届かないと書かれている | 【検索】 |
| `NIN_BALLOONTIMEOUT` | 時間切れで届く。昔の MSDN Magazine は、閉じるボタンでも届くと書いている | 【検索】 |
| `NIN_BALLOONUSERCLICK` | 押したときに届く | 【検索】 |
| 前の通知を置き換えたとき | どの知らせが届くかの記述は見つからなかった。空の `szInfo` で消したときは `NIN_BALLOONHIDE` の見込み【知識】 | 【実機】 |
| どの通知の知らせか | 分からない。版 4 の `lParam` は種類とアイコンの番号だけで、`wParam` が意味を持つのは `NIN_SELECT` などとマウスの知らせだけである | 【検索】 |
| 戻り値 | 渡せたかどうかだけを示す。通知の設定が切・集中モードでも真が返るという報告がある | 【検索】（個人の報告 1 件） |

知らせの番号（`uCallbackMessage`）を通知ごとに替えて見分ける案は、前の通知の知らせが新しい番号で届く見込みなので当てにできない【知識】。通知ごとに別の uID を使う案は、アイコンが増えるので要件 1.5 と `tasktray-icon` の約束に反する。

### 3.2 Windows 10/11 で食い違う報告

この OS では、通知がトーストの見た目で出る。次の報告はどれも個人の投稿で、互いに食い違う【検索】。

- 閉じるボタンで `NIN_BALLOONHIDE` が届く（トースト風の殻を作っている人の説明）。上の表の「`TIMEOUT` が届く」と逆である。
- 同じアイコンの 2 つ目の通知は、画面の 1 つ目を置き換える。別の報告では、Windows 10 で通知センターに溜まり、Windows 11 では 1 つずつ出る。
- Windows 11 で、出した直後に空の `szInfo` を渡すと、描かれる前に消える。対処は、消さずに `NIM_MODIFY` 1 回で中身を替えること。

通知センターへ移ったとき・通知センターから押したとき・集中モードのときに何が届くかは、見つからなかった【実機】。

### 3.3 通知が抑えられたことを知る手段

| 手段 | 分かること | 限り |
| --- | --- | --- |
| `NIN_BALLOONSHOW` が来ないこと | 出ていない見込み | 順番待ちとの区別が付かない。待つ時間を決める必要がある。Windows 11 が抑えたときに本当に送らないかは【実機】 |
| `SHQueryUserNotificationState` | 全画面・プレゼンテーション・ロック中・初回ログインの 1 時間 | 集中モードは返らないと見てよい。`QUNS_QUIET_TIME` は初回ログインの 1 時間のことで、集中モードではない【検索】 |
| WNF・レジストリの値 | 集中モード・通知の設定 | 公開された仕様ではないので使わない |
| `ToastNotifier.Setting` | アプリの通知の設定が切か | AUMID が要る。集中モードは分からない【知識】 |

`SHQueryUserNotificationState` の答えは渡す瞬間の状態で、通知が後から出ることもある。記録に添える手がかりには使えるが、「出なかった」の証拠にはならない。

### 3.4 トースト通知の専用の仕組み（仮置き 7 の別案）

正典の SSP 2.9.14 は、条件が揃うとこちらを使う。

| 点 | `Shell_NotifyIcon` | WinRT の `ToastNotificationManager` | Windows App SDK の `AppNotificationManager` |
| --- | --- | --- | --- |
| 通知ごとの知らせ | 無い | 在る（通知のオブジェクトごとに `Activated`・`Dismissed`・`Failed`） | 押したことだけの見込み【知識】 |
| 消えた理由 | 知らせの種類から推す | `UserCanceled`・`TimedOut`・`ApplicationHidden`【検索】 | 無い見込み【知識】 |
| 置き換え | 決まりが不明 | `Tag`・`Group` で指定できる【知識】 | 同左【知識】 |
| 要る登記 | 無し | AUMID。スタートメニューのショートカットか、レジストリの `AppUserModelId`【検索】 | `Register()` が登記する。Singleton のパッケージが要る【検索】 |
| 管理者での実行 | アイコンの知らせは今も受けられる | 要確認 | 出ない（黙って失敗する）【検索】 |
| 出どころの表示 | ゴーストのアイコン | アプリ（areka）単位。ゴーストごとにするには絵を通知に入れる【知識】 | 同左 |
| Windows App Runtime | 要る（アイコンの土台のため） | 要らない | 要る |

- 要件 3.1〜3.3 と 4.2 を推測なしに満たせる見込みがあるのは、WinRT の案だけである。
- 代わりに、AUMID の登記と片付け・WinRT の束縛・別スレッドから届く知らせの受け渡しが増える。zip 版の記憶は既定で exe の隣に置かれ、フォルダを消せば消えるが、登記はその外に残る。いつ書いていつ消すかを決める必要がある。
- `msix-app-identity`（v0.4.1）の後なら、包まれた版は package identity から AUMID を得られる。ただし同 spec は通知を範囲の外とし、zip 版の登記は扱わない。zip 版を残す限り、この spec の側に登記の仕事が残る。
- 今のコードに `AppUserModelID` を設定する所は無い。設定するとタスクバーのボタンのまとまり方が変わりうるので、別に確かめる必要がある【知識】。
- 規模の見込みは、`Shell_NotifyIcon` の案に L を足す程度である。正典も条件を満たさないときは「従来どおりバルーンで表示する」とするので、先に `Shell_NotifyIcon` で作っても正典に反しない。

## 4. 要件と今のコードの対応

欠け: 無いので作る／制約: 今の作りに縛られる／不明: 実機で決まる。

| 要件 | 使える物 | ギャップ |
| --- | --- | --- |
| 1.1・1.3 | `Job`・`TrayInput`・席ごとの `IconId` | 欠け: 通知の仕事と、`ShellOp` の新しい種類 |
| 1.2 | 受け口は送るだけで待たない | なし |
| 1.4 | アイコンは窓の見え方と無関係 | なし（イベントの側は 5 章の 8） |
| 1.5・1.6 | `NIF_INFO` だけの `NIM_MODIFY`・`reapply` に `NIF_INFO` が無い | なし |
| 1.7 | — | なし（`NIF_REALTIME` を付けない） |
| 2.1〜2.6・2.8〜2.11 | `call_cue.rs` の読み方 | 欠け: オプションの読み手（純関数） |
| 2.7・2.12 | `tip_units` | 欠け: 長さを引数にし、行の区切りの改行を残す形 |
| 3.1 | — | 不明: 置き換えか順番待ちか |
| 3.2 | — | 欠け: 出ている通知の控えと記録 |
| 3.3 | — | 制約・不明: 知らせに通知の印が無い |
| 4.1・4.2 | `RaiseEvent` | 欠け: 知らせの腕と許可表の 2 行。不明: 閉じるボタンの知らせ |
| 4.3 | — | なし |
| 4.4 | — | 欠け: 1 回だけ送る控え |
| 4.5・4.6 | バイト値 1 の先例 | 欠け: 省く前の文字列の控え |
| 4.7・4.8 | `GhostSeatCurrent` の `dir` | 欠け: 出したときの控えと比べる処理 |
| 4.9 | `drop_reason`・`value_replaces_active_talk` | なし。途中の知らせは捨てられる |
| 4.10 | `read_click` | 不明: 通知を押したときに `NIN_SELECT` も届くか |
| 5.1 | `FoundationState`・`Slot::registered` | 欠け: 判定と記録。起動中の扱いが未定 |
| 5.2 | `ShellRefusal` | 欠け: 主スレッドの控えを消すための戻りの知らせ |
| 5.3 | — | 不明: 分かる手段が `NIN_BALLOONSHOW` の有無しかない |
| 5.4〜5.6 | 終了の道は通知を待たない | なし |
| 5.7 | `event=` の形の記録 | 欠け: 新しい記録の名前 |
| 6.1・6.3 | どの台本も同じ受け口を通る | なし |
| 6.2 | `TalkMeta.sender` | 制約: `is_external_treated()` は使えない |
| 6.4 | 台帳の 1 行 | 欠け |
| 7.1〜7.3 | `dist/README.txt:215-228`・`:526-528`、網羅台帳の 3 行 | 欠け（実装のとき） |
| 8.1 | `AREKA_REACTOR_TRIAL` の走り・`tray_callback_dropped` の記録 | 欠け: 通知を出す筋書き |
| 8.3 | `IconShell` の代役・`FakeTray` | 欠け: テスト |

## 5. 要件が事実とぶつかる所と、文の案

> 2026-12-23 の討議で決着した。`requirements.md` の「議題と決定」を優先する（1・2・5 案 B・8 は案を採用、3・4・6・7・9・10 も反映済み）。この文書の「仮置き N」は、そちらの「決定 N」と同じ番号である。

要件の文は直していない。討議で決める。

1. **3.1（置き換える）**: Windows は通知を順番に出すと書かれており、同じアイコンの 2 つ目が置き換わるかは報告が割れる。areka が決められるのは、何を渡すかだけである。
   - 案: 「…the areka shall 前の通知を新しい通知で置き換えるよう Windows に渡し、前の通知を『出ている通知』として扱うのをやめる。前の通知が画面や通知センターに残るかは Windows に任せる。」
2. **3.3（前の題と本文を付けない）**: 知らせに通知の印が無いので、前の通知の遅れた知らせと新しい通知の知らせを確実には分けられない。`NIN_BALLOONSHOW` を境にする方法（6 章）で多くは防げるが、続けて 2 つ渡したときは残る。
   - 案: 「When 置き換えた後の通知が押されたか消えたと areka が判断したとき、…新しい通知の題と本文を付ける。If 知らせが前の通知のものか新しい通知のものかを区別できないとき, the areka shall イベントを送らず、記録に残す。」
3. **4.2（閉じるボタン）**: 閉じるボタンの知らせが `NIN_BALLOONTIMEOUT` か `NIN_BALLOONHIDE` か、報告が割れる。`HIDE` は areka が消したときやアイコンを消したときにも届くので、写すなら条件が要る。文は保てるが、8.2 の「満たせないと分かったとき」の並びに 3.1 と 4.2 を足す必要がある。
   - 8.2 の案: 「…要件 3.1・3.3・4.2・4.4・4.10・5.3 を満たせないと分かったときは、開発者に諮って要件を直す。」
4. **5.3（出なかったと分かるとき）**: 「分かるとき」が付いているので矛盾はしないが、分かる手段が `NIN_BALLOONSHOW` の有無しかない。集中モードで、画面に出ないまま `NIN_BALLOONTIMEOUT` が届くなら、4.2 と 5.3 がぶつかる。
   - 案: 「If Windows から『出た』の知らせが届かないまま『消えた』の知らせが届いたとき, the areka shall 通知は画面に出なかったものとして扱い、イベントを送らず、記録に残す。」（『出た』の知らせが実機で必ず届くと測れたときだけ採る）
5. **5.1（後からも出さない）**: 土台が使えるようになるまでの間は、アイコンがまだ出ていない。起動の挨拶（`OnBoot`）に書いた通知は、この間に着くと必ず捨てられる。起動の上限は 10 秒である（`crates/areka/src/reactor/desk.rs:17`）。受ける窓は子を起こしてから 0.8〜1.3 秒で出ていた（`tasktray-icon` の測り 3.6）。
   - 案 A（今の仮置きのまま）: 理由の括弧に「アイコンの土台がまだ起動中」を足す。
   - 案 B: 「While アイコンの土台が起動中である間, when 通知のタグに着いたとき, the areka shall アイコンが出た直後に、最後に頼まれた通知を 1 つ出す。土台が使えないと決まったら捨てて記録する。」今の `Job` の列は起動中の仕事を溜めるので、B も追加の仕組みは少ない。
6. **6.2（出どころの記録）**: `is_external_treated()` では MCP を見分けられない（2.4）。`TalkMeta.sender` を使えば満たせる。ただし用語の「外から来た台本」は「SHIORI の返事ではなく」と定めているので、MCP の `raise_event` に SHIORI が返した台本は外に当たらない。コードの `sender` ではこれも `Tool` になる。
   - 案: 用語を「MCP の道具が送った台本と、MCP の道具が起こしたイベントに SHIORI が返した台本」に広げるか、記録には送り手の道具の名をそのまま載せると書く。
7. **2.3 と 2.2（題が無いときのアイコン）**: 題が空だと Windows は `--icon` のアイコンを出さないと書かれている。Windows 10/11 でもそうかは【実機】。
   - 案: 2.3 の末尾に「題が無いときにアイコンが出るかは Windows に任せる」を足す。
8. **4.1・4.2（交代モード）**: 台本が順番待ちの隠れたゴーストには、ほかのイベントを送らない決まりがある（2.7）。要件はこの場面を書いていない。
   - 案: 「While 出したゴーストが、交代モードで隠れていて台本が順番待ちである間, when 通知が押されたか消えたとき, the areka shall ほかのイベントと同じにイベントを送らず、記録に残す。」
   - 別の案: 通知を押したのは利用者の操作なので、`OnTrayBalloonClick` だけは送る。決まりに例外を作ることになる。
9. **4.8（読み直しの後）**: 読み直しの途中に届いた知らせは、今の作りでは捨てられる。文は「読み直された後に」なので矛盾しない。途中の知らせも 4.7 と同じに捨てると 1 文足すと、テストで固定できる。
10. **4.9（途中の決まり）**: 「返事」についての文だが、切り替えと終了の途中はイベントそのものが送られない。
    - 案: 括弧の後半を「切り替えと終了の保留中と途中は、イベントそのものを送らず記録に残す」に替える。

## 6. 実装の形

### 6.1 通知の控えをどこに置くか

**案 A: 既存のファイルを広げ、控えを reactor のスレッドの `Slot` に置く**

`Slot` に、題・本文・通知の番号・「出た」の印を足す。知らせが来たら `TrayIcons` が判断し、題と本文を付けた `Notice` を主スレッドへ送る。

- ✅ 断られたことも知らせも同じスレッドの中で順に扱える。戻りの知らせが 1 種類で済む
- ✅ `IconShell` の代役で判断を全部テストできる
- ❌ `tray.rs` は 793 行で、`tasktray-ghost-icon`・`tasktray-minimize`・`tasktray-icon-animation` も同じファイルに足す。1,000 行の上限に近づく
- ❌ `areka-reactor` は「描くだけで意味を知らない」決まりなので、Reference の中身を持つことの是非を決める必要がある

**案 B: 控えを主スレッドの新しいファイルに置く**

reactor の側は「通知を渡す」「生の知らせ（出た・押した・時間切れ・隠れた・断られた）と番号を返す」だけにする。`crates/areka/src/reactor/` の新しいファイルが、席・ゴーストの `dir`・題・本文を控え、イベントに写す。

- ✅ 描く側と意味の側の分け方が今の決まりと合う
- ✅ ゴーストの替わりの判定（4.7・4.8）と交代モードの判定が同じ所にまとまる
- ✅ 実機の答えで変わる対応表を、純関数 1 つに閉じ込められる
- ❌ 渡してから結果が戻るまでに間が在る。次の通知を渡した後に前の通知の知らせが届く場合があるので、知らせに「渡した通知の番号」を付ける

**案 C: 分け持つ（渡す側に番号、主スレッドに意味）**

reactor の側の新しいファイル（例: `reactor_thread/tray_balloon.rs`）が、アイコンごとに「今の通知の番号」と「出たか」だけを持つ。知らせには番号を付けて返す。主スレッドは番号で控えを引き、題・本文・宛先を決める。

- ✅ 案 B の良い点を保ち、番号と Windows の知らせの順を同じスレッドで決められる
- ✅ `tray.rs` への追加は腕と呼び出しだけになる
- ❌ 控えが 2 か所に分かれる。どちらが何を持つかを設計に書く必要がある

**推すのは案 C**。知らせの順を正しく見られるのは reactor のスレッドだけで、宛先を正しく決められるのは主スレッドだけだからである。

### 6.2 前の通知の知らせとの分け方

`NIN_BALLOONSHOW` を境にする形を勧める。前の通知が片付かないうちに次を渡したら、次の通知の「出た」が届くまでに来た「押した・消えた」は、前の通知のものと見て捨てる。前の通知が無いときは「出た」を待たずに受ける。

この形は、次の 2 つが実機で成り立つときだけ正しい。

- 「出た」が、通知ごとに必ず 1 回届く。
- 前の通知がまだ出ていないうちに次を渡したとき、前の通知の「出た」が届かないか、届いても数で分けられる。

置き換えの頼み方は 2 つある。

| 頼み方 | 良い点 | 悪い点 |
| --- | --- | --- |
| 中身を入れた `NIM_MODIFY` を 1 回渡す | 呼び出しが 1 回で済む。描かれる前に消える不具合を避ける | 前の通知が残って順番待ちになるかもしれない |
| 空の `szInfo` で消してから渡す | 前の通知が確実に消える見込み | 出した直後だと新しい通知まで消えるという報告がある。余分な `HIDE` が届く |

先に 1 回の形を測り、順番待ちになるときだけ 2 つ目を測る。

### 6.3 受け口の置き場

> 今の形: 受け口は本体に置き、`areka-interface` の `ScriptCueSinks` へ自分で登録する。中身は `design.md` が正本。

| 案 | 中身 | 向き |
| --- | --- | --- |
| `areka-runtime` に新しい受け口を置き、受け端を `RuntimeLines` で席へ渡す | `OtherGhostCueSink` と同じ形 | `runtime_boot.rs` の並びに 1 つ足すだけで済む。brief の「触るファイル」とも合う |
| 本体に置き、`seat_cues.rs` に 3 本目を足す | `UpdateCueSink` と同じ形 | 使う側と同じ crate に収まる。`BodySystems::cue_sinks` の配列の長さ（2）が変わり、試験の代役も直す |

`begin_talk` で送り手を控えるので、`Clone` に頼らず `BootCueSink` を自分で実装する（`other_ghost_cue.rs:122-142` が手本）。オプションの読み手は純関数として別の関数に分ける。

### 6.4 許可表の置き場

- **案 1**: `events.rs` の説明の表か許可表を新しいファイルへ移してから 2 行を足す。`allowed_static` と汎用の入口をそのまま使える。`events.rs` を触るほかの spec（`mouse`・`anchor` の系統など）と直列になる。
- **案 2**: `EventId` に専用の変種を足し、`move_complete.rs` と同じ形の新しいファイルで組み立てる。`events.rs` は触らないが、`msg.rs`・`actor.rs`・`mod.rs` に腕が増える。固定の名前 2 つのためには大きい。

**推すのは案 1**。イベントを足すほかの spec も同じ壁に当たるので、先に着地した spec の分け方に従う（「文書だけのウェーブの約束」⑷）。

## 7. 規模と危うさ

- **規模: L（1〜2 週）**。出す道・受け口・許可表は先例の写しで M に収まる。実機の測りと、その答えによる対応表の直しがある。
- **危うさ: 中**。骨組みは先例どおりである。知らせの届き方だけが不明で、変わる所は対応の純関数と置き換えの頼み方に閉じ込められる。「出た」が届かないと分かったときは 3.3 と 5.3 の要件を直すので、最初のタスクで測る。

## 8. 設計で決めること

1. 通知の控えの置き場（6.1。案 C を推す）。
2. 置き換えの頼み方と、前の通知の知らせとの分け方（6.2）。「出た」が届かないときの代わりも決める。
3. `NIN_BALLOONHIDE` を `OnTrayBalloonTimeout` に写す条件。areka が消したとき・アイコンを消したとき・エクスプローラーの立ち上げ直しを除く。
4. 土台が起動中のときの扱い（5 章の 5。捨てるか、最後の 1 つを出すか）。
5. 「アイコンが出ている」の判定（`registered`・`pending` のどれを使うか）と、断られたことの戻し方。
6. 許可表と説明の表の分け方（6.4）。
7. 受け口の置き場と、`runtime_boot.rs` の並びの位置（6.3）。
8. 「同じゴースト」の比べ方（`dir` を使うか）と、A → B → A と戻ったときの扱い。切り替えのときに出ている通知を消すか。
9. 交代モードで台本が順番待ちのゴーストへの扱い（5 章の 8）。
10. 話の最中の時間切れの返事（仮置き 10）。今の決まりでは置き換える。捨てるなら `value_replaces_active_talk` と `steady.rs` の腕に名前を足す（2.5）。
11. 複数行の本文を `szInfo` に入れるときの改行（`\r\n` か `\n`）と、255 単位を越えたときにどの行で切るか。
12. `SHQueryUserNotificationState` を記録の手がかりに使うか。使わないことを推す（集中モードが分からず、束縛が増える）。
13. MCP の台本の見分けと記録の形（`TalkSender` をそのまま載せるか）。
14. 記録の名前。終わったゴーストの知らせを `tray_icon_click_ignored` と分けるか。

## 9. 実機で測ること（最初のタスク）

どの行も、届いた知らせの種類・順・時刻を残す。機械は Windows 11 とし、できれば Windows 10 でも測る。

| # | 操作 | 決まること |
| --- | --- | --- |
| 1 | 通知を出す | `NIN_BALLOONSHOW` が必ず届くか・見え方・複数行と題なしの見え方 |
| 2 | 押す | `USERCLICK` の数。`NIN_SELECT` も届くか（要件 4.10） |
| 3 | 閉じるボタンで閉じる | `TIMEOUT` か `HIDE` か（要件 4.2） |
| 4 | 時間切れ | `TIMEOUT` か。通知センターに残るか |
| 5 | 通知センターから押す・そこで消す | 後から届く知らせ（要件 4.4） |
| 6 | 出ている間に次を渡す（1 回の形・消してからの形） | 置き換えか順番待ちか・前の通知の知らせ（要件 3） |
| 7 | 出る前に続けて 2 つ渡す | 「出た」の数 |
| 8 | 集中モードで出す | 戻り値・`SHOW` の有無・`TIMEOUT` が届くか（要件 5.3） |
| 9 | areka の通知の設定を切って出す | 同上 |
| 10 | 2 体が同時に出す | ほかのゴーストの通知への影響（要件 1.3） |
| 11 | 出ている間に文言か絵を書き直す | 通知が残るか（要件 1.5・1.6） |
| 12 | 出ている間にアイコンを消す・エクスプローラーを立ち上げ直す | `HIDE` が届くか |

## 10. 出典

検索の要約だけで見たページである（原文は未読）。

- `Shell_NotifyIcon`: https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw
- `NOTIFYICONDATA`: https://msdn.microsoft.com/en-us/library/bb773352.aspx
- タスクバー（`NIN_BALLOONSHOW`）: https://learn.microsoft.com/en-us/windows/win32/shell/taskbar
- 閉じるボタンと `TIMEOUT`（2002 年）: https://learn.microsoft.com/en-us/archive/msdn-magazine/2002/november/system-tray-balloon-tips-and-freeing-resources-quickly-in-net
- 閉じるボタンと `HIDE`（個人の投稿）: https://github.com/dean-plude/NovaOS/pull/667
- 2 つ目が置き換わる（個人の投稿）: https://github.com/arellak/Wisp/issues/293
- 溜まる・1 つずつ出る: https://learn.microsoft.com/en-us/answers/questions/1377262/balloontip-(toast-notification)-does-not-disappear
- 直後に消すと描かれない（個人の投稿）: https://github.com/edmonbpb/updategate/pull/23
- 抑えられても真が返る（個人の投稿）: https://github.com/potasiyam/avro-for-windows/issues/55
- `QUERY_USER_NOTIFICATION_STATE`: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state
- `uTimeout` と表示の長さ: https://devblogs.microsoft.com/oldnewthing/20110518-00/?p=10643
- `ToastDismissalReason`: https://learn.microsoft.com/en-us/uwp/api/windows.ui.notifications.toastdismissalreason
- AUMID と未包装のアプリのトースト: https://learn.microsoft.com/en-us/windows/apps/design/shell/tiles-and-notifications/send-local-toast-other-apps
- `AppNotificationManager`: https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/app-notifications-quickstart

## 11. 設計の調べと決定（2026-12-23・`/kiro-design`）

### 11.1 進め方

- 種類は「今ある仕組みの拡張」。軽い調べで足りるが、Windows の知らせの部分だけは外の文書も読んだ。
- 読んだ決まり: `japanese-writing`（文章）、`kiro-spec-design` の設計の決まり・まとめ方・関門。ほかに当たるスキルは無い。
- コードは作業木（247065e）で読み、`main`（a083c2d）との差を確かめた。`popup-menu-redesign` の着地で `api.rs` は 511 行、`reactor_thread/mod.rs` は 610 行、`trial.rs` は 558 行になった。設計が使う型と関数の形は変わっていない。

### 11.2 Microsoft の文書（GitHub の写し）

`learn.microsoft.com` はこのセッションから開けなかった。元になる `MicrosoftDocs/sdk-api` の写しは開けたので、読み取りの道具が抜き出した文で確かめた。全文は読んでいない。最初のタスクで原文を読み直す。

| 分かったこと | 設計への影響 |
| --- | --- |
| `NIN_BALLOONHIDE` は「アイコンを消したときなど、通知が消えたとき」に届き、「時間切れかクリックで消えたときは届かない」 | 画面に出ている通知の `HIDE` を閉じるボタンと読む根拠になる |
| 「1 つのタスクバーに出る通知は 1 度に 1 つ。新しい通知は列に入り、古い通知が消えてから出る」 | 置き換わらず順番待ちになる場合に備え、`AwaitShow`・`Unseen`・`Unsure` を置く |
| 題が空ならアイコンは出ない | 要件 2.3 の但し書きのとおり |
| `NIIF_RESPECT_QUIET_TIME` は初回ログインの 1 時間に出さない指定で、常に付けることを勧めている。抑えられたら `HIDE` が届く | 付けない。利用者が書いた台本の知らせを areka の判断で減らさないため |
| 英語では本文 200 字・題 48 字までを勧めている | 上限は配列の長さ（255・63 単位）のままとする |

- https://raw.githubusercontent.com/MicrosoftDocs/sdk-api/docs/sdk-api-src/content/shellapi/nf-shellapi-shell_notifyiconw.md
- https://raw.githubusercontent.com/MicrosoftDocs/sdk-api/docs/sdk-api-src/content/shellapi/ns-shellapi-notifyicondataw.md

### 11.3 まとめ（一般化・借りる物・減らした物）

- **一般化**: 「断られた」「出なかった」「区別できない」「立ち上げ直しで消えた」を、どれも「反応として扱わない終わり」`Silent(理由)` にまとめた。主スレッドの判定は 1 本で済む。
- **借りる物**: 席ごとの受け端（`seat_cues`）・汎用の入口（`RaiseEvent` と返信端）・交代モードの判定（`withhold_event`）・土台の列。新しい仕組みは通知の状態だけである。
- **減らした物**: 主スレッドへの「出た」の知らせ（使う所が無い）・待ちの時計・`SHQueryUserNotificationState`・イベントの組み立て関数・残す形の確かめの筋書き。

### 11.4 8 章の 14 件の答え

| # | 決めたこと |
| --- | --- |
| 1 | 案 C。reactor は番号と段階、主スレッドは題・本文・宛先を持つ |
| 2 | 中身を入れた `NIM_MODIFY` を 1 回。「出た」を境にする。前の通知の「出た」を見ていないときは 1 段慎重に扱う |
| 3 | `HIDE` は `Shown` のときだけ `OnTrayBalloonTimeout` にする。アイコンの消去は先に表から外し、立ち上げ直しは段階を戻すので混ざらない |
| 4 | 主スレッドで預かり、最後の 1 つを出す。土台の列に積むと全部が順に出てしまう |
| 5 | `registered && !pending`。断られたら `Silent(Refused)` を返す |
| 6 | 許可表をまるごと `events_allowed.rs` へ移す。冒頭の説明の表には足さない |
| 7 | 本体に置き、`seat_cues` の 3 本目・列の最後にする。使う側と同じ crate に収まり、`areka-session` に席の線と公開の口を足さずに済む |
| 8 | フォルダの最後の名前（`same_folder_name`）で比べる。`dir` の全体では、更新で置き場が写された同じゴーストを別物と見る。A → B → A は同じと見る。通知は消さない |
| 9 | `withhold_event` をそのまま呼ぶ |
| 10 | 変えない |
| 11 | `\r\n`。行を区別せず、つないだ後の 255 単位で切る。CRLF を割らない |
| 12 | 使わない |
| 13 | `TalkSender` を `origin` と `sender` の 2 欄に写す |
| 14 | 通知の記録は `tray_balloon_` で始め、アイコンのクリックの記録と分ける |

### 11.5 退けた案

- **「出た」が来たら、いつでも今の通知のものと見る**: 段階が 2 つ減る。ただし文書どおり順番待ちになると、出る前に 2 つ渡しただけで取り違える。
- **区別できない状態を、前の通知の終わりを見るまで続ける**: 「出た」が 1 度欠けると、後の通知のイベントを全部落とす。
- **許可表を 2 つに割る**: `ALLOWED_EVENT_IDS` を直に読む所が片方しか見なくなる。
- **知らせが来ない通知を時計で片付ける**: 通知は Windows が後から出してよいので、長さを決める根拠が無い。控えは席ごとに 1 つなので、残っても害が無い。

### 11.6 この文書の前の章で直す所

- 0 章・10 章の「原文は未読」は、上の 2 ページについては抜き書きまで進んだ。`SHQueryUserNotificationState` は未読のまま。
- 2.2 節の `NIF_INFO` などは、`main` の新しい束縛にもまだ無い。
- 2.6 節の「`dir` を比べれば分かる」は足りない（11.4 の 8）。
- 2.7 節の `frame/scale_notice.rs`・`frame/move_complete.rs` は `crates/areka-runtime/src/` に在る（`areka-session` ではない）。
- 5 章の 5（案 B）の「今の `Job` の列は起動中の仕事を溜めるので、追加の仕組みは少ない」は、「最後の 1 つだけ」を満たさない。主スレッドの預かりが要る。
- 2.1 節に無かった点: 受ける窓を得られなかったとき、列に積んだ仕事は debug の記録だけを残して消える（`tray.rs` の `drain`）。通知では `run_job` が先に答える。

## 12. 自分の通知の見分け（2026-12-30）

`msix-notification-listener` が着地し、「通知を受け取る」を選ぶと Windows の通知が `OnOSNotification` で届く。台本から出した通知がここへ戻ると繰り返しになるので、見分ける手がかりを調べた。

今のコード（`main` 147f4cc）: `crates/areka/src/os_notification/watcher.rs` の `send` が、自分のパッケージの家族名と一致した通知を除く。zip 版は `own_family` が `None` なので、この比べが働かない。`windows_port.rs` の `read` が取るのは、家族名・表示名・文の要素の 3 つで、AUMID は読まない。

公式の文書（原文を読んだ）:

| 分かったこと | 出どころ |
| --- | --- |
| 明示の AUMID が無いアプリには Windows が内部の AUMID を付ける。「Applications cannot retrieve a system-assigned AppUserModelID.」 | https://learn.microsoft.com/en-us/windows/win32/shell/appids |
| 明示の AUMID を使うなら、動いている窓・プロセス・ショートカット・ファイルの関連付けの全部に同じ値を付ける | 同上 |
| `AppInfo.AppUserModelId` は通知の持ち主のアプリの AUMID を返す。`Shell_NotifyIcon` の通知で何が入るかの記載は無い | https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.appinfo.appusermodelid |

検索の抜き書きで見たこと（原文の全文は読んでいない）:

- `Shell_NotifyIconW` の Remarks: Windows 10 では通知がバナーで出て通知センターに残る。Windows 11 では、時間切れか閉じたバナーは通知センターに出ない。測り 4・5 の仮の答えと比べる。
- `NOTIFYICONDATAW` の Remarks: 1 度に出る通知は 1 つで、次の通知は列に入り、前の通知が消えてから出る。測り 6・7 の仮の答えと比べる。

公式でない報告が 1 件在る（GitHub の `littlejlib/traynotify` の説明を、検索の要約で見た）。通知の送り元は `Microsoft.Explorer.Notification.{GUID}` で、GUID は exe の場所で決まり、プロセスに設定した AUMID は効かないという。正しければ、送り元で exe を分けられるが、値を前もって求める公の手段は無い。設計の根拠には使わず、測り 13 で見る。

`msix-notification-listener` の実機の試しでは、package identity の無いプログラムからも 24 件全部で表示名・AUMID・文の要素が読めた。その中に `Shell_NotifyIcon` の通知が在ったかは書かれていない。
