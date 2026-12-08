# 設計の検証: idle-alloc-churn

- 対象: `design.md`（2026-12-07 生成）・`requirements.md`（承認済み）・`research.md`・`brief.md`・steering
- 進め方: `kiro-validate-design`（Analysis → Critical Issues → Strengths → GO/NO-GO）。対話なしで判定まで出す。
- 突き合わせたコード（今の作業木）: `crates/areka-actor/src/spawn.rs`・`crates/areka-ghost/src/ticker.rs`・`crates/areka-runtime/src/lib.rs`・`crates/areka-seriko/src/actor.rs`・`crates/areka-emo-text/src/actor_present.rs`・`crates/areka-emo-compose/src/bind.rs`・`crates/areka-emo-present/src/presenter_budget_steady_state_tests.rs`・`crates/areka/src/runtime_tests/spine.rs`・各クレートの `Cargo.toml`

## 設計の検証の要約

設計は「測る道具 → 調べ → 作りの直し → 決定論の檻」の 4 段に分かれ、原因がまだ分からないことを正直に認めている。そのうえで、原因に依らず要る直し（要件 5・10）と、原因しだいの直しの枠（要件 4.1）を分けている。要の主張（数える仕掛けが届く dev 依存の線・`spawn_actor` の窓の引き継ぎ・`PresentCommand` の std の通り道・ticker のクロージャが `areka-runtime` 側にあること）は、コードで確かめて正しかった。ただし、文字の提示を早く抜ける作りの前提がコードと合っていない。また、トークの残骸の檻は高水位で残る容量を見られない。この 2 点と、UI 側のコマが進むフレームの持ち主の空きを、設計の議論で直す必要がある。

## 確かめた主張（根拠つき）

| 主張 | 結果 | 根拠 |
|---|---|---|
| `alloc_count` は既存の dev 依存の線で届き、`Cargo.lock` を変えない | 正しい | seriko・emo-text・runtime・wintf・areka・areka-actor・emo-compose・emo-present・placement の `[dev-dependencies]` に `log-capture-kit` が既にある |
| `spawn_actor` は捕捉の窓の受け手を子へ据えてから `info_span!("actor")` を作る | 正しい | `spawn.rs` の `inheritable`（`CaptureWindowMarker` に答えるかの判定）→ `set_default` → 区間 → フック → `body` の順 |
| loop-ticker は `spawn_actor` で起き、配る関数は `areka-runtime` にある（`areka-ghost` に触らずに済む） | 正しい | `ticker.rs:301` で `spawn_actor`、呼び手は `areka-runtime/src/lib.rs:690`。`send_tick` は `SerikoSink` の std `mpsc` の `send` |
| `PresentCommand` は std の `mpsc::channel` で運ぶ | 正しい | `areka-runtime/src/lib.rs:513`、`adapter.rs:108` の `Sender<PresentCommand>` |
| `BindSet` の中身を `Arc<[u32]>` にしても読み口は同じ | 正しい | `bind.rs` は `BindSet(Vec<u32>)` で、外へは `from_ids`・`contains`・`ids()` だけを出す |
| `present_frame` は初めに `FrameMemo` を問い、当たれば抜けられる | **合わない** | 下の重要な問題 1 |

## 重要な問題

🔴 **重要な問題 1: 文字の提示を早く抜ける作り（TextFrameIdle）の前提がコードと合っていない**

- **問題**: 設計は「`present_frame` は初めに `FrameMemo` を問い、当たれば作業の入れ物も引く鍵も作らずに抜ける」と書く。しかし今のコードの `FrameMemo` は、そうは使えない。
  - `FrameMemo` は場所ごとの物で、`present_actor` の途中（装着・解決・`ScaleContract`・原点の計算の後）で引かれる。
  - 鍵は配置の入力だけである。鍵の注記（`actor_present.rs:785` 付近）は「スクロール・原点・`\_l` の手動の位置は…鍵に入れない」と明記している。
  - 当たった後も、次が毎フレーム回る: `observe_visible`／`window_for`（スクロール）・`placed_markers`・`render_styled`（変わったかを返す）・`present_markers`・装置の変化での描き手の捨て。
- **影響**: 書かれたとおりに頭で抜けると、文字が進まないフレームのスクロールの止まりと再開、印の矢印の出し入れ、装置の作り直し、退いた描き手の片付けを飛ばす。これは要件 6.3（描画の結果を変えない）に反する。また 5.2 の「仕事をしない」の判定の範囲がぼやけたまま実装に入ることになる。
- **提案**: 「フレームの全体が変わらない」ことの鍵を設計で明示する。中身は `FrameKey`＋`ResolvedBalloonText`＋スクロールの状態＋出す印＋`ScaleContract`／原点＋装置の世代＋`retired_renders`／`box_sites` の空き。この鍵が当たる時だけ場所ごとに早く抜け、当たらない時は持ち主の入れ物を使い回す、の 2 段にする。DrawTreeIdle と同じく、全部回した答えと門を通した答えを毎フレーム比べる見張りを TextFrameIdle にも置く。
- **追跡**: 要件 5.2・5.6・6.3
- **根拠**: design.md「TextFrameIdle」の「memo を先に」の項、「Modified Files」の `actor_present.rs` の行

🔴 **重要な問題 2: トークの残骸の檻が、高水位で残る容量（手がかり 2 の形）を見られない**

- **問題**: 残骸の檻は「同じトークを 2 回・2 回目の区間で `live_delta == 0`」である。同じトークなら 1 回目と同じ高水位に着くので、次のような残り方は 0 で通ってしまう。
  - トークの山で伸びた容量を返さない残り方: 運び手の `VecDeque`、持ち主が保つ作業の入れ物、`PatternInterner` の表。
  - 大きいトークの後にだけ残る物。
- 設計自身がこの線引きを OQ 6（容量を返すか）と OQ 8（内容で引く表の上限）に残している。これは brief の手がかり 2（大きさの違う確保が高水位を押し上げる）そのものである。
- **影響**: トークの長さは毎回違う。檻が緑のまま「長いトークのたびに容量が一段上がる」残り方が残りうる。これは Extents の段と 1 時間の `rising` の原因になりうる。要件 10.1（トークの終わりに全部返す）と 10.3（またいで残る物は設計の誤り）を数で守れない。
- **提案**: 檻に「長いトーク → 短いトーク」と「短いトーク → 短いトーク」の比べを足す。終わった後の生きている量が同じであること（長いトークの残骸 0）を数で書き、大きさの違う入力で高水位の残りを捕まえる。あわせて、議論で次の 2 つを先に決め、決めた形を檻で固定する。
  - OQ 6: トークの山で伸びた容量は、トークの終わりに縮めるか捨てる。そう決めるのが推奨。
  - OQ 8: 表に上限を置き、超えた時の振る舞いを決める。
- **追跡**: 要件 10.1・10.3・10.4・4.1・3.2（手がかり 2）
- **根拠**: design.md「AllocGates」の檻の一覧の「トークの残骸」、「RetainedChannel」の Risks、「TalkLifetimeOwnership」、Open Questions 6・8

🔴 **重要な問題 3: UI スレッドの「コマが進むフレーム」の提示に持ち主と名指しの檻が無い**

- **問題**: 要件 5.1 は、UI スレッドの確保 0 をコマが進む刻みにも求める。ところが、UI スレッドでの扱いが宙に浮いている。
  - コマが進むと、UI スレッドで次が走る: `PresentCommand::ShowSurface` の受け取り → emo-present の `apply_show`（控えの引き当て・計画）→ wintf の描き直し（`SurfaceGraphicsDirty` が立つフレーム）。
  - 設計の持ち場（This Spec Owns）に emo-present の presenter（`presenter/show.rs` など）が無い。
  - 檻の一覧も UI 側では次のものしか名指ししない: 「相」（頭なしの `EmoPresenter`）、wintf の「描画の木が変わらないフレーム」、spine の全体の檻。
  - emo-present の既存の 0 の檻（`presenter_budget_steady_state_tests.rs`）は、名前を付けた発生点（`FrameBudget`）しか数えない。設計が新しい仕掛けを作る理由として挙げた「発生点の外の確保」を、まさに見逃す側である。
- **影響**: spine の檻が emo-present や wintf の描き直しで確保を見つけても、直す持ち主も段取りも設計に無い。原因が見つかってから設計を広げることになり、実装中の手戻りになる。
- **提案**: 持ち場に emo-present の presenter の毎コマの経路を足す。檻の一覧に、実 GPU で回す「コマが進むフレームの UI 側の提示と描き直しの 0」を 1 本足す（置き場は `areka-emo-present` の実 GPU のテストか、spine の足場で wintf の描画のスケジュールまで回す形）。spine の足場が wintf の描画のスケジュールまで回すかどうかも、設計に明記する。
- **追跡**: 要件 5.1・5.4・6.3
- **根拠**: design.md「Boundary Commitments / This Spec Owns」、「AllocGates」の檻の一覧、「Architecture Integration」の新しい部品の理由（`FrameBudget` の限界）

## 小さな注記（重要な問題に数えない）

- `AllocSession` の印はスレッドごとの `Cell` で、区間をまたいで残る。前の区間で印を付けたアクターが join されずに生き残ると、次の区間の数に混ざりうる（要件 2.4・2.6）。印に区間の世代を持たせ、今の世代と合う時だけ数える形にすると、閉じ忘れに強くなる。
- 印の付き方は `info_span!("actor")` が数える受け手の `new_span` に届くことに頼っている。callsite の関心の控え（全体の受け手が先に `never` を返した場合）で届かない筋がある。設計の較正（`areka-actor` 側の「窓の中で起こしたアクターの 1 つの確保が 1」）で捕まるので、そのまま実装の確かめに回してよい。

## 設計の強み

1. **原因を決めずに、調べと直しの枠を分けている**: `heap-map` は次の性質を持ち、「回数を割合で減らしても段が消えない」という前の spec の失敗を作りで避けている。
   - 終了コード 4 で、欠けた出来事と失った数を黙らせない。
   - 自己較正と摂動を持つ。
   - `heap-4` の 11 点を再現して式を確かめる。
   - 留め具の 3 種の分類で、段を areka に帰すか外に帰すかを決める。

   CauseFixSlot は、`record.md` に「どの段のどの留め具を取り除くか」を書いてから入れる決まりで、根拠のない直しを締め出している。
2. **ウェーブ C36 の約束と依存の規律を守る形が、コードの事実に裏付けられている**: 次のとおり、約束の一覧のファイルには触らずに済む作りになっている。
   - `alloc_count` を既存の `log-capture-kit` の dev 依存の線に載せ、`Cargo.lock` を動かさない。
   - 運び手は `spawn_actor` を変えずに `spawn_actor_retained` を足す。std の誤りの型をそのまま使い、呼び手の型を変えない。
   - ticker のクロージャが `areka-runtime` 側にあることを使い、`areka-ghost` に触らない。

## 最終の判定

- **判定: GO**（上の 3 件を設計の議論で直すことが条件）
- **理由**: 要件の全項が部品と口に結ばれていて、約束の一覧・依存・GPU の描画・決定論テストの決まりにも合っている。3 件はどれも作りの方向を変えるものではない。早く抜ける鍵の範囲、檻の入力の形、持ち場の 1 クレートの足しで閉じる。
- **次の段取り**:
  1. 設計の議論（`kiro-design-discussion`）で 3 件と OQ 1〜8 を決め、`design.md` に反映する。重要な問題 2 は OQ 6・8 と一緒に決める。
  2. 反映した後に `/kiro-spec-tasks idle-alloc-churn` でタスクを作る。
