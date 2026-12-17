# 設計の検証: shell-hover-animation

- 日付: 2026-12-18
- 入力: `spec.json`（language=ja・phase=design-generated）・`requirements.md`・`design.md`・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` のウェーブ C43 の表）
- やり方: `kiro-validate-design` の手順（分析 → 重い指摘 → 良い点 → GO／NO-GO）。設計の主張のうち、実装の道を左右するものをコードで確かめた。対話はしない（下請けの実行）。

## 1. 要約

設計は、既存の「着せ替えが成り立つ間だけ動く」仕組みを門 `SlotGates` に広げ、着ている組と見た目の組を seriko の中で分ける形で、要件 1〜10 を全部受け持てている。コードで確かめた主張はおおむね正しく、組み立ての向きにも依存の向きにも無理は無い。直すべき所は 3 つあり、どれも設計の文と計画の直しで済む。形を組み直す必要は無いので **GO** とする。

## 2. コードで確かめたこと

| 設計の主張 | 確かめた結果 |
|---|---|
| `current_binds` の本番の読み手は約 21 か所、着ている組として読むのは 5 か所 | 合う。定義を除いて 20 か所（`actor_scope.rs` 1・`bind.rs` 1・`looper.rs` 5・`looper_bind.rs` 3・`looper_refresh.rs` 3・`state.rs` 6・`crates/areka/src/offline_dump/mod.rs` 1）。着ている組として読むのは `state.rs` の 494・517・547・554 行と `bind.rs` の 480 行の 5 か所。`offline_dump` は乗っている名前を持たないので、見た目の組に替わっても振る舞いは変わらない |
| hover の鍵で ON にした組は、着たときと同じに始め直される | 合う。`refresh` が `renew_dressed`（`looper_refresh.rs` 93 行）を呼び、`renew_dressed` は `current_binds` を読む。見た目の組にすれば、乗った組は「新しく着た組」として `BindOn` と `fired` の扱いを受ける（`bind+runonce` も乗るたびに鳴る） |
| `apply_show` が `ShownSurface` を書き、次の刻みを起こせる | 合う。`show.rs` 324 行が表示成立点で、345〜358 行に `NativeExtent` を窓の entity へ書く前例がある（`&mut World` と `window` が手元にある）。`wintf::ecs::world::TickWaker::new().wake()` は在り、`areka-runtime` の `adapter.rs` などが使っている |
| 当たりの α は描き終えた絵から読むので、同じ刻みでは解けない | 合う。`hit.rs` の `resolve_hit` は `alpha_hits`（描画面の入れ物の α）を先に見る。ID の描き先は `apply_show` の中の `paint_hit` で塗られるが、α が揃うのは描いた後。次の刻みの `Input` の段が最も早い |
| `SerikoSink`・`FrameTime` は `areka-runtime` を触らずに入力から引ける | 合う。`SessionHooks::seriko_sink` は `fn(&World, GhostSeatId) -> Option<&SerikoSink>`（`areka-runtime` の `session_hooks.rs`）。`areka-runtime` は入力の普通の依存で、`areka-seriko` は今は試験だけの依存（普通の依存へ移しても `Cargo.lock` は変わらない）。`FrameTime(pub TimePoint)` と `WindowHidden` は wintf の公開の型 |
| `shell_carry.rs` は表示層の `last_binds` を控える | 合う。`capture_for_reload` の 250 行が `presenter.last_binds(...)` を読む |
| `char_watch` は排他の系で、`Changed<ShownSurface>` は前に回った後の変化だけを返す | 本番では合う（bevy_ecs 0.20 の排他の系は回るたびに変化の基準を自分の前回へ合わせる）。ただし既存のテストは `char_watch(&mut world)` を系の外から直に呼ぶので、そのままでは `Changed` が毎回真になる（8 節の気付き） |
| 行数: `actor.rs` 965・`state.rs` 885・`looper.rs` 928 | 合う（3 つ目の指摘を参照） |
| ウェーブ C43 のほかの 5 本と触るファイルが重ならない | 合う。ほかの 5 本は `areka-seriko`・`areka-emo-present`・`areka-emo-compose`・`areka-parsers`・`areka-input`・`areka-runtime/src/shell_carry.rs` のどれも触らない。`taskbar-thumbnail` が触る wintf の `ecs/window/{components,mod}.rs` に対し、本設計は `WindowHidden`（`ecs/window/window_hidden.rs`）を読むだけ |

決まりとの照合:

- **1 フレーム遅らせる解**: 当てはまらない。面が替わったときの見直しは「描いた絵の α が揃う最初の刻み」で行い、わざと遅らせる手当てではない。seriko は名前を持ち越して新しい面ですぐ絵を出すので、見直しの答えが前と同じなら食い違う刻みは 0。食い違うのは、新しい面で同じ名前の当たり判定が別の場所にあるときだけ（Open Questions の 2 に書いてある）。
- **プッシュとプル**: 合う。面の替わりは表示成立点で分かるのでプッシュ（`ShownSurface`＋`Changed`）。毎刻みの比べは足さない。
- **黙って捨てない**: 合う。読まない形・空の名前・どこにも無い名前・送り手が無い・鍵の毒に、それぞれ `warn!`／`error!`／`debug!` を割り当てている。送り手が無いときの見送りは `status_report.rs` の前例どおり。
- **決定論のテスト**: 10.1 の場面を全部、兄弟のテストのファイルに割り当てている。

## 3. 重い指摘

### 指摘 1: 面が替わったときの見直しの位置が、窓の動きを考えていない

- **問題**: 見直しは `HoverState.client`（最後に動いたときの窓 client 物理 px）で当たり判定を解き直す。ところが面が替わると、窓の大きさが変わり、下の辺に揃える置き方では窓の左上も動く。カーソルが画面の上で止まっていても、窓の中の位置は変わる。古い client の位置で解くと、新しい面の別の場所を見てしまう。
- **影響**: 要件 5.5・8.1 の「見たとおり」が、大きさの違う面の間の切り替え（よくある形）で崩れる。OS が窓の動きに合わせて `WM_MOUSEMOVE` を合成するなら、次の動きの道（`moved`）で直るが、それまでの刻みは誤った絵になる。直るかどうかも確かめていない。
- **直し方**: 見直しの位置を「最後に見た画面の位置を、見直す時点の窓の矩形で client へ写したもの」と決める（`HoverState` に画面の位置を足すか、窓の矩形の控えから引く）。合わせて、窓が動いた後に `PointerState` が更新されるか（OS が `WM_MOUSEMOVE` を合成するか）を OPEN QUESTION 4 と同じ実機の確かめに足す。決定論のテストに「面が替わって窓が動き、カーソルは止まったまま」の場面を足す。
- **要件**: 5.5・8.1・10.1
- **設計の箇所**: System Flows「止めたまま面が替わったとき」・AnimPlanner の表の「面が替わった」の行

### 指摘 2: 触るファイルの計画に、門の差し替えが届くファイルが抜けている

- **問題**: 設計は `dressed(binds)` を呼ぶ所として `looper.rs`・`looper_refresh.rs`・`looper_play.rs`・`looper_calls.rs`・`parts_drop.rs` を挙げる。実際にはほかに `parts.rs` の 444 行・`parts_refresh.rs` の 154・164 行・`settle.rs` の 40 行（書き出しの落ち着きの時間）も呼んでいる。`ShownSurface` を外へ出すには `crates/areka-emo-present/src/presenter.rs` の 101 行の `pub use` にも 1 語足す。
- **影響**: `dressed` を消して `may_start`／`may_continue` に替えるならコンパイルが呼び漏れを教えるので、動きが壊れる心配は小さい。けれども、ロードマップの C43 の表の触るファイルの欄と、C44・C45 の入る条件（seriko の同じファイルを触る `seriko-animation-options`）はこの一覧で決まる。また `settle.rs` で乗っている名前が無いときに hover の animation をどう数えるか（書き出しはカーソルを持たない）が決まっていない。
- **直し方**: Modified Files と「ウェーブ C43 の表の外に手が届くファイル」に `parts.rs`・`parts_refresh.rs`・`settle.rs`・`presenter.rs` を足す。`settle.rs` は「乗っている名前は無い（門は閉じている）として数える」と書く。ロードマップの表を「後で直す」のままにせず、どの段（タスク生成か完了）で誰が直すかをタスクに入れる。
- **要件**: 2.7・3.1・8.2（部品の門）、Boundary Context の Adjacent expectations（一覧の外を触るときは表を直す）
- **設計の箇所**: File Structure Plan の Modified Files・SlotGates の「今 `dressed(binds)` を呼ぶ所」の段落

### 指摘 3: `actor.rs` に足す行の見積もりが足りず、後の 2 本の余地が無くなる

- **問題**: 設計は `actor.rs`（965 行）に足すのを 15 行以内とする。数え直すと、`SerikoMsg::Hover` の腕と説明（約 4 行）、振り分けの腕（rustfmt の後で約 4 行。1 行にはならない）、`SerikoSink` の `worn` の欄と説明・`Clone`・`new`（約 4〜5 行）、`spawn_seriko` で `WornBinds` を作って 2 か所へ渡す行（約 2〜3 行）、起動時の `check_hover_keys`（1〜3 行）、子のモジュールの宣言（約 3 行）で、約 20 行になる。着地の後は 985 行前後。
- **影響**: 1,000 行の上限は守れる見込みだが、ロードマップでは C44 の `seriko-animation-options` と C45 の `parallel-visual-script` も `actor.rs` を触る。残りが 15 行ほどしか無いと、後の 2 本が上限で止まる。
- **直し方**: この spec の中で、`SerikoSink` の定義（型・`Clone`・`Drop`・`new`・送りのメソッド群。今 175 行目から）を兄弟のファイル（例 `actor_sink.rs`）へ移す。そうすれば `worn` の欄の追加もそちらに入り、`actor.rs` は大きく減る。移さないなら、`check_hover_keys` を `actor_shell_arm.rs` と起動の呼び手の側で呼ぶなどして、足す行を数えた表を設計に書く。
- **要件**: steering の 1 ファイル 1,000 行の決まり（`structure.md`）
- **設計の箇所**: Modified Files の `actor.rs` の行・Open Questions の最後の段落

## 4. 良い点

1. **再生の決まりを 1 か所に保った**: ループの形は `LoopTrigger::Always`、1 回の形は `Runonce` の時計をそのまま使い、新しく持つのは「スコープごとの乗っている名前」と「見た目の組」だけ。`current_binds` を見た目の組にして、着ている組の読み手 5 か所だけを `worn_binds` に替える仕分けは、コードの読み手の数と合っていて、再生・部品・`Show` の読み手を変えずに済む。`refresh` が `renew_dressed` を通るので、hover の鍵の組は着たときと同じ始め直しを自然に受ける。
2. **SHIORI の道と混ぜない**: アニメーション向けの名前 `anim_region` を SHIORI 向けの `HoverState.region` と別に持ち、送りは `send_mouse`（メニューの門・隠れた席の門・間引き）を通らない。`mouse-click-wheel-events` の「SHIORI の出入りはカーソルが動いたときだけ」を壊さずに 5.5〜5.7 を満たす。面の替わりは表示成立点からのプッシュで知らせ、`NativeExtent` と同じ書き方をなぞっている。

## 5. 判定

- **判定: GO**
- **理由**: 依存の向き・ウェーブの重なり・決まり（1 フレーム遅らせない・プッシュ・黙って捨てない）に反する所は無く、要件の全項目に受け持ちがある。3 つの指摘は、見直しの位置の決め方、計画のファイルの一覧、`actor.rs` の行の割り振りで、どれも形を変えずに設計の文と計画を直せば済む。
- **次の段**: 設計の討議（`kiro-design-discussion`）で 3 つの指摘を議題にする。直した後に `/kiro-spec-tasks shell-hover-animation` へ進む。

## 6. 討議への申し送り（重い指摘にしなかった気付き）

- **テストの変化の検出**: `char_watch_anim_tests.rs` は、既存のテストと同じく `char_watch(&mut world)` を系の外から直に呼ぶと、`Changed<ShownSurface>` が `world.clear_trackers()` まで毎回真になる。「解き直しは同じ名前でも送る」の確かめが重なって数えられないよう、刻みの間に `clear_trackers` を呼ぶか、`Input` の段の予定を回す形にする。
- **`ShownSurface` を書く窓**: `apply_show` はバルーンの面も通る。入力は `CharWindowMarker` の窓だけを見るか、表示層がキャラの窓にだけ書くかを決めておく。
- **`WornBinds` の中身**: 一度も着替えていないスコープは表に無い。`SerikoSink::worn_binds` が `None` を返したとき、`shell_carry.rs` が「着替えていない（既定のまま）」として扱えば今と同じ結果になる。この読み方を設計に 1 行書く。
- **バルーンの表**: `AnimationTable::from_world` はバルーンのスコープごとにも呼ばれる（`assets.rs` 629 行）。`check_hover_words` の照合はシェルの表だけに掛ける。
