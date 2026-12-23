# ギャップ分析: shell-companion-balloon

2026-12-23・`main` の `e501787` の上のブランチで、要件（未承認）と今のコードを突き合わせた。Linux で読んだだけで、ビルドとテストは回していない。案は選択肢であり、決めるのは要件の話し合いと設計である。パスの `session` は `crates/areka-session/src`、`runtime` は `crates/areka-runtime/src`、`ghost` は `crates/areka-ghost/src`、`sylphya` は `crates/areka-sylphya/src` を指す。

## 1. 要点

- **作れる**。シェルの指定を読む部品、バルーンを決める鎖、シェルごとの記憶の置き場は、どれも在る。新しく要るのは「着替え用の鎖」「履歴の鍵」「シェルとバルーンを 1 回の切り替えで運ぶ段」の 3 つである。
- **一番難しいのは一度に替える所（要件 5）**。今の切り替えは、進行中の印・資産の依頼・seriko への依頼・後始末のどれも、シェルかバルーンの片方だけを運ぶ。後始末を単純に 2 回つなぐと、新しいシェルが足すスコープの窓が作られない（4.4）。
- **要件 5.1 の「その間に新しい台詞を始めない」は、今の仕組みでは守れない**。切れ目の返事の後、差し替えが済むまでの数フレームに台詞の開始を止める口が kanade に無い（4.5）。
- **履歴の置き場には、要件が触れていない結果が 4 つある**。ゴーストの中のシェルは `refresh,1` の入れ直しで履歴が消える。書けないと areka が終了する。エイリアスのシェルでは作者の作業フォルダに記憶のファイルができる。書庫に作者の記憶が混ざると、それが履歴として読まれる（3.2）。
- **要件の事実の誤りが 1 つある**。検体の `claudia` と `emily4` で `balloon` を書いているのは、シェルではなくゴーストの `descript.txt` である（7 章の P1）。
- 規模は M の上（12〜16 タスク）、危険は中。分けるなら「決め方と起動」と「着替え」の 2 段が自然である（8 章）。

## 2. 要件と今ある物の対応

印: 在る＝そのまま使える、**足りない**＝作る、**制約**＝今の形に縛られる、**不明**＝測るか設計で確かめる。

| 要件 | 今ある物 | 差 |
|---|---|---|
| 1.1・1.2 シェルの 2 つの鍵 | ゴースト用の `standard_balloon_keys`（`ghost/catalog.rs:379`）は `ghost/master/descript.txt` に固定。中の `read_descript`（同 532）は任意の `descript.txt` を読める | **足りない**（小）。シェルのフォルダを受ける読み手を足し、`StandardBalloonKeys` を共用する |
| 1.1 同梱の最初の 1 個 | `companion_balloon(dir)`（`catalog.rs:308`）は `<dir>/install.txt` を読むので、シェルのフォルダをそのまま渡せる。シェルの `install.txt` は残る（除くのは `Supplement` だけ＝`crates/areka-nar/src/plan.rs:243`） | 在る |
| 1.3 使えるバルーンと探す順 | `balloons_for`（`ghost/catalog_roots.rs:261`）。実際は エイリアス → ゴーストの中 → 根 の 3 段 | 在る。要件の文がエイリアスを落としている（P4） |
| 1.4・1.5 フリーシェル・入れ直しなし | 使うときに読むので、そのまま成り立つ | 在る |
| 1.6 UUID | `find_balloon_by_name`（`session/boot_resolve.rs:165`）へ `ghost-uuid` が照合を足す | 在る。同じ関数で引けばよい |
| 1.7 読めないとき | 無いときは黙って無し、読めないときは `warn!`（`catalog.rs:322-337`・`548-562`） | 在る |
| 2.1〜2.5 着替えの順 | 着替えはバルーンに触れない（`runtime/frame/switch.rs:680-803`）。`resolve_balloon` は唯一・既定・無作為まで進む（`boot_resolve.rs:327-348`） | **足りない**。「どの段でも決まらない」を返す着替え用の鎖が要る |
| 2.6 入口 | メニューと台本は `request_skin_switch` の 1 本を通る（`session/shell_balloon_switch.rs:126`） | 在る |
| 3.1〜3.5 履歴 | `LastBalloon` を書く所は 3.1 節の 3 つ。`PersistScope::Shell` へ書く本番のコードは無い | **足りない** |
| 3.8 読み取りだけ | 書きは控えられ（`PersistOutcome::Withheld`）、控えた値は `load_scope` で読み返せる。置き場の口はプロセスに 1 つ（`sylphya/store/backend.rs:242`） | 在る |
| 3.9 置き場 | `shell_memory_root`（`ghost/shell_id.rs:66`） | 在る。**制約**は 3.2 節 |
| 4.1・4.2 起動の順 | `resolve_balloon_for_ghost`（`session/boot_config.rs:475`）を、起動・切り替え・2 体目以降が全部通る | **足りない**（段を足す） |
| 4.3 実際に立つシェル | シェルは後で別に決まる（`session/ghost_session.rs:195-220`） | **足りない**（5 章） |
| 4.5・4.6 | 起動は `OnBalloonChange` を送らない。最後の段は `resolve_balloon_or_last_resort`（`boot_config.rs:576`） | 在る |
| 5.1〜5.7 一度に替える | 片方ずつの切り替えだけ | **足りない**（4 章） |
| 5.8 印・説明書・更新・プロパティ | 読む所は全部、席の `current.balloon` か `install_scope_props` を見る（`crates/areka/src/menu/balloon_frame.rs:47`・`menu/readme_window.rs:156`・`update/desk.rs:714`・`session/hooks.rs:91-104`） | 在る。`finish_balloon` と同じ後始末を通せば満たす |
| 6.1 自分自身への着替え | 入口は今のシェルかを判定できる（`shell_balloon_switch.rs:448`）が、受理の後は区別しない | **足りない**（小） |
| 6.2 読み直し | `accept_skin` を別に呼ぶ（`session/reload.rs:646`）ので、鎖を入口の側に置けば決め直さない | 在る |
| 7 文書と台帳 | `doc/COMPAT_ARCHITECTURE.md` 439〜441 行、`doc/ukadoc-coverage/ledger/assets.toml` 2613・2824・3307・3325・3868 行 | 直す。正典の写し `catalog.toml` に、シェルの `balloon`・`default.balloon.path` は今は無い（要件 7.3 の前提は正しい） |

正典は ukadoc の MCP で読み直した。着替えの順・履歴・標準バルーンの定めは、要件の「正典」の表と一致する。

## 3. 履歴の記憶

### 3.1 前回のバルーン（`LastBalloon`）を書く所

| 所 | 契機 | 利用者の選択か |
|---|---|---|
| `LastUsed::record`（`boot_resolve.rs:624`）。呼び手は起動の直後（`session/boot_seam.rs:81`）と、切り替えの定常到達（`session/ghost_switch_notice.rs:248`） | 起動・切り替え・2 体目以降・SHIORI だけの読み直し | いいえ |
| `record_last_balloon`（`boot_resolve.rs:671`）。呼び手は `finish_balloon` → `record_memory` → 口 `record_last_skin`（`frame/switch.rs:872`・`hooks.rs:106`） | メニューと `\![change,balloon]` の完了 | **はい。今はこの道だけ** |
| `remember_balloon`（`crates/areka/src/install/desk.rs:535`） | バルーンだけの書庫のインストール | いいえ（要件 3.3） |

名前での書き込みは鍵の表が断る（`sylphya/keytable.rs:86-93`・146）。`finish_balloon` は、読み直しなら記憶より前に戻る（`switch.rs:859`）。したがって履歴を書く場所は、`finish_balloon` の 872 行と同じ所である。着替えで自動で替わったときに同じ関数を通すなら、「利用者の選択か」を引数で分けなければ、要件 3.3 を破る。

### 3.2 置き場の性質

置き場の案は 2 つある。

- **S1（要件 3.9 のとおり）**: `PersistScope::Shell` へ書く。
- **S2**: ゴーストの記憶に、シェルの識別子と組にした並びを 1 つの鍵で持つ（席の名簿が `areka.last.ghost` に並びを入れているのと同じ形）。

| 観点 | S1 | S2 |
|---|---|---|
| `refresh,1` での入れ直し | **ゴーストの中のシェルの履歴は消える**。`Replace` は除外マスクの名前だけを下敷きに写し（`crates/areka-nar/src/install.rs:334-337`・`422`・`456-463`）、`profile` を守る特例は無い。フリーシェルの履歴はゴーストの側なので残る（`doc/freeshell.md:135`） | どちらも残る |
| `refresh` なしの入れ直し | 残る（`Overlay` は全部を写す・同 330-332） | 残る |
| ネットワーク更新 | 残る。確定は定義に在るファイルだけを置き、他に触らない（`crates/areka-update/src/commit.rs:5`）。`delete.txt` が `profile` を名指せば消える（`delete.rs:103-162`） | 残る |
| 書けないとき | **areka が終了コード 1 で終わる**。記憶の書きの失敗はスコープを問わず致命の道へ入る（`session/write_failure.rs:48-51`・`79-93`）。起動の前の確かめは App と Ghost だけで、シェルの置き場は見ない（同 157-168） | 起動の前の確かめが届く |
| エイリアスのシェル | 作者の作業フォルダに `profile\areka\sylphya.sqlite` ができる。配布の書庫に混ざりうる | できない |
| 書庫に作者の記憶が混ざっていたとき | それが利用者の履歴として読まれ、同梱より優先される | 読まれない |
| 今の決まりとの一致 | 一致する | 要件 3.9 と `freeshell.md` 4 章の考えから外れる |
| 手間 | 小（鍵 1 つ） | 中（並びの読み書きと、消えたシェルの行の扱い） |

エイリアスのシェルでは、今も置き場がそのフォルダを指すが、本番の書き手が無いのでファイルはできていない。S1 では、この spec が最初の書き手になる。

### 3.3 シェルを替えた後の書き先と順

- `finish_shell` は 781 行で `set_shell_dir` を呼び、sylphya へ `SetLayerRoot` を送る（`ghost/runtime.rs:251-266`）。置き場が同じなら送らない。
- 書きは同じ通路の順に処理され、書き先は番人が投函を受けた時点の置き場に固定される（`sylphya/guardian.rs:229-241`・252-257）。
- そのため、`set_shell_dir` の**前**に履歴を書けば前のシェルへ、**後**なら新しいシェルへ入る。着替えの自動の切り替えは履歴を書かない（要件 3.3）ので、書き分けを守れば取り違えは起きない。
- 利用者の選択の切り替えは席ごとに 1 つしか進まない（`shell_balloon_switch.rs:163`）。シェルとバルーンの別々の切り替えが重なって書き先がずれることも無い。
- 着替えた先の履歴は、まだ sylphya の層になっていないので、`read_last`（`boot_resolve.rs:361`）と同じくファイルを直に読む。置き場は `shell_memory_root(根, ゴースト, 着替えた先)` で求める。

### 3.4 鍵

| 案 | 長所 | 短所 |
|---|---|---|
| K1: `LastBalloon` を Shell の範囲でも使う | 型を足さない | 名前で読むと シェル → ゴースト の順に重ねて引かれる（`sylphya/store/read.rs:12-17`）ので、`areka.last.balloon` の答えが履歴に替わる |
| K2: 新しい鍵を足す | 意味が混ざらない | `persist/mod.rs` の列挙と 2 つの変換、`keytable.rs`、告知の語（`session/alert.rs:122`）、`keytable_tests.rs` の網羅の 4 か所を直す |

推しは K2。

### 3.5 そのほか

識別子が同じ別のフリーシェル 2 つは、今も記憶を共有し、警告 `shared_shell_id_clash` が出る（`session/roots/report.rs:236`）。履歴も共有される。要件 3.2 はゴーストどうしの分離なので破らない。

## 4. 着替えの切り替え

### 4.1 今の流れ

入口（UI のスレッド）で候補を読んで切り替え先を決める → kanade に台詞の切れ目を頼む → 背景のスレッドで資産を作る → 両方がそろったら seriko に差し替えを頼む → 返信がそろったら `finish_shell` か `finish_balloon` が後始末をし、記憶とイベントを出す。

### 4.2 どこでバルーンを決めるか

| 案 | 内容 | 長所と短所 |
|---|---|---|
| G1: 入口（UI） | `request_skin_switch_with` で決め、フォルダを資産の依頼に載せる | 決める関数は `areka-session` に在り、そのまま呼べる。`SwitchContext` は根・ゴースト・今のバルーンを持つ（`shell_balloon_switch.rs:382-396`）。今の入口も同じスレッドで目録を読む（同 138-143・`shells_for` は 2 回走査する）。`descript.txt` 2 つ・`install.txt` 2 つ・記憶 1 つ・バルーンの目録の読みが増える。記憶の錠に当たると最大 1 秒待つ（起動と切り替えも同じ） |
| G2: 背景のスレッド | 資産づくりの中で決める | UI を止めない。`areka-runtime` は `areka-session` に依存しない（`structure.md:336`）ので、鎖を下へ移すか関数を渡す。決まった段の記録とテストの差し込み口も移す |

推しは G1。切り替えの待ちの間は別の切り替えが断られるので、入口で決めたバルーンが古くなるのは、その間にフォルダが消えたときだけで、資産づくりの失敗（要件 5.7）として扱える。

「使用中と違うか」（要件 2.2）は**フォルダの場所**（`same_root`）で比べる。フォルダ名だけだと、ゴーストの中と根の同じ名前を区別できず、引数で渡したバルーンは名前を持たない（`boot_resolve.rs:265-269`）。

### 4.3 一度に替える形

| 案 | 内容 | 長所と短所 |
|---|---|---|
| X1: 1 回の切れ目で 2 段続ける | 両方の資産を先に作る。シェルの差し替えが済んだら、切れ目を待ち直さずにバルーンの差し替えを頼み、最後にイベント 2 つを出す | seriko と表示の橋渡しを変えない。バルーンだけの失敗（5.7）が自然に分かれる。数フレームの間、新しいシェルと古いバルーンが並ぶ |
| X2: 1 つの荷物で同時に替える | `SwapPayload`・`SerikoReplace`・`Rebased` に両方を載せる | 同じフレームで替わる。seriko のアクター（`crates/areka-seriko/src/actor.rs:255-335`）、橋渡し（`runtime/adapter.rs:192-238`）、返信の数え方（scope だけが鍵）を変える。片方だけの失敗の形を新しく決める |
| X3: 別々の切り替えを 2 回 | 着替えの完了の後に、バルーンの切り替えを頼む | 変更は最小。`OnShellChanged` の台詞が古いバルーンで始まり、切れ目を 2 回待つので、要件 5.1・5.2 を満たさない |

推しは X1。X2 は、2 段の間の見た目が実機で問題になったときの次の手とする。

### 4.4 X1 で守ること

- **スコープを足す後始末は最後に 1 回だけにする**。今は `finish_shell` の直後に `settle_after_switch(Some(declared))` が、窓の無いスコープを作成待ちに入れる（`switch.rs:600`・`frame/scope_add.rs:574`〜）。続けてバルーンの差し替えに進むと、確定で呼ぶ `cancel_pending`（`switch.rs:88-90`）がそれを捨てる。バルーンの後始末は `None` を渡す（同 618）ので、足し直されない。両方の材料を入れ替えた後に、`declared` を渡して 1 回だけ呼ぶ。
- **バルーンの資産のスコープを、新しいシェルの集まりで絞る**。シェルの資産は `declared` で絞る（`switch_assets.rs:257-261`）が、バルーンは依頼の列のまま作る（同 307-318）。絞らないと、シェルの段で外した窓の分が残る。
- **イベントを後始末から切り離す**。`finish_shell` は末尾で `OnShellChanged` を出す（794-802）。2 段目の結果が出るまで遅らせる。バルーンの段が失敗しても、`OnShellChanged` は必ず 1 回出す。
- **今の `step_waiting`・`step_committed` は、失敗すると印を消して終わる**（218-243・548-562）。2 段目の失敗は「シェルは成功」として別に扱う。完了の記録 `skin_switch_done`（621）も 1 回にする。
- **資産の失敗を分ける**。シェルの資産は `Result` のまま、バルーンの資産は成功の中に失敗を持てる形にする。
- 配置の値は `finish_shell` が古いバルーンの値で解き（732-757）、`finish_balloon` が新しい値で解き直す（819-856）。ふつうに 2 回切り替えたときと同じ道なので、新しい計算は要らない。

### 4.5 台詞とイベント

- 知らせの Reference は今の形を使える。`OnShellChanged` は 名前・ゴースト名・パス（`switch.rs:801`）、`OnBalloonChange` は 名前・パス（同 878）。
- **後の応答が前の台詞を置き換える、という要件の説明は正しい**。`value_replaces_active_talk`（`crates/areka-kanade/src/schedule/events.rs:333-342`）は、`OnSecondChange`・倍率の 2 語・失敗の 2 語のほかを置き換えると答え、`steady.rs:815-823` が今の台詞を差し替える。`OnShellChanged` が台詞を返さなければ（204）、`OnBalloonChange` の台詞が残る（842）。
- ただし前の台詞も 1 度は始まる。先頭に在る命令は、置き換わる前に実行されうる。
- 終了か切り替えの保留中なら、2 つとも送られずに捨てられる（`schedule/change.rs:98-117`）。今と同じである。
- **切れ目の後に台詞を止める口は無い**。`AwaitTalkGap` は切れ目に達したことを 1 回返すだけ（`schedule/talk_gap.rs:1-11`）。返事から差し替えの完了までの間に、`OnSecondChange` やマウスの応答で台詞が始まりうる。今の 1 種類の切り替えにも同じすき間がある。止めるには kanade に新しい保留を足す。

### 4.6 行数と分け方

`frame/switch.rs` は 937 行で、上限 1,000 行は見張りのテストが守る（`crates/log-capture-kit/tests/file_length_guard_test.rs`）。4 本の設計も同じファイルに行を足す（6 章）。

| 案 | 動かす物 | 残り |
|---|---|---|
| F1（推し） | 後始末（`next_default_basis`・`finish_shell`・`finish_balloon`・`record_memory`・`raise_changed`、660〜929 行）を `frame/switch_finish.rs` へ | およそ 670 行 |
| F2 | `split`（102〜181 行）を別ファイルへ | およそ 855 行。2 段の進め方を足すと近づく |

F1 では、`next_default_basis` を使うテスト 2 つ（`frame_switch_basis_tests.rs:8`・`frame_display_scaling_boot_test_support.rs:54`）のために名前を再び公開する。動かすだけの変更を最初のタスクにする。着替えの鎖は `boot_resolve.rs`（729）と `boot_config.rs`（811）に足さず、新しいファイル（例 `session/balloon_choice.rs`）に置く。

## 5. 起動とゴーストの切り替え

### 5.1 バルーンを決める道

| 道 | バルーンを決める所 | シェルを決める所 |
|---|---|---|
| 最初の起動（インストールしてから起こす場合も） | `resolve_boot_with`（`boot_config.rs:359`） | `prepare_with_shell`（`ghost_session.rs:213-220`） |
| ゴーストの切り替え、倒れたときの既定への戻し | `boot_into`（`session/ghost_switch_boot.rs:400`） | 同上 |
| `\![reload,ghost]`、更新の後の読み直し | 同上 | **引数 `shell` で今のシェルを引き継ぐ**（`ghost_switch_between.rs:82-89`）。その `descript.txt` が無ければ記憶から決め直す（`ghost_session.rs:197-212`） |
| 2 体目以降、前回の並びの復元 | `boot_extra_seat_with`（`session/ghost_seat_extra.rs:84`） | `prepare_with_shell` |
| 最後の段（既定のゴースト） | `resolve_balloon_for_ghost(既定)`（`boot_config.rs:614`） | 無し（起こすのは別のゴースト） |
| SHIORI だけの読み直し | 決めない。今のバルーンを使う（`ghost_session_runtime.rs:102-106`） | 今のシェル |
| 動いている間のインストール | 決めない（`desk.rs:496-507`）。バルーンだけの書庫は前回のバルーンを書く | — |
| 引数でバルーンを渡した起動 | 鎖を通らない（`boot_config.rs:343-358`） | `prepare_with_shell` |

### 5.2 シェルを先に決めてよいか

`decide_boot_shell`（`boot_resolve.rs:458-479`）は、記憶を読み、シェルを探すだけである。乱数は使わず、記憶も書かない。2 回呼んでも答えは同じになる。ただし、次の 3 点に気をつける。

1. 前回のシェルが無いとき、警告 `boot_shell_missing` を呼ぶたびに出す（469）。「警告はここの 1 件」という約束（`ghost_session.rs:195`）と、件数を数えるテスト（`boot_shell_tests.rs:242`・`288`、`shared_shell_boot_tests.rs:130`・`265`、`boot_resolve_last_used_tests.rs`）がある。読めない `descript.txt` の警告も重なる。
2. 既定のシェルがゴーストの中に在ると `None` を返す。標準バルーンを読むには、`default_shell_folder` でフォルダを補う。
3. 読み直しでは記憶でなく**今のシェル**を使う。`resolve_balloon_for_ghost` の中で決めるだけでは、引き継ぐシェルが届かず、要件 4.3 を破る。

最初に触れたときだけ、古い `sylphya.toml` の取り込みが起きるが、1 回きりで、起動の道は今も読んでいる。

| 案 | 内容 | 長所と短所 |
|---|---|---|
| B1 | 決めた結果（フォルダと名前）をバルーンの決定と一緒に返し、窓の準備へ渡す | 決めるのは 1 回で、ずれない。3 つの入口と `ConfigInputs` の前後の引数が変わる。同じ所を `master-folder-resolve` も変える |
| B2（推し） | `decide_boot_shell` を「記録しない問い」と「記録する包み」に分ける。バルーンの側は記録しない方を呼び、引き継ぐシェルを引数で受ける | 変更が小さい。2 回読む。間に記憶を書く者は居ない（書くのは起動の成功の後） |

brief の「`resolve_balloon_for_ghost` の中で決めれば全部に効く」は、読み直しの引き継ぎを除けば正しい。

### 5.3 最後の段とテスト

- `NoBalloon` は、使えるバルーンの一覧が空のときだけ返る（`boot_resolve.rs:327-330`）。足す段は全部この一覧から引くので、**条件は変わらない**。`boot_config_last_resort_tests.rs`（493 行）と `ghost_switch_last_resort_tests.rs`（235 行）は、判定の書き換えは要らない見込み。
- 既定のゴーストを解く段（614）でも、既定のゴーストのシェルの指定が効くようになる。経路は `DefaultGhost` に置き換わり、記憶は書かない。要件 4.6 の「変えずに」とずれるかを決める（D9）。このときも `boot_shell_missing` を出さない。
- `BalloonRoute` に足す段（履歴・推奨・シェルの descript・シェルの同梱）は、`writes_memory`（71）が「書かない 3 つ」を挙げる形なので、自動で書く側に入る。
- `BalloonInputs` を欄ごとに組むのは本番 2 か所とテスト 2 か所だけである。

## 6. 設計が `main` に在る spec との重なり

`ghost-material-metadata` のほかはどれも `tasks-generated` で、実装はまだである（`ghost-material-metadata` に在るのは brief と仮の設計だけ）。

| spec | 重なる所 | そろえること |
|---|---|---|
| `master-folder-resolve` | `catalog.rs`・`boot_config.rs`・`boot_resolve.rs`・`shell_memory.rs`・`hooks.rs`・`SwitchBuildRequest::Shell` | `standard_balloon_keys`・`decide_boot_shell`・`read_last_*`・`shell_memory_root` が `&GhostHome` を受ける形に替わる。シェルの読み手はシェルのフォルダを受けるので影響しない。`companion_balloon` はゴーストの**入れ物**のフォルダのまま使う。既定のゴーストを解く所は記録を残さない `GhostHome::locate` を使う決まりがある。`ghost/master` を自分で組まない |
| `ghost-uuid` | `boot_resolve.rs` の `find_balloon_by_name` | あちらの設計 512 行が「この関数で引けば UUID も受ける」と名指ししている。シェルの `balloon` と `recommended.balloon` は必ずこの関数で引く |
| `composite-shell` | `switch_assets.rs`・`frame/switch.rs`・`shell_balloon_switch.rs`・`ghost_session.rs` | シェルの資産の依頼に根の並びが足される。資産の失敗を分ける形を先に決めた側に合わせる。バルーンの指定は合成シェル自身のフォルダだけから読む |
| `balloon-font-file` | `finish_balloon` | スコープの繰り返しの**前**でフォントの置き場を `target.dir` に替える。着替えの 2 段目も同じ関数を通す。`finish_balloon` の写しを作らない |
| `currentghost-property-others` | `finish_shell`・`set_shell_dir`・`install_scope_props` | 値はこの 3 つの中で替わるので、イベントより前に両方の後始末が済んでいればよい |
| `balloon-directional-offset-keys` | `finish_shell`（10 行以内）と「後始末の前か」の答え | 2 段の間を「後始末の前」に数えるかを、後から着地する側が確かめる |
| `seriko-missing-surface-default` | `split` のシェルの腕 | 行は減る。衝突は小さい |
| `install-package-type` | `resolve_boot_with` に約 20 行 | 起こすゴーストの段だけで、バルーンの段には触れない。あちらの設計 622 行が「同時に実装しない」と書いている |
| `property-catalog-lists`・`ghost-material-metadata` | `catalog.rs` | 別々の関数。実装の時期を重ねない |

この spec を後に着地させると、`frame/switch.rs` を分ける F1 が他の 4 本の差分とぶつかる。逆に、先に F1 を着地させるとあちらの設計の行番号がずれる。どちらでも `/kiro-validate-design` で読み直す。

## 7. 要件の問題と直し方の案

| # | 要件 | 問題 | 直し方の案 |
|---|---|---|---|
| P1 | 「今の areka」の 5・仮定 1 の理由 | 事実の誤り。`vendors/sample_ghost/` の 10 個の書庫を開くと、`balloon`（`claudia`・`emily4`）と `default.balloon.path`（`claudia`）は、どちらもゴーストの `ghost/master/descript.txt` にだけ在る。シェルの `descript.txt` に在るのは `sakura.balloon.offsetx` などの配置の鍵だけ | 5 の文を直し、仮定 1 の理由を「ukadoc の定め」だけにする。シェルの鍵を書いた検体は無いので、テストの材料は自作する |
| P2 | 5.1 | 「その間に新しい台詞を始めない」は今の kanade では守れず、テストもできない（4.5） | 「同じ切れ目で続けて替え、2 回目の切れ目を待たない」にする。止めるなら kanade の変更を範囲に入れる |
| P3 | 2.7 | 「引数の無い起動と同じ決め方」は、要件 4 の順（前回のバルーンや無作為を含む）とも読める | 「引数を渡さなかったときの**着替え**と同じ（2.1〜2.4）」にする |
| P4 | 1.3 | 今の探す順にはエイリアスの段が先に在る | 「`balloons_for` の今の順（エイリアス → ゴーストの中 → 根）」の意味の文にする |
| P5 | 3（漏れ） | 履歴を書けないときの扱いが無い。今の決まりでは areka が終了する。シェルの置き場は起動の前に確かめていない | 「今の記憶と同じに扱う（終了）」か「警告を残して続ける」を書く（D2） |
| P6 | 3.9（漏れ） | ゴーストの中のシェルを `refresh,1` で入れ直すと履歴が消える。フリーシェルでは消えない | 消えてよいと書いて文書にも載せるか、置き場を S2 にする（D1） |
| P7 | 3.1 | 今のバルーン自身を選び直したときに履歴になるかが読み取れない。今の道では切り替えとして完了し、書く | 「今と同じバルーンを選んだときも含む」と足す |
| P8 | 6.3 | 警告の対象が「指定」だけで、履歴と前回のバルーンが見つからないときが入るかが曖昧。前回のバルーンは今も `last_balloon_not_found` を出す | 履歴も 1 件と書き、欄の「項目名」の代わりに段の名前を認める |
| P9 | 4.6 | 既定のゴーストのバルーンを解く鎖にも新しい段が入るので、「変えずに」と言い切れない | 「最後の手段に入る条件と、記憶を書かないことを変えない」にする（D9） |
| P10 | 6.1・2.6 | `\![change,shell,random]` で他に候補が無いと今のシェルが選ばれる（`runtime/shell_balloon_resolve.rs:261-265`）。2.6 と 6.1 のどちらに当たるかが並べて読むと迷う | 6.1 に「`random` などで今のシェルに決まったときも含む」と足す。「自身」はフォルダの場所で比べる |

このほかの矛盾は見つからなかった。3.4 と 3.5（前回のバルーンも書く）、4.1（前回が先）、4.4（着替えた後の再起動）は、互いに合っている。2.4 で替わらなかったときは前回のバルーンを書かないので、直前にインストールで書かれた値は残る。

## 8. 案の全体と規模

| 案 | 中身 | 規模 | 危険 | 評価 |
|---|---|---|---|---|
| A: 今のファイルを広げる | 段を `boot_resolve.rs`・`boot_config.rs` に、2 段の進め方を `switch.rs` に足す | M | 中 | `switch.rs` が上限を超える |
| B: 着替えの部品を新しく作る | 決め方・運ぶ物・後始末を別の道にする | L | 高 | 後始末の写しができ、`balloon-font-file` などの変更が片方に届かない |
| C: 組み合わせ（推し） | 決め方だけ新しいファイル。後始末は F1 で分けて共用し、2 段の進め方（X1）を足す | M（5〜7 日） | 中 | 重なりが小さく、テストの足場を使い回せる |

- **タスクの見積もり: 12〜16**。SSP の測定 1、`switch.rs` を分ける 1、読み手（シェルと推奨）1、履歴の鍵と読み書き 1〜2、段を足した鎖 2、起動の配線 1〜2、入口での決めと記録 1、資産づくり 1、2 段の進め方と後始末 2〜3、文書と台帳 1〜2。
- **危険が中の理由**: 決め方は純粋な関数で前例が多い。2 段の進め方は、スコープの増減・失敗の分け方・イベントの順が組み合わさり、実の GPU を使う足場（Windows）でしか通しで確かめられない。
- **分けるか**: 1 本のままで進められる。分けるなら、⑴ 読み手・推奨・履歴・起動の順、⑵ 着替えで一度に替える、の 2 段にする。ただし ⑴ だけを出すと、履歴は溜まるが着替えには効かない。1 本の中でタスクの順をこの 2 段にするのが無難である。

## 9. 設計へ渡す決めごと

| # | 決めること | 選択肢（推し） |
|---|---|---|
| D1 | 履歴の置き場 | S1 シェルの範囲（推し・要件どおり。`refresh,1` で消えることを書く）／S2 ゴーストの側に並びで持つ |
| D2 | 履歴を書けないとき | 今と同じ致命（推し・決まりが 1 つで済む）／シェルの範囲だけ警告で続ける。エイリアスの先が書けない構成をどう見るかで変わる |
| D3 | 履歴の鍵 | K2 新しい鍵（推し）／K1 `LastBalloon` を使い回す |
| D4 | 着替えで決める場所 | G1 入口（推し）／G2 背景のスレッド |
| D5 | 一度に替える形 | X1 2 段を続ける（推し）／X2 1 つの荷物／X3 別々 |
| D6 | 台詞の開始を止めるか | 止めずに要件 5.1 を直す（推し）／kanade に保留を足す |
| D7 | `switch.rs` の分け方 | F1 後始末を出す（推し）／F2 `split` を出す |
| D8 | 起動のシェルの渡し方 | B2 記録しない問いを足す（推し）／B1 決めた結果を運ぶ |
| D9 | 最後の段の既定のゴーストで、シェルの指定を見るか | 見る（推し・同じ鎖で済む）／今の段だけで解く |
| D10 | 自動で替わったかの伝え方 | 後始末の引数で分ける（推し）／履歴用の口を `SessionHooks` に足して利用者の道からだけ呼ぶ |
| D11 | 書庫に混ざった作者の記憶 | 扱わない（推し・前回のバルーンにも同じ問題が今ある）／シェルを入れるときに `profile/areka` を除く（範囲の外の `areka-nar` に触れる） |

## 10. 調べ残し

- **SSP の測定 4 点**（要件の一覧のとおり）。X1 と G1 はどの答えでも骨組みが変わらない。外れたら直すのは、1 はイベントを出す 2 行の順、2 は鎖の並び、3 は起動の鎖の並び、4 は入口の「今のシェルか」の分かれ目である。
- X1 の 2 段の間に見える、新しいシェルと古いバルーンの組の長さ（実機の `since_commit_ms` で測る）。
- `standard_sizes_before`・`write_swapped_standard_sizes`・拡大率の結び直しを 2 段続けて呼んだときの値。ふつうに 2 回切り替えた値と一致するかをテストで見る。
- 入口で増える読みの時間（バルーンが多い置き場で、UI が止まる時間）。
