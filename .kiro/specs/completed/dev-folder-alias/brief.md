# Brief: dev-folder-alias

> 2026-10-05 `/kiro-discovery` で起票（開発者「特定のディレクトリを、特定 ID のゴースト・シェル・バルーンとしてエイリアス出来たら便利。開発中は git リポジトリを適当な場所に展開して開発用ゴーストをいじることが多いので」）。「ゴーストフォルダの複数管理」の 2 本の 2 本目（roadmap の同名の節が分け方の正本）。`baseware-root-list` が作る「上から探す」関数の上に乗る。

## Problem

- **利用者**: ゴースト・シェル・バルーンの作者。開発中の作品を git のリポジトリとして好きな場所に置いて作業する。
- 今は、開発中のゴーストを areka で動かす道が 2 つしかない。
  - 根の下へ写す。写すたびに作業ツリーとずれる。
  - 起動の引数にパスを渡す。この場合は「目録の外」の扱いで、メニューにも切替先にも `LastGhost` にも載らない（`doc/COMPAT_ARCHITECTURE.md` の目録の外の行）。
- シェルとバルーンには、引数で渡す道すら無い（シェルはゴーストのフォルダの下でしか探さない）。

## Current State

- `baseware-root-list` の着地の後は、根の並びと「フォルダ名 → 実際の場所」を引く関数が 1 つある前提。今の呼び手はその関数を通る。
- シェルの場所: `list_shells(ghost_dir)`（`crates/areka-ghost/src/catalog.rs`）が `<ゴースト>/shell/<名>/` を走査する。切替・メニュー（`menu/shell_frame.rs`）・`LastShell` の復元もゴーストのフォルダ基準。
- 記憶の書き込み: areka 自身の記憶は、ゴーストのフォルダの中（`ghost/master/profile/areka/`・`sylphya_wiring.rs` の `profile_areka_root`）とシェルのフォルダの中（`<shell>/profile/areka/`）に書く。
- インストール（`install/`）とネットワーク更新（`update/desk.rs`）は、見つかったフォルダへ書き込む。

## Desired Outcome

1. **名前 → フォルダの表を持てる。**
   - ゴースト: 「フォルダ名 → フォルダ」。例: `emo2 = D:\repos\emo2`。
   - バルーン: 「フォルダ名 → フォルダ」。
   - シェル: 「ゴーストのフォルダ名＋シェル名 → フォルダ」。シェルはゴーストの下で探すものなので、ゴーストごとに持つ。
   - 名前は、今フォルダ名が担っている役（`LastGhost`・切替・メニューの印）をそのまま担う。descript の `id` は使わない。
2. **探す順のいちばん上。** 探す順は「エイリアス → 根の並びの上から」。エイリアスと同じ名前のものが根にあれば、根の方は隠れる。だから、入っている `emo2` の代わりに開発中の `emo2` を同じ名前で動かせる。記憶・メニュー・`\![change,ghost,…]` もそのまま効く。
3. **エイリアスの先には書き込まない**（作業ツリーを守る）。
   - インストールの宛先にしない。同じ名前の `.nar` が来たら根の方（`baseware-root-list` の決め方）へ入れる。入れたものはエイリアスに隠れる。
   - ネットワーク更新はエイリアスのゴーストでは行わない。行わなかったことを記録に残し、ゴーストへ失敗を知らせる。知らせ方は ukadoc の更新の失敗イベントから要件の段で選ぶ。
   - ただし areka 自身の記憶（`profile/areka/`）は今どおりフォルダの中に書く。作業ツリーには `profile/` の `.gitignore` が要る（SSP の `profile/` と同じ扱い）。このことを説明書に書く。
4. **登録は手で書く。** メニューは作らない（開発者向けの機能）。
   - 表は、根の並びと同じ App の記憶（`sylphya.toml`）に置く。
   - 環境変数（`AREKA_` の名前空間・名前は設計で決める）で表を上書きできるようにする。
5. **無いときに黙らない。** 登録したフォルダが無い・形が違う（ゴーストなら `ghost/master/descript.txt` が無い等）ときは、記録を残してそのエイリアスを飛ばす。根の方に同じ名前があれば、そちらが見える。

## Approach

- `baseware-root-list` の「フォルダ名 → 実際の場所」を引く関数の手前に、エイリアスの表を引く段を 1 枚足す。列挙の和にもエイリアスを先頭の層として混ぜる。
- 各項目は「エイリアスから来た」ことを持つ。インストール（`install/`）と更新（`update/desk.rs`）は、それを見て書き込みを断る。
- シェルの探し方（`list_shells` とその呼び手）に、ゴーストごとのシェルのエイリアスを足す。

## Scope

- **In**:
  - ゴースト・バルーン・シェルのエイリアスの表（App の記憶・環境変数の上書き）。
  - 探す順の先頭の段と、和の列挙への混ぜ込み。
  - シェルの探し方の拡張。
  - インストール・更新で書き込みを断る分岐と、その記録と知らせ。
  - 説明書（`dist/README.txt`）の書き方と `.gitignore` の注意。
  - 決定論テスト（隠れる・断る・無いフォルダを飛ばす）。
- **Out**:
  - 根の並び（`baseware-root-list`）。
  - メニューからの登録・設定画面。
  - 作業ツリーの変更を見張って、自動で読み直すこと。今の読み直しの道（切替・`\![reload,…]`）を使う。
  - areka 自身の記憶をフォルダの外へ逃がすこと。

## Boundary Candidates

- エイリアスの表（保存と環境変数）。
- 探す関数の先頭の段（純粋な判断）。
- 書き込みを断る分岐（インストール・更新）。
- シェルの探し方。

## Out of Boundary

- 根の並びの解決・メニューの根の 2 項目（`baseware-root-list`）。
- ネットワーク更新そのものの手順（`network-update-canon-order`・`update-check-options`）。

## Upstream / Downstream

- **Upstream**: `baseware-root-list`（探す関数・和の列挙・インストール先の決め方）。
- **Downstream**: なし。`mcp-reload` が先に入っていれば、エイリアスのゴーストの読み直しにも使える。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - `emo2_boot` の結線の列（`ghost_switch.rs`・`shell_balloon_switch.rs`）。
  - `network-update-canon-order`・`update-check-options`（`update/`）。
  - `install-live-target-hazards`（`install/`）。

## Constraints

- 鍵（名前）は今のフォルダ名と同じ扱いにする。新しい見分けの鍵は作らない。
- 段: その他。規模の見込み M（8〜12）。

## `ghost-switch-balloon-fallback` からの申し送り
- `boot_config::resolve_balloon_for_ghost` の `Err(NoBalloon)` が、新しい最後の段 `resolve_balloon_or_last_resort` の唯一の入口になった（切り替えは今のバルーン `BalloonRoute::Kept`、起動は既定のゴーストのバルーン `BalloonRoute::DefaultGhost`）。候補の集め方を変えて `NoBalloon` を返す条件が変わるなら、`boot_config_last_resort_tests.rs` と `ghost_switch_last_resort_tests.rs` を見直す論点になる。
- 最後の段の経路は前回のバルーンを書かない（`BalloonRoute::writes_memory`）。参照: completed/ghost-switch-balloon-fallback の design.md「Revalidation Triggers」。

## 2026-12-07 棚卸51の再測定（main 92e740f6）
- **前提の変化**（棚卸㊻の後）: `ghost-call` が起動の前の callghost の段を `boot_resolve.rs` から外し（674 行・`decide_boot_shell` は 406 行目）、`\![call,ghost,…]` の相手を `areka_ghost::catalog_roots::list_ghosts`（和の列挙）から引く形にした（`crates/areka-session/src/ghost_call.rs`）＝エイリアスを和の列挙の先頭の層に混ぜれば呼び出しにも効く（触るファイルは増えない）。`multi-ghost-runtime`・`shiori4-api` は着地して重なりから外れた。棚卸㊻のほかの読みは今も同じ＝起動と置き場の解決は `crates/areka-session`、App の記憶は sqlite（`sylphya.toml` は初回に一度だけ取り込む）、手で書く道は `set_property`（Desired Outcome 4 は鍵の表に行を足して `set_property` と環境変数で書く形へ読み替える＝要件の議題）、`ghost-alias-file`（シェルの `alias.txt`＝面の別名）とは語を分ける。
- **触るファイル**: `crates/areka-ghost/src/catalog_roots.rs`（301・`balloons_for` 156・`union` 221 行目）・`catalog.rs`（499・`RootMark` 33・`scan_shells` 192 行目）・`crates/areka-session/src/{roots/mod.rs 49, roots/resolve.rs 286, boot_resolve.rs 674}`・`crates/areka-sylphya/src/store/import.rs`（480）と鍵の表 `keytable.rs`（254）・`crates/areka/src/install/destination.rs`（216・`running_root` 68 行目）・`update/desk.rs`（819）か `update/readonly_refusal.rs`（58）の隣・`crates/areka-parsers/src/package/resolve_shell.rs`（211・`SHELL_ROOT` 27 行目）・`dist/README.txt`（自分の行）。どれも windows-rs-migration の触る一覧に無い。1,000 行に近いものは無い。
- **規模**: 10〜14 のまま。
- **先に要るもの**: 働きの依存は無い（先頭）。ぶら下がる未完了は 0 本。重なり: `master-folder-resolve`（`boot_resolve.rs`・`update/desk.rs`）・`config-parse-diagnostics`（`catalog.rs`・`package/`）。依存の追加・emo-text の新しいファイル・人の手・静かな机は要らない。
- **優先度の区分**: A のまま（起票の出どころが開発者の依頼）。
- **要件定義のモデル**: Opus のまま（隠す形・書かない守り・更新を断る形の前例が在る）。
- **分割の案**: なし。
- **見つけた穴・古くなった記述**: バルーンを探す順が 3 段（エイリアス・ゴーストの中・置き場の並び）になり、エイリアスとゴーストの中のどちらを上にするかが決まっていない＝要件の議題。本文 Problem の 2 つ目（起動の引数のパスは目録の外）は古い（`--ghost <パス>` は親を `RootMark::Temporary` の置き場として先頭に足す）。環境変数の上書きは `roots/mod.rs` の `AREKA_ROOT` の読み口が前例。
- **v0.2.0 の間の割り込み**: 可（触るファイルが windows-rs-migration の一覧にも `Cargo.toml` にも無く、`windows` を新しく使わない＝環境変数は std・探す段は純粋。同じウェーブの `seriko-legacy-pattern-format`・`sakura-raise-directive` とも重ならない）。
