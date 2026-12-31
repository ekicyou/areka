# 設計検証レポート: currentghost-property-others

- 検証日: 2026-12-23
- 対象: `design.md`（`c03c3d2`）・`requirements.md`・`research.md`
- 方法: 設計が名指すコードを開き、型・関数・スレッド・鍵の順・呼び出しの順を設計の記述と照合した。環境は Linux なので、ビルド・テスト・実機の測りは行っていない。
- 以下のパスは、頭の `crates/` を省く。

## 1. 設計レビューの要約

設計の骨組み（層ごとの表・表から答える読み手・位置の計算の共用）は、今のコードに載る。間違っていると設計が崩れる 7 つの前提は、どれもコードで裏付けられた（2 節）。一方、要件を満たさない場面が 3 つ見つかった。3 つとも骨組みを変えずに直せる。

**判定: GO（条件付き）**。タスク生成の前に、3 節の 3 件を `design.md` に反映する。

## 2. 設計の前提とコードの照合

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

| 前提 | 結果 | 根拠 |
|---|---|---|
| 外形の表は、シェルを読み込むときに全部の面の分が出来ている | 正しい | `EmoWorld::bind_atlas` が最後に `SurfaceExtents` を置く（`areka-emo-compose/src/world.rs:302-318`）。`ShellTarget::take_world` は 1 度目でも `bind_atlas` を済ませて渡す（`areka-emo-present/src/shell_target.rs:276-284`）。`walk_extent` は有効かどうかを問わず着せ替えを辿る。`build_plan` は `world.extent` をそのまま使う（`areka-emo-compose/src/plan.rs:595`） |
| `apply_base_images` の前の番号の集まりが `defined` になる | 正しい | `build_with` は畳み込みの後に `apply_base_images` を呼ぶ。`fold_append` は、画像だけの番号にも空の面を作ってから足す（`areka-emo-compose/src/fold.rs:346-383`） |
| `resize_window_by` から純粋な計算を取り出せる | 正しい | 手順 3b（下端中央の付け替え）と `project_anchor` は、位置・大きさ・モニタの表だけで決まる（`areka-placement/src/follow/window_move.rs:288-319`）。引き戻しと寄せは `plan_resize_position` の中で後から当たる。守りへ渡す値もべき等の比較も付け替えた後の `raw` なので、`ResizeProjection.raw` を返す形で足りる |
| 表の更新と seriko への送りを同じ鍵の中で行える | 正しい | `SerikoSink::deliver` と `send_replace` はどちらも送り口へ積むだけで、返事を待たない（`areka-seriko/src/actor_sink.rs`・`actor_scope.rs`）。普通の台本の `emit` は事実の鍵を取らない。鍵の順「事実 → 表」は、`emit_with`・`send_replace` の両方で守れる。別名の解決は並びの先頭を採るので、2 か所で解いても答えは同じになる（`resolve.rs`） |
| `step` の直後・`execute_batch` の前に状態を写せる | 正しい | `drive_translating` の `step` は 2 か所で、どちらも次に来るのは `execute_batch` である（`areka-kanade/src/actor.rs:354-363, 405-408`）。バルーンと中断の禁止の変化も `step` を通る |
| 読み手を `Boot` の前に登録できる | 正しい | `boot_wired` は、読み口を作ってから kanade を起こし、最後に `KanadeMsg::Boot` を送る（`areka-ghost/src/runtime.rs:683-835`）。`wire_runtime` は `spawn_seriko` の後に `boot_runtime` を呼ぶ |
| `char<n>` を `char*` で引き直せる | 正しい | `PullRegistry::find` は完全一致だけで、`char*` の読みは鍵の表の側にしか無い（`areka-sylphya/src/pull.rs`・`keytable.rs:221`）。選択子の無い区切りを替えるだけなので、今の登録とはぶつからない |

依存の追加も要らない。`areka-session` は、型の名前を書かなければ `SurfaceFact` の欄を読める。形の数 81 個の内訳も合っている。

## 3. 重大な問題（3 件）

### 🔴 重大な問題 1: `free` の窓の寄せで、先読みと実際の窓が食い違う

**懸念**: 大きさが変わるとき、`free` の窓には引き戻しのほかに `clamp_grown_free_default` が当たる。既定の位置に居る窓が大きくなって作業領域から**一部でも**はみ出すと、中へ寄せる。`preview_resize` は寄せる前の位置を返すので、読んだ値と実際の矩形が違う。設計の「一致を約束する範囲」は、お座り・引き戻し・起動の並べ直し・足したスコープだけを挙げ、寄せを挙げていない。
**影響**: 引き戻し（`guard_visibility`）は、窓が作業領域と**まったく重ならない**ときだけ起きる。寄せは別の処理なので、要件 4.6 の除外に当たると読み切れない。今のテストの例（`follow_work_area_clamp_grow_tests.rs`）では、先読みの上端が `864`、実際は `336` になる。設計の一致テストは寄せの場面を挙げていないので、この差を見つけられない。
**提案**: 先読みの答えは今の設計（寄せる前の矩形）のままにする。台本がはみ出しを調べられるという要件 4.13 の目的に合うからである。そのうえで、(a)「一致を約束する範囲」と【仮定】に寄せを加える、(b) 要件 4.6・4.13 の「引き戻し」に寄せを含めることを設計ディスカッションで確かめる、(c) `resize_plan_agreement_tests.rs` に「既定の位置の `free` の窓が大きくなる」場面を足す、(d) `compat-architecture.md` 8 節に書く項目へ加える。
**要件**: 4.6・4.13・15.4
**証拠**: `design.md`「`scope(ID).surface(ID2).rect` の作り方」・「Unit Tests」1／`areka-placement/src/follow/work_area_clamp.rs:327-395`・`osuwari_seat.rs:145-158`

### 🔴 重大な問題 2: シェルの一覧が、ほかのゴーストと「今のシェル」で古いか値なしになる

> 今の形: `set_shell_dir` は `areka-runtime/src/frame/switch.rs`（`areka-session/src/hooks.rs` は無い）。

**懸念**: 2 つある。(a) 要件 9.13 は、ゴーストの切り替えと読み直しの後も「動いているどのゴーストの読みにも」新しい一覧を返すと定める。設計は、シェルの切り替え・読み直しでは「その席だけ」を写し直し、ゴーストの切り替え・読み直しでは起こした席の表だけを作る。(b) `shelllist.current` は、今のシェルのフォルダを一覧の行から探す（`find_dir`）。根を外しても席は今のシェルを着続けるので、最上位の `shell/` のシェルを着たままその根を外すと、写し直した一覧に行が無くなり、`current` の全項目が値なしになる。
**影響**: (a) 利用者が最上位の `shell/` へフォルダを足し、ゴースト A を読み直しても、ゴースト B の `shelllist.count` は前の数のままになる。(b) 着ているシェルの名前が読めず、要件 9.8 に反する。
**提案**: (a) シェルの切り替えと読み直し・ゴーストの切り替えと読み直し・descript の読み直しの終わりで `refresh_all_shell_lists` を呼ぶ。統合テスト 4 に「A の読み直しの後に B の一覧も替わる」を足す。(b) 一覧に行が無いときは、今のシェルのフォルダから読んだ 1 行を `current` 用に別に持ち、`index` だけ値なしにする。
**要件**: 9.8・9.13
**証拠**: `design.md`「出来事と表」・「シェルの一覧を写す時」・「ShellListTable」／`areka-session/src/hooks.rs`（`set_shell_dir`）・`areka/src/roots/edit.rs`（`apply` は席の今のゴーストに触らない）

### 🔴 重大な問題 3: 一度外したスコープを名指し直すと、直後の `surface.num` が `-1` になる

**懸念**: `surface.num` は `is_gone` を `ShownSurfaces` より先に見る。`is_gone` を立てるのは UI の `forget_scope_props`、下ろすのは UI の `finish_scope` で、どちらも台本の順に従わない。シェルの切り替えで外れたスコープや、作るのに失敗したスコープを `\p[2]\s[10]` で名指し直すと、窓が出来るまで `-1` を返す。
**影響**: 初めて名指したときは直後に `10` を返す（仮定 4）のに、2 度目は `-1` になる。要件 3.6 が満たされず、答えが窓の組み立ての速さにも左右される。
**提案**: 「外れた」の印を `ShownSurfaces` の側に置き、表と同じ鍵で守る。印を立てるのは、外した・作れなかった・取り消したとき。下ろすのは、そのスコープ宛ての `\p` か `\s` の合図を映すときにする。`ShellPropsTable::is_gone` は要らなくなる。`shown_surfaces_tests.rs` に「外す → `\p[2]\s[10]` → 直後の読みが `10`」を足す。
**要件**: 3.6・2.4・2.6
**証拠**: `design.md`「PropTables と ShellPropsTable」・【仮定 4】／`areka-runtime/src/frame/scope_add.rs`（`remove_scope`・`fail_scope`・`cancel_pending`・`ensure_scope`）

## 4. 小さな訂正

| # | 設計の記述 | 実際 | 直し方 |
|---|---|---|---|
| 1 | 「依存の向き」が `areka-placement` → `areka-ghost` で、「右の層だけが左の層を引く」（132 行） | 逆で、`areka-placement` が `areka-ghost` を引く（`areka-placement/Cargo.toml:23`）。書かれたとおりに `areka-ghost` から `areka-placement` を引くと循環する | `areka-ghost` を `areka-placement` の左へ移す。`areka-ghost` は emo-present・seriko・placement のどれも引かない |
| 2 | 統合テストを含めて「どれも実機・実 GPU・時計を使わない」（873 行） | 装着の相は `GraphicsCore` と `WucGraphicsResource` が有効になるまで何もしない（`areka-runtime/src/frame/attach.rs:165-172`）。シェルの往復の今の足場も窓と GPU を使う（`shell_balloon_switch_session_lap_test_support.rs`） | シェルの切り替えの通し（統合テスト 3）は今ある窓・GPU つきの足場を使うと書く。値の求め方は表の単体テストで確かめる |
| 3 | 統合テスト 6 は `PhysicalSizeSource` の偽物で行う | `PhysicalSizeSource` は大きさだけを返し、`ResizeFacts` に要る倍率を返さない（`drain_resnap.rs:509-512`） | `resize_facts_publish.rs` に、`next_show_scales` を抽象にした読み口を置く（`move_shift.rs` の `MoveShiftSource` と同じ形）。または、窓を出さずに `attach_target` した本物の `EmoPresenter` を使うと決める |
| 4 | 名指しの面の選び方は seriko と同じ関数を使う | 関数は同じでも材料がずれる。seriko は、シェルの差し替えの後、箱の表の知らせが届くまで前のシェルの番号の集まりで選ぶ（`actor_scope.rs:43-46`・`looper.rs:410-419`）。`ShownSurfaces` は頼んだ時に新しい集まりへ替わる | その間（数フレーム）に初めて名指したスコープで、表と画面が食い違いうる。`on_scope_named` に渡す番号の集まりを、差し替えの時に替わるものにするか、起こりうる差として書く |
| 5 | `publish_playing` を `handle_message` の終わりで呼ぶ | `handle_message` は表の取っ手を受け取っておらず、テストが約 50 か所で直に呼ぶ（`actor.rs:386`） | 取っ手を `LoopRuntime` に持たせ、`publish_playing(&mut self)` にする。署名もテストも変わらない |
| 6 | `StatusBoard` に何を写すかの関数名が無い | `State` には `snapshot()` と `snapshot_without_talk()` が在る。`get_status` の元は `snapshot()`（`status_query.rs:53`） | `State::snapshot()` を写すと書く。切り替え・終了の各段で実際に送る `Status` は `snapshot_without_talk()` から作るので、その場面だけ違いうることも書く |
| 7 | 数字だけの選び方は名前として比べる | `u32` に収まらない数字は、`parse_dotted` が `BadIndex` にして読み手まで届かない（`areka-sylphya/src/key.rs:153-156`） | 11 桁などの数字だけの名前のシェルと当たり判定は名前で引けない。`key.rs` を触らないなら、制限として 8 節に書く |

## 5. 設計の強み

1. **先読みと本物の移動が同じ関数を通る。** `project_resize` を両方が呼ぶので、規則が変わっても片方だけがずれない。面の `move` のずれ・同じ大きさの面・別名の鍵でもある番号も、コードの動きと合う形で扱っている。
2. **台本の順が構造で守られている。** 表の更新と送りを同じ鍵の中に置くので、`\s` の直後の読みが表示のフレームを待たずに決まる。`PlayingAnims`・`StatusBoard` も、書き手を 1 つのスレッドに限っている。

## 6. 要件の網羅と確かめやすさ

- 追跡の表は、15 の要件の全部の項目を載せている。3 節の問題に当たるのは 3.6・4.6・9.8・9.13 である。ほかに、7.6・9.7 が `u32` に収まらない数字だけの名前でだけ満たされない（4 節の 7）。
- 要件 15 は、4 節の 2 と 3 を直せば、テストの置き場と偽物の口が全部決まる。
- 仮定 1〜5 は、どれも今のコードと矛盾しない。仮定 4 は問題 3 と一緒に直す。

## 7. 最終判定

**GO（条件付き）**

**理由**: 層の境界・依存・スレッドの約束は今のコードと合い、もっとも危うい外形の表と位置の計算の取り出しも裏付けられた。3 件の問題は、写し直す範囲・印の置き場・約束の書き方の直しで済み、部品の構成は変わらない。

**次の手順**:

1. 設計ディスカッションで問題 1〜3 を決める。問題 1 は要件 4.6・4.13 の読み方の確認を含む。
2. 4 節の訂正を `design.md` に反映する。
3. `/kiro-spec-tasks currentghost-property-others` へ進む。

## 8. 確かめられなかったこと

- Windows でのビルド・テストの成否と、設計の「Windows で測る物」の 2 項目（写しの時間・`shell_rows` の時間）。
- 毎フレームの相を足したときの所要と、刻みで確保しないこと。
- 無いサーフェスを指した後に画面が変わらないこと（要件の記述を前提にし、表示の層の失敗の道は追っていない）。
- SSP の答え（要件の表の測りをそのまま前提にした）。
