# 設計レビュー: zorder-property

> 2026-12-23。`design.md` の主張を、`research.md` ではなく作業ブランチのソースで確かめた。
> Linux 上で読んだだけなので、ビルド・テスト・実機の動きは**未確認**である。パスの `crates/` は省く。

## まとめ

台帳を錠つきで共有し、指定が届いた時点で当てる設計は、今の作りに無理なく入る。待ちの輪は見つからず、起動の順・SHIORI だけの読み直し・複数のゴースト・終了のどれでも設定は失われない。直す必要があるのは調査台帳の扱い 1 件で、骨組みには影響しない。

**判定: GO**（重大な指摘 1 を、タスクを作る前に `design.md` へ反映する）

## 重大な指摘

### 🔴 指摘 1: 調査台帳を `implemented` にすると、証拠と報告が足りず検査が落ちる

- **問題**: 「変える文書」は、`property.toml` の状態を `implemented` にするとだけ書いている。このリポジトリの決まりでは、ほかに次の 2 つが要る。
  - `implemented` の行には、ソースの定義箇所に正典の URL を 1 行で置く（`doc/ukadoc-coverage/README.md` の 3 章）。無いと `ImplementedWithoutEvidence` になる。設計は、どこにも URL を置くと書いていない。
  - 状態を変えると、件数を載せた `doc/ukadoc-coverage/report/property.md` が古くなり、`DomainReportStale` になる。設計の表にこのファイルは無い。
- **状態の語も合わない**: 正典の項は `front`・`back` の形も定めるが、本 spec は断る。README は「動くが正典どおりではない」状態を `degraded` と定めているので、`implemented` は実際の動きより良く見える。
- **影響**: `ukadoc-survey` の整合の検査（`ukadoc-survey/tests/consistency/`）が赤になる。要件 6.3 の「実際の動きに合わせる」も満たさない。
- **直し方**: 状態は `degraded` のままにし、注記だけを「数字の形と明示の形は読み書きできる。前後の形は断る（`zorder-front-back` が持つ）」へ改める。`implemented` への変更は `zorder-front-back` に任せる。URL は今回 `fast_home_entry` の名前の形の隣に置く（先例は `areka-session/src/ghost_session_scope_scale.rs` の `wire`）。報告は `report` と `report-summary` で作り直し、差分が在れば含める。
- **対応する要件**: 6.3
- **設計の場所**: 「変える文書」の表の 2 行目

## 確かめた点

### 錠と待ちの輪

台帳の錠を取るスレッドは次のとおりで、設計の表には kanade と dispatcher が抜けている。

| スレッド | 台帳の錠を取るとき | ほかに待つ物 |
|---|---|---|
| 台本 | タグ、`\![get,property]` の読み | `settle`（錠の外） |
| kanade・dispatcher（表に無い） | `%property[…]` の読み（`areka-ghost/src/runtime.rs:776-777`、`sylphya_wiring.rs` の `fill_property_vars`） | `settle`（錠の外）。dispatcher は台本のスレッドの終わりも待つ（`dispatcher.rs` の `close_active_if_any`） |
| SHIORI | `GetProperty` の読み | 番人（錠の外） |
| 番人 | 書き込み | ファイル（錠の外） |
| UI | 毎フレームの相、シェルの切り替え、MCP の読み | 番人（錠の外）。終了のときは kanade などの終わり |

- 待ちは UI → kanade・dispatcher → 台本 → 書きの列 → 番人 → 台帳の錠 の一方向である。書きの列と番人は、台本・dispatcher・kanade・UI のどれも待たない（`prop_write_queue.rs`、`areka-sylphya/src/guardian.rs`）。輪はできない。
- 番人の書き込みは、ファイルの書きが錠に当たって列に残っていても先に片づく（`guardian.rs` の `run`・`write`）。`settle` が書きの期限の 1 秒まで延びる道は、ふだんは無い。1 回の書き出しにかかる時間は未確認で、設計が測ると決めている。
- 記録の層（標準出力・ファイル・履歴・写し）は台帳を触らない（`areka-session/src/log_history.rs:480, 577, 730-744`）。

### 終了のときの待ち

`shutdown` は kanade → dispatcher → … → 書きの列 → 番人の順に待つ（`areka-ghost/src/runtime.rs` の `shutdown`）。dispatcher が台本のスレッドを待つ間、書きの列と番人は動いているので、`settle` の返事は届く。

### タグを届いた時点で当てること

- 完了 spec `areka-P0-scope-zorder-pinning` の要件に、当てる時点やスレッドの約束は無い。要件 1.4・7.1（窓が無いスコープも組に残し、窓が出たら並べる）は、台帳がスコープを残すので保たれる。
- 完了 spec `areka-P0-shell-balloon-switch` の「台本の組は残し、descript の組だけを取り替える」も、`rebase_descript` を使い続けるので変わらない。
- 前の作りを固定しているテストは、設計が挙げた 2 本のほかに、下の「小さな指摘」の 2 と 3 がある。

### UI スレッドを起こすこと・鎖の公開

- 台帳が UI スレッドの外で変わる道は、タグと書き込みの 2 つだけである。どちらも、変えた後に `TickWaker::wake` を呼ぶ設計になっている。先に起こして変更を見落とすことは無い。
- 相は毎フレーム、台帳から鎖を組み直して前回と比べる（`areka-placement/src/zorder_chain_compose.rs` の `publish_chain_plan`）。指令が 0 件のフレームでも、変わっていれば公開される。
- 同じ並びを書くと組の番号が変わるので公開は起きるが、窓への操作は 0 件になる（`wintf/src/ecs/window/zorder_chain_apply.rs` の `ops.is_empty()` の枝）。要件 2.6 はコードの上では満たす。実際の窓では未確認である。

### 起動・切り替え・読み直し

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime` → `PreparedRuntime::finish`。`wire_runtime` は無い。

- `wire_runtime` は今、`boot_runtime` の後に `set_descript_base` を呼び、これが台帳を空にする（`areka-runtime/src/lib.rs:695, 723`、`zorder_group_ledger.rs` の `set_descript_base`）。据える所を前へ移す変更は必要で、正しい。
- 番人を起こした直後に登録すれば、SHIORI も台本も書きの列もまだ動いていない（`runtime.rs` の `boot_wired`）。
- SHIORI だけの読み直しは、残してある `CueSinkSources` から `boot_runtime` を呼ぶ（`areka-session/src/ghost_session_runtime.rs`）。同じ台帳が新しい番人に登録される。
- ゴーストごとに台帳も番人も別なので、ほかのゴーストの窓には効かない（要件 2.8）。

### 要件

指摘 1 の 6.3 を除き、どの受け入れ条件にも満たす手段が設計に在る。3.1 と 3.8 のうち空の組の扱いだけは、書き方があいまいである（小さな指摘 1）。6.7 は実機の確かめなので未実施である。

## 良い点

1. **読む値と効く設定が同じ物である。** 台帳を直に読むので、書いた直後の読み（要件 5.4）も、書き込みの後のシェルの切り替え（要件 4.5）も、別の仕組みを足さずに決まる。
2. **判定を二重に作らない。** 値の読みはタグの `parse_zorder_tokens` を、重なりの判定は `try_add_tag_group` を使う。タグとプロパティで決まりがずれる心配が無い。

## 小さな指摘

1. **空の組の記録**: 読みの判定の順 4 は「空でない組」だけを扱い、空の組を `ignored` と `reasons` に入れるとは書いていない。要件 3.1・3.8 では無視した組として記録が要る。「空の組は `TooFewElements { count: 0 }` として入れる」と書き足す（例 `0,1;` は 2 番目の組を無視した warn が 1 件）。
2. **記録の出口を見張るテスト**: `areka-runtime/src/frame/zorder_drain_tests.rs` の `this_phase_emits_no_records_of_its_own` は、`zorder_drain.rs` と `zorder_descript.rs` だけを見る。当てる関数が `zorder_apply.rs` へ移ると、緑のまま見張りから外れる。対象に `zorder_apply.rs` を足す。
3. **無くなる失敗のテスト**: `zorder_cue_tests.rs` の `disconnected_receiver_is_recorded_and_does_not_panic` は、線が無くなると起こらない場合を見ている。消すと書く。`the_zorder_wake_is_marked_after_the_self_selection` は `self.tx.send(` の字面を探すので、`share.with(` に替える。
4. **古くなる説明**: `areka-sylphya/src/vocab/dotted.rs:77-80` は、この名前を「先送り中の 1 行」と書いている。`areka-placement/src/config.rs:112` は、消す `seed_zorder_descript_base` を名指ししている。どちらも「変えるファイル」に無い。
5. **見える範囲**: `apply_descript_base` は `pub(super)` で、`frame` の中からしか呼べない（`frame/zorder_descript.rs`）。`lib.rs` から起動の前に呼ぶには、`pub(crate)` にして `frame` から出し直す必要がある。
6. **記録の見た目**: 「字面は同じ」は本文については正しい。台本のスレッドと番人は `actor` の区間の中で動くので（`areka-actor/src/spawn.rs`）、標準出力とファイルの行にはその区間の名前が付く見込みである（未確認）。「今と変わる点」に 1 行足す。
7. **変わる範囲の言い方**: 切り替えとの前後が変わるのは、「同じフレームに届いたタグ」だけではない。前のフレームの相の後に届いたタグと、窓が無い間にためていたタグも当たる。
8. **シェルの読み直し**: シェルの読み直しと、シェルかゴーストの descript の読み直しも、シェルの切り替えと同じ道を通り、descript の組が戻る（`areka-session/src/reload.rs:580-595`、`areka-runtime/src/frame/switch.rs:751`）。空文字列を書いた後も同じである。互換の記録に載せる。
9. **錠の表**: kanade と dispatcher の行を足す（上の表のとおり）。

## 次の手順

1. 設計ディスカッションで指摘 1 の状態の語（`degraded` のままにする案）を決め、`design.md` へ反映する。小さな指摘もここで直せる。
2. `design.md` の Open Questions 6 件は、どれも仮定のままで要件に反しない。同じ場で承認を取る。
3. 承認の後に `/kiro-spec-tasks zorder-property` へ進む。
