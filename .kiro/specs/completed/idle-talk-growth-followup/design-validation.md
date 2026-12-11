# 設計の検証: idle-talk-growth-followup

- 対象: `design.md`（2026-12-11 生成）・`requirements.md`（承認済み）・`research.md`
- 進め方: `kiro-validate-design`（Analysis → Critical Issues → Strengths → GO/NO-GO）。対話なしで判定まで出す。
- 道具との突き合わせ: `tools/perf/heap_map.py`・`heap-map.py`・`heap_map_selftest.py`・`heap-trace.ps1`・`heap-trace-broker.ps1`・`talk-rig.ps1`・`talk_rig.py`・`perf-loop.ps1` と `crates/areka-kanade/src/schedule/steady.rs` を今の作業木で読んだ。

## Design Review Summary

設計は、核 `heap_map.py` を純粋なまま延ばし、トークの読みを別の純粋な核 `heap_talks.py` に分け、段の式と既存の 4 ファイルの文字を変えない形で、要件 1〜7 の全項目を部品へ割り付けている。道具の文の読み手と全体テストへの載せ方も今のコードと合っている。重い欠陥はないが、「増える塊」の規則に再確保と作り替えで育つ入れ物が映らない死角があり、読みの速さの分かれ道には、どちらの道でも届かないときに早く裁定へ進む判定がない。この 2 つは完了の判定（6.4）と 5 分の要件（1.7）に効くので、設計の討議で直してから実装へ進めるのがよい。

### 道具との突き合わせで確かめた事実

- `HEAP-MAP RESULT` の欄を字面で読むのは `talk_rig.py` の `read_heap`（`code`・`steps`・`lost_buffers`・`lost_events`・`missing`）だけで、`parse_fields` は欄を名前で引く。末尾に欄を足しても壊れない（設計の Revalidation Triggers のとおり）。
- `TALK-RIG STACK` と `HEAP-MAP SCANNED`／`HEAP-MAP READ` は、`git grep` の範囲（tools・.claude・doc ほか）では出している道具の外に読み手がない。廃止と欄の追加は安全。
- `perf-loop.ps1` の自己較正は `$SELFTEST_TOOLS` の各行を回し、終了コードだけで判定する（`$result.Code -eq 0`）。`heap-trace.ps1 -SelfTest` と `talk-rig.ps1 -SelfTest` の 2 行の追加はそのまま動く。エージェントの定義にある「13 本」はスケジュールの数で、この表の行の数ではない。
- `event="steady_talk"` は `steady.rs` の 3 か所（412・622・798 行）で出ており、どれもトークの再生の始まり。閉じの `"` まで含めた照合で `_replace`・`_done`・`_done_close` を除けるので、周期の区切りの読みは成り立つ。
- 窓 4＋5 分: `Get-LatestStopSec` は 60＋240＋300＋120＝720 秒、`STOP_FLUSH_SEC` の 60 を足して 780 秒で、rig の上限 780 秒と等しい（比べは `-gt` なので通る）。余りは 0 秒なので、`heap-trace.ps1` の定数を変えると窓が通らなくなることを `talk-rig.ps1 -SelfTest` の `Get-WindowArgsReason 4 5 'rig'` の場合で固定しておくのがよい（設計の試験の項にすでにある）。
- 仲介役の経路つきの記録は `-stackwalk HeapAlloc+HeapRealloc` で、`HeapFree` には経路がない。`HeapFree` の欄は `__Reserved` で大きさを持たず、窓の前の解放の大きさが分かるのは `HeapRealloc` の `OldSize` のときだけという設計の前提は、自己較正の見本（`case_realloc`）とも合っている。
- `heap-map-extents.txt` の `live_kb` を読む道具はない（`talk_rig.py` が読むのは `extents_kb`）。`live_kb` の意味を「窓の始めからの差」に変えても、ほかの道具に影響しない。

## Critical Issues

🔴 **Critical Issue 1**: 「増える塊」の規則に、再確保と作り替えで育つ入れ物が映らない
**Concern**: 核の `_alloc` は `HeapRealloc` の新しい塊を、再確保の時刻を確保の時刻とした新しい生き残りとして持つ。`Vec` の再確保や `hashbrown` の作り替え（新しい表を取って古い表を返す）で、トークごとに 1 つの入れ物が大きくなっても、窓の終わりに残るのは最後の塊 1 つだけになる。まとめの鍵に大きさが入っているので、この塊は `once` か `high-water` と印づけられ、`growing` には決してならない。
**Impact**: 解放の仕組みがなく増え続ける入れ物は、最もよくあるリークの形である。それなのに `growing_areka_groups=0` が出て、6.4 の「増える areka の側の塊が無い」の根拠に使われうる。`high-water` は 6.2 の「上限のある一時の高水位」の候補として読まれるので、判定を偽の緑へ寄せる向きに働く。
**Suggestion**: 次のどれかを設計に足す。⑴ 生き残りの行に、再確保か同じ経路の作り替えで置き換わった回数と最初の確保の周期を載せる（`realloc_chain=<n> first_cycle=<k>`）。⑵ まとめに、大きさを外した（種別・経路の名前）の鍵で、周期をまたいで置き換わりながら大きさが増えたものを `growing` と同じ重さの印（例 `grown`）にする規則を足す。⑶ どちらも採らないなら、この死角を書き出しの `rule` の行と完了の判定に明記し、`growing_areka_groups=0` だけを 6.4 の根拠にしない。自己較正に「同じ経路で 3 周期にわたって再確保で大きくなる塊」の場合を足す。
**Traceability**: 1.3・3.2・6.2・6.4
**Evidence**: design.md「TalkReading」の「まとめの鍵」「印の規則」、「HeapMapCore」の「生き残り＝読み終えた時の `_live` の全部」、Data Models の `heap-map-talks.txt`、CompletionJudgment

🔴 **Critical Issue 2**: 読みの速さの分かれ道に、どちらの道でも届かないときの短絡がない
**Concern**: 分かれ道 P（Python の行の解きを軽くする）は ⑶ の Python の分だけを、分かれ道 S（記号を外して DbgHelp で解く）は ⑴−⑵ の記号の分だけを削る。⑵（記号なしの xperf の dumper の単独の流し）だけで 300 秒を超えるなら、どちらを当てても 1.7 には届かない。それでも今の流れ図では、片方を当て、次にもう片方を「1 回試す」まで進んでしまう。research には、6.4 GB の ETL で記号なしの dumper が 90 秒のあいだ 1 行も出さなかったという観測がすでにある。さらに、経路を全部の確保に結ぶので、今の「待つ確保が無ければ `Stack` の行を解かない」速い道は効かなくなる。今の読みは 889 秒。
**Impact**: 届かないと決まっている分かれ道の実装（`heap_symbols.py` の DbgHelp の呼び出しなど）に手間をかけたうえで、裁定（1.7）を仰ぐのが遅れる。
**Suggestion**: 流れ図の頭に判定を 1 つ足す。⑵ ≥ 300 秒なら、どの分かれ道も当てずに 3 つの数を添えてすぐ裁定を仰ぐ。⑴ と ⑵ は道具の直しに依らない（xperf を捨て先へ流すだけ）ので、正しさの直しを待たず、最初の記録が取れた時点で（読みの直しと並べて）先に測る順にする。
**Traceability**: 1.7
**Evidence**: design.md System Flows「読みの速さの分かれ道」の流れ図と判定の規則、ReadSpeedBranch、HeapMapCore の Implementation Notes「速い道は効かなくなる」、research.md の 1.7 の行と速さの節

🔴 **Critical Issue 3**: ETL の 0 と `Start time (UTC)` の一致の確かめ方が設計に無い
**Concern**: research は「最初の記録で一度だけ目印で確かめ、合わなければ目印の中央値で合わせる」と決めている。ところが design の `TimeBase.source` は `"tracestats"` だけで、合わせの補正の道がない。`zero_checked=<0|1>` の欄はあるが、何を目印にし、どの差までを一致とし、外れたらどうするか（欠けで止めるのか、補正するのか）が決まっていない。`check_alignment` の範囲（`trace_start_utc` の 600 秒の幅）は粗く、数秒のずれは捕まえられない。
**Impact**: トークの始まりの直後には、台本の受け取りなどの確保がまとまって起きる。数秒のずれで、これらがまとめて前の周期へ入る。周期の並びと `growing`／`high-water` の境（最後の 2 周期）が動くので、1.9 の「対応の取り方と見込みの誤差を書く」が手順として閉じない。
**Suggestion**: 目印（例: 窓の中の各トークの始まりの直後にある、台本の受け取りの経路を持つ areka の確保の時刻と `steady_talk` の時刻の差）、一致とみなす幅（例: 50 ms）、外れたときの扱い（差の中央値で `TimeBase` を補正し、`source=tracestats+marker` と補正の量を書く。目印が取れなければ `zero_checked=0` のまま進み、記録に書く）を TalkReading に足す。自己較正に、ずれのある見本と補正の場合を足す。
**Traceability**: 1.8・1.9
**Evidence**: design.md「TalkReading」の時刻の対応と範囲の確かめ、`TimeBase`、Data Models の `heap-map-survivors.txt` の `alignment` の行、research.md「Decision: 時刻の対応は tracestats の Start time (UTC)」と Risks の最後の行

## Design Strengths

1. **段の式と既存の書き出しを守る形が強い**: 新しい書き出しは段とは別の道（`_live`）から作る。`--run-dir` がなければ 4 ファイルを 1 字も変えないことと、既存の自己較正の期待の文字が変わらないことを事後の条件と試験に置いている。1.4・6.3 を機械で守れる。依存の向き（入口 → `heap_talks` → 核）と、核が `run.log` と実時計を知らない分け方も、今の「核は純粋・入口が起こし役」の形にそのまま乗っている。
2. **道具の文の読み手と全体テストの載せ方を今のコードに合わせている**: `talk_rig.py` が読む欄の名前と並びを変えず、末尾に足すだけにしている。廃止する `TALK-RIG STACK` と欄を足す `HEAP-MAP SCANNED` は、読み手が無いことを変える前に確かめる手順を持つ。自己較正は終了コードで判定する `$SELFTEST_TOOLS` へ 2 行足すだけで、仲介役は変えない（変える道は Revalidation Triggers と 7.3 の後半の入れ直しに結んである）。

## Final Assessment

**Decision**: GO

**Rationale**: 今のアーキテクチャとの食い違いはなく、要件 1〜7 のすべてに部品と手順が割り付けられている。道具の文・欄・全体テストへの載せ方も今のコードで裏が取れた。3 件は、規則の死角の塞ぎ、流れ図の短絡、目印の手順の追加で、どれも設計の文と自己較正の場合を足せば閉じる。作りの方向を変える必要はない。

**Next Steps**:
1. 設計の討議（`kiro-design-discussion`）で Critical Issue 1〜3 を議題にし、design.md の TalkReading・HeapMapCore・System Flows・Testing Strategy に反映する。討議の議題には、design.md の Open Questions 1〜9 も入れる。
2. 反映の後に `/kiro-spec-tasks idle-talk-growth-followup` でタスクを作る。⑴ と ⑵ の測り（Critical Issue 2）は、読みの直しと並べられる早いタスクに置く。
