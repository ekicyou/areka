# ギャップ分析: msix-notification-listener

- 調べた日: 2026-12-28。対象は main `c80e80fef` と同じソース。
- 要件は未承認（`spec.json` は `requirements-generated`）。この文書は案と材料を示すだけで、決定はしない。
- コードの読み取りと公開資料の調査だけを行った。ビルド・テスト・areka の起動・同意の問い合わせは行っていない。
- 行番号は調べた時点の物。

## 1. 要約

1. **使い回せる物は多い。** SHIORI へイベントを送る道、起きているゴーストの一覧、右クリックメニューの項目、終了の後始末、MSIX 版の判定、マニフェストの能力の宣言は在る。
2. **無い物は 4 つ。** Windows の通知を読む層、新しい通知の見分け、WinRT の非同期の呼び出しを待つ形、イベントごとに記録の中身を省く仕組みである。
3. **要件 6.4 と 6.5 の字面では中身が漏れる。** areka は返事の台本を `OnTranslate` でもう一度 SHIORI へ送る。その Reference3 に元のイベントの Reference が全部入り、同じ `trace` の記録に出る。
4. **zip 版で通知を読めるかは確かめられていない。** Microsoft の資料には可否の記載が見つからない。第三者の報告 2 件では、許可は「許した」になったが、その後に `0x80070490` で失敗した（1 件は知らせの受け取りの登録、もう 1 件は失敗した行の記載なし）。一覧の読み取りの結果は載っていない。
5. **メニューの項目は、同じウェーブのほかの spec が持つファイルに触らずに足せる。** 触る約束の見直しが要るのは `crates/areka-kanade/src/actor.rs` だけである。

## 2. 通知の中身が記録に届く経路

### 2.1 記録の段と、既定で見える物

| 出口 | 既定の段 | 根拠 |
| --- | --- | --- |
| 標準出力・ログのファイル | `RUST_LOG`、無ければ `info` | `crates/areka-session/src/log_history.rs:735-757` |
| `get_log` | `info` 以上。`debug` と `trace` は `RUST_LOG` を変えても入らない | 同 157-172、446-449 |
| `get_log` の台詞の種類 | target `areka::log::script` の行 | 同 157-172 |
| panic の知らせ（`%TEMP%\areka-panic-*.txt`） | 常に書く | `crates/areka/src/panic_report.rs` |

- `get_log` は、選ばれた行の本文をそのまま返す（`crates/areka/src/mcp/get_log.rs:21-61`）。答えは接続先の AI のアプリへ渡る（`book/src/claude-desktop.md:395`）。要件 6.2「ネットワークへ送らない」にも関わる。
- `trace` を外すビルドの指定（`release_max_level_*`）は無い。配布版でも `RUST_LOG=trace` で出る。

### 2.2 経路の一覧

| 番号 | 経路 | 段 | 中身 | 今の要件で防げるか |
| --- | --- | --- | --- | --- |
| P1 | `shiori_request`（`crates/areka-kanade/src/actor.rs:725-736`、値は 730） | trace | `OnOSNotification` の Reference 全部 | 防げる（6.4） |
| P2 | **`OnTranslate` の `shiori_request`**（`actor_translate.rs:38,41` が同じ関数を通る。組み立ては `schedule/events.rs:668-679`） | trace | Reference0 に返事の台本、**Reference3 に元のイベントの Reference 全部** | **6.4 の字面では防げない** |
| P3 | 再生した台詞（`schedule/script_log.rs:31`、出どころの判定は 51-75） | **info** | 返事の台本の全文 | 防げる（6.5） |
| P4 | 台本を持つ後続のイベント。`OnBalloonBreak`（`events.rs:756-765`）、`OnChoiceTimeout`（同 741-747）、`OnBalloonClose`・`OnBalloonTimeout`（`balloon_events.rs`） | trace | 再生していた台本 | 防げない |
| P5 | `OnOtherGhostTalk` でほかのゴーストへ回る台本（`crates/areka-session/src/other_ghost_talk.rs:30-77`） | trace。相手が台詞にすれば info | 返事の台本 | 防げない（要件の議題 8 に記載済み） |
| P6 | 利用者が選んだ選択肢とアンカー（`schedule/steady.rs:324`、`schedule/anchor.rs:67-76`、`crates/areka-input/src/balloon.rs:153`） | info | ゴーストが選択肢の文字に中身を入れた場合だけ | 防げない |
| P7 | 解釈できないタグや、タグの引数の記録（`crates/areka-sakura/src/compile.rs:467,565`、`crates/areka-ghost/src/script_raise_sink.rs:44-50,77-84`、`crates/areka-session/src/readme/opener.rs` ほか） | info〜error | 中身がタグとして読まれた断片 | 防げない |
| P8 | ゴーストの DLL の標準エラー出力（`crates/areka-shiori-client/src/process_host.rs:462-467`）と、読めない応答の 1 行目（同 `client.rs:394-401,456-463`）。SHIORI が記録に残すよう頼んだ文（`book/src/trouble.md:263-271` に記載。書く所のコードは未確認） | debug〜error | SHIORI が書いた物 | 防げない |
| P9 | panic の知らせ | 常時 | panic の文に中身を入れた場合だけ。局所変数の値は書かない | 新しいコードが中身を panic の文に入れなければ防げる（6.6） |

送れなかったときの記録（`schedule/change.rs:95,99`、`actor.rs:824-850`）は、イベントの名前と理由だけを書く。中身は出ない。

### 2.3 既にある仕組み

- **イベントごとに Reference や台詞を省く仕組みは無い。**
- 参考になる前例は 2 つある。キー入力は、打ったキーの列を `debug` にだけ書く（`crates/areka/src/key_press/mod.rs:3`）。SSTP と `\![raise]` の記録は、値の代わりに `reference_count` を書く。

### 2.4 隠す場所の案

| 案 | 内容 | 良い点 | 弱い点 |
| --- | --- | --- | --- |
| M1 | `actor.rs:730` の 1 行だけを、値を省く関数の呼び出しに変える。関数は別のファイルに置き、`OnOSNotification` と、Reference2 が `OnOSNotification` の `OnTranslate` を見る。`script_log.rs` は `record` の中で分ける | P1〜P3 を防ぐ。書く所で止めるので、出口が増えても漏れない | `actor.rs` は同じウェーブの `shell-tooltip` が触る。brief の「触らない」を直す必要がある |
| M2 | `script_log.rs` だけを変え、`trace` に出ることを説明に書く | 既定の記録では P3 まで防げる。`actor.rs` に触らない | 要件 6.4 を下げることになる |
| M3 | 記録の出口（`log_history.rs`）で行を選んで消す | kanade に触らない | 出口ごとに要る。行の文字列に頼るので、書式を変えると黙って漏れる |

M1 と `shell-tooltip` の変更は同じファイルの離れた場所である（`shell-tooltip` は 154 行付近に 4 行を足す計画、こちらは 730 行）。文の衝突は起きにくい。`actor.rs` は今 964 行で、`shell-tooltip` の計画は「988 → 992 行。これより増やさない」なので、M1 は行数を増やさない形にする必要がある。

P4〜P8 まで防ぐには、台本に「中身を含みうる」という印を付けて運ぶ必要があり、変更が kanade の外へ広がる。防がない場合は、要件 6.3 の「この機能の記録」と、利用者向けの説明（8.4）で範囲を明記する必要がある。

## 3. `KanadeMsg::RaiseEvent` の動き

### 3.1 送る先と、捨てられる場合

- 入口は `actor.rs:188-203`、処理は `schedule/change.rs:88-104`。**1 回の送信は 1 体のゴーストに届く。** 全員へ送るには、送る側が席ごとにくり返す。
- 許された名前の一覧 `ALLOWED_EVENT_IDS`（`schedule/events_allowed.rs`）に無い名前は、警告を書いて捨てる。`OnOSNotification` の追加が要る。同じファイルの説明（6-7 行）は「すべて正典の ID」としているので、areka 独自の名前を含むように直す必要がある。
- 起動の途中・終了の途中・切り替えの途中のゴーストでは、警告を書いて捨てる（`change.rs:108-118`）。後から送り直さない。要件 5.9 と合う。

### 3.2 話している間に届いた場合

- 話している間でも SHIORI へ GET を送る。
- **台本が返ると、再生中のトークを新しい台本に置き換える**（`schedule/steady.rs:826-838`、判定は `events.rs:143-152`、固定しているテストは `raise_event_tests.rs:99-119`）。選択肢を待っている間も同じである。
- 返事が無い（204）ときは、今のトークを続ける。

### 3.3 短い時間に続けて届いた場合

- kanade は受け取った順に 1 件ずつ処理し、SHIORI の返事を待って次へ進む。受け箱に上限は無い。
- N 件送ると GET が N 回走る。すべてに台本が返ると、最後の台本だけが終わりまで再生される。
- 件数が多く SHIORI が遅いと、その間はほかのイベントも待つ。要件には 1 回に送る件数の上限が無い。

| 案 | 前例 | 結果 |
| --- | --- | --- |
| B1 今の決まりのまま全部送る（仮定 3） | 普通のイベント | 全件が SHIORI へ届く。台詞は途中で切れる。選択肢も消える |
| B2 話している間は返事の台本を捨てる | `OnShellScaling`・`OnBalloonScaling`（`steady.rs:840-843`） | 今の会話を守る。通知の台詞は出ないことがある |
| B3 返事の台本を順番に待たせる | `OnRaiseOtherFailure`・`OnNotifyOtherFailure`（`steady.rs:845-848`、`schedule/wait_queue.rs`） | 台詞が全部出る。届いてから話すまで遅れ、件数が多いと話し続ける |
| B4 前の返事を受けてから次を送る | キー入力（`key_press/run.rs`、`reply` を使う） | 受け箱に溜まらない。送る側に中身が残る時間が延びる |

B2 と B3 は `events.rs` と `steady.rs` の判定に名前を足す形で作れる。`shell-tooltip` の設計は `events.rs` に何も足さないとし（`design.md:59`）、`steady.rs` は触るファイルに挙げていない。

### 3.4 全員へ送る形の手本

- `crates/areka-session/src/other_ghost_notice.rs`: `recipients`（15-32）は、止まりかけ・切り替え中・起動の途中の席を除き、起きた順に返す。`send_get`（77-117）は、隠れていて台本が順番待ちの席を `withhold_event` で除き、Reference を記録しない。要件 5.8 と 5.9 にほぼ一致する。どちらも `pub(crate)` なので、`areka` crate から使うには公開の範囲を広げる必要がある。
- `crates/areka/src/key_press/mod.rs:104-175`: `areka` crate の中で同じ処理を書いた例。
- 差が 1 つある。要件 5.9 は、送らなかったことを記録するよう求める。`recipients` は除いた席を黙って落とす。

## 4. 右クリックメニューの項目

### 4.1 ほかの spec との重なり

**重ならない。** 同じウェーブで `crates/areka/src/menu/` に触るのは `shell-tooltip` の `tray_open_tests.rs` だけである。絵の描画に使う `MenuIcon::Glyph` は `areka-reactor` に在るので、`areka-reactor` も変えずに済む。

### 4.2 触るファイル

| ファイル | 変更 |
| --- | --- |
| `crates/areka/src/menu/mod.rs` | `Frame`（81-114）と `ALL: [Frame; 16]`（118）に 1 つ足す。モジュールの宣言 |
| `menu/captions.rs`・`menu/layout.rs`（34-52）・`menu/icons.rs` | 文字・置く場所・絵を 1 行ずつ足す |
| 新しい `menu/*_frame.rs` | 手本は `close_all_frame.rs`・`settings_frame.rs` |
| `crates/areka/src/main.rs`（455-471） | 登録 |
| `layout_tests.rs:184`・`captions_tests.rs`・`mod_registry_tests.rs`・`mod_wiring_tests.rs`・`icons_tests.rs` | 項目の数と網羅の確かめ |
| `book/src/usage-menu.md` | 利用者向けの説明 |

項目の中身は、メニューを開くたびに作られる。`MenuItem` に `label`・`enabled`・`checked` があるので、許可の状態を文字やチェックで示せる。問い合わせの間は `enabled` を偽にすれば、要件 1.11 を画面でも示せる。

### 4.3 Windows の設定を開く

- 開く先は `ms-settings:privacy-notifications`（Microsoft Learn「Launch Windows Settings」の表の「Notifications」）。
- 説明書のリンクを開く道は使えない。`ms-settings:` を通さないことをテストが固定している（`crates/areka-session/src/readme/destination_tests.rs:455`）。
- 手本は `crates/areka/src/menu/runtime_guide.rs`。専用のスレッドで COM を初期化し、固定の宛先を `shell_execute` で開き、失敗を記録する。

## 5. Windows の側

### 5.1 一次資料で確かめたこと

| 事柄 | 出典 |
| --- | --- |
| 能力 `userNotificationListener` をマニフェストに書く。`RequestAccessAsync` は UI スレッドから呼ぶ。拒まれた後は窓を出さずに「拒んだ」が返る。取り消された後の一覧は空になる | Microsoft Learn「Notification listener」 |
| `UserNotificationListener` は MTA・Agile のクラス | 同 API の頁 |
| package identity が要る機能の表に、通知の読み取りは**載っていない** | 「Features that require package identity」 |
| デスクトップアプリで使えない WinRT の一覧に、`UserNotificationListener` は**載っていない**（頁の全文を検索して 0 件） | 「WinRT APIs not supported in desktop apps」 |
| `NotificationChanged` の頁に、対応するアプリの形の制限は書かれていない | 同 API の頁 |
| `AppInfo.Current` は、package identity の無いアプリでは `0x80073D54` で失敗する | `AppInfo.Current` の頁 |
| MSIX のアプリの AUMID は `<PackageFamilyName>!<Id>` の形 | 「An overview of Package Identity in Windows apps」 |

表に載っていないことは、使える証拠にはならない。「Notification listener」の頁は能力の宣言を前提にしていて、宣言する場所を持たない zip 版には触れていない。

### 5.2 zip 版で許可を得られるか

**一次資料からは判断できない。** 第三者の報告は 2 件あった。どちらも C# で、Stack Overflow の質問の写しを読んだ。

| 報告 | 形 | 結果 | 直し方 |
| --- | --- | --- | --- |
| [so66083903](https://windows-hexerror.linestarve.com/q/so66083903-c-net-usernotificationlistener-element-not-found) | Windows Forms、パッケージ化の記載なし | 許可は「許した」。`NotificationChanged` の登録が `0x80070490` で失敗 | MSIX にして入れたら動いた |
| [so66657872](https://windows-hexerror.linestarve.com/q/so66657872-access-to-windows-notification-from-wpf) | WPF、パッケージ化の記載なし | 許可は「許した」。同じ `0x80070490`。失敗した行は書かれていない | パッケージ化で直った |

- brief の「知らせの受け取りは package identity が要る」という見込みと合う。
- 同意の窓が出たのか、窓なしで「許した」が返ったのかは書かれていない。**窓なしで返る場合、要件 1 の「利用者が自分で決める」が Windows の窓では満たされない。** その場合は areka が自分で確かめる手順の要否が議題になる。
- 一覧の読み取り（`GetNotificationsAsync`）の結果は、どちらにも書かれていない。
- 設定の画面に zip 版の areka の名前が出て、個別に取り消せるかも分からない。

### 5.3 自分の通知の見分け

- 今の areka は通知を出さない。AUMID を設定する処理も、`crates`・`dist`・`tools` に無い（束縛の生成物は検索から除いた）。
- **MSIX 版**: 通知の `AppInfo` の AUMID かパッケージの名前を、自分の物と比べる形が考えられる。実機では確かめていない。
- **zip 版**: `tasktray-balloon` が通知を出す手段と、そのとき使う AUMID で決まる。今は決められない。この spec には比べる口だけを置き、値は `tasktray-balloon` が渡すという分け方がある。
- 表示名で比べると、同じ名前の別のアプリも除いてしまう。

### 5.4 まだ確かめていないこと

| 番号 | 事柄 | 外れたときの影響 |
| --- | --- | --- |
| U1 | zip 版で同意の窓が出るか。設定の画面で取り消せるか | 要件 1・2 の zip 版の扱い（10.4） |
| U2 | zip 版で一覧が読めるか | 要件 3.2 |
| U3 | Rust の MSIX 版（`runFullTrust`）で知らせが実際に届くか | 要件 3.1（10.3） |
| U4 | MTA で動く areka の UI スレッドから `RequestAccessAsync` を呼べるか。持ち主の窓の指定が要るか | 要件 1.4 |
| U5 | 通常のデスクトップアプリが出した通知で `AppInfo` と表示名が取れるか | 要件 5.2 の Reference0 が空になる |
| U6 | 5 秒ごとの読み取りの CPU の負荷 | 要件 3.10 |
| U7 | 通知の番号が再利用されるか。同じ番号で中身が差し替わる通知があるか | 要件 4.1 の「1 回だけ」 |
| U8 | 返る一覧の並び。届いた順は `CreationTime` で並べる必要があるか | 要件 4.6 |

U1〜U4 は同じ小さな試しのプログラムで一度に確かめられる。zip 版の形では、MSIX の外で起動すればよい。同意の窓は利用者の画面に出るので、開発者の了解を得てから行う。

## 6. 裏の仕事・起こし方・後始末・テストの手本

| 用途 | 在る物 | この spec での使い方 |
| --- | --- | --- |
| 裏のスレッド | `crates/areka-session/src/install/fetch_url.rs:213-258`（名前付きスレッドと mpsc）、`update/worker.rs:98-130`（`spawn_actor`） | 許可の確かめ・一覧と中身の読み取り（3.11） |
| 一定の間隔 | 裏のスレッドの `recv_timeout`。UI 側には `TickWaker::wake_after` | 裏のスレッドで待てば、新しい通知が無い間は UI スレッドを起こさない（3.10） |
| UI スレッドを起こす | `waking_channel`・`WakingSender`（`crates/wintf/src/ecs/world/tick_waker.rs:21-94`） | 新しい通知と許可の変化があったときだけ送る |
| WinRT の知らせの登録 | `crates/wintf/src/com/display_info.rs:80-90`（トークンを持ち、解除に使う） | `NotificationChanged` |
| 終了 | `exit_wait::register_gate`（`crates/areka-session/src/exit_wait.rs:97-153`）。書き込み以外の仕事は待たない | `on_close` で登録を解き、受け取りを閉じる。答えは待たない（7.3・7.4） |
| MSIX 版の判定 | `areka_session::package::is_msix()`（`package.rs:19-21`） | 拾い方の選択 |
| OS の口の差し替え | trait と偽物（`taskbar_button.rs:52-70`）、作る関数の差し替え（`fetch_url` の `MakeFetch`） | 許可・一覧・知らせの口を 1 つの trait にまとめる |
| 記録の確かめ | log-capture-kit、`script_log_tests.rs` | 全段の記録に中身の目印が無いことを確かめる |

気を付ける点:

- areka の UI スレッドは MTA である（`crates/wintf/src/ecs/graphics/wuc_resource.rs:82-83`）。資料の「UI スレッドから呼ぶ」が STA を指すかは U4 で確かめる。
- WinRT の非同期の答えを待つコードは、crates の中に 1 つも無い。`windows-future` 0.101.0 に、待つ `join` と、終わったら呼ばれる `when` がある。裏のスレッドでは `join`、同意の問い合わせでは `when` が候補になる。`join` で待っている間は終了の合図を受けられないが、終了はスレッドを待たないので止まらない。
- `waking_channel` を新しいファイルで使うと、`tick_gate_config_producers_tests.rs` の一覧（今は 65 行）に 1 行要る。`shell-tooltip` も 1 行足すので、後から着地する側が数を直す。
- `NotificationChanged` で動いている間は、許可の取り消しの知らせが来ない。60 秒以内に気付くには（2.2）、MSIX 版でも裏のスレッドの定期の確かめが要る。
- SHIORI へ送る前の掃除（`actor.rs:824-850`）は改行を取り除く。改行をバイト値 1 に変える処理（5.5）は、その前に行う。
- `OnTranslate` の Reference3 は、元の Reference をバイト値 1 でつなぐ。本文の区切りと同じ文字なので、受けた側は境目を区別できない。

## 7. 要件と資産の対応

印: **在る** ＝そのまま使える。**無い** ＝新しく作る。**不明** ＝調べが要る。**制約** ＝今の作りが条件を付ける。

| 要件 | 資産 | 印 |
| --- | --- | --- |
| 1 許可と同意 | メニューの枠・設定を開く手本 | 項目と問い合わせは**無い**。U1・U4 が**不明** |
| 2 許可の変化 | 裏のスレッドの手本 | 状態の管理が**無い** |
| 3 拾い方 | `is_msix`・マニフェストの宣言 | 拾う層が**無い**。U2・U3・U6 が**不明** |
| 4 新しい通知だけ | なし | 見分けが**無い**。U7・U8 と zip 版の自分の通知が**不明** |
| 5 イベント | `RaiseEvent`・`recipients`・`send_get`・`withhold_event` | 許された名前の追加が**無い**。台詞の置き換えが**制約** |
| 6 中身を残さない | なし | 省く仕組みが**無い**。`actor.rs` の持ち主が**制約** |
| 7 起動と終了 | ゴーストを出さない起動は `main.rs:129-149` で先に抜ける。`exit_wait` | **在る**（登録だけ足す） |
| 8 説明 | `doc/compat-architecture.md`・`book/src/authors.md`・`usage-menu.md`・`trouble.md:223-265` | 文が**無い**。`trouble.md:263` の「人に渡す前に」が 8.4 の置き場の候補。台詞の全文と選んだ選択肢の文字が記録に入ることは、もう書かれている |
| 9 申し送り | `msix-store-release` はこの spec の後に着地する | **在る** |
| 10 確かめ | 差し替えの手本・`tools/package.ps1 -Msix`・`tools/msix-local.ps1` | 偽物と実機の試しが**無い** |

要件の文に関わる食い違い:

- **6.4・6.5**: P2 の `OnTranslate` を含める必要がある。
- **6.7**「送り終えた後まで持ち続けない」: kanade は、`OnTranslate` の返事が来るまで元の Reference を、再生が終わるまで台本を持つ。「通知を拾う部分は」と範囲を絞らないと満たせない。
- **3.3**: 登録に失敗した場合だけを書いている。登録は成功して知らせが届かない場合は、10.3 の実機の確かめでしか見つからない。

依存の追加:

- `crates/areka/Cargo.toml` に `windows-future` と `windows-collections` が要る。`CreationTime` を読むなら `windows-time` も要る。3 つとも `Cargo.lock` に 0.101.0 が在る。
- 束縛は `crates/tool-bindings/src/areka.txt` に型を足して作り直す。
- このウェーブで `Cargo.lock` を変えるのはこの spec だけである。

## 8. 実装の進め方の案

### 案 A: 今あるモジュールを広げる

`areka-session` の `other_ghost_notice` の隣に置き、間隔は UI スレッドの `wake_after` で数える。

- 良い点: 受け手の選び方をそのまま使える。
- 弱い点: 5 秒ごとに UI スレッドが起き、COM の呼び出しも UI スレッドに乗る。要件 3.10 と 3.11 に合いにくい。

### 案 B: すべて新しいモジュールに置く

`crates/areka/src/os_notification/` に、OS の口・許可と拾い方の状態・新しい通知の見分け・裏のスレッド・送信を置く。kanade は許された名前だけを足す。

- 良い点: ほかの spec と重ならない。大半を Windows なしでテストできる。
- 弱い点: 記録を省く要件 6.4 と 6.5 を満たせない。受け手の選び方が 2 か所になる。

### 案 C: 新しいモジュールと、必要な所だけの変更（検討の軸に推す案）

案 B のモジュールに、次の変更を加える。

1. `events_allowed.rs` に名前を足し、説明を直す。
2. `script_log.rs` で台詞の全文を省く。
3. `actor.rs:730` の 1 行を、値を省く関数に変える（M1）。
4. `recipients` と `send_get` の公開の範囲を広げて使う。
5. メニューの項目を足す。

推す理由: 要件 6 は kanade の中でしか満たせず、残りは kanade に関係が無い。拾う側と隠す側を分けると、それぞれを単独で確かめられる。弱い点は、`actor.rs` の約束の見直しが要ることである。

### 規模と危うさ

- **規模: L**。通知を読む層・状態の管理・メニュー・記録・文書・2 つの版の実機の確かめがあり、brief の見込みは 12〜18 タスクである。
- **危うさ: 高**。zip 版の許可（U1・U2）と MSIX 版の知らせ（U3）に公式の記載が無く、結果しだいで要件が変わる。コードの側の作りは手本があり、危うさは低い。

## 9. 設計の段への申し送り

- 設計の前か、遅くとも実装の最初に、U1〜U4 を試しのプログラムで確かめる。U1・U2 が外れると、要件 3.2 と zip 版の説明が変わる。
- 新しい通知の見分け・許可の状態・Reference の組み立ては、OS を呼ばない関数にする。
- 通知の中身を持つ型には、中身を出す `Debug` を付けない。記録と panic の文に誤って入るのを型で防げる（6.3・6.6）。
- 記録のテストは、`trace` まで開いて、中身に入れた目印の文字列がどの行にも無いことを見る。`OnTranslate` に答えるゴーストの場合も含める。

## 10. 要件の討議へ渡す論点

1. **記録を省く範囲**: `OnTranslate` の行（P2）を要件 6.4 に含めるか。P4〜P8 は防ぐか、説明に書くか。
2. **`actor.rs` に触るか**: 1 行だけ触る（M1）か、`trace` に出ることを認めて説明に書く（M2）か。触るなら brief の約束を直し、`shell-tooltip` の担当へ知らせる。
3. **続けて届いたとき・話している間**: B1〜B4 のどれにするか。1 回に送る件数の上限を置くか。
4. **同意の入口**: メニューの項目だけにするか、初めての起動でも尋ねるか。項目の文字・置く場所・許可の状態の見せ方。
5. **zip 版の扱い**: U1・U2 が外れたときに、zip 版でこの機能を出さないことにするか。窓なしで「許した」が返る場合に、areka が自分で尋ねるか。
6. **実機の試しの時期**: U1〜U4 を設計の前に確かめるか、要件 10.2 のとおり実装の最初にするか。
7. **知らせが来ない場合の備え**: MSIX 版でも、60 秒ごとの許可の確かめのついでに一覧を読んで取りこぼしを拾うか。拾うなら、要件 3.1 と 10.3 の文を直す。
8. **自分の通知**: MSIX 版だけこの spec で除き、zip 版は `tasktray-balloon` へ申し送るか。
9. **送る相手**: 全員か 1 体か。全員なら、除いた席の記録（5.9）を `recipients` に足すか。
10. **要件 6.7 の範囲**: 「通知を拾う部分は」と絞るか。
11. **さくらスクリプトの記号**: そのまま送るか、打ち消して送るか。そのまま送ると、P7 の記録にも中身の断片が出うる。
12. **本文の区切り**: バイト値 1 は `OnTranslate` の Reference3 の区切りと重なる。このまま認めるか。
13. **Reference3**: 届いた時刻や、アプリの識別子を足すか。表示名が取れない場合（U5）の助けになる。
14. **許された名前の一覧の説明**: areka 独自の名前を認めるように直してよいか。

## 11. 論点の振り分け（要件の討議の前の整理）

開発者に諮る論点は 1〜6・8・9・11・13 である。次の論点は設計の段で決める。

- 7（知らせが来ない場合の備え）: U3 の実機の結果を見て決める。届くなら備えは要らず、届かないなら要件 10.3 で読み取りに変える。
- 10: 要件 6.7 を「通知を拾う部分では」と絞った（修正済み）。
- 12（本文の区切り）: `OnTranslate` の Reference3 の区切りは正典の形なので、重なりを認める。説明に書くかは設計で決める。
- 14（許された名前の一覧の説明）: 直す。areka 独自の名前を分けて書く形は設計で決める。
- 記録を省く場所（2.4 の案）・受け手の選び方の共有（3.4）・拾い方の置き場（8 章）・通知の番号の再利用と並び（U7・U8）・メニューの項目の文字と位置と絵。

論点 11 の追加の証拠（2026-12-28・ukadoc）: 外から取り込んだ文を渡す `OnExecuteICalComplete` は、`\` と `%` を打ち消し、改行とタブを半角空白に変えてから渡す。利用者が自分で登録した予定を渡す `OnScheduleTodayNotify` は打ち消さない。通知の文は第三者が書くので、前者に当たる。

## 12. 実機の試しの結果（2026-12-28・Windows 11 Pro 10.0.26300）

使い捨ての Rust のプログラムで確かめた。束縛は `windows-bindgen` 0.103.1、非同期の待ちは `windows-future` 0.101.0 の `join`。出力は件数・番号・文字数だけで、中身は出していない。ソースは `target/notify-probe/`（コミットしない）。

### 12.1 zip 版の形（package identity 無し）

| 確かめたこと | 結果 |
| --- | --- |
| 同意を求める前の `GetAccessStatus` | `Allowed`（1） |
| `RequestAccessAsync` | 窓は出ず、約 10 ミリ秒で `Allowed`。MTA と STA で同じ |
| `NotificationChanged` の登録 | `0x80070490` で失敗。MTA と STA で同じ |
| `GetNotificationsAsync` | 読めた（23 件）。1 回 約 0.13〜0.23 秒 |
| 新しい通知 | 試しに出した 1 件が、次の読み取りで一覧に増えた |
| 中身 | 24 件すべてで、アプリの表示名・AUMID・文の要素が取れた。1 件あたり約 20〜30 ミリ秒 |
| 並び | 24 件は番号も `CreationTime` も古い順だった |
| 許可の記録（`ConsentStore\userNotificationListener`） | HKCU・HKLM とも `Allow`。試しのプログラムの名前の項目は出来なかった |

分かること:

- **U1**: 問い合わせは出ない。この PC では Windows 全体の許可が「許した」なので、そのまま読める。zip 版の areka だけを Windows の設定で止められるかは確かめていないが、アプリごとの項目は出来ていなかった。
- **U2**: 読める。**U5**: この PC の 24 件では取れた。**U8**: 24 件では古い順だが、決まりとしての記載は無い。
- 中身の読み取りが重いので、番号だけを先に比べ、新しい物の中身だけを読む形がよい。

確かめていないこと: Windows 全体の許可を切ったときの zip 版の動き・CPU の負荷（U6）・番号の再利用（U7）。

### 12.2 MSIX 版の形（`areka.LocalDev`・自己署名・`runFullTrust` と `userNotificationListener` を宣言）

| 確かめたこと | 結果 |
| --- | --- |
| 同意を求める前の `GetAccessStatus` | `Allowed`（1）。初めて入れたパッケージの、初めての起動 |
| `RequestAccessAsync` | 窓は出ず、約 30 ミリ秒で `Allowed`（MTA） |
| `NotificationChanged` の登録 | 成功 |
| 知らせ | 試しの通知 1 件で、`Added` が 1 回届いた。番号は一覧の物と同じ |
| 一覧と中身 | 読めた（25 件すべて） |
| 許可の記録（`ConsentStore\userNotificationListener`） | このパッケージの項目は出来なかった。HKCU 全体の値は `Allow` のまま |

分かること:

- **U3**: 届く。**U4**: MTA から呼べる。ただし問い合わせの窓が出る場合の動きは、窓が出なかったので分からない。
- Microsoft の資料は「利用者の明示の許可が要る」と書くが、この PC ではどちらの版も問い合わせが出なかった。Windows の許可だけでは、MSIX 版でも利用者が自分で決めたことにならない。
- ほかの PC で同じとは限らない。許可が「まだ答えていない」で始まる場合に備え、問い合わせを出す道は残す。

確かめていないこと: 通知が消えたときの知らせ・知らせを受けている間に許可を切ったときの動き・ストアから入れた物での動き。

## 13. 設計の段の調べと決め（2026-12-28）

調べの種類は、今あるシステムへ足す形の軽い調べ（light）。コードと Microsoft Learn を読んだだけで、ビルド・テスト・areka の起動はしていない。使ったスキル: `kiro-spec-design`・`japanese-writing`・`ponytail`。

### 13.1 新しく分かったこと

- **記憶の書きの失敗**: `Kvs` の書き方は、失敗すると `write_failure::fatal` で areka を終わらせる。要件 1.4 と合わないので、`seat_roster.rs`・`ghost_swap/memory.rs` と同じく `save_scope` を直に呼び、`fatal` は呼ばない。`--option readonly` では `save_scope` が `Withheld` を返す。
- **同意の求め**: Microsoft Learn（Notification listener・`UserNotificationListener` の Remarks）は、`RequestAccessAsync` を UI スレッドから呼ぶよう求めている。UI スレッドで呼び、`windows-future` の `when` で答えを受ければ待たない。
- **知らせの使い方**: 同じ頁は、変化の知らせを受けたら一覧を読み直して差を取る形を示している。知らせを一覧の読み直しのきっかけにすると、2 つの拾い方が同じ道を通る。
- **許可の取り消し**: 取り消された後の一覧は空で返る。一覧の前だけ許可を確かめると、空の一覧で覚えた番号が消え、許し直した後に古い通知を送るおそれがある。一覧の後にもう一度確かめる。
- **`OnTranslate`**: Reference2 に元のイベントの名前が入るので、台本に印を付けて運ばなくても見分けられる。
- **クレート**: `windows-future`・`windows-collections`・`windows-time` は 0.101.0 が `Cargo.lock` に在る。
- **メニューの絵**: 原本の中にベルは無い。`check.svg` に手描きの前例がある。
- **`doc/settings-map.md`**: 次の番号は P31。項目を足すと 2 節・3 節・5.6 節・7.4 節・7.6 節の数も変わる。

### 13.2 設計のまとめ直し

- **共通にした所**: 知らせの受け取りと読み取りは、きっかけだけが違う。許可の確かめ・番号の比べ・中身の読み取り・送りを 1 つの道にした。
- **在る物を使う所**: `save_scope`・`waking_channel`・`exit_wait::register_gate`・`recipients`・`send_get`・`WindowsShell`。
- **作らない物**: 設定画面の項目・間隔を変える設定・拾い方ごとの型・イベントごとに記録を選ぶ設定・送り元の絞り込み。trait は、決定論のテストに要る `Port` の 1 つだけにした。

### 13.3 選ばなかった案

| 案 | 選ばなかった理由 |
| --- | --- |
| 知らせの引数の番号を使って 1 件だけ読む | 読み取りの道と分かれ、切り替えのときの重なりを別に防ぐことになる |
| UI スレッドで一覧を読む | 1 回 0.13〜0.23 秒かかり、描画が止まる（要件 3.11） |
| 許可の確かめを 60 秒ごとにする | 直前の読み取りの分だけ 60 秒を超えうる |
| 記録の出口で中身を消す | 出口ごとに要り、行の書き方が変わると黙って漏れる（2.4 の M3） |
| 選択を MCP の `set_property` で変えられるようにする | 利用者が自分で決めたことにならない |
