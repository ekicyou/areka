# Requirements Document

## Project Description (Input)

dola のアニメの時刻（`dola::now()`＝`QueryUnbiasedInterruptTimePrecise` を読む、眠りの間を数えない 100ns 刻みの時刻）は、機械全体で同じ値になり、プロセスをまたいでアニメを同期させる土台になる。台詞と seriko の時刻は、すでにこの時計へ寄せ終わった。

残っているのは、dola の時刻で決まった締め切りで次の刻み（画面の更新）を起こす所である。刻みを起こす仕組み（wintf の `tick_wake` と `EcsWorld::decide_tick`）は締め切りを `std::time::Instant` で預かるので、dola の締め切り（吹き出しの表示の時間切れ・列の頭の知らせの時刻・文字の現れる時刻）を預ける側が、`Instant::now() + (締め切り − 刻みの時刻)` と別の時計へ写し替えている。写し替えのたびに、刻みの時刻から写し替えまでの処理の時間だけ締め切りが遅れ、眠りを挟むと 2 つの時計の差でずれる。

直した後の姿: dola の締め切りは dola の時刻のまま刻みを起こす仕組みへ渡り、刻みを起こす判定は同じ dola の時計で「今」を読む。dola の時刻を読む入口は dola の中の 1 本だけで、機械の番人がそれを守る。dola と関係ない時刻（入力・所要時間のログ・診断・プロセスの待ちなど）は今の時計のまま残す。

（`brief.md` が出発点。範囲は要件の議論で「dola のアニメの時計を統一する」ことに絞った。）

## Introduction

この spec は、dola の時刻と別の時計が出会う所をなくす。刻みを起こす仕組みが締め切りを dola の時刻で預かり、dola の締め切りを写し替えずに受け取る。dola の時刻を読む入口は `dola::now()` の 1 本に保ち、番人で守る。

dola の時刻の型と時計そのものは、先に着地した `dola-interrupt-ticks` が作った。この spec はそれを使うだけで、型と時計の中身は変えない。

この文書の語:

- **dola の時刻**＝dola の時刻の型（`TimePoint`・`TimeSpan`）で表す、`dola::now()` の物差しの時刻。
- **dola の時計**＝`dola::now()`。中で `QueryUnbiasedInterruptTimePrecise` を読む。
- **dola の締め切り**＝dola の時刻で決まる、次の刻みを起こしたい時刻（吹き出しの表示の時間切れ・列の頭の知らせの時刻・文字の現れる時刻など）。
- **刻みを起こす仕組み**＝wintf の `tick_wake`（起こしの旗と、最も早い締め切りを 1 つ預かる所）と、`EcsWorld::decide_tick`（旗と締め切りを読んで、刻みを回すか決める所）。
- **dola と関係ない呼び手**＝刻みを起こす仕組みへ締め切りを預けるが、締め切りを dola の時刻で決めていない所（ツールチップの遅れ・文字入力の見張り・wintf の examples）。
- **本番のコード**＝出荷する crate の、テストでないコード。テストのモジュール・テストのファイル・テストの支えは含まない。
- **番人**＝dola の時刻を読む入口が 1 本でなくなったら赤にする機械の検査。

## Boundary Context

- **In scope**:
  - 刻みを起こす仕組みが、締め切りを dola の時刻で預かり、dola の時計で「今」を読んで判定すること。
  - dola の締め切りを預ける所（吹き出しの表示の相・文字の現れる時刻の相）から、`Instant` への写し替えをなくすこと。
  - dola と関係ない呼び手が、刻みを起こす仕組みの口が変わった後も、今の時計のまま締め切りを預けられること。
  - dola の時刻を読む入口を 1 本に保つ番人。
  - 文書: `tech.md` の決まり。wintf の公開の口の型の変更と、examples と文書の中の例のコード。
- **Out of scope**:
  - dola の時刻の型と時計の中身（`dola-interrupt-ticks` が作った）。台詞・seriko の時計（替え終わっている）。
  - dola と関係ない時刻: 入力の時刻（ポインタ・ドラッグ・ツールチップ・文字入力の見張りの中の時計）・所要時間のログと計測・刻みの診断（`TickStart`・`tick_diag`・`transition_diag`）・終わりの待ち・メニューの問い合わせの待ち・SHIORI の待ちの予算・helper と親のあいだの問い合わせの締め切り（`GetTickCount64`）・記憶の置き場や書庫のやり直し・暦の時刻。これらは今の時計（`Instant`・`GetTickCount64`・`SystemTime` など）のまま残し、この spec の番人も止めない。
  - 刻みを起こす仕組みそのものの変更（いつ起こすかの決まり・`tick-gate-adoption`）。表示の周期の待ち（`DwmFlush` と vblank のスレッドの補い）。
  - 待ちの長さ（何秒待つか・待ちの上限）を変えること。
  - アプリの外の道具とテストだけで使う crate。
- **Adjacent expectations**:
  - `dola-interrupt-ticks` の時刻の型と `dola::now()` を、そのまま使う。足りない変換が要るときは、dola の公開の口の形を崩さずに組む。
  - `tick-gate-adoption`（`tick_wake.rs`・World の `mod.rs`）と触るファイルが重なる。同じウェーブに置かない。

## 仮定（要件の議論で確かめる）

- **仮定 A（議題 1）**: 刻みを起こす仕組みの口は 2 つにする。dola の締め切りは dola の時刻でそのまま預ける口、dola と関係ない呼び手は「今からどれだけ後か」の長さで預ける口。後者は仕組みの中で dola の時計を読んで締め切りに直すので、呼び手は自分の時計のままでよい。
- **仮定 B（議題 2）**: 番人は「`QueryUnbiasedInterruptTimePrecise`（と同じ系統の `QueryUnbiasedInterruptTime`・`QueryInterruptTime*`）を呼ぶのは dola の時計の実装の 1 か所だけ」を守る。今ある源の走査の番人（`log-capture-kit` の `*_guard_test.rs`）の形で書き、全体テストの今の段（`cargo test`）で回す。`Instant` や `GetTickCount64` は止めない。

## Requirements

### Requirement 1: dola の締め切りで刻みを起こす

**Objective:** As a dola のアニメを動かす開発者, I want dola の締め切りが写し替えなしに刻みを起こすこと, so that 文字の現れる時刻や吹き出しの時間切れが、アニメの時刻どおりの刻みで起きる

#### Acceptance Criteria

1. The 刻みを起こす仕組み shall 預かる締め切りを dola の時刻で持つ
2. When 刻みを回すか決める, the 刻みを起こす仕組み shall 「今」を dola の時計で読み、預かった締め切りと比べる
3. When dola の締め切りを預ける（吹き出しの表示の時間切れ・列の頭の知らせの時刻・文字の現れる時刻）, the 預ける所 shall dola の時刻の締め切りをそのまま渡し、`std::time::Instant` へ写し替えない
4. The 預ける所 shall 今ある待ちの上限（吹き出しの表示の相の上限・文字の現れる時刻の相の 1 時間の上限）を、付け替えの前と同じ長さで保つ
5. When 同じ旗と同じ締め切りと同じ「今」を与えた, the 刻みを回すかの判定 shall 付け替えの前と同じ判定を、dola の時刻の分解能（100ns）の上で返す
6. While 機械が眠り（スリープ・休止）を挟んだ, the 預かった締め切り shall 眠りの間を数えない（アニメの時刻と同じに、起きた後に残りの起きている時間だけ待つ）

### Requirement 2: dola と関係ない呼び手は今の時計のまま

**Objective:** As a ツールチップや入力を扱う開発者, I want 刻みを起こす仕組みの口が変わっても自分の時計を替えずに締め切りを預けられること, so that dola と関係ない所へ付け替えが広がらない

#### Acceptance Criteria

1. The 刻みを起こす仕組み shall dola と関係ない呼び手が、「今からどれだけ後に起こしたいか」の長さで締め切りを預けられる口を持つ（仮定 A）
2. The dola と関係ない呼び手（ツールチップの遅れ・文字入力の見張り・wintf の examples） shall 自分の中の時計と時刻の型を、この spec の前と同じに保つ
3. The dola と関係ない呼び手 shall 預ける待ちの長さ（ツールチップの遅れ・やり直しの間隔・文字入力の見張りの期限）を、付け替えの前と同じ値に保つ
4. When すぐに起こしたい（今の `arm_deadline(Instant::now())` に当たる）, the dola と関係ない呼び手 shall 長さ 0 で預けて、付け替えの前と同じに次の刻みを起こす

### Requirement 3: dola の時刻を読む入口は 1 本

**Objective:** As a areka の開発者, I want dola の時刻を読む入口が dola の中の 1 本だけであること, so that アニメの時刻の物差しが、プロセスの中でも機械全体でも 1 つに保たれる

#### Acceptance Criteria

1. The areka のワークスペースの本番のコード shall dola の時刻の「今」を、`dola::now()` からだけ得る
2. The areka のワークスペースの本番のコード shall `QueryUnbiasedInterruptTimePrecise` と同じ系統の時計（`QueryUnbiasedInterruptTime`・`QueryInterruptTime`・`QueryInterruptTimePrecise`）を、dola の時計の実装の 1 か所でだけ呼ぶ
3. When 本番のコードの dola の時計の実装の外に、その系統の時計の呼び出しが入った, the 番人 shall 全体テスト（`tools/test-all.ps1`）の中でそれを赤にし、ファイルと行と呼んだ関数を示す（仮定 B）
4. The 番人 shall 自分がその呼び出しを見つけられることを、自分のテストで示す（検査が壊れて黙って緑になることがない）
5. The 番人 shall テストのコードと、アプリの外の道具と、テストだけで使う crate を検査の外に置く
6. The 番人 shall `std::time::Instant`・`GetTickCount64`・`SystemTime` など、dola と関係ない時計の読み取りを止めない
7. The 番人 shall ワークスペースに別の spec が直す既存の lint の指摘が残っていても、その系統の時計の呼び出しの有無だけで赤と緑を決める

### Requirement 4: テストの決定論

**Objective:** As a テストを書く開発者, I want 刻みを起こす判定に偽の「今」を dola の時刻で差し込めること, so that 締め切りのテストが本物の時計を読まずに決定論のまま書ける

#### Acceptance Criteria

1. The 刻みを起こす仕組み shall 偽の「今」を dola の時刻で受け取る差し込み口（今の `take(now)`・`decide_tick_with` に当たるもの）を保つ
2. When テストが偽の「今」を差し込んだ, the 刻みを回すかの判定 shall 本物の時計を読まずに、差し込まれた値だけで判定する
3. The 付け替え shall 今あるテストの期待（どの時刻に何が起きるか）を、時刻の型を変える書き換えのほかに変えない
4. The 付け替え shall dola の締め切りが写し替えなしに預かられること（刻みの時刻から預けるまでの処理の時間で締め切りが遅れないこと）を、偽の時刻を差し込むテストで示す

### Requirement 5: 文書と公開の口

**Objective:** As a areka と wintf を使う開発者, I want 決まりと口の変更が文書と例に残ること, so that 後から入る開発者とエージェントが、dola の締め切りの渡し方と時計の入口を知れる

#### Acceptance Criteria

1. The `tech.md` shall dola の時刻は `dola::now()` からだけ読む決まりと、番人の置き場と、刻みを起こす仕組みが締め切りを dola の時刻で預かることを書く
2. The `tech.md` shall dola と関係ない時刻は今の時計のままでよいことを書く
3. The 付け替え shall 公開の crate（`wintf`）の刻みを起こす仕組みの公開の口（締め切りを預ける口・判定の口・差し込み口）を dola の時刻の型にそろえ、`std::time::Instant` を公開の口に残さない
4. The 付け替え shall `wintf` の examples と、文書の中の例のコードを、新しい口へ直す
5. The 付け替え shall 1 ファイル 1,000 行の番人を赤にしない
