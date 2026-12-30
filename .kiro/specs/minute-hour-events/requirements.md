# Requirements Document

## Project Description (Input)

- **困っている人**: 辞書に `OnMinuteChange` や `OnHourTimeSignal` の返事を書いたゴーストの作者と、そのゴーストを使う利用者。areka は 2 つを 1 度も送らないので、1 分ごとの独り言や時報が、記録も残らずに動かない。
- **今の状況**（2026-12-23・`e50178747`）:
  - `crates/` に 2 つを送る所は無い。網羅台帳の 2 行は `absent`・持ち主なし・優先度 A7。
  - 毎秒の `OnSecondChange` は送っている。話していなければ GET（Reference3＝1）、話していれば NOTIFY（Reference3＝0）で、正典の決まりと同じである。ただし Reference4（放置の秒数）を載せていない。
  - 毎秒の刻みが運ぶのは OS が起動してからの時刻だけで、壁時計の時刻も放置の秒数も届いていない。
- **変えたいこと**:
  - 1 分ごとに `OnMinuteChange` が、`OnSecondChange` と同じ GET・NOTIFY の決まりで届く。
  - 毎正時に `OnHourTimeSignal` が GET で届く。話している間に正時を迎えたら、話し終わってから 1 回だけ届く。
  - 返った台本がふつうの返事と同じに再生される。
  - `OnSecondChange` を含む 3 つのイベントに Reference4 が載る。
- 詳細は同じフォルダの `brief.md`。

## Introduction

`OnMinuteChange` は 1 分ごと、`OnHourTimeSignal` は毎正時に、ベースウェアがゴーストへ送るイベントである。areka はこの 2 つを正典（ukadoc）の並びで送り、何を話すかは SHIORI の返事に任せる。

例を 2 つ挙げる。

- YAYA のテンプレート「あやりりす」は、`OnMinuteChange` を受けた時の分が 0 なら、時報の台詞を返す。今は時報が鳴らない。本書の後は、10 時 0 分の `OnMinuteChange` で 10 時の時報が再生される。
- `OnHourTimeSignal` に返事を書いたゴーストが 9 時 59 分 50 秒から 20 秒の台詞を話していると、10 時の時報は台詞が終わった 10 時 0 分 10 秒ごろに届く。

### 正典と、SHIORI の側から分かっていること

2026-12-23 に引き直した。

| 項目 | 分かっていること | 出どころ |
| --- | --- | --- |
| `OnMinuteChange` | 「1分ごとに発生。」「トーク再生不能な時は、Reference3が0になった上でNOTIFYでイベント通知される。返されたスクリプトは無視される。」。`OnSecondChange` も同じ形 | [OnMinuteChange](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMinuteChange)・[OnSecondChange](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnSecondChange) |
| `OnHourTimeSignal` | 「時報イベント。毎正時(?時0分0秒近く)に発生。」「トーク再生不能な時はトークできるようになるまで待つ。そのため少しずれた時間に通知されることがある。」。対応は SSP だけ | [OnHourTimeSignal](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnHourTimeSignal) |
| Reference0〜2 | OS の連続起動時間（hour）・見切れ・重なり。3 つのイベントで同じ | 同上 |
| Reference3 | トークを再生できるときに 1、それ以外は 0。`OnHourTimeSignal` は「常に1」 | 同上 |
| Reference4 | 「※SSPのみ　(OSレベルで)何も操作せず放置されている時間。秒単位。」 | 同上 |
| 分の境目の時機 | pasta は「毎分・毎時の決まった時機に届く」ことを前提にする。`OnMinuteChange` が壁時計の 0 秒から 2 秒より外れて届くか、`OnHourTimeSignal` が正時の 5 秒前から 60 秒後までを外れて届くと、ベースウェアの仮想の時刻が動いたとみなし、後の `OnSecondChange` の返事で、時刻を読み直す台本を返す | [pasta の OnPastaClock](https://ekicyou.github.io/pasta/lua/shiori-events.html#主要イベント)・[pasta の内部設計](https://ekicyou.github.io/pasta/internals/shiori.html#処理とデータの流れ) |
| あやりりすの時報 | `OnMinuteChange` で分が 0 のときに、時報と日付変更の台詞を返す。`OnHourTimeSignal` は使わない | [YAYA-shiori/yaya-dic](https://github.com/YAYA-shiori/yaya-dic) の `aya_lilith/aya_lilith.dic`（`AYL_OnMinuteChange`） |
| pasta の時報 | `OnSecondChange` の中で自分で作る（`OnHour`）。`OnHourTimeSignal` に既定の返事は無い | [pasta の仮想ディスパッチャ](https://ekicyou.github.io/pasta/lua/shiori-events.html#仮想ディスパッチャ) |
| 湊のランダムトーク | `OnMinuteChange` を受けるたびに、Reference3 が 1 のときだけ判定する | [湊のランダムトーク](https://mizuki-yura.github.io/minato/talk/random.html) |

pasta のゴーストが、時報のシーンに加えて `OnHourTimeSignal` のシーンも書くと、1 つの正時に時報が 2 回鳴る。正典のイベントに返事を書いたのは作者なので、areka はこれを防がない。どちらか片方だけを書いたゴーストでは 1 回しか鳴らない。

### 用語

- **刻み**: areka がゴーストごとに 1 秒に 1 回行う、時刻のイベントの判定。判定に使うのは、刻みを処理した時の時計である。起動や SHIORI の返事を待つ間に刻みが溜まっても、飛び越した分は 4.1 の決まりで 1 回にまとまる。
- **時計**: 利用者の PC の現地時刻。分と「時」は日付を含めて比べる（今日の 10 時と明日の 10 時は別の「時」である）。
- **扱い済みの時刻**: それまでの刻みで判定に使った時計のうち、最も進んだ時刻。4.5 で起点を置き直したら、そこから数え直す。
- **トークを再生できる**: 今の `OnSecondChange` が Reference3 を 1 にする状態。台詞の再生中と、選択肢の答えを待つ間は「できない」。
- **正時の待ち**: 正時を迎えたがトークを再生できないので、`OnHourTimeSignal` をまだ送っていない状態。
- **切り替え**: `OnSecondChange` を今止めている、ゴーストの切り替えと読み直し。シェルやバルーンの切り替えでは、2 つのイベントも `OnSecondChange` と同じに扱う。
- **3 つのイベント**: `OnSecondChange`・`OnMinuteChange`・`OnHourTimeSignal`。

### 仮の答え（SSP で測って確かめる）

次の値は、この文書を書いた環境（Linux）では測れず、**どれも確かめていない**。各要件では【仮 M1】のように印を付ける。

| 番号 | 測ること | 仮の答え | 根拠 |
| --- | --- | --- | --- |
| M1 | 3 つのイベントが重なるときの順と、先のイベントが台本を返したとき・200 で 0 文字を返したときの後のイベント | 時報 → 分 → 秒。後のイベントは「トークを再生できない」として扱う。0 文字の返事は「返事なし」と数える | areka の案。取り戻すのに長くかかるものを先に送る。秒を先にすると、`OnSecondChange` への雑談の返事が、あやりりすの時報（0 分の `OnMinuteChange`）を消す |
| M2 | 分の境目が時計の 0 秒か、起動から 60 秒ごとか | 時計の分が変わったとき | pasta の許容幅（±2 秒） |
| M3 | スリープや時計の変更で分・正時を飛び越したとき | 分は 1 回だけ送る。正時は、着いた時刻の分が 0 のときだけ送る | 正典の「?時0分0秒近く」 |
| M4 | 正時の待ちが長引いて次の正時や 1 時間後を迎えたとき | その正時と同じ「時」の間だけ待つ。次の正時を迎えたら新しい方の 1 回だけを送る | areka の案。古い時報を後から鳴らさない |
| M5 | Reference4 の書き方と、スリープの間を数えるか | 1 秒未満を切り捨てた 10 進の整数。OS が答えた最後の入力の時刻と今の時刻の差をそのまま使い、スリープの分を足し引きしない | SSP の実際の要求の写しに `Reference4: 64` がある（`crates/areka-shiori-client/src/shiori2_tests.rs:87`） |

## Boundary Context

- **In scope**:
  - `OnMinuteChange`・`OnHourTimeSignal` を送ることと、返った台本の再生。
  - 正時の待ちと、時計が飛んだときの決まり。
  - 3 つのイベントの Reference4。
  - SSP での測り（M1〜M5）・決定論のテスト・網羅台帳の `OnMinuteChange`・`OnHourTimeSignal`・`OnSecondChange` の行・`doc/compat-architecture.md` §8 の行。
- **Out of scope**:
  - Reference1・2（見切れ・重なり）の実際の値。今と同じ `0` を入れる。
  - Reference0 の数え方。3 つとも今の `OnSecondChange` の値（スリープの間を数えない OS の起動時間）に揃える。
  - `OnSecondChange` を送る間隔と、GET・NOTIFY の決まり。
  - `OnAITalk`・プラグイン向けの `OnSecondChange`・台詞の中の `%month` や `%hour`。
  - SSP の「現在時刻の仮想的変更」（`\![timemachine,…]`）。
  - パッシブモード。areka にはまだ無い。
- **Adjacent expectations**:
  - `overlap-offscreen-events`: 3 つのイベントの Reference1・2 に実際の値を入れる。
  - `system-property-values`: 設計が `main` に入っている。時計と放置の時間を OS から読む所を `areka-session` の `system_env` に持つ。先に着地した側の読み方をもう一方が使い、同じ値を 2 通りに読まない。本書は、その spec の着地を待たずに実装できる。
  - `key-press-event`（完了）: 送ってよいイベントの表は `schedule/events_allowed.rs` へ移り終えた。本書は表の末尾に 2 つの名前を足す。
  - `shiori-capability-notify`: `schedule/events.rs` を分け合うので、同時に実装しない。
  - `os-state-events`: スリープからの復帰を知らせる `OnSysResume` を持つ。本書は復帰を時計の飛びとしてだけ扱う。
  - 交代モード: 隠れているゴーストへ時刻のイベントを止めずに送る今の決まりと、台本の順番待ちの決まりを変えない。

## Requirements

### Requirement 1: 1 分ごとに `OnMinuteChange` を送る

**Objective:** As a ゴーストの作者, I want 時計の分が変わるたびに `OnMinuteChange` が届くこと, so that 1 分ごとの独り言や、0 分に鳴らす時報が areka でも動く

#### Acceptance Criteria

1. When 刻みで時計の分が、扱い済みの時刻の分より進んでいた, the areka shall そのゴーストの SHIORI へ `OnMinuteChange` を 1 回送る【仮 M2】
2. While トークを再生できる, the areka shall `OnMinuteChange` を GET で送り、Reference3 を `1` にする
3. While トークを再生できない, the areka shall `OnMinuteChange` を NOTIFY で送り、Reference3 を `0` にし、返事の台本を使わない
4. The areka shall ゴーストの起動の後、時刻のイベントを送れるようになった最初の刻みでは `OnMinuteChange` も `OnHourTimeSignal` も送らず、次に分が変わるのを待つ

### Requirement 2: 毎正時に `OnHourTimeSignal` を送る

**Objective:** As a ゴーストの作者, I want 正時ごとに時報のイベントが 1 回届き、台詞の途中なら終わるまで待つこと, so that 時報が台詞を切らず、取りこぼしもしない

#### Acceptance Criteria

1. While トークを再生できる, when 1.1 か 4.5 で `OnMinuteChange` を送る刻みの時計の分が 0 である, the areka shall `OnHourTimeSignal` を GET で 1 回送る
2. While トークを再生できない, when 1.1 か 4.5 で `OnMinuteChange` を送る刻みの時計の分が 0 である, the areka shall `OnHourTimeSignal` を送らずに正時の待ちに入る
3. When 正時の待ちの間に、トークを再生できる刻みが来て、時計が待ち始めた正時より前でない, the areka shall `OnHourTimeSignal` を GET で 1 回送り、待ちを終える
4. The areka shall `OnHourTimeSignal` の Reference3 を常に `1` にする
5. When 待った後に送る, the areka shall Reference0 と Reference4 に、正時の値でなく送る時の値を入れる
6. If 正時の待ちの間に次の正時を迎えた, then the areka shall 古い待ちを捨て、新しい正時の分だけを 1 回送る【仮 M4】
7. If 正時の待ちの間に、時計の「時」が待ち始めた正時と違う値になり、新しい正時も迎えておらず、4.4 の場合でもない（例: 10 時の待ちのままスリープし、12 時 20 分に復帰した）, then the areka shall 待ちを捨てる【仮 M4】

### Requirement 3: 重なったときの順と、返事の扱い

**Objective:** As a ゴーストの作者, I want 同じ刻みに重なったイベントの順と返事の扱いが決まっていること, so that 時報が毎秒の雑談に消されない

#### Acceptance Criteria

1. When 1 つの刻みで 2 つ以上のイベントを送る, the areka shall `OnHourTimeSignal`・`OnMinuteChange`・`OnSecondChange` の順に送る【仮 M1】
2. When 1 つの刻みで 2 つ以上のイベントを送る, the areka shall 前のイベントの返事を受けてから次のイベントを送る
3. If 先のイベントの GET に SHIORI が 1 文字以上の台本を返した（隠れているゴーストで再生の順番を待つ場合を含み、今のトークと並べて再生する台本＝`\![parallel]` で始まる返事を除く）, then the areka shall 同じ刻みの後のイベントを、トークを再生できないときの形（NOTIFY・Reference3＝0）で送る【仮 M1】
4. When SHIORI が `OnMinuteChange` か `OnHourTimeSignal` の GET に 1 文字以上の台本を返した, the areka shall `OnSecondChange` の返事と同じ決まりで再生する
5. If SHIORI が `OnMinuteChange` か `OnHourTimeSignal` に台本を返さなかったか、0 文字の台本を返した, then the areka shall 返事が無かったものとして扱い、今の表情・窓の位置・バルーンを変えず、同じ刻みの後のイベントをトークを再生できるときの形で送る
6. The areka shall `OnMinuteChange` と `OnHourTimeSignal` の返事で、再生中の台詞を止めず、置き換えない
7. The areka shall 選択肢の時間切れと、保留中の終了を、3 つのイベントより先に扱う今の順を変えない

### Requirement 4: 時計が飛んだとき

**Objective:** As a 利用者, I want スリープや時計合わせの後に、過ぎた時報がまとめて鳴ったり同じ時報が 2 回鳴ったりしないこと, so that 時報を聞いて今の時刻が分かる

#### Acceptance Criteria

1. If 時計の分が、扱い済みの時刻の分より 2 分以上進んでいた（スリープからの復帰・時計の変更など）, then the areka shall 飛び越した分の数によらず `OnMinuteChange` を 1 回だけ送る【仮 M3】
2. If 時計が正時を飛び越し、着いた時刻の分が 0 でない, then the areka shall 飛び越した正時の `OnHourTimeSignal` を送らない【仮 M3】
3. If 時計が正時を飛び越し、着いた時刻の分が 0 である, then the areka shall 着いた正時の `OnHourTimeSignal` を 1 回だけ、要件 2 の決まりで送る【仮 M3】
4. If 時計が、扱い済みの時刻より 1 分未満だけ前に戻った（自動の時計合わせなど）, then the areka shall 戻る前に扱った分と正時を送り直さず、正時の待ちも捨てない
5. If 時計が、扱い済みの時刻より 1 分以上前に戻った, then the areka shall 正時の待ちを捨て、戻った先の時刻を扱い済みの時刻に置き直し、その刻みで `OnMinuteChange` を 1 回送る（分が 0 なら要件 2 の決まりで `OnHourTimeSignal` も送る）

### Requirement 5: Reference4 とほかの Reference

**Objective:** As a ゴーストの作者, I want 3 つのイベントに放置の秒数が載ること, so that 利用者が席を外している間だけの台詞を書ける

#### Acceptance Criteria

1. The areka shall 3 つのイベントの Reference4 に、利用者がログオンしているセッションで最後に入力があってからの秒数を、1 秒未満を切り捨てた 10 進の整数で入れる【仮 M5】
2. The areka shall GET でも NOTIFY でも Reference4 を載せる
3. The areka shall 3 つのイベントの Reference0〜2 に、同じ決まりで作った値を入れる。1 つの刻みでは放置の時間を 1 回だけ読み、その刻みで送るイベントの Reference4 を同じ値にする
4. If 放置の時間を OS から読めない, then the areka shall その回の Reference4 を載せず（`0` で代えない）、Reference0〜3 を載せてイベントを送る
5. The areka shall 最後の入力からの時間だけを読み、どのキーやボタンが使われたかを読み取らない

### Requirement 6: 送る場面と送らない場面

**Objective:** As a 利用者, I want どのゴーストにも同じ決まりで時刻のイベントが届き、終了や切り替えを遅らせないこと, so that ゴーストの数や表示の形によらず同じに動く

#### Acceptance Criteria

1. While ゴーストが複数起きている, the areka shall それぞれのゴーストへ `OnMinuteChange` と `OnHourTimeSignal` を送り、正時の待ちもゴーストごとに持つ
2. While 交代モードでゴーストが隠れている, the areka shall そのゴーストへも、表示中のゴーストと同じ決まりで 2 つのイベントを送る
3. When 隠れているゴーストが 2 つのイベントに台本を返した, the areka shall `OnSecondChange` の返事と同じく順番を待って再生し、表示中のゴーストの台詞に割り込まない
4. While 起動・終了・切り替えの途中で `OnSecondChange` を送らない, the areka shall 2 つのイベントも送らず、その間に変わった分を後から送らない
5. While 終了か切り替えが台詞の終わりを待っている, the areka shall `OnHourTimeSignal` を送らず、台詞が終わったら終了か切り替えを先に進める
6. When ゴーストが終了するか、別のゴーストに切り替わった, the areka shall 正時の待ちを捨て、次のゴーストへ引き継がない
7. If 切り替えが取りやめになり、2.6・2.7・4.5 で待ちを捨てる場合に当たらない, then the areka shall 正時の待ちを続ける
8. If 選択肢の時間切れを扱ったために、ある刻みで `OnSecondChange` を送らなかった, then the areka shall その刻みで変わった分と迎えた正時を、次の刻みで扱う

### Requirement 7: 記録

**Objective:** As a areka の開発者, I want 時報が鳴らなかった理由を記録から追えること, so that 「時報が来ない」という報告を調べられる

#### Acceptance Criteria

1. When 正時の待ちに入った・待った後に送った・待ちを捨てた（終了・切り替えで捨てた場合を含む）, the areka shall 正時の時刻と、捨てたときは理由を、詳しい記録（debug）に残す
2. If 正時を飛び越して `OnHourTimeSignal` を送らなかった, then the areka shall 前の刻みと今の刻みの時刻を、詳しい記録（debug）に残す
3. When 放置の時間を読めなくなった, the areka shall 警告（warn）をゴーストごとに 1 回だけ残し、読めるようになるまでくり返さない。読めるようになった後にまた読めなくなったら、もう 1 回残す
4. The areka shall 台本が返らない `OnMinuteChange` と `OnHourTimeSignal` のために、ふだんの記録（info 以上）を増やさない

### Requirement 8: 測り・テスト・台帳

**Objective:** As a areka の開発者, I want 仮の答えを確かめてから実装し、結果をテストと台帳に残すこと, so that 推測の値を正典の振る舞いとして公開せず、後の変更で壊れたら気づける

#### Acceptance Criteria

1. When 実装を始める, the 実装の担当者 shall 送る順と時機を作る前に M1〜M5 を SSP で測り、SSP の版・手順・結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 本書の該当する要件と仮の答えの表を直す。正典の記述とも違うときは、直す前に開発者へ報告する
3. If 測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書く
4. The areka のテスト shall 本物の時計と本物の入力に頼らず、渡した時刻と放置の秒数で要件 1〜7 を確かめる
5. The areka のテスト shall 分が変わらない刻みで、`OnSecondChange` の間隔・GET と NOTIFY の別・Reference0〜3 が変更の前と同じであることを確かめる
6. When 実装が終わった, the 網羅台帳 shall `OnMinuteChange`・`OnHourTimeSignal` の行に実装済みの状態と根拠を持ち、`OnSecondChange` の行に Reference4 を載せたことを持つ
7. When 実装が終わった, the `doc/compat-architecture.md` §8 shall 正典が黙る点（重なったときの順・時計が飛んだとき・正時の待ちの期限・隠れているゴースト・放置の秒数を読めないとき）の決めと根拠を持つ

## 話し合いで決めたこと

2026-12-23 に、7 件とも推奨案で確定した。開発者が棚卸のセッションに承認を任せ、そのセッションが承認した。【仮】の印が付いた値は、SSP の測りしだいで 8.2 の決まりに従って直す。

| 番号 | 論点 | 決め | 要件 |
| --- | --- | --- | --- |
| 1 | 重なったときの順 | 時報 → 分 → 秒。先のイベントに台本が返ったら、後のイベントは NOTIFY にする。並べて再生する台本（`\![parallel]`）は除く（2026-12-30 に足した） | 3.1・3.3 |
| 2 | 「1 分ごと」の数え方 | 時計の分が変わったとき | 1.1 |
| 3 | 時計が飛んだとき | 進んだときは、着いた時刻の分が 0 のときだけ時報を送る。戻ったときは、1 分未満なら送り直さず、1 分以上なら新しい時刻から数え直す | 4.1〜4.5 |
| 4 | 正時の待ちの期限 | 同じ「時」の間（長いと 1 時間近く遅れて鳴る） | 2.6・2.7 |
| 5 | 隠れているゴーストへの時報 | 送る | 6.2・6.3 |
| 6 | 放置の秒数を読めないとき | Reference4 を載せず、警告を 1 回残す | 5.4・7.3 |
| 7 | pasta で時報が 2 回鳴る書き方 | 防がない | （Introduction） |
