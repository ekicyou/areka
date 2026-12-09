# ギャップ分析: currentghost-property-tree

> 実物の確認は **2026-12-09・本ブランチ**（main `b0c2b6df6` の上の `d48238a4e`）。コードは定義の名前とファイルで指す（行番号は使わない）。
> 本書は情報と選択肢を並べるもので、決めは要件ディスカッションと設計に渡す。SSP の答えで決まる点は「要調査（SSP）」と書き、ここでは測っていない。

## 1. 要約

- **口と前例はそろっている。** 聞かれた時に読み手を呼ぶ口（`SylphyaReader::register_pull`・`crates/areka-sylphya/src/pull.rs`）と速い住み場所（`register_fast`・`crates/areka-sylphya/src/fast.rs`）、前例の `ScopeRectSource`（`crates/areka-session/src/ghost_session_scope_rect.rs`・窓の印の表＋OS へ 1 回聞く）と `ScopeScaleSource`（`crates/areka-session/src/ghost_session_scope_scale.rs`・`areka-runtime` の `ScopeScaleCells` を毎フレームの相が書き、`areka-session` が読み手を登録）がある。`x`・`y` と `balloon.count` は窓の印の表、残りの面に依る値は「`areka-runtime` が書く表 → `areka-session` が読み手を登録」という `scaling` と同じ形に載せられる。
- **値の元のほとんどは UI スレッドの `RuntimeWiring`（NonSend）に在る。** 今の面の番号 `balloon_faces`・今の面の定義 `balloon_models`・面ごとの定義の束 `balloon_definitions` は `crates/areka-runtime/src/frame/wiring.rs` の `RuntimeWiring` の欄で、書き手はただ 1 つ `select_balloon_face`（`crates/areka-runtime/src/frame/balloon_face.rs`・装着／面の切り替え／バルーンの切り替えの 3 つの契機がここを通る）。読み手は他スレッドから呼ばれるので、ここで値を写して `Send + Sync` の表へ押す形が要る。`areka-session` は既に `areka-runtime`・`areka-parsers`・`areka-ghost` に依存しており、**クレートの依存を足さずに済む**。
- **新しく数える必要があるもの**: `lines`／`lines.initial`（今どこにも無い・表示の改行の決め方と食い違わない式が要る）、`char_width`（DirectWrite のフォントの寸法が要る＝UI スレッドの COM 層・emo-text に新しい公開の関数が要る見込み）、`scope(ID).count`（面の画像の数は読み込みの時の `resolve_balloon_faces` の戻りにしか無く、今は捨てている）、`background.color` の「最も多い色」（今あるのは面 0 の原点の画素だけ）、汎用プロパティ名の `craftmanurl`・`homeurl`（`Identity` に無い・`homeurl` は `catalog::homeurl` で別に読める）。
- **要件の前提と実物の食い違いが 1 つある（要確認）。** 書字方向は「起動時に 1 回決まる」と要件（実物の点 4・6.5・疑問 13）と `doc/COMPAT_ARCHITECTURE.md` 8 節の「会話中の書字方向切替」の行が書くが、`balloon-scroll-arrows` 以後は面の切り替えで**その面の設定ファイルを重ねた定義全体**が今の定義になり、文字の層の再追従が `WritingMode::resolve` をその定義で解き直す。面ごとの設定ファイルが違う `vertical` を書けば、会話中に書字方向が変わる道が今のコードに在る（決定論のテストは無い）。
- **規模 M・危険 中。** 口に載せる所は前例どおりで低いが、`lines` と `char_width` の数え方、`areka-runtime` のファイル（C39 の約束の一覧に無い）に触ることの照らし直しが中くらいの危険。

## 2. 調べた範囲

- 仕様: `spec.json`（言語 ja）・`requirements.md`・`brief.md`。
- steering: `roadmap.md` の C39 の行と「1 ウェーブに 1 本だけの席」・`structure.md`（兄弟のテストファイル・1,000 行）。
- コード: `areka-sylphya`（`pull.rs`・`fast.rs`・`reader.rs`・`vocab/dotted.rs`）、`areka-session`（`ghost_session_scope_rect.rs`・`ghost_session_scope_scale.rs`・`ghost_session_runtime.rs`・`ghost_session.rs`・`hooks.rs`・`boot_resolve.rs`・`boot_config.rs`・`Cargo.toml`）、`areka-runtime`（`scope_scale.rs`・`assets.rs`・`balloon_background.rs`・`skin_switch.rs`・`frame/{wiring,balloon_face,attach,switch,scope_add,scale_text}.rs`）、`areka-emo-text`（`region.rs`・`writing.rs`・`actor_decoration.rs`・`actor_attach.rs`・`state.rs`・`layout.rs`・`draw.rs`・`draw_metrics.rs`）、`areka-emo-present`（`balloon.rs`・`balloon_definitions.rs`・`presenter/read.rs`）、`areka-seriko/src/resolve.rs`、`areka-ghost`（`catalog.rs`・`prop_get_sink.rs`）、`crates/areka/src/mcp/{get_property.rs,get_property_tests.rs}`。
- 文書: `doc/ukadoc-coverage/ledger/property.toml`（tomllib で持ち主を数えた）・`doc/COMPAT_ARCHITECTURE.md` 8 節。
- 外の依存の調べ: 無し（新しい外のクレートは要らない）。

## 3. 今の姿

### 3.1 値を出す口

| 口 | 読みの道 | 値の寿命 | 前例 |
|---|---|---|---|
| `register_pull(PullShape, Arc<dyn PullSource>)` | 番人に聞いて値が無ければ読み手を呼ぶ（`reader.rs` の頭の説明）。答えは保存しない | 同じ形への 2 度目の登録で置き換え | `rect`（`ScopeRectSource`）。表は `Arc<RwLock<ScopeWindowTable>>`、`FrameFinalize` の系 `sync_scope_window_table` が窓の一式の変わり目だけ組み直す |
| `register_fast(PullShape, PersistScope, Arc<dyn FastHome>)` | 番人を通らず読む。`FastTable<V>` は鍵 `u32` → 64 ビットの値（0 は値なし）のロックの無い表 | 層の付け替えで `clear_layer` が全部捨てる | `scaling`・`currentmonitor.dpi`（`ScopeScaleSource`・4 つの表） |

- `PullSource` の約束: 「窓を持つスレッドやほかのスレッドの返事を待たず、遅れもしない読み取りだけ」。ファイルの読みや UI スレッドへの問い合わせは読み手の中でできない。
- 形は選択子を `(*)` に寄せた正準の文字（`PullShape::of`）。名前は `parse_dotted` が小文字に畳む＝要件 1.3 は口が既に満たす。
- `scope_selector`（`ghost_session_scope_rect.rs`）が `scope(N)` の選択子を `Index`／`Negative`／書式の誤り（`None`）に分ける。前ゼロ（`scope(00)`）が `ByIndex(0)` になるかは `parse_dotted` の数の読みに依る（要確認・テストで固定すべき点）。
- 読み手の登録は `rewire_runtime_consumers`（`ghost_session_runtime.rs`）が実行系ごとに行う。`ScopeScaleCells` は `RuntimeWiring::scope_scale_table()` の複製として引数で渡る（呼び手は `ghost_session.rs` の起動と `rebuild_runtime_in_place` の 2 か所）。
- 値なしの答え: MCP は `NG:Cannot find such property name.`（`crates/areka/src/mcp/get_property.rs`）、ゴーストの `\![get,property]` は `PropGetCueSink`（`crates/areka-ghost/src/prop_get_sink.rs`）が同じ `resolve_dotted_str` で引く＝要件 1.2・2.7 は同じ読み口を通せば自然に揃う。

### 3.2 値の元（どこに在り、どのスレッドか）

| 値 | 一次情報源 | スレッド | 補足 |
|---|---|---|---|
| 窓の位置（`x`・`y`） | OS（`os_window_rect`・物理の画素・DPI の扱いを v2 にして読む） | どこからでも | `rect` と同じ表・同じ読み取りで 1・2 番目の数 |
| バルーンの窓を持つスコープ | `GhostWindows::scopes`・`balloon_window`（`areka-placement`）→ `ScopeWindowTable` | 表は `Arc<RwLock>` | 台本で足したスコープも `GhostWindows` に入り、表は変わり目で組み直る |
| 今の面の番号 | `RuntimeWiring::balloon_faces` | UI（NonSend） | 書き手は `select_balloon_face` だけ。装着は常に面 0（`attach.rs` の `select_balloon_face(…, 0, FaceCause::Attach)`） |
| 今の面の定義（`validrect`・`origin`・`font.*`・`vertical`・`writing_mode`） | `RuntimeWiring::balloon_models`（面の設定ファイルを重ねた `BalloonModel`） | UI | 面の定義が無い番号は面 0 の定義へ落ちる（`ScopeBalloonDefinitions::for_face`）が、`balloon_faces` には頼まれた番号が入る |
| 書き始めの点・書ける範囲 | `TextRegion::resolve(model, image_size, mode)`（純粋・image px の `f32`・`left/top/right/bottom/start` の公開の取り出し口あり） | 純粋 | `image_size` は面の原寸＝`presenter.text_slot_view(target)` の `surface_size`（UI）。範囲外の `origin` は書き始めの角へ落とす（`areka-P0-balloon-origin-outside-validrect` の決め）が既に入っている |
| 書字方向 | `WritingDirectionDecision::resolve(model)`・`vertical_property_value()`（純粋・どこからも呼ばれていない） | 純粋 | 文字の層の実際の向きは `ResolvedBalloonText::resolve_with_background` の中の `WritingMode::resolve(model)` |
| 行送り | `TextLayerConfig::line_pitch(font_height) = font_height + line_gap`（`line_gap` 既定 2・設定値で、バルーン定義の鍵ではない） | 純粋 | 行の矩形の丈はその行の字の em の最大（`layout.rs` の「行矩形の規約」）。あふれの判定は「最新行の遠端 > 範囲の境」（`LayoutEngine::visible_window_scaled`）、横書きはインクのはみ出しでさらに 1 行送ることがある（`slide_ink_inside`） |
| 半角 1 字の幅 | 無い。DirectWrite の測り（`draw_metrics.rs` の `measure_font_metrics`・`cluster_metrics` は `pub(crate)`）と顔の選び（`FontCatalog::pick`）は emo-text の COM 層＝UI スレッド専有 | UI | `IsMonospacedFont` の束縛は `areka-emo-text/src/bindings*.rs` に在る |
| 面の画像の数 | `resolve_balloon_faces(dir, scope)` の戻り `Vec<ResolvedFace>`（読み込みの時だけ・面 ID の昇順） | 読み込み | `ScopeBalloonDefinitions` は「自分の設定ファイルを持つ面」しか持たないので数には使えない。戻りの長さは今どこにも残らない |
| 背景の色 | `BalloonScopeAssets::background_color`＝面 0 の焼いた画像の原点の画素（`balloon_background::face_origin_color`・取れなければ白） | 読み込み | スコープごと・面ごとではない。バルーンの切り替えで焼き直る（`frame/switch.rs`）。アトラスの頁のバイトは CPU 側に在り、全画素を数えることはできる（α トリム済み・premultiplied BGRA） |
| バルーンの名前・作者・フォルダ | `GhostSeatCurrent(CurrentGhost)` の `balloon: BalloonDecision { route, dir, folder }`（`hooks::set_current_balloon` がバルーンの切り替えで書き換える）・descript は `areka_ghost::catalog` の `Identity`（folder・name・craftman・craftmanw・id・readme・has_thumbnail の 7 項目・「7 項目以外は足さない」）と `catalog::homeurl(dir)`・`descript_name(dir)` | UI の World／ファイル | `craftmanurl` を読む口は無い。ファイルの読みは読み手の中でできないので、起動とバルーンの切り替えの時に写す形が要る |

### 3.3 面・バルーン・ゴーストの変わり目（値を押し直す契機）

- **面の切り替え**: drain の後の `after_drain` → `select_balloon_face(…, FaceChange)`（presenter の今の面が覚えた面と違う scope だけ）。`\b[-1]` は面の番号を変えない（`current_surface_id` が `None` で拾われない）。
- **バルーンの切り替え**: `frame/switch.rs` のバルーンの後始末が新しい束を入れて `select_balloon_face(…, BalloonSwitch)`、続けて `set_current_balloon`（`BalloonDecision` の書き換え）。読み直しの道（`reload_skin_applied`）は `set_current_balloon` を通らない。
- **スコープの足し外し**: 足すのは `attach_scope` → `select_balloon_face(…, Attach)`。外すのは `scope_add.rs` の外す処理が `balloon_models`・`balloon_definitions`・`balloon_faces`・`scope_scale.forget(scope)` ほかを消す。
- **ゴーストの切り替え・読み直し**: `RuntimeWiring` が作り直され、`rewire_runtime_consumers` が読み手を登録し直す。SHIORI だけの読み直しは `RuntimeWiring` を保ち、`scope_scale_table()` を引き継ぐ。
- 書き手 `select_balloon_face` は文字の層の作り直しを呼ばず、同じフレームの後段の文字層スケール相（`scale_text.rs`・`text-reveal-fade` の持ち場）が `balloon_models[scope]` で再追従する。

### 3.4 C39 の並走の約束とファイル

- 本 spec の触るファイル（roadmap の C39 の②）: `crates/areka-sylphya/src/vocab/dotted.rs`・`crates/areka-session/src/` の `ghost_session_runtime.rs`・`shell_balloon_switch.rs`・`ghost_session.rs`・`ghost_session_scope_rect.rs`・`lib.rs`＋新しい読み手のファイル・`crates/areka/src/mcp/get_property_tests.rs`。
- 約束: emo-text の actor（`actor_box.rs`・`actor_present.rs`）を直に読まない・`areka-session` にクレートの依存を足さない（読むなら `areka-runtime` を通す）・`Cargo.toml`／`Cargo.lock` を触らない・emo-text に新しいソースファイルを足す席は `text-reveal-fade`。
- `text-reveal-fade` の持ち場: emo-text の `state.rs`・`actor.rs`・`actor_box.rs`・`actor_present.rs`・`actor_frame_whole.rs`・`viewbox_*.rs`・`lib.rs`、`areka-runtime/src/frame/scale_text.rs`・`consumer_ledger.rs`、`areka-parsers/src/balloon/{model,parse}.rs`。`defaultx-canon` は `areka-runtime/src/frame/drain_resnap.rs`。
- **②の一覧に `areka-runtime` のファイルは無い。** 面に依る値を押すなら `areka-runtime` の `frame/balloon_face.rs`（120 行）・`frame/wiring.rs`（399 行）・`frame/scope_add.rs`（618 行）・新しいファイル（例 `scope_balloon_props.rs`）に触る。これらは C39 のほかの 5 本の一覧に無い（重なり 0）が、②の一覧を広げることになるので roadmap の照らし直しが要る。`char_width` を emo-text で測るなら emo-text の `draw_metrics.rs` か `draw.rs`（どちらも①の一覧に無い）への公開の関数の追加になる（新しいファイルは足せない）。
- `areka-session/Cargo.toml` の通常の依存: `areka-runtime`・`areka-parsers`・`areka-ghost`・`areka-placement`・`areka-sylphya` ほか（`areka-emo-text` はテストの依存だけ）。

## 4. 要件と資産の対応

凡例: **在る**＝そのまま使える／**欠**＝足す必要あり／**不明**＝要調査／**制約**＝約束や既存の決まりで縛られる。

| 要件 | 項目 | 載せられる口と値の元 | 状態 |
|---|---|---|---|
| 1.1〜1.3・1.5 | 17 項目の読み・大小・10 進 | 口は在る・大小は `parse_dotted`・数の書式は読み手が `to_string` | 在る（読み手は欠） |
| 1.4 | 書き込みの扱い | `currentghost` はルート枝ゆえ `NotSettable`（受理＋警告＋非反映）が既定 | 在る |
| 1.6 | 外の名前の答えを変えない | `rect`・`scaling` は別の形。登録の形が重ならなければ変わらない | 在る（テストで固定） |
| 2.1・2.2 | バルーンの窓を持つスコープ・持たなければ値なし | `ScopeWindowTable` の `balloon` の印（`rect` の `RectTarget::Balloon` と同じ） | 在る |
| 2.3・2.4 | 負・数でない・空・前ゼロ | `scope_selector` | 在る（前ゼロは不明＝テストで確かめる） |
| 2.5 | 出ていないバルーンも答える | `rect` は可視を見ない。面に依る値は装着で行ができるので可視に依らない | 在る |
| 2.6 | 定義がまだ当たっていない | 表に行が無い＝値なし（`ScopeScaleCells` と同じ） | 欠（表を作る） |
| 3.1〜3.4 | `x`・`y` | `ScopeRectSource` の表と `os_window_rect` | 在る（読み手の腕を足す） |
| 4.1〜4.7 | `validwidth`・`validheight`・各 `.initial`・`basepos.*` | `TextRegion::resolve` の `left/top/right/bottom/start`（image px・`f32`）＋面の原寸 | 欠（写して押す所・整数への丸め方） |
| 4.6 | 単位 | `TextRegion` は image px。拡大率をかけた物理の画素にするなら `ScopeScaleCells` の倍率をかける | 不明（要調査（SSP）） |
| 5.1〜5.4 | `lines`・`lines.initial` | 式の部品（`line_pitch`・行の丈＝em・あふれの判定）は在るが、行数を数える関数は無い | 欠・不明（横書きのインクの寄せ・`\_l`・比率つき改行・行ごとに字の大きさが違うときの扱い） |
| 5.5 | `char_width` | 無い。DirectWrite の測りと等幅の判定が要る | 欠（UI スレッドで測って押す・emo-text に公開の口） |
| 6.1〜6.4 | `vertical` | `WritingDirectionDecision::vertical_property_value`（唯一の記述点）を今の面の定義で呼ぶ | 欠（呼び出しと押す所） |
| 6.5 | 会話中に変えない | **今のコードは面の切り替えで定義全体を差し替え、書字方向も解き直す道がある** | 制約・不明（4 節の後の「食い違い」） |
| 7.1 | `num` | `balloon_faces[scope]` | 欠（押す所） |
| 7.2 | `scope(ID).count` | `resolve_balloon_faces` の戻りの長さ（今は残らない） | 欠（読み込みで数を残す） |
| 7.3 | `background.color` | 面 0 の原点の画素（スコープごと）。最も多い色は無い | 欠・不明（決め方は疑問 2） |
| 7.4 | `balloon.count` | `ScopeWindowTable` のバルーンの印の数、またはインストールされたバルーンの数（`catalog_roots::list_balloons`） | 欠・不明（意味は疑問 3） |
| 7.5〜7.7 | `balloon.汎用プロパティ名` | `BalloonDecision.dir`／`folder`・`Identity`（name・craftmanw）・`catalog::homeurl`。`craftmanurl` の口は無い。名前ごとに 1 形を登録（ワイルドカードは名前の位置に使えない）。登録しない名前は自然に値なし | 欠（起動とバルーンの切り替えで写す表・`craftmanurl` の読み） |
| 8.1〜8.4 | 変わり目の新しさ | 書き手が 1 つ（`select_balloon_face`）・スコープを外す処理・`RuntimeWiring` の作り直し・`rewire_runtime_consumers` | 在る（押す所を足す） |
| 8.5 | 描画スレッドを待たない | `PullSource`／`FastHome` の約束どおり。UI スレッドが押した表を読むだけ | 在る |
| 8.6 | 拡大率だけ変わっても値を変えない | image px なら自然に満たす | 在る（単位の決めに依る） |
| 9.1 | 台帳の 17 行 | `status`・`note` の「実装:」「テスト:」と、コードの `// ukadoc:` の URL（`ukadoc-survey` の `ImplementedWithoutEvidence` の検査） | 欠 |
| 9.2・9.3 | 持ち主の付け替え（34＋4＋4） | 台帳を tomllib で数えて 59 行を確かめた（下の 6 節） | 欠 |
| 9.4・9.7 | 8 節の書き直し・箱の登記 | 「`currentghost.balloon.scope(ID).vertical` の導出規則と 2 つの穴」「同族プロパティ…の意味論」の 2 行が「未実装（語彙記録）」 | 欠 |
| 9.5 | 古い説明 | `vocab/dotted.rs` の `DOTTED_ROOTS` の文書のコメントが「M1 実導出は `baseware` のみ」のまま（モジュールの頭は直っている） | 欠 |
| 9.6 | `GENERIC_PROP_NAMES` に足さない | 今 17 名・件数の檻（`generic_prop_names_match_exactly`・`zorder_property_deferral_tests.rs` ほか） | 在る（足さないなら触らない） |
| 10.1〜10.6 | 決定論のテスト | 前例 `ghost_session_scope_rect_tests.rs`・`ghost_session_scope_scale_tests.rs`・`crates/areka/src/mcp/get_property_tests.rs` の `mod scope_rect`・`areka-runtime` の `frame/balloon_face_tests.rs`・`scope_remove_tests.rs` | 在る（足す） |

### 食い違い・古い記述（要件と文書の側）

1. **書字方向の「起動時に 1 回」**: `balloon-vertical-canon` の要件 9.2 は「面 0 の上書き層のみを起動時に一度解決」を前提にした。今は `load_scope_balloon_definitions` が面ごとに設定ファイルを重ね、`select_balloon_face` がその面のモデルを `balloon_models[scope]` へ入れ、文字の層の再追従（`TextLayerRuntime::refresh_actor_binding` の比べは `ResolveInputs` の `model` 全体）が `resolve_with_background` → `WritingMode::resolve` で解き直す。8 節の `\b[ID]` と `windowposition` の行も「その面の設定ファイルを descript.txt に重ねてバルーンの定義を作り直し（すべての鍵）」と書く。したがって `balloons2s.txt` が `vertical,1` を書いたバルーンでは、`\b[2]` で表示が縦書きへ変わる道がある（決定論のテストは見当たらない）。8 節の「会話中の書字方向切替」の行（「起動時に一度確定・既存挙動のまま」）と要件の実物の点 4・6.5 はこの道を考えていない。
2. **台帳の `転記元`**: `currentghost.balloon.scope(ID).vertical` ほかの行の `転記元: doc/COMPAT_ARCHITECTURE.md:184` は今の行の位置と合わない（該当の行は 209・210 行目あたり）。書き直すときに直す。
3. **`currentghost-property-others` の brief の数**: 「`balloon` 以外の 41 行を本 spec へ直す」は 64 行の時の数。今は 59 行で、本 spec 以外の分は 38 行（34＋`currentmonitor` の 4）＋`balloon.mousecursor.*` の 4。「`balloon` 以外」の字面だと `balloon.mousecursor.*` が入らない。
4. **`vertical_property_value` の `// TODO:`**: 「照会できるようにする」の TODO コメントは本 spec の着地で外す対象（コメントの規則上も TODO の残しは要らない）。

## 5. 実装の選択肢

### 案 A: `areka-session` だけで答える（足す所を最小に）

- `ghost_session_scope_rect.rs` の読み手に `x`・`y`（と `balloon.count` をバルーンの印の数とするならそれも）の腕を足す。`balloon.汎用` は `rewire_runtime_consumers` と `set_current_balloon` の後で `BalloonDecision` と descript から写した表を読む新しい読み手。
- 面に依る値（13 項目）は答えられない＝`RuntimeWiring` は UI スレッドの NonSend で、読み手から触れない。
- ✅ `areka-runtime` に触らない（C39 の②の一覧の中に収まる）。❌ 17 項目のうち多くが値なしのまま＝要件を満たさない。単独の案としては成り立たず、案 C の一部として使う。

### 案 B: `areka-runtime` が押す表（`scaling` の形）に全部を載せる

- `areka-runtime` に `ScopeScaleCells` と並ぶ新しい表（例 `scope_balloon_props.rs`・スコープ → 面に依る値の束）を足し、`RuntimeWiring` の欄に持つ。書き手は `select_balloon_face`（今の定義の唯一の書き手）で、そこで `TextRegion::resolve`（原寸は `presenter.text_slot_view(balloon_target(scope))`）・`WritingDirectionDecision::resolve`・面の番号・面の数・背景の色を写す。外すときは `scope_add.rs` の外す処理で `forget`。`areka-session` は新しい読み手のファイル（例 `ghost_session_balloon_props.rs`）で形を登録し、`rewire_runtime_consumers` に表を渡す（`scope_scale_table()` と同じ）。
- 表の形は 2 つの道がある:
  - **B-1 速い住み場所**: 量ごとに `FastTable`（`basepos.x` などは整数、`background.color` は 24 ビット、`vertical` は 0/1 を 0 以外の 64 ビットへ写す）。番人を通らない。`ScopeScaleCells` と同じで、層の付け替えで `clear` される。
  - **B-2 プル＋`Arc<RwLock<BTreeMap<u32, 束>>>`**: `ScopeWindowTable` と同じ形。束を 1 回で写せて項目どうしが同じ時点に揃う。読みは番人を 1 回通る。
- `char_width` は UI スレッドで DirectWrite を測る必要があり、`select_balloon_face` の中でフォントの顔を選んで測る（emo-text の `draw_metrics.rs` などに公開の関数を足す・`FontCatalog` は `TextLayerRuntime` が持つので `TextLayerRuntime` への公開の口も要る見込み＝`actor.rs` は `text-reveal-fade` の持ち場なので、置き場は `actor_attach.rs`／`actor_decoration.rs` などに限られる）。
- `lines` は `TextRegion`・`ResolvedFont::height`・`TextLayerConfig::line_pitch` から純粋に数える関数を新しく作る（置き場は emo-text の純粋層か `areka-runtime`）。
- ✅ 書き手が 1 つなので変わり目の取りこぼしが起きにくい・前例どおり・`areka-session` の依存は増えない。❌ C39 の②の一覧に無い `areka-runtime` のファイルに触る・値を「文字の層とは別に」解くので、文字の層が繋がっていない間（`unconnected_text`）や借りられない間（`text_layer_free` が偽）に表示と食い違う余地。

### 案 C: 組み合わせ（窓の値は窓の表、定義の値は `areka-runtime` の表、名前の値は `areka-session` の表）

- `x`・`y`・`balloon.count` → 案 A（`ScopeRectSource` の表と OS）。
- `num`・`count`・`valid*`・`basepos.*`・`lines*`・`vertical`・`background.color`・`char_width` → 案 B の表。
- `balloon.汎用` → `areka-session` の表（起動の `rewire_runtime_consumers`・バルーンの切り替えの `set_current_balloon` の後・読み直しで写す。descript の読みは写す時に 1 回）。
- 面に依る値の「元」にもう 1 つの選び方がある:
  - **C-1 定義から解き直す**: `select_balloon_face` で、文字の層と同じ純粋関数（`TextRegion::resolve`・`WritingMode::resolve`）を同じ入力で呼ぶ。要件 6.3 の「唯一の記述点」を使う形。
  - **C-2 文字の層が実際に解いた値を読む**: 文字の層が覚えている `ResolvedBalloonText`（`layout_input`）を読み出す口を emo-text に足し、文字の相の後に表へ写す。「実際に適用されている」に最も忠実だが、emo-text の actor の系統に口が要り、写す相を `scale_text.rs`（`text-reveal-fade` の持ち場）の外に置く必要がある。
- ✅ 各値をその一次情報源の近くで取る（記憶「値の出し方は一次情報源から」と合う）・案 B の欠点のうち名前の値のファイル読みを UI フレームの外へ出せる。❌ 表が 3 つになる（読み手のファイルも分かれる）。

## 6. 網羅台帳と 8 節

- 台帳 `doc/ukadoc-coverage/ledger/property.toml` で `owner = "currentghost-property-tree"` の行は **59**（tomllib で数えた・`grep -c` の 63 は note の中の名前を数えた分を含む）。
  - 本 spec の 17 行: `background.color`・`basepos.x/y`・`char_width`・`count`・`num`・`x`・`y`・`balloon.count`・`balloon.汎用` が `vocabulary-only`、`lines`・`lines.initial`・`validheight*`・`validwidth*`・`vertical` の 7 行が `degraded`。
  - `currentghost.balloon.mousecursor`・`.arrow`・`.text`・`.wait` の 4 行（A10）。
  - `currentghost-property-others` の分 34 行（`currentghost.汎用`・`mousecursor.*` 6・`scope.count`・`scope(ID).*` 9・`seriko.*` 12・`shelllist.*` 4・`status`）と `scope-currentmonitor-property` の分 4 行（`currentmonitor.bpp/primary/rect/work`）。
- `implemented` の行の形の前例は `currentghost.balloon.scope(ID).rect`（`note` に「実装:」「テスト:」・コードの定義行に `// ukadoc:` の URL）。`ukadoc-survey` の検査は証拠の無い `implemented` を `ImplementedWithoutEvidence` で落とす。
- 8 節で書き直す行: 「プロパティ `currentghost.balloon.scope(ID).vertical` の導出規則と 2 つの穴」「同族プロパティ `validwidth`／`validheight`／`lines` の意味論」（どちらも「未実装（語彙記録）」）。「会話中の書字方向切替」の行は 4 節の食い違い 1 の扱い次第で書き直しの対象になる。`scaling` の行（「【正典から離れる】`scaling` はその窓…」）が単位の決めの前例として近い。

## 7. 規模と危険

- **規模 M**（10〜13 タスクの見込みは妥当）: 表 1〜3 つ・読み手 1〜3 ファイル・押す所 3 か所（面の書き手・スコープを外す処理・結線）・`lines` と `char_width` の新しい計算・台帳 59 行・8 節・テスト。
- **危険 中**: 口と変わり目は前例どおりで低い。中にするのは ⑴ `lines` が表示の改行と食い違わない式（横書きのインクの寄せ・行ごとの字の大きさ・比率つき改行の扱い）⑵ `char_width` の DirectWrite の測りを UI スレッドのどこで行うか（emo-text の新しい公開の口・置けるファイルが C39 で限られる）⑶ `areka-runtime` のファイルが②の一覧の外 ⑷ 書字方向の「起動時に 1 回」の前提の崩れ。

## 8. 設計への申し送り

### 決めが要ること（要件ディスカッションと設計の議題）

1. 面に依る値の表の持ち主と置き場（案 B／C）と、C39 の②の触るファイルに `areka-runtime` の `frame/balloon_face.rs`・`frame/wiring.rs`・`frame/scope_add.rs`＋新しいファイルを足すこと（roadmap の照らし直し）。
2. 速い住み場所（B-1）かプル＋鍵つきの表（B-2）か。項目ごとに分けるか、束ごとに 1 つの形にするか。
3. 面に依る値を「定義から解き直す」（C-1）か「文字の層が解いた値を読む」（C-2）か。文字の層が繋がっていない間の答え（値なしか、定義からの値か）。
4. 書字方向が面の切り替えで変わり得る今のコードを、要件 6.5 と 8 節の「会話中の書字方向切替」の行とどう合わせるか（`vertical` は表示に実際に適用されている向きに追従させるか、起動時の向きに固定する仕組みを足すか、面ごとの `vertical` を表示の側で無視するか＝最後の 2 つは表示の挙動を変えるので本 spec の範囲を越える）。
5. 長さと点の単位（image px か物理の画素か）と、`TextRegion` の `f32` を整数にする丸め方（切り捨て・四捨五入）。
6. `lines` の式（`n = floor((L − h) / pitch) + 1` の形か、`floor(L / pitch)` か・横書きのインクの寄せを数に入れるか）と、`lines.initial` の基準（`start` からの長さ）。
7. `char_width` の測り方（等幅の判定に `IsMonospacedFont` を使うか・`A`〜`Z` の平均を DirectWrite の送り幅で取るか）・測る場所（UI スレッドの面の書き手か、文字の層の解決か）・丸め。
8. `scope(ID).count` の数（読み込みの `resolve_balloon_faces` の戻りの長さを残すか・面 ID の最大＋1 か）と、`num` が面の定義の無い番号を指すときの答え（頼まれた番号か、定義の落ちた面 0 か）。
9. `background.color` の決め方（今の面 0 の原点の画素のまま返して 8 節に登記するか、面ごとに最も多い色を読み込みの時に CPU で数えるか＝記憶「描画・当たり判定の絵は GPU が前提」は読み込みの解析には直に当たらないが、確かめが要る）。
10. `balloon.count` の意味（バルーンの窓を持つスコープの数か、インストールされたバルーンの数か）。
11. `balloon.汎用` で答える名前の範囲と、`craftmanurl` の読み（`Identity` は「7 項目以外は足さない」＝`catalog::homeurl` と同じく別の関数で読むか）・`path` の形。
12. 台帳の持ち主の付け替え（38＋4 行）を本 spec で今するか、各 spec の着地に任せるか。`balloon.mousecursor.*` の持ち主。
13. 同じ台本の中で `\b[ID]` の直後に読んだときの新しさを保証するか（下の疑問 6 の事実）。

### 要調査

- **SSP で測る**（記憶「意味論は ukadoc から・読めない点は SSP の MCP で測る」）: 拡大率 150% での `validwidth`・`basepos.x`・`char_width` の単位、`background.color` の決め方、`balloon.count`・`scope(ID).count`・`num` の数え方（`\b[2]` の後・3 人目以降）、`lines` の数（行間と最後の行）、`char_width` の丸め、`balloon.path` の形、出ていないバルーンの答え。
- **コードで確かめる**: `parse_dotted` が `scope(00)` を `ByIndex(0)` にするか／面ごとの設定ファイルが違う `vertical` を書いたときの表示の向きの決定論のテスト／`text_slot_view` の原寸が `select_balloon_face` の時点で新しい面の原寸になっているか（drain の後なので新しい面のはず）／`unconnected_text` の scope で `balloon_models` に行があるか。

## 9. 要件の疑問ごとの今のコードの事実

| # | 疑問 | 今のコードの事実 |
|---|---|---|
| 1 | 値の単位 | `TextRegion` の値は全部 image px（`f32`）＝作者の書いた数の単位。物理の画素への写しは `ScaleContract` の 1 点だけ。`rect`・`x`・`y` の系は物理の画素（`os_window_rect`）。`scaling` の行は 8 節で「その窓の」倍率として登記済み。SSP の答えは未測。 |
| 2 | `background.color` | 今ある背景の色はスコープごとに面 0 の焼いた画像の原点の画素（`BalloonScopeAssets::background_color`・取れなければ白）で、無効表示の色の混色の相手にだけ使う。面ごとの色も「最も多い色」も無い。アトラスの頁のバイト（premultiplied BGRA・α トリム済み）は CPU 側で読める。 |
| 3 | `balloon.count` の意味 | 数える元は 2 つある: バルーンの窓を持つスコープ（`GhostWindows`／`ScopeWindowTable`）と、インストールされたバルーン（`areka_ghost::catalog_roots::list_balloons`）。ゴーストが使うバルーンは席ごとに 1 つ（`BalloonDecision`）で、スコープごとに系列（`balloons*`／`balloonk*`）が分かれる。 |
| 4 | `num` と `count` の数え方 | `\b[ID]` の数はそのまま面 ID（`areka-seriko/src/resolve.rs` の `resolve_balloon_key`・偶数奇数の写しは無い・`-1` は隠す・名前の形は箱へ）。スコープごとの系列の違いは接頭辞の連鎖（`ResolvedFace::prefix`・`tier`）で吸収され、面 ID は共通。面の画像の数は読み込みの時の `resolve_balloon_faces` の戻りにしか無い。 |
| 5 | 出ていない・定義が当たる前 | `rect` は可視を見ない（窓の印が在れば答える）。面に依る値は装着（`select_balloon_face(…, 0, Attach)`）で初めて行ができ、`\b[-1]` は面の番号を変えない。装着の前は `balloon_models` に行が無い。 |
| 6 | 同じ台本の中での新しさ | `\![get,property]` は台本のスレッドで cue が流れた時に `PropGetCueSink` が読む。`\b[ID]` は seriko → 表示の指令 → UI の drain → `select_balloon_face` と次のフレームで効く。同じ台本の直後の読みが新しい面を見る同期は無い（`scaling` も同じ扱い）。 |
| 7 | `lines` の細部 | 行送り＝`font_height + line_gap`（`line_gap` は `TextLayerConfig` の設定値・既定 2・バルーン定義の鍵ではない）。行の矩形の丈はその行の字の em の最大。あふれは「最新行の遠端 > 範囲の境」（ちょうどは超えていない）。横書きは最下行のインクのはみ出しで窓を寄せ、寄せきれなければ 1 行先へ送る。行数を返す関数は無い。 |
| 8 | `char_width` の丸め | どこでも数えていない。DirectWrite の測りは emo-text の COM 層（`measure_font_metrics`・`cluster_metrics` は `pub(crate)`）、等幅の判定の束縛（`IsMonospacedFont`）は在る。字の高さは `ResolvedFont::height`（image px・`f32`）。 |
| 9 | 汎用プロパティ名の範囲と `path` | `Identity` は folder・name・craftman・craftmanw・id・readme・has_thumbnail の 7 項目（`craftmanurl`・`homeurl` は無い・`homeurl` は `catalog::homeurl(dir)` で読める・`craftmanurl` の読みは無い）。`path` の前例は `OnBalloonChange` の Reference1 の `skin_ref_path`（`std::path::absolute` の表示・末尾の区切り無し）。 |
| 10 | `balloon.mousecursor.*` の持ち主 | 台帳では本 spec の持ち主（A10・`vocabulary-only`）。`currentghost-property-others` の brief は範囲を「`balloon.scope(ID).*`・`balloon.汎用`・`balloon.count` 以外」と書くので字面では向こうに入るが、同 brief の「`balloon` 以外の 41 行」という数の書き方では入らない。 |
| 11 | 古い持ち主の付け替え | 59 行のうち 38 行は他の spec の分（34＋4）。`currentghost-property-others` の brief は「着地時に持ち主を本 spec へ直す」、本 spec の brief の 11-19 の追記は `scope-currentmonitor-property` が「着手のときに付け替える」と書く。 |
| 12 | `GENERIC_PROP_NAMES` | 今 17 名で `vertical` などは無い。件数の檻は `generic_prop_names_match_exactly`（sylphya）と `crates/areka-placement/src/zorder_property_deferral_tests.rs` ほか。読み手の登録は語彙の表を見ないので、足さなくても読みは成り立つ。 |
| 13 | 書字方向が面ごとに違うバルーン | 面の切り替えで面の設定ファイルを重ねた定義全体が今の定義になり、文字の層は再追従でそのモデルから書字方向を解き直す（`ResolveInputs` の比べはモデル全体）。よって面ごとの `vertical` が違えば表示の向きが会話中に変わる道が今在る（4 節の食い違い 1・テストは無い）。`balloon-vertical-canon` の「起動時に 1 回」はこの変更の前の前提。 |

## 11. SSP の MCP での測り（2026-12-09・要件ディスカッションの前）

- 環境: SSP（`C:\wintools\ssp`）・ゴースト「窓際のぱすたさんDEBUG」・バルーン `pasta_tategaki-debug`（縦書き・`vertical,1`）・画面の拡大率 150%（`scope(0).scaling`＝`150,150`）。測り終えて `\-` で SSP を閉じた。
- バルーン定義: `origin` 431,4・`validrect` 0,0,436,450・`wordwrappoint.y` 404・`font.height` 20。
- 答え:

| 名前 | SSP の答え | 読み |
|---|---|---|
| `currentghost.balloon.count` | 値なし（`NG:Cannot find such property name.`） | SSP は実装していない |
| `currentghost.balloon.name`／`craftmanw` | descript の値 | — |
| `currentghost.balloon.path` | `C:\…\pasta_tategaki-debug\` | 絶対パス・末尾に `\` |
| `currentghost.balloon.homeurl` | 空の文字列（成功） | descript に無い名前でも値なしにしない |
| `scope(0).num`／`scope(1).num` | `0`／`4294967295` | 相方はまだバルーンを出していない＝-1 を符号なしで出した |
| `scope(0).count`／`scope(1).count` | `1`／`1` | 面の画像は各 1 |
| `scope(2).num`・`scope(5).num` | 値なし | スコープが無ければ値なし |
| `scope(00).num` | `0` | 前ゼロは外す |
| `validwidth`／`validwidth.initial` | `436`／`432` | 画像の画素（窓は 654＝436×1.5）＝拡大率をかけない。`.initial`＝`basepos.x`＋1 |
| `validheight`／`validheight.initial` | `400`／`446` | `validheight` は `wordwrappoint.y`−`basepos.y`、`.initial` は `validrect.bottom`−`basepos.y`＝`.initial` の方が大きい |
| `lines`／`lines.initial` | `19`／`19` | — |
| `basepos.x`／`.y` | `431`／`4` | `origin` のまま |
| `char_width` | `13` | 整数 |
| `background.color` | `254,254,254` | 決め方は読めない |
| `vertical`（scope 0・1） | `1`／`1` | — |
| `x`／`rect` | `-2520`／`-2520,935,-1866,1610` | `x` は `rect` の 1 つ目と同じ・物理の画素 |

## 10. 次の段

- 要件ディスカッション（`/kiro-requirements-discussion currentghost-property-tree`）で 8 節の決めの 1〜13 と 9 節の疑問を扱う。SSP で決まる点は議題の前に SSP の MCP で測る。
- その後 `/kiro-design currentghost-property-tree`。

## 12. 設計の段の調べと決め（2026-12-09・`/kiro-design`）

> 実物の確認は本ブランチ（main `b0c2b6df6` の上の `44bc27081`）。調べの型は「拡張」（軽い調べ＝今ある口・今ある前例に載せる）。外のクレートも新しい依存も無い。使ったスキルは `kiro-spec-design` とその決まり（`design-principles`・`design-discovery-light`・`design-synthesis`・`design-review-gate`）だけ。

### 12.1 要約

- **Feature**: `currentghost-property-tree`
- **Discovery Scope**: Extension
- **Key Findings**:
  - 合図は台本のスレッド 1 本が、届いた 1 つを登録順に全部の受け口へ同期で配ってから次へ進む（`CuePlayer::step`・`crates/dola/src/cue/runtime.rs`）。`\![get,property]` の受け口（`PropGetCueSink`）も同じスレッドで読む。したがって、`\b[ID]` の合図を台本のスレッドの受け口で見て「今の面」を書けば、次の合図の読みは必ず新しい面を見る。
  - 書ける範囲・書字方向・フォントは、面の定義と面の原寸から、文字の層と同じ一点の解決口 `ResolvedBalloonText::resolve`（公開・純粋）で解ける。面ごとの値は読み込みと装着の時に全部作っておける＝面の切り替えの時に作る必要が無い。
  - 表示は「在る面だけ出す・無い面の指令は表示を変えない」。seriko は頼まれた番号を覚え、バルーンの差し替えの後に出し直す（`actor_shell_arm.rs` の `rebased`）。装着の前に届いた指令は控えて装着の後に当てる（`scope_add.rs` の `route`）。台本の順の今の面の決まりは、この 3 つに揃える。
  - `BootAssets` に欄を足すと `crates/areka/src/runtime_tests/spine.rs`（idle-talk-growth の持ち場）の組み立てが変わる。面の事実は `BalloonScopeAssets` の欄で運ぶ。
  - `char_width` は emo-text に新しい公開の口を足さなくても測れる（`draw::DWriteMetrics::new` と `GlyphMetrics::advance` が公開済み）。

### 12.2 調べの記録

#### 同じ台本の中の順（要件 8.2）

- **Context**: `\b[ID]` は seriko → 表示の指令 → UI の drain → `select_balloon_face` と 1 フレーム後に効く。`\![get,property]` は台本のスレッドで合図が流れた時に読む。
- **Sources Consulted**: `crates/dola/src/cue/{sink,runtime}.rs`・`crates/areka-session/src/runtime_boot.rs`（`runtime_sinks`）・`crates/areka-ghost/src/{runtime,prop_get_sink}.rs`・`crates/areka-seriko/src/{actor,resolve,skin_facts,state,actor_shell_arm}.rs`・`crates/areka-runtime/src/{scope_cue,skin_facts_copy}.rs`・`crates/areka-runtime/src/frame/{balloon_face,switch,scope_add}.rs`・`crates/areka-emo-present/src/presenter/show.rs`。
- **Findings**:
  - `runtime_sinks` の受け口（名指し・seriko・文字・ほか）の後ろに、`areka-ghost` の起動が `PropSetCueSink`・`PropGetCueSink` ほかを足す。どの受け口も台本のスレッドで `emit` が呼ばれる。
  - seriko の受け口は「今のシェルとバルーンの事実」（`SkinFacts`・スコープ → 面 ID の集まり）を `Arc<RwLock>` で持ち、UI が装着と差し替えで書き、台本のスレッドが読む。「UI が静的な事実を写し、台本のスレッドが合図の時に読む」形の前例。
  - 表示の層は無い面の `ShowSurface` を `error!` で断り、表示と `current_surface_id` を変えない。全透明の面は隠す縮退で `current_surface_id` が `None` になる。
  - バルーンの切り替えは「頼む（seriko へ差し替えの依頼・事実の入れ替え）→ 置き換えの返信 → 後始末 `finish_balloon`」の段で進み、後始末は面の番号を保つ（`balloon_faces` の値で `select_balloon_face`）。
  - `resolve_balloon_key`（`\b` の鍵の読み）は `areka-seriko` の中だけの公開。文字の受け口は名前の形の判定に `areka_emo_compose::TextRoute::is_box_key` を使う。
- **Implications**: 今の面を「UI が書く値」から「台本のスレッドが書く番号＋先に作った面ごとの値」へ割れば 0 フレームで解ける。受け入れの条件（在る面だけ）は表の面の集まりで判定でき、切り替えと装着の時に頼まれた面を当て直せば表示と揃う。

#### 面ごとの値の元

- **Context**: 面を切り替える前に、全部の面の値を作れるか。
- **Sources Consulted**: `crates/areka-emo-text/src/{region,writing,layout,draw,draw_metrics,actor,actor_decoration,state}.rs`・`crates/areka-emo-present/src/{balloon,balloon_definitions}.rs`・`crates/areka-emo-compose/src/{lib,world}.rs`・`crates/areka-emo-atlas/src/table.rs`・`crates/areka-runtime/src/{assets,balloon_background}.rs`。
- **Findings**:
  - `TextRegion` は `left`・`top`・`right`・`bottom`・`start`・`wrap_threshold`・`inline_limit` を公開の取り出し口で返す（画像の画素・`f32`）。折り返しは `wrap_threshold` と `inline_limit` のどちらかを超えそうなら起きる。
  - `WritingMode::resolve` は `WritingDirectionDecision::resolve(model).mode()` を返すだけ＝`vertical_property_value` と文字の層の向きは同じ決定から出る。
  - 行送りは `TextLayerConfig::line_pitch`（`font_height + line_gap`・既定 2）。設定値は `wire_runtime` が `TextLayerConfig::default()` で作って文字の層へ渡しており、取り出し口は無い（`actor.rs` は text-reveal-fade の持ち場）。
  - あふれは「最新の行の遠い端 > 境」（ちょうどは超えていない）。スクロールの後の先頭の行は書き始めの点（`block_origin`＝`start`）に合わせる。横書きは最下行の字のインクの下がりで窓を寄せ、寄せきれなければ 1 行送る（`slide_ink_inside`）。
  - 面の原寸は表示の層が合成の計画の外形から取る。`EmoWorld::extent` は crate の中だけの公開だが、`Composer::plan` は公開で同じ外形を返す。
  - アトラスの頁は premultiplied BGRA のバイトを CPU 側に持つ。面の画像の配置は `AtlasTable::resolve(SetId(0), file_name)`。
  - `build_balloon_scopes` は起動・切り替えの背景の資産づくり・後から足すスコープの 3 つが通る 1 か所で、`faces`（`resolve_balloon_faces` の戻り）・`emo_world`・`atlas`・基層の宣言の読みがそろっている。
- **Implications**: 読み込みで数える事実（原寸・最も多い色・画像の数）を `build_balloon_scopes` で作り、UI の装着で定義と合わせて値の束にする。`char_width` だけが UI スレッドの DirectWrite を要る。

#### C39 の並走

- **Context**: ②の一覧に無いファイルへ触る。ほかの 5 本と重ならないか。
- **Sources Consulted**: `.kiro/steering/roadmap.md` の C39 の行・型の組み立ての所の検索（`BootAssets {`・`BalloonScopeAssets {`・`CueSinkSources {`・`SwapFinish::Balloon`）。
- **Findings**: `BootAssets {` は `crates/areka/src/runtime_tests/spine.rs`（⑤）に在る。`BalloonScopeAssets {` は `areka-input` の試験の支えと `areka-runtime`・`areka` の試験 5 ファイル、`CueSinkSources {` は `runtime_boot.rs`・`runtime_boot_tests.rs`・`runtime_tests/frame/switch_tests.rs`、`SwapFinish::Balloon` は `frame/scope_delta_tests.rs`。⑥ reactor-foundation は `areka-session` に台詞を足すファイルを名指ししていない。
- **Implications**: `BootAssets` は変えない。触るファイルの全部と重なりは `design.md` の「触るファイルの全部と C39 の照らし合わせ」。

### 12.3 比べた形

| 形 | 中身 | 強み | 弱み | 結論 |
|---|---|---|---|---|
| A: UI が「今の面の値」を表へ書く（8 節の案 B／C-1） | `select_balloon_face` が値を押す | 書き手 1 つ・前例どおり | `\b[ID]` の直後の読みが古い面を見る（8.2 を満たせない） | 採らない |
| B: 文字の層が解いた値を読む（8 節の C-2） | 文字の相の後に写す | 表示に最も忠実 | 1 フレーム遅れる・emo-text の actor 系（①の持ち場）に口が要る | 採らない |
| C: 面ごとの値を先に作り、台本のスレッドが今の面を書く（`areka-runtime` の 1 つの表） | 受け口 `BalloonFaceCueSink`＋`BalloonPropsTable` | 0 フレーム・読みは待たない・表と鍵が 1 つ | 面の番号が「表示」と「台本の順」の二本立てになる（決まりで揃える） | **採る** |
| D: seriko の受け口が今の面を持つ | `SerikoSink::emit` が事実の鍵の中で書く | 面が在るかの判定が seriko の本体と厳密に同じ順になる | 面の番号（seriko）と面ごとの値（runtime）が 2 つの表・`actor.rs` が 948 行・スコープを外した後の後始末を UI が seriko の表へ書くことになる | 採らない（未決の論点 1 に残す） |
| E: 読みの前に seriko と UI の済みを待つ | `settle` の形 | 表示と必ず同じ | 読みがほかのスレッドを待つ（8.6 に反する） | 採らない |

### 12.4 設計の決め

#### 決め: 今の面を「台本の順」と「表示」に分ける

- **Context**: 要件 8.2（直後の読みは新しい面）と 8.6（描画のスレッドを待たない）。
- **Alternatives Considered**: 12.3 の A・B・D・E。
- **Selected Approach**: 12.3 の C。`requested`（頼まれた面）と `selected`（採った面）をスコープごとに持ち、合図で `requested := id`・在れば `selected := id`、表の入れ替えで「`requested` → 前の `selected` → 0」のうち在る最初のものを採る。
- **Rationale**: 表示の側の 3 つの事実（在る面だけ出す・差し替えの後に頼まれた番号を出し直す・装着の前の指令を控える）に揃う最小の状態。UI は表示の面を写さないので、遅れて着いた古い表示の値が新しい台本の順の値を上書きしない。
- **Trade-offs**: 合図が UI まで流れ切るまで、プロパティは表示より先に進む（要件の求める向き）。切り替えの途中に出た `\b[ID]` は古いバルーンの面で判定し、着いた時に当て直す。
- **Follow-up**: 状態の移りの全部の行を純粋なテストで固定する。面が全透明で表示が隠れる縮退（`current_surface_id` が `None`）は事実から外すので、その面は採らない。

#### 決め: 口は 17 項目とも `register_pull`

- **Context**: 8 節の 2（速い住み場所かプルか）。
- **Selected Approach**: 全部 `register_pull`。値は変わる時点（装着・切り替え・合図）で表へ押し、読みは表を引く。
- **Rationale**: 面の番号と面ごとの値を同じ時点の組として読む必要がある・速い住み場所は層の付け替えで `clear` され、毎フレームの書き手が居ないと戻らない・鍵の表に 19 行を足さずに済む。

#### 決め: 面ごとの値は定義から解き直す（8 節の C-1）

- **Selected Approach**: `ResolvedBalloonText::resolve(model, 面の原寸)` を面ごとに呼ぶ。原寸は `Composer::plan` の外形。
- **Rationale**: 文字の層と同じ解決口・同じ入力なので、表示に効く値と構造の上で一致する。文字の層が繋がっていない間も値を答えられる（定義は装着で決まっている）。

#### 決め: 書ける範囲と `lines` の式

- **Selected Approach**: 行の中の軸の遠い端は `min(wrap_threshold, validrect の遠い辺)`。`lines`＝`floor((長さ − 字の高さ) / 行送り) + 1`（長さが字の高さより短ければ 0）。
- **Rationale**: 表示のあふれの判定（最新の行の遠い端 ≤ 境）と同じ数え方。SSP の測り（`validwidth` 436・字 20）で areka の行送り 22 を当てると 19 で、SSP の `lines` 19 と合う。
- **Follow-up**: 表示の側（`LayoutEngine`）と突き合わせるテストを境の前後 3 点で置く。字のインクの寄せは数に入れない（未決の論点 4）。

#### 決め: `background.color` は読み込みで CPU で数える

- **Selected Approach**: `build_balloon_scopes` で、面の画像の頁のバイトから α が 255 の画素の色を数える。
- **Rationale**: バイトは焼くために既に CPU 側に在る・読み込みで 1 回（要件 7.4 の決め）・切り替えは背景のスレッド。描画でも当たり判定でもない。無効表示の混色の相手（面 0 の原点の画素）は変えない。

#### 決め: `char_width` は今ある公開の口で測る

- **Selected Approach**: UI の装着で `DWriteMetrics::new`（横書きの書式）を作り `A`〜`Z` の送り幅を測る。全部同じなら字の高さの半分、違えば平均。
- **Rationale**: emo-text に新しい公開の口もファイルも足さない（①の席と約束を守る）。
- **Trade-offs**: 等幅の判定は DirectWrite の旗でなく測った値で行う（未決の論点 6）。

#### 決め: 名前の値は読み込みで読み、後始末で押す

- **Selected Approach**: `build_balloon_scopes` が `areka_ghost::catalog::balloon_descript_names` を 1 回呼び、`BalloonScopeAssets` の欄で運び、`install_scope_props` が表へ入れる。
- **Rationale**: 読み手の中でファイルを読まない・UI スレッドでも読まない・起動も切り替えも読み直しも同じ 1 本の道。`areka-session` の `hooks.rs`・`shell_balloon_switch.rs` に触らずに済む。

### 12.5 統合の見直し（一般化・作るか使うか・削る）

- **一般化**: 面に依る 13 項目は「面 ID → 値の束」の 1 つの問題として 1 つの表・1 つの読み手の型（量の列挙）にまとめた。`x`・`y` は `rect` の読み取りの部分として既存の読み手に載せた。
- **作るか使うか**: 書ける範囲・書字方向・フォント・行送り・字の測り・鍵の読み・descript の読み・読み手の口は、どれも今ある実装を呼ぶ。新しく書く計算は `far` の切り方・`.initial`・`fit_count`・`char_width` の分岐・最も多い色の数えだけ。
- **削ったもの**: 速い住み場所の表（19 個）・`keytable.rs` の行・emo-text の新しい公開の口・`BootAssets` と `BalloonAssets` の欄・`areka-session` の切り替えの口（`hooks.rs`）への手入れ・面の切り替えのたびの表の入れ直し。

### 12.6 危険と手当て

- 台本の順の今の面と表示の今の面が、切り替えや装着の境で食い違う — 表の入れ替えで頼まれた面を当て直す決まりと、状態の移りの全部の行のテスト。
- `lines` が表示と食い違う — 表示の側の数と突き合わせるテスト。インクの寄せは 8 節に登記。
- 読み込みの数えで起動が延びる — 実装の段で 1 回測る。面の画像を 1 回なめるだけに保つ。
- ②の一覧の外のファイルが多い — 触るファイルの全部を `design.md` の表に挙げ、重なりを行ごとに書いた。`BootAssets` は変えない。
- 型に欄を足すことで試験の支え 7 ファイルが追随する — 欄 1 つを足すだけに留める（既定値を持つ型にする）。

### 12.7 参照

- ukadoc（ライブ・2.8.83）: `https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html`
- `.kiro/specs/completed/sylphya-sqlite-kvs/design.md`（速い住み場所と KVS の口）
- `doc/COMPAT_ARCHITECTURE.md` 8 節（`.vertical`・`validwidth`／`validheight`／`lines`・会話中の書字方向切替・最下行の字の下の部分の行）
- `.kiro/steering/roadmap.md` の C39 の行

## 13. 設計ディスカッションの決めと根拠（2026-12-10・推奨案で一括承認）

検証（`design-validation.md`）はコードの読みで次を確かめた: 合図は 1 つずつ全部の受け口へ同期で配られる（`CuePlayer::step`・`StrictTap::emit`）・`PropGetCueSink` は台本のスレッドでその場で読む・使う口はどれも公開済みで新しい依存は要らない・ほかの 5 本が名指ししたファイルとの重なりは 0。

| # | 決め | 根拠 |
|---|---|---|
| 1 | バルーンの切り替えで `finish_balloon` が表の選んだ面で定義を選ぶ | 今の `finish_balloon` は古い `balloon_faces` の番号で定義を選び、seriko の出し直し（`ReplaceTarget { show }`）は頼まれた番号で絵を出すので、絵と定義が割れる場面がある。表を切り替えの時の面の権威にすれば、絵・定義・プロパティが揃う。触るのは `frame/switch.rs` だけ |
| 2 | `lines` は書き始めの点から数える（`lines.initial` と同じ） | 表示のスクロールの起点は書き始めの点（`LayoutEngine::block_origin`）。全体の長さで数えると、書き始めが端から 1 行ぶん以上離れた定義で表示より多く答え、要件 5.4 に反する |
| 3 | 触るファイルは設計の表の広さで進める | 面ごとの値の元は UI スレッドの実行系（`areka-runtime`）にしか無い。一覧は共有のメモのフォルダに置く |
| 4 | 起動の最初の台本から値が返る | 装着（最初の数フレーム）と起動の台本の順は未確認。実装の最初に試験で確かめ、足りなければ `wire_runtime` で先に入れる |
| 5 | `background.color` は α 255 が無い面だけ透明でない画素で数える | α つきの画像が原則の areka で、半透明のバルーンだけ答えが出ないのを避ける |
| 6 | `balloon.count` は飛び番でも窓を持つスコープの数 | 正典の「バルーンの数」の字面。番号の最大＋1 は数でなくなる |
| 7 | `char_width` の等幅は `A`〜`Z` の幅が全部同じか | 今ある公開の測りだけで済む。`IsMonospacedFont` は emo-text の新しい公開の口が要る |
| 8 | 縦書きの `validwidth.initial` は `basepos.x − 左端` | areka では 1 列目の右端が書き始めの点そのもの。SSP の ＋1 は端の画素を含めた数えと読める |

範囲の外に見つけたこと（完了の時に `/kiro-discovery` で起票する）: バルーンの切り替えの後、頼まれた面が新しいバルーンに無いと絵が出ない（`apply_replace` の show の失敗）。

実装の段で確かめること: 起動の順（決め 4）・読み込みで色を数える所要と装着のフォントの測りの所要・`Composer::plan` の外形が `TextSlotView::surface_size` と一致すること。
## 14. 起動の最初の台本と装着の順（2026-12-10・実装の最初の確かめ）

- **試験**: `crates/areka/src/mcp/get_property_tests.rs` の `mod balloon_boot`（最初の版は `first_boot_cue_flows_before_the_boot_scopes_are_installed`、3.3 の後に `first_boot_cue_reads_the_boot_scope_values_before_they_are_installed` へ仕上げた）。偽の SHIORI の足場（`switch_rig`）で A を起こし、UI のフレーム（`Update`）を 1 つも回さずに台詞の Tick だけを注入する。最初の合図で `BalloonLifecycleSink` が送る `TalkStarted` を席の `RuntimeWiring::lifecycle_rx` で受け、その時点の `balloon_definitions` の鍵を見る。
- **観測**: 席を据えた時も、最初の合図が流れた時も、起動のスコープ（0・1）の定義の束は入っていない（`[]`）。逆の順（`[0, 1]`）を書いた版は赤になった。
- **なぜそうなるか**: `wire_runtime` は手順 5 で実行系を起こし（`boot_runtime`・kanade と台本のスレッドがここで動き出す）、`RuntimeWiring` を組むのはその後の手順 6。装着（`run_attach_phase`→`balloon_definitions.insert`）は次の `Update` のフレームの相で、台本の側にそれを待つ門は無い。本番では台本は実の ticker で進むので、`OnBoot` の応答と最初のフレームのどちらが先かは競争で、装着が先に終わる保証は無い。
- **結論**: 装着は間に合わない（保証が無い）。3.3 は「`wire_runtime` が起動のスコープぶんを先に表へ入れる」道を取る。面の定義と事実は手順 1 の資産（`BalloonScopeAssets`）に在るので、実行系を起こす前に表へ入れられる。`char_width` は DirectWrite の測りが要るので装着の時に足し、それまでは値なし。
- **仕上げ（6.3）**: 同じ足場で、最初の合図が流れた時点（定義の束はまだ `[]`）に台本の読みがスコープ 0・1 の `validwidth`・`num`・`vertical` を `315,0,0`・`216,0,0` と返すことを固定した。

## 15. 読み込みで面の事実を数える所要（2026-12-10・実装の測り）

- **測り方**: `areka-runtime` のテストのバイナリ（`profile.dev`＝最適化なし）で、使い捨ての測りのテストを 1 回だけ走らせて消した。areka も窓も起こしていない。「組み立て」は `resolve_balloon_faces`＋`build_balloon_target_from_faces_with_limits`（WIC の復号と焼き込み）、「数え」は `collect_face_facts` だけの所要。
- **結果**（1 スコープあたり）:

| バルーン | スコープ | 面の数 | 画素の数 | 組み立て | 数え | 最も多い色 |
|---|---|---|---|---|---|---|
| emo2-kakukaku（emo2） | 0 | 1 | 89,600 | 20.4 ms | 5.8 ms | 255,255,255 |
| emo2-kakukaku（emo2） | 1 | 1 | 58,464 | 19.9 ms | 3.9 ms | 255,255,255 |
| pasta_tategaki（窓際のぱすたさん） | 0 | 1 | 196,200 | 45.3 ms | 18.9 ms | 255,255,255 |
| pasta_tategaki（窓際のぱすたさん） | 1 | 1 | 196,200 | 26.8 ms | 0.05 ms | 無し |

- バルーン 1 つ（スコープ 0・1 の和）の数えは emo2 で約 10 ms、窓際のぱすたさんで約 19 ms。最適化なしの値で、目安の「数十ミリ秒以下」に収まる。面の画像の復号の直後へ寄せる道は取らず、数えは `build_balloon_scopes` から呼ぶ（設計どおり）。
- 最初の版（画素ごとに色の表へ足す）は最適化なしで emo2 が 26〜30 ms、窓際のぱすたさんのスコープ 0 が 77〜92 ms だった。バルーンの絵は同じ色が長く続くので、続いた数をまとめて表へ足す形にして上の値になった。
- 窓際のぱすたさんのスコープ 1 の `balloonk0.png` は全透明で焼かれていない（配置が無い）。計画は作れる（外形は画像の大きさ）ので面は事実に入り、色は無し。全透明の画像でも計画は `Err` にならず、事実から外れるのは表示の World に無い面だけだった（設計の「全透明の退化で計画が `Err`」はこの道では起きない）。
- **起動の記録の所要**: 起動の記録に資産づくりの所要は出ていない（所要を出すのはバルーンの切り替えの `switch_assets_built` の `elapsed_ms` だけで、手元に記録も無い）。並べる相手は上の表の「組み立て」（同じ読み込みの復号と焼き込み）とした。

## 16. 装着の時の半角 1 字の測りの所要（2026-12-10・実装の測り）

- **測り方**: `areka-runtime` のテストのバイナリ（`profile.dev`＝最適化なし）で、使い捨ての測りのテストを 1 回だけ走らせて消した。実 GPU の `GraphicsCore` だけを立て、areka も窓も起こしていない。スコープごとに装着と同じ測りの控え（`MeasureTools`）を新しく作り、「道具づくり」は `DWriteMetrics::new`（横書き）と最初の字 `A` の測り、「A〜Z」はその後の `char_width_of`（26 字・道具は使い回し）の所要。
- **結果**（1 スコープあたり）:

| バルーン | スコープ | フォント | 道具づくり＋`A` | A〜Z | `char_width` |
|---|---|---|---|---|---|
| emo2-kakukaku（emo2） | 0 | Yu Gothic UI・28 | 7.65 ms | 1.67 ms | 17 |
| emo2-kakukaku（emo2） | 1 | Yu Gothic UI・28 | 0.36 ms | 0.71 ms | 17 |
| pasta_tategaki（窓際のぱすたさん） | 0 | 游ゴシック Medium・20 | 0.45 ms | 4.85 ms | 13 |
| pasta_tategaki（窓際のぱすたさん） | 1 | 游ゴシック Medium・20 | 0.20 ms | 0.64 ms | 13 |

- プロセスで最初の道具づくり（emo2 のスコープ 0）だけが約 8 ms で、システムのフォントの一覧の初回の読みを含む。2 回目からは 1 ms 未満。A〜Z の 26 字は 1〜5 ms（最初のフォントの字の初回の読みが重い）。装着 1 回で UI スレッドが払うのはスコープあたり 10 ms 未満で、フレームの予算を大きく食わない。
- 道具の控え（`MeasureTools`）は 1 回の装着の相（`run_attach_phase` のスコープの巡回）で 1 つ作って全部のスコープへ渡し、フォント（候補の列と高さ）ごとに 1 度だけ道具を作って面とスコープの間で使い回す（emo2 の同じフォントの 2 スコープで道具は 1 つ）。後から足すスコープは自分の控えを作る。上の表はスコープごとに控えを新しく作って測った値で、同じ控えなら 2 つ目のスコープの道具づくりは 0。
- **起動の先入れ**: 14 節の結論どおり、`wire_runtime` が実行系を起こす前に起動のスコープの値を表へ入れる（`prefill_boot_props`）。`char_width` は装着の `install_scope_props` が DirectWrite で測って入れ直すまで値なし。
- **束縛**: `GraphicsCore::dwrite_factory()` の型（wintf の `DWriteFactory2`）を `DWriteMetrics::new` が受ける `Interface` へ読み替えるには、`areka-runtime` の側に同じ IID の `IDWriteFactory2` が要る。前例 `ID2D1Device::{}` と同じ形で、`crates/tool-bindings/src/areka-runtime.txt` に `IDWriteFactory2::{}`（メソッドなし）を足して束縛を作り直した（設計の「新しい束縛は足さない」から離れる唯一の点。emo-text に公開の口は足していない）。
