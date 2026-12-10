# Design Validation: currentghost-property-tree

> 対象: `design.md`（`7f81e92c8`）・`requirements.md`・`research.md`。確かめた日: 2026-12-10・本ブランチ。
> 設計の主張はコードを読んで確かめた（テストや実機は回していない）。コードは定義の名前とファイルで指す。
> 対話なしで実施した。議論が要る点は「Critical Issues」と「そのほかの論点」に集めた（設計ディスカッションの議題の材料）。

## Design Review Summary

設計の芯——面ごとの値を装着の時に全部作り、「今の面」を台本のスレッドの受け口が `\b[ID]` の合図で書く——は、今のコードの合図の配り方で要件 8.2 を満たす。順の保証・依存の辺・呼ぶ口の公開の範囲・`Cargo.toml` に触らないことは、どれもコードで裏が取れた。
一方で、⑴ バルーンの切り替えの後始末で「プロパティが見る面」と「表示に効いている定義」が食い違う経路が 1 つ在る、⑵ `lines` の式が要件 5.4 と食い違う場面が在り、今のテストの組みでは見つからない、⑶ `RuntimeWiring` へ表と設定値を渡す口が決まっておらず、決め方によって idle-talk-growth の持ち場（`spine.rs`）に重なる。3 点とも設計の小さな書き足しで閉じる。

## Critical Issues

### 🔴 Critical Issue 1: バルーンの切り替えの後始末で、プロパティが見る面と表示に効いている定義が食い違う

**Concern**: 設計は「合図が UI まで流れ切った時点で表示と一致する」と書き、バルーンの切り替えの行で `selected :=`「`requested` → 前の `selected` → 0」とした（理由は「seriko が差し替えの後に出し直すのに揃える」）。コードでは次のとおりで、揃わない。

- seriko の出し直しは絵だけに効く: `Rebased` → `PresentBridge::send_rebased`（`crates/areka-runtime/src/adapter.rs`）→ `PresentCommand::ReplaceTarget { show }`。`show` の番号は seriko が覚えた番号（最後に頼まれた数の `\b`）。
- 定義は別の番号で選ばれる: `finish_balloon`（`crates/areka-runtime/src/frame/switch.rs`）は `wiring.balloon_faces[scope]`（切り替えの前に表示が採っていた面）で `select_balloon_face` を呼ぶ。
- 後から揃える道が無い: `run_drain_phase`（`frame/drain_resnap.rs`）が `after_drain` へ渡すのは `PresentCommand::ShowSurface` の target だけで、`ReplaceTarget` の表示は入らない。同じ番号の `\b` は seriko が `Unchanged` で指令を出さないので、台本からも直らない。

具体例: 面 0 を出しているバルーン（面 4 は無い）で `\b[4]` → 面 4 を持つバルーンへ切り替える。絵は面 4、`balloon_faces`／`balloon_models`（文字の層が再追従に使う定義＝書字方向と書ける範囲）は面 0 のまま。設計の表は `requested`＝4 を採るので、`vertical`・`validwidth` ほかは面 4 の値を答える。

**Impact**: 面ごとに書字方向や `validrect` が違うバルーンで、`vertical` と書ける範囲が表示に効いている値と食い違ったまま残る（要件 6.5 の「いつも一致」・8.3）。設計の芯である二本立ての番号に、収束を確かめる檻が無い。「表示の今の面」が絵（`EmoPresenter::current_surface_id`）と定義（`balloon_faces`）に割れていることも設計に書かれていない。

**Suggestion**: 次のどちらかを設計ディスカッションで決めて、状態の移りの表を直す。

- 案 A（境界を変えない）: バルーンの切り替えの行を表示の定義の決まりに合わせる——「前の `selected` が新しい `faces` に在ればそれ、無ければ 0」。`requested` の当て直しは、表示の側が実際に当て直す装着の行だけに残す（装着は控えた `ShowSurface` が `after_drain` を通るので揃う。コードで確かめた）。
- 案 B（境界を広げる）: 表示の側を直す（`finish_balloon` が seriko の出し直しの番号で定義を選ぶ、または `after_drain` が `ReplaceTarget` の表示も拾う）。絵と定義の食い違いそのものが直る。

どちらでも、状態の移りの表の全部の行について「フレームを回し切った後、`Vertical` と書ける範囲が `balloon_models[scope]` から解いた値と一致する」檻を `frame/balloon_props_install_tests.rs` に足す。絵と定義の食い違いは今の表示の欠けなので、案 A を採るなら別に起票する。

**Traceability**: 6.5・8.1・8.3・10.5・10.7
**Evidence**: design.md「Architecture Integration」の 1 項目め・「表の状態の移り」の表と下の 2 つの箇条・未決の論点 1 と 2

### 🔴 Critical Issue 2: `lines` の式が要件 5.4 と食い違う場面が在り、10.6 のテストでは見つからない

**Concern**: 設計は `lines` ＝ `fit_count(validheight)`（縦書きは `validwidth`）＝書ける範囲の全体に数え方を当てる。areka の表示は送りの原点が書き始めの点である（`LayoutEngine::block_origin` が `region.start()` を返す・`crates/areka-emo-text/src/layout.rs`）。スクロールの前も後も、見える行は書き始めの点から数えた数（＝`lines.initial`）を超えない。`origin` が書ける範囲の端から行送り 1 つぶん以上離れた定義では、`lines` が表示に入る行数より多くなる——要件 5.4 が禁じた「表示では 2 行なのに `lines` が 3」の形。

テストの側: 10.6 の組み（行を 1 つずつ足して、あふれが初めて起きる直前の行の数と比べる）は書き始めの点からの数しか見ないので、この食い違いを検出しない。横書きの最下行のインクの寄せ（`slide_ink_inside`）は、字の箱が em より大きい書体では日常的に効くが、テストは `FixedMetrics`（下がり 0）なので現れない。

**Impact**: 承認済みの要件 5.1（全体に当てる）と 5.4（表示と食い違わない）が areka の表示の形では両立せず、下書きの仮定は 5.4 の側を落としている。台本の作者が `lines` で行数を見積もると、早くスクロールが始まる。

**Suggestion**: 設計ディスカッションでどちらを正とするか決め、要件の文も合わせる。

- 案 A: 表示の事実に合わせ、`lines` も書き始めの点から数える（`lines` ＝ `lines.initial`）。正典の「basepos に関係なく」との違いを `doc/COMPAT_ARCHITECTURE.md` 8 節に登記する。5.4 を満たす。
- 案 B: 正典の字面（全体）を採り、5.4 を「`lines.initial` は表示と食い違わない」に狭める。

どちらでも 10.6 に「`origin` が端から行送り 1 つぶん以上離れた定義」の点を足す。インクの寄せを数に入れないことは 8 節への登記で足りる（字に依るので台本の前に決まらない）。

なお `.initial` の式は表示と合う: 行（列）の近い端は「書き始め＋i×行送り」、遠い端はそこから字の em、あふれは `>`（境ちょうどは入る）で、`fit_count` と同じ数え方になる（`visible_window_scaled`）。

**Traceability**: 5.1・5.2・5.3・5.4・10.6
**Evidence**: design.md「`fit_count`」の節・Testing Strategy の `balloon_props_lines_tests.rs`・未決の論点 3 と 4

### 🔴 Critical Issue 3: `RuntimeWiring` へ表と設定値を渡す口が未定で、決め方によって並走の持ち場に重なる

**Concern**: 設計は「`wire_runtime` が表を 1 つ作り `RuntimeWiring` へ複製を渡す」「`TextLayerConfig` を 1 か所で作り文字の層と `RuntimeWiring` の両方へ渡す」と書くが、渡す口を決めていない。

- `RuntimeWiring::new` の引数で渡すと、呼び手 7 か所が変わる: `crates/areka-runtime/src/lib.rs`・`crates/areka/src/runtime_tests/spine.rs`・`crates/areka/src/runtime_tests/frame_attach_carry_tests.rs`・`frame_visibility_integration_tests.rs`・`crates/areka-input/src/balloon_test_support.rs`（2 か所）・`crates/areka-runtime/src/frame_shared_test_support.rs`。うち 3 ファイルは設計の一覧に無く、`spine.rs` は idle-talk-growth が触る（同 spec の design.md で確かめた）＝実の重なりになる。
- `TextLayerRuntime` は設定値の取り出し口を持たない。足すには `actor.rs`（text-reveal-fade の持ち場）を書き換えることになる。
- `wire_runtime` の中では `CueSinkSources` の組み立てが `RuntimeWiring::new` より前に在るので、「`new` の中で作って取り出す」だけでは順が合わない。

**Impact**: 設計が `BootAssets` に欄を足さないと決めて守った `spine.rs` の非接触が、別の口から破れる。roadmap の C39 の行は本 spec に 7 ファイルしか挙げておらず、設計は 40 前後（`areka-runtime` 13・試験の支え 7 ほか）を触る。ほかの 5 本はその行で重なりを判断している。

**Suggestion**:

- 設計に「`RuntimeWiring::new` の引数は変えない」と書く。表は `wire_runtime` が先に作って `CueSinkSources` へ載せ、`RuntimeWiring` へは `new` の後の据え口（`seriko.zorder` の基底を据える口と同じ形）で表と設定値を渡す。
- タスクの生成の前に、C39 の行の本 spec の一覧の書き足し（開発者の判断）か、並走の 5 本のセッションへの知らせを済ませる。
- `crates/areka-session/src/runtime_boot.rs`: reactor-foundation が倣う前例 `write_failure` は同じファイルの `boot_runtime` を通っている（`crate::write_failure::sender(world)`）。同 spec はまだ要件の段で、触るファイルを確かめられない。同 spec のセッションへ「`runtime_sinks` の末尾に 1 行足す」ことを知らせる。

**Traceability**: Boundary Context の Adjacent expectations（C39 の並走の約束）・8.3・8.5
**Evidence**: design.md「触るファイルの全部と C39 の照らし合わせ」・`BalloonPropsTable` の State Management「持ち主」・`install_scope_props`「行送りの設定値」・未決の論点 8

## Design Strengths

- **0 フレームの解き方が今のコードで成り立つ**: `CuePlayer::step`（`crates/dola/src/cue/runtime.rs`）は合図 1 つを全部の受け口へ配り終えてから次を取り出し、`PropGetCueSink::emit` はその場で `resolve_dotted_str` を呼ぶ。待ちも 1 フレームの遅れも足さずに 8.2 と 8.6 を両立している。採らなかった形（UI が書く・読みが待つ・seriko が持つ）の理由も具体的。
- **値の権威を増やさない**: 書ける範囲・書字方向・フォント・行送りは文字の層と同じ公開の解決口を呼ぶだけで、`vertical` は `WritingDirectionDecision::vertical_property_value` の 1 か所。emo-text の変更はコメント 1 か所で済み、`areka-session` に依存を足さない。

## Final Assessment

**Decision: GO（条件つき）**

**Rationale**: 既存の構造との根本の食い違いは無く、いちばん重い主張（8.2 の順の保証・依存と公開の範囲・`Cargo.toml` 非接触）はコードで確かめられた。Critical Issue の 3 点は状態の移りの表の 1 行・`lines` の式の決め・据え口の 1 文で閉じ、作りの形は変わらない。

**Next Steps**:

1. 設計ディスカッション（`/kiro-design-discussion currentghost-property-tree`）で Critical Issue 1〜3 と、設計の未決の論点 1〜9 を決める。Issue 1 は論点 1・2、Issue 2 は論点 3・4、Issue 3 は論点 8 と同じ議題にまとめられる。
2. 決めを design.md（Issue 2 は requirements.md の 5.1／5.4 も）へ入れる。
3. `/kiro-spec-tasks currentghost-property-tree` へ進む。

## 検証の記録（コードで確かめたこと）

### 要件 8.2 の順の保証 — 成り立つ

| 主張 | 確かめた所 | 結果 |
|---|---|---|
| 合図 1 つを全部の受け口へ配ってから次へ進む | `CuePlayer::step`・`tick`（`crates/dola/src/cue/runtime.rs`） | そのとおり。`pop_due` で 1 件取り、`for sink in self.sinks` で同期に配る。束ねも飛ばしも無い |
| strict の台本でも同じ | `StrictTap::emit`（`crates/areka-sakura/src/strict_tap.rs`） | 合図ごとに中の受け口へ登録順で配る。`emit_with` の既定は `emit` を呼ぶだけ |
| `\![get,property]` は同じスレッドでその場で読む | `PropGetCueSink::emit`（`crates/areka-ghost/src/prop_get_sink.rs`） | `emit` の中で `resolve_dotted_str` を呼ぶ。読みの前に待つのは書きの列（`PropWriteQueue::settle`）だけ |
| 受け口の並びは順の保証に関わらない | `runtime_sinks`（`crates/areka-session/src/runtime_boot.rs`）・`boot_with_balloon` の中の追加（`crates/areka-ghost/src/runtime.rs`） | `PropGetCueSink` は `runtime_sinks` の列の後ろに足される。末尾に置いても読みより前に書きが終わる |
| 先渡し（`preview`）で動かない | `CueSink::preview` の既定 | 何もしない。受け口が上書きしなければ先渡しで表は変わらない |
| 中断・打ち切りで食い違わない | `areka-sakura` の `drive.rs`（`Close`・再生機を捨てる） | 配られていない合図は受け口にも seriko にも届かない。配られた合図は両方に届く |
| seriko は数の `\b` を落とさない | `dispatch_message`・`apply_balloon`（`crates/areka-seriko/src/actor.rs`・`state.rs`） | 数の鍵は必ず状態に入る。会話の始まりで面を戻す道は無い |
| `\b[-1]` の後も面の番号は変わらない | `apply_hide`・`show_target`（`crates/areka-emo-present/src/presenter/`） | 出し直しは最後に成立した面（`last_show`）を通す。`balloon_faces` は変わらない |
| `check_script` は表を書かない | `crates/areka/src/mcp/check_script_judge.rs` | 受け口を通さない純粋な判定 |

### 呼ぶ口と触らない約束 — 成り立つ

- `ResolvedBalloonText::resolve`（`actor.rs`）・`WritingDirectionDecision::resolve`／`vertical_property_value`（`writing.rs`）・`TextRegion` の取り出し口（`region.rs`）・`TextLayerConfig::line_pitch`（`state.rs`）・`DWriteMetrics::new`（`draw_metrics.rs`・`draw` から再輸出）・`GlyphMetrics::advance`（`layout.rs`）はどれも `pub`。`areka-runtime` は `areka-emo-text`・`areka-emo-compose`・`areka-emo-atlas`・`areka-emo-present`・`areka-seriko`・`areka-ghost`・`windows-core` に既に依存している。`Cargo.toml` の変更は要らない。
- `areka-session` の通常の依存に `areka-emo-text` は無く、設計の読み手は `areka-runtime` の型だけを使う。
- `ResolvedBalloonText` は `areka-runtime` の `frame/scale_text.rs` が既に使っている。text-reveal-fade は同じ型に欄 `reveal` を足す（同 spec の design.md）。欄を名前で読むだけなら壊れない。構造体を字面で組む・全部の欄を取り出す書き方は避ける。
- アトラスの頁のバイトを CPU で読む前例が在る（`balloon_background::face_origin_color`・`assets.rs` の `build_balloon_scopes` から）。
- `PullShape` は名前の全体の形で引くので、`validwidth` と `validwidth.initial`、`balloon.count` と `balloon.scope(*).count` は別の形になる（`crates/areka-sylphya/src/pull.rs`）。同じ形の 2 度目の登録は置き換え。
- 欄が増える型（`BalloonScopeAssets`・`SwapFinish::Balloon`・`CueSinkSources`）を字面で組むファイルは、設計の一覧（項目 7・13・19・24）と過不足なく一致した。
- 網羅台帳で持ち主が本 spec の行は 59（tomllib で数えた。`balloon.mousecursor` 4・`currentmonitor` 4 を含む）。

### ファイルの重なり

- ほかの 5 本が名指ししたファイル（roadmap の C39 の行）との字面の重なりは 0。text-reveal-fade と idle-talk-growth は各ブランチの design.md の一覧、hdr-active-color-mode はブランチの差分でも照らした。defaultx-canon と reactor-foundation はまだ要件の段で、設計の一覧が無い。
- 残る余地: ⑴ Critical Issue 3 の `RuntimeWiring::new`（`spine.rs`）、⑵ `runtime_boot.rs` と reactor-foundation、⑶ defaultx-canon が `frame/` に兄弟のファイルを足すと `frame.rs` の mod の宣言が隣り合う（機械的に解ける）。
- 1,000 行: `frame/switch.rs` は 873 行で、足す分（`split` の組・後始末の呼び出し）を入れても収まる。設計の行数の一覧に無く上限に近いもの: `crates/areka-runtime/src/frame_test_support.rs` 956 行・`crates/areka/src/runtime_tests/frame/switch_tests.rs` 926 行（どちらも欄 1 つの追随）。

### `validwidth.initial` と SSP の 1 の差

areka の表示では 1 列目の右端が `start.x` そのもの（`block_origin` と行の矩形の近い端が同じ値）で、左端までの長さは `start.x − left`（431）。SSP の 432 は `basepos.x` を画素の番号として端を含めて数えた値と読める。areka の 431 は `fit_count` と表示のあふれの判定に合う。設計の仮定（431 を答えて 8 節に登記）でよい。`lines.initial` はどちらでも 19。

### 要件の網羅

受け入れ基準はすべて設計の要素とテストに対応している。弱い所は次の 3 つ。

- 5.4・10.6: Critical Issue 2。
- 6.5・8.3・10.5: Critical Issue 1（バルーンの切り替えで頼まれた面が残っている場面のテストが無い）。
- 1.2: 読む道の列に `%property[…]` と SHIORI の `GetProperty`（`host_request_sink.rs`）が無い。どちらも同じ読み口なので「同じ時点なら同じ値」は成り立つ。

## そのほかの論点（設計ディスカッションで拾う）

1. **`%property[…]` は台本を流す前に解かれる**: `fill_property_vars`（`crates/areka-ghost/src/sylphya_wiring.rs`）は台本の変換の時に値を読む。`\b[2]%property[currentghost.balloon.scope(0).validwidth]` は `\b[2]` の前の面の値になる。要件 8.2 の例は `\![get,property]` なので字面には反しないが、8 節の「同じ台本の中での新しさ」の登記に、効くのは `\![get,property]` だけと書く。
2. **起動の直後の読み**: 表が埋まるのは装着の相（最初のフレーム）。`OnBoot` の台本の早い読みは値なしになり得る（2.6 のとおり）。面の事実と定義は `wire_runtime` の時点で手元に在るので、起動のスコープだけ装着の前に表へ入れる形も取れる。
3. **`balloon.count` と疎なスコープ**: 数はバルーンの窓を持つスコープの数。`\p[5]` だけを足すと数は 3 で `scope(2)` は値なしになり、要件 7.5 の「`scope(0)`〜`scope(count-1)` を順に回せる」が成り立たない。窓の有無（`ScopeWindowTable`）と値の有無（`BalloonPropsTable`）が別の表で、変わる時点もずれる。
4. **`count` と選べる面**: `image_count` は `resolve_balloon_faces` の長さで、合成の計画が作れず `faces` に入らない面も数える。要件 7.3 の「選べる面の画像の数」に合わせるなら `faces` の数。
5. **`char_width` の測り**: `GlyphMetrics::advance` は失敗を返さず縮退の値（半角は高さの半分）を返すので、設計の「1 字でも測れなければ `None`」は `DWriteMetrics` では起きない。`DWriteMetrics::new` は「本番の呼び手は 0」と書かれた口で、呼ぶたびに `FontCatalog`（システムのフォントの集まり）を作る。装着とバルーンの切り替えの UI スレッドの所要を Performance の測りに足す。
6. **`BootCueSink` の実装**: `Clone` な `CueSink` には一括の実装が在る（`crates/areka-ghost/src/sink.rs`）。`BalloonFaceCueSink` は `Clone` を付けるだけでよく、自前の `impl BootCueSink` は一括の実装とぶつかる。
7. **解決口の選び**: `WritingMode::resolve`・`TextRegion::resolve`・`ResolvedFont::resolve`（`writing.rs`・`region.rs`・`draw.rs`）を直に呼べば、text-reveal-fade が触る `actor.rs`／`actor_decoration.rs` へのコンパイル時の依存が消え、使わない解決（選択肢の色・矢印の置き場）も走らない。「文字の層と同じ一点の口」を保つ設計の理由と比べて決める。
8. **切り替えの後に前の面が新しいバルーンに無い場面**: 表示の側は `balloon_faces` に無い番号を残したまま面 0 の定義を使い、絵は出ない（`apply_replace` の表示の失敗）。設計の表は 0 を答えるので値は定義と合うが、`num` と `balloon_faces` は違う。今の表示の挙動として起票するか決める。

## 確かめられなかったこと

- テストと実機は回していない（設計の段の読みだけ）。Critical Issue 1 の具体例もコードの読みで組んだもの。
- defaultx-canon・reactor-foundation が実際に触るファイル（設計がまだ無い）。
- 実フォントでのインクの寄せの頻度と、`collect_face_facts`・`DWriteMetrics::new` の所要（実装の段の測り）。
- SSP の `lines` の数え方（測りは 19 の 1 点だけ）。
