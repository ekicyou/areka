# 設計の検証: minute-hour-events

- 対象: `design.md`（2026-12-23 生成・`128291d6`）・`requirements.md`・`research.md`
- 照らした相手: 作業木（`128291d6`）と、隣の spec の設計（`origin/main`・`42f78cf6`）
- 判定: **GO（条件付き）**。重大な指摘 1 件の扱いを設計の話し合いで決め、`design.md` に書いてから、タスクを作る。

## 検証の要約

残りのイベントを `State` に置き、`step_with` の出口で 1 本ずつ足す形は、今のコードで動く。リポジトリの外の写しに試作を入れ、`step` を通して順・待ち・翻訳・故障・切り替えの取りやめを確かめた。判定の表の例は 21 番まで全部合い、乱数の列でも要件に反する結果は出なかった。

残る問題は、SHIORI が時報に「200 で 0 文字」を返したときの扱いである。設計どおりだと、そのゴーストでは 0 分の `OnMinuteChange` が毎回 NOTIFY になり、時報の台詞が捨てられる。

## 重大な指摘

### 🔴 1. 時報への 0 文字の返事が、同じ刻みの `OnMinuteChange` の台詞を捨てさせる

- **懸念**: 設計は、GET に 0 文字の台本（200）が返ると「台本を返した」と数え、後のイベントを NOTIFY にする（「返事ごとの動き」の表）。扱わないイベントに 204 でなく 200 と空の値を返す SHIORI では、時報を書いていなくても毎正時にこの行に当たる。
- **確かめたこと**: 試作で `OnHourTimeSignal` に 0 文字、`OnMinuteChange` に台本を返すと、並びは `GET OnHourTimeSignal` → `[空の再生の開始, NOTIFY OnMinuteChange]` → `NOTIFY OnSecondChange` になり、`OnMinuteChange` の台本は再生されなかった。
- **影響**: `OnMinuteChange` の 0 分に時報を返す作りのゴーストで、時報が 1 度も鳴らない。本書が無くそうとしている症状と同じで、記録からも理由が分かりにくい。分のイベントに 0 文字が返る場合も、その刻みの `OnSecondChange` が NOTIFY になる。空の応答を返す SHIORI が在ることは、`schedule/script_log.rs` の冒頭が前提にしている。同梱の「紺野ややめ」の YAYA の辞書は 204 を返すので、手元の検体では気づけない。
- **ほかの決まりとの違い**: `has_script`（`schedule/mod.rs`）は 0 文字を「台本なし」と数える。`\![raise]` とほかのゴーストからのイベントの返事では、0 文字なら何もしない。一方、`OnSecondChange` やマウスの返事が通る定常の腕は、0 文字でも再生を始める。要件 3.3・3.5 は 0 文字をどちらに数えるかを書いていない。
- **提案**: `OnMinuteChange` と `OnHourTimeSignal` への 0 文字の返事は、204 と同じに扱う。`route` の、`SCRIPT_RAISE_ORIGIN` の空の返事の腕の隣に、この 2 つの名前の腕を足し、行動なしで返す。試作に足すと、`OnMinuteChange` が GET で届き、台本が再生された。`OnSecondChange` の返事の扱いは変えない。
  - 「返事ごとの動き」の 0 文字の行と、S のテストの「0 文字の台本」の期待を直す。
  - 要件 3.4 の「`OnSecondChange` の返事と同じ決まり」に例外ができるので、要件 3.5 に「0 文字の台本も、台本を返さなかったと数える」と足すかを、話し合いで決める。
  - M1 の測りに「時報に 200 と空の値を返したとき、SSP が 0 分の `OnMinuteChange` を GET で送るか」を足す。
- **要件**: 3.3・3.4・3.5・2.1・1.2
- **設計の該当箇所**: 「TimeEvents」の「返事ごとの動き」・Testing Strategy の S

## 良い点

1. **連鎖を `step` の出口 1 か所に置いた**。204・台本・翻訳の後・NOTIFY の返事が同じ道を通るので、返事の腕ごとに分かれが増えない。`translate::after` の直後という位置も正しい。前に置くと翻訳に預ける前の再生の開始を見てしまい、`note_last_round_trip` の後に置くと元のイベントの控えがずれる。
2. **判定を値だけの関数に分けた**。時計の飛び・待ち・場面の組み合わせを表にしてあるので、別に書いたモデルと 1 行ずつ比べられた。

## 小さな指摘

どれも設計の骨組みを変えずに直せる。

1. **落ちるテストが 1 本、直すファイルの表に無い**。`on_tick` の終わりを `time_events::begin` に丸ごと替えると、`schedule_log_firing_tests.rs` の `warn_steady_phase_unexpected_logs` が落ちる（試作で確認）。定常でない相の `Tick` で警告を残す腕が消えるためである。
   - 直し: `match state.phase` を残し、`Phase::Steady { .. }` の腕だけを `begin` にする。設計の `steady.rs` の行にそう書く。
2. **「相を出た時」の表に起動の相が無い**。`settle` は `step` のたびに呼ばれるので、`Idle` と `Boot*` でも通る。`shiori-capability-notify` は `BootCapability` を足す。
   - 直し: 表に「`Idle`・起動の相: 残りも待ちも無いので何もしない」を足し、`settle` の相の分かれは `_` を置かない `match` で書くと決める。
3. **`system-property-values` の後に、エラー番号へ写せない値が在る**。`InstantPort::idle_ms` の `EnvError` には、番号を持つ `Os { api, code }` のほかに `Unsupported`・`NoThread`・`Panicked` が在る。`ClockReading::idle_ms` の `Err` は `i32` だけである。
   - 直し: `Err` の型を、記録にそのまま出せる文字（`String` など。`ClockReading` の `Copy` は外す）にするか、番号の無い変種を `-1` に写すと「OS を読む所」に書く。
4. **中身を引き取られた後の束縛が残る**。`system-property-values` は別の指示書（`areka-session.system_env.txt`）を使う。
   - 直し: 「引き取るときは、`areka-session.txt` から `GetLastInputInfo`・`GetTickCount` を外す」と「OS を読む所」に書く。
5. **直すテストの表で、落ちるものと確かめを増やすものが分かれていない**。`events_change_tests.rs` と `start_kind_tests.rs` は、期待に 2 語を足さなくても通る（試作で落ちなかった）。
   - 直し: 「足さないと落ちる」`events_tests.rs` と「確かめを増やす」2 本を、表で分けて書く。
6. **判定のテストに、続けて流す列が無い**。表の 21 行は 1 刻みずつなので、扱い済みの時刻の持ち越しの誤りを拾いにくい。
   - 直し: J に、決まった種の擬似乱数の列で「1 分以上の戻りが無ければ同じ『時』の時報は 1 回以下」「待っている正時より前に送らない」を確かめる 1 本を足す。

## 確かめた結果

### 出口の規則（`step_with`・`actor.rs`・翻訳）

試作の `step` に刻みと返事を順に入れた結果は次のとおりで、設計の「返事ごとの動き」と一致した（0 文字の行の扱いは重大な指摘 1）。

| 場面 | 送った並び |
| --- | --- |
| 全部 204 | 時報 GET → 分 GET → 秒 GET（Reference3 は全部 1） |
| 時報に台本 | 時報 GET → 翻訳 → `[再生の開始, 分 NOTIFY]` → 秒 NOTIFY |
| 分に台本 | 時報 GET → 分 GET → 翻訳 → `[再生の開始, 秒 NOTIFY]` |
| 話している間の正時 | 分 NOTIFY → 秒 NOTIFY。話が終わった次の刻みで時報 GET → 秒 GET。その次は秒だけ |
| 分の往復が輸送の失敗 | 時報 GET → 分 GET → 降ろす。秒は送らない |
| 待ちのまま切り替え → 利用者の中断で取りやめ | 切り替えの刻みは何も送らない。戻った刻みで時報 GET → 秒 GET |

- `[再生の開始, 要求]` の一括は、`execute_batch` が先頭から順に実行し、最後の往復の返事だけを戻す。再生の開始は先に `TalkCommand` として出る。
- 翻訳を待つ間は一括が `[Translate]` で、往復に数えるので、次のイベントは足されない。翻訳の結果の入力では台詞の控えが空なので、足した一括がもう一度翻訳に回ることもない。
- `post_settle::settle` は一括に往復が在れば列を始めない。列の台本と `OnHostComplete` は、連鎖が終わった後に始まる。

### 判定の表

- 例の 21 行（場面ごとに分けて 25 通り）は、送るものと次の待ちが全部一致した。記録の材料は出力を目で見て確かめた。
- 乱数の列 4,000 本・160 万刻み（1 秒の刻み、数分の遅れ、59,999／60,000／60,001 ミリ秒を含む戻り、数日の飛び、3 つの場面）で、次の違反は 0 件だった: 1 分以上の戻りが無いのに同じ「時」の時報が 2 回・正時より前の時報・違う「時」の時報・再生できないときの時報・切り替えの間の分・分の送り直しと取りこぼし・日付をまたいだ待ち・記録なしで消えた待ち。
- 分のイベントは真偽 1 つなので、1 刻みに 2 回送る形を作れない。

### 型と、組み立てている所

`x86_64-pc-windows-msvc` 向けの型の検査を欄を足した写しで行い、全部の欄を書いている所を検索でも数えた。`areka-kanade` はテストまで最後まで通した。`areka-ghost` より上のクレートは、出たエラーが下の 5 か所だけだったことを見たが、全部のクレートの検査が終わったことまでは確かめていない。

- `KanadeConfig` を全部の欄で組むのは `KanadeConfig::new` だけで、ほかは壊れない。この型に derive は無いので、関数を持つ欄を足せる（`boot_record` と同じ形）。
- `ExecutionSnapshot`（`Debug`・`Clone`・`PartialEq`・`Eq`）に `Option<u32>` を足して壊れるテストは、`status_derive_tests.rs` の 1 か所だけだった。
- `TickerConfig` で壊れるテストは `ticker_tests.rs` の 5 か所だけだった。どちらも設計の表と一致する。
- `boot_wired` の `options` は既に `mut` なので、`match &mut options.ticker` で関数を取り出せる。
- 本番で `TickerMode::Real` を作るのは `boot_config.rs:744` と `ghost_session.rs:414` の 2 か所だけである。

### 開始の種類と、置き換えない語

2 語を足すと開始の種類は `WhenIdle` になった。隠れているゴーストの順番待ちは、`areka-session` の `ghost_swap` がこの種類を見て決めており、イベントの名前は見ない。`crates/` の本番のコードに、`OnSecondChange` の名前で分ける所はほかに無い。

### 要件の網羅

要件の 47 項目は、全部が追跡の表に在る。

### 隣の設計

| 隣の spec | 結果 |
| --- | --- |
| `key-press-event`・`tasktray-balloon` | 許す名前の表の移し方（`#[path]` と再公開・末尾に足す）が同じ |
| `shiori-capability-notify` | 相手も「同時に実装しない」と書いている。起動の相が増える（小さな指摘 2） |
| `ondestroy-on-exit` | 降ろす相の名前と `State::change` の使い方は変わらない。待ちを捨てる理由の決め方はそのまま当たる |
| `makoto-dll-host` | 捨てる旗は片付けの始まりで立ち、下りない。「その後に定常へ戻ることはない」は正しい |
| `sakura-time-critical` | 足す行の位置が違い、重ならない。`Status` に載るのは区間に入った後だけなので、連鎖の NOTIFY の `Status` は食い違わない |
| `system-property-values` | 相手のタスクは本書の設計を先に見る。エラーの型だけが合わない（小さな指摘 3・4） |

## 実行したことと、読んだだけのこと

- **実行した**: 判定のモデル（Python）。試作を入れた写しでの Windows 向けの型の検査（`areka-kanade` は完了。`areka-ghost`・`areka-session`・`areka-runtime`・`areka` は上に書いた範囲。SQLite の C のコンパイルは偽の道具で飛ばした）。同じ写しでの `areka-kanade` の単体テスト（Linux。Windows の API は空の実装に替えた）。980 本のうち 978 本が通り、落ちた 2 本は許す名前の等値の一覧（設計の表に在る）と小さな指摘 1 である。
- **写しで確かめた限界**: 試作は記録と `os_clock.rs` を含まない。`areka-kanade` の統合テスト（`tests/kanade`）は、Linux でリンクした実行ファイルが起動せず、回していない。
- **読んだだけ**: `actor.rs` の一括の実行、交代モードの門、隣の設計、`areka/tests/` の実機のテスト。
- **していない**: Windows での実行、SSP での測り（M1〜M5）、`GetLastInputInfo`・`GetTickCount` の動き。

## 最終判定

**GO（条件付き）**。今の作りとの食い違いは無く、要件は全部に実現する所が在る。重大な指摘 1 は腕 1 つで直せ、骨組みを変えない。

次の手順:

1. `/kiro-design-discussion minute-hour-events` で、0 文字の返事の扱い（重大な指摘 1）を決める。
2. 小さな指摘 1〜6 を `design.md` に反映する。
3. 承認の後、`/kiro-spec-tasks minute-hour-events` でタスクを作る。
