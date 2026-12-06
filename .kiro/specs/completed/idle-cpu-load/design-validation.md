# 設計の検証: idle-cpu-load

- 対象: `.kiro/specs/idle-cpu-load/design.md`（requirements.md・research.md・steering と突き合わせ）
- 日付: 2026-12-05
- 方式: kiro-validate-design（非対話）。設計が直しの中身を決めず、測り方・印・判定の手順・直しの候補の順だけを決めることは開発者の決めなので、欠けとして扱わない。

## 設計の検証のまとめ

既存の道具（`invoke-perf-run.ps1`・`perf-loop`・`perf_ledger_goal.py`・係 4 つ）と既存の印（`tick_diag.rs` の前置ガードの型・`thread_registry`）を延ばす形で、新しい依存は 0。境界・遡り表・データの形が揃っている。コードで確かめた所は、名前と場所が設計の記述と合っていた（`tick_one_frame_with`・`run_click_through`／`evaluate_targets`・`register_current_thread`・`single_threaded_schedules`・`WintfTaskPool::new`・`dispatch_message` の `SerikoMsg::Tick`・`GOAL_SCHEMA`／`GOAL_TEXT_TEMPLATE`・出力の根の `%LOCALAPPDATA%\areka-diag\perf-loop`・bevy_tasks 0.19.1 の `TaskPoolBuilder::on_thread_spawn`・bevy_ecs の実行器と `tree_system.rs` が `ComputeTaskPool::get_or_init(TaskPool::default)` で遅れて作ること）。ただし、内訳の算定の式 1 つと、SSP と同時に回す前提で採否・完了の物差しに残る穴 2 つは、タスクに落とす前に直す必要がある。

## 重大な課題

### 重大な課題 1: `ui_cpu_us` を「tick の中の CPU」として引いているが、実際は 1 秒窓ぜんたいの UI スレッドの CPU

- **問題**: 「内訳の区分と算定」の表は `tick_fixed` を「`[tick]` の `ui_cpu_us` の和 − apply − compose − present ＋ vblank」、`ui_outside_tick` を「`perf(thread)` の `ui` − `ui_cpu_us` の和 − clickthrough − apply」としている。しかし `crates/wintf/src/ecs/world/tick_diag.rs` の `maybe_close` は、窓が閉じるたびに `GetThreadTimes` の累積の差を取るので、`ui_cpu_us` は**窓のあいだに UI スレッドが使った CPU の全部**（メッセージの汲み上げの中の WUC の暗黙の反映・tick の外で回る `evaluate_targets` を含む）である。tick の中だけの CPU ではない。
- **影響**: `ui_outside_tick` はほぼ 0 か負になり、WUC の反映とクリック透過の費用が `tick_fixed` に入る。クリック透過は `tick_fixed` と `clickthrough` に二重に数えられる。`perf-analyze` は大きい区分から選ぶ（要件 6.1）ので、F1（刻みを省く門）が実際より大きく見えて選ばれやすくなり、要件 11.3（tick の固定費と SERIKO を分けて門の採否の根拠にする）の数が根拠にならない。
- **提案**: tick の中の CPU を別に採る。例: `[cost] cat=tick` の窓の行に、tick の前後で読んだ UI スレッドの CPU の差の和（`cpu_us=`。印が点いているときだけ `GetThreadTimes`／`QueryThreadCycleTime` を tick ごとに 2 回）を足す。そのうえで `tick_fixed = Σ cat=tick の cpu_us − (tick の中の apply・compose・present)`、`ui_outside_tick = perf(thread) の ui − Σ cat=tick の cpu_us − clickthrough − (tick の外の apply)` にする。印を足さないなら、`[tick]` の `wall_us`（tick の中だけの壁時計）を近似に使い、そう書く。`ui_cpu_us` を使うなら「UI スレッドの全体」として `perf(thread)` の `ui` と照らす検算の値に回す。
- **遡り**: 要件 3.1・3.3・6.1・11.3
- **根拠**: design.md「Data Models > 内訳の区分と算定」・「Existing Architecture Analysis」の表（`[tick] kind=window` の行）。コード `tick_diag.rs` の `ensure_ui_thread`／`maybe_close`。

### 重大な課題 2: SSP と同時の走りで、⑴ の p95 を 5% の比で比べると採否と完了がぶれで落ちる

- **問題**: 目標 `idle-cpu-load` は `[secondary_metrics]` を `draw-load-parity` と同じ（`frame_interval_p95_ms` を含む）にし、`perf-compare.py` の副指標の規則（`_ms` は A の平均の 1.05 倍まで＝`SECONDARY_RATIO_TOLERANCE = 0.05`）で交互の測りの採否と FINAL の「⑴〜⑶ が悪くなっていない」（要件 9.4）を決める。ところが本 spec の emo2 の走りは全部 SSP と同時で、その条件の ⑴ の p95 は brief で 883.7ms（最大 8,191ms）と、外の取り合いが疑われる大きなぶれを持つ（件 2）。
- **影響**: CPU を下げた良い直しが、⑴ のぶれだけで WORSE になって戻される。FINAL では ⑷a が通っても ⑴ の比で不合格になり、RANK へ戻って直す所の無い周を重ね、`max_no_gain_streak` か `max_iterations` で止まりかねない。要件 10 が「SSP と同時の ⑴ の合否は完了の条件にしない」とした趣旨とも合わない。
- **提案**: SSP と同時の走りの ⑴ には、ぶれを入れた物差しを置く。例: 前提 A8 と同じ形（`max(|A1−A2|, 10ms)` を超えて悪くなったときだけ悪化）を副指標の ⑴ にも使う鍵を目標の定義に足す（無ければ今の 5% の比＝`draw-load-parity` は変わらない）。FINAL の 9.4 の比べも、直す前の 2 本のぶれの幅を床にする。⑵ 追いつきの数・⑶ 確保の数は今の「増えないこと」のままでよい。
- **遡り**: 要件 6.3・6.4・9.4・9.6・10
- **根拠**: design.md「ループの目標」の表（`[primary_metric]`・`[secondary_metrics]` を同じ値に）と FINAL の段落、「判定の手順」の表。コード `tools/perf/perf-compare.py` の `SECONDARY_RATIO_TOLERANCE`。

### 重大な課題 3: 相手のプロセスの確かめが、自走のループの中で正しく止まる形になっていない

- **問題**: (a) 走りの前の確かめの失敗（`companion_absent`・`companion_ghost_mismatch`・`sample_version_mismatch`）を、既存の「静かでない」と同じ終了コード 2 に載せている。ループのスキルは 2 を `not_quiet` として 1 回やり直し、なお失敗なら TOOLFIX（道具を直す相）へ入り、`toolfix_fail` で `STOPPED reason=measure_failed` になる。SSP が落ちているだけの環境の問題で、係が道具を「直し」に行き、止まった理由も事実と違う語で残る。(b) SSP のゴーストと面は「SSP の MCP（`get_property`）か SSTP の `GetProperty`」で読むとあるが、`invoke-perf-run.procs.ps1` は PowerShell の道具で MCP を呼べない。`tools/` には SSTP を話す口がまだ無い。SSP 側の `ghost\master\pasta.dll` の場所の引き方（SSP の実行ファイルの場所とゴーストのフォルダ名）も書かれていない。
- **影響**: 開発者の承認なしに回るループ（要件 6.2）で、SSP が途中で閉じられたり別のゴーストに替わったりしたとき、ループが道具を書き換えたり、理由の分からないまま止まったりする。面 1002 の「SSP が面 1002 を出していたことを確かめる」（要件 2.3）は、道具が自動で読めないと手で埋めることになる。
- **提案**: (a) 相手の確かめの失敗には別の終了コード（例 5）と理由の語を割り当て、ループのスキルでは TOOLFIX へ入れず「環境の前提の欠け」として `STOPPED` に専用の理由（例 `companion_absent`）で止める（FINAL の理由の語に 1 つ足す）か、決まった回数だけ待って確かめ直す。(b) 道具が読む経路を SSTP（`EXECUTE SSTP/1.x`・`GetProperty[currentghost.…]`）に決め、`currentghost.path` などからゴーストの場所を引いて `pasta.dll` の sha256 を出す、と書く。MCP は手で回す面 1002 の面合わせ（areka 側の `\0\s[1002]\e`）だけに使う。
- **遡り**: 要件 1.5・1.8・2.3・6.2
- **根拠**: design.md「procs 採取」の Responsibilities と Implementation Notes、「Error Handling > Error Strategy」、前提 A2・A3。コード `tools/perf/perf-loop.common.ps1` の `$EXIT_NOT_QUIET = 2`、スキル `perf-loop-iteration` の終了コード 2 と TOOLFIX の規則。

## 設計のよい所

1. **既存の型をそのまま延ばしている**: 印は `tick_diag.rs` と同じ前置ガード（偽なら時刻も取らない・窓は次の記録で閉じる＝待機中に新しい起床を作らない）で、既存の行には触らない。目標の定義に足す鍵はどれも任意で、無ければ `draw-load-parity` の振る舞いと `goal-text` が字で同じになることを自己較正で確かめる。`invoke-perf-run.ps1`（921 行）を膨らませず dot-source の別ファイルに分けているのも、1,000 行の制約に合う。
2. **測りの組み立てが要件の文に忠実**: SSP を `cpu.csv` と同じ `Get-Counter` の呼び出しの同じ瞬間で採る（要件 1.7 の「同じ数え方」を構造で満たす）。印を出す走りと出さない走りを分けて印の費用を書き、完了の判定は印を出さない走りで取る。遡り表が要件の 1 項ごとに部品・契約・流れを示している。

## 最終の判定

- **判定: GO**（上の 3 つを設計討議で直すことを条件とする）
- **理由**: 構造（既存の道具と印を延ばす・集計を `idle-breakdown.py` の 1 か所に閉じる・ループの係を目標の定義から引く）は steering と既存の作りに合っており、作り直しは要らない。3 つの課題はどれも算定の式・目標の定義の鍵・終了コードと読みの経路の決めで、設計の中で局所に直せる。
- **次の手順**:
  1. 設計討議（`/kiro-design-discussion idle-cpu-load`）で、課題 1〜3 を議題にして design.md を直す。
  2. 直した後、`/kiro-spec-tasks idle-cpu-load` でタスクを作る。
