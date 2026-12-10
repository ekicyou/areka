# Research & Design Decisions — defaultx-canon

## ギャップ分析（2026-12-09・`claude/kiro-start-defaultx-canon-4abcfa` の `5318289ce`＝`main` `b0c2b6df6` の上）

### 要約

- **読みの持ち主は 1 か所に集まっている**: 値の読みは `config.rs` の `resolve_scope`（`cascade2`＋`parse_i32`）、位置の解きは `resolver.rs` の `resolve_placement_from`（P1〜P4）、隙間は `resolver.rs` の `chain_gap` の 1 関数で、鎖の 4 つの道（`chain_rule.rs`・`chain_finalize.rs`・`persist_save.rs`・`chain_realign.rs`）と追随の `follow/work_area_clamp.rs` はどれも `chain_gap`／`ChainTerms::gap` を通して隙間を読む。初回の起動・位置の初期化（`reset_pos.rs`）・会話の途中で出るスコープ（`scope_add.rs`）は同じ resolver を呼ぶ＝要件 9.1 は resolver を直せばほぼ揃う。
- **足りないもの**: ⑴ 値の形（`-0` と `0` の区別・`--N`・右端／下端からの距離）を運ぶ型（今は `Option<i32>`）⑵ どちらの表記（基準点の `defaultx`／窓の端の `defaultleft`）が勝ったかを運ぶ欄（今は同じ枠へ潰れる）⑶ プライマリモニタ以外のモニタを resolver に渡す入口（今は主モニタの作業領域 1 枚）⑷ SHIORI リソースを配置へ運ぶ道（今は無い）⑸ Free でスコープ 1 以上の Y を「前のキャラクターと同じ高さ」にする連なり（今は作業領域の下端）。
- **鎖の決まり ⑵ の決め直しは、今ある Free の x ありの扱い（`boot_default_decision` の `Keep(FreePosition)`・resolver の P3 が位置で置いて連なりを進める）を一般化する形で、ほぼ消す方向の直しになる**: 隙間がいつも 0 なら `chain_gap`・`JoinLeftOffset`・`judge_chain_adjacency` の `offset`・`adjacency_decision` の `gap`・`ChainTerms::default_x` は要らなくなる。
- **一番重いのは SHIORI リソース**: 配置の準備（`crates/areka/src/main.rs:224` → `crates/areka-session/src/ghost_session.rs:188`）は kanade の `Boot`（`crates/areka-ghost/src/runtime.rs:825`）より前に走るので、resolve の時点で SHIORI の答えは無い。メニューの照会の道は `Phase::Steady` でしか答えない。最初に見せる前に効かせるなら、起動の先読み（`BootPrefetch`・今は `username` の 1 件だけ）に乗せるのが唯一の既存の道で、しかも `main.rs`（⑥ `reactor-foundation`）と `ghost_session.rs`（② `currentghost-property-tree`）は同じウェーブの兄弟の持ち物＝触れない。
- **見立て**: 規模 L（18〜24 タスク・SHIORI リソースを入れると 20 を越えうる）・危うさ 中〜高（SHIORI リソースの時点と兄弟の境界・emo2 の見え方の変化）。

---

### 1. 今の形（Current State）

#### 1.1 値の読み（`crates/areka-placement/src/config.rs`・694 行）

- `ScopeConfig.default_x: Option<i32>`・`default_y: Option<i32>`（60〜62 行）。`resolve_scope`（210〜218 行）が `cascade2(ghost_kv, shell_kv, scope, &["defaultx", "defaultleft"])` で**文字列を 1 つ選んでから** `parse_i32` で数にする。
- `cascade2`（181〜188 行）は「シェルの層の `scoped_value` → ゴーストの層の `scoped_value`」、`scoped_value`（163〜178 行）は「接頭辞が外（`sakura.`＞`char0.`）× 表記が内（`defaultx`＞`defaultleft`）」。
  - ⇒ 層が表記より先（シェルの `defaultleft` がゴーストの `defaultx` に勝つ）＝仮定 G は**今のコードのまま**。
  - ⇒ 同じ層では `sakura.defaultleft` が `char0.defaultx` に勝つ（接頭辞が外）＝要件 2.4 の「両方あれば `sakura.`／`kero.` を採る」と合う。
- `parse_i32`（276〜290 行）は `str::parse::<i32>`: `-0` は `0` と同じ値になり区別できない。`--100` は失敗して `warn!`＋`None`。
  - **読めない値は下の層へ落ちない**: 文字列を選んだ後に数にするので、シェルの層の読めない値は「その軸は指定なし」になり、ゴーストの層の値は使われない（同じ層の `defaultleft` へも落ちない）。仮定 H（下の層へ落とす）はコードの直しが要る。
- 表記の区別は `cascade2` を抜けた時点で失われる（`defaultx` か `defaultleft` かは `ScopeConfig` に残らない）。
- `build_placement_config(ghost_kv, shell_kv)` は 2 層の入口。本番の呼び手は 8 か所（`chain_rule.rs:125`・`lib.rs:420`・`reseed.rs:246`・`reset_pos.rs:64`・`scope_add.rs:139`・`test_support.rs:272`・`crates/areka-runtime/src/frame/switch.rs:721`・`crates/areka/examples/emo-present/balloon.rs:60`）、テストは 10 ファイル。窓の一式の材料 `DefaultPlacementBasis`（`reset_pos.rs:40`）は `DescriptSource`（`source.rs:93`・ghost_kv と shell_kv）を持ち、鎖の規則・並べ直し・スコープの追加は毎回これから設定を組み直す。

#### 1.2 位置の解き（`crates/areka-placement/src/resolver.rs`・593 行）

- `resolve_placement_from(cfg, work_area: RectPx, scopes, measure_dpi, seed)`（323 行〜）: **作業領域は 1 枚**（呼び手はどれも主モニタの作業領域＝`lib.rs:299`・`reset_pos.rs:75`・`scope_add.rs:155`・`reseed.rs:331`）。ほかのモニタの矩形も、主モニタかどうかも resolver には来ない。
- P2（357〜361 行）: `base_x = prev_x − w`（無ければ `work_area.right − w`）、`bottom_x = base_x − chain_gap(anchor, default_x)`。
- P3（369〜375 行）: Free は `work_area.left + dx`・`work_area.top + dy`（作業領域の左上が原点）。未指定の成分は P2／P1 の値。
- P1'（378〜379 行）: 左右の辺は `default_x`／`default_y` をどちらも使わず、Y は辺ごとに下から積む（`side_y`）。
- P4（383〜384 行）: キャラ窓は全揃え方で作業領域へクランプ。`seed.advance` はクランプ後の位置で連なりを進める（Free の x ありも鎖に入り、次のスコープの基準になる）。
- **基準点は resolve の時点で計算できる**: 入力 `ScopeInput.char_size`（採寸の k₀ 倍後の物理寸）が窓の幅と高さそのもの（`measure.rs` の `char_size` が spawn の窓寸）。基準点の既定（幅÷2・下端）は `char_x + w/2`・`char_y + h`。宣言された `point.basepos` は範囲の外（`surfaces-basepos`）。
  - 注意: 鎖の確定（`drain_resnap.rs`）は実表示寸で連なりを解き直す（`frame_chain_finalize_align_tests.rs` の `boot_finalize_corrects_a_real_width_change_with_the_gap`）。採寸の幅と実表示の幅が違うとき、基準点で置いた窓の左上を保つか基準点を保つかは今の形に答えが無い（`Keep(FreePosition)` は左上を保つ）。
- `chain_gap`（567〜572 行）: 下端・上端は `default_x.unwrap_or(0)`、左右と Free は 0。
- 原点の事実: Windows の画面の座標では**主モニタの左上がいつも (0,0)**。ukadoc の「プライマリモニタの左上を原点とするスクリーン座標」は画面の座標そのもので、換算は要らない。今の Free の原点（作業領域の左上）と違うのは、主モニタのタスクバーが左か上にあるときだけ。

#### 1.3 鎖の決まりと 4 つの道

| 道 | 隙間 ⑵ を読む所 | 新しい読み（仮定 C）で起きること |
|---|---|---|
| 既定の並び | `resolver.rs:361` `chain_gap` | X の既定位置のあるスコープは位置で置く。`chain_gap` は 0 だけになる |
| 起動の確定 | `chain_rule.rs` `boot_chain_decision`（`join_left(terms.gap())`）・`chain_finalize.rs:153` `boot_default_decision`（下端・上端の `defaultx` は `JoinLeftOffset`、Free の x ありは `Keep(FreePosition)`） | 下端・上端でも X の既定位置があれば `Keep(FreePosition)` と同じ決め。`JoinLeftOffset` は作られなくなる |
| 印の保存 | `persist_save.rs:285` `judge_chain_adjacency(prev, cur, chain.gap(n))` | `offset` はいつも 0 ＝ `judge_adjacency` と同じ |
| 詰め直し | `chain_realign.rs:351` `rule.gap(scope)`→`judge_chain_adjacency`／`adjacency_decision` | 同上 |
| 追随の寄せ | `follow/work_area_clamp.rs` `opposite`（302 行の説明・`JoinLeftOffset` を回さない） | 説明だけが残る |
| 記憶の戻し | `persist.rs:367` `ChainRule::from_terms`（`default_x: None`・隙間を読まない） | 変わらない |
| 本体 | `crates/areka-runtime/src/frame/drain_resnap.rs:648`・`drain_resnap_first_show.rs:132` は `boot_chain` を呼ぶだけ | 直しは要らない見込み（890 行＝足すなら兄弟のファイル） |

- 名前の重なりに注意: `ScopeChainState.default_x`（`chain_finalize.rs:100`）は「resolver が置いた既定の左上 X」で、descript の `defaultx` ではない（`drain_resnap.rs:656`・`:797` もこちら）。
- 隣り合いの印の語は `AdjacencyMark` の `left`／`right`／`none`（`chain_finalize.rs` 287〜310 行）。覚えた `left` は `remembered_decision` が `JoinLeft`、`boot_chain_decision` が `join_left(terms.gap())` で隙間を足す＝隙間が 0 になれば、コードの直しなしに「隙間 0 で付け直す」（未決 4 の推奨案）になる。

#### 1.4 SHIORI リソースの道

- 語の一覧: `crates/areka-sylphya/src/vocab/shiori_resource.rs` 48〜59 行に 12 語（`sakura.`／`kero.`／`char*.` × 4）。台帳であって値の出所ではない（「実導出は `username` 1 件のみ・他は縮退」）。
- 許可表: `crates/areka-kanade/src/schedule/resources.rs` の `ALLOWED_RESOURCE_IDS`（16 名）に既定位置の語は**無い**。`char{n}.` の番号つきの名前は `ResourceId::Numbered`（`schedule/resource_id.rs`・今は `popupmenu_visible` だけが作る）。
- 照会の道 2 本:
  1. **任意の時点の照会**（`KanadeMsg::ResourceQuery`・`actor_resources.rs`）: メニューの見出し（`crates/areka/src/menu/captions.rs`・送るだけで毎 tick 覗く）と更新（`crates/areka/src/update/worker.rs:197`）が使う。**`Phase::Steady` でしか SHIORI へ往復せず**、起動中は全件 `NoContent`。
  2. **起動の先読み**（`schedule/boot.rs` の `Phase::BootPrefetch`・OnInitialize の後・OnBoot／OnFirstBoot の前）: `username` の GET 1 件だけ。答えは `ResourceSink`（`crates/areka-ghost/src/sylphya_wiring.rs:165` `make_username_resource_sink`）が sylphya へ `publish_shiori`＋`barrier` してから起動を進める。テストの支え（`boot_test_support.rs:93`）が「GET を 1 件だけ発行する」を固めている。読み直しの起動（`BootOrigin::Reloaded`）も同じ段を通る。
- 時点: 配置の準備（`main.rs:224`・`ghost_session.rs:188` の `prepare_ghost_windows_for_shell`）→ 窓を作る → kanade の `Boot`（`runtime.rs:825`）→ 先読み → OnBoot の台本で最初の `ShowSurface`。**resolve の時点では SHIORI の答えは無いが、最初に見せる前に先読みの答えは来る**。
- 配置の crate はもう `areka-sylphya`・`areka-ghost` に依存している（`Cargo.toml`）＝新しい依存の足しは要らない。ただ配置の側から sylphya の SHIORI の層を読む口は今は無い（使っているのは記憶の `PersistKey` だけ）。

#### 1.5 同梱のゴーストの今の値（`vendors/sample_ghost/`・emo2.nar は PR#581 の 12-09 版）

| ゴースト | 値 | 今の読みでの位置 | 新しい読み（仮定 A・B）での位置 |
|---|---|---|---|
| emo2 | `seriko.alignmenttodesktop,bottom`・`sakura.defaultx,0`・`kero.defaultx,0` | 本体＝主作業領域の右端・相方＝その左隣（隙間 0） | 本体も相方も基準点を X=0 → `x = −w/2` → 左端へクランプ＝**2 つとも主作業領域の左端に重なる** |
| 窓際のぱすたさん（`doc/pasta-real-run.md:226`） | `free`・`sakura.defaultx,0` | `work_area.left + 0`＝左端 | `x = −w/2` → 左端へクランプ＝**同じ位置**（主モニタのタスクバーが左のときだけ違う） |
| claudia・konnoyayame・emily4（検体） | `free`／`bottom` だけ・既定位置のキーなし | — | 変わらない |

- emo2 の起動の台本に `\![move]` は無い（メニューの 1 か所だけ）＝起動の位置は既定位置だけで決まる。

#### 1.6 文書・台帳

- `doc/COMPAT_ARCHITECTURE.md` 174 行（連鎖の規則・「`defaultx` は左方向オフセットで意味論不変」・SSP の実機確定 2026-08-11）・434・435 行。
- **ukadoc の網羅台帳**（`doc/ukadoc-coverage/ledger/assets.toml` の 24 件＝ゴースト／シェル × `sakura`／`kero`／`char*` × 4 語・「黙って壊れる」の登記、`doc/ukadoc-coverage/briefing-assets.md` 238・639・838 行、SHIORI リソースの 12 語は `briefing-shiori.md` 905〜907 行・`linkage.md`）が今の食い違いを登記している。要件 12 はここに触れていない。

#### 1.7 行数（1,000 行の番人）

`config.rs` 694・`resolver.rs` 593・`chain_rule.rs` 362・`chain_finalize.rs` 684・`persist_save.rs` 480・`chain_realign.rs` 545・`persist.rs` 679・`follow/work_area_clamp.rs` 528・`crates/areka-runtime/src/frame/drain_resnap.rs` 890（足すなら兄弟）。テストは `chain_rule_tests.rs` 402・`crates/areka-runtime/src/frame_chain_rule_tests.rs` 557・`chain_finalize_adjacency_tests.rs` 258・`resolver_resolve_tests.rs` 578。値の型を変えると `default_x`／`default_y` を書く 25 ファイル（本番 9・テスト 16）に手が届く。

#### 1.8 今の読みを固めているテスト（引き直すか外す）

- `chain_rule_tests.rs` の `the_gap_is_the_descript_defaultx_of_bottom_and_top`。
- `chain_finalize_adjacency_tests.rs` の `chain_adjacency_accepts_the_defaultx_gap_on_the_left_only`・`a_negative_defaultx_gap_past_the_centre_is_still_left`（513）・`a_small_defaultx_gap_is_kept_not_rounded_to_zero`（514）。
- `crates/areka-runtime/src/frame_chain_rule_tests.rs` の `the_defaultx_gap_is_saved_as_left_and_survives_100_to_200`・`a_remembered_defaultx_gap_pair_rejoins_after_200_to_100`・`every_world_path_keeps_the_defaultx_gap`（494 ⑵⑶）。
- `crates/areka-runtime/src/frame_chain_finalize_align_tests.rs` の `boot_finalize_keeps_the_defaultx_gap`（485）・`boot_finalize_corrects_a_real_width_change_with_the_gap`・`boot_finalize_leaves_a_free_scope_with_x_in_place`（T4・残して一般化の手本にする）。
- `chain_finalize_resolve_tests.rs`（`JoinLeftOffset` の解き）・`persist_finalize_save_tests.rs`・`persist_adjacency_tests.rs`・`resolver_resolve_tests.rs`（20 か所）・`resolver_resolve_free_tests.rs`（P3 の原点）・`config.rs` の中の両表記のテスト（441 行〜）。
- 18.10 の表の T 番号はテストの名前には付いていない（テストに現れるのは T24〜T26 だけ）＝「T9〜T15・T41 の形の行」は振る舞いで探して対応させる。

---

### 2. 要件と既存の資産の対応（Requirement-to-Asset Map）

| 要件 | 既存の資産 | 状態 |
|---|---|---|
| 1.1〜1.4 値の書式 | `config.rs::parse_i32` | **Missing**: `-0`／`--N`／右端・下端からの距離を運ぶ型 |
| 1.5 読めない値 | `parse_i32` の `warn!` | **Constraint**: 今は「その軸は指定なし」（下の層へ落ちない）。仮定 H ならカスケードを「層ごとに読んでから選ぶ」形へ |
| 1.6 DPI で換算しない | resolver は DPI を読まない | 既にある |
| 2.1 SHIORI＞シェル＞ゴースト | `cascade2`（2 層） | **Missing**: SHIORI の層 |
| 2.2〜2.5 表記と接頭辞 | `scoped_value` | 既にある（ただし表記が勝った印を残さない＝**Missing**） |
| 3.1〜3.4 基準点・窓の端・右端から | P2／P3 | **Missing**: 基準点（`w/2`）と `defaultleft` の右端からの距離の式 |
| 3.5・4.1 辺に沿う設定で無効 | P1'（左右の辺は X を辺で決める・下端／上端は Y を辺で決める） | 既にある（Bottom／Top の X は今 `chain_gap` で効いている＝直す） |
| 3.6・4.4 スコープ 0 の既定 | P2 の `work_area.right − w`・P1 | 既にある |
| 3.7 左隣・隙間 0 | P2 | 既にある（隙間を外すだけ） |
| 3.8 原点 | P3（作業領域の左上） | **Constraint**: 画面の座標そのものへ（換算は不要） |
| 4.2〜4.3 Y の値 | P3 の Y | **Missing**: 基準点（下端）と下端からの距離 |
| 4.5 前のキャラクターと同じ高さ | 無い（Free の Y 未指定は作業領域の下端） | **Missing**: `ChainSeed` に前の Y を足す |
| 4.6 左右の辺で `defaulty` | P1' は `default_y` を使わない | **Missing**（仮定 F なら今の振る舞いを変える） |
| 5.1 作業領域へ収める | P4 | 既にある（主作業領域だけ） |
| 5.2〜5.3 基準点のモニタ | `follow/work_area.rs::work_area_for_window`（窓の中心・最近傍へ落ちる）・`MonitorSnapshot`（作業領域だけ・主の印なし）・`lib.rs::primary_monitor` | **Missing**: resolver への全モニタの入口。**Constraint**: 既存の帰属の決まりは「最近傍」で、要件の「無ければ主モニタ」と違う |
| 5.4 収めた位置を次の基準に | `seed.advance` | 既にある |
| 6.1〜6.5 隙間 0 | `chain_gap`・`JoinLeftOffset`・`judge_chain_adjacency(offset)` | 消す直し（`Keep(FreePosition)` の一般化） |
| 6.7 ほかの決まりを変えない | `ChainView`・`edge_partner` | 既にある |
| 7.1 記憶が勝つ | `persist::restore_and_judge`・`merge_scope` | 既にある |
| 7.2〜7.4 印 | `AdjacencyMark`・`remembered_decision` | 既にある（隙間 0 で自動的に付け直す） |
| 7.5 読めない記憶 | 記憶の戻しの `warn!` | 既にある見込み（設計で確かめる） |
| 8.1〜8.3 SHIORI リソース | 先読み（`username` だけ）・任意の照会（`Steady` だけ） | **Missing**: 語の許可・先読みの複数件化・配置への運び。**Unknown**: 最初に見せる前に置き直す所 |
| 8.4 初期化で解き直す | `reset_pos.rs`（`DefaultPlacementBasis` の descript だけ） | **Missing**: その時点の SHIORI の値（`Steady` なので任意の照会の道が使える・非同期） |
| 9.1 場面をそろえる | 3 つの場面が同じ resolver | 既にある（材料に SHIORI の値を入れれば揃う） |
| 9.2 シェルの切り替え | `reseed.rs`（材料の入れ替えだけ） | 既にある |
| 10・11 確かめと SSP | `vendors/sample_ghost/emo2.nar`・SSP の MCP | 手順だけ |
| 12 文書 | `chain_rule.rs` の頭・`COMPAT_ARCHITECTURE.md` 174・434・435 | 書き直し。**Unknown**: ukadoc の網羅台帳（1.6）を書き換えるか |
| 13 テスト | 1.8 の一覧 | 引き直し |

---

### 3. 実装の道（Options）

#### 案 A: 今の部品を広げる（読み取りの型だけ新しく）

- `ScopeConfig.default_x`／`default_y` を、表記（基準点／窓の端）と値（画面の座標／遠い端からの距離）を持つ小さな型へ替える。`parse_i32` の隣に既定位置の値の読み（`-0`・`--N`）を置く。
- resolver の P2／P3 を「X の既定位置があれば位置で置く・無ければ鎖」に書き直し、`chain_gap`・`JoinLeftOffset`・`offset` の引数を消す。`boot_default_decision` は下端・上端でも X の既定位置があれば `Keep(FreePosition)`。
- SHIORI の層は `build_placement_config` に 3 つ目の KV（SHIORI の答えを `sakura.defaultx` などの鍵で入れた写像）を足して、層の 1 つとして扱う。
- ✅ 消す直しが多く、全体として差分が小さい。今の決まり（`Keep(FreePosition)`・クランプ後に連ねる）をそのまま使う。
- ❌ `ScopeConfig` の型の変更が 25 ファイルに及ぶ（多くはテストの組み立て）。`build_placement_config` の 3 層化は 8 か所の呼び手に届く（`lib.rs`・`reseed.rs`・`reset_pos.rs`・`scope_add.rs`・`switch.rs`・example ＝roadmap の ③ の列の外。兄弟の持ち物ではない）。

#### 案 B: 既定位置の読みと解きを新しいモジュールへ

- `crates/areka-placement/src/default_pos.rs`（仮）に「値の書式の読み（純粋）」と「画面の座標への解き（主モニタの作業領域・全モニタの矩形・窓寸を受けて左上を返す・純粋）」を置き、`config.rs`／`resolver.rs` はそれを呼ぶだけにする。SHIORI の答えを層にする写像も同じモジュールへ。
- ✅ brief の「読み取りは純粋な関数で切れる」に合う。決定論のテスト（要件 13.1 の値の書式・負・`-0`・`--`・原点・収める先）を 1 か所の兄弟のテストに集められる。`config.rs`・`resolver.rs` の行数が増えない。
- ❌ ファイルが 1〜2 本増える。resolver の P2／P3 との境目（どちらが連なりを進めるか）を設計で決める必要がある。

#### 案 C: 組み合わせ・2 段

- 1 段目＝案 B の読みと解き＋鎖の ⑵ の決め直し（descript だけ・要件 1〜7・9・10〜13）。2 段目＝SHIORI リソース（要件 8・kanade の先読み・ghost の sink・配置への運び・初期化での照会）。
- SHIORI の段は crate をまたぎ（`areka-kanade`・`areka-ghost`・`areka-placement`・`areka-runtime`）、兄弟の境界（`ghost_session.rs`・`main.rs` に触れない）と起動の順の檻（`boot_test_support` の「GET 1 件」）に当たるので、切れ目として自然。
- brief の分割案（読み取りと既定の並び／鎖の道）とは切れ目が違う: 鎖の道の直しは消す直しで小さく、読みと切り離すと間の状態（新しい読みで鎖だけ古い）が作れないので、切るなら SHIORI リソースのほうが筋がよい。
- ✅ 1 段目だけで ukadoc の読みと emo2 の見え方の判断が着地する。❌ 1 本の spec の中で段を分けるか、2 本に切るかを決める必要がある（2 本目は roadmap に起票が要る）。

#### SHIORI リソースの運び方（未決 5 の材料）

| 案 | 中身 | 見え方 | 触る所 |
|---|---|---|---|
| S1 先読みに乗せる | `BootPrefetch` で `username` の後に既定位置の語（固定 8 語＋窓のあるスコープ 2 以上の `char{n}.` 4 語ずつ）を GET し、sink が sylphya の SHIORI の層へ載せる。配置は最初の表示の前（初回 `ShowSurface` を待つ間）に材料へ足して解き直す | OnBoot の前に答えが揃う＝新しい待ちは GET の往復の分だけ・跳ばない | `schedule/boot.rs`・`resources.rs`（許可表）・`resource_id.rs`（番号つき）・`areka-ghost` の sink・配置の側の読み口と置き直し（`drain_resnap_first_show.rs` か新しい兄弟）。兄弟の境界に当たらない見込み（`ghost_session.rs`・`main.rs` は触らない） |
| S2 見せた後に 1 回置き直す | `Steady` になってから任意の照会で引き、答えが descript と違えば 1 回だけ置き直す | 窓が跳ぶ | メニューと同じ道（`areka` crate か `areka-runtime`）。kanade は許可表だけ |
| S3 次の場面から | 初回の起動は descript だけ。初期化・会話の途中で出るスコープから SHIORI の値を使う | 初回は ukadoc の優先と違う | S2 と同じ |

- S1 の注意: 先読みの段は「GET 1 件」を檻で固め、`Reloaded` の起動も通る。窓のあるスコープの数は kanade から見えない（`char{n}.` を何番まで聞くか）。sylphya の SHIORI の層（`publish_shiori`）は今 `username` だけの縮退した族で、配置の側から読む口が無い。
- どの案でも 8.4（初期化）は `Steady` の任意の照会で引ける（メニューの見出しと同じ非同期の形）。

---

### 4. 規模と危うさ

- **規模: L（18〜24 タスク）**。読みの型と解き（案 B）で 5〜7、鎖の ⑵ の消す直しと 4 つの道で 3〜4、テストの引き直しで 3〜5、SHIORI リソース（S1）で 5〜7、文書・emo2 の実走・SSP の測りで 2〜3。SHIORI リソースを外せば 14〜17。
- **危うさ: 中〜高**。読みと鎖は既存の決まりの一般化で危うさは低い。高いのは ⑴ SHIORI の答えを最初の表示の前に効かせる所（起動の順・兄弟の境界・檻の「GET 1 件」）⑵ emo2 の見え方が大きく変わる（左端に 2 体が重なる）ことの承認 ⑶ 採寸の幅と実表示の幅が違うときの基準点の保ち方。

---

### 5. 設計の段へ渡す調べもの（Research Needed）

1. 最初の `ShowSurface` の前に、窓の位置を置き直せる所（どの相で・`drain_resnap_first_show.rs` か新しい兄弟か・置き直しで鎖の確定が二重に走らないか）。
2. sylphya の SHIORI の層（`publish_shiori`）を配置の側から読む口の有無と形（無ければ sink から配置へ直に運ぶ形）。
3. 先読みで `char{n}.` を何番まで聞くか（窓のあるスコープの数を kanade へ渡す道）。
4. 実表示の幅が採寸と違ったとき、基準点で置いた窓（`defaultx`）と右端からの距離で置いた窓（`defaultleft` の負）の左上を、鎖の確定でどう直すか。
5. 基準点のモニタの帰属: 既存の `work_area_for_window`（窓の中心・最近傍）を使うか、点の帰属（`wintf` の `monitor_containing`・`MonitorBounds`）を使うか。モニタの矩形（作業領域でなく bounds）で判じるか。
6. ukadoc の網羅台帳（`doc/ukadoc-coverage/ledger/assets.toml` の 24 件と SHIORI リソースの 12 件）を、この spec の着地で書き換えるか。台帳の整合のテスト（`crates/ukadoc-survey/tests/consistency/`）が何を見ているか。
7. SSP 2.9.13 以降（2.9.46）での emo2 の位置と S2（`kero.defaultx,36`）。測りは参考（要件 11.2）。

---

### 6. 討議に回す未決とコードの事実

| 未決 | コードで決まること | 残る判断 |
|---|---|---|
| 1 emo2 の `defaultx,0` | 新しい読み＋仮定 B なら、本体も相方も主作業領域の左端に重なる（1.5）。emo2 の起動の台本に `\![move]` は無い＝見え方の変化はそのまま出る。窓際のぱすたさんは同じ位置 | 字面どおりか・SSP を測ってからか・emo2 の側に頼むか |
| 2 収める先 | resolver は主作業領域 1 枚しか受けない。既存の帰属の決まり（`work_area_for_window`）は最近傍へ落ち、主モニタへは落ちない。後に続く左隣のスコープは前の窓のクランプ後の位置から連なるが、そのスコープをどの作業領域へ収めるかの決まりは無い | 基準点のモニタ／主モニタだけ／仮想デスクトップ。左隣が別のモニタへはみ出すときの扱い |
| 3 鎖の ⑵ の形 | 仮定 C は `Keep(FreePosition)`（`boot_default_decision`）と P3 の一般化で、`chain_gap`・`JoinLeftOffset`・`offset` の引数を消せる。X の既定位置のあるスコープも鎖に入る（次のスコープの基準になる）のは今の Free と同じ | 485・494 ⑵⑶・513・514 と完了 spec 2 本の要件の開け直しの承認 |
| 4 今までの記憶の印 | 隙間が 0 になれば `boot_chain_decision` の `join_left(terms.gap())` が `JoinLeft` になり、覚えた `left` はコードの直しなしに隙間 0 で付け直る（`|defaultx|` だけ動く窓がありうる）。保存の形（`AdjacencyMark` の 3 語）は触らない | 付け直す（推奨案はコードの直し 0）／`none` と読む（読み替えの直しが要る） |
| 5 SHIORI リソースの時点 | resolve は SHIORI の答えより前。最初に見せる前に答えが来る既存の道は先読み（`BootPrefetch`）だけ。任意の照会は `Steady` だけ。`main.rs`・`ghost_session.rs` は兄弟の持ち物 | S1／S2／S3（3 節の表）と、この spec に入れるか 2 本目に切るか |
| 6 左右の辺の `defaulty` | 今の P1' は左右の辺で `default_y` を使わず辺ごとに下から積む＝仮定 F は今の振る舞いを変える。積み方（次の辺のスコープを、`defaulty` で置いた窓の上へ積むか）は決まっていない | 使う／今の積み方のまま |
| 7 層をまたぐ 2 表記 | 今のコードは層が先（`cascade2` が層ごとに全表記を見る）＝仮定 G のまま。直しは要らない | 確かめるだけ |
| 8 読めない値の落ち先 | 今のコードは「その軸は指定なし」（文字列を選んでから数にする＝下の層にも同じ層の `defaultleft` にも落ちない）。仮定 H はカスケードの形の直しが要る | 下の層へ落とす／指定なし（今のまま） |
| 9 規模と切り方 | 3 節の案 C のとおり、切るなら SHIORI リソースが自然な切れ目（crate をまたぎ、起動の順の檻に当たる）。読みと鎖の道は切り離すと間の状態が作れない | 1 本で進めるか・SHIORI を 2 本目に切るか |

---

### 7. 設計の段への申し送り（推奨の形ではなく、決めるべきこと）

- 既定位置の値の型（表記×値の形）と、それを持つ所（`ScopeConfig` の欄を替えるか、新しいモジュールの型を持たせるか）。
- resolver の入口に全モニタ（bounds と作業領域と主の印）を渡すか、主作業領域と「点からモニタを引く関数」を渡すか。呼び手 4 か所（`lib.rs`・`reset_pos.rs`・`scope_add.rs`・`reseed.rs`）の揃え方。
- `Keep(FreePosition)` を「既定位置で置いた」の意味へ広げるか（記録の語 `as_str` が変わるかどうか・ログを読む道具への影響）。
- Free でスコープ 1 以上の Y の連なり（`ChainSeed` に前の Y）。
- SHIORI リソースの層の入れ方（`build_placement_config` の 3 層化か、材料の写像への上書きか）と、`DefaultPlacementBasis` に SHIORI の値を持たせるか（鎖の規則・並べ直し・スコープの追加が毎回材料から組み直すので、持たせないと道ごとに違う値を見る）。
- roadmap の ③ の列の外で触る見込みのファイル（`lib.rs`・`reset_pos.rs`・`scope_add.rs`・`reseed.rs`・`source.rs`・`test_support.rs`・`crates/areka-runtime/src/frame/switch.rs`・`crates/areka/examples/emo-present/balloon.rs`・SHIORI の段なら `crates/areka-kanade/src/schedule/{boot.rs,resources.rs,resource_id.rs}`・`crates/areka-ghost/src/{runtime.rs,sylphya_wiring.rs}`）。どれも C39 の兄弟の持ち物ではない（兄弟の持ち物の `ghost_session.rs`・`crates/areka-session/src/lib.rs`・`main.rs`・`thread_roles.rs`・`crates/areka-sylphya/src/vocab/dotted.rs` には触れない）。

---

## 設計の段（2026-12-09・kiro-spec-design・発見は light＝今ある配置の決まりの拡張）

### 使った規則と資料

- スキル `kiro-spec-design` の `rules/design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`、テンプレート `.kiro/settings/templates/specs/design.md`。
- 下調べ 2 本（読むだけ）: ⑴ SHIORI リソースの起動の道（kanade の先読み・通知の線・最初の表示の順）⑵ モニタの帰属・網羅台帳・`COMPAT_ARCHITECTURE.md` の行・行数。結果は下の各節。

### 調べた事実（設計を決めたもの）

1. **先読みの GET を足す形**（`crates/areka-kanade/src/schedule/boot.rs`・`actor.rs`）: 純粋な段は 1 回の答えで 1 つの要求しか戻せない（`drive_translating` は束の最後の答えだけを段へ戻す）。殻は行動を順に同期で実行する（`execute_batch`）。⇒ 段は `Action::BootDefaultPositions` を 1 つ足すだけにし、往復は殻が `actor_resources` の 1 件ぶんの関数で持つ。通知は OnBoot の要求より前に出る。
2. **kanade はスコープの数を知らない**: `KanadeConfig`・`MountModel` に descript の写像もスコープの列も無い。配置の側は kanade より前に決まり、`RuntimeInputs`（構築は `ghost_session.rs`）・`BootRuntimeFn`（呼び手 `ghost_session_runtime.rs`）・`GhostBootOptions`（構築 39 か所）のどれかを通さないと渡せない。前 2 つは C39 の兄弟 `currentghost-property-tree` の持ち物。⇒ 起動では `sakura.`・`kero.`・`char0.`・`char1.` の 16 語だけを聞く（OPEN QUESTION 2）。
3. **UI への道**: `KanadeNotice` の線は毎フレーム `frame_system` の前に取り出され、値つきの通知の前例（`BootTalkEnded`）がある。受け口 `ghost_switch_notice.rs`・`ghost_session_handle.rs` は兄弟の列に無い。⇒ `KanadeNotice::DefaultPositions` で運ぶ。
4. **最初の表示の時点**: 窓は準備の resolve の位置に空で作られ、最初の `\s`（OnBoot の答えの後）で初めて絵が出る。通知の取り出しと同じフレームの取り出しの相の間に OnBoot の往復が全部済む隙は理屈の上だけ残るが、そのときも「絵が出た窓は動かさない」で跳ばない（8.3 と同じ帰結）。
5. **材料**: 鎖の確定・詰め直し・初期化・会話の途中のスコープは毎回 `DefaultPlacementBasis` から設定を組み直す。⇒ 材料に `shiori_kv` を持たせれば全部の道が同じ値を見る。SHIORI の写像を descript の写像へ混ぜると `declared_scopes` がスコープを増やす＝別の欄にする。
6. **初期化の照会**: `KanadeMsg::ResourceQuery` は `Steady` でだけ SHIORI へ往復し、送って毎 tick 覗く形（メニューの見出し・`OnResetWindowPos`）。台本の並べ直しは `release_ready` の預かりの列を通り、並べ直しは全部の窓に関わるので後の指令は追い越さない。⇒ 預かりの理由に「照会の答え待ち」を足す。
7. **モニタ**: `follow::work_area_for_window` は窓の中心で作業領域を引き、無ければ最近傍（作業領域で判じる）。半開区間なので `defaultx,-0` の中心は主の右端の境に乗る。⇒ 距離の形の軸だけ中心を主の内側へ寄せる。
8. **台帳**: `assets.toml` の 24 件は `absent`、`shiori.toml` の 12 件は `vocabulary-only`。`implemented` にするには目録の URL の `// ukadoc:` の行・報告の作り直し・briefing の数と文の直しが要る（整合のテストが見る）。
9. **記録の語**: `free-position`・`left-offset` を字面で読む道具は `tools/` に無い。

### 合成（design-synthesis）

- **一般化**: 鎖の ⑵ の決め直しは、今の Free の x あり（`Keep(FreePosition)`・位置で置いて鎖に残す）を「X の既定位置が効く全スコープ」へ広げる形。隙間の仕組み（`chain_gap`・`JoinLeftOffset`・`offset`・`gap`）は全部消える。X と Y の解きは表記 × 値の形の 1 つの式（`resolve_axis`）に揃う。
- **作るか使うか**: 収める先は `work_area_for_window` を使い回す（新しい帰属の決まりを作らない）。SHIORI の運びは今ある先読み・照会・通知の線に乗せ、新しい線・スレッド・依存を作らない。
- **簡素化**: `resolve_placement`／`resolve_placement_from` は 1 枚の作業領域の薄い入口として残し、試験の 57 か所の呼び手を変えない。`build_placement_config` も空の SHIORI 層の入口として残す。最初に見せる前の置き直しは「どの窓も絵が出ていない」ときの全部か無しにし、窓ごとの部分的な置き直しを持たない。初期化の照会に期限を置かない。

### 決めたこと（design.md の決めの理由）

- **値の型**: `DefaultPos { mark: BasePoint|Edge, coord: Screen(i32)|FromFarEdge(i32) }` を `ScopeConfig` の欄に持たせる（案 A の型の替え＋案 B の純粋なモジュール）。`-0` と `0` の区別と表記の区別を型で運ぶ。
- **候補の選び**: 層が外・接頭辞が中・表記が内の順に 1 つずつ読み、読めなければ `warn!` して次へ（決め G・H）。
- **鎖**: `ChainTerms.positioned: bool`。`boot_default_decision` は `positioned` なら `Keep(DefaultPosition)`。覚えた `left` は `JoinLeft`。印の判定は `judge_adjacency`。
- **SHIORI**: 起動は先読みの 16 語 → 通知 → 席に預かる → 取り出しの相の前に合流し、絵の出ていない既定の窓を置き直す。初期化はその時点の照会の答えで材料を置き換えてから並べ直す。
- **置き換えた要件と裁定**: `areka-P0-window-placement` 要件 2.10・`areka-P0-scope-chain-gap` 要件 2.8・`audit-placement-core` の裁定 485・494 ⑵⑶・513・514（決め C で承認済み）。

### 危うさ

- 起動の順の檻（12 ファイルほど）の期待の列が変わる → 共有の定数から組む。
- 主の幅を越える鎖は、左にモニタがあるとそちらへ並ぶ（OPEN QUESTION 1）。
- emo2 の 2 行が残ったまま着地すると 2 体が左端に重なる → 「emo2開発」の版を確かめてから着地。

### 設計の討議（2026-12-10）

検証（`design-validation.md`・GO）の重い指摘 3 件と設計の未決 7 件を議題 7 件にまとめ、全部を推奨案で承認した。決めの中身は design.md の「設計の討議で決めたこと」。理由の要点:
- 収める先を既定位置で置いた窓とその後ろだけに当てる＝要件 5 の対象は既定位置で置いた窓で、キーの無いゴーストのマルチモニタでの見え方を変えないため。
- 全部 `NoContent` を置き換えない＝kanade は `Steady` でない間 SHIORI へ聞かずに全部 `NoContent` を返す（`actor_resources.rs` の `queryable`）ので、OnBoot の台本の中の並べ直しで先読みの値が消えるのを防ぐ。値を返すのを途中でやめたゴーストでは前の値が次の初期化まで残る（まれ）。
- 実表示の幅で解き直す＝ukadoc の意味は「基準点をその座標に置く」で、左上を保つと基準点が幅の差の半分ずれ、`-0` の窓は右へはみ出す。
- emo2 は 2 行を外した版が Pages に出た（2026-12-09・sha256 `88677737966722f6198650d4de8459236c00042225d3657ff03c359c6619298e`）。実装で `vendors/sample_ghost/emo2.nar` を差し替える。
