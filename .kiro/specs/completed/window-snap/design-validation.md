# 設計の検証: window-snap

- 対象: `.kiro/specs/window-snap/design.md`（2026-12-18 生成）
- 入力: `spec.json`・`requirements.md`・`design.md`・`research.md`・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`・`focus.md`）
- 方法: `kiro-validate-design` の手順（分析 → 重大な指摘 → 良い点 → GO／NO-GO）。設計が今のコードに頼る所は、コードを読んで確かめた。

## 設計の検証の要約

お座りの読みと計算を World に触れない純粋な関数に分け、位置を書く道を `place_anchored` 1 か所に集める形は、今の `resize_window_to` の一本道とべき等の書き飛ばしにそのまま乗り、要件 1〜13 をすべて部品へ割り当てている。コードで確かめた前提（下の表）はどれも成り立ち、同じウェーブとの境界も守られている。重大な指摘は 2 件で、どちらも設計の討議で直せる大きさなので、判定は GO とする。

## コードで確かめた前提

| 設計の前提 | 確かめた結果 |
|---|---|
| `window_move.rs` は行が増えない | 今 920 行。手順 3（`snapshot` の取り出し・`project_anchor`・`apply_visibility_guard` の 9 行・`clamp_grown_free_default` の 2 行）と手順 6（`follow_balloon` の 7 行）を 1 文ずつに置き換えるので、行は減る。手順 3b の `(Anchor::Bottom, Some(old))` と手順 5b の `matches!(anchor, Anchor::Bottom)` は下端だけの処理で、お座りでも今のままで正しい |
| 起動の座り方は表示の前に書ける（OPEN QUESTION 3） | `ghost_session.rs` の窓を作る閉包が `spawn_ghost_windows` の直後に同じ閉包の中で `seed_seat_windows_state` を呼ぶ。`spawn.rs` は `WindowPos` に位置と大きさを入れて作り、`WindowHandle` は後で wintf が付ける。`seed_seat_windows_state` の最後なら、席の `DefaultPlacementBasis`・表示倍率・組の帳簿はもう据わっている。`ghost_session.rs` を触らずに済む |
| `MonitorDpiEntry` に HMONITOR と主モニタの印を載せられる | wintf の `Monitor` は `handle: isize` と `is_primary: bool` を持つ。`MonitorDpiEntry { .. }` を組み立てる所は、本番の `MonitorDpiTable::from_monitors` とテストの 4 ファイルの計 5 ファイルで、設計の一覧と一致する |
| `Anchor` に値を足しても同じウェーブの境界の外は変わらない | `Anchor::` の値を綴るファイルは `areka-placement` の中と `areka-runtime/src/frame/work_area_sync.rs` だけ。`areka-runtime` の `lib.rs`・`consumer_ledger.rs`・`areka-session` の `ghost_session.rs`・`crates/areka/src/menu/` には無く、網羅の `match` で止まる所も出ない。`Anchored` を書く所は `spawn.rs`・`reseed.rs`・`script_alignment.rs` の 3 つで、設計の書き手と一致する |
| 大きさの変化はどれも `resize_window_to` を通る | 表情の切り替え（`drain_resnap.rs`）・DPI と表示倍率（`dpi.rs`・`rescale.rs`）・作業領域（`work_area_sync.rs`）は `resize_window_to` か `reproject_char_window_at_current_size` を呼ぶ。`resize_window_keep_position` はバルーンの窓だけが使う |
| 起動の並べ直しはお座りの窓を動かさない | `boot_chain` と初めての表示（`drain_resnap_first_show.rs`）は `rule.joins(ChainView::Boot, ..)` で鎖に入らない窓を外す。`joins_chain(Osuwari) = false` にすれば、お座りの窓は鎖から外れる |
| `project_anchor` は 4 つの辺を射影する | `anchor.rs` は `Top`・`Left`・`Right` を作業領域の辺へ映す。要件 11 は `work_area_sync.rs` の対象の選び方を変えるだけで済む |
| 正典の数値の例（要件 5.5） | 設計の式で 5 行とも (860,790)・(860,740)・(0,740)・(1720,740)・(860,270) になる |

## 重大な指摘

🔴 **重大な指摘 1**: 記憶の門に `scope_add.rs` の書き込みが入っていない
**Concern**: 後から足した窓は、記憶に位置が無いと `scope_add.rs` が `persist_entries(world, seat, char_pos_entries(scope, char_pos_to_origin_x(p.anchor, p.char_pos, ..)))` で位置を記憶へ書く。descript が `osuwari` の窓では、この位置は resolver の仮の位置（主モニタの作業領域の左上）になる。設計は `scope_add.rs` に `begin_descript_osuwari` を足すだけで、この書き込みを止めない。設計の表の「`char_pos_to_origin_x` の `Osuwari` の腕は記憶の門で書かれないので届かない」も、この道では成り立たない。
**Impact**: 座っている窓の位置が記憶に書かれ、要件 9.1 に反する。後で descript を `osuwari` から外すと、次の起動で窓が主モニタの左上に出る。記憶の門を呼び手ごとに置く形のままだと、書き込みの道が増えるたびに同じ漏れが起きる。
**Suggestion**: 門をキャラクターの窓の位置を記憶へ送る 1 か所（`char_pos_entries` を組む所か `persist_entries` の手前）に置き、`OsuwariSeat` を持つ窓（起動の閉包の途中なら `Anchored == Osuwari` の窓）の位置の鍵を落とす形を検討する。呼び手ごとに置くなら、記憶の門の一覧と `persist_osuwari_tests.rs` に `scope_add.rs` を足す。`persist.rs` の冒頭の説明（書く呼び手は 3 か所）も実態に合わせる。
**Traceability**: 要件 9.1・9.2・2.3
**Evidence**: design.md「placement・既存の部品の変更（要約）」の記憶の門・「Anchor 拡張」の表の `char_pos_to_origin_x` 行・Modified Files の `src/scope_add.rs`

🔴 **重大な指摘 2**: 基準のモニタを HMONITOR だけで見分けると、モニタを抜いていなくても主モニタへ移る
**Concern**: `pick_monitor` は控えた `MonitorId(HMONITOR)` が見つからなければ、すぐ主モニタ（`VanishedToPrimary`）に替える。設計も OPEN QUESTION 2 で書くとおり、Windows は表示の構成の変化（解像度の変更・モニタを 1 台足したとき・復帰のとき）で HMONITOR を作り直すことがある。そのときは抜き取りでなくても、2 台目以降のモニタに座っている窓が主モニタへ移る。
**Impact**: 要件 6.11 が主モニタへ替えるのは「モニタの抜き取り」のときだけで、要件 6.10 は座り直しのたびに基準のモニタを選び直さないと決めている。3 台目のモニタを挿しただけで、ほかのモニタに座っていたマスコットがすべて主モニタへ移ると、利用者から見て誤動作になる。`pick_monitor` と `MonitorPick` は `window-snap-other-windows` も使う口なので、後から形を変えると両方の spec を直すことになる。
**Suggestion**: 控えを HMONITOR とモニタの矩形（`bounds`）の組にし、見分けを「同じ HMONITOR → 同じ矩形のモニタ → どちらも無ければ主モニタ」の順にする。解像度の変更で矩形も変わるときのために、窓の今の中心が入るモニタを主モニタの前に挟む案も討議で比べる。どの段で替えたかを `MonitorPick` に足し、`osuwari_monitor_replaced` の記録に載せる。
**Traceability**: 要件 6.10・6.11・8.3
**Evidence**: design.md「OsuwariGeometry」の `MonitorId`・`MonitorPick`・`pick_monitor` と基準のモニタの説明・「Open Questions / Risks」の 2

## 設計の良い点

- お座りの読み（`osuwari_args`）と計算（`osuwari_geometry`）を記録も World も持たない関数にし、正典の数値の例とドラッグの例をそのままテストで固定できる。相手の矩形を引数で受けるので、`window-snap-other-windows` は計算を変えずに相手の窓を渡せる。
- 位置を書く道を `place_anchored` に集め、`Anchor` を読む判定を網羅の `match` にそろえる。お座りの扱いを決めていない場所は、コンパイルで止まる。1,000 行の手前の `window_move.rs` と `drain_resnap.rs` を増やさない形も、置き換えの中身まで示している。

## 軽微な指摘（議題にしなくてよい）

- `areka-runtime` の `frame_work_area_resnap_osuwari_tests.rs` を宣言する場所が書かれていない。今の `frame_work_area_resnap_tests.rs` は `frame.rs` の `#[path]` で宣言されているが、設計は `frame.rs` を「触らない」としている。`frame/work_area_sync.rs` の中で `#[path = "../frame_work_area_resnap_osuwari_tests.rs"]` として宣言するか、書き直す `frame_work_area_resnap_tests.rs` へ入れるかを、タスクの段で決める（`lib.rs` は触らない）。
- `apply_move_directive` で `place_anchored(.., PlaceCause::Script)` が比率と `last_placed` を書き換えた後に `move_window_to` が書き込みを断ると、書かなかった位置の比率が残る。比率の更新を書き込みの成功の後に回すか、断られたら戻す。
- ドラッグの途中で台本が `osuwari` を当てた窓は、`on_char_drag_end` がドラッグの始めの向き（`drag_anchor`）で記憶へ書く。記憶の門は、始めの向きでなく今の `Anchored` を見て判断する。

## 最終判定

- **判定: GO**
- **理由**: 今の配置の一本道・純粋な関数と記録を出す関数の分け方・同じウェーブの境界に沿っていて、設計が頼るコードの前提もすべて成り立つ。重大な指摘の 2 件は、記憶の門の置き場所と基準のモニタの見分け方の変更で、設計の構成は変わらない。
- **次の段**: 設計の討議（`/kiro-design-discussion window-snap`）で、重大な指摘の 2 件と OPEN QUESTION 1〜9 を決める。決めた内容を `design.md` に反映してから `/kiro-spec-tasks window-snap` へ進む。
