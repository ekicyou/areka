# 差分の分析: balloon-canon-residue

2026-12-23 に、コミット `7a03ee4` のコードを読んで書いた。Linux のクラウドの環境で読んだだけで、ビルド・テスト・実機・SSP は動かしていない。検体は `vendors/sample_ghost/*.nar` を開いて中のファイル名と設定を見た。引用は ukadoc の MCP で原文と照合した。要件はまだ承認されていない。案は並べるだけで、決めは要件と設計の討議に任せる。

行番号はこのコミットのもの。クレート名の先頭の `areka-` は表の中で省く（`seriko` ＝ `crates/areka-seriko/src/`、`placement` ＝ `crates/areka-placement/src/`、`runtime` ＝ `crates/areka-runtime/src/`）。

## 1. 要約

- **出す側を答える口が無い**。左右は `placement` の `resolve_placement_in` の中の局所変数 `on_right`（`resolver.rs` 490 行）で決まり、結果の `ScopePlacement` に残らない。要件の「配置の側は、スコープごとの出す側を答える」は、今は満たされていない前提で、新しく作る。
- **面の番号を決める所が 2 か所ある**。seriko の控え `BalloonAsk`（絵）と `BalloonPropsTable`（プロパティ）が、別のスレッドで同じ決まりを別々に計算する。側と既定の面も両方へ渡し、同じ関数で解く必要がある。
- **組の 2 枚で大きさが違うときの位置（要件 6.2）は、今の面の切り替えでも直っていない**。台本の値が無いスコープでは、窓の大きさが変わってもバルーンのずれを解き直さない。この仕様で直す範囲に入る。
- **側と面が堂々巡りする組み合わせは 2 つだけ**で、どちらも「右に出す設定で、組の片方だけが `windowposition.x` に語（`center`・`top`・`bottom`）を書く」ときに起きる。
- **要件に直す所がある**。4.3 と 5.3 が食い違う場面、3.7 と 1.2・1.3 が同時に満たせない場面、8.3 の検体が右に出ない件など。「8. 要件への指摘」に書いた。
- 規模は **L**（9〜13 タスク）、危なさは **中**。決まりは単純だが、4 つのクレートと 3 つのスレッドにまたがる。

## 2. 今の作り

### 2.1 出す側が決まる所

| 段 | 場所 | 中身 |
|---|---|---|
| 設定 | `placement/config.rs` 243 行 | `balloon.alignment` をシェル＞ゴーストで読み、`BalloonSide::{Left, Right, Auto}` にする。書かれていなければ `Left` |
| バルーンの定義 | `placement/scope_windowposition.rs` 76〜133 行 | 面の `windowposition.x` の語を `BalloonXMode::{Side, CenterTop, CenterBottom}` にする |
| 台本 | `placement/script_balloon.rs` 194〜200 行 `overlay_align` | `\![set,balloonalign]` が左右とモードの両方を上書きする。バルーンの定義の後に当たる |
| 解く | `placement/resolver.rs` 475〜513 行 | モードが語なら頭上・足元。`Side` なら左右で、`Auto` はキャラクターの窓の中心が作業領域の中央より左なら右 |

- `Auto` が見るのは窓の実際の位置ではなく、**標準の位置を解き直した仮の X** である（`reseed.rs` 460〜461 行の注記）。実際の窓は、どの作業領域を使うかを選ぶのにだけ使われる。
- 解き直しは起動の 1 回だけではない。`resolve_standard_scopes` は、面の `windowposition` が変わったとき（`face_windowposition.rs`）・`\![set,balloonoffset]` と `\![set,balloonalign]`・台本の値があるスコープのバルーンの大きさの変化・表示倍率の変化（`reseed_scaling.rs`）・シェルの切り替え・バルーン位置初期化で呼ばれる。`resolver.rs` の「判定は初期配置の 1 度だけ」という注記は、今の作りと合っていない。
- そのため `Auto` の側は、別の画面へ動かした後や、前のスコープの面の幅が変わった後の解き直しで替わりうる。検体では `claudia`・`emily4`・`konnoyayame` が `none` を使う。
- 記憶から戻したずらし・利用者が動かしたバルーンは、実際の位置と側が食い違ってよい（印は `BalloonUserMoved`）。側を窓の位置から逆算する作りにはできない。

### 2.2 面が決まる所

```
\b[ID] ─┬─ 台本のスレッド: BalloonFaceCueSink → BalloonPropsTable::note_requested（その場で書く）
        └─ seriko のスレッド: actor.rs 568〜625 行 → refuse_missing_balloon → apply_balloon
             → ShowBalloon → PresentBridge → UI の run_drain_phase → EmoPresenter::apply
             → balloon_face::after_drain → select_balloon_face（定義・印・windowposition）
```

- 面 0 を直に書いている所は、番号を選ぶ決まりを変えると全部見直しになる。

| 場所 | 何をしているか |
|---|---|
| `runtime/frame/attach.rs` 501 行・526 行 | 装着で面 0 を見えないまま出し、面 0 の定義を今の定義にする |
| `seriko/state_balloon_face.rs` 44 行・89 行・97 行 | 戻り先の候補・控えの初めの値・控えが無いときの答えが 0 |
| `runtime/balloon_props.rs` の `install` | 頼まれた面 → 前の面 → 0 → いちばん若い面 |
| `runtime/frame/switch.rs` 854 行 | 表が答えないときの面が 0 |
| `placement/measure.rs` 563 行、`measure_balloon_native`（187 行）、`measure_scope_in_tables`（228 行） | 窓の大きさを面 0 で測る。他の面は焼かない |
| `placement/scope_windowposition.rs` 224 行 | `windowposition` を面 0 から読む |
| `runtime/assets.rs` 627 行 | `\f[disable]` の文字色を混ぜる背景色を、面 0 の原点の画素から採る |

- Status の `balloon(…)` と seriko への窓の知らせは、表示層の `current_surface_id` を読む（`frame/status_report.rs`）。実際の面を出せば、要件 6.4 の Status の側と 2.6 の `dump_balloon` は変更なしで満たされる見込み。
- seriko のバルーンのアニメーションの表は面の番号で引く。番号を seriko より後で読み替えると、面 1 の絵に面 0 のアニメーションが重なる。`crates/areka-emo-compose/tests/fixtures/animated-playback/balloon/` は面 0 が APNG、面 1 が動く WebP で、この食い違いが見える検体になる。

### 2.3 起動の順

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

1. `prepare_ghost_windows_for_shell`（`placement/lib.rs`）: descript を読む → 面 0 で測る → 面 0 の `windowposition` を合流 → 位置を解く。
2. `wire_runtime`（`runtime/lib.rs` 482 行）: 654 行で `prefill_boot_props`、655 行で `send_balloon_faces`、695 行で実行系を起こす。**ここから台本が流れうる**。
3. UI の最初のフレーム: 窓ができ、`run_attach_phase` が面 0 を見えないまま出す。
4. バルーンは、文字が出た巡の `run_balloon_visibility_phase` で初めて見える。

側と既定の面は 1 の終わりで分かるので、2 の実行系を起こす前に seriko とプロパティの表へ渡せる。面の集まりを先に渡す今の作り（`balloon-switch-missing-face`）と同じ道に乗る。要件 1.5 の「最初から合う面で見せる」は、3 で合う面を選べば満たせる。

### 2.4 1 フレームの中の順

`frame.rs` の並びは、取り出し（272 行）→ 切り替え → 可視性（286 行）→ 窓の大きさの照合（291 行）→ 位置の指令の取り出し（310 行）→ 文字の拡大率（338 行）→ 文字 → 届け（345 行）である。

- `\![set,balloonalign]` は位置の指令の線で届き、310 行で当たる。`\b[ID]` は seriko を通る別の線で届き、272 行で当たる。台本の順は 2 本の線の間では保たれない。
- 位置の指令は、そのスコープのキャラクターが初めて表示されるまで預かられる（`frame/move_hold.rs`）。台本の頭に書いた `\![set,balloonalign]` は、`\s` の表示の後に当たる。
- 面を替えると、272 行の中で `select_balloon_face` が `apply_face_windowposition` を呼び、**窓がまだ前の大きさのまま**標準の位置を解く。大きさが変わるのは 291 行である。

### 2.5 大きさが変わったときの位置

`reanchor_after_balloon_resize`（`script_balloon.rs` 606 行）は、台本の値が無いスコープでは 629 行で何もせずに戻る。窓の大きさだけが左上を固定して変わる（`resize_window_keep_position`）。

- 右に出すとき: 左端が固定なので、横の位置は合う。
- 左に出すとき: 右端がずれる。幅が増えた分だけキャラクターに重なり、減った分だけ離れる。
- 頭上に出すとき: 下端と中央がずれる。

今は `\b[2]` でこの崩れが起きる。この仕様では、既定の面が 2 のとき、起動の最初の表示でも起きる（測りが面 0 のため）。コードを読んだだけの見立てで、実機では確かめていない。

### 2.6 `balloon.defaultsurface` を読める所

- ゴーストとシェルの descript の値は `DescriptSource` の `ghost_kv` と `shell_kv` にもうある。起動の準備・シェルの切り替え（背景で読んだ `source`）・標準の位置の材料（`DefaultPlacementBasis`）の 3 か所で使える。
- 似た読み手が `placement/descript_window_keys.rs` にある（`read_default_surfaces`・`read_balloon_dontmove`・`read_balloon_syncscale`）。`read_balloon_dontmove` は「読めない段は次の段へ進む」形で、要件 5.5 に近い。
- そのまま使えない所が 1 つある。`scoped_entry` は `sakura.` の鍵があれば別名の `char0.` を見ない。`sakura.` の値が読めず `char0.` の値が読めるとき、要件 5.1 と 5.5 を合わせると `char0.` を使うことになる。
- 値を `ScopeConfig` に入れると、解き直しのたびに読み、警告が繰り返し出る（`build_placement_config` は `resolve_scopes` の中で毎回呼ばれる）。要件 5.5 の「1 件」は、起動とシェルの切り替えで 1 回だけ読む形でないと満たせない。
- シェルの切り替えの道は `finish_shell`（`frame/switch.rs` 680 行）と、seriko への依頼 `SerikoReplace::Shell` の 2 本ある。既定の面はどちらにも載っていない。

## 3. 要件と今の物の対応

「在る」＝今の物で足りる。「無い」＝作る。「制約」＝今の作りが縛る。「不明」＝調べが要る。

| 要件 | 使える物 | 差分 |
|---|---|---|
| 1.1〜1.4 | `BalloonFaces`（スコープごとの在る面）・`decide` | **無い**: 側を答える口、組から選ぶ関数、側を seriko とプロパティの表へ渡す道 |
| 1.5 | 2.3 の先渡し・見えないままの確立 | **無い**: 装着の面 0 を選んだ面へ替えること |
| 1.6 | `scope_add::finish_scope`・`attach_scope`・`finish_balloon` | **無い**: それぞれへ側と既定の面を通すこと。足したスコープは `add_scope_windows` が側を知る |
| 2.1〜2.3 | `apply_balloon` の「今の面と同じなら `Unchanged`」 | **無い**: 比べる番号を選んだ面にすること |
| 2.4・2.5 | `resolve_balloon_key` の `Hide`・`NameForm` | 在る |
| 2.6 | 表示層の今の面 | 在る（2.2） |
| 3.1〜3.3 | `apply_script_balloon`・`apply_shell_descript` | **無い**: 側が変わったことに気付く所と、選び直しを起こす所。**制約**: 2.4 の順 |
| 3.4・3.5 | `BalloonUserMoved`・標準の位置から決める作り | 在る。ただし 2.1 の `Auto` の揺れは別の話として残る |
| 3.6 | `ScopeState::Hidden` を保つ `rebase_balloon_faces` | **無い**: 側が変わったときの同じ扱い |
| 3.7 | なし | **無い**: 5 節の決まり |
| 4.1〜4.4 | `refuse_missing_balloon`・`install_balloon_faces`・`resolve_balloon_faces` | **無い**: 番号ではなく組で見ること |
| 4.5 | `balloon_missing`（`seriko/skin_facts.rs`）1 か所を `check_script` と実行時の検出が使う | **無い**: 組で見ること。直すのは 1 関数 |
| 5.1〜5.7 | 2.6 | **無い**: 読み手・運ぶ道・シェルの切り替えでの入れ直し |
| 6.1 | `ScopeBalloonDefinitions::for_face`・`select_balloon_face` | ほぼ在る。設定ファイルの無い面の扱いは 8 節の指摘 5 |
| 6.2 | `reanchor_after_balloon_resize` | **無い**: 台本の値が無いスコープ（2.5） |
| 6.3 | `apply_face_windowposition` の `BalloonUserMoved` の腕 | 在る |
| 6.4 | `BalloonPropsTable`・Status の届け | プロパティの側は**無い**（側を知らない）。Status は在る |
| 7.1〜7.4 | なし | **無い**。**制約**: 2 か所で計算するので、記録はどちらか 1 か所だけが出す |
| 8.1〜8.4 | 検体（下の表）・`balloon_props_display_tests.rs` の実 GPU の足場 | **無い**: テスト。**不明**: 今回は Windows のテストを動かせない |
| 8.5〜8.7 | COMPAT §8 の 171 行・台帳の 4 行 | 実装の後 |

### 検体の中身

| 検体 | 本体側の面 | 相方側の面 | 面ごとの設定 |
|---|---|---|---|
| `areka-balloon.nar` | 0〜3 | 0・1 | 6 面とも有り。左右で `origin.x` と `wordwrappoint.x` が違う |
| `dot_sakura.nar` の `bottle` | 0〜3 | 0・1 | 同上 |
| `emo2.nar` の `emo2-kakukaku` | 0 | 0 | 有り。`windowposition` は数値 |
| `claudia.nar` の `claudia_vertical` | 0・2 | 0・2 | 相方側だけ。descript が `windowposition.x,center` |
| `claudia.nar` の `claudia` | 0〜3 | 0〜3 | 相方側だけ |
| `StayseeBalloon.nar` | 0〜3 | 0・1 | 無し |

`dot_sakura` のシェルは `balloon.alignment` を書いていないので、両方のスコープが左になる。要件 2.2 の場面と合う。`balloon.defaultsurface` を書いた検体は無い。

## 4. 案

4 つの問いに分けて並べる。

### 4.1 側をどう答えるか

| 案 | 中身 | 良い所 | 困る所 |
|---|---|---|---|
| S1 | `ScopePlacement` に側の欄（左・右・頭上・足元）を足し、キャラクターの窓に部品として付ける。`resolver.rs` で 1 回だけ決める | 決める所が 1 つのまま。`balloon-directional-offset-keys` も同じ値を使える | `ScopePlacement` を直に組む所が 約 58 か所（50 ファイル）あり、ほとんどがテスト。全部に欄を足す |
| S2 | 側だけを答える純粋な関数を `resolver.rs` に切り出し、P5 もそれを呼ぶ。部品は据える所（`spawn`・`install_balloon`）が付ける | 既存のテストの組み立てに触らない | 据える所へ側を渡す引数が別に要る |
| S3 | `BalloonFollow` のずれから左右を逆算する | 配置に触らない | 利用者が動かしたとき・`offsetx` が大きいときに誤る。要件 3.4・3.5 を満たせない |

S3 は要件に合わない。S1 と S2 の違いはテストの直しの量と、欄の付け忘れをコンパイルで防げるかである。

据え直しの関数 `reinstall_balloon` を通らない道が 2 つある。利用者が動かしたスコープで面の `windowposition` が変わったとき（`face_windowposition.rs`）と、バルーンをドラッグ中に台本の命令が届いたときである。据える所だけで側を書くと、この 2 つで古い値が残る。解いた結果を必ず書く所を決める必要がある。

### 4.2 番号をどこで選ぶか

**案 A: seriko が選ぶ（今の作りを広げる）**

`SerikoMsg` に「スコープごとの側と既定の面」の知らせを足す。`BalloonAsk` は台本の番号と選んだ面を持ち、`apply_balloon` には選んだ面を渡す。プロパティの表にも同じ知らせを書く。

- 良い所: アニメーションの表・窓の知らせ・`Rebased` の合図・無い面の判定が、選んだ面でそろう。`balloon-switch-missing-face` の前例と同じ形。
- 困る所: 側が変わると、UI → seriko → UI と回って絵が替わる。位置が先に替わり、絵は早くて次のフレームになる。まだ `\b` を受けていないスコープは seriko が面を持たないので、選び直しの指令を出しても「頼んだ」扱いにしない区別が要る。

**案 B: UI が取り出すときに読み替える**

seriko は台本の番号のまま動き、`adapter.rs` か `run_drain_phase` が番号を読み替える。

- 良い所: 側を seriko へ渡さなくてよい。側の変化と同じフレームで絵を替えやすい。
- 困る所: seriko のアニメーションの表が別の面を引く（2.2）。無い面の判定・`Rebased`・要件 2.3 の「同じ組なら替えない」も seriko の番号のまま残り、読み替えを 4 か所以上に入れることになる。

**案 C: seriko が選び、側が変わったときだけ UI も先に出す（A と B の組み合わせ）**

ふだんは案 A。側が変わったときは、UI が同じ関数で選んだ面をその場で出し、同じ知らせを seriko へも送る。

- 良い所: 位置と絵の食い違いを短くできる。
- 困る所: 位置の指令は窓の大きさの照合より後で当たるので（2.4）、その場で出すなら大きさと位置をもう 1 度合わせる。seriko から届く前の面の指令が後から来て、1 回戻る恐れもある。

### 4.3 組から選ぶ関数の置き場所

依存の向きは `placement` → `emo-present` → `emo-compose` ← `seriko`、`runtime` → 全部である。`seriko` は `placement` にも `emo-present` にも依存しない。

| 置き場所 | 使えるクレート | 気になる所 |
|---|---|---|
| `emo-compose` | `placement`・`emo-present`・`seriko`・`runtime` の全部 | 合成のクレートにバルーンの向きの決まりが入る |
| `seriko` | `seriko`・`runtime` | `placement` が使えない。5 節の決まりを `placement` の中で解くなら足りない |
| `emo-present/balloon.rs` | `placement`・`runtime` | `seriko` が使えない。brief が挙げた場所だが、案 A と合わない |

関数の形は「頼んだ番号の列・側・在る面の集まり → 選んだ面と理由」で、4.1・4.3・5.6・7.1 が同じ関数の答えになる。側の型は `placement` の `BalloonSide`（設定の値で、`Auto` を含む）と別に要る。

### 4.4 測りと最初の位置

| 案 | 中身 | 良い所 | 困る所 |
|---|---|---|---|
| M1 | 測りは面 0 のまま。大きさが変わったら、台本の値の有無に関わらず位置を解き直す | 起動の読み込みが増えない。`\b[2]` の今の崩れも直る | 最初に見えるフレームで、可視性の相が大きさの照合より前にある。同じフレームの中で描く前に直るかの確かめが要る |
| M2 | 側と既定の面を先に決め、その面で測る | 窓が最初から正しい大きさになる | 測りの順を変える（キャラクターの大きさ → 側 → 面 → バルーンの大きさ）。`\b[2]` の崩れは別に直す |

M2 だけでは要件 6.2 を満たせない。M1 の解き直しはどちらでも要る。

## 5. 面 → `windowposition` → 側 → 面 の堂々巡り

側は面ごとの `windowposition.x` の語で変わり、面は側で変わる。設定の左右を B、面の定義が語を書くかを「数」（数値か未指定）と「語」で書くと、次のようになる。頭上・足元を偶数とする仮の決めを使った。

| B | 偶数の面 | 奇数の面 | 落ち着く先 |
|---|---|---|---|
| 左 | どれでも | どれでも | 偶数の 1 つ |
| 右 | 数 | 数 | 奇数の 1 つ |
| 右 | 語 | 語 | 偶数の 1 つ |
| 右 | **語** | **数** | **2 つある**（偶数で頭上・奇数で右）。前の面で答えが変わる |
| 右 | **数** | **語** | **無い**（偶数なら右 → 奇数、奇数なら頭上 → 偶数） |

- `\![set,balloonalign]` が効いているスコープでは、台本が語を上書きするので堂々巡りは起きない。
- 数値の `windowposition.x` と面の大きさは側を変えない。`Auto` が見るのもキャラクターの幅だけである。
- 組の片方しか無いバルーンは候補が 1 つなので落ち着く。
- 太字の 2 行に当たる実物は、手元の検体に無い。同じ組に片方だけ語を書いた物が無いため。

決め方の候補を挙げる。

| 案 | 中身 | 結果 |
|---|---|---|
| L1 | いつも偶数の面の定義で側を決め、その側で面を選んで終わる | 前の面に左右されない。最後の行では奇数を選び、その面の語で頭上に出る（1.3 と合わない） |
| L2 | B に合う面から始め、その面の語で側が変わったら 1 回だけ選び直して終わる | 前の面に左右されない。4 行目は奇数で右。最後の行は偶数で右に出る（1.2 と合わない） |
| L3 | 組の 2 枚の語が違うときは、語を無視して B の側に出す | 側と面が必ず合う。作者が書いた語が効かない |

どれを採っても最後の行では、1.2・1.3・作者の語のどれか 1 つを守れない。

## 6. 今のテストへの影響

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

動かして確かめたものは無い。読んで見つけた範囲である。

**案に依らず期待が変わる**

| 場所 | 今の期待 | 理由 |
|---|---|---|
| `crates/areka-seriko/src/skin_facts_tests.rs` 53 行 | 面 1 だけのスコープで `\b[0]` は「無い面」 | 要件 4.5 では組の片方が在るので知らせない |

`crates/areka/src/mcp/check_script_tests.rs` 41 行の `\1…\b[0]` も同じ理由で診断が 1 件減る。2 つの答えを比べる作りなので式は通り、下限 `fired >= 8`（53 行の前後）も数えた限り割らない。

**案で変わる**

| 場所 | 変わる条件 |
|---|---|
| `crates/areka-seriko/src/state_balloon_face_tests.rs` 95・108・125・247・281・310 行 | `BalloonAsk` の欄の形か、控えの初めの値を既定の面にしたとき |
| `crates/areka-runtime/src/balloon_props_tests.rs` 40・49・56・92・101 行 | `install`・`note_requested` の引数を変えたとき。側を知らないスコープを番号どおりに扱えば値は変わらない |
| `crates/areka-runtime/src/balloon_face_agreement_tests.rs` 18 行 | 値は偶数の面だけで組んであり、そのまま緑の見込み。側と奇数の面を足さないと、2 か所の一致を確かめたことにならない |
| `crates/areka-seriko/src/actor_stage_tests.rs` 180・452 行、`actor_stage_close_tests.rs` 334・347・487・532 行、`crates/areka-runtime/src/film_playback_e2e_tests.rs` 444 行 | 側を渡さずに `\b[1]` を出し、面 1 を期待する。側を知らないときに「左」とみなすと赤になる |
| `crates/areka-seriko/src/actor_scope_tests.rs` 133・159・195・198 行、`actor_replace_tests.rs` 168・582 行、`crates/areka-runtime/src/frame/scope_add_tests.rs` 661 行 | 同じ理由（`\b[5]`） |
| `crates/areka-runtime/src/wire_tests.rs` 72・139 行 | `wire_runtime` の引数を増やしたとき |
| `ScopePlacement` を直に組む約 58 か所 | 案 S1 のとき |
| `crates/areka/src/runtime_tests/frame/switch_finish_face_tests.rs` 178 行 | シェルの切り替えで先に面を選び直す形にしたとき |

側を知らないスコープでは番号をそのまま使う形（在る面を知らないスコープの今の扱い `is_none_or` と同じ）にすると、赤になる既存のテストを減らせる。本番で側を渡し忘れても気付けなくなるので、装着の時に側が無ければ記録を残すなどの備えが要る。

1 ファイル 1,000 行の番人（`crates/log-capture-kit/tests/file_length_guard_test.rs`）がある。`drain_resnap.rs`（973）・`switch.rs`（937）・`state.rs`（919）は残りが少ないので、足す物は別のファイルに置く。

## 7. ほかの仕様との重なり

| 仕様 | 分け合う物 |
|---|---|
| `balloon-directional-offset-keys` | **側の答えそのもの**。`offsetxl`・`xr`・`xc`・`xb` を選ぶのに、左・右・頭上・足元の 4 つが要る。`resolver.rs` の P5 と `keyword_balloon_pos` も触る。先に着地した方が側の型と口を作る |
| `seriko-script-triggers` | `seriko/actor.rs` と `state.rs`。触る腕は違う（あちらは `\!` の運び手と `\i`） |
| `shell-companion-balloon` | `frame/switch.rs`・`switch_assets.rs`。シェルとバルーンを一度に替える案になると、「新しいシェルの既定の面」と「新しいバルーンの面の集まり」が同時に届く。4.3 と 5.7 を 1 回の選び直しで済ませる必要がある |
| `balloon-font-file` | `runtime/assets.rs`（読み込み）。面ごとのフォントは `select_balloon_face` の後の道にそのまま乗る |
| `balloon-markers` | 使う側。`areka-balloon` の `onlinemarker.x` は面 0 が 3、面 1 が 12 で、右向きの面が選ばれて初めて効く。コードの重なりは小さい |
| `talk-fast-forward` | ほぼ無い。`clickwait*` は `click-wait-tag` へ移り、絵の選びも `balloon_marker.rs` にある |

brief が挙げた「系列の表 `SeriesFamily` の重なり」は、項目 1 と 5 が範囲から外れたので残っていない。この仕様は `SeriesFamily` に触らない見込み。

## 8. 要件への指摘

1. **4.3 と 5.3 が食い違う**。既定の面が 2、今のバルーンに 0 の組しか無く、台本がまだ頼んでいないスコープを考える。面は 0 になる（5.6）。次に 0〜3 を持つバルーンへ切り替えると、4.3 は「前に出していた面の組」＝0 を先に採り、5.3 は「既定の面の組」＝2 を求める。頼んでいないスコープでは前の面を飛ばす、と書けば解ける。
2. **3.1 に、頼んだ組が今のバルーンに無い場合が書かれていない**。`\b[9]` が 4.2 で断られた後に側が変わると、「頼んだ面の組」（8 と 9）からは選べない。出ている面の組から選ぶ、の 1 文が要る。1.1〜1.3 の「頼んだ面」も同じ。
3. **3.7 は 1.2 か 1.3 と同時には満たせない場合がある**（5 節の最後の行）。どちらを優先するかを要件に書かないと、テストの期待を決められない。
4. **8.3 の `claudia_vertical` は右に出ない**。descript が `windowposition.x,center` なので、`balloon.alignment,right` でも頭上に出る。右に出すには台本の `\![set,balloonalign,right]` を使うか、頭上で確かめる項目に分ける。`emo2-kakukaku` は問題ない。
5. **6.1 の「その面の設定ファイルを重ねた定義」は、設定ファイルの無い面で今の作りと違う**。`balloons0s.txt` があって `balloons1s.txt` が無いと、面 1 は面 0 の定義（`balloons0s.txt` を重ねた物）になる（`emo-present/balloon_definitions.rs` 101 行）。ukadoc は「descript.txtでの設定を標準設定とし、こちらに同じ項目を設定すれば、設定した項目のみ上書きされる」と書くので、面 1 は descript.txt だけになるのが字面どおりである。奇数の面を自動で出すと、この差が見えやすくなる。残すか直すかを決める。
6. **6.1 の一覧に `\f[disable]` の背景色が無い**。面 0 の原点の画素から採ったまま変わらない（2.2）。範囲の外なら、外と書く。
7. **3.1〜3.3 の契機が足りない**。側はシェルの切り替えと `\![set,balloonalign]` のほかに、バルーンの切り替え（`windowposition.x` の語）・同じスコープの `\b[ID]`（面ごとの語）・バルーン位置初期化・表示倍率の変化・画面をまたいだ後の解き直し（`none`）でも変わりうる。3.1 は全部を含むが、3.4 の理由の「areka は今、ドラッグしても出す側を変えない」は、`none` では次の解き直しまでしか成り立たない。
8. **側の変化と絵の変化がずれるフレームを許すかが書かれていない**。1.5 が禁じるのは初めて現れるときだけである。案 A では `\![set,balloonalign]` の後、少なくとも 1 フレームは位置と絵が食い違う見込み。
9. **6.4 は、`\![set,balloonalign]` の直後に読んだ `num` を決めていない**。`\b[ID]` は合図の順に表へ書くので直後の読みに効くが（`get_property_tests.rs` 715 行のテスト）、側は UI のフレームで決まる。直後の読みも新しい側にするなら、台本の順で側を見る道が要る。`none` は台本のスレッドでは解けない。
10. **7.1 と 7.2 の両方に当たる場合**（側が変わり、選んだ面が頼んだ番号と違う）に、記録が 1 件か 2 件かが読み取れない。側が変わっても片方しか無くて同じ面のままのとき、7.2 を出すかも同じ。
11. **バルーンのドラッグ中に側が変わったとき**が無い。今は値だけを替えて置き直さない（`script_balloon.rs` 398〜412 行）。面だけを替えると、手で持っているバルーンの絵が替わる。

次の記述はコードか検体で確かめ、合っていた: `attach.rs` の面 0 の直書き・`balloon.defaultsurface` を読んでいないこと・`none` でドラッグの後に左右を入れ替えないこと（`balloon_limit.rs` は押し込むだけ）・台帳の 4 行・COMPAT §8 の行・検体の面の数・ukadoc の引用。SSP で測った記録は再現していない。

## 9. 規模と危なさ

| 部分 | 規模 | 危なさ | 理由 |
|---|---|---|---|
| 組から選ぶ関数・`balloon_missing` | S | 低 | 純粋な関数で、表で試せる |
| 側を答える口 | S〜M | 中 | 決まりは変えないが、置き直さない道（動かした・ドラッグ中）でも値を合わせる |
| `balloon.defaultsurface` の読みと運び | S | 低 | 前例が同じファイルにある |
| seriko とプロパティの表・起動の先渡し | M | 中 | 2 つのスレッドで同じ答えにする。前例は `balloon-switch-missing-face` |
| 側が変わったときの選び直し | M | 中〜高 | フレームの中の順と、届く線が 2 本あること |
| 大きさの違う面の位置（6.2） | M | 中 | 台本の値が無いスコープの今の動きを変える。`BalloonUserMoved` と表示倍率の式に触る |
| テスト・文書・実機 | M | 中 | 実 GPU の足場が要る |

全体で **L**（1〜2 週間・9〜13 タスク）、危なさは **中**。brief の「項目 5 を外せば 9〜12」とほぼ同じで、6.2 の分だけ増える恐れがある。

## 10. 設計へ渡すこと

### 勧め（決めではない）

- 番号は**案 A** を土台にし、位置と絵のずれが実機で気になるときだけ案 C を足す。案 B はアニメーションの食い違いを避けられない。
- 側は S1 か S2。`balloon-directional-offset-keys` が同じ 4 つの値を使うので、型は左・右・頭上・足元の 4 つにする。
- 組から選ぶ関数は 1 つにし、seriko・プロパティの表・装着の 3 か所から呼ぶ。
- 位置は M1（大きさが変わったら解き直す）を先に入れる。`\b[2]` の今の崩れも同じ直しで消え、単独でテストできる。
- 着手の順は、関数 → 側の口 → 起動と `\b` → 側の変化 → 既定の面 → 6.2 と記録、の形が取れる。

### 決めること

1. 側の答え方（S1／S2）と、置き直さない道での書き方。
2. 番号を選ぶ所（A／B／C）と、側が変わったときに許すずれの長さ（指摘 8）。
3. 組から選ぶ関数と側の型の置き場所（`emo-compose`／`seriko`／ほか）。
4. 堂々巡りの決まり（L1／L2／L3）と、1.2・1.3 との優先（指摘 3）。
5. 側をまだ知らないスコープの扱い（番号どおり／左とみなす）と、渡し忘れに気付く方法。
6. 頼んでいないスコープの切り替えの順（指摘 1）と、断られた番号の後の選び直し（指摘 2）。
7. 大きさの違う面の位置を直す所（M1／M1＋M2）と、`\b[2]` の今の崩れを範囲に入れるか。
8. 設定ファイルの無い奇数の面が使う定義（指摘 5）と、`\f[disable]` の背景色（指摘 6）。
9. `\![set,balloonalign]` の直後の `num`（指摘 9）。
10. `none` の側が解き直しで替わることを認めるか、起動で決めた側に固定するか（指摘 7）。
11. ドラッグ中に側が変わったときの面（指摘 11）。
12. 記録を出す所（seriko／UI）と、件数の数え方（指摘 10）。
13. 既定の面の読み手の形（`sakura.` が読めないときに `char0.` を見るか）と、`SerikoReplace::Shell` への載せ方。

14. 側が変わってから絵が替わるまでに許すフレームの数（指摘 8）。要件には数を書かず、設計で決めてテストの期待にする。

指摘 1・2・4・10 は 2026-12-23 に要件へ反映した（4.3・「頼んだ面」の定義・8.3・7.2）。決めることの 6 と、12 の件数の数え方は要件で決まった。

要件の話し合い（同日）で、4 は「偶数の面の指定で側を決める」（L1〜L3 のどれとも違う形）、7 は `\b[2]` も範囲、8 は「descript.txt だけ」と `\f[disable]` は範囲外、に決まった。

### 調べること

- SSP: 頭上・足元に出したときの面、右に出した後の `num` と Status、台詞をまたいだ `\b`、設定ファイルの無い奇数の面が使う範囲、`\![set,balloonalign]` の途中の絵の替わり方。どれも測っていない。
- 可視性の相・大きさの照合・描画が同じフレームの中でどう見えるか（M1 の最初の表示）。実機か実 GPU のテストが要る。
- `rebuild_runtime_in_place`（SHIORI だけの読み直し）の後に、側と頼んだ番号が残るか。コードでは追い切っていない。
- `Auto` の側が、`\s` で幅が変わった後の解き直しで実際に替わる検体があるか。

## 11. 設計の調べと決め（2026-12-23・設計の段）

コミット `f632aa1` のコードを読んだ。種類は「今ある仕組みの拡張」で、調べは軽い手順（`design-discovery-light.md`）に従った。外部の依存は足さないので、Web の調べはしていない。ビルドとテストは動かしていない。

使ったスキル: `kiro-spec-design`（手順と検査）・`japanese-writing`（文の決まり）・`kiro-wave` の `docs-only.md`（触ってよい範囲と、測りの書き方）。

### 11.1 新しく分かったこと

- **`rebuild_runtime_in_place` の後も、側と頼んだ番号は残る**。`crates/areka-session/src/ghost_session_runtime.rs` 78〜224 行は実行系だけを外して起こし直す。seriko のアクター・`RuntimeWiring`・窓・`CueSinkSources`（プロパティの表の取っ手を含む）には触れない。10 節の「調べること」の 3 つ目はこれで済んだ。
- **側は組ごとに違いうる**。`\b[2]` で組が替わると、側を決める語も組 2・3 の偶数の面へ替わる。UI の答えを待つと 1 巡遅れるので、seriko と表には「組 → 語」の表と、語が無いときの側を渡し、その場で選べる形にした。
- **バルーンの切り替えの前に、新しい材料を組める**。左右の答えと台本の向きはバルーンに依らない。替わるのは語だけで、語は差し替えの荷物の定義から読める。配置を解き直さずに `commit` で組める。
- **頼んでいないスコープの面を seriko が替えるときは、seriko 自身の面として持つ必要がある**。持たないと、遅れて届いた窓の知らせが前の面を覚え直し、動く面のコマ送りが前の面の絵を出し直す（`state.rs` の `note_stage`・`balloon_face`）。
- **`\b[-1]` の後の `ShowSurface` は、窓を見せずに絵だけを用意する**。バルーンは `VisibilityOwnership::External` で、見せるのは `show_target` だけ。`show_target` は最後に用意した絵（`last_show`）を出す（`presenter/visibility.rs`）。要件 3.6 はこれで満たせる。
- **大きさの変化から標準の位置を解き直すと、キャラクターの幅の分も動く**。起動はキャラクターの既定の面で測って位置を決め、後で別の面が出ても解き直さない（`reseed_scaling.rs` の冒頭の説明）。4.4 の M1 を「解き直す」から「バルーンの大きさの差だけを足す」に改めた。
- **大きさの変化には、面が替わった分と倍率が替わった分がある**。倍率の分は `rescale_follow_offset` が直す。窓の大きさの前後を比べると二重に直すので、面の原寸（`NativeExtent`）の前後で比べ、同じ倍率で窓の大きさに直す。
- **足したスコープでは、窓ができる前の `\b` を seriko が側を知らずに選ぶ**。預かった指令をそのまま当てると、反対の向きの面が 1 巡出うる。当てる前に表の答えへ読み替える。
- `ScopePlacement` に欄を足さなくても、同じ入力で同じ純粋な関数を呼べば側は一致する。`StandardScope` を組む所は `reseed.rs` の 1 か所だけなので、そこへ載せる。
- `balloon-directional-offset-keys` に design.md は無い（brief だけ）。側の型はこの仕様が決める。

### 11.2 まとめ直し（design-synthesis）

- **一般化**: 最初の表示・`\b[ID]`・側の変化・シェルの切り替え・バルーンの切り替え・足したスコープは、どれも「頼んだ番号・前の面・材料・在る面 → 1 枚」の同じ問いになる。関数は `choose_face` の 1 つにした。材料の形は、`balloon-directional-offset-keys` が側だけを使えるよう、側の型と分けた。
- **作るか使うか**: 選びの関数は新しく作る。`shell_fallback::decide` は番号を 1 つずつ見る関数で、組を見られない。seriko への送り・表・起動の先渡し・読み手の形は、`balloon-switch-missing-face` と `descript_window_keys.rs` の今の形に乗せる。
- **減らしたもの**: UI が先に絵を替える道（案 C）、選んだ面で測る道（M2）、`SerikoReplace::Shell` の新しい欄、台本のスレッドで側を先に読む道。どれも測りで要ると分かるまで作らない。

### 11.3 選ばなかった案

| 問い | 選ばなかった案 | 理由 |
|---|---|---|
| 側の答え方 | S1（`ScopePlacement` に欄を足す） | 直に組む約 58 か所を直しても、据え直さない 2 つの道の書き忘れは防げない |
| 選びの関数の置き場所 | `areka-emo-compose` | 合成のクレートに、バルーンのファイルの番号の決まりが入る。`areka-parsers` は同じだけ低く、バルーンのモデルを持つ。純粋パーサのクレートに選びの関数を足すことになるが、番号の偶奇はファイル名の決まりなので、ここに置く |
| 側を知らないとき | 左とみなす | 側を渡さない既存のテストが十数か所赤になり（6 節）、本番の渡し忘れも見えない |
| 警告の置き場所 | `ScopeConfig` に既定の面を入れる | 解き直しのたびに警告が出る |
| 材料の配り方 | 側が変わる関数ごとに送る | 書き忘れが起きる。窓の Component を 1 つの相が見れば、書く所が増えても配る所は 1 つで済む |

### 11.4 危なさと備え

- **起動の最初に見える巡で、大きさの直しが描画に間に合うか**は未検証。間に合わなければ M2 を足す。design.md の「Windows と SSP で測ること」の 4 に書いた。
- **既存のテストの赤の数**は読んで数えた見込みである。とくに `warn!` の件数を数えるテストは、側を付けずに窓を組むと 1 件増えうる。
- **`frame/switch.rs`（937 行）と `state.rs`（919 行）**は上限に近い。`seriko-missing-surface-default` も同じファイルを直すので、着手のときに行数を測り直す。
- **2 つのスレッドの答えの食い違い**は、同じ関数と、一致のテストの拡張で防ぐ。切り替えを頼んでから表が替わるまでの `\b` が一時的に食い違う今の性質は残る。

### 11.5 設計の検査（design-review-gate）

- 1 回目で直した所: 追跡表の 1.6 が、無い関数の名前を指していた。`BalloonExtent` の節の書き出しが、今の処理の名前を正しく書いていなかった。窓に原寸の印が無いときの扱いが抜けていた。
- 2 回目で、要件の番号 47 件が追跡表に全部在ること、境界の 4 節が埋まっていること、部品が全部ファイルの表に在ることを確かめた。要件の欠けや食い違いは見つからなかった。

### 11.6 設計の話し合いの後（2026-12-23・開発者「推奨どおり承認」）

11.2 の「減らしたもの」から案 C を外し、最初から入れることにした。1〜2 巡遅れる作りでは、台本の頭で `\![set,balloonalign]` を実行したときに反対の向きの絵が見え、要件 1.5 を満たさないからである。4.2 で挙げた困る所のうち、大きさと位置のずれは、配る相の中で大きさの照合と位置の直しをもう 1 度通して防ぐ。遅れて届いた指令で 1 回戻る恐れは、表の答えと違う番号の指令を捨てて防ぐ。検証の指摘（`design-validation.md`）は全部 design.md に反映した。

### 11.7 `balloon-directional-offset-keys` の設計との突き合わせ（2026-12-23）

11.1 の最後の「design.md は無い」は古くなった。この仕様のマージの前に `main` を取り込むと、あちらの設計が入っていた。`roadmap.md` の「先に設計が `main` に入った方の決めに従う」により、側の型の値を `Above`・`Below` に改め、`none` で利用者が動かしたバルーンの側を保つ決めを取り入れた。2 つの控えを 1 つにまとめる案は採らない。`BalloonSettled` は「今の位置が出来た方向」、`BalloonSideRule` は「別の組へ替わったときにも側を答えられる材料」で、ドラッグ中は値が違うからである。突き合わせは文書を読んで行い、コードでは確かめていない。
