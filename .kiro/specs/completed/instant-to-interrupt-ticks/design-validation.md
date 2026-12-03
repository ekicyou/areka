# 設計の検証: instant-to-interrupt-ticks

- 対象: `design.md`（コミット `37fe08d42` の時点）
- 照らした物: `requirements.md`（範囲の正本）・`research.md`・steering（`product.md`・`tech.md`・`structure.md`）・コード
- 判定: **GO**（直すべき点 1 件を設計の議論へ渡す）

## Design Review Summary

設計は要件で絞った範囲（dola の時刻と別の時計が出会う所）にそのまま沿い、`tick_wake` の口の型の付け替えと長さの口 `arm_after` の 1 つの追加だけで済ませている。新しい部品・依存・失敗の経路を作らず、錠なしの原子操作・最も早い 1 つ・到来で倒す・`decide_tick_with` の差し込み口という今の形を保つ。呼び手の一覧はコードと突き合わせて漏れが無く、実装へ進める。ただし、写し替えの遅れが無いことを示すテスト（要件 4.4）は、共有の締め切りが付け替えの後に偽の小さな時刻で汚れるため、今の書き方では見分ける力が保証されない。

## Critical Issues

🔴 **Critical Issue 1**: 遅れの無いことのテスト（I-1・I-2）が、ほかのテストの偽の時刻の締め切りで偽の緑になりうる
**Concern**: 付け替えの後は、相を回すテスト（`balloon_visibility_phase_tests.rs`・`balloon_visibility_lifecycle_e2e_tests.rs`・`frame_text_advance_tests.rs`・`frame_drain_text_tests.rs`・`frame_reset_hold_tests.rs` など、錠を取らない物）が、偽のフレームの時刻（`at_ms(1_000)` 前後）から作った小さな締め切りを共有の `GLOBAL` へ預けるようになる。`fetch_min` は最も早い 1 つを残すので、I-1・I-2 の `take(at_ms(1_250)).deadline_due` は、調べたい相が `at_ms(1_250)` を預けなくても（例えば `arm_after` で本物の「今」から預けても）ほかのテストの締め切りで真になりうる。設計の「到来は偽のフレームの時刻から作った締め切りが来たことを示す」（Testing Strategy の I-1）は、錠を取るのが I-1・I-2 だけでは成り立たない。今は相が `Instant::now() + 待ち` を預けるので、この種の汚れは付け替えで新しく生まれる。
**Impact**: 要件 4.4 の証拠が、並列に走るテストの順しだいで中身の無い緑になる。退行（相が再び「今」から写し替える形）を見逃す。
**Suggestion**: 次のどちらか（併用も可）。(a) I-1・I-2 の偽のフレームの時刻を、ほかのテストが使わない範囲（例: 大きな負の `TimePoint`）に置く。そうすると自分の締め切りが共有の中で最も早くなり、`take(締め切り − 1 tick)` が未到来・`take(締め切り)` が到来、の両側まで主張できる。(b) 預ける時刻を返す純判断（例: 残りでなく預ける `TimePoint` を返す形、または `frame_now + wait == at` を確かめる単体テスト）を置き、遅れの無いことの本体はそちらで示し、I-1・I-2 は配線の確かめに留める。
**Traceability**: 4.4, 1.3（4.2・4.3 にも関わる）
**Evidence**: design.md「Testing Strategy」の Integration Tests（I-1・I-2）と、その下の共有の実体の段落

## Design Strengths

1. **口の型の付け替えに閉じた最小の形**: `tick_wake` の締め切りを `TimePoint::as_ticks()` の `AtomicI64` で持ち、`epoch`／`OnceLock<Instant>`／`to_nanos` を消す。dola の物差しはプロセスをまたいで同じなので基準点が要らない、という理由づけが正しく、番兵の頭打ち（`i64::MAX - 1`）と過去の締め切りの到来も今と同じ不変条件で保つ。dola の公開の口（`TimePoint + TimeSpan` の飽和・`TryFrom<Duration> for TimeSpan` の丸め・`TimeSpan::MAX`）はコードのとおりで、dola に口を足さない。
2. **呼び手の振り分けが要件の議論の決めどおりで漏れが無い**: dola の締め切りの 2 か所（`balloon_visibility_phase.rs` の 2 行・`frame/scale_text.rs`）はフレームの時刻＋残りで `arm_deadline(TimePoint)`、dola と関係ない呼び手（ツールチップの `system.rs`・`mod.rs`、`char_watch.rs`、`tooltip_demo.rs` の 4 か所）は `arm_after(Duration)`。`areka-input` の本番が dola を引かずに済み、`tech.md` の「`areka-input` は `[dev-dependencies]` でだけ引く」と食い違わない。`tick_gate_config_producers_tests.rs` の綴りの見張りも付け替えの後に当たる。

## コードと突き合わせた結果

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| `tick_wake` の口を使う所の一覧（本番・examples・テスト） | `arm_deadline`・`tick_wake::take`・`decide_tick(` を `crates/` 全体で grep | 設計の File Structure Plan の一覧と一致（漏れなし） |
| `decide_tick` の本番の呼び手は `tick_one_frame` の 1 か所 | `crates/wintf/src/runtime/tick_bridge.rs:201` | 一致 |
| `FrameTime` は `dola::now()` で進み、判定の後に更新される | `crates/wintf/src/ecs/world/mod.rs:114`・`:570`（`try_tick_world` の中） | 一致。相の「フレームの時刻＋残り」は判定の「今」と同じ物差し |
| dola の公開の口（`TimePoint + TimeSpan` 飽和・`TryFrom<Duration>` の丸め・`TimeSpan::MAX`・`dola::now`・`time::testing`） | `crates/dola/src/time/{point,convert,span,testing,mod}.rs`・`lib.rs` | 一致。`testing` は `test-support` 機能の下で、wintf・areka-runtime・areka-input・areka-emo-text の `[dev-dependencies]` は既に有効 |
| `head_wait` は `Option<TimeSpan>` を返し、フレームの時刻が無ければ `None` | `crates/areka-runtime/src/balloon_visibility_held.rs:31` | 一致 |
| `char_watch.rs` の期限は常に未来（`until_ms > now_ms`） | `crates/areka-input/src/char_watch.rs:246-250` | 一致（`Duration::from_millis(until_ms - now_ms)` はそのまま使える） |
| `frame::test_support` は crate の中のテストから見える | `crates/areka-runtime/src/frame.rs:256-258`（`#[cfg(any(test, feature = "test-support"))] pub mod test_support`） | 一致 |
| `QueryUnbiasedInterruptTimePrecise` の系統を呼ぶのは `clock.rs` だけ | `tech.md` の dola の節と `crates/dola/src/time/clock.rs` | 一致（この spec は新しい呼び出しを足さない） |

## 小さな指摘（議題にしなくてよい）

- 要件 5.5 の行「触るファイルは最大 831 行」は、錠を移す先の `crates/areka-runtime/src/frame_test_support.rs`（939 行）を数えていない。数行の追加なので 1,000 行の番人は赤にならないが、追加は錠と短い説明だけに留める。
- `arm_after` で預けた締め切りも眠りの間を数えなくなる点は、設計の Open Questions に書かれており、要件 2.2（呼び手の時計と型は変えない）とは食い違わない。

## Final Assessment

- **Decision**: **GO**
- **Rationale**: 既存の構造・依存の向き・要件の範囲に食い違いが無く、口の型の付け替えで要件 1〜3・5 を満たす道筋が明確である。残る問題は要件 4.4 のテストの書き方 1 件で、設計の議論で (a) か (b) を選べば足り、設計の骨組みは変わらない。
- **Next Steps**: 設計の議論（`/kiro-design-discussion instant-to-interrupt-ticks`）で Critical Issue 1 の直し方を決めて `design.md` の Testing Strategy へ反映し、その後 `/kiro-spec-tasks instant-to-interrupt-ticks` へ進む。
