# 設計レビュー: extra-character-windows

- 実施日: 2026-12-05
- 対象: `design.md`（下書き・未承認）・`requirements.md`（承認済み）・`research.md`・`brief.md`
- 進め方: `kiro-validate-design` の手順（分析 → 重大な指摘 → 強み → GO／NO-GO）。対話なしで判定まで出す。設計の主張は文書を信じず、作業木のコードを読んで確かめた。同じウェーブの `multi-ghost-closing` はブランチ `claude/kiro-start-multi-ghost-closing-cb5b41` の `design.md`（commit `8b97d53a9`）を読んだ。

## 1. レビュー要約

設計の骨組み（名指しを台本のスレッドから先に送る・作成待ちの状態とスコープごとの預かり・足し外しを `ensure_scope`／`remove_scope` の 1 組にまとめる・kanade の番号つきの資源名）は、今のコードの作りと合っており、順の約束 O1〜O4 と「窓を作った同じ巡に装着する」はコードで裏が取れた。フレームを遅らせて合わせる所は無い。

一方で、設計の中に決めが割れている所が 3 つある。①シェルの切り替えの差分がスコープ 1 の窓にも及ぶ（要件 1.6・5.1 は増減を n≧2 に限っている）、②1 度も表示していない n≧2 の窓と鎖の確定の関係（Open Questions の 4 の下書きはどちらの枝にも欠けがある）、③触るファイルの一覧と同じウェーブとの重なりの表が実際と合っていない。どれも骨組みを変えずに design.md の中で直せる。

**判定: GO（下の 3 点を設計ディスカッションで決め、design.md へ反映してからタスクを作る）。**

## 2. コードで確かめたこと

| 件 | 設計の主張 | 確かめた結果 | 根拠 |
|---|---|---|---|
| (a) 順 O1 | 名指しの受け口を先頭に登録すれば、名指しがどの合図より先に送られる | 成り立つ。合図は 1 件ごとに登録順で全部の受け口へ配られ、受け口は台本ごとに登録順のまま複製される | `crates/dola/src/cue/runtime.rs` の `step`（209〜211 行）・`crates/areka-ghost/src/dispatcher.rs` の `on_start`（290〜298 行）・`crates/areka-session/src/runtime_boot.rs` の `runtime_sinks` |
| (a) 順 O2 | 自分の線を集めた後に名指しの線を取り出せば、捌く時点で作成待ちが分かっている | 成り立つ。表示の指令は seriko のスレッドが作るが、元の合図は台本のスレッドが名指しを送った後に seriko へ渡したものなので、指令が線に在る時点で名指しは必ず送られている。取り出しは今も「先に集めてから当てる」形 | `crates/areka-runtime/src/frame/drain_resnap.rs` の `drain_present_commands`（95〜140 行） |
| (a) 順 O4 | 文字は文字の層が溜め、装着されたら描く。失われも重なりもしない | 成り立つ。装着先の無い actor の文字は状態に溜まり、warn を出すのは描く相（`present_frame`）だけ。装着（`register_actor`）は溜めた状態を消さない。表示の指令は預かりの列・文字は文字の層と持ち主が分かれているので、同じ物を 2 度当てる道は無い | `crates/areka-emo-text/src/actor_present.rs`（113〜127 行）・`actor_attach.rs`（135 行の説明） |
| (a) バルーンの可視 | （設計に記述なし） | 問題なし。可視の判断は初めて見たスコープを「0 文字」から数えるので、作成待ちのあいだに文字が出そろっていても、装着した巡に増加の縁が立ってバルーンが出る | `crates/areka-runtime/src/balloon_visibility_decision.rs`（240〜262 行） |
| (b) 同じ巡の装着 | 窓の entity を `Update` の中で作り、同じ巡に装着できる（実装で確かめる） | 危うさは低い。段の順は `Input` → `Update` → … → `UISetup` で、HWND を作る `create_windows` は `UISetup`。起動の装着も HWND の無い entity に対して走っている。装着は窓の子の entity を作るだけで、門は `GhostWindows` と GPU の資源だけ | `crates/wintf/src/ecs/world/mod.rs`（198 行・584〜608 行）・`crates/areka-emo-present/src/mount.rs` の `attach`（175〜220 行）・`crates/areka-runtime/src/frame/attach.rs`（159〜170 行） |
| (b) 倒れ先 | （設計に記述なし） | 同じ巡に作れない事情が出ても、起動と同じ作業プール経由（次の `Input` 段に着く）へ倒せる。作成待ちの状態がそのあいだの指令を預かるので、順の約束は変わらない。design.md に 1 行足すとよい | `crates/areka-session/src/ghost_session.rs` の `commit_ghost_windows`（285〜313 行） |
| (c) `ShellTarget` | 残しておけば面の表を何度でも組める・背景のスレッドへ渡せる | 成り立つ見込み。`build_world(&self)` は復号なしで何度でも呼べる。欄は解析結果・`Arc` の表・`EmoWorld` で、`EmoWorld` を含む `SwapBuilt` は既に `Send` の表明がある。設計どおり `ShellTarget` にも表明を足せば固定できる | `crates/areka-emo-present/src/shell_target.rs`（162〜197 行・253〜260 行）・`crates/areka-runtime/src/switch_assets_tests.rs`（30〜33 行） |
| (d) 1 スコープを外す | 窓・表示対象・文字の層・席の欄から残らない | 大半は今の作りが自分で片付ける（下）。design.md が名前で挙げていない所が少し残る（その他の気付き 4） | — |
| (d) 窓の表 | 窓を despawn すれば `GhostWindows` から外れる | 成り立つ。印の除去の hook が外す。1 枚だけ外す先例もある | `crates/areka-placement/src/spawn.rs`（124〜163 行） |
| (d) 入力 | — | ポインタの滞在・ホイール・押下の覚えは、消えた窓の分を毎回自分で捨てる | `crates/areka-input/src/char_watch.rs`（129〜146 行） |
| (d) 重なり | 帳簿に番号が残っても壊れない | 成り立つ。重なりの台帳は宣言で、窓の無い要素は「不在」として扱い、変わったときだけ記録する | `crates/areka-runtime/src/frame/zorder_drain.rs`（187〜231 行） |
| (d) 位置の記憶 | 外しても消さない・戻ったら使う | 成り立つ。位置はドラッグの確定と並べ終えた時点で書き済みで、窓を外す時に書く物は無い | `crates/areka-placement/src/persist.rs` の冒頭の説明（9〜15 行） |
| (d) 窓の矩形のプロパティ | — | `currentghost.scope(ID).rect` の表は窓の一式の変化で組み直す系なので、足し外しに追随する | `crates/areka-session/src/ghost_session_scope_rect.rs` |
| (e) kanade | `ResourceId`＋`EventId::NumberedResource`。触る所は `msg.rs` の 2 項目・`actor.rs` の 2 腕ほか | 行の位置は一致（`msg.rs` 251〜259・359〜395、`actor.rs` 515〜521・711〜726）。送り出しの関門は腕ごとの判定なので、腕を足せば型で通せる。照会の側の許可（`actor_resources.rs` の `is_allowed_resource_id`）も同じ形で替えられる。**ただし `ResourceQuery` の欄の型を替えると、設計が挙げていない呼び手が変わる**（重大な指摘 3） | `crates/areka-kanade/src/{msg.rs,actor.rs,actor_resources.rs,request_origin.rs}` |
| (f) 疎な表 | スコープごとの持ち物は番号で引く疎な表 | 成り立つ。今の持ち物も、設計が足す持ち物（`BTreeMap<u32, PendingScope>`・`BTreeSet<u32>`・`NamingDefaults.written`）も表。番号の範囲を回す所は見つからない | `GhostWindows`（`spawn.rs` 307 行）・`PlacementConfig.scopes`（`config.rs` 103 行） |
| (f) 「1 つ前」 | 番号の小さい側で直前に窓のあるスコープ。例外は `keep_restored_groups` の 1 か所 | 成り立つ。`ChainRule` は呼ぶたびに今の窓から組み、`prev` は「下の番号で鎖に入る一番近いスコープ」。配置の式は入力の並びの直前。例外は設計の言う 1 か所だけ（`prev.scope + 1 == cur.scope`） | `crates/areka-placement/src/chain_rule.rs`（119〜140 行・196〜202 行）・`resolver.rs`（268〜330 行） |
| (f) 設定に無いスコープ | （設計は「無ければ既定」とだけ書く） | 名指しで作った窓（descript に無い番号）は、配置の式・鎖の規則・見た目の入れ直しのどれでも、今のコードが既定の構成で受ける。位置の初期化も窓の一式を回すので名指しの窓を含む | `resolver.rs`（258〜270 行）・`chain_rule.rs`（130〜134 行）・`reseed.rs`（282〜285 行）・`reset_pos.rs`（86〜104 行） |
| (g) 要件の網羅 | 全ての受け入れ条件に設計の要素がある | 表は 1.1〜9.4 と 6b.1〜6b.3 を全部持つ。中身が要件と食い違うのは 1.6・5.1（重大な指摘 1）と 3.1・6.3（重大な指摘 2） | design.md「Requirements Traceability」 |
| (g) MCP | `attached()` に「作成待ちが無い」を足せば MCP のファイルを触らない | 成り立つ。`attached()` の呼び手は MCP の 3 つだけ | `crates/areka/src/mcp/{check_script.rs,dump_balloon.rs,dump_surface.rs}` |
| (h) 行数 | 今の値 | 挙げてある 45 ファイルの行数は一致。1,000 行に近いのは `areka-seriko/src/looper.rs`（983）・`actor.rs`（925）・`areka-runtime/src/frame_test_support.rs`（953）・`frame/switch.rs`（824）・`areka-kanade/src/actor.rs`（885） | `wc -l` |
| (h) 重なり | 表の 4 行 | 向こうの design.md が出たので突き合わせた。表は実際と合っていない（重大な指摘 3） | 向こうの design.md「Modified Files」 |

## 3. 重大な指摘（3 件）

### 🔴 指摘 1: シェルの切り替えの差分がスコープ 1 の窓にも及ぶ

- **懸念**: 設計は「荷物に載せるのは、依頼の時点で窓があり、かつ新しい集まり D に入るスコープだけ」「後始末で、今の窓のうち荷物に無かったスコープを外す」と書く。D はスコープ 1 を「ゴーストの `kero.name`、またはシェルの `kero.` で始まる鍵」で決めるので、`kero.name` を持たず、シェルの `kero.` の鍵だけで相方が立っているゴーストは、`kero.` の鍵の無いシェルへ切り替えると相方の窓が外れる。逆向きに戻したときは、表の 1.6 の行が「`ensure_scope` は n≧2 だけ」と書いているので相方は戻らない（外すのは全スコープ・足すのは n≧2 と、向きで決めが違う）。
- **今の振る舞い**: シェルの切り替えは窓を足しも外しもしない（資産のスコープは固定の `[0, 1]`・`crates/areka-runtime/src/lib.rs` 326 行、後始末は今ある窓へ見た目の値を入れ直すだけ・`frame/switch.rs` の `finish_shell`）。
- **影響**: 要件 1.6（scope 0・1 だけのゴーストは窓の数を今と同じにする）と、要件 5.1（増減は「スコープ 2 以降の窓」）に反する。相方が切り替えで消えて戻らない。
- **直し方の案**:
  1. **差分は n≧2 だけに当てる**（推奨）。スコープ 0・1 の窓は今と同じく起動で決まり、切り替えでは増減しない。荷物は「今ある窓のうちスコープ 0・1」と「今ある窓のうち D に入る n≧2」。要件 1.6・5.1 の字面と一致する。
  2. スコープ 1 も差分に入れ、外す・足すの両方を当てる。要件 1.6・5.1 と Non-Goals（スコープ 1 の窓を後から作らない）の改訂が要る。
- **Traceability**: 要件 1.6・5.1・1.4
- **Evidence**: design.md「シェルの切り替えの差分」・「SkinDelta」・Requirements Traceability の 1.6 の行

### 🔴 指摘 2: 1 度も表示していない n≧2 の窓と、鎖の確定（Open Questions の 4 を今決める）

- **懸念**: 鎖の確定の走査（`collect_chain_states`）は、窓のあるスコープが 1 つでも未表示なら丸ごと見送る（`frame/drain_resnap.rs` 681〜746 行）。下書きは「起動で作った窓は今と同じく待つ・名指しで作った未表示の窓は読み飛ばす」だが、どちらの枝にも欠けがある。
  - **起動で作った窓を待つ枝**: `char2` を持つゴーストで 3 人目が起動の台本に出てこなければ、スコープ 0・1 の確定が 3 人目の最初の表示まで起きない。確定が起きないあいだ、①実際の表示の幅での左隣の詰め直しが掛からない、②記憶に位置の無い窓の位置の保存（`persist_unremembered_char_positions`・確定の中でだけ呼ぶ）が走らない、③拡大率が変わった後の詰め直しが武装されない（`chain_realign.rs` 185 行は確定の印が無ければ何もしない）。本 spec の検体（えみり）がこの形に当たりうる。今は 3 人目の窓が無いので、0・1 が出た時点で確定している。
  - **名指しの窓を読み飛ばす枝**: 確定は 1 度きりなので、後から出た名指しの窓には「実際の表示の幅で左隣へ置く」段が 1 度も掛からない。足した窓の大きさは既定の面の採寸で、最初に出す面の幅が違えば、再スナップは下端の中央を保つだけなので、隣との間が幅の差の半分だけ開く（または重なる）。
- **影響**: 要件 3.1・6.3（1 つ前のキャラクターの左隣）が近似でしか満たされない。3 人以上のゴーストで、スコープ 0・1 の並びと位置の保存が今より悪くなる。
- **直し方の案**:
  1. **n≧2 は由来を問わず、未表示のあいだは走査から外す（待たせず、動かさず、次の窓の基準にもしない）。初めて表示して大きさが着地した巡に、そのスコープだけを直前に窓のあるスコープの今の位置から左隣へ 1 度だけ置き、記憶に位置が無ければ書く**（推奨）。動かさない窓の決まりは起動の確定と同じ（記憶から戻した窓・台本が置いた窓・組の窓）。スコープ 0・1 の待ち方は今のまま。この形なら鎖の扱いに `ScopeOrigin` の区別が要らない。
  2. 下書きのまま（起動の窓は待つ・名指しの窓は読み飛ばす）。上の欠けを §8 か説明書に記録する必要がある。
- **Traceability**: 要件 3.1・6.3・1.8・1.6・3.7
- **Evidence**: design.md「ScopeAdds」の Implementation Notes「鎖の走査」・「PlacementScopeAdd」の Risks・Open Questions の 4

### 🔴 指摘 3: 触るファイルの一覧と、同じウェーブとの重なりの表が実際と合っていない

- **懸念 1（`ResourceQuery` の型替えの波及）**: `KanadeMsg::ResourceQuery` の `ids` と返信を `ResourceId` に替えると、この腕を組む・照合する所が全部変わる。設計の一覧は `menu/captions.rs`・`menu/trigger.rs` と 2 つのテストだけだが、実際には次も変わる。重なりの表の「足すだけなので、後から入る側が取り込む」は `EventId` の腕には当たるが、`ResourceQuery` の欄には当たらない（欄の型が替わる）。
  - 本番のコード: `crates/areka/src/update/worker.rs`（196〜199 行・`ids: vec![HOMEURL, USEORIGIN1]`）
  - テスト: `crates/areka/src/menu/{mod_wiring_tests.rs,seat_pair_tests.rs,trigger_flow_tests.rs}`・`crates/areka/src/mcp/get_expression_table_tests.rs`・`crates/areka/src/update/{desk_tests.rs,desk_resolve_tests.rs,worker_tests.rs,worker_panic_tests.rs}`・`crates/areka-session/src/ghost_session_runtime_tests.rs`・`crates/areka-kanade/src/actor_talk_gap_tests.rs`・`crates/areka-kanade/tests/kanade/{resource_query_test.rs,external_status_test.rs}`
- **懸念 2（向こうの design.md と突き合わせた重なり）**: 表は向こうの知らせを元に書いてあり、「areka-session のファイル（名前は未確認）」のままになっている。向こうの design.md によると次のとおり。

  | ファイル | 本 spec | `multi-ghost-closing` | 表との違い |
  |---|---|---|---|
  | `areka-kanade/src/msg.rs` | `ResourceQuery` の欄・`EventId` の腕 | `CloseReason` に 2 値と関数 | 表どおり |
  | `areka-kanade/src/actor.rs` | `EventId` の網羅の 2 腕 | 触らない | 重ならない（表は重なると書く） |
  | `areka-kanade/src/lib.rs` | `ResourceId` の公開 | `on_close_all` ほかの公開 | 表に無い |
  | `areka-session/src/ghost_session.rs` | `StartupDescriptValues.scopes`・窓の受け手を付ける関数・`wire_runtime` の呼び出し | 系の登録と Resource の据え付け | 表は 4 ファイルと書くが、重なるのはこの 1 つ（`runtime_boot.rs`・`hooks.rs`・`shell_balloon_switch.rs` は向こうが触らない） |
  | `areka/src/menu/captions.rs`・`captions_tests.rs` | `visible_resource_for` ほか | `FRAME_CAPTIONS` の末尾に 1 行・表の長さ | 表どおり（向こうも Open Questions の 1 に挙げている） |
  | `doc/COMPAT_ARCHITECTURE.md` §8 | 【上書き】の行 | シャットダウンと終了コードの行 | 表に無い |
  | `doc/ukadoc-coverage/ledger/shiori.toml` | `char*.popupmenu.visible` の行 | `OnCloseAll` の行 | 表に無い |

  向こうは `areka/src/main.rs`・`menu/mod.rs`・`update/mod.rs` を触る。本 spec が「触らない」とした `main.rs`・`menu/mod.rs` はそのままでよい（`menu/mod.rs` の `ResourceQuery` は説明の文だけ）。`update/worker.rs` は向こうの一覧に無い。
- **影響**: タスクの境界と、同じウェーブの順の取り決めが実際と違う表を元に決まる。型替えの波及は、後から入る側のコンパイルを落とす。
- **直し方**: `ResourceId`＋`EventId::NumberedResource` の形は変えない（番号つきの名前を型で運ぶ形が筋で、設計の比べのとおり `&'static str` のまま運ぶ形は成り立たない）。一覧へ上のファイルを足し、重なりの表を向こうの design.md で書き直し、`ResourceQuery` の型替えは「先に入る側・後から入る側」のどちらで取り込むかを設計ディスカッションで決める（Open Questions の 3 の中身をこの表で置き換える）。
- **Traceability**: 要件 4.4・8.2（kanade の口）・Boundary Commitments
- **Evidence**: design.md「Modified Files」の areka-kanade・areka（本体）・「同じウェーブの `multi-ghost-closing` との重なり」・Open Questions の 3

## 4. その他の気付き

1. **失敗したスコープの状態が 2 通りに割れている**: 名指しの組み立ての失敗は `failed`（指令は debug で読み捨て・次の名指しでやり直し）だが、起動の n≧2 の資産づくりの失敗は「窓あり・表示対象なし」（Error Handling の表）。後者は、その後の名指しで `ensure_scope` が「窓がある」として何もせず、面の指令が表示の層の ERROR「未装着ターゲット」をアニメのコマごとに出す（brief の実機の症状と同じ形）。採寸の失敗と同じく「そのスコープを集まりから外して窓を作らない」にそろえれば、後の名指しが `ensure_scope` の道でやり直せる（Open Questions の 9 と合わせて決める）。
2. **切り替えの依頼を送ってから後始末までのあいだの名指し**: seriko へ差し替えを頼んだ巡から返信がそろう巡までに始まった台本が、窓のあるスコープを名指すと、`ensure_scope` は何もせず、後始末がその窓を外す。名指しの知らせは台本 1 回につき 1 件なので、その台本の残りの面の指令は「作成待ちでも窓でもない」に当たって ERROR になり、文字は未解決のまま残る。後始末で外したスコープに、頼んだ後の名指しが届いていたら `ensure_scope` し直す、を決めて `frame/scope_add_tests.rs` に入れる。
3. **切り替えのときの作成待ち（Open Questions の 5）**: seriko は残さないスコープの状態を忘れるが、UI は古いシェルの時に預かった指令を保って新しい資産へ当てる。seriko の状態と画面が食い違い、次の名指しが既定の面で上書きする。切れ目の後なので、預かった指令は終わった台本のもの。要件 6.8 の字面どおり「作成待ちを取り消し、預かりを捨て（件数を記録）、文字の層に忘れさせる」とし、D に入るスコープは後始末の ⑶ が足す、の方が食い違いが無い。
4. **`remove_scope` の掃除の一覧**: 実行系の欄と配置の 2 つの帳簿は挙がっている。挙がっていないのは、入力の側でスコープや窓で引く小さな表（`crates/areka-input/src/balloon.rs` の `BalloonWiring.hover`・`lib.rs` の `throttle`・`cursor_answer.rs` の `CharCursors.windows`）と、位置の預かりの列（`move_held`）に残る、外したスコープ宛ての指令。research.md の 8.4 は「実装で確かめる」としている。「残らない」の檻の対象として design.md に名前で挙げる。
5. **預かりの出し直しと、取り出しの後の書き手**: 取り出しは `ShowSurface` を当てた表示対象を控えて `balloon_face::after_drain` へ渡す。名指しの相が預かりから当てた `ShowSurface` も同じ控えに入れないと、足したスコープのバルーンの面の定義がその巡に入らない。`route` の説明に 1 行足す。
6. **起動で作った窓の最初の名指し**: 既定の面の `Show` と、続く `\s[ID]` の `Show` が別の巡に割れて届くと、既定の面が 1 コマ出る（名指しで作る窓は預かりの畳みで起きない）。同じ時刻に面の指令が続くかは `compile` が知っているので、`\p` のキャリアの引数で「既定の面を出さない」を運べば、割れても出ない。
7. **名指しの線を取り出す所の書き方**: 文字を進める相（相 1）は名指しの線より前に走るが、warn を出すのは描く相だけなので O4 は成り立つ。design.md の「文字の相の頭」は `run_text_phase`（描く相）を指す、と書いておく。
8. **`ScopeGate` の判定**: `scope_of` が `None` を返すのは上限越えのほかに「数でない actor」もある。今は数の actor しか無いが、説明は「`scope_of` が `None` の合図」と書く（「上限を越える合図」だけではない）。
9. **1,000 行**: `areka-seriko/src/actor.rs`（925）は `SerikoMsg::ScopeAdded`・`SerikoReplace` の欄・`send_scope_added`・腕の呼び出しが入る。`looper.rs`（983）は欄 1 つと説明の行。どちらも余りが少ないので、タスクに行数の確かめを入れる。
10. **`sync_named_scopes` の取り出しと背景の読み**: 位置の記憶は背景のスレッドがファイルから読む（今の切り替えと同じ形）。窓を外した直後の名指しで、直前のドラッグの位置がまだ書かれていない場合の扱いは今の切り替えと同じで、本 spec で悪くはならない。

## 5. 強み

1. **順が因果で決まり、遅らせて合わせる所が無い**: 名指しを台本のスレッドから直に送り、受け口の先頭に置き、取り出しは「自分の線の後に名指しの線」。表示の指令・位置の指令・文字のどれについても「名指しは必ず先に送られている」がコードの配送の作り（登録順の配送・先に集めてから当てる取り出し）から導ける。作成待ちという状態があるので、窓づくりが次の段へずれても順は変わらない。seriko の出力に名指しを載せない判断（文字が別の線で先に着きうる）も正しい。
2. **今の作りにそのまま乗る**: 鎖の規則・配置の式・見た目の入れ直しは「設定に無い走っているスコープ」を既定の構成で受け、窓の表は印の除去で自分から外れ、入力の覚えは消えた窓を自分で捨て、重なりの台帳は窓の不在を扱う。設計はこれらを作り直さず、入口の 2 か所・検査の 2 か所・番号の続きを前提にした 1 か所だけを改める。番号つきの資源名を型（`ResourceId`・`EventId::NumberedResource`）で閉じ、文字列を漏らす形や番号を限った表を採らなかった点も、開発者の方針（疎な表・小細工をしない）に合う。

## 6. 最終判定

**GO**

- **理由**: 骨組みに今のコードとの食い違いは無く、要件は全部たどれ、危ういとされた 2 点（同じ巡の装着・`ShellTarget` の再利用）はコードで裏が取れた。3 つの指摘はどれも骨組みを変えずに決められる。
- **次の一歩**:
  1. 設計ディスカッションで指摘 1〜3 を決め、design.md（「シェルの切り替えの差分」・「SkinDelta」・「ScopeAdds」の鎖の走査・「Modified Files」・重なりの表・Open Questions の 3〜5・9）へ反映する。
  2. その他の気付き 1〜3 は、指摘 1・2 と同じ所（足し外しの状態）に触るので、同じ議題の中で決める。
  3. 反映の後に `/kiro-spec-tasks extra-character-windows` でタスクを作る。規模は research.md の見立てどおり 20 タスクを越えうる（切り出しの後なので分けない）。
