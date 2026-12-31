# 設計の検証: anim-script-control

2026-12-30 に、`design.md`・`requirements.md`・`research.md` を今のコード（`5d188c2`。`crates/` は設計の基準 `51b6da6` と同じ）と、上流と隣の設計 3 本（`seriko-script-triggers`・`talk-flow-tags`・`check-script-arg-checks`）に突き合わせた。確かめ方はコードを読むことだけで、ビルドもテストも走らせていない。SSP の動きも測っていない。

## 設計レビューの要約

設計の骨組みは今のコードと合っている。待ちを 1 回だけ解く作り、一時停止を時計の写しで読む作り、ずれと足した絵を `PatternState` に載せる作りは、どれもコードを追って成り立つことを確かめた。直す必要があるのは、待ちの合計が 0 の `bind+always` を `clear` した後の戻り方の 1 件である。直す所は 1 つの関数に収まり、ほかの部品の設計は変わらない。

## 重大な指摘（1 件）

### 🔴 重大な指摘 1: 待ちの合計が 0 の `bind+always` は、`clear` の後に着せ替えを付け直しても絵が戻らない

- **問題**: 設計は、再生の表に載らない `always` も `clear` で「消えている」（`Cell::Blank`）にし、これを外すのは `Reshown`（同じ番号の面の出し直し）だけとする。着せ替えの付け直しでは、次の 2 つのどちらも「消えている」を外さない。
  - `drop_residual_frames`（`crates/areka-seriko/src/state.rs:667`）は、`pattern.holds` が偽なら何もしない。`holds` は `Blank` に偽を返す（`crates/areka-emo-compose/src/pattern.rs` の `holds`）。
  - `renew_dressed`（`crates/areka-seriko/src/looper_bind.rs:63`）は、再生の表の animation だけを見る。待ちの合計が 0 の `bind+always` は表に載らず、ほかに着せ替えの組み合わせが無い表では `has_bound()` が偽なので、頭で戻る（`table_combination_tests.rs` の `empty_and_zero_lap_combinations_fall_to_the_single_word_warns`）。
- **影響**: 1 枚絵の `bind+always` の着せ替えを台本で `clear` すると、利用者が着せ替えを外して付け直しても絵が出ない。面を出すまで続く。要件 2.5 は、`bind+always` を付け直したときに始めると書く。表に載る `bind+always` は、始め直した再生が欄を上書きするので問題ない。
- **直し方**: `drop_residual_frames` で、外れた番号の欄が `Cell::Blank` のときも `pattern.remove(id)` を呼ぶ。除去の記録は、今と同じくコマを取り除いたときだけ残す。外れた着せ替えは合成が描かないので、外した時点の絵は変わらない。変更の一覧に `state.rs`（968 行・2〜3 行の増）を足し、`looper_control_tests.rs` に「合計 0 の `bind+always` を `clear` → 外す → 付ける → 合成の計画に絵が在る」を足す。
- **要件**: 2.5・1.4（決め 17）
- **設計の箇所**: 「評価の中での操作」の `Clear`・`Reshown` の行、「Modified Files」

## 良い点

- **待ちを解く責めを、使い切りの札 1 枚に集めた。** 腕のどの戻り方でも、受信箱が消えても、札が落ちて 1 回だけ解ける。`compile` と受け口が同じ関数で判定するので、区切りと札の数がそろう。終わる所ごとに知らせを書く形と違い、後から終わり方が増えても漏れない。
- **一時停止を、時計をずらした写し `as_of` で読む。** 今の経過の式と部品の起点の計算を変えずに済む。当て終えた時刻も一緒にずらすので、刻みより遅れて届いた `pause` の後に再開しても、働きのコマを 2 度当てない。

## 軽微な指摘

1. **中断位置の計算が、待つ指令の区切りを知らない。** `crates/areka-sakura/src/break_position.rs:105〜110` は、区切りの後で前の字の時刻を捨てるために、`TimedTiming::holds_for_release` を直に呼ぶ。設計は判定を 1 つの関数に寄せると書くが、このファイルを挙げていない。`\![*]\i[1,wait]あい` のように長さ 0 の字の後で待つと、後ろの字の時刻が最大 1 字分ずれ、待ちの後の中断位置が 1 字違いうる（要件 6.6）。
   - 直し方: ここも新しい `holds_for_release(name, raw_args)` を呼ぶ。「Modified Files」に足し、`break_position_tests.rs` の綴りの一覧（309〜313 行の `--event` の並び）に `\i[1,wait]` と `\__w[animation,1]` を足す。
2. **面の切り替えで解く時刻は、いつも `seen_through` になる。** 「設計で決めたこと」の 4 は、控えから引けないのは「同じ合図の中で控えが空になった場合だけ」と書く。しかし `on_surface_changed`（`looper_stage.rs:18〜55`）・`stop_slot_kind`・`retain_scopes` は、再生を捨てるときに `CellHistory` へ何も足さない。面の切り替え・隠す・シェルの差し替えでは、必ず控えが無い。差は、刻みが先に進んでいた分（ふつうは 16 ミリ秒まで）である。
   - 直し方: 決めの 4 と「待ちの控え」の表に、この 3 つの場合を書く。要件 6.4 の「その時刻」に合わせるなら、`on_surface_changed` が受ける `at` を、捨てる再生の控えとして足す。
3. **`emit_waiting` が、トークの物を送った印を立てると書いていない。** 今の `deliver` は `started` を真にする（`actor_sink.rs:157`）。印が立たないと、待つ指令だけの台本で `TalkEnded` が送られず、受信箱のトークの列の容量が返らない。
   - 直し方: 「`SerikoGate`」の `emit_waiting` の説明に、`started` を真にすると書く。`seriko_gate_tests.rs` か `actor_sink` のテストで、待つ合図だけを送った複製が落ちたときに `TalkEnded` が 1 件届くことを見る。
4. **足した面の中の部品が動く場合がある。** 「描けない場合」は、足した面の中の部品が経過 0 のまま動かないと書く。部品の欄は、部品のサーフェスの番号 1 つにつき 1 つである（`pattern.rs` の `parts`・`plan.rs` の `Level::part_key`）。今の面の中に同じ番号の部品が見えていれば、足した側もその時計で動く。足した面そのものが今の面の部品として見えている場合も同じである。
   - 直し方: 説明と §8 の文を「今の面に同じ部品が見えていれば一緒に動き、見えていなければ経過 0 の絵のまま」に直す。
5. **隠すとき、`PatternState` は捨てられない。** 「面を出したとき」は、隠れれば今の道が `PatternState` を捨てると書く。`ScopeStates::apply` の `Hide` は欄を消さず（`state.rs:300〜316`）、次に面を出すときに消える。隠れている間は描かないので、見える結果は変わらない。
   - 直し方: 文を「次に面を出すときに捨てる」に直す。隠れたスコープへ `\s[-1]` が続くと「台本の層が在る」が真のまま `Reshown` を呼ぶので、面が無ければ呼ばないと書く。
6. **結線の無い起動の受け口を写した所が残る。** `ghost_quit_logsink_tests.rs:55〜63` は「LogSink 側の起動と同じ sink の組」として `DiscardSink` と空の `parallel_sinks` を書く。`boot_config.rs:737〜740` と、`areka-runtime/src/lib.rs`・`ghost_session.rs`・`areka-ghost/src/runtime.rs` の説明も `DiscardSink` と書く。
   - 直し方: 「直すテスト」の表にこのテストを足し、説明の行も `UnheldReleaseSink` に直すと書く。

## 確かめて、問題が無かった所

> 今の形: 本体の `body_systems.rs` と、その中の `DiscardSink` は無い。本体の受け口は、機能の側が `areka-interface` の `ScriptCueSinks` へ自分で登録する。

| 見た所 | 結果 |
|---|---|
| dola の解き（`runtime.rs:259〜275・369〜390`） | 区切りより先に届いた解きを 1 つだけ覚え、区切りに着いたら使う。2 回目の解きは次の区切りに当たるので、札を 1 枚に限る設計は要る。発火時刻と同じ時刻の解きでは起点が動かない |
| `begin_talk`・`begin_flow`・`bind_release_line` の順（`dispatcher.rs:380〜420・566〜590・641〜645`） | 送り口は最初の伝言より前に、主と流れの両方の受け口へ渡る。流れの識別は複製の直後に渡る。`SerikoGate` の複製が送り口を写せば、区間の流れでも札を作れる |
| 主と流れでの判定の一致（`compile.rs`・`parallel.rs`） | 読み捨てたタグは、合図も区切りも積まない。区間の中の区切りは区間の表に入る。`talk-flow-tags` の同時発話の区間でも、待つ指令の合図は今のスコープの 1 つだけなので、区切りと札は 1 対 1 のままである |
| 結線の無い起動（`boot_config.rs:744〜763`） | 受け口は `LogSink` と `DiscardSink` だけで、流れの受け口は空である。設計の 2 か所の差し替えで、どちらの流れも解ける。`body_systems.rs:102` の `DiscardSink` は、結線の在る起動で本体が無いときの物なので触らなくてよい |
| `Playback` の時計を読む所 | `started_at`・`acts_through`・`pace` を読む所を全部引いた。設計の表に漏れは無い |
| 部品の起点（`origin.rs`・`parts_walk.rs`） | 起点を使うのは、新しく見えた部品を構えるときだけである。止めた再生を写しで読んでも、見えている部品の時計は作り直されない |
| `PatternState` の欄 | メモの鍵・変化の判定・`copy_from`・`is_empty`・性能の記録の鍵について、設計の説明はコードと合う。着せ替えの変化と部品の作り直しは、番号ごとの欄だけを触るので、台本の層は残る |
| 共有の表を通さない道（`looper.rs` の据える所・`looper_refresh.rs`） | 作り直しは今も共有の表を通らない。刻みで `unshared_copy` を使っても、作業の表は共有されない |
| 土台の置き換え（`plan_base.rs` の `winner`・`root_base`） | 前面の塊の最後の `base` が勝つので、足した絵を最後に積めば台本の指定が勝つ。`root_base` でも同じ関数を呼ぶ必要が在るのは、設計のとおりである |
| 自然な終わりを知らせる刻み（`areka-runtime/src/lib.rs:761`） | seriko の刻みは画面の更新と別のスレッドで 16 ミリ秒ごとに来る。窓を隠しても待ちが解ける |
| `\__w` の合図の時刻と直前の刻み | 合図より先に刻みが進み、その間に終わった相手は「再生していない」になる。待たずに進むだけで、止まらない |
| 上流と隣の名前 | `ScriptStart`・`refresh_for`・`seen_through`・`AnimationPicks::pick`、`ArgFaults`・`command_args`・`command_points`・`command_faults`、`\__w` の腕の分け方は、3 本の設計と合う |
| 依存の向きと行数 | `areka-talk` を `areka-seriko` の通常の依存に移しても循環しない。「今」の行数は実測と合い、どのファイルも見込みは 1,000 行に収まる |

## 最終判定: GO

**理由**: 要件 9 件に応える部品がそろい、台本を止めたままにする道は見つからなかった。重大な指摘 1 は 1 つの関数の数行で直り、作りを変えない。上流が未実装なので、設計が書くとおり、着手の前に引き直すことが条件になる。

**次の段階**:

1. 設計の話し合いで、重大な指摘 1 と軽微な指摘 1〜6 を `design.md` に反映し、Open Questions の 5 件を決める。
2. `/kiro-spec-tasks anim-script-control` へ進む。
3. `seriko-script-triggers` の着地の後、実装の前に `/kiro-validate-design` で引き直す。

## 確かめていないこと

- ビルドとテスト。設計が書く「先に書くテスト」（待ち 0 の `always` を `stop` した後の絵）の結果も含む。
- SSP の動き（`design.md` の「測る事」の 12 行）と、Windows の実機での見え方。
- 正典（ukadoc）の本文。要件が引用した文をそのまま使った。
- 上流と隣の 3 本の実装（まだコードが無い）。設計の文だけを、この spec が使う所にしぼって読んだ。
