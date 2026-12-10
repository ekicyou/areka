# Brief: idle-talk-growth-followup

## Problem
待機のまま置いた areka は、トークのたびにヒープに少しずつ物が残る疑いが消えていない。`idle-talk-growth` は 1 トークに 1 つ残る 479 B（描画面の合成の入れ物の作り直し）を取り除いたが、最後の判定で `areka_steps=0` に届かなかった。開発者の裁定で 1 時間の走りをやめたので、`mem verdict=settled` も測れていない。

## Current State
- `idle-talk-growth` の記録（`.kiro/specs/completed/idle-talk-growth/results/record.md`）の 8.1 節に、残る段が重点改修項目 3 件として持ち主・確保の場所・寿命・直しの案つきで載っている。
  1. **説明できていないトーク 1 回あたりの差**: 途中の読みでは 1 回あたり 18.5 KB（hour-base2 では 22.5 KB）。帰属できたのは areka の側 1 回 0.5 KB と、ドライバのスレッド 1 回 0〜5.9 KB だけ。古い範囲に残る塊が読みに出ない（`heap_map.py` の `_free` は窓の前の確保を扱わない）ので、これ以上は詰められなかった。
  2. **外のスレッドの確保だけの段**（heap-final の段 4・296 KB・`external_steps=1`）: 持ち主は GPU ドライバ `igd10umt64xe.dll`（Intel）のスレッドと、ntdll だけの経路のスレッド。経路に areka のフレームは無い。heap-final2 の段には外のスレッドの塊が無く、上限のある控えか増え続けるかは決められていない。
  3. **直し 1 の後に 479 B が戻っていないことの確かめ**: `SurfaceComposite::new` → `storage` → `CreateBitmap`（`crates/wintf/src/ecs/graphics/composite.rs`・`systems/render.rs`）。heap-final・heap-final2 の段では 0 個。ただし古い範囲の塊は読みに出ない。
- 取る順は 1 → 2 → 3。項目 1 の読みが、2・3 の「無い」と言い切るための前提になる。
- 檻（`crates/areka/src/runtime_tests/` の 3.2・3.3・3.4 の決定論テスト＝`alloc_talk_*`・`alloc_idle_tests.rs`）は緑。

## Desired Outcome
- 15 分以内の経路つきのヒープの記録（rig の走り 1 本）で `areka_steps=0`。または、残る段のすべてを「上限のある控えの満ちる途中」か「上限のある一時の高水位」と根拠つきで示せること。判定の式は変えない。
- 外のスレッドの塊は、きっかけの呼び出しを減らす直しを入れるか、根拠つきで areka の直す対象から外す。
- 檻（3.2・3.3・3.4）が緑のまま。

## Approach
- 先に道具を直す。`tools/perf/heap-map.py` の `_free` が窓の前の確保も数えるようにし、古い範囲に残る塊も読めるようにする。heap-map の読みに 15 分近くかかった（記録の 7 節）ので、読みを軽くする直しも先に入れる。
- 経路つきの記録は、13 分の rig の走り 1 本で取る（`-DelayMinutes 4 -TraceMinutes 5` 程度・`idle-talk-growth` の exe-final と同じ組み方）。測りの実行体は `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で組む。
- 帰属した塊ごとに、解放・使い回し・定期的な回収の仕組みがあるかを確かめる。リークの定義は「どの仕組みも無いこと」。外の crate の塊は、そのソースで仕組みを確かめてから決める。
- 外のスレッドの確保の時刻を、areka の描画の呼び出し（`CreateBitmap`・合成・提示）の時刻と突き合わせ、きっかけの呼び出しを減らせるかを見る。

## Scope
- **In**: `heap_map.py` の読みの直し（窓の前の確保・読みの軽さ）。15 分以内の経路つきの記録と帰属。重点改修項目 3 件の確かめと直し。直した道の檻。
- **Out**: 1 時間の走り（基準にも測りにも使わない）。静かな机を前提にした測り。CPU の数による採否。仕掛けの数（`per_talk_kb`）による採否。

## Boundary Candidates
- 測りの道具（`tools/perf/heap-trace.ps1`・`heap-map.py`）の読みの直し
- 帰属と判定表（記録）
- 直し（帰属で決まる・areka の側の確保の道か、ドライバを呼ぶきっかけの減らし）

## Out of Boundary
- 判定の式を変えること
- 外の crate のフォークや `[patch]`（足りない所は公開の型で自分の側に組む）
- 上限まで伸びて使い回す控えの直し（リークではない）

## Upstream / Downstream
- **Upstream**: `idle-talk-growth`（完了・記録と檻と道具の直し `d5085f28f`・`040b75982` を引き継ぐ）。ヒープの記録の仲介役（`C:\ProgramData\areka-heap-trace\` のタスク `areka-heap-trace`）は `idle-talk-growth` の完了で外す。記録を取る前に、開発者に管理者の端末でメインの作業コピーの `tools\perf\heap-trace-broker-install.ps1` を入れ直し、有効にしてもらう必要がある。
- **Downstream**: 無し。

## Existing Spec Touchpoints
- **Extends**: `idle-talk-growth`（completed）の続き
- **Adjacent**: `text-reveal-fade`（emo-text の `viewbox_draw*.rs`・`actor_*.rs` を触る）。帰属がその持ち物を指し、相手がまだ着地していなければ、直さずに相手の brief へ申し送る。windows-reactor の spec（`reactor-foundation` ほか）は描画の土台を変えうる。着地していれば、測りの前に取り込む。

## Constraints
- ゴールの版: **v0.4.0**。
- 優先度の区分: **B**（待機のメモリのリーク）。メモリリークの調べの席で取る。
- 測りの 1 回は 15 分以内。1 時間の走りは使わない。静かな机は用意できない。ほかの作業と並んだ走りでも読めるよう、採否はヒープの記録の段の帰属と檻で決める。
- 規模の見立て: 8〜14 タスク（道具の直し 2〜3・記録と帰属 2〜3・直しと檻 3〜6・最後の判定 1）。
- 要件定義のモデル: Opus（測りと帰属の続きで、新しい境界も並行の保証も作らない）。

## 2026-12-11 棚卸55の再測定（main cf24ffd7）

- 前提の変化: `idle-talk-growth` が着地した（PR#590）。残る段 3 件は `.kiro/specs/completed/idle-talk-growth/results/record.md` の 8.1 節の表のとおり（説明できない差・外のスレッドだけの段・479 B が戻っていないことの確かめ）。`text-reveal-fade`・`reactor-foundation` も着地した＝描画の土台が変わったので、測りの実行体はいまの main で組み直す（reactor のスレッドと通知領域のアイコンが待機の走りに加わる）。
- 触るファイル: `tools/perf/heap_map.py`（361 行・`_free` はこちら＝入口の `heap-map.py` でない）・`heap-map.py`（308）・`heap_map_selftest.py` と `fixtures-heap-map/`・`heap-trace.ps1`（449）・`talk-rig.ps1`・この spec の記録（新しいファイル）。直しは帰属で決まる＝候補は `crates/wintf/src/ecs/graphics/composite.rs`（692）・`systems/render.rs`（417）と、檻の `crates/areka/src/runtime_tests/alloc_*`。依存のクレートの足し外しも emo-text の新しいファイルも無い見込み。
- 規模: 8〜14 タスク（変わらない）。分割の案: なし。畳む候補: なし。
- 先に要るもの: 無し。重なり: v0.3.0 の `balloon-scroll-fade`・`panic-report-log-reentry`・`taskbar-button` とは 0（帰属が emo-text の行の絵を指したときだけ `balloon-scroll-fade` と重なりうる＝そのときは直さず相手の brief へ申し送る）。`render.rs` は `shell-balloon-scale-setting`・`present-emit-tail-latency` と、直しがそこへ入るときだけ分け合う。
- 走り方: メモリだけの観測（机・伝言・帯なし・静かな机は要らない）。記録の前に開発者が管理者の端末で仲介役を入れ直す（`tools\perf\heap-trace-broker-install.ps1`・在る）。
- 優先度の区分: B（待機のメモリのリーク）。メモリリークの調べの席の候補。
- 要件定義のモデル: Opus（測りと帰属の続き・新しい境界も並行の保証も作らない）。
- 見つけた穴・古くなった記述: Approach の「`tools/perf/heap-map.py` の `_free`」は核の `heap_map.py` の `HeapMap._free`。直せる古い記述: `tools/perf/talk-rig.ps1:5` の見出しが spec の名前（`spec: idle-talk-growth`）を書いている（コードに spec を書かない決まり）。
