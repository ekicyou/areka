# Requirements Document

> 現状の記述は `brief.md` と `.kiro/specs/completed/idle-memory-growth/results/record.md`（7.3・7.5 の節、`heap-4` の節）による。コードの位置と数は、設計・実装の着手時に今の `main` で引き直すこと。
>
> 区分 B（バグ）。v0.2.0 の最優先（リリースの前に必ず終える）。ウェーブ C36 の ①。`windows-rs-migration` より前に着地させる。

## Project Description (Input)

- **誰が困っているか**:
  - areka にゴーストを出したまま、何時間も何日も常駐させておく利用者。待機でメモリの底が伸び続けるなら、常駐するデスクトップマスコットとして機械の資源を食い続ける。
  - 伸びの元を直す開発者。確保の回数を割合で減らしても伸びが止まらず、何が伸びを生むのかを追う手段が無い。
- **いま何が起きているか**:
  - 待機の areka では、生きている物の量が増えないのに、プロセスのヒープが確定した領域（Extents）が段を踏んで広がり続け、private の底が伸び続ける。
  - `idle-memory-growth` で bevy の除去の記録の溜まりを直し、待機の毎フレームの確保の上位を減らした。確保の回数は 20 分あたり 6,411,625 回から 3,859,707 回へ約 4 割減った。それでも Extents は 20 分で 92 → 1,264 KB と広がり、直す前（`heap-3`・140 → 676 KB）より小さくならなかった。
  - 1 時間の走り `hour-after-3`: 後半の傾き 0.0075 MB/分（上限 0.010 未満）、末尾と中間の窓の差 0.470 MB（上限 0.300 超え）で、判定は `rising`。
  - ヒープの記録 `heap-4`: 窓の中で確保して生きている塊は 1.1〜1.4 MB に留まる。Extents は 4 分目（524 KB）・8 分目（800 KB）・12 分目（908 KB）・20 分目（1,264 KB）と段で広がる。
  - どの確保がどの番地に残って新しい領域の確定を呼ぶのかは、まだ追えていない。今のヒープの記録の集計（xperf の `-a heap`）は、広がりを経路に分けない。
- **何を変えるか**:
  - ヒープの記録から番地の地図を時刻順に組み直し、Extents の段ごとに、新しく確定した領域に残る塊とその経路・寿命を挙げる道具を作る。
  - テストの中で確保を数える仕掛けを作り、系の 1 刻みの確保の数を決定論で測れるようにする。
  - 段の原因を確保の番地と寿命で説明し、局所の数を減らす手当てではなく作りで取り除く。待機の毎フレームの経路は確保をしない作りにし、決定論テストで固定する。
  - 直した後は、ヒープの記録で段が消えたことを、1 時間の走りで `mem verdict` が `settled` になることを確かめる。

## Introduction

この spec は、待機の areka のプロセスのヒープが段を踏んで広がり、private の底が伸び続ける件の原因を突き止め、作りで取り除く。

完了の根拠は「Extents の段の原因が取り除かれたこと」である。確保の回数を割合で減らしたことは、完了の根拠にしない（`idle-memory-growth` で回数を約 4 割減らしても段は消えなかった）。

この文書の語:

- **待機**: areka にゴーストを出したまま利用者の操作が無い状態。ゴーストは一定の間隔でトークし（emo2 は 20 分に約 57 回）、SERIKO のアニメが回り続ける。
- **Extents**: プロセスのヒープが確定した領域の大きさ。ヒープの記録の窓の中で新たに確定した分を数える。
- **段**: ヒープの記録の時間の並びで、Extents が短い間にまとまって増えた所。
- **1 刻み**: 毎フレームの系の 1 回の実行（tick）。
- **ヒープの記録**: `tools/perf/heap-trace.ps1 -Broker` が仲介役（`heap-trace-broker-install.ps1` で登録したタスク）を通して昇格なしで取る、ヒープの確保・解放の出来事の記録。出来事は番地・大きさ・呼び出しの経路を含む。
- **1 時間の走り**: 待機の areka を 1 時間動かし、`tools/perf/idle-breakdown.py` の `mem` の行が `mem verdict` を出す走り。

## Boundary Context

- **In scope**:
  - ヒープの記録から Extents の広がりを経路と寿命に分ける道具（`tools/perf` の下）
  - テストのバイナリの中だけで確保を数える仕掛け
  - Extents の段の原因の特定と、その原因を作りで取り除く直し
  - 待機の毎フレームの経路を確保なしにする設計と実装（候補: seriko のループの刻み、文字の描画の毎フレームの経路、wintf の毎フレームの系〔描画の木の更新・当たり判定・入力の段〕、dola の合図の配り。どれを触るかは原因の特定と設計の段で決める）
  - 確保の数を固定する決定論テスト
  - 直しの前後のヒープの記録と 1 時間の走り
- **Out of scope**:
  - OS のヒープの設定（LFH・ヒープの種類の切り替え）で広がりを隠す手当て
  - 本番の実行体の確保の仕組み（本番の `#[global_allocator]`）を差し替えて広がりを隠す手当て
  - 上限のある集まり: MCP の記録の履歴（`log-history-byte-cap` が持つ）と字の幅の控え（`dwrite-metrics-cache-cap` が持つ）
  - 待機の CPU の改善そのもの（性能改善のループが持つ）。ただし確保を減らした結果として CPU が下がるのは構わない
  - GPU のドライバの確保（areka の外）
- **Adjacent expectations**:
  - 上流 `idle-memory-growth`（着地済み）の道具 `heap-trace.ps1 -Broker` と `idle-breakdown.py` の `mem` の行を使う。`mem verdict` の判定の式と上限（後半の傾き 0.010 MB/分・差 0.300 MB）は変えない。
  - 同じウェーブ C36 の約束を守る。MCP の記録の履歴のファイル（`log-history-byte-cap` の持ち場）と字の幅の控えのファイル（`dwrite-metrics-cache-cap` の持ち場）に触らない。割り込みの 3 本の持ち場（kanade・`areka-ghost`・`consumer_ledger.rs`・`areka-mcp`・`areka-input`・`areka-session` の `roots/`・`boot_resolve.rs`）にも触らない。設計がそれらのファイルを要るなら、この spec を優先し、持ち場の spec と伝言で順を合わせる（割り込みの側が譲る）。`Cargo.lock` に触らない（数える仕掛けは依存を足さない）。
  - 次のウェーブの `windows-rs-migration` より前に着地する。

## Requirements

### Requirement 1: Extents の広がりを経路と寿命に分ける道具

**Objective:** As a 伸びの元を直す開発者, I want ヒープの記録から Extents の段ごとに、新しく確定した領域に残る塊とその経路・寿命を挙げる道具, so that 何が段を生むのかを集計の推測ではなく番地の事実で説明できる

#### Acceptance Criteria

1. When 開発者がヒープの記録を道具に渡したとき, the ヒープの記録を読む道具 shall ヒープの番地の地図（どの番地の領域が確定し、どの番地にどの塊が確保され、いつ解放されたか）を記録の時刻順に組み直す。
2. When 組み直した地図の中で Extents が増えた時点があるとき, the ヒープの記録を読む道具 shall その時点ごとに、新しく確定した領域の番地と大きさ、その領域に置かれた塊の大きさ・確保した呼び出しの経路・確保の時刻・解放の時刻（窓の終わりまで生きていれば生きていること）を挙げる。
3. When Extents が増えた時点を挙げたとき, the ヒープの記録を読む道具 shall 新しく確定した領域ごとに、窓の終わりまで生きていて領域を返せなくしている塊を、経路ごとの数と大きさの合計にまとめて出す。
4. The ヒープの記録を読む道具 shall 窓の全体の Extents の時間の並びと、窓の終わりに生きている塊の合計を、既存の `heap-extents.txt` と同じ時刻の区切りでも出し、`idle-memory-growth` の `heap-3`・`heap-4` の数と比べられるようにする。
5. If 渡された記録に番地の地図を組むのに要る出来事（領域の確定・返却、塊の確保・解放、呼び出しの経路）が欠けている、または失った buffer・失った event が 0 でないとき, the ヒープの記録を読む道具 shall 欠けている出来事の種類と失った数を挙げて失敗として終わり、黙って部分の結果を出さない。
6. The ヒープの記録を読む道具 shall 端末へは ASCII の数行の要約だけを出し、詳しい一覧はファイルへ書く。
7. The ヒープの記録を読む道具 shall 既知の小さな記録（段のある記録と段の無い記録）で期待の出力をそのまま再現する自己較正を持ち、全体テストの段で回る。

### Requirement 2: テストの中で確保を数える仕掛け

**Objective:** As a 伸びの元を直す開発者, I want 系の 1 刻みで起きた確保の数を決定論で数える仕掛け, so that 毎フレームの経路が確保をしないことを実機の走りに頼らずテストで言い切れる

#### Acceptance Criteria

1. The 確保を数える仕掛け shall テストのバイナリの中だけに置き、本番の実行体の確保の仕組みを変えない。置き場（lib のテストのバイナリか、数える専用の `tests/*.rs` か）は設計で決める。
2. When テストが数える区間を開いて閉じたとき, the 確保を数える仕掛け shall その区間に、測る対象のスレッドで起きた確保の回数と大きさの合計を返す。
3. While 数える区間が開いていないとき, the 確保を数える仕掛け shall 確保を数えに入れず、確保をそのまま `System` へ渡して振る舞いを変えない。
4. If 測る対象でないスレッド（テストの枠組みの走らせ役など）で確保が起きたとき, the 確保を数える仕掛け shall それを測る対象の数に入れない。
5. The 確保を数える仕掛け shall 依存の線を足さず（新しいクレートも、既存のクレートへの dev 依存の線も足さない）、`Cargo.lock` のバイトを変えない。
6. The 確保を数える仕掛け shall 同じ入力で何度回しても同じ数を返す（数える区間の外の揺れを数に入れない）。
7. The 確保を数える仕掛け shall ほかの既存のテストの結果を変えない。

### Requirement 3: Extents の段の原因の特定

**Objective:** As a 伸びの元を直す開発者, I want Extents の段がなぜ起きるかを確保の番地と寿命で説明した記録, so that 直す所を推測ではなく根拠で決められる

#### Acceptance Criteria

1. When 直しの前の実行体でヒープの記録を取ったとき, the idle-alloc-churn の調べ shall Requirement 1 の道具で、記録の窓の中の Extents の段ごとに、段の直前に確定した領域へどの経路の・どの大きさの・どれだけ生きる塊が置かれ、それが領域を返せなくしているかを記録に書く。
2. The idle-alloc-churn の調べ shall brief の手がかり 2 つ（短命の確保の嵐の中に長く生きる塊が混ざって領域を返せなくなる形か、大きさの違う確保が高水位を押し上げる形か）について、それぞれ当たったか外れたかを番地の事実で書く。どちらでもない形なら、その形を書く。
3. The idle-alloc-churn の調べ shall 段を生む塊の経路ごとに、次の 3 つのどれかに分けて書く: areka 自身の確保の経路／areka が呼ぶ外の部品（`DwmFlush` の中の `dwmapi.dll`・D2D・DWrite など）の中の確保の経路／外の部品が自分のスレッドで行う確保の経路（GPU のドライバのスレッドなど）。
4. If 段の原因が外の部品が自分のスレッドで行う確保だけにあると番地の事実で分かったとき, the idle-alloc-churn の調べ shall その根拠を記録に書いて開発者に報告し、閉じ方を開発者に委ねる。OS のヒープの設定や本番の確保の仕組みの差し替えで隠す手当ては提案しない。
5. The idle-alloc-churn の調べ shall 調べの記録を spec の `results/` の下に、走りの名前・実行体・窓・失った buffer と event の数とともに残す。
6. The idle-alloc-churn の調べ shall 直しの前の基準のヒープの記録を、今の `main` の実行体（`heap-4` の後に入った直し〔seriko の下ごしらえの積み場・描画の木の更新の作業の積み場・入力の段の `QueryState` の持ち越し・`PatternState` の共有〕を含む）で取り直し、`heap-4` の数を基準に使わない。

### Requirement 4: 段の原因を作りで取り除く

**Objective:** As a areka を常駐させておく利用者, I want 待機で areka のメモリの底が伸びないこと, so that 何時間も何日も常駐させても機械の資源を食い続けない

#### Acceptance Criteria

1. When Requirement 3 で段の原因が areka 自身の確保の経路、または areka が呼ぶ外の部品の中の確保の経路にあると分かったとき, the areka shall その原因を、局所の確保の回数を減らす手当てではなく、作りで取り除く（例: 長く生きる物は確保の時と場所を短命の確保から分ける、読むだけの情報は写さずに共有する）。areka が呼ぶ外の部品の中の確保が原因なら、呼ぶ回数・呼び方・待ち方を作りで変えることも「作りで取り除く」に含める（Requirement 6 のアニメの時刻を変えない範囲で）。
2. While 待機が続いているとき, the areka shall 直しの後のヒープの記録の窓の中で、Requirement 3 で特定した原因による Extents の段を起こさない。「段が消えた」とは、ヒープの記録の窓（今と同じく定常の始まりから 10 分後に始まる 20 分の窓。窓の前の 10 分を温まりとする）の中で、Requirement 1 の道具が areka 自身の確保または areka が呼ぶ外の部品の中の確保に帰す段が 0 であることをいう。
3. When 直しの後の実行体で 1 時間の走りを回したとき, the areka shall `mem verdict` を `settled` にする（判定の式と上限は `idle-memory-growth` のまま変えない）。
4. If 直しの後の 1 時間の走りの `mem verdict` が `rising` のとき, the idle-alloc-churn の作業 shall Requirement 1 の道具で残る段を追い、原因を当てて直す繰り返しを続ける。
5. If 1 時間の走りの `mem verdict` が `inconclusive` のとき, the idle-alloc-churn の作業 shall その走りを判定に使わず、理由を記録して走り直す。
6. The idle-alloc-churn の作業 shall 完了の根拠を「Extents の段の原因が取り除かれたこと（直しの前後のヒープの記録の比べ）」と「1 時間の走りの `settled`」に置き、確保の回数を割合で減らしたことを完了の根拠にしない。

### Requirement 5: 待機の毎フレームの経路を確保なしにする

**Objective:** As a 伸びの元を直す開発者, I want 待機の毎フレームの経路が確保をしない作りと、それを固定するテスト, so that ヒープを揺らす確保の繰り返しそのものが無くなり、後の変更で戻ってもテストで気付ける

#### Acceptance Criteria

1. While 待機でトークを表示していないとき, the areka shall 温まりの後の毎フレームの経路で、1 刻みあたりの Rust の確保の数を 0 にする。数えるのは待機の毎フレームの経路に乗る areka のスレッド（UI のスレッド・seriko のアクター・刻みを送るスレッド・vblank のスレッド）の確保で、刻みを運ぶ通り道の確保も含める。これは SERIKO のアニメのコマが進む刻みと、コマが進まない刻みの両方に当てはまる。温まりとは、決定論テストの検体（emo2 の本物の定義と本番の種を含む）の同じ時間の並びを 1 回まるごと回すことをいい、2 回目の同じ並びのすべての刻みを数える。
2. While 前のフレームから表示に関わる状態が何も変わっていないとき, the areka shall そのフレームで描画の木の更新と描く呼び出しの仕事をしない。これは次を含む: 描画の木が変わらないフレームでは木の巡りと昇格の判定をしない／文字の面の控えが当たったフレームでは作業の入れ物や引くための鍵を作らない／seriko は出すコマの無い刻みで早く抜ける。tick の門の心拍で回る刻みも同じに扱う（門そのものは変えない）。
3. The areka shall 毎フレームの経路で、刻みの間に変わらない情報（アニメの定義・パターンの表・鍵など）を刻みごとに深く写さない。
4. The idle-alloc-churn の作業 shall Requirement 5.1 の 0 を、Requirement 2 の仕掛けで系の 1 刻みの確保の数を数える決定論テストで固定する。テストは「温まりの後の刻みの確保の数が 0 であること」を数の 0 として明示に書く。
5. The idle-alloc-churn の作業 shall Requirement 5.4 のテストに、確保を 1 つ足すと赤になることの較正（摂動）を持たせ、テストが空で通らないことを示す。
6. While 待機でトークを表示しているとき, the areka shall すでに組み上がった文字の表示を進める毎フレームの経路で、1 刻みあたりの確保の数を 0 にする。（仮定: トークの台本が届いた時の処理〔イベントの処理・台本の解釈・文字の組み上げ〕は確保してよい。ただしトークの終わりに返すか、上限のある所に置く。→ OPEN QUESTION 2）
7. Where 待機の毎フレームの経路のうち、確保が外の部品の中（Rust の確保の仕組みを通らない確保。`DwmFlush` の中の `dwmapi.dll`・D2D・GPU のドライバなど）で起きるとき, the idle-alloc-churn の作業 shall それを Requirement 5.1 の数の外とし、ヒープの記録で見て Requirement 3.3・3.4・4.1 のとおりに扱う。

### Requirement 6: 利用者に見える動きを変えない

**Objective:** As a areka を使う利用者, I want 直しの前後でゴーストの見た目と反応が同じであること, so that メモリの直しがアニメ・当たり判定・描画を壊さない

#### Acceptance Criteria

1. The areka shall 直しの前後で、SERIKO のアニメのコマの時刻と順を変えない。
2. The areka shall 直しの前後で、当たり判定の結果（どの座標がどの当たりになるか）とクリック透過の切り替えを変えない。
3. The areka shall 直しの前後で、シェル・バルーン・文字の描画の結果を変えない。
4. When 直しを入れたとき, the idle-alloc-churn の作業 shall ワークスペースの既存のテスト（アニメの時刻・当たり判定・描画の決定論テストを含む）を緑のまま保つ。
5. If 直しで触った経路の振る舞いを固定するテストが無いとき, the idle-alloc-churn の作業 shall 直しの前の振る舞いを固定するテストを先に足してから直す。

### Requirement 7: 待機の CPU を悪くしない

**Objective:** As a areka を常駐させておく利用者, I want メモリの直しで待機の CPU が増えないこと, so that メモリと引き換えに CPU を食わない

#### Acceptance Criteria

1. When 直しを終えたとき, the idle-alloc-churn の作業 shall 直しの前後の待機の CPU を `judge-perf.py` の数（主指標 `steady_idle_cpu_mean_pct`）で比べ、その数を記録に書く。
2. If 直しの後の待機の CPU が直しの前より悪いと判定されたとき, the idle-alloc-churn の作業 shall その直しを完了とせず、CPU を悪くしない形に作り直す。（仮定: 比べ方は `perf-compare.py` の A→B→A→B の 4 本で、判定が `WORSE` でないこと。→ OPEN QUESTION 3）
3. The idle-alloc-churn の作業 shall CPU を比べる走りだけを静かな机で取り、メモリを観測するだけの走り（ヒープの記録・1 時間の走り）は机・伝言・画面の帯なしで並走させる。

### Requirement 8: 測りの走りと改善の繰り返しの回し方

**Objective:** As a 伸びの元を直す開発者, I want 測りを短く取り、走っている間に次の直しを進める回し方, so that 長い走りを待つ時間を減らし、締め切りまでに測る → 当てる → 直すを何度も回せる

#### Acceptance Criteria

1. The idle-alloc-churn の作業 shall 毎回の確かめを、短い窓のヒープの記録と Requirement 2 の仕掛けのテストで行い、1 時間の走りは区切りの確かめ（直しの前の基準・直しの後の判定）に限る。
2. While 測りの走りや長いテストが走っているとき, the idle-alloc-churn の作業 shall 走りの終わりを待たずに、次の直しの実装とレビューを並べて進める。
3. While 実装の後で 2026-12-08 07:30 を過ぎていないとき, the idle-alloc-churn の作業 shall 測る → 原因を当てる → 直すを繰り返す。その時刻より前に Requirement 4 の完了の根拠がそろっても、時刻までは残る段と確保を追う。
4. The idle-alloc-churn の作業 shall 直しの前後のヒープの記録と 1 時間の走りを、走りの名前・実行体の sha256・`git_head`・未コミットのファイルの数・機械全体の CPU の平均とともに spec の `results/` の下に残す。
5. The idle-alloc-churn の作業 shall 実機の走りの根・一時フォルダをワークツリーの `target\` の下だけに置く。
6. When 2026-12-08 07:30 を過ぎたとき, the idle-alloc-churn の作業 shall 新しい解決の案を考え始めない。その時刻より前に考え始めた案は捨てずに最後まで実装し、結果の調べ（ヒープの記録・数える仕掛けのテスト・要るなら 1 時間の走り）までを行う。
7. If 8.6 の調べを終えても Requirement 4 の完了の根拠がそろっていないとき, the idle-alloc-churn の作業 shall 閉じずに、残る段と原因の見立てを開発者へ報告する。

### Requirement 9: ヒープの記録の仲介役の扱い

**Objective:** As a 開発者, I want ヒープの記録の仲介役がこの spec の間は入ったままで、外す手順が完了の時に渡されること, so that 昇格なしで記録を取り続けられ、片付けを忘れない

#### Acceptance Criteria

1. The idle-alloc-churn の作業 shall ヒープの記録を、仲介役（`heap-trace-broker-install.ps1` で登録したタスク）を通して昇格なしで取る。
2. While この spec が完了していないとき, the idle-alloc-churn の作業 shall 仲介役を外す案を出さない。
3. When この spec の `/kiro-complete` の報告を出すとき, the idle-alloc-churn の作業 shall 仲介役を外すコマンドを、メインの作業コピーを最新に取り込んでから管理者の PowerShell で打つ形で開発者へ渡す: `pwsh -NoProfile -File C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1 -Uninstall`
4. The idle-alloc-churn の作業 shall 仲介役を外すコマンドに作業木の道の道具を使わない（アーカイブで消えるため）。

## 未決（要件の議論で決める）

本文の「→ OPEN QUESTION N」の仮定の一覧。要件の議論で決めて、本文の仮定を書き換える。

2. トークを表示している間のフレームの確保 0 の範囲（Requirement 5.6）。
3. 待機の CPU の比べ方（Requirement 7.2）。
