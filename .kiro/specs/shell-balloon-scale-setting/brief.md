# Brief: shell-balloon-scale-setting

> 出どころ（2026-10-17 開発者・`/kiro-discovery`）: 「wintf や dola の改造が終わった後のフェーズのネタ。現在、シェルやバルーンの倍率は、DPI 追従だけで倍率が決まってるが、更に拡大率を設定できるようにしてほしい。例えば、DPI 200%、拡大率 200% だったら、計 400% で描画されることになる。」
> 同日の答え: 設定する場所＝**設定画面を待つ**（それまでは記憶ファイル `sylphya.toml` を手で書く形だけ）・覚える単位＝**ゴーストごと**・バルーン＝**連携の切り替え付き**・版＝**v0.4.0**。

## Problem

利用者は、シェルとバルーンの大きさを自分の好みで変えられない。大きさは画面の DPI（Windows の表示スケール）だけで決まるので、高 DPI の画面で小さく置きたい人、低 DPI の画面で大きく見たい人、小さく作られた古いシェルを大きくしたい人の手が無い。SSP には「ゴーストごとの設定」の「シェル倍率」があり、ゴーストの作者も利用者がそれを変える前提で台本を書いている。

## Current State

- **掛け算の口はもう在る**: `crates/areka-emo-present/src/scale.rs:45-50` の `ScalePolicy { author_dpi, app_scale }` が `k = app_scale × (dpi ÷ author_dpi)` を計算する（`scale.rs:146-150`）。`app_scale` は「アプリ管理拡大率」の口として、将来の spec まで 1 に固定されている（`scale.rs:12-14`）。本番で値を入れるのは `presenter/hub.rs:81` の `attach_target` だけ（`ScaleRatio::ONE`）。
- **k を読み戻して従うもの**（`app_scale` を入れれば自動で追従する）: wintf の `render_surface` の `SetTransform`（`crates/wintf/src/ecs/graphics/systems/render.rs:96-111`）・当たり判定（`presenter/hit.rs:46-60`）・バルーンの文字の層（`presenter/read.rs:100-113` → `ScaleContract` → `viewbox_draw.rs` の `SetTransform`）・`\![move]` の dx/dy（`emo2_boot/move_cue.rs:585`）。文字の配置と折り返しは作者の画像の px で行い、k は物理の面の大きさにだけ効く。
- **DPI だけから k を自前で計算し直す場所**（同じ倍率を掛けないと食い違う）: `placement/mod.rs:330-362` の `build_measure_scaling`（起動時の窓の大きさの k₀・シェルとバルーン別）・`placement/reseed.rs:101-111`（`balloon.offsetx/y` と `windowposition`）・`placement/follow/offset_space.rs:224-252` の `rescale_follow_offset`（DPI の比だけを使う＝倍率の変化は追わない）。
- **倍率が途中で変わったときに走り直す道が無い**: 計算し直しは `Changed<DPI>` だけが起こす（`emo2_boot/frame/dpi.rs:216-245` → `refresh_scale` → 窓の大きさ直し・バルーンのずれの直し・`chain_realign.rs`）。`ScalePolicy` は attach のときに決まり以後変わらない（`scale.rs:32`）。
- **覚える場所**: sylphya の `PersistKey`（`crates/areka-sylphya/src/persist/mod.rs:123-157`）に `Ghost` の scope が在り、各層の `profile\areka\sylphya.sqlite` に覚える。倍率の鍵はまだ無い。
- **網羅台帳**: `currentghost.scope(ID).scaling`・`currentghost.balloon.scope(ID).scaling` は `vocabulary-only`（持ち主 `currentghost-property-tree`）。台帳 `property.toml:427` の注は、SSP の実効の倍率を「利用者がベースウェアで決める倍率 × surfaces.txt の `scaling` × タグの倍率」と書く＝本 spec の値はその最初の項。

## Desired Outcome

- ゴーストごとに「表示倍率」（％）を覚え、シェルの描く倍率が **表示倍率 × DPI の倍率** になる（DPI 200%・表示倍率 200% なら 400%）。
- バルーンは既定でシェルと同じ表示倍率で描く。「バルーンも連携する」を切ると、バルーンは DPI の倍率だけで描く（SSP の「バルーンも連携する」と同じ）。
- 当たり判定・バルーンの文字・バルーンの位置のずれ（`balloon.offsetx/y`・`windowposition`）・キャラクターどうしの詰め・`\![move]` の量が、描いた大きさと食い違わない。
- 設定の入口は**設定画面（windows-reactor 待ち）**。それまでは MCP の `set_property` で書く（表示倍率の鍵が名前で書けて次の起動でも効くには、その鍵を鍵の表で「名前で書いてよく、覚える値のファイルに住む」と定める）。ゴーストを切り替えると、切り替えた先のゴーストの表示倍率になる。

## Approach

既存の口 `ScalePolicy.app_scale` に、ゴーストごとの表示倍率を入れる。`placement` の 3 か所の自前の k の計算も同じ倍率を掛ける形へそろえ、k を 1 か所から引く。値は sylphya の `Ghost` scope の新しい鍵として覚え、起動とゴーストの切り替えのときに読む。

- **採らなかった案**: wintf の窓や D2D の変換に別の掛け算を足す（k を読み戻す当たり判定・文字の層・`\![move]` に届かず、二重の真実になる）。DPI の値そのものを偽って大きくする（Windows の DPI の道と `WM_DPICHANGED` の扱いを壊す）。
- **途中で変わる道**: 設定画面ができるまでは値が変わるのは起動とゴーストの切り替えだけ。設定画面から値が変わったときに走り直す道（`Changed<DPI>` と同じ鎖を倍率の変化でも起こす）をこの spec で作るか、設定画面の spec に任せるかは要件の段で決める（入口の無い道を先に作らない決まり＝「語彙完備・配線ゼロの追跡」との兼ね合い）。
- **呼び名**: このプロジェクトの文書で「拡大率」は Windows の表示スケール（DPI）を指してきた（例: `dpi-transition-two-tick-bounce`）。混ざらないよう、利用者が決めるほうは「**表示倍率**」と呼ぶ（SSP の画面の語は「シェル倍率」）。

## Scope

- **In**: ゴーストごとの表示倍率（シェル）と「バルーンも連携する」の 2 つの値の覚え方（sylphya の `Ghost` scope）・起動とゴーストの切り替えで読む・`app_scale` への流し込み・`placement` の自前の k の 3 か所をそろえる・覚えている窓の位置と倍率の関係（倍率を変えた次の起動で、下端中央の原点のまま大きさだけ変わる）・決定論のテストと実機（実 emo2・DPI ≠ 96）での確かめ。
- **Out**: 設定画面（windows-reactor 待ち・予約「設定画面と設定ファイル」が入口を持つ）・右クリックメニューの倍率の段（開発者が「設定画面を待つ」を選んだ）・`\![set,scaling]` のタグ（台帳の持ち主は覚え書き「`sakura-time-directives` から戻した C・D 群」の D 群）・surfaces.txt の描画メソッド `scaling` と element定義の `--scaling`（`wintf-d2d-composite-rules` の下流）・`OnShellScaling`／`OnBalloonScaling`（タグや画面で倍率が変わる道とまとめて起票する）・`currentghost.scope(ID).scaling` のプロパティの値（`currentghost-property-tree`）・拡大や縮小のときの補間の質の切り替え（SSP の「補完処理」）。

## Boundary Candidates

- 倍率の値を持つ層（sylphya の鍵・ゴーストごと・既定 100%）
- k を決める層（`ScalePolicy` と `placement` の自前の計算を 1 つの出どころへ）
- 倍率が変わったときに走り直す鎖（DPI の変化と同じ鎖を共有するか）

## Out of Boundary

- 設定画面の UI と、そこから値を書く手順
- 台本や SERIKO から倍率を変える指令とイベント
- 合成と描画の作り（D2D への移しは v0.2.0）

## Upstream / Downstream

- **Upstream**: v0.2.0 の wintf・dola の基幹の整備（特に `wintf-d2d-composite-rules`＝k を当てる `render_surface` を作り直す・`draw-methods-canon`＝合成を D2D へ移す・`compose-f16-precision`＝k ≠ 1 の丸め）。この 3 本の着地の後の形に乗せる。`dpi-realign-remembered-chain`（拡大率が変わった後の詰め直しの穴・同じ `chain_realign.rs`・`persist.rs`）が先に着地していれば、その形に乗る。
- **Downstream**: 予約「設定画面と設定ファイル」（表示倍率と「バルーンも連携する」を項目として持つ）・`\![set,scaling]` を受ける spec（`window-timed-directives`・2026-11-19 起票・表示倍率 × タグの倍率の掛け算に乗る）・`currentghost-property-tree`（`scope.scaling` に実効の倍率を出す）・`hit-id-pass`（逆変換に表示倍率も入る）。

## Existing Spec Touchpoints

- **Extends**: なし（`app_scale` の口は `emo-dpi-scaling` 系の完了 spec が残した）
- **Adjacent**: `dpi-realign-remembered-chain`・`dpi-transition-two-tick-bounce`（同じ `frame/dpi.rs`・`chain_realign.rs`・`refresh_scale` の道）・`move-canon`（`\![move]` の量に k を掛ける所）・`wintf-d2d-composite-rules`・`hit-id-pass`・`currentghost-property-tree`

## Constraints

- v0.4.0（v0.2.0 の wintf・dola の改造の後・v0.3.0 を重くしない）。
- 時刻と同じく倍率も正確に扱う: `ScaleRatio` の有理数のまま掛け、丸めは `areka-emo-compose` の 1 か所だけ（`scaled_extent`・`scale_len`）。
- DPI 追従が基本設計（k は D2D の変換行列で当てる・合成は元の大きさのまま）を崩さない。
- 1 ファイル 1,000 行の番人（`placement/mod.rs` 902 行・`emo2_boot` の大きいファイル）。
- 実機の確かめは実 emo2・DPI ≠ 96 で、根と検体はワークツリーの `target\` の下。

## 2026-10-23 `pasta-in-windows-verification` からの申し送り（タスク 5.3・開発者 「0.1.0までに解決しない場合、独立して起票せよ」「原則として、すべての申し送りが0.1.0に解決するのであれば承認する。申し送り漏れはダメですよ。」）

- 棚卸㉗で足した `balloon.syncscale`（ゴーストとシェルの descript の読み取りと値）と、`OnShellScaling`・`OnBalloonScaling` の送り方を v0.1.0 の新しい spec `shell-scale-linkage` へ移した（ぱすたが使う・`verification.md` 10 節）。本 spec は、表示倍率を変えたときに同じイベントの口で送ることと、`syncscale` の強制を「バルーンも連携する」の切り替えに効かせることだけを持つ。

## 2026-11-01 `shell-scale-linkage` の要件討議からの申し送り

- `OnShellScaling`・`OnBalloonScaling` は「あるシェル（バルーン）の最終の描画の倍率が変わったとき」に、理由（画面の DPI の変わり・表示の倍率の変わり）を問わず窓ごとに送り、Reference4 にシェル番号を足す、と決まった（開発者の裁定・`shell-scale-linkage` 要件 5）。本 spec が表示の倍率を変える道を作るときは、同じ規則で送る（表示の倍率の変わりで、全部の窓の倍率が同時に変われば、窓ごとに 1 回ずつ）。
- ぱすた（ghost_dev の `pasta-in-windows`）は「`baseware.name` が `areka` なら、シェルとバルーンの倍率のずれの台詞を出さない」としてある（areka の表示の倍率が 100% 固定のうちは、ずれが画面の DPI の違いからしか生まれないため）。ぱすたのコードには shortcut の注として書いてある。本 spec で利用者の表示の倍率ができたら、ぱすたの見直しが要る＝「ぱすた開発」セッションへ知らせる（2026-11-01「ぱすた開発」セッションの頼み）。

## 2026-11-12 `audit-emo-text-layout-draw` の完了の棚卸からの申し送り（`ScaleContract::author_dpi`）

- `crates/areka-emo-text/src/region.rs` の `ScaleContract` の欄 `author_dpi` と、`ScaleContract::new(scale, author_dpi: Option<u32>)` の第 2 引数は、本番で読む所が無い（倍率はもう `scale` に掛かって届く）。`audit-emo-text-layout-draw` の見直し（指摘 30）は「消す」としたが、`new` の第 2 引数を消すと同 spec の要件 7.6 に反し、`crates/areka` の呼び手（`crates/areka/src/input_events/balloon_pure_core_tests.rs:156`）にも触る。そこで設計の段の裁定（2026-11-06・案イ）で、`crates/areka` に触れてよい spec へ申し送られた（`completed/audit-emo-text-layout-draw/research.md` の 12.5 節）。
- 呼び手: `crates/areka` 1・`crates/areka-emo-text/tests/` 4・`src/` の actor 5・`region_tests.rs` の `author_dpi_defaults_to_96`。
- この spec はゴーストごとの倍率を DPI の倍率に掛けるので、倍率の口（`ScaleContract` に何を持たせるか）を決める所。`author_dpi` を消すか、意味のある使い道（作者の DPI を倍率の計算に使う）を与えるかを要件の段で決める。
- 起票の訳（`/kiro-complete` の棚卸の条件）: 直し方が複数あり（消す・使い道を与える）、完了 spec の要件 7.6 との食い違いに開発者の裁定が要る。

## 2026-12-12 棚卸56の再測定（main 8db2be08）
- 前提の変化: 棚卸55の後に、この spec が触るファイルを直した spec は無い。`app_scale` の席は今も 1 倍の固定（`crates/areka-emo-present/src/presenter/hub.rs:83`）。`balloon-scroll-fade` が着地したので、`author_dpi` を消すときの待ちは無くなった。入口の設定画面 `reactor-settings-window` も、先に要る `reactor-popup-menu` が着地して始められる。
- 先に要るもの: 無し（先頭）。設定画面ができるまでの値は MCP の `set_property` で書く。鍵の名前と置き場は、先に着地した側に後の側が合わせる（どちらが決めるかを先に決めれば、`reactor-settings-window` と同じウェーブでもよい）。
- 触るファイル（必ず・行数は今）: `crates/areka-emo-present/src/{scale.rs(209),presenter/hub.rs(317),presenter/refresh.rs(233),presenter/replace.rs(132)}`・`crates/areka-runtime/src/{frame/attach.rs(569),frame/dpi.rs(569),scope_build.rs(207)}`・`crates/areka-placement/src/{lib.rs(649),reseed.rs(474),scope_add.rs(274),follow/offset_space.rs(257),chain_realign.rs(540)}`・`crates/areka-sylphya/src/{persist/mod.rs(337),keytable.rs(257)}`。依存のクレートの足し外しと emo-text の新しいファイルは無い。
- 触るファイル（決め次第）: `author_dpi` を消すなら emo-text の `region.rs`（468）・`actor.rs:82`・`actor_box.rs:246`・`425`・`actor_present.rs:271`・`647`・`layout.rs:451` と 25 ほどの試験（全部 `None` を渡している）＝`emo-text-color-glyph-reuse`・`text-reveal-dance` と同じウェーブに置けなくなる。残すなら重なりは 0。
- 規模: 11〜16 タスク。優先度の区分: A（10-17 開発者の依頼）。要件定義のモデル: Opus（`app_scale` の口と DPI の変化の鎖が先例）。分割の案: なし。
- 同じウェーブに置かない相手: `window-timed-directives`（`scale.rs`・`hub.rs`・`refresh.rs`・`frame/dpi.rs`。この spec を先にすると、倍率の掛け算の順が決まってから向こうが乗れる）・`window-snap`（`reseed.rs`・`chain_realign.rs`・`frame/dpi.rs`）・`dpi-transition-two-tick-bounce`（据え置き）。`balloon-switch-missing-face` とは、向こうが案 2（`presenter/replace.rs`）を選んだときだけ重なる。`scope-currentmonitor-property`・`taskbar-thumbnail` とは 0。
- 寄せる候補: `balloon-dpi-switch-redraw`（版に縛らない・区分 B・入口が同じ `frame/dpi.rs`）。原因の見分けが済み、足して 30 以内なら寄せる。
- 静かな机・全体テストの前後の比べ・長い走りは要らない（実機は実 emo2・DPI ≠ 96 の確かめだけ）。
- 見つけた穴: ⑴ 棚卸55の一覧に 3 つ抜けがあった。窓の大きさの倍率を求める `measure_scaling` は、起動（`lib.rs:447`）のほかに、後から足すキャラクターの窓（`scope_add.rs:158`・`scope_build.rs:181`）からも呼ばれる。シェルの差し替え（`presenter/replace.rs:100`）は `attach_target` を呼び直すので、倍率を引き継がないと 1 倍に戻る。⑵ `attach_target` の引数を増やすと試験の 50 ファイル近くに広がる＝倍率だけを入れる別の口にするほうが小さい。
- 古くなった記述: Current State の `placement/mod.rs:330-362` は今 `crates/areka-placement/src/lib.rs:353`・`374`、`emo2_boot/frame/dpi.rs` は `crates/areka-runtime/src/frame/dpi.rs`、`emo2_boot/move_cue.rs:585` は `crates/areka-runtime/src/{move_cue_geometry,move_cue_place}.rs`。`author_dpi` の申し送りの `crates/areka/src/input_events/balloon_pure_core_tests.rs` はもう無く、呼び手は emo-text の中だけ。

## 申し送り（resident-ghost-rotation より）
- 記憶の鍵の表に `areka.ghost_swap.mode`（`PersistKey::GhostSwapMode`）が入り、ファイルの行は 16 になった。行の数を固定するテスト（`crates/areka-sylphya/src/keytable_tests.rs`・`store/table_rows_tests.rs`）は、鍵を足した後の実際の行で数え直す。
- 告知の語の一覧（`crates/areka-session/src/alert.rs`）にも同じ形で 1 行が要る。

## `settings-screen-map` の決まり（申し送り）

正本は `doc/settings-map.md`。

- 「表示倍率」（P01）と「バルーンも連携する」（P02）の置き場所は、このゴースト › 大きさ。値の単位はゴーストごと、初めて見える段は 1。
- シェルごとの値と、全体の既定は持たない。倍率の値はゴーストごとの 1 段だけ。バルーンだけの倍率も持たない。バルーンの大きさは、P02 の連携の入り切りで決める。
- この spec が値と働きを持つ。画面の項目は `reactor-settings-window` が足す。
- 食い違い: この brief の冒頭は `sylphya.toml` を手で書くとしている。今の記憶は `sylphya.sqlite` で、手では書けない。画面ができるまでの入口は、本文のとおり MCP の `set_property`。
