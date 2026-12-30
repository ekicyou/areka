# 設計レビュー: now-playing-events

- レビューした日: 2026-12-30。対象は `design.md`（598 行・コミット `cf9904d` の作業ツリー）と、同じツリーのソース。
- ソースと Microsoft Learn を読んだだけで、ビルドもテストもしていない。環境は Linux で、Windows の動きは測っていない。

## 要約

OS の口・判断・配りを分ける形は、着地済みの `os_notification` と同じで、今の構造に合う。`OnMusicPlay` への送り直しを kanade の 1 通の処理の中で終える決めも、ソースを追って成り立つことを確かめた。タスクを作る前に直したい点は 1 つある。空の返事が、話している途中の台詞を止めることである。数行で直り、設計の骨組みは変わらない。

**判定: GO**（指摘 1 の扱いを設計の討議で決めることが条件）

## 重大な指摘

### 🔴 1. `OnMusicPlay` と `OnVideoPlayEx` への空の返事が、話している途中の台詞を止める

- **問題**: 設計は、この 2 つへの空文字の返事を「マウスのイベントと同じく再生として扱う」と決めている。`steady.rs` の `on_reply` は、話している最中の `Value` を、空でも新しいトークに置き換える。SHIORI が 200 と空の `Value` を返すと、`shiori/real.rs` の `outcome_of_get` は `NoContent` にせず `Value("")` を渡す。
- **影響**: 知らないイベントに空文字を返すゴーストでは、`OnMusicPlayEx`（空）→ `OnMusicPlay`（空）と進み、曲が替わるたびに今の台詞が途中で終わる。代わりの台詞は無い。要件 4.2 は空の台本を「台本が返らなかった」に入れているので、要件 4.5 の「台本が返った」に当てはめる今の決めは、要件の中の言葉の使い方とも合わない。同じ設計の `OnMusicPlayEx` の扱いとも食い違う。
- **提案**: `route` に、`Value` が空で `origin` が `"OnMusicPlay"` か `"OnVideoPlayEx"` のときは何もしない腕を 1 つ足す。すぐ下に同じ形の腕が 2 つ在る（`script_raise::on_empty_reply`・`other_ghost::on_empty_reply`）。`music_play_tests.rs` に「話している最中の空の返事で、今のトークが変わらない」を足す。採らないなら、`OnOSNotification` などほかの `RaiseEvent` と同じ動きであることと、台詞が途切れることを `authors.md` に書く。
- **対応する要件**: 4.2, 4.4, 4.5
- **根拠**: `design.md` の「送り直し」（「空文字の台本は、マウスのイベントと同じく再生として扱われる」）。コードは `schedule/mod.rs` の `route`、`schedule/steady.rs` の `on_reply`。

## 良い点

- **控えが漏れない送り直し**: 新しい待ちの状態を UI スレッドに作らず、kanade の同期の往復に載せた。割り込みと順番の問題がほとんど消える。
- **絵のファイルの持ち方**: 書いて閉じてから読み取り専用で開き直す。ゴーストが普通の開き方で読め、ほかの areka の掃除では消えない。プロセスの番号を調べる部品も要らない。

## 小さな直し

| # | 場所 | 直し方 |
| --- | --- | --- |
| 1 | `design.md`「Modified Files」 | `crates/areka-kanade/src/schedule/change.rs`（470）の行が無い。「送り直し」の節は `change::on_raise_event` から `on_raised` を呼ぶと書くので、「`events::raise` の前で `music_play::on_raised` を呼ぶ」を足す |
| 2 | 「絵のファイル」の表の「書き方」 | 書きかけで失敗したときと、開き直せなかったときに、そのファイルを消すと書く。今は `artwork` を省くとだけ書いてあり、どの控えにも無い絵が次の起動まで残る（6.2）。先例は `install/fetch_url.rs` の `write_body` |
| 3 | 同じ表の「書き方」 | 「ゴーストは読めるが」を「読み取りを共有して開くゴーストは読めるが」に直す。共有なし（`dwShareMode` が 0）で開く DLL は、areka が読み取りで開いているので失敗する。`authors.md` にも 1 文足し、M8 の測りに `fopen` と `FILE_SHARE_READ` だけの `CreateFile` を入れる |
| 4 | 同じ表の「錠」 | 裏のスレッドが錠を持ったまま倒れても `close` が続けられるよう、`exit_wait.rs` の `WorkGate::lock` と同じく、壊れた錠の中身を取り出して使うと書く |
| 5 | 「判断」の節の `turn(now)` | 下の署名 `turn(now, session_changed)` にそろえる |
| 6 | 「文書」の表の `doc/settings-map.md` | 直す節に 5.6 を足す。「P01〜P31 のうち…残りの 29 項目」が、P32 を足すと P01〜P32・30 項目になる |
| 7 | 「文書」の表 | `.kiro/steering/structure.md` に `now_playing/` と `app_switch.rs` の行を足すと書く。同じ形の `os_notification/` は 320 行目に載っている。`/kiro-complete` で足すなら、その旨を書く |

## ソースで確かめたこと

### 送り直しの控え（`State::music_play`）

| 問い | 結果 |
| --- | --- |
| `completes.awaiting` の応答と取り違えないか | 取り違えない。`post_settle::settle` は、一括に往復が在ると完了の GET を足さずに戻る。`awaiting` と `music_play` は同時に立たない |
| `sstp_notify` の応答と取り違えないか | 取り違えない。立てるのは別のメッセージの処理で、どちらもその処理の中で取り出される。腕の順はどちらが先でも結果が同じ |
| `OnTranslate` | 翻訳は、台本の在る応答を `route` が処理した後に始まる。控えはその前に取り出されている。翻訳の結果は `TranslateDone` で戻るので、この腕を通らない |
| アンカー・クリック・選択肢の応答待ち | どれも 1 通の処理の中で終わる。選択肢の入力待ち（`Waiting`）は処理をまたいで残るが、送り直しの腕はそれを見ず、帳簿も変えない |
| 相の変化 | 終了・切り替え・死活の知らせは別のメッセージなので、2 つの GET の間に入らない |
| 送信の失敗 | `execute_batch` は、往復の失敗も送出を断ったときも、必ず `Failed` の応答を返す。控えは取り出され、`on_shiori_reply` がゴーストを終える（4.9） |
| `OnMusicPlayEx` が 2 つ続けて届く | 1 つ目の往復が全部終わってから 2 つ目を読む。`actor.rs` の `drive_translating` は、応答が尽きるまで戻らない |
| 控えの消し忘れ | 見つからなかった。控えを置くのは GET を積むときだけで、その応答は同じ処理の次の `step` に必ず入る |

### 絵のファイルの共有

`CreateFile` の文書の表は、`GENERIC_READ`・`FILE_SHARE_READ` で開いたファイルを、もう 1 度 `GENERIC_READ`・`FILE_SHARE_READ` で開ける組として挙げる。areka の口は書き込みの権限を持たないので、書き込みを共有しない DLL も開ける。書いた口をそのまま持つ形なら開けない。開き直す決めは要る。

- `FILE_SHARE_DELETE` を許さないので、ほかの areka の掃除は共有違反で失敗する。
- 持ち主は、口を閉じてから消すので消せる。ゴーストが開いている間は消せず、次の起動まで残る。要件 6.2 はこれを許している。
- 書いた口を閉じてから開き直すまでの間は、ほかの areka の掃除で消えうる。このときは開き直しに失敗し、`artwork` を省く。誤ったパスは送られない。

どれも文書からの判断で、Windows では測っていない。

### UI スレッドと裏のスレッドの競り合い

| 場面 | 結果 |
| --- | --- |
| 絵を書いている間に「切」か終了 | `close` は錠を待ち、書き終わった絵を消す。以後の `replace` は書かない。UI スレッドは最大 8 MiB の書き込み 1 回分だけ待つ |
| 絵を書いた後、届け物を処理する前に「切」 | 受け取り口が無くなるので送られない。絵は `close` が消す |
| 「切」の直後に「入」 | 絵の置き場は新しく作られる。連番をプロセスの中で戻さないので、名前は重ならない |
| `FirstExit` から片付けまでの間 | 届け物は捨てられる。その間に書いた絵は、`main.rs` か `session_end.rs` が呼ぶ `begin_close` の片付けで消える |

### 設定

- `on_changed` で `Write::NowPlaying` のときに `choose` を呼び、仕事を `None` にすれば、今の末尾の処理が `acknowledge` を呼ぶ。`acknowledge` は `refresh` で窓を描き直すので、設計どおりに動く。
- `save_scope` は鍵を 1 つだけ書き、失敗を `Degraded` で返す。areka は終わらない。錠が空くのを上限つきで待つ点は「通知を受け取る」と同じである。
- `PersistKey` を並べる所は `persist/mod.rs`・`keytable.rs`・`alert.rs` と各テストで、設計の表に全部在る。
- `SettingId(8)`・`SettingsPageId(3)` は空いている。`network2` は `doc/settings-map.md` 6 節でこのページに割り当て済みである。

### 要件の対応と、設計の記述

- 要件の番号 65 個は、全部が追跡の表に在る。余分な番号も無い。中身に疑問が在るのは、指摘 1 の 4.2・4.5 だけである。
- 抜き取りで一致した記述: 変えるファイルの行数（`main.rs`・`model.rs`・`apply.rs`・`settings/mod.rs`・`events_allowed.rs`・`types.rs`・`schedule/mod.rs`・`events_tests.rs`）、`main.rs` の `os_notification::install`、記録の名前を見るテスト 5 か所、`temp_path_guard_test.rs` の件数 4 と 4、包みの検査 F4、`msix-app-identity` の M15、`Cargo.lock` の `windows-reference` 0.101.0、`settings-map.md` の数（24 + 67 = 91・「持つ」9・「持たない」57）。
- `windows-future` 0.101.0 の `join()` に上限が無いことと、`when` が待たないことは、クレートのソースで確かめた。
- `globalMediaControl` は `uap7:Capability` の値として文書に在る。

### 確かめていないこと

- M1〜M9 の全部。M8 が外れると、zip 版にこの働きを出せない。設計は M8 を最初のタスクに置き、外れたら止めて報告すると書いているので、判定は変えない。
- 束縛の `cargo check` の結果（`research.md` 12.2）は、やり直していない。

## 判定

**GO**。今の構造との食い違いは無く、要件は全部が部品に割り当てられ、いちばん大きな危険（M8）は作る前に測る順になっている。指摘 1 は kanade の腕 1 つとテスト 1 つで直る。

次の手順: `/kiro-design-discussion now-playing-events` で指摘 1 と小さな直しを決め、`design.md` に反映してから `/kiro-spec-tasks now-playing-events` に進む。
