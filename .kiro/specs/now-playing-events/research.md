# ギャップ分析: now-playing-events

- 調べた日: 2026-12-30。対象は main `51b6da6` と同じソース。行番号もこの時点の物。
- 要件は未承認（`spec.json` は `requirements-generated`）。この文書は案と材料を示すだけで、決定はしない。
- 環境は Linux。**Windows の動き・SSP の動き・再生アプリの動きは、どれも測っていない。** areka のビルドとテストも実行していない。実行したのは、束縛を作る試しだけ（4 章。リポジトリの外で回した）。

## 1. 要約

1. **大半は `OnOSNotification` の実装と同じ形で作れる。** 裏のスレッド・起きているゴースト全部への GET・選択の保存・記録の伏せ・終了の片付けが、`crates/areka/src/os_notification/` に在る。
2. **`OnMusicPlay` への送り直しは kanade の中で作れる。** 「`Ex` に返事が無ければ無印を送る」仕組みは、選択肢・アンカー・マウスの中クリックの 3 か所で動いている。中で作れば、返事の有無を UI スレッドへ返す必要が無い。
3. **したがって `os-state-events` を待つ技術上の理由は無い。** 待つと、`os-state-events`（19 タスク）の前に `system-property-values`（38 タスク）の実装も要る。しかも、設計にある `broadcast` は `pub(crate)` なので、このままでは `crates/areka` から呼べない。
4. **無い物は 5 つ。** 再生の情報を読む層、曲が変わったかの判定（1 秒の待ちを含む）、`OnMusicPlayEx` の段、設定の窓の「通信とプライバシー」のページ、マニフェストの能力。
5. **要件に直したい所が 12 ある（7 章）。** 影響が大きいのは、2 つのアプリの間を行き来するたびに同じ曲を送り直すこと（1.4 と 1.8）、起動の直後に題が遅れて届くと送ってしまうこと（1.6 と 1.9）、送信に失敗したときの扱い（4.2）である。

## 2. 着地済みの手本 `os_notification/`

### 2.1 そのまま使える物

> 今の形: 終わりの片付けは、`LayerNotice::ExitStarted` を受けて行う。`exit_wait::register_gate` へ登録するのは、終わりを待つ条件だけである。

| 物 | 場所 | 使い方 |
| --- | --- | --- |
| 起きているゴースト全部への GET | `crates/areka-session/src/other_ghost_notice.rs:120` の `send_get_to_all`（`pub`） | 変えずに呼べる。起きた順に送り、終了・切り替え・呼び出しの起動の途中を除く。順番待ちは `withhold_event` が除く。隠れているゴーストには送る。1 体に送れなくても次へ進む。Reference は記録しない（要件 4.1・4.6〜4.8） |
| 起動の途中・終了や切り替えの保留中を断る | `crates/areka-kanade/src/schedule/change.rs:88`・`:108` | 変えない |
| 返事の再生（今の台詞を置き換える） | `crates/areka-kanade/src/schedule/events.rs:143` の `value_replaces_active_talk` | 変えない。表に無い名前は置き換える（要件 4.5） |
| Reference を記録から省く | `crates/areka-kanade/src/private_event.rs:14` の `is_private` | 名前を 3 つ足す。`OnTranslate`（`:23` の `loggable`）と返事の台本（`script_log.rs:73`）にも効く |
| 終了の片付け | `os_notification/mod.rs:112`・`:134`（`exit_wait::register_gate` と `Quit`） | 同じ形で書く。裏のスレッドを待たない |
| 知らせで UI スレッドの処理を起こす | `waking_channel`（`mod.rs:72`） | 同じ形で書く |
| WinRT の非同期の答えを待つ | `windows_port.rs:66` の `operation.join()`（裏のスレッドの上） | `RequestAsync` と `TryGetMediaPropertiesAsync` に使える |
| WinRT の知らせの受け取りと取り消し | `windows_port.rs:104`（`EventRevoker` を持ち、落とすと外れる） | 3 つの知らせに使える |
| 値が無いとき（成功の番号と null）の見分け | `windows_port.rs:246` の `texts`（`error.code().is_ok()`） | 再生が 1 つも無いときの `GetCurrentSession` と、値の無い `PlaybackType` に使える |

### 2.2 共有に直すか、写すかを決める物

| 物 | 場所 | 事情 |
| --- | --- | --- |
| 改行・`\`・`%` の置き換え `clean` | `os_notification/event.rs:25`（非公開・7 行） | 要件 3.5 は「同じ決まり」。`pub(crate)` にして呼べば、2 つの決まりがずれない |
| 選択の読み書き `read_choice`・`save_choice` | `mod.rs:168`・`:185`（約 45 行） | 鍵と記録の名前が固定。鍵を引数にすれば共有できる |
| 命令のまとめ取り `next_batch` | `watcher.rs:354` | 命令の型が違う。写しても約 12 行 |
| `code`・`elements`・`noted` | `windows_port.rs:185`・`:199`・`:232` | 数行ずつ。`elements` はジャンルの一覧に使える |
| 裏のスレッドを起こす `install_with` | `mod.rs:63` | `Port` の型が違い、許可の問い合わせも要らない。共通の枠を作るより、同じ形で書くほうが短い見込み |

### 2.3 使えない物

- `Watcher`（`watcher.rs`）は、許可の確かめと一覧の読み直しの部品である。5 秒と 30 秒の間隔で確かめるので、要件 7.4（決まった間隔で調べない）に合わない。
- 今の `install` は、選択が「切」でも裏のスレッドを起こして許可を 1 回確かめる。本 spec は「切」の間は読まない（要件 5.3）。`RequestAsync` も呼ばずに待つか、「入」になってからスレッドを起こす。

### 2.4 記録の字句

`script_log.rs:25` の省略の文は「（通知への返事のため、台詞を省きました）」で、曲の返事には合わない。どちらにも合う 1 文に替えるか、分ける。`script_log_tests.rs` と `private_event_tests.rs:15` の一覧も直す。

`crates/dola` の `CueCommand::kind` など、台詞の文字を出さない処置は着地済みで、そのまま効く。ゴーストが選択肢や別の台詞に題を使ったときに記録へ残る点も、`OnOSNotification` と同じである（要件 6.4 に合う）。

## 3. `OnMusicPlay` への送り直し

### 3.1 kanade に在る「`Ex` の次に無印」

| 所 | 場所 | 形 |
| --- | --- | --- |
| 選択肢 | `schedule/steady.rs:408` の `on_cascade_reply` | 選択待ちの帳簿に次の段を持つ |
| アンカー | `schedule/anchor.rs` の `AnchorStage` | 応答待ちの段を `State` に 1 つ持つ |
| 中クリック | `schedule/mouse_events.rs:60` の `ClickChain`・`:153` の `on_click_reply` | 段の表と次の位置を持つ |

どれも、送る直前に段を `State` に置き、`steady.rs:771`〜 が応答で取り出す。返事が無ければ次の GET を積む。1 つの知らせの処理の中で 2 回の往復が続けて終わるので、間にほかのイベントは入らない。要件 4.7 の「`OnMusicPlayEx` の後で終了か切り替えに入ったとき」は、この形では起きない。

`KanadeMsg::RaiseEvent` には、この仕組みは無い。

### 3.2 `os-state-events` の `broadcast` で足りるか

設計（`.kiro/specs/os-state-events/design.md` の「配り」）の署名:

```rust
pub(crate) fn broadcast(world: &World, change: &[SeatEvent], receipts: Option<&mut Vec<SeatReceipt>>) -> usize;
pub(crate) type SeatReceipt = (GhostSeatId, ReplyReceiver<RaiseOutcome>);
```

- **返事の有無は運べる。** `receipts` を渡すと、席ごとに `Script`・`NoReply`・`Failed`・`NotSteady`・`NotAllowed` が分かる（`crates/areka-kanade/src/change.rs:130`）。
- **`crates/areka` からは呼べない。** `areka-session` の `pub(crate)` である。`pub` にする変更が要り、向こうの設計には書かれていない。
- **`change` に 2 つのイベントを並べる形は使えない。** 並べた全部を、返事を見ずに送る。`OnMusicPlayEx` を送り、受け取りを見てから、台本の無かった席だけに `OnMusicPlay` を送る処理を、本 spec が別に作ることになる。1 席だけに送る口は、設計には無い。
- **受け取りを待つ所が要る。** UI スレッドは待てないので、刻みごとに `try_recv` で見る。`reply_channel` は UI スレッドの処理を起こさない（`waking_channel` ではない）ので、起こす手当ても要る。その間に席が終了・切り替え・順番待ちに入ったかも見直す。
- **今も受け取りの口は在る。** `RaiseEvent` の `reply`（`msg.rs:314`）は着地済みで、`send_get` が `None` を渡しているだけである。

### 3.3 `os-state-events` を待つ必要

待つと、次の順になる。

1. `system-property-values`（38 タスク・未実装）。`os-state-events` の `tasks.md` は、これが `main` に無ければ始めないと書いている。
2. `os-state-events` の 1.1・1.2（実機での測り）と 2.2（`broadcast`）。
3. 本 spec。

`broadcast` が `send_get_to_all` と違うのは、⑴ 1 つの変化の列をまとめて送る、⑵ GET と NOTIFY を選べる、⑶ 受け取りを返せる、⑷ `is_booting` の席を送る側で除く、の 4 つ。本 spec が送るのは GET 1 つなので、⑴ と ⑵ は使わない。⑶ は 3.1 の形なら要らない。⑷ は kanade の `drop_reason` が断るので、届かない結果は同じである。

起動の挨拶が始まった後の短い間に送った分が、起動の終わりに届くことがある。`broadcast` でも、`OnOSNotification` でも、キー入力でも許している動きである。

`os-state-events` が後で着地したら、`send_get_to_all` の中身を `broadcast` へ寄せられる。呼び出しは 1 行なので、寄せる手間は小さい。

### 3.4 送り直しの案

| 案 | 中身 | 良い点 | 弱い点 |
| --- | --- | --- | --- |
| F1 kanade の段 | `OnMusicPlayEx` を送るときに Reference0・1 を `State` に置き、台本が無ければ `OnMusicPlay` の GET を積む | 手本が 3 つ在る。UI 側は `send_get_to_all` を 1 回呼ぶだけ。往復の間に何も割り込まない | kanade に新しいファイル 1 つと、`types.rs`・`steady.rs`・`schedule/mod.rs`・`change.rs` の数行 |
| F2 UI 側で受け取りを見る | `reply` を付けて送り、`NoReply` の席へ `OnMusicPlay` を送る | kanade の運行を変えない | 3.2 の手当て（待ち・起こし・見直し）が要る。2 つの GET の間に別の台詞が始まると、`OnMusicPlay` の返事が置き換える |
| F3 `broadcast` を待って F2 | 上と同じ物を `broadcast` の受け取りで作る | 配りの口が 1 つになる | F2 の弱い点に加え、3.3 の順番を待つ |

F1 の行数の見込み: `steady.rs` は 954 行、`schedule/mod.rs` は 831 行、`types.rs` は 486 行。足すのは 1 ファイル 10 行ほどで、1,000 行に収まる。`actor.rs`（968 行）は変えない。

### 3.5 F1 で決めること

- **空の台本**: 値が空文字の `Value` が kanade に届く。`RaiseOutcome` は空を「返事なし」に入れる（`actor_sstp.rs` の `first_reply_of`・`has_script`）。一方、中クリックとアンカーは空でも「台本あり」とみなして止める。**手本をそのまま写すと、空文字を返すゴーストに `OnMusicPlay` が届かない。** `has_script` で見る。空白だけの台本は、`has_script` では「台本あり」になる。
- **送信の失敗**: 7 章の 6。
- **エラー応答（500 など）**: kanade は「返事なし」に直してから渡すので、`OnMusicPlay` が続く。

## 4. Windows の再生の情報を読む層

### 4.1 束縛

リポジトリと同じ `windows-bindgen` 0.103.1 を Linux で回し、次の名前で束縛を作れた（906 行）。

- `GlobalSystemMediaTransportControlsSessionManager`: `RequestAsync`・`GetCurrentSession`・`CurrentSessionChanged`
- `GlobalSystemMediaTransportControlsSession`: `SourceAppUserModelId`・`TryGetMediaPropertiesAsync`・`GetTimelineProperties`・`GetPlaybackInfo`・`MediaPropertiesChanged`・`PlaybackInfoChanged`
- `…SessionMediaProperties`: 題・歌手・アルバム・アルバムの制作者・副題・ジャンル・種類
- `…TimelineProperties`・`…PlaybackInfo`・`…PlaybackStatus`・`MediaPlaybackType` と、知らせの引数 3 つ

分かったこと:

- 足す所は `crates/tool-bindings/src/areka.txt` の末尾。`main.rs` の一覧は変えない。`crates/areka/src/bindings.rs` は作り直しになる。
- **`windows-reference` の依存が増える。** 種類の値（`PlaybackType`）の束縛が使う。`Cargo.lock` には `windows-reactor` の下で 0.101.0 が既に在り、`THIRD-PARTY-NOTICES.md` にも載っている。根の `Cargo.toml` と `crates/areka/Cargo.toml` の行は足す。ロードマップの「依存を足す spec は 1 ウェーブに 1 本」に当たる。
- **絵を読まなければ `IRandomAccessStreamReference` は要らない。** `get_Thumbnail` を足した試しでだけ現れた。`artwork` を外す決めと合う。
- 作った束縛が Windows でコンパイルでき、動くかは確かめていない。

### 4.2 知らせとスレッド

- 今の再生が替わった知らせは管理の口（Manager）から、題と再生の状態の知らせは再生の口（Session）ごとに届く。今の再生が替わるたびに、後の 2 つを登録し直す。登録してから値を読む（逆だと、間の変化を失う）。
- `TimelinePropertiesChanged` は受け取らない。再生アプリは約 5 秒ごとの更新を勧められているので、受けると余分に起きる。長さは、送る直前に `GetTimelineProperties` で読む。
- 文書によると、3 つのクラスは Agile である。`os_notification` と同じ MTA の専用のスレッドで使える見込み。
- 知らせの受け口は `Changed` の印を送るだけにし、値は裏のスレッドで読む。
- `join()` に時間の上限は無い。再生アプリが答えないと、裏のスレッドは止まったままになる。描画と終了には響かないが、設定を切っても取り消しが遅れる。**要調査**: 止まる場面が在るか。在るなら `when` で受ける。
- `os_notification` とスレッドを分け合う案は、片方の `join()` がもう片方を止めるので避ける。スレッドは 1 本増える。

### 4.3 判定（純粋な部品）

入力は「今の再生の状態・アプリ・題・歌手・種類」と時刻、出力は「送る物」と「次に見直す時刻」。1 秒の待ちは `recv_timeout` で作れる。待つのは変化が届いた後だけなので、要件 7.4 に反しない。`Watcher::turn`（`watcher.rs:118`）は経過の時間を引数で受けるので、偽の時計のテストの手本になる。

### 4.4 areka 自身の音

`flele` は XAudio2 で鳴らす。`crates/` に `MediaPlayer` と `SystemMediaTransportControls` は無いので、areka の音は OS の再生の一覧に出ない見込み。要件 1.10 のためのコードは要らず、実機で確かめるだけになる。

## 5. 設定・マニフェスト・文書

### 5.1 設定の窓

- **「通信とプライバシー」のページは、まだ無い。** `settings/model.rs:53` の `PageKind` は「このゴースト」と「詳しい設定」の 2 つである。「通知を受け取る」（P31）も右クリックメニューにだけ在る。本 spec が、このページと「ほかのアプリとのやりとり」の見出しを初めて出す。
- 直す所: `model.rs` の ID・文字・`PageKind`・`page_id`・`page_kind`・`page_for_dialog_id`・`SettingsView`・`build_description`、`apply.rs` の `Write`・`plan`・`on_changed`、`mod.rs` の `describe`、`model_tests.rs`・`apply_tests.rs`。
- `doc/settings-map.md` の 6 節は、`\![open,configurationdialog,network2]` の行き先をこのページと決めている。「ページが見えるようになった段から、そのページを開く」ともある。ページを出すなら、`network2` も一緒に働かせることになる。要件には書かれていない。
- `apply_tests.rs` は 935 行で、新しいテストは別のファイルに置く。`model.rs`（277 行）・`apply.rs`（378 行）・`mod.rs`（562 行）は余裕がある。

### 5.2 保存の道は 2 つあり、動きが違う

| 道 | 使っている所 | 書けなかったとき | 読み取りだけの起動 |
| --- | --- | --- | --- |
| 窓の書きの列（`Kvs::put`） | 「記録を残す日数」（`log_keep.rs`）など | **areka が終わる**。`os_notification/mod.rs:184` の注記と `apply.rs` の `on_written` の注記による | 窓の項目が選べない |
| `save_scope` を直に呼ぶ | 「通知を受け取る」（`os_notification/mod.rs:185`） | 警告だけ。その起動の間は選んだとおり | 保存せず、その起動の間だけ効く |

要件 5.5 に合うのは下の道である。窓の項目で下の道を使う例は無いので、窓への受け取りの答え（`SettingsWritten`）をどう返すかを設計で決める。

### 5.3 記憶の鍵

`crates/areka-sylphya/src/persist/mod.rs` の `PersistKey` に 1 つ足す。網羅の確かめが付いてくる所は、`keytable.rs`（既定 `false`）・`keytable_tests.rs`（行の数 25 を含む）・`persist_tests.rs`・`areka-session/src/alert.rs:141`・`alert_memory_write_tests.rs:122`。

記憶の鍵は、どれも名前での書きを断る行に当たる（`keytable_tests.rs` の `FixedWriterOnly`）。要件 5.6 は、MCP に専用の口を作らなければ満たせる。

### 5.4 マニフェスト

- 書き方は `<uap7:Capability Name="globalMediaControl"/>`。名前空間は `http://schemas.microsoft.com/appx/manifest/uap/windows10/7`（[uap7:Capability](https://learn.microsoft.com/uwp/schemas/appxpackage/uapmanifestschema/element-uap7-capability)）。テンプレートには `uap7` の宣言が無いので、`xmlns:uap7` と `IgnorableNamespaces` にも足す。
- **能力は検査が固定している。** `tools/msix-common.ps1:251`（F4）と `tools/msix.selftest.ps1:318`・`:502`〜`:531`。テンプレートだけを直すと、包みの検査が落ちる。Windows の PC で確かめる。

### 5.5 文書

| 文書 | 直すこと |
| --- | --- |
| `book/src/privacy.md` | 日本語と英語の両方。「最後に直した日」・読む物・「PC に残る情報」の設定の値 |
| `doc/store/certification-notes.md` | 日本語と英語。英語の欄は 6,000 字までで、今は 4,563 字。手順に設定の窓を足すかも決める |
| `doc/store/listing.md`・`checklist.md` | 通知について書いた所（`listing.md:51`・`:80`・`:119`・`:323`）に並べて足すかを決める。要件に無い |
| `book/src/` の使い方・`authors.md`・`trouble.md` | 設定の場所・届く値と書き方・記録に残りうる物。`authors.md:401` が手本 |
| `doc/settings-map.md` | 1.3 のとおり 2・3・4・7.2・7.6 節と 7.3 の N56。SSP の行を移すだけなので、N56 は欠番にするか、番号の数え方を直す |
| `doc/compat-architecture.md` §8・網羅台帳 | 3 行と、`artwork` を送らないこと。台帳の `list_shiori_event_ex:OnMusicPlay:1`（`not-applicable`）は別の項目で、変えない |

## 6. ほかの spec との関わり

> 今の形: `crate-tangle-interface` は着地済みである。kanade の送り手は `areka-interface` の `seat_ghost::seat_kanade` で引く。

| spec | 状態 | 影響 |
| --- | --- | --- |
| `crate-tangle-interface` | 設計とタスクが在り、ロードマップでは実装が走っている（`main` には未着地） | `settings/mod.rs` の系の登録と、`areka-session` の席の表の持ち方を変える。`send_get` が呼ぶ `session.kanade()` の置き場も変わる。**同時に走らせると重なる。** 先に着地したら、その形で書く |
| `crate-tangle-tests-home` | 前の行の着地の後 | 本体の `session_tests/` などを移す。新しいテストは自分のモジュールの隣に置けば重ならない |
| `crate-tangle-src-folders` | v0.4.5 の公開の後 | 移すのは直下のファイルが 100 本以上のクレートだけ（`areka-session` は対象で、`areka` と `areka-kanade` は入っていない）。`other_ghost_notice` のかたまりは 2 本で、4 本に満たないので移らない見込み。道が変わったら読み替える |
| `crate-survey` | 着地済み | 層をまたぐ口も再公開も足さないので、上限に当たらない見込み。`cargo run -p crate-survey -- gate` で確かめる |
| 許す名前の表に行を足す spec | — | 同じウェーブに置かない（要件に記載済み）。`events_allowed.rs` は 200 行、`events_tests.rs` は 764 行 |

`areka-kanade` に OS の名前は持ち込まない。`crates/areka` が値を Reference にして渡せば、今の層のままでよい。

## 7. 要件の問題と、直し方の案

| 番号 | 要件 | 問題 | 直し方の案 |
| --- | --- | --- | --- |
| 1 | 1.4・1.8 | 音楽を流したまま動画を見て、止めるたびに、OS の選ぶ再生が動画と音楽の間を行き来しうる。1.4 のとおりなら、そのたびに同じ曲と同じ動画を送る | 1.4 を「**同じ再生アプリで**別の物を知らせた後に、前の物へ戻った」にする。「前に知らせた物」はアプリごとに覚える。単純に作るなら今のまま受け入れ、行き来で送ることを 1.8 に明記する |
| 2 | 1.6・1.9 | 起動の時点で再生中でも、題がまだ空か、値がそろう前だと、後から届いた題が「替わった」と扱われて送られる | 1.9 に「その時点で値がそろっていなければ、1.6 の待ちの後に決まった最初の物を、知らせた物とみなす」を足す |
| 3 | 1.3・1.9・5.4 | 「切」にしたとき、前に知らせた物を忘れるかが無い。一時停止中に「切」→「入」とし、再開したときの答えが 2 通りになる | 「項目を『切』にしたら、前に知らせた物を忘れる」を 5.4 か用語に足す。1.9 は再生中の物だけなので、この例では再開で送る |
| 4 | 1.6 | 待っている 1 秒の間に、一時停止・停止・「切」・終了が起きたときが無い | 「待つ間に再生中でなくなったら送らない。再開したら待ち直す」を足す |
| 5 | 1.6・3.2 | 待つのは題と歌手だけ。長さは別の口から読むので、前の曲の長さが入りうる | M3 の測りで決める。仮には「待ちの後にもう 1 度読んだ値を使う」とする |
| 6 | 4.2 | 「台本が返らなかった」に、送信の失敗（SHIORI の停止・時間切れ）が入るかが無い。今の `RaiseEvent` は失敗でゴーストを終える（`schedule/mod.rs` の `on_shiori_reply`）。選択肢・アンカー・中クリックは「返事なし」として続ける | 「返事が無い（204・空の台本・エラー応答）」と書く。送信の失敗は、`OnOSNotification` と同じ今の決まりに任せる（段の記憶が在っても失敗の扱いを免除しない）と明記する |
| 7 | 5.5・5.4 | 窓の今の作りでは、保存に失敗すると areka が終わる。読み取りだけの起動のときも無い | 5.5 はそのまま残し、設計で 5.2 の下の道を選ぶ。「読み取りだけの起動では、窓の項目はほかの項目と同じく変えられない」を足す |
| 8 | 5.1 | ページがまだ無いことと、`network2` の行き先が書かれていない | 「ページが無ければ足し、`\![open,configurationdialog,network2]` でも開く」を足す。P31 を窓へ足すことは範囲の外と書く |
| 9 | 7.6 | 1 秒 10 ミリ秒は、CPU 1 コアの 1% に当たる。ゴーストの台詞や動く絵の揺れに埋もれるおそれがあり、測る条件も無い。決定論のテストでは確かめられない | 「曲の途中で、ゴーストが話していない 60 秒の平均で、『切』との差が 1 秒あたり 10 ミリ秒以下」とし、実機の確かめに置く。テストは「続いている間は知らせの受け取りのほかに起きない」を見る |
| 10 | 7.7 | 「知らせを取り消す」と「読み取りの途中でも遅らせない」は、裏のスレッドが `join()` で待っている間は両立しない | 「読み取りの途中なら、取り消しを待たずに終わる」を足す（プロセスが終われば登録も消える見込み） |
| 11 | 7.3・7.1 | 値の一部だけ読めないとき、1 つの再生の知らせの登録だけ失敗したときが無い。「次に替わった物から」だと、同じ物の次の知らせで読み直せない | 「題か歌手が読めなければ飛ばし、次の知らせで読み直す。拡張情報が読めなければ省く。1 つの再生の登録の失敗は、読めなかったのと同じに扱う」とする |
| 12 | 4 の隣接・未決 10 | 「向こうの配りの部分の実装が先に要る」は、3 章のとおり技術上の必要ではない | 議題 1 の答えに合わせて、待たない形なら「着地済みの `send_get_to_all` を使う。`os-state-events` は後から中身を寄せてよい」とする |

ほかの確かめ:

- **1.3 と 1.9 は、字面では矛盾しない。** 1.9 が「みなす」とした物を 1.3 が送らないので、起動の時点の曲は、別の曲へ替わるまで送られない。例外は上の 2 と 3。
- **1.7 と 2.4 の差**: 画像のときに「前に知らせた物」を変えるかが 2.4 に無い。1.7 と同じく変えないとするのが簡単である。
- **1.8 と用語**: OS の選んだ再生が一時停止中で、ほかのアプリが再生中のときは、用語のとおり「再生中の物」が無く、送らない。要件にそのまま読めるので、直しは要らない。
- **3.5 と検体**: `claudia` は `EscapeAllTags`、`emily4` は `TranslateSystemChar` を自分で通す（辞書で確認）。areka も打ち消すと、`\` や `%` を含む題で余分な `\` が出るおそれがある。`R_POST_and_KOMAINU` はそのまま台詞に入れる。未決 6 の判断の材料。
- **重ねて送る影響**: `claudia` は同じ題が続けば自分で黙る。`emily4` と `R_POST_and_KOMAINU` がどうなるかは、上の 1 の決めで変わる。

## 8. 要件と部品の対応

| 要件 | 使う物 | ギャップ |
| --- | --- | --- |
| 1 | `Watcher::turn` の形 | **無い**: 判定の部品。M3〜M5 は未確認 |
| 2 | — | **無い**: ブラウザの識別子の一覧。M1・M2 は未確認 |
| 3 | `clean`・`references` の形 | **無い**: 拡張情報の組み立て。M6・M7 は未確認 |
| 4 | `send_get_to_all`・`RaiseEvent`・段の手本 3 つ | **無い**: `OnMusicPlayEx` の段・許す名前 3 行 |
| 5 | `PersistKey`・`save_scope`・設定の窓 | **無い**: ページ・見出し・項目。制約: 保存の道が 2 つ |
| 6 | `private_event.rs`・`script_log.rs` | 小さい: 名前 3 つと省略の文。`OnMusicPlay` を送った記録は kanade の側に足す |
| 7 | 裏のスレッド・`WorkGate`・`EventRevoker` | 制約: `join()` に上限が無い。CPU は未確認 |
| 8 | テンプレート・包みの検査・プライバシーポリシー | 小さい: 5.4・5.5 の直し。M8 は未確認 |
| 9 | 偽の `Port`・`FakeOs` の手本・検体 | 測りは Windows の PC と SSP で行う |

## 9. 作り方の案

### 案 A: `os_notification/` を広げる

`Port`・`Watcher`・`Desk` に再生の情報を足し、1 本のスレッドで両方を扱う。

- 良い点: スレッドと窓口が増えない。
- 弱い点: 許可と一覧の判断に、別の状態の判断が混ざる。片方の `join()` がもう片方を止める。`watcher_tests.rs` は 859 行で余裕が少ない。

### 案 B: 新しいモジュールを作り、`os-state-events` を待つ

`crates/areka/src/now_playing/` を作り、配りと送り直しは `broadcast` の受け取り（F3）で行う。今の要件の仮定に当たる。

- 良い点: 配りの口が 1 つになる。kanade の運行を変えない。
- 弱い点: 2 つの spec の実装を待つ。`broadcast` を `pub` にする変更と、席を 1 つ選んで送る口が要る。UI スレッドに返事待ちの状態が増える。

### 案 C: 新しいモジュール＋着地済みの配り＋kanade の段

`crates/areka/src/now_playing/`（窓口・判定・値の組み立て・Windows の口）を作る。配りは `send_get_to_all`、送り直しは kanade の段（F1）で行い、`clean` と選択の読み書きだけを共有に直す。

- 良い点: 待つ spec が無い。UI の側は 1 回送るだけ。送り直しは同じ形のコードが 3 つ在る。
- 弱い点: kanade に 4 つ目の段が増える。`os-state-events` が着地した後、`send_get_to_all` と `broadcast` の 2 つが並ぶ（統合は向こうの spec か後の手入れ）。

### 規模と危険

| 案 | 規模 | 危険 | 理由 |
| --- | --- | --- | --- |
| A | M（3〜7 日） | 中 | 着地したばかりの通知の部品を壊しうる |
| B | M（3〜7 日）＋待ち | 中 | 待つ 2 つの spec の設計が変わると直しが要る |
| C | M（3〜7 日） | 中 | 部品は手本どおり。再生アプリごとの値の出方（M1〜M5）が読めない |

**設計の段への勧め**: 案 C。最後は開発者が決める。`brief.md` とロードマップは `os-state-events` を前提にしているので、変えるならロードマップの依存の欄も直す（この spec のフォルダの外なので、別に行う）。

## 10. 設計で決めること

1. `os-state-events` を待つか（案 B か案 C か）。
2. 送り直しを kanade の段で作るか、UI の側で作るか。送信の失敗を免除するか。
3. 「前に知らせた物」をアプリごとに覚えるか、1 つだけにするか。
4. 設定の値を、どの道で保存するか（5.2）。窓の答えの返し方。
5. 「切」の間、裏のスレッドを起こさないか、起こして待たせるか。
6. `clean`・選択の読み書きを、どこに置いて共有するか。
7. 省略の文を 1 つにそろえるか、分けるか。
8. ブラウザの識別子の一覧を、どこに持ち、どう足していくか（完全一致か、前方一致か）。
9. `join()` で待つか、`when` で受けるか。
10. 新しいページの並び（`settings-map.md` では「このゴースト」と「詳しい設定」の間）と、`network2` の扱い。

## 11. 要調査（Research Needed）

| 番号 | 調べること | いつ |
| --- | --- | --- |
| R1 | M1〜M9（SSP・Windows・再生アプリの測り） | 実装の最初。設計の前に M8 だけでも済めば、案の危険が下がる |
| R2 | zip 版で `RequestAsync` が通るか。通らないときの番号 | M8 と一緒 |
| R3 | 曲が替わるときの知らせの順と数。題・種類・長さが前の曲のまま残る時間 | M3 と一緒 |
| R4 | 2 つのアプリが再生しているとき、OS の選ぶ再生が替わる条件 | M1 と一緒 |
| R5 | `TryGetMediaPropertiesAsync` が答えないことがあるか | 設計か先進坑 |
| R6 | 知らせの受け取りだけの間の CPU 時間 | 実機の確かめ |
| R7 | 能力を足した版で、ストアが利用者へ出す表示が変わるか。前の版からの更新に同意が要るか | 申請の前 |
| R8 | 作った束縛が Windows でコンパイルできるか | 実装の最初 |

## 12. 設計の段の追記（2026-12-30・`abb2240`）

`design.md` を書くときに調べた事と決めた事。上の章と違うときは、この章と `design.md` に従う。9 章の案 C を選んだ。読んだスキルは `kiro-spec-design`（手順と確かめの門）と `japanese-writing`（文の書き方）。種類は既存の作りの拡張で、軽い調査に、絵のファイルと非同期の答えの調査を足した。

### 12.1 上の章から変わった事

| 所 | 前 | 今 |
| --- | --- | --- |
| 4.1・5.5 | `artwork` を送らないので `IRandomAccessStreamReference` は要らない | 絵を入れる決めになったので、流れを読む束縛も要る |
| 2.1 | `operation.join()` を使える | 上限が無いので使わない（12.3） |
| 11 章の R5 | 答えないことがあるかを調べる | 在っても困らない形にした（5 秒で打ち切る） |
| 11 章の R8 | 束縛がコンパイルできるか未確認 | 型の確かめは通った（12.2）。動きは未確認 |

### 12.2 束縛の試し

- `windows-bindgen` 0.103.1 で、`Windows.Media.Control` の名前に `Windows.Storage.Streams` の 4 つ（`IRandomAccessStreamReference::OpenReadAsync`・`IRandomAccessStreamWithContentType`・`IRandomAccessStream::get_Size`・`DataReader` の `CreateDataReader`・`LoadAsync`・`ReadBytes`）を足して作れた（1,191 行）。
- 上限つきの待ち・知らせの登録・題と種類と長さの読み・絵の読みを書いた試しのコードと合わせ、`cargo check --target x86_64-pc-windows-msvc` が通った。Linux で型だけを確かめた結果で、動かしてはいない。
- `Size` は `IRandomAccessStreamWithContentType` に生えないので、`IRandomAccessStream` へ `cast` する。`DataReaderLoadOperation` は `IAsyncOperation<u32>` へ `cast` すると同じ待ちの関数に渡せる。`PlaybackType` は、値が無いと成功の番号の `Err` になる見込み（生成したコードが null を `IReference` に直す所から）。
- 直に要るクレートは `windows-reference` だけが増える。

### 12.3 答えの待ち

`windows-future` 0.101.0 の `src/async.rs` を読んだ。`join()` は合図を上限なしで待つ。`when` は、済んでいればその場で、まだなら後で受け口を呼ぶ。受け口に「済んだ」だけを送らせると、値を別のスレッドへ渡さずに `recv_timeout` で待てる。

### 12.4 一時フォルダ

- 先例は `%TEMP%\areka\download\`（`install/fetch_url.rs`・名前は `<プロセスの番号>-<連番>-<名前>`・7 日の掃除）と `%TEMP%\areka\notify-icon-<番号>.ico`（`reactor/desk.rs`）。
- 一時フォルダの入口を使うファイルは、`crates/log-capture-kit/tests/temp_path_guard_test.rs` の表と件数が固定している（今は 4 件）。
- MSIX: 文書（[Understanding how packaged desktop apps run on Windows](https://learn.microsoft.com/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)・[Flexible virtualization](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization)）は、`AppData` に新しく作るファイルがそのアプリにだけ見えると書き、`Temp` を例外とは書いていない。一方、`msix-app-identity` の M15 が、`%TEMP%` に書いたファイルを外から同じパスで読めたと実機で測っている。測りに従い、M8 と一緒にもう 1 度確かめる。

### 12.5 比べて選ばなかった案

| 決めること | 選ばなかった案 | 理由 |
| --- | --- | --- |
| ほかの areka の絵を掃除で消さない方法 | 名前の番号のプロセスが生きているかを調べる | 束縛が増え、番号は使い回される。ファイルを開いたままにすれば、OS が断る |
| 同じ | 古さで消す（7 日） | 要件 6.2 の「次の起動で消す」に合わない |
| 絵を消す人 | 終了のときに裏のスレッドが消す | 終了は裏のスレッドを待たないので、消す前に終わりうる |
| 絵の種類 | アプリの申告（`ContentType`）で決める | 申告が正しい保証が無い。中身の初めのバイトなら束縛も要らない |
| 「切」の間のスレッド | 眠らせておく | 状態を戻す処理が要り、読まないことの確かめも増える |
| 窓からの保存 | 書きの列に積み、答えを `SettingsWritten` で返す | 列の書きの口は失敗すると areka を終わらせる |
| 送り直し | 中クリックの段（`ClickChain`）に載せる | 台本の有無と送信の失敗の扱いが違う |

### 12.6 まとめ・借りる物・削った物

- **まとめた物**: 入り切りの読み書き（`app_switch.rs`）と、置き換えの `clean`。どちらも使い手が 2 つ在る。
- **借りる物**: `send_get_to_all`・`exit_wait`・`waking_channel`・`save_scope`・`is_private`・`has_script`・`events::raise`。
- **削った物**: 判断と口の間の別の部品（`Watcher` 1 つにした）、窓口どうしの共通の枠、絵の申告の種類、UI の側の返事の受け取り。

### 12.7 残る危険

- ブラウザの識別子は、公式の一覧が無い。検索では、実行ファイルの名前を名乗る例の記述だけが見つかった。`design.md` の一覧は仮で、M2 で置き換える。
- 前の曲の長さや絵が残っていても、値からは見分けられない。M3 の測りに頼る。
- 答えを待たない呼び出し（`GetPlaybackInfo` など）が戻らないときは、裏のスレッドが止まったままになる。描画と終了には響かない。
- ブラウザが状態の知らせを何度も出すと、そのたびに値を読む。要件 7.6 の測りで決める。
