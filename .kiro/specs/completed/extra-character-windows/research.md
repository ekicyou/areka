# ギャップ分析: extra-character-windows

- 実施日: 2026-12-05
- 対象: `requirements.md`（要件ディスカッション前の下書き）と main `e4522ac0` の後の作業木
- 入力: `brief.md`（2026-12-04 の節が今のファイルの場所の正本）・steering（product / tech / structure）・SSP の MCP の測り（2026-12-05・進行役が取った値）

## 1. 要約

- **窓を作る部品の大半は既に n≧2 を知っている**。配置（`resolve_placement` の左隣の連鎖・`char{n}.defaultx` の読み・`char{n}.name` の窓の題・`char{n}.seriko.defaultsurface` と既定 10）・資産（`build_shell_assets` は scope の列を受ける）・バルーンの流用の連鎖・記憶の鍵（`PersistKey::WindowPos { scope }`）・表示対象の採番（`2*scope`／`2*scope+1`）は scope の番号で汎用に書かれている。止めているのは入口の 2 か所（`derive_scopes` の固定 `[0, 1]`・`detect_scopes` の絞り）と、`debug_assert!(scope <= 1)` の 2 か所。
- **要件にあるのに今の作りに無い仕組みが 3 つある**: ①SHIORI の資源 `char{n}.popupmenu.visible` を送る口（kanade の許可表と `EventId::Static(&'static str)` が固定の名前しか通さない）、②シェルの切り替えで窓の集まりを足し・消す仕組み（今の切り替えは窓をそのままにして資産だけ差し替える＝scope 1 の増減も扱っていない）、③窓の無いスコープへの面の指令と文字を、席ごと・スコープごとに捨てる・数える所（今は presenter が毎回 ERROR・文字の層が装着待ちとして持ち続ける）。
- **SSP は名指された時点でスコープの窓とバルーンを作る**（2026-12-05 の測り・ukadoc の `\p[ID番号]`「ID番号のスコープを表示する」）。要件の仮定（descript に無い scope は読み捨て）は正典の字面と SSP の両方から外れる。名指しで作る案は、装着の相が「1 回だけ・全 scope まとめて」の作りなので、scope ごとの後からの装着・資産の後からの組み立て・装着までの指令の預かりを新しく要する。
- **候補の形**: A＝descript の `char{n}` から起動時に作る（要件の今の仮定・作りの延長）、B＝台本が名指した時点で作る（SSP・正典の字面）、C＝A を土台にして B の「後から 1 scope 足す」口を作り、シェルの切り替えの増減にも同じ口を使う。
- **規模**: A は M（14〜18 タスクの見込み）、B・C は L（新しい骨組みが要る・20 を越えうる）。危うさは A が低〜中、B・C が中〜高。

## 2. 今の作りの調べ（要件と資産の対応）

凡例: ✅ 既にある／△ 一部ある・直しが要る／❌ 無い（Missing）／？ 測りが要る（Unknown）／⚠ 制約（Constraint）

### 要件 1: 窓の数を 1 か所で導く

| 受け入れ条件 | 今の作り | 判定 |
| --- | --- | --- |
| 1.1 scope 0 常設・scope 1 は `kero.name`／シェルの `kero.` | `crates/areka-placement/src/config.rs` の `detect_scopes` がこの規則をそのまま持つ | ✅ |
| 1.2 `char{n}.`（n≧2）の鍵ごとに窓 | `detect_scopes` は n≧2 を足さない。抽出の関数 `char_scope_of` は commit `aa8de76b` で消した（同じ commit の差分に元の形が残る・`charset` 誤一致と数でない番号を断る形）。同じ抽出は `descript_window_keys.rs` の `numbered_scope`（先頭 0 を断る・2 以上）と `source.rs` の `char_name_scope_of` に別々にある | △ 戻すだけ。ただし抽出の規則が 3 か所で少しずつ違う（先頭 0 の扱い）⚠ |
| 1.3 `char0.`・`char1.` は別名で scope を足さない | `scope_prefixes` と `detection_rejects_non_signals` のテスト | ✅ |
| 1.4 起動・配置・入力・メニュー・切り替えが同じ集まり | 配置は `cfg.scopes`（`prepare_ghost_windows_for_shell` の `scope_ids`）、絵の側は `crates/areka-runtime/src/lib.rs` の `derive_scopes()`＝`vec![0, 1]`（起動の `wire_runtime` と `switch_assets.rs` の `build_swap` が呼ぶ）。装着は `frame/attach.rs` の `plan_attachments` が**窓の一覧を正**として資産と突き合わせ、窓あり資産なしは `warn!`＋表示なし | ❌ 二元のまま。答えを運ぶ道は既にある: `PreparedWindows.descript: StartupDescriptValues` が配置の読みを起動の結線へ運んでいる（`default_surfaces`・`author_dpi`・`zorder_raw`）ので、ここへ scope の集まりを足せば `wire_runtime` へ届く |
| 1.5 上限を越える n は warn 1 件で読み飛ばす・入口と窓の側で同じ値 | 窓の側は `crates/areka-runtime/src/target_map.rs` の `window_scope`（`MAX_SCOPE = i32::MAX`・warn 1 行）。入口（placement）には上限が無い。placement は `areka-runtime` に依存しない向き（runtime → placement）なので、上限の定数は placement 側に置いて runtime が引く形になる | △ ⚠ 定数の持ち主の向き |
| 1.6 scope 0・1 だけのゴーストは今と同じ | 入口を戻しても 0・1 の規則は変わらない | ✅（檻は emo2 の既存テスト） |

### 要件 2: 面と台詞

| 受け入れ条件 | 今の作り | 判定 |
| --- | --- | --- |
| 2.1 初めの面＝`char{n}.seriko.defaultsurface`、無ければ 10 | `descript_window_keys.rs` の `read_default_surfaces`（n≧2 を読む）と `builtin_default_surface`（0 以外は 10）。採寸も `initial_surface` で同じ答え。**問い合わせの答え: スコープ 2 以降の既定の面は 10 に落ちる＝成り立っている** | ✅ ただし ⚠: 装着の相（`run_attach_phase`）は**シェルに `ShowSurface` を出さず最初の `\s` まで非表示**にする作り（scope 0・1 の既存の決め）。要件の「初めの面として出し」をスコープ 2 以降だけ起動で見せる意味に読むと、scope 0・1 と違う扱いになる。SSP は名指しで作った窓を `\s` 無しで 10 で見せた（下の 4 節） |
| 2.2 `\p[n]\s[ID]` が効き ERROR を出さない | 窓と資産が揃えば `plan_attachments` が装着する。今 ERROR が出るのは資産が無い（`derive_scopes`）ため | △ 入口を揃えれば解ける |
| 2.3 文字をスコープ n のバルーンへ | 文字の層は actor ごとに差し込み口を引く。装着の相がバルーンの差し込み口を繋ぐ | △ 同上 |
| 2.4 `balloonp{n}def` からの流用の連鎖 | `crates/areka-emo-present/src/balloon.rs` が正典どおりに持つ（完了 `kero-balloon`） | ✅ |
| 2.5 窓の題に `char{n}.name` | `source.rs` の `build_titles` が n≧2 を写す。名前が無いときは `GhostTitles::title` の既定 | ✅ |
| 2.6 窓と面の指令が同じ意味で効く | presenter・seriko はスコープの番号を受けるだけ（brief の見込みどおり）。seriko のアニメの表はシェル 1 枚を全 scope で共有、バルーンの表は actor ごと（`actor_keyed_balloon_tables`）＝起動で scope の列から作られる | ✅（起動で揃えば） |
| 2.7 MCP `dump_surface`／`dump_balloon` が scope n を返す | `crates/areka/src/mcp/dump_surface_judge.rs` の `NO_SUCH_SCOPE` は表示層の事実から判定（brief の見込みどおり触らない） | ✅ 見込み |
| 2.8 窓の出来上がり前の面の指令を失わない | 起動では、装着の印 `attached` が立つまで指令の受信端（チャネル）が預かり役を兼ねる（`frame/drain_resnap.rs`）。**全 scope が同じ装着の相で繋がる限り成り立つ** | ✅（A の形）／❌（B の形: 装着の後から 1 scope 足すと、預かりが席ごとの印 1 つなので scope n の指令は presenter へ流れて ERROR になる） |

### 要件 3: 位置と記憶

| 受け入れ条件 | 今の作り | 判定 |
| --- | --- | --- |
| 3.1 `char{n}.defaultx`／`defaulty`、無ければ 1 つ前の左隣 | `resolver.rs` の `resolve_placement` の P2＝`base_x(n≥1) = char_x(n−1) − w(n)`（クランプ後の連鎖）。`config.rs` の `resolve_scope` は `char{n}.` を読む（`scope_prefixes`）。ukadoc（`char*.defaultx`）「既定値: 値なし(1つ前のキャラクターの左隣に置かれる)」と一致。**問い合わせの答え: スコープ 2 以降を正典の既定の位置に置く計算は既にある**。高さは bottom 吸着で下端そろえ（「同じ高さ」は下端が揃う意味で成り立つ。上端は窓の高さで違う） | ✅ |
| 3.2 `char*.balloon.offsetx`／`offsety`／`alignment` | `resolve_scope` が scope ごとに読む | ✅ |
| 3.3 ドラッグ・作業領域への収め・追従 | `spawn_ghost_windows` が scope ごとに窓と `OnDrag` を付ける。`follow/*` は窓の印で引く | ✅ 見込み（scope 2 を通すテストは無い） |
| 3.4 席の記憶へ保存・復元 | `persist.rs` は `PersistKey::WindowPos { scope }` で汎用。`restore_merged_placements` も scope の列で回る | ✅ 見込み ⚠ `scope as u32` の切り捨て（上限の入口が守る前提） |
| 3.5 `\![move]` の対象・基準 | `frame/move_hold.rs` の `window_scopes` は `GhostWindows::scopes()` 経由 | ✅ 見込み（完了 `move-canon` の申し送りどおり確かめが要る） |
| 3.6 位置の初期化 | `DefaultPlacementBasis`・`chain_realign.rs` は窓の集まりを数える | ✅ 見込み |
| 3.7 DPI・モニタの追従 | 毎フレームの同期段が窓ごと | ✅ 見込み |

### 要件 4: 入力とメニュー

| 受け入れ条件 | 今の作り | 判定 |
| --- | --- | --- |
| 4.1〜4.3 マウス・当たり・ドロップの Reference に n | `crates/areka-input/src/lib.rs` の `char_scope` が `debug_assert!(scope <= 1)`（呼び手は click・drag・char_watch・cursor_answer・shell_box_handler・メニューの trigger ほか 9 か所）。`scope as u32` は無検査の切り捨て | △ 外して `window_scope` と同じ上限で引けば足りる見込み |
| 4.4 `char{n}.popupmenu.visible` を引く | `crates/areka/src/menu/captions.rs` の `visible_resource_for(scope) -> &'static str` が `debug_assert!`。**さらに運行（kanade）の側**: `crates/areka-kanade/src/schedule/resources.rs` の `ALLOWED_RESOURCE_IDS`（固定の表）と `resource_get(id: &'static str)`・`EventId::Static(&'static str)` が、番号ごとに変わる名前を通せない。`areka-sylphya` の語彙表には `char*.popupmenu.visible` が載っている | ❌ kanade に「番号つきの資源名」を通す口（新しい `EventId` の腕か、型を決めた番号つきの名前を許可表の判定へ通す形）が要る。brief の触るファイルに `areka-kanade` は無い ⚠ |
| 4.5 panic しない | 上の 2 か所の `debug_assert!` | △ |
| 4.6 窓の席のゴーストにだけ届ける | `seat_route.rs`（窓 → 席）が汎用 | ✅ |

### 要件 5: 生成と片付け

| 受け入れ条件 | 今の作り | 判定 |
| --- | --- | --- |
| 5.1 シェルの切り替えで足し・消し・作り直す | `frame/switch.rs` は**今ある窓の scope の列**（`seat_windows(...).scopes()`）に新しい資産を差し替えるだけで、窓を足しも消しもしない。`switch_assets.rs` の `build_swap` も `derive_scopes()` で資産を作る。シェルの切り替えは配置の準備（`prepare_ghost_windows_for_shell`）を通らない。scope 1 がシェルの `kero.` の鍵の有無で増減する場合も今は扱っていない | ❌ 新しい仕組み（窓の後からの追加・削除と、その scope の資産・配置・記憶・入力の受け手・帳簿の据え直し） |
| 5.2 バルーンの切り替えで scope 2 以降のバルーンも | `finish_balloon` は scope の列（`definitions` ごと）で回る。資産を作る `build_balloon` が `derive_scopes()` を使う | △ 集まりを運べば足りる |
| 5.3 ゴーストの切り替え | 閉じて `reopen_ghost_windows` → `prepare_ghost_windows` を通るので配置の集まりは新しく導かれる | ✅（絵の側の `derive_scopes` を揃えれば） |
| 5.4 読み直し | `crates/areka-session/src/reload.rs` の窓口はシェル／バルーンの切り替えか、ゴーストの起こし直しへ渡す | △ 5.1・5.3 の答えに従う |
| 5.5・5.6 終了・席ごと | 窓の正本は席の entity の `GhostWindows`、印の外れの hook が席へ書く | ✅ |
| 5.7 1 scope の失敗で他を止めない | `plan_attachments` の `missing_assets` は warn＋skip、採寸の失敗は scope 0 の寸法で代える | ✅ |
| 5.8 `sticky-window`・`zorder` で壊れない | 帳簿は窓の scope で引く | ？ 確かめのテストが要る |

### 要件 6: 窓の無いスコープを名指す台本

| 受け入れ条件 | 今の作り | 判定 |
| --- | --- | --- |
| 6.1 窓を作らず読み捨て会話を続ける | 会話は止まらない（`spine_third_scope_talk_tests.rs` が確かめている） | ✅（続ける）／❌（捨てる） |
| 6.2 1 回の再生ごと・スコープごとに warn 1 件 | 面の指令は seriko が窓を知らずに毎コマ送り（SERIKO の動き）、`crates/areka-emo-present/src/presenter/show.rs` の `apply(ShowSurface)` が毎回 `error!`「未装着ターゲット」を出す（2026-12-04 の実機で 0.1 秒ごと） | ❌ 捨てる所が無い。置き場の候補は runtime の取り出し（`drain_present_commands` の前で、席の窓の集まりに無い scope の表示対象を落とす）。seriko に知らせて動きそのものを止める形もある |
| 6.3・6.4 文字を持ち越さない・溜めない | `crates/areka-emo-text/src/actor_present.rs` が「装着先が未解決」として状態を持ち続け、warn は `unresolved_warned` で 1 回だけ。文字は talk の側の受け口（`CueSinkSources.text`）から文字の層へ直に届き、runtime を通らない | ❌ 文字の層の中を変えるか（brief は emo-text を変えない見込み）、runtime が受け口を包んで窓の集まりで濾すか。どちらも窓の集まりを talk のスレッドか文字の層へ知らせる口が要る ⚠ |

### 要件 7: `check_script`

| 受け入れ条件 | 今の作り | 判定 |
| --- | --- | --- |
| 7.1 窓の無いスコープの診断 | `crates/areka/src/mcp/check_script_judge.rs` の決まり＝「判定を自分で持たず、再生が使う関数（strict の点）の答えを診断にする」。`SkinLookup` は scope ごとの絵の有無を `shell_has(scope, id) -> Option<bool>`（絵が無い scope は `None`）で返すので、`surface_missing` は窓の無い scope を診ない＝今の 0 件の理由 | ❌ strict の新しい点（`DetectionPoint`）と MCP の診断の種類（`areka_mcp::tools::check_script::Kind`）を足す形になる＝MCP の出力の語彙が増える。strict 再生（`sakurascript` の strict）にも同じ点を出すかの決めが要る |
| 7.2 窓のある scope では診断なし | 同上 | ✅ 見込み |
| 7.3 再生させない | 今の決まり | ✅ |

### 要件 8・9: 記録と検証

- 説明書 `dist/README.txt` 396 行・台帳 `shiori.toml`（`char_2a.popupmenu.visible`）・`assets.toml`・`sakura-script.toml`・`doc/COMPAT_ARCHITECTURE.md` §8 の【上書き】の行（420 行）は所在を確かめた。
- 期待を改めるテストは brief の 12-04 の節の一覧どおり在る（`crates/areka-input/src/char_clamp_tests.rs` を含む）。共通の固定入力は `crates/areka-placement/src/test_support.rs` の `emily_shaped_scopes`（配置の設定から scope を引く＝入口を戻すと自動で `[0, 1, 2, 3, 4]` に変わる）。
- 決定論の 3 人構成は、配置の純粋な関数（`build_placement_config`・`resolve_placement`）と、本体の `SpineHarness`（今は emo2 の 0・1）で組める。`SpineHarness` を 3 scope にする足場の足しが要る。

## 3. 抜けと制約の一覧

| # | 種類 | 内容 |
| --- | --- | --- |
| G1 | Missing | 窓の集まりを配置から絵の側（`wire_runtime`・`build_swap`）へ運ぶ道（`derive_scopes` の撤去） |
| G2 | Missing | kanade の「番号つきの資源名」（`char{n}.popupmenu.visible`）を許可して送る口 |
| G3 | Missing | シェルの切り替えで窓の集まりが変わったときの窓の追加・削除（scope 1 も含めて今は無い） |
| G4 | Missing | 窓の無い scope への面の指令を捨てる所と、記録の水準・回数の決め |
| G5 | Missing | 窓の無い scope の文字を溜めない所（文字の層か、受け口の包み） |
| G6 | Missing | `check_script` と strict の「窓の無い scope」の点（MCP の語彙の追加） |
| G7 | Constraint | 上限の定数の持ち主（placement が入口・runtime が窓の側。依存の向きは runtime → placement） |
| G8 | Constraint | `char{n}.` の番号の抽出が 3 か所で別々（`numbered_scope` は先頭 0 を断り、`char_name_scope_of` は断らない）。1 か所にそろえないと「窓の題だけある scope」が生まれうる |
| G9 | Constraint | 装着の相は「席ごとに 1 回・全 scope まとめて」。EmoWorld は複製できず scope の数だけ `take_world` で作る（`build_shell_assets_with_limits`）。後から 1 scope 足すには、シェルの読み込み（WIC の復号）をやり直すか、`ShellTarget` を残しておく必要がある |
| G10 | Constraint | 装着前の指令の預かりは席ごとの印 `attached` 1 つ。scope ごとの預かりは無い |
| G11 | Unknown | 起動の直後に scope 2 以降の窓を見せるか（scope 0・1 は最初の `\s` まで非表示） |
| G12 | Unknown | SSP の名指しで作った窓の寿命（台本の後も残るか・ゴーストの起こし直しで消えるか・位置を覚えるか）と、`\p[5]` を名指したとき間の scope 4 も作るか（`scope.count=6` は「最大の番号＋1」とも「作った数」とも読める） |
| G13 | Unknown | SSP は descript に `char2` を持つゴーストで、起動の時点から scope 2 の窓を出すか（名指しの前に見えるか） |

## 4. SSP の測り（2026-12-05）と正典から見た「名指しで作る」案

### 測った事実（descript に `char2`／`char3` の鍵が無いゴースト）

- `\0\s[0]..\p[2]\s[0]三人目。\p[3]\s[10]四人目。\e`（strict）: エラーの記録 0 件。`dump_surface scope=2` は面 0 の窓、`dump_balloon scope=3` は文字を返した。名指さなかった `scope=4` は「No such scope in this ghost」。
- `\p[5]面の指定なし。\e`: バルーン scope 5 に文字、窓 scope 5 は `\s` 無しで面 10。`currentghost.scope(5).surface.num=10`、`currentghost.scope.count=6`。
- 正典: ukadoc の `\p[ID番号]`「ID番号のスコープを表示する」、`char*.seriko.defaultsurface` の既定 10、`char*.defaultx`「1つ前のキャラクターの左隣に置かれる」。ukadoc は窓の数を descript から決めるとは書いていない（`doc/COMPAT_ARCHITECTURE.md` §8 の記録どおり沈黙）。

- 追加の測り（同日・同じゴースト）: `\p[8]\s[-1]\e`（strict）はエラー 0 件で、`dump_surface scope=8` は面 -1 の窓を返し、`currentghost.scope.count` は 9 になった＝隠すだけの名指しでも窓は作られる。名指さなかった間の scope 4 は `currentghost.scope(4).surface.num=-1`・dump は「No such scope」＝`scope.count` は「名指した最大の番号＋1」で、間の scope は作られない（G12 の一部が解けた。寿命・起こし直し・記憶は未測定）。G13 は SSP に `char2` を持つゴーストが入っていないので未測定。

### 読み

- 要件の仮定「descript に `char{n}` の無い scope は読み捨て」は、SSP とも正典の字面（`\p[ID]` はそのスコープを表示する）とも外れる。開発者の方針（SSP は聖典ではない・合わせるのは正典に反しない所だけ）に照らすと、ここは**正典の字面が「表示する」と書いている**ので、名指しで作る側が正典に近い。
- 一方で、えみりの `\p3\s[-1]`（`char3` は無い）は「名指して隠す」だけなので、名指しで作る案でも画面には何も出ない（作った窓を隠したまま持つ）。
- 「descript に `char{n}` があれば起動で作る」と「名指しで作る」は排他ではない。SSP も descript に `char2` を持つゴーストでは起動の時点の振る舞いが別にありうる（G13・未測定）。

### 名指しで作る案に要る新しい骨組み

1. **知らせの道**: talk のスレッド（seriko・文字の受け口）で「窓の無い scope n が名指された」と分かったことを UI スレッドの席へ送る口（今の 4 本の線〔move・表示の寿命・重なり・常に手前〕と同じ形の線をもう 1 本）。
2. **資産**: scope n のシェルの EmoWorld とバルーンの資産を後から作る（背景のスレッドで復号＝`switch_assets.rs` の `build_swap` と同じ形）。G9 のとおり EmoWorld は複製できない。
3. **配置**: scope n だけの採寸と位置の解き（今の `resolve_placement` は全 scope を一度に連鎖で解く＝前の scope の実際の位置から左隣を足す口が要る）、記憶からの復元（`restore_merged_placements` の 1 scope 版）、`DefaultPlacementBasis`・連鎖の並べ直しの帳簿への追加。
4. **窓**: `spawn_ghost_windows` の 1 scope 版と、席の `GhostWindows` への追加。窓を作る閉包は作業プール経由で次の `Input` 段に着く（`commit_ghost_windows` の閉じた回数の照合も 1 scope 版に要る）。
5. **装着**: `run_attach_phase` は 1 回だけ＝scope ごとの後からの装着が要る。seriko のバルーンの表（actor ごと）と文字の箱の材料（`text_routing`・`fallback_candidates`・`markers` は起動の scope の列から作られる）にも足す口が要る。
6. **預かり**: 窓が出来るまで（背景の復号＋次の段）の scope n 宛ての面の指令と文字を失わない預かり（G10）。台本は待たずに進むので、預かりが無いと名指しの直後の `\s[ID]` と文字が落ちる。
7. **入力**: 受け手の装着（キャラ窓のポインタ・メニューの解放・バルーンのポインタ・投げ込み・近道）は今は席ごとの関数（`attach_char_pointer_handlers(world, seat)` ほか）で、既にある窓へ付け直しても害は無い（`insert` の上書き）が、閉包の中の順序の約束（作った直後・同じ閉包）を 1 scope 版でも守る必要がある。
8. **記憶と寿命**: 名指しで作った窓の位置を覚えるか、いつ消すか（ゴーストの切り替え・起こし直し・シェルの切り替え）。G12 の測りが要る。
9. **上限と乱用**: 台本が `\p[100000]` を名指すと窓を作ることになる。`i32::MAX` の上限は採番の都合で、作る窓の数の歯止めにはならない。実用の上限（数・番号）と、越えたときの記録を決める必要がある。

### 危うさ

- 新しい骨組みが「装着は 1 回」「scope の列は起動で決まる」を前提にした部品（seriko の表・文字の箱・連鎖の並べ直し・重なりの帳簿）に広く当たる。G3（シェルの切り替えでの増減）と同じ骨組みなので、どちらかを選べばもう片方にも効く。
- 開発者の方針「イベントを投げ、台本が返ったら再生する仕組みを壊さずに拡張する・ベースウェアに判断やモードを足す案を先に出さない」には反しない（台本の指令の意味を足すだけ）。一方で「1 フレーム遅らせる解は取らない」に照らすと、名指しから窓が出るまでの遅れ（背景の復号＋次の段）をどう扱うかは設計で詰める点になる。

## 5. 実装の形の候補

### 案 A: descript の `char{n}` から起動で作る（既存の作りの延長・要件の今の仮定）

- **触る所**: `detect_scopes` に抽出を戻す（抽出を 1 か所にそろえる）→ `PreparedWindows.descript` に scope の集まりを足して `wire_runtime` へ運び `derive_scopes` を消す → `build_swap` はゴーストの descript とシェルの descript から同じ関数で集まりを導く → `char_scope`・`visible_resource_for` の `debug_assert!` を外して上限で引く → kanade に番号つきの資源名の口 → 窓の無い scope の指令を runtime の取り出しで落とす（G4）と文字の濾し（G5）→ `check_script` の点（G6）→ テストと台帳。
- **シェルの切り替え（G3）**: 集まりの導きをゴーストの descript だけにすれば、シェルの切り替えで集まりが変わらず G3 は要らない（scope 1 の「シェルの `kero.`」と揃わない点が残る）。シェルの descript も入れるなら G3 の骨組み（案 C と同じもの）が要る。
- ✅ 既存の 1 回の装着・チャネルの預かり（要件 2.8）がそのまま効く／部品の大半が既に n≧2 を知っている。
- ❌ 正典の字面と SSP から外れる（descript に無い scope の台詞は出ない）／G4・G5・G6 の「捨てる」仕組みを新しく作り、説明書に既知の制限を 1 行足す。

### 案 B: 台本が名指した時点で作る（SSP・正典の字面）

- **触る所**: 4 節の 1〜9 をすべて新しく作る。起動で作る窓は scope 0・1 だけのまま（descript の `char{n}` は位置・面・名前の値として使うだけ）にもできる。
- ✅ 正典の字面と SSP に合う／G4・G5・G6 の「捨てる」仕組みが要らない（窓の無い scope が無くなる。上限越えだけが残る）／`check_script` は今の 0 件のままで正しい。
- ❌ 新しい骨組みが大きい（G9・G10）／名指しから出るまでの遅れ／作った窓の寿命と記憶の決めが要る（G12 は未測定）／`\p[2]` のたびに窓が生えるので、えみりのように descript に `char2` を持つゴーストでも起動の直後には窓が無い（SSP と同じかは G13 で未測定）。

### 案 C: 起動で descript から作り、後から 1 scope 足す口を足す（A＋B）

- **段の分け方**: 先に案 A の全部（窓の数の一本化・入力・メニュー・記憶・`debug_assert!` の撤去）を作り、その上に「後から 1 scope 足す口」（4 節の骨組み）を作る。同じ口を、シェルの切り替えで集まりが増えたとき（G3）と、台本が descript に無い scope を名指したときの両方に使う。
- ✅ えみりのように descript に `char2` があるゴーストは起動から窓が出る／正典の字面にも合う／G3 と名指しの作成を 1 つの骨組みで賄える。
- ❌ 規模は B と同じかそれ以上／決めることが最も多い（寿命・記憶・上限・起動での見せ方）。

### 比べ

| 観点 | A | B | C |
| --- | --- | --- | --- |
| 正典の字面（`\p[ID]`＝表示する） | 外れる（読み捨て） | 合う | 合う |
| SSP の測り | 外れる | 合う | 合う（起動の見せ方は G13 次第） |
| 新しい骨組み | 小（捨てる所・kanade の口） | 大（後からの装着・預かり・資産・配置） | 大 |
| 窓の無い scope の記録・`check_script` | 要る（G4〜G6） | 上限越えだけ | 上限越えだけ |
| シェルの切り替えでの増減（G3） | 導き方次第で不要〜要る | 同じ骨組みで賄える | 同じ骨組みで賄える |
| 規模 | M | L | L（20 を越えうる） |
| 危うさ | 低〜中 | 中〜高 | 中〜高 |

## 6. 規模と危うさ

- **案 A: M（3〜7 日）・危うさ 低〜中** — 部品の大半が n≧2 を知っていて入口を揃える仕事が中心。新しいのは kanade の番号つきの資源名の口と、捨てる所・濾す所。
- **案 B／C: L（1〜2 週）・危うさ 中〜高** — 「装着は 1 回・scope の列は起動で決まる」前提の部品（装着・seriko の表・文字の箱・連鎖の並べ直し・帳簿）に後からの追加を通す骨組みが要り、未測定の振る舞い（G12・G13）に設計が依る。

## 7. 設計の段への申し送り

### 推す形の目安（決めではない）

- どの案でも先に要るのは案 A の土台（窓の集まりを 1 つの関数で導き、`PreparedWindows` から `wire_runtime` と `build_swap` へ運ぶ・`debug_assert!` の撤去・kanade の口）。案 B／C はその上に積める。
- 案の選択は、要件ディスカッションの議題「descript に無い scope を名指す台本」の答え次第。正典の字面と SSP の測りは「名指しで作る」側にある。

### 測り・調べが要るもの（Research Needed）

1. SSP で、descript に `char2` を持つゴーストを起こしたとき、名指しの前から scope 2 の窓が見えるか（G13）。
2. SSP で、名指しで作った窓が台本の後も残るか・`\p[5]` のとき scope 4 も作られるか（`scope.count` の意味）・ゴーストの起こし直しで消えるか・位置が記憶されるか（G12）。
3. SSP で、名指しで作った窓の位置（1 つ前のキャラクターの左隣か）と、`\p[3]\s[-1]` のように隠すだけの名指しで窓が作られるか。
4. kanade の「番号つきの資源名」を通す形（新しい `EventId` の腕／許可表の判定に型つきの番号を通す）と、記録・`shiori_request` の名札への影響。
5. 窓の無い scope の文字を濾す置き場（文字の層の中か、runtime が受け口を包むか）と、brief の「emo-text は変えない見込み」との折り合い。
6. 後から 1 scope 足す場合の EmoWorld の作り方（シェルの読み込みのやり直しか、`ShellTarget` を残すか）と、その間の預かり。
7. `currentghost.scope.count`・`currentghost.scope(n).*`（`crates/areka-session/src/ghost_session_scope_rect.rs`）が新しい窓を正しく返すか。

### 要件ディスカッションで設計へ回した事項（カテゴリ B）

1. kanade に `char{n}.popupmenu.visible` を通す形（`EventId` の新しい腕か、許可表の判定に型つきの番号を通すか）。`EventId` は `crates/areka-kanade/src/msg.rs`、往復の関所は `actor.rs` にあり、同じウェーブの `multi-ghost-closing` が両方を触る＝設計の前に向こうの触る所と突き合わせ、重なるなら向こうのセッションと順を決める（`schedule/resources.rs` だけで済む形が取れるかも比べる）。
2. 上限の定数の持ち主（placement が入口・runtime の `window_scope` が引く向き）と、`char{n}.` の番号の抽出の 1 か所化（G7・G8）。
3. 後から 1 scope 足す骨組み（4 節の 1〜9: 知らせの線・EmoWorld の作り方・1 scope の採寸と位置の解き・spawn と装着・装着までの預かり・入力の受け手）と、名指しから窓が出るまでの遅れの扱い（「1 フレーム遅らせる解は取らない」との折り合い）。
4. 上限を越えた scope の指令と文字を捨てる置き場（runtime の取り出しか、seriko へ知らせるか／文字の層の中か、受け口を包むか）。
5. 本体の `SpineHarness` を 3 scope 以上にする足場。
6. 設計の前の SSP の測りの残り: G13（`char2` を持つゴーストで起動の時点から窓が見えるか）・G12 の残り（名指しで作った窓の寿命・起こし直し・位置の記憶）。

### 要件の書き方への気付き

- 要件 2.1「初めの面として出し」は、scope 0・1 の「最初の `\s` まで非表示」と揃えるのか、スコープ 2 以降は起動で見せるのかが読み分けられない（G11）。
- 要件 5.1 はシェルの切り替えで窓を足し・消すことを求めるが、今の作りは scope 1 の増減も扱っていない＝要件 1.2 で集まりにシェルの descript を入れるかで、要件 5.1 の重さが大きく変わる。
- 要件 4.4 は `areka-kanade` に手が届く（brief の触るファイルに無い）。
- 要件 1.5 の上限は採番の都合の `i32::MAX` で、名指しで作る案では作る窓の数の歯止めにならない。
- 要件 9.2 のテストの一覧は今の場所と一致する（`crates/areka-input/src/char_clamp_tests.rs` も在る）。

## 8. 設計フェーズの調査と決め（2026-12-05）

- **調べ方**: 既存の作りへの組み込みが中心（外部の新しい依存なし）。配置・実行系・入力・席・seriko・sakura・kanade・emo の 2 段のコードを読み、密な配列の有無・「1 つ前のキャラクター」の決め方・古い前提のテスト・台帳の行を洗い出した（洗い出しは下請けの調査 1 本・model は fable）。ukadoc は MCP で引き直した。
- **使ったスキルと手引き**: `kiro-spec-design`（`design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）。ほかのスキルは使っていない。
- **要件の確定（2026-12-05）で 5 節の候補は案 C に決まった**（起動で descript から作り、名指しでも作る）。7 節の「推す形の目安」は役目を終えた。

### 8.1 調べて分かったこと

| 件 | 事実 | 設計への効き |
| --- | --- | --- |
| 密な配列 | スコープごとの持ち物は既に疎な表（`GhostWindows`・`PlacementConfig.scopes`・`balloon_models`・seriko の `ActorKey` の表・sylphya の記憶の鍵）。番号を添字にした配列は無い | 新しく足す持ち物も `BTreeMap<u32, _>`／`BTreeSet<u32>` にする |
| 「1 つ前」 | `resolve_placement` は入力の並びの直前で鎖に入るスコープ、`ChainRule::prev` は「下の番号で鎖に入る一番近いスコープ」。番号の引き算はしていない。例外は `follow/work_area_clamp.rs` の `keep_restored_groups` の矩形の線（`prev.scope + 1 == cur.scope`） | 例外の 1 か所を直前の窓で判定する形に改める（要件 1.8） |
| ukadoc の書き分け | `\p[ID番号]`・`\pID番号` は「ID番号のスコープを表示する」、`\1` は「相方側のスコープに移る」（`list_sakura_script.html#p-ID`・`#1-u`） | 名指しで既定の面を出すのを n≧2 に限る根拠（Open Questions の 1） |
| 今の 0・1 の見せ方 | シェルは最初の `\s` まで出さない（完了 `descript-window-keys` の要件の説明）。名指しで既定の面を出す所は seriko にも実行系にも無い | 要件 2.1 の「同じ規則」は今の 0・1 と字面どおりには一致しない |
| 合図の作り | `compile` は `SpeakerScope` で合図を作らない。受け口は台本ごとに複製され、登録順に配られる（`BootCueSink::clone_box`） | 名指しを `\p` のキャリアにする・台本ごとの「見たスコープ」の集まりで warn を 1 件に絞れる |
| 文字の層 | 装着先の無い actor の文字は今も溜まり、装着されたら描く。初回だけ warn を出す。actor を 1 つ忘れる口は無い | 預かりは文字の層に任せる。`expect_actor`・`forget_actor` を足す |
| 表示の層 | `detach_target` は在るが `pub(super)` | 公開にする |
| シェルの読み込み | `ShellTarget::build_world(&self)` は読み込みの後なら何度でも面の表を組める（復号なし） | `ShellTarget` を残し、足すスコープの面の表は組むだけにする |
| 切り替え | 荷物の表示対象は資産のスコープ全部。置き換えの返信が 1 つでも失敗なら切り替えの失敗 | 荷物は今ある窓のスコープだけにする |
| 鎖の走査 | `collect_chain_states` は未表示のスコープが 1 つでもあれば丸ごと見送る | 隠すだけの名指しの窓（えみりの `\p3\s[-1]`）が走査を止め続けるので、名指しの未表示の窓は読み飛ばす |
| kanade | 照会の id（`KanadeMsg::ResourceQuery`）も SHIORI へ渡る id（`EventId::Static`）も `&'static str` で、どちらも `msg.rs`。`EventId` を網羅している所は `msg.rs`・`actor.rs` の 2 か所・`request_origin.rs` | `schedule/resources.rs` だけで済む形は無い（下の 8.2） |
| MCP | `dump_surface`・`dump_balloon` の「スコープが在る」は表示の層にシェルの表示対象が登録されているか。`RuntimeWiring::attached()` が偽のあいだは答えを後回しにする | `attached()` に「作成待ちが無い」を足せば MCP のファイルを触らずに済む |
| `currentghost.scope.count` | 実装は無い（台帳は `currentghost-property-tree`） | 範囲の外（7 節の調べ 7 の答え） |
| 台帳の検査 | 空でない持ち主は `roadmap-draft.md` の `[[spec]]` か `briefing.md` の完了済みの列挙に在ること。本 spec はどちらにも無い | 持ち主を書くには `[[spec]]` の行が要る |
| 足場 | `SpineHarness` は emo2・2 スコープを 3 か所に決め打ち（配置・資産の `&[0, 1]`・装着の件数）。`emily_shaped_scopes()` は配置の設定から引くので、入口を直すと `[0, 1, 2, 3, 4]` を返す | 足場を N スコープで起こせる形にする |

### 8.2 設計の決め

#### 決め: 名指しから窓までの順の付け方

- **背景**: 名指しの時点で資産は無く、バルーンの絵の復号は UI スレッドでできない。台本は待たずに進む。
- **比べた形**:
  1. UI スレッドで同期に作る（起動と同じ）— 預かりが要らないが、会話の途中で復号が UI を止める。
  2. 取り出しの側で「窓の無いスコープ宛ての指令」を見つけてから作る（プル）— 文字だけの名指し・名指しだけの台本を拾えず、見つける所が線ごとに分かれる。
  3. 台本のスレッドが名指しを送り（プッシュ）、UI は「作成待ち」の状態とスコープごとの預かりで受ける。
- **採った形**: 3。順は「名指しの受け口を先頭に登録する」「取り出しは自分の線の後に名指しの線」の 2 つで決まり、フレームを遅らせる所が無い。
- **残る確かめ**: 窓の entity を `Update` の中で作って同じ巡に装着できること（起動の装着が同じ巡で走っている事実から成り立つ見込み）。

#### 決め: 名指しの知らせを seriko の出力に載せない

- **比べた形**: seriko が `DisplayCommand` に名指しを足し、表示の指令と同じ線で運ぶ形（順が 1 本の線で決まる）。
- **採らなかった理由**: 文字は別の線で UI へ直に届くので、seriko のスレッドを回る名指しより先に着きうる（文字の層の「未解決」の warn が先に出る）。台本のスレッドから直に送れば、どの線の合図よりも先に送られている。

#### 決め: 足し外しを 1 組の口にまとめる

- 名指し・シェルの切り替えで増えるスコープ・切り替えで外れるスコープは、どれも「動いている席のスコープの集まりが変わる」。`ensure_scope`／`remove_scope` の 1 組にし、装着は起動と同じ `attach_scope` を使う。
- 起動の一括の装着を 1 スコープずつの形へ作り替えることはしない（装着の前の預かり＝チャネルは今のままで足り、0・1 の起動の動きを変えない）。

#### 決め: 上限越えは受け口の包みで落とす

- **比べた形**: 実行系の取り出しで落とす（seriko はアニメのコマを送り続け、文字の層は溜め続ける）／seriko と文字の層の中で落とす（2 つの crate に上限の知識が入る）。
- **採った形**: seriko と文字の受け口を `ScopeGate` で包み、合図そのものを渡さない。warn は名指しの受け口（台本ごとに複製される）が 1 件だけ出す。

#### 決め: kanade の番号つきの資源名

- **採った形**: `ResourceId`（固定／番号つき）と `EventId::NumberedResource`。
- **`schedule/resources.rs` だけで済ませる形は成り立たない**: id の型が `msg.rs` の 2 か所にあり、`&'static str` のまま番号つきの名前を運ぶには文字列を漏らすか、番号を限った表が要る。
- **同じウェーブとの重なり**: `msg.rs`（`ResourceQuery` の欄・`EventId` の腕）と `actor.rs`（`EventId` の網羅の腕 2 つ）。どちらも足すだけで、向こうの `CloseReason`・終了の扱いとは別の項目。

### 8.3 まとめ直し（一般化・作るか使うか・削るもの）

- **一般化**: 名指しの作成・シェルの切り替えの増減・バルーンの切り替えの後始末 → スコープの足し外しの 1 組。`char{n}.` の番号の読み 3 か所 → `char_key_scope` 1 つ。上限の定数 2 か所 → `MAX_WINDOW_SCOPE` 1 つ。
- **使うもの**: 合図は dola の `Custom`（`\f` と同じ運び方）。背景の組み立ては `switch_assets.rs` の起こし方。配置の式は `resolve_placement`（出発点だけ受ける形にする）。復元は `restore_and_judge`。窓は `spawn_ghost_windows` の中身。
- **削ったもの**: 世代の番号（切り替えで受信端を捨てて頼み直せば足りる）・名指しの知らせの `DisplayCommand` の変種・取り出しの側の「暗黙の名指し」・`check_script` の診断。

### 8.4 危うさと手当て

- 順の約束は受け口の登録順に頼る → 登録順と「集めてから名指しの線」を檻に入れる（`frame_scope_add_hold_tests.rs`）。
- seriko の `looper.rs` は 983 行 → 足すのは欄 1 つ。腕は `actor_scope.rs` に置く。
- `ShellTarget` を背景のスレッドと分け合う → `Send` であることをコンパイル時の表明で固定する。
- 入力の帳簿（窓の entity で引く表）が 1 スコープの片付けで残らないか → `scope_windows_changed` の実装で確かめ、残るなら同じ口で消す。
- 規模は 20 タスクを越えうる（切り出しの後なので分けない）。

### 8.5 設計ディスカッションの前に足した事実（2026-12-05・進行役）

- **SSP の追加の測り**（同じゴースト・descript に `char{n}` なし）: 名指しだけの台本 `\p[7]\e` で窓ができ、`currentghost.scope(7).surface.num` は 10（既定の面で見える）。`\p[7]\s[-1]\e` の後に `\p[7]隠した後の名指し。\e` を流しても `surface.num` は -1 のまま＝隠したスコープは、名指しても面の指令までは出ない。前の測りの後に SSP かゴーストが起こし直されていて、名指しで作った窓（2・3・5・8）は残っていなかった（`scope.count` は 2 に戻っていた。位置の記憶は未測定）。
- **`multi-ghost-closing` との突き合わせ**: 向こうのセッションの答えで、同じファイルに当たるのは kanade の `msg.rs`（別の型）・`lib.rs`（別の行）と、向こうが「すべて終了」の枠を採る場合の `menu/captions.rs`・`captions_tests.rs`（別の項目）だけ。「どちらも足すだけ・後から着地する側が main を取り込んで合わせる」で合意した。`KanadeMsg::ResourceQuery` の欄の型替えで書き直しが要るのは、`ids` を組む・照合する所（本番は `crates/areka/src/update/worker.rs`）で、向こうの持ち場のファイルには無い。
- **要件の番号**: 「Requirement 6b」の 3 項を要件 6 の 9〜11 に振り直した（番号は数字だけ・中身は同じ）。

### 8.6 設計ディスカッションの決めと根拠（2026-12-05・6 件とも推奨案で確定）

1. **見せ方**: 名指しで既定の面を出すのはスコープ 2 以降だけ。根拠は ukadoc の書き分け（`\p[ID番号]`＝「スコープを表示する」）と SSP の測り。名指しのすぐ後に面の指令が続く台本で既定の面が 1 コマ映るのを、台本を組む時点の印で防ぐ（再生の側で遅らせて合わせない）。
2. **emo-present・emo-text の口**: ゴーストを動かしたまま 1 スコープを外す道が無いので、持ち主の層に口を置く。外で回り道を組むと、切り替えのたびにスコープ 0・1 の窓まで作り直すことになる。
3. **スコープ 1 の足し外し**: 「窓の数は descript から 1 か所で導き、起動でも切り替えでも同じ答え」を相方にも通す。変わるのは、ゴーストに `kero.name` が無くシェルの `kero.` の鍵だけで相方が立つゴーストの切り替えだけ。検証の指摘 1（差分がスコープ 1 に及ぶのに戻す道が無い）は、戻す道（`ensure_scope` を宣言されたスコープ 1 にも通す）を足して解いた。
4. **未表示の窓**: 下書きの 2 つの枝は、どちらも穴があった（待つ枝＝3 人目が出ないとスコープ 0・1 の確定が止まる／読み飛ばす枝＝後から出た窓が実際の幅で詰まらない）。未表示のあいだは外し、初めて表示した巡に詰め直す形で両方を解く。
5. **切り替えのときの作成待ち**: 確定は台本の切れ目で起きるので、その時点の預かりは終わった台本の古いシェルの指令。seriko は差し替えで状態を忘れるので、当て直すと食い違う。確定の後に始まった台本の名指しは落とさない。
6. **作れなかったスコープ**: 「窓はあるが表示対象が無い」形は、名指しのたびに ERROR「未装着ターゲット」が続くので取らない。
