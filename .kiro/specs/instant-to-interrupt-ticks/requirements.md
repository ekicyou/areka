# Requirements Document

## Project Description (Input)

困っているのは、areka と wintf の本番のコードを書く開発者と、アニメの時刻と同じ物差しで締め切りや入力の時刻を比べたい使い手（刻みを起こす仕組み・入力・吹き出しの表示・SHIORI の helper との問い合わせ）である。

アニメの時刻（dola）と台詞の時刻（ghost・kanade・seriko）は、`dola::now()`（`QueryUnbiasedInterruptTimePrecise`＝眠りの間を数えない 100ns 刻みの時刻）へ寄せ終わった。けれども、ほかの「今」はまだ別の時計で読まれている。刻みを起こす締め切り・入力の時刻・吹き出しの表示の締め切り・終わりの待ちなどは `std::time::Instant`（中身は QPC）で、SHIORI の helper と親のあいだの問い合わせの締め切りは `GetTickCount64` で読んでいる。これらはアニメの時刻と同じ物差しで比べられない。「今」を読む関数を絞る機械の番人も無いので、新しいコードが `Instant::now()` を足せば、黙って 2 つ目の時計が増える。

直した後の姿: 本番のコードで「今」を読む所は `dola::now()` の時計だけになり、締め切り・入力の時刻・所要時間が同じ物差しで、アニメの時刻と直接比べられる。プロセスをまたぐ問い合わせの締め切りも、helper と親の両側で同じ時計を読む。機械の番人が、本番のコードに別の時計が入るのを全体テストで赤にして止め、暦の時刻が要る所だけを名指しで許す。待ちの振る舞い（いつ起きるか・何秒待つか）は変えず、時計だけを替える。

（`brief.md` が正本。「時刻の土台」の 3 本の 3 本目。）

## Introduction

この spec は、本番のコードで「今」を読む所を、dola の時計（`QueryUnbiasedInterruptTimePrecise`）1 本へ寄せる。締め切りの型を dola の時刻の型へ付け替え、所要時間の計測とプロセスをまたぐ締め切りも同じ時計で読む。そのうえで、別の時計が本番のコードへ戻らないよう、機械の番人を置く。

dola の時刻の型と時計そのものは、先に着地した `dola-interrupt-ticks` が作った。この spec はそれを使うだけで、型と時計の中身は変えない。

この文書の語:

- **「今」を読む**＝時計の現在の値を取り出すこと（`Instant::now()`・`Instant::elapsed()`・`SystemTime::now()`・`GetTickCount64()` など。`elapsed` も中で「今」を読む）。
- **dola の時計**＝`dola::now()`。眠り（スリープ・休止）の間は進まない、機械全体で同じ値の 100ns 刻みの時刻。
- **別の時計**＝dola の時計のほかに「今」を読む口。
- **締め切り**＝その時刻を過ぎたら何かをする（刻みを起こす・待ちを打ち切る・問い合わせを捨てる）と決めた時刻。
- **所要時間**＝ある処理にかかった長さを、ログ・診断・計測に出す値。
- **暦の時刻**＝人の暦の日時（ログの日時・作業フォルダの名前・ファイルの更新日時との比べ）。
- **本番のコード**＝出荷する crate の、テストでないコード。テストのモジュール（`#[cfg(test)]`）・テストのファイル（`*_tests.rs`・`tests/`）・テストの支え（`test-support` の機能や `cfg(test)` の下だけで開くもの）は含まない。
- **番人**＝本番のコードに別の時計が入ったら赤にする機械の検査。
- **許す所の一覧**＝番人が名指しで通す、別の時計を読む所と、その理由。
- **helper**＝32bit などの SHIORI を読む別のプロセス（`areka-shiori-host`・x64・arm64・i686 の 3 つで建てる）。**親**＝helper を起こす areka 本体の側（`areka-shiori-client`）。

## Boundary Context

- **In scope**:
  - 本番のコードの「今」の読み取りを、dola の時計へ付け替えること。対象は、着手のときに数え直す一覧（今の見込みは、wintf・`areka-runtime`・`areka-session`・本体（`areka`）・`areka-input`・`areka-emo-present`・`areka-kanade`・`areka-sylphya`・`areka-nar`・`areka-user-data`・`areka-shiori-client`・`areka-shiori-host`・`areka-shiori-host-ipc`）。
  - 締め切りの型を、dola の時刻の型へ付け替えること。待つ API（スリープ・待ち可能な関数・時間切れのある送信）へ渡す所でだけ、長さへ変えること。
  - 入力の時刻（ポインタ・ドラッグ・ツールチップ・文字入力の見張り）を、dola の時計で読むこと。
  - 所要時間の計測（ログ・診断・計測の値）を、dola の時計で読むこと（仮定 A。議題 1）。
  - helper と親のあいだの問い合わせの締め切りを、両側とも dola の時計で読むこと（仮定 B。議題 2）。
  - 番人と、許す所の一覧。
  - 文書: `tech.md` の「時計は 1 本」の決まり・番人・許す所の一覧の置き場。
- **Out of scope**:
  - dola の時刻の型と時計の中身（`dola-interrupt-ticks` が作った）。ghost の刻み・kanade の台詞の刻み・seriko の時計（替え終わっている）。
  - 暦の時刻を読む所（`GetLocalTime`・tracing の日時・作業フォルダの名前・ファイルの更新日時との比べ）。番人は名指しで許す。
  - 刻みを起こす仕組みそのものの変更（`tick-gate-adoption`）。表示の周期の待ち（`DwmFlush`）。
  - 待ちの長さ（何秒待つか・刻みの周期）を変えること。
  - アプリの外の道具（`tools/` の下・`perf-*`・`areka-impl-watch`）と、テストだけで使う crate（`real-run-kit`）と、テストのコード。
  - 別のプロセスで実際に同期してアニメを再生すること。
- **Adjacent expectations**:
  - `dola-interrupt-ticks` の時刻の型（時刻・長さ・符号つきの差）と `dola::now()` を、そのまま使う。足りない変換が要るときは、dola の公開の口の形を崩さずに使う側で組む。
  - `tick-gate-adoption`・`background-result-tick-wake`・`multi-ghost-runtime`・`shiori4-com-retire`・`windows-rs-migration` とは触るファイルが重なる。同じウェーブに置かない（順は棚卸で決める）。
  - helper と親は、同じビルドから一緒に配る（helper は `areka.exe` の隣に写す）。この spec は、違うビルドの helper と親を組み合わせて動かすことを約束しない。

## 仮定（要件の議論で確かめる）

brief が決めていない所は、次の仮定で書いた。要件の議論で覆してよい。

- **仮定 A（議題 1）**: 所要時間の計測とログも dola の時計へ寄せる。眠りを挟んだ区間からは眠りの分が消える（計測としてはむしろ正しい）。
- **仮定 B（議題 2）**: helper と親のあいだの問い合わせの締め切りは、`GetTickCount64` を許す所の一覧に載せず、helper（x64・arm64・i686）と親の両側を dola の時計へ一緒に替える。眠りを挟んだ問い合わせは、起きている時間だけで時間切れを数える。
- **仮定 C**: 締め切りが眠りを挟んだとき、眠りの間を数えない（dola の時計の性質）。今の `Instant`（QPC）は眠りの間も進む見込みなので、眠りを挟む待ちだけは、起きた後の残りの待ちが長くなる。これを「待ちの振る舞いを変えない」の外の、時計の性質の違いとして受け入れる。
- **仮定 D（議題 3）**: helper の側と最下層の crate（`areka-sylphya`・`areka-shiori-host-ipc` など）が時刻の型と時計を得る形（dola をそのまま引くか、時刻の型と時計だけを小さい crate へ分けるか）は設計で決める。要件は「時刻と関わらない依存を新しく引き込まない」だけを約束する。
- **仮定 E**: 許す所の一覧は暦の時刻だけにする。テストの待ちの部品（`areka-runtime` の `spine_wait`）は `cfg(any(test, feature = "test-support"))` の下だけで開き、本番の呼び手も無いので、本番のコードでない。番人の外に置き、時計も替えない（テストの待ちの上限はアプリの時刻ではない）。
- **仮定 F（議題 4）**: 番人は全体テスト（`tools/test-all.ps1`）の中で赤にする。今の全体テストは clippy を回さず、ワークスペースの clippy は別の spec（`clippy-199-lints`）が直す既存の指摘で赤のままなので、brief が推した clippy の `disallowed_methods` をそのまま門にはできない。番人の形（clippy の `disallowed_methods` を別の段で絞って回すか、今ある源の走査の番人〔`log-capture-kit` の `*_guard_test.rs`〕の型で書くか）は設計で決める。要件は、全体テストで赤になることと、検査の自己証明（要件 7 の 6）だけを約束する。

## Requirements

### Requirement 1: 本番のコードの「今」は dola の時計だけ

**Objective:** As a areka の開発者, I want 本番のコードが「今」を dola の時計だけから読むこと, so that 締め切り・入力の時刻・所要時間を、アニメの時刻と同じ物差しで直接比べられる

#### Acceptance Criteria

1. The areka のワークスペースの本番のコード shall 「今」を、dola の時計（`dola::now()`）からだけ読む（暦の時刻の所と、要件 6 の許す所の一覧に載る所を除く）
2. The areka のワークスペースの本番のコード shall 「今」を読んだ値と、その値から作る締め切りを、dola の時刻の型で持つ
3. The areka のワークスペースの本番のコード shall 新しい時計（dola の時計でも別の時計でもない、3 つ目の時計）を作らない
4. When 付け替えが終わった, the areka のワークスペース shall 本番のコードに `std::time::Instant` で「今」を読む所と、それを締め切りや時刻として持つ型（欄・引数・戻り値）を残さない
5. The areka のワークスペース shall 付け替えのために新しい外の crate を足さない

### Requirement 2: 締め切りの付け替えと、待ちの振る舞いを変えないこと

**Objective:** As a areka の使い手, I want 時計を替えても、刻み・待ち・時間切れがいつ起きるかが変わらないこと, so that 時計の付け替えで目に見える振る舞いが崩れない

#### Acceptance Criteria

1. The areka のワークスペースの本番のコード shall 締め切り（刻みを起こす締め切り・吹き出しの表示の締め切り・文字の層の次の刻みの予約・ツールチップの遅れ・メニューの問い合わせの待ち・終わりの待ちの予算・SHIORI の待ちの予算・記憶の置き場の読み書きのやり直し・書庫の名前の付け替えのやり直し・helper の起動の待ち）を、dola の時刻の型で持つ
2. When 締め切りまでの長さを待つ API（スリープ・待ち可能な関数・時間切れのある送信）へ渡す, the areka のワークスペースの本番のコード shall dola の時刻の型の締め切りと「今」の差から長さを作り、その所でだけ標準の長さの型へ変える
3. The areka のワークスペースの本番のコード shall 待ちの長さ（何ミリ秒待つか）・刻みの周期・時間切れの長さを、付け替えの前と同じ値に保つ
4. When 同じ締め切りと同じ「今」の値を与えた, the 刻みを起こす判定 shall 付け替えの前と同じ判定（起こす・起こさない・次に起きる時刻）を、dola の時刻の分解能（100ns）の上で返す
5. While 機械が眠り（スリープ・休止）を挟んだ, the 締め切り shall 眠りの間を数えない（dola の時計の性質どおり。眠りの前に始めた待ちは、起きた後に、残りの起きている時間だけ待つ）（仮定 C）
6. The 表示の周期の待ち（`DwmFlush`） shall この spec の前と同じに保つ

### Requirement 3: 入力の時刻

**Objective:** As a 入力を扱う開発者, I want ポインタ・ドラッグ・ツールチップ・文字入力の時刻が dola の時計で読まれること, so that 入力の時刻をアニメの時刻と同じ物差しで比べられる

#### Acceptance Criteria

1. When ポインタ・ドラッグ・ツールチップのホバー・文字入力の出来事を受けた, the areka のワークスペースの本番のコード shall その出来事の時刻を dola の時計で読み、dola の時刻の型で持つ
2. The 入力の時刻 shall アニメの時刻と引き算して、その間の長さを得られる
3. The 入力を扱う所 shall ドラッグの判定（始まりからの長さ）・ツールチップの遅れ（ホバーからの長さ）・文字入力の見張りの締め切りを、付け替えの前と同じ長さの決まりで判定する
4. Where 入力の時刻をテストで差し込む口がある, the 入力を扱う所 shall テストが偽の時刻を dola の時刻の型で差し込める口を保つ
5. The 文字入力の見張り shall 締め切りを、出来事の時刻と同じ時計の値から作る（差し込まれた時計の値と、別に読んだ「今」を足し合わせない）

### Requirement 4: 所要時間の計測とログ

**Objective:** As a ログと計測を読む開発者, I want 所要時間も dola の時計で測ること, so that 計測と診断の値も、締め切りやアニメの時刻と同じ物差しにそろう

#### Acceptance Criteria

1. The areka のワークスペースの本番のコード shall ログ・診断・計測に出す所要時間（刻みの所要時間・切り替えの所要時間・取り込みの所要時間・MCP の書き出しの所要時間・表示の段の所要時間・スレッドの計測の経過・終わりの待ちの所要時間・利用者のデータの写しの所要時間など）を、dola の時計で測る（仮定 A）
2. The 所要時間を出すログ shall 欄の名前と単位（ミリ秒・マイクロ秒）を、付け替えの前と同じに保つ
3. When 所要時間を 100ns の値からミリ秒やマイクロ秒へ変える, the 所要時間を出すログ shall 付け替えの前と同じ切り捨ての決まりで変える
4. While 計測の区間が機械の眠りを挟んだ, the 所要時間 shall 眠りの間を数えない
5. The 所要時間を出すログ shall ログの行の並び（どの行がいつ出るか）を、付け替えの前と同じに保つ

### Requirement 5: helper と親のあいだの問い合わせの締め切り

**Objective:** As a SHIORI の helper を動かす開発者, I want プロセスをまたいで運ぶ問い合わせの締め切りも dola の時計で読むこと, so that 本番のコードの時計が 1 本になり、helper と親が同じ物差しで締め切りを比べる

#### Acceptance Criteria

1. The helper（x64・arm64・i686 の全部） shall 問い合わせの締め切りを、dola の時計の値から作る（仮定 B）
2. The 親 shall helper から受けた問い合わせの締め切りを、dola の時計で読んだ「今」と比べる
3. The helper と親 shall 締め切りを、両側で同じ物差し（dola の時計の 100ns 刻み）の値として運ぶ。片側だけを替えた状態を作らない
4. When 問い合わせの締め切りが過ぎてから届いた, the 親 shall 付け替えの前と同じに、その問い合わせを捨ててログに残す（遅れの欄の名前と単位〔ミリ秒〕は今のまま）
5. When 答えを作り終えた時点で締め切りが過ぎていた, the 親 shall 付け替えの前と同じに、遅れた答えを返さない
6. The 問い合わせの時間切れの長さと、締め切りから引く余裕の長さ shall 付け替えの前と同じ値に保つ
7. The helper（i686 を含む） shall dola の時計を、x64・arm64 と同じ時計（`QueryUnbiasedInterruptTimePrecise`）から読む
8. The helper の側の crate と、最下層の crate（`areka-sylphya` など） shall 時刻の型と時計を得るために、時刻と関わらない依存（アニメの補間・乱数・直列化など）を新しく引き込まない（仮定 D。議題 3）

### Requirement 6: 暦の時刻と、許す所の一覧

**Objective:** As a areka の開発者, I want 暦の時刻が要る所だけを名指しで許すこと, so that ログの日時や作業フォルダの名前は今のまま動き、それ以外に別の時計が入らない

#### Acceptance Criteria

1. The areka のワークスペースの本番のコード shall 暦の時刻が要る所（ログの日時・ログの履歴の現地の日時・作業フォルダの名前・取り寄せの作業の名前・ファイルの更新日時からの経過）でだけ、暦の時計を読む
2. The 許す所の一覧 shall 許す所の 1 つずつに、読む時計と、許す理由（暦の時刻が要る、など）を書く
3. The 許す所の一覧 shall 暦の時刻のほかの理由で別の時計を許す所を持たない（仮定 E）
4. The 許す所の一覧に載る所 shall 読んだ暦の時刻を、人の日時のためだけに使い、締め切りや所要時間に使わない

### Requirement 7: 別の時計を止める番人

**Objective:** As a areka の開発者, I want 本番のコードに別の時計が入ったら機械が赤で止めること, so that 新しいコードが黙って 2 つ目の時計を増やせない

#### Acceptance Criteria

1. When 本番のコードに、許す所の一覧に無い別の時計の読み取り（`Instant::now`・`Instant::elapsed`・`SystemTime::now`・`SystemTime::elapsed`・`GetTickCount64`・`GetTickCount`・`QueryPerformanceCounter`・`QueryInterruptTime`・暦の時計の `GetLocalTime`・`GetSystemTime*` など）が入った, the 番人 shall 全体テスト（`tools/test-all.ps1`）の中でそれを赤にし、ファイルと行と読んだ口を示す
2. The 番人 shall テストのコードと、アプリの外の道具と、テストだけで使う crate を検査の外に置く
3. The 番人 shall 許す所の一覧に載る所を、名指しで通す
4. The 番人 shall dola の時計そのものの実装（`QueryUnbiasedInterruptTimePrecise` を読む唯一の所）を、別の時計として扱わない（許す所の一覧にも載せない）
5. If 許す所の一覧に載る所が、もう別の時計を読んでいない, then the 番人 shall それを赤にし、一覧の古い行を示す
6. The 番人 shall 自分が別の時計を見つけられることを、自分のテストで示す（一覧から 1 行外すと、ちょうどその 1 か所を赤にする、など）。検査が壊れて黙って緑になることがない
7. The 番人 shall 名前を付け替えた輸入（`use … as …`）や、関数を呼ばずに値として渡す形（`Instant::now` をクロージャの代わりに渡すなど）も見つける
8. The 番人 shall 待つ API に渡す長さ（`WaitForSingleObject` のミリ秒・`SendMessageTimeoutW` の時間切れ・スリープの長さなど）を、「今」の読み取りとして扱わない
9. The 番人 shall ワークスペースに別の spec が直す既存の lint の指摘が残っていても、別の時計の有無だけで赤と緑を決める（議題 4）

### Requirement 8: テストの決定論

**Objective:** As a テストを書く開発者, I want テストが偽の時刻を今までどおり差し込めること, so that 時計を替えても、締め切りと入力の時刻のテストが決定論のまま書ける

#### Acceptance Criteria

1. The 刻みを起こす判定・刻みの締め切りの受け渡し・記憶の置き場のやり直しの時計・入力の時計の差し込み口 shall 偽の「今」を dola の時刻の型で受け取る形にする
2. When テストが偽の「今」を差し込んだ, the 締め切りを判定する所 shall 本物の時計を読まずに、差し込まれた値だけで判定する
3. The 付け替え shall 今あるテストの期待（どの時刻に何が起きるか）を、時刻の型を変える書き換えのほかに変えない
4. The 付け替え shall 要件 2 の 4・要件 4 の 3・要件 5 の 4 と 5 の振る舞いを、偽の時刻を差し込むテストで示す

### Requirement 9: 文書と、作りの決まり

**Objective:** As a areka の開発者, I want 時計を 1 本にする決まりが文書に残ること, so that 後から入る開発者とエージェントが、どの時計を読めばよいかと、番人と許す所の一覧の置き場を知れる

#### Acceptance Criteria

1. The `tech.md` shall 本番のコードの「今」は dola の時計だけから読む決まりと、番人と許す所の一覧の置き場と、暦の時刻だけを名指しで許す決まりを書く
2. The `tech.md` shall dola を本番の依存で引く crate の一覧を、付け替えの後の姿に合わせる
3. The 付け替え shall 1 ファイル 1,000 行の番人を赤にしない（上限の近いファイルへ足す分は、別のファイルへ出す）
4. The 付け替え shall 公開の crate（`wintf`）の公開の口のうち、時刻を運ぶもの（刻みの締め切りの受け渡し・刻みの判定・刻みの診断・ドラッグの出来事の時刻など）を dola の時刻の型にそろえ、`std::time::Instant` を公開の口に残さない。`wintf` の examples と文書の中の例のコードも、同じ型へ直す
