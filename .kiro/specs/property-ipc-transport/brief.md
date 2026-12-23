# Brief: property-ipc-transport

> 起票: 2026-09-11（棚卸⑬・`property-query-channels` の分割 ⑵ を独立 spec に切り出し）。親 brief の「経路 6（非スクリプト同期読み）の輸送路のライブ実測と裁定（helper との IPC 運搬 or 登記付き先送り）」と「経路 5（`.ext.*` 逆方向イベント）の語彙登記」を本 spec が引き継ぐ。親 spec はスクリプト経路（1〜4）に専念し、areka-shiori-* の crate には触れない。

## Problem

里々の `get_property` 関数（Mc172-1+）等、**さくらスクリプトを経由しない同期のプロパティ読み**の輸送路が ukadoc スナップショットに記載されていない（`EXECUTE`／`GetProperty` は 0 ヒット）。areka の helper との IPC はプロパティを運ばず（ワイヤタグは Hello/Load/Request/Response/Unload の閉集合・`crates/areka-shiori-host-ipc/src/lib.rs`）、`IShioriHost::GetProperty/SetProperty`（`crates/shiori-abi/src/interface.rs`）の実装 3 つのうち sylphya に繋がるのは env-gate デモ経由の 1 つだけで、本番 emo2（`ShioriWiring::Helper`）には読み口が無い。里々／YAYA が同期読みを使うなら、この経路が無い限り互換が成立しない。

## Current State

2026-09-11 実測（親 brief 棚卸⑫アンカーの再測定・全命中）:
- `areka-shiori-host-ipc/src/lib.rs` のワイヤタグは閉集合（property 0 件・3 crate とも）。
- `shiori-abi/src/interface.rs` の `GetProperty`／`SetProperty`。実装 3 つ＝`ShioriHostSink`（`crates/areka/src/shiori_host.rs`・sylphya 接続済み・`main.rs` の env-gate デモ経由）・`InProcHost`（`crates/areka-ghost/src/shiori_inproc.rs`・非接続 `RefCell<HashMap>`）・本番 Helper（読み口なし）。
- `.ext.*`（`activeghostlist`／`pluginlist`・2.7.85）の逆方向イベント `property.get`／`property.set` は sylphya に名前だけ予約済み（`dotted.rs`）。

## Desired Outcome

輸送路が**実測で確定**している（ukadoc ライブ／SSP の挙動・里々／YAYA の実装のどれが SHIORI 側から何を呼ぶか）。確定した輸送路が helper との IPC で必要なら、`Hello…Unload` の閉集合に property 往復のタグを足し、helper→host→sylphya の読み書きが本番配線（`ShioriWiring::Helper`）で成立する。不要または不明なら、完全語彙＋縮退シーム＋本 spec への登記で先送りを閉じる（「登記付き先送り」）。

## Approach

⑴ 輸送路の調査（要件フェーズ・**ライブ正典なしに設計しない**）→ ⑵ 裁定（IPC 運搬 or 先送り）→ ⑶ 運搬なら IPC タグ追加＋`IShioriHost` の本番実装＋決定論檻（偽境界・x64）。`.ext.*` は語彙登記のみ（発火条件が多重ゴースト／プラグイン基盤＝`property-catalog-lists` の解禁と連動）。

## Scope

- **In**: 経路 6 の輸送路のライブ実測と裁定／（運搬する場合）helper との IPC のタグ追加・helper／host 両側の実装・本番 `ShioriWiring::Helper` の読み口／`.ext.*` 逆方向イベントの語彙登記。
- **Out**: スクリプト経路 1〜4（親 spec）／台帳（`sylphya-set-ledger`）／値の木（tree・catalog）／MAKOTO の第 2 helper（`makoto-dll-host`・同じ areka-shiori-* の crate を触るため**直列**）。

## Boundary Candidates

- 調査＋裁定（文書のみ）と、運搬の実装（コード）の 2 段。裁定が「先送り」なら 1 段目で完了する。

## Out of Boundary

- SHIORI/3 の `Charset` 交渉（`charset-canon`・先に着地）。

## Upstream / Downstream

- **Upstream**: `charset-canon`（areka-shiori-client の `shiori3.rs`／`client.rs` を先に改変・本 spec は着地後に rebase）・`host32-window-thread-pump`（`parent_window.rs`・同 crate）・完了 `host32-ipc`／`host32-shiori-load`／`host32-request`／`host32-lifecycle` の 4 本。
- **Downstream**: 里々／YAYA 互換・`makoto-dll-host`（areka-shiori-* の crate の後着）。

## Existing Spec Touchpoints

- **Extends**: `property-query-channels`（分割元・⑵ を引き継ぐ）。
- **Adjacent**: `makoto-dll-host`（areka-shiori-* の crate 共有＝同居不可）・`property-catalog-lists`（`.ext.*` の発火条件）。

## Constraints

- 編集集合の見込み: `crates/areka-shiori-host-ipc/src/lib.rs`・`crates/areka-shiori-client/src/`・`crates/areka-shiori-host/src/`・`crates/shiori-abi/src/interface.rs`・`crates/areka/src/{shiori_host,main}.rs`・`crates/areka-ghost/src/shiori_inproc.rs`。W14 の `property-query-channels` とは `areka-ghost` crate 同居・別ファイル（channels は `prop_sink.rs`／`runtime.rs`）。
- 常時テストは x86 を避け偽境界で純 x64 決定論（記憶 prefer-x64-fake-boundary-tests-not-x86）。実機は i686 helper を先ビルド。
- **要件定義は Fable**（輸送路が未確定で、snapshot に無い一次資料の読みと 2 案の裁定が要る）。


---

## 2026-10-02 棚卸⑳の再測定（main `03e8d7d6`・α 完成宣言の後）

- 優先度 低。前提（`charset-canon`・`host32-window-thread-pump`）は完了済み。通信の札（Hello/Load/Request/Response/Unload）は変わっていない。
- **縮める**: SHIORI/3 にベースウェアへ問い合わせる正典の道は無い見込みで、答えは「登記して先送り」か「SSTP 経由」になりそうである＝**最初の 1 段（調べて裁定する・文書だけ）で終わる形にする**。輸送を作ると決まったときだけ M。`makoto-dll-host` と同じクレートを触るので同時に走らせない。`main.rs`（946 行）を触りうる。


---

## 2026-10-04 棚卸㉑の再測定（main `634032f6`・C2 の着地の後）

- 規模: 1 段目（調べて裁定・文書だけ）で終わるなら XS〜S（2〜4 タスク）。輸送を作ると決まったときだけ M（10〜14）。切る: なし（前回の「1 段目で終わる形」のまま）。
- 前提の状態: `charset-canon`・`host32-window-thread-pump` は着地済み。
- 崩れた前提／古くなった位置:
  - 通信の札 `crates/areka-shiori-host-ipc/src/lib.rs` の `MsgTag` は Hello／Load／Request／Response／Unload の 5 つのまま。`crates/shiori-abi/src/interface.rs` の `GetProperty`／`SetProperty` も変わらない。
  - `crates/areka/src/main.rs` は 957 行（前回 946・上限まで 43）。輸送を作る場合に `main.rs` を触ると上限に当たる＝結線は `ghost_session.rs` か `areka-ghost` の側へ置く。
  - 外から読む道として `mcp-get-property`（C3-⑦・SSP MCP の `get_property`）が別に作られる。これは開発者向けで、SHIORI から読む道ではない＝本 spec の裁定の材料に「同期で読みたいゴーストには何があるか」を足すだけで、役割は重ならない。
  - `.ext.*` の逆向きのイベント `property.get`／`property.set` の網羅台帳の持ち主は、まだ `property-query-channels`（`shiori.toml`）。棚卸⑬で本 spec へ移した語彙なので、1 段目の文書で台帳の持ち主も直す。
- 触るファイル（並走の照合用）:
  - 1 段目: `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/shiori.toml`（2 行の持ち主）だけ
  - 輸送を作るなら: `crates/areka-shiori-host-ipc/src/lib.rs`・`crates/areka-shiori-client/src/`・`crates/areka-shiori-host/src/`・`crates/shiori-abi/src/interface.rs`・`crates/areka/src/shiori_host.rs`・`crates/areka-ghost/src/shiori_inproc.rs`
- 議題（答えで作業が変わるものだけ）: なし（1 段目の裁定そのものが本 spec の仕事）。
- 見つけた穴: 上の網羅台帳の持ち主のずれ（実害なし）。並走の照合: 1 段目は文書だけ＝どの spec とも並べられる。輸送を作るなら `makoto-dll-host`・`property-query-channels`（`SenderType` のため `areka-shiori-client` を触る）と同時に走らせない。

## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: 1 段目（調べて裁定・文書だけ）XS〜S（2〜4）／輸送を作るなら M（10〜14）。切る: なし。
- 前提の状態: 前提は無い＝いつでも着手できる（段は据え置きのまま）。
- 崩れた前提／古くなった位置:
  - 通信の札 `crates/areka-shiori-host-ipc/src/lib.rs` の `MsgTag`（5 つ）・`crates/shiori-abi/src/interface.rs` の `GetProperty`／`SetProperty` は変わらない。`crates/areka/src/main.rs` は 953 行（`mcp-log-history` が記録の初期化を `log_history::init()` へ移して −4）。
  - 外から読む道 `mcp-get-property`（✅ 10-04）は着地した。開発者向けで、SHIORI から読む道ではない（前回どおり役割は重ならない）。
  - 10-05 起票の `mcp-shiori-query` は「MCP からゴーストへ問う」（areka → SHIORI の向き・`X-MCP-PassThru-*`）で、本 spec の「SHIORI から areka へ問う」とは向きが逆＝重ならない。裁定の文書に「ゴーストへ問う道はこちら」と書き分けておくと迷わない。
  - 網羅台帳 `shiori.toml` の `property.get:1`・`property.set:1` の持ち主は今も `property-query-channels`（前回どおり・1 段目で直す）。
- 触るファイル: 1 段目＝`doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/shiori.toml`（2 行）。輸送を作るなら前回の一覧どおり（`areka-shiori-host-ipc`・`areka-shiori-client`・`areka-shiori-host`・`shiori-abi`・`crates/areka/src/shiori_host.rs`・`crates/areka-ghost/src/shiori_inproc.rs`）。
- 議題（答えで作業が変わるものだけ）: なし。
- 見つけた穴: なし（台帳の持ち主のずれは前回の記録どおり）。

## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- **前提の変化**: 無し（据え置きのまま）。通信の札（`crates/areka-shiori-host-ipc/src/lib.rs` の 5 つ）と `crates/shiori-abi/src/interface.rs` の `GetProperty`／`SetProperty` は `f26aa1c1` からの変更 0。`crates/areka/src/main.rs` は 950 行。10-10 起票の `shiori4-api` が、32bit の DLL からの台本を通さない読み取りを「本 spec の持ち物（据え置き）」と名指しし、areka-shiori-client の列で本 spec の後ろに並ぶと書いた＝1 段目の裁定の文書は、向こうの「プロパティへの入口の整理」の材料にもなる。
- **触るファイル**: 1 段目（調べて裁定・文書だけ）＝`doc/COMPAT_ARCHITECTURE.md` §8・台帳 `shiori.toml` の 2 行。輸送を作るなら前回の一覧どおり。
- **規模**: 1 段目 XS〜S（2〜4）／輸送を作るなら M（10〜14）。**分割の案**: なし。
- **先に要るもの**: なし。1 段目はどの spec とも重ならない。
- **優先度の区分**: D（据え置き）。**要件定義のモデル**: 着手するなら Fable（正典に無い道の読みと 2 案の裁定）。
- **見つけた穴・古くなった記述**: 網羅台帳 `shiori.toml` の `property.get:1`・`property.set:1` の持ち主は今も `property-query-channels` のまま（この棚卸では台帳を直していない）。本 spec の 1 段目か、先にその行を触る spec が、数の欄と一緒に本 spec へ直す。

## 2026-10-23 `shiori4-api` の書き直しによる持ち分の変更

- SHIORI4 の正本が COM の `IShioriHost`（`crates/shiori-abi/src/interface.rs` の `GetProperty`／`SetProperty`）から、C ABI の `ekicyou/shiori4` の `host.request`（`ID: getproperty`／`ID: setproperty`・合意した推奨で確定は開発者）へ移った。`crates/shiori-abi/` は `shiori4-api` で消す案（開発者の判断待ち）。
- **持ち分**: 同じプロセスの v4 DLL のプロパティの読み書きは `shiori4-api` が持つ。この spec は **32bit の SHIORI/3.0 の DLL（helper の道）の、台本を通さない読み取りの輸送**だけを持つ。上の「`IShioriHost` の本番実装」「`crates/shiori-abi/src/interface.rs`」を触る見込みは外れる。輸送を作るなら、helper の側の受け口は shiori4 の `getproperty`／`setproperty` と同じ名前と応答の形に揃えるのが筋（着手のときに決める）。
- **同日の追記（別プロセス）**: 開発者の決定「SHIORIの実体は別プロセスで動かすこと」で、v4 の SHIORI も helper のプロセスで動く。`shiori4-api` は helper と親の間の IPC に、同期の問い合わせ（`getproperty`／`setproperty` など）とその答え・post・log の札を足す。この spec が輸送を作ることになったら、その札と問い合わせの形を使う（先に着手した方が札の番号と形を決め、後の方はそれに乗る）。

## 申し送り（shiori4-com-retire より）

- `crates/shiori-abi/`（COM の `IShiori`／`IShioriHost`、`interface.rs` の `GetProperty`／`SetProperty`）と `areka-ghost` の `InProcHost`（`shiori_inproc.rs`）は消えた。本文の「変わらない前提」「触るファイル」に挙がる `crates/shiori-abi/src/interface.rs` は無い。SHIORI4 のプロパティの読み書きは shiori4 の `host.request`（helper 越し）で、受け側は `GhostHostSink`。
- 見直しが要る論点: 輸送を作るときの編集集合と、プロパティの実装の数（今は `ShioriHostSink` と v4 の受け側）。参照先は `.kiro/specs/completed/shiori4-com-retire/design.md` の Boundary Commitments。

## 申し送り（`ghost-fmo` より・2026-12-24）

- `ghost-fmo` の後は、SHIORI に窓の番号の知らせ（`hwnd`）が届く。SHIORI が自分の窓へ送って同期で値を読む場面が起きうるので、この spec の調べの材料にする。
- 出どころ: `ghost-fmo/design.md`「ほかの spec との順」。
