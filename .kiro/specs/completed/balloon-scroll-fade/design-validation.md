# 設計の検証: balloon-scroll-fade

- 対象: `.kiro/specs/balloon-scroll-fade/design.md`（要件 `requirements.md`・調べ `research.md`）
- 日付: 2026-12-11
- 判定: **GO**（下の 3 件は設計の討議で決める。どれも設計の骨を変えない局所の直し）

## Design Review Summary

押し出された行の節を消さずに送りの節の子の先頭へ並べ替え、押し出しの直前の位置へ据え直して節の不透明度だけを下げる骨は、要件 3.4・4.7・8.3・10.3（記録し直さない・凍らせる）を構造で満たし、入力の無い `sync` が今の手順そのものなので既定（要件 1）も構造で守られる。コードとの突き合わせで、設計の主な前提（`insert_child` の並べ替え・`sync` の順・`resolve_position` の純粋さ・区切りの覚えの鍵・子の並びの変化の検出・昇格の形の見分け）はすべて裏が取れた。残る懸念は、写しの印という二重の持ち主、止まったフレームで上限の無い配置のやり直し、自動の昇格から戻るフレームの画素の檻の抜けの 3 件である。

## コードとの突き合わせ（確かめた事実）

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| 既にある子への `insert_child` は位置だけ動かす | bevy_ecs 0.20.1 `relationship/related_methods.rs` の `insert_related`（同じ親の子なら `place`＝外してから `index.min(len)` へ挿す） | 正しい。先頭の側へ順に引き取れば押し出しの順に並ぶ |
| 新しい行の節は `nodes.range(..index).count()` の位置に挿す | `viewbox_draw_nodes.rs` の `sync` | 正しい。`fades.len()` を足す直しは、引き取った節を `nodes` から外す前提で成り立つ |
| `sync` は外れた節をその場で `despawn` し、記録の失敗では `forget` して `Err` | 同上 | 正しい。台帳の手順（全部の放し → 期限 → 引き取り → 戻り）を外れた節の消しの位置に差し込める |
| 描き手は毎回 `sync` を通る | `viewbox_draw_render.rs` の `render_styled_in` → `render_frame` → `sync_lines` → `lines.sync` | 正しい。不透明度だけのフレームでも据え直しが走る |
| `ScrollPlanner::resolve_position` は状態に依らない | `viewbox.rs`（`pos = block_offset × k`・`committed = round(pos)`） | 正しい。結線層で同じ値を引ける |
| 配置のやり直しで区切りの覚えは壊れない | `segment.rs` の `BreakMemo` の鍵は（消した回数, 届いた項目の数）。`arrange_lines` は `frame_now` から見える数だけを引く | 正しい |
| 子の並べ替えは wintf に届く | `world_visual.rs` の `fill_world_visuals`（`Children` の変化で `changed`）。描く順は子の順の前順 | 正しい |
| 不透明度だけの更新も更新に数える・`PROMOTE_COUNT=8`・`PROMOTE_WINDOW=1000ms` | `world_visual.rs` の `bump`（`visual.is_changed()`）・`promotion.rs` | 正しい |
| 後に描く中身と重なれば上がらない・上がった後も毎回見直す | `promotion_shape.rs` の `check_shape`（`LaterContentOverlap`）・`promotion_round.rs`（同じ回の走査の列で判断） | 正しい（戻るフレームの画素は下の懸念 3） |
| 起こしの口は `gate_time` 1 か所 | `actor_fade.rs`（`wants_next_frame` と `actor_frame_whole.rs` の `PlaceFrame.fade` が同じ関数） | 正しい |
| 消去の腕は `request_clear` の隣に印を下ろせる | `actor.rs` の `apply_cue` の `Clear`・`ClearAll` の腕 | 正しい |
| `PURE_SOURCES` の母数は 102 | `lib.rs` の `assert_eq!(PURE_SOURCES.len(), 102, ..)` | 正しい |
| 押し出された行の絵の寿命 | `viewbox_draw_fade.rs` の `bake_fade_row`（行の絵は作り直し・使い回しは複製の参照だけ）・`retire_fade_pictures`（覚えから外すだけ） | 凍らせた命令の列が参照を持ち続けても、他の行の絵で上書きされない |

## Critical Issues

🔴 **Critical Issue 1**: 写しの印 `ActorRender::scroll_fading` が台帳と二重の持ち主になる
**Concern**: 起こしの口が台帳を読むために、`LineNodes` の写しの真偽を `ActorRender` に置き、書き手を `settle` と `apply_cue` の消去の腕の 2 か所にしている。理由は「`surface.rs` が brief の触るファイルの一覧に無い」ことだけで（OPEN QUESTION 5）、C40 の他の 5 本は `surface.rs` に触らない（`roadmap.md` の C40 の行）。描き手が `Err` を返したフレームは入れ直さない決めのため、その回に期限で台帳が空になっても印が立ったまま残り、起こし続けるずれが構造上ありうる。`ActorRender` の欄を足すと、唯一の作り手 `actor_decoration.rs` の `build_actor_render` の構造体の値（73 行目）にも 1 行要るが、設計の変更ファイルの一覧に無い。
**Impact**: 同じ事実を 2 か所に持つと、新しい消し方（片付け・装置の替わり・将来の進める働き）を足すたびに印の下ろし忘れが起こしの止まらない不具合になる（要件 10.2・1.3）。触らない約束を理由に回避の形を採ることは、開発者の方針（本質的な案で設計する）に反する。
**Suggestion**: `surface.rs` に不変の読み口 `fn lines(&self) -> &LineNodes` を 1 つ足し、`gate_time` が `runtime.surfaces[place].surface.lines().is_fading()` を直に読む形にする（写しの印・`settle`・消去の腕の印の下ろしを全部なくす）。消去の後に起こさない（要件 7.2）は、消去のフレームが消した回数の変化で必ず提示され、その提示の `drop_all` で台帳が空になるので、直に読んでもフレームは増えない（気になるなら `gate_time` で `executor.clear_pending()` を見て偽にする 1 行で足りる）。
**Traceability**: 1.3, 7.2, 10.1, 10.2
**Evidence**: design.md「描き方の決め」の「起こしの口」・「起こしの口の足し」・「ResolvedBalloonText の欄と写しの印」・OPEN QUESTION 5

🔴 **Critical Issue 2**: 送りの段の表の配置のやり直しに上限が無い
**Concern**: 時刻の違う字の塊が 2 つ以上現れた押し出しのフレームでは、最後を除く塊ごとに `arrange_lines`（全文の `layout_styled`）をやり直す。フレームが長く止まった直後（実機の詰まり・復帰・将来の `talk-fast-forward`）は塊の数が数十〜数百になり、その数だけ全文の配置を 1 フレームに重ねる。Performance の節は「今も字ごとに 1 回配置しているのと同じ重さ」とするが、今は 1 フレーム 1 回で、詰まったフレームでは仕事が 1 回にまとまっている。
**Impact**: すでに遅れているフレームほど重くなる正のフィードバックで、長い台本（ゴーストの台本の大きさを甘く見ない、の方針）では目に見える止まりになりうる。要件 4.5 の決定論は保てても、読み手の見え方（要件 3・4 の滑らかさ）を損なう。
**Suggestion**: 調べる相手を「押し出された行」だけに絞る。自動の送りでは字を足しても送りの位置は減らないので、押し出された行ごとに塊の列を二分探索して「面と交わらなくなる最初の塊」を求めれば、配置は 行の数 × log(塊の数) 回で上限が付く（1 回の押し出しの行の数は箱の行数ほど）。単調でない入力（文節の置き直しで送りが戻る）を見たら、そのフレームだけ今の線形の道へ落とす。あわせて Performance の節に、上限と、上限を超えたときの振る舞いを書く。
**Traceability**: 4.1, 4.4, 4.5, 5.4（Performance & Scalability）
**Evidence**: design.md「押し出しの時刻: 送りの段の表で…」・actor_scroll_fade の Responsibilities（送りの段の表）・Performance & Scalability の 2 項目め・OPEN QUESTION 2

🔴 **Critical Issue 3**: 自動の昇格から戻るフレームが画素の檻に無い
**Concern**: 上がった薄れている行は WUC の子の Visual として文字の描画面の上に重なるので、奥に描く順（要件 3.2）は「後に描く中身と重ならない」間だけ保たれる。危ないのは、上がっている間に重なりが生まれるフレーム（次の押し出しで字のある行が薄れている行の位置へ繰り上がる・空の行だった所に字が現れる）で、この回に戻しが合成へ間に合わないと、そのフレームだけ薄れている行が見える窓の行の手前に出る。wintf は同じ回の走査の列で戻しを決める（`promotion_round.rs`）が、画素の檻 20 は「上がる相に入るフレームを含め」としか書いておらず、戻るフレームを固定していない。
**Impact**: 1 フレームの前後の入れ違いは目に付き（要件 9.2 のバイトの一致も破れる）、OPEN QUESTION 1 の仮置き（構造で禁じず wintf に任せる）の根拠そのものが檻で裏付けられないまま残る。
**Suggestion**: 檻 20 に「上がっている薄れている行へ、次の押し出しで字のある行が重なるフレーム」と「空の行の位置に字が現れるフレーム」を足し、そのフレームの面が 18 と同じ重ねの式（薄れている行が奥）に従うことを固定する。較正は「戻しを 1 回遅らせた答えと違う」。この檻が組めない・赤になるなら、OPEN QUESTION 1 は代案（まとめの節で祖先の層にして上げない）へ切り替える。
**Traceability**: 3.2, 9.2, 9.4
**Evidence**: design.md「wintf の自動の昇格」・Real GPU Pixel Tests の 20・OPEN QUESTION 1・Revalidation Triggers の 1 項目め

## 軽い指摘（討議で拾えば足りるもの）

- `actor_present.rs` の足しは「10 行以内（948 行以内）」とあるが、13 引数の `prepare` の呼び出しは rustfmt で 1 引数 1 行になり、合わせて 20 行ほどになる見込み（960 行前後。1,000 行には収まる）。数を直すか、引数を束ねた入力の型にする。
- `ViewboxExecutor` には既に `clear_pending()`（`planner.clear_pending() || forget_lines`）が在る。新しい `clear_requested()`（消去の要求だけ）を足す理由（鍵を忘れる印では台帳を消さない）を一言書いておくと、取り違えを防げる。
- OPEN QUESTION 4（隠れている間の台帳の行）は、要件 7.5 の「薄れの長さを超えて持ち続けない」の読み替えなので、要件の側の言い回しも討議で合わせる（放す仕組みは次の提示・消去・片付けに在るのでリークではない）。

## Design Strengths

1. **既定と凍らせる約束を構造で守っている**: 入力の無い `sync` は今の手順そのもの（挿す位置も同じ値）で、押し出された行は命令の列に触れず節の `Visual.opacity` と `Arrangement.offset` だけを書くので、要件 1.2・1.3・3.4・4.7・8.3・10.3 が実装の注意でなく形から成り立つ。部分木の形（送りの節の子は行の節だけ）を変えないので、`TextSurface::release` と箱の片付けがそのまま薄れている行も消す（要件 7.4）。
2. **押し出しの時刻がフレームの間合いに依らない**: 台帳に時刻でなく塊の先頭の字の序数を持ち、毎フレーム `RevealSchedule::times` から引き直すので、置き直し（要件 4.6）にも模擬時刻（要件 4.5）にも追従する。採らなかった形（最後に現れた字の時刻・フレームの時刻）と、それが破る要件が明記され、テスト 12 の較正（10ms の字・25ms と 5ms のフレームの比べ）で固定される。

## Final Assessment

- **Decision**: **GO**
- **Rationale**: 層の分け方・依存の向き・既存の口の使い方がコードと合っており、要件 1〜11 の全項目に部品と流れが割り当てられている。3 件の懸念は、読み口 1 つの足し・段の求め方の上限・画素の檻の 2 場面の足しで、どれも設計の骨を変えずに討議で決められる。
- **Next Steps**:
  1. 設計の討議（`/kiro-design-discussion balloon-scroll-fade`）で、上の 3 件と OPEN QUESTIONS 1〜6 を推奨案つきで決める（懸念 1 は OPEN QUESTION 5、懸念 2 は 2、懸念 3 は 1 と同じ議題にまとめられる）。
  2. 決めを design.md に反映した後、`/kiro-spec-tasks balloon-scroll-fade` でタスクを作る。
