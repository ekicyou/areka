# Brief: reactor-settings-window

> 起票: 2026-12-09（棚卸54・開発者の決め「暫定でGO」「メニューから行く設定画面から始める」）。windows-reactor の 3 本の 3 本目。予約「設定画面と設定ファイル」の最初の 1 本。区分 A。

## Problem
areka には設定画面が無い。利用者が変えたい値は、記憶のファイルを手で書くか、MCP の `set_property` か、環境変数でしか変えられない。設定画面を待っている spec が複数ある（下の Downstream）。予約「設定画面と設定ファイル」は、少なくとも次を引き取ると決まっている: `shell-balloon-scale-setting` のゴーストごとの表示倍率と「バルーンも連携する」の入口（2026-10-17 開発者「設定画面を待つ」）・動く絵の 3 つの上限（今は環境変数）。

## Current State
- 右クリックメニューの枠は `crates/areka/src/menu/mod.rs` の `Frame`（14 種・並びは `Frame::ORDER`）。項目名は `menu/captions.rs` の表（SHIORI のリソース `*.caption` と既定の文）。項目を足すには枠を 1 つ足し、動作を `menu/*_frame.rs` に置く（前例: `readme`＝説明書）。
- 正典（ukadoc MCP で確かめた）: SHIORI のリソース `configurationbutton.caption`（「設定の名称」・オーナードローメニュー項目名）。さくらスクリプト `\![open,configurationdialog,ダイアログID]`（本体設定のダイアログを開く・ID で初めの画面を選ぶ）と、イベント `OnConfigurationDialogHelp`（ヘルプのボタン）。SSP の画面の区分（setup・ghost・display・talk ほか）は Reference0 の一覧に在る。
- 表示倍率: `shell-balloon-scale-setting` が、値を sylphya の `Ghost` scope の鍵として覚える形で作る（`crates/areka-sylphya/`・各層の `profile\areka\` の下）。設定画面ができるまで、値を書く入口は MCP の `set_property`。値が途中で変わったときに走り直す道も `shell-balloon-scale-setting` が作る（下の 2 つ目の項）。
  - 2 つの値（`shell-balloon-scale-setting` の決め）: 表示倍率は名前 `areka.scaling.shell`・書式は 25〜400 の整数の文字（半角の数字だけ・単位の `%`・空白・符号・先頭の 0 は付けない）・範囲 25〜400・既定 `100`。「バルーンも連携する」は名前 `areka.scaling.balloonsync`・値は `true`／`false`（小文字だけ）・既定 `true`。どちらもゴーストの層の値で、ゴーストごとに覚える。
  - 書けばその場で効く（動いているゴーストの窓の大きさと位置が変わる。起動し直しは要らない）。画面は値を書くだけでよく、描き直しの道を作らない。
  - 書く口は共通の関数 `areka_runtime::scaling_write::write_scaling` 1 つ（置き場へ書き、書けたときだけ動いている席へ知らせる）。MCP の `set_property` と同じ口を使い、値を直に置き場へ書かない。値の検査（`parse_zoom`・`parse_balloon_sync`）も同じ物を使う。
  - 書く順番: 席は知らせに載った値を使い、置き場を読み直さない。今の書き手は MCP の書きのスレッド 1 つだけなので順番がそろう。画面から書くときも MCP と同じ書きの列に載せる。別の列から書くなら、知らせを受けた側が置き場を読み直す形に変える。そうしないと、覚えた値と描いている値が食い違うことがある。
  - 合計の上限（表示倍率 × 画面の拡大率が 400% を超えないように下げる・100% 以下は下げない）で、画面ごとに実際に効く値が変わる。覚えた値は変わらないので、画面の項目には覚えた値を出し、下げて効いている画面があることは別に示すかを決める。複数の画面で同じ値でも、窓の居る画面で見え方が違う。
- 動く絵の上限: `crates/areka-emo-atlas/src/limits.rs` の `AnimationLimits` が環境変数 `AREKA_ANIMATED_IMAGE_MAX_FRAMES`・`AREKA_ANIMATED_IMAGE_MAX_PIXELS`・`AREKA_ANIMATED_IMAGE_MAX_TOTAL_PIXELS` をプロセスで 1 回だけ読む（`from_env`）。使う所は `areka-emo-atlas` の `bake`・`areka-emo-present` の `balloon.rs`・`shell_target.rs`。値は `bake_with_limits` へ渡す `AnimationLimits` をそのまま使える（完了 `animated-image-decode` の要件 6.9〜6.12）。
- 書ける根（利用者ごとの置き場）は `crates/areka-user-data/` が決める（`app_profile_dir`）。ゴーストに属さない areka 全体の設定のファイルは、まだ無い。

## Desired Outcome
- 右クリックメニューの「設定…」から、WinUI3 の設定画面が開く（`areka-reactor` で描く）。
- 最初の項目: ⑴ 今のゴーストの表示倍率と「バルーンも連携する」 ⑵ 動く絵の 3 つの上限。変えた値は覚えられ、次の起動でも効く。
- 画面は値を描いて受け取るだけで、値の持ち主はそれぞれの場所（表示倍率は sylphya・areka 全体の設定は新しい設定のファイル）のまま。

## Approach
- メニューに枠を 1 つ足す（`Frame` と `captions.rs` に「設定…」・リソースは `configurationbutton.caption`）。押した後の動作は新しい `menu/settings_frame.rs` に置き、`areka-reactor` の設定画面を開く。
- 設定画面は `areka-reactor` が持つ。呼び手は項目の記述と今の値を渡し、変わった値を受け取る。ゴースト・sylphya は知らない（`reactor-foundation` の境界のまま）。
- areka 全体の設定のファイルを利用者の置き場（`areka-user-data` の決める根）に置き、動く絵の上限をそこから読む。環境変数との関係（どちらが勝つか）は要件で決める。

## Scope
- **In**: メニューの「設定…」・設定画面の窓（`areka-reactor`）・表示倍率と「バルーンも連携する」の項目（値の読み書きは sylphya の鍵）・動く絵の 3 つの上限の項目・areka 全体の設定のファイル（置き場・形・読み書き・壊れたときの扱い）・環境変数との関係・値が変わったときの反映・決定論テストと実機の確かめ。
- **Out**: 表示倍率そのものの働き（`shell-balloon-scale-setting`）・`\![open,configurationdialog]` と `OnConfigurationDialogHelp`（要件で入れるか決める・入れないなら台帳に残す）・同意の項目（`areka-usage-stats`・`fullscreen-consent`・`script-impact-tiers` は後で項目を足す）・インストーラー版。

## Boundary Candidates
- メニューの枠と動作（`menu/`）。
- 設定画面の窓と項目の記述（`areka-reactor`）。
- areka 全体の設定のファイル（置き場・読み書き）と、動く絵の上限の読み口（`areka-emo-atlas` の `limits.rs`）。
- 表示倍率の鍵との受け渡し（sylphya）。

## Out of Boundary
- reactor のスレッド・橋・土台の窓（`reactor-foundation`）・メニューの表示（`reactor-popup-menu`）。
- 表示倍率を描く倍率に掛ける働き（`shell-balloon-scale-setting`）。

## Upstream / Downstream
- **Upstream**: `reactor-foundation`・`reactor-popup-menu`（メニューの項目を reactor のメニューに出す）。表示倍率の項目は `shell-balloon-scale-setting` の鍵を使う＝向こうが先に着地すればそのまま使い、後なら鍵の名前と置き場を要件の段で合わせる。
- **Downstream**（設定画面を待つと brief に書いている spec）: `shell-balloon-scale-setting`（入口の設定画面）・`areka-usage-stats`（同意を画面からも変える）・`fullscreen-consent`（確認のダイアログと設定の画面）・`script-impact-tiers`（同意の窓）・`menu-thumbnail-preview`（表示を切る設定の入口）。

## Existing Spec Touchpoints
- **Extends**: 完了 `popup-menu-minimal`（メニューの枠）・完了 `animated-image-decode`（上限の口）。
- **Adjacent**: `shell-balloon-scale-setting`・`readme-viewer`（reactor の窓の持ち方をそろえる）・`backlog-viewer`。

## Constraints
- SSP の外部アプリ設定は写さず、OS の既定の働きを使う（決めごと）。SSP の設定画面の項目を丸ごと写すことはしない。
- 失敗は黙らない・メッセージボックスは使わない（設定のファイルが読めない・書けないときは記録と emo2 の台詞）。
- 生成物・検体は `target\` の下だけ。画面の操作の確かめは排他テストの机。
- 名前は「表示倍率」（Windows の表示スケールを指す「拡大率」と混ぜない＝`shell-balloon-scale-setting` の決め）。

## 2026-12-09 棚卸54の起票の見積もり
- **触るファイル**: `crates/areka/src/menu/mod.rs`（444・枠を 1 つ）・`menu/captions.rs`（346・1 行）・新しい `menu/settings_frame.rs` と兄弟のテスト・`menu/mod_registry_tests.rs` ほか枠の数を固定したテスト・`crates/areka-reactor/` の設定画面（新しいファイル）・`crates/areka-emo-atlas/src/limits.rs`（読み口）と `lib.rs`・`crates/areka-emo-present/src/{balloon.rs,shell_target.rs}`（上限の渡し方を変えるときだけ・`shell_target.rs` は 986 行で上限の近く）・設定のファイルの置き場（`crates/areka-user-data/` の隣か新しいモジュール）・sylphya の表示倍率の鍵の読み書き（`crates/areka-sylphya/`・鍵は `shell-balloon-scale-setting` の持ち物）・網羅台帳 `shiori.toml` の `configurationbutton.caption` の行（と、入れるなら `sakura-script.toml` の `\![open,configurationdialog]`）。
- **規模**: 14〜20 タスク。
- **先に要るもの**: `reactor-foundation`・`reactor-popup-menu`。
- **優先度の区分**: A（開発者の決め「メニューから行く設定画面から始める」・2026-10-17 の「設定画面を待つ」）。
- **要件定義のモデル**: Opus（基準＝窓の土台と境界は `reactor-foundation` が決め、値の持ち主も決まっている。設定のファイルの置き場は `areka-user-data` の先例に乗る）。
- **議題**:
  1. areka 全体の設定のファイルの置き場と形（利用者の置き場の根の下・名前・TOML か sylphya の areka 全体の scope か）・壊れたときの扱い。
  2. 動く絵の上限の環境変数との関係（環境変数が勝つ〔測りと検査の道に残す〕か・設定のファイルだけにして環境変数を外すか）。今の `from_env` はプロセスで 1 回だけ読む＝変えたら次に絵を読むときから効くか・再起動の後か。
  3. 表示倍率の変化の反映（`shell-balloon-scale-setting` の「途中で変わる道」をどちらの spec で作るか・向こうの要件の答えに合わせる）。
  4. 画面の単位: 「今のゴースト」の項目と areka 全体の項目を 1 つの窓に並べるか（SSP は「ゴーストごとの設定」と「本体設定」を分ける）。複数のゴーストが居るとき、どのゴーストの表示倍率を出すか（メニューを開いたキャラクターのゴースト）。
  5. 正典の `configurationbutton.caption`・`\![open,configurationdialog,ID]`・`OnConfigurationDialogHelp` をどこまで入れるか（ID の一覧は SSP の画面の区分＝areka の画面と合わない）。
  6. 値をすぐ反映するか、「適用」で反映するか。

## `reactor-popup-menu` の要件で決まったこと（申し送り）
- Windows App Runtime の無い機械では、右クリックメニューは今の Win32 のメニューのまま出る（手を入れない・「終了」ほか今の項目は働く・台詞では伝えない）。
- 計画（`menu/plan.rs`）は WinUI3 と Win32 のメニューで同じなので、この spec が足す「設定…」は Win32 のメニューにも並ぶ。Windows App Runtime の無い機械で「設定…」をどう扱うか（並べない・使えない印を付ける・押したら伝える）を、この spec の要件で決める。

## 2026-12-12 棚卸56の再測定（main 8db2be08）

- 前提の変化: 待っていた `reactor-foundation`・`reactor-popup-menu` は着地した＝窓の側は始められる。計画に足した項目は WinUI3 と Win32 の両方のメニューに並ぶ。枠は今も 14 種。`main.rs` は 703 行で余裕がある。
- 働きの上で待つもの: **表示倍率の項目は `shell-balloon-scale-setting`（v0.4.0・未着手）を待つ**。値の鍵も、値を変えたときに描き直す道もまだ無く、先に作ると押しても何も変わらない項目になる。動く絵の上限の項目と設定のファイルは待たずに作れる。並びの推しは `shell-balloon-scale-setting` の後（後なら鍵を読み書きするだけで `crates/areka-sylphya/` の表も触らずに済む）。
- 上流の口（`windows-reactor` 0.101.0 のソースの読み）: 窓は `ApplicationView::window` と `ApplicationContext::show_window` で宣言して開ける。ただし上流を綴れるのは `reactor_thread/app.rs` だけ（番人 `lib_tests.rs` の `windows_reactor_is_spelled_only_in_app_rs`）。上流の部品で窓を作って番人の範囲を広げるか、メニューと同じく自前の束縛で作るかが設計の決め。
- 触るファイル（確か）: `crates/areka-reactor/src/{api.rs 163, lib.rs 27, bridge.rs 51, ledger.rs 133, foundation.rs 299, lib_tests.rs 548}`・`reactor_thread/{app.rs 111, mod.rs 433}`・設定画面の新しいファイル・`crates/areka/src/menu/{mod.rs 484, captions.rs 346}` と新しい `settings_frame.rs`・枠の数を固定した試験・`crates/areka/src/main.rs`（枠の登記 1 行と、起動で設定を読む所）・`crates/areka-emo-atlas/src/limits.rs`（151・読む所は `from_env` の 1 か所なので、使う側の `balloon.rs`・`shell_target.rs`・`crates/areka-runtime/src/assets.rs` は触らずに済む見込み）・設定のファイルの新しい置き場（`crates/areka-user-data/` か新しいファイル）・台帳 `shiori.toml` の `configurationbutton.caption`。決め次第: `bindings.rs` と `crates/tool-bindings/src/areka-reactor.txt`（自前の束縛のとき）・`crates/areka-sylphya/src/{keytable.rs, persist/mod.rs}`（先に鍵を作るとき）・`menu/{plan.rs, win32.rs}`（ランタイムの無い機械で押せない印を付けるとき）・TOML を読むクレートを足すなら `Cargo.toml`（依存を足す席）。
- 規模: 16〜22 タスク（窓を開く道・開いている間に値が届く道がどちらも初めて）。分割の案: なし（30 の内）。畳む候補: なし。
- 同じウェーブに置けない: `tasktray-icon`（`areka-reactor` の 7 ファイルほど・`menu/mod.rs`）・`reactor-popup-menu-followup`・`menu-thumbnail-preview`・`popup-menu-shell-look`。`main.rs` を触る spec（`taskbar-thumbnail` が触るなら）とも分ける。
- 優先度の区分: A。要件定義のモデル: Opus（値の持ち主と窓の土台は決まっていて、足す口は今の `Foundation` の続き。窓の作り方の 2 つの案は上流のソースで比べられる）。
- 見つけた穴: ⑴ 今の結果の受け口は 1 つの部品に 1 回だけ答える形（`Outcome`）。値をすぐ反映するなら何度も届く形が要る＝議題 6（すぐ反映か「適用」か）が口の形を決める。⑵ 土台の窓への外からの閉じる知らせは「reactor のスレッドの外の見えている窓」へ回る（`host.rs` の `close_target`）。設定画面の窓が自分で `WM_CLOSE` を受けたときは画面だけを閉じる、を要件に書く。⑶ 後に続く `readme-viewer`・`backlog-viewer`・`areka-usage-stats`・`fullscreen-consent`・`script-impact-tiers` が同じ窓の口に乗る。

## 2026-12-13 `version-info-menu` の起票に伴う申し送り
- 順は `tasktray-icon` → `version-info-menu` → この spec。`areka-reactor` の窓を開く・前へ出す・閉じる口は `version-info-menu` が作るので、この spec はそれに乗り、値の受け渡しを足す。窓の作り方（上流の口か自前の束縛か）もそちらの答えに従う。
- Windows App Runtime の無い PC の扱いは、`version-info-menu` では「押したら今あるランタイムの案内を出す」。「設定…」もそろえるかを要件で決める。
- 規模（16〜22 タスク）は窓を開く道を含む見積もり。`version-info-menu` の着地の後に測り直す。

## 2026-12-13 `settings-screen-map` の起票に伴う申し送り
- 設定画面の全体像と段階ごとの中間像は `settings-screen-map`（計画だけの spec・コードは触らない）が先に決める。この spec はその段 1 を作る＝依存に `settings-screen-map` を足す。
- 議題 4（ゴーストごとの項目と全体の項目の並べ方・どのゴーストの値を出すか）と、画面の骨組み（ページの一覧を出すか）は、向こうの答えに従う。議題 5 のうち、正典の ID と areka のページの対応は向こうが決め、働きを入れるかはこの spec が決める。
- 設定のファイル・環境変数との関係・値の反映の仕方（議題 1〜3・6）は、この spec の持ち物のまま。

## `settings-screen-map` の決まり（申し送り）

正本は `doc/settings-map.md`。ページと見出しの名前、項目の名前、値の単位は、この文書のとおりにする。

- 段 1 で足す項目: 「表示倍率」（P01）と「バルーンも連携する」（P02）は、このゴースト › 大きさ・ゴーストごと。値と働きは `shell-balloon-scale-setting` が持つ。「動く絵のコマ数の上限」（P26）・「動く絵 1 枚の大きさの上限」（P27）・「動く絵全体の大きさの上限」（P28）は、詳しい設定 › 動く絵の上限・areka 全体。
- 骨組み: 窓の左にページの一覧、右に選んだページの中身を出す。一覧には、働く項目のあるページだけを並べる。段 1 で見えるのは「このゴースト」と「詳しい設定」の 2 ページ。
- 「このゴースト」のページの決まり:
  - ゴーストごとの項目はこのページだけに置く。別の窓は作らない。
  - ページの上に、値を出しているゴーストの名前を出す。
  - 初めに出すのは、右クリックメニューから開いたときはそのメニューの持ち主、台本から開いたときは台本を流したゴースト。
  - 2 体以上が起きているときは、ページの上で別のゴーストに選び替えられる。
  - 出しているゴーストが終わったら、起きている別のゴーストへ移る。
  - 値はそのゴーストの分だけ。全体の既定も、シェルごとの値も持たない。
- 台本の指示が開くページを選ぶ ID の対応は、地図の 6 節に従う。段 1 の時点で行き先の見える ID は `ghost2`（このゴースト）と `developer`（詳しい設定）だけ。ほかの ID は、ID を省略したときと同じに扱う。働きを入れるかはこの spec が決める。
- これから足す項目は、地図の 5 節の手順で置き場所を決める。働かない項目は先に画面へ出さない。
- 食い違い: この brief は、`fullscreen-consent` と `script-impact-tiers` が後で設定画面に項目を足すと書いている。地図では、どちらも設定画面に置く項目は 0 件。

## 申し送り（version-info-menu より）
- `areka-reactor` の窓は、上流の `ApplicationView::window(key, input)` で番号ごとに 1 つ開く作りになった。番号は `TextWindowId(pub u32)` で、areka 側の `menu/mod.rs` が `VERSION_INFO_WINDOW`（0）と `README_WINDOW`（1）を持つ。設定の窓は別の番号を足すか、文章の窓とは別の窓の種類を `app.rs` の `view` に足すかを、設計の論点にする。
- 開く口は `Foundation::show_text_window(id, description)`。開いていれば前へ出し、結果は返さない。選んだメニューの項目から窓を開くときの前面の扱い（主スレッドが動作の後に送る `release_foreground`・窓を開く仕事の直前に `yield_foreground_to_text_window`）は、`version-info-menu` の design.md の「前面の戻し」の節を参照。
- 窓と部品は上流の windows-reactor の公開の口だけで作る（開発者の決め）。上流を綴れる場所は `app.rs` と区画 `reactor_thread/window/` で、番人のテストが見張る。
- Windows App Runtime の無い PC では、「バージョン情報」はランタイムの案内を出し、「説明書」は OS の関連付けで開く。「設定…」をどちらにそろえるかを要件で決める。
