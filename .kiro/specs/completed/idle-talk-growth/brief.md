# Brief: idle-talk-growth

## Problem
areka を待機させたまま置くと、ゴーストが自分から話すたびに、areka のメモリが少しずつ増え続ける。増え方は小さいが止まらないので、何日も起動したままにすると増えた分がたまる。v0.2.0 のリリースの前に必ず終える、最優先の仕事。

## Current State
- `idle-alloc-churn` の直しの後（origin/main を取り込んだ `3a486b9d6` の release・emo2）の判定の走り:
  - 1 時間の走り（`mem verdict`）: `rising`。後半の 30 分の private の底の傾きは 0.0169 MB/分（1 日約 24 MB）で、上限の 0.010 MB/分（14.4 MB/日）を超える。diff は 0.561 MB（上限 0.300 MB）。直す前の 0.0300 MB/分からは約半分になった。
  - 後半の伸びを後半のトークの回数（77 回）で割ると、1 回あたり約 6.8 KB で、トークの数に比例する。`idle-alloc-churn` の 12.2 の直し（トークの終わりに長いトークの容量を返す）の前後で、後半の傾きは変わらなかった（0.0146 → 0.0169 MB/分）。
  - 既定の窓（定常の始まりから 10 分後・20 分）のヒープの記録: `areka_steps=7`（直す前 13）。残る段は 32〜132 KB で、大きいのは 104 KB（留め具 31）と 132 KB（留め具 14）。
- 写しと読みは `.kiro/specs/completed/idle-alloc-churn/results/`（`hour-merged/`・`heap-14c/`・`record.md` の「main を取り込んだ判定の走り」と「結び」）。
- 待機の毎フレームの確保 0 と、トークの残骸 0・高水位の残りは、`idle-alloc-churn` の檻（`crates/areka/src/runtime_tests/alloc_idle_tests.rs`・`alloc_talk_tests.rs`）が数で固定している。ただし `alloc_talk_tests.rs` の檻は emo2 の短いトークと行の多いトークを dispatcher へ直に送るだけで、次の道を通らない:
  - SHIORI を通るトーク（kanade の経路・呼び出しの記録）
  - 選択肢
  - 字の装飾
  - 箱の文字
  - バルーンの時間切れ

## Desired Outcome
- 起動から判定まで 10 分前後で、トーク 1 回あたりに残る量と残る段を出す仕掛けがある。その数が 1 時間の走りの後半の傾きと合うことを、一度確かめてある。
- 既定の窓のヒープの記録で `areka_steps=0`（areka 自身か、areka が呼ぶ外の部品に帰す段が 0）。
- 同じ実行体の 1 時間の走りで `mem verdict=settled`。判定の式と上限は変えない。
- トーク 1 回ごとに残る物の持ち主が、確保の場所と寿命で特定され、解放か使い回しの仕組みが無い物は無くなっている。
- 直した道は、確保を数える檻で固定されている。

## Approach
0. **先に、10 分ほどで測れる仕掛けを作る。** 今の調べは 1 回が長すぎる。1 時間の走りは 1 時間かかる。ヒープの記録は起動から窓の終わりまで約 33 分かかり、道具の読み（`heap-map.py`）にもさらに約 11〜12 分かかる（2 億 6 千万〜2 億 9 千万行）。
   - 起動から判定までを 10 分前後に収め、直しの効きを 1 回の走りで分かるようにする。
   - 例: 測る走りでは emo2 のトークの間隔を 15 秒に設定する（今の 1 時間の走りは 1 時間に約 155 回＝約 23 秒おき）。本番の emo2 の既定は変えない。設定の手段は下の「emo2 のトークの間隔」のとおり。
     - 配布物の emo2 はもともと 15〜30 秒おきなので、15 秒ちょうどにしても回数は約 1.5 倍にしかならない。10 分で残りが見えるだけの回数が足りるかは、最初に数えて決める（足りなければ、トークを直に送る形など別の濃くし方を足す）。
   - 例: 温めの後にトークを短い間隔で多く回す（1 回あたり約 6.8 KB なら 200 回で約 1.4 MB になり、はっきり見える）。そのうえで、トーク 1 回あたりに残る量を数で出す。
   - 例: ヒープの記録の量を絞り、読みを短くする。
   - 判定の式と上限は変えない。繰り返しの確かめはこの仕掛けで行い、1 時間の走りは完了の判定の 1 回だけにする。
1. 1 時間の走りの後半のトークごとの増えを、短い窓のヒープの記録で留め具と確保の場所へ帰す（`tools/perf/heap-trace.ps1`・`heap-map.py`）。
2. `alloc_talk_tests.rs` の足場に、SHIORI を通るトークと、檻の届かない道（選択肢・字の装飾・箱の文字・バルーンの時間切れ）を足して数える。
3. 解放か使い回しの仕組みが無い物を、作りで取り除く。

## Scope
- **In**:
  - トークごとに残る確保の特定と取り除き
  - 檻の届かない道への檻の追加
  - 判定の窓の残る段の帰属
  - 1 時間の走りで `settled` を確かめること
- **Out**:
  - 上限まで伸びて、その後は使い回される控え（bevy の実体の番号の使い回し＝`bevy_ecs` 0.19.1 `entity/remote_allocator.rs` の `local_free` が 128 個で共有の空き一覧へ返る、など）。リークではないので直さない。
  - 外の crate の改変（フォークも `[patch]` もしない）。

## Boundary Candidates
- トークの経路の持ち主（kanade の SHIORI の呼び出しと記録、`areka-sakura` の合図の変換、`areka-emo-text` の文字の層、`areka-runtime` のバルーンの表示の決め）
- 確保を数える檻の足場（`crates/areka/src/runtime_tests/`）
- ヒープの記録の道具（`tools/perf/`）。読みを足す時だけ。

## Out of Boundary
- 待機の毎フレームの確保 0（`idle-alloc-churn` が固定済み。壊さないことだけを確かめる）
- MCP の記録の履歴の上限（`log-history-byte-cap`・着地済み）と、字の幅の控えの上限（`dwrite-metrics-cache-cap`・着地済み）
- windows-rs の移行（`windows-rs-migration`）

## Upstream / Downstream
- **Upstream**: `idle-alloc-churn`（檻・足場・道具・直し）、`idle-memory-growth`（判定の走りと `mem verdict` の式）
- **Downstream**: なし（v0.2.0 から外した。`windows-rs-migration` と触るファイルが重なりうるので、この spec は移行の着地の後に取る）

## Existing Spec Touchpoints
- **Extends**: `idle-alloc-churn` の残り（その 14.2 の完了の基準＝`areka_steps=0` と `settled` を、この spec が引き継ぐ）
- **Adjacent**: `windows-rs-migration`

## Constraints
- **リークの定義**: 解放または使い回しの仕組みが存在しないこと。上限があり、その後は使い回される控えは直さない。仕組みがあるかは、外の crate のソースで確かめてから決める。
- **残す直し**: トークの終わりに長いトークの容量を待機の大きさへ返す直し（`idle-alloc-churn` 12.2）は残す。過去のトークの長さで待機のメモリが変わらないようにするため。
- **走りの扱い**: メモリを観測するだけの走り（1 時間の走り・ヒープの記録）は、机なし・伝言なし・帯なしで並走する。CPU の数は参考にしない。走りの根と ETL はワークツリーの `target\` の下だけ。
- **ヒープの記録の仲介役**: タスクスケジューラの `areka-heap-trace`（`C:\ProgramData\areka-heap-trace\`）を使う。今は開発者が止めている（無効にした）ので、この spec でヒープの記録を取る前に、開発者に管理者の端末で `schtasks /change /tn areka-heap-trace /enable` を打ってもらう。外すのはこの spec の完了の時で、開発者がメインの作業コピーで `tools\perf\heap-trace-broker-install.ps1 -Uninstall` を打つ。
- **檻**: 確保を数える檻は `alloc-count-kit` を変えず、受け手を包む形（`DiagChannelsOff` など）で使う。
- **直し方**: 1 フレーム遅らせる直しはしない。写す物を安くする直しを先に考える。
- **温め**: 檻の温めで本番の伸びを隠さない。長いトークは、温めで取った容量の段を確実に越える長さにする。

## emo2 のトークの間隔（emo2 の持ち主に確かめた事実）
- 間隔は pasta が OnSecondChange のたびに判定して決める。SHIORI の値でも SSP の設定でもない。次のトークの時刻は、前のトークを出した時点に min〜max の乱数秒を足して決まる。
- 値は次の順で使われる。
  1. 保存変数 `pasta_talk_interval_min` / `pasta_talk_interval_max`（`ghost/master/profile/pasta/save/` の save.json か save.toml。メニューの「おしゃべり頻度」が書く）
  2. `ghost/master/pasta.toml` の `[ghost]` の `talk_interval_min` / `talk_interval_max`（配布物は 15 / 30）
  3. pasta の既定（180 / 300）
- 15 秒ちょうどにするには min=max=15 にする。
- 10 秒未満は 10 秒になる。数でない値は無視され、小数は切り捨て。
- 変え方:
  - 起動の前: 検体のフォルダの pasta.toml を 15 / 15 にする。検体に保存変数が残っていればそちらが勝つので、`profile/pasta/save/` を消すか、そこの値も 15 にする。
  - 起動の後: `raise_event` で `OnPastaSetSaveVariable` を送る。references は `["pasta_talk_interval_min","15","number"]` と `["pasta_talk_interval_max","15","number"]`。値は次のトークの時刻を決めるたびに読み直される。最初の 1 回は前の設定で決めた時刻を待つ。保存変数なので次の起動にも残る。測り終えたら戻すか、検体を使い捨てにする。
- 間隔を短くしても、トークの選び方は本番と同じ。
  - 通常 73・スキット 17・季節は月 3 本か行事 2 本で、重み付きシャッフルで順に使う。季節の分は数分で同じ物が繰り返される。
  - 正時の 30 秒前からはランダムトークを控え、正時に時報が出る。時報の後は min 秒数え直す。
- 確かめていないこと:
  - 1 本のトークが 15 秒を超えたときの扱い（次の時刻が来た時に後回しか割り込みか）。これは areka 次第。
  - 季節・行事のトークと起動の挨拶は日付で変わるので、測る日によって中身の組み合わせが変わる。

## 2026-12-09 棚卸54の再測定（main 57d06c26）
- **前提の変化**: `windows-rs-migration` が着地した（`windows` 0.62 をやめ、クレートごとの束縛 `bindings.rs` へ移った）。この spec が待っていた理由は消えた。移行が直したのは檻 `alloc_talk_tests.rs` の kanade の状態の答えの待ち（返信端が放されるまで待つ・18 行）だけで、直しの候補のファイルの場所は変わっていない。字の絵の `bake_tile`（`viewbox_draw_record.rs:277`）の `CreateBitmap` は emo-text の束縛を通る形になった。
- **触るファイル（直しの先は帰属で決まる・候補）**: 檻＝`crates/areka/src/runtime_tests/alloc_talk_tests.rs`（735 行・足す道は兄弟の新しいファイルへ）・`alloc_idle_tests.rs`（554）・`spine.rs`（721）。トークの道＝emo-text の `state_decoration.rs`・`choice.rs`（778）・`actor_box.rs`・`actor_held.rs`・`lookahead.rs`・`talk_owner.rs`、`areka-runtime` の `balloon_visibility_phase.rs`（940＝足すなら新しいファイルへ）・`balloon_visibility_held.rs`、`areka-sakura` の `drive.rs`、`areka-actor` の `spawn.rs`、`areka-ghost` の `dispatcher.rs`、kanade の `shiori/real.rs`・`actor.rs`（888）・`schedule/choice.rs`・`schedule/balloon_events.rs`、字の絵の `viewbox_draw_record.rs`・`viewbox_draw.rs`・`draw_line_store.rs`・`viewbox_draw_decoration.rs`、SHIORI の往復の `areka-shiori-client/src/process_host.rs`。道具＝`tools/perf/heap-trace.ps1`・`heap-map.py`。新しい Win32 の呼び出しが要れば、そのクレートの束縛の指示書（`crates/tool-bindings/src/<クレート>.txt`）と `bindings.rs` も。クレートの依存は増えない。
- **規模**: 12〜18 タスクのまま（10 分で測る仕掛け 3〜4・帰属 1〜2・檻の 5 つの道 3〜5・直し 3〜6・1 時間の判定 1）。1 ウェーブに収まる。
- **先に要るもの**: 働きの上では無い。ヒープの記録（`heap-trace.ps1 -Broker`）は管理者の権限が要り、仲介役のタスク `areka-heap-trace` は 2026-12-08 から無効＝記録の前に開発者に管理者の端末で `schtasks /change /tn areka-heap-trace /enable` を打ってもらう。檻（cargo のテスト）と 1 時間の走り（`mem verdict`）は仲介役なしで回せる。
- **走りの扱い**: メモリを見るだけの走り（10 分の仕掛け・ヒープの記録・1 時間の走り）は、静かな机も前後の全体テストの比べも要らない。1 時間の走りは完了の判定の 1 回だけ。
- **重なり**: v0.3.0 の 6 本とは、確かな触る先（檻・道具）では重ならない。直しの先の候補のうち `viewbox_draw.rs`・`actor_box.rs` は `text-reveal-fade` の触るファイル。同じウェーブのあいだに帰属がそこを指したら、そのファイルは直さずに相手の spec へ申し送り、着地の後に直す。
- **優先度の区分**: B（待機のメモリのリーク）。**要件定義のモデル**: Opus（今のスレッドとアクターの上の直しで、新しい境界も並行の保証も作らない）。
- **分割の案**: 無し。ウェーブごとに 1 席の調べとして回すときも、完了の基準（`areka_steps=0` と `settled`）は変えない。1 ウェーブで届かなかった段は、帰属を書いて次の調べの spec へ起票する。**まとめ**: 無し。
- **見つけた穴**: `[profile.release]` に `debug` が無く、ヒープの記録の留め具は番地だけで関数の名が出ない。持ち主を名で決めるには、組むときの環境変数 `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で測りの実行体を作る（`tools/perf/perf-loop.build.ps1` と同じ手・`Cargo.toml` は直さない）。Upstream / Downstream の「移行の着地の後に取る」は済んだ。
