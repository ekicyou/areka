# ギャップ分析: balloon-break-position

対象は `requirements.md`（2026-12-23 の下書き・未承認）と、HEAD `bad59c7` のソース。行番号はこの時点の値である。Linux の環境でソースを読んだだけで、ビルドもテストも実行していない。SSP の動きも測っていない。

## 1. まとめ

- 台本の位置は、もう読みの段まで来ている。`parse` は `parse_noted` の結果から位置を捨てているだけなので、ふつうの台本でも位置を残せる。足りないのは、「止めた時点でどの命令まで達したか」の判定、字の途中の数え方、完了の知らせへの欄、Reference2 への写しの 4 つである。
- 判定は、`StrictTap` をふつうの台本へ広げなくてもできる。命令ごとに「何番目の項目が配られたら・何時に達するか」を組み立ての段で控え、止めたときに `CuePlayer` の残りの項目の数と突き合わせる。
- 字の途中は、文字の層と同じ式 `chunk_reveal_offsets` で数える。`\![*]` や `\q` の直後の字は 1 字分遅れて出るので、前の字の時刻も渡さないと 1 字ずれる。
- 手間が最も多いのは `TalkDone` で、組み立てが 44 ファイル・72 か所にある。ほとんどがテストで、機械的に直せる。
- 規模は M（3〜7 日・8〜11 タスク）、リスクは低〜中。推奨は案 C（位置の計算は新しいファイル、運ぶ道は今の型を広げる）。

## 2. 今のコード

### 2.1 位置の源（parsers）

| 事実 | 場所 |
|---|---|
| `parse` は `parse_noted` から命令だけを取り出す。位置を残しても読みの手間は増えない | `crates/areka-parsers/src/sakura/parse.rs:22-27` |
| `Read.span` は台本のバイトの範囲。順に並び、重ならない | `crates/areka-parsers/src/sakura/model.rs`（`Read`）・`parse.rs:29-40` |
| `\\`・`\%` は 1 つの `Text` に溶け込む。範囲は綴りの全部を覆うが、字ごとの対応は残らない | `lexer.rs:185-200`・`:154-157` |
| `\_u[…]`・`\_m[…]` は `Text` になり、前の `Text` へつながる。範囲は末尾まで伸びる | `decode.rs` の `decode_noted`（「本文が続くのは埋め込みの隣だけ」の `if let`） |
| サロゲートの組は、2 つのタグで 1 字になる | `decode.rs` の `decode_char_code` |
| 出せない番号は `CharCodeDropped` になり、前後の `Text` を分ける | 同上・`compile.rs:418-428` |
| `%名前` の名前は英数字と `_` だけなので、`%usernameさん` は `%username` と `さん` に分かれる（要件の例は正しい） | `lexer.rs` の `scan_sysvar` |

`Text` の範囲だけを切り出して `lex_spanned` へ渡すと、元と同じトークンの列になる。範囲の両端はトークンの境目で、中身は `Text` と閉じた `\_u`・`\_m` だけだからである。旧形の選択肢の題（中の `%`・`\` を読まない `Text`）は必ず `\q` 側に畳まれるので、ここには現れない（`lexer.rs:206-211`・`decode.rs` の `is_legacy_q_head`）。`range-choice-tag` の後も `Choice` に畳まれるので同じである。

### 2.2 合図の組み立てと配送（sakura・dola）

| 事実 | 場所 |
|---|---|
| ふつうの台本は `parse` → `compile_carrying`。strict だけが `parse_noted` → `compile_strict` | `crates/areka-sakura/src/drive.rs:272-293` |
| 2 つは同じ `scan` を通り、合図の列は同じ | `compile.rs:57-92`・`:144-150` |
| `cue_spans` は合図ごとの範囲。先頭の全消しは `None`。区切りは数えない | `compile.rs:138-141`・`:455-507`・`strict_tap.rs:18-25` |
| **`\0`・`\1` は合図を作らない**（scope 2 以降だけが作る） | `compile.rs:201-215` |
| ほかに合図を作らない命令は、`\*`・`Raw`・`CharCodeDropped`・開いていない `\_a` の閉じ・先頭でない `\C` | `compile.rs:402-453` |
| `\e`・`\-` で走査が止まる。その命令の後始末は通らない | `compile.rs:293` |
| 空の台本はその場で `Ended`／`Quit` を返す。中断にはならない | `drive.rs:298-303` |
| 最初の `Tick` の時刻が起点になる。再生は `Tick` でしか進まない | `drive.rs:336-388` |
| `last_tick` は受けた時刻の最大値。`on_close` はこれを `..` で捨てている | `drive.rs:176-177`・`:517-532` |
| 最初の `Tick` の前の中断は `Armed` の腕を通る。要件 2.4 の `0` はここ | `drive.rs:533-541` |

`CuePlayer` から取れるものと、取れないもの:

- 起点は `origin()` で取れる（`crates/dola/src/cue/runtime.rs:420`）。「台本の今の時刻」は `last_tick − origin()` である。
- 配った数は取れない。中の `TimedSchedule::remaining()` は公開だが（`schedule.rs:206`）、`CuePlayer` に取り次ぐ口が無い。残りには区切りも入る。
- 起点が動くのは `resolve_release` が区切りを解いたときで（`runtime.rs:366-386`）、区切りより後ろの合図がまとめて後ろへずれる。`fire_time` は配ったときの起点で決まるので、合図の時刻を絶対の時刻で控えるとずれる。**台本の時刻で持ち、比べるときに `origin()` を引く**のが安全である。
- 区切り（`WaitForRelease`）で待つ間も `last_tick` は進む。時刻だけで判定すると、区切りの後ろの命令まで「達した」になる。**配った数の条件も要る。**

### 2.3 字の途中の数え方

- 式は `chunk_reveal_offsets(前の字の時刻 − 塊の頭, 長さ, 字の数)`（`crates/areka-sakura/src/reveal.rs:9-27`）。呼び手は文字の層（`crates/areka-emo-text/src/state.rs:316-333`）と口パク（`crates/areka-seriko/src/talk.rs:59-125`）の 2 つ。
- 字の単位は `clusters`（`cluster.rs:18`）で、再生時間（`duration.rs` の `text_playback_duration`）と同じ切り方である。結合文字が `\_u` で書かれていても、`Text` につながった後で切るので 1 字になる。
- 前の字は「スコープと文字の場所」ごとに持つ（`state.rs` の `PlaceKey`）。消去・追記の始まりで無くなる（`restart_at`）。
- **長さ 0 の字の直後だけ、前の字が効く。** `\![*]あい` では、印が時刻 0 に出て、「あ」は 0 でなく 50 ミリ秒、「い」は 100 ミリ秒に出る（`max(前の字 + 間隔, 塊の頭)`）。`\q[…]` の直後の字も同じ。前の字を渡さずに数えると、出ていない 1 字を数えてしまう。ふつうの字の続きや待ちの後では、どちらの数え方も同じになる。
- 文字の場所はシェルの箱（`\b[名前]` とサーフェス番号）で決まる。sakura は箱を知らない。スコープごとに 1 つの場所と見なすと、長さ 0 の字と同じ時刻に箱が替わる台本でだけ、1 字ずれうる。
- 長さ 0 の字を出す合図は、今は `Choice` と印（`\![*]`・`%*`）の 2 つ。`range-choice-tag` は自分の字を `Text` で流す。`balloon-inline-image` の画像は 1 字分の長さを持つ。

**画面との差**: 文字の層は自分のフレームの時刻で字を出す（`state.rs:299-301`）。`last_tick` から中断までは最大 50 ミリ秒ほどあるので、画面には中断位置より 1 字多く出ていることがある。ticker の `now` は実際の時刻で（`crates/areka-ghost/src/ticker.rs:201-212`）、`Tick` の間隔も少し揺れるため、起点より早めに来た `Tick` では字 1 つ分手前になる。要件の「達した」は最後の `Tick` で決めるので、要件には反しない。要件の側で許すかどうかを確かめる（6 節の R3）。

### 2.4 完了の知らせ（talk・ghost）

- `TalkDone` は `talk_id`・`reason`・`quit_reserved` の 3 欄で、`Copy`・`PartialEq`・`Eq`（`crates/areka-talk/src/lib.rs:190-198`）。`Default` は無い。位置を `Option<usize>` で足しても `Copy` は保てる。
- 字面 `TalkDone {` は 76 か所。型の定義と戻り値の型などを除くと、**組み立ては 72 か所・44 ファイル**（kanade 61・sakura 6・ghost 5）。本番は 2 か所だけ: `drive.rs:735`・`crates/areka-ghost/src/dispatcher.rs:426`。
- 欄を分解して全部並べるパターンは 1 つも無い。読み手はみな `done.reason` の形なので、欄を足しても読み手は壊れない。
- dispatcher は値をそのまま転送する（`dispatcher.rs:470-477`・`:486-492`）。
- **sakura へ届かなかったトークの完了を dispatcher が作る道が 1 つある**（`on_drop_held`・`dispatcher.rs:423-433`）。開始を持っている間に捨てた場合で、`Interrupted` を返す。中断の控えが残っていれば、kanade はここでも `OnBalloonBreak` を送る。再生は 1 度も進んでいないので、要件 2.4 に当たり `0` である。
- 選択肢の待ちを引き継ぐ開始を持っている間の中断は、`Close` を覚えて始まりに送る（`dispatcher.rs:278-284`）。`Armed` で受けるので `0` になる。

### 2.5 送る側（kanade）

- 道は `on_talk_done`（`schedule/mod.rs:577-621`）→ `after_talk_done`（`balloon_events.rs:142`）→ `Cause::Break { scope }` → `send`（`:275`）→ `events::on_balloon_break`（`events.rs:950`）。`after_talk_done` は `&TalkDone` を受けているので、`Cause::Break` に位置を足せば届く。`balloon_events.rs` は 350 行で余裕がある。
- `events.rs` は 1,000 行ちょうどで、番人の上限は 1,000 行である（`crates/log-capture-kit/tests/file_length_guard_test.rs`）。引数を 1 つ足すと 1 行増える。直す場所は 77 行目の表・946〜961 行。
- 記録は `balloon_event_sent`（`balloon_events.rs:299-307`）に `scope` がある。同じ形で位置の欄を足せる。
- Reference0 が空になる道がある（控えが無い・番号が食い違う。`shown_script`・`:313-326`）。構造上は起きないが、起きれば位置だけが残る。

Reference2 が空であることを値で確かめているテスト:

| ファイル | 行 | 直し方 |
|---|---|---|
| `crates/areka-kanade/src/schedule/events_balloon_tests.rs` | 13-25・31-35・70 | 引数と期待値 |
| `crates/areka-kanade/src/schedule/events_tests.rs` | 500 | 引数だけ |
| `crates/areka-kanade/src/schedule/balloon_events_done_tests.rs` | 112-116・387-391・581-585・634-638 | 位置の無い完了なら空のまま通る。位置つきの組を足す |
| `crates/areka/src/runtime_tests/append_choice_tests.rs` | 187 | **`""` → `"0"`**（最初の刻みの前の中断） |

イベントの名前だけを見るテスト（値は変わらない）: `post_settle_*`・`choice_carry_tests`・`external_state_tests`・`change_cancel_tests`・`talk_gap_tests`・`user_break_tests`・`crates/areka-session/src/shell_balloon_switch_session_abort_tests.rs`・`crates/areka-ghost/tests/ghost/script_raise_e2e_test.rs`。`drive_choice_tests.rs:361` は中断の `TalkDone` を丸ごと比べるので、期待値に位置が要る。

SHIORI へ渡る台本と再生する台本は同じ文字列である。`OnTranslate` と MAKOTO の口は kanade が開始の前に通す（`actor_translate.rs:3-44`）。`makoto-dll-host` は同じ口の中身を替えるだけなので、この関係は変わらない。

### 2.6 縮退を書いている文書

| 文書 | 場所 | 直すこと |
|---|---|---|
| `doc/ukadoc-coverage/ledger/shiori.toml` | 1317-1347（項目）・137-141（冒頭の写し） | `status`・`note`・`owner`。`events.rs` から関数を移すなら 157-166・1388・1439 付近の「根拠の場所」も |
| `doc/compat-architecture.md` | 194（§8 の行。3 列とも縮退に触れる）・643（追記の台本の Reference0） | 縮退を外し、決めと「SSP で測っていない」を足す |
| `doc/ukadoc-coverage/briefing-shiori.md` | 172-176・820 | 状態の文。820 は日付つきの追記なので、書き換えず追記する |
| `doc/ukadoc-coverage/briefing.md` | 986-992 の囲み（`implemented` 75 → 76・`degraded` 1 → 0）・1013・1071・1078-1092 | 数と「0 の欄」の説明。1013 の「4 行とも 0 でない」も変わる |
| `doc/ukadoc-coverage/roadmap-draft.md` | 355-・`owner_count` | `owner` を替えるときだけ |
| `doc/ukadoc-coverage/report/{shiori,summary}.md` | 機械が作る | `report` と `report-summary` で作り直す。手で直さない |
| `doc/shiori/fragments/events/21.balloon.toml` | 15 | 正典の写しで縮退に触れていない。直さない |

番人は `cargo test -p ukadoc-survey`（数の突き合わせ・報告の古さ）である。

### 2.7 先に設計が `main` に入った spec との関係

| spec | 触る所 | 本 spec への影響 |
|---|---|---|
| `range-choice-tag` | `compile.rs` 667 → 760・`dola` の `runtime.rs` +4・`decode.rs`。`drive.rs` は変えない | 新しい合図も命令ごとの控えに自動で載る。補いの閉じは台本に元が無いので控えない |
| `sakura-time-critical` | `compile.rs` +13。`\t` だけの台本は合図と `cue_spans` を空にする。`events.rs` に 1 行も足さない | 空の表はその場で終わるので中断が無い。控えを空にする必要は無い |
| `backlog-canon-store` | `compile.rs` +38。`\__v` だけの台本も同じ形 | 同上 |
| `balloon-inline-image` | `compile.rs` の腕・`drive.rs` の `Armed` の頭に `is_ready` | 読み込みの間は `Armed` のままなので、中断は `0`。要件 2.4 と合う |
| `text-typesetting` | `areka-sakura` に触らない | 無し |
| `makoto-dll-host` | kanade の翻訳の口・`TalkDone` は変えない | 無し |
| `parallel-visual-script`（仮の設計） | `scan` の区間の読み分け・主の再生機へ小さい受け手を 1 つ登録 | 主の台本の区間の命令が主の表に載らない。控えの付け方（区間の終わりまで含めるか）は後から入る側が決める |

行数の見込み: `compile.rs` は 3 本で約 811 行、画像の腕と本 spec の約 25 行を足しても 1,000 行に収まる。`drive.rs` は 794 行に画像の分と本 spec の約 20 行で、収まるが余裕は少ない。計算は新しいファイルに置く。

## 3. 要件と今の資産

| 要件 | 使える資産 | 足りないもの |
|---|---|---|
| 1.1・1.5 | `after_talk_done`・`ShownTalk` | **Missing**: 完了の知らせの欄・`on_balloon_break` の引数 |
| 1.2・1.4 | `chunk_reveal_offsets`・`clusters` | **Missing**: 出た字の数の計算。**Constraint**: 前の字の時刻（2.3） |
| 1.3 | `CharCursor`（`strict.rs`） | そのまま使える。`Place` は綴りも写すので、数えるだけなら `chars().count()` で足りる |
| 1.6 | 台本ごとの `TalkDriver` | 無し（前の台本の分は初めから混ざらない） |
| 2.1・2.2・2.3 | `scan`・`CuePlayer::origin` | **Missing**: 命令ごとの控え・残りの項目の数の口。**Constraint**: `\0`・`\1` は合図が無い |
| 2.4 | `Armed` の腕・`on_drop_held` | 値を入れるだけ |
| 2.5 | `scan` の腕の区別 | 控えない命令を選ぶだけで満たせる |
| 3.1・3.4 | `SystemVar` の合図（空でも出る。`compile.rs:333-341`） | **Unknown**: 置き換わらない `%名前`（6 節の R2） |
| 3.2・3.3 | `lex_spanned` | **Missing**: 字 → 綴りの終わりの対応 |
| 4.1・4.2 | `balloon_event_sent` | 欄と `warn!` を足す |
| 5.1・5.3・5.4 | `scan` の共有 | 控えを共通の道に置けば、strict と普通で同じ値になる |
| 6.1・6.2 | `talk_handler`・`drive_test_support`・`append_choice_tests` の足場 | 表の 7 行の表駆動テスト |
| 6.3・6.4 | — | 2.6 の表 |

## 4. 方式の案

### 4.1 字と綴りの対応（parsers）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| P1 | `scan` が字ごとの位置を作り、`Read` に持たせる | 規則が 1 か所 | 全部の台本で字の数だけ覚える。`Read` の形が変わり、テストの組み立ても直す |
| **P2（推奨）** | 止めたときだけ、進行中の `Text` の範囲を `lex_spanned` で読み直し、字ごとの終わりの列を返す関数を足す | ふだんの手間が 0。`Read` は変わらない | `\\`・`\%` の 2 文字の規則をもう 1 度書く |
| P3 | `Read` に細かい片（綴りの種類ごと）の列を持たせる | 覚える量は P1 より少ない | つなぐ所の処理が増え、片の中でまた数える |

P2 の写しは、「返した列の長さ＝`Text` の字の数」を、綴りを混ぜた台本で突き合わせるテストで守れる。

### 4.2 どこまで達したか（sakura）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| T1 | `StrictTap` をふつうの台本にも使う | 既にある | 全部のトークで合図を 1 段余計に配り、知らせの口の記録も出てしまう。合図の無い `\0`・`\1` を拾えない |
| T2 | 数えるだけの受け手を 1 つ登録する | 再生機を変えない | 数を `Rc` で分け合う。区切りを数えない。登録のたびに先渡しの写しを作る（`runtime.rs:177-182`） |
| **T3（推奨）** | `scan` が命令ごとに「配られるべき項目の数」と「台本の時刻」を控える。止めたときに `CuePlayer` の残りの数と `last_tick − origin()` で比べる | 受け手の並びも配送も変えない。区切りの手前と、合図の無い `\0`・`\1` も正しく扱える | `CuePlayer` に残りの数の口を 1 つ足す（数行） |

T3 の判定は「項目の数に届いた」かつ「台本の時刻に届いた」。字を出す命令だけは、さらに 4.3 で字の数を出し、0 字なら 1 つ前の命令の終わりを位置とする。先頭の全消しの 1 つ分は、差し込んだ後で足す。

ふだんの手間は、命令 1 つにつき数と時刻の 1 組と、`parse_noted` の結果と台本を `Drop` せずに持つことだけである。

### 4.3 前の字の時刻

- F1: 渡さない。`\![*]`・`\q` の直後で 1 字多く数える。要件 1.2 に反する。
- **F2（推奨）**: 止めたときに、命令の列を頭からたどり、スコープごとに前の字の時刻を台本の時刻で持って `chunk_reveal_offsets` へ渡す。箱の違いは見ない（2.3 の残る差を記録する）。区切りをまたぐときは前の字を無しに戻す。
- F3: 箱の行き先も再現する。シェルの表を sakura へ運ぶことになり、釣り合わない。

### 4.4 完了の知らせ

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| **D1（推奨）** | `Option` の欄を足し、`TalkDone::new(talk_id, reason, quit_reserved)`（位置は `None`）を作る。72 か所はこの形へ替える | 次に欄を足すときは直さずに済む。`None` が要件 4.2 の「分からない」になる | 1 度だけ 44 ファイルに触る |
| D2 | 欄だけを足し、72 か所に `None` を書く | 作りが単純 | 触る数は同じで、次も同じことになる |
| D3 | 別の知らせを `TalkDone` の前に送る | 72 か所に触らない | 2 通の突き合わせが要る。`D: From<…>` の境界と dispatcher・kanade の入力が増える |

テストの直しは機能の変更と分けて 1 つのコミットにすると、差分を確かめやすい。

### 4.5 全体の組み方

- **案 A（今のファイルを広げる）**: `drive.rs` と `compile.rs` に計算も置く。ファイルは増えないが、`drive.rs` が 900 行に近づき、後の spec の余地が無くなる。
- **案 B（全部を新しく作る）**: 止めたときに台本を読み直して組み立て直し、位置だけを計算する。再生の道に触らないが、組み立ての警告（`raw_ignored` など）が 2 度出て、`system_vars` と引き継ぎの値も持ち直す。
- **案 C（推奨・P2＋T3＋F2＋D1）**: 計算は `areka-sakura` の新しいファイル（例: `break_position.rs`・150〜200 行）に純関数で置く。`scan` は控えを足すだけ、`drive.rs` は控えを持って `on_close` で 1 回呼ぶだけ。純関数なので、例の表をそのまま決定論テストにできる。

## 5. 規模とリスク

- **規模 M（3〜7 日・8〜11 タスク）**: 今の型と道を広げる。新しい外部の依存は無い。
- **リスク 低〜中**: 再生の順と時刻は変えない。注意する所は、区切りの前後・長さ 0 の字の直後・全消しの 1 つ分のずれの 3 つで、どれもテストで固定できる。
- 同じ時に実装しない相手: 台本のコンパイルの列（`range-choice-tag`・`sakura-time-critical`・`backlog-canon-store`・`balloon-inline-image`・`parallel-visual-script`）。

## 6. 議題

### 設計で決めること

| 番号 | 決めること | 推奨 |
|---|---|---|
| D-1 | 字と綴りの対応の作り方 | P2（止めたときだけ読み直す） |
| D-2 | どこまで達したかの判定 | T3（命令ごとの控え＋残りの数）。`CuePlayer` に残りの数の口を足す |
| D-3 | 前の字の時刻の渡し方 | F2。箱が同じ時刻に替わる台本の 1 字の差は記録して許す |
| D-4 | `TalkDone` の形 | D1（`Option<usize>` の欄と組み立ての関数） |
| D-5 | `on_drop_held` が作る完了の値 | `Some(0)`（要件 2.4） |
| D-6 | `Ended`・`Quit` の完了に位置を載せるか | 載せない（`None`）。`quit_reserved` と同じく中断のときだけ意味を持つ |
| D-7 | `events.rs` の 1,000 行をどう守るか | `on_balloon_break` の説明を 1 行減らして引数の 1 行を入れる。足りなければ 3 つの組み立てを新しいファイルへ移す（台帳・`briefing-shiori.md`・§8 の「根拠の場所」も直す） |
| D-8 | Reference0 が空になる道で位置をどうするか | 空にする（要件 1.5 は Reference0 の中で数えるため）。警告は今の `balloon_event_script_missing` で足りる |
| D-9 | 台帳の `owner` を替えるか | 替える。`roadmap-draft.md` の `owner_count` も同じ変更で直す |

### 要件の側で確かめること

| 番号 | 要件 | 気づいたこと | 案 |
|---|---|---|---|
| R1 | 2.1・2.5 | 2.1 は「話者」のタグも含めるが、`\0`・`\1` は合図を作らない（`compile.rs:201-215`）。2.5 の「何も起きないタグ」と読む余地がある。例: `\q[はい,OnYes]\1\e` の待ちで 12 か 14 か | 14（話者が替わるので「働く」）。2.5 の側に、開いていない `\_a` の閉じと先頭でない `\C` も並べる |
| R2 | 3.1 | 置き換わらない `%名前`（知らない名前）は、綴りがそのまま 1 字ずつ画面に出る（`sysvar.rs` の `PassThrough`）。3.1 は「置き換わった字」だけを決めている | 3.1 と同じに、1 字目で語の全部を含める。綴りどおりに 1 字ずつ数える案もあるが、語の途中で切った台本は別の語になる |
| R3 | 用語「達した」・1.2 | 画面には中断位置より 1 字ほど多く出ていることがある（2.3）。中断の時刻まで正確に数えるには、`SakuraMsg::Close` に時刻を載せ、UI から kanade・dispatcher を通す変更が要る | 最後の刻みで決める今の定義のままにし、最大で 1 字ほどの差を §8 に書く |
| R4 | 4.2 | 案 C では、本番で「位置が分からない」道が無くなる（守りの腕だけが残る）。6.2 のテストは、位置の無い `TalkDone` を kanade へ渡して確かめる形になる | そのまま残す |
| R5 | 6.3・6.4 | `briefing.md` の数の囲み・`briefing-shiori.md`・機械が作る報告も直さないと、`ukadoc-survey` のテストが赤になる | 6.3 に「台帳から数えた文書と報告も合わせる」を足すか、設計で受ける |

## 7. 設計へ持ち越す調べもの

- `shiori.toml` の冒頭の写し（137-166 行）と `briefing-shiori.md` の群 2a を、機械が突き合わせているか。 → 突き合わせていない（8.1）。
- SSP の値（要件の「確かめたいこと」1〜6）。どれも計算の関数の中の決めなので、違っていても骨組みは変わらない。測るのは Windows の環境で行う。
- `parallel-visual-script` の区間の命令を、主の台本の位置にどう数えるか。後から設計する側が決める。

## 8. 設計の段の記録（2026-12-23）

調べは軽い形（今の仕組みを広げる機能）で行い、2 節の内容をソースで確かめ直した。使ったスキルは `kiro-spec-design` と `japanese-writing` である。

### 8.1 確かめて分かったこと

| 件 | 分かったこと |
|---|---|
| `briefing-shiori.md` の突き合わせ | `crates/ukadoc-survey` のどのテストも `briefing-shiori.md` を読まない。読む文書は `linkage.md`・`briefing.md`・`roadmap-draft.md` の 3 つである（`tests/consistency/documents.rs`）。台帳の冒頭はコメントなので、これも読まない |
| 2.6 の訂正 | `briefing.md` 1013 行目の「4 行とも `degraded` が 0 でない」は、`descript_*` の 4 ページの囲みの文である。`OnBalloonBreak` を実装済みにしても変わらないので、直さない |
| 2.5 の訂正 | 中断の完了を丸ごと比べるテストは 1 つでなく 3 つある。`drive_choice_tests.rs:359` のほかに、`drive_carry_tests.rs:251`・`:309` も期待値に位置が要る |
| 2.2 への補足 | 着いた区切りは `remaining()` から外れる。そのまま引くと、区切りの直後の `\0` が待ちの間に「達した」になる。止まっている区切りも「済んでいない」と数える |
| 2.2 への補足 | 待ちが最後の刻みより後の時刻で解けると、`last_tick − origin()` が戻る。時刻だけで判定すると位置が前へ戻る。後ろの項目が済んでいれば時刻を見ない、という条件で防ぐ |

### 8.2 試作

リポジトリの外に写しを作り、設計のとおりに書いて Linux で動かした。リポジトリのソースは変えていない。

| 確かめたこと | 結果 |
|---|---|
| 位置の表・知らせを待つ区切り・綴りの列の長さ（`areka-sakura`） | 設計の「手でたどった例」と同じ値になった。ただし位置の表の試作は、違いを印字するだけで赤にならず、台本に `\w9` を足していた。設計の検証で、足さずに 8 つの値を取り直して一致を確かめた（`design-validation.md`） |
| 15 種類の綴りを並べた 400 本の台本で、刻みと解除を進めても位置が戻らない | 通った |
| `areka-sakura` の今のテスト（`--lib`） | 赤は、位置の無い期待値と比べる上の 3 つと、`talk_path_tests` の 3 つ。後の 3 つは、手を入れる前の Linux でも赤になる |
| `dola` の `--lib` のテスト | 通った |
| `TalkDone` の移し替え | 本番の `drive.rs` を除く 71 か所・43 ファイルが 1 本の置き換えで済んだ |
| `events.rs` の行数（`cargo fmt` の後） | 1,000 行 |
| Windows 向けの型検査（`cargo check --target x86_64-pc-windows-msvc --all-targets`） | `areka-kanade`・`areka-sakura`・`areka-parsers` は通った。`areka-ghost` は SQLite の C のビルドが要るので、できなかった |
| 台帳・`briefing.md`・`roadmap-draft.md`・報告を直した写しで `ukadoc-survey --test consistency` | 105 本が全部通った |

Windows での実行・`areka-kanade` と `areka-ghost` のテスト・SSP の測定は行っていない。

### 8.3 まとめ直し

- **1 つにまとめた物**: 要件 2.1〜2.3・2.5 と 3.1〜3.4 は、どれも「命令ごとの控え」と「命令が出す字の数」の 2 つで表せる。待ち・選択肢・話者の切り替えに専用の分岐は無い。
- **今ある物を使う所**: 字の時刻は `chunk_reveal_offsets`、字の切り方は `clusters`、文字の番号の読みは `decode_char_code`、知らせの待ちの見分けは `holds_for_release`。
- **作らなかった物**: 数えるだけの受け手、位置を運ぶ別の知らせ、箱の行き先の写し、位置が分からない理由の種類。

### 8.4 設計の決め

| 番号 | 決め | 理由 | 引き換えになること |
|---|---|---|---|
| D-1 | 止めたときだけ、進行中の `Text` の綴りを `text_char_ends` で読み直す（P2） | ふだんの手間が増えず、`Read` の形も変わらない | `\\`・`\%` の 2 文字の決まりがもう 1 か所にできる。列の長さのテストで守る |
| D-2 | 命令ごとに「済んでいるはずの項目の数」と台本の時刻を控え、`CuePlayer::unfinished_items` と比べる（T3） | 受け手を増やさず、合図の無い `\0`・`\1` も扱える | `dola` に照会の口が 1 つ増える |
| D-3 | 前の字の時刻は、止めたときに話者ごとにたどる（F2）。箱は見ない。知らせの待ちをまたいだら無しに戻す | 長さ 0 の字の直後で、出ていない字を数えないため | 箱の切り替えと、50 ミリ秒より早い解除で、1 字の差が残る。§8 に書く |
| D-4 | `break_position: Option<usize>` と `TalkDone::new` を足す（D1）。移し替えは別のコミットにする | 次に欄が増えてもテストを直さずに済む | 44 ファイルに 1 度触る |
| D-5 | 始まる前に捨てた開始の完了は `Some(0)` | 再生が 1 度も進んでいない（2.4） | 無し |
| D-6 | 自然な終わり（`Ended`・`Quit`）は `None` | 使う相手がいない。`quit_reserved` と同じく中断だけで意味を持つ | 無し |
| D-7 | `events.rs` は、説明の空の 1 行を消して引数の 1 行を入れる。値は `String` で受ける | 整形の後も 1,000 行のままになる。関数の置き場が変わらないので、台帳の「根拠の場所」も直さずに済む | 数から文字への変換が呼び手に移る |
| D-8 | 台本の控えが無ければ位置も空にする。警告は `break_position_unknown` も残す | 位置だけを渡しても、数える相手の文字列が無い（1.5）。警告を分けないので、位置が空になる道はどれも同じ 1 行で分かる（4.2） | この道だけ記録が 2 行になる。6 節の推奨（今の警告だけで足りる）から変えた |
| D-9 | 台帳の `owner` を本 spec へ替え、`roadmap-draft.md` の数も同じ変更で直す | 今の縮退を外すのは本 spec である | `[[spec]]` の行が 1 つ増える |

### 8.5 残るリスク

- 台本のコンパイルに触る spec が続けて着地する。控えの条件（最初の項目が合図であること）が崩れると、待ちのタグが 1 つ手前で数えられる。設計の「ほかの spec との合わせ方」に、相手ごとの直し方を書いた。
- 決めの 6 件は SSP で測っていない。違っていたときに直す所は、設計の「Windows と SSP で測る値」に 1 か所ずつ書いた。

## 2026-12-27 の決め: パラレルの区間の数え方

着地した `parallel-visual-script` では、主の表に区間を始める合図が 1 つ置かれる（`compile.rs` の `close_section`）。区間の後ろの命令に達するまで綴りを含めない仮の決めだと、台本の終わりに区間が在り、選択肢の待ちで止めたときに、もう始まった区間が残りの台本に入る。作者が続きを流すと、同じ演出が 2 度流れる。

- 採った案: 始まった区間は、閉じる印までを全部含める。ふつうのタグも働いた時点で含めている（要件 2.1）。
- 採らなかった案: 仮の決めのまま（上の 2 度流れが残る）。開く印までを含める（残りの台本が区間の途中から始まる）。
