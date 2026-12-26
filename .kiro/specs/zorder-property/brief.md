# Brief: zorder-property

> **種別**: 追跡 spec（正典先送り 4 点セット＝完全語彙＋縮退シーム＋**追跡 spec＋roadmap 明記**）。sylphya（統一プロパティシステム）＋ zsp グループ台帳の帰属。
> **源**: `areka-P0-scope-zorder-pinning`（zsp）要件 13。2026-08-27 の zsp 要件ディスカッション議題 3 で「追跡先の実在検証＝拾い手ゼロ」と判定され、開発者裁定「今作っておくべき」により即日起票。
> **着手ゲート**: **M1 外（M2 解禁ゲート棚）**。`currentghost` 配下プロパティの実導出を解禁する時、または実ゴーストが本プロパティを使うことが実測された時に解禁。

## Problem

ukadoc プロパティ **`currentghost.seriko.zorder`**（SSP 2.8.78・[SET有効]）は、現在の zorder 設定状態のスクリプトからの読み書きを定める。zsp（M1）はタグ `\![set,zorder,...]`／`\![reset,zorder]`／descript `seriko.zorder` の 3 入口を実装するが、**プロパティの読み書きは実装しない**（zsp 要件 13.1）。放置＝手抜きにせず、後続が実装できる完全な仕様をここに台帳化する。

## 完全語彙（ukadoc 2.8.78・zsp brief:18 から転記）

- **読み**: 現在の設定状態を返す。グループ内は**カンマ区切り**・グループ間は**セミコロン区切り**・要素は**手前から順**。
- 明示モード `s0,b0,s1;s2,b2` と数値モード `0,1;2,3` は**排他**（混在不可）。
- **書き込み**: 現在の設定の**完全置換**（タグ `\![set,zorder]` がグループを追加式に足すのと異なる）。
- **空文字列**の書き込みで全解除。
- 要素 **2 個未満**のグループは無視。

## Current State（2026-08-27）

- 縮退シーム: sylphya の `currentghost` 配下は M1 では NOT_FOUND 応答＝**何も実装しないことで現行どおりの応答が成立**（zsp 要件 13.2）。
- sylphya の SET 有効プロパティ一覧（`crates/areka-sylphya/src/vocab/dotted.rs`・21 項）に `seriko.zorder` は**入れない**（zsp 議題 3 裁定＝動かない名前の先行登録はしない。本 brief が語彙の正本）。
- zsp が着地させる**グループ台帳**（areka 側・scope／窓種別のまま保持）が、本プロパティの読み書きの唯一の情報源になる想定。

## Desired Outcome

（解禁時）読み＝グループ台帳の現在状態を上記の正典書式へ直列化して返す。書き＝完全置換としてグループ台帳へ反映し、タグと同じ検証規則（モード混在拒否・重複拒否・2 個未満無視など＝zsp の解釈純関数）を通す。

## Approach

- zsp のトークン解釈（parse）と対になる直列化（serialize）を足し、往復（parse→serialize→parse が恒等）を決定論テストで固定する見込み。
- 「名前で引ける値は 1 機構」（sylphya）に従い、バッキングは zsp グループ台帳＝可視性状態の二重帳簿を作らない先例（balloon-visibility R7.5）と同型。

## Scope

- **In**: プロパティ読み書きの実導出・SET 有効一覧への追加・書式検証規則の zsp との共有・タグ入口との整合（プロパティ書込後の是正発火）。
- **Out**: タグ／descript 入口（zsp で完成・不変）・窓の是正機構そのもの・他の `currentghost.*` プロパティ。

## Upstream / Downstream

- **Upstream**: `areka-P0-scope-zorder-pinning`（グループ台帳・解釈純関数・COMPAT §8 登記）＝**2026-09-02 完了・`.kiro/specs/completed/areka-P0-scope-zorder-pinning/`**。⚠着手前に `currentghost-property-tree` との**二重所有裁定**〔`currentghost.seriko.zorder` を本 spec が単独で持つのか、プロパティ樹 spec が一括で持つのか〕を 1 度で決めること（roadmap M2 ゲート節に持ち越しを登記済み）。
- **Downstream**: M2 互換面拡大の各ゴースト適合。

## Constraints

- M1 では着手しない（`surfaces-basepos`・`balloon-canon-residue` と同じ M2 解禁ゲート棚）。
- zsp の COMPAT §8 登記と本 brief は相互参照で重複記載しない（語彙の正本は本 brief）。

---

> **📌 2026-09-02 棚卸⑫**——上流 zsp は **完了**（PR#126・09-02）＝`.kiro/specs/completed/areka-P0-scope-zorder-pinning/`（本文の `zsp brief:18` 参照は移動後パスで再確認）。`dotted.rs` 21 項に `zorder` 不在（grep 0）・件数檻 `:191`＝一致。
> **⚠ 二重所有は三重所有だった**: `currentghost-property-tree`（`seriko.*` 14 項一括）に加え **`property-query-channels`** も「SET 台帳 21→26 の追随に `seriko.zorder`・`seriko.sticky-window` を含む（SET 経路の所有者として）」を In に掲げる。本 brief の「dotted.rs に入れない・本 brief が語彙の正本」と食い違う。**棚卸⑫の推奨＝切り出し**: 値の導出（parse の対＝serialize・往復恒等）は本 spec 単独／tree は `seriko.*` から `zorder` を除外／**`SET_EFFECTIVE` の 1 行は channels⑶（台帳スライス・S）が持ち本 spec は台帳に触れない**。完了 spec zsp 要件 13.3/13.4 の追跡先は本 spec 単独と記録済み。裁定は着手前に 1 度（roadmap 干渉台帳）。zsp 残件 B-4 のうち **13.3/13.4 の檻は本 spec の語彙記録行そのもの**＝実質の受け皿（12.1〜12.4 は `zorder-chain-residue`）。


---

> **📌 2026-09-11 棚卸⑬（三重所有の仮裁定）**——`currentghost.seriko.zorder` の所有は **値の導出（parse／serialize・往復恒等）＝本 spec 単独**・**SET 台帳行（`SET_EFFECTIVE` の `seriko.zorder`／`seriko.sticky-window`）＝`areka-P0-sylphya-set-ledger`**（`property-query-channels` ⑶ から独立）・**`currentghost-property-tree` は `seriko.*` から `zorder` を除外**。本 spec は `dotted.rs` に触れない（brief 本文の「dotted.rs に入れない」はそのまま・台帳行は set-ledger が置く）。編集集合の主戦場を明記: `crates/areka/src/placement/zorder_group_ledger.rs`（zsp グループ台帳・解釈純関数）＋`doc/COMPAT_ARCHITECTURE.md` §8。編成＝**W15**（`sylphya-set-ledger` W13・`property-query-channels` W14 の後）。規模 S・要件定義は Opus。

> **📌 2026-09-17 `areka-P0-sylphya-set-ledger` が **完了**（PR#151・`.kiro/specs/completed/areka-P0-sylphya-set-ledger/`）**——上の 09-11 の注記の「SET 台帳行（`SET_EFFECTIVE` の `seriko.zorder`）＝`sylphya-set-ledger`」は**開発者裁定 2026-09-13 で覆った**。`currentghost.seriko.zorder` は**語彙台帳の行も値の導出もともに本 spec が持つ**（先送り維持＝sylphya の語彙表へ名前だけの先行登記もしない・`SET_EFFECTIVE` は 21→**25** で `seriko.zorder` を含まない）。`seriko.sticky-window` の行だけが `sylphya-set-ledger` に登記された。本文 brief:22 の「21 項」は現在 25 項。調査台帳 `property.toml` の本項目の担当欄は本 spec 名で記入済み。記録の正本は `doc/COMPAT_ARCHITECTURE.md` §8 の【所有の相互参照】行。⚠ 先送りの見張り `crates/areka/src/placement/zorder_property_deferral_tests.rs` の the_property_system_sources_never_mention_the_name は `crates/areka-sylphya/src` 全ソースを `zorder` の小文字部分一致で走査する＝本 spec が語彙表へ登記するときはこのテストを同じ変更で改める。

## 前提（window-snap-other-windows の実装から）

- `wire_zorder_pair`（`crates/areka-placement/src/spawn.rs`）が `FrameFinalize` に載せる順は、`establish_owner_links` → `apply_window_band` → `apply_window_beside` → `apply_zorder_pair_maintenance` → `apply_zorder_chain` → `recheck_window_beside` の 6 本。
- `crates/wintf/src/ecs/window/window_beside.rs` は `window_band.rs` の OS の口（`os_top`・`os_next`・`os_in_band`・`os_is_other_app`・`os_write`）と `write_band` を共有する。テストの偽の画面は `window_band_test_support.rs` に在る。
- ゴーストがほかの窓に座っている間は、そのゴーストの窓の一式を相手の直上か直下に保つ。相手の事実を読み直したとき、帯の指令や鎖の計画の変化があるとき、重なりの変化が知らされたときに確かめて、違えば直す。書いても望みの順にならなかった項目は、重なりの変化の知らせだけでは書き直さない。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- **前提の変化**: 先に要るもの（`currentghost-property-tree`・`property-query-channels`・`property-name-case-fold`）は全部着地した。働きの上の待ちは無い。
- **正典が増えた（ukadoc の MCP・12-23）**: SSP 2.9.35 で `front`・`back` の形（`front,0,1;back,3`）が加わった。この形は 1 要素でもよく、ほかの形と混ぜると後に書いた方になる。設定が 1 つも無ければ値なし。空の文字列を書くと「すべてのZオーダー設定が解除される」。読んだ値を書き戻せば元に戻る。上の「完全語彙」は 2.8.78 の分だけ。
- **穴**: areka のタグ `\![set,zorder]` と descript の `seriko.zorder` は `front`・`back` を受けない。持ち主の spec も無い。本 spec が足すか、別に起票して本 spec は今の 2 つの形だけにするかを要件で決める（足すなら規模が増える）。
- **読む側**: `SylphyaReader::register_pull`。台帳は UI の側に在るので、読み手は写しから答える。
- **書く側**: `RuntimeCommandSink` は消えた。`SET_EFFECTIVE` に載せた名前は、鍵の表（`crates/areka-sylphya/src/keytable.rs`）が運行の命令として断る＝載せるだけでは書けない。鍵の表に専用の行を足す形になる。書いた後に席へ知らせる手本は `crates/areka-runtime/src/scaling_write.rs`。
- **台帳**: `crates/areka-placement/src/zorder_group_ledger.rs`（729）へ移った。`rebase_descript`（descript の組の取り替え）が増えた。文字列へ戻す関数と、全部置き換える口は今も無い。
- **触るファイル**: 上の 3 本・`zorder_property_deferral_tests.rs`（`areka-sylphya` の全ソースを `zorder` で走査する見張り＝同じ変更で改める）・`crates/areka-runtime/src/frame/zorder_drain.rs`（372）・`ghost_session.rs` の登録・`doc/COMPAT_ARCHITECTURE.md` §8・台帳 `property.toml`（1 行）。`crates/areka/src/emo2_boot/` は無くなった。
- **規模**: S〜M（8〜11。`front`・`back` のタグまで持つなら 12〜15）。**先に要るもの**: 無し。`zorder-chain-residue` の B-4（文書の行）は引き取ってよい。
- **優先度の区分**: C。**要件定義のモデル**: Opus。
- **議題**: `front`・`back` を持つか。空の文字列で descript の基本の組も消すか（正典は「すべて」）。

## 申し送り（`script-impact-tiers` より・2026-12-24）

- `script-impact-tiers` が先に着地していたら、`set_property.rs` の `push_write` に、新しい引数 `value` を渡す。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。
