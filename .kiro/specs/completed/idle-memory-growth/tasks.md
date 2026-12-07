# Implementation Plan

> 流れは design.md の「走りと調べと直しの流れ」のとおり、走りの判定で枝分かれする。タスク 4〜7 は直しの前の 1 時間の走りが「増え続ける」（`rising`）のときだけ行い、タスク 4.2・4.3 はヒープの記録で溜まりの場所を指せないときだけ、タスク 5〜7 は上限の無い溜まりが見つかったときだけ行う。行わなかったタスクは、行わなかった理由を `results/record.md` に書いて `[x]` にする。
> **タスク 6 で実装は一度止まる。** `ghost-call`・`windows-rs-boundary-prep`・`mcp-ssp-catch-up` の 3 本が `main` に着地し、この枝に `main` を取り込むまで、直しのコードの変更（タスク 7）に入らない。タスク 5 までの原因の調べと直しの検討は待たずに進める。
> 実機の走りは SSP を動かさず、排他テストの机を取らず、ほかのセッションと時間を合わせず、ほかの作業と並走で回す。走りの根・記録・一時のフォルダはワークツリーの `target\` の下だけ。

- [x] 1. 測りと読みの道具
- [x] 1.1 (P) 測りの道具に 1 時間の水準 `hour` を足す
  - 自動終了 60 分の水準を `-Profile hour` で受け付け、ほかの振る舞い（RUST_LOG・カーソルの退避・印の既定 OFF・`procs.csv`）は `long` と同じにする
  - 水準の正規化を静寂の関門より前へ上げ、`hour` では静寂の引数が無くても関門を素通りして run-meta に `quiet_mode = not_required` を書く。`-AutoQuiet` を付けたときは今と同じく機械の確かめを回す
  - 較正値の一覧（ファイル冒頭と `[較正値]` 節）に `SMOKE_EXIT_MS_HOUR` の行を足し、不正な水準の案内文に 3 つの水準を挙げる。`short`・`long` の腕・定数・関門の振る舞いは変えない
  - 足す行は 15 行以内に収め、超えるなら静寂の確かめの関数 3 本を兄弟のファイルへ移して 1,000 行の目安を守る
  - 完了の形: 自己試験に 2 件が足されて通る（`-Profile hour -DryRun` の run-meta に `profile = hour`・`env_smoke_exit_ms = 3600000`・`SMOKE_EXIT_MS_HOUR = 3600000` があり、静寂の引数なしで `-Profile hour -Build bogus` は 3、`-Profile short -Build bogus` は 2 で終わる）。既存の自己試験の件は前と同じ結果
  - _Boundary: HourProfileRunner_
  - _Dispatch: mechanical — 設計が腕・定数・関門の条件の形を与えている_
  - _Requirements: 1.3, 1.5, 2.1, 2.2, 2.3, 2.7_

- [x] 1.2 (P) 判定の道具が `hour` を長時間の走りとして受け付ける
  - 水準ごとの定常の下限（`long` 1,200 秒・`hour` 3,300 秒）と知っている水準の一覧を定数で持ち、水準の門は一覧に無い値を今と同じく判定不能（2）で拒む
  - ⑷b の「途中で切れた長い走り」の枝を、名乗った水準の下限に届かなければ判定不能とする形に一般化する。理由の文言は水準の名前と定数の名前を差し込む形にし、`long` の差し込み結果が今の文字列と一致する
  - 較正値の一覧に `HOUR_RUN_MIN_SPAN_SEC` の行を足す。発話の印を「既定 OFF の観測」と書く docstring とレポートの文言を、既定の `RUST_LOG` でも出る事実に合わせる
  - 合成の fixture に、`hour` で定常 1,320 秒（判定不能・2）と `hour` で 3,420 秒の平坦な CPU（合格・0）の 2 件を足す
  - 完了の形: fixture の比べで新しい 2 件が期待の終了コードになり、既存の fixture（`L1`〜`L5`・`M1`・`M2` ほか）の終了コードと `long` の理由の文言が変わらない
  - _Boundary: JudgeProfileGate_
  - _Dispatch: mechanical — 設計が定数と枝の形と fixture の値を与えている_
  - _Requirements: 2.2, 2.4, 2.5, 2.6, 2.7, 4.5_

- [x] 1.3 private ヒープの読みと頭打ちの判定を兄弟モジュールに作る
  - 定常の区間を 60 秒ごとに区切った private と WorkingSet の毎分の底、時間の中点で分けた前半と後半の傾き、始めと終わりの WorkingSet − private の差、SSP の private の後半の傾き（参考）を、設計の `mem` の行の形と桁で出す
  - トークは `steady_talk` の印だけを数え、後半の窓の傾きと時間幅と回数からトークあたりの増え（KB）を出す。印が 1 本も無ければ `-` と `no_talk_events`、後半の窓に 0 回なら `no_talks_in_latter`
  - 判定は判定の道具の窓の定数と傾きの式を読んで行い（写しを持たない）、傾きの上限 0.010 MB/分と走りごとに窓の時刻から求めた差の上限で `settled`／`rising`／`inconclusive`／`-` を出す。長さが足りない・底が少ない・傾きが出せないときは理由の語を並べる。`settled` のときだけ頭打ちの水準と時刻を出す
  - 判定で終了コードを変えず、`procs.csv` が無いときと定常に areka の行が無いときは `mem unavailable=` の 1 行だけを出す
  - 自己試験を作り、合成の走りのフォルダを作業場の下に作って設計の ⑴〜⑼ の件（平坦・0.05 MB/分・40 分で切れた `hour`・25 分の後半 0.064 MB/分・トークあたりの検算・印なし・トーク直後の段・SSP は参考だけ・欠けた区間があっても中点で分ける）を比べる
  - 完了の形: 自己試験の 9 件が通り、25 分で後半 0.064 MB/分の走りが `rising`、平坦な 1 時間の走りが `settled` と水準と時刻を出す
  - _Depends: 1.2_
  - _Dispatch: standard — 窓の判定と頭打ちの時刻の求め方を新しく書く_
  - _Requirements: 2.5, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 4.1, 4.2, 4.3, 4.4, 4.5_

- [x] 1.4 内訳の道具に private の読みをつなぐ
  - 記録の走査で発話の印の時刻と名前を集め、内訳の行の最後（既存の最後の行の後）に private の読みの行を足す。既存の行の中身と順は変えない
  - docstring の「判定はしない」に、private の頭打ちだけは `mem verdict` で出し judge の総合判定と終了コードには入らないことを書く
  - 内訳の自己試験から private の読みの自己試験を呼び、既存の期待のファイル 2 本の末尾に `mem` の行を足す（短い走りは `verdict=-`・`reason=short_run`、`procs.csv` の無い走りは `mem unavailable=no_procs_csv`）
  - 完了の形: 内訳の自己試験が通り、期待のファイル 2 本の差分が末尾への行の追加だけである
  - _Depends: 1.3_
  - _Dispatch: mechanical — 設計がつなぐ所と足す行を与えている_
  - _Requirements: 2.7, 3.3, 3.8, 4.5_

- [x] 1.5 道具の README に `hour` の水準と private の読み方を書く
  - §3 の水準の表に `hour` の行と使い分け（判定に使う走りは 1 時間・静寂の確認は前提にしない・CPU の数は参考）を足す
  - 新しい節に、走りのコマンド（絶対パス）・走りの前の確かめ（実行体と検体の根が `target\` の下に在る）・SSP を動かさず机も取らないこと・置き場（`target\` の下）・`mem` の行の読み方・判定の基準（量・窓・上限）を書く
  - §9 の fixture の表に `hour` の 2 件と private の読みの自己試験を足す
  - 完了の形: README だけで `hour` の走りを始められ、`mem` の各行の欄の意味と判定の基準が読める
  - _Depends: 1.1, 1.2, 1.3, 1.4_
  - _Dispatch: mechanical — 設計が書く中身を与えている_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.6, 2.7_

- [x] 1.6 道具の自己試験を全部回して前と変わらないことを確かめる
  - 測りの道具の自己試験、判定の道具の fixture の比べ、内訳の自己試験（private の読みの自己試験を含む）を回す
  - 完了の形: 3 つとも通り、既存の件の結果と既存の出力の行が前と同じで、新しい行と新しい件が足されたことだけが差分に残る
  - _Dispatch: mechanical — 既存の自己試験を回して結果を確かめる_
  - _Requirements: 2.2, 2.7, 3.8_

- [x] 2. 25 分の走りを新しい読みで数え直し、記録を始める
  - 25 分の走り（memlong-1）の生の採取を作業場の `target\` の下に置き、新しい内訳の道具で読んで `results/memlong-1-recount/` に `breakdown.txt` を残す（`procs.csv` は既に在る）。生の採取が消えていたら、消えていたことを書いて要件の数だけを並べる
  - `results/record.md` を作り、条件の表と、要件の「いま何が起きているか」の数え直した数・新しい読みの 25 分の数を並べた比べの表を書く。窓の取り方の違いを表に書く
  - 完了の形: `breakdown.txt` に `mem verdict` の行と毎分の底の並びがあり、`record.md` の比べの表に 25 分の数が 2 つの定義で並び、判定が書かれている。判定が `rising` でなければ、要件 4.2 の見込みとの違いとその理由を `record.md` に書く（失敗としない）
  - _Dispatch: mechanical — 設計が読み方と表の欄を与えている_
  - _Requirements: 1.2, 5.1, 5.2_

- [x] 3. 直しの前の 1 時間の走り
- [x] 3.1 実行体を組み、走りの前の確かめを通して 1 時間の走りを取る
  - release 版を `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で組み（`Cargo.toml` に触らない）、同梱の emo2 とバルーンの根を `target\` の下に置く
  - 走りの前に、実行体と検体の根が `target\` の下に在ることを確かめる。通らなければ始めず、理由と時刻を `record.md` に書く。SSP は動かさず、ほかのセッションへの伝言・帯・`Get-Process areka` の確かめは要らない
  - 静寂の引数も `-Companions` も付けない `-Profile hour` で `target\perf\idle-memory-growth\hour-before-1` へ走らせる（裏で回す。机は取らず、ほかの作業と並走してよい）
  - 完了の形: 走りのフォルダに `run-meta.txt`（`profile = hour`・`quiet_mode = not_required`・`companions = none`・`precheck = ok`）・`run.log`・`cpu.csv`・`procs.csv` がそろい、areka が 60 分の自動終了で終わっている
  - _Dispatch: standard — 実機の走りの準備と前の確かめを手順どおりに回す_
  - _Requirements: 1.1, 1.3, 1.4, 1.5, 1.6_

- [x] 3.2 1 時間の走りを判定し、結果を記録して枝を決める
  - 判定の道具と内訳の道具を回し、`breakdown.txt`・`judge.txt`・`run-meta.txt`・`procs.csv` を `results/hour-before-1/` に写す（`run.log` は `target\` に置いたまま）
  - `record.md` の条件の表に run-meta の欄を写し、比べの表に 1 時間の数（毎分の底・前半と後半の傾き・トークあたりの増え・WS − private・判定）を 25 分の数と並べる
  - `inconclusive` なら理由を書き、理由を取り除いて同じ条件で `hour-before-2` として走り直す（3.1 に戻る）。`settled` なら頭打ちの水準と時刻と閉じてよい根拠を書き、タスク 4〜7 を行わない理由を書いてタスク 8 へ進む。`rising` ならタスク 4 へ進む
  - 完了の形: `results/hour-before-<n>/` に 4 ファイルがそろい、`record.md` に判定に使う走りとその判定（3 値のどれか）と次に進む枝が書かれている
  - _Dispatch: standard — 判定を読み閉じ方の枝を決める_
  - _Requirements: 1.2, 4.1, 4.4, 5.1, 5.2, 5.3, 5.5, 5.6_

- [x] 4. 原因の調べ（直しの前の走りが `rising` のときだけ）
- [x] 4.1 ヒープの記録で溜まる経路に当たりをつける
  - `xperf -help` で旗と引数（ヒープの記録・経路の取り方・バッファ）を確かめ、README の新しい節にヒープの記録の手順を絶対パスのコマンドで書く
  - 同じ条件の調べの走り（判定に使わない）を始め、定常に入って 10 分後から 20 分間ヒープの記録を取る。昇格した端末が無ければ開発者に絶対パスのコマンドで頼む
  - 記号を解いて残りの大きい経路順に並べ、`areka.exe!` のフレームが 1 本も無ければやり直す。上位 20 経路をトークあたりの残りに直して `results/heap-1/heap-top.txt` に写す。トーク直後の約 1.5 MB の段の正体が分かればそれも書く
  - 完了の形: `heap-top.txt` に上位 20 経路とトークあたりの残りがあり、`record.md` に経路が型・集まりに当てられたか、bevy の内部で止まって当てられないかが書かれている
  - _Dispatch: standard — 記録を取り経路を型と集まりに当てて読む_
  - _Requirements: 6.1, 6.2, 6.8_

- [x] 4.2 （4.1 で当てられないときだけ）既定 OFF の `[mem]` 行の数え上げを作る
  - wintf の World の兄弟に数え上げを置き、tick の末尾で前置きの判定が真のときだけ 60 秒ごとに 1 行（実体の数・アーキタイプの数・除去の記録の総数・記録を持つ部品の種類の数・最も長い記録とその部品の名前）を target `wintf::mem` の debug で出す
  - 消えているときは数えず時刻も取らず行も組まない。既存の行（`[tick]`・`[cost]`・`perf(...)`）の形を変えず、windows の型を書かない
  - 兄弟のテストを置く（消えているとき 0 本・点いて 60 秒で 1 本と欄がそろう・部品を足して外すと除去の記録の総数が増える）
  - 完了の形: 兄弟のテスト 3 件と wintf のテストが全部緑で、既存の行の形を固定するテストが変更なしで通る
  - _Dispatch: standard — 既存の観測の形を写しつつ World の走査を新しく書く_
  - _Requirements: 6.2, 6.3, 6.4_

- [x] 4.3 （4.2 を行ったときだけ）`[mem]` 行を点けた調べの走りで溜まる記録を数える
  - 4.2 の入った release 版を 3.1 と同じ組み方（`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`）で組み直し、3.1 と同じ条件に `wintf::mem=debug` を足した調べの走り（判定に使わない）を取り、`[mem]` 行の値の伸びをトーク数で割ってトークあたりの増えにする
  - 完了の形: `record.md` に `[mem]` 行の値の始めと終わり・伸び・トークあたりの増えと、伸びた記録の部品の名前が書かれている
  - _Dispatch: standard — 調べの走りを取り行の値を溜まりに当てて読む_
  - _Requirements: 6.1, 6.2_

- [x] 4.4 溜まりを分けて、閉じるか直すかを決める
  - 見つけた溜まりを `record.md` の分けの表（置き場・積む所・捨てる所・上限・1 件の大きさ・上限に届くまでの時間・上限での大きさ・トークあたりの増え・分け・根拠）にし、上限での大きさが走りの private の底の 10% を超えるなら `/kiro-discovery` で起票する
  - 増えの元が areka の持つ集まりに現れないと根拠つきで分かれば、数え上げの結果と除いた候補を書き、タスク 5〜7 を行わない理由を書いてタスク 8 へ進む（areka の側で手の打てる件が残れば起票する）
  - 上限の無い溜まりが無ければ、残りの傾き（後半の窓の傾き − 上限のある集まりそれぞれのトークあたりの増え × 後半の窓のトーク数 ÷ 後半の窓の分 ÷ 1024 の和）を計算して表に並べ、0.010 MB/分以下なら直さずに閉じてタスク 8 へ進む
  - 完了の形: `record.md` に分けの表と、選んだ枝（areka の外・上限のある集まりだけで説明がつく・上限の無い溜まりを直す）とその数の根拠が書かれている
  - _Dispatch: standard — 溜まりの分けと残りの傾きの計算で枝を決める_
  - _Requirements: 5.4, 6.1, 6.6, 6.7, 6.8_

- [x] 5. 再現と直しの検討（上限の無い溜まりが見つかったときだけ）
- [x] 5.1 トークを繰り返す決定論テストで溜まりを赤で再現する
  - 特定した集まりを持つ crate のその集まりのファイルの兄弟に、実時間・実機・SSP に頼らず、トーク 1 回で作り直す実体や記録の経路を K 回繰り返し、集まりの長さが 2 回目の後の上限の内にあることを assert するテストを書く（`#[global_allocator]` の差し替えは使わない）
  - 直しの無い状態で赤になることを確かめ、assert の出力（2 回目の後の長さ・K 回目の後の長さ・上限）を `record.md` に写す。テストのファイルは枝にコミットせず、テストのファイルの写しと本番のファイルの宣言の `git diff` を作業場の `target\perf\idle-memory-growth\repro\` に patch として残し、その置き場を `record.md` に書く。コミットは `record.md` だけを pathspec で名指しして行う（本番のファイルの宣言を巻き込まない）
  - 完了の形: `record.md` に赤の出力が写され、枝の上の `cargo test` は緑のまま
  - _Dispatch: standard — 溜まる経路を繰り返す再現の形を新しく書く_
  - _Requirements: 6.5_

- [x] 5.2 直しの形と確かめる点を記録に書く
  - 溜まりの元・直しの置き場と形（1 フレーム遅らせる直しは取らない・利用者に見える動きを変えない）・直しの前に確かめる点を `record.md` に書く
  - 最有力の候補（bevy の除去の記録）のときは、tick の末尾で `clear_trackers` を 1 度呼ぶ形と、確かめる点 ⑴ 除去の記録を読む系の全部が毎回の tick で走るか ⑵ 系の外から World の変化の印を読む所が無いか ⑶ 「どこでも呼ばない」と書く doc の直しを、今の木を grep した結果つきで書く
  - 直す所がほかの 3 本の触るファイルに当たるかを書く
  - 完了の形: `record.md` の直しと確かめの節に、溜まりの元・直しの形・確かめる点とその grep の結果・重なりの有無が書かれている
  - _Dispatch: standard — 直しの影響の範囲を今の木で読んで決める_
  - _Requirements: 7.1, 7.3, 7.4_

- [x] 6. 並走の 3 本の着地を確かめ、この枝に `main` を取り込む（実装の区切り）
  - まず `git fetch origin` を行い、3 本の squash のコミットが `origin/main` に在ることを PR の番号かマージの状態で確かめる
  - `ghost-call`・`windows-rs-boundary-prep`・`mcp-ssp-catch-up` の 3 本が `main` に着地したかを確かめる。1 本でも着地していなければ、ここで実装を止めて開発者に報告し、タスク 7 に進まない
  - 3 本が着地していれば、5.1 の宣言を本番のファイルから戻して（patch は残す）作業の木をきれいにしてから `main` をこの枝に取り込み、競合を解く。直す所がそのとき並走しているほかの spec の触るファイルに当たるなら、その spec の着地を待つ
  - 完了の形: `git merge-base --is-ancestor origin/main HEAD` が通り、3 本のマージのコミットが枝の履歴にあり、道具の自己試験と wintf のテストが緑
  - _Dispatch: standard — 着地の確かめと取り込みの競合を解く_
  - _Requirements: 7.1, 7.3_

- [x] 7. 溜まる元の直しと確かめ
- [x] 7.1 根本の 1 か所を直して決定論テストを緑にする
  - 5.1 の patch を当て直し、取り込みの後の木で 5.1 のテストがもう一度赤になることと、5.2 の確かめる点（読み手の一覧が増えていないか・系の外の読み）を確かめ直す
  - 5.2 の形で根本を直し、関わる doc を事実に合わせる。テストの宣言を本番のファイルに足し、テストと直しを 1 つのコミットにまとめる
  - 完了の形: 決定論テストが緑になり、直した crate と除去の記録を読む crate（wintf・areka-session ほか）のテストが全部緑で、記録の行の形を固定するテストが変更なしで通る
  - _Depends: 5.1, 5.2, 6_
  - _Dispatch: standard, effort high — 直しの置き場は調べで決まり、World の時刻への影響を確かめる_
  - _Requirements: 5.4, 6.5, 7.2, 7.4_

- [x] 7.2 直しの後の 1 時間の走りで確かめる
  - 直しの入った release 版を 3.1 と同じ組み方で組み直し、3.1・3.2 と同じ条件と手順で `hour-after-1` を取り、判定し、`results/hour-after-1/` に 4 ファイルを写して `record.md` の表に直しの前の走りと並べる
  - `settled`、または残りの傾き（4.4 と同じ式）が 0.010 MB/分以下なら閉じてよい根拠を書く。どちらでもなければタスク 4 に戻って残る増えを調べる
  - 完了の形: `record.md` に直しの前と後の 1 時間の数が並び、閉じてよい根拠か、調べに戻る理由が書かれている
  - _Dispatch: standard — 実機の走りを取り閉じ方を決める_
  - _Requirements: 1.2, 5.1, 5.4, 5.6, 7.5, 7.6_

- [x] 7.3 （7.2 で閉じないときだけ）直しの後の残る増えをヒープと VirtualAlloc に分けて元を当てる
  - 直しの入った release 版で、仲介役（`heap-trace.ps1 -Broker`・カーネルの記録に `VIRT_ALLOC`）の記録の走り `heap-3` を取る（判定に使わない）
  - 記録の窓の private の毎分の底を段となだらかな伸びに分け、なだらかな伸びをヒープの塊の残りと VirtualAlloc の正味の残りに分ける。ヒープの残りの上位の呼び出し元を `heap-1` と並べ、トークあたりの残りに直す
  - 当たった元を 4.4 の分けの表の形で書き、上限の無い溜まりか、上限のある集まりか、areka の外（ドライバ・OS）かを根拠つきで決める
  - 完了の形: `record.md` に `heap-3` の条件・分けた数・当たった元と分け・次に直すか閉じるかの枝が書かれている
  - _Dispatch: standard — 記録を読み残る増えを元に当てる_
  - _Requirements: 6.1, 6.2, 6.6, 6.7, 6.8, 7.6_

- [x] 7.4 （7.3 で areka の側の上限の無い溜まりが当たったときだけ）直して決定論テストと 1 時間の走りで確かめる
  - 5.1・7.1 と同じ形で、トークを繰り返す決定論テストを赤にしてから根本を直して緑にし、`hour-after-2` を 7.2 と同じ手順で取って並べる
  - 7.3 で上限の無い溜まりが当たらなければ、行わない理由（areka の外・上限のある集まりだけで説明がつく）を `record.md` に書いて閉じる
  - 完了の形: `record.md` に直しの後の 1 時間の数か、行わない理由と閉じ方の根拠が書かれている
  - _Depends: 7.3_
  - _Dispatch: standard, effort high — 当たった元により直しの置き場が決まる_
  - _Requirements: 5.4, 6.5, 7.2, 7.5, 7.6_

- [x] 7.5 待機の確保の繰り返しを減らしてヒープの広がりを抑え、1 時間の走りで確かめる
  - `heap-3` の確保の回数の上位（`heap-alloc-count.txt`）から、毎フレーム確保して返すだけの経路を、使い回しや確保の無い形にする（`ActorKey` の複製・当たり判定の走査の積み場・毎フレームの待ち合わせ・クリック透過の対象の集め）。利用者に見える動きは変えない
  - 直しの入った release 版で `hour-after-3` を 7.2 と同じ手順で取り、`hour-after-1`・`hour-after-2` と並べる（判定に使う走りは要件 5.6 のまま `hour-after-1`。これは改善の効き目を見る足しの走り）
  - 完了の形: 直しが審査を通り、ワークスペースのテストが緑で、`record.md` に `hour-after-3` の数と前の 2 本との比べが書かれている
  - _Dispatch: standard — 確保の経路を読み使い回しの形に直す_
  - _Requirements: 6.6, 7.4_

- [x] 8. 閉じ方の確かめ
  - どの枝で閉じたか（頭打ち・areka の外・上限のある集まりだけ・直して確かめた）にかかわらず、`record.md` に条件の表・比べの表・判定に使った走りの一覧・閉じ方の根拠がそろい、行わなかったタスクの理由が書かれていることを確かめる
  - 道具の自己試験 3 つと、本 spec で触った crate のテストを回す
  - 完了の形: `record.md` の節がそろい、自己試験と触った crate のテストが緑で、`tasks.md` のタスクがすべて `[x]` になっている
  - _Dispatch: mechanical — 記録の節と自己試験の結果を確かめる_
  - _Requirements: 5.3, 5.4, 5.6, 6.6_

## Implementation Notes
- 1.2: `tools/perf/perf-compare.py` 53 行付近の docstring が発話の印を「既定 OFF」と書いたまま（judge-perf.py だけ直した）。judge の `SCRIPT_VERSION` は goals の `judge_version` と結びつくため上げていない
- 1.3: `tools/perf/idle_memory_selftest.py` は行まるごとの比べ（`_expect_text`）で固定する。欄ごとの比べだけだと 1 点変異の半分が生き残り、差し戻しが 3 回続いた。`PROCS_OWN` は idle_memory.py と idle-breakdown.py に重複（1.4 で 1 本にする）
- 1.6: 自己試験は前 ok=14／48／code=0 → 後 ok=16／50／code=0、idle_memory の自己試験 code=0 ng=0、`perf-loop.ps1 selftest` ok=13 ng=0。足した件のほかは結果が同じ（進行役がその場で回して確かめた・別のレビューは立てていない）
- 2: 25 分の数え直しは `rising`（後半 0.0511 MB/分・差 0.619 MB）。record.md の条件の表に `precheck` の行がまだ無い（3.2 で hour-before-1 を足すときに足す）。生の採取の元は clip-bake-warn-append-heading の作業場の target（消えうる）
- 3.1: release の組みだけでは 32bit SHIORI ヘルパが隣に無く、areka は SHIORI の接続に失敗して起動直後に止まる（`hour-before-1-FAILED`）。`cargo build --release -p areka-shiori-host --target i686-pc-windows-msvc` の後に `target\i686-pc-windows-msvc\release\areka-shiori-host.exe` を `target\release\areka-shiori-host.x86.exe` へ写してから走らせる。README §19 の手順にまだ書かれていない
- 4.1: 管理者の端末が要るヒープの記録は `tools/perf/heap-trace.ps1`（開発者が 1 回打つ・走りは `invoke-perf-run.ps1 -Profile probe` の 36 分で記録の後すぐ終わる・結果の行は `heap-trace.txt` にも残る）。経路は bevy の `RemovedComponentMessages::write` で止まり部品と件数を指せない＝4.2 へ。窓の増えの約 2/3 はトーク 49 の戻らない +2.33 MB の段（ドライバの確保と除去の記録の 256 KB の再確保）で、トークあたりの値は均した見かけの数
- 4.2: bevy_ecs 0.19.1 は `debug` 機能が無いと部品の名前を伏せ字にする。製品の実行体と普段のメモリを変えないため、名前は wintf の既定 OFF の機能 `mem-names`（`bevy_ecs/debug`）で点け、調べの組みは `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build -p areka --release --features wintf/mem-names`。行には設計の欄に加えて `removed_max_id`（ComponentId の番号）を出す。この 2 点は design.md の MemDiag 節へ追って書く。wintf の製品コードは `World::clear_trackers` をどこでも呼ばない（除去の記録が消えない本命の候補）
- 4.3: 調べの走り memdiag-1 は 36 分の `probe`（判定に使わないので 1 時間にしなかった）。除去の記録は 670 件/分で上限なく伸び、最も長いのは `MonitorWatch`（`frame_system` の `resource_scope` が毎フレーム 1 件積む）。1 件 16 バイトで計算すると private の伸びの約 2 割しか説明しない。分あたりの値はフレームの回数に比例するので、CPU 負荷の違う走りどうしでは揺れうる
- 4.4: 枝は「上限の無い溜まり（除去の記録）を直す」。直しで消えるのは後半の傾きの約 2 割の見込みで、7.2 の後も 0.03〜0.04 MB/分が残りタスク 4 に戻る公算が大きい（残りはドライバの確保と未特定の分）。起票が要る 2 件（`log_history` と `DWriteMetrics::cache` の上限をバイトで持つ）は本 spec の直しの的にしない
- 5.2: 7.1 で確かめ ⑵ の grep を回し直すときは `QueryState<…(Changed|Added)` と `SystemState<` も加える（`other_chars.rs:25`・`window_move.rs:415`・`dpi.rs:326`・`wiring.rs:120`・`visual/systems.rs:451・477` は今の grep に掛からない。どれも系か自前の `last_run` で読むので結論は変わらない）。`clip_sync_system` は WUC が無い間に記録を読む前に戻るので、装置を失う経路のテストで確かめる
- 8: 自己試験 invoke-perf-run ok=17・judge-perf ok=50・idle_breakdown_selftest 0・idle_memory ng=0・heap-trace 0・heap-trace-broker ok=12、`cargo fmt --check` 0、`cargo test -p wintf` 赤なし（12-07）
- 完了時の棚卸（12-07）: 未解決の残り 3 件（1.2 の perf-compare.py の文・3.1 の README §19 の手順・4.2 の design.md の追記）を見直した。perf-compare.py の文は C14・C15 の観測（今も既定 OFF）だけを指していて、直す要は無かった。ほかの 2 件は直し済みだった。その場で解決 1 件（完了の全体テストの `cargo deny` で、新しい勧告 RUSTSEC-2026-0649 が見つかった。`serde_json` を 1.0.151 から 1.0.157 へ上げた。spec の外）・申し送り 0 件・起票 0 件。待機の確保とヒープの広がりの残りは、起票済みの `idle-alloc-churn` の brief を「広がりの原因を追う手段を作り、設計で取り除く」形に書き直して渡した。
