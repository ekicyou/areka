# Requirements Document

## Project Description (Input)
areka の開発者は、実機の試験 `present_cycle_opens_twenty_times_near_the_point_and_stops_cleanly`（`crates/areka/tests/reactor_real_run.rs`）の赤に手間を取られている。2026-12-18 に 2 回続けて、20 回のうち 19 回しかメニューが開いた記録が出なかった。試験を回すたびに関係の無い赤が混ざり、完了の判定のたびに範囲外の赤かどうかを仕分けている。

試験が使う筋書き `cycle` は、メニューを開くよう頼んでから 200 ms 後に閉じるよう頼む。起動の直後の 1 回目はメニューが開くまでに 200 ms より長くかかることがあり、開く前に閉じの頼みが着くので、開いた記録が出ない。残りの 19 回は正常に開いて閉じる。メニューが開いたことは今は記録に残るだけで、筋書きを進める側には伝わらない。

この spec は、筋書き `cycle` が開いたことを確かめてから閉じるようにし、試験が 20 回とも開いて閉じ、続けて回しても緑になるようにする。あわせて 1 回目が開くまでの時間を測り、試験の筋書きだけの問題か、areka の 1 回目のメニューが利用者にも遅いのかを記録に残す。

## Introduction
変えるのは、実機の確かめに使う筋書き `cycle` の閉じの頼み方と、その試験の判定である。利用者に見える動作は変えない。

この文書で使う語:
- **筋書き**: 環境変数 `AREKA_REACTOR_TRIAL` で選ぶ、実機の確かめの進め方。`cycle`・`block`・`pick`・`probe`・`info`・`readme`・`settings` がある。
- **回**: 筋書き `cycle` がメニューを開き、閉じ、結果を受けるまでの 1 組。1 回の走りに 20 回ある。
- **1 回目**: areka の起動の直後の、最初の回。
- **開いた記録**: メニューが画面に出たときの記録 `reactor_part_opened`。`open_ms` は、メニューを組み始めてから開くまでの時間を表す。
- **閉じた記録**・**結果の記録**: `reactor_part_closed` と `reactor_trial_outcome`。

わかっていること（ソースと過去の記録から読んだもの。この spec の段では試験を回していない）:
- `open_ms` は開いたときにだけ残る。開く前に閉じた回は、開くまでの時間がどこにも残らない。
- 土台を作ったとき（`reactor-foundation` の `measurements.md`）の 1 回目の `open_ms` は、開発用のビルドでは `cycle` が 108 ms と 141 ms、`block` が 107 ms と 222 ms、`pick` が 116 ms と 337 ms、release のビルドでは `cycle` が 79・92・153 ms だった。`version-info-menu` より前にも、1 回目が 200 ms を越えたことがある。
- 同じ記録で、release の `cycle` の 2 回目以降の中央値は 12〜23 ms だった。

## Boundary Context
- **In scope**:
  - 筋書き `cycle` が閉じを頼む時機
  - 筋書きを進める側が、メニューが開いたことを知る手立て
  - 試験 `present_cycle…` の判定と、筋書きの決定論テスト
  - 1 回目のメニューが開くまでの時間の測りと記録
- **Out of scope**:
  - 1 回目のメニューを速くすること（遅いとわかったら、測った結果を開発者に出して扱いを決める）
  - メニューの部品の作り直し、アクセスキーと最前面の件（`reactor-popup-menu-followup`）
  - 筋書き `block`・`pick`・`probe`・`info`・`readme`・`settings` の進め方
  - 実機の試験の机の運用（`doc/impl-watch.md`）
- **Adjacent expectations**:
  - 同じウェーブの `readme-viewer` は、`foundation.rs`・`bridge.rs`・`reactor_thread/{mod,menu}.rs`・`trial.rs`・`reactor_real_run.rs` に触らない約束である。この spec は `api.rs`・`lib.rs`・`reactor_thread/app.rs`・`reactor_thread/window/` に触らず、依存も変えない。
  - 実機の試験と測りは、`doc/impl-watch.md` の排他テストの机を取って 1 本ずつ回す。

## Requirements

### Requirement 1: 開いたことを確かめてから閉じる
**Objective:** As a areka の開発者, I want 筋書き `cycle` がメニューの開いたことを確かめてから閉じを頼む, so that 1 回目が遅くても 20 回とも開いた記録が残る

#### Acceptance Criteria
1. When 筋書き `cycle` の回でメニューが開いたことが伝わったとき, the 筋書き `cycle` shall その 200 ms 後に閉じを頼む。
2. While メニューが開いたことがまだ伝わっていない間, the 筋書き `cycle` shall 頼んでから 200 ms を過ぎても閉じを頼まない（3 の上限に達したときを除く）。
3. If 開くよう頼んでから 10 秒たってもメニューが開いたことが伝わらなければ, the 筋書き `cycle` shall 開かなかったことを結果の記録とは別の名前の記録に残し、閉じを頼んで次へ進む。
4. If メニューが開いたことが伝わる前に、その回の結果が届いたら, the 筋書き `cycle` shall その回を終え、閉じを頼まずに今と同じ決まりで次の回へ進むか終わる。
5. When 20 回の結果を受け終えたとき, the 筋書き `cycle` shall 今と同じく終わる。
6. While Windows App Runtime が使えない間, the 筋書き `cycle` shall 今と同じく「使えない」の結果を 1 件だけ記録して終わる。
7. The 筋書き `cycle` shall 前の回のメニューが開いた知らせで、今の回の閉じを頼まない。

> **仮に置いたこと**: 3 の上限の 10 秒。過去の 1 回目（最大 337 ms）より十分長く、子の areka の自動終了（60 秒）より短い値として置いた。正常な回はこの上限を待たない。

### Requirement 2: 試験が続けて緑になる
**Objective:** As a areka の開発者, I want 試験 `present_cycle…` が続けて回しても緑のままである, so that 完了の判定で範囲外の赤を仕分けずに済む

#### Acceptance Criteria
1. When 排他テストの机で試験 `present_cycle…` を続けて 5 回走らせたとき, the 試験 shall 5 回とも緑になる。
2. The 試験 `present_cycle…` shall 1 回目を含めて、開いた記録・閉じた記録・結果の記録がそれぞれ 20 件あることを確かめる。
3. If 1 回でも開いた記録の無い回があれば, the 試験 `present_cycle…` shall 赤になる（1 回目を数えない、件数を緩める、失敗したら回し直す、のどれも取らない）。
4. The 試験 `present_cycle…` shall 今ある判定（出た矩形が座標の近くにある・前面の欄がある・外からの `WM_CLOSE` で土台の窓が壊れない・止まりが上限の内・失敗の記録が無い・終了コード 0）を残す。
5. When 試験 `present_cycle…` が緑で終わったとき, the 試験 shall 1 回目と 20 回目の開いた記録（`open_ms` を含む）を出力に残す。

> **仮に置いたこと**: 1 の回数の 5 回。2026-12-18 は 2 回続けて赤だったので、それより多い回数として置いた。

### Requirement 3: 1 回目が開くまでの時間を測る
**Objective:** As a areka の開発者, I want 1 回目のメニューが開くまでの時間とその原因がわかる, so that 試験の筋書きだけの問題か、利用者にも遅いのかを判断できる

#### Acceptance Criteria
1. The 測りの記録 shall 1 回目の `open_ms` を、`version-info-menu` の着地の直前（`deea66d73`）・着地の直後（`f4274d0dd`）・設定の窓が入った今の main の 3 つで、同じ機械・同じ種類のビルドでそれぞれ 3 回以上測った値を載せる。
2. The 測りの記録 shall 今の main を release のビルドで測った、1 回目の `open_ms` と 2 回目以降の `open_ms` の中央値を載せる。
3. The 測りの記録 shall この spec の直しを入れる前の今の main で、試験 `present_cycle…` が赤になるかどうかを載せる。
4. The 測りの記録 shall 1 回目が 200 ms を越える理由について、`version-info-menu` か `reactor-settings-window` の着地で遅くなったのか、前からそうだったのかの結論を、測った値とともに載せる。
5. If release のビルドの 1 回目が 1 秒を越えたら, the 測りの記録 shall どの処理に時間がかかっているかの内訳を載せ、速くするかどうかを開発者の決めとして挙げる。
6. If release のビルドの 1 回目が 1 秒以内なら, the 測りの記録 shall 利用者向けの直しは要らないという結論を載せる。
7. The 筋書き `cycle` shall 測りの結果によらず、Requirement 1 のとおりに進む。

> **仮に置いたこと**: 5 と 6 の境の 1 秒。`version-info-menu` の「選んでから 1 秒以内に版が読める」にそろえた。右クリックのメニューについて決めた上限は、過去の spec に無い。

### Requirement 4: ほかの動作を変えない
**Objective:** As a areka の利用者と開発者, I want 直しが筋書き `cycle` とその試験の外へ及ばない, so that 今動いているメニューとほかの試験が壊れない

#### Acceptance Criteria
1. The areka shall 利用者が使うメニュー（キャラクターの右クリックと通知領域）の開き方・閉じ方・結果の返し方・前面の戻し方を、直す前と同じに保つ。
2. The 筋書き `block`・`pick`・`probe`・`info`・`readme`・`settings` shall 直す前と同じ順と時機で進む。
3. The 開いた記録と閉じた記録 shall 今の欄（`open_ms`・`rect`・`foreground_taken`・`foreground_restored` ほか）を残す。
4. When メニューの結果を待つ呼び手が、開いたことを読まないとき, the areka shall 直す前と同じ結果をちょうど 1 回返す。
5. The 決定論テスト shall Requirement 1 の 1〜7 を、画面も実時間の待ちも使わずに確かめる。
6. When 直しを入れた後に `reactor_real_run` の試験をすべて 1 回走らせたとき, the 試験 shall 全部緑になる。
