# ギャップ分析: currentghost-property-others

> **要件ディスカッションの後の追記（2026-12-23）**: 開発者の裁定で、`surface(ID2).rect` は切り出さず本 spec に残す（1・4・9 節の「切り出す」は不採用）。`sticky-window` の読みも本 spec に入れる。対象は 39 行、規模は L（20〜23 タスク）。7 節の「変えるとよい要件」は `requirements.md` に反映済みで、カーソルのファイルの有無は見ない。5 節の決めのうち、1（切り出し）と 7（`animation.num` の範囲）は要件で決まった。全部の面の大きさを測る時間（8 節の 2）は Windows でしか測れないので、設計に仮の答えと外れたときに直す所を書く。（設計の段で、外形の表が読み込みで出来ていると分かり、この問いは無くなった。10.2 節）

> 2026-12-23・本ブランチ（`206f83e`・コードは `4a5ba9d` と同じ）で実物を読んで書いた。要件は `requirements.md`（未承認の下書き）。
> 行番号はこの時点の物。パスの頭の `crates/` は省く。
> **確かめていないこと**: この環境は Linux なので、Windows のビルド・テスト・実機の測りは 1 つも行っていない。下の「できる」は、コードを読んだ判断である。SSP も測っていない。

## 1. 要点

- 値を出す口と登録の型は在り、着地済みの 32 の形と今回の名前は 1 つも重ならない。38 行のうち 32 行は、今の仕組みに「写した表」を足せば出せる。5 行（ツールチップ）は値なしで決まり。
- 残る 1 行、`scope(ID).surface(ID2).rect` だけが別の重さである。面の大きさの表も、World の外で位置を求める関数も無い。要件 4.6 の「必ず一致」は、お座り・画面外からの引き戻しを含むと守れない。**別の spec へ切り出す案を推す**。
- 起動の最初の台本は、窓・表・読み手の登録より先に流れうる。着地済みの「スコープ → 窓の印の表」だけでスコープの有無を決めると、要件 12.4 を満たさない。
- 要件には、実物か測りと食い違う点が在る（7 節）。大きいのは、無いサーフェスの `\s[…]` の後の `surface.num`（SSP は `-1`）、最初の `\s` より前の `surface.num`（areka は何も出さない＝`-1`）、起動の直後の位置の値、数字だけのシェル名の前ゼロの 4 つ。
- 規模は、`surface(ID2).rect` を外せば M の上限をわずかに越える 16〜17 タスク、含めれば L（19〜22 タスク）。

## 2. 今のコード

### 2.1 読む口と登録の決まり

| 事実 | 根拠 |
|---|---|
| 登録は「名前の形」1 つに読み手 1 つ。選択子を `(*)` に寄せた文字の**完全一致**で引く。前方一致や後ろの省略は無い | `areka-sylphya/src/pull.rs:35`・`:67` |
| 同じ形への 2 度目の登録は、記録も出さずに前の読み手を置き換える。取り消す口は無い | `pull.rs:58` |
| 読み手はほかのスレッドの返事を待たない。チャネルの受け取り・アクターへの問い合わせ・メッセージを送る OS の関数を使わない | `pull.rs:13`（約束の文だけで、型では縛っていない） |
| 引く順は 住み場所 → 読み手 → 既定値。住み場所に値が在れば読み手は呼ばれない | `areka-sylphya/src/reader.rs:184` |
| SET 有効の名前は住み場所が無く（`home: None`）、読み手だけが答える。ほかの `currentghost.*` は先に sylphya の番人へ聞く | `areka-sylphya/src/keytable.rs` の `KEY_TABLE` |
| 名前の英字は、括弧の中も含めて小文字になる。数字だけの括弧は `ByIndex(u32)` になる | `areka-sylphya/src/key.rs` の `parse_seg` |
| ゴースト 1 体につき実行系・sylphya・読み手の表が 1 組在る。複数のゴーストの値は、作りの上で混ざらない | `areka-ghost/src/runtime.rs` の `boot_wired`・`areka/src/mcp/get_property.rs` |

**重なりの確かめ**。着地済みの形は、読み手の 28 と速い住み場所の 4 つ。今回足す形とは、文字として 1 つも一致しない。

- `ghost_session_scope_rect.rs`: `scope(*).rect`・`balloon.scope(*).{rect,x,y}`・`balloon.count`
- `ghost_session_scope_monitor.rs`: `scope(*).currentmonitor.{rect,work,primary,bpp}`
- `ghost_session_balloon_props.rs`: `balloon.scope(*).` の 13 項目と `balloon.{name,path,craftman,craftmanw,craftmanurl,homeurl}`
- `ghost_session_scope_scale.rs`（速い住み場所）: `scope(*).scaling`・`scope(*).currentmonitor.dpi` とバルーンの同じ 2 つ

`balloon.mousecursor.*` は `balloon.` の下だが、上の 6 つの名前と形が違う。`scope(*).x`（本体の基準点）と `balloon.scope(*).x` も別の形である。置き換えが無言なので、「全部の形が互いに違う」ことを 1 本のテストで縛る価値が在る。

**`char*.bind.menu` の穴**。`char*` に数字を当てる処理は、書き込みの仕分け `fits_full_key`（`keytable.rs:210`）にだけ在り、読み手の表には無い。`currentghost.char*.bind.menu` で登録しても `currentghost.char2.bind.menu` は引けない。スコープの番号の上限は `i32::MAX`（`areka-placement/src/scope_set.rs:8`）なので、先に全部を登録する方法も取れない。5 節の決め 3 で選ぶ。

### 2.2 値の群れごとの事実

| 群れ（要件） | 今どこに在るか | スレッド | 足りないもの | 印 |
|---|---|---|---|---|
| `name`・`sakuraname`・`keroname`（10） | `mount().names`（`GhostNames`）。descript の読み直しは `GhostRuntime::set_names`（`runtime.rs:280` の後）が替える | UI | 読む形だけ | 小 |
| `craftman*`・`homeurl`・`char<n>.name`（3・10） | ゴーストの descript に在るが、`GhostNames`（`areka-parsers/src/package/model.rs:96`）は 4 欄だけ。バルーン用の `balloon_descript_names`（`areka-ghost/src/catalog.rs`）が手本 | 読み込み | 読み手の関数 | Missing |
| `path`（10） | ゴーストの根 | UI | 末尾の `\`。着地済みの決めが在る | 小 |
| `username`（10） | kanade が起動の照会の答えを `ResourceSink` で渡し、sylphya の平らな名前へ入る（`sylphya_wiring.rs:165`） | kanade | 読み手から番人へ聞くと約束に反する。渡すときに表へも写す | Constraint |
| `scope.count`・スコープの有無（2） | `ScopeWindowTable`（`ghost_session_scope_rect.rs`）と `GhostWindows` | UI が書く | 窓が生える前は空（2.3 節） | Constraint |
| `seriko.defaultsurface`（3） | `DefaultSurfaces::surface(scope)`（`areka-placement/src/descript_window_keys.rs:41`）。要件の書き方と同じ値を返す | UI | 表への写し | 小 |
| `surface.num`（3） | 正しい答えは 1 か所に無い（2.4 節） | 台本・seriko・UI | 台本の順で決まる表 | Missing |
| `animation.num`（3） | seriko の `LoopRuntime.playback`（スコープ×面の種類 → 番号 → 再生）。スレッドの中だけの持ち物 | seriko | 写し。手本は `WornBinds`（`areka-seriko/src/state_hover.rs:21`） | Missing |
| `x`・`y`・`surface.x`・`.y`（4） | OS の矩形を読む `WindowRectFn` と窓の印の表 | どこからでも | `RectPart` に下・中央を足す | 小 |
| `surface(ID2).rect`（4） | 無い（2.5 節） | — | 大きさの表と位置の計算 | Missing・Unknown |
| `surfacelist.all`（5） | `EmoWorld::surface_ids`。判定用の写し `SkinFacts` に全スコープ分が既に在る | UI が写す | 読む口 | 小 |
| `surfacelist.defined`（5） | 面の表は、定義の在る面と画像だけの面を区別しない | 読み込み | 定義の番号の集まり | Missing |
| ゴーストの `mousecursor*`（6） | `read_ghost_cursor_keys`（`areka-runtime/src/shell_cursor_table.rs:264`）。`.text`・`.wait` は書かれていたことだけを残す | 読み込み | 書かれた綴りの控え | Missing |
| バルーンの `mousecursor*`（6） | 読む所が無い | — | 4 つの鍵を読む関数 | Missing |
| `seriko.cursor.*`（7） | `read_cursor_braces` は `BTreeMap` に入れるので書かれた順が消える。原文の `CursorBrace` は順も綴りも持つ | 読み込み | 順と綴りを残す一覧 | Missing |
| `shelllist.*`（9） | `shells_for`（`areka-ghost/src/catalog_shells.rs:98`）が並びも隠しシェルも返す | 呼んだスレッド | 表への写しと、写し直す時（2.6 節）。`Identity` に `craftmanurl`・`homeurl` の欄は無い | Missing |
| `*.bind.menu`（10） | シェルの descript の `sakura.menu` ほかを読む所が無い | — | 読む関数。登録の形（2.1 節） | Missing |
| `status`（11） | kanade の `State::snapshot()` → `ExecutionStatus::derive` → `render()` | kanade | 表への写し（2.7 節） | Missing |
| ツールチップの 5 項目（8） | 無い | — | 台帳の記述だけ。登録しなければ値なしになる | なし |

### 2.3 起動の最初の台本は、窓も表も登録も待たない

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

順は次のとおり。

1. `wire_runtime` が資産と表を作り、`boot_runtime` を呼ぶ（`areka-runtime/src/lib.rs`）。
2. `areka_ghost::boot_wired` の終わりで `KanadeMsg::Boot` を送る（`areka-ghost/src/runtime.rs:830`）。ここから先、`OnBoot` の台本はいつ流れてもよい。
3. 戻った後で `rewire_runtime_consumers` が読み手を登録する（`areka-session/src/ghost_session_runtime.rs`）。
4. 起動の 1 体目は、矩形の読み手の登録がさらに遅く、席を据えるとき（`ghost_seats.rs:187`）になる。
5. 窓は次の `Input` の段で生え（`commit_ghost_windows`）、窓の印は `FrameFinalize` で表に入る。

ここから 3 つのことが言える。

- **登録の遅れ**: 2 と 3 の間に読まれると、登録前なので値なしになる。別プロセスの SHIORI の読み込みより短いので、ふだんは当たらない。順の保証は無く、偽の SHIORI を使うテストではばらつきの元になる。
- **スコープの有無**: `ScopeWindowTable` で決めると、窓が生えるまで `scope.count` は `0`、`scope(0).name` は値なし、`surface.num` は `-1` になり、要件 12.4 に反する。起動のスコープの集まりは窓より先に決まっている（`StartupDescriptValues.scopes`）ので、そこから表を先に埋める。バルーンの `prefill_boot_props` が同じことをしている。
- **位置の値**: 窓の印が無ければ OS に聞けない。先に埋める方法は無いので、要件 12.4 は位置の項目では守れない。

### 2.4 `surface.num`

- `\s` の解決は決まった答えになる。別名が複数の番号を持っていても、いつも先頭を選ぶ（`areka-seriko/src/resolve.rs` の `SurfaceResolver::resolve`）。同じ解決器の写しを、台本のスレッドの `SerikoSink` が `SkinFacts` として持つ（`actor_sink.rs:176` の `emit_with`）。**台本のスレッドだけで、seriko を待たずに答えを決められる**。
- 受け口の並びは surface が 2 本目、`\![get,property]` が後ろの方（`areka-session/src/runtime_boot.rs`・`areka-ghost/src/runtime.rs`）。合図は 1 つずつ全部の受け口へ配られるので、`\s[10]\![get,property,…]` の順は守られる。
- seriko の持つ「今の面」は使えない。seriko は別スレッドなので、直後の読みに間に合わない。シェルに無い番号でも `Shown(番号)` に替わる（`state.rs` の `apply`）が、画面は前の絵のまま（`areka-emo-present/src/presenter/show.rs:163`）なので、番号も食い違う。

台本の `\s` のほかに、面を替える出来事が 5 つ在る。表はどれも拾わなければならない。

| 出来事 | 決める所 | 台本の受け口を通るか |
|---|---|---|
| 最初の `\s` より前 | 装着は何も出さない。「シェル表示なし（surface -1）」（`frame/attach.rs:421`） | 通らない |
| `\p[n]` の名指しで既定の面を出す | seriko の `on_scope_named`（`actor_scope.rs`） | 合図は通る。面は seriko が選ぶ |
| シェルの切り替えで面が無い | seriko の `fall_back_shell_surfaces`。材料の `ShellSurfaceFallback` は `send_replace` の引数に在る | 通らない |
| 読み直しで前の面を出し直す | `shell_carry::replay` が `SerikoSink` を直に使う | 並びは通らず、`SerikoSink` は通る |
| スコープを外す・作り直す | `scope_add.rs`・切り替えの `keep` | 通らない |

`BalloonFaceCueSink` のように受け口を 1 本足すだけでは、読み直しの出し直しを取りこぼす。`SerikoSink` の中で決めれば、台本・名指し・出し直し・切り替え（`send_replace` は事実の鍵の中で動く）が同じ所を通る。ただし事実は装着まで `None` なので、起動の前に解決器と面の集まりを入れておく。

### 2.5 `surface(ID2).rect` が重い理由

1. **大きさの表が無い**。面の大きさは、そのたびに合成の計画を組んで求める（`areka-placement/src/measure.rs` の `compose_size`・`compose_alone`）。計画の元の `EmoWorld` は別スレッドへ渡せない（`areka-emo-compose/src/world.rs:421`）。読み手の中では測れないので、UI で全部の面を先に測ることになる。面が数百在るシェルでの時間は**測っていない**。
2. **大きさは着せ替えで変わりうる**。計画は着せ替えの集まりを受ける。着替えるたびに表を作り直すか、ずれを認めるかになる。
3. **位置の計算は World を書き換えられる形で借りる**。`resize_window_by`（`follow/window_move.rs:183`）→ `plan_resize_position`（`follow/osuwari_seat.rs:135`）が、揃え方・作業領域・画面外からの引き戻し・大きく育った窓の寄せ・お座りを順に当てる。結果だけを返す純粋な関数は無い。
4. **引き戻しの後の位置は、出した時の事情に依る**。お座りは相手の窓の今の位置で決まる。要件 4.6 の「直後に出せば同じ矩形」は、揃え方が下・上・左右・自由で、引き戻しが起きないときに限れば守れる。

使い道は「表情を変える前に画面の端を確かめる」ことで、検体のゴーストでの使用は確かめていない。

### 2.6 シェルの一覧を写し直す時

`shells_for` は、フォルダの一覧とシェルごとの descript の読みを毎回行う。読み手の中では呼ばず、次の時に写す。

- 起動・ゴーストの切り替え・読み直し: `rewire_runtime_consumers`
- シェルの切り替え: 今のシェルの印だけ替われば足りる。`frame/switch.rs` の `finish_shell` が `set_shell_dir` を呼ぶ所
- インストールの完了: 本体の `install/`。最上位の `shell/` に入ったシェルは、**動いている全部のゴースト**の一覧に効く。エイリアスは別のゴーストの分も在りうる
- 根の並びやエイリアスの表が替わったとき: 要件 9.13 に書かれていない

UI のスレッドで行うか作業スレッドで行うかは、読む量で決まる。右クリックメニューは、開くたびに UI のスレッドで同じ関数を呼んでいる（`areka/src/menu/shell_frame.rs:54`）。

### 2.7 `currentghost.status` をどこで写すか

- kanade の状態は `drive_translating`（`areka-kanade/src/actor.rs`）の中の `step`（`:354`・`:405`）で替わる。UI からの知らせ（見えているバルーン・中断の禁止）も同じ道を通る。写す所は 2 か所で足りる。
- **写すのは `step` の直後、`execute_batch`（`:363`）の前でなければならない**。`execute_batch` は台本の起動も SHIORI への往復も行う。後で写すと、起動した台本が先に走って `talking` の無い値を読む。SHIORI が `OnBoot` の最中に聞いてきたときも古い値になる。
- `online` だけは、kanade がメッセージを受けたときに外の数を写す（`sync_online`）。読む側で `OnlineCounter::is_online`（ロックなし）を合わせれば遅れない。合わせなければ、次の毎秒の合図まで最大 1 秒ほど遅れる。
- `StatusQuery` へ聞く形は使えない（要件の「分かっていること」1 のとおり）。
- 表は `areka_ghost::boot_wired` で作り、`KanadeConfig` の欄で渡し、`Boot` を送る前に登録できる。`choice_wake`・`boot_record` が同じ渡し方をしている。

### 2.8 切り替えと読み直し

| 出来事 | 表はどうなるか | すること |
|---|---|---|
| ゴーストの切り替え・読み直し | 実行系・`RuntimeWiring`・表が全部新しくなる | 作るときに埋める |
| SHIORI だけの読み直し | `RuntimeWiring` と表は残り、実行系と読み口が新しくなる（`rebuild_runtime_in_place`） | 登録をやり直す。`status` と `username` の表は新しくする |
| シェルの切り替え | 実行系も `RuntimeWiring` も残る | 事実の差し替えと同じ所で、面の一覧・カーソル・`bind.menu`・今のシェルを替える。`surface.num` は戻り先の決めを当てる |
| バルーンの切り替え | 同上（`finish_balloon`） | カーソルの 4 値を替える |
| descript の読み直し | `set_names` だけが呼ばれ、名前の 4 欄が替わる | 名前のほかの descript の値もここで替える |
| スコープの追加・削除 | `finish_scope`・`remove_scope` | 行を足す・消す |

### 2.9 着せ替えの部品と `animation.num`

seriko の再生は 2 か所に分かれる。`LoopRuntime.playback` は、面に直に書かれたアニメーション（`always` を含む）を持つ。`parts`（`PartClocks`）は、element やコマが指した子の面のアニメーションを持つ。子の面の番号は親の番号とぶつかりうるので、混ぜると意味が無くなる。要件 3.9〜3.11 は、どちらを入れるかを書いていない。推しは前者だけである。

写しは刻み（16 ミリ秒）ごとに通る道に入る。この道には確保を数えるテスト（`looper_alloc_tests.rs`）が在るので、再生の顔ぶれが替わったときだけ書く形にする。写しは最後に処理した時点の値で、「読んだ瞬間」とは最大 1 刻みずれる。

## 3. 進め方の案

### 案 A: 今の部品を広げる

`ScopeWindowTable`・`BalloonPropsTable`・`SkinFacts`・`ShellCursorAssets` に欄を足し、読み手は `ghost_session_scope_rect.rs` と `ghost_session_balloon_props.rs` に足す。

- 良い点: 新しいファイルが少ない。配線（`PropertyTables`）も変えずに済む所が多い。
- 悪い点: `BalloonPropsTable` にシェルの値が入り、名前と中身が合わなくなる。`ShellCursorAssets` は UI 専用の資源で、別スレッドから読めない。窓の表は起動の前に空なので、2.3 節の問題が残る。

### 案 B: 全部を 1 つの新しい表にまとめる

`areka-runtime` に `ShellPropsTable` を置き、面・スコープ・カーソル・一覧・状態を全部入れる。

- 良い点: 切り替えで 1 度に入れ替えられる。読み手の登録も 1 ファイルになる。
- 悪い点: `status`・`username`・ゴーストの descript の値は、`areka-ghost` の中で `Boot` の前に手に入る。上の層の表を待たせると、起動の順の問題を自分で作る。書き手が 4 つのスレッドになり、1 つの鍵を分け合う。

### 案 C: 値の元の層ごとに表を分ける（推し）

| 表 | 置き場 | 入れるもの | 登録する時 |
|---|---|---|---|
| ゴーストの値 | `areka-ghost` | 名前・`path`・`username`・ゴーストのカーソル・`status` | `boot_wired` の中、`Boot` の前 |
| シェルとスコープの値 | `areka-runtime` の新しい表（`BalloonPropsTable` と同じ持ち方） | スコープの顔ぶれ・既定の面・面の一覧・カーソルの一覧・`bind.menu`・今の面 | `rewire_runtime_consumers` |
| 再生中の番号 | `areka-seriko`（`WornBinds` と同じ持ち方） | `animation.num` | 同上 |
| 位置 | 今の窓の印の表＋OS | `x`・`y`・`surface.x`・`.y` | `ghost_session_scope_rect::wire_reader` |
| シェルの一覧 | `areka-session` | `shelllist.*` | 同上 |

- 良い点: 書き手のスレッドごとに鍵が分かれる。`areka-ghost` の分は登録の順が保証される。先例が在る形だけで組める。
- 悪い点: `scope(ID).name` は、名前（ゴーストの値）とスコープの顔ぶれ（窓の側）の 2 つの表を読む。切り替えの途中に、表どうしが 1 フレームほど食い違いうる。

SET 有効でない固定の値（`name`・`path`・`craftman*`・`homeurl` ほか）は、読み手を作らずに `publish_static` の点つきの値として載せる形も取れる。番人へ `Boot` の前に積まれるので順が決まり、`set_names` の出し直しにも乗る。点つきの値を消す口は無いので、書かれていない値は空の文字で上書きする（要件 10.2 と合う）。

どの案でも、読み手の登録を起動の前に済ませるかが別の選びになる。`boot_runtime` に表の束を渡せばできるが、起動の関数の引数が増える。

### 進める順（案 C）

1. 表と登録の土台、固定の値、`status`
2. スコープの顔ぶれ・`surface.num`・位置・面の一覧
3. カーソル・シェルの一覧・`bind.menu`
4. `animation.num`
5. 切り替えと読み直しの通しのテスト、台帳と文書

## 4. 規模・難しさ・分け方

| まとまり | タスクの目安 | 労力 | 危うさ |
|---|---|---|---|
| 土台・固定の値・`username` | 2 | S | 低: 着地済みの型の繰り返し |
| `status` | 1〜2 | S | 中: 写す位置を誤ると、たまにだけ古い値になる |
| スコープの顔ぶれ・名前・既定の面・`scope.count` | 2 | S | 低 |
| `surface.num` | 2 | M | 中: 面を替える出来事が 6 つ在る |
| 位置の 4 項目 | 1 | S | 低 |
| 面の一覧 2 つ | 1 | S | 低 |
| ゴースト・バルーンのカーソルと一覧 | 2 | M | 低 |
| シェルの一覧・`bind.menu` | 2 | M | 中: 写し直す時の取りこぼし |
| `animation.num` | 1 | S | 中: 刻みの道に手を入れる |
| 通しのテスト・台帳・文書 | 2 | S | 低 |
| **小計** | **16〜17** | **M** | **中** |
| `surface(ID2).rect` | 3〜5 | M〜L | **高**: 大きさの表の時間が分からず、位置の計算を World から切り離す |

合わせると 19〜22 で、M（12〜16）には収まらない。外しても 16〜17 なので、見積もりは M の上限になる。

- **推しの分け方**: `scope(ID).surface(ID2).rect` の 1 行だけを新しい spec へ移す（仮の名前 `surface-rect-preview-property`）。本 spec は 37 行、`sticky-window` を足すなら 38 行になる。移した先では、大きさを測る時間を先に測り、位置の計算の純粋な芯を取り出してから要件 4.6 の条件を決める。
- **ほかの分け方**: 動く値（`surface.num`・`animation.num`・位置・`status`）と、定義の値（名前・カーソル・一覧）の 2 本に割る。どちらも S〜M になるが、同じ表・登録・台帳・`compat-architecture.md` を 2 度触る。
- **分けない**: L として 1 本で進める。1 本の PR が大きくなり、一番危うい 1 行がほかの 37 行の着地を止める。

### 1,000 行に近いファイル

目安は 1 ファイル 1,000 行以下で、番人のテストが見張る（`.kiro/steering/structure.md:184`）。

| ファイル | 行 | 触る理由 | 逃がし方 |
|---|---|---|---|
| `areka-emo-present/src/shell_target.rs` | 992 | 定義の在る面の番号を運ぶ | 番号の計算は新しいファイルに置く。欄と読む口で 5 行ほどになり、余りをほぼ使い切る。`shell-tooltip` も同じファイルを触る |
| `areka-kanade/src/actor.rs` | 988 | `status` を写す | 中身は `status_query.rs` の隣の新しいファイル。呼ぶ 2 行だけを足す |
| `areka-kanade/src/schedule/events.rs` | 1,000 | 触らない | — |
| `areka-runtime/src/frame/drain_resnap.rs` | 973 | 触らない（位置の先読みを入れるなら触る） | — |
| `areka-runtime/src/frame/switch.rs` | 937 | 切り替えの後の写し直し | 呼び出しだけを足す |
| `areka-seriko/src/looper.rs` | 933 | 再生中の番号の写し | 新しい子のファイル |
| `areka-seriko/src/state.rs` | 919 | 触らない見込み | — |
| `areka-ghost/src/runtime.rs` | 891 | 表と登録 | 登録は新しいファイル |
| `areka/src/mcp/get_property_tests.rs` | 852 | 期待の書き直しと追加 | 38 項目の分は新しいテストのファイル |
| `areka-session/src/ghost_session.rs` | 763 | `mod` の行 | 影響は小さい |

`areka-runtime/src/assets.rs`（702）・`lib.rs`（787）・`areka-session/src/reload.rs`（847）にも数行ずつ足す見込み。

## 5. 設計で決めること

1. **`surface(ID2).rect`** を切り出すか、条件つきで残すか、値なしにするか。
2. **`surface.num` を決める所**。`SerikoSink` の中か、受け口を足して残りの出来事を別々に写すか。推しは前者。
3. **`char<番号>.bind.menu` の登録**。(a) スコープを足すたびに登録し、外れたら読み手が値なしで答える。(b) sylphya の表に `char*` を当てる。(b) は `areka-sylphya` に手が入り、同じ列の spec とぶつかる。推しは (a)。
4. **読み手を登録する時**。`Boot` の前へ動かすか、今の順のままにして残るすき間を文書に書くか。
5. **固定の値の出し方**。`publish_static` か読み手か。
6. **`status` の写しに入れる物**。文字だけか、`ExecutionSnapshot` を入れて `online` を読む側で合わせるか。推しは後者。
7. **`animation.num` に入れる再生**。面に直に書かれた物だけか、子の面の物も入れるか。
8. **カーソルの綴りをどこに控えるか**。`CursorBrace` から順つきの一覧を別に作る（`ShellCursorAssets` は変えない）か、今の表に順と綴りを足すか。
9. **当たり判定名の大小だけが違う行**。areka の表は綴りどおりに別の行として持つ（`read_cursor_braces`）。要件 7.5 は大小を区別しないので、`Head` と `head` が両方在ると 1 つに決まらない。先に書かれた方か、綴りの同じ方を先にするか。名前は小文字で届くので、後者は選べない。
10. **`surfacelist.defined` の求め方**。`Shell` の見出しと `surface.append` の相手を展開し、面の表に在る番号と合わせる。`surface.append` だけの面が残るのは、画像で在る面に限る（`areka-emo-compose/src/fold.rs:338`）。
11. **シェルの一覧を写すスレッドと、全部のゴーストへ知らせる道**（2.6 節）。
12. **表をまたぐ値の揃い方**。切り替えの途中に 1 フレームの食い違いを認めるか。
13. **`scope(ID).surface.num` の「スコープが在る」の決め方**。窓の表・起動の集まり・名指しで作成待ちのスコープのどこまでを「在る」とするか。同じ台本で `\p[2]` の直後に読んだときの答えがここで決まる。

## 6. ほかの未完了 spec との重なり

| spec | 重なる物 | 影響 |
|---|---|---|
| `seriko-missing-surface-default` | 無いサーフェスの `\s` の後の `surface.num` | **要件 3.7 とぶつかる**（7 節）。向こうが方針を決める |
| `composite-shell` | `surface.num` の番号・面の一覧・`fold.rs`・`shell_target.rs` | 借りた面の番号が `surfacelist.all` に入るかは、どちらの要件にも無い |
| `shell-tooltip` | ツールチップの 5 行・`shell_target.rs` | brief は「値を返す所と SET をどちらが作るかを要件で決める」としている。本 spec の【仮定 3】と合わせる |
| `zorder-property` | `ghost_session*.rs` の登録・`compat-architecture.md` 8 節 | 形は重ならない。`areka-sylphya` のソースに `zorder` と書くと見張りが落ちる（`zorder_property_deferral_tests.rs`） |
| `system-property-values`・`property-catalog-lists` | `dotted.rs` の説明・`property.toml`・8 節 | 形は重ならない。`ghostlist(…)` の引き方とシェルの引き方（要件 9.6）は揃えたい |
| `ghost-uuid` | 括弧の中を小文字にする処理（`key.rs`）・シェルの引き方 | 向こうが `key.rs` を直す。引く関数を 1 つにまとめておくと足しやすい |
| `ghost-material-metadata` | `catalog.rs` の `Identity` | シェルの `craftmanurl`・`homeurl` を `Identity` に足さず、別に読めばぶつからない |
| `popup-menu-shell-look` | シェルの descript の `sakura.menu` ほか | 読む関数を先に作る側になる。置き場を共有できる形にする。brief は `*.bind.menu` を範囲の外とし、持ち主を古い名前 `currentghost-property-tree` で書いている |
| `popup-menu-redesign` | なし（brief に該当の語が無い） | — |
| `surface-restore-event` | 本体と相方の今の面を kanade へ渡す | `surface.num` の表が在れば使える。向こうの brief は `current_surface_id` を元と見ている |
| `surfaces-basepos` | 基準点（`areka-placement/src/basepos.rs`） | `x`・`y` は OS の矩形だけから求めるので、面ごとの基準点を読むときは、面の番号と倍率も要る |

**`currentghost.seriko.sticky-window`**: 値を読める未完了の spec は無い。`zorder-property` の brief は SET の台帳の持ち主として名を挙げるだけで、`shell-multi-compose` は別の話をしている。網羅台帳の担当は完了した `areka-P0-sylphya-set-ledger` で、note は値の持ち主を `currentghost-property-tree`（これも完了）と書いている＝**拾い手が居ない**。元の `StickyGroupLedger::groups()`（`areka-placement/src/sticky_group_ledger.rs:123`）は席の表に在り、書き手は 4 つの関数に集まっている（`apply_set_sticky`・`apply_reset_sticky`・`replace_sticky_descript`・`seed_sticky_descript`）。UI の持ち物なので写しが要る。読みだけなら 0.5〜1 タスク。正典は、組が 1 つも無いとき「値なし」と書く（空の文字列ではない）。

## 7. 要件の確かめ

### 事実の節

「今のコードと SSP の測りで分かっていること」の 1〜4 は、実物と一致した。台帳の 38 行も数えて一致した（`property.toml` で担当が本 spec の行は 38、全部 `vocabulary-only`）。1.2 の SHIORI の `GetProperty` の道も在る（`areka-ghost/src/host_request_sink.rs`）。

SSP の測りの表には、次の 2 つが抜けている。どちらも要件の仮定に効く。

| 測り | SSP の答え | 出どころ |
|---|---|---|
| `\0\s[9998]`（無い面）の後の `scope(0).surface.num` | `-1` | `completed/descript-window-keys/research.md:205` |
| `currentghost.icon`（descript に書かれていない） | 値なし（`NG:`） | `doc/ssp-mcp/survey.md` 7.1 |

### 変えるとよい要件

| 要件 | 理由 | 変え方の案 |
|---|---|---|
| 3.7 | SSP は `-1`、本文は「前の値」。扱いは `seriko-missing-surface-default` が決める。向こうが既定の面を出すと決めれば、答えは既定の面の番号になる | 「画面に出ている面の ID を返す（今の areka は表示を変えないので前の値）」と書き、向こうの決めに従うと足す。SSP との違いを 14.2 に載せる |
| 3.3・3.5・12.4 | 最初の `\s` より前は、シェルを何も出していない（`attach.rs:421`）。答えが書かれていない | 「まだ一度もサーフェスを出していないスコープは `-1`」を足す |
| 4.5〜4.8 | 2.5 節のとおり、値の割に重く、4.6 は全部の場面では守れない | 別 spec へ移す。残すなら 4.6 を「揃え方がお座りでなく、画面外からの引き戻しが起きないとき」に限り、お座りは値なしにする |
| 4.10・12.4 | 窓の印が生えるまで位置は読めない（2.3 節）。2 つの要件がぶつかる | 12.4 から位置の項目を除く |
| 6.5 | バルーンの 4 項目と `.text`・`.wait` は、使わないファイルを確かめるためだけに読むことになる。目的は「書き換える前の定義を知る」こと | 書かれた綴りをそのまま返す。形が読めない値も同じにする。【仮定 10】の後半を取り下げる |
| 7.2・7.3 | 「areka が使っている定義」だと、ファイルが無い行の有無で `count` と `index` がずれる | 「行として読めた定義」にし、ファイルの有無を見ない（6.5 と揃える） |
| 7.5 | 大小だけが違う 2 行が在ると決まらない | 「複数当たれば先に書かれた行」を足す |
| 7.6・9.7 | 名前の解き方が数字を `u32` にするので、`shelllist(007)` は `7` になり、前ゼロが消える。`u32` を越える数字は読めない名前になる（値なしと警告） | 前ゼロを無視して数として比べると決めるか、できないことを 14.2 に載せる |
| 9.6 | 9.10 の `path` は末尾に `\` が付く。その値を括弧に入れて引けるかが書かれていない | 末尾の `\` の有無を問わない、と足す |
| 9.13 | 根の並びとエイリアスの変更、ほかのゴーストの最中のインストールが抜けている | 「動いているどのゴーストの一覧にも効く」と、根とエイリアスの変更を足す |
| 3.9〜3.11 | 子の面のアニメーションを入れるかが無い（2.9 節） | 「一番上の面に書かれたアニメーションだけ」を足す |
| 10.2・【仮定 6】 | SSP は書かれていない `icon` に値なしと答えた。`icon` は汎用プロパティ名ではないので、`craftman` などが同じとは限らない | 推しは今のまま（着地済みの `balloon.` と揃う）。測りとの違いを理由に書く |
| 11.4・11.5 | `online` の遅れ（2.7 節）と、台本の起動直後の読みが書かれていない | 「台本の最初の読みで `talking` が入っている」を足す。`online` は設計で遅れを無くすか、許す幅を書く |
| 15.7 | `areka-shiori-client/tests/v4_inproc.rs` などは自分の受け口で答えるので影響しない。書き直しは 3 本で合っている | 変えなくてよい |

### 仮定の確かめ

| 仮定 | 判断 |
|---|---|
| 1（SET は断る） | 今の動きのまま。何も足さなくてよい |
| 2（`sticky-window`） | 足すなら小さい。空のときは値なし、と正典に在る（6 節） |
| 3（ツールチップ） | 妥当。`shell-tooltip` の側の要件と合わせる |
| 4（`surface.x`・`.y`） | 出せる。正典は「サーフェスの X 座標」とだけ書く |
| 5（無いスコープ） | 出せる。`rect` だけは着地済みの決めで `0,0,0,0` を返すので、同じスコープで答えの形が 3 通りになる。文書に並べて書く |
| 7（番号が別名の鍵でもある） | 例外の形は実物どおり（`resolve` は別名を番号より先に見る） |
| 8（再生中） | 出せる。子の面と、最大 1 刻みの遅れを足す |
| 9（`surface.append` だけ） | 画像で在る面に限って起きる。出せる |
| 11（カーソルの順） | 出せる。同じスコープの見出しが複数在るときは、書かれた順に続ける |
| 12（シェルの一覧の範囲） | `shells_for(…, true)` がそのまま使える |
| 13（読み直す時） | 上の 9.13 を参照 |
| 14（汎用プロパティ名の範囲） | `username` は写しの表が要る（2.2 節） |
| 15（`bind.menu`） | 出せる。登録の穴は 5 節の 3 |

`x`・`y` の基準点は、正典の中で書き方が割れている。プロパティの項は「`sakura.defaultx` で設定可能」とし、`sakura.defaultx` の項（2.9.13）は「既定位置。基準点をこの位置に置く」とする。後者のとおりなら、`defaultx` は基準点を動かさない。要件 4.1 はこの読みになっている。14.2 に一言書いておくとよい。

## 8. 調べ残し

設計の前か始めに確かめること。

1. **SSP の測り**（毎回、開発者の許しが要る）: `currentghost.craftmanurl` など書かれていない汎用プロパティ名・無いスコープの `x`／`name`・`shelllist` の並び・`animation.num` に何が入るか・隠しシェルが `count` に入るか。
2. **全部の面の大きさを測る時間**（`surface(ID2).rect` を残す場合）。面の多いシェルで、起動とシェルの切り替えに足される時間。
3. **`shells_for` の時間**（シェルが多いとき）。UI のスレッドで呼んでよいか。
4. **登録と最初の台本のすき間**が、偽の SHIORI を使うテストで実際に当たるか。
5. **着せ替えの読み込みが、面の定義の一覧に足す番号**が在るか（`surfacelist.all` に作者の書いていない番号が混ざらないか）。`composite-shell` の内部の番号も同じ問いになる。

## 9. 設計へ渡す推し

- 案 C（値の元の層ごとに表を分ける）で組む。
- `surface(ID2).rect` は別の spec へ切り出し、代わりに `sticky-window` の読みを入れるかを要件ディスカッションで決める。
- 要件 3.7 は `seriko-missing-surface-default` の決めを待たずに書ける形（「画面に出ている面」）へ直す。
- `status` は `execute_batch` の前に写す。この順を、台本の最初の合図で読むテストで固定する。
- スコープの顔ぶれは、窓の表でなく起動の集まりから先に埋める。

## 10. 設計の段の追記（2026-12-23）

### 10.1 調べ方と使った手引き

- 種類は「今の仕組みの拡張」。`design-discovery-light.md` で、つなぐ所と型の形を実物で確かめた。外のクレートは足さないので、外部の調べはしていない（ukadoc は `*.bind.menu` と `sakura.menu` の項だけを MCP で引いた）。
- 使った手引き: `kiro-spec-design` の規則 4 つ（light・principles・synthesis・review-gate）と `japanese-writing`。
- Windows のビルドとテストは、この環境では行えない。

### 10.2 ギャップ分析から変わった事実

| ギャップ分析の記述 | 実物 | 根拠 |
|---|---|---|
| 2.5 節 1: 面の大きさは、そのたびに合成の計画を組んで求める。全部を先に測る時間が分からない | 外形は読み込みで全部の面の分が出来ている。測り直しは要らない | `EmoWorld::bind_atlas` → `build_extents` → 資源 `SurfaceExtents`。`Composer::plan` の外形も同じ表の値 |
| 2.5 節 2: 大きさは着せ替えで変わりうる | 変わらない。外形は、有効・無効を問わず全部の着せ替えと、全部のコマを数えた静的な値 | `plan_extent.rs` の `walk_extent`・`plan.rs` の `build_plan` |
| 2.2 節・4 節: 定義の在る面の番号は `shell_target.rs`（992 行）で運ぶ | `EmoWorld::build_with` の途中で控えられる。`shell_target.rs` は触らない | 定義の畳み込み → `apply_base_images` の順 |
| 2.4 節: 事実が装着まで `None` なので、起動の前に入れておく | `spawn_seriko` の引数に、解決器・番号の集まり・名指しの候補が全部在る。専用の表をそこで作れる | `areka-seriko/src/actor.rs` |
| 2.4 節: `emit_with` で決める | 普通の台本は `emit` を通る。`emit_with` は strict だけ | `areka-sakura/src/strict_tap.rs` |
| 2.1 節: `char*` は登録では引けない | そのとおり。`PullRegistry::find` に 2 度目の引きを足す | 10.4 節 |

8 節の 2（全部の面を測る時間）は、問いそのものが無くなった。8 節の 5（着せ替えの読み込みが番号を足すか）は「足さない」。面の番号は、定義の畳み込みと画像だけの面からしか出来ない。

新しく見つけた事実は次の 4 つで、どれも `surface(ID2).rect` に効く。

1. 同じ大きさの面へ替えると、窓は置き直されない（`resnap_from_sizes`）。
2. 面の `move` のずれは `\s` で 0 に戻る。先読みは、今の位置からずれを引いて始める。
3. 隠れている間に倍率が変わると、`ScopeScaleCells` の値は窓の大きさと合わない（`resize_hidden`）。次に出すときの倍率を別に写す。
4. 起動の並べ直し（`finalize_chain_once`）と、足したスコープの初めての表示では、`\s` の後に隣との並べ直しが続く。

### 10.3 まとめ直し（synthesis）

- **まとめた物**: 「大きさの変化で窓をどこへ置くか」を 1 つの純粋な関数にし、本物の移動と先読みの両方で使う。「括弧の中で名前を引く」を 1 つの関数にし、カーソルの一覧とシェルの一覧で使う。「スコープが在るか」を 1 つの顔ぶれで決める。
- **今ある物を使った所**: `register_pull`・`BalloonPropsTable` の形・`shell_fallback::decide`・`CanonDefaultBasepos`・`shells_for` の並べ方・`ExecutionStatus::derive`・カーソルの行の読み取り。
- **減らした物**: 面の大きさの測り・測りの作業スレッド・着せ替えのたびの作り直し・スコープを足すたびの登録・`GhostBootOptions` の新しい欄。バルーンのカーソルは新しい表を作らず、今の名前の束に足した。

### 10.4 決めと、選ばなかった案

| 決め | 選んだ形 | 選ばなかった案と理由 |
|---|---|---|
| 大きさ | 外形の表を値で写す | 合成して測る（同じ表が在る）・読まれた面だけ UI に頼む（読み手は待てない） |
| 位置 | `resize_window_by` から `project_resize` を取り出す | 読み手の側に同じ式を書く（片方だけ変わる）・UI に頼む（待つ） |
| `surface.num` | `ShownSurfaces` を専用に持ち、鍵の中で送る | `SkinFacts` に相乗りする（入る時が遅く、普通の合図は鍵を取らない）・受け口を 1 本足す（読み直しの出し直しを取りこぼす） |
| `char<数>.bind.menu` | sylphya の引き方を足す | スコープごとに登録する（取り消せない・登録の場所が増える） |
| 読み手を登録する時 | `Boot` の前。位置の項目だけ席を据える時 | 全部を後で登録する（要件 12.4 を保証できない） |
| `online` | 読むときに数を見る | 写しの値だけを使う（最大 1 秒ほど遅れる） |
| シェルの一覧の写し直し | UI で同期に行う | 作業スレッド（インストールの完了を知らせる台本が古い一覧を読みうる） |

### 10.5 残る危うさ

- `resize_window_by` の書き直しは、窓の位置の全部の道に効く。今ある位置のテストを 1 つも変えずに通すことを、タスクの終わりの条件にする。
- `ShownSurfaces` は seriko の状態を写し取った 2 つ目の状態になる。同じ合図の列を両方へ流すテストで、ずれを見張る。
- `actor.rs`（kanade・988 行）と `switch.rs`（937 行）は余りが少ない。足す行を呼び出しだけにする。

### 10.6 レビューの門の結果

- 要件 108 項目が、対応の表に 1 行ずつ在る（機械で照合した）。
- 1 回目の見直しで直した点: descript を読めないときに前の値を保つための戻り値、`areka-session` から倍率の型が見えない依存の辺、バルーンの読み手の二重の登録、毎フレームの相を通すテスト。
- 規則は「別々に動かせる継ぎ目が複数あれば分ける」と書くが、分けないと開発者が決めている（要件の裁定 1）。代わりに、タスクは表ごとに分けられる形にした。
