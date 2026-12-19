# 設計の検証: seriko-animation-options

- 対象: `design.md`（2026-12-19 生成）・`requirements.md`（承認済み）・`research.md`
- 突き合わせたコード: `crates/areka-seriko/src/{looper,looper_trigger,looper_calls,looper_refresh,looper_bind,looper_hover,looper_stage}.rs`・`crates/areka-emo-compose/src/{plan,plan_base,plan_mix,plan_always,draw_plan,pattern_word}.rs`・`crates/areka-parsers/src/shell/{decode,model}.rs`・`crates/areka-emo-present/src/balloon.rs`・`crates/areka-runtime/src/assets.rs`

## まとめ

読み手・seriko・合成の 3 つに働きを分け、今の門（`SlotGates`）と消費の道（`Armed::commit`）と段ごとの `open` に重ねる形は、今の作りに合っていて、実装の道筋もはっきりしている。ただし、同じ時刻の開始で「相手は始めない」（要件 3.10）を見え方でしか満たしていない点、`Exclusive::line` が新旧の書式を別の値にしてしまう点（要件 1.5）、`always` の相手を止めたときに絵が消えない点（要件 3.1）の 3 つは、タスクを作る前に設計の討議で決める必要がある。

## 指定された 4 点の確かめ

- **(a) 開始の道がすべて門を通るか**: 一番上の `playback` に再生を入れる所は 4 か所（`looper.rs` 687 行目の抽選・`looper_trigger.rs` 184 行目の引き金・`looper_calls.rs` 188 行目の `TopPlays::start`・330 行目の `start_top_always`）で、設計の 6 つの開始はこの 4 か所に集まる。`catch_up`・`refresh_replaced` は `refresh` を通る。`looper_bind::note_dressed` は着せ替えの前に出ていた絵を戻すだけで再生を始めない。`settle` が先に相手のコマを外していれば、戻す対象に入らない。`renew_hovered` は印を捨てるだけで、開始は引き金と `always` が受け持つ。`parts.rs`・`parts_calls.rs` は一番上の `playback` に触らない。抜けている開始の道は無い。
- **(b) 同じ時刻の開始（要件 3.10）**: 見え方だけが合っている。下の重大な問題 1。
- **(c) 毎フレームの確保 0**: `holder_at`・`settle` は表と `playback` をなめるだけ、`TickWork.due` は使い回し、`SharedCarry.items` は面の切り替えの時だけ伸びる。設計どおりなら確保 0 を守れる。ただし `settle` の引数に作業の列が無いので、一時の `Vec` を作らない書き方（排他のアニメーションを表の順に回し、相手を `plays.retain` と `pattern.remove` で外す）を実装の注意として残す。
- **(d) 背面の重ね順と `plan_mix`・`replace_root`**: 背面の塊は段の最初に来るので、今の「最初の項を `SOURCE_OVER` にする」決まりがそのまま当たる。前面の層は、中に `SOURCE_OVER` でない項（例: 最初の element が `overlayfast`＝`SourceAtop`）があるときだけまとめになり、ベースサーフェスの不透明な所が背面を隠す（要件 5.2）。`replace_root` を 3 つの境で読む形と `root_base` の探し方も、描く順の最後を勝ちにする今の決まりと合う。気になる点は 2 つあるが、どちらも重大ではない（「重大でない指摘」の 1・2）。

## 重大な問題

### 重大な問題 1: 同じ時刻の開始で、相手が一度始まってから止まる（要件 3.10・3.1）

- **問題**: `refresh` は 3 語の引き金（`runonce` など）を `at` で鳴らした後で `start_top_always` を `at` で回し、刻みは「引き金 → 抽選 → `always`」の順に回す（`looper_refresh.rs` 130〜170 行目・`looper.rs` 467〜760 行目）。そのため、面に入ったときに相手の `runonce` と排他の `always` が同じ `at` に始まると、相手が先に始まる。相手の頭のコマの呼び出し（`start` など）が当たり、開始の記録が残り、進行の前の `settle` でやっと止まる。さらに `settle` を刻みの進行の前にしか呼ばないので、引き金や呼び出しで刻みの途中（`t_e < now`）に始まった排他のアニメーションの相手が、`t_e` から `now` までのコマの呼び出しを当て続ける。
- **影響**: 要件 3.10 の「相手は始めない」と 3.1 の「その時刻に止め」を、出る絵でしか満たさない。面に入った時の `runonce` と排他の `always` の組み合わせはよくある書き方で、記録の上でも呼び出しの働きの上でも要件とずれる。`research.md` の C2 の行も「要件 3.10 の『相手は始めない』に記録の上で合わない」と書いている。
- **提案**: (i) 排他のアニメーションを `playback` に入れた所（引き金・`TopPlays::start`・抽選・`start_top_always`）で、その開始の時刻 `t_e` に `settle` を呼ぶ。(ii) 引き金の段の前に、その時刻に必ず始まる `always` の排他のアニメーション（門が開き、止めた印が無く、再生が無いもの）を求め、`holder_at` が `at`／`now` の時機に持ち主として扱う。(iii) 抽選で始まる排他のアニメーションと、ちょうど `now` に来る引き金の組だけは、排他のアニメーションの抽選を引き金の前へ移すか、要件 3.10 の文を「見え方として相手は出ない」に直すかを討議で決める。
- **トレース**: 要件 3.1・3.2・3.10
- **設計の該当箇所**: 「System Flows」の刻み 1 回の図・StartOrder の表と 686 行目の段落・「Open Questions / Risks」の 4

### 重大な問題 2: `Exclusive::line` が `Animation` の値に行の原文を入れ、新旧の書式が同じ値にならない（要件 1.5）

- **問題**: `Exclusive { targets, line: SourceLine }` は `PartialEq` を導出し、`line.text` は `fields.join(",")`（行の原文）である。旧書式 `0option,exclusive,(1,3)` と新しい書式 `animation0.option,exclusive,(1,3)` では原文が違うので、`Animation` の値が等しくならない。
- **影響**: 要件 1.5 の「区別できない値に読む」を満たさない。設計の試験（`decode_legacy_format_tests.rs` の「同じ `Animation` になる」）がそのまま赤になる。読み手の値の型に記録用の原文が混ざり、`Animation` の比べを使うほかの所にも同じずれが及ぶ。
- **提案**: 部品の中の `exclusive` の記録（要件 2.11）に使う原文を、値の比べに入れない形にする。案は、(a) `line` に鍵を除いた値の欄（`exclusive,(1,3)`）と見出しだけを持たせ、記録の時に `animationN.option` の形で組み直す、(b) `Exclusive` の `PartialEq` を手で書き、`line` を比べない、(c) 原文を `Animation` の外（面ごとの記録の表）に置く。どれでも、新旧の書式の比べの試験を同じ変更で通す。
- **トレース**: 要件 1.5・2.7・2.11・8.1
- **設計の該当箇所**: AnimationOptions・OptionLineReader の Service Interface（`Exclusive`）・LoopOptions の 586 行目・Testing Strategy の読み手（8.1）

### 重大な問題 3: `always` の相手を止めても、合成が経過 0 の絵を描き続ける（要件 3.1）

- **問題**: `settle` は相手のコマを `PatternState` から外す（`remove`）。しかし合成の `push_bind_layer` は、欄が無くても `always` の ID をいつも重ねる対象に入れ、欄が `Cell::Rest` なら `always_rest_target` が経過 0 の絵を描く（`plan.rs` 519 行目〜・`plan_always.rs` 129〜157 行目）。そのため、排他のアニメーションが再生している間、`always` の相手は消えずに経過 0 のコマで止まって見える。呼び出しの `stop`（`TopPlays::stop` も `remove`）でも同じ見え方になる。
- **影響**: 要件 3.1 は「止めた animation の絵を消す（`stop` の呼び出しで止めたときと同じ見え方）」と書くが、`always` の相手では「消す」と「`stop` と同じ」が食い違う。設計はこの食い違いに触れず、試験（8.2）も `playback` と `stopped_always` しか見ないので、どちらの見え方になるかが固定されない。並びの無い `exclusive` は同じ面の `always`（髪の揺れ・呼吸など）をすべて相手にするので、よく出る書き方で見え方が分かれる。
- **提案**: 討議で次のどちらかを決め、設計と試験に書く。(a) `always` の相手は `set_blank` で本当に消し、門が開いて `start_top_always` が頭から作るときに `put_top_always` が欄を戻す。(b) 経過 0 の絵を残す（今の `stop` と同じ）とし、要件 3.1 の「絵を消す」に「`always` は経過 0 の絵に戻る」を書き足す。どちらでも、合成の計画まで見る試験を 1 つ足す。
- **トレース**: 要件 3.1・4.3・8.2
- **設計の該当箇所**: ExclusiveGate の Responsibilities（`settle`）・Testing Strategy の `exclusive`（8.2）

## 設計の強み

1. **状態を増やさない門**: 「再生している」を `started_at ≤ t` と `frame_at` の 1 つの定義から毎回求めるので、排他の終わり（M1）に追加の印が要らず、確保 0 と決定論を同時に守れる。引き金の「見送った回」を今の `Armed::commit(playing=true)` で消費する道に寄せたので、要件 4.4〜4.8（ためずに捨てる）を新しい仕組み無しで満たす。
2. **背面の重ね順を今の決まりの組み合わせで作っている**: 背面の塊を段の頭に置き、前面の層を `NestWord::Front` の入れ子にするだけで、最初の項の読み替え・まとめの条件・`base` の置き換え・入れ子の段（要件 5.8）がすべて今の規則のまま働く。背面の無い段の積み荷が今と同じになる（要件 5.4・7.1）ことも構造で保証される。

## 重大でない指摘

1. **`Step::Front(Edge::Close)` が予算で切られうる**: 入れ子の段は `open` の後に `budget.take_up_to` で積み荷を切り詰める（`plan.rs` 480 行目付近）。背面のある入れ子の段で閉じの段が切られると、開きの印だけが残り、`push_items` で段の閉じが前面の入れ子と対になり、後ろの兄弟の項がずれたまとめの中に入る。閉じを積み荷の段にせず、`FrameMark` に「前面を開いた」を持たせて段の終わり（今の `Mark::Close` を積む所）で閉じると切られない。
2. **まとめにしない前面の層で「最初の項」の印を立て直す**: まとめにしない（中がすべて `SOURCE_OVER`）前面の層は読み替えても答えが変わらない。しかし、前面の層に描く項が 1 つも無いと、閉じた後も印が真のまま残り、同じ層の後ろの項（入れ子の親の続き）が誤って `SOURCE_OVER` になる。立て直しはまとめにするときだけ（今の入れ子と同じ）にする。
3. **背面の塊が `base` だけのとき**: `replace_root` が背面の塊の `base` を外すと塊が空になるが、前面の開きは既に積んである。害は無いが、要件 5.4 の「同じ積み荷」の試験の外の形なので、`replace_root` の後で開きを外すか、試験で形を固定する。
4. **要件 2.10（バルーンの面）**: バルーンの面は `balloon.rs` の `synthetic_surfaces_txt` が element だけの surfaces.txt を作って読み、seriko の表も `AnimationTable::from_world` で組むので、option の行は読み手に届かないことを確かめた（設計の仮定どおり）。要件 2.10 の文（「今の警告を 1 行につき 1 件残す」）は届く道が無いので、討議で文を直す。
5. **`always` の始め直しの時刻（Open Questions の 8）**: 排他が刻みの途中で終わったとき、`always` は次の刻みの時刻から始まり、`periodic` は時機どおりに始まる。見え方の差は 1 刻み以内なので仮定どおりでよい。

## 最終判断

- **判断: GO（条件つき）**
- **理由**: 今の作りとの食い違いや、作り直しの要る構造の誤りは無く、6 つの開始・背面の重ね順・引き継ぎのどれにも実装の道がある。重大な問題 3 つは、どれも設計の討議で決めて設計の一部を書き直せば済む大きさである。
- **次の段**:
  1. 設計の討議（`/kiro-design-discussion seriko-animation-options`）で重大な問題 1〜3 を議題にし、決めた形を `design.md` に書く。重大な問題 1 と 3 は、要件の文を直す道を選ぶなら `requirements.md` も同じ変更で直す。
  2. 重大でない指摘 1・2 は設計の BackLayerPlan・FrontGroup の節に書き足す。
  3. その後で `/kiro-spec-tasks seriko-animation-options` を回す。
